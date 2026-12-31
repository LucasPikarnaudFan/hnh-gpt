// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : une seule foule, a la taille du plus petit PC (1.17). Lu au milieu de hnh_online_monde.hpp, dans son espace de noms ; la suite, qui a
// besoin de sa memoire, est dans hnh_online_rue.hpp.
//   La source. Chez l'invite, les densites a zero ne suffisaient pas : dans la vraie partie, son jeu refaisait une voiture toutes les 90 ms environ,
//     aussitot effacee, que personne d'autre ne voyait, et ses images y passaient. Ici on ferme ce qui les fabrique, et on rouvre tout en partant.
//   Le budget. Chaque PC dit ce qu'il peut montrer, selon ses vraies images par seconde. Le maitre reduit SA rue au plus petit de ceux qui la partagent.
// HNH_POPULATION=0 : tout redevient comme en 1.16.1.
#pragma once
#include "hnh_online_circulation.hpp"
#include "hnh_online_contexte.hpp"
#include "hnh_online_registre.hpp"

namespace hnh_online::monde {

inline bool Population() { static const bool oui = circulation::Permis("HNH_POPULATION"); return oui; }
// Pas encore vus en jeu, donc eteints ; 1 pour les essayer. HNH_ROUTE : la purge de la route, dont on n'a pas pu lire tout ce qu'elle emporte.
// HNH_GARAGES : la boite des garages, si des voitures naissent encore malgre les plafonds (kMalgreTout). Les plafonds, eux, ne font rien naitre ni partir.
inline bool Essaye(const char* nom) { const char* v = std::getenv(nom); return v && !std::strcmp(v, "1"); }
// Moins de questions au jeu a chaque image : ce qui vient d'etre lu ne se redemande pas. HNH_CADENCE=0 le coupe, chez les gens comme chez les voitures.
inline bool Econome() { static const bool oui = Population() && circulation::Permis("HNH_CADENCE"); return oui; }

// ================================================================== la source
// Tout ceci reste ferme apres la partie si personne ne le rouvre. Lu dans le programme 1794606036 :
//   * les deux premieres : un plafond au nombre de voitures, celles qui roulent ([a4a7d1c]) et les garees ([a4a7d24]). Le nom de la table trompe : ce n'est
//     ni une distance, ni pour une seule image. Le jeu garde le plus petit du plafond et des densites (0x513f300) ;
//   * la route : cinq inscriptions, une par script ([7f4ac78]). `true` : purge la circulation d'un coup, et interdit d'en creer ;
//   * les garages : une boite au nom du script, dans une table de 56. Sans script qui possede, l'adresse zero est lue et le jeu s'arrete. Seule la boite
//     exactement pareille s'enleve. SET_ALL_VEHICLE_GENERATORS_ACTIVE rallumerait aussi ce qu'une mission a eteint : jamais appelee.
// Les trains suivent l'heure du jeu, la meme pour tous : on n'y touche pas. La police est a LaPolice (hnh_online_bagarres.hpp).
enum Vanne : int { kVRoulent, kVGarees, kVRoute, kVRouteRendue, kVBoite, kVBateaux, kVannes };
inline constexpr const char* kNomsVannes[kVannes] = {"SET_AMBIENT_VEHICLE_RANGE_MULTIPLIER_THIS_FRAME", "_0xE0650B81A99AC517", "DISABLE_AMBIENT_ROAD_POPULATION",
                                                     "ENABLE_AMBIENT_ROAD_POPULATION", "SET_ALL_VEHICLE_GENERATORS_ACTIVE_IN_AREA", "SET_RANDOM_BOATS"};
inline constexpr float kBoiteM = 300;  // de chaque cote de moi ; refaite quand je suis a mi-chemin du bord
inline constexpr int kMalgreTout = 5, kSansFin = 20;  // des voitures nees malgre les plafonds : la boite, si elle est permise ; puis couper moins vite
struct Source {
    std::array<float, 2> plafond{1.0f, 1.0f};  // qui roulent, garees ; 1 : comme le jeu les veut
    bool route = false, boite = false, bateaux = false;
    bool avecRoute = false, avecGarages = false;  // permis par leurs reglages, relus a chaque fermeture
    std::uint32_t script = 0;                  // celui qui tient la route et la boite : quand il finit, le jeu les rouvre lui-meme
    V3 bas, haut;                              // la boite, telle quelle
    int malgre = 0;                            // combien de voitures sont nees ici, plafonds a zero
    Heure plafondA, scriptA, routeA, fermeeA;
    bool Ouverte() const { return plafond[0] >= 1 && plafond[1] >= 1 && !route && !boite && !bateaux; }
};
inline void Plafonner(Source& s, float roulent, float garees, std::uint32_t t) {
    const float voulus[2] = {roulent, garees};
    const bool redire = s.plafondA.Depuis(t, 1000);  // un script du jeu a pu l'ecrire aussi, et une sauvegarde chargee le remet a un
    for (std::size_t k = 0; k < 2; ++k) {
        const float avant = s.plafond[k], x = voulus[k];
        const bool change = x != avant && (x <= 0 || x >= 1 || std::fabs(x - avant) >= 0.04f);
        if ((!change && !(redire && avant < 1)) || !registre::La(kNomsVannes[k])) continue;
        if (change) s.plafond[k] = x;
        s.plafondA.Mettre(t);
        Jeu(kNomsVannes[k], s.plafond[k]);
    }
}
inline void Boite(const Source& s, bool rendre, std::uint32_t t) {
    Jalon(Morceau::kMonde, rendre ? "rendre les garages" : "fermer les garages", t);
    Jeu(kNomsVannes[kVBoite], XY(s.bas), s.bas.z, XY(s.haut), s.haut.z, rendre, false);
}
// L'invite : plus aucune voiture ne nait ici d'elle-meme. `route` : les communes sont la, celles d'ici peuvent partir d'un coup.
inline void Fermer(Source& s, const V3& moi, bool route, std::uint32_t t) {
    if (!s.fermeeA.su) {
        s.fermeeA.Mettre(t);
        s.malgre = 0;
        s.avecRoute = Essaye("HNH_ROUTE"), s.avecGarages = Essaye("HNH_GARAGES");
        Jalon(Morceau::kMonde, "fermer la source", t);
    }
    Plafonner(s, 0, 0, t);
    if (!s.bateaux && registre::La(kNomsVannes[kVBateaux])) Jeu(kNomsVannes[kVBateaux], false), s.bateaux = true;
    // La suite appartient au script du moment : jamais sans etre sur qu'il y en a un.
    const bool garages = s.boite || (s.avecGarages && s.malgre >= kMalgreTout && registre::La(kNomsVannes[kVBoite]));
    if (!garages && !route && !s.route) return;
    const V3 centre = Fois(Plus(s.bas, s.haut), 0.5f);
    const bool bouger = garages && (!s.boite || Plat(Moins(moi, centre)) > kBoiteM / 2 || std::fabs(moi.z - centre.z) > 60);
    if (!bouger && !(route && !s.route) && !s.scriptA.Depuis(t, 1000)) return;
    if (!registre::La("HNH_SCRIPT_PEUT") || !registre::Peut()) return;
    s.scriptA.Mettre(t);
    if (const std::uint32_t script = registre::Script(); script != s.script) s.route = s.boite = false, s.script = script;  // l'histoire a change
    if (garages && (bouger || !s.boite)) {
        if (s.boite) Boite(s, true, t);
        s.bas = Plus(moi, {-kBoiteM, -kBoiteM, -150}), s.haut = Plus(moi, {kBoiteM, kBoiteM, 150});
        Boite(s, false, t);
        s.boite = true;
    }
    if (route && s.avecRoute && !s.route && registre::La(kNomsVannes[kVRoute]) && registre::La(kNomsVannes[kVRouteRendue])) {
        Jalon(Morceau::kMonde, "fermer la route", t);
        Jeu(kNomsVannes[kVRoute], true, true);
        s.route = true;
    }
}
// Ce qui n'est pas un plafond. Faux : il reste la route ou les garages, et le script du moment n'en a pas le droit ; a redemander.
inline bool Rendre(Source& s, std::uint32_t t) {
    s.fermeeA.Oter();
    if (std::exchange(s.bateaux, false)) Jeu(kNomsVannes[kVBateaux], true);
    if (!s.route && !s.boite) return true;
    if (!registre::Peut()) return false;
    if (registre::Script() == s.script) {  // un autre : celui qui les tenait est fini, le jeu les a deja rouverts
        if (s.boite) Boite(s, true, t);
        if (s.route) Jalon(Morceau::kMonde, "rendre la route", t), Jeu(kNomsVannes[kVRouteRendue]);
    }
    s.route = s.boite = false;
    return true;
}
// Tout est rendu, tel que le jeu l'avait.
inline bool Rouvrir(Source& s, std::uint32_t t) {
    if (s.plafond[0] < 1 || s.plafond[1] < 1) Plafonner(s, 1, 1, t);
    return Rendre(s, t);
}

// ================================================================== le budget
// Pietons (ceux qui sont assis pres de nous compris), voitures qui roulent, garees, animaux. Le plus grand tient dans une lecture (HNH_MONDE_LIRE).
inline constexpr HnhBudget kPaliers[3] = {{16, 8, 10, 2}, {24, 12, 16, 4}, {40, 24, 20, 8}};
struct Rythme {
    int compteur = 0, mesures = 0, palier = -1;  // 0 bas, 1 moyen, 2 haut ; -1 : pas encore su, ce PC ne compte pas
    float images = 0;                            // par seconde, lissees
    Heure a, changeA, monteA, sousA, surA;
    std::uint32_t attente = 30000;               // avant de remonter
};
// Une fois par seconde. Le compteur est celui du jeu : le menu, lui, ne passe qu'une fois toutes les 15 ms au plus, et un jeu rapide lui paraitrait lent.
inline void Mesurer(Rythme& y, float image, std::uint32_t t) {
    if (!y.a.Depuis(t, 1000)) return;
    const bool connu = y.a.su, compte = registre::La("GET_FRAME_COUNT");
    const std::uint32_t passe = t - y.a.a;
    y.a.Mettre(t);
    const int n = compte ? Jeu<int>("GET_FRAME_COUNT") : 0, faites = n - std::exchange(y.compteur, n);
    if (!connu || passe > 2500) return;          // un chargement, une pause : cela ne dit rien de ce PC
    const float la = compte && faites > 0 && faites < 1000 ? 1000.0f * static_cast<float>(faites) / static_cast<float>(passe) : 1000.0f / std::max(1.0f, image);
    y.images = y.mesures ? y.images + (la - y.images) * 0.3f : la;
    if (++y.mesures < 3) return;
    if (y.palier < 0) {
        y.palier = y.images >= 53 ? 2 : y.images >= 36 ? 1 : 0;
        y.changeA.Mettre(t);
        return;
    }
    const bool sous = y.palier > 0 && y.images < (y.palier == 2 ? 50.0f : 32.0f), sur = y.palier < 2 && y.images > (y.palier == 1 ? 56.0f : 40.0f);
    if (!sous) y.sousA.Oter(); else if (!y.sousA.su) y.sousA.Mettre(t);
    if (!sur) y.surA.Oter(); else if (!y.surA.su) y.surA.Mettre(t);
    if (!y.changeA.Depuis(t, 10000)) return;
    if (sous && y.sousA.Depuis(t, 5000)) {
        // Remonte il y a peu, et deja trop lent : c'est la foule qui coute. La fois d'apres attendra deux fois plus, sinon la rue se viderait et se remplirait sans fin.
        if (y.monteA.Recent(t, 120000)) y.attente = std::min(y.attente * 2, 600000u);
        --y.palier;
    } else if (sur && y.surA.Depuis(t, y.attente)) ++y.palier, y.monteA.Mettre(t);
    else return;
    y.changeA.Mettre(t);
    y.sousA.Oter(), y.surA.Oter();
}
struct Commun {
    HnhBudget b{};
    int combien = 0;     // combien nous sommes dans cette rue ; 0 : l'ami n'a encore rien dit, b est le mien
    bool su = false;     // faux : pas encore mesure, ou la bibliotheque ne sait pas le faire (comme en 1.16.1)
    Heure a, plusieursA;
};
inline void LireLeBudget(const Contexte& c, Rythme& y, Commun& k, float image) {
    const std::uint32_t t = c.temps_ms;
    if (!Population()) return;
    // Un petit PC (le launcher le sait) entre par le palier bas, et monte si ses images suivent : arriver dans la rue est deja le pire moment.
    if (y.palier < 0 && Essaye("HNH_PC_LEGER")) y.palier = 0, y.changeA.Mettre(t);
    if (!c.api->dire_budget || !c.api->budget) return;
    Mesurer(y, image, t);
    if (y.palier < 0 || !k.a.Depuis(t, 1000)) return;
    k.a.Mettre(t);
    c.api->dire_budget(&kPaliers[y.palier]);
    HnhBudget b{};
    const int n = c.api->budget(&b);
    if (n >= 2) k.plusieursA.Mettre(t);
    else if (n < 0 || k.plusieursA.Recent(t, 15000)) return;  // un ami charge ou regarde son menu : la rue ne se remplit pas pour se vider ensuite
    const auto tenir = [](std::uint16_t x, std::uint16_t bas, std::uint16_t haut) { return std::clamp(x, bas, haut); };  // vient d'un autre PC
    k.combien = n;
    k.su = b.pietons != 0;
    if (k.su) k.b = {tenir(b.pietons, 8, kPaliers[2].pietons), tenir(b.roulent, 4, kPaliers[2].roulent), tenir(b.garees, 4, kPaliers[2].garees), tenir(b.betes, 0, kPaliers[2].betes)};
}

}  // namespace hnh_online::monde
