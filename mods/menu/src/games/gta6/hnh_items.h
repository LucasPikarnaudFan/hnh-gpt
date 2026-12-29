// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : donner un objet au personnage (argent, arme) sans passer par un script.
//
// Le jeu n'a qu'une fonction qui ajoute un objet, VI_GIVE_ITEM_TO_PED_ASYNC (0x4A87F20). Sous un verrou du jeu, elle
// prepare une demande (0x192DA80), l'envoie (0x192D2A0), puis fabrique une « tache » pour le script qui attend le resultat
// (0x192D3C0). C'est cette tache qui faisait planter le menu d'origine : aucun script n'est derriere. On fait ici les deux
// premieres choses, sous le meme verrou, et on s'arrete la : l'envoi rend lui-meme ce que la demande tenait et previent ceux
// qui attendent ; personne n'attend, rien d'autre ne se passe.
//
// Lu dans le programme du jeu (Xbox 1.0.2.1, horodatage 1794606036), jamais essaye en jeu. Rien ne part si un seul octet
// attendu differe. Le garde-fou en ligne du noyau s'applique : cette fonction est branchee par son nom, comme les autres.
#pragma once
#include <cstddef>
#include <cstdint>
#include <cstring>

namespace shvi::gta6::items {

inline constexpr std::uint32_t kBuild = 1794606036u;
inline constexpr std::uint32_t kReason = 0xE4DF46D5u;  // joaat("default"), la raison que mettent les scripts

// Comment la quantite est donnee (+0x18).
enum : std::uint32_t { kTimesDefault = 0, kDirect = 1 };

struct alignas(16) PedRef {
    std::uint64_t lo = 0, hi = 0;
};

// Le bloc de 48 octets que les scripts remplissent.
struct alignas(32) Item {
    std::uint64_t unused0 = 0, unused8 = 0;
    std::uint32_t item = 0;    // +0x10
    std::uint32_t bundle = 0;  // +0x14 : un lot a la place d'un objet
    std::uint32_t mode = 0;    // +0x18
    std::int32_t amount = 0;   // +0x1C
    std::uint32_t slot = 0;    // +0x20 : 0 = la forme des scripts
    std::uint32_t reason = kReason;  // +0x24
    std::uint32_t kind = 1;          // +0x28 : ce que mettent les scripts
    std::uint32_t last = 0;          // +0x2C
};
static_assert(offsetof(Item, item) == 0x10 && offsetof(Item, bundle) == 0x14 && offsetof(Item, mode) == 0x18 &&
              offsetof(Item, amount) == 0x1C && offsetof(Item, slot) == 0x20 && offsetof(Item, reason) == 0x24 &&
              offsetof(Item, kind) == 0x28 && offsetof(Item, last) == 0x2C && sizeof(Item) == 0x40);

// La demande, comme VI_GIVE_ITEM_TO_PED_ASYNC la presente a la preparation : 0x84 octets a zero, sauf un mot.
struct alignas(32) Request {
    std::uint8_t bytes[0xA0];
};
inline void Blank(Request& r) {
    std::memset(&r, 0, sizeof(r));
    const std::uint64_t word = 0xA1212100ull;
    std::memcpy(r.bytes + 0x78, &word, sizeof(word));
}

using PrepareFn = bool (*)(const PedRef* ped, const Item* item, Request* out);
using SendFn = void (*)(std::uint32_t* result, const PedRef* ped, std::uint32_t* inventory, Request* request);
using LockFn = void (*)(void* lock);

struct Calls {
    PrepareFn prepare = nullptr;
    SendFn send = nullptr;
    LockFn lock = nullptr, unlock = nullptr;
    void* mutex = nullptr;
    const std::uint32_t* none = nullptr;  // le numero qui veut dire « pas envoye »
    explicit operator bool() const { return prepare && send && lock && unlock && mutex && none; }
};

struct Site {
    std::uint32_t rva;
    std::uint8_t n;
    std::uint8_t bytes[28];
};
inline constexpr std::uint32_t kHandler = 0x4A87F20, kTaskMaker = 0x192CE10, kPrepare = 0x192DA80, kSend = 0x192D2A0,
                               kLock = 0x4B40, kUnlock = 0x4D9DAB0, kMutex = 0xAAD44E0, kNone = 0xAB3CD80;
// Les premiers octets de chaque fonction. Ceux du gestionnaire et de la fabrique contiennent les adresses du verrou et du
// numero « pas envoye ». (La suite de 0x4B40 lit gs:[58h] : notre moteur la reecrit en chargeant le jeu.)
inline constexpr Site kSites[] = {
    {kHandler, 22, {0x56, 0x57, 0x48, 0x83, 0xEC, 0x68, 0x83, 0x79, 0x10, 0x00, 0x48, 0x89, 0xCE, 0x78, 0x5C, 0x48, 0x8D, 0x3D, 0xAA, 0xC5, 0x04, 0x06}},
    {kTaskMaker, 21, {0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0xC8, 0x01, 0x00, 0x00, 0x8B, 0x2D, 0x5B, 0xFF, 0x20, 0x09}},
    {kPrepare, 26, {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0x28, 0x02, 0x00, 0x00, 0x48, 0x89, 0xD7, 0x48, 0x8B, 0x01, 0x48}},
    {kSend, 25, {0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0xA8, 0x01, 0x00, 0x00, 0x48, 0x89, 0xCB, 0x48, 0x8B, 0x02, 0x48, 0x8B, 0x4A, 0x08, 0x4C, 0x89, 0xCE}},
    {kLock, 18, {0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x8B, 0x69, 0x1C, 0x48, 0x8B, 0x19}},
    {kUnlock, 18, {0x48, 0x8B, 0x01, 0xFF, 0x49, 0x10, 0x75, 0x2A, 0x49, 0xB8, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF}},
};

// Les fonctions, ou rien si le jeu charge n'est pas exactement celui qui a ete lu. `bad` : la premiere qui differe.
inline Calls Find(std::uint32_t build, std::uintptr_t base, std::size_t size, std::uint32_t* bad = nullptr) {
    if (bad) *bad = 0;
    if (build != kBuild || !base) return {};
    for (const Site& s : kSites) {
        if (s.rva + std::size_t{s.n} > size || std::memcmp(reinterpret_cast<const void*>(base + s.rva), s.bytes, s.n) != 0) {
            if (bad) *bad = s.rva;
            return {};
        }
    }
    if (kNone + std::size_t{4} > size || kMutex + std::size_t{0x20} > size) return {};
    Calls c;
    c.prepare = reinterpret_cast<PrepareFn>(base + kPrepare);
    c.send = reinterpret_cast<SendFn>(base + kSend);
    c.lock = reinterpret_cast<LockFn>(base + kLock);
    c.unlock = reinterpret_cast<LockFn>(base + kUnlock);
    c.mutex = reinterpret_cast<void*>(base + kMutex);
    c.none = reinterpret_cast<const std::uint32_t*>(base + kNone);
    return c;
}

enum : std::int32_t { kSent = 1, kRefused = 0, kNotSent = -1, kUnavailable = -2 };

// Rend kSent si le jeu a pris la demande, kRefused s'il ne connait pas l'objet ou n'en veut pas pour ce personnage,
// kNotSent s'il n'a pas pu l'envoyer. Le verrou est rendu meme si le jeu fait une faute en route (l'appelant l'attrape).
inline std::int32_t Give(const Calls& c, const PedRef& ped, const Item& asked) {
    if (!c) return kUnavailable;
    if ((!ped.lo && !ped.hi) || (!asked.item && !asked.bundle)) return kRefused;
    PedRef first = ped, second = ped;
    Item item = asked;
    Request request;
    Blank(request);
    std::uint32_t result = *c.none, inventory = 0xFFFFFFFFu;
    std::int32_t out = kRefused;
    c.lock(c.mutex);
    __try {
        if (c.prepare(&first, &item, &request)) {
            c.send(&result, &second, &inventory, &request);
            out = result == *c.none ? kNotSent : kSent;
        }
    } __finally {
        c.unlock(c.mutex);
    }
    return out;
}

}  // namespace shvi::gta6::items
