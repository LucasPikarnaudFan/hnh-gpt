// SPDX-License-Identifier: GPL-3.0-or-later
// Included inside hnh_duo. No game calls, script references or persistent state.
// P1 and P2 can agree on a numbered *manual* landmark. It is not a game objective.
#pragma once
namespace histoire06 {
using Ms=std::uint64_t;
using Id=std::uint32_t;
enum Phase : unsigned char { Free, Offer, Together, Suspended, Different, Leaving };
enum Flags : unsigned char { Ready=1, Accept=2, Reject=4, Interrupted=8 };
enum Observed : unsigned char { Unsafe=1, Fade=2, Loading=4, Switching=8, OtherView=16, NoClone=32, Unknown=64 };
struct Point {float x=0,y=0,z=0;};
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
};
struct Packet {
    Phase phase=Free;
    unsigned char flags=0,signals=Unsafe;
    Id epoch=1,seq=0,marker=0;
    Point point{};
};
inline void encode(const Packet& p,unsigned char* b){
    static_assert(sizeof(Id)==4&&sizeof(Point)==12);
    std::memset(b,0,32);b[0]=1;b[1]=p.phase;b[2]=p.flags;b[3]=p.signals;
    std::memcpy(b+4,&p.epoch,4);std::memcpy(b+8,&p.seq,4);
    std::memcpy(b+12,&p.marker,4);std::memcpy(b+16,&p.point,12);
}
inline bool parse(const unsigned char* b,bool fromHost,Packet& p){
    if(!b||b[0]!=1||b[1]>Leaving||b[2]>15||b[3]>127||b[28]||b[29]||b[30]||b[31])return false;
    p.phase=static_cast<Phase>(b[1]);p.flags=b[2];p.signals=b[3];
    std::memcpy(&p.epoch,b+4,4);std::memcpy(&p.seq,b+8,4);
    std::memcpy(&p.marker,b+12,4);std::memcpy(&p.point,b+16,12);
    if(!p.epoch||!p.seq||p.marker>9999||(p.phase==Free)!=(p.marker==0)||!finitePoint(p.point))return false;
    if(bool(p.flags&Ready)!=(p.signals==0))return false;
    if(p.signals&&(p.point.x!=0||p.point.y!=0||p.point.z!=0))return false;
    const unsigned event=p.flags&~Ready;
    if(!event)return true;
    if(p.phase==Free)return event==Accept&&(p.flags&Ready);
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
    // The authenticated channel supplies the role. Never infer it from the packet.
    bool receive(const unsigned char* b,bool host,Ms now){
        Packet p{};
        if(!parse(b,!host,p)||(host&&p.epoch>epoch))return false;
        if(seen){
            if(p.epoch<last.epoch||p.seq<last.seq)return false;
            if(p.epoch==last.epoch&&(p.marker!=last.marker||p.phase!=last.phase))return false;
            if(p.seq==last.seq){
                unsigned char exact[32];encode(last,exact);
                return std::memcmp(exact,b,32)==0 && now-received<=maxAge;
            }
        }
        seen=true;last=p;received=now;return true;
    }
    void advance(Phase next,Ms now){
        phase=next;++epoch;changed=now;matched=false;
        if(next==Free)marker=0;
    }
    void host(const Reading& s,Ms now,bool gap){
        if(phase==Free){
            if(s.home&&!s.insert&&nearby&&matched){marker=1;advance(Offer,now);}
            return;
        }
        if(phase==Leaving){
            if(s.home&&!s.insert){advance(Suspended,now);return;}
            if(matched&&paired&&(last.flags&Accept))advance(Free,now);
            return;
        }
        if(phase==Suspended||phase==Different){
            if(s.insert){advance(Leaving,now);return;}
            if(s.home&&matched&&nearby)advance(Offer,now);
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
        if(s.home&&nearby&&marker<9999){++marker;advance(Offer,now);}
    }
    void guest(const Reading& s,Ms now,bool valid,bool gap){
        const bool transition=valid&&last.epoch>epoch;
        if(transition){
            // P2 must have explicitly accepted the most recent offer before a
            // commit can enable replication. A simultaneous rejection wins.
            if(last.phase==Together){
                const bool agreed=phase==Offer&&last.epoch==epoch+1&&last.marker==marker&&event==Accept;
                event=agreed?0:Reject;
            }else if(last.phase==Free&&phase!=Free){
                // P1 can finish only after P2 acknowledged a stop.
                if(phase!=Leaving||!stopAccepted||last.epoch!=epoch+1){
                    matched=false;return;
                }
                event=0;
            }else event=0;
            epoch=last.epoch;marker=last.marker;phase=last.phase;changed=now;stopAccepted=false;
            matched=true;
        }
        if(phase==Offer||phase==Together){
            if(s.insert)event=Reject;
            else if((gap||!paired||!matched)&&event!=Reject)event=Interrupted;
            else if(phase==Offer){
                if(!nearby&&event==Accept)event=0;
                if(!transition&&event==0&&s.home&&nearby&&matched)event=Accept;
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
        if(!finitePoint(s.self)||!finitePoint(s.clone)||s.signals>127)s.signals=Unknown;
        if(s.signals)s.home=s.insert=false;
        const bool good=receive(peer,slot==0,now);
        matched=good&&last.epoch==epoch&&last.phase==phase&&last.marker==marker;
        paired=good&&!s.signals&&(last.flags&Ready)&&closeTo(s.self,s.clone,60.f,8.f)
            &&closeTo(last.point,s.clone,10.f,6.f);
        nearby=paired&&closeTo(s.self,s.clone,15.f,5.f)&&closeTo(s.self,last.point,15.f,5.f);
        const auto before=epoch;
        if(!slot)host(s,now,gap);
        else guest(s,now,good,gap);
        allowed=!gap&&paired&&matched&&!event&&(phase==Free||phase==Together);
        // Never deduce free roam from silence. Revoke on either withdrawal,
        // interrupted observations, a proposal, a state change or a lost peer.
        const bool stable=allowed&&phase==Free&&before==epoch;
        const bool other=stable&&(last.flags&Accept);
        if(!stable||(peerConsent&&!other))consent=false;
        else if(s.insert&&!s.home)consent=!consent;
        peerConsent=other;
        Packet p{};
        p.phase=phase;p.epoch=epoch;p.seq=++seq;p.marker=marker;p.signals=s.signals;
        if(!s.signals){p.flags=Ready;p.point=s.self;}
        if(slot)p.flags|=event;
        if(consent)p.flags|=Accept;
        encode(p,out);
    }
};
} // namespace histoire06
