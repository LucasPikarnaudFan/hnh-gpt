// SPDX-License-Identifier: GPL-3.0-or-later
// Evidence about our locally owned clone only. No handles or peer commands.
#pragma once
namespace visibilite10 {
using Ms = std::uint64_t;
enum class Range { Invalid, Far, Level, Near, Overlap };
inline Range range(const c22::Capture* here,const c22::Pose& p) {
    if(!here||p.actor!=1||!c22::valid(p))return Range::Invalid;
    const auto& at=here->pos;
    const float x=at[0]-p.pos[0],y=at[1]-p.pos[1],z=at[2]-p.pos[2];
    const float xy=x*x+y*y;
    if(!std::isfinite(xy)||!std::isfinite(z))return Range::Invalid;
    if(xy>60.f*60.f)return Range::Far;
    if(std::abs(z)>8.f)return Range::Level;
    return xy+z*z<.75f*.75f ? Range::Overlap : Range::Near;
}
constexpr bool admitted(Range r){return r==Range::Near||r==Range::Overlap;}

// All optional readings are three-state, never interpret failed dispatch as false.
struct Reading {
    int reached=-1,retained=-1,visible=-1,alpha=-1,drawable=-1,screen=-1,occluded=-1;
};
inline int reached(const c22::Pose& target,float x,float y,float z) {
    x-=target.pos[0];y-=target.pos[1];z-=target.pos[2];
    const float d2=x*x+y*y+z*z;
    return std::isfinite(d2)?int(d2<=2.5f*2.5f):-1;
}
enum class Action { None, Show, Opaque, ReplaceAtTarget };
class Watch {
    c22::Lease owner=0;
    Ms sampled=0,last=0;
    unsigned bad=0,attempts=0,good=0;
    Action problem=Action::None;
    void interrupt(){problem=Action::None;bad=good=0;}
public:
    void pause(){interrupt();}
    bool due(c22::Lease lease,Ms now) const{
        return lease&&(lease!=owner||now<sampled||now-sampled>=250);
    }
    Action observe(c22::Lease lease,Ms now,bool safe,const Reading& r) {
        if(!safe)interrupt();
        if(!due(lease,now))return Action::None;
        if(owner!=lease||now<sampled){
            *this=Watch{};owner=lease;
        }else if(now-sampled>600)interrupt();
        sampled=now;
        if(!safe||r.reached<0||r.drawable==0||(r.alpha>0&&r.alpha<255)){
            interrupt();
            return Action::None;
        }
        // Never change a pose just because the camera points away, an
        // obstacle is in front or two players stand at the same position.
        const Action current=(!r.reached||r.retained==0) ? Action::ReplaceAtTarget :
            r.visible==0?Action::Show:r.alpha==0?Action::Opaque:Action::None;
        if(current==Action::None){
            bad=0;problem=Action::None;
            // Do not renew a retry budget on missing evidence or a single
            // successful read. Require two seconds of consistent recovery.
            if(r.visible==1&&r.alpha==255){
                if(good<9&&++good==9)attempts=0;
            }else good=0;
            return Action::None;
        }
        good=0;
        if(problem!=current){problem=current;bad=0;}
        const unsigned needed=current==Action::ReplaceAtTarget?6u:3u;
        if(bad<needed)++bad;
        if(bad<needed||attempts>=4||(last&&now-last<1250))return Action::None;
        bad=0;++attempts;last=now;
        return current;
    }
};

// Derive a bounded locomotion hint only when the received positions have
// actually changed. Repeated reads, spawns, jumps, teleports and transitions
// must never make the clone keep jogging in place. No velocity injection.
class Gait {
    c22::Lease owner=0;
    Ms seq=0,stamp=0,moved=0;
    c22::Pose point{};
    float ratio=0.f;
public:
    void reset(){*this=Gait{};}
    float update(c22::Lease lease,Ms number,Ms t,Ms now,const c22::Pose& p){
        if(!lease||!number||!t||now<t||now-t>100||p.actor!=1||!c22::valid(p)){
            reset();return 0.f;
        }
        if(owner==lease&&number==seq&&stamp==t&&point.pos==p.pos){
            if(now-moved>100)ratio=0.f;
            return ratio;
        }
        if(lease!=owner||number<=seq||t<stamp||t-stamp>100||!p.gait||p.speed<.1f||p.speed>15.f){
            ratio=0.f;moved=0;
        }else{
            const float dx=p.pos[0]-point.pos[0],dy=p.pos[1]-point.pos[1];
            const float d2=dx*dx+dy*dy;
            const float limit=.15f+.002f*p.speed*float(t-stamp);
            if(d2>limit*limit||d2>1.5625f||std::abs(p.pos[2]-point.pos[2])>.60f){
                ratio=0.f;moved=0;
            }else if(d2>=.000016f){
                ratio=p.gait==1?1.f:p.gait==2?2.f:3.f;moved=t;
            }else if(now-moved>100)ratio=0.f;
        }
        owner=lease;seq=number;stamp=t;point=p;
        return ratio;
    }
};
} // namespace visibilite10
