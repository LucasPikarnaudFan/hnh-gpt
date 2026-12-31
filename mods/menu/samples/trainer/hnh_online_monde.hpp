// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : la meme rue chez tous. Autour de chaque joueur, un seul jeu fait vivre la foule (Maitre, hnh_online_contexte.hpp). Celui-la
// decrit ses passants et ses voitures ; les autres coupent leur propre foule et montrent la sienne.
//   role 0 : je suis seul, rien n'est touche.
//   role 1 : quelqu'un depend de moi. Je lis mon monde, je n'y ecris pas, sauf un coup recu et la voiture qu'un joueur vient d'y prendre.
//   role 2 : je depends d'un autre. Ma foule s'arrete de naitre, ce qui reste part petit a petit, et des copies suivent ce qu'il decrit.
// Une entite de mission n'est jamais touchee ni montree ailleurs : chaque PC a deja la sienne. Un joueur, la copie d'un ami, le second heros : pareil.
// Se battre, tirer, les animaux blesses et la police : hnh_online_bagarres.hpp, lu a la toute fin de ce fichier (1.16.1).
// 1.17 : une seule foule, a la taille du plus petit PC. Le maitre reduit SA rue a un budget commun, l'invite n'en cree plus du tout, et chacun dit ce qu'il
// montre : hnh_online_population.hpp et hnh_online_rue.hpp. Sans les fonctions de budget de la bibliotheque, ou avec HNH_POPULATION=0, comme avant.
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
#include "hnh_online_circulation.hpp"  // tout ce qu'une voiture porte : degats, feu, sirene, couleur, assiette ; ici, seulement les appels
#include "hnh_online_contexte.hpp"
#include "hnh_online_pouvoirs.hpp"
#include "hnh_online_registre.hpp"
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
inline constexpr float kPietonM = 70, kChauffeurM = 70, kPassagerM = 60;               // montres jusque-la ; retires un peu plus loin, avant kOrdreM
inline constexpr float kRouleM = 200, kGareeM = 120, kMargeM = 15, kMargeP = 0;
inline constexpr float kEntierM = 60;                                                  // assez pres pour etre entier, si la memoire du jeu ne le dit pas
inline constexpr float kNaitreS = 0.15f;                                               // le temps que met le jeu a faire une voiture
inline constexpr float kChocM = 15, kTraverseM = 45, kTiedeM = 90, kContreM = 12;                    // mes chocs se jouent d'aussi pres ; mes voitures a moi n'arretent personne d'aussi loin
inline constexpr int kPairesMax = 12;                                                  // et tant de paires par image
inline constexpr int kPietons = 40, kRoulent = 24, kGarees = 20;                       // montres au plus ; 16, 8 et 8 si le jeu rame
inline constexpr int kBetes = 8;                                                       // et tant d'animaux ; 4 si le jeu rame
inline constexpr float kBeteM = 35;                                                    // le jeu ne dit pas d'un animal s'il est entier : la distance decide
inline constexpr float kPerduM = 8;                                                    // plus loin que cela de sa place : refait, jamais deplace
inline constexpr std::uint32_t kTuMs = 450;            // le script de l'histoire se tait plus longtemps : le jeu est arrete, ou charge
inline constexpr std::uint32_t kLenteMs = 33, kJeuneMs = 3500, kAbandonMs = 8000, kOrphelinMs = 600000;
// Le depart (1.16.1). Vingt secondes sans rien changer, puis vingt de montee : l'ami voyait une autre rue pendant plus d'une demi-minute. Maintenant la
// foule commune arrive tout de suite, la plus proche d'abord, une naissance a la fois, et celle de ce PC ne s'efface qu'a mesure (Garder). Un crash, lui,
// dit qui il accuse par ses temoins (Ordonner), et HNH_MONDE_PARTAGE coupe le tout.
inline constexpr std::uint32_t kPriseParUnJoueur = 0x48560001u;                        // famille HV des messages, a tous : a = numero | maitre << 32
inline constexpr std::uint32_t kCalmeMs = 1500, kVoituresMs = 1000, kMonteeMs = 1200, kMuetMs = 3000, kPriseMs = 15000;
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
inline int Places(const Ref& v) { return registre::Passagers(v); }  // celles du modele : l'autre compte en donne trop a une deux places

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

// 1.16.1 : se battre, les animaux, la police. Absentes, on s'en passe aussi.
enum Savoir : int { kCompte, kGroupe, kEnLAir, kDansLEau, kDegats, kOrdreCombat, kOrdreFuite, kLigne, kAdresse, kPossede, kArmeValide, kPrendreArme, kDonner, kSac,
                    kViser, kNoir, kCamera, kFlics, kIgnore, kMaximum, kEffacer, kRechercher, kSavoirs };
inline constexpr const char* kNomsSavoirs[kSavoirs] = {
    "COUNT_PEDS_IN_COMBAT_WITH_TARGET", "GET_PED_RELATIONSHIP_GROUP_HASH", "IS_ENTITY_IN_AIR", "IS_ENTITY_IN_WATER", "APPLY_DAMAGE_TO_PED", "TASK_COMBAT_PED",
    "TASK_FLEE_PED", "HAS_ENTITY_CLEAR_LOS_TO_ENTITY", "GET_PED_ACCURACY", "HAS_PED_GOT_WEAPON", "IS_WEAPON_VALID", "SET_CURRENT_PED_WEAPON", "HNH_GIVE_ITEM",
    "_INVENTORY_GET_INVENTORY_ID_FROM_PED", "TASK_GO_TO_COORD_WHILE_AIMING_AT_COORD", "IS_SCREEN_FADED_OUT", "IS_GAMEPLAY_CAM_RENDERING", "SET_CREATE_RANDOM_COPS",
    "SET_POLICE_IGNORE_PLAYER", "GET_MAX_WANTED_LEVEL", "CLEAR_PLAYER_WANTED_LEVEL", "VI_RAISE_PLAYER_WANTED_LEVEL"};

}  // namespace hnh_online::monde
#include "hnh_online_population.hpp"  // 1.17 : couper la source de ma foule, et le budget commun
namespace hnh_online::monde {

// ------------------------------------------------------------------ la memoire
using Cle = std::pair<std::uint64_t, std::uint64_t>;
inline Cle CleDe(const Ref& r) { return {r.lo, r.hi}; }
// Une entite de mon propre jeu : decrite si je suis le maitre, coupee si je depends d'un autre.
struct Suivie {
    Ref r{};
    HnhMonde e{};                                    // ce que j'en dis ; e.numero : 0 tant que personne n'en a eu besoin
    bool voiture = false, regardee = false, lue = false, mission = false, jamais = false, animal = false, enListe = false;
    bool dite = false, rendue = false, sousMesYeux = false;  // elle etait deja dans la liste d'avant (hnh_online_rue.hpp) ; c'etait une copie ; je la vois
    Heure yeuxA;                                     // demande quand ?
    Heure priseA;                                    // un joueur vient de prendre, chez lui, la copie de cette voiture : elle n'est plus decrite
    bool annoncee = false;                           // elle est devenue commune, et je l'ai dit a tous
    Heure renduA;                                    // c'etait ma copie d'une voiture du maitre ; il ne la decrit plus, peut-etre parce qu'un joueur l'a prise
    bool doublon = false;                            // et la voiture partagee qu'elle est devenue existe ici a cote d'elle
    bool epave = false, conduite = false, sirene = false, fuit = false, sol = false, peur = false, melee = false, combat = false, arrive = false;
    std::uint8_t rond = 0, essais = 0;
    std::uint32_t balai = 0;                         // le balayage qui l'a vue en dernier
    int places = 0;
    circulation::Vraie tole;                         // une voiture : son etat, et ce que les autres lui ont fait
    float pres = 1e9f;                               // au plus pres d'un de ceux que cela concerne
    Ref sur{};                                       // sa voiture, s'il est assis
    Heure neeA, lueA, missionA, pasAvant;
    // 1.16.1 : se battre (hnh_online_bagarres.hpp) ; un animal pose au sol, ou qui vole ; sa note dans la liste de chaque ami, la plus petite d'abord
    bool police = false, fusil = false, feu = false, ligne = false, auSol = false;
    std::uint8_t vols = 0;
    Heure tirA, coupA, ligneA, campA, reactionA, entreeA;
    std::array<float, HNH_JOUEURS> note{};
};
enum class Etape : std::uint8_t { kVue, kNee, kLa };  // decrite ; nee ici, a preparer ; montree
enum class Geste : std::uint8_t { kRien, kRester, kAller, kMains, kSol, kViser, kFlaner };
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
    Heure vueA, connueA, neeA, refus, cacheeA, loinA, lueA, bougeA;
    V3 repere{};                                     // ce que dit le maitre : sa place, la derniere fois qu'il a fait un pas (bougeA)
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
    fidele::Tenue tenue;                             // comment elle est tenue a sa place, et ce qui manque encore (tenue.dernier)
    V3 lancee;
    Heure lanceeA;                                   // la vitesse qu'elle avait quand je l'ai laissee : si elle change d'un coup, je l'ai percutee
    int places = 0;
    bool occupee = false, moteur = false, detruite = false;
    bool auJoueur = false;                           // le corps d'un joueur est au volant : elle est a lui, je n'y touche plus
    circulation::Montree tole;                       // tout ce qu'elle porte
    Heure assiseA, heurtA, attendueA;                // quelqu'un vient d'y etre assis ; elle vient d'etre percutee ; depuis quand elle devrait se voir ici
    V3 heurt;                                        // et la vitesse qu'elle a prise
    Heure voleeA, rejointA;                          // un joueur la prend, ailleurs : elle va la ou il s'est arrete, et n'en bouge plus
    V3 rejoint;
    // 1.16.1 : un animal ; l'arme vue dans sa main, ce qu'il vise, ses tirs et ses coups
    bool bete = false, gauche = false, presse = false;
    std::uint8_t dons = 0;
    std::uint32_t enMain = 0;
    V3 vise;
    Heure mainA, armeA, donA, balleA, rafaleA, coupA;
    // ce qui ne se redemande pas a chaque passage (Econome) : sa voiture, s'il est assis ; vivant a cet instant
    Ref sur{};
    Heure surA, vivantA;
    Heure placeA;                                    // depuis quand un pareil d'ici tient sa place
};
struct Naissance {
    std::uint64_t tache = 0, epingle = 0, modele = 0;
    std::uint32_t cle = 0;
    bool voiture = false, tenu = false;              // tenu : j'ai demande son modele, je dois le rendre
    V3 ou;
    Ref candidat{};
    Heure depuis, vuA, perteA;
    std::uint32_t tenueA = 0;                        // la derniere fois que j'ai dit aux autres morceaux d'attendre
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
    Heure parleA;                                    // le dernier passage du script de l'histoire (LesSilences)
    bool arrete = false;                             // il se tait, ou se taisait juste avant cette image, depuis kTuMs
    std::uint32_t compteEnTrop = 0;                  // ce que ce silence a deja ajoute a l'age des copies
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
    bool vite = false;                               // quelqu'un vient de partir, de s'arreter ou de tomber : le dire sans attendre
    // ses copies
    std::vector<HnhMonde> recus;
    Heure bougeA;                                    // la derniere fois que quelque chose a bouge chez le maitre ; plus rien d'un coup : son jeu est arrete
    bool fige = false;
    std::map<std::uint32_t, Copie> copies;           // maitre << 16 | numero
    std::map<std::uint32_t, Heure> prises;           // celles qu'un joueur a prises : le maitre les decrit encore un instant
    struct Laissee { Ref r{}; Heure a; bool effacer = false; };  // effacer : une voiture en double, cachee, qui ne doit pas rester dans la rue
    std::vector<Laissee> laissees;                   // prises par un joueur : rendues au jeu quand plus personne ne les partage
    std::vector<Laissee> retenues;                   // trop jeunes pour etre rendues : elles attendent leurs trois secondes, meme apres la partie
    std::vector<Laissee> rendues;                    // nees de nous, laissees dans la rue : l'une d'elles peut faire double avec la voiture d'un joueur
    Heure doublesA;
    struct Vu { std::uint64_t modele = 0; Heure a; };
    std::array<Vu, HNH_VEHICULES + 1> partagees{};   // depuis quand chaque voiture partagee existe
    Naissance naissance;
    std::array<Naissance, 8> orphelines{};           // abandonnees en route ; elles survivent a la partie
    std::array<Demande, 4> demandes{};               // la derniere : pour le conducteur d'une voiture qui nait
    std::size_t aAnimer = 0;
    float resteAnimer = 0;
    int ratees = 0, rateesVoiture = 0, rateesGens = 0;
    int voulusP = 0, voulusV = 0, montresP = 0, montresV = 0, ambiantsP = 0, ambiantsV = 0;
    int butP = 0, butV = 0;                          // combien il y en aura une fois la montee finie : la rue ne se vide pas plus bas que cela
    std::vector<std::pair<float, Cle>> aCouper;
    Heure creeA, pause, pauseVoitures, sansVoitures, suspendu, choixA, accordA, coupeA, triA, nouvelleA, voituresA;
    int unite = 0;                                   // les angles du jeu : 0 inconnu, 1 radians, 2 degres
    // la circulation
    int ordres = 0;                                  // ce qu'il reste d'ordres sur l'etat des voitures, a cette image
    bool nuit = false;
    Heure heureA, auLoinA, peseeA, sondeA;           // auLoinA : jusque-la, plus de conducteur au loin, le jeu l'avait deja simplifie
    circulation::Lointains lointains;                // une voiture ou quelqu'un de simplifie est assis se pose-t-elle encore ?
    struct Perdue { Ref r; Heure a, neeA, pasAvant; };
    std::vector<Perdue> perdues;                     // avec quelqu'un de simplifie dedans : coupees des que plus personne ne les partage (CouperLesPerdues)
    int loinRatees = 0;
    circulation::Compte compte;
    struct Annonce { std::uint32_t de = 0; std::uint64_t a = 0; Heure quand; };
    std::array<Annonce, 16> annonces{};              // « je prends cette voiture » : qui, et laquelle
    std::size_t annonceN = 0;
    // les coups
    std::uint32_t suite = 0;
    struct Recue { bool su = false; std::uint32_t suite = 0; float jetons = 20; Heure a; };
    std::array<Recue, HNH_JOUEURS> recues{};
    struct Due { std::uint16_t numero = 0; float force = 0; Heure a; std::uint32_t de = 0; };
    std::vector<Due> dues;                           // un coup sur quelqu'un de trop loin : applique des qu'il est entier
    // 1.16.1 : la foule tout de suite, sans trou
    std::array<bool, kSavoirs> s{};
    std::array<std::uint64_t, HNH_JOUEURS + 1> visages{};  // les visages des joueurs, meme partis, et celui du second heros : jamais des passants
    bool pleine = false;                             // la foule commune est la, aux quatre cinquiemes
    float densite = 1;                               // la part de ma foule qui a encore le droit de naitre ; elle ne remonte pas
    int locauxP = 0;                                 // mes passants autour de moi, au depart
    // les combats
    struct ABlesser { float force = 0; V3 ou; std::uint32_t genre = 0, arme = 0; std::uint16_t numero = 0; Heure ditA, quand; };
    std::array<ABlesser, HNH_JOUEURS> aBlesser{};    // le maitre : ce que chaque ami doit encore perdre
    std::array<Recue, HNH_JOUEURS> souffrances{};    // et ce que j'ai deja recu de chacun
    std::uint32_t suiteB = 0, suiteE = 0, hasard = 0x9E3779B9u;
    Heure alerteA, compteA, equipeA, balleA, rafaleA, mortA, etatA, redirigeA;
    std::array<std::uint32_t, 4> camps{};
    std::size_t campsNotes = 0;
    // la police : les etoiles du groupe, les miennes a la derniere lecture, et ce que chacun sait deja
    int groupe = 0, etoilesVues = 0;
    std::array<int, HNH_JOUEURS> etoilesDites{};
    bool verrou = false, ignore = false;
    Heure policeA, poseeA, baisseA, finA, verrouA;
    unsigned tirsLus = 0, ballesMontrees = 0, coupsMontres = 0, blessuresDites = 0, blessuresRecues = 0, pleineEn = 0;
    // 1.17 : une seule foule (hnh_online_population.hpp, hnh_online_rue.hpp)
    Source source;                                   // ce que j'ai ferme dans ce jeu ; survit a la partie, jusqu'a ce que tout soit rendu
    Rythme rythme;                                   // mes images par seconde, et ce qu'elles permettent
    Commun commun;                                   // ce que montre le plus petit de nous
    std::array<float, 3> place{1.0f, 1.0f, 1.0f};    // le maitre : la part de ses passants, de ses voitures, de ses garees qui peut encore naitre
    std::array<float, 3> part{};                     // et celle qui tient sa rue a la bonne taille (Chercher) ; 0 : pas encore cherchee
    std::array<int, 3> enTrop{}, enReserve{};        // combien il en a de trop pres de nous, et en tout
    struct Ecart { bool su = false; int attendus = 0, montres = 0, manquants = 0, trop = 0, pire = 0; };
    std::array<Ecart, HNH_JOUEURS> ecarts{};         // le maitre : ce que chaque ami montre de sa rue
    Ecart ecart;                                     // l'invite : ce que lui montre
    Heure montreA, tropA;                            // tropA : depuis quand le maitre a trop de monde pres de nous
    std::uint32_t echange = 0;                       // le commun a qui un pareil d'ici vient de laisser sa place : il nait avant les autres
    Heure echangeA;
    unsigned retires = 0, nesIci = 0;                // depuis la derniere ligne : retires par le maitre ; nes chez l'invite malgre tout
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
        for (int k = 0; k < kSavoirs; ++k) m.s[static_cast<std::size_t>(k)] = shvi::native_exists(std::string_view(kNomsSavoirs[k]));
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
    if (!Quelquun(r) || Meme(r, c.moi) || Meme(r, m.autre) || Meme(r, pouvoirs::DuMenu()) || CopieDe(r) || registre::Connait(r)) return true;
    for (const Ref& p : c.pantin) if (Meme(p, r)) return true;
    for (const Ref& v : c.vehicule) if (Meme(v, r)) return true;
    for (const auto* liste : {&m.laissees, &m.retenues}) for (const auto& l : *liste) if (Meme(l.r, r)) return true;
#ifdef HNH_ONLINE_PANTINS
    if (pantins::DejaPris(r)) return true;
#endif
    return false;
}
// Le visage d'un joueur, present ou parti, ou celui du second heros. Le jeu garde parfois un ancien corps comme un passant : l'ami s'y verrait en double.
inline bool UnVisage(const Contexte& c, std::uint64_t modele) {
    const auto& v = M().visages;
    return modele && (registre::Visage(c, modele) || std::find(v.begin(), v.end(), modele) != v.end());
}
// hnh_online_rue.hpp
inline void CouperLaSource(const Contexte& c, bool voitures, bool mission);
inline void ChoisirLaRue(const Contexte& c, int niveau);
inline void ReduireLaRue(const Contexte& c, bool mission);
inline void DireCeQueJeMontre(const Contexte& c);
inline void Comparer(const Contexte& c);
inline void CompterLaRue();
// hnh_online_bagarres.hpp
inline void LireLeCombat(const Contexte& c, Suivie& s, std::uint8_t rond);
inline std::uint32_t DrapeauxDuCombat(const Suivie& s, std::uint32_t t);
inline void LireLesTirs(Contexte& c);
inline void Riposter(Contexte& c, Suivie& s, std::uint32_t de);
inline void PolicierFrappe(Contexte& c, const Suivie& s, bool mort);
inline bool Viser(const Contexte& c, Copie& k);
inline void MontrerLesCombats(const Contexte& c);
inline void Souffrir(Contexte& c, const HnhEvenement& e);
inline bool PoliceCommune();
inline void LaPolice(Contexte& c, bool mission);
inline void RendreLaPolice(const Contexte& c);
inline void ApprendreLesEtoiles(Contexte& c, const HnhEvenement& e);
inline void CompterLesCombats();
inline std::uint32_t CleCopie(const HnhMonde& e) { return static_cast<std::uint32_t>(e.maitre) << 16 | e.numero; }
inline std::uint32_t CleVoiture(const HnhMonde& e) { return static_cast<std::uint32_t>(e.maitre) << 16 | e.dans; }
inline void Ordonner(const char* quoi, std::uint32_t t) { Jalon(Morceau::kMonde, quoi, t); }

// ================================================================== mon monde : le lister, puis le lire petit a petit
// Un genre a la fois, chacun une fois par seconde.
inline void Balayer(const Contexte& c, bool voitures) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    // Au depart, les deux premieres listes tout de suite. Ensuite deux par seconde : ce que ce jeu fait naitre malgre tout est coupe, ou dit aux autres, plus tot.
    if (!m.balaiA.Depuis(t, m.roleA.Recent(t, 1500) ? 200 : !voitures ? 2000 : Population() ? 500 : 1000)) return;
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
        s.jamais = m.a[kTrain] && Jeu<bool>("IS_THIS_MODEL_A_TRAIN", s.e.modele);  // sur ses rails, a l'heure du jeu, qui est la meme pour tous
        if (!s.jamais) s.tole.genre = circulation::Reconnaitre(s.e.modele);
        s.jamais = s.jamais || (s.tole.genre.vole && !circulation::Vols());
    } else {
        s.animal = m.a[kAnimal] && Jeu<bool>("GET_IS_ANIMAL", r.lo, r.hi);
        if (s.animal) s.e.genre = HNH_G_ANIMAL;
        s.jamais = Jeu<bool>("IS_PED_A_PLAYER", r.lo, r.hi);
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
    if (!s.regardee) {
        Regarder(s, t);
        if (m.source.fermeeA.su && m.source.fermeeA.Depuis(t, 5000) && !s.jamais && !s.mission && !s.animal && !s.rendue && !Reservee(c, r)) ++M().nesIci, M().source.malgre += s.voiture;
    }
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
    // Un animal ne se montre que pose au sol : une copie ne vole ni ne nage. Trois lectures de suite en l'air : un oiseau, il n'est plus jamais decrit.
    // IS_ENTITY_IN_AIR lit le morceau 0x46 sans regarder s'il est la (lu : 0x208425e) : sans un « oui », pas de question, et il n'est pas montre.
    if (s.animal && s.vols < 3 && rond % 4 == 0 && Long(Moins(p, m.moi)) < kEntierM && tables::Morceaux(r, {0x46}) == tables::Avis::kOui) {
        const bool vole = (m.s[kEnLAir] && Jeu<bool>("IS_ENTITY_IN_AIR", r.lo, r.hi)) || (m.s[kDansLEau] && Jeu<bool>("IS_ENTITY_IN_WATER", r.lo, r.hi));
        s.vols = vole ? static_cast<std::uint8_t>(s.vols + 1) : std::uint8_t{0};
        s.auSol = s.auSol || !vole;
    }
    if (!decrire && !(s.voiture && m.role == 1 && m.commun.su)) return true;
    if (const V3 v = Vitesse(r); Fini(v) && Long(v) < 120) Vers(e.vitesse, v);
    if (!decrire) return s.conduite = Quelquun(SurSiege(r, -1)), true;  // roule-t-elle ou est-elle garee ? Le budget n'est pas le meme
    if (const float cap = Jeu<float>("GET_ENTITY_HEADING", r.lo, r.hi) * kDeg; std::isfinite(cap)) e.cap = cap;
    const float allant = Plat(De(e.vitesse));
    std::uint32_t d = s.mission ? HNH_W_MISSION : 0;
    if (s.voiture) {
        if (rond % 4 == 0 || s.tole.change) {
            s.epave = Jeu<bool>("IS_ENTITY_DEAD", r.lo, r.hi);
            s.conduite = !s.epave && Quelquun(SurSiege(r, -1));
            s.sirene = s.conduite && m.a[kSirene] && Jeu<bool>("IS_VEHICLE_SIREN_ON", r.lo, r.hi);
        }
        if (s.epave) d |= HNH_W_EPAVE;
        if (s.conduite) d |= HNH_W_MOTEUR;
        if (s.sirene) d |= HNH_W_SIRENE;
        if (!s.conduite && allant < 0.3f) d |= HNH_W_GARE;
        e.drapeaux = d;
        circulation::Decrire(r, s.tole, e, rond, s.epave, allant, s.pres, M().unite, t);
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
    }
    LireLeCombat(c, s, rond);  // contre qui, avec quoi
    if (s.fuit) d |= HNH_W_FUIT;
    if (s.sol) d |= HNH_W_AU_SOL;
    if (s.peur) d |= HNH_W_PEUR;
    d |= DrapeauxDuCombat(s, t);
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
        // Ma propre copie : Animer et Guider viennent de demander ou elle est, et dans quelle voiture.
        if (const Copie* k = Econome() && s.regardee ? CopieDe(s.r) : nullptr; k && (k->voiture || k->surA.Recent(c.temps_ms, 1000))) {
            Vers(s.e.pos, k->ici);
            s.sur = k->sur;
            s.lue = true;
            s.lueA.Mettre(c.temps_ms);
            continue;
        }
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
// Peut-on en parler ? Ni une mission, ni un joueur, ni ce qui ne se montre pas ailleurs.
inline bool Racontable(const Contexte& c, const Suivie& s, int niveau) {
    if (!s.lue || s.jamais || s.mission || s.doublon || s.priseA.Recent(c.temps_ms, kPriseMs) || (niveau < 2 && (s.voiture || s.animal || Quelquun(s.sur))) || Reservee(c, s.r)) return false;
    return s.voiture || !(UnVisage(c, s.e.modele) || (s.animal && (!s.auSol || s.vols > 1)));
}
// Les places (1.16.1), sans budget commun. Chaque ami a sa liste : ce qui est pres de lui, et d'abord devant lui. On sert chacun son tour, jusqu'a ce que le paquet soit plein.
// Ma propre place ne compte pas : ce que je vois, je l'ai deja. Un acteur d'une bagarre passe devant, et qui est dans la liste y reste : rien ne clignote.
inline void ChoisirPourChacun(const Contexte& c, int niveau) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    V3 ou[HNH_JOUEURS], va[HNH_JOUEURS];
    std::size_t n = 0;
    for (std::uint32_t q = 0; q < HNH_JOUEURS; ++q)
        if (q != c.ma_place && (c.presents >> q & 1u) && c.frais[q] && Maitre(c, q) == c.ma_place) ou[n] = De(c.etat[q].pos), va[n++] = De(c.etat[q].vitesse);
    std::vector<Suivie*> choix, occupants;
    for (auto& [cle, s] : m.suivies) {
        const bool avant = std::exchange(s.enListe, false);
        s.note.fill(1e9f);
        s.pres = 1e9f;
        if (!Racontable(c, s, niveau)) continue;
        const V3 p = De(s.e.pos);
        float mieux = 1e9f;
        for (std::size_t k = 0; k < n; ++k) {
            const V3 d = Moins(p, ou[k]);
            const float x = Long(d);
            s.pres = std::min(s.pres, x);
            if (x > (s.voiture ? kVoitureVueM : kPietonVuM) + (avant ? 10 : 0)) continue;
            float note = std::min(x, Long(Moins(d, Fois(va[k], 1.5f))));                                  // la ou il sera dans une seconde et demie
            if (Plat(va[k]) > 2 && d.x * va[k].x + d.y * va[k].y > 0) note *= 0.8f;                        // devant lui
            if (s.voiture && !s.conduite) note *= 1.4f;                                                    // une voiture garee ne presse pas
            if (s.combat || s.melee || s.tirA.Recent(t, 5000)) note -= 60;
            if (avant) note -= s.entreeA.Recent(t, 3000) ? 40.0f : 12.0f;
            s.note[k] = note;
            mieux = std::min(mieux, note);
        }
        if (mieux >= 1e8f) continue;
        if (!avant) s.entreeA.Mettre(t);
        (Quelquun(s.sur) ? occupants : choix).push_back(&s);
    }
    for (Suivie* s : occupants) {  // un occupant vient avec sa voiture, juste apres elle, ou pas du tout
        const auto v = m.suivies.find(CleDe(s->sur));
        if (v == m.suivies.end()) continue;
        for (std::size_t k = 0; k < n; ++k) s->note[k] = v->second.note[k] + (s->e.siege == -1 ? 0.01f : 0.02f);
        choix.push_back(s);
    }
    std::vector<Suivie*> listes[HNH_JOUEURS];
    std::size_t la[HNH_JOUEURS] = {}, pris = 0;
    for (std::size_t k = 0; k < n; ++k) {
        for (Suivie* s : choix) if (s->note[k] < 1e8f) listes[k].push_back(s);
        std::sort(listes[k].begin(), listes[k].end(), [k](const Suivie* a, const Suivie* b) { return a->note[k] < b->note[k]; });
    }
    m.rang.clear();
    for (bool encore = true; encore && pris < HNH_MONDE_MAX;) {
        encore = false;
        for (std::size_t k = 0; k < n && pris < HNH_MONDE_MAX; ++k)
            while (la[k] < listes[k].size()) {
                Suivie* const s = listes[k][la[k]++];
                if (s->enListe) continue;
                if (Quelquun(s->sur)) { const auto v = m.suivies.find(CleDe(s->sur)); if (v == m.suivies.end() || !v->second.enListe) continue; }
                s->enListe = encore = true;
                if (!s->e.numero) s->e.numero = Numeroter();
                m.rang.push_back(s);
                ++pris;
                break;
            }
    }
}
inline void Envoyer(Contexte& c, int niveau) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (!m.envoiA.Depuis(t, m.vite ? 34 : 100)) return;
    m.vite = false;
    m.envoiA.Mettre(t);
    if (m.commun.su) ChoisirLaRue(c, niveau);  // 1.17 : une seule liste, a la taille du plus petit PC
    else ChoisirPourChacun(c, niveau);
    std::stable_partition(m.rang.begin(), m.rang.end(), [](const Suivie* s) { return s->voiture; });  // une voiture avant ses occupants
    m.paquet.clear();
    for (Suivie* s : m.rang) {
        HnhMonde& e = s->e;
        e.dans = 0;
        if (Quelquun(s->sur)) {
            const Suivie& v = m.suivies.find(CleDe(s->sur))->second;
            if ((e.drapeaux & HNH_W_MORT) || Sieger(*s, v)) {
                e.dans = v.e.numero;
                std::memcpy(e.vitesse, v.e.vitesse, sizeof(e.vitesse));
                std::memcpy(e.pos, v.e.pos, sizeof(e.pos));
                e.temps_ms = v.e.temps_ms;
            }
        }
        if (!s->voiture && s->combat && !(e.drapeaux & HNH_W_MORT))  // un tir, un coup : ceux de cette image, pas ceux de la derniere relecture
            e.drapeaux = (e.drapeaux & ~static_cast<std::uint32_t>(HNH_W_VISE | HNH_W_TIRE | HNH_W_BAGARRE | HNH_W_POLICE)) | DrapeauxDuCombat(*s, t);
        m.paquet.push_back(e);
    }
    static const HnhMonde rien{};
    c.api->envoyer_monde(m.paquet.empty() ? &rien : m.paquet.data(), static_cast<std::uint32_t>(m.paquet.size()));
    m.envoye = true;
}
// Chacun de ceux que je decris est relu six a huit fois par seconde, quelques-uns a chaque image : quelqu'un a pied change d'avis d'un coup, une voiture
// garee non. En tout, pas plus de lectures qu'avant.
inline std::uint32_t Tous(const Suivie& s) { return !s.voiture ? Quelquun(s.sur) ? 150 : 120 : s.conduite || s.epave || Plat(De(s.e.vitesse)) >= 0.3f ? 150 : 300; }
inline void LireLeRang(const Contexte& c, float dt) {
    Memoire& m = M();
    float parSeconde = 0;
    for (const Suivie* s : m.rang) parSeconde += 1000.0f / static_cast<float>(Tous(*s));
    m.reste = std::min(m.reste + parSeconde * dt, 24.0f);
    for (std::size_t vus = 0, n = m.rang.size(); m.reste >= 1 && vus < n && !m.rang.empty(); ++vus) {
        if (m.aLire >= m.rang.size()) m.aLire = 0;
        Suivie* const s = m.rang[m.aLire++];
        if (!s->lueA.Depuis(c.temps_ms, Tous(*s))) continue;
        m.reste -= 1;
        const bool allait = Plat(De(s->e.vitesse)) >= 0.3f;
        const std::uint32_t avant = s->e.drapeaux;
        if (!Relire(c, *s, true)) { Oublier(*s); continue; }
        m.vite = m.vite || (!s->voiture && (allait != (Plat(De(s->e.vitesse)) >= 0.3f) || ((avant ^ s->e.drapeaux) & (HNH_W_MORT | HNH_W_PEUR | HNH_W_AU_SOL))));
    }
}

// Un animal peut-il recevoir un ordre ou un coup ? Les deux lisent les morceaux 0x12 et 0x03 sans regarder s'ils sont la (lu : 0x1a5f83b, 0x1a5f97d,
// 0x54167e), et personne n'a encore vu en jeu qu'un animal les garde toujours : il faut etre tout pres, et que la lecture ne dise pas non.
inline bool BeteEntiere(const Ref& r, float pres) { return pres < kBeteM + 10 && tables::Morceaux(r, {0x12, 0x03}) != tables::Avis::kNon; }
inline bool PeutBlesser(const Suivie& s, float pres) { return s.animal ? BeteEntiere(s.r, pres) : tables::Entier(s.r, pres < kEntierM); }
// Un ami a blesse, chez lui, la copie de quelqu'un qui vit ici. Le vrai recoit le coup, et il reagit.
inline void Blesser(Contexte& c, Suivie& s, float force, std::uint32_t de) {
    Memoire& m = M();
    const Ref& r = s.r;
    const int plein = std::max(1, Jeu<int>("GET_ENTITY_MAX_HEALTH", r.lo, r.hi, false)), sante = Jeu<int>("GET_ENTITY_HEALTH", r.lo, r.hi);
    if (sante <= 0) return;
    const int perte = force >= 1000 ? sante : std::max(1, static_cast<int>(std::lround(static_cast<float>(plein) * force / 1000.0f)));
    if (s.animal) {  // sa vie ne s'ecrit jamais (elle fige le jeu) : seulement par le code des degats
        if (!m.s[kDegats]) return;
        Ordonner("coup sur un animal", c.temps_ms);
        Jeu("APPLY_DAMAGE_TO_PED", r.lo, r.hi, perte, 0, std::uint64_t{0}, std::uint64_t{0}, true, 0xA2719263u);
        ++m.coupsRecus;
        return;
    }
    Ordonner("coup recu", c.temps_ms);
    Jeu("SET_ENTITY_HEALTH", r.lo, r.hi, std::max(0, sante - perte), std::uint64_t{0}, std::uint64_t{0}, false, false);
    ++m.coupsRecus;
    if (!pouvoirs::SansPolice(de)) PolicierFrappe(c, s, perte >= sante);  // 1.17 : celui que la police laisse ne fait chercher personne
    if (perte < sante) Riposter(c, s, de);
}
// Un ami monte, chez lui, dans la copie de cette voiture. Ici ses passants en descendent : elle s'arrete la, et hnh_online_vehicules.hpp la partage.
inline void VoiturePrise(const Contexte& c, Suivie& s) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    s.priseA.Mettre(t);
    s.pasAvant.Attendre(t, 3000);
    m.accordA.Oter();  // la suite n'attend pas (Accorder)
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
    if (PeutBlesser(*s, Long(Moins(ici, m.moi)))) Blesser(c, *s, e.force, de);
    else if (m.dues.size() < 16) { m.dues.push_back({s->e.numero, e.force, {}, de}); m.dues.back().a.Attendre(t, 8000); }
}
inline void AppliquerLesDues(Contexte& c) {
    Memoire& m = M();
    for (std::size_t k = m.dues.size(); k-- > 0;) {
        const Memoire::Due d = m.dues[k];
        Suivie* const s = ParNumero(d.numero);
        const bool la = s && Vivant(s->r);
        if (la && d.a.Attend(c.temps_ms) && !PeutBlesser(*s, Long(Moins(De(s->e.pos), m.moi)))) continue;
        if (la && d.a.Attend(c.temps_ms) && !s->mission) Blesser(c, *s, d.force, d.de);
        m.dues.erase(m.dues.begin() + static_cast<std::ptrdiff_t>(k));
    }
}

// ================================================================== celui qui depend : faire naitre une copie, la preparer, la rendre
inline void RendreModele(std::uint64_t modele) { registre::RendreModele(modele); }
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
// Il va quitter ce morceau : la copie ou il est assis relit son volant des cette image, au lieu d'etre poussee encore une demi-seconde sous lui.
inline void RelireSonVolant(const Ref& ped) {
    if (Copie* const v = CopieDe(SaVoiture(ped)); v && v->voiture) v->lueA.Oter();
}
// Seulement ce que ce morceau a fait naitre. Le registre commun l'efface, verifie qu'il n'existe plus, et recommence quand le script du moment en a le
// droit (hnh_online_registre.hpp). Loin, il est simplifie : DELETE_PED ne ferait rien (0x1a233b3), il est donc rendu au jeu. Faux : il est au jeu.
inline bool Supprimer(const Ref& ped, std::uint64_t modele, std::uint32_t t) {
    if (!Quelquun(ped)) return true;
    const Ref moi = Jeu<Ref>("PLAYER_PED_ID");
    const bool la = Vivant(ped);
    if (la) RelireSonVolant(ped);
    if (const float loin = la && Quelquun(moi) ? Long(Moins(Ou(ped), Ou(moi))) : 0.0f; !(loin < kOrdreM) || !tables::Entier(ped, loin < kEntierM)) {
        Jeu("SET_BLOCKING_OF_NON_TEMPORARY_EVENTS", ped.lo, ped.hi, false);
        Jeu("SET_PED_KEEP_TASK", ped.lo, ped.hi, false);
        registre::Retirer(Morceau::kMonde, ped, modele, registre::Sorte::kPietonRendu, t);
        return false;
    }
    registre::Retirer(Morceau::kMonde, ped, modele, registre::Sorte::kPieton, t);
    return true;
}
// Un ami vient d'abimer, ou de percuter, chez lui, la copie d'une voiture qui vit ici : la vraie le recoit une fois, et la liste le montre a tous.
inline void DegatDemande(const Contexte& c, const HnhEvenement& e) {
    Memoire& m = M();
    const std::uint32_t de = e.de;
    degats::Message d;
    if (m.role != 1 || e.vers != c.ma_place || de >= HNH_JOUEURS || de == c.ma_place || !(c.presents >> de & 1u) || Maitre(c, de) != c.ma_place || !c.frais[de]) return;
    if (!degats::Lire(e, d) || !d.cible.foule || d.cible.maitre != c.ma_place) return;
    Suivie* const s = ParNumero(d.cible.numero);
    if (!s || !s->voiture || s->mission || s->jamais || s->doublon || Reservee(c, s->r) || !Vivant(s->r)) return;
    if (Long(Moins(De(s->e.pos), De(c.etat[de].pos))) > 200 || Jeu<bool>("IS_ENTITY_A_MISSION_ENTITY", s->r.lo, s->r.hi)) return;
    m.compte.recues += circulation::Appliquer(s->r, s->tole, d, c.temps_ms);
}
// En trop : elle ne se voit plus, meme trop jeune pour partir. Faux : j'y suis assis ; elle se montre, et elle reste. Quelqu'un de simplifie dedans : ni l'un
// ni l'autre n'est possible, elle attend.
inline bool CacherVoiture(const Ref& v) {
    const Ref moi = Jeu<Ref>("PLAYER_PED_ID");
    if (!Quelquun(moi) || !Vivant(v) || !M().a[kVisible] || !registre::La("IS_ENTITY_VISIBLE")) return true;
    const bool dedans = Meme(SaVoiture(moi), v);
    if (Jeu<bool>("IS_ENTITY_VISIBLE", v.lo, v.hi) != dedans) {
        if (!registre::VoiturePeutSeCacher(v)) return true;
        Jeu("SET_ENTITY_VISIBLE", v.lo, v.hi, dedans);
    }
    return !dedans;
}
// En mode stable, une voiture n'est jamais effacee : elle est rendue au jeu, qui la range quand personne ne regarde. Trop jeune, elle attend :
// rangee avant ses trois secondes, elle laisserait sa case prise pour toujours (hnh_online_tables.hpp).
inline void RendreVoiture(Ref v, const Heure& neeA, std::uint32_t t, bool effacer = false) {
    if (effacer) effacer = CacherVoiture(v);
    if (!registre::Peut()) return M().retenues.push_back({v, neeA, effacer});  // ce script n'en a pas le droit : le jeu n'en ferait rien, sans le dire
    if (!Vivant(v)) return;
    if (!neeA.Depuis(t, kJeuneMs) || (!neeA.Depuis(t, 20000) && tables::EncoreEnCours(v))) return M().retenues.push_back({v, neeA, effacer});
    if (!effacer) {
        auto& l = M().rendues;
        if (l.size() >= 64) l.erase(l.begin());
        l.push_back({v, {}});
        l.back().a.Mettre(t);
    }
    registre::Retirer(Morceau::kMonde, v, Modele(v), effacer ? registre::Sorte::kVoiture : registre::Sorte::kVoitureRendue, t);  // et verifie que le jeu l'a vraiment reprise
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
// Un jeu qui sauvegarde, qui charge ou qui est en pause ne finit aucune voiture, et l'heure, elle, avance : la voiture passait pour assez vieille, partait trop
// jeune, ou roulait avant d'etre finie. Le script de l'histoire se tait alors aussi. Ce temps-la ne compte pour l'age d'aucune.
inline void LesSilences(std::uint32_t t) {
    Memoire& m = M();
    const bool parle = registre::Peut();
    const std::uint32_t tu = m.parleA.su ? t - m.parleA.a : 0u;
    if (!std::exchange(m.arrete, tu > kTuMs) && m.arrete) for (auto& [cle, k] : m.copies) k.tole.vecu -= std::min(k.tole.vecu, m.compteEnTrop);
    if (m.arrete) {
        const auto plusTard = [t, tu](Heure& neeA) { const std::uint32_t age = t - neeA.a; if (neeA.su) neeA.a = age > tu ? neeA.a + tu : t; };  // apprise pendant ce silence : jamais dans le futur
        if (parle) {
            for (auto& [cle, k] : m.copies) plusTard(k.neeA);
            for (auto& [cle, s] : m.suivies) plusTard(s.neeA);
            for (auto& p : m.perdues) plusTard(p.neeA);
            for (auto& l : m.retenues) plusTard(l.a);
            for (auto& l : m.laissees) plusTard(l.a);
        }
    }
    if (parle || !m.parleA.su) m.parleA.Mettre(t), m.compteEnTrop = 0;
}
// Vrai tant qu'il en reste une. La page l'appelle aussi apres la fin.
inline bool finir(std::uint32_t t) {
    Memoire& m = M();
    LesSilences(t);
    bool reste = false;
    for (Naissance& o : m.orphelines) {
        if (!o.epingle) continue;
        Ref faite{};
        const int la = Arrivee(o, &faite, t);
        if (la == 0 && !o.depuis.Depuis(t, kOrphelinMs)) { reste = true; continue; }
        if (la > 0) {
            Heure neeA;
            neeA.Mettre(t);
            if (o.voiture) registre::VoitureNee(faite);
            if (o.voiture) RendreVoiture(faite, neeA, t, true);  // personne ne l'a vue : laissee la, vide, elle barrait la rue de ce PC seul
            else Supprimer(faite, o.modele, t);
        }
        Lacher(o);
    }
    if (!m.retenues.empty()) {
        std::vector<Memoire::Laissee> l;
        l.swap(m.retenues);
        for (const auto& v : l) RendreVoiture(v.r, v.a, t, v.effacer);  // celles qui n'ont pas l'age y retournent
    }
    if (m.role == 0 && !Rouvrir(m.source, t)) reste = true;  // je ne depends plus de personne : ma foule peut renaitre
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
// Entre deux listes, ce jeu a pu faire naitre quelqu'un juste la, que je ne connais pas encore : demandee contre lui, une voiture ne finirait jamais de naitre.
inline bool UnInconnu(const V3& ou) {
    constexpr int kAuPlus = 384;
    static std::vector<Ref> la;
    if (!tables::PeutLister(kAuPlus)) return false;
    la.resize(kAuPlus);
    const int n = std::min(shvi::world_get_all(SHVI_ENTITY_PED, la.data(), kAuPlus), kAuPlus);
    for (int k = 0; k < n; ++k) {
        const Ref r = la[static_cast<std::size_t>(k)];
        if (!Quelquun(r)) continue;
        const auto deja = M().suivies.find(CleDe(r));  // dans la liste mais pas encore lu, PlacePrise ne le voit pas non plus
        if ((deja != M().suivies.end() && deja->second.lue) || !Vivant(r)) continue;
        if (const V3 d = Moins(Ou(r), ou); std::fabs(d.z) < 2.5f && Plat(d) < 3.3f) return true;
    }
    return false;
}
// 1.17. Un des miens tient la place d'un commun qui n'est pas encore ne. Les deux jeux garnissent les memes bancs et les memes parkings, souvent des memes gens :
// chacun attendait l'autre, et l'on voyait les deux cote a cote, ou aucun (dans la vraie partie : 14 doublons, et « place occupee » sans fin).
inline Copie* QuiAttendSaPlace(const Suivie& s) {
    Copie* elle = nullptr;
    float d = 1e9f;
    for (auto& [cle, k] : M().copies) {
        if (k.etape != Etape::kVue || !k.voulue || !k.decrite || k.e.dans) continue;
        const V3 v = Moins(De(k.e.pos), De(s.e.pos));
        if (const float x = Plat(v); std::fabs(v.z) < 3 && x < (k.voiture && s.voiture ? 4.6f : 3.3f) && x < d) d = x, elle = &k;
    }
    return elle;
}
inline bool EnEchange(std::uint32_t t) {
    const Memoire& m = M();
    if (!m.echange || !m.echangeA.Recent(t, 3000)) return false;
    const auto i = m.copies.find(m.echange);
    return i != m.copies.end() && i->second.etape == Etape::kVue && i->second.voulue;
}
inline bool UnPareil(const Copie& k) {
    for (const auto& [cle, s] : M().suivies)
        if (s.lue && !s.jamais && !s.mission && s.voiture == k.voiture && s.e.modele == k.e.modele && Plat(Moins(De(s.e.pos), De(k.e.pos))) < 3 && !CopieDe(s.r) && registre::ANous(s.r) != 1) return true;
    return false;
}
// Le modele d'un personnage se demande avant. Trois d'avance, pas plus, et un conducteur. Une voiture le charge elle-meme.
inline bool ModelePret(std::uint64_t modele, std::uint32_t t, bool conducteur = false) {
    Memoire& m = M();
    for (Demande& d : m.demandes) if (d.modele == modele) return (Jeu<std::uint64_t>("HAS_MODEL_LOADED", modele) & 0xFF) != 0;
    if (!registre::Peut()) return false;  // demande sans droit, il est refuse, et perdu : douze secondes pour rien, puis une minute sans ces gens-la
    for (Demande& d : m.demandes)
        if (!d.modele && (conducteur || &d != &m.demandes.back())) {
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
// « voitures » dit ici s'il en tient une de ce modele a moins de trois metres de la : preparee pour un ami qui va monter, ou presente. Vide : personne.
#define HNH_MONDE_VOITURE_DE_JOUEUR 1  // hnh_online_vehicules.hpp s'y branche, tout a sa fin
inline bool (*&VoitureDeJoueur())(std::uint64_t modele, const float* ici) {
    static bool (*f)(std::uint64_t, const float*) = nullptr;
    return f;
}
inline constexpr float kMemeM = 3;
inline bool AUnJoueur(const Contexte& c, const HnhMonde& e) {
    for (std::uint32_t n = 1; n <= HNH_VEHICULES; ++n)
        if (const Ref& v = c.vehicule[n]; Quelquun(v) && Vivant(v) && Long(Moins(Ou(v), De(e.pos))) < kMemeM && Modele(v) == e.modele) return true;
    return VoitureDeJoueur() && VoitureDeJoueur()(e.modele, e.pos);
}
// Celle qu'il faut faire naitre maintenant : la plus proche, sauf si elle surgirait sous mes yeux.
inline Copie* Prochaine(const Contexte& c) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    std::vector<std::pair<float, Copie*>> choix;
    // A cent a l'heure, le plus proche est deja derriere : d'abord ceux pres de qui je serai dans un peu plus d'une seconde, et jamais ceux que j'aurai passes.
    const V3 allure = De(c.etat[c.ma_place].vitesse);
    const bool vite = Population() && Plat(allure) > 8;
    const auto rang = [&](const Copie& k) { return vite ? Long(Moins(Plus(De(k.e.pos), Fois(Moins(De(k.e.vitesse), allure), 1.2f)), m.moi)) : k.pres; };
    // Sa voiture est deja nee, et elle part toute seule dans une seconde (kElanMs) : son conducteur passe avant tout le monde.
    const auto attendu = [](const Copie& k) { return Population() && !k.voiture && k.e.dans && k.e.siege == -1; };
    const std::uint32_t echange = EnEchange(t) ? m.echange : 0;
    for (auto& [cle, k] : m.copies) {
        if (!k.voulue || !k.decrite || k.etape != Etape::kVue || k.refus.Attend(t)) continue;
        if (vite && !k.e.dans && rang(k) > (!k.voiture ? kPietonM - 5 : Plat(De(k.e.vitesse)) < 0.5f ? kGareeM : kRouleM - 10)) continue;
        if (!k.voiture && k.e.dans) {
            const Copie* v = SaVoitureIci(k.e);
            if (!v || v->mort || !(v->tole.mure || (v->pres < kOrdreM && v->neeA.Depuis(t, 450)))) {  // pres de moi, il attend a la portiere que le jeu ait fini de la faire naitre
                if (v && !v->mort && attendu(k) && (k.modeleBon || (k.modeleBon = Est("IS_MODEL_A_PED", k.e.modele)))) ModelePret(k.e.modele, t, true);  // et son modele se charge pendant ce temps
                continue;
            }
            choix.emplace_back(k.e.siege == -1 && v->pres < kOrdreM ? -1.0f : k.pres, &k);  // une voiture ne roule pas longtemps sans personne au volant
            continue;
        }
        // Ni vide ni double : on ne remplit pas plus vite que l'ancienne foule ne part, sauf une de temps en temps.
        const int la = k.voiture ? m.ambiantsV + m.montresV : m.ambiantsP + m.montresP, but = k.voiture ? m.butV : m.butP;
        if (la >= but + 12 && !m.creeA.Depuis(t, 400)) continue;
        if (k.voiture && m.pauseVoitures.Attend(t)) continue;
        choix.emplace_back(cle == echange ? -0.5f : rang(k), &k);
    }
    std::sort(choix.begin(), choix.end(), [](const auto& a, const auto& b) { return a.first < b.first; });
    int demandes = 0, vues = 0;
    Copie* bonne = nullptr;
    for (const auto& [d, k] : choix) {
        // Mort avant que je l'aie vu : il naitrait debout. Seulement quand personne ne regarde.
        const bool mort = !k->voiture && (k->e.drapeaux & HNH_W_MORT) != 0;
        const float pres = Population() ? k->pres : d;
        if (mort && (pres < 15 || !m.a[kBoule])) continue;
        if (!k->voiture && demandes < 3) {
            ++demandes;
            if (k->modeleBon || (k->modeleBon = Est("IS_MODEL_A_PED", k->e.modele))) ModelePret(k->e.modele, t);
        }
        if (bonne) { if (demandes >= 3) break; continue; }
        if (mort || (!k->e.dans && pres < 35 && m.a[kBoule] && k->connueA.Recent(t, 2500) && !(echange && CleCopie(k->e) == echange))) {
            const V3 p = De(k->e.pos);
            if (++vues > 4 || Jeu<bool>("IS_SPHERE_VISIBLE", XY(p), p.z, 1.0f)) continue;  // vivant, il attend que je regarde ailleurs : pas plus de 2,5 s
        }
        bonne = k;
    }
    return bonne;
}
inline void AsseoirAuLoin(Contexte& c, Copie& k);
inline void FinirNaissance(Contexte& c) {
    Memoire& m = M();
    Naissance& n = m.naissance;
    const std::uint32_t t = c.temps_ms;
#ifdef HNH_ONLINE_PANTINS
    const bool tenue = n.depuis.Recent(t, 900), seule = tenue && pantins::g.voitureA == n.tenueA;  // sinon le menu en fait naitre une aussi
    if (tenue) {  // une naissance a la fois, avec les personnages des joueurs et leurs voitures ; elles ne m'attendent pas plus
        pantins::g.demande = true;
        pantins::g.demandeA = n.tenueA = t;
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
    if (la > 0 && n.voiture) registre::VoitureNee(faite);
    if (la < 0) Echouer(k, n.voiture, t);
    else if (Vivant(faite) && !Reservee(c, faite) && Modele(faite) == n.modele) {
        m.ratees = 0;
        (n.voiture ? m.rateesVoiture : m.rateesGens) = 0;
        if (k && k->etape == Etape::kVue && k->decrite && k->voulue && k->e.modele == n.modele && k->voiture == n.voiture) {
            const HnhMonde e = k->e;
            const Heure vue = k->vueA, connue = k->connueA;
            const int pertes = k->pertes;
            const circulation::Route route = k->tole.route;  // le virage ou elle nait, deja su
            *k = Copie{};
            k->tole.route = route;
            k->modeleBon = true;
            k->e = e; k->vueA = vue; k->connueA = connue; k->pertes = pertes;
            k->voiture = n.voiture;
            k->bete = e.genre == HNH_G_ANIMAL;
            k->decrite = k->voulue = true;
            k->r = faite;
            k->ici = n.ou;
            k->etape = Etape::kNee;
            k->neeA.Mettre(t);
            k->tole.vecu = 0;
            ++m.nees;
            if (!k->voiture && k->e.dans && Long(Moins(n.ou, m.moi)) >= kOrdreM) AsseoirAuLoin(c, *k);
        } else if (n.voiture) {
            Heure neeA;
            neeA.Mettre(t);
            RendreVoiture(faite, neeA, t, true);
        } else Supprimer(faite, n.modele, t);
    }
    Lacher(n);
#ifdef HNH_ONLINE_PANTINS
    if (Population() && seule) pantins::g.demande = pantins::g.voiture = false;  // la place etait la mienne : 160 ms se perdaient apres chaque naissance
#endif
}
inline void Naitre(Contexte& c) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (Econome() && !m.naissance.epingle && std::none_of(m.demandes.begin(), m.demandes.end(), [](const Demande& d) { return d.modele != 0; }) &&
        std::none_of(m.copies.begin(), m.copies.end(), [t](const auto& i) { return i.second.voulue && i.second.decrite && i.second.etape == Etape::kVue && !i.second.refus.Attend(t); }))
        return;                       // personne a faire naitre
    if (!registre::Peut()) return;    // rien ne nait pendant un passage sans droit : le jeu refuserait
    for (Demande& d : m.demandes)  // demande et jamais servi : rendu
        if (d.modele && d.a.Depuis(t, 12000)) {
            if ((Jeu<std::uint64_t>("HAS_MODEL_LOADED", d.modele) & 0xFF) == 0)  // ce jeu n'y arrive pas : une minute sans eux
                for (auto& [cle, k] : m.copies) if (!k.voiture && k.e.modele == d.modele) k.refus.Attendre(t, 60000);
            RendreModele(d.modele);
            d = Demande{};
        }
    if (m.naissance.epingle) {
        FinirNaissance(c);
        if (m.naissance.epingle || !Population()) return;  // finie : la suivante part a la meme image, toujours une a la fois
    }
    if (registre::Plein() || !circulation::PeutTenir()) return;  // trop de choses refusent de partir : la reserve du jeu est commune, et pleine elle l'arrete
    if (!m.creeA.Depuis(t, 100 + static_cast<std::uint32_t>(100 * (1 - m.montee))) || m.pause.Attend(t)) return;
    if (std::all_of(m.orphelines.begin(), m.orphelines.end(), [](const Naissance& o) { return o.epingle != 0; })) return;  // ce jeu ne finit plus rien
#ifdef HNH_ONLINE_PANTINS
    if (pantins::EnCreation(t) || pantins::VoitureOccupee(t) || pantins::AmiAttend(t)) return;  // les joueurs d'abord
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
        if (AUnJoueur(c, e)) return k->refus.Attendre(t, 500);  // un joueur y monte : la sienne est deja la, ou arrive
        if (!k->tole.genre.su) k->tole.genre = circulation::Reconnaitre(e.modele);
        const float allant = Plat(De(e.vitesse)), pente = allant > 1 ? e.vitesse[2] / allant : 0.0f;
        if (allant > 0.5f || k->tole.genre.vole) {  // elle roule : elle nait la ou sera la vraie a l'image ou le jeu l'aura faite, et n'attend personne
            const circulation::La la = circulation::Avance(e, k->tole.route, circulation::Retard(e, t, true) + kNaitreS);
            ou = {la.x, la.y, la.z + 0.1f};
            cap = la.cap;
        }
        // Rien ne nait contre quelqu'un, ni contre une voiture. Place prise : un peu plus loin sur son axe, et elle est posee a la sienne des qu'elle existe
        // (Guider). Une voiture garee ne glisse pas sous mes yeux : elle attend.
        int prise = PlacePrise(c, ou, cap);
        if (prise && (allant > 0.5f || (prise == 1 && k->pres > 30)))
            for (const float d : {-5.5f, 5.5f, -9.0f, 9.0f, -12.5f}) {
                const V3 p = Plus(ou, {-std::sin(cap * kRad) * d, std::cos(cap * kRad) * d, pente * d});
                if (PlacePrise(c, p, cap)) continue;
                ou = p;
                prise = 0;
                break;
            }
        if (prise) return k->refus.Attendre(t, allant > 0.5f ? 150 : 700);
    } else {
        if (!ModelePret(e.modele, t)) return k->refus.Attendre(t, 250);  // les autres passent en attendant
        if (e.dans) {
            const Copie* v = SaVoitureIci(e);
            if (!v) return;
            cap = v->neeA.Recent(t, circulation::kElanMs) ? Jeu<float>("GET_ENTITY_HEADING", v->r.lo, v->r.hi) / kRad : v->e.cap;  // a peine nee, elle n'est pas tournee
            ou = ALaPortiere(e, Plus(v->ici, Fois(De(v->e.vitesse), 0.2f)), cap);
        } else if (Encombre(c, ou, 3.0f)) {  // un pas de cote, et il finit a pied
            if (Population() && UnPareil(*k)) {  // celui d'ici s'en va d'abord (CouperLaFoule) ; pas en quatre secondes : tant pis, cote a cote
                if (!k->placeA.su) k->placeA.Mettre(t);
                if (k->placeA.Recent(t, 4000)) return k->refus.Attendre(t, 200);
            }
            bool libre = false;
            for (int d = 0; d < 8 && !libre; ++d) {
                const float a = static_cast<float>(d) * 0.7853982f;
                const V3 p = Plus(De(e.pos), {std::cos(a) * 3.2f, std::sin(a) * 3.2f, 0});
                if (!Encombre(c, p, 3.0f)) ou = p, libre = true;
                if (libre && Population()) ou.z += 0.3f;  // le sol n'y est peut-etre pas a la meme hauteur : jamais dedans
            }
            if (!libre && Encombre(c, ou, 1.3f)) return k->refus.Attendre(t, 1500);
        }
    }
    if (Population() && !e.dans && UnInconnu(ou)) return k->refus.Attendre(t, 300);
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
        a[6] = 1;
        // 1 : le jeu ajoute la hauteur du bassin, un metre environ (lu par « corps » : 0x4bed743). La place d'un passant est deja celle de son bassin : il naissait
        // un metre trop haut, et restait debout sur ce qu'il touchait en tombant. Celui qui monte en voiture part du centre de la voiture, lui.
        a[10] = e.dans || !Population() ? 1 : 0;
    }
    Naissance n;
    n.modele = e.modele;
    n.cle = CleCopie(e);
    n.voiture = k->voiture;
    n.ou = ou;
    n.depuis.Mettre(t);
    m.creeA.Mettre(t);
    Ordonner(k->voiture ? "creer une voiture" : k->bete ? "creer un animal" : "creer un passant", t);
    if (shvi::script_function_call(0x48391B87u, k->voiture ? 0xFFFFFF01u : 0x18247u, a, 13, &n.tache, 1) != SHVI_OK || !n.tache ||
        shvi::script_object_pin(n.tache, &n.epingle) != SHVI_OK || !n.epingle) return Echouer(k, k->voiture, t);
    if (!k->voiture) for (Demande& d : m.demandes) if (d.modele == n.modele) { n.tenu = true; d = Demande{}; break; }
    m.naissance = n;
    if (Population() && k->voiture)  // son conducteur doit etre la quand elle partira : son modele se charge des maintenant
        for (auto& [cle, o] : m.copies)
            if (!o.voiture && o.voulue && o.e.dans && o.e.siege == -1 && CleVoiture(o.e) == n.cle && (o.modeleBon || (o.modeleBon = Est("IS_MODEL_A_PED", o.e.modele)))) ModelePret(o.e.modele, t, true);
#ifdef HNH_ONLINE_PANTINS
    pantins::g.demande = true;
    pantins::g.demandeA = m.naissance.tenueA = t;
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
    if (m.a[kMission] && ordres && !k.e.dans && registre::Peut() && !Jeu<bool>("IS_ENTITY_A_MISSION_ENTITY", r.lo, r.hi)) Jeu("SET_ENTITY_AS_MISSION_ENTITY", r.lo, r.hi, true, true);
    Jeu("SET_BLOCKING_OF_NON_TEMPORARY_EVENTS", r.lo, r.hi, true);
    Jeu("SET_PED_KEEP_TASK", r.lo, r.hi, true);
    if (k.bete) {  // un animal garde sa vie et ses chutes : les ecrire fige le jeu. Mes coups sur lui se lisent quand meme
        if (m.a[kSeulJoueur]) { Jeu("SET_ENTITY_ONLY_DAMAGED_BY_PLAYER", r.lo, r.hi, true); k.unique = true; }
        k.plein = k.vraie = std::clamp(Jeu<int>("GET_ENTITY_MAX_HEALTH", r.lo, r.hi, false), 1, 100000);
        k.sante = Jeu<int>("GET_ENTITY_HEALTH", r.lo, r.hi);
        return;
    }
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
    if (la && k.voiture) {
        circulation::Lacher(r, k.tole);
        RendreVoiture(r, k.neeA, t);
    } else if (la) {
        RelireSonVolant(r);
        const bool mort = Jeu<bool>("IS_PED_DEAD_OR_DYING", r.lo, r.hi, true);
        if (k.bete) { if (!mort && BeteEntiere(r, k.pres) && m.a[kFlaner]) Jeu("TASK_WANDER_STANDARD", r.lo, r.hi, Jeu<float>("GET_ENTITY_HEADING", r.lo, r.hi), 0); }
        else if (!mort && k.vraie > 0 && k.pres < kOrdreM && tables::Entier(r, k.pres < kEntierM)) {
            Jeu("SET_PED_MAX_HEALTH", r.lo, r.hi, k.vraie);
            Jeu("SET_ENTITY_HEALTH", r.lo, r.hi, std::max(1, k.vraie * std::max<int>(1, k.e.sante) / 1000), std::uint64_t{0}, std::uint64_t{0}, false, false);
            Jeu("SET_PED_CAN_RAGDOLL", r.lo, r.hi, true);
            if (m.a[kFlaner] && !Quelquun(SaVoiture(r))) Jeu("TASK_WANDER_STANDARD", r.lo, r.hi, Jeu<float>("GET_ENTITY_HEADING", r.lo, r.hi), 0);
        }
        if (m.a[kImpact] && !k.bete) Jeu("SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT", r.lo, r.hi, true);
        if (k.unique) Jeu("SET_ENTITY_ONLY_DAMAGED_BY_PLAYER", r.lo, r.hi, false);
        Jeu("SET_BLOCKING_OF_NON_TEMPORARY_EVENTS", r.lo, r.hi, false);
        Jeu("SET_PED_KEEP_TASK", r.lo, r.hi, false);
        registre::Retirer(Morceau::kMonde, r, k.e.modele, registre::Sorte::kPietonRendu, t);
    }
    if (la) {  // elle redevient une entite de mon jeu comme une autre : a decrire si je deviens le maitre, a couper sinon
        const auto [ou, neuve] = m.suivies.try_emplace(CleDe(k.r));
        Suivie& s = ou->second;
        if (neuve) ++m.neuves;
        s.r = k.r;
        s.voiture = k.voiture;
        s.balai = m.balai + 1;
        s.neeA = k.neeA;
        s.rendue = true;
        Vers(s.e.pos, k.ici);
        if (k.voiture) { s.e.modele = k.e.modele; s.renduA.Mettre(t); }
    }
    k.r = {};
    k.etape = Etape::kVue;
}
// Simplifie, et un joueur vient de prendre sa voiture ; ou le maitre le dit deja a pied, sans doute parce qu'on la lui prend. Rendu au jeu, il la garderait,
// une autre naitrait a cote, et la rue en montrerait deux. Il y reste donc assis, transparent (registre::DeLaRue), jusqu'a ce qu'il soit entier ou qu'elle
// s'en aille. Vrai : c'est fait.
inline bool LaisserAssis(const Copie& k, std::uint32_t t) {
    if (k.voiture || !ModeStable() || registre::PeutSeCacher(k.r)) return false;
    Copie* const v = CopieDe(SaVoiture(k.r));
    if (!v || !v->voiture || !(v->voleeA.Recent(t, 6000) || (!k.e.dans && v->voulue && v->vueA.Recent(t, 1500)))) return false;
    v->lueA.Oter();
    registre::Retirer(Morceau::kMonde, k.r, k.e.modele, registre::Sorte::kPieton, t);
    return true;
}
inline void RetirerDouble(Copie& k, std::uint32_t t);
// Elle n'a plus a etre montree. Un passant, hors de vue : retire. Sous mes yeux : rendu au jeu, il ne disparait pas d'un coup. Une voiture, elle, s'en va
// toujours : laissee la, vide, personne d'autre ne la verrait, et chacun aurait sa rue.
inline void Partir(Copie& k, std::uint32_t t) {
    if (k.etape == Etape::kVue) return;
    if (k.voiture && ModeStable() && vehicules::M().effacer && Vivant(k.r) && !Meme(k.r, M().maVoiture)) {
        circulation::Lacher(k.r, k.tole);
        RetirerDouble(k, t);
        return k.refus.Oter();
    }
    Copie* const v = !k.voiture && k.e.dans ? SaVoitureIci(k.e) : nullptr;
    const bool sansElle = v && v->voulue && v->decrite;  // sa voiture reste : rendu au jeu, il partirait avec
    const bool la = Vivant(k.r);
    if (la && LaisserAssis(k, t)) {}
    else if (k.voiture || !la || (!sansElle && k.pres < kPietonM + 25 && SurEcran(k.r))) Liberer(k, t);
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
    if (i->second.etape != Etape::kVue && Vivant(i->second.r)) circulation::Lacher(i->second.r, i->second.tole);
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
inline void RetenirAnnonce(std::uint32_t de, std::uint64_t a, std::uint32_t t) {
    Memoire& m = M();
    Memoire::Annonce& n = m.annonces[m.annonceN++ % m.annonces.size()];
    n.de = de, n.a = a;
    n.quand.Mettre(t);
}
// Chez l'hote : deux joueurs montent au meme instant, chacun dans sa copie de la meme voiture de la foule, a quelques metres l'une de l'autre. Le noyau
// n'a garde qu'une des deux annonces HV : meme modele, meme coin de rue, une annonce pour deux demandes, c'est la meme voiture. Le second recoit donc le
// numero du premier, et une autre place dedans. Deux annonces, ou aucune : ce sont deux voitures.
inline std::uint32_t MemePrise(const Contexte& c, int joueur, std::uint32_t numero, std::uint64_t modele, const float* pos) {
    const std::uint32_t t = c.temps_ms;
    const auto& connues = vehicules::M().registre;
    const vehicules::V3 la = vehicules::De(pos);
    if (const auto* f = connues.De(numero); f && !f->Ailleurs(modele, la)) return numero;
    const auto dite = [t](int qui) { return std::any_of(M().annonces.begin(), M().annonces.end(), [&](const Memoire::Annonce& n) { return n.quand.Recent(t, 5000) && static_cast<int>(n.de) == qui; }); };
    for (std::uint32_t n = 1; n <= HNH_VEHICULES; ++n) {
        const auto* f = connues.De(n);
        if (!f || f->detruite || !f->accordeA || t - f->accordeA > 3000u || f->Ailleurs(modele, la) || vehicules::Long(vehicules::Moins(f->pos, la)) > kVoleeM) continue;
        if (const int lui = f->Conducteur(); lui != vehicules::kPersonne && lui != joueur && dite(lui) != dite(joueur)) return n;
    }
    return numero;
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
    const bool partie = c.api && c.api->envoyer_evenement && c.api->envoyer_evenement(&e) >= 0;
    if (partie) RetenirAnnonce(e.de, e.a, c.temps_ms);
    return partie;
}
inline void ApprendrePrise(Contexte& c, const HnhEvenement& e) {
    Memoire& m = M();
    if (e.de < HNH_JOUEURS && e.de != c.ma_place) RetenirAnnonce(e.de, e.a, c.temps_ms);
    const std::uint32_t maitre = static_cast<std::uint32_t>(e.a >> 32), numero = static_cast<std::uint32_t>(e.a);
    if (m.role != 2 || e.de >= HNH_JOUEURS || e.de == c.ma_place || !(c.presents >> e.de & 1u) || numero < 1 || numero > 0xFFFF) return;
    if (maitre >= HNH_JOUEURS || maitre != Maitre(c, c.ma_place) || Maitre(c, e.de) != maitre) return;
    const auto i = m.copies.find(maitre << 16 | numero);
    if (i == m.copies.end() || !i->second.voiture || i->second.voleeA.Recent(c.temps_ms, 6000)) return;
    i->second.voleeA.Mettre(c.temps_ms);
    m.accordA.Oter();  // la suite n'attend pas (Accorder)
    // Elle s'arrete ou il l'a prise : la sienne etait a la meme place que la mienne.
    i->second.rejoint = i->second.ici;
    if (const V3 la = De(e.pos); Fini(la) && Long(Moins(la, i->second.ici)) < kVoleeM) i->second.rejoint = la;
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
// Une de mes copies du meme modele est tout pres, ou une vraie si je suis le maitre : le message qui la dit prise est peut-etre encore en route.
inline bool Attendue(std::uint64_t modele, const float* pos) {
    const Memoire& m = M();
    if (m.role == 1 && circulation::Donnees() && std::any_of(m.suivies.begin(), m.suivies.end(), [&](const auto& i) {
            return i.second.voiture && !i.second.epave && i.second.e.modele == modele && Long(Moins(De(i.second.e.pos), De(pos))) < 2 * kVoleeM && Vivant(i.second.r) &&
                   Long(Moins(Ou(i.second.r), De(pos))) < kVoleeM && registre::Assis(i.second.r) == 2;
        })) return true;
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
// Ou est ma copie ; faux : elle n'existe plus. La ou on l'attend, elle existe, et une question suffit : la reponse part de zero a chaque appel
// (src\core\invoker.cpp, Begin). Ailleurs, ou sans reponse, on lui demande si elle existe. Ce que le jeu ecrit pour une disparue n'a pas ete lu.
inline bool Retrouver(const Copie& k, V3& ou) {
    if (!Econome() && !Vivant(k.r)) return false;
    ou = Ou(k.r);
    return !Econome() || (Fini(ou) && Long(ou) > 1 && Long(Moins(ou, k.ici)) < 8) || Vivant(k.r);
}
// Mes coups sur une copie partent au maitre, regroupes : quatre fois par seconde au plus et par passant. `vie` : ce qu'Animer vient d'en lire ; -1 : rien.
inline void Coup(Contexte& c, Copie& k, bool mortIci, int vie) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    const Ref& r = k.r;
    const int sante = mortIci ? 0 : vie >= 0 ? vie : Jeu<int>("GET_ENTITY_HEALTH", r.lo, r.hi), perdue = k.sante - sante;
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
// Ou est le vrai a cette image : sa derniere place, avancee de ce qu'il a marche depuis. Plus decrit depuis un instant (une place perdue dans la liste, un
// paquet en retard), il continue son chemin au lieu de s'arreter au milieu de la rue, puis de courir apres lui-meme.
inline V3 OuIlEst(const Copie& k, std::uint32_t t) {
    const std::uint32_t age = t - k.e.temps_ms;
    const V3 v = De(k.e.vitesse);  // qui court s'arrete d'un coup : avance de la moitie seulement, sa copie le depasserait
    return Plus(De(k.e.pos), Fois(v, static_cast<float>(age < 0x7FFFFFFFu ? std::min(age, k.decrite ? 600u : 2500u) : 0u) * (k.decrite && Plat(v) >= 2.4f ? 0.0005f : 0.001f)));
}
inline bool Marchait(const Copie& k) { return k.bougeA.su && M().bougeA.a - k.bougeA.a < 1500; }  // quand tout s'est arrete chez le maitre (LireLaListe)
inline void Marcher(Copie& k, std::uint32_t t) {
    const Memoire& m = M();
    const HnhMonde& e = k.e;
    const Ref& r = k.r;
    const V3 la = OuIlEst(k, t), v = De(e.vitesse), ecart = Moins(la, k.ici);
    const float allant = Plat(v), plat = Plat(ecart);
    if ((e.drapeaux & HNH_W_AU_SOL) && !k.bete) {  // renverse chez le maitre : ici aussi, tant qu'il ne s'est pas releve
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
    // Le vrai s'est arrete, et sa copie va encore vers un but plus loin : l'ordre part tout de suite. Deja passee a cote de lui, elle s'arrete la.
    const bool freine = !allure && k.geste == Geste::kAller && Plat(Moins(k.but, la)) > 0.6f;
    const bool passee = freine && (k.but.x - k.ici.x) * ecart.x + (k.but.y - k.ici.y) * ecart.y <= 0;
    if (!allure && plat < (k.geste == Geste::kAller && !passee ? 0.45f : 1.0f)) {  // arrive
        if ((e.drapeaux & HNH_W_PEUR) && m.a[kMains] && !k.bete) {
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
    float retard = freine ? 0.0f : plat;
    if (allure) {
        but = Plus(la, Fois(v, std::clamp(allant * 1.3f, 2.0f, 7.0f) / std::max(allant, 0.1f)));
        but.z = la.z;
        retard = (ecart.x * v.x + ecart.y * v.y) / std::max(allant, 0.1f);
    }
    k.forcer = retard > (k.forcer ? 0.6f : k.pres > 25 ? 1.4f : 2.2f);  // de loin, un petit pas de course ne se voit pas
    if (!allure) allure = plat > 6 ? 3 : plat > 2.5f ? 2 : 1;
    else if (k.forcer) allure = std::min(3, allure + (retard > 5 ? 2 : 1));
    const float bouge = Plat(Moins(but, k.but));
    const bool change = k.geste != Geste::kAller || k.allure != allure || bouge > std::max(1.0f, 0.6f * allant);
    if (k.geste != Geste::kAller || k.ordreA.Depuis(t, 1200) || freine || (change && k.ordreA.Depuis(t, 240))) {
        k.geste = Geste::kAller;
        k.allure = allure;
        k.but = but;
        k.ordreA.Mettre(t);
        Jeu("TASK_GO_TO_COORD_ANY_MEANS", r.lo, r.hi, XY(but), but.z, static_cast<float>(allure), std::uint64_t{0}, std::uint64_t{0}, false, 0, -1.0f);
        if (m.a[kElan]) Jeu("SET_PED_DESIRED_MOVE_BLEND_RATIO", r.lo, r.hi, static_cast<float>(allure));
    }
    // Tous ceux qui recoivent des ordres, meme loin : sans cela, celui qui repart une demi-seconde apres le vrai reste un metre derriere jusqu'a son arret.
    if (m.a[kCadence]) Jeu("SET_PED_MOVE_RATE_OVERRIDE", r.lo, r.hi, std::clamp(1.0f + 0.25f * retard, 0.8f, Population() ? 1.15f : 1.25f));  // au-dessus de 1,15, le jeu ignore tout (VI:MP)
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
    if (!k.assisA.Depuis(t, 1000) || k.sortA.Recent(t, 900) || !v->tole.mure) return;  // ne a la portiere pendant que le jeu la finit : il attend
    k.assisA.Mettre(t);
    if (!Vivant(v->r) || Jeu<bool>("IS_ENTITY_DEAD", v->r.lo, v->r.hi) || k.e.siege < -1 || k.e.siege >= v->places || Quelquun(SurSiege(v->r, k.e.siege))) return;
    Ordonner("asseoir un passant", t);
    Jeu("SET_PED_INTO_VEHICLE", r.lo, r.hi, v->r.lo, v->r.hi, static_cast<int>(k.e.siege));
    k.geste = Geste::kRien;
    v->assiseA.Mettre(t);
    if (k.e.siege == -1) v->occupee = true;
}
// Ne a plus de 80 m : assis a l'image meme ou il arrive, si la memoire du jeu le dit entier. Simplifie, il ne peut plus recevoir cet ordre : il est rendu,
// et plus personne ne nait au loin pendant quinze secondes, puis une minute, puis dix.
inline void AsseoirAuLoin(Contexte& c, Copie& k) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    Copie* const v = SaVoitureIci(k.e);
    const bool place = v && v->tole.mure && Vivant(v->r) && !Jeu<bool>("IS_ENTITY_DEAD", v->r.lo, v->r.hi) && k.e.siege >= -1 && k.e.siege < v->places && !Quelquun(SurSiege(v->r, k.e.siege));
    const bool entier = circulation::Complet(k.r);
    k.pres = Long(Moins(k.ici, m.moi));
    if (!place || !entier) {
        if (!entier) ++m.loinRatees, m.auLoinA.Attendre(t, m.loinRatees == 1 ? 15000 : m.loinRatees == 2 ? 60000 : 600000);
        ++m.compte.loinRatees;
        Partir(k, t);
        k.refus.Attendre(t, 15000);
        return;
    }
    Preparer(k);
    k.etape = Etape::kLa;
    k.assisA.Mettre(t);
    Ordonner("asseoir au loin", t);
    Jeu("SET_PED_INTO_VEHICLE", k.r.lo, k.r.hi, v->r.lo, v->r.hi, static_cast<int>(k.e.siege));
    v->assiseA.Mettre(t);
    if (k.e.siege == -1) v->occupee = true;
    m.loinRatees = 0;
    ++m.compte.loin;
}
inline void Animer(Contexte& c, Copie& k) {
    const std::uint32_t t = c.temps_ms;
    const Ref& r = k.r;
    // Vu dans sa voiture il y a moins d'une demi-seconde : il est ou elle est. Pas dans celle ou je suis : Guider ne la suit plus.
    const Copie* const v = Econome() && k.e.dans && k.etape == Etape::kLa && k.surA.Recent(t, 500) && Quelquun(k.sur) ? SaVoitureIci(k.e) : nullptr;
    const bool assis = v && Meme(k.sur, v->r) && !Meme(k.sur, M().maVoiture);
    if (assis) k.ici = v->ici;
    else {
        V3 p;
        if (!Retrouver(k, p)) return Tomber(k, t);
        if (Fini(p)) k.ici = p;
    }
    k.pres = Long(Moins(k.ici, M().moi));
    k.entier = k.bete ? BeteEntiere(r, k.pres) : tables::Entier(r, k.pres < kEntierM);
    if (k.bete && !k.entier && k.pres < kBeteM && k.neeA.Depuis(t, 3000)) { k.refus.Attendre(t, 600000); return Partir(k, t); }  // sans ordre possible, il resterait fige
    if (!k.prete && k.entier && M().a[kAnimal] && k.neeA.Depuis(t, 96) && !(k.bete && k.etape == Etape::kLa) &&
        Jeu<bool>("GET_IS_ANIMAL", r.lo, r.hi) != k.bete) {  // jamais la vie d'un animal ; et un homme ne se montre pas comme une bete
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
    // Vivant il y a moins d'une demi-seconde, et sa vie n'a pas bouge depuis : il n'est pas mort, une question suffit. Au moindre doute, tout se redemande ;
    // et d'abord, assis, s'il existe encore : disparu, il passerait pour tue par moi.
    const bool connu = Econome() && (k.prete || k.bete) && !k.mort && !(k.e.drapeaux & HNH_W_MORT) && k.vivantA.Recent(t, 500);
    const int vie = connu ? Jeu<int>("GET_ENTITY_HEALTH", r.lo, r.hi) : -1;
    const bool pareil = vie > 0 && vie == k.sante;
    if (assis && !pareil && !Vivant(r)) return Tomber(k, t);
    const bool mortIci = !pareil && Jeu<bool>("IS_PED_DEAD_OR_DYING", r.lo, r.hi, true), ordres = k.entier && k.pres < kOrdreM;
    if (!pareil && !mortIci) k.vivantA.Mettre(t);
    if (!k.prete && !k.bete && ordres && !mortIci) Preparer(k);  // il etait trop loin, ou simplifie, quand il est ne
    if (!k.mort) Coup(c, k, mortIci, vie);
    if (k.e.drapeaux & HNH_W_MORT) {
        if (!mortIci && ordres && k.mortA.Depuis(t, 1500)) {
            k.mortA.Mettre(t);
            Ordonner(k.bete ? "mort d'un animal" : "mort d'un passant", t);
            if (k.unique) { k.unique = false; Jeu("SET_ENTITY_ONLY_DAMAGED_BY_PLAYER", r.lo, r.hi, false); }
            if (!k.bete) Jeu("SET_ENTITY_HEALTH", r.lo, r.hi, 0, std::uint64_t{0}, std::uint64_t{0}, false, false);
            else if (M().s[kDegats]) Jeu("APPLY_DAMAGE_TO_PED", r.lo, r.hi, 100000, 0, std::uint64_t{0}, std::uint64_t{0}, true, 0xA2719263u);
            else Rester(k, t);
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
    // Sa voiture : redemandee deux fois par seconde quand rien ne change, a chaque passage sinon.
    if (!Econome() || !k.surA.Recent(t, 500) || (k.e.dans ? !assis : Quelquun(k.sur) || k.assisA.Recent(t, 1000))) k.sur = SaVoiture(r), k.surA.Mettre(t);
    const Ref sur = k.sur;
    if (k.e.dans) return Asseoir(c, k, sur);
    k.sansVoitureA.Oter();
    if (Quelquun(sur)) return Descendre(k, t);
    if (k.sortA.Recent(t, 900)) return;  // il finit de descendre
    if (M().fige && !k.bete && Marchait(k)) {
        k.loinA.Oter();
        if (k.geste == Geste::kFlaner || !M().a[kFlaner]) return;
        k.geste = Geste::kFlaner;
        k.ordreA.Mettre(t);
        Jeu("TASK_WANDER_STANDARD", r.lo, r.hi, Jeu<float>("GET_ENTITY_HEADING", r.lo, r.hi), 0);
        return;
    }
    const V3 d = Moins(OuIlEst(k, t), k.ici);
    if (Plat(d) > kPerduM || std::fabs(d.z) > 3.5f) {  // perdu : il court ; s'il n'y arrive pas, il est refait a sa place
        if (!k.loinA.su) k.loinA.Mettre(t);
        if (k.loinA.Depuis(t, 1500) && (k.loinA.Depuis(t, 7000) || Plat(d) > 25 || !SurEcran(r))) return Partir(k, t);
    } else k.loinA.Oter();
    if (!Viser(c, k)) Marcher(k, t);  // hnh_online_bagarres.hpp : l'arme en main, vers celui qu'il vise
}
// Chacun est revu huit fois par seconde environ, quelques-uns a chaque image.
inline void AnimerLaFoule(Contexte& c, float dt) {
    Memoire& m = M();
    std::array<Copie*, 128> la;
    std::size_t n = 0;
    for (auto& [cle, k] : m.copies) if (!k.voiture && k.etape != Etape::kVue && n < la.size()) la[n++] = &k;
    if (!n) return;
    m.resteAnimer = std::min(m.resteAnimer + static_cast<float>(n) * dt / 0.120f, static_cast<float>(n));
    for (std::size_t i = 0, faits = 0; i < n && faits < 4; ++i)
        if (std::exchange(la[i]->presse, false)) { Animer(c, *la[i]); ++faits; m.resteAnimer -= 1; }
    for (; m.resteAnimer >= 1; m.resteAnimer -= 1) {
        if (m.aAnimer >= n) m.aAnimer = 0;
        Animer(c, *la[m.aAnimer++]);
    }
}

// Ce que je viens de faire a la copie d'une voiture part a son maitre, et a lui seul : c'est lui qui fait foi.
inline void DireDegat(Contexte& c, const Copie& k, degats::Message& d) {
    d.cible = degats::Cible{true, k.e.numero, k.e.maitre};
    const bool heurt = k.heurtA.Recent(c.temps_ms, 600);  // garee, elle ne bouge que si je l'ai poussee ; une balle, elle, ne pousse rien
    if (d.genre == degats::Genre::kChoc && !k.tole.genre.vole && (heurt || !(k.e.drapeaux & HNH_W_MOTEUR))) circulation::AvecElan(d, heurt ? k.heurt : Vitesse(k.r));
    HnhEvenement e = degats::Ecrire(d, k.e.maitre);
    e.de = c.ma_place;
    if (c.api && c.api->envoyer_evenement) c.api->envoyer_evenement(&e);
}

// ================================================================== tenir une copie la ou est la vraie, a chaque image, de pres comme de loin
// Rien de nous ne change sa vitesse d'un coup : ma voiture, ou ce que j'ai fait sauter, l'a percutee. Le choc se joue d'abord, un court instant ; la vraie
// recoit la meme vitesse, et sa copie la rejoint. Tout pres de moi seulement, et pas deux fois de suite : rien ne la retient loin de la vraie. Garee, elle ne
// part jamais d'elle-meme : aussi loin que mes coups sont lus. Reposee avant cette lecture, le maitre apprendrait le coup sans l'elan.
inline bool Heurtee(Copie& k, float dt, std::uint32_t t) {
    if (k.heurtA.Recent(t, 300) || (k.heurtA.Recent(t, 700) && circulation::Percutee(k.tole, k.pres, t))) return true;
    const bool garee = k.tenue.garee;
    if (k.pres > (garee ? circulation::kFrappeM : kChocM) || (!garee && !k.lanceeA.Recent(t, 400)) || k.heurtA.Recent(t, 1500)) return false;
    const V3 reelle = Vitesse(k.r);
    if (!Fini(reelle) || Long(reelle) > 150 || Plat(Moins(reelle, garee ? V3{} : k.lancee)) <= 2.5f + 45.0f * dt) return false;
    k.heurt = reelle;
    k.heurtA.Mettre(t);
    return true;
}
// A peine nee, ou juste apres avoir recu quelqu'un : a sa place, mais ni lancee ni tournee (circulation::kElanMs). Si la vraie est sur moi, elle attend.
inline void PoserSeule(Copie& k, const fidele::Cible& but, float large, std::uint32_t t) {
    using V = fidele::detail::V;
    const V ici = fidele::detail::Place(k.r), la{but.pos[0], but.pos[1], but.pos[2]}, moi{M().moi.x, M().moi.y, M().moi.z};
    if (!fidele::detail::Fini(ici) || !fidele::detail::Fini(la)) return;
    fidele::Fait f;
    f.ecart = fidele::detail::Long(fidele::detail::Moins(la, ici));
    f.posee = fidele::Permise() && f.ecart > 0.05f && !fidele::SurMoi(la, {but.quat[0], but.quat[1], but.quat[2], but.quat[3]}, moi, large);
    k.tenue.but = la;
    k.tenue.laissee = f.posee ? fidele::Poser(k.r, ici, la, t, k.pres < fidele::kEntiersM, true, &f.refusee) : ici;
    f.posee = f.posee && !f.refusee;
    f.reste = fidele::detail::Long(fidele::detail::Moins(la, k.tenue.laissee)), f.hauteur = std::fabs(la.z - k.tenue.laissee.z);
    k.tenue.dernier = f;
}
inline void Guider(Contexte& c, Copie& k, float dt) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    const Ref& r = k.r;
    const HnhMonde& e = k.e;
    if (!m.arrete) k.tole.vecu = std::min(k.tole.vecu + static_cast<std::uint32_t>(dt * 1000.0f), 60000u);  // le temps qu'elle a vraiment vecu : un jeu arrete ne la finit pas
    if (k.etape == Etape::kNee) {
        if (!k.neeA.Depuis(t, 96)) return;
        if (!Vivant(r)) return Tomber(k, t);
        k.places = Places(r);
        k.ici = Ou(r);
        k.etape = Etape::kLa;
        k.tole.genre = circulation::Reconnaitre(e.modele);
        if (m.a[kMoteur] && (e.drapeaux & HNH_W_MOTEUR)) { k.moteur = true; Jeu("SET_VEHICLE_ENGINE_ON", r.lo, r.hi, true, true, false); }
        Ordonner("tenir une voiture", t);  // une fois : le temoin n'a que 64 lignes
        return;
    }
    if (Meme(m.maVoiture, r)) return;  // j'y suis assis : a la physique, et a hnh_online_vehicules.hpp
    k.pres = Long(Moins(k.ici, m.moi));
    const bool epave = (e.drapeaux & HNH_W_EPAVE) != 0, volee = !epave && k.voleeA.Recent(t, 6000);
    // Garee, et a sa place : regardee quatre fois par seconde.
    if (k.tenue.garee && !volee && Long(De(e.vitesse)) < 0.15f && t - k.tenue.quand < 250u && !k.lueA.Depuis(t, 500) && !circulation::Attend(k.tole, e, k.pres, t)) return;
    // Loin, une image sur deux, puis sur trois : a quinze metres par seconde, quarante centimetres a 90 m, soixante-dix a 140. Chaque pose demande d'abord au
    // jeu qui est assis dedans (tables::SePose), et c'est ce qui coute.
    if (k.pres > kTiedeM && circulation::Menager() && k.tenue.quand && !k.tenue.garee && !volee && t - k.tenue.quand < (k.pres > kTiedeM + 50 ? 45u : 30u)) return;
    if (!Vivant(r)) return Tomber(k, t);
    if (k.lueA.Depuis(t, 500)) {
        k.lueA.Mettre(t);
        k.detruite = Jeu<bool>("IS_ENTITY_DEAD", r.lo, r.hi);
        const Ref volant = SurSiege(r, -1);
        const Copie* lui = CopieDe(volant);
        if (Quelquun(volant)) m.lointains.Apprendre(volant, k.pres);
        // Quelqu'un que ce morceau ne connait plus, un conducteur rendu au jeu : il reste au volant, personne d'autre n'y nait (mort), et elle est tenue avec
        // lui. Un joueur : elle est a lui.
        const bool autre = Quelquun(volant) && !lui && !registre::DeLaRue(volant);
        k.occupee = lui || autre;
        k.auJoueur = autre && Reservee(c, volant) && !registre::Connait(volant);
        k.mort = k.detruite || autre;
        if (!k.moteur && m.a[kMoteur] && (e.drapeaux & HNH_W_MOTEUR)) { k.moteur = true; Jeu("SET_VEHICLE_ENGINE_ON", r.lo, r.hi, true, true, false); }
    }
    if (!volee) {  // tout ce qu'elle porte, et ce que je viens de lui faire
        circulation::Scene s;
        s.moi = c.moi, s.maVoiture = m.maVoiture, s.pres = k.pres, s.t = t, s.age = k.tole.vecu;
        s.conduite = k.occupee, s.nuit = m.nuit, s.mort = k.detruite, s.ordres = &m.ordres, s.compte = &m.compte;
        degats::Message d;
        const circulation::Suite suite = circulation::Habiller(r, k.tole, e, s, d);
        if (suite == circulation::Suite::kRefaire) return Partir(k, t);
        if (suite == circulation::Suite::kDire && k.decrite) DireDegat(c, k, d);
    }
    // Detruite ici, pas chez le maitre : elle est refaite (Habiller). La sienne a saute : la mienne retombe d'abord, puis va ou est tombee la vraie.
    if (k.auJoueur || (k.detruite && !epave) || (epave && k.tole.exploseeA && t - k.tole.exploseeA < 3000u)) return;
    if (!volee && Heurtee(k, dt, t)) {
        if (const V3 p = Ou(r); Fini(p)) k.ici = p;
        return k.lanceeA.Oter();
    }
    const float allant = Long(De(e.vitesse)), large = Quelquun(m.maVoiture) ? 2.0f : 0.6f;
    const bool vole = !volee && !epave && circulation::EnVol(k.tole, e);
    fidele::Cible but = circulation::LaVraie(e, k.tole.route, t, k.decrite, vole || (k.tole.genre.bateau && allant > 0.5f));
    if (volee) Vers(but.pos, k.rejoint), Vers(but.vitesse, {});
    if ((!vole && k.tole.vecu < circulation::kElanMs) || k.assiseA.Recent(t, 400)) {
        PoserSeule(k, but, large, t);
        k.lanceeA.Oter();
    } else {
        const float moi[3] = {m.moi.x, m.moi.y, m.moi.z};
        fidele::Tenir(r, k.tenue, but, moi, t, false, large);
        if (k.pres <= kChocM) k.lancee = k.tenue.garee ? V3{} : Vitesse(r), k.lanceeA.Mettre(t);
    }
    if (const V3 p{k.tenue.laissee.x, k.tenue.laissee.y, k.tenue.laissee.z}; Fini(p)) k.ici = p;
    // Quelqu'un a bord n'a plus sa « place d'avant » : la poser arreterait le jeu, et de si loin sa vitesse ne la mene nulle part. Dix metres de retard pendant
    // une seconde (trois au loin, ou personne ne la verra partir) : elle est rendue au jeu avec lui, et une autre nait a sa place, sans lui passe
    // Lointains::jusqua. Sans refus, cela n'arrive que si les poses sont coupees (HNH_COPIE_POSEE=0).
    const bool refusee = k.tenue.dernier.refusee;
    if (refusee) m.lointains.Refuser(k.pres);
    if (volee || k.tenue.dernier.reste < (!refusee ? 15.0f : k.pres > kEntierM ? 3.0f : 10.0f)) return k.loinA.Oter();
    if (!k.loinA.su) k.loinA.Mettre(t);
    if (k.loinA.Depuis(t, refusee ? 1000 : 5000)) Partir(k, t);
}
// Ce que ce jeu retire a ceux qu'il simplifie : demande aux passants d'ici, en lisant sa memoire seulement, tant qu'on ne sait pas. Si c'est leur « place
// d'avant », chacun quitte sa voiture avant d'etre simplifie, et elle continue sans lui ; il y revient un peu plus pres (Choisir).
inline void Eloigner(const Contexte& c) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    circulation::Lointains& l = m.lointains;
    if (!l.su && !l.perdu && m.sondeA.Depuis(t, 500)) {
        m.sondeA.Mettre(t);
        int reste = 12;
        for (const auto& [cle, s] : m.suivies) {
            if (s.voiture || s.jamais || s.animal || !s.lue || Long(Moins(De(s.e.pos), m.moi)) < kEntierM) continue;
            if (reste-- <= 0) break;
            l.Apprendre(s.r, Long(Moins(De(s.e.pos), m.moi)));
        }
    }
    if (!l.perdu) return;
    for (auto& [cle, k] : m.copies) {
        if (k.voiture || k.etape == Etape::kVue || !k.e.dans) continue;
        const Copie* const v = SaVoitureIci(k.e);
        if (!v || !v->voulue || !v->decrite || v->pres <= l.jusqua || !tables::Entier(k.r, k.pres < kEntierM)) continue;
        Partir(k, t);
        k.refus.Attendre(t, 500);
    }
}
// Une voiture qui n'existe qu'ici n'arrete rien de ce que tout le monde voit : les copies la traversent. L'ordre ne vaut qu'une image.
inline void Traverser(const Contexte& c) {
    const Memoire& m = M();
    if (!circulation::Traversent() || !circulation::F().paire) return;
    int reste = kPairesMax;
    for (const auto& [cle, s] : m.suivies) {
        const V3 la = De(s.e.pos);
        if (!s.voiture || !s.lue || s.mission || s.jamais || s.epave || Long(Moins(la, m.moi)) > kTraverseM + kContreM) continue;
        bool sure = false;
        for (const auto& [numero, k] : m.copies) {
            if (!k.voiture || k.etape != Etape::kLa || k.detruite || k.pres > kTraverseM || Meme(k.r, m.maVoiture) || Long(Moins(k.ici, la)) > kContreM) continue;
            if (!sure && (Meme(s.r, m.maVoiture) || Reservee(c, s.r) || !Vivant(s.r) || Jeu<bool>("IS_ENTITY_DEAD", s.r.lo, s.r.hi))) break;
            sure = true;
            if (k.tenue.quand != c.temps_ms && !Vivant(k.r)) continue;  // pas tenue a cette image (garee) : elle a pu disparaitre depuis
            Jeu("SET_ENTITY_NO_COLLISION_ENTITY", k.r.lo, k.r.hi, s.r.lo, s.r.hi, true);
            if (--reste <= 0) return;
        }
    }
}
// Ce que montre cet ecran, cinq fois par seconde : le bilan de fin de partie en depend (circulation::Compter). Rien n'est demande au jeu.
inline void Peser(const Contexte& c) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (!m.peseeA.Depuis(t, 200)) return;
    m.peseeA.Mettre(t);
    circulation::Pesee& p = m.compte.vu;
    circulation::Lointains& l = m.lointains;
    l.jusqua = std::min(circulation::kAssisM, l.jusqua + 0.2f);  // un refus de pres ne prive pas la rue de ses conducteurs pour toute la partie
    p.refus += std::exchange(l.refus, 0u), p.refusM = std::min(p.refusM, std::exchange(l.refusM, 1e9f)), p.auLoin = l.perdu ? 2 : l.su;
    struct Ici { std::uint64_t modele; V3 ou; int sorte; };  // 0 : a un joueur ; 1 : une copie ; 2 : a moi seul
    static std::vector<Ici> la;
    la.clear();
    for (std::uint32_t n = 1; n <= HNH_VEHICULES; ++n)
        if (const auto* f = Quelquun(c.vehicule[n]) ? vehicules::M().registre.De(n) : nullptr; f && f->modele) la.push_back({f->modele, {f->pos.x, f->pos.y, f->pos.z}, 0});
    unsigned manquantes = 0, trop = 0, doubles = 0, seules = 0;
    if (m.role == 1) for (const Suivie* s : m.rang) p.attendus += s->voiture, p.montres += s->voiture;
    for (const auto& [cle, s] : m.suivies) {
        if (!s.voiture || !s.lue || s.mission || s.jamais || Long(Moins(De(s.e.pos), m.moi)) > (m.role == 1 ? kRouleM : kGareeM) || Reservee(c, s.r)) continue;
        trop += m.role == 2;
        la.push_back({s.e.modele, De(s.e.pos), 2});
    }
    for (auto& [cle, k] : m.copies) {
        if (!k.voiture) continue;
        const float allant = Plat(De(k.e.vitesse));
        const bool garee = !(k.e.drapeaux & HNH_W_MOTEUR) && allant < 0.5f, montree = k.etape != Etape::kVue;
        const bool attendue = k.decrite && !k.cacheeA.Recent(t, 1500) && Long(Moins(De(k.e.pos), m.moi)) <= (garee ? kGareeM : kRouleM);
        if (!attendue) k.attendueA.Oter(); else if (!k.attendueA.su) k.attendueA.Mettre(t);
        p.attendus += attendue, p.montres += attendue && montree;
        manquantes += attendue && !montree && k.attendueA.Depuis(t, 3000);
        if (!montree) continue;
        la.push_back({k.e.modele, k.ici, 1});
        if (k.etape != Etape::kLa || k.detruite || k.auJoueur || k.voleeA.Recent(t, 6000) || Meme(k.r, m.maVoiture)) continue;
        const fidele::Fait& f = k.tenue.dernier;
        ++p.copies, p.ecart += f.reste;
        p.pire = std::max(p.pire, f.reste), p.hauteur = std::max(p.hauteur, f.hauteur);
        seules += allant > 1 && k.pres < 60 && !k.occupee && k.tole.vecu > 4000;
    }
    for (std::size_t i = 0; i < la.size(); ++i)  // la meme, deux fois au meme endroit. Deux copies, ou deux d'ici, sont deux voitures : elles se croisent
        for (std::size_t j = i + 1; j < la.size(); ++j)
            doubles += la[i].modele == la[j].modele && la[i].sorte != la[j].sorte && Long(Moins(la[i].ou, la[j].ou)) < 4;
    ++p.fois;
    p.manquantes = std::max(p.manquantes, manquantes), p.trop = std::max(p.trop, trop), p.doubles = std::max(p.doubles, doubles), p.sansConducteur = std::max(p.sansConducteur, seules);
}

// ================================================================== couper ma propre foule, petit a petit
// A chaque image : ne plus les appeler rend tout au jeu. Les voitures, de un a zero en quatre secondes. Les passants, a mesure que les communs sont la.
inline void Densites(bool voitures, std::uint32_t depuis) {
    const auto reste = [depuis](std::uint32_t debut) { return depuis < debut ? 1.0f : std::max(0.0f, 1.0f - static_cast<float>(depuis - debut) / 4000.0f); };
    const float p = M().densite, v = reste(kVoituresMs);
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
    if (s.voiture && m.a[kDerniere]) if (const Ref d = Jeu<Ref>("GET_PLAYERS_LAST_VEHICLE"); Quelquun(d) && Vivant(d) && pres(Ou(d), 4)) return true;  // celle ou je suis venu
    for (const Ref& q : c.pantin) if (Vivant(q) && pres(Ou(q), 4)) return true;
    for (const Ref& v : c.vehicule) if (Quelquun(v) && Vivant(v) && pres(Ou(v), 4)) return true;
    for (const auto* liste : {&m.laissees, &m.retenues}) for (const auto& l : *liste) if (Vivant(l.r) && pres(Ou(l.r), 4)) return true;
    // Leur place du moment, pas la derniere lue : le script peut etre reste muet presque une seconde, et elles ont marche ou roule.
    for (const auto& [cle, k] : m.copies) if (k.etape != Etape::kVue && pres(k.ici, k.voiture ? 40.0f : 10.0f) && Vivant(k.r) && pres(Ou(k.r), k.voiture ? 2.5f : 1.2f)) return true;
    for (const auto& [cle, o] : m.suivies) {
        if (&o == &s || (!o.jamais && o.lue && !pres(De(o.e.pos), 14))) continue;  // un animal, un bateau, un nouveau venu : leur place se demande
        if (!Vivant(o.r) || !pres(Ou(o.r), 4)) continue;
        if (o.mission || (o.jamais && !o.animal) || Jeu<bool>("IS_ENTITY_A_MISSION_ENTITY", o.r.lo, o.r.hi) || registre::ANous(o.r) == 1) return true;
    }
    // Ce qui est ne depuis ma derniere liste (deux secondes) : une mission, un autre morceau du menu. Dans le doute, plus tard.
    static std::array<Ref, 384> la;
    if (!tables::PeutLister(static_cast<int>(la.size()))) return true;
    for (const auto sorte : {SHVI_ENTITY_PED, SHVI_ENTITY_VEHICLE}) {
        if (sorte == SHVI_ENTITY_VEHICLE && !s.voiture) break;
        const int n = shvi::world_get_all(sorte, la.data(), static_cast<int>(la.size()));
        for (int k = 0; k < std::min(n, static_cast<int>(la.size())); ++k)
            if (const Ref& r = la[static_cast<std::size_t>(k)]; Quelquun(r) && !m.suivies.count(CleDe(r)) && Vivant(r) && pres(Ou(r), 4)) return true;
    }
    return false;
}
inline bool Couper(const Contexte& c, Suivie& s) {  // vrai : l'ordre est parti
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    const Ref& r = s.r;
    if (!registre::Peut()) return false;
    // Trop jeune : redemandee le jour de ses trois secondes et demie, pas une seconde et demie plus tard.
    if (Population() && s.voiture && !s.neeA.Depuis(t, kJeuneMs)) return s.pasAvant.Attendre(t, kJeuneMs - (t - s.neeA.a)), false;
    s.pasAvant.Attendre(t, 1500);
    if (!Vivant(r) || Reservee(c, r) || (s.mission = Jeu<bool>("IS_ENTITY_A_MISSION_ENTITY", r.lo, r.hi))) return false;
    if (registre::ANous(r) == 1) return s.pasAvant.Attendre(t, 5000), false;  // le menu l'a fait naitre et le tient encore : a celui qui l'a fait de la retirer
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
// Passe ce delai, il n'y a plus qu'une foule : un des miens que personne d'autre ne voit s'en va, meme si une copie manque encore.
inline constexpr std::uint32_t kSeuleMs = 15000;
// Combien de mes passants restent autour de moi : autant qu'il manque encore de communs. Personne ne s'en va avant que quelqu'un ne le remplace.
inline int Garder(const Memoire& m, std::uint32_t t) {
    if (m.butP <= 0) return m.roleA.Depuis(t, 5000) ? 0 : m.ambiantsP;  // personne pres de moi chez le maitre : quand c'est sur
    if (Population() && m.roleA.Depuis(t, kSeuleMs)) return 0;
    return static_cast<int>(std::ceil(static_cast<float>(m.locauxP) * std::clamp(1.0f - static_cast<float>(m.montresP) / static_cast<float>(m.butP), 0.0f, 1.0f)));
}
inline void CouperLaFoule(const Contexte& c, bool voitures) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (m.triA.Depuis(t, 250)) {
        m.triA.Mettre(t);
        m.aCouper.clear();
        m.ambiantsP = m.ambiantsV = 0;
        for (const auto& [cle, s] : m.suivies) {
            if (!s.lue || s.jamais || s.mission || s.animal || (!s.voiture && Quelquun(s.sur)) || (s.voiture && !voitures) || Reservee(c, s.r)) continue;
            const float d = Long(Moins(De(s.e.pos), m.moi));
            if (d < (s.voiture ? kGareeM : kPietonM)) ++(s.voiture ? m.ambiantsV : m.ambiantsP);
            if (d < (s.voiture ? 260.0f : 170.0f) && !s.pasAvant.Attend(t)) m.aCouper.emplace_back(Population() && QuiAttendSaPlace(s) ? d - 1000 : d, cle);  // ceux-la d'abord
        }
        std::sort(m.aCouper.begin(), m.aCouper.end());
        if (!m.roleA.Depuis(t, 2500)) m.locauxP = std::max(m.locauxP, m.ambiantsP);
    }
    // Ce jeu en refait sans fin, malgre tout : chaque coupe en fait naitre une autre. Le PC de l'ami y passait une image sur trois ; quatre fois moins souvent.
    const std::uint32_t pas = m.source.malgre >= kSansFin ? 400 : 80;
    if (!m.coupeA.Depuis(t, pas + static_cast<std::uint32_t>(320 * (1 - m.montee)))) return;
    for (int essais = 0; essais < 4 && !m.aCouper.empty(); ++essais) {
        const auto [rang, cle] = m.aCouper.front();
        const float d = rang < 0 ? rang + 1000 : rang;
        m.aCouper.erase(m.aCouper.begin());
        const auto i = m.suivies.find(cle);
        if (i == m.suivies.end() || !Vivant(i->second.r)) continue;
        Suivie& s = i->second;
        // Pres de moi, on n'enleve que ce que les copies ont deja remplace.
        const bool seule = Population() && m.roleA.Depuis(t, kSeuleMs);
        const int trop = !s.voiture ? m.ambiantsP - Garder(m, t) : seule ? m.ambiantsV : m.ambiantsV + m.montresV - m.butV;
        const bool pres = d < (s.voiture ? kGareeM : kPietonM);
        if (s.doublon) continue;  // Accorder s'en occupe, avec ses propres delais
        // Un commun attend sa place. S'ils sont pareils, l'echange se fait meme sous mes yeux, un a la fois, et seulement quand l'autre est pret a naitre.
        // Tant que ce jeu refuse de creer, on ne vide rien d'avance : la rue resterait vide.
        Copie* const attend = Population() && !m.ratees ? QuiAttendSaPlace(s) : nullptr;
        const bool vu = SurEcran(s.r);
        const int avance = Population() && !m.ratees && !vu ? (s.voiture ? m.butV : m.locauxP) / 4 : 0;  // derriere moi, un quart part avant d'etre remplace
        if (pres && trop <= -avance && !attend) { s.pasAvant.Attendre(t, 500); continue; }
        const bool assezLoin = s.voiture ? (d > 35 && m.roleA.Depuis(t, 3000)) || (d > 18 && m.roleA.Depuis(t, 12000))
                                         : pres ? (d > 35 && m.roleA.Depuis(t, 2500)) || (d > 15 && m.roleA.Depuis(t, 6000)) : m.roleA.Depuis(t, 8000);
        const bool pareil = attend && attend->e.modele == s.e.modele;
        if (attend && (vu || trop <= -avance) && EnEchange(t)) { s.pasAvant.Attendre(t, 100); continue; }
        if (vu && pareil && !attend->voiture && !ModelePret(attend->e.modele, t)) { s.pasAvant.Attendre(t, 100); continue; }
        if (vu && !assezLoin && !pareil) { s.pasAvant.Attendre(t, 700); continue; }  // plus tard : jamais sous mes yeux
        if (!Couper(c, s)) continue;
        if (attend && attend->refus.d <= 2000) attend->refus.Oter();
        if (attend && (pareil || !EnEchange(t))) m.echange = CleCopie(attend->e), m.echangeA.Mettre(t);
        if (pres) --(s.voiture ? m.ambiantsV : m.ambiantsP);
        return;
    }
}

// ================================================================== les voitures que des joueurs prennent
// Quelqu'un que le jeu a simplifie y est encore assis : elle ne se laissait ni poser, ni effacer. Rendue au jeu avec lui, seul ce PC la voit, et la vraie nait
// ailleurs, ou au meme endroit : elle est coupee des que plus personne ne la partage. Toujours loin de moi, donc meme sous mes yeux.
inline void CouperLesPerdues(const Contexte& c) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    std::erase_if(m.perdues, [&](const Memoire::Perdue& p) { return p.a.Depuis(t, 300000) || !Vivant(p.r) || Meme(p.r, m.maVoiture); });
    for (Memoire::Perdue& p : m.perdues) {
        if (p.pasAvant.Attend(t) || Reservee(c, p.r)) continue;
        p.pasAvant.Attendre(t, 100);
        if (registre::ANous(p.r) == 1 || Long(Moins(Ou(p.r), m.moi)) < 45) continue;
        bool encore = false;  // un des notres : le registre le rend au jeu a l'image suivante
        for (int k = -1, n = registre::Passagers(p.r); k < n; ++k)
            if (const Ref q = SurSiege(p.r, k); Quelquun(q)) registre::OublierDedans(q), encore = encore || registre::ANous(q) == 1;
        if (encore) continue;
        const auto [i, neuve] = m.suivies.try_emplace(CleDe(p.r));
        Suivie& s = i->second;
        if (neuve) s.r = p.r, s.voiture = true, s.balai = m.balai + 1, s.neeA = p.neeA, s.e.modele = Modele(p.r), Vers(s.e.pos, Ou(p.r)), ++m.neuves;
        if (Couper(c, s)) return;
        s.pasAvant.Attendre(t, 300), p.pasAvant.Attendre(t, 300);
    }
}
// « vehicules » en a fait naitre une autre au meme endroit : celle de la foule s'en va. La cacher ou l'effacer atteindrait aussi ceux qui y sont assis : entiers,
// ils partent d'abord ; simplifies, au loin, le jeu la reprend avec eux (hnh_online_registre.hpp, Assis).
inline void RetirerDouble(Copie& k, std::uint32_t t) {
    const Ref v = k.r;
    bool rendre = registre::Assis(v) == 2;
    for (int s = -1, n = registre::Passagers(v); s < n; ++s) {
        const Ref q = SurSiege(v, s);
        Copie* const lui = Quelquun(q) ? CopieDe(q) : nullptr;
        if (!lui || lui->voiture) continue;
        if (!Supprimer(q, lui->e.modele, t)) rendre = true;  // il est au jeu : elle part avec lui, visible
        lui->r = {};
        lui->etape = Etape::kVue;
        lui->geste = Geste::kRien;
    }
    Ordonner("retirer un double", t);
    if (rendre) M().perdues.push_back({v, {}, k.neeA, {}}), M().perdues.back().a.Mettre(t);
    if (rendre) Liberer(k, t);
    else RendreVoiture(v, k.neeA, t, true);
    k.r = {};
    k.etape = Etape::kVue;
    k.refus.Attendre(t, 3000);
}
// Un joueur a pris cette voiture, et ma copie a encore des gens que le jeu a simplifies : « vehicules » ne peut pas les en faire descendre, il en ferait naitre
// une seconde au meme endroit. Il recoit donc celle-ci telle quelle, avec eux, transparents (registre::DeLaRue). Vrai : c'est fait, `cle` n'existe plus.
inline bool Ceder(Contexte& c, std::uint32_t numero, std::uint32_t cle, std::uint32_t t) {
    const auto i = M().copies.find(cle);
    if (i == M().copies.end() || !ModeStable() || !vehicules::M().effacer || i->second.etape != Etape::kLa || !Vivant(i->second.r)) return false;
    const Ref v = i->second.r;
    if (registre::Assis(v) != 2) return false;  // vide, ou tous entiers : « vehicules » sait faire
    std::vector<Copie*> eux;
    for (int s = -1, n = registre::Passagers(v); s < n; ++s) {
        const Ref q = SurSiege(v, s);
        if (!Quelquun(q) || registre::DeLaRue(q)) continue;
        Copie* const lui = CopieDe(q);
        if (!lui || lui->voiture) return false;  // un joueur, la mission, ou quelqu'un deja rendu au jeu
        eux.push_back(lui);
    }
    Ordonner("ceder une voiture", t);
    for (Copie* const lui : eux) {
        registre::Retirer(Morceau::kMonde, lui->r, lui->e.modele, registre::Sorte::kPieton, t);
        lui->r = {};
        lui->etape = Etape::kVue;
        lui->geste = Geste::kRien;
    }
    M().perdues.push_back({v, {}, i->second.neeA, {}}), M().perdues.back().a.Mettre(t);
    vehicules::Adopter(c, numero, v);
    Detacher(cle, t);
    return true;
}
// Chez l'hote. Un ami prend, au loin, la copie d'une voiture qui vit ici, et le jeu a deja simplifie ceux qui y sont : aucun ordre ne les en fait descendre,
// rien ne peut etre cache ni coupe la, et une seconde voiture naissait a cote. C'est donc la vraie, telle quelle, qui devient celle de l'ami. Ses passants y
// restent assis jusqu'a ce qu'ils soient entiers (registre::LaisserDedans). Vrai : c'est fait.
inline bool Donner(Contexte& c, std::uint32_t numero, Suivie& elle, std::uint32_t t) {
    const Ref v = elle.r;
    if (!circulation::Donnees() || !fidele::Permise() || !ModeStable() || !vehicules::M().effacer || !Vivant(v) || Jeu<bool>("IS_ENTITY_DEAD", v.lo, v.hi) || registre::Assis(v) != 2) return false;
    std::vector<Ref> eux;
    for (int s = -1, n = registre::Passagers(v); s < n; ++s) {
        const Ref q = SurSiege(v, s);
        if (!Quelquun(q) || registre::DeLaRue(q)) continue;
        if (Reservee(c, q) || Jeu<bool>("IS_PED_A_PLAYER", q.lo, q.hi) || Jeu<bool>("IS_ENTITY_A_MISSION_ENTITY", q.lo, q.hi)) return false;  // un joueur, ou la mission
        eux.push_back(q);
    }
    Ordonner("donner une voiture", t);
    for (const Ref& q : eux) registre::LaisserDedans(q, t);
    vehicules::Adopter(c, numero, v);
    M().perdues.push_back({v, {}, elle.neeA, {}}), M().perdues.back().a.Mettre(t);
    ++M().compte.donnees;
    return true;
}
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
    for (std::uint32_t n = 1; n <= HNH_VEHICULES && !m.copies.empty(); ++n) {  // il en a fait naitre une autre au meme endroit : la mienne s'en va, une fois
        const Ref& v = c.vehicule[n];
        if (!Quelquun(v) || !Vivant(v)) continue;
        const V3 la = Ou(v);
        const std::uint64_t modele = Modele(v);
        for (auto& [cle, k] : m.copies) {
            if (!k.voiture || k.etape == Etape::kVue || k.e.modele != modele || Meme(k.r, v) || Meme(k.r, m.maVoiture) || Long(Moins(k.ici, la)) >= kMemeM) continue;
            RetirerDouble(k, t);
        }
    }
    if (m.role != 1 && !m.rendues.empty() && m.doublesA.Depuis(t, 500)) {  // une de mes anciennes copies, rendue au jeu a la coupure d'avant : vide, collee a la sienne
        m.doublesA.Mettre(t);
        const auto enTrop = [&](const Ref& r) {
            const std::uint64_t modele = Modele(r);
            const V3 ici = Ou(r);
            const auto contre = [&](const Ref& v) { return Quelquun(v) && !Meme(v, r) && Vivant(v) && Modele(v) == modele && Long(Moins(ici, Ou(v))) < 4 * kMemeM; };  // elle-meme l'empeche de naitre a sa place : la sienne nait plus loin
            const auto& pretes = vehicules::M().retenues;  // preparee pour celui qui ouvre la portiere : elle n'a pas encore de numero
            if (!std::any_of(std::begin(c.vehicule), std::end(c.vehicule), contre) && !std::any_of(pretes.begin(), pretes.end(), [&](const auto& p) { return contre(p.ref); })) return false;
            return registre::Assis(r) == 0;
        };
        for (auto i = m.rendues.begin(); i != m.rendues.end();) {
            if (i->a.Depuis(t, 180000) || !Vivant(i->r) || Meme(i->r, m.maVoiture) || partagee(i->r)) { i = m.rendues.erase(i); continue; }
            if (!enTrop(i->r)) { ++i; continue; }
            Ordonner("retirer un double rendu", t);
            registre::Retirer(Morceau::kMonde, i->r, Modele(i->r), registre::Sorte::kVoiture, t);
            i = m.rendues.erase(i);
        }
    }
    if (m.role == 1) for (auto& [cle, s] : m.suivies) if (s.annoncee && !partagee(s.r)) s.annoncee = false;
    if (m.role == 1) for (std::uint32_t n = 1; n <= HNH_VEHICULES; ++n)  // une des miennes est devenue commune, quel que soit celui qui l'a prise
        if (const auto i = Quelquun(c.vehicule[n]) ? m.suivies.find(CleDe(c.vehicule[n])) : m.suivies.end(); i != m.suivies.end())
            if (Suivie& s = i->second; s.voiture && s.e.numero && !s.annoncee) {
                const std::uint64_t a = s.e.numero | static_cast<std::uint64_t>(c.ma_place) << 32;  // deja dite par celui qui l'a prise : le noyau jetterait la mienne
                s.annoncee = std::any_of(m.annonces.begin(), m.annonces.end(), [&](const Memoire::Annonce& n) { return n.a == a && n.quand.Recent(t, 30000); }) ||
                             AnnoncerPrise(c, c.ma_place, s.e.numero, De(s.e.pos));
            }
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
        if (m.role == 1 && !ici && !f->detruite && !mission && vue.a.Recent(t, 10000)) {
            Suivie* sienne = nullptr;
            float pres = kVoleeM;
            for (auto& [cle, s] : m.suivies)
                if (s.voiture && s.priseA.Recent(t, 6000) && s.e.modele == f->modele && Vivant(s.r) && !Reservee(c, s.r))
                    if (const float d = Long(Moins(Ou(s.r), ou)); d < pres) pres = d, sienne = &s;
            if (sienne && Donner(c, n, *sienne, t)) continue;
        }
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
        std::uint32_t adopter = 0, partie = 0, ceder = 0;
        float cede = kVoleeM;
        for (auto& [cle, k] : m.copies) {
            if (!k.voiture || k.e.modele != f->modele) continue;
            if (const float d = Long(Moins(k.etape == Etape::kVue ? De(k.e.pos) : k.ici, ou)); d > 3 || (!ici && k.voleeA.Recent(t, 6000))) {
                const bool volee = k.voleeA.Recent(t, 6000);
                if (d > 60 || k.etape != Etape::kLa || !vue.a.Recent(t, 10000)) continue;
                if (volee && !ici) {  // elle va ou il s'est arrete, et hnh_online_vehicules.hpp la prend au lieu d'en faire naitre une autre
                    k.rejoint = ou;
                    k.rejointA.Mettre(t);
                    if (d < cede) cede = d, ceder = cle;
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
        if (const std::uint32_t celle = ceder ? ceder : adopter; celle && !f->detruite && Ceder(c, n, celle, t)) continue;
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
    return (e.genre == HNH_G_PIETON || e.genre == HNH_G_VEHICULE || e.genre == HNH_G_ANIMAL) && e.numero && e.modele && e.maitre < HNH_JOUEURS && Fini(De(e.pos)) && Fini(De(e.vitesse)) &&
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
        if (!Plausible(e) || (!voitures && (e.genre == HNH_G_VEHICULE || e.dans)) || (e.genre != HNH_G_VEHICULE && UnVisage(c, e.modele))) continue;
        const std::uint32_t cle = CleCopie(e);
        if (const auto p = m.prises.find(cle); p != m.prises.end()) { p->second.Mettre(t); continue; }
        const auto i = m.copies.find(cle);
        if (i == m.copies.end()) { neuves.push_back(&e); continue; }
        Copie& k = i->second;
        if (k.e.modele != e.modele || k.voiture != (e.genre == HNH_G_VEHICULE)) { Partir(k, t); k = Copie{}; k.connueA.Mettre(t); }
        k.voiture = e.genre == HNH_G_VEHICULE;
        k.bete = e.genre == HNH_G_ANIMAL;
        // Il part, il s'arrete, il vise, il tombe : sa copie passe avant les autres, a cette image.
        k.presse = k.presse || (Plat(De(k.e.vitesse)) >= 0.3f) != (Plat(De(e.vitesse)) >= 0.3f) ||
                   ((k.e.drapeaux ^ e.drapeaux) & (HNH_W_MORT | HNH_W_PEUR | HNH_W_AU_SOL | HNH_W_VISE | HNH_W_BAGARRE));
        if (!k.vueA.su) k.repere = De(e.pos);
        if (Plat(Moins(De(e.pos), k.repere)) > 0.6f) k.repere = De(e.pos), k.bougeA.Mettre(t), m.bougeA.Mettre(t);
        k.e = e;
        if (k.voiture) circulation::Suivre(k.tole.route, e);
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
        k.bete = e->genre == HNH_G_ANIMAL;
        k.e = *e;
        k.repere = De(e->pos);
        k.decrite = true;
        k.vueA.Mettre(t);
    }
    // Tout s'est arrete au meme instant : un menu, un chargement, une ligne coupee chez le maitre. Une vraie rue n'est jamais immobile a ce point : ceux qui
    // marchaient continuent seuls, au lieu de rester plantes, jusqu'a ce que quelque chose y bouge de nouveau.
    int marchaient = 0;
    if (m.bougeA.su && m.bougeA.Depuis(t, 1200))
        for (const auto& [cle, k] : m.copies) marchaient += !k.voiture && !k.e.dans && Marchait(k);
    m.fige = marchaient >= 3;
    const std::uint32_t chef = Maitre(c, c.ma_place);
    for (auto i = m.copies.begin(); i != m.copies.end();) {
        Copie& k = i->second;
        // Plus rien du tout : le reseau tousse peut-etre. Un budget commun : sa liste tient toute dans une lecture, qui n'y est plus n'existe plus pour personne.
        if (k.decrite || !k.vueA.Depuis(t, !n ? 4500 : m.commun.su ? 900 : 2000)) { ++i; continue; }
        if (k.etape == Etape::kLa && k.voleeA.Recent(t, 6000)) { ++i; continue; }  // sa voiture partagee arrive
        // Trop loin de moi pour etre encore decrit, mais sa voiture l'est, et elle roule : il la conduit toujours. Le jeu ne le laisserait pas retirer.
        if (!k.voiture && k.e.dans && k.e.siege == -1 && k.etape == Etape::kLa && k.pres >= kOrdreM)
            if (const Copie* v = SaVoitureIci(k.e); v && v->decrite && (v->e.drapeaux & HNH_W_MOTEUR)) { ++i; continue; }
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
        if (k.etape != Etape::kVue && !k.e.dans && !k.bete) --(k.voiture ? m.montresV : m.montresP);
        Partir(k, t);
        i = m.copies.erase(i);
    }
}
// Combien j'en montre : ce que dit le budget commun, et deux de plus le temps que la liste du maitre le suive ; tout ce qu'il decrit y tient. Sans lui, ce que
// mes images permettent.
inline HnhBudget CeQueJeMontre(const Memoire& m) {
    const auto plus = [](std::uint16_t x) { return static_cast<std::uint16_t>(x + 2); };
    if (m.commun.su) return {plus(m.commun.b.pietons), plus(m.commun.b.roulent), plus(m.commun.b.garees), plus(m.commun.b.betes)};
    if (m.rythme.palier >= 0) return kPaliers[m.rythme.palier];
    return m.image > static_cast<float>(kLenteMs) ? HnhBudget{16, 8, 8, kBetes / 2} : HnhBudget{kPietons, kRoulent, kGarees, kBetes};
}
// Qui montrer : les plus proches, avec une marge pour ne pas hesiter.
inline void Choisir(Contexte& c) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (!m.choixA.Depuis(t, 250)) return;
    m.choixA.Mettre(t);
    const bool autos = m.roleA.Depuis(t, kVoituresMs);
    const HnhBudget budget = CeQueJeMontre(m);
    const auto part = [&m](int peu, int tous) { return peu + static_cast<int>(static_cast<float>(tous - peu) * m.montee + 0.01f); };
    const int tousP = budget.pietons, tousR = budget.roulent, tousG = budget.garees;
    int pietons = part(4, tousP), roulent = autos ? part(2, tousR) : 0, garees = autos ? part(2, tousG) : 0;
    int aPied = 0, enRoute = 0, auBord = 0, assis = 0;  // ce que le maitre decrit pres de moi
    std::vector<std::pair<float, Copie*>> rang;
    for (auto& [cle, k] : m.copies) {
        k.pres = Long(Moins(k.etape == Etape::kVue ? De(k.e.pos) : k.ici, m.moi));
        // Deja montre, il passe devant ; ne depuis peu, encore plus : personne ne clignote a la limite.
        const float garde = k.etape == Etape::kVue ? 0.0f : k.voiture ? 6.0f : k.neeA.Recent(t, 4000) ? 30.0f : 10.0f;
        rang.emplace_back(std::min(k.pres, Long(Moins(De(k.e.pos), m.moi))) - garde, &k);
    }
    std::sort(rang.begin(), rang.end(), [](const auto& a, const auto& b) { return a.first < b.first; });
    m.voulusP = m.voulusV = m.montresP = m.montresV = 0;
    const auto dans = [](const Copie& k, float d, float auPlus) { return d <= auPlus + (k.etape == Etape::kVue ? 0 : k.voiture ? kMargeM : kMargeP); };
    for (const auto& [d, k] : rang) {
        if (!k->voiture) continue;
        const bool garee = !(k->e.drapeaux & HNH_W_MOTEUR) && Plat(De(k->e.vitesse)) < 0.5f;
        int& reste = garee ? garees : roulent;
        if (k->decrite && d <= (garee ? kGareeM : kRouleM)) ++(garee ? auBord : enRoute);
        // Une epave que je n'ai pas vue sauter ne nait que loin de moi : elle doit encore bruler, sans bruit, avant d'en etre une.
        const bool tropPres = (k->e.drapeaux & HNH_W_EPAVE) && k->etape == Etape::kVue && k->pres < circulation::kSouffleM + 5;
        k->voulue = reste > 0 && !tropPres && !k->cacheeA.Recent(t, 1500) && VoituresPossibles() && dans(*k, d, garee ? kGareeM : kRouleM);
        reste -= k->voulue;
    }
    // La lecture qui dit qui est simplifie se tait : au-dela de kEntierM plus aucun ordre, donc personne la-bas, il y resterait plante.
    const float pietonM = tables::G().muette ? kEntierM - 10 : kPietonM;
    int betes = budget.betes;
    for (const auto& [d, k] : rang) if (k->bete) k->voulue = betes > 0 && dans(*k, d, kBeteM), betes -= k->voulue;
    const bool auLoin = circulation::ConducteursAuLoin() && !m.auLoinA.Attend(t);
    bool eclaireur = std::any_of(m.copies.begin(), m.copies.end(), [](const auto& i) { const Copie& k = i.second; return !k.voiture && k.e.dans && k.e.siege == -1 && k.etape != Etape::kVue && k.pres >= kOrdreM; });
    for (const bool chauffeurs : {true, false})  // une voiture qui roule garde son conducteur, quitte a montrer un passant de moins
        for (const auto& [d, k] : rang) {
            if (k->voiture || k->bete || (k->e.dans && k->e.siege == -1) != chauffeurs) continue;
            bool oui = pietons > 0, enPlus = false;
            if (k->e.dans) {
                const auto v = m.copies.find(CleVoiture(k->e));
                const bool sienne = v != m.copies.end() && v->second.voiture && v->second.voulue;
                // Un conducteur au loin (AsseoirAuLoin) est en plus : simplifie, il ne coute presque rien, et ne prend la place d'aucun passant. Deja la, il
                // reste avec sa voiture, si loin qu'elle aille : trop loin, le jeu ne le laisserait plus retirer.
                enPlus = chauffeurs && d >= kOrdreM;
                bool assezPres = dans(*k, d, !chauffeurs ? kPassagerM : auLoin ? kRouleM : kChauffeurM);
                if (m.lointains.perdu && k->etape == Etape::kVue && sienne) {  // il nait s'il est encore assez pres dans une seconde, le temps d'etre assis (Eloigner)
                    const V3 vers = Moins(De(v->second.e.pos), m.moi), va = Moins(De(v->second.e.vitesse), De(c.etat[c.ma_place].vitesse));
                    assezPres = v->second.pres + (vers.x * va.x + vers.y * va.y) / std::max(1.0f, Long(vers)) <= m.lointains.jusqua - 2;
                }
                oui = sienne && (((oui || enPlus) && assezPres) || (chauffeurs && k->etape == Etape::kLa && k->decrite));
                // Tant qu'on ne sait pas si leur voiture peut encore etre posee, un seul conducteur au loin (circulation::Lointains).
                if (oui && enPlus && !m.lointains.su && k->etape == Etape::kVue) oui = !std::exchange(eclaireur, true);
                if (k->etape != Etape::kVue && k->sansVoitureA.Recent(t, 6000)) oui = true;  // sa voiture vient d'etre prise : il en descend
            } else {
                oui = oui && dans(*k, d, pietonM);
                aPied += k->decrite && d <= pietonM;
            }
            k->voulue = oui;
            pietons -= oui && !enPlus;
            assis += oui && k->e.dans && !enPlus;
        }
    m.butP = std::min(tousP - assis, aPied);
    m.butV = std::min(tousR, enRoute) + std::min(tousG, auBord);
    for (const auto& [d, k] : rang) {
        const bool compte = (k->voiture || !k->e.dans) && !k->bete;
        if (compte) (k->voiture ? m.voulusV : m.voulusP) += k->voulue, (k->voiture ? m.montresV : m.montresP) += k->etape != Etape::kVue;
        if (!k->voulue && k->decrite && k->etape != Etape::kVue && k->neeA.Depuis(t, k->voiture ? kJeuneMs : 1000) && !Meme(k->r, m.maVoiture)) Partir(*k, t);
    }
    // Mes passants cessent de naitre a mesure que les communs arrivent ; quinze secondes plus tard, plus aucun.
    if (!m.nouvelleA.su) return;
    const float manque = m.butP > 0 ? std::clamp(1.0f - static_cast<float>(m.montresP) / static_cast<float>(m.butP), 0.0f, 1.0f) : m.roleA.Depuis(t, 5000) ? 0.0f : 1.0f;
    m.densite = std::min(m.densite, m.roleA.Depuis(t, 15000) ? 0.0f : manque);
    if (!m.pleine && m.butP > 0 && m.montresP * 10 >= m.butP * 8) m.pleine = true, m.pleineEn = t - m.roleA.a;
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
    m.bougeA.Oter();
    m.fige = false;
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
    CompterLesCombats();
    CompterLaRue();
    circulation::Compter(m.compte);
    m.coupes = m.nees = m.echecs = m.coupsDits = m.coupsRecus = 0;
    m.depense = 0;
}
inline void Vivre(Contexte& c, int niveau) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms, moi = c.ma_place;
    const float dt = m.imageA.su ? std::clamp(static_cast<float>(t - m.imageA.a), 1.0f, 250.0f) : 16.0f;
    m.imageA.Mettre(t);
    if (m.parleA.a != t) m.compteEnTrop += static_cast<std::uint32_t>(dt);
    m.image += (dt - m.image) * 0.03f;
    if (const V3 p = Ou(c.moi); Fini(p)) {
        // Un taxi, l'hopital, une mission : tout ce qui etait pres de moi est loin d'un coup, et aucun ordre ne doit plus y partir (simplifie, il arrete le jeu).
        if (Long(Moins(p, std::exchange(m.moi, p))) > 10) for (auto& [cle, k] : m.copies) k.pres = Long(Moins(k.ici, p)), k.entier = k.entier && k.pres < kOrdreM;
    } else return;
    for (std::uint32_t q = 0; q < HNH_JOUEURS; ++q) {
        if (q != moi && !(c.presents >> q & 1u)) { m.laA[q].Oter(); m.fraisA[q].Oter(); continue; }
        if (!m.laA[q].su) m.laA[q].Mettre(t);
        if (c.frais[q]) m.fraisA[q].Mettre(t);
        if (c.etat[q].modele && (q == moi || c.frais[q])) m.visages[q] = c.etat[q].modele;
    }
    if (m.etatA.Depuis(t, 200)) { m.etatA.Mettre(t); if (Jeu<bool>("IS_PED_DEAD_OR_DYING", c.moi.lo, c.moi.hi, true)) m.mortA.Mettre(t); }
    LireLeBudget(c, m.rythme, m.commun, m.image);
    // Qui fait vivre la foule autour de moi, et qui compte sur moi ? Un maitre absent, ou muet depuis trois secondes (son jeu s'est arrete) : ma rue
    // m'est rendue tout de suite. A son retour, tout recommence doucement.
    const auto depuis = [&](std::uint32_t q, std::uint32_t ms) { return (c.presents >> q & 1u) && m.laA[q].Depuis(t, ms) && m.laA[moi].Depuis(t, ms); };
    const std::uint32_t chef = Maitre(c, moi);
    int role = 0;
    if (chef != moi) role = depuis(chef, kCalmeMs) && m.fraisA[chef].Recent(t, kMuetMs) && !m.suspendu.Attend(t) ? 2 : 0;
    else for (std::uint32_t q = 0; q < HNH_JOUEURS; ++q) if (q != moi && Maitre(c, q) == moi && depuis(q, 0) && m.fraisA[q].su) role = 1;
    if (role != m.role || !m.roleA.su) {
        if (m.role == 2) RendreTout(t), RendreLaPolice(c);
        m.pleine = false;
        m.densite = 1;
        m.locauxP = m.groupe = m.etoilesVues = 0;
        m.ecarts = {}, m.ecart = {};
        m.aCouper.clear();
        m.triA.Oter();
        m.etoilesDites.fill(0);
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
    if (m.a[kHeros] && m.autreA.Depuis(t, 1000)) { m.autreA.Mettre(t); m.autre = Jeu<Ref>("VI_GET_SECONDARY_PLAYER_PED"); if (Vivant(m.autre)) m.visages[HNH_JOUEURS] = Modele(m.autre); }
    m.maVoiture = SaVoiture(c.moi);
    m.ordres = 6;
    if (role == 2 && circulation::F().heure && m.heureA.Depuis(t, 2000)) {
        m.heureA.Mettre(t);
        const int h = Jeu<int>("GET_CLOCK_HOURS");
        m.nuit = h >= 20 || h < 6;
    }
    if (role == 1) {
        Balayer(c, niveau >= 2);
        LireLeRang(c, dt / 1000.0f);
        LireLesAutres(c, false);
        Accorder(c, EnMission(c, moi));
        if (!m.perdues.empty() && !EnMission(c, moi)) CouperLesPerdues(c);
        Peser(c);
        AppliquerLesDues(c);
        LireLesTirs(c);
        Envoyer(c, niveau);
        ReduireLaRue(c, EnMission(c, moi));
        Comparer(c);
        LaPolice(c, EnMission(c, moi));
        return;
    }
    // Les voitures : seulement si le maitre en decrit et si ce jeu sait en faire naitre. Sinon la circulation reste celle de ce PC.
    const bool possibles = niveau >= 2 && VoituresPossibles() && !m.sansVoitures.Attend(t);
    LireLaListe(c, possibles);
    if (m.nouvelleA.Depuis(t, 60000)) {  // il ne dit rien, ou plus rien : ma rue reste la mienne
        if (!m.copies.empty()) RendreTout(t);
        RendreLaPolice(c);
        Rouvrir(m.source, t);
        m.densite = 1;
        m.roleA.Mettre(t);
        return;
    }
    const std::uint32_t age = t - m.roleA.a;
    // 1.17 : il en a decrit une, il en decrira d'autres ; une route vide chez lui l'est chez moi aussi.
    const bool voitures = possibles && (Population() ? m.voituresA.su : !m.voituresA.Depuis(t, 20000)), mission = EnMission(c, moi) || EnMission(c, chef);
    if (Population()) CouperLaSource(c, voitures, mission);
    else Densites(voitures, age);
    Balayer(c, voitures);
    LireLesAutres(c, true);
    Accorder(c, mission);
    Choisir(c);
    AnimerLaFoule(c, dt / 1000.0f);
    MontrerLesCombats(c);
    for (auto& [cle, k] : m.copies) if (k.voiture && k.etape != Etape::kVue) Guider(c, k, dt / 1000.0f);
    Traverser(c);
    Eloigner(c);
    if (!m.perdues.empty() && !mission) CouperLesPerdues(c);
    Peser(c);
    if (!mission) Naitre(c);
    LaPolice(c, mission);
    if (!PoliceCommune() && m.a[kEtoiles] && m.etoilesA.Depuis(t, 500)) { m.etoilesA.Mettre(t); m.etoiles = Jeu<int>("GET_PLAYER_WANTED_LEVEL", c.moi.lo, c.moi.hi); }
    // En mission, personne n'est retire. Recherche : la police du maitre est la mienne, ma foule continue de s'effacer ; sans police commune, comme avant.
    if (!mission && (PoliceCommune() || m.etoiles <= 0)) CouperLaFoule(c, voitures && age >= kVoituresMs);
    DireCeQueJeMontre(c);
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
    if ((e.sorte == HNH_EV_ARRIVEE || e.sorte == HNH_EV_DEPART) && e.de < HNH_JOUEURS) M().recues[e.de] = M().souffrances[e.de] = {};  // un jeu relance recompte depuis un
    if (e.sorte == HNH_EV_MESSAGE && e.numero >> 16 == 0x4842u && M().verifie > 0 && c.api) return Souffrir(c, e);
    if (e.sorte == HNH_EV_RECHERCHE && M().verifie > 0 && c.api) return ApprendreLesEtoiles(c, e);
    if (e.sorte == HNH_EV_MESSAGE && e.numero >> 16 == degats::kFamille && (e.a & degats::kFoule) && M().verifie > 0) return DegatDemande(c, e);
    if (e.sorte == HNH_EV_MESSAGE && e.numero >> 16 == 0x4857u && M().verifie > 0 && c.api) Recevoir(c, e);
}
inline void tout_retirer(Contexte& c) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    LesSilences(t);  // apres une longue sauvegarde, on passe ici avant finir
    if (m.verifie > 0) {
        // Ceux qui m'entourent sont rendus au jeu, vivants : effaces d'un coup, une coupure de trois secondes vidait la rue.
        for (auto& [cle, k] : m.copies)
            if (!k.voiture && k.etape != Etape::kVue) { if (k.etape == Etape::kLa && !k.mort && k.pres < kPietonM + 10) Liberer(k, t); else Supprimer(k.r, k.e.modele, t); }
        for (auto& [cle, k] : m.copies) if (k.voiture && k.etape != Etape::kVue) {
            if (Vivant(k.r)) circulation::Lacher(k.r, k.tole);
            RendreVoiture(k.r, k.neeA, t, k.tole.vecu < circulation::kElanMs);  // pas encore partie, sans conducteur : elle resterait vide au milieu de la rue
        }
        RendreLaPolice(c);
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
    neuve.suiteB = m.suiteB;
    neuve.suiteE = m.suiteE;
    neuve.s = m.s;
    neuve.visages = m.visages;
    neuve.source = m.source;     // finir rouvre ce qui est encore ferme, des que le script du moment en a le droit
    neuve.rythme = m.rythme;
    neuve.parleA = m.parleA, neuve.arrete = m.arrete;
    neuve.orphelines = m.orphelines;
    neuve.retenues = std::move(m.retenues);
    neuve.rendues = std::move(m.rendues);
    m = std::move(neuve);
}

}  // namespace hnh_online::monde

#include "hnh_online_bagarres.hpp"  // se battre, tirer, les animaux blesses, la police
#include "hnh_online_rue.hpp"       // 1.17 : la rue commune, et l'ecart entre ce qui est dit et ce qui est montre
