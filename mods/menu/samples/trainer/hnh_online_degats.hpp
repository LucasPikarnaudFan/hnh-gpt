// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : les degats et l'etat d'une voiture, un seul codage pour les voitures des joueurs (hnh_online_vehicules.hpp) et celles de la
// foule (hnh_online_circulation.hpp). Famille HD, charte 1161, section 4.
//
// Celui qui fait foi LIT sa voiture (Lire), garde ce qu'il a deja dit, et envoie la difference (Ecarts) : quelques messages de 49 octets, au
// moment ou ca change, rien le reste du temps. A un arrivant il redit tout : Ecarts depuis une voiture neuve (Etat{}).
// Les autres rangent chaque message dans l'etat voulu (Ranger), puis POSENT la difference sur leur copie (Poser), un ordre ou deux par image.
// Rien ne se pose deux fois : un message en double, ou en retard, ne casse rien de plus.
//
// Lu dans le programme du jeu 1.0.2.1 (1794606036), hors jeu :
//   - pneus et vitres : le numero sert d'indice dans une table SANS controle (0x66cea50, 8 cases ; 0x66cea70, 12 cases). Un numero venu du reseau
//     se borne donc ici, deux fois : a la lecture du message et avant l'ordre ;
//   - portes : cherchees par leur numero ; absente ou deja arrachee, l'ordre ne fait rien (0x4a9e090, 0x99b8c0) ;
//   - carrosserie, moteur, reservoir : la sante posee est 1 moins l'usure, elle remplace l'ancienne, elle ne s'ajoute pas (0x5b3b140, 0x205bbe0) ;
//   - la fumee et le feu du moteur viennent de son usure : la meme sante donne la meme fumee, et le feu au meme palier ;
//   - aucune fonction du jeu ne plie la tole a un endroit choisi : la bosse exacte reste a chacun (missions\rendus\degats.md).
#pragma once
#include "hnh_online_api.h"

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <shvi/natives_full.hpp>
#include <shvi/shvi.hpp>
#include <string_view>

namespace hnh_online::degats {

// ---- le codage : aucune fonction du jeu ici

inline constexpr std::uint32_t kFamille = 0x4844u;         // 'HD'
inline constexpr std::uint64_t kFoule = 1ull << 63;        // dans `a` : une voiture de la foule, pas celle d'un joueur
inline constexpr int kRoues = 8, kVitres = 8, kPortes = 6;  // portes : avant gauche, avant droite, arriere gauche, arriere droite, capot, coffre

enum class Genre : std::uint32_t { kChoc = 1, kPneu = 2, kVitre = 3, kPorte = 4, kPhares = 5 };

// Le genre 5 dit tout ce qui s'allume, sonne ou brule : l'etat entier a chaque fois, jamais une bascule.
enum Feu : std::uint32_t { kAllumes = 1, kPleins = 2, kGauche = 4, kDroite = 8, kKlaxon = 16, kGyrophare = 32, kSonSirene = 64, kFlammes = 128, kEpave = 256 };
inline constexpr std::uint32_t kFeux = 511;

// De quelle voiture on parle.
struct Cible {
    bool foule = false;
    std::uint32_t numero = 0;  // 1 a 32 : une voiture de joueur ; foule : le numero que lui donne son maitre, 1 a 65535
    std::uint32_t maitre = 0;  // foule : la place du maitre, 0 a 3
    friend bool operator==(const Cible&, const Cible&) = default;
};

// Un message lu. Selon le genre : `index` et `etat` (pneu, vitre, porte), `feux` (phares), les trois santes (choc).
struct Message {
    Cible cible;
    Genre genre = Genre::kChoc;
    std::uint32_t index = 0;
    std::uint32_t etat = 0;     // pneu : 1 creve, 2 a la jante ; vitre : 1 brisee ; porte : 0 fermee, 1 ouverte, 2 arrachee
    std::uint32_t masque = 0;   // pneu, vitre, porte : toutes les pieces dans cet etat, `index` compris ; 0 : `index` seule
    std::uint32_t feux = 0;
    std::uint16_t caisse = 1000, moteur = 1000, reservoir = 1000;  // en milliemes ; les trois a 1000 : elle est reparee, tout revient a neuf
    std::uint16_t suite = 0;    // choc : tourne a chaque message ; sert au bruit et aux etincelles, une fois
    float force = 0;            // choc : violence, 0 a 1 ; porte : ouverture, 0 a 1
    float pos[3] = {};          // choc : le point touche, dans le repere de la voiture, en metres (x droite, y avant, z haut)
};

inline bool Valable(const Cible& c) {
    return c.foule ? c.numero >= 1 && c.numero <= 0xFFFFu && c.maitre < HNH_JOUEURS : c.numero >= 1 && c.numero <= HNH_VEHICULES && c.maitre == 0;
}
inline std::uint64_t EnA(const Cible& c) { return c.foule ? kFoule | static_cast<std::uint64_t>(c.maitre) << 32 | c.numero : c.numero; }
inline bool DeA(std::uint64_t a, Cible& c) {
    c = Cible{(a & kFoule) != 0, static_cast<std::uint32_t>(a), static_cast<std::uint32_t>(a >> 32 & 0x7FFFFFFFu)};
    return Valable(c) && EnA(c) == a;
}

inline HnhEvenement Ecrire(const Message& m, std::uint32_t vers = 0xFFFFFFFFu) {
    HnhEvenement e{};
    e.sorte = HNH_EV_MESSAGE;
    e.vers = vers;
    e.numero = kFamille << 16 | static_cast<std::uint32_t>(m.genre);
    e.a = EnA(m.cible);
    const auto un = [](float f) { return std::isfinite(f) ? std::clamp(f, 0.0f, 1.0f) : 0.0f; };
    switch (m.genre) {
    case Genre::kChoc:
        e.b = static_cast<std::uint64_t>(m.caisse) | static_cast<std::uint64_t>(m.moteur) << 16 | static_cast<std::uint64_t>(m.reservoir) << 32 |
              static_cast<std::uint64_t>(m.suite) << 48;
        e.force = un(m.force);
        for (int k = 0; k < 3; ++k) e.pos[k] = std::isfinite(m.pos[k]) ? std::clamp(m.pos[k], -30.0f, 30.0f) : 0.0f;
        break;
    case Genre::kPhares: e.b = m.feux & kFeux; break;
    case Genre::kPorte: e.force = m.etat == 1 ? un(m.force) : 0.0f; [[fallthrough]];
    case Genre::kPneu:
    case Genre::kVitre: e.b = static_cast<std::uint64_t>(m.index) | static_cast<std::uint64_t>(m.etat) << 8 | static_cast<std::uint64_t>(m.masque & 0xFFu) << 16; break;
    }
    return e;
}

// Faux : pas un message de cette famille, ou mal fait. Rien d'un message refuse ne doit servir.
inline bool Lire(const HnhEvenement& e, Message& m) {
    m = Message{};
    if (e.sorte != HNH_EV_MESSAGE || e.numero >> 16 != kFamille || !DeA(e.a, m.cible)) return false;
    const std::uint32_t genre = e.numero & 0xFFFFu;
    if (genre < 1 || genre > 5 || !std::isfinite(e.force) || e.force < 0 || e.force > 1) return false;
    for (const float x : e.pos) if (!std::isfinite(x) || std::fabs(x) > 30.0f) return false;
    m.genre = static_cast<Genre>(genre);
    m.force = e.force;
    std::copy(e.pos, e.pos + 3, m.pos);
    if (m.genre == Genre::kChoc) {
        const auto part = [&](int de) { return static_cast<std::uint16_t>(e.b >> de & 0xFFFFu); };
        m.caisse = part(0), m.moteur = part(16), m.reservoir = part(32), m.suite = part(48);
        return m.caisse <= 1000 && m.moteur <= 1000 && m.reservoir <= 1000;
    }
    if (m.genre == Genre::kPhares) {
        m.feux = static_cast<std::uint32_t>(e.b);
        return e.b <= kFeux;
    }
    if (e.b > 0xFFFFFFu) return false;
    m.index = static_cast<std::uint32_t>(e.b & 0xFFu), m.etat = static_cast<std::uint32_t>(e.b >> 8 & 0xFFu), m.masque = static_cast<std::uint32_t>(e.b >> 16);
    if (m.masque && (m.index > 7 || !(m.masque >> m.index & 1u) || (m.genre == Genre::kPorte && m.masque >> kPortes))) return false;
    if (m.genre == Genre::kPneu) return m.index < kRoues && (m.etat == 1 || m.etat == 2);
    if (m.genre == Genre::kVitre) return m.index < kVitres && m.etat == 1;
    return m.index < kPortes && m.etat <= 2;
}

// Tout ce qui se dit d'une voiture. Un bit par roue, vitre ou porte.
struct Etat {
    std::uint16_t caisse = 1000, moteur = 1000, reservoir = 1000;
    std::uint8_t creves = 0, jantes = 0, brisees = 0, ouvertes = 0, arrachees = 0;
    std::uint32_t feux = 0;
    friend bool operator==(const Etat&, const Etat&) = default;
    bool Neuve() const { return caisse == 1000 && moteur == 1000 && reservoir == 1000 && !(creves | jantes | brisees | arrachees) && !(feux & (kFlammes | kEpave)); }
};

inline constexpr std::uint8_t Bit(std::uint32_t k) { return static_cast<std::uint8_t>(1u << (k & 7u)); }

// Ce qu'un message change a l'etat voulu. Ce qui est casse le reste, jusqu'a « reparee ».
inline void Ranger(Etat& e, const Message& m) {
    const auto ou = static_cast<std::uint8_t>(Bit(m.index) | m.masque);
    switch (m.genre) {
    case Genre::kChoc:
        if (m.caisse == 1000 && m.moteur == 1000 && m.reservoir == 1000) {
            const std::uint32_t feux = e.feux & ~static_cast<std::uint32_t>(kFlammes | kEpave);
            e = Etat{}, e.feux = feux;
        } else {
            e.caisse = m.caisse, e.moteur = m.moteur, e.reservoir = m.reservoir;
        }
        break;
    case Genre::kPneu: e.creves |= ou; if (m.etat == 2) e.jantes |= ou; break;
    case Genre::kVitre: e.brisees |= ou; break;
    case Genre::kPorte:
        if (m.etat == 2) e.arrachees |= ou, e.ouvertes &= static_cast<std::uint8_t>(~ou);
        else if (m.etat == 1) e.ouvertes |= ou;
        else e.ouvertes &= static_cast<std::uint8_t>(~ou);
        break;
    case Genre::kPhares: e.feux = m.feux; break;
    }
}

// Les messages qui menent de ce qui est `dit` a ce qui est `vrai`, au plus `place`. `dit` avance d'autant : ce qui ne tient pas part au tour
// suivant. Une sante ne se redit qu'a partir de `pas` milliemes d'ecart, ou quand elle arrive a zero ou a mille.
inline int Ecarts(Etat& dit, const Etat& vrai, const Cible& cible, Message* dans, int place, int pas = 20) {
    int n = 0;
    const auto mettre = [&](Message m) {
        if (n >= place) return false;
        m.cible = cible;
        dans[n++] = m;
        Ranger(dit, m);
        return true;
    };
    // Reparee : un seul message, et tout repart de neuf.
    if (vrai.Neuve() && !dit.Neuve() && !mettre(Message{})) return n;
    const auto loin = [&](int a, int b) { return std::abs(a - b) >= pas || (a != b && (b == 0 || b == 1000)); };
    if (loin(dit.caisse, vrai.caisse) || loin(dit.moteur, vrai.moteur) || loin(dit.reservoir, vrai.reservoir)) {
        Message m;
        m.caisse = vrai.caisse, m.moteur = vrai.moteur, m.reservoir = vrai.reservoir;
        // Trois fois mille voudrait dire « reparee ». Il reste une casse : un millieme de moins le dit sans que rien ne se voie.
        if (m.caisse == 1000 && m.moteur == 1000 && m.reservoir == 1000) m.caisse = 999;
        const int perdu = std::max({dit.caisse - m.caisse, dit.moteur - m.moteur, 0});
        m.force = std::min(1.0f, static_cast<float>(perdu) / 250.0f);
        if (m.caisse != dit.caisse || m.moteur != dit.moteur || m.reservoir != dit.reservoir) if (!mettre(m)) return n;
    }
    const auto un = [&](Genre g, std::uint32_t index, std::uint32_t etat) {
        Message m;
        m.genre = g, m.index = index, m.etat = etat;
        m.force = g == Genre::kPorte && etat == 1 ? 1.0f : 0.0f;
        return mettre(m);
    };
    for (std::uint32_t k = 0; k < 8; ++k) {
        if ((vrai.jantes & Bit(k)) && !(dit.jantes & Bit(k))) { if (!un(Genre::kPneu, k, 2)) return n; }
        else if ((vrai.creves & Bit(k)) && !(dit.creves & Bit(k))) { if (!un(Genre::kPneu, k, 1)) return n; }
        if ((vrai.brisees & Bit(k)) && !(dit.brisees & Bit(k)) && !un(Genre::kVitre, k, 1)) return n;
        if (k >= static_cast<std::uint32_t>(kPortes)) continue;
        if (vrai.arrachees & Bit(k)) { if (!(dit.arrachees & Bit(k)) && !un(Genre::kPorte, k, 2)) return n; }
        else if ((vrai.ouvertes ^ dit.ouvertes) & Bit(k)) { if (!un(Genre::kPorte, k, vrai.ouvertes & Bit(k) ? 1 : 0)) return n; }
    }
    if (dit.feux != vrai.feux) {
        Message m;
        m.genre = Genre::kPhares, m.feux = vrai.feux;
        mettre(m);
    }
    return n;
}

// Le plus grave de ce qui est pire dans `vrai` que dans `dit`, en un seul message (toutes les pieces d'une sorte a la fois). `dit` avance d'autant.
// Sert a demander au maitre d'une voiture de la foule ce qu'un joueur vient d'abimer sur sa copie : un message par quart de seconde. Faux : rien.
inline bool Demander(Etat& dit, const Etat& vrai, const Cible& cible, Message& m, int pas = 10) {
    m = Message{};
    m.cible = cible;
    const auto pieces = [&](Genre g, std::uint32_t etat, std::uint8_t neuves) {
        if (!neuves) return false;
        m.genre = g, m.etat = etat, m.masque = neuves;
        while (!(neuves >> m.index & 1u)) ++m.index;
        return true;
    };
    const auto plus = [](std::uint8_t a, std::uint8_t b) { return static_cast<std::uint8_t>(a & ~b); };
    if (vrai.feux & kEpave & ~dit.feux) {
        m.genre = Genre::kPhares, m.feux = dit.feux | kEpave;
    } else if (dit.caisse - vrai.caisse >= pas || dit.moteur - vrai.moteur >= pas || dit.reservoir - vrai.reservoir >= pas) {
        m.caisse = std::min(dit.caisse, vrai.caisse), m.moteur = std::min(dit.moteur, vrai.moteur), m.reservoir = std::min(dit.reservoir, vrai.reservoir);
        m.force = std::min(1.0f, static_cast<float>(std::max(dit.caisse - m.caisse, dit.moteur - m.moteur)) / 250.0f);
    } else if (!pieces(Genre::kPneu, 2, plus(vrai.jantes, dit.jantes)) && !pieces(Genre::kPneu, 1, plus(vrai.creves, dit.creves)) &&
               !pieces(Genre::kPorte, 2, plus(vrai.arrachees, dit.arrachees)) && !pieces(Genre::kVitre, 1, plus(vrai.brisees, dit.brisees))) {
        return false;
    }
    Ranger(dit, m);
    return true;
}

// ---- dans le jeu. Tout se demande une fois a native_exists : ce qui manque ne se lit pas, ne se pose pas, et le reste marche.

struct Fonctions {
    bool caisse = false, moteur = false, reservoir = false, poserCaisse = false, poserMoteur = false, poserReservoir = false;
    bool pneu = false, crever = false, vitre = false, briser = false, oter = false, porteCassee = false, porteAngle = false, ouvrir = false, fermer = false, arracher = false;
    bool phares = false, pleins = false, clignotants = false, sirene = false, sonSirene = false, commeSirene = false, brule = false, reparer = false, exploser = false;
    bool feuMoteur = false, feuReservoir = false;
    bool poserSirene = false;
    bool relire = false;  // les essais : un autre faux jeu, tout se redemande
};
// SET_VEHICLE_SIREN, sans son nom dans nos tables. Lu dans le programme (0x4a94780) : elle ecrit les bits 0x38 a +0x60 du composant 0x4e9dbe0, ceux
// que lit IS_VEHICLE_SIREN_ON (0x4a8a7e0) ; 380 emplois dans 72 scripts.
inline constexpr const char* kPoserSirene = "_0x1B9107B9A2DDFF65";
inline Fonctions& LesFonctions() {
    static const auto chercher = [] {
        const auto la = [](const char* n) { return shvi::native_exists(std::string_view(n)); };
        Fonctions x;
        x.poserSirene = la(kPoserSirene);
        x.caisse = la("GET_VEHICLE_BODY_HEALTH"), x.moteur = la("GET_VEHICLE_ENGINE_HEALTH"), x.reservoir = la("GET_VEHICLE_PETROL_TANK_HEALTH");
        x.poserCaisse = la("SET_VEHICLE_BODY_HEALTH"), x.poserMoteur = la("SET_VEHICLE_ENGINE_HEALTH"), x.poserReservoir = la("SET_VEHICLE_PETROL_TANK_HEALTH");
        x.pneu = la("IS_VEHICLE_TYRE_BURST"), x.crever = la("SET_VEHICLE_TYRE_BURST");
        x.vitre = la("IS_VEHICLE_WINDOW_INTACT"), x.briser = la("_0x6E20D1C36CF323AE"), x.oter = la("REMOVE_VEHICLE_WINDOW");
        x.porteCassee = la("_IS_VEHICLE_DOOR_BROKEN"), x.porteAngle = la("_0x098A5D55219FEBD4");
        x.ouvrir = la("SET_VEHICLE_DOOR_OPEN"), x.fermer = la("SET_VEHICLE_DOOR_SHUT"), x.arracher = la("SET_VEHICLE_DOOR_BROKEN");
        x.phares = la("SET_VEHICLE_LIGHTS"), x.pleins = la("SET_VEHICLE_FULLBEAM"), x.clignotants = la("SET_VEHICLE_INDICATOR_LIGHTS");
        x.sirene = la("IS_VEHICLE_SIREN_ON"), x.sonSirene = la("IS_VEHICLE_SIREN_AUDIO_ON"), x.commeSirene = la("SET_VEHICLE_ACT_AS_IF_HAS_SIREN_ON");
        x.brule = la("IS_ENTITY_ON_FIRE"), x.reparer = la("SET_VEHICLE_FIXED"), x.exploser = la("EXPLODE_VEHICLE");
        x.feuMoteur = la("SET_DISABLE_VEHICLE_ENGINE_FIRES"), x.feuReservoir = la("SET_DISABLE_VEHICLE_PETROL_TANK_FIRES");
        return x;
    };
    static Fonctions f = chercher();
    if (f.relire) f = chercher();
    return f;
}
inline const Fonctions& F() { return LesFonctions(); }
inline void PoserSirene(const shvi_entity_ref& v, bool oui) {
    if (F().poserSirene) shvi::invoke<void>(shvi::sdk::EngineHash(std::string_view(kPoserSirene)), v.lo, v.hi, oui);
}

namespace N = shvi::nativedb::all;
namespace S = shvi::nativedb::_UNNAMED;
namespace V = shvi::nativedb::VEHICLE;

inline std::uint16_t EnMille(float f) { return std::isfinite(f) ? static_cast<std::uint16_t>(std::lround(std::clamp(f, 0.0f, 1.0f) * 1000.0f)) : std::uint16_t{1000}; }

// Lire sa voiture, par tranches : `tranche` tourne de 0 a kTranches - 1, une par passage. Les santes et le feu se lisent a chaque fois.
inline constexpr int kTranches = 4;
inline void LireVoiture(const shvi_entity_ref& v, Etat& e, int tranche) {
    const Fonctions& f = F();
    if (f.caisse) e.caisse = EnMille(N::GET_VEHICLE_BODY_HEALTH(v));
    if (f.moteur) e.moteur = EnMille(N::GET_VEHICLE_ENGINE_HEALTH(v));
    const auto poser = [](std::uint8_t& ou, int k, bool oui) { ou = static_cast<std::uint8_t>(oui ? ou | Bit(static_cast<std::uint32_t>(k)) : ou & ~Bit(static_cast<std::uint32_t>(k))); };
    switch (tranche & 3) {
    case 0:
        if (f.pneu) for (int k = 0; k < kRoues; ++k) {
            if (k >= 6) break;  // les cases 6 et 7 de la table du jeu redisent les roues 0 et 4 : les lire, ce serait crever deux fois le meme pneu
            const bool creve = N::IS_VEHICLE_TYRE_BURST(v, k, false);
            poser(e.creves, k, creve);
            poser(e.jantes, k, creve && N::IS_VEHICLE_TYRE_BURST(v, k, true));
        }
        break;
    case 1:
        if (f.vitre) for (int k = 0; k < kVitres; ++k) poser(e.brisees, k, !N::IS_VEHICLE_WINDOW_INTACT(v, k));
        break;
    case 2:
        if (f.porteCassee) for (int k = 0; k < kPortes; ++k) poser(e.arrachees, k, N::_IS_VEHICLE_DOOR_BROKEN(v, k));
        break;
    default:
        if (f.porteAngle) for (int k = 0; k < kPortes; ++k) poser(e.ouvertes, k, !(e.arrachees & Bit(static_cast<std::uint32_t>(k))) && V::_0x098A5D55219FEBD4(v, k) > 0.15f);
        if (f.reservoir) e.reservoir = EnMille(N::GET_VEHICLE_PETROL_TANK_HEALTH(v));
        break;
    }
    if (f.brule) e.feux = N::IS_ENTITY_ON_FIRE(v) ? e.feux | kFlammes : e.feux & ~static_cast<std::uint32_t>(kFlammes);
}

// Poser sur une copie, au plus `ordres` ordres. `fait` suit ce qui est pose. Rend vrai tant qu'il reste a faire. La copie doit exister et avoir
// deja vecu un peu (l'appelant y veille) : ni a la naissance, ni sur une epave. L'explosion n'est pas ici : elle est a l'appelant, une seule fois.
inline bool PoserVoiture(const shvi_entity_ref& v, const Etat& voulu, Etat& fait, int ordres = 2) {
    const Fonctions& f = F();
    const auto plein = [&] { return ordres <= 0; };
    if (voulu.Neuve() && !fait.Neuve()) {  // reparee chez lui
        if (f.reparer) N::SET_VEHICLE_FIXED(v);
        const std::uint32_t feux = fait.feux & ~static_cast<std::uint32_t>(kFlammes | kEpave);
        fait = Etat{}, fait.feux = feux;
        --ordres;
    }
    // Une sante ne remonte jamais seule : le jeu recolle des morceaux casses quand on le lui demande. Seul « reparee » repare.
    const auto sante = [&](std::uint16_t veut, std::uint16_t& a, bool la, void (*mettre)(shvi_entity_ref, float)) {
        if (veut >= a || plein()) return;
        if (la) mettre(v, static_cast<float>(veut) / 1000.0f), --ordres;
        a = veut;
    };
    sante(voulu.caisse, fait.caisse, f.poserCaisse, [](shvi_entity_ref r, float x) { N::SET_VEHICLE_BODY_HEALTH(r, x); });
    sante(voulu.moteur, fait.moteur, f.poserMoteur, [](shvi_entity_ref r, float x) { N::SET_VEHICLE_ENGINE_HEALTH(r, x); });
    // Le reservoir : jamais sous un quart. Vide, il brule et explose tout seul, a son heure ; l'explosion doit rester celle de la vraie voiture.
    sante(std::max<std::uint16_t>(voulu.reservoir, 250), fait.reservoir, f.poserReservoir, [](shvi_entity_ref r, float x) { N::SET_VEHICLE_PETROL_TANK_HEALTH(r, x); });
    for (std::uint32_t k = 0; k < 8 && !plein(); ++k) {
        const std::uint8_t b = Bit(k);
        const auto n = static_cast<std::int32_t>(k);
        if ((voulu.jantes & b) && !(fait.jantes & b)) {
            if (f.crever) N::SET_VEHICLE_TYRE_BURST(v, n, true, 1000.0f), --ordres;
            fait.jantes |= b, fait.creves |= b;
        } else if ((voulu.creves & b) && !(fait.creves & b)) {
            if (f.crever) N::SET_VEHICLE_TYRE_BURST(v, n, false, 1000.0f), --ordres;
            fait.creves |= b;
        }
        if ((voulu.brisees & b) && !(fait.brisees & b) && !plein()) {
            if (f.briser) S::_0x6E20D1C36CF323AE(v, n), --ordres;
            else if (f.oter) N::REMOVE_VEHICLE_WINDOW(v, n), --ordres;
            fait.brisees |= b;
        }
        if (k >= static_cast<std::uint32_t>(kPortes) || plein()) continue;
        if ((voulu.arrachees & b) && !(fait.arrachees & b)) {
            if (f.arracher) N::SET_VEHICLE_DOOR_BROKEN(v, n, false), --ordres;
            fait.arrachees |= b, fait.ouvertes &= static_cast<std::uint8_t>(~b);
        } else if (((voulu.ouvertes ^ fait.ouvertes) & b) && !(fait.arrachees & b)) {
            const bool ouvre = (voulu.ouvertes & b) != 0;
            if (ouvre && f.ouvrir) N::SET_VEHICLE_DOOR_OPEN(v, n, false, false), --ordres;
            if (!ouvre && f.fermer) N::SET_VEHICLE_DOOR_SHUT(v, n, false), --ordres;
            fait.ouvertes = static_cast<std::uint8_t>(ouvre ? fait.ouvertes | b : fait.ouvertes & ~b);
        }
    }
    if (const std::uint32_t change = voulu.feux ^ fait.feux; change && !plein()) {
        if (change & (kAllumes | kPleins)) {
            if (f.phares) N::SET_VEHICLE_LIGHTS(v, voulu.feux & kAllumes ? 2 : 1), --ordres;
            if (f.pleins) N::SET_VEHICLE_FULLBEAM(v, (voulu.feux & kPleins) != 0);
        }
        if (f.clignotants && (change & kGauche)) N::SET_VEHICLE_INDICATOR_LIGHTS(v, true, (voulu.feux & kGauche) != 0), --ordres;
        if (f.clignotants && (change & kDroite)) N::SET_VEHICLE_INDICATOR_LIGHTS(v, false, (voulu.feux & kDroite) != 0), --ordres;
        if (f.poserSirene && (change & kGyrophare)) PoserSirene(v, (voulu.feux & kGyrophare) != 0), --ordres;
        fait.feux = voulu.feux;
    }
    return !(voulu.caisse >= fait.caisse && voulu.moteur >= fait.moteur && (voulu.creves & ~fait.creves) == 0 && (voulu.brisees & ~fait.brisees) == 0 &&
             (voulu.arrachees & ~fait.arrachees) == 0 && ((voulu.ouvertes ^ fait.ouvertes) & ~fait.arrachees) == 0 && voulu.feux == fait.feux);
}

}  // namespace hnh_online::degats
