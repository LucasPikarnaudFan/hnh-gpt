// GAME-SPECIFIC: GTA VI.
//
// Two profiles:
//
//  * Gta6Xbox: the Xbox Series build (game_scarlett_master.exe, PE timestamp
//    1794606036, RSG-LLVM 0.0.55 / clang 19.1.7, GXDK April 2025). Every
//    pattern below was taken from that binary in IDA and is re-checked
//    offline by `shvi_scan devbuild\game_scarlett_master.exe`. The console
//    exe can't run on PC by itself, so this profile is mainly the verified
//    signature set and the engine-call table that a PC build will start from.
//    Tick: a MinHook detour on the script manager's update (Q7 option (b)).
//    Guard: the game-mode object's current/requested mode hashes (Q10);
//    Offline only while both hold the story-boot value. Both are derived
//    statically and have not been observed in a running game.
//
//  * Gta6PcPlaceholder: matches nothing until the PC build exists.
//
// What the Xbox binary showed (docs/RESEARCH_PLAN.md, Q4 findings, third pass):
//   - there IS a script VM, with a new ABI (outcome (b)):
//       script_call 0x143DE1F10 pushes args onto the thread's 8-byte-slot
//         stack (+0x90), saves/sets TLS +0x1478 = current script thread, and
//         runs the VM (thunk 0x143DE2540 -> 0x143DE2550);
//       the VM reads 16-bit opcodes and dispatches on (u16)(op * 0x3315)
//         through a 530-entry jump table (an opcode permutation, likely
//         per build), with operands de-obfuscated (xor/mul/pshufb);
//   - natives: VM case 139 calls handler = [native_base] + u32 operand;
//     there is no name/hash registry for them (Q5);
//   - the runtime is .NET-like: 102 built-in types registered under
//     joaat("System.Object") etc., programs are linked modules with imports
//     and their own types, and the engine has its own script patch system
//     (tail jumps, case 505). See games/gta6/vi_script.h and Q4 fourth pass;
//   - mission structure is also data: PSIN state machines keyed by
//     case-folded joaat (Leonida/docs/mission_logic.md);
//   - ScriptStore is a streaming asset store (type id 89);
//   - the script manager's per-frame update 0x1429DFAF0 is registered with
//     the game-skeleton registrar under hash 0x0B3A5867 (tick candidate, Q7).
// Engine functions are bound by signature through core/engine_call.h; RAGE
// handlers will join them once the VM's native dispatch is found.
#include "core/engine_call.h"
#include "core/overlay_d3d12.h"
#include "coop_camera_view.h"
#include <cmath>
#include <cstddef>
#include <cstring>
#include "core/game_profile.h"
#include "core/log.h"
#include "core/pattern.h"
#include "core/probes.h"
#include "core/hnh_host.h"
#include "games/gta6/gta6_mode.h"
#include "games/gta6/hnh_items.h"
#include "games/gta6/hnh_objets.h"
#include "games/gta6/hnh_passage.h"
#include "games/gta6/hnh_pause.h"
#include "games/gta6/hnh_ralenti.h"
#include "games/gta6/hnh_portefeuille.h"
#include "games/gta6/hnh_reperes.h"
#include "games/gta6/hnh_sac.h"
#include "games/gta6/hnh_buckme.h"
#include "games/gta6/hnh_garage.h"
#include "games/gta6/hnh_pieces.h"
#include "games/gta6/hnh_tenue.h"
#include "games/gta6/hnh_verrou.h"
#include "games/gta6/vi_ecs.h"
#include "games/gta6/vi_script.h"
#include "games/gta6/vi_vehicle_experiment.h"
#include "games/gta6/vi_thread_context.h"
#include "games/gta6/vi_ui_adapters.h"
#include "core/native_table.h"
#include "engine/draw.h"

#include <set>
#include <thread>
#include <unordered_map>
#include "shvi/shvi.h"
#include <mutex>
#include <MinHook.h>
#include <intrin.h>
#include <windows.h>

#include <atomic>
#include <cstdio>
#include <cstring>
#include <cwctype>
#include <string>

namespace shvi {
namespace {

bool IEquals(std::wstring_view a, std::wstring_view b) {
    if (a.size() != b.size()) return false;
    for (std::size_t i = 0; i < a.size(); ++i)
        if (std::towlower(a[i]) != std::towlower(b[i])) return false;
    return true;
}

namespace target {
constexpr std::string_view kStringHash = "string_hash";          // u32(const char*, u32 seed)
constexpr std::string_view kScriptStore = "script_store";        // streaming module object, type 89
constexpr std::string_view kParamFloat = "param_get_float";      // float(u32 hash)
constexpr std::string_view kParamInt = "param_get_int";          // i32(u32 hash)
constexpr std::string_view kParamVector = "param_get_vector";    // (out*, u32 hash), layout unverified
constexpr std::string_view kParamTable = "param_table";          // global the getters read
constexpr std::string_view kScriptCall = "script_call";          // (thread, fnRef*, argc, args*, ret*, retc)
constexpr std::string_view kScriptVmEntry = "script_vm_entry";   // VM run(thread), via its thunk
constexpr std::string_view kVmOpcodeMul = "vm_opcode_multiplier"; // VALUE: opcode = (u16)(raw * mul)
constexpr std::string_view kTlsScriptThread = "tls_script_thread"; // VALUE: TLS block offset of current thread
constexpr std::string_view kScriptMgrUpdate = "script_mgr_update"; // per-frame update, tick candidate (Q7)
constexpr std::string_view kGameModeObj = "game_mode_obj";        // address of the global holding the mode object*
constexpr std::string_view kModeLayout = "game_mode_layout";      // anchor: mov dword [rcx+48h], joaat("DefaultGameMode")
constexpr std::string_view kProgramLink = "script_program_link";  // void(program*): imports, types, engine patches
constexpr std::string_view kBuiltinTypes = "script_builtin_types"; // 102 x 136-byte type records
constexpr std::string_view kNativeBase = "script_native_base";    // global: handler = [base] + operand
constexpr std::string_view kOperandKeyA = "script_operand_key";   // 8-byte xor key for the first operand block
constexpr std::string_view kOperandMul = "script_operand_mul";    // u16 per-byte multiplier (0x6D)
// Script instances and the engine's run-as-script-thread scope (TASKS T1.3)
constexpr std::string_view kInstanceGet = "script_instance_get";   // instance*(program*, u32 tls slot): get or create
constexpr std::string_view kInstances = "script_instances";        // {u32 cap, u32 count, slot** items}; *item = instance*
constexpr std::string_view kScopeEnter = "script_scope_enter";     // (instance*, thread* or 0, scope*, bool activate, u32 id)
constexpr std::string_view kScopeLeave = "script_scope_leave";     // (scope*)
// Entities (TASKS T1.7/T1.8, vi_ecs.h)
constexpr std::string_view kEntityResolve = "entity_resolve";       // object*(const ref16*): any script object, or 0
constexpr std::string_view kEntityResolvePed = "entity_resolve_ped"; // object*(const ref16*): IsA(CPed) or 0
constexpr std::string_view kEntityMakeRef = "entity_make_ref";      // (object*, ref16* out, 2): object -> reference
constexpr std::string_view kEcsMainWorld = "ecs_main_world";        // world record the fixed-slot lookups read
constexpr std::string_view kPlayerPedObj = "player_ped_object";     // global: the player's CPed object* (0 when none)
constexpr std::string_view kPoolPeds = "pool_peds";                 // global: pool* holding CPed objects (vi_ecs.h pool::)
constexpr std::string_view kPoolVehicles = "pool_vehicles";         // global: pool* of the "Vehicles" pool config
constexpr std::string_view kPoolObjects = "pool_objects";           // global: pool* of the "Object" pool config
// Build id (T1.13): char[64] the platform init copies the title version into (0x143DA1560)
constexpr std::string_view kVersionString = "game_version_string";
// Streaming (T1.10): (strIndex* out, const char* path) -> strIndex of an already registered object, or
// 0x3FFFFF. Extension -> type -> module, slot 2 = find by name hash (ScriptStore's 0x141D3D110 only looks up).
constexpr std::string_view kStreamingFind = "streaming_find_object";
// Streaming registration (T1.10): module* modules[type]; a module (fwAssetStore-like) registers a
// name with vtable slot 28: AddSlot(module, strIndex* out, u32 nameHash), which pops a free slot and
// inserts name -> index into the module's name map (streaming_name_map_insert). Slot 2 finds.
constexpr std::string_view kStreamingModules = "streaming_modules";        // module* [type], index 255 = none
constexpr std::string_view kStreamingMapInsert = "streaming_name_map_insert"; // (map* = module + 0x80, u32 hash, u32 index)
constexpr std::size_t kModuleSlotFind = 2;   // (module, strIndex* out, {u32 kind, u32 hash}*) -> 0x3FFFFF if absent
constexpr std::size_t kModuleSlotAdd = 28;   // (module, strIndex* out, u32 hash), ScriptStore 0x142994200
}  // namespace target


std::vector<scan::Target> XboxTargets() {
    using namespace scan;
    std::vector<Target> t;
    // atStringHash-shaped: wrapper calls the partial hash, then the joaat
    // finalisation (key*9; key ^= key>>11; key += key<<15). The binary has
    // THREE wrappers of this exact shape. Called through `shvi_scan --hash`:
    // 0x144FC21D0 and 0x14221F180 both behave as atStringHash (case fold,
    // '\' = '/', quote-aware); 0x144DD1900 is a raw case-sensitive data hash.
    // Candidate 0 pins 0x144FC21D0's inner prologue (null check, '"' test);
    // candidate 1 is the bare shape, which leaves the two equivalent
    // functions and so stays ambiguous (by design: the scanner wants one).
    // Either way the validator calls the function and keeps only what equals Joaat().
    // That needs executable code: true in-game, and shvi_scan maps the image
    // executable before scanning.
    t.push_back({target::kStringHash,
                 {{"48 83 EC 28 E8 17 00 00 00 8D 04 C0 89 C1 C1 E9 0B 31 C1 89 C8 C1 E0 0F 01 C8 48 83 C4 28 C3 "
                   "CC 48 85 C9 74 ? 44 0F B6 01 89 D0 41 83 F8 22",
                   {}, "0x144FC21D0, Xbox ts 1794606036"},
                  {"48 83 EC 28 E8 ? ? ? ? 8D 04 C0 89 C1 C1 E9 0B 31 C1 89 C8 C1 E0 0F 01 C8 48 83 C4 28 C3",
                   {}, "bare wrapper shape; validator picks the case-folding one"}},
                 true,
                 [](std::uintptr_t fn) { return probes::StringHashMatchesJoaat(fn, nullptr); }});
    // ScriptStore static init: lea rcx, store; lea rdx, "ScriptStore"; mov r8d, 89; mov r9d, 1
    t.push_back({target::kScriptStore,
                 {{"48 8D 0D ? ? ? ? 48 8D 15 ? ? ? ? 41 B8 59 00 00 00 41 B9 01 00 00 00",
                   {Add(3), Rip()}, "0x149DD7BC8 via 0x145CD9BA0, Xbox ts 1794606036"},
                  {"48 8D 0D ? ? ? ? 48 8D 15 ? ? ? ? 41 B8 ? 00 00 00 41 B9 01 00 00 00 C7 44 24 28 31 00 00 00",
                   {Add(3), Rip()}, "type id changed"}},
                 true});
    // Hash-keyed parameter getters, called as `mov ecx, hash; call` from hot
    // SIMD code (0x1417CBB00). Value semantics unverified at runtime.
    t.push_back({target::kParamFloat,
                 {{"56 48 8B 15 ? ? ? ? 8B 02 48 85 C0 74 ? 41 89 C8 48 8B 52 08", {}, "0x141B89C10, Xbox ts 1794606036"}},
                 false});
    t.push_back({target::kParamInt,
                 {{"56 48 8B 15 ? ? ? ? 8B 42 20 48 85 C0 74 ? 41 89 C8 48 8B 52 28", {}, "0x141B89E10, Xbox ts 1794606036"}},
                 false});
    t.push_back({target::kParamVector,
                 {{"56 57 4C 8B 05 ? ? ? ? 41 8B 40 10 48 85 C0 74 ? 41 89 D1 4D 8B 40 18", {}, "0x141B89D10, Xbox ts 1794606036"}},
                 false});
    t.push_back({target::kParamTable,
                 {{"56 48 8B 15 ? ? ? ? 8B 02 48 85 C0 74 ? 41 89 C8 48 8B 52 08", {Add(4), Rip()},
                   "rip global read by param_get_float"}},
                 false});

    // --- script VM (outcome (b)); optional until the native path is known ---
    t.push_back({target::kScriptCall,
                 {{"41 57 41 56 41 54 56 57 55 53 48 83 EC 30 48 8B 41 08 48 89 CE 65 48 8B 0C 25 58 00 00 00 "
                   "4C 89 CB 44 89 C5 49 89 D6",
                   {}, "0x143DE1F10, Xbox ts 1794606036"},
                  // VIctory rewrites the 9-byte gs:[58h] read (call rel32 + 4-byte nop); same length.
                  {"41 57 41 56 41 54 56 57 55 53 48 83 EC 30 48 8B 41 08 48 89 CE ? ? ? ? ? ? ? ? ? "
                   "4C 89 CB 44 89 C5 49 89 D6",
                   {}, "same, TLS read rewritten by a host (VIctory)"}},
                 false});
    // mov r12,[r14+tls]; mov [r14+tls],rsi; call vm; mov [r14+tls],r12
    t.push_back({target::kScriptVmEntry,
                 {{"49 89 B6 ? ? ? ? E8 ? ? ? ? 4D 89 A6", {Add(8), Rip()}, "thunk 0x143DE2540 in script_call"}},
                 false});
    t.push_back({target::kTlsScriptThread,
                 {{"4C 8B 30 4D 8B A6 ? ? ? ? 49 89 B6 ? ? ? ? E8", {Add(6), ReadI32()},
                   "0x1478 in script_call, Xbox ts 1794606036"}},
                 false,
                 [](std::uintptr_t off) { return off >= 0x100 && off < 0x10000 && (off & 7) == 0; }});
    // movzx eax, word [rsi]; ...; imul eax, eax, MUL; movzx ebx, ax; jmp [r12+rbx*8]
    t.push_back({target::kVmOpcodeMul,
                 {{"0F B7 06 4C 89 FE 69 C0 ? ? ? ? 0F B7 D8 41 FF 24 DC", {Add(8), ReadI32()},
                   "0x3315 at 0x143DE266B, Xbox ts 1794606036"},
                  {"69 C7 ? ? ? ? 48 89 8C 24 ? ? ? ? 0F B7 D8 41 FF 24 DC", {Add(2), ReadI32()},
                   "first-dispatch copy at 0x143DE2601"}},
                 false,
                 [](std::uintptr_t mul) { return (mul & 1) != 0 && mul < 0x10000; }});  // odd = bijection on u16
    // lea rcx, update; mov edx, 0x0B3A5867; call skeleton_register (two update groups, same function)
    t.push_back({target::kScriptMgrUpdate,
                 {{"48 8D 0D ? ? ? ? BA 67 58 3A 0B E8", {Add(3), Rip()},
                   "0x1429DFAF0 registered in 0x1458A04D0 and 0x1458A1490"}},
                 false});

    // --- game mode (guard, Q10) ---
    // init phase 8: mov rcx, [g_mode]; add rsp, 28h; pop rdi; pop rsi; jmp setup (sub_141DB2820)
    t.push_back({target::kGameModeObj,
                 {{"48 8B 0D ? ? ? ? 48 83 C4 28 5F 5E E9", {Add(3), Rip()}, "qword_14AAE3B70, Xbox ts 1794606036"},
                  {"48 8B 35 ? ? ? ? 48 89 F1 E8 ? ? ? ? 8B 4E 40", {Add(3), Rip()}, "phase 16: mov rsi,[g]; ...; mov ecx,[rsi+40h]"}},
                 false});
    // sub_141B6B6B0: mov rsi, rcx; mov dword [rcx+48h], 31B22B23h. Proves the +0x48 field for this build.
    t.push_back({target::kModeLayout,
                 {{"48 89 CE C7 41 48 23 2B B2 31", {}, "0x141B6B6BE, Xbox ts 1794606036"}},
                 false});

    // --- script runtime (Q4 fourth pass); optional, used by the inventory and tools ---
    // cmp word [rcx+18h], 6Fh (resource version 111); int3; mov rax, [rsi+148h] (imports)
    t.push_back({target::kProgramLink,
                 {{"56 57 53 48 83 EC 30 66 83 79 18 6F 48 89 CE 74 01 CC 48 8B 86 48 01 00 00",
                   {}, "0x143E09470, Xbox ts 1794606036"}},
                 false});
    // &table[17 * i]: shl rcx, 7; lea rcx, [rcx+rax*8]; lea rax, table; add rax, rcx; ret
    t.push_back({target::kBuiltinTypes,
                 {{"89 C8 48 89 C1 48 C1 E1 07 48 8D 0C C1 48 8D 05 ? ? ? ? 48 01 C8 C3", {Add(16), Rip()},
                   "0x14ABC3CB0 via 0x14121E850, Xbox ts 1794606036"}},
                 false});
    // first program load: lea rcx, anchor; sub rcx, rax; mov [base], rcx
    t.push_back({target::kNativeBase,
                 {{"48 8D 0D ? ? ? ? 48 29 C1 48 89 0D", {Add(13), Rip()}, "0x1498C1810 in 0x141C18340, Xbox ts 1794606036"}},
                 false});
    // VM prologue: lea rsi, [rcx+2]; vpxor xmm0, xmm0, [key]; vpmovzxbw; vpmullw
    t.push_back({target::kOperandKeyA,
                 {{"48 8D 71 02 C5 F9 EF 05 ? ? ? ? C4 E2 79 30 C0 C5 F9 D5 C6", {Add(8), Rip()},
                   "0x146178EE0 in 0x143DE2550, Xbox ts 1794606036"}},
                 false});
    // VM prologue: vpbroadcastw xmm6, [mul]; mov rcx, [rax]
    t.push_back({target::kOperandMul,
                 {{"C4 E2 79 79 35 ? ? ? ? 48 8B 08 48 8B 40 08", {Add(5), Rip()}, "word_14615957C, Xbox ts 1794606036"}},
                 false});

    // --- script instances and thread scope (T1.3); optional, nothing uses them yet ---
    // gs:58h TLS block; lea r14, [rax+r8*8+0F80h]; mov rax, [same]; test; jz; cmp [rax+380h], rcx
    t.push_back({target::kInstanceGet,
                 {{"41 57 41 56 56 57 48 83 EC 28 65 48 8B 04 25 58 00 00 00 41 89 D0 48 8B 00 4E 8D B4 C0 ? ? 00 00 "
                   "4A 8B 84 C0 ? ? 00 00 48 85 C0 74 ? 48 39 88",
                   {}, "0x144EAC510, Xbox ts 1794606036"}},
                 false});
    // clear pass over all instances: mov esi, [vec+4]; test rsi,rsi; jz; mov rdi, [vec+8]
    t.push_back({target::kInstances,
                 {{"8B 35 ? ? ? ? 48 85 F6 74 ? 48 8B 3D ? ? ? ? 31 DB 48 8B 04 DF 48 8B 00", {Add(2), Rip(), Add(-4)},
                   "xmmword_1498FADC8 via 0x143EFA130, Xbox ts 1794606036"},
                  {"4D 89 3E E8 ? ? ? ? 8B 05 ? ? ? ? 3B 05", {Add(10), Rip(), Add(-4)}, "push in script_instance_get"}},
                 false});
    t.push_back({target::kScopeEnter,
                 {{"41 57 41 56 41 54 56 57 53 48 83 EC 28 4C 8D 7C 24 ? 49 89 CE 44 89 CB 4C 89 C7 48 89 D6 4C 89 F9 E8",
                   {}, "0x140066080, Xbox ts 1794606036"}},
                 false});
    // mov rsi,[rcx+10h]; ...; mov rax,[r14+tls]; cmp byte [rax+11h], 0
    t.push_back({target::kScopeLeave,
                 {{"41 56 56 57 55 53 48 83 EC 20 65 48 8B 04 25 58 00 00 00 48 8B 71 10 48 89 CF 4C 8B 30 49 8B 86 ? ? 00 00 "
                   "80 78 11 00",
                   {}, "0x140065FD0, Xbox ts 1794606036"},
                  // VIctory rewrites the 9-byte gs:[58h] read here too (seen live 2026-11-25): without this
                  // candidate the leave function is not found and the scope mode silently falls back to none.
                  {"41 56 56 57 55 53 48 83 EC 20 ? ? ? ? ? ? ? ? ? 48 8B 71 10 48 89 CF 4C 8B 30 49 8B 86 ? ? 00 00 "
                   "80 78 11 00",
                   {}, "same, TLS read rewritten by a host (VIctory)"}},
                 false});

    // --- entities (T1.7/T1.8); optional, used by the entity API ---
    // cmp qword [rcx], 0; jz; mov eax, [gen]; mov rsi, rcx; mov r15, FFFFFFFF00000000h; mov r12, 1_00000000h
    t.push_back({target::kEntityResolve,
                 {{"41 57 41 56 41 54 56 57 53 48 83 EC 38 48 83 39 00 0F 84 ? ? ? ? 8B 05 ? ? ? ? 48 89 CE "
                   "49 BF 00 00 00 00 FF FF FF FF 49 BC 00 00 00 00 01 00 00 00 48 8D 3D",
                   {}, "0x1404372D0, Xbox ts 1794606036"}},
                 false});
    // call entity_resolve; test; jz; mov rsi, rax; mov rax, [rax]; mov edx, atStringHash("CPed"); call [rax+8]
    t.push_back({target::kEntityResolvePed,
                 {{"56 48 83 EC 20 E8 ? ? ? ? 48 85 C0 74 ? 48 89 C6 48 8B 00 BA 59 16 82 94 48 89 F1 FF 50 08 "
                   "84 C0 74 ? 48 89 F0",
                   {}, "0x14526E340, Xbox ts 1794606036"}},
                 false});
    // zero a 16-byte temp; cmp r8d, 2; jz; cmp r8d, 1; jnz; mov rcx, rdi; call
    t.push_back({target::kEntityMakeRef,
                 {{"41 56 56 57 53 48 83 EC 38 C5 F8 57 C0 48 89 D6 48 89 CF C5 F8 29 44 24 20 41 83 F8 02 74 ? "
                   "41 83 F8 01 75 ? 48 89 F9 E8",
                   {}, "0x1402A6520, Xbox ts 1794606036"}},
                 false});
    // Every fixed-slot lookup: and eax, 3E0000h; cmp eax, 60000h; jnz; and ecx, 1FFFFh;
    // imul ecx, [record+14h]. All hits must agree on the record (record = disp target - 0x14).
    t.push_back({target::kEcsMainWorld,
                 {{"89 C8 25 00 00 3E 00 3D 00 00 06 00 75 ? 81 E1 FF FF 01 00 0F AF 0D", {Add(23), Rip(), Add(-0x14)},
                   "ymmword_14ABBEEB8 via 0x144D9F7C0, Xbox ts 1794606036"}},
                 false});
    // Handler 0x144504480's command 0x145172940: zero out; mov rcx, [player]; test; jz; mov r8d, 2; jmp entity_make_ref
    t.push_back({target::kPlayerPedObj,
                 {{"C5 F8 57 C0 48 89 CA C5 F8 11 01 48 8B 0D ? ? ? ? 48 85 C9 74 ? 41 B8 02 00 00 00 E9", {Add(14), Rip()},
                   "qword_14AB56E38 via 0x145172940, Xbox ts 1794606036"}},
                 false});
    // 0x140D36890 turns a CPed (from entity_resolve_ped) into a pool handle:
    // mov rcx, [pool]; xor edx, edx; sub rbx, [rcx]; mov r8d, [rcx+8]; mov rax, rbx; div r8; mov rcx, [rcx+28h]
    t.push_back({target::kPoolPeds,
                 {{"48 89 C3 EB ? 48 8B 0D ? ? ? ? 31 D2 48 2B 19 44 8B 41 08 48 89 D8 49 F7 F0 48 8B 49 28", {Add(8), Rip()},
                   "qword_14ABB6918 via 0x140D36890, Xbox ts 1794606036"}},
                 false});
    // Pool creation (T1.8): size = pool_config_size(cfg, n, atStringHash(name), 1); pool = new(56);
    // pool_init(pool, size, item size); mov [global], pool. The name hash pins the pool:
    // "Vehicles" 0x74B31BE3 (0x1424DE2E0), "Object" 0x39958261 (0x145AD8EC0). Same shape
    // and pool_init (0x1416CBE00) as the "Peds" pool 0x8DA12117 (0x141D811A0).
    t.push_back({target::kPoolVehicles,
                 {{"41 B8 E3 1B B3 74 41 B9 01 00 00 00 48 8B 48 08 8B 50 10 E8 ? ? ? ? B9 38 00 00 00 89 C6 E8 ? ? ? ? "
                   "48 89 C7 48 85 C0 74 ? 48 89 F9 89 F2 41 B8 ? ? 00 00 48 C7 47 20 00 00 00 00 E8 ? ? ? ? 48 89 3D",
                   {Add(71), Rip()}, "qword_14ABBE8C8 via 0x1424DE2E0, Xbox ts 1794606036"}},
                 false});
    t.push_back({target::kPoolObjects,
                 {{"41 B8 61 82 95 39 41 B9 01 00 00 00 48 8B 48 08 8B 50 10 E8 ? ? ? ? 31 C9 B2 05 89 C6 E8 ? ? ? ? "
                   "48 8D 4C 24 20 48 89 C2 E8 ? ? ? ? B9 38 00 00 00 E8 ? ? ? ? 48 89 C7 48 85 C0 74 ? 48 89 F9 89 F2 "
                   "41 B8 ? ? 00 00 48 C7 47 20 00 00 00 00 E8 ? ? ? ? 48 8B 4C 24 20 48 89 3D",
                   {Add(98), Rip()}, "qword_14ABBE2E8 via 0x145AD8EC0, Xbox ts 1794606036"}},
                 false});
    // Build id (T1.13). The exe has no version resource; the title version
    // ("major.minor.patch...") is copied from the platform's init parameters at
    // boot: lea rcx, version; lea rdx, src; mov r8d, 64; ...; call strncpy-like.
    // The engine reads it back with sscanf("%d.%d.%d") (0x145C38400). Empty
    // until then, so the profile reads it on the game thread, not at Resolve.
    t.push_back({target::kVersionString,
                 {{"48 8D 0D ? ? ? ? 48 8D 15 ? ? ? ? 41 B8 40 00 00 00 48 89 3D ? ? ? ? E8", {Add(3), Rip()},
                   "0x146C32222 in 0x143DA1560, Xbox ts 1794606036"},
                  {"48 8D 0D ? ? ? ? 48 8D 15 ? ? ? ? 49 89 D8 4D 89 F1 89 03 41 89 06 41 89 07", {Add(3), Rip()},
                   "sscanf(version, \"%d.%d.%d\") in 0x145C38400"}},
                 false});
    // Streaming lookup (T1.10): *out = 0xFFFFFFF; ext = strrchr(path, '.'); type = ext_to_type(ext)
    // (0x14056EE50); module = modules[type] (0x1455AEC90, table qword_14764AA10);
    // module->vtable[2](&index, {3, hash(name)}). Slot 2 is a pure lookup in the module's name map
    // (ScriptStore 0x141D3D110: hash chain at +0x90/+0x98, entries at +0x80, miss = 0x3FFFFF), so this
    // finds objects; it does not register new ones. Nothing calls it yet.
    // Registration half (T1.10, q73/q74): modules[type] is read by 0x1455AEC90
    // (cmp ecx, 255; jz; movsxd rax, ecx; lea rdx, table; mov rax, [rdx+rax*8]; ret).
    t.push_back({target::kStreamingModules,
                 {{"81 F9 FF 00 00 00 74 0F 48 63 C1 48 8D 15 ? ? ? ? 48 8B 04 C2 C3", {Add(14), Rip()},
                   "qword_14764AA10 via 0x1455AEC90, Xbox ts 1794606036"}},
                 false});
    // The name-map insert every AddSlot (vtable slot 28) ends with: map = module + 0x80,
    // buckets at map +0x10, bucket count at map +0x18, free entry at map +0x1C.
    t.push_back({target::kStreamingMapInsert,
                 {{"44 8B 51 1C 41 89 D1 41 83 FA FF 74 ? 44 89 C8 31 D2 45 89 D2 F7 71 18", {},
                   "0x1455AA720, Xbox ts 1794606036"}},
                 false});
    t.push_back({target::kStreamingFind,
                 {{"41 56 56 57 55 53 48 81 EC 50 01 00 00 49 89 D6 48 89 CE C7 01 FF FF FF 0F E8 ? ? ? ? 4C 89 F1 E8",
                   {}, "0x142756B60, Xbox ts 1794606036"}},
                 false});
    return t;
}

// --- script inventory: a read-only detour on program link ---
// Logs each program as it is linked (name hash, code, types, imports, patches)
// so the first runtime session shows which scripts exist and checks the
// layout in vi_script.h. It never writes to the program.
struct LinkHook {
    void* target = nullptr;
    void (*original)(void*) = nullptr;
    std::atomic<int> logged{0};
};
LinkHook g_link;
constexpr int kMaxInventoryLines = 4000;

struct ProgramInfo {
    std::uint32_t name, types, imports, patches;
    std::uintptr_t code;
    bool obfuscated, valid;
};

// No C++ objects in here: __try can't coexist with unwinding in one frame.
bool ReadProgram(std::uintptr_t p, ProgramInfo* out) {
    __try {
        gta6::script::ProgramView v(p);
        out->valid = v.LooksValid();
        out->name = v.NameHash();
        out->types = v.TypeCount();
        out->imports = v.ImportCount();
        out->patches = v.PatchCount();
        out->code = v.Code();
        out->obfuscated = v.Obfuscated();
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}

// --- case-139 census (TASKS T2.2): off unless <game>\shvi\native_census.on exists ---
// For each linked program: walk its code, list every native call as
// {program, site, handler rva, argc, retc, handler id} in shvi\native_census.tsv.
// The program's code size is not known statically (RESEARCH_PLAN Q4, T1.11):
// the walk is bounded by the data block that follows the code (+0xF0 - +0xE8),
// and the log line says how many 2-byte resyncs that took, which shows whether
// the bound was right.
struct Census {
    std::FILE* out = nullptr;
    std::uintptr_t nativeBaseGlobal = 0, imageBase = 0;
    std::size_t imageSize = 0;
    std::atomic<int> programs{0};
};
Census g_census;
constexpr int kMaxCensusPrograms = 2000;
constexpr std::size_t kMaxCodeBytes = 64u << 20;
constexpr std::size_t kMaxCallsPerProgram = 1u << 16;
gta6::script::NativeCall g_censusCalls[kMaxCallsPerProgram];

struct CensusResult {
    std::uint32_t name;
    std::size_t calls, instructions, resyncs, codeSize;
    std::uintptr_t nativeBase;
    bool ok;
};

// No C++ objects with destructors in here (__try).
bool SehCensus(std::uintptr_t p, CensusResult* r) {
    __try {
        namespace sc = gta6::script;
        sc::ProgramView v(p);
        r->name = v.NameHash();
        std::uintptr_t code = v.Code(), data = v.Data();
        if (!v.LooksValid() || !code || data <= code || data - code > kMaxCodeBytes) return false;
        r->codeSize = data - code;
        r->nativeBase = *reinterpret_cast<const std::uintptr_t*>(g_census.nativeBaseGlobal);
        std::size_t n = 0;
        auto st = sc::ForEachNativeCall(reinterpret_cast<const std::uint8_t*>(code), r->codeSize, v.Obfuscated(),
                                        sc::kXboxKeys, sc::kXboxOpcodeMul, [&](const sc::NativeCall& c) {
                                            if (n < kMaxCallsPerProgram) g_censusCalls[n++] = c;
                                        });
        r->calls = n;
        r->instructions = st.instructions;
        r->resyncs = st.resyncs;
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}

bool SehHandlerId(std::uintptr_t fn, std::uint64_t* id) {
    __try {
        // The id sits in the cold block the `js` jumps to, which is past the handler's body: 64 bytes
        // reached none of them on the live image (run of 2026-11-25). A page is enough for a short jump;
        // a read past the mapping is caught below.
        auto v = gta6::script::HandlerId(reinterpret_cast<const std::uint8_t*>(fn), 4096);
        if (!v) return false;
        *id = *v;
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}

void CensusProgram(void* program) {
    if (!g_census.out || g_census.programs.fetch_add(1) >= kMaxCensusPrograms) return;
    CensusResult r{};
    if (!SehCensus(reinterpret_cast<std::uintptr_t>(program), &r)) {
        std::fprintf(g_census.out, "# program %p: unreadable or no code/data bound, skipped\n", program);
        return;
    }
    std::fprintf(g_census.out, "# program 0x%08X: %zu bytes, %zu instructions, %zu resyncs, %zu native calls\n", r.name,
                 r.codeSize, r.instructions, r.resyncs, r.calls);
    for (std::size_t i = 0; i < r.calls; ++i) {
        const auto& c = g_censusCalls[i];
        std::uintptr_t fn = r.nativeBase + c.handlerOffset;
        std::uint64_t id = 0;
        bool haveId = fn > g_census.imageBase && fn < g_census.imageBase + g_census.imageSize && SehHandlerId(fn, &id);
        std::fprintf(g_census.out, "%08X\t%X\t%llX\t%u\t%u\t%s%016llX\n", r.name, c.site,
                     static_cast<unsigned long long>(fn - g_census.imageBase), c.argc, c.retc, haveId ? "" : "?",
                     static_cast<unsigned long long>(id));
    }
    std::fflush(g_census.out);
}

// Only allocated diagnostic bytecode is written. Existing code, sizes and frame PCs stay intact.
bool ExperimentalVehicleEnabled() {
    const char* value = std::getenv("SHVI_EXPERIMENTAL_VEHICLE");
    return value && std::strcmp(value, "1") == 0;
}
bool SehVehicleDonor(std::uintptr_t program, std::uint8_t* donor, std::uintptr_t* code) {
    __try {
        namespace ve = gta6::vehicle_experiment;
        const auto count = *reinterpret_cast<const std::uint32_t*>(program + 0x2C);
        const auto types = *reinterpret_cast<const std::uintptr_t*>(program + 0x30);
        if (!types || count <= ve::kTaskType ||
            *reinterpret_cast<const std::uint32_t*>(program + 0xF8) != ve::kCodeSize) return false;
        const auto record = types + ve::kTaskType * gta6::script::type::kStride;
        const auto base = *reinterpret_cast<const std::uintptr_t*>(record + 0x20);
        if (!base || !ve::ValidTaskType(*reinterpret_cast<const std::uint32_t*>(record + 0x1C),
                                      *reinterpret_cast<const std::uint32_t*>(record + 0x34),
                                      *reinterpret_cast<const std::uint32_t*>(base + 0x1C))) return false;
        *code = *reinterpret_cast<const std::uintptr_t*>(program + 0xE8);
        if (!*code) return false;
        std::memcpy(donor, reinterpret_cast<const void*>(*code + ve::kPedOffset), ve::kPedWrapper.size());
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) { return false; }
}
// Last 256 bytes of the committed read-write view holding the program's end; they and at least 4 KiB
// before them must be zero. The program ends at the larger of its code end and its import table end.
bool SehVehicleTail(std::uintptr_t program, std::uintptr_t code, const std::uint8_t* bytes, std::size_t n,
                    std::uintptr_t* out) {
    __try {
        namespace ve = gta6::vehicle_experiment;
        const auto imports = *reinterpret_cast<const std::uintptr_t*>(program + gta6::script::program::kImports);
        const auto importCount = *reinterpret_cast<const std::uint32_t*>(program + gta6::script::program::kImportCount);
        std::uintptr_t last = code + ve::kCodeSize;
        if (imports > last && importCount < 4096) last = std::max(last, imports + importCount * 24u);
        MEMORY_BASIC_INFORMATION memory{};
        if (!VirtualQuery(reinterpret_cast<void*>(last), &memory, sizeof(memory)) || memory.State != MEM_COMMIT ||
            memory.Protect != PAGE_READWRITE) return false;
        const auto regionEnd = reinterpret_cast<std::uintptr_t>(memory.BaseAddress) + memory.RegionSize;
        const auto stub = regionEnd - 0x100;
        if (stub < last + 0x1000 || stub - code > UINT32_MAX) return false;
        const auto* p = reinterpret_cast<const std::uint8_t*>(stub - 0x1000);
        bool zero = true, ours = std::equal(bytes, bytes + n, reinterpret_cast<const std::uint8_t*>(stub));
        for (std::size_t i = 0; i < 0x1100 && !ours; ++i) zero = zero && p[i] == 0;
        if (!zero && !ours) return false;
        if (!ours) std::memcpy(reinterpret_cast<void*>(stub), bytes, n);
        *out = stub;
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) { return false; }
}
bool VehicleStubOffset(std::uintptr_t program, std::uint32_t* offset) {
    namespace ve = gta6::vehicle_experiment;
    std::array<std::uint8_t, ve::kPedWrapper.size()> donor{};
    std::uintptr_t code = 0;
    if (!SehVehicleDonor(program, donor.data(), &code)) {
        SHVI_LOG("vehicle experiment: program or task metadata validation failed");
        return false;
    }
    auto bytes = ve::Build(donor.data(), donor.size());
    if (!bytes) {
        SHVI_LOG("vehicle experiment: donor bytecode differs from expected wrapper");
        return false;
    }
    struct Stub { std::uintptr_t code; std::uint32_t offset; };
    static std::mutex mutex;
    static std::unordered_map<std::uintptr_t, Stub> stubs;
    std::lock_guard lock(mutex);
    if (auto i = stubs.find(program); i != stubs.end() && i->second.code == code) {
        *offset = i->second.offset;
        return true;
    }
    SYSTEM_INFO info{};
    GetSystemInfo(&info);
    const auto granularity = static_cast<std::uintptr_t>(info.dwAllocationGranularity);
    const auto end = code + UINT32_MAX;
    auto candidate = (code + ve::kCodeSize + granularity - 1) & ~(granularity - 1);
    while (candidate < end && end - candidate >= info.dwPageSize) {
        MEMORY_BASIC_INFORMATION memory{};
        if (!VirtualQuery(reinterpret_cast<void*>(candidate), &memory, sizeof(memory))) break;
        if (memory.State == MEM_FREE) {
            void* stub = VirtualAlloc(reinterpret_cast<void*>(candidate), info.dwPageSize,
                                      MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
            if (stub) {
                const auto address = reinterpret_cast<std::uintptr_t>(stub);
                if (address < code || address - code > UINT32_MAX) {
                    VirtualFree(stub, 0, MEM_RELEASE);
                    return false;
                }
                std::memcpy(stub, bytes->data(), bytes->size());
                DWORD old = 0;
                if (!VirtualProtect(stub, info.dwPageSize, PAGE_READONLY, &old)) {
                    VirtualFree(stub, 0, MEM_RELEASE);
                    return false;
                }
                *offset = static_cast<std::uint32_t>(reinterpret_cast<std::uintptr_t>(stub) - code);
                stubs[program] = {code, *offset}; // The VM may retain the bytecode, so keep it for the process.
                SHVI_LOG("vehicle experiment: standalone wrapper offset 0x%X, original code unchanged", *offset);
                return true;
            }
        }
        const auto next = reinterpret_cast<std::uintptr_t>(memory.BaseAddress) + memory.RegionSize;
        if (next <= candidate || next > end) break;
        candidate = (next + granularity - 1) & ~(granularity - 1);
    }
    // Emulated guest memory reserves the whole window, so nothing is MEM_FREE. Fall back to the zero
    // tail of the committed view that ends the program (after its import table), far from its last byte.
    std::uintptr_t tail = 0;
    if (!SehVehicleTail(program, code, bytes->data(), bytes->size(), &tail)) {
        SHVI_LOG("vehicle experiment: no free page near the code and no usable zero tail");
        return false;
    }
    *offset = static_cast<std::uint32_t>(tail - code);  // not cached: re-checked on every call
    SHVI_LOG("vehicle experiment: wrapper in program tail at %p, offset 0x%X, original code unchanged",
             reinterpret_cast<void*>(tail), *offset);
    return true;
}

// Linked programs by name hash, for ABI 1.6 script_function_call. Programs stay loaded for the session
// in this build; a relinked name replaces its entry.
std::mutex g_programsMu;
std::unordered_map<std::uint32_t, std::uintptr_t> g_programs;

void ProgramLinkDetour(void* program) {
    g_link.original(program);
    CensusProgram(program);
    {
        ProgramInfo pi{};
        if (ReadProgram(reinterpret_cast<std::uintptr_t>(program), &pi) && pi.valid) {
            std::lock_guard lock(g_programsMu);
            g_programs[pi.name] = reinterpret_cast<std::uintptr_t>(program);
        }
    }
    if (g_link.logged.fetch_add(1) >= kMaxInventoryLines) return;
    ProgramInfo i{};
    if (!ReadProgram(reinterpret_cast<std::uintptr_t>(program), &i)) {
        SHVI_LOG("gta6: script linked %p (unreadable)", program);
        return;
    }
    SHVI_LOG("gta6: script linked %p name 0x%08X code %p types %u imports %u patches %u%s%s", program, i.name,
             reinterpret_cast<void*>(i.code), i.types, i.imports, i.patches, i.obfuscated ? " obfuscated" : "",
             i.valid ? "" : " LAYOUT-MISMATCH");
}

bool InstallLinkHook(std::uintptr_t fn) {
    if (!fn || g_link.target) return false;
    MH_STATUS st = MH_Initialize();
    if (st != MH_OK && st != MH_ERROR_ALREADY_INITIALIZED) return false;
    void* original = nullptr;
    auto target = reinterpret_cast<void*>(fn);
    if (MH_CreateHook(target, reinterpret_cast<void*>(&ProgramLinkDetour), &original) != MH_OK) return false;
    g_link.original = reinterpret_cast<void (*)(void*)>(original);
    g_link.target = target;
    return MH_EnableHook(target) == MH_OK;
}

// --- thread layout check: a read-only detour on script_call (TASKS T1.2) ---
// Logs the first threads the VM runs and whether they fit vi_script.h's
// thread layout (ThreadView::LooksValid). It reads, never writes, and only
// for the first kMaxThreadLines distinct threads.
using ScriptCallFn = std::int64_t (*)(void*, void*, std::uint32_t, const void*, void*, std::uint32_t);
struct CallHook {
    void* target = nullptr;
    ScriptCallFn original = nullptr;
    std::atomic<int> logged{0};
    std::atomic<std::uintptr_t> seen[32] = {};
    std::atomic<std::uint64_t> calls{0};  // T1.4: scripts resume through new script_calls, so this grows per frame
};
CallHook g_call;
constexpr int kMaxThreadLines = 32;

struct ThreadInfo {
    std::uintptr_t owner, statics, root, current;
    std::uint32_t depth;
    std::uint8_t state;
    std::size_t frames;
    bool valid;
};

// No C++ objects in here: __try can't coexist with unwinding in one frame.
bool ReadThread(std::uintptr_t t, ThreadInfo* out) {
    __try {
        gta6::script::ThreadView v(t);
        out->valid = v.LooksValid();
        out->owner = v.Owner();
        out->statics = v.Statics();
        out->root = v.RootProgram();
        out->state = v.State();
        out->depth = v.CallDepth();
        out->frames = out->valid ? v.FrameCount() : 0;
        out->current = out->valid ? v.CurrentProgram() : 0;
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}

bool FirstSighting(std::uintptr_t t) {
    for (auto& s : g_call.seen) {
        std::uintptr_t cur = s.load(std::memory_order_relaxed);
        if (cur == t) return false;
        if (cur == 0 && s.compare_exchange_strong(cur, t)) return true;
        if (cur == t) return false;
    }
    return false;  // table full: stop logging
}

void TickAfterScriptCall();  // below, with the tick state
void TickAfterScriptCall();
thread_local void* t_tickThread = nullptr;

// script_call's function reference: code offset, then the program (0x143DE1F10 reads [fn] and [fn+8]).
struct ScriptFnRef {
    std::uint32_t offset;
    std::uint32_t pad;
    std::uintptr_t program;
};
// No C++ objects in here: __try can't coexist with unwinding in one frame.
bool SehScriptCall(ScriptCallFn call, void* thread, ScriptFnRef* ref, std::uint32_t argc, const std::uint64_t* args,
                   std::uint64_t* ret, std::uint32_t retc) {
    __try {
        // The VM loop runs only while the thread's state byte (+0x10) is 1 (running). After the game's own
        // call it is 2 (returned), and a call made then does nothing and hands the arguments back (run 10).
        *(reinterpret_cast<std::uint8_t*>(thread) + 0x10) = 1;
        call(thread, ref, argc, args, ret, retc);
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}

// --- script heaps (runs 13-17, Xbox ts 1794606036 only; addresses are RVAs of that build) ---
// The engine has three script heaps (pointers at 0x14ABC3C20 + 8*i). A thread's current one is TLS +5208
// (index, 4 = none) and +5232 (pointer). Every pooled script type has a region in a heap's table
// (+6104: count +72, 104-byte entries +80, key = pool id); allocating a type under a heap that has no
// region for it indexes past the table and faults (0x1406728F0). A worker thread at tick time has
// whichever heap its last job left, so a script function we call may allocate under the wrong one.
struct ScriptHeaps {
    std::uintptr_t imageBase = 0;
    int mode = -2;  // -2 off, -1 auto (the heap that holds most pool ids), 0..2 fixed
    static constexpr std::uintptr_t kHeapTable = 0xABC3C20, kPoolCount = 0x98C16EC, kPools = 0x98C16E8;
    static constexpr std::uintptr_t kEnter = 0x644B10, kLeave = 0x644920;  // (saved*, index) / (saved*)
};
ScriptHeaps g_heaps;
std::uintptr_t EngineTlsBlock();  // defined below
struct HeapProbe {
    std::uint32_t index = 4, pools = 0;
    std::uintptr_t current = 0, heap[3] = {};
    std::uint32_t count[3] = {}, keys[3] = {}, poolHits[3] = {};
};
bool SehProbeHeaps(std::uintptr_t base, std::uintptr_t tls, HeapProbe* o) {
    __try {
        o->index = *reinterpret_cast<const std::uint32_t*>(tls + 5208);
        o->current = *reinterpret_cast<const std::uintptr_t*>(tls + 5232);
        std::uint32_t pools = *reinterpret_cast<const std::uint32_t*>(base + ScriptHeaps::kPoolCount);
        if (pools > 4096) pools = 4096;
        o->pools = pools;
        for (int i = 0; i < 3; ++i) {
            std::uintptr_t h = *reinterpret_cast<const std::uintptr_t*>(base + ScriptHeaps::kHeapTable + 8 * i);
            o->heap[i] = h;
            if (!h) continue;
            std::uint32_t n = *reinterpret_cast<const std::uint32_t*>(h + 6104 + 72);
            std::uintptr_t e = *reinterpret_cast<const std::uintptr_t*>(h + 6104 + 80);
            o->count[i] = n;
            if (!e || n > 65536) continue;
            for (std::uint32_t j = 0; j < n; ++j) {
                std::uint32_t key = *reinterpret_cast<const std::uint32_t*>(e + 104ull * j);
                if (!key) continue;
                ++o->keys[i];
                for (std::uint32_t k = 0; k < pools; ++k)
                    if (*reinterpret_cast<const std::uint32_t*>(base + ScriptHeaps::kPools + 48ull * k + 8) == key) {
                        ++o->poolHits[i];
                        break;
                    }
            }
        }
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}
// Experiment (run 58): the engine keeps a creation task through a handle in the heap's handle table
// (+5512 free list, +5520 slots, +5532 stride, +5536 and +5552 bitmaps; slot = object | type << 56, type 1
// as written by 0x14192D3C0). Type 1 looks like a weak handle: the task is reclaimed after about 3 s. This
// finds the slot of `object` in `heap` and rewrites it as type 2, setting its bit in the second bitmap.
// mode 1: type byte only; mode 2: type byte and the +5552 bit. Returns the slot index, or -1.
int SehPinHandle(std::uintptr_t heap, std::uintptr_t object, int mode, std::uint64_t* raw, std::uint32_t* info) {
    __try {
        auto slots = *reinterpret_cast<const std::uintptr_t*>(heap + 5520);
        std::uint32_t stride = *reinterpret_cast<const std::uint32_t*>(heap + 5532);
        std::uint32_t cap = *reinterpret_cast<const std::uint32_t*>(heap + 5528);
        info[0] = stride; info[1] = cap; info[2] = *reinterpret_cast<const std::uint32_t*>(heap + 5568);
        if (!slots || !stride || stride > 64 || cap > 1u << 20) return -1;
        for (std::uint32_t i = 0; i < cap; ++i) {
            auto slot = reinterpret_cast<std::uint64_t*>(slots + static_cast<std::uintptr_t>(stride) * i);
            std::uint64_t v = *slot;
            // The script's reference is the object + 0x18 (pool header before it): the handle may hold either.
            std::uint64_t lo = v & 0x000000FFFFFFFFFFull;
            if (lo != (object & 0x000000FFFFFFFFFFull) && lo != ((object - 0x18) & 0x000000FFFFFFFFFFull)) continue;
            *raw = v;
            if ((v >> 56) == 1) {
                *slot = (v & 0x00FFFFFFFFFFFFFFull) | (2ull << 56);
                if (mode >= 2) {
                    auto strong = *reinterpret_cast<std::uintptr_t*>(heap + 5552);
                    if (strong) _InterlockedOr(reinterpret_cast<volatile long*>(strong + 4 * (i >> 5)), 1l << (i & 31));
                }
            }
            return static_cast<int>(i);
        }
        return -1;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return -2;
    }
}
// Copies up to `max` slots of a heap's handle table; returns how many (0 on any fault).
std::uint32_t SehSnapshotHandles(std::uintptr_t heap, std::uint64_t* out, std::uint32_t max) {
    __try {
        auto slots = *reinterpret_cast<const std::uintptr_t*>(heap + 5520);
        std::uint32_t stride = *reinterpret_cast<const std::uint32_t*>(heap + 5532);
        std::uint32_t cap = *reinterpret_cast<const std::uint32_t*>(heap + 5528);
        if (!slots || stride != 8) return 0;
        if (cap > max) cap = max;
        std::memcpy(out, reinterpret_cast<const void*>(slots), static_cast<std::size_t>(cap) * 8);
        return cap;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return 0;
    }
}
bool SehWriteSlot(std::uintptr_t heap, std::uint32_t index, std::uint64_t value) {
    __try {
        auto slots = *reinterpret_cast<const std::uintptr_t*>(heap + 5520);
        *reinterpret_cast<std::uint64_t*>(slots + 8ull * index) = value;
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}
// --- ABI 1.7 pins (2026-11-26, from the code; Xbox ts 1794606036 only) ---
// Each script heap has handle tables 64 bytes apart from +5512; a handle is 0x80000000 | heap << 28 |
// slot << 4 | table. Table 0 is weak: the async natives register their Task there (0x14192D3C0), so the
// runtime reclaims the task once no script refers to it (runs 18-22 and 58). Table 2 is what the engine
// uses to hold script objects from C++: 0x14381A110(holder, object) enters heap 2, allocates a table-2
// handle and registers it with the current script instance; 0x14205D410(holder) releases it (both seen
// on the three callback fields an engine object keeps, 0x141D0A430). A holder is 16 bytes:
// {handle, instance id, registration, second handle}.
struct ScriptPins {
    static constexpr std::uintptr_t kPin = 0x381A110, kUnpin = 0x205D410;
    static constexpr std::uint32_t kSlots = 256;
    struct alignas(16) Holder {
        std::uint32_t w[4];
    };
    Holder holders[kSlots] = {};
    bool used[kSlots] = {};
    std::mutex mu;
};
ScriptPins g_pins;
bool SehCurrentScriptInstance(std::uintptr_t tls, std::uintptr_t* out) {
    __try {
        *out = *reinterpret_cast<const std::uintptr_t*>(tls + 5240);
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}
bool SehPinObject(std::uintptr_t base, ScriptPins::Holder* h, std::uint64_t object) {
    __try {
        reinterpret_cast<char (*)(std::uint32_t*, std::uint64_t)>(base + ScriptPins::kPin)(h->w, object);
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}
bool SehUnpinObject(std::uintptr_t base, ScriptPins::Holder* h) {
    __try {
        reinterpret_cast<std::int64_t (*)(std::uint32_t*)>(base + ScriptPins::kUnpin)(h->w);
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}

// Ped creation gates (0x14115B2F0): a completed task with a null ped comes back when any fails. Diagnostic for
// the ped wrapper calls: the owning script instance (0x144F61E80, 0 = none or not allowed), the model info with
// and without the deny list (0x1400BF810; type at +153 & 7 must be 6), and the ped pool's two counters.
struct SpawnDiag {
    std::uint32_t owner = 0, typeChecked = 0xFF, typeAny = 0xFF, pool24 = 0, pool28 = 0;
    std::uintptr_t info = 0, infoAny = 0;
    // the owner check, step by step: TLS +5240 -> +8 -> id +840; registry lookup; state +836; vtable +88
    std::uint32_t id = 0, state = 0xFF;
    std::uintptr_t tlsObj = 0, inst = 0, mayCreate = 0;
    int mayCreateResult = -1;
};
bool SehSpawnDiag(std::uintptr_t base, std::uint64_t model, SpawnDiag* d) {
    __try {
        reinterpret_cast<char (*)(std::uint32_t*)>(base + 0x4F61E80)(&d->owner);
        reinterpret_cast<std::uint64_t (*)(std::uint32_t*)>(base + 0x4F61F00)(&d->id);
        d->tlsObj = *reinterpret_cast<const std::uintptr_t*>(EngineTlsBlock() + 5240);
        if (d->id) {
            d->inst = reinterpret_cast<std::uintptr_t (*)(std::uint32_t)>(base + 0x4F61F30)(d->id);
            if (d->inst) {
                d->state = *reinterpret_cast<const std::uint8_t*>(d->inst + 836);
                d->mayCreate = *reinterpret_cast<const std::uintptr_t*>(*reinterpret_cast<const std::uintptr_t*>(d->inst) + 88);
                if (d->mayCreate == base + 0x4870) d->mayCreateResult = 2;  // the default: allowed
                else d->mayCreateResult = reinterpret_cast<char (*)(std::uintptr_t)>(d->mayCreate)(d->inst) ? 1 : 0;
            }
        }
        std::uint32_t idx = 0;
        auto lookup = reinterpret_cast<std::uintptr_t (*)(std::uint64_t, std::uint32_t*, char)>(base + 0xBF810);
        d->info = lookup(model, &idx, 0);
        d->infoAny = lookup(model, &idx, 1);
        if (d->info) d->typeChecked = *reinterpret_cast<const std::uint8_t*>(d->info + 153) & 7;
        if (d->infoAny) d->typeAny = *reinterpret_cast<const std::uint8_t*>(d->infoAny + 153) & 7;
        auto pool = *reinterpret_cast<const std::uintptr_t*>(base + 0xAAD3CD0);
        if (pool) {
            d->pool24 = *reinterpret_cast<const std::uint32_t*>(pool + 24);
            d->pool28 = *reinterpret_cast<const std::uint32_t*>(pool + 28);
        }
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}

std::uint64_t g_snapBefore[3][8192], g_snapAfter[3][8192];
int g_pinMode = 0;  // shvi\pin_task.txt: 1 or 2

bool SehReadHeapIndex(std::uintptr_t tls, std::uint32_t* out) {
    __try {
        *out = *reinterpret_cast<const std::uint32_t*>(tls + 5208);
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}
// The call, under heap `index` when it is 0..2 (the engine's own enter/leave pair), else as is.
bool SehScriptCallInHeap(ScriptCallFn call, void* thread, ScriptFnRef* ref, std::uint32_t argc,
                         const std::uint64_t* args, std::uint64_t* ret, std::uint32_t retc, std::uintptr_t base,
                         int index) {
    alignas(16) std::uint32_t saved[16] = {};
    bool entered = false;
    bool ok = true;
    __try {
        if (index >= 0 && index < 3 && base) {
            reinterpret_cast<std::uint32_t* (*)(std::uint32_t*, std::uint32_t)>(base + ScriptHeaps::kEnter)(
                saved, static_cast<std::uint32_t>(index));
            entered = true;
        }
        *(reinterpret_cast<std::uint8_t*>(thread) + 0x10) = 1;
        call(thread, ref, argc, args, ret, retc);
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        ok = false;
    }
    if (entered) {
        __try {
            reinterpret_cast<std::int64_t (*)(std::uint32_t*)>(base + ScriptHeaps::kLeave)(saved);
        } __except (EXCEPTION_EXECUTE_HANDLER) {
            ok = false;
        }
    }
    return ok;
}

std::int64_t ScriptCallDetour(void* thread, void* fn, std::uint32_t argc, const void* args, void* ret,
                              std::uint32_t retc) {
    auto t = reinterpret_cast<std::uintptr_t>(thread);
    g_call.calls.fetch_add(1, std::memory_order_relaxed);
    if (g_call.logged.load(std::memory_order_relaxed) < kMaxThreadLines && FirstSighting(t)) {
        g_call.logged.fetch_add(1);
        ThreadInfo i{};
        if (!ReadThread(t, &i)) {
            SHVI_LOG("gta6: script thread %p (unreadable)", thread);
        } else {
            SHVI_LOG("gta6: script thread %p state %u depth %u frames %zu owner %p statics %p root %p current %p%s",
                     thread, i.state, i.depth, i.frames, reinterpret_cast<void*>(i.owner),
                     reinterpret_cast<void*>(i.statics), reinterpret_cast<void*>(i.root),
                     reinterpret_cast<void*>(i.current), i.valid ? "" : " LAYOUT-MISMATCH");
        }
    }
    // Tick source: after the outermost script_call on a thread returns (scripts run through
    // script_call every frame; nested calls from inside a script are skipped).
    if (g_heaps.imageBase) {
        static std::atomic<std::uint32_t> seen{0};  // bit i: a game script_call arrived with heap index i
        std::uint32_t idx = 5;
        SehReadHeapIndex(EngineTlsBlock(), &idx);
        if (idx > 5) idx = 5;
        std::uint32_t bit = 1u << idx, old = seen.fetch_or(bit);
        if (!(old & bit)) SHVI_LOG("gta6: a game script_call arrived under script heap index %u (thread %p)", idx, thread);
    }
    thread_local int depth = 0;
    // Tick after the game's outermost call on this thread returns. Ticking just before it instead (inside
    // the engine's script scope) was tried in run 16: ordinary natives behave the same there and ped
    // creation still faults in the pooled allocator, so the proven placement stays.
    ++depth;
    std::int64_t r = g_call.original(thread, fn, argc, args, ret, retc);
    // A plugin's VM call can invoke another script while this thread is servicing
    // the outer tick. Keep its borrowed thread available for subsequent calls.
    if (--depth == 0 && !t_tickThread) {
        t_tickThread = thread;  // idle between the game's own calls: ABI 1.6 may run script functions on it
        TickAfterScriptCall();
        t_tickThread = nullptr;
    }
    return r;
}

bool InstallCallHook(std::uintptr_t fn) {
    if (!fn || g_call.target) return false;
    MH_STATUS st = MH_Initialize();
    if (st != MH_OK && st != MH_ERROR_ALREADY_INITIALIZED) return false;
    void* original = nullptr;
    auto target = reinterpret_cast<void*>(fn);
    if (MH_CreateHook(target, reinterpret_cast<void*>(&ScriptCallDetour), &original) != MH_OK) return false;
    g_call.original = reinterpret_cast<ScriptCallFn>(original);
    g_call.target = target;
    return MH_EnableHook(target) == MH_OK;
}

// --- tick: after the outermost script_call (live finding 2026-11-24) ---
// script_mgr_update (0x1429DFAF0) turned out to be a skeleton *init* function (it switches on
// the init mode: 1 core, 8 session), so it never runs per frame. Scripts do run through
// script_call every frame, on the game's script thread.
struct ViHook {
    GameProfile::TickFn tick = nullptr;
    gta6::TickGate gate{15000};  // >= 15 ms apart: scripts call script_call many times a frame
    gta6::ThreadContextMode threadMode = gta6::ThreadContextMode::None;  // T2.7, shvi\thread_context.txt
    gta6::ThreadContextEngine threadEngine;
};
ViHook g_vi;

// gs:[58h] is the TLS array; slot 0 is the engine's TLS block (script_instance_get,
// script_call: mov rax, gs:58h; mov rax, [rax]).
// Under a host that emulates the title's TLS (VIctory), every `mov rax, gs:[58h]` in the image is rewritten
// to `call thunk` + a 4-byte nop, and gs:[58h] of the real thread is the HOST's TLS array: reading it gave
// index 0 / pointer 0 in run 17 and crashed the scope mode in run 15. When the rewritten form is seen at a
// known site, the thunk it calls is used instead (it returns the title's TLS array in rax).
using TlsArrayThunk = std::uintptr_t (*)();
TlsArrayThunk g_tlsArrayThunk = nullptr;
void ResolveTlsThunk(std::uintptr_t siteWithGsRead) {  // address of the 9-byte read
    if (!siteWithGsRead) return;
    auto b = reinterpret_cast<const std::uint8_t*>(siteWithGsRead);
    if (b[0] != 0xE8) return;  // 65 48 8B 04 25 58 00 00 00 on real hardware
    std::int32_t rel;
    std::memcpy(&rel, b + 1, 4);
    g_tlsArrayThunk = reinterpret_cast<TlsArrayThunk>(siteWithGsRead + 5 + rel);
}
std::uintptr_t EngineTlsBlock() {
    auto arr = reinterpret_cast<const std::uintptr_t*>(g_tlsArrayThunk ? g_tlsArrayThunk() : __readgsqword(0x58));
    return arr ? arr[0] : 0;
}

// T2.8: UI_DISABLE_MENU_CONTROLS, once DISABLE_CONTROL_ACTION is bound from the native table.
rage::ViNativeHandler g_disableControlAction = nullptr;
class Gta6Controls final : public draw::Platform {
public:
    void DisableMenuControls() override { gta6::DisableControls(g_disableControlAction); }
};
Gta6Controls g_controls;

std::uint64_t NowUs() {
    static LARGE_INTEGER freq = [] { LARGE_INTEGER f; QueryPerformanceFrequency(&f); return f; }();
    LARGE_INTEGER c;
    QueryPerformanceCounter(&c);
    return static_cast<std::uint64_t>(c.QuadPart) * 1000000ull / static_cast<std::uint64_t>(freq.QuadPart);
}

// The registration service belongs to the main story VM. Request one tick on its
// thread if the menu was opened on another worker. Keep regular menu ticks alive.
constexpr std::uint32_t kMainStory = 0x5B5EEFFEu;
std::atomic<bool> g_wantStoryTick{false};
std::atomic<std::uint64_t> g_wantStoryUntilUs{0};

// HNH : ce qu'une fonction du jeu laisse pris quand une faute l'arrete (hnh_verrou.h). Le verrou et sa fonction viennent du don d'objet,
// qui les a deja compares octet par octet.
gta6::verrou::Acces g_garde;
static_assert(sizeof(gta6::verrou::Etat) <= CallGuard::kMots * sizeof(std::uint64_t) && std::is_trivially_copyable_v<gta6::verrou::Etat>);
void NoterAvant(std::uint64_t* mots) { gta6::verrou::Noter(g_garde, reinterpret_cast<gta6::verrou::Etat*>(mots)); }
std::uint32_t RemettreApres(const std::uint64_t* mots) { return gta6::verrou::Remettre(g_garde, reinterpret_cast<const gta6::verrou::Etat*>(mots)); }
std::uint32_t HnhCallFaults() { return g_fautes.load(std::memory_order_relaxed); }

// HNH 1.16.1 : en ligne, avec un ami, le menu Echap et la carte n'arretent plus le monde (hnh_pause.h). Hors ligne, rien n'est pose.
using EcranFn = void (*)(void*);
struct PauseDuJeu {
    std::uintptr_t base = 0;  // nul : ce n'est pas le jeu attendu
    bool posee = false;
    EcranFn prendreEchap = nullptr, fermerEchap = nullptr, prendreEcran = nullptr, fermerEcran = nullptr;
} g_pauseJeu;
gta6::pause::Garde g_pause;
void EchapTenu(void* menu) { g_pause.Tenue(true, reinterpret_cast<std::uintptr_t>(menu), reinterpret_cast<std::uintptr_t>(menu) + gta6::pause::kCaseEchap); }
void PrendreEchapDetour(void* menu) { if (!g_pause.OuvrirEchap(NowUs())) g_pauseJeu.prendreEchap(menu), EchapTenu(menu); }
void FermerEchapDetour(void* menu) { g_pause.FermerEchap(); g_pauseJeu.fermerEchap(menu); EchapTenu(menu); }
void PrendreEcranDetour(void* ecran) {  // +1D : ses drapeaux ; +8 : ce que recevra 0x22FD570 a sa fermeture
    const auto o = static_cast<const std::uint8_t*>(ecran);
    const std::uintptr_t suivi = o[0x1D] & 4 ? *reinterpret_cast<const std::uintptr_t*>(o + 8) : 0;
    if (suivi && g_pause.OuvrirEcran(suivi, NowUs())) return;
    g_pauseJeu.prendreEcran(ecran);
    if (suivi) g_pause.Tenue(false, suivi, suivi + gta6::pause::kCaseEcran);
}
void FermerEcranDetour(void* suivi) { g_pause.FermerEcran(reinterpret_cast<std::uintptr_t>(suivi)); g_pauseJeu.fermerEcran(suivi); }
struct Detour { std::uint32_t rva; EcranFn ici; EcranFn* original; };
constexpr Detour kDetoursPause[] = {{gta6::pause::kFermerEchap, &FermerEchapDetour, &g_pauseJeu.fermerEchap},
                                    {gta6::pause::kFermerEcran, &FermerEcranDetour, &g_pauseJeu.fermerEcran},
                                    {gta6::pause::kPrendreEchap, &PrendreEchapDetour, &g_pauseJeu.prendreEchap},
                                    {gta6::pause::kPrendreEcran, &PrendreEcranDetour, &g_pauseJeu.prendreEcran}};
void RetirerLaGarde() {
    if (g_pauseJeu.base)
        for (const Detour& d : kDetoursPause) MH_DisableHook(reinterpret_cast<void*>(g_pauseJeu.base + d.rva));
    g_pauseJeu.posee = false;
}
bool PoserLaGarde() {  // les quatre, ou aucune
    g_pause.heure = [](std::uint64_t poignee) { return gta6::pause::Heure(g_pauseJeu.base, poignee); };
    const MH_STATUS st = MH_Initialize();
    if (st != MH_OK && st != MH_ERROR_ALREADY_INITIALIZED) return false;
    for (const Detour& d : kDetoursPause) {
        void* original = nullptr;
        if (MH_CreateHook(reinterpret_cast<void*>(g_pauseJeu.base + d.rva), reinterpret_cast<void*>(d.ici), &original) != MH_OK) return false;
        *d.original = reinterpret_cast<EcranFn>(original);
    }
    for (const Detour& d : kDetoursPause)
        if (MH_EnableHook(reinterpret_cast<void*>(g_pauseJeu.base + d.rva)) != MH_OK) return RetirerLaGarde(), false;
    return g_pauseJeu.posee = true;
}
gta6::pause::Commandes g_commandes;
std::int32_t HnhCommandes(const std::uint32_t* liste, std::int32_t n) { return g_commandes.Donner(liste, n); }
void TenirLesCommandes(std::uint64_t t) {
    if (!g_disableControlAction) return;
    g_commandes.Tenir(t, [](std::uint32_t commande) {
        std::uint64_t args[3] = {0, commande, 0}, ret[4] = {};
        rage::ViNativeContext a{args, ret, 3, 0};
        g_disableControlAction(&a);
    });
}
// Avec la meme permission, au niveau 2 : la roue des armes et les autres ralentis laissent le monde a sa vitesse (hnh_ralenti.h).
gta6::ralenti::Temps g_temps;
bool g_tempsTenu = false;
std::atomic<bool> g_ralentiRefuse{false};  // depuis la derniere lecture de HNH_PAUSE_ETAT
bool SansRalenti() { return g_pause.SansRalenti(NowUs()); }
void TempsScripts(rage::ViNativeContext* a) { g_temps.Scripts(SansRalenti(), a); }
void TempsRoue(void* roue, std::uint32_t etat) { g_temps.Roue(SansRalenti(), roue, etat); }
void TempsDouceur(void* t, std::int32_t vers) { g_temps.Douceur(SansRalenti(), t, vers); }
void TempsPouvoir(void* p) { g_temps.Pouvoir(SansRalenti(), p); }
void TempsCoup(void* geste, void* corps) { g_temps.Coup(SansRalenti(), geste, corps); }
float TempsCinema(void* c) { return g_temps.Cinema(SansRalenti(), c); }
void TempsFilm(void* moment, void* scene, std::int32_t quand) { g_temps.Film(SansRalenti(), moment, scene, quand); }
void TempsVue(const void* v) { g_temps.Vue(SansRalenti(), v); }
struct Porte { std::uint32_t rva; void* ici; void** original; };
template <class F>
Porte VersIci(const gta6::ralenti::Fonction& f, F* ici, F** original) { return {f.rva, reinterpret_cast<void*>(ici), reinterpret_cast<void**>(original)}; }
const Porte kPortesTemps[] = {VersIci(gta6::ralenti::kScripts, &TempsScripts, &g_temps.scripts), VersIci(gta6::ralenti::kRoue, &TempsRoue, &g_temps.roue),
                              VersIci(gta6::ralenti::kDouceur, &TempsDouceur, &g_temps.douceur), VersIci(gta6::ralenti::kPouvoir, &TempsPouvoir, &g_temps.pouvoir),
                              VersIci(gta6::ralenti::kCoup, &TempsCoup, &g_temps.coup),          VersIci(gta6::ralenti::kCinema, &TempsCinema, &g_temps.cinema),
                              VersIci(gta6::ralenti::kFilm, &TempsFilm, &g_temps.film),          VersIci(gta6::ralenti::kVue, &TempsVue, &g_temps.vue)};
void LacherLeTemps() {
    for (const Porte& p : kPortesTemps) MH_DisableHook(reinterpret_cast<void*>(g_pauseJeu.base + p.rva));
    g_tempsTenu = false;
}
bool TenirLeTemps() {  // les huit, ou aucune ; apres la garde de la pause, qui porte la permission
    const std::uintptr_t base = g_pauseJeu.base;
    g_temps.ramener = reinterpret_cast<decltype(g_temps.ramener)>(base + gta6::ralenti::kRamener.rva);
    g_temps.cases = reinterpret_cast<const volatile float*>(base + gta6::ralenti::kCases);
    g_temps.resultat = reinterpret_cast<const volatile float*>(base + gta6::ralenti::kResultat);
    for (const Porte& p : kPortesTemps)
        if (MH_CreateHook(reinterpret_cast<void*>(base + p.rva), p.ici, p.original) != MH_OK) return false;
    for (const Porte& p : kPortesTemps) MH_QueueEnableHook(reinterpret_cast<void*>(base + p.rva));
    if (MH_ApplyQueued() != MH_OK) return LacherLeTemps(), false;
    return g_tempsTenu = true;
}
// Le menu, a chaque passage pendant une partie en ligne : 0 rien, 1 Echap, 2 aussi les autres ecrans et les ralentis. Sans nouvelles pendant trois
// secondes : 0.
std::int32_t HnhSansPause(std::int32_t niveau) {
    if (!g_pauseJeu.posee) return gta6::pause::kAutreJeu;
    const std::int32_t evitees = g_pause.Permettre(niveau, NowUs());
    if (g_pause.Relancer(NowUs(), [](std::uintptr_t ou) { reinterpret_cast<EcranFn>(g_pauseJeu.base + gta6::pause::kRendre)(reinterpret_cast<void*>(ou)); }))
        SHVI_LOG("hnh: un ami est la : l'ecran deja ouvert rend sa pause, le monde repart");
    if (g_tempsTenu) {
        g_temps.Reprendre(SansRalenti());
        static std::uint32_t dits = 0;  // au journal, une fois chacun
        const std::uint32_t evites = g_temps.Evites();
        if (evites) g_ralentiRefuse.store(true, std::memory_order_relaxed);
        for (std::uint32_t k = 0, neufs = evites & ~dits; neufs >> k; ++k)
            if (neufs >> k & 1) dits |= 1u << k, SHVI_LOG("hnh: ralenti refuse en ligne : %s", gta6::ralenti::kNoms[k]);
    }
    return evitees;
}
// 1 le jeu est en pause, 2 un script l'a demandee, 4 le joueur ; 8 le menu Echap est ouvert et le monde tourne, 16 un autre ecran ; 32 le monde est ralenti, 64 un ralenti
// vient d'etre refuse.
std::uint32_t HnhPauseEtat() {
    const auto lue = [](std::uint32_t rva, std::uint32_t bit) { return *reinterpret_cast<const volatile std::uint8_t*>(g_pauseJeu.base + rva) ? bit : 0u; };
    return lue(gta6::pause::kPauseCode, 1) | lue(gta6::pause::kPauseScript, 2) | lue(gta6::pause::kPauseJoueur, 4) | g_pause.Ouverts(NowUs()) |
           (g_temps.MondeLent() ? 32u : 0u) | (g_ralentiRefuse.exchange(false, std::memory_order_relaxed) ? 64u : 0u);
}

bool IsMainStoryTick() {
    __try {
        const auto t = reinterpret_cast<std::uintptr_t>(t_tickThread);
        const auto root = t ? gta6::script::ThreadView(t).RootProgram() : 0;
        return root && gta6::script::ProgramView(root).NameHash() == kMainStory;
    } __except (EXCEPTION_EXECUTE_HANDLER) { return false; }
}

// HNH 1.16.1 : en ligne, le menu passe apres l'histoire (hnh_passage.h). Hors ligne, rien de ceci ne sert.
gta6::passage::Porte g_porte;
enum : int { kDehors = 0, kSansDroit = 1, kAvecDroit = 2 };
std::atomic<int> g_droit{kDehors};             // le passage en cours, en ligne
std::atomic<std::uint32_t> g_retenues{0};      // appels non faits, faute d'un script qui possede
bool HasCoopPedRemovalContext();

// 1 : ce passage est sur le script de l'histoire, et il peut creer, tenir et effacer. 0 : le reste du menu marche, mais rien de cela.
std::int32_t HnhScriptPeut() {
    const int d = g_droit.load(std::memory_order_relaxed);
    if (d != kDehors) return d == kAvecDroit;
    return IsMainStoryTick() && HasCoopPedRemovalContext();
}
// Le numero du script du moment (7 : l'histoire, le 31 decembre). S'il change d'un passage permis a l'autre, le jeu a deja repris les anciennes choses.
std::uint32_t HnhScriptNumero() {
    __try {
        const auto t = reinterpret_cast<std::uintptr_t>(t_tickThread);
        const auto instance = t ? gta6::script::ThreadView(t).Owner() : 0;
        return instance ? *reinterpret_cast<const std::uint32_t*>(instance + gta6::script::instance::kId) : 0;
    } __except (EXCEPTION_EXECUTE_HANDLER) { return 0; }
}
bool RetenirSansDroit(std::uint64_t cle) {
    if (g_droit.load(std::memory_order_relaxed) != kSansDroit || !gta6::passage::Possede(cle)) return false;
    g_retenues.fetch_add(1, std::memory_order_relaxed);
    return true;
}

#include "coop_camera_bridge.inl"

// HNH : donner un objet (hnh_items.h). Branche par son nom : le garde-fou en ligne et l'attrape-fautes du noyau s'appliquent.
gta6::items::Calls g_give;
std::int32_t HnhGiveItem(std::uint64_t lo, std::uint64_t hi, std::uint32_t item, std::uint32_t mode, std::int32_t amount) {
    gta6::items::PedRef ped;
    ped.lo = lo;
    ped.hi = hi;
    gta6::items::Item what;
    what.item = item;
    what.mode = mode;
    what.amount = amount;
    const std::int32_t rc = gta6::items::Give(g_give, ped, what);
    SHVI_LOG("hnh: objet %08X, sorte %u, quantite %d : %s (%d)", item, mode, amount,
             rc == gta6::items::kSent ? "envoye" : rc == gta6::items::kRefused ? "refuse par le jeu" : "pas envoye", rc);
    return rc;
}

// HNH 1.16.1 : tourner un repere pose sur la carte (hnh_reperes.h). Une faute, et on ne le demande plus : l'appelant le voit au nombre negatif.
gta6::reperes::Calls g_reperes;
std::int32_t HnhBlipCap(std::int32_t repere, float degres) {
    const std::int32_t rc = gta6::reperes::Tourner(g_reperes, repere, degres);
    if (rc == gta6::reperes::kFaute) {
        g_reperes = {};
        SHVI_LOG("hnh: cap d'un repere : le jeu a fait une faute, plus demande");
    }
    return rc;
}

// HNH : les pieces qu'un vehicule accepte, pour la page « Garage » du menu (hnh_garage.h). Deux lectures, rien d'autre.
gta6::garage::Calls g_garage;
std::int32_t HnhGarageParts(std::uint32_t collection, std::uintptr_t out, std::int32_t max) {
    return gta6::garage::Lister(g_garage, collection, reinterpret_cast<gta6::garage::Piece*>(out), max);
}
std::int32_t HnhGarageMission() { return gta6::garage::EnMission(g_garage); }
std::int32_t HnhGarageVersions(std::uint64_t modele, std::uintptr_t out, std::int32_t max) {
    return gta6::garage::Versions(g_garage, modele, reinterpret_cast<std::uint32_t*>(out), max);
}
std::uint32_t HnhGarageVersion(std::uint64_t lo, std::uint64_t hi) { return gta6::garage::Version(g_garage, lo, hi); }
std::int32_t HnhGaragePaints(std::uint64_t lo, std::uint64_t hi, std::uintptr_t out, std::int32_t max) {
    return gta6::garage::Peintures(g_garage, lo, hi, reinterpret_cast<gta6::garage::Peinture*>(out), max);
}

// Toutes celles que ce vehicule accepte, par sa fiche d'usine (hnh_pieces.h).
const std::uint8_t* const* g_fiches = nullptr;
std::int32_t HnhGarageFits(std::uint64_t lo, std::uint64_t hi, std::uintptr_t connus, std::int32_t combien, std::uintptr_t out, std::int32_t max) {
    return gta6::garage::Acceptees(g_garage, g_fiches, lo, hi, reinterpret_cast<const std::uint32_t*>(connus), combien, reinterpret_cast<gta6::garage::Piece*>(out), max);
}

// HNH : l'argent, les munitions, les outils et les deblocages (hnh_objets.h). Branches par nom, comme le don. Chaque demande
// laisse deux lignes : une avant (si le jeu tombe, on sait sur quoi), une apres avec la raison et le numero du sac.
gta6::objets::Calls g_items;
gta6::buckme::Appels g_buckme;  // le compte BuckMe (hnh_buckme.h)
gta6::objets::PedRef HnhWho(std::uint64_t lo, std::uint64_t hi) {
    gta6::objets::PedRef ped;
    ped.lo = lo;
    ped.hi = hi;
    return ped;
}
std::int32_t HnhItemChange(std::uint64_t lo, std::uint64_t hi, std::uint32_t item, gta6::objets::Geste what, std::int32_t n) {
    const char* geste = what == gta6::objets::Geste::kAjouter ? "ajouter" : what == gta6::objets::Geste::kRetirer ? "retirer" : "mettre a";
    if (item == gta6::objets::kArgent) n = static_cast<std::int32_t>(gta6::buckme::Permis(g_buckme, g_items, HnhWho(lo, hi), what, n));
    SHVI_LOG("hnh: objet %08X : %s %d...", item, geste, n);
    gta6::objets::Bilan b;
    const std::int32_t rc = gta6::objets::Changer(g_items, HnhWho(lo, hi), item, what, n, &b);
    SHVI_LOG("hnh: objet %08X : %s %d : %s (%d) ; sorte %08X, sac %08X, il en avait %lld, demande envoyee %+lld", item, geste, n, gta6::objets::Raison(rc), rc,
             b.sorte, b.sac, static_cast<long long>(b.avant), static_cast<long long>(b.demande));
    return rc;
}
std::int32_t HnhItemAdd(std::uint64_t lo, std::uint64_t hi, std::uint32_t item, std::int32_t n) { return HnhItemChange(lo, hi, item, gta6::objets::Geste::kAjouter, n); }
std::int32_t HnhItemRemove(std::uint64_t lo, std::uint64_t hi, std::uint32_t item, std::int32_t n) { return HnhItemChange(lo, hi, item, gta6::objets::Geste::kRetirer, n); }
std::int32_t HnhItemSet(std::uint64_t lo, std::uint64_t hi, std::uint32_t item, std::int32_t n) { return HnhItemChange(lo, hi, item, gta6::objets::Geste::kFixer, n); }
std::int64_t HnhItemCount(std::uint64_t lo, std::uint64_t hi, std::uint32_t item) { return gta6::objets::Compter(g_items, HnhWho(lo, hi), item); }
std::uint32_t HnhItemType(std::uint32_t item) { return gta6::objets::Sorte(g_items, item); }
std::int32_t HnhItemList(std::uint32_t type, std::uintptr_t out, std::int32_t max) {
    return gta6::objets::Lister(g_items, type, reinterpret_cast<std::uint32_t*>(out), max);
}
std::int32_t HnhMoneyPockets(std::uint64_t lo, std::uint64_t hi, std::uintptr_t out, std::int32_t max) {
    return gta6::objets::Poches(g_items, HnhWho(lo, hi), reinterpret_cast<std::int64_t*>(out), max);
}
std::int32_t HnhBuckmeChange(std::uint64_t lo, std::uint64_t hi, std::int32_t what, std::int32_t n) {  // 0 ajouter, 1 reprendre, 2 mettre a
    if (what < 0 || what > 2) return gta6::objets::kHorsBornes;
    const char* const geste = what == 0 ? "ajouter" : what == 1 ? "reprendre" : "mettre a";
    SHVI_LOG("hnh: buckme : %s %d...", geste, n);
    gta6::objets::Bilan b;
    const std::int32_t rc = gta6::buckme::Changer(g_buckme, g_items, HnhWho(lo, hi), static_cast<gta6::objets::Geste>(what), n, &b);
    SHVI_LOG("hnh: buckme : %s %d : %s (%d) ; sac %08X, le compte avait %lld, demande envoyee %+lld", geste, n, gta6::objets::Raison(rc), rc, b.sac,
             static_cast<long long>(b.avant), static_cast<long long>(b.demande));
    return rc;
}
std::int32_t HnhBuckmeState(std::uint64_t lo, std::uint64_t hi, std::uintptr_t out, std::int32_t max) {
    return gta6::buckme::Etat(g_buckme, g_items, HnhWho(lo, hi), reinterpret_cast<std::int64_t*>(out), max);
}
std::int32_t HnhPedMoneyPut(std::uint64_t lo, std::uint64_t hi, std::uint64_t otherLo, std::uint64_t otherHi, std::int32_t n) {
    SHVI_LOG("hnh: argent : %d sur une personne...", n);
    std::int64_t now = -1;
    const std::int32_t rc = gta6::objets::PoserSur(g_items, HnhWho(lo, hi), HnhWho(otherLo, otherHi), n, &now);
    SHVI_LOG("hnh: argent : %d sur une personne : %s (%d) ; elle a maintenant %lld sur elle", n, gta6::objets::Raison(rc), rc, static_cast<long long>(now));
    return rc;
}
std::int32_t HnhUnlockState(std::uint32_t key) { return gta6::objets::EtatDeblocage(g_items, key); }
std::int32_t HnhUnlockSet(std::uint32_t key, std::int32_t wish) {  // 1 ouvrir, 0 refermer, 256 + des bits lus avant : les remettre
    const char* geste = wish == gta6::objets::kOuvrir ? "ouvrir" : wish == gta6::objets::kRefermer ? "refermer" : "remettre";
    SHVI_LOG("hnh: deblocage %08X : %s...", key, geste);
    std::int32_t before = -1;
    const std::int32_t rc = gta6::objets::Debloquer(g_items, key, wish, &before);
    SHVI_LOG("hnh: deblocage %08X : %s : %s (%d) ; bits avant %d, bits maintenant %d", key, geste, gta6::objets::Raison(rc), rc, before,
             gta6::objets::EtatDeblocage(g_items, key));
    return rc;
}

// HNH : la limite du portefeuille (hnh_portefeuille.h), et celle du compte BuckMe qui la suit toujours. Deux fils y touchent : la veille
// d'avant la partie, puis le menu.
gta6::portefeuille::Limite g_wallet, g_account;
std::mutex g_walletMu;
std::atomic<bool> g_walletWatch{false};
std::int32_t HnhWalletSet(bool none, const char* who, bool watch = false) {
    std::lock_guard lock(g_walletMu);
    if (watch && !g_walletWatch) return gta6::objets::kDeja;  // le menu vient de choisir : sa reponse est la bonne
    const std::int32_t rc = gta6::portefeuille::Regler(g_wallet, none);
    if (rc != gta6::objets::kPasPret)
        SHVI_LOG("hnh: portefeuille : %s, %s : code %d ; maximum maintenant %lld, celui du jeu %lld", who, none ? "sans limite" : "avec la limite du jeu", rc,
                 static_cast<long long>(gta6::portefeuille::Maximum(g_wallet)), static_cast<long long>(g_wallet.duJeu));
    if (const std::int32_t b = g_account ? gta6::portefeuille::Regler(g_account, none) : gta6::objets::kPasPret; b != gta6::objets::kPasPret)
        SHVI_LOG("hnh: buckme : %s, premier palier %s : code %d ; maximum maintenant %lld, celui du jeu %lld", who, none ? "sans limite" : "avec la limite du jeu", b,
                 static_cast<long long>(gta6::portefeuille::Maximum(g_account)), static_cast<long long>(g_account.duJeu));
    return rc;
}
std::int32_t HnhWalletLimit(std::int32_t none) {  // 1 : sans limite ; 0 : celle du jeu
    g_walletWatch = false;                        // le menu a choisi : la veille n'a plus rien a faire
    return HnhWalletSet(none != 0, "le menu");
}
std::int64_t HnhWalletMax() { return gta6::portefeuille::Maximum(g_wallet); }
// Le jeu quitte le mode histoire : sa limite revient tout de suite, si elle avait ete enlevee. Plus rien ne l'enleve ensuite, le garde-fou
// en ligne reste ferme jusqu'a la fin du jeu.
void HnhWalletOutOfStory() {
    g_walletWatch = false;
    if (g_wallet) HnhWalletSet(false, "hors du mode histoire");  // sous le verrou : la veille etait peut-etre en train de l'enlever
}

// HNH : combien d'armes tient le sac d'un heros (hnh_sac.h) : celui qu'il porte, et ce que copiera un sac neuf.
gta6::sac::Acces g_bag;
std::atomic<bool> g_bagWide{false};
void HnhBagFactory(bool wide, const char* who) {
    if (!g_bag || g_bagWide.exchange(wide) == wide) return;
    void* const at = reinterpret_cast<void*>(g_bag.base + gta6::sac::kUsineOu);
    DWORD old = 0;
    const bool open = VirtualProtect(at, 32, PAGE_READWRITE, &old) != 0;
    const std::int32_t rc = gta6::sac::Usine(g_bag, wide);
    if (open) VirtualProtect(at, 32, old, &old);
    SHVI_LOG("hnh: sac : %s, les sacs neufs %s : code %d", who, wide ? "tiendront 50 armes de chaque sorte" : "ont les limites du jeu", rc);
}
std::int32_t HnhBagLimits(std::uint64_t lo, std::uint64_t hi, std::int32_t what, std::uintptr_t out, std::int32_t max) {  // 0 lire, 1 agrandir, 2 remettre
    std::int32_t n[gta6::sac::kNombres] = {};
    const std::int32_t rc = gta6::sac::Regler(g_bag, g_items, HnhWho(lo, hi), what, n);
    if (rc == gta6::objets::kFait || rc == gta6::objets::kDeja) {
        if (what != gta6::sac::kLire) HnhBagFactory(what == gta6::sac::kAgrandir, "le menu");
        for (std::int32_t k = 0; out && k < max && k < gta6::sac::kNombres; ++k) reinterpret_cast<std::int32_t*>(out)[k] = n[k];
    }
    if (rc != gta6::objets::kDeja)
        SHVI_LOG("hnh: sac : %s : code %d ; longues %d, de poing %d, corps a corps %d", what == 1 ? "agrandir" : what == 2 ? "remettre" : "lire", rc, n[1], n[2], n[5]);
    return rc;
}

// HNH : ce que porte un personnage, et en changer (hnh_tenue.h). Branche par nom, comme le don.
gta6::tenue::Calls g_look;
gta6::tenue::PedRef HnhPed(std::uint64_t lo, std::uint64_t hi) {
    gta6::tenue::PedRef ped;
    ped.lo = lo;
    ped.hi = hi;
    return ped;
}
std::int32_t HnhLookWorn(std::uint64_t lo, std::uint64_t hi, std::uintptr_t out, std::int32_t max) {
    return gta6::tenue::Porte(g_look, HnhPed(lo, hi), reinterpret_cast<gta6::tenue::Piece*>(out), max);
}
std::int32_t HnhLookItems(std::uint32_t part, std::uint32_t like, std::uint32_t state, std::uintptr_t out, std::int32_t max) {
    return gta6::tenue::Elements(g_look, part, like, state, reinterpret_cast<gta6::tenue::Element*>(out), max);
}
std::int32_t HnhLookTags(std::uint32_t item, std::uintptr_t out, std::int32_t max) {
    gta6::tenue::Element e;
    if (!gta6::tenue::Lire(g_look, item, &e, reinterpret_cast<gta6::tenue::Etiquette*>(out), max, nullptr, 0)) return -1;
    return static_cast<std::int32_t>(e.etiquettes);
}
std::int32_t HnhLookPartTags(std::uint32_t part, std::uintptr_t types, std::int32_t count, std::uintptr_t out, std::int32_t max) {
    return gta6::tenue::EtiquettesDe(g_look, part, reinterpret_cast<const std::uint32_t*>(types), count, reinterpret_cast<gta6::tenue::EtiquetteDe*>(out), max);
}
std::int32_t HnhLookStates(std::uint32_t item, std::uintptr_t out, std::int32_t max) {
    gta6::tenue::Element e;
    if (!gta6::tenue::Lire(g_look, item, &e, nullptr, 0, reinterpret_cast<std::uint32_t*>(out), max)) return -1;
    return static_cast<std::int32_t>(e.etats);
}
// La demande en cours (il n'y en a qu'une a la fois), pour que le journal ne dise que ce qui change.
struct HnhLookWatch {
    std::uint32_t request = 0xFFFFFFFFu;
    ULONGLONG since = 0, told = 0;  // en millisecondes
    std::uint32_t loaded = 0xFFFFFFFFu;
    int lines = 0;
    struct Refusal { std::int32_t code = 0; ULONGLONG at = 0; } refused[4];  // par façon de poser
} g_lookWatch;
std::int32_t HnhLookLoad(std::uint32_t request) {
    const std::int32_t rc = gta6::tenue::Charger(g_look, request);
    const gta6::tenue::Examen x = gta6::tenue::Examiner(g_look, nullptr, request);
    SHVI_LOG("hnh: tenue %08X : chargement %s ; tenue de base %08X, %u pieces changees, niveaux exiges %X", request,
             rc == gta6::tenue::kOui ? "demande" : "refuse", x.tenue, x.pieces, x.exige);
    g_lookWatch = {};
    g_lookWatch.request = request;
    g_lookWatch.since = g_lookWatch.told = GetTickCount64();
    return rc;
}
// Demandee a chaque image. Une ligne quand un niveau de detail arrive, une toutes les cinq secondes si cela traine, vingt au plus.
std::int32_t HnhLookReady(std::uint32_t request) {
    const std::int32_t rc = gta6::tenue::Prete(g_look, request);
    if (g_lookWatch.request != request || g_lookWatch.lines >= 20) return rc;
    const gta6::tenue::Examen x = gta6::tenue::Examiner(g_look, nullptr, request);
    const ULONGLONG now = GetTickCount64();
    if (x.arrive == g_lookWatch.loaded && now - g_lookWatch.told < 5000) return rc;
    g_lookWatch.loaded = x.arrive;
    g_lookWatch.told = now;
    ++g_lookWatch.lines;
    SHVI_LOG("hnh: tenue %08X : apres %llu ms, niveaux arrives %X sur %X (demandes %X) : %s", request, now - g_lookWatch.since, x.arrive, x.exige, x.voulu,
             rc == gta6::tenue::kOui ? "prete" : gta6::tenue::Raison(x.code));
    return rc;
}
// Pose par une des façons (hnh_tenue.h, PoserPar). Rend 1, ou la raison du refus. Le menu redemande un refus passager quatre fois par
// seconde : le journal le dit une fois toutes les cinq secondes, et des que la raison change.
std::int32_t HnhLookPlaceBy(std::uint64_t lo, std::uint64_t hi, std::uint32_t request, std::int32_t way) {
    const ULONGLONG now = GetTickCount64();
    HnhLookWatch::Refusal& last = g_lookWatch.refused[way >= 1 && way <= 3 ? way : 0];
    const bool again = last.code != 0 && now - last.at < 5000;
    if (!again) SHVI_LOG("hnh: tenue %08X : pose, facon %d (%s), apres %llu ms...", request, way, gta6::tenue::Facon(way), now - g_lookWatch.since);
    gta6::tenue::Examen x;
    const std::int32_t rc = gta6::tenue::PoserPar(g_look, HnhPed(lo, hi), request, way, &x);
    if (rc == gta6::tenue::kOui || !again || rc != last.code) {
        const std::int32_t after = gta6::tenue::Applicable(g_look, HnhPed(lo, hi));
        SHVI_LOG("hnh: tenue %08X : facon %d : %s (%d, %s) ; niveaux arrives %X sur %X, tenue de base %08X, %u pieces, %u poses en file, %u sur lui ; la file %s", request, way,
                 rc == gta6::tenue::kOui ? "posee" : "refusee", rc, gta6::tenue::Raison(rc), x.arrive, x.exige, x.tenue, x.pieces, x.enFile, x.surLui,
                 after == 1 ? "la mettra" : after == 0 ? "la jettera" : "ne dit rien");
        last.at = now;
    }
    last.code = rc == gta6::tenue::kOui ? 0 : rc;
    return rc;
}
std::int32_t HnhLookPlace(std::uint64_t lo, std::uint64_t hi, std::uint32_t request) { return HnhLookPlaceBy(lo, hi, request, gta6::tenue::kParDemande); }

std::atomic<std::uint64_t> g_wantPedRemovalUntilUs{0};

bool HasCoopPedRemovalContext() {
    if (!t_tickThread || !g_heaps.imageBase) return false;
    __try {
        // Build 1794606036: DELETE_PED compares this script mission owner;
        // SET_ENTITY_AS_MISSION_ENTITY dereferences it during a transfer.
        return reinterpret_cast<const void* (*)()>(g_heaps.imageBase + 0x0A54D90)() != nullptr;
    } __except (EXCEPTION_EXECUTE_HANDLER) { return false; }
}

std::int32_t RequestCoopPedRemovalContext() {
    if (HasCoopPedRemovalContext()) {
        g_wantPedRemovalUntilUs.store(0, std::memory_order_relaxed);
        return 1;
    }
    g_wantPedRemovalUntilUs.store(NowUs() + 500000, std::memory_order_relaxed);
    return 0;
}

bool IsCoopPedRemovalTick(std::uint64_t nowUs) {
    // TickAfterScriptCall serializes this check across script workers.
    static std::uint64_t nextTickUs = 0;
    if (nowUs >= g_wantPedRemovalUntilUs.load(std::memory_order_relaxed) ||
        nowUs < nextTickUs || !HasCoopPedRemovalContext()) return false;
    nextTickUs = nowUs + 15000;
    return true;
}

bool IsStoryObject(std::uintptr_t object, std::uint32_t program, std::uint32_t typeIndex) {
    if (!object) return false;
    const auto type = *reinterpret_cast<const std::uintptr_t*>(object);
    if (!type) return false;
    const auto owner = *reinterpret_cast<const std::uintptr_t*>(type + 0x50);
    if (!owner || gta6::script::ProgramView(owner).NameHash() != program ||
        gta6::script::ProgramView(owner).TypeCount() <= typeIndex) return false;
    const auto types = *reinterpret_cast<const std::uintptr_t*>(owner + 0x30);
    return type == types + typeIndex * 136ull;
}

std::uint32_t JasonVehicleItemSerial(std::uintptr_t item) {
    __try {
        // The vehicle inventory detail returned by the engine has type 0x7bee
        // in 08D17348 (48391B87 local type 0x972). Payload follows its type pointer.
        if (!IsStoryObject(item, 0x48391B87u, 0x972)) return 0;
        const auto* data = reinterpret_cast<const std::uint32_t*>(item + sizeof(std::uintptr_t));
        return data[2] == 0x072B3FF4u && (data[7] & (1u << 11)) ? data[3] : 0;
    } __except (EXCEPTION_EXECUTE_HANDLER) { return 0; }
}

std::uint64_t JasonVehicleService() {
    if (!IsMainStoryTick()) {
        g_wantStoryTick.store(true, std::memory_order_relaxed);
        return 1;  // Wait for the owning thread. Nothing retained across callbacks.
    }
    __try {
        const auto cell = gta6::script::StaticAddress(reinterpret_cast<std::uintptr_t>(t_tickThread),
                                                       0x08D17348u, 0x4868);
        const auto services = cell ? *reinterpret_cast<const std::uintptr_t*>(cell) : 0;
        if (!IsStoryObject(services, 0xC3607FD5u, 0x41A)) return 0;
        const auto manager = *reinterpret_cast<const std::uintptr_t*>(services + 0x58);
        if (!IsStoryObject(manager, 0x0E8E47D1u, 0x4D1)) return 0;
        return *reinterpret_cast<const std::uint32_t*>(manager + 0x124) == 0x072B3FF4u ? manager : 0;
    } __except (EXCEPTION_EXECUTE_HANDLER) { return 0; }
}

// Runs after each outermost script_call. The gate pins the first thread and spaces ticks
// (scripts call many times a frame), so plugins tick about once a frame on the script thread.
void TickAfterScriptCall() {
    if (!g_vi.tick) return;
    static std::atomic<std::uint64_t> ticks{0};
    // One tick at a time: script calls arrive on several worker threads.
    static std::atomic_flag busy = ATOMIC_FLAG_INIT;
    if (busy.test_and_set(std::memory_order_acquire)) return;
    struct Release { ~Release() { busy.clear(std::memory_order_release); } } release;
    const std::uint64_t nowUs = NowUs();
    struct EnLigne {  // rend la main a la porte, quoi qu'il arrive dans le passage
        gta6::passage::Sorte sorte = gta6::passage::Sorte::kNon;
        ~EnLigne() {
            if (sorte == gta6::passage::Sorte::kNon) return;
            const bool peut = g_droit.exchange(kDehors, std::memory_order_relaxed) == kAvecDroit;
            g_porte.Fini(sorte, peut, NowUs());
        }
    } enLigne;
    if (gta6::passage::EnLigne()) {
        gta6::passage::Bilan b;
        if (g_porte.Relever(nowUs, &b))
            SHVI_LOG("hnh_script1161 histoire=%u secours=%u attente_max=%u peut=%u retenues=%u trous=%u,%u,%u,%u", b.histoire, b.secours,
                     b.attenteMaxMs, b.peut, g_retenues.exchange(0, std::memory_order_relaxed), b.trous[0], b.trous[1], b.trous[2], b.trous[3]);
        const bool histoire = IsMainStoryTick();
        const bool ecran = g_pause.Ouverts(nowUs) != 0;  // le joueur lit sa carte, et le monde tourne
        if (ecran) TenirLesCommandes(nowUs);
        const auto sorte = g_porte.Passer(histoire, GetCurrentThreadId(), nowUs, ecran);
        if (sorte == gta6::passage::Sorte::kNon) return;
        enLigne.sorte = sorte;
        g_droit.store(histoire && HasCoopPedRemovalContext() ? kAvecDroit : kSansDroit, std::memory_order_relaxed);
        static std::uint32_t numero = 0;  // un passage a la fois
        if (g_droit.load(std::memory_order_relaxed) == kAvecDroit && numero != HnhScriptNumero()) {
            SHVI_LOG("hnh: script de l'histoire : numero %u, avant %u", HnhScriptNumero(), numero);
            numero = HnhScriptNumero();
        }
    } else {
        const bool storyTick = IsMainStoryTick() &&
                               ((g_wantStoryTick.load(std::memory_order_relaxed) &&
                                 g_wantStoryTick.exchange(false, std::memory_order_relaxed)) ||
                                nowUs < g_wantStoryUntilUs.load(std::memory_order_relaxed));
        if (!g_vi.gate.Allow(GetCurrentThreadId(), nowUs) && !storyTick && !IsCoopPedRemovalTick(nowUs)) return;
    }
    std::uint64_t n = ticks.fetch_add(1, std::memory_order_relaxed);
    if (n == 0) SHVI_LOG("gta6: first tick (after script_call, thread %lu)", GetCurrentThreadId());
    // T1.4 runtime check: script_call rate per tick (async continuations resume through it).
    static std::uint64_t lastCalls = 0;
    if (n % 600 == 599) {
        std::uint64_t c = g_call.calls.load(std::memory_order_relaxed);
        SHVI_LOG("gta6: script_call %.1f per tick over the last 600 ticks; tick thread %lu, moved %llu time(s)",
                 double(c - lastCalls) / 600.0, g_vi.gate.Thread(), static_cast<unsigned long long>(g_vi.gate.Repins()));
        lastCalls = c;
    }
    gta6::ScopedScriptThread ctx(g_vi.threadMode, g_vi.threadEngine);
    g_vi.tick();
}

// No C++ objects in here: __try can't coexist with unwinding in one frame.
bool ReadModeFields(std::uintptr_t global, std::uint32_t* cur, std::uint32_t* req) {
    __try {
        auto obj = *reinterpret_cast<const std::uintptr_t*>(global);
        if (!obj) return false;
        *cur = *reinterpret_cast<const std::uint32_t*>(obj + gta6::kModeCurrentOffset);
        *req = *reinterpret_cast<const std::uint32_t*>(obj + gta6::kModeRequestedOffset);
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}

// Entity API helpers (ABI 1.2). No C++ objects in these frames (__try).
using EntityResolveFn = void* (*)(const std::uint64_t* ref);
using EntityMakeRefFn = void (*)(void* obj, std::uint64_t* out, int mode);
std::size_t SehLiveItems(std::uintptr_t poolGlobal, std::uintptr_t* out, std::size_t max, bool* ok) {
    __try {
        auto p = *reinterpret_cast<const std::uintptr_t*>(poolGlobal);
        *ok = true;
        return p ? gta6::ecs::LiveItems(p, out, max) : 0;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        *ok = false;
        return 0;
    }
}
bool SehMakeRef(EntityMakeRefFn fn, std::uintptr_t obj, std::uint64_t* out) {
    __try {
        fn(reinterpret_cast<void*>(obj), out, 2);  // mode 2: what every script command passes
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        out[0] = out[1] = 0;
        return false;
    }
}
// T1.13: copies the version string once it is non-empty. False while empty or unreadable.
bool SehReadVersion(std::uintptr_t at, char* out, std::size_t n) {
    __try {
        const char* p = reinterpret_cast<const char*>(at);
        std::size_t i = 0;
        for (; i + 1 < n && p[i]; ++i) out[i] = (p[i] >= 0x20 && p[i] < 0x7F) ? p[i] : '?';
        out[i] = 0;
        return i > 0;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}
// T1.9 (static): the player's CPed object global is set once a player ped exists
// and cleared by 0x1427FA0E0 on teardown. 1 = set, 0 = null, -1 = unreadable.
int SehReadPlayerPed(std::uintptr_t global) {
    __try {
        return *reinterpret_cast<const std::uintptr_t*>(global) != 0 ? 1 : 0;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return -1;
    }
}
void* SehResolve(EntityResolveFn fn, const std::uint64_t* ref) {
    __try {
        return fn(ref);
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return nullptr;
    }
}

// T2.4: the first live script instance running program `prog`, then the VM's
// static formula on its thread. Read-only; no C++ objects with destructors here.
std::uintptr_t SehStaticPtr(std::uintptr_t instances, std::uint32_t prog, std::uint32_t module, std::uint32_t field) {
    __try {
        namespace sc = gta6::script;
        std::uintptr_t found = 0;
        sc::ForEachInstance(instances, [&](std::uintptr_t inst, std::uintptr_t thr) {
            if (found || !thr) return;
            std::uintptr_t p = *reinterpret_cast<const std::uintptr_t*>(inst + sc::instance::kProgram);
            if (!p || sc::ProgramView(p).NameHash() != prog) return;
            found = sc::StaticAddress(thr, module ? module : prog, field);
        });
        return found;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return 0;
    }
}

std::string ReadSmallFile(const std::wstring& path) {
    std::string s;
    if (std::FILE* f = _wfopen(path.c_str(), L"rb")) {
        char buf[256];
        std::size_t n = std::fread(buf, 1, sizeof buf, f);
        s.assign(buf, n);
        std::fclose(f);
    }
    return s;
}

// HNH : la case « Argent sans limite », cochee la derniere fois. La limite doit partir avant que le jeu relise la sauvegarde :
// il ramene alors le portefeuille a son maximum. Meme regle que le garde-fou en ligne : seulement quand les deux cases du jeu
// disent « histoire », et un autre mode l'arrete pour de bon. Une lecture toutes les dix millisecondes, dix minutes au plus ; elle
// s'arrete des que c'est fait.
void HnhWalletBeforeTheGame(std::uintptr_t modeGlobal) {
    g_walletWatch = true;
    std::thread([modeGlobal] {
        for (int n = 0; n < 60000 && g_walletWatch; ++n) {
            std::uint32_t cur = 0, req = 0;
            const bool have = ReadModeFields(modeGlobal, &cur, &req);
            const GameMode mode = gta6::ClassifyMode(have, cur, req);
            if (mode == GameMode::Online || mode == GameMode::Transition) break;
            if (mode == GameMode::Offline && HnhWalletSet(true, "avant la partie", true) != gta6::objets::kPasPret) break;
            Sleep(10);
        }
        g_walletWatch = false;
    }).detach();
}

class Gta6Xbox final : public GameProfile {
public:
    const char* Name() const override { return "GTA VI (Xbox Series build, analysis profile)"; }
    bool Matches(const HostInfo& host) const override {
        return IEquals(host.exeName, L"game_scarlett_master.exe");
    }
    std::uint32_t Build() const override { return build_; }
    std::vector<std::wstring_view> AntiCheatModules() const override { return {}; }
    std::vector<std::wstring_view> OnlineCommandLineFlags() const override { return {}; }
    std::vector<scan::Target> ScanTargets() const override { return XboxTargets(); }

    ResolveResult Resolve(const HostInfo& host, const pe::Module& exe, std::string* log) override {
        auto dos = reinterpret_cast<const IMAGE_DOS_HEADER*>(exe.image.begin);
        auto nt = reinterpret_cast<const IMAGE_NT_HEADERS64*>(exe.image.begin + dos->e_lfanew);
        build_ = nt->FileHeader.TimeDateStamp;

        auto targets = XboxTargets();
        scan::Report r = scan::ResolveAll(scan::Scanner(exe), targets);
        if (log) *log = r.log;
        if (!r.Ok()) return ResolveResult::Retry;

        std::uintptr_t hashFn = r.Get(target::kStringHash);  // already probe-validated
        engine_.BindAddress<std::uint32_t(const char*, std::uint32_t)>(EngineHash("STRING_HASH"), hashFn);
        engine_.BindAddress<float(std::uint32_t)>(EngineHash("PARAM_GET_FLOAT"), r.Get(target::kParamFloat));
        engine_.BindAddress<std::int32_t(std::uint32_t)>(EngineHash("PARAM_GET_INT"), r.Get(target::kParamInt));
        scriptStore_ = r.Get(target::kScriptStore);
        scriptMgrUpdate_ = r.Get(target::kScriptMgrUpdate);
        // The guard signal needs both the global and proof of the field layout.
        if (r.Get(target::kModeLayout)) modeGlobal_ = r.Get(target::kGameModeObj);
        ResolveScriptRuntime(r, host, exe);
        entityResolve_ = reinterpret_cast<EntityResolveFn>(r.Get(target::kEntityResolve));
        entityMakeRef_ = reinterpret_cast<EntityMakeRefFn>(r.Get(target::kEntityMakeRef));
        poolPeds_ = r.Get(target::kPoolPeds);
        poolVehicles_ = r.Get(target::kPoolVehicles);
        poolObjects_ = r.Get(target::kPoolObjects);
        playerPed_ = r.Get(target::kPlayerPedObj);
        versionString_ = r.Get(target::kVersionString);
        instances_ = r.Get(target::kInstances);
        LoadNativeTable(host, exe);
        ConfigureThreadContext(host, r);
        SHVI_LOG("gta6: game-ready signal: player ped global %p%s", reinterpret_cast<void*>(playerPed_),
                 playerPed_ ? "" : " NOT FOUND (plugins stay off)");
        SHVI_LOG("gta6: entity api: resolve %p, make_ref %p, pool globals peds %p vehicles %p objects %p "
                 "(no pickup pool in this build: pickups are objects)",
                 reinterpret_cast<void*>(entityResolve_), reinterpret_cast<void*>(entityMakeRef_),
                 reinterpret_cast<void*>(poolPeds_), reinterpret_cast<void*>(poolVehicles_),
                 reinterpret_cast<void*>(poolObjects_));
        SHVI_LOG("gta6: %s resolved, %zu engine functions bound, ScriptStore at %p (host %ls)",
                 Name(), engine_.Size(), reinterpret_cast<void*>(scriptStore_), host.exeName.c_str());
        return ResolveResult::Ok;
    }

    NativeTarget FindTarget(std::uint64_t hash) override { return engine_.Find(hash); }

    // Tick source: detour the script manager's per-frame update (registered with
    // the game skeleton under 0x0B3A5867). Statically derived; per-frame and
    // single-thread behaviour are enforced by TickGate rather than assumed.
    bool InstallTick(TickFn tick) override {
        // The script_call detour is installed at Resolve time (ResolveScriptRuntime).
        if (!g_call.target || !modeGlobal_) {
            SHVI_LOG("gta6: tick needs the script_call detour and the game-mode signal; plugins stay off");
            return false;
        }
        g_vi.tick = tick;
        SHVI_LOG("gta6: tick after script_call %p (script_mgr_update %p is an init function, not hooked)",
                 g_call.target, reinterpret_cast<void*>(scriptMgrUpdate_));
        return true;
    }
    void RemoveTick() override {
        coop_camera::Disable();
        if (g_link.target) MH_DisableHook(g_link.target);
        if (g_call.target) MH_DisableHook(g_call.target);
        if (g_tempsTenu) LacherLeTemps();
        if (g_pauseJeu.posee) RetirerLaGarde();
        g_vi.tick = nullptr;
    }
    // Peds, vehicles and objects: the three pools named by the pool config (T1.8).
    // The build has no pickup pool (no pool config is named for pickups; the
    // pickup natives return objects), so SHVI_ENTITY_PICKUP stays unsupported.
    int WorldGetAll(std::uint32_t kind, std::uint64_t* refs, int max) override {
        std::uintptr_t pool = kind == 0 ? poolPeds_ : kind == 1 ? poolVehicles_ : kind == 2 ? poolObjects_ : 0;
        if (!pool || !entityMakeRef_) return -4;  // unsupported
        std::vector<std::uintptr_t> objs(static_cast<std::size_t>(max));
        bool ok = false;
        std::size_t live = SehLiveItems(pool, objs.data(), objs.size(), &ok);
        if (!ok) return -2;  // not ready
        std::size_t n = live < objs.size() ? live : objs.size();
        for (std::size_t i = 0; i < n; ++i) SehMakeRef(entityMakeRef_, objs[i], refs + 2 * i);
        return static_cast<int>(live > 0x7FFFFFFF ? 0x7FFFFFFF : live);
    }
    Readiness GameReady() override {
        // Once per session: log the title version next to the PE timestamp
        // that game_build() reports and the native table is keyed by (T1.13).
        if (versionString_ && !versionLogged_) {
            char v[65];
            if (SehReadVersion(versionString_, v, sizeof v)) {
                versionLogged_ = true;
                SHVI_LOG("gta6: title version \"%s\", build key (PE timestamp) %u", v, build_);
            }
        }
        if (!playerPed_) return Readiness::Unknown;
        int v = SehReadPlayerPed(playerPed_);
        return v < 0 ? Readiness::Unknown : v ? Readiness::Ready : Readiness::NotReady;
    }
    void* EntityPtr(const std::uint64_t* ref) override {
        if (!entityResolve_ || !ref || ref[0] == 0) return nullptr;  // the engine skips null refs too
        return SehResolve(entityResolve_, ref);
    }

    GameMode QueryMode(Invoker&) override {
        if (!modeGlobal_) return GameMode::Unknown;  // fail closed
        std::uint32_t cur = 0, req = 0;
        bool have = ReadModeFields(modeGlobal_, &cur, &req);
        const GameMode mode = gta6::ClassifyMode(have, cur, req);
        if (mode == GameMode::Online || mode == GameMode::Transition) {
            HnhWalletOutOfStory();
            HnhBagFactory(false, "hors du mode histoire");
        }
        return mode;
    }

    // ABI 1.6: a script function, run on the thread whose outermost script_call just returned.
    int CallScriptFunction(std::uint32_t program, std::uint32_t offset, const std::uint64_t* args, std::uint32_t argc,
                           std::uint64_t* ret, std::uint32_t retc) override {
        if (!g_call.original || !t_tickThread) return SHVI_E_NOT_READY;
        if (g_droit.load(std::memory_order_relaxed) == kSansDroit) {  // HNH : le jeu refuserait, apres avoir pris une place pour rien
            g_retenues.fetch_add(1, std::memory_order_relaxed);
            return SHVI_E_NOT_READY;
        }
        std::uintptr_t prog = 0;
        {
            std::lock_guard lock(g_programsMu);
            if (auto it = g_programs.find(program); it != g_programs.end()) prog = it->second;
        }
        if (!prog) return SHVI_E_NOT_READY;
        ProgramInfo pi{};
        if (!ReadProgram(prog, &pi) || !pi.valid || pi.name != program) return SHVI_E_NOT_READY;
        const std::pair<std::uint32_t, std::uint32_t> laquelle{program, offset};
        if (arretees_.count(laquelle)) return SHVI_E_INVALID_ARG;  // HNH : elle a deja fait une faute, plus jusqu'a la fermeture du jeu
        if (offset == gta6::vehicle_experiment::kSentinel) {
            SHVI_LOG("vehicle experiment: gate enabled=%d build=%u program=%08X argc=%u retc=%u",
                     ExperimentalVehicleEnabled(), build_, program, argc, retc);
            if (!ExperimentalVehicleEnabled() || build_ != 1794606036u ||
                program != gta6::vehicle_experiment::kProgram || argc != 13 || retc != 1 ||
                !VehicleStubOffset(prog, &offset)) {
                SHVI_LOG("vehicle experiment: validation or allocation refused; no native was called");
                return SHVI_E_UNSUPPORTED;
            }
            SHVI_LOG("vehicle experiment: calling standalone VM wrapper, 13 arguments; engine acceptance unverified");
        }
        ScriptFnRef ref{offset, 0, prog};
        static std::atomic<int> logged{0};
        if (logged.fetch_add(1) < 16)
            SHVI_LOG("gta6: script_function_call program 0x%08X (%p) offset 0x%X argc %u retc %u on thread %p", program,
                     reinterpret_cast<void*>(prog), offset, argc, retc, t_tickThread);
        if (!IsMainStoryTick()) {
            g_wantStoryUntilUs.store(NowUs() + 3000000ull, std::memory_order_relaxed);
        }
        int heap = -2;
        if (g_heaps.imageBase) {
            HeapProbe hp{};
            bool probed = SehProbeHeaps(g_heaps.imageBase, EngineTlsBlock(), &hp);
            if (probed && g_heaps.mode == -1) {
                int best = 0;
                for (int i = 1; i < 3; ++i)
                    if (hp.poolHits[i] > hp.poolHits[best]) best = i;
                if (hp.poolHits[best] && static_cast<std::uint32_t>(best) != hp.index) heap = best;
            } else if (g_heaps.mode >= 0) {
                heap = g_heaps.mode;
            }
            static std::atomic<int> heapLogged{0};
            if (heapLogged.fetch_add(1) < 16) {
                if (!probed) SHVI_LOG("gta6: script heaps unreadable");
                else
                    SHVI_LOG("gta6: script heap of this thread: index %u (%p); %u pools; heaps [0] %p %u/%u slots, %u pool ids "
                             "[1] %p %u/%u, %u [2] %p %u/%u, %u; call runs under %s%d",
                             hp.index, reinterpret_cast<void*>(hp.current), hp.pools, reinterpret_cast<void*>(hp.heap[0]),
                             hp.keys[0], hp.count[0], hp.poolHits[0], reinterpret_cast<void*>(hp.heap[1]), hp.keys[1],
                             hp.count[1], hp.poolHits[1], reinterpret_cast<void*>(hp.heap[2]), hp.keys[2], hp.count[2],
                             hp.poolHits[2], heap >= 0 ? "heap " : "the current heap ", heap >= 0 ? heap : -1);
            }
        }
        static std::atomic<int> gatesLogged{0};
        if (g_heaps.imageBase && program == 0x48391B87u && offset == 0x18247u && argc >= 3 &&
            gatesLogged.fetch_add(1) < 8) {  // the ped wrapper: why a creation would be refused
            SpawnDiag d{};
            bool okd = SehSpawnDiag(g_heaps.imageBase, args[0], &d);
            float x = 0, y = 0, z = 0;
            std::uint32_t xb = static_cast<std::uint32_t>(args[1]), yb = static_cast<std::uint32_t>(args[1] >> 32),
                          zb = static_cast<std::uint32_t>(args[2]);
            std::memcpy(&x, &xb, 4); std::memcpy(&y, &yb, 4); std::memcpy(&z, &zb, 4);
            SHVI_LOG("gta6: ped creation gates%s: owner instance %u, model info %p type %u (without deny list %p type %u), "
                     "ped pool %u / %u, at %.1f %.1f %.1f", okd ? "" : " (FAULT)", d.owner, reinterpret_cast<void*>(d.info),
                     d.typeChecked, reinterpret_cast<void*>(d.infoAny), d.typeAny, d.pool24, d.pool28, x, y, z);
            SHVI_LOG("gta6: ped creation owner check: TLS object %p, instance id %u -> %p, state %u, may-create rva 0x%llX -> %d",
                     reinterpret_cast<void*>(d.tlsObj), d.id, reinterpret_cast<void*>(d.inst), d.state,
                     static_cast<unsigned long long>(d.mayCreate ? d.mayCreate - g_heaps.imageBase : 0), d.mayCreateResult);
        }
        std::uint32_t snapN[3] = {};
        HeapProbe hpPin{};
        if (g_pinMode && g_heaps.imageBase && SehProbeHeaps(g_heaps.imageBase, EngineTlsBlock(), &hpPin))
            for (int hi = 0; hi < 3; ++hi)
                if (hpPin.heap[hi]) snapN[hi] = SehSnapshotHandles(hpPin.heap[hi], g_snapBefore[hi], 8192);
        gta6::verrou::Etat avant;
        if (g_garde) gta6::verrou::Noter(g_garde, &avant);
        bool ok = heap >= 0 ? SehScriptCallInHeap(g_call.original, t_tickThread, &ref, argc, args, ret, retc,
                                                  g_heaps.imageBase, heap)
                            : SehScriptCall(g_call.original, t_tickThread, &ref, argc, args, ret, retc);
        const std::uint32_t remis = !ok && g_garde ? gta6::verrou::Remettre(g_garde, &avant) : 0;
        if (ok && g_pinMode && heap >= 0 && retc == 1 && ret && ret[0] > 0x10000) {
            int changedSlots = 0;
            for (int hi = 0; hi < 3; ++hi) {
                if (!snapN[hi]) continue;
                std::uint32_t n = SehSnapshotHandles(hpPin.heap[hi], g_snapAfter[hi], snapN[hi]);
                for (std::uint32_t k = 0; k < n && changedSlots < 24; ++k) {
                    std::uint64_t b = g_snapBefore[hi][k], a2 = g_snapAfter[hi][k];
                    if (a2 == b) continue;
                    ++changedSlots;
                    bool pinned = false;
                    // A slot that was a small free-list link and now holds a big value is a new handle.
                    if (g_pinMode >= 2 && (a2 >> 56) == 1 && (b >> 32) == 0)
                        pinned = SehWriteSlot(hpPin.heap[hi], k, (a2 & 0x00FFFFFFFFFFFFFFull) | (2ull << 56));
                    SHVI_LOG("gta6: handle slot changed by the call: heap %d slot %u: %llX -> %llX%s (result %p)", hi, k,
                             static_cast<unsigned long long>(b), static_cast<unsigned long long>(a2), pinned ? " [type 1 -> 2]" : "",
                             reinterpret_cast<void*>(ret[0]));
                }
            }
            if (!changedSlots) SHVI_LOG("gta6: no handle slot changed during the call (result %p)", reinterpret_cast<void*>(ret[0]));
        }
        if (!ok) {
            g_fautes.fetch_add(1, std::memory_order_relaxed);
            arretees_.insert(laquelle);
            SHVI_LOG("gta6: script_function_call 0x%08X+0x%X faulted; script lock released %u time(s), context %05X; not called again until the game closes",
                     program, offset, remis & 0xFFFFu, remis >> 16);
            return SHVI_E_INVALID_ARG;
        }
        return SHVI_OK;
    }
    CallGuard Guard() override {
        return g_garde ? CallGuard{&NoterAvant, &RemettreApres, &RetenirSansDroit} : CallGuard{nullptr, nullptr, &RetenirSansDroit};
    }

    // ABI 1.7: a table-2 (strong) handle through the engine's own helper, owned by the current script instance.
    int PinScriptObject(std::uint64_t object, std::uint64_t* pin) override {
        if (!g_heaps.imageBase) return SHVI_E_UNSUPPORTED;
        if (!t_tickThread) return SHVI_E_NOT_READY;
        std::uintptr_t instance = 0;
        if (!SehCurrentScriptInstance(EngineTlsBlock(), &instance) || !instance) return SHVI_E_NOT_READY;
        std::lock_guard lock(g_pins.mu);
        std::uint32_t i = 0;
        while (i < ScriptPins::kSlots && g_pins.used[i]) ++i;
        if (i == ScriptPins::kSlots) return SHVI_E_INVALID_ARG;
        ScriptPins::Holder& h = g_pins.holders[i];
        h = {};
        bool ok = SehPinObject(g_heaps.imageBase, &h, object);
        static std::atomic<int> logged{0};
        if (logged.fetch_add(1) < 32)
            SHVI_LOG("gta6: pin %p -> %s handle %08X instance %u reg %08X (slot %u)", reinterpret_cast<void*>(object),
                     ok ? "ok" : "FAULT", h.w[0], h.w[1], h.w[2], i);
        if (!ok || !h.w[0] || (h.w[0] & 0xF) != 2) {
            if (ok && h.w[0]) SehUnpinObject(g_heaps.imageBase, &h);
            return SHVI_E_INVALID_ARG;
        }
        g_pins.used[i] = true;
        *pin = i + 1;
        return SHVI_OK;
    }
    int UnpinScriptObject(std::uint64_t pin) override {
        if (!g_heaps.imageBase) return SHVI_E_UNSUPPORTED;
        if (!t_tickThread) return SHVI_E_NOT_READY;
        if (pin == 0 || pin > ScriptPins::kSlots) return SHVI_E_INVALID_ARG;
        std::lock_guard lock(g_pins.mu);
        std::uint32_t i = static_cast<std::uint32_t>(pin - 1);
        if (!g_pins.used[i]) return SHVI_E_INVALID_ARG;
        bool ok = SehUnpinObject(g_heaps.imageBase, &g_pins.holders[i]);
        g_pins.used[i] = false;
        g_pins.holders[i] = {};
        if (!ok) SHVI_LOG("gta6: unpin slot %u faulted", i);
        return ok ? SHVI_OK : SHVI_E_INVALID_ARG;
    }

    // ABI 1.3 static_ptr (T2.4).
    void* StaticPtr(std::uint32_t program, std::uint32_t module, std::uint32_t field) override {
        if (!instances_ || !program) return nullptr;
        return reinterpret_cast<void*>(SehStaticPtr(instances_, program, module, field));
    }

private:
    // T2.3: <game>\shvi\natives\<PE timestamp>.json, e.g. the repo's
    // crossmap/gta6_xbox_1.0.2.1.json installed as natives\1794606036.json.
    void LoadNativeTable(const HostInfo& host, const pe::Module& exe) {
        // HNH : dessine par notre moteur, le menu n'envoie que du texte.
        if (hnh::Present()) engine_.Bind<void(const char*)>(EngineHash("HNH_UI_PANEL"), &hnh::Panel);
        if (hnh::Fenetre()) engine_.Bind<std::int32_t(char*, std::int32_t)>(EngineHash("HNH_UI_ORDER"), &hnh::NextOrder);
        // T7.1: the draw names go to the shared draw list (engine/draw.h) whether or not a native table loads.
        engine_.Bind<void(float, float, float, float, std::uint32_t)>(EngineHash("UI_DRAW_RECT"), &draw::Rect);
        engine_.Bind<void(const char*, float, float, float, std::int32_t, std::uint32_t, std::int32_t)>(
            EngineHash("UI_DRAW_TEXT"), &draw::Text);
        auto logUi = [] {
            SHVI_LOG("gta6: UI_DISABLE_MENU_CONTROLS %s; UI_DRAW_RECT/UI_DRAW_TEXT bound to the shared draw list",
                     g_disableControlAction ? "bound to DISABLE_CONTROL_ACTION" : "unbound");
        };
        std::wstring path = host.exeDir + L"\\shvi\\natives\\" + std::to_wstring(build_) + L".json";
        NativeTable t;
        std::string err;
        if (!LoadNativeTableFile(path, &t, &err)) {
            SHVI_LOG("gta6: no native table for build %u (%s)", build_, err.c_str());
            logUi();
            return;
        }
        auto readId = [](std::uintptr_t fn) -> std::optional<std::uint64_t> {
            std::uint64_t id = 0;
            if (!SehHandlerId(fn, &id)) return std::nullopt;
            return id;
        };
        NativeBindReport rep = BindNativeTable(t, build_, exe.image.begin, exe.image.size, readId, engine_);
        if (build_ == 1794606036u && g_call.original) {
            engine_.Bind<std::int32_t()>(EngineHash("VI_COOP_OVERLAY_READY"), &overlay::IsDrawing);
            // HNH : ce menu est solo. Les six accroches de la camera du coop ne servent qu'au coop : charge par notre moteur,
            // le noyau n'y touche pas.
            if (!hnh::Present()) coop_camera::Bind(engine_, exe.image.begin, exe.image.size);
            engine_.Bind<std::int32_t()>(EngineHash("VI_COOP_REQUEST_PED_REMOVAL_CONTEXT"),
                                         &RequestCoopPedRemovalContext);
            engine_.Bind<std::uint64_t()>(EngineHash("VI_GET_JASON_VEHICLE_SERVICE"), &JasonVehicleService);
            engine_.Bind<std::uint32_t(std::uintptr_t)>(EngineHash("VI_GET_JASON_VEHICLE_ITEM_SERIAL"), &JasonVehicleItemSerial);
            // HNH : le don direct d'un objet (hnh_items.h), seulement si chaque octet attendu est la.
            std::uint32_t bad = 0;
            g_give = gta6::items::Find(build_, exe.image.begin, exe.image.size, &bad);
            if (g_give) engine_.Bind<std::int32_t(std::uint64_t, std::uint64_t, std::uint32_t, std::uint32_t, std::int32_t)>(EngineHash("HNH_GIVE_ITEM"), &HnhGiveItem);
            SHVI_LOG("hnh: don d'objet %s (%08X)", g_give ? "pret" : "absent : le jeu differe a", bad);
            engine_.Bind<std::uint32_t()>(EngineHash("HNH_CALL_FAULTS"), &HnhCallFaults);
            engine_.Bind<std::int32_t()>(EngineHash("HNH_SCRIPT_PEUT"), &HnhScriptPeut);
            engine_.Bind<std::uint32_t()>(EngineHash("HNH_SCRIPT_NUMERO"), &HnhScriptNumero);
            g_reperes = gta6::reperes::Find(build_, exe.image.begin, exe.image.size, &bad);
            if (g_reperes) engine_.Bind<std::int32_t(std::int32_t, float)>(EngineHash("HNH_BLIP_CAP"), &HnhBlipCap);
            SHVI_LOG("hnh: cap d'un repere %s (%08X)", g_reperes ? "pret" : "absent : le jeu differe a", bad);
            SHVI_LOG("hnh: passages %s", gta6::passage::EnLigne() ? "apres le script de l'histoire (en ligne)" : "comme avant (hors ligne)");
            if (gta6::pause::Reconnu(exe.image.begin, exe.image.size, &bad)) {
                g_pauseJeu.base = exe.image.begin;
                engine_.Bind<std::uint32_t()>(EngineHash("HNH_PAUSE_ETAT"), &HnhPauseEtat);
                if (gta6::passage::EnLigne()) PoserLaGarde();
            }
            engine_.Bind<std::int32_t(std::int32_t)>(EngineHash("HNH_SANS_PAUSE"), &HnhSansPause);
            engine_.Bind<std::int32_t(const std::uint32_t*, std::int32_t)>(EngineHash("HNH_COMMANDES"), &HnhCommandes);
            std::uint32_t temps = 0;
            if (g_pauseJeu.posee && gta6::ralenti::Reconnu(exe.image.begin, exe.image.size, &temps)) TenirLeTemps();
            SHVI_LOG("hnh: garde du temps %s (%08X)", g_tempsTenu ? "prete" : !g_pauseJeu.posee ? "non : sans celle de la pause" : temps ? "absente : le jeu differe a" : "non : refusee", temps);
            SHVI_LOG("hnh: garde de la pause %s (%08X)", g_pauseJeu.posee ? "prete" : !g_pauseJeu.base ? "absente : le jeu differe a" : gta6::passage::EnLigne() ? "non : refusee" : "non : hors ligne", bad);
            if (g_give && gta6::verrou::Reconnu(exe.image.begin, exe.image.size, &bad)) {
                g_garde.verrou = g_give.mutex;
                g_garde.rendre = g_give.unlock;
                g_garde.tls = &EngineTlsBlock;
                g_garde.emprunte = [] { return reinterpret_cast<std::uintptr_t>(t_tickThread); };
            }
            SHVI_LOG("hnh: verrou des scripts %s (%08X)", g_garde ? "rendu apres une faute : pret" : "non : le jeu differe a", bad);
            g_look = gta6::tenue::Find(build_, exe.image.begin, exe.image.size, &bad);
            if (g_look) {
                engine_.Bind<std::int32_t(std::uint64_t, std::uint64_t, std::uintptr_t, std::int32_t)>(EngineHash("HNH_LOOK_WORN"), &HnhLookWorn);
                engine_.Bind<std::int32_t(std::uint32_t, std::uint32_t, std::uint32_t, std::uintptr_t, std::int32_t)>(EngineHash("HNH_LOOK_ITEMS"), &HnhLookItems);
                engine_.Bind<std::int32_t(std::uint32_t, std::uintptr_t, std::int32_t)>(EngineHash("HNH_LOOK_TAGS"), &HnhLookTags);
                engine_.Bind<std::int32_t(std::uint32_t, std::uintptr_t, std::int32_t)>(EngineHash("HNH_LOOK_STATES"), &HnhLookStates);
                engine_.Bind<std::int32_t(std::uint32_t, std::uintptr_t, std::int32_t, std::uintptr_t, std::int32_t)>(EngineHash("HNH_LOOK_PART_TAGS"), &HnhLookPartTags);
                engine_.Bind<std::int32_t(std::uint32_t)>(EngineHash("HNH_LOOK_LOAD"), &HnhLookLoad);
                engine_.Bind<std::int32_t(std::uint32_t)>(EngineHash("HNH_LOOK_READY"), &HnhLookReady);
                engine_.Bind<std::int32_t(std::uint64_t, std::uint64_t, std::uint32_t)>(EngineHash("HNH_LOOK_PLACE"), &HnhLookPlace);
                if (g_look.direct && g_look.fiche)
                    engine_.Bind<std::int32_t(std::uint64_t, std::uint64_t, std::uint32_t, std::int32_t)>(EngineHash("HNH_LOOK_PLACE_BY"), &HnhLookPlaceBy);
            }
            SHVI_LOG("hnh: corps et tenue %s (%08X)", g_look ? "prets" : "absents : le jeu differe a", bad);
            if (g_look)
                SHVI_LOG("hnh: tenue, en plus : fiche %s, file %s, autres facons %s, par-dessus %s", g_look.fiche ? "oui" : "non", g_look.file ? "oui" : "non",
                         g_look.direct ? "oui" : "non", g_look.calques ? "oui" : "non");
            std::uint32_t missing = 0;
            g_items = gta6::objets::Find(build_, exe.image.begin, exe.image.size, &bad, &missing);
            if (g_items) {
                using Change = std::int32_t(std::uint64_t, std::uint64_t, std::uint32_t, std::int32_t);
                engine_.Bind<Change>(EngineHash("HNH_ITEM_ADD"), &HnhItemAdd);
                engine_.Bind<Change>(EngineHash("HNH_ITEM_REMOVE"), &HnhItemRemove);
                engine_.Bind<Change>(EngineHash("HNH_ITEM_SET"), &HnhItemSet);
                engine_.Bind<std::int64_t(std::uint64_t, std::uint64_t, std::uint32_t)>(EngineHash("HNH_ITEM_COUNT"), &HnhItemCount);
                engine_.Bind<std::uint32_t(std::uint32_t)>(EngineHash("HNH_ITEM_TYPE"), &HnhItemType);
                engine_.Bind<std::int32_t(std::uint32_t, std::uintptr_t, std::int32_t)>(EngineHash("HNH_ITEM_LIST"), &HnhItemList);
                engine_.Bind<std::int32_t(std::uint32_t)>(EngineHash("HNH_UNLOCK_STATE"), &HnhUnlockState);
                engine_.Bind<std::int32_t(std::uint32_t, std::int32_t)>(EngineHash("HNH_UNLOCK_SET"), &HnhUnlockSet);
                if (g_items.poche) engine_.Bind<std::int32_t(std::uint64_t, std::uint64_t, std::uintptr_t, std::int32_t)>(EngineHash("HNH_MONEY_POCKETS"), &HnhMoneyPockets);
                if (g_items.poserSur) engine_.Bind<std::int32_t(std::uint64_t, std::uint64_t, std::uint64_t, std::uint64_t, std::int32_t)>(EngineHash("HNH_PED_MONEY_PUT"), &HnhPedMoneyPut);
            }
            std::uint32_t autre = 0;
            g_garage = gta6::garage::Find(build_, exe.image.begin, exe.image.size, &autre);
            if (g_garage) {
                engine_.Bind<std::int32_t(std::uint32_t, std::uintptr_t, std::int32_t)>(EngineHash("HNH_GARAGE_PARTS"), &HnhGarageParts);
                engine_.Bind<std::int32_t()>(EngineHash("HNH_GARAGE_MISSION"), &HnhGarageMission);
                if (g_garage.versions) {
                    engine_.Bind<std::int32_t(std::uint64_t, std::uintptr_t, std::int32_t)>(EngineHash("HNH_GARAGE_VERSIONS"), &HnhGarageVersions);
                    engine_.Bind<std::uint32_t(std::uint64_t, std::uint64_t)>(EngineHash("HNH_GARAGE_VERSION"), &HnhGarageVersion);
                }
                if (g_garage.peintures) engine_.Bind<std::int32_t(std::uint64_t, std::uint64_t, std::uintptr_t, std::int32_t)>(EngineHash("HNH_GARAGE_PAINTS"), &HnhGaragePaints);
                std::uint32_t la = 0;
                g_fiches = gta6::garage::Fiches(g_garage, exe.image.begin, exe.image.size, &la);
                if (g_fiches) engine_.Bind<std::int32_t(std::uint64_t, std::uint64_t, std::uintptr_t, std::int32_t, std::uintptr_t, std::int32_t)>(EngineHash("HNH_GARAGE_FITS"), &HnhGarageFits);
                SHVI_LOG("hnh: pieces acceptees par la fiche du vehicule %s (%08X)", g_fiches ? "pretes" : "absentes : le jeu differe a", la);
            }
            SHVI_LOG("hnh: pieces des vehicules %s (%08X), versions toutes faites %s, peintures %s", g_garage ? "pretes" : "absentes : le jeu differe a", autre, g_garage.versions ? "pretes" : "absentes",
                     !g_garage.peintures ? "absentes" : g_garage.couleurs ? "pretes" : "pretes, sans leur couleur");
            SHVI_LOG("hnh: argent, objets et deblocages %s (%08X)", g_items ? "prets" : "absents : le jeu differe a", bad);
            SHVI_LOG("hnh: argent sur une personne %s, poches de l'argent %s (%08X)", g_items.poserSur ? "pret" : "absent", g_items.poche ? "pretes" : "absentes", missing);
            g_wallet = gta6::portefeuille::Find(g_items, exe.image.begin, exe.image.size, &bad);
            g_buckme = gta6::buckme::Find(g_items, exe.image.begin, exe.image.size, &autre);
            g_account = gta6::buckme::LaLimite(g_buckme, g_wallet);
            if (g_buckme) {
                engine_.Bind<std::int32_t(std::uint64_t, std::uint64_t, std::int32_t, std::int32_t)>(EngineHash("HNH_BUCKME_CHANGE"), &HnhBuckmeChange);
                engine_.Bind<std::int32_t(std::uint64_t, std::uint64_t, std::uintptr_t, std::int32_t)>(EngineHash("HNH_BUCKME_STATE"), &HnhBuckmeState);
            }
            SHVI_LOG("hnh: compte BuckMe %s (%08X)", g_buckme ? "pret" : "absent : le jeu differe a", autre);
            bool early = false;
            if (g_wallet) {
                engine_.Bind<std::int32_t(std::int32_t)>(EngineHash("HNH_WALLET_LIMIT"), &HnhWalletLimit);
                engine_.Bind<std::int64_t()>(EngineHash("HNH_WALLET_MAX"), &HnhWalletMax);
                const std::string choice = ReadSmallFile(host.exeDir + L"\\shvi\\hnh_portefeuille.txt");
                early = modeGlobal_ && gta6::portefeuille::ChoixSans(choice.data(), choice.size());
                if (early) HnhWalletBeforeTheGame(modeGlobal_);
            }
            std::uint32_t bagBad = 0;
            g_bag = gta6::sac::Find(g_items, exe.image.begin, exe.image.size, &bagBad);
            SHVI_LOG("hnh: limites du sac d'armes %s (%08X)", g_bag ? "pretes" : "intouchables : le jeu differe a", bagBad);
            if (g_bag) {
                engine_.Bind<std::int32_t(std::uint64_t, std::uint64_t, std::int32_t, std::uintptr_t, std::int32_t)>(EngineHash("HNH_BAG_LIMITS"), &HnhBagLimits);
                const std::string kept = ReadSmallFile(host.exeDir + L"\\shvi\\hnh_armes.txt");
                if (modeGlobal_ && gta6::sac::ChoixGrand(kept.data(), kept.size())) HnhBagFactory(true, "avant la partie");
            }
            SHVI_LOG("hnh: limite du portefeuille %s (%08X)%s", g_wallet ? "prete" : "intouchable : le jeu differe a", bad,
                     early ? ", a enlever avant la partie : la case etait cochee" : "");
        }
        SHVI_LOG("gta6: %s", rep.log.c_str());
        NativeTarget dca = engine_.Find(EngineHash("DISABLE_CONTROL_ACTION"));
        if (dca.thunk == &detail::ViNativeThunk && dca.fn) {
            g_disableControlAction = reinterpret_cast<rage::ViNativeHandler>(dca.fn);
            draw::SetPlatform(&g_controls);
            engine_.Bind<void()>(EngineHash("UI_DISABLE_MENU_CONTROLS"), &draw::DisableMenuControls);
        }
        logUi();
    }

    // T2.7: one switch, read once. Unknown or missing file = none.
    void ConfigureThreadContext(const HostInfo& host, const scan::Report& r) {
        auto mode = gta6::ParseThreadContextMode(ReadSmallFile(host.exeDir + L"\\shvi\\thread_context.txt"));
        g_vi.threadEngine.enter = reinterpret_cast<gta6::ThreadContextEngine::ScopeEnterFn>(r.Get(target::kScopeEnter));
        g_vi.threadEngine.leave = reinterpret_cast<gta6::ThreadContextEngine::ScopeLeaveFn>(r.Get(target::kScopeLeave));
        if (g_vi.threadEngine.leave) ResolveTlsThunk(r.Get(target::kScopeLeave) + 10);  // push x5, sub rsp: 10 bytes
        SHVI_LOG("gta6: title TLS array: %s", g_tlsArrayThunk ? "through the host's thunk" : "gs:[58h]");
        g_vi.threadEngine.tlsBlock = &EngineTlsBlock;
        if (std::uintptr_t off = r.Get(target::kTlsScriptThread)) g_vi.threadEngine.tlsThreadOffset = off;
        else if (mode == gta6::ThreadContextMode::TlsSwap) mode = gta6::ThreadContextMode::None;
        if (mode == gta6::ThreadContextMode::EngineScope && (!g_vi.threadEngine.enter || !g_vi.threadEngine.leave))
            mode = gta6::ThreadContextMode::None;
        g_vi.threadMode = mode;
        SHVI_LOG("gta6: plugin thread context: %s",
                 mode == gta6::ThreadContextMode::EngineScope ? "engine scope"
                 : mode == gta6::ThreadContextMode::TlsSwap   ? "TLS swap"
                                                              : "none (default; T3.5 decides)");
    }

    // Reads the operand keys back from the image and compares them with the
    // ones vi_script.h was written against; installs the script inventory.
    void ResolveScriptRuntime(const scan::Report& r, const HostInfo& host, const pe::Module& exe) {
        namespace sc = gta6::script;
        std::uintptr_t keyA = r.Get(target::kOperandKeyA), mul = r.Get(target::kOperandMul);
        if (keyA && mul) {
            sc::OperandKeys k{};
            std::memcpy(k.a.data(), reinterpret_cast<const void*>(keyA), 8);
            std::memcpy(k.b.data(), reinterpret_cast<const void*>(keyA + 16), 8);  // adjacent in this build
            k.mul = *reinterpret_cast<const std::uint8_t*>(mul);
            keysMatch_ = k.a == sc::kXboxKeys.a && k.b == sc::kXboxKeys.b && k.mul == sc::kXboxKeys.mul;
        }
        std::uintptr_t link = r.Get(target::kProgramLink);
        // T2.2: the census rides on the link detour; it needs the native base global.
        std::wstring flag = host.exeDir + L"\\shvi\\native_census.on";
        if (r.Get(target::kNativeBase) && keysMatch_ && GetFileAttributesW(flag.c_str()) != INVALID_FILE_ATTRIBUTES) {
            g_census.nativeBaseGlobal = r.Get(target::kNativeBase);
            g_census.imageBase = exe.image.begin;
            g_census.imageSize = exe.image.size;
            g_census.out = _wfopen((host.exeDir + L"\\shvi\\native_census.tsv").c_str(), L"w");
            if (g_census.out)
                std::fprintf(g_census.out, "program\tsite\thandler_rva\targc\tretc\thandler_id\n");
        }
        SHVI_LOG("gta6: native census %s", g_census.out ? "on (shvi\\native_census.tsv)" : "off");
        // Script heaps: this build only (fixed RVAs). shvi\\script_heap.txt = auto | 0 | 1 | 2 switches the heap
        // around script_function_call; without the file the heaps are only logged.
        if (build_ == 1794606036u) {
            g_heaps.imageBase = exe.image.begin;
            // Default heap 2: the pooled types the async creators allocate have regions in heaps 1 and 2, and
            // heap 1 crashed the game in run 17; ped and object creation completed under heap 2 (2026-11-26).
            std::string m = ReadSmallFile(host.exeDir + L"\\shvi\\script_heap.txt");
            g_heaps.mode = 2;
            if (m.rfind("auto", 0) == 0) g_heaps.mode = -1;
            else if (m.rfind("off", 0) == 0) g_heaps.mode = -2;
            else if (!m.empty() && m[0] >= '0' && m[0] <= '2') g_heaps.mode = m[0] - '0';
            std::string pm = ReadSmallFile(host.exeDir + L"\\shvi\\pin_task.txt");
            if (!pm.empty() && (pm[0] == '1' || pm[0] == '2')) g_pinMode = pm[0] - '0';
            SHVI_LOG("gta6: script heap for script_function_call: %s", g_heaps.mode == -2 ? "unchanged (log only)"
                                                                       : g_heaps.mode == -1 ? "auto" : "fixed index");
        }
        bool inventory = InstallLinkHook(link);
        bool threadCheck = InstallCallHook(r.Get(target::kScriptCall));
        SHVI_LOG("gta6: thread layout check on script_call %s", threadCheck ? "on" : "off");
        SHVI_LOG("gta6: script runtime: link %p (inventory %s), builtin types %p, native base global %p, "
                 "operand keys %s",
                 reinterpret_cast<void*>(link), inventory ? "on" : "off",
                 reinterpret_cast<void*>(r.Get(target::kBuiltinTypes)),
                 reinterpret_cast<void*>(r.Get(target::kNativeBase)),
                 keyA ? (keysMatch_ ? "match vi_script.h" : "DIFFER from vi_script.h (new build?)") : "not found");
    }

    std::uint32_t build_ = 0;
    bool keysMatch_ = false;
    std::uintptr_t scriptStore_ = 0;
    std::uintptr_t scriptMgrUpdate_ = 0;
    std::uintptr_t modeGlobal_ = 0;
    EntityResolveFn entityResolve_ = nullptr;
    EntityMakeRefFn entityMakeRef_ = nullptr;
    std::uintptr_t poolPeds_ = 0;
    std::uintptr_t poolVehicles_ = 0;
    std::uintptr_t poolObjects_ = 0;
    std::uintptr_t playerPed_ = 0;
    std::uintptr_t versionString_ = 0;
    std::uintptr_t instances_ = 0;
    bool versionLogged_ = false;
    EngineTable engine_;
    std::set<std::pair<std::uint32_t, std::uint32_t>> arretees_;  // HNH : les fonctions de script qui ont fait une faute (programme, position)
};

class Gta6PcPlaceholder final : public GameProfile {
public:
    const char* Name() const override { return "GTA VI PC (placeholder)"; }
    bool Matches(const HostInfo&) const override { return false; }  // exe name unknown until release
    std::uint32_t Build() const override { return 0; }
    std::vector<std::wstring_view> AntiCheatModules() const override { return {}; }  // fill from Q0
    std::vector<std::wstring_view> OnlineCommandLineFlags() const override { return {}; }
    // Start from the Xbox set: same engine, same compiler family.
    std::vector<scan::Target> ScanTargets() const override { return XboxTargets(); }
    ResolveResult Resolve(const HostInfo&, const pe::Module&, std::string* log) override {
        if (log) *log = "GTA VI PC profile is a placeholder";
        return ResolveResult::Unsupported;
    }
    NativeTarget FindTarget(std::uint64_t) override { return {}; }
    bool InstallTick(TickFn) override { return false; }
    void RemoveTick() override {}
    GameMode QueryMode(Invoker&) override { return GameMode::Unknown; }  // fail closed
};

}  // namespace

std::vector<std::unique_ptr<GameProfile>> CreateGta6Profiles() {
    std::vector<std::unique_ptr<GameProfile>> v;
    v.push_back(std::make_unique<Gta6Xbox>());
    v.push_back(std::make_unique<Gta6PcPlaceholder>());
    return v;
}

}  // namespace shvi
