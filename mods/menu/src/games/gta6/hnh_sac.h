// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : combien d'armes le jeu laisse dans le sac d'un heros, et de quoi l'agrandir.
//
// D'ou vient la limite (lu dans le programme, puis dans la partie du 29 decembre 2026 : une troisieme grosse arme « pas envoyee »).
// Le sac d'un heros porte sa partie « armes » a +190. Avant de prendre une arme, puis encore quand elle arrive (0xFD0E60, qui la
// retire si c'est non), le jeu demande « peut-il la porter » (0x1614B50) : pas plus de 2 armes longues (+234), 2 armes de poing (+238)
// et 1 arme de corps a corps (+244). Les armes a lancer et une partie du corps a corps n'ont pas de limite. A cote : les valeurs de
// depart, remises quand le jeu vide le sac (+23C, +240, +248), et le plafond que le jeu se donne lui-meme : 50 (+24C, +250). Une de ses
// fonctions de script regle deja la premiere, entre 0 et 50. Ici on met 50 partout, jamais plus.
//
// Un sac neuf copie ces nombres d'un bloc de 32 octets du programme (0x616ED20, lu a ce seul endroit). Le changer en memoire, avant que
// la partie se charge, evite que le jeu coupe un sac plein en relisant la sauvegarde. Rien n'est ecrit sur le disque.
//
// Lu dans le programme du jeu (Xbox 1.0.2.1, horodatage 1794606036), jamais essaye en jeu. Rien n'est branche si un octet differe ; les
// sacs qu'une mission prete ne sont jamais touches.
#pragma once
#include "hnh_objets.h"

namespace shvi::gta6::sac {

inline constexpr std::uint32_t kUsineOu = 0x616ED20, kTableSac = 0x6393B60, kTableArmes = 0x6396D00, kArmes = 0x190, kBornes = 0x230;
inline constexpr std::int32_t kPlafond = 50;
inline constexpr int kNombres = 9;  // +230 a +250, le dernier est ecrit par le constructeur
inline constexpr std::int32_t kUsine[kNombres] = {0, 2, 2, 2, 2, 1, 1, kPlafond, kPlafond};
inline constexpr std::int32_t kGrand[kNombres] = {0, 50, 50, 50, 50, 50, 50, kPlafond, kPlafond};
enum : std::int32_t { kLire = 0, kAgrandir = 1, kRemettre = 2 };

// Les octets attendus : « peut-il la porter » et ses trois limites, l'arrivee qui la redemande, le sac qu'on vide, la fonction de
// script qui passe du sac a ses armes, le constructeur, et les 32 octets qu'il copie.
inline constexpr objets::Site kSites[] = {
    {0x1614B50, 47, {0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0xF8, 0x01, 0x00, 0x00, 0x48, 0x85, 0xD2, 0x0F, 0x84, 0x9B, 0x00, 0x00, 0x00, 0x4C, 0x8B, 0x72, 0x28, 0x48, 0x89, 0xD3, 0x4D, 0x85, 0xF6, 0x0F, 0x84, 0x8B, 0x00, 0x00, 0x00, 0x48, 0x8B, 0x41, 0x08, 0x48, 0x89, 0xCE}},
    {0x1614BF8, 6, {0x2B, 0xBE, 0x34, 0x02, 0x00, 0x00}},
    {0x1614C39, 6, {0x2B, 0xBE, 0x38, 0x02, 0x00, 0x00}},
    {0x1614CD4, 6, {0x2B, 0xBE, 0x44, 0x02, 0x00, 0x00}},
    {0x1AAC848, 34, {0x8B, 0x96, 0x3C, 0x02, 0x00, 0x00, 0x48, 0x89, 0xF1, 0xE8, 0x7A, 0x00, 0x00, 0x00, 0x8B, 0x96, 0x40, 0x02, 0x00, 0x00, 0x48, 0x89, 0xF1, 0x48, 0x83, 0xC4, 0x28, 0x5F, 0x5E, 0xE9, 0x96, 0x01, 0x00, 0x00}},
    {0x4AA147E, 14, {0x48, 0x8D, 0x8F, 0x90, 0x01, 0x00, 0x00, 0x89, 0xF2, 0xE8, 0x44, 0xB4, 0x00, 0xFD}},
    {0xCDFDB0, 26, {0xC5, 0xFC, 0x28, 0x05, 0x68, 0xEF, 0x48, 0x05, 0x48, 0x89, 0xC8, 0xC5, 0xFC, 0x11, 0x01, 0xC7, 0x41, 0x20, 0x32, 0x00, 0x00, 0x00, 0xC5, 0xF8, 0x77, 0xC3}},
    {kUsineOu, 32, {0, 0, 0, 0, 2, 0, 0, 0, 2, 0, 0, 0, 2, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 50, 0, 0, 0}},
};

struct Acces {
    std::uintptr_t base = 0;
    explicit operator bool() const { return base != 0; }
};
inline Acces Find(const objets::Calls& c, std::uintptr_t base, std::size_t size, std::uint32_t* bad = nullptr) {
    if (bad) *bad = 0;
    Acces a;
    if (c && base && objets::detail::Pareil(kSites, base, size, bad) && kTableArmes + std::size_t{16} <= size) a.base = base;
    return a;
}

namespace detail {
// Sous le verrou. Les neuf nombres du sac de ce personnage : lus, et changes seulement si tout a la forme attendue.
inline std::int32_t Regler(const Acces& a, const objets::Calls& c, const objets::PedRef& ped, std::int32_t geste, std::int32_t* n) {
    using objets::detail::Lit;
    std::int32_t code = objets::kPasPret;
    auto* const sac = static_cast<std::uint8_t*>(objets::detail::Inventaire(c, ped, &code));
    if (!sac) return code;
    if (Lit<std::uintptr_t>(sac, 0) != a.base + kTableSac || Lit<std::uintptr_t>(sac, kArmes) != a.base + kTableArmes ||
        Lit<std::uintptr_t>(sac, kArmes + 8) != reinterpret_cast<std::uintptr_t>(sac))
        return objets::kPasPret;
    const std::uint32_t numero = objets::detail::Numero(c, sac);
    if (objets::detail::DeMission(numero)) return objets::kSacPrete;
    if (numero >> 24 != 0xC0) return objets::kPasParIci;  // le jeu ne limite que les heros
    volatile std::int32_t* const la = reinterpret_cast<volatile std::int32_t*>(sac + kArmes + kBornes);
    for (int k = 0; k < kNombres; ++k) n[k] = la[k];
    if (n[7] != kPlafond || n[8] != kPlafond) return objets::kPasPret;
    for (int k = 1; k < 7; ++k)
        if (n[k] < 0 || n[k] > kPlafond) return objets::kPasPret;
    if (geste == kLire) return objets::kFait;
    const std::int32_t* const voulu = geste == kAgrandir ? kGrand : kUsine;
    bool change = false;
    for (int k = 1; k < 7; ++k)
        if (n[k] != voulu[k]) {
            la[k] = voulu[k];
            change = true;
        }
    for (int k = 1; k < 7; ++k)
        if ((n[k] = la[k]) != voulu[k]) return objets::kPasEnvoye;
    return change ? objets::kFait : objets::kDeja;
}
}  // namespace detail

// Lire (0), agrandir (1), ou remettre les limites du jeu (2) pour le sac que ce heros porte. Remettre n'enleve aucune arme.
inline std::int32_t Regler(const Acces& a, const objets::Calls& c, const objets::PedRef& ped, std::int32_t geste, std::int32_t (&n)[kNombres]) {
    if (!a || !c) return objets::kAutreJeu;
    if (geste < kLire || geste > kRemettre) return objets::kHorsBornes;
    const objets::PedRef copie = ped;
    std::int32_t code = objets::kPasPret;
    c.prendre(c.verrou);
    __try {
        code = detail::Regler(a, c, copie, geste, n);
    } __finally {
        c.rendre(c.verrou);
    }
    return code;
}

// Ce que copiera le prochain sac neuf. L'appelant a rendu ces 32 octets ecrivables.
inline std::int32_t Usine(const Acces& a, bool grand) {
    if (!a) return objets::kAutreJeu;
    std::int32_t code = objets::kPasEnvoye;
    __try {
        volatile std::int32_t* const la = reinterpret_cast<volatile std::int32_t*>(a.base + kUsineOu);
        bool change = false;
        for (int k = 1; k < 7; ++k)
            if (const std::int32_t v = grand ? kGrand[k] : kUsine[k]; la[k] != v) {
                la[k] = v;
                change = true;
            }
        code = change ? objets::kFait : objets::kDeja;
    } __except (1) {
        code = objets::kPasEnvoye;
    }
    return code;
}

// Le choix garde par le menu, dans les premieres lignes de shvi\hnh_armes.txt : « sac 1 ».
inline bool ChoixGrand(const char* texte, std::size_t n) {
    for (std::size_t k = 0; k + 6 <= n; ++k)
        if ((!k || texte[k - 1] == '\n') && std::memcmp(texte + k, "sac 1", 5) == 0 && (texte[k + 5] == '\n' || texte[k + 5] == '\r')) return true;
    return false;
}

}  // namespace shvi::gta6::sac
