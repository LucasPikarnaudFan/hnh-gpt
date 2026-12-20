// SPDX-License-Identifier: GPL-3.0-or-later
// C22-05. Session-local challenge only. Include within hnh_duo.
// Uses integral types and memcpy from the adapter. No file, save or native API.
#pragma once
namespace rally {
using Ms = std::uint64_t;
using U32 = std::uint32_t;
enum Step : unsigned char { Idle, Meet, Outbound, Inbound, Complete, Failed };
enum Flags : unsigned char { Ready=1, Confirm=2, Cancel=4, Checkpoint=8 };
constexpr U32 duration=180000, countdownTime=3000;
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
    bool available=false,up=false,down=false,contract=false;
};

// Original Duo activity. No native currency, inventory, store or save.
// The extension is carried atomically alongside the existing 32-byte frame.
// Its only data are the phase, a session-local ticket and the same epoch.
enum class Cargo : unsigned char { Off, Offer, Search, Escape, Seal, Receipt, Commit };
struct Ticket {
    Cargo code=Cargo::Off;
    Ms id=0;
    bool operator==(const Ticket& v)const{return code==v.code&&id==v.id;}
};
struct Award { Ms id; U32 points; };
constexpr U32 pot=200,share=pot/2;
constexpr Ms searchTime=2500,closedTime=120000;
static_assert(sizeof(Ms)==8&&2*share==pot);
inline Ms makeId(Ms session,U32 firstEpoch){
    // Opaque local label, never an entity ref or the IPC instance itself.
    // Sequence uniqueness within the session comes from the lower word.
    Ms x=session*0x9e3779b97f4a7c15ull;
    x=(x^(x>>29))*0xd6e8feb86659fd93ull;
    return (x&0x7fffffff00000000ull)|firstEpoch;
}
inline void writeTicket(unsigned char* b,Ticket t,U32 epoch){
    if(!b)return;
    std::memset(b,0,16);
    if(t.code==Cargo::Off)return;
    b[0]=1;b[1]=static_cast<unsigned char>(t.code);
    std::memcpy(b+4,&t.id,8);std::memcpy(b+12,&epoch,4);
}
inline bool readTicket(const unsigned char* b,const Frame& f,bool fromHost,Ticket& t){
    t={};
    if(!b)return true;
    if(!b[0]){
        for(unsigned i=1;i<16;++i)if(b[i])return false;
        return true;
    }
    if(b[0]!=1||b[1]<1||b[1]>6||b[2]||b[3])return false;
    U32 stamp=0;
    std::memcpy(&t.id,b+4,8);std::memcpy(&stamp,b+12,4);
    if(!t.id||stamp!=f.epoch)return false;
    t.code=static_cast<Cargo>(b[1]);
    switch(t.code){
        case Cargo::Offer:return f.step==Meet&&!(f.flags&Checkpoint);
        case Cargo::Search:return f.step==Outbound;
        case Cargo::Escape:return f.step==Inbound&&(!fromHost||(f.flags&Checkpoint));
        case Cargo::Seal:return f.step==Inbound&&!(f.flags&Checkpoint);
        case Cargo::Receipt:case Cargo::Commit:return f.step==Complete;
        default:return false;
    }
}
class Game {
    Frame incoming{};
    U32 epoch=1, published=0;
    Point start{};
    Step step=Idle;
    bool checkpoint=false,seen=false,connected=false,partner=false,held=false,decline=false;
    // Same 32-byte v1 frames. Meet -> Meet (new epoch) is the countdown.
    // Inbound -> Inbound without Checkpoint carries the locked host clock.
    // A terminal frame still has zero remaining as required by v1.
    bool counting=false,settling=false,returnOnly=false;
    U32 lockedRemaining=0;
    Ms received=0,deadline=0,acceptedUntil=0,remoteDeadline=0,lastNow=0,entered=0;
    Ticket ticket{},remote{};
    bool paid=false,contractFailure=false;
    std::optional<Award> award;
    Ms searchUntil=0;
    // At least 3 s countdown + 2.5 s search per site. Keep all sites
    // closed for their full two minutes even if the pair changes venues.
    struct Site { Point where{}; Ms until=0; };
    Site sites[24]{};
    unsigned nextSite=0;
    bool cargo()const{return ticket.code!=Cargo::Off;}
    void closeSite(Ms now){
        for(auto& site:sites){
            if(site.until&&near(site.where,start,.01f)){
                site.until=now+closedTime;return;
            }
        }
        sites[nextSite]={start,now+closedTime};
        nextSite=(nextSite+1)%24;
    }
    void reward(){
        if(!paid&&ticket.id&&ticket.code==Cargo::Commit&&timed()){
            closeSite(lastNow);
            paid=true;award=Award{ticket.id,share};
        }
    }
    bool validNext(const Frame& f,const Ticket& t,bool host)const{
        if(host){
            // An acknowledgement of a past phase cannot advance this one.
            if(f.epoch<epoch)return true;
            if(t==ticket)return true;
            return ticket.code==Cargo::Commit&&t.id==ticket.id&&t.code==Cargo::Receipt;
        }
        if(t.code==Cargo::Off){
            return !cargo()||(f.epoch>epoch&&(f.step==Failed||f.step==Idle||paid));
        }
        if(f.epoch==epoch){
            return t==ticket||(ticket.code==Cargo::Receipt&&t.code==Cargo::Commit&&
                              t.id==ticket.id&&timed()&&!decline);
        }
        if(f.epoch!=epoch+1)return false;
        if(!cargo()||paid)
            return !active(step)&&t.code==Cargo::Offer&&U32(t.id)==f.epoch;
        if(t.id!=ticket.id||decline||std::memcmp(&start,&f.point,12))return false;
        switch(ticket.code){
            case Cargo::Offer:return counting?t.code==Cargo::Search:
                held&&t.code==Cargo::Offer&&f.remaining<=countdownTime;
            case Cargo::Search:return held&&t.code==Cargo::Escape;
            case Cargo::Escape:return held&&t.code==Cargo::Seal&&f.remaining<=incoming.remaining;
            case Cargo::Seal:return t.code==Cargo::Receipt&&settling&&lockedRemaining;
            default:return false;
        }
    }
    bool acceptNew(const unsigned char* packet,const unsigned char* extension,bool host,Ms now,bool& cached){
        Frame frame{};
        if(!decode(packet,!host,frame))return false;
        Ticket t{};
        if(!readTicket(extension,frame,!host,t)||!validNext(frame,t,host))return false;
        if(host && frame.epoch>epoch)return false;
        if(seen && frame.seq==incoming.seq){
            unsigned char exact[32];encode(incoming,exact);
            cached=std::memcmp(exact,packet,32)==0&&remote==t;
            return false;
        }
        if(seen && (frame.epoch<incoming.epoch||frame.seq<=incoming.seq))return false;
        if(seen && frame.epoch==incoming.epoch) {
            if(frame.step!=incoming.step)return false;
            if(!host&&(std::memcmp(&frame.point,&incoming.point,12)||
                ((frame.flags^incoming.flags)&Checkpoint)||frame.remaining>incoming.remaining||
                (settling&&frame.remaining!=incoming.remaining)))return false;
        }
        incoming=frame;remote=t;received=now;seen=true;
        return true;
    }
    void advance(Step next,Ms now){
        ++epoch;step=next;entered=now;remoteDeadline=now+lossWindow;
        acceptedUntil=searchUntil=0;
        contractFailure=next==Failed&&cargo();
        if(cargo()&&(next==Idle||next==Failed)){
            ticket={};checkpoint=false;
        }
        counting=settling=false;
        if(next!=Complete)lockedRemaining=0;
        if(!active(step))deadline=0;
        if(step==Inbound)checkpoint=true;
        if(step==Idle||step==Complete)checkpoint=false;
    }
    bool goal(Point p)const{
        if(!cargo())return atGoal(step,checkpoint,start,p);
        return step==Inbound ? distance2(start,p)>=80.f*80.f :
               near(start,p,step==Outbound?5.f:10.f);
    }
    bool agree(const Observation& s)const{
        return near(s.self,s.clone)&&goal(s.self)&&goal(s.clone);
    }
    void inspectSite(bool aligned,Ms now){
        if(ticket.code!=Cargo::Search||!aligned)searchUntil=0;
        else if(!searchUntil)searchUntil=now+searchTime;
    }
    bool inspected()const{
        return ticket.code!=Cargo::Search||(searchUntil&&lastNow>=searchUntil);
    }
public:
    bool engaged()const{return active(step)||(cargo()&&!paid);}
    bool contract()const{return cargo();}
    bool failedContract()const{return contractFailure;}
    bool settled()const{return paid&&cargo();}
    bool closed(Point point,Ms now)const{
        for(const auto& site:sites)if(now<site.until&&near(point,site.where,15.f))return true;
        return false;
    }
    bool gathered(const Observation& s)const{return s.available&&agree(s);}
    U32 searchLeft(Ms now)const{
        return !searchUntil?U32(searchTime):now<searchUntil?U32(searchUntil-now):0;
    }
    std::optional<Award> takeContract(){auto value=award;award.reset();return value;}
    Step phase()const{return step;}
    U32 revision()const{return epoch;}
    bool retry()const{return checkpoint;}
    Point origin()const{return start;}
    bool live()const{return connected;}
    bool paired()const{return partner;}
    bool confirmed()const{return held;}
    bool countdown()const{return counting;}
    bool finishing()const{return settling;}
    bool resumed()const{return returnOnly;}
    bool timed()const{return step==Complete&&lockedRemaining!=0;}
    U32 resultMs()const{return timed()?duration-lockedRemaining:0;}
    Ms since()const{return entered;}
    bool canConfirm(const Observation& s)const{
        return partner&&active(step)&&!counting&&!settling&&agree(s)&&inspected();
    }
    U32 left(Ms now)const{
        if(settling)return lockedRemaining;
        return deadline>now ? static_cast<U32>(deadline-now):0;
    }
    // Neither compare the wall clocks nor predict a start on the guest.
    U32 displayRemaining(bool host,Ms now)const{return host?left(now):incoming.remaining;}
    void update(unsigned slot,Observation s,Ms now,const unsigned char* packet,unsigned char* out,
                const unsigned char* peerExt=nullptr,unsigned char* outExt=nullptr,Ms session=0){
        std::memset(out,0,32);
        if(outExt)std::memset(outExt,0,16);
        if(slot>1||now<lastNow||now>UINT64_MAX-duration||epoch==UINT32_MAX||published==UINT32_MAX)return;
        lastNow=now;
        const bool host=slot==0;
        s.available=s.available&&validPoint(s.self)&&validPoint(s.clone);
        const bool longGap=seen&&now-received>=lossWindow;
        bool cached=false;
        const bool linked=outExt&&peerExt&&session;
        const bool fresh=acceptNew(packet,linked?peerExt:nullptr,host,now,cached);
        // Repeated snapshots may be cached between packets. They must not renew a lease.
        connected=(fresh||cached)&&(now-received<=receiptWindow);
        partner=s.available&&connected&&(incoming.flags&Ready);
        if(host){
            const bool match=incoming.epoch==epoch && incoming.step==step;
            // Do not infer success from a remote claim. Check the actual clone on P1.
            const bool consistent=partner&&near(incoming.point,s.clone,8.f);
            if(step==Complete&&cargo()&&!paid){
                // Receipt echoes the frozen clock. Commit is repeated until
                // the invited player has observed the exact same result.
                if(ticket.code==Cargo::Receipt&&(s.down||!s.available||now>=remoteDeadline)){
                    advance(Failed,now);
                }else if(fresh&&match&&consistent&&remote==ticket&&timed()){
                    if(ticket.code==Cargo::Receipt)ticket.code=Cargo::Commit;
                    else reward();
                }
            }else if(active(step)){
                const bool expired=now>=remoteDeadline;
                if(fresh&&match&&consistent&&!expired)remoteDeadline=now+lossWindow;
                const bool aligned=consistent&&agree(s)&&goal(incoming.point)&&near(s.self,incoming.point);
                inspectSite(match&&aligned,now);
                const bool dual=cargo()&&step!=Meet&&!settling;
                if(dual){
                    if(!match||!aligned||!inspected())acceptedUntil=0;
                    else if(s.up)acceptedUntil=deadline;
                }
                if(s.down||!s.available||(!settling&&!counting&&now>=deadline)||expired||
                    (fresh&&match&&((incoming.flags&Cancel)||!(incoming.flags&Ready)))){
                    advance(Failed,now);
                }else if(settling){
                    // This epoch is sent repeatedly until the guest proves
                    // receipt, or the original disconnect timeout expires.
                    if(fresh&&match&&consistent){
                        advance(Complete,now);
                        if(cargo())ticket.code=Cargo::Receipt;
                    }
                }else if(counting){
                    if(!agree(s)||(fresh&&match&&!aligned))advance(Failed,now);
                    else if(now>=deadline){
                        if(!match||!aligned)advance(Failed,now);
                        else{
                            deadline=now+duration;
                            advance(checkpoint?Inbound:Outbound,now);
                            if(cargo())ticket.code=Cargo::Search;
                        }
                    }
                }else if(fresh&&match&&aligned&&(incoming.flags&Confirm)&&
                         (!dual||(inspected()&&now<acceptedUntil))){
                    if(step==Meet){
                        advance(Meet,now);
                        counting=true;deadline=now+countdownTime;
                    }else if(step==Outbound){
                        advance(Inbound,now);
                        if(cargo()){ticket.code=Cargo::Escape;closeSite(now);}
                    }
                    else{
                        const U32 finalRemaining=left(now);
                        advance(Inbound,now);
                        settling=true;lockedRemaining=finalRemaining;
                        if(cargo())ticket.code=Cargo::Seal;
                    }
                }
            }else if(s.down&&step!=Idle){
                advance(Idle,now);
            }else if(!s.down&&s.contract&&linked&&consistent&&match&&!checkpoint&&
                     near(s.self,s.clone)&&near(s.self,incoming.point)&&!closed(s.self,now)){
                start=s.self;returnOnly=false;paid=false;deadline=now+duration;
                advance(Meet,now);
                ticket={Cargo::Offer,makeId(session,epoch)};
            }else if(!s.down&&!s.contract&&s.up&&consistent&&match&&near(s.self,s.clone)&&near(s.self,incoming.point)){
                if(!checkpoint || (atGoal(Meet,true,start,s.self)&&atGoal(Meet,true,start,s.clone))){
                    ticket={};paid=false;
                    if(!checkpoint)start=s.self;
                    returnOnly=checkpoint;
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
                    contractFailure=cargo()&&incoming.step==Failed;
                    paid=false;
                    searchUntil=0;
                    const bool consecutive=incoming.epoch==epoch+1;
                    const bool sameStart=!std::memcmp(&start,&incoming.point,12);
                    const bool result=settling&&consecutive&&sameStart&&incoming.step==Complete;
                    counting=consecutive&&sameStart&&step==Meet&&incoming.step==Meet&&
                             incoming.remaining<=countdownTime&&bool(incoming.flags&Checkpoint)==checkpoint;
                    settling=consecutive&&sameStart&&step==Inbound&&incoming.step==Inbound&&
                             checkpoint&&!(incoming.flags&Checkpoint);
                    if(!result)lockedRemaining=settling?incoming.remaining:0;
                    if(incoming.step==Meet)returnOnly=(incoming.flags&Checkpoint)!=0;
                    // A simultaneous local cancel must survive a new active
                    // epoch, including the countdown and arrival handshake.
                    decline=decline&&active(step)&&active(incoming.step);
                    step=incoming.step;epoch=incoming.epoch;entered=now;
                    acceptedUntil=0;
                    if(remote.code==Cargo::Escape)closeSite(now);
                }
                ticket=remote;
                start=incoming.point;checkpoint=(incoming.flags&Checkpoint)!=0;
                deadline=incoming.remaining ? now+incoming.remaining : 0;
                if(ticket.code==Cargo::Commit&&partner)reward();
            }
            inspectSite(partner&&agree(s),now);
            if(!active(step)||!partner||s.down||!agree(s)||!inspected())acceptedUntil=0;
            if(active(step)){
                if(!s.available||s.down||!connected||longGap||(counting&&!agree(s)))decline=true;
                if(!changed&&!decline&&s.up&&canConfirm(s)&&now<deadline)
                    acceptedUntil=cargo()?deadline:now+confirmWindow;
            }
        }
        held=!decline&&now<acceptedUntil;
        Frame f{};
        f.epoch=epoch; f.seq=++published;f.step=step;
        f.flags=s.available ? Ready : 0;
        if(host){
            f.point=start;
            if(checkpoint&&!settling)f.flags|=Checkpoint;
            f.remaining=left(now);
        }else{
            if(s.available)f.point=s.self;
            // Never acknowledge a commit until it yielded a local event.
            if(ticket.code==Cargo::Commit&&!paid)f.flags=0;
            if(decline&&active(step))f.flags|=Cancel;
            if(held)f.flags|=Confirm;
        }
        encode(f,out);
        writeTicket(outExt,ticket,f.epoch);
    }
};
} // namespace rally
