// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : l'argent, les munitions, les outils et les deblocages, par les fonctions dont le jeu se sert lui-meme.
//
// Pourquoi ce fichier alors que hnh_items.h existe : VI_GIVE_ITEM_TO_PED_ASYNC ne donne que des ARMES. Sa preparation
// (0x192DA80) cherche l'objet dans la table des armes (0x81790) et rend « 0 » s'il n'y est pas (0x192DB9F). L'argent ne peut
// donc pas passer par la, quelle que soit la quantite demandee.
//
// Le reste passe par deux fonctions du moteur, sur l'inventaire du personnage : ajouter (0x2EC47E0) et retirer (0x2ED70E0).
// C'est ce que font l'effet « donner un objet » du jeu (0x42C0980), son jumeau « reprendre » (0x42C0890) et les objets que
// l'on ramasse (0x333C200). On les appelle comme lui, sous le verrou des fonctions de script. C'est une demande : le jeu la
// traite un peu plus tard, il faut relire la quantite apres. Il la rabote lui-meme a la place qui reste : demander trop
// remplit jusqu'au maximum, et quand il n'y a plus de place rien n'est envoye.
//
// Un deblocage (cloneur de cles, pistolet a crocheter...) est un etat range par nom, que les scripts lisent avec
// UNLOCK_IS_UNLOCKED. Aucune fonction de script ne le change ; le jeu le fait par 0x93E830, qui le cree s'il manque. On ne
// laisse creer que les noms connus (cinq outils, les codes de triche, les courses), seulement pour les ouvrir, et on relit
// le resultat. Sa table grandit toute seule ; sans place dans sa reserve, il ne cree rien (0x2B24F80), et la relecture le dit.
//
// Pendant certaines missions le personnage a un AUTRE sac (C0000006 a C0000008), vide a la fin : on n'y touche jamais.
//
// La deuxieme voie de l'argent : une somme sur une personne, que le joueur recoit en la depouillant. SET_PED_MONEY ecrit une
// case que le joueur ne recoit jamais (0x4BE03F0) ; le jeu lit la fiche de butin de la personne (0x4FA4E80), et c'est
// 0x2080C90 qui la remplit. On l'appelle avec deux bornes egales : la somme exacte.
//
// Lu dans le programme du jeu (Xbox 1.0.2.1, horodatage 1794606036), jamais essaye en jeu. Rien n'est branche si un seul
// octet attendu differe. Le garde-fou en ligne du noyau s'applique : tout est branche par nom, comme les autres.
#pragma once
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <initializer_list>

namespace shvi::gta6::objets {

inline constexpr std::uint32_t kBuild = 1794606036u;
inline constexpr std::uint32_t kRaison = 0xE4DF46D5u;  // joaat("default"), la raison que mettent les scripts
inline constexpr std::uint32_t kArgent = 0x7C407083u;  // joaat("currency_cash")

// Ce que rend chaque demande. Les memes nombres sont dans samples/trainer/hnh_objets.hpp (un essai les compare).
enum : std::int32_t {
    kFait = 1,                // la demande est partie, ou le deblocage est fait
    kDeja = 2,                // rien a changer
    kAutreJeu = -1,           // le programme charge n'est pas celui qui a ete lu
    kPasDePersonnage = -2,
    kPasDInventaire = -3,
    kObjetInconnu = -4,       // absent de la base des objets du jeu
    kHorsBornes = -5,
    kRienARetirer = -6,
    kPasEnvoye = -7,          // plus de place (maximum atteint), ou inventaire occupe
    kDeblocageInconnu = -8,   // absent de la table des deblocages du jeu
    kPasPret = -9,            // le jeu n'a pas encore charge ses tables
    kPasParIci = -10,         // une arme, un habit ou un drapeau d'histoire : pas par cette voie
    kSacPrete = -11,          // une mission lui prete un autre sac, vide a la fin
};

// Les bornes. Le jeu a les siennes en plus : il rabote ce qui ne tient pas.
inline constexpr std::int64_t kMonnaieParDemande = 1'000'000'000, kMonnaieTotal = 2'000'000'000, kNombreParDemande = 9'999;

struct alignas(16) PedRef {
    std::uint64_t lo = 0, hi = 0;
};

// Ce qui a ete lu et demande, pour le journal.
struct Bilan {
    std::uint32_t sorte = 0;    // la sorte de l'objet dans la base du jeu
    std::uint32_t sac = 0;      // le numero du sac (0 : pas lu)
    std::int64_t avant = -1;    // combien il en avait (-1 : pas lu)
    std::int64_t demande = 0;   // ce qui est parti : plus pour ajouter, moins pour retirer
};

// L'etat d'un deblocage, en bits ; et ce qu'on peut en demander : l'ouvrir, le refermer (il reste visible), ou lui remettre
// l'etat exact lu avant (kRemettre | bits).
enum : std::uint8_t { kNouveau = 1, kOuvert = 2, kVisible = 4 };
enum : std::int32_t { kRefermer = 0, kOuvrir = 1, kRemettre = 0x100 };

// Ce que 0x93E830 recoit : le nom, puis les bits voulus.
struct Voeu {
    std::uint32_t cle = 0;
    std::uint8_t bits = 0;
    std::uint8_t reste[3] = {};
};
static_assert(sizeof(Voeu) == 8 && offsetof(Voeu, bits) == 4);

using VerrouFn = void (*)(void* verrou);
using PersonneFn = const std::uint8_t* (*)(const PedRef* reference);  // l'objet d'un personnage, nul si ce n'en est pas un
using InventaireFn = void* (*)(std::uint32_t numero);
using AjouterFn = void (*)(void* inventaire, std::uint32_t* envoi, std::uint32_t objet, std::int64_t nombre, std::uint32_t raison, std::uint8_t* drapeau);
using RetirerFn = void (*)(void* inventaire, std::uint32_t* envoi, std::uint32_t objet, std::int64_t nombre, std::uint32_t raison);
using CompterFn = std::int64_t (*)(void* inventaire, std::uint32_t objet, std::uint64_t poche);
using TrouverFn = const std::uint8_t* (*)(const std::uint8_t* base, std::uint32_t objet);
using DeblocTrouverFn = const std::uint8_t* (*)(std::uint8_t* table, std::uint32_t cle);  // ses bits, nul s'il n'existe pas
using DeblocAppliquerFn = void (*)(std::uint8_t* table, const Voeu* voeu, std::uint32_t raison);
using PoserSurFn = void (*)(const std::int32_t* bornes, const void* const* qui);  // entre bornes[2] et bornes[3], sur la personne qui[1]
using ButinFn = const std::uint8_t* (*)(std::uint32_t numero);                    // la fiche de butin d'une personne, nulle si elle n'en a pas
using PocheFn = std::int64_t (*)(void* inventaire, std::uint32_t objet, std::uint32_t poche);

struct Calls {
    VerrouFn prendre = nullptr, rendre = nullptr;
    void* verrou = nullptr;
    PersonneFn personne = nullptr;
    InventaireFn inventaire = nullptr;
    AjouterFn ajouter = nullptr;
    RetirerFn retirer = nullptr;
    CompterFn compter = nullptr;
    TrouverFn trouver = nullptr;
    DeblocTrouverFn deblocTrouver = nullptr;
    DeblocAppliquerFn deblocAppliquer = nullptr;
    const std::uint32_t* aucun = nullptr;               // le numero d'envoi qui veut dire « rien n'est parti »
    const std::uint8_t* const* base = nullptr;          // la base des objets
    std::uint8_t* const* deblocages = nullptr;          // la table des deblocages
    std::uintptr_t debut = 0, fin = 0;                  // le programme charge : une fonction prise dans un objet du jeu doit y etre
    // Deux groupes a part : si leurs octets different, eux seuls manquent.
    PoserSurFn poserSur = nullptr;                      // une somme sur une personne : les deux, ou aucune
    ButinFn butin = nullptr;
    PocheFn poche = nullptr;                            // la somme d'une poche, pour le journal
    explicit operator bool() const {
        return prendre && rendre && verrou && personne && inventaire && ajouter && retirer && compter && trouver && deblocTrouver && deblocAppliquer &&
               aucun && base && deblocages;
    }
};

struct Site { std::uint32_t rva; std::uint8_t n; std::uint8_t bytes[52]; };
inline constexpr std::uint32_t kPersonne = 0x526E340, kInventaire = 0x4DD470, kAjouter = 0x2EC47E0, kAjouterFin = 0x2EC4932, kRetirer = 0x2ED70E0,
                               kRetirerFin = 0x2ED7144, kCompter = 0xB1EE10, kTrouver = 0xB1ED80, kConnu = 0x20A0480, kDebloque = 0x1500390,
                               kDeblocTrouver = 0x93E950, kDeblocAppliquer = 0x93E830, kPrendre = 0x4B40, kRendre = 0x4D9DAB0, kDemandeur = 0x3E8A2D0,
                               kDeblocCreer = 0x93E8F0, kSacNumero = 0x3EAEBF0, kSacDeMission = 0x13F4AB0, kPoserSur = 0x2080C90, kButin = 0x4FA4E80,
                               kPoche = 0xB1EF00;
inline constexpr std::uint32_t kVerrou = 0xAAD44E0, kAucun = 0xAB3CD80, kBase = 0xABB75A0, kDeblocages = 0xA922F90;
// Les octets attendus. Quatre morceaux ne sont la que pour l'adresse qu'ils contiennent, relue par les essais : la fin de
// « ajouter » (le numero « rien n'est parti »), « connu » (la base des objets), « debloque », ce que lit UNLOCK_IS_UNLOCKED (la
// table des deblocages), et une fonction de script des inventaires (le verrou). Trois autres pour ce qu'ils prouvent : le jeu
// cree un deblocage absent, il demande son numero a un sac par la deuxieme fonction de sa table, et C0000006 a C0000008 sont les
// sacs de mission. Aucun ne touche une lecture de gs:[58h], que notre moteur reecrit en chargeant le jeu : « retirer » est donc
// lu en deux morceaux, de part et d'autre.
inline constexpr Site kSites[] = {
    {kPersonne, 34, {0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x86, 0x8F, 0x1C, 0xFB, 0x48, 0x85, 0xC0, 0x74, 0x1E, 0x48, 0x89, 0xC6, 0x48, 0x8B, 0x00, 0xBA, 0x59, 0x16, 0x82, 0x94, 0x48, 0x89, 0xF1, 0xFF, 0x50, 0x08, 0x84, 0xC0}},
    {kInventaire, 27, {0x48, 0x83, 0xEC, 0x28, 0xE8, 0x17, 0x00, 0x00, 0x00, 0x48, 0x85, 0xC0, 0x74, 0x09, 0x48, 0x8B, 0x40, 0x18, 0x48, 0x83, 0xC4, 0x28, 0xC3, 0x31, 0xC0, 0xEB, 0xF7}},
    {kAjouter, 33, {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0x48, 0x03, 0x00, 0x00, 0x4C, 0x8B, 0xAC, 0x24, 0xB8, 0x03, 0x00, 0x00, 0x8B, 0xAC, 0x24, 0xB0, 0x03, 0x00}},
    {kAjouterFin, 17, {0xE8, 0x69, 0x62, 0xEE, 0xFD, 0xEB, 0x25, 0x8B, 0x05, 0x41, 0x84, 0xC7, 0x07, 0x89, 0x06, 0xEB, 0x35}},
    {kRetirer, 15, {0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x48, 0x8B, 0x05, 0x3D, 0x1A, 0xF3, 0x03}},
    {kRetirerFin, 35, {0x4C, 0x8D, 0x54, 0x24, 0x47, 0x89, 0x44, 0x24, 0x28, 0xC7, 0x44, 0x24, 0x38, 0x00, 0x00, 0x00, 0x00, 0xC7, 0x44, 0x24, 0x20, 0x00, 0x21, 0x21, 0xA1, 0x4C, 0x89, 0x54, 0x24, 0x30, 0xE8, 0x89, 0xA7, 0xFE, 0xFF}},
    {kCompter, 42, {0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0xB0, 0x00, 0x00, 0x00, 0x48, 0xC7, 0x44, 0x24, 0x20, 0x00, 0x00, 0x00, 0x00, 0x85, 0xD2, 0x0F, 0x84, 0xC4, 0x00, 0x00, 0x00, 0x48, 0x89, 0xCE, 0x89, 0xD7, 0x89, 0xD1, 0x4C, 0x89, 0xC2, 0xE8, 0x96, 0xB0, 0x81, 0x02}},
    {kTrouver, 28, {0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x89, 0xD6, 0x48, 0x89, 0xCF, 0xE8, 0x80, 0xFB, 0xE1, 0xFF, 0x84, 0xC0, 0x74, 0x13, 0x89, 0xF1, 0xE8, 0x35, 0xAA, 0x81, 0x02, 0x48}},
    {kConnu, 29, {0x48, 0x83, 0xEC, 0x28, 0x89, 0xCA, 0x48, 0x8B, 0x0D, 0x13, 0x71, 0xB1, 0x08, 0xE8, 0xEE, 0xE8, 0xA7, 0xFE, 0x48, 0x85, 0xC0, 0x0F, 0x95, 0xC0, 0x48, 0x83, 0xC4, 0x28, 0xC3}},
    {kDebloque, 52, {0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x8B, 0x3D, 0xF3, 0x2B, 0x42, 0x09, 0x89, 0xCE, 0x89, 0xF2, 0x44, 0x8A, 0x47, 0x48, 0x48, 0x89, 0xF9, 0x41, 0x80, 0xE0, 0x02, 0x41, 0xD0, 0xE8, 0xE8, 0x2C, 0x00, 0x00, 0x00, 0x84, 0xC0, 0x74, 0x13, 0x48, 0x89, 0xF9, 0x89, 0xF2, 0x41, 0xB0, 0x02, 0x48, 0x83, 0xC4, 0x28}},
    {kDeblocTrouver, 26, {0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x8D, 0x71, 0x28, 0x48, 0x89, 0xCB, 0x89, 0xD7, 0x48, 0x89, 0xF1, 0xE8, 0xD8, 0x61, 0x6C, 0xFF, 0x8B, 0x13}},
    {kDeblocAppliquer, 48, {0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x44, 0x89, 0xC3, 0x48, 0x89, 0xD7, 0x48, 0x89, 0xCE, 0xE8, 0xCA, 0x00, 0x00, 0x00, 0x84, 0xC0, 0x0F, 0x85, 0x91, 0x00, 0x00, 0x00, 0x8A, 0x56, 0x48, 0x81, 0xFB, 0xB7, 0xB4, 0x6C, 0xC3, 0x0F, 0x94, 0xC0, 0x81, 0xFB, 0x31, 0x7A, 0x1E, 0x78}},
    {kPrendre, 18, {0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x8B, 0x69, 0x1C, 0x48, 0x8B, 0x19}},
    {kRendre, 18, {0x48, 0x8B, 0x01, 0xFF, 0x49, 0x10, 0x75, 0x2A, 0x49, 0xB8, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF}},
    {kDemandeur, 30, {0x56, 0x57, 0x48, 0x83, 0xEC, 0x38, 0x83, 0x79, 0x10, 0x00, 0x48, 0x89, 0xCE, 0x78, 0x3B, 0x48, 0x8D, 0x3D, 0xFA, 0xA1, 0xC4, 0x06, 0x48, 0x89, 0xF9, 0xE8, 0x52, 0xA8, 0x17, 0xFC}},
    {kDeblocCreer, 21, {0x8B, 0x17, 0x48, 0x89, 0xF1, 0xE8, 0x86, 0x66, 0x1E, 0x02, 0x48, 0x85, 0xC0, 0x0F, 0x85, 0x79, 0xFF, 0xFF, 0xFF, 0xEB, 0x9C}},
    {kSacNumero, 21, {0x48, 0x8B, 0x06, 0x48, 0x89, 0xF1, 0xFF, 0x50, 0x08, 0x89, 0xC1, 0x48, 0x83, 0xC4, 0x20, 0x5E, 0xE9, 0xAB, 0x5E, 0x54, 0xFD}},
    {kSacDeMission, 13, {0x81, 0xC1, 0xFA, 0xFF, 0xFF, 0x3F, 0x83, 0xF9, 0x03, 0x0F, 0x92, 0xC0, 0xC3}},
};
// Mettre une somme sur une personne : la fonction (son debut, et la fin qui ecrit a +1F0), la fiche de butin, et les deux
// endroits ou le jeu la lit pour le joueur : le depouillement, et la liste du butin (rien si negatif, ou bit 4 de +182).
inline constexpr Site kSitesButin[] = {
    {kPoserSur, 32, {0x56, 0x57, 0x48, 0x83, 0xEC, 0x48, 0x8B, 0x79, 0x08, 0x8B, 0x41, 0x0C, 0x29, 0xF8, 0x7E, 0x43, 0x48, 0x8B, 0x0D, 0xE1, 0x4E, 0xD7, 0x04, 0xFF, 0xC0, 0x41, 0x89, 0xC8, 0x48, 0xC1, 0xE9, 0x20}},
    {0x2080CE3, 33, {0x48, 0x8B, 0x72, 0x08, 0x8B, 0x8E, 0x9C, 0x00, 0x00, 0x00, 0xE8, 0x6E, 0x9D, 0x98, 0xFE, 0x48, 0x85, 0xC0, 0x74, 0x0D, 0x89, 0xB8, 0xF0, 0x01, 0x00, 0x00, 0x48, 0x83, 0xC4, 0x48, 0x5F, 0x5E, 0xC3}},
    {kButin, 32, {0xB8, 0x11, 0x05, 0x00, 0x00, 0x48, 0x8D, 0x15, 0x24, 0xA5, 0xC1, 0x05, 0xC4, 0xE2, 0x78, 0xF7, 0xC1, 0x4C, 0x69, 0xC0, 0x38, 0x02, 0x00, 0x00, 0x41, 0x8B, 0x44, 0x10, 0x14, 0x85, 0xC0, 0x74}},
    {0x333CB04, 24, {0x89, 0xE9, 0xE8, 0x75, 0x83, 0xC6, 0x01, 0x48, 0x85, 0xC0, 0x74, 0x0C, 0x44, 0x8B, 0xB0, 0xF0, 0x01, 0x00, 0x00, 0x45, 0x85, 0xF6, 0x7F, 0x1D}},
    {0xB4940C, 38, {0xE8, 0x6F, 0xBA, 0x45, 0x04, 0x48, 0x85, 0xC0, 0x0F, 0x84, 0x09, 0x02, 0x00, 0x00, 0x48, 0x89, 0xC7, 0x8B, 0x80, 0xF0, 0x01, 0x00, 0x00, 0x85, 0xC0, 0x0F, 0x88, 0xE7, 0x00, 0x00, 0x00, 0xF6, 0x87, 0x82, 0x01, 0x00, 0x00, 0x04}},
};
// Compter une poche, et les endroits ou le total du jeu (0xB7CAA0) nomme les cinq poches de l'argent.
inline constexpr Site kSitesPoches[] = {
    {kPoche, 32, {0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0xA0, 0x00, 0x00, 0x00, 0x48, 0x89, 0xCE, 0x89, 0x54, 0x24, 0x2C, 0x48, 0xC7, 0x44, 0x24, 0x30, 0x00, 0x00, 0x00, 0x00, 0x44, 0x89, 0xC7, 0x8B, 0x49, 0x0C}},
    {0xB7CA15, 16, {0xBA, 0x83, 0x70, 0x40, 0x7C, 0x41, 0xB8, 0x61, 0xDE, 0xF2, 0x96, 0xE9, 0xDB, 0x24, 0xFA, 0xFF}},
    {0xB7C9C5, 16, {0xBA, 0x83, 0x70, 0x40, 0x7C, 0x41, 0xB8, 0x10, 0x87, 0x76, 0xA1, 0xE9, 0x2B, 0x25, 0xFA, 0xFF}},
    {0xB7C94B, 41, {0xBA, 0x83, 0x70, 0x40, 0x7C, 0x41, 0xB8, 0x3A, 0xA7, 0x5A, 0x54, 0x48, 0x89, 0xCE, 0xE8, 0xA2, 0x25, 0xFA, 0xFF, 0x48, 0x89, 0xF1, 0xBA, 0x83, 0x70, 0x40, 0x7C, 0x41, 0xB8, 0xDC, 0xBC, 0xC9, 0x3C, 0x48, 0x89, 0xC7, 0xE8, 0x8C, 0x25, 0xFA, 0xFF}},
    {0xB7CADF, 19, {0xBA, 0x83, 0x70, 0x40, 0x7C, 0x41, 0xB8, 0xCB, 0x76, 0x06, 0x06, 0x48, 0x01, 0xDF, 0xE8, 0x0E, 0x24, 0xFA, 0xFF}},
};

namespace detail {
// Tous ces octets sont-ils la ? `bad` : le premier endroit qui differe.
template <std::size_t N>
inline bool Pareil(const Site (&sites)[N], std::uintptr_t base, std::size_t size, std::uint32_t* bad) {
    for (const Site& s : sites) {
        if (s.rva + std::size_t{s.n} > size || std::memcmp(reinterpret_cast<const void*>(base + s.rva), s.bytes, s.n) != 0) {
            if (bad) *bad = s.rva;
            return false;
        }
    }
    return true;
}
}  // namespace detail

// Les fonctions, ou rien si le jeu charge n'est pas exactement celui qui a ete lu. `bad` : la premiere qui differe ; `manque` : la
// meme chose pour les deux groupes a part.
inline Calls Find(std::uint32_t build, std::uintptr_t base, std::size_t size, std::uint32_t* bad = nullptr, std::uint32_t* manque = nullptr) {
    if (bad) *bad = 0;
    if (manque) *manque = 0;
    if (build != kBuild || !base) return {};
    if (!detail::Pareil(kSites, base, size, bad)) return {};
    for (const std::uint32_t donnee : {kVerrou + 0x20u, kAucun + 4u, kBase + 8u, kDeblocages + 8u})
        if (donnee > size) return {};
    Calls c;
    c.prendre = reinterpret_cast<VerrouFn>(base + kPrendre);
    c.rendre = reinterpret_cast<VerrouFn>(base + kRendre);
    c.verrou = reinterpret_cast<void*>(base + kVerrou);
    c.personne = reinterpret_cast<PersonneFn>(base + kPersonne);
    c.inventaire = reinterpret_cast<InventaireFn>(base + kInventaire);
    c.ajouter = reinterpret_cast<AjouterFn>(base + kAjouter);
    c.retirer = reinterpret_cast<RetirerFn>(base + kRetirer);
    c.compter = reinterpret_cast<CompterFn>(base + kCompter);
    c.trouver = reinterpret_cast<TrouverFn>(base + kTrouver);
    c.deblocTrouver = reinterpret_cast<DeblocTrouverFn>(base + kDeblocTrouver);
    c.deblocAppliquer = reinterpret_cast<DeblocAppliquerFn>(base + kDeblocAppliquer);
    c.aucun = reinterpret_cast<const std::uint32_t*>(base + kAucun);
    c.base = reinterpret_cast<const std::uint8_t* const*>(base + kBase);
    c.deblocages = reinterpret_cast<std::uint8_t* const*>(base + kDeblocages);
    c.debut = base;
    c.fin = base + size;
    if (detail::Pareil(kSitesPoches, base, size, manque)) c.poche = reinterpret_cast<PocheFn>(base + kPoche);
    if (detail::Pareil(kSitesButin, base, size, manque)) {
        c.poserSur = reinterpret_cast<PoserSurFn>(base + kPoserSur);
        c.butin = reinterpret_cast<ButinFn>(base + kButin);
    }
    return c;
}

// Les sortes d'objets qui se comptent, donc qui se donnent par ici. Une arme (E68A4A98) passe par HNH_GIVE_ITEM, un habit
// (C2286F01, B9B40A57) par la page « Apparence » ; le reste n'est pas un objet que l'on porte.
// Relevees dans la base du jeu le 29 decembre 2026 (27 114 objets, 27 sortes). Ni « protection », ni « sante », ni « trousse » n'y sont :
// les soins sont des choses a consommer, et le gilet est un vetement (samples/trainer/hnh_gilet.hpp).
inline constexpr std::uint32_t kSorteMonnaie = 0xBE9763A8u, kSorteMunitions = 0x125B4637u, kSorteOutils = 0xF5E1198Bu, kSorteConsommable = 0x7C503D13u;
// Les outils connus par leur nom : cloneur de cles, pistolet a crocheter, disqueuse, brouilleur de sachets, tige de portiere.
inline constexpr std::uint32_t kOutils[] = {0x80718941u, 0xEE916660u, 0x4585125Au, 0x8642D967u, 0xB1A3C751u};
inline constexpr bool EstOutil(std::uint32_t cle) {
    for (const std::uint32_t o : kOutils)
        if (cle == o) return true;
    return false;
}
// Les codes de triche (unlock_cheat_*) et les courses (unlock_racing_*, unlock_race_challenge_*) du jeu : les deux listes du menu
// (samples/trainer/hnh_catalogue.hpp), comparees par les essais.
inline constexpr std::uint32_t kTriches[] = {
    0x008ED056u, 0x19129EC4u, 0x1DBF68A3u, 0x3ADB11E6u, 0x469E81ECu, 0x64957D65u, 0x65F55E03u, 0x6C8E9CD4u, 0x6F326B08u, 0x7F287FC1u, 0x813BB5B8u, 0x9DEE5781u,
    0xAA4633E9u, 0xB4D6E48Eu, 0xC8EBD173u, 0xF57F51BFu, 0x04D370A8u, 0x0E0AC767u, 0x139E9B12u, 0x17F89863u, 0x1E0527B4u, 0x2429A411u, 0x26404EC9u, 0x2891BFCCu,
    0x298F1645u, 0x2F1E4968u, 0x474DB6D9u, 0x6A5DE5C5u, 0x8D026B8Au, 0x9CD9EBEFu, 0xA7AD0FDAu, 0xAFBB1143u, 0xB92C5887u, 0xBB1B89C4u, 0xC6D9590Bu, 0xD0A22D4Cu,
    0xD6B40416u, 0xE13DE1D8u, 0xF0623E2Au, 0xFDE0F9EEu, 0x56BB6E7Cu, 0x5B080184u, 0x5B9E0288u, 0x6CD2A519u, 0x7EC5C8FFu, 0x8053CBF3u, 0x853F816Fu, 0x90676C42u,
    0x91E96F1Eu, 0x92817186u, 0x980126F2u, 0x9B194B6Fu, 0xA43F93F2u, 0xA8D04890u, 0xB5FE376Fu, 0xBB75EDDFu, 0xBB7EEDEDu, 0xD32171B5u, 0xD5998D92u, 0xE117791Cu,
    0xF1BBDA66u,
};
inline constexpr std::uint32_t kCourses[] = {
    0x00FD99BFu, 0x11158C72u, 0x3AF74D50u, 0x7EFB3C56u, 0xEEDFADAFu, 0xF02A9431u, 0x13663CA8u, 0x7877AD26u, 0x7A771ECCu, 0x9A77AD5Eu, 0x9F5AF4B9u, 0xA6FC9164u,
    0xC1C5AE31u, 0xC52E4FBEu, 0xC74BE3E7u, 0xCE7D6D3Eu, 0xF11C2F33u,
};
// Ce que le jeu peut creer a notre demande quand sa table ne l'a pas encore : ces noms-la, et rien d'autre.
inline constexpr bool SeCree(std::uint32_t cle) {
    for (const std::uint32_t t : kTriches)
        if (cle == t) return true;
    for (const std::uint32_t t : kCourses)
        if (cle == t) return true;
    return EstOutil(cle);
}
// Les poches de l'argent, dans l'ordre du total du jeu. Un achat paie avec la premiere, sinon avec la troisieme.
inline constexpr std::uint32_t kPoches[] = {0x96F2DE61u, 0xA1768710u, 0x545AA73Au, 0x3CC9BCDCu, 0x060676CBu};
inline constexpr std::int32_t kNombresDesPoches = 1 + sizeof(kPoches) / sizeof(kPoches[0]);  // le numero du sac d'abord
// Deux drapeaux d'histoire ranges parmi les deblocages (« histoire terminee », un palier de Randy) : jamais touches.
inline constexpr std::uint32_t kHistoire[] = {0xCA39875Fu, 0x05BE160Eu};

inline constexpr bool EstMonnaie(std::uint32_t sorte, std::uint32_t objet) { return sorte == kSorteMonnaie || objet == kArgent; }
inline constexpr bool SeDonne(std::uint32_t sorte, std::uint32_t objet) {
    if (EstMonnaie(sorte, objet)) return true;
    for (const std::uint32_t s : {kSorteMunitions, kSorteOutils, kSorteConsommable})
        if (sorte == s) return true;
    return EstOutil(objet);
}

namespace detail {
template <class T> inline T Lit(const std::uint8_t* p, std::size_t ou) {
    T v;
    std::memcpy(&v, p + ou, sizeof(T));
    return v;
}
// Tout ce qui suit s'appelle sous le verrou.
inline const std::uint8_t* Fiche(const Calls& c, std::uint32_t objet, std::int32_t* code) {
    const std::uint8_t* base = *c.base;
    const std::uint8_t* fiche = base && objet ? c.trouver(base, objet) : nullptr;
    *code = !base ? kPasPret : fiche ? kFait : kObjetInconnu;
    return fiche;
}
inline void* Inventaire(const Calls& c, const PedRef& ped, std::int32_t* code) {
    const std::uint8_t* personne = ped.lo ? c.personne(&ped) : nullptr;
    void* inventaire = personne ? c.inventaire(Lit<std::uint32_t>(personne, 0x9C)) : nullptr;
    *code = !personne ? kPasDePersonnage : inventaire ? kFait : kPasDInventaire;
    return inventaire;
}
// Le numero d'un sac : le jeu le demande au sac lui-meme, par la deuxieme fonction de sa table. 0 si cette adresse n'est pas dans
// le programme charge.
inline std::uint32_t Numero(const Calls& c, void* inventaire) {
    const auto dedans = [&c](std::uintptr_t a) { return a >= c.debut && a < c.fin && c.fin - a >= 16; };
    const auto table = Lit<std::uintptr_t>(static_cast<const std::uint8_t*>(inventaire), 0);
    if (!dedans(table)) return 0;
    const auto fonction = Lit<std::uintptr_t>(reinterpret_cast<const std::uint8_t*>(table), 8);
    return dedans(fonction) ? reinterpret_cast<std::uint32_t (*)(void*)>(fonction)(inventaire) : 0;
}
inline constexpr bool DeMission(std::uint32_t sac) { return sac - 0xC0000006u < 3; }  // 0x13F4AB0
inline std::uint8_t* Deblocages(const Calls& c) {
    std::uint8_t* table = *c.deblocages;
    return table && Lit<std::uint32_t>(table, 0) && Lit<std::uint32_t>(table, 4) ? table : nullptr;
}
}  // namespace detail

enum class Geste { kAjouter, kRetirer, kFixer };

namespace detail {
inline std::int32_t Changer(const Calls& c, const PedRef& ped, std::uint32_t objet, Geste geste, std::int64_t nombre, Bilan& b) {
    std::int32_t code = kPasPret;
    const std::uint8_t* fiche = Fiche(c, objet, &code);
    if (!fiche) return code;
    b.sorte = Lit<std::uint32_t>(fiche, 0x10);
    if (!SeDonne(b.sorte, objet)) return kPasParIci;
    const bool monnaie = EstMonnaie(b.sorte, objet);
    const std::int64_t parDemande = monnaie ? kMonnaieParDemande : kNombreParDemande, total = monnaie ? kMonnaieTotal : kNombreParDemande;
    if (nombre < (geste == Geste::kFixer ? 0 : 1) || nombre > (geste == Geste::kFixer ? total : parDemande)) return kHorsBornes;
    void* inventaire = Inventaire(c, ped, &code);
    if (!inventaire) return code;
    b.avant = c.compter(inventaire, objet, 0);
    b.sac = Numero(c, inventaire);
    if (DeMission(b.sac)) return kSacPrete;
    if (geste == Geste::kFixer) {
        if (nombre == b.avant) return kDeja;
        geste = nombre > b.avant ? Geste::kAjouter : Geste::kRetirer;
        nombre = nombre > b.avant ? nombre - b.avant : b.avant - nombre;
    } else if (geste == Geste::kAjouter && monnaie) {
        if (b.avant >= total) return kHorsBornes;
        if (nombre > total - b.avant) nombre = total - b.avant;
    }
    if (geste == Geste::kRetirer) {
        if (b.avant <= 0) return kRienARetirer;
        if (nombre > b.avant) nombre = b.avant;
    }
    std::uint32_t envoi = *c.aucun;
    if (geste == Geste::kAjouter) {
        std::uint8_t drapeau = 0;
        c.ajouter(inventaire, &envoi, objet, nombre, kRaison, &drapeau);
    } else {
        c.retirer(inventaire, &envoi, objet, nombre, kRaison);
    }
    if (envoi == *c.aucun) return kPasEnvoye;
    b.demande = geste == Geste::kAjouter ? nombre : -nombre;
    return kFait;
}
inline std::int32_t Debloquer(const Calls& c, std::uint32_t cle, std::int32_t souhait, std::int32_t& avant) {
    for (const std::uint32_t h : kHistoire)
        if (cle == h) return kPasParIci;
    if (souhait != kRefermer && souhait != kOuvrir && (souhait < kRemettre || souhait > kRemettre + 0xFF)) return kHorsBornes;
    std::uint8_t* table = Deblocages(c);
    if (!table) return kPasPret;
    const std::uint8_t* bits = cle ? c.deblocTrouver(table, cle) : nullptr;
    if (!bits && !(souhait == kOuvrir && SeCree(cle))) return kDeblocageInconnu;
    avant = bits ? *bits : 0;  // absent : le jeu le cree lui-meme, ferme, puis lui donne ces bits
    Voeu voeu;
    voeu.cle = cle;
    voeu.bits = static_cast<std::uint8_t>(souhait == kOuvrir ? avant | kOuvert | kVisible : souhait == kRefermer ? avant & ~kOuvert : souhait);
    if (((voeu.bits ^ avant) & ~kNouveau) == 0) return kDeja;  // le jeu garde lui-meme la marque « nouveau »
    c.deblocAppliquer(table, &voeu, kRaison);
    bits = c.deblocTrouver(table, cle);  // relu : la table a pu bouger
    if (!bits) {
        avant = -1;
        return kDeblocageInconnu;
    }
    return ((*bits ^ voeu.bits) & (kOuvert | kVisible)) == 0 ? kFait : kPasEnvoye;
}
// Deux bornes egales : la somme exacte, sans tirage au sort. Le jeu cree la fiche de butin si elle manque ; s'il remet cela a
// plus tard, la relecture le dit.
inline std::int32_t PoserSur(const Calls& c, const PedRef& joueur, const PedRef& ped, std::int64_t somme, std::int64_t& dessus) {
    if (somme < 1 || somme > kMonnaieParDemande) return kHorsBornes;
    std::int32_t code = kPasPret;
    void* inventaire = Inventaire(c, joueur, &code);
    if (!inventaire) return code;
    if (DeMission(Numero(c, inventaire))) return kSacPrete;  // il la depouillerait pour un sac vide a la fin
    const std::uint8_t* personne = ped.lo ? c.personne(&ped) : nullptr;
    if (!personne || personne == c.personne(&joueur)) return kPasDePersonnage;
    const std::int32_t n = static_cast<std::int32_t>(somme), bornes[4] = {0, 0, n, n};
    const void* const qui[2] = {nullptr, personne};
    c.poserSur(bornes, qui);
    const std::uint8_t* fiche = c.butin(Lit<std::uint32_t>(personne, 0x9C));
    if (fiche) dessus = Lit<std::int32_t>(fiche, 0x1F0);
    return fiche && dessus == n && !(fiche[0x182] & 4) ? kFait : kPasEnvoye;
}
}  // namespace detail

// Ajouter, retirer, ou mettre a une quantite. Le verrou est rendu meme si le jeu fait une faute en route (l'appelant
// l'attrape). Retirer plus que ce qu'il a retire tout ; ajouter de l'argent s'arrete a la borne du total.
inline std::int32_t Changer(const Calls& c, const PedRef& ped, std::uint32_t objet, Geste geste, std::int64_t nombre, Bilan* bilan = nullptr) {
    Bilan b;
    std::int32_t code = kAutreJeu;
    if (c) {
        const PedRef copie = ped;
        c.prendre(c.verrou);
        __try {
            code = detail::Changer(c, copie, objet, geste, nombre, b);
        } __finally {
            c.rendre(c.verrou);
        }
    }
    if (bilan) *bilan = b;
    return code;
}

// Combien le personnage en a, ou un code (toujours negatif).
inline std::int64_t Compter(const Calls& c, const PedRef& ped, std::uint32_t objet) {
    if (!c) return kAutreJeu;
    const PedRef copie = ped;
    std::int64_t combien = 0;
    c.prendre(c.verrou);
    __try {
        std::int32_t code = kPasPret;
        void* inventaire = detail::Fiche(c, objet, &code) ? detail::Inventaire(c, copie, &code) : nullptr;
        combien = inventaire ? c.compter(inventaire, objet, 0) : code;
    } __finally {
        c.rendre(c.verrou);
    }
    return combien;
}

// La sorte d'un objet dans la base du jeu ; 0 si le jeu ne le connait pas.
inline std::uint32_t Sorte(const Calls& c, std::uint32_t objet) {
    if (!c) return 0;
    std::uint32_t sorte = 0;
    c.prendre(c.verrou);
    __try {
        std::int32_t code = kPasPret;
        const std::uint8_t* fiche = detail::Fiche(c, objet, &code);
        if (fiche) sorte = detail::Lit<std::uint32_t>(fiche, 0x10);
    } __finally {
        c.rendre(c.verrou);
    }
    return sorte;
}

// Les objets d'une sorte (0 : tous), dans l'ordre de la base. Rend combien il y en a, meme au dela de `max`, ou un code.
// Que des lectures, protegees : une adresse perdue rend « pas pret ».
inline std::int32_t Lister(const Calls& c, std::uint32_t sorte, std::uint32_t* out, std::int32_t max) {
    if (!c) return kAutreJeu;
    std::int32_t n = 0;
    c.prendre(c.verrou);
    __try {
        __try {
            const std::uint8_t* base = *c.base;
            const auto* e = base ? detail::Lit<const std::uint8_t*>(base, 0x58) : nullptr;
            const std::uint32_t combien = e ? detail::Lit<std::uint16_t>(base, 0x60) : 0;
            if (!combien) n = kPasPret;
            for (std::uint32_t i = 0; i < combien; ++i, e += 0x68) {
                if (sorte && detail::Lit<std::uint32_t>(e, 0x18) != sorte) continue;
                if (out && n < max) out[n] = detail::Lit<std::uint32_t>(e, 0);
                ++n;
            }
        } __except (1) {
            n = kPasPret;
        }
    } __finally {
        c.rendre(c.verrou);
    }
    return n;
}

// Les bits d'un deblocage (kOuvert...), ou un code (toujours negatif).
inline std::int32_t EtatDeblocage(const Calls& c, std::uint32_t cle) {
    if (!c) return kAutreJeu;
    std::int32_t etat = kPasPret;
    c.prendre(c.verrou);
    __try {
        std::uint8_t* table = detail::Deblocages(c);
        const std::uint8_t* bits = table && cle ? c.deblocTrouver(table, cle) : nullptr;
        if (table) etat = bits ? *bits : kDeblocageInconnu;
    } __finally {
        c.rendre(c.verrou);
    }
    return etat;
}

// Ouvrir, refermer, ou remettre comme avant. `avant` : ses bits avant, -1 s'ils n'ont pas ete lus.
inline std::int32_t Debloquer(const Calls& c, std::uint32_t cle, std::int32_t souhait, std::int32_t* avant = nullptr) {
    std::int32_t code = kAutreJeu, bits = -1;
    if (c) {
        c.prendre(c.verrou);
        __try {
            code = detail::Debloquer(c, cle, souhait, bits);
        } __finally {
            c.rendre(c.verrou);
        }
    }
    if (avant) *avant = bits;
    return code;
}

// Mettre une somme sur une personne : le joueur la recoit s'il la depouille. `dessus` : ce qu'elle a maintenant sur elle, -1 sans
// fiche de butin. A l'appelant de la choisir vivante, humaine et hors d'une mission.
inline std::int32_t PoserSur(const Calls& c, const PedRef& joueur, const PedRef& ped, std::int64_t somme, std::int64_t* dessus = nullptr) {
    std::int32_t code = kAutreJeu;
    std::int64_t lu = -1;
    if (c && c.poserSur && c.butin) {
        const PedRef lui = joueur, elle = ped;
        c.prendre(c.verrou);
        __try {
            code = detail::PoserSur(c, lui, elle, somme, lu);
        } __finally {
            c.rendre(c.verrou);
        }
    }
    if (dessus) *dessus = lu;
    return code;
}

// Le numero du sac, puis la somme de chaque poche. Rend combien de nombres il y a (kNombresDesPoches), ou un code. Pour le
// journal : c'est ce qui dira si l'argent donne est dans une poche qui paie.
inline std::int32_t Poches(const Calls& c, const PedRef& ped, std::int64_t* out, std::int32_t max) {
    if (!c || !c.poche) return kAutreJeu;
    const PedRef copie = ped;
    std::int64_t lu[kNombresDesPoches] = {};
    std::int32_t code = kPasPret;
    c.prendre(c.verrou);
    __try {
        void* inventaire = detail::Inventaire(c, copie, &code);
        if (inventaire) {
            lu[0] = detail::Numero(c, inventaire);
            for (std::int32_t i = 1; i < kNombresDesPoches; ++i) lu[i] = c.poche(inventaire, kArgent, kPoches[i - 1]);
        }
    } __finally {
        c.rendre(c.verrou);
    }
    if (code != kFait) return code;
    for (std::int32_t i = 0; out && i < kNombresDesPoches && i < max; ++i) out[i] = lu[i];
    return kNombresDesPoches;
}

// La raison, pour le journal.
inline const char* Raison(std::int32_t code) {
    switch (code) {
        case kFait: return "fait";
        case kDeja: return "deja comme demande, rien a faire";
        case kAutreJeu: return "refuse : le programme du jeu n'est pas celui qui a ete lu";
        case kPasDePersonnage: return "refuse : pas de personnage";
        case kPasDInventaire: return "refuse : ce personnage n'a pas d'inventaire";
        case kObjetInconnu: return "refuse : le jeu ne connait pas cet objet";
        case kHorsBornes: return "refuse : quantite hors bornes";
        case kRienARetirer: return "refuse : il n'en a pas";
        case kPasEnvoye: return "rien n'est parti : plus de place (maximum atteint) ou inventaire occupe";
        case kDeblocageInconnu: return "refuse : le jeu ne connait pas ce deblocage";
        case kPasPret: return "refuse : le jeu n'a pas fini de charger";
        case kPasParIci: return "refuse : une arme, un habit ou un drapeau d'histoire ne passe pas par ici";
        case kSacPrete: return "refuse : une mission lui prete un autre sac, vide a la fin";
        default: return "code inconnu";
    }
}

}  // namespace shvi::gta6::objets
