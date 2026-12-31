// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : la meme rue chez tous. Autour de chaque joueur, un seul jeu fait vivre la foule (Maitre, hnh_online_contexte.hpp). Celui-la
// decrit ses passants et ses voitures ; les autres coupent leur propre foule et montrent la sienne.
//   role 0 : je suis seul, rien n'est touche.
//   role 1 : quelqu'un depend de moi. Je lis mon monde, je n'y ecris pas, sauf un coup recu et la voiture qu'un joueur vient d'y prendre.
//   role 2 : je depends d'un autre. Ma foule s'arrete de naitre, ce qui reste part petit a petit, et des copies suivent ce qu'il decrit.
// Une entite de mission n'est jamais touchee ni montree ailleurs : chaque PC a deja la sienne. Les animaux, bateaux, trains et avions non plus.
// Ce qui a ferme des jeux, et n'est donc pas fait ici : deplacer un personnage d'un coup, effacer un passant du jeu par DELETE_PED ou
// SET_ENTITY_AS_MISSION_ENTITY, donner un ordre a un personnage simplifie, effacer une voiture de moins de trois secondes, toucher la vie d'un animal.
#pragma once
#include <algorithm>
#include <array>
#include <chrono>
#include <cmath>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <map>
#include <string_view>
#include <utility>
#include <vector>
#include "hnh_online_contexte.hpp"
#include "hnh_online_pouvoirs.hpp"
#include "hnh_online_tables.hpp"
#include "hnh_online_vehicules.hpp"  // il lit aussi ce fichier-ci, tout a sa fin : quel que soit le premier des deux, il est entier quand la suite commence

namespace hnh_online::monde {

#ifdef HNH_ONLINE_PANTINS
inline constexpr bool kAvecLesPantins = true;
#else
inline constexpr bool kAvecLesPantins = false;  // lu trop tot : les creations des joueurs ne passeraient plus en premier (l'essai le refuse)
#endif

using Ref = shvi_entity_ref;
// Les deux portes pour hnh_online_vehicules.hpp, qui les annonce sous cette forme exacte avant que ce fichier ne soit lu.
inline bool EstUneCopie(const shvi_entity_ref& r);             // une voiture, ou un passant, que ce morceau a fait naitre et suit encore
inline void Prendre(Contexte& c, const shvi_entity_ref& r);    // un joueur prend cette voiture : ce morceau ne la pousse plus et ne l'efface plus

// ------------------------------------------------------------------ les limites
inline constexpr float kRad = 0.017453292f, kDeg = 57.29578f;                          // le jeu compte en radians, le reseau en degres
inline constexpr float kPietonVuM = 130, kVoitureVueM = 220;                           // decrits jusque-la autour de chacun
inline constexpr float kOrdreM = 80;                                                   // plus loin, le jeu simplifie ses personnages : aucun ordre a une copie
inline constexpr float kPietonM = 70, kChauffeurM = 70, kPassagerM = 45;               // montres jusque-la ; retires un peu plus loin, avant kOrdreM
inline constexpr float kRouleM = 140, kGareeM = 100, kMargeM = 15, kMargeP = 4;
inline constexpr float kEntierM = 60;                                                  // assez pres pour etre entier, si la memoire du jeu ne le dit pas
inline constexpr int kPietons = 24, kRoulent = 12, kGarees = 12;                       // montres au plus ; 16, 8 et 8 si le jeu rame
inline constexpr float kPerduM = 8;                                                    // plus loin que cela de sa place : refait, jamais deplace
inline constexpr std::uint32_t kLenteMs = 33, kJeuneMs = 3500, kAbandonMs = 8000, kOrphelinMs = 600000;
// Le depart est progressif, pour qu'un crash dise qui il accuse : vingt secondes apres une arrivee (la mienne ou celle de mon maitre) sans rien
// couper ni creer, puis les passants, puis six secondes apres les voitures ; toute la foule vingt secondes plus tard.
inline constexpr std::uint32_t kPriseParUnJoueur = 0x48560001u;                        // famille HV des messages, a tous : a = numero | maitre << 32
inline constexpr std::uint32_t kCalmeMs = 20000, kVoituresMs = 6000, kMonteeMs = 20000, kMuetMs = 3000, kPriseMs = 15000;
inline constexpr int kMasqueFoule = 0x010C0000, kMasquePietons = 0x00040000;           // CLEAR_AREA : passants et circulation, sans objets, tirs ni feux

// ------------------------------------------------------------------ un peu de calcul
struct V3 { float x = 0, y = 0, z = 0; };
struct Quatre { float x, y, z, w; };
inline V3 De(const float* p) { return {p[0], p[1], p[2]}; }
inline void Vers(float* p, const V3& v) { p[0] = v.x; p[1] = v.y; p[2] = v.z; }
inline V3 Plus(const V3& a, const V3& b) { return {a.x + b.x, a.y + b.y, a.z + b.z}; }
inline V3 Moins(const V3& a, const V3& b) { return {a.x - b.x, a.y - b.y, a.z - b.z}; }
inline V3 Fois(const V3& a, float k) { return {a.x * k, a.y * k, a.z * k}; }
inline float Plat(const V3& a) { return std::sqrt(a.x * a.x + a.y * a.y); }
inline float Long(const V3& a) { return std::sqrt(a.x * a.x + a.y * a.y + a.z * a.z); }
inline bool Fini(const V3& v) { return std::isfinite(v.x) && std::isfinite(v.y) && std::isfinite(v.z) && std::fabs(v.x) < 30000 && std::fabs(v.y) < 30000 && std::fabs(v.z) < 30000; }
inline V3 Borner(const V3& v, float auPlus) { const float n = Long(v); return n > auPlus && n > 0 ? Fois(v, auPlus / n) : v; }
// Un instant, ou jamais : l'horloge du jeu repasse par zero, un zero ne veut donc rien dire.
struct Heure {
    std::uint32_t a = 0, d = 0;
    bool su = false;
    void Mettre(std::uint32_t t) { a = t; su = true; }
    void Attendre(std::uint32_t t, std::uint32_t ms) { a = t; d = ms; su = true; }
    void Oter() { su = false; }
    bool Depuis(std::uint32_t t, std::uint32_t ms) const { return !su || t - a >= ms; }   // jamais, ou il y a au moins `ms`
    bool Recent(std::uint32_t t, std::uint32_t ms) const { return su && t - a < ms; }
    bool Attend(std::uint32_t t) const { return su && t - a < d; }                        // le delai court encore
};

// ------------------------------------------------------------------ ce qui parle au jeu
template <class R = void, class... X> inline R Jeu(std::string_view nom, X... x) { return shvi::invoke<R>(shvi::sdk::EngineHash(nom), x...); }
inline bool Quelquun(const Ref& r) { return r.lo != 0 || r.hi != 0; }
inline bool Meme(const Ref& a, const Ref& b) { return a.lo == b.lo && a.hi == b.hi; }
inline std::uint64_t XY(const V3& v) { return shvi_f2u(v.x) | (shvi_f2u(v.y) << 32); }
inline V3 Trois(const Quatre& q) { return {q.x, q.y, q.z}; }
inline bool Vivant(const Ref& r) { return Quelquun(r) && Jeu<bool>("DOES_ENTITY_EXIST", r.lo, r.hi); }  // au sens du jeu : cette poignee vaut encore
inline V3 Ou(const Ref& r) { return Trois(Jeu<Quatre>("GET_ENTITY_COORDS", r.lo, r.hi, false)); }
inline V3 Vitesse(const Ref& r) { return Trois(Jeu<Quatre>("GET_ENTITY_SPEED_VECTOR", r.lo, r.hi, false)); }
inline std::uint64_t Modele(const Ref& r) { return Jeu<std::uint64_t>("GET_ENTITY_MODEL", r.lo, r.hi); }
inline Ref SaVoiture(const Ref& ped) { return Jeu<Ref>("GET_VEHICLE_PED_IS_USING", ped.lo, ped.hi, false); }
inline Ref SurSiege(const Ref& v, int siege) { return Jeu<Ref>("GET_PED_IN_VEHICLE_SEAT", v.lo, v.hi, siege); }
inline int Places(const Ref& v) { return std::clamp(Jeu<int>("GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS", v.lo, v.hi), 0, 15); }

// Sans une seule d'elles, le monde n'est pas partage sur ce PC.
inline constexpr const char* kIlFaut[] = {
    "DOES_ENTITY_EXIST", "GET_ENTITY_COORDS", "GET_ENTITY_SPEED_VECTOR", "GET_ENTITY_HEADING", "GET_ENTITY_ROTATION", "GET_ENTITY_MODEL", "GET_ENTITY_HEALTH",
    "GET_ENTITY_MAX_HEALTH", "IS_ENTITY_DEAD", "IS_ENTITY_A_MISSION_ENTITY", "IS_PED_A_PLAYER", "IS_PED_DEAD_OR_DYING", "GET_VEHICLE_PED_IS_USING",
    "GET_PED_IN_VEHICLE_SEAT", "GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS", "IS_MODEL_VALID", "IS_MODEL_A_PED", "IS_MODEL_A_VEHICLE", "REQUEST_MODEL",
    "HAS_MODEL_LOADED", "SET_MODEL_AS_NO_LONGER_NEEDED", "DELETE_PED", "SET_PED_AS_NO_LONGER_NEEDED", "SET_VEHICLE_AS_NO_LONGER_NEEDED",
    "SET_BLOCKING_OF_NON_TEMPORARY_EVENTS", "SET_PED_KEEP_TASK", "SET_PED_MAX_HEALTH", "SET_ENTITY_HEALTH", "SET_PED_CAN_RAGDOLL",
    "TASK_GO_TO_COORD_ANY_MEANS", "TASK_STAND_STILL", "TASK_TURN_PED_TO_FACE_COORD", "TASK_LEAVE_ANY_VEHICLE", "SET_PED_INTO_VEHICLE",
    "SET_ENTITY_VELOCITY", "SET_ENTITY_ROTATION", "CLEAR_AREA", "IS_ENTITY_ON_SCREEN", "SET_PED_DENSITY_MULTIPLIER_THIS_FRAME",
    "SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME", "SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", "SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME",
    "SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME"};
// Celles-la aident, sans plus : absentes, on s'en passe.
enum Aide : int { kImpact, kSeulJoueur, kMission, kVisible, kOpaque, kMains, kAssomme, kFlaner, kBoule, kBateau, kTrain, kAnimal, kHeros, kIntimide, kFuite, kChute,
                  kTir, kCombat, kMelee, kArme, kEtoiles, kMoteur, kSirene, kAmbiants, kBlesse, kOublier, kCadence, kElan, kArmee, kDerniere, kAides };
inline constexpr const char* kNomsAides[kAides] = {
    "SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT", "SET_ENTITY_ONLY_DAMAGED_BY_PLAYER", "SET_ENTITY_AS_MISSION_ENTITY", "SET_ENTITY_VISIBLE", "SET_ENTITY_ALPHA",
    "TASK_HANDS_UP", "TASK_KNOCKED_OUT", "TASK_WANDER_STANDARD", "IS_SPHERE_VISIBLE", "IS_THIS_MODEL_A_BOAT", "IS_THIS_MODEL_A_TRAIN", "GET_IS_ANIMAL",
    "VI_GET_SECONDARY_PLAYER_PED", "_IS_PED_INTIMIDATED", "IS_PED_FLEEING", "IS_PED_RAGDOLL", "IS_PED_SHOOTING", "IS_PED_IN_COMBAT", "IS_PED_IN_MELEE_COMBAT",
    "GET_CURRENT_PED_WEAPON", "GET_PLAYER_WANTED_LEVEL", "SET_VEHICLE_ENGINE_ON", "IS_VEHICLE_SIREN_ON", "_SET_AMBIENT_PED_DENSITY_MULTIPLIER_THIS_FRAME",
    "HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY", "CLEAR_ENTITY_LAST_DAMAGE_ENTITY", "SET_PED_MOVE_RATE_OVERRIDE", "SET_PED_DESIRED_MOVE_BLEND_RATIO", "IS_PED_ARMED",
    "GET_PLAYERS_LAST_VEHICLE"};

// ------------------------------------------------------------------ la memoire
using Cle = std::pair<std::uint64_t, std::uint64_t>;
inline Cle CleDe(const Ref& r) { return {r.lo, r.hi}; }
// Une entite de mon propre jeu : decrite si je suis le maitre, coupee si je depends d'un autre.
struct Suivie {
    Ref r{};
    HnhMonde e{};                                    // ce que j'en dis ; e.numero : 0 tant que personne n'en a eu besoin
    bool voiture = false, regardee = false, lue = false, mission = false, jamais = false, animal = false, enListe = false;
    Heure priseA;                                    // un joueur vient de prendre, chez lui, la copie de cette voiture : elle n'est plus decrite
    bool annoncee = false;                           // elle est devenue commune, et je l'ai dit a tous
    Heure renduA;                                    // c'etait ma copie d'une voiture du maitre ; il ne la decrit plus, peut-etre parce qu'un joueur l'a prise
    bool doublon = false;                            // et la voiture partagee qu'elle est devenue existe ici a cote d'elle
    bool epave = false, conduite = false, sirene = false, fuit = false, sol = false, peur = false, melee = false, combat = false, arrive = false;
    std::uint8_t rond = 0, essais = 0;
    std::uint32_t balai = 0;                         // le balayage qui l'a vue en dernier
    int places = 0;
    float pres = 1e9f;                               // au plus pres d'un de ceux que cela concerne
    Ref sur{};                                       // sa voiture, s'il est assis
    Heure neeA, lueA, missionA, pasAvant;
};
enum class Etape : std::uint8_t { kVue, kNee, kLa };  // decrite ; nee ici, a preparer ; montree
enum class Geste : std::uint8_t { kRien, kRester, kAller, kMains, kSol };
// Une entite du maitre, et sa copie ici.
struct Copie {
    HnhMonde e{};
    Ref r{};
    Etape etape = Etape::kVue;
    bool voiture = false, decrite = false, voulue = false, entier = false, mort = false, unique = false;
    bool prete = false;                              // sa reserve de vie est posee, elle ne tombe plus toute seule
    bool modeleBon = false;                          // ce jeu connait son modele
    V3 ici;
    float pres = 1e9f;                               // de moi
    Heure vueA, connueA, neeA, refus, cacheeA, loinA, lueA;
    int pertes = 0;
    // un personnage
    Geste geste = Geste::kRien;
    int allure = 0, vraie = 0, plein = 0, sante = 0;
    V3 but;
    Heure ordreA, tourneA, mortA, assisA, sortA, sansVoitureA, ditA;
    float perte = 0;                                 // pas encore dite, sur mille
    std::uint32_t genreCoup = 0;
    bool forcer = false;                             // il rattrape son retard en courant
    // une voiture
    V3 lancee;
    Heure lanceeA;
    int places = 0;
    bool occupee = false, moteur = false, pousse = false;
    Heure voleeA, rejointA;                          // un joueur la prend, ailleurs : elle s'arrete, puis va la ou il s'est arrete
    V3 rejoint;
};
struct Naissance {
    std::uint64_t tache = 0, epingle = 0, modele = 0;
    std::uint32_t cle = 0;
    bool voiture = false, tenu = false;              // tenu : j'ai demande son modele, je dois le rendre
    V3 ou;
    Ref candidat{};
    Heure depuis, vuA, perteA;
};
struct Demande { std::uint64_t modele = 0; Heure a; };
struct Memoire {
    int niveau = -1;                                 // les essais en imposent un ; -1 : celui du launcher
    int verifie = 0;
    std::array<bool, kAides> a{};
    int role = 0;
    Heure roleA;
    float montee = 0;                                // de 0 a 1 : la part de la foule deja permise
    std::array<Heure, HNH_JOUEURS> laA{}, fraisA{};  // depuis quand chacun est la, et sa derniere nouvelle
    V3 moi;
    Ref maVoiture{}, autre{};                        // autre : l'autre personnage de l'histoire, que le joueur peut reprendre
    Heure autreA, imageA, etoilesA;
    int etoiles = 0;
    float image = 16;                                // duree d'une image, lissee
    // mon monde
    std::map<Cle, Suivie> suivies;
    std::vector<Suivie*> rang;                       // ceux que je decris, du plus proche au plus loin
    std::vector<Ref> liste;
    std::vector<HnhMonde> paquet;
    std::size_t aLire = 0;
    float reste = 0;
    Cle lent{};
    int neuves = 0;
    std::uint32_t balai = 0;
    std::uint16_t numero = 0;
    bool balaiVoitures = false, envoye = false, coupeVoitures = false;
    Heure balaiA, envoiA;
    // ses copies
    std::vector<HnhMonde> recus;
    std::map<std::uint32_t, Copie> copies;           // maitre << 16 | numero
    std::map<std::uint32_t, Heure> prises;           // celles qu'un joueur a prises : le maitre les decrit encore un instant
    struct Laissee { Ref r{}; Heure a; };
    std::vector<Laissee> laissees;                   // prises par un joueur : rendues au jeu quand plus personne ne les partage
    std::vector<Laissee> retenues;                   // trop jeunes pour etre rendues : elles attendent leurs trois secondes, meme apres la partie
    struct Vu { std::uint64_t modele = 0; Heure a; };
    std::array<Vu, HNH_VEHICULES + 1> partagees{};   // depuis quand chaque voiture partagee existe
    Naissance naissance;
    std::array<Naissance, 8> orphelines{};           // abandonnees en route ; elles survivent a la partie
    std::array<Demande, 3> demandes{};
    std::size_t aAnimer = 0;
    float resteAnimer = 0;
    int ratees = 0, rateesVoiture = 0, rateesGens = 0;
    int voulusP = 0, voulusV = 0, montresP = 0, montresV = 0, ambiantsP = 0, ambiantsV = 0;
    int butP = 0, butV = 0;                          // combien il y en aura une fois la montee finie : la rue ne se vide pas plus bas que cela
    std::vector<std::pair<float, Cle>> aCouper;
    Heure creeA, pause, pauseVoitures, sansVoitures, suspendu, choixA, accordA, coupeA, triA, nouvelleA, voituresA;
    int unite = 0;                                   // les angles du jeu : 0 inconnu, 1 radians, 2 degres
    // les coups
    std::uint32_t suite = 0;
    struct Recue { bool su = false; std::uint32_t suite = 0; float jetons = 20; Heure a; };
    std::array<Recue, HNH_JOUEURS> recues{};
    struct Due { std::uint16_t numero = 0; float force = 0; Heure a; };
    std::vector<Due> dues;                           // un coup sur quelqu'un de trop loin : applique des qu'il est entier
    // le compteur
    Heure noteA;
    unsigned coupes = 0, nees = 0, echecs = 0, coupsDits = 0, coupsRecus = 0;
    double depense = 0;                              // millisecondes passees ici depuis la derniere ligne
};
inline Memoire& M() { static Memoire m; return m; }

inline bool Pret() {
    Memoire& m = M();
    if (!m.verifie) {
        m.verifie = 1;
        for (const char* n : kIlFaut)
            if (!shvi::native_exists(std::string_view(n))) {
                Noter("hnh_monde : la fonction %s manque a ce jeu, le monde n'est pas partage", n);
                m.verifie = -1;
                break;
            }
        for (int k = 0; k < kAides; ++k) m.a[static_cast<std::size_t>(k)] = shvi::native_exists(std::string_view(kNomsAides[k]));
    }
    return m.verifie > 0;
}
inline bool SurEcran(const Ref& r) { return Jeu<bool>("IS_ENTITY_ON_SCREEN", r.lo, r.hi); }
inline bool EnMission(const Contexte& c, std::uint32_t place) { return place < HNH_JOUEURS && (c.etat[place].drapeaux & HNH_EN_MISSION) != 0; }
inline Copie* CopieDe(const Ref& r) {
    if (Quelquun(r)) for (auto& [cle, k] : M().copies) if (k.etape != Etape::kVue && Meme(k.r, r)) return &k;
    return nullptr;
}
// Un joueur, son personnage ici, une voiture partagee, une copie : ni decrit, ni coupe.
inline bool Reservee(const Contexte& c, const Ref& r) {
    const Memoire& m = M();
    if (!Quelquun(r) || Meme(r, c.moi) || Meme(r, m.autre) || Meme(r, pouvoirs::DuMenu()) || CopieDe(r)) return true;
    for (const Ref& p : c.pantin) if (Meme(p, r)) return true;
    for (const Ref& v : c.vehicule) if (Meme(v, r)) return true;
    for (const auto* liste : {&m.laissees, &m.retenues}) for (const auto& l : *liste) if (Meme(l.r, r)) return true;
#ifdef HNH_ONLINE_PANTINS
    if (pantins::DejaPris(r)) return true;
#endif
    return false;
}
inline std::uint32_t CleCopie(const HnhMonde& e) { return static_cast<std::uint32_t>(e.maitre) << 16 | e.numero; }
inline std::uint32_t CleVoiture(const HnhMonde& e) { return static_cast<std::uint32_t>(e.maitre) << 16 | e.dans; }
inline void Ordonner(const char* quoi, std::uint32_t t) { Jalon(Morceau::kMonde, quoi, t); }

// ================================================================== mon monde : le lister, puis le lire petit a petit
// Un genre a la fois, chacun toutes les deux secondes.
inline void Balayer(const Contexte& c, bool voitures) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (!m.balaiA.Depuis(t, voitures ? 1000 : 2000)) return;
    m.balaiA.Mettre(t);
    m.balaiVoitures = voitures && !m.balaiVoitures;
    constexpr int kAuPlus = 384;
    if (!tables::PeutLister(kAuPlus)) return;
    m.liste.resize(kAuPlus);
    const int n = shvi::world_get_all(m.balaiVoitures ? SHVI_ENTITY_VEHICLE : SHVI_ENTITY_PED, m.liste.data(), kAuPlus);
    if (n < 0) return;
    ++m.balai;
    for (int k = 0; k < std::min(n, kAuPlus); ++k) {
        const Ref r = m.liste[static_cast<std::size_t>(k)];
        if (!Quelquun(r)) continue;
        const auto [ou, neuve] = m.suivies.try_emplace(CleDe(r));
        Suivie& s = ou->second;
        s.balai = m.balai;
        if (!neuve) continue;
        s.r = r;
        s.voiture = m.balaiVoitures;
        s.neeA.Mettre(t);
        ++m.neuves;
    }
    if (n > kAuPlus) return;  // tout n'a pas ete dit : une absence ne prouve rien
    for (auto i = m.suivies.begin(); i != m.suivies.end();) {
        if (i->second.voiture != m.balaiVoitures || i->second.balai == m.balai) { ++i; continue; }
        std::erase(m.rang, &i->second);
        m.coupes += i->second.essais != 0;
        m.neuves -= !i->second.regardee;
        i = m.suivies.erase(i);
    }
}
inline void Regarder(Suivie& s, std::uint32_t t) {
    const Memoire& m = M();
    const Ref& r = s.r;
    s.regardee = true;
    --M().neuves;
    s.e.modele = Modele(r);
    s.e.genre = s.voiture ? HNH_G_VEHICULE : HNH_G_PIETON;
    s.e.siege = 0;
    s.e.cible = 0xFFFF;
    s.e.sante = 1000;
    if (!s.e.modele) s.jamais = true;
    else if (s.voiture) {
        s.places = Places(r);
        s.jamais = (m.a[kBateau] && Jeu<bool>("IS_THIS_MODEL_A_BOAT", s.e.modele)) || (m.a[kTrain] && Jeu<bool>("IS_THIS_MODEL_A_TRAIN", s.e.modele));
    } else {
        s.animal = m.a[kAnimal] && Jeu<bool>("GET_IS_ANIMAL", r.lo, r.hi);
        s.jamais = s.animal || Jeu<bool>("IS_PED_A_PLAYER", r.lo, r.hi);
    }
    s.mission = Jeu<bool>("IS_ENTITY_A_MISSION_ENTITY", r.lo, r.hi);
    s.missionA.Mettre(t);
}
// Une dizaine de questions au plus. Le programme du jeu a ete relu : chacune verifie le morceau qu'elle lit, meme sur un personnage simplifie.
inline bool Relire(const Contexte& c, Suivie& s, bool decrire) {  // faux : elle n'existe plus
    const Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    const Ref& r = s.r;
    if (!Vivant(r)) return false;
    s.lueA.Mettre(t);
    if (!s.regardee) Regarder(s, t);
    if (s.jamais) return true;
    if (s.missionA.Depuis(t, 2000)) {
        s.missionA.Mettre(t);
        s.mission = Jeu<bool>("IS_ENTITY_A_MISSION_ENTITY", r.lo, r.hi);
    }
    HnhMonde& e = s.e;
    const V3 p = Ou(r);
    if (!Fini(p)) return true;
    Vers(e.pos, p);
    e.temps_ms = t;
    s.lue = true;
    const std::uint8_t rond = s.rond++;
    if (!s.voiture && (rond % 2 == 0 || Quelquun(s.sur))) s.sur = SaVoiture(r);
    if (!decrire) return true;
    if (const V3 v = Vitesse(r); Fini(v) && Long(v) < 120) Vers(e.vitesse, v);
    if (const float cap = Jeu<float>("GET_ENTITY_HEADING", r.lo, r.hi) * kDeg; std::isfinite(cap)) e.cap = cap;
    const float allant = Plat(De(e.vitesse));
    std::uint32_t d = s.mission ? HNH_W_MISSION : 0;
    if (s.voiture) {
        if (rond % 4 == 0) {
            s.epave = Jeu<bool>("IS_ENTITY_DEAD", r.lo, r.hi);
            s.conduite = !s.epave && Quelquun(SurSiege(r, -1));
            s.sirene = s.conduite && m.a[kSirene] && Jeu<bool>("IS_VEHICLE_SIREN_ON", r.lo, r.hi);
        }
        if (s.epave) d |= HNH_W_EPAVE;
        if (s.conduite) d |= HNH_W_MOTEUR;
        if (s.sirene) d |= HNH_W_SIRENE;
        if (!s.conduite && allant < 0.3f) d |= HNH_W_GARE;
        e.sante = s.epave ? 0 : 1000;
        e.drapeaux = d;
        return true;
    }
    if (Jeu<bool>("IS_PED_DEAD_OR_DYING", r.lo, r.hi, true)) {
        e.sante = 0;
        e.drapeaux = d | HNH_W_MORT;
        return true;
    }
    if (rond % 2) {
        s.fuit = m.a[kFuite] && Jeu<bool>("IS_PED_FLEEING", r.lo, r.hi);
        s.sol = m.a[kChute] && Jeu<bool>("IS_PED_RAGDOLL", r.lo, r.hi);
    } else {
        s.peur = m.a[kIntimide] && Jeu<bool>("_IS_PED_INTIMIDATED", r.lo, r.hi);
        s.melee = m.a[kMelee] && Jeu<bool>("IS_PED_IN_MELEE_COMBAT", r.lo, r.hi);
    }
    if (rond % 8 == 1) {
        const float plein = static_cast<float>(std::max(1, Jeu<int>("GET_ENTITY_MAX_HEALTH", r.lo, r.hi, false)));
        e.sante = static_cast<std::uint16_t>(std::clamp(1000.0f * static_cast<float>(Jeu<int>("GET_ENTITY_HEALTH", r.lo, r.hi)) / plein, 1.0f, 1000.0f));
        e.cible = 0xFFFF;
        if (m.a[kCombat])
            for (std::uint32_t j = 0; j < HNH_JOUEURS && e.cible == 0xFFFF; ++j) {
                const Ref lui = j == c.ma_place ? c.moi : c.pantin[j];
                if (Quelquun(lui) && Jeu<bool>("IS_PED_IN_COMBAT", r.lo, r.hi, lui.lo, lui.hi)) e.cible = static_cast<std::uint16_t>(j);
            }
        s.combat = e.cible != 0xFFFF;
        if (m.a[kArme]) {
            alignas(16) std::uint64_t arme[2] = {};
            Jeu<bool>("GET_CURRENT_PED_WEAPON", r.lo, r.hi, shvi_p2u(arme), 0, false);
            e.arme = static_cast<std::uint32_t>(arme[0]);
        }
    }
    if (s.fuit) d |= HNH_W_FUIT;
    if (s.sol) d |= HNH_W_AU_SOL;
    if (s.peur) d |= HNH_W_PEUR;
    if (s.melee) d |= HNH_W_BAGARRE;
    if (s.combat) d |= HNH_W_VISE | (m.a[kTir] && Jeu<bool>("IS_PED_SHOOTING", r.lo, r.hi) ? HNH_W_TIRE : 0u);
    if (!Quelquun(s.sur) && !s.sol && allant >= 0.3f) d |= allant < 2.4f ? HNH_W_MARCHE : allant < 4.8f ? HNH_W_COURT : HNH_W_SPRINTE;
    e.drapeaux = d;
    return true;
}
inline void Oublier(Suivie& s) {
    Memoire& m = M();
    std::erase(m.rang, &s);
    m.coupes += s.essais != 0;
    m.neuves -= !s.regardee;
    m.suivies.erase(CleDe(s.r));
}
// Quelques-unes a chaque image : les neuves d'abord, puis celles que personne ne demande, une fois par seconde environ.
inline void LireLesAutres(const Contexte& c, bool tout) {
    Memoire& m = M();
    int lectures = m.neuves > 0 ? 8 : tout ? 5 : 3, regards = 48;
    for (; lectures > 0 && regards > 0 && !m.suivies.empty(); --regards) {
        auto i = m.suivies.upper_bound(m.lent);
        if (i == m.suivies.end()) { i = m.suivies.begin(); if (regards < 48 && m.lent == Cle{}) return; }
        m.lent = i->first;
        Suivie& s = i->second;
        const bool due = !s.regardee || (!s.enListe && s.lueA.Depuis(c.temps_ms, tout ? 400 : 900)) || s.lueA.Depuis(c.temps_ms, 2000);
        if (!due || (s.jamais && !s.lueA.Depuis(c.temps_ms, 5000))) continue;
        --lectures;
        if (!Relire(c, s, false)) Oublier(s);
    }
}

// ================================================================== le maitre : dire ce que les autres doivent voir
inline std::uint16_t Numeroter() {
    Memoire& m = M();
    for (;;) {  // au plus quelques centaines sont pris sur 65 535 ; un numero rendu n'est repris qu'au tour suivant, bien apres une minute
        if (!++m.numero) m.numero = 1;
        const std::uint16_t n = m.numero;
        if (std::none_of(m.suivies.begin(), m.suivies.end(), [n](const auto& s) { return s.second.e.numero == n; })) return n;
    }
}
// Sur quel siege de sa voiture est-il ? Celui d'avant d'abord. Faux : il en approche, ou il en sort.
inline bool Sieger(Suivie& s, const Suivie& v) {
    const auto la = [&](int siege) { return Meme(SurSiege(v.r, siege), s.r); };
    if (s.e.siege >= -1 && s.e.siege < v.places && la(s.e.siege)) return true;
    for (int k = -1; k < v.places; ++k) if (la(k)) { s.e.siege = static_cast<std::int16_t>(k); return true; }
    return false;
}
inline void Envoyer(Contexte& c, int niveau) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (!m.envoiA.Depuis(t, 125)) return;
    m.envoiA.Mettre(t);
    V3 ou[HNH_JOUEURS];
    int n = 0;
    ou[n++] = m.moi;
    for (std::uint32_t q = 0; q < HNH_JOUEURS; ++q)
        if (q != c.ma_place && (c.presents >> q & 1u) && c.frais[q] && Maitre(c, q) == c.ma_place) ou[n++] = De(c.etat[q].pos);
    std::vector<std::pair<float, Suivie*>> choix;
    for (auto& [cle, s] : m.suivies) {
        const bool avant = std::exchange(s.enListe, false);
        if (!s.lue || s.jamais || s.doublon || s.priseA.Recent(t, kPriseMs) || (niveau < 2 && (s.voiture || Quelquun(s.sur))) || Reservee(c, s.r)) continue;
        s.pres = 1e9f;
        float haut = 1e9f;
        for (int k = 0; k < n; ++k) {
            const V3 d = Moins(De(s.e.pos), ou[k]);
            if (const float x = Long(d); x < s.pres) s.pres = x, haut = std::fabs(d.z);
        }
        if (s.pres > (s.voiture ? kVoitureVueM : kPietonVuM) + (avant ? 10 : 0) || (s.voiture && haut > 40)) continue;  // un avion qui passe reste a chacun
        // Une voiture garee compte pour plus loin qu'elle n'est, et ce qui est de mission vient en dernier : le paquet a une taille.
        choix.emplace_back(s.pres * (s.voiture && !s.conduite ? 1.4f : 1.0f) + (s.mission ? 1000 : 0), &s);
    }
    std::sort(choix.begin(), choix.end(), [](const auto& a, const auto& b) { return a.first < b.first; });
    if (choix.size() > HNH_MONDE_MAX) choix.resize(HNH_MONDE_MAX);
    for (const auto& [d, s] : choix) {
        s->enListe = true;
        if (!s->e.numero) s->e.numero = Numeroter();
    }
    m.rang.clear();
    m.paquet.clear();
    for (const bool voitures : {true, false})  // une voiture avant ses occupants
        for (const auto& [d, s] : choix) {
            if (s->voiture != voitures) continue;
            m.rang.push_back(s);
            HnhMonde& e = s->e;
            e.dans = 0;
            if (Quelquun(s->sur)) {
                const auto v = m.suivies.find(CleDe(s->sur));
                if (v == m.suivies.end() || !v->second.enListe) continue;                    // dans une voiture que je ne decris pas : lui non plus
                if ((e.drapeaux & HNH_W_MORT) || Sieger(*s, v->second)) {
                    e.dans = v->second.e.numero;
                    std::memcpy(e.vitesse, v->second.e.vitesse, sizeof(e.vitesse));
                    std::memcpy(e.pos, v->second.e.pos, sizeof(e.pos));
                    e.temps_ms = v->second.e.temps_ms;
                }
            }
            if (s->mission) e.drapeaux |= HNH_W_MISSION;  // sa toute premiere description n'a pas encore ses drapeaux
            m.paquet.push_back(e);
        }
    static const HnhMonde rien{};
    c.api->envoyer_monde(m.paquet.empty() ? &rien : m.paquet.data(), static_cast<std::uint32_t>(m.paquet.size()));
    m.envoye = true;
}
// Chacun de ceux que je decris est relu six ou sept fois par seconde, quelques-uns a chaque image.
inline void LireLeRang(const Contexte& c, float dt) {
    Memoire& m = M();
    m.reste = std::min(m.reste + static_cast<float>(m.rang.size()) * dt / 0.150f, 24.0f);
    for (; m.reste >= 1 && !m.rang.empty(); m.reste -= 1) {
        if (m.aLire >= m.rang.size()) m.aLire = 0;
        Suivie* const s = m.rang[m.aLire++];
        if (!Relire(c, *s, true)) Oublier(*s);
    }
}

// Un ami a blesse, chez lui, la copie de quelqu'un qui vit ici. Le vrai recoit le coup.
inline void Blesser(const Contexte& c, Suivie& s, float force) {
    const Ref& r = s.r;
    const int plein = std::max(1, Jeu<int>("GET_ENTITY_MAX_HEALTH", r.lo, r.hi, false)), sante = Jeu<int>("GET_ENTITY_HEALTH", r.lo, r.hi);
    if (sante <= 0) return;
    const int reste = force >= 1000 ? 0 : std::max(0, sante - std::max(1, static_cast<int>(std::lround(static_cast<float>(plein) * force / 1000.0f))));
    Ordonner("coup recu", c.temps_ms);
    Jeu("SET_ENTITY_HEALTH", r.lo, r.hi, reste, std::uint64_t{0}, std::uint64_t{0}, false, false);
    ++M().coupsRecus;
}
// Un ami monte, chez lui, dans la copie de cette voiture. Ici ses passants en descendent : elle s'arrete la, et hnh_online_vehicules.hpp la partage.
inline void VoiturePrise(const Contexte& c, Suivie& s) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    s.priseA.Mettre(t);
    s.pasAvant.Attendre(t, 3000);
    for (int k = -1; k < s.places && k < 8; ++k) {
        const Ref la = SurSiege(s.r, k);
        if (!Quelquun(la) || Reservee(c, la) || Jeu<bool>("IS_PED_A_PLAYER", la.lo, la.hi) || Jeu<bool>("IS_ENTITY_A_MISSION_ENTITY", la.lo, la.hi) ||
            !tables::Entier(la, Long(Moins(De(s.e.pos), m.moi)) < kEntierM)) continue;
        Ordonner("faire descendre", t);
        Jeu("TASK_LEAVE_ANY_VEHICLE", la.lo, la.hi, 0, 0);
    }
}
inline Suivie* ParNumero(std::uint32_t numero) {
    if (numero) for (auto& [cle, s] : M().suivies) if (s.e.numero == numero) return &s;
    return nullptr;
}
inline void Recevoir(Contexte& c, const HnhEvenement& e) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms, genre = e.numero & 0xFFFFu, de = e.de;
    if (m.role != 1 || de >= HNH_JOUEURS || de == c.ma_place || !(c.presents >> de & 1u) || Maitre(c, de) != c.ma_place || !c.frais[de]) return;
    if (genre < 1 || genre > 3 || !(e.force >= 0) || e.force > 1000 || (e.a & 0xFFFFFFFFull) > 0xFFFF) return;
    Memoire::Recue& qui = m.recues[de];
    const std::uint32_t suite = static_cast<std::uint32_t>(e.b);
    if (qui.su && static_cast<std::int32_t>(suite - qui.suite) <= 0) return;  // deja applique
    qui.jetons = std::min(20.0f, qui.jetons + (qui.a.su ? static_cast<float>(t - qui.a.a) * 0.02f : 0.0f));  // vingt coups par seconde, tous passants confondus
    qui.a.Mettre(t);
    if (qui.jetons < 1) return;
    qui.jetons -= 1;
    qui.su = true;
    qui.suite = suite;
    Suivie* const s = ParNumero(static_cast<std::uint32_t>(e.a));
    if (!s || s->mission || s->jamais || Reservee(c, s->r) || !Vivant(s->r)) return;
    const V3 ici = Ou(s->r);
    const float loin = Long(Moins(ici, De(c.etat[de].pos)));
    if (Jeu<bool>("IS_ENTITY_A_MISSION_ENTITY", s->r.lo, s->r.hi)) return;
    if (s->voiture) {  // force nulle sur une voiture : il la prend. Une voiture abimee, elle, ne se dit pas
        if (genre == 3 && e.force == 0 && loin < 60) VoiturePrise(c, *s);
        return;
    }
    if (!(e.force > 0) || loin > (genre == 1 ? 8.0f : genre == 2 ? 180.0f : 18.0f) || Long(Moins(ici, De(e.pos))) > 25) return;
    if (tables::Entier(s->r, Long(Moins(ici, m.moi)) < kEntierM)) Blesser(c, *s, e.force);
    else if (m.dues.size() < 16) { m.dues.push_back({s->e.numero, e.force, {}}); m.dues.back().a.Attendre(t, 8000); }
}
inline void AppliquerLesDues(const Contexte& c) {
    Memoire& m = M();
    for (std::size_t k = m.dues.size(); k-- > 0;) {
        const Memoire::Due d = m.dues[k];
        Suivie* const s = ParNumero(d.numero);
        const bool la = s && Vivant(s->r);
        if (la && d.a.Attend(c.temps_ms) && !tables::Entier(s->r, Long(Moins(De(s->e.pos), m.moi)) < kEntierM)) continue;
        if (la && d.a.Attend(c.temps_ms) && !s->mission) Blesser(c, *s, d.force);
        m.dues.erase(m.dues.begin() + static_cast<std::ptrdiff_t>(k));
    }
}

// ================================================================== celui qui depend : faire naitre une copie, la preparer, la rendre
inline void RendreModele(std::uint64_t modele) { if (modele) Jeu("SET_MODEL_AS_NO_LONGER_NEEDED", modele); }
inline void Lacher(Naissance& n) {
    if (n.epingle) shvi::script_object_unpin(n.epingle);
    if (n.tenu) RendreModele(n.modele);
    n = Naissance{};
}
// 1 : elle est la, la meme depuis 48 ms. 0 : pas encore. -1 : le jeu a refuse.
inline int Arrivee(Naissance& n, Ref* faite, std::uint32_t t) {
    std::uint64_t q[7] = {};
    if (!tables::Lire(n.tache, q)) {
        if (!n.perteA.su) n.perteA.Mettre(t);
        return n.perteA.Depuis(t, 20000) ? -1 : 0;  // une lecture manquee ne prouve rien
    }
    n.perteA.Oter();
    const Ref lue{q[5], q[6]};
    if (!Quelquun(lue)) return (q[2] >> 16 & 0xFF) == 5 ? -1 : 0;
    if (!Meme(lue, n.candidat)) { n.candidat = lue; n.vuA.Mettre(t); return 0; }
    *faite = lue;
    return n.vuA.Depuis(t, 48) ? 1 : 0;
}
// Seulement ce que ce morceau a fait naitre. Simplifie, il est rendu au jeu : DELETE_PED ne fait alors rien, sans le dire (lu : 0x1a233b3).
// Faux : il est encore la, au jeu.
inline bool Supprimer(Ref ped, std::uint64_t modele, std::uint32_t t) {
    const Ref moi = Jeu<Ref>("PLAYER_PED_ID");
    if (!Vivant(ped) || Meme(ped, moi) || Modele(ped) != modele) return true;
    if (const float loin = Quelquun(moi) ? Long(Moins(Ou(ped), Ou(moi))) : 1e9f; !(loin < kOrdreM) || !tables::Entier(ped, loin < kEntierM)) {
        Jeu("SET_BLOCKING_OF_NON_TEMPORARY_EVENTS", ped.lo, ped.hi, false);
        Jeu("SET_PED_KEEP_TASK", ped.lo, ped.hi, false);
        Ordonner("rendre un passant", t);
        Jeu("SET_PED_AS_NO_LONGER_NEEDED", shvi_p2u(&ped));
        return false;
    }
    Ordonner("retirer un passant", t);
    Jeu("DELETE_PED", shvi_p2u(&ped));
    return true;
}
// En mode stable, une voiture n'est jamais effacee : elle est rendue au jeu, qui la range quand personne ne regarde. Trop jeune, elle attend :
// rangee avant ses trois secondes, elle laisserait sa case prise pour toujours (hnh_online_tables.hpp).
inline void RendreVoiture(Ref v, const Heure& neeA, std::uint32_t t) {
    if (!Vivant(v)) return;
    if (!neeA.Depuis(t, kJeuneMs) || (!neeA.Depuis(t, 20000) && tables::EncoreEnCours(v))) return M().retenues.push_back({v, neeA});
    Ordonner("rendre une voiture", t);
    Jeu("SET_VEHICLE_AS_NO_LONGER_NEEDED", shvi_p2u(&v));
}
inline void Abandonner(std::uint32_t t) {  // plus personne ne l'attend : elle sera retiree en arrivant
    Memoire& m = M();
    if (!m.naissance.epingle) return;
    for (Naissance& o : m.orphelines)
        if (!o.epingle) {
            o = m.naissance;
            o.depuis.Mettre(t);
            m.naissance = Naissance{};
            return;
        }
    Lacher(m.naissance);
}
// Vrai tant qu'il en reste une. La page l'appelle aussi apres la fin.
inline bool finir(std::uint32_t t) {
    Memoire& m = M();
    bool reste = false;
    for (Naissance& o : m.orphelines) {
        if (!o.epingle) continue;
        Ref faite{};
        const int la = Arrivee(o, &faite, t);
        if (la == 0 && !o.depuis.Depuis(t, kOrphelinMs)) { reste = true; continue; }
        if (la > 0) {
            Heure neeA;
            neeA.Mettre(t);
            if (o.voiture) RendreVoiture(faite, neeA, t);
            else Supprimer(faite, o.modele, t);
        }
        Lacher(o);
    }
    if (!m.retenues.empty()) {
        std::vector<Memoire::Laissee> l;
        l.swap(m.retenues);
        for (const auto& v : l) RendreVoiture(v.r, v.a, t);  // celles qui n'ont pas l'age y retournent
    }
    return reste || !m.retenues.empty();
}
inline void Echouer(Copie* k, bool voiture, std::uint32_t t) {
    Memoire& m = M();
    ++m.echecs;
    m.pause.Attendre(t, m.ratees < 1 ? 3000 : m.ratees < 2 ? 10000 : 30000);
    ++m.ratees;
    if (k) k->refus.Attendre(t, 15000);
    if (voiture && ++m.rateesVoiture >= 4) {  // le niveau 2 redevient un niveau 1 : la circulation est rendue a ce PC
        m.rateesVoiture = 0;
        m.sansVoitures.Attendre(t, 120000);
        Noter("hnh_monde voitures suspendues deux minutes");
    }
    if (!voiture && ++m.rateesGens >= 4) {   // et le niveau 1 un niveau 0 : mieux vaut sa propre foule qu'une rue qui se vide
        m.rateesGens = 0;
        m.suspendu.Attendre(t, 180000);
        Noter("hnh_monde foule suspendue trois minutes");
    }
}
// Quelqu'un ou quelque chose est-il trop pres de cet endroit ? Le jeu ne finit jamais une naissance dans une foule serree.
inline bool Encombre(const Contexte& c, const V3& p, float marge) {
    const Memoire& m = M();
    const auto pres = [&](const V3& a) { const V3 d = Moins(a, p); return Plat(d) < marge && std::fabs(d.z) < 3; };
    if (pres(m.moi)) return true;
    for (std::uint32_t j = 0; j < HNH_JOUEURS; ++j) if (j != c.ma_place && Quelquun(c.pantin[j]) && c.frais[j] && pres(De(c.etat[j].pos))) return true;
    for (const auto& [cle, s] : m.suivies) if (s.lue && !s.animal && pres(De(s.e.pos))) return true;
    for (const auto& [cle, k] : m.copies) if (k.etape != Etape::kVue && pres(k.ici)) return true;
    return false;
}
// Une voiture demandee a moins de trois metres de quelqu'un ne finit jamais de naitre (mesure de VI:MP), ni dans une autre voiture. Les voitures se
// jugent dans le repere de celle qui doit naitre : deux voitures garees cote a cote ne se genent pas. Les places connues datent un peu : relues de pres.
// 0 : libre. 1 : quelqu'un a pied. 2 : une voiture ; la meme, garee la dans chaque monde, ne se double donc pas.
inline int PlacePrise(const Contexte& c, const V3& ou, float cap) {
    const Memoire& m = M();
    const float a = cap * kRad, dx = -std::sin(a), dy = std::cos(a);
    const auto corps = [&ou](const V3& autre) { const V3 d = Moins(autre, ou); return std::fabs(d.z) < 2.5f && Plat(d) < 3.3f; };
    const auto tole = [&](const V3& autre) {
        const V3 d = Moins(autre, ou);
        return std::fabs(d.z) < 2 && std::fabs(d.x * dx + d.y * dy) < 4.6f && std::fabs(d.y * dx - d.x * dy) < 1.9f;
    };
    if (Quelquun(m.maVoiture) && tole(m.moi)) return 2;
    bool gens = corps(m.moi);
    for (std::uint32_t j = 0; j < HNH_JOUEURS && !gens; ++j) gens = j != c.ma_place && Quelquun(c.pantin[j]) && Vivant(c.pantin[j]) && corps(Ou(c.pantin[j]));
    for (std::uint32_t n = 1; n <= HNH_VEHICULES; ++n) if (Quelquun(c.vehicule[n]) && tole(Ou(c.vehicule[n]))) return 2;
    for (const auto& [cle, k] : m.copies) {
        if (k.etape == Etape::kVue) continue;
        if (k.voiture && tole(k.ici)) return 2;
        const bool assis = !k.voiture && k.e.dans && k.assisA.su && k.assisA.Depuis(c.temps_ms, 300);
        gens = gens || (!k.voiture && !assis && corps(k.ici));
    }
    for (const auto& [cle, s] : m.suivies) {
        if (!s.lue || Quelquun(s.sur) || (gens && !s.voiture) || Long(Moins(De(s.e.pos), ou)) > 9 || !Vivant(s.r)) continue;
        const V3 la = Ou(s.r);
        if (s.voiture && tole(la)) return 2;
        gens = gens || (!s.voiture && corps(la));
    }
    return gens ? 1 : 0;
}
// Le modele d'un personnage se demande avant. Trois d'avance, pas plus. Une voiture le charge elle-meme.
inline bool ModelePret(std::uint64_t modele, std::uint32_t t) {
    Memoire& m = M();
    for (Demande& d : m.demandes) if (d.modele == modele) return (Jeu<std::uint64_t>("HAS_MODEL_LOADED", modele) & 0xFF) != 0;
    for (Demande& d : m.demandes)
        if (!d.modele) {
            d.modele = modele;
            d.a.Mettre(t);
            Jeu("REQUEST_MODEL", modele, false);
            break;
        }
    return false;
}
inline bool VoituresPossibles() {
    static const bool permis = [] { const char* v = std::getenv("SHVI_EXPERIMENTAL_VEHICLE"); return v && !std::strcmp(v, "1"); }();
    return permis;
}
inline Copie* SaVoitureIci(const HnhMonde& e) {
    const auto i = M().copies.find(CleVoiture(e));
    return i != M().copies.end() && i->second.voiture && i->second.etape == Etape::kLa ? &i->second : nullptr;
}
// Un occupant nait a cote de sa voiture, jamais dedans : a la portiere, comme les autres joueurs.
inline V3 ALaPortiere(const HnhMonde& e, const V3& voiture, float cap) {
    const float a = cap * kRad, cote = e.siege == -1 || e.siege == 1 ? -3.1f : 3.1f, arriere = e.siege > 0 ? -1.4f : 0.0f;
    return Plus(voiture, {std::cos(a) * cote - std::sin(a) * arriere, std::sin(a) * cote + std::cos(a) * arriere, 0});
}
// Celle qu'il faut faire naitre maintenant : la plus proche, sauf si elle surgirait sous mes yeux.
inline Copie* Prochaine(const Contexte& c) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    std::vector<std::pair<float, Copie*>> choix;
    for (auto& [cle, k] : m.copies) {
        if (!k.voulue || !k.decrite || k.etape != Etape::kVue || k.refus.Attend(t)) continue;
        if (!k.voiture && k.e.dans) {
            const Copie* v = SaVoitureIci(k.e);
            if (!v || !v->neeA.Depuis(t, 150)) continue;
            choix.emplace_back(k.e.siege == -1 ? -1.0f : k.pres, &k);  // une voiture ne roule pas longtemps sans personne au volant
            continue;
        }
        // Ni vide ni double : on ne remplit pas plus vite que l'ancienne foule ne part, sauf une de temps en temps.
        const int la = k.voiture ? m.ambiantsV + m.montresV : m.ambiantsP + m.montresP, but = k.voiture ? m.butV : m.butP;
        if (la >= but + 4 && !m.creeA.Depuis(t, 1500)) continue;
        if (k.voiture && m.pauseVoitures.Attend(t)) continue;
        choix.emplace_back(k.pres, &k);
    }
    std::sort(choix.begin(), choix.end(), [](const auto& a, const auto& b) { return a.first < b.first; });
    int demandes = 0, vues = 0;
    Copie* bonne = nullptr;
    for (const auto& [d, k] : choix) {
        // Mort avant que je l'aie vu : il naitrait debout. Seulement quand personne ne regarde.
        const bool mort = !k->voiture && (k->e.drapeaux & HNH_W_MORT) != 0;
        if (mort && (d < 15 || !m.a[kBoule])) continue;
        if (!k->voiture && demandes < 3) {
            ++demandes;
            if (k->modeleBon || (k->modeleBon = Est("IS_MODEL_A_PED", k->e.modele))) ModelePret(k->e.modele, t);
        }
        if (bonne) { if (demandes >= 3) break; continue; }
        if (mort || (!k->e.dans && d < 35 && m.a[kBoule] && k->connueA.Recent(t, 2500))) {
            const V3 p = De(k->e.pos);
            if (++vues > 4 || Jeu<bool>("IS_SPHERE_VISIBLE", XY(p), p.z, 1.0f)) continue;  // vivant, il attend que je regarde ailleurs : pas plus de 2,5 s
        }
        bonne = k;
    }
    return bonne;
}
inline void FinirNaissance(Contexte& c) {
    Memoire& m = M();
    Naissance& n = m.naissance;
    const std::uint32_t t = c.temps_ms;
#ifdef HNH_ONLINE_PANTINS
    if (n.depuis.Recent(t, 900)) {  // une naissance a la fois, avec les personnages des joueurs et leurs voitures ; elles ne m'attendent pas plus
        pantins::g.demande = true;
        pantins::g.demandeA = t;
        pantins::VoitureEnCreation(t);
    }
#endif
    Ref faite{};
    const int la = Arrivee(n, &faite, t);
    const auto i = m.copies.find(n.cle);
    Copie* const k = i != m.copies.end() ? &i->second : nullptr;
    if (la == 0) {
        if (!n.depuis.Depuis(t, kAbandonMs)) return;
        const bool voiture = n.voiture;
        Abandonner(t);
        Echouer(k, voiture, t);
        return;
    }
    if (la < 0) Echouer(k, n.voiture, t);
    else if (Vivant(faite) && !Reservee(c, faite) && Modele(faite) == n.modele) {
        m.ratees = 0;
        (n.voiture ? m.rateesVoiture : m.rateesGens) = 0;
        if (k && k->etape == Etape::kVue && k->decrite && k->voulue && k->e.modele == n.modele && k->voiture == n.voiture) {
            const HnhMonde e = k->e;
            const Heure vue = k->vueA, connue = k->connueA;
            const int pertes = k->pertes;
            *k = Copie{};
            k->modeleBon = true;
            k->e = e; k->vueA = vue; k->connueA = connue; k->pertes = pertes;
            k->voiture = n.voiture;
            k->decrite = k->voulue = true;
            k->r = faite;
            k->ici = n.ou;
            k->etape = Etape::kNee;
            k->neeA.Mettre(t);
            ++m.nees;
        } else if (n.voiture) {
            Heure neeA;
            neeA.Mettre(t);
            RendreVoiture(faite, neeA, t);
        } else Supprimer(faite, n.modele, t);
    }
    Lacher(n);
}
inline void Naitre(Contexte& c) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    for (Demande& d : m.demandes)  // demande et jamais servi : rendu
        if (d.modele && d.a.Depuis(t, 12000)) {
            if ((Jeu<std::uint64_t>("HAS_MODEL_LOADED", d.modele) & 0xFF) == 0)  // ce jeu n'y arrive pas : une minute sans eux
                for (auto& [cle, k] : m.copies) if (!k.voiture && k.e.modele == d.modele) k.refus.Attendre(t, 60000);
            RendreModele(d.modele);
            d = Demande{};
        }
    if (m.naissance.epingle) return FinirNaissance(c);
    if (!m.creeA.Depuis(t, 200 + static_cast<std::uint32_t>(600 * (1 - m.montee))) || m.pause.Attend(t)) return;
    if (std::all_of(m.orphelines.begin(), m.orphelines.end(), [](const Naissance& o) { return o.epingle != 0; })) return;  // ce jeu ne finit plus rien
#ifdef HNH_ONLINE_PANTINS
    if (pantins::EnCreation(t) || pantins::VoitureOccupee(t)) return;  // les joueurs d'abord
#endif
    if (vehicules::M().creation.epingle) return;
    Copie* const k = Prochaine(c);
    if (!k) return;
    const HnhMonde& e = k->e;
    if (!k->modeleBon && !(k->modeleBon = Est(k->voiture ? "IS_MODEL_A_VEHICLE" : "IS_MODEL_A_PED", e.modele))) return k->refus.Attendre(t, 600000);
    V3 ou = De(e.pos);
    float cap = e.cap;
    if (k->voiture) {
        if (tables::TropDeVoitures()) return m.pauseVoitures.Attendre(t, 2000);  // les passants, eux, continuent de naitre
        ou = Plus(ou, Fois(De(e.vitesse), 0.2f));  // elle roule : la ou elle sera quand elle arrivera
        int prise = PlacePrise(c, ou, cap);
        // Quelqu'un est trop pres : un peu plus loin sur son axe, et sa vitesse la ramene. Une voiture garee ne glisse pas sous mes yeux : elle attend.
        if (prise == 1 && (Plat(De(e.vitesse)) > 2 || k->pres > 30))
            for (const float d : {-4.5f, 4.5f, -6.5f, 6.5f}) {
                const V3 p = Plus(ou, {-std::sin(cap * kRad) * d, std::cos(cap * kRad) * d, 0});
                if (PlacePrise(c, p, cap)) continue;
                ou = p;
                prise = 0;
                break;
            }
        if (prise) return k->refus.Attendre(t, 700);
    } else {
        if (!ModelePret(e.modele, t)) return k->refus.Attendre(t, 250);  // les autres passent en attendant
        if (e.dans) {
            const Copie* v = SaVoitureIci(e);
            if (!v) return;
            ou = ALaPortiere(e, Plus(v->ici, Fois(De(v->e.vitesse), 0.2f)), v->e.cap);
            cap = v->e.cap;
        } else if (Encombre(c, ou, 3.0f)) {  // un pas de cote, et il finit a pied
            bool libre = false;
            for (int d = 0; d < 8 && !libre; ++d) {
                const float a = static_cast<float>(d) * 0.7853982f;
                const V3 p = Plus(De(e.pos), {std::cos(a) * 3.2f, std::sin(a) * 3.2f, 0});
                if (!Encombre(c, p, 3.0f)) ou = p, libre = true;
            }
            if (!libre && Encombre(c, ou, 1.3f)) return k->refus.Attendre(t, 1500);
        }
    }
    std::uint64_t a[13] = {};
    a[0] = e.modele;
    if (k->voiture) {  // le meme appel que hnh_online_vehicules.hpp
        a[3] = 0xFFFFFFFFull << 32;
        a[4] = XY(ou);
        a[5] = shvi_f2u(ou.z);
        a[6] = shvi_f2u(cap * kRad);
        a[7] = 1ull << 16;
        a[8] = 1ull << 40;
        a[10] = shvi_f2u(-1.0f) << 32;
    } else {           // et que hnh_online_pantins.hpp
        a[1] = XY(ou);
        a[2] = shvi_f2u(ou.z);
        a[3] = shvi_f2u(cap * kRad);
        a[6] = a[10] = 1;
    }
    Naissance n;
    n.modele = e.modele;
    n.cle = CleCopie(e);
    n.voiture = k->voiture;
    n.ou = ou;
    n.depuis.Mettre(t);
    m.creeA.Mettre(t);
    Ordonner(k->voiture ? "creer une voiture" : "creer un passant", t);
    if (shvi::script_function_call(0x48391B87u, k->voiture ? 0xFFFFFF01u : 0x18247u, a, 13, &n.tache, 1) != SHVI_OK || !n.tache ||
        shvi::script_object_pin(n.tache, &n.epingle) != SHVI_OK || !n.epingle) return Echouer(k, k->voiture, t);
    if (!k->voiture) for (Demande& d : m.demandes) if (d.modele == n.modele) { n.tenu = true; d = Demande{}; break; }
    m.naissance = n;
#ifdef HNH_ONLINE_PANTINS
    pantins::g.demande = true;
    pantins::g.demandeA = t;
    pantins::VoitureEnCreation(t);
#endif
}

// Elle suit le maitre et lui seul : ni peur, ni fuite, ni chute decidees ici. Seuls mes coups comptent, et sa reserve de vie est assez grande pour
// que ce soit lui qui decide de sa mort (comme hnh_online_combat.hpp pour les autres joueurs).
inline void Preparer(Copie& k) {
    const Memoire& m = M();
    const Ref& r = k.r;
    const bool ordres = k.entier && k.pres < kOrdreM;
    if (m.a[kVisible] && ordres) Jeu("SET_ENTITY_VISIBLE", r.lo, r.hi, true);  // elle nait visible ; lu sur un passant simplifie : 0xa9c2fd
    if (m.a[kOpaque]) Jeu("SET_ENTITY_ALPHA", r.lo, r.hi, 255, false);
    // Elle nait deja a nous. On ne le redemande que si le jeu dit le contraire : sur un passant simplifie, cette fonction a ferme des jeux.
    // Pas quelqu'un d'assis : hnh_online_vehicules.hpp ne fait jamais descendre un personnage de mission de la voiture qu'un joueur prend.
    if (m.a[kMission] && ordres && !k.e.dans && !Jeu<bool>("IS_ENTITY_A_MISSION_ENTITY", r.lo, r.hi)) Jeu("SET_ENTITY_AS_MISSION_ENTITY", r.lo, r.hi, true, true);
    Jeu("SET_BLOCKING_OF_NON_TEMPORARY_EVENTS", r.lo, r.hi, true);
    Jeu("SET_PED_KEEP_TASK", r.lo, r.hi, true);
    if (ordres) Jeu("SET_PED_CAN_RAGDOLL", r.lo, r.hi, false);
    if (m.a[kImpact]) Jeu("SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT", r.lo, r.hi, false);
    if (m.a[kSeulJoueur]) { Jeu("SET_ENTITY_ONLY_DAMAGED_BY_PLAYER", r.lo, r.hi, true); k.unique = true; }
    k.vraie = std::clamp(Jeu<int>("GET_ENTITY_MAX_HEALTH", r.lo, r.hi, false), 1, 100000);
    k.plein = k.vraie * 10;
    k.prete = ordres;
    if (!ordres) { k.plein = k.vraie; k.sante = Jeu<int>("GET_ENTITY_HEALTH", r.lo, r.hi); return; }
    Jeu("SET_PED_MAX_HEALTH", r.lo, r.hi, k.plein);
    Jeu("SET_ENTITY_HEALTH", r.lo, r.hi, k.plein, std::uint64_t{0}, std::uint64_t{0}, false, false);
    k.sante = k.plein;
}
// Rendue au jeu telle qu'il l'aurait faite : il la fait vivre, et la range quand personne ne regarde.
inline void Liberer(Copie& k, std::uint32_t t) {
    Memoire& m = M();
    Ref r = k.r;
    const bool la = k.etape != Etape::kVue && Vivant(r);
    if (la && k.voiture) RendreVoiture(r, k.neeA, t);
    else if (la) {
        const bool mort = Jeu<bool>("IS_PED_DEAD_OR_DYING", r.lo, r.hi, true);
        if (!mort && k.vraie > 0 && k.pres < kOrdreM && tables::Entier(r, k.pres < kEntierM)) {
            Jeu("SET_PED_MAX_HEALTH", r.lo, r.hi, k.vraie);
            Jeu("SET_ENTITY_HEALTH", r.lo, r.hi, std::max(1, k.vraie * std::max<int>(1, k.e.sante) / 1000), std::uint64_t{0}, std::uint64_t{0}, false, false);
            Jeu("SET_PED_CAN_RAGDOLL", r.lo, r.hi, true);
            if (m.a[kFlaner] && !Quelquun(SaVoiture(r))) Jeu("TASK_WANDER_STANDARD", r.lo, r.hi, Jeu<float>("GET_ENTITY_HEADING", r.lo, r.hi), 0);
        }
        if (m.a[kImpact]) Jeu("SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT", r.lo, r.hi, true);
        if (k.unique) Jeu("SET_ENTITY_ONLY_DAMAGED_BY_PLAYER", r.lo, r.hi, false);
        Jeu("SET_BLOCKING_OF_NON_TEMPORARY_EVENTS", r.lo, r.hi, false);
        Jeu("SET_PED_KEEP_TASK", r.lo, r.hi, false);
        Ordonner("rendre un passant", t);
        Jeu("SET_PED_AS_NO_LONGER_NEEDED", shvi_p2u(&r));
    }
    if (la) {  // elle redevient une entite de mon jeu comme une autre : a decrire si je deviens le maitre, a couper sinon
        const auto [ou, neuve] = m.suivies.try_emplace(CleDe(k.r));
        Suivie& s = ou->second;
        if (neuve) ++m.neuves;
        s.r = k.r;
        s.voiture = k.voiture;
        s.balai = m.balai + 1;
        s.neeA = k.neeA;
        Vers(s.e.pos, k.ici);
        if (k.voiture) { s.e.modele = k.e.modele; s.renduA.Mettre(t); }
    }
    k.r = {};
    k.etape = Etape::kVue;
}
// Elle n'a plus a etre montree. Hors de vue : retiree. Sous mes yeux : rendue au jeu, elle ne disparait pas d'un coup.
inline void Partir(Copie& k, std::uint32_t t) {
    if (k.etape == Etape::kVue) return;
    Copie* const v = !k.voiture && k.e.dans ? SaVoitureIci(k.e) : nullptr;
    const bool sansElle = v && v->voulue && v->decrite;  // sa voiture reste : rendu au jeu, il partirait avec
    if (k.voiture || !Vivant(k.r) || (!sansElle && k.pres < kPietonM + 25 && SurEcran(k.r))) Liberer(k, t);
    else if (!Supprimer(k.r, k.e.modele, t) && sansElle && k.e.siege == -1) v->mort = true;  // le jeu la conduit maintenant : je n'y touche plus
    k.r = {};
    k.etape = Etape::kVue;
    k.geste = Geste::kRien;
}
// Un joueur l'a prise, ou va la prendre : elle quitte ce morceau, qui ne la rendra au jeu que lorsque plus personne ne la partagera.
inline void Detacher(std::uint32_t cle, std::uint32_t t) {
    Memoire& m = M();
    const auto i = m.copies.find(cle);
    if (i == m.copies.end()) return;
    m.laissees.push_back({i->second.r, {}});
    m.laissees.back().a.Mettre(t);
    m.prises[cle].Mettre(t);
    m.copies.erase(i);
}
// Un message HW : un coup sur un passant du maitre, ou « je prends cette voiture » (force nulle). Faux : refuse, a redire.
inline bool Dire(Contexte& c, const HnhMonde& qui, std::uint32_t genre, float force, std::uint32_t arme, const V3& ou) {
    HnhEvenement e{};
    e.sorte = HNH_EV_MESSAGE;
    e.de = c.ma_place;
    e.vers = qui.maitre;
    e.numero = 0x48570000u | genre;
    e.a = qui.numero | static_cast<std::uint64_t>(arme) << 32;
    e.b = ++M().suite;
    e.force = std::clamp(force, 0.0f, 1000.0f);
    Vers(e.pos, ou);
    return c.api && c.api->envoyer_evenement && c.api->envoyer_evenement(&e) >= 0;
}
// Un message HV, a tous : cette voiture de la foule vient d'etre prise. Sans lui, un autre invite l'apprend quand le maitre se tait, une a trois
// secondes plus tard, et sa copie a roule jusque-la : mesure a quatre avec la vraie bibliotheque, 7 a 10 m, et deux voitures au lieu d'une.
inline bool AnnoncerPrise(Contexte& c, std::uint32_t maitre, std::uint32_t numero, const V3& ou) {
    HnhEvenement e{};
    e.sorte = HNH_EV_MESSAGE;
    e.de = c.ma_place;
    e.vers = 0xFFFFFFFFu;
    e.numero = kPriseParUnJoueur;
    e.a = numero | static_cast<std::uint64_t>(maitre) << 32;
    Vers(e.pos, ou);
    return c.api && c.api->envoyer_evenement && c.api->envoyer_evenement(&e) >= 0;
}
inline void ApprendrePrise(Contexte& c, const HnhEvenement& e) {
    Memoire& m = M();
    const std::uint32_t maitre = static_cast<std::uint32_t>(e.a >> 32), numero = static_cast<std::uint32_t>(e.a);
    if (m.role != 2 || e.de >= HNH_JOUEURS || e.de == c.ma_place || !(c.presents >> e.de & 1u) || numero < 1 || numero > 0xFFFF) return;
    if (maitre >= HNH_JOUEURS || maitre != Maitre(c, c.ma_place) || Maitre(c, e.de) != maitre) return;
    const auto i = m.copies.find(maitre << 16 | numero);
    if (i == m.copies.end() || !i->second.voiture || i->second.voleeA.Recent(c.temps_ms, 6000)) return;
    i->second.voleeA.Mettre(c.temps_ms);
    if (i->second.etape == Etape::kVue) i->second.cacheeA.Mettre(c.temps_ms);  // pas encore nee : la vraie voiture partagee arrive
}
inline bool EstUneCopie(const shvi_entity_ref& r) { return CopieDe(r) != nullptr; }
// Celle-ci roulait peut-etre, et un joueur vient de la prendre : ma copie si je l'ai appris, la vraie si je suis le maitre. C'est surement elle.
inline bool Volee(const shvi_entity_ref& r) {
    const Memoire& m = M();
    if (const Copie* k = CopieDe(r)) return k->voiture && k->voleeA.Recent(m.imageA.a, 6000);
    const auto s = m.role == 1 ? m.suivies.find(CleDe(r)) : m.suivies.end();
    return s != m.suivies.end() && s->second.voiture && s->second.priseA.Recent(m.imageA.a, 6000);
}
// Une de mes copies du meme modele est tout pres : le message qui la dit prise est peut-etre encore en route.
inline bool Attendue(std::uint64_t modele, const float* pos) {
    const Memoire& m = M();
    return m.role == 2 && std::any_of(m.copies.begin(), m.copies.end(), [&](const auto& i) {
        return i.second.voiture && i.second.etape == Etape::kLa && i.second.e.modele == modele && Long(Moins(i.second.ici, De(pos))) < kVoleeM;
    });
}
inline void Prendre(Contexte& c, const shvi_entity_ref& r) {
    for (const auto& [cle, k] : M().copies)
        if (k.voiture && k.etape != Etape::kVue && Quelquun(r) && Meme(k.r, r)) {
            // C'est moi qui la prends : le maitre arrete la sienne tout de suite, sans attendre l'accord de l'hote. Ma place se demande : M().moi est
            // celle de l'image d'avant.
            if (k.decrite && Long(Moins(k.ici, Ou(c.moi))) < 8) Dire(c, k.e, 3, 0, 0, k.ici);
            if (!k.voleeA.Recent(c.temps_ms, 6000)) AnnoncerPrise(c, k.e.maitre, k.e.numero, k.ici);  // et les autres arretent leur copie
            return Detacher(cle, c.temps_ms);
        }
}

// ================================================================== animer un passant : des ordres simples, rares, jamais a quelqu'un de simplifie
inline void Tomber(Copie& k, std::uint32_t t) {  // elle n'existe plus : le jeu l'a rangee
    k.r = {};
    k.etape = Etape::kVue;
    k.geste = Geste::kRien;
    k.refus.Attendre(t, ++k.pertes > 3 ? 30000 : 1500);
}
// Mes coups sur une copie partent au maitre, regroupes : quatre fois par seconde au plus et par passant.
inline void Coup(Contexte& c, Copie& k, bool mortIci) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    const Ref& r = k.r;
    const int sante = mortIci ? 0 : Jeu<int>("GET_ENTITY_HEALTH", r.lo, r.hi), perdue = k.sante - sante;
    k.sante = sante;
    if (perdue > 0 && !(k.e.drapeaux & HNH_W_MORT)) {
        const auto par = [&](const Ref& lui) {
            return Quelquun(lui) && m.a[kBlesse] && k.pres < kOrdreM && tables::Morceaux(r, {0x24}) != tables::Avis::kNon &&
                   Jeu<bool>("HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY", r.lo, r.hi, lui.lo, lui.hi, true, true);
        };
        const bool auto_ = par(m.maVoiture), moi = !auto_ && par(c.moi);
        if (auto_ || moi || k.unique) {
            k.perte = std::min(1000.0f, k.perte + (mortIci ? 1000.0f : std::max(1.0f, 1000.0f * static_cast<float>(perdue) / static_cast<float>(std::max(1, k.vraie)))));
            k.genreCoup = auto_ || Quelquun(m.maVoiture) ? 3 : m.a[kArmee] && !Jeu<bool>("IS_PED_ARMED", c.moi.lo, c.moi.hi, 6) ? 1 : 2;  // 6 : tout sauf les poings et les armes blanches
        }
        if (m.a[kOublier]) Jeu("CLEAR_ENTITY_LAST_DAMAGE_ENTITY", r.lo, r.hi);
        if (!mortIci && k.prete && k.entier && k.pres < kOrdreM && sante < k.plein * 7 / 10) {
            Jeu("SET_ENTITY_HEALTH", r.lo, r.hi, k.plein, std::uint64_t{0}, std::uint64_t{0}, false, false);
            k.sante = k.plein;
        }
    }
    if (k.perte < 1 || !k.ditA.Depuis(t, 250) || !k.decrite) return;
    k.ditA.Mettre(t);
    std::uint32_t arme = 0;
    if (m.a[kArme]) {
        alignas(16) std::uint64_t main[2] = {};
        Jeu<bool>("GET_CURRENT_PED_WEAPON", c.moi.lo, c.moi.hi, shvi_p2u(main), 0, false);
        arme = static_cast<std::uint32_t>(main[0]);
    }
    if (Dire(c, k.e, k.genreCoup, k.perte, arme, k.ici)) { k.perte = 0; ++m.coupsDits; }  // refuse : redit au passage suivant
}
inline void Rester(Copie& k, std::uint32_t t) {
    if (k.geste == Geste::kRester) return;
    k.geste = Geste::kRester;
    k.ordreA.Mettre(t);
    Jeu("TASK_STAND_STILL", k.r.lo, k.r.hi, -1);
}
inline void Marcher(Copie& k, std::uint32_t t) {
    const Memoire& m = M();
    const HnhMonde& e = k.e;
    const Ref& r = k.r;
    const V3 la = De(e.pos), v = De(e.vitesse), ecart = Moins(la, k.ici);
    const float allant = Plat(v), plat = Plat(ecart);
    if (e.drapeaux & HNH_W_AU_SOL) {  // renverse chez le maitre : ici aussi, tant qu'il ne s'est pas releve
        if (m.a[kAssomme] && (k.geste != Geste::kSol || k.ordreA.Depuis(t, 2300)) && tables::Morceaux(r, {0x46}) != tables::Avis::kNon) {
            k.geste = Geste::kSol;
            k.ordreA.Mettre(t);
            Ordonner("faire tomber", t);
            Jeu("TASK_KNOCKED_OUT", r.lo, r.hi, 2600, false);
        }
        return;
    }
    if (k.geste == Geste::kSol && !k.ordreA.Depuis(t, 600)) return;
    int allure = e.drapeaux & HNH_W_SPRINTE ? 3 : e.drapeaux & HNH_W_COURT ? 2 : e.drapeaux & HNH_W_MARCHE ? 1 : allant >= 4.8f ? 3 : allant >= 2.4f ? 2 : allant >= 0.4f ? 1 : 0;
    if (allant < 0.2f) allure = 0;
    if (!allure && plat < (k.geste == Geste::kAller ? 0.45f : 1.0f)) {  // arrive
        if ((e.drapeaux & HNH_W_PEUR) && m.a[kMains]) {
            if (k.geste != Geste::kMains) {
                k.geste = Geste::kMains;
                k.ordreA.Mettre(t);
                Ordonner("lever les mains", t);
                Jeu("TASK_HANDS_UP", r.lo, r.hi, -1, std::uint64_t{0}, std::uint64_t{0}, 0, 0);
            }
            return;
        }
        const float cap = Jeu<float>("GET_ENTITY_HEADING", r.lo, r.hi);
        if (k.geste != Geste::kRester) return Rester(k, t);
        if (std::fabs(std::remainder(e.cap * kRad - cap, 6.2831853f)) > 0.6f && k.tourneA.Depuis(t, 1200)) {
            k.tourneA.Mettre(t);
            k.geste = Geste::kRien;  // le demi-tour fini, il se tiendra de nouveau tranquille
            const V3 p = Plus(k.ici, {-std::sin(e.cap * kRad) * 5, std::cos(e.cap * kRad) * 5, 0});
            Jeu("TASK_TURN_PED_TO_FACE_COORD", r.lo, r.hi, XY(p), p.z, 700);
        }
        return;
    }
    if (k.geste == Geste::kRien && k.tourneA.Recent(t, 700) && !allure) return;
    // Un peu devant lui, sur son chemin : il ne freine pas entre deux nouvelles.
    V3 but = la;
    float retard = plat;
    if (allure) {
        but = Plus(la, Fois(v, std::clamp(allant * 1.3f, 2.0f, 7.0f) / std::max(allant, 0.1f)));
        but.z = la.z;
        retard = (ecart.x * v.x + ecart.y * v.y) / std::max(allant, 0.1f);
    }
    k.forcer = retard > (k.forcer ? 0.8f : 2.2f);
    if (!allure) allure = plat > 6 ? 3 : plat > 2.5f ? 2 : 1;
    else if (k.forcer) allure = std::min(3, allure + (retard > 5 ? 2 : 1));
    const float bouge = Plat(Moins(but, k.but));
    const bool change = k.geste != Geste::kAller || k.allure != allure || bouge > std::max(1.0f, 0.6f * allant);
    if (k.geste != Geste::kAller || k.ordreA.Depuis(t, 1200) || (change && k.ordreA.Depuis(t, 240))) {
        k.geste = Geste::kAller;
        k.allure = allure;
        k.but = but;
        k.ordreA.Mettre(t);
        Jeu("TASK_GO_TO_COORD_ANY_MEANS", r.lo, r.hi, XY(but), but.z, static_cast<float>(allure), std::uint64_t{0}, std::uint64_t{0}, false, 0, -1.0f);
        if (m.a[kElan]) Jeu("SET_PED_DESIRED_MOVE_BLEND_RATIO", r.lo, r.hi, static_cast<float>(allure));
    }
    // Tous ceux qui recoivent des ordres, meme loin : sans cela, celui qui repart une demi-seconde apres le vrai reste un metre derriere jusqu'a son arret.
    if (m.a[kCadence]) Jeu("SET_PED_MOVE_RATE_OVERRIDE", r.lo, r.hi, std::clamp(1.0f + 0.15f * retard, 0.85f, 1.15f));
}
inline void Descendre(Copie& k, std::uint32_t t) {
    if (!k.sortA.Depuis(t, 2500)) return;
    k.sortA.Mettre(t);
    k.geste = Geste::kRien;
    Ordonner("faire descendre", t);
    Jeu("TASK_LEAVE_ANY_VEHICLE", k.r.lo, k.r.hi, 0, 0);
}
inline void Asseoir(const Contexte& c, Copie& k, const Ref& sur) {
    const std::uint32_t t = c.temps_ms;
    const Ref& r = k.r;
    Copie* const v = SaVoitureIci(k.e);
    if (!v) {  // sa voiture n'est pas montree ici : prise par un joueur, ou trop loin
        if (!k.sansVoitureA.su) k.sansVoitureA.Mettre(t);
        // Un joueur l'a prise : c'est hnh_online_vehicules.hpp qui la vide. S'il ne le fait pas, il descend tout seul.
        const bool partagee = Quelquun(sur) && std::any_of(std::begin(c.vehicule), std::end(c.vehicule), [&sur](const Ref& v) { return Meme(v, sur); });
        if (Quelquun(sur)) { if (k.sansVoitureA.Depuis(t, partagee ? 4000 : k.e.siege == -1 ? 1500 : 400)) Descendre(k, t); }
        else if (!k.sortA.Recent(t, 900)) Rester(k, t);
        if (k.sansVoitureA.Depuis(t, 9000)) Partir(k, t);
        return;
    }
    k.sansVoitureA.Oter();
    if (Meme(sur, v->r)) { k.geste = Geste::kRien; return; }
    if (Quelquun(sur)) return Descendre(k, t);
    if (k.geste != Geste::kRester && k.geste != Geste::kRien) return Rester(k, t);  // on n'assied pas quelqu'un qui marche : au passage suivant
    if (!k.assisA.Depuis(t, 1000) || k.sortA.Recent(t, 900)) return;
    k.assisA.Mettre(t);
    if (!Vivant(v->r) || Jeu<bool>("IS_ENTITY_DEAD", v->r.lo, v->r.hi) || k.e.siege < -1 || k.e.siege >= v->places || Quelquun(SurSiege(v->r, k.e.siege))) return;
    Ordonner("asseoir un passant", t);
    Jeu("SET_PED_INTO_VEHICLE", r.lo, r.hi, v->r.lo, v->r.hi, static_cast<int>(k.e.siege));
    k.geste = Geste::kRien;
    if (k.e.siege == -1) v->occupee = true;
}
inline void Animer(Contexte& c, Copie& k) {
    const std::uint32_t t = c.temps_ms;
    const Ref& r = k.r;
    if (!Vivant(r)) return Tomber(k, t);
    if (const V3 p = Ou(r); Fini(p)) k.ici = p;
    k.pres = Long(Moins(k.ici, M().moi));
    k.entier = tables::Entier(r, k.pres < kEntierM);
    if (!k.prete && k.entier && M().a[kAnimal] && k.neeA.Depuis(t, 96) && Jeu<bool>("GET_IS_ANIMAL", r.lo, r.hi)) {  // jamais la vie d'un animal
        k.vraie = 0;
        k.refus.Attendre(t, 600000);
        return Partir(k, t);
    }
    if (k.etape == Etape::kNee) {
        if (!k.neeA.Depuis(t, 96) || (!k.entier && !k.neeA.Depuis(t, 3000))) return;
        Preparer(k);
        k.etape = Etape::kLa;
        if (!k.e.dans) return;
    }
    const bool mortIci = Jeu<bool>("IS_PED_DEAD_OR_DYING", r.lo, r.hi, true), ordres = k.entier && k.pres < kOrdreM;
    if (!k.prete && ordres && !mortIci) Preparer(k);  // il etait trop loin, ou simplifie, quand il est ne
    if (!k.mort) Coup(c, k, mortIci);
    if (k.e.drapeaux & HNH_W_MORT) {
        if (!mortIci && ordres && k.mortA.Depuis(t, 1500)) {
            k.mortA.Mettre(t);
            Ordonner("mort d'un passant", t);
            if (k.unique) { k.unique = false; Jeu("SET_ENTITY_ONLY_DAMAGED_BY_PLAYER", r.lo, r.hi, false); }
            Jeu("SET_ENTITY_HEALTH", r.lo, r.hi, 0, std::uint64_t{0}, std::uint64_t{0}, false, false);
        }
        k.mort = k.mort || mortIci;
        return;
    }
    if (mortIci) {  // mort ici, vivant chez le maitre : mon coup est en route ; sinon il est refait, un mort ne se releve pas
        if (!std::exchange(k.mort, true)) k.mortA.Mettre(t);
        if (k.mortA.Depuis(t, 3500)) Partir(k, t);
        return;
    }
    if (!ordres) return;
    const Ref sur = SaVoiture(r);
    if (k.e.dans) return Asseoir(c, k, sur);
    k.sansVoitureA.Oter();
    if (Quelquun(sur)) return Descendre(k, t);
    if (k.sortA.Recent(t, 900)) return;  // il finit de descendre
    const V3 d = Moins(De(k.e.pos), k.ici);
    if (Plat(d) > kPerduM || std::fabs(d.z) > 3.5f) {  // perdu : il court ; s'il n'y arrive pas, il est refait a sa place
        if (!k.loinA.su) k.loinA.Mettre(t);
        if (k.loinA.Depuis(t, 1500) && (k.loinA.Depuis(t, 7000) || Plat(d) > 25 || !SurEcran(r))) return Partir(k, t);
    } else k.loinA.Oter();
    Marcher(k, t);
}
// Chacun est revu huit fois par seconde environ, quelques-uns a chaque image.
inline void AnimerLaFoule(Contexte& c, float dt) {
    Memoire& m = M();
    std::array<Copie*, 128> la;
    std::size_t n = 0;
    for (auto& [cle, k] : m.copies) if (!k.voiture && k.etape != Etape::kVue && n < la.size()) la[n++] = &k;
    if (!n) return;
    m.resteAnimer = std::min(m.resteAnimer + static_cast<float>(n) * dt / 0.120f, static_cast<float>(n));
    for (; m.resteAnimer >= 1; m.resteAnimer -= 1) {
        if (m.aAnimer >= n) m.aAnimer = 0;
        Animer(c, *la[m.aAnimer++]);
    }
}

// ================================================================== conduire une copie : son cap, puis sa vitesse ; la hauteur reste a la physique
inline void Guider(Contexte& c, Copie& k, float dt) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    const Ref& r = k.r;
    const HnhMonde& e = k.e;
    if (k.etape == Etape::kNee) {
        if (!k.neeA.Depuis(t, 96)) return;
        if (!Vivant(r)) return Tomber(k, t);
        k.places = Places(r);
        k.ici = Ou(r);
        k.etape = Etape::kLa;
        if (m.a[kMoteur] && (e.drapeaux & HNH_W_MOTEUR)) { k.moteur = true; Jeu("SET_VEHICLE_ENGINE_ON", r.lo, r.hi, true, true, false); }
        return;
    }
    if (Meme(m.maVoiture, r) || e.drapeaux & HNH_W_EPAVE) return;  // j'y suis assis : a la physique, et a hnh_online_vehicules.hpp
    const bool volee = k.voleeA.Recent(t, 6000);
    const V3 v = volee ? V3{} : De(e.vitesse);
    const float allant = Plat(v);
    const bool garee = !volee && !(e.drapeaux & HNH_W_MOTEUR) && allant < 0.3f;
    if (garee && !k.pousse && !k.lueA.Depuis(t, 500)) return;
    if (!Vivant(r)) return Tomber(k, t);
    const V3 ici = Ou(r);
    if (!Fini(ici)) return;
    k.ici = ici;
    if (k.lueA.Depuis(t, 500)) {
        k.lueA.Mettre(t);
        k.pres = Long(Moins(ici, m.moi));
        k.mort = Jeu<bool>("IS_ENTITY_DEAD", r.lo, r.hi);
        const Ref volant = SurSiege(r, -1);
        const Copie* lui = CopieDe(volant);
        k.occupee = lui != nullptr;
        if (Quelquun(volant) && !lui) k.mort = true;  // quelqu'un d'autre conduit : je n'y touche plus
        if (!k.moteur && m.a[kMoteur] && (e.drapeaux & HNH_W_MOTEUR)) { k.moteur = true; Jeu("SET_VEHICLE_ENGINE_ON", r.lo, r.hi, true, true, false); }
    }
    if (k.mort) return;
    // La vraie bibliotheque montre la foule avec 150 a 1000 ms de retard, et rend une vitesse nulle quand les nouvelles manquent : ici, la voiture
    // est avancee jusqu'a cette image. Mesure sans cela : 2,75 m derriere la vraie a 38 km/h.
    const std::uint32_t age = t - e.temps_ms;
    const V3 but = volee ? (k.rejointA.Recent(t, 600) ? k.rejoint : ici) : Plus(De(e.pos), Fois(v, static_cast<float>(age < 0x7FFFFFFFu ? std::min(age, 600u) : 0u) / 1000.0f));
    V3 ecart = k.decrite || volee ? Moins(but, ici) : V3{};  // plus decrite depuis un instant : elle garde son allure, un autre maitre la reprend peut-etre
    const float haut = std::fabs(ecart.z), loin = Plat(ecart);
    ecart.z = 0;
    if (!volee && (loin > kPerduM || haut > 5)) {
        if (!k.loinA.su) k.loinA.Mettre(t);
        if (k.loinA.Depuis(t, 1500) && (k.loinA.Depuis(t, 5000) || loin > 30 || !SurEcran(r))) return Partir(k, t);
    } else k.loinA.Oter();
    // Une voiture garee a sa place ne se pousse pas, ni celle que je touche.
    if (garee && (loin < (k.pousse ? 0.25f : 0.7f) || k.pres < 4)) {
        if (std::exchange(k.pousse, false)) Jeu("SET_ENTITY_VELOCITY", r.lo, r.hi, XY(V3{}), Vitesse(r).z);
        return;
    }
    const V3 reelle = Vitesse(r);
    if (!Fini(reelle) || Long(reelle) > 150) return;
    V3 voulue = Plus({v.x, v.y, 0}, Borner(Fois(ecart, garee ? 1.5f : 2.4f), volee ? 6.0f : garee ? 2.0f : 3.0f + 0.5f * allant));
    const V3 avant = k.lanceeA.Recent(t, 200) ? k.lancee : V3{reelle.x, reelle.y, 0};
    voulue = Borner(Plus(avant, Borner(Moins(voulue, avant), 45.0f * dt + 0.3f)), 70);
    voulue.z = 0;
    const V3 angles = Trois(Jeu<Quatre>("GET_ENTITY_ROTATION", r.lo, r.hi, 2));
    if (!m.unite && std::fabs(angles.z) > 0.05f) {
        const float cap = Jeu<float>("GET_ENTITY_HEADING", r.lo, r.hi);  // toujours en radians
        if (std::fabs(std::remainder(angles.z - cap, 6.2831853f)) < 0.02f) m.unite = 1;
        else if (std::fabs(std::remainder(angles.z * kRad - cap, 6.2831853f)) < 0.02f) m.unite = 2;
    }
    const float u = m.unite == 2 ? kRad : 1.0f, cap = angles.z * u;
    float vise = e.cap * kRad;
    if (allant > 4) vise += std::clamp((ecart.y * -std::sin(vise) - ecart.x * std::cos(vise)) * 0.03f, -0.12f, 0.12f);  // il braque vers sa voie
    const float tourne = std::clamp(std::remainder(vise - cap, 6.2831853f), -2.6f * dt - 0.01f, 2.6f * dt + 0.01f);
    // Le cap d'abord : dans le jeu, SET_ENTITY_ROTATION remet la voiture a la vitesse du sol (lu : 0x3C25EB6).
    if (m.unite && std::fabs(tourne) > 0.008f) {
        const V3 b{angles.x, angles.y, (cap + tourne) / u};
        Jeu("SET_ENTITY_ROTATION", r.lo, r.hi, XY(b), b.z, 2, true);
    }
    if (!k.lanceeA.Recent(t, 1000)) Ordonner("pousser une voiture", t);  // au depart seulement : le temoin n'a que 64 lignes
    Jeu("SET_ENTITY_VELOCITY", r.lo, r.hi, XY(voulue), reelle.z);
    k.lancee = voulue;
    k.lanceeA.Mettre(t);
    k.pousse = true;
}

// ================================================================== couper ma propre foule, petit a petit
// A chaque image : ne plus les appeler rend tout au jeu. De un a zero en quatre secondes.
inline void Densites(bool voitures, std::uint32_t depuis) {
    const auto reste = [depuis](std::uint32_t debut) { return depuis < debut ? 1.0f : std::max(0.0f, 1.0f - static_cast<float>(depuis - debut) / 4000.0f); };
    const float p = reste(0), v = reste(kVoituresMs);
    Jeu("SET_PED_DENSITY_MULTIPLIER_THIS_FRAME", p);
    Jeu("SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME", p);
    if (M().a[kAmbiants]) Jeu("_SET_AMBIENT_PED_DENSITY_MULTIPLIER_THIS_FRAME", p);
    if (!voitures) return;
    Jeu("SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", v);
    Jeu("SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", v);
    Jeu("SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", v);
}
// CLEAR_AREA vise un endroit, pas une entite : rien de precieux ne doit etre a portee.
inline bool Protege(const Contexte& c, const Suivie& s, const V3& p, float rayon) {
    const Memoire& m = M();
    const auto pres = [&](const V3& a, float marge) { return Long(Moins(a, p)) < rayon + marge; };
    if (pres(m.moi, 3) || (m.naissance.epingle && pres(m.naissance.ou, 2))) return true;
    if (Vivant(m.autre) && pres(Ou(m.autre), 4)) return true;
    if (const Ref d = pouvoirs::DuMenu(); Quelquun(d) && Vivant(d) && pres(Ou(d), 4)) return true;
    for (const Ref& q : c.pantin) if (Vivant(q) && pres(Ou(q), 4)) return true;
    for (const Ref& v : c.vehicule) if (Quelquun(v) && Vivant(v) && pres(Ou(v), 4)) return true;
    for (const auto* liste : {&m.laissees, &m.retenues}) for (const auto& l : *liste) if (Vivant(l.r) && pres(Ou(l.r), 4)) return true;
    for (const auto& [cle, k] : m.copies) if (k.etape != Etape::kVue && pres(k.ici, k.voiture ? 2.5f : 1.2f)) return true;
    for (const auto& [cle, o] : m.suivies) {
        if (&o == &s || (!o.jamais && (!o.lue || !pres(De(o.e.pos), 14)))) continue;  // un animal, un bateau : jamais relus, leur place se demande
        if (!Vivant(o.r) || !pres(Ou(o.r), 4)) continue;
        if (o.mission || (o.jamais && !o.animal) || Jeu<bool>("IS_ENTITY_A_MISSION_ENTITY", o.r.lo, o.r.hi)) return true;
    }
    return false;
}
inline bool Couper(const Contexte& c, Suivie& s) {  // vrai : l'ordre est parti
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    const Ref& r = s.r;
    s.pasAvant.Attendre(t, 1500);
    if (!Vivant(r) || Reservee(c, r) || (s.mission = Jeu<bool>("IS_ENTITY_A_MISSION_ENTITY", r.lo, r.hi))) return false;
    if (!s.voiture && (Jeu<bool>("IS_PED_A_PLAYER", r.lo, r.hi) || Quelquun(SaVoiture(r)))) return false;  // assis : il part avec sa voiture
    if (!s.voiture && m.a[kCombat] && Jeu<bool>("IS_PED_IN_COMBAT", r.lo, r.hi, c.moi.lo, c.moi.hi)) return s.pasAvant.Attendre(t, 10000), false;
    if (s.voiture && m.a[kDerniere] && Meme(Jeu<Ref>("GET_PLAYERS_LAST_VEHICLE"), r)) return s.pasAvant.Attendre(t, 10000), false;  // celle ou je suis venu
    // Dans la table des voitures pas finies depuis plus d'une minute : c'est la case perdue d'une autre, qui avait le meme numero.
    if (s.voiture && (!s.neeA.Depuis(t, kJeuneMs) || (!s.neeA.Depuis(t, 60000) && tables::EncoreEnCours(r)) || Meme(m.maVoiture, r))) return false;
    bool occupee = false;
    if (s.voiture)
        for (int k = -1; k < s.places && k < 8; ++k)
            if (const Ref la = SurSiege(r, k); Quelquun(la)) {
                occupee = true;
                if (Reservee(c, la) || Jeu<bool>("IS_ENTITY_A_MISSION_ENTITY", la.lo, la.hi) || Jeu<bool>("IS_PED_A_PLAYER", la.lo, la.hi)) return s.pasAvant.Attendre(t, 5000), false;
            }
    const V3 p = Ou(r);
    const float rayon = occupee ? 2.6f : s.voiture ? 1.2f : 1.0f;  // les occupants d'abord, le jeu s'en charge dans le meme appel
    if (!Fini(p) || Protege(c, s, p, rayon)) return false;
    Ordonner(s.voiture ? "couper une voiture" : "couper un passant", t);
    Jeu("CLEAR_AREA", XY(p), p.z, rayon, s.voiture ? kMasqueFoule : kMasquePietons);
    m.coupeA.Mettre(t);
    s.pasAvant.Attendre(t, ++s.essais >= 3 ? 30000 : 600);
    s.lueA.Oter();
    return true;
}
inline void CouperLaFoule(const Contexte& c, bool voitures) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (m.triA.Depuis(t, 250)) {
        m.triA.Mettre(t);
        m.aCouper.clear();
        m.ambiantsP = m.ambiantsV = 0;
        for (const auto& [cle, s] : m.suivies) {
            if (!s.lue || s.jamais || s.mission || (!s.voiture && Quelquun(s.sur)) || (s.voiture && !voitures) || Reservee(c, s.r)) continue;
            const float d = Long(Moins(De(s.e.pos), m.moi));
            if (d < (s.voiture ? kGareeM : kPietonM)) ++(s.voiture ? m.ambiantsV : m.ambiantsP);
            if (d < (s.voiture ? 260.0f : 170.0f) && !s.pasAvant.Attend(t)) m.aCouper.emplace_back(d, cle);
        }
        std::sort(m.aCouper.begin(), m.aCouper.end());
    }
    if (!m.coupeA.Depuis(t, 80 + static_cast<std::uint32_t>(320 * (1 - m.montee)))) return;
    for (int essais = 0; essais < 4 && !m.aCouper.empty(); ++essais) {
        const auto [d, cle] = m.aCouper.front();
        m.aCouper.erase(m.aCouper.begin());
        const auto i = m.suivies.find(cle);
        if (i == m.suivies.end() || !Vivant(i->second.r)) continue;
        Suivie& s = i->second;
        // Pres de moi, on n'enleve que ce que les copies ont deja remplace.
        const int trop = s.voiture ? m.ambiantsV + m.montresV - m.butV : m.ambiantsP + m.montresP - m.butP;
        const bool pres = d < (s.voiture ? kGareeM : kPietonM);
        if (s.doublon) continue;  // Accorder s'en occupe, avec ses propres delais
        if (pres && trop <= 0) { s.pasAvant.Attendre(t, 500); continue; }
        if (SurEcran(s.r) && !(d > 35 && m.roleA.Depuis(t, 3000)) && !(d > 18 && m.roleA.Depuis(t, 12000))) { s.pasAvant.Attendre(t, 700); continue; }  // plus tard
        if (!Couper(c, s)) continue;
        if (pres) --(s.voiture ? m.ambiantsV : m.ambiantsP);
        return;
    }
}

// ================================================================== les voitures que des joueurs prennent
inline void Accorder(Contexte& c, bool mission) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (!m.accordA.Depuis(t, 200)) return;
    m.accordA.Mettre(t);
    const auto partagee = [&c](const Ref& r) { return std::any_of(std::begin(c.vehicule), std::end(c.vehicule), [&r](const Ref& v) { return Meme(v, r); }); };
    for (std::size_t k = m.laissees.size(); k-- > 0;) {
        Memoire::Laissee& l = m.laissees[k];
        if (partagee(l.r) || Meme(l.r, m.maVoiture)) l.a.Mettre(t);
        else if (l.a.Depuis(t, 5000)) {
            RendreVoiture(l.r, l.a, t);
            m.laissees.erase(m.laissees.begin() + static_cast<std::ptrdiff_t>(k));
        }
    }
    for (auto i = m.prises.begin(); i != m.prises.end();) i = i->second.Depuis(t, 5000) ? m.prises.erase(i) : std::next(i);
    for (std::uint32_t n = 1; n <= HNH_VEHICULES; ++n) Prendre(c, c.vehicule[n]);  // vehicules l'a adoptee : elle n'est plus a moi
    if (m.role == 1) for (auto& [cle, s] : m.suivies) if (s.annoncee && !partagee(s.r)) s.annoncee = false;
    if (m.role == 1) for (std::uint32_t n = 1; n <= HNH_VEHICULES; ++n)  // une des miennes est devenue commune, quel que soit celui qui l'a prise
        if (const auto i = Quelquun(c.vehicule[n]) ? m.suivies.find(CleDe(c.vehicule[n])) : m.suivies.end(); i != m.suivies.end())
            if (Suivie& s = i->second; s.voiture && s.e.numero && !s.annoncee) s.annoncee = AnnoncerPrise(c, c.ma_place, s.e.numero, De(s.e.pos));
    for (std::uint32_t n = 1; n <= HNH_VEHICULES; ++n) {
        const auto* f = vehicules::M().registre.De(n);
        Memoire::Vu& vue = m.partagees[n];
        if (!f || !f->modele) {
            if (vue.modele) for (auto& [cle, s] : m.suivies) if (s.e.modele == vue.modele) s.doublon = false;  // plus partagee : l'autre redevient ordinaire
            vue = {};
            continue;
        }
        if (vue.modele != f->modele) { vue.modele = f->modele; vue.a.Mettre(t); }
        const bool ici = Quelquun(c.vehicule[n]);
        const V3 ou = ici ? Ou(c.vehicule[n]) : V3{f->pos.x, f->pos.y, f->pos.z};
        if (!Fini(ou)) continue;
        // La vraie, dont un ami vient de prendre la copie, ou ma copie qui a continue de rouler sans lui : si elle n'est pas devenue la sienne, elle
        // ferait double emploi.
        for (auto& [cle, s] : m.suivies) {
            const Heure& fin = s.priseA.su ? s.priseA : s.renduA;
            if (!s.voiture || !fin.su || s.e.modele != f->modele || !ici || Reservee(c, s.r)) continue;
            // Prise ou rendue longtemps avant : c'est l'histoire d'une autre voiture. Une copie, elle, n'est rendue que quand le maitre se tait depuis un moment.
            const std::int32_t apres = static_cast<std::int32_t>(vue.a.a - fin.a);
            if (apres > 10000 || apres < (s.priseA.su ? -3000 : -12000) || (!s.priseA.su && Long(Moins(De(s.e.pos), ou)) > 60)) continue;
            s.doublon = true;
            if (!mission && fin.Depuis(t, m.role == 1 ? 2500 : 500) && !s.pasAvant.Attend(t) && (fin.Depuis(t, 8000) || !SurEcran(s.r)) && Couper(c, s)) break;
        }
        if (m.role == 1) continue;
        std::uint32_t adopter = 0, partie = 0;
        for (auto& [cle, k] : m.copies) {
            if (!k.voiture || k.e.modele != f->modele) continue;
            if (const float d = Long(Moins(k.etape == Etape::kVue ? De(k.e.pos) : k.ici, ou)); d > 3 || (!ici && k.voleeA.Recent(t, 6000))) {
                const bool volee = k.voleeA.Recent(t, 6000);
                if (d > 60 || k.etape != Etape::kLa || !vue.a.Recent(t, 10000)) continue;
                if (volee && !ici) {  // elle va ou il s'est arrete, et hnh_online_vehicules.hpp la prend au lieu d'en faire naitre une autre
                    k.rejoint = ou;
                    k.rejointA.Mettre(t);
                } else if (ici && ((volee && k.voleeA.Depuis(t, 1000)) || (!k.decrite && k.vueA.Depuis(t, 250)))) partie = cle;  // trop tard : la sienne est la
                continue;
            }
            if (k.etape == Etape::kVue || (ici && vue.a.Recent(t, 5000))) k.cacheeA.Mettre(t);  // la meme, en vraie voiture partagee : jamais les deux
            else if (!ici && k.etape == Etape::kLa) adopter = cle;
        }
        if (partie && partie != adopter) {
            Partir(m.copies[partie], t);
            --m.montresV;
            m.prises[partie].Mettre(t);
            m.copies.erase(partie);
        }
        if (!adopter) continue;
        // Elle est vide des que ses occupants sont descendus ; vehicules la prend alors, au lieu d'en faire naitre une seconde dedans.
        const Ref v = m.copies[adopter].r;
        for (auto& [cle, k] : m.copies)
            if (!k.voiture && k.etape == Etape::kLa && Vivant(k.r) && Meme(SaVoiture(k.r), v)) {
                if (!SurEcran(k.r)) Partir(k, t);
                else if (k.entier && k.pres < kOrdreM) Descendre(k, t);
            }
        Detacher(adopter, t);
    }
}

// ================================================================== ce que decrit le maitre
inline bool Plausible(const HnhMonde& e) {
    return (e.genre == HNH_G_PIETON || e.genre == HNH_G_VEHICULE) && e.numero && e.modele && e.maitre < HNH_JOUEURS && Fini(De(e.pos)) && Fini(De(e.vitesse)) &&
           Long(De(e.vitesse)) < 120 && std::isfinite(e.cap) && !(e.drapeaux & HNH_W_MISSION);
}
inline void LireLaListe(Contexte& c, bool voitures) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    m.recus.resize(HNH_MONDE_LIRE);
    const int n = std::clamp(c.api->lire_monde(m.recus.data(), HNH_MONDE_LIRE), 0, static_cast<int>(HNH_MONDE_LIRE));
    m.recus.resize(static_cast<std::size_t>(n));
    if (n) m.nouvelleA.Mettre(t);
    for (auto& [cle, k] : m.copies) k.decrite = false;
    std::vector<const HnhMonde*> neuves;
    for (const HnhMonde& e : m.recus) {
        if (e.genre == HNH_G_VEHICULE) m.voituresA.Mettre(t);
        if (!Plausible(e) || (!voitures && (e.genre == HNH_G_VEHICULE || e.dans))) continue;
        const std::uint32_t cle = CleCopie(e);
        if (const auto p = m.prises.find(cle); p != m.prises.end()) { p->second.Mettre(t); continue; }
        const auto i = m.copies.find(cle);
        if (i == m.copies.end()) { neuves.push_back(&e); continue; }
        Copie& k = i->second;
        if (k.e.modele != e.modele || k.voiture != (e.genre == HNH_G_VEHICULE)) { Partir(k, t); k = Copie{}; k.connueA.Mettre(t); }
        k.voiture = e.genre == HNH_G_VEHICULE;
        k.e = e;
        k.decrite = true;
        k.vueA.Mettre(t);
    }
    for (const HnhMonde* e : neuves) {
        // Le maitre a change : le nouveau decrit la meme personne sous un autre numero. Sa copie est deja la, elle change de nom.
        const bool voiture = e->genre == HNH_G_VEHICULE;
        auto mieux = m.copies.end();
        float d = 4 + std::min(8.0f, 0.5f * Plat(De(e->vitesse)));  // elle a pu rouler entre les deux
        for (auto i = m.copies.begin(); i != m.copies.end(); ++i) {
            const Copie& k = i->second;
            if (k.decrite || k.etape != Etape::kLa || k.voiture != voiture || k.e.modele != e->modele || !k.vueA.Depuis(t, 100)) continue;
            if (const float x = Long(Moins(k.ici, De(e->pos))); x < d) d = x, mieux = i;
        }
        if (mieux != m.copies.end()) {
            auto noeud = m.copies.extract(mieux);
            noeud.key() = CleCopie(*e);
            m.copies.insert(std::move(noeud));
        }
        Copie& k = m.copies[CleCopie(*e)];
        if (!k.connueA.su) k.connueA.Mettre(t);
        k.voiture = voiture;
        k.e = *e;
        k.decrite = true;
        k.vueA.Mettre(t);
    }
    const std::uint32_t chef = Maitre(c, c.ma_place);
    for (auto i = m.copies.begin(); i != m.copies.end();) {
        Copie& k = i->second;
        if (k.decrite || !k.vueA.Depuis(t, n ? 2000 : 4500)) { ++i; continue; }  // plus rien du tout : le reseau tousse peut-etre
        if (k.etape == Etape::kLa && k.voleeA.Recent(t, 6000)) { ++i; continue; }  // sa voiture partagee arrive
        // Le maitre a change, et le nouveau a d'autres gens : les anciens restent tant que les siens ne les ont pas remplaces.
        if (i->first >> 16 != chef && k.etape == Etape::kLa && k.vueA.Recent(t, 15000) && !k.e.dans && !(k.e.drapeaux & HNH_W_MORT) &&
            (!k.voiture || (!(k.e.drapeaux & HNH_W_MOTEUR) && Plat(De(k.e.vitesse)) < 0.5f)) &&
            (k.voiture ? m.ambiantsV + m.montresV <= m.butV : m.ambiantsP + m.montresP <= m.butP)) { ++i; continue; }
        if (k.voiture && k.etape != Etape::kVue && Meme(k.r, m.maVoiture)) {      // j'y suis assis : elle est a moi
            const std::uint32_t cle = i->first;
            ++i;
            Detacher(cle, t);
            continue;
        }
        if (k.etape != Etape::kVue && !k.e.dans) --(k.voiture ? m.montresV : m.montresP);
        Partir(k, t);
        i = m.copies.erase(i);
    }
}
// Qui montrer : les plus proches, avec une marge pour ne pas hesiter.
inline void Choisir(Contexte& c) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (!m.choixA.Depuis(t, 250)) return;
    m.choixA.Mettre(t);
    const bool lent = m.image > static_cast<float>(kLenteMs), autos = m.roleA.Depuis(t, kVoituresMs);
    const auto part = [&m](int peu, int tous) { return peu + static_cast<int>(static_cast<float>(tous - peu) * m.montee + 0.01f); };
    const int tousP = lent ? 16 : kPietons, tousR = lent ? 8 : kRoulent, tousG = lent ? 8 : kGarees;
    int pietons = part(4, tousP), roulent = autos ? part(2, tousR) : 0, garees = autos ? part(2, tousG) : 0;
    int aPied = 0, enRoute = 0, auBord = 0, assis = 0;  // ce que le maitre decrit pres de moi
    std::vector<std::pair<float, Copie*>> rang;
    for (auto& [cle, k] : m.copies) {
        k.pres = Long(Moins(k.etape == Etape::kVue ? De(k.e.pos) : k.ici, m.moi));
        rang.emplace_back(std::min(k.pres, Long(Moins(De(k.e.pos), m.moi))) - (k.etape != Etape::kVue ? 6.0f : 0.0f), &k);
    }
    std::sort(rang.begin(), rang.end(), [](const auto& a, const auto& b) { return a.first < b.first; });
    m.voulusP = m.voulusV = m.montresP = m.montresV = 0;
    const auto dans = [](const Copie& k, float d, float auPlus) { return d <= auPlus + (k.etape == Etape::kVue ? 0 : k.voiture ? kMargeM : kMargeP); };
    for (const auto& [d, k] : rang) {
        if (!k->voiture) continue;
        const bool garee = !(k->e.drapeaux & HNH_W_MOTEUR) && Plat(De(k->e.vitesse)) < 0.5f;
        int& reste = garee ? garees : roulent;
        if (k->decrite && d <= (garee ? kGareeM : kRouleM)) ++(garee ? auBord : enRoute);
        k->voulue = reste > 0 && !(k->e.drapeaux & HNH_W_EPAVE) && !k->cacheeA.Recent(t, 1500) && VoituresPossibles() && dans(*k, d, garee ? kGareeM : kRouleM);
        reste -= k->voulue;
    }
    for (const bool chauffeurs : {true, false})  // une voiture qui roule garde son conducteur, quitte a montrer un passant de moins
        for (const auto& [d, k] : rang) {
            if (k->voiture || (k->e.dans && k->e.siege == -1) != chauffeurs) continue;
            bool oui = pietons > 0;
            if (k->e.dans) {
                const auto v = m.copies.find(CleVoiture(k->e));
                const bool sienne = v != m.copies.end() && v->second.voiture && v->second.voulue;
                // Un conducteur deja la reste avec sa voiture, si loin qu'elle aille : trop loin, le jeu ne le laisserait plus retirer.
                oui = sienne && ((oui && dans(*k, d, chauffeurs ? kChauffeurM : kPassagerM)) || (chauffeurs && k->etape == Etape::kLa && k->decrite));
                if (k->etape != Etape::kVue && k->sansVoitureA.Recent(t, 6000)) oui = true;  // sa voiture vient d'etre prise : il en descend
            } else {
                oui = oui && dans(*k, d, kPietonM);
                aPied += k->decrite && d <= kPietonM;
            }
            k->voulue = oui;
            pietons -= oui;
            assis += oui && k->e.dans;
        }
    m.butP = std::min(tousP - assis, aPied);
    m.butV = std::min(tousR, enRoute) + std::min(tousG, auBord);
    for (const auto& [d, k] : rang) {
        const bool compte = k->voiture || !k->e.dans;
        if (compte) (k->voiture ? m.voulusV : m.voulusP) += k->voulue, (k->voiture ? m.montresV : m.montresP) += k->etape != Etape::kVue;
        if (!k->voulue && k->decrite && k->etape != Etape::kVue && k->neeA.Depuis(t, k->voiture ? kJeuneMs : 1000) && !Meme(k->r, m.maVoiture)) Partir(*k, t);
    }
}

// ================================================================== les quatre portes de la page
inline void RendreTout(std::uint32_t t) {  // je ne depends plus de personne : la rue reste telle quelle, et le jeu la reprend
    Memoire& m = M();
    for (auto& [cle, k] : m.copies) if (!k.voiture) Liberer(k, t);
    for (auto& [cle, k] : m.copies) if (k.voiture) Liberer(k, t);
    for (const auto& l : m.laissees) RendreVoiture(l.r, l.a, t);
    for (Demande& d : m.demandes) { RendreModele(d.modele); d = Demande{}; }
    Abandonner(t);
    m.copies.clear();
    m.laissees.clear();
    m.prises.clear();
    m.aCouper.clear();
    m.nouvelleA.Oter();
    m.voituresA.Oter();
    m.voulusP = m.voulusV = m.montresP = m.montresV = m.ambiantsP = m.ambiantsV = m.butP = m.butV = 0;
}
inline void Compter(std::uint32_t t) {
    Memoire& m = M();
    if (!m.noteA.su) m.noteA.Mettre(t);
    if (!m.noteA.Depuis(t, 10000)) return;
    m.noteA.Mettre(t);
    unsigned montres = 0, attente = 0;
    for (const auto& [cle, k] : m.copies) montres += k.etape == Etape::kLa, attente += k.voulue && k.etape != Etape::kLa;
    // ms : le temps passe dans ce morceau pendant ces dix secondes. 180 a 60 images par seconde font 0,3 ms par image.
    if (m.role || m.coupes || m.coupsRecus)
        Noter("hnh_monde role=%s decrits=%u montres=%u attente=%u coupes=%u ms=%u nees=%u echecs=%u coups=%u/%u", m.role == 2 ? "2" : m.role ? "1" : "0",
              m.role == 1 ? static_cast<unsigned>(m.paquet.size()) : 0u, montres, attente, m.coupes, static_cast<unsigned>(m.depense), m.nees, m.echecs, m.coupsDits, m.coupsRecus);
    m.coupes = m.nees = m.echecs = m.coupsDits = m.coupsRecus = 0;
    m.depense = 0;
}
inline void Vivre(Contexte& c, int niveau) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms, moi = c.ma_place;
    const float dt = m.imageA.su ? std::clamp(static_cast<float>(t - m.imageA.a), 1.0f, 250.0f) : 16.0f;
    m.imageA.Mettre(t);
    m.image += (dt - m.image) * 0.03f;
    if (const V3 p = Ou(c.moi); Fini(p)) m.moi = p; else return;
    for (std::uint32_t q = 0; q < HNH_JOUEURS; ++q) {
        if (q != moi && !(c.presents >> q & 1u)) { m.laA[q].Oter(); m.fraisA[q].Oter(); continue; }
        if (!m.laA[q].su) m.laA[q].Mettre(t);
        if (c.frais[q]) m.fraisA[q].Mettre(t);
    }
    // Qui fait vivre la foule autour de moi, et qui compte sur moi ? Un maitre absent, ou muet depuis trois secondes (son jeu s'est arrete) : ma rue
    // m'est rendue tout de suite. A son retour, tout recommence doucement.
    const auto depuis = [&](std::uint32_t q, std::uint32_t ms) { return (c.presents >> q & 1u) && m.laA[q].Depuis(t, ms) && m.laA[moi].Depuis(t, ms); };
    const std::uint32_t chef = Maitre(c, moi);
    int role = 0;
    if (chef != moi) role = depuis(chef, kCalmeMs) && m.fraisA[chef].Recent(t, kMuetMs) && !m.suspendu.Attend(t) ? 2 : 0;
    else for (std::uint32_t q = 0; q < HNH_JOUEURS; ++q) if (q != moi && Maitre(c, q) == moi && depuis(q, kCalmeMs - 5000)) role = 1;
    if (role != m.role || !m.roleA.su) {
        if (m.role == 2) RendreTout(t);
        if (m.role == 1 && m.envoye) { static const HnhMonde rien{}; c.api->envoyer_monde(&rien, 0); m.envoye = false; }
        m.rang.clear();
        for (auto& [cle, s] : m.suivies) s.enListe = false;
        m.role = role;
        m.roleA.Mettre(t);
    }
    if (!role) {
        if (!m.suivies.empty()) { m.suivies.clear(); m.rang.clear(); m.neuves = 0; m.dues.clear(); }
        return;
    }
    m.montee = std::min(1.0f, static_cast<float>(t - m.roleA.a) / static_cast<float>(kMonteeMs));
    if (m.a[kHeros] && m.autreA.Depuis(t, 1000)) { m.autreA.Mettre(t); m.autre = Jeu<Ref>("VI_GET_SECONDARY_PLAYER_PED"); }
    m.maVoiture = SaVoiture(c.moi);
    if (role == 1) {
        Balayer(c, niveau >= 2);
        LireLeRang(c, dt / 1000.0f);
        LireLesAutres(c, false);
        Accorder(c, EnMission(c, moi));
        AppliquerLesDues(c);
        Envoyer(c, niveau);
        return;
    }
    // Les voitures : seulement si le maitre en decrit et si ce jeu sait en faire naitre. Sinon la circulation reste celle de ce PC.
    const bool possibles = niveau >= 2 && VoituresPossibles() && !m.sansVoitures.Attend(t);
    LireLaListe(c, possibles);
    if (m.nouvelleA.Depuis(t, 60000)) {  // il ne dit rien, ou plus rien : ma rue reste la mienne
        if (!m.copies.empty()) RendreTout(t);
        m.roleA.Mettre(t);
        return;
    }
    const std::uint32_t age = t - m.roleA.a;
    const bool voitures = possibles && !m.voituresA.Depuis(t, 20000), mission = EnMission(c, moi) || EnMission(c, chef);
    Densites(voitures, age);
    Balayer(c, voitures);
    LireLesAutres(c, true);
    Accorder(c, mission);
    Choisir(c);
    AnimerLaFoule(c, dt / 1000.0f);
    for (auto& [cle, k] : m.copies) if (k.voiture && k.etape != Etape::kVue) Guider(c, k, dt / 1000.0f);
    if (!mission) Naitre(c);
    if (m.a[kEtoiles] && m.etoilesA.Depuis(t, 500)) { m.etoilesA.Mettre(t); m.etoiles = Jeu<int>("GET_PLAYER_WANTED_LEVEL", c.moi.lo, c.moi.hi); }
    if (!mission && m.etoiles <= 0) CouperLaFoule(c, voitures && age >= kVoituresMs);  // en mission, ou recherche par la police : personne n'est retire
}
inline void tour(Contexte& c) {
    if (Quelquun(c.moi)) tables::Image(c.moi, c.temps_ms);  // les autres morceaux s'en servent, meme sans la foule
    Memoire& m = M();
    const int niveau = m.niveau >= 0 ? m.niveau : NiveauMonde();
    if (!niveau || !c.api || !c.api->maitres || !c.api->envoyer_monde || !c.api->lire_monde || !Quelquun(c.moi)) return;
    if (!Pret()) return;
    const auto debut = std::chrono::steady_clock::now();
    finir(c.temps_ms);
    Vivre(c, niveau);
    m.depense += std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - debut).count();
    Compter(c.temps_ms);
}
inline void evenement(Contexte& c, const HnhEvenement& e) {
    if (e.sorte == HNH_EV_MESSAGE && e.numero == kPriseParUnJoueur && M().verifie > 0 && c.api) return ApprendrePrise(c, e);
    if ((e.sorte == HNH_EV_ARRIVEE || e.sorte == HNH_EV_DEPART) && e.de < HNH_JOUEURS) M().recues[e.de] = {};  // un jeu relance recompte depuis un
    if (e.sorte == HNH_EV_MESSAGE && e.numero >> 16 == 0x4857u && M().verifie > 0 && c.api) Recevoir(c, e);
}
inline void tout_retirer(Contexte& c) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (m.verifie > 0) {
        for (auto& [cle, k] : m.copies) if (!k.voiture && k.etape != Etape::kVue) Supprimer(k.r, k.e.modele, t);
        for (auto& [cle, k] : m.copies) if (k.voiture && k.etape != Etape::kVue) RendreVoiture(k.r, k.neeA, t);
        for (const auto& l : m.laissees) RendreVoiture(l.r, l.a, t);
        for (Demande& d : m.demandes) { RendreModele(d.modele); d = Demande{}; }
        Abandonner(t);
        if (m.envoye && c.api && c.api->envoyer_monde) { static const HnhMonde rien{}; c.api->envoyer_monde(&rien, 0); }
    }
    Memoire neuve;
    neuve.niveau = m.niveau;
    neuve.verifie = m.verifie;
    neuve.a = m.a;
    neuve.numero = m.numero;     // un numero ne resert pas tout de suite, meme d'une partie a l'autre
    neuve.suite = m.suite;
    neuve.orphelines = m.orphelines;
    neuve.retenues = std::move(m.retenues);
    m = std::move(neuve);
}

}  // namespace hnh_online::monde
