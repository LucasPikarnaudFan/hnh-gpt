// SPDX-License-Identifier: GPL-3.0-or-later
// Included inside hnh_duo. No target handles or requested damage on the wire.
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
    Hp before=0,after=0; // the original independent observation, unchanged on commit
    bool valid(unsigned sender) const {
        return sender<=1 && phase>=Observe && phase<=Applied &&
            !(sender==1 && phase==Decide) && !(sender==0 && phase==Acknowledge) &&
            generation && sequence && before>0 && before<=4095 && after>0 &&
            (phase==Observe ? before==after : before>after);
    }
    void encode(Byte* p) const {
        std::memset(p,0,32);
        p[0]=1; p[1]=phase;
        std::memcpy(p+4,&generation,4);std::memcpy(p+8,&sequence,4);
        std::memcpy(p+12,&before,2);std::memcpy(p+14,&after,2);
    }
    static bool decode(unsigned sender,const Byte* p,Record& r){
        r={};
        if(!p) return true;
        if(!p[0]){
            for(int i=1;i<32;++i) if(p[i]) return false;
            return true;
        }
        if(p[0]!=1 || p[2] || p[3])return false;
        for(int i=16;i<32;++i) if(p[i]) return false;
        r.phase=static_cast<Step>(p[1]);
        std::memcpy(&r.generation,p+4,4);std::memcpy(&r.sequence,p+8,4);
        std::memcpy(&r.before,p+12,2);std::memcpy(&r.after,p+14,2);
        return r.valid(sender);
    }
};

// All values here are read in this process, by the local script thread.
struct Reading {
    int hp=0,maxHp=0;
    bool shooting=false,aimedGun=false,attributed=false;
    bool reasonable() const { return maxHp>0 && maxHp<=4095 && hp>0 && hp<=maxHp; }
};
enum class Choice { Wait, Commit, Stop };

class Round {
    static constexpr Ms shotWindow=180,exchangeWindow=1600,stale=250;
    Record local{};
    int ceiling=0;
    Ms last=0,ends=0,shot=0,appliedAt=0;
    bool paired=false,waiting=false,held=false,spent=false;
    // Refuse to synthesize a fatal hit. At most one extra local decrement
    // of at most 32 HP, retaining more than half of the local maximum.
    int candidate(int observed) const {
        const int loss=int(local.before)-observed;
        const int next=observed-loss;
        return loss>=1 && loss<=32 && loss<=local.before/4 &&
               next>ceiling/2 && next>=20 ? next : 0;
    }
    void limit(Ms now){
        if(!ends) ends=now+exchangeWindow;
    }
    bool observeShot(const Reading& r,Ms now){
        if(!paired) return r.hp==local.before && !r.attributed && !r.shooting;
        if(r.shooting && !held){
            if(waiting || !r.aimedGun) return false;
            waiting=true; shot=now;
        }
        held=r.shooting;
        if(waiting && now-shot>shotWindow) waiting=false;
        if(r.hp==local.before && !r.attributed) return true;
        // The shot and HP drop must be independently read here. An old sticky
        // attribution flag, a miss, or damage from another source cannot count.
        if(!waiting || !r.attributed || !candidate(r.hp)) return false;
        local.after=static_cast<Hp>(r.hp);local.phase=Proof;
        waiting=false;limit(now);
        return true;
    }
public:
    bool start(Id gen,Id seq,const Reading& r,Ms now){
        if(!gen || !seq || !r.reasonable() || r.attributed || r.shooting) return false;
        *this=Round{};
        local={Observe,gen,seq,static_cast<Hp>(r.hp),static_cast<Hp>(r.hp)};
        ceiling=r.maxHp; last=now;
        return true;
    }
    const Record& sent() const {return local;}
    bool ready() const {return paired && local.phase==Observe;}
    int outputHp() const {return spent?candidate(local.after):0;}
    void accepted(Ms now){
        if(spent && (local.phase==Decide || local.phase==Acknowledge)){
            local.phase=Applied;
            appliedAt=now;
        }
    }
    Choice tick(unsigned slot,Ms now,const Reading& r,const Record& p){
        if(slot>1 || !local.valid(slot) || now<last || now-last>stale ||
           !r.reasonable() || r.maxHp!=ceiling || (ends && now>=ends)) return Choice::Stop;
        last=now;
        if(!p.phase){
            if(paired || r.hp!=local.before || r.shooting || r.attributed) return Choice::Stop;
            return Choice::Wait;
        }
        if(!p.valid(slot^1u) || p.generation!=local.generation) return Choice::Stop;
        if(p.sequence<local.sequence){
            // During the handoff the guest can still be sending the prior ack.
            if(slot==0 && !paired && local.phase==Observe && p.phase==Applied &&
               p.sequence+1==local.sequence && r.hp==local.before && !r.shooting && !r.attributed)
                return Choice::Wait;
            return Choice::Stop;
        }
        if(local.phase==Applied){
            if(r.hp!=outputHp() || r.shooting) return Choice::Stop;
            if(slot==1 && local.sequence!=UINT32_MAX && p.sequence==local.sequence+1 &&
               p.phase==Observe && p.before==r.hp && !r.attributed){
                if(!start(local.generation,p.sequence,r,now)) return Choice::Stop;
                paired=true;
                return Choice::Wait;
            }
            if(p.sequence!=local.sequence || p.before!=local.before || p.after!=local.after)
                return Choice::Stop;
            if(p.phase==Applied) {
                ends=0;
                if(!slot && now-appliedAt>=400 && !r.attributed && local.sequence!=UINT32_MAX){
                    if(!start(local.generation,local.sequence+1,r,now)) return Choice::Stop;
                }
            } else if(slot!=0 || p.phase!=Acknowledge) return Choice::Stop;
            return Choice::Wait;
        }
        if(spent || p.sequence!=local.sequence || p.before!=local.before) return Choice::Stop;
        if(!paired && p.phase!=Observe) return Choice::Stop;
        if(local.phase==Observe){
            if(!observeShot(r,now))return Choice::Stop;
        }else if(r.hp!=local.after || (r.shooting&&!held)){
            return Choice::Stop;
        }else held=r.shooting;
        paired=true;
        if(p.phase==Observe) return Choice::Wait;
        limit(now);
        if(local.phase==Observe) return p.phase==Proof?Choice::Wait:Choice::Stop;
        if(p.after!=local.after || !candidate(local.after)) return Choice::Stop;
        if(slot==0){
            if(local.phase==Proof && p.phase==Proof) local.phase=Decide;
            else if(local.phase==Decide && p.phase==Acknowledge) spent=true;
            else if(!(local.phase==Decide && p.phase==Proof)) return Choice::Stop;
        }else{
            if(local.phase==Proof && p.phase==Decide) local.phase=Acknowledge;
            else if(local.phase==Acknowledge && p.phase==Applied) spent=true;
            else if(!((local.phase==Proof && p.phase==Proof) ||
                      (local.phase==Acknowledge && p.phase==Decide))) return Choice::Stop;
        }
        return spent?Choice::Commit:Choice::Wait;
    }
};
} // namespace degats06
