// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : apres une faute du menu (1.16.1). Une faute arrete le script du menu, et il ne repart jamais (src\core\fiber_scheduler.cpp). Les corps
// des amis restaient alors debout, sans vie, jusqu'a la fermeture du jeu, et les autres voyaient le mien fige. Un second script, minuscule, le remarque
// et sort de la partie a sa place, par le chemin ordinaire (Partie::Quitter, puis Partie::Finir) : tout ce que le registre connait s'en va.
//
// La page en ligne et sa partie sont dans le tas, pas dans la pile du script mort : elles sont encore la, telles que la faute les a laissees. Si l'une
// d'elles est abimee, ce second script s'arrete a son tour, sans plus de mal : les corps sont caches et retires en premier.
#pragma once
#include "hnh_online.hpp"

#include <atomic>
#include <chrono>
#include <cstdint>

namespace hnh_online::veilleur {

inline std::atomic<std::uint32_t> g_battement{0};
inline std::atomic<Partie*> g_partie{nullptr};
// Le script du menu, une fois par tour.
inline void Battre(Partie* p) {
    g_partie.store(p, std::memory_order_relaxed);
    g_battement.fetch_add(1, std::memory_order_relaxed);
}
// Le moteur reprend les deux scripts dans le meme passage : si celui-ci tourne et que l'autre ne bat plus, l'autre est mort.
struct Guet {
    // Compte en tours, pas en secondes : bien vivant, le menu peut en passer deux cents sans battre (un modele qui charge, trainer.hpp), quel que soit
    // le nombre d'images par seconde. Six cents : une dizaine de secondes.
    static constexpr int kMuet = 600;
    std::uint32_t vu = 0, sortiA = 0;
    int muet = 0, pas = 0;
    // Avant le tour suivant : rien ne presse tant que le menu bat.
    std::uint32_t Pause() const { return muet || pas ? 0u : 250u; }
    // Un tour. Faux : plus rien a faire, pour toujours.
    bool Tour(std::uint32_t battement, Partie* p, std::uint32_t t) {
        if (!pas) {
            if (battement != vu || !battement) { vu = battement; muet = 0; return true; }
            if (++muet < kMuet) return true;
            if (!p) return false;
            Noter("hnh_veilleur1161 le menu s'est arrete : sortie de la partie");
            sortiA = t;
            pas = 1;
        }
        if (pas == 1) { pas = 2; p->RetirerLesCorps(t); return true; }  // chaque pas une seule fois : s'il fait une faute, les precedents sont faits
        if (pas == 2) { pas = 3; p->Quitter(); return true; }
        if (p->AFinir()) p->Finir(t);
        return p->AFinir() && t - sortiA < 120000u;
    }
};
inline void Script(void*) {
    Guet g;
    for (;;) {
        using namespace std::chrono;
        const auto t = static_cast<std::uint32_t>(duration_cast<milliseconds>(steady_clock::now().time_since_epoch()).count());  // comme NowMs du menu
        if (!g.Tour(g_battement.load(std::memory_order_relaxed), g_partie.load(std::memory_order_relaxed), t)) return;
        shvi::wait(g.Pause());
    }
}

}  // namespace hnh_online::veilleur
