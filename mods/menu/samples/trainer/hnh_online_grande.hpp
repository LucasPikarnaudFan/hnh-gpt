// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : la grande carte du jeu est-elle ouverte, et ou un lieu du monde tombe-t-il dessus ? Pour y ecrire le pseudo d'un ami a cote de sa fleche
// (hnh_online_noms.hpp). Le jeu, lui, ne garde jamais un nom ecrit a cote d'un point : il le montre sous le curseur et dans la liste.
//
// On ne fait que LIRE la memoire du jeu : aucune fonction n'est appelee, rien n'est ecrit, et une lecture impossible rend « pas de carte ».
// Lu dans le programme 1.0.2.1 (horodatage 1794606036), JAMAIS VU EN JEU :
//   - le jeu tient ses cartes dans deux cases (+228), qu'il parcourt a chaque image (0x6386B0) ; la grande porte le genre 0x0D90A8D1 (0x9F6150) et ne vit que
//     tant que son ecran est la (0x22F10C0) ; +19AA6 : 2, elle est chargee (0x9F5C60) ; +19AAA : pas zero, elle ne se dessine pas (0x9F5BF0) ;
//   - il a sa propre question « ou tombe ce lieu » (0x2A7D600) : quatre matrices de suite (0x4F1D350), une division par la profondeur (0x20B5230), puis par la
//     taille du dessin (+19A44, 0x1833EA0). Le resultat va de 0 a 1 depuis le coin en haut a gauche, vers la droite et vers le bas (son inverse, 0x2A7D690) ;
//   - il aplatit d'abord la hauteur des points par le nombre de +19A90 (0x6266D0, 0x2A5D4B0).
// Pas prouve : que ce dessin couvre toute la fenetre. S'il n'en a pas la forme, on n'ecrit rien (hnh_online_noms.hpp).
#pragma once
#include "hnh_online_carte.hpp"

#if defined(_WIN32)
struct HWND__;
struct tagRECT;
extern "C" {  // celles de Windows, sans tout windows.h dans le menu (comme hnh_aides.hpp)
__declspec(dllimport) HWND__* __stdcall GetForegroundWindow();
__declspec(dllimport) int __stdcall GetClientRect(HWND__* fenetre, tagRECT* cadre);
}
#pragma comment(lib, "user32.lib")
#endif

namespace hnh_online::grande {

inline constexpr carte::nom::Lue kLues[] = {
    {0x0638690u, 0x1cu, 0x1bfaa45a2c0ab90bull},   // ou est celui qui tient les cartes
    {0x06386b0u, 0x1eu, 0xd279f2c90d3a8a05ull},   // ses cases
    {0x1077450u, 0x75u, 0xb33d33fba456ced3ull},   // une carte a chaque image : ses drapeaux, ses points (+1A4E0)
    {0x09f5c60u, 0x0cu, 0xba4f0849b7de1029ull},   // chargee
    {0x09f5bf0u, 0x66u, 0x2eb57c6e0381307aull},   // cachee
    {0x09f6150u, 0x25du, 0xb7d0fcc680531f4eull},  // son genre
    {0x1833ea0u, 0x127u, 0x2e251adfdbe6143bull},  // la taille de son dessin, et ce qui aplatit la hauteur
    {0x2a6ee50u, 0xd7u, 0x1b99048919e0db36ull},   // sa naissance
    {0x2a7d600u, 0x58u, 0x76636238270d2761ull},   // ou tombe ce lieu
    {0x2a7d5d0u, 0x27u, 0x8ca0a457ee519daaull},
    {0x20b5230u, 0x7bu, 0xa8f905736939fa9full},
    {0x4f1d350u, 0x295u, 0x39b441d0c7d15eb3ull},  // les quatre matrices
};
// Ou est celui qui tient les cartes, et la liste des fonctions d'une carte. Les essais y mettent les leurs.
struct Programme { const carte::nom::Lue* lues; std::size_t combien; std::uint32_t tient, fonctions; };
inline Programme& Jeu() { static Programme p{kLues, sizeof(kLues) / sizeof(kLues[0]), 0x7bc7e60u, 0x630ebf8u}; return p; }
inline bool Relue() { return carte::nom::Conforme(carte::nom::Jeu().base, Jeu().lues, Jeu().combien); }

inline constexpr std::uint32_t kGenre = 0x0d90a8d1u, kCases = 0x228, kReperes = 0x1a4e0, kTaille = 0x19a44, kPlat = 0x19a90, kChargee = 0x19aa6, kCachee = 0x19aaa;
struct Vue {
    float m[4][4][4] = {};  // le monde, la camera, la perspective, l'ecran
    float large = 0, haute = 0, plat = 0;
};

// Faux : pas de grande carte a l'ecran.
inline bool Ouverte(Vue* v) {
    const std::uint64_t base = carte::nom::Jeu().base;
    std::uint64_t tient = 0, cases[2] = {};
    if (!base || !image::Lire(base + Jeu().tient, &tient, 8) || !tient || !image::Lire(tient + kCases, cases, sizeof(cases))) return false;
    for (const std::uint64_t la : cases) {
        std::uint64_t fonctions = 0;
        std::uint32_t genre = 0;
        std::uint8_t chargee = 0, cachee = 1;
        float taille[2] = {};
        if (!la || !image::Lire(la, &fonctions, 8) || fonctions != base + Jeu().fonctions || !image::Lire(la + kReperes + 0x930, &genre, 4) || genre != kGenre) continue;
        if (!image::Lire(la + kChargee, &chargee, 1) || !image::Lire(la + kCachee, &cachee, 1) || chargee != 2 || cachee) continue;
        if (!image::Lire(la + kTaille, taille, sizeof(taille)) || !image::Lire(la + kPlat, &v->plat, 4)) continue;
        if (!(taille[0] >= 64 && taille[0] <= 16384 && taille[1] >= 64 && taille[1] <= 16384) || !(std::fabs(v->plat) <= 100)) continue;
        // Les trois premieres se suivent, a partir du debut des points ; l'ecran est plus loin.
        if (!image::Lire(la + kReperes, v->m[0], 64) || !image::Lire(la + kReperes + 0x40, v->m[1], 64) || !image::Lire(la + kReperes + 0x80, v->m[2], 64)
            || !image::Lire(la + kReperes + 0x200, v->m[3], 64)) continue;
        v->large = taille[0], v->haute = taille[1];
        return true;
    }
    return false;
}
// De 0 a 1 sur le dessin de la carte, depuis le coin en haut a gauche. Faux : hors du dessin, ou un calcul qui ne veut rien dire.
inline bool Poser(const Vue& v, const reperes::Lieu& ou, float* x, float* y) {
    float p[4] = {ou.x, ou.y, ou.z * v.plat, 1.0f};
    for (const auto& m : v.m) {
        float q[4];
        for (int k = 0; k < 4; ++k) q[k] = p[0] * m[0][k] + p[1] * m[1][k] + p[2] * m[2][k] + p[3] * m[3][k];
        std::memcpy(p, q, sizeof(p));
    }
    if (!(std::fabs(p[3]) > 1e-6f)) return false;
    *x = p[0] / p[3] / v.large, *y = p[1] / p[3] / v.haute;
    return *x >= 0 && *x <= 1 && *y >= 0 && *y <= 1;  // « pas un nombre » n'est ni plus grand ni plus petit
}
// La forme de la fenetre du jeu, largeur sur hauteur. Zero : pas su.
inline float Fenetre() {
#if defined(_WIN32)
    alignas(8) std::int32_t c[4] = {};
    if (GetClientRect(GetForegroundWindow(), reinterpret_cast<tagRECT*>(c)) && c[2] > 0 && c[3] > 0) return static_cast<float>(c[2]) / static_cast<float>(c[3]);
#endif
    return 0;
}

}  // namespace hnh_online::grande
