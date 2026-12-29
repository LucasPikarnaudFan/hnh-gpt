// ScriptHook VI trainer: the mod-menu logic (no rendering, no D3D hook).
//
//   Trainer        a registry of features in categories (player, weapons, vehicle, teleport, time,
//                  weather, world, misc). Each feature names the natives it needs.
//   Refresh()      asks the host which of those natives are bound in the running build
//                  (ABI 1.5 native_exists) and enables only the features it can serve.
//   Tick()         once per frame from a script fiber: refreshes the player/vehicle context and
//                  re-applies the toggles that have to be held (every frame or every interval).
//   BuildMenu()    fills a shvi::ui::Menu; drawing is whatever ui::Backend the plugin picks.
//
// Natives are called through the generated NativeDB wrappers (shvi/natives_full.hpp). Every name has
// a confidence (shvi/natives_meta.inc). A feature is "experimental" when its weakest native is not at
// least corroborated by the code layout, or when the meaning of an argument is a guess; experimental
// features stay off until the user allows them (Settings).
//
// Story mode / offline only: the host's online guard still applies to every call made here.
#pragma once
#include <shvi/natives_full.hpp>
#include <shvi/shvi.hpp>
#include <shvi/ui.hpp>

#include <algorithm>
#include <array>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <ctime>
#include <functional>
#include <string>
#include <unordered_map>
#include <vector>

namespace trainer {

namespace A = shvi::nativedb::all;
using shvi::nativedb::Vec3;
using Ref = shvi_entity_ref;

// ------------------------------------------------------------------ data
struct HashName {
    std::uint32_t hash;
    const char* name;
    int uses;
};
#include "trainer_data.inc"

// Reads and writes of script objects the trainer does not own (the experimental task features). On MSVC
// they run under SEH; elsewhere there is no portable fault guard yet, so they are refused (return false)
// and those features report "unreadable" instead of risking a crash.
namespace guarded {
#if defined(_MSC_VER)
inline bool Copy(void* dst, std::uintptr_t src, std::size_t n) {
    __try {
        std::memcpy(dst, reinterpret_cast<const void*>(src), n);
        return true;
    } __except (1) {
        return false;
    }
}
inline bool Bump16(std::uintptr_t at) {
    __try {
        ++*reinterpret_cast<std::uint16_t*>(at);
        return true;
    } __except (1) {
        return false;
    }
}
#else
inline bool Copy(void*, std::uintptr_t, std::size_t) { return false; }
inline bool Bump16(std::uintptr_t) { return false; }
#endif
}  // namespace guarded

enum class Conf : std::uint8_t { Verified = 0, Corroborated = 1, Inferred = 2, Guide = 3, Conflict = 4, Denied = 5, Unknown = 6 };

struct NativeMeta {
    const char* name;
    int conf;
};
inline constexpr NativeMeta kNativeMeta[] = {
#include <shvi/natives_meta.inc>
};

inline Conf ConfidenceOf(const char* name) {
    std::size_t lo = 0, hi = sizeof(kNativeMeta) / sizeof(kNativeMeta[0]);
    while (lo < hi) {
        std::size_t mid = (lo + hi) / 2;
        int c = std::strcmp(kNativeMeta[mid].name, name);
        if (c == 0) return static_cast<Conf>(kNativeMeta[mid].conf);
        if (c < 0) lo = mid + 1;
        else hi = mid;
    }
    return Conf::Unknown;
}
inline const char* ConfName(Conf c) {
    switch (c) {
        case Conf::Verified: return "verified";
        case Conf::Corroborated: return "corroborated";
        case Conf::Inferred: return "inferred";
        case Conf::Guide: return "guide";
        case Conf::Conflict: return "conflict";
        case Conf::Denied: return "denied";
        default: return "unknown";
    }
}

// ------------------------------------------------------------------ helpers
inline bool Valid(const Ref& r) { return r.lo != 0 || r.hi != 0; }
inline bool Same(const Ref& a, const Ref& b) { return a.lo == b.lo && a.hi == b.hi; }
// Headings are radians in GTA VI: seen in game (3.8 for a forward vector at 219 degrees) and in the code of both natives.
inline constexpr float kRadToDeg = 57.29578f, kDegToRad = 0.017453292f;
inline Vec3 V(float x, float y, float z) { return Vec3{x, y, z, 0.0f}; }
inline Vec3 Add(const Vec3& a, const Vec3& b) { return V(a.x + b.x, a.y + b.y, a.z + b.z); }
inline Vec3 Mul(const Vec3& a, float s) { return V(a.x * s, a.y * s, a.z * s); }
inline float Dist2(const Vec3& a, const Vec3& b) {
    float dx = a.x - b.x, dy = a.y - b.y, dz = a.z - b.z;
    return dx * dx + dy * dy + dz * dz;
}

// joaat of a lower-cased name: how the game hashes model, weapon and weather names.
inline std::uint32_t HashName32(std::string_view s) {
    std::uint32_t h = 0;
    for (char ch : s) {
        if (ch >= 'A' && ch <= 'Z') ch = static_cast<char>(ch - 'A' + 'a');
        h += static_cast<std::uint8_t>(ch); h += h << 10; h ^= h >> 6;
    }
    h += h << 3; h ^= h >> 11; h += h << 15;
    return h;
}
// "name" or "0xHEX" -> hash (a user list entry)
inline std::uint64_t ParseHashEntry(const std::string& e) {
    if (e.size() > 2 && e[0] == '0' && (e[1] == 'x' || e[1] == 'X')) return std::strtoull(e.c_str() + 2, nullptr, 16);
    // "name  0xKEY": a display name followed by the 64-bit key (names alone do not resolve in GTA VI)
    std::size_t k = e.rfind(" 0x");
    if (k != std::string::npos) return std::strtoull(e.c_str() + k + 3, nullptr, 16);
    return HashName32(e);
}
inline std::uint64_t PackXY(const Vec3& v) { return shvi_f2u(v.x) | (shvi_f2u(v.y) << 32); }

// GTA VI model keys are 64 bits and neither half is the name's joaat (model info +0x68 holds that) (seen in game
// 2026-11-26: the player's model is 0x6B13B6B43F959856; IS_MODEL_A_PED is 1 for it and 0 for 0x3F959856). The
// generated wrappers type models as a 32-bit Hash and drop the high half, so model natives go through these.
using ModelKey = std::uint64_t;
inline ModelKey ModelOf(const Ref& r) {
    return shvi::invoke<std::uint64_t>(shvi::sdk::EngineHash("GET_ENTITY_MODEL"), r.lo, r.hi);
}
inline bool ModelQuery(std::string_view native, ModelKey m) {
    return (shvi::invoke<std::uint64_t>(shvi::sdk::EngineHash(native), m) & 0xFF) != 0;
}

// Async natives build a script Task before they do anything and take its type as their last argument:
// a token for Task<T> in the calling script program's type space. A plugin is not a script program.
// Both built-in types were tried in game on 2026-11-25 and neither works:
//   0x8000002F  System.Threading.Tasks.Task`1 (run 8): the native returned a task, and seconds later the
//               garbage collector crashed on it. An object of the open generic type has no runtime type.
//   0x8000002E  System.Threading.Tasks.Task (run 9): the native faulted inside task setup; the game exited.
// So these calls need a real instantiated Task<T> from a loaded program. The way to get one is to call the
// game's own script wrappers (module "native": func_018247 creates a ped, func_01BE38 an object) through
// the VM instead of the native. Until the hook can call script functions, the features are blocked.
inline constexpr std::int32_t kTaskTypeToken = static_cast<std::int32_t>(0x8000002Eu);
// Argument forms: where a native takes flags whose meaning is not known, the trainer passes the form shipped
// scripts use most (tally of literal call sites, 2026-11-25). SET_WEATHER_TYPE only worked in game in that form.
inline constexpr const char* kAsyncBlocked = "needs a script-side Task<T>: crashed the game in runs 8 and 9";
// Creation through the script wrappers (runs 10-15): with every flag zero the wrapper returns a task and
// nothing is created; with the flags a shipped script sets, the engine allocates a pooled object and
// faults in the allocator (0x1406728F0), because the per-thread table it registers objects in (script
// heap +0x17D8) is not valid on the worker thread at tick time. Entering the engine's script scope first
// is the likely fix; that path crashed on its first try and is now only fail-safe, not working.
inline constexpr const char* kSpawnBlocked = "the ped is not created (flags zero) or the engine faults (script flags): runs 10-15";
// What unblocked it (2026-11-26): the native registers its task under a weak GC handle, so the task was reclaimed
// and the request died with it; ABI 1.7 script_object_pin holds a strong one. And the model must be the full
// 64-bit key: with the 32-bit hash the creation fails its model check and completes at once with no entity.
inline constexpr const char* kSpawnChecked = "2026-11-26: ped and object creation through the script wrappers completes with the new entity once the task is pinned (ABI 1.7) and the model is the full 64-bit key";

}  // namespace trainer
#include "hnh_look.hpp"
#include "hnh_james.hpp"
#include "hnh_meteo.hpp"
#include "hnh_objets.hpp"
namespace trainer {

enum class Category { Player, Body, Look, Money, Weapons, Vehicle, Spawn, Teleport, Time, Weather, World, Misc, Count };
inline const char* CategoryName(Category c) {
    static const char* n[] = {"PLAYER", "BODY", "LOOK", "MONEY AND ITEMS", "WEAPONS", "VEHICLE", "SPAWN", "TELEPORT", "TIME", "WEATHER", "WORLD", "MISC"};
    return n[static_cast<int>(c)];
}

// What a feature sees each frame.
struct Ctx {
    Ref ped{};             // player ped
    Ref veh{};             // vehicle the player uses, or zero
    bool inVehicle = false;
    std::uint32_t nowMs = 0;
    float dt = 0.0f;
    Ref Target() const { return inVehicle ? veh : ped; }  // what "teleport me" moves
};

enum class Kind { Action, Toggle, Int, Float, Choice };
enum class Hold { None, Interval, Frame };  // how a switched-on toggle is kept applied
enum class Sur : std::uint8_t { Rien, Personnage, Vehicule };  // HNH : ce qu'une option change ; quand il change, l'ancien est remis

struct Feature {
    std::string id, label;
    Category cat = Category::Misc;
    Kind kind = Kind::Action;
    Hold hold = Hold::None;
    std::vector<const char*> needs;  // every native the feature calls
    bool guess = false;              // an argument's meaning is assumed (GTA V analogy), not checked
    const char* blocked = nullptr;   // set when the feature is known not to work: never run, the label says why
    bool scriptCall = false;         // goes through a script function (ABI 1.6 script_function_call)
    const char* checked = nullptr;   // confirmed by read-back in the running game (which run, what it showed):
                                     // lifts "experimental" whatever the names' confidence
    bool fresh = false;              // HNH : ecrit par nous, jamais essaye en jeu. Pas verrouille : le menu ne tourne que sur une copie
    bool mirror = false;             // HNH : `on` montre l'etat du jeu (un outil debloque) : « tout eteindre » n'y touche pas
    bool cachee = false;             // HNH : sans objet pour le personnage joue (les lignes « James Lee » quand ce n'est pas Jason)
    // state
    bool on = false;
    int i = 0, imin = 0, imax = 0, istep = 1;
    float f = 0, fmin = 0, fmax = 0, fstep = 0.1f;
    std::vector<std::string> options;
    // behaviour
    std::function<void(Ctx&, Feature&)> run;   // Action: do it. Toggle: apply current `on`. Value: apply the value.
    std::function<void(Ctx&, Feature&)> tick;  // optional: every frame while on (Hold::Frame)
    // computed by Refresh()
    bool available = false, experimental = false;
    Conf weakest = Conf::Unknown;
    std::string missing;
    std::uint32_t lastApply = 0;
    // HNH : ce que la fenetre du menu demande (hnh_fenetre.hpp)
    std::function<void(Ctx&, Feature&)> read;  // relit dans le jeu la valeur que montre la ligne
    std::vector<const char*> reads;            // les fonctions du jeu qu'il y faut
    bool readable = false;                     // elles y sont toutes (Refresh)
    int i0 = 0;                                // les valeurs de depart
    float f0 = 0;
    bool refused = false;                      // le jeu n'a pas pris le dernier appel
    std::uint32_t refusals = 0, refusedSince = 0;
    // HNH : pour rendre au jeu ce qu'une option a change
    Sur sur = Sur::Rien;
    bool depart = false;                       // la valeur de depart n'est pas connue d'avance : `read` la prend juste avant le premier changement
    std::function<void(Ctx&, Feature&)> rendre;  // comment rendre la main au jeu, quand une valeur ne le dit pas
    bool change = false;                       // le menu a change cette valeur
    bool perdue = false;                       // celle d'avant n'a pas pu etre lue
    bool due = false;                          // demande pendant un chargement : part des que le personnage est la
};

struct Settings {
    bool allowExperimental = false;  // run features whose natives are not corroborated
    int reapplyMs = 750;             // Hold::Interval period
    bool showStatus = true;
    bool pinTask = false;            // run-22 experiment, autorun step settings.pintask
    bool runBlocked = false;         // run features marked blocked anyway: for tests and for retrying them in a run, not in the menu
    bool requireSpawnTaskResult = false;
};

class Trainer {
public:
    bool SpawnPending() const { return watch_.active || retry_.active; }
    bool SpawnUncertain() const { return uncertain_; }
    bool SpawnPinLost() const { return uncertain_ && !watch_.pin; }
    Ref ConfirmedSpawn() const { return confirmedSpawn_; }
    using Exists = std::function<bool(const char*)>;
    using Clock = std::function<std::uint32_t()>;

    Trainer() {
        exists_ = [](const char* n) { return shvi::native_exists(std::string_view(n)); };
        canScriptCall_ = [] { return shvi::api() && SHVI_API_HAS(shvi::api(), script_function_call); };
        callScript_ = [](std::uint32_t prog, std::uint32_t off, const std::uint64_t* args, std::uint32_t argc, std::uint64_t* ret, std::uint32_t retc) {
            return shvi::script_function_call(prog, off, args, argc, ret, retc);
        };
        pinScript_ = [](std::uint64_t obj, std::uint64_t* pin) { return shvi::script_object_pin(obj, pin); };
        unpinScript_ = [](std::uint64_t pin) { return shvi::script_object_unpin(pin); };
        clock_ = [] {
            using namespace std::chrono;
            return static_cast<std::uint32_t>(duration_cast<milliseconds>(steady_clock::now().time_since_epoch()).count());
        };
        Register();
        Marquer();
        for (auto& f : features_) {
            f.i0 = f.i;
            f.f0 = f.f;
        }
    }
    // Test seams: replace how natives are probed and how time is read.
    void SetExists(Exists e) { exists_ = std::move(e); }
    void SetClock(Clock c) { clock_ = std::move(c); }
    using ScriptCall = std::function<int(std::uint32_t, std::uint32_t, const std::uint64_t*, std::uint32_t, std::uint64_t*, std::uint32_t)>;
    void SetScriptCall(std::function<bool()> can, ScriptCall call) { canScriptCall_ = std::move(can); callScript_ = std::move(call); }
    using PinFn = std::function<int(std::uint64_t, std::uint64_t*)>;
    using UnpinFn = std::function<int(std::uint64_t)>;
    void SetPin(PinFn pin, UnpinFn unpin) { pinScript_ = std::move(pin); unpinScript_ = std::move(unpin); }

    Settings settings;
    std::vector<Feature>& Features() { return features_; }
    Feature* Find(const std::string& id) {
        for (auto& f : features_)
            if (f.id == id) return &f;
        return nullptr;
    }
    const Ctx& Context() const { return ctx_; }
    bool HasNotice() const { return !notice_.empty() && ctx_.nowMs - noticeTime_ < 5000; }
    const std::string& Status() const { return HasNotice() ? notice_ : status_; }
    void Notify(const std::string& message) {
        notice_ = message;
        noticeTime_ = ctx_.nowMs;
        ++notices_;
        Log("trainer: " + message);
    }
    // HNH : pour la fenetre du menu
    std::uint32_t Notices() const { return notices_; }  // combien de messages depuis le debut
    bool WeatherTaken() const { return weatherTaken_; }  // le menu tient le temps qu'il fait : « Tout eteindre » le rend au jeu
    // Une valeur venue d'une ligne ecrite a la main : ramenee dans ses bornes. Faux : ce n'est pas un nombre, rien ne change.
    static bool Fixer(Feature& f, double v) {
        if (!std::isfinite(v)) return false;
        if (f.kind == Kind::Float) f.f = static_cast<float>(std::clamp(v, static_cast<double>(f.fmin), static_cast<double>(f.fmax)));
        else if (f.kind == Kind::Int) f.i = static_cast<int>(std::lround(std::clamp(v, static_cast<double>(f.imin), static_cast<double>(f.imax))));
        else if (f.kind == Kind::Choice) f.i = static_cast<int>(std::lround(std::clamp(v, 0.0, std::max(0.0, static_cast<double>(f.options.size()) - 1.0))));
        return true;
    }
    // Rend au jeu ce qu'une valeur avait change. Faux : la valeur d'avant n'est pas connue, ou le jeu a refuse.
    bool Rendre(Feature& f) {
        if (f.perdue) return false;
        f.i = f.i0;
        f.f = f.f0;
        f.change = false;
        if (!Usable(f)) return true;
        if (Valid(ctx_.ped)) return Envoyer(f);
        return f.due = true;
    }
    // Arrete l'essai des lots d'armes, qui en donne un toutes les cinq secondes. Vrai : il tournait.
    bool StopScan() {
        const bool on = scan_.active;
        scan_.active = false;
        return on;
    }
    const std::string& Notice() const { return notice_; }
    const std::string& Place() const { return status_; }
    // Relit dans le jeu ce que montrent les lignes qui savent le faire. Une valeur qu'on vient de demander attend un peu : le jeu
    // met un instant a la prendre.
    void ReadValues() {
        if (!Valid(ctx_.ped)) return;
        for (auto& f : features_)
            if (f.readable && (!f.lastApply || ctx_.nowMs - f.lastApply >= 1500)) f.read(ctx_, f);
    }
    // Ce qui s'est eteint tout seul, parce que le jeu le refusait.
    std::vector<std::string> TakeGivenUp() {
        std::vector<std::string> l;
        l.swap(givenUp_);
        return l;
    }
    // La langue des textes que le menu fabrique lui-meme (corps, habits).
    void SetEnglish(bool en) {
        if (hnh::anglais == en) return;
        hnh::anglais = en;
        if (look_.Lu(ctx_.ped) && !look_.EnCours() && look_.Lire(ctx_.ped)) SyncLook();
    }

    // Which features can run in this build. Call once the host has bound its native table, and again
    // whenever that may have changed (cheap: one lookup per needed native).
    void Refresh() {
        haveCore_ = exists_("PLAYER_PED_ID");
        for (auto& f : features_) {
            f.missing.clear();
            f.weakest = Conf::Verified;
            for (const char* n : f.needs) {
                if (!exists_(n)) {
                    if (!f.missing.empty()) f.missing += ", ";
                    f.missing += n;
                }
                Conf c = ConfidenceOf(n);
                if (static_cast<int>(c) > static_cast<int>(f.weakest)) f.weakest = c;
            }
            if (f.scriptCall && !canScriptCall_()) {
                if (!f.missing.empty()) f.missing += ", ";
                f.missing += "script_function_call (host ABI 1.6)";
            }
            f.available = f.missing.empty() && haveCore_ && f.weakest != Conf::Denied && (!f.blocked || settings.runBlocked);
            f.experimental = !f.checked && !f.fresh && (f.guess || f.scriptCall || static_cast<int>(f.weakest) > static_cast<int>(Conf::Inferred));
            f.readable = f.read && haveCore_ && std::all_of(f.reads.begin(), f.reads.end(), [this](const char* n) { return exists_(n); });
        }
    }
    bool Usable(const Feature& f) const { return f.available && (!f.experimental || settings.allowExperimental); }

    // The label a menu shows: availability and confidence are visible, never silent.
    std::string Label(const Feature& f) const {
        if (f.blocked && !settings.runBlocked) return "[blocked] " + f.label;
        if (!f.available) return "[n/a] " + f.label;
        if (f.experimental) return (settings.allowExperimental ? "[exp] " : "[locked] ") + f.label;
        return f.label;
    }

    // Per frame, from a script fiber.
    void Tick() {
        std::uint32_t now = clock_();
        ctx_.dt = lastTick_ ? (now - lastTick_) / 1000.0f : 0.0f;
        ctx_.nowMs = now;
        lastTick_ = now;
        if (!haveCore_) return;
        ctx_.ped = A::PLAYER_PED_ID();
        ctx_.veh = Ref{};
        ctx_.inVehicle = false;
        if (Valid(ctx_.ped) && exists_("GET_VEHICLE_PED_IS_USING")) {
            ctx_.veh = A::GET_VEHICLE_PED_IS_USING(ctx_.ped, false);
            ctx_.inVehicle = Valid(ctx_.veh);
        }
        if (Valid(registrationVehicle_)) StepRegistration();
        if (!Valid(ctx_.ped)) return;
        if (!Same(ctx_.ped, dernierPed_)) {
            Defaire(Sur::Personnage, dernierPed_);
            dernierPed_ = ctx_.ped;
        }
        if (ctx_.inVehicle && !Same(ctx_.veh, dernierVeh_)) {
            Defaire(Sur::Vehicule, dernierVeh_);
            dernierVeh_ = ctx_.veh;
        }
        for (auto& f : features_) {
            if (f.due) {
                f.due = false;
                if (Usable(f) && !(f.kind == Kind::Toggle && f.on)) Envoyer(f);
            }
            if (f.kind != Kind::Toggle || !f.on || !Usable(f)) continue;
            if (f.hold == Hold::Frame) {
                Call(f, f.tick ? f.tick : f.run);
            } else if (f.hold == Hold::Interval && now - f.lastApply >= static_cast<std::uint32_t>(settings.reapplyMs)) {
                f.lastApply = now;
                Call(f, f.run);
            }
            if (f.refusals >= 3 && now - f.refusedSince >= 2000) GiveUp(f);
        }
        if (settings.showStatus) UpdateStatus();
        StepGround();
        StepMoney();
        StepWeather();
        StepLook();
        CheckSpawnWatch();
        StepRetry();
        StepArrivee();
        StepCollectionScan();
    }

    // Runs an action, or applies a toggle/value that the menu just changed.
    bool Activate(Feature& f) {
        if (!Usable(f)) {
            Log(f.blocked ? "blocked: " + f.label + " (" + f.blocked + ")"
                : f.available ? "locked (experimental natives are off): " + f.label
                              : "not available: " + f.label + " needs " + f.missing);
            if (f.kind == Kind::Toggle) f.on = false;
            return false;
        }
        if (!Valid(ctx_.ped)) {  // rien ne part sans personnage ; ce qui eteint attend qu'il soit la
            f.due = f.kind == Kind::Toggle ? !f.on : f.id == "weather.clear";
            return false;
        }
        Retenir(f);
        const bool taken = Envoyer(f);
        if (!taken && f.kind == Kind::Toggle && f.hold == Hold::None) f.on = false;  // rien ne la redemandera : ne pas mentir
        return taken;
    }
    bool Activate(const std::string& id) {
        Feature* f = Find(id);
        return f && Activate(*f);
    }
    bool Set(const std::string& id, bool on) {
        Feature* f = Find(id);
        if (!f || f->kind != Kind::Toggle) return false;
        f->on = on;
        return Activate(*f);
    }

    // Menu order: each category's features under section headings (kSections), in that order; features the
    // table does not name follow at the end under "More". The pair's section is set on a group's first feature.
    std::vector<std::pair<const char*, Feature*>> Ordered(Category cat) {
        struct Group { Category cat; const char* title; std::vector<const char*> ids; };
        using C = Category;
        static const std::vector<Group> kSections = {
            {C::Player, "Health", {"player.god", "player.health", "player.heal", "player.autoheal", "player.maxhealth", "player.regen", "player.vitals",
                                   "player.keepvitals", "player.vitalindex", "player.vitalvalue", "player.nodamage", "player.proofs",
                                   "player.onlyplayerdamage", "player.noragdoll", "player.suicide"}},
            {C::Player, "Wanted level", {"player.clearwanted", "player.neverwanted", "player.setwanted", "player.maxwanted",
                                         "player.wantedoff", "player.ignored", "player.policeignore"}},
            {C::Player, "Abilities", {"player.stamina", "player.breath", "player.ability", "player.abilitycharge", "player.abilityfull",
                                      "player.abilityreset", "player.abilityoff", "player.accuracy"}},
            {C::Player, "Movement", {"player.moverate", "player.fastrun", "player.superjump", "player.jumpheight", "player.autowalk", "player.jump", "player.launch", "player.freeze",
                                     "player.nogravity", "player.entitygravity", "player.nocollision"}},
            {C::Player, "Appearance", {"player.invisible", "player.alpha", "player.model", "player.sweat", "player.clean", "player.extinguish"}},
            {C::Player, "Story", {"player.bringsecond", "player.stoptasks"}},
            {C::Body, "Build", {"body.pick", "body.wear", "body.back", "body.read"}},
            {C::Body, "Way of being", {"body.walk", "body.mood", "body.drunk", "body.wet", "body.dirt", "body.wash", "body.voice"}},
            {C::Body, "Endurance", {"body.staminaup", "body.staminadown"}},
            {C::Look, "James Lee", {"james.wear", "look.james", "james.hair", "james.tint", "james.top", "james.pants", "james.necklace", "james.shoes", "james.face",
                                    "james.save", "james.back"}},
            {C::Look, "One part", {"look.part", "look.item", "look.state", "look.wear", "look.off", "look.back"}},
            {C::Look, "Everything", {"look.allback", "look.read"}},
            {C::Money, "Money", {"money.show", "money.amount", "money.add", "money.remove", "money.set", "money.1k", "money.10k", "money.100k", "money.1m", "money.passer"}},
            {C::Money, "Tools", {"tool.all", "tool.cloner", "tool.snapgun", "tool.slimjim", "tool.cutoff", "tool.jammer", "tool.carry", "tool.give", "tool.items"}},
            {C::Money, "Protection, care and ammo", {"care.armor", "care.health", "ammo.all"}},
            {C::Money, "Unlocks", {"unlock.cheats", "unlock.races", "unlock.undo", "item.log"}},
            {C::Weapons, "Ammo", {"weapon.infclip", "weapon.refill", "weapon.autorefill", "weapon.fillclip", "weapon.ammotype",
                                  "weapon.setammo", "weapon.removeammo"}},
            {C::Weapons, "Weapons", {"weapon.collection", "weapon.bestcollection", "weapon.equip", "weapon.givecount", "weapon.give",
                                     "weapon.giveall", "weapon.drop", "weapon.hide", "weapon.keepdrop"}},
            {C::Vehicle, "Condition", {"veh.repair", "veh.autorepair", "veh.god", "veh.clean", "veh.fixtyres", "veh.bursttyres",
                                       "veh.extinguish", "veh.explode", "veh.delete"}},
            {C::Vehicle, "Driving", {"veh.engine", "veh.speed", "veh.boostspeed", "veh.boost", "veh.stop", "veh.power", "veh.maxspeed", "veh.steerbias",
                                     "veh.handbrake", "veh.burnout", "veh.flip", "veh.launch", "veh.nogravity", "veh.seatbelt"}},
            {C::Vehicle, "Lights and doors", {"veh.lights", "veh.fullbeam", "veh.hazards", "veh.interiorlight", "veh.alarm", "veh.locks",
                                              "veh.opendoors", "veh.closedoors", "veh.breakdoors"}},
            {C::Vehicle, "Personal vehicle", {"veh.jasonpersonal"}},
            {C::Spawn, "Story characters", {"spawn.character", "spawn.charspawn", "spawn.charlist", "spawn.charinfo", "spawn.charbring",
                                            "spawn.chardespawn"}},
            {C::Spawn, "Models", {"spawn.model", "spawn.distance", "spawn.vehicle", "spawn.vehiclecopy", "spawn.collectvehicles", "spawn.ped", "spawn.pedcopy",
                                  "spawn.clone", "spawn.object", "spawn.objectcopy"}},
            {C::Spawn, "Clean up", {"spawn.deletepeds", "spawn.deletevehicles"}},
            {C::Teleport, "Quick", {"teleport.tosecond", "tp.waypoint", "tp.clearwaypoint", "tp.step", "tp.forward", "tp.up", "tp.down",
                                    "tp.noclip", "tp.noclipspeed", "tp.heading"}},
            {C::Teleport, "Saved positions", {"tp.slot", "tp.save", "tp.load"}},
            {C::Teleport, "Coordinates", {"tp.x", "tp.y", "tp.z", "tp.fill", "tp.go", "tp.streamed", "tp.streamedstop"}},
            {C::World, "Population", {"world.traffic", "world.holdtraffic", "world.peds", "world.holdpeds", "world.holdambient",
                                      "world.flee", "world.nocops", "world.notrains", "world.noboats"}},
            {C::World, "Nearby", {"world.radius", "world.cleararea", "world.killpeds", "world.freezepeds", "world.deletepeds",
                                  "world.deletevehicles", "world.explodevehicles", "world.repairvehicles", "world.launchvehicles",
                                  "world.stopfires"}},
            {C::World, "Physics", {"world.explosiontype", "world.explosion", "world.gravity", "world.pause"}},
            {C::Misc, "Screen and sound", {"misc.camshake", "misc.stopshake", "misc.clearfx", "misc.tcstrength", "misc.radionext"}},
            {C::Misc, "Logging", {"misc.logpos", "misc.logmodel", "misc.character", "misc.probe", "misc.counts"}},
        };
        std::vector<std::pair<const char*, Feature*>> out;
        std::vector<const Feature*> placed;
        bool anyGroup = false;
        for (const Group& g : kSections) {
            if (g.cat != cat) continue;
            const char* head = g.title;
            for (const char* id : g.ids) {
                Feature* f = Find(id);
                if (!f || f->cat != cat) continue;
                out.emplace_back(head, f);
                placed.push_back(f);
                head = nullptr;
                anyGroup = true;
            }
        }
        const char* head = anyGroup ? "More" : nullptr;
        for (auto& f : features_) {
            if (f.cat != cat || std::find(placed.begin(), placed.end(), &f) != placed.end()) continue;
            out.emplace_back(head, &f);
            head = nullptr;
        }
        return out;
    }

    // The badge a menu row shows for a feature that is not plain usable, and its colour.
    static constexpr shvi::ui::Color kTagExp{217, 119, 6, 235}, kTagLocked{120, 85, 20, 235}, kTagBlocked{200, 40, 50, 235},
        kTagNa{70, 70, 80, 235}, kTagCount{255, 255, 255, 34};
    std::string Tag(const Feature& f) const {
        if (f.blocked && !settings.runBlocked) return "BLOCKED";
        if (!f.available) return "N/A";
        if (f.experimental) return settings.allowExperimental ? "EXP" : "LOCKED";
        if (f.fresh) return "NEW";
        return {};
    }
    shvi::ui::Color TagColor(const Feature& f) const {
        if (f.blocked && !settings.runBlocked) return kTagBlocked;
        if (!f.available) return kTagNa;
        if (f.fresh) return kTagExp;
        return settings.allowExperimental ? kTagExp : kTagLocked;
    }
    // The footer line for a feature: why it is unavailable, or what to expect.
    std::string Hint(const Feature& f) const {
        if (f.blocked && !settings.runBlocked) return std::string("Blocked: ") + f.blocked;
        if (!f.available) return f.missing.empty() ? "Not available in this build" : "Needs " + f.missing;
        if (f.experimental && !settings.allowExperimental) return "Experimental: allow it in Settings";
        if (f.experimental) return std::string("Experimental: ") + (f.guess ? "an argument is assumed" : "native names are unconfirmed");
        if (f.fresh) return "Never tried in the game: only on the copy of your save";
        if (f.id == "veh.jasonpersonal") return "Replacing Jason's vehicle can remove his previous car from the garage.";
        return {};
    }

    // One page per category plus settings. Call after Refresh(); call again to rebuild labels.
    void BuildMenu(shvi::ui::Menu& menu) {
        using shvi::ui::Page;
        static const char* const kTitles[] = {"Player", "Body", "Look", "Money and items", "Weapons", "Vehicle", "Spawn", "Teleport", "Time", "Weather", "World", "Misc"};
        static const char* const kHints[] = {"Health, wanted level, abilities, movement",
                                             "Build, muscles and fat, walk, mood, drunk, wet, dirty",
                                             "Hair, beard, clothes: every part the game lets you change",
                                             "Cash, key cloner and other tools, armor, ammo, unlocks",
                                             "Ammo, weapon collections, equip",
                                             "The vehicle you are in: repair, handling, lights, doors",
                                             "Story characters, models, nearby entities",
                                             "Waypoint, slots, coordinates, no-clip",
                                             "Clock, presets, game speed",
                                             "Weather type, rain and wind",
                                             "Traffic, pedestrians, nearby actions, gravity",
                                             "Camera, screen effects, radio, logging"};
        Page* pages[static_cast<int>(Category::Count)] = {};
        for (int c = 0; c < static_cast<int>(Category::Count); ++c) pages[c] = &menu.AddPage(CategoryName(static_cast<Category>(c)));
        Page& set = menu.AddPage("SETTINGS");
        for (int c = 0; c < static_cast<int>(Category::Count); ++c) {
            int total = 0, usable = 0;
            for (auto& f : features_)
                if (static_cast<int>(f.cat) == c) { ++total; usable += Usable(f) ? 1 : 0; }
            char count[32];
            std::snprintf(count, sizeof(count), "%d/%d", usable, total);
            menu.Root().Submenu(kTitles[c], *pages[c]).Tag(count, kTagCount).Hint(kHints[c]);
        }
        menu.Root().Submenu("Settings", set).Hint("Experimental features, re-apply interval, status line");
        for (int c = 0; c < static_cast<int>(Category::Count); ++c)
        for (const auto& entry : Ordered(static_cast<Category>(c))) {
            Page& p = *pages[c];
            if (entry.first) p.Section(entry.first);
            Feature* fp = entry.second;
            Feature& f = *fp;
            switch (f.kind) {
                case Kind::Action: p.Button(f.label, [this, fp] { Activate(*fp); }); break;
                case Kind::Toggle: p.Toggle(f.label, &f.on, [this, fp] { Activate(*fp); }); break;
                case Kind::Int: p.Int(f.label, &f.i, f.imin, f.imax, f.istep, [this, fp] { Activate(*fp); }); break;
                case Kind::Float: p.Float(f.label, &f.f, f.fmin, f.fmax, f.fstep, 2, [this, fp] { Activate(*fp); }); break;
                case Kind::Choice: p.Choice(f.label, &f.i, f.options, [this, fp] { Activate(*fp); }); break;
            }
            std::string tag = Tag(f);
            if (!tag.empty()) p.Tag(tag, TagColor(f));
            p.Hint(Hint(f)).Dim(!Usable(f));
        }
        set.Toggle("Allow experimental features", &settings.allowExperimental)
            .Hint("Runs features whose natives or arguments are not confirmed yet")
            .Int("Re-apply interval (ms)", &settings.reapplyMs, 100, 5000, 50)
            .Hint("How often held toggles are applied again")
            .Toggle("Status line", &settings.showStatus)
            .Hint("Position, heading and speed at the top left")
            .Button("Log feature availability", [this] { LogAvailability(); })
            .Hint("Writes every feature's state to shvi.log");
    }

    void LogAvailability() {
        int n = 0, ok = 0, exp = 0;
        for (auto& f : features_) {
            ++n;
            ok += f.available ? 1 : 0;
            exp += (f.available && f.experimental) ? 1 : 0;
            char line[512];
            std::snprintf(line, sizeof(line), "trainer: %-28s %s%s%s%s", f.id.c_str(), f.available ? "ok" : "n/a",
                          f.experimental ? " experimental" : "", f.available ? " weakest=" : " missing=",
                          f.available ? ConfName(f.weakest) : f.missing.c_str());
            Log(line);
        }
        char sum[128];
        std::snprintf(sum, sizeof(sum), "trainer: %d features, %d available, %d of them experimental", n, ok, exp);
        Log(sum);
    }

    static void Log(const std::string& s) {
        if (shvi::api() && shvi::api()->log) shvi::api()->log(s.c_str());
    }

private:
    // HNH : appelle, puis demande au noyau si le jeu a pris l'appel. Un refus s'ecrit une fois dans shvi.log, pas a chaque essai ;
    // une option gardee allumee que le jeu refuse trois fois de suite, sur deux secondes au moins, s'eteint toute seule au lieu
    // d'etre redemandee sans fin.
    bool Call(Feature& f, const std::function<void(Ctx&, Feature&)>& what) {
        if (!what) return true;
        const shvi_api* a = shvi::api();
        const bool knows = a && SHVI_API_HAS(a, native_call_succeeded) && a->native_call_succeeded;
        if (knows && !a->native_call_succeeded()) A::PLAYER_PED_ID();  // le dernier appel etait refuse : repartir d'un bon
        Ctx c = Vers(f);
        what(c, f);
        const bool before = f.refused;
        f.refused = knows && !a->native_call_succeeded();
        if (!f.refused) {
            f.refusals = 0;
            return true;
        }
        if (!f.refusals++) f.refusedSince = ctx_.nowMs;
        if (!before) Log("trainer: " + f.id + ": refused by the game");
        return false;
    }
    bool Envoyer(Feature& f) {
        f.lastApply = ctx_.nowMs;
        return Call(f, f.rendre && !f.change ? f.rendre : f.run);
    }
    bool Existe(const Ref& r) const { return Valid(r) && exists_("DOES_ENTITY_EXIST") && A::DOES_ENTITY_EXIST(r); }
    // A pied, eteindre une option de vehicule ou rendre sa valeur vaut pour le dernier vehicule pris, s'il existe encore.
    Ctx Vers(const Feature& f) const {
        Ctx c = ctx_;
        if (f.sur == Sur::Vehicule && !c.inVehicle && !(f.kind == Kind::Toggle ? f.on : f.change) && Existe(dernierVeh_)) {
            c.veh = dernierVeh_;
            c.inVehicle = true;
        }
        return c;
    }
    // Avant le premier changement d'une valeur : lire celle du jeu, quand elle n'est pas connue d'avance, pour pouvoir la rendre.
    void Retenir(Feature& f) {
        if (f.kind == Kind::Toggle || f.kind == Kind::Action || f.change) return;
        f.change = true;
        if (!f.depart) return;
        f.perdue = !f.readable;
        if (f.perdue) return;
        const int i = f.i;
        const float v = f.f;
        f.read(ctx_, f);
        f.i0 = f.i;
        f.f0 = f.f;
        f.i = i;
        f.f = v;
    }
    // Le personnage ou le vehicule vient de changer : ce que les options avaient change sur l'ancien lui est remis, s'il existe encore. Celles
    // que le menu tient passent au nouveau ; les autres, et les valeurs, redeviennent normales : le nouveau n'a rien recu.
    void Defaire(Sur quoi, const Ref& ancien) {
        if (!Valid(ancien)) return;
        const bool la = Existe(ancien);
        Ctx c = ctx_;
        (quoi == Sur::Personnage ? c.ped : c.veh) = ancien;
        c.inVehicle = quoi == Sur::Vehicule;
        if (!c.inVehicle) c.veh = Ref{};
        int n = 0;
        for (auto& f : features_) {
            const bool bascule = f.kind == Kind::Toggle;
            if (f.sur != quoi || !(bascule ? f.on : f.change)) continue;
            f.on = false;
            f.i = f.i0;
            f.f = f.f0;
            if (la && f.run && Usable(f) && !f.perdue) {
                f.run(c, f);
                ++n;
            }
            f.on = bascule && f.hold != Hold::None;
            f.lastApply = ctx_.nowMs - static_cast<std::uint32_t>(settings.reapplyMs);  // au nouveau, tout de suite
            f.change = f.perdue = false;
        }
        if (n) Log(std::string("trainer: ") + (quoi == Sur::Personnage ? "personnage" : "vehicule") + " change : " + std::to_string(n) + " options remises sur l'ancien");
    }
    void GiveUp(Feature& f) {
        f.on = false;
        f.refusals = 0;
        if (f.run) f.run(ctx_, f);  // une seule fois, pour remettre comme avant ce qui avait pu passer
        if (givenUp_.size() < 32) givenUp_.push_back(f.id);
        Log("trainer: " + f.id + ": refused again and again, switched off");
    }

    // HNH : le point GPS ne dit pas sa hauteur, et le jeu ne connait le sol que la ou il a charge le decor. Apres le saut, on
    // essaie donc quelques hauteurs, personnage fige, huit secondes au plus. Rien trouve : la hauteur du depart.
    struct Ground {
        bool active = false;
        Ref who{};
        Vec3 at{};
        int step = -1;
        std::uint32_t next = 0;
        std::uint32_t since = 0;  // debut de la recherche
    };
    static constexpr float kHeights[] = {100, 150, 50, 0, 200, 250, 300, 350, 400, 450, 500, 550, 600, 650, 700, 750, 800};
    static constexpr std::uint32_t kGroundWait = 200;
    void SeekGround(const Ctx& c, const Vec3& at) {
        if (!exists_("FREEZE_ENTITY_POSITION") || !exists_("GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD")) return;
        ground_ = Ground{true, c.Target(), at, -1, c.nowMs + kGroundWait, c.nowMs};
        A::FREEZE_ENTITY_POSITION(ground_.who, true);
    }
    void StepGround() {
        if (!ground_.active || ctx_.nowMs < ground_.next) return;
        const bool same = Same(ground_.who, ctx_.Target());
        alignas(16) float floor[4] = {}, normal[4] = {};
        const Vec3 at = ground_.at;
        const float from = ground_.step < 0 ? at.z : kHeights[ground_.step];
        const bool found = same && A::GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD(V(at.x, at.y, from + 1.0f), shvi_p2u(floor), shvi_p2u(normal)) &&
                           std::isfinite(floor[0]) && std::fabs(floor[0]) < 5000.0f;
        // rien a aucune hauteur : le decor n'est peut-etre pas encore charge, un second tour
        if (same && !found && ++ground_.step >= static_cast<int>(std::size(kHeights)) && ctx_.nowMs - ground_.since < 6000) ground_.step = 0;
        if (same && !found && ground_.step < static_cast<int>(std::size(kHeights))) {
            MoveTo(ctx_, V(at.x, at.y, kHeights[ground_.step]));
            ground_.next = ctx_.nowMs + kGroundWait;
            return;
        }
        // un metre au-dessus du sol ; en mer, a la surface plutot qu'au fond
        if (same) MoveTo(ctx_, V(at.x, at.y, found ? std::max(floor[0], 0.0f) + 1.0f : at.z));
        ground_.active = false;
        if (!Find("tp.noclip")->on && !Find("player.freeze")->on) A::FREEZE_ENTITY_POSITION(ground_.who, false);
        if (same && !found) Notify(hnh::Dit("Point GPS : le sol n'a pas été trouvé.", "GPS point: the ground was not found."));
    }

    static void Reads(Feature& f, std::vector<const char*> needs, std::function<void(Ctx&, Feature&)> read) {
        f.reads = std::move(needs);
        f.read = std::move(read);
    }

    // ---------------------------------------------------------------- registration
    Feature& Make(Category cat, Kind kind, const char* id, const char* label, std::vector<const char*> needs) {
        Feature f;
        f.cat = cat;
        f.kind = kind;
        f.id = id;
        f.label = label;
        f.needs = std::move(needs);
        features_.push_back(std::move(f));
        return features_.back();
    }
    Feature& Action(Category c, const char* id, const char* label, std::vector<const char*> needs,
                    std::function<void(Ctx&, Feature&)> run) {
        Feature& f = Make(c, Kind::Action, id, label, std::move(needs));
        f.run = std::move(run);
        return f;
    }
    Feature& Toggle(Category c, const char* id, const char* label, std::vector<const char*> needs, Hold hold,
                    std::function<void(Ctx&, Feature&)> run) {
        Feature& f = Make(c, Kind::Toggle, id, label, std::move(needs));
        f.hold = hold;
        f.run = std::move(run);
        return f;
    }
    Feature& Int(Category c, const char* id, const char* label, std::vector<const char*> needs, int v, int mn, int mx,
                 int step, std::function<void(Ctx&, Feature&)> run) {
        Feature& f = Make(c, Kind::Int, id, label, std::move(needs));
        f.i = v; f.imin = mn; f.imax = mx; f.istep = step;
        f.run = std::move(run);
        return f;
    }
    Feature& Float(Category c, const char* id, const char* label, std::vector<const char*> needs, float v, float mn,
                   float mx, float step, std::function<void(Ctx&, Feature&)> run) {
        Feature& f = Make(c, Kind::Float, id, label, std::move(needs));
        f.f = v; f.fmin = mn; f.fmax = mx; f.fstep = step;
        f.run = std::move(run);
        return f;
    }
    template <std::size_t N>
    Feature& Choice(Category c, const char* id, const char* label, std::vector<const char*> needs, const HashName (&tbl)[N],
                    std::function<void(Ctx&, Feature&)> run) {
        Feature& f = Make(c, Kind::Choice, id, label, std::move(needs));
        for (const auto& h : tbl)
            if (h.hash) f.options.emplace_back(h.name);
        if (f.options.empty()) f.options.emplace_back("(none)");
        f.run = std::move(run);
        return f;
    }
    Feature& ChoiceList(Category c, const char* id, const char* label, std::vector<const char*> needs,
                        std::vector<std::string> options, std::function<void(Ctx&, Feature&)> run) {
        Feature& f = Make(c, Kind::Choice, id, label, std::move(needs));
        f.options = std::move(options);
        f.run = std::move(run);
        return f;
    }
    template <std::size_t N>
    static std::uint32_t HashAt(const HashName (&tbl)[N], int index) {
        int k = 0;
        for (const auto& h : tbl)
            if (h.hash && k++ == index) return h.hash;
        return 0;
    }

    // Entities of one kind around the player, nearest first.
    static std::vector<Ref> Nearby(const Ctx& c, std::uint32_t kind, float radius, bool skipOwn) {
        std::vector<Ref> buf(512);
        int n = shvi::world_get_all(kind, buf.data(), static_cast<int>(buf.size()));
        if (n < 0) n = 0;
        buf.resize(static_cast<std::size_t>(std::min<int>(n, static_cast<int>(buf.size()))));
        Vec3 me = A::GET_ENTITY_COORDS(c.ped, true);
        std::vector<std::pair<float, Ref>> out;
        for (const Ref& r : buf) {
            if (!Valid(r) || (skipOwn && (Same(r, c.ped) || Same(r, c.veh)))) continue;
            float d = Dist2(A::GET_ENTITY_COORDS(r, false), me);
            if (d <= radius * radius) out.emplace_back(d, r);
        }
        std::sort(out.begin(), out.end(), [](const auto& a, const auto& b) { return a.first < b.first; });
        std::vector<Ref> refs;
        for (auto& p : out) refs.push_back(p.second);
        return refs;
    }
    // HNH : une action qui n'a rien trouve a faire le dit, avec quoi faire : jamais « c'est fait » pour rien.
    bool Vide(const std::vector<Ref>& l, std::uint32_t kind, float metres, bool reglable = false) {
        using hnh::Dit;
        if (!l.empty()) return false;
        Notify(std::string(kind == SHVI_ENTITY_VEHICLE ? Dit("Aucun véhicule", "No vehicle") : kind == SHVI_ENTITY_PED ? Dit("Personne", "Nobody") : Dit("Aucun objet", "No object")) +
               Dit(" à moins de ", " less than ") + std::to_string(std::lround(metres)) + Dit(" mètres. ", " metres away. ") +
               (reglable ? Dit("Monte « Jusqu'où », ou approche-toi.", "Raise \"How far\", or get closer.") : Dit("Approche-toi, puis recommence.", "Get closer, then try again.")));
        return true;
    }
    // Les passants ou les vehicules, jusqu'a la distance choisie. Jamais l'autre heros : le tuer ou l'arreter peut faire echouer la mission.
    std::vector<Ref> Autour(const Ctx& c, std::uint32_t kind, bool skipOwn) {
        const float metres = Find("world.radius")->f;
        std::vector<Ref> l = Nearby(c, kind, metres, skipOwn);
        if (kind == SHVI_ENTITY_PED) std::erase_if(l, [autre = AutreHeros()](const Ref& p) { return Same(p, autre); });
        Vide(l, kind, metres, true);
        return l;
    }
    // Une creation : demandee, puis vue, ou pas.
    void DireCreation(std::uint32_t kind, const char* fr, const char* en) {
        using hnh::Dit;
        Notify(std::string(kind == SHVI_ENTITY_VEHICLE ? Dit("Véhicule", "Vehicle") : kind == SHVI_ENTITY_PED ? Dit("Personnage", "Person") : Dit("Objet", "Object")) + Dit(fr, en));
    }
    void DireArrivee(bool la) {
        if (la) DireCreation(watch_.kind, " : il est là, devant toi.", ": it is there, in front of you.");
        else DireCreation(watch_.kind, " : rien n'est apparu. Réessaie, ou prends un autre modèle.", ": nothing appeared. Try again, or pick another model.");
    }
    void SansModele() {
        Log("trainer: no model selected");
        Notify(hnh::Dit("Pas de modèle à faire apparaître : choisis-en un dans la liste « Véhicule ».", "There is no model to spawn: pick one in the \"Vehicle\" list."));
    }
    // La liste n'a que des vehicules tant qu'on n'y ajoute rien a la main : ne pas en demander un comme personnage ou comme objet. Seul un
    // « oui » du jeu compte : il ne sait rien d'un modele qu'il n'a pas (0x20F31C0 et 0x5E523C0 lisent sa fiche, 0 sans fiche).
    bool EstUn(const char* sorte, ModelKey model) { return exists_(sorte) && ModelQuery(sorte, model); }

    // HNH : l'autre heros, s'il est la ; Nearby n'ecarte que le joueur et son vehicule.
    Ref AutreHeros() const { return exists_("VI_GET_SECONDARY_PLAYER_PED") ? A::VI_GET_SECONDARY_PLAYER_PED() : Ref{}; }
    // HNH : sa vitesse et sa direction du moment, dans le repere du monde. La bibliotheque y met un vecteur a la place de la reference : lu
    // dans 0x3C0A880, c'est une reference de 16 octets, puis « vrai » pour l'avoir dans son repere a lui.
    static Vec3 Elan(const Ref& r) { return shvi::invoke<Vec3>(shvi::sdk::EngineHash("GET_ENTITY_SPEED_VECTOR"), r.lo, r.hi, false); }

    static void MoveTo(const Ctx& c, const Vec3& p) {
        // SET_ENTITY_COORDS(entity, pos, 4 flags, float): layout verified; the script-typical call passes
        // the flags false and -1.0f.
        A::SET_ENTITY_COORDS(c.Target(), p, false, false, false, false, -1.0f);
    }
    // HNH : la meme chose, sans la hauteur du corps que SET_ENTITY_COORDS ajoute a chaque appel (lu : 0x1459BF6F9). Pour une position
    // lue sur le personnage ou le vehicule : reposee a chaque image, elle montait sans fin.
    static void MoveExact(const Ctx& c, const Vec3& p) { A::SET_ENTITY_COORDS_NO_OFFSET(c.Target(), p, false, false, false, -1.0f); }

    // HNH : l'autre heros n'est pas la, ou aucun personnage de l'histoire n'a ete demande : dire quoi faire.
    void SansAutreHeros() {
        Log("trainer: no second character ped");
        Notify(hnh::Dit("L'autre héros n'est pas là en ce moment. Réessaie plus loin dans l'histoire.", "The other hero is not there right now. Try again further into the story."));
    }
    void SansPersonnage() {
        Notify(arrivee_.actif ? hnh::Dit("Personnage : demandé, il arrive…", "Character: asked, on the way…")
                              : hnh::Dit("Fais-le d'abord apparaître : bouton « Apparaître ».", "Spawn them first: \"Spawn\" button."));
    }

    static constexpr int kVitals = 6;  // the engine accepts index 0..5
    static bool RestoreVitals(const Ref& ped) {  // faux : il n'a aucune jauge (vu sur le personnage du debut)
        bool une = false;
        for (int i = 0; i < kVitals; ++i) {
            float mx = A::VI_GET_PED_VITAL_MAX(ped, i);
            if (mx > 0.0f) { A::VI_SET_PED_VITAL(ped, mx, i); une = true; }
        }
        return une;
    }
    // HNH : l'argent, les outils et les deblocages (hnh_objets.hpp). Leur etat vient du jeu : on le relit, une mission peut le changer.
    void StepMoney() {
        if (!exists_("HNH_ITEM_ADD") || !exists_("_INVENTORY_GET_INVENTORY_ID_FROM_PED")) return;  // le noyau branche ses huit fonctions ensemble
        if (!items_.Suite(ctx_.ped, ctx_.nowMs)) return;
        for (std::size_t n = 0; n < std::size(kToolIds); ++n) Find(kToolIds[n])->on = items_.Ouvert(n);
    }
    // Les outils a debloquer, dans l'ordre du catalogue ; les armes et les munitions, telles que les listes du menu les montrent.
    static constexpr const char* kToolIds[] = {"tool.cloner", "tool.snapgun", "tool.slimjim", "tool.cutoff", "tool.jammer"};
    const std::vector<const hnh::Entree*> unlockTools_ = hnh::Choix(hnh::Rang::kOutils, hnh::Voie::kDeblocage);
    const std::vector<const hnh::Entree*> carryTools_ = hnh::Choix(hnh::Rang::kOutils, hnh::Voie::kArme);
    const std::vector<const hnh::Entree*> weapons_ = hnh::Choix(hnh::Rang::kArmes, hnh::Voie::kArme);
    const std::vector<const hnh::Entree*> ammo_ = hnh::Choix(hnh::Rang::kMunitions, hnh::Voie::kMunitions);
    static std::vector<std::string> Names(const std::vector<const hnh::Entree*>& list) {
        std::vector<std::string> out;
        for (const hnh::Entree* e : list) out.emplace_back(e->en);
        return out;
    }
    const hnh::Entree* Picked(const std::vector<const hnh::Entree*>& list, const char* id) {
        const Feature* f = Find(id);
        return f && f->i >= 0 && f->i < static_cast<int>(list.size()) ? list[static_cast<std::size_t>(f->i)] : nullptr;
    }
    // HNH : un temps choisi. (hash, bool, bool, bool, transition seconds, bool, bool). (h, 1, 1, 0, 0, 0, 1) is the form scripts use
    // most (34 of 55 literal call sites); the earlier (1, 0, 1, 0, 0, 0) had no readable effect in game (run 33).
    void SetWeather(int k) {
        const hnh::Temps* t = hnh::TempsAt(k);
        if (!t) return;
        const bool gently = Find("weather.smooth")->on;
        weatherBefore_ = ForcedWeather();
        A::SET_WEATHER_TYPE(t->cle, true, true, gently, gently ? 15.0f : 0.0f, false, true);
        askedWeather_ = t->cle;
        weatherSince_ = ctx_.nowMs;
        weatherTaken_ = true;
        LogWeather("choisi", *t, gently ? ", en 15 secondes" : ", tout de suite");
    }
    // Une ligne au journal a chaque temps choisi, fige ou rendu.
    static void LogWeather(const char* what, const hnh::Temps& t, const std::string& how) {
        char code[16];
        std::snprintf(code, sizeof(code), "0x%08X", t.cle);
        Log(std::string("trainer: meteo : ") + what + " « " + t.fr + " » (" + code + ")" + how);
    }

    // Le temps impose, puis celui qui arrive ; deux zeros : c'est le jeu qui decide.
    std::array<std::uint32_t, 2> ForcedWeather() const {
        std::uint64_t now[2] = {}, next[2] = {};
        if (exists_("_GET_FORCED_WEATHER")) A::_GET_FORCED_WEATHER(reinterpret_cast<std::uintptr_t>(now), reinterpret_cast<std::uintptr_t>(next));
        return {static_cast<std::uint32_t>(now[0]), static_cast<std::uint32_t>(next[0])};
    }
    // Le jeu l'a-t-il pris ? Un temps qu'il ne connait pas ne fait rien, et il ne previent pas : le dire a sa place. Il remplace
    // certains noms par un autre, qui donne le meme ciel : que son temps impose ait change vaut donc un oui.
    void StepWeather() {
        if (!askedWeather_ || ctx_.nowMs - weatherSince_ < 1000) return;
        const std::uint32_t asked = askedWeather_;
        askedWeather_ = 0;
        if (!exists_("_GET_FORCED_WEATHER")) return;
        const auto now = ForcedWeather();
        const bool any = now[0] || now[1];
        const bool yes = now[0] == asked || now[1] == asked || (any && (now != weatherBefore_ || asked == takenWeather_));
        char line[128];
        std::snprintf(line, sizeof(line), "trainer: meteo : le jeu %s 0x%08X (impose 0x%08X, arrive 0x%08X)", yes ? "confirme" : "ne confirme pas", asked, now[0], now[1]);
        Log(line);
        if (yes) takenWeather_ = asked;
        else
            Notify(hnh::Dit("Météo : le jeu ne confirme pas ce temps. Regarde le ciel, ou prends-en un autre.",
                            "Weather: the game does not confirm this one. Look at the sky, or pick another."));
    }
    // HNH : le corps et l'apparence (hnh_look.hpp). Les listes ne sont connues qu'en jeu : le menu se refait quand elles changent.
    void StepLook() {
        if (!exists_("HNH_LOOK_WORN") || !exists_("HNH_LOOK_ITEMS")) return;
        if (look_.EnCours() && Occupe()) return;  // un changement deja demande attend la fin de la cinematique
        look_.Suite(ctx_.ped, ctx_.nowMs);
        SyncLook();
        StepJames();
    }
    // HNH : les lignes « James Lee » (hnh_james.hpp), et la case qui se decoche avec « Tout comme avant ».
    void StepJames() {
        james_.Suite(look_, ctx_.ped, ctx_.nowMs);
        if (james_.TakeRelachee()) Find("look.james")->on = false;
        if (!james_.TakeDirty()) return;
        for (int g = 0; g < hnh::James::kGroupes; ++g) {
            const char* id = hnh::James::Sortes()[static_cast<std::size_t>(g)].option;
            if (!id[0]) continue;
            Feature* f = Find(id);
            f->options = james_.LaLigne(g).textes;
            f->i = std::clamp(james_.RangMontre(g), 0, static_cast<int>(f->options.size()) - 1);
        }
        for (Feature& f : features_)
            if (f.id == "look.james" || f.id.rfind("james.", 0) == 0) f.cachee = james_.Cachee();
        menuDirty_ = true;
    }
    // HNH : un chargement ou une cinematique ? La camera n'est crue que si elle a deja dit une fois « camera de jeu » : ce que rend
    // cette fonction n'a pas encore ete verifie en jeu, et elle ne doit pas tout bloquer pour toujours.
    bool Occupe() {
        const auto dit = [this](const char* n, bool (*f)()) { return exists_(n) && f(); };
        if (dit("GET_IS_LOADING_SCREEN_ACTIVE", &A::GET_IS_LOADING_SCREEN_ACTIVE) || dit("IS_SCREEN_FADED_OUT", &A::IS_SCREEN_FADED_OUT) ||
            dit("IS_SCREEN_FADING_OUT", &A::IS_SCREEN_FADING_OUT) || dit("IS_PLAYER_SWITCH_IN_PROGRESS", &A::IS_PLAYER_SWITCH_IN_PROGRESS))
            return true;
        if (!exists_("IS_GAMEPLAY_CAM_RENDERING")) return false;
        if (!A::IS_GAMEPLAY_CAM_RENDERING()) return gameCamera_;
        gameCamera_ = true;
        return false;
    }
    void SyncLook() {
        if (!look_.TakeDirty()) return;
        auto liste = [this](const char* id, const std::vector<std::string>& textes, int rang) {
            Feature* f = Find(id);
            f->options = textes;
            f->i = std::clamp(rang < 0 ? f->i : rang, 0, static_cast<int>(textes.size()) - 1);
        };
        liste("body.pick", look_.corps, -1);
        liste("look.part", look_.parties, look_.RangPartie());
        liste("look.item", look_.choix, -1);
        liste("look.state", look_.etats, -1);
        menuDirty_ = true;
    }

    Vec3 Ahead(const Ctx& c) {
        return Add(A::GET_ENTITY_COORDS(c.ped, true), Mul(A::GET_ENTITY_FORWARD_VECTOR(c.ped), Find("spawn.distance")->f));
    }
    ModelKey SelectedModel() {
        Feature* m = Find("spawn.model");
        if (models_.empty() || m->i < 0 || m->i >= static_cast<int>(models_.size())) return 0;
        return models_[static_cast<std::size_t>(m->i)];
    }
    // The 12-cell block exactly as the game's own initializer (native.func_00D151) and its caller leave it:
    // model +0x00, -1 +0x1C, position +0x20, heading +0x30, byte +0x3A = 1, byte +0x45 = 1, -1.0f +0x54.
    void SpawnVehicle(const Ctx& c, ModelKey model) {
        if (!model) return SansModele();
        Vec3 p = Ahead(c);
        std::uint64_t b[12] = {};
        b[0] = model;
        b[3] = 0xFFFFFFFFull << 32;
        b[4] = PackXY(p);
        b[5] = shvi_f2u(p.z);
        b[6] = shvi_f2u(A::GET_ENTITY_HEADING(c.ped));
        b[7] = 1ull << 16;
        b[8] = 1ull << 40;
        b[10] = static_cast<std::uint64_t>(shvi_f2u(-1.0f)) << 32;
        const char* experiment = std::getenv("SHVI_EXPERIMENTAL_VEHICLE");
        if (!experiment || std::strcmp(experiment, "1") || !shvi::api() ||
            !SHVI_API_HAS(shvi::api(), script_object_pin) || !SHVI_API_HAS(shvi::api(), script_object_unpin) ||
            !shvi::api()->script_object_pin || !shvi::api()->script_object_unpin) {
            Log("trainer: vehicle experiment requires opt-in and task pin support");
            Notify(hnh::Dit("Le jeu n'a pas été lancé pour créer des véhicules : passe par « GTA 6 avec mods ».", "The game was not started for creating vehicles: use \"GTA 6 avec mods\"."));
            return;
        }
        std::uint64_t args[13] = {};
        std::copy(std::begin(b), std::end(b), args);
        retry_.active = false;
        StartSpawnWatch(SHVI_ENTITY_VEHICLE, model, p);
        std::uint64_t task = 0;
        const int rc = callScript_(0x48391B87u, 0xFFFFFF01u, args, 13, &task, 1);
        LogScriptCall("experimental vehicle creation", model, rc, task);
        watch_.task = rc == SHVI_OK ? task : 0;
        if (!watch_.task) { EndWatch(); DireArrivee(false); return; }
        PinWatchedTask();
        if (!watch_.pin) {
            Log("trainer: vehicle task could not be pinned; no further attempt will be made");
            EndWatch();
            DireArrivee(false);
        }
    }
    // Peds and objects are created through the game's own script wrappers in module "native"
    // (program 0x48391B87), which pass a valid Task<T> type themselves:
    //   func_018247(model, pos (2 cells), heading, 3 flags, 2 cells, int, flag, 2 cells) -> task   (ped)
    //   func_01BE38(model, pos (2 cells), 2 flags, 1 cell, 2 flags, int, cancellation token) -> task (object)
    // The offsets are for build 1794606036. The flags' meaning is not known; they are left false.
    static constexpr std::uint32_t kNativeModule = 0x48391B87u, kCreatePedWrapper = 0x18247u, kCreateObjectWrapper = 0x1BE38u;
    void LogScriptCall(const char* what, ModelKey model, int rc, std::uint64_t task) {
        char m[160];
        std::snprintf(m, sizeof(m), "trainer: %s 0x%llX -> status %d, task 0x%llX", what, static_cast<unsigned long long>(model), rc, static_cast<unsigned long long>(task));
        Log(m);
        if (!settings.requireSpawnTaskResult && rc == SHVI_OK && task) DumpTask(task, "at return");
    }
    static void BumpWord(std::uint64_t at) { guarded::Bump16(static_cast<std::uintptr_t>(at)); }
    static bool ReadWordsAt(std::uint64_t at, std::uint64_t* q, int n) {
        return guarded::Copy(q, static_cast<std::uintptr_t>(at), static_cast<std::size_t>(n) * 8);
    }
    void DumpTask(std::uint64_t task, const char* when) {  // the 24-byte object header sits before the reference
        std::uint64_t q[12] = {};
        char d[360];
        if (!ReadWordsAt(task - 0x20, q, 12)) { Log("trainer: task unreadable"); return; }
        std::snprintf(d, sizeof(d), "trainer: task %s -0x20 %llX %llX %llX %llX | +0x00 %llX %llX %llX %llX | +0x20 %llX %llX %llX %llX", when,
                      (unsigned long long)q[0], (unsigned long long)q[1], (unsigned long long)q[2], (unsigned long long)q[3],
                      (unsigned long long)q[4], (unsigned long long)q[5], (unsigned long long)q[6], (unsigned long long)q[7],
                      (unsigned long long)q[8], (unsigned long long)q[9], (unsigned long long)q[10], (unsigned long long)q[11]);
        Log(d);
    }
    // After a creation request: look for a new entity of that model near the requested point, for 90 s.
    struct CollectionScan {
        bool active = false;
        int index = -1, best = -1, bestCount = -1;
        std::uint32_t next = 0;
    };
    CollectionScan scan_;
    int CountListedWeapons(const Ref& ped) {
        int n = 0;
        for (const HashName& w : kWeapons) n += A::HAS_PED_GOT_WEAPON(ped, w.hash, 0, false) ? 1 : 0;
        return n;
    }
    void StepCollectionScan() {
        if (!scan_.active || ctx_.nowMs < scan_.next || !Valid(ctx_.ped)) return;
        const int total = static_cast<int>(std::size(kWeaponCollections));
        char b[160];
        if (scan_.index >= 0 && scan_.index < total) {  // result of the collection applied last time
            int n = CountListedWeapons(ctx_.ped);
            std::snprintf(b, sizeof(b), "trainer: collection %d %s (0x%08X): %d listed weapons", scan_.index, kWeaponCollections[scan_.index].name,
                          kWeaponCollections[scan_.index].hash, n);
            Log(b);
            if (n > scan_.bestCount) { scan_.bestCount = n; scan_.best = scan_.index; }
        }
        ++scan_.index;
        while (scan_.index < total && kWeaponCollections[scan_.index].hash == 0x066532DDu) ++scan_.index;  // the type constant, not a collection
        if (scan_.index < total) {
            A::_GIVE_WEAPON_COLLECTION_TO_PED(ctx_.ped, kWeaponCollections[scan_.index].hash, 0x066532DDu);
            scan_.next = ctx_.nowMs + 5000;  // the weapons arrive some seconds after the call (0.5 s read nothing, run 48)
            return;
        }
        scan_.active = false;
        if (scan_.bestCount <= 0) Notify(hnh::Dit("Aucun lot n'a mis d'arme de la liste sur toi. Prends-en une avec « Donner ».", "No set put a weapon of the list on you. Take one with \"Give\"."));
        else if (scan_.best >= 0) {
            A::_GIVE_WEAPON_COLLECTION_TO_PED(ctx_.ped, kWeaponCollections[scan_.best].hash, 0x066532DDu);
            std::snprintf(b, sizeof(b), "trainer: largest collection is %d %s with %d listed weapons; applied", scan_.best,
                          kWeaponCollections[scan_.best].name, scan_.bestCount);
            Log(b);
            Notify(hnh::Dit("Le plus gros lot d'armes est sur toi. Armes de la liste : ", "The biggest weapon set is on you. Weapons of the list: ") + std::to_string(scan_.bestCount) + ".");
        }
    }
    struct SpawnWatch {
        bool active = false;
        std::uint32_t kind = 0;
        ModelKey model = 0;
        std::uint32_t until = 0, next = 0;
        Vec3 pos{};
        int before = 0;
        std::uint64_t task = 0;  // the Task the wrapper returned; scripts read its result at +0x28 (native.func_00F428)
        std::uint64_t pin = 0;   // ABI 1.7 pin that keeps the task alive while it is watched
        std::vector<Ref> known;  // every entity of that kind that existed before the request
        int newLogged = 0;
        int dumps = 0, changes = 0;
        std::uint64_t last[12] = {};
    };
    static bool ReadTaskWords(std::uint64_t task, std::uint64_t* q) {
        return guarded::Copy(q, static_cast<std::uintptr_t>(task), 64);
    }
    // The task is a script object we do not own; it may be gone. Read it under SEH.
    static bool ReadTaskResult(std::uint64_t task, Ref* out) {
        return guarded::Copy(out, static_cast<std::uintptr_t>(task) + 0x28, sizeof(Ref));
    }
    SpawnWatch watch_;
    bool uncertain_ = false;
    Ref confirmedSpawn_{};
    Ref lastSpawned_{};
    Ref lastCharacter_{};
    int CountModelNear(std::uint32_t kind, ModelKey model, const Vec3& pos, float radius) {
        if (!exists_("GET_ENTITY_MODEL") || !exists_("GET_ENTITY_COORDS")) return -1;
        std::vector<Ref> buf(512);
        int n = shvi::world_get_all(kind, buf.data(), static_cast<int>(buf.size()));
        int hits = 0;
        for (int i = 0; i < n && i < static_cast<int>(buf.size()); ++i) {
            const Ref& r = buf[static_cast<std::size_t>(i)];
            if (!Valid(r) || ModelOf(r) != model) continue;
            if (Dist2(A::GET_ENTITY_COORDS(r, false), pos) <= radius * radius) ++hits;
        }
        return hits;
    }
    void StartSpawnWatch(std::uint32_t kind, ModelKey model, const Vec3& pos) {
        if (watch_.active) EndWatch();
        if (!encore_) DireCreation(kind, " : demandé au jeu…", ": asked the game…");
        watch_ = SpawnWatch{true, kind, model, ctx_.nowMs + 90000, ctx_.nowMs + 1000, pos, CountModelNear(kind, model, pos, 30.0f)};
        watch_.known.resize(1024);
        int n = shvi::world_get_all(kind, watch_.known.data(), 1024);
        watch_.known.resize(static_cast<std::size_t>(n < 0 ? 0 : (n > 1024 ? 1024 : n)));
    }
    // Any entity of the watched kind that did not exist before the request, wherever it is.
    void LogNewEntities() {
        if (!watch_.active || watch_.newLogged >= 12) return;
        std::vector<Ref> all(1024);
        int n = shvi::world_get_all(watch_.kind, all.data(), static_cast<int>(all.size()));
        for (int i = 0; i < n && i < static_cast<int>(all.size()); ++i) {
            const Ref& r = all[static_cast<std::size_t>(i)];
            if (!Valid(r)) continue;
            bool old = false;
            for (const Ref& k : watch_.known)
                if (k.lo == r.lo && k.hi == r.hi) { old = true; break; }
            if (old) continue;
            watch_.known.push_back(r);
            ModelKey mdl = ModelOf(r);
            if (mdl != watch_.model) continue;  // ambient entities come and go; only our model matters
            Vec3 at = A::GET_ENTITY_COORDS(r, true);
            char b[220];
            std::snprintf(b, sizeof(b), "trainer: NEW entity with the requested model 0x%llX: %llX:%llX at %.1f %.1f %.1f (%.1f m from the request point)", static_cast<unsigned long long>(mdl),
                          (unsigned long long)r.lo, (unsigned long long)r.hi, at.x, at.y, at.z, std::sqrt(Dist2(at, watch_.pos)));
            Log(b);
            lastSpawned_ = r;
            ++watch_.newLogged;
        }
    }
    bool ReadPinnedSpawn(Ref& made, bool& terminal) const {
        // Read status and result together. An unreadable result is not an empty Ref.
        std::uint64_t words[7]{};
        if (!watch_.pin || !ReadWordsAt(watch_.task, words, 7)) return false;
        terminal = ((words[2] >> 16) & 0xFF) == 5;
        made = Ref{words[5], words[6]};
        return true;
    }
    void CheckPinnedSpawn() {
        if (!watch_.active || !watch_.pin || retry_.active ||
            static_cast<std::int32_t>(ctx_.nowMs - watch_.next) < 0) return;
        watch_.next = ctx_.nowMs + 1000;
        Ref made{};
        bool terminal = false;
        if (!ReadPinnedSpawn(made, terminal)) {
            if (!uncertain_) Log("trainer: spawn task unreadable; keeping pin and slot");
            uncertain_ = true;
            return;
        }
        uncertain_ = false;
        const bool exists = Valid(made) && A::DOES_ENTITY_EXIST(made);
        if (Valid(made) && !shvi::api()->native_call_succeeded()) {
            uncertain_ = true; // Dispatch failure cannot prove absence, even on a terminal task.
            return;
        }
        if (exists) {
            confirmedSpawn_ = lastSpawned_ = made;
            Log("trainer: spawn confirmed by pinned task");
        } else if (!terminal) {
            return; // Neither elapsed time nor nearby actors establish failure.
        } else {
            Log("trainer: terminal spawn task has no live entity");
        }
        EndWatch();
    }
    void CheckSpawnWatch() {
        if (settings.requireSpawnTaskResult) return CheckPinnedSpawn();
        LogNewEntities();
        if (watch_.active && watch_.task && watch_.changes < 14) {  // every tick: log the task whenever it changes
            std::uint64_t q[12] = {};
            if (ReadWordsAt(watch_.task - 0x20, q, 12) && std::memcmp(q, watch_.last, sizeof(q)) != 0) {
                std::memcpy(watch_.last, q, sizeof(q));
                ++watch_.changes;
                DumpTask(watch_.task, "changed");
                Ref made{q[9], q[10]};  // +0x28
                if (Valid(made)) {
                    char d[200];
                    Vec3 at = A::GET_ENTITY_COORDS(made, false);
                    std::snprintf(d, sizeof(d), "trainer: task result %llX:%llX, model 0x%llX, at %.1f %.1f %.1f", (unsigned long long)made.lo,
                                  (unsigned long long)made.hi, static_cast<unsigned long long>(ModelOf(made)), at.x, at.y, at.z);
                    Log(d);
                    lastSpawned_ = made;
                }
            }
        }
        if (!watch_.active || ctx_.nowMs < watch_.next) return;
        watch_.next = ctx_.nowMs + 1000;
        int now = CountModelNear(watch_.kind, watch_.model, watch_.pos, 30.0f);
        char m[200];
        Ref made{};
        if (watch_.task && ReadTaskResult(watch_.task, &made) && Valid(made)) {
            ModelKey mdl = ModelOf(made);
            Vec3 at = A::GET_ENTITY_COORDS(made, false);
            std::snprintf(m, sizeof(m), "trainer: spawn confirmed by the task: reference %llX:%llX, model 0x%llX, at %.1f %.1f %.1f",
                          static_cast<unsigned long long>(made.lo), static_cast<unsigned long long>(made.hi), static_cast<unsigned long long>(mdl), at.x, at.y, at.z);
            Log(m);
            lastSpawned_ = made;
            confirmedSpawn_ = made;
            EndWatch();
            DireArrivee(true);
            return;
        }
        if (watch_.task && (watch_.dumps < 3 || watch_.dumps % 10 == 0)) {
            DumpTask(watch_.task, "later");
            std::vector<Ref> all(512);
            char d[96];
            std::snprintf(d, sizeof(d), "trainer: %d entities of that kind in the world", shvi::world_get_all(watch_.kind, all.data(), 512));
            Log(d);
        }
        ++watch_.dumps;
        if (now > watch_.before) {
            std::snprintf(m, sizeof(m), "trainer: spawn confirmed: %d entit%s of model 0x%llX near the spawn point (was %d)", now, now == 1 ? "y" : "ies",
                          static_cast<unsigned long long>(watch_.model), watch_.before);
            Log(m);
            EndWatch();
            DireArrivee(true);
        } else if (ctx_.nowMs >= watch_.until) {
            std::snprintf(m, sizeof(m), "trainer: spawn not seen after 90 s: %d of model 0x%llX near the spawn point (was %d)", now, static_cast<unsigned long long>(watch_.model), watch_.before);
            Log(m);
            EndWatch();
            DireArrivee(false);
        }
    }
    void SpawnPed(const Ctx& c, ModelKey model) {
        if (settings.requireSpawnTaskResult) {
            if (uncertain_ || (watch_.active && !retry_.active)) return;
            confirmedSpawn_ = {};
            uncertain_ = false;
        }
        if (!model) return SansModele();
        Vec3 p = Ahead(c);
        StartSpawnWatch(SHVI_ENTITY_PED, model, p);
        std::uint64_t a[13] = {};
        a[0] = model;
        a[1] = PackXY(p);
        a[2] = shvi_f2u(p.z);
        a[3] = shvi_f2u(A::GET_ENTITY_HEADING(c.ped));
        a[6] = 1;   // the third flag and the one after the int are 1 where a shipped script calls the native
        a[10] = 1;  // directly (lib_C3607FD5 func_06F906); the two cells and the int between them stay 0
        std::uint64_t task = 0;
        int rc = callScript_(kNativeModule, kCreatePedWrapper, a, 13, &task, 1);
        LogScriptCall("ped creation", model, rc, task);
        watch_.task = rc == SHVI_OK ? task : 0;
        if (settings.requireSpawnTaskResult) {
            // Only retry refusals known to precede execution. A script fault may
            // have dispatched work before returning SHVI_E_INVALID_ARG.
            if (!task && (rc == SHVI_E_NOT_READY || rc == SHVI_E_BLOCKED || rc == SHVI_E_UNSUPPORTED)) {
                ScheduleRetry(true, model);
                return;
            }
            PinWatchedTask();
            // Preserve the fast, bounded retry for immediate engine gate refusals.
            Ref made{};
            bool terminal = false;
            if (ReadPinnedSpawn(made, terminal) && terminal && !Valid(made)) {
                EndWatch();
                ScheduleRetry(true, model);
                return;
            }
            retry_.active = false;
            if (!watch_.pin) {
                watch_.task = 0; // Never inspect or re-pin a weak reference on a later tick.
                uncertain_ = true;
                Log("trainer: no retained spawn task; slot reserved until game restart");
                EndWatch();
            }
            return;
        }
        if (FailedAtOnce(watch_.task)) { ScheduleRetry(true, model); return; }
        retry_.active = false;
        PinWatchedTask();
    }
    // A creation that fails one of the engine's gates (0x14115B2F0: no script instance that may own entities on
    // this thread, model, pool) hands back a task that is already complete (status 5) with no entity. The owner
    // depends on the script thread the tick borrowed, so the same request on a later tick can pass.
    static bool FailedAtOnce(std::uint64_t task) {
        std::uint64_t q[4] = {};
        if (!task || !ReadWordsAt(task, q, 4)) return false;
        Ref made{};
        ReadTaskResult(task, &made);
        return ((q[2] >> 16) & 0xFF) == 5 && !Valid(made);
    }
    struct Retry {
        bool active = false, ped = true;
        ModelKey model = 0;
        int attempts = 0;
        std::uint32_t next = 0;
    };
    Retry retry_;
    bool encore_ = false;  // HNH : la meme demande, refaite : deja dite
    void ScheduleRetry(bool ped, ModelKey model) {
        if (!retry_.active || retry_.model != model || retry_.ped != ped) retry_ = Retry{true, ped, model, 0, 0};
        if (++retry_.attempts > 30) {
            Log("trainer: creation still refused after 30 tries (model, position or no owning script on any thread)");
            retry_.active = false;
            EndWatch();
            DireArrivee(false);
            return;
        }
        retry_.next = ctx_.nowMs + 100;
        watch_.task = 0;
        if (retry_.attempts == 1 || retry_.attempts % 10 == 0) {
            char m[128];
            std::snprintf(m, sizeof(m), "trainer: creation refused at once (try %d); trying again on a later tick", retry_.attempts);
            Log(m);
        }
    }
    // HNH : le saut en cours, pour « Super saut » : son debut, sa premiere poussee, d'ou il part et le plus haut atteint.
    struct Saut {
        std::uint32_t depuis = 0, pousse = 0;
        float sol = 0, haut = 0;
    };
    Saut saut_;
    std::uint32_t course_ = 0;  // les poussees de « Courir plus vite » depuis qu'il est allume
    // Au journal, pour savoir apres une partie ce que la poussee a vraiment fait : personne ne regarde un compteur en jouant.
    static void NoterPoussee(const char* forme, float a, float b, float c) {
        char s[128];
        std::snprintf(s, sizeof(s), forme, a, b, c);
        Log(s);
    }
    // HNH : quand un personnage de l'histoire n'est pas deja la, _FORCE_SPAWN_PERSCHAR (0x16C3EC0) ne fait qu'envoyer la demande : il
    // arrive apres coup, a sa place a lui. Le guetter quinze secondes, puis l'amener devant le joueur.
    struct Arrivee {
        bool actif = false;
        std::uint32_t depuis = 0, vu = 0;
    };
    Arrivee arrivee_;
    void StepArrivee() {
        if (!arrivee_.actif || ctx_.nowMs - arrivee_.vu < 250 || !Valid(ctx_.ped)) return;
        arrivee_.vu = ctx_.nowMs;
        const Ref ped = A::_GET_PERSCHAR_PED_INDEX(lastCharacter_);
        if (Valid(ped)) {
            arrivee_.actif = false;
            A::SET_ENTITY_COORDS(ped, Ahead(ctx_), false, false, false, false, -1.0f);
            lastSpawned_ = ped;
            Notify(hnh::Dit("Personnage : le voilà.", "Character: here they are."));
        } else if (ctx_.nowMs - arrivee_.depuis > 15000) {
            arrivee_.actif = false;
            Notify(hnh::Dit("Personnage : le jeu ne l'a pas fait venir ici.", "Character: the game did not bring them here."));
        }
    }
    void StepRetry() {
        if (!retry_.active || ctx_.nowMs < retry_.next || !Valid(ctx_.ped)) return;
        encore_ = true;
        if (retry_.ped) SpawnPed(ctx_, retry_.model);
        else SpawnObject(ctx_, retry_.model);
        encore_ = false;
    }
    // The async native registers its task under a weak handle, so the runtime reclaims it within frames and the
    // request dies with it (runs 18-22, 58). A strong, script-owned pin (ABI 1.7) keeps it until the watch ends.
    void PinWatchedTask() {
        if (!watch_.task) return;
        std::uint64_t pin = 0;
        int rc = pinScript_(watch_.task, &pin);
        watch_.pin = rc == SHVI_OK ? pin : 0;
        char m[128];
        std::snprintf(m, sizeof(m), "trainer: task 0x%llX pinned: status %d, pin %llu", static_cast<unsigned long long>(watch_.task), rc,
                      static_cast<unsigned long long>(pin));
        Log(m);
    }
    void EndWatch() {
        watch_.active = false;
        if (watch_.pin) {
            int rc = unpinScript_(watch_.pin);
            char m[96];
            std::snprintf(m, sizeof(m), "trainer: task unpinned: status %d", rc);
            Log(m);
            watch_.pin = 0;
        }
    }
    void SpawnObject(const Ctx& c, ModelKey model) {
        if (!model) return SansModele();
        Vec3 p = Ahead(c);
        StartSpawnWatch(SHVI_ENTITY_OBJECT, model, p);
        std::uint64_t a[10] = {};
        a[0] = model;
        a[1] = PackXY(p);
        a[2] = shvi_f2u(p.z);
        std::uint64_t task = 0;
        int rc = callScript_(kNativeModule, kCreateObjectWrapper, a, 10, &task, 1);
        LogScriptCall("object creation", model, rc, task);
        watch_.task = rc == SHVI_OK ? task : 0;
        if (FailedAtOnce(watch_.task)) { ScheduleRetry(false, model); return; }
        retry_.active = false;
        PinWatchedTask();
    }

    void FinishRegistration(const char* message) {
        registrationVehicle_ = {};
        Notify(message);
    }

    std::uint32_t GarageItemSerial(std::uint64_t inventory, const std::uint64_t* guid) {
        if (!guid[0] && !guid[1]) return 0;
        std::uint64_t item = 0, valid = 0, detail = 0;
        const std::uint64_t lookup[]{inventory, guid[0], guid[1], reinterpret_cast<std::uint64_t>(&item)};
        if (callScript_(0x08D17348u, 0x6F19F, lookup, 4, &valid, 1) != SHVI_OK ||
            !static_cast<std::uint32_t>(valid) || !item) return 0;
        if (callScript_(0x08D17348u, 0x2756B9, &item, 1, &detail, 1) != SHVI_OK || !detail) return 0;
        return shvi::invoke<std::uint32_t>(shvi::sdk::EngineHash("VI_GET_JASON_VEHICLE_ITEM_SERIAL"), detail);
    }

    bool EquippedVehicleSerial(std::uint64_t manager, std::uint64_t (&guid)[2], std::uint32_t& serial) {
        constexpr std::uint32_t playerJason = 0x072B3FF4u;
        alignas(16) std::uint64_t inventory = 0, ready = 0;
        const std::uint64_t lookup[]{manager, playerJason, reinterpret_cast<std::uint64_t>(&inventory), 0};
        if (callScript_(0x0E8E47D1u, 0x4C5B7, lookup, 4, &ready, 1) != SHVI_OK ||
            !static_cast<std::uint32_t>(ready) || !inventory) return false;
        if (callScript_(0x08D17348u, 0x6E0BD, &inventory, 1, guid, 2) != SHVI_OK) return false;
        serial = GarageItemSerial(inventory, guid);
        if (serial) return true;
        // After loading a save the cached GUID can still reference a demoted car.
        // Walk the same owned-item list the game uses when updating vehicle equipment.
        std::uint64_t list = 0, count = 0;
        const std::uint64_t owned[]{inventory, reinterpret_cast<std::uint64_t>(&list)};
        if (callScript_(0x08D17348u, 0x612CD5, owned, 2, &ready, 1) != SHVI_OK || !list ||
            callScript_(0xB6CB0CEBu, 0x81050, &list, 1, &count, 1) != SHVI_OK) return false;
        for (std::uint32_t i = 0; i < static_cast<std::uint32_t>(count); ++i) {
            std::uint64_t row[8]{};
            const std::uint64_t index[]{list, i};
            if (callScript_(0xB6CB0CEBu, 0x810A2, index, 2, row, 8) != SHVI_OK) return false;
            serial = GarageItemSerial(inventory, row);
            if (serial) {
                guid[0] = row[0];
                guid[1] = row[1];
                return true;
            }
        }
        return !(guid[0] || guid[1]);  // An unreadable cached car is not an empty garage.
    }

    void StepRegistration() {
        constexpr std::uint32_t playerJason = 0x072B3FF4u;
        if (!registrationSent_ && (!Same(ctx_.veh, registrationVehicle_) ||
            A::VI_GET_PLAYER_CHARACTER_HASH(A::GET_PLAYER_INDEX()) != playerJason)) {
            FinishRegistration("Stay in the selected vehicle as Jason.");
            return;
        }
        if (ctx_.nowMs - registrationStart_ >= 10000) {
            FinishRegistration(registrationSent_ ? "Game did not confirm the personal vehicle swap."
                                                 : "Story vehicle service is unavailable.");
            return;
        }
        if (registrationSent_ && ctx_.nowMs - registrationChecked_ < 200) return;
        const auto manager = shvi::invoke<std::uint64_t>(shvi::sdk::EngineHash("VI_GET_JASON_VEHICLE_SERVICE"));
        if (manager == 1) return;  // Wait for the main story VM.
        if (!manager) {
            if (!registrationSent_) FinishRegistration("Story vehicle service is unavailable.");
            return;
        }
        registrationChecked_ = ctx_.nowMs;
        // A car without a serial receives one during the game's registration.
        if (!registrationSerial_ && A::DOES_ENTITY_EXIST(registrationVehicle_))
            registrationSerial_ = static_cast<std::uint32_t>(A::DECOR_GET_INT(registrationVehicle_, 0x45EEBD7D));
        std::uint32_t equipped = 0;
        alignas(16) std::uint64_t guid[2]{};
        if (!EquippedVehicleSerial(manager, guid, equipped)) {
            if (!registrationSent_) FinishRegistration("Could not read Jason's equipped vehicle.");
            return;
        }
        const std::uint64_t lookup[]{manager, playerJason};
        std::uint64_t result = 0;
        if (callScript_(0x0E8E47D1u, 0x2373F9, lookup, 2, &result, 1) != SHVI_OK) {
            if (!registrationSent_) FinishRegistration("Could not read Jason's personal vehicle.");
            return;
        }
        const auto tracked = static_cast<std::uint32_t>(result);
        if (!registrationSent_) registrationPrevious_ = tracked;
        if (registrationSerial_ && registrationSerial_ != UINT32_MAX && registrationSerial_ == equipped) {
            if (tracked == equipped) {
                FinishRegistration(registrationSent_ ? "Jason's personal vehicle is now this vehicle."
                                                     : "This is already Jason's personal vehicle.");
                return;
            }
            if (registrationFinalized_ || (registrationSent_ && ctx_.nowMs - registrationGrant_ < 1000)) return;
            // The garage grant may finish before its story tracking callback.
            // Resume that callback with the actual equipped GUID, once, while
            // the same vehicle and original personal slot can still be verified.
            if (tracked && tracked != UINT32_MAX && tracked != registrationPrevious_) {
                FinishRegistration("Jason's personal vehicle changed during registration.");
                return;
            }
            if (A::VI_GET_PLAYER_CHARACTER_HASH(A::GET_PLAYER_INDEX()) != playerJason ||
                !A::DOES_ENTITY_EXIST(registrationVehicle_) ||
                static_cast<std::uint32_t>(A::DECOR_GET_INT(registrationVehicle_, 0x45EEBD7D)) != equipped) return;
            const auto previous = tracked == UINT32_MAX ? 0u : tracked;
            const std::uint64_t finish[]{manager, registrationVehicle_.lo, registrationVehicle_.hi, 1,
                                         equipped, guid[0], guid[1], previous, previous ? 1u : 0u};
            registrationFinalized_ = registrationSent_ = true;
            if (callScript_(0x0E8E47D1u, 0x3A1A82, finish, 9, nullptr, 0) != SHVI_OK)
                FinishRegistration("Game could not finish tracking the equipped vehicle.");
            return;
        }
        if (registrationSent_) return;
        registrationSent_ = true;
        registrationGrant_ = ctx_.nowMs;
        // Register through the same service as the shop, using the story grant cost.
        const std::uint64_t args[]{manager, registrationVehicle_.lo, registrationVehicle_.hi,
                                  0, 0, 0, 1, 0, 1, 1, 0, 0, 0, 0x8DDD3E99};
        if (callScript_(0x0E8E47D1u, 0x3B079C, args, 14, nullptr, 0) != SHVI_OK)
            FinishRegistration("Game refused the personal vehicle swap.");
    }

    void UpdateStatus() {
        if (!exists_("GET_ENTITY_COORDS")) return;
        Vec3 p = A::GET_ENTITY_COORDS(ctx_.Target(), true);
        float h = exists_("GET_ENTITY_HEADING") ? A::GET_ENTITY_HEADING(ctx_.Target()) : 0.0f;
        float s = exists_("GET_ENTITY_SPEED") ? A::GET_ENTITY_SPEED(ctx_.Target()) : 0.0f;
        char b[160];
        std::snprintf(b, sizeof(b), "X %.1f  Y %.1f  Z %.1f  H %.0f  %.0f km/h%s", p.x, p.y, p.z, h * kRadToDeg, s * 3.6f,
                      ctx_.inVehicle ? "  [vehicle]" : "");
        status_ = b;
    }

    // HNH : ce que chaque option change. Le personnage et le vehicule du moment ne sont pas toujours ceux d'avant : voir Defaire.
    void Marquer() {
        for (const char* id : {"player.god", "player.invisible", "player.noragdoll", "player.nodamage", "player.proofs", "player.onlyplayerdamage", "player.freeze",
                               "player.nogravity", "player.entitygravity", "player.nocollision", "player.breath", "player.wantedoff", "player.ignored",
                               "player.policeignore", "player.abilityoff", "player.alpha", "player.maxhealth", "player.accuracy", "player.sweat", "body.walk", "body.mood",
                               "body.drunk", "body.wet", "body.dirt", "body.voice", "body.staminaup", "body.staminadown", "veh.seatbelt", "weapon.infclip",
                               "weapon.keepdrop"})
            Find(id)->sur = Sur::Personnage;
        for (const char* id : {"veh.god", "veh.nogravity", "veh.invisible", "veh.handbrake", "veh.burnout", "veh.interiorlight", "veh.fullbeam", "veh.hazards",
                               "veh.alarm", "veh.engine", "veh.power", "veh.maxspeed", "veh.steerbias", "veh.lights", "veh.locks"})
            Find(id)->sur = Sur::Vehicule;
        for (const char* id : {"player.maxhealth", "player.accuracy", "veh.locks"}) Find(id)->depart = true;
        // Un nombre negatif rend la main au jeu : lu dans le programme pour le vent (0x3E950C0), pour sa direction (0xD74BF0) et pour les trois
        // reglages ranges a cote de la pluie (0xAB46404) ; pour la pluie, c'est tres probable, pas prouve.
        Find("weather.rain")->rendre = [](Ctx&, Feature&) { A::SET_RAIN(-1.0f); };
        Find("weather.wind")->rendre = [](Ctx&, Feature&) { A::SET_WIND_SPEED(-1.0f); };
        Find("weather.winddir")->rendre = [](Ctx&, Feature&) { A::SET_WIND_DIRECTION(-1.0f); };
    }

    void Register() {
        using C = Category;
        const Ref none{};

        // ============================================================ MONEY AND ITEMS (HNH)
        items_.dire = [this](const std::string& m) { Notify(m); };
        items_.noter = [](const std::string& m) { Log(m); };
        items_.existe = [this](const char* n) { return exists_(n); };
        // Les personnes a cote, la plus proche d'abord : la deuxieme facon de donner de l'argent. Vivantes et humaines ; ni l'autre heros,
        // ni quelqu'un dont une mission se sert.
        items_.autour = [this] {
            std::vector<Ref> l;
            const Ref autre = exists_("VI_GET_SECONDARY_PLAYER_PED") ? A::VI_GET_SECONDARY_PLAYER_PED() : Ref{};
            for (const Ref& r : Nearby(ctx_, SHVI_ENTITY_PED, 30.0f, true))
                if (!Same(r, autre) && A::IS_PED_HUMAN(r) && !A::IS_PED_DEAD_OR_DYING(r, true) && !A::IS_ENTITY_A_MISSION_ENTITY(r)) l.push_back(r);
            return l;
        };
        using Geste = hnh::Objets::Geste;
        const std::vector<const char*> kCashRead = {"_INVENTORY_GET_INVENTORY_ID_FROM_PED", "_INVENTORY_GET_INVENTORY_ITEM_COUNT_WITH_ITEMID"};
        auto cash = [this, &kCashRead](const char* id, const char* label, const char* native, Geste what, std::int32_t n) {  // n 0 : le montant choisi
            std::vector<const char*> needs = kCashRead;
            needs.push_back(native);
            Action(C::Money, id, label, needs, [this, what, n](Ctx& c, Feature&) { items_.Argent(c.ped, c.nowMs, what, n ? n : Find("money.amount")->i); }).fresh = true;
        };
        Feature& shown = Action(C::Money, "money.show", "Show current cash", kCashRead, [this](Ctx& c, Feature&) {
            Notify(hnh::Dit("Argent : ", "Cash: ") + hnh::objets::Dollars(hnh::objets::Somme(c.ped)) + ".");
        });
        shown.checked = "2026-12-28: read 1,000 in the running game";
        shown.i = -1;  // pas encore lu ; la fenetre montre la somme, relue pendant qu'elle est ouverte
        Reads(shown, kCashRead, [](Ctx& c, Feature& f) { f.i = static_cast<int>(std::clamp<std::int64_t>(hnh::objets::Somme(c.ped), 0, 2'000'000'000)); });
        // Une ligne de valeur lance son action a chaque pas : le montant n'en a pas, les boutons s'en servent.
        Int(C::Money, "money.amount", "Amount", {}, 10000, 0, 1000000000, 10000, {});
        cash("money.add", "Add this amount", "HNH_ITEM_ADD", Geste::kAjouter, 0);
        cash("money.remove", "Take this amount away", "HNH_ITEM_REMOVE", Geste::kRetirer, 0);
        cash("money.set", "Set my cash to this amount", "HNH_ITEM_SET", Geste::kMettre, 0);
        cash("money.1k", "Give 1,000", "HNH_ITEM_ADD", Geste::kAjouter, 1000);
        cash("money.10k", "Give 10,000", "HNH_ITEM_ADD", Geste::kAjouter, 10000);
        cash("money.100k", "Give 100,000", "HNH_ITEM_ADD", Geste::kAjouter, 100000);
        cash("money.1m", "Give 1,000,000", "HNH_ITEM_ADD", Geste::kAjouter, 1000000);
        const std::vector<const char*> kPasser(std::begin(hnh::objets::kVoieDuPassant), std::end(hnh::objets::kVoieDuPassant));
        Action(C::Money, "money.passer", "Put this amount on the nearest person", kPasser, [this](Ctx& c, Feature&) {
            items_.ArgentDuPassant(c.ped, c.nowMs, Find("money.amount")->i);
        }).fresh = true;
        const std::vector<const char*> kUnlock = {"HNH_UNLOCK_SET", "HNH_UNLOCK_STATE"};
        const std::vector<const char*> kTool = {"HNH_UNLOCK_SET", "HNH_UNLOCK_STATE", "HNH_ITEM_TYPE", "HNH_ITEM_COUNT", "HNH_ITEM_ADD", "HNH_ITEM_REMOVE",
                                                "_INVENTORY_GET_INVENTORY_ID_FROM_PED", "_INVENTORY_GET_INVENTORY_ITEM_COUNT_WITH_ITEMID", "IS_WEAPON_VALID"};
        Action(C::Money, "tool.all", "Unlock every tool", kTool, [this](Ctx& c, Feature&) { items_.TousLesOutils(c.ped, c.nowMs); }).fresh = true;
        for (std::size_t n = 0; n < std::size(kToolIds); ++n) {
            Feature& f = Toggle(C::Money, kToolIds[n], unlockTools_[n]->en, kTool, Hold::None,
                                [this, n](Ctx& c, Feature& t) { t.on = items_.Outil(c.ped, c.nowMs, *unlockTools_[n], t.on); });
            f.fresh = f.mirror = true;
        }
        const std::vector<const char*> kWeapon = {"HNH_GIVE_ITEM", "HAS_PED_GOT_WEAPON"};
        ChoiceList(C::Money, "tool.carry", "Object to carry", {}, Names(carryTools_), {});
        Action(C::Money, "tool.give", "Take this object with me", kWeapon, [this](Ctx& c, Feature&) {
            if (const hnh::Entree* e = Picked(carryTools_, "tool.carry")) items_.Armes(c.ped, c.nowMs, {e}, 1);
        }).fresh = true;
        // Des sortes entieres : le jeu donne leur liste, leurs noms ne sont pas connus.
        const std::vector<const char*> kSort = {"HNH_ITEM_LIST", "HNH_ITEM_ADD", "HNH_ITEM_COUNT"};
        Action(C::Money, "tool.items", "Take one of every tool the game has", kSort,
               [this](Ctx& c, Feature&) { items_.Prendre(c.ped, c.nowMs, hnh::Dit("Outils du jeu", "Game tools"), hnh::objets::kSorteOutils, 1); }).fresh = true;
        Action(C::Money, "care.armor", "Take every armor", kSort,
               [this](Ctx& c, Feature&) { items_.Prendre(c.ped, c.nowMs, hnh::Dit("Protections", "Armor"), hnh::objets::kSorteProtection, 9999); }).fresh = true;
        Action(C::Money, "care.health", "Take every health item", kSort,
               [this](Ctx& c, Feature&) { items_.Prendre(c.ped, c.nowMs, hnh::Dit("Soins", "Health items"), hnh::objets::kSorteSante, 9999); }).fresh = true;
        Action(C::Money, "ammo.all", "Fill every kind of ammo", {"SET_PED_AMMO_BY_TYPE"}, [this](Ctx& c, Feature&) { items_.Munitions(c.ped); })
            .checked = "2026-11-26: the same native, one kind at a time (weapon.setammo)";
        Action(C::Money, "unlock.cheats", "Unlock the game's own cheat codes", kUnlock,
               [this](Ctx&, Feature&) { items_.Groupe(hnh::Dit("Codes de triche", "Cheat codes"), hnh::kTriches); }).fresh = true;
        Action(C::Money, "unlock.races", "Unlock the races", kUnlock,
               [this](Ctx&, Feature&) { items_.Groupe(hnh::Dit("Courses", "Races"), hnh::kCourses); }).fresh = true;
        Action(C::Money, "unlock.undo", "Put the unlocks back as they were", kTool, [this](Ctx&, Feature&) { items_.ToutRemettre(); }).fresh = true;
        Action(C::Money, "item.log", "Write what I carry to the log", {"HNH_ITEM_LIST", "HNH_ITEM_COUNT"}, [this](Ctx& c, Feature&) { items_.Ecrire(c.ped); }).fresh = true;

        // ============================================================ BODY, LOOK (HNH)
        look_.dire = [this](const std::string& s) { Notify(s); };
        look_.noter = [](const std::string& s) { Log(s); };
        const std::vector<const char*> kRead = {"HNH_LOOK_WORN", "HNH_LOOK_ITEMS", "HNH_LOOK_STATES", "HNH_LOOK_TAGS"};
        std::vector<const char*> kChange = kRead;
        for (const char* n : {"HNH_LOOK_LOAD", "HNH_LOOK_READY", "HNH_LOOK_PLACE", "_0xF3C87E2F9F2FF6B1", "_0xB50C7619AE6B8700", "_0x015459341C6A1F83",
                              "_0x702229C7017811F7", "_0x8D7FC24751107432", "_0xB9548C32BD16DC09"})
            kChange.push_back(n);
        ChoiceList(C::Body, "body.pick", "Body", kRead, look_.corps, [](Ctx&, Feature&) {}).fresh = true;
        Action(C::Body, "body.wear", "Take this body", kChange,
               [this](Ctx& c, Feature&) { look_.Mettre(c.ped, c.nowMs, true, Find("body.pick")->i, -1); }).fresh = true;
        Action(C::Body, "body.back", "My own body back", kChange,
               [this](Ctx& c, Feature&) { look_.Remettre(c.ped, c.nowMs, hnh::kCorps); }).fresh = true;
        const auto relire = [this](Ctx& c, Feature&) {
            if (!look_.Lire(c.ped)) { Notify("Apparence : pas encore lisible, réessaie dans le monde."); return; }
            look_.Noter();
            SyncLook();
            char b[160];
            const float h = exists_("_GET_PED_HEIGHT") ? A::_GET_PED_HEIGHT(c.ped) : 0.0f;
            std::snprintf(b, sizeof(b), "Apparence : %zu corps possibles, %zu parties. Taille : %.2f m.", look_.LesCorps().size(), look_.LesParties().size(), h);
            Notify(b);
        };
        Action(C::Body, "body.read", "Read my body again", kRead, relire).fresh = true;
        ChoiceList(C::Look, "look.part", "Part", kRead, look_.parties, [this](Ctx&, Feature& f) {
            look_.ChoisirRang(f.i);
            Find("look.item")->i = 0;
            Find("look.state")->i = 0;
            SyncLook();
        }).fresh = true;
        ChoiceList(C::Look, "look.item", "Which one", kRead, look_.choix, [this](Ctx&, Feature& f) {
            look_.ChoisirElement(f.i);
            Find("look.state")->i = 0;
            SyncLook();
        }).fresh = true;
        ChoiceList(C::Look, "look.state", "Variant", kRead, look_.etats, [](Ctx&, Feature&) {}).fresh = true;
        Action(C::Look, "look.wear", "Put it on", kChange,
               [this](Ctx& c, Feature&) { look_.Mettre(c.ped, c.nowMs, false, Find("look.item")->i, Find("look.state")->i); }).fresh = true;
        Action(C::Look, "look.off", "Take this part off", kChange, [this](Ctx& c, Feature&) { look_.Enlever(c.ped, c.nowMs); }).fresh = true;
        Action(C::Look, "look.back", "This part as before", kChange, [this](Ctx& c, Feature&) { look_.RemettrePartie(c.ped, c.nowMs); }).fresh = true;
        Action(C::Look, "look.allback", "Everything as before", kChange, [this](Ctx& c, Feature&) { look_.Remettre(c.ped, c.nowMs, 0); }).fresh = true;
        Action(C::Look, "look.read", "Read again what I wear", kRead, relire).fresh = true;
        // James Lee : un bouton, une case, une ligne par partie (hnh_james.hpp).
        james_.dire = look_.dire;
        james_.noter = look_.noter;
        james_.occupe = [this] { return Occupe(); };
        james_.quiJoue = [this]() -> std::uint32_t {
            if (!exists_("VI_GET_PLAYER_CHARACTER_HASH") || !exists_("GET_PLAYER_INDEX")) return 0;
            return static_cast<std::uint32_t>(A::VI_GET_PLAYER_CHARACTER_HASH(A::GET_PLAYER_INDEX()));
        };
        Action(C::Look, "james.wear", "Look like James Lee", kChange, [this](Ctx& c, Feature&) { james_.Mettre(look_, c.ped, c.nowMs); }).fresh = true;
        Toggle(C::Look, "look.james", "Always look like James Lee", kChange, Hold::None,
               [this](Ctx& c, Feature& f) { james_.Tenir(look_, c.ped, f.on, fromLauncher_); }).fresh = true;
        static constexpr const char* kLignes[][2] = {{"james.hair", "Haircut"}, {"james.tint", "Hair tint"}, {"james.top", "Top"}, {"james.pants", "Trousers"},
                                                     {"james.necklace", "Necklace"}, {"james.shoes", "Shoes"}, {"james.face", "Face"}};
        for (const auto& l : kLignes) {
            int g = 0;
            while (std::strcmp(hnh::James::Sortes()[static_cast<std::size_t>(g)].option, l[0]) != 0) ++g;
            ChoiceList(C::Look, l[0], l[1], kChange, james_.LaLigne(g).textes, [this, g](Ctx& c, Feature& f) { james_.Choisir(look_, c.ped, g, f.i, c.nowMs); }).fresh = true;
        }
        Action(C::Look, "james.save", "Save this look", kChange, [this](Ctx& c, Feature&) { james_.GarderCeLook(look_, c.ped); }).fresh = true;
        Action(C::Look, "james.back", "Everything as before", kChange, [this](Ctx& c, Feature&) { look_.Remettre(c.ped, c.nowMs, 0); }).fresh = true;
        // Les mots viennent des scripts du jeu, qui les passent a ces memes fonctions.
        static constexpr const char* kWalks[] = {"normal", "angry", "sad", "nervous", "scared", "injured"};
        ChoiceList(C::Body, "body.walk", "Way of walking", {"_SET_PED_DESIRED_LOCO_MOTION_TYPE", "_CLEAR_PED_DESIRED_LOCO_MOTION_TYPE"},
                   {"Mine", "Angry", "Sad", "Nervous", "Scared", "Injured"}, [](Ctx& c, Feature& f) {
                       if (f.i <= 0) A::_CLEAR_PED_DESIRED_LOCO_MOTION_TYPE(c.ped);
                       else A::_SET_PED_DESIRED_LOCO_MOTION_TYPE(c.ped, static_cast<std::int32_t>(HashName32(kWalks[std::min(f.i, 5)])));
                   }).fresh = true;
        static constexpr const char* kMoods[] = {"", "mindset_relaxed", "mindset_excited", "mindset_depressed", "mindset_unenthusiastic", "mindset_sexy",
                                                 "default_angry", "default_sad", "default_panic", "drunk_tipsy", "drunk_medium", "drunk_extreme"};
        ChoiceList(C::Body, "body.mood", "Mood", {"_PED_EMOTIONAL_PRESET_LOCO_MOTION", "_PED_CLEAR_LOCO_MOTION"},
                   {"Mine", "Relaxed", "Excited", "Depressed", "Unenthusiastic", "Charming", "Angry", "Sad", "Panic", "Tipsy", "Quite drunk", "Very drunk"},
                   [none](Ctx& c, Feature& f) {
                       A::_PED_CLEAR_LOCO_MOTION(c.ped);
                       if (f.i > 0) A::_PED_EMOTIONAL_PRESET_LOCO_MOTION(c.ped, static_cast<std::int32_t>(HashName32(kMoods[std::min(f.i, 11)])), none, -1, 0);
                   }).fresh = true;  // -1 : sans fin (0x4BE62B0)
        Float(C::Body, "body.drunk", "Drunk", {"_SET_PED_DRUNKNESS"}, 0.0f, 0.0f, 1.0f, 0.1f,
              [](Ctx& c, Feature& f) { A::_SET_PED_DRUNKNESS(c.ped, f.f > 0.0f, f.f); }).fresh = true;
        Float(C::Body, "body.wet", "Wet", {"_SET_PED_WETNESS_AMOUNT"}, 0.0f, 0.0f, 1.0f, 0.1f,
              [](Ctx& c, Feature& f) { A::_SET_PED_WETNESS_AMOUNT(c.ped, f.f); }).fresh = true;
        Int(C::Body, "body.dirt", "Dirt and wounds (0 to 3)", {"_SET_PED_DAMAGE_CLEANLINESS"}, 0, 0, 3, 1,
            [](Ctx& c, Feature& f) { A::_SET_PED_DAMAGE_CLEANLINESS(c.ped, f.i); }).fresh = true;  // le jeu n'accepte que 0 a 3 (0x4BE1880)
        Action(C::Body, "body.wash", "Wash: no more dirt, blood or water", {"CLEAR_PED_ENV_DIRT", "CLEAR_PED_BLOOD_DAMAGE", "CLEAR_PED_WETNESS", "_SET_PED_DAMAGE_CLEANLINESS"},
               [this](Ctx& c, Feature&) {
                   A::_SET_PED_DAMAGE_CLEANLINESS(c.ped, 0);  // HNH : « Salete et blessures » reste sinon a son niveau
                   Find("body.dirt")->i = 0;
                   A::CLEAR_PED_ENV_DIRT(c.ped);
                   A::CLEAR_PED_BLOOD_DAMAGE(c.ped);
                   A::CLEAR_PED_WETNESS(c.ped);
               }).fresh = true;
        Float(C::Body, "body.voice", "Voice volume", {"_SET_PED_VOICE_VOLUME"}, 1.0f, 0.0f, 3.0f, 0.25f,
              [](Ctx& c, Feature& f) { A::_SET_PED_VOICE_VOLUME(c.ped, f.f); }).fresh = true;
        Float(C::Body, "body.staminaup", "Stamina comes back (times)", {"_SET_STAMINA_RECHARGE_MULTIPLIER"}, 1.0f, 0.0f, 10.0f, 0.5f,
              [](Ctx& c, Feature& f) { A::_SET_STAMINA_RECHARGE_MULTIPLIER(c.ped, f.f); }).fresh = true;
        Float(C::Body, "body.staminadown", "Stamina goes down (times)", {"_SET_STAMINA_DEPLETION_MULTIPLIER"}, 1.0f, 0.0f, 5.0f, 0.25f,
              [](Ctx& c, Feature& f) { A::_SET_STAMINA_DEPLETION_MULTIPLIER(c.ped, f.f); }).fresh = true;

        // ============================================================ PLAYER
        Toggle(C::Player, "player.god", "Invincible", {"SET_ENTITY_INVINCIBLE"}, Hold::Interval,
               [](Ctx& c, Feature& f) { A::SET_ENTITY_INVINCIBLE(c.ped, f.on); });
        // The second story character's ped exists all the time, parked off-world (seen in game, run 23).
        Action(C::Player, "player.bringsecond", "Bring the second character here", {"VI_GET_SECONDARY_PLAYER_PED", "SET_ENTITY_COORDS"},
               [this](Ctx& c, Feature&) {
                   Ref o = A::VI_GET_SECONDARY_PLAYER_PED();
                   if (!Valid(o) || (o.lo == c.ped.lo && o.hi == c.ped.hi)) return SansAutreHeros();
                   A::SET_ENTITY_COORDS(o, Ahead(c), false, false, false, false, -1.0f);
               });
        Action(C::Teleport, "teleport.tosecond", "Teleport to the second character", {"VI_GET_SECONDARY_PLAYER_PED", "GET_ENTITY_COORDS", "SET_ENTITY_COORDS"},
               [this](Ctx& c, Feature&) {
                   Ref o = A::VI_GET_SECONDARY_PLAYER_PED();
                   if (!Valid(o) || (o.lo == c.ped.lo && o.hi == c.ped.hi)) return SansAutreHeros();
                   Vec3 q = A::GET_ENTITY_COORDS(o, false);
                   if (q.z > 2000.0f) {
                       Notify(hnh::Dit("L'autre héros attend hors de la carte. Fais-le d'abord venir : « Faire venir l'autre héros ».",
                                       "The other hero is waiting outside the map. Bring them first: \"Bring the other hero\"."));
                       return;
                   }
                   A::SET_ENTITY_COORDS(c.Target(), Vec3{q.x + 1.0f, q.y, q.z}, false, false, false, false, -1.0f);
               });
        Action(C::Player, "player.heal", "Heal", {"SET_ENTITY_HEALTH", "GET_ENTITY_MAX_HEALTH"}, [none](Ctx& c, Feature&) {
            A::SET_ENTITY_HEALTH(c.ped, A::GET_ENTITY_MAX_HEALTH(c.ped, false), none, false, false);
        });
        Reads(Int(C::Player, "player.health", "Health", {"SET_ENTITY_HEALTH"}, 200, 1, 200, 5,
                  [none](Ctx& c, Feature& f) { A::SET_ENTITY_HEALTH(c.ped, std::max(f.i, 1), none, false, false); }),
              {"GET_ENTITY_HEALTH", "GET_ENTITY_MAX_HEALTH"}, [](Ctx& c, Feature& f) {
                  // un maximum illisible (mort, chargement) ne ferme pas le curseur
                  if (const int plein = A::GET_ENTITY_MAX_HEALTH(c.ped, false); plein > 1) f.imax = std::min(plein, 100000);
                  f.i = std::clamp(A::GET_ENTITY_HEALTH(c.ped), f.imin, f.imax);
              });
        Toggle(C::Player, "player.autoheal", "Keep health full", {"SET_ENTITY_HEALTH", "GET_ENTITY_MAX_HEALTH", "GET_ENTITY_HEALTH"},
               Hold::Interval, [none](Ctx& c, Feature& f) {
                   if (!f.on) return;
                   int mx = A::GET_ENTITY_MAX_HEALTH(c.ped, false);
                   if (A::GET_ENTITY_HEALTH(c.ped) < mx) A::SET_ENTITY_HEALTH(c.ped, mx, none, false, false);
               });
        Action(C::Player, "player.vitals", "Restore all vitals (health, armour, ...)", {"VI_SET_PED_VITAL", "VI_GET_PED_VITAL_MAX"},
               [this](Ctx& c, Feature&) {
                   if (!RestoreVitals(c.ped))
                       Notify(hnh::Dit("Ton personnage n'a pas de jauge à remplir en ce moment. Pour la santé : « Soigner ».", "Your character does not have a meter to fill right now. For health: \"Heal\"."));
               });
        Toggle(C::Player, "player.keepvitals", "Keep all vitals full", {"VI_SET_PED_VITAL", "VI_GET_PED_VITAL_MAX", "VI_GET_PED_VITAL"}, Hold::Interval,
               [](Ctx& c, Feature& f) {
                   if (!f.on) return;
                   for (int i = 0; i < kVitals; ++i) {
                       float mx = A::VI_GET_PED_VITAL_MAX(c.ped, i);
                       if (mx > 0.0f && A::VI_GET_PED_VITAL(c.ped, i) < mx) A::VI_SET_PED_VITAL(c.ped, mx, i);
                   }
               });
        Int(C::Player, "player.vitalindex", "Vital index", {}, 0, 0, kVitals - 1, 1, [](Ctx&, Feature&) {});
        Float(C::Player, "player.vitalvalue", "Set that vital (fraction of max)", {"VI_SET_PED_VITAL", "VI_GET_PED_VITAL_MAX"}, 1.0f, 0.0f, 1.0f, 0.1f,
              [this](Ctx& c, Feature& f) {
                  int i = Find("player.vitalindex")->i;
                  float mx = A::VI_GET_PED_VITAL_MAX(c.ped, i);
                  if (mx > 0.0f) A::VI_SET_PED_VITAL(c.ped, mx * f.f, i);
                  else Notify(hnh::Dit("Ton personnage n'a pas cette jauge. Essaie un autre numéro.", "Your character does not have that meter. Try another number."));
              });
        Reads(Int(C::Player, "player.maxhealth", "Max health", {"SET_PED_MAX_HEALTH", "SET_ENTITY_HEALTH"}, 200, 100, 10000, 100,
            [none](Ctx& c, Feature& f) {
                A::SET_PED_MAX_HEALTH(c.ped, f.i);
                A::SET_ENTITY_HEALTH(c.ped, f.i, none, false, false);
            }),
              {"GET_ENTITY_MAX_HEALTH"}, [](Ctx& c, Feature& f) { f.i = std::clamp(A::GET_ENTITY_MAX_HEALTH(c.ped, false), f.imin, f.imax); });
        Float(C::Player, "player.regen", "Health recharge multiplier", {"SET_PLAYER_HEALTH_RECHARGE_MULTIPLIER", "GET_PLAYER_INDEX"},
              1.0f, 0.0f, 20.0f, 0.5f,
              [](Ctx&, Feature& f) { A::SET_PLAYER_HEALTH_RECHARGE_MULTIPLIER(A::GET_PLAYER_INDEX(), f.f); });
        Action(C::Player, "player.clearwanted", "Clear wanted level", {"CLEAR_PLAYER_WANTED_LEVEL"},
               [](Ctx& c, Feature&) { A::CLEAR_PLAYER_WANTED_LEVEL(c.ped); });
        Toggle(C::Player, "player.neverwanted", "Never wanted", {"CLEAR_PLAYER_WANTED_LEVEL", "SET_MAX_WANTED_LEVEL", "GET_PLAYER_WANTED_LEVEL"},
               Hold::Interval, [this](Ctx& c, Feature& f) {
                   if (f.on) {
                       if (maxWanted_ < 0 && exists_("GET_MAX_WANTED_LEVEL")) maxWanted_ = A::GET_MAX_WANTED_LEVEL();  // celui du jeu, lu avant d'y toucher
                       A::SET_MAX_WANTED_LEVEL(0);
                       if (A::GET_PLAYER_WANTED_LEVEL(c.ped) > 0) A::CLEAR_PLAYER_WANTED_LEVEL(c.ped);
                   } else {
                       const Feature* choisi = Find("player.maxwanted");  // HNH : le maximum choisi, sinon celui du jeu (lu : 6 au debut)
                       A::SET_MAX_WANTED_LEVEL(choisi->change || maxWanted_ <= 0 ? choisi->i : maxWanted_);
                       maxWanted_ = -1;
                   }
               });
        Reads(Int(C::Player, "player.setwanted", "Set wanted level", {"VI_RAISE_PLAYER_WANTED_LEVEL", "CLEAR_PLAYER_WANTED_LEVEL"}, 0, 0, 5, 1,
            [](Ctx& c, Feature& f) {
                // the raise native never lowers, so clear first
                A::CLEAR_PLAYER_WANTED_LEVEL(c.ped);
                if (f.i > 0) A::VI_RAISE_PLAYER_WANTED_LEVEL(c.ped, f.i);
            }),
              {"GET_PLAYER_WANTED_LEVEL"}, [](Ctx& c, Feature& f) { f.i = std::clamp(A::GET_PLAYER_WANTED_LEVEL(c.ped), f.imin, f.imax); });
        Int(C::Player, "player.maxwanted", "Max wanted level", {"SET_MAX_WANTED_LEVEL"}, 5, 0, 6, 1,
            [](Ctx&, Feature& f) { A::SET_MAX_WANTED_LEVEL(f.i); });
        Toggle(C::Player, "player.wantedoff", "Disable wanted system", {"_SET_DISABLE_PLAYER_WANTED_LEVEL"}, Hold::Interval,
               [](Ctx& c, Feature& f) { A::_SET_DISABLE_PLAYER_WANTED_LEVEL(c.ped, f.on); });
        Toggle(C::Player, "player.ignored", "Everyone ignores player", {"SET_EVERYONE_IGNORE_PLAYER"}, Hold::Interval,
               [](Ctx& c, Feature& f) { A::SET_EVERYONE_IGNORE_PLAYER(c.ped, f.on); });
        Toggle(C::Player, "player.policeignore", "Police ignore player", {"SET_POLICE_IGNORE_PLAYER"}, Hold::Interval,
               [](Ctx& c, Feature& f) { A::SET_POLICE_IGNORE_PLAYER(c.ped, f.on); });
        Toggle(C::Player, "player.invisible", "Invisible", {"SET_ENTITY_VISIBLE"}, Hold::Interval,
               [](Ctx& c, Feature& f) { A::SET_ENTITY_VISIBLE(c.ped, !f.on); });
        Int(C::Player, "player.alpha", "Opacity", {"SET_ENTITY_ALPHA"}, 255, 0, 255, 15,
            [](Ctx& c, Feature& f) { A::SET_ENTITY_ALPHA(c.ped, f.i, false); });
        Toggle(C::Player, "player.noragdoll", "No ragdoll", {"SET_PED_CAN_RAGDOLL"}, Hold::Interval,
               [](Ctx& c, Feature& f) { A::SET_PED_CAN_RAGDOLL(c.ped, !f.on); });
        Toggle(C::Player, "player.nodamage", "Cannot be damaged", {"SET_ENTITY_CAN_BE_DAMAGED"}, Hold::Interval,
               [](Ctx& c, Feature& f) { A::SET_ENTITY_CAN_BE_DAMAGED(c.ped, !f.on); });
        Toggle(C::Player, "player.proofs", "All damage proofs", {"SET_ENTITY_PROOFS"}, Hold::Interval,
               [](Ctx& c, Feature& f) { A::SET_ENTITY_PROOFS(c.ped, f.on ? 0x7FFFFFFF : 0, f.on); })
            .guess = true;  // VI takes a bit set here (GTA V took eight bools); which bit is which is not known
        // HNH : une part du maximum, que le jeu multiplie lui-meme par ce maximum, et qu'il refuse au-dessus de 100 (lu : 0x145B7EFC0).
        Toggle(C::Player, "player.stamina", "Infinite stamina", {"_RESTORE_PED_STAMINA"}, Hold::Interval,
               [](Ctx& c, Feature& f) {
                   if (f.on) A::_RESTORE_PED_STAMINA(c.ped, 1.0f);
               });
        // HNH : au-dessus de 1,15 le jeu ignore l'appel (lu : 0x144BE35C0) ; a 1,5 ou 2, rien ne changeait. Le reste vient d'une poussee
        // vers l'avant, a chaque image ou il court les pieds au sol et avance vraiment. Jamais essaye en jeu.
        Float(C::Player, "player.moverate", "Move rate", {"SET_PED_MOVE_RATE_OVERRIDE"}, 1.0f, 0.2f, 5.0f, 0.1f,
              [](Ctx& c, Feature& f) { A::SET_PED_MOVE_RATE_OVERRIDE(c.ped, std::min(f.f, 1.15f)); });
        Toggle(C::Player, "player.fastrun", "Hold move rate",
               {"SET_PED_MOVE_RATE_OVERRIDE", "IS_PED_SPRINTING", "IS_PED_RUNNING", "IS_ENTITY_IN_AIR", "GET_ENTITY_FORWARD_VECTOR",
                "GET_ENTITY_SPEED_VECTOR", "SET_ENTITY_VELOCITY"},
               Hold::Frame, [this](Ctx& c, Feature& f) {
                   const float fois = Find("player.moverate")->f;
                   if (!f.on) { course_ = 0; return; }
                   A::SET_PED_MOVE_RATE_OVERRIDE(c.ped, std::min(fois, 1.15f));
                   if (fois <= 1.15f || c.inVehicle || A::IS_ENTITY_IN_AIR(c.ped)) return;
                   const float allure = A::IS_PED_SPRINTING(c.ped) ? 7.0f : A::IS_PED_RUNNING(c.ped) ? 4.0f : 0.0f;  // m/s, a peu pres celles du jeu
                   if (allure == 0.0f) return;
                   const Vec3 d = A::GET_ENTITY_FORWARD_VECTOR(c.ped), v = Elan(c.ped);
                   const float avance = d.x * v.x + d.y * v.y;
                   if (avance < 1.0f) return;  // contre un mur, ou de cote en visant : il n'avance pas, ne pas l'y pousser
                   A::SET_ENTITY_VELOCITY(c.ped, V(d.x * allure * fois, d.y * allure * fois, v.z));  // v.z : la pente, ou le debut d'un saut
                   if (++course_ == 1 || course_ == 60)  // a la soixantieme, « il allait a » dit si la poussee tient d'une image a l'autre
                       NoterPoussee("trainer: course : poussee %.0f, demande %.1f m/s, il allait a %.1f", static_cast<float>(course_), allure * fois, avance);
               }).fresh = true;
        // HNH : le jeu n'a pas de super saut. Une poussee par saut, quand les pieds quittent le sol : seule la montee change, l'elan reste
        // celui du jeu, dans le sens ou il allait. Si le debut du saut la reprend, elle est redonnee, un quart de seconde au plus.
        Float(C::Player, "player.jumpheight", "Super jump height (m)", {}, 10.0f, 2.0f, 100.0f, 1.0f, [](Ctx&, Feature&) {});
        Toggle(C::Player, "player.superjump", "Super jump",
               {"IS_PED_JUMPING", "IS_ENTITY_IN_AIR", "GET_ENTITY_COORDS", "GET_ENTITY_SPEED_VECTOR", "SET_ENTITY_VELOCITY"}, Hold::Frame,
               [this](Ctx& c, Feature& f) {
                   const float metres = Find("player.jumpheight")->f, montee = std::sqrt(2.0f * 9.81f * metres);
                   const std::uint32_t t = std::max(c.nowMs, 1u);
                   if (!f.on || c.inVehicle || !A::IS_PED_JUMPING(c.ped)) {
                       if (saut_.pousse)
                           NoterPoussee("trainer: saut : monte de %.1f m, demande %.0f m, fini %.0f ms apres la poussee", saut_.haut - saut_.sol, metres, static_cast<float>(t - saut_.pousse));
                       saut_ = {};
                       return;
                   }
                   const float z = A::GET_ENTITY_COORDS(c.ped, true).z;
                   if (!saut_.depuis) saut_ = Saut{t, 0, z, z};
                   saut_.haut = std::max(saut_.haut, z);
                   if (!saut_.pousse && !A::IS_ENTITY_IN_AIR(c.ped) && t - saut_.depuis < 250) return;
                   const Vec3 v = Elan(c.ped);
                   if (saut_.pousse && (t - saut_.pousse > 250 || v.z > 0.55f * montee)) return;  // en un quart de seconde, le poids en laisse 0,6 a un saut de 2 m
                   if (!saut_.pousse) saut_.pousse = t;
                   A::SET_ENTITY_VELOCITY(c.ped, V(v.x, v.y, montee));
               }).fresh = true;
        Toggle(C::Player, "player.freeze", "Freeze position", {"FREEZE_ENTITY_POSITION"}, Hold::None,
               [](Ctx& c, Feature& f) { A::FREEZE_ENTITY_POSITION(c.ped, f.on); });
        Toggle(C::Player, "player.nogravity", "No gravity", {"SET_PED_GRAVITY"}, Hold::Interval,
               [](Ctx& c, Feature& f) { A::SET_PED_GRAVITY(c.ped, !f.on); });
        Toggle(C::Player, "player.nocollision", "No collision", {"SET_ENTITY_COLLISION"}, Hold::Interval,
               [](Ctx& c, Feature& f) { A::SET_ENTITY_COLLISION(c.ped, !f.on, false, false); })
            .checked = "2026-11-26: GET_ENTITY_COLLISION_DISABLED read 1 on, 0 off";  // VI added a second bool; both are set alike here
        Action(C::Player, "player.clean", "Clean blood and water", {"CLEAR_PED_BLOOD_DAMAGE", "CLEAR_PED_WETNESS"},
               [](Ctx& c, Feature&) {
                   A::CLEAR_PED_BLOOD_DAMAGE(c.ped);
                   A::CLEAR_PED_WETNESS(c.ped);
               });
        // Risky on the player while a script is driving it: in the game's first scene this killed the game in
        // 3 of 7 uses (runs 35, 36 and 45; a fatal write on an engine thread at image+0x2215C35), with either
        // value of the last flag. It is also what frees the ped from the scripted action there. Experimental.
        Action(C::Player, "player.stoptasks", "Stop current action (can crash in scripted scenes)", {"CLEAR_PED_TASKS_IMMEDIATELY"},
               [](Ctx& c, Feature&) { A::CLEAR_PED_TASKS_IMMEDIATELY(c.ped, false, false); }).guess = true;
        Action(C::Player, "player.suicide", "Suicide", {"SET_ENTITY_HEALTH"},
               [none](Ctx& c, Feature&) { A::SET_ENTITY_HEALTH(c.ped, 0, none, false, false); });

        Action(C::Player, "player.launch", "Launch upwards", {"SET_ENTITY_VELOCITY"},
               [](Ctx& c, Feature&) { A::SET_ENTITY_VELOCITY(c.ped, V(0, 0, 18.0f)); });
        Toggle(C::Player, "player.entitygravity", "No gravity (entity)", {"SET_ENTITY_HAS_GRAVITY"}, Hold::Interval,
               [](Ctx& c, Feature& f) { A::SET_ENTITY_HAS_GRAVITY(c.ped, !f.on); });
        Reads(Int(C::Player, "player.accuracy", "Accuracy", {"SET_PED_ACCURACY"}, 100, 0, 100, 10,
                  [](Ctx& c, Feature& f) { A::SET_PED_ACCURACY(c.ped, f.i); }),
              {"GET_PED_ACCURACY"}, [](Ctx& c, Feature& f) { f.i = std::clamp(A::GET_PED_ACCURACY(c.ped), f.imin, f.imax); });
        Float(C::Player, "player.sweat", "Sweat", {"SET_PED_SWEAT"}, 0.0f, 0.0f, 100.0f, 10.0f,
              [](Ctx& c, Feature& f) { A::SET_PED_SWEAT(c.ped, f.f); });
        Action(C::Player, "player.extinguish", "Put out fire on player", {"STOP_ENTITY_FIRE"},
               [](Ctx& c, Feature&) { A::STOP_ENTITY_FIRE(c.ped, false, true); });
        Toggle(C::Player, "player.onlyplayerdamage", "Only damaged by player", {"SET_ENTITY_ONLY_DAMAGED_BY_PLAYER"}, Hold::Interval,
               [](Ctx& c, Feature& f) { A::SET_ENTITY_ONLY_DAMAGED_BY_PLAYER(c.ped, f.on); });

        Action(C::Player, "player.model", "Change player model: model selected in SPAWN",
               {"SET_PLAYER_MODEL", "GET_PLAYER_INDEX", "REQUEST_MODEL", "HAS_MODEL_LOADED", "IS_MODEL_VALID", "SET_MODEL_AS_NO_LONGER_NEEDED"},
               [this](Ctx&, Feature&) {
                   ModelKey model = SelectedModel();
                   using shvi::invoke;
                   using shvi::sdk::EngineHash;
                   if (!model || EstUn("IS_MODEL_A_VEHICLE", model) || !ModelQuery("IS_MODEL_VALID", model)) {
                       Log("trainer: model not valid (models are 64-bit keys), or not a person");
                       Notify(hnh::Dit("Ce modèle n'est pas un personnage. Pour changer de corps : « Carrure », dans cette page.",
                                       "This model is not a person. To change your body: \"Build\", on this page."));
                       return;
                   }
                   invoke<void>(EngineHash("REQUEST_MODEL"), model, false);
                   for (int i = 0; i < 200 && !ModelQuery("HAS_MODEL_LOADED", model); ++i) shvi::wait(0);
                   if (ModelQuery("HAS_MODEL_LOADED", model)) invoke<void>(EngineHash("SET_PLAYER_MODEL"), A::GET_PLAYER_INDEX(), model, false);
                   invoke<void>(EngineHash("SET_MODEL_AS_NO_LONGER_NEEDED"), model);
               }).guess = true;  // GTA V's sequence; VI's extra flag arguments are left false

        Toggle(C::Player, "player.breath", "Unlimited breath underwater", {"SET_PED_MAX_TIME_UNDERWATER", "SET_PED_MAX_TIME_IN_WATER"}, Hold::Interval,
               [](Ctx& c, Feature& f) {
                   // HNH : des secondes. Une valeur negative rend la limite du jeu (lu : 0x144BBD2A0 et 0x144BE0B80, ou le joueur n'en a
                   // aucune a la surface) ; 30 s le faisait se noyer en nageant, une fois l'option eteinte.
                   A::SET_PED_MAX_TIME_UNDERWATER(c.ped, f.on ? 100000.0f : -1.0f);
                   A::SET_PED_MAX_TIME_IN_WATER(c.ped, f.on ? 100000.0f : -1.0f);
               }).guess = true;
        Action(C::Player, "player.jump", "Jump", {"TASK_JUMP"}, [](Ctx& c, Feature&) { A::TASK_JUMP(c.ped, true); });
        Action(C::Player, "player.ability", "Activate special ability", {"_SPECIAL_ABILITY_SET_ACTIVATE"},
               [](Ctx& c, Feature&) { A::_SPECIAL_ABILITY_SET_ACTIVATE(c.ped, 0); });
        // The ability meter (types 0 and 1 are the only ones scripts use). Names read from the code, not yet
        // confirmed in game: experimental through their confidence.
        Action(C::Player, "player.abilitycharge", "Charge special ability", {"VI_CHARGE_SPECIAL_ABILITY"}, [](Ctx& c, Feature&) {
            A::VI_CHARGE_SPECIAL_ABILITY(c.ped, 0, 1.0f, false, false);  // the form scripts use
            A::VI_CHARGE_SPECIAL_ABILITY(c.ped, 1, 1.0f, false, false);
        });
        // The amount getter is not a 0..1 fraction (read 10.0 in game), so this charges on every interval.
        Toggle(C::Player, "player.abilityfull", "Keep special ability charged", {"VI_CHARGE_SPECIAL_ABILITY"}, Hold::Interval,
               [](Ctx& c, Feature& f) {
                   if (!f.on) return;
                   for (int t = 0; t < 2; ++t) A::VI_CHARGE_SPECIAL_ABILITY(c.ped, t, 1.0f, false, false);
               });
        Action(C::Player, "player.abilityreset", "Reset special ability", {"VI_RESET_PLAYER_SPECIAL_ABILITY"},
               [](Ctx& c, Feature&) { A::VI_RESET_PLAYER_SPECIAL_ABILITY(c.ped, 0); });
        Toggle(C::Player, "player.abilityoff", "Disable special ability", {"_SPECIAL_ABILITY_SET_DISABLED"}, Hold::Interval,
               [](Ctx& c, Feature& f) { A::_SPECIAL_ABILITY_SET_DISABLED(c.ped, 0, f.on); });
        Toggle(C::Player, "player.autowalk", "Auto-walk forward", {"SIMULATE_PLAYER_INPUT_GAIT", "GET_PLAYER_INDEX"}, Hold::Interval,
               [](Ctx&, Feature& f) {
                   // HNH : vitesse 1, une duree en ms, et 0 PAR RAPPORT a la ou il regarde : le premier « vrai » (lu : 0x141081DFE). Faux, 0
                   // est le nord, et il partait toujours au nord.
                   if (f.on) A::SIMULATE_PLAYER_INPUT_GAIT(A::GET_PLAYER_INDEX(), 1.0f, 1000, 0.0f, true, false);
               });

        // ============================================================ WEAPONS
        Toggle(C::Weapons, "weapon.infclip", "Infinite ammo (no reload)", {"SET_PED_INFINITE_AMMO_CLIP"}, Hold::Interval,
               [](Ctx& c, Feature& f) { A::SET_PED_INFINITE_AMMO_CLIP(c.ped, f.on); });
        Action(C::Weapons, "weapon.refill", "Refill current weapon", {"_REFILL_AMMO_IN_CURRENT_PED_WEAPON"},
               [](Ctx& c, Feature&) { A::_REFILL_AMMO_IN_CURRENT_PED_WEAPON(c.ped); });
        // HNH : lu dans 0x12E1F80 : remplir prend dans la reserve, qui finit par etre vide. On la remonte d'abord, sous deux chargeurs.
        Toggle(C::Weapons, "weapon.autorefill", "Keep current weapon full",
               {"_REFILL_AMMO_IN_CURRENT_PED_WEAPON", "GET_CURRENT_PED_WEAPON", "GET_PED_AMMO_TYPE_FROM_WEAPON", "GET_PED_AMMO_BY_TYPE",
                "GET_MAX_AMMO_IN_CLIP", "SET_PED_AMMO_BY_TYPE"}, Hold::Interval, [](Ctx& c, Feature& f) {
                   if (!f.on) return;
                   std::uint64_t arme = 0;
                   A::GET_CURRENT_PED_WEAPON(c.ped, shvi_p2u(&arme), 0, false);
                   const std::uint32_t w = static_cast<std::uint32_t>(arme), sorte = w ? A::GET_PED_AMMO_TYPE_FROM_WEAPON(c.ped, w) : 0;
                   if (sorte && A::GET_PED_AMMO_BY_TYPE(c.ped, sorte) < 2 * A::GET_MAX_AMMO_IN_CLIP(c.ped, w)) A::SET_PED_AMMO_BY_TYPE(c.ped, sorte, 9999, 0);
                   A::_REFILL_AMMO_IN_CURRENT_PED_WEAPON(c.ped);
               });
        Action(C::Weapons, "weapon.fillclip", "Fill clip of best weapon",
               {"GET_BEST_PED_WEAPON", "GET_MAX_AMMO_IN_CLIP", "SET_AMMO_IN_CLIP"}, [this](Ctx& c, Feature&) {
                   std::uint32_t w = A::GET_BEST_PED_WEAPON(c.ped, false, true);
                   if (w) A::SET_AMMO_IN_CLIP(c.ped, w, A::GET_MAX_AMMO_IN_CLIP(c.ped, w));
                   else Notify(hnh::Dit("Tu n'as pas d'arme à remplir. Prends-en une d'abord.", "You do not have a weapon to fill. Take one first."));
               }).blocked = "SET_AMMO_IN_CLIP wants the address of a 16-byte weapon id, not a hash: it faults and keeps the game's script lock";  // HNH
        Choice(C::Weapons, "weapon.collection", "Give weapon collection", {"_GIVE_WEAPON_COLLECTION_TO_PED"}, kWeaponCollections,
               [this](Ctx& c, Feature& f) {
                   // scripts call it as (ped, collection, 0x066532DD "LoadOut")
                   std::uint32_t h = HashAt(kWeaponCollections, f.i);
                   if (h && h != 0x066532DDu) A::_GIVE_WEAPON_COLLECTION_TO_PED(c.ped, h, 0x066532DDu);
                   else Notify(hnh::Dit("Choisis d'abord un lot dans la liste.", "Pick a set in the list first."));  // le premier nom n'est pas un lot
               }).checked = "runs 47, 50 and 2026-11-26: the listed weapons change with each collection (1 to 4)";
        // A collection replaces the ped's weapons (seen in game, run 47: 1 -> 2 -> 4 -> 2 listed weapons). This
        // applies each collection in turn, counts the listed weapons the ped then has,
        // logs the table and ends on the largest one. Five seconds apart: the weapons arrive late.
        Action(C::Weapons, "weapon.bestcollection", "Give the largest weapon collection",
               {"_GIVE_WEAPON_COLLECTION_TO_PED", "HAS_PED_GOT_WEAPON"}, [this](Ctx&, Feature&) {
                   if (!scan_.active) {
                       scan_ = CollectionScan{};
                       scan_.active = true;
                       Log("trainer: trying every weapon collection");
                   }
                   Notify(hnh::Dit("J'essaie tous les lots d'armes, deux à trois minutes ; tes armes changent pendant ce temps…",
                                   "Trying every weapon set, two to three minutes; your weapons change in the meantime…"));
               }).checked = "2026-11-26: scanned all collections, applied the largest (4 listed weapons)";
        // HNH : la liste du catalogue, des noms clairs a la place des codes (hnh_catalogue.hpp).
        ChoiceList(C::Weapons, "weapon.equip", "Equip weapon", {"SET_CURRENT_PED_WEAPON"}, Names(weapons_), [this](Ctx& c, Feature&) {
            const hnh::Entree* w = Picked(weapons_, "weapon.equip");
            if (!w) return;
            if (exists_("HAS_PED_GOT_WEAPON") && !A::HAS_PED_GOT_WEAPON(c.ped, w->cle, 0, false))
                Notify(std::string(hnh::Nom(*w)) + hnh::Dit(" : appuie sur « Donner » pour l'avoir…", ": press \"Give\" to get it…"));
            A::SET_CURRENT_PED_WEAPON(c.ped, w->cle, true, 0, false, false, 4);
        });
        Int(C::Weapons, "weapon.givecount", "Give: count", {}, 1, 1, 10, 1, [](Ctx&, Feature&) {});
        // HNH : par le don direct du noyau. La forme d'origine (VI_GIVE_ITEM_TO_PED_ASYNC) attendait une tache de script et faisait planter le jeu.
        Action(C::Weapons, "weapon.give", "Give the weapon selected above", kWeapon, [this](Ctx& c, Feature&) {
            if (const hnh::Entree* w = Picked(weapons_, "weapon.equip")) items_.Armes(c.ped, c.nowMs, {w}, Find("weapon.givecount")->i);
        }).fresh = true;
        Action(C::Weapons, "weapon.giveall", "Give every listed weapon", kWeapon, [this](Ctx& c, Feature&) { items_.Armes(c.ped, c.nowMs, weapons_, 1); }).fresh = true;
        ChoiceList(C::Weapons, "weapon.ammotype", "Ammo type", {}, Names(ammo_), [](Ctx&, Feature&) {});
        // In game the native only raises the count and stops at the type's maximum: 0 -> 37 -> 60 took, 60 -> 10
        // did not, 250 gave 100. To lower, remove all ammo first.
        Int(C::Weapons, "weapon.setammo", "Raise ammo of that type to", {"SET_PED_AMMO_BY_TYPE"}, 250, 0, 9999, 50,
            [this](Ctx& c, Feature& f) {
                if (const hnh::Entree* a = Picked(ammo_, "weapon.ammotype")) A::SET_PED_AMMO_BY_TYPE(c.ped, a->cle, f.i, 0);
            })
            .checked = "2026-11-26: pistol ammo 0 -> 37 -> 60 by read-back; never lowers, capped at 100";
        Action(C::Weapons, "weapon.drop", "Drop current weapon", {"MAKE_PED_DROP_WEAPON"},
               [](Ctx& c, Feature&) { A::MAKE_PED_DROP_WEAPON(c.ped, true, 0, false, false); });
        Action(C::Weapons, "weapon.removeammo", "Remove all ammo", {"_REMOVE_ALL_PED_AMMO"},
               [](Ctx& c, Feature&) { A::_REMOVE_ALL_PED_AMMO(c.ped); })
            .checked = "2026-11-26: pistol 100 and a second type 12 -> none left by read-back";
        // HNH : lu dans le programme (0x5E8BCA0) : elle range les armes, d'un coup ou, avec « non », en les montrant ranger. Rien ne reste donc
        // a defaire : elles reviennent quand le joueur en reprend une. Tenue allumee, pour que la case dise vrai.
        Toggle(C::Weapons, "weapon.hide", "Hide carried weapons", {"_HIDE_PED_WEAPONS"}, Hold::Interval,
               [](Ctx& c, Feature& f) {
                   if (f.on) A::_HIDE_PED_WEAPONS(c.ped, 2, true);
               });
        Toggle(C::Weapons, "weapon.keepdrop", "Keep weapons when dead", {"SET_PED_DROPS_WEAPONS_WHEN_DEAD"}, Hold::Interval,
               [](Ctx& c, Feature& f) { A::SET_PED_DROPS_WEAPONS_WHEN_DEAD(c.ped, 1, f.on); });

        // ============================================================ VEHICLE
        Action(C::Vehicle, "veh.repair", "Repair",
               {"SET_VEHICLE_FIXED", "SET_VEHICLE_ENGINE_HEALTH", "SET_VEHICLE_BODY_HEALTH", "SET_VEHICLE_PETROL_TANK_HEALTH"},
               [](Ctx& c, Feature&) {
                   if (!c.inVehicle) return;
                   A::SET_VEHICLE_FIXED(c.veh);
                   // VI healths are 0..1, not GTA V's 0..1000: an untouched vehicle read 1 / 1 / 1 in game (run 25).
                   A::SET_VEHICLE_ENGINE_HEALTH(c.veh, 1.0f);
                   A::SET_VEHICLE_BODY_HEALTH(c.veh, 1.0f);
                   A::SET_VEHICLE_PETROL_TANK_HEALTH(c.veh, 1.0f);
               });
        Action(C::Vehicle, "veh.clean", "Wash", {"SET_VEHICLE_DIRT_LEVEL"}, [](Ctx& c, Feature&) {
            if (c.inVehicle) A::SET_VEHICLE_DIRT_LEVEL(c.veh, 0.0f);
        });
        Toggle(C::Vehicle, "veh.god", "Indestructible",
               {"SET_ENTITY_INVINCIBLE", "SET_VEHICLE_STRONG", "SET_VEHICLE_TYRES_CAN_BURST", "SET_VEHICLE_CAN_BE_VISIBLY_DAMAGED"},
               Hold::Interval, [](Ctx& c, Feature& f) {
                   if (!c.inVehicle) return;
                   A::SET_ENTITY_INVINCIBLE(c.veh, f.on);
                   A::SET_VEHICLE_STRONG(c.veh, f.on);
                   A::SET_VEHICLE_TYRES_CAN_BURST(c.veh, !f.on);
                   A::SET_VEHICLE_CAN_BE_VISIBLY_DAMAGED(c.veh, !f.on);
               });
        Toggle(C::Vehicle, "veh.autorepair", "Auto repair", {"SET_VEHICLE_FIXED", "GET_VEHICLE_ENGINE_HEALTH", "GET_VEHICLE_BODY_HEALTH"},
               Hold::Interval, [](Ctx& c, Feature& f) {
                   if (!f.on || !c.inVehicle) return;
                   // HNH : de 0 a 1 dans ce jeu (voir veh.repair) ; avec le seuil de GTA V (900) il reparait sans arret.
                   if (A::GET_VEHICLE_ENGINE_HEALTH(c.veh) < 0.9f || A::GET_VEHICLE_BODY_HEALTH(c.veh) < 0.9f) A::SET_VEHICLE_FIXED(c.veh);
               });
        Toggle(C::Vehicle, "veh.engine", "Engine off", {"SET_VEHICLE_ENGINE_ON"}, Hold::None, [](Ctx& c, Feature& f) {
            if (c.inVehicle) A::SET_VEHICLE_ENGINE_ON(c.veh, !f.on, true, f.on);
        });
        {
            Feature& speed = Float(C::Vehicle, "veh.speed", "Speed (m/s)", {"SET_VEHICLE_FORWARD_SPEED"}, 0.0f, 0.0f, 140.0f, 5.0f, [](Ctx& c, Feature& f) {
                if (c.inVehicle) A::SET_VEHICLE_FORWARD_SPEED(c.veh, f.f, false);
            });
            speed.fresh = true;
            Reads(speed, {"GET_ENTITY_SPEED"}, [](Ctx& c, Feature& f) { f.f = c.inVehicle ? std::clamp(A::GET_ENTITY_SPEED(c.veh), f.fmin, f.fmax) : 0.0f; });
        }
        Float(C::Vehicle, "veh.boostspeed", "Boost speed (m/s)", {}, 40.0f, 5.0f, 150.0f, 5.0f, [](Ctx&, Feature&) {});
        Action(C::Vehicle, "veh.boost", "Boost", {"SET_VEHICLE_FORWARD_SPEED"}, [this](Ctx& c, Feature&) {
            Feature* s = Find("veh.boostspeed");
            if (c.inVehicle) A::SET_VEHICLE_FORWARD_SPEED(c.veh, s ? s->f : 40.0f, false);
        });
        Action(C::Vehicle, "veh.stop", "Stop dead", {"SET_VEHICLE_FORWARD_SPEED"}, [](Ctx& c, Feature&) {
            if (c.inVehicle) A::SET_VEHICLE_FORWARD_SPEED(c.veh, 0.0f, false);
        });
        Action(C::Vehicle, "veh.flip", "Set on wheels", {"SET_VEHICLE_ON_GROUND_PROPERLY"}, [](Ctx& c, Feature&) {
            if (c.inVehicle) A::SET_VEHICLE_ON_GROUND_PROPERLY(c.veh, true, 0, false);
        });
        ChoiceList(C::Vehicle, "veh.lights", "Lights", {"SET_VEHICLE_LIGHTS"}, {"Normal", "Off", "On"},
                   [](Ctx& c, Feature& f) {
                       if (c.inVehicle) A::SET_VEHICLE_LIGHTS(c.veh, f.i);
                   });
        Reads(ChoiceList(C::Vehicle, "veh.locks", "Door locks", {"SET_VEHICLE_DOORS_LOCKED"},
                         {"None", "Unlocked", "Locked", "Locked for player", "Locked (player inside)"}, [](Ctx& c, Feature& f) {
                             if (c.inVehicle) A::SET_VEHICLE_DOORS_LOCKED(c.veh, f.i);
                         }),
              {"GET_VEHICLE_DOOR_LOCK_STATUS"}, [](Ctx& c, Feature& f) {
                  if (c.inVehicle) f.i = std::max(0, A::GET_VEHICLE_DOOR_LOCK_STATUS(c.veh));  // tel quel, meme hors de la liste : c'est lui qu'on rendra
              });
        Action(C::Vehicle, "veh.opendoors", "Open all doors", {"SET_VEHICLE_DOOR_OPEN"}, [](Ctx& c, Feature&) {
            if (!c.inVehicle) return;
            for (int d = 0; d < 6; ++d) A::SET_VEHICLE_DOOR_OPEN(c.veh, d, false, true);
        });
        Action(C::Vehicle, "veh.closedoors", "Close all doors", {"SET_VEHICLE_DOORS_SHUT"}, [](Ctx& c, Feature&) {
            if (c.inVehicle) A::SET_VEHICLE_DOORS_SHUT(c.veh, true);
        });
        Toggle(C::Vehicle, "veh.seatbelt", "Never fall off or fly out", {"SET_PED_CAN_BE_KNOCKED_OFF_VEHICLE"}, Hold::Interval,
               [](Ctx& c, Feature& f) { A::SET_PED_CAN_BE_KNOCKED_OFF_VEHICLE(c.ped, f.on ? 1 : 0); });
        Toggle(C::Vehicle, "veh.nogravity", "No gravity", {"SET_VEHICLE_GRAVITY"}, Hold::Interval, [](Ctx& c, Feature& f) {
            if (c.inVehicle) A::SET_VEHICLE_GRAVITY(c.veh, !f.on);
        });
        Toggle(C::Vehicle, "veh.invisible", "Invisible vehicle", {"SET_ENTITY_VISIBLE"}, Hold::Interval, [](Ctx& c, Feature& f) {
            if (c.inVehicle) A::SET_ENTITY_VISIBLE(c.veh, !f.on);
        });
        Action(C::Vehicle, "veh.bursttyres", "Burst tyres", {"SET_VEHICLE_TYRE_BURST"}, [](Ctx& c, Feature&) {
            if (!c.inVehicle) return;
            for (int t = 0; t < 8; ++t) A::SET_VEHICLE_TYRE_BURST(c.veh, t, true, 1000.0f);
        });
        Action(C::Vehicle, "veh.warpnearest", "Enter nearest vehicle", {"SET_PED_INTO_VEHICLE", "GET_ENTITY_COORDS", "IS_VEHICLE_SEAT_FREE"},
               [this](Ctx& c, Feature&) {
                   const auto l = Nearby(c, SHVI_ENTITY_VEHICLE, 80.0f, true);
                   if (Vide(l, SHVI_ENTITY_VEHICLE, 80.0f)) return;
                   for (const Ref& v : l)
                       if (A::IS_VEHICLE_SEAT_FREE(v, -1)) { A::SET_PED_INTO_VEHICLE(c.ped, v, -1); return; }
                   Notify(hnh::Dit("Aucun véhicule libre autour de toi : ils ont tous un conducteur.", "No free vehicle around you: they all have a driver."));
               });
        Action(C::Vehicle, "veh.unlocknear", "Unlock nearby vehicles",
               {"SET_VEHICLE_DOORS_LOCKED", "SET_VEHICLE_DOORS_LOCKED_FOR_ALL_PLAYERS", "GET_ENTITY_COORDS"}, [this](Ctx& c, Feature&) {
                   const auto l = Nearby(c, SHVI_ENTITY_VEHICLE, 30.0f, false);
                   for (const Ref& v : l) {
                       A::SET_VEHICLE_DOORS_LOCKED(v, 1);  // « Unlocked », comme veh.locks
                       A::SET_VEHICLE_DOORS_LOCKED_FOR_ALL_PLAYERS(v, false);
                   }
                   Notify(l.empty() ? std::string(hnh::Dit("Aucun véhicule à moins de 30 mètres.", "No vehicle less than 30 metres away."))
                                    : hnh::Dit("Véhicules déverrouillés autour de toi : ", "Vehicles unlocked around you: ") + std::to_string(l.size()) + ".");
               }).guess = true;  // l'etat 1 est celui de GTA V
        Action(C::Vehicle, "veh.explode", "Explode", {"EXPLODE_VEHICLE"}, [none](Ctx& c, Feature&) {
            if (c.inVehicle) A::EXPLODE_VEHICLE(c.veh, true, false, none);
        });
        Action(C::Vehicle, "veh.delete", "Delete", {"DELETE_VEHICLE", "SET_ENTITY_AS_MISSION_ENTITY"}, [](Ctx& c, Feature&) {
            if (!c.inVehicle) return;
            Ref v = c.veh;
            A::SET_ENTITY_AS_MISSION_ENTITY(v, true, true);
            A::DELETE_VEHICLE(shvi_p2u(&v));  // takes the address of the script's reference and clears it
        }).guess = true;  // the by-reference argument is assumed to be a pointer to the 16-byte reference

        Toggle(C::Vehicle, "veh.handbrake", "Handbrake", {"SET_VEHICLE_HANDBRAKE"}, Hold::Frame, [](Ctx& c, Feature& f) {
            if (c.inVehicle) A::SET_VEHICLE_HANDBRAKE(c.veh, f.on);
        });
        Toggle(C::Vehicle, "veh.interiorlight", "Interior light", {"SET_VEHICLE_INTERIORLIGHT"}, Hold::None, [](Ctx& c, Feature& f) {
            if (c.inVehicle) A::SET_VEHICLE_INTERIORLIGHT(c.veh, f.on);
        });
        Toggle(C::Vehicle, "veh.fullbeam", "Full beam", {"SET_VEHICLE_FULLBEAM"}, Hold::None, [](Ctx& c, Feature& f) {
            if (c.inVehicle) A::SET_VEHICLE_FULLBEAM(c.veh, f.on);
        });
        Toggle(C::Vehicle, "veh.hazards", "Hazard lights", {"SET_VEHICLE_INDICATOR_LIGHTS"}, Hold::None, [](Ctx& c, Feature& f) {
            if (!c.inVehicle) return;
            A::SET_VEHICLE_INDICATOR_LIGHTS(c.veh, false, f.on);
            A::SET_VEHICLE_INDICATOR_LIGHTS(c.veh, true, f.on);
        });
        Toggle(C::Vehicle, "veh.alarm", "Alarm", {"SET_VEHICLE_ALARM"}, Hold::None, [](Ctx& c, Feature& f) {
            if (c.inVehicle) A::SET_VEHICLE_ALARM(c.veh, f.on);
        });
        Toggle(C::Vehicle, "veh.burnout", "Burnout", {"SET_VEHICLE_BURNOUT"}, Hold::Interval, [](Ctx& c, Feature& f) {
            if (c.inVehicle) A::SET_VEHICLE_BURNOUT(c.veh, f.on);
        });
        Action(C::Vehicle, "veh.fixtyres", "Fix tyres", {"SET_VEHICLE_TYRE_FIXED"}, [](Ctx& c, Feature&) {
            if (!c.inVehicle) return;
            for (int t = 0; t < 8; ++t) A::SET_VEHICLE_TYRE_FIXED(c.veh, t);
        });
        Action(C::Vehicle, "veh.breakdoors", "Break off doors", {"SET_VEHICLE_DOOR_BROKEN"}, [](Ctx& c, Feature&) {
            if (!c.inVehicle) return;
            for (int d = 0; d < 6; ++d) A::SET_VEHICLE_DOOR_BROKEN(c.veh, d, false);
        });
        Float(C::Vehicle, "veh.power", "Engine power boost", {"SET_VEHICLE_CHEAT_POWER_INCREASE"}, 1.0f, 0.5f, 10.0f, 0.5f,
              [](Ctx& c, Feature& f) {
                  if (c.inVehicle) A::SET_VEHICLE_CHEAT_POWER_INCREASE(c.veh, f.f - 1.0f);  // HNH : le jeu multiplie par 1 + ce nombre (0x28E842)
              });
        // HNH : SET_VEHICLE_MAX_SPEED ne limite rien (0x10483D0 : une entree de plus dans une liste). Celle-ci regle le corps physique ; -1 rend la
        // vitesse d'origine (lu dans 0x2751180). A 300 m/s, le depart, il n'y a pas de limite.
        Float(C::Vehicle, "veh.maxspeed", "Top speed limit (m/s)", {"SET_ENTITY_MAX_SPEED"}, 300.0f, 5.0f, 300.0f, 5.0f,
              [](Ctx& c, Feature& f) {
                  if (c.inVehicle) A::SET_ENTITY_MAX_SPEED(c.veh, f.f >= 300.0f ? -1.0f : f.f);
              });
        Float(C::Vehicle, "veh.steerbias", "Steering bias", {"SET_VEHICLE_STEER_BIAS"}, 0.0f, -1.0f, 1.0f, 0.1f,
              [](Ctx& c, Feature& f) {
                  if (c.inVehicle) A::SET_VEHICLE_STEER_BIAS(c.veh, f.f);
              });
        Action(C::Vehicle, "veh.own", "Mark as owned, not stolen", {"SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER", "SET_VEHICLE_IS_STOLEN"},
               [](Ctx& c, Feature&) {
                   if (!c.inVehicle) return;
                   A::SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER(c.veh, true);
                   A::SET_VEHICLE_IS_STOLEN(c.veh, false);
               });
        auto& registration = Action(C::Vehicle, "veh.jasonpersonal", "Replace Jason's personal vehicle",
               {"GET_VEHICLE_PED_IS_USING", "VI_GET_PLAYER_CHARACTER_HASH", "GET_PLAYER_INDEX",
                "DECOR_GET_INT", "DOES_ENTITY_EXIST",
                "VI_GET_JASON_VEHICLE_ITEM_SERIAL", "VI_GET_JASON_VEHICLE_SERVICE"}, [this](Ctx& c, Feature&) {
                   if (!c.inVehicle) { Notify("Enter the vehicle you want to register as Jason."); return; }
                   if (Valid(registrationVehicle_)) { Notify("Checking Jason's personal vehicle..."); return; }
                   registrationVehicle_ = c.veh;
                   registrationStart_ = c.nowMs;
                   registrationSerial_ = 0;
                   registrationSent_ = false;
                   registrationFinalized_ = false;
                   Notify("Checking Jason's personal vehicle...");
                   StepRegistration();
               });
        registration.scriptCall = true;
        registration.checked = "Uses the main story vehicle service and confirms Jason's registered serial.";
        Action(C::Vehicle, "veh.launch", "Launch upwards", {"SET_ENTITY_VELOCITY"}, [](Ctx& c, Feature&) {
            if (c.inVehicle) A::SET_ENTITY_VELOCITY(c.veh, V(0, 0, 25.0f));
        });
        Action(C::Vehicle, "veh.extinguish", "Put out fire on vehicle", {"STOP_ENTITY_FIRE"}, [](Ctx& c, Feature&) {
            if (c.inVehicle) A::STOP_ENTITY_FIRE(c.veh, false, true);
        });

        // ============================================================ SPAWN
        // Creation is asynchronous in GTA VI (docs/NATIVEDB.md, section 7): the natives return a task, and
        // the entity shows up in its pool some frames later. Nothing here reads the task.
        Feature& model = ChoiceList(C::Spawn, "spawn.model", "Model (shvi\\trainer_models.txt)", {}, {"(list is empty)"}, [](Ctx&, Feature&) {});
        (void)model;
        Float(C::Spawn, "spawn.distance", "Distance ahead (m)", {}, 6.0f, 1.0f, 50.0f, 1.0f, [](Ctx&, Feature&) {});
        const char* vehicleExperiment = std::getenv("SHVI_EXPERIMENTAL_VEHICLE");
        const bool experimentalVehicle = vehicleExperiment && !std::strcmp(vehicleExperiment, "1");
        { Feature& vf = Action(C::Spawn, "spawn.vehicle", "Spawn vehicle: listed model", {"VI_CREATE_VEHICLE_ASYNC", "GET_ENTITY_COORDS", "GET_ENTITY_FORWARD_VECTOR", "GET_ENTITY_HEADING"},
               [this](Ctx& c, Feature&) {
                   if (EstUn("IS_MODEL_A_PED", SelectedModel())) return Notify(hnh::Dit("Ce modèle n'est pas un véhicule. Prends-en un autre dans la liste.", "This model is not a vehicle. Pick another one in the list."));
                   SpawnVehicle(c, SelectedModel());
               });
          vf.blocked = experimentalVehicle ? nullptr : kAsyncBlocked; vf.scriptCall = true; vf.guess = true; }
        { Feature& vf = Action(C::Spawn, "spawn.vehiclecopy", "Spawn vehicle: same model as mine or nearest",
               {"VI_CREATE_VEHICLE_ASYNC", "GET_ENTITY_MODEL", "GET_ENTITY_COORDS", "GET_ENTITY_FORWARD_VECTOR", "GET_ENTITY_HEADING"},
               [this](Ctx& c, Feature&) {
                   Ref src = c.veh;
                   if (!c.inVehicle) {
                       auto v = Nearby(c, SHVI_ENTITY_VEHICLE, 100.0f, true);
                       if (!v.empty()) src = v.front();
                   }
                   if (Valid(src)) SpawnVehicle(c, ModelOf(src));
                   else Vide({}, SHVI_ENTITY_VEHICLE, 100.0f);
               });
          vf.blocked = experimentalVehicle ? nullptr : kAsyncBlocked; vf.scriptCall = true; vf.guess = true; }
        Action(C::Spawn, "spawn.collectvehicles", "Add nearby vehicle models to the list", {"GET_ENTITY_MODEL", "GET_ENTITY_COORDS"},
               [this](Ctx& c, Feature&) { CollectVehicleModels(c); });
        { Feature& sf = Action(C::Spawn, "spawn.ped", "Spawn ped: listed model", {"GET_ENTITY_COORDS", "GET_ENTITY_FORWARD_VECTOR", "GET_ENTITY_HEADING"},
               [this](Ctx& c, Feature&) {
                   if (EstUn("IS_MODEL_A_VEHICLE", SelectedModel()))
                       return Notify(hnh::Dit("Ce modèle n'est pas un personnage, c'est un véhicule. Essaie plutôt « Un passant comme le plus proche ».",
                                              "This model is not a person, it is a vehicle. Try \"Someone like the nearest person\" instead."));
                   SpawnPed(c, SelectedModel());
               }); sf.scriptCall = true; sf.checked = kSpawnChecked; }
        { Feature& sf = Action(C::Spawn, "spawn.pedcopy", "Spawn ped: same model as nearest",
               {"GET_ENTITY_MODEL", "GET_ENTITY_COORDS", "GET_ENTITY_FORWARD_VECTOR", "GET_ENTITY_HEADING"},
               [this](Ctx& c, Feature&) {
                   auto v = Nearby(c, SHVI_ENTITY_PED, 100.0f, true);
                   if (!Vide(v, SHVI_ENTITY_PED, 100.0f)) SpawnPed(c, ModelOf(v.front()));
               }); sf.scriptCall = true; sf.checked = kSpawnChecked; }
        // Story characters ("persistent characters") have synchronous natives: no Task, so none of the async
        // spawn problems. Flow as in shipped scripts: handle by character hash, force the spawn, take the ped.
        // The names are the guide's (RDR2-style) and unverified: experimental through their confidence.
        Choice(C::Spawn, "spawn.character", "Story character", {"_CREATE_PERSISTENT_CHARACTER"}, kCharacters, [](Ctx&, Feature&) {});
        Action(C::Spawn, "spawn.charspawn", "Spawn that story character here",
               {"_CREATE_PERSISTENT_CHARACTER", "_FORCE_SPAWN_PERSCHAR", "_GET_PERSCHAR_PED_INDEX", "_IS_PERSISTENT_CHARACTER_VALID",
                "SET_ENTITY_COORDS", "GET_ENTITY_COORDS"},
               [this](Ctx& c, Feature&) {
                   std::uint32_t h = HashAt(kCharacters, Find("spawn.character")->i);
                   if (!h) return Notify(hnh::Dit("Choisis d'abord quelqu'un dans la liste.", "Pick someone in the list first."));
                   char b[220];
                   Ref pc = A::_CREATE_PERSISTENT_CHARACTER(h);
                   bool valid = Valid(pc) && A::_IS_PERSISTENT_CHARACTER_VALID(pc);
                   std::snprintf(b, sizeof(b), "trainer: character 0x%08X -> handle %llX:%llX, valid %d", h, (unsigned long long)pc.lo,
                                 (unsigned long long)pc.hi, valid ? 1 : 0);
                   Log(b);
                   if (!valid) {
                       Notify(hnh::Dit("Le jeu n'a pas ce personnage à cet endroit de l'histoire. Essaie quelqu'un d'autre.", "The game does not have this character at this point of the story. Try someone else."));
                       return;
                   }
                   Ref before = A::_GET_PERSCHAR_PED_INDEX(pc);
                   A::_FORCE_SPAWN_PERSCHAR(pc);
                   Ref ped = A::_GET_PERSCHAR_PED_INDEX(pc);
                   std::snprintf(b, sizeof(b), "trainer: character ped before the spawn %llX:%llX, after %llX:%llX", (unsigned long long)before.lo,
                                 (unsigned long long)before.hi, (unsigned long long)ped.lo, (unsigned long long)ped.hi);
                   Log(b);
                   lastCharacter_ = pc;
                   arrivee_ = {};
                   if (!Valid(ped)) {
                       arrivee_ = Arrivee{true, c.nowMs, c.nowMs};
                       Notify(hnh::Dit("Personnage : demandé, il arrive…", "Character: asked, on the way…"));
                       return;
                   }
                   Notify(hnh::Dit("Personnage : il est là, devant toi.", "Character: right there, in front of you."));
                   A::SET_ENTITY_COORDS(ped, Ahead(c), false, false, false, false, -1.0f);
                   lastSpawned_ = ped;
               });
        // A handle comes back only for characters whose definition is registered at that point of the game
        // (0x144FCD1C0); the others return zero. This lists which ones are, and whether they have a ped.
        Action(C::Spawn, "spawn.charlist", "Log which story characters are available",
               {"_CREATE_PERSISTENT_CHARACTER", "_GET_PERSCHAR_PED_INDEX", "_IS_PERSISTENT_CHARACTER_VALID"}, [this](Ctx&, Feature&) {
                   int ok = 0, n = 0;
                   for (const HashName& hn : kCharacters) {
                       ++n;
                       Ref pc = A::_CREATE_PERSISTENT_CHARACTER(hn.hash);
                       if (!Valid(pc)) continue;
                       ++ok;
                       Ref ped = A::_GET_PERSCHAR_PED_INDEX(pc);
                       char b[200];
                       std::snprintf(b, sizeof(b), "trainer: character %s (0x%08X): handle %llX:%llX valid %d, ped %s", hn.name, hn.hash,
                                     (unsigned long long)pc.lo, (unsigned long long)pc.hi, A::_IS_PERSISTENT_CHARACTER_VALID(pc) ? 1 : 0,
                                     Valid(ped) ? "exists" : "none");
                       Log(b);
                   }
                   char b[96];
                   std::snprintf(b, sizeof(b), "trainer: %d of %d story characters have a handle here", ok, n);
                   Log(b);
               });
        Action(C::Spawn, "spawn.charinfo", "Log the spawned character", {"_GET_PERSCHAR_PED_INDEX", "GET_ENTITY_COORDS", "GET_ENTITY_MODEL"},
               [this](Ctx& c, Feature&) {
                   char b[220];
                   Ref ped = Valid(lastCharacter_) ? A::_GET_PERSCHAR_PED_INDEX(lastCharacter_) : Ref{};
                   if (!Valid(ped)) { Log("trainer: character ped: none"); return SansPersonnage(); }
                   Vec3 q = A::GET_ENTITY_COORDS(ped, false), me = A::GET_ENTITY_COORDS(c.ped, false);
                   std::snprintf(b, sizeof(b), "trainer: character ped %llX:%llX model 0x%08X at %.1f %.1f %.1f, %.1f m from the player",
                                 (unsigned long long)ped.lo, (unsigned long long)ped.hi, A::GET_ENTITY_MODEL(ped), q.x, q.y, q.z,
                                 std::sqrt(Dist2(q, me)));
                   Log(b);
               });
        Action(C::Spawn, "spawn.charbring", "Bring the spawned character here", {"_GET_PERSCHAR_PED_INDEX", "SET_ENTITY_COORDS"},
               [this](Ctx& c, Feature&) {
                   Ref ped = Valid(lastCharacter_) ? A::_GET_PERSCHAR_PED_INDEX(lastCharacter_) : Ref{};
                   if (Valid(ped)) A::SET_ENTITY_COORDS(ped, Ahead(c), false, false, false, false, -1.0f);
                   else SansPersonnage();
               });
        Action(C::Spawn, "spawn.chardespawn", "Despawn the spawned character", {"_FORCE_DESPAWN_PERSCHAR"}, [this](Ctx&, Feature&) {
            arrivee_ = {};  // HNH : on ne l'attend plus
            if (Valid(lastCharacter_)) A::_FORCE_DESPAWN_PERSCHAR(lastCharacter_);
            else SansPersonnage();
        });
        { Feature& sf = Action(C::Spawn, "spawn.clone", "Spawn ped: same model as player", {"GET_ENTITY_MODEL", "GET_ENTITY_COORDS", "GET_ENTITY_FORWARD_VECTOR", "GET_ENTITY_HEADING"},
               [this](Ctx& c, Feature&) { SpawnPed(c, ModelOf(c.ped)); }); sf.scriptCall = true; sf.checked = kSpawnChecked; }
        { Feature& sf = Action(C::Spawn, "spawn.object", "Spawn object: listed model", {"GET_ENTITY_COORDS", "GET_ENTITY_FORWARD_VECTOR"},
               [this](Ctx& c, Feature&) {
                   if (EstUn("IS_MODEL_A_VEHICLE", SelectedModel()) || EstUn("IS_MODEL_A_PED", SelectedModel()))
                       return Notify(hnh::Dit("Ce modèle n'est pas un objet. Essaie plutôt « Un objet comme le plus proche ».", "This model is not an object. Try \"An object like the nearest one\" instead."));
                   SpawnObject(c, SelectedModel());
               }); sf.scriptCall = true; sf.checked = kSpawnChecked; }
        { Feature& sf = Action(C::Spawn, "spawn.objectcopy", "Spawn object: same model as nearest", {"GET_ENTITY_MODEL", "GET_ENTITY_COORDS", "GET_ENTITY_FORWARD_VECTOR"},
               [this](Ctx& c, Feature&) {
                   auto v = Nearby(c, SHVI_ENTITY_OBJECT, 60.0f, true);
                   if (!Vide(v, SHVI_ENTITY_OBJECT, 60.0f)) SpawnObject(c, ModelOf(v.front()));
               }); sf.scriptCall = true; sf.checked = kSpawnChecked; }
        {
            Feature& df = Action(C::Spawn, "spawn.deletepeds", "Delete nearby peds", {"DELETE_PED", "SET_ENTITY_AS_MISSION_ENTITY", "GET_ENTITY_COORDS"}, [this](Ctx& c, Feature&) {
                for (Ref p : Nearby(c, SHVI_ENTITY_PED, Find("world.radius")->f, true)) {
                    A::SET_ENTITY_AS_MISSION_ENTITY(p, true, true);
                    A::DELETE_PED(shvi_p2u(&p));
                }
            });
            df.guess = true;
            df.blocked = "the same calls as world.deletepeds, which crashed the game (run 56)";  // HNH
        }
        Action(C::Spawn, "spawn.deletevehicles", "Delete nearby vehicles", {"DELETE_VEHICLE", "SET_ENTITY_AS_MISSION_ENTITY", "GET_ENTITY_COORDS"}, [this](Ctx& c, Feature&) {
            for (Ref v : Nearby(c, SHVI_ENTITY_VEHICLE, Find("world.radius")->f, true)) {
                A::SET_ENTITY_AS_MISSION_ENTITY(v, true, true);
                A::DELETE_VEHICLE(shvi_p2u(&v));
            }
        }).blocked = "the same calls as world.deletevehicles, which deleted nothing (run 56)";  // HNH

        // ============================================================ TELEPORT
        Action(C::Teleport, "tp.waypoint", "To map waypoint", {"IS_WAYPOINT_ACTIVE", "_GET_WAYPOINT_COORDS", "SET_ENTITY_COORDS", "GET_ENTITY_COORDS"},
               [this](Ctx& c, Feature&) {
                   if (!A::IS_WAYPOINT_ACTIVE()) { Notify(hnh::Dit("Mets d'abord un point sur la carte du jeu.", "Set a point on the game's map first.")); return; }
                   Vec3 w = A::_GET_WAYPOINT_COORDS();
                   // HNH : le jeu peut dire « un point est pose » et rendre (0, 0) (lu : 0x1422ADAB0).
                   if (w.x == 0.0f && w.y == 0.0f) { Notify(hnh::Dit("Mets d'abord un point sur la carte du jeu.", "Set a point on the game's map first.")); return; }
                   Vec3 me = A::GET_ENTITY_COORDS(c.Target(), true);
                   const Vec3 to = V(w.x, w.y, w.z != 0.0f ? w.z : me.z);
                   MoveTo(c, to);
                   SeekGround(c, to);
               });
        Action(C::Teleport, "tp.clearwaypoint", "Remove map waypoint", {"SET_WAYPOINT_OFF"}, [](Ctx&, Feature&) { A::SET_WAYPOINT_OFF(); });
        Float(C::Teleport, "tp.step", "Step (m)", {}, 5.0f, 1.0f, 500.0f, 1.0f, [](Ctx&, Feature&) {});
        Action(C::Teleport, "tp.forward", "Step forward", {"GET_ENTITY_FORWARD_VECTOR", "GET_ENTITY_COORDS", "SET_ENTITY_COORDS_NO_OFFSET"},
               [this](Ctx& c, Feature&) {
                   float d = Find("tp.step")->f;
                   MoveExact(c, Add(A::GET_ENTITY_COORDS(c.Target(), true), Mul(A::GET_ENTITY_FORWARD_VECTOR(c.Target()), d)));
               });
        Action(C::Teleport, "tp.up", "Step up", {"GET_ENTITY_COORDS", "SET_ENTITY_COORDS_NO_OFFSET"}, [this](Ctx& c, Feature&) {
            MoveExact(c, Add(A::GET_ENTITY_COORDS(c.Target(), true), V(0, 0, Find("tp.step")->f)));
        });
        Action(C::Teleport, "tp.down", "Step down", {"GET_ENTITY_COORDS", "SET_ENTITY_COORDS_NO_OFFSET"}, [this](Ctx& c, Feature&) {
            MoveExact(c, Add(A::GET_ENTITY_COORDS(c.Target(), true), V(0, 0, -Find("tp.step")->f)));
        });
        Int(C::Teleport, "tp.slot", "Slot", {}, 1, 1, kSlots, 1, [](Ctx&, Feature&) {});
        Action(C::Teleport, "tp.save", "Save position to slot", {"GET_ENTITY_COORDS", "GET_ENTITY_HEADING"}, [this](Ctx& c, Feature&) {
            Slot& s = slots_[Find("tp.slot")->i - 1];
            s.pos = A::GET_ENTITY_COORDS(c.Target(), true);
            if (c.inVehicle) s.pos.z += 0.5f;  // HNH : le milieu d'une voiture est plus bas que celui d'un homme ; repris a pied, il aurait les pieds dans le sol
            s.heading = A::GET_ENTITY_HEADING(c.Target());
            s.used = true;
            SaveSlots();
        });
        Action(C::Teleport, "tp.load", "Go to slot", {"SET_ENTITY_COORDS_NO_OFFSET", "SET_ENTITY_HEADING"}, [this](Ctx& c, Feature&) {
            const Slot& s = slots_[Find("tp.slot")->i - 1];
            if (!s.used) { Notify(hnh::Dit("Cet endroit est libre : garde d'abord ta position.", "This place is empty: save your position first.")); return; }
            MoveExact(c, s.pos);
            A::SET_ENTITY_HEADING(c.Target(), s.heading);
        });
        Float(C::Teleport, "tp.x", "X", {}, 0.0f, -20000.0f, 20000.0f, 10.0f, [](Ctx&, Feature&) {});
        Float(C::Teleport, "tp.y", "Y", {}, 0.0f, -20000.0f, 20000.0f, 10.0f, [](Ctx&, Feature&) {});
        Float(C::Teleport, "tp.z", "Z", {}, 50.0f, -500.0f, 5000.0f, 5.0f, [](Ctx&, Feature&) {});
        Action(C::Teleport, "tp.go", "Go to X Y Z", {"SET_ENTITY_COORDS"}, [this](Ctx& c, Feature&) {
            MoveTo(c, V(Find("tp.x")->f, Find("tp.y")->f, Find("tp.z")->f));
        });
        Action(C::Teleport, "tp.fill", "Copy current position to X Y Z", {"GET_ENTITY_COORDS"}, [this](Ctx& c, Feature&) {
            Vec3 p = A::GET_ENTITY_COORDS(c.Target(), true);
            Find("tp.x")->f = p.x; Find("tp.y")->f = p.y; Find("tp.z")->f = p.z;
        });
        Action(C::Teleport, "tp.streamed", "Go to X Y Z (engine teleport, loads the area)", {"START_PLAYER_TELEPORT", "GET_PLAYER_INDEX", "GET_ENTITY_HEADING"},
               [this](Ctx& c, Feature&) {
                   A::START_PLAYER_TELEPORT(A::GET_PLAYER_INDEX(), V(Find("tp.x")->f, Find("tp.y")->f, Find("tp.z")->f),
                                            A::GET_ENTITY_HEADING(c.ped), false, false, false, false, false, false);
               }).guess = true;  // six flags, their meaning is not known; all false
        Action(C::Teleport, "tp.streamedstop", "Cancel engine teleport", {"STOP_PLAYER_TELEPORT"}, [](Ctx&, Feature&) { A::STOP_PLAYER_TELEPORT(); });
        Reads(Float(C::Teleport, "tp.heading", "Heading (degrees)", {"SET_ENTITY_HEADING"}, 0.0f, 0.0f, 359.0f, 15.0f,
              [](Ctx& c, Feature& f) { A::SET_ENTITY_HEADING(c.Target(), f.f * kDegToRad); }),
              {"GET_ENTITY_HEADING"}, [](Ctx& c, Feature& f) { f.f = std::clamp(A::GET_ENTITY_HEADING(c.Target()) * kRadToDeg, f.fmin, f.fmax); });  // radians on both sides: the getter is atan2 folded into [0, 2pi) (0x142084FA0), the setter wraps with pi and 2pi (0x143C27550)
        Toggle(C::Teleport, "tp.noclip", "No-clip (walk direction, frozen)", {"FREEZE_ENTITY_POSITION", "SET_ENTITY_COORDS_NO_OFFSET", "GET_ENTITY_COORDS", "GET_GAMEPLAY_CAM_ROT"},
               Hold::Frame, [this](Ctx& c, Feature& f) {
                   Ref t = c.Target();
                   if (Valid(flying_) && !Same(flying_, t)) A::FREEZE_ENTITY_POSITION(flying_, false);  // monte ou descendu en route
                   flying_ = f.on ? t : Ref{};
                   A::FREEZE_ENTITY_POSITION(t, f.on);
                   if (!f.on || (flight_.ahead == 0.0f && flight_.side == 0.0f && flight_.up == 0.0f)) return;
                   // HNH : la ou regarde la camera. Des radians, x pour lever les yeux et z pour tourner (lu dans le code : 0x3CE1FF0
                   // puis 0x1B4F1D0, ordre 2) ; l'original lisait des degres et allait toujours a peu pres au nord.
                   const Vec3 rot = A::GET_GAMEPLAY_CAM_ROT(2);
                   const Vec3 ahead = V(-std::sin(rot.z) * std::cos(rot.x), std::cos(rot.z) * std::cos(rot.x), std::sin(rot.x));
                   const Vec3 right = V(std::cos(rot.z), std::sin(rot.z), 0.0f);
                   const float way = Find("tp.noclipspeed")->f * (flight_.fast ? 4.0f : 1.0f) * std::min(c.dt, 0.1f);
                   const Vec3 move = Add(Add(Mul(ahead, flight_.ahead), Mul(right, flight_.side)), V(0, 0, flight_.up));
                   if (std::isfinite(move.x) && std::isfinite(move.y) && std::isfinite(move.z)) MoveExact(c, Add(A::GET_ENTITY_COORDS(t, true), Mul(move, way)));
               })
            .guess = true;  // jamais essaye en jeu
        Float(C::Teleport, "tp.noclipspeed", "No-clip speed (m/s)", {}, 20.0f, 2.5f, 200.0f, 2.5f, [](Ctx&, Feature&) {});

        // ============================================================ TIME
        Reads(Int(C::Time, "time.hour", "Hour", {"SET_CLOCK_TIME", "GET_CLOCK_MINUTES"}, 12, 0, 23, 1,
                  [](Ctx&, Feature& f) { A::SET_CLOCK_TIME(f.i, A::GET_CLOCK_MINUTES(), 0, false); }),
              {"GET_CLOCK_HOURS"}, [](Ctx&, Feature& f) { f.i = std::clamp(A::GET_CLOCK_HOURS(), f.imin, f.imax); });
        Reads(Int(C::Time, "time.minute", "Minute", {"SET_CLOCK_TIME", "GET_CLOCK_HOURS"}, 0, 0, 59, 5,
                  [](Ctx&, Feature& f) { A::SET_CLOCK_TIME(A::GET_CLOCK_HOURS(), f.i, 0, false); }),
              {"GET_CLOCK_MINUTES"}, [](Ctx&, Feature& f) { f.i = std::clamp(A::GET_CLOCK_MINUTES(), f.imin, f.imax); });
        // HNH : combien dure une minute du jeu. Les deux fonctions partagent la meme case (0x7F028E4, lu dans le code).
        Float(C::Time, "time.clockspeed", "Clock speed (times)", {"GET_MILLISECONDS_PER_GAME_MINUTE", "_SET_MILLISECONDS_PER_GAME_MINUTE"},
              1.0f, 0.5f, 60.0f, 0.5f, [this](Ctx&, Feature& f) {
                  if (minuteMs_ <= 0) minuteMs_ = A::GET_MILLISECONDS_PER_GAME_MINUTE();  // la vraie, lue avant d'y toucher
                  if (minuteMs_ <= 0) {
                      Notify(hnh::Dit("Le jeu n'a pas donné la durée d'une minute. Réessaie dans un instant.", "The game did not give the length of a minute. Try again in a moment."));
                      return;
                  }
                  A::_SET_MILLISECONDS_PER_GAME_MINUTE(std::clamp(static_cast<int>(static_cast<float>(minuteMs_) / std::max(f.f, 0.1f) + 0.5f), 20, 600000));
              }).fresh = true;
        Action(C::Time, "time.plus1", "Forward one hour", {"ADD_TO_CLOCK_TIME"}, [](Ctx&, Feature&) { A::ADD_TO_CLOCK_TIME(1, 0, 0); });
        Action(C::Time, "time.minus1", "Back one hour", {"SET_CLOCK_TIME", "GET_CLOCK_HOURS", "GET_CLOCK_MINUTES"}, [](Ctx&, Feature&) {
            A::SET_CLOCK_TIME((A::GET_CLOCK_HOURS() + 23) % 24, A::GET_CLOCK_MINUTES(), 0, false);
        });
        ChoiceList(C::Time, "time.preset", "Preset", {"SET_CLOCK_TIME"}, {"Dawn 06:00", "Morning 09:00", "Noon 12:00", "Afternoon 16:00", "Dusk 19:30", "Midnight 00:00"},
                   [](Ctx&, Feature& f) {
                       static const int hm[][2] = {{6, 0}, {9, 0}, {12, 0}, {16, 0}, {19, 30}, {0, 0}};
                       A::SET_CLOCK_TIME(hm[f.i][0], hm[f.i][1], 0, false);
                   });
        Toggle(C::Time, "time.pause", "Freeze clock", {"PAUSE_CLOCK"}, Hold::Interval,
               [](Ctx&, Feature& f) { A::PAUSE_CLOCK(f.on, false); });
        Float(C::Time, "time.scale", "Game speed", {"SET_TIME_SCALE"}, 1.0f, 0.05f, 1.0f, 0.05f,
              [](Ctx&, Feature& f) { A::SET_TIME_SCALE(f.f); });
        Toggle(C::Time, "time.holdscale", "Hold game speed", {"SET_TIME_SCALE"}, Hold::Frame, [this](Ctx&, Feature& f) {
            A::SET_TIME_SCALE(f.on ? Find("time.scale")->f : 1.0f);
        });
        Toggle(C::Time, "time.sync", "Follow system clock", {"SET_CLOCK_TIME"}, Hold::Interval, [](Ctx&, Feature& f) {
            if (!f.on) return;
            std::time_t t = std::time(nullptr);
            std::tm lt{};
#if defined(_WIN32)
            localtime_s(&lt, &t);
#else
            localtime_r(&t, &lt);
#endif
            A::SET_CLOCK_TIME(lt.tm_hour, lt.tm_min, lt.tm_sec, false);
        });

        // ============================================================ WEATHER
        // HNH : la liste de l'equipe meteo (hnh_meteo.hpp), avec des noms clairs. Un temps choisi reste jusqu'a ce qu'on le rende.
        std::vector<std::string> skies;
        for (const hnh::Temps& t : hnh::kTemps) skies.emplace_back(t.en);
        ChoiceList(C::Weather, "weather.type", "Weather", {"SET_WEATHER_TYPE"}, skies, [this](Ctx&, Feature& f) { SetWeather(f.i); })
            .checked = "2026-11-26: each type gives its own weather read-back (SUNNY 0x57F53C65, OVERCAST 0x5EBC0DF0, FOG 0x9033FF87)";
        // The getter reports a different hash than the one set (above): it names the weather the game resolves to.
        Toggle(C::Weather, "weather.smooth", "Change the weather gently", {"SET_WEATHER_TYPE"}, Hold::None, [](Ctx&, Feature&) {}).fresh = true;
        Toggle(C::Weather, "weather.hold", "Hold selected weather", {"SET_WEATHER_TYPE"}, Hold::Interval, [this](Ctx&, Feature& f) {
            const hnh::Temps* t = hnh::TempsAt(Find("weather.type")->i);
            if (!t) return;
            if (f.on != heldWeather_) {  // appele sans arret : une seule ligne
                heldWeather_ = f.on;
                LogWeather(f.on ? "redemande sans arret" : "n'est plus redemande", *t, "");
            }
            if (!f.on) return;
            weatherTaken_ = true;
            A::SET_WEATHER_TYPE(t->cle, true, true, false, 0.0f, false, true);
        }).checked = "2026-11-26: same call as Weather, re-applied";
        // SET_RANDOM_WEATHER_TYPE est efface par le jeu a l'image suivante (lu) : le hasard se fait ici, parmi les temps surs.
        Action(C::Weather, "weather.random", "Random weather", {"SET_WEATHER_TYPE"}, [this](Ctx& c, Feature&) {
            Feature* list = Find("weather.type");
            std::vector<int> sure;
            for (int k = 0; const hnh::Temps* t = hnh::TempsAt(k); ++k)
                if (t->sur && k != list->i) sure.push_back(k);
            chance_ = (chance_ ^ c.nowMs) * 1664525u + 1013904223u;
            list->i = sure[(chance_ >> 8) % sure.size()];
            list->lastApply = c.nowMs;
            SetWeather(list->i);
            const hnh::Temps* t = hnh::TempsAt(list->i);
            Notify(hnh::Dit("Météo : ", "Weather: ") + std::string(hnh::Dit(t->fr, t->en)) + ".");
        });
        Toggle(C::Weather, "weather.freeze", "Freeze the sky", {"_SET_WEATHER_TYPE_FROZEN"}, Hold::None, [this](Ctx&, Feature& f) {
            Log(f.on ? "trainer: meteo : figee" : "trainer: meteo : plus figee");
            if (f.on) weatherTaken_ = true;
            A::_SET_WEATHER_TYPE_FROZEN(f.on);
        }).fresh = true;
        Action(C::Weather, "weather.clear", "Clear weather override", {"CLEAR_OVERRIDE_WEATHER", "CLEAR_WEATHER_TYPE_PERSIST"}, [this](Ctx&, Feature&) {
            for (const char* id : {"weather.hold", "weather.freeze"}) Find(id)->on = false;  // sinon ils reprendraient la main
            for (const char* id : {"weather.rain", "weather.wind", "weather.winddir"})
                if (Feature* f = Find(id); f->change) Rendre(*f);
            askedWeather_ = 0;
            weatherTaken_ = heldWeather_ = false;
            Log("trainer: meteo : rendue au jeu");
            if (exists_("_SET_WEATHER_TYPE_FROZEN")) A::_SET_WEATHER_TYPE_FROZEN(false);
            A::CLEAR_OVERRIDE_WEATHER();
            A::CLEAR_WEATHER_TYPE_PERSIST();
        });
        Float(C::Weather, "weather.rain", "Rain level", {"SET_RAIN"}, 0.0f, 0.0f, 1.0f, 0.1f, [](Ctx&, Feature& f) { A::SET_RAIN(f.f); }).guess = true;  // no readable effect in game: GET_RAIN_LEVEL stayed 0 for 36 s (runs 33, 52)
        Float(C::Weather, "weather.wind", "Wind speed", {"SET_WIND_SPEED"}, 0.0f, 0.0f, 12.0f, 0.5f, [](Ctx&, Feature& f) { A::SET_WIND_SPEED(f.f); }).guess = true;  // no readable effect in game: GET_WIND_SPEED kept its own slow drift (runs 33, 52)
        Float(C::Weather, "weather.winddir", "Wind direction", {"SET_WIND_DIRECTION"}, 0.0f, 0.0f, 6.28f, 0.2f, [](Ctx&, Feature& f) { A::SET_WIND_DIRECTION(f.f); });

        // ============================================================ WORLD
        Float(C::World, "world.traffic", "Traffic density", {}, 1.0f, 0.0f, 3.0f, 0.1f, [](Ctx&, Feature&) {});
        Toggle(C::World, "world.holdtraffic", "Apply traffic density",
               {"SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", "SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", "SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME",
                "_0x5500241FDEFFE663", "_0xC4AD19D8F7614287"},
               Hold::Frame, [this](Ctx&, Feature& f) {
                   // HNH : le jeu coupe le resultat a un plafond (0x513F300, 0x4F566A0), normalement 1 : la premiere fonction le leve, la
                   // seconde le remet a 1. Sans elles, « 2 » et « 3 » ne donnaient pas plus de voitures.
                   if (!f.on) { shvi::nativedb::_UNNAMED::_0xC4AD19D8F7614287(); return; }
                   float d = Find("world.traffic")->f;
                   shvi::nativedb::VEHICLE::_0x5500241FDEFFE663(std::max(1.0f, d));
                   A::SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME(d);
                   A::SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME(d);
                   A::SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME(d);
               });
        Float(C::World, "world.peds", "Pedestrian density", {}, 1.0f, 0.0f, 3.0f, 0.1f, [](Ctx&, Feature&) {});
        Toggle(C::World, "world.holdpeds", "Apply pedestrian density",
               {"SET_PED_DENSITY_MULTIPLIER_THIS_FRAME", "SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME"}, Hold::Frame,
               [this](Ctx&, Feature& f) {
                   if (!f.on) return;
                   float d = Find("world.peds")->f;
                   A::SET_PED_DENSITY_MULTIPLIER_THIS_FRAME(d);
                   A::SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME(d);
               });
        Toggle(C::World, "world.flee", "Everyone flees from player", {"SET_ALL_RANDOM_PEDS_FLEE_THIS_FRAME"}, Hold::Frame,
               [](Ctx& c, Feature& f) {
                   if (f.on) A::SET_ALL_RANDOM_PEDS_FLEE_THIS_FRAME(c.ped);
               });
        Toggle(C::World, "world.holdambient", "Apply pedestrian density to ambient peds too", {"_SET_AMBIENT_PED_DENSITY_MULTIPLIER_THIS_FRAME"}, Hold::Frame,
               [this](Ctx&, Feature& f) {
                   if (f.on) A::_SET_AMBIENT_PED_DENSITY_MULTIPLIER_THIS_FRAME(Find("world.peds")->f);
               });
        Float(C::World, "world.radius", "Radius (m)", {}, 30.0f, 5.0f, 300.0f, 5.0f, [](Ctx&, Feature&) {});
        Action(C::World, "world.cleararea", "Clear area", {"CLEAR_AREA", "GET_ENTITY_COORDS"}, [this](Ctx& c, Feature&) {
            // The last argument is a bit mask of what to clear (0x145A9A300 hands it to the query): 0 clears nothing
            // (runs 33, 52). 0x0B5C0583 is the mask shipped scripts pass most often (44 of 150 literal call sites).
            A::CLEAR_AREA(A::GET_ENTITY_COORDS(c.ped, true), Find("world.radius")->f, 0x0B5C0583);
        });  // confirmed in game with this mask (run 54: 4 vehicles within 80 m -> 0); what each bit clears is not known
        Action(C::World, "world.killpeds", "Kill nearby pedestrians", {"SET_ENTITY_HEALTH", "GET_ENTITY_COORDS"}, [this, none](Ctx& c, Feature&) {
            for (const Ref& p : Autour(c, SHVI_ENTITY_PED, true)) A::SET_ENTITY_HEALTH(p, 0, none, false, false);
        });
        // Deleting takes the address of a 16-byte reference and clears it (0x144AB70F0). The player's own
        // vehicle was not removed in run 55; these work on the entities around the player instead.
        Action(C::World, "world.deletevehicles", "Delete nearby vehicles", {"DELETE_VEHICLE", "SET_ENTITY_AS_MISSION_ENTITY", "GET_ENTITY_COORDS"},
               [this](Ctx& c, Feature&) {
                   int n = 0;
                   for (Ref v : Nearby(c, SHVI_ENTITY_VEHICLE, Find("world.radius")->f, true)) {
                       A::SET_ENTITY_AS_MISSION_ENTITY(v, true, true);
                       A::DELETE_VEHICLE(shvi_p2u(&v));
                       ++n;
                   }
                   char b[80];
                   std::snprintf(b, sizeof(b), "trainer: asked to delete %d vehicles", n);
                   Log(b);
               }).blocked = "deleted nothing (run 56: 4 asked, 4 still there): the game only deletes what the calling script owns";  // HNH : 0x1D291E0
        { Feature& df = Action(C::World, "world.deletepeds", "Delete nearby pedestrians", {"DELETE_PED", "SET_ENTITY_AS_MISSION_ENTITY", "GET_ENTITY_COORDS"},
               [this](Ctx& c, Feature&) {
                   int n = 0;
                   for (Ref p : Nearby(c, SHVI_ENTITY_PED, Find("world.radius")->f, true)) {
                       A::SET_ENTITY_AS_MISSION_ENTITY(p, true, true);
                       A::DELETE_PED(shvi_p2u(&p));
                       ++n;
                   }
                   char b[80];
                   std::snprintf(b, sizeof(b), "trainer: asked to delete %d pedestrians", n);
                   Log(b);
               });
          df.blocked = "faulted 56 times on 92 pedestrians and then crashed the game (run 56)"; }
        Action(C::World, "world.freezepeds", "Stop nearby pedestrians", {"CLEAR_PED_TASKS_IMMEDIATELY", "GET_ENTITY_COORDS"}, [this](Ctx& c, Feature&) {
            for (const Ref& p : Autour(c, SHVI_ENTITY_PED, true)) A::CLEAR_PED_TASKS_IMMEDIATELY(p, false, false);
        });
        Action(C::World, "world.explodevehicles", "Explode nearby vehicles", {"EXPLODE_VEHICLE", "GET_ENTITY_COORDS"}, [this, none](Ctx& c, Feature&) {
            for (const Ref& v : Autour(c, SHVI_ENTITY_VEHICLE, true)) A::EXPLODE_VEHICLE(v, true, false, none);
        });
        Action(C::World, "world.repairvehicles", "Repair nearby vehicles", {"SET_VEHICLE_FIXED", "GET_ENTITY_COORDS"}, [this](Ctx& c, Feature&) {
            for (const Ref& v : Autour(c, SHVI_ENTITY_VEHICLE, false)) A::SET_VEHICLE_FIXED(v);
        });
        Action(C::World, "world.launchvehicles", "Launch nearby vehicles", {"SET_ENTITY_VELOCITY", "GET_ENTITY_COORDS"}, [this](Ctx& c, Feature&) {
            for (const Ref& v : Autour(c, SHVI_ENTITY_VEHICLE, true)) A::SET_ENTITY_VELOCITY(v, V(0, 0, 25.0f));
        });
        Int(C::World, "world.explosiontype", "Explosion type", {}, 0, 0, 80, 1, [](Ctx&, Feature&) {});
        Action(C::World, "world.explosion", "Explosion ahead", {"ADD_EXPLOSION", "GET_ENTITY_COORDS", "GET_ENTITY_FORWARD_VECTOR"},
               [this](Ctx& c, Feature&) {
                   Vec3 p = Add(A::GET_ENTITY_COORDS(c.ped, true), Mul(A::GET_ENTITY_FORWARD_VECTOR(c.ped), 12.0f));
                   A::ADD_EXPLOSION(p, Find("world.explosiontype")->i, 1.0f, true, false, 1.0f);
               });
        ChoiceList(C::World, "world.gravity", "Gravity level", {"SET_GRAVITY_LEVEL"}, {"Normal", "Low", "Very low", "None"},
                   [](Ctx&, Feature& f) { A::SET_GRAVITY_LEVEL(f.i); })
            .blocked = "the game stores this setting (0x98F8044) and never reads it";  // HNH
        Toggle(C::World, "world.pause", "Pause game", {"SET_GAME_PAUSED"}, Hold::None, [](Ctx&, Feature& f) { A::SET_GAME_PAUSED(f.on); });

        Action(C::World, "world.stopfires", "Put out fires nearby", {"STOP_FIRE_IN_RANGE", "GET_ENTITY_COORDS"}, [this](Ctx& c, Feature&) {
            A::STOP_FIRE_IN_RANGE(A::GET_ENTITY_COORDS(c.ped, true), Find("world.radius")->f);
        });
        Toggle(C::World, "world.nocops", "No random police", {"SET_CREATE_RANDOM_COPS"}, Hold::Interval,
               [](Ctx&, Feature& f) { A::SET_CREATE_RANDOM_COPS(!f.on); });
        Toggle(C::World, "world.notrains", "No random trains", {"SET_RANDOM_TRAINS"}, Hold::Interval,
               [](Ctx&, Feature& f) { A::SET_RANDOM_TRAINS(!f.on); });
        Toggle(C::World, "world.noboats", "No random boats", {"SET_RANDOM_BOATS"}, Hold::Interval,
               [](Ctx&, Feature& f) { A::SET_RANDOM_BOATS(!f.on); });

        // ============================================================ MISC
        // HNH : SET_GAMEPLAY_CAM_SHAKE_AMPLITUDE (0x3CD74B0) ne regle qu'une secousse deja en cours. Il faut la demarrer ; hand_shake est
        // celle que 49 scripts du jeu demandent, dans la meme table (0x6D43058).
        Float(C::Misc, "misc.camshake", "Camera shake", {"SHAKE_GAMEPLAY_CAM", "STOP_GAMEPLAY_CAM_SHAKING"}, 0.0f, 0.0f, 5.0f, 0.25f,
              [](Ctx&, Feature& f) {
                  A::STOP_GAMEPLAY_CAM_SHAKING(true);
                  if (f.f > 0.0f) A::SHAKE_GAMEPLAY_CAM(static_cast<std::int32_t>(HashName32("hand_shake")), f.f);
              }).fresh = true;
        Action(C::Misc, "misc.stopshake", "Stop camera shake", {"STOP_GAMEPLAY_CAM_SHAKING"},
               [this](Ctx&, Feature&) {
                   A::STOP_GAMEPLAY_CAM_SHAKING(true);
                   Find("misc.camshake")->f = 0.0f;
               });
        Action(C::Misc, "misc.clearfx", "Clear screen effects", {"ANIMPOSTFX_STOP_ALL", "CLEAR_TIMECYCLE_MODIFIER"}, [](Ctx&, Feature&) {
            A::ANIMPOSTFX_STOP_ALL();
            A::CLEAR_TIMECYCLE_MODIFIER();
        });
        Float(C::Misc, "misc.tcstrength", "Colour filter strength", {"SET_TIMECYCLE_MODIFIER_STRENGTH"}, 1.0f, 0.0f, 2.0f, 0.1f,
              [](Ctx&, Feature& f) { A::SET_TIMECYCLE_MODIFIER_STRENGTH(f.f); });
        Action(C::Misc, "misc.radionext", "Skip the radio forward", {"SKIP_RADIO_FORWARD"}, [](Ctx&, Feature&) { A::SKIP_RADIO_FORWARD(); });
        Action(C::Misc, "misc.logpos", "Log position", {"GET_ENTITY_COORDS", "GET_ENTITY_HEADING"}, [](Ctx& c, Feature&) {
            Vec3 p = A::GET_ENTITY_COORDS(c.Target(), true);
            char b[128];
            std::snprintf(b, sizeof(b), "trainer: position %.3f, %.3f, %.3f heading %.1f deg", p.x, p.y, p.z, A::GET_ENTITY_HEADING(c.Target()) * kRadToDeg);
            Log(b);
        });
        Action(C::Misc, "misc.logmodel", "Log model of player and vehicle", {"GET_ENTITY_MODEL"}, [](Ctx& c, Feature&) {
            char b[128];
            std::snprintf(b, sizeof(b), "trainer: ped model 0x%llX, vehicle model 0x%llX (64-bit keys: use these in trainer_models.txt)",
                          static_cast<unsigned long long>(ModelOf(c.ped)), static_cast<unsigned long long>(c.inVehicle ? ModelOf(c.veh) : 0));
            Log(b);
        });
        Action(C::Misc, "misc.character", "Log current character", {"VI_GET_PLAYER_CHARACTER_HASH", "GET_PLAYER_INDEX"}, [](Ctx&, Feature&) {
            std::uint32_t h = static_cast<std::uint32_t>(A::VI_GET_PLAYER_CHARACTER_HASH(A::GET_PLAYER_INDEX()));
            const char* who = h == HashName32("jason") ? "jason" : h == HashName32("lucia") ? "lucia" : "other";
            char b[96];
            std::snprintf(b, sizeof(b), "trainer: playing as %s (0x%08X)", who, h);
            Log(b);
        });
        // Read-only: logs what the getters return, each only if its native is bound. For checking names in a run.
        Action(C::Misc, "misc.probe", "Log a read-only probe of the player", {"GET_ENTITY_COORDS"}, [this](Ctx& c, Feature&) {
            auto has = [this](const char* n) { return exists_(n); };
            char b[256];
            Vec3 p = A::GET_ENTITY_COORDS(c.ped, true);
            std::snprintf(b, sizeof(b), "trainer: probe pos %.2f %.2f %.2f", p.x, p.y, p.z);
            Log(b);
            if (has("GET_ENTITY_HEALTH") && has("GET_ENTITY_MAX_HEALTH")) {
                std::snprintf(b, sizeof(b), "trainer: probe health %d / %d", A::GET_ENTITY_HEALTH(c.ped), A::GET_ENTITY_MAX_HEALTH(c.ped, false));
                Log(b);
            }
            if (has("VI_GET_SECONDARY_PLAYER_PED")) {
                Ref o = A::VI_GET_SECONDARY_PLAYER_PED();
                if (!Valid(o)) Log("trainer: probe second character: none");
                else {
                    Vec3 q = A::GET_ENTITY_COORDS(o, false);
                    std::snprintf(b, sizeof(b), "trainer: probe second character: %s the player ped, model 0x%08X, at %.1f %.1f %.1f",
                                  (o.lo == c.ped.lo && o.hi == c.ped.hi) ? "IS" : "is NOT", has("GET_ENTITY_MODEL") ? A::GET_ENTITY_MODEL(o) : 0, q.x, q.y, q.z);
                    Log(b);
                }
            }
            if (has("VI_GET_PLAYER_SPECIAL_ABILITY_AMOUNT") && has("IS_SPECIAL_ABILITY_ACTIVE") && has("IS_SPECIAL_ABILITY_ENABLED")) {
                std::snprintf(b, sizeof(b), "trainer: probe ability 0: amount %.3f enabled %d active %d | ability 1: amount %.3f enabled %d active %d",
                              A::VI_GET_PLAYER_SPECIAL_ABILITY_AMOUNT(c.ped, 0), A::IS_SPECIAL_ABILITY_ENABLED(c.ped, 0) ? 1 : 0,
                              A::IS_SPECIAL_ABILITY_ACTIVE(c.ped, 0) ? 1 : 0, A::VI_GET_PLAYER_SPECIAL_ABILITY_AMOUNT(c.ped, 1),
                              A::IS_SPECIAL_ABILITY_ENABLED(c.ped, 1) ? 1 : 0, A::IS_SPECIAL_ABILITY_ACTIVE(c.ped, 1) ? 1 : 0);
                Log(b);
            }
            if (has("VI_GET_PLAYER_CHARACTER_HASH")) {
                std::snprintf(b, sizeof(b), "trainer: probe player character 0x%08X, player model 0x%08X", A::VI_GET_PLAYER_CHARACTER_HASH(0),
                              has("GET_ENTITY_MODEL") ? A::GET_ENTITY_MODEL(c.ped) : 0);
                Log(b);
            }
            if (has("GET_PLAYER_WANTED_LEVEL")) {
                std::snprintf(b, sizeof(b), "trainer: probe wanted level %d", A::GET_PLAYER_WANTED_LEVEL(c.ped));
                Log(b);
            }
            if (has("GET_CLOCK_HOURS") && has("GET_CLOCK_MINUTES")) {
                std::snprintf(b, sizeof(b), "trainer: probe clock %02d:%02d", A::GET_CLOCK_HOURS(), A::GET_CLOCK_MINUTES());
                Log(b);
            }
            if (has("GET_ENTITY_HEADING") && has("GET_ENTITY_SPEED")) {
                float hd = A::GET_ENTITY_HEADING(c.ped);
                std::snprintf(b, sizeof(b), "trainer: probe heading %.3f rad (%.1f deg) speed %.2f", hd, hd * kRadToDeg, A::GET_ENTITY_SPEED(c.ped));
                Log(b);
            }
            if (has("GET_ENTITY_FORWARD_VECTOR")) {
                Vec3 f = A::GET_ENTITY_FORWARD_VECTOR(c.ped);
                std::snprintf(b, sizeof(b), "trainer: probe forward %.3f %.3f %.3f (length %.3f)", f.x, f.y, f.z, std::sqrt(f.x * f.x + f.y * f.y + f.z * f.z));
                Log(b);
            }
            if (has("GET_ENTITY_MODEL")) {
                std::snprintf(b, sizeof(b), "trainer: probe ped model 0x%08X", A::GET_ENTITY_MODEL(c.ped));
                Log(b);
            }
            if (has("GET_PLAYER_INDEX")) {
                int idx = A::GET_PLAYER_INDEX();
                std::snprintf(b, sizeof(b), "trainer: probe player index %d", idx);
                Log(b);
                if (has("VI_GET_PLAYER_CHARACTER_HASH")) {
                    std::uint32_t h = static_cast<std::uint32_t>(A::VI_GET_PLAYER_CHARACTER_HASH(idx));
                    std::snprintf(b, sizeof(b), "trainer: probe character 0x%08X (%s)", h, h == HashName32("jason") ? "jason" : h == HashName32("lucia") ? "lucia" : "other");
                    Log(b);
                }
                if (has("GET_PLAYER_PED")) {
                    Ref pp = A::GET_PLAYER_PED(idx);
                    std::snprintf(b, sizeof(b), "trainer: probe GET_PLAYER_PED(index) %s PLAYER_PED_ID()", Same(pp, c.ped) ? "==" : "!=");
                    Log(b);
                }
            }
            if (has("VI_GET_PED_VITAL") && has("VI_GET_PED_VITAL_MAX"))
                for (int i = 0; i < kVitals; ++i) {
                    std::snprintf(b, sizeof(b), "trainer: probe vital %d = %.1f / %.1f", i, A::VI_GET_PED_VITAL(c.ped, i), A::VI_GET_PED_VITAL_MAX(c.ped, i));
                    Log(b);
                }
            if (has("IS_PED_IN_ANY_VEHICLE") && has("IS_PED_ON_FOOT") && has("IS_ENTITY_DEAD")) {
                std::snprintf(b, sizeof(b), "trainer: probe in vehicle %d, on foot %d, dead %d", A::IS_PED_IN_ANY_VEHICLE(c.ped, false, false, true) ? 1 : 0,
                              A::IS_PED_ON_FOOT(c.ped) ? 1 : 0, A::IS_ENTITY_DEAD(c.ped) ? 1 : 0);
                Log(b);
            }
            if (c.inVehicle && has("GET_ENTITY_SPEED")) {
                Vec3 vp = A::GET_ENTITY_COORDS(c.veh, false);
                std::snprintf(b, sizeof(b), "trainer: probe vehicle model 0x%08X at %.1f %.1f %.1f speed %.2f, engine %.0f body %.0f tank %.0f",
                              has("GET_ENTITY_MODEL") ? A::GET_ENTITY_MODEL(c.veh) : 0, vp.x, vp.y, vp.z, A::GET_ENTITY_SPEED(c.veh),
                              has("GET_VEHICLE_ENGINE_HEALTH") ? A::GET_VEHICLE_ENGINE_HEALTH(c.veh) : -1.0f,
                              has("GET_VEHICLE_BODY_HEALTH") ? A::GET_VEHICLE_BODY_HEALTH(c.veh) : -1.0f,
                              has("GET_VEHICLE_PETROL_TANK_HEALTH") ? A::GET_VEHICLE_PETROL_TANK_HEALTH(c.veh) : -1.0f);
                Log(b);
                if (has("GET_VEHICLE_DOOR_LOCK_STATUS") && has("IS_ENTITY_VISIBLE") && has("IS_ENTITY_DEAD")) {
                    std::snprintf(b, sizeof(b), "trainer: probe vehicle state lock %d visible %d dead %d", A::GET_VEHICLE_DOOR_LOCK_STATUS(c.veh),
                                  A::IS_ENTITY_VISIBLE(c.veh) ? 1 : 0, A::IS_ENTITY_DEAD(c.veh) ? 1 : 0);
                    Log(b);
                }
            } else {
                auto near = Nearby(c, SHVI_ENTITY_VEHICLE, 80.0f, true);
                auto nearPeds = Nearby(c, SHVI_ENTITY_PED, 80.0f, true);
                std::snprintf(b, sizeof(b), "trainer: probe not in a vehicle; %zu vehicles and %zu peds within 80 m", near.size(), nearPeds.size());
                Log(b);
            }
            if (has("IS_ENTITY_VISIBLE") && has("GET_ENTITY_ALPHA") && has("GET_ENTITY_COLLISION_DISABLED") && has("GET_ENTITY_CAN_BE_DAMAGED") &&
                has("GET_PED_ACCURACY")) {
                std::snprintf(b, sizeof(b), "trainer: probe state visible %d alpha %d collision-off %d can-be-damaged %d accuracy %d on-fire %d",
                              A::IS_ENTITY_VISIBLE(c.ped) ? 1 : 0, A::GET_ENTITY_ALPHA(c.ped), A::GET_ENTITY_COLLISION_DISABLED(c.ped) ? 1 : 0,
                              A::GET_ENTITY_CAN_BE_DAMAGED(c.ped) ? 1 : 0, A::GET_PED_ACCURACY(c.ped),
                              has("IS_ENTITY_ON_FIRE") && A::IS_ENTITY_ON_FIRE(c.ped) ? 1 : 0);
                Log(b);
            }
            if (has("GET_RAIN_LEVEL") && has("GET_WIND_SPEED") && has("GET_CLOCK_MINUTES") && has("GET_NEXT_WEATHER_TYPE_HASH_NAME") &&
                has("GET_PREV_WEATHER_TYPE_HASH_NAME")) {
                std::snprintf(b, sizeof(b), "trainer: probe world rain %.2f wind %.2f minutes %d weather prev 0x%08X next 0x%08X snow %.2f",
                              A::GET_RAIN_LEVEL(), A::GET_WIND_SPEED(), A::GET_CLOCK_MINUTES(), A::GET_PREV_WEATHER_TYPE_HASH_NAME(),
                              A::GET_NEXT_WEATHER_TYPE_HASH_NAME(), has("GET_SNOW_LEVEL") ? A::GET_SNOW_LEVEL() : -1.0f);
                Log(b);
            }
            if (has("GET_BEST_PED_WEAPON") && has("HAS_PED_GOT_WEAPON") && has("IS_PED_ARMED")) {
                int have = 0;
                std::uint32_t first = 0;
                for (const HashName& w : kWeapons)
                    if (A::HAS_PED_GOT_WEAPON(c.ped, w.hash, 0, false)) {
                        if (!have) first = w.hash;
                        ++have;
                    }
                std::snprintf(b, sizeof(b), "trainer: probe weapons best 0x%08X, has %d of %zu listed (first 0x%08X), armed %d",
                              A::GET_BEST_PED_WEAPON(c.ped, false, true), have, std::size(kWeapons), first, A::IS_PED_ARMED(c.ped, 7) ? 1 : 0);
                Log(b);
            }
            if (has("GET_GAMEPLAY_CAM_COORD") && has("GET_GAMEPLAY_CAM_FOV")) {
                Vec3 cam = A::GET_GAMEPLAY_CAM_COORD();
                std::snprintf(b, sizeof(b), "trainer: probe camera %.2f %.2f %.2f fov %.1f", cam.x, cam.y, cam.z, A::GET_GAMEPLAY_CAM_FOV());
                Log(b);
            }
            if (has("GET_FRAME_COUNT") && has("GET_GAME_TIMER") && has("GET_FRAME_TIME")) {
                std::snprintf(b, sizeof(b), "trainer: probe frame %d, game timer %d ms, frame time %.4f s", A::GET_FRAME_COUNT(), A::GET_GAME_TIMER(), A::GET_FRAME_TIME());
                Log(b);
            }
            if (has("IS_WAYPOINT_ACTIVE") && has("GET_MAX_WANTED_LEVEL") && has("IS_SCREEN_FADED_IN")) {
                std::snprintf(b, sizeof(b), "trainer: probe waypoint %d, max wanted %d, screen faded in %d", A::IS_WAYPOINT_ACTIVE() ? 1 : 0, A::GET_MAX_WANTED_LEVEL(),
                              A::IS_SCREEN_FADED_IN() ? 1 : 0);
                Log(b);
            }
            if (has("_GET_PED_STAMINA") && has("_GET_PED_MAX_STAMINA")) {
                std::snprintf(b, sizeof(b), "trainer: probe stamina %.1f / %.1f", A::_GET_PED_STAMINA(c.ped), A::_GET_PED_MAX_STAMINA(c.ped));
                Log(b);
            }
            // Read-backs for the experimental features (what each one should change).
            if (has("GET_WANTED_SCORE")) {
                std::snprintf(b, sizeof(b), "trainer: probe wanted score %d", A::GET_WANTED_SCORE(c.ped));
                Log(b);
            }
            if (has("_GET_CURRENT_PED_WEAPON_AMMO_TYPE") && has("GET_PED_AMMO_BY_TYPE")) {
                std::uint32_t at = A::_GET_CURRENT_PED_WEAPON_AMMO_TYPE(c.ped, Ref{});
                std::snprintf(b, sizeof(b), "trainer: probe current ammo type 0x%08X: %d rounds", at, at ? A::GET_PED_AMMO_BY_TYPE(c.ped, at) : -1);
                Log(b);
                int shown = 0;
                for (const HashName& a : kAmmoTypes) {
                    if (!a.hash || shown >= 6) continue;
                    int n = A::GET_PED_AMMO_BY_TYPE(c.ped, a.hash);
                    if (n <= 0) continue;
                    ++shown;
                    std::snprintf(b, sizeof(b), "trainer: probe ammo %s (0x%08X) %d", a.name, a.hash, n);
                    Log(b);
                }
            }
            if (has("IS_PLAYER_TELEPORT_ACTIVE") && has("IS_ENTITY_IN_WATER") && has("GET_ENTITY_HEIGHT_ABOVE_GROUND")) {
                std::snprintf(b, sizeof(b), "trainer: probe teleport active %d, in water %d, height above ground %.2f", A::IS_PLAYER_TELEPORT_ACTIVE() ? 1 : 0,
                              A::IS_ENTITY_IN_WATER(c.ped) ? 1 : 0, A::GET_ENTITY_HEIGHT_ABOVE_GROUND(c.ped, true));
                Log(b);
            }
            if (c.inVehicle && has("IS_VEHICLE_TYRE_BURST") && has("IS_VEHICLE_ALARM_ACTIVATED")) {
                int burst = 0;
                for (int w = 0; w < 8; ++w) burst += A::IS_VEHICLE_TYRE_BURST(c.veh, w, false) ? 1 : 0;
                std::snprintf(b, sizeof(b), "trainer: probe vehicle tyres burst %d, alarm %d, tyres can burst %d", burst, A::IS_VEHICLE_ALARM_ACTIVATED(c.veh) ? 1 : 0,
                              has("GET_VEHICLE_TYRES_CAN_BURST") && A::GET_VEHICLE_TYRES_CAN_BURST(c.veh) ? 1 : 0);
                Log(b);
            }
        });
        Action(C::Misc, "misc.counts", "Log entity counts", {}, [](Ctx&, Feature&) {
            char b[128];
            std::snprintf(b, sizeof(b), "trainer: %d peds, %d vehicles, %d objects", shvi::world_get_all(SHVI_ENTITY_PED, nullptr, 0),
                          shvi::world_get_all(SHVI_ENTITY_VEHICLE, nullptr, 0), shvi::world_get_all(SHVI_ENTITY_OBJECT, nullptr, 0));
            Log(b);
        });
    }

    // Adds the 64-bit model key of every vehicle within 150 m that is not listed yet, to the menu list
    // and to shvi	rainer_models.txt when SetModelFile was called. Names cannot be used: they only give
    // the low half of the key.
    void CollectVehicleModels(const Ctx& c) {
        Feature* m = Find("spawn.model");
        if (models_.empty()) m->options.clear();
        int added = 0;
        const std::vector<Ref> autour = Nearby(c, SHVI_ENTITY_VEHICLE, 150.0f, false);
        for (const Ref& v : autour) {
            ModelKey key = ModelOf(v);
            if (!key || std::find(models_.begin(), models_.end(), key) != models_.end()) continue;
            char e[24];
            std::snprintf(e, sizeof(e), "0x%016llX", static_cast<unsigned long long>(key));
            models_.push_back(key);
            m->options.emplace_back(e);
            if (!modelFile_.empty())
                if (std::FILE* f = std::fopen(modelFile_.c_str(), "a")) { std::fprintf(f, "%s\n", e); std::fclose(f); }
            ++added;
        }
        if (m->options.empty()) m->options.emplace_back("(list is empty)");
        if (m->i < 0 || m->i >= static_cast<int>(m->options.size())) m->i = 0;
        char b[96];
        std::snprintf(b, sizeof(b), "trainer: %d new vehicle model(s) listed, %zu in total", added, models_.size());
        Log(b);
        if (!Vide(autour, SHVI_ENTITY_VEHICLE, 150.0f))
            Notify(hnh::Dit("Véhicules ajoutés à la liste : ", "Vehicles added to the list: ") + std::to_string(added) + (added ? "." : hnh::Dit(", ils y étaient tous déjà.", ", they were all there already.")));
    }
    std::string modelFile_;

public:
    void SetModelFile(std::string path) { modelFile_ = std::move(path); }
    // Model list for the spawner: "name" (hashed) or "0xHEX" per entry. Call before BuildMenu().
    void SetModelList(const std::vector<std::string>& entries) {
        models_.clear();
        Feature* m = Find("spawn.model");
        m->options.clear();
        for (const auto& e : entries) {
            if (e.empty() || e[0] == '#' || e[0] == ';') continue;
            models_.push_back(ParseHashEntry(e));
            m->options.push_back(e);
        }
        if (m->options.empty()) m->options.emplace_back("(list is empty)");
        m->i = 0;
    }

    // HNH : le menu est a refaire (une liste a change en jeu).
    bool MenuDirty() const { return menuDirty_; }
    bool TakeMenuDirty() { const bool d = menuDirty_; menuDirty_ = false; return d; }
    // HNH : des noms pour les elements et les parties, une ligne « EMPREINTE nom » chacun (shvi\\hnh_noms.txt).
    void SetLookNames(const std::vector<std::string>& lines) {
        for (const std::string& l : lines) {
            char* fin = nullptr;
            const unsigned long h = std::strtoul(l.c_str(), &fin, 16);
            while (fin && (*fin == ' ' || *fin == '\t')) ++fin;
            if (h && fin && *fin) look_.Nommer(static_cast<std::uint32_t>(h), fin);
        }
    }
    const hnh::Look& TheLook() const { return look_; }
    // HNH : le look James Lee garde (shvi\\hnh_james.txt) ; la case y etait-elle cochee ? Et : l'ordre qui suit vient-il du launcher ?
    void SetJamesFile(std::string path) {
        if (!james_.Ouvrir(std::move(path))) return;
        Find("look.james")->on = true;
        james_.Tenir(look_, Ref{}, true);
    }
    void FromLauncher(bool yes) { fromLauncher_ = yes; }

    // No-clip input: -1 to 1 forward, to the right and up, and four times faster. Set from the plugin's input handling.
    void SetFlight(float ahead, float side, float up, bool fast) { flight_ = Flight{ahead, side, up, fast}; }

    // HNH : les positions gardees restent d'une partie a l'autre : une ligne « numero x y z cap » chacune. Une ligne absurde est
    // laissee de cote.
    static constexpr int kSlots = 9;
    void SetSlotFile(std::string path) {
        slotFile_ = std::move(path);
        std::FILE* f = std::fopen(slotFile_.c_str(), "rb");
        if (!f) return;
        char line[160];
        while (std::fgets(line, sizeof(line), f)) {
            int k = 0;
            float x = 0, y = 0, z = 0, h = 0;
            if (std::sscanf(line, "%d %f %f %f %f", &k, &x, &y, &z, &h) != 5 || k < 1 || k > kSlots) continue;
            const auto within = [](float v, float most) { return std::isfinite(v) && std::fabs(v) <= most; };
            if (!within(x, 20000.0f) || !within(y, 20000.0f) || !within(z, 10000.0f) || !within(h, 7.0f)) continue;
            slots_[k - 1] = Slot{V(x, y, z), h, true};
        }
        std::fclose(f);
    }
    const Vec3* SlotAt(int k) const { return k >= 0 && k < kSlots && slots_[k].used ? &slots_[k].pos : nullptr; }

private:
    void SaveSlots() const {
        if (slotFile_.empty()) return;
        std::FILE* f = std::fopen(slotFile_.c_str(), "wb");
        if (!f) return;
        for (int k = 0; k < kSlots; ++k)
            if (const Slot& s = slots_[k]; s.used) std::fprintf(f, "%d %.3f %.3f %.3f %.4f\n", k + 1, s.pos.x, s.pos.y, s.pos.z, s.heading);
        std::fclose(f);
    }
    struct Slot {
        Vec3 pos{};
        float heading = 0;
        bool used = false;
    };
    std::vector<Feature> features_;
    std::vector<ModelKey> models_;
    struct Flight { float ahead = 0, side = 0, up = 0; bool fast = false; };
    Flight flight_;
    Ref flying_{};        // ce que le vol libre tient fige
    Ref dernierPed_{}, dernierVeh_{};  // le personnage et le dernier vehicule pris : ce que les options ont pu changer
    Ground ground_;
    int maxWanted_ = -1;  // le maximum d'etoiles du jeu, avant « Jamais recherche »
    int minuteMs_ = 0;    // la duree d'une minute du jeu, avant qu'on y touche
    std::uint32_t notices_ = 0;
    std::vector<std::string> givenUp_;
    std::string slotFile_;
    Slot slots_[kSlots]{};
    Ctx ctx_;
    Exists exists_;
    Clock clock_;
    std::function<bool()> canScriptCall_;
    ScriptCall callScript_;
    PinFn pinScript_;
    UnpinFn unpinScript_;
    std::string status_;
    std::string notice_;
    std::uint32_t noticeTime_ = 0;
    hnh::Objets items_;
    std::uint32_t askedWeather_ = 0, takenWeather_ = 0, weatherSince_ = 0, chance_ = 0;  // HNH : le temps demande, le dernier pris ; le hasard
    std::array<std::uint32_t, 2> weatherBefore_{};
    bool weatherTaken_ = false, heldWeather_ = false;
    hnh::Look look_;
    hnh::James james_;
    bool fromLauncher_ = false, gameCamera_ = false;
    bool menuDirty_ = false;
    Ref registrationVehicle_{};
    std::uint32_t registrationStart_ = 0, registrationChecked_ = 0, registrationSerial_ = 0;
    std::uint32_t registrationGrant_ = 0, registrationPrevious_ = 0;
    bool registrationSent_ = false, registrationFinalized_ = false;
    std::uint32_t lastTick_ = 0;
    bool haveCore_ = false;
};

}  // namespace trainer
