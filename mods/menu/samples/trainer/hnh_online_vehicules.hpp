// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : les vehicules partages. Un vehicule devient partage quand un joueur y monte : il demande le siege a l'hote (evenement MONTER),
// en proposant un numero a lui ; le jeu de l'hote accorde ou refuse, et le dit a tous. Celui qui conduit dit ou est le vehicule, les autres font
// suivre leur copie. Personne au volant : l'hote le dit. En deux moities : ce qui decide, sans aucune fonction du jeu (essaye par
// tests/hnh_online_vehicules_tests.hpp), puis ce qui touche au jeu (essaye a quatre par tests/hnh_online_quatre_tests.hpp).
#pragma once
#include "hnh_online_contexte.hpp"

#include <shvi/shvi.hpp>

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <string_view>
#include <utility>
#include <vector>

namespace hnh_online::vehicules {

// ================================================================== ce qui decide
inline constexpr int kVolant = -1, kPersonne = -1, kAucunSiege = -100, kSieges = 16;  // sieges : -1 (volant) a 14
inline constexpr std::uint32_t kExtrapoleMs = 145, kPassageMs = 600;
inline constexpr float kPareilM = 1.5f, kReposerM = 15.0f;  // kPareilM : deux voitures cote a cote sont a plus de 2 m
inline constexpr float kAutreM = 30.0f;                                         // un numero dit si loin de la voiture connue en designe une autre
inline constexpr float kRad = 0.017453292f, kDeg = 57.29578f;

struct V3 { float x = 0, y = 0, z = 0; };
struct Quat { float x = 0, y = 0, z = 0, w = 1; };
inline V3 Plus(const V3& a, const V3& b) { return {a.x + b.x, a.y + b.y, a.z + b.z}; }
inline V3 Moins(const V3& a, const V3& b) { return {a.x - b.x, a.y - b.y, a.z - b.z}; }
inline V3 Fois(const V3& a, float k) { return {a.x * k, a.y * k, a.z * k}; }
inline float Long(const V3& a) { return std::sqrt(a.x * a.x + a.y * a.y + a.z * a.z); }
inline float Scalaire(const V3& a, const V3& b) { return a.x * b.x + a.y * b.y + a.z * b.z; }
inline V3 De(const float* p) { return {p[0], p[1], p[2]}; }
inline void Vers(float* p, const V3& v) { p[0] = v.x; p[1] = v.y; p[2] = v.z; }
inline bool Fini(const V3& v) { return std::isfinite(v.x) && std::isfinite(v.y) && std::isfinite(v.z); }
inline V3 Borner(const V3& v, float auPlus) { const float n = Long(v); return n > auPlus ? Fois(v, auPlus / n) : v; }

// ------------------------------------------------------------------ les orientations (ordre 2 du jeu : lacet z, tangage x, roulis y)
inline Quat Mul(const Quat& a, const Quat& b) {
    return {a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y, a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
            a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w, a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z};
}
inline Quat Norme(const Quat& q) {
    const float n = std::sqrt(q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w);
    return std::isfinite(n) && n > 1e-6f ? Quat{q.x / n, q.y / n, q.z / n, q.w / n} : Quat{};
}
inline Quat Inverse(const Quat& q) { return {-q.x, -q.y, -q.z, q.w}; }
inline Quat DesAngles(const V3& r) {  // radians
    const Quat z{0, 0, std::sin(r.z / 2), std::cos(r.z / 2)}, x{std::sin(r.x / 2), 0, 0, std::cos(r.x / 2)}, y{0, std::sin(r.y / 2), 0, std::cos(r.y / 2)};
    return Norme(Mul(Mul(z, x), y));
}
inline V3 EnAngles(const Quat& q) {  // radians
    const float s = std::clamp(2 * (q.y * q.z + q.w * q.x), -1.0f, 1.0f);
    return {std::asin(s), std::atan2(-2 * (q.x * q.z - q.w * q.y), 1 - 2 * (q.x * q.x + q.y * q.y)),
            std::atan2(-2 * (q.x * q.y - q.w * q.z), 1 - 2 * (q.x * q.x + q.z * q.z))};
}
inline V3 Devant(const Quat& q) { return {2 * (q.x * q.y - q.w * q.z), 1 - 2 * (q.x * q.x + q.z * q.z), 2 * (q.y * q.z + q.w * q.x)}; }
inline V3 Droite(const Quat& q) { return {1 - 2 * (q.y * q.y + q.z * q.z), 2 * (q.x * q.y + q.w * q.z), 2 * (q.x * q.z - q.w * q.y)}; }
inline float EcartDeg(const Quat& a, const Quat& b) {
    return 2 * std::acos(std::min(1.0f, std::fabs(a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w))) * kDeg;
}
inline Quat Entre(const Quat& a, const Quat& b, float t) {
    const float s = a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w < 0 ? -1.0f : 1.0f;
    return Norme({a.x + (s * b.x - a.x) * t, a.y + (s * b.y - a.y) * t, a.z + (s * b.z - a.z) * t, a.w + (s * b.w - a.w) * t});
}
// De a vers b en `dt` secondes : axe par vitesse, radians par seconde ; et l'inverse.
inline V3 Tourne(const Quat& a, const Quat& b, float dt) {
    if (dt <= 0) return {};
    Quat d = Mul(b, Inverse(a));
    if (d.w < 0) d = {-d.x, -d.y, -d.z, -d.w};
    const float s = std::sqrt(d.x * d.x + d.y * d.y + d.z * d.z);
    if (s < 1e-5f) return {};
    return Fois({d.x, d.y, d.z}, 2 * std::atan2(s, d.w) / (s * dt));
}
inline Quat Avancer(const Quat& q, const V3& w, float dt) {
    const float n = Long(w), a = n * dt;
    if (!std::isfinite(a) || a < 1e-5f) return q;
    const V3 u = Fois(w, std::sin(a / 2) / n);
    return Norme(Mul({u.x, u.y, u.z, std::cos(a / 2)}, q));
}

// ------------------------------------------------------------------ les sieges
// Ou est chaque siege dans la voiture, en gros : a droite, devant. -1 le conducteur, a gauche ; 0 a cote ; puis deux par rangee.
inline std::pair<float, float> OuEst(int siege) {
    const int k = siege + 1;
    return {k % 2 ? 0.6f : -0.6f, 0.4f - 1.0f * static_cast<float>(k / 2)};
}
// Le siege libre le plus proche de quelqu'un qui est a (`droite`, `devant`) du milieu de la voiture. `passagers` : combien, volant non compris.
template <class Libre>
int SiegeProche(float droite, float devant, int passagers, bool volantAussi, const Libre& libre) {
    int mieux = kAucunSiege;
    float d2 = 0;
    for (int s = volantAussi ? kVolant : 0; s < std::min(passagers, kSieges - 1); ++s) {
        if (!libre(s)) continue;
        const auto [x, y] = OuEst(s);
        const float d = (x - droite) * (x - droite) + (y - devant) * (y - devant);
        if (mieux == kAucunSiege || d < d2 - 1e-4f) { mieux = s; d2 = d; }
    }
    return mieux;
}

// ------------------------------------------------------------------ les numeros, et le mot d'un evenement
// Chaque place a les siens : numero % 4 == place, jamais 0. Deux joueurs n'en proposent donc jamais le meme, et personne n'en prend plus de huit.
inline constexpr int kParPlace = static_cast<int>(HNH_VEHICULES / HNH_JOUEURS);
inline std::uint32_t Numero(std::uint32_t place, int k) { return (place ? place : HNH_JOUEURS) + HNH_JOUEURS * static_cast<std::uint32_t>(k); }
// `b` de MONTER et de DESCENDRE. Le noyau du reseau le lit au passage (sieges.rs) pour remplir `vehicule` et `siege` de chaque joueur.
struct Mot { int siege = kAucunSiege, joueur = 0, passagers = 0; bool reponse = false, accorde = false; };
inline std::uint64_t Ecrire(const Mot& m) {
    return static_cast<std::uint64_t>((m.siege + 128) & 0xFF) | static_cast<std::uint64_t>(m.joueur & 0xFF) << 8 | static_cast<std::uint64_t>(m.passagers & 0xFF) << 16 |
           (m.reponse ? 1ull << 24 : 0) | (m.accorde ? 1ull << 25 : 0);
}
inline bool Lire(std::uint64_t b, Mot& m) {
    m = {static_cast<int>(b & 0xFF) - 128, static_cast<int>(b >> 8 & 0xFF), static_cast<int>(b >> 16 & 0xFF), (b >> 24 & 1) != 0, (b >> 25 & 1) != 0};
    const bool siege = m.siege == kAucunSiege || (m.siege >= kVolant && m.siege < kSieges - 1);
    return b >> 26 == 0 && siege && m.joueur < static_cast<int>(HNH_JOUEURS) && m.passagers < kSieges;
}

// ------------------------------------------------------------------ le registre : ce que l'hote a accorde, le meme chez les quatre joueurs
struct Fiche {
    std::uint32_t numero = 0;  // 0 : case libre
    std::uint64_t modele = 0;  // 0 : personne ne l'a encore dit
    V3 pos;
    std::array<int, kSieges> assis{};  // [siege + 1] : la place du joueur, ou kPersonne
    std::uint32_t foiDepuis = 0, videDepuis = 0, accordeA = 0;
    int foi = 0;              // la place de celui qui dit ou est le vehicule
    int dernier = kPersonne;  // le dernier qui l'a conduit
    int Conducteur() const { return assis[0]; }
    bool Vide(int sauf = kPersonne) const { return std::all_of(assis.begin(), assis.end(), [sauf](int j) { return j == kPersonne || j == sauf; }); }
    bool Ailleurs(std::uint64_t m, const V3& p) const { return modele != m || Long(Moins(pos, p)) > kAutreM; }
    int SiegeDe(int joueur) const {
        for (int k = 0; k < kSieges; ++k) if (assis[static_cast<std::size_t>(k)] == joueur) return k - 1;
        return kAucunSiege;
    }
    int Occupant(int siege) const { return siege >= kVolant && siege < kSieges - 1 ? assis[static_cast<std::size_t>(siege + 1)] : kPersonne; }
    bool Libre(int siege) const { return siege >= kVolant && siege < kSieges - 1 && Occupant(siege) == kPersonne; }
};

class Registre {
public:
    Fiche* De(std::uint32_t numero) { return numero && numero <= HNH_VEHICULES && fiches_[numero].numero ? &fiches_[numero] : nullptr; }
    const Fiche* De(std::uint32_t numero) const { return const_cast<Registre*>(this)->De(numero); }
    int Combien() const {
        return static_cast<int>(std::count_if(fiches_.begin(), fiches_.end(), [](const Fiche& f) { return f.numero != 0; }));
    }
    const Fiche* OuEstAssis(int joueur) const {
        for (const Fiche& f : fiches_) if (f.numero && f.SiegeDe(joueur) != kAucunSiege) return &f;
        return nullptr;
    }

    // Chez l'hote : `joueur` demande ce siege de cette voiture. Le numero rendu n'est pas toujours celui qu'il propose : deux joueurs qui prennent
    // la meme voiture garee, chacun dans son monde, sont dans la meme.
    struct Reponse { std::uint32_t numero = 0; bool oui = false; };
    Reponse Juger(int joueur, std::uint32_t numero, std::uint64_t modele, const V3& pos, int siege, int passagers) const {
        if (!numero || numero > HNH_VEHICULES || !modele || !Fini(pos) || joueur < 0 || joueur >= static_cast<int>(HNH_JOUEURS)) return {numero, false};
        if (siege < kVolant || siege >= std::min(passagers, kSieges - 1)) return {numero, false};
        const Fiche* f = De(numero);
        if (!f || f->Ailleurs(modele, pos)) {  // un numero neuf, ou qui a deja servi a une autre voiture
            if (const std::uint32_t la = DejaPartagee(modele, pos)) f = De(numero = la);
            else {  // un numero a lui, ou la voiture qu'il conduisait quand sa liaison s'est coupee : il a roule depuis
                const bool sien = numero % HNH_JOUEURS == static_cast<std::uint32_t>(joueur) || (f && f->modele == modele && f->dernier == joueur);
                return {numero, sien && (!f || f->Vide(joueur))};
            }
        }
        const int la = f->Occupant(siege);
        return {numero, la == kPersonne || la == joueur};
    }
    std::uint32_t DejaPartagee(std::uint64_t modele, const V3& pos) const {  // la plus proche de ce modele, a moins d'un metre et demi
        std::uint32_t n = 0;
        float loin = kPareilM;
        for (const Fiche& f : fiches_)
            if (f.numero && f.modele == modele)
                if (const float d = Long(Moins(f.pos, pos)); d < loin) { loin = d; n = f.numero; }
        return n;
    }
    // L'hote l'a accorde.
    void Accorder(int joueur, std::uint32_t numero, std::uint64_t modele, const V3& pos, int siege, std::uint32_t ms) {
        Connaitre(numero, modele, pos);
        Asseoir(joueur, numero, siege, ms);
        if (Fiche* f = De(numero)) f->accordeA = ms;
    }
    // `joueur` a ce siege. Il n'est que dans un vehicule, et sur un seul siege ; celui qui l'avait n'y est plus.
    void Asseoir(int joueur, std::uint32_t numero, int siege, std::uint32_t ms) {
        if (!numero || numero > HNH_VEHICULES || joueur < 0 || joueur >= static_cast<int>(HNH_JOUEURS) || siege < kVolant || siege >= kSieges - 1) return;
        Fiche& f = Ouvrir(numero);
        for (Fiche& g : fiches_)
            if (const int s = g.numero ? g.SiegeDe(joueur) : kAucunSiege; s != kAucunSiege) {
                g.assis[static_cast<std::size_t>(s + 1)] = kPersonne;
                if (&g != &f) Foi(g, ms);
            }
        f.assis[static_cast<std::size_t>(siege + 1)] = joueur;
        Foi(f, ms);
    }
    // Un etat recu decrit ce vehicule. Vrai : ce numero designe maintenant une autre voiture, la copie d'avant ne vaut plus rien.
    bool Connaitre(std::uint32_t numero, std::uint64_t modele, const V3& pos) {
        if (!numero || numero > HNH_VEHICULES || !modele || !Fini(pos)) return false;
        Fiche& f = Ouvrir(numero);
        const bool autre = f.modele && f.modele != modele;
        f.modele = modele;
        f.pos = pos;
        return autre;
    }
    // Descendu, ou parti de la partie. Rend le vehicule qu'il quitte, 0 : aucun.
    std::uint32_t Descendre(int joueur, std::uint32_t ms) {
        std::uint32_t quitte = 0;
        for (Fiche& f : fiches_) {
            const int s = f.numero ? f.SiegeDe(joueur) : kAucunSiege;
            if (s == kAucunSiege) continue;
            f.assis[static_cast<std::size_t>(s + 1)] = kPersonne;
            Foi(f, ms);
            quitte = f.numero;
        }
        return quitte;
    }
    // Un numero de cette place pour une voiture que personne ne partage encore : le premier libre, sinon celui qui est vide depuis le plus
    // longtemps. 0 : quelqu'un est assis dans les huit.
    std::uint32_t Nouveau(std::uint32_t place) const {
        std::uint32_t vieux = 0;
        for (int k = 0; k < kParPlace; ++k) {
            const std::uint32_t n = Numero(place, k);
            const Fiche& f = fiches_[n];
            if (!f.numero) return n;
            if (f.Vide() && (!vieux || static_cast<std::int32_t>(f.videDepuis - fiches_[vieux].videDepuis) < 0)) vieux = n;
        }
        return vieux;
    }
    void Vider() { fiches_ = {}; }

private:
    static void Foi(Fiche& f, std::uint32_t ms) {
        const int foi = f.Conducteur() == kPersonne ? 0 : f.Conducteur();  // personne au volant : l'hote
        if (foi != f.foi) { f.foi = foi; f.foiDepuis = ms; }
        if (f.Conducteur() != kPersonne) f.dernier = f.Conducteur();
        if (f.Vide()) f.videDepuis = ms;
    }
    Fiche& Ouvrir(std::uint32_t numero) {
        Fiche& f = fiches_[numero];
        if (!f.numero) {
            f = Fiche{};
            f.numero = numero;
            f.assis.fill(kPersonne);
        }
        return f;
    }
    std::array<Fiche, HNH_VEHICULES + 1> fiches_{};
};

// ------------------------------------------------------------------ faire suivre sa copie
enum class Geste { kRien, kSuivre, kReposer };
struct Consigne { Geste geste = Geste::kRien; V3 pos, vitesse; Quat orientation; };
// Un seul proprietaire a la fois, y compris au moment du passage de volant.
// Un paquet tardif de l'ancien n'a pas le droit de deplacer ni detruire la copie.
inline bool Croire(const Fiche& f, const HnhVehicule& v, std::uint32_t) {
    return v.fait_foi == static_cast<std::uint32_t>(f.foi);
}
// L'âge est celui de la pose déjà lissée par le réseau. Ne jamais rajouter le ping.
// Toujours produire une commande physique bornée, même en attente d'un recalage.
inline Consigne Suivre(const V3& ici, const Quat& tourne, const HnhVehicule& la, std::uint32_t age, float dt=1.f/60.f) {
    Consigne c;
    const float t = static_cast<float>(std::min(age, kExtrapoleMs)) / 1000.0f;
    // dans un virage la vitesse tourne avec la voiture : sans cela, la copie coupe et traine
    const float lacet = std::isfinite(la.rotation[2]) ? std::clamp(la.rotation[2], -1.5f, 1.5f) * t : 0.0f;
    const auto tournee = [&la](float a) { return V3{la.vitesse[0] * std::cos(a) - la.vitesse[1] * std::sin(a), la.vitesse[0] * std::sin(a) + la.vitesse[1] * std::cos(a), la.vitesse[2]}; };
    c.vitesse = tournee(lacet);
    c.pos = Plus(De(la.pos), Fois(tournee(lacet / 2), t));
    c.orientation = Avancer(Norme({la.orientation[0], la.orientation[1], la.orientation[2], la.orientation[3]}), De(la.rotation), t);
    if (!Fini(c.pos) || !Fini(c.vitesse) || !Fini(ici)) return c;
    const V3 ecart = Moins(c.pos, ici);
    const float d = Long(ecart), a = EcartDeg(tourne, c.orientation);
    // Une rotation seule ne déplace jamais le véhicule, même dans un tête-à-queue.
    dt=std::clamp(dt,0.004f,0.08f);
    if (Long(c.vitesse) < 0.15f && d < 0.06f && a < 1.5f) return c;  // gare, et bien gare : la physique dort
    c.geste = d > std::max(kReposerM,Long(c.vitesse)*0.55f) ? Geste::kReposer : Geste::kSuivre;
    V3 rattrape = Fois(ecart,-std::expm1(-dt/0.20f)/dt);
    const float n = Long(rattrape);
    const float limite=8.f+std::clamp((d-2.7f)*8.f,0.f,4.f)*std::clamp((Long(c.vitesse)-10.f)/8.f,0.f,1.f);
    if (n > limite) rattrape = Fois(rattrape, limite / n);
    c.vitesse = Plus(c.vitesse, rattrape);
    const float part=std::min(-std::expm1(-dt/0.085f),dt*260.f/std::max(1.f,a));
    c.orientation = Entre(tourne, c.orientation, part);
    return c;
}

// Le chemin que les etats recus dessinent vraiment, en metres par seconde. Quand un etat se perd, le reseau devine la suite a la vitesse annoncee : la
// position saute en avant, puis revient. Ce n'est pas du chemin : trois positions de suite doivent etre d'accord, et la plus lente mesure l'emporte.
struct Trajet {
    static constexpr std::uint32_t kEntre = 150;
    V3 ou[2];                     // les deux dernieres positions gardees, la plus neuve d'abord
    std::uint32_t quand[2] = {};  // zero : pas encore
    float allure = 0;
    float Voir(const V3& la, std::uint32_t t, float auDebut) {
        const auto entre = [](const V3& a, const V3& b, std::uint32_t ms) { return Long(Moins(a, b)) * 1000.0f / static_cast<float>(ms); };
        if (!quand[0]) allure = auDebut;
        else if (t - quand[0] < kEntre) return allure;
        else {
            allure = entre(la, ou[0], t - quand[0]);
            if (quand[1]) allure = std::min({allure, entre(la, ou[1], t - quand[1]), entre(ou[0], ou[1], quand[0] - quand[1])});
        }
        ou[1] = ou[0], quand[1] = quand[0];
        ou[0] = la, quand[0] = t ? t : 1;
        return allure;
    }
};

// Aucune fonction du jeu ne dit l'angle du volant : il se deduit du virage (deux essieux a 2,7 m). 1 : a fond a gauche.
inline float Volant(float avance, float lacet) {
    if (std::fabs(avance) < 1.0f || !std::isfinite(lacet)) return 0;
    return std::clamp(std::atan(2.7f * lacet / avance) / (35.0f * kRad), -1.0f, 1.0f);
}
inline std::uint16_t EnMille(float sante) { return static_cast<std::uint16_t>(std::lround(std::clamp(std::isfinite(sante) ? sante : 0.0f, 0.0f, 1.0f) * 1000)); }

// Les angles que rend le jeu sont-ils en radians ou en degres ? Personne ne l'a lu : on compare avec son « devant ». Aucun des deux ne va, ou
// les deux : on ne sait pas encore, et l'orientation reste coupee ; seul le cap suit.
enum class Unite { kInconnue, kRadians, kDegres };
inline Unite Reconnaitre(const V3& angles, const V3& devant) {
    const auto va = [&](float k) { return Long(Moins(Devant(DesAngles(Fois(angles, k))), devant)) < 0.05f; };
    const bool r = va(1.0f), d = va(kRad);
    return r == d ? Unite::kInconnue : r ? Unite::kRadians : Unite::kDegres;
}

// ================================================================== ce qui touche au jeu
// Pas vu en jeu. Coupe, faute d'une fonction sure (table natives-lignes.tsv) : klaxon (aucune ne le fait sonner), sirene (rien ne l'allume, et la
// lire n'est que « inferred »), phares du conducteur (rien ne les lit : ils restent automatiques), vitesse de rotation (« inferred »).
using Ref = shvi_entity_ref;
struct Quatre { float x, y, z, w; };
inline bool Quelquun(const Ref& r) { return r.lo != 0 || r.hi != 0; }
inline bool Meme(const Ref& a, const Ref& b) { return a.lo == b.lo && a.hi == b.hi; }
template <class R = void, class... Args> inline R Jeu(std::string_view nom, Args... a) { return shvi::invoke<R>(shvi::sdk::EngineHash(nom), a...); }
inline std::uint64_t XY(const V3& v) { return shvi_f2u(v.x) | (shvi_f2u(v.y) << 32); }
inline V3 Trois(const Quatre& q) { return {q.x, q.y, q.z}; }
inline V3 Ou(const Ref& r) { return Trois(Jeu<Quatre>("GET_ENTITY_COORDS", r.lo, r.hi, false)); }
inline bool Vivant(const Ref& r) { return Quelquun(r) && Jeu<bool>("DOES_ENTITY_EXIST", r.lo, r.hi); }

inline constexpr const char* kBesoins[] = {
    "IS_MODEL_VALID", "IS_MODEL_A_VEHICLE",
    "GET_VEHICLE_PED_IS_USING", "GET_PED_IN_VEHICLE_SEAT", "GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS", "GET_ENTITY_MODEL", "GET_ENTITY_COORDS", "GET_ENTITY_FORWARD_VECTOR",
    "GET_ENTITY_ROTATION", "GET_ENTITY_HEADING", "GET_ENTITY_SPEED_VECTOR", "DOES_ENTITY_EXIST", "IS_ENTITY_DEAD", "SET_ENTITY_VELOCITY", "SET_ENTITY_COORDS_NO_OFFSET",
    "SET_ENTITY_ROTATION", "SET_ENTITY_HEADING", "SET_PED_INTO_VEHICLE", "TASK_LEAVE_ANY_VEHICLE", "SET_VEHICLE_ENGINE_ON", "SET_VEHICLE_STEER_BIAS",
    "GET_VEHICLE_ENGINE_HEALTH", "SET_VEHICLE_ENGINE_HEALTH", "GET_VEHICLE_BODY_HEALTH", "SET_VEHICLE_BODY_HEALTH", "SET_ENTITY_AS_MISSION_ENTITY",
    "DELETE_VEHICLE", "SET_VEHICLE_AS_NO_LONGER_NEEDED", "IS_PED_DEAD_OR_DYING", "CLEAR_PED_TASKS_IMMEDIATELY"};
inline constexpr int kToucheMonter = 'G';  // toujours disponible comme raccourci passager
inline constexpr std::uint32_t kActionMonter=0xCEFD9220u; // INPUT_ENTER, trainer_data.inc. INPUT_VEH_EXIT n'est jamais neutralise.
inline constexpr std::uint32_t kPorteMs=4500, kFinPorteMs=kPorteMs+350;

inline constexpr float kPorteeM = 300.0f, kTropLoinM = 450.0f;  // une copie nait a moins de 300 m de moi, et s'en va au-dela de 450
inline constexpr float kSouffleM = 15.0f;                       // l'explosion d'une voiture blesse jusque-la : plus pres de moi, elle s'en va sans exploser
inline constexpr float kLente = 60.0f, kRapide = 120.0f;        // m/s : la vitesse d'une copie, quand le jeu ne connait pas la sienne ; et au plus, toujours
inline constexpr int kMoteurBas = 300;                          // sur mille : plus bas, la copie pourrait prendre feu, puis sauter, d'elle-meme
inline constexpr float kSautM = 100.0f;                         // la voiture ou je suis assis saute plus loin que cela : je n'y vais pas, je descends
inline constexpr std::uint32_t kReponseMs = 1500, kRedemanderMs = 250, kAbandonMs = 20000, kOrphelineMs = 600000;
inline constexpr std::uint32_t kRasseoirMs = 1000, kPatienceMs = 10000, kSortieMs = 2000, kEvenementMs = 1500, kPresenterMs = 3000;
inline constexpr std::uint32_t kOublieeMs = 1500, kRepresenterMs = 20000, kRefuseMs = 10000;
inline constexpr int kEssais = 5;

// Durée en temps réel, indépendante des FPS. Deux poses distinctes au minimum.
// Un très grand écart persistant autorise une seule remise à distance, hors de la
// zone d'interaction. Les écarts plus faibles se résorbent toujours par la vitesse.
struct Poursuite {
    std::uint32_t precedent=0, loinDepuis=0, echantillon=0;
    bool attend=false;
    float Pas(std::uint32_t t) {
        const auto dt=precedent?t-precedent:25u;
        precedent=t;
        if (dt>250u) attend=false;
        return static_cast<float>(std::clamp(dt,4u,80u))*0.001f;
    }
    bool Confirme(bool loin, bool interdit, std::uint32_t t, std::uint32_t recu, std::uint32_t derniere) {
        if (!loin || interdit || t-recu>350u || (derniere && t-derniere<1500u)) { attend=false; return false; }
        if (!attend) { attend=true; loinDepuis=t; echantillon=recu; return false; }
        if (t-loinDepuis<220u || recu==echantillon) return false;
        // Le noyau peut extrapoler un seul paquet pendant 250 ms. Exiger une
        // progression au-dela de cette limite, meme au bouclage du compteur.
        if (ModeStable() && static_cast<std::int32_t>(recu-echantillon)<=250) return false;
        attend=false;
        return true;
    }
};
inline bool EmettrePose(std::uint32_t t,std::uint32_t dernier,bool conduit){
    // Le noyau cadence lui-même les poses à 25 ms. Ne pas sauter une image de
    // 39 ms alors que la suivante arrive 41 ms plus tard.
    return !dernier || t-dernier>=(conduit?24u:500u);
}
// Compare le mouvement physique réellement obtenu dans ce monde à la trajectoire
// validée. Une correction répétée n'est pas une preuve de contact en soi.
struct ProgressionRoute {
    V3 origine{}, axe{};
    float ecart=0;
    std::uint32_t debut=0, dernier=0, echantillon=0;
    bool suit=false;
    bool Observer(std::uint32_t t, std::uint32_t recu, const V3& ici, const V3& but, bool autorise) {
        const auto d=Moins(but,ici);
        const float n=Long(d);
        if (!autorise || !Fini(d) || n<1.6f || std::fabs(d.z)>2.7f || n>55.f) {
            suit=false;return false;
        }
        if (!suit || t-dernier>250u || Scalaire(d,axe)<n*0.55f) {
            suit=true;origine=ici;axe=Fois(d,1.f/n);ecart=n;
            debut=dernier=t;echantillon=recu;return false;
        }
        dernier=t;
        if(t-debut<380u || recu==echantillon)return false;
        const float avance=Scalaire(Moins(ici,origine),axe);
        // Une voiture qui vient déjà de rattraper une partie du retard
        // continue sans toucher à ses collisions.
        const bool bloque=avance<0.42f && n>ecart-0.42f;
        suit=false;
        return bloque;
    }
};
// Une voiture garée et vide que ce monde empêche d'atteindre sa place : un mur, ou une autre voiture. La pousser à chaque image
// l'abîme et secoue la physique pour rien. Trois secondes sans gagner de terrain : la laisser au repos, et réessayer dix
// secondes plus tard, ou dès que sa place change ou que quelqu'un s'en sert.
struct Stationnement {
    V3 place{};
    float meilleur=0;
    std::uint32_t debut=0, repos=0;
    bool suit=false, pause=false;
    // `garee` : vide, à l'arrêt chez l'ami, et pas encore à sa place ici.
    bool Pousser(std::uint32_t t,bool garee,const V3& but,float distance) {
        if(!garee || !Fini(but)) {*this={};return true;}
        if(!suit || Long(Moins(but,place))>1.f) {
            *this={};suit=true;place=but;meilleur=distance;debut=t;
            return true;
        }
        if(pause) {
            if(t-repos<10000u) return false;
            pause=false;meilleur=distance;debut=t;
            return true;
        }
        if(distance+.25f<meilleur) {meilleur=distance;debut=t;}
        if(t-debut<3000u) return true;
        pause=true;repos=t;
        return false;
    }
};
// Le jeu appelle le menu d'une à dix fois par image. Entre deux images la voiture n'a pas bougé : l'élan permis se compte depuis son
// dernier vrai mouvement. Compté d'un passage à l'autre, il tombait à presque rien pendant les trois secondes qui suivent chaque
// apparition, quand l'ami démarre.
struct Elan {
    V3 pos{}, vitesse{};
    std::uint32_t passage=0, depuis=0;
    float Voir(std::uint32_t t,const V3& ici,const V3& physique) {
        if(!passage || t-passage>250u) depuis=t-25u;
        else if(Long(Moins(ici,pos))>1e-4f || Long(Moins(physique,vitesse))>1e-4f) depuis=passage;
        passage=t?t:1;pos=ici;vitesse=physique;
        return static_cast<float>(std::min(t-depuis,50u))*0.001f;
    }
};
inline bool DansLePassage(const V3& ici,const V3& but,const V3& obstacle) {
    const auto d=Moins(but,ici), a=Moins(obstacle,ici);
    const auto n=Long(d);
    if (!Fini(d) || !Fini(a) || n<1.f || std::fabs(a.z)>1.65f || Long(a)>5.6f) return false;
    const auto projection=Scalaire(d,a)/n;
    if(projection<-.35f || projection>n+1.f) return false;
    // Si la destination est occupée, ne jamais réactiver une collision
    // en plein milieu du véhicule qui obstrue le passage.
    return Long(Moins(obstacle,but))>4.8f &&
        Long(Moins(a,Fois(d,projection/n)))<2.1f;
}
// Pilotage de la copie. Le conducteur distant fait foi pour le déplacement en
// plan, la suspension et la gravité restent sur le PC qui dessine la copie.
// L'écart entre deux niveaux de route ne doit jamais servir de tremplin.
struct LimitesRoute {
    unsigned verticale=0, rotation=0, frein=0, recopie=0;
};
inline V3 Plan(V3 v){v.z=0;return v;}
inline float LacetRoute(float vitesse) {
    return std::clamp(28.f/std::max(1.f,vitesse),0.78f,1.8f);
}
inline Consigne CibleRoute(const HnhVehicule& e,const V3& ici,const Quat& q,unsigned avance,float dt,LimitesRoute& compte){
    // Ne jamais corriger la hauteur avec une vitesse calculée sur la distance
    // en trois dimensions. Une route superposée doit rester un autre niveau.
    HnhVehicule guide=e;
    {
        guide.pos[2]=ici.z;guide.vitesse[2]=0;
        const float limite=LacetRoute(Long(Plan(De(e.vitesse))));
        guide.rotation[0]=guide.rotation[1]=0;
        guide.rotation[2]=std::fabs(e.rotation[2])>2.5f*limite ? 0.f : std::clamp(e.rotation[2],-limite,limite);
    }
    auto s=Suivre(ici,q,guide,avance,dt);
    {
        s.pos.z=e.pos[2];
        if(std::fabs(s.pos.z-ici.z)>.4f || std::fabs(e.vitesse[2])>1.f) ++compte.verticale;
    }
    return s;
}
struct GuidageRoute {
    float lacet=0;
    bool initialise=false;
    V3 derniere{};
    void Corriger(Consigne& s,const HnhVehicule& e,const V3& ici,const Quat& q,
                  const V3& physique,float plafond,float dt,unsigned age,bool fragile,LimitesRoute& compte,float elan=0.f) {
        const float pas=std::clamp(dt,0.004f,0.05f);
        const float pasElan=std::max(pas,std::clamp(elan,0.f,0.05f));  // depuis le dernier vrai mouvement de la voiture
        const auto cap=Devant(q);
        const auto cible=Devant(Norme({e.orientation[0],e.orientation[1],e.orientation[2],e.orientation[3]}));
        const auto v=Plan(De(e.vitesse));
        const float allure=Long(v);
        const auto lim=LacetRoute(allure);
        const bool aberrant=std::fabs(e.rotation[2])>2.5f*lim;
        const float tour=aberrant ? 0.f : std::clamp(e.rotation[2],-lim,lim);
        const float angle=std::atan2(cap.x*cible.y-cap.y*cible.x,cap.x*cible.x+cap.y*cible.y);
        const float correction=std::remainder(angle+tour*std::min(age,100u)*0.001f,6.283185307f);
        const float maxTour=fragile?std::min(lim,1.25f):lim;
        const float demande=correction*6.f+(allure>0.8f?tour:0.f);
        // Une seule rotation autour de la verticale, par le chemin court.
        // L'inclinaison reçue peut provenir d'un trottoir absent ici.
        const bool plat=Long(Plan(cap))>0.55f && Long(Plan(cible))>0.55f;
        const float voulu=plat && !aberrant ? std::clamp(demande,-maxTour,maxTour) : 0.f;
        if(!plat || std::fabs(e.rotation[2]-tour)>0.01f || std::fabs(voulu-demande)>0.01f)
            ++compte.rotation;
        lacet+=std::clamp(voulu-lacet,-12.f*pas,12.f*pas);
        lacet=std::clamp(lacet,-maxTour,maxTour);
        s.orientation=plat ? Avancer(q,{0,0,lacet},pas) : q;
        // Calculer une accélération horizontale bornée dans le temps. Une
        // position en retard ne justifie pas une nouvelle impulsion à chaque tour.
        auto base=Plan(physique);
        // Le véhicule source s'est arrêté mais sa copie roule encore à
        // grande vitesse. Dissiper son élan au lieu de dépasser la porte
        // puis de reculer pendant plusieurs secondes. Aucune accélération
        // supplémentaire ni inversion de direction par ce freinage.
        if(initialise && allure<.25f && Long(base)>6.f && Long(derniere)>4.f) {
            // En cas d'arrêt net au-delà de 72 km/h, ne pas ajouter en
            // inertie plusieurs mètres au retard déjà présent dans le réseau.
            const float amortissement=Long(base)>20.f?.018f:.045f;
            base=Fois(base,std::exp(-pasElan/amortissement));
            ++compte.frein;
        }
        auto demandeV=Borner(Plan(s.vitesse),plafond);
        if(allure>3.f){
            // Le déplacement transversal d'un seul paquet n'est pas un coup
            // de volant. Garder la vitesse longitudinale pour rattraper le retard.
            const V3 cote={-v.y/allure,v.x/allure,0};
            const float lateral=Scalaire(demandeV,cote);
            demandeV=Plus(demandeV,Fois(cote,std::clamp(lateral,-5.5f,5.5f)-lateral));
        }
        if(initialise && Long(Moins(base,derniere))>6.f) ++compte.recopie;
        const auto delta=Moins(demandeV,base);
        const float pasV=(fragile?42.f:68.f)*pasElan;
        if(Long(delta)>pasV) ++compte.frein;
        derniere=Borner(Plus(base,Borner(delta,pasV)),plafond);
        initialise=true;
        const float dz=s.pos.z-ici.z;
        float z=physique.z;
        // Une montée du sol, un saut légitime et une chute restent physiques.
        // Réduire uniquement une impulsion vers le haut qui s'écarte de la
        // trajectoire distante. Ne jamais annuler une chute.
        if(z>2.f && dz<-.65f && e.vitesse[2]<1.f) z=std::max(0.f,z-32.f*pas);
        s.vitesse={derniere.x,derniere.y,z};
    }
};

struct Copie {
    GuidageRoute route;
    Elan elan;
    Stationnement garee;
    V3 commande{};           // la derniere vitesse donnee, pour voir ce que le jeu en a garde
    bool dirigee=false;
    Poursuite suivi;
    ProgressionRoute progression;
    Ref obstacle{};
    std::uint32_t obstacleA=0, rechercheA=0, naissance=0;
    bool suspendue=false;
    std::uint32_t vueA=0, derniereVue=0, freinA=0, dernierePose=0;
    std::uint64_t vuModele=0;
    std::uint32_t ecartDepuis=0, dernierEcart=0;
    bool sortieProposee=false;
    // Deux observations d'une seule et même voiture, suffisamment espacées,
    // avant de demander au moteur de faire apparaître sa copie.
    bool Confirmer(std::uint32_t t, std::uint64_t modele, int qui, bool pret) {
        if(!pret || !vueA || vuModele!=modele || auteur!=qui || t-derniereVue>240u){
            vueA=pret ? t : 0;vuModele=modele;auteur=qui;
        }
        derniereVue=t;
        return pret && vueA && t-vueA>=320u;
    }
    int auteur=-1;
    std::uint32_t contactA=0;
    float direction=0;
    bool braque=false, vitesseImposee=false;
    bool faite = false, lancee = false, detruite = false;  // faite : creee par nous, a effacer en partant
    std::uint32_t envoi = 0, pose = 0, lu = 0, decrite = 0;  // decrite : la derniere fois qu'un autre joueur a dit ou elle est
    Quat q;
    V3 tourne, vitesse;
    std::uint64_t pour = 0;  // le modele annonce, quand cette copie en remplace une que ce jeu n'a pas ; 0 : c'est bien la sienne
    Trajet trajet;           // a quelle vitesse les etats recus la font vraiment aller
    std::uint32_t approcht = 0;
    float auPlus = 0;        // le plus que ce jeu lui connait ; 0 : pas encore demande
};
// Une creation, tenue pour que le jeu ne la jette pas. remplace : le modele annonce est refuse, une autre voiture nait a sa place.
struct Attente {
    std::uint64_t tache = 0, epingle = 0, modele = 0;
    std::uint32_t numero = 0, depuis = 0;
    bool remplace = false;
    bool illisible = false;
    std::uint32_t perteDepuis = 0;
};
// Le personnage d'un autre joueur, et le siege ou il doit etre ici.
struct Assise {
    Ref ped{};
    std::uint32_t numero = 0, quand = 0, sortiA = 0, evenementA = 0;  // son dernier evenement passe devant ses etats, qui ont du retard
    int siege = kAucunSiege, essais = 0;
    bool sort = false, monte = false, placeVue = false;
    Ref aQuitter{};
    std::uint32_t vueDansAutre=0, sortieDemandee=0;
    Ref derniereVoiture{}; // une copie rendue au jeu ne disparait pas immediatement
    std::uint32_t libereA=0, stableDepuis=0;
    int physique=kAucunSiege; // siège réellement visé, éventuellement différent du siège de mission
    std::uint32_t relireA=0;
    bool aVerifier=false;
    // Une ligne par transition, sans identité, numéro de siège ou position.
    std::array<std::uint32_t,9> traces{};
    void Trace(std::uint32_t t,unsigned i) {
        static constexpr const char* noms[]={"demande","accord","refus","entree","place","confirme","attente","bloque","sortie"};
        if(i>=traces.size() || (traces[i] && t-traces[i]<1000u)) return;
        traces[i]=t?t:1;
        Noter("hnh_siege1157 etape=%s",noms[i]);
    }
    void Confirmer(std::uint32_t t,int ici) {
        if(!placeVue || physique!=ici || aVerifier) Trace(t,5);
        placeVue=true;physique=ici;aVerifier=false;monte=false;essais=0;
    }
    bool Relire(std::uint32_t t) const {
        return !aVerifier || t-relireA>=120u;
    }
    bool Reessayer(std::uint32_t t) const {
        if(!essais) return true;
        const auto pause=essais<kEssais ? (essais<=2 ? 550u : kRasseoirMs) : kPatienceMs;
        return t-quand>=pause;
    }
};
struct Portiere {
    Ref ped{}, voiture{};
    std::uint32_t numero=0, depuis=0;
    int siege=kAucunSiege;
};
enum class Bouge { kNon, kSiDedans, kOui, kPassagerDirect };  // kSiDedans : je change de siege ; ressorti entre-temps, on ne me remet pas dedans
struct Memoire {
    Registre registre;
    std::array<Copie, HNH_VEHICULES + 1> copies{};
    std::array<Assise, HNH_JOUEURS> assises{};
    std::vector<HnhVehicule> recus;
    std::vector<Ref> autour;
    Ref demande{};                                  // la voiture pour laquelle j'attends la reponse de l'hote
    Ref souvenir{};                                 // la voiture ou j'etais quand la partie s'est coupee, et son numero
    std::uint32_t souvenirNumero = 0;
    std::uint32_t demandeNumero = 0, demandeA = 0, menage = 0, assisA = 0, creeA = 0, debut = 0, presenteeA = 0;
    int ratees = 0;
    std::uint64_t refuse = 0;                       // le dernier modele refuse, et quand : redemande dix secondes apres, jamais a chaque image
    std::uint32_t refuseA = 0;
    Attente creation;
    Bouge bouge = Bouge::kNon;                      // si l'hote accorde ma demande : faut-il m'y mettre, ou y suis-je deja
    std::array<Attente, 8> orphelines{};            // abandonnees en route : effacees des qu'elles arrivent. Elles survivent a la partie.
    const char* manque = nullptr;                   // la fonction que ce jeu n'a pas : aucune voiture n'est partagee
    Unite unite = Unite::kInconnue;
    int verifie = 0;                                // -1 : une fonction manque, tout est coupe
    bool touche = false, commence = false, collisionParPaire = false;
    bool toucheF=false, controleEntree=false, actionEntree=false, animationEntree=false;
    bool cibleEntree=false, arretEntree=false;
    Portiere entree;
    // Une intention explicite a bord est liee au personnage et a la voiture courants.
    // Elle survit au seul delai de sortie de l'ancien conducteur et au retour reseau.
    struct Intention { Ref ped{}, voiture{}; std::uint32_t depuis=0; bool passager=false; } changement;
    Ref placeConfirmee{};
    std::uint32_t sansSiegeDepuis=0;
    int siegeDemande = kAucunSiege;
    unsigned conflits=0, doublons=0, corrections=0;
    std::uint32_t traceSiege=0,traceObstacle=0;
    LimitesRoute limites{};
    unsigned blocages=0,degagements=0,attentes=0,posesAgees=0;
    unsigned contactsVehicules=0, rattrapages=0, retraitsOccupes=0, etatsRejetes=0, posesEnvoyees=0;
    // Les voitures conduites par les autres, vues d'ici, en millisecondes : a moins de trois metres de leur place, ou la vitesse donnee
    // perdue. Le pire ecart. Ni identite, ni position.
    struct Conduites { float total=0, pres=0, perdue=0, pire=0; unsigned renonce=0; } conduites{};
    std::uint32_t dernierContactLog=0;
    std::uint32_t releveA=0;
    Ref aReprendre{};
    int placeAttendue=kAucunSiege;
};
inline Memoire& M() { static Memoire m; return m; }

#if defined(_MSC_VER)
inline bool LireMemoire(void* vers, std::uint64_t ou, std::size_t n) {
    if (!ou) return false;
    __try { std::memcpy(vers, reinterpret_cast<const void*>(ou), n); return true; } __except (1) { return false; }
}
#else
inline bool LireMemoire(void*, std::uint64_t, std::size_t) { return false; }
#endif

inline Quat Orientation(const Ref& r) {
    Memoire& m = M();
    const V3 angles = Trois(Jeu<Quatre>("GET_ENTITY_ROTATION", r.lo, r.hi, 2));
    if (m.unite == Unite::kInconnue) m.unite = Reconnaitre(angles, Trois(Jeu<Quatre>("GET_ENTITY_FORWARD_VECTOR", r.lo, r.hi)));
    if (m.unite == Unite::kInconnue) return DesAngles({0, 0, Jeu<float>("GET_ENTITY_HEADING", r.lo, r.hi)});  // le cap, lui, est en radians
    return DesAngles(m.unite == Unite::kDegres ? Fois(angles, kRad) : angles);
}
inline void Orienter(const Ref& r, const Quat& q) {
    const V3 a = EnAngles(q);
    if (M().unite == Unite::kInconnue) return Jeu("SET_ENTITY_HEADING", r.lo, r.hi, a.z);
    const V3 b = M().unite == Unite::kDegres ? Fois(a, kDeg) : a;
    Jeu("SET_ENTITY_ROTATION", r.lo, r.hi, XY(b), b.z, 2, true);
}
inline void Lancer(const Ref& r, const V3& v) { Jeu("SET_ENTITY_VELOCITY", r.lo, r.hi, XY(v), v.z); }
inline int MonSiege(const Ref& ped, const Ref& veh, int passagers) {
    for (int s = kVolant; s < std::min(passagers, kSieges - 1); ++s) if (Meme(Jeu<Ref>("GET_PED_IN_VEHICLE_SEAT", veh.lo, veh.hi, s), ped)) return s;
    return kAucunSiege;
}

inline int Passagers(const Ref& v) { return std::clamp(Jeu<int>("GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS", v.lo, v.hi), 0, kSieges - 1); }
inline std::uint64_t Modele(const Ref& r) { return Jeu<std::uint64_t>("GET_ENTITY_MODEL", r.lo, r.hi); }
inline Ref SaVoiture(const Ref& ped) { return Vivant(ped) ? Jeu<Ref>("GET_VEHICLE_PED_IS_USING", ped.lo, ped.hi, false) : Ref{}; }
inline Ref SurSiege(const Ref& v, int siege) { return Jeu<Ref>("GET_PED_IN_VEHICLE_SEAT", v.lo, v.hi, siege); }
// L'existence seule ne suffit pas apres un choc, l'epave reste un objet du monde.
inline bool HabitacleValide(const Ref& v) {
    if (!Vivant(v) || Jeu<bool>("IS_ENTITY_DEAD",v.lo,v.hi)) return false;
    const auto moteur=Jeu<float>("GET_VEHICLE_ENGINE_HEALTH",v.lo,v.hi);
    const auto caisse=Jeu<float>("GET_VEHICLE_BODY_HEALTH",v.lo,v.hi);
    return std::isfinite(moteur) && std::isfinite(caisse) && moteur>0.05f && caisse>0.0f;
}
inline bool PeutMonter(const Ref& ped,const Ref& v) {
    if (!Vivant(ped) || Meme(ped,v) || Jeu<bool>("IS_PED_DEAD_OR_DYING",ped.lo,ped.hi,true) || !HabitacleValide(v)) return false;
    return !shvi::native_exists(std::string_view("IS_PED_JUMPING_OUT_OF_VEHICLE")) ||
        !Jeu<bool>("IS_PED_JUMPING_OUT_OF_VEHICLE",ped.lo,ped.hi);
}
inline bool Asseoir(const Ref& ped, const Ref& veh, int siege) {
    // Dernier controle apres une animation ou un changement d'occupation de la portiere.
    if (!PeutMonter(ped,veh) || siege<kVolant || siege>=Passagers(veh) || Quelquun(SurSiege(veh,siege))) return false;
    Jeu("SET_PED_INTO_VEHICLE", ped.lo, ped.hi, veh.lo, veh.hi, siege);
    return true;
}
inline bool Etranger(const Contexte& c, const Ref& la) {  // un personnage du jeu : ni moi, ni un des autres joueurs
    return Quelquun(la) && !Meme(la, c.moi) && std::none_of(std::begin(c.pantin), std::end(c.pantin), [&la](const Ref& p) { return Meme(p, la); });
}
// Seulement cette paire, cette image. Ni le sol, ni la circulation, ni les autres collisions ne changent.
inline void Ecarter(const Ref& ped,const Ref& v) {
    if (M().collisionParPaire && !Meme(ped,v) && Vivant(ped) && Vivant(v))
        Jeu("SET_ENTITY_NO_COLLISION_ENTITY", ped.lo,ped.hi,v.lo,v.hi,true);
}
inline bool APortee(const V3& a,const V3& b,float lim) {
    return Fini(a) && Fini(b) && Long(Moins(a,b))<=lim;
}
inline bool ProtegerPortieres(const Contexte& c,const Ref& v,const Fiche& f,const V3& pos) {
    if (!M().collisionParPaire || !Fini(pos)) return false;
    bool proche=false;
    for (std::uint32_t j=0;j<HNH_JOUEURS;++j) {
        const bool local=j==c.ma_place;
        if (!local && !(c.presents >> j & 1u)) continue;
        const Ref ped=local ? c.moi : c.pantin[j];
        if (!Quelquun(ped)) continue;
        const auto place=f.SiegeDe(static_cast<int>(j));
        if (place!=kAucunSiege && c.assis[j]==f.numero && c.temps_ms-f.accordeA>=1200) continue;
        // La copie qui marche vers la portiere peut encore etre plus loin que l'etat recu.
        if (!local && c.frais[j] && !APortee(De(c.etat[j].pos),pos,10.0f) && place==kAucunSiege) continue;
        if (!Vivant(ped) || !APortee(Ou(ped),pos,4.0f)) continue;
        Ecarter(ped,v);
        proche=true;
    }
    return proche;
}
inline std::uint32_t Lequel(const Contexte& c, const Ref& v) {  // le numero de cette voiture ; 0 : personne ne la partage
    for (std::uint32_t k = 1; k <= HNH_VEHICULES; ++k) if (Quelquun(c.vehicule[k]) && Meme(c.vehicule[k], v)) return k;
    return 0;
}
inline std::uint64_t Annonce(const Contexte& c, const Ref& v) {  // le modele de cette voiture pour les autres joueurs : le sien, sauf si elle en remplace un
    const std::uint32_t n = Lequel(c, v);
    return n && M().copies[n].pour ? M().copies[n].pour : Modele(v);
}

// Apres une coupure, l'hote montre encore ma voiture la ou elle etait. Tant que je suis dedans, elle garde ce numero : sinon les autres la
// verraient deux fois. 0 : rien a reprendre.
inline std::uint32_t Souvenir(const Contexte& c) {
    Memoire& m = M();
    if (m.souvenirNumero && !Meme(SaVoiture(c.moi), m.souvenir)) m.souvenirNumero = 0;
    return m.souvenirNumero;
}

// Faux : le reseau n'en prend plus pour l'instant, ou il refuse. On redemandera.
inline bool Poster(Contexte& c, const HnhEvenement& e) { return c.api->envoyer_evenement && c.api->envoyer_evenement(&e) >= 0; }
inline bool Redescendre(Contexte& c, std::uint32_t numero, int siege) {
    HnhEvenement e{};
    e.sorte = HNH_EV_DESCENDRE; e.de = c.ma_place; e.vers = 0xFFFFFFFFu; e.numero = numero; e.b = Ecrire({siege, static_cast<int>(c.ma_place), 0});
    if (Quelquun(c.moi)) Vers(e.pos, Ou(c.moi));
    return Poster(c, e);
}

// ------------------------------------------------------------------ les copies
// La creation, par la meme porte que le menu (trainer.hpp, SpawnVehicle) : la fonction de script du jeu, et sa tache epinglee. Une a la fois.
// 1 : voiture presente. 0 : en attente. -1 : refus ou lecture durablement impossible.
inline int Arrivee(Attente& a, Ref* faite, std::uint32_t t) {
    std::uint64_t mots[7] = {};
    if (!LireMemoire(mots, a.tache, sizeof(mots))) {
        // Une lecture manquee ne termine pas le travail du jeu. Garder la meme
        // epingle, y compris apres une sortie, pour eviter une seconde demande.
        if (!a.illisible) { a.illisible = true; a.perteDepuis = t; }
        return t - a.perteDepuis >= kAbandonMs ? -1 : 0;
    }
    a.illisible = false;
    *faite = {mots[5], mots[6]};
    if (Vivant(*faite)) return 1;
    return ((mots[2] >> 16) & 0xFF) == 5 ? -1 : 0;
}
inline void Lacher(Attente& a) {
    if (a.epingle) shvi::script_object_unpin(a.epingle);
    a = Attente{};
}
// Une référence peut encore être valide alors que la carrosserie est détruite
// ou que l'occupant en sort. Ne pas supprimer l'objet sous le joueur ou un tiers.
inline bool RetraitPrudent(const Ref& r){
    if (Jeu<bool>("IS_ENTITY_DEAD",r.lo,r.hi)) return true;
    const auto n=Passagers(r);
    for(int siege=kVolant;siege<n;++siege) if(Quelquun(SurSiege(r,siege))) return true;
    return false;
}
inline void Effacer(Ref r) {
    if (!Vivant(r)) return;
    const bool occupe=RetraitPrudent(r);
    if (ModeStable() || occupe) {
        if(occupe) ++M().retraitsOccupes;
        return Jeu("SET_VEHICLE_AS_NO_LONGER_NEEDED",reinterpret_cast<std::uint64_t>(&r));
    }
    if (!ModeStable()) Jeu("SET_ENTITY_AS_MISSION_ENTITY", r.lo, r.hi, true, true);
    Jeu("DELETE_VEHICLE", reinterpret_cast<std::uint64_t>(&r));
}
inline void Abandonner(std::uint32_t t) {  // plus personne n'attend cette voiture : elle sera effacee quand elle arrivera
    Memoire& m = M();
    if (!m.creation.epingle) return;
    for (Attente& o : m.orphelines)
        if (!o.epingle) {
            o = m.creation;
            o.depuis = t;
            m.creation = Attente{};
            return;
        }
    Lacher(m.creation);
}
// Vrai tant qu'il en reste une. A appeler aussi apres la partie, jusqu'a ce que ce soit faux.
inline bool finir(std::uint32_t t) {
    bool reste = false;
    for (Attente& o : M().orphelines) {
        if (!o.epingle) continue;
        Ref faite{};
        const int la = Arrivee(o, &faite, t);
        if (la > 0) Effacer(faite);
        if (la != 0 || t - o.depuis >= kOrphelineMs) Lacher(o);
        else reste = true;
    }
    return reste;
}
inline const std::vector<Ref>& Autour() {  // les voitures de mon monde
    std::vector<Ref>& l = M().autour;
    l.resize(512);
    l.resize(static_cast<std::size_t>(std::clamp(shvi::world_get_all(SHVI_ENTITY_VEHICLE, l.data(), static_cast<int>(l.size())), 0, static_cast<int>(l.size()))));
    return l;
}
// Le modele annonce est refuse : a sa place, celui de la voiture la plus proche de moi, que ce jeu montre deja. 0 : aucune en vue, rien ne nait.
inline std::uint64_t ModeleSur(const Contexte& c) {
    const V3 ici = Ou(c.moi);
    float loin = 0;
    std::uint64_t mieux = 0;
    for (const Ref& r : Autour()) {
        if (!Vivant(r)) continue;
        const float d = Long(Moins(Ou(r), ici));
        if (const std::uint64_t modele = Modele(r); (!mieux || d < loin) && Est("IS_MODEL_A_VEHICLE", modele)) { loin = d; mieux = modele; }
    }
    return mieux;
}
// Chacun a son monde : la voiture garee devant la maison y est deja, au meme endroit. La prendre, au lieu d'en faire naitre une seconde dedans.
// En présence d'un autre modèle, reporter la création si les carrosseries
// risquent de se superposer. La mesure est prise dans le repère du véhicule.
inline bool Carrosserie(const V3& pos, const V3& cap, const V3& autre) {
    const auto a=Moins(autre,pos);
    const float h=std::hypot(cap.x,cap.y);
    if (!Fini(a) || std::fabs(a.z)>=1.6f || !std::isfinite(h)) return false;
    if (h<0.1f) return Long(a)<2.5f;
    return std::fabs(a.x*cap.x+a.y*cap.y)<4.6f*h && std::fabs(a.y*cap.x-a.x*cap.y)<1.9f*h;
}
inline Ref DejaLa(const Contexte& c, std::uint64_t modele, const V3& pos, const V3& cap, bool& bloque) {
    float loin = kPareilM;
    Ref mieux{};
    for (const Ref& r : Autour()) {
        if (!Vivant(r)) continue;
        const auto autre=Ou(r);
        const float d = Long(Moins(autre, pos));
        if (!std::isfinite(d)) continue;
        if (d>=kPareilM) {
            if (d<5.4f && ModeStable() && Carrosserie(pos,cap,autre)) bloque=true;
            continue;
        }
        bloque=true; // meme une autre voiture, deja occupee ou detruite, empeche une apparition dans sa carrosserie
        if (d>=loin || Modele(r)!=modele || Lequel(c,r) || Jeu<bool>("IS_ENTITY_DEAD",r.lo,r.hi)) continue;
        const Ref conducteur=SurSiege(r,kVolant);
        if (Etranger(c,conducteur) || (ModeStable() && (Meme(SaVoiture(c.moi),r) || RetraitPrudent(r)))) continue;
        loin = d;
        mieux = r;
    }
    return mieux;
}
inline bool PoseRecente(std::uint32_t t, std::uint32_t recu) {
    const auto age=static_cast<std::int32_t>(t-recu);
    return age>=-120 && age<=550;
}
inline void Creer(Contexte& c, const HnhVehicule& e) {
    Memoire& m = M();
    if (ModeStable()) {
        const auto* f=m.registre.De(e.numero);
        const int qui=f ? f->Conducteur() : kPersonne;
        const bool ok=qui==kPersonne || (qui>=0 && qui<HNH_JOUEURS && (c.presents&(1u<<qui)) &&
            (qui==static_cast<int>(c.ma_place) || (c.frais[qui] && (c.etat[qui].drapeaux&HNH_VIVANT) &&
             PoseRecente(c.temps_ms,e.temps_ms) && PoseRecente(c.temps_ms,c.etat[qui].temps_ms) && Vivant(c.pantin[qui]))));
        // À l'arrivée, l'état véhicule peut précéder l'événement des sièges.
        // On attend aussi les premières données du propriétaire, même si la
        // liste fiable ne mentionne pas encore de conducteur.
        const bool origine=e.fait_foi==c.ma_place || (e.fait_foi<HNH_JOUEURS &&
            (c.presents&(1u<<e.fait_foi)) && c.frais[e.fait_foi]);
        if(!m.copies[e.numero].Confirmer(c.temps_ms,e.modele,qui,ok && origine) || c.temps_ms-m.debut<850u) return;
#ifdef HNH_ONLINE_PANTINS
        if(hnh_online::pantins::EnCreation(c.temps_ms))return;
#endif
    }
    if (m.creation.epingle || c.temps_ms - m.creeA < 500 || !e.modele || (e.modele == m.refuse && c.temps_ms - m.refuseA < kRefuseMs)) return;
    // Il faut pouvoir l'abandonner sans la perdre de vue. Plus de place : ce jeu ne finit plus rien, on ne lui demande plus rien.
    if (std::all_of(m.orphelines.begin(), m.orphelines.end(), [](const Attente& o) { return o.epingle != 0; })) return;
    m.creeA = c.temps_ms;
    bool bloque=false;
    std::uint64_t modele = e.modele;
    if (!Est("IS_MODEL_A_VEHICLE", modele)) {
        modele = ModeleSur(c);
        m.refuse = e.modele;
        m.refuseA = c.temps_ms;
        Noter("vehicules : numero %u, le modele 0x%llX n'est pas une voiture de ce jeu : %s", e.numero, static_cast<unsigned long long>(e.modele), modele ? "une autre la remplace" : "elle ne sera pas montree");
        if (!modele) return;
    }
    const auto cap=Devant(Norme({e.orientation[0], e.orientation[1], e.orientation[2], e.orientation[3]}));
    if (const Ref la = DejaLa(c, modele, De(e.pos),cap,bloque); Quelquun(la)) {
        ++m.doublons; ++c.doublons;
        Noter("hnh_veh1157 etape=reprise");
        c.vehicule[e.numero] = la;
        m.copies[e.numero] = Copie{};
        m.copies[e.numero].naissance=c.temps_ms;
        if (modele!=e.modele) m.copies[e.numero].pour=e.modele;
        return;
    }
    if (bloque) {
        if(!m.traceObstacle || c.temps_ms-m.traceObstacle>=2500u) {
            m.traceObstacle=c.temps_ms;
            Noter("hnh_veh1157 etape=encombre");
        }
        ++m.doublons; ++c.doublons; return;
    }
    const char* permis = std::getenv("SHVI_EXPERIMENTAL_VEHICLE");
    if (!permis || std::strcmp(permis, "1")) return;
    std::uint64_t a[13] = {};
    a[0] = modele;
    a[3] = 0xFFFFFFFFull << 32;
    a[4] = XY(De(e.pos));
    a[5] = shvi_f2u(e.pos[2]);
    a[6] = shvi_f2u(EnAngles(Norme({e.orientation[0], e.orientation[1], e.orientation[2], e.orientation[3]})).z);
    a[7] = 1ull << 16;
    a[8] = 1ull << 40;
    a[10] = shvi_f2u(-1.0f) << 32;
    std::uint64_t tache = 0, epingle = 0;
    Noter("hnh_veh1157 etape=demande");
    if (shvi::script_function_call(0x48391B87u, 0xFFFFFF01u, a, 13, &tache, 1) != SHVI_OK || !tache) return;
    if (shvi::script_object_pin(tache, &epingle) != SHVI_OK || !epingle) return;
    m.creation = {tache, epingle, e.modele, e.numero, c.temps_ms, modele != e.modele};
#ifdef HNH_ONLINE_PANTINS
    hnh_online::pantins::VoitureEnCreation(c.temps_ms);
#endif
}
inline void FinirCreation(Contexte& c) {
    Memoire& m = M();
    if (!m.creation.epingle) return;
#ifdef HNH_ONLINE_PANTINS
    if (ModeStable()) hnh_online::pantins::VoitureEnCreation(c.temps_ms);
#endif
    Ref faite{};
    const int la = Arrivee(m.creation, &faite, c.temps_ms);
    if (la == 0) {
        if (m.creation.illisible || c.temps_ms - m.creation.depuis < kAbandonMs) return;
        Noter("vehicules : numero %u, la voiture n'est pas arrivee en vingt secondes : redemandee", m.creation.numero);
        Abandonner(c.temps_ms);
        return;
    }
    const std::uint32_t n = m.creation.numero;
    if (la > 0) {
        if (!Vivant(faite) || Lequel(c,faite) || Meme(SaVoiture(c.moi),faite)) { Lacher(m.creation); return; }
        if (!ModeStable()) Jeu("SET_ENTITY_AS_MISSION_ENTITY", faite.lo, faite.hi, true, true);
        const Fiche* f = m.registre.De(n);
        if (f && f->modele == m.creation.modele && !Quelquun(c.vehicule[n]) &&
            (!ModeStable() || (!Jeu<bool>("IS_ENTITY_DEAD",faite.lo,faite.hi) &&
            (m.creation.remplace || Modele(faite)==m.creation.modele) &&
            (f->Conducteur()==kPersonne || (c.presents&(1u<<f->Conducteur())))))) {
            c.vehicule[n] = faite;
            m.copies[n] = Copie{};
            m.copies[n].faite = true;
            Noter("hnh_veh1157 etape=creee");
            m.copies[n].naissance=c.temps_ms;
            ProtegerPortieres(c,faite,*f,Ou(faite));
            if (m.creation.remplace) m.copies[n].pour = m.creation.modele;
        } else Effacer(faite);  // ce numero a deja sa voiture, ou en designe une autre
    }
    Lacher(m.creation);
}
inline void Rendre(Contexte& c, std::uint32_t numero) {  // cette copie ne sert plus ; la voiture d'origine, elle, reste au jeu
    Memoire& m = M();
    Ref r = c.vehicule[numero];
    if (m.copies[numero].faite && Vivant(r)) {
        const bool rendre=ModeStable() || Meme(SaVoiture(c.moi),r) || RetraitPrudent(r) ||
            (m.copies[numero].contactA && c.temps_ms-m.copies[numero].contactA<600u) ||
            Meme(m.entree.voiture,r) || Meme(m.demande,r);
        if (rendre && (Meme(SaVoiture(c.moi),r) || RetraitPrudent(r))) ++m.retraitsOccupes;
        if (Vivant(r)) Jeu(rendre ? "SET_VEHICLE_AS_NO_LONGER_NEEDED" : "DELETE_VEHICLE",reinterpret_cast<std::uint64_t>(&r));
    }
    c.vehicule[numero] = {};
    m.copies[numero] = Copie{};
}

// ------------------------------------------------------------------ demander un siege, et la reponse de l'hote
// La voiture de ma demande porte le numero que l'hote a dit : le mien, ou celui d'une voiture deja partagee, si c'est la meme.
inline void Lier(Contexte& c, const HnhEvenement& e) {
    Memoire& m = M();
    const Ref v = std::exchange(m.demande, Ref{});
    if (!Vivant(v) || Annonce(c, v) != e.a || Long(Moins(Ou(v), De(e.pos))) > kAutreM) return;
    const std::uint32_t avant = Lequel(c, v);
    if (avant == e.numero) return;
    const Copie copie = avant ? std::exchange(m.copies[avant], Copie{}) : Copie{};
    c.vehicule[avant] = {};  // [0] ne sert a rien
    Rendre(c, e.numero);     // ce numero servait a une autre de mes voitures
    c.vehicule[e.numero] = v;
    m.copies[e.numero].faite = copie.faite;
    m.copies[e.numero].pour = copie.pour;
}
// La place est d'abord accordee a tous. L'animation porte sur cette place precise,
// sans marche vers le centre, sans flag d'ejection et sans forcer une portiere occupee.
inline bool AnimerEntree(const Ref& ped,const Ref& v,int siege) {
    if (!M().animationEntree || siege<0 || !PeutMonter(ped,v) || siege>=Passagers(v) ||
        Quelquun(SurSiege(v,siege)) || !APortee(Ou(ped),Ou(v),6.5f)) return false;
    const auto vit=Trois(Jeu<Quatre>("GET_ENTITY_SPEED_VECTOR",v.lo,v.hi,false));
    if (!Fini(vit) || Long(vit)>2.0f) return false;
    Jeu("TASK_ENTER_VEHICLE",ped.lo,ped.hi,v.lo,v.hi,static_cast<int>(kPorteMs),siege,1.0f,0);
    return true;
}
inline void AnnulerPorte(const Ref& ped,const Ref& v) {
    // Ne jamais couper une autre action locale, ni la sortie d'un occupant.
    if (M().arretEntree && PeutMonter(ped,v) &&
        Meme(Jeu<Ref>("GET_VEHICLE_PED_IS_ENTERING",ped.lo,ped.hi,false),v) &&
        MonSiege(ped,v,Passagers(v))==kAucunSiege)
        Jeu("CLEAR_PED_TASKS",ped.lo,ped.hi,false,false);
}
// La fonction GET_VEHICLE_PED_IS_USING peut etre vide pendant que le joueur contourne le capot.
// Garder le bail jusqu'a sa vraie assise ou un abandon borne. Aucune teleportation sur expiration.
inline bool EnTrainDeMonter(Contexte& c,const Ref& enCours) {
    auto& m=M();
    auto& a=m.entree;
    if (!a.numero) return false;
    const auto* f=m.registre.De(a.numero);
    const int moi=static_cast<int>(c.ma_place);
    const bool valide=f && f->SiegeDe(moi)==a.siege && Meme(c.moi,a.ped) && Meme(c.vehicule[a.numero],a.voiture)
        && PeutMonter(c.moi,a.voiture) && a.siege>=0 && a.siege<Passagers(a.voiture);
    const Ref sur=valide ? SurSiege(a.voiture,a.siege) : Ref{};
    if (valide && Meme(sur,c.moi)) {
        m.assises[moi].Trace(c.temps_ms,5);
        m.placeConfirmee=a.voiture; a={}; return false;
    }
    if (valide && !Quelquun(sur) && c.temps_ms-a.depuis<kFinPorteMs && (!Quelquun(enCours) || Meme(enCours,a.voiture))
        && APortee(Ou(c.moi),Ou(a.voiture),7.f)) {
        Ecarter(c.moi,a.voiture);
        return true;
    }
    m.assises[moi].Trace(c.temps_ms,7);
    if (valide && Quelquun(sur)) { ++m.conflits; ++c.conflits; }
    if (Meme(c.moi,a.ped)) AnnulerPorte(a.ped,a.voiture);
    if (f && f->SiegeDe(moi)==a.siege && Redescendre(c,a.numero,a.siege)) m.registre.Descendre(moi,c.temps_ms);
    a={};
    m.demandeA=c.temps_ms;
    return true;
}
// Ce que l'hote a repondu, chez tout le monde ; chez lui, directement : le reseau ne lui rend pas ses propres messages.
inline void Repondu(Contexte& c, const HnhEvenement& e, const Mot& w) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    const bool moi = w.joueur == static_cast<int>(c.ma_place);
    // Ne jamais appliquer la reponse d'une ancienne tentative a une nouvelle voiture.
    if (moi && (!Vivant(m.demande) || t-m.demandeA>kReponseMs || Annonce(c,m.demande)!=e.a ||
        (m.siegeDemande!=w.siege && (m.siegeDemande==kVolant || w.siege==kVolant)) ||
        (m.demandeNumero!=e.numero && !APortee(Ou(m.demande),De(e.pos),kPareilM+1.f)))) return;
    if (w.joueur<0 || w.joueur>=static_cast<int>(HNH_JOUEURS)) return;
    m.assises[w.joueur].Trace(t,w.accorde?1:2);
    if (!w.accorde) {
        if (!moi) return;
        if (e.numero != m.demandeNumero) Lier(c, e);  // non, mais il a reconnu la voiture : elle est a nous deux
        m.demande = {};
        m.demandeA = t;  // MoiEtMaVoiture cherchera un siege libre, sans insister
        return;
    }
    if (moi) Lier(c, e);
    else if (const Ref v = c.vehicule[e.numero]; Vivant(v) && !Meme(SaVoiture(c.moi), v) && Annonce(c, v) != e.a)
        Rendre(c, e.numero);  // ce numero vient d'etre redonne a une autre voiture ; du meme modele, elle est remise en place
    m.registre.Accorder(w.joueur, e.numero, e.a, De(e.pos), w.siege, t);
    const Ref v = c.vehicule[e.numero];
    if (!moi) {
        m.assises[static_cast<std::size_t>(w.joueur)].evenementA = t;
        if (Vivant(v)) c.assis[w.joueur] = e.numero;
        return;
    }
    if (m.bouge!=Bouge::kNon && (!PeutMonter(c.moi,v) || w.siege<kVolant || w.siege>=Passagers(v))) {
        if (Redescendre(c,e.numero,w.siege)) m.registre.Descendre(w.joueur,t);
        m.aReprendre={};
        m.changement={};
        return;
    }
    if (m.bouge==Bouge::kPassagerDirect) {
        // Maj+G à pied, après confirmation du siège par l'hôte. N'interrompre
        // aucune animation et ne jamais choisir le volant comme repli.
        const auto* partage=m.registre.De(e.numero);
        const auto vit=Trois(Jeu<Quatre>("GET_ENTITY_SPEED_VECTOR",v.lo,v.hi,false));
        const int pilote=partage?partage->Conducteur():kPersonne;
        if (w.siege>=0 && pilote>=0 && pilote<HNH_JOUEURS && pilote!=w.joueur &&
            (c.presents&(1u<<pilote)) && c.frais[pilote] && Fini(vit) && Long(vit)<=0.5f &&
            !Quelquun(SaVoiture(c.moi)) && APortee(Ou(c.moi),Ou(v),3.2f) &&
            (!m.cibleEntree || !Quelquun(Jeu<Ref>("GET_VEHICLE_PED_IS_ENTERING",c.moi.lo,c.moi.hi,false))) &&
            !Quelquun(SurSiege(v,w.siege))) {
            Ecarter(c.moi,v);
            if(Asseoir(c.moi,v,w.siege)){
                m.assises[w.joueur].Trace(t,4);
                m.entree={c.moi,v,e.numero,t,w.siege};
                m.assisA=t;
                return;
            }
        }
        m.assises[w.joueur].Trace(t,7);
        if(Redescendre(c,e.numero,w.siege))m.registre.Descendre(w.joueur,t);
        return;
    }
    if (m.bouge != Bouge::kNon) {
        const Ref enCours=SaVoiture(c.moi);
        const bool aPied=m.bouge==Bouge::kOui && !Quelquun(enCours) && APortee(Ou(c.moi),Ou(v),6.5f);
        const Ref la=SurSiege(v,w.siege);
        if ((aPied || Meme(enCours,v)) && !Quelquun(la)) {
            Ecarter(c.moi,v);
            // Le demarrage de l'animation peut deja faire pointer enCours sur v avant toute assise.
            const bool entre=m.bouge==Bouge::kOui && (aPied || MonSiege(c.moi,v,Passagers(v))==kAucunSiege);
            if (entre && w.siege>=0 && m.animationEntree) {
                if (AnimerEntree(c.moi,v,w.siege)) {
                    m.assises[w.joueur].Trace(t,3);
                    m.entree={c.moi,v,e.numero,t,w.siege};
                }
                else if (Redescendre(c,e.numero,w.siege)) m.registre.Descendre(w.joueur,t);
            } else Asseoir(c.moi,v,w.siege);
        } else if (m.bouge==Bouge::kSiDedans && Meme(enCours,v) && Quelquun(la) && !Meme(la,c.moi) && !Etranger(c,la)) {
            m.aReprendre=v;
            m.placeAttendue=w.siege;
        } else if (!Meme(la,c.moi)) {
            // Une portiere occupee, un autre vehicule ou un joueur deja parti : rendre la place.
            if (Redescendre(c,e.numero,w.siege)) m.registre.Descendre(w.joueur,t);
        }
    }
    m.assisA = t;
}
// Chez l'hote : son jeu decide, et le dit a tous ; un refus ne va qu'a celui qui demandait.
inline void Juger(Contexte& c, const HnhEvenement& e, Mot w) {
    // Combien de sieges elle a, c'est la mienne qui le sait, si je l'ai : lui a pu en dire trop.
    if (const Ref v = c.vehicule[e.numero]; Vivant(v) && Modele(v) == e.a) w.passagers = std::min(w.passagers, Passagers(v));
    auto r = M().registre.Juger(w.joueur, e.numero, e.a, De(e.pos), w.siege, w.passagers);
    // Une demande peut viser un numero qui vient d'etre reunifie. Sur le PC hote, un
    // siege physique pris par le joueur local prime aussi pendant un retard d'enregistrement.
    const auto* connue=M().registre.De(r.numero);
    const Ref locale=c.vehicule[r.numero];
    const bool epave=connue && !connue->Ailleurs(e.a,De(e.pos)) && Vivant(locale) && !HabitacleValide(locale);
    if (epave) r.oui=false;
    if (r.oui) {
        const auto* f=M().registre.De(r.numero);
        const Ref v=c.vehicule[r.numero];
        if (f && !f->Ailleurs(e.a,De(e.pos)) && Vivant(v)) {
            const int places=Passagers(v);
            if (w.siege>=places) r.oui=false;
            else {
                const Ref la=SurSiege(v,w.siege);
                const Ref demandeur=w.joueur==static_cast<int>(c.ma_place) ? c.moi : c.pantin[w.joueur];
                if (Quelquun(la) && !Meme(la,demandeur) && (Meme(la,c.moi) || (w.siege>=0 && Etranger(c,la)))) r.oui=false;
            }
        }
    }
    // Deux passagers visent la meme portiere. Le second recoit une autre place libre de la meme voiture.
    if (!r.oui) { ++M().conflits; ++c.conflits; }
    if (!r.oui && !epave && w.siege>=0 && w.siege<w.passagers) {
        const auto* f=M().registre.De(r.numero);
        if (f && !f->Ailleurs(e.a,De(e.pos)) && f->SiegeDe(w.joueur)==kAucunSiege) {
            const Ref v=c.vehicule[r.numero];
            const int places=Vivant(v) ? std::min(Passagers(v),w.passagers) : w.passagers;
            for (int s=0;s<places;++s) if (f->Libre(s) && (!Vivant(v) || !Quelquun(SurSiege(v,s)))) {
                auto autre=M().registre.Juger(w.joueur,r.numero,e.a,De(e.pos),s,places);
                if (autre.oui) { w.siege=s; r=autre; break; }
            }
        }
    }
    HnhEvenement dit = e;
    w.reponse = true;
    w.accorde = r.oui;
    dit.de = 0;
    dit.vers = r.oui ? 0xFFFFFFFFu : static_cast<std::uint32_t>(w.joueur);
    dit.numero = r.numero;
    dit.b = Ecrire(w);
    if ((r.oui || w.joueur) && !Poster(c, dit)) return;  // pas parti : rien n'est accorde ici non plus, il redemandera
    Repondu(c, dit, w);
}
// Je veux ce siege. `numero` nul : personne ne partage encore cette voiture, elle prend un numero a moi, ou celui qu'elle avait.
inline void Demander(Contexte& c, const Ref& v, std::uint32_t numero, int siege, Bouge bouge) {
    Memoire& m = M();
    if (!numero) numero = Souvenir(c);
    m.souvenirNumero = 0;  // une seule fois : refuse, elle en prendra un neuf
    if (!numero) numero = m.registre.Nouveau(c.ma_place);
    m.demandeA = c.temps_ms;
    m.demande = {};
    if (!numero) return;
    const Mot w{siege, static_cast<int>(c.ma_place), Passagers(v)};
    HnhEvenement e{};
    e.sorte = HNH_EV_MONTER; e.de = c.ma_place; e.numero = numero; e.a = Annonce(c, v); e.b = Ecrire(w);  // vers : 0, l'hote
    Vers(e.pos, Ou(v));
    if (c.ma_place && !Poster(c, e)) { m.assises[c.ma_place].Trace(c.temps_ms,7);return; }
    m.assises[c.ma_place].Trace(c.temps_ms,0);
    m.demande = v;
    m.demandeNumero = numero;
    m.siegeDemande = siege;
    m.bouge = bouge;
    if (!c.ma_place) Juger(c, e, w);
}

inline void Dire(Contexte& c, const Fiche& f, const Ref& v) {  // je fais foi : ou il est, vingt-cinq fois par seconde ; gare, deux fois
    Copie& k = M().copies[f.numero];
    const bool conduit = f.Conducteur() == static_cast<int>(c.ma_place);
    if (k.auteur!=static_cast<int>(c.ma_place) || k.suspendue || k.dirigee!=conduit){
        k.suspendue=false;k.dirigee=conduit;k.freinA=0;k.obstacle={};k.progression={};
        k.route={};k.ecartDepuis=0;k.dernierePose=0;k.sortieProposee=false;
        k.auteur=static_cast<int>(c.ma_place); k.envoi=0; k.suivi={}; k.trajet={}; k.braque=false; k.vitesseImposee=false;
    }
    if (!f.modele || !EmettrePose(c.temps_ms,k.envoi,conduit)) return;
    const float dt = k.envoi ? static_cast<float>(c.temps_ms - k.envoi) / 1000.0f : 0.0f;
    const Quat q = Orientation(v);
    const V3 vit = Trois(Jeu<Quatre>("GET_ENTITY_SPEED_VECTOR", v.lo, v.hi, false));
    k.tourne = dt > 0 && dt < 0.5f ? Tourne(k.q, q, dt) : V3{};
    if (ModeStable()) {
        // Ne pas extrapoler une vrille ou un changement de référence durant le relais.
        const float borne=LacetRoute(Long(Plan(vit)));
        k.tourne={0,0,conduit ? std::clamp(k.tourne.z,-borne,borne) : 0.f};
    }
    const float avance = Scalaire(vit, Devant(q)), pousse = dt > 0 && dt < 0.5f ? (avance - Scalaire(k.vitesse, Devant(k.q))) / dt : 0.0f;
    HnhVehicule e{};
    e.temps_ms = c.temps_ms; e.numero = f.numero; e.modele = f.modele; e.fait_foi = c.ma_place;
    Vers(e.pos, Ou(v)); Vers(e.vitesse, vit); Vers(e.rotation, k.tourne);
    e.orientation[0] = q.x; e.orientation[1] = q.y; e.orientation[2] = q.z; e.orientation[3] = q.w;
    e.volant = Volant(avance, k.tourne.z);
    e.gaz = std::clamp(pousse / 5.0f, 0.0f, 1.0f);
    e.frein = std::clamp(-pousse / 8.0f, 0.0f, 1.0f);
    e.moteur = EnMille(Jeu<float>("GET_VEHICLE_ENGINE_HEALTH", v.lo, v.hi));
    e.caisse = EnMille(Jeu<float>("GET_VEHICLE_BODY_HEALTH", v.lo, v.hi));
    const bool mort = Jeu<bool>("IS_ENTITY_DEAD", v.lo, v.hi);
    e.drapeaux = (f.Conducteur() != kPersonne && !mort && e.moteur ? 1u : 0u) | (mort ? 16u : 0u);
    k.envoi = c.temps_ms ? c.temps_ms : 1;
    k.q = q;
    k.vitesse = vit;
    if (Fini(De(e.pos)) && Fini(vit) && c.api->envoyer_vehicule) { c.api->envoyer_vehicule(&e); if (conduit) ++M().posesEnvoyees; }
}
// Une copie est solide : lancee sur quelqu'un, elle le blesse pour de vrai, quoi que dise la case de l'hote. Elle ne va donc jamais plus vite que ce que
// ce jeu connait a cette voiture (un tiers de marge : un moteur ameliore, une descente), ni que le trajet que les etats recus dessinent.
inline float Plafond(Copie& k, const Ref& v, const V3& la, std::uint32_t t) {
    if (k.auPlus <= 0) {
        constexpr std::uint64_t n = shvi::sdk::EngineHash("GET_VEHICLE_ESTIMATED_MAX_SPEED");
        const float connue = shvi::native_exists(n) ? shvi::invoke<float>(n, v.lo, v.hi) : 0.0f;  // metres par seconde
        k.auPlus = std::isfinite(connue) && connue > 1.0f ? std::min(connue * 1.3f, kRapide) : kLente;
    }
    return std::min(k.auPlus, k.trajet.Voir(la, t, k.auPlus) * 1.5f + 5.0f);
}
// Contact valable uniquement pour cette image, seulement entre les deux
// voitures réellement occupées. Pas de changement de collision avec le monde.
inline bool ContactProche(const V3& a,const V3& b) { return APortee(a,b,8.f); }
inline void Contacts(Contexte& c) {
    auto& m=M();
    if (!m.collisionParPaire || !ModeStable()) return;
    Ref voitures[HNH_JOUEURS]{}; V3 position[HNH_JOUEURS]{};
    unsigned numeros[HNH_JOUEURS]{}, n=0;
    for (unsigned j=0;j<HNH_JOUEURS;++j) {
        if (j!=c.ma_place && (!(c.presents&(1u<<j)) || !c.frais[j])) continue;
        const auto* f=m.registre.OuEstAssis(static_cast<int>(j));
        if (!f || f->Conducteur()!=static_cast<int>(j) || !f->numero || f->numero>HNH_VEHICULES) continue;
        const Ref v=c.vehicule[f->numero];
        if (!Vivant(v) || Jeu<bool>("IS_ENTITY_DEAD",v.lo,v.hi)) continue;
        const Ref conducteur=j==c.ma_place ? c.moi : c.pantin[j];
        if (!Quelquun(conducteur) || !Meme(SurSiege(v,kVolant),conducteur)) continue;
        const auto ici=Ou(v);
        for(unsigned i=0;i<n;++i) {
            if(Meme(voitures[i],v) || !ContactProche(position[i],ici) || !Vivant(voitures[i])) continue;
            auto& a=m.copies[numeros[i]]; auto& b=m.copies[f->numero];
            if (!a.contactA || !b.contactA || c.temps_ms-a.contactA>=600 || c.temps_ms-b.contactA>=600) {
                ++m.contactsVehicules;
                if (!m.dernierContactLog || c.temps_ms-m.dernierContactLog>=1000) {
                    Noter("hnh_route contact_proche=1");
                    m.dernierContactLog=c.temps_ms;
                }
            }
            a.contactA=b.contactA=c.temps_ms;
            Jeu("SET_ENTITY_NO_COLLISION_ENTITY",voitures[i].lo,voitures[i].hi,v.lo,v.hi,true);
        }
        position[n]=ici; voitures[n]=v; numeros[n++]=f->numero;
    }
}
// Il arrive que le joueur distant roule sur une chaussée libre alors qu'une
// automobile vide est garée ici. Ne traiter que l'obstacle local, jamais le
// véhicule du joueur, le sol, une voiture occupée ou une voiture du salon.
inline void Degager(Contexte& c,Copie& k,const Ref& v,const V3& ici,const V3& but,bool permis,std::uint32_t recu) {
    auto& m=M();
    const auto t=c.temps_ms;
    const auto admissible=[&](const Ref& autre) {
        if(!Vivant(autre) || Meme(v,autre) || Lequel(c,autre) || Meme(SaVoiture(c.moi),autre) ||
           Meme(m.entree.voiture,autre) || Meme(m.demande,autre) || RetraitPrudent(autre))return false;
        const auto vit=Trois(Jeu<Quatre>("GET_ENTITY_SPEED_VECTOR",autre.lo,autre.hi,false));
        return Fini(vit) && Long(vit)<1.5f;
    };
    if(Quelquun(k.obstacle)){
        if(!permis || t-k.obstacleA>1250u || !Vivant(k.obstacle) ||
           !APortee(ici,Ou(k.obstacle),6.f) || !admissible(k.obstacle)) k.obstacle={};
        else { Ecarter(v,k.obstacle);return; }
    }
    if(!k.progression.Observer(t,recu,ici,but,permis) || (k.rechercheA && t-k.rechercheA<1200u)) return;
    k.rechercheA=t;
    ++m.blocages;
    for(const auto& r:Autour()) {
        if(Meme(r,v) || !Vivant(r) || !DansLePassage(ici,but,Ou(r)) || !admissible(r)) continue;
        k.obstacle=r;k.obstacleA=t;
        Ecarter(v,r);++m.degagements;
        break;
    }
}
inline void FaireSuivre(Contexte& c, HnhVehicule e, const Ref& v) {
    Copie& k = M().copies[e.numero];
    if (!Vivant(v)) return;
    if (ModeStable() && k.naissance && c.temps_ms-k.naissance<100u) return;
    const bool mort = Jeu<bool>("IS_ENTITY_DEAD", v.lo, v.hi);
    if (e.drapeaux & 16) {
        // Une destruction distante est un fait, pas une ordre d'exploser la voiture physique de ce PC.
        // On rend la copie sans endommager ses occupants ni le decor.
        return Rendre(c,e.numero);
    }
    if (mort || k.detruite) return;
    const auto* f=M().registre.De(e.numero);
    if (!f || !Croire(*f,e,c.temps_ms) || Meme(SurSiege(v,kVolant),c.moi)) return;
    const V3 ici=Ou(v);
    if (!Fini(ici)) return;
    const bool dedans=Meme(SaVoiture(c.moi),v);
    if (ModeStable()) {
        const int pilote=f->Conducteur();
        // Une ancienne pose ne donne pas le droit de continuer à accélérer.
        // Aucun appel de conduite sur un véhicule confié à un autre personnage local.
        const auto conducteur=SurSiege(v,kVolant);
        if(Etranger(c,conducteur))return;
        const bool inactif=pilote>=0 && (pilote>=HNH_JOUEURS || !(c.presents&(1u<<pilote)) ||
            !c.frais[pilote] || !PoseRecente(c.temps_ms,e.temps_ms));
        if(inactif) {
            if(!k.suspendue) {
                ++M().posesAgees;k.suspendue=true;k.freinA=c.temps_ms;
                k.suivi={};k.progression={};k.obstacle={}; k.trajet={};k.braque=false;k.route={};k.ecartDepuis=0;k.commande={};
            }
            if(k.faite && k.vitesseImposee && !dedans && c.temps_ms-k.freinA>=60u){
                k.freinA=c.temps_ms;
                const auto vitesse=Trois(Jeu<Quatre>("GET_ENTITY_SPEED_VECTOR",v.lo,v.hi,false));
                if(Fini(vitesse) && Long(vitesse)<200.f){
                    k.vitesseImposee=Long(vitesse)>0.25f;
                    Lancer(v,{k.vitesseImposee?vitesse.x*0.68f:0.f,k.vitesseImposee?vitesse.y*0.68f:0.f,vitesse.z});
                }
            }
            return;
        }
        k.suspendue=false;
    }
    const bool enCours=(Quelquun(M().demande) && Meme(M().demande,v) && c.temps_ms-M().demandeA<kReponseMs);
    const bool devant=!dedans && APortee(ici,Ou(c.moi),4.0f);
    if (devant || enCours || c.temps_ms-f->accordeA<850u) k.approcht=c.temps_ms;
    const bool contact=k.contactA && c.temps_ms-k.contactA<600;
    const bool proteger=contact || enCours || devant || (k.approcht && c.temps_ms-k.approcht<400u);
    if (k.auteur!=static_cast<int>(e.fait_foi)) {
        k.auteur=static_cast<int>(e.fait_foi);
        k.suivi={}; k.trajet={}; k.braque=false; k.envoi=0;k.obstacle={};k.progression={};
        k.route={};k.ecartDepuis=0;k.vitesseImposee=false;k.dirigee=false;k.garee={};k.commande={};
    }
    const float plafond=Plafond(k,v,De(e.pos),c.temps_ms);
    Vers(e.vitesse,Borner(De(e.vitesse),plafond));
    const auto q=Orientation(v);
    const auto age=static_cast<std::uint32_t>(std::max(0,static_cast<int>(c.temps_ms-e.temps_ms)));
    const float dt=k.suivi.Pas(c.temps_ms);
    // Le tampon réseau traite déjà les trous. Ne pas prolonger une pose
    // très retardée comme pendant un virage normal.
    const auto avance=age<=145u ? age : age<290u ? 290u-age : 0u;
    const bool stable=ModeStable();
    const auto reel=stable ? Trois(Jeu<Quatre>("GET_ENTITY_SPEED_VECTOR",v.lo,v.hi,false)) : V3{};
    if(stable && (!Fini(reel) || Long(reel)>200.f || !Fini(Devant(q)))) { ++M().etatsRejetes;return; }
    auto s=stable ? CibleRoute(e,ici,q,avance,dt,M().limites) : Suivre(ici,q,e,avance,dt);
    const auto ecart=Moins(s.pos,ici);
    const float distance=Long(stable ? Plan(ecart) : ecart), vitesse=Long(stable ? Plan(De(e.vitesse)) : De(e.vitesse));
    const float elan=k.elan.Voir(c.temps_ms,ici,reel);
    const bool pousser=!stable || k.garee.Pousser(c.temps_ms,s.geste!=Geste::kRien && f->Vide() && vitesse<0.15f && !dedans && !enCours && !contact,
                                                  s.pos,distance);
    if(stable && f->Conducteur()>=0 && !dedans) {
        auto& vues=M().conduites;
        const float duree=dt*1000.f, voulue=Long(Plan(k.commande));
        vues.total+=duree;
        if(distance<=3.f) vues.pres+=duree;
        // Un seul passage par image : le jeu a eu le temps d'avancer avec cette vitesse. Sinon la lecture ne prouve rien.
        if(dt>=0.015f && voulue>3.f && Long(Plan(reel))<voulue*0.5f) vues.perdue+=duree;
        vues.pire=std::max(vues.pire,distance);
    }
    k.commande={};
    const bool loin=s.geste==Geste::kReposer;
    const bool sensible=dedans || proteger || (loin && (APortee(ici,Ou(c.moi),12.f) || APortee(s.pos,Ou(c.moi),12.f)));
    const bool recaler=k.suivi.Confirme(loin,sensible,c.temps_ms,e.temps_ms,k.pose);
    // Ni déplacement instantané ni éjection. Si la voiture est durablement
    // perdue et immobile ici, autoriser une sortie ordinaire, une seule fois.
    if (ModeStable() && loin && dedans && distance>kSautM) {
        if (!k.ecartDepuis || c.temps_ms-k.dernierEcart>300u) {
            k.ecartDepuis=c.temps_ms;k.dernierePose=e.temps_ms;k.sortieProposee=false;
            ++M().attentes;
        }
        k.dernierEcart=c.temps_ms;
        if(!k.sortieProposee && c.temps_ms-k.ecartDepuis>=1100u && e.temps_ms!=k.dernierePose &&
           !enCours && !contact && !Meme(M().entree.voiture,v) && PeutMonter(c.moi,v)) {
            const auto vit=Trois(Jeu<Quatre>("GET_ENTITY_SPEED_VECTOR",v.lo,v.hi,false));
            if (Fini(vit) && Long(vit)<0.6f && Meme(SaVoiture(c.moi),v) && !Meme(SurSiege(v,kVolant),c.moi)) {
                k.sortieProposee=true;
                Jeu("TASK_LEAVE_ANY_VEHICLE",c.moi.lo,c.moi.hi,0,0);
            }
        }
        return;
    }
    k.ecartDepuis=0;
    if (loin && dedans && distance>kSautM) {
        if (c.temps_ms-k.pose<2000u) return;
        k.pose=c.temps_ms;
        if (!Jeu<bool>("IS_PED_DEAD_OR_DYING",c.moi.lo,c.moi.hi,true))
            Jeu("TASK_LEAVE_ANY_VEHICLE",c.moi.lo,c.moi.hi,0,0);
        return;
    }
    if (stable && M().collisionParPaire) {
        const int pilote=f->Conducteur();
        const bool enMain=pilote>=0 && pilote<HNH_JOUEURS && pilote!=static_cast<int>(c.ma_place) &&
            Vivant(c.pantin[pilote]) && Meme(SurSiege(v,kVolant),c.pantin[pilote]);
        Degager(c,k,v,ici,s.pos,!dedans && !enCours && !contact && !devant && enMain && age<330u,e.temps_ms);
    }
    if (recaler && (!stable || (!Quelquun(k.obstacle) && std::fabs(ecart.z)<1.4f &&
        !APortee(ici,Ou(c.moi),30.f) && !APortee(s.pos,Ou(c.moi),30.f)))) {
        // Une rotation brusque, une collision et une correction transitoire
        // ne passent jamais ici. Vérifier la destination avant toute écriture.
        bool libre=true;
        const int places=Passagers(v);
        for(int siege=kVolant;siege<places;++siege){
            const auto ped=SurSiege(v,siege);
            if (Quelquun(ped) && (Meme(ped,c.moi) || Etranger(c,ped))) { libre=false; break; }
        }
        for (const auto& autre:Autour()) {
            if (!Meme(autre,v) && Vivant(autre) && APortee(Ou(autre),s.pos,5.f)) {libre=false;break;}
        }
        if (libre && Vivant(v) && !Jeu<bool>("IS_ENTITY_DEAD",v.lo,v.hi) && !Meme(SaVoiture(c.moi),v)) {
            k.pose=c.temps_ms;
            ++M().corrections; ++c.corrections;
            Jeu("SET_ENTITY_COORDS_NO_OFFSET",v.lo,v.hi,XY(s.pos),s.pos.z,false,false,false,-1.0f);
            if (!Vivant(v) || Jeu<bool>("IS_ENTITY_DEAD",v.lo,v.hi)) return;
            k.route={};
            Lancer(v,stable ? V3{e.vitesse[0],e.vitesse[1],reel.z} : De(e.vitesse));
            k.vitesseImposee=vitesse>0.01f;
            s.geste=Geste::kRien;
        }
    }
    // Une commande de vitesse dure jusqu'à la suivante. Ne jamais laisser sur
    // un véhicule garé la vitesse utilisée pour corriger son dernier écart.
    const bool stopPorte=proteger && vitesse<0.25f && distance<0.4f;
    if (k.vitesseImposee && (stopPorte || !pousser || (s.geste==Geste::kRien && vitesse<0.15f))) {
        if(!pousser) ++M().conduites.renonce;
        Lancer(v,V3{0,0,stable ? reel.z : 0.f});
        k.vitesseImposee=false;k.route={};
    }
    if(s.geste!=Geste::kRien && pousser) {
        if (distance>3.f) ++M().rattrapages;
        if (proteger && vitesse<3.0f) {
            // Ralentir progressivement à l'approche du point d'arrêt. Le
            // plafond bas reste prioritaire si quelqu'un entre ou touche la voiture.
            const float approche=stable ? std::clamp(1.5f+1.5f*(distance-1.f),1.5f,3.5f) :
                                             (distance<3.f ? 1.5f : 3.5f);
            s.vitesse=Plus(De(e.vitesse),Borner(Fois(stable?Plan(ecart):ecart,3.0f),enCours || contact ? 1.5f : approche));
            s.orientation=Entre(q,s.orientation,0.4f);
        }
        if (!stopPorte) {
            if (contact || dedans || proteger)
                s.vitesse=Plus(De(e.vitesse),Borner(stable?Plan(Moins(s.vitesse,De(e.vitesse))):Moins(s.vitesse,De(e.vitesse)),contact ? 3.f : 8.f));
            // L'orientation d'abord, la vitesse ensuite. Dans le jeu, SET_ENTITY_ROTATION finit par remettre la voiture à la vitesse du
            // sol, donc à zéro sur une route (lu dans le programme : 0x3C25EB6, 0x2080950, 0x4E44170). Donnée avant, la vitesse était
            // perdue à chaque correction de cap : la copie restait sur place pendant que l'ami roulait.
            if (stable) {
                k.route.Corriger(s,e,ici,q,reel,plafond,dt,avance,proteger || dedans,M().limites,elan);
                if(!Fini(s.vitesse) || !Vivant(v) || Meme(SurSiege(v,kVolant),c.moi))return;
                // Le cap provient du guidage, sans second braquage natif et
                // sans correction artificielle du roulis ni du tangage.
                if (EcartDeg(q,s.orientation)>0.085f) Orienter(v,s.orientation);
                if (!Vivant(v)) return;
                Lancer(v,s.vitesse);
                k.commande=s.vitesse;
            } else {
                if (EcartDeg(q,s.orientation)>0.2f) Orienter(v,s.orientation);
                Lancer(v,Borner(s.vitesse,plafond));
            }
            k.vitesseImposee=true;
        }
    }
    const float direction=std::clamp(e.volant,-1.f,1.f);
    k.direction=k.braque ? k.direction+(direction-k.direction)*(-std::expm1(-dt/0.07f)) : direction;
    k.braque=true;
    if (!stable) Jeu("SET_VEHICLE_STEER_BIAS",v.lo,v.hi,k.direction);
    if (!Vivant(v)) return;
    if (((e.drapeaux & 1) != 0) != k.lancee) { k.lancee = !k.lancee; Jeu("SET_VEHICLE_ENGINE_ON", v.lo, v.hi, k.lancee, true, false); }
    // La vie d'une copie à bord d'un joueur n'est jamais réécrite à chaque
    // passage. Sa destruction reste un événement du serveur, traité plus haut.
    if (proteger || dedans || !k.faite || c.temps_ms - k.lu < 500 ||
        (ModeStable() && (!f->Vide() || k.suspendue))) return;
    k.lu = c.temps_ms;
    const int moteur = std::max<int>(e.moteur, kMoteurBas);
    if (std::abs(EnMille(Jeu<float>("GET_VEHICLE_ENGINE_HEALTH", v.lo, v.hi)) - moteur) > 20) Jeu("SET_VEHICLE_ENGINE_HEALTH", v.lo, v.hi, static_cast<float>(moteur) / 1000.0f);
    if (std::abs(EnMille(Jeu<float>("GET_VEHICLE_BODY_HEALTH", v.lo, v.hi)) - e.caisse) > 20) Jeu("SET_VEHICLE_BODY_HEALTH", v.lo, v.hi, static_cast<float>(e.caisse) / 1000.0f);
}

inline bool JeVise() {  // le jeu se sert aussi de G, pour lancer une grenade en visant
    return shvi::native_exists(shvi::sdk::EngineHash("IS_PLAYER_FREE_AIMING")) && shvi::native_exists(shvi::sdk::EngineHash("GET_PLAYER_INDEX")) &&
           Jeu<bool>("IS_PLAYER_FREE_AIMING", Jeu<int>("GET_PLAYER_INDEX"));
}
// Ne bloquer que l'action d'entree, a pied et pres d'une voiture dont un autre
// joueur tient le volant. Le jeu traite autrement le conducteur comme un passant
// a deloger. On interroge l'action avant de la neutraliser, aussi pour la manette.
inline std::uint32_t PorteProtegee(Contexte& c,const Ref& enCours,bool& demande) {
    auto& m=M();
    const bool f=!c.enfoncee || c.enfoncee('F');
    const bool frontF=c.enfoncee && f && !m.toucheF;
    m.toucheF=f;
    if (!c.enfoncee || !c.presents) return 0;
    // Si une action existe deja pour une autre voiture, elle ne nous appartient pas.
    // Ne jamais neutraliser durablement les commandes au voisinage d'une portiere.
    std::uint32_t cible=0;
    float loin=4.2f;
    const auto ici=Ou(c.moi);
    for (std::uint32_t k=1;k<=HNH_VEHICULES;++k) {
        const auto* fiche=m.registre.De(k);
        const Ref v=c.vehicule[k];
        if (!fiche || fiche->Conducteur()<0 || fiche->Conducteur()==static_cast<int>(c.ma_place) ||
            !Quelquun(v) || (Quelquun(enCours) && !Meme(enCours,v)) || !APortee(ici,fiche->pos,12.f) || !Vivant(v)) continue;
        const auto d=Long(Moins(Ou(v),ici));
        if (d<loin) { cible=k; loin=d; }
    }
    if (!cible) return 0;
    const Ref v=c.vehicule[cible];
    if ((Meme(enCours,v) && MonSiege(c.moi,v,Passagers(v))!=kAucunSiege) || !PeutMonter(c.moi,v) || JeVise()) return 0;
    const Ref vise=m.cibleEntree ? Jeu<Ref>("GET_VEHICLE_PED_IS_ENTERING",c.moi.lo,c.moi.hi,false) : Ref{};
    if (Quelquun(vise) && !Meme(vise,v)) return 0; // le jeu a explicitement choisi une autre voiture
    const bool action=m.actionEntree && Jeu<bool>("IS_CONTROL_JUST_PRESSED",0,kActionMonter);
    if (m.controleEntree) Jeu("DISABLE_CONTROL_ACTION",0,kActionMonter,false);
    const bool deja=Quelquun(m.demande) && c.temps_ms-m.demandeA<kReponseMs;
    const bool tente=Meme(vise,v) && !m.entree.numero;
    if (tente && m.arretEntree) AnnulerPorte(c.moi,v); // l'action native a demarre plus tot dans cette image
    demande=!deja && !m.entree.numero && (frontF || action || tente);
    return cible;
}
// Maj+G : parcourir les places passagers, jamais le volant. Le passager de
// mission conserve sa place. L'hote n'accorde qu'une demande a la fois.
inline int SuivantLibre(const Contexte& c,const Fiche& f,const Ref& v,int assis,int passagers) {
    const int conducteur=f.Conducteur();
    const bool mission=conducteur>=0 && (c.etat[conducteur].drapeaux & HNH_EN_MISSION);
    for (int i=1;i<=passagers;++i) {
        const int s=(assis+i)%passagers;
        if (s==assis || (s==0 && mission) || !f.Libre(s) || Quelquun(SurSiege(v,s))) continue;
        return s;
    }
    return kAucunSiege;
}
inline bool ChangerPlace(Contexte& c,const Fiche& f,const Ref& v,int assis,int passagers) {
    auto& m=M();
    auto& demande=m.changement;
    if (!Quelquun(demande.voiture)) return false;
    if (!PeutMonter(c.moi,v) || JeVise()) { demande={}; return false; }
    int s=kVolant;
    if (demande.passager) {
        // Pas de passage du conducteur a l'arriere en roulant.
        const auto vit=Trois(Jeu<Quatre>("GET_ENTITY_SPEED_VECTOR",v.lo,v.hi,false));
        if (!Fini(vit) || Long(vit)>0.5f) { demande={}; return false; }
        s=SuivantLibre(c,f,v,assis,passagers);
        if (s==kAucunSiege) { demande={}; return false; }
    } else {
        if (assis==kVolant || Etranger(c,SurSiege(v,kVolant))) { demande={}; return false; }
        // Un appui durant la sortie n'est pas perdu. Le siege et le registre
        // doivent etre libres, sinon le souhait expire sans expulser l'autre.
        if (f.Conducteur()!=kPersonne && f.Conducteur()!=static_cast<int>(c.ma_place)) return true;
        if (Quelquun(SurSiege(v,kVolant))) return true;
    }
    demande={};
    Demander(c,v,f.numero,s,Bouge::kSiDedans);
    return true;
}
inline void MoiEtMaVoiture(Contexte& c) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    const int moi = static_cast<int>(c.ma_place);
    // La fenetre du menu est ouverte, ou une autre est devant : la touche n'est pas pour nous. Tenue a cet instant, il faudra la relacher.
    const bool appuie = !c.enfoncee || c.enfoncee(kToucheMonter), touche = c.enfoncee && appuie && !m.touche;
    m.touche = appuie;
    if (t - m.debut < 1000) return;  // le temps d'apprendre les numeros deja pris
    const bool attend = t - m.demandeA < (Quelquun(m.demande) ? kReponseMs : kRedemanderMs);
    const Fiche* const inscrit = m.registre.OuEstAssis(moi);
    const Ref v = SaVoiture(c.moi);
    if (!c.enfoncee || !Meme(m.changement.voiture,v) || !Meme(m.changement.ped,c.moi) || t-m.changement.depuis>=1600u)
        m.changement={};
    if (touche && Vivant(v) && !m.entree.numero && !JeVise()) {
        const bool maj=c.enfoncee(0x10) || c.enfoncee(0xA0) || c.enfoncee(0xA1);
        m.changement={c.moi,v,t,maj};
    }
    bool passager=false;
    const auto protege=inscrit && !m.entree.numero ? 0u : PorteProtegee(c,v,passager);
    if (EnTrainDeMonter(c,v)) return;
    if (Quelquun(m.aReprendre)) {
        const int s=m.placeAttendue;
        const Ref w=m.aReprendre;
        m.aReprendre={};
        if (t-m.assisA<kReponseMs && Meme(v,w) && Vivant(v) && inscrit && inscrit->numero==Lequel(c,v) && inscrit->SiegeDe(moi)==s &&
                s>=kVolant && s<Passagers(v) && PeutMonter(c.moi,v)) {
            const Ref la=SurSiege(v,s);
            if (!Quelquun(la)) { Ecarter(c.moi,v); Asseoir(c.moi,v,s); }
            else if (!Meme(la,c.moi) && !Etranger(c,la)) m.aReprendre=v;
            return;
        }
    }
    const int passagers=(!passager && Vivant(v)) ? Passagers(v) : -1;
    const int assis=passagers>=0 ? MonSiege(c.moi,v,passagers) : kAucunSiege;
    if (assis!=kAucunSiege) {
        if(!Meme(m.placeConfirmee,v)) m.assises[moi].Trace(t,5);
        m.placeConfirmee=v;
        m.sansSiegeDepuis=0;
        if (attend) return;
        const std::uint32_t numero = Lequel(c, v);
        const Fiche* const f = m.registre.De(numero);
        const bool ici = inscrit && inscrit->numero == numero;
        // Passager, et aucun joueur ne conduit. Un personnage du jeu est au volant (taxi, mission), ou il n'y a personne et moi seul connais cette
        // voiture : seul mon jeu sait ou elle est. Pour les autres, c'est donc moi le conducteur, trois secondes au moins ; ici, je garde ma place.
        const int volant = f ? f->Conducteur() : kPersonne;
        const bool libre = assis != kVolant && (volant == kPersonne || volant == moi), conduit = libre && Etranger(c, SurSiege(v, kVolant));
        if (ici && ChangerPlace(c,*f,v,assis,passagers)) return;
        // L'hote m'y a assis, mais personne ne dit ou elle est : elle vient d'une partie d'avant, ou il est trop loin pour en avoir une copie.
        const bool oubliee = moi && ici && volant == kPersonne && t - f->accordeA >= kOublieeMs && t - m.copies[numero].decrite >= kOublieeMs &&
                             (!m.presenteeA || t - m.presenteeA >= kRepresenterMs);
        if (oubliee) m.presenteeA = t;
        const bool presente = numero ? oubliee || (volant == moi && t - f->accordeA < kPresenterMs) : !Souvenir(c);
        const int siege = libre && (conduit || presente) ? kVolant : assis;
        if (ici && inscrit->SiegeDe(moi) == siege) return;
        if (!PeutMonter(c.moi,v)) { m.changement={}; return; }
        const int autre = f ? f->Occupant(siege) : kPersonne;
        if (autre == kPersonne || autre == moi) return Demander(c, v, numero, siege, Bouge::kNon);
        // Ce siege est a un autre joueur (nous y sommes montes en meme temps) : le mien s'il m'en reste un, sinon un libre, sinon dehors.
        m.demandeA = t;
        if (ici) {
            const int s=inscrit->SiegeDe(moi);
            if (s>=kVolant && s<passagers && !Quelquun(SurSiege(v,s))) {
                Ecarter(c.moi,v);
                Asseoir(c.moi,v,s);
            }
            return;
        }
        for (int s = 0; s < std::min(passagers, kSieges - 1); ++s) if (f->Libre(s) && !Etranger(c, SurSiege(v, s))) return Demander(c, v, numero, s, Bouge::kSiDedans);
        return Jeu("TASK_LEAVE_ANY_VEHICLE", c.moi.lo, c.moi.hi, 0, 0);
    }
    if (attend) return;
    if (inscrit) {  // descendu, meme si le jeu annonce encore la voiture pendant l'animation
        if (!m.sansSiegeDepuis) m.sansSiegeDepuis=t ? t : 1;
        if (Quelquun(m.placeConfirmee) && Meme(m.placeConfirmee,c.vehicule[inscrit->numero])) {
            if (t-m.sansSiegeDepuis<120u) return; // une lecture manquante n'est pas une sortie
        } else if (t-m.assisA<kEvenementMs) return;
        m.placeConfirmee={}; m.changement={}; m.sansSiegeDepuis=0;
        m.demandeA = t;
        if (!Redescendre(c, inscrit->numero, inscrit->SiegeDe(moi)) && ++m.ratees < 8) return;
        m.ratees = 0;
        m.registre.Descendre(moi, t);
        m.assises[moi].Trace(t,8);
        return;
    }
    m.placeConfirmee={}; m.sansSiegeDepuis=0;
    if ((!touche && !passager) || JeVise() || (Quelquun(v) && !passager)) return;
    // a pied, la touche : la voiture partagee la plus proche, a moins de six metres, et le siege libre le plus proche de moi
    const V3 ici = Ou(c.moi);
    std::uint32_t pres = passager ? protege : 0u;
    float loin = 6.0f;
    if (!pres) for (std::uint32_t k = 1; k <= HNH_VEHICULES; ++k)
        if (m.registre.De(k) && Vivant(c.vehicule[k]))
            if (const float d = Long(Moins(Ou(c.vehicule[k]), ici)); d < loin) { loin = d; pres = k; }
    if (!pres) {m.assises[moi].Trace(t,6);return;}
    const Ref w = c.vehicule[pres];
    if (!PeutMonter(c.moi,w)) {m.assises[moi].Trace(t,7);return;}
    const Fiche& f = *m.registre.De(pres);
    const Quat q = Orientation(w);
    const V3 d = Moins(ici, Ou(w));
    const int places = Passagers(w), conducteur = f.Conducteur();
    const bool mission = conducteur >= 0 && (c.etat[conducteur].drapeaux & HNH_EN_MISSION);  // a cote de lui : la place de son compagnon de l'histoire
    for (const int depuis : {mission ? 1 : 0, 0}) {
        const int siege = SiegeProche(Scalaire(d, Droite(q)), Scalaire(d, Devant(q)), places, false, [&](int s) { return s >= depuis && f.Libre(s) && !Quelquun(SurSiege(w, s)); });
        if (siege != kAucunSiege) {
            const bool direct=ModeStable() && touche && c.enfoncee && !Quelquun(v) && conducteur>=0 && conducteur!=moi &&
                (c.enfoncee(0x10) || c.enfoncee(0xA0) || c.enfoncee(0xA1));
            if(direct) {
                const auto vit=Trois(Jeu<Quatre>("GET_ENTITY_SPEED_VECTOR",w.lo,w.hi,false));
                if (!Fini(vit) || Long(vit)>.5f || Long(d)>3.2f) {m.assises[moi].Trace(t,7);return;}
            }
            return Demander(c,w,pres,siege,direct?Bouge::kPassagerDirect:Bouge::kOui);
        }
    }
    m.assises[moi].Trace(t,7);
}
// Les autres, chacun sur le siège accordé. Une réservation n'est pas la preuve
// que le moteur a effectivement assis la copie. Confirmer et borner les reprises.
inline void AsseoirLesAutres(Contexte& c) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    for (std::uint32_t j = 0; j < HNH_JOUEURS; ++j) {
        const Fiche* const f = m.registre.OuEstAssis(static_cast<int>(j));
        const std::uint32_t n = f ? f->numero : 0;
        if (j == c.ma_place) { c.assis[j] = n; continue; }
        Assise& a = m.assises[j];
        const Ref ped = c.pantin[j], v = n ? c.vehicule[n] : Ref{};
        if (!Vivant(v)) {  // copie absente ou déjà rendue au jeu
            if (n) a.Trace(t,6);
            if (a.numero) {
                if(!n) a.Trace(t,8);
                a.placeVue=a.aVerifier=false;a.physique=kAucunSiege;
                // Un etat peut etre le premier a signaler la sortie apres une coupure.
                // N'envoyer qu'un ordre, jamais sur mon personnage ni sur un autre vehicule.
                const Ref avant=a.derniereVoiture;
                if (Meme(ped,a.ped) && !Meme(ped,c.moi) && !a.sort && PeutMonter(ped,avant)) {
                    if (a.monte) AnnulerPorte(ped,avant);
                    if (Meme(SaVoiture(ped),avant)) Jeu("TASK_LEAVE_ANY_VEHICLE",ped.lo,ped.hi,0,0);
                }
                a.numero=0; a.monte=false;
                a.sort=true; a.sortiA=t;
            }
            // il ouvre la portiere : tant qu'il est encore dedans, personne d'autre ne lui donne d'ordre
            if (a.sort) {
                if (!Meme(a.ped,ped) || !Vivant(a.derniereVoiture) || !Meme(SaVoiture(ped),a.derniereVoiture) ||
                    (c.frais[j] && !c.etat[j].vehicule && (c.etat[j].drapeaux & HNH_VIVANT) && Vivant(ped) &&
                     Jeu<bool>("IS_PED_DEAD_OR_DYING",ped.lo,ped.hi,true))) {
                    a.sort=false; a.derniereVoiture={};
                } else if (t-a.sortiA>=kSortieMs && !Meme(ped,c.moi) && PeutMonter(ped,a.derniereVoiture)) {
                    // Les ordres de marche restent suspendus tant que la copie est
                    // assise. Une sortie refusee par une portiere peut etre retentee.
                    Jeu("TASK_LEAVE_ANY_VEHICLE",ped.lo,ped.hi,0,0);
                    a.sortiA=t;
                }
            }
            if (!a.sort) c.assis[j] = 0;
            continue;
        }
        c.assis[j] = n;
        const int s = f->SiegeDe(static_cast<int>(j));
        // Une sortie et une nouvelle entree peuvent arriver au meme tour apres
        // une pause, meme a la meme place. La nouvelle attribution prime.
        if (a.sort || a.numero != n || a.siege != s || !Meme(a.ped, ped) || !Meme(a.derniereVoiture,v)) {
            if (a.monte && a.numero && Meme(a.ped,ped) && !Meme(ped,c.moi)) AnnulerPorte(ped,a.derniereVoiture);
            a.derniereVoiture=v;
            a.numero=n; a.siege=s; a.ped=ped; a.essais=0; a.sort=a.monte=a.placeVue=false; a.libereA=0;a.stableDepuis=t;
            a.physique=kAucunSiege;a.aVerifier=false;a.relireA=t;
            a.aQuitter={};a.vueDansAutre=a.sortieDemandee=0;
        }
        if (ModeStable()) {
            // Pas de placement sur la même image que la création, la sortie
            // de mission, un changement de siège ou le retour du conducteur.
            const auto& copie=m.copies[n];
            const bool present=(c.presents&(1u<<j)) && c.frais[j] && (c.etat[j].drapeaux&HNH_VIVANT);
            if(!present || !Vivant(ped) || Meme(ped,c.moi) || Meme(ped,v) ||
                    (copie.suspendue && f->foi!=static_cast<int>(c.ma_place))) {
                a.Trace(t,6);a.stableDepuis=t;
                continue;
            }
            if(t-a.stableDepuis<110u || (copie.naissance && t-copie.naissance<180u)) continue;
            const auto ancienne=SaVoiture(ped);
            if(Quelquun(ancienne) && !Meme(ancienne,v)) {
                // Après un changement direct de voiture, la copie peut encore
                // être assise dans la précédente. Attendre la fin de sa sortie.
                if(!Meme(a.aQuitter,ancienne)) {
                    a.aQuitter=ancienne;a.vueDansAutre=t;a.sortieDemandee=0;
                } else if(t-a.vueDansAutre>=180u && (!a.sortieDemandee || t-a.sortieDemandee>=kSortieMs) &&
                          PeutMonter(ped,ancienne) && Meme(SaVoiture(ped),ancienne) &&
                          (!m.cibleEntree || !Quelquun(Jeu<Ref>("GET_VEHICLE_PED_IS_ENTERING",ped.lo,ped.hi,false)))) {
                    a.sortieDemandee=t;
                    Jeu("TASK_LEAVE_ANY_VEHICLE",ped.lo,ped.hi,0,0);
                }
                continue;
            }
            if(Quelquun(a.aQuitter)) {
                a.aQuitter={};a.essais=0;a.stableDepuis=t;
                continue;
            }
        }
        if (a.monte) {
            if (Meme(ped,c.moi) || !PeutMonter(ped,v)) { a.monte=false; continue; }
            if (Vivant(ped) && s>=0 && s<Passagers(v) && Meme(SurSiege(v,s),ped)) {
                a.Confirmer(t,s);a.relireA=t;
                continue;
            }
            // Si la porte est déjà partie avec la voiture et que le jeu ne
            // joue plus l'entrée, ne pas laisser la copie au bord de la route
            // jusqu'à la fin des 4,85 s. Ne jamais couper une entrée en cours.
            const auto& pose=c.etat[j];
            const bool abandon=t-a.quand>=650u && c.frais[j] && pose.vehicule==n && pose.siege==s &&
                !(pose.drapeaux&(HNH_ENTRE|HNH_SORT)) && !Quelquun(SaVoiture(ped)) &&
                !APortee(Ou(ped),Ou(v),6.5f) && m.cibleEntree &&
                !Quelquun(Jeu<Ref>("GET_VEHICLE_PED_IS_ENTERING",ped.lo,ped.hi,false));
            if (!abandon && t-a.quand<kFinPorteMs && Vivant(ped) && s>=0 && s<Passagers(v) && !Quelquun(SurSiege(v,s))) {
                Ecarter(ped,v);
                continue;
            }
            AnnulerPorte(ped,v);
            a.monte=false;a.Trace(t,7);
        }
        if(!a.Relire(t) || (a.placeVue && t-a.relireA<160u) || !Vivant(ped) ||
           Meme(ped,c.moi) || Jeu<bool>("IS_ENTITY_DEAD",v.lo,v.hi)) continue;
        const int capacite=Passagers(v);
        const bool existe = s>=kVolant && s < capacite;
        const Ref ici = existe ? SurSiege(v, s) : Ref{};
        if (Meme(ici,ped)) { a.Confirmer(t,s);a.relireA=t;continue; }
        if ((!existe || Quelquun(ici)) && a.physique>=0 && a.physique!=s && a.physique<capacite &&
            f->Libre(a.physique) && Meme(SurSiege(v,a.physique),ped)) {
            a.Confirmer(t,a.physique);a.relireA=t;continue;
        }
        // Relecture avant tout nouvel ordre. Une perte ponctuelle du siège
        // n'autorise ni une répétition immédiate ni l'expulsion d'un occupant.
        if(a.aVerifier && t-a.relireA>=500u){a.aVerifier=false;a.Trace(t,7);}
        if(a.placeVue){a.placeVue=false;a.stableDepuis=t;a.essais=1;a.quand=t;continue;}
        if(!a.Reessayer(t))continue;
        if (Meme(ici,c.moi)) {a.Trace(t,7);continue;}  // le joueur local ne doit jamais etre pousse
        int la = s;
        if (!existe || Etranger(c, ici)) {  // chez moi seulement, un personnage de l'histoire est a cette place : il la garde, l'ami s'assied a cote
            if (Meme(SaVoiture(ped), v)) continue;
            const int places = Passagers(v);
            for (la = 0; la < places && (!f->Libre(la) || Quelquun(SurSiege(v, la))); ++la) {}
            if (la == places) la = kAucunSiege;  // plus une place : il reste dehors
        }
        if (!PeutMonter(ped,v)) continue;
        a.essais = a.essais < kEssais ? a.essais + 1 : 1;
        a.quand = t;
        if (la == kAucunSiege) {a.Trace(t,7);continue;}
        // Un occupant qui quitte le siege doit pouvoir finir sa sortie sans etre projete.
        Ecarter(ped,v);
        if (la==s && Quelquun(ici)) {
            // Le passager ne donne jamais l'ordre de sortir a l'occupant. Si deux
            // copies doivent echanger leur place apres une interruption, seule la
            // copie mal assise abandonne son ANCIEN siege reassigne par l'hote.
            if (Meme(SaVoiture(ped),v) && (!a.libereA || t-a.libereA>kSortieMs)) {
                const int avant=MonSiege(ped,v,Passagers(v));
                if (avant>=0 && avant!=s && f->Occupant(avant)!=kPersonne && f->Occupant(avant)!=static_cast<int>(j)) {
                    Jeu("TASK_LEAVE_ANY_VEHICLE",ped.lo,ped.hi,0,0);
                    a.libereA=t;
                }
            }
            continue;
        }
        if (la==s && la>=0 && a.essais==1 && !a.placeVue && !Quelquun(SaVoiture(ped)) &&
            t-a.evenementA<kEvenementMs && AnimerEntree(ped,v,la)) {
            a.monte=true;a.Trace(t,3);
            continue;
        }
        // Une correction de place a bord ne doit pas annuler le geste du passager.
        const Ref actuellement=SaVoiture(ped);
        if (ModeStable()) {
            // Une poignée peut changer entre le début et la fin d'une entrée.
            // Ne jamais interrompre le conducteur ou déplacer un passager entre
            // deux voitures pendant une animation encore contrôlée par le jeu.
            if ((Quelquun(actuellement) && !Meme(actuellement,v)) ||
                (m.cibleEntree && Quelquun(Jeu<Ref>("GET_VEHICLE_PED_IS_ENTERING",ped.lo,ped.hi,false)))) {
                ++m.attentes;
                continue;
            }
        } else if (!Quelquun(actuellement)) Jeu("CLEAR_PED_TASKS_IMMEDIATELY",ped.lo,ped.hi,false,false);
        if (!Vivant(ped) || !Vivant(v) || Quelquun(SurSiege(v,la))) continue;
#ifdef HNH_ONLINE_PANTINS
        if(ModeStable() && !Quelquun(actuellement)) hnh_online::pantins::FinDeMarche(c,j,ped);
#endif
        const bool tracer=!m.traceSiege || t-m.traceSiege>=1000u;
        if(tracer) { m.traceSiege=t; Noter("hnh_veh1157 etape=siege"); }
        if(Asseoir(ped, v, la)) {
            if(tracer) Noter("hnh_veh1157 etape=retour");
            a.aVerifier=true;a.relireA=t;a.physique=la;a.Trace(t,4);
        } else a.Trace(t,7);
    }
}

// Ce qu'une voiture de ce monde peut vraiment faire ; un etat qui dit autre chose est laisse. Le reseau verifie deja, plus large.
inline bool Plausible(const HnhVehicule& e) {
    const V3 p = De(e.pos), v = De(e.vitesse);
    float norme=0;
    for(float a:e.orientation)norme+=a*a;
    if (!std::isfinite(norme) || norme<0.25f || norme>2.25f || !std::isfinite(e.volant) ||
        !std::isfinite(e.gaz) || !std::isfinite(e.frein) || Long(De(e.rotation))>60.f) return false;
    return Fini(p) && Fini(v) && Fini(De(e.rotation)) && std::fabs(p.x) <= 30000.0f && std::fabs(p.y) <= 30000.0f && p.z >= -500.0f && p.z <= 5000.0f && Long(v) <= 200.0f;
}
inline const char* Manque() { return M().verifie < 0 ? M().manque : nullptr; }
inline bool Pret(Contexte& c) {
    Memoire& m = M();
    if (!c.api || !Quelquun(c.moi)) return false;
    if (!m.verifie) {
        m.verifie = 1;
        m.controleEntree=shvi::native_exists(std::string_view("DISABLE_CONTROL_ACTION"));
        m.actionEntree=shvi::native_exists(std::string_view("IS_CONTROL_JUST_PRESSED"));
        m.cibleEntree=shvi::native_exists(std::string_view("GET_VEHICLE_PED_IS_ENTERING"));
        m.arretEntree=m.cibleEntree && shvi::native_exists(std::string_view("CLEAR_PED_TASKS"));
        m.animationEntree=shvi::native_exists(std::string_view("TASK_ENTER_VEHICLE"));
        m.collisionParPaire=shvi::native_exists(shvi::sdk::EngineHash("SET_ENTITY_NO_COLLISION_ENTITY"));
        for (const char* n : kBesoins)
            if (!shvi::native_exists(std::string_view(n))) {
                Noter("vehicules : la fonction %s manque a ce jeu, aucune voiture ne sera partagee", n);
                m.verifie = -1;
                m.manque = n;
            }
    }
    return m.verifie > 0;
}

inline void tour(Contexte& c) {
    for (const Attente& o : M().orphelines) if (o.epingle) { finir(c.temps_ms); break; }
    if (!Pret(c)) return;
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (!m.commence) {
        m.commence = true; m.debut = m.releveA = t;
        Noter("hnh_veh1157 etape=depart");
    }
    if (t-m.releveA>=10000u) {
        if (m.conflits || m.doublons || m.corrections)
            Noter("vehicules : conflits=%u doublons=%u corrections=%u",m.conflits,m.doublons,m.corrections);
        if (m.contactsVehicules || m.rattrapages || m.retraitsOccupes || m.etatsRejetes || m.posesEnvoyees)
            Noter("hnh_route contacts=%u rattrapages=%u retraits=%u refus=%u poses=%u",m.contactsVehicules,m.rattrapages,m.retraitsOccupes,m.etatsRejetes,m.posesEnvoyees);
        if (m.blocages || m.degagements || m.attentes || m.posesAgees)
            Noter("hnh_conduite blocages=%u degagements=%u attentes=%u poses_agees=%u",m.blocages,m.degagements,m.attentes,m.posesAgees);
        if(m.limites.verticale || m.limites.rotation || m.limites.frein || m.limites.recopie)
            Noter("hnh_physique1157 verticale=%u rotation=%u frein=%u recopie=%u",m.limites.verticale,m.limites.rotation,m.limites.frein,m.limites.recopie);
        if(m.conduites.total>=1.f || m.conduites.renonce)
            Noter("hnh_voiture1159 conduite_ms=%u pres_ms=%u perdue_ms=%u pire_dm=%u renonce=%u",
                  static_cast<unsigned>(m.conduites.total),static_cast<unsigned>(m.conduites.pres),static_cast<unsigned>(m.conduites.perdue),
                  static_cast<unsigned>(std::min(m.conduites.pire,9999.f)*10.f),m.conduites.renonce);
        m.conduites={};
        m.limites={};
        m.blocages=m.degagements=m.attentes=m.posesAgees=0;
        m.contactsVehicules=m.rattrapages=m.retraitsOccupes=m.etatsRejetes=m.posesEnvoyees=0;
        m.conflits=m.doublons=m.corrections=0;
        m.releveA=t;
    }
    // Les sieges des autres : leurs evenements d'abord, puis leurs etats, ou le noyau les a ecrits. Un arrivant n'a que les etats.
    for (std::uint32_t j = 0; j < HNH_JOUEURS; ++j) {
        const int k = static_cast<int>(j);
        if (j == c.ma_place) continue;
        if (!(c.presents >> j & 1u)) { m.registre.Descendre(k, t); continue; }
        if (!c.frais[j] || t - m.assises[j].evenementA < kEvenementMs) continue;
        const HnhEtat& e = c.etat[j];
        const Fiche* f = m.registre.OuEstAssis(k);
        if (!e.vehicule) {
            if (f && !(m.assises[j].monte && t-m.assises[j].quand<kFinPorteMs)) m.registre.Descendre(k,t);
        } else if (!f || f->numero!=e.vehicule || f->SiegeDe(k)!=e.siege) {
            // Un etat interpole anterieur a l'accord ne peut pas retirer sa place a un autre joueur.
            const auto* cible=m.registre.De(e.vehicule);
            if (!cible || cible->Libre(e.siege) || cible->Occupant(e.siege)==k) m.registre.Asseoir(k,e.vehicule,e.siege,t);
        }
    }
    for (std::uint32_t k = 1; k <= HNH_VEHICULES; ++k) if (Quelquun(c.vehicule[k]) && !Vivant(c.vehicule[k])) { c.vehicule[k] = {}; m.copies[k] = Copie{}; }
    FinirCreation(c);
    Contacts(c);
    // Pendant la montee, eviter les contacts entre les pantins repliques et les portieres, meme sur le PC conducteur.
    if (m.collisionParPaire) for (std::uint32_t k=1;k<=HNH_VEHICULES;++k) {
        const auto* f=m.registre.De(k);
        if (!f || (f->Vide() && t-f->accordeA>=1200) || !Quelquun(c.vehicule[k])) continue;
        if (ProtegerPortieres(c,c.vehicule[k],*f,f->pos)) m.copies[k].approcht=t;
    }
    const V3 ici = Ou(c.moi);
    m.recus.resize(HNH_VEHICULES);
    const int n = c.api->lire_vehicules ? std::clamp(c.api->lire_vehicules(m.recus.data(), HNH_VEHICULES), 0, static_cast<int>(HNH_VEHICULES)) : 0;
    for (int i = 0; i < n; ++i) {
        const HnhVehicule& e = m.recus[static_cast<std::size_t>(i)];
        if (!e.numero || e.numero > HNH_VEHICULES || e.fait_foi >= HNH_JOUEURS || !Plausible(e)) {++m.etatsRejetes;continue;}
        const Fiche* f = m.registre.De(e.numero);
        const bool mienne = e.fait_foi == c.ma_place, conduis = f && f->Conducteur() == static_cast<int>(c.ma_place);
        if (f && f->Conducteur()!=kPersonne && !Croire(*f,e,t)) continue;
        if (conduis || (mienne && Quelquun(c.vehicule[e.numero]))) continue;  // la mienne : c'est moi qui la decris, rien a deplacer
        if (!mienne) m.copies[e.numero].decrite = t;
        if (f && t - f->accordeA < kPassageMs && f->Ailleurs(e.modele, De(e.pos))) continue;  // un etat d'avant : ce numero vient d'etre redonne
        if (m.registre.Connaitre(e.numero, e.modele, De(e.pos)) && Quelquun(c.vehicule[e.numero])) Rendre(c, e.numero);
        f = m.registre.De(e.numero);
        if (!f) continue;
        if (Quelquun(c.vehicule[e.numero])) {
            // Je viens d'en prendre le volant, et l'hote ne l'a pas encore dit : rien ne la tire sous moi.
            const bool sousMoi = Meme(SurSiege(c.vehicule[e.numero], kVolant), c.moi);
            if (!sousMoi && f->foi != static_cast<int>(c.ma_place) && Croire(*f, e, t)) FaireSuivre(c, e, c.vehicule[e.numero]);
        } else if (Long(Moins(f->pos, ici)) < kPorteeM && !(e.drapeaux & 16) && e.numero != Souvenir(c)) Creer(c, e);  // l'hote aussi : il en repond, et il ne l'a plus
    }
    MoiEtMaVoiture(c);
    for (std::uint32_t k = 1; k <= HNH_VEHICULES; ++k) {
        Fiche* f = m.registre.De(k);
        if (!f || f->foi != static_cast<int>(c.ma_place) || !Quelquun(c.vehicule[k])) continue;
        f->pos = Ou(c.vehicule[k]);
        Dire(c, *f, c.vehicule[k]);
    }
    AsseoirLesAutres(c);
    if (t - m.menage < 1000) return;
    m.menage = t;
    for (std::uint32_t k = 1; k <= HNH_VEHICULES; ++k)  // trop loin de moi : la copie s'en va, elle reviendra avec les etats
        if (m.copies[k].faite && Quelquun(c.vehicule[k]) && Long(Moins(Ou(c.vehicule[k]), ici)) > kTropLoinM && !Meme(SaVoiture(c.moi), c.vehicule[k])) Rendre(c, k);
}

inline void evenement(Contexte& c, const HnhEvenement& e) {
    if (!Pret(c) || e.de >= HNH_JOUEURS) return;
    Memoire& m = M();
    const bool moi = e.de == c.ma_place;
    const std::uint32_t t = c.temps_ms;
    if (e.sorte == HNH_EV_MONTER) {
        Mot w;
        if (!e.numero || e.numero > HNH_VEHICULES || !Lire(e.b, w) || w.siege==kAucunSiege || !e.a || !Fini(De(e.pos))) return;
        if (w.reponse) { if (e.de == 0 && c.ma_place) Repondu(c, e, w); }            // seul l'hote repond
        else if (!c.ma_place && w.joueur == static_cast<int>(e.de)) Juger(c, e, w);  // et personne ne demande pour un autre
    } else if (e.sorte == HNH_EV_DESCENDRE || e.sorte == HNH_EV_DEPART) {
        if (moi) return;
        if (e.sorte==HNH_EV_DESCENDRE) {
            const auto* f=m.registre.OuEstAssis(static_cast<int>(e.de));
            Mot w;
            if (f && (f->numero!=e.numero || (Lire(e.b,w) && w.siege!=kAucunSiege && f->SiegeDe(static_cast<int>(e.de))!=w.siege))) return;
            if (m.assises[e.de].monte && f) AnnulerPorte(c.pantin[e.de],c.vehicule[f->numero]);
        }
        m.registre.Descendre(static_cast<int>(e.de), t);
        m.assises[e.de].evenementA = t;
        const Ref p = c.pantin[e.de];
        if (e.sorte==HNH_EV_DESCENDRE && e.numero && e.numero<=HNH_VEHICULES && !Meme(p,c.moi)) {
            auto& a=m.assises[e.de];
            const Ref v=c.vehicule[e.numero];
            if (!a.sort && PeutMonter(p,v) && Meme(SaVoiture(p),v)) {
                Jeu("TASK_LEAVE_ANY_VEHICLE",p.lo,p.hi,0,0);
                a.sort=true; a.sortiA=t;
            }
        }
    } else if (e.sorte == HNH_EV_ARRIVEE && !moi) m.assises[e.de] = Assise{};  // ses etats diront ou il est
}

inline void tout_retirer(Contexte& c) {
    Memoire& m = M();
    Ref souvenir = m.souvenir;
    std::uint32_t numero = m.souvenirNumero;
    if (m.verifie > 0 && shvi::api()) {
        const Ref v = SaVoiture(c.moi);
        const int moi = static_cast<int>(c.ma_place);
        if (const std::uint32_t n = Quelquun(v) ? Lequel(c, v) : 0) { souvenir = v; numero = n; }
        // Une autre sauvegarde s'est chargee : je n'y suis plus, et les autres me croient encore au volant.
        else if (const Fiche* const f = m.registre.OuEstAssis(moi); f && c.api && c.presents) Redescendre(c, f->numero, f->SiegeDe(moi));
        Abandonner(c.temps_ms);
        for (std::uint32_t k = 1; k <= HNH_VEHICULES; ++k) Rendre(c, k);
    }
    for (Ref& r : c.vehicule) r = {};
    for (std::uint32_t& a : c.assis) a = 0;
    const auto orphelines = m.orphelines;
    m = Memoire{};
    m.orphelines = orphelines;
    m.souvenir = souvenir;
    m.souvenirNumero = numero;
}

}  // namespace hnh_online::vehicules
