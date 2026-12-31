// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne (1.16.1) : le menu Echap et la carte du jeu ne figent plus le monde d'une partie a plusieurs. JAMAIS VU EN JEU.
// Seul, le jeu prend une « poignee de pause » quand cet ecran s'ouvre : le monde, GET_GAME_TIMER et la boucle des scripts s'arretent. Notre menu passe encore,
// de 6 a 16 fois par seconde, sur un fil qui n'a aucun droit : ses ordres s'empilaient (journal du 31 decembre, 13:52:28 et 13:54:37).
// Deux cas ici, et rien d'autre :
//   l'ecran est ouvert et le monde tourne : le noyau n'a pas laisse prendre la poignee (src/games/gta6/hnh_pause.h). Le joueur lit sa carte, son personnage
//     reste sur place, et tout le reste du mode en ligne travaille comme d'habitude ;
//   le monde est vraiment arrete (le jeu enregistre ou charge, HNH_PAUSE_EN_LIGNE=0, un jeu d'une autre version) : plus un ordre, plus une creation, plus un
//     retrait jusqu'a la reprise. Mon etat part toujours : chez les autres, je suis debout, immobile, « en pause ».
#pragma once
#include "hnh_online_contexte.hpp"

#include <algorithm>
#include <array>
#include <iterator>

namespace hnh_online::pause {

// 0 : Echap met le jeu en pause, comme seul ; 1 : ni Echap ni sa carte ; 2 : aucun ecran du jeu, et aucun ralenti (la roue des armes, hnh_ralenti.h).
inline int NiveauPause() { return Niveau("HNH_PAUSE_EN_LIGNE", 2, 2); }

inline constexpr std::uint32_t kArretMs = 200, kVoitureMs = 100;      // l'horloge du jeu ne bouge plus depuis ; ma voiture arretee est redite toutes les
inline constexpr std::uint32_t kArrete = 1 | 2 | 4, kOuvert = 8 | 16, kRalenti = 32, kRefuse = 64;  // ce que rend HNH_PAUSE_ETAT

// Une commande du joueur, comme les scripts du jeu la nomment : le joaat de « INPUT_... » en minuscules.
constexpr std::uint32_t Commande(const char* nom) {
    std::uint32_t h = 0;
    for (; *nom; ++nom) h += static_cast<std::uint8_t>(*nom >= 'A' && *nom <= 'Z' ? *nom + 32 : *nom), h += h << 10, h ^= h >> 6;
    h += h << 3, h ^= h >> 11, h += h << 15;
    return h;
}
static_assert(Commande("INPUT_ENTER") == 0xCEFD9220u && Commande("INPUT_MOVE_LR") == 0x4D8FB4C1u, "le nom d'une commande a change de calcul");
// Ce que le joueur ne commande plus pendant qu'il lit sa carte. Jamais l'ecran lui-meme (INPUT_FRONTEND_*, INPUT_MAP), ni le regard (INPUT_LOOK_* : sans lui,
// le moteur croit a un mini-jeu).
inline constexpr std::uint32_t kCommandes[] = {
    Commande("INPUT_MOVE_LR"), Commande("INPUT_MOVE_UD"), Commande("INPUT_SPRINT"), Commande("INPUT_JUMP"), Commande("INPUT_COVER"), Commande("INPUT_DUCK"),
    Commande("INPUT_ENTER"), Commande("INPUT_ATTACK"), Commande("INPUT_AIM"), Commande("INPUT_MELEE_ATTACK"), Commande("INPUT_MELEE_BLOCK"),
    Commande("INPUT_MELEE_GRAPPLE"), Commande("INPUT_RELOAD"), Commande("INPUT_DIVE"), Commande("INPUT_NEXT_WEAPON"), Commande("INPUT_PHONE"),
    Commande("INPUT_CHARACTER_WHEEL"), Commande("INPUT_VEH_MOVE_LR"), Commande("INPUT_VEH_MOVE_UD"), Commande("INPUT_VEH_ACCELERATE"), Commande("INPUT_VEH_BRAKE"),
    Commande("INPUT_VEH_HANDBRAKE"), Commande("INPUT_VEH_EXIT"), Commande("INPUT_VEH_HORN"), Commande("INPUT_VEH_ATTACK"), Commande("INPUT_VEH_AIM"),
    Commande("INPUT_VEH_CAR_ACCELERATE"), Commande("INPUT_VEH_CAR_BRAKE"), Commande("INPUT_VEH_CAR_ATTACK"), Commande("INPUT_VEH_CAR_AIM"),
    Commande("INPUT_VEH_BOAT_ACCELERATE"), Commande("INPUT_VEH_BOAT_BRAKE"), Commande("INPUT_VEH_BOAT_ATTACK"), Commande("INPUT_VEH_BOAT_AIM")};

class Garde {
public:
    // Une fois par image, avant tout ordre au jeu. Vrai : le monde est arrete, et rien d'autre du mode en ligne ne passe.
    bool Tour(Contexte& c, std::uint32_t t) {
        Permettre(c.presents & ~(1u << c.ma_place) ? NiveauPause() : 0, t);  // seul dans sa partie, Echap reste celui de toujours
        const std::uint32_t lu = Lire(t);
        if (lu & kRefuse) Jalon(Morceau::kPause, "ralenti refuse", t);  // la roue des armes vient de s'ouvrir : si le jeu s'arrete la, la prudence saura pourquoi
        // La garde est la, un ami aussi, et le monde ralentit quand meme : mes passants et mes voitures trainent chez lui. Au journal, pour trouver qui le fait.
        if (const bool lent = permis_ && (lu & kRalenti); lent != lent_) lent_ = lent, Noter("hnh_pause1161 ralenti=%d garde=%d", lent, permis_);
        Passer(lu & kArrete ? Etat::kArrete : lu & kOuvert ? Etat::kOuvert : Etat::kJoue, t);
        if (etat_ == Etat::kJoue) return false;
        c.enfoncee = nullptr;  // la touche G, ici, va a l'ecran du jeu
        if (etat_ == Etat::kArrete) return MaVoiture(c, t), true;
        if (shvi::native_exists("DISABLE_CONTROL_ACTION"))
            for (const std::uint32_t k : kCommandes) shvi::invoke(shvi::sdk::EngineHash("DISABLE_CONTROL_ACTION"), 0, k, false);
        return false;
    }
    // Mon etat, avant qu'il parte.
    void Dire(HnhEtat& e) const {
        if (etat_ == Etat::kJoue) return;
        e.drapeaux |= HNH_PAUSE;
        if (etat_ != Etat::kArrete) return;
        // Fige au milieu d'un pas, d'un saut ou d'un tir : chez les autres, il s'arrete, debout.
        for (float& x : e.vitesse) x = 0;
        e.drapeaux &= ~static_cast<std::uint32_t>(HNH_MARCHE | HNH_COURT | HNH_SPRINTE | HNH_SAUTE | HNH_TOMBE | HNH_VISE | HNH_TIRE | HNH_FRAPPE | HNH_RECHARGE);
    }
    // La partie est finie, ou coupee : Echap redevient celui du jeu.
    void Rendre(std::uint32_t t) {
        if (permis_) Permettre(0, t);
        *this = {};
    }

private:
    enum class Etat : std::uint8_t { kJoue, kOuvert, kArrete };

    // Redite a chaque image, meme quand c'est non : apres trois secondes sans moi, le noyau oublie tout, et l'ecran encore ouvert avec.
    void Permettre(int niveau, std::uint32_t t) {
        if (!shvi::native_exists("HNH_SANS_PAUSE")) return;  // un noyau plus vieux
        const int evitees = shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_SANS_PAUSE"), niveau);
        if (niveau == permis_) return;
        permis_ = niveau;
        if (niveau && shvi::native_exists("HNH_COMMANDES"))  // il les retient aussi entre deux de mes passages
            shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_COMMANDES"), kCommandes, static_cast<std::int32_t>(std::size(kCommandes)));
        Jalon(Morceau::kPause, niveau ? "garde tenue" : "garde rendue", t);
        Noter("hnh_pause1161 garde=%d evitees=%d", niveau, evitees);  // negatif : le jeu n'est pas celui que la garde connait, elle ne fait rien
    }
    std::uint32_t Lire(std::uint32_t t) {
        if (shvi::native_exists("HNH_PAUSE_ETAT")) return shvi::invoke<std::uint32_t>(shvi::sdk::EngineHash("HNH_PAUSE_ETAT"));
        if (!shvi::native_exists("GET_GAME_TIMER")) return 0;  // sans le noyau de la 1.16.1 : l'horloge du jeu s'arrete avec le monde, la notre continue
        const auto h = shvi::invoke<std::uint32_t>(shvi::sdk::EngineHash("GET_GAME_TIMER"));
        if (!horlogeA_ || h != horloge_) {
            avance_ = avance_ || horlogeA_;
            horloge_ = h;
            horlogeA_ = t ? t : 1;
        }
        return avance_ && t - horlogeA_ >= kArretMs ? 1u : 0u;  // une horloge qu'on n'a jamais vue avancer ne dit rien
    }
    void Passer(Etat e, std::uint32_t t) {
        if (e == etat_) return;
        static constexpr const char* kDits[] = {"reprise", "ecran ouvert", "monde arrete"};
        Jalon(Morceau::kPause, kDits[static_cast<int>(e)], t);
        Noter("hnh_pause1161 etat=%s apres=%u", kDits[static_cast<int>(e)], depuis_ ? t - depuis_ : 0u);
        etat_ = e;
        depuis_ = t ? t : 1;
        voitureA_ = 0;
    }
    // La voiture que je conduis est figee, lancee comme elle l'etait. Chez les autres elle s'arrete la, au lieu de continuer sur sa lancee et d'etre ramenee.
    void MaVoiture(const Contexte& c, std::uint32_t t) {
        const std::uint32_t n = c.assis[c.ma_place];
        if (!n || !c.api->lire_vehicules || !c.api->envoyer_vehicule || (voitureA_ && t - voitureA_ < kVoitureMs)) return;
        std::array<HnhVehicule, HNH_VEHICULES> la{};
        const int combien = std::clamp(static_cast<int>(c.api->lire_vehicules(la.data(), HNH_VEHICULES)), 0, static_cast<int>(HNH_VEHICULES));
        for (int k = 0; k < combien; ++k) {
            HnhVehicule& v = la[static_cast<std::size_t>(k)];
            if (v.numero != n || v.fait_foi != c.ma_place) continue;
            v.temps_ms = t;
            for (int i = 0; i < 3; ++i) v.vitesse[i] = v.rotation[i] = 0;
            v.volant = v.gaz = v.frein = 0;
            c.api->envoyer_vehicule(&v);
            voitureA_ = t ? t : 1;
            return;
        }
    }

    Etat etat_ = Etat::kJoue;
    int permis_ = 0;
    std::uint32_t depuis_ = 0, voitureA_ = 0, horloge_ = 0, horlogeA_ = 0;
    bool avance_ = false, lent_ = false;
};

}  // namespace hnh_online::pause
