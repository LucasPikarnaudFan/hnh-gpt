// SPDX-License-Identifier: GPL-3.0-or-later
// Included inside hnh_duo. No story script, camera, entity, input or save writes.
// Locally drawn opt-in activities. Award is consumed by the Duo layer only.
#include "mission_core.hpp"
namespace rally {
struct Keys {
    std::atomic<unsigned> down{0},edges{0};
    std::atomic<bool> registered{false};
    static void event(std::uint32_t key,int press,void* context){
        const unsigned bit=key==0x21 ? 1u : key==0x22 ? 2u : key==0x71 ? 4u : 0u; // PgUp / PgDn / F2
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
    Ms nextRead=0,nextText=0,showHint=0,noticeUntil=0;
    const char* notice="";
    bool contractLink=false;
    bool started=false,enabled=false,loadingSignal=false,wasPaired=false;
    bool switching=false,cinema=false,fadingIn=false,fadingOut=false;
    shvi::vi::EngineBackend renderer;
    shvi::ui::DrawCmd panel{},line{},title{},help{};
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
        switching=shvi::native_exists("IS_PLAYER_SWITCH_IN_PROGRESS");
        cinema=shvi::native_exists("IS_CINEMATIC_CAM_RENDERING");
        fadingIn=shvi::native_exists("IS_SCREEN_FADING_IN");
        fadingOut=shvi::native_exists("IS_SCREEN_FADING_OUT");
        using Cmd=shvi::ui::DrawCmd;
        panel.kind=Cmd::Rect;panel.x=.268f;panel.y=.032f;panel.w=.464f;panel.h=.068f;
        panel.color={9,16,32,220};
        line.kind=Cmd::Rect;line.x=.268f;line.y=.032f;line.w=.464f;line.h=.0026f;
        line.color={106,235,219,255};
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
        if(switching&&(A::IS_PLAYER_SWITCH_IN_PROGRESS()||!dispatched()))return;
        if(cinema&&(A::IS_CINEMATIC_CAM_RENDERING()||!dispatched()))return;
        if(fadingIn&&(A::IS_SCREEN_FADING_IN()||!dispatched()))return;
        if(fadingOut&&(A::IS_SCREEN_FADING_OUT()||!dispatched()))return;
        const Vec3 me=A::GET_ENTITY_COORDS(player,true);
        if(!dispatched()||!finite(me))return;
        const Vec3 other=A::GET_ENTITY_COORDS(clone,true);
        if(!dispatched()||!finite(other))return;
        sample.self={me.x,me.y,me.z};sample.clone={other.x,other.y,other.z};
        sample.available=rally::validPoint(sample.self)&&rally::validPoint(sample.clone);
        heading="";
        if(!sample.available)return;
        if(game.contract()?game.phase()!=rally::Outbound:!(game.phase()==rally::Inbound||
             (game.phase()==rally::Failed&&game.retry())))return;
        // Guide relative to the avatar, never adjust the player's own camera.
        const Vec3 dir=A::GET_ENTITY_FORWARD_VECTOR(player);
        if(!dispatched()||!finite(dir))return;
        const float dx=game.origin().x-me.x,dy=game.origin().y-me.y;
        const float d=std::sqrt(dx*dx+dy*dy);
        if(d>(game.contract()?5.f:10.f)){
            const float dot=(dir.x*dx+dir.y*dy)/d;
            heading=dot>.89f?"devant":dot<-.89f?"derrière":
                 (dir.x*dy-dir.y*dx)>0?"à gauche":"à droite";
        }else if(std::abs(game.origin().z-me.z)>4.f){
            heading=game.origin().z>me.z?"plus haut":"plus bas";
        }
    }
    void cargoCaption(bool host,Ms now,int distance,int gap){
        char buffer[160]{};
        const auto step=game.phase();
        const auto remaining=game.displayRemaining(host,now);
        const unsigned seconds=(remaining+999)/1000;
        if(game.settled()){
            title.text="BUTIN PARTAGÉ   /   100 points Duo chacun";
            help.text=host?"Lieu fermé 2 min aux contrats.   •   PgDn quitte le résultat":
                "Lieu fermé 2 min aux contrats. L’hôte peut choisir un autre site.";
        }else if(game.finishing()||step==rally::Complete){
            title.text="EXTRACTION   /   Résultat en cours de partage";
            help.text="Gardez la liaison entre les deux PC.";
        }else if(game.countdown()){
            std::snprintf(buffer,sizeof(buffer),"BUTIN DUO   /   Départ dans %u",seconds);
            title.text=buffer;
            help.text="Restez groupés sur le lieu choisi par l’hôte.   •   PgDn annule";
        }else if(step==rally::Meet){
            title.text="BUTIN DUO   /   200 points à partager   •   3 min";
            help.text=host?"Lieu choisi. Ton ami confirme avec PgUp.   •   PgDn annule":
                game.confirmed()?"Accord envoyé. Attends le départ.":"PgUp accepte le contrat.   •   PgDn refuse";
        }else{
            const bool collect=step==rally::Outbound;
            std::snprintf(buffer,sizeof(buffer),"%s   %u:%02u   •   Lieu à %d m %s   •   Duo à %d m",
                collect?"RÉCUPÉRATION":"EXTRACTION",seconds/60,seconds%60,distance,heading,gap);
            title.text=buffer;
            if(!game.gathered(sample))
                help.text=collect?"Ensemble à moins de 5 m du lieu choisi.   •   PgDn annule":
                    "Lieu fermé. Éloignez-vous de 80 m à deux, avec 10 m d’écart maximum.";
            else if(collect&&game.searchLeft(now)){
                const unsigned tenths=(game.searchLeft(now)+99)/100;
                std::snprintf(buffer,sizeof(buffer),"Restez sur place   •   Fouille à deux   %u,%u s   •   PgDn annule",
                    tenths/10,tenths%10);
                help.text=buffer;
            }else if(game.confirmed())help.text="Prêt. Ton ami doit aussi confirmer.   •   PgDn annule";
            else help.text=collect?"Chacun appuie sur PgUp pour récupérer le butin.   •   PgDn annule":
                "Chacun appuie sur PgUp pour partager le butin.   •   PgDn annule";
        }
    }
    void caption(bool host,Ms now){
        char buffer[160]{};
        const auto step=game.phase();
        const int distance=static_cast<int>(std::sqrt(rally::distance2(sample.self,game.origin())));
        const int gap=static_cast<int>(std::sqrt(rally::distance2(sample.self,sample.clone)));
        title.color={255,190,154,255};
        if(!game.paired()){
            title.text=game.contract()?"BUTIN DUO   /   Liaison en attente":"DÉFI DUO   /   Liaison en attente";
            help.text="Attendez le retour des deux personnages.";
            return;
        }
        if(!game.engaged()&&now<noticeUntil){
            title.text="BUTIN DUO";
            help.text=notice;
            return;
        }
        if(game.contract()){cargoCaption(host,now,distance,gap);return;}
        if(step==rally::Idle||step==rally::Complete||step==rally::Failed){
            title.text=step==rally::Complete?"DÉFI DUO   /   Aller-retour réussi":
                step==rally::Failed?"DÉFI DUO   /   Essai interrompu":"DÉFI DUO   /   Aller-retour   •   180 s";
            if(step==rally::Complete&&game.timed()){
                const unsigned t=game.resultMs()/100;
                std::snprintf(buffer,sizeof(buffer),"%s   /   %u:%02u,%u   •   Temps de l’hôte",
                    game.resumed()?"RETOUR RÉUSSI":"ALLER-RETOUR RÉUSSI",t/600,(t/10)%60,t%10);
                title.text=buffer;
            }
            if(step==rally::Failed)title.color={255,192,132,255};
            if(game.failedContract())title.text="BUTIN DUO   /   Contrat annulé   •   Aucun point";
            if(step==rally::Failed&&game.retry()){
                std::snprintf(buffer,sizeof(buffer),"Retour à reprendre   •   Départ à %d m %s",distance,heading);
                title.text=buffer;
                help.text=host?"À 80 m ou plus, PgUp reprend le retour. PgDn réinitialise.":"Rejoignez-vous à 80 m ou plus pour reprendre le retour.";
            }else if(!rally::near(sample.self,sample.clone)){
                help.text="Rapprochez-vous à moins de 10 m pour démarrer.";
            }else if(host&&contractLink)
                help.text=game.closed(sample.self,now)?"Lieu fermé au butin Duo. Change de lieu ou PgUp pour le défi.":
                    "F2 choisit ce lieu pour le butin.   •   PgUp propose l’aller-retour.";
            else help.text=host?"PgUp propose 80 m ensemble puis le retour. Ton ami confirme.":"Attends l’invitation puis confirme avec PgUp.";
            return;
        }
        const unsigned remaining=game.displayRemaining(host,now);
        if(game.countdown()){
            std::snprintf(buffer,sizeof(buffer),"%s DANS   %u",
                game.resumed()?"REPRISE":"DÉPART",(remaining+999)/1000);
            title.text=buffer;
            help.text="Vous êtes prêts. Restez groupés.   •   PgDn annule";
            return;
        }
        if(game.finishing()){
            title.text="ARRIVÉE   /   Chrono arrêté";
            help.text="Attendez la confirmation des deux PC.   •   PgDn annule";
            return;
        }
        if(step==rally::Meet){
            title.text=game.retry()?"REPRISE   /   Retour seul   •   Nouveau chrono":"DÉFI DUO   /   80 m et retour   •   3 min";
        }else{
            const unsigned t=(rally::duration-remaining)/100;
            const bool go=now-game.since()<1100&&(step==rally::Outbound||game.resumed());
            std::snprintf(buffer,sizeof(buffer),"%s   %u:%02u,%u   /   3 min   •   Départ à %d m %s   •   Duo à %d m",
                go?"PARTEZ":step==rally::Outbound?"ALLER":"RETOUR",t/600,(t/10)%60,t%10,distance,heading,gap);
            title.text=buffer;
        }
        if(!rally::near(sample.self,sample.clone))help.text="Restez groupés à moins de 10 m.   •   PgDn abandonne";
        else if(game.canConfirm(sample)){
            help.text=host?"Ton ami doit confirmer avec PgUp.   •   PgDn annule":
                game.confirmed()?"Confirmation envoyée à l’hôte.":step==rally::Meet?
                "PgUp lance le décompte à deux.   •   PgDn refuse":"PgUp confirme cette étape.   •   PgDn abandonne";
        }else if(step==rally::Outbound||step==rally::Meet)
            help.text=step==rally::Meet&&!game.retry()?"Regroupez-vous au départ.":"Éloignez-vous ensemble du départ de 80 m minimum.";
        else help.text="Revenez ensemble à moins de 10 m du départ.";
    }
public:
    bool engaged()const{return game.engaged();}
    bool siteClosed(Ms now)const{return sample.available&&game.closed(sample.self,now);}
    std::optional<rally::Award> takeContract(){return game.takeContract();}
    void tick(unsigned slot,Ref player,Ref clone,bool safe,std::uint64_t now,
              const unsigned char* peer,unsigned char* out,const unsigned char* peerExt=nullptr,
              unsigned char* outExt=nullptr,Ms session=0){
        const auto keys=rally::keys.edges.exchange(0);
        if(!started)init();
        std::memset(out,0,32);
        if(outExt)std::memset(outExt,0,16);
        if(!enabled||slot>1)return;
        contractLink=peerExt&&outExt&&session;
        const bool present=safe&&valid(player)&&valid(clone)&&!same(player,clone);
        const bool changed=(valid(lastPlayer)&&!same(lastPlayer,player))||
                           (valid(lastClone)&&!same(lastClone,clone));
        if(!present||(changed&&game.engaged())){
            lastPlayer=player;lastClone=clone;
            sample.available=false;nextRead=0;
        }else if(now>=nextRead||keys||!same(lastPlayer,player)||!same(lastClone,clone)){
            lastPlayer=player;lastClone=clone;
            nextRead=now+((keys||game.engaged())?50:150);
            read(player,clone);
        }
        sample.up=sample.available&&(keys&1)!=0;
        sample.down=sample.available&&(keys&2)!=0;
        sample.contract=sample.available&&(keys&4)!=0;
        const auto epoch=game.revision();
        const bool settled=game.settled();
        game.update(slot,sample,now,peer,out,peerExt,outExt,session);
        if(keys||epoch!=game.revision())noticeUntil=0;
        if(sample.contract&&!game.engaged()&&!sample.down&&epoch==game.revision()){
            noticeUntil=now+4000;
            notice=slot?"Seul l’hôte peut choisir le lieu avec F2.":
                !contractLink?"Les deux PC doivent prendre en charge les contrats Duo.":
                game.closed(sample.self,now)?"Lieu déjà fouillé. Choisis un autre site à plus de 15 m.":
                game.retry()?"PgDn efface le point de reprise du défi précédent.":
                "Rapprochez-vous à moins de 10 m puis réessayez avec F2.";
        }
        if(epoch!=game.revision()){
            const auto* api=shvi::api();
            const char* const logs[]={"C22 rally: idle","C22 rally: confirm start","C22 rally: outbound",
                "C22 rally: return","C22 rally: success (free play only)","C22 rally: halted"};
            if(api->log)api->log(game.contract()?"C22 contract: phase change":game.countdown()?"C22 rally: joint countdown":
                                  game.finishing()?"C22 rally: waiting for clock receipt":logs[game.phase()]);
        }
        if(epoch!=game.revision()||keys||wasPaired!=game.paired()||settled!=game.settled()){
            nextText=0;showHint=now+11000;
        }
        wasPaired=game.paired();
        if(!sample.available||(!game.engaged()&&(!game.paired()||now>=showHint)))return;
        if(now>=nextText){caption(slot==0,now);nextText=now+100;}
        renderer.Draw(panel);renderer.Draw(line);renderer.Draw(title);renderer.Draw(help);
    }
};
