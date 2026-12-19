// SPDX-License-Identifier: GPL-3.0-or-later
// Included inside hnh_duo. No story script, camera, entity, input or save writes.
// The only public effect is a two-line, local HUD for an opt-in free play event.
#include "mission_core.hpp"
namespace rally {
struct Keys {
    std::atomic<unsigned> down{0},edges{0};
    std::atomic<bool> registered{false};
    static void event(std::uint32_t key,int press,void* context){
        const unsigned bit=key==0x21 ? 1u : key==0x22 ? 2u : 0u; // Page Up / Page Down
        if(!bit||!context)return;
        auto& self=*static_cast<Keys*>(context);
        if(!press){self.down.fetch_and(~bit);return;}
        if(!(self.down.fetch_or(bit)&bit))self.edges.fetch_or(bit);
    }
};
static Keys keys;
}
inline void mission_keyboard(const shvi_api* api){
    if(api&&SHVI_API_HAS(api,keyboard_register)&&api->keyboard_register){
        rally::keys.registered=(api->keyboard_register(&rally::Keys::event,&rally::keys)==SHVI_OK);
    }
}
class Mission {
    using Ms=rally::Ms;
    rally::Game game;
    rally::Observation sample{};
    Ref lastPlayer{},lastClone{};
    Ms nextRead=0,nextText=0,showHint=0;
    bool started=false,enabled=false,loadingSignal=false,wasPaired=false;
    shvi::vi::EngineBackend renderer;
    shvi::ui::DrawCmd panel{},title{},help{};
    const char* heading="";
    void init(){
        const auto* api=shvi::api();
        started=true;
        enabled=rally::keys.registered&&api&&api->native_exists&&
            api->native_exists(shvi::vi::engine::UI_DRAW_TEXT)&&
            api->native_exists(shvi::vi::engine::UI_DRAW_RECT);
        if(!enabled){
            if(api&&api->log)api->log("C22 rally: inactive, need keyboard and HUD");
            return;
        }
        loadingSignal=api->native_exists(shvi_engine_hash("GET_IS_LOADING_SCREEN_ACTIVE"))!=0;
        using Cmd=shvi::ui::DrawCmd;
        panel.kind=Cmd::Rect;panel.x=.268f;panel.y=.032f;panel.w=.464f;panel.h=.068f;
        panel.color={12,16,30,215};
        title.kind=help.kind=Cmd::Text;
        title.x=help.x=.50f;title.y=.039f;help.y=.066f;
        title.scale=.345f;help.scale=.30f;
        title.font=shvi::ui::font::Bold;help.font=shvi::ui::font::Regular;
        title.color={115,241,222,255};help.color={247,247,255,255};
        title.align=help.align=shvi::ui::Align::Center;
        title.text.reserve(128);help.text.reserve(140);
    }
    void read(Ref player,Ref clone){
        sample.available=false;
        if(loadingSignal&&(A::GET_IS_LOADING_SCREEN_ACTIVE()||!dispatched()))return;
        const Vec3 me=A::GET_ENTITY_COORDS(player,true);
        if(!dispatched()||!finite(me))return;
        const Vec3 other=A::GET_ENTITY_COORDS(clone,true);
        if(!dispatched()||!finite(other))return;
        sample.self={me.x,me.y,me.z};sample.clone={other.x,other.y,other.z};
        sample.available=rally::validPoint(sample.self)&&rally::validPoint(sample.clone);
        heading="";
        if(!sample.available||!(game.phase()==rally::Inbound||
             (game.phase()==rally::Failed&&game.retry())))return;
        // Guide relative to the avatar, never adjust the player's own camera.
        const Vec3 dir=A::GET_ENTITY_FORWARD_VECTOR(player);
        if(!dispatched()||!finite(dir))return;
        const float dx=game.origin().x-me.x,dy=game.origin().y-me.y;
        const float d=std::sqrt(dx*dx+dy*dy);
        if(d>10.f){
            const float dot=(dir.x*dx+dir.y*dy)/d;
            heading=dot>.89f?"devant":dot<-.89f?"derrière":
                 (dir.x*dy-dir.y*dx)>0?"à gauche":"à droite";
        }else if(std::abs(game.origin().z-me.z)>4.f){
            heading=game.origin().z>me.z?"plus haut":"plus bas";
        }
    }
    void caption(bool host,Ms now){
        char buffer[160]{};
        const auto step=game.phase();
        const int distance=static_cast<int>(std::sqrt(rally::distance2(sample.self,game.origin())));
        const int gap=static_cast<int>(std::sqrt(rally::distance2(sample.self,sample.clone)));
        title.color={115,241,222,255};
        if(!game.paired()){
            title.text="DÉFI DUO   /   Liaison en attente";
            help.text="Attendez le retour des deux personnages.";
            return;
        }
        if(step==rally::Idle||step==rally::Complete||step==rally::Failed){
            title.text=step==rally::Complete?"DÉFI DUO   /   Aller-retour réussi":
                step==rally::Failed?"DÉFI DUO   /   Essai interrompu":"DÉFI DUO   /   Aller-retour   •   180 s";
            if(step==rally::Failed)title.color={255,192,132,255};
            if(step==rally::Failed&&game.retry()){
                std::snprintf(buffer,sizeof(buffer),"Retour à reprendre   •   Départ à %d m %s",distance,heading);
                title.text=buffer;
                help.text=host?"À deux au-delà de 80 m, PgUp reprend. PgDn efface le défi.":"Regroupez-vous à 80 m ou plus du départ pour reprendre.";
            }else if(!rally::near(sample.self,sample.clone)){
                help.text="Rapprochez-vous à moins de 10 m pour démarrer.";
            }else help.text=host?"PgUp lance le défi. Restez ensemble sur 80 m, puis revenez.":"L’hôte lance le défi. Tu confirmeras les étapes avec PgUp.";
            return;
        }
        const unsigned seconds=(game.left(now)+999)/1000;
        std::snprintf(buffer,sizeof(buffer),"%s   /   %u:%02u   •   Départ à %d m %s   •   Duo à %d m",
            step==rally::Meet?(game.retry()?"REPRISE":"DÉPART"):step==rally::Outbound?"ALLER":"RETOUR",
            seconds/60,seconds%60,distance,heading,gap);
        title.text=buffer;
        if(!rally::near(sample.self,sample.clone))help.text="Restez groupés à moins de 10 m.   •   PgDn abandonne";
        else if(game.canConfirm(sample)){
            help.text=host?"Attends la confirmation de ton ami.   •   PgDn abandonne":
                game.confirmed()?"Confirmation envoyée à l’hôte.":"PgUp confirme cette étape.   •   PgDn abandonne";
        }else if(step==rally::Outbound||step==rally::Meet)
            help.text=step==rally::Meet&&!game.retry()?"Regroupez-vous au départ.":"Éloignez-vous ensemble du départ de 80 m minimum.";
        else help.text="Revenez ensemble à moins de 10 m du départ.";
    }
public:
    void tick(unsigned slot,Ref player,Ref clone,bool safe,std::uint64_t now,
              const unsigned char* peer,unsigned char* out){
        const auto keys=rally::keys.edges.exchange(0);
        if(!started)init();
        std::memset(out,0,32);
        if(!enabled||slot>1)return;
        const bool present=safe&&valid(player)&&valid(clone)&&!same(player,clone);
        if(!present){
            sample.available=false;nextRead=0;
        }else if(now>=nextRead||keys||!same(lastPlayer,player)||!same(lastClone,clone)){
            lastPlayer=player;lastClone=clone;
            nextRead=now+((keys||rally::active(game.phase()))?50:150);
            read(player,clone);
        }
        sample.up=sample.available&&(keys&1)!=0;
        sample.down=sample.available&&(keys&2)!=0;
        const auto epoch=game.revision();
        game.update(slot,sample,now,peer,out);
        if(epoch!=game.revision()){
            const auto* api=shvi::api();
            const char* const logs[]={"C22 rally: idle","C22 rally: confirm start","C22 rally: outbound",
                "C22 rally: return","C22 rally: success (free play only)","C22 rally: halted"};
            if(api->log)api->log(logs[game.phase()]);
        }
        if(epoch!=game.revision()||keys||wasPaired!=game.paired()){
            nextText=0;showHint=now+11000;
        }
        wasPaired=game.paired();
        if(!sample.available||(!rally::active(game.phase())&&(!game.paired()||now>=showHint)))return;
        if(now>=nextText){caption(slot==0,now);nextText=now+100;}
        renderer.Draw(panel);renderer.Draw(title);renderer.Draw(help);
    }
};
