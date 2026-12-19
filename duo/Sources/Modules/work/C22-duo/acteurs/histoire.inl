// SPDX-License-Identifier: GPL-3.0-or-later
// Inside hnh_duo. No game controls, missions or saves are changed here.
#include "histoire_core.hpp"
namespace histoire06 {
struct Keys {
    std::atomic<unsigned> pressed{0},edges{0};
    std::atomic<bool> enabled{false};
    static void event(std::uint32_t key,int down,void* context){
        const unsigned bit=key==0x24?1u:key==0x2d?2u:0u; // Home, Insert
        if(!context||!bit)return;
        auto& self=*static_cast<Keys*>(context);
        if(!down){self.pressed.fetch_and(~bit);return;}
        if(!(self.pressed.fetch_or(bit)&bit))self.edges.fetch_or(bit);
    }
};
static Keys keys;
}
inline void histoire_keyboard(const shvi_api* api){
    if(api&&SHVI_API_HAS(api,keyboard_register)&&api->keyboard_register){
        histoire06::keys.enabled=api->keyboard_register(&histoire06::Keys::event,&histoire06::keys)==SHVI_OK;
    }
}
class Histoire {
    using Ms=histoire06::Ms;
    using Draw=shvi::ui::DrawCmd;
    histoire06::Agreement session;
    histoire06::Reading sample{};
    Ref lastPlayer{},lastClone{};
    Ms nextRead=0,nextText=0,showUntil=0;
    bool started=false,enabled=false,previousSafe=false,previousReady=false;
    bool load=false,switching=false,fadeIn=false,fadeOut=false;
    shvi::vi::EngineBackend renderer;
    Draw panel{},title{},help{};
    void init(){
        const auto* api=shvi::api();started=true;
        enabled=histoire06::keys.enabled&&api&&api->native_exists&&
            api->native_exists(shvi::vi::engine::UI_DRAW_TEXT)&&
            api->native_exists(shvi::vi::engine::UI_DRAW_RECT)&&
            shvi::native_exists("IS_SCREEN_FADED_IN")&&shvi::native_exists("IS_GAMEPLAY_CAM_RENDERING")&&
            shvi::native_exists("GET_ENTITY_COORDS");
        if(!enabled){
            if(api&&api->log)api->log("C22 story: unavailable, shared effects suspended");
            return;
        }
        load=shvi::native_exists("GET_IS_LOADING_SCREEN_ACTIVE");
        switching=shvi::native_exists("IS_PLAYER_SWITCH_IN_PROGRESS");
        fadeIn=shvi::native_exists("IS_SCREEN_FADING_IN");
        fadeOut=shvi::native_exists("IS_SCREEN_FADING_OUT");
        panel.kind=Draw::Rect;panel.x=.232f;panel.y=.207f;panel.w=.536f;panel.h=.068f;
        panel.color={12,16,30,215};
        title.kind=help.kind=Draw::Text;title.x=help.x=.50f;
        title.y=.213f;help.y=.241f;title.scale=.335f;help.scale=.30f;
        title.font=shvi::ui::font::Bold;help.font=shvi::ui::font::Regular;
        title.align=help.align=shvi::ui::Align::Center;
        help.color={247,247,255,255};title.text.reserve(164);help.text.reserve(172);
    }
    void read(Ref player,Ref clone,bool safe,bool changed){
        using namespace histoire06;
        sample={};
        if(!safe||!valid(player)||changed)sample.signals|=Unsafe;
        if(!valid(clone)||same(player,clone))sample.signals|=NoClone;
        auto observe=[&](bool state,unsigned char reason){
            if(!dispatched())sample.signals|=Unknown;
            else if(state)sample.signals|=reason;
        };
        // capture() already checks visibility and the camera while playable.
        // Query them here only to classify a neutral frame. Do not query
        // character positions during any transition or on unverified actors.
        if(!safe){
            observe(!A::IS_SCREEN_FADED_IN(),Fade);
            observe(!A::IS_GAMEPLAY_CAM_RENDERING(),OtherView);
        }
        if(load)observe(A::GET_IS_LOADING_SCREEN_ACTIVE(),Loading);
        if(switching)observe(A::IS_PLAYER_SWITCH_IN_PROGRESS(),Switching);
        if(fadeIn)observe(A::IS_SCREEN_FADING_IN(),Fade);
        if(fadeOut)observe(A::IS_SCREEN_FADING_OUT(),Fade);
        if(sample.signals)return;
        const Vec3 me=A::GET_ENTITY_COORDS(player,true);
        if(!dispatched()||!finite(me)){sample.signals|=Unknown;return;}
        const Vec3 other=A::GET_ENTITY_COORDS(clone,true);
        if(!dispatched()||!finite(other)){sample.signals|=Unknown;return;}
        sample.self={me.x,me.y,me.z};sample.clone={other.x,other.y,other.z};
        if(!finitePoint(sample.self)||!finitePoint(sample.clone))sample.signals|=Unknown;
    }
    void caption(bool host){
        using namespace histoire06;
        const auto p=session.state();
        char buffer[164]{};
        title.color={115,241,222,255};
        if(!session.ready()){
            title.text="DUO   /   Échanges de combat suspendus";
            const unsigned reason=sample.signals|session.remoteSignals();
            help.text=(reason&Switching)?"Changement de personnage en cours.":
                (reason&Loading)?"Chargement en cours. Attendez votre partenaire.":
                (reason&(Fade|OtherView))?"Transition en cours. Attendez le retour en jeu.":
                "Rapprochez-vous et attendez la présence des deux personnages.";
            return;
        }
        if(p==Free){
            if(session.freeRoam()){
                title.text="DUO   /   Les deux joueurs déclarent être en jeu libre";
                help.text=host?"Inser retire ton accord. Début propose un repère de scénario.":
                    "Inser retire ton accord. Signale à l’hôte tout début de mission.";
            }else if(session.attested()){
                title.text="DUO   /   Dégâts partagés suspendus";
                help.text="Attends que ton ami confirme le jeu libre avec Inser. Inser annule ton accord.";
            }else{
                title.text=session.otherAttested()?"DUO   /   Ton ami a déclaré être en jeu libre":"DUO   /   Dégâts partagés suspendus";
                help.text=host?"Jeu libre uniquement, chacun presse Inser. Début propose le scénario.":
                    "Inser seulement si tu es en jeu libre. En mission, attends la proposition.";
            }
            return;
        }
        const bool interrupted=session.intent()==Interrupted||session.intent()==Reject;
        const char* state=interrupted?"Tirs suspendus":p==Offer?"Comparez les objectifs":
           p==Together?"Accord manuel":p==Suspended?"Interruption":p==Different?"Désaccord":"Fin du suivi";
        std::snprintf(buffer,sizeof(buffer),"SCÉNARIO   /   Repère manuel %u   •   %s",unsigned(session.number()),state);
        title.text=buffer;
        if(p!=Together||interrupted)title.color={255,194,132,255};
        if(interrupted){
            help.text="En attente de l’hôte. Vérifiez vos objectifs et votre position.";
        }else if(p==Leaving){
            help.text=host?"Ton ami doit confirmer avec Inser. Début annule la sortie du suivi.":
                session.intent()==Accept?"Fin du suivi confirmée. Attends l’hôte.":"Inser confirme la fin du suivi. Aucune sauvegarde partagée.";
        }else if(!session.sameState()){
            help.text="En attente du partenaire. Échanges de combat suspendus.";
        }else if(p==Together){
            help.text=host?"Début propose le repère suivant. Inser signale un écart. Histoire locale.":
                "Histoire locale. Si ton objectif change ou diffère, presse Inser.";
        }else if(!session.close()){
            help.text="Regroupez-vous à 15 m maximum sur le même niveau. Tirs suspendus.";
        }else if(p==Offer){
            help.text=host?"Énonce ton objectif. Ton ami confirme par Début ou refuse par Inser.":
                session.intent()==Accept?"Accord envoyé. Inser signale un écart.":
                "Même objectif que l’hôte ? Début confirme. Inser signale un écart.";
        }else{
            help.text=host?"Début repropose ce repère. Inser demande la fin du suivi.":
                "Comparez vos objectifs. Attends une proposition de l’hôte.";
        }
    }
public:
    bool canFight()const{return enabled&&session.canFight();}
    bool freeRoam()const{return enabled&&session.freeRoam();}
    void tick(unsigned slot,Ref player,Ref clone,bool safe,std::uint64_t now,
              const unsigned char* peer,unsigned char* out){
        using namespace histoire06;
        const auto presses=keys.edges.exchange(0);
        std::memset(out,0,32);
        if(!started)init();
        if(!enabled)return;
        const bool replaced=(valid(lastPlayer)&&!same(player,lastPlayer))||
                            (valid(lastClone)&&!same(clone,lastClone));
        if(presses||now>=nextRead||safe!=previousSafe||!same(lastPlayer,player)||!same(lastClone,clone)){
            read(player,clone,safe,replaced);
            lastPlayer=player;lastClone=clone;previousSafe=safe;
            nextRead=now+((session.state()!=Free||session.attested()||presses||replaced)?60:160);
        }
        sample.home=bool(presses&1);sample.insert=bool(presses&2);
        const auto revision=session.revision();
        const auto consent=session.attested(),other=session.otherAttested();
        session.update(slot,sample,now,peer,out);
        const bool refresh=revision!=session.revision()||consent!=session.attested()||
                           other!=session.otherAttested()||previousReady!=session.ready();
        if(refresh||presses){showUntil=now+12000;nextText=0;}
        previousReady=session.ready();
        if(revision!=session.revision()){
            const auto* api=shvi::api();
            const char* const logs[]={"C22 story: tracking off","C22 story: compare objectives",
                "C22 story: manual agreement only","C22 story: suspended",
                "C22 story: disagreement","C22 story: stop pending"};
            if(api->log)api->log(logs[session.state()]);
        }
        if(!safe||(sample.signals&(Fade|Loading|Switching|OtherView)))return;
        if(session.state()==Free&&now>=showUntil)return;
        if(now>=nextText){caption(slot==0);nextText=now+120;}
        renderer.Draw(panel);renderer.Draw(title);renderer.Draw(help);
    }
};
