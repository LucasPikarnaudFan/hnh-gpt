// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : les pieces qu'un vehicule accepte, lues dans les tables du jeu, pour la page « Garage » du menu.
//
// L'atelier du jeu demande sa liste par une fonction de script (0xC08ADF8833F50C7F, corps 0x4AAAB00) : il lui faut un emplacement
// connu d'avance et le tableau d'un script. On lit la meme table que lui (0xA922F48) : une collection y donne tous ses emplacements
// d'un coup, avec les pieces de chacun. Chaque piece est cherchee dans la table des pieces (0xAB83EB8), comme le fait la fonction
// qui la monte : celles que le jeu ne saurait pas monter ne sont pas rendues.
//
// La couleur est une piece aussi : une piece dont un effet est du type 68 (la peinture). `Peintures` rend celles qui se montent a
// l'endroit de la peinture que porte CE vehicule, prises dans la table des pieces.
//
// RIEN N'EST ECRIT ICI. Monter et enlever passent par les fonctions de script du jeu, appelees par le menu.
//
// Lu dans le programme du jeu (Xbox 1.0.2.1, horodatage 1794606036), jamais essaye en jeu. Rien n'est branche si un seul octet
// attendu differe. Tout se fait sous le verrou des fonctions de script ; une adresse perdue rend « pas pret ».
#pragma once
#include <cstddef>
#include <cstdint>
#include <cstring>

namespace shvi::gta6::garage {

inline constexpr std::uint32_t kBuild = 1794606036u;

enum : std::int32_t {
    kAutreJeu = -1,  // le programme charge n'est pas celui qui a ete lu
    kPasPret = -2,   // le jeu n'a pas encore charge ses tables
    kInconnue = -3,  // cette collection n'est pas dans la table
};

// Une piece acceptee : cinq empreintes. samples/trainer/hnh_garage.hpp a la meme (un essai les compare).
struct Piece {
    std::uint32_t emplacement = 0;  // ou elle se monte
    std::uint32_t piece = 0;        // ce que recoit la fonction « monter »
    std::uint32_t sorte = 0;
    std::uint32_t nom = 0;
    std::uint32_t ligne = 0;        // l'emplacement sous lequel la collection la range : le meme, en principe
};
static_assert(sizeof(Piece) == 20);

// Une peinture qui irait sur ce vehicule. samples/trainer/hnh_garage.hpp a la meme (un essai les compare).
struct Peinture {
    std::uint32_t emplacement = 0;  // celui de la peinture montee
    std::uint32_t piece = 0;        // ce que recoit la fonction « monter »
    std::uint32_t couleur = 0;      // sa premiere couleur : FF dans l'octet haut, puis bleu, vert, rouge dans l'octet bas ; 0 : pas lue
};
static_assert(sizeof(Peinture) == 12);

inline constexpr std::uint32_t kLignesAuPlus = 256, kParLigne = 512, kMonteesAuPlus = 512, kEffetsAuPlus = 256;
inline constexpr std::uint32_t kTypePeinture = 0x44, kCouleurParDefaut = 0xBBE2B9FDu, kCouleursLentes = 64, kRegionsAuPlus = 32;

using VerrouFn = void (*)(void* verrou);
struct Calls {
    VerrouFn prendre = nullptr, rendre = nullptr;
    void* verrou = nullptr;
    const std::uint8_t* const* pieces = nullptr;     // la table des pieces
    const std::uint8_t* const* acceptees = nullptr;  // la table des collections
    const std::uint8_t* const* socle = nullptr;      // ce a quoi s'ajoutent les decalages des deux
    const std::uint8_t* mission = nullptr;           // le drapeau « en mission » que posent les scripts (SET_MISSION_FLAG)
    // Les versions toutes faites : leur table, et de quoi savoir laquelle un vehicule porte. Nulles si le jeu differe : le reste marche.
    const std::uint8_t* const* versions = nullptr;
    const std::uint8_t* (*entite)(const std::uint64_t* reference) = nullptr;
    const std::uint8_t* (*composant)(std::uint32_t numero) = nullptr;
    // Les peintures : `peintures` dit que leurs octets sont ceux qui ont ete lus ; les trois tables donnent leur couleur, nulles si la differe.
    bool peintures = false;
    const std::uint8_t* const* parRegion = nullptr;   // une peinture : une ligne de 0x14 octets par region
    const std::uint8_t* const* parListe = nullptr;    // une peinture : la liste des regions qu'elle change
    const std::uint8_t* const* couleurs = nullptr;    // les couleurs
    explicit operator bool() const { return prendre && rendre && verrou && pieces && acceptees && socle && mission; }
};

struct Site { std::uint32_t rva; std::uint8_t n; std::uint8_t bytes[52]; };
inline constexpr std::uint32_t kPrendre = 0x4B40, kRendre = 0x4D9DAB0, kVerrou = 0xAAD44E0, kPieces = 0xAB83EB8, kAcceptees = 0xA922F48, kSocle = 0xAB83EC0,
                               kMission = 0x98F84A8, kVersions = 0xA922F18, kEntite = 0xD35050, kComposant = 0x4E68150;
// Les octets attendus : la liste de l'atelier (l'adresse de sa table, du socle, puis ou sont les lignes), la recherche d'une ligne
// (0x20 octets, l'emplacement a +8), la table des pieces et l'emplacement d'une piece (+0C), sa sorte (+10), et la fonction qui
// resout ces empreintes : elle rend ce qu'on lui donne ; enfin ce qu'ecrit SET_MISSION_FLAG. Aucun ne touche une lecture de gs:[58h], que notre moteur reecrit.
inline constexpr Site kSites[] = {
    {0x4AAAB00, 52, {0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x4C, 0x8B, 0x0D, 0x34, 0x84, 0xE7, 0x05, 0x4C, 0x89, 0xC6, 0x41, 0x89, 0xD0,
                     0x4D, 0x85, 0xC9, 0x0F, 0x94, 0xC0, 0x85, 0xC9, 0x0F, 0x94, 0xC2, 0x08, 0xC2, 0x0F, 0x85, 0xC1, 0x01, 0x00, 0x00, 0x41, 0x80, 0x79, 0x20, 0x01, 0x75, 0x07}},
    {0x4AAAB4C, 7, {0x4C, 0x8B, 0x0D, 0x6D, 0x93, 0x0D, 0x06}},
    {0x4AAABCE, 32, {0x41, 0x80, 0x7B, 0x19, 0x01, 0x0F, 0x85, 0x15, 0x01, 0x00, 0x00, 0x49, 0x8B, 0x43, 0x10, 0x8B, 0x48, 0x14, 0x48, 0x8B, 0x50, 0x18, 0xE8, 0x87, 0x10, 0x84,
                     0xFE, 0x48, 0x85, 0xC0, 0x0F, 0x84}},
    {0x32EBC70, 40, {0x85, 0xC9, 0x74, 0x19, 0x89, 0xC9, 0x31, 0xC0, 0x48, 0xC1, 0xE1, 0x05, 0x44, 0x39, 0x42, 0x08, 0x74, 0x0E, 0x48, 0x83, 0xC2, 0x20, 0x48, 0x83, 0xC1, 0xE0,
                     0x75, 0xF0, 0xC3, 0x31, 0xC0, 0xC3, 0x48, 0x83, 0xC2, 0x10, 0x48, 0x89, 0xD0, 0xC3}},
    {0x3817BC0, 46, {0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x4C, 0x8B, 0x0D, 0xEB, 0xC2, 0x36, 0x07, 0x4D, 0x85, 0xC9, 0x0F, 0x94, 0xC0, 0x85, 0xC9, 0x41, 0x0F, 0x94, 0xC0, 0x41,
                     0x08, 0xC0, 0x0F, 0x85, 0xBD, 0x00, 0x00, 0x00, 0x41, 0x80, 0x79, 0x20, 0x01, 0x75, 0x07, 0x41, 0x80, 0x79, 0x21, 0x01}},
    {0x3817C79, 34, {0x41, 0x80, 0x7B, 0x19, 0x01, 0x75, 0x1F, 0x49, 0x8B, 0x43, 0x10, 0x48, 0x8D, 0x74, 0x24, 0x24, 0x48, 0x89, 0xD7, 0x48, 0x89, 0xF2, 0x8B, 0x48, 0x0C, 0xE8,
                     0x09, 0x21, 0x80, 0xFC, 0x8B, 0x06, 0x89, 0x07}},
    {0x5E8C010, 52, {0x56, 0x48, 0x83, 0xEC, 0x30, 0x89, 0xCA, 0x48, 0x8B, 0x0D, 0x9A, 0x7E, 0xCF, 0x04, 0xBE, 0xFF, 0xFF, 0xFF, 0xFF, 0x48, 0x85, 0xC9, 0x74, 0x26, 0xE8, 0xB3,
                     0x3C, 0xB9, 0xFB, 0x48, 0x85, 0xC0, 0x74, 0x1C, 0x80, 0x78, 0x19, 0x01, 0x75, 0x16, 0x48, 0x8B, 0x40, 0x10, 0x48, 0x8D, 0x74, 0x24, 0x2C, 0x48, 0x89, 0xF2}},
    {0x19DA0, 3, {0x89, 0x0A, 0xC3}},
    {0x3E90E5E, 14, {0x48, 0x8B, 0x06, 0x83, 0x38, 0x00, 0x0F, 0x95, 0xC1, 0xE8, 0x64, 0x4F, 0x00, 0x00}},
    {0x3E95DD0, 7, {0x88, 0x0D, 0xD2, 0x26, 0xA6, 0x05, 0xC3}},
    {kPrendre, 18, {0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x8B, 0x69, 0x1C, 0x48, 0x8B, 0x19}},
    {kRendre, 18, {0x48, 0x8B, 0x01, 0xFF, 0x49, 0x10, 0x75, 0x2A, 0x49, 0xB8, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF}},
};

// La pose d'une version : l'adresse de sa table, le modele qu'elle demande (+28) compare a celui du vehicule, et le numero de la version
// portee (+2E4 du composant) ; puis les deux fonctions qui trouvent un vehicule et ce composant.
inline constexpr Site kSitesVersions[] = {
    {0x3815BF0, 7, {0x48, 0x8B, 0x2D, 0x21, 0xD3, 0x10, 0x07}},
    {0x3815CAA, 44, {0x41, 0x80, 0x7D, 0x19, 0x01, 0x75, 0x1E, 0x49, 0x8B, 0x45, 0x28, 0x48, 0x8B, 0x4F, 0x20, 0x48, 0x85, 0xC9, 0x74, 0x06, 0x48, 0x8B, 0x49, 0x60, 0xEB, 0x02, 0x31, 0xC9, 0x48, 0x39, 0xC8, 0x0F, 0x84, 0xD8, 0x00, 0x00, 0x00, 0x48, 0x8B, 0x57, 0x20, 0x4C, 0x8D, 0x74}},
    {0x3815DBD, 22, {0x8B, 0x8F, 0x9C, 0x00, 0x00, 0x00, 0xE8, 0x88, 0x23, 0x65, 0x01, 0x49, 0x89, 0xC6, 0x39, 0xA8, 0xE4, 0x02, 0x00, 0x00, 0x75, 0x0D}},
    {0xD35050, 45, {0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x76, 0x22, 0x70, 0xFF, 0x48, 0x85, 0xC0, 0x74, 0x1E, 0x48, 0x89, 0xC6, 0x48, 0x8B, 0x00, 0xBA, 0xA9, 0xAA, 0x20, 0xF8, 0x48, 0x89, 0xF1, 0xFF, 0x50, 0x08, 0x84, 0xC0, 0x74, 0x09, 0x48, 0x89, 0xF0, 0x48, 0x83, 0xC4, 0x20, 0x5E, 0xC3}},
    {0x4E68150, 48, {0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x04, 0x00, 0x75, 0x3A, 0x81, 0xE1, 0xFF, 0xFF, 0x01, 0x00, 0x0F, 0xAF, 0x0D, 0x79, 0x5E, 0xD5, 0x05, 0x48, 0x8B, 0x05, 0x7E, 0x5E, 0xD5, 0x05, 0x83, 0xC1, 0x1E, 0x0F, 0xB7, 0x04, 0x48, 0x48, 0x3D, 0xFF, 0xFF, 0x00, 0x00, 0x74}},
};

// La peinture : les effets d'une piece (combien a +2C, les premiers a sauter a +70 et +71, leurs adresses a +30, leurs types a +50), les
// donnees d'un effet (+10), les pieces montees d'un vehicule (combien a +304, ou a +308), le type 68 de la peinture et son rang (+1C).
inline constexpr Site kSitesPeintures[] = {
    {0x4E6831E, 31, {0x8B, 0x47, 0x2C, 0x44, 0x0F, 0xB6, 0x7F, 0x70, 0x44, 0x8B, 0x76, 0x0C, 0x44, 0x29, 0xF8, 0x41, 0x39, 0xC6, 0x73, 0x64, 0x41, 0xC1, 0xE7, 0x03, 0x4C, 0x03, 0x7F, 0x30, 0x41, 0x89, 0xC4}},
    {0x4E68350, 39, {0x0F, 0xB6, 0x47, 0x71, 0x48, 0xC1, 0xE0, 0x02, 0x48, 0x03, 0x47, 0x50, 0x42, 0x39, 0x1C, 0xB0, 0x74, 0x0A, 0x49, 0xFF, 0xC6, 0x4D, 0x39, 0xF4, 0x75, 0xE6, 0xEB, 0x2A, 0x48, 0x8B, 0x06, 0x4B, 0x8B, 0x14, 0xF7, 0x48, 0x89, 0xF1, 0x48}},
    {0x4E683C0, 40, {0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x89, 0xCE, 0x48, 0x8B, 0x4A, 0x10, 0x48, 0x89, 0xD7, 0x8B, 0x56, 0x30, 0x48, 0x8B, 0x01, 0xFF, 0x10, 0x84, 0xC0, 0x74, 0x19, 0x48, 0x8B, 0x47, 0x10, 0x48, 0x85, 0xC0, 0x48, 0x89, 0x46, 0x20, 0x48}},
    {0x4E68273, 15, {0x44, 0x8B, 0x76, 0x08, 0x8B, 0x87, 0x04, 0x03, 0x00, 0x00, 0x41, 0x39, 0xC6, 0x73, 0xE5}},
    {0x4E68290, 14, {0x48, 0x8B, 0x8F, 0x08, 0x03, 0x00, 0x00, 0x4A, 0x8B, 0x1C, 0xF1, 0x48, 0x85, 0xDB}},
    {0x54B8D4D, 23, {0xC7, 0x40, 0x30, 0xA3, 0x10, 0x6D, 0x52, 0x48, 0x89, 0x10, 0xC5, 0xF8, 0x11, 0x40, 0x38, 0xC7, 0x40, 0x10, 0x44, 0x00, 0x00, 0x00, 0xC3}},
    {0x9007E0, 17, {0x48, 0x83, 0xEC, 0x28, 0xE8, 0xA7, 0x92, 0x74, 0xFF, 0x8B, 0x40, 0x1C, 0x48, 0x83, 0xC4, 0x28, 0xC3}},
};
// La couleur d'une peinture : ses deux tables, celle des couleurs, puis la mise en place d'une couleur, qui lit trois octets dans ses
// donnees (+0C) et les convertit pour la carte.
inline constexpr std::uint32_t kParRegion = 0x85681B0, kParListe = 0x85681A8, kCouleurs = 0x8FE1148;
inline constexpr Site kSitesCouleurs[] = {
    {0x498B3, 7, {0x4C, 0x8B, 0x05, 0xF6, 0xE8, 0x51, 0x08}},
    {0x49926, 7, {0x4C, 0x8B, 0x0D, 0x7B, 0xE8, 0x51, 0x08}},
    {0x377A333, 7, {0x48, 0x8B, 0x15, 0x0E, 0x6E, 0x86, 0x05}},
    {0x14E5DE3, 31, {0x48, 0x8B, 0x41, 0x10, 0x48, 0x89, 0xCE, 0x48, 0x8D, 0x7C, 0x24, 0x2C, 0x48, 0x89, 0xFA, 0x8B, 0x48, 0x0C, 0xE8, 0xA6, 0x3F, 0xB3, 0xFE, 0x8B, 0x1F, 0xB8, 0x10, 0x08, 0x00, 0x00, 0xC5}},
    {0x14E5F82, 30, {0xC1, 0xE1, 0x08, 0xC1, 0xE0, 0x10, 0x44, 0x89, 0xC2, 0x09, 0xC8, 0xC1, 0xFA, 0x1F, 0xC4, 0xC2, 0x68, 0xF2, 0xD0, 0x09, 0xD0, 0x89, 0x46, 0x28, 0x89, 0x46, 0x2C, 0x48, 0x83, 0xC4}},
};

// Les adresses, ou rien si le jeu charge n'est pas exactement celui qui a ete lu. `bad` : le premier endroit qui differe.
inline Calls Find(std::uint32_t build, std::uintptr_t base, std::size_t size, std::uint32_t* bad = nullptr) {
    if (bad) *bad = 0;
    if (build != kBuild || !base) return {};
    for (const Site& s : kSites)
        if (s.rva + std::size_t{s.n} > size || std::memcmp(reinterpret_cast<const void*>(base + s.rva), s.bytes, s.n) != 0) {
            if (bad) *bad = s.rva;
            return {};
        }
    for (const std::uint32_t donnee : {kVerrou + 0x20u, kPieces + 8u, kAcceptees + 8u, kSocle + 8u, kMission + 1u})
        if (donnee > size) return {};
    Calls c;
    c.prendre = reinterpret_cast<VerrouFn>(base + kPrendre);
    c.rendre = reinterpret_cast<VerrouFn>(base + kRendre);
    c.verrou = reinterpret_cast<void*>(base + kVerrou);
    c.pieces = reinterpret_cast<const std::uint8_t* const*>(base + kPieces);
    c.acceptees = reinterpret_cast<const std::uint8_t* const*>(base + kAcceptees);
    c.socle = reinterpret_cast<const std::uint8_t* const*>(base + kSocle);
    c.mission = reinterpret_cast<const std::uint8_t*>(base + kMission);
    for (const Site& s : kSitesVersions)
        if (kVersions + std::size_t{8} > size || s.rva + std::size_t{s.n} > size || std::memcmp(reinterpret_cast<const void*>(base + s.rva), s.bytes, s.n) != 0) return c;
    c.versions = reinterpret_cast<const std::uint8_t* const*>(base + kVersions);
    c.entite = reinterpret_cast<decltype(c.entite)>(base + kEntite);
    c.composant = reinterpret_cast<decltype(c.composant)>(base + kComposant);
    const auto pareils = [&](const auto& sites) {
        for (const Site& s : sites)
            if (s.rva + std::size_t{s.n} > size || std::memcmp(reinterpret_cast<const void*>(base + s.rva), s.bytes, s.n) != 0) return false;
        return true;
    };
    c.peintures = pareils(kSitesPeintures);
    if (c.peintures && kCouleurs + std::size_t{8} <= size && kParRegion + std::size_t{8} <= size && pareils(kSitesCouleurs)) {
        c.parRegion = reinterpret_cast<const std::uint8_t* const*>(base + kParRegion);
        c.parListe = reinterpret_cast<const std::uint8_t* const*>(base + kParListe);
        c.couleurs = reinterpret_cast<const std::uint8_t* const*>(base + kCouleurs);
    }
    return c;
}

namespace detail {
template <typename T>
inline T Lit(const std::uint8_t* p, std::size_t ou) {
    T v;
    std::memcpy(&v, p + ou, sizeof(v));
    return v;
}

// Une entree, cherchee comme le jeu la cherche : moitie par moitie quand la table est rangee, une par une sinon.
// Nulle si elle n'y est pas, ou si le jeu la dit invalide.
inline const std::uint8_t* Entree(const std::uint8_t* table, const std::uint8_t* socle, std::uint32_t cle) {
    const std::uint32_t nombre = Lit<std::uint32_t>(table, 0x14);
    const auto* ou = Lit<const std::uint8_t*>(table, 0x18);
    if (!cle || !nombre || !ou) return nullptr;
    const auto entree = [&](std::uint32_t k) -> const std::uint8_t* {
        const std::uint32_t d = Lit<std::uint32_t>(ou, std::size_t{k} * 4);
        return d ? socle + d : nullptr;
    };
    const std::uint8_t* e = nullptr;
    if (table[0x20] == 1 && table[0x21] != 1) {
        std::int64_t bas = 0, haut = std::int64_t{nombre} - 1;
        while (bas <= haut && !e) {
            const std::int64_t milieu = (bas + haut) / 2;
            const std::uint8_t* m = entree(static_cast<std::uint32_t>(milieu));
            const std::uint32_t h = m ? Lit<std::uint32_t>(m, 0x20) : 0;
            if (h == cle) e = m;
            else if (h > cle) haut = milieu - 1;
            else bas = milieu + 1;
        }
    } else {
        for (std::uint32_t k = 0; k < nombre && !e; ++k)
            if (const std::uint8_t* m = entree(k); m && Lit<std::uint32_t>(m, 0x20) == cle) e = m;
    }
    return e && e[0x19] == 1 ? e : nullptr;
}
// Ses donnees.
inline const std::uint8_t* Trouver(const std::uint8_t* table, const std::uint8_t* socle, std::uint32_t cle) {
    const std::uint8_t* e = Entree(table, socle, cle);
    return e ? Lit<const std::uint8_t*>(e, 0x10) : nullptr;
}

inline std::int32_t Lister(const Calls& c, std::uint32_t cle, Piece* out, std::int32_t max) {
    const std::uint8_t *socle = *c.socle, *acceptees = *c.acceptees, *pieces = *c.pieces;
    if (!socle || !acceptees || !pieces) return kPasPret;
    const std::uint8_t* d = Trouver(acceptees, socle, cle);
    if (!d) return kInconnue;
    std::uint32_t lignes = Lit<std::uint32_t>(d, 0x14);
    if (lignes > kLignesAuPlus) lignes = kLignesAuPlus;
    const auto* l = Lit<const std::uint8_t*>(d, 0x18);
    std::int32_t n = 0;
    for (std::uint32_t i = 0; l && i < lignes; ++i, l += 0x20) {
        std::uint32_t combien = Lit<std::uint32_t>(l, 0x14);
        if (combien > kParLigne) combien = kParLigne;
        const auto* p = Lit<const std::uint8_t*>(l, 0x18);
        for (std::uint32_t k = 0; p && k < combien; ++k) {
            Piece x;
            x.piece = Lit<std::uint32_t>(p, std::size_t{k} * 4);
            const std::uint8_t* q = Trouver(pieces, socle, x.piece);
            if (!q) continue;
            x.emplacement = Lit<std::uint32_t>(q, 0x0C);
            x.sorte = Lit<std::uint32_t>(q, 0x10);
            x.nom = Lit<std::uint32_t>(q, 0x18);
            x.ligne = Lit<std::uint32_t>(l, 0x08);
            if (!x.emplacement) continue;
            if (out && n < max) out[n] = x;
            ++n;
        }
    }
    return n;
}

inline std::int32_t Versions(const Calls& c, std::uint64_t modele, std::uint32_t* out, std::int32_t max) {
    const std::uint8_t *socle = *c.socle, *table = *c.versions;
    if (!socle || !table) return kPasPret;
    const std::uint32_t nombre = Lit<std::uint32_t>(table, 0x14);
    const auto* ou = Lit<const std::uint8_t*>(table, 0x18);
    std::int32_t n = 0;
    for (std::uint32_t k = 0; ou && k < nombre && nombre <= 0x100000; ++k) {
        const std::uint32_t d = Lit<std::uint32_t>(ou, std::size_t{k} * 4);
        if (!d || socle[d + std::size_t{0x19}] != 1 || Lit<std::uint64_t>(socle + d, 0x28) != modele) continue;
        if (out && n < max) out[n] = Lit<std::uint32_t>(socle + d, 0x20);
        ++n;
    }
    return n;
}
inline std::uint32_t Version(const Calls& c, const std::uint64_t* reference) {
    const std::uint8_t* e = c.entite(reference);
    const std::uint8_t* x = e ? c.composant(Lit<std::uint32_t>(e, 0x9C)) : nullptr;
    return x ? Lit<std::uint32_t>(x, 0x2E4) : 0;
}

// Les donnees de l'effet « peinture » d'une piece : la couleur principale (rang 0) d'abord, sinon la premiere. Nulles si elle n'en a pas.
inline const std::uint8_t* EffetPeinture(const std::uint8_t* fiche) {
    const std::uint32_t tous = Lit<std::uint32_t>(fiche, 0x2C);
    if (!tous || tous > kEffetsAuPlus) return nullptr;
    const std::uint32_t saute = fiche[0x70], types0 = fiche[0x71];
    const auto *effets = Lit<const std::uint8_t*>(fiche, 0x30), *types = Lit<const std::uint8_t*>(fiche, 0x50);
    const std::uint8_t* trouve = nullptr;
    for (std::uint32_t k = 0; effets && types && saute + k < tous; ++k) {
        if (Lit<std::uint32_t>(types, std::size_t{types0 + k} * 4) != kTypePeinture) continue;
        const auto* e = Lit<const std::uint8_t*>(effets, std::size_t{saute + k} * 8);
        const auto* d = e ? Lit<const std::uint8_t*>(e, 0x10) : nullptr;
        if (d && Lit<std::uint32_t>(d, 0x1C) == 0) return d;
        if (d && !trouve) trouve = d;
    }
    return trouve;
}
// Ou une piece se monte ; 0 : nulle part.
inline std::uint32_t Emplacement(const std::uint8_t* fiche) {
    const auto* d = Lit<const std::uint8_t*>(fiche, 0x10);
    return d ? Lit<std::uint32_t>(d, 0x0C) : 0;
}
// La premiere couleur d'une peinture qui n'est pas celle par defaut ; 0 : pas lue.
inline std::uint32_t Couleur(const Calls& c, const std::uint8_t* socle, std::uint32_t peinture) {
    if (!c.parRegion || !c.parListe || !c.couleurs || !peinture || !*c.couleurs) return 0;
    const std::uint8_t* lignes = nullptr;
    std::uint32_t combien = 0;
    if (const std::uint8_t* p = *c.parRegion ? Trouver(*c.parRegion, socle, peinture) : nullptr) {
        lignes = Lit<const std::uint8_t*>(p, 0x50);
        combien = Lit<std::uint32_t>(p, 0x4C);  // deduit : le nombre est juste avant la liste, comme pour ses trois autres listes
    } else if (const std::uint8_t* q = *c.parListe ? Trouver(*c.parListe, socle, peinture) : nullptr) {
        lignes = Lit<const std::uint8_t*>(q, 0x80);
        combien = Lit<std::uint32_t>(q, 0x7C);
    }
    if (combien > kRegionsAuPlus) combien = kRegionsAuPlus;
    for (std::uint32_t k = 0; lignes && k < combien; ++k) {
        const std::uint32_t nom = Lit<std::uint32_t>(lignes, std::size_t{k} * 0x14 + 8);
        const std::uint8_t* d = nom && nom != kCouleurParDefaut ? Trouver(*c.couleurs, socle, nom) : nullptr;
        if (d) return 0xFF000000u | (Lit<std::uint32_t>(d, 0x0C) & 0xFFFFFFu);
    }
    return 0;
}
// Rangee : on y cherche moitie par moitie. Sinon chaque recherche la lit en entier.
inline bool Rangee(const std::uint8_t* const* table) { return table && *table && (*table)[0x20] == 1 && (*table)[0x21] != 1; }

// Celles des memes regions que la peinture montee d'abord, puis les autres : les premieres sont les plus sures.
inline std::int32_t Peintures(const Calls& c, const std::uint64_t* reference, Peinture* out, std::int32_t max) {
    const std::uint8_t *socle = *c.socle, *table = *c.pieces;
    if (!socle || !table) return kPasPret;
    const std::uint8_t* v = c.entite(reference);
    const std::uint8_t* x = v ? c.composant(Lit<std::uint32_t>(v, 0x9C)) : nullptr;
    if (!x) return 0;
    const std::uint32_t montees = Lit<std::uint32_t>(x, 0x304);
    const auto* ou = Lit<const std::uint8_t*>(x, 0x308);
    const std::uint8_t* sienne = nullptr;
    std::uint32_t place = 0;
    for (std::uint32_t k = 0; ou && k < montees && montees <= kMonteesAuPlus; ++k) {
        const auto* f = Lit<const std::uint8_t*>(ou, std::size_t{k} * 8);
        const std::uint8_t* d = f ? EffetPeinture(f) : nullptr;
        if (!d || !Emplacement(f)) continue;
        const bool principale = Lit<std::uint32_t>(d, 0x1C) == 0;
        if (sienne && !principale) continue;
        sienne = d;
        place = Emplacement(f);
        if (principale) break;
    }
    if (!sienne) return 0;
    const std::uint32_t nombre = Lit<std::uint32_t>(table, 0x14), rang = Lit<std::uint32_t>(sienne, 0x1C);
    const auto* decalages = Lit<const std::uint8_t*>(table, 0x18);
    const bool vite = Rangee(c.parRegion) && Rangee(c.parListe) && Rangee(c.couleurs);
    bool ailleurs = false;  // y en a-t-il d'autres regions ? sinon la table n'est lue qu'une fois
    std::int32_t n = 0;
    for (const bool memes : {true, false})
        for (std::uint32_t k = 0; decalages && k < nombre && nombre <= 0x100000 && (memes || ailleurs); ++k) {
            const std::uint32_t d = Lit<std::uint32_t>(decalages, std::size_t{k} * 4);
            if (!d || socle[d + std::size_t{0x19}] != 1 || Emplacement(socle + d) != place) continue;
            const std::uint8_t* e = EffetPeinture(socle + d);
            if (!e || Lit<std::uint32_t>(e, 0x1C) != rang) continue;
            if ((std::memcmp(e + 0x14, sienne + 0x14, 8) == 0) != memes) { ailleurs = true; continue; }
            if (out && n < max) out[n] = {place, Lit<std::uint32_t>(socle + d, 0x20), vite || n < static_cast<std::int32_t>(kCouleursLentes) ? Couleur(c, socle, Lit<std::uint32_t>(e, 0x10)) : 0};
            ++n;
        }
    return n;
}
}  // namespace detail

// Les pieces d'une collection, dans l'ordre du jeu. Rend combien il y en a, meme au dela de `max`, ou un code negatif.
inline std::int32_t Lister(const Calls& c, std::uint32_t cle, Piece* out, std::int32_t max) {
    if (!c) return kAutreJeu;
    std::int32_t n = kPasPret;
    c.prendre(c.verrou);
    __try {
        __try {
            n = detail::Lister(c, cle, out, max);
        } __except (1) {
            n = kPasPret;
        }
    } __finally {
        c.rendre(c.verrou);
    }
    return n;
}

// Les versions toutes faites de ce modele (couleurs et pieces), dans l'ordre du jeu. Rend combien il y en a, ou un code negatif.
inline std::int32_t Versions(const Calls& c, std::uint64_t modele, std::uint32_t* out, std::int32_t max) {
    if (!c || !c.versions || !modele) return kAutreJeu;
    std::int32_t n = kPasPret;
    c.prendre(c.verrou);
    __try {
        __try {
            n = detail::Versions(c, modele, out, max);
        } __except (1) {
            n = kPasPret;
        }
    } __finally {
        c.rendre(c.verrou);
    }
    return n;
}

// Celle que ce vehicule porte ; 0 : aucune, ou pas un vehicule. Le meme chemin que la fonction du jeu qui rend sa collection.
inline std::uint32_t Version(const Calls& c, std::uint64_t lo, std::uint64_t hi) {
    if (!c || !c.versions || !c.entite || !c.composant || !lo) return 0;
    const std::uint64_t reference[2] = {lo, hi};
    std::uint32_t n = 0;
    c.prendre(c.verrou);
    __try {
        __try {
            n = detail::Version(c, reference);
        } __except (1) {
            n = 0;
        }
    } __finally {
        c.rendre(c.verrou);
    }
    return n;
}

// Les peintures qui se montent a l'endroit de celle que porte ce vehicule, elle comprise. Rend combien il y en a, meme au dela de `max` ;
// 0 : il n'en porte pas, ou ce n'est pas un vehicule ; ou un code negatif.
inline std::int32_t Peintures(const Calls& c, std::uint64_t lo, std::uint64_t hi, Peinture* out, std::int32_t max) {
    if (!c || !c.peintures || !c.entite || !c.composant || !lo) return kAutreJeu;
    const std::uint64_t reference[2] = {lo, hi};
    std::int32_t n = kPasPret;
    c.prendre(c.verrou);
    __try {
        __try {
            n = detail::Peintures(c, reference, out, max);
        } __except (1) {
            n = kPasPret;
        }
    } __finally {
        c.rendre(c.verrou);
    }
    return n;
}

// Une mission est-elle en cours, d'apres les scripts du jeu ? 1, 0, ou un code negatif. Un seul octet, lu sans verrou.
inline std::int32_t EnMission(const Calls& c) { return c ? (*static_cast<const volatile std::uint8_t*>(c.mission) ? 1 : 0) : kAutreJeu; }

}  // namespace shvi::gta6::garage
