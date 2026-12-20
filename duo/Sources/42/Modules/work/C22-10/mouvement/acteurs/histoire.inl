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
    bool cinema=false,waypoint=false,forward=false;
    histoire06::Goal candidate{};
    Ms candidateSince=0;
    const char* heading="";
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
        cinema=shvi::native_exists("IS_CINEMATIC_CAM_RENDERING");
        waypoint=shvi::native_exists("IS_WAYPOINT_ACTIVE")&&shvi::native_exists("_GET_WAYPOINT_COORDS");
        forward=shvi::native_exists("GET_ENTITY_FORWARD_VECTOR");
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
        if(cinema)observe(A::IS_CINEMATIC_CAM_RENDERING(),OtherView);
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
    // A pin is a voluntary rendezvous, never a title goal. The optional
    // coordinate helper has lower confidence. Read twice and let both users
    // confirm, or fall back to the existing manual agreement without a pin.
    void readMap(unsigned slot,Ref player,Ms now){
        using namespace histoire06;
        heading="";
        if(sample.signals){candidate={};return;}
        const auto goal=session.destination();
        if(goal.set()&&forward&&session.state()==Together&&!session.completed()){
            const auto v=A::GET_ENTITY_FORWARD_VECTOR(player);
            if(dispatched()&&finite(v)){
                const float dx=goal.x-sample.self.x,dy=goal.y-sample.self.y;
                const float length=std::sqrt((dx*dx+dy*dy)*(v.x*v.x+v.y*v.y));
                if(length>1.f){
                    const float cosine=(dx*v.x+dy*v.y)/length;
                    heading=cosine>.88f?"devant":cosine<-.88f?"derrière":
                        v.x*dy-v.y*dx>0?"à gauche":"à droite";
                }
            }
        }
        const auto p=session.state();
        const bool proposing=!slot&&(p==Free||(p==Together&&(!goal.set()||session.completed()))||
            ((p==Suspended||p==Different)&&!session.checkpoint()));
        const bool comparing=slot&&p==Offer&&goal.set();
        if(!waypoint||!(proposing||comparing)){candidate={};return;}
        const bool active=A::IS_WAYPOINT_ACTIVE();
        if(!dispatched()||!active){candidate={};return;}
        const auto point=A::_GET_WAYPOINT_COORDS();
        if(!dispatched()||!finite(point)){candidate={};return;}
        const Goal mark=quantize(point.x,point.y);
        if(!mark.set()){candidate={};return;}
        if(!candidate.matches(mark,2.f)||now<candidateSince){
            candidate=mark;candidateSince=now;
        }
        if(now-candidateSince<50){sample.pending=true;return;}
        sample.waypoint=candidate;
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
                title.text="DUO   /   Jeu libre confirmé à deux";
                help.text=host?"Inser retire ton accord. Début propose un repère de scénario.":
                    "Inser retire ton accord. Signale à l’hôte tout début de mission.";
            }else if(session.attested()){
                title.text="DUO   /   Dégâts partagés suspendus";
                help.text="Attends que ton ami confirme le jeu libre avec Inser. Inser annule ton accord.";
            }else{
                title.text=session.otherAttested()?"DUO   /   Ton ami a déclaré être en jeu libre":"DUO   /   Dégâts partagés suspendus";
                help.text=host?"Inser à deux en jeu libre pour les dégâts et l’heure. Début propose le scénario.":
                    "Inser en jeu libre pour les dégâts et l’heure. En mission, attends la proposition.";
            }
            if(host&&sample.pending)help.text="Vérification du point sur ta carte. Réessaie Début dans un instant.";
            else if(host&&sample.waypoint.set()){
                const auto d=unsigned(std::sqrt(sample.waypoint.squared(sample.self)));
                std::snprintf(buffer,sizeof(buffer),"Début propose ton point à %u m. Inser reste réservé au jeu libre.",d);
                help.text=buffer;
            }
            return;
        }
        const bool interrupted=session.intent()==Interrupted||session.intent()==Reject;
        const char* state=interrupted?"Tirs suspendus":p==Offer?"Comparez les objectifs":
           p==Together?"Accord manuel":p==Suspended?"Interruption":p==Different?"Désaccord":"Fin du suivi";
        std::snprintf(buffer,sizeof(buffer),"SCÉNARIO   /   Repère manuel %u   •   %s",unsigned(session.number()),state);
        title.text=buffer;
        const auto goal=session.destination();
        if(goal.set()&&!interrupted&&(p==Offer||p==Together)){
            std::snprintf(buffer,sizeof(buffer),"RENDEZ-VOUS %u   /   %u m %s   •   X %d   Y %d",
                unsigned(session.number()),unsigned(std::sqrt(goal.squared(sample.self))),
                heading,int(goal.x),int(goal.y));
            title.text=buffer;
        }
        if(p!=Together||interrupted)title.color={255,194,132,255};
        if(interrupted){
            help.text="En attente de l’hôte. Vérifiez vos objectifs et votre position.";
        }else if(p==Leaving){
            help.text=host?"Ton ami doit confirmer avec Inser. Début annule la sortie du suivi.":
                session.intent()==Accept?"Fin du suivi confirmée. Attends l’hôte.":"Inser confirme la fin du suivi. Aucune sauvegarde partagée.";
        }else if(!session.sameState()){
            help.text="En attente du partenaire. Échanges de combat suspendus.";
        }else if(p==Together&&goal.set()){
            if(session.completed()){
                help.text=host?"Arrivée confirmée à deux. Début propose la suite. Histoire locale.":
                    "Arrivée confirmée à deux. L’hôte peut proposer la suite. Histoire locale.";
            }else if(session.checkedIn()){
                help.text="Attends la confirmation de ton ami. Restez ensemble sur place.";
            }else if(session.atGoal()){
                help.text="Chacun confirme l’arrivée avec Début. Inser signale un écart.";
            }else{
                help.text="Restez groupés une seconde à 18 m du point. Inser signale un écart.";
            }
        }else if(p==Together){
            help.text=host?"Début propose le repère suivant. Inser signale un écart. Histoire locale.":
                "Histoire locale. Si ton objectif change ou diffère, presse Inser.";
        }else if(!session.close()){
            help.text="Regroupez-vous à 15 m maximum sur le même niveau. Tirs suspendus.";
        }else if(p==Offer){
            help.text=!host&&sample.pending?"Vérification de ta carte. Réessaie Début dans un instant.":
                !host&&goal.set()&&sample.waypoint.set()&&!goal.matches(sample.waypoint)?
                "Points différents. Retire ton point ou signale l’écart avec Inser.":
                host?"Énonce ton objectif. Ton ami confirme par Début ou refuse par Inser.":
                session.intent()==Accept?"Accord envoyé. Inser signale un écart.":
                "Même objectif que l’hôte ? Début confirme. Inser signale un écart.";
        }else{
            help.text=host&&session.checkpoint()?"Début reprend le dernier accord. Inser demande la fin du suivi.":
                host?"Début repropose ce repère. Inser demande la fin du suivi.":
                "Comparez vos objectifs. Attends une proposition de l’hôte.";
        }
    }
public:
    // A rendezvous counts only after local arrival and two explicit confirmations.
    std::uint32_t completedEpoch()const{
        return enabled&&session.completed()&&session.sameState()&&session.state()==histoire06::Together?
            session.revision():0;
    }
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
            readMap(slot,player,now);
            lastPlayer=player;lastClone=clone;previousSafe=safe;
            nextRead=now+((session.state()!=Free||session.attested()||presses||replaced)?60:160);
        }
        sample.home=bool(presses&1);sample.insert=bool(presses&2);
        const auto revision=session.revision();
        const auto consent=session.attested(),other=session.otherAttested();
        const bool arrived=session.completed();
        session.update(slot,sample,now,peer,out);
        if(!arrived&&session.completed()){
            const auto* api=shvi::api();
            if(api->log)api->log("C22 story: rendezvous confirmed by both players, no story write");
        }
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
