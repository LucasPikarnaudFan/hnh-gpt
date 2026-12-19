// SPDX-License-Identifier: GPL-3.0-or-later
// Included inside hnh_duo. No host calls and no entity handles on the wire.
#pragma once
namespace combat05 {
using U32 = std::uint32_t;
using Ms = std::uint64_t;
using Byte = unsigned char;
enum Status : unsigned { Fire=1, Aim=2, Reload=4, Melee=8, Armed=16, Health=32, Direction=64 };
constexpr std::uint16_t quiet = 500;
constexpr std::uint16_t fresh = 160;

struct State {
    unsigned flags=0, hp=0;
    U32 shots=0, group=0;
    float x=0, y=0, z=0;
    std::uint16_t age=quiet;
    bool ok() const {
        if(flags>127 || hp>100 || (!(flags&Health) && hp!=0) ||
           age>quiet || (!shots && age!=quiet)) return false;
        if(!(flags&Direction)) return x==0 && y==0 && z==0 &&
            !std::signbit(x) && !std::signbit(y) && !std::signbit(z);
        const double n=double(x)*x+double(y)*y+double(z)*z;
        return std::isfinite(n) && n>=0.98 && n<=1.02;
    }
};

// Windows x64, little endian. Avoid packing or alignment assumptions.
static_assert(sizeof(float)==4, "float32 required");
inline bool encode(const State& s, Byte* p) {
    std::memset(p,0,32);
    if(!s.ok()) return false;
    p[0]=1; p[1]=Byte(s.flags); p[2]=Byte(s.hp);
    std::memcpy(p+4,&s.shots,4); std::memcpy(p+8,&s.group,4);
    std::memcpy(p+12,&s.x,4); std::memcpy(p+16,&s.y,4); std::memcpy(p+20,&s.z,4);
    std::memcpy(p+24,&s.age,2);
    return true;
}
inline bool decode(const Byte* p, State& s) {
    if(!p || p[0]!=1 || p[3]!=0) return false;
    for(unsigned i=26;i<32;++i) if(p[i]) return false;
    s.flags=p[1]; s.hp=p[2];
    std::memcpy(&s.shots,p+4,4); std::memcpy(&s.group,p+8,4);
    std::memcpy(&s.x,p+12,4); std::memcpy(&s.y,p+16,4); std::memcpy(&s.z,p+20,4);
    std::memcpy(&s.age,p+24,2);
    return s.ok();
}

// Rising edges, not bullets. A sustained automatic burst may expose only one
// edge. A failed native must not turn a held trigger into a new edge every poll.
struct Trigger {
    U32 serial=0;
    Ms last=0;
    bool held=false, sampled=false, timed=false;
    void suspend() { sampled=held=timed=false; }
    void sample(bool shooting, Ms now) {
        if(sampled && shooting && !held && serial!=UINT32_MAX) {
            ++serial; last=now; timed=true;
        }
        sampled=true; held=shooting;
    }
    void put(State& s, Ms now) const {
        s.shots=serial;
        s.age=timed && now>=last && now-last<quiet ? std::uint16_t(now-last) : quiet;
    }
};

// This channel transports state. A late/lost batch is never replayed as a
// barrage. Rebinding or entering a new epoch seeds the counter silently.
struct Cues {
    Ms flashUntil=0, lossUntil=0;
    U32 high=0;
    unsigned hp=0;
    bool seeded=false, hpKnown=false;
    void suspend() { *this={}; }
    bool receive(const State& s, Ms now) {
        if(seeded && s.shots<high) return false;
        if(seeded && s.shots>high && s.age<fresh)
            flashUntil=now+fresh-s.age;
        const bool known=(s.flags&Health)!=0;
        if(hpKnown && known && s.hp<hp) lossUntil=now+320;
        hpKnown=known; hp=s.hp; high=s.shots; seeded=true;
        return true;
    }
    bool firing(const State& s, Ms now) const { return (s.flags&Fire)!=0 || now<flashUntil; }
};
} // namespace combat05
