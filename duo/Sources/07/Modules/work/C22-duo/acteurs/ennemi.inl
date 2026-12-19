// SPDX-License-Identifier: GPL-3.0-or-later
// Included inside hnh_duo. Selection is exclusively local and explicit.
// Never writes to a ped. Display labels are local templates with bounded observations.
#include "ennemi_etat.hpp"
#include "ennemi_piste.hpp"

namespace cible06 {
struct Key {
    std::atomic<bool> down{false},edge{false};
    bool registered=false;
    static void event(U32 k,int press,void* context){
        if(!context||k!=0x2e)return; // Delete / Suppr
        auto& self=*static_cast<Key*>(context);
        if(!self.down.exchange(press!=0)&&press)self.edge.store(true);
    }
};
static Key key;
class Hint {
    shvi::vi::EngineBackend renderer;
    shvi::ui::DrawCmd panel{},line{};
    bool checked=false,enabled=false;
    const char* text=nullptr;
    Ms until=0;
public:
    void draw(Ms now,const char* s,Ms duration,bool caution=false){
        if(!checked&&s){
            checked=true;
            const auto* api=shvi::api();
            enabled=api&&api->native_exists&&api->native_exists(shvi::vi::engine::UI_DRAW_TEXT)
               &&api->native_exists(shvi::vi::engine::UI_DRAW_RECT);
            panel.kind=shvi::ui::DrawCmd::Rect;panel.x=.232f;panel.y=.157f;
            panel.w=.536f;panel.h=.042f;panel.color={12,16,30,215};
            line.kind=shvi::ui::DrawCmd::Text;line.x=.5f;line.y=.165f;line.scale=.305f;
            line.font=shvi::ui::font::Regular;line.align=shvi::ui::Align::Center;
            line.text.reserve(164);
        }
        if(!enabled)return;
        if(s!=text){
            text=s;
            if(s){
                until=now+duration;line.text=s;
                if(caution)line.color={255,192,132,255};else line.color={115,241,222,255};
            }
        }
        if(text&&now<until){renderer.Draw(panel);renderer.Draw(line);}
    }
};
}
inline void ennemi_keyboard(const shvi_api* api){
    if(api&&SHVI_API_HAS(api,keyboard_register)&&api->keyboard_register){
        cible06::key.registered=api->keyboard_register(&cible06::Key::event,&cible06::key)==SHVI_OK;
        if(!cible06::key.registered&&api->log)api->log("C22 duel: local opt-in control unavailable");
    }
}
class Ennemi {
    using U32=cible06::U32;
    using Ms=cible06::Ms;
    using Mark=cible06::Mark;
    struct Identity {
        Ref ref{},p{},k{};
        U32 group=0,pop=0;
        Mark coords{};
        bool sameKey(const Identity& b)const{
            return same(ref,b.ref)&&same(p,b.p)&&same(k,b.k)&&
                   coords.model==b.coords.model&&group==b.group&&pop==b.pop;
        }
    };
    struct Survey {
        std::array<Ref,512> list{};
        int next=0,count=0,occurrences=0;
        Ms until=0;
        U32 invitation=0;
        bool active()const{return count>0;}
        void clear(){count=next=occurrences=0;until=0;invitation=0;}
    } scan;
    cible06::Hint hud;
    cible06::Observer observer;
    cible06::Reticle reticle;
    cible06::Track hostTrack;
    Ms nextGuide=0;
    U32 guideRound=0;
    int guidance=0;
    cible06::Duel duel;
    Identity pinned{};
    Ms last=0,retry=0,warnUntil=0;
    unsigned role=2;
    bool checked=false,supported=false;
    const char* warning=nullptr;

    static bool capable(){
        const auto* api=shvi::api();
        if(!cible06::key.registered||!api||!api->native_exists||
           !SHVI_API_HAS(api,world_get_all)||!api->world_get_all)return false;
        for(const auto* name:{"PLAYER_PED_ID","GET_PLAYER_INDEX","IS_PLAYER_FREE_AIMING",
            "GET_ENTITY_PLAYER_IS_FREE_AIMING_AT","IS_PLAYER_FREE_AIMING_AT_ENTITY",
            "DOES_ENTITY_EXIST","IS_ENTITY_A_PED","IS_ENTITY_A_MISSION_ENTITY",
            "IS_ENTITY_VISIBLE","IS_PED_HUMAN","IS_PED_A_PLAYER","IS_PED_FLEEING",
            "IS_PED_IN_ANY_VEHICLE","IS_PED_IN_COMBAT","IS_PED_DEAD_OR_DYING",
            "_GET_PERSCHAR_INDEX_FROM_PED_INDEX","GET_ENTITY_MODEL",
            "GET_PED_RELATIONSHIP_GROUP_HASH","GET_ENTITY_POPULATION_TYPE","GET_ENTITY_COORDS"})
            if(!api->native_exists(shvi_engine_hash(name)))return false;
        return true;
    }
    static bool aimed(Ref& candidate){
        const auto id=A::GET_PLAYER_INDEX();
        if(!dispatched()||id<0||!A::IS_PLAYER_FREE_AIMING(id)||!dispatched())return false;
        // The same ABI and caller-owned output as 4PlayersCoop 1.1.0,
        // probe/story_probe.cpp. Never accept an entity from the network.
        Ref here{};
        if(!A::GET_ENTITY_PLAYER_IS_FREE_AIMING_AT(id,shvi_p2u(&here))||
           !dispatched()||!valid(here)||!A::IS_PLAYER_FREE_AIMING_AT_ENTITY(id,here)||!dispatched())return false;
        candidate=here;return true;
    }
    static bool closeTo(Ref who,const Mark& target,float radius){
        const Vec3 at=A::GET_ENTITY_COORDS(who,true);
        if(!dispatched()||!finite(at))return false;
        const float dx=at.x-target.x,dy=at.y-target.y,dz=at.z-target.z;
        return dx*dx+dy*dy+dz*dz<=radius*radius;
    }
    static bool hostile(Ref t,Ref p,Ref k){
        const bool attacking=A::IS_PED_IN_COMBAT(t,p);
        if(!dispatched())return false;
        return attacking||(A::IS_PED_IN_COMBAT(t,k)&&dispatched());
    }
    static bool observe(Ref p,Ref k,Ref t,Identity& r){
        if(!valid(p)||!valid(k)||!valid(t)||same(p,k)||same(t,p)||same(t,k))return false;
        const Ref actual=A::PLAYER_PED_ID();
        if(!dispatched()||!same(p,actual))return false;
        for(Ref who:{p,k,t}){
            if(!A::DOES_ENTITY_EXIST(who)||!dispatched()||!A::IS_ENTITY_A_PED(who)||!dispatched()||
               A::IS_PED_DEAD_OR_DYING(who,true)||!dispatched()||
               A::IS_PED_IN_ANY_VEHICLE(who,false,false,true)||!dispatched())return false;
        }
        if(!A::IS_PED_HUMAN(t)||!dispatched()||
           A::IS_PED_A_PLAYER(t)||!dispatched()||A::IS_ENTITY_A_MISSION_ENTITY(t)||!dispatched()||
           A::IS_PED_FLEEING(t)||!dispatched()||
           !A::IS_ENTITY_VISIBLE(t)||!dispatched())return false;
        const Ref persistent=A::_GET_PERSCHAR_INDEX_FROM_PED_INDEX(t);
        if(!dispatched()||valid(persistent)||!hostile(t,p,k))return false;
        r.p=p;r.k=k;r.ref=t;
        r.group=A::GET_PED_RELATIONSHIP_GROUP_HASH(t);
        if(!dispatched()||!r.group)return false;
        r.pop=A::GET_ENTITY_POPULATION_TYPE(t);
        if(!dispatched()||!r.pop)return false;
        r.coords.model=A::GET_ENTITY_MODEL(t);
        if(!dispatched()||!r.coords.model)return false;
        const auto at=A::GET_ENTITY_COORDS(t,true);
        if(!dispatched()||!finite(at))return false;
        r.coords.x=at.x;r.coords.y=at.y;r.coords.z=at.z;
        return r.coords.validPoint()&&closeTo(p,r.coords,42.f)&&closeTo(k,r.coords,50.f);
    }
    // A one-shot census only after a local key edge. It never picks a
    // target. It can only veto an ambiguous local selection.
    bool startSurvey(Ref p,Ref k,const Mark& peer,Ms now){
        Ref t{};
        if(!aimed(t)||!observe(p,k,t,pinned))return false;
        if(role==1){
            auto chosen=pinned.coords;chosen.round=peer.round;
            if(peer.stage!=1||peer.round<=duel.closed||!chosen.matches(peer,false))return false;
        }
        const int cap=static_cast<int>(scan.list.size());
        const int count=shvi::world_get_all(SHVI_ENTITY_PED,scan.list.data(),cap);
        if(count<=0||count>=cap)return false;
        scan.clear();scan.count=count;scan.until=now+1000;scan.invitation=peer.round;
        return true;
    }
    bool advanceSurvey(const Mark& peer,Ms now){
        if(now>scan.until||(role==1&&(peer.stage!=1||peer.round!=scan.invitation)))return false;
        Ref aimedAt{};
        if(!aimed(aimedAt)||!same(aimedAt,pinned.ref))return false;
        const int end=(std::min)(scan.next+32,scan.count);
        for(;scan.next<end;++scan.next){
            Ref t=scan.list[scan.next];
            if(!valid(t))continue;
            if(same(t,pinned.ref)){++scan.occurrences;continue;}
            if(same(t,pinned.p)||same(t,pinned.k))continue;
            const auto model=A::GET_ENTITY_MODEL(t);
            if(!dispatched())return false;
            if(model!=pinned.coords.model)continue;
            const auto at=A::GET_ENTITY_COORDS(t,true);
            if(!dispatched()||!finite(at))return false;
            Mark candidate{};
            candidate.x=at.x;candidate.y=at.y;candidate.z=at.z;
            if(candidate.d2(pinned.coords)<=16.f)return false;
        }
        if(scan.next<scan.count)return true;
        if(scan.occurrences!=1||!duel.start(role,pinned.coords,peer,now))return false;
        scan.clear();
        return true;
    }
    void close(){
        if(duel.paired&&shvi::api()&&shvi::api()->log)shvi::api()->log("C22 duel: target released");
        duel.close();scan.clear();pinned={};reticle.clear();observer.reset();hostTrack.reset();
        nextGuide=0;guideRound=0;guidance=0;
    }
    void refuse(Ms now,const char* why){
        close();warning=why;warnUntil=now+2500;
    }
    void caption(Ms now,const Mark& peer){
        if(now<warnUntil&&warning)hud.draw(now,warning,2500,true);
        else if(duel.paired)hud.draw(now,"DUO   /   Cible hostile commune confirmée. Suppr annule.",4000);
        else if(scan.active())hud.draw(now,"DUO   /   Garde la cible en joue pendant la vérification.",1200);
        else if(duel.sent.stage==1)hud.draw(now,"DUO   /   L’invité doit viser le même adversaire et appuyer sur Suppr.",12000);
        else if(duel.sent.stage)hud.draw(now,"DUO   /   Vérification de la cible sur les deux PC…",12000);
        else if(role==1&&peer.stage==1&&peer.round>duel.closed)
            hud.draw(now,"DUO   /   Vise le même adversaire que l’hôte et appuie sur Suppr.",12000);
        else hud.draw(now,nullptr,0);
    }
    void locate(Ref p,Ref k,Ms now,const Mark& peer){
        const bool preview=role==1&&peer.stage==1&&peer.round>duel.closed&&!duel.paired;
        if(!preview&&!confirmed()){reticle.clear();hostTrack.reset();guideRound=0;return;}
        const auto& host=role?peer:duel.sent;
        const auto& guest=role?duel.sent:peer;
        hostTrack.accept(host,now);
        if(preview&&(now>=nextGuide||guideRound!=host.round)){
            // Read only the guest's own voluntary aim at 8 Hz. A hint
            // cannot reserve an entity, choose the closest one, or replace
            // the two-sided opt-in and ambiguity checks after Suppr.
            nextGuide=now+125;guideRound=host.round;guidance=0;
            Ref t{};
            if(aimed(t)){
                Identity candidate{};
                guidance=4;
                if(observe(p,k,t,candidate)){
                    candidate.coords.round=host.round;
                    if(candidate.coords.matches(host,false))guidance=3;
                }
            }
        }
        reticle.draw(p,now,hostTrack.view(now),guest,preview?guidance:(synchronized()?1:2));
    }
public:
    bool confirmed()const{return duel.paired&&valid(pinned.ref);}
    Ref target()const{return confirmed()?pinned.ref:Ref{};}
    U32 generation()const{return confirmed()?duel.sent.round:0;}
    bool synchronized()const{
        if(!confirmed()||!duel.sent.matches(duel.received,true))return false;
        const auto& a=duel.sent.motion;
        const auto& b=duel.received.motion;
        if((a.flags&cible06::Velocity)&&(b.flags&cible06::Velocity)&&
           std::hypot(a.vx-b.vx,a.vy-b.vy)>6.f)return false;
        return true;
    }
    bool commonVitals(int& hostHp,int& guestHp,int& maximum)const{
        hostHp=guestHp=maximum=0;
        if(!synchronized())return false;
        const auto& host=role?duel.received.motion:duel.sent.motion;
        const auto& guest=role?duel.sent.motion:duel.received.motion;
        if(!(host.flags&cible06::Vitals)||!(guest.flags&cible06::Vitals)||host.maxHp!=guest.maxHp)return false;
        hostHp=host.hp;guestHp=guest.hp;maximum=host.maxHp;
        return true;
    }
    bool recheck(Ref player,Ref clone)const{
        Identity fresh{};
        return synchronized()&&observe(player,clone,pinned.ref,fresh)&&fresh.sameKey(pinned)&&
            fresh.coords.d2(pinned.coords)<=.25f&&fresh.coords.d2(duel.received)<=9.f;
    }
    bool witness(Ref player,Ref clone,Vec3* point=nullptr)const{
        Ref here{};
        if(!recheck(player,clone)||!aimed(here)||!same(here,pinned.ref))return false;
        if(point)*point=Vec3{pinned.coords.x,pinned.coords.y,pinned.coords.z};
        return true;
    }
    // Called at most once per proposed local correction. No permission is
    // inherited from a stale survey, and a new lookalike always vetoes it.
    bool authorise(Ref player,Ref clone,Vec3* point=nullptr)const{
        if(!witness(player,clone))return false;
        std::array<Ref,512> refs{};
        const int cap=static_cast<int>(refs.size());
        const int count=shvi::world_get_all(SHVI_ENTITY_PED,refs.data(),cap);
        if(count<=0||count>=cap)return false;
        int matches=0;
        for(int i=0;i<count;++i){
            const auto ped=refs[i];
            if(!valid(ped)||same(ped,player)||same(ped,clone))continue;
            if(same(ped,pinned.ref)){if(++matches!=1)return false;continue;}
            const auto model=A::GET_ENTITY_MODEL(ped);
            if(!dispatched())return false;
            if(model!=pinned.coords.model)continue;
            const auto at=A::GET_ENTITY_COORDS(ped,true);
            if(!dispatched()||!finite(at))return false;
            Mark candidate{};
            candidate.x=at.x;candidate.y=at.y;candidate.z=at.z;
            if(candidate.d2(pinned.coords)<=16.f||candidate.d2(duel.received)<=16.f)return false;
        }
        return matches==1&&witness(player,clone,point);
    }
    void tick(unsigned slot,Ref player,Ref clone,bool safe,Ms now,const unsigned char* peer,unsigned char* out){
        std::memset(out,0,48);
        const bool press=cible06::key.edge.exchange(false);
        if(!checked){
            checked=true;supported=capable();
            if(supported){observer.init();reticle.init();}
            if(!supported&&shvi::api()&&shvi::api()->log)
                shvi::api()->log("C22 duel: required capability unavailable");
        }
        Mark other{};
        const bool active=scan.active()||duel.sent.stage;
        if(slot>=2||!safe||!valid(player)||!valid(clone)||same(player,clone)||
           !Mark::decode(slot^1,peer,other)||(active&&(slot!=role||now<last||now-last>350))){
            close();hud.draw(now,nullptr,0);warnUntil=0;return;
        }
        const Ms dt=active?now-last:0;
        last=now;role=slot;
        if(!supported){
            if(press)refuse(now,"DUO   /   Sélection locale indisponible sur ce poste.");
            if(now<warnUntil)hud.draw(now,warning,2500,true);
            return;
        }
        if(press&&active){
            refuse(now,"DUO   /   Sélection annulée.");caption(now,other);return;
        }
        if(!active){
            if(!press||now<retry){caption(now,other);locate(player,clone,now,other);return;}
            retry=now+900;warnUntil=0;
            if(!startSurvey(player,clone,other,now)){
                refuse(now,"DUO   /   Vise en jeu libre un ennemi à pied qui attaque votre équipe.");
                caption(now,other);return;
            }
        }else{
            Identity sample{};
            const float allowed=.65f+.015f*static_cast<float>(dt);
            if(!observe(player,clone,pinned.ref,sample)||!sample.sameKey(pinned)||
               sample.coords.d2(pinned.coords)>allowed*allowed){
                refuse(now,"DUO   /   Cible perdue ou protégée. Sélection interrompue.");
                caption(now,other);return;
            }
            pinned=sample;
        }
        if(scan.active()&&!advanceSurvey(other,now)){
            refuse(now,"DUO   /   Cible ambiguë ou visée perdue. Attends un adversaire isolé.");
            caption(now,other);return;
        }
        if(duel.sent.stage){
            duel.sent.x=pinned.coords.x;duel.sent.y=pinned.coords.y;duel.sent.z=pinned.coords.z;
            observer.read(pinned.ref,duel.sent,now);
            const bool was=duel.paired;
            if(!duel.step(slot,other,now)){
                refuse(now,"DUO   /   Cibles différentes ou délai dépassé. L’hôte peut recommencer.");
                caption(now,other);return;
            }
            if(!was&&duel.paired&&shvi::api()&&shvi::api()->log)
                shvi::api()->log("C22 duel: target confirmed locally");
            duel.sent.encode(out);
        }
        caption(now,other);locate(player,clone,now,other);
    }
};
