// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : la circulation commune, 1.17. hnh_online_monde.hpp dit quelles voitures de la foule existent. Ici, ou est chacune en ce moment (LaVraie ;
// hnh_online_fidele.hpp y tient la copie), et tout ce qu'une voiture PORTE : chocs, vitres, pneus, portes, fumee, feu, epave, sirene, phares, couleur.
//
//   Le maitre LIT la vraie (Decrire) et range son etat dans la liste qu'il envoie deja : `sante` = carrosserie, `arme` = le masque d'en bas,
//   `habit` = sa version (couleur et pieces), `tangage` et `roulis`. Aucun octet de plus sur le reseau tant que rien ne change.
//   Les autres POSENT la difference sur leur copie (Habiller), un ordre ou deux par image, jamais avant que le jeu ait fini de la faire naitre.
//   Un joueur qui abime ou percute sa copie le DEMANDE au maitre (famille HD, a lui seul) : la vraie le recoit une fois (Appliquer), avec la vitesse que
//   le choc a donnee a la copie, et la liste le montre a tous.
//   Une copie n'est abimee que par le joueur de ce PC : elle ne s'use pas toute seule, et elle ne saute que quand la vraie a saute.
//
// Lu dans le programme du jeu 1.0.2.1 (1794606036), hors jeu : HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY (0x20844c0) rend zero si l'entite n'a pas le morceau
// qu'elle lit, donc elle se demande aussi d'une voiture ; les noms des deux fonctions « helicoptere » et « avion » viennent de leur rang alphabetique.
#pragma once
#include "hnh_online_contexte.hpp"
#include "hnh_online_degats.hpp"
#include "hnh_online_fidele.hpp"
#include "hnh_online_registre.hpp"
#include "hnh_online_tables.hpp"

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <utility>

namespace hnh_online::circulation {

using Ref = shvi_entity_ref;
using registre::Jeu;
using registre::Meme;
using registre::Point;
using registre::Quelquun;
using degats::Etat;

inline constexpr float kTour = 6.2831853f, kEnRad = 0.017453292f, kEnDeg = 57.29578f;
inline constexpr float kFrappeM = 60, kFrappeLoinM = 150;    // mes coups sur une copie : cherches quatre fois par seconde, puis une
inline constexpr float kSouffleM = 20;                       // une epave que je n'ai pas vue sauter ne nait pas plus pres que cela de moi
inline constexpr std::uint32_t kDemandeMs = 250, kReponseMs = 2500, kRefaireMs = 5000;

// ------------------------------------------------------------------ ce que ce jeu sait faire
struct Fonctions {
    bool version = false, peindre = false, angles = false, ancre = false, bateau = false, helico = false, avion = false, exploser = false, prive = false;
    bool parQui = false, oublier = false, phares = false, heure = false, paire = false, relire = false;
};
inline constexpr const char* kPeindre = "_0x6641A3E95C5A9BCF";   // (voiture, version) : la pose si elle est de ce modele (hnh_garage.hpp s'en sert)
inline constexpr const char* kHelico = "_0x6241EB3F464A92E9";    // IS_THIS_MODEL_A_HELI ; hnh_online_vehicules.hpp s'en sert deja
inline constexpr const char* kAvion = "_0x535078529427C5E3";     // IS_THIS_MODEL_A_PLANE
inline Fonctions& F() {
    static const auto chercher = [] {
        Fonctions f;
        f.version = registre::La("HNH_GARAGE_VERSION"), f.peindre = registre::La(kPeindre), f.angles = registre::La("GET_ENTITY_ROTATION");
        f.ancre = registre::La("SET_BOAT_ANCHOR"), f.bateau = registre::La("IS_THIS_MODEL_A_BOAT"), f.helico = registre::La(kHelico), f.avion = registre::La(kAvion);
        f.exploser = registre::La("EXPLODE_VEHICLE"), f.prive = registre::La("SET_ENTITY_ONLY_DAMAGED_BY_PLAYER");
        f.parQui = registre::La("HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY"), f.oublier = registre::La("CLEAR_ENTITY_LAST_DAMAGE_ENTITY");
        f.phares = registre::La("SET_VEHICLE_LIGHTS"), f.heure = registre::La("GET_CLOCK_HOURS"), f.paire = registre::La("SET_ENTITY_NO_COLLISION_ENTITY");
        return f;
    };
    static Fonctions f = chercher();
    if (f.relire) f = chercher();
    return f;
}
inline bool Permis(const char* variable) { const char* v = std::getenv(variable); return !v || std::strcmp(v, "0") != 0; }
// HNH_CONDUCTEURS_LOIN=1 : quelqu'un nait aussi au volant a plus de 80 m. Sans lui, comme en 1.16.0, sa voiture roule vide jusque-la : a cette distance cela ne
// se voit guere, personne ne l'a vu en jeu, et une voiture passe certains ordres a son conducteur, que le jeu a simplifie (rendus, relecture.md).
inline bool ConducteursAuLoin() { static const bool oui = [] { const char* v = std::getenv("HNH_CONDUCTEURS_LOIN"); return v && std::strcmp(v, "1") == 0; }(); return oui; }
// HNH_CIRCULATION=0 : comme avant, une copie ne porte rien (ni degats, ni feu, ni couleur, ni sirene) et rien ne se demande au maitre.
inline bool Habillees() { static const bool oui = Permis("HNH_CIRCULATION"); return oui; }
// HNH_CADENCE=0 : tout se redemande au jeu a chaque image, comme avant. Pour comparer, et si une voiture lointaine se voyait mal.
inline bool Menager() { static const bool oui = Permis("HNH_CADENCE"); return oui; }
// HNH_RUE_VOL=0 : l'hote ne donne plus telle quelle sa vraie voiture, avec son conducteur simplifie, a l'ami qui la prend au loin. Il en montre deux un moment.
inline bool Donnees() { static const bool oui = Permis("HNH_RUE_VOL"); return oui; }
// HNH_RUE_SEULE=0 : une voiture qui n'existe qu'ici arrete de nouveau celles que tout le monde voit.
inline bool Traversent() { static const bool oui = Permis("HNH_RUE_SEULE"); return oui; }
// HNH_CIRCULATION=2 : aussi les helicopteres et les avions de la foule. Sans lui ils restent a chacun, comme en 1.16.0 : en l'air, une copie qui vient de
// naitre ne peut pas attendre a l'arret que le jeu la finisse, et personne ne l'a encore vue en jeu.
inline bool Vols() { static const bool oui = [] { const char* v = std::getenv("HNH_CIRCULATION"); return v && std::strcmp(v, "2") == 0; }(); return oui; }

// Les corps et les voitures que tiennent tous les scripts du jeu ont une seule reserve, et pleine elle ARRETE le jeu (lu : 0xcb596a, puis 0xcb5a5b). Sa
// taille vient d'un fichier du jeu : elle se lit donc, comme la table des references. Combien de places libres ; -1 : inconnu, comme avant.
inline int& TenuesDEssai() { static int n = -1; return n; }
inline int TenuesLibres(int* places = nullptr) {
    if (TenuesDEssai() >= 0) return TenuesDEssai();
    static const std::uint64_t ou = tables::Designe(0xcb594d, 0x488B0D, 0x7bc4fd8);
    std::uint64_t reserve = 0;
    std::uint32_t n[2] = {};  // combien en tout, combien prises
    if (!ou || !tables::Lire(ou, reserve) || !tables::Lire(reserve + 0x0C, n) || !n[0] || n[0] > 0x1FFFE || n[1] > n[0]) return -1;
    if (places) *places = static_cast<int>(n[0]);
    return static_cast<int>(n[0] - n[1]);
}
inline constexpr int kTenuesDeReste = 48;  // a l'histoire, aux joueurs et a leurs voitures ; et un quart d'une grande reserve : en mission, nos copies restent
inline bool PeutTenir() { int places = 0; const int n = TenuesLibres(&places); return n < 0 || n >= std::max(kTenuesDeReste, places / 4); }

// ------------------------------------------------------------------ le masque : 32 bits, zero pour une voiture intacte (ou une 1.16.0 en face)
//   0-5 pneus creves | 6-7 libres | 8-15 vitres brisees | 16-21 portes arrachees | 22-27 portes ouvertes | 28-30 moteur use, de 0 a 7 | 31 elle brule
inline std::uint32_t Masque(const Etat& e) {
    const auto use = static_cast<std::uint32_t>((1000 - std::min<int>(e.moteur, 1000)) * 7 + 500) / 1000u;
    return (e.creves & 0x3Fu) | static_cast<std::uint32_t>(e.brisees) << 8 | (e.arrachees & 0x3Fu) << 16 | (e.ouvertes & 0x3Fu) << 22 | use << 28 |
           (e.feux & degats::kFlammes ? 1u << 31 : 0u);
}
inline Etat DuMasque(std::uint32_t arme, std::uint32_t sante, bool epave) {
    Etat e;
    e.caisse = static_cast<std::uint16_t>(std::min(sante, 1000u));
    e.creves = static_cast<std::uint8_t>(arme & 0x3Fu), e.brisees = static_cast<std::uint8_t>(arme >> 8);
    e.arrachees = static_cast<std::uint8_t>(arme >> 16 & 0x3Fu), e.ouvertes = static_cast<std::uint8_t>(arme >> 22 & 0x3Fu);
    const bool brule = (arme >> 31) != 0;
    // Au dernier cran sans flammes, il fume : a zero juste, la copie prendrait feu, et sauterait, avant la vraie.
    e.moteur = static_cast<std::uint16_t>(brule ? 0u : std::max(100u, 1000u - (arme >> 28 & 7u) * 1000u / 7u));
    e.feux = (brule ? degats::kFlammes : 0u) | (epave ? degats::kEpave : 0u);
    return e;
}

// Les angles du jeu : 0 inconnu, 1 radians, 2 degres. Le cap, lui, est toujours en radians : il tranche.
inline void Unite(int& unite, float z, float cap) {
    if (unite || std::fabs(z) <= 0.05f) return;
    if (std::fabs(std::remainder(z - cap, kTour)) < 0.02f) unite = 1;
    else if (std::fabs(std::remainder(z * kEnRad - cap, kTour)) < 0.02f) unite = 2;
}
struct Genre { bool bateau = false, vole = false, su = false; };

// ------------------------------------------------------------------ ou est la vraie, maintenant
// Une copie a peine nee n'est ni lancee ni tournee pendant une seconde et quatre dixiemes : le jeu finit de la construire, son conducteur s'assied. Les deux
// arrets du jeu du 31 decembre ont ceci en commun : une copie toute neuve, poussee (rendus\crash.md ; ce n'est pas une preuve). Elle n'attend pas pour autant :
// d'ici la, elle est posee a sa place, image apres image (monde::Guider).
inline constexpr std::uint32_t kElanMs = 1400;
struct Route { float cap = 0, allure = 0, tourne = 0, pousse = 0; std::uint32_t a = 0; bool su = false; };  // degres et m/s2, par seconde
inline void Suivre(Route& r, const HnhMonde& e) {
    const float allure = std::hypot(e.vitesse[0], e.vitesse[1]);
    const std::uint32_t dt = e.temps_ms - r.a;
    if (!r.su || dt > 1500) { r = Route{e.cap, allure, 0, 0, e.temps_ms, true}; return; }
    if (dt < 80) return;
    const float s = static_cast<float>(dt) / 1000.0f;
    r.tourne = std::clamp(0.4f * r.tourne + 0.6f * std::remainder(e.cap - r.cap, 360.0f) / s, -60.0f, 60.0f);
    r.pousse = std::clamp(0.5f * r.pousse + 0.5f * (allure - r.allure) / s, -6.0f, 4.0f);
    r.cap = e.cap, r.allure = allure, r.a = e.temps_ms;
}
struct La { float x = 0, y = 0, cap = 0, loin = 0, z = 0, va = 0, sens = 0; };  // ou, vers ou (degres), le chemin d'ici la ; sa vitesse, et vers ou elle va (radians)
// Dans `s` secondes, sur un arc de cercle, avec ce que le cap et l'allure ont change entre les dernieres nouvelles ; la hauteur suit la pente ou elle roule.
inline La Avance(const HnhMonde& e, const Route& r, float s) {
    const float plat = std::hypot(e.vitesse[0], e.vitesse[1]);
    float allure = plat, cap = allure > 0.5f ? std::atan2(-e.vitesse[0], e.vitesse[1]) : e.cap * kEnRad;
    const float debut = cap;
    La la{e.pos[0], e.pos[1], e.cap, 0};
    for (float u = 0; u < s; u += 0.1f) {
        const float d = std::min(0.1f, s - u), tourne = r.tourne * kEnRad * d;
        allure = std::max(0.0f, allure + r.pousse * d);
        la.x -= std::sin(cap + tourne / 2) * allure * d, la.y += std::cos(cap + tourne / 2) * allure * d, la.loin += allure * d;
        cap += tourne;
    }
    la.cap = e.cap + (cap - debut) * kEnDeg;
    la.z = e.pos[2] + e.vitesse[2] * (plat > 1 ? la.loin / plat : s);
    la.va = allure, la.sens = cap;
    return la;
}
// Une nouvelle decrit toujours un instant passe (temps_ms). De la, elle est menee jusqu'a cette image, et `plus` encore. Sans nouvelles fraiches, six dixiemes
// de seconde ; plus decrite du tout, elle finit d'avancer une seconde et demie, et s'arrete la : un autre maitre la reprend peut-etre.
inline float Retard(const HnhMonde& e, std::uint32_t t, bool decrite) {
    const std::uint32_t age = t - e.temps_ms;
    return static_cast<float>(age < 0x7FFFFFFFu ? std::min(age, decrite ? 600u : 1500u) : 0u) / 1000.0f;
}
inline fidele::Cible LaVraie(const HnhMonde& e, const Route& r, std::uint32_t t, bool decrite, bool vole) {
    fidele::Cible c;
    const float plat = std::hypot(e.vitesse[0], e.vitesse[1]);
    const bool roule = plat > 0.3f || (vole && std::fabs(e.vitesse[2]) > 0.3f), finie = !decrite && t - e.temps_ms >= 1500u;
    const La la = roule ? Avance(e, r, Retard(e, t, decrite)) : La{e.pos[0], e.pos[1], e.cap, 0, e.pos[2]};
    c.pos[0] = la.x, c.pos[1] = la.y, c.pos[2] = la.z;
    fidele::DesDegres(c.quat, la.cap, e.tangage, e.roulis);
    if (roule && !finie) c.vitesse[0] = -std::sin(la.sens) * la.va, c.vitesse[1] = std::cos(la.sens) * la.va, c.vitesse[2] = e.vitesse[2] * (plat > 1 ? la.va / plat : 1.0f);
    c.vole = vole;
    return c;
}
inline Genre Reconnaitre(std::uint64_t modele) {
    Genre g;
    g.su = true;
    g.bateau = F().bateau && Jeu<bool>("IS_THIS_MODEL_A_BOAT", modele);
    g.vole = !g.bateau && ((F().helico && Jeu<bool>(kHelico, modele)) || (F().avion && Jeu<bool>(kAvion, modele)));
    return g;
}

// ================================================================== le maitre
struct Vraie {
    Etat etat;
    Genre genre;
    std::uint8_t tranche = 0;
    bool suivie = false, change = false, demandee = false, explosee = false;
    std::uint32_t changeA = 0;                // relue de pres pendant trois secondes : un choc en amene souvent un autre
    float jetons = 6;                         // les demandes des autres : six d'un coup, quatre par seconde ensuite
    std::uint32_t jetonsA = 0;
};
// Tout ce que la liste dit d'une voiture en plus de sa place. `rond` : combien de fois elle a ete relue (six ou sept fois par seconde).
// Quatre questions en moyenne par lecture, une dizaine quand elle vient d'etre touchee ; au-dela de 130 m, une par lecture.
inline void Decrire(const Ref& v, Vraie& s, HnhMonde& e, std::uint8_t rond, bool epave, float allant, float distance, int& unite, std::uint32_t t) {
    const bool loin = distance > 130;
    // Sa pente et son devers font sa hauteur et ses roues chez les autres : relus a chaque fois tant qu'elle roule.
    if (F().angles && rond % (s.genre.vole || allant > 0.5f ? 1 : loin ? 8 : 4) == 0) {
        const auto a = Jeu<Point>("GET_ENTITY_ROTATION", v.lo, v.hi, 2);
        Unite(unite, a.z, e.cap * kEnRad);
        const float u = unite == 2 ? 1.0f : kEnDeg;
        if (unite && std::isfinite(a.x) && std::isfinite(a.y)) e.tangage = std::remainder(a.x * u, 360.0f), e.roulis = std::remainder(a.y * u, 360.0f);
    }
    if (F().version && rond % 64 == 0) e.habit = Jeu<std::uint32_t>("HNH_GARAGE_VERSION", v.lo, v.hi);
    if (epave) {
        s.etat.feux = degats::kEpave;
        e.sante = 0;
        e.arme = Masque(s.etat);
        return;
    }
    if (!s.suivie) s.suivie = s.change = true, s.changeA = t;
    if (s.change && t - s.changeA >= 3000u) s.change = false;
    const Etat avant = s.etat;
    if (s.change || rond % (loin ? 8 : 4) == 0) degats::LireVoiture(v, s.etat, s.tranche++);
    else if (!loin && degats::F().caisse) s.etat.caisse = degats::EnMille(shvi::nativedb::all::GET_VEHICLE_BODY_HEALTH(v));
    s.etat.feux &= degats::kFlammes;
    if (!(s.etat == avant)) s.change = true, s.changeA = t;
    e.sante = std::max<std::uint16_t>(s.etat.caisse, 1);
    e.arme = Masque(s.etat);
}
// Un joueur vient d'abimer, chez lui, la copie de cette voiture. Vrai : la vraie l'a recu. Un choc retire quatre dixiemes au plus, ne repare
// jamais, et une voiture ne saute qu'une fois.
inline bool Appliquer(const Ref& v, Vraie& s, const degats::Message& m, std::uint32_t t) {
    if (!Habillees()) return false;
    if (s.demandee) s.jetons = std::min(6.0f, s.jetons + static_cast<float>(t - s.jetonsA) * 0.004f);
    s.demandee = true, s.jetonsA = t;
    if (s.jetons < 1 || s.explosee || (s.etat.feux & degats::kEpave)) return false;
    Etat voulu = s.etat;
    switch (m.genre) {
    case degats::Genre::kPhares:
        if (!(m.feux & degats::kEpave) || !F().exploser) return false;
        s.jetons -= 1;
        s.explosee = s.change = true, s.changeA = t;
        Jalon(Morceau::kMonde, "exploser une voiture", t);
        Jeu("EXPLODE_VEHICLE", v.lo, v.hi, true, false, std::uint64_t{0}, std::uint64_t{0});
        return true;
    case degats::Genre::kChoc: {
        const auto borne = [](std::uint16_t a, std::uint16_t veut) { return static_cast<std::uint16_t>(std::clamp<int>(veut, std::max(0, a - 400), a)); };
        voulu.caisse = borne(voulu.caisse, m.caisse), voulu.moteur = borne(voulu.moteur, m.moteur), voulu.reservoir = borne(voulu.reservoir, m.reservoir);
        break;
    }
    case degats::Genre::kPorte:
        if (m.etat != 2) return false;  // une porte ouverte n'est pas un degat
        [[fallthrough]];
    default: degats::Ranger(voulu, m); break;
    }
    // La vitesse prise la-bas, telle quelle : la vraie, deja poussee par la copie de la voiture de ce joueur, ne la recoit pas une seconde fois.
    const float x = m.pos[0], y = m.pos[1];
    const bool elan = m.genre == degats::Genre::kChoc && m.suite == 1 && !s.genre.vole && std::hypot(x, y) >= 1;
    if (voulu == s.etat && !elan) return false;
    s.jetons -= 1;
    s.change = true, s.changeA = t;
    Jalon(Morceau::kMonde, "abimer une voiture", t);
    degats::PoserVoiture(v, voulu, s.etat, 12);
    if (elan)
        if (const auto la = Jeu<Point>("GET_ENTITY_SPEED_VECTOR", v.lo, v.hi, false); std::isfinite(la.x + la.y + la.z) && std::hypot(x - la.x, y - la.y) > 1.5f)
            Jeu("SET_ENTITY_VELOCITY", v.lo, v.hi, static_cast<std::uint64_t>(shvi_f2u(x)) | static_cast<std::uint64_t>(shvi_f2u(y)) << 32, la.z);
    return true;
}

// ================================================================== les autres
struct Montree {
    Etat voulu, fait, absent;                 // ce que dit le maitre ; ce que porte la copie ; les vitres et roues que ce modele n'a pas
    Genre genre;
    std::uint32_t arme = 0, version = 0;
    std::uint16_t sante = 0;
    std::uint32_t versionA = 0, regardA = 0, etatA = 0, demandeA = 0, morteA = 0, exploseeA = 0;
    std::uint8_t tranche = 0, demandes = 0;
    bool mure = false, lue = false, vive = false, prive = false, sirene = false, phares = false, ancree = false, explosee = false, morte = false;
    bool demandee = false, peinte = false, reste = false;
    Route route;                              // comment roule la vraie : relue meme avant que la copie naisse
    std::uint32_t vecu = 0;                   // depuis sa naissance, le jeu arrete ne compte pas
};
// Ce que montre cet ecran, pese cinq fois par seconde (monde::Peser), et ecrit au journal toutes les dix secondes.
struct Pesee {
    unsigned fois = 0, attendus = 0, montres = 0, copies = 0, manquantes = 0, trop = 0, doubles = 0, sansConducteur = 0, refus = 0;
    double ecart = 0;                         // en metres, hauteur comprise, additionne sur `copies`
    float pire = 0, hauteur = 0, refusM = 1e9f;  // refus : Lointains
    int auLoin = 0;
};
struct Compte { unsigned etats = 0, demandes = 0, recues = 0, explosions = 0, peintes = 0, refaites = 0, loin = 0, loinRatees = 0, donnees = 0; Pesee vu; };
// Ce que hnh_online_monde.hpp sait de la scene a cette image.
struct Scene {
    Ref moi{}, maVoiture{};
    float pres = 1e9f;                        // de moi a elle
    std::uint32_t age = 0, t = 0;             // depuis sa naissance ici ; l'heure
    bool conduite = false, nuit = false, mort = false;
    int* ordres = nullptr;                    // ce qu'il reste d'ordres pour cette image, toutes voitures confondues
    Compte* compte = nullptr;
};
// Le jeu a-t-il fini de la faire naitre ? Avant, ni ordre ni passager. Une prudence : le 31 decembre, ce morceau avait pousse puis rempli une voiture
// d'une seconde juste avant l'arret du jeu, mais rien ne prouve que ce soit la cause (rendus\crash.md : un contact vide par un autre fil).
inline bool Mure(const Ref& v, Montree& m, std::uint32_t age) {
    if (m.mure) return true;
    if (age < 1000) return false;
    const int enCours = tables::VoituresEnCours();
    if (enCours < 0 ? age < 3000 : age < 20000 && tables::EncoreEnCours(v)) return false;
    return m.mure = true;
}
inline bool ParMoi(const Ref& v, const Montree& m, const Scene& s) {
    if (!F().parQui) return m.prive;          // seul le joueur de ce PC peut l'abimer : c'est donc lui
    const auto par = [&](const Ref& q) { return Quelquun(q) && Jeu<bool>("HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY", v.lo, v.hi, q.lo, q.hi, true, true); };
    return par(s.moi) || par(s.maVoiture);
}
inline bool Pire(const Etat& a, const Etat& b) {
    return b.caisse - a.caisse >= 10 || b.moteur - a.moteur >= 10 || b.reservoir - a.reservoir >= 10 || (a.creves & ~b.creves) || (a.jantes & ~b.jantes) ||
           (a.brisees & ~b.brisees) || (a.arrachees & ~b.arrachees);
}
// Y a-t-il quelque chose a faire pour elle a cette image ? Une voiture garee n'est sinon regardee que deux fois par seconde.
inline bool Attend(const Montree& m, const HnhMonde& e, float pres, std::uint32_t t) {
    if (!Habillees()) return !m.mure;
    return !m.mure || !m.lue || m.reste || e.arme != m.arme || e.sante != m.sante || (e.habit && e.habit != m.version) || ((e.drapeaux & HNH_W_EPAVE) && !m.explosee) ||
           ((e.drapeaux & HNH_W_SIRENE) != 0) != m.sirene || (pres < kFrappeM && t - m.regardA >= kDemandeMs);
}
enum class Suite : std::uint8_t { kRien, kDire, kRefaire };
// Une copie, une fois par image au plus. kDire : `demande` part au maitre. kRefaire : elle est morte ici et pas la-bas, elle doit renaitre.
inline Suite Habiller(const Ref& v, Montree& m, const HnhMonde& e, const Scene& s, degats::Message& demande) {
    const std::uint32_t t = s.t;
    if (!Mure(v, m, s.age) || !Habillees() || *s.ordres <= 0) return Suite::kRien;
    const bool epave = (e.drapeaux & HNH_W_EPAVE) != 0;
    // Sa couleur et ses pieces d'abord : le jeu les change un peu plus tard, et les pieces neuves n'ont pas de bosses.
    if (e.habit && e.habit != m.version && !m.morte && !epave) {
        m.version = e.habit;
        if (F().version && F().peindre && Jeu<std::uint32_t>("HNH_GARAGE_VERSION", v.lo, v.hi) != e.habit) {
            Jalon(Morceau::kMonde, "peindre une voiture", t);
            Jeu(kPeindre, v.lo, v.hi, e.habit);
            m.versionA = t, m.peinte = true;
            *s.ordres -= 4;
            ++s.compte->peintes;
            return Suite::kRien;
        }
    }
    if (m.peinte && t - m.versionA < 700u) return Suite::kRien;
    if (!m.lue) {  // ce que ce modele n'a pas (une moto n'a pas de vitres) est « deja brise » chez elle : ce n'est pas a refaire
        if (*s.ordres < 4) return Suite::kRien;
        *s.ordres -= 4;
        for (int k = 0; k < degats::kTranches; ++k) degats::LireVoiture(v, m.fait, k);
        m.fait.feux = 0;
        m.absent = m.fait;
        m.lue = true;
        if (F().prive) Jeu("SET_ENTITY_ONLY_DAMAGED_BY_PLAYER", v.lo, v.hi, true), m.prive = true;
        return Suite::kRien;
    }
    m.arme = e.arme, m.sante = e.sante;
    m.voulu = DuMasque(e.arme, e.sante, epave);
    m.voulu.creves |= m.absent.creves, m.voulu.brisees |= m.absent.brisees, m.voulu.arrachees |= m.absent.arrachees;
    if (epave) {
        if (m.explosee) return Suite::kRien;
        m.explosee = true;
        if (s.mort || m.morte || !F().exploser || Jeu<bool>("IS_ENTITY_DEAD", v.lo, v.hi)) return Suite::kRien;  // elle a deja saute ici : une seule fois
        if (!m.vive && s.pres < kSouffleM) return m.explosee = false, Suite::kRien;        // nee epave, et je suis venu tout pres : plus tard
        if (m.prive) Jeu("SET_ENTITY_ONLY_DAMAGED_BY_PLAYER", v.lo, v.hi, false), m.prive = false;
        // Je l'avais sous les yeux intacte : elle saute. Je l'apprends detruite : elle saute aussi, sans bruit seulement (le jeu ne lit jamais le reglage
        // « sans flammes »), donc jamais a moins de vingt metres de moi.
        Jalon(Morceau::kMonde, "exploser une voiture", t);
        m.exploseeA = t ? t : 1;
        Jeu("EXPLODE_VEHICLE", v.lo, v.hi, m.vive, !m.vive, std::uint64_t{0}, std::uint64_t{0});
        ++s.compte->explosions;
        *s.ordres -= 2;
        return Suite::kRien;
    }
    if (s.mort) {  // detruite ici, pas chez le maitre : si c'est moi, il l'apprend ; s'il n'en veut pas, elle est refaite
        if (!std::exchange(m.morte, true)) m.morteA = t, m.demandes = ParMoi(v, m, s) ? 4 : 0;
        if (m.demandes && (!m.demandee || t - m.demandeA >= 1000u)) {
            --m.demandes;
            m.demandee = true, m.demandeA = t;
            demande = degats::Message{};
            demande.genre = degats::Genre::kPhares, demande.feux = degats::kEpave;
            ++s.compte->demandes;
            return Suite::kDire;
        }
        if (t - m.morteA < kRefaireMs) return Suite::kRien;
        ++s.compte->refaites;
        return Suite::kRefaire;
    }
    m.vive = true;
    if (const bool hurle = (e.drapeaux & HNH_W_SIRENE) != 0; hurle != m.sirene) m.sirene = hurle, degats::PoserSirene(v, hurle), --*s.ordres;
    // Avec un conducteur, le jeu allume la nuit tout seul. Sans personne au volant, la copie roulerait eteinte.
    if (const bool allumes = s.nuit && (e.drapeaux & HNH_W_MOTEUR) && !s.conduite; allumes != m.phares && F().phares)
        m.phares = allumes, Jeu("SET_VEHICLE_LIGHTS", v.lo, v.hi, allumes ? 2 : 0), --*s.ordres;
    if (m.genre.bateau && F().ancre)
        if (const bool ancree = (e.drapeaux & HNH_W_GARE) != 0; ancree != m.ancree) m.ancree = ancree, Jeu("SET_BOAT_ANCHOR", v.lo, v.hi, ancree), --*s.ordres;
    // Mes coups : ce que porte la copie de pire que ce qui lui a ete pose. Un message par quart de seconde et par voiture, le plus grave d'abord.
    // L'ai-je touchee ? Une question ou deux. Son etat en demande une dizaine : relu si oui, et de loin en loin sinon, elle a pu s'user seule.
    const bool regarder = t - m.regardA >= (s.pres < kFrappeM ? kDemandeMs : 1000u) && s.pres < kFrappeLoinM, moi = regarder && Menager() && ParMoi(v, m, s);
    if (regarder) m.regardA = t;
    if (regarder && (moi || !Menager() || t - m.etatA >= (s.pres < kFrappeM ? 1000u : 3000u))) {
        m.etatA = t;
        Etat lu = m.fait;
        degats::LireVoiture(v, lu, m.tranche++);
        lu.feux = m.fait.feux, lu.ouvertes = m.fait.ouvertes;
        if (Pire(lu, m.fait)) {
            if (Menager() ? !moi : !ParMoi(v, m, s)) m.fait = lu;  // usee toute seule : rien a dire, et rien a reposer par-dessus
            else {
                for (int k = 0; k < degats::kTranches; ++k) degats::LireVoiture(v, lu, k);
                lu.feux = m.fait.feux, lu.ouvertes = m.fait.ouvertes;
                const bool dire = degats::Demander(m.fait, lu, degats::Cible{}, demande);
                if (!Pire(lu, m.fait) && F().oublier) Jeu("CLEAR_ENTITY_LAST_DAMAGE_ENTITY", v.lo, v.hi);
                if (dire) {
                    m.demandee = true, m.demandeA = t;
                    ++s.compte->demandes;
                    return Suite::kDire;
                }
            }
        }
    }
    // Ma demande est en route : ce que dit encore le maitre date d'avant, il ne faut pas la reparer sous mes yeux.
    m.reste = false;
    if (m.demandee && t - m.demandeA < kReponseMs) { m.reste = true; return Suite::kRien; }
    if (m.voulu.moteur >= m.fait.moteur && m.voulu.caisse >= m.fait.caisse && !Pire(m.voulu, m.fait) && !((m.voulu.ouvertes ^ m.fait.ouvertes) & ~m.fait.arrachees) &&
        !(m.voulu.Neuve() && !m.fait.Neuve())) return Suite::kRien;
    Jalon(Morceau::kMonde, "abimer une voiture", t);
    m.reste = degats::PoserVoiture(v, m.voulu, m.fait, 2);
    *s.ordres -= 2;
    ++s.compte->etats;
    return Suite::kRien;
}
// Percutee par moi : elle roule librement le temps que la nouvelle aille chez le maitre et en revienne.
inline bool Percutee(const Montree& m, float pres, std::uint32_t t) { return m.demandee && !m.morte && pres < kFrappeM && t - m.demandeA < 700u; }
template <class V> void AvecElan(degats::Message& d, const V& v) {
    if (!std::isfinite(v.x + v.y) || std::hypot(v.x, v.y) < 1) return;
    d.suite = 1, d.pos[0] = std::clamp(v.x, -30.0f, 30.0f), d.pos[1] = std::clamp(v.y, -30.0f, 30.0f), d.pos[2] = 0;
}
// Elle quitte la foule : un joueur la prend, ou elle est rendue au jeu. Plus rien de nous dessus, sauf ce qu'elle a subi.
inline void Lacher(const Ref& v, Montree& m) {
    if (m.prive) Jeu("SET_ENTITY_ONLY_DAMAGED_BY_PLAYER", v.lo, v.hi, false);
    if (m.phares && F().phares) Jeu("SET_VEHICLE_LIGHTS", v.lo, v.hi, 0);
    if (m.ancree && F().ancre) Jeu("SET_BOAT_ANCHOR", v.lo, v.hi, false);
    m.prive = m.phares = m.ancree = false;
}
inline bool EnVol(const Montree& m, const HnhMonde& e) { return m.genre.vole && (e.drapeaux & HNH_W_MOTEUR) != 0; }

// ------------------------------------------------------------------ un conducteur au loin
// La vraie limite. De 72 a 80 m, le jeu retire a ses personnages les morceaux 0x12, 0x03 et 0x40. SET_PED_INTO_VEHICLE et tous les ordres de siege les lisent
// sans regarder s'ils sont la : le jeu s'arrete. Personne n'est donc assis plus loin. Assis avant, quelqu'un le reste, simplifie ou non, aussi loin que va sa
// voiture : il ne recoit plus aucun ordre. Un nouveau-ne est entier un court instant : la lecture exacte (pas une distance) le dit, et il s'assied alors
// (HNH_CONDUCTEURS_LOIN=1, jamais vu en jeu).
inline bool Complet(const Ref& ped) { return tables::Morceaux(ped, {0x12, 0x03, 0x40}) == tables::Avis::kOui; }
// Poser une voiture ecrit une « place d'avant » chez chacun de ceux qui y sont assis, sans regarder s'ils l'ont (tables::SePose). Le jeu la retire-t-il, elle
// aussi, a ceux qu'il simplifie ? Personne ne l'a lu : on le lui demande, sans rien ecrire, au premier simplifie qu'on voit. S'il l'a perdue, une voiture ou il
// est assis ne peut plus etre posee : chacun s'en va donc avant, encore entier, et elle continue, vide, a sa place (monde::Eloigner).
inline constexpr float kAssisM = 65, kAssisMinM = 25;
struct Lointains {
    bool su = false, perdu = false;
    float jusqua = kAssisM;                   // perdue : personne n'est assis plus loin ; moins, si un refus est arrive de plus pres
    unsigned refus = 0;                       // et le plus proche, pour le journal (monde::Peser)
    float refusM = 1e9f;
    void Apprendre(const Ref& q, float pres) {
        if (perdu || tables::G().posesMuettes) return;
        const tables::Avis entier = tables::Morceaux(q, {0x12, 0x03, 0x40});
        if (entier == tables::Avis::kOui || (entier == tables::Avis::kInconnu && pres < 100)) return;  // entier, il ne dit rien des autres
        const tables::Avis a = tables::PlaceLue(q);
        su = su || a == tables::Avis::kOui, perdu = a == tables::Avis::kNon;
    }
    void Refuser(float pres) {
        ++refus, refusM = std::min(refusM, pres);
        perdu = true, jusqua = std::clamp(pres - 7, kAssisMinM, jusqua);
    }
};

inline void Compter(Compte& c) {
    int places = 0;
    if (const int n = TenuesLibres(&places); n >= 0 && places) Noter("hnh_tenues libres=%d places=%d", n, places);
    // Moyennes sur dix secondes, sauf ce qui commence par pire_, hauteur_cm, trop, doubles, manquantes et sans_conducteur : le plus mauvais moment.
    // refus : poses que le jeu n'aurait pas supportees ; au_loin : 0, pas encore su ; 1, ceux qu'il simplifie se laissent poser ; 2, non, ou refuse.
    if (const Pesee& v = c.vu; v.fois) {
        const auto moyenne = [&v](unsigned n) { return (n + v.fois / 2) / v.fois; };
        Noter("hnh_circulation1170 attendus=%u montres=%u trop=%u doubles=%u copies=%u ecart_cm=%d pire_cm=%d hauteur_cm=%d manquantes=%u sans_conducteur=%u refus=%u refus_m=%d au_loin=%d", moyenne(v.attendus),
              moyenne(v.montres), v.trop, v.doubles, moyenne(v.copies), v.copies ? static_cast<int>(100 * v.ecart / v.copies + 0.5) : 0, static_cast<int>(100 * v.pire + 0.5f),
              static_cast<int>(100 * v.hauteur + 0.5f), v.manquantes, v.sansConducteur, v.refus, v.refus ? static_cast<int>(v.refusM) : 0, v.auLoin);
    }
    if (c.etats || c.demandes || c.recues || c.explosions || c.peintes || c.refaites || c.loin || c.loinRatees || c.donnees)
        Noter("hnh_circulation1161 etats=%u demandes=%u recues=%u explosions=%u peintes=%u refaites=%u loin=%u/%u donnees=%u", c.etats, c.demandes, c.recues, c.explosions, c.peintes,
              c.refaites, c.loin, c.loinRatees, c.donnees);
    c = {};
}

}  // namespace hnh_online::circulation
