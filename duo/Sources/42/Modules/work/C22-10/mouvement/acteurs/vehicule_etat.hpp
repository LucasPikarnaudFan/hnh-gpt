// SPDX-License-Identifier: GPL-3.0-or-later
// Included from vehicule.inl in hnh_duo. No handle or command crosses the wire.
#pragma once
namespace voiture {
using U32=std::uint32_t;
using Ms=std::uint64_t;
struct Etat {
    unsigned char stage=0;
    U32 ride=0,model=0;
    float x=0,y=0,z=0,yaw=0,speed=0;
    bool validFor(unsigned sender) const {
        return sender<2 && (sender ? stage==2||stage==3 : stage==1||stage==4)
            && ride && model && std::abs(x)<=30000.f && std::abs(y)<=30000.f
            && std::abs(z)<=30000.f && std::abs(yaw)<=6.284f && speed>=0.f && speed<=100.f;
    }
    static bool decode(unsigned sender,const unsigned char* b,Etat& state){
        static_assert(sizeof(float)==4 && sizeof(U32)==4);
        state={};
        if(!b||sender>1)return false;
        if(!b[0]){
            for(int i=1;i<48;++i)if(b[i])return false;
            return true;
        }
        if(b[1]||b[2]||b[3])return false;
        for(int i=32;i<48;++i)if(b[i])return false;
        state.stage=b[0];
        std::memcpy(&state.ride,b+4,4);
        std::memcpy(&state.model,b+8,4);
        std::memcpy(&state.x,b+12,4);
        std::memcpy(&state.y,b+16,4);
        std::memcpy(&state.z,b+20,4);
        std::memcpy(&state.yaw,b+24,4);
        std::memcpy(&state.speed,b+28,4);
        return state.validFor(sender);
    }
    void encode(unsigned char* b) const {
        std::memset(b,0,48);
        b[0]=stage;
        std::memcpy(b+4,&ride,4);
        std::memcpy(b+8,&model,4);
        std::memcpy(b+12,&x,4);
        std::memcpy(b+16,&y,4);
        std::memcpy(b+20,&z,4);
        std::memcpy(b+24,&yaw,4);
        std::memcpy(b+28,&speed,4);
    }
    float d2(const Etat& p) const {
        const float dx=x-p.x,dy=y-p.y;
        return dx*dx+dy*dy;
    }
    bool aligned(const Etat& p,bool moving) const {
        if(model!=p.model||ride!=p.ride)return false;
        if(!moving&&(speed>.5f||p.speed>.5f))return false;
        return d2(p)<=(moving?144.f:16.f) && std::abs(z-p.z)<=(moving?3.f:1.75f)
            && std::cos(yaw-p.yaw)>=(moving?.36f:.87f);
    }
};

// Select a bounded, short-lived native action for the owned driver only.
// Use the original clone action vocabulary, never raw network commands.
// Forward trips only. A retreating or divergent target causes braking.
inline int action(const Etat& local,const Etat& remote) {
    if(!local.aligned(remote,true)||remote.stage!=4||local.stage!=2)return 1;
    const float dx=remote.x-local.x,dy=remote.y-local.y;
    const float c=std::cos(local.yaw),s=std::sin(local.yaw);
    const float fwd=dy*c-dx*s, left=-dx*c-dy*s;
    if(fwd < -1.5f||remote.speed>25.f||local.speed>28.f)return 1;
    if(remote.speed<.35f&&fwd<1.6f)return 1;
    const float delta=std::atan2(std::sin(remote.yaw-local.yaw),std::cos(remote.yaw-local.yaw));
    const float steering=delta+std::atan2(left,4.f+local.speed*.32f);
    const float target=(std::min)(25.f,(std::max)(0.f,remote.speed+.65f*fwd));
    if(local.speed>target+1.f)return local.speed>1.5f?6:1;
    if(steering>.14f)return 7;
    if(steering<-.14f)return 8;
    if(local.speed<target-.20f)return 9;
    return 0; // let a prior, time-limited action expire
}
} // namespace voiture
