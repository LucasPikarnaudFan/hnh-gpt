// SPDX-License-Identifier: GPL-3.0-or-later
// C22-07, read-only motion and activity for the already chosen local actor.
// Included in hnh_duo after ennemi_etat.hpp.
#pragma once
namespace cible06 {
class Observer {
    bool facing=false,life=false,shoot=false,load=false,brawl=false;
    Ms next=0;
    VelocityMeter velocity;
    Motion held{};
public:
    void init(){
        const auto* api=shvi::api();
        if(!api||!api->native_exists)return;
        auto has=[&](const char* n){return !!api->native_exists(shvi_engine_hash(n));};
        facing=has("GET_ENTITY_FORWARD_VECTOR");
        life=has("GET_ENTITY_HEALTH")&&has("GET_ENTITY_MAX_HEALTH");
        shoot=has("IS_PED_SHOOTING");
        load=has("IS_PED_RELOADING");
        brawl=has("IS_PED_IN_MELEE_COMBAT");
    }
    void reset(){next=0;velocity.reset();held={};}
    void read(Ref t,Mark& packet,Ms now){
        if(now>=next){
            next=now+50;
            held={};
            if(facing){
                const auto f=A::GET_ENTITY_FORWARD_VECTOR(t);
                if(dispatched()&&finite(f)&&std::hypot(f.x,f.y)>.15f){
                    held.yaw=std::atan2(-f.x,f.y);held.flags|=Facing;
                }
            }
            if(shoot&&A::IS_PED_SHOOTING(t)&&dispatched())held.flags|=Shooting;
            if(load&&A::IS_PED_RELOADING(t)&&dispatched())held.flags|=Reload;
            if(brawl&&A::IS_PED_IN_MELEE_COMBAT(t)&&dispatched())held.flags|=Melee;
        }
        // Health is sampled on every bound tick and is not carried through a
        // failed read. It is an observation, never a request to apply damage.
        packet.motion=held;
        if(life){
            const auto maximum=A::GET_ENTITY_MAX_HEALTH(t,false);
            if(dispatched()&&maximum>0&&maximum<=4095){
                const auto hp=A::GET_ENTITY_HEALTH(t);
                if(dispatched()&&hp>0&&hp<=maximum){
                    packet.motion.hp=static_cast<std::uint16_t>(hp);
                    packet.motion.maxHp=static_cast<std::uint16_t>(maximum);
                    packet.motion.flags|=Vitals;
                }
            }
        }
        velocity.update(packet,now);
    }
};
class Reticle {
    using Cmd=shvi::ui::DrawCmd;
    shvi::vi::EngineBackend renderer;
    Cmd panel{},line{},bar{},pointer{};
    bool enabled=false,paint=false,hasPoint=false;
    Ms next=0;
    U32 round=0;
    int mode=-1;
    static const char* action(unsigned char bits){
        if(bits&Shooting)return "Tir";
        if(bits&Reload)return "Recharge";
        if(bits&Melee)return "Mêlée";
        return "Combat";
    }
    static bool project(const Mark& position,float& x,float& y){
        const Vec3 point{position.x,position.y,position.z+1.30f};
        if(!finite(point))return false;
        return A::GET_SCREEN_COORD_FROM_WORLD_COORD(point,shvi_p2u(&x),shvi_p2u(&y))
            &&dispatched()&&x>.115f&&x<.885f&&y>.36f&&y<.93f;
    }
    static bool nearby(Ref p,const Mark& target){
        const Vec3 point=A::GET_ENTITY_COORDS(p,true);
        if(!dispatched()||!finite(point))return false;
        const float dx=target.x-point.x,dy=target.y-point.y,dz=target.z-point.z;
        return dx*dx+dy*dy+dz*dz<=42.f*42.f&&std::abs(dz)<=10.f;
    }
public:
    void init(){
        const auto* api=shvi::api();
        enabled=api&&api->native_exists&&api->native_exists(shvi::vi::engine::UI_DRAW_TEXT)
            &&api->native_exists(shvi::vi::engine::UI_DRAW_RECT)
            &&api->native_exists(shvi_engine_hash("GET_SCREEN_COORD_FROM_WORLD_COORD"));
        if(!enabled)return;
        panel.kind=bar.kind=pointer.kind=Cmd::Rect;
        panel.w=.192f;panel.h=.031f;panel.color={14,18,31,214};
        bar.w=.012f;bar.h=.002f;
        pointer.w=.003f;pointer.h=.005f;
        line.kind=Cmd::Text;line.scale=.245f;line.align=shvi::ui::Align::Center;
        line.font=shvi::ui::font::Regular;line.text.reserve(128);
    }
    void clear(){round=0;mode=-1;next=0;paint=hasPoint=false;}
    // Preview a teammate's *reported area*, not an automatic selection.
    // Once paired, both see the host's track, so the distance reflects local
    // disagreement and cannot silently move an actor or a weapon.
    void draw(Ref p,Ms now,const Mark& host,const Mark& guest,int state){
        if(!enabled)return;
        if(state!=mode||round!=host.round||now>=next){
            next=now+34;mode=state;round=host.round;paint=hasPoint=false;
            if(!host.stage||!nearby(p,host))return;
            float x=0,y=0;
            if(!project(host,x,y))return;
            paint=true;
            panel.x=x-.096f;panel.y=y-.037f;line.x=x;line.y=y-.033f;
            bar.x=x-.006f;bar.y=y;
            if(state==1||state==3)line.color={111,240,217,238};
            else line.color={255,196,126,235};
            bar.color=pointer.color=line.color;
            if(state==0)line.text="Zone de l’hôte   •   Vise + Suppr";
            else if(state==2)line.text="Écart de mouvement";
            else if(state==3)line.text="Visée compatible   •   Suppr";
            else if(state==4)line.text="Vise la cible de l’hôte";
            else{
                char text[100]{};
                const Motion& a=host.motion;const Motion& b=guest.motion;
                if((a.flags&Vitals)&&(b.flags&Vitals)&&a.maxHp==b.maxHp){
                    const unsigned xHp=100u*a.hp/a.maxHp,yHp=100u*b.hp/b.maxHp;
                    std::snprintf(text,sizeof(text),"%s   •   P1 %u%%   P2 %u%%",action(a.flags),xHp,yHp);
                }else if(a.flags&Vitals){
                    std::snprintf(text,sizeof(text),"%s   •   Hôte %u%%",action(a.flags),100u*a.hp/a.maxHp);
                }else{
                    std::snprintf(text,sizeof(text),"Cible duo   •   %s",action(a.flags));
                }
                line.text=text;
            }
            if(state==1&&(host.motion.flags&Facing)){
                auto forward=host;
                forward.x-=.85f*std::sin(host.motion.yaw);forward.y+=.85f*std::cos(host.motion.yaw);
                float fx=0,fy=0;
                if(project(forward,fx,fy)){
                    const float dx=fx-x,dy=fy-y,d=std::hypot(dx,dy);
                    if(d>.0001f){
                        pointer.x=x+.009f*dx/d-.0015f;pointer.y=y+.014f*dy/d-.0025f;
                        hasPoint=true;
                    }
                }
            }
        }
        if(!paint)return;
        renderer.Draw(panel);renderer.Draw(line);renderer.Draw(bar);
        if(hasPoint)renderer.Draw(pointer);
    }
};
} // namespace cible06
