// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : une porte ouverte par l'un s'ouvre chez tous. JAMAIS VU EN JEU, et coupe par defaut (« Portes communes », dans la page « En ligne »).
// Le jeu a ses propres portes, mais la table natives-lignes.tsv ne donne aucune fonction qui en trouve une, en dise le numero ou l'ouvre : IS_DOOR_CLOSED
// veut un numero que rien ne rend. Ici, une porte est donc un objet du decor, reconnu a sa forme (haut, large comme un passage, mince, le gond au bord),
// que l'on tourne d'un quart de tour, toujours du meme cote. Une porte coulissante, un rideau de fer ou une grille n'en sont pas : on n'y touche pas.
// La porte ne bouge que lorsque le fait revient de l'hote. Tout est remis en place a la fin de la partie.
#pragma once
#include "hnh_online_salon.hpp"
#include "hnh_online_vehicules.hpp"

#include <algorithm>
#include <cmath>
#include <map>
#include <vector>

namespace hnh_online::portes {

using vehicules::Jeu;
using vehicules::Ou;
using vehicules::Ref;
using vehicules::V3;

inline constexpr float kQuart = 1.5707963f, kDevantM = 2.2f, kPresM = 60.0f;  // les caps du jeu sont en radians
inline constexpr std::uint32_t kTourneMs = 500, kChercheMs = 2000;
inline constexpr std::size_t kObjets = 8192;
inline constexpr const char* kBesoins[] = {"DOES_ENTITY_EXIST", "GET_ENTITY_COORDS", "GET_ENTITY_HEADING", "SET_ENTITY_HEADING", "GET_ENTITY_MODEL", "GET_MODEL_DIMENSIONS", "FREEZE_ENTITY_POSITION"};

// ================================================================== ce qui decide
// La boite d'un modele, autour de son point d'attache. Au moindre doute, ce n'est pas une porte.
inline bool RessembleAUnePorte(const V3& mini, const V3& maxi) {
    if (!vehicules::Fini(mini) || !vehicules::Fini(maxi)) return false;
    const V3 t = vehicules::Moins(maxi, mini);
    const bool enX = t.x >= t.y;
    const float large = enX ? t.x : t.y, mince = enX ? t.y : t.x, a = enX ? mini.x : mini.y, b = enX ? maxi.x : maxi.y;
    return t.z >= 1.7f && t.z <= 3.2f && large >= 0.55f && large <= 1.7f && mince > 0.005f && mince <= 0.4f && std::min(std::fabs(a), std::fabs(b)) <= 0.2f;
}
// Un modele du jeu a 64 chiffres binaires, la ligne « porte » en porte 32 : il ne sert qu'a reconnaitre, avec la place du gond.
inline std::uint32_t Plie(std::uint64_t modele) { return static_cast<std::uint32_t>(modele ^ modele >> 32); }
// Le milieu d'une boite tournee de `cap`, a plat.
inline V3 Milieu(const V3& ou, float cap, const V3& mini, const V3& maxi) {
    const float x = (mini.x + maxi.x) / 2, y = (mini.y + maxi.y) / 2, c = std::cos(cap), s = std::sin(cap);
    return {ou.x + x * c - y * s, ou.y + x * s + y * c, ou.z + (mini.z + maxi.z) / 2};
}
// A quelle distance, si c'est devant moi (a soixante degres pres) ; negatif sinon.
inline float Devant(const V3& moi, float cap, const V3& la) {
    const float dx = la.x - moi.x, dy = la.y - moi.y, d = std::hypot(dx, dy);
    if (d > kDevantM || std::fabs(la.z - moi.z) > 2.0f) return -1;
    return d < 0.05f || (-std::sin(cap) * dx + std::cos(cap) * dy) >= 0.5f * d ? d : -1;
}

// ================================================================== ce qui touche au jeu
struct Tenue {
    Ref objet{};
    float repos = 0, ouverture = 0;  // ouverture : 0 fermee, 1 grande ouverte
    std::uint32_t vue = 0;
};
struct Memoire {
    std::map<CleDePorte, Tenue> tenues;
    std::vector<Ref> objets;
    std::uint32_t avant = 0, cherche = 0, revision = 0;
};
inline Memoire& M() { static Memoire m; return m; }

// La fonction que ce jeu n'a pas, et sans laquelle rien ne se fait ici. Nul : rien ne manque.
inline const char* Manque() {
    for (const char* n : kBesoins)
        if (!shvi::native_exists(shvi::sdk::EngineHash(n))) return n;
    return nullptr;
}
inline bool La(const Ref& r) { return vehicules::Vivant(r); }
inline float Cap(const Ref& r) { return Jeu<float>("GET_ENTITY_HEADING", r.lo, r.hi); }
inline bool LieuSur(const V3& x) {
    return vehicules::Fini(x) && std::fabs(x.x)<100000.f && std::fabs(x.y)<100000.f && std::fabs(x.z)<100000.f;
}
// Une porte enfoncee peut etre detruite, deplacee ou remplacee pendant le mouvement.
// Revalider la poignee, le modele et le gond avant chaque ecriture, sans rappeler un objet disparu.
inline bool MemePorte(const CleDePorte& cle,const Ref& objet) {
    if (!La(objet)) return false;
    const auto modele=vehicules::Modele(objet);
    if (!modele || Plie(modele)!=cle.modele) return false;
    const V3 ici=Ou(objet);
    if (!LieuSur(ici)) return false;
    const auto p=CleDePorte::De(cle.modele,ici.x,ici.y,ici.z);
    return cle.x==p.x && cle.y==p.y && cle.z==p.z;
}
inline void Tourner(const Tenue& t) { Jeu("SET_ENTITY_HEADING", t.objet.lo, t.objet.hi, std::remainder(t.repos + t.ouverture * kQuart, 4 * kQuart)); }
inline void Tenir(const Ref& r, bool oui) { Jeu("FREEZE_ENTITY_POSITION", r.lo, r.hi, oui); }

inline const std::vector<Ref>& Decor() {
    std::vector<Ref>& l = M().objets;
    l.resize(kObjets);
    l.resize(static_cast<std::size_t>(std::clamp(shvi::world_get_all(SHVI_ENTITY_OBJECT, l.data(), static_cast<int>(l.size())), 0, static_cast<int>(l.size()))));
    return l;
}

// La porte devant moi. Faux : il n'y en a pas, ou ce jeu ne sait pas la trouver. Parcourt tout le decor : seulement quand le joueur le demande.
inline bool Trouver(const Ref& moi, CleDePorte& cle) {
    if (Manque() || !La(moi)) return false;
    const V3 ici = Ou(moi);
    const float cap = Cap(moi);
    if (!LieuSur(ici) || !std::isfinite(cap)) return false;
    float mieux = kDevantM * 2;
    for (const Ref& r : Decor()) {
        if (!La(r)) continue;
        const V3 ou = Ou(r);
        if (!LieuSur(ou) || std::hypot(ou.x - ici.x, ou.y - ici.y) > 4.0f || std::fabs(ou.z - ici.z) > 4.0f) continue;
        const std::uint64_t modele = vehicules::Modele(r);
        if (!modele) continue;
        alignas(16) float mini[8] = {}, maxi[8] = {};  // plus que ce que le jeu y ecrit
        Jeu("GET_MODEL_DIMENSIONS", modele, shvi_p2u(mini), shvi_p2u(maxi));
        const V3 a = vehicules::De(mini), b = vehicules::De(maxi);
        if (!RessembleAUnePorte(a,b)) continue;
        const float face=Cap(r);
        if (!std::isfinite(face)) continue;
        const float d = Devant(ici, cap, Milieu(ou, face, a, b));
        if (d < 0 || d >= mieux) continue;
        mieux = d;
        cle = CleDePorte::De(Plie(modele), ou.x, ou.y, ou.z);
    }
    return mieux <= kDevantM && cle.modele != 0;
}

// Tout revient comme le jeu l'avait mis.
inline void Retirer() {
    Memoire& m = M();
    for (auto& [cle, t] : m.tenues) {
        if (!MemePorte(cle,t.objet)) continue;
        t.ouverture = 0;
        Tourner(t);
        if (MemePorte(cle,t.objet)) Tenir(t.objet, false);
    }
    m.tenues.clear();
    m.cherche = m.revision = 0;
}

inline EtatDePorte Voulu(const Salon& s, const CleDePorte& c) {
    const auto it = s.Portes().find(c);
    return it == s.Portes().end() ? EtatDePorte::Fermee : it->second;
}
// Les portes que la partie dit ouvertes ou verrouillees, pres de moi et pas encore en main : un seul passage dans le decor pour toutes.
inline void Chercher(const Salon& s, const V3& ici, std::uint32_t t) {
    Memoire& m = M();
    if (!LieuSur(ici)) return;
    std::vector<CleDePorte> manquent;
    for (const auto& [c, etat] : s.Portes())
        if (etat != EtatDePorte::Fermee && !m.tenues.count(c) && std::hypot(static_cast<float>(c.x) / 4 - ici.x, static_cast<float>(c.y) / 4 - ici.y) < kPresM) manquent.push_back(c);
    if (manquent.empty()) return;
    for (const Ref& r : Decor()) {
        if (!La(r)) continue;
        const V3 ou = Ou(r);
        if (!LieuSur(ou) || std::hypot(ou.x - ici.x, ou.y - ici.y) > kPresM + 1) continue;
        const CleDePorte place = CleDePorte::De(0, ou.x, ou.y, ou.z);
        for (const CleDePorte& c : manquent) {
            if (c.x != place.x || c.y != place.y || c.z != place.z || Plie(vehicules::Modele(r)) != c.modele || m.tenues.count(c)) continue;
            const float cap=Cap(r);
            if (!std::isfinite(cap) || !MemePorte(c,r)) continue;
            m.tenues[c] = {r, cap, 0, t};
            Tenir(r, true);
        }
    }
}

// A chaque image d'une partie, si le joueur l'a voulu et si Manque() n'a rien dit. Aucune porte dite ouverte : un test, et c'est tout.
inline void Tour(const Contexte& c, const Salon& s) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms, passe = std::min<std::uint32_t>(t - m.avant, 100);
    m.avant = t;
    if ((s.Portes().empty() && m.tenues.empty()) || !La(c.moi)) return;
    if (m.revision != s.Revision() || t - m.cherche >= kChercheMs) {
        m.revision = s.Revision();
        m.cherche = t;
        std::erase_if(m.tenues, [](const auto& p) { return !La(p.second.objet); });  // le decor l'a rangee : elle se retrouvera
        Chercher(s, Ou(c.moi), t);
    }
    for (auto it = m.tenues.begin(); it != m.tenues.end();) {
        Tenue& p = it->second;
        if (!MemePorte(it->first,p.objet)) { it=m.tenues.erase(it); continue; }
        const EtatDePorte etat = Voulu(s, it->first);
        const float but = etat == EtatDePorte::Ouverte ? 1.0f : 0.0f, pas = static_cast<float>(passe) / kTourneMs, avant = p.ouverture;
        p.ouverture = but > avant ? std::min(but, avant + pas) : std::max(but, avant - pas);
        if (p.ouverture != avant) Tourner(p);
        if (etat == EtatDePorte::Fermee && p.ouverture == 0) {  // refermee : elle est de nouveau au jeu
            if (MemePorte(it->first,p.objet)) Tenir(p.objet, false);
            it = m.tenues.erase(it);
        } else ++it;
    }
}

}  // namespace hnh_online::portes
