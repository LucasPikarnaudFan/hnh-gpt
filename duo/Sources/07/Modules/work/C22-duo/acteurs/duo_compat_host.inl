// SPDX-License-Identifier: GPL-3.0-or-later
// Included in the existing story_probe anonymous namespace. The dedicated
// two-player build never runs the menu, input routing or camera loop.
namespace hnh_duo {
using Lease=c22::Lease;
using Tick=c22::duo::Tick;
using State=c22::State;

bool supported(){
    const auto* api=shvi::api();
    if(!api||!api->script_wait||!api->native_exists||
       !SHVI_API_HAS(api,script_object_unpin)||!api->script_object_pin||!api->script_object_unpin)return false;
    for(const char* name:{"PLAYER_PED_ID","GET_PLAYER_INDEX","IS_PLAYER_PLAYING",
        "GET_ENTITY_COORDS","GET_ENTITY_SPEED","GET_ENTITY_FORWARD_VECTOR",
        "IS_ENTITY_DEAD","IS_GAMEPLAY_CAM_RENDERING","IS_SCREEN_FADED_IN",
        "IS_PED_IN_ANY_VEHICLE","IS_PED_BEING_ARRESTED","DOES_ENTITY_EXIST",
        "SET_ENTITY_COORDS","SET_ENTITY_HEADING","DELETE_PED",
        "IS_ENTITY_A_MISSION_ENTITY","DOES_ENTITY_BELONG_TO_THIS_SCRIPT",
        "VI_COOP_REQUEST_PED_REMOVAL_CONTEXT"}){
        if(!api->native_exists(shvi_engine_hash(name)))return false;
    }
    return true;
}

#include "vehicule.inl"
#include "combat.inl"
#include "mission.inl"
#include "histoire.inl"
#include "ennemi.inl"
#include "degats.inl"
class Host {
    Voiture ride;
    Combat combat;
    Mission rallyGame;
    Histoire histoire;
    Ennemi enemy;
    Degats damage;
    bool seated=false,remoteSeated=false;
    // All state is private to the original simulation thread. There is only
    // one distant participant in the duo milestone, occupying clone slot 0.
    Lease issued=0,live=0,completed=0;
    Ref player{};
    bool playable=false,quarantined=false;
    Tick now=0,next_request=0;
    std::optional<PendingSpawn> task;
    std::optional<CloneSlot> clone;
    std::optional<Removal> removal;
    std::optional<c22::Capture> local;
    // At most one event per gate and process, no identifiers or coordinates.
    unsigned gates=0;
    std::optional<c22::Capture> waitFor(unsigned bit,const char* message) {
        if(!(gates&bit)){gates|=bit;shvi::api()->log(message);}
        return {};
    }
    // Keep the original poll_removal ownership gate. No claim, no NPC
    // replacement, no mission reassignment, no persistent actor release.
    const RemovalSupport support{true,true,true,false,false,false,false,false,false,false,false,false,false};
    void retire_proven(){
        task.reset();removal.reset();clone.reset();completed=live;live=0;next_request=now+350;
    }
    bool ours(Ref actor) const {
        if(quarantined||!playable||!valid(actor)||same(actor,player))return false;
        const Ref current=A::PLAYER_PED_ID();
        if(!dispatched()||!valid(current)||!same(current,player)||same(current,actor))return false;
        const bool exists=A::DOES_ENTITY_EXIST(actor);
        if(!dispatched()||!exists)return false;
        const bool mission=A::IS_ENTITY_A_MISSION_ENTITY(actor);
        if(!dispatched())return false;
        if(mission){
            const bool owner=A::DOES_ENTITY_BELONG_TO_THIS_SCRIPT(actor);
            if(!dispatched()||!owner)return false;
        }
        return true;
    }
    std::optional<c22::Capture> capture() {
        const auto id=A::GET_PLAYER_INDEX();
        if(!dispatched()||!A::IS_PLAYER_PLAYING(id)||!dispatched())
            return waitFor(1,"C22 duo: waiting for player control");
        const auto p=A::PLAYER_PED_ID();
        if(!dispatched()||!valid(p)||!A::DOES_ENTITY_EXIST(p)||!dispatched())
            return waitFor(2,"C22 duo: waiting for player identity");
        if(clone&&same(p,clone->actor)){quarantined=true;return {};}
        const bool changed=valid(player)&&!same(player,p);
        player=p;
        if(changed||!A::IS_SCREEN_FADED_IN()||!dispatched())
            return waitFor(4,"C22 duo: transition hold");
        if(!A::IS_GAMEPLAY_CAM_RENDERING()||!dispatched())
            return waitFor(8,"C22 duo: waiting for gameplay camera");
        if(A::IS_ENTITY_DEAD(p)||!dispatched()||A::IS_PED_BEING_ARRESTED(p)||!dispatched())
            return waitFor(16,"C22 duo: player unavailable");
        seated=A::IS_PED_IN_ANY_VEHICLE(p,false,false,true);
        if(!dispatched())return {};
        const Vec3 point=A::GET_ENTITY_COORDS(p,true);
        if(!dispatched()||!finite(point))return {};
        const Vec3 f=A::GET_ENTITY_FORWARD_VECTOR(p);
        if(!dispatched()||!finite(f))return {};
        const float speed=A::GET_ENTITY_SPEED(p);
        if(!dispatched()||!std::isfinite(speed)||speed<0.0f||speed>100.0f)return {};
        const auto gait=static_cast<std::uint8_t>(speed<0.1f?0:speed<1.8f?1:speed<4.2f?2:3);
        return c22::Capture{{point.x,point.y,point.z},f.x,f.y,speed,gait};
    }
public:
    void sync(unsigned slot,const c22::duo::World* incoming,c22::duo::World& outgoing){
        const bool safe=playable&&!quarantined;
        const auto* data=safe&&incoming?incoming->data():nullptr;
        remoteSeated=data&&data[112]!=0;
        outgoing.fill(0);
        const Ref k=(safe&&clone&&!removal&&inspect(0).state==State::Active)?clone->actor:Ref{};
        ride.tick(slot,player,k,safe,now,data,outgoing.data());
        histoire.tick(slot,player,k,safe,now,data?data+116:nullptr,outgoing.data()+116);
        const bool foot=safe&&data&&valid(k)&&!seated&&!remoteSeated&&!ride.attached();
        const bool signals=foot&&histoire.canFight();
        combat.tick(slot,player,k,signals,now,signals?data+48:nullptr,outgoing.data()+48);
        // No incoming handle or damage command is accepted. Require the two
        // players to confirm free play, a matching target and local evidence.
        const bool duel=foot&&histoire.freeRoam();
        enemy.tick(slot,player,k,duel,now,duel?data+148:nullptr,outgoing.data()+148);
        damage.tick(slot,player,k,duel,now,duel?data+196:nullptr,outgoing.data()+196,enemy,
                    duel?data+48:nullptr,outgoing.data()+48);
        rallyGame.tick(slot,player,k,safe,now,data?data+80:nullptr,outgoing.data()+80);
        outgoing[112]=safe&&seated?1:0;
    }
    bool isolated() const {return !quarantined;}
    bool empty() const {return !live&&!task&&!clone&&!removal;}
    bool faulted() const {return quarantined||(removal&&removal->removalFailed);}
    std::optional<c22::Capture> read_local_on_foot()const{return local;}
    void refresh(Tick stamp){
        now=stamp;local=capture();playable=local.has_value();
        if(!playable||quarantined)return;
        if(removal){
            if(poll_removal(*removal,player,support,now))retire_proven();
            return;
        }
        if(task){
            if(!task->sample||task->sample->SpawnPinLost()){quarantined=true;return;}
            task->sample->Tick();
            const auto ped=task->sample->ConfirmedSpawn();
            if(valid(ped)){
                if(same(player,ped)){quarantined=true;return;}
                const bool exists=A::DOES_ENTITY_EXIST(ped);
                if(!dispatched())return;
                if(!exists){retire_proven();return;}
                if(!ours(ped))return;
                clone.emplace();
                clone->actor=ped;clone->slotId=0;
                // Leave this actor out of the legacy local clones, device
                // preferences, shared camera, AI targeting and revival loops.
                clone->device=InputDevice::None;
                task.reset();
            }else if(task->endedWithoutActor()){
                retire_proven();
            }
        }
        if(clone){
            const bool exists=A::DOES_ENTITY_EXIST(clone->actor);
            if(dispatched()&&!exists)retire_proven();
        }
    }
    bool in_range(const c22::Pose& p) const {
        if(!local||p.actor!=1||!c22::valid(p))return false;
        const auto& here=local->pos;
        const float dx=here[0]-p.pos[0],dy=here[1]-p.pos[1],dz=here[2]-p.pos[2];
        return dx*dx+dy*dy<=60.0f*60.0f&&std::abs(dz)<=8.0f;
    }
    c22::Slot inspect(std::size_t slot) const {
        if(slot||quarantined)return {State::Untracked,live,false};
        if(!live)return {State::Empty,0,false};
        if(removal)return {State::Removing,live,false};
        if(task)return {task->state(),live,false};
        if(!clone||!ours(clone->actor))return {State::Waiting,live,false};
        const bool dead=A::IS_ENTITY_DEAD(clone->actor);
        if(!dispatched())return {State::Waiting,live,false};
        return {dead?State::Dead:State::Active,live,true};
    }
    Lease request_create(std::size_t slot){
        if(slot||!empty()||issued==UINT64_MAX||!playable||quarantined||now<next_request)return 0;
        next_request=now+500;
        // As in the original 1.1.0 script, this is a scheduling hint
        // offered by some hosts. If advertised, denial or dispatch failure
        // blocks creation. The required pin and all ownership checks stay.
        const auto request=shvi_engine_hash("VI_COOP_REQUEST_PED_OWNER");
        if(shvi::api()->native_exists(request) &&
           (!shvi::invoke<std::int32_t>(request)||!dispatched()))return 0;
        task.emplace();task->slotId=slot;task->startMs=now;
        if(!start_spawn(task->sample,player,"C22 duo auxiliary")){
            task.reset();return 0;
        }
        live=++issued;
        return live;
    }
    bool retired(std::size_t slot,Lease k) const{return !slot&&k&&k==completed&&empty();}
    bool request_remove(std::size_t slot,Lease k){
        if(slot||!live||k!=live||!clone||removal||!ours(clone->actor))return false;
        // Allow the owned actor to leave a moving car safely before cleanup.
        if(ride.attached()&&(A::IS_PED_IN_ANY_VEHICLE(clone->actor,false,false,true)||!dispatched()))return false;
        removal.emplace(*clone,Cleanup::Remove,now);return true;
    }
    bool apply_owned(std::size_t slot,Lease k,const c22::Pose& p){
        if(slot||!live||live!=k||!clone||removal||!in_range(p)||!ours(clone->actor))return false;
        if(ride.attached()||remoteSeated)return false;
        const auto ped=clone->actor;
        if(A::IS_PED_IN_ANY_VEHICLE(ped,false,false,true)||!dispatched())return false;
        A::SET_ENTITY_COORDS(ped,Vec3{p.pos[0],p.pos[1],p.pos[2]},false,false,false,false,-1.0f);
        if(!dispatched()||!ours(ped))return false;
        A::SET_ENTITY_HEADING(ped,wrap_rad(combat.heading(ped,p.heading)));
        return dispatched();
    }
};

// These messages observe adapter results only. A failed creation can also
// return Empty, so confirmation requires an explicit retirement request.
class CycleJournal {
    bool first_pending=false, retirement_pending=false;
public:
    void observe(c22::Result result) {
        switch(result){
        case c22::Result::Requested:
            first_pending=true;
            retirement_pending=false;
            shvi::api()->log("C22 duo: creation requested");
            break;
        case c22::Result::Applied:
            if(first_pending){
                first_pending=false;
                shvi::api()->log("C22 duo: first pose applied");
            }
            break;
        case c22::Result::Removing:
            first_pending=false;
            if(!retirement_pending){
                retirement_pending=true;
                shvi::api()->log("C22 duo: retirement requested");
            }
            break;
        case c22::Result::Empty:
            first_pending=false;
            if(retirement_pending){
                retirement_pending=false;
                shvi::api()->log("C22 duo: retirement confirmed");
            }
            break;
        case c22::Result::Waiting:
        case c22::Result::Blocked:
            break;
        }
    }
};

void run_duo(){
    auto cfg=c22::duo::config();
    const auto* api=shvi::api();
    if(!cfg||!supported()||!removals.empty()){
        api->log("C22 duo inactive: isolated profile or required host capabilities unavailable");
        return;
    }
    Host host;
    c22::Adapter adapter(cfg->local);
    c22::duo::Section io(*cfg);
    if(!io.good()){api->log("C22 duo: local relay unavailable");return;}
    const auto peer=static_cast<c22::Session>(cfg->local^1);
    api->log("C22 duo: isolated section, pinned task mode");
    CycleJournal journal;
    c22::duo::World outgoing{};
    bool stopping=false,reported=false,localSeen=false,peerSeen=false,rangeSeen=false;
    Tick next_check=0;
    while(true){
        api->script_wait(0);
        const Tick now=GetTickCount64();
        if(!stopping&&now>=next_check){
            stopping=!c22::duo::local_dir(cfg->dir);
            next_check=now+1000;
        }
        host.refresh(now);
        const auto local=adapter.read(host);
        if(local&&!localSeen){localSeen=true;api->log("C22 duo: valid local pose");}
        auto pose=stopping?std::optional<c22::Pose>{}:io.receive(local,now);
        if(pose&&!peerSeen){peerSeen=true;api->log("C22 duo: remote pose received");}
        if(pose&&!host.in_range(*pose))pose.reset();
        if(pose&&!rangeSeen){rangeSeen=true;api->log("C22 duo: remote pose in range");}
        host.sync(cfg->local,pose?io.state():nullptr,outgoing);
        if(!stopping)io.send(local,now,outgoing);
        const auto r=adapter.tick(host,peer,pose);
        journal.observe(r);
        if(host.faulted()&&!reported){
            api->log("C22 duo: identity or removal unresolved, no reuse");reported=true;
        }
        if(stopping&&host.empty())return;
    }
}
} // namespace hnh_duo
