// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : l'objectif, le prochain point d'un defi et les points montres, poses sur la carte du jeu. Un repere n'est qu'un dessin de la carte : il ne
// change rien au monde, et il est retire des que son lieu ne compte plus, au plus tard en quittant la partie. JAMAIS VU EN JEU.
// Son style est « blip_style_objective », celui que 142 scripts du jeu donnent a leurs propres objectifs. REMOVE_BLIP prend, comme DELETE_VEHICLE,
// l'adresse ou le numero est range (lu dans ces memes scripts) : une case de 16 octets, comme pour une poignee.
#pragma once
#include "hnh_online_contexte.hpp"

#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <shvi/natives_full.hpp>

namespace hnh_online::reperes {

inline constexpr std::uint32_t kStyle = 0x1857A152u, kVerifie = 2000;
inline constexpr std::size_t kMax = 8;

struct Lieu { float x = 0, y = 0, z = 0; };
inline bool Meme(const Lieu& a, const Lieu& b) { return std::fabs(a.x - b.x) < 0.5f && std::fabs(a.y - b.y) < 0.5f && std::fabs(a.z - b.z) < 0.5f; }

struct Tenu {
    alignas(16) std::uint64_t blip = 0;  // le jeu y remet zero
    std::uint64_t reste = 0;             // la fin de la case
    Lieu ou;
};
struct Memoire {
    std::array<Tenu, kMax> tenus{};
    signed char sait = 0;
    std::uint32_t vuA = 0;
};
inline Memoire& M() { static Memoire m; return m; }

inline bool Sait() {
    if (!ReperesPermis()) return false;
    Memoire& m = M();
    if (!m.sait) {
        m.sait = 1;
        for (const char* n : {"BLIP_ADD_FOR_COORDS", "REMOVE_BLIP", "DOES_BLIP_EXIST"})
            if (!shvi::native_exists(shvi::sdk::EngineHash(n))) {
                m.sait = -1;
                Noter("reperes : la fonction %s manque a ce jeu, rien ne se pose sur sa carte", n);
            }
    }
    return m.sait > 0;
}
inline bool Vivant(const Tenu& t) { return t.blip && shvi::nativedb::all::DOES_BLIP_EXIST(static_cast<std::int32_t>(t.blip)); }
inline void Oter(Tenu& t) {
    if (Vivant(t)) shvi::nativedb::all::REMOVE_BLIP(reinterpret_cast<std::uint64_t>(&t.blip));
    t = {};
}

inline Lieu De(const float (&p)[3]) { return {p[0], p[1], p[2]}; }
// Jamais une position folle : elle vient d'un autre PC.
inline bool Bonne(const float (&p)[3]) {
    for (const float v : p)
        if (!std::isfinite(v) || std::fabs(v) >= 100000.0f) return false;
    return true;
}

// Les lieux qui comptent en ce moment, `n` au plus kMax. A chaque image : ne parle au jeu que si quelque chose a change, ou toutes les deux secondes.
inline void Tenir(const Lieu* voulus, std::size_t n, std::uint32_t t) {
    Memoire& m = M();
    n = n < kMax ? n : kMax;
    if (!n && !m.vuA) return;  // jamais rien pose
    if (!Sait()) return;
    const bool verifie = !m.vuA || t - m.vuA >= kVerifie;  // la carte s'est peut-etre videe : un chargement
    if (verifie) m.vuA = t ? t : 1;
    const auto voulu = [&](const Lieu& l) {
        for (std::size_t k = 0; k < n; ++k)
            if (Meme(voulus[k], l)) return true;
        return false;
    };
    for (Tenu& x : m.tenus)
        if (x.blip && !voulu(x.ou)) Oter(x);
        else if (x.blip && verifie && !Vivant(x)) x = {};
    for (std::size_t k = 0; k < n; ++k) {
        Tenu* libre = nullptr;
        bool deja = false;
        for (Tenu& x : m.tenus) {
            deja = deja || (x.blip && Meme(x.ou, voulus[k]));
            if (!x.blip && !libre) libre = &x;
        }
        if (deja || !libre || (!verifie && Meme(libre->ou, voulus[k]))) continue;  // refuse par le jeu : on retente dans deux secondes
        libre->ou = voulus[k];
        const Pendant ici(Morceau::kCarte, t);
        Jalon(Morceau::kCarte, "point d'un lieu", t);
        libre->blip = static_cast<std::uint32_t>(shvi::nativedb::all::BLIP_ADD_FOR_COORDS(kStyle, {voulus[k].x, voulus[k].y, voulus[k].z}));
    }
}
inline void Retirer() {
    if (M().sait > 0)
        for (Tenu& x : M().tenus)
            if (x.blip) Oter(x);
    M() = Memoire{};
}

}  // namespace hnh_online::reperes
