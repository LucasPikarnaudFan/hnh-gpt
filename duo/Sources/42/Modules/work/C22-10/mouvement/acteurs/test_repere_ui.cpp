// SPDX-License-Identifier: GPL-3.0-or-later
// Standalone executable. C++17 with compat-headers on the include path.
// In-memory mailbox, fake renderer and local-only point API. No real files.
#define SHVI_PLATFORM_SIM 1
#include <algorithm>
#include <array>
#include <cassert>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <cstdio>
#include <limits>
#include <string>
#include <string_view>
#include <vector>
#include <shvi/shvi.hpp>
#include <shvi/ui.hpp>
namespace {
std::vector<std::string> drawn;
bool enabled=true,visible=true,marker=false;
unsigned reads=0;
std::string stored="SurCePC";
}
namespace shvi::vi {
struct EngineBackend {
    void Draw(const ui::DrawCmd& cmd){
        assert(cmd.x>=0&&cmd.x<=1&&cmd.y>=0&&cmd.y<=1);
        if(cmd.kind==ui::DrawCmd::Text)drawn.push_back(cmd.text);
    }
};
}
namespace harness {
using Tick=std::uint64_t;
struct Vec3{float x,y,z;};
using Ref=int;
bool valid(Ref id){return id==3;}
bool dispatched(){return true;}
bool finite(Vec3 p){return std::isfinite(p.x)&&std::isfinite(p.y)&&std::isfinite(p.z);}
namespace c22 {
struct Pose{std::array<float,3> pos;int actor;};
struct Capture{std::array<float,3> pos;float forward_x,forward_y;};
bool valid(const Pose& p){return std::isfinite(p.pos[0]);}
namespace duo {
struct Config{std::wstring dir;int local;};
struct Record{Pose pose;Tick seq,stamp;};
bool local_dir(const std::wstring& d){return d==L"mock";}
}
}
int GetEnvironmentVariableW(const wchar_t*,wchar_t* out,int){*out=enabled?L'1':L'0';return 1;}
unsigned long GetFileAttributesW(const wchar_t* name){
    assert(std::wstring_view(name)==L"mock\\pseudo-duo.txt");return 0;
}
void* CreateFileW(const wchar_t*,unsigned long,int,void*,int,unsigned long,void*){return &stored;}
bool ReadFile(void* h,char* bytes,unsigned long n,unsigned long* used,void*){
    assert(h==&stored);++reads;
    *used=static_cast<unsigned long>(std::min<std::size_t>(n,stored.size()));
    std::memcpy(bytes,stored.data(),*used);return true;
}
void CloseHandle(void*){}
namespace A {
Vec3 at{};
int BLIP_ADD_FOR_COORDS(std::uint32_t key,Vec3 p){
    assert(!marker&&key==shvi::sdk::EngineHash("blip_style_objective")%0x100000000ull);
    at=p;marker=true;return 7;
}
bool DOES_BLIP_EXIST(int token){assert(token==7);return marker;}
bool _IS_BLIP_ATTACHED_TO_ANY_ENTITY(int){return false;}
Vec3 GET_BLIP_COORDS(int){return at;}
bool SET_BLIP_COORDS(int token,Vec3 p){assert(token==7);at=p;return true;}
void REMOVE_BLIP(std::uint64_t ptr){assert(*reinterpret_cast<std::uint64_t*>(ptr)==7);marker=false;}
bool IS_ENTITY_VISIBLE(Ref){return true;}
bool IS_ENTITY_OCCLUDED(Ref){return !visible;}
Vec3 GET_ENTITY_COORDS(Ref id,bool){assert(id==3);return {1,1,1};}
Vec3 GET_GAMEPLAY_CAM_ROT(int){return {};}
bool GET_SCREEN_COORD_FROM_WORLD_COORD(Vec3,std::uint64_t x,std::uint64_t y){
    *reinterpret_cast<float*>(x)=.5f;*reinterpret_cast<float*>(y)=.55f;return true;
}
}
#include "repere.inl"
}
int main(){
    using namespace harness;
    shvi_api fake{};
    fake.size=sizeof fake;
    fake.native_exists=[](std::uint64_t)->int{return 1;};
    shvi::api()=&fake;
    c22::duo::Config cfg{L"mock",0};
    c22::Capture player{{0,0,0},0,1};
    c22::duo::Record peer{{{120,0,0},1},1,100};
    const unsigned char validAlias[16]="Nom_Recu-2";
    const unsigned char badAlias[16]={'X',0,'Y'};
    Repere active;
    active.tick(cfg,&player,&peer,100,0,validAlias);
    assert(marker&&!reads&&drawn.size()==2&&drawn[0]=="Nom_Recu-2");
    drawn.clear();peer.pose.pos[0]=3;peer.seq++;
    active.tick(cfg,&player,&peer,140,3,validAlias);
    assert(marker&&A::at.x==3&&drawn.size()==3&&drawn[2]=="Nom_Recu-2");
    visible=false;drawn.clear();
    active.tick(cfg,&player,&peer,180,3,badAlias);
    assert(reads==1&&drawn.size()==2&&drawn[0]=="SurCePC");
    drawn.clear();active.tick(cfg,&player,&peer,351,3,validAlias);
    assert(!marker&&drawn.empty());
    peer.stamp=3000;stored="bad%command";cfg.local=1;
    active.tick(cfg,&player,&peer,3000,0,nullptr);
    assert(marker&&reads==2&&drawn[0]=="Joueur1");
    drawn.clear();active.tick(cfg,&player,nullptr,3001,0,validAlias);
    assert(!marker&&drawn.empty());
    enabled=false;
    Repere fallback;
    fallback.tick(cfg,&player,&peer,3002,0,validAlias);
    assert(!marker&&drawn[0]=="Nom_Recu-2");
    std::puts("PASS real SDK style, nickname priority, file fallback, projection, stale, map switch");
}
