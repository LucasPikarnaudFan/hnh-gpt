// SPDX-License-Identifier: GPL-3.0-or-later
// No game, profile, socket, graphics device, DLL or native processes.
// Compile only this translation unit. The doubles expose no entity setters.
#include <cstdint>
#include <cstring>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <string>
#include <atomic>
#include <array>
namespace {
unsigned checks=0;
void verify(bool ok,int line){
    ++checks;
    if(!ok){std::fprintf(stderr,"PvP check failed at %d\n",line);std::exit(1);}
}
#define CHECK(x) verify((x),__LINE__)
struct Ref { int id=0,stamp=0; };
bool same(Ref a,Ref b){return a.id==b.id&&a.stamp==b.stamp;}
bool valid(Ref a){return a.id>0&&a.stamp>0;}
struct Vec3{float x,y,z;};
bool finite(Vec3 p){return std::isfinite(p.x)&&std::isfinite(p.y)&&std::isfinite(p.z);}
struct Model {
    bool los=true,shooting=true,aim=true,gun=true,visible=true,hud=true,dispatch=true;
    Ref player{1,1},aimed{2,1};
    unsigned hits=0,rounds=0,offers=0;
    float distance=10;
} model;
bool dispatched(){return model.dispatch;}
using KeyFn=void(*)(std::uint32_t,int,void*);
KeyFn callback=nullptr;
void* cookie=nullptr;
struct shvi_api { int (*keyboard_register)(KeyFn,void*); void (*log)(const char*); };
shvi_api fake{
    [](KeyFn f,void* p){callback=f;cookie=p;return 0;},
    [](const char* s){
        if(!std::strcmp(s,"C22 PvP: point confirmed"))++model.hits;
        if(!std::strcmp(s,"C22 PvP: round completed"))++model.rounds;
        if(!std::strcmp(s,"C22 PvP: both agreed"))++model.offers;
    }
};
#define SHVI_API_HAS(a,k) ((a)->k!=nullptr)
constexpr int SHVI_OK=0;
int shvi_engine_hash(const char*){return 0;}
std::uint64_t shvi_p2u(void* p){return reinterpret_cast<std::uintptr_t>(p);}
namespace shvi {
    shvi_api* api(){return &fake;}
    bool native_exists(const char*){return true;}
    template<class T>T invoke(int){return T(model.hud);}
    namespace ui{
        struct Color{unsigned char r,g,b,a;};
        enum class Align{Center};
        namespace font{constexpr int Bold=1;}
        struct DrawCmd{
            enum Kind {Rect,Text}kind;Color color;Align align;float x,y,w,h,scale;
            int font;std::string text;
        };
    }
    namespace vi{
        struct EngineBackend{
            void Draw(const ui::DrawCmd& cmd){
                if(cmd.kind==ui::DrawCmd::Text)CHECK(!cmd.text.empty()&&cmd.text.find("F7")==std::string::npos);
                else CHECK(cmd.y>=.28f&&cmd.y+cmd.h<=.33f&&cmd.x>=.28f&&cmd.x+cmd.w<.721f);
            }
        };
    }
}
namespace A {
    Ref PLAYER_PED_ID(){return model.player;}
    int GET_PLAYER_INDEX(){return 0;}
    bool IS_PED_SHOOTING(Ref p){return same(p,model.player)&&model.shooting;}
    bool IS_PLAYER_FREE_AIMING(int){return model.aim;}
    bool GET_ENTITY_PLAYER_IS_FREE_AIMING_AT(int,std::uint64_t p){
        *reinterpret_cast<Ref*>(p)=model.aimed;return true;
    }
    bool IS_PLAYER_FREE_AIMING_AT_ENTITY(int,Ref p){return same(p,model.aimed);}
    bool GET_CURRENT_PED_WEAPON(Ref,std::uint64_t p,int,bool){
        *reinterpret_cast<std::uint32_t*>(p)=250;return true;
    }
    bool IS_WEAPON_A_GUN(std::uint32_t){return model.gun;}
    bool DOES_ENTITY_EXIST(Ref p){return valid(p);}
    bool IS_ENTITY_DEAD(Ref){return false;}
    bool IS_SCREEN_FADED_IN(){return true;}
    bool IS_GAMEPLAY_CAM_RENDERING(){return true;}
    bool IS_ENTITY_VISIBLE(Ref){return model.visible;}
    bool HAS_ENTITY_CLEAR_LOS_TO_ENTITY(Ref,Ref,bool,bool){return model.los;}
    Vec3 GET_ENTITY_COORDS(Ref p,bool){return {p.id==1?0.f:model.distance,0,0};}
}
#include "acteurs/combat_core.hpp"
#include "acteurs/pvp42.inl"
using Packet=std::array<unsigned char,16>;
using Tape=std::array<unsigned char,32>;
using pvp42::Frame;
using pvp42::Ms;
using pvp42::Id;
void codec(){
    for(unsigned slot=0;slot<2;++slot){
        for(unsigned s=1;s<=4;++s){
            Frame x{},y{};x.phase=pvp42::Phase(s);x.id=65536;x.hp[0]=4;x.hp[1]=s==4?0:4;
            if(s==3){x.shot=7;x.seen=8;}
            Packet p{};x.encode(slot,p.data());
            bool allowed=slot?(s==2||s==3):s!=2;
            CHECK(x.valid(slot)==allowed);
            CHECK(Frame::decode(slot,p.data(),y));
            if(!allowed){CHECK(p==Packet{});continue;}
            CHECK(y.phase==x.phase&&y.hp[0]==4&&y.hp[1]==x.hp[1]&&y.shot==x.shot&&y.seen==x.seen&&y.id==x.id);
            for(unsigned index=0;index<4;++index){
                auto bad=p; bad[index]=255;CHECK(!Frame::decode(slot,bad.data(),y));
            }
            auto bad=p;std::memset(bad.data()+4,0,4);CHECK(!Frame::decode(slot,bad.data(),y));
            if(s!=3){bad=p;bad[12]=1;CHECK(!Frame::decode(slot,bad.data(),y));}
        }
    }
    Frame f{};Packet bad{};bad[4]=1;
    CHECK(!Frame::decode(1,nullptr,f));CHECK(!Frame::decode(1,bad.data(),f));
}
struct Session {
    Pvp42 side[2];Packet w[2]{};Tape c[2]{};
    Id serial[2]{};Ms now=100;Ref actor[2]={{1,1},{2,1}};
    Session(){model=Model{};set(0);set(1);}
    Frame read(unsigned i){
        Frame frame{};CHECK(Frame::decode(i,w[i].data(),frame));return frame;
    }
    void set(unsigned p,bool fire=false,bool aligned=true,unsigned age=0){
        combat05::State cue{};
        if(fire)++serial[p];
        cue.shots=serial[p];
        if(serial[p]){
            cue.flags=combat05::Aim|combat05::Armed|combat05::Direction;
            if(fire)cue.flags|=combat05::Fire;
            cue.x=(bool(p)==aligned)?-1.f:1.f;
            cue.age=std::uint16_t(age);
        }
        CHECK(combat05::encode(cue,c[p].data()));
    }
    void run(unsigned p,bool press=false,bool safe=true,bool connected=true,bool locked=true){
        const unsigned k=1-p;
        model.player=actor[p];model.aimed=locked?actor[k]:Ref{3,5};
        if(press){callback(0x72,1,cookie);callback(0x72,1,cookie);callback(0x72,0,cookie);}
        side[p].tick(p,actor[p],actor[k],safe,now,connected?w[k].data():nullptr,
                     w[p].data(),c[k].data(),c[p].data());
        read(p);
    }
    void cycle(){now+=50;run(0);run(1);}
    void wait(unsigned n){while(n--)cycle();}
    void open(){
        run(0,true);CHECK(read(0).phase==pvp42::Offer);
        run(1,true);CHECK(w[1]==Packet{}); // No consent on the offer's first frame.
        wait(5);CHECK(w[1]==Packet{});
        run(1,true);CHECK(read(1).phase==pvp42::Ready);
        wait(3);CHECK(read(0).phase==pvp42::Live&&read(1).phase==pvp42::Live);
        wait(14);
    }
    void point(unsigned shooter){
        set(shooter,true);run(shooter);
        set(shooter,false,true,40); // Trigger released before next packet.
        run(1-shooter);wait(2);
    }
    void checkLife(int a,int b){
        for(unsigned p=0;p<2;++p){auto f=read(p);CHECK(f.phase==pvp42::Live&&f.hp[0]==a&&f.hp[1]==b);}
    }
};
void rounds(){
    for(unsigned slot=0;slot<2;++slot){
        Session s;
        callback(0x76,1,cookie);s.run(0);CHECK(s.w[0]==Packet{});
        s.run(1,true);CHECK(s.w[1]==Packet{});
        s.open();CHECK(model.offers==2);s.checkLife(4,4);
        for(unsigned i=1;i<=4;++i){
            s.point(slot);
            if(i<4){s.wait(11);s.checkLife(slot?4-i:4,slot?4:4-i);}
        }
        CHECK(model.hits==8&&model.rounds==2);
        CHECK(s.read(0).phase==pvp42::Result&&s.read(0).hp[1-slot]==0);
        CHECK(s.w[1]==Packet{});
        const auto first=s.read(0).id;
        s.wait(82);CHECK(model.rounds==2&&!s.side[0].engaged()&&!s.side[1].engaged());
        s.open();const auto next=s.read(0).id;
        CHECK(next>first&&(next&65535u)==(slot?1u:256u));s.checkLife(4,4);
        s.run(slot,true);s.run(1-slot);
        CHECK(!s.side[0].engaged()&&!s.side[1].engaged());
    }
}
void misses(){
    for(unsigned i=0;i<11;++i){
        Session s;s.open();s.set(0,true,i!=1,i==2?200:0);
        if(i==3)model.los=false;
        if(i==4)model.shooting=false;
        if(i==5)model.gun=false;
        if(i==6)model.aim=false;
        if(i==7)model.distance=42;
        if(i==8)model.distance=2;
        s.run(0,false,true,true,i!=0);
        if(i==9)model.los=false; // Clear view only at the sender.
        if(i==10)model.visible=false;
        s.run(1);
        model=Model{};
        s.wait(18);s.checkLife(4,4);CHECK(!model.hits);
    }
}
void interruptions(){
    for(unsigned i=0;i<8;++i){
        Session s;s.open();s.set(0,true);s.run(0);s.run(1);
        CHECK(s.read(0).shot==1&&s.read(1).seen==1);
        if(i==0)s.now+=351;
        if(i==1)s.actor[1].stamp++;
        if(i==2)s.w[1][4]^=1;
        if(i==3)s.w[1][3]=3; // Guest never controls either health value.
        if(i==4)model.hud=false;
        if(i==5)s.now=1;
        s.run(0,false,i!=6,i!=7);
        CHECK(!s.side[0].engaged()&&s.w[0]==Packet{}&&!model.hits);
        s.run(1);CHECK(!s.side[1].engaged()&&s.w[1]==Packet{});
    }
    Session s;s.open();s.w[0][2]=3;s.run(1);
    CHECK(!s.side[1].engaged()); // Missing local trigger on a proposed score.
}
void delivery(){
    Session s;s.open();
    s.set(0,true);s.run(0);s.set(0,false,true,50);
    s.now+=50;s.run(0);s.run(1);
    const auto ack=s.w[1];
    s.now+=50;s.run(0);
    CHECK(s.read(0).hp[1]==3);
    for(int i=0;i<4;i++){s.now+=50;s.w[1]=ack;s.run(0);}
    s.run(1);s.cycle();s.checkLife(4,3);
    CHECK(model.hits==2); // One commit per observer despite duplicated ack.
    s.wait(10);s.set(0,true);s.run(0);s.run(1);
    const auto lost=s.w[1];s.w[1]=ack;
    s.w[1][3]=3;
    for(int i=0;i<16;++i){s.now+=50;s.run(0);}
    s.w[1]=lost;s.run(0);CHECK(s.read(0).hp[1]==3);
}
}
int main(){
    pvp_keyboard(&fake);CHECK(callback&&cookie);
    codec();rounds();misses();interruptions();delivery();
    std::printf("PASS PvP42: %u checks, 2 roles, consent, four-point rounds, native read doubles, refusals, replay and dropout.\n",checks);
}
