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
#include "pvp42.inl"
#include "mission.inl"
#include "histoire.inl"
#include "ennemi.inl"
#include "degats.inl"
#include "mouvement.hpp"
#include "visibilite.hpp"
#include "repere.inl"
#include "suivi.inl"
#include "heure42.inl"
class Host {
    HeureDuo heure;
    Repere repere;
    Suivi suivi;
    Voiture ride;
    Combat combat;
    Pvp42 pvp;
    std::uint64_t lastAward=0;
    std::uint16_t validatedGoals=0;
    std::uint32_t lastGoal=0;
    Tick shareUntil=0,displayUntil=0,departedAt=0;
    std::uint32_t shownCount=UINT32_MAX,shownRevision=UINT32_MAX,shownGoals=UINT32_MAX;
    shvi::vi::EngineBackend statusUI;
    shvi::ui::DrawCmd band{},rule{},room{},detail{};
    bool canStatus=shvi::native_exists("UI_DRAW_RECT")&&shvi::native_exists("UI_DRAW_TEXT");
    void ledger(unsigned slot,Tick stamp,const unsigned char* ext){
        if(!canStatus)return;
        if(!ext){
            if(!departedAt)departedAt=stamp;
            if(stamp-departedAt>=3000)shownCount=UINT32_MAX;
            return;
        }
        departedAt=0;
        std::uint32_t count=0,points=0,revision=0;
        std::memcpy(&count,ext+52,4);std::memcpy(&points,ext+56,4);std::memcpy(&revision,ext+60,4);
        if(count>10000||points!=count*100||revision>1000000)return;
        const unsigned goals=unsigned(ext[50])+256u*ext[51];
        if(count!=shownCount||revision!=shownRevision||goals!=shownGoals){
            displayUntil=stamp+(count!=shownCount?6000:2500);
            shownCount=count;shownRevision=revision;shownGoals=goals;
            using Cmd=shvi::ui::DrawCmd;
            band.kind=rule.kind=Cmd::Rect;
            band.x=.749f;band.y=.155f;band.w=.219f;band.h=.067f;band.color={19,12,39,219};
            rule.x=band.x;rule.y=band.y;rule.w=.003f;rule.h=band.h;rule.color={247,107,149,255};
            room.kind=detail.kind=Cmd::Text;
            room.align=detail.align=shvi::ui::Align::Center;
            room.x=detail.x=.859f;room.y=.157f;detail.y=.187f;room.scale=.315f;detail.scale=.27f;
            room.color={255,190,126,255};detail.color={104,247,218,255};
            room.text=slot?"DUO   /   INVITÉ     2 / 2":"DUO   /   HÔTE     2 / 2";
            char label[97]={};
            std::snprintf(label,sizeof label,"%u pts   /   %u RDV   /   sauvegarde %u",points,goals,revision);
            detail.text=label;
        }
        if(stamp<displayUntil){statusUI.Draw(band);statusUI.Draw(rule);statusUI.Draw(room);statusUI.Draw(detail);}
    }
    Mission rallyGame;
    Histoire histoire;
    Ennemi enemy;
    Degats damage;
    mouvement10::Visuel visual;
    // Local preference sampled once per host. Never derived from the peer.
    bool smoothPeer=[]{
        wchar_t value[2]={};
        return GetEnvironmentVariableW(L"HNH_GPT_1942_REMOTE",value,2)!=1||value[0]!=L'0';
    }();
    Tick visualSeq=0,visualStamp=0;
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
    void sync(const c22::duo::Config& cfg,const c22::duo::World* incoming,c22::duo::World& outgoing,
              const c22::duo::Record* accepted,const c22::duo::Record* distant,const c22::duo::World* marker){
        const unsigned slot=cfg.local;
        const bool safe=playable&&!quarantined;
        const auto* data=safe&&incoming?incoming->data():nullptr;
        remoteSeated=data&&data[112]!=0;
        outgoing.fill(0);
        const Ref k=(safe&&clone&&!removal&&inspect(0).state==State::Active)?clone->actor:Ref{};
        // Distant supplies the radar only. Never pass it to world consumers.
        const auto* ext=data&&data[276]==1?data+228:nullptr;
        const auto* mapData=safe&&distant&&marker&&(*marker)[276]==1?marker->data()+228:nullptr;
        repere.tick(cfg,safe&&local?&*local:nullptr,distant,now,accepted?k:Ref{},mapData?mapData+32:nullptr);
        ledger(slot,now,mapData);
        ride.tick(slot,player,k,safe,now,data,outgoing.data());
        histoire.tick(slot,player,k,safe,now,data?data+116:nullptr,outgoing.data()+116);
        const bool foot=safe&&data&&valid(k)&&!seated&&!remoteSeated&&!ride.attached();
        const bool signals=foot&&histoire.canFight();
        combat.tick(slot,player,k,signals,now,signals?data+48:nullptr,outgoing.data()+48);
        // No incoming handle or damage command is accepted. Require the two
        // players to confirm free play, a matching target and local evidence.
        const bool freePair=foot&&histoire.freeRoam();
        pvp.tick(slot,player,k,freePair&&!rallyGame.engaged()&&!enemy.confirmed(),now,
                 ext,outgoing.data()+228,data?data+48:nullptr,outgoing.data()+48);
        const bool duel=freePair&&!pvp.engaged()&&!rallyGame.engaged();
        enemy.tick(slot,player,k,duel,now,duel?data+148:nullptr,outgoing.data()+148);
        damage.tick(slot,player,k,duel,now,duel?data+196:nullptr,outgoing.data()+196,enemy,
                    duel?data+48:nullptr,outgoing.data()+48);
        rallyGame.tick(slot,player,k,safe&&!pvp.engaged(),now,data?data+80:nullptr,outgoing.data()+80,
            ext?ext+16:nullptr,outgoing.data()+244,cfg.instance);
        if(auto award=rallyGame.takeContract();!slot&&award&&award->id&&award->points==100){
            lastAward=award->id;shareUntil=now+3500;
        }
        // Local receipt only. The relay removes the id and exports the host totals.
        if(!slot&&lastAward&&now<shareUntil){
            const std::uint32_t points=100;
            outgoing[276]=2;
            std::memcpy(outgoing.data()+280,&lastAward,8);
            std::memcpy(outgoing.data()+288,&points,4);
        }
        if(!slot){
            const auto goal=histoire.completedEpoch();
            if(goal&&ext&&goal!=lastGoal&&validatedGoals<9999){++validatedGoals;lastGoal=goal;}
            std::memcpy(outgoing.data()+278,&validatedGoals,2);
        }
        outgoing[112]=safe&&seated?1:0;
        heure.tick(slot,safe&&valid(k)&&histoire.freeRoam(),now,data,outgoing.data());
        // All event consumers above always receive the original world bytes.
        // Bypass smoothing around seat hand-offs, fades, fire and melee.
        const bool calm=accepted&&mouvement10::allow(foot,data,outgoing.data());
        suivi.begin(calm?accepted:nullptr);
        if(smoothPeer&&calm){
            visualSeq=accepted->seq;
            visualStamp=accepted->stamp;
        }else{
            visualSeq=visualStamp=0;
            visual.reset();
        }
    }
    void end_frame(c22::Result result){
        if(result!=c22::Result::Applied)visual.reset();
        suivi.finish(result,now);
    }
    void trace(c22::duo::Feed status,const c22::duo::Record* raw){
        suivi.receive(status,local?&*local:nullptr,raw);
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
                if(!exists){++suivi.stats.lost;retire_proven();return;}
                if(!ours(ped))return;
                clone.emplace();
                clone->actor=ped;clone->slotId=0;
                // Leave this actor out of the legacy local clones, device
                // preferences, shared camera, AI targeting and revival loops.
                clone->device=InputDevice::None;
                ++suivi.stats.confirmed;
                task.reset();
            }else if(task->endedWithoutActor()){
                ++suivi.stats.failed;
                retire_proven();
            }
        }
        if(clone){
            const bool exists=A::DOES_ENTITY_EXIST(clone->actor);
            if(dispatched()&&!exists){++suivi.stats.lost;retire_proven();}
        }
    }
    bool in_range(const c22::Pose& p) const {
        return visibilite10::admitted(visibilite10::range(local?&*local:nullptr,p));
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
        if(ride.attached()||remoteSeated){++suivi.stats.car;return false;}
        const auto ped=clone->actor;
        if(A::IS_PED_IN_ANY_VEHICLE(ped,false,false,true)||!dispatched()){++suivi.stats.car;return false;}
        c22::Pose view=p;
        if(visualSeq){
            const auto time=std::chrono::steady_clock::now().time_since_epoch();
            const auto us=std::chrono::duration_cast<std::chrono::microseconds>(time).count();
            const auto sample=visual.sample(p,k,visualSeq,visualStamp,now,static_cast<std::uint64_t>(us));
            if(!sample)return false;
            if(in_range(*sample))view=*sample;
            else visual.reset(); // local player crossed the boundary, retain only the proven raw pose
        }
        suivi.before(ped,k,now);
        if(!suivi.place(ped,k,view,now)||!ours(ped)){++suivi.stats.rejected;return false;}
        A::SET_ENTITY_HEADING(ped,wrap_rad(combat.heading(ped,view.heading)));
        if(!dispatched()){++suivi.stats.rejected;return false;}
        suivi.after(ped,k,view,now,[&](){
            return live==k&&clone&&!removal&&same(clone->actor,ped)&&in_range(p)&&in_range(view)&&
                   !seated&&!remoteSeated&&!ride.attached()&&ours(ped)&&
                   !A::IS_ENTITY_DEAD(ped)&&dispatched()&&
                   !A::IS_PED_IN_ANY_VEHICLE(ped,false,false,true)&&dispatched();
        });
        return true;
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
        const auto* distant=pose?io.accepted():nullptr;
        host.trace(stopping?c22::duo::Feed::NoLocal:io.feed(),distant);
        if(pose&&!host.in_range(*pose))pose.reset();
        if(pose&&!rangeSeen){rangeSeen=true;api->log("C22 duo: remote pose in range");}
        host.sync(*cfg,pose?io.state():nullptr,outgoing,pose?distant:nullptr,distant,distant?io.state():nullptr);
        if(!stopping)io.send(local,now,outgoing);
        const auto r=adapter.tick(host,peer,pose);
        host.end_frame(r);
        journal.observe(r);
        if(host.faulted()&&!reported){
            api->log("C22 duo: identity or removal unresolved, no reuse");reported=true;
        }
        if(stopping&&host.empty())return;
    }
}
} // namespace hnh_duo
