// SPDX-License-Identifier: GPL-3.0-or-later
// HNH 1.16.1 : apres quel script du jeu le menu passe, pendant une partie en ligne. Pur : essaye sans le jeu (tests\hnh_tests.cpp).
//
// Dans le jeu (programme 1794606036), un personnage, une voiture, un repere de carte ou un modele appartient au script qui l'a demande :
//   * BLIP_ADD_*, DOES_BLIP_EXIST, REMOVE_BLIP et SET_ENTITY_AS_MISSION_ENTITY lisent le gestionnaire du script courant (0xA54D90) sans
//     verifier qu'il y en a un. Sans lui : une faute (0xD3B915), et la fonction reste arretee jusqu'a la fermeture du jeu ;
//   * DELETE_* et SET_*_AS_NO_LONGER_NEEDED ne font rien, sans le dire, quand un autre script a cree la chose (0x1A232E0) ;
//   * les scripts d'appoint (programme B407AF85, une trentaine) ne peuvent rien creer (0x4810 rend 0) ; l'histoire peut (0x4870).
// Jusqu'a la 1.16.0 le menu passait apres n'importe lequel. En ligne il passe apres l'histoire seule. Si elle se tait (chargement, menu,
// autre sauvegarde), il passe quand meme apres un autre script, pour le reseau et l'affichage ; rien ne se cree ni ne s'efface alors.
#pragma once
#include "core/engine_call.h"
#include "games/gta6/gta6_mode.h"

#include <cstdint>
#include <cstdlib>

namespace shvi::gta6::passage {

// Le launcher le pose sur les deux profils en ligne, jamais en solo. Le menu lit le meme (samples\trainer\hnh_online_contexte.hpp).
inline bool EnLigne() {
    static const bool oui = [] {
        const char* v = std::getenv("HNH_ONLINE_STABILITE");
        return v && v[0] == '1' && v[1] == 0;
    }();
    return oui;
}

enum class Sorte : std::uint8_t { kNon, kHistoire, kSecours };

struct Bilan {
    std::uint32_t histoire = 0, secours = 0, peut = 0;  // passages : apres l'histoire, apres un autre, et ceux ou elle pouvait posseder
    std::uint32_t attenteMaxMs = 0;                     // le plus long silence de l'histoire
    std::uint32_t trous[4] = {};                        // ses silences d'au moins 50, 100, 250 et 1000 ms
};

// Un seul appelant a la fois : TickAfterScriptCall tient deja un drapeau.
class Porte {
public:
    static constexpr std::uint64_t kEcartUs = 15000;     // comme hors ligne : un passage au plus toutes les 15 ms
    static constexpr std::uint64_t kSilenceUs = 250000;  // au-dela, l'histoire s'est tue : secours
    static constexpr std::uint64_t kSilenceEcranUs = 50000;  // un ecran du jeu est ouvert et le monde tourne (hnh_pause.h) : le menu y retient les commandes du joueur
    static constexpr std::uint64_t kTrancheUs = 50000;   // un gel de tout le jeu ne compte pas pour plus que cela dans son silence
    static constexpr std::uint64_t kBilanUs = 30000000;

    // `histoire` : le script qui vient de finir est celui de l'histoire ; `fil` : le fil de Windows ; `t` : maintenant, en microsecondes ; `ecran` : voir
    // kSilenceEcranUs. Trois images d'attente, pas moins : sinon un autre script passerait devant l'histoire a chaque image d'un jeu lent.
    Sorte Passer(bool histoire, std::uint32_t fil, std::uint64_t t, bool ecran = false) {
        if (!debut_) debut_ = releve_ = t;
        const std::uint64_t pas = vu_ && t > vu_ ? t - vu_ : 0;
        vu_ = t;
        if (histoire) {
            if (histoireA_) Trou(t - histoireA_);
            histoireA_ = t;
            silence_ = 0;
        } else {
            silence_ += pas < kTrancheUs ? pas : kTrancheUs;
            if (histoireA_ && silence_ < (ecran ? kSilenceEcranUs : kSilenceUs)) return Sorte::kNon;
        }
        if (passe_ && t - passe_ < kEcartUs) return Sorte::kNon;
        if (!histoire && !secours_.Allow(fil, t)) return Sorte::kNon;
        passe_ = t;
        ++(histoire ? bilan_.histoire : bilan_.secours);
        return histoire ? Sorte::kHistoire : Sorte::kSecours;
    }
    // Le passage est fini. Le temps qu'il a pris n'est pas un silence : l'histoire etait la, ou n'a pas pu passer a cause de lui.
    void Fini(Sorte sorte, bool peut, std::uint64_t t) {
        vu_ = t;
        if (sorte == Sorte::kHistoire) histoireA_ = t;
        if (peut) ++bilan_.peut;
    }
    // Vrai une fois toutes les 30 s, avec le bilan depuis la derniere fois.
    bool Relever(std::uint64_t t, Bilan* b) {
        if (!releve_ || t - releve_ < kBilanUs) return false;
        *b = bilan_;
        const std::uint64_t depuis = t - (histoireA_ ? histoireA_ : debut_);  // un silence qui dure encore
        if (depuis / 1000 > b->attenteMaxMs) b->attenteMaxMs = static_cast<std::uint32_t>(depuis / 1000);
        bilan_ = {};
        releve_ = t;
        return true;
    }

private:
    void Trou(std::uint64_t us) {
        const auto ms = static_cast<std::uint32_t>(us / 1000);
        if (ms > bilan_.attenteMaxMs) bilan_.attenteMaxMs = ms;
        constexpr std::uint32_t kPaliers[4] = {50, 100, 250, 1000};
        for (int k = 0; k < 4; ++k) bilan_.trous[k] += ms >= kPaliers[k];
    }
    TickGate secours_{kEcartUs};
    Bilan bilan_;
    std::uint64_t debut_ = 0, releve_ = 0, vu_ = 0, histoireA_ = 0, passe_ = 0, silence_ = 0;
};

// Ces fonctions font une faute, ou n'ont aucun effet, sans un script qui possede. Pendant un secours elles ne sont pas appelees : elles rendent
// zero, sans etre arretees, et la poignee qu'on leur tend reste intacte. L'appelant regarde HNH_SCRIPT_PEUT et recommence plus tard.
constexpr bool Possede(std::uint64_t cle) {
    constexpr std::uint64_t k[] = {
        EngineHash("BLIP_ADD_FOR_COORDS"), EngineHash("BLIP_ADD_FOR_ENTITY"), EngineHash("BLIP_ADD_FOR_RADIUS"), EngineHash("_BLIP_ADD_FOR_STYLE"),
        EngineHash("_BLIP_ADD_FOR_VOLUME"), EngineHash("DOES_BLIP_EXIST"), EngineHash("REMOVE_BLIP"),
        EngineHash("DELETE_PED"), EngineHash("DELETE_VEHICLE"), EngineHash("DELETE_OBJECT"), EngineHash("DELETE_ENTITY"),
        EngineHash("SET_ENTITY_AS_MISSION_ENTITY"), EngineHash("SET_ENTITY_AS_NO_LONGER_NEEDED"), EngineHash("SET_PED_AS_NO_LONGER_NEEDED"),
        EngineHash("SET_VEHICLE_AS_NO_LONGER_NEEDED"), EngineHash("SET_OBJECT_AS_NO_LONGER_NEEDED"), EngineHash("SET_MODEL_AS_NO_LONGER_NEEDED"),
    };
    for (const auto h : k)
        if (h == cle) return true;
    return false;
}

}  // namespace shvi::gta6::passage
