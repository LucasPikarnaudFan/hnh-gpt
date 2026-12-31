// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once
// S'asseoir, 1.17. La place que l'hote accorde se montre tout de suite : un ami encore a pied pres de sa portiere joue son geste, sinon il est pose.
// Plus rien n'attend que la voiture soit « a sa place » : le 31 decembre, cette attente a dure quatre minutes et demie en une demi-heure, jusqu'a
// 69 secondes d'affilee. Sa copie y est tenue, vide ou occupee (hnh_online_fidele.hpp).
// Ici, les durees et les comptes seulement : aucune fonction du jeu. Le reste est dans AsseoirLesAutres et Entrer (hnh_online_vehicules.hpp).
#include <algorithm>
#include <cstdint>

#define HNH_SIEGES_1170 1

namespace hnh_online::sieges {

// Pour le journal seulement. Plus loin, le jeu retire des morceaux aux corps, et « voitures » retire vers 65 m celui d'un conducteur qui l'empeche de poser
// sa voiture (il revient a 60 m) : la, rien ne se promet.
inline constexpr float kPresM = 60.0f;
// Le geste d'entree. Le 31 decembre, sur 21 gestes, 2 ou 3 ont assis quelqu'un d'eux-memes (1,7 a 2,3 s) ; presque tous les autres ont ete coupes au bout de
// deux secondes et demie, et une fois le jeu a cru, juste apres, que le joueur arrachait quelqu'un : tout a recommence. Il va maintenant au bout tant qu'il
// avance ; immobile, il est bloque, et coupe comme avant.
inline constexpr std::uint32_t kGesteMs = 4300;         // le mien : 300 ms de plus que le delai donne au jeu, qui assied lui-meme a la fin
inline constexpr float kAvanceM = 0.05f;                // il avance : plus de cinq centimetres...
inline constexpr std::uint32_t kAvanceMs = 700;         // ... en moins de sept dixiemes de seconde
inline constexpr std::uint32_t kGesteAmiMs = 5200;      // sa copie : jusqu'a ce qu'il soit assis chez lui, et jamais plus
inline constexpr std::uint32_t kGesteDansMs = 2500;     // un accord plus vieux ne fait plus jouer de geste : il est pose
inline constexpr std::uint32_t kFinitMs = 350;          // assis chez lui : sa copie a encore ce temps pour finir
inline constexpr std::uint32_t kRenonceMs = 500;        // le jeu ne joue plus le geste, et personne n'est assis
inline constexpr std::uint32_t kOrdreMs = 1000;         // une pose par seconde au plus (VI:MP), siege vide seulement
inline constexpr std::uint32_t kPerduMs = 150;          // un siege lu vide si longtemps est perdu ; une seule lecture ne dit rien
inline constexpr std::uint32_t kSansCorpsMs = 300;      // le conducteur n'a pas de corps ici : les passagers ne l'attendent pas
inline constexpr float kAilleursM = 15.0f;              // sa voiture d'ici est plus loin de lui que cela : ce n'est ni un bus, ni un retard de route
inline constexpr std::uint32_t kAilleursMs = 1000;
inline constexpr std::uint32_t kLaisseMs = 700;         // la voiture roule, et lui n'y est plus : l'ordre de sortir attendrait qu'elle s'arrete
inline constexpr float kLaisseM = 6.0f, kLaisseAllure = 3.0f;
// Il a saute d'une voiture qui roule : l'ordre normal attend qu'elle s'arrete, et sa copie restait assise cinq secondes. 64 : sans attendre l'arret ; 4096 : en
// sautant (les mots du jeu d'avant, avec les memes cases ; a voir dans celui-ci). HNH_SIEGES_SAUT=0 : l'ordre normal seul.
inline constexpr float kSauteAllure = 2.0f;
inline constexpr int kSauter = 64 | 4096;

// Ce qui s'est passe ici en dix secondes. Des nombres seulement : ni qui, ni ou, ni quelle voiture.
struct Bilan {
    std::uint32_t depuis = 0;
    unsigned assis = 0, gestes = 0, poses = 0, forces = 0, refus = 0, raison = 0;
    std::uint32_t somme = 0, pire = 0;                  // l'attente avant d'etre assis, d'un ami a moins de 60 m ; son geste ne compte pas
    std::uint32_t faux = 0, sansVoiture = 0, sansCorps = 0, loin = 0;  // des millisecondes, tous amis ensemble
    std::uint32_t moi = 0;                              // de mon appui a mon siege, a cote d'un ami
    bool Vide() const { return !(assis | gestes | poses | forces | refus | pire | faux | sansVoiture | sansCorps | loin | moi); }
};
// kFaux : tout est la, et il n'est pas a sa place. kReste : descendu chez lui, et loin, sa copie est encore assise.
enum class Pourquoi : std::uint8_t { kGeste, kFaux, kReste, kSansVoiture, kSansCorps, kLoin };
// Un ami qui a une place. Une fois par image.
struct Attente {
    std::uint32_t vueA = 0, dure = 0;
    void Compter(Bilan& b, std::uint32_t t, Pourquoi p) {
        const std::uint32_t pas = vueA ? std::min<std::uint32_t>(t - vueA, 250u) : 0u;  // un chargement n'est pas une attente
        vueA = t ? t : 1;
        switch (p) {
            case Pourquoi::kGeste: return;
            case Pourquoi::kReste: b.faux += pas; return;
            case Pourquoi::kLoin: b.loin += pas; dure = 0; return;
            case Pourquoi::kFaux: b.faux += pas; break;
            case Pourquoi::kSansVoiture: b.sansVoiture += pas; break;
            case Pourquoi::kSansCorps: b.sansCorps += pas; break;
        }
        dure += pas;
        b.pire = std::max(b.pire, dure);
    }
    void Assis(Bilan& b) { ++b.assis; b.somme += dure; dure = vueA = 0; }
};

}  // namespace hnh_online::sieges
