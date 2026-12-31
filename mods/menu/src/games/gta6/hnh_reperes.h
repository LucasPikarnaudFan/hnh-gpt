// SPDX-License-Identifier: GPL-3.0-or-later
// HNH 1.16.1 : tourner un repere pose sur la carte, et que personne ne porte.
//
// Aucune fonction de script ne le permet : le jeu ne donne un cap qu'aux reperes portes par un personnage ou une voiture. Il a pourtant sa
// propre fonction pour les autres (0x2B1ECF0 ; il s'en sert en 0x1857C17). Elle cherche le repere par son numero, celui que recoivent les
// scripts ; s'il n'existe plus, ou s'il est porte, elle ne fait rien ; sinon elle range le cap, en degres entiers, dans le lieu du repere
// (+8, 0x224B460). 360 y veut dire « sans cap », et elle le laisse passer sans rien changer. La fleche du style le relit a chaque image de
// la carte (0x6237A0). Le sens est celui de GET_ENTITY_HEADING, en degres : un repere porte tire le sien des memes deux nombres (0x628B80).
//
// Lu dans le programme du jeu (Xbox 1.0.2.1, horodatage 1794606036), jamais essaye en jeu. Rien n'est branche si un seul octet attendu
// differe. L'appel se fait sous le verrou des fonctions de script, comme SET_BLIP_COORDS ; il ne cree rien et ne tient rien.
#pragma once
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstring>

namespace shvi::gta6::reperes {

inline constexpr std::uint32_t kBuild = 1794606036u;

enum : std::int32_t {
    kFait = 1,       // demande au jeu. Il n'a rien change si ce repere n'existe plus, ou s'il est porte
    kMauvais = 0,    // pas de repere, ou pas un cap : le jeu n'a pas ete appele
    kAutreJeu = -1,  // le programme charge n'est pas celui qui a ete lu
    kFaute = -2,     // le jeu a fait une faute ; le verrou est rendu
};

using VerrouFn = void (*)(void* verrou);
struct Calls {
    VerrouFn prendre = nullptr, rendre = nullptr;
    void* verrou = nullptr;
    void (*tourner)(std::int32_t repere, float degres) = nullptr;
    explicit operator bool() const { return prendre && rendre && verrou && tourner; }
};

inline constexpr std::uint32_t kTourner = 0x2B1ECF0, kRanger = 0x224B460, kLieu = 0x66E0090, kPrendre = 0x4B40, kRendre = 0x4D9DAB0, kVerrou = 0xAAD44E0;

// La fonction entiere, et ce qu'elle traverse : la recherche du repere, l'ecriture du cap, le verrou. Aucun de ces octets n'est une lecture de
// gs:[58h], que notre moteur reecrit, ni une adresse corrigee au chargement.
inline constexpr std::uint8_t kEntiere[] = {0x56, 0x57, 0x48, 0x83, 0xEC, 0x48, 0xC5, 0xF8, 0x29, 0x74, 0x24, 0x30, 0x85, 0xC9, 0x74, 0x76, 0xC5, 0xF8, 0x28, 0xF1, 0x89,
                                              0xCE, 0xE8, 0x35, 0x9E, 0x3A, 0x02, 0xE8, 0x30, 0xBB, 0x0F, 0xFE, 0x48, 0x89, 0xC1, 0x89, 0xF2, 0xE8, 0x36, 0xBB, 0x0F, 0xFE,
                                              0x48, 0x85, 0xC0, 0x74, 0x57, 0xC5, 0xCA, 0x58, 0x05, 0x85, 0xB4, 0x63, 0x03, 0xC4, 0xE2, 0x79, 0x18, 0x0D, 0xE0, 0x81, 0x4A,
                                              0x03, 0xC5, 0xFA, 0x10, 0x15, 0xC8, 0x81, 0x4A, 0x03, 0xC5, 0xF8, 0x57, 0xC9, 0xC5, 0xF2, 0x5F, 0xC0, 0xC5, 0xF8, 0x2E, 0xD0,
                                              0x73, 0x30, 0x48, 0x8B, 0xB0, 0xB0, 0x00, 0x00, 0x00, 0x48, 0x8D, 0x7C, 0x24, 0x2C, 0x48, 0x89, 0xF9, 0xE8, 0xE6, 0xE5, 0x41,
                                              0xFE, 0x48, 0x8B, 0x06, 0x48, 0x89, 0xF1, 0x48, 0x89, 0xFA, 0xFF, 0x10, 0x84, 0xC0, 0x75, 0x0D, 0x48, 0x8B, 0x06, 0x48, 0x89,
                                              0xF1, 0xC5, 0xFA, 0x2C, 0xD6, 0xFF, 0x50, 0x70, 0xC5, 0xF8, 0x28, 0x74, 0x24, 0x30, 0x48, 0x83, 0xC4, 0x48, 0x5F, 0x5E, 0xC3};
struct Site { std::uint32_t rva; std::uint8_t n; std::uint8_t bytes[27]; };
inline constexpr Site kSites[] = {
    {kRanger, 7, {0xB0, 0x01, 0x66, 0x89, 0x51, 0x08, 0xC3}},
    {0x4EC8B40, 5, {0xE9, 0x1B, 0x00, 0x00, 0x00}},
    {0x4EC8B60, 10, {0x48, 0x83, 0xEC, 0x28, 0x8B, 0x0D, 0xC2, 0xFF, 0xF3, 0x01}},
    {0xC1A840, 8, {0x48, 0x8B, 0x05, 0x89, 0x03, 0xD8, 0x08, 0xC3}},
    {0xC1A850, 27, {0x56, 0x48, 0x83, 0xEC, 0x30, 0x48, 0x8D, 0x74, 0x24, 0x28, 0x49, 0x89, 0xF0, 0xE8, 0x0E, 0x00, 0x00, 0x00, 0x48, 0x8B, 0x06, 0x48, 0x83, 0xC4, 0x30, 0x5E, 0xC3}},
    {kPrendre, 18, {0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x8B, 0x69, 0x1C, 0x48, 0x8B, 0x19}},
    {kRendre, 18, {0x48, 0x8B, 0x01, 0xFF, 0x49, 0x10, 0x75, 0x2A, 0x49, 0xB8, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF}},
};

// Les adresses, ou rien si le jeu charge n'est pas exactement celui qui a ete lu. `bad` : le premier endroit qui differe.
inline Calls Find(std::uint32_t build, std::uintptr_t base, std::size_t size, std::uint32_t* bad = nullptr) {
    if (bad) *bad = 0;
    if (build != kBuild || !base) return {};
    const auto pareil = [&](std::uint32_t rva, const std::uint8_t* octets, std::size_t n) {
        if (rva + n <= size && std::memcmp(reinterpret_cast<const void*>(base + rva), octets, n) == 0) return true;
        if (bad) *bad = rva;
        return false;
    };
    if (!pareil(kTourner, kEntiere, sizeof(kEntiere))) return {};
    for (const Site& s : kSites)
        if (!pareil(s.rva, s.bytes, s.n)) return {};
    // Le lieu d'un repere pose : la fonction que la premiere appelle (+70) est bien celle qui range le cap.
    std::uint64_t la = 0;
    if (kLieu + std::size_t{0x78} <= size) std::memcpy(&la, reinterpret_cast<const void*>(base + kLieu + 0x70), sizeof(la));
    if (la != base + kRanger || kVerrou + std::size_t{0x20} > size) {
        if (bad) *bad = kLieu;
        return {};
    }
    Calls c;
    c.prendre = reinterpret_cast<VerrouFn>(base + kPrendre);
    c.rendre = reinterpret_cast<VerrouFn>(base + kRendre);
    c.verrou = reinterpret_cast<void*>(base + kVerrou);
    c.tourner = reinterpret_cast<decltype(c.tourner)>(base + kTourner);
    return c;
}

// Un cap quelconque, en degres : un nombre entier de 0 a 359. Faux : ce n'est pas un cap.
inline bool Entier(float degres, float* out) {
    if (!(degres > -1000000.0f && degres < 1000000.0f)) return false;  // « pas un nombre » n'est ni plus grand ni plus petit
    float d = std::floor(std::fmod(degres, 360.0f) + 0.5f);
    if (d < 0) d += 360.0f;
    *out = d >= 360.0f ? 0.0f : d;
    return true;
}

inline std::int32_t Tourner(const Calls& c, std::int32_t repere, float degres) {
    if (!c) return kAutreJeu;
    float cap = 0;
    if (!repere || !Entier(degres, &cap)) return kMauvais;
    std::int32_t rc = kFaute;
    c.prendre(c.verrou);
    __try {
        __try {
            c.tourner(repere, cap);
            rc = kFait;
        } __except (1) {
            rc = kFaute;
        }
    } __finally {
        c.rendre(c.verrou);
    }
    return rc;
}

}  // namespace shvi::gta6::reperes
