// SPDX-License-Identifier: GPL-3.0-or-later
// Included after combat_core.hpp. No host API, native handles or saved data.
#pragma once
namespace pvp42 {
using Byte=unsigned char;
using Id=std::uint32_t;
using Ms=std::uint64_t;
constexpr Byte lives=4;
constexpr Ms evidenceMs=700,minimumInterval=500,warmupMs=700;
enum Phase : Byte { None=0,Offer=1,Ready=2,Live=3,Result=4 };
struct Frame {
    Phase phase=None;
    Byte hp[2]{};
    Id id=0,shot=0,seen=0;
    bool valid(unsigned sender)const{
        if(sender>1||phase>Result)return false;
        if(!phase)return !id&&!hp[0]&&!hp[1]&&!shot&&!seen;
        if(!id||hp[0]>lives||hp[1]>lives)return false;
        if(phase!=Live&&(shot||seen))return false;
        if(phase==Result)return !sender&&(!hp[0]||!hp[1]);
        if(!hp[0]||!hp[1])return false;
        if(phase==Live)return true;
        return phase==(sender?Ready:Offer)&&hp[0]==lives&&hp[1]==lives;
    }
    static bool decode(unsigned slot,const Byte* p,Frame& x){
        if(!p||slot>1)return false;
        x={};
        if(!p[0]){
            for(int i=1;i<16;++i)if(p[i])return false;
            return true;
        }
        if(p[0]!=1||p[1]<Offer||p[1]>Result)return false;
        x.phase=Phase(p[1]);x.hp[0]=p[2];x.hp[1]=p[3];
        std::memcpy(&x.id,p+4,4);std::memcpy(&x.shot,p+8,4);std::memcpy(&x.seen,p+12,4);
        return x.valid(slot);
    }
    void encode(unsigned slot,Byte* p)const{
        std::memset(p,0,16);
        if(!phase||!valid(slot))return;
        p[0]=1;p[1]=Byte(phase);p[2]=hp[0];p[3]=hp[1];
        std::memcpy(p+4,&id,4);std::memcpy(p+8,&shot,4);std::memcpy(p+12,&seen,4);
    }
};
inline bool cue(const combat05::State& s,bool local){
    using namespace combat05;
    const unsigned required=Aim|Armed|Direction;
    return s.ok()&&s.shots&&s.age<fresh&&(s.flags&required)==required&&
           !(s.flags&(Reload|Melee))&&(!local||(s.flags&Fire));
}
// Camera offset, character size and 30 Hz pose transport make an exact ray
// intersection unreliable. This consistency bound never replaces the local
// shooter's native target lock. Units are metres from feet to feet.
inline bool aligned(const combat05::State& s,float dx,float dy,float dz){
    if(!cue(s,false))return false;
    const float d2=dx*dx+dy*dy+dz*dz;
    const float dot=dx*s.x+dy*s.y+dz*s.z;
    const float n=s.x*s.x+s.y*s.y+s.z*s.z;
    return d2>=9.f&&d2<=1600.f&&dot>0.f&&d2*n-dot*dot<=1.65f*1.65f*n;
}
struct Reading {
    Id sequence=0;
    bool witnessed=false;
};
struct Proof {
    Id high=0,claim=0;
    Ms at=0;
    bool used=false;
    void seed(Id n){high=n;claim=0;at=0;used=false;}
    bool fresh(Ms now)const{return claim&&now>=at&&now-at<=evidenceMs;}
    bool pending(Ms now)const{return !used&&fresh(now);}
    void observe(Reading s,Ms now,bool enabled){
        if(s.sequence<=high)return;
        high=s.sequence; // Never retry an invalid or unaimed rising edge.
        if(!s.witnessed||!enabled||pending(now)||(claim&&now-at<minimumInterval))return;
        claim=s.sequence;at=now;used=false;
    }
};
enum class Stage { Idle,Request,Invited,Accepted,Arming,Fighting,Finished };
class Match {
    Stage state=Stage::Idle;
    unsigned role=2,number=0,wins[2]{};
    Id id=0;
    Byte hp[2]{lives,lives};
    Ms last=0,start=0,stageAt=0,changed=0;
    Proof proof[2]{};
    void set(Stage s,Ms now){state=s;stageAt=now;}
    void enter(Ms now,Reading own,Reading peer){
        set(Stage::Fighting,now);changed=now;
        proof[role].seed(own.sequence);proof[1-role].seed(peer.sequence);
    }
    void finish(Ms now){
        set(Stage::Finished,now);
        if(bool(hp[0])!=bool(hp[1])){
            auto& score=wins[hp[0]?0:1];
            if(score<255)++score;
        }
    }
    Frame wire(Ms now)const{
        Frame w{};
        switch(state){
        case Stage::Request:w.phase=Offer;break;
        case Stage::Accepted:w.phase=Ready;break;
        case Stage::Arming:w.phase=Live;break;
        case Stage::Fighting:
            w.phase=Live;
            if(proof[role].fresh(now))w.shot=proof[role].claim;
            if(proof[1-role].fresh(now))w.seen=proof[1-role].claim;
            break;
        case Stage::Finished:if(role)return {};w.phase=Result;break;
        default:return {};
        }
        w.id=id;w.hp[0]=hp[0];w.hp[1]=hp[1];return w;
    }
    bool fight(Ms now,const Frame& peer,Reading mine,Reading theirs){
        if(peer.id!=id||(peer.phase!=Live&&!(role&&peer.phase==Result)))return false;
        if(mine.sequence<proof[role].high||theirs.sequence<proof[1-role].high)return false;
        // Don't reopen an unanswered claim. Coalesced automatic bursts are
        // a single tap. Stale or missing proof is a miss, never a delayed hit.
        const bool armed=now-stageAt>=warmupMs;
        proof[role].observe(mine,now,armed);
        proof[1-role].observe(theirs,now,armed&&theirs.sequence==peer.shot);
        if(!role){
            // P1 never copies P2 health, even if a packet claims a lower value.
            if(peer.hp[0]<hp[0]||peer.hp[1]<hp[1])return false;
            if(peer.hp[0]!=hp[0]||peer.hp[1]!=hp[1])return now-changed<=1500;
            const bool hit0=proof[0].pending(now)&&proof[0].claim==peer.seen;
            const bool hit1=proof[1].pending(now)&&proof[1].claim==peer.shot;
            if(hit0){--hp[1];proof[0].used=true;}
            if(hit1){--hp[0];proof[1].used=true;}
            if(hit0||hit1)changed=now;
        }else{
            // P2 accepts at most one point per direction and only against
            // an unconsumed local observation. The final state is held for
            // retransmission, and has no live cue fields by design.
            for(unsigned shooter=0;shooter<2;++shooter){
                const unsigned v=1-shooter;
                if(peer.hp[v]==hp[v])continue;
                if(peer.hp[v]+1!=hp[v]||!proof[shooter].pending(now))return false;
                const Id echo=shooter?peer.seen:peer.shot;
                if(peer.phase!=Result&&echo!=proof[shooter].claim)return false;
            }
            for(unsigned v=0;v<2;++v)if(peer.hp[v]!=hp[v]){
                --hp[v];proof[1-v].used=true;changed=now;
            }
        }
        if(!hp[0]||!hp[1])finish(now);
        return true;
    }
public:
    Stage stage()const{return state;}
    bool engaged()const{return state!=Stage::Idle;}
    unsigned life(unsigned p)const{return hp[p];}
    unsigned score(unsigned p)const{return wins[p];}
    bool live(Ms now)const{return state==Stage::Fighting&&now>=stageAt&&now-stageAt>=warmupMs;}
    bool newShot(unsigned p,Id seq)const{return p<2&&seq>proof[p].high;}
    void cancel(){
        state=Stage::Idle;id=0;proof[0]={};proof[1]={};
        hp[0]=hp[1]=lives;
    }
    void tick(unsigned slot,bool safe,bool press,Ms now,const Byte* remote,Byte* out,
              Reading mine={},Reading theirs={}){
        std::memset(out,0,16);
        Frame peer{};
        if(slot>1||!safe||!Frame::decode(slot^1u,remote,peer)||
           (role!=2&&role!=slot)||(engaged()&&(now<last||now-last>350))){
            cancel();return;
        }
        role=slot;last=now;
        if(state==Stage::Idle){
            if(!slot){
                if(!press||peer.phase||number>=65535)return;
                // Upper 16 bits strictly increase. Lower bytes carry the
                // previous score so a missed final screen can catch up.
                id=(++number<<16)|(wins[0]<<8)|wins[1];set(Stage::Request,now);
            }else{
                if(peer.phase!=Offer)return;
                const unsigned next=peer.id>>16,a=(peer.id>>8)&255,b=peer.id&255;
                if(next<=number||a+b>=next)return;
                number=next;id=peer.id;set(Stage::Invited,now);
                // Offer must be visible BEFORE a fresh, deliberate key edge.
            }
            start=now;hp[0]=hp[1]=lives;
        }else if(state==Stage::Finished){
            if(press||now-stageAt>=4000){cancel();return;}
        }else{
            if((press&&state!=Stage::Invited)||now-start>120000||
               (state!=Stage::Fighting&&now-start>15000)){cancel();return;}
            if(state==Stage::Request){
                if(peer.phase){
                    if(peer.phase!=Ready||peer.id!=id){cancel();return;}
                    set(Stage::Arming,now);
                }
            }else if(peer.id!=id){cancel();return;}
            else if(state==Stage::Invited){
                if(peer.phase!=Offer){cancel();return;}
                if(press&&now-stageAt>=200){
                    wins[0]=(id>>8)&255;wins[1]=id&255;set(Stage::Accepted,now);
                }
            }else if(state==Stage::Accepted||state==Stage::Arming){
                if(peer.phase==Live&&peer.hp[0]==lives&&peer.hp[1]==lives)enter(now,mine,theirs);
                else if(peer.phase!=(slot?Offer:Ready)||now-stageAt>2500){cancel();return;}
            }else if(!fight(now,peer,mine,theirs)){cancel();return;}
        }
        wire(now).encode(slot,out);
    }
};
} // namespace pvp42
