// SPDX-License-Identifier: GPL-3.0-or-later
#include "slot_state.inc"
#include "auxiliary.hpp"
#include "duo_files.hpp"
#include "../sections/duo_section.hpp"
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
    Section files(cfg);
    if(!files.good())return 5;
    const auto start=GetTickCount64();
    unsigned samples=0,applied=0,retires=0,arrivals=0;
    bool seen=false;
    for(;;){
        const auto now=GetTickCount64();
        const auto elapsed=now-start;
        if(elapsed>=duration)break;
        World data{};
        data[0]=cfg.local==0?4:2;
        data[4]=21;data[8]=15;data[112]=1;
        data[48]=1;data[49]=32;data[50]=cfg.local==0?92:71;
        data[72]=244;data[73]=1;
        data[80]=1;data[81]=2;data[84]=42;data[88]=5;data[104]=cfg.local==0?100:0;
        data[116]=1;data[118]=1;data[120]=7;data[124]=9;
        if(elapsed%1600>=800){
            // Pass a synthetic free-play agreement, a paired enemy and
            // read-only HP observations through the full C++/JS path.
            data[0]=data[4]=data[8]=data[112]=0;
            data[118]=3;
            data[148]=cfg.local==0?5:6;
            data[152]=11;data[156]=12;data[172]=13;
            data[188]=80;data[190]=100;data[192]=4;
            data[196]=2;data[216]=100;data[197]=1;data[200]=11;data[204]=8;data[208]=data[210]=80;
        }
        const auto p=files.poll(Local{cfg.local,demo(cfg.local,elapsed)},now,data);
        ++samples;
        if(p){
            const auto* ext=files.state();
            if(!ext||(*ext)[50]!=(cfg.local==0?71:92)||(*ext)[84]!=42||
               (*ext)[116]!=1||(*ext)[120]!=7||(*ext)[124]!=9)return 6;
            if((*ext)[112]){
                if((*ext)[0]!=(cfg.local==0?2:4)||(*ext)[4]!=21||(*ext)[148]||(*ext)[196])return 7;
            }else if((*ext)[148]!=(cfg.local==0?6:5)||(*ext)[152]!=11||
                (*ext)[190]!=100||(*ext)[196]!=2||(*ext)[216]!=100||(*ext)[197]!=1||(*ext)[200]!=11||(*ext)[210]!=80)return 8;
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
    return 2;
}
