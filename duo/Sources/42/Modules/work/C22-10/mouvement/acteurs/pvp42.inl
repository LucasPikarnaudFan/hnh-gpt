// SPDX-License-Identifier: GPL-3.0-or-later
// Included once in hnh_duo after Combat. This adapter only reads game state.
// Scores, simulated health and consent live in memory for the Duo session.
#include "pvp42.hpp"
namespace pvp42 {
struct Key {
    std::atomic<bool> down{false},edge{false};
    bool registered=false;
    static void event(Id code,int pressed,void* context){
        if(!context||code!=0x72)return; // F3
        auto& self=*static_cast<Key*>(context);
        if(!self.down.exchange(pressed!=0)&&pressed)self.edge.store(true);
    }
};
static Key key;
}
inline void pvp_keyboard(const shvi_api* api){
    if(api&&SHVI_API_HAS(api,keyboard_register)&&api->keyboard_register){
        pvp42::key.registered=api->keyboard_register(&pvp42::Key::event,&pvp42::key)==SHVI_OK;
        if(!pvp42::key.registered&&api->log)api->log("C22 PvP: local opt-in control unavailable");
    }
}
class Pvp42 {
    using Cmd=shvi::ui::DrawCmd;
    using Color=shvi::ui::Color;
    using Phase=pvp42::Stage;
    using Ms=pvp42::Ms;
    using Cue=combat05::State;
    pvp42::Match match;
    Ref participant{},partner{};
    bool initialized=false,available=false,hud=false;
    Ms noticeUntil=0;
    const char* notice="";
    shvi::vi::EngineBackend renderer;
    Cmd panel{},line{};
    static void report(const char* label){
        if(shvi::api()&&shvi::api()->log)shvi::api()->log(label);
    }
    void init(){
        initialized=true;
        hud=shvi::native_exists("UI_DRAW_RECT")&&shvi::native_exists("UI_DRAW_TEXT")&&
            shvi::native_exists("VI_COOP_OVERLAY_READY");
        if(!hud||!pvp42::key.registered)return;
        panel.kind=Cmd::Rect;line.kind=Cmd::Text;
        line.x=.5f;line.y=.284f;line.scale=.295f;
        line.font=shvi::ui::font::Bold;line.align=shvi::ui::Align::Center;
        line.text.reserve(128);
        for(const auto* name:{"IS_PLAYER_FREE_AIMING_AT_ENTITY","IS_PLAYER_FREE_AIMING",
            "GET_ENTITY_PLAYER_IS_FREE_AIMING_AT","IS_PED_SHOOTING","GET_CURRENT_PED_WEAPON",
            "IS_WEAPON_A_GUN","HAS_ENTITY_CLEAR_LOS_TO_ENTITY","IS_ENTITY_VISIBLE",
            "IS_GAMEPLAY_CAM_RENDERING","IS_SCREEN_FADED_IN","GET_ENTITY_COORDS",
            "PLAYER_PED_ID","GET_PLAYER_INDEX","DOES_ENTITY_EXIST","IS_ENTITY_DEAD"})
            if(!shvi::native_exists(name))return;
        available=true;
    }
    bool ready()const{
        return hud&&shvi::invoke<std::int32_t>(shvi_engine_hash("VI_COOP_OVERLAY_READY"))!=0&&dispatched();
    }
    static bool aimedShot(Ref player,Ref clone){
        if(!A::IS_PED_SHOOTING(player)||!dispatched())return false;
        const auto id=A::GET_PLAYER_INDEX();
        if(!dispatched()||id<0||!A::IS_PLAYER_FREE_AIMING(id)||!dispatched())return false;
        Ref aimed{};
        if(!A::GET_ENTITY_PLAYER_IS_FREE_AIMING_AT(id,shvi_p2u(&aimed))||!dispatched()||
           !valid(aimed)||!same(aimed,clone)||!A::IS_PLAYER_FREE_AIMING_AT_ENTITY(id,clone)||!dispatched())return false;
        std::uint32_t gun=0;
        return A::GET_CURRENT_PED_WEAPON(player,shvi_p2u(&gun),0,false)&&dispatched()&&gun&&
            A::IS_WEAPON_A_GUN(gun)&&dispatched();
    }
    static bool witness(Ref player,Ref clone,const Cue& c,bool local){
        if(!pvp42::cue(c,local))return false;
        const auto current=A::PLAYER_PED_ID();
        if(!dispatched()||!same(current,player)||!A::DOES_ENTITY_EXIST(clone)||!dispatched()||
           A::IS_ENTITY_DEAD(clone)||!dispatched()||A::IS_ENTITY_DEAD(player)||!dispatched()||
           !A::IS_SCREEN_FADED_IN()||!dispatched()||!A::IS_GAMEPLAY_CAM_RENDERING()||!dispatched()||
           !A::IS_ENTITY_VISIBLE(clone)||!dispatched())return false;
        if(local&&!aimedShot(player,clone))return false;
        const Ref from=local?player:clone,to=local?clone:player;
        const auto a=A::GET_ENTITY_COORDS(from,true);if(!dispatched()||!finite(a))return false;
        const auto b=A::GET_ENTITY_COORDS(to,true);if(!dispatched()||!finite(b))return false;
        return pvp42::aligned(c,b.x-a.x,b.y-a.y,b.z-a.z)&&
               A::HAS_ENTITY_CLEAR_LOS_TO_ENTITY(from,to,true,false)&&dispatched();
    }
    void rect(float x,float y,float w,float h,Color c){
        panel.x=x;panel.y=y;panel.w=w;panel.h=h;panel.color=c;
        renderer.Draw(panel);
    }
    void paint(unsigned slot,Ms now){
        // This strip is reserved for damage; the paired NPC mode is mutually
        // exclusive. It sits below the story card and above the reticle.
        const Color peach{255,175,141,255},mint{96,236,220,255},ice{246,246,255,255};
        if(!match.engaged()&&now>=noticeUntil)return;
        const bool points=match.stage()==Phase::Fighting||match.stage()==Phase::Finished;
        rect(.281f,.281f,.438f,points?.047f:.038f,{12,16,30,226});
        rect(.281f,.281f,.003f,.038f,mint);rect(.716f,.281f,.003f,.038f,peach);
        line.color=ice;
        switch(match.stage()){
        case Phase::Request:line.text="Duel proposé   ·   Ton ami confirme avec F3   ·   F3 annule";break;
        case Phase::Invited:line.text="Duel en jeu libre   ·   F3 pour accepter   ·   PV séparés";line.color=peach;break;
        case Phase::Accepted:case Phase::Arming:line.text="Accord en cours   ·   F3 annule";break;
        case Phase::Idle:line.text=notice;line.color=peach;break;
        default:{
            char text[128];
            if(match.stage()==Phase::Finished){
                const char* result=!match.life(0)&&!match.life(1)?"Égalité":match.life(slot)?"Victoire":"Défaite";
                std::snprintf(text,sizeof(text),"%s   ·   Manches   J1 %u   /   J2 %u",result,match.score(0),match.score(1));
                line.color=match.life(slot)?mint:peach;
            }else if(!match.live(now))std::snprintf(text,sizeof(text),"Duel   ·   Préparez-vous à viser");
            else std::snprintf(text,sizeof(text),"J1  %u PV     ·     Duel   %u / %u     ·     J2  %u PV     ·     F3 fin",
                               match.life(0),match.score(0),match.score(1),match.life(1));
            line.text=text;break;
        }}
        renderer.Draw(line);
        if(points)for(unsigned p=0;p<2;++p)for(unsigned i=0;i<4;++i)
            rect(.302f+.225f*p+.043f*i,.316f,.039f,.005f,
                 i<match.life(p)?(p?peach:mint):Color{65,73,93,235});
    }
public:
    bool engaged()const{return match.engaged();}
    void tick(unsigned slot,Ref player,Ref clone,bool safe,Ms now,const unsigned char* peer,
              unsigned char* out,const unsigned char* peerCue,const unsigned char* ownCue){
        using namespace pvp42;
        std::memset(out,0,16);
        const bool press=key.edge.exchange(false);
        if(!press&&!engaged()&&now>=noticeUntil&&!(slot==1&&peer&&peer[1]==Offer))return;
        if(!initialized)init();
        const bool visible=ready();
        Cue mine{},theirs{};
        if(!safe||!peer||!available||!visible||slot>1||!valid(player)||!valid(clone)||same(player,clone)||
           (engaged()&&(!same(player,participant)||!same(clone,partner)))||
           !combat05::decode(ownCue,mine)||!combat05::decode(peerCue,theirs)){
            const bool stopped=engaged();match.cancel();
            if(stopped)report("C22 PvP: interrupted");
            if(stopped||press){
                notice=!available?"Duel indisponible sur ce moteur":
                   !peer?"Duel indisponible   ·   Vérifiez la liaison et les versions":
                   "Duel suspendu   ·   À pied en jeu libre, confirmez chacun avec Inser";
                noticeUntil=now+2200;
            }
            if(visible&&valid(player)&&valid(clone))paint(slot,now);
            return;
        }
        const Phase before=match.stage();
        const unsigned hp0=match.life(0),hp1=match.life(1);
        Reading self{mine.shots,false},other{theirs.shots,false};
        if(match.live(now)&&!press){
            if(match.newShot(slot,mine.shots))self.witnessed=witness(player,clone,mine,true);
            if(match.newShot(1-slot,theirs.shots))other.witnessed=witness(player,clone,theirs,false);
        }
        match.tick(slot,true,press,now,peer,out,self,other);
        if(match.engaged()){
            participant=player;partner=clone;noticeUntil=0;
            if(before!=Phase::Fighting&&match.stage()==Phase::Fighting)report("C22 PvP: both agreed");
            if(before==Phase::Fighting&&(match.life(0)<hp0||match.life(1)<hp1))report("C22 PvP: point confirmed");
            if(before!=Phase::Finished&&match.stage()==Phase::Finished)report("C22 PvP: round completed");
        }else if(before!=Phase::Idle&&before!=Phase::Finished){
            notice=press?"Duel annulé":"Duel interrompu   ·   F3 pour reproposer côté hôte";noticeUntil=now+1800;
            report("C22 PvP: interrupted");
        }else if(press&&before==Phase::Idle&&slot){
            notice="L’hôte lance le duel avec F3";noticeUntil=now+1600;
        }
        paint(slot,now);
    }
};
