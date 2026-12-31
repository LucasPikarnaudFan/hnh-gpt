// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : les vehicules partages. Un vehicule devient partage quand un joueur y monte : il demande le siege a l'hote (evenement MONTER),
// en proposant un numero a lui ; le jeu de l'hote accorde ou refuse, et le dit a tous. Celui qui conduit dit ou est le vehicule, les autres font
// suivre leur copie. Personne au volant : l'hote le dit. En deux moities : ce qui decide, sans aucune fonction du jeu (essaye par
// tests/hnh_online_vehicules_tests.hpp), puis ce qui touche au jeu (essaye a quatre par tests/hnh_online_quatre_tests.hpp).
#pragma once
#include "hnh_online_contexte.hpp"
#if __has_include("hnh_online_tables.hpp")
#include "hnh_online_tables.hpp"  // celui de « monde » : les voitures que le jeu n'a pas finies, les personnages qu'il a simplifies
#define HNH_ONLINE_TABLES 1
#endif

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

// La foule partagee (hnh_online_monde.hpp, inclus tout en bas) : une de ses copies qu'un joueur prend n'est plus a elle.
namespace hnh_online::monde {
inline bool EstUneCopie(const shvi_entity_ref& r);
inline void Prendre(Contexte& c, const shvi_entity_ref& r);
inline bool Volee(const shvi_entity_ref& r);                       // celle-ci, un joueur vient de la prendre : c'est sur, il l'a dit
inline bool Attendue(std::uint64_t modele, const float* pos);      // une copie du meme modele est tout pres
inline constexpr float kVoleeM = 25;                               // elle a pu rouler jusque-la avant qu'on ne l'apprenne
}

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
    bool detruite = false;    // celui qui fait foi l'a dite detruite : personne n'y monte plus, aucune copie n'en nait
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
            if (f.numero && !f.detruite && f.modele == modele)  // une epave n'est pas la voiture neuve qui l'a remplacee au meme endroit
                if (const float d = Long(Moins(f.pos, pos)); d < loin) { loin = d; n = f.numero; }
        return n;
    }
    // L'hote l'a accorde.
    void Accorder(int joueur, std::uint32_t numero, std::uint64_t modele, const V3& pos, int siege, std::uint32_t ms) {
        Connaitre(numero, modele, pos);
        Asseoir(joueur, numero, siege, ms);
        if (Fiche* f = De(numero)) { f->accordeA = ms; f->detruite = false; }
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
        if (autre) f.detruite = false;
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
// L'animation d'entree a deux secondes et demie pour aboutir (elle en avait quatre et demie, puis la place etait rendue et le joueur restait
// dehors). Passe ce temps, ou si la voiture roule, il est pose directement sur le siege que l'hote lui a donne.
inline constexpr std::uint32_t kPorteMs=2500, kDelaiJeuMs=4500, kDirectMs=350;
inline constexpr int kDirects=3;
// La copie du conducteur s'assied d'abord : tant que son siege est vide, le jeu y glisse un passager. Passe ce temps, les autres montent quand meme.
inline constexpr std::uint32_t kConducteurMs=2000, kExclusifMs=2000;
inline constexpr std::uint32_t kTardifMs=6000;                  // un accord plus vieux ne me fait plus entrer : la place est rendue
inline constexpr std::uint32_t kEnvieMs=4000;                   // apres un appui, un refus ou un message perdu : je redemande tout seul
inline constexpr int kEnvies=4;
inline constexpr float kAllureDirecte=2.0f, kAllureMax=10.0f, kDirectM=15.0f;
inline constexpr std::uint32_t kJeuneMs=3000;                   // le jeu garde pour toujours une voiture effacee trop jeune (100 cases, puis il se fige)
inline constexpr float kPresM=3.0f;                             // une voiture demandee a moins de trois metres de quelqu'un ne nait jamais
inline constexpr float kAdopterM=5.5f;                          // une voiture de la circulation, volee ailleurs : la mienne a pu rouler un peu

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
inline V3 Plan(V3 v){v.z=0;return v;}
// Bloquee par un mur, ou par une voiture qui n'existe qu'ici : pousser plus fort ne sert a rien, cela l'abime et secoue celui qui est dedans.
// Par tranches de 200 ms, elle doit avoir fait au moins un quart du chemin demande ; sinon la force est divisee par deux. Des qu'elle avance,
// toute la force revient.
struct Butee {
    V3 debut{};
    float demande=0, force=1;
    std::uint32_t depuis=0, dernier=0;
    float Voir(std::uint32_t t,const V3& ici,const V3& commande) {
        const auto dt=t-dernier;
        if(!dernier || dt>250u) { debut=ici;demande=0;depuis=t; }
        else demande+=Long(Plan(commande))*static_cast<float>(dt)*0.001f;
        dernier=t?t:1;
        if(t-depuis<200u) return force;
        if(demande>0.04f) force=Long(Plan(Moins(ici,debut)))<demande*0.25f ? std::max(0.15f,force*0.5f) : 1.f;
        debut=ici;demande=0;depuis=t;
        return force;
    }
};
// Le cap ne se corrige qu'au-dela de deux degres d'ecart, puis jusqu'au bout. En ligne droite, la voiture reste a sa physique : chaque ordre de
// rotation lui retire sa vitesse et secoue ses roues.
struct Barre {
    bool corrige=false;
    bool Voir(float ecartDeg) {
        if(ecartDeg>2.f) corrige=true;
        else if(ecartDeg<0.4f) corrige=false;
        return corrige;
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
    std::uint64_t modele = 0;  // de la voiture d'ici : si elle disparait, sa poignee peut en designer une autre, qui n'est pas a nous
    std::uint64_t pour = 0;  // le modele annonce, quand cette copie en remplace une que ce jeu n'a pas ; 0 : c'est bien la sienne
    Trajet trajet;           // a quelle vitesse les etats recus la font vraiment aller
    std::uint32_t approcht = 0;
    float auPlus = 0;        // le plus que ce jeu lui connait ; 0 : pas encore demande
    Butee butee;
    Barre barre;
    bool rejointe=false, enRetard=false;            // rejointe : elle a deja ete a sa place ; avant, son retard n'est pas une mesure
    std::uint32_t perdueDepuis=0, reveilA=0;        // a plus de 25 m de sa place depuis ; loin de moi, la seule vitesse ne la fait pas partir
    std::uint32_t replacerA=0, replaceeA=0;         // perdue avec du monde dedans : ils descendent, elle est replacee vide, ils se rasseyent
    bool remplacer=false;                           // l'un d'eux est simplifie, aucun ordre ne l'en sort : elle s'en va avec lui, une autre nait
    std::uint32_t ailleursA=0;                      // sa place dite n'est pas celle de son conducteur (AvecLui)
    int volant=-1;                                  // avion ou helicoptere (Volant) ; -1 : pas encore demande
    bool chargeLoin=false;                          // le jeu charge le sol autour d'elle
    Ref exclusif{};                                 // le conducteur que personne ici ne peut arracher
    std::uint32_t exclusifA=0, exclusifFin=0;       // exclusifFin : il n'a plus le volant, et sa copie n'est pas encore sortie
    std::uint32_t viderA=0, viderLoin=0;            // prise a la circulation : ses passants en descendent
    int vider=0;
    std::uint32_t encombreA=0;                      // pas encore nee, sa place est prise : depuis quand ; les autres passent devant
    std::uint32_t detruiteA=0, diteA=0, jalonA=0;   // `detruite` : plus personne dedans, puis rendue au jeu ; diteA : je l'annonce detruite depuis
};
// Une creation, tenue pour que le jeu ne la jette pas. remplace : le modele annonce est refuse, une autre voiture nait a sa place.
struct Attente {
    std::uint64_t tache = 0, epingle = 0, modele = 0;
    std::uint32_t numero = 0, depuis = 0;
    bool remplace = false;
    bool illisible = false;
    std::uint32_t perteDepuis = 0;
    std::uint32_t arriveeA = 0;  // abandonnee, puis arrivee : gardee trois secondes avant d'etre rendue
};
// Une copie trop jeune pour etre rendue au jeu : elle l'est plus tard, si c'est encore la meme.
struct Retenue { Ref ref{}; std::uint64_t modele=0; std::uint32_t naissance=0; };
// Ce que ce jeu sait d'un modele : ses places sans le volant, sa demi-largeur et sa demi-longueur en metres.
struct Gabarit { std::uint64_t modele=0; int passagers=-1; float large=0, longue=0; };
// Il a appuye pour monter. Un refus, un message perdu ou une portiere bloquee ne l'obligent pas a appuyer de nouveau.
struct Envie { std::uint32_t numero=0, depuis=0; int essais=0; unsigned rates=0; bool direct=false; };
// Le personnage d'un autre joueur, et le siege ou il doit etre ici.
struct Assise {
    Ref ped{};
    std::uint32_t numero = 0, quand = 0, sortiA = 0, evenementA = 0;  // son dernier evenement passe devant ses etats, qui ont du retard
    int siege = kAucunSiege, essais = 0;
    bool sort = false, monte = false, placeVue = false;
    Ref aQuitter{};
    std::uint32_t vueDansAutre=0, sortieDemandee=0;
    std::uint32_t regardeA=0, oublieeA=0;  // a pied la-bas, encore assise ici, et personne ne s'en occupe : depuis quand
    Ref derniereVoiture{}; // une copie rendue au jeu ne disparait pas immediatement
    std::uint32_t libereA=0, stableDepuis=0;
    int physique=kAucunSiege; // siège réellement visé, éventuellement différent du siège de mission
    std::uint32_t relireA=0;
    bool aVerifier=false;
    std::uint32_t conducteurA=0, passantA=0; // il attend que le conducteur soit assis ; un passant doit lui laisser la place
    int passants=0;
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
    bool direct=false;                                    // sans animation : Maj+G, ou la voiture roule
    std::uint32_t animeA=0, annuleA=0, directA=0, passantA=0;
    int directs=0;
};
enum class Bouge { kNon, kSiDedans, kOui, kPassagerDirect };  // kSiDedans : je change de siege ; ressorti entre-temps, on ne me remet pas dedans
struct Memoire {
    Registre registre;
    std::array<Copie, HNH_VEHICULES + 1> copies{};
    std::array<Assise, HNH_JOUEURS> assises{};
    std::vector<HnhVehicule> recus;
    std::vector<Ref> autour;
    std::vector<V3> gens;                           // les personnages autour d'une voiture qui va naitre
    std::array<std::uint32_t, HNH_JOUEURS> renait{};  // la copie de ce joueur, restee trop loin de moi, a ete refaite pres de lui : quand
    std::array<bool, HNH_JOUEURS> simplifie{};      // la copie de ce joueur a perdu des morceaux : aucun ordre
    struct Laissee { Ref ped{}, voiture{}; std::uint64_t modele=0; };
    std::array<std::uint32_t, HNH_VEHICULES + 1> refaiteA{};  // la derniere fois qu'une neuve a remplace celle restee trop loin
    const Contexte* ici=nullptr;                    // celui de la partie en cours, pour ce que « pantins » demande hors de `tour`
    std::array<Laissee, 6> laissees{};              // simplifiees dans une voiture lointaine, et remplacees : elles y restent assises, sans ordre
    Ref moi{};                                      // mon personnage, a ce passage : lui est toujours entier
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
    bool volants = false;                           // la hauteur des avions et des helicopteres est suivie (HNH_VOITURES_1160)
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
    std::uint32_t maintenant=0;                     // l'heure de ce passage, pour les jalons
    // Fonctions facultatives : sans elles, on fait comme en 1.15.9.
    bool placesParModele=false, conducteurExclusif=false, gardeEjection=false, gardeTache=false, dimensions=false;
    bool deMission=false, deGroupe=false, aLEcran=false, reveil=false, chargerLoin=false;
    std::array<Gabarit,24> gabarits{};
    unsigned gabaritSuivant=0;
    std::array<Retenue,24> retenues{};              // elles survivent a la partie, comme les orphelines
    struct Perte { int combien=0; std::uint32_t quand=0; };
    std::array<Perte, HNH_VEHICULES + 1> pertes{};  // le jeu a retire notre copie de ce numero, encore jeune : combien de fois de suite, et quand
    Ref sortieDe{};                                 // la voiture d'un autre, dont je dois sortir, et quand on me l'a dit
    std::uint32_t sortieA=0;
    Ref echange{};                                  // la copie qui tient ma place, et depuis quand
    std::uint32_t echangeA=0;
    std::uint32_t refuseN=0;                        // un siege refuse : dans quel numero, et combien de fois de suite
    int refuseFois=0;
    int refusCreations=0;                           // refus de creation de suite : attendre 3 s, puis 10 s, puis 30 s
    std::uint32_t refusCreationA=0;
    bool encombree=false;                           // une place encombree se compte une fois, pas a chaque essai
    Envie envie{};
    V3 demandeOu{};                                 // la position envoyee avec ma demande : l'hote la redit, c'est elle qui la reconnait
    std::uint32_t mortDepuis=0, mortRouleA=0, epaveDepuis=0, epaveSortieA=0, gardeA=0, gardeDebut=0;
    int gardeNombre=0;
    bool epave=false;
    Ref epaveRendue{};                              // detruite chez son conducteur, rendue au jeu alors que j'y etais encore
    unsigned demandes=0, accords=0, refus=0, directs=0;
    std::array<std::uint32_t,16> raisons{};
};
inline Memoire& M() { static Memoire m; return m; }
// Un refus, et pourquoi. Un nombre seulement : ni qui, ni ou, ni quelle voiture.
//  chez l'hote : 1 demande irrecevable, 2 siege que la voiture n'a pas, 3 siege deja pris, 4 personnage de mission, 5 epave, 6 numero d'un autre ;
//  chez celui qui monte : 10 pas de reponse, 11 refus recu, 12 trop loin ou partie, 13 le jeu ne l'assied pas, 14 plus de place, 15 demande non partie.
inline void Refus(std::uint32_t t,unsigned raison) {
    auto& m=M();
    ++m.refus;
    if(raison>=m.raisons.size() || (m.raisons[raison] && t-m.raisons[raison]<1000u)) return;
    m.raisons[raison]=t?t:1;
    Noter("hnh_siege_refus1160 raison=%u",raison);
}
inline void Jalonner(const char* quoi) { Jalon(Morceau::kVehicules,quoi,M().maintenant); }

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

inline std::uint64_t Modele(const Ref& r) { return Jeu<std::uint64_t>("GET_ENTITY_MODEL", r.lo, r.hi); }
// Les places viennent du modele. L'ancien compte (passagers au plus) a mis trois personnes dans une deux places : il ne sert plus que si le jeu
// ne connait pas celles du modele. Lu une fois par modele.
inline Gabarit GabaritDe(const Ref& v) {
    auto& m=M();
    Gabarit g;
    g.modele=Modele(v);
    if(g.modele) for(const auto& k:m.gabarits) if(k.modele==g.modele) return k;
    const int places=m.placesParModele && g.modele ? Jeu<int>("GET_VEHICLE_MODEL_NUMBER_OF_SEATS",g.modele) : 0;
    g.passagers=places>=1 && places<=kSieges ? places-1 : std::clamp(Jeu<int>("GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS", v.lo, v.hi), 0, kSieges - 1);
    g.large=1.0f;g.longue=2.4f;
    if(m.dimensions && g.modele) {
        alignas(16) float mini[8]={}, maxi[8]={};
        Jeu("GET_MODEL_DIMENSIONS",g.modele,shvi_p2u(mini),shvi_p2u(maxi));
        const float large=(maxi[0]-mini[0])/2, longue=(maxi[1]-mini[1])/2;
        if(std::isfinite(large) && std::isfinite(longue) && large>0.3f && large<3.f && longue>0.6f && longue<15.f) { g.large=large;g.longue=longue; }
    }
    if(g.modele && g.passagers>0) { m.gabarits[m.gabaritSuivant]=g;m.gabaritSuivant=(m.gabaritSuivant+1)%static_cast<unsigned>(m.gabarits.size()); }
    return g;
}
inline int Passagers(const Ref& v) { return GabaritDe(v).passagers; }
inline V3 VitesseDe(const Ref& v) { return Trois(Jeu<Quatre>("GET_ENTITY_SPEED_VECTOR",v.lo,v.hi,false)); }
// De ce point a la carrosserie, a plat. Le milieu d'un camion est a six metres de sa portiere : la distance au milieu ne dit rien.
inline float DistanceCarrosserie(const Ref& v,const V3& ici) {
    const auto g=GabaritDe(v);
    const auto q=Orientation(v);
    const auto d=Moins(ici,Ou(v));
    if(!Fini(d) || std::fabs(d.z)>3.5f) return 1000.f;
    return std::hypot(std::max(0.f,std::fabs(Scalaire(d,Droite(q)))-g.large),std::max(0.f,std::fabs(Scalaire(d,Devant(q)))-g.longue));
}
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
// Sortir est permis d'une epave aussi : c'est de la qu'il faut sortir.
inline bool PeutSortir(const Ref& ped) {
    if (!Vivant(ped) || Jeu<bool>("IS_PED_DEAD_OR_DYING",ped.lo,ped.hi,true)) return false;
    return !shvi::native_exists(std::string_view("IS_PED_JUMPING_OUT_OF_VEHICLE")) ||
        !Jeu<bool>("IS_PED_JUMPING_OUT_OF_VEHICLE",ped.lo,ped.hi);
}
// Au loin, le jeu simplifie ses personnages : il leur retire des morceaux, et tous les ordres de siege les lisent sans regarder s'ils sont la (lu par
// « monde » dans son programme) : il s'arrete. Aucun n'est donc donne, a une copie ou a un passant, sans cette question, juste avant. Mon personnage
// est toujours entier. Si la lecture ne dit rien (une autre version du jeu) : la distance.
inline constexpr float kOrdreM=80.f, kOrdreRetourM=72.f;
inline bool EstEntier(const Ref& ped, float limite=kOrdreM) {
    const auto& m=M();
    if (!Quelquun(ped)) return false;
    if (Quelquun(m.moi) && Meme(ped,m.moi)) return true;
#if defined(HNH_ONLINE_TABLES)
    if (hnh_online::tables::Entier(ped,false)) return true;
    if (!hnh_online::tables::Entier(ped,true)) return false;
#endif
    return !ModeStable() || (Quelquun(m.moi) && Long(Moins(Ou(ped),Ou(m.moi)))<=limite);
}
inline void Sortir(const Ref& ped, const char* qui) {
    if (!EstEntier(ped)) return;
    Jalonner(qui);
    Jeu("TASK_LEAVE_ANY_VEHICLE", ped.lo, ped.hi, 0, 0);
}
inline bool Asseoir(const Ref& ped, const Ref& veh, int siege, const char* qui="asseoir ami") {
    // Dernier controle apres une animation ou un changement d'occupation de la portiere.
    if (!EstEntier(ped) || !PeutMonter(ped,veh) || siege<kVolant || siege>=Passagers(veh) || Quelquun(SurSiege(veh,siege))) return false;
    Jalonner(qui);
    Jeu("SET_PED_INTO_VEHICLE", ped.lo, ped.hi, veh.lo, veh.hi, siege);
    return true;
}
inline bool Etranger(const Contexte& c, const Ref& la) {  // un personnage du jeu : ni moi, ni un des autres joueurs
    return Quelquun(la) && !Meme(la, c.moi) && std::none_of(std::begin(c.pantin), std::end(c.pantin), [&la](const Ref& p) { return Meme(p, la); });
}
// Un passant de la ville : lui seul laisse sa place, comme lors d'un vol normal. Un personnage de mission la garde toujours, et si le jeu ne sait
// pas dire lequel c'est, personne n'y touche.
inline bool Passant(const Contexte& c, const Ref& la) {
    const auto& m=M();
    return m.deMission && Etranger(c,la) && EstEntier(la) && PeutSortir(la) &&
        (hnh_online::monde::EstUneCopie(la) || !Jeu<bool>("IS_ENTITY_A_MISSION_ENTITY",la.lo,la.hi)) &&  // un passant de la foule partagee en est un
        !(m.deGroupe && Jeu<bool>("IS_PED_IN_GROUP",la.lo,la.hi,false));
}
inline std::uint32_t Lequel(const Contexte& c, const Ref& v);
// Une copie simplifiee n'est ni assise, ni priee de sortir. Deja assise, elle le reste ; sinon sa voiture roule sans elle. Une fois par image.
inline void Jauger(const Contexte& c) {
    auto& m=M();
    for (std::uint32_t j=0;j<HNH_JOUEURS;++j)
        m.simplifie[j]=j!=c.ma_place && Vivant(c.pantin[j]) && !EstEntier(c.pantin[j],m.simplifie[j] ? kOrdreRetourM : kOrdreM);
}
inline bool CopieLoin(std::uint32_t j) { return j<HNH_JOUEURS && M().simplifie[j]; }
inline bool ARendre(const Ref& v) { return std::any_of(M().retenues.begin(),M().retenues.end(),[&v](const Retenue& r) { return Quelquun(r.ref) && Meme(r.ref,v); }); }
// Celles qui sont restees assises la-bas. Entiere de nouveau, DELETE_PED l'enleve ; sa voiture rendue au jeu, elle lui est rendue avec, pas avant : une
// voiture trop jeune attend encore (Retenir), et son conducteur partirait avec.
inline void RangerLaissees(const Contexte& c,bool toutes=false) {
#ifdef HNH_ONLINE_PANTINS
    for (auto& l:M().laissees) {
        if (!Quelquun(l.ped)) continue;
        const bool la=Vivant(l.ped) && Modele(l.ped)==l.modele, attend=ARendre(l.voiture);
        const bool aNous=attend || std::any_of(std::begin(c.vehicule),std::end(c.vehicule),[&l](const Ref& v) { return Quelquun(v) && Meme(v,l.voiture); });
        if (la && (!toutes || attend) && aNous && !EstEntier(l.ped,kOrdreRetourM)) continue;
        if (la) hnh_online::pantins::Supprimer(l.ped,l.modele);
        l={};
    }
#else
    (void)c;(void)toutes;
#endif
}
// « pantins » retire une copie simplifiee : assise dans une voiture partagee, elle y reste, et la voiture s'en va avec elle.
inline bool GarderLaissee(const Ref& ped,std::uint64_t modele) {
    auto& m=M();
    const Ref v=SaVoiture(ped);
    if (!Quelquun(v)) return false;
    const std::uint32_t n=m.ici ? Lequel(*m.ici,v) : 0;
    if (!n && !ARendre(v)) return false;
    if (n) m.copies[n].remplacer=true;
    if (std::any_of(m.laissees.begin(),m.laissees.end(),[&ped](const auto& l) { return Quelquun(l.ped) && Meme(l.ped,ped); })) return true;
    const auto ou=std::find_if(m.laissees.begin(),m.laissees.end(),[](const auto& l) { return !Quelquun(l.ped); });
    if (ou==m.laissees.end()) return false;
    *ou={ped,v,modele};
    return true;
}
// Sa copie est restee la-bas, et lui est pres de moi : elle renait a cote de lui, a la portiere de sa voiture, sinon la voiture arriverait sans
// conducteur. `partout` : sa voiture n'est plus a nous, ou va etre remplacee. Assise, l'ancienne le reste : rendue seule au jeu, elle deviendrait un
// passant au volant d'une voiture partagee, et partirait avec.
inline bool Renaitre(Contexte& c,std::uint32_t j,bool partout=false) {
#ifdef HNH_ONLINE_PANTINS
    namespace P=hnh_online::pantins;
    auto& p=P::g.corps[j];
    auto& quand=M().renait[j];
    const auto& e=c.etat[j];
    if (p.phase!=P::Phase::kLa || !CopieLoin(j) || !c.frais[j] || (e.drapeaux&(HNH_VIVANT|HNH_PAUSE))!=HNH_VIVANT || !e.modele ||
        (quand && c.temps_ms-quand<3000u) ||
        !Fini(De(e.pos)) || (!partout && !(Long(Moins(De(e.pos),Ou(c.moi)))<=kOrdreRetourM)) || Meme(p.ped,c.moi) || P::DejaPris(p.ped,&p) ||
        !Vivant(p.ped) || Modele(p.ped)!=p.modele) return false;
    if (const Ref dedans=SaVoiture(p.ped); Quelquun(dedans)) {
        auto& toutes=M().laissees;
        const auto ou=std::find_if(toutes.begin(),toutes.end(),[](const auto& l) { return !Quelquun(l.ped); });
        if (ou==toutes.end()) {  // six deja : la voiture de la premiere s'en va avec elle, et l'on recommence
            if (const auto n=Lequel(c,toutes[0].voiture)) M().copies[n].remplacer=true;
            return false;
        }
        if (AvantEffacer()) AvantEffacer()(p.ped);  // son point sur la carte suit la nouvelle
        *ou={p.ped,dedans,p.modele};
        p.ped={};
    }
    quand=c.temps_ms?c.temps_ms:1;
    P::Reprises note{};  // la pause de « pantins » entre deux corps grandit jusqu'a seize secondes : trop long pour un conducteur
    P::Refaire(p,note,e,c.temps_ms);
    c.pantin[j]={};
    return true;
#else
    (void)c;(void)j;(void)partout;return false;
#endif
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
        if (!Quelquun(ped) || (!local && CopieLoin(j))) continue;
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

// Un seul conducteur possible : la copie de l'ami qui tient le volant. Sans cela, le jeu la traite comme un passant : 1,6 s apres s'etre assis, le
// passager d'ici l'arrache de son siege, puis tout le monde est ejecte (mesure par le projet VI:MP). Redonne toutes les deux secondes ; un
// personnage vide l'enleve, des que le volant change de main ou que la voiture est rendue.
inline void Reserver(const Ref& v,const Ref& qui) {
    Jalonner("conducteur exclusif");
    Jeu("SET_VEHICLE_EXCLUSIVE_DRIVER",v.lo,v.hi,qui.lo,qui.hi,0);
}
inline void Exclusif(Contexte& c,std::uint32_t numero) {
    auto& m=M();
    if (!m.conducteurExclusif || !numero || numero>HNH_VEHICULES || !Quelquun(c.vehicule[numero])) return;
    auto& k=m.copies[numero];
    const Ref v=c.vehicule[numero];
    const Fiche* f=m.registre.De(numero);
    const int pilote=f && !k.detruite ? f->Conducteur() : kPersonne;
    const bool autre=pilote>=0 && pilote<static_cast<int>(HNH_JOUEURS) && pilote!=static_cast<int>(c.ma_place) && (c.presents>>pilote&1u);
    const Ref qui=autre ? c.pantin[pilote] : Ref{};
    if (Quelquun(qui) && CopieLoin(static_cast<std::uint32_t>(pilote))) return;  // simplifiee : plus tard
    if (Meme(k.exclusif,qui)) k.exclusifFin=0;
    if (Meme(k.exclusif,qui) && (!Quelquun(qui) || c.temps_ms-k.exclusifA<kExclusifMs)) return;
    if (!Quelquun(k.exclusif) && k.exclusifA && c.temps_ms-k.exclusifA<200u) return;  // refuse a l'instant : pas a chaque image
    if (!Vivant(v)) return;
    const Ref la=SurSiege(v,kVolant);
    // Il descend, ou un autre prend le volant, mais sa copie est encore assise ici : la proteger jusqu'a ce qu'elle soit sortie, trois secondes au
    // plus. Enlevee des l'annonce de sa sortie, un passager l'arrachait pendant qu'elle ouvrait sa portiere, et tout le monde tombait.
    if (Quelquun(k.exclusif) && !Meme(k.exclusif,qui) && Meme(la,k.exclusif)) {
        if (!k.exclusifFin) k.exclusifFin=c.temps_ms?c.temps_ms:1;
        if (c.temps_ms-k.exclusifFin<3000u) return;
    }
    k.exclusifFin=0;
    // Un personnage de mission conduit ici (taxi, histoire) : le volant reste a lui.
    const bool donner=Vivant(qui) && (!Etranger(c,la) || Passant(c,la)) && !Jeu<bool>("IS_ENTITY_DEAD",v.lo,v.hi);
    if (donner) { Reserver(v,qui);k.exclusif=qui; }
    else if (Quelquun(k.exclusif)) { Reserver(v,Ref{});k.exclusif={}; }
    k.exclusifA=c.temps_ms;
}
// Le conducteur est un autre joueur, et sa copie n'est pas encore au volant ici. Il s'assied d'abord.
inline bool ConducteurAttendu(const Contexte& c,const Fiche& f,const Ref& v) {
    const int p=f.Conducteur();
    if (p<0 || p>=static_cast<int>(HNH_JOUEURS) || p==static_cast<int>(c.ma_place) || !(c.presents>>p&1u)) return false;
    const Ref la=SurSiege(v,kVolant);
    return !(Quelquun(la) && Meme(la,c.pantin[p])) && !(Etranger(c,la) && !Passant(c,la));
}

inline bool JeVise() {  // le jeu se sert aussi de G, pour lancer une grenade en visant
    return shvi::native_exists(shvi::sdk::EngineHash("IS_PLAYER_FREE_AIMING")) && shvi::native_exists(shvi::sdk::EngineHash("GET_PLAYER_INDEX")) &&
           Jeu<bool>("IS_PLAYER_FREE_AIMING", Jeu<int>("GET_PLAYER_INDEX"));
}
// Faux : le reseau n'en prend plus pour l'instant, ou il refuse. On redemandera.
inline bool Poster(Contexte& c, const HnhEvenement& e) { return c.api->envoyer_evenement && c.api->envoyer_evenement(&e) >= 0; }
// `siege` : la place exacte, pour rendre un accord dont je ne me sers pas (s'il m'en a donne une autre depuis, elle me reste) ; kAucunSiege quand
// je suis vraiment dehors : quelle que soit la place que l'hote me croit, elle est libre.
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
        Jalonner("rendre voiture");
        return Jeu("SET_VEHICLE_AS_NO_LONGER_NEEDED",reinterpret_cast<std::uint64_t>(&r));
    }
    Jalonner("effacer voiture");
    if (!ModeStable()) Jeu("SET_ENTITY_AS_MISSION_ENTITY", r.lo, r.hi, true, true);
    Jeu("DELETE_VEHICLE", reinterpret_cast<std::uint64_t>(&r));
}
// Le jeu prepare chaque voiture neuve dans une table de cent cases, sans controle : effacee avant d'etre finie, elle y reste pour toujours, et la
// cent unieme fige le jeu. Aucune copie de moins de trois secondes n'est donc rendue : elle attend ici.
inline bool TropDeVoitures() {
#if defined(HNH_ONLINE_TABLES)
    return hnh_online::tables::TropDeVoitures();
#else
    return false;
#endif
}
inline bool PasFinie(const Ref& r) {
#if defined(HNH_ONLINE_TABLES)
    return hnh_online::tables::EncoreEnCours(r);
#else
    (void)r;return false;
#endif
}
inline void Retenir(const Ref& r,std::uint32_t naissance) {
    for(auto& k:M().retenues) if(!Quelquun(k.ref)) { k={r,Modele(r),naissance};return; }
    Effacer(r);  // vingt-quatre d'un coup : n'arrive pas, une seule nait a la fois
}
inline bool UneAutre(const Copie& k,const Ref& v) { return k.modele && Vivant(v) && Modele(v)!=k.modele; }  // la poignee a resservi
// Elle attendait d'etre rendue, et elle ressert : elle redevient la copie qu'elle etait, sinon elle serait rendue au jeu avec quelqu'un dedans.
inline void Reprendre(Copie& k,const Ref& v) {
    k.modele=Modele(v);
    for(auto& r:M().retenues) if(Quelquun(r.ref) && Meme(r.ref,v)) { k.faite=true;k.naissance=r.naissance;r=Retenue{};return; }
}
// Son numero revient avant qu'elle soit rendue : c'est elle, meme si la copie de l'ami n'a pas fini d'en sortir.
inline Ref EnAttente(const Contexte& c,std::uint64_t modele,const V3& pos) {
    for(const auto& r:M().retenues)
        if(Quelquun(r.ref) && r.modele==modele && Vivant(r.ref) && Modele(r.ref)==modele && !Lequel(c,r.ref) &&
           !Jeu<bool>("IS_ENTITY_DEAD",r.ref.lo,r.ref.hi) && APortee(Ou(r.ref),pos,kAdopterM)) return r.ref;
    return {};
}
inline bool RendreRetenues(std::uint32_t t) {  // vrai tant qu'il en reste
    bool reste=false;
    for(auto& k:M().retenues) {
        if(!Quelquun(k.ref)) continue;
        const bool la=Vivant(k.ref) && Modele(k.ref)==k.modele;  // une vieille poignee peut designer autre chose
        if(la && (t-k.naissance<kJeuneMs || (t-k.naissance<kAbandonMs && PasFinie(k.ref)))) { reste=true;continue; }
        if(la) Effacer(k.ref);
        k=Retenue{};
    }
    return reste;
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
    M().maintenant = t;
    bool reste = RendreRetenues(t);
    if (!M().commence) {  // la partie est finie : les corps qui attendaient avec leur voiture
        RangerLaissees(Contexte{}, true);
        for (const auto& l : M().laissees) reste = reste || Quelquun(l.ped);
    }
    for (Attente& o : M().orphelines) {
        if (!o.epingle) continue;
        Ref faite{};
        const int la = Arrivee(o, &faite, t);
        if (la > 0) {  // arrivee apres coup : trois secondes d'age, puis rendue
            if (!o.arriveeA) o.arriveeA = t ? t : 1;
            if (t - o.arriveeA < kJeuneMs) { reste = true; continue; }
            Effacer(faite);
        }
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
// Combien de passants dans cette voiture ; -1 : un joueur ou un personnage de mission y est, personne ne la prend.
inline int SesPassants(const Contexte& c, const Ref& r) {
    int n=0;
    for(int s=kVolant;s<Passagers(r);++s) if(const Ref la=SurSiege(r,s); Quelquun(la)) {
        if(!Passant(c,la)) return -1;
        ++n;
    }
    return n;
}
// `rayon` : plus grand juste apres un vol. La meme voiture de la circulation a pu rouler un peu plus loin ici.
inline Ref DejaLa(const Contexte& c, std::uint64_t modele, const V3& pos, const V3& cap, bool& bloque, float rayon=kPareilM) {
    const bool vole = rayon>kPareilM;
    float loin = vole ? hnh_online::monde::kVoleeM : rayon;
    Ref mieux{};
    for (const Ref& r : Autour()) {
        if (!Vivant(r) || (ModeStable() && Meme(SaVoiture(c.moi),r))) continue;  // celle ou j'entre est a moi
        const auto autre=Ou(r);
        const float d = Long(Moins(autre, pos));
        if (!std::isfinite(d)) continue;
        if (d<kPareilM) bloque=true; // meme une autre voiture, deja occupee ou detruite, empeche une apparition dans sa carrosserie
        else if (d<5.4f && ModeStable() && Carrosserie(pos,cap,autre)) bloque=true;
        if (d>=loin || Modele(r)!=modele || Lequel(c,r) || Jeu<bool>("IS_ENTITY_DEAD",r.lo,r.hi)) continue;
        // Plus loin que d'habitude : celle dont un joueur a dit qu'il la prenait, ou une voiture que conduit un passant d'ici. Une copie de la foule
        // dont personne n'a rien dit en est une autre, du meme modele.
        const bool prise=d>=kPareilM && vole && hnh_online::monde::Volee(r);
        if (d>=rayon && !prise) continue;
        if (d>=kPareilM && !prise && (hnh_online::monde::EstUneCopie(r) || !Passant(c,SurSiege(r,kVolant)))) continue;
        // Ses passants descendront (AsseoirLesAutres, Vider), si elle est assez pres pour le leur demander. Un joueur ou un personnage de mission
        // dedans : elle n'est pas a prendre.
        const int passants=SesPassants(c,r);
        if (passants<0 || (passants>0 && !APortee(autre,Ou(c.moi),kOrdreM))) continue;
        loin = d;
        mieux = r;
    }
    return mieux;
}
// Tout le monde a moins de quinze metres de la : moi, les copies des joueurs, et les passants. Lu quand une voiture va naitre, jamais a chaque image.
inline const std::vector<V3>& Gens(const V3& la) {
    auto& m=M();
    static_assert(sizeof(Ref)==16);
    Ref liste[256];
    const int n=std::clamp(shvi::world_get_all(SHVI_ENTITY_PED,liste,256),0,256);
    m.gens.clear();
    for(int k=0;k<n;++k) {
        if(!Vivant(liste[k])) continue;
        const V3 p=Ou(liste[k]);
        if(APortee(p,la,15.f)) m.gens.push_back(p);
    }
    return m.gens;
}
// A moins de trois metres de quelqu'un ou d'une voiture, la creation ne finit jamais. Le personnage de l'ami est souvent debout juste la, a la
// portiere : la voiture nait alors un peu plus loin sur son axe, et sa vitesse la ramene. Les voitures listees par DejaLa servent encore.
inline bool OuNaitre(const HnhVehicule& e, bool roule, V3& ou) {
    const Quat q=Norme({e.orientation[0], e.orientation[1], e.orientation[2], e.orientation[3]});
    const V3 cap=Devant(q);
    const auto& gens=Gens(De(e.pos));
    for(const float d : {0.f,-4.5f,4.5f,-6.f,6.f,-7.5f,7.5f,-9.f}) {
        const V3 p=Plus(De(e.pos),Fois(cap,d));
        bool libre=true;
        for(std::size_t k=0;k<gens.size() && libre;++k) libre=std::fabs(gens[k].z-p.z)>2.5f || Long(Plan(Moins(gens[k],p)))>=kPresM;
        if(d!=0.f || roule) for(const Ref& r : M().autour) {
            if(!libre) break;
            if(!Vivant(r)) continue;
            const V3 autre=Ou(r);
            libre=std::fabs(autre.z-p.z)>2.5f || (Long(Plan(Moins(autre,p)))>=kPresM && !Carrosserie(p,cap,autre));
        }
        if(libre) { ou=p;return true; }
    }
    return false;
}
inline bool PoseRecente(std::uint32_t t, std::uint32_t recu) {
    const auto age=static_cast<std::int32_t>(t-recu);
    return age>=-120 && age<=550;
}
inline void CreationRefusee(std::uint32_t t) {
    auto& m=M();
    ++m.refusCreations;
    m.refusCreationA=t;
    Noter("vehicules : creation refusee, %d de suite",m.refusCreations);
}
// Quelqu'un est dedans : elle est la ou il est. Un numero repris garde un instant la place ou il avait quitte la partie (l'hote la redit) : la voiture y
// naissait, il y etait assis, a des centaines de metres, et une voiture occupee ne revient pas d'un coup.
inline constexpr float kAvecLuiM=40.f;
inline bool AvecLui(const Contexte& c,int qui,const V3& pos) {
    return qui<0 || qui>=HNH_JOUEURS || qui==static_cast<int>(c.ma_place) || !c.frais[qui] || Long(Moins(pos,De(c.etat[qui].pos)))<=kAvecLuiM;
}
inline void Creer(Contexte& c, const HnhVehicule& e) {
    Memoire& m = M();
    if (ModeStable()) {
        const auto* f=m.registre.De(e.numero);
        const int qui=f ? f->Conducteur() : kPersonne;
        const bool ok=qui==kPersonne || (qui>=0 && qui<HNH_JOUEURS && (c.presents&(1u<<qui)) &&
            (qui==static_cast<int>(c.ma_place) || (c.frais[qui] && (c.etat[qui].drapeaux&HNH_VIVANT) &&
             PoseRecente(c.temps_ms,e.temps_ms) && PoseRecente(c.temps_ms,c.etat[qui].temps_ms) &&
#ifdef HNH_ONLINE_PANTINS
             (Vivant(c.pantin[qui]) || hnh_online::pantins::RouleLaBas(static_cast<std::uint32_t>(qui)))
#else
             Vivant(c.pantin[qui])
#endif
             )));
        // À l'arrivée, l'état véhicule peut précéder l'événement des sièges.
        // On attend aussi les premières données du propriétaire, même si la
        // liste fiable ne mentionne pas encore de conducteur.
        const bool origine=e.fait_foi==c.ma_place || (e.fait_foi<HNH_JOUEURS &&
            (c.presents&(1u<<e.fait_foi)) && c.frais[e.fait_foi]);
        auto& k=m.copies[e.numero];
        if (AvecLui(c,qui,De(e.pos))) k.ailleursA=0;
        else if (!k.ailleursA) k.ailleursA=c.temps_ms?c.temps_ms:1;
        const bool avec=!k.ailleursA || c.temps_ms-k.ailleursA>=5000u;
        if(!k.Confirmer(c.temps_ms,e.modele,qui,ok && origine && avec) || c.temps_ms-m.debut<850u) return;
#ifdef HNH_ONLINE_PANTINS
        if(hnh_online::pantins::EnCreation(c.temps_ms))return;
#endif
    }
    if (m.creation.epingle || c.temps_ms - m.creeA < 500 || !e.modele || (e.modele == m.refuse && c.temps_ms - m.refuseA < kRefuseMs)) return;
    // Un refus dit que le jeu est charge, pas que le modele est mauvais : trois secondes, puis dix, puis trente.
    if (m.refusCreations && c.temps_ms-m.refusCreationA<(m.refusCreations==1 ? 3000u : m.refusCreations==2 ? 10000u : 30000u)) return;
    // Pareil pour celle-ci, si le jeu l'a retiree juste apres sa naissance.
    if (const auto& p=m.pertes[e.numero]; p.combien && c.temps_ms-p.quand<(p.combien==1 ? 3000u : p.combien==2 ? 10000u : 30000u)) return;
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
        if (!modele) { m.copies[e.numero].encombreA=c.temps_ms?c.temps_ms:1;return; }
    }
    const auto cap=Devant(Norme({e.orientation[0], e.orientation[1], e.orientation[2], e.orientation[3]}));
    const auto* fiche=m.registre.De(e.numero);
    const bool vole=fiche && fiche->accordeA && c.temps_ms-fiche->accordeA<6000u;
    Ref la=EnAttente(c,modele,De(e.pos));
    if (!Quelquun(la)) la=DejaLa(c,modele,De(e.pos),cap,bloque,vole ? kAdopterM : kPareilM);
    // Le message « je la prends » peut arriver juste apres la voiture : en faire naitre une autre tout de suite en laisserait deux.
    if (!Quelquun(la) && vole && c.temps_ms-fiche->accordeA<1500u && hnh_online::monde::Attendue(modele,e.pos)) return;
    if (Quelquun(la)) {
        ++m.doublons; ++c.doublons;
        m.encombree=false;
        Noter("hnh_veh1157 etape=reprise");
        const int passants=SesPassants(c,la);
        if (hnh_online::monde::EstUneCopie(la)) hnh_online::monde::Prendre(c,la);  // la foule ne la conduit plus
        c.vehicule[e.numero] = la;
        m.copies[e.numero] = Copie{};
        m.copies[e.numero].naissance=c.temps_ms;
        m.copies[e.numero].vider=passants>0 ? 4 : 0;
        Reprendre(m.copies[e.numero],la);
        if (modele!=e.modele) m.copies[e.numero].pour=e.modele;
        return;
    }
    // Une voiture qui roule peut naitre un peu derriere ; une voiture garee attend que sa place se libere.
    const bool roule=fiche && !fiche->Vide();
    V3 ou=De(e.pos);
    if (bloque ? !roule || !OuNaitre(e,true,ou) : !OuNaitre(e,false,ou)) {
        if(!m.traceObstacle || c.temps_ms-m.traceObstacle>=2500u) {
            m.traceObstacle=c.temps_ms;
            Noter("hnh_veh1157 etape=encombre");
        }
        if(!std::exchange(m.encombree,true)) { ++m.doublons; ++c.doublons; }  // une place prise se compte une fois
        m.copies[e.numero].encombreA=c.temps_ms?c.temps_ms:1;
        return;
    }
    if (TropDeVoitures()) return;  // le jeu finit d'abord celles qu'il a
    const char* permis = std::getenv("SHVI_EXPERIMENTAL_VEHICLE");
    if (!permis || std::strcmp(permis, "1")) return;
    std::uint64_t a[13] = {};
    a[0] = modele;
    a[3] = 0xFFFFFFFFull << 32;
    a[4] = XY(ou);
    a[5] = shvi_f2u(ou.z);
    a[6] = shvi_f2u(EnAngles(Norme({e.orientation[0], e.orientation[1], e.orientation[2], e.orientation[3]})).z);
    a[7] = 1ull << 16;
    a[8] = 1ull << 40;
    a[10] = shvi_f2u(-1.0f) << 32;
    std::uint64_t tache = 0, epingle = 0;
    Noter("hnh_veh1157 etape=demande");
    m.encombree=false;
    Jalonner("creer voiture");
    if (shvi::script_function_call(0x48391B87u, 0xFFFFFF01u, a, 13, &tache, 1) != SHVI_OK || !tache) return CreationRefusee(c.temps_ms);
    if (shvi::script_object_pin(tache, &epingle) != SHVI_OK || !epingle) return CreationRefusee(c.temps_ms);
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
        CreationRefusee(c.temps_ms);
        Abandonner(c.temps_ms);
        return;
    }
    const std::uint32_t n = m.creation.numero;
    if (la < 0) CreationRefusee(c.temps_ms);
    if (la > 0) {
        m.refusCreations=0;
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
            m.copies[n].modele=Modele(faite);
            ProtegerPortieres(c,faite,*f,Ou(faite));
            if (m.creation.remplace) m.copies[n].pour = m.creation.modele;
        } else Retenir(faite,c.temps_ms);  // ce numero a deja sa voiture, ou en designe une autre : rendue dans trois secondes
    }
    Lacher(m.creation);
}
inline void Rendre(Contexte& c, std::uint32_t numero) {  // cette copie ne sert plus ; la voiture d'origine, elle, reste au jeu
    Memoire& m = M();
    Ref r = c.vehicule[numero];
    Copie& k = m.copies[numero];
    if (UneAutre(k, r)) r = {};
    if ((Quelquun(k.exclusif) || k.chargeLoin) && Vivant(r)) {
        if (Quelquun(k.exclusif)) Reserver(r,Ref{});
        if (k.chargeLoin) Jeu("SET_ENTITY_LOAD_COLLISION_FLAG",r.lo,r.hi,false);
    }
    if (k.faite && Vivant(r) && c.temps_ms-k.naissance<kJeuneMs) Retenir(r,k.naissance);
    else if (k.faite && Vivant(r)) {
        const bool rendre=ModeStable() || Meme(SaVoiture(c.moi),r) || RetraitPrudent(r) ||
            (k.contactA && c.temps_ms-k.contactA<600u) ||
            Meme(m.entree.voiture,r) || Meme(m.demande,r);
        if (rendre && (Meme(SaVoiture(c.moi),r) || RetraitPrudent(r))) ++m.retraitsOccupes;
        Jalonner(rendre ? "rendre voiture" : "effacer voiture");
        Jeu(rendre ? "SET_VEHICLE_AS_NO_LONGER_NEEDED" : "DELETE_VEHICLE",reinterpret_cast<std::uint64_t>(&r));
    }
    c.vehicule[numero] = {};
    m.copies[numero] = Copie{};
}

// ------------------------------------------------------------------ demander un siege, et la reponse de l'hote
// La voiture de ma demande porte le numero que l'hote a dit : le mien, ou celui d'une voiture deja partagee, si c'est la meme.
inline void Lier(Contexte& c, const HnhEvenement& e) {
    Memoire& m = M();
    const Ref v = std::exchange(m.demande, Ref{});
    // La position que l'hote redit est celle que j'ai envoyee : en roulant vite, la voiture est deja plus loin, et c'est pourtant elle.
    if (!Vivant(v) || Annonce(c, v) != e.a || (Long(Moins(Ou(v), De(e.pos))) > kAutreM && !APortee(m.demandeOu,De(e.pos),0.5f))) return;
    const std::uint32_t avant = Lequel(c, v);
    if (avant == e.numero) return;
    const Copie copie = avant ? std::exchange(m.copies[avant], Copie{}) : Copie{};
    c.vehicule[avant] = {};  // [0] ne sert a rien
    Rendre(c, e.numero);     // ce numero servait a une autre de mes voitures
    if (hnh_online::monde::EstUneCopie(v)) hnh_online::monde::Prendre(c,v);
    c.vehicule[e.numero] = v;
    m.copies[e.numero].faite = copie.faite;
    m.copies[e.numero].naissance = copie.naissance;
    m.copies[e.numero].pour = copie.pour;
    m.copies[e.numero].exclusif = copie.exclusif;
    m.copies[e.numero].chargeLoin = copie.chargeLoin;
    Reprendre(m.copies[e.numero],v);
}
// La place est d'abord accordee a tous. L'animation porte sur cette place precise,
// sans marche vers le centre, sans flag d'ejection et sans forcer une portiere occupee.
inline bool AnimerEntree(const Ref& ped,const Ref& v,int siege) {
    if (!M().animationEntree || !EstEntier(ped) || siege<0 || !PeutMonter(ped,v) || siege>=Passagers(v) ||
        Quelquun(SurSiege(v,siege)) || Quelquun(SaVoiture(ped)) || !APortee(Ou(ped),Ou(v),6.5f)) return false;  // deja assis : il change de place, sans porte
    const auto vit=VitesseDe(v);
    if (!Fini(vit) || Long(vit)>kAllureDirecte) return false;
    Jalonner("animer entree");
    Jeu("TASK_ENTER_VEHICLE",ped.lo,ped.hi,v.lo,v.hi,static_cast<int>(kDelaiJeuMs),siege,1.0f,0);
    return true;
}
inline void AnnulerPorte(const Ref& ped,const Ref& v) {
    // Ne jamais couper une autre action locale, ni la sortie d'un occupant.
    if (M().arretEntree && EstEntier(ped) && PeutSortir(ped) && Vivant(v) &&
        Meme(Jeu<Ref>("GET_VEHICLE_PED_IS_ENTERING",ped.lo,ped.hi,false),v) &&
        MonSiege(ped,v,Passagers(v))==kAucunSiege)
        Jeu("CLEAR_PED_TASKS",ped.lo,ped.hi,false,false);
}
inline bool EntreEncore(const Ref& ped) {  // le jeu joue encore son geste
    return M().cibleEntree && Quelquun(Jeu<Ref>("GET_VEHICLE_PED_IS_ENTERING",ped.lo,ped.hi,false));
}
// J'ai la place chez tout le monde, il reste a m'y asseoir : le conducteur d'abord, puis l'animation, puis, si elle n'aboutit pas ou si la voiture
// roule, la mise en place directe. Faux : ce jeu ne m'assied pas.
inline bool Entrer(Contexte& c,const Fiche& f,Portiere& a) {
    auto& m=M();
    const auto t=c.temps_ms;
    Ecarter(a.ped,a.voiture);
    if (!a.animeA && !a.directs && t-a.depuis<kConducteurMs && ConducteurAttendu(c,f,a.voiture)) return true;
    if (!a.animeA && !a.direct) {
        if (AnimerEntree(a.ped,a.voiture,a.siege)) { a.animeA=t?t:1; m.assises[c.ma_place].Trace(t,3); return true; }
        a.direct=true;
    }
    if (!a.direct) {
        const auto vit=VitesseDe(a.voiture);
        const bool partie=t-a.animeA>=300u && Long(vit)>kAllureDirecte+1.f;
        if (t-a.animeA<kPorteMs && !partie) return true;
        AnnulerPorte(a.ped,a.voiture);
        a.direct=true;a.annuleA=t?t:1;
        return true;  // la mise en place attend l'image suivante
    }
    if (EntreEncore(a.ped) && (!a.annuleA || t-a.annuleA<600u)) {
        if (!a.annuleA) { AnnulerPorte(a.ped,a.voiture);a.annuleA=t?t:1; }
        return true;
    }
    if (a.directs && t-a.directA<kDirectMs) return true;
    if (a.directs>=kDirects) return false;
    ++a.directs;a.directA=t;++m.directs;
    if (Asseoir(a.ped,a.voiture,a.siege,"asseoir joueur")) m.assises[c.ma_place].Trace(t,4);
    return true;
}
// La fonction GET_VEHICLE_PED_IS_USING peut etre vide pendant que le joueur contourne le capot.
// Garder la place jusqu'a sa vraie assise ou un abandon borne.
inline bool EnTrainDeMonter(Contexte& c,const Ref& enCours) {
    auto& m=M();
    auto& a=m.entree;
    if (!a.numero) return false;
    const auto t=c.temps_ms;
    const auto* f=m.registre.De(a.numero);
    const int moi=static_cast<int>(c.ma_place);
    const bool valide=f && f->SiegeDe(moi)==a.siege && Meme(c.moi,a.ped) && Meme(c.vehicule[a.numero],a.voiture)
        && !m.copies[a.numero].detruite && PeutMonter(c.moi,a.voiture) && a.siege>=0 && a.siege<Passagers(a.voiture);
    const Ref sur=valide ? SurSiege(a.voiture,a.siege) : Ref{};
    if (valide && Meme(sur,c.moi)) {
        m.assises[moi].Trace(t,5);
        m.placeConfirmee=a.voiture; m.sansSiegeDepuis=0; m.envie={}; a={}; return false;
    }
    unsigned raison=12;
    if (valide && (!Quelquun(enCours) || Meme(enCours,a.voiture)) && APortee(Ou(c.moi),Ou(a.voiture),kDirectM)) {
        if (!Quelquun(sur)) {
            if (Entrer(c,*f,a)) return true;
            raison=13;
        } else {
            // Un passant tient ma place : il descend, puis je monte. La copie d'un joueur : elle est en train d'en sortir.
            const bool passant=Passant(c,sur);
            if (passant && (!a.passantA || t-a.passantA>=kSortieMs)) { a.passantA=t?t:1; Sortir(sur,"sortir passant"); }
            if ((passant && t-a.depuis<kConducteurMs+kSortieMs) || (!Etranger(c,sur) && t-a.depuis<kPorteMs)) { Ecarter(c.moi,a.voiture); return true; }
            raison=Etranger(c,sur) ? 4u : 3u;
            ++m.conflits; ++c.conflits;
        }
    }
    m.assises[moi].Trace(t,7);
    Refus(t,raison);
    if (Meme(c.moi,a.ped)) AnnulerPorte(a.ped,a.voiture);
    if (f && f->SiegeDe(moi)==a.siege && Redescendre(c,a.numero,a.siege)) m.registre.Descendre(moi,t);
    if (a.siege>=0 && raison!=12u) m.envie.rates|=1u<<a.siege;  // l'envie en essaiera une autre
    a={};
    m.demandeA=t;
    return true;
}
// Ce que l'hote a repondu, chez tout le monde ; chez lui, directement : le reseau ne lui rend pas ses propres messages.
// Le meme modele, mais les huit numeros de cette place ont servi, celui-ci est vide depuis le plus longtemps, et la mienne est a plus de trente metres :
// il vient d'etre donne a une autre voiture. Celle d'un ami qui revient apres une coupure n'est pas dans ce cas : elle est remise en place.
inline bool Redonne(const HnhEvenement& e, const Ref& v) {
    return M().registre.Nouveau(e.numero % HNH_JOUEURS) == e.numero && !Meme(M().demande, v) && Long(Moins(Ou(v), De(e.pos))) > kAutreM;
}
inline void Repondu(Contexte& c, const HnhEvenement& e, const Mot& w) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (w.joueur<0 || w.joueur>=static_cast<int>(HNH_JOUEURS)) return;
    const bool moi = w.joueur == static_cast<int>(c.ma_place);
    // Est-ce la reponse a ma demande ? L'hote redit la position que j'ai envoyee : c'est elle qui la reconnait, meme si la voiture a roule.
    const bool mienne = moi && Vivant(m.demande) && Annonce(c,m.demande)==e.a &&
        (m.siegeDemande==w.siege || (m.siegeDemande!=kVolant && w.siege!=kVolant)) &&
        (m.demandeNumero==e.numero || APortee(m.demandeOu,De(e.pos),0.5f) || APortee(Ou(m.demande),De(e.pos),kPareilM+1.f));
    if (!w.accorde) {
        if (!mienne || t-m.demandeA>kReponseMs) return;
        m.assises[w.joueur].Trace(t,2);
        if (e.numero == m.demandeNumero) {
            if (m.refuseN != e.numero) { m.refuseN = e.numero; m.refuseFois = 0; }
            ++m.refuseFois;
        }
        if (e.numero != m.demandeNumero) Lier(c, e);  // non, mais il a reconnu la voiture : elle est a nous deux
        m.demande = {};
        m.demandeA = t;  // MoiEtMaVoiture cherchera un siege libre, sans insister
        if (c.ma_place) Refus(t,11);
        return;
    }
    m.assises[w.joueur].Trace(t,1);
    if (mienne) Lier(c, e);
    else if (const Ref v = c.vehicule[e.numero]; !moi && Vivant(v) && !Meme(SaVoiture(c.moi), v) && (Annonce(c, v) != e.a || Redonne(e, v)))
        Rendre(c, e.numero);  // ce numero vient d'etre redonne a une autre voiture
    // Un accord vaut pour tout le monde des que l'hote le dit. Il s'ecrit donc toujours ici, meme tard : une place accordee et ignoree restait
    // prise par un joueur dehors. Si je ne m'en sers pas, je la rends tout de suite.
    m.registre.Accorder(w.joueur, e.numero, e.a, De(e.pos), w.siege, t);
    Exclusif(c, e.numero);  // le volant a pu changer de main
    const Ref v = c.vehicule[e.numero];
    if (!moi) {
        m.assises[static_cast<std::size_t>(w.joueur)].evenementA = t;
        if (Vivant(v)) c.assis[w.joueur] = e.numero;
        return;
    }
    ++m.accords;
    m.assisA = t;
    m.refuseN = 0; m.refuseFois = 0;
    if (mienne && m.bouge==Bouge::kNon) return;                             // j'y suis deja
    if (m.entree.numero==e.numero && m.entree.siege==w.siege) return;       // la meme place, dite deux fois
    const Ref enCours=SaVoiture(c.moi);
    const bool utile=Vivant(v) && Annonce(c,v)==e.a && !m.copies[e.numero].detruite && w.siege>=kVolant && w.siege<Passagers(v) && PeutMonter(c.moi,v);
    const int assis=utile && Meme(enCours,v) ? MonSiege(c.moi,v,Passagers(v)) : kAucunSiege;
    if (assis!=kAucunSiege) {
        if (assis==w.siege || !mienne) return;                              // un accord d'avant : MoiEtMaVoiture redira ou je suis vraiment
        const Ref la=SurSiege(v,w.siege);
        if (!Quelquun(la)) { Ecarter(c.moi,v); Asseoir(c.moi,v,w.siege,"asseoir joueur"); return; }
        if (!Etranger(c,la)) { m.aReprendre=v; m.placeAttendue=w.siege; return; }
    } else if (utile && w.siege>=0 && (!Quelquun(enCours) || Meme(enCours,v)) && !(mienne && m.bouge==Bouge::kSiDedans) &&
               t-m.demandeA<=kTardifMs && APortee(Ou(c.moi),Ou(v),8.f) && !JeVise()) {
        // A pied, ou le jeu a deja commence son geste : j'entre.
        m.entree={c.moi,v,e.numero,t,w.siege};
        m.entree.direct=mienne && m.bouge==Bouge::kPassagerDirect;
        EnTrainDeMonter(c,enCours);
        return;
    }
    // Un autre vehicule, trop loin, trop tard, ou une place que je ne peux pas prendre : elle est libre pour les autres.
    m.assises[w.joueur].Trace(t,7);
    Refus(t,12);
    if (Redescendre(c,e.numero,w.siege)) m.registre.Descendre(w.joueur,t);
    m.aReprendre={};
    m.changement={};
}
// Chez l'hote : son jeu decide, et le dit a tous ; un refus ne va qu'a celui qui demandait.
inline void Juger(Contexte& c, const HnhEvenement& e, Mot w) {
    // Combien de sieges elle a, c'est la mienne qui le sait, si je l'ai : lui a pu en dire trop.
    if (const Ref v = c.vehicule[e.numero]; Vivant(v) && Modele(v) == e.a) w.passagers = std::min(w.passagers, Passagers(v));
    auto r = M().registre.Juger(w.joueur, e.numero, e.a, De(e.pos), w.siege, w.passagers);
    // Une demande peut viser un numero qui vient d'etre reunifie. Sur le PC hote, un
    // siege physique pris par le joueur local prime aussi pendant un retard d'enregistrement.
    const auto* connue=M().registre.De(r.numero);
    const bool meme=connue && !connue->Ailleurs(e.a,De(e.pos));
    const Ref locale=c.vehicule[r.numero];
    const Ref demandeur=w.joueur==static_cast<int>(c.ma_place) ? c.moi : c.pantin[w.joueur];
    unsigned raison=0;
    if (!r.oui) raison=w.siege>=std::min(w.passagers,kSieges-1) ? 2u : meme && connue->Occupant(w.siege)!=kPersonne ? 3u : connue ? 6u : 1u;
    // Ce que ma copie en dit. 0 : la place est a prendre. Un passant la laissera ; un personnage de mission la garde.
    const auto tenue=[&](int s) -> unsigned {
        if (!meme || !Vivant(locale)) return 0;
        if (s>=Passagers(locale)) return 2;
        const Ref la=SurSiege(locale,s);
        if (!Quelquun(la) || Meme(la,demandeur)) return 0;
        return Meme(la,c.moi) ? 3u : s>=0 && Etranger(c,la) && !Passant(c,la) ? 4u : 0u;
    };
    const bool epave=meme && (connue->detruite || M().copies[r.numero].detruite || (Vivant(locale) && !HabitacleValide(locale)));
    if (epave) { r.oui=false; raison=5; }
    if (r.oui) if (const auto n=tenue(w.siege)) { r.oui=false; raison=n; }
    // Deux passagers visent la meme portiere. Le second recoit une autre place libre de la meme voiture : la plus proche de celle qu'il voulait.
    if (!r.oui) { ++M().conflits; ++c.conflits; }
    if (!r.oui && !epave && meme && w.siege>=0 && w.siege<w.passagers && connue->SiegeDe(w.joueur)==kAucunSiege) {
        const int places=Vivant(locale) ? std::min(Passagers(locale),w.passagers) : w.passagers;
        const int pilote=connue->Conducteur();
        const bool mission=pilote>=0 && pilote<static_cast<int>(HNH_JOUEURS) && (c.etat[pilote].drapeaux & HNH_EN_MISSION);  // la place de son compagnon
        const auto [droite,devant]=OuEst(w.siege);
        for (const int depuis : {mission ? 1 : 0, 0}) {
            const int s=SiegeProche(droite,devant,places,false,[&](int k) { return k>=depuis && connue->Libre(k) && !tenue(k); });
            if (s==kAucunSiege) continue;
            if (const auto autre=M().registre.Juger(w.joueur,r.numero,e.a,De(e.pos),s,places); autre.oui) { w.siege=s; r=autre; }
            break;
        }
    }
    if (!r.oui) Refus(c.temps_ms,raison);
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
    if (hnh_online::monde::EstUneCopie(v)) hnh_online::monde::Prendre(c,v);  // une voiture de la foule du maitre : elle devient partagee
    const Mot w{siege, static_cast<int>(c.ma_place), Passagers(v)};
    HnhEvenement e{};
    e.sorte = HNH_EV_MONTER; e.de = c.ma_place; e.numero = numero; e.a = Annonce(c, v); e.b = Ecrire(w);  // vers : 0, l'hote
    Vers(e.pos, Ou(v));
    ++m.demandes;
    if (c.ma_place && !Poster(c, e)) { m.assises[c.ma_place].Trace(c.temps_ms,7);Refus(c.temps_ms,15);return; }
    m.assises[c.ma_place].Trace(c.temps_ms,0);
    m.demandeOu = De(e.pos);
    m.demande = v;
    m.demandeNumero = numero;
    m.siegeDemande = siege;
    m.bouge = bouge;
    if (!c.ma_place) Juger(c, e, w);
}

inline void Dire(Contexte& c, Fiche& f, const Ref& v) {  // je fais foi : ou il est, vingt-cinq fois par seconde ; gare, deux fois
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
    const bool mort = f.detruite || Jeu<bool>("IS_ENTITY_DEAD", v.lo, v.hi);  // dite detruite une fois, elle le reste : une copie intacte n'y change rien
    f.detruite = mort;
    if (mort && !k.diteA) k.diteA = c.temps_ms ? c.temps_ms : 1;
    if (mort && f.Vide() && c.temps_ms - k.diteA >= kOublieeMs) k.detruite = true;  // tous l'ont su : l'epave est rendue au jeu (Evacuer)
    e.drapeaux = (f.Conducteur() != kPersonne && !mort && e.moteur ? 1u : 0u) | (mort ? 16u : 0u);
    k.envoi = c.temps_ms ? c.temps_ms : 1;
    k.q = q;
    k.vitesse = vit;
    if (Fini(De(e.pos)) && Fini(vit) && c.api->envoyer_vehicule) { c.api->envoyer_vehicule(&e); if (conduit) ++M().posesEnvoyees; }
}
// Une copie est solide : lancee sur quelqu'un, elle le blesse pour de vrai, quoi que dise la case de l'hote. Elle ne va donc jamais plus vite que ce que
// ce jeu connait a cette voiture (un tiers de marge : un moteur ameliore, une descente), ni que le trajet que les etats recus dessinent.
// Un avion, un helicoptere : le jeu le dit lui-meme (les deux questions que le menu lui pose deja pour en faire apparaitre un).
inline bool Volant(std::uint64_t modele) {
    const auto oui=[modele](std::uint64_t question) { return shvi::native_exists(question) && (shvi::invoke<std::uint32_t>(question,modele)&1u)!=0; };
    return modele && (oui(shvi::sdk::EngineHash("_0x535078529427C5E3")) || oui(shvi::sdk::EngineHash("_0x6241EB3F464A92E9")));
}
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
// Hors de vue : ni ici ni la-bas a moins de `loin` metres de moi, et pas a l'ecran ; au-dela de 150 m, une voiture n'est plus qu'un point.
inline bool HorsDeVue(const Contexte& c,const Ref& v,const V3& ici,const V3& but,float loin) {
    const auto moi=Ou(c.moi);
    if (APortee(ici,moi,loin) || APortee(but,moi,loin)) return false;
    return (!APortee(ici,moi,150.f) && !APortee(but,moi,150.f)) || (M().aLEcran && !Jeu<bool>("IS_ENTITY_ON_SCREEN",v.lo,v.hi));
}
// A plus de trente metres de moi, le jeu endort une voiture que personne d'ici ne conduit : la vitesse donnee se perd. Le reveiller, et lui faire
// charger le sol autour d'elle, au plus une fois par seconde. Jamais un deplacement : quelqu'un y est assis.
inline void Reveiller(Contexte& c,Copie& k,const Ref& v,const V3& ici,float distance,float force) {
    auto& m=M();
    const bool pres=APortee(ici,Ou(c.moi),25.f);
    if (k.chargeLoin && pres) { k.chargeLoin=false;Jeu("SET_ENTITY_LOAD_COLLISION_FLAG",v.lo,v.hi,false); }
    if (pres || distance<3.f || force>=1.f || (k.reveilA && c.temps_ms-k.reveilA<1000u)) return;
    k.reveilA=c.temps_ms?c.temps_ms:1;
    Jalonner("reveiller copie");
    if (m.chargerLoin && !k.chargeLoin) { k.chargeLoin=true;Jeu("SET_ENTITY_LOAD_COLLISION_FLAG",v.lo,v.hi,true); }
    if (m.reveil) Jeu("ACTIVATE_PHYSICS",v.lo,v.hi);
}
// Perdue depuis plus de quatre secondes, avec du monde dedans, et hors de vue. Une voiture occupee ne se deplace jamais d'un coup : ses copies en
// descendent (AsseoirLesAutres), elle est replacee vide, puis elles s'y rasseyent. Vrai : c'est en cours, ne rien lui pousser.
// Sous mes yeux aussi, quand il le faut : son conducteur est pres de moi, et la voiture qui le montre est restee a plus de quarante metres, derriere un mur
// ou la ou il avait quitte la partie. Il restait invisible a cote de moi. Vide, une seconde ; quelqu'un dedans, dix secondes.
inline bool MemeSousMesYeux(const Contexte& c,const Copie& k,const Fiche& f,const Ref& v,const V3& ici,const V3& but) {
    const auto moi=Ou(c.moi);
    if (f.Conducteur()<0 || !k.perdueDepuis || c.temps_ms-k.perdueDepuis<1000u || APortee(ici,moi,kAvecLuiM) || APortee(but,moi,5.f) ||
        APortee(ici,but,kAvecLuiM) || !AvecLui(c,f.Conducteur(),but)) return false;
    if (c.temps_ms-k.perdueDepuis>=10000u) return true;
    for (int s=kVolant;s<Passagers(v);++s) if (Quelquun(SurSiege(v,s))) return false;
    return true;
}
// Et seulement si la place est vide, telle qu'elle y sera, dans le sens ou il la conduit. Elle tombait sur un passant, sur l'ami qui attend a la portiere,
// et le nez d'un camion sur moi. Pas vide : comme hors de mes yeux, une autre nait a cote. Ceux qui y sont inscrits ne comptent pas : leurs copies
// attendent debout, la, qu'elle arrive.
inline bool PlaceVide(const Contexte& c,const Fiche& f,const Ref& v,const V3& but,const V3& cap) {
    const auto g=GabaritDe(v);
    const float h=std::hypot(cap.x,cap.y);
    if (!(h>=0.1f)) return false;
    const auto touche=[&](const V3& la,float cote,float devant) {
        const auto d=Moins(la,but);
        return std::fabs(d.z)<3.f && std::fabs(d.x*cap.y-d.y*cap.x)<(g.large+cote)*h && std::fabs(d.x*cap.x+d.y*cap.y)<(g.longue+devant)*h;
    };
    if (touche(Ou(c.moi),2.f,2.f)) return false;
    Ref liste[256];
    const int n=std::clamp(shvi::world_get_all(SHVI_ENTITY_PED,liste,256),0,256);
    for (int k=0;k<n;++k) {
        bool sien=!Vivant(liste[k]);
        for (int j=0;j<static_cast<int>(HNH_JOUEURS) && !sien;++j) sien=f.SiegeDe(j)!=kAucunSiege && Meme(c.pantin[j],liste[k]);
        if (!sien && touche(Ou(liste[k]),0.4f,0.4f)) return false;
    }
    for (const auto& autre:Autour()) {
        if (Meme(autre,v) || !Vivant(autre)) continue;
        const auto la=Ou(autre);
        if (APortee(la,but,5.f) || (APortee(la,but,25.f) && touche(la,1.f,GabaritDe(autre).longue))) return false;
    }
    return true;
}
inline bool Replacer(Contexte& c,Copie& k,const Ref& v,const V3& ici,const V3& but,bool permis,bool vue) {
    const auto t=c.temps_ms;
    if (!k.replacerA) {
        if (!permis || !k.perdueDepuis || t-k.perdueDepuis<4000u || (k.replaceeA && t-k.replaceeA<12000u)) return false;
        bool occupee=false;
        for (int s=kVolant;s<Passagers(v) && !occupee;++s) occupee=Quelquun(SurSiege(v,s));
        if (!occupee || !(vue || HorsDeVue(c,v,ici,but,40.f))) return false;
        k.replacerA=k.replaceeA=t?t:1;
        Noter("hnh_veh1160 etape=replacer");
        Lancer(v,V3{});
        k.vitesseImposee=false;k.route={};
        return true;
    }
    if (permis && k.perdueDepuis && t-k.replacerA<3000u) return true;
    k.replacerA=0;  // revenue en vue, retrouvee, ou quelqu'un n'en sort pas : ils se rasseyent, elle repart a la poursuite
    return false;
}
inline void FaireSuivre(Contexte& c, HnhVehicule e, const Ref& v) {
    Copie& k = M().copies[e.numero];
    if (!Vivant(v)) return;
    if (k.detruite) return;
    if (ModeStable() && k.naissance && c.temps_ms-k.naissance<100u) return;
    if ((e.drapeaux & 16) || Jeu<bool>("IS_ENTITY_DEAD", v.lo, v.hi)) {
        // Une destruction distante est un fait, pas un ordre d'exploser la voiture physique de ce PC : on la vide sans blesser personne, puis on la
        // rend (Evacuer). Detruite ici seulement : pareil, et une neuve prend sa place.
        k.detruite=true;
        return;
    }
    const auto* f=M().registre.De(e.numero);
    if (!f || !Croire(*f,e,c.temps_ms) || Meme(SurSiege(v,kVolant),c.moi)) return;
    if (const Ref la=SurSiege(v,kVolant); Etranger(c,la)) {
        // Le corps d'un joueur, laisse la-bas (Renaitre), tient le volant qu'un autre vient de prendre ; ou le conducteur d'une voiture prise a la
        // circulation y est encore apres tous les ordres (Vider), ou il est mort au volant. Elle lui est laissee, et une autre nait : elle restait
        // plantee la pour toujours, et l'ami n'y etait jamais assis.
        const bool laisse=std::any_of(M().laissees.begin(),M().laissees.end(),[&la](const auto& l) { return Quelquun(l.ped) && Meme(l.ped,la); });
        if (f->Conducteur()>=0 && (laisse || (k.viderA && k.vider<=0 && c.temps_ms-k.viderA>=kSortieMs))) k.remplacer=true;
        if (laisse || k.vider>0 || k.viderA) return;  // prise a la circulation : son conducteur d'ici en descend d'abord
    }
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
                k.replacerA=k.perdueDepuis=0;  // son conducteur se tait : personne ne reste debout a attendre qu'elle soit replacee
            }
            if(k.faite && k.vitesseImposee && !dedans && c.temps_ms-k.freinA>=60u){
                k.freinA=c.temps_ms;
                const auto vitesse=Trois(Jeu<Quatre>("GET_ENTITY_SPEED_VECTOR",v.lo,v.hi,false));
                if(Fini(vitesse) && Long(vitesse)<200.f){
                    k.vitesseImposee=Long(vitesse)>0.25f || k.volant>0;  // en l'air, il attend sur place : lache, il tomberait
                    Lancer(v,{k.vitesseImposee?vitesse.x*0.68f:0.f,k.vitesseImposee?vitesse.y*0.68f:0.f,k.volant>0 ? 0.f : vitesse.z});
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
    // La route porte une voiture : sa hauteur et son inclinaison lui sont laissees (CibleRoute). Rien ne porte un avion ou un helicoptere : sa copie
    // restait au sol, avec ses passagers. Elle suit tout ; pilotee, elle est tenue a chaque image, meme a l'arret.
    if (k.volant<0) k.volant=M().volants && Volant(Modele(v)) ? 1 : 0;
    const bool vole=stable && k.volant>0, plan=stable && !vole, tenu=vole && f->Conducteur()>=0;
    const auto reel=stable ? Trois(Jeu<Quatre>("GET_ENTITY_SPEED_VECTOR",v.lo,v.hi,false)) : V3{};
    if(stable && (!Fini(reel) || Long(reel)>200.f || !Fini(Devant(q)))) { ++M().etatsRejetes;return; }
    auto s=plan ? CibleRoute(e,ici,q,avance,dt,M().limites) : Suivre(ici,q,e,avance,dt);
    const auto ecart=Moins(s.pos,ici);
    const float distance=Long(plan ? Plan(ecart) : ecart), vitesse=Long(plan ? Plan(De(e.vitesse)) : De(e.vitesse));
    const float force=stable ? k.butee.Voir(c.temps_ms,ici,k.commande) : 1.f;
    const float elan=k.elan.Voir(c.temps_ms,ici,reel);
    // Garee et vide, ou garee avec quelqu'un dedans mais coincee tout pres : apres trois secondes sans avancer, on la laisse au repos.
    const bool pousser=!stable || tenu || k.garee.Pousser(c.temps_ms,s.geste!=Geste::kRien && vitesse<0.15f && !enCours && !contact &&
                                                  (f->Vide() ? !dedans : distance<4.f && force<1.f),s.pos,distance);
    // Avant d'avoir rejoint sa place une premiere fois (cinq secondes au plus), une copie neuve n'a pas de retard a mesurer.
    if(!k.rejointe && (distance<=3.f || c.temps_ms-k.naissance>=5000u)) k.rejointe=true;
    if(distance<=3.f) k.enRetard=false;
    if(stable && f->Conducteur()>=0 && !dedans && k.rejointe) {
        auto& vues=M().conduites;
        const float duree=dt*1000.f, voulue=Long(Plan(k.commande));
        vues.total+=duree;
        if(distance<=3.f) vues.pres+=duree;
        // Un seul passage par image : le jeu a eu le temps d'avancer avec cette vitesse. Sinon la lecture ne prouve rien.
        if(dt>=0.015f && voulue>3.f && Long(Plan(reel))<voulue*0.5f) vues.perdue+=duree;
        vues.pire=std::max(vues.pire,distance);
    }
    if(stable && !dedans) Reveiller(c,k,v,ici,distance,force);
    k.commande={};
    const bool loin=s.geste==Geste::kReposer;
    // Retrouvee toute seule : elle n'est plus a replacer, et l'ami s'y rassied. Il restait debout pour toujours, sa voiture roulant sans lui.
    if (distance<25.f) k.perdueDepuis=k.replacerA=0; else if (!k.perdueDepuis) k.perdueDepuis=c.temps_ms?c.temps_ms:1;
    const bool perdue=stable && k.perdueDepuis;
    const auto arrivee=Norme({e.orientation[0],e.orientation[1],e.orientation[2],e.orientation[3]});
    const bool vue=perdue && !vole && !dedans && MemeSousMesYeux(c,k,*f,v,ici,s.pos) && PlaceVide(c,*f,v,s.pos,Devant(arrivee));
    const bool enPlace=perdue && !vole && Replacer(c,k,v,ici,s.pos,!dedans && !enCours && !contact && !devant,vue);  // en vol, personne n'en descend
    // Perdue, elle ne gene personne a sa portiere : seul compte ce qui se passe pres de moi.
    const bool sensible=dedans || (perdue ? enCours || contact || devant : proteger) || (loin && !vue && (APortee(ici,Ou(c.moi),12.f) || APortee(s.pos,Ou(c.moi),12.f)));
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
                Sortir(c.moi,"sortir joueur");
            }
        }
        return;
    }
    k.ecartDepuis=0;
    if (loin && dedans && distance>kSautM) {
        if (c.temps_ms-k.pose<2000u) return;
        k.pose=c.temps_ms;
        if (!Jeu<bool>("IS_PED_DEAD_OR_DYING",c.moi.lo,c.moi.hi,true)) Sortir(c.moi,"sortir joueur");
        return;
    }
    if (stable && M().collisionParPaire) {
        const int pilote=f->Conducteur();
        const bool enMain=pilote>=0 && pilote<HNH_JOUEURS && pilote!=static_cast<int>(c.ma_place) &&
            Vivant(c.pantin[pilote]) && Meme(SurSiege(v,kVolant),c.pantin[pilote]);
        // Aussi quand j'y suis passager : la voiture garee qui n'existe qu'ici ne doit pas me secouer.
        Degager(c,k,v,ici,s.pos,!enCours && !contact && !devant && enMain && age<330u,e.temps_ms);
    }
    if (recaler && (!stable || vue || (!Quelquun(k.obstacle) && (perdue || vole || std::fabs(ecart.z)<1.4f) && HorsDeVue(c,v,ici,s.pos,30.f)))) {
        // Une rotation brusque, une collision et une correction transitoire
        // ne passent jamais ici. Vérifier la destination avant toute écriture.
        // En mode stable, une voiture ou quelqu'un est assis, meme une copie, ne se deplace jamais d'un coup.
        bool libre=true;
        const int places=Passagers(v);
        for(int siege=kVolant;siege<places;++siege){
            const auto ped=SurSiege(v,siege);
            if (Quelquun(ped) && (stable || Meme(ped,c.moi) || Etranger(c,ped))) { libre=false; break; }
        }
        for (const auto& autre:Autour()) {
            if (!Meme(autre,v) && Vivant(autre) && APortee(Ou(autre),s.pos,5.f)) {libre=false;break;}
        }
        if (libre && Vivant(v) && !Jeu<bool>("IS_ENTITY_DEAD",v.lo,v.hi) && !Meme(SaVoiture(c.moi),v)) {
            k.pose=c.temps_ms;
            ++M().corrections; ++c.corrections;
            Jalonner("replacer voiture");
            Jeu("SET_ENTITY_COORDS_NO_OFFSET",v.lo,v.hi,XY(s.pos),s.pos.z,false,false,false,-1.0f);
            if (!Vivant(v) || Jeu<bool>("IS_ENTITY_DEAD",v.lo,v.hi)) return;
            if (vue) Orienter(v,DesAngles({0,0,EnAngles(arrivee).z}));  // dans le bon sens tout de suite ; la vitesse apres : tourner la remet a zero
            k.route={};k.replacerA=0;k.perdueDepuis=0;k.replaceeA=c.temps_ms?c.temps_ms:1;
            Lancer(v,plan ? V3{e.vitesse[0],e.vitesse[1],reel.z} : De(e.vitesse));
            k.vitesseImposee=vitesse>0.01f;
            s.geste=Geste::kRien;
        }
    }
    if (enPlace && k.replacerA) return;
    // Une commande de vitesse dure jusqu'à la suivante. Ne jamais laisser sur
    // un véhicule garé la vitesse utilisée pour corriger son dernier écart.
    const bool stopPorte=proteger && vitesse<0.25f && distance<0.4f;
    if (!tenu && k.vitesseImposee && (stopPorte || !pousser || (s.geste==Geste::kRien && vitesse<0.15f))) {
        if(!pousser) ++M().conduites.renonce;
        Lancer(v,V3{0,0,stable ? reel.z : 0.f});
        k.vitesseImposee=false;k.route={};
    }
    if((s.geste!=Geste::kRien || tenu) && pousser) {
        if (distance>3.f && k.rejointe && !std::exchange(k.enRetard,true)) ++M().rattrapages;  // un retard se compte une fois, pas a chaque image
        if (c.temps_ms-k.jalonA>=1000u) { k.jalonA=c.temps_ms;Jalonner("pousser copie"); }
        if (proteger && vitesse<3.0f) {
            // Ralentir progressivement à l'approche du point d'arrêt. Le
            // plafond bas reste prioritaire si quelqu'un entre ou touche la voiture.
            const float approche=stable ? std::clamp(1.5f+1.5f*(distance-1.f),1.5f,3.5f) :
                                             (distance<3.f ? 1.5f : 3.5f);
            s.vitesse=Plus(De(e.vitesse),Borner(Fois(plan?Plan(ecart):ecart,3.0f),enCours || contact ? 1.5f : approche));
            s.orientation=Entre(q,s.orientation,0.4f);
        }
        if (!stopPorte || tenu) {
            if (contact || dedans || proteger)
                s.vitesse=Plus(De(e.vitesse),Borner(plan?Plan(Moins(s.vitesse,De(e.vitesse))):Moins(s.vitesse,De(e.vitesse)),contact ? 3.f : 8.f));
            // L'orientation d'abord, la vitesse ensuite. Dans le jeu, SET_ENTITY_ROTATION finit par remettre la voiture à la vitesse du
            // sol, donc à zéro sur une route (lu dans le programme : 0x3C25EB6, 0x2080950, 0x4E44170). Donnée avant, la vitesse était
            // perdue à chaque correction de cap : la copie restait sur place pendant que l'ami roulait.
            if (vole) {
                // Tres en retard (il vient de naitre, l'autre file a soixante metres par seconde) : le retard se rattrape d'autant plus vite qu'il est grand.
                if (!contact && distance>12.f) s.vitesse=Plus(De(e.vitesse),Borner(ecart,std::min(distance,45.f)));
                s.vitesse=Borner(s.vitesse,plafond+(distance>12.f ? 45.f : 12.f));
                if(!Fini(s.vitesse) || !Vivant(v) || Meme(SurSiege(v,kVolant),c.moi))return;
                if (EcartDeg(q,s.orientation)>0.2f) Orienter(v,s.orientation);
                if (!Vivant(v)) return;
                Lancer(v,s.vitesse);
                k.commande=s.vitesse;
            } else if (stable) {
                // Bloquee : pas d'elan cumule, et de moins en moins de force. L'ancien reglage la poussait trois fois plus fort contre un mur.
                k.route.Corriger(s,e,ici,q,reel,plafond,dt,avance,proteger || dedans,M().limites,force<1.f ? 0.f : elan);
                if (force<1.f) { s.vitesse.x=reel.x+(s.vitesse.x-reel.x)*force;s.vitesse.y=reel.y+(s.vitesse.y-reel.y)*force;k.route.derniere=Plan(s.vitesse); }
                if(!Fini(s.vitesse) || !Vivant(v) || Meme(SurSiege(v,kVolant),c.moi))return;
                // Le cap provient du guidage, sans second braquage natif et
                // sans correction artificielle du roulis ni du tangage.
                const auto vise=Devant(Norme({e.orientation[0],e.orientation[1],e.orientation[2],e.orientation[3]})), cap=Devant(q);
                const float devie=std::fabs(std::atan2(cap.x*vise.y-cap.y*vise.x,cap.x*vise.x+cap.y*vise.y))*kDeg;
                if (k.barre.Voir(devie) && EcartDeg(q,s.orientation)>0.085f) Orienter(v,s.orientation);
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
    float loin=1000.f;
    const auto ici=Ou(c.moi);
    Ref vise{};
    bool lu=false;
    for (std::uint32_t k=1;k<=HNH_VEHICULES;++k) {
        const auto* fiche=m.registre.De(k);
        const Ref v=c.vehicule[k];
        if (!fiche || fiche->Conducteur()<0 || fiche->Conducteur()==static_cast<int>(c.ma_place) || m.copies[k].detruite ||
            !Quelquun(v) || (Quelquun(enCours) && !Meme(enCours,v)) || !APortee(ici,fiche->pos,14.f) || !Vivant(v)) continue;
        if (!std::exchange(lu,true) && m.cibleEntree) vise=Jeu<Ref>("GET_VEHICLE_PED_IS_ENTERING",c.moi.lo,c.moi.hi,false);
        // La portiere d'un camion est loin de son milieu : la distance se compte depuis la carrosserie.
        const auto milieu=Long(Moins(Ou(v),ici)), d=DistanceCarrosserie(v,ici);
        if (Quelquun(vise) && Meme(vise,v) && d<=7.f) { cible=k; break; }  // le jeu y va deja : c'est elle
        if ((d<=kPresM || milieu<=4.2f) && d<loin) { cible=k; loin=d; }
    }
    if (!cible) return 0;
    const Ref v=c.vehicule[cible];
    if ((Meme(enCours,v) && MonSiege(c.moi,v,Passagers(v))!=kAucunSiege) || !PeutMonter(c.moi,v) || JeVise()) return 0;
    if (Quelquun(vise) && !Meme(vise,v)) return 0; // le jeu a explicitement choisi une autre voiture
    const bool action=m.actionEntree && Jeu<bool>("IS_CONTROL_JUST_PRESSED",0,kActionMonter);
    if (m.controleEntree) Jeu("DISABLE_CONTROL_ACTION",0,kActionMonter,false);
    const bool deja=Quelquun(m.demande) && c.temps_ms-m.demandeA<kReponseMs;
    const bool tente=Meme(vise,v) && !m.entree.numero;
    if (tente && m.arretEntree) AnnulerPorte(c.moi,v); // l'action native a demarre plus tot dans cette image
    demande=!m.entree.numero && (frontF || action || (tente && !deja));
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
// Mort, ou dans une epave : personne ne doit me croire encore assis, et cette voiture ne redevient jamais une voiture neuve. Vrai : c'est le cas,
// rien d'autre a faire a ce passage.
inline bool EpaveOuMort(Contexte& c,const Ref& v,const Fiche* inscrit) {
    auto& m=M();
    const auto t=c.temps_ms;
    const int moi=static_cast<int>(c.ma_place);
    if (!inscrit && !Quelquun(v)) { m.mortDepuis=m.epaveDepuis=0;m.epave=false;m.epaveRendue={};return false; }
    const bool mort=Jeu<bool>("IS_PED_DEAD_OR_DYING",c.moi.lo,c.moi.hi,true);
    const std::uint32_t numero=Quelquun(v) ? Lequel(c,v) : 0;
    // Detruite pour de vrai, ici ou chez celui qui la conduit. Un moteur mort ne suffit pas : on peut rester assis dans une voiture en panne.
    m.epave=Quelquun(v) && ((numero && m.copies[numero].detruite) || Meme(v,m.epaveRendue) || (Vivant(v) && Jeu<bool>("IS_ENTITY_DEAD",v.lo,v.hi)));
    if (!mort) m.mortDepuis=0; else if (!m.mortDepuis) m.mortDepuis=t?t:1;
    if (!m.epave) m.epaveDepuis=0; else if (!m.epaveDepuis) m.epaveDepuis=t?t:1;
    if (!mort && !m.epave) return false;
    m.envie={};m.changement={};m.aReprendre={};m.entree={};m.demande={};
    // Au volant d'une epave : le temps que les autres l'apprennent de moi. Mort dans une bonne voiture : une seconde, puis la place est libre. Au
    // volant, elle roule parfois encore : je dis ou elle est jusqu'a son arret, cinq secondes au plus, sinon les autres la laisseraient ailleurs.
    const bool conduis=inscrit && inscrit->Conducteur()==moi;
    if (conduis && mort && Vivant(v)) if (const auto vit=VitesseDe(v); Fini(vit) && Long(vit)>0.4f) m.mortRouleA=t;
    const bool pret=m.epave ? t-m.epaveDepuis>=(conduis ? 600u : 0u) :
        t-m.mortDepuis>=1000u && (!conduis || t-m.mortRouleA>=800u || t-m.mortDepuis>=5000u);
    if (inscrit && pret && t-m.demandeA>=kRedemanderMs) {
        m.demandeA=t;
        if (Redescendre(c,inscrit->numero,kAucunSiege) || ++m.ratees>=8) {
            m.ratees=0;m.placeConfirmee={};m.sansSiegeDepuis=0;
            m.registre.Descendre(moi,t);
            m.assises[moi].Trace(t,8);
        }
    }
    if (m.epave && !mort && (!m.epaveSortieA || t-m.epaveSortieA>=kSortieMs) && PeutSortir(c.moi)) { m.epaveSortieA=t?t:1; Sortir(c.moi,"sortir joueur"); }
    return true;
}
// Deuxieme barriere. Si le jeu lance quand meme l'ejection du conducteur, ou me glisse a sa place, je retrouve la mienne dans la meme image : c'est
// ce qui a marche quatre fois sur quatre chez VI:MP. Rien de ce que fait le joueur n'est coupe : descendre n'est ni l'un ni l'autre.
inline void GarderMaPlace(Contexte& c) {
    auto& m=M();
    const int moi=static_cast<int>(c.ma_place);
    const Fiche* const f=m.registre.OuEstAssis(moi);
    if (!f || m.entree.numero || !Quelquun(m.placeConfirmee) || !Meme(m.placeConfirmee,c.vehicule[f->numero])) return;
    const int s=f->SiegeDe(moi), pilote=f->Conducteur();
    const Ref v=m.placeConfirmee;
    if (s<0 || pilote==moi || !Vivant(v)) return;
    const Ref auVolant=SurSiege(v,kVolant);
    const bool ami=Quelquun(auVolant) && !Meme(auVolant,c.moi) && !Etranger(c,auVolant);  // meme s'il est en train d'en descendre
    if (pilote<0 && !ami) return;
    const bool arrache=(m.gardeEjection && Jeu<bool>("IS_PED_JACKING",c.moi.lo,c.moi.hi)) || (m.gardeTache && Jeu<bool>("GET_IS_TASK_ACTIVE",c.moi.lo,c.moi.hi,161));
    if (!arrache && (pilote<0 || !Meme(auVolant,c.moi))) return;
    if (!PeutMonter(c.moi,v) || s>=Passagers(v)) return;
    // Six fois par dix secondes au plus : si le jeu insiste, ne pas lui couper ses gestes a chaque image.
    if (!m.gardeDebut || c.temps_ms-m.gardeDebut>=10000u) { m.gardeDebut=c.temps_ms?c.temps_ms:1;m.gardeNombre=0; }
    if (m.gardeNombre>=6 || (m.gardeA && c.temps_ms-m.gardeA<100u)) return;
    ++m.gardeNombre;
    Jalonner("retablir siege");
    if (arrache) Jeu("CLEAR_PED_TASKS_IMMEDIATELY",c.moi.lo,c.moi.hi,false,false);
    if (!Quelquun(SurSiege(v,s))) Jeu("SET_PED_INTO_VEHICLE",c.moi.lo,c.moi.hi,v.lo,v.hi,s);
    if (!m.gardeA || c.temps_ms-m.gardeA>=1000u) Noter("hnh_siege_garde1160 arrache=%d",arrache ? 1 : 0);
    m.gardeA=c.temps_ms?c.temps_ms:1;
}
// Il veut monter : la voiture partagee la plus proche. L'envie dure quatre secondes : un refus, un message perdu ou une portiere bloquee ne
// l'obligent pas a appuyer de nouveau.
inline void Vouloir(Contexte& c,std::uint32_t numero) {
    auto& m=M();
    const V3 ici=Ou(c.moi);
    float loin=1000.f;
    if (!numero) for (std::uint32_t k=1;k<=HNH_VEHICULES;++k) {
        if (!m.registre.De(k) || m.copies[k].detruite || !Vivant(c.vehicule[k])) continue;
        const float milieu=Long(Moins(Ou(c.vehicule[k]),ici));
        if (!(milieu<16.f)) continue;
        const float d=DistanceCarrosserie(c.vehicule[k],ici);
        if ((milieu<6.f || d<3.5f) && d<loin) { loin=d;numero=k; }
    }
    if (!numero) { m.assises[c.ma_place].Trace(c.temps_ms,6);return; }
    const bool maj=c.enfoncee && (c.enfoncee(0x10) || c.enfoncee(0xA0) || c.enfoncee(0xA1));
    m.envie={numero,c.temps_ms,0,0u,maj};
}
// Une place de cette voiture : une vide d'abord, la plus proche ; sinon celle d'un passant, qui la laissera. Jamais le volant, jamais la place d'un
// personnage de mission, et celle a cote d'un conducteur en mission seulement s'il n'y en a pas d'autre.
inline void Tenter(Contexte& c,const Ref& enCours) {
    auto& m=M();
    auto& w=m.envie;
    const auto t=c.temps_ms;
    const int moi=static_cast<int>(c.ma_place);
    const auto finie=[&](unsigned raison) { m.assises[moi].Trace(t,7);Refus(t,raison);w={}; };
    if (Quelquun(enCours) && !Meme(enCours,c.vehicule[w.numero])) { w={};return; }  // il monte dans une autre
    if (t-w.depuis>=kEnvieMs || w.essais>=kEnvies) return finie(10);
    const Ref v=c.vehicule[w.numero];
    const Fiche* const f=m.registre.De(w.numero);
    if (!f || !Vivant(v)) return finie(12);
    if (m.copies[w.numero].detruite || !PeutMonter(c.moi,v)) return finie(5);
    const V3 ici=Ou(c.moi);
    if (JeVise() || DistanceCarrosserie(v,ici)>7.f) return finie(12);
    const auto vit=VitesseDe(v);
    if (!Fini(vit) || Long(vit)>kAllureMax) return;  // trop vite : des qu'elle ralentit
    const Quat q=Orientation(v);
    const V3 d=Moins(ici,Ou(v));
    const int places=Passagers(v), conducteur=f->Conducteur();
    const bool mission=conducteur>=0 && (c.etat[conducteur].drapeaux & HNH_EN_MISSION);
    for (const bool passants : {false,true}) for (const int depuis : {mission ? 1 : 0, 0}) {
        const int siege=SiegeProche(Scalaire(d,Droite(q)),Scalaire(d,Devant(q)),places,false,[&](int s) {
            if (s<depuis || !f->Libre(s) || (w.rates>>s & 1u)) return false;
            const Ref la=SurSiege(v,s);
            return !Quelquun(la) || (passants && Passant(c,la));
        });
        if (siege==kAucunSiege) continue;
        ++w.essais;
        return Demander(c,v,w.numero,siege,w.direct ? Bouge::kPassagerDirect : Bouge::kOui);
    }
    finie(14);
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
    if (EpaveOuMort(c, v, inscrit)) return;
    if (Quelquun(v) && hnh_online::monde::EstUneCopie(v)) hnh_online::monde::Prendre(c, v);  // j'y monte : la foule ne la conduit plus
    if (!c.enfoncee || !Meme(m.changement.voiture,v) || !Meme(m.changement.ped,c.moi) || t-m.changement.depuis>=1600u)
        m.changement={};
    if (touche && Vivant(v) && !m.entree.numero && !JeVise()) {
        const bool maj=c.enfoncee(0x10) || c.enfoncee(0xA0) || c.enfoncee(0xA1);
        m.changement={c.moi,v,t,maj};
    }
    bool passager=false;
    const auto protege=inscrit && !m.entree.numero ? 0u : PorteProtegee(c,v,passager);
    if ((passager || (touche && !Quelquun(v))) && !m.entree.numero && !JeVise()) Vouloir(c, passager ? protege : 0u);
    if (EnTrainDeMonter(c,v)) return;
    if (Quelquun(m.aReprendre)) {
        const int s=m.placeAttendue;
        const Ref w=m.aReprendre;
        m.aReprendre={};
        if (t-m.assisA<kReponseMs && Meme(v,w) && Vivant(v) && inscrit && inscrit->numero==Lequel(c,v) && inscrit->SiegeDe(moi)==s &&
                s>=kVolant && s<Passagers(v) && PeutMonter(c.moi,v)) {
            const Ref la=SurSiege(v,s);
            if (!Quelquun(la)) { Ecarter(c.moi,v); Asseoir(c.moi,v,s,"asseoir joueur"); }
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
        m.envie={};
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
        // Son conducteur vient de partir ou de planter : l'hote a d'abord le temps de la decrire, sinon un passager passerait pour le conducteur.
        const bool oubliee = moi && ici && volant == kPersonne && t - f->accordeA >= kOublieeMs && t - f->foiDepuis >= kOublieeMs &&
                             t - m.copies[numero].decrite >= kOublieeMs &&
                             (!m.presenteeA || t - m.presenteeA >= kRepresenterMs);
        if (oubliee) m.presenteeA = t;
        const bool presente = numero ? oubliee || (volant == moi && t - f->accordeA < kPresenterMs) : !Souvenir(c);
        const int siege = libre && (conduit || presente) ? kVolant : assis;
        if (ici && inscrit->SiegeDe(moi) == siege) return;
        if (!PeutMonter(c.moi,v)) { m.changement={}; return; }
        const int autre = f ? f->Occupant(siege) : kPersonne;
        // Je la conduis, et l'hote connait ce numero a plus de trente metres d'ici, garee, ou conduite par un autre : j'ai demarre avant sa reponse, et il
        // refusera toujours (Registre::Juger). Apres trois refus la mienne prend un numero a moi, et l'autre garde le sien. Sinon personne ne me voyait
        // plus conduire, jusqu'a la fin de la partie.
        if (!ici && assis == kVolant && f && m.refuseN == numero && m.refuseFois >= 3 && f->Ailleurs(Annonce(c, v), Ou(v)))
            return Demander(c, v, 0, kVolant, Bouge::kNon);
        if (autre == kPersonne || autre == moi) return Demander(c, v, numero, siege, Bouge::kNon);
        // Ce siege est a un autre joueur (nous y sommes montes en meme temps) : le mien s'il m'en reste un, sinon un libre, sinon dehors.
        // Le volant d'un autre n'est donc jamais annonce comme le mien, meme si ce jeu m'y a mis.
        m.demandeA = t;
        if (ici) {
            const int s=inscrit->SiegeDe(moi);
            const Ref la=s>=kVolant && s<passagers ? SurSiege(v,s) : Ref{};
            if (s>=kVolant && s<passagers && !Quelquun(la)) {
                Ecarter(c.moi,v);
                Asseoir(c.moi,v,s,"asseoir joueur");
            } else if (Quelquun(la) && !Meme(la,c.moi) && !Etranger(c,la)) {
                // Nos places sont echangees ici : la copie d'un ami tient la mienne, et moi la sienne. Chacun attendait l'autre pour toujours. Elle
                // descend, je reprends ma place, et elle se rassied a la sienne.
                if (!Meme(m.echange,la) || t-m.echangeA>2*kSortieMs) { m.echange=la;m.echangeA=t; }  // un echange d'avant ne compte plus
                else if (t-m.echangeA>=kSortieMs && PeutSortir(la)) { m.echangeA=t;Sortir(la,"sortir ami"); }  // jamais a un mort
            }
            return;
        }
        for (int s = 0; s < std::min(passagers, kSieges - 1); ++s) if (f->Libre(s) && !Etranger(c, SurSiege(v, s))) return Demander(c, v, numero, s, Bouge::kSiDedans);
        // Plus de place pour moi : dehors. Un ordre toutes les deux secondes, pas plus : chacun fait recommencer la sortie, et je ne sortais jamais.
        if (Meme(m.sortieDe, v) && t - m.sortieA < kSortieMs) return;
        m.sortieDe = v; m.sortieA = t;
        return Sortir(c.moi,"sortir joueur");
    }
    m.sortieDe = {};
    if (attend) return;
    if (inscrit) {  // descendu, meme si le jeu annonce encore la voiture pendant l'animation
        if (!m.sansSiegeDepuis) m.sansSiegeDepuis=t ? t : 1;
        if (Quelquun(m.placeConfirmee) && Meme(m.placeConfirmee,c.vehicule[inscrit->numero])) {
            if (t-m.sansSiegeDepuis<120u) return; // une lecture manquante n'est pas une sortie
        } else if (t-m.assisA<kEvenementMs) return;
        m.placeConfirmee={}; m.changement={}; m.sansSiegeDepuis=0;
        m.demandeA = t;
        if (!Redescendre(c, inscrit->numero, kAucunSiege) && ++m.ratees < 8) return;
        m.ratees = 0;
        m.registre.Descendre(moi, t);
        m.assises[moi].Trace(t,8);
        return;
    }
    m.placeConfirmee={}; m.sansSiegeDepuis=0;
    if (m.envie.numero) Tenter(c, v);
}
// Les autres, chacun sur le siège accordé. Une réservation n'est pas la preuve
// que le moteur a effectivement assis la copie. Confirmer et borner les reprises.
inline void AsseoirLesAutres(Contexte& c) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    // Les conducteurs d'abord : tant que le volant est vide ici, le jeu y glisse un passager.
    for (const bool volant : {true,false}) for (std::uint32_t j = 0; j < HNH_JOUEURS; ++j) {
        const Fiche* const f = m.registre.OuEstAssis(static_cast<int>(j));
        if ((f && f->Conducteur() == static_cast<int>(j)) != volant) continue;
        const std::uint32_t n = f ? f->numero : 0;
        if (j == c.ma_place) { c.assis[j] = n; continue; }
        Assise& a = m.assises[j];
        const bool auLoin = CopieLoin(j);  // aucun ordre
        if (Quelquun(a.ped) && !Meme(a.ped,c.pantin[j])) {
            // Il est parti, ou mort, au loin : « pantins » a rendu sa copie simplifiee au jeu, assise. Un passant tient donc le volant d'une voiture
            // partagee, et il partirait avec : elle lui est laissee, et une autre nait a sa place.
            // Celle ou il est assis : au loin, elle a pu ne jamais monter dans la derniere.
            const auto la=Lequel(c,SaVoiture(a.ped));
            if (la &&
                std::none_of(m.laissees.begin(),m.laissees.end(),[&a](const auto& l) { return Quelquun(l.ped) && Meme(l.ped,a.ped); })) m.copies[la].remplacer=true;
            a.ped={};
        }
        // Une epave n'a plus de places, et une voiture a replacer se vide d'abord : ceux qui y sont en sortent, comme si la copie n'etait plus la.
        const bool aReplacer = n && m.copies[n].replacerA;
        const Ref ped = c.pantin[j], v = n && !m.copies[n].detruite && !aReplacer ? c.vehicule[n] : Ref{};
        if (!Vivant(v)) {  // copie absente ou déjà rendue au jeu
            if (n) a.Trace(t,6);
            if (a.numero) {
                if(!n) a.Trace(t,8);
                a.placeVue=a.aVerifier=false;a.physique=kAucunSiege;
                // Celle ou elle est vraiment : au loin, elle a pu ne jamais monter dans la derniere.
                if (const Ref dedans=SaVoiture(ped); auLoin && Quelquun(dedans)) a.derniereVoiture=dedans;
                // Un etat peut etre le premier a signaler la sortie apres une coupure.
                // N'envoyer qu'un ordre, jamais sur mon personnage ni sur un autre vehicule.
                const Ref avant=a.derniereVoiture;
                if (Meme(ped,a.ped) && !Meme(ped,c.moi) && !a.sort && !auLoin && Vivant(avant) && PeutSortir(ped)) {
                    if (a.monte) AnnulerPorte(ped,avant);
                    if (Meme(SaVoiture(ped),avant)) Sortir(ped,"sortir ami");
                }
                a.numero=0; a.monte=false;
                a.sort=true; a.sortiA=auLoin ? t-kSortieMs : t;  // des qu'elle sera pres
                a.oublieeA=0;
            } else if (!n && !a.sort && t-a.regardeA>=250u) {
                // Il est a pied, et sa copie est assise ici dans une voiture que plus personne ne suit : elle en descend, comme les autres.
                a.regardeA=t;
                const bool aPied=Vivant(ped) && !Meme(ped,c.moi) && c.frais[j] && !c.etat[j].vehicule &&
                    (c.etat[j].drapeaux&(HNH_VIVANT|HNH_ENTRE|HNH_SORT))==HNH_VIVANT;
                const Ref dedans=aPied ? SaVoiture(ped) : Ref{};
                if (!Quelquun(dedans)) a.oublieeA=0;
                else if (!a.oublieeA) a.oublieeA=t?t:1;
                else if (t-a.oublieeA>=1500u) { a.ped=ped;a.derniereVoiture=dedans;a.sort=true;a.sortiA=t-kSortieMs;a.oublieeA=0; }
            }
            // il ouvre la portiere : tant qu'il est encore dedans, personne d'autre ne lui donne d'ordre
            if (a.sort) {
                if (!Meme(a.ped,ped) || !Vivant(a.derniereVoiture) || !Meme(SaVoiture(ped),a.derniereVoiture) ||
                    (c.frais[j] && !c.etat[j].vehicule && (c.etat[j].drapeaux & HNH_VIVANT) && Vivant(ped) &&
                     Jeu<bool>("IS_PED_DEAD_OR_DYING",ped.lo,ped.hi,true))) {
                    a.sort=false; a.derniereVoiture={};
                } else if (auLoin) {
                    // Simplifiee : elle attend, assise. Il lui en faut une neuve si l'ami est pres de moi, ou si sa voiture n'est plus a nous ; et une
                    // voiture a replacer, que personne ne peut vider, part avec elle : une autre nait a la bonne place.
                    if (Renaitre(c,j,aReplacer || !Lequel(c,a.derniereVoiture))) {
                        a.sort=false; a.derniereVoiture={};
                        if (aReplacer) m.copies[n].remplacer=true;
                    }
                } else if (t-a.sortiA>=kSortieMs && !Meme(ped,c.moi) && PeutSortir(ped)) {
                    // Les ordres de marche restent suspendus tant que la copie est
                    // assise. Une sortie refusee par une portiere peut etre retentee.
                    Sortir(ped,"sortir ami");
                    a.sortiA=t;
                }
            }
            if (!a.sort) c.assis[j] = aReplacer ? n : 0;  // elle revient tout de suite : personne ne le fait marcher entre-temps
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
            a.conducteurA=a.passantA=0;a.passants=0;
        }
        if (auLoin) {
            if (a.placeVue && t-a.relireA<160u) continue;
            // La voiture d'ici en remplace peut-etre une plus grande : il y est alors a une autre place, et la sienne n'existe pas.
            const int la=a.physique>=0 ? a.physique : s;
            if (la<Passagers(v) && Meme(SurSiege(v,la),ped)) { a.Confirmer(t,la);a.relireA=t;continue; }
            a.monte=a.placeVue=a.aVerifier=false;a.stableDepuis=t;
            a.Trace(t,6);
            Renaitre(c,j);
            continue;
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
            // Elle est encore loin de sa place : vide, elle peut y etre remise d'un coup. Occupee, plus jamais. Une seconde et demie au plus.
            // Pareil si sa place n'est pas encore la ou il est (AvecLui) : trois secondes au plus.
            if(!a.placeVue && !a.monte && (copie.perdueDepuis ? t-copie.perdueDepuis<1500u : t-a.stableDepuis<3000u && !AvecLui(c,static_cast<int>(j),Ou(v)))) continue;
            // Toujours la-bas, parce que sa place est sous mes yeux : l'y asseoir l'emmenerait avec elle. Elle est laissee au jeu, une neuve nait ici.
            // Pas une voiture de ce monde : elle y resterait, et il y en aurait deux.
            if(copie.faite && !a.placeVue && !a.monte && !AvecLui(c,static_cast<int>(j),Ou(v)) && (!m.refaiteA[n] || t-m.refaiteA[n]>=15000u)) {
                bool vide=true;
                for(int k=kVolant;k<Passagers(v) && vide;++k) vide=!Quelquun(SurSiege(v,k));
                if(vide) { m.refaiteA[n]=t?t:1;m.copies[n].remplacer=true;continue; }
            }
            const auto ancienne=SaVoiture(ped);
            if(Quelquun(ancienne) && !Meme(ancienne,v)) {
                // Après un changement direct de voiture, la copie peut encore
                // être assise dans la précédente. Attendre la fin de sa sortie.
                if(!Meme(a.aQuitter,ancienne)) {
                    a.aQuitter=ancienne;a.vueDansAutre=t;a.sortieDemandee=0;
                } else if(t-a.vueDansAutre>=180u && (!a.sortieDemandee || t-a.sortieDemandee>=kSortieMs) &&
                          PeutSortir(ped) && Meme(SaVoiture(ped),ancienne) && !EntreEncore(ped)) {
                    a.sortieDemandee=t;
                    Sortir(ped,"sortir ami");
                }
                continue;
            }
            if(Quelquun(a.aQuitter)) {
                a.aQuitter={};a.essais=0;a.stableDepuis=t;
                continue;
            }
        }
        // Un passager attend que la copie du conducteur soit assise, deux secondes au plus.
        if (s!=kVolant && !a.placeVue && !a.monte && Quelquun(ped) && ConducteurAttendu(c,*f,v)) {
            if(!a.conducteurA) a.conducteurA=t?t:1;
            if(t-a.conducteurA<kConducteurMs) continue;
        }
        if (a.monte) {
            if (Meme(ped,c.moi) || !PeutMonter(ped,v)) { a.monte=false; continue; }
            if (Vivant(ped) && s>=0 && s<Passagers(v) && Meme(SurSiege(v,s),ped)) {
                a.Confirmer(t,s);a.relireA=t;
                continue;
            }
            // Si la porte est déjà partie avec la voiture et que le jeu ne
            // joue plus l'entrée, ne pas laisser la copie au bord de la route.
            const auto& pose=c.etat[j];
            const bool abandon=t-a.quand>=650u && c.frais[j] && pose.vehicule==n && pose.siege==s &&
                !(pose.drapeaux&(HNH_ENTRE|HNH_SORT)) && !Quelquun(SaVoiture(ped)) &&
                !APortee(Ou(ped),Ou(v),6.5f) && !EntreEncore(ped);
            const auto vit=VitesseDe(v);
            const bool partie=t-a.quand>=300u && Long(vit)>kAllureDirecte+1.f;
            if (!abandon && !partie && t-a.quand<kPorteMs && Vivant(ped) && s>=0 && s<Passagers(v) && !Quelquun(SurSiege(v,s))) {
                Ecarter(ped,v);
                continue;
            }
            // Deux secondes et demie sans aboutir, ou la voiture roule : il est pose directement a sa place, jamais laisse debout a cote.
            AnnulerPorte(ped,v);
            a.monte=false;a.Trace(t,7);
            if(ModeStable()) continue;  // la mise en place attend l'image suivante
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
        // Un passant tient cette place : il en descend, comme lors d'un vol. Trois ordres au plus ; un personnage de mission, jamais.
        const bool passant=existe && a.passants<4 && Passant(c,ici);
        if (passant) {
            if (!a.passantA || t-a.passantA>=kSortieMs) {
                a.passantA=t?t:1;
                if (++a.passants<4) Sortir(ici,"sortir passant");
            }
            continue;
        }
        if (existe && Etranger(c,ici) && !EstEntier(ici)) continue;  // simplifie : ni ordre, ni question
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
                    Sortir(ped,"sortir ami");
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
            if ((Quelquun(actuellement) && !Meme(actuellement,v)) || EntreEncore(ped)) {
                ++m.attentes;
                continue;
            }
        } else if (!Quelquun(actuellement) && EstEntier(ped)) Jeu("CLEAR_PED_TASKS_IMMEDIATELY",ped.lo,ped.hi,false,false);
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
// Prise a la circulation : chez celui qui l'a volee, ses passants se sont enfuis. Ici aussi, ceux de la copie descendent, quatre ordres au plus.
inline void Vider(Contexte& c) {
    auto& m=M();
    for (std::uint32_t n=1;n<=HNH_VEHICULES;++n) {
        auto& k=m.copies[n];
        if (k.vider<=0 || (k.viderA && c.temps_ms-k.viderA<kSortieMs)) continue;
        const Ref v=c.vehicule[n];
        if (!Vivant(v)) { k.vider=0;continue; }
        k.viderA=c.temps_ms?c.temps_ms:1;
        int restent=0;
        bool plusTard=false;  // un passant simplifie, au loin : il descendra quand il sera entier
        for(int s=kVolant;s<Passagers(v);++s) {
            const Ref la=SurSiege(v,s);
            if (Etranger(c,la) && !EstEntier(la)) plusTard=true;
            else if (Passant(c,la)) { ++restent;Sortir(la,"sortir passant"); }
        }
        if (!plusTard) { k.vider=restent ? k.vider-1 : 0;k.viderLoin=0; }
        else if (!k.viderLoin) k.viderLoin=k.viderA;
        else if (c.temps_ms-k.viderLoin>5000u) k.remplacer=true;  // il l'a emmenee trop loin : elle lui est laissee, une autre nait a la bonne place
    }
}
// Detruite chez celui qui la conduit, ou ici : plus personne dedans, puis elle est rendue au jeu, vide. La mienne aussi : je n'y suis plus chez moi.
inline void Evacuer(Contexte& c) {
    auto& m=M();
    for (std::uint32_t n=1;n<=HNH_VEHICULES;++n) {
        auto& k=m.copies[n];
        const Ref v=c.vehicule[n];
        if (k.remplacer) {
            k.remplacer=false;
            if (Quelquun(v) && !Meme(SaVoiture(c.moi),v)) { Noter("hnh_veh1160 etape=remplacer");Rendre(c,n);continue; }
        }
        if (!k.detruite || !Quelquun(v)) continue;
        if (!k.detruiteA) { k.detruiteA=c.temps_ms?c.temps_ms:1;Exclusif(c,n); }
        const auto depuis=c.temps_ms-k.detruiteA;
        const bool dedans=Meme(SaVoiture(c.moi),v);
        bool vide=!dedans;
        for (std::uint32_t j=0;j<HNH_JOUEURS && vide;++j) vide=j==c.ma_place || !Meme(m.assises[j].derniereVoiture,v) || !m.assises[j].sort;
        if (depuis<300u || (!vide && depuis<6000u)) continue;
        if (dedans) m.epaveRendue=v;
        Rendre(c,n);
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
        const auto la=[](const char* n) { return shvi::native_exists(std::string_view(n)) != 0; };
        m.placesParModele=la("GET_VEHICLE_MODEL_NUMBER_OF_SEATS");
        // HNH_VOITURES_1160=0 : sans les trois fonctions jamais essayees dans notre jeu avant la 1.16, comme si ce jeu ne les avait pas.
        const bool neuves=Niveau("HNH_VOITURES_1160",1,1)>0;
        m.conducteurExclusif=neuves && la("SET_VEHICLE_EXCLUSIVE_DRIVER");
        m.volants=neuves;
        m.gardeEjection=la("IS_PED_JACKING");
        m.gardeTache=la("GET_IS_TASK_ACTIVE");
        m.dimensions=la("GET_MODEL_DIMENSIONS");
        m.deMission=la("IS_ENTITY_A_MISSION_ENTITY");
        m.deGroupe=la("IS_PED_IN_GROUP");
        m.aLEcran=la("IS_ENTITY_ON_SCREEN");
        m.reveil=neuves && la("ACTIVATE_PHYSICS");
        m.chargerLoin=neuves && la("SET_ENTITY_LOAD_COLLISION_FLAG");
        if (!m.conducteurExclusif) Noter("vehicules : pas de conducteur exclusif dans ce jeu, seule la garde du siege protege");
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
    M().maintenant = c.temps_ms;
    if (std::any_of(M().orphelines.begin(), M().orphelines.end(), [](const Attente& o) { return o.epingle != 0; }) ||
        std::any_of(M().retenues.begin(), M().retenues.end(), [](const Retenue& r) { return Quelquun(r.ref); })) finir(c.temps_ms);
    if (!Pret(c)) return;
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    m.moi = c.moi;
    m.ici = &c;
    GarderAssise() = &GarderLaissee;
    Jauger(c);
    RangerLaissees(c);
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
        if(m.demandes || m.accords || m.refus || m.directs || m.doublons)
            Noter("hnh_sieges1160 demandes=%u accords=%u refus=%u direct=%u doublons=%u",m.demandes,m.accords,m.refus,m.directs,m.doublons);
        m.demandes=m.accords=m.refus=m.directs=0;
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
            if (f && !(m.assises[j].monte && t-m.assises[j].quand<kPorteMs)) m.registre.Descendre(k,t);
        } else if (!f || f->numero!=e.vehicule || f->SiegeDe(k)!=e.siege) {
            // Un etat interpole anterieur a l'accord ne peut pas retirer sa place a un autre joueur.
            const auto* cible=m.registre.De(e.vehicule);
            if (!cible || cible->Libre(e.siege) || cible->Occupant(e.siege)==k) m.registre.Asseoir(k,e.vehicule,e.siege,t);
        }
    }
    for (std::uint32_t k = 1; k <= HNH_VEHICULES; ++k) if (Quelquun(c.vehicule[k]) && (!Vivant(c.vehicule[k]) || UneAutre(m.copies[k], c.vehicule[k]))) {
        // Retiree jeune par le jeu, elle garde une case pour toujours dans sa table de cent : elle ne renait pas a la chaine (Creer).
        auto& p = m.pertes[k];
        p = m.copies[k].faite && t - m.copies[k].naissance < 20000u ? Memoire::Perte{p.combien + 1, t} : Memoire::Perte{};
        c.vehicule[k] = {};
        m.copies[k] = Copie{};
    }
    FinirCreation(c);
    Contacts(c);
    // Pendant la montee, eviter les contacts entre les pantins repliques et les portieres, meme sur le PC conducteur.
    if (m.collisionParPaire) for (std::uint32_t k=1;k<=HNH_VEHICULES;++k) {
        const auto* f=m.registre.De(k);
        if (!f || (f->Vide() && t-f->accordeA>=1200) || !Quelquun(c.vehicule[k])) continue;
        if (ProtegerPortieres(c,c.vehicule[k],*f,f->pos)) m.copies[k].approcht=t;
    }
    for (std::uint32_t k=1;k<=HNH_VEHICULES;++k) Exclusif(c,k);
    GarderMaPlace(c);
    const V3 ici = Ou(c.moi);
    m.recus.resize(HNH_VEHICULES);
    const int n = c.api->lire_vehicules ? std::clamp(c.api->lire_vehicules(m.recus.data(), HNH_VEHICULES), 0, static_cast<int>(HNH_VEHICULES)) : 0;
    std::array<const HnhVehicule*, HNH_VEHICULES> manquent{};
    int combien = 0;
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
        Fiche* const la = m.registre.De(e.numero);
        if (!la) continue;
        la->detruite = (e.drapeaux & 16) != 0;
        if (Quelquun(c.vehicule[e.numero])) {
            // Je viens d'en prendre le volant, et l'hote ne l'a pas encore dit : rien ne la tire sous moi.
            const bool sousMoi = Meme(SurSiege(c.vehicule[e.numero], kVolant), c.moi) && !la->detruite;
            if (!sousMoi && la->foi != static_cast<int>(c.ma_place) && Croire(*la, e, t)) FaireSuivre(c, e, c.vehicule[e.numero]);
        } else if (Long(Moins(la->pos, ici)) < kPorteeM && !(e.drapeaux & 16) && e.numero != Souvenir(c)) manquent[combien++] = &e;  // l'hote aussi : il en repond, et il ne l'a plus
    }
    // Celles qu'il faut faire naitre : d'abord celles ou quelqu'un est assis, puis la plus proche. Une seule a la fois. Celle dont la place est prise
    // passe apres les autres pendant dix secondes : la plus proche, bloquee, les empechait toutes de naitre.
    std::sort(manquent.begin(), manquent.begin() + combien, [&](const HnhVehicule* a, const HnhVehicule* b) {
        const auto ordre = [&](const HnhVehicule* e) {
            const Fiche* f = m.registre.De(e->numero);
            const auto bloquee = m.copies[e->numero].encombreA;
            return Long(Moins(De(e->pos), ici)) + (f && !f->Vide() ? 0.f : 1000.f) + (bloquee && t - bloquee < 10000u ? 10000.f : 0.f);
        };
        return ordre(a) < ordre(b);
    });
    for (int i = 0; i < combien; ++i) Creer(c, *manquent[static_cast<std::size_t>(i)]);
    MoiEtMaVoiture(c);
    for (std::uint32_t k = 1; k <= HNH_VEHICULES; ++k) {
        Fiche* f = m.registre.De(k);
        if (!f || f->foi != static_cast<int>(c.ma_place) || !Quelquun(c.vehicule[k])) continue;
        if (m.copies[k].detruite && !f->detruite) continue;  // detruite ici seulement : je n'en dis rien, une neuve va la remplacer
        f->pos = Ou(c.vehicule[k]);
        Dire(c, *f, c.vehicule[k]);
    }
    AsseoirLesAutres(c);
    Vider(c);
    Evacuer(c);
    if (t - m.menage < 1000) return;
    m.menage = t;
    for (std::uint32_t k = 1; k <= HNH_VEHICULES; ++k) {
        if (!Quelquun(c.vehicule[k])) continue;
        // Une epave dont plus personne ne parle : elle n'est plus a nous.
        if (const Fiche* f = m.registre.De(k); f && f->detruite && f->Vide() && t - m.copies[k].decrite > 3000u) m.copies[k].detruite = true;
        // trop loin de moi : la copie s'en va, elle reviendra avec les etats
        if (m.copies[k].faite && Long(Moins(Ou(c.vehicule[k]), ici)) > kTropLoinM && !Meme(SaVoiture(c.moi), c.vehicule[k])) Rendre(c, k);
    }
}

inline void evenement(Contexte& c, const HnhEvenement& e) {
    if (!Pret(c) || e.de >= HNH_JOUEURS) return;
    Memoire& m = M();
    const bool moi = e.de == c.ma_place;
    const std::uint32_t t = m.maintenant = c.temps_ms;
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
            if (m.assises[e.de].monte && f && !CopieLoin(e.de)) AnnulerPorte(c.pantin[e.de],c.vehicule[f->numero]);
        }
        m.registre.Descendre(static_cast<int>(e.de), t);
        m.assises[e.de].evenementA = t;
        const Ref p = c.pantin[e.de];
        if (e.sorte==HNH_EV_DESCENDRE && e.numero && e.numero<=HNH_VEHICULES && !Meme(p,c.moi)) {
            auto& a=m.assises[e.de];
            const Ref v=c.vehicule[e.numero];
            if (!a.sort && !CopieLoin(e.de) && Vivant(v) && PeutSortir(p) && Meme(SaVoiture(p),v)) {
                Sortir(p,"sortir ami");
                a.sort=true; a.sortiA=t;
            }
        }
        if (e.numero<=HNH_VEHICULES) Exclusif(c,e.numero);  // son volant se libere tout de suite
    } else if (e.sorte == HNH_EV_ARRIVEE && !moi) m.assises[e.de] = Assise{};  // ses etats diront ou il est
}

inline void tout_retirer(Contexte& c) {
    Memoire& m = M();
    m.maintenant = c.temps_ms;
    Ref souvenir = m.souvenir;
    std::uint32_t numero = m.souvenirNumero;
    if (m.verifie > 0 && shvi::api()) {
        const Ref v = SaVoiture(c.moi);
        const int moi = static_cast<int>(c.ma_place);
        if (const std::uint32_t n = Quelquun(v) ? Lequel(c, v) : 0) { souvenir = v; numero = n; }
        // Une autre sauvegarde s'est chargee : je n'y suis plus, et les autres me croient encore au volant.
        else if (const Fiche* const f = m.registre.OuEstAssis(moi); f && c.api && c.presents) Redescendre(c, f->numero, kAucunSiege);
        Abandonner(c.temps_ms);
        for (std::uint32_t k = 1; k <= HNH_VEHICULES; ++k) Rendre(c, k);
        RangerLaissees(c, true);
    }
    for (Ref& r : c.vehicule) r = {};
    for (std::uint32_t& a : c.assis) a = 0;
    const auto orphelines = m.orphelines;
    const auto retenues = m.retenues;
    const auto laissees = m.laissees;
    const bool placesParModele = m.placesParModele;
    m = Memoire{};
    m.orphelines = orphelines;
    m.retenues = retenues;
    m.laissees = laissees;
    m.placesParModele = placesParModele;  // celles qui restent a rendre se lisent comme avant : sinon, un siege qui n'existe pas serait lu
    m.souvenir = souvenir;
    m.souvenirNumero = numero;
}

}  // namespace hnh_online::vehicules

#include "hnh_online_monde.hpp"  // apres : il peut se servir de ce morceau
