// SPDX-License-Identifier: GPL-3.0-or-later
// Deterministic host double. No game, SDK binary, network or plugin loading.
#include <vector>
#include <memory>
#include <cstdio>
#include <cassert>
#include "slot_state.inc"
#include "auxiliary.hpp"
#include "duo_files.hpp"
#include "../sections/duo_section.hpp"
struct Ref{std::uint64_t lo,hi;};
struct Vec3{float x,y,z;};
struct Sim{
    Ref player{1,1},pending{},confirmed{};
    bool advice=false,remove_api=true,advice_dispatch=true;
    unsigned advice_calls=0;
    bool paused=false,foreign=false,in_car=false,pin_lost=false;
    bool exists=false,context=true,dispatch=true,retained=false,remote_car=false,ready=true;
    unsigned spawns=0,coords=0,heading=0,removed=0;
    Vec3 point{};
    float angle{};
} sim;
inline bool eq(Ref a,Ref b){return a.lo==b.lo&&a.hi==b.hi;}
inline void only_own(Ref a){assert(!eq(sim.player,a)&&eq(a,sim.confirmed)&&!sim.foreign);}
Ref* shvi_p2u(Ref* r){return r;}
const char* shvi_engine_hash(const char* s){return s;}
#define SHVI_API_HAS(api,field) ((api)->field)
namespace shvi{
struct Api {
    void (*script_wait)(int)=[](int){std::abort();};
    int (*native_exists)(const char*)=[](const char* n){
        if(!sim.ready)return 0;
        if(!std::strcmp(n,"VI_COOP_REQUEST_PED_OWNER"))return int(sim.advice);
        if(!std::strcmp(n,"VI_COOP_REQUEST_PED_REMOVAL_CONTEXT"))return int(sim.remove_api);
        return 1;
    };
    bool script_object_pin=true,script_object_unpin=true;
    void log(const char*) const {}
    int native_call_succeeded()const{return int(sim.dispatch);}
};
Api* api(){static Api single{};return &single;}
template<typename T>T invoke(const char* n){
    if(!std::strcmp(n,"VI_COOP_REQUEST_PED_OWNER")){
        ++sim.advice_calls;sim.dispatch=sim.advice_dispatch;
    }
    return static_cast<T>(sim.context);
}
}
namespace trainer {
struct Trainer{
    struct {bool requireSpawnTaskResult=false,showStatus=true;} settings;
    void Refresh(){} void Tick(){}
    int* Find(const char* s){assert(std::strcmp(s,"spawn.clone")==0);static int token=1;return &token;}
    bool Activate(int){assert(settings.requireSpawnTaskResult&&!settings.showStatus);sim.pending={2,++sim.spawns};sim.confirmed={};return true;}
    bool SpawnPending() const{return sim.pending.lo!=0;}
    bool SpawnPinLost() const{return sim.pin_lost;}
    bool SpawnUncertain() const{return sim.pin_lost;}
    Ref ConfirmedSpawn() const{return sim.confirmed;}
};
}
namespace A{
int GET_PLAYER_INDEX(){return 0;}
Ref PLAYER_PED_ID(){return sim.player;}
bool IS_PLAYER_PLAYING(int){return true;}
bool DOES_ENTITY_EXIST(Ref p){return eq(p,sim.player)||(sim.exists&&eq(p,sim.confirmed));}
bool IS_ENTITY_A_MISSION_ENTITY(Ref){return sim.foreign;}
bool DOES_ENTITY_BELONG_TO_THIS_SCRIPT(Ref){return !sim.foreign;}
bool IS_ENTITY_DEAD(Ref){return false;}
int IS_PED_BEING_ARRESTED(Ref){return 0;}
bool IS_GAMEPLAY_CAM_RENDERING(){return !sim.paused;}
bool IS_SCREEN_FADED_IN(){return !sim.paused;}
bool IS_PED_IN_ANY_VEHICLE(Ref r,bool,bool,bool){return eq(r,sim.player)?sim.in_car:sim.remote_car;}
Vec3 GET_ENTITY_COORDS(Ref r,bool){assert(eq(r,sim.player));return {10,20,30};}
Vec3 GET_ENTITY_FORWARD_VECTOR(Ref r){assert(eq(r,sim.player));return {-1,0,0};}
float GET_ENTITY_SPEED(Ref r){assert(eq(r,sim.player));return 2.0f;}
void SET_ENTITY_COORDS(Ref r,Vec3 p,bool,bool,bool,bool,float){only_own(r);sim.point=p;++sim.coords;}
void SET_ENTITY_HEADING(Ref r,float a){only_own(r);sim.angle=a;++sim.heading;}
bool _IS_PERSISTENT_CHARACTER_VALID(Ref){std::abort();}
Ref _GET_PERSCHAR_PED_INDEX(Ref){std::abort();}
void DELETE_PED(Ref* p){only_own(*p);*p={};if(!sim.retained)sim.exists=false;++sim.removed;}
#define UNUSED_CALL(name) template<class... T>void name(T...){std::abort();}
UNUSED_CALL(SET_PED_KEEP_TASK)
UNUSED_CALL(CLEAR_PED_TASKS)
UNUSED_CALL(CLEAR_PED_SECONDARY_TASK)
UNUSED_CALL(SET_PED_RELATIONSHIP_GROUP_HASH)
UNUSED_CALL(SET_PED_RELATIONSHIP_GROUP_DEFAULT_HASH)
UNUSED_CALL(SET_BLOCKING_OF_NON_TEMPORARY_EVENTS)
UNUSED_CALL(SET_PED_CAN_PLAY_AMBIENT_ANIMS)
UNUSED_CALL(SET_ENTITY_AS_NO_LONGER_NEEDED)
UNUSED_CALL(_FORCE_DESPAWN_PERSCHAR)
UNUSED_CALL(SET_ENTITY_AS_MISSION_ENTITY)
}
constexpr float kTwoPi=6.283185307179586f;
#include "host_compat_fixture.inc"
void confirm(){sim.confirmed=sim.pending;sim.pending={};sim.exists=true;}
using R=c22::Result;
using Tick=c22::duo::Tick;
using Host=hnh_duo::Host;
const c22::Pose peer_pose{{11,21,30},-0.4f,1,1,1};
void route(c22::Session me){
    using namespace c22::duo;
    sim={};const auto peer=static_cast<c22::Session>(me^1);
    Host h;c22::Adapter a(me);
    Config cfg{L"",me,GetTickCount64()+999};Mailbox relay(cfg,true);Section link(cfg);
    assert(relay.good()&&link.good());
    Bytes received{};
    auto step=[&](Tick t){
        h.refresh(t);auto local=a.read(h);assert(local&&local->pose.actor==0&&local->participant==me);
        assert(std::abs(local->pose.heading-1.5707963f)<1e-5f&&local->pose.gait==2);
        auto pose=link.poll(local,t);
        return a.tick(h,peer,pose);
    };
    assert(relay.swap(true,encode(cfg,Record{peer_pose,1,1000}),received));
    assert(step(1000)==R::Requested);assert(sim.spawns==1);
    assert(step(1040)==R::Waiting);confirm();
    assert(step(1080)==R::Applied);assert(sim.coords==1&&sim.heading==1&&sim.point.x==11);
    assert(std::abs(sim.angle-(kTwoPi-0.4f))<1e-5f);
    assert(a.tick(h,me,peer_pose)==R::Blocked);
    auto impostor=peer_pose;impostor.actor=0;assert(a.tick(h,peer,impostor)==R::Blocked);
    impostor=peer_pose;impostor.pos[0]=1000;assert(a.tick(h,peer,impostor)==R::Blocked);
    assert(sim.coords==1);
    sim.remote_car=true;assert(step(1120)==R::Blocked);sim.remote_car=false;
    assert(step(1350)==R::Applied);assert(step(1351)==R::Removing);
    sim.context=false;assert(step(1400)==R::Waiting&&sim.removed==0);
    sim.context=true;assert(step(1440)==R::Empty&&h.empty()&&sim.removed==1);
    assert(relay.swap(true,encode(cfg,Record{peer_pose,2,1850}),received));
    assert(!decode(cfg,received,0,1850));
    assert(step(1850)==R::Requested);confirm();
    assert(step(1890)==R::Applied);
    assert(sim.spawns==2);
    sim.paused=true;h.refresh(1930);assert(!a.read(h));
    assert(a.tick(h,peer,{})==R::Waiting);
    sim.paused=false;assert(step(1970)==R::Removing);assert(step(2010)==R::Empty);
    assert(h.empty()&&sim.removed==2);
    std::printf("role=%u transport=Section creates=2 confirmed_removals=2 timeout=350ms camera_writes=0 input_writes=0\n",unsigned(me));
}
void protections(){
    sim={};Host h;c22::Adapter a(0);
    h.refresh(1000);assert(a.tick(h,1,peer_pose)==R::Requested);
    assert(a.tick(h,1,{})==R::Waiting);confirm();
    h.refresh(1020);assert(a.tick(h,1,peer_pose)==R::Removing);
    assert(!sim.coords);sim.foreign=true;
    h.refresh(1040);assert(!sim.removed);
    assert(a.tick(h,1,peer_pose)==R::Waiting);sim.foreign=false;sim.retained=true;
    h.refresh(1060);assert(sim.removed==1&&!h.empty());
    h.refresh(7000);assert(h.faulted()&&sim.removed==1&&!h.empty());
    assert(a.tick(h,1,peer_pose)==R::Waiting);assert(sim.spawns==1);
    sim.exists=false;h.refresh(7020);assert(a.tick(h,1,{})==R::Empty);
    sim.retained=false;h.refresh(8000);
    assert(a.tick(h,1,peer_pose)==R::Requested);confirm();h.refresh(8020);
    sim.player=sim.confirmed;h.refresh(8040);
    assert(h.faulted()&&a.tick(h,1,peer_pose)==R::Blocked&&sim.coords==0);
    std::puts("late retirement, foreign mission, stalled deletion, protagonist takeover OK");
}
void isolation(){
    sim={};Host h;c22::Adapter a(1);
    assert(hnh_duo::supported());sim.ready=false;assert(!hnh_duo::supported());sim.ready=true;
    sim.in_car=true;h.refresh(1000);assert(!a.read(h)&&a.tick(h,0,peer_pose)==R::Blocked);
    sim.in_car=false;sim.dispatch=false;h.refresh(1100);assert(!a.read(h)&&a.tick(h,0,peer_pose)==R::Blocked);
    sim.dispatch=true;h.refresh(1200);assert(a.tick(h,0,peer_pose)==R::Requested);
    sim.pin_lost=true;h.refresh(1400);assert(a.tick(h,0,{})==R::Blocked&&h.faulted());
    assert(!sim.coords&&!sim.removed&&sim.spawns==1);
    std::puts("capabilities, in-vehicle, failed call, lost task ownership OK");
}
void compat(){
    sim={};assert(hnh_duo::supported());
    sim.remove_api=false;assert(!hnh_duo::supported());
    sim.remove_api=true;shvi::api()->script_object_pin=false;assert(!hnh_duo::supported());
    shvi::api()->script_object_pin=true;shvi::api()->script_object_unpin=false;assert(!hnh_duo::supported());
    shvi::api()->script_object_unpin=true;assert(hnh_duo::supported());
    Host h;c22::Adapter a(1);h.refresh(1000);
    sim.advice=true;sim.context=false;
    assert(a.tick(h,0,peer_pose)==R::Blocked&&sim.spawns==0&&sim.advice_calls==1);
    sim.context=true;sim.advice_dispatch=false;h.refresh(1700);
    assert(a.tick(h,0,peer_pose)==R::Blocked&&sim.spawns==0&&sim.advice_calls==2);
    sim.dispatch=true;sim.advice_dispatch=true;h.refresh(2400);
    assert(a.tick(h,0,peer_pose)==R::Requested&&sim.spawns==1&&sim.advice_calls==3);
    confirm();h.refresh(2500);sim.foreign=true;
    assert(a.tick(h,0,peer_pose)==R::Waiting&&!sim.coords&&!sim.removed);
    sim.foreign=false;assert(a.tick(h,0,peer_pose)==R::Applied&&sim.coords==1);
    assert(a.tick(h,0,{})==R::Removing);h.refresh(2600);assert(a.tick(h,0,{})==R::Empty);
    assert(sim.removed==1);
    std::puts("optional hint absent/present/denied/dispatch error, mandatory context and pins, active mission isolation OK");
}
int main(){route(0);assert(sim.advice_calls==0);route(1);assert(sim.advice_calls==0);protections();isolation();compat();}
