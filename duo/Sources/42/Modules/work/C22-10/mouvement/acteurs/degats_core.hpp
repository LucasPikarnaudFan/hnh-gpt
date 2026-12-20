// SPDX-License-Identifier: GPL-3.0-or-later
// C22-07. Included inside hnh_duo. No target handles or requested HP on the wire.
#pragma once
namespace degats06 {
using Byte=unsigned char;
using Id=std::uint32_t;
using Hp=std::uint16_t;
using Ms=std::uint64_t;
enum Step:Byte { Idle=0, Observe=1, Proof=2, Decide=3, Acknowledge=4, Applied=5 };
struct Record {
    Step phase=Idle;
    Id generation=0,sequence=0;
    Hp before=0,after=0; // after ONE independently observed shot
    Byte shooters=0;    // 1 P1, 2 P2, 3 independent equal hits
    Id trigger=0;       // single shooter's combat05 rising edge, 0 on dual agreement
    Hp maximum=0;
    int loss()const{return int(before)-int(after);}
    int result()const{return int(before)-(shooters==3?2:1)*loss();}
    bool valid(unsigned sender)const{
        if(sender>1 || phase<Observe || phase>Applied || (sender==1 && phase==Decide) ||
           (sender==0 && phase==Acknowledge) || !generation || !sequence ||
           !before || before>maximum || maximum>4095 || !after)return false;
        if(phase==Observe)return !shooters && !trigger && before==after;
        if(!shooters || shooters>3 || (phase==Proof && shooters!=(1u<<sender)) ||
           (trigger!=0)!=(shooters!=3))return false;
        return loss()>=1 && loss()<=32 && loss()<=before/4 && result()>maximum/2 && result()>=20;
    }
    void encode(Byte* p)const{
        std::memset(p,0,32);p[0]=2;p[1]=phase;p[2]=shooters;
        std::memcpy(p+4,&generation,4);std::memcpy(p+8,&sequence,4);
        std::memcpy(p+12,&before,2);std::memcpy(p+14,&after,2);
        std::memcpy(p+16,&trigger,4);std::memcpy(p+20,&maximum,2);
    }
    static bool decode(unsigned sender,const Byte* p,Record& r){
        r={};
        if(!p)return true;
        if(!p[0]){
            for(int i=1;i<32;++i)if(p[i])return false;
            return true;
        }
        if(p[0]!=2 || p[3])return false;
        for(int i=22;i<32;++i)if(p[i])return false;
        r.phase=static_cast<Step>(p[1]);r.shooters=p[2];
        std::memcpy(&r.generation,p+4,4);std::memcpy(&r.sequence,p+8,4);
        std::memcpy(&r.before,p+12,2);std::memcpy(&r.after,p+14,2);
        std::memcpy(&r.trigger,p+16,4);std::memcpy(&r.maximum,p+20,2);
        return r.valid(sender);
    }
    bool agrees(const Record& p)const{
        return generation==p.generation && sequence==p.sequence && before==p.before &&
            maximum==p.maximum && after==p.after && shooters==p.shooters && trigger==p.trigger;
    }
};

// The local adapter decodes combat05 and samples the actual game separately.
// A network claim alone cannot create a hit. For the passive role, a fresh
// combat edge, held local aim, aligned partner, matching live target health
// and a final local census of the target are all necessary.
struct Reading {
    int hp=0,maxHp=0,peerHp=0;
    bool shooting=false,aimedGun=false,attributed=false;
    Id mine=0,theirs=0;
    bool myEdge=false,theirEdge=false,witness=false,aligned=false;
    bool reasonable()const{return maxHp>0 && maxHp<=4095 && hp>0 && hp<=maxHp;}
};
enum class Choice { Wait, Commit, Stop };

class Round {
    static constexpr Ms shotWindow=180,exchangeWindow=1600,stale=250,soloGrace=360;
    Record local{},theirProof{};
    Ms last=0,ends=0,shot=0,appliedAt=0,remoteAt=0;
    bool paired=false,waiting=false,held=false,spent=false,witnessHeld=false;
    Id mine=0,theirs=0,localEdge=0,remoteEdge=0;
    bool triggers(const Reading& r,Ms now){
        if(r.mine!=mine){
            if(!paired || localEdge || mine==UINT32_MAX || r.mine!=mine+1 || !r.myEdge || !r.shooting)
                return false;
            mine=localEdge=r.mine;
        }
        if(r.theirs!=theirs){
            if(!paired || remoteEdge || theirs==UINT32_MAX || r.theirs!=theirs+1 || !r.theirEdge)return false;
            theirs=remoteEdge=r.theirs;
            remoteAt=now;witnessHeld=r.aligned&&r.witness;
        }
        if(remoteEdge&&!r.witness)witnessHeld=false;
        return true;
    }
    void limit(Ms now){if(!ends)ends=now+exchangeWindow;}
    bool observeShot(unsigned slot,const Reading& r,Ms now){
        if(!paired)return r.hp==local.before&&!r.attributed&&!r.shooting;
        if(r.shooting&&!held){
            if(waiting || !r.aimedGun || !localEdge)return false;
            waiting=true;shot=now;
        }
        held=r.shooting;
        if(waiting && now-shot>shotWindow)return false;
        if(r.hp==local.before&&!r.attributed)return true;
        if(!waiting || !r.attributed)return false;
        local.after=static_cast<Hp>(r.hp);local.phase=Proof;
        local.shooters=Byte(1u<<slot);local.trigger=localEdge;
        waiting=false;limit(now);
        return local.valid(slot);
    }
    bool remember(const Record& p,Ms now){
        if(!remoteEdge || p.trigger!=remoteEdge)return false;
        if(theirProof.phase)return theirProof.agrees(p);
        if(now-remoteAt>shotWindow+stale)return false;
        theirProof=p;return true;
    }
    bool passive(const Record& hit,const Reading& r)const{
        // Never set HP from a packet. The local target must still have its
        // original health. The separate enemy observation must agree too.
        return !localEdge && !waiting && !r.shooting && !r.attributed && r.hp==local.before &&
            witnessHeld && r.witness && theirProof.agrees(hit) && r.peerHp==hit.after;
    }
public:
    bool start(Id gen,Id seq,const Reading& r,Ms now){
        if(!gen || !seq || !r.reasonable() || r.attributed || r.shooting)return false;
        *this=Round{};
        local={Observe,gen,seq,static_cast<Hp>(r.hp),static_cast<Hp>(r.hp),0,0,static_cast<Hp>(r.maxHp)};
        mine=r.mine;theirs=r.theirs;last=now;
        return true;
    }
    const Record& sent()const{return local;}
    bool tracking()const{return remoteEdge && local.phase!=Applied;}
    bool ready()const{return paired && local.phase==Observe && !localEdge && !remoteEdge;}
    bool fired(unsigned slot)const{return slot<2 && (local.shooters&(1u<<slot));}
    bool writing(unsigned slot)const{return local.shooters==3||!fired(slot);}
    int outputHp()const{return spent?local.result():0;}
    void accepted(Ms now){
        if(spent && (local.phase==Decide || local.phase==Acknowledge)){
            local.phase=Applied;appliedAt=now;
        }
    }
    Choice tick(unsigned slot,Ms now,const Reading& r,const Record& p){
        if(slot>1 || !local.valid(slot) || now<last || now-last>stale ||
           !r.reasonable() || r.maxHp!=local.maximum || (ends && now>=ends))return Choice::Stop;
        last=now;
        if(!p.phase){
            if(paired || r.hp!=local.before || r.shooting || r.attributed)return Choice::Stop;
            return Choice::Wait;
        }
        if(!p.valid(slot^1u) || p.generation!=local.generation || p.maximum!=local.maximum)return Choice::Stop;
        if(p.sequence<local.sequence){
            if(!slot && !paired && local.phase==Observe && p.phase==Applied &&
               p.sequence+1==local.sequence && r.hp==local.before && !r.shooting && !r.attributed)
                return Choice::Wait;
            return Choice::Stop;
        }
        if(local.phase==Applied){
            if(r.hp!=outputHp() || r.shooting)return Choice::Stop;
            if(slot==1 && local.sequence!=UINT32_MAX && p.sequence==local.sequence+1 &&
               p.phase==Observe && p.before==r.hp){
                // A passive host can be ready earlier than the original
                // shooter. Keep the old confirmation while the native
                // attribution flag is sticky. Never clear it artificially.
                if(r.attributed)return Choice::Wait;
                if(!start(local.generation,p.sequence,r,now))return Choice::Stop;
                paired=true;return Choice::Wait;
            }
            if(!local.agrees(p))return Choice::Stop;
            if(p.phase==Applied){
                ends=0;
                if(!slot && now-appliedAt>=400 && !r.attributed && local.sequence!=UINT32_MAX){
                    if(!start(local.generation,local.sequence+1,r,now))return Choice::Stop;
                }
            }else if(slot!=0 || p.phase!=Acknowledge)return Choice::Stop;
            return Choice::Wait;
        }
        if(spent || p.sequence!=local.sequence || p.before!=local.before ||
           (!paired && p.phase!=Observe) || !triggers(r,now))return Choice::Stop;
        if(local.phase==Observe){
            if(!observeShot(slot,r,now))return Choice::Stop;
        }else if(fired(slot)){
            if(r.hp!=local.after || !r.attributed || (r.shooting&&!held))return Choice::Stop;
            held=r.shooting;
        }else if(!passive(local,r))return Choice::Stop;
        paired=true;
        if(p.phase==Proof){
            if(!remember(p,now))return Choice::Stop;
            limit(now);
        }
        if(local.phase==Decide || local.phase==Acknowledge){
            if(!slot && (p.phase==Observe || p.phase==Proof)){
                if((local.shooters&2u) ? (p.phase!=Proof || p.after!=local.after) :
                   (p.phase!=Observe || remoteEdge))return Choice::Stop;
                return Choice::Wait;
            }
            if(!local.agrees(p))return Choice::Stop;
            if(slot&&p.phase==Decide)return Choice::Wait;
            if(p.phase!=(!slot?Acknowledge:Applied))return Choice::Stop;
            spent=true;return Choice::Commit;
        }
        if(!slot){
            if(p.phase!=Observe&&p.phase!=Proof)return Choice::Stop;
            if(local.phase==Proof&&p.phase==Proof){
                if(p.after!=local.after)return Choice::Stop;
                local.shooters=3;local.trigger=0;
            }else{
                // Keep the 06 double-shot route open for a slightly later
                // second shot. A missed or unverified shot never counts.
                if(!ends || now<ends-(exchangeWindow-soloGrace))return Choice::Wait;
                if(local.phase==Proof){
                    if(remoteEdge || theirProof.phase || p.phase!=Observe)return Choice::Stop;
                }else{
                    if(p.phase!=Proof || !passive(p,r))return Choice::Stop;
                    local.shooters=p.shooters;local.trigger=p.trigger;local.after=p.after;
                }
            }
            local.phase=Decide;
        }else{
            if(p.phase==Observe || p.phase==Proof)return Choice::Wait;
            if(p.phase!=Decide)return Choice::Stop;
            if(p.shooters==1){
                if(local.phase!=Observe || !passive(p,r))return Choice::Stop;
                local.after=p.after;
            }else if(local.phase!=Proof || p.after!=local.after ||
                (p.shooters==2 ? (p.trigger!=localEdge || remoteEdge!=0) : !remoteEdge)){
                return Choice::Stop;
            }
            local.shooters=p.shooters;local.trigger=p.trigger;local.phase=Acknowledge;limit(now);
        }
        return local.valid(slot)?Choice::Wait:Choice::Stop;
    }
};
} // namespace degats06
