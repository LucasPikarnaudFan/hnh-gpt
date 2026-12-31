// Trainer logic against a fake host: which natives each feature calls, with which cells, and that
// nothing is called when the native table does not bind what a feature needs.
#include "../samples/trainer/trainer.hpp"
#include "../samples/trainer/hnh_panel.hpp"
#include "../src/games/gta6/hnh_objets.h"
#include "../src/games/gta6/hnh_portefeuille.h"

#include <cstdio>
#include <functional>
#include <map>
#include <set>
#include <string>
#include <vector>

namespace {

int g_fail = 0, g_checks = 0;
#define CHECK(x) do { ++g_checks; if (!(x)) { ++g_fail; std::printf("FAIL %s:%d  %s\n", __FILE__, __LINE__, #x); } } while (0)

// ------------------------------------------------------------------ fake host
struct Call {
    std::uint64_t hash;
    std::vector<std::uint64_t> args;
};
std::vector<Call> g_calls;
std::uint64_t g_hash;
std::vector<std::uint64_t> g_args;
alignas(16) std::uint64_t g_ret[4];
std::set<std::uint64_t> g_bound;
std::map<std::uint64_t, std::vector<std::uint64_t>> g_results;
std::map<std::uint64_t, std::function<std::uint64_t(const std::vector<std::uint64_t>&)>> g_faux;  // HNH : une fonction du jeu imitee
std::vector<std::string> g_log;
std::vector<shvi_entity_ref> g_vehicles, g_peds, g_objets;

std::uint64_t H(const char* n) { return shvi::sdk::EngineHash(n); }
void Init(std::uint64_t h) { g_hash = h; g_args.clear(); }
void Push(std::uint64_t v) { g_args.push_back(v); }
std::uint64_t* CallFn() {
    g_calls.push_back({g_hash, g_args});
    std::memset(g_ret, 0, sizeof(g_ret));
    if (auto it = g_results.find(g_hash); it != g_results.end())
        for (std::size_t i = 0; i < it->second.size() && i < 4; ++i) g_ret[i] = it->second[i];
    if (auto it = g_faux.find(g_hash); it != g_faux.end()) g_ret[0] = it->second(g_args);
    return g_ret;
}
int Exists(std::uint64_t h) { return g_bound.count(h) ? 1 : 0; }
void LogFn(const char* m) { g_log.emplace_back(m); }
int WorldGetAll(std::uint32_t kind, shvi_entity_ref* out, int max) {
    const auto& v = kind == SHVI_ENTITY_VEHICLE ? g_vehicles : kind == SHVI_ENTITY_OBJECT && !g_objets.empty() ? g_objets : g_peds;
    if (!out) return static_cast<int>(v.size());
    for (int i = 0; i < max && i < static_cast<int>(v.size()); ++i) out[i] = v[static_cast<std::size_t>(i)];
    return static_cast<int>(v.size());
}

shvi_api MakeApi() {
    shvi_api a{};
    a.size = sizeof(a);
    a.abi_major = SHVI_ABI_MAJOR;
    a.abi_minor = SHVI_ABI_MINOR;
    a.log = LogFn;
    a.native_init = Init;
    a.native_push64 = Push;
    a.native_call = CallFn;
    a.world_get_all = WorldGetAll;
    a.native_exists = Exists;
    a.script_wait = [](std::uint32_t) {};
    return a;
}

const shvi_entity_ref kPed{0x1111, 0x2222}, kVeh{0x3333, 0x4444};
std::uint64_t F(float f) { return shvi_f2u(f); }
std::uint64_t PackXY(float x, float y) { return F(x) | (F(y) << 32); }

const Call* Last(const char* name) {
    for (auto it = g_calls.rbegin(); it != g_calls.rend(); ++it)
        if (it->hash == H(name)) return &*it;
    return nullptr;
}
int Count(const char* name) {
    int n = 0;
    for (auto& c : g_calls) n += c.hash == H(name) ? 1 : 0;
    return n;
}

// HNH : ce que notre noyau branche par nom, et les fonctions sans nom du jeu dont le menu se sert.
const char* const kHnh[] = {"HNH_BUCKME_CHANGE", "HNH_BUCKME_STATE", "HNH_WALLET_LIMIT", "HNH_WALLET_MAX", "HNH_GIVE_ITEM", "HNH_LOOK_WORN", "HNH_LOOK_ITEMS", "HNH_LOOK_TAGS", "HNH_LOOK_STATES", "HNH_LOOK_LOAD", "HNH_LOOK_READY",
                            "HNH_LOOK_PLACE", "_0xF3C87E2F9F2FF6B1", "_0xB50C7619AE6B8700", "_0x015459341C6A1F83", "_0x702229C7017811F7",
                            "_0x8D7FC24751107432", "_0xB9548C32BD16DC09", "HNH_LOOK_PART_TAGS", "_0x3A50383585BB93AA",
                            "HNH_ITEM_ADD", "HNH_ITEM_REMOVE", "HNH_ITEM_SET", "HNH_ITEM_COUNT", "HNH_ITEM_TYPE", "HNH_ITEM_LIST", "HNH_UNLOCK_STATE", "HNH_UNLOCK_SET",
                            "HNH_LOOK_PART_TAGS", "_0x3A50383585BB93AA", "HNH_MONEY_POCKETS", "HNH_PED_MONEY_PUT", "HNH_WALLET_LIMIT", "HNH_WALLET_MAX", "_0xFAEE8DE190FD4A1A", "_0x5500241FDEFFE663", "_0xC4AD19D8F7614287",
                            "_0x127FAA37E18754BC", "_0x3AF90116C7183177", "_0xE328B8CEB1FC19FA", "_0xDDDB538E4C474272",
                            "_0x5F92584040AFFA8B", "_0xF8D9720AB9633C40", "_0xBAF45734DD937C4E", "HNH_GARAGE_MISSION"};
bool EstHnh(const std::string& n) {
    for (const char* k : kHnh) if (n == k) return true;
    return false;
}

void Reset(bool bindAll) {
    g_calls.clear();
    g_results.clear();
    g_faux.clear();
    g_bound.clear();
    g_log.clear();
    g_vehicles.clear();
    g_peds.clear();
    g_objets.clear();
    g_results[H("PLAYER_PED_ID")] = {kPed.lo, kPed.hi};
    if (bindAll) {
        for (const auto& m : trainer::kNativeMeta) g_bound.insert(H(m.name));
        for (const char* n : kHnh) g_bound.insert(H(n));
    }
}

struct Fixture {
    shvi_api api = MakeApi();
    trainer::Trainer t;
    std::uint32_t now = 1000;
    explicit Fixture(bool bindAll = true, bool experimental = true) {
        Reset(bindAll);
        shvi::api() = &api;
        t.SetClock([this] { return now; });
        t.settings.allowExperimental = experimental;
        t.Refresh();
        t.Tick();
    }
    void Frame(std::uint32_t ms = 16) { now += ms; t.Tick(); }
};

// ------------------------------------------------------------------ tests
}  // namespace
namespace propre { void Tout(); }  // hnh_propre_tests.hpp, inclus tout en bas
namespace {
void TestMetaTable() {
    // sorted by name, so the binary search is valid
    for (std::size_t i = 1; i < sizeof(trainer::kNativeMeta) / sizeof(trainer::kNativeMeta[0]); ++i)
        CHECK(std::strcmp(trainer::kNativeMeta[i - 1].name, trainer::kNativeMeta[i].name) < 0);
    CHECK(trainer::ConfidenceOf("SET_ENTITY_HEALTH") == trainer::Conf::Verified);
    CHECK(trainer::ConfidenceOf("SET_VEHICLE_FIXED") == trainer::Conf::Corroborated);
    CHECK(trainer::ConfidenceOf("_REFILL_AMMO_IN_CURRENT_PED_WEAPON") == trainer::Conf::Guide);
    CHECK(trainer::ConfidenceOf("NO_SUCH_NATIVE") == trainer::Conf::Unknown);
}

void TestEveryNeedIsANamedNative() {
    Fixture fx;
    std::set<std::string> ids;
    for (auto& f : fx.t.Features()) {
        CHECK(ids.insert(f.id).second);  // ids are unique
        for (const char* n : f.needs) {
            bool known = trainer::ConfidenceOf(n) != trainer::Conf::Unknown || EstHnh(n);
            if (!known) std::printf("  feature %s needs unknown native %s\n", f.id.c_str(), n);
            CHECK(known);
        }
        for (const char* n : f.reads) CHECK(trainer::ConfidenceOf(n) != trainer::Conf::Unknown || EstHnh(n));
        CHECK(f.available || f.blocked);
    }
    CHECK(fx.t.Features().size() >= 90);
}

void TestNothingBoundMeansNothingCalled() {
    Fixture fx(false);
    for (auto& f : fx.t.Features()) CHECK(!f.available);
    std::size_t before = g_calls.size();
    for (auto& f : fx.t.Features()) {
        if (f.kind == trainer::Kind::Toggle) f.on = true;
        fx.t.Activate(f);
        CHECK(f.kind != trainer::Kind::Toggle || !f.on);  // a refused toggle falls back to off
    }
    fx.Frame();
    CHECK(g_calls.size() == before);  // not even PLAYER_PED_ID
    CHECK(fx.t.Label(*fx.t.Find("player.god")).rfind("[n/a] ", 0) == 0);
}

void TestMissingNativeDisablesOnlyItsFeatures() {
    Fixture fx;
    g_bound.erase(H("SET_VEHICLE_FIXED"));
    fx.t.Refresh();
    CHECK(!fx.t.Find("veh.repair")->available);
    CHECK(fx.t.Find("veh.repair")->missing == "SET_VEHICLE_FIXED");
    CHECK(!fx.t.Find("veh.autorepair")->available);
    CHECK(fx.t.Find("veh.clean")->available && fx.t.Find("player.god")->available);
}

void TestExperimentalGate() {
    Fixture fx(true, false);
    trainer::Feature* refill = fx.t.Find("weapon.refill");  // a guide-only name
    CHECK(refill->available && refill->experimental && !fx.t.Usable(*refill));
    CHECK(fx.t.Label(*refill).rfind("[locked] ", 0) == 0);
    CHECK(!fx.t.Activate(*refill) && Count("_REFILL_AMMO_IN_CURRENT_PED_WEAPON") == 0);
    trainer::Feature* god = fx.t.Find("player.god");  // behaviour-checked
    CHECK(!god->experimental && fx.t.Usable(*god));
    trainer::Feature* proofs = fx.t.Find("player.proofs");  // corroborated name, guessed argument
    CHECK(proofs->experimental);
    fx.t.settings.allowExperimental = true;
    CHECK(fx.t.Activate(*refill) && Count("_REFILL_AMMO_IN_CURRENT_PED_WEAPON") == 1);
    CHECK(fx.t.Label(*refill).rfind("[exp] ", 0) == 0);
}

void TestGodModeCellsAndReapply() {
    Fixture fx;
    CHECK(fx.t.Set("player.god", true));
    const Call* c = Last("SET_ENTITY_INVINCIBLE");
    CHECK(c && c->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, 1}));
    int n = Count("SET_ENTITY_INVINCIBLE");
    fx.Frame(100);
    CHECK(Count("SET_ENTITY_INVINCIBLE") == n);  // inside the re-apply interval
    fx.Frame(800);
    CHECK(Count("SET_ENTITY_INVINCIBLE") == n + 1);
    CHECK(fx.t.Set("player.god", false));
    CHECK(Last("SET_ENTITY_INVINCIBLE")->args[2] == 0);
    n = Count("SET_ENTITY_INVINCIBLE");
    fx.Frame(2000);
    CHECK(Count("SET_ENTITY_INVINCIBLE") == n);  // off: not held
}

void TestHeal() {
    Fixture fx;
    g_results[H("GET_ENTITY_MAX_HEALTH")] = {350};
    CHECK(fx.t.Activate("player.heal"));
    const Call* c = Last("SET_ENTITY_HEALTH");
    // entity (2 cells), health, instigator (2 cells), two flags
    CHECK(c && c->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, 350, 0, 0, 0, 0}));
}

void TestNeverWanted() {
    Fixture fx;
    g_results[H("GET_PLAYER_WANTED_LEVEL")] = {3};
    fx.t.Set("player.neverwanted", true);
    CHECK(Last("SET_MAX_WANTED_LEVEL")->args[0] == 0);
    CHECK(Count("CLEAR_PLAYER_WANTED_LEVEL") == 1);
    g_results[H("GET_PLAYER_WANTED_LEVEL")] = {0};
    fx.Frame(1000);
    CHECK(Count("CLEAR_PLAYER_WANTED_LEVEL") == 1);  // nothing to clear
    fx.t.Set("player.neverwanted", false);
    CHECK(Last("SET_MAX_WANTED_LEVEL")->args[0] == 6);  // HNH : le jeu part de 6
    // celui du jeu, lu avant d'y toucher, est rendu tant que le joueur n'en a pas choisi un
    g_results[H("GET_MAX_WANTED_LEVEL")] = {6};
    fx.t.Set("player.neverwanted", true);
    CHECK(Last("SET_MAX_WANTED_LEVEL")->args[0] == 0);
    fx.t.Set("player.neverwanted", false);
    CHECK(Last("SET_MAX_WANTED_LEVEL")->args[0] == 6);
}

void TestVehicleFeaturesNeedAVehicle() {
    Fixture fx;
    fx.t.Activate("veh.repair");
    CHECK(Count("SET_VEHICLE_FIXED") == 0);  // on foot
    g_results[H("GET_VEHICLE_PED_IS_USING")] = {kVeh.lo, kVeh.hi};
    fx.Frame();
    CHECK(fx.t.Context().inVehicle);
    fx.t.Activate("veh.repair");
    CHECK(Last("SET_VEHICLE_FIXED")->args == (std::vector<std::uint64_t>{kVeh.lo, kVeh.hi}));
    CHECK(Last("SET_VEHICLE_ENGINE_HEALTH")->args == (std::vector<std::uint64_t>{kVeh.lo, kVeh.hi, F(1.0f)}));
    fx.t.Find("veh.boostspeed")->f = 60.0f;
    fx.t.Activate("veh.boost");
    CHECK(Last("SET_VEHICLE_FORWARD_SPEED")->args == (std::vector<std::uint64_t>{kVeh.lo, kVeh.hi, F(60.0f), 0}));
    fx.t.Activate("veh.opendoors");
    CHECK(Count("SET_VEHICLE_DOOR_OPEN") == 6);
}

// HNH : dans le panneau en texte, une valeur de vehicule choisie a pied : rien ne part, elle revient, et la voiture quittee n'est pas touchee.
void TestHnhVehicleValueOnFoot() {
    Fixture fx;
    auto* verrou = fx.t.Find("veh.locks");
    const int normal = verrou->i, avant = Count("SET_VEHICLE_DOORS_LOCKED");
    verrou->i = normal + 1;
    CHECK(!fx.t.Activate("veh.locks") && verrou->i == normal && !verrou->change && Count("SET_VEHICLE_DOORS_LOCKED") == avant);
    CHECK(fx.t.Status() == "Monte d'abord dans un véhicule.");
    auto* vitesse = fx.t.Find("veh.maxspeed");
    const float depart = vitesse->f;
    vitesse->f = 50.0f;
    CHECK(!fx.t.Activate("veh.maxspeed") && vitesse->f == depart && !vitesse->change && Count("SET_ENTITY_MAX_SPEED") == 0);
    // au volant, la meme valeur part
    g_results[H("GET_VEHICLE_PED_IS_USING")] = {kVeh.lo, kVeh.hi};
    fx.Frame();
    vitesse->f = 50.0f;
    CHECK(fx.t.Activate("veh.maxspeed") && vitesse->change && Count("SET_ENTITY_MAX_SPEED") == 1);
    // descendu : la ligne garde ce que la voiture a vraiment
    g_results.erase(H("GET_VEHICLE_PED_IS_USING"));
    fx.Frame();
    vitesse->f = 80.0f;
    CHECK(!fx.t.Activate("veh.maxspeed") && vitesse->f == 50.0f && vitesse->change && Count("SET_ENTITY_MAX_SPEED") == 1);
}

void TestTeleportMovesTheVehicleWhenDriving() {
    Fixture fx;
    g_results[H("GET_ENTITY_COORDS")] = {PackXY(10.0f, 20.0f), F(30.0f)};
    g_results[H("GET_ENTITY_FORWARD_VECTOR")] = {PackXY(0.0f, 1.0f), F(0.0f)};
    fx.t.Find("tp.step")->f = 5.0f;
    fx.t.Activate("tp.forward");
    const Call* c = Last("SET_ENTITY_COORDS_NO_OFFSET");
    // entity, Vector3 (x,y packed + z), three flags, float
    CHECK(c && c->args.size() == 8);
    CHECK(c->args[0] == kPed.lo && c->args[1] == kPed.hi);
    CHECK(c->args[2] == PackXY(10.0f, 25.0f) && c->args[3] == F(30.0f));
    CHECK(c->args[7] == F(-1.0f));
    g_results[H("GET_VEHICLE_PED_IS_USING")] = {kVeh.lo, kVeh.hi};
    fx.Frame();
    fx.t.Activate("tp.up");
    c = Last("SET_ENTITY_COORDS_NO_OFFSET");
    CHECK(c->args[0] == kVeh.lo && c->args[3] == F(35.0f));
    // slots
    fx.t.Find("tp.slot")->i = 3;
    fx.t.Activate("tp.load");
    CHECK(!g_log.empty() && g_log.back() == "trainer: Cet endroit est libre : garde d'abord ta position.");
    fx.t.Activate("tp.save");  // garde en voiture : un demi-metre de plus, pour ne pas y revenir a pied les pieds dans le sol
    g_results[H("GET_VEHICLE_PED_IS_USING")] = {0, 0};
    fx.Frame();
    fx.t.Activate("tp.load");
    c = Last("SET_ENTITY_COORDS_NO_OFFSET");
    CHECK(c->args[0] == kPed.lo && c->args[2] == PackXY(10.0f, 20.0f) && c->args[3] == F(30.5f));
    fx.t.Activate("tp.save");  // garde a pied : telle quelle
    g_results[H("GET_ENTITY_COORDS")] = {PackXY(0.0f, 0.0f), F(0.0f)};
    fx.t.Activate("tp.load");
    c = Last("SET_ENTITY_COORDS_NO_OFFSET");
    CHECK(c->args[2] == PackXY(10.0f, 20.0f) && c->args[3] == F(30.0f));
}

void TestWaypoint() {
    Fixture fx;
    g_results[H("IS_WAYPOINT_ACTIVE")] = {0};
    fx.t.Activate("tp.waypoint");
    CHECK(Count("SET_ENTITY_COORDS") == 0);
    g_results[H("IS_WAYPOINT_ACTIVE")] = {1};
    g_results[H("_GET_WAYPOINT_COORDS")] = {PackXY(0.0f, 0.0f), F(0.0f)};  // pose, mais sans endroit : on ne bouge pas
    fx.t.Activate("tp.waypoint");
    CHECK(Count("SET_ENTITY_COORDS") == 0);
    g_results[H("_GET_WAYPOINT_COORDS")] = {PackXY(100.0f, -200.0f), F(0.0f)};
    g_results[H("GET_ENTITY_COORDS")] = {PackXY(1.0f, 2.0f), F(44.0f)};
    fx.t.Activate("tp.waypoint");
    const Call* c = Last("SET_ENTITY_COORDS");
    CHECK(c && c->args[2] == PackXY(100.0f, -200.0f) && c->args[3] == F(44.0f));  // keeps the height when the blip has none
}

void TestTimeAndWeather() {
    Fixture fx;
    g_results[H("GET_CLOCK_MINUTES")] = {42};
    fx.t.Find("time.hour")->i = 7;
    fx.t.Activate("time.hour");
    CHECK(Last("SET_CLOCK_TIME")->args == (std::vector<std::uint64_t>{7, 42, 0, 0}));
    fx.t.Find("time.preset")->i = 4;
    fx.t.Activate("time.preset");
    CHECK(Last("SET_CLOCK_TIME")->args == (std::vector<std::uint64_t>{19, 30, 0, 0}));
    fx.t.Find("weather.type")->i = 0;
    fx.t.Activate("weather.type");
    const Call* c = Last("SET_WEATHER_TYPE");
    CHECK(c && c->args.size() == 7 && c->args[0] == trainer::hnh::kTemps[0].cle);
    // per-frame hold
    fx.t.Find("time.scale")->f = 0.25f;
    fx.t.Set("time.holdscale", true);
    int n = Count("SET_TIME_SCALE");
    fx.Frame(); fx.Frame();
    CHECK(Count("SET_TIME_SCALE") == n + 2);
    CHECK(Last("SET_TIME_SCALE")->args[0] == F(0.25f));
}

void TestWorldUsesNearbyEntitiesOnly() {
    Fixture fx;
    const shvi_entity_ref near1{1, 1}, far1{2, 2};
    g_vehicles = {near1, far1, kVeh};
    g_results[H("GET_VEHICLE_PED_IS_USING")] = {kVeh.lo, kVeh.hi};
    fx.Frame();
    // GET_ENTITY_COORDS is the same for everyone in the fake, so distance is 0: the radius keeps all,
    // and the player's own vehicle must still be skipped.
    fx.t.Activate("world.explodevehicles");
    CHECK(Count("EXPLODE_VEHICLE") == 2);
    for (auto& c : g_calls)
        if (c.hash == H("EXPLODE_VEHICLE")) CHECK(!(c.args[0] == kVeh.lo && c.args[1] == kVeh.hi));
    fx.t.Activate("world.repairvehicles");  // repairing includes the player's own
    CHECK(Count("SET_VEHICLE_FIXED") == 3);
}

void TestMenuBuilds() {
    Fixture fx;
    shvi::ui::Menu menu("VI TRAINER");
    fx.t.BuildMenu(menu);
    menu.SetOpen(true);
    shvi::ui::Style st;
    auto list = menu.Layout(st);
    CHECK(!list.empty());
    bool sawPlayer = false, sawCount = false;
    for (auto& d : list) {
        sawPlayer = sawPlayer || d.text == "Player";
        sawCount = sawCount || (d.text.find('/') != std::string::npos && d.text.find(' ') == std::string::npos);  // the "usable/total" tag
    }
    CHECK(sawPlayer && sawCount);
    // open the first page (its first row is a section heading) and toggle its first item through the menu
    menu.Handle(shvi::ui::Action::Select);
    CHECK(menu.Current().Items()[0].kind == shvi::ui::Item::Section && menu.Cursor() == 1);
    menu.Handle(shvi::ui::Action::Select);
    CHECK(fx.t.Find("player.god")->on && Count("SET_ENTITY_INVINCIBLE") == 1);
}

void TestSetWantedAndVitals() {
    Fixture fx;
    fx.t.Find("player.setwanted")->i = 3;
    fx.t.Activate("player.setwanted");
    CHECK(Count("CLEAR_PLAYER_WANTED_LEVEL") == 1);  // the raise native never lowers
    CHECK(Last("VI_RAISE_PLAYER_WANTED_LEVEL")->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, 3}));
    fx.t.Find("player.setwanted")->i = 0;
    fx.t.Activate("player.setwanted");
    CHECK(Count("VI_RAISE_PLAYER_WANTED_LEVEL") == 1 && Count("CLEAR_PLAYER_WANTED_LEVEL") == 2);
    CHECK(fx.t.Find("player.setwanted")->experimental);  // the raise native had no effect in the 2026-11-25 runs
    CHECK(!fx.t.Find("player.vitals")->experimental);
    g_results[H("VI_GET_PED_VITAL_MAX")] = {F(200.0f)};
    fx.t.Activate("player.vitals");
    CHECK(Count("VI_SET_PED_VITAL") == 6);  // indices 0..5, as the game's own restore script does
    CHECK(Last("VI_SET_PED_VITAL")->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, F(200.0f), 5}));
    g_results[H("VI_GET_PED_VITAL_MAX")] = {F(-1.0f)};  // a ped without that pool
    fx.t.Activate("player.vitals");
    CHECK(Count("VI_SET_PED_VITAL") == 6);
}

void TestAsyncFeaturesAreBlocked() {
    // Runs 8 and 9 (2026-11-25): the async natives need a script program's Task<T>; both built-in tokens
    // took the game down. The features stay registered, are never run, and say why.
    Fixture fx;
    for (const char* id : {"spawn.vehicle", "spawn.vehiclecopy"}) {
        trainer::Feature* f = fx.t.Find(id);
        CHECK(f && f->blocked && !f->available && !fx.t.Usable(*f));
        CHECK(fx.t.Label(*f).rfind("[blocked] ", 0) == 0);
        CHECK(!fx.t.Activate(*f));
    }
    CHECK(Count("VI_GIVE_ITEM_TO_PED_ASYNC") == 0 && Count("VI_CREATE_VEHICLE_ASYNC") == 0);
    CHECK(!g_log.empty() && g_log.back().rfind("blocked: ", 0) == 0);
    // the model list itself still works (the player-model feature uses it)
    fx.t.SetModelList({"# comment", "0x1234ABCD", "adder"});
    CHECK(fx.t.Find("spawn.model")->options.size() == 2);
    CHECK(trainer::ParseHashEntry("adder") == 0xB779A091u);  // joaat("adder"), the public GTA V value
    // "name  0xKEY": the name is only shown, the 64-bit key is used
    CHECK(trainer::ParseHashEntry("sultan  0x17E47FD641C94862") == 0x17E47FD641C94862ull);
    CHECK(trainer::ParseHashEntry("0x65A46D35B8A9CFAD") == 0x65A46D35B8A9CFADull);
}

void TestSpawnThroughScriptWrappers() {
    Fixture fx;
    struct Rec { std::uint32_t prog, off; std::vector<std::uint64_t> args; std::uint32_t retc; };
    static std::vector<Rec> calls;
    calls.clear();
    static bool can = false;
    fx.t.SetScriptCall([] { return can; }, [](std::uint32_t p, std::uint32_t o, const std::uint64_t* a, std::uint32_t n, std::uint64_t* r, std::uint32_t rc) {
        calls.push_back({p, o, std::vector<std::uint64_t>(a, a + n), rc});
        if (r && rc) r[0] = 0x1234;
        return SHVI_OK;
    });
    can = false;
    fx.t.Refresh();
    CHECK(!fx.t.Find("spawn.clone")->available);  // a host without script_function_call
    CHECK(fx.t.Find("spawn.clone")->missing.find("script_function_call") != std::string::npos);
    can = true;
    fx.t.Refresh();
    // unblocked 2026-11-26 (pinned task, 64-bit model key) and confirmed in game: usable without any switch
    CHECK(!fx.t.Find("spawn.clone")->blocked && fx.t.Find("spawn.clone")->checked);
    CHECK(fx.t.Find("spawn.clone")->available && !fx.t.Find("spawn.clone")->experimental && fx.t.Usable(*fx.t.Find("spawn.clone")));
    CHECK(fx.t.Find("spawn.vehicle")->blocked);  // the vehicle creator has no script wrapper yet
    g_results[H("GET_ENTITY_MODEL")] = {0xCAFEu};
    g_results[H("GET_ENTITY_COORDS")] = {PackXY(10.0f, 20.0f), F(30.0f)};
    g_results[H("GET_ENTITY_FORWARD_VECTOR")] = {PackXY(1.0f, 0.0f), F(0.0f)};
    g_results[H("GET_ENTITY_HEADING")] = {F(1.5f)};
    fx.t.Find("spawn.distance")->f = 6.0f;
    static std::vector<std::uint64_t> pinned, unpinned;
    pinned.clear();
    unpinned.clear();
    fx.t.SetPin([](std::uint64_t obj, std::uint64_t* pin) { pinned.push_back(obj); *pin = 7; return SHVI_OK; },
                [](std::uint64_t pin) { unpinned.push_back(pin); return SHVI_OK; });
    CHECK(fx.t.Activate("spawn.clone"));
    CHECK(pinned.size() == 1 && pinned[0] == 0x1234 && unpinned.empty());  // the returned task is pinned at once
    CHECK(calls.size() == 1 && calls[0].prog == 0x48391B87u && calls[0].off == 0x18247u && calls[0].retc == 1);
    CHECK(calls[0].args.size() == 13 && calls[0].args[0] == 0xCAFEu);
    CHECK(calls[0].args[1] == PackXY(16.0f, 20.0f) && calls[0].args[2] == F(30.0f) && calls[0].args[3] == F(1.5f));
    for (std::size_t i = 4; i < 13; ++i) CHECK(calls[0].args[i] == ((i == 6 || i == 10) ? 1u : 0u));  // the flags a shipped script sets
    fx.t.SetModelList({"0x1234ABCD"});
    // HNH : la deuxieme attend que la premiere ait eu sa reponse ; la premiere reste gardee (avant, elle etait lachee)
    CHECK(fx.t.Activate("spawn.object") && fx.t.Status() == "Objet : noté, il vient juste après… En attente : 1.");
    CHECK(calls.size() == 1 && unpinned.empty() && pinned.size() == 1);
    fx.Frame(10000);
    CHECK(fx.t.Status() == "Personnage : rien n'est apparu. Réessaie, ou prends un autre modèle. En attente : 1.");
    CHECK(unpinned.size() == 1 && unpinned[0] == 7 && calls.size() == 1);
    fx.Frame(900);
    CHECK(calls.size() == 2 && calls[1].off == 0x1BE38u && calls[1].args.size() == 10 && calls[1].args[0] == 0x1234ABCDu && pinned.size() == 2);
    fx.Frame(10000);
    CHECK(fx.t.Status() == "Objet : rien n'est apparu. Réessaie, ou prends un autre modèle." && unpinned.size() == 2);
    fx.Frame(20000);
    CHECK(calls.size() == 2);
    CHECK(fx.t.Activate("spawn.clone") && fx.t.Status() == "Personnage : demandé au jeu…");
    g_peds = {shvi_entity_ref{0x61, 1}};
    fx.Frame(1100);
    CHECK(fx.t.Status() == "Personnage : il est là, devant toi.");
    g_peds.clear();
    fx.t.SetModelList({});
    CHECK(fx.t.Activate("spawn.object") && fx.t.Status().rfind("Pas de modèle à faire apparaître", 0) == 0);
    CHECK(Count("VI_CREATE_PED_ASYNC") == 0 && Count("VI_CREATE_OBJECT_ASYNC") == 0);  // never the natives directly
}

void VehicleExperimentEnv(const char* value) {
#ifdef _WIN32
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", value);
#else
    if (*value) setenv("SHVI_EXPERIMENTAL_VEHICLE", value, 1);
    else unsetenv("SHVI_EXPERIMENTAL_VEHICLE");
#endif
}
void TestExperimentalVehicleUsesScriptAndPinOnly() {
    const char* saved = std::getenv("SHVI_EXPERIMENTAL_VEHICLE");
    const std::string previous = saved ? saved : "";
    VehicleExperimentEnv("");
    { Fixture off; CHECK(off.t.Find("spawn.vehicle")->blocked); CHECK(!off.t.Activate("spawn.vehicle")); }
    VehicleExperimentEnv("1");
    Fixture fx;
    static int calls = 0, pins = 0;
    static std::vector<std::uint64_t> args;
    calls = pins = 0; args.clear();
    fx.t.SetModelList({"0x123456789ABCDEF0"});
    fx.t.SetScriptCall([] { return true; }, [](std::uint32_t prog, std::uint32_t off,
                                             const std::uint64_t* a, std::uint32_t n,
                                             std::uint64_t* ret, std::uint32_t retc) {
        CHECK(prog == 0x48391B87u && off == 0xFFFFFF01u && retc == 1);
        args.assign(a, a + n); ++calls; *ret = 0x1234; return SHVI_OK;
    });
    fx.t.SetPin([](std::uint64_t task, std::uint64_t* pin) {
        CHECK(task == 0x1234); ++pins; *pin = 7; return SHVI_OK;
    }, [](std::uint64_t) { return SHVI_OK; });
    fx.t.Refresh();
    CHECK(!fx.t.Find("spawn.vehicle")->blocked && fx.t.Find("spawn.vehicle")->experimental);
    CHECK(!fx.t.Find("spawn.vehiclecopy")->blocked && fx.t.Find("spawn.vehiclecopy")->experimental);
    CHECK(!fx.t.Find("weapon.give")->blocked && !fx.t.Find("weapon.giveall")->blocked);  // HNH : par le don direct
    fx.api.script_object_pin = nullptr;
    fx.api.script_object_unpin = nullptr;
    CHECK(fx.t.Activate("spawn.vehicle")); // No pin API: refuse before script call.
    CHECK(calls == 0 && pins == 0);
    fx.api.script_object_pin = [](std::uint64_t, std::uint64_t*) { return SHVI_OK; };
    fx.api.script_object_unpin = [](std::uint64_t) { return SHVI_OK; };
    CHECK(fx.t.Activate("spawn.vehicle"));
    CHECK(calls == 1 && pins == 1 && args.size() == 13);
    CHECK(args.size() == 13 && args[0] == 0x123456789ABCDEF0ull && args[12] == 0);
    CHECK(Count("VI_CREATE_VEHICLE_ASYNC") == 0);
    VehicleExperimentEnv("");
    CHECK(fx.t.Activate("spawn.vehicle")); // Removing opt-in also prevents an already registered action.
    CHECK(calls == 1);
    VehicleExperimentEnv(previous.c_str());
}

void TestQuaternionNativeCells() {
    Fixture fx;
    const char* name = "_0xAE4D2A87E110B846";
    g_results[H(name)] = {PackXY(0.25f, -0.5f), PackXY(0.75f, -1.0f)};

    const auto result = shvi::nativedb::_UNNAMED::_0xAE4D2A87E110B846(
        0.5f, {1.0f, 2.0f, 3.0f, -4.0f}, {-5.0f, 6.0f, 7.0f, 8.0f});
    const Call* c = Last(name);
    CHECK(c && c->args == (std::vector<std::uint64_t>{
        F(0.5f), PackXY(1.0f, 2.0f), PackXY(3.0f, -4.0f),
        PackXY(-5.0f, 6.0f), PackXY(7.0f, 8.0f)}));
    CHECK(result.x == 0.25f && result.y == -0.5f && result.z == 0.75f && result.w == -1.0f);
}

void TestJasonVehicleRegistration() {
    Fixture fx(true, false);
    constexpr std::uint64_t service = 0x6000, jason = 0x072B3FF4;
    std::uint32_t active = 0, tracked = 0x5678;
    bool staleCache = false;
    int lookups = 0, registrations = 0, finalizations = 0;
    fx.t.SetScriptCall([] { return true; }, [&](std::uint32_t program, std::uint32_t offset,
            const std::uint64_t* args, std::uint32_t argc, std::uint64_t* result, std::uint32_t retc) {
        if (offset == 0x4C5B7) {
            CHECK(program == 0x0E8E47D1 && argc == 4 && args[0] == service && args[1] == jason);
            CHECK(args[2] && args[3] == 0 && retc == 1 && result);
            *reinterpret_cast<std::uint64_t*>(args[2]) = 0x4000;
            *result = 1;
        } else if (offset == 0x6E0BD) {
            ++lookups;
            CHECK(program == 0x08D17348 && argc == 1 && args[0] == 0x4000);
            CHECK(retc == 2 && result);
            result[0] = active ? 0x80000000u : 0;
            result[1] = active ? (staleCache ? 0xB000u : 0x8000u) : 0;
        } else if (offset == 0x6F19F) {
            CHECK(program == 0x08D17348 && argc == 4 && args[0] == 0x4000 && args[1] == 0x80000000);
            CHECK(args[3] && retc == 1 && result);
            *reinterpret_cast<std::uint64_t*>(args[3]) = args[2] + 0x400;
            *result = 1;
        } else if (offset == 0x2756B9) {
            CHECK(program == 0x08D17348 && argc == 1 && retc == 1 && result);
            *result = args[0] + 0x400;
            g_results[H("VI_GET_JASON_VEHICLE_ITEM_SERIAL")] = {args[0] == 0x8400 ? active : 0};
        } else if (offset == 0x612CD5) {
            CHECK(program == 0x08D17348 && argc == 2 && args[0] == 0x4000 && args[1] && result);
            *reinterpret_cast<std::uint64_t*>(args[1]) = 0x10000;
            *result = active ? 1 : 0;
        } else if (offset == 0x81050) {
            CHECK(program == 0xB6CB0CEB && argc == 1 && args[0] == 0x10000 && retc == 1 && result);
            *result = active ? 2 : 0;
        } else if (offset == 0x810A2) {
            CHECK(program == 0xB6CB0CEB && argc == 2 && args[0] == 0x10000 && args[1] < 2 && retc == 8);
            result[0] = 0x80000000;
            result[1] = args[1] == 0 ? 0xB000 : 0x8000;
        } else if (offset == 0x2373F9) {
            CHECK(program == 0x0E8E47D1 && argc == 2 && args[0] == service && args[1] == jason);
            CHECK(retc == 1 && result);
            *result = tracked;
        } else if (offset == 0x3A1A82) {
            ++finalizations;
            CHECK(program == 0x0E8E47D1 && retc == 0 && !result);
            CHECK((std::vector<std::uint64_t>(args, args + argc) == std::vector<std::uint64_t>{
                       service, kVeh.lo, kVeh.hi, 1, 0x1234, 0x80000000, 0x8000, 0x5678, 1}));
        } else {
            CHECK(program == 0x0E8E47D1);
            ++registrations;
            CHECK(offset == 0x3B079C && retc == 0 && !result);
            CHECK((std::vector<std::uint64_t>(args, args + argc) == std::vector<std::uint64_t>{
                       service, kVeh.lo, kVeh.hi, 0, 0, 0, 1, 0, 1, 1, 0, 0, 0, 0x8DDD3E99}));
        }
        return SHVI_OK;
    });
    fx.t.Refresh();
    auto activate = [&] { CHECK(fx.t.Activate("veh.jasonpersonal")); };
    activate();
    CHECK(fx.t.Status().find("Enter the vehicle") != std::string::npos);
    g_results[H("GET_VEHICLE_PED_IS_USING")] = {kVeh.lo, kVeh.hi};
    fx.Frame();
    activate();
    CHECK(fx.t.Status().find("as Jason") != std::string::npos);
    g_results[H("VI_GET_PLAYER_CHARACTER_HASH")] = {jason};
    g_results[H("DOES_ENTITY_EXIST")] = {1};
    g_results[H("VI_GET_JASON_VEHICLE_SERVICE")] = {1};
    activate();
    fx.Frame();
    CHECK(lookups == 0 && registrations == 0);
    g_results[H("VI_GET_JASON_VEHICLE_SERVICE")] = {service};
    fx.Frame();  // Two zero serials must never count as the same registered vehicle.
    CHECK(lookups == 1 && registrations == 1);
    CHECK(Last("DECOR_GET_INT")->args == (std::vector<std::uint64_t>{kVeh.lo, kVeh.hi, 0x45EEBD7D}));
    activate();
    g_results[H("DECOR_GET_INT")] = {0x1234};
    fx.Frame(250);
    CHECK(registrations == 1 && fx.t.Status().find("now this vehicle") == std::string::npos);
    active = 0x1234;
    g_results[H("GET_VEHICLE_PED_IS_USING")] = {};  // Stock registration may eject the player.
    g_results[H("DOES_ENTITY_EXIST")] = {0};
    fx.Frame(250);
    CHECK(finalizations == 0 && fx.t.Status().find("now this vehicle") == std::string::npos);
    tracked = active;  // The stock callback completed after the garage grant.
    fx.Frame(250);
    CHECK(fx.t.Status().find("now this vehicle") != std::string::npos);
    CHECK(Last("VI_GET_JASON_VEHICLE_ITEM_SERIAL")->args[0] == 0x8800);
    g_results[H("GET_VEHICLE_PED_IS_USING")] = {kVeh.lo, kVeh.hi};
    g_results[H("DOES_ENTITY_EXIST")] = {1};
    fx.Frame();
    activate();
    CHECK(registrations == 1 && fx.t.Status().find("already") != std::string::npos);
    // A garage item can already be equipped while the story still tracks the prior car.
    tracked = 0x5678;
    staleCache = true;
    activate();
    CHECK(registrations == 1 && finalizations == 1);
    activate();
    fx.Frame(1050);
    CHECK(registrations == 1 && finalizations == 1 && fx.t.Status().find("now this vehicle") == std::string::npos);
    tracked = active;
    fx.Frame(250);
    CHECK(fx.t.Status().find("now this vehicle") != std::string::npos);
    g_results[H("VI_GET_JASON_VEHICLE_SERVICE")] = {1};
    activate();
    g_results[H("GET_VEHICLE_PED_IS_USING")] = {kVeh.lo, kVeh.hi + 1};
    fx.Frame();
    CHECK(registrations == 1 && fx.t.Status().find("Stay in the selected vehicle") != std::string::npos);
    activate();
    fx.Frame(10000);
    CHECK(fx.t.Status().find("unavailable") != std::string::npos);
    g_results[H("GET_VEHICLE_PED_IS_USING")] = {kVeh.lo, kVeh.hi};
    g_results[H("VI_GET_JASON_VEHICLE_SERVICE")] = {service};
    active = 0x5678;
    fx.Frame();
    activate();
    fx.Frame(10000);
    CHECK(registrations == 2 && fx.t.Status().find("did not confirm") != std::string::npos);
    activate();
    active = 0x1234;
    tracked = 0x89AB;  // A different story operation replaced the original official car.
    fx.Frame(1250);
    CHECK(registrations == 3 && finalizations == 1 && fx.t.Status().find("changed during") != std::string::npos);
}

void TestStatusLine() {
    Fixture fx;
    g_results[H("GET_ENTITY_COORDS")] = {PackXY(1.5f, 2.5f), F(3.5f)};
    g_results[H("GET_ENTITY_SPEED")] = {F(10.0f)};
    fx.Frame();
    CHECK(fx.t.Status().find("X 1.5") != std::string::npos && fx.t.Status().find("36 km/h") != std::string::npos);
}

}  // namespace

// ------------------------------------------------------------------ HNH
// Les espaces d'une somme (« 10 000 $ ») ne se coupent pas en fin de ligne : ici on les ecrit simples.
std::string Somme(std::string s) {
    for (std::size_t k = 1; k + 1 < s.size(); ++k)
        if (s[k] == ' ' && s[k - 1] >= '0' && s[k - 1] <= '9' && (s[k + 1] == '$' || (s[k + 1] >= '0' && s[k + 1] <= '9'))) s.replace(k, 1, "\xC2\xA0");
    return s;
}

// Le noyau imite : un sac, une table de deblocages, des armes. Les memes codes que le vrai (hnh_objets.h).
namespace noyau = shvi::gta6::objets;
struct FauxSac {
    static constexpr std::uint32_t kArgent = 0x7C407083u, kCloneur = 0x80718941u;
    using V = std::vector<std::uint64_t>;
    std::map<std::uint32_t, std::uint32_t> sortes{{kArgent, noyau::kSorteMonnaie}};  // ce que le jeu range parmi les objets
    std::map<std::uint32_t, std::int64_t> sac;
    std::map<std::uint32_t, std::int32_t> etats;  // les deblocages que le jeu connait, et leurs bits
    std::set<std::uint32_t> armes;
    std::vector<std::pair<std::uint32_t, std::int64_t>> enRoute;  // demande, pas encore arrive
    std::int32_t refus = 0, don = 1, refusPassant = 0;
    std::uint32_t numero = 0xC0000001u;  // C0000006 a C0000008 : le sac prete par une mission
    std::int64_t place = -1, surLui = -1;  // ce que le sac peut encore prendre (-1 : tout) ; ce que le passant donnerait (-1 : pas de fiche)
    bool lent = false, muet = false, cree = true;  // cree : le jeu cree le deblocage qui manque
    static std::uint64_t Rend(std::int64_t code) { return static_cast<std::uint64_t>(code); }
    bool Prete() const { return numero - 0xC0000006u < 3; }
    std::int32_t Change(std::uint32_t objet, std::int64_t n) {
        if (refus) return refus;
        if (!sortes.count(objet)) return noyau::kObjetInconnu;
        if (Prete()) return noyau::kSacPrete;
        if (n < 0 && !sac[objet]) return noyau::kRienARetirer;
        if (place >= 0) n = std::min(n, place);
        if (lent) enRoute.emplace_back(objet, n); else sac[objet] = std::max<std::int64_t>(0, sac[objet] + n);
        return noyau::kFait;
    }
    void Arrive() {
        for (const auto& [o, n] : enRoute) sac[o] = std::max<std::int64_t>(0, sac[o] + n);
        enRoute.clear();
    }
    FauxSac() {
        sac[kArgent] = 1500;
        for (const trainer::hnh::Entree& e : trainer::hnh::kCatalogue)
            if (e.voie == trainer::hnh::Voie::kDeblocage) etats[e.cle] = 0;
        auto u = [](std::uint64_t v) { return static_cast<std::uint32_t>(v); };
        auto i = [](std::uint64_t v) { return static_cast<std::int32_t>(v); };
        g_faux[H("HNH_ITEM_ADD")] = [=, this](const V& a) { return Rend(Change(u(a[2]), i(a[3]))); };
        g_faux[H("HNH_ITEM_REMOVE")] = [=, this](const V& a) { return Rend(Change(u(a[2]), -std::int64_t{i(a[3])})); };
        g_faux[H("HNH_ITEM_SET")] = [=, this](const V& a) { return Rend(i(a[3]) == sac[u(a[2])] ? noyau::kDeja : Change(u(a[2]), i(a[3]) - sac[u(a[2])])); };
        g_faux[H("HNH_ITEM_COUNT")] = [=, this](const V& a) { return Rend(sortes.count(u(a[2])) ? sac[u(a[2])] : std::int64_t{noyau::kObjetInconnu}); };
        g_faux[H("HNH_ITEM_TYPE")] = [=, this](const V& a) { return std::uint64_t{sortes.count(u(a[0])) ? sortes[u(a[0])] : 0}; };
        g_faux[H("HNH_ITEM_LIST")] = [=, this](const V& a) {
            std::int32_t n = 0;
            for (const auto& [o, s] : sortes) {
                if (u(a[0]) && s != u(a[0])) continue;
                if (n < i(a[2])) std::memcpy(reinterpret_cast<void*>(static_cast<std::uintptr_t>(a[1] + 4u * static_cast<unsigned>(n))), &o, 4);
                ++n;
            }
            return Rend(n);
        };
        g_faux[H("HNH_UNLOCK_STATE")] = [=, this](const V& a) { return Rend(refus == noyau::kPasPret ? refus : etats.count(u(a[0])) ? etats[u(a[0])] : noyau::kDeblocageInconnu); };
        g_faux[H("HNH_UNLOCK_SET")] = [=, this](const V& a) {
            if (refus) return Rend(refus);
            auto it = etats.find(u(a[0]));
            if (it == etats.end()) {
                if (!cree || i(a[1]) != noyau::kOuvrir || !noyau::SeCree(u(a[0]))) return Rend(noyau::kDeblocageInconnu);
                it = etats.emplace(u(a[0]), 0).first;
            }
            const std::int32_t veut = i(a[1]) == noyau::kOuvrir ? it->second | 6 : i(a[1]) == noyau::kRefermer ? it->second & ~2 : i(a[1]) & 0xFF;
            if (veut == it->second) return Rend(noyau::kDeja);
            it->second = veut;
            return Rend(noyau::kFait);
        };
        g_faux[H("HNH_PED_MONEY_PUT")] = [=, this](const V& a) {
            if (Prete()) return Rend(noyau::kSacPrete);
            if (refusPassant) return Rend(refusPassant);
            surLui = i(a[4]);
            return Rend(noyau::kFait);
        };
        g_faux[H("_0xFAEE8DE190FD4A1A")] = [this](const V&) { return Rend(surLui); };
        g_faux[H("HNH_MONEY_POCKETS")] = [this](const V& a) {
            const std::int64_t v[6] = {numero, sac[kArgent] - 200, 0, 200, 0, 0};
            CHECK(a[3] == 6);
            std::memcpy(reinterpret_cast<void*>(static_cast<std::uintptr_t>(a[2])), v, sizeof(v));
            return Rend(6);
        };
        g_faux[H("HNH_GIVE_ITEM")] = [=, this](const V& a) { if (don == 1 && !muet) armes.insert(u(a[2])); return Rend(don); };
        g_faux[H("HAS_PED_GOT_WEAPON")] = [=, this](const V& a) { return std::uint64_t{armes.count(u(a[2])) ? 1u : 0u}; };
        g_faux[H("_INVENTORY_GET_INVENTORY_ID_FROM_PED")] = [](const V&) { return std::uint64_t{77}; };
        g_faux[H("_INVENTORY_GET_INVENTORY_ITEM_COUNT_WITH_ITEMID")] = [=, this](const V& a) { return Rend(a[0] == 77 ? sac[u(a[1])] : 0); };
    }
};
bool AuJournal(const std::string& mots) {
    for (const std::string& l : g_log) if (l.find(mots) != std::string::npos) return true;
    return false;
}

void TestHnhMoney() {
    Fixture fx(true, false);  // sans les fonctions a l'essai : l'argent n'est pas verrouille, seulement etiquete « NEW »
    FauxSac j;
    j.lent = true;
    const char* const lire = "_INVENTORY_GET_INVENTORY_ITEM_COUNT_WITH_ITEMID";
    const std::uint64_t argent = FauxSac::kArgent;
    auto* f = fx.t.Find("money.10k");
    CHECK(f && fx.t.Usable(*f) && !f->experimental && fx.t.Tag(*f) == "NEW" && fx.t.Tag(*fx.t.Find("money.show")).empty());
    CHECK(fx.t.Activate("money.10k"));
    CHECK(Last("HNH_ITEM_ADD")->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, argent, 10000}));
    CHECK((Last(lire)->args == std::vector<std::uint64_t>{77, argent, 0}));
    CHECK(fx.t.HasNotice() && fx.t.Status() == Somme("Argent : demandé, + 10 000 $…"));
    CHECK(AuJournal("argent : poches avant : sac C0000001, 96F2DE61 = 1300, A1768710 = 0, 545AA73A = 200, 3CC9BCDC = 0, 060676CB = 0 ; pour payer : 1500"));
    fx.Frame(300);
    CHECK(fx.t.Status() == Somme("Argent : demandé, + 10 000 $…"));  // rien n'a encore bouge
    // une seule demande a la fois : « mettre a » compterait deux fois
    CHECK(fx.t.Activate("money.1k") && Count("HNH_ITEM_ADD") == 1 && fx.t.Status().find("attends") != std::string::npos);
    j.Arrive();
    fx.Frame(300);
    CHECK(fx.t.Status() == Somme("Argent : 11 500 $ (avant : 1 500 $).") && AuJournal("argent : poches apres : sac C0000001, 96F2DE61 = 11300,"));
    const int lus = Count(lire);
    fx.Frame(300);
    CHECK(Count(lire) == lus);  // plus rien a relire
    // le montant choisi : ajouter, enlever, mettre a ; le changer ne demande rien
    fx.t.Find("money.amount")->i = 2500;
    CHECK(fx.t.Activate("money.amount") && Count("HNH_ITEM_ADD") == 1);
    auto fait = [&](const char* id, const char* native, const std::string& dit) {
        const bool parti = fx.t.Activate(id) && Last(native)->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, argent, 2500});
        j.Arrive();
        fx.Frame(300);
        return parti && fx.t.Status() == dit;
    };
    CHECK(fait("money.add", "HNH_ITEM_ADD", Somme("Argent : 14 000 $ (avant : 11 500 $).")));
    CHECK(fait("money.remove", "HNH_ITEM_REMOVE", Somme("Argent : 11 500 $ (avant : 14 000 $).")));
    CHECK(fait("money.set", "HNH_ITEM_SET", Somme("Argent : 2 500 $ (avant : 11 500 $).")));
    CHECK(fx.t.Activate("money.set") && fx.t.Status() == "Argent : c'est déjà le cas.");
    // trois secondes sans rien : on le dit, le journal dit quelle voie a echoue, et la demande partie n'est pas refaite
    const std::string rate = Somme("Argent : le don n'est pas passé, tu as toujours 2 500 $ ; "), seul = "recommence près d'un passant, je mettrai la somme sur lui.";
    const int partis = Count("HNH_ITEM_ADD");
    CHECK(AuJournal("argent : voie 1, le sac du jeu : elle a marche, de 1500 a 11500"));
    CHECK(fx.t.Activate("money.1m"));
    j.enRoute.clear();
    for (int k = 0; k < 29; ++k) fx.Frame(100);
    CHECK(fx.t.Status() == Somme("Argent : demandé, + 1 000 000 $…"));
    fx.Frame(200);
    CHECK(fx.t.Status() == rate + seul && Count("HNH_ITEM_ADD") == partis + 1 && Count("HNH_PED_MONEY_PUT") == 0);
    CHECK(AuJournal("argent : voie 1, le sac du jeu : rien n'a change (2500), code 1"));
    // enlever, ou mettre plus bas : l'autre voie ne sait que donner
    CHECK(fx.t.Activate("money.remove"));
    j.enRoute.clear();
    for (int k = 0; k < 31; ++k) fx.Frame(100);
    CHECK(fx.t.Status() == Somme("Argent : rien n'a changé (2 500 $) ; réessaie dans un instant."));
    // un autre personnage pendant l'attente : sa somme ne repond pas pour le premier
    CHECK(fx.t.Activate("money.1k"));
    g_results[H("PLAYER_PED_ID")] = {0x7777, 0x8888};
    const std::string avant = fx.t.Status();
    fx.Frame(300);
    fx.Frame(300);
    CHECK(fx.t.Status() == avant);
    g_results[H("PLAYER_PED_ID")] = {kPed.lo, kPed.hi};
    fx.Frame();
    // chaque refus a sa raison, toutes differentes
    j.enRoute.clear();
    std::set<std::string> dites;
    for (std::int32_t code = noyau::kSacPrete; code <= noyau::kDeja; ++code) CHECK(dites.insert(trainer::hnh::objets::Raison(code)).second);
    // ceux que l'autre voie ne changerait pas sont dits tout de suite
    for (const std::int32_t code : {noyau::kPasDePersonnage, noyau::kHorsBornes, noyau::kRienARetirer}) {
        j.refus = code;
        CHECK(fx.t.Activate("money.1k") && fx.t.Status() == std::string("Argent : ") + trainer::hnh::objets::Raison(code) + ".");
    }
    // le jeu est occupe, ou n'a pas fini de charger : rien n'est parti, on redemande tout seul
    for (const std::int32_t code : {noyau::kPasEnvoye, noyau::kPasPret}) {
        j.refus = code;
        int dons = Count("HNH_ITEM_ADD");
        CHECK(fx.t.Activate("money.1k") && fx.t.Status() == "Argent : le jeu est occupé, je réessaie…" && Count("HNH_ITEM_ADD") == dons + 1);
        fx.Frame(300);
        CHECK(Count("HNH_ITEM_ADD") == dons + 1);
        fx.Frame(300);
        CHECK(Count("HNH_ITEM_ADD") == dons + 2);
        j.refus = 0;
        fx.Frame(500);
        CHECK(fx.t.Status() == Somme("Argent : demandé, + 1 000 $…") && Count("HNH_ITEM_ADD") == dons + 3);
        j.Arrive();
        fx.Frame(300);
        CHECK(fx.t.Status() == Somme("Argent : 3 500 $ (avant : 2 500 $)."));
        j.sac[FauxSac::kArgent] = 2500;
        j.refus = code;
        dons = Count("HNH_ITEM_ADD");
        CHECK(fx.t.Activate("money.1k"));
        for (int k = 0; k < 40; ++k) fx.Frame(100);
        CHECK(fx.t.Status() == rate + seul && Count("HNH_ITEM_ADD") == dons + 7);  // toutes les demi-secondes, trois secondes, puis plus rien
    }
    // tout autre refus : l'autre voie, tout de suite
    for (const std::int32_t code : {noyau::kPasParIci, noyau::kObjetInconnu, noyau::kPasDInventaire, noyau::kAutreJeu}) {
        j.refus = code;
        CHECK(fx.t.Activate("money.1k") && fx.t.Status() == rate + seul);
    }
    g_faux[H("HNH_ITEM_ADD")] = [](const FauxSac::V&) { return std::uint64_t{0}; };  // le garde-fou, ou une faute attrapee
    CHECK(fx.t.Activate("money.1k") && fx.t.Status() == rate + seul && AuJournal("code 0 : le jeu n'a pas répondu"));
    CHECK(Count("HNH_GIVE_ITEM") == 0);  // le don direct ne connait que les armes : l'argent n'y passe plus
    // sur un autre jeu que celui qui a ete lu, la somme se lit encore, rien ne se donne
    for (const char* n : {"HNH_ITEM_ADD", "HNH_ITEM_REMOVE", "HNH_ITEM_SET"}) g_bound.erase(H(n));
    fx.t.Refresh();
    const int dons = Count("HNH_ITEM_ADD");
    CHECK(!fx.t.Activate("money.1k") && !fx.t.Activate("money.set") && Count("HNH_ITEM_ADD") == dons && fx.t.Activate("money.show"));
    for (const auto& [n, s] : std::vector<std::pair<std::int32_t, std::string>>{{0, "0 $"}, {999, "999 $"}, {1000, "1 000 $"}, {-1234567, "-1 234 567 $"}}) {
        j.sac[FauxSac::kArgent] = n;
        CHECK(fx.t.Activate("money.show") && fx.t.Status() == Somme("Argent : " + s + "."));
    }
    // la deuxieme voie : sur la personne la plus proche, jamais sur le joueur ; la somme entiere, par la fonction du noyau
    CHECK(fx.t.Activate("money.passer") && Count("HNH_PED_MONEY_PUT") == 0 && fx.t.Status() == "Argent : personne à côté de toi. Approche-toi d'un passant, puis recommence.");
    const shvi_entity_ref loin{0x51, 1}, pres{0x52, 1};
    g_peds = {kPed, loin, pres};
    g_results[H("IS_PED_HUMAN")] = {1};
    g_faux[H("GET_ENTITY_COORDS")] = [&](const FauxSac::V& a) { return PackXY(a[0] == loin.lo ? 9.0f : a[0] == pres.lo ? 2.0f : 0.0f, 0.0f); };
    fx.t.Find("money.amount")->i = 1000000;
    CHECK(fx.t.Activate("money.passer") && Last("HNH_PED_MONEY_PUT")->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, pres.lo, pres.hi, 1000000}));
    CHECK(fx.t.Status() == Somme("Argent : 1 000 000 $ sur la personne la plus proche. Dépouille-la."));
    j.refusPassant = noyau::kPasEnvoye;
    CHECK(fx.t.Activate("money.passer") && fx.t.Status() == "Argent : cette personne n'a rien pris. Essaie avec une autre.");
    j.refusPassant = noyau::kHorsBornes;
    CHECK(fx.t.Activate("money.passer") && fx.t.Status() == "Argent : ce nombre n'est pas permis.");
    // une seule des fonctions de cette voie manque : la ligne n'existe plus
    for (const char* n : trainer::hnh::objets::kVoieDuPassant) {
        g_bound.erase(H(n));
        fx.t.Refresh();
        CHECK(!fx.t.Activate("money.passer"));
        g_bound.insert(H(n));
    }
    fx.t.Refresh();
    CHECK(Count("SET_PED_MONEY") == 0 && Count("GET_PED_MONEY") == 0);  // cette case-la, le joueur ne la recoit jamais
    trainer::hnh::anglais = true;
    CHECK(fx.t.Activate("money.show") && fx.t.Status() == "Cash: -$1,234,567.");
    trainer::hnh::anglais = false;
}

// Le jeu n'en prend qu'une partie, le joueur depense pendant l'attente, une mission lui prete un autre sac.
void TestHnhMoneyEdges() {
    Fixture fx(true, false);
    FauxSac j;
    auto images = [&](int ms) { for (int k = 0; k < ms / 100; ++k) fx.Frame(100); };
    // une partie : on attend de voir si le reste arrive, puis on dit les deux nombres
    j.place = 400;
    CHECK(fx.t.Activate("money.1k"));
    images(2500);
    CHECK(fx.t.Status() == Somme("Argent : demandé, + 1 000 $…"));
    images(800);
    CHECK(fx.t.Status() == Somme("Argent : 1 900 $ (avant : 1 500 $) : le jeu n'a pris que 400 $ sur les 1 000 $ demandés."));
    CHECK(AuJournal("elle a marche, de 1500 a 1900, 1000 demandes") && Count("HNH_PED_MONEY_PUT") == 0 && Count("HNH_ITEM_ADD") == 1);
    trainer::hnh::anglais = true;
    CHECK(fx.t.Activate("money.1k"));
    images(3300);
    CHECK(fx.t.Status() == "Cash: $2,300 (before: $1,900): the game only took $400 of the $1,000 asked.");
    trainer::hnh::anglais = false;
    // « mettre a » : la meme chose, dans les deux sens
    fx.t.Find("money.amount")->i = 5000;
    CHECK(fx.t.Activate("money.set"));
    images(3300);
    CHECK(fx.t.Status() == Somme("Argent : 2 700 $ (avant : 2 300 $) : le jeu n'a pris que 400 $ sur les 2 700 $ demandés."));
    j.place = -1;
    fx.t.Find("money.amount")->i = 700;
    CHECK(fx.t.Activate("money.set"));
    images(300);
    CHECK(fx.t.Status() == Somme("Argent : 700 $ (avant : 2 700 $)."));
    fx.t.Find("money.amount")->i = 5000;  // enlever plus que ce qu'il a : tout, et rien ne manque
    CHECK(fx.t.Activate("money.remove"));
    images(300);
    CHECK(fx.t.Status() == Somme("Argent : 0 $ (avant : 700 $)."));
    // il depense pendant l'attente : ce n'est pas la reponse du jeu
    j.sac[FauxSac::kArgent] = 1500;
    j.lent = true;
    CHECK(fx.t.Activate("money.1k"));
    images(300);
    j.sac[FauxSac::kArgent] = 1300;
    images(300);
    CHECK(fx.t.Status() == Somme("Argent : demandé, + 1 000 $…"));
    j.Arrive();
    images(100);
    CHECK(fx.t.Status() == Somme("Argent : 2 300 $ (avant : 1 300 $)."));
    j.lent = false;
    // le sac d'une mission : rien ne part, ni par l'autre voie ; la phrase dit quand recommencer
    const std::string mission = "Cette mission te prête un autre sac : recommence quand elle est finie.";
    const shvi_entity_ref pres{0x52, 1};
    g_peds = {kPed, pres};
    g_results[H("IS_PED_HUMAN")] = {1};
    for (const std::uint32_t sac : {0xC0000006u, 0xC0000007u, 0xC0000008u}) {
        j.numero = sac;
        for (const char* id : {"money.1k", "money.add", "money.set", "money.remove", "money.passer"}) CHECK(fx.t.Activate(id) && fx.t.Status() == mission);
    }
    CHECK(j.sac[FauxSac::kArgent] == 2300 && j.surLui == -1);
    images(4000);
    CHECK(fx.t.Status() == mission);  // plus rien n'est attendu, rien ne revient tout seul
    for (const trainer::hnh::Entree& e : trainer::hnh::kCatalogue)
        if (e.rang == trainer::hnh::Rang::kSoins) j.sortes[e.cle] = noyau::kSorteConsommable;
    CHECK(fx.t.Activate("care.health") && fx.t.Status() == "Soins : 0 demandé, 7 non : cette mission te prête un autre sac, recommence quand elle est finie.");
    CHECK(fx.t.Activate("care.take") && fx.t.Status() == mission);
    j.numero = 0xC0000001u;
    CHECK(fx.t.Activate("money.1k"));
    images(300);
    CHECK(fx.t.Status() == Somme("Argent : 3 300 $ (avant : 2 300 $)."));
    // un noyau qui ne connait pas les poches : le don marche, le journal n'en parle pas
    g_bound.erase(H("HNH_MONEY_POCKETS"));
    g_log.clear();
    CHECK(fx.t.Activate("money.1k") && !AuJournal("poches"));
}

// Le portefeuille tel que le noyau le montre : 20 000 $ au plus, sauf quand la limite est enlevee. Le jeu ne range que ce qui tient, et
// refuse tout quand il est plein.
struct FauxPortefeuille : FauxSac {
    static constexpr std::int64_t kSans = shvi::gta6::portefeuille::kSansLimite;
    std::int64_t max = 20000;
    std::int32_t refusLimite = 0;
    std::uint32_t celui = 77;  // le sac qu'il porte
    std::int64_t& Moi() { return sac[kArgent]; }
    std::uint64_t Range(std::int64_t n) {
        const std::int64_t reste = max - Moi();
        if (n > 0 && reste <= 0) return Rend(noyau::kPasEnvoye);
        return Rend(Change(kArgent, n > 0 ? std::min(n, reste) : n));
    }
    FauxPortefeuille() {
        g_faux[H("HNH_ITEM_ADD")] = [this](const V& a) { return Range(static_cast<std::int32_t>(a[3])); };
        g_faux[H("HNH_ITEM_SET")] = [this](const V& a) {
            const std::int64_t n = static_cast<std::int32_t>(a[3]) - Moi();
            return n ? Range(n) : Rend(noyau::kDeja);
        };
        g_faux[H("HNH_WALLET_MAX")] = [this](const V&) { return Rend(max); };
        g_faux[H("HNH_WALLET_LIMIT")] = [this](const V& a) {
            if (refusLimite) return Rend(refusLimite);
            const std::int64_t voulu = a[0] ? kSans : 20000;
            if (voulu == max) return Rend(noyau::kDeja);
            max = voulu;
            return Rend(noyau::kFait);
        };
        g_faux[H("_INVENTORY_GET_INVENTORY_ID_FROM_PED")] = [this](const V&) { return std::uint64_t{celui}; };
        g_faux[H("_INVENTORY_GET_INVENTORY_ITEM_COUNT_WITH_ITEMID")] = [this](const V& a) { return Rend(a[0] == celui ? sac[static_cast<std::uint32_t>(a[1])] : 0); };
    }
};

// « Argent sans limite » : un million passe en entier. Avec la limite : ce qui tient, et la phrase dit pourquoi.
void TestHnhWallet() {
    Fixture fx(true, false);
    FauxPortefeuille j;
    using V = FauxSac::V;
    auto images = [&](int ms) { for (int k = 0; k < ms / 100; ++k) fx.Frame(100); };
    auto& moi = j.Moi();
    auto* sans = fx.t.Find("money.nolimit");
    CHECK(sans && fx.t.Usable(*sans) && sans->mirror && !sans->on && fx.t.Tag(*sans) == "NEW");
    static_assert(trainer::hnh::objets::kSansLimite == FauxPortefeuille::kSans && trainer::hnh::objets::kLimiteDuJeu == shvi::gta6::portefeuille::kDuJeu);  // les memes nombres des deux cotes
    const std::string coche = " Coche « Argent sans limite ».", plein = "Ton portefeuille est plein : 20 000 $ au plus";
    // un million, le portefeuille presque vide : une seule demande, entiere ; ce qui tient arrive, le reste est dit
    CHECK(fx.t.Activate("money.1m") && Last("HNH_ITEM_ADD")->args == (V{kPed.lo, kPed.hi, FauxSac::kArgent, 1000000}));
    images(300);
    CHECK(fx.t.Status() == Somme("Argent : 20 000 $ (avant : 1 500 $). Ton portefeuille est plein : 981 500 $ n'ont pas pu entrer." + coche));
    CHECK(AuJournal("elle a marche, de 1500 a 20000, 1000000 demandes"));
    // plein : rien ne part, ni vers le jeu ni vers un passant
    const shvi_entity_ref pres{0x52, 1};
    g_peds = {kPed, pres};
    g_results[H("IS_PED_HUMAN")] = {1};
    const int dons = Count("HNH_ITEM_ADD");
    fx.t.Find("money.amount")->i = 1000000;
    for (const char* id : {"money.1k", "money.1m", "money.add", "money.set"}) CHECK(fx.t.Activate(id) && fx.t.Status() == Somme(plein + ". Rien n'a été ajouté." + coche));
    CHECK(fx.t.Activate("money.passer") && fx.t.Status() == Somme(plein + ". Tu ne pourrais pas prendre cette somme." + coche));
    images(4000);
    CHECK(Count("HNH_ITEM_ADD") == dons && Count("HNH_ITEM_SET") == 0 && Count("HNH_PED_MONEY_PUT") == 0 && moi == 20000);
    trainer::hnh::anglais = true;
    CHECK(fx.t.Activate("money.1k") && fx.t.Status() == "Your wallet is full: $20,000 at most. Nothing was added. Tick \"No money limit\".");
    CHECK(fx.t.Activate("money.passer") && fx.t.Status() == "Your wallet is full: $20,000 at most. You could not take that money. Tick \"No money limit\".");
    trainer::hnh::anglais = false;
    // enlever marche toujours ; « mettre a » plus bas aussi
    fx.t.Find("money.amount")->i = 5000;
    CHECK(fx.t.Activate("money.remove"));
    images(300);
    CHECK(fx.t.Status() == Somme("Argent : 15 000 $ (avant : 20 000 $)."));
    // rempli pendant que le jeu etait occupe : la phrase juste, personne n'est cherche
    moi = 19500;
    j.refus = noyau::kPasEnvoye;
    CHECK(fx.t.Activate("money.1k") && fx.t.Status() == "Argent : le jeu est occupé, je réessaie…");
    moi = 20000;
    images(4000);
    CHECK(fx.t.Status() == Somme(plein + "." + coche) && Count("HNH_PED_MONEY_PUT") == 0);
    // le jeu refuse, il reste 500 $ de place : un passant n'en recoit pas plus
    moi = 19500;
    CHECK(fx.t.Activate("money.1k"));
    images(4000);
    CHECK(Count("HNH_PED_MONEY_PUT") == 1 && Last("HNH_PED_MONEY_PUT")->args[4] == 500 && fx.t.Status().find(Somme("j'ai mis 500 $")) != std::string::npos);
    j.refus = 0;
    moi = 15000;
    images(300);
    // cochee : un million d'un coup
    CHECK(fx.t.Set("money.nolimit", true) && sans->on && Last("HNH_WALLET_LIMIT")->args == V{1} && moi == 15000);
    CHECK(fx.t.Status() == Somme("Argent sans limite : jusqu'à 999 999 999 $. Garde-la cochée, sinon le jeu ramène ton argent à 20 000 $ en rechargeant."));
    const int avant = Count("HNH_ITEM_ADD");
    CHECK(fx.t.Activate("money.1m") && Count("HNH_ITEM_ADD") == avant + 1 && Last("HNH_ITEM_ADD")->args[3] == 1000000);
    images(300);
    CHECK(fx.t.Status() == Somme("Argent : 1 015 000 $ (avant : 15 000 $).") && moi == 1015000 && Count("HNH_ITEM_ADD") == avant + 1);
    // decocher avec plus que la limite du jeu : prevenu d'abord, rien ne change ; la deuxieme fois le fait
    CHECK(fx.t.Set("money.nolimit", false) && sans->on && j.max == FauxPortefeuille::kSans && moi == 1015000);
    CHECK(fx.t.Status() == Somme("Un de tes héros a 1 015 000 $. Sans cette case, le jeu n'en gardera que 20 000 $ en rechargeant. Décoche encore une fois pour le faire quand même…"));
    // decochee : l'argent reste, et ce que le jeu en fera est dit
    CHECK(fx.t.Set("money.nolimit", false) && !sans->on && j.max == 20000 && moi == 1015000);
    CHECK(fx.t.Status() == Somme("Limite remise : 20 000 $. Tes 1 015 000 $ restent, mais le jeu les ramènera à 20 000 $ au prochain chargement : dépense-les, ou recoche."));
    CHECK(fx.t.Activate("money.1k") && fx.t.Status() == Somme(plein + ". Rien n'a été ajouté." + coche) && moi == 1015000);
    trainer::hnh::anglais = true;
    CHECK(fx.t.Set("money.nolimit", true) && fx.t.Status() == "No money limit: up to $999,999,999. Keep it ticked, or the game cuts your cash to $20,000 when it loads.");
    CHECK(fx.t.Set("money.nolimit", false) && sans->on &&
          fx.t.Status() == "One of your heroes has $1,015,000. Without this box, the game will keep only $20,000 when it loads. Untick it again to do it anyway…");
    CHECK(fx.t.Set("money.nolimit", false) && !sans->on &&
          fx.t.Status() == "Limit back: $20,000. Your $1,015,000 stay, but the game will cut them to $20,000 at the next load: spend them, or tick again.");
    trainer::hnh::anglais = false;
    moi = 700;
    CHECK(fx.t.Set("money.nolimit", true) && fx.t.Set("money.nolimit", false) && fx.t.Status() == Somme("Limite remise : 20 000 $ au plus dans ton portefeuille."));
    // tout en haut : le plus grand nombre permis, et plus rien a cocher
    j.max = FauxPortefeuille::kSans;
    moi = FauxPortefeuille::kSans;
    CHECK(fx.t.Activate("money.1k") && fx.t.Status() == Somme("Ton portefeuille est plein : 999 999 999 $ au plus. Rien n'a été ajouté."));
    moi = 700;
    // la case suit le jeu, pas le contraire : sans choix garde, elle ne demande rien
    const int choix = Count("HNH_WALLET_LIMIT");
    images(2200);
    CHECK(sans->on);
    j.max = 20000;
    images(2200);
    CHECK(!sans->on && Count("HNH_WALLET_LIMIT") == choix);
    // le jeu ne veut pas : la case reste comme elle etait, et c'est dit
    j.refusLimite = noyau::kPasPret;
    CHECK(fx.t.Set("money.nolimit", true) && !sans->on && fx.t.Status() == std::string("Portefeuille : ") + trainer::hnh::objets::Raison(noyau::kPasPret) + ".");
    j.refusLimite = noyau::kPasEnvoye;
    CHECK(fx.t.Set("money.nolimit", true) && !sans->on && fx.t.Status() == "Portefeuille : le jeu ne veut pas, sa limite n'a pas changé.");
    // un noyau, ou un jeu, sans cette limite : les deux cases n'existent pas, l'argent marche comme avant
    for (const char* n : {"HNH_WALLET_LIMIT", "HNH_WALLET_MAX"}) g_bound.erase(H(n));
    fx.t.Refresh();
    CHECK(!fx.t.Activate("money.nolimit") && !fx.t.Activate("money.full"));
    moi = 19900;
    CHECK(fx.t.Activate("money.1k"));
    images(3300);
    CHECK(fx.t.Status() == Somme("Argent : 20 000 $ (avant : 19 900 $) : le jeu n'a pris que 100 $ sur les 1 000 $ demandés."));
}

// « Argent toujours plein » : la somme remonte d'elle-meme, une demande a la fois.
void TestHnhWalletFull() {
    Fixture fx(true, false);
    FauxPortefeuille j;
    auto images = [&](int ms) { for (int k = 0; k < ms / 100; ++k) fx.Frame(100); };
    auto& moi = j.Moi();
    auto* plein = fx.t.Find("money.full");
    CHECK(plein && fx.t.Usable(*plein) && !plein->mirror && fx.t.Tag(*plein) == "NEW");
    images(3000);
    CHECK(Count("HNH_ITEM_ADD") == 0);  // decochee : rien ne part tout seul
    CHECK(fx.t.Set("money.full", true) && Last("HNH_ITEM_ADD")->args[3] == 18500 && moi == 20000);
    images(3000);
    CHECK(Count("HNH_ITEM_ADD") == 1);  // plein : rien a demander
    moi -= 4000;  // il achete
    images(1000);
    CHECK(moi == 20000 && Count("HNH_ITEM_ADD") == 2 && Last("HNH_ITEM_ADD")->args[3] == 4000 && AuJournal("argent toujours plein : de 16000 a 20000, code 1"));
    // un jeu lent : une seule demande en route
    j.lent = true;
    moi = 12000;
    images(1000);
    CHECK(Count("HNH_ITEM_ADD") == 3 && Last("HNH_ITEM_ADD")->args[3] == 8000);
    images(1500);
    CHECK(Count("HNH_ITEM_ADD") == 3);
    fx.Frame(60000);  // une minute de pause : le don arrive encore, on n'en demande pas un deuxieme
    images(300);
    CHECK(Count("HNH_ITEM_ADD") == 3);
    j.Arrive();
    images(1000);
    CHECK(moi == 20000 && Count("HNH_ITEM_ADD") == 3);
    moi = 15000;
    images(1000);
    CHECK(Count("HNH_ITEM_ADD") == 4);
    j.enRoute.clear();  // celle-ci s'est perdue : une autre, trois secondes plus tard
    images(4000);
    CHECK(Count("HNH_ITEM_ADD") == 5);
    j.Arrive();
    images(1000);
    CHECK(moi == 20000 && Count("HNH_ITEM_ADD") == 5);
    j.lent = false;
    // le jeu est occupe : pas plus d'un essai toutes les trois secondes
    j.refus = noyau::kPasEnvoye;
    moi = 10000;
    images(1000);
    const int essais = Count("HNH_ITEM_ADD");
    images(1500);
    CHECK(essais == 6 && Count("HNH_ITEM_ADD") == essais);
    j.refus = 0;
    images(3000);
    CHECK(moi == 20000);
    // le sac d'une mission : on n'y touche pas
    int dons = Count("HNH_ITEM_ADD");
    j.celui = 0xC0000007u;
    moi = 0;
    images(4000);
    CHECK(Count("HNH_ITEM_ADD") == dons);
    j.celui = 77;
    images(1000);
    CHECK(moi == 20000);
    // sans limite : jusqu'a la plus grosse somme vue depuis que la case est cochee
    CHECK(fx.t.Set("money.nolimit", true));
    moi = 1015000;
    images(1000);
    moi = 900000;
    images(1000);
    CHECK(moi == 1015000 && Last("HNH_ITEM_ADD")->args[3] == 115000);
    // l'autre heros a son sac : ses 20 000 $, pas le million du premier
    j.celui = 78;
    moi = 300;
    images(1000);
    CHECK(moi == 20000);
    // un don demande a la main attend sa reponse : la case ne s'en mele pas
    j.lent = true;
    fx.t.Find("money.amount")->i = 5000;
    CHECK(fx.t.Activate("money.remove"));
    dons = Count("HNH_ITEM_ADD");
    images(200);
    CHECK(Count("HNH_ITEM_ADD") == dons);
    j.enRoute.clear();
    images(4000);
    j.lent = false;
    // decochee : plus rien ne part
    CHECK(fx.t.Set("money.full", false));
    dons = Count("HNH_ITEM_ADD");
    moi = 100;
    images(4000);
    CHECK(moi == 100 && Count("HNH_ITEM_ADD") == dons);
}

// Le don d'argent ne passe pas : la somme va d'elle-meme sur la personne la plus proche, et on dit quand elle est prise.
void TestHnhMoneyOtherWay() {
    Fixture fx(true, false);
    FauxSac j;
    const char* const lire = "_INVENTORY_GET_INVENTORY_ITEM_COUNT_WITH_ITEMID";
    const shvi_entity_ref loin{0x51, 1}, pres{0x52, 1}, heros{0x53, 1}, chien{0x54, 1}, mort{0x55, 1}, mission{0x56, 1};
    g_peds = {kPed, loin, chien, mort, mission, pres, heros};
    g_faux[H("GET_ENTITY_COORDS")] = [&](const FauxSac::V& a) { return PackXY(a[0] == loin.lo ? 9.0f : a[0] == pres.lo ? 2.0f : a[0] == kPed.lo ? 0.0f : 1.0f, 0.0f); };
    g_faux[H("IS_PED_HUMAN")] = [&](const FauxSac::V& a) { return std::uint64_t{a[0] != chien.lo}; };
    g_results[H("VI_GET_SECONDARY_PLAYER_PED")] = {heros.lo, heros.hi};
    g_results[H("DOES_ENTITY_EXIST")] = {1};
    g_faux[H("IS_PED_DEAD_OR_DYING")] = [&](const FauxSac::V& a) { return std::uint64_t{a[0] == mort.lo}; };
    g_faux[H("IS_ENTITY_A_MISSION_ENTITY")] = [&](const FauxSac::V& a) { return std::uint64_t{a[0] == mission.lo}; };
    j.refus = noyau::kPasParIci;
    // ni l'animal, ni l'autre heros, ni un mort, ni quelqu'un d'une mission : le passant le plus proche
    CHECK(fx.t.Activate("money.10k") && Last("HNH_PED_MONEY_PUT")->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, pres.lo, pres.hi, 10000}));
    CHECK(fx.t.Status() == Somme("Argent : le don n'est pas passé, tu as toujours 1 500 $ ; j'ai mis 10 000 $ sur la personne la plus proche : dépouille-la."));
    CHECK(AuJournal("argent : voie 2, sur un passant : 10000 poses"));
    j.sac[FauxSac::kArgent] = 1200;  // il depense, puis il ramasse 18 $ sur quelqu'un d'autre : ce n'est pas la somme (sa partie du 29 decembre)
    fx.Frame(600);
    j.sac[FauxSac::kArgent] = 1218;
    fx.Frame(600);
    CHECK(!AuJournal("poses, prise") && fx.t.Status().find("dépouille-la") != std::string::npos);
    j.sac[FauxSac::kArgent] = 11200;  // le jeu laisse la somme ecrite sur la fiche du passant
    fx.Frame(600);
    CHECK(fx.t.Status() == Somme("Argent : 11 200 $ (avant : 1 200 $).") && AuJournal("voie 2, sur un passant : 10000 poses, prise (sur lui maintenant : 10000), de 1200 a 11200"));
    // « mettre a » : ce qui manque, en entier
    fx.t.Find("money.amount")->i = 20000;
    CHECK(fx.t.Activate("money.set") && Last("HNH_PED_MONEY_PUT")->args[4] == 8800);
    fx.t.Find("money.amount")->i = 1000000;
    CHECK(fx.t.Activate("money.set") && Last("HNH_PED_MONEY_PUT")->args[4] == 988800 && fx.t.Status().find(Somme("j'ai mis 988 800 $")) != std::string::npos);
    fx.t.Find("money.amount")->i = 100;
    const int poses = Count("HNH_PED_MONEY_PUT");
    CHECK(fx.t.Activate("money.set") && Count("HNH_PED_MONEY_PUT") == poses && fx.t.Status() == Somme("Argent : rien n'a changé (11 200 $) ; réessaie dans un instant."));
    // la voie 1 etait partie et arrive peut-etre en retard : la fiche ne permet pas de trancher, le journal le dit
    j.refus = 0;
    j.lent = true;
    CHECK(fx.t.Activate("money.1k"));
    for (int k = 0; k < 11; ++k) fx.Frame(300);
    CHECK(Count("HNH_PED_MONEY_PUT") == poses + 1 && fx.t.Status().find("dépouille-la") != std::string::npos);
    j.Arrive();
    fx.Frame(600);
    CHECK(fx.t.Status() == Somme("Argent : 12 200 $ (avant : 11 200 $).") && AuJournal("1000 poses, prise, ou la voie 1 en retard"));
    // le jeu ne prend pas non plus la somme sur le passant ; et apres deux minutes, plus rien n'est relu
    j.refus = noyau::kPasParIci;
    CHECK(fx.t.Activate("money.1k"));
    fx.Frame(119000);
    const int lus = Count(lire);
    fx.Frame(2000);
    CHECK(Count(lire) == lus + 1);
    fx.Frame(2000);
    CHECK(Count(lire) == lus + 1);
    j.refusPassant = noyau::kPasEnvoye;
    CHECK(fx.t.Activate("money.1k") && fx.t.Status().find("n'a pas marché non plus") != std::string::npos && AuJournal("1000 refuses par le jeu, code -7"));
    // le noyau ne connait pas cette voie : aucune promesse
    g_bound.erase(H("HNH_PED_MONEY_PUT"));
    CHECK(fx.t.Activate("money.1k") && fx.t.Status() == Somme("Argent : le don n'est pas passé, tu as toujours 12 200 $ ; réessaie dans un instant."));
    // la limite du jeu revient entre-temps : son portefeuille est plein avant la fin, et c'est bien la somme
    g_bound.insert(H("HNH_PED_MONEY_PUT"));
    j.refusPassant = 0;
    std::int64_t maximum = 1000000;
    g_faux[H("HNH_WALLET_MAX")] = [&maximum](const FauxSac::V&) { return static_cast<std::uint64_t>(maximum); };
    CHECK(fx.t.Activate("money.10k") && Last("HNH_PED_MONEY_PUT")->args[4] == 10000);
    maximum = 20000;
    j.sac[FauxSac::kArgent] = 20000;
    fx.Frame(600);
    CHECK(AuJournal("10000 poses, prise (sur lui maintenant : 10000), de 12200 a 20000"));
    CHECK(Count("SET_PED_MONEY") == 0 && Count("GET_PED_MONEY") == 0);
}

// Une pause du jeu juste apres la demande : ce temps-la ne compte pas. La deuxieme facon ne part pas pendant que la premiere arrive encore,
// sinon la somme compterait deux fois.
void TestHnhMoneyPause() {
    Fixture fx(true, false);
    FauxSac j;
    g_peds = {kPed, {0x52, 1}};
    g_results[H("IS_PED_HUMAN")] = {1};
    g_results[H("DOES_ENTITY_EXIST")] = {1};
    j.lent = true;
    CHECK(fx.t.Activate("money.1k") && Count("HNH_ITEM_ADD") == 1);
    fx.Frame(100);
    fx.Frame(60000);  // une minute dans le menu pause du jeu
    for (int k = 0; k < 28; ++k) fx.Frame(100);
    CHECK(Count("HNH_PED_MONEY_PUT") == 0);
    j.Arrive();
    fx.Frame(100);
    CHECK(fx.t.Status() == Somme("Argent : 2 500 $ (avant : 1 500 $).") && Count("HNH_PED_MONEY_PUT") == 0 && Count("HNH_ITEM_ADD") == 1);
    // sans pause : trois secondes de jeu, puis la deuxieme facon
    CHECK(fx.t.Activate("money.1k"));
    for (int k = 0; k < 29; ++k) fx.Frame(100);
    CHECK(Count("HNH_PED_MONEY_PUT") == 0);
    fx.Frame(100);
    CHECK(Count("HNH_PED_MONEY_PUT") == 1);
}

void TestHnhTools() {
    Fixture fx(true, false);
    FauxSac j;
    const std::uint32_t cloneur = FauxSac::kCloneur;
    auto* f = fx.t.Find("tool.cloner");
    CHECK(f && f->label == "Key cloner" && trainer::hnh::Fr(f->label) == "Cloneur de clés" && f->mirror && fx.t.Tag(*f) == "NEW");
    // la case montre l'etat du jeu : une mission peut le changer
    fx.Frame(2100);
    CHECK(!f->on);
    j.etats[cloneur] = 6;
    fx.Frame(100);
    CHECK(!f->on);
    fx.Frame(2000);
    CHECK(f->on && Count("HNH_UNLOCK_SET") == 0);
    j.etats[cloneur] = 0x10;  // ferme, cache, un autre bit a garder
    fx.Frame(2100);
    CHECK(!f->on);
    CHECK(fx.t.Set("tool.cloner", true) && f->on && j.etats[cloneur] == 0x16 && fx.t.Status() == "Cloneur de clés : débloqué.");
    CHECK(Last("HNH_UNLOCK_SET")->args == (std::vector<std::uint64_t>{cloneur, 1}) && Count("HNH_ITEM_ADD") == 0);  // pas un objet dans ce jeu
    CHECK(fx.t.Set("tool.cloner", true) && f->on && fx.t.Status() == "Cloneur de clés : c'est déjà le cas.");
    CHECK(fx.t.Set("tool.cloner", false) && !f->on && j.etats[cloneur] == 0x14 && fx.t.Status() == "Cloneur de clés : verrouillé.");
    // remettre comme avant : l'etat exact, et rien la deuxieme fois
    CHECK(fx.t.Activate("unlock.undo") && j.etats[cloneur] == 0x10 && fx.t.Status() == "Remis comme avant : 1 sur 1.");
    CHECK(Last("HNH_UNLOCK_SET")->args == (std::vector<std::uint64_t>{cloneur, 0x110}));
    CHECK(fx.t.Activate("unlock.undo") && fx.t.Status().rfind("Rien à remettre", 0) == 0);
    // le jeu en fait aussi un objet : il le donne une fois, et le reprend
    j.sortes[cloneur] = noyau::kSorteOutils;
    CHECK(fx.t.Set("tool.cloner", true) && f->on && j.sac[cloneur] == 1 && fx.t.Set("tool.cloner", true) && j.sac[cloneur] == 1);
    CHECK(fx.t.Set("tool.cloner", false) && !f->on && j.sac[cloneur] == 0);
    CHECK(fx.t.Set("tool.cloner", true) && fx.t.Activate("unlock.undo") && j.sac[cloneur] == 0 && j.etats[cloneur] == 0x10);
    j.sac[cloneur] = 1;  // il l'avait deja : l'eteindre puis tout remettre le lui rend
    CHECK(fx.t.Set("tool.cloner", false) && j.sac[cloneur] == 0 && fx.t.Activate("unlock.undo") && j.sac[cloneur] == 1);
    // debloque, mais pas dans le sac alors que c'est aussi un objet : l'outil n'est pas la
    j.etats[cloneur] = 6;
    j.sac[cloneur] = 0;
    fx.Frame(2100);
    CHECK(!f->on);
    j.sac[cloneur] = 1;
    fx.Frame(2100);
    CHECK(f->on);
    j.etats[cloneur] = 4;  // et dans le sac sans etre debloque : non plus
    fx.Frame(2100);
    CHECK(!f->on);
    // le deblocage n'existe pas encore : le jeu le cree, et « comme avant » le referme
    CHECK(fx.t.Activate("unlock.undo"));
    j.sac[cloneur] = 0;
    j.etats.erase(cloneur);
    CHECK(fx.t.Set("tool.cloner", true) && f->on && j.sac[cloneur] == 1 && j.etats[cloneur] == 6 && fx.t.Status() == "Cloneur de clés : débloqué.");
    fx.Frame(2100);
    CHECK(f->on && fx.t.Activate("unlock.undo") && fx.t.Status() == "Remis comme avant : 1 sur 1." && j.etats[cloneur] == 0 && j.sac[cloneur] == 0);
    CHECK(Last("HNH_UNLOCK_SET")->args == (std::vector<std::uint64_t>{cloneur, 0x100}));
    // l'objet sans le deblocage : l'eteindre enleve l'objet
    j.etats.erase(cloneur);
    j.sac[cloneur] = 1;
    CHECK(fx.t.Set("tool.cloner", false) && !f->on && j.sac[cloneur] == 0 && fx.t.Status() == "Cloneur de clés : enlevé de ton sac." && fx.t.Activate("unlock.undo"));
    // le sac d'une mission : debloque, mais l'objet ne s'y met pas ; et « comme avant » n'oublie rien
    j.sac[cloneur] = 0;
    j.numero = 0xC0000006u;
    CHECK(fx.t.Set("tool.cloner", true) && !f->on && j.sac[cloneur] == 0 && fx.t.Status() == "Cette mission te prête un autre sac : recommence quand elle est finie.");
    j.numero = 0xC0000001u;
    CHECK(fx.t.Set("tool.cloner", true) && f->on && j.sac[cloneur] == 1);
    j.numero = 0xC0000006u;
    CHECK(fx.t.Activate("unlock.undo") && j.sac[cloneur] == 1 &&
          fx.t.Status() == "Remis comme avant : 0 sur 1 ; le reste : cette mission te prête un autre sac, recommence quand elle est finie.");
    j.numero = 0xC0000001u;
    CHECK(fx.t.Activate("unlock.undo") && j.sac[cloneur] == 0 && fx.t.Status() == "Remis comme avant : 1 sur 1.");
    // le jeu ne le cree pas : la case retombe, la raison est dite, et l'objet seul n'est pas donne pour rien
    j.etats.erase(cloneur);
    j.cree = false;
    CHECK(fx.t.Set("tool.cloner", true) && !f->on && j.sac[cloneur] == 0 && fx.t.Status() == "Cloneur de clés : le jeu ne connaît pas ce déblocage.");
    j.cree = true;
    j.sortes.erase(cloneur);
    j.etats[cloneur] = 0;
    j.refus = noyau::kPasPret;
    CHECK(fx.t.Set("tool.cloner", true) && !f->on && fx.t.Status() == "Cloneur de clés : le jeu n'a pas fini de charger.");
    CHECK(fx.t.Set("tool.cloner", false) && !f->on && fx.t.Status() == "Cloneur de clés : le jeu n'a pas fini de charger.");  // rien n'a ete verrouille
    j.refus = 0;
    // tous d'un coup
    CHECK(fx.t.Activate("tool.all") && fx.t.Status() == "Outils : 5 débloqués." && fx.t.Activate("tool.all") && fx.t.Status() == "Outils : 0 débloqué, 5 l'étaient déjà.");
    fx.Frame(2100);
    for (const char* id : {"tool.cloner", "tool.snapgun", "tool.slimjim", "tool.cutoff", "tool.jammer"}) CHECK(fx.t.Find(id)->on && fx.t.Find(id)->mirror);
    CHECK(fx.t.Activate("unlock.undo") && fx.t.Status() == "Remis comme avant : 5 sur 5.");
    for (const auto& [cle, bits] : j.etats) CHECK(bits == 0);
    // les cases dans l'ordre du catalogue : chacune son outil
    const std::vector<std::pair<const char*, const char*>> noms = {{"tool.cloner", "tool_key_cloner"}, {"tool.snapgun", "tool_snap_gun"}, {"tool.slimjim", "tool_slim_jim"},
                                                                  {"tool.cutoff", "tool_cutoff_tool"}, {"tool.jammer", "tool_dyepack_jammer"}};
    for (const auto& [id, nom] : noms) CHECK(fx.t.Set(id, true) && Last("HNH_UNLOCK_SET")->args[0] == trainer::HashName32(nom));
}

// « Debloque » ne se dit que si l'etat relu le montre : sinon on attend trois secondes, puis on dit ce qui est vrai.
void TestHnhToolsReadBack() {
    Fixture fx(true, false);
    FauxSac j;
    const std::uint32_t cloneur = FauxSac::kCloneur;
    auto* f = fx.t.Find("tool.cloner");
    g_faux[H("HNH_UNLOCK_SET")] = [](const FauxSac::V&) { return std::uint64_t{1}; };  // pris, mais l'etat ne bouge pas encore
    CHECK(fx.t.Set("tool.cloner", true) && f->on && fx.t.Status() == "Cloneur de clés : demandé…");
    fx.Frame(600);
    CHECK(f->on && fx.t.Status() == "Cloneur de clés : demandé…");
    j.etats[cloneur] = 6;
    fx.Frame(600);
    CHECK(f->on && fx.t.Status() == "Cloneur de clés : débloqué.");
    CHECK(fx.t.Set("tool.cloner", false) && !f->on && fx.t.Status() == "Cloneur de clés : demandé…");
    for (int k = 0; k < 7; ++k) fx.Frame(500);
    CHECK(f->on && fx.t.Status() == "Cloneur de clés : demandé, mais rien n'a changé.");  // la case revient a ce que dit le jeu
    j.etats[cloneur] = 0;
    CHECK(fx.t.Activate("tool.all") && fx.t.Status() == "Outils : 0 débloqué, 5 demandés…");
    fx.Frame(600);
    j.etats[cloneur] = 6;
    for (int k = 0; k < 6; ++k) fx.Frame(500);
    CHECK(fx.t.Status() == "Outils : 1 débloqué sur 5." && f->on && !fx.t.Find("tool.jammer")->on);
    // un objet du sac met un instant a arriver
    j.etats[cloneur] = 6;
    j.sortes[cloneur] = noyau::kSorteOutils;
    j.lent = true;
    CHECK(fx.t.Set("tool.cloner", true) && fx.t.Status() == "Cloneur de clés : demandé…");
    j.Arrive();
    fx.Frame(600);
    CHECK(f->on && fx.t.Status() == "Cloneur de clés : débloqué.");
    // un autre personnage pendant l'attente : plus rien n'est attendu
    CHECK(fx.t.Set("tool.cloner", false));
    g_results[H("PLAYER_PED_ID")] = {0x7777, 0x8888};
    const std::string avant = fx.t.Status();
    for (int k = 0; k < 8; ++k) fx.Frame(500);
    CHECK(fx.t.Status() == avant);
}

// Les objets ranges avec les armes, et les armes : le don direct, puis on regarde s'ils sont arrives.
void TestHnhWeapons() {
    using namespace trainer::hnh;
    Fixture fx(true, false);
    FauxSac j;
    const auto porter = Choix(Rang::kOutils, Voie::kArme);
    const auto armes = Choix(Rang::kArmes, Voie::kArme);
    CHECK(fx.t.Find("tool.carry")->options.size() == porter.size() && fx.t.Find("weapon.equip")->options.size() == armes.size() && armes.size() >= 80);
    for (std::size_t n = 0; n < porter.size(); ++n) {
        fx.t.Find("tool.carry")->i = static_cast<int>(n);
        CHECK(fx.t.Activate("tool.give") && fx.t.Status() == std::string(porter[n]->fr) + " : demandé…");
        CHECK(Last("HNH_GIVE_ITEM")->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, porter[n]->cle, 0, 1}));
        fx.Frame(600);
        CHECK(fx.t.Status() == std::string(porter[n]->fr) + " : dans le sac.");
    }
    j.muet = true;  // demande, jamais arrive
    fx.t.Find("weapon.equip")->i = 0;
    fx.t.Find("weapon.givecount")->i = 2;
    CHECK(fx.t.Activate("weapon.give") && Last("HNH_GIVE_ITEM")->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, armes[0]->cle, 0, 2}));
    fx.Frame(600);
    CHECK(fx.t.Status() == "Pistolet Klose K17 : demandé…");
    fx.Frame(4500);
    CHECK(fx.t.Status() == "Pistolet Klose K17 : demandé, mais rien n'est arrivé dans le sac.");
    j.muet = false;
    j.don = 0;
    CHECK(fx.t.Activate("weapon.give") && fx.t.Status() == "Pistolet Klose K17 : le jeu a refusé.");
    j.don = -1;
    CHECK(fx.t.Activate("weapon.give") && fx.t.Status() == "Pistolet Klose K17 : la demande n'est pas partie.");
    j.don = 1;
    const int avant = Count("HNH_GIVE_ITEM"), nb = static_cast<int>(armes.size());
    CHECK(fx.t.Activate("weapon.giveall") && Count("HNH_GIVE_ITEM") == avant + nb && fx.t.Status() == "Armes : " + std::to_string(nb) + " demandées sur " + std::to_string(nb) + "…");
    j.armes.erase(armes[3]->cle);  // une n'est pas venue
    fx.Frame(600);
    CHECK(fx.t.Status().find("demandées") != std::string::npos);
    fx.Frame(4500);
    CHECK(fx.t.Status() == "Armes : " + std::to_string(nb - 1) + " dans le sac sur " + std::to_string(nb) + ".");
    const int vues = Count("HAS_PED_GOT_WEAPON");
    fx.Frame(600);
    CHECK(Count("HAS_PED_GOT_WEAPON") == vues && Count("VI_GIVE_ITEM_TO_PED_ASYNC") == 0);
    // si le jeu dit que ce n'est pas une arme mais un objet du sac, le don passe par le sac : le don direct le refuserait
    fx.t.Find("tool.carry")->i = 0;
    j.sortes[porter[0]->cle] = noyau::kSorteOutils;
    const int directs = Count("HNH_GIVE_ITEM");
    CHECK(fx.t.Activate("tool.give") && Count("HNH_GIVE_ITEM") == directs && Last("HNH_ITEM_ADD")->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, porter[0]->cle, 1}));
    fx.Frame(600);
    CHECK(fx.t.Status() == std::string(porter[0]->fr) + " : dans le sac.");
    g_results[H("IS_WEAPON_VALID")] = {1};
    CHECK(fx.t.Activate("tool.give") && Count("HNH_GIVE_ITEM") == directs + 1);
    fx.t.Find("weapon.equip")->i = 5;
    CHECK(fx.t.Activate("weapon.equip") && Last("SET_CURRENT_PED_WEAPON")->args[2] == armes[5]->cle);
    // les munitions : la fonction du jeu, sorte par sorte
    const auto sortes = Choix(Rang::kMunitions, Voie::kMunitions);
    CHECK(fx.t.Activate("ammo.all") && Count("SET_PED_AMMO_BY_TYPE") == static_cast<int>(sortes.size()));
    CHECK(Last("SET_PED_AMMO_BY_TYPE")->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, sortes.back()->cle, 9999, 0}));
    CHECK(fx.t.Status() == "Munitions : " + std::to_string(sortes.size()) + " sortes demandées au maximum." && fx.t.Tag(*fx.t.Find("ammo.all")).empty());
    fx.t.Find("weapon.ammotype")->i = 3;
    fx.t.Find("weapon.setammo")->i = 120;
    CHECK(fx.t.Activate("weapon.setammo") && Last("SET_PED_AMMO_BY_TYPE")->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, sortes[3]->cle, 120, 0}));
}

// Une autre sauvegarde chargee sans fermer le jeu : ce que le menu avait note ne vaut plus, et les deblocages de cette partie-la restent ouverts.
void TestHnhAutrePartie() {
    using namespace trainer::hnh;
    Fixture fx(true, false);
    FauxSac j;
    j.cree = true;
    fx.Frame();
    CHECK(fx.t.Activate("unlock.races"));
    for (const std::uint32_t c : kCourses) CHECK(j.etats[c] == 6);
    g_results[H("PLAYER_PED_ID")] = {0, 0};
    for (int k = 0; k < 12; ++k) fx.Frame(500);
    g_results[H("PLAYER_PED_ID")] = {0x7777, 0x8888};
    fx.Frame();
    CHECK(fx.t.Activate("unlock.undo") && fx.t.Status().rfind("Rien à remettre", 0) == 0);
    for (const std::uint32_t c : kCourses) CHECK(j.etats[c] == 6);
    g_results[H("PLAYER_PED_ID")] = {kPed.lo, kPed.hi};
}

void TestHnhUnlocks() {
    using namespace trainer::hnh;
    Fixture fx(true, false);
    FauxSac j;
    j.cree = false;  // le jeu ne les a pas, et ne les cree pas : rien n'est fait, et c'est dit
    CHECK(fx.t.Activate("unlock.cheats") && fx.t.Status() == "Codes de triche : 0 débloqué, 61 non : le jeu ne connaît pas ce déblocage.");
    CHECK(fx.t.Activate("unlock.undo") && fx.t.Status().rfind("Rien à remettre", 0) == 0 && fx.t.Status().find("il ne sait plus le refermer") != std::string::npos);
    j.cree = true;  // absents de sa table au debut de l'histoire : il les cree, et « comme avant » les referme
    // le retour en arriere ne vaut que jusqu'a la fermeture du jeu : la reponse le dit, meme la ou les aides ne se voient pas
    const std::string rappel = " Pour les refermer : « Remettre comme avant », avant de quitter le jeu.";
    CHECK(fx.t.Activate("unlock.cheats") && fx.t.Status() == "Codes de triche : 61 débloqués." + rappel);
    CHECK(fx.t.Activate("unlock.races") && fx.t.Status() == "Courses : 17 débloqués." + rappel);
    CHECK(fx.t.Activate("unlock.races") && fx.t.Status() == "Courses : 0 débloqué, 17 l'étaient déjà.");
    for (const std::uint32_t c : kTriches) CHECK(j.etats[c] == 6);
    for (const std::uint32_t c : kCourses) CHECK(j.etats[c] == 6);
    CHECK(fx.t.Activate("unlock.undo") && fx.t.Status() == "Remis comme avant : 78 sur 78.");
    for (const std::uint32_t c : kTriches) CHECK(j.etats[c] == 0);
    for (const std::uint32_t c : kCourses) CHECK(j.etats[c] == 0);
    for (const std::uint32_t c : kTriches) j.etats[c] = 4;
    for (const std::uint32_t c : kCourses) j.etats[c] = 0;
    j.etats[kTriches[0]] = 6;
    CHECK(fx.t.Activate("unlock.cheats") && fx.t.Status() == "Codes de triche : 60 débloqués, 1 l'était déjà." + rappel);
    CHECK(fx.t.Activate("unlock.races") && fx.t.Status() == "Courses : 17 débloqués." + rappel);
    for (const std::uint32_t c : kTriches) CHECK(j.etats[c] == 6);
    j.refus = noyau::kPasPret;  // le jeu charge : rien n'est oublie, on recommence plus tard
    CHECK(fx.t.Activate("unlock.undo") && fx.t.Status() == "Remis comme avant : 0 sur 77 ; le reste : le jeu n'a pas fini de charger.");
    j.refus = 0;
    CHECK(fx.t.Activate("unlock.undo") && fx.t.Status() == "Remis comme avant : 77 sur 77." && j.etats[kTriches[0]] == 6);
    for (std::size_t n = 1; n < std::size(kTriches); ++n) CHECK(j.etats[kTriches[n]] == 4);
    for (const std::uint32_t c : kCourses) CHECK(j.etats[c] == 0);
}

// Les outils et les soins du sac : jusqu'au maximum que le jeu permet, jamais plus, et ce qu'il avait deja reste a lui.
void TestHnhBagItems() {
    using namespace trainer::hnh;
    using Args = std::vector<std::uint64_t>;
    Fixture fx(true, false);
    FauxSac j;
    const auto outils = Choix(Rang::kOutils, Voie::kObjet), soins = Choix(Rang::kSoins, Voie::kObjet);
    const std::uint32_t parachute = 0x02874CE7u, tournevis = 0xC7B2D735u, scanner = 0xCBBC1170u, sansNom = 0xE065DBFBu, trousse = 0x5D2BDB2Eu;
    const auto choisir = [&](const char* liste, const std::vector<const Entree*>& l, std::uint32_t cle) {
        for (std::size_t k = 0; k < l.size(); ++k) if (l[k]->cle == cle) fx.t.Find(liste)->i = static_cast<int>(k);
    };
    CHECK(fx.t.Find("tool.pick")->options.size() == outils.size() && fx.t.Find("care.pick")->options.size() == soins.size());
    // un jeu qui ne les connait pas : rien ne part, et la raison est dite
    CHECK(fx.t.Activate("tool.items") && fx.t.Status() == "Outils : 0 demandé, 18 non : le jeu ne connaît pas cet objet." && Count("HNH_ITEM_ADD") == 0);
    CHECK(fx.t.Activate("care.take") && fx.t.Status() == "Trousse de soin : le jeu ne connaît pas cet objet.");
    for (const Entree* e : outils) j.sortes[e->cle] = noyau::kSorteOutils;
    for (const Entree* e : soins) j.sortes[e->cle] = noyau::kSorteConsommable;
    // tous : ce qui manque seulement ; l'outil sans nom n'est jamais pris avec les autres ; le deblocage ferme s'ouvre avec
    j.sac[tournevis] = j.sac[parachute] = 1;
    j.etats[scanner] = 0;
    CHECK(fx.t.Activate("tool.items") && fx.t.Status() == "Outils : 17 demandés, 1 déjà au maximum.");
    for (const Entree* e : outils) CHECK(j.sac[e->cle] == (e->sur ? e->auPlus : 0));
    CHECK(j.sac[parachute] == 3 && j.sac[0xAD4C3FAFu] == 10 && j.etats[scanner] == 6);
    fx.Frame(600);
    CHECK(fx.t.Status() == "Outils : 17 dans le sac sur 17.");
    CHECK(fx.t.Activate("tool.items") && fx.t.Status() == "Outils : 0 demandé, 18 déjà au maximum.");
    CHECK(fx.t.Activate("unlock.undo") && fx.t.Status() == "Remis comme avant : 17 sur 17.");
    for (const Entree* e : outils) CHECK(j.sac[e->cle] == (e->cle == tournevis || e->cle == parachute ? 1 : 0));
    CHECK(j.etats[scanner] == 0);
    // un seul, meme sans nom : le joueur l'a choisi
    choisir("tool.pick", outils, sansNom);
    CHECK(fx.t.Activate("tool.take") && fx.t.Status() == "Outil E065DBFB : demandé…" && j.sac[sansNom] == 1);
    fx.Frame(600);
    CHECK(fx.t.Status() == "Outil E065DBFB : tu en as 1, c'est le maximum.");
    // l'autre heros joue maintenant : ce que le premier a recu se reprend chez le premier
    g_results[H("PLAYER_PED_ID")] = {0x7777, 0x8888};
    fx.Frame();
    CHECK(fx.t.Activate("unlock.undo") && Last("HNH_ITEM_REMOVE")->args == (Args{kPed.lo, kPed.hi, sansNom, 1}) && j.sac[sansNom] == 0);
    g_results[H("PLAYER_PED_ID")] = {kPed.lo, kPed.hi};
    fx.Frame();
    // un soin : complete, puis dit combien il en a
    choisir("care.pick", soins, trousse);
    j.sac[trousse] = 3;
    CHECK(fx.t.Activate("care.take") && Last("HNH_ITEM_ADD")->args == (Args{kPed.lo, kPed.hi, trousse, 7}) && fx.t.Status() == "Trousse de soin : demandé…");
    fx.Frame(600);
    CHECK(fx.t.Status() == "Trousse de soin : tu en as 10, c'est le maximum.");
    CHECK(fx.t.Activate("care.take") && fx.t.Status() == "Trousse de soin : tu en as déjà 10, c'est le maximum.");
    // il s'en est servi : on ne reprend que ce qui reste de ce qu'on a donne, et jamais les siennes
    j.sac[trousse] = 5;
    CHECK(fx.t.Activate("unlock.undo") && Last("HNH_ITEM_REMOVE")->args == (Args{kPed.lo, kPed.hi, trousse, 2}) && j.sac[trousse] == 3);
    CHECK(fx.t.Activate("care.take") && j.sac[trousse] == 10);
    j.sac[trousse] = 1;
    const int retraits = Count("HNH_ITEM_REMOVE");
    CHECK(fx.t.Activate("unlock.undo") && fx.t.Status() == "Remis comme avant : 1 sur 1." && Count("HNH_ITEM_REMOVE") == retraits && j.sac[trousse] == 1);
    // le jeu n'en prend qu'une partie, puis aucune : le vrai nombre est dit
    j.place = 4;
    CHECK(fx.t.Activate("care.take"));
    fx.Frame(600);
    CHECK(fx.t.Status() == "Trousse de soin : tu en as 5 sur 10.");
    j.place = -1;
    j.lent = true;
    CHECK(fx.t.Activate("care.take"));
    fx.Frame(600);
    CHECK(fx.t.Status() == "Trousse de soin : demandé…");
    fx.Frame(4500);
    CHECK(fx.t.Status() == "Trousse de soin : demandé, mais rien n'est arrivé dans le sac.");
    j.lent = false;
    j.enRoute.clear();
    j.sac[trousse] = 0;
    CHECK(fx.t.Activate("care.health") && fx.t.Status() == "Soins : 7 demandés.");
    for (const Entree* e : soins) CHECK(j.sac[e->cle] == e->auPlus);
    CHECK(fx.t.Activate("unlock.undo"));
    j.refus = noyau::kPasEnvoye;
    CHECK(fx.t.Activate("care.take") && fx.t.Status() == "Trousse de soin : plus de place, ou le jeu est occupé.");
    CHECK(fx.t.Activate("care.health") && fx.t.Status() == "Soins : 0 demandé, 7 non : plus de place, ou le jeu est occupé.");
    j.refus = 0;
    // la meme chose en anglais
    trainer::hnh::anglais = true;
    CHECK(fx.t.Activate("care.take") && fx.t.Status() == "Health kit: asked…" && fx.t.Activate("care.take") && fx.t.Status() == "Health kit: you already have 10, the maximum.");
    CHECK(fx.t.Activate("tool.items") && fx.t.Status() == "Tools: 17 asked, 1 already at the maximum.");
    trainer::hnh::anglais = false;
    // ce qu'il porte, dans le journal, avec les codes que ce menu ne nomme pas
    j.sortes.clear();
    j.sac.clear();
    j.sortes[FauxSac::kArgent] = noyau::kSorteMonnaie;
    j.sac[FauxSac::kArgent] = 1500;
    j.sortes[0x11u] = noyau::kSorteOutils;
    j.sac[0x11u] = 3;
    j.sortes[0x12u] = noyau::kSorteConsommable;
    g_log.clear();
    CHECK(fx.t.Activate("item.log") && fx.t.Status() == "Objets : 2 portés, écrits dans shvi.log.");
    CHECK(AuJournal("00000011 x 3") && AuJournal("7C407083 x 1500  Argent") && !AuJournal("00000012") && AuJournal("sorte outils : 1 connus du jeu"));
}

// Une fois par partie, sans que le joueur fasse rien : ce que le jeu dit de l'argent et des outils. Que des lectures.
void TestHnhProof() {
    Fixture fx(true, false);
    FauxSac j;
    CHECK(AuJournal("preuve : argent"));  // ecrit des la premiere image du personnage
    trainer::Trainer t;
    t.SetClock([&] { return fx.now; });
    t.Refresh();
    g_log.clear();
    g_calls.clear();
    j.refus = noyau::kPasPret;
    t.Tick();
    CHECK(!AuJournal("preuve"));  // le jeu charge encore
    j.refus = 0;
    fx.now += 2100;
    t.Tick();
    CHECK(AuJournal("preuve : argent 7C407083 : sorte BE9763A8, il en a 1500 (par le script 1500), est-ce une arme pour le jeu : non"));
    CHECK(AuJournal("preuve : Key cloner 80718941 : etat 0, sorte 00000000, il en a -4") && AuJournal("preuve : Binoculars"));
    CHECK(AuJournal("argent : poches au premier regard : sac C0000001, 96F2DE61 = 1300"));  // avant tout don : ou le jeu range son propre argent
    for (const char* n : {"HNH_ITEM_ADD", "HNH_ITEM_REMOVE", "HNH_ITEM_SET", "HNH_UNLOCK_SET", "HNH_GIVE_ITEM", "HNH_PED_MONEY_PUT"}) CHECK(Count(n) == 0);
    const std::size_t lignes = g_log.size();
    fx.now += 2100;
    t.Tick();
    CHECK(g_log.size() == lignes);
}

// Les memes nombres des deux cotes.
#define PAREIL(x) static_assert(static_cast<int>(noyau::x) == static_cast<int>(trainer::hnh::objets::x))
PAREIL(kFait); PAREIL(kDeja); PAREIL(kAutreJeu); PAREIL(kPasDePersonnage); PAREIL(kPasDInventaire); PAREIL(kObjetInconnu);
PAREIL(kHorsBornes); PAREIL(kRienARetirer); PAREIL(kPasEnvoye); PAREIL(kDeblocageInconnu); PAREIL(kPasPret);
PAREIL(kPasParIci); PAREIL(kSacPrete); PAREIL(kRefermer); PAREIL(kOuvrir); PAREIL(kRemettre);
PAREIL(kSorteOutils); PAREIL(kSorteConsommable); PAREIL(kArgent);
static_assert(noyau::kOuvert == trainer::hnh::objets::kBitOuvert && noyau::SeDonne(0, noyau::kArgent));
static_assert(std::size(trainer::hnh::kTriches) == 61 && std::size(trainer::hnh::kCourses) == 17);

// Le catalogue : rien en double, tout a son nom, et le menu et le noyau disent la meme chose.
void TestHnhCatalogue() {
    using namespace trainer::hnh;
    std::set<std::uint32_t> cles;
    std::set<std::string> en, fr;
    int rang = 0;
    for (const Entree& e : kCatalogue) {
        CHECK(e.cle && cles.insert(e.cle).second && en.insert(e.en).second && fr.insert(e.fr).second && Trouve(e.en) && std::string(Trouve(e.en)) == e.fr);
        CHECK(static_cast<int>(e.rang) >= rang);  // range : argent, outils, munitions, armes
        rang = static_cast<int>(e.rang);
        for (const char* n : {e.en, e.fr}) CHECK(std::strlen(n) && std::strlen(n) <= 56 && !std::strpbrk(n, "\t\r\n"));
        // un objet du sac dit combien on peut en porter ; celui qu'on ne sait pas nommer montre son numero
        CHECK((e.voie == Voie::kObjet && e.rang != Rang::kArgent) == (e.auPlus > 0));
        for (const char* n : {e.en, e.fr}) CHECK(e.sur || std::string(n).find(Code(e.cle)) != std::string::npos);
    }
    CHECK(Surs(Rang::kOutils, Voie::kObjet).size() == 18 && Surs(Rang::kSoins, Voie::kObjet).size() == 7);
    const std::vector<std::pair<std::uint32_t, const char*>> noms = {{0x7C407083u, "currency_cash"}, {0x80718941u, "tool_key_cloner"},
        {0xA6023444u, "weaponspec_tool_camera_default"}, {0xA120AF7Bu, "weaponspec_tool_binoculars_hightech"}, {0xEBA4BBDEu, "weaponspec_tool_flashlight_default"},
        {0xD39BACD9u, "weaponspec_melee_crowbar_01a"}, {0x743D4F54u, "ammo_pistol"}, {0x5875B5DCu, "weaponspec_pistol_polymer_default"}};
    for (const auto& [cle, nom] : noms) CHECK(trainer::HashName32(nom) == cle && Connu(cle));
    std::set<std::uint32_t> ouverts;
    for (const Entree* e : Choix(Rang::kOutils, Voie::kDeblocage)) ouverts.insert(e->cle);
    CHECK(ouverts == std::set<std::uint32_t>(std::begin(noyau::kOutils), std::end(noyau::kOutils)));  // les outils que le noyau laisse passer
    for (const auto& s : objets::kSortes) CHECK(noyau::SeDonne(s.cle, 0));
    // jamais dans une liste : l'histoire, et ce qui vient d'une edition payante
    for (const std::uint32_t c : kTriches) CHECK(cles.insert(c).second);
    for (const std::uint32_t c : kCourses) CHECK(cles.insert(c).second);
    for (const std::uint32_t h : noyau::kHistoire) CHECK(!cles.count(h) && !noyau::SeCree(h));
    CHECK(std::equal(std::begin(kTriches), std::end(kTriches), std::begin(noyau::kTriches), std::end(noyau::kTriches)));  // ce que le noyau laisse creer
    CHECK(std::equal(std::begin(kCourses), std::end(kCourses), std::begin(noyau::kCourses), std::end(noyau::kCourses)));
    CHECK(!cles.count(0x796A1F2Au));
    // le montant du menu tient dans ce que le noyau accepte
    Fixture fx;
    CHECK(fx.t.Find("money.amount")->imax == noyau::kMonnaieParDemande && fx.t.Find("money.amount")->imin == 0);
}

// Un jeu imite : une base d'elements, un personnage habille, des demandes. Les memes regles que le vrai (hnh_tenue.h).
struct FauxJeu {
    using L = trainer::hnh::Look;
    std::vector<L::Piece> porte;
    std::vector<L::Item> base;
    std::vector<L::Piece> demande;
    std::vector<std::uint32_t> etats{7, 8, 9};
    bool prete = true, accepte = true, pose = true, garde = false, lisible = true;
    int ouvertes = 0, poses = 0, chargements = 0;
    const L::Item* Cherche(std::uint32_t h) const {
        for (auto& i : base) if (i.item == h) return &i;
        return nullptr;
    }
    static void Mettre(std::uint64_t ou, const void* v, std::size_t n) { std::memcpy(reinterpret_cast<void*>(static_cast<std::uintptr_t>(ou)), v, n); }
    explicit FauxJeu() {
        using V = std::vector<std::uint64_t>;
        const std::uint32_t corps = trainer::hnh::kCorps, cheveux = trainer::HashName32("hair"), haut = trainer::HashName32("shirt"), barbe = trainer::HashName32("beard");
        //       element, parent, partie, etat, etats, etiquettes, communes, meme etat
        base = {{0x101, 0, corps, 7, 3, 4, 1, 0}, {0x100, 0, corps, 7, 3, 4, 4, 1}, {0x102, 0, corps, 7, 3, 4, 3, 0}, {0x200, 0, cheveux, 7, 3, 2, 2, 1},
                {0x201, 0, cheveux, 7, 3, 2, 1, 1}, {0x300, 0, haut, 8, 3, 2, 2, 1}, {0x400, 0, barbe, 7, 1, 1, 0, 0}, {0x500, 0, 0xABCDEF01, 7, 1, 1, 0, 0}};
        porte = {{0x100, 7, corps, 1}, {0x200, 8, cheveux, 1}, {0x300, 8, haut, 1}};
        g_faux[H("HNH_LOOK_WORN")] = [this](const V& a) -> std::uint64_t {
            if (!lisible) return static_cast<std::uint32_t>(-1);
            for (std::size_t k = 0; k < porte.size() && k < a[3]; ++k) Mettre(a[2] + k * sizeof(L::Piece), &porte[k], sizeof(L::Piece));
            return porte.size();
        };
        g_faux[H("HNH_LOOK_ITEMS")] = [this](const V& a) -> std::uint64_t {
            std::uint64_t n = 0;
            for (const auto& i : base) {
                if (a[0] && i.part != a[0]) continue;
                if (n < a[4]) Mettre(a[3] + n * sizeof(L::Item), &i, sizeof(i));
                ++n;
            }
            return n;
        };
        g_faux[H("HNH_LOOK_STATES")] = [this](const V& a) -> std::uint64_t {
            const L::Item* i = Cherche(static_cast<std::uint32_t>(a[0]));
            const std::size_t n = i ? i->states : 0;
            for (std::size_t k = 0; k < n && k < a[2]; ++k) Mettre(a[1] + k * 4, &etats[k], 4);
            return n;
        };
        g_faux[H("_0xF3C87E2F9F2FF6B1")] = [this](const V&) -> std::uint64_t { ++ouvertes; demande.clear(); return 0x00050002; };
        g_faux[H("_0xB50C7619AE6B8700")] = [this](const V& a) -> std::uint64_t {
            CHECK(a[2] == 0x00050002);
            demande.clear();
            for (auto& p : porte) if (Cherche(p.item)) demande.push_back(p);  // le vrai saute, sans rien dire, une piece dont il n'a plus la fiche
            return 1;
        };
        g_faux[H("_0x015459341C6A1F83")] = [this](const V& a) -> std::uint64_t {
            const auto h = static_cast<std::uint32_t>(a[1]);  // le jeu lit 32 bits ; un entier signe arrive etendu
            if (!Cherche(h)) return 0;  // inconnue : le vrai dit non ; connue : il dit oui, meme si elle n'etait pas dans la demande
            demande.erase(std::remove_if(demande.begin(), demande.end(), [h](const L::Piece& p) { return p.item == h; }), demande.end());
            return 1;
        };
        g_faux[H("_0x702229C7017811F7")] = [this](const V& a) -> std::uint64_t {
            const L::Item* i = Cherche(static_cast<std::uint32_t>(a[1]));
            if (!i || !accepte) return 0;
            const auto etat = static_cast<std::uint32_t>(a[1] >> 32);
            for (auto& d : demande) {
                if (d.item != i->item) continue;
                if (d.state == etat) return 0;  // deja la, dans le meme etat : le vrai dit non
                d.state = etat;
                return 1;
            }
            demande.push_back({i->item, etat, i->part, 2});
            return 1;
        };
        g_faux[H("HNH_LOOK_LOAD")] = [this](const V&) -> std::uint64_t { ++chargements; return 1; };
        g_faux[H("HNH_LOOK_READY")] = [this](const V&) -> std::uint64_t { return prete ? 1 : 0; };
        g_faux[H("HNH_LOOK_PLACE")] = [this](const V& a) -> std::uint64_t {
            CHECK(a[2] == 0x00050002);
            ++poses;
            if (!pose) return 0;
            if (!garde) porte = demande;
            return 1;
        };
        g_faux[H("_0x8D7FC24751107432")] = [this](const V& a) -> std::uint64_t { CHECK(a[0] == 0x00050002); --ouvertes; return 0; };
        g_faux[H("_0xB9548C32BD16DC09")] = [this](const V& a) -> std::uint64_t {
            const auto h = static_cast<std::uint32_t>(a[2]);
            if (!Cherche(h)) return 0;
            for (auto& p : porte) if (p.item == h) return 1;
            return 0;
        };
    }
    std::uint32_t Element(std::uint32_t part) const {
        for (auto& p : porte) if (p.part == part) return p.item;
        return 0;
    }
};

void TestHnhLook() {
    using trainer::hnh::kCorps;
    const std::uint32_t cheveux = trainer::HashName32("hair"), haut = trainer::HashName32("shirt"), barbe = trainer::HashName32("beard");
    // les mots du jeu lus dans son programme : la meme empreinte
    CHECK(barbe == 0x44D2709F && trainer::HashName32("brows") == 0x7C50AD43 && trainer::HashName32("lashes") == 0x83A664E7);
    CHECK(trainer::HashName32("bodyhair") == 0xA228CC57 && trainer::HashName32("armortorso") == 0xF8BB65BE && trainer::HashName32("gilets") == 0xAC641C9A);
    CHECK(trainer::HashName32("angry") == 0x1081EE65 && trainer::HashName32("injured") == 0xE04AF11C && trainer::HashName32("mindset_relaxed") == 0x6E528256);

    Fixture fx;
    CHECK(fx.t.Find("body.pick")->options.front() == trainer::hnh::Look::kPasLu && !fx.t.MenuDirty());
    CHECK(fx.t.Activate("body.wear") && fx.t.Status().find("relis") != std::string::npos);
    FauxJeu j;
    j.lisible = false;
    fx.Frame(3000);
    CHECK(fx.t.Find("body.pick")->options.size() == 1 && !fx.t.MenuDirty());
    CHECK(fx.t.Activate("body.read") && fx.t.Status().find("pas encore lisible") != std::string::npos);
    // pas encore lu : « Tout comme avant » ne compare a rien, et le dit
    for (const char* id : {"look.allback", "james.back", "body.back"}) CHECK(fx.t.Activate(id) && fx.t.Status().find("pas encore prêt") != std::string::npos && j.ouvertes == 0);
    j.lisible = true;
    fx.Frame(3000);
    CHECK(fx.t.MenuDirty() && fx.t.TakeMenuDirty() && !fx.t.MenuDirty());
    // le sien d'abord, puis le plus ressemblant
    const auto& corps = fx.t.TheLook().LesCorps();
    CHECK(corps.size() == 3 && corps[0].item == 0x100 && corps[1].item == 0x102 && corps[2].item == 0x101);
    CHECK(fx.t.Find("body.pick")->options == (std::vector<std::string>{"n° 1 sur 3 (le tien)", "n° 2 sur 3", "n° 3 sur 3"}));
    // les parties : portees d'abord, puis celles dont on sait le nom ; ni le corps, ni les inconnues non portees
    CHECK(fx.t.TheLook().LesParties() == (std::vector<std::uint32_t>{cheveux, haut, barbe}));
    CHECK(fx.t.Find("look.part")->options == (std::vector<std::string>{"Cheveux", "Haut", "Barbe (rien)"}));
    // la meme phrase dans les deux langues, et le meme nom dans les deux menus
    fx.t.SetEnglish(true);
    CHECK(fx.t.Activate("body.read") && fx.t.Status().rfind("Looks: 3 possible bodies, 3 parts. Height: ", 0) == 0);
    fx.t.SetEnglish(false);
    CHECK(fx.t.Activate("body.read") && fx.t.Status().rfind("Apparence : 3 corps possibles, 3 parties. Taille : ", 0) == 0);
    CHECK(trainer::hnh::Fr(fx.t.Find("look.james")->label) == "Toujours cette allure" && trainer::hnh::Fr(fx.t.Find("look.allback")->label) == "Tout comme avant" &&
          trainer::hnh::Fr(fx.t.Find("unlock.undo")->label) == "Remettre comme avant");
    const int lectures = Count("HNH_LOOK_WORN");
    fx.Frame(5000);
    CHECK(Count("HNH_LOOK_WORN") == lectures);  // une seule fois par personnage

    // le meme : rien ne part
    CHECK(fx.t.Activate("body.wear") && fx.t.Status().find("déjà") != std::string::npos && j.ouvertes == 0);
    CHECK(fx.t.Activate("body.back") && fx.t.Status().find("rien n'a été changé") != std::string::npos);
    // un autre corps : charge, pose, verifie ; le reste ne bouge pas
    j.prete = false;
    fx.t.Find("body.pick")->i = 1;
    CHECK(fx.t.Activate("body.wear") && j.ouvertes == 1 && j.chargements == 1);
    CHECK(Last("_0x702229C7017811F7")->args[1] == (0x102 | (std::uint64_t{7} << 32)));
    CHECK(fx.t.Activate("body.wear") && fx.t.Status().find("attends") != std::string::npos && j.ouvertes == 1);
    fx.Frame(1000);
    CHECK(j.poses == 0);
    j.prete = true;
    fx.Frame();
    CHECK(j.poses == 1 && j.ouvertes == 0 && j.Element(kCorps) == 0x102 && j.Element(cheveux) == 0x200 && j.Element(haut) == 0x300);
    fx.Frame(100);
    CHECK(fx.t.Status().find("changé") == std::string::npos);
    fx.Frame(500);
    CHECK(fx.t.Status() == "Apparence : c'est changé." && fx.t.TakeMenuDirty() && fx.t.TheLook().LesCorps()[0].item == 0x102);
    // un second corps, puis le premier de tous revient, dans son etat d'avant
    fx.t.Find("body.pick")->i = 2;
    CHECK(fx.t.Activate("body.wear"));
    fx.Frame(); fx.Frame(600);
    CHECK(j.Element(kCorps) != 0x102 && j.poses == 2);
    CHECK(fx.t.Activate("body.back"));
    fx.Frame(); fx.Frame(600);
    CHECK(j.Element(kCorps) == 0x100 && fx.t.Status() == "Apparence : remis comme avant." && j.ouvertes == 0);
    CHECK(Last("_0x702229C7017811F7")->args[1] == (0x100 | (std::uint64_t{7} << 32)));
    CHECK(fx.t.Activate("body.back") && fx.t.Status().find("rien n'a été changé") != std::string::npos);

    // une partie : la variante choisie, puis enlever, puis tout remettre
    auto* part = fx.t.Find("look.part");
    part->i = 0;
    CHECK(fx.t.Activate("look.part") && fx.t.Find("look.item")->options.size() == 2 && fx.t.Find("look.state")->options.size() == 3);
    fx.t.Find("look.item")->i = 1;
    CHECK(fx.t.Activate("look.item") && fx.t.TheLook().LesChoix()[1].item == 0x201);
    fx.t.Find("look.state")->i = 2;
    CHECK(fx.t.Activate("look.wear") && Last("_0x702229C7017811F7")->args[1] == (0x201 | (std::uint64_t{9} << 32)));
    fx.Frame(); fx.Frame(600);
    CHECK(j.Element(cheveux) == 0x201);
    CHECK(part->options[1] == "Haut");  // la coiffure changee n'a pas bouge dans la liste
    part->i = 1;
    CHECK(fx.t.Activate("look.part") && fx.t.Activate("look.off"));
    fx.Frame(); fx.Frame(600);
    CHECK(j.Element(haut) == 0 && fx.t.Status() == "Apparence : c'est changé.");
    // une partie qu'il ne porte pas : la barbe se met, puis s'enleve en revenant
    CHECK(part->options == (std::vector<std::string>{"Cheveux", "Barbe (rien)", "Haut (rien)"}) && part->i == 2);
    for (std::size_t k = 0; k < part->options.size(); ++k) if (part->options[k].rfind("Barbe", 0) == 0) part->i = static_cast<int>(k);
    CHECK(fx.t.Activate("look.part") && fx.t.TheLook().LesChoix().size() == 1 && fx.t.Activate("look.wear"));
    fx.Frame(); fx.Frame(600);
    CHECK(j.Element(barbe) == 0x400);
    CHECK(fx.t.Activate("look.allback"));
    fx.Frame(); fx.Frame(600);
    CHECK(j.Element(barbe) == 0 && j.Element(haut) == 0x300 && j.Element(cheveux) == 0x200 && j.Element(kCorps) == 0x100 && j.ouvertes == 0);
    CHECK(fx.t.Status() == "Apparence : remis comme avant.");
}

void TestHnhLookRefusals() {
    using trainer::hnh::kCorps;
    Fixture fx;
    FauxJeu j;
    fx.Frame(3000);
    auto essaie = [&] { fx.t.Find("body.pick")->i = 1; return fx.t.Activate("body.wear"); };
    // jamais prete : rendue apres trente secondes, sans avoir demande une seule pose, et rien ne bouge
    j.prete = false;
    CHECK(essaie() && j.ouvertes == 1);
    fx.Frame(trainer::hnh::Look::kAttente - 1000);
    CHECK(j.ouvertes == 1);
    fx.Frame(1100);
    CHECK(j.ouvertes == 0 && j.poses == 0 && fx.t.Status().find("pas pu charger") != std::string::npos && j.Element(kCorps) == 0x100);
    j.prete = true;
    // le jeu ne veut pas de l'element, puis refuse la pose
    j.accepte = false;
    const int charges = j.chargements;
    CHECK(essaie() && j.ouvertes == 0 && j.chargements == charges && fx.t.Status().find("n'en veut pas") != std::string::npos);
    j.accepte = true;
    j.pose = false;
    CHECK(essaie());
    fx.Frame();
    CHECK(j.ouvertes == 0 && fx.t.Status().find("refusé de le mettre") != std::string::npos && j.Element(kCorps) == 0x100);
    j.pose = true;
    // le jeu dit oui mais garde l'ancien
    j.garde = true;
    CHECK(essaie());
    fx.Frame(); fx.Frame(600);
    CHECK(fx.t.Status().find("gardé") == std::string::npos);
    fx.Frame(5000);
    CHECK(fx.t.Status().find("a gardé l'ancienne") != std::string::npos && j.ouvertes == 0);
    j.garde = false;
    // on change de personnage en route : la demande est rendue, rien n'est pose
    j.prete = false;
    const int poses = j.poses;
    CHECK(essaie());
    g_results[H("PLAYER_PED_ID")] = {0x9999, 0x8888};
    fx.Frame();
    CHECK(j.ouvertes == 0 && j.poses == poses && fx.t.Status().find("personnage a changé") != std::string::npos);
    // plus de place
    g_results[H("PLAYER_PED_ID")] = {kPed.lo, kPed.hi};
    fx.Frame();
    g_faux[H("_0xF3C87E2F9F2FF6B1")] = [](const std::vector<std::uint64_t>&) -> std::uint64_t { return 0xFFFF; };
    CHECK(fx.t.Activate("body.read") && essaie() && fx.t.Status().find("pas de place") != std::string::npos && j.ouvertes == 0);
    // une fonction manque : les lignes s'eteignent, la lecture reste
    g_bound.erase(H("HNH_LOOK_PLACE"));
    fx.t.Refresh();
    CHECK(!fx.t.Find("body.wear")->available && !fx.t.Find("look.off")->available && fx.t.Find("body.read")->available);
}

// Les reglages simples du corps : la bonne fonction, avec les bonnes cases.
void TestHnhBody() {
    Fixture fx;
    auto regle = [&](const char* id, int i, float f) { auto* x = fx.t.Find(id); x->i = i; x->f = f; return fx.t.Activate(*x); };
    CHECK(regle("body.walk", 2, 0) && Last("_SET_PED_DESIRED_LOCO_MOTION_TYPE")->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, 0x204992D5u}));
    CHECK(regle("body.walk", 0, 0) && Count("_CLEAR_PED_DESIRED_LOCO_MOTION_TYPE") == 1 && Count("_SET_PED_DESIRED_LOCO_MOTION_TYPE") == 1);
    CHECK(regle("body.mood", 1, 0));
    const auto& m = Last("_PED_EMOTIONAL_PRESET_LOCO_MOTION")->args;
    CHECK(m.size() == 7 && static_cast<std::uint32_t>(m[2]) == 0x6E528256u && m[3] == 0 && m[4] == 0 && static_cast<std::int32_t>(m[5]) == -1 && m[6] == 0);
    CHECK(regle("body.mood", 0, 0) && Count("_PED_CLEAR_LOCO_MOTION") == 2 && Count("_PED_EMOTIONAL_PRESET_LOCO_MOTION") == 1);
    CHECK(regle("body.drunk", 0, 0.5f) && Last("_SET_PED_DRUNKNESS")->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, 1, F(0.5f)}));
    CHECK(regle("body.drunk", 0, 0.0f) && Last("_SET_PED_DRUNKNESS")->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, 0, F(0.0f)}));
    CHECK(regle("body.dirt", 3, 0) && Last("_SET_PED_DAMAGE_CLEANLINESS")->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, 3}));
    CHECK(fx.t.Activate("body.wash") && Count("CLEAR_PED_ENV_DIRT") == 1 && Count("CLEAR_PED_BLOOD_DAMAGE") == 1 && Count("CLEAR_PED_WETNESS") == 1);
    CHECK(regle("body.wet", 0, 1.0f) && regle("body.voice", 0, 2.0f) && regle("body.staminaup", 0, 5.0f) && regle("body.staminadown", 0, 0.25f));
    CHECK(Last("_SET_STAMINA_DEPLETION_MULTIPLIER")->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, F(0.25f)}));
    // des noms donnes par un fichier
    FauxJeu j;
    fx.t.SetLookNames({"102 Costaud", "# rien", "zz", "00000101  Mince"});
    fx.Frame(3000);
    CHECK(fx.t.Find("body.pick")->options == (std::vector<std::string>{"n° 1 sur 3 (le tien)", "Costaud, n° 2 sur 3", "Mince, n° 3 sur 3"}));
}

// Chaque page, section, ligne, etiquette et aide a son texte français.
void TestHnhFrench() {
    for (bool essai : {false, true}) {
        for (bool tout : {false, true}) {
            Fixture fx(tout, essai);
            shvi::ui::Menu menu("VI TRAINER");
            fx.t.BuildMenu(menu);
            menu.SetOpen(true);
            auto regarde = [](const std::string& s) {
                if (s.empty() || trainer::hnh::Trouve(s) || s.rfind("Needs ", 0) == 0 || s.rfind("Blocked: ", 0) == 0) return;
                if (std::sscanf(s.c_str(), "%*d/%*d") == 0 && s.find('/') != std::string::npos && s[0] >= '0' && s[0] <= '9') return;  // « 8/20 »
                std::printf("  sans français : %s\n", s.c_str());
                CHECK(!"un texte sans traduction");
            };
            const int pages = static_cast<int>(menu.Root().Items().size());
            for (int p = -1; p < pages; ++p) {
                if (p >= 0) menu.RestorePath({p, 0});
                regarde(menu.Current().Title());
                for (const auto& it : menu.Current().Items()) {
                    regarde(it.label); regarde(it.tag); regarde(it.hint);
                    if (menu.Current().Title() == "BODY")
                        for (const auto& o : it.options) if (o != trainer::hnh::Look::kPasLu) regarde(o);
                }
            }
        }
    }
    CHECK(trainer::hnh::Fr("Needs X, Y") == "Il manque X, Y" && trainer::hnh::Fr("12/34") == "12/34");
}

// Le texte du panneau : la page, la rangee choisie, sa valeur, ce qui est cache, le message ; jamais une tabulation de trop.
void TestHnhPanelText() {
    Fixture fx;
    shvi::ui::Style style;
    style.maxVisible = 16;
    shvi::ui::Menu menu("VI TRAINER");
    fx.t.BuildMenu(menu);
    CHECK(trainer::hnh::PanelText(menu, style, "").empty());
    CHECK(trainer::hnh::PanelText(menu, style, "a\tb\nc") == "M\ta b c\n");
    menu.SetOpen(true);
    std::string s = trainer::hnh::PanelText(menu, style, "");
    CHECK(s.rfind("T\tMODS SOLO\t\t1\t13\n", 0) == 0);
    // toutes les lignes de la page repondent ; leur nombre est compte, une nouveaute ne change pas cet essai
    const auto& toutes = fx.t.Features();
    const std::string argent = std::to_string(std::count_if(toutes.begin(), toutes.end(), [](const trainer::Feature& f) { return f.cat == trainer::Category::Money; }));
    CHECK(s.find("R\tp\t1\t0\tJoueur\t>\t") != std::string::npos && s.find("R\tp\t0\t0\tArgent et objets\t>\t" + argent + "/" + argent + "\n") != std::string::npos);
    CHECK(s.find("\nH\tSanté, étoiles de police") != std::string::npos);
    menu.RestorePath({0, 0});
    s = trainer::hnh::PanelText(menu, style, "Argent : 5.");
    CHECK(s.rfind("T\tJOUEUR\tMODS SOLO\t", 0) == 0 && s.find("\nS\tSanté\n") != std::string::npos);
    CHECK(s.find("R\tt\t1\t0\tInvincible\tNON\t") != std::string::npos && s.find("\nP\t0\t") != std::string::npos);
    CHECK(s.size() >= 13 && s.substr(s.size() - 14) == "M\tArgent : 5.\n");
    int rangees = 0;
    std::size_t de = 0;
    while (de < s.size()) {
        const std::size_t a = s.find('\n', de);
        const std::string l = s.substr(de, a - de);
        const auto champs = std::count(l.begin(), l.end(), '\t');
        CHECK((l[0] == 'T' && champs == 4) || (l[0] == 'R' && champs == 6) || (l[0] == 'P' && champs == 2) || champs == 1);
        rangees += l[0] == 'R' || l[0] == 'S' ? 1 : 0;
        de = a + 1;
    }
    CHECK(rangees == 16);
    trainer::hnh::Envoi e;
    CHECK(!e.AEnvoyer("", 1000) && e.AEnvoyer("a", 1000) && !e.AEnvoyer("a", 1249) && e.AEnvoyer("a", 1250) && e.AEnvoyer("b", 1251));
    CHECK(e.AEnvoyer("", 1252) && !e.AEnvoyer("", 9999));
}

// HNH : chaque fonction du menu, une par ligne (identifiant, sorte, etat, texte) ; sert a choisir ce que le launcher propose.
int Lister() {
    static const char* const kSortes[] = {"action", "interrupteur", "entier", "decimal", "choix"};
    Fixture fx(true, false);
    for (auto& f : fx.t.Features())
        std::printf("%s\t%s\t%s\t%s\n", f.id.c_str(), kSortes[std::min(static_cast<int>(f.kind), 4)],
                    f.blocked ? "bloque" : f.experimental ? "essai" : f.fresh ? "neuf" : "sur", trainer::hnh::Fr(f.label).c_str());
    return 0;
}

#include "hnh_vehicules_tests.hpp"
#include "hnh_fenetre_tests.hpp"
#include "hnh_police_tests.hpp"
#include "hnh_james_tests.hpp"
#include "hnh_gilet_tests.hpp"
#include "hnh_corps_tests.hpp"
#include "hnh_degats_tests.hpp"
#include "hnh_aides_tests.hpp"
#include "hnh_armes_tests.hpp"
#include "hnh_garage_tests.hpp"
#include "hnh_voitures_tests.hpp"
#include "hnh_visage_tests.hpp"
#include "hnh_buckme_tests.hpp"
#include "hnh_online_lignes_tests.hpp"
#include "hnh_online_page_tests.hpp"
#include "hnh_online_carte_tests.hpp"
#include "hnh_online_quatre_tests.hpp"
#include "hnh_online_monde_tests.hpp"
#include "hnh_online_vie_tests.hpp"

int main(int n, char** mots) {
    std::setvbuf(stdout, nullptr, _IONBF, 0);  // si un essai plante, ce qu'il a dit avant n'est pas perdu
    if (n == 2 && std::string(mots[1]) == "--liste") return Lister();
    if (n >= 3 && std::string(mots[1]) == "--textes") return fen::Ecrire(mots[2], n > 3 ? mots[3] : nullptr);
    if (n == 3 && std::string(mots[1]) == "--club") return enl::EcrireLeClub(mots[2]);  // les pages du HNH Club, pour les images
    if (n == 2 && std::string(mots[1]) == "--foule") return foule::Tout(), std::printf("la foule: %d checks, %d failed\n", g_checks, g_fail), g_fail ? 1 : 0;
    TestMetaTable();
    propre::Tout();
    TestEveryNeedIsANamedNative();
    TestNothingBoundMeansNothingCalled();
    TestMissingNativeDisablesOnlyItsFeatures();
    TestExperimentalGate();
    TestGodModeCellsAndReapply();
    TestHeal();
    TestNeverWanted();
    TestVehicleFeaturesNeedAVehicle();
    TestHnhVehicleValueOnFoot();
    TestTeleportMovesTheVehicleWhenDriving();
    TestWaypoint();
    TestTimeAndWeather();
    TestWorldUsesNearbyEntitiesOnly();
    TestMenuBuilds();
    veh::Tout();
    TestQuaternionNativeCells();
    TestStatusLine();
    TestJasonVehicleRegistration();
    TestSetWantedAndVitals();
    TestAsyncFeaturesAreBlocked();
    TestSpawnThroughScriptWrappers();
    TestExperimentalVehicleUsesScriptAndPinOnly();
    TestHnhMoney();
    TestHnhMoneyEdges();
    TestHnhWallet();
    TestHnhWalletFull();
    TestHnhMoneyOtherWay();
    TestHnhMoneyPause();
    TestHnhTools();
    TestHnhToolsReadBack();
    TestHnhWeapons();
    TestHnhUnlocks();
    TestHnhBagItems();
    TestHnhAutrePartie();
    TestHnhProof();
    TestHnhCatalogue();
    TestHnhLook();
    TestHnhLookRefusals();
    TestHnhBody();
    TestHnhFrench();
    TestHnhPanelText();
    fen::Tout();
    pol::Tout();
    jam::Tout();
    gil::Tout();
    cor::Tout();
    deg::Tout();
    aid::Tout();
    arm::Tout();
    gar::Tout();
    voi::Tout();
    vis::Tout();
    buc::Tout();
    lig::Tout();
    enl::Tout();
    cartes::Tout();
    quatre::Tout();
    foule::Tout();
    vie::Tout();
    std::printf("trainer tests: %d checks, %d failed\n", g_checks, g_fail);
    return g_fail ? 1 : 0;
}

#include "hnh_propre_tests.hpp"
