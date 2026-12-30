// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : la derniere porte avant le jeu. Aucune ligne du menu ne lui donne une position, une vitesse ou une force impossible : infinie,
// « pas un nombre » (une lecture ratee, puis un calcul dessus), ou plus de 10 000 000. Ecrite dans un corps, une telle valeur se repand dans
// la scene que la carte graphique dessine. L'appel ne part pas, le journal le dit une fois par fonction, et la ligne du menu compte un
// refus, comme quand c'est le jeu qui refuse. Les nombres sont regardes la ou ils sont emballes (to_slot, shvi.hpp) : le type y est sur.
#pragma once
#include "shvi/shvi.hpp"

#include <algorithm>
#include <cstdio>
#include <cstring>

namespace trainer::hnh::appels {

struct Porte {
    const shvi_api* jeu = nullptr;  // la vraie table
    shvi_api table{};               // la meme, dont trois fonctions passent par ici
    std::uint64_t fonction = 0;
    std::uint32_t refuses = 0;
    bool refuse = false;
    std::uint64_t dites[16] = {};
    std::size_t nDites = 0;
    alignas(16) std::uint64_t rien[4] = {};
};
inline Porte g_porte;

inline void Debut(std::uint64_t hash) {
    g_porte.fonction = hash;
    shvi::folie() = false;
    g_porte.jeu->native_init(hash);
}
inline std::uint64_t* Appel() {
    Porte& p = g_porte;
    p.refuse = shvi::folie();
    if (!p.refuse) return p.jeu->native_call();
    shvi::folie() = false;
    ++p.refuses;
    const auto fin = p.dites + p.nDites;
    if (p.nDites < std::size(p.dites) && std::find(p.dites, fin, p.fonction) == fin) {
        p.dites[p.nDites++] = p.fonction;
        char b[128];
        std::snprintf(b, sizeof(b), "trainer: un nombre impossible n'est pas parti vers le jeu (fonction 0x%016llX)", static_cast<unsigned long long>(p.fonction));
        if (p.jeu->log) p.jeu->log(b);
    }
    std::memset(p.rien, 0, sizeof(p.rien));
    return p.rien;
}
inline int Reussi() { return g_porte.refuse ? 0 : g_porte.jeu->native_call_succeeded(); }

// La table a donner a shvi::api() a la place de celle du noyau.
inline const shvi_api* Garder(const shvi_api* a) {
    Porte& p = g_porte;
    p = Porte{};
    p.jeu = a;
    const auto taille = std::min<std::size_t>(a->size, sizeof(p.table));
    std::memcpy(&p.table, a, taille);
    p.table.size = static_cast<decltype(p.table.size)>(taille);
    p.table.native_init = &Debut;
    p.table.native_call = &Appel;
    if (SHVI_API_HAS(a, native_call_succeeded) && a->native_call_succeeded) p.table.native_call_succeeded = &Reussi;
    return &p.table;
}

}  // namespace trainer::hnh::appels
