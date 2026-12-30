// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : les autres joueurs sur la carte du jeu. Un repere par joueur present, qui le suit quatre fois par seconde, retire des qu'il part
// ou se tait cinq secondes. Comme les autres reperes, c'est un dessin de la carte : il ne change rien au monde. JAMAIS VU EN JEU.
// Pas de nom dessus : la seule fonction connue prend un joueur du vrai mode en ligne. Eteint : HNH_JOUEURS_CARTE=0.
#pragma once
#include "hnh_online_reperes.hpp"

#include <cstdlib>

namespace hnh_online::carte {

inline constexpr std::uint32_t kPas = 250, kTaire = 5000;

struct Memoire {
    std::array<reperes::Tenu, HNH_JOUEURS> tenus{};
    std::array<std::uint32_t, HNH_JOUEURS> vu{}, essaye{};
    signed char sait = 0;
    std::uint32_t a = 0, verifieA = 0;
};
inline Memoire& M() { static Memoire m; return m; }

inline bool Sait() {
    if (!ReperesPermis()) return false;
    Memoire& m = M();
    if (!m.sait) {
#pragma warning(suppress : 4996)  // lu une seule fois
        const char* v = std::getenv("HNH_JOUEURS_CARTE");
        m.sait = v && v[0] == '0' && !v[1] ? -1 : 1;
        for (const char* n : {"BLIP_ADD_FOR_COORDS", "SET_BLIP_COORDS", "REMOVE_BLIP", "DOES_BLIP_EXIST"})
            if (m.sait > 0 && !shvi::native_exists(shvi::sdk::EngineHash(n))) {
                m.sait = -1;
                Noter("carte : la fonction %s manque a ce jeu, les joueurs ne se montrent pas sur sa carte", n);
            }
    }
    return m.sait > 0;
}

// A chaque image, sur le fil du jeu.
inline void Tenir(const Contexte& c, std::uint32_t t) {
    Memoire& m = M();
    if ((m.a && t - m.a < kPas) || !Sait()) return;
    m.a = t ? t : 1;
    const bool verifie = !m.verifieA || t - m.verifieA >= reperes::kVerifie;  // la carte s'est peut-etre videe : un chargement
    if (verifie) m.verifieA = m.a;
    for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) {
        reperes::Tenu& x = m.tenus[p];
        const bool la = p != c.ma_place && (c.presents >> p & 1u);
        const auto& pos = c.etat[p].pos;
        const bool position = la && c.frais[p] && std::isfinite(pos[0]) && std::isfinite(pos[1]) && std::isfinite(pos[2]) &&
            std::fabs(pos[0])<100000.f && std::fabs(pos[1])<100000.f && std::fabs(pos[2])<100000.f;
        if (position) m.vu[p] = m.a;
        if (!la || !m.vu[p] || t - m.vu[p] >= kTaire) {  // parti, ou sans nouvelle
            if (x.blip) reperes::Oter(x);
            m.vu[p] = 0;
            continue;
        }
        if (!position) continue;  // rien d'ancien a appliquer, jamais de coordonnees non finies
        const bool bouge=x.blip && !reperes::Meme(x.ou,{pos[0],pos[1],pos[2]});
        if (x.blip && (verifie || bouge) && !reperes::Vivant(x)) x = {};
        const reperes::Lieu ou{c.etat[p].pos[0], c.etat[p].pos[1], c.etat[p].pos[2]};
        if (!x.blip) {
            if (m.essaye[p] && t - m.essaye[p] < reperes::kVerifie) continue;  // refuse par le jeu : au plus un essai toutes les deux secondes
            m.essaye[p] = m.a;
            x.ou = ou;
            const auto repere=shvi::nativedb::all::BLIP_ADD_FOR_COORDS(reperes::kStyle, {ou.x, ou.y, ou.z});
            if (repere>0) x.blip=static_cast<std::uint32_t>(repere);
        } else if (!reperes::Meme(x.ou, ou)) {
            x.ou = ou;
            shvi::nativedb::all::SET_BLIP_COORDS(static_cast<std::int32_t>(x.blip), {ou.x, ou.y, ou.z});
        }
    }
}
inline void Retirer() {
    if (M().sait > 0)
        for (reperes::Tenu& x : M().tenus)
            if (x.blip) reperes::Oter(x);
    M() = Memoire{};
}

}  // namespace hnh_online::carte
