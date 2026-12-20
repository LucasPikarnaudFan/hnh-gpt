// SPDX-License-Identifier: GPL-3.0-or-later
// Included after c22::Pose. No game calls, event queues, or entity handles.
// The relay already samples its history at -100 ms. This stage only bridges
// the last local timer/mailbox step to the independent simulation clock.
#pragma once
namespace mouvement10 {
inline bool allow(bool foot,const unsigned char* peer,const unsigned char* local) {
    constexpr unsigned blocked=histoire06::Unsafe|histoire06::Fade|histoire06::Loading|
        histoire06::Switching|histoire06::OtherView|histoire06::NoClone;
    return foot && peer && local && !peer[0] && !local[0] && !peer[112] && !local[112] &&
        !((peer[118]|local[118])&histoire06::Interrupted) &&
        !((peer[119]|local[119])&blocked) &&
        !((peer[49]|local[49])&(combat05::Fire|combat05::Melee));
}

class Visuel {
    using Pose = c22::Pose;
    using Temps = std::uint64_t;
    c22::Lease owner = 0;
    Temps lastFrame = 0, lastSequence = 0, lastStamp = 0, lastChange = 0;
    Pose source{}, visible{};

    static float distance2(const Pose& a, const Pose& b) {
        const float x=a.pos[0]-b.pos[0], y=a.pos[1]-b.pos[1], z=a.pos[2]-b.pos[2];
        return x*x+y*y+z*z;
    }
    static float arc(float angle) {
        return std::remainder(angle, 6.28318530717958647692f);
    }

public:
    void reset() { owner = 0; }

    // Only the two visual coordinates (position, yaw) are filtered. Never
    // manufacture another sequence or advance the lifetime of a held record.
    // now and stamp are Windows ticks. frameUs is a separate steady clock.
    std::optional<Pose> sample(const Pose& raw,c22::Lease lease,Temps seq,Temps stamp,
                               Temps now,Temps frameUs) {
        if(!lease || !seq || !stamp || raw.actor!=1 || !c22::valid(raw) ||
           now<stamp || now-stamp>250) {
            reset();
            return {};
        }
        // A fading/out-of-date stream cannot be turned into ongoing motion.
        if(now-stamp>64) { reset(); return raw; }
        if(owner==lease && (seq<lastSequence || stamp<lastStamp ||
           (seq==lastSequence && (stamp!=lastStamp || raw.pos!=source.pos ||
                                  raw.heading!=source.heading)))) {
            reset();
            return {};
        }

        Pose result=raw;
        const bool continuous = owner==lease && frameUs>lastFrame &&
            frameUs-lastFrame<=80000 && stamp>=lastStamp && stamp-lastStamp<=80;
        const bool changed = raw.pos!=source.pos || raw.heading!=source.heading;
        if(!continuous || changed) lastChange=frameUs;
        if(continuous && frameUs-lastChange<48000) {
            const float dt=static_cast<float>(frameUs-lastFrame);
            const float speed=raw.speed>source.speed ? raw.speed : source.speed;
            // Do not interpolate teleports, impossible steps, abrupt reversals,
            // or moves to another floor. The stream can be much coarser than
            // the draw, hence the larger of the two *intervals*, never epochs.
            const float period=static_cast<float>(stamp-lastStamp)*1000.0f;
            const float limit=0.25f + 2.0e-6f*speed*(dt>period ? dt : period);
            const float travelled=distance2(raw,source);
            const float delta=arc(raw.heading-visible.heading);
            if(travelled<=limit*limit && travelled<=2.25f &&
               std::abs(raw.pos[2]-source.pos[2])<=0.75f &&
               distance2(raw,visible)<=2.25f && std::abs(delta)<=1.57079633f) {
                // Implicit first-order interpolation: bounded, time-based and
                // convex. A constant-speed ramp lags by about 12 ms rather
                // than a whole second network buffer. Cap the spatial tail
                // to 20 cm. Never predict motion past the most recent pose.
                float keep=12000.0f/(dt+12000.0f);
                const float d2=distance2(raw,visible);
                if(keep*keep*d2>0.04f) keep=0.2f/std::sqrt(d2);
                if(d2>0.000004f) {
                    for(unsigned i=0;i<3;++i)
                        result.pos[i]=raw.pos[i]+keep*(visible.pos[i]-raw.pos[i]);
                }
                if(std::abs(delta)>0.001f) result.heading=arc(raw.heading-keep*delta);
            }
        }
        owner=lease;
        source=raw;
        visible=result;
        lastSequence=seq;
        lastStamp=stamp;
        lastFrame=frameUs;
        return result;
    }
};
} // namespace mouvement10
