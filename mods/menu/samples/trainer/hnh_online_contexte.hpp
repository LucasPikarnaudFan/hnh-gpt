// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne, cote jeu : ce que la page « En ligne », les personnages, les vehicules et les coups partagent. Version 2.
#pragma once
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <shvi/shvi.hpp>
#include "hnh_online_api.h"

namespace hnh_online {
// 1.15.3 : le launcher active cette politique sur les deux profils Online,
// pour l'hôte et les invités. Elle ne modifie aucune option du jeu solo.
inline bool ModeStable() {
    static const bool actif=[]{
        const char* v=std::getenv("HNH_ONLINE_STABILITE");
        return v && v[0]=='1' && v[1]==0;
    }();
    return actif;
}
inline bool ReperesPermis() {
    if (ModeStable()) return false;
    const char* v=std::getenv("HNH_JOUEURS_CARTE");
    return !(v && v[0]=='0' && v[1]==0);
}

// Les fonctions de hnh_online.dll, chargees a la main par la page : toutes presentes, ou pas de partie en ligne.
struct Api {
  decltype(&::hnh_online_version) version = nullptr;
  decltype(&::hnh_online_heberger) heberger = nullptr;
  decltype(&::hnh_online_code) code = nullptr;
  decltype(&::hnh_online_rejoindre) rejoindre = nullptr;
  decltype(&::hnh_online_quitter) quitter = nullptr;
  decltype(&::hnh_online_phase) phase = nullptr;
  decltype(&::hnh_online_place) place = nullptr;
  decltype(&::hnh_online_presents) presents = nullptr;
  decltype(&::hnh_online_ping_ms) ping_ms = nullptr;
  decltype(&::hnh_online_envoyer_etat) envoyer_etat = nullptr;
  decltype(&::hnh_online_envoyer_vehicule) envoyer_vehicule = nullptr;
  decltype(&::hnh_online_envoyer_evenement) envoyer_evenement = nullptr;
  decltype(&::hnh_online_lire_etat) lire_etat = nullptr;
  decltype(&::hnh_online_lire_vehicules) lire_vehicules = nullptr;
  decltype(&::hnh_online_evenement) evenement = nullptr;
  decltype(&::hnh_online_statut) statut = nullptr;
};

// Une ligne au journal du menu : un refus, une fonction absente, une arrivee. Jamais a chaque image.
template <class... X> inline void Noter(const char* forme, X... x) {
    char b[200];
    std::snprintf(b, sizeof(b), forme, x...);
    if (shvi::api() && shvi::api()->log) shvi::api()->log(b);
}
// Un modele vient d'un autre PC : ce jeu l'a-t-il, et est-ce bien `sorte` (IS_MODEL_A_PED, IS_MODEL_A_VEHICLE) ? Les questions que le menu pose deja
// avant de faire naitre quelqu'un (trainer.hpp). Sans elles, une voiture donnee pour un personnage, ou un modele d'un autre jeu, arreterait celui-ci.
inline bool Est(const char* sorte, std::uint64_t modele) {
    const auto oui = [modele](const char* n) { return (shvi::invoke<std::uint64_t>(shvi::sdk::EngineHash(n), modele) & 0xFF) != 0; };
    return modele && oui("IS_MODEL_VALID") && oui(sorte);
}

struct Contexte {
  const Api* api = nullptr;                  // nul : pas de partie en ligne, personne ne fait rien
  std::uint32_t ma_place = 0, presents = 0, temps_ms = 0;
  // Diagnostic uniquement local, remis à zéro à la création du contexte de partie.
  unsigned conflits=0, doublons=0, corrections=0;
  shvi_entity_ref moi{};                     // mon personnage (Ped) : une poignee du jeu fait 16 octets ; {0, 0} : aucune
  shvi_entity_ref pantin[HNH_JOUEURS] = {};  // ecrit par « pantins » : le Ped local de chaque autre joueur ; {0, 0} : absent
  shvi_entity_ref vehicule[HNH_VEHICULES + 1] = {};  // ecrit par « vehicules » : le Vehicle local de chaque numero partage ; {0, 0} : pas la
  HnhEtat etat[HNH_JOUEURS] = {};            // lu une fois par tour par la page, deja lisse
  bool frais[HNH_JOUEURS] = {};
  std::uint32_t assis[HNH_JOUEURS] = {};     // ecrit par « vehicules » : le numero du vehicule de chaque joueur, moi compris ; 0 : a pied. Tant
                                             // qu'il n'est pas nul, personne d'autre ne donne d'ordre a son personnage ni ne le deplace.
  bool blessures = true;                     // ecrit par « combat » : la case de l'hote, « Les joueurs peuvent se blesser »
  std::uint32_t passifs = 0;                 // ecrit par la page : les joueurs en mode passif, un bit par place, moi compris
  std::uint32_t combat_ms = 0;               // ecrit par « combat » : mon dernier coup, donne ou recu ; 0 : aucun
  bool (*enfoncee)(int) = nullptr;           // ecrit par la page : une touche est-elle enfoncee ? Nul des qu'une touche ne s'adresse pas au jeu
                                             // (une autre fenetre est devant, ou celle du menu est ouverte).
};

// Chaque morceau (pantins, vehicules, combat, missions) vit dans hnh_online_<nom>.hpp, espace de noms hnh_online::<nom>, et offre exactement :
//   void tour(Contexte&);                                  a chaque image, sur le fil du jeu
//   void evenement(Contexte&, const HnhEvenement&);        un evenement recu
//   void tout_retirer(Contexte&);                          fin de partie en ligne : rien ne reste dans le monde
// « pantins » et « vehicules » offrent aussi `bool finir(uint32_t)` : une creation demandee juste avant la fin est retiree quand elle arrive ;
// vrai tant qu'il en reste. La page l'appelle a chaque image apres la fin, et plus du tout ensuite.
}  // namespace hnh_online
