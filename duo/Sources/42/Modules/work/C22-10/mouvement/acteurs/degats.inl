// SPDX-License-Identifier: GPL-3.0-or-later
// C22-07. Included in hnh_duo after Combat and Ennemi.
#include "combat_core.hpp"
#include "degats_core.hpp"

class Degats {
    using Id=degats06::Id;
    using Ms=degats06::Ms;
    using Reading=degats06::Reading;
    using Record=degats06::Record;
    using Cmd=shvi::ui::DrawCmd;
    degats06::Round round;
    Ref who{},other{},pinned{};
    Id generation=0,retired=0,model=0;
    unsigned role=2;
    bool unconfirmed=false;
    bool checked=false,enabled=false,canDraw=false;
    bool reportedProof=false,reportedWrite=false,reportedPair=false,reportedStop=false,reportedHud=false;
    shvi::vi::EngineBackend renderer;
    Cmd panel{},line{};
    static void report(const char* label){
        if(shvi::api() && shvi::api()->log)shvi::api()->log(label);
    }
    // The presence of drawing entry points does not mean that the player
    // can see instructions. Check the live 4PlayersCoop overlay on each
    // confirmed tick, including after a present failure or delayed startup.
    static bool displayReady(){
        return shvi::native_exists("VI_COOP_OVERLAY_READY") &&
            shvi::invoke<std::int32_t>(shvi_engine_hash("VI_COOP_OVERLAY_READY"))!=0 && dispatched();
    }
    static bool clearView(){
        // The story observer runs at a lower rate. Repeat the transition
        // checks on the actual commit frame instead of trusting a cached flag.
        if(!A::IS_SCREEN_FADED_IN() || !dispatched() ||
           !A::IS_GAMEPLAY_CAM_RENDERING() || !dispatched())return false;
        if(shvi::native_exists("GET_IS_LOADING_SCREEN_ACTIVE") &&
           (A::GET_IS_LOADING_SCREEN_ACTIVE() || !dispatched()))return false;
        if(shvi::native_exists("IS_CINEMATIC_CAM_RENDERING") &&
           (A::IS_CINEMATIC_CAM_RENDERING() || !dispatched()))return false;
        if(shvi::native_exists("IS_SCREEN_FADING_IN") &&
           (A::IS_SCREEN_FADING_IN() || !dispatched()))return false;
        if(shvi::native_exists("IS_SCREEN_FADING_OUT") &&
           (A::IS_SCREEN_FADING_OUT() || !dispatched()))return false;
        return true;
    }
    void init(){
        checked=true;
        const auto* api=shvi::api();
        if(!api || !api->native_exists) return;
        canDraw=shvi::native_exists("UI_DRAW_RECT") && shvi::native_exists("UI_DRAW_TEXT");
        if(canDraw){
            panel.kind=Cmd::Rect; panel.x=.258f; panel.y=.282f; panel.w=.484f; panel.h=.037f;
            panel.color={12,16,30,215};
            line.kind=Cmd::Text; line.align=shvi::ui::Align::Center;
            line.x=.50f; line.y=.287f; line.scale=.28f; line.font=shvi::ui::font::Regular;
            line.text.reserve(136);
        }
        // Both players need an unambiguous indication of when they can act.
        if(!canDraw){report("C22 duo: paired damage HUD unavailable");return;}
        for(const auto* name:{"GET_PLAYER_INDEX","IS_PLAYER_FREE_AIMING_AT_ENTITY",
              "IS_PED_SHOOTING","GET_CURRENT_PED_WEAPON","IS_WEAPON_A_GUN",
              "GET_ENTITY_HEALTH","GET_ENTITY_MAX_HEALTH","GET_ENTITY_CAN_BE_DAMAGED",
              "HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY","IS_PLAYER_SWITCH_IN_PROGRESS",
              "GET_ENTITY_MODEL","IS_PED_FATALLY_INJURED","SET_ENTITY_HEALTH",
              "PLAYER_PED_ID","DOES_ENTITY_EXIST","IS_PED_A_PLAYER",
              "IS_ENTITY_A_MISSION_ENTITY","IS_PED_IN_COMBAT","IS_SCREEN_FADED_IN",
              "IS_GAMEPLAY_CAM_RENDERING","GET_ENTITY_COORDS"}){
            if(!api->native_exists(shvi_engine_hash(name))){
                report("C22 duo: paired damage capability unavailable");return;
            }
        }
        enabled=true;
    }
    void hint(const char* text,bool warn=false){
        if(!canDraw)return;
        line.text=text;line.color=warn?shvi::ui::Color{255,192,132,255}:shvi::ui::Color{115,241,222,255};
        renderer.Draw(panel);renderer.Draw(line);
    }
    void close(Id current=0){
        // An interrupted handoff cannot safely be retried or rolled back.
        // Leave an explicit trace, even if a later target is successful.
        if(unconfirmed){report("C22 duo: paired damage outcome uncertain");unconfirmed=false;}
        else if(!reportedPair && (reportedProof || round.sent().phase>=degats06::Proof))
            report("C22 duo: impact interrupted before shared confirmation");
        reportedPair=reportedWrite=reportedProof=false;
        if(generation>retired) retired=generation;
        if(current>retired) retired=current;
        generation=model=0; who=other=pinned={}; round={};
    }
    void cancel(Id id){
        if(!reportedStop){report("C22 duo: paired damage suspended");reportedStop=true;}
        close(id);
        hint("Tir refusé · Reprenez la sélection avec Suppr.",true);
    }
    bool stable(unsigned slot,Ref p,Ref k,const Ennemi& enemy) const {
        return slot==role && enemy.confirmed() && generation && generation==enemy.generation() &&
            same(enemy.target(),pinned) && same(p,who) && same(k,other) &&
            valid(who) && valid(other) && valid(pinned) &&
            !same(who,other) && !same(pinned,who) && !same(pinned,other);
    }
    bool guard(const Ennemi& enemy) const {
        if(!stable(role,who,other,enemy) || !enemy.recheck(who,other))return false;
        // Repeat all high-stakes exclusions even if the acquisition adapter
        // changes its criteria later. No command acts on a network-supplied ID.
        const Ref actual=A::PLAYER_PED_ID();
        if(!dispatched() || !same(actual,who) || same(actual,pinned)) return false;
        if(!A::DOES_ENTITY_EXIST(pinned) || !dispatched() ||
           A::IS_PLAYER_SWITCH_IN_PROGRESS() || !dispatched() ||
           A::IS_PED_A_PLAYER(pinned) || !dispatched() ||
           A::IS_ENTITY_A_MISSION_ENTITY(pinned) || !dispatched() ||
           A::IS_PED_FATALLY_INJURED(pinned) || !dispatched() ||
           !A::GET_ENTITY_CAN_BE_DAMAGED(pinned) || !dispatched())return false;
        const auto targetModel=A::GET_ENTITY_MODEL(pinned);
        if(!dispatched() || !targetModel || targetModel!=model)return false;
        for(auto protectedRef:{who,other}){
            const auto m=A::GET_ENTITY_MODEL(protectedRef);
            if(!dispatched() || !m || m==model) return false;
        }
        const bool fighting=A::IS_PED_IN_COMBAT(pinned,who);
        if(!dispatched())return false;
        return fighting || (A::IS_PED_IN_COMBAT(pinned,other) && dispatched());
    }
    bool sample(Reading& r) const {
        r.maxHp=A::GET_ENTITY_MAX_HEALTH(pinned,false);
        if(!dispatched())return false;
        r.hp=A::GET_ENTITY_HEALTH(pinned);
        if(!dispatched() || !r.reasonable())return false;
        // As in probe/story_probe.cpp, the attribution flag can stay set.
        // Never clear the game's flag. Only the first fresh edge is eligible.
        r.attributed=A::HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY(pinned,who,true,true);
        if(!dispatched())return false;
        r.shooting=A::IS_PED_SHOOTING(who);
        if(!dispatched())return false;
        if(r.shooting){
            const auto id=A::GET_PLAYER_INDEX();
            if(!dispatched() || id<0)return false;
            if(!A::IS_PLAYER_FREE_AIMING_AT_ENTITY(id,pinned) || !dispatched()) return false;
            std::uint32_t gun=0;
            if(!A::GET_CURRENT_PED_WEAPON(who,shvi_p2u(&gun),0,false) || !dispatched() ||
               !gun || !A::IS_WEAPON_A_GUN(gun) || !dispatched())return false;
            r.aimedGun=true;
        }
        return true;
    }
    // The trigger counter is sent in the already authenticated combat block
    // of the very same frame. Seed it BEFORE looking for rising edges.
    bool corroborate(const Ennemi& enemy,const unsigned char* peerCue,
                     const unsigned char* ownCue,Reading& r)const{
        combat05::State mine{},theirs{};
        if(!combat05::decode(peerCue,theirs)||!combat05::decode(ownCue,mine))return false;
        r.mine=mine.shots;r.theirs=theirs.shots;
        r.myEdge=mine.shots && mine.age<=180 && (mine.flags&combat05::Fire);
        r.theirEdge=theirs.shots && theirs.age<=180;
        if(!r.theirEdge && !round.tracking())return true;
        Vec3 point{};
        r.witness=enemy.witness(who,other,&point);
        if(!r.witness || !finite(point))return true;
        int host=0,guest=0,cap=0;
        if(enemy.commonVitals(host,guest,cap) && cap==r.maxHp && (role?guest:host)==r.hp)
            r.peerHp=role?host:guest;
        constexpr unsigned mask=combat05::Aim|combat05::Armed|combat05::Direction;
        if(!r.theirEdge || (theirs.flags&mask)!=mask ||
           (theirs.flags&(combat05::Reload|combat05::Melee)))return true;
        const auto origin=A::GET_ENTITY_COORDS(other,true);
        if(!dispatched()||!finite(origin))return true;
        const float dx=point.x-origin.x,dy=point.y-origin.y,dz=point.z-origin.z;
        const float d2=dx*dx+dy*dy+dz*dz;
        const float dot=dx*theirs.x+dy*theirs.y+dz*theirs.z;
        // A broad consistency check, not a reconstruction of ballistics.
        r.aligned=d2>=4.f&&d2<=2500.f&&dot>0.f&&dot*dot>=.64f*d2;
        return true;
    }
    bool apply(const Ennemi& enemy,const Reading& expected,Ms now){
        // Consume this sequence once, even if dispatch or readback failed.
        const auto& claim=round.sent();
        const bool shooter=round.fired(role);
        const bool write=round.writing(role);
        const int to=round.outputHp();
        if(!claim.valid(role) || to<=expected.maxHp/2 || to<20 ||
           expected.hp!=(shooter?claim.after:claim.before) ||
           to!=expected.hp-(write?claim.loss():0))return false;
        Reading fresh{};
        if(!guard(enemy) || !sample(fresh) || fresh.hp!=expected.hp ||
           fresh.maxHp!=expected.maxHp || fresh.attributed!=shooter ||
           fresh.shooting!=expected.shooting || !displayReady())return false;
        if(!shooter && (fresh.shooting || !expected.witness || expected.peerHp!=claim.after))return false;
        // The passive writer has no natural bullet impact. Require a second
        // live census proving uniqueness and maintained aim at this instant.
        if(!shooter && !enemy.authorise(who,other))return false;
        if(!guard(enemy) || !clearView())return false;
        const auto before=A::GET_ENTITY_HEALTH(pinned);
        if(!dispatched() || before!=expected.hp || !stable(role,who,other,enemy))return false;
        unconfirmed=true;
        if(write){
            // Only one bounded local decrement. Never apply the shooter's
            // already observed hit again, nor write a network-supplied HP.
            const int loss=claim.loss();
            if(loss<1 || loss>32 || loss>before/4 || before-loss!=to)return false;
            A::SET_ENTITY_HEALTH(pinned,before-loss,Ref{},false,false);
            if(!dispatched() || !guard(enemy))return false;
        }
        const auto result=A::GET_ENTITY_HEALTH(pinned);
        if(!dispatched() || result!=to)return false;
        round.accepted(now);
        if(!reportedWrite){
            report(!write?"C22 duo: original impact readback, no write":
                   shooter?"C22 duo: paired damage local readback":"C22 duo: single impact replica readback");
            reportedWrite=true;
        }
        return true;
    }
public:
    void tick(unsigned slot,Ref player,Ref clone,bool safe,Ms now,const unsigned char* peer,
              unsigned char* out,const Ennemi& enemy,const unsigned char* peerCue,const unsigned char* ownCue){
        using namespace degats06;
        std::memset(out,0,32);
        const auto id=enemy.generation();
        if(slot>1 || !safe || !enemy.confirmed() || !id){
            close(id);return;
        }
        if(!checked)init();
        if(!enabled){hint("Tir synchronisé indisponible sur ce moteur.",true);return;}
        if(!displayReady()){
            if(!reportedHud){report("C22 duo: paired damage HUD unavailable");reportedHud=true;}
            if(generation)close(id);
            return;
        }
        if(id<=retired){
            hint("Tir suspendu · Renouvelez la sélection avec Suppr.",true);
            return;
        }
        if(id!=generation){
            close();
            if(id<=retired)return;
            generation=id;role=slot;who=player;other=clone;pinned=enemy.target();
            if(!stable(slot,player,clone,enemy)){cancel(id);return;}
            model=A::GET_ENTITY_MODEL(pinned);
            if(!dispatched() || !guard(enemy)){cancel(id);return;}
        }
        Record remote{};
        Reading local{};
        if(!stable(slot,player,clone,enemy) || !sample(local) ||
           !corroborate(enemy,peerCue,ownCue,local) || !Record::decode(slot^1u,peer,remote)){cancel(id);return;}
        if(!round.sent().phase && !round.start(id,1,local,now)){
            cancel(id);return;
        }
        const auto previousSequence=round.sent().sequence;
        const auto choice=round.tick(slot,now,local,remote);
        if(previousSequence!=round.sent().sequence)reportedPair=reportedWrite=reportedProof=false;
        if(choice==Choice::Stop){cancel(id);return;}
        if(round.fired(slot) && !reportedProof){
            report("C22 duo: paired damage shot observed");reportedProof=true;
        }
        if(choice==Choice::Commit && !apply(enemy,local,now)){cancel(id);return;}
        const auto& state=round.sent();
        if(state.phase==Applied && remote.phase==Applied){
            unconfirmed=false;
            if(!reportedPair){report("C22 duo: paired damage both confirmed");reportedPair=true;}
            hint("Tirs synchronisés · Vie commune vérifiée.");
        }else if(state.phase==Applied)hint("Impact vérifié ici · En attente de votre partenaire.");
        else if(state.phase>=Proof || round.tracking())hint("Impact en cours · Gardez la cible en joue.");
        else if(round.ready())hint("Tir duo · Un seul tir. L’autre garde la cible en joue.");
        else hint("Tir duo · Attendez le signal avant de tirer.");
        state.encode(out);
    }
};
