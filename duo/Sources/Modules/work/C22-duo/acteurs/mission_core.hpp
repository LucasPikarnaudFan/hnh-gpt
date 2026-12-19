// SPDX-License-Identifier: GPL-3.0-or-later
// C22-05. Session-local challenge only. Include within hnh_duo.
// Uses integral types and memcpy from the adapter. No file, save or native API.
#pragma once
namespace rally {
using Ms = std::uint64_t;
using U32 = std::uint32_t;
enum Step : unsigned char { Idle, Meet, Outbound, Inbound, Complete, Failed };
enum Flags : unsigned char { Ready=1, Confirm=2, Cancel=4, Checkpoint=8 };
constexpr U32 duration=180000;
constexpr Ms receiptWindow=350, lossWindow=1600, confirmWindow=1300;
inline bool active(Step step){ return step>=Meet && step<=Inbound; }
struct Point { float x=0,y=0,z=0; };
inline bool validPoint(Point p){
    return std::abs(p.x)<=100000.f && std::abs(p.y)<=100000.f && std::abs(p.z)<=100000.f;
}
inline float distance2(Point a,Point b){
    const float x=a.x-b.x,y=a.y-b.y;
    return x*x+y*y;
}
inline bool near(Point a,Point b,float radius=10.f){
    return distance2(a,b)<=radius*radius && std::abs(a.z-b.z)<=4.f;
}
inline bool atGoal(Step step,bool retry,Point start,Point p){
    return step==Outbound || (step==Meet && retry)
        ? distance2(start,p)>=80.f*80.f : near(start,p);
}
// Separate the authoritative target and observational telemetry by channel role.
// P1 sends the origin; P2 sends its own location checked against its clone on P1.
struct Frame {
    Step step=Idle;
    unsigned char flags=0;
    U32 epoch=1, seq=0;
    Point point{};
    U32 remaining=0;
};
inline void encode(const Frame& f,unsigned char* b){
    static_assert(sizeof(Point)==12 && sizeof(U32)==4);
    std::memset(b,0,32);
    b[0]=1; b[1]=static_cast<unsigned char>(f.step); b[2]=f.flags;
    std::memcpy(b+4,&f.epoch,4);std::memcpy(b+8,&f.seq,4);
    std::memcpy(b+12,&f.point,12);std::memcpy(b+24,&f.remaining,4);
}
inline bool decode(const unsigned char* b,bool fromHost,Frame& f){
    if(!b||b[0]!=1||b[1]>Failed||b[2]>15||b[3]||b[28]||b[29]||b[30]||b[31])return false;
    f.step=static_cast<Step>(b[1]); f.flags=b[2];
    std::memcpy(&f.epoch,b+4,4);std::memcpy(&f.seq,b+8,4);
    std::memcpy(&f.point,b+12,12);std::memcpy(&f.remaining,b+24,4);
    if(!f.epoch||!f.seq||!validPoint(f.point)||f.remaining>duration)return false;
    if(fromHost) {
        if(f.flags&(Confirm|Cancel))return false;
        if((f.flags&Checkpoint)&&f.step!=Meet&&f.step!=Inbound&&f.step!=Failed)return false;
        return active(f.step)==(f.remaining!=0);
    }
    if(f.remaining||(f.flags&Checkpoint))return false;
    if(!active(f.step)&&(f.flags&(Confirm|Cancel)))return false;
    return !(f.flags&Confirm)||((f.flags&Ready)&&!(f.flags&Cancel));
}
struct Observation {
    Point self{},clone{};
    bool available=false,up=false,down=false;
};
class Game {
    Frame incoming{};
    U32 epoch=1, published=0;
    Point start{};
    Step step=Idle;
    bool checkpoint=false,seen=false,connected=false,partner=false,held=false,decline=false;
    Ms received=0,deadline=0,acceptedUntil=0,remoteDeadline=0,lastNow=0,entered=0;
    bool acceptNew(const unsigned char* packet,bool host,Ms now,bool& cached){
        Frame frame{};
        if(!decode(packet,!host,frame))return false;
        if(host && frame.epoch>epoch)return false;
        if(seen && frame.seq==incoming.seq){
            unsigned char exact[32];encode(incoming,exact);
            cached=std::memcmp(exact,packet,32)==0;
            return false;
        }
        if(seen && (frame.epoch<incoming.epoch||frame.seq<=incoming.seq))return false;
        if(seen && frame.epoch==incoming.epoch) {
            if(frame.step!=incoming.step)return false;
            if(!host&&(std::memcmp(&frame.point,&incoming.point,12)||
                ((frame.flags^incoming.flags)&Checkpoint)||frame.remaining>incoming.remaining))return false;
        }
        incoming=frame;received=now;seen=true;
        return true;
    }
    void advance(Step next,Ms now){
        ++epoch;step=next;entered=now;remoteDeadline=now+lossWindow;
        if(!active(step))deadline=0;
        if(step==Inbound)checkpoint=true;
        if(step==Idle||step==Complete)checkpoint=false;
    }
    bool agree(const Observation& s)const{
        return near(s.self,s.clone) && atGoal(step,checkpoint,start,s.self)
            && atGoal(step,checkpoint,start,s.clone);
    }
public:
    Step phase()const{return step;}
    U32 revision()const{return epoch;}
    bool retry()const{return checkpoint;}
    Point origin()const{return start;}
    bool live()const{return connected;}
    bool paired()const{return partner;}
    bool confirmed()const{return held;}
    Ms since()const{return entered;}
    bool canConfirm(const Observation& s)const{
        return partner && active(step)&&agree(s);
    }
    U32 left(Ms now)const{return deadline>now ? static_cast<U32>(deadline-now):0;}
    void update(unsigned slot,Observation s,Ms now,const unsigned char* packet,unsigned char* out){
        std::memset(out,0,32);
        if(slot>1||now<lastNow||now>UINT64_MAX-duration||epoch==UINT32_MAX||published==UINT32_MAX)return;
        lastNow=now;
        const bool host=slot==0;
        s.available=s.available&&validPoint(s.self)&&validPoint(s.clone);
        const bool longGap=seen&&now-received>=lossWindow;
        bool cached=false;
        const bool fresh=acceptNew(packet,host,now,cached);
        // Repeated snapshots may be cached between packets. They must not renew a lease.
        connected=(fresh||cached)&&(now-received<=receiptWindow);
        partner=s.available&&connected&&(incoming.flags&Ready);
        if(host){
            const bool match=incoming.epoch==epoch && incoming.step==step;
            // Do not infer success from a remote claim. Check the actual clone on P1.
            const bool consistent=partner&&near(incoming.point,s.clone,8.f);
            if(active(step)){
                const bool expired=now>=remoteDeadline;
                if(fresh&&match&&consistent&&!expired)remoteDeadline=now+lossWindow;
                if(s.down||!s.available||now>=deadline||expired||
                    (fresh&&match&&((incoming.flags&Cancel)||!(incoming.flags&Ready)))){
                    advance(Failed,now);
                }else if(fresh&&match&&consistent&&(incoming.flags&Confirm)&&
                         agree(s)&&atGoal(step,checkpoint,start,incoming.point)&&near(s.self,incoming.point)){
                    advance(step==Meet?(checkpoint?Inbound:Outbound):step==Outbound?Inbound:Complete,now);
                }
            }else if(s.down&&step!=Idle){
                advance(Idle,now);
            }else if(!s.down&&s.up&&consistent&&match&&near(s.self,s.clone)&&near(s.self,incoming.point)){
                if(!checkpoint || (atGoal(Meet,true,start,s.self)&&atGoal(Meet,true,start,s.clone))){
                    if(!checkpoint)start=s.self;
                    deadline=now+duration;
                    advance(Meet,now);
                }
            }
        }else{
            // Mirror only authenticated P1 snapshots. P2 cannot advance an objective.
            bool changed=false;
            if(fresh){
                changed=incoming.epoch!=epoch;
                if(changed){
                    step=incoming.step;epoch=incoming.epoch;entered=now;
                    acceptedUntil=0;decline=false;
                }
                start=incoming.point;checkpoint=(incoming.flags&Checkpoint)!=0;
                deadline=incoming.remaining ? now+incoming.remaining : 0;
            }
            if(!active(step)||!partner||s.down||!agree(s))acceptedUntil=0;
            if(active(step)){
                if(!s.available||s.down||!connected||longGap)decline=true;
                if(!changed&&!decline&&s.up&&canConfirm(s)&&now<deadline)acceptedUntil=now+confirmWindow;
            }
        }
        held=!host&&!decline&&now<acceptedUntil;
        Frame f{};
        f.epoch=epoch; f.seq=++published;f.step=step;
        f.flags=s.available ? Ready : 0;
        if(host){
            f.point=start;
            if(checkpoint)f.flags|=Checkpoint;
            f.remaining=left(now);
        }else{
            if(s.available)f.point=s.self;
            if(decline&&active(step))f.flags|=Cancel;
            if(held)f.flags|=Confirm;
        }
        encode(f,out);
    }
};
} // namespace rally
