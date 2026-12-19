// SPDX-License-Identifier: GPL-3.0-or-later
// Included in hnh_duo after Ennemi. Only a dual, positively attributed
// observation can authorize one local correction on a verified free-play ped.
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
              "IS_ENTITY_A_MISSION_ENTITY","IS_PED_IN_COMBAT"}){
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
    bool apply(const Ennemi& enemy,const Reading& expected,Ms now){
        // The reducer already consumed this ticket. Even a failed dispatch or
        // uncertain readback retires it permanently; never retry the write.
        const int to=round.outputHp();
        if(!to || to>=expected.hp || expected.hp-to>32 || to<=expected.maxHp/2)return false;
        Reading fresh{};
        if(!guard(enemy) || !sample(fresh) || fresh.hp!=expected.hp ||
           fresh.maxHp!=expected.maxHp || !fresh.attributed ||
           fresh.shooting!=expected.shooting || !displayReady() || !enemy.recheck(who,other))return false;
        const auto before=A::GET_ENTITY_HEALTH(pinned);
        if(!dispatched() || before!=expected.hp || !stable(role,who,other,enemy))return false;
        unconfirmed=true;
        A::SET_ENTITY_HEALTH(pinned,to,Ref{},false,false);
        if(!dispatched() || !guard(enemy))return false;
        const auto result=A::GET_ENTITY_HEALTH(pinned);
        if(!dispatched() || result!=to)return false;
        round.accepted(now);
        if(!reportedWrite){report("C22 duo: paired damage local readback");reportedWrite=true;}
        return true;
    }
public:
    void tick(unsigned slot,Ref player,Ref clone,bool safe,Ms now,const unsigned char* peer,
              unsigned char* out,const Ennemi& enemy){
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
           !Record::decode(slot^1u,peer,remote)){cancel(id);return;}
        if(!round.sent().phase && !round.start(id,1,local,now)){
            cancel(id);return;
        }
        const auto previousSequence=round.sent().sequence;
        const auto choice=round.tick(slot,now,local,remote);
        if(previousSequence!=round.sent().sequence)reportedPair=reportedWrite=reportedProof=false;
        if(choice==Choice::Stop){cancel(id);return;}
        if(round.sent().phase>=Proof && !reportedProof){
            report("C22 duo: paired damage shot observed");reportedProof=true;
        }
        if(choice==Choice::Commit && !apply(enemy,local,now)){cancel(id);return;}
        const auto& state=round.sent();
        if(state.phase==Applied && remote.phase==Applied){
            unconfirmed=false;
            if(!reportedPair){report("C22 duo: paired damage both confirmed");reportedPair=true;}
            hint("Tirs synchronisés · Vie commune vérifiée.");
        }else if(state.phase==Applied)hint("Impact vérifié ici · En attente de votre partenaire.");
        else if(state.phase>=Proof)hint("Impact local confirmé · Attendez la validation.");
        else if(round.ready())hint("Tir duo · Visez la cible et tirez une fois chacun.");
        else hint("Tir duo · Attendez le signal avant de tirer.");
        state.encode(out);
    }
};
