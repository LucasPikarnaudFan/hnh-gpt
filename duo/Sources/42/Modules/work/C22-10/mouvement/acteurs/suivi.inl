// SPDX-License-Identifier: GPL-3.0-or-later
// Included inside hnh_duo. No timers, entity handles or player information
// are written to the log. A pose dispatch is not proof of actual movement.
class Suivi {
    using Reading=visibilite10::Reading;
    using Action=visibilite10::Action;
    using Record=c22::duo::Record;
    struct Caps {
        bool flag=shvi::native_exists("IS_ENTITY_VISIBLE");
        bool alpha=shvi::native_exists("GET_ENTITY_ALPHA");
        bool draw=shvi::native_exists("DOES_ENTITY_HAVE_DRAWABLE");
        bool screen=shvi::native_exists("IS_ENTITY_ON_SCREEN");
        bool occ=shvi::native_exists("IS_ENTITY_OCCLUDED");
        bool show=shvi::native_exists("SET_ENTITY_VISIBLE");
        bool opaque=shvi::native_exists("RESET_ENTITY_ALPHA");
        bool precise=shvi::native_exists("SET_ENTITY_COORDS_NO_OFFSET");
        bool blend=shvi::native_exists("SET_PED_DESIRED_MOVE_BLEND_RATIO");
        bool walk=shvi::native_exists("IS_PED_WALKING");
        bool run=shvi::native_exists("IS_PED_RUNNING");
        bool sprint=shvi::native_exists("IS_PED_SPRINTING");
    } cap;
    visibilite10::Watch watch;
    visibilite10::Gait gait;
    const Record* source=nullptr; // only alive from begin until finish, same tick
    Tick deadline=0,previousTick=0;
    Lease previousLease=0,exactLease=0;
    c22::Pose previousView{};
    std::optional<std::array<float,3>> previousRaw,previousLocal,previousActor;
    bool blending=false,due=false;
    Reading sample;
    static int location(Ref ped,const c22::Pose& target) {
        const auto v=A::GET_ENTITY_COORDS(ped,true);
        return dispatched()&&finite(v)?visibilite10::reached(target,v.x,v.y,v.z):-1;
    }
    static int flag(bool set){return dispatched()?int(set):-1;}
    static bool changed(std::optional<std::array<float,3>>& before,const std::array<float,3>& v){
        const auto prev=before;before=v;
        if(!prev)return false;
        const float x=(*prev)[0]-v[0],y=(*prev)[1]-v[1];
        return x*x+y*y>=.000016f;
    }
public:
    struct Counts {
        unsigned ticks=0,local=0,fresh=0,delta=0,blank=0,invalid=0,busy=0,repeat=0,expired=0,far=0,level=0,overlap=0;
        unsigned applied=0,blocked=0,waiting=0,car=0,confirmed=0,failed=0,lost=0,rejected=0;
        unsigned probes=0,actorMove=0,drift=0,reset=0,hidden=0,zero=0,noDraw=0,offscreen=0,occluded=0,unknown=0;
        unsigned repair=0,placed=0,visibility=0,blend=0,walking=0,moveProbes=0;
    } stats;
    void receive(c22::duo::Feed status,const c22::Capture* here,const Record* raw) {
        using c22::duo::Feed;
        if(here)stats.local+=changed(previousLocal,here->pos);
        else previousLocal.reset();
        if(!raw)previousRaw.reset();
        switch(status){
            case Feed::Fresh:
                ++stats.fresh;
                if(raw)stats.delta+=changed(previousRaw,raw->pose.pos);
                break;
            case Feed::Blank:++stats.blank;break;
            case Feed::Invalid:++stats.invalid;break;
            case Feed::Busy:++stats.busy;break;
            case Feed::Repeat:++stats.repeat;break;
            case Feed::Expired:++stats.expired;break;
            case Feed::NoLocal:break;
        }
        if(raw){
            const auto r=visibilite10::range(here,raw->pose);
            stats.far+=r==visibilite10::Range::Far;
            stats.level+=r==visibilite10::Range::Level;
            stats.overlap+=r==visibilite10::Range::Overlap;
        }
    }
    void begin(const Record* calm){
        source=calm;
        if(!source){watch.pause();gait.reset();blending=false;previousLease=exactLease=0;previousActor.reset();}
    }
    void before(Ref ped,Lease k,Tick now){
        due=watch.due(k,now);
        if(!due)return;
        sample={};
        if(source&&previousLease==k&&now>=previousTick&&now-previousTick<=100){
            const auto v=A::GET_ENTITY_COORDS(ped,true);
            if(dispatched()&&finite(v)){
                sample.retained=visibilite10::reached(previousView,v.x,v.y,v.z);
                stats.actorMove+=changed(previousActor,{v.x,v.y,v.z});
            }else previousActor.reset();
        }else previousActor.reset();
        if(blending&&previousLease==k){
            const int w=cap.walk?flag(A::IS_PED_WALKING(ped)):-1;
            const int r=cap.run?flag(A::IS_PED_RUNNING(ped)):-1;
            const int s=cap.sprint?flag(A::IS_PED_SPRINTING(ped)):-1;
            if(w>=0||r>=0||s>=0){
                ++stats.moveProbes;
                stats.walking+=(w==1||r==1||s==1);
            }
        }
    }
    bool place(Ref ped,Lease k,const c22::Pose& view,Tick now){
        const Vec3 at{view.pos[0],view.pos[1],view.pos[2]};
        if(exactLease==k&&source&&now>=source->stamp&&now-source->stamp<=100){
            A::SET_ENTITY_COORDS_NO_OFFSET(ped,at,false,false,false,-1.f);
            if(dispatched())return true;
            exactLease=0;
            return false; // failure is reported by the host, never replay the write
        }
        exactLease=0;
        A::SET_ENTITY_COORDS(ped,at,false,false,false,false,-1.f);
        return dispatched();
    }
    template<class MayRepair>
    void after(Ref ped,Lease k,const c22::Pose& view,Tick now,MayRepair mayRepair){
        // Already checked ownership after the positional write, with no
        // yield. This is a local gait hint only, no task or velocity change.
        if(source&&cap.blend){
            const float ratio=gait.update(k,source->seq,source->stamp,now,source->pose);
            if(ratio>0.f||blending){
                A::SET_PED_DESIRED_MOVE_BLEND_RATIO(ped,ratio);
                if(dispatched()){blending=ratio>0.f;stats.blend+=blending;}
                else {blending=false;cap.blend=false;}
            }
        }
        previousTick=now;previousLease=source?k:0;previousView=view;
        const bool calm=source&&now>=source->stamp&&now-source->stamp<=100;
        if(!calm)watch.pause();
        if(!due)return;
        sample.reached=location(ped,view);
        if(cap.flag)sample.visible=flag(A::IS_ENTITY_VISIBLE(ped));
        if(cap.alpha){
            const int a=A::GET_ENTITY_ALPHA(ped);
            if(dispatched()&&a>=0&&a<=255)sample.alpha=a;
        }
        if(cap.draw)sample.drawable=flag(A::DOES_ENTITY_HAVE_DRAWABLE(ped));
        if(cap.screen)sample.screen=flag(A::IS_ENTITY_ON_SCREEN(ped));
        if(cap.occ)sample.occluded=flag(A::IS_ENTITY_OCCLUDED(ped));
        ++stats.probes;
        stats.drift+=sample.reached==0;stats.reset+=sample.retained==0;
        stats.hidden+=sample.visible==0;stats.zero+=sample.alpha==0;
        stats.noDraw+=sample.drawable==0;stats.offscreen+=sample.screen==0;stats.occluded+=sample.occluded==1;
        stats.unknown+=(sample.visible<0||sample.alpha<0||sample.reached<0);
        const auto action=watch.observe(k,now,calm,sample);
        if(action==Action::None||!mayRepair())return;
        ++stats.repair;
        if(action==Action::ReplaceAtTarget&&cap.precise){
            // Exact same target as the already admitted view. Never issue
            // an extra step or apply an offset to overlapping participants.
            if(exactLease==k){exactLease=0;return;}
            A::SET_ENTITY_COORDS_NO_OFFSET(ped,Vec3{view.pos[0],view.pos[1],view.pos[2]},false,false,false,-1.f);
            if(dispatched()&&location(ped,view)==1){++stats.placed;exactLease=k;}
        }else if(action==Action::Show&&cap.show){
            A::SET_ENTITY_VISIBLE(ped,true);
            if(dispatched()&&flag(A::IS_ENTITY_VISIBLE(ped))==1)++stats.visibility;
        }else if(action==Action::Opaque&&cap.opaque){
            A::RESET_ENTITY_ALPHA(ped);
            if(dispatched()&&A::GET_ENTITY_ALPHA(ped)==255&&dispatched())++stats.visibility;
        }
    }
    void finish(c22::Result result,Tick now){
        source=nullptr;
        if(result!=c22::Result::Applied){watch.pause();gait.reset();blending=false;previousLease=exactLease=0;previousActor.reset();}
        auto& c=stats;
        ++c.ticks;
        c.applied+=result==c22::Result::Applied;c.waiting+=result==c22::Result::Waiting;
        c.blocked+=result==c22::Result::Blocked;
        if(!deadline)deadline=now+2000;
        if(now<deadline)return;
        char line[512]{};
        std::snprintf(line,sizeof line,
            "C22 pose: ticks=%u localMove=%u fresh=%u peerMove=%u blank=%u invalid=%u busy=%u repeat=%u expired=%u "
            "far=%u level=%u overlap=%u applied=%u blocked=%u wait=%u vehicle=%u confirmed=%u spawnFail=%u lost=%u refused=%u",
            c.ticks,c.local,c.fresh,c.delta,c.blank,c.invalid,c.busy,c.repeat,c.expired,c.far,c.level,c.overlap,
            c.applied,c.blocked,c.waiting,c.car,c.confirmed,c.failed,c.lost,c.rejected);
        shvi::api()->log(line);
        if(c.probes){
            std::snprintf(line,sizeof line,
                "C22 view: probes=%u actorMove=%u drift=%u overwritten=%u hidden=%u alpha0=%u drawable0=%u offscreen=%u occluded=%u "
                "unknown=%u repair=%u placed=%u visibility=%u gaitApi=%u gait=%u moving=%u/%u",
                c.probes,c.actorMove,c.drift,c.reset,c.hidden,c.zero,c.noDraw,c.offscreen,c.occluded,c.unknown,
                c.repair,c.placed,c.visibility,unsigned(cap.blend),c.blend,c.walking,c.moveProbes);
            shvi::api()->log(line);
        }
        stats={};deadline=now+5000;
    }
};
