// SPDX-License-Identifier: GPL-3.0-or-later
// Included inside hnh_duo. No game calls, script references or persistent state.
// P1 and P2 can agree on a manual landmark or a player-selected rendezvous.
// A map point is not evidence that a title objective has been completed.
#pragma once
namespace histoire06 {
using Ms=std::uint64_t;
using Id=std::uint32_t;
enum Phase : unsigned char { Free, Offer, Together, Suspended, Different, Leaving };
enum Flags : unsigned char { Ready=1, Accept=2, Reject=4, Interrupted=8 };
enum Observed : unsigned char { Unsafe=1, Fade=2, Loading=4, Switching=8, OtherView=16, NoClone=32, Unknown=64 };
struct Point {float x=0,y=0,z=0;};
struct Goal {
    std::int16_t x=0,y=0;
    bool set()const{return x||y;}
    bool valid()const{return x>=-30000&&x<=30000&&y>=-30000&&y<=30000;}
    bool operator==(const Goal& b)const{return x==b.x&&y==b.y;}
    bool operator!=(const Goal& b)const{return !(*this==b);}
    float squared(Point p)const{
        const float dx=p.x-x,dy=p.y-y;
        return dx*dx+dy*dy;
    }
    bool matches(Goal b,float radius=25.f)const{
        return set()&&b.set()&&squared({float(b.x),float(b.y),0})<=radius*radius;
    }
};
inline Goal quantize(float x,float y){
    if(!(std::abs(x)<=30000.f&&std::abs(y)<=30000.f))return {};
    return {static_cast<std::int16_t>(std::round(x)),static_cast<std::int16_t>(std::round(y))};
}
inline bool finitePoint(Point p){
    return std::abs(p.x)<=100000.f && std::abs(p.y)<=100000.f && std::abs(p.z)<=100000.f;
}
inline bool closeTo(Point a,Point b,float radius,float height){
    const auto x=a.x-b.x,y=a.y-b.y;
    return x*x+y*y<=radius*radius && std::abs(a.z-b.z)<=height;
}
struct Reading {
    Point self{},clone{};
    unsigned char signals=0;
    bool home=false,insert=false;
    Goal waypoint{};
    bool pending=false;
};
struct Packet {
    Phase phase=Free;
    unsigned char flags=0,signals=Unsafe;
    Id epoch=1,seq=0,marker=0;
    Point point{};
    Goal destination{};
};
inline void encode(const Packet& p,unsigned char* b){
    static_assert(sizeof(Id)==4&&sizeof(Point)==12);
    std::memset(b,0,32);b[0]=1;b[1]=p.phase;b[2]=p.flags;b[3]=p.signals;
    std::memcpy(b+4,&p.epoch,4);std::memcpy(b+8,&p.seq,4);
    std::memcpy(b+12,&p.marker,4);std::memcpy(b+16,&p.point,12);
    static_assert(sizeof(Goal)==4);
    std::memcpy(b+28,&p.destination,4);
}
inline bool parse(const unsigned char* b,bool fromHost,Packet& p){
    if(!b||b[0]!=1||b[1]>Leaving||b[2]>15||b[3]>127)return false;
    p.phase=static_cast<Phase>(b[1]);p.flags=b[2];p.signals=b[3];
    std::memcpy(&p.epoch,b+4,4);std::memcpy(&p.seq,b+8,4);
    std::memcpy(&p.marker,b+12,4);std::memcpy(&p.point,b+16,12);
    std::memcpy(&p.destination,b+28,4);
    if(!p.destination.valid()||(p.phase==Free&&p.destination.set()))return false;
    if(!p.epoch||!p.seq||p.marker>9999||(p.phase==Free)!=(p.marker==0)||!finitePoint(p.point))return false;
    if(bool(p.flags&Ready)!=(p.signals==0))return false;
    if(p.signals&&(p.point.x!=0||p.point.y!=0||p.point.z!=0))return false;
    const unsigned event=p.flags&~Ready;
    if(!event)return true;
    if(p.phase==Free)return event==Accept&&(p.flags&Ready);
    if(p.phase==Together&&event==Accept)return (p.flags&Ready)&&p.destination.set();
    if(fromHost)return false;
    if(event==Accept)return (p.flags&Ready)&&(p.phase==Offer||p.phase==Leaving);
    return (event==Reject||event==Interrupted)&&(p.phase==Offer||p.phase==Together);
}
class Agreement {
    static constexpr Ms maxAge=300,ackLimit=1300;
    Packet last{};
    Id epoch=1,seq=0,marker=0;
    Phase phase=Free;
    Ms lastTick=0,received=0,changed=0;
    unsigned assigned=2;
    unsigned char event=0;
    bool seen=false,paired=false,nearby=false,allowed=false,matched=false;
    bool consent=false,peerConsent=false,stopAccepted=false;
    Goal goal{},confirmedPoint{};
    Id confirmedMarker=0;
    Ms sinceArrival=0,sinceBoth=0;
    bool inside=false,arrived=false,acceptedHere=false,bothPending=false,done=false;
    void clearArrival(){
        inside=arrived=acceptedHere=bothPending=done=false;
        sinceArrival=sinceBoth=0;
    }
    void progress(const Reading& s,Ms now,bool stable){
        if(!stable||phase!=Together||!goal.set()||event){clearArrival();return;}
        if(done)return;
        // A map pin has no trustworthy altitude. Require both avatars on the same
        // level, a real clone close to the observed peer, and sustained presence.
        if(!nearby||goal.squared(s.self)>324.f||goal.squared(s.clone)>324.f||
           goal.squared(last.point)>324.f){clearArrival();return;}
        if(!inside){inside=true;sinceArrival=now;}
        arrived=now-sinceArrival>=1000;
        if(arrived&&s.home&&!s.insert)acceptedHere=true;
        if(!acceptedHere||!(last.flags&Accept)){bothPending=false;return;}
        if(!bothPending){bothPending=true;sinceBoth=now;}
        done=now-sinceBoth>=500;
    }
    // The authenticated channel supplies the role. Never infer it from the packet.
    bool receive(const unsigned char* b,bool host,Ms now){
        Packet p{};
        if(!parse(b,!host,p)||(host&&p.epoch>epoch))return false;
        if(seen){
            if(p.epoch<last.epoch||p.seq<last.seq)return false;
            if(p.epoch==last.epoch&&(p.marker!=last.marker||p.phase!=last.phase||
                p.destination!=last.destination))return false;
            if(p.seq==last.seq){
                unsigned char exact[32];encode(last,exact);
                return std::memcmp(exact,b,32)==0 && now-received<=maxAge;
            }
        }
        seen=true;last=p;received=now;return true;
    }
    void advance(Phase next,Ms now){
        if(next==Together){confirmedMarker=marker;confirmedPoint=goal;}
        if((next==Different||next==Suspended)&&confirmedMarker){
            marker=confirmedMarker;goal=confirmedPoint;
        }
        phase=next;++epoch;changed=now;matched=false;
        if(next==Free){marker=confirmedMarker=0;goal=confirmedPoint=Goal{};}
        clearArrival();
    }
    void host(const Reading& s,Ms now,bool gap){
        if(phase==Free){
            if(s.home&&!s.insert&&nearby&&matched&&!s.pending){
                marker=1;goal=s.waypoint;advance(Offer,now);
            }
            return;
        }
        if(phase==Leaving){
            if(s.home&&!s.insert){advance(Suspended,now);return;}
            if(matched&&paired&&(last.flags&Accept))advance(Free,now);
            return;
        }
        if(phase==Suspended||phase==Different){
            if(s.insert){advance(Leaving,now);return;}
            if(s.home&&matched&&nearby&&(confirmedMarker||!s.pending)){
                if(!confirmedMarker)goal=s.waypoint;
                advance(Offer,now);
            }
            return;
        }
        if(s.insert||(matched&&(last.flags&Reject))){advance(Different,now);return;}
        if(!paired||gap||(matched&&(last.flags&Interrupted))||(!matched&&now-changed>=ackLimit)){
            advance(Suspended,now);return;
        }
        if(!matched)return;
        if(phase==Offer){
            if(nearby&&(last.flags&Accept))advance(Together,now);
            return;
        }
        if(s.home&&nearby&&marker<9999&&(!goal.set()||done)&&!s.pending){
            ++marker;
            goal=goal.matches(s.waypoint)?Goal{}:s.waypoint;
            advance(Offer,now);
        }
    }
    void guest(const Reading& s,Ms now,bool valid,bool gap){
        const bool transition=valid&&last.epoch>epoch;
        if(transition){
            // P2 must have explicitly accepted the most recent offer before a
            // commit can enable replication. A simultaneous rejection wins.
            if(last.phase==Together){
                const bool agreed=phase==Offer&&last.epoch==epoch+1&&last.marker==marker&&
                    last.destination==goal&&event==Accept;
                event=agreed?0:Reject;
                if(agreed){confirmedMarker=marker;confirmedPoint=goal;}
            }else if(last.phase==Offer){
                // Only P1 proposes, but P2 also verifies progression. A new
                // destination cannot erase a previously unconfirmed rendezvous.
                const bool resume=confirmedMarker&&last.marker==confirmedMarker&&
                    last.destination==confirmedPoint&&(phase==Different||phase==Suspended);
                const bool next=last.marker==confirmedMarker+1&&
                    (!confirmedMarker||(phase==Together&&(!goal.set()||done||
                        (acceptedHere&&bothPending))));
                event=resume||next?0:Reject;
            }else if(last.phase==Free&&phase!=Free){
                // P1 can finish only after P2 acknowledged a stop.
                if(phase!=Leaving||!stopAccepted||last.epoch!=epoch+1){
                    matched=false;return;
                }
                event=0;confirmedMarker=0;confirmedPoint={};
            }else event=0;
            epoch=last.epoch;marker=last.marker;phase=last.phase;changed=now;stopAccepted=false;
            goal=last.destination;clearArrival();
            matched=true;
        }
        if(phase==Offer||phase==Together){
            if(s.insert)event=Reject;
            else if((gap||!paired||!matched)&&event!=Reject)event=Interrupted;
            else if(phase==Offer){
                if(!nearby&&event==Accept)event=0;
                if(!transition&&event==0&&s.home&&nearby&&matched&&(!goal.set()||!s.pending)){
                    event=goal.set()&&s.waypoint.set()&&!goal.matches(s.waypoint)?Reject:Accept;
                }
            }
        }else if(phase==Leaving){
            if(!paired||!matched||gap)event=0;
            else if(!transition&&s.insert){event=Accept;stopAccepted=true;}
        }
    }
public:
    bool canFight()const{return allowed;}
    bool freeRoam()const{return allowed&&phase==Free&&consent&&peerConsent;}
    bool attested()const{return consent;}
    bool otherAttested()const{return peerConsent;}
    bool ready()const{return paired;}
    bool close()const{return nearby;}
    bool sameState()const{return matched;}
    Phase state()const{return phase;}
    Id number()const{return marker;}
    Id checkpoint()const{return confirmedMarker;}
    Goal destination()const{return goal;}
    bool atGoal()const{return arrived;}
    bool checkedIn()const{return acceptedHere;}
    bool completed()const{return done;}
    Id revision()const{return epoch;}
    unsigned char intent()const{return event;}
    unsigned char remoteSignals()const{return seen?last.signals:Unsafe;}
    void update(unsigned slot,Reading s,Ms now,const unsigned char* peer,unsigned char* out){
        std::memset(out,0,32);
        allowed=paired=nearby=matched=false;
        if(slot>1||(assigned!=2&&slot!=assigned)||seq==UINT32_MAX||epoch==UINT32_MAX||now<lastTick){
            consent=peerConsent=false;return;
        }
        assigned=slot;
        const bool gap=seen&&(now-received>maxAge||now-lastTick>maxAge);
        lastTick=now;
        if(!finitePoint(s.self)||!finitePoint(s.clone)||s.signals>127||!s.waypoint.valid())s.signals=Unknown;
        if(s.signals)s.home=s.insert=false;
        const bool good=receive(peer,slot==0,now);
        matched=good&&last.epoch==epoch&&last.phase==phase&&last.marker==marker&&last.destination==goal;
        paired=good&&!s.signals&&(last.flags&Ready)&&closeTo(s.self,s.clone,60.f,8.f)
            &&closeTo(last.point,s.clone,10.f,6.f);
        nearby=paired&&closeTo(s.self,s.clone,15.f,5.f)&&closeTo(s.self,last.point,15.f,5.f);
        const auto before=epoch;
        if(!slot)host(s,now,gap);
        else guest(s,now,good,gap);
        allowed=!gap&&paired&&matched&&!event&&(phase==Free||phase==Together);
        progress(s,now,allowed&&before==epoch);
        // Never deduce free roam from silence. Revoke on either withdrawal,
        // interrupted observations, a proposal, a state change or a lost peer.
        const bool stable=allowed&&phase==Free&&before==epoch;
        const bool other=stable&&(last.flags&Accept);
        if(!stable||(peerConsent&&!other)||(!slot&&s.home))consent=false;
        else if(s.insert&&!s.home)consent=!consent;
        peerConsent=other;
        Packet p{};
        p.phase=phase;p.epoch=epoch;p.seq=++seq;p.marker=marker;p.signals=s.signals;p.destination=goal;
        if(!s.signals){p.flags=Ready;p.point=s.self;}
        if(slot)p.flags|=event;
        if(consent||acceptedHere)p.flags|=Accept;
        encode(p,out);
    }
};
} // namespace histoire06
