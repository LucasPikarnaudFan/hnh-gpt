// SPDX-License-Identifier: GPL-3.0-or-later
// No game, ScriptHook, sockets, files, timers or imported plugin.
#include <algorithm>
#include <array>
#include <string_view>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <limits>
#include "acteurs/slot_state.inc"
#include "A2/auxiliary.hpp"
#include "acteurs/combat_core.hpp"
#include "acteurs/histoire_core.hpp"
#include "acteurs/mouvement.hpp"
#include "acteurs/visibilite.hpp"
#include "acteurs/repere.hpp"

namespace {
using Pose = c22::Pose;
using Track = mouvement10::Visuel;
using Tick = std::uint64_t;
void check(bool pass,int line) {
    if(!pass){ std::fprintf(stderr,"motion check failed: line %d\n",line); std::exit(1); }
}
#define REQUIRE(expr) check(bool(expr),__LINE__)

Pose at(float x,float h=0) {return {{x,0,0},h,4.0f,1,2};}

void radar() {
    repere10::Reading v{};
    REQUIRE(repere10::read({0,0,0},{120,0,0},0,1,v));
    REQUIRE(v.x==1&&v.y==0&&v.metres==120);
    REQUIRE(repere10::read({0,0,0},{3,0,4},1,0,v));
    REQUIRE(v.metres==5&&v.x==0&&v.y>0);
    REQUIRE(!repere10::read({0,0,0},{1,1,1},0,0,v));
    REQUIRE(!repere10::read({0,0,0},{std::numeric_limits<float>::infinity(),1,1},0,1,v));
}
void sightings(){
    using namespace visibilite10;
    c22::Capture me{{0,0,0},1,0,0,0};
    REQUIRE(!admitted(range(nullptr,at(0))));
    REQUIRE(range(&me,at(0))==Range::Overlap);
    REQUIRE(range(&me,at(60.01f))==Range::Far);
    auto peer=at(60);peer.pos[2]=-8;
    REQUIRE(admitted(range(&me,peer)));
    peer.pos[2]=8.001f;
    REQUIRE(range(&me,peer)==Range::Level);
    peer=at(2);peer.actor=0;
    REQUIRE(!admitted(range(&me,peer)));
    REQUIRE(reached(at(2),2,0,0)==1&&reached(at(2),6,0,0)==0);
    REQUIRE(reached(at(2),std::numeric_limits<float>::quiet_NaN(),0,0)==-1);
    Watch watch;Reading r;
    r.reached=1;r.visible=1;r.alpha=255;r.screen=0;r.occluded=1;
    for(unsigned t=1000;t<4000;t+=250)REQUIRE(watch.observe(1,t,true,r)==Action::None);
    r.visible=0;
    REQUIRE(watch.observe(1,4000,true,r)==Action::None);
    REQUIRE(!watch.due(1,4249)&&watch.due(1,4250));
    REQUIRE(watch.observe(1,4250,true,r)==Action::None);
    REQUIRE(watch.observe(1,4500,false,r)==Action::None);
    REQUIRE(watch.observe(1,4750,true,r)==Action::None);
    REQUIRE(watch.observe(2,4800,true,r)==Action::None);
    REQUIRE(watch.observe(2,5050,true,r)==Action::None);
    REQUIRE(watch.observe(2,5300,true,r)==Action::Show);
    r.visible=1;r.alpha=0;
    for(unsigned t=5550;t<6550;t+=250)REQUIRE(watch.observe(2,t,true,r)==Action::None);
    REQUIRE(watch.observe(2,6550,true,r)==Action::Opaque);
    r.alpha=32;
    for(unsigned t=6800;t<8800;t+=250)REQUIRE(watch.observe(2,t,true,r)==Action::None);
    r.alpha=255;r.retained=0;
    for(unsigned t=8800;t<10050;t+=250)REQUIRE(watch.observe(2,t,true,r)==Action::None);
    REQUIRE(watch.observe(2,10050,true,r)==Action::ReplaceAtTarget);
    r.reached=0;r.drawable=0;
    for(unsigned t=10300;t<12800;t+=250)REQUIRE(watch.observe(2,t,true,r)==Action::None);
    r.drawable=1;
    unsigned attempts=0;
    for(unsigned t=13000;t<50000;t+=250)attempts+=watch.observe(3,t,true,r)!=Action::None;
    REQUIRE(attempts==4);
    for(unsigned t=50000;t<53500;t+=250)REQUIRE(watch.observe(3,t,true,Reading{})==Action::None);
}
void locomotion(){
    visibilite10::Gait motion;
    REQUIRE(!motion.update(1,1,1000,1000,at(0)));
    REQUIRE(!motion.update(1,2,1030,1030,at(0)));
    REQUIRE(motion.update(1,3,1060,1070,at(.12f))==2);
    REQUIRE(motion.update(1,3,1060,1085,at(.12f))==2);
    REQUIRE(!motion.update(1,3,1060,1161,at(.12f)));
    REQUIRE(!motion.update(1,4,1170,1170,at(.22f)));
    auto walk=at(.25f);walk.gait=1;walk.speed=1;
    REQUIRE(motion.update(1,5,1200,1200,walk)==1);
    auto run=at(.42f);run.gait=3;run.speed=6;
    REQUIRE(motion.update(1,6,1230,1230,run)==3);
    REQUIRE(!motion.update(1,7,1260,1260,at(12)));
    REQUIRE(!motion.update(2,8,1290,1290,at(12.1f)));
    REQUIRE(!motion.update(2,9,1320,1319,at(12.2f)));
    REQUIRE(!motion.update(2,10,1350,1350,at(12.3f)));
    REQUIRE(motion.update(2,11,1380,1380,at(12.4f))==2);
    auto idle=at(12.5f);idle.gait=0;idle.speed=0;
    REQUIRE(!motion.update(2,12,1410,1410,idle));
    motion.reset();
    REQUIRE(!motion.update(2,13,1440,1440,at(12.6f)));
}
void recovery(){
    struct Mock {
        c22::Slot slot{c22::State::Empty,0,false};
        c22::Lease serial=0,proven=0;unsigned removed=0,moved=0;
        bool isolated(){return true;}
        c22::Slot inspect(std::size_t){return slot;}
        c22::Lease request_create(std::size_t){
            slot={c22::State::Creating,++serial,false};return serial;
        }
        bool request_remove(std::size_t,c22::Lease k){
            if(k!=slot.lease||!slot.owned)return false;
            ++removed;slot.state=c22::State::Removing;return true;
        }
        bool retired(std::size_t,c22::Lease k){return k==proven;}
        bool apply_owned(std::size_t,c22::Lease k,const Pose&){
            if(k!=slot.lease||!slot.owned)return false;
            ++moved;return true;
        }
    };
    using c22::Result;using c22::State;
    for(unsigned char local:{0,1}){
        Mock host;c22::Adapter adapter(local);
        auto tick=[&](bool near=true){return adapter.tick(host,local^1,near?std::optional<Pose>{at(10)}:std::nullopt);};
        REQUIRE(tick()==Result::Requested);
        REQUIRE(tick()==Result::Waiting);
        host.slot={State::Active,1,false};
        REQUIRE(tick()==Result::Blocked);
        host.slot.owned=true;
        REQUIRE(tick()==Result::Applied&&host.moved==1);
        host.slot={State::Empty,0,false};
        REQUIRE(tick()==Result::Waiting&&host.serial==1);
        host.proven=1;
        REQUIRE(tick()==Result::Empty);
        REQUIRE(tick()==Result::Requested&&host.serial==2);
        REQUIRE(tick(false)==Result::Waiting);
        host.slot={State::Active,2,true};
        REQUIRE(tick()==Result::Removing&&host.removed==1);
        REQUIRE(tick()==Result::Waiting&&host.moved==1);
        host.slot={State::Empty,0,false};host.proven=2;
        REQUIRE(tick()==Result::Empty);
        REQUIRE(tick()==Result::Requested&&host.serial==3);
        host.slot={State::Active,3,true};
        REQUIRE(tick()==Result::Applied&&host.moved==2);
    }
}

void gates() {
    std::array<unsigned char,228> a{}, b{};
    REQUIRE(mouvement10::allow(true,a.data(),b.data()));
    REQUIRE(!mouvement10::allow(false,a.data(),b.data()));
    REQUIRE(!mouvement10::allow(true,nullptr,b.data()));
    REQUIRE(!mouvement10::allow(true,a.data(),nullptr));
    auto deny=[&](unsigned index,unsigned bit) {
        a[index]=static_cast<unsigned char>(bit);
        const auto copy=a;
        REQUIRE(!mouvement10::allow(true,a.data(),b.data()));
        REQUIRE(!mouvement10::allow(true,b.data(),a.data()));
        REQUIRE(a==copy);
        a[index]=0;
    };
    for(auto signal:{histoire06::Unsafe,histoire06::Fade,histoire06::Loading,
                     histoire06::Switching,histoire06::OtherView,histoire06::NoClone}) deny(119,signal);
    deny(118,histoire06::Interrupted);
    deny(49,combat05::Melee); deny(49,combat05::Fire); deny(112,1); deny(0,2);
    a[49]=combat05::Aim;
    REQUIRE(mouvement10::allow(true,a.data(),b.data())); // existing heading override wins
}

void transitions() {
    Track t;
    REQUIRE(t.sample(at(0),1,1,100,100,1000)->pos[0]==0);
    auto step=t.sample(at(0.1f),1,2,117,117,17667);
    REQUIRE(step && step->pos[0]>0 && step->pos[0]<0.1f);
    const auto held=t.sample(at(0.1f),1,2,117,132,34000);
    REQUIRE(held && held->pos[0]>step->pos[0] && held->pos[0]<=0.1f);
    REQUIRE(t.sample(at(0.1f),1,2,117,167,67668)->pos[0]==0.1f);
    REQUIRE(t.sample(at(12.f),1,3,179,179,79668)->pos[0]==12.f);
    REQUIRE(t.sample(at(12.1f),2,4,191,191,91668)->pos[0]==12.1f);
    REQUIRE(t.sample(at(12.2f),2,5,280,280,180668)->pos[0]==12.2f);
    REQUIRE(t.sample(at(12.3f),2,6,290,290,180667)->pos[0]==12.3f);
    t.reset(); // mirrors a lost lease, unsafe state or unsuccessful application
    REQUIRE(t.sample(at(12.4f),2,7,301,301,191667)->pos[0]==12.4f);
    REQUIRE(!t.sample(at(12.3f),2,6,290,302,192667));
    REQUIRE(!t.sample(at(0),0,1,301,301,191667));
    REQUIRE(!t.sample(at(0),2,0,301,301,191667));
    REQUIRE(!t.sample(at(0),2,1,301,300,191667));
    REQUIRE(!t.sample(at(0),2,1,301,552,191667));
    REQUIRE(t.sample(at(0),2,1,301,551,191667)->pos[0]==0);
    REQUIRE(!t.sample(at(std::numeric_limits<float>::quiet_NaN()),2,1,301,301,191667));
    auto wrong=at(0);wrong.actor=0;
    REQUIRE(!t.sample(wrong,2,1,301,301,191667));
    REQUIRE(t.sample(at(0),2,1,301,301,191667));
    REQUIRE(!t.sample(at(1),2,1,301,301,191667)); // same record cannot change content
    t.reset();
    REQUIRE(t.sample(at(0),1,1,110,110,100));
    auto fast=at(1.f);fast.speed=100.f;
    auto capped=t.sample(fast,1,2,125,125,15100);
    REQUIRE(capped && capped->pos[0]>=0.79999f && capped->pos[0]<=1.f);
    fast.pos[2]=0.9f;
    REQUIRE(t.sample(fast,1,3,140,140,30100)->pos[2]==0.9f);
}

void heading() {
    Track t;
    REQUIRE(t.sample(at(0,3.12f),1,1,100,100,10000));
    auto p=at(0.1f,-3.12f);p.gait=3;p.speed=6.0f;
    auto v=t.sample(p,1,2,116,116,26000);
    REQUIRE(v && std::abs(v->heading)>3.119f);
    REQUIRE(v->actor==p.actor && v->speed==p.speed && v->gait==p.gait);
    REQUIRE(t.sample(at(0.15f,0),1,3,132,132,42000)->heading==0);
}

void cadence(unsigned fps) {
    // Regular four-metre/s trajectory already sampled by the upstream relay.
    // The local mailbox publishes irregularly, independently of display ticks.
    const std::array<unsigned,7> gaps{{14000,13000,16000,22000,13000,15000,17000}};
    const Tick dt=1000000/fps;
    Tick packetUs=0, seq=1;
    double rawError=0,filteredError=0;
    float previousRaw=0,previousView=0;
    Track t;
    for(unsigned i=0;i<600;++i) {
        const Tick drawUs=i*dt;
        while(packetUs+gaps[seq%gaps.size()]<=drawUs){
            packetUs+=gaps[seq%gaps.size()];++seq;
        }
        const float x=static_cast<float>(packetUs)*4.0e-6f;
        const auto v=t.sample(at(x),1,seq,1000+packetUs/1000,1000+drawUs/1000,drawUs);
        REQUIRE(v && v->pos[0]>=previousView && v->pos[0]<=x);
        REQUIRE(x-v->pos[0]<=0.20001f);
        if(i>10){
            const double expected=static_cast<double>(dt)*4e-6;
            const double raw=x-previousRaw-expected;
            const double filtered=v->pos[0]-previousView-expected;
            rawError+=raw*raw;
            filteredError+=filtered*filtered;
        }
        previousRaw=x;
        previousView=v->pos[0];
    }
    REQUIRE(rawError>0 && filteredError<rawError);
    std::printf("synthetic %u Hz: frame-step RMS %.3f -> %.3f mm\n",
                fps,1000*std::sqrt(rawError/589),1000*std::sqrt(filteredError/589));
}
} // namespace
int main() {
    gates(); transitions(); heading(); radar(); sightings(); locomotion(); recovery();
    for(unsigned fps:{30u,40u,60u,90u,120u,144u})cadence(fps);
    std::puts("OK synthetic motion, gates, events, ownership, yaw, visibility, gait, radar and recovery");
    return 0;
}
