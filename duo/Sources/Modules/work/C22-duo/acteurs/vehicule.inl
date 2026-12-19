// SPDX-License-Identifier: GPL-3.0-or-later
// HNH C22-05. Seat numbering, driver actions and seat/leave adapters follow
// 4PlayersCoop 1.1.0, probe/story_probe.cpp. No automatic selection, spawn,
// claim, deletion, teleport, input synthesis, or write to the local player.
#include "vehicule_etat.hpp"

namespace voiture {
// A local opt-in edge, following the ScriptHook callback contract. Never
// call natives or retain a player reference on the input thread.
struct Selection {
    std::atomic<bool> down{false},edge{false};
    bool registered=false;
    static void event(U32 key,int press,void* context){
        if(key!=0x23||!context)return; // End / Fin
        auto& self=*static_cast<Selection*>(context);
        if(!self.down.exchange(press!=0)&&press)self.edge.store(true);
    }
};
static Selection selection;
class Hint {
    bool checked=false,enabled=false;
    Ms until=0;
    const char* last=nullptr;
    shvi::vi::EngineBackend renderer;
    shvi::ui::DrawCmd panel{},line{};
public:
    void show(Ms now,const char* text,bool warn=false,Ms duration=7000){
        if(!checked&&text){
            checked=true;
            const auto* api=shvi::api();
            enabled=api&&api->native_exists&&api->native_exists(shvi::vi::engine::UI_DRAW_TEXT)
                &&api->native_exists(shvi::vi::engine::UI_DRAW_RECT);
            panel.kind=shvi::ui::DrawCmd::Rect;panel.x=.232f;panel.y=.110f;
            panel.w=.536f;panel.h=.042f;panel.color={12,16,30,215};
            line.kind=shvi::ui::DrawCmd::Text;line.x=.5f;line.y=.118f;line.scale=.31f;
            line.font=shvi::ui::font::Regular;line.align=shvi::ui::Align::Center;
            line.text.reserve(164);
        }
        if(!enabled)return;
        if(text!=last){
            last=text;
            if(text){
                line.text=text;until=now+duration;
                if(warn)line.color={255,192,132,255};else line.color={115,241,222,255};
            }
        }
        if(text&&now<until){renderer.Draw(panel);renderer.Draw(line);}
    }
};
}
inline void voiture_keyboard(const shvi_api* api){
    if(api&&SHVI_API_HAS(api,keyboard_register)&&api->keyboard_register&&
       SHVI_API_HAS(api,world_get_all)&&api->world_get_all){
        voiture::selection.registered=api->keyboard_register(&voiture::Selection::event,&voiture::selection)==SHVI_OK;
        if(!voiture::selection.registered&&api->log)
            api->log("C22 ride: keyboard unavailable, choose from inside car");
    }
}

class Voiture {
    using Etat=voiture::Etat;
    using Ms=voiture::Ms;
    using U32=voiture::U32;
    static constexpr int conducteur=-1, passager=0;
    struct Seats {Ref driver{},front{};};
    struct Car {
        Ref ref{}; Etat sample{};
        Seats people{};
    };
    struct Scan {
        std::array<Ref,512> list{};
        int next=0,count=0;
        U32 ride=0,model=0;
        Ms until=0,throttle=0;
        Ref chosen{},ped{};
        void stop(){next=count=0;chosen={};}
    } scan;
    Ref car{},actor{},protagonist{};
    U32 ride=0,model=0,lastRide=0,peerRide=0;
    Ms candidateUntil=0,seatUntil=0,waitUntil=0,nextAction=0,nextLeave=0;
    bool bound=false,retiring=false,agreed=false,holdPose=false;
    bool checked=false,enabled=false;
    bool announced=false;
    voiture::Hint banner;
    Ms refusedUntil=0,stoppedUntil=0;
    int lastAction=-1;
    unsigned localRole=2;

    static void report(const char* msg){
        if(shvi::api()&&shvi::api()->log)shvi::api()->log(msg);
    }
    static bool capable(){
        const auto* api=shvi::api();
        if(!api||!api->native_exists)return false;
        for(const auto* name:{"IS_ENTITY_A_VEHICLE","GET_VEHICLE_PED_IS_USING",
            "IS_ENTITY_A_MISSION_ENTITY","IS_PED_SITTING_IN_VEHICLE",
            "GET_ENTITY_MODEL","GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS",
            "GET_PED_IN_VEHICLE_SEAT","IS_VEHICLE_SEAT_FREE","SET_PED_INTO_VEHICLE",
            "TASK_LEAVE_VEHICLE","TASK_VEHICLE_TEMP_ACTION","IS_PED_GETTING_INTO_A_VEHICLE",
            "IS_VEHICLE_ON_ALL_WHEELS","IS_VEHICLE_DRIVEABLE",
            "IS_THIS_MODEL_A_TRAIN","IS_THIS_MODEL_A_BOAT"}){
            if(!api->native_exists(shvi_engine_hash(name)))return false;
        }
        return true;
    }
    static bool usable(Ref v){
        return valid(v)&&A::DOES_ENTITY_EXIST(v)&&dispatched()&&A::IS_ENTITY_A_VEHICLE(v)
            &&dispatched()&&!A::IS_ENTITY_A_MISSION_ENTITY(v)&&dispatched();
    }
    static bool knownClone(Ref p,Ref k){
        if(!valid(k)||same(k,p)||!valid(p))return false;
        const Ref actual=A::PLAYER_PED_ID();
        if(!dispatched()||!same(p,actual)||!A::DOES_ENTITY_EXIST(k)||!dispatched()||
           A::IS_ENTITY_DEAD(k)||!dispatched())return false;
        const bool mission=A::IS_ENTITY_A_MISSION_ENTITY(k);
        return dispatched()&&(!mission||(A::DOES_ENTITY_BELONG_TO_THIS_SCRIPT(k)&&dispatched()));
    }
    static bool nearCar(Ref who,const Etat& e,float radius){
        Vec3 at=A::GET_ENTITY_COORDS(who,true);
        if(!dispatched()||!finite(at))return false;
        const float dx=at.x-e.x,dy=at.y-e.y;
        return dx*dx+dy*dy<=radius*radius&&std::abs(at.z-e.z)<3.f;
    }
    static bool seats(Ref v,Seats& result){
        const int n=A::GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS(v);
        if(!dispatched()||n<1||n>5)return false;
        result.driver=A::GET_PED_IN_VEHICLE_SEAT(v,conducteur);
        if(!dispatched())return false;
        result.front=A::GET_PED_IN_VEHICLE_SEAT(v,passager);
        if(!dispatched())return false;
        // Never invite a third occupant or displace one.
        for(int i=1;i<n;++i){
            const auto ped=A::GET_PED_IN_VEHICLE_SEAT(v,i);
            if(!dispatched()||valid(ped))return false;
        }
        return !(valid(result.driver)&&same(result.driver,result.front));
    }
    static bool sample(Ref v,Car& obs){
        if(!usable(v)||!A::IS_VEHICLE_DRIVEABLE(v,false,false)||!dispatched())return false;
        auto& e=obs.sample;
        e.model=A::GET_ENTITY_MODEL(v);
        if(!dispatched()||!e.model||!seats(v,obs.people))return false;
        const Vec3 at=A::GET_ENTITY_COORDS(v,true);
        if(!dispatched()||!finite(at))return false;
        const Vec3 f=A::GET_ENTITY_FORWARD_VECTOR(v);
        if(!dispatched()||!finite(f)||std::hypot(f.x,f.y)<.2f)return false;
        e.x=at.x;e.y=at.y;e.z=at.z;
        e.yaw=std::atan2(-f.x,f.y);
        e.speed=A::GET_ENTITY_SPEED(v);
        if(!dispatched()||!(e.speed>=0.f&&e.speed<=100.f))return false;
        obs.ref=v;
        return std::abs(e.x)<=30000.f&&std::abs(e.y)<=30000.f&&std::abs(e.z)<=30000.f;
    }
    static bool suitable(const Car& here) {
        return here.sample.speed<=.5f&&A::IS_VEHICLE_ON_ALL_WHEELS(here.ref)&&dispatched()
           && !A::IS_THIS_MODEL_A_TRAIN(here.sample.model)&&dispatched()
           && !A::IS_THIS_MODEL_A_BOAT(here.sample.model)&&dispatched();
    }
    // A user standing beside a matching parked car can explicitly pick it.
    // Never use ambient proximity as permission. A truncated enumeration,
    // a second eligible candidate or a stale scan invalidates the request.
    Ref choose(bool press,Ms now,const Etat& other){
        if(other.stage!=1||other.speed>.5f||other.ride<=lastRide){scan.stop();return {};}
        if(press&&now>=scan.throttle){
            scan.stop();scan.throttle=now+1200;
            if(!nearCar(protagonist,other,7.f))return {};
            const int limit=static_cast<int>(scan.list.size());
            const int n=shvi::world_get_all(SHVI_ENTITY_VEHICLE,scan.list.data(),limit);
            if(n<=0||n>=limit){report("C22 ride: vehicle list unavailable or truncated");return {};}
            scan.ped=protagonist;scan.ride=other.ride;scan.model=other.model;
            scan.count=n;scan.until=now+900;
        }
        if(!scan.count)return {};
        if(now>scan.until||!same(scan.ped,protagonist)||scan.model!=other.model||scan.ride!=other.ride){
            scan.stop();return {};
        }
        // Spread the one-shot query across simulation frames. No world scan
        // while walking or driving without a local End-key request.
        const int stop=(std::min)(scan.next+32,scan.count);
        for(;scan.next<stop;++scan.next){
            const auto v=scan.list[scan.next];
            if(!valid(v))continue;
            const auto type=A::GET_ENTITY_MODEL(v);
            if(!dispatched()){scan.stop();return {};}
            if(type!=other.model)continue;
            Car local;
            if(!sample(v,local)||!suitable(local)||valid(local.people.driver)||valid(local.people.front))
                continue;
            local.sample.ride=other.ride;
            if(!local.sample.aligned(other,false)||!nearCar(protagonist,local.sample,4.5f))continue;
            if(valid(scan.chosen)){scan.stop();report("C22 ride: ambiguous passenger choice");return {};}
            scan.chosen=v;
        }
        if(scan.next<scan.count)return {};
        const Ref picked=scan.chosen;scan.stop();return picked;
    }
    bool readyToSeat(const Etat& e,int seat) const {
        if(!knownClone(protagonist,actor)||!nearCar(actor,e,10.f)||
           A::IS_PED_IN_ANY_VEHICLE(actor,false,false,true)||!dispatched()||
           !usable(car)||!A::IS_VEHICLE_SEAT_FREE(car,seat)||!dispatched())return false;
        const auto occupant=A::GET_PED_IN_VEHICLE_SEAT(car,seat);
        return dispatched()&&!valid(occupant);
    }
    void clear(){
        if(bound)report("C22 ride: clone released");
        car={};actor={};protagonist={};ride=model=0;
        candidateUntil=seatUntil=waitUntil=nextAction=nextLeave=0;
        agreed=retiring=bound=announced=false;
        lastAction=-1;
    }
    bool pulse(Ms now,int action){
        if(action==0)return true;
        if(now<nextAction&&action==lastAction)return true;
        if(!knownClone(protagonist,actor)||!usable(car))return false;
        const Ref driver=A::GET_PED_IN_VEHICLE_SEAT(car,conducteur);
        if(!dispatched()||!same(driver,actor))return false;
        A::TASK_VEHICLE_TEMP_ACTION(actor,car,action,180);
        if(!dispatched())return false;
        nextAction=now+100;lastAction=action;
        return true;
    }
    void release(Ref p,Ref k,bool safe,Ms now){
        if(!bound){clear();return;}
        retiring=true;
        if(!safe||!valid(k))return;
        if(!same(k,actor)){clear();return;} // a replacement never inherits a trip
        if(!same(protagonist,p)||!knownClone(p,k))return;
        const bool aboard=A::IS_PED_IN_ANY_VEHICLE(k,false,false,true);
        if(!dispatched())return;
        if(!aboard){
            if(now>=seatUntil)clear();
            return;
        }
        if(!usable(car)||A::GET_ENTITY_MODEL(car)!=model||!dispatched())return;
        const Ref owner=A::GET_PED_IN_VEHICLE_SEAT(car,localRole?conducteur:passager);
        if(!dispatched()||!same(owner,k))return;
        const float speed=A::GET_ENTITY_SPEED(car);
        if(!dispatched()||!std::isfinite(speed)||speed<0)return;
        if(speed>.5f){
            if(localRole==1)pulse(now,1);
            return;
        }
        if(now<nextLeave)return;
        nextLeave=now+1000;
        A::TASK_LEAVE_VEHICLE(k,car,0,Ref{},0,0);
    }
    bool enter(Ms now,const Etat& e,int seat){
        if(bound)return now<seatUntil; // pending native confirmation, no repeated warp
        if(!readyToSeat(e,seat))return false;
        bound=true;seatUntil=now+850;
        A::SET_PED_INTO_VEHICLE(actor,car,seat);
        return dispatched();
    }
    void confirm(){
        if(!announced){report("C22 ride: both seats confirmed");announced=true;}
        agreed=true;
    }
    bool host(Ref actual,const Etat& other,Ms now,unsigned char* out){
        if(!valid(actual)||(valid(car)&&!same(car,actual)))return false;
        Car h;
        if(!sample(actual,h)||!same(h.people.driver,protagonist))return false;
        auto& e=h.sample;
        if(!valid(car)){
            if(!suitable(h)||valid(h.people.front)||lastRide==UINT32_MAX)return false;
            car=actual;ride=++lastRide;model=e.model;
            report("C22 ride: driver offering front seat");
        }
        if(model!=e.model)return false;
        e.ride=ride;e.stage=1;
        const bool boarding=other.stage==2&&e.aligned(other,agreed);
        if(valid(h.people.front)){
            if(!bound||!same(h.people.front,actor)||!boarding)return false;
            if(!A::IS_PED_SITTING_IN_VEHICLE(actor,car)||!dispatched())return false;
            e.stage=4;confirm();
        }else if(agreed)return false;
        else if(boarding){
            if(!enter(now,e,passager))return false;
        }else if(bound||e.speed>.5f)return false;
        e.encode(out);return true;
    }
    bool guest(Ref actual,const Etat& other,Ms now,unsigned char* out,bool press){
        if(!other.stage||other.speed>25.f)return false;
        if(!valid(car)){
            // Selection is local. No nearest-vehicle fallback or network lookup.
            if(other.stage!=1||other.ride<=lastRide)return false;
            const auto chosen=valid(actual)?actual:choose(press,now,other);
            if(!valid(chosen))return false;
            car=chosen;ride=other.ride;model=other.model;candidateUntil=now+15000;
        }
        if(other.ride!=ride||other.model!=model||(valid(actual)&&!same(actual,car)))return false;
        Car g;
        if(!sample(car,g))return false;
        auto& e=g.sample;e.ride=ride;e.stage=3;
        const bool travelling=agreed||(other.stage==4&&waitUntil&&bound);
        if(!e.aligned(other,travelling)||e.speed>28.f)return false;
        const Ref driver=g.people.driver,front=g.people.front;
        if(valid(front)&&!same(front,protagonist))return false;
        if(!bound){
            if(now>=candidateUntil||!suitable(g)||other.stage!=1)return false;
            if(valid(driver))return same(driver,protagonist)&&same(actual,car)&&!valid(front);
            if(!nearCar(protagonist,e,6.f))return false;
            if(!valid(actual)&&(A::IS_PED_IN_ANY_VEHICLE(protagonist,false,false,true)||!dispatched()))
                return true; // wait until the selecting player's exit has finished
            if(A::IS_PED_GETTING_INTO_A_VEHICLE(protagonist)||!dispatched())return true;
            if(!enter(now,e,conducteur))return false;
            lastRide=ride;candidateUntil=now+30000;
            return true;
        }
        if(!valid(driver))return !agreed&&now<seatUntil;
        if(!same(driver,actor)||!A::IS_PED_SITTING_IN_VEHICLE(actor,car)||!dispatched())return false;
        if(!valid(front)){
            if(agreed||waitUntil||other.stage!=1||now>=candidateUntil||
               !nearCar(protagonist,e,7.f)||!pulse(now,1))return false;
        }else{
            if(!same(actual,car)||!A::IS_PED_SITTING_IN_VEHICLE(protagonist,car)||!dispatched())return false;
            e.stage=2;
            if(!waitUntil)waitUntil=now+4500;
            if(other.stage==4){
                confirm();
                if(!pulse(now,voiture::action(e,other)))return false;
            }else if(agreed||now>=waitUntil||!pulse(now,1))return false;
        }
        e.encode(out);return true;
    }
public:
    bool attached() const {return bound||holdPose;}
private:
    void advance(unsigned slot,Ref p,Ref k,bool safe,Ms now,const unsigned char* peer,unsigned char* out){
        std::memset(out,0,48);
        const bool press=voiture::selection.edge.exchange(false);
        Etat other;
        const bool packet=slot<2&&Etat::decode(slot^1,peer,other);
        holdPose=slot==1&&packet&&other.stage!=0;
        peerRide=holdPose?other.ride:0;
        if(!checked){
            checked=true;enabled=capable();
            if(!enabled)report("C22 ride: native unavailable, vehicle sync disabled");
        }
        if(!enabled)return;
        if(!safe||!packet||retiring||!valid(k)||!valid(p)||same(p,k)||
           (valid(car)&&(!same(actor,k)||!same(protagonist,p)||slot!=localRole))){
            scan.stop();release(p,k,safe,now);return;
        }
        if(slot==1&&!other.stage&&!valid(car)){scan.stop();return;}
        const bool occupied=A::IS_PED_IN_ANY_VEHICLE(p,false,false,false);
        if(!dispatched()){release(p,k,safe,now);return;}
        if(!occupied&&!valid(car)&&(!slot||(!press&&!scan.count)))return;
        Ref actual{};
        if(occupied){
            scan.stop();
            actual=A::GET_VEHICLE_PED_IS_USING(p,false);
            if(!dispatched()||!valid(actual)||!A::IS_PED_SITTING_IN_VEHICLE(p,actual)||!dispatched()){
                release(p,k,safe,now);return;
            }
        }
        actor=k;protagonist=p;localRole=slot;
        const bool ok=slot?guest(actual,other,now,out,press):host(actual,other,now,out);
        if(!ok)release(p,k,safe,now);
    }
public:
    void tick(unsigned slot,Ref p,Ref k,bool safe,Ms now,const unsigned char* peer,unsigned char* out){
        const bool seen=bound&&!retiring,scanning=scan.count!=0;
        const Ms previous=scan.throttle;
        advance(slot,p,k,safe,now,peer,out);
        if(!safe||!peer||!valid(k)){banner.show(now,nullptr);return;}
        if(seen&&(!bound||retiring))stoppedUntil=now+4500;
        if((scanning||previous!=scan.throttle)&&!scan.count&&!valid(car))refusedUntil=now+3000;
        if(!enabled){
            if(holdPose)banner.show(now,"DUO   /   Véhicules indisponibles sur cette version.",true);
            return;
        }
        if(agreed&&!retiring)
            banner.show(now,"TRAJET DUO   /   Deux sièges confirmés. Roulez doucement en marche avant.",false,4200);
        else if(retiring||now<stoppedUntil)
            banner.show(now,"TRAJET DUO   /   Trajet interrompu. Arrêtez-vous et descendez.",true);
        else if(!slot&&out[0]==1)
            banner.show(now,"CONDUCTEUR   /   Reste à l’arrêt jusqu’à la confirmation des deux sièges.",false,15000);
        else if(slot&&out[0]==2)banner.show(now,"PASSAGER   /   En attente du conducteur…");
        else if(slot&&out[0]==3)
            banner.show(now,"PASSAGER   /   Monte à la place avant droite dans les 30 secondes.",false,30000);
        else if(slot&&valid(car)&&!bound)
            banner.show(now,"PASSAGER   /   Laisse la voiture à l’arrêt et sors pour céder le volant.");
        else if(slot&&scan.count)banner.show(now,"TRAJET DUO   /   Vérification de la voiture…");
        else if(slot&&holdPose&&now<refusedUntil)
            banner.show(now,"TRAJET DUO   /   Aucune voiture unique compatible. Vérifie le modèle et la position.",true);
        else if(slot&&holdPose&&!bound&&peerRide<=lastRide)
            banner.show(now,"TRAJET DUO   /   Le conducteur doit sortir puis reprendre le volant.",true);
        else if(slot&&holdPose&&!bound)
            banner.show(now,voiture::selection.registered?
                "PASSAGER   /   Près de la même voiture vide, appuie sur Fin puis monte côté passager.":
                "PASSAGER   /   Monte au volant de la même voiture à l’arrêt puis ressors.",false,15000);
        else banner.show(now,nullptr);
    }
};
