// SPDX-License-Identifier: GPL-3.0-or-later
// Native-free simulation. No socket, game, UI, clock or saved data.
#include <cstdint>
#include <cmath>
#include <cstring>
#include <cstdio>
#include <cstdlib>
#include <array>
#include <optional>
#include "acteurs/mission_core.hpp"
#ifdef HNH_TEST_REFERENCE
namespace old {
#include "../../C22-07/src/acteurs/mission_core.hpp"
}
#endif

namespace {
using namespace rally;
using Packet=std::array<unsigned char,32>;
void check(bool pass,int line){
    if(pass)return;
    std::fprintf(stderr,"rally check failed line %d\n",line);std::exit(1);
}
#define REQUIRE(expr) check(bool(expr),__LINE__)

template<class T> T reading(float me,float remote,bool available,bool up,bool down){
    T v{};
    v.self={me,0,0};v.clone={remote,0,0};
    v.available=available;v.up=up;v.down=down;
    return v;
}
inline Frame validate(const Packet& b,bool host){
    Frame v{};REQUIRE(decode(b.data(),host,v));
#ifdef HNH_TEST_REFERENCE
    old::rally::Frame before{};
    REQUIRE(old::rally::decode(b.data(),host,before));
#endif
    REQUIRE(b[0]==1&&b[3]==0&&!b[28]&&!b[29]&&!b[30]&&!b[31]);
    return v;
}
template<class H=Game,class P=Game,class HO=Observation,class PO=Observation>
struct Rig {
    H host;P guest;
    Ms now=10000;
    static constexpr Ms offset=86400000;
    Packet a{},b{};
    float x=20.f,y=22.f;
    bool available1=true,available2=true;
    void tick(int key1=0,int key2=0,Ms dt=50){
        now+=dt;
        host.update(0,reading<HO>(x,y,available1,key1==1,key1==2),now,b.data(),a.data());
        validate(a,true);
        guest.update(1,reading<PO>(y,x,available2,key2==1,key2==2),now+offset,a.data(),b.data());
        validate(b,false);
    }
    void propose(){
        tick();tick();tick(1);
        REQUIRE(int(host.phase())==Meet&&int(guest.phase())==Meet);
        tick(0,1);tick();
    }
    void start(){
        propose();
        REQUIRE(host.countdown()&&int(guest.phase())==Meet&&guest.left(now+offset)==3000);
        for(unsigned i=0;i<60;++i){
            REQUIRE(host.left(now)==3000-i*50);
            REQUIRE(!host.canConfirm(reading<Observation>(x,y,true,true,false)));
            tick();
        }
        REQUIRE(int(host.phase())==Outbound&&int(guest.phase())==Outbound);
        REQUIRE(host.left(now)==duration);
    }
    void halfway(){
        x=101;y=103;
        tick(0,1);tick();
        REQUIRE(int(host.phase())==Inbound&&int(guest.phase())==Inbound);
    }
    void arrive(){
        x=20;y=22;
        tick(0,1);tick();
    }
};

using Ext=std::array<unsigned char,16>;
struct Jobs {
    Game h,p;
    Ms now=1000;
    static constexpr Ms offset=21600000;
    Packet a{},b{};
    Ext x{},y{};
    float u=20,v=22;
    bool hostPresent=true,guestPresent=true,link=true;
    Ticket tx{},rx{};
    void tick(int key1=0,int key2=0,Ms dt=50){
        now+=dt;
        auto me=reading<Observation>(u,v,hostPresent,key1==1,key1==2);
        auto friendLoc=reading<Observation>(v,u,guestPresent,key2==1,key2==2);
        me.contract=key1==4;
        friendLoc.contract=key2==4;
        h.update(0,me,now,b.data(),a.data(),link?y.data():nullptr,x.data(),9812345);
        REQUIRE(readTicket(x.data(),validate(a,true),true,tx));
        p.update(1,friendLoc,now+offset,a.data(),b.data(),link?x.data():nullptr,y.data(),8172839);
        REQUIRE(readTicket(y.data(),validate(b,false),false,rx));
    }
    void begin(){
        tick();tick();tick(4);
        REQUIRE(h.contract()&&p.contract()&&h.engaged()&&p.engaged());
        REQUIRE(tx==rx&&tx.code==Cargo::Offer&&U32(tx.id)==h.revision());
        tick(0,1);tick();
        REQUIRE(h.countdown()&&p.countdown());
        for(unsigned i=0;i<60;++i)tick();
        REQUIRE(tx.code==Cargo::Search&&rx==tx);
    }
    void collect(){
        begin();
        tick(1,1);
        REQUIRE(!h.confirmed()&&!p.confirmed());
        for(unsigned i=0;i<52;++i)tick();
        REQUIRE(h.searchLeft(now)==0&&p.searchLeft(now+offset)==0);
        tick(0,1);
        for(unsigned i=0;i<35;++i)tick();
        REQUIRE(!h.confirmed()&&p.confirmed()&&tx.code==Cargo::Search);
        tick(1);
        REQUIRE(tx.code==Cargo::Escape&&rx==tx);
        REQUIRE(h.closed({20,0,0},now)&&p.closed({20,0,0},now+offset));
        REQUIRE(!h.closed({20,0,0},now+closedTime));
    }
    void deliver(){
        collect();
        u=98;v=99;tick();tick(1,1);tick();
        REQUIRE(!h.confirmed()&&!p.confirmed());
        u=100;v=101;tick();tick(1);
        REQUIRE(h.confirmed()&&!p.confirmed());
        tick(0,1);tick();
        REQUIRE(tx.code==Cargo::Seal&&rx==tx&&!h.takeContract()&&!p.takeContract());
        tick();
        REQUIRE(tx.code==Cargo::Receipt&&rx==tx&&h.timed()&&p.timed());
        REQUIRE(!h.takeContract()&&!p.takeContract()&&h.engaged()&&p.engaged());
    }
};

void contract(){
    Jobs j;j.deliver();
    const auto original=j.tx.id;
    const auto proof=j.b;
    const auto proofExt=j.y;
    j.tick();
    REQUIRE(j.tx.code==Cargo::Commit&&j.tx.id==original&&j.rx==j.tx);
    REQUIRE(!j.h.takeContract()&&j.h.engaged());
    auto b=j.p.takeContract();
    REQUIRE(b&&b->id==original&&b->points==100&&!j.p.engaged());
    j.tick();
    auto a=j.h.takeContract();
    REQUIRE(a&&a->id==b->id&&a->points+b->points==pot&&!j.h.engaged());
    for(unsigned n=0;n<100;++n){
        if(n==3){j.b=proof;j.y=proofExt;}
        j.tick();
        REQUIRE(!j.h.takeContract()&&!j.p.takeContract());
    }
    j.u=20;j.v=22;j.tick();j.tick(4);
    REQUIRE(!j.h.engaged()&&j.h.settled());
    j.u=37;j.v=39;j.tick();j.tick(4);
    REQUIRE(j.h.engaged()&&j.p.engaged()&&j.tx.id!=original);
    j.tick(2);
    REQUIRE(j.h.failedContract()&&j.p.failedContract());
    j.tick();j.tick(1);
    REQUIRE(j.h.phase()==Meet&&!j.h.contract()&&!j.p.contract());
    std::puts("OK shared 200 = 100 + 100, stable id, single local award, site lock, classic challenge restored");
}
void badContracts(){
    Jobs oldClient;oldClient.link=false;oldClient.tick();oldClient.tick(4);
    REQUIRE(!oldClient.h.engaged()&&!oldClient.p.engaged());
    oldClient.tick(1);REQUIRE(oldClient.h.phase()==Meet);
    Jobs j;j.begin();
    for(unsigned i=0;i<42;++i)j.tick();
    j.v=26;j.tick();j.tick();j.v=22;j.tick();j.tick(1,1);
    REQUIRE(j.h.searchLeft(j.now)>2000&&!j.p.confirmed());
    j.tick(0,2);j.tick();
    REQUIRE(j.h.failedContract()&&!j.p.takeContract()&&!j.h.takeContract());
    Jobs separated;separated.collect();
    separated.u=115;separated.v=129;separated.tick();separated.tick(1,1);separated.tick();
    REQUIRE(!separated.h.confirmed()&&!separated.p.confirmed());
    separated.hostPresent=false;separated.tick();
    REQUIRE(separated.h.phase()==Failed&&!separated.h.retry()&&!separated.h.takeContract());
    Jobs timeout;timeout.deliver();
    const auto before=timeout.b;
    for(unsigned i=0;i<34;++i){
        timeout.b=before;
        timeout.y[4]^=1; // mismatched contract id, never a valid receipt
        timeout.tick();
    }
    REQUIRE(timeout.h.phase()==Failed&&!timeout.h.takeContract()&&!timeout.p.takeContract());
    Jobs wrong;wrong.deliver();wrong.y[1]=6;
    wrong.tick();
    REQUIRE(wrong.tx.code==Cargo::Receipt&&!wrong.h.takeContract());
    wrong.tick(2);
    REQUIRE(!wrong.h.takeContract()&&!wrong.p.takeContract()&&wrong.h.phase()==Failed);
    Jobs dropped;dropped.collect();dropped.link=false;
    for(unsigned i=0;i<36;++i)dropped.tick();
    REQUIRE(dropped.h.failedContract()&&!dropped.h.takeContract()&&!dropped.p.takeContract());
    Frame test{};test.epoch=41;test.step=Inbound;test.flags=Ready|Checkpoint;
    Ticket t{};Ext e{};
    writeTicket(e.data(),{Cargo::Escape,123},41);
    REQUIRE(readTicket(e.data(),test,true,t));
    for(unsigned i:{0u,1u,2u,3u,12u,13u,14u,15u}){
        Ext bad=e;bad[i]^=0x80;
        REQUIRE(!readTicket(bad.data(),test,true,t));
    }
    Ext invalid{};invalid[11]=1;
    REQUIRE(!readTicket(invalid.data(),test,true,t));
    std::puts("OK malformed and absent extension, guest cancel, range, interruption, replay and forged receipt");
}

void interruptedPayment(){
    Jobs d;d.deliver();d.tick();
    const auto guest=d.p.takeContract();
    REQUIRE(guest&&d.h.engaged()&&!d.h.takeContract());
    d.link=false;
    for(unsigned i=0;i<80;++i)d.tick();
    REQUIRE(!d.p.takeContract()&&!d.h.takeContract()&&d.h.engaged());
    d.link=true;d.tick();d.tick();
    const auto host=d.h.takeContract();
    REQUIRE(host&&host->id==guest->id&&host->points==guest->points);
    REQUIRE(!d.h.engaged()&&!d.p.engaged());
    d.tick();REQUIRE(!d.h.takeContract()&&!d.p.takeContract());
    // Alternate venues without clearing the first closure.
    d.u=150;d.v=152;d.tick();d.collect();
    REQUIRE(d.h.closed({20,0,0},d.now)&&d.h.closed({150,0,0},d.now));
    REQUIRE(d.p.closed({20,0,0},d.now+d.offset)&&d.p.closed({150,0,0},d.now+d.offset));
    std::puts("OK settlement retransmission after 4 s gap, no duplicate and both venues closed");
}

void delayedContract(){
    struct Message{ Packet body{};Ext extension{}; };
    Game h,p;
    std::array<Message,16> a{},b{};
    Message fromHost{},fromGuest{};
    float x=20.f;
    Ms hostPaid=0,guestPaid=0;
    unsigned hostEvents=0,guestEvents=0;
    for(unsigned i=0;i<1800;++i){
        const Ms now=5000+i*16;
        if(i%5&&i%13)fromHost=a[(i+16-4)%16];
        if(i%7&&i%11)fromGuest=b[(i+16-6)%16];
        const bool escape=p.phase()==Inbound&&!p.finishing();
        if(escape&&x<103.f)x+=.128f;
        const float prior=escape?-1.28f:0.f;
        auto me=reading<Observation>(x,x+2+prior,true,false,false);
        auto other=reading<Observation>(x+2,x+prior,true,false,false);
        me.contract=i==30;
        me.up=h.phase()!=Meet&&h.canConfirm(me)&&!h.confirmed()&&i%7==0;
        other.up=p.canConfirm(other)&&!p.confirmed()&&i%6==0;
        auto& m=a[i%16];auto& r=b[i%16];
        h.update(0,me,now,fromGuest.body.data(),m.body.data(),fromGuest.extension.data(),m.extension.data(),31415);
        p.update(1,other,now+3600000,fromHost.body.data(),r.body.data(),fromHost.extension.data(),r.extension.data(),92653);
        Ticket t{};
        REQUIRE(readTicket(m.extension.data(),validate(m.body,true),true,t));
        REQUIRE(readTicket(r.extension.data(),validate(r.body,false),false,t));
        REQUIRE(h.phase()!=Failed&&p.phase()!=Failed);
        if(auto paid=h.takeContract()){++hostEvents;hostPaid=paid->id;REQUIRE(paid->points==100);}
        if(auto paid=p.takeContract()){++guestEvents;guestPaid=paid->id;REQUIRE(paid->points==100);}
    }
    REQUIRE(hostPaid&&hostPaid==guestPaid&&hostEvents==1&&guestEvents==1);
    REQUIRE(h.timed()&&p.timed()&&h.resultMs()==p.resultMs());
    std::puts("OK 64/96 ms synthetic transit, drops, one shared result, one reward per peer");
}

void complete(){
    Rig<> d;
    d.start();
    d.tick(0,1);d.tick();
    REQUIRE(d.host.phase()==Outbound&&!d.guest.confirmed());
    d.halfway();
    d.arrive();
    REQUIRE(d.host.finishing()&&d.guest.finishing());
    REQUIRE(!d.host.timed()&&!d.guest.timed());
    const auto lock=validate(d.a,true);
    REQUIRE(lock.remaining==duration-300&&!(lock.flags&Checkpoint));
    const auto ack=d.b;
    d.tick(0,0,320);
    REQUIRE(d.host.timed()&&d.guest.timed());
    REQUIRE(d.host.resultMs()==300&&d.host.resultMs()==d.guest.resultMs());
    REQUIRE(validate(d.a,true).remaining==0);
    d.tick(); // accept a newer sequence, then replay an old acknowledgement
    d.b=ack;
    d.tick();
    REQUIRE(d.host.phase()==Complete&&!d.host.live());
    d.tick();d.tick(2);
    REQUIRE(d.host.phase()==Idle&&!d.guest.timed());
}

void interrupted(){
    Rig<> d;d.propose();
    d.tick(0,2);d.tick();
    REQUIRE(d.host.phase()==Failed&&!d.host.retry());
    Rig<> drift;drift.propose();
    drift.x=61;drift.y=63;drift.tick();
    REQUIRE(drift.host.phase()==Failed);
    Rig<> transition;transition.start();
    transition.available1=false;transition.tick();
    REQUIRE(transition.host.phase()==Failed);
    Rig<> guest;guest.start();guest.halfway();
    guest.available2=false;guest.tick();guest.available2=true;guest.tick();
    REQUIRE(guest.host.phase()==Failed&&guest.host.retry());
    guest.x=20;guest.y=22;guest.tick();guest.tick(1);
    REQUIRE(guest.host.phase()==Failed);
    guest.x=102;guest.y=104;guest.propose();
    REQUIRE(guest.host.countdown()&&guest.host.resumed()&&guest.guest.resumed());
    for(unsigned i=0;i<60;++i)guest.tick();
    REQUIRE(guest.host.phase()==Inbound&&guest.host.left(guest.now)==duration);
    guest.arrive();guest.tick();
    REQUIRE(guest.host.timed()&&guest.guest.resultMs()==100);
    Rig<> race;race.start();
    race.x=101;race.y=103;race.tick(0,1);
    race.tick(0,2);race.tick();
    REQUIRE(race.host.phase()==Failed&&race.host.retry());
}

void lost(){
    Rig<> d;d.start();d.halfway();
    const auto previous=d.b;
    d.arrive();
    REQUIRE(d.host.finishing());
    // Drop every receipt of the locked clock. Old acknowledgements cannot
    // complete a newer epoch or renew its timeout.
    for(unsigned i=0;i<33;++i){d.b=previous;d.tick();}
    REQUIRE(d.host.phase()==Failed&&d.host.retry()&&!d.guest.timed());
    Rig<> e;e.propose();
    const auto stale=e.b;
    for(unsigned i=0;i<36;++i){e.b=stale;e.tick();}
    REQUIRE(e.host.phase()==Failed);
    Rig<> f;f.start();
    for(unsigned i=0;i<180;++i)f.tick(0,0,1000);
    REQUIRE(f.host.phase()==Failed);
    Rig<> g;g.start();g.halfway();g.arrive();
    // A changed timer in the same locked epoch must not alter the score.
    auto bad=validate(g.a,true);++bad.seq;--bad.remaining;
    Packet forged{};encode(bad,forged.data());
    g.guest.update(1,reading<Observation>(g.y,g.x,true,false,false),g.now+g.offset+10,
                   forged.data(),g.b.data());
    REQUIRE(!g.guest.live()&&g.guest.finishing());
    g.tick();
    REQUIRE(g.host.phase()==Failed&&!g.host.timed());
}

void delayedRace(){
    // Independent clocks, 48/80 ms paths plus held samples and drops.
    // The guest may display the start later but cannot predict it.
    Game h,p;
    std::array<Packet,8> a{},b{};
    Packet fromHost{},fromGuest{};
    float x=20.f;
    Ms hostStart=0,guestStart=0,stop=0;
    bool countdownSeen=false;
    for(unsigned i=0;i<2200;++i){
        const Ms now=5000+i*16;
        if(i%5&&i%13)fromHost=a[(i+8-3)%8];
        if(i%7&&i%11)fromGuest=b[(i+8-5)%8];
        const bool outbound=p.phase()==Outbound;
        const bool inbound=p.phase()==Inbound&&!p.finishing();
        if(outbound&&x<103.f)x+=.128f;
        if(inbound&&x>20.f)x-=.128f;
        const float prior=outbound?-1.28f:inbound?1.28f:0.f;
        auto me=reading<Observation>(x,x+2+prior,true,i==30,false);
        auto other=reading<Observation>(x+2,x+prior,true,false,false);
        other.up=p.canConfirm(other)&&!p.confirmed()&&i%6==0;
        h.update(0,me,now,fromGuest.data(),a[i%8].data());
        p.update(1,other,now+3600000,fromHost.data(),b[i%8].data());
        validate(a[i%8],true);validate(b[i%8],false);
        REQUIRE(h.phase()!=Failed&&p.phase()!=Failed);
        if(h.phase()==Outbound&&!hostStart)hostStart=now;
        if(p.countdown())countdownSeen=true;
        if(p.phase()==Outbound&&!guestStart){
            REQUIRE(hostStart&&now>hostStart&&countdownSeen);
            guestStart=now;
        }
        if(h.finishing()&&!stop)stop=now;
        if(p.timed())break;
    }
    REQUIRE(guestStart>hostStart&&stop>guestStart&&h.timed()&&p.timed());
    REQUIRE(h.resultMs()==p.resultMs()&&h.resultMs()==stop-hostStart);
    std::printf("Synthetic: shared %u ms, guest start observed %u ms after host\n",
                h.resultMs(),unsigned(guestStart-hostStart));
}

void inputBounds(){
    Rig<> d;d.tick();d.tick();d.tick(1);
    d.tick(0,1);
    auto v=validate(d.b,false);
    v.point.x=1000.f;
    encode(v,d.b.data());d.tick();
    REQUIRE(d.host.phase()==Meet&&!d.host.countdown());
    d.tick(2);
    REQUIRE(d.host.phase()==Failed);
    Packet p{};Game h;
    h.update(2,{},10,nullptr,p.data());REQUIRE(p==Packet{});
    h.update(0,{},100,nullptr,p.data());validate(p,true);
    h.update(0,{},99,nullptr,p.data());REQUIRE(p==Packet{});
}

#ifdef HNH_TEST_REFERENCE
void compatibility(){
    Rig<Game,old::rally::Game,Observation,old::rally::Observation> mixed;
    mixed.start();mixed.halfway();mixed.arrive();mixed.tick();
    REQUIRE(mixed.host.timed()&&mixed.guest.phase()==old::rally::Complete);
    Rig<old::rally::Game,Game,old::rally::Observation,Observation> reverse;
    reverse.propose();
    REQUIRE(reverse.host.phase()==old::rally::Outbound&&!reverse.guest.countdown());
    reverse.halfway();reverse.arrive();
    REQUIRE(reverse.guest.phase()==Complete&&!reverse.guest.timed());
    std::puts("OK old/new host, old/new guest and v1 decoding in both directions");
}
#endif
}
int main(){
    complete();interrupted();lost();inputBounds();delayedRace();contract();badContracts();
    interruptedPayment();delayedContract();
#ifdef HNH_TEST_REFERENCE
    compatibility();
#endif
    std::puts("OK host-clock countdown, arrival receipt, shared time, checkpoint, cancel, expiry, replay and divergence");
}
