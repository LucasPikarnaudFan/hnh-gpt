// 4PlayersCoop 1.1.0 GPL-3.0-or-later, selected definitions only.
#include "trainer.hpp"
#include "coop_menu.h"
#include <algorithm>
#include <array>
#include <atomic>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <fstream>
#include <iterator>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <vector>
#include "auxiliary.hpp"
#include "duo_files.hpp"
#include "../sections/duo_section.hpp"
constexpr float kTwoPi = 6.28318530717958647692f;

namespace A = shvi::nativedb::all;
using Vec3 = shvi::nativedb::Vec3;
using Ref = shvi_entity_ref;

namespace {
enum class InputDevice : int {
    None = 0,
    Keyboard = 1,
    Pad1 = 2,   // XInput slot 1
    Pad2 = 3,   // XInput slot 2
    Pad3 = 4,   // XInput slot 3
    Joy0 = 5,   // WinMM connected pad #0 (e.g. PS4/PS5)
    Joy1 = 6,   // WinMM connected pad #1 (e.g. PS5/PS4)
    Joy2 = 7,   // WinMM connected pad #2
    Joy3 = 8,   // WinMM connected pad #3
    Pad0,       // Primary XInput pad, used by the single-controller demo
    Count
};
struct CloneRay {
    Vec3 from{}, aim{};
    int pellets = 1;
    float spread = 0;
    bool ignoreSelf = false, basic = false;
};

struct PendingShot {
    std::uint32_t weapon = 0, type = 0;
    int before = -1, immediate = -1;
    bool infinite = false;
    CloneRay ray{};
    Ref target{};
    int health = -1;
    bool hitBefore = false;
};

struct CloneSlot {
    Ref actor{};
    std::size_t slotId = 0;
    InputDevice device = InputDevice::None;
    bool usesNpcAppearance = false;
    Ref persChar{};
    std::string characterName = "Jason";
    std::uint32_t npcRelationship = 0;
    std::uint32_t npcDefaultRelationship = 0;
    bool npcBlockedEvents = false;
    bool wasMoving = false;
    bool wasInVeh = false;
    bool wasAiming = false;
    bool armed = false;
    float lastTaskHdgRad = -10.0f;
    float lastWalkPace = 0.0f;
    int lastDriveAction = -1;
    Vec3 lastVehPos{};
    std::uint64_t lastVehPosMs = 0;
    std::uint64_t deadSinceMs = 0;
    std::uint64_t nextReviveAttemptMs = 0;
    std::uint64_t reviveGraceUntilMs = 0;
    std::uint64_t enteredVehAtMs = 0;
    std::uint64_t lastWalkTaskMs = 0;
    std::uint64_t lastVehActionMs = 0;
    std::uint64_t lastVehToggleMs = 0;
    std::uint64_t leavePendingUntilMs = 0;
    std::uint64_t lastJumpMs = 0;
    std::uint64_t lastBreakFreeMs = 0;
    std::uint64_t lastAiLockMs = 0;
    bool underCloseAttack = false;
    // Combat & weapon state
    int weaponIdx = -1; // -1 = unarmed
    std::uint32_t lastEquippedWeapon = 0;
    std::uint32_t pendingEquipWeapon = 0;
    std::uint64_t pendingEquipUntilMs = 0;
    std::vector<std::uint32_t> extraWeapons;
    std::uint32_t clipWeapon = 0;
    PendingShot pendingShot{};
    int shotsSinceReload = 0;
    int reloadCapacity = 0;
    std::uint64_t reloadUntilMs = 0;
    std::uint64_t lastShotMs = 0;
    std::uint64_t lastAimTaskMs = 0;
    bool aimStickHeld = false;
    std::uint64_t lastPickupCheckMs = 0;
    Vec3 lastAimGo{};
    Vec3 lastAimTarget{};
    bool lastAimWalking = false;
    Ref lastAimLock{};
    Ref targetVeh{};
    int targetSeat = -2;
    std::uint64_t targetVehUntilMs = 0;
    Ref assignedVeh{};
    int assignedSeat = -2;
    std::uint64_t assignedVehUntilMs = 0;
};
bool valid(Ref ref) { return ref.lo || ref.hi; }
bool same(Ref a, Ref b) { return a.lo == b.lo && a.hi == b.hi; }
bool finite(Vec3 v) { return std::isfinite(v.x) && std::isfinite(v.y) && std::isfinite(v.z); }
float wrap_rad(float r) {
    r = std::fmod(r, kTwoPi);
    if (r < 0.0f) r += kTwoPi;
    return r;
}
enum class Cleanup { Remove, Replace, Reset };
struct Removal {
    explicit Removal(const CloneSlot& c, Cleanup kind, std::uint64_t now)
        : actor(c.actor), persChar(c.persChar), slotId(c.slotId), usesNpcAppearance(c.usesNpcAppearance),
          npcRelationship(c.npcRelationship), npcDefaultRelationship(c.npcDefaultRelationship),
          npcBlockedEvents(c.npcBlockedEvents), wasMoving(c.wasMoving), wasInVeh(c.wasInVeh),
          wasAiming(c.wasAiming), action(kind) { start(now); }

    Ref actor, persChar;
    std::size_t slotId;
    bool usesNpcAppearance;
    std::uint32_t npcRelationship, npcDefaultRelationship;
    bool npcBlockedEvents, wasMoving, wasInVeh, wasAiming;
    std::uint64_t removalDeadlineMs = 0, nextRemovalAttemptMs = 0;
    bool removalFailed = false;
    Cleanup action = Cleanup::Remove;
    std::uint64_t started = 0;
    unsigned attempts = 0, contextMisses = 0, ownerMisses = 0, faults = 0;
    bool prepared = false, claimTried = false, returned = false;
    int mission = -1, owner = -1;
    const char* reason = "queued";

    void start(std::uint64_t now) {
        started = nextRemovalAttemptMs = now;
        mission = owner = -1;
        removalDeadlineMs = now + 5000;
        removalFailed = false;
        attempts = contextMisses = ownerMisses = faults = 0;
        reason = "queued";
    }
};
std::vector<Removal> removals;
struct RemovalSupport {
    bool context, mission, owner, claim, despawn, release;
    bool keep, tasks, secondary, relationship, defaultGroup, blocked, ambient;
};
bool dispatched() {
    return shvi::api()->native_call_succeeded() != 0;
}

// Compare the original two-cell identity even if a pointer-taking native
// clears its argument. A timeout stops writes, never observation.
bool poll_removal(Removal& r, Ref player, const RemovalSupport& cap, std::uint64_t now) {
    const Ref actor = r.actor;
    const auto ok = [&](const char* failure) {
        if (dispatched()) return true;
        ++r.faults;
        r.reason = failure;
        return false;
    };
    const auto gone = [&] {
        const bool exists = A::DOES_ENTITY_EXIST(actor);
        return ok("existence-query-failed") && !exists;
    };
    const auto released = [&] {
        const bool mission = A::IS_ENTITY_A_MISSION_ENTITY(actor);
        return ok("mission-query-failed") && !mission;
    };
    if (now >= r.removalDeadlineMs) r.removalFailed = true;
    if (!valid(actor)) { r.reason = "invalid-ref"; return false; }
    if (gone()) return true;
    if (!dispatched()) return false;
    const Ref current = A::PLAYER_PED_ID();
    if (!ok("player-query-failed") || !valid(current) || same(actor, player) || same(actor, current)) {
        r.reason = "protected-or-unknown-player";
        return false;
    }
    if (r.returned && cap.mission) {
        if (released()) return true;
        if (!dispatched()) return false;
    }
    if (r.removalFailed || now < r.nextRemovalAttemptMs) return false;
    const bool persistent = valid(r.persChar);
    if (persistent && (!cap.despawn || !A::_IS_PERSISTENT_CHARACTER_VALID(r.persChar) ||
                       !same(A::_GET_PERSCHAR_PED_INDEX(r.persChar), actor))) {
        r.reason = "persistent-unavailable-or-mismatch";
        return false;
    }
    if (r.usesNpcAppearance && (!cap.release || !cap.mission)) {
        r.reason = "return-unavailable";
        return false;
    }
    if (!cap.context || !shvi::invoke<std::int32_t>(shvi_engine_hash("VI_COOP_REQUEST_PED_REMOVAL_CONTEXT"))) {
        ++r.contextMisses;
        r.reason = cap.context ? "waiting-context" : "missing-bridge";
        if (cap.context) ok("context-query-failed");
        return false;
    }
    r.mission = cap.mission ? int(A::IS_ENTITY_A_MISSION_ENTITY(actor)) : -1;
    if (cap.mission && !ok("mission-query-failed")) return false;
    r.owner = cap.owner ? int(A::DOES_ENTITY_BELONG_TO_THIS_SCRIPT(actor)) : -1;
    if (cap.owner && !ok("owner-query-failed")) return false;
    // A non-null mission context can belong to an unrelated script.
    // Do not spend a retry window or mutate that script's mission ped.
    if (!persistent && r.mission == 1 && r.owner != 1) {
        ++r.ownerMisses;
        r.reason = "waiting-mission-owner";
        return false;
    }
    r.nextRemovalAttemptMs = now + 250;
    if (!r.prepared) {
        if (cap.keep) A::SET_PED_KEEP_TASK(actor, false);
        if (cap.keep && !ok("prepare-keep-failed")) return false;
        if (cap.tasks) A::CLEAR_PED_TASKS(actor, false, false);
        if (cap.tasks && !ok("prepare-tasks-failed")) return false;
        if (cap.secondary) A::CLEAR_PED_SECONDARY_TASK(actor);
        if (cap.secondary && !ok("prepare-secondary-failed")) return false;
        if (r.usesNpcAppearance) {
            if (cap.relationship) A::SET_PED_RELATIONSHIP_GROUP_HASH(actor, r.npcRelationship);
            if (cap.relationship && !ok("prepare-relationship-failed")) return false;
            if (cap.defaultGroup) A::SET_PED_RELATIONSHIP_GROUP_DEFAULT_HASH(actor, r.npcDefaultRelationship);
            if (cap.defaultGroup && !ok("prepare-defaultGroup-failed")) return false;
            if (cap.blocked) A::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS(actor, r.npcBlockedEvents);
            if (cap.blocked && !ok("prepare-blocked-failed")) return false;
            if (cap.ambient) A::SET_PED_CAN_PLAY_AMBIENT_ANIMS(actor, true);
            if (cap.ambient && !ok("prepare-ambient-failed")) return false;
        }
        r.prepared = true;
    }
    // A missed context arms extra ticks in the core. Only back off
    // after an actual request, never skip a newly eligible tick.
    ++r.attempts;
    r.nextRemovalAttemptMs = now + (r.attempts == 1 ? 250 : r.attempts == 2 ? 500 : 1000);
    Ref copy = actor;
    if (r.usesNpcAppearance) {
        A::SET_ENTITY_AS_NO_LONGER_NEEDED(shvi_p2u(&copy));
        if (!ok("return-dispatch-failed")) return false;
        r.returned = true;
        r.reason = "return-requested";
        return gone() || (dispatched() && released());
    }
    if (persistent) {
        A::_FORCE_DESPAWN_PERSCHAR(r.persChar);
        if (!ok("despawn-dispatch-failed")) return false;
        r.reason = "despawn-requested";
    } else {
        // Never transfer a mission entity from another script. Only claim
        // a known, non-mission clone once after a direct attempt.
        if (r.attempts > 1 && !r.claimTried && cap.claim && r.mission == 0 && r.owner == 0) {
            r.claimTried = true;
            A::SET_ENTITY_AS_MISSION_ENTITY(actor, true, false);
            if (!ok("claim-dispatch-failed")) return false;
        }
        A::DELETE_PED(shvi_p2u(&copy));
        if (!ok("delete-dispatch-failed")) return false;
        r.reason = valid(copy) ? "delete-ref-kept" : "delete-ref-cleared";
    }
    return gone();
}
struct PendingSpawn {
    std::unique_ptr<trainer::Trainer> sample;
    std::uint64_t startMs = 0;
    std::uint64_t waitingSinceMs = 0;
    std::size_t slotId = 0;
    int retriesLeft = 3;
    bool slowReported = false;

    coop_menu::SlotState state() const {
        if (sample && sample->SpawnPinLost()) return coop_menu::SlotState::Untracked;
        if (sample && (sample->SpawnUncertain() || slowReported)) return coop_menu::SlotState::Waiting;
        return coop_menu::SlotState::Creating;
    }
    bool queueRetry() {
        if (!endedWithoutActor() || retriesLeft <= 0) return false;
        sample.reset();
        --retriesLeft;
        waitingSinceMs = 0;
        slowReported = false;
        return true;
    }
    bool endedWithoutActor() const {
        return sample && !sample->SpawnUncertain() && !sample->SpawnPending() &&
               !valid(sample->ConfirmedSpawn());
    }
};
bool start_spawn(std::unique_ptr<trainer::Trainer>& sample, Ref player, const char* tag) {
    const auto* api = shvi::api();
    if (!SHVI_API_HAS(api, script_object_unpin) || !api->script_object_pin || !api->script_object_unpin) {
        api->log("story_probe: clone creation requires ScriptHook VI task pins");
        return false;
    }
    sample = std::make_unique<trainer::Trainer>();
    sample->settings.requireSpawnTaskResult = true;
    sample->settings.showStatus = false;
    sample->Refresh();
    sample->Tick();
    auto feat = sample->Find("spawn.clone");
    if (!feat || !sample->Activate(*feat)) {
        api->log("story_probe: spawn.clone unavailable");
        sample.reset();
        return false;
    }
    (void)tag; (void)player;
    return true;
}
#include "duo_compat_host.inl"
void run(void*) { hnh_duo::run_duo(); }
} // namespace

extern "C" SHVI_PLUGIN_EXPORT int shvi_plugin_load(const shvi_api* api) {
    if (!shvi_api_compatible(api) || !api->native_exists ||
        !SHVI_API_HAS(api, native_call_succeeded) || !api->native_call_succeeded)
        return SHVI_E_ABI_MISMATCH;
    shvi::api() = api;
    return api->script_register(SHVI_THIS_MODULE, run, nullptr);
}
