// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : l'objectif, le prochain point d'un defi et les points montres, poses sur la carte du jeu. Un repere n'est qu'un dessin de la carte : il ne
// change rien au monde, et il est retire des que son lieu ne compte plus, au plus tard en quittant la partie. JAMAIS VU EN JEU.
// Un repere appartient au script du jeu qui l'a pose (« Droit », plus bas) : lui seul peut en poser et en retirer, et le jeu les retire tous quand il finit.
// Son style est « blip_style_objective », celui que 142 scripts du jeu donnent a leurs propres objectifs. REMOVE_BLIP prend, comme DELETE_VEHICLE,
// l'adresse ou le numero est range (lu dans ces memes scripts) : une case de 16 octets, comme pour une poignee.
#pragma once
#include "hnh_fautes.hpp"
#include "hnh_online_contexte.hpp"

#include <algorithm>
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
    std::uint32_t script = 0;            // le numero de celui qui l'a pose ; 0 : pas dit
};
struct Memoire {
    std::array<Tenu, kMax> tenus{};
    signed char sait = 0;
    std::uint32_t vuA = 0;
};
inline Memoire& M() { static Memoire m; return m; }

inline bool La(const char* fonction) { return shvi::native_exists(shvi::sdk::EngineHash(fonction)); }

// Le menu passe-t-il en ce moment apres un script qui peut posseder un repere, et lequel ? Le noyau le dit depuis la 1.16.1 (hnh_passage.h). Sans ce
// droit, rien ne se pose ni ne se retire, et DOES_BLIP_EXIST rend zero sans avoir demande : un repere n'a pas disparu pour autant. Deplacer, tourner,
// nommer et colorer un repere deja pose marchent toujours. Un noyau plus ancien ne dit rien : oui, comme avant.
struct Droit {
    bool peut = true;
    std::uint32_t script = 0;
};
inline Droit LeDroit() {
    constexpr std::uint64_t kPeut = shvi::sdk::EngineHash("HNH_SCRIPT_PEUT"), kNumero = shvi::sdk::EngineHash("HNH_SCRIPT_NUMERO");
    Droit d;
    if (shvi::native_exists(kPeut)) d.peut = (shvi::invoke<std::uint64_t>(kPeut) & 0xFF) != 0;
    if (d.peut && shvi::native_exists(kNumero)) d.script = shvi::invoke<std::uint32_t>(kNumero);
    return d;
}
// Une faute du jeu pendant ce temps est couverte : ce qui est refuse se montre autrement, et le joueur n'a rien a y faire (hnh_fautes.hpp).
struct Couvert {
    std::uint32_t avant = Fautes();
    bool premier = !std::exchange(Ouvert(), true);  // l'un dans l'autre : une faute ne se compte qu'une fois
    Couvert() = default;
    ~Couvert() { if (premier) Ouvert() = false, ::hnh::FautesCouvertes() += Fautes() - avant; }
    static bool& Ouvert() { static bool ouvert = false; return ouvert; }
    Couvert(const Couvert&) = delete;
    Couvert& operator=(const Couvert&) = delete;
    static std::uint32_t Fautes() {
        constexpr std::uint64_t k = shvi::sdk::EngineHash("HNH_CALL_FAULTS");
        return shvi::native_exists(k) ? shvi::invoke<std::uint32_t>(k) : 0;
    }
};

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
// Ceux qu'il faut retirer, et que le script du moment ne peut pas retirer. Ils attendent le leur ; la carte et les lieux partagent cette liste. Pleine :
// le plus ancien est oublie, le jeu le retirera a la fin de son script.
inline constexpr std::size_t kAttente = 24;
struct Attente { std::array<Tenu, kAttente> liste{}; std::size_t n = 0; };
inline Attente& LAttente() { static Attente a; return a; }
inline void Oter(Tenu& t, const Droit& d) {
    if (t.blip && d.peut && t.script == d.script) {
        if (Vivant(t)) shvi::nativedb::all::REMOVE_BLIP(reinterpret_cast<std::uint64_t>(&t.blip));
    } else if (t.blip) {
        Attente& a = LAttente();
        if (a.n == kAttente) std::move(a.liste.begin() + 1, a.liste.end(), a.liste.begin()), --a.n;
        a.liste[a.n++] = t;
    }
    t = {};
}
inline void Oter(Tenu& t) { Oter(t, LeDroit()); }
// Ceux de ce script partent. `fin` : la partie est finie ; un autre script est passe depuis, donc le jeu a deja retire les autres.
inline void Purger(const Droit& d, bool fin = false) {
    Attente& a = LAttente();
    if (!a.n || !d.peut) return;
    Attente reste;
    for (std::size_t k = 0; k < a.n; ++k)
        if (a.liste[k].script == d.script) Oter(a.liste[k], d);
        else if (!fin) reste.liste[reste.n++] = a.liste[k];
    a = reste;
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
    const Droit d = LeDroit();
    if (!d.peut) return;  // la meme liste revient a l'image suivante
    const Couvert couvert;
    Purger(d);
    for (Tenu& x : m.tenus)
        if (x.blip && x.script != d.script) Oter(x, d);  // un autre script : le jeu les a retires avec l'ancien. A reposer tout de suite, une fois
    const bool verifie = !m.vuA || t - m.vuA >= kVerifie;  // la carte s'est peut-etre videe : un chargement
    if (verifie) m.vuA = t ? t : 1;
    const auto voulu = [&](const Lieu& l) {
        for (std::size_t k = 0; k < n; ++k)
            if (Meme(voulus[k], l)) return true;
        return false;
    };
    for (Tenu& x : m.tenus)
        if (x.blip && !voulu(x.ou)) Oter(x, d);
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
        libre->script = d.script;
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
