// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne (1.16.1) : ce que fait un joueur a pied, vu des autres. Un geste bref tombait entre deux etats, ou n'etait jamais dit : il part
// maintenant par un message fiable, famille 0x4847 (hnh_online_api.h), et sa copie le refait.
//
// Trois parties : ce que je fais (Completer, Tour), ce que dit le reseau (Dire, Evenement), ce que montre une copie (Devancer, Suivre).
// Regles tenues ici : une copie simplifiee, morte, assise, a une portiere ou en train de naitre ne recoit rien (« pantins » n'appelle Suivre
// qu'apres ces controles) ; jamais de deplacement d'un coup ; une copie ne peut toujours pas tomber en chiffon ; un geste montre ne blesse
// pas ; un geste vieux de plus d'une seconde est oublie.
//
// Niveaux (HNH_COMBAT_VISIBLE) : le saut toujours ; 1 accroupi, roulade, gestes choisis ; 2 coups, murets, chutes, couverture, recharge, grenades.
// JAMAIS ESSAYE EN JEU. Les adresses viennent du programme 1.0.2.1 (1794606036), relues avant usage : dans une autre version, rien n'est cru.
#pragma once
#include "hnh_online_contexte.hpp"
#include "hnh_online_placement.hpp"
#include "hnh_online_tables.hpp"

#include <shvi/natives_full.hpp>
#include <shvi/shvi.hpp>

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <iterator>
#include <utility>

namespace hnh_online::gestes {
namespace A = shvi::nativedb::all;
using Ref = shvi_entity_ref;
using shvi::nativedb::Vec3;

inline bool Montre(int niveau) { return ModeStable() && NiveauCombat() >= niveau; }
inline bool Quelquun(const Ref& r) { return r.lo != 0 || r.hi != 0; }
inline bool Meme(const Ref& a, const Ref& b) { return a.lo == b.lo && a.hi == b.hi; }

// ------------------------------------------------------------------ le message
inline constexpr std::uint32_t kFamille = 0x48470000u;
enum Quoi : std::uint32_t { kRien = 0, kSaut, kPoing, kPied, kFranchir, kRoulade, kCouverture, kChute, kRecharge, kChoisi, kLancer, kGestes };
// Les variantes, dans `a`. Couverture : 1 il s'y met, 0 il en sort. Chute : renverse, releve, dans le vide. Lancer : le bras, puis l'explosion.
inline constexpr std::uint32_t kRenverse = 0, kReleve = 1, kVide = 2, kBrasLeve = 0, kExplose = 1;
enum Choix : std::uint32_t { kMainsEnLAir = 1, kSaluer = 2, kPeur = 3, kChoixDeTrop = 4 };

// a : 8 bits la cible (place + 1, 0 : personne), 8 bits la variante, 32 bits hauts le detail (le coup, l'arme, l'explosion).
// b : 32 bits bas la suite (ou le numero choisi), 32 bits hauts l'heure de celui qui l'a fait. force : son cap en degres, 0 a 360.
struct Message {
    std::uint32_t quoi = 0, cible = 0, variante = 0, detail = 0, suite = 0, heure = 0;
    float pos[3] = {}, cap = 0;
};
inline HnhEvenement Ecrire(const Message& m, std::uint32_t de) {
    HnhEvenement e{};
    e.sorte = HNH_EV_MESSAGE;
    e.de = de;
    e.vers = 0xFFFFFFFFu;
    e.numero = kFamille | m.quoi;
    std::memcpy(e.pos, m.pos, sizeof(e.pos));
    e.force = m.cap;
    e.a = (m.cible & 0xFFu) | (m.variante & 0xFFu) << 8 | static_cast<std::uint64_t>(m.detail) << 32;
    e.b = m.suite | static_cast<std::uint64_t>(m.heure) << 32;
    return e;
}
inline bool Lire(const HnhEvenement& e, Message& m) {
    m.quoi = e.numero & 0xFFFFu;
    m.cible = static_cast<std::uint32_t>(e.a & 0xFFu);
    m.variante = static_cast<std::uint32_t>(e.a >> 8 & 0xFFu);
    m.detail = static_cast<std::uint32_t>(e.a >> 32);
    m.suite = static_cast<std::uint32_t>(e.b);
    m.heure = static_cast<std::uint32_t>(e.b >> 32);
    std::memcpy(m.pos, e.pos, sizeof(m.pos));
    m.cap = e.force;
    for (const float v : m.pos) if (!std::isfinite(v) || std::fabs(v) > 30000.0f) return false;
    return m.quoi > kRien && m.quoi < kGestes && m.cible <= HNH_JOUEURS && std::isfinite(m.cap) && m.cap >= 0.0f && m.cap <= 360.0f &&
           (m.quoi != kChoisi || (m.suite > 0 && m.suite < kChoixDeTrop));
}

// ------------------------------------------------------------------ les reglages
inline constexpr std::uint32_t kPerime = 1000, kCoupPerime = 900;  // ms : plus vieux, un geste n'a plus de sens
inline constexpr std::uint32_t kSautTenu = 300, kSautRearme = 700; // ms : dit dans une dizaine d'etats de suite ; puis un autre saut peut partir
inline constexpr std::uint32_t kSautRepit = 1000;                  // ms sans saut devine apres une voiture, une chute, une escalade, un grand deplacement
inline constexpr float kMonte = 2.5f, kMonteEnLAir = 1.2f;         // m/s : sur place, le jeu ne dit pas « il saute », mais il monte (mesure par VI:MP, meme jeu)
inline constexpr std::uint32_t kTrouMs = 90, kTrouDit = 300, kSolMs = 900;  // ms sans passage ; pendant combien de temps on rattrape ; age du dernier sol
inline constexpr float kPlusHaut = 0.25f;                          // m au-dessus de ce sol
inline constexpr std::uint32_t kSautEntre = 450;                   // ms : deux sauts ne partent jamais plus pres l'un de l'autre
inline constexpr float kRemonte = 0.3f;                            // m/s : juste apres un trou, assez pour dire qu'il monte encore
inline constexpr std::uint32_t kDejaMontre = 1500;                 // ms : l'etat redit un saut deja montre
inline constexpr std::uint32_t kCoupMin = 150, kCoupMax = 1500, kCoupRedire = 120;  // ms
inline constexpr int kCoupEssais = 5;
inline constexpr float kPresCoup = 2.5f, kPresMur = 1.6f;          // metres entre la copie et le lieu du geste
inline constexpr float kPiedDuMur = 0.6f;                          // 1.17 : elle a encore un quart de seconde pour arriver la ou il a grimpe
inline constexpr float kVite = 3.0f;                               // m/s : au-dela, on ne marche pas accroupi
inline constexpr float kTeteBasse = 0.28f, kTeteDebout = 0.08f;    // metres sous sa hauteur debout (VI:MP : accroupi, elle en perd environ 0,4)

// ------------------------------------------------------------------ les fonctions du jeu, demandees une fois par partie
enum Fonction : int {
    kFEnLAir, kFChiffon, kFGrimpe, kFFranchit, kFCoup, kFCible, kFMettreCoup, kFDegats, kFDegatsRendre, kFAccroupir, kFOs, kFPlaceOs, kFGrimper,
    kFAssommer, kFReveiller, kFTache, kFCouvrir, kFRoule, kFRecharge, kFGuid, kFChargeur, kFRecharger, kFLance, kFProjectile, kFExplosionLa,
    kFExploser, kFMains, kFPeur, kFMain, kFTourner, kFonctions
};
inline constexpr const char* kNoms[kFonctions] = {
    "IS_ENTITY_IN_AIR", "IS_PED_RAGDOLL", "IS_PED_CLIMBING", "IS_PED_VAULTING", "IS_PED_PERFORMING_MELEE_ACTION", "GET_MELEE_TARGET_FOR_PED",
    "TASK_PUT_PED_DIRECTLY_INTO_MELEE", "SET_AI_MELEE_WEAPON_DAMAGE_MODIFIER", "RESET_AI_MELEE_WEAPON_DAMAGE_MODIFIER", "_0xD1E1C64DF6DEA04F",
    "GET_ENTITY_BONE_INDEX_BY_NAME", "GET_WORLD_POSITION_OF_ENTITY_BONE", "TASK_CLIMB", "TASK_KNOCKED_OUT", "_TASK_KNOCKED_OUT_SET_DURATION",
    "GET_IS_TASK_ACTIVE", "TASK_PUT_PED_DIRECTLY_INTO_COVER", "GET_PED_IS_DOING_COMBAT_ROLL", "IS_PED_RELOADING",
    "GET_PED_WEAPON_GUID_AT_ATTACH_POINT", "SET_AMMO_IN_CLIP", "TASK_RELOAD_WEAPON", "_IS_WEAPON_THROWABLE",
    "GET_COORDS_OF_PROJECTILE_TYPE_WITHIN_DISTANCE", "IS_EXPLOSION_IN_SPHERE", "ADD_EXPLOSION", "TASK_HANDS_UP", "TASK_COWER", "SET_IK_TARGET",
    "TASK_TURN_PED_TO_FACE_COORD"};

// ------------------------------------------------------------------ la memoire
// 1.17 : pourquoi un geste recu ne s'est pas vu, la derniere raison constatee. Trop vieux en arrivant ; sa copie trop loin du lieu ; de travers ; prise par un
// autre geste ; elle marche, et ce geste se fait a l'arret ; trop de gestes a la fois ; il est mort. kPasDeCopie n'est pas une perte : personne ici ne pouvait le
// montrer (en voiture, au loin, en train de naitre), ou ce jeu ne sait pas : refuse. Se relever, ou sortir d'une couverture que sa copie n'avait pas prise, non
// plus : « fins ». La 1.16.1 comptait tout cela oublie.
enum Perte : std::uint8_t { kPasDeCopie, kTard, kTropLoin, kDeTravers, kOccupe, kBouge, kPlein, kMort, kPertes };
struct Raisons { unsigned recus = 0, montres = 0, fins = 0, refuses = 0, pertes[kPertes] = {}; };
struct Recu : Message { std::uint32_t quand = 0; Perte cause = kPasDeCopie; };  // quand : a mon horloge, le moment ou il l'a fait
struct Vers {  // un autre joueur, et sa copie ici
    Ref ped{};
    Recu file[6];
    int n = 0;
    Recu cours{};                              // le geste qui tient la copie
    bool actif = false, joue = false, tourne = false, pivote = false;  // pivote : elle se tourne pour son geste, a cette image
    std::uint32_t vuA = 0;
    int saut = 0;                              // le rang du saut que « pantins » montre a cette image
    std::uint32_t debut = 0, dureeMax = 0, redit = 0, verifie = 0;
    int essais = 0;
    bool connu = false;
    std::uint32_t suite = 0;
    bool reference = false, tard = false;      // l'ecart entre nos deux horloges, trajet compris : le plus petit vu
    std::uint32_t ecart = 0, ecartTard = 0, tardA = 0;
    std::uint32_t neuf = 0, neufA = 0;         // 1.17 : le plus petit des deux dernieres minutes ; deux horloges s'eloignent en quelques heures
    bool aNeuf = false;
    std::uint8_t combien = 0;                  // de messages venus de lui, jusqu'a 255
    bool sautDemande = false, sauta = false, frappa = false;
    std::uint32_t sautA = 0, frappeA = 0;
    bool estBas = false;
    std::uint32_t basJusqua = 0, basDitA = 0;
    std::uint32_t explosionA = 0;
};
enum Question : int { kQCoup, kQMur, kQChiffon, kQRoule, kQCouvert, kQLance, kQTete, kQuestions };
inline constexpr std::uint32_t kPeriode[kQuestions] = {40, 80, 100, 120, 250, 66, 100};  // ms
struct Mien {  // ce que je fais, moi
    Ref qui{};
    float pos[3] = {};
    std::uint32_t lu = 0, auSol = 0, repit = 0, sautA = 0;
    float solZ = 0;                            // la hauteur du dernier sol ou il se tenait, et quand ; zero : pas dit
    std::uint32_t solA = 0, trouA = 0;         // trouA : le menu vient de ne pas passer pendant un moment
    std::uint32_t departA = 0;                 // son saut est parti apres cette lecture-la : la derniere avant celle qui l'a vu
    bool envol = false;                        // depuis, il a ete vu en l'air : ce qui redescend, ou touche le sol, finit ce saut
    bool connu = false, enRepit = false, enSaut = false, sauta = false, sautADire = false;
    std::uint32_t faitA[kQuestions] = {};
    bool frappe = false, grimpe = false, chiffon = false, chiffonDit = false, roule = false, couvert = false, recharge = false, tombe = false;
    std::uint32_t coup = 0, chiffonA = 0;
    int os = -2;                               // l'os de la tete : -2 pas demande, -1 ce corps n'en a pas de ce nom
    float debout = 0;                          // la hauteur de sa tete, debout
    std::uint32_t basDepuis = 0, menteA = 0;
    bool teteBasse = false, teteDebout = false, memoireFausse = false;
    std::uint32_t arme = 0;
    bool lance = false, vole = false;          // mon arme se lance ; ce que j'ai lance est encore en l'air ou par terre
    float ou[3] = {};
    std::uint32_t voleA = 0, explosionCherchee = 0;
    int type = -1;
    std::uint32_t choixJusqua = 0, choix = 0;
};
struct Bilan { unsigned faits = 0, envoyes = 0, recus = 0, montres = 0, oublies = 0, refuses = 0, fins = 0; unsigned moi[kGestes] = {}, eux[kGestes] = {}; };
struct Memoire {
    Vers vers[HNH_JOUEURS];
    Mien moi{};
    Bilan bilan{};
    Raisons periode{};                         // les dix dernieres secondes, pour « hnh_gestes1170 »
    std::int8_t su[kFonctions] = {};
    std::uint32_t suite = 0;                   // elle ne revient jamais a zero : les autres refusent un numero deja vu
    std::uint32_t t = 0, bilanA = 0, fenetreA = 0, degatsJusqua = 0, reveil = 0;
    unsigned bilanDit = 0, fenetre = 0;
    bool commence = false, enReveil = false, sansDegats = false, lectureDite = false;  // enReveil : mon jeu vient de charger, ou de se figer
    float degats = 1.0f;                       // ce que valaient les coups des passants avant que je ne les mette a zero
};
// Dans la memoire de « pantins » quand il est la (elle se range avec la sienne), sinon a part.
inline Memoire*& Ou() { static Memoire* m = nullptr; return m; }
inline Memoire& G() { static Memoire seule; return Ou() ? *Ou() : seule; }
inline bool Sait(Fonction f) {
    auto& s = G().su[f];
    if (!s) s = shvi::native_exists(kNoms[f]) ? 1 : -1;
    return s > 0;
}
inline float Plat(const float a[3], const float b[3]) { return std::hypot(a[0] - b[0], a[1] - b[1]); }
inline float EcartDeCap(float a, float b) { return std::fabs(std::remainder(a - b, 360.0f)); }
inline float Cap360(float c) { c = std::fmod(c, 360.0f); return std::isfinite(c) ? std::clamp(c < 0 ? c + 360.0f : c, 0.0f, 360.0f) : 0.0f; }

// ------------------------------------------------------------------ deux lectures dans la memoire du jeu, jamais une ecriture
// Les essais n'ont pas la memoire du jeu : ils disent ici ce qu'elle contiendrait.
struct Imitees {
    bool (*coup)(const Ref&, std::uint32_t& numero, bool& subi) = nullptr;
    int (*accroupi)(const Ref&) = nullptr;     // -1 inconnu, 0 debout, 1 accroupi
};
inline Imitees& Essai() { static Imitees e; return e; }
// Un morceau d'un personnage. Le meme calcul que le jeu (0x4da10f0).
inline std::uint64_t Morceau(const Ref& ped, std::uint32_t sorte) {
    static const std::uint64_t largeurs = tables::Designe(0x4da1104, 0x0FAF0D, 0xabbeecc), places = tables::Designe(0x4da110b, 0x488B05, 0xabbeed8),
                               reserves = tables::Designe(0x4da1121, 0x488B0D, 0xabbeee8);
    const std::uint32_t id = largeurs && places && reserves ? tables::Interne(ped) : 0;
    std::uint32_t largeur = 0;
    std::uint64_t table = 0, pools = 0, ou[2] = {};
    std::uint16_t place = 0xFFFF;
    if ((id & 0x3E0000u) != 0x60000u || !tables::Lire(largeurs, largeur) || !tables::Lire(places, table) || !table || !tables::Lire(reserves, pools) || !pools ||
        !tables::Lire(table + 2u * static_cast<std::uint64_t>((id & 0x1FFFFu) * largeur + sorte), place) || place == 0xFFFF || !tables::Lire(pools + 16u * sorte, ou) || !ou[0]) return 0;
    return ou[0] + place * ou[1];
}
// Le coup qu'il donne en ce moment : son numero dans la table du jeu. Le chemin de IS_PED_PERFORMING_MELEE_ACTION (0x4be73c0) : la tache 0x8B, puis son coup.
inline bool CoupEnCours(const Ref& ped, std::uint32_t& numero, bool& subi) {
    if (Essai().coup) return Essai().coup(ped, numero, subi);
    const std::uint64_t taches = Morceau(ped, 0x46);
    std::uint64_t gerant = 0, pile[32] = {}, coup = 0;
    std::int32_t rang = -1;
    if (!taches || !tables::Lire(taches + 0x650, gerant) || !gerant || !tables::Lire(gerant + 0x10, rang) || rang < 0 || rang > 7 ||
        !tables::Lire(gerant + 0x20 + 8u * static_cast<std::uint32_t>(rang), pile[0]) || !pile[0]) return false;
    for (int n = 1, vus = 0; n > 0 && vus < 64; ++vus) {
        const std::uint64_t tache = pile[--n];
        std::uint32_t genre = 0;
        std::int32_t enfants = 0;
        if (!tables::Lire(tache + 0xd0, genre) || !tables::Lire(tache + 0x68, enfants)) return false;
        if ((genre & 0x7FFu) == 0x8Bu) {
            std::uint8_t drapeau = 0;
            if (!tables::Lire(tache + 0x128, coup) || !coup || !tables::Lire(coup + 0x10, numero) || !numero || !tables::Lire(coup + 0x7D, drapeau)) return false;
            subi = (drapeau & 1u) != 0;
            return true;
        }
        for (std::int32_t k = 0; k < std::min<std::int32_t>(enfants, 8) && n < 32; ++k) {
            std::uint64_t enfant = 0;
            if (tables::Lire(tache + 0x20 + 8u * static_cast<std::uint32_t>(k), enfant) && enfant) pile[n++] = enfant;
        }
    }
    return false;
}
// Debout ou accroupi : ce que pose la fonction du jeu qui accroupit (0xa00f00), dans le morceau 0x2C. Deduit du programme, pas encore vu en jeu.
inline int AccroupiLu(const Ref& ped) {
    if (Essai().accroupi) return Essai().accroupi(ped);
    const std::uint64_t m = Morceau(ped, 0x2C);
    std::uint32_t etat = 0;
    return m && tables::Lire(m + 0x14, etat) && etat < 6 ? (etat == 1 || etat == 2 ? 1 : 0) : -1;
}

// ------------------------------------------------------------------ ce que je fais : le dire
inline bool Dire(Contexte& c, Quoi q, float cap, std::uint32_t cible = 0, std::uint32_t variante = 0, std::uint32_t detail = 0, const float* ou = nullptr, std::uint32_t numero = 0) {
    Memoire& g = G();
    ++g.bilan.faits;
    ++g.bilan.moi[q];
    if (c.temps_ms - g.fenetreA >= 1000u) g.fenetreA = c.temps_ms, g.fenetre = 0;
    if (++g.fenetre > 15u || !c.api || !c.api->envoyer_evenement) return false;  // personne ne fait quinze gestes par seconde
    if (!++g.suite) ++g.suite;
    Message m;
    m.quoi = q, m.cible = cible, m.variante = variante, m.detail = detail, m.suite = numero ? numero : g.suite, m.heure = c.temps_ms, m.cap = Cap360(cap);
    std::memcpy(m.pos, ou ? ou : c.etat[c.ma_place].pos, sizeof(m.pos));
    const HnhEvenement e = Ecrire(m, c.ma_place);
    if (c.api->envoyer_evenement(&e) < 0) return false;
    ++g.bilan.envoyes;
    return true;
}
// Mon etat, trente fois par seconde, juste avant de partir. Le jeu ne dit pas « il saute » pour un saut sur place : il monte, et il est en l'air.
inline void Completer(const Contexte& c, const Ref& moi, HnhEtat& e, bool monte) {
    if (!ModeStable()) return;
    Mien& m = G().moi;
    const std::uint32_t t = c.temps_ms;
    if (!Meme(m.qui, moi)) { m = Mien{}; m.qui = moi; }
    const float vz = e.vitesse[2], plat = std::hypot(e.vitesse[0], e.vitesse[1]);
    const std::uint32_t avant = m.connu ? m.lu : t;
    const bool aPied = (e.drapeaux & HNH_VIVANT) && !(e.drapeaux & (HNH_ENTRE | HNH_SORT | HNH_NAGE)) && !monte && !e.vehicule;
    const bool parti = m.connu && Plat(e.pos, m.pos) > 4.0f + plat * 0.002f * static_cast<float>(t - m.lu);  // deplace d'un coup par le jeu ou un menu
    if (!m.connu || !aPied || parti || m.chiffon || m.grimpe) m.enRepit = true, m.repit = t;
    else if (t - m.repit >= kSautRepit) m.enRepit = false;
    if (!m.connu || vz < 0.5f) m.auSol = t;  // un saut part d'un coup ; un ascenseur, lui, prend son temps
    if (m.connu && t - m.lu >= kTrouMs) m.trouA = t ? t : 1;
    if (m.enRepit) m.solA = 0;
    std::memcpy(m.pos, e.pos, sizeof(m.pos));
    m.lu = t;
    m.connu = true;
    bool saute = (e.drapeaux & HNH_SAUTE) && aPied;
    const bool enLAir = aPied && !m.enRepit && Sait(kFEnLAir) && A::IS_ENTITY_IN_AIR(moi);
    const bool trou = m.trouA && t - m.trouA < kTrouDit;
    // Un saut ne remonte jamais. Il retombait, ou touchait le sol, et le voila qui monte en l'air : c'en est un autre. Le menu peut ne pas avoir passe entre les
    // deux, ou avoir vu le premier en retard : le second passait alors pour sa suite, et personne ne le voyait (« vie », soiree 53).
    const bool encore = enLAir && m.solA && (m.enSaut || (m.sauta && t - m.sautA < 1500u)) && t - m.departA >= kSautEntre &&
                        (vz > kMonteEnLAir || (trou && (vz > kRemonte || (t - m.solA < kSolMs && e.pos[2] - m.solZ > kPlusHaut))));
    if (encore) m.enSaut = false;
    // Le menu n'a pas passe pendant que le saut partait (un trou d'un quart de seconde, hnh_passage.h) : il ne monte presque plus, mais il est en l'air, plus
    // haut que le sol qu'il vient de quitter. Tomber d'un bord, c'est etre plus bas.
    const bool apres = !saute && !m.enSaut && enLAir && trou && m.solA && t - m.solA < kSolMs && e.pos[2] - m.solZ > kPlusHaut;
    if (encore || (!saute && !m.enRepit && (apres || (vz > kMonteEnLAir && t - m.auSol < 600u)))) {
        saute = apres || (vz > kMonte && vz > plat && t - m.auSol < 400u) || enLAir;
        if (saute && !m.enSaut && ((Sait(kFChiffon) && A::IS_PED_RAGDOLL(moi)) || (Sait(kFGrimpe) && A::IS_PED_CLIMBING(moi)) || (Sait(kFFranchit) && A::IS_PED_VAULTING(moi)))) {
            saute = false;
            m.enRepit = true, m.repit = t;
        }
    }
    if (saute && !m.enSaut) m.enSaut = m.sauta = m.sautADire = true, m.sautA = t, m.departA = avant, m.envol = false, m.solA = 0;  // ce sol-la a servi : un seul saut
    else if (!saute && m.enSaut && t - m.sautA >= kSautRearme) m.enSaut = false;
    m.envol = m.envol || enLAir;
    // Le dernier sol ; ou, en l'air, le plus bas ou il soit redescendu. Pendant son elan, rien : c'est encore le sol qu'il quitte.
    if (aPied && !m.enRepit && (!m.enSaut || m.envol) && (vz < -0.5f || (!enLAir && vz < 0.5f))) {
        m.solZ = enLAir && m.solA ? std::min(m.solZ, e.pos[2]) : e.pos[2];
        m.solA = t ? t : 1;
    }
    if (m.enSaut && (saute || t - m.sautA < kSautTenu)) e.drapeaux |= HNH_SAUTE;
    // Accroupi : la memoire du jeu, ou sa tete, basse depuis un moment (Tour la lit). A terre ou en l'air, ce n'est pas la meme chose.
    if (!Montre(1) || !aPied || m.chiffon || m.enSaut || (e.drapeaux & HNH_TOMBE) || plat >= kVite) return;
    const bool tete = m.teteBasse && t - m.basDepuis >= 150u;
    const int lu = AccroupiLu(moi);
    if (lu != 1 || !m.teteDebout) m.menteA = t;
    else if (t - m.menteA >= 3000u) m.memoireFausse = true;  // sa tete est a sa hauteur debout depuis trois secondes : cette lecture ne vaut rien

    if (tete || (lu == 1 && !m.memoireFausse)) e.drapeaux |= HNH_ACCROUPI;
}
inline constexpr std::uint32_t kMolotov = 0x24B17070u;  // son bras se voit ; pas ses flammes, qui blesseraient ici une deuxieme fois
// Ce que j'ai lance : je le suis tant qu'il existe ; quand il disparait, l'explosion est la, et je cherche laquelle, quelques sortes par image.
inline void Lancer(Contexte& c, Mien& m, const HnhEtat& e, std::uint32_t t) {
    alignas(16) float ou[8] = {};
    const bool la = A::GET_COORDS_OF_PROJECTILE_TYPE_WITHIN_DISTANCE(m.qui, m.arme, 120.0f, shvi_p2u(ou), false, true);
    if (la && std::isfinite(ou[0]) && std::isfinite(ou[1]) && std::isfinite(ou[2])) {
        if (!m.vole) Dire(c, kLancer, e.cap, 0, kBrasLeve, m.arme);
        m.vole = true;
        m.voleA = t;
        std::memcpy(m.ou, ou, sizeof(m.ou));
    } else if (m.vole) {
        m.vole = false;
        if (Sait(kFExplosionLa) && t - m.voleA < 400u && m.arme != kMolotov) m.type = 0, m.explosionCherchee = t;
    }
}
inline void ChercherExplosion(Contexte& c, Mien& m, const HnhEtat& e, std::uint32_t t) {
    for (int k = 0; k < 14; ++k, ++m.type) {
        if (m.type > 82) {  // aucune : fumee, ou ramassee. Le tour recommence tant qu'elle peut encore paraitre
            m.type = t - m.explosionCherchee < 400u ? 0 : -1;
            return;
        }
        if (!A::IS_EXPLOSION_IN_SPHERE(m.type, Vec3{m.ou[0], m.ou[1], m.ou[2], 0.0f}, 5.0f)) continue;
        Dire(c, kLancer, e.cap, 0, kExplose, static_cast<std::uint32_t>(m.type) + 1u, m.ou);
        m.type = -1;
        return;
    }
}
inline void Interroger(Contexte& c, Mien& m, const HnhEtat& e, Question q, std::uint32_t t) {
    const Ref moi = m.qui;
    switch (q) {
        case kQCoup: {
            std::uint32_t numero = 0;
            bool subi = false;
            const bool enCoup = A::IS_PED_PERFORMING_MELEE_ACTION(moi, 0x8000, 0);  // le bit 15 : un coup quelconque
            const bool lu = enCoup && CoupEnCours(moi, numero, subi);
            if (enCoup && !G().lectureDite) {
                G().lectureDite = true;
                Noter("hnh_gestes1161 lecture coup=%s accroupi=%s", lu ? "oui" : "non", AccroupiLu(moi) >= 0 ? "oui" : "non");
            }
            if (enCoup && !subi && (!m.frappe || (lu && numero != m.coup))) {
                std::uint32_t cible = 0;
                bool aTerre = false;
                if (const Ref lui = Sait(kFCible) ? A::GET_MELEE_TARGET_FOR_PED(moi) : Ref{}; Quelquun(lui)) {
                    for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) if (p != c.ma_place && Meme(c.pantin[p], lui)) cible = p + 1;
                    aTerre = Sait(kFChiffon) && A::IS_PED_RAGDOLL(lui);
                }
                Dire(c, aTerre ? kPied : kPoing, e.cap, cible, 0, lu ? numero : 0);
            }
            m.frappe = enCoup && !subi;
            m.coup = m.frappe && lu ? numero : 0;
            return;
        }
        case kQMur: {
            const bool g = (Sait(kFGrimpe) && A::IS_PED_CLIMBING(moi)) || (Sait(kFFranchit) && A::IS_PED_VAULTING(moi));
            if (g && !m.grimpe) Dire(c, kFranchir, e.cap);
            m.grimpe = g;
            return;
        }
        case kQChiffon: {
            const bool r = A::IS_PED_RAGDOLL(moi);
            if (r && !m.chiffon) m.chiffonA = t;
            m.chiffon = r;
            if (r && !m.chiffonDit && t - m.chiffonA >= 250u) m.chiffonDit = true, Dire(c, kChute, e.cap, 0, kRenverse);
            if (!r && m.chiffonDit) m.chiffonDit = false, Dire(c, kChute, e.cap, 0, kReleve);
            return;
        }
        case kQRoule: {
            const bool r = A::GET_PED_IS_DOING_COMBAT_ROLL(moi);
            if (r && !m.roule) Dire(c, kRoulade, e.cap);
            m.roule = r;
            return;
        }
        case kQCouvert: {
            const bool r = A::GET_IS_TASK_ACTIVE(moi, 413);  // la couverture chez un personnage du jeu (VI:MP) ; chez un joueur, pas encore vu
            if (r != m.couvert) Dire(c, kCouverture, e.cap, 0, r ? 1u : 0u);
            m.couvert = r;
            return;
        }
        case kQLance: return Lancer(c, m, e, t);
        case kQTete: {
            if (m.os == -2) m.os = A::GET_ENTITY_BONE_INDEX_BY_NAME(moi, 0x34C53E77u);  // « skel_head »
            if (m.os < 0) return;
            const Vec3 la = A::GET_WORLD_POSITION_OF_ENTITY_BONE(moi, m.os);
            const float haut = la.z - e.pos[2];
            if (!std::isfinite(haut) || haut < -1.0f || haut > 2.0f || std::hypot(la.x - e.pos[0], la.y - e.pos[1]) > 2.0f) return;
            m.teteDebout = false;
            if (m.enSaut || m.chiffon || m.grimpe || m.frappe || (e.drapeaux & HNH_TOMBE)) { m.teteBasse = false; return; }
            if (m.debout <= 0.0f) { if (haut > 0.45f) m.debout = haut; return; }
            const bool basse = haut < m.debout - kTeteBasse;
            if (basse && !m.teteBasse) m.basDepuis = t;
            m.teteBasse = basse;
            m.teteDebout = std::fabs(haut - m.debout) < kTeteDebout;
            if (haut > m.debout - 0.2f) m.debout += (haut - m.debout) * (haut > m.debout ? 0.5f : 0.1f);
            return;
        }
        case kQuestions: return;
    }
}
inline bool SePose(const Mien& m, Question q) {
    switch (q) {
        case kQCoup: return Montre(2) && Sait(kFCoup);
        case kQMur: return Montre(2) && (Sait(kFGrimpe) || Sait(kFFranchit));
        case kQChiffon: return Sait(kFChiffon);
        case kQRoule: return Sait(kFRoule);
        case kQCouvert: return Montre(2) && Sait(kFTache);
        case kQLance: return Montre(2) && Sait(kFProjectile) && (m.lance || m.vole);
        case kQTete: return Montre(2) && Sait(kFOs) && Sait(kFPlaceOs);
        case kQuestions: break;
    }
    return false;
}
// Le bras d'une copie, ou le mien : le jeu le plie lui-meme vers un point (SET_IK_TARGET), image par image, et le ramene seul. Ni animation, ni ordre.
inline void Bras(const Ref& ped, const float ici[3], float cap, float devant, float cote, float haut) {
    if (!Sait(kFMain)) return;
    const float a = cap * 0.017453292f, x = -std::sin(a), y = std::cos(a);
    A::SET_IK_TARGET(ped, 4, Ref{}, -1, Vec3{ici[0] + x * devant + y * cote, ici[1] + y * devant - x * cote, ici[2] + haut, 0.0f}, 0, 80, 160);
}
inline void Saluer(const Ref& ped, const float ici[3], float cap, std::uint32_t t) { Bras(ped, ici, cap, 0.25f, 0.35f + 0.12f * std::sin(static_cast<float>(t % 6283u) * 0.012f), 0.75f); }
inline constexpr std::uint32_t kDureeChoix[kChoixDeTrop] = {0, 4000, 1600, 4000};
inline bool Jouer(const Ref& ped, std::uint32_t choix, std::uint32_t t) {
    Jalon(Morceau::kPantins, "geste choisi", t);
    if (choix == kMainsEnLAir && Sait(kFMains)) A::TASK_HANDS_UP(ped, static_cast<std::int32_t>(kDureeChoix[choix]), Ref{}, -1, 0);
    else if (choix == kPeur && Sait(kFPeur)) A::TASK_COWER(ped, static_cast<std::int32_t>(kDureeChoix[choix]), Ref{}, 0);
    else return choix == kSaluer && Sait(kFMain);
    return true;
}
// Pour la page F4 : je leve les mains, je salue, je me recroqueville, et les autres le voient. Faux : pas maintenant (en voiture, en l'air, a terre...).
inline bool Choisir(Contexte& c, std::uint32_t choix) {
    if (!Montre(1) || !choix || choix >= kChoixDeTrop || !c.api || c.ma_place >= HNH_JOUEURS) return false;
    const HnhEtat& e = c.etat[c.ma_place];
    Mien& m = G().moi;
    if (!Quelquun(c.moi) || !Meme(c.moi, m.qui) || !(e.drapeaux & HNH_VIVANT) || e.vehicule || c.assis[c.ma_place] || m.chiffon || m.grimpe || m.enSaut ||
        (e.drapeaux & (HNH_ENTRE | HNH_SORT | HNH_NAGE | HNH_TOMBE | HNH_SAUTE | HNH_EN_MISSION | HNH_TIRE | HNH_FRAPPE)) || !Jouer(c.moi, choix, c.temps_ms)) return false;
    m.choix = choix;
    m.choixJusqua = c.temps_ms + kDureeChoix[choix];
    Dire(c, kChoisi, e.cap, 0, 0, 0, nullptr, choix);
    return true;
}

// ------------------------------------------------------------------ ce que disent les autres
inline void Oter(Vers& v, int k) {  // celui-la quitte la file
    for (int i = k + 1; i < v.n; ++i) v.file[i - 1] = v.file[i];
    --v.n;
    v.tourne = false;
}
// Un geste recu finit dans un seul compte : montre, perdu pour une raison, refuse, ou fin.
inline void Montrer(std::uint32_t quoi) { ++G().bilan.montres, ++G().bilan.eux[quoi], ++G().periode.montres; }
inline void Compter(Perte p) {
    if (p == kPasDeCopie) ++G().bilan.refuses, ++G().periode.refuses;
    else ++G().bilan.oublies, ++G().periode.pertes[p];
}
inline void Perdre(Vers& v, Perte p, int k = 0) { Compter(p), Oter(v, k); }
inline Raisons Periode() { return std::exchange(G().periode, Raisons{}); }
// Un geste deplace-t-il lui-meme la copie de ce joueur ? Alors rien d'autre ne la deplace. Un coup, un salut, une recharge : non, elle glisse avec lui.
inline bool Tient(std::uint32_t p) {
    if (p >= HNH_JOUEURS) return false;
    const Vers& v = G().vers[p];
    return v.pivote || (v.actif && (v.cours.quoi == kFranchir || v.cours.quoi == kChute || v.cours.quoi == kCouverture));
}
// Depuis combien de temps l'a-t-il fait ? Nos horloges n'ont rien de commun : le plus petit ecart vu vaut « a l'instant ».
inline std::uint32_t Age(Vers& v, std::uint32_t heure, std::uint32_t t) {
    const std::uint32_t ecart = t - heure;
    if (v.reference && t - v.neufA >= 120000u) {
        if (v.aNeuf) v.ecart = v.neuf;
        v.aNeuf = false, v.neufA = t;
    } else if (!v.reference) v.aNeuf = false, v.neufA = t;
    if (!v.aNeuf || static_cast<std::int32_t>(ecart - v.neuf) < 0) v.aNeuf = true, v.neuf = ecart;
    if (!v.reference || static_cast<std::int32_t>(ecart - v.ecart) < 0) { v.reference = true; v.ecart = ecart; v.tard = false; return 0; }
    const std::uint32_t age = ecart - v.ecart;
    if (age <= kPerime) { v.tard = false; return age; }
    // Deux gestes de suite en retard d'autant : ce n'est pas du retard, son horloge a saute.
    const bool pareil = v.tard && t - v.tardA >= 400u && std::abs(static_cast<std::int32_t>(ecart - v.ecartTard)) < 200;
    v.tard = !pareil;
    v.tardA = t;
    v.ecartTard = ecart;
    if (!pareil) return age;
    v.ecart = ecart;
    return 0;
}
// Vrai : c'etait un geste, personne d'autre n'a a le lire.
inline bool Evenement(Contexte& c, const HnhEvenement& ev) {
    Memoire& g = G();
    if ((ev.sorte == HNH_EV_ARRIVEE || ev.sorte == HNH_EV_DEPART) && ev.de < HNH_JOUEURS) {
        if (ev.de != c.ma_place) g.vers[ev.de] = Vers{};
        return false;
    }
    if (ev.sorte != HNH_EV_MESSAGE || (ev.numero & 0xFFFF0000u) != kFamille) return false;
    if (!ModeStable() || ev.de >= HNH_JOUEURS || ev.de == c.ma_place || !(c.presents >> ev.de & 1u)) return true;
    ++g.bilan.recus;
    ++g.periode.recus;
    Recu r;
    if (!Lire(ev, r)) { Compter(kPasDeCopie); return true; }
    Vers& v = g.vers[ev.de];
    const std::uint32_t t = c.temps_ms;
    if (r.quoi != kChoisi) {
        if (v.connu && static_cast<std::int32_t>(r.suite - v.suite) <= 0) { Compter(kPasDeCopie); return true; }  // deja vu
        v.connu = true;
        v.suite = r.suite;
        v.combien += v.combien < 255;
    }
    // Apres un chargement, tout ce qui attendait arrive en quelques images. Avec une reference, l'age le dit ; sans, il n'y a qu'a ne pas y croire.
    const bool sans = !v.reference && (g.enReveil || (g.commence && t - g.t > 1000u));
    std::uint32_t age = Age(v, r.heure, t);
    if (sans) v.reference = false, age = kPerime + 1u;
    r.quand = t - age;
    if ((r.quoi == kChute && r.variante == kReleve) || (r.quoi == kCouverture && !r.variante)) {
        // Il se releve, il sort de sa couverture : cela termine un geste, meme en retard. S'il attendait encore, il n'a plus lieu d'etre.
        bool utile = v.actif && v.cours.quoi == r.quoi;
        if (utile) v.dureeMax = 0;
        for (int k = v.n - 1; k >= 0; --k) if (v.file[k].quoi == r.quoi) Perdre(v, v.file[k].cause, k);
        if (utile) ++g.bilan.montres, ++g.periode.montres;
        else ++g.bilan.fins, ++g.periode.fins;
        return true;
    }
    if (age > (r.quoi == kPoing || r.quoi == kPied ? kCoupPerime : kPerime)) { Compter(kTard); return true; }
    if (r.quoi == kLancer && r.variante == kExplose) {
        // Le bruit et l'eclair, a l'endroit ou elle a eclate chez lui, sans aucun degat (echelle zero) : les blessures passent par HNH_EV_DEGATS.
        if (!Montre(2) || !Sait(kFExploser) || !Quelquun(c.moi) || r.detail < 1u || r.detail > 83u || (v.explosionA && t - v.explosionA < 250u)) { Compter(kPasDeCopie); return true; }
        v.explosionA = t ? t : 1;
        Jalon(Morceau::kCombat, "explosion montree", t);
        A::ADD_EXPLOSION(Vec3{r.pos[0], r.pos[1], r.pos[2], 0.0f}, static_cast<std::int32_t>(r.detail) - 1, 0.0f, true, false, 0.3f);
        Montrer(kLancer);
        return true;
    }
    if (!Montre(r.quoi == kSaut ? 0 : r.quoi == kRoulade || r.quoi == kChoisi || (r.quoi == kChute && r.variante == kRenverse) ? 1 : 2)) { Compter(kPasDeCopie); return true; }
    if (v.n == static_cast<int>(std::size(v.file))) Perdre(v, v.file[0].cause == kPasDeCopie ? kPlein : v.file[0].cause);
    v.file[v.n++] = r;
    if (r.quoi == kPoing || r.quoi == kPied) v.frappa = true, v.frappeA = t;
    return true;
}
// Pour « combat » : ce joueur donne un coup qui se voit deja. Son bras n'a pas a se tendre en plus, ni son corps a se tourner.
inline bool Frappe(std::uint32_t p, std::uint32_t t) {
    return p < HNH_JOUEURS && G().vers[p].frappa && t - G().vers[p].frappeA < 1200u;
}

// ------------------------------------------------------------------ ce que montre une copie
// Une copie qui frappe ne doit blesser personne. Le jeu multiplie les coups de ses personnages par un seul nombre (0x3ba551b) : zero le temps du geste.
inline void SansDegats(std::uint32_t t, std::uint32_t duree) {
    Memoire& g = G();
    if (!g.sansDegats) {
        static const std::uint64_t ou = tables::Designe(0x3ba551c, 0xFA5905, 0x6dd58b8);
        float avant = 1.0f;
        g.degats = ou && tables::Lire(ou, avant) && std::isfinite(avant) && avant > 0.0f && avant <= 100.0f ? avant : 1.0f;
        g.sansDegats = true;
        A::SET_AI_MELEE_WEAPON_DAMAGE_MODIFIER(0.0f);
    }
    g.degatsJusqua = t + duree;
}
inline void RendreDegats() {
    Memoire& g = G();
    if (!g.sansDegats) return;
    g.sansDegats = false;
    if (g.degats == 1.0f && Sait(kFDegatsRendre)) A::RESET_AI_MELEE_WEAPON_DAMAGE_MODIFIER();
    else A::SET_AI_MELEE_WEAPON_DAMAGE_MODIFIER(g.degats);
}
// A chaque image, et encore apres la partie : le corps d'un ami y reste un instant, cache, parfois au milieu d'un coup. Vrai : ils ne sont pas encore rendus.
inline bool FinirDegats(std::uint32_t t) {
    if (G().sansDegats && static_cast<std::int32_t>(t - G().degatsJusqua) >= 0) RendreDegats();
    return G().sansDegats;
}
// Le meme coup, sur place, sans cible : le jeu le joue tout de suite. Un bloc de 0x54 octets, lu pendant l'appel seulement (0x37c0750).
inline void Frapper(const Ref& ped, std::uint32_t coup, std::uint32_t t) {
    alignas(16) std::uint8_t bloc[0x80] = {};
    std::memcpy(bloc, &ped, 16);
    bloc[0x21] = 1;
    std::memcpy(bloc + 0x24, &coup, 4);
    SansDegats(t, kCoupMax + 200u);
    Jalon(Morceau::kCombat, "coup refait", t);
    shvi::invoke<void>(shvi::sdk::EngineHash("TASK_PUT_PED_DIRECTLY_INTO_MELEE"), shvi_p2u(bloc));
}
// Vider son chargeur, puis lui dire de recharger. L'arme se designe par une cle que le jeu ecrit lui-meme ; un nom d'arme a la place le fige (VI:MP).
inline bool Recharger(const Ref& ped, std::uint32_t t) {
    if (!Sait(kFGuid) || !Sait(kFChargeur) || !Sait(kFRecharger)) return false;
    alignas(16) std::uint64_t cle[8] = {};
    Jalon(Morceau::kPantins, "recharger copie", t);
    if (!(shvi::invoke<std::uint64_t>(shvi::sdk::EngineHash("GET_PED_WEAPON_GUID_AT_ATTACH_POINT"), ped.lo, ped.hi, shvi_p2u(cle), 0, false) & 0xFFu) || !(cle[0] | cle[1])) return false;
    shvi::invoke<std::uint64_t>(shvi::sdk::EngineHash("SET_AMMO_IN_CLIP"), ped.lo, ped.hi, shvi_p2u(cle), 0);
    A::TASK_RELOAD_WEAPON(ped, true);
    return true;
}
// Accroupi : un etat du personnage, pas une tache ; il marche et vise en meme temps. Redit quand le jeu l'a perdu, et souvent pendant qu'il vise.
template <class F> inline void Accroupir(Vers& v, const Ref& ped, const HnhEtat& e, std::uint32_t t, F&& dehors) {
    const bool veut = Montre(1) && (((e.drapeaux & HNH_ACCROUPI) && std::hypot(e.vitesse[0], e.vitesse[1]) < kVite + 0.5f) || (v.basJusqua && static_cast<std::int32_t>(v.basJusqua - t) > 0));
    if (!veut) v.basJusqua = 0;
    if ((!veut && !v.estBas) || !Sait(kFAccroupir)) return;
    if (veut == v.estBas) {
        if (t - v.basDitA < ((e.drapeaux & HNH_VISE) ? 100u : 500u)) return;
        v.basDitA = t;
        if (!(e.drapeaux & HNH_VISE) && AccroupiLu(ped) == 1) return;  // il l'est toujours
        if (!dehors()) return;
    } else {
        if (!dehors()) return;
        Jalon(Morceau::kPantins, veut ? "accroupir" : "se redresser", t);
    }
    v.estBas = veut;
    v.basDitA = t;
    shvi::nativedb::PED::_0xD1E1C64DF6DEA04F(ped, veut ? 1 : 0, false);
}
// Juste avant que « pantins » ne decide. Un saut annonce part tout de suite ; l'etat, qui a cent millisecondes de retard, le redit ensuite : une fois suffit.
template <class M> inline void Devancer(const Contexte& c, std::uint32_t p, HnhEtat& e, M& m) {
    Vers& v = G().vers[p];
    const std::uint32_t t = c.temps_ms;
    v.sautDemande = false;
    // 1.17 : un geste qui attend encore sa place (un mur, un bord) ne retient pas le saut qui le suit.
    const auto premier = [&v] {
        int k = 0;
        while (k < v.n && v.file[k].quoi != kSaut && v.file[k].cause != kPasDeCopie) ++k;
        return k < v.n && v.file[k].quoi == kSaut ? k : -1;
    };
    int k = premier();
    // L'etat est arrive avant lui : ce saut est deja montre. Mais pas si le saut montre etait celui d'un autre message : il en a fait deux. Deux sauts sont a
    // sept cents millisecondes au moins ; et tant que peu de messages sont venus de lui, l'heure d'un message en retard n'est pas encore sure.
    if (const std::int32_t marge = v.combien < 6 ? 1200 : 500; k >= 0 && m.aSaute && static_cast<std::int32_t>(m.saut - v.file[k].quand) > -marge && !(v.sauta && v.sautA == m.saut)) {
        v.sauta = true;
        v.sautA = m.saut;
        Montrer(kSaut);
        Oter(v, k);
        k = premier();
    }
    if (k >= 0 && !(e.drapeaux & HNH_NAGE)) {
        v.file[k].cause = kOccupe;
        v.saut = k;
        // Le saut d'avant s'est montre en retard : sa copie est encore en l'air, et un second ordre s'y perdrait. Il part quand elle touche le sol.
        const bool pret = !m.aSaute || t - m.saut >= kSautRearme + 200u ||
                          (t - m.saut >= kSautRearme - 100u && !(Quelquun(v.ped) && Sait(kFEnLAir) && A::IS_ENTITY_IN_AIR(v.ped)));
        if (pret && (!v.actif || t - v.debut >= 250u)) {
            e.drapeaux |= HNH_SAUTE;
            m.sautait = m.aSaute = false;
            v.sautDemande = true;
        }
    } else if (v.sauta && t - v.sautA < kDejaMontre && (e.drapeaux & HNH_SAUTE)) m.sautait = true;
}
inline void Finir(Vers& v) { v.actif = false; v.cours = Recu{}; }
// Le geste en tete de file peut-il partir ? S'il part, il quitte la file, et tient la copie s'il a une duree.
enum class Depart : std::uint8_t { kAttend, kParti, kPerdu };
inline Depart Commencer(const Contexte& c, Vers& v, int k, const Ref& ped, const HnhEtat& e, const float ici[3], float cap, bool immobile, bool arme, std::uint32_t t, float dt) {
    Recu r = v.file[k];
    const auto attendre = [&](Perte p) { v.file[k].cause = p; return Depart::kAttend; };
    const auto perdre = [&] { Perdre(v, kPasDeCopie, k); return Depart::kPerdu; };
    const float loin = Plat(ici, r.pos);
    std::uint32_t duree = 0;  // zero : rien ne tient la copie
    float vers = r.cap;
    if (r.cible && r.cible <= HNH_JOUEURS && (c.presents >> (r.cible - 1) & 1u)) {  // vers la cible telle qu'elle est ici
        const float* la = c.etat[r.cible - 1].pos;
        if (Plat(la, ici) > 0.3f && Plat(la, ici) < 6.0f) vers = std::atan2(-(la[0] - ici[0]), la[1] - ici[1]) * 57.29578f;
    }
    const auto tourner = [&](float marge) {  // de travers : un quart de seconde pour se tourner, pas plus
        const float a = std::remainder(vers - cap, 360.0f), pas = placement::kTourneVite * dt;
        if (std::fabs(a) <= marge) return false;
        if (placement::Glisse() && shvi::native_exists("SET_ENTITY_HEADING")) {  // 1.17 : tout de suite, sans un ordre qui coupe sa marche
            placement::Orienter(ped, cap + std::clamp(a, -pas, pas));
            return v.pivote = std::fabs(a) - pas > marge;
        }
        if (!Sait(kFTourner)) return false;
        if (!v.tourne) {
            v.tourne = true;
            v.redit = t;
            const float a = vers * 0.017453292f;
            A::TASK_TURN_PED_TO_FACE_COORD(ped, Vec3{ici[0] - std::sin(a) * 5.0f, ici[1] + std::cos(a) * 5.0f, ici[2], 0.0f}, 250);
        }
        return t - v.redit < 250u;
    };
    switch (r.quoi) {
        case kPoing: case kPied:
            if (loin > kPresCoup && (!placement::Glisse() || t - r.quand < 300u)) return attendre(kTropLoin);  // 1.17 : sa copie n'arrive pas a temps ? Elle frappe la ou elle est
            if (tourner(35.0f)) return attendre(kDeTravers);
            if (r.detail && Sait(kFMettreCoup) && Sait(kFDegats)) duree = kCoupMax, Frapper(ped, r.detail, t);
            else if (Sait(kFMain)) duree = 120, r.detail = 0, Jalon(Morceau::kCombat, "bras tendu", t);
            else return perdre();
            break;
        case kFranchir:
            if (!Sait(kFGrimper)) return perdre();
            if (loin > (placement::Glisse() && t - r.quand < 300u ? kPiedDuMur : kPresMur)) return attendre(kTropLoin);
            vers = r.cap;
            if (placement::Glisse() ? tourner(12.0f) : EcartDeCap(r.cap, cap) > 40.0f) return attendre(kDeTravers);
            duree = 3000;
            Jalon(Morceau::kPantins, "franchir", t);
            A::TASK_CLIMB(ped, false);
            break;
        case kRoulade: v.basJusqua = t + 650u; break;  // pas d'ordre public pour rouler : il se baisse et continue de courir
        case kCouverture:
            if (!Sait(kFCouvrir)) return perdre();
            if (loin > 1.5f) return attendre(kTropLoin);
            duree = 60000;
            Jalon(Morceau::kPantins, "couverture", t);
            A::TASK_PUT_PED_DIRECTLY_INTO_COVER(ped, Vec3{r.pos[0], r.pos[1], r.pos[2], 0.0f}, -1, false, 0.5f, false, false, 0, false, false, false);
            break;
        case kChute:
            if (r.variante == kVide) {  // il est tombe du bord : la copie, au meme bord et dans le meme sens, saute dans le vide
                if (loin > 2.5f || std::fabs(ici[2] - r.pos[2]) > 1.5f) return attendre(kTropLoin);
                vers = r.cap;
                if (placement::Glisse() ? tourner(30.0f) : EcartDeCap(r.cap, cap) > 45.0f) return attendre(kDeTravers);
                duree = 2500;
                Jalon(Morceau::kPantins, "tomber du bord", t);
                A::TASK_JUMP(ped, true);
            } else if (Montre(2) && Sait(kFAssommer)) {  // toujours sans chiffon : le jeu le couche par son animation
                duree = 12000;
                Jalon(Morceau::kPantins, "renverse", t);
                A::TASK_KNOCKED_OUT(ped, 12000, false);
            } else v.basJusqua = t + 1500u;
            break;
        case kRecharge:
            if (!immobile || !arme || (e.drapeaux & (HNH_VISE | HNH_TIRE))) return attendre(kBouge);
            if (!Recharger(ped, t)) return perdre();
            duree = 3000;
            break;
        case kChoisi:
            if (!immobile) return attendre(kBouge);
            if (!Jouer(ped, r.suite, t)) return perdre();
            duree = kDureeChoix[r.suite];
            break;
        case kLancer: duree = 260; Jalon(Morceau::kCombat, "bras leve", t); break;
        default: return perdre();
    }
    Montrer(r.quoi);
    Oter(v, k);
    if (!duree) return Depart::kParti;
    v.cours = r;
    v.actif = true;
    v.joue = false;
    v.essais = 0;
    v.debut = v.redit = v.verifie = t;
    v.dureeMax = duree;
    return Depart::kParti;
}
// Ces gestes-la n'ont pas d'ordre qui les lance : un bras ne se tend que pendant nos passages.
inline bool ParLeBras(const Recu& r) { return r.quoi == kLancer || ((r.quoi == kPoing || r.quoi == kPied) && !r.detail); }
// Le geste en cours, une image de plus. Faux : il est fini, la marche reprend.
inline bool Continuer(Vers& v, const Ref& ped, const HnhEtat& e, const float ici[3], float cap, std::uint32_t t) {
    // Leur temps se compte donc de la premiere image ou le bras se tend. Le menu peut se taire un quart de seconde (hnh_passage.h) : si c'etait juste apres
    // « Commencer », le coup etait fini avant d'avoir ete montre.
    if (!v.joue && ParLeBras(v.cours)) {
        if (t - v.cours.quand > kPerime) {  // trop vieux : oublie, et pas compte comme montre
            Memoire& g = G();
            --g.bilan.montres, --g.bilan.eux[v.cours.quoi];
            if (g.periode.montres) --g.periode.montres;
            Compter(kTard);
            return false;
        }
        v.joue = true;
        v.debut = t;
    }
    const std::uint32_t depuis = t - v.debut;
    const float loin = Plat(ici, e.pos), allure = std::hypot(e.vitesse[0], e.vitesse[1]);
    if (depuis >= v.dureeMax) {
        if (v.dureeMax || v.cours.quoi != kChute || v.cours.variante != kRenverse) return false;
        if (Sait(kFReveiller)) A::_TASK_KNOCKED_OUT_SET_DURATION(ped, 0);  // il se releve : le jeu le remet debout, et il a son temps pour le faire
        v.dureeMax = depuis + 900u;
        return true;
    }
    const bool verifier = t - v.verifie >= 100u;
    if (verifier) v.verifie = t;
    switch (v.cours.quoi) {
        case kPoing: case kPied:
            if (!v.cours.detail) { Bras(ped, ici, cap, 0.5f, 0.1f, 0.45f); return true; }
            if (loin > 4.0f) return depuis < kCoupMin;  // il est deja reparti : la copie le suit
            if (!Sait(kFCoup)) return depuis < 700u;
            if (!verifier) return true;
            if (A::IS_PED_PERFORMING_MELEE_ACTION(ped, 0, v.cours.detail)) { v.joue = true; return true; }
            if (v.joue) return A::IS_PED_PERFORMING_MELEE_ACTION(ped, 0x8000, 0);  // le jeu l'a enchaine sur sa suite : il la finit
            if (t - v.redit < kCoupRedire) return true;
            if (++v.essais >= kCoupEssais || depuis > kCoupPerime) return false;
            v.redit = t;
            Frapper(ped, v.cours.detail, t);
            return true;
        case kFranchir:
            if (depuis < 250u || !verifier) return true;
            return (Sait(kFGrimpe) && A::IS_PED_CLIMBING(ped)) || (Sait(kFFranchit) && A::IS_PED_VAULTING(ped));
        case kCouverture:
            if ((e.drapeaux & (HNH_VISE | HNH_TIRE | HNH_COURT | HNH_SPRINTE | HNH_SAUTE)) || Plat(v.cours.pos, e.pos) > 2.5f) return false;
            return depuis < 800u || !verifier || !Sait(kFTache) || A::GET_IS_TASK_ACTIVE(ped, 413);  // pas de mur ici : il n'attend pas pour rien
        case kChute:
            if (v.cours.variante == kVide) return depuis < 400u || !verifier || (Sait(kFEnLAir) && A::IS_ENTITY_IN_AIR(ped));
            return !(depuis > 1500u && allure > 1.5f && (e.drapeaux & (HNH_MARCHE | HNH_COURT | HNH_SPRINTE)));  // debout la-bas : la fin s'est perdue
        case kRecharge:
            if (allure > 0.7f || (e.drapeaux & (HNH_VISE | HNH_TIRE))) return false;
            return depuis < 400u || !verifier || !Sait(kFRecharge) || A::IS_PED_RELOADING(ped);
        case kChoisi:
            if (allure > 0.7f || (e.drapeaux & (HNH_VISE | HNH_TIRE | HNH_SAUTE))) return false;
            if (v.cours.suite == kSaluer) Saluer(ped, ici, cap, t);
            return true;
        case kLancer: Bras(ped, ici, cap, depuis < 120u ? 0.1f : 0.6f, 0.2f, depuis < 120u ? 0.8f : 0.5f); return true;
        default: return false;
    }
}
// Juste avant que « pantins » ne donne son ordre. Vrai : un geste tient la copie, elle ne recoit rien d'autre a cette image.
// `sauter`, `mourir`, `immobile` : ce que « pantins » vient de decider ; `arme` : elle a en main l'arme du joueur ; `porte` : encore assise, ou a une
// portiere, meme si le joueur est deja dehors. Cette question-la n'est posee que lorsqu'un ordre va partir.
inline bool Suivre(const Contexte& c, std::uint32_t p, const Ref& ped, const HnhEtat& e, const float ici[3], float cap, bool sauter, bool mourir, bool immobile, bool arme, bool (*porte)(const Ref&)) {
    if (!ModeStable() || p >= HNH_JOUEURS) return false;
    Vers& v = G().vers[p];
    const std::uint32_t t = c.temps_ms;
    const float dt = static_cast<float>(std::clamp(t - std::exchange(v.vuA, t), 1u, 125u)) / 1000.0f;
    v.pivote = false;
    if (!Meme(v.ped, ped)) {  // un corps neuf : debout, et rien en cours
        v.ped = ped;
        v.estBas = false;
        Finir(v);
    }
    if (std::exchange(v.sautDemande, false) && sauter) {
        v.sauta = true;
        v.sautA = t;
        if (v.saut < v.n && v.file[v.saut].quoi == kSaut) Montrer(kSaut), Oter(v, v.saut);
    }
    if (mourir) {
        while (v.n) Perdre(v, kMort);
        Finir(v);
        return false;
    }
    const auto dehors = [&] { return !porte || !porte(ped); };
    Accroupir(v, ped, e, t, dehors);
    if (sauter) { Finir(v); return false; }
    if (v.actif && !Continuer(v, ped, e, ici, cap, t)) Finir(v);
    // Un geste en chasse un autre des qu'il s'est vu. Escalader, tomber : jusqu'au bout.
    const bool libre = !v.actif || (v.cours.quoi != kFranchir && v.cours.quoi != kChute && t - v.debut >= 250u);
    // 1.17 : dans l'ordre ; mais celui qui attend sa place, ou que la copie s'arrete, ne retient pas les suivants. Un saut, lui, part par Devancer.
    if (!libre) { for (int k = 0; k < v.n; ++k) if (v.file[k].cause == kPasDeCopie && v.file[k].quoi != kSaut) v.file[k].cause = kOccupe; }
    else if (v.n && (v.file[0].quoi != kSaut || v.file[0].cause != kPasDeCopie) && dehors())
        for (int k = 0; k < v.n;) {
            if (v.file[k].quoi == kSaut) { if (v.file[k].cause == kPasDeCopie) break; ++k; continue; }
            const Depart d = Commencer(c, v, k, ped, e, ici, cap, immobile, arme, t, dt);
            if (d == Depart::kParti) break;
            if (d != Depart::kAttend) continue;
            if (v.pivote || v.tourne) break;  // il se tourne pour celui-la
            ++k;
        }
    return v.actif || v.tourne || v.pivote;
}

// ------------------------------------------------------------------ chaque image
inline void DireLeBilan(std::uint32_t t) {
    Memoire& g = G();
    const Bilan& b = g.bilan;
    if (g.bilanA && t - g.bilanA < 10000u) return;
    const unsigned somme = b.faits + b.envoyes + b.recus + b.montres + b.oublies + b.refuses + b.fins;
    if (somme == g.bilanDit) return;
    g.bilanDit = somme;
    g.bilanA = t ? t : 1;
    char genres[90] = {};  // geste:faits par moi/montres ici
    std::size_t n = 0;
    for (std::uint32_t k = 1; k < kGestes; ++k)
        if ((b.moi[k] || b.eux[k]) && n + 12 < sizeof(genres))
            n += static_cast<std::size_t>(std::snprintf(genres + n, sizeof(genres) - n, "%s%u:%u/%u", n ? "," : "", static_cast<unsigned>(k), std::min(b.moi[k], 999u), std::min(b.eux[k], 999u)));
    Noter("hnh_gestes1161 faits=%u envoyes=%u recus=%u montres=%u oublies=%u refuses=%u genres=%s", b.faits, b.envoyes, b.recus, b.montres, b.oublies, b.refuses, genres);
}
inline void Tour(Contexte& c) {
    if (!ModeStable()) return;
    Memoire& g = G();
    const std::uint32_t t = c.temps_ms, passe = t - g.t;
    if (g.commence && passe > 1000u) g.enReveil = true, g.reveil = t;
    else if (t - g.reveil > 700u) g.enReveil = false;
    g.t = t;
    g.commence = true;
    FinirDegats(t);
    for (Vers& v : g.vers)
        for (int k = v.n - 1; k >= 0; --k)
            if (t - v.file[k].quand > (v.file[k].quoi == kPoing || v.file[k].quoi == kPied ? kCoupPerime : kPerime)) Perdre(v, v.file[k].cause, k);
    Mien& m = g.moi;
    const HnhEtat& e = c.etat[c.ma_place];
    if (!m.connu || !Meme(m.qui, c.moi) || !c.api || !c.api->envoyer_evenement) return DireLeBilan(t);
    if (std::exchange(m.sautADire, false)) Dire(c, kSaut, e.cap);
    if (!(e.drapeaux & HNH_VIVANT) || e.vehicule || c.assis[c.ma_place] || (e.drapeaux & (HNH_ENTRE | HNH_SORT)) || !Montre(1)) {
        m.frappe = m.grimpe = m.chiffon = m.roule = m.tombe = m.recharge = m.teteBasse = m.teteDebout = false;
        if (std::exchange(m.chiffonDit, false)) Dire(c, kChute, e.cap, 0, kReleve);
        if (std::exchange(m.couvert, false)) Dire(c, kCouverture, e.cap, 0, 0);
        return DireLeBilan(t);
    }
    // Deja dans mon etat : la recharge, et le vide sous mes pieds quand je n'ai pas saute.
    const bool recharge = Montre(2) && (e.drapeaux & HNH_RECHARGE), tombe = Montre(2) && (e.drapeaux & HNH_TOMBE) && e.vitesse[2] < -2.0f && !m.chiffon && !m.grimpe;
    if (recharge && !m.recharge && std::hypot(e.vitesse[0], e.vitesse[1]) <= 0.7f) Dire(c, kRecharge, e.cap);  // en marchant : rien, la copie marche deja
    if (tombe && !m.tombe && !(m.sauta && t - m.sautA < 1500u)) Dire(c, kChute, e.cap, 0, kVide);
    m.recharge = recharge;
    m.tombe = tombe;
    if (e.arme != m.arme && !m.vole) m.arme = e.arme, m.lance = Montre(2) && e.arme && Sait(kFLance) && A::_IS_WEAPON_THROWABLE(e.arme);
    if (m.type >= 0) ChercherExplosion(c, m, e, t);
    if (m.choix == kSaluer && static_cast<std::int32_t>(m.choixJusqua - t) > 0) Saluer(c.moi, e.pos, e.cap, t);
    // Une question par image, la plus en retard ; deux quand le jeu est lent.
    for (int fois = passe > 25u ? 2 : 1; fois > 0; --fois) {
        int choisie = -1;
        std::uint32_t retard = 0;
        for (int q = 0; q < kQuestions; ++q) {
            const std::uint32_t r = std::min(t - m.faitA[q], 60000u) * 16u / kPeriode[q];
            if (r >= 16u && r > retard && SePose(m, static_cast<Question>(q))) choisie = q, retard = r;
        }
        if (choisie < 0) break;
        m.faitA[choisie] = t;
        Interroger(c, m, e, static_cast<Question>(choisie), t);
    }
    DireLeBilan(t);
}
inline void ToutRetirer() {
    Memoire& g = G();
    for (Vers& v : g.vers) v = Vers{};
    g.moi = Mien{};
    std::memset(g.su, 0, sizeof(g.su));  // la prochaine partie redemande ce que le jeu sait faire
    g.lectureDite = false;  // commence reste : apres un chargement, c'est a g.t que se voit le temps perdu ; et les coups des passants attendent FinirDegats
}

}  // namespace hnh_online::gestes
