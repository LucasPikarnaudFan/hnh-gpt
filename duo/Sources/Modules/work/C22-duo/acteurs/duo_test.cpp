// SPDX-License-Identifier: GPL-3.0-or-later
#include "slot_state.inc"
#include "auxiliary.hpp"
#include "duo_files.hpp"
#include <cassert>
#include <cstdio>
#include <chrono>
#include <thread>
#include <string_view>
#include <cstdlib>

using namespace c22;
using namespace c22::duo;

Pose demo(Session local,Tick age){
    return {{{100.0f+static_cast<float>(local)*2.0f,20.0f+static_cast<float>(age%5000)/10000.0f,10.0f}},
        local==0?0.25f:-0.75f,0.10f,0,1};
}
int simulation(const Config& cfg,Tick duration){
    Snapshots files(cfg);
    const auto start=GetTickCount64();
    unsigned samples=0,applied=0,retires=0,arrivals=0;
    bool seen=false;
    for(;;){
        const auto now=GetTickCount64();
        const auto elapsed=now-start;
        if(elapsed>=duration)break;
        const auto p=files.poll(Local{cfg.local,demo(cfg.local,elapsed)},now);
        ++samples;
        if(p){
            const auto peer=demo(static_cast<Session>(cfg.local^1),0);
            if(p->actor!=1||std::abs(p->pos[0]-peer.pos[0])>0.02f||
              std::abs(p->pos[2]-peer.pos[2])>0.02f||std::abs(p->heading-peer.heading)>0.02f){
                std::puts("unexpected synthetic pose");return 3;
            }
            if(!seen)++arrivals;
            seen=true;++applied;
        }else if(seen){seen=false;++retires;}
        std::this_thread::sleep_for(std::chrono::milliseconds(15));
    }
    std::printf("synthetic local=%u samples=%u fresh=%u arrivals=%u retired=%u\n",
       static_cast<unsigned>(cfg.local),samples,applied,arrivals,retires);
    return applied?0:4;
}
int main(int argc,char** argv){
    const auto cfg=config();if(!cfg){std::puts("missing or invalid isolated profile");return 2;}
    if(argc==3&&std::string_view(argv[1])=="--simulate"){
        char* end=nullptr;const auto duration=std::strtoul(argv[2],&end,10);
        if(!end||*end||duration<500||duration>120000)return 2;
        return simulation(*cfg,duration);
    }
    if(argc!=2||std::string_view(argv[1])!="--verify")return 2;
    const auto now=GetTickCount64();
    Snapshots files(*cfg);
    const Local local{cfg->local,demo(cfg->local,100)};
    assert(!files.poll(local,now));
    const auto sent=read_exact(cfg->dir+L"\\local.bin");
    assert(sent);
    auto original=decode(*cfg,*sent,0,now);
    assert(original&&original->seq==1&&original->pose.pos==local.pose.pos);
    Pose distant=demo(static_cast<Session>(cfg->local^1),100);distant.actor=1;
    auto b=encode(*cfg,Record{distant,1,now});
    assert(publish(cfg->dir+L"\\distant.bin",b));
    assert(files.poll(local,now+50));
    assert(!files.accept(b,now+51));
    assert(files.poll(local,now+350));
    assert(!files.poll(local,now+351));
    assert(!files.accept(encode(*cfg,Record{distant,2,now+500}),now+400));
    for(auto offset:{0,4,5,6,7,8}){
        auto bad=encode(*cfg,Record{distant,2,now+400});
        bad[offset]^=0xff;assert(!files.accept(bad,now+400));
    }
    for(auto offset:{32,36,40,44,48}){
        auto bad=encode(*cfg,Record{distant,2,now+400});
        const float qnan=std::numeric_limits<float>::quiet_NaN();
        std::memcpy(&bad[offset],&qnan,4);assert(!files.accept(bad,now+400));
    }
    assert(files.accept(encode(*cfg,Record{distant,2,now+400}),now+400));
    assert(!files.poll({},now+410));
    assert(!files.accept(encode(*cfg,Record{distant,3,now+405}),now+420));
    assert(files.accept(encode(*cfg,Record{distant,4,now+430}),now+430));
    assert(!files.accept(encode(*cfg,Record{distant,3,now+435}),now+440));
    assert(!files.accept(encode(*cfg,Record{distant,5,now+429}),now+440));
    std::puts("OK 52 bytes, scope, role, NaN, duplicate, delay, 350ms timeout, transition, resume");
}
