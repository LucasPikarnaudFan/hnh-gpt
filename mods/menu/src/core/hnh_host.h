// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : quand c'est notre moteur qui charge ce noyau, le menu est dessine par le panneau du moteur et les touches viennent
// de lui. Le noyau n'accroche alors ni la presentation des images (elle est deja prise par la generation d'images), ni la
// fenetre du jeu.
//
// Le moteur appelle, dans cet ordre : hnh_host, puis victory_on_title_mapped, puis hnh_key a chaque touche du menu. Quand son
// accueil est celui d'une fenetre (version 2), il rend aussi des ordres par hnh_order ; le menu les lit a son tour.
#pragma once
#include <cstdint>

namespace shvi::hnh {

struct Host {                  // ABI avec notre moteur
    std::uint32_t struct_size;  // sizeof
    std::uint32_t version;      // 1 : un panneau de texte ; 2 : une fenetre, qui rend des ordres
    void (*panel)(const char* utf8, std::uint32_t length, void* user);  // texte vide : cacher
    void* user;
};
static_assert(sizeof(Host) == 24);
inline constexpr std::uint32_t kPanneau = 1, kFenetre = 2;
inline constexpr std::uint32_t kOrdre = 512, kOrdres = 256;  // la taille d'un ordre, et combien on en garde

int SetHost(const Host* host);  // SHVI_OK, ou pourquoi c'est refuse
bool Present();                 // le moteur a donne son rappel
bool Fenetre();                 // et c'est une fenetre
void Panel(const char* utf8);   // nul ou vide : cacher
void Order(const char* utf8, std::uint32_t length);     // du moteur, de n'importe quel fil : garder cet ordre
std::int32_t NextOrder(char* out, std::int32_t size);   // le plus ancien, fini par un zero : sa longueur, ou 0 sans ordre

}  // namespace shvi::hnh
