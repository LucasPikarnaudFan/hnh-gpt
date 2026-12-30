// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : la limite du portefeuille (20 000 $), et de quoi l'enlever le temps de la partie.
//
// D'ou vient le 20 000 (lu dans le programme, puis dans la partie du 29 decembre 2026). La base des objets du jeu garde, dans la
// fiche de l'argent (7C407083), une table de maximums : un par place ou l'argent se range, 16 octets chacun (le maximum sur 64
// bits, puis la place). Le portefeuille que porte un heros est la place F8248DC6 : 20 000. Le jeu relit cette table chaque fois
// qu'il range de l'argent (0x2EB6BB0) ; -1 y veut dire « sans limite ». Ici on change cette seule valeur, en memoire : ni le jeu ni
// la sauvegarde ne sont touches, et elle disparait avec la partie.
//
// Pourquoi 999 999 999, et pas -1 : les scripts du jeu comptent l'argent sur 32 bits signes, 2 147 483 647 au plus. Avec -1, un gain
// de trop donnerait un nombre negatif ; avec 999 999 999, le jeu s'arrete de lui-meme bien avant.
//
// Une somme plus grande que le maximum remis reste entiere, et payer ne lit pas la table. Mais quand le jeu relit un sac enregistre
// (une sauvegarde), il ramene chaque tas a son maximum (0x288CEE2, et 0x288B53C pour l'autre forme) : la limite doit donc etre
// enlevee AVANT, c'est le travail de la veille (gta6_profile.cpp).
//
// Lu dans le programme du jeu (Xbox 1.0.2.1, horodatage 1794606036), jamais essaye en jeu. Rien n'est branche si un octet differe.
#pragma once
#include "hnh_objets.h"

namespace shvi::gta6::portefeuille {

inline constexpr std::uint32_t kPlace = 0xF8248DC6u;
inline constexpr std::int64_t kSansLimite = 999'999'999, kDuJeu = 20'000;

// Les octets attendus : la table telle que le jeu la lit pour ranger, puis pour relire un sac enregistre, et la ligne qui rabote.
inline constexpr objets::Site kSites[] = {
    {0x2EB6C56, 52, {0x0F, 0xB7, 0x48, 0x48, 0x48, 0x85, 0xC9, 0x74, 0x23, 0x48, 0x8B, 0x40, 0x40, 0x31, 0xFF, 0x8B, 0x50, 0x08, 0x81, 0xFA, 0x4A, 0xD4, 0xE2, 0xD7, 0x75, 0x03, 0x48, 0x8B, 0x38, 0x39, 0xF2, 0x74, 0x0F, 0x48, 0x83, 0xC0, 0x10, 0x48, 0xFF, 0xC9, 0x75, 0xE5, 0xEB, 0x07, 0x31, 0xFF, 0xEB, 0x03, 0x48, 0x8B, 0x38, 0x48}},
    {0x288CEA8, 52, {0x0F, 0xB7, 0x50, 0x48, 0x48, 0x85, 0xD2, 0x74, 0x2A, 0x44, 0x8B, 0x4D, 0x1C, 0x4C, 0x8B, 0x40, 0x40, 0x31, 0xC9, 0x45, 0x8B, 0x50, 0x08, 0x41, 0x81, 0xFA, 0x4A, 0xD4, 0xE2, 0xD7, 0x75, 0x03, 0x49, 0x8B, 0x08, 0x45, 0x39, 0xCA, 0x74, 0x0F, 0x49, 0x83, 0xC0, 0x10, 0x48, 0xFF, 0xCA, 0x75, 0xE2, 0xEB, 0x07, 0x31}},
    {0x288CEE2, 16, {0x48, 0x83, 0xF9, 0xFF, 0x74, 0x0A, 0x48, 0x39, 0x4D, 0x20, 0x7E, 0x04, 0x48, 0x89, 0x4D, 0x20}},
};

struct Limite {
    const std::uint8_t* const* base = nullptr;  // la base des objets du jeu
    std::int64_t duJeu = 0;                     // son maximum a lui, lu avant d'y toucher ; 0 : pas encore lu
    std::uint32_t place = kPlace;               // la place ; hnh_buckme.h se sert de la meme table pour une autre
    std::int64_t sans = kSansLimite, normal = kDuJeu;
    explicit operator bool() const { return base != nullptr; }
};
inline Limite Find(const objets::Calls& c, std::uintptr_t base, std::size_t size, std::uint32_t* bad = nullptr) {
    if (bad) *bad = 0;
    Limite l;
    if (c && base && objets::detail::Pareil(kSites, base, size, bad)) l.base = c.base;
    return l;
}

namespace detail {
// La case de ce maximum, ou rien : la base n'est pas encore chargee, ou la table n'a pas la forme lue (cette place une seule fois).
// La base se parcourt comme dans objets::Lister : 0x68 octets par objet, la table a + 0x48, son nombre a + 0x50.
inline std::int64_t* Case(const std::uint8_t* base, std::uint32_t place = kPlace) {
    using objets::detail::Lit;
    const auto* e = base ? Lit<const std::uint8_t*>(base, 0x58) : nullptr;
    const std::uint32_t combien = e ? Lit<std::uint16_t>(base, 0x60) : 0;
    for (std::uint32_t i = 0; i < combien; ++i, e += 0x68) {
        if (Lit<std::uint32_t>(e, 0) != objets::kArgent) continue;
        auto* t = Lit<std::uint8_t*>(e, 0x48);
        const std::uint32_t places = t ? Lit<std::uint16_t>(e, 0x50) : 0;
        std::int64_t* la = nullptr;
        for (std::uint32_t k = 0; k < places; ++k, t += 16) {
            if (Lit<std::uint32_t>(t, 8) != place) continue;
            if (la) return nullptr;
            la = reinterpret_cast<std::int64_t*>(t);
        }
        return la;
    }
    return nullptr;
}
}  // namespace detail

// Le plus que le portefeuille peut contenir maintenant (le total permis par ce noyau si le jeu n'a pas mis de limite), ou un code
// negatif. Une lecture.
inline std::int64_t Maximum(const Limite& l) {
    if (!l) return objets::kAutreJeu;
    std::int64_t max = objets::kPasPret;
    __try {
        if (const std::int64_t* la = detail::Case(*l.base, l.place)) max = *la < 0 || *la > objets::kMonnaieTotal ? objets::kMonnaieTotal : *la;
    } __except (1) {
        max = objets::kPasPret;
    }
    return max;
}

// Enlever la limite, ou remettre celle du jeu. Une seule ecriture de 8 octets alignes : le jeu lit l'ancienne valeur ou la neuve,
// jamais un melange. kFait, kDeja, kPasPret (la base n'est pas chargee) ou kPasEnvoye (la memoire n'a pas voulu).
inline std::int32_t Regler(Limite& l, bool sans) {
    if (!l) return objets::kAutreJeu;
    std::int32_t code = objets::kPasPret;
    __try {
        if (volatile std::int64_t* const la = detail::Case(*l.base, l.place)) {
            code = objets::kPasEnvoye;
            const std::int64_t avant = *la;
            if (avant < 0 || avant > l.sans) {
                code = objets::kDeja;  // le jeu n'en met pas ici : rien a enlever, rien a remettre
            } else {
                if (avant != l.sans) l.duJeu = avant;
                else if (!l.duJeu) l.duJeu = l.normal;  // deja enlevee avant nous, dans cette partie
                const std::int64_t voulu = sans ? l.sans : l.duJeu;
                if (avant != voulu) *la = voulu;
                code = *la != voulu ? objets::kPasEnvoye : avant == voulu ? objets::kDeja : objets::kFait;
            }
        }
    } __except (1) {  // le code dit ou : la base illisible, ou la case qui refuse l'ecriture
    }
    return code;
}

// Le choix garde par le menu (shvi\hnh_portefeuille.txt) : sa premiere ligne est « sans 1 » quand la case est cochee.
inline bool ChoixSans(const char* texte, std::size_t n) { return n >= 6 && std::memcmp(texte, "sans 1", 6) == 0 && (n == 6 || texte[6] == '\n' || texte[6] == '\r'); }

}  // namespace shvi::gta6::portefeuille
