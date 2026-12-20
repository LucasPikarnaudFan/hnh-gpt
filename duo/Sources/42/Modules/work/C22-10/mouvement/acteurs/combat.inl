// SPDX-License-Identifier: GPL-3.0-or-later
// C22-05. Included in hnh_duo, on the game script thread. The observer sees
// only its own player. Remote state controls a local badge and the heading of
// the already owned partner. No network-supplied target, native or damage.
#include "combat_core.hpp"

class Combat {
    using Snapshot=combat05::State;
    using Ms=combat05::Ms;
    using Cmd=shvi::ui::DrawCmd;
    using Color=shvi::ui::Color;
    struct Caps {
        bool trigger=shvi::native_exists("IS_PED_SHOOTING");
        bool aim=shvi::native_exists("IS_PLAYER_FREE_AIMING");
        bool lock=shvi::native_exists("IS_PLAYER_TARGETTING_ANYTHING");
        bool reload=shvi::native_exists("IS_PED_RELOADING");
        bool brawl=shvi::native_exists("IS_PED_IN_MELEE_COMBAT");
        bool current=shvi::native_exists("GET_CURRENT_PED_WEAPON");
        bool held=shvi::native_exists("_GET_PED_CURRENT_HELD_WEAPON");
        bool family=shvi::native_exists("GET_WEAPONTYPE_GROUP");
        bool health=shvi::native_exists("GET_ENTITY_HEALTH") && shvi::native_exists("GET_ENTITY_MAX_HEALTH");
        bool camera=shvi::native_exists("GET_GAMEPLAY_CAM_ROT");
        bool badge=shvi::native_exists("GET_SCREEN_COORD_FROM_WORLD_COORD") &&
            shvi::native_exists("UI_DRAW_RECT") && shvi::native_exists("UI_DRAW_TEXT");
        bool visible=shvi::native_exists("IS_ENTITY_VISIBLE");
    } caps;
    Ref observed{}, depicted{};
    Ms nextVitals=0, nextPosture=0, lastTick=0, lastDraw=0;
    Snapshot local{};
    combat05::Trigger trigger;
    combat05::Cues cues;
    coop_health::Gauge health;
    shvi::vi::EngineBackend renderer;
    Cmd label;
    bool aligned=false,reportedActive=false,reportedBadge=false;
    float facing=0;
    unsigned previousSlot=2;

    void hide(){
        depicted={}; aligned=false; cues.suspend(); lastDraw=0; health={};
    }
    void suspend(){
        hide(); observed={}; local={}; trigger.suspend(); nextVitals=nextPosture=0;
    }
    static constexpr std::uint32_t key(const char* name){
        return static_cast<std::uint32_t>(shvi::sdk::EngineHash(name));
    }
    void vitals(Ref player){
        using namespace combat05;
        local.flags&=~(Health|Armed); local.hp=0; local.group=0;
        if(caps.health){
            const auto v=A::GET_ENTITY_HEALTH(player);
            if(dispatched() && v>=0){
                const auto maxHp=A::GET_ENTITY_MAX_HEALTH(player,false);
                if(dispatched() && maxHp>0){
                    local.flags|=Health;
                    local.hp=unsigned((std::int64_t(std::min(v,maxHp))*100+maxHp/2)/maxHp);
                }
            }
        }
        // Same ABI and attach point as 4PlayersCoop's clone_current_weapon.
        std::uint32_t weapon=0;
        if(caps.current){
            const bool read=A::GET_CURRENT_PED_WEAPON(player,shvi_p2u(&weapon),0,false);
            if(!dispatched() || !read) weapon=0;
        }
        if(!weapon && caps.held){
            weapon=A::_GET_PED_CURRENT_HELD_WEAPON(player);
            if(!dispatched()) weapon=0;
        }
        if(weapon && weapon!=key("WEAPON_UNARMED")){
            local.flags|=Armed;
            if(caps.family){
                const auto type=A::GET_WEAPONTYPE_GROUP(weapon);
                if(dispatched()) local.group=type;
            }
        }
    }
    void direction(Ref player){
        using namespace combat05;
        local.flags&=~Direction;
        local.x=local.y=local.z=0;
        if(!(local.flags&(Fire|Aim))) return;
        // The co-op camera basis is in radians. A failed or unrecognised
        // camera reading falls back to the character's own forward vector.
        if(caps.camera){
            const auto r=A::GET_GAMEPLAY_CAM_ROT(2);
            if(dispatched() && finite(r) && std::abs(r.x)<=1.58f && std::abs(r.z)<=6.29f){
                const auto c=std::cos(r.x);
                local.x=-std::sin(r.z)*c; local.y=std::cos(r.z)*c; local.z=std::sin(r.x);
                local.flags|=Direction; return;
            }
        }
        const auto f=A::GET_ENTITY_FORWARD_VECTOR(player);
        if(dispatched() && finite(f)){
            const float length=std::sqrt(f.x*f.x+f.y*f.y+f.z*f.z);
            if(length>0.1f && length<2.0f){
                local.x=f.x/length; local.y=f.y/length; local.z=f.z/length;
                local.flags|=Direction;
            }
        }
    }
    void capture(Ref player,Ms now){
        using namespace combat05;
        if(!same(observed,player)){ suspend(); observed=player; }
        // Only the trigger is sampled every tick so a short tap survives
        // coalescing. A failed query never fabricates a release.
        local.flags&=~Fire;
        const auto edge=trigger.serial;
        if(caps.trigger){
            const bool down=A::IS_PED_SHOOTING(player);
            if(dispatched()){
                trigger.sample(down,now);
                if(down) local.flags|=Fire;
            }
        }
        trigger.put(local,now);
        const bool tap=(edge!=trigger.serial);
        if(now>=nextVitals || tap){ vitals(player); nextVitals=now+100; }
        if(now>=nextPosture || tap){
            nextPosture=now+45;
            local.flags&=~(Aim|Reload|Melee);
            if(caps.aim || caps.lock){
                const auto index=A::GET_PLAYER_INDEX();
                if(dispatched() && index>=0){
                    if(caps.aim && A::IS_PLAYER_FREE_AIMING(index) && dispatched()) local.flags|=Aim;
                    if(!(local.flags&Aim) && caps.lock && A::IS_PLAYER_TARGETTING_ANYTHING(index) && dispatched())
                        local.flags|=Aim;
                }
            }
            if(caps.reload && A::IS_PED_RELOADING(player) && dispatched()) local.flags|=Reload;
            if(caps.brawl && A::IS_PED_IN_MELEE_COMBAT(player) && dispatched()) local.flags|=Melee;
            if((local.flags&(Aim|Fire)) || local.age>=fresh) direction(player);
        }
    }
    static const char* weapon(const Snapshot& s){
        // Only local, fixed labels can ever reach the renderer.
        switch(s.group){
        case key("GROUP_PISTOL"): return "PISTOLET";
        case key("GROUP_SMG"): return "PM";
        case key("GROUP_SHOTGUN"): return "POMPE";
        case key("GROUP_RIFLE"): return "FUSIL";
        case key("GROUP_MG"): return "MG";
        case key("GROUP_MELEE"): return "MELEE";
        default: return (s.flags&combat05::Armed)?"ARME":"";
        }
    }
    static bool project(Vec3 p,float& x,float& y){
        return finite(p) && A::GET_SCREEN_COORD_FROM_WORLD_COORD(p,shvi_p2u(&x),shvi_p2u(&y))
            && dispatched() && x>0.075f && x<0.925f && y>0.14f && y<0.94f;
    }
    void rect(float x,float y,float w,float h,Color color){
        Cmd c{}; c.kind=Cmd::Rect; c.x=x; c.y=y; c.w=w; c.h=h; c.color=color;
        renderer.Draw(c);
    }
    void paint(unsigned slot,Ref clone,const Snapshot& s,Ms now,bool firing){
        using namespace combat05;
        if(!caps.badge) return;
        if(caps.visible && (!A::IS_ENTITY_VISIBLE(clone) || !dispatched())) return;
        const auto p=A::GET_ENTITY_COORDS(clone,true);
        if(!dispatched() || !finite(p)) return;
        float x=0,y=0;
        if(!project(Vec3{p.x,p.y,p.z+1.10f},x,y)) return;
        const Color mint{89,236,215,240}, flash{255,203,110,255}, hit{255,101,142,250};
        const Color tint=now<cues.lossUntil?hit:(firing?flash:mint);
        const char* action=firing?"TIR":(s.flags&Reload)?"RECHARGE":(s.flags&Melee)?"MELEE":
                           (s.flags&Aim)?"VISE":"";
        label.text=coop_menu::kPlayerTags[1u-slot];
        if(*action){ label.text+=' '; label.text+=action; }
        const char* group=weapon(s);
        if(*group && !(s.flags&Melee)){ label.text+=' '; label.text+=group; }
        label.kind=Cmd::Text; label.x=x; label.y=y-0.032f; label.align=shvi::ui::Align::Center;
        label.color=tint; label.scale=0.28f;
        renderer.Draw(label);
        if(!reportedBadge && dispatched()){
            reportedBadge=true;
            if(shvi::api()->log) shvi::api()->log("C22 duo: combat badge submitted");
        }
        if(s.flags&Health){
            const float dt=lastDraw?float(std::min<Ms>(now-lastDraw,100))*.001f:0;
            health.update(int(s.hp),100,dt,!lastDraw);
            lastDraw=now;
            constexpr float w=0.050f;
            rect(x-w*.5f,y-0.006f,w,0.004f,{20,25,36,212});
            if(health.fill>0) rect(x-w*.5f,y-0.006f,w*health.fill,0.004f,tint);
        } else lastDraw=0;
        if(firing && (s.flags&Direction)){
            // Short visual direction cue only, not a ballistic trace or hit.
            for(unsigned i=1;i<=3;++i){
                const float d=0.85f+0.55f*i;
                float px=0,py=0;
                if(!project(Vec3{p.x+s.x*d,p.y+s.y*d,p.z+0.55f+s.z*d},px,py)) break;
                rect(px-0.001f,py-0.0015f,0.002f,0.003f,flash);
            }
        }
    }
public:
    // Called only inside the normal ownership-checked heading update.
    float heading(Ref actor,float fallback) const {
        return aligned && same(actor,depicted) && !same(actor,observed) ? facing : fallback;
    }
    void tick(unsigned slot,Ref player,Ref clone,bool safe,Ms now,
              const unsigned char* peer,unsigned char* out){
        using namespace combat05;
        if(slot!=previousSlot || now<lastTick || now-lastTick>500) suspend();
        previousSlot=slot; lastTick=now;
        if(!safe || slot>1 || !valid(player) || (valid(clone) && same(player,clone))){
            suspend(); std::memset(out,0,32); return;
        }
        capture(player,now);
        encode(local,out);
        Snapshot s;
        if(!valid(clone) || !decode(peer,s)){ hide(); return; }
        if(!same(depicted,clone)){ hide(); depicted=clone; }
        aligned=false;
        if(!cues.receive(s,now)) return;
        const bool firing=cues.firing(s,now);
        if(!reportedActive && (firing || (s.flags&(Aim|Melee|Reload)))){
            reportedActive=true;
            if(shvi::api()->log) shvi::api()->log("C22 duo: combat active state accepted");
        }
        if((s.flags&Direction) && ((s.flags&Aim) || firing) && s.x*s.x+s.y*s.y>0.01f){
            facing=std::atan2(-s.x,s.y); aligned=true;
        }
        paint(slot,clone,s,now,firing);
    }
};
