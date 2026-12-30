// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : l'argent du compte BuckMe, l'application de paiement du telephone.
//
// Ce que c'est (lu dans le programme et les scripts, compare a la partie du 29 decembre 2026). Un seul compte pour les deux heros : une
// boite (33D93B8C) que leurs deux sacs montrent, avec dedans une petite boite par palier du compte. Chaque palier range l'argent
// (7C407083) a sa place, et cette place a son maximum dans la table que lit hnh_portefeuille.h : 15 000 $ au depart, puis 85 000, 400 000 et
// 1 500 000 de plus en montant de palier. Le jeu nomme le compte par une regle, 545AA73A : la liste de ces boites, dans l'ordre.
//
// Y mettre de l'argent : exactement ce que fait le don du jeu (0x2EC47E0), avec la regle du compte au lieu de celle de la poche. Le jeu
// repartit lui-meme la somme entre les paliers (0x8F8C70, qui s'arrete a leurs maximums), une demande par palier part dans un lot, et
// le jeu traite le lot un peu plus tard. En reprendre : pareil, par sa fonction de retrait (0x2EC22C0).
//
// Sans limite : une seule valeur change, le maximum du premier palier. Tout compte ouvert a ce palier (les autres s'y ajoutent), et
// aucune autre boite du jeu ne se sert de sa place. La valeur est choisie pour que le compte entier ne depasse jamais 999 999 999 $,
// quels que soient les paliers : avec la poche (999 999 999 $ au plus) cela tient sous 2 147 483 647, le plus que les scripts savent
// compter. Et rien n'est donne au dela de 2 000 000 000 $ en tout pour un heros : poche, compte, maison, epargne et paiements attendus.
//
// Lu dans le programme du jeu (Xbox 1.0.2.1, horodatage 1794606036), jamais essaye en jeu. Rien n'est branche si un octet differe.
#pragma once
#include "hnh_portefeuille.h"

namespace shvi::gta6::buckme {

inline constexpr std::uint32_t kCompte = 0x545AA73Au, kEpargne = 0x54A4FBDBu;  // deux regles du jeu : ce compte, et l'epargne de la banque
inline constexpr std::uint32_t kPlace = 0x006854CFu;                           // la place du premier palier
inline constexpr std::int64_t kDuJeu = 15'000;                                 // son maximum, celui du jeu
// Les sept paliers qui ont une limite, additionnes ; et le maximum du premier quand la case est cochee.
inline constexpr std::int64_t kPaliers = 5'000 + 15'000 + 5'000 + 85'000 + 400'000 + 1'500'000 + 100'000;
inline constexpr std::int64_t kSansLimite = portefeuille::kSansLimite - (kPaliers - kDuJeu);
inline constexpr std::int64_t kTout = objets::kMonnaieTotal;                   // le plus pour un heros, tout son argent compris
static_assert(kSansLimite + kPaliers - kDuJeu == 999'999'999 && 2 * portefeuille::kSansLimite <= kTout && kTout < 0x7FFFFFFFll);

// Un endroit ou le jeu met, ou prend, une part de la somme.
struct Entree {
    std::uint64_t parent[2] = {}, objet[2] = {};  // la boite, puis le tas (vide s'il n'y en a pas encore)
    std::int64_t nombre = 0;
    std::uint64_t libre = 0;
    std::uint32_t place = 0, reste = 0;
};
struct Tableau {
    std::uint32_t capacite = 4, nombre = 0;
    Entree* entrees = nullptr;  // « dedans », ou une memoire que le jeu a prise s'il en fallait plus de quatre
    Entree dedans[4];
};
struct alignas(16) Demande { std::uint8_t octets[0x1F0]; };  // le jeu la construit et la detruit : 1E8 octets
struct Retrait {
    const void* table = nullptr;  // les fonctions de cette demande, dans le programme
    std::uint32_t a = 0, b = 0, raison = objets::kRaison;
    std::uint8_t drapeau = 0;
    std::uint64_t objet[2] = {};
    std::int64_t nombre = 0;
    std::uint32_t sorte = objets::kArgent;
};
static_assert(sizeof(Entree) == 0x38 && offsetof(Entree, objet) == 0x10 && offsetof(Entree, nombre) == 0x20 && offsetof(Entree, place) == 0x30);
static_assert(sizeof(Tableau) == 0xF0 && offsetof(Tableau, entrees) == 8 && offsetof(Tableau, dedans) == 0x10);
static_assert(sizeof(Retrait) == 0x38 && offsetof(Retrait, raison) == 0x10 && offsetof(Retrait, drapeau) == 0x14 && offsetof(Retrait, objet) == 0x18 &&
              offsetof(Retrait, nombre) == 0x28 && offsetof(Retrait, sorte) == 0x30);

using RegleFn = const void* (*)(std::uint32_t compte);
using RepartirFn = bool (*)(void* inventaire, std::uint32_t objet, std::int64_t nombre, Tableau* ou, const void* regle, const void* parcours);
using LotFn = void* (*)(void* inventaire, std::uint32_t raison, std::uint8_t drapeau, void* parent);
using ConstruireFn = void* (*)(Demande* demande, std::uint32_t objet, std::int64_t nombre, const Entree* ou, std::uint32_t place, std::uint8_t a, std::uint32_t raison,
                               const std::uint64_t* vide, std::uint64_t b, std::uint8_t c);
using JoindreFn = void (*)(void* lot, const Demande* demande, std::uint8_t drapeau);
using JoindreRetraitFn = void (*)(void* lot, const Retrait* demande, std::uint8_t drapeau);
using DetruireFn = void (*)(Demande* demande);
using EnvoyerFn = void (*)(void* inventaire, std::uint32_t* envoi, void** lot);
using LibererFn = void (*)(void* memoire);

struct Appels {
    RegleFn regle = nullptr;
    RepartirFn placer = nullptr, prelever = nullptr;
    LotFn lot = nullptr;
    ConstruireFn construire = nullptr;
    JoindreFn joindre = nullptr;
    JoindreRetraitFn joindreRetrait = nullptr;
    DetruireFn detruire = nullptr;
    EnvoyerFn envoyer = nullptr;
    LibererFn liberer = nullptr;
    const std::uint64_t* vide = nullptr;  // le numero d'objet qui veut dire « aucun », 16 octets
    const void* retrait = nullptr;
    explicit operator bool() const {
        return regle && placer && prelever && lot && construire && joindre && joindreRetrait && detruire && envoyer && liberer && vide && retrait;
    }
};

inline constexpr std::uint32_t kRegle = 0x3338D40, kPlacer = 0x8F8C70, kPrelever = 0x2EC22C0, kLot = 0x2EC2410, kConstruire = 0x2EBA520, kJoindre = 0x15A4F20,
                               kDetruire = 0xBFE920, kEnvoyer = 0xDAABA0, kJoindreRetrait = 0x5B66D00, kLiberer = 0x4D9C130;
inline constexpr std::uint32_t kVide = 0xABB6900, kTableRetrait = 0x66E4B30;
// Les octets attendus : chercher une regle, repartir une somme, tout le corps du don du jeu, ce qu'il appelle, puis le retrait et les
// morceaux de la fonction du jeu qui s'en sert. Les essais relisent dedans les adresses appelees. Aucun ne touche une lecture de gs:[58h].
inline constexpr objets::Site kSites[] = {
    {0x3338D41, 46, {0x48, 0x8B, 0x05, 0x58, 0xE8, 0x87, 0x07, 0x48, 0x85, 0xC0, 0x74, 0x5D, 0x0F, 0xB7, 0x90, 0xB8, 0x00, 0x00, 0x00, 0x48, 0x85, 0xD2, 0x74, 0x51, 0x4C, 0x8B, 0x80, 0xB0, 0x00, 0x00, 0x00, 0x49, 0x89, 0xD1, 0x4C, 0x89, 0xC0, 0x4D, 0x89, 0xCA, 0x49, 0xD1, 0xEA, 0x4D, 0x89, 0xD3}},
    {0x3338D95, 25, {0xC1, 0xE2, 0x05, 0x49, 0x01, 0xD0, 0x4C, 0x39, 0xC0, 0x74, 0x0A, 0x39, 0x08, 0x75, 0x06, 0x48, 0x83, 0xC0, 0x08, 0xEB, 0x02, 0x31, 0xC0, 0x5E, 0xC3}},
    {kPlacer, 52, {0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0x10, 0x01, 0x00, 0x00, 0x48, 0x8B, 0xBC, 0x24, 0x78, 0x01, 0x00, 0x00, 0x4C, 0x8B, 0xB4, 0x24, 0x70, 0x01, 0x00, 0x00, 0x4C, 0x89, 0xCE, 0x4D, 0x89, 0xC7, 0x89, 0xD5, 0x48, 0x89, 0xCB, 0x89, 0x54, 0x24, 0x2C, 0x4D, 0x85, 0xF6, 0x75}},
    {0x2EC4811, 52, {0x45, 0x8A, 0x45, 0x00, 0x89, 0xEA, 0xE8, 0xF4, 0xDB, 0xFF, 0xFF, 0x48, 0x89, 0x44, 0x24, 0x58, 0x48, 0x85, 0xC0, 0x0F, 0x84, 0x0F, 0x01, 0x00, 0x00, 0x4C, 0x8D, 0x64, 0x24, 0x70, 0x49, 0x89, 0xC6, 0x48, 0x8D, 0x84, 0x24, 0x80, 0x00, 0x00, 0x00, 0xC5, 0xF8, 0x57, 0xC0, 0x48, 0x89, 0xF9, 0x89, 0xDA, 0x4D, 0x89}},
    {0x2EC4845, 52, {0xF8, 0x48, 0x89, 0x74, 0x24, 0x50, 0x4D, 0x89, 0xE1, 0x48, 0x89, 0x40, 0xF8, 0x48, 0xC7, 0x40, 0xF0, 0x04, 0x00, 0x00, 0x00, 0xC5, 0xF8, 0x11, 0x44, 0x24, 0x20, 0xE8, 0x0B, 0x44, 0xA3, 0xFD, 0x41, 0x8B, 0x4C, 0x24, 0x04, 0x85, 0xC9, 0x0F, 0x95, 0xC2, 0x20, 0xC2, 0x80, 0xFA, 0x01, 0x0F, 0x85, 0xA1, 0x00, 0x00}},
    {0x2EC4879, 52, {0x00, 0x45, 0x31, 0xE4, 0x4C, 0x8D, 0xBC, 0x24, 0x60, 0x01, 0x00, 0x00, 0x31, 0xF6, 0x4C, 0x8B, 0x4C, 0x24, 0x78, 0x43, 0x8B, 0x44, 0x21, 0x30, 0x85, 0xC0, 0x74, 0x74, 0x4B, 0x83, 0x3C, 0x21, 0x00, 0x74, 0x6D, 0x4B, 0x83, 0x7C, 0x21, 0x08, 0x00, 0x74, 0x65, 0x4F, 0x8B, 0x44, 0x21, 0x20, 0x4D, 0x85, 0xC0, 0x7E}},
    {0x2EC48AD, 52, {0x5B, 0xC5, 0xF8, 0x28, 0x05, 0x4A, 0x20, 0xCF, 0x07, 0x48, 0x8D, 0x4C, 0x24, 0x60, 0x4D, 0x01, 0xE1, 0x89, 0xDA, 0x89, 0x6C, 0x24, 0x30, 0x89, 0x44, 0x24, 0x20, 0xC6, 0x44, 0x24, 0x48, 0x01, 0x48, 0xC7, 0x44, 0x24, 0x40, 0x00, 0x00, 0x00, 0x00, 0xC6, 0x44, 0x24, 0x28, 0x00, 0x48, 0x89, 0x4C, 0x24, 0x38, 0x4C}},
    {0x2EC48E1, 52, {0x89, 0xF9, 0xC5, 0xF8, 0x29, 0x44, 0x24, 0x60, 0xE8, 0x32, 0x5C, 0xFF, 0xFF, 0x45, 0x8A, 0x45, 0x00, 0x4C, 0x89, 0xF1, 0x4C, 0x89, 0xFA, 0xE8, 0x23, 0x06, 0x6E, 0xFE, 0x4C, 0x89, 0xF9, 0xE8, 0x1B, 0xA0, 0xD3, 0xFD, 0x8B, 0x4C, 0x24, 0x74, 0x48, 0xFF, 0xC6, 0x89, 0xC8, 0x49, 0x83, 0xC4, 0x38, 0x48, 0x39, 0xC6}},
    {0x2EC4915, 34, {0x0F, 0x82, 0x6C, 0xFF, 0xFF, 0xFF, 0x41, 0x83, 0xBE, 0x6C, 0x01, 0x00, 0x00, 0x00, 0x74, 0x1E, 0x48, 0x8B, 0x54, 0x24, 0x50, 0x4C, 0x8D, 0x44, 0x24, 0x58, 0x48, 0x89, 0xF9, 0xE8, 0x69, 0x62, 0xEE, 0xFD}},
    {0x2EC4966, 50, {0x48, 0x8D, 0x84, 0x24, 0x80, 0x00, 0x00, 0x00, 0x48, 0x8B, 0x4C, 0x24, 0x78, 0x48, 0x39, 0xC8, 0x75, 0x14, 0x48, 0x81, 0xC4, 0x48, 0x03, 0x00, 0x00, 0x5B, 0x5D, 0x5F, 0x5E, 0x41, 0x5C, 0x41, 0x5D, 0x41, 0x5E, 0x41, 0x5F, 0xC3, 0x48, 0x85, 0xC9, 0x74, 0xE7, 0xE8, 0x9A, 0x77, 0xED, 0x01, 0xEB, 0xE0}},
    {0x2EBA528, 47, {0x48, 0x81, 0xEC, 0x48, 0x01, 0x00, 0x00, 0x44, 0x8B, 0x94, 0x24, 0xB0, 0x01, 0x00, 0x00, 0x48, 0x89, 0xCE, 0x48, 0x8B, 0x8C, 0x24, 0xB8, 0x01, 0x00, 0x00, 0x4C, 0x8D, 0x1D, 0x97, 0xFC, 0x85, 0x03, 0x31, 0xED, 0x48, 0x8D, 0x5C, 0x24, 0x40, 0x4C, 0x8D, 0x35, 0xB1, 0xFC, 0x85, 0x03}},
    {kLot, 28, {0x48, 0x83, 0xEC, 0x28, 0x89, 0xD0, 0x48, 0x8D, 0x54, 0x24, 0x27, 0x44, 0x88, 0x02, 0x41, 0x89, 0xC0, 0xE8, 0x3A, 0x00, 0x00, 0x00, 0x90, 0x48, 0x83, 0xC4, 0x28, 0xC3}},
    {0x15A4F2C, 36, {0x48, 0x8D, 0x5C, 0x24, 0x30, 0x48, 0x89, 0xCE, 0x48, 0x8D, 0x7C, 0x24, 0x2F, 0x48, 0x89, 0xD9, 0x44, 0x88, 0x07, 0xE8, 0xFC, 0x00, 0x00, 0x00, 0x48, 0x8B, 0x4E, 0x50, 0x48, 0x89, 0xFA, 0x49, 0x89, 0xD8, 0xE8, 0xBD}},
    {0xBFE927, 32, {0x48, 0x83, 0xEC, 0x20, 0x48, 0x8D, 0x05, 0xAE, 0xB8, 0xB1, 0x05, 0x48, 0x89, 0xCE, 0x48, 0x89, 0x01, 0x31, 0xC0, 0x89, 0x41, 0x08, 0x89, 0x41, 0x10, 0xC6, 0x41, 0x14, 0x00, 0x89, 0x41, 0x58}},
    {kEnvoyer, 52, {0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xD6, 0x49, 0x8B, 0x10, 0x48, 0x8D, 0x1D, 0xCC, 0x21, 0xD9, 0x09, 0x48, 0x85, 0xD2, 0x74, 0x1F, 0x83, 0xBA, 0x6C, 0x01, 0x00, 0x00, 0x00, 0x4C, 0x89, 0xC7, 0x7E, 0x1F, 0xE8, 0x46, 0x00, 0x00, 0x00, 0x48, 0x8B, 0x17, 0x84, 0xC0, 0x74, 0x13, 0x48, 0x83, 0xC2}},
    {kPrelever, 52, {0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0x08, 0x01, 0x00, 0x00, 0x4C, 0x8B, 0xA4, 0x24, 0x68, 0x01, 0x00, 0x00, 0x48, 0x8B, 0x9C, 0x24, 0x60, 0x01, 0x00, 0x00, 0x4C, 0x89, 0xCE, 0x4D, 0x89, 0xC6, 0x48, 0x89, 0xCF, 0x89, 0x54, 0x24, 0x2C, 0x48, 0x85, 0xDB, 0x75, 0x19, 0x89, 0xD1}},
    {0x2EC1A26, 47, {0x4C, 0x8D, 0x8C, 0x24, 0x88, 0x00, 0x00, 0x00, 0x48, 0x89, 0xF9, 0x89, 0xDA, 0x4D, 0x89, 0xF0, 0x4D, 0x89, 0x7F, 0xF8, 0x49, 0xC7, 0x47, 0xF0, 0x04, 0x00, 0x00, 0x00, 0xC5, 0xF8, 0x11, 0x44, 0x24, 0x20, 0xE8, 0x73, 0x08, 0x00, 0x00, 0x84, 0xC0, 0x0F, 0x84, 0xBC, 0x03, 0x00, 0x00}},
    {0x2EC1D61, 52, {0x48, 0x8B, 0x84, 0x24, 0x90, 0x00, 0x00, 0x00, 0x8B, 0x94, 0x24, 0xF8, 0x01, 0x00, 0x00, 0x4C, 0x8D, 0x05, 0xB9, 0x2D, 0x82, 0x03, 0x4A, 0x8B, 0x0C, 0x20, 0x89, 0x54, 0x24, 0x48, 0xC7, 0x44, 0x24, 0x4C, 0x00, 0x00, 0x00, 0x00, 0x89, 0x6C, 0x24, 0x50, 0xC6, 0x44, 0x24, 0x54, 0x00, 0x4C, 0x89, 0x44, 0x24, 0x40}},
    {0x2EC1D95, 36, {0xC4, 0xA1, 0x78, 0x10, 0x44, 0x20, 0xF0, 0x48, 0x8D, 0x44, 0x24, 0x58, 0xC5, 0xF8, 0x11, 0x00, 0x48, 0x8B, 0x84, 0x24, 0xF0, 0x01, 0x00, 0x00, 0x48, 0x89, 0x4C, 0x24, 0x68, 0x89, 0x5C, 0x24, 0x70, 0x4D, 0x85, 0xF6}},
    {0x2EC1DF1, 16, {0x44, 0x8A, 0x00, 0x4C, 0x89, 0xF1, 0x48, 0x8D, 0x54, 0x24, 0x40, 0xE8, 0xFF, 0x4E, 0xCA, 0x02}},
    {kJoindreRetrait, 5, {0xE9, 0x8B, 0xBC, 0x21, 0xFC}},
    {0x1D82990, 32, {0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x68, 0x48, 0x8D, 0x44, 0x24, 0x2F, 0x48, 0x89, 0xCE, 0x44, 0x88, 0x00, 0x4C, 0x8D, 0x44, 0x24, 0x30, 0x48, 0x8B, 0x4A, 0x08, 0x4C, 0x8B, 0x4A}},
    {0x2EC1CBE, 32, {0x41, 0x83, 0xBE, 0x6C, 0x01, 0x00, 0x00, 0x00, 0x0F, 0x84, 0x37, 0x01, 0x00, 0x00, 0x4C, 0x8D, 0x44, 0x24, 0x38, 0x48, 0x89, 0xF9, 0x48, 0x89, 0xF2, 0xE8, 0xC4, 0x8E, 0xEE, 0xFD, 0xE9, 0x33}},
};

inline Appels Find(const objets::Calls& c, std::uintptr_t base, std::size_t size, std::uint32_t* bad = nullptr) {
    if (bad) *bad = 0;
    Appels a;
    if (!c || !c.poche || !base || !objets::detail::Pareil(kSites, base, size, bad)) return a;
    if (kVide + std::size_t{16} > size || kTableRetrait + std::size_t{8} > size) return a;
    a.regle = reinterpret_cast<RegleFn>(base + kRegle);
    a.placer = reinterpret_cast<RepartirFn>(base + kPlacer);
    a.prelever = reinterpret_cast<RepartirFn>(base + kPrelever);
    a.lot = reinterpret_cast<LotFn>(base + kLot);
    a.construire = reinterpret_cast<ConstruireFn>(base + kConstruire);
    a.joindre = reinterpret_cast<JoindreFn>(base + kJoindre);
    a.joindreRetrait = reinterpret_cast<JoindreRetraitFn>(base + kJoindreRetrait);
    a.detruire = reinterpret_cast<DetruireFn>(base + kDetruire);
    a.envoyer = reinterpret_cast<EnvoyerFn>(base + kEnvoyer);
    a.liberer = reinterpret_cast<LibererFn>(base + kLiberer);
    a.vide = reinterpret_cast<const std::uint64_t*>(base + kVide);
    a.retrait = reinterpret_cast<const void*>(base + kTableRetrait);
    return a;
}

// Le maximum du premier palier, pour portefeuille::Regler : la meme table, une autre place.
inline portefeuille::Limite LaLimite(const Appels& a, const portefeuille::Limite& poche) {
    portefeuille::Limite l;
    if (a) l.base = poche.base;
    l.place = kPlace;
    l.sans = kSansLimite;
    l.normal = kDuJeu;
    return l;
}

namespace detail {
inline constexpr std::int64_t kBeaucoup = 1'000'000'000'000;  // plus que tout ce qui peut tenir : la reponse est la place qui reste
inline constexpr std::uint32_t kEntrees = 16;                 // la regle a huit boites
// Tout ce qui suit s'appelle sous le verrou.
inline bool Bonne(const Entree& e, bool retrait) { return e.place && e.parent[0] && e.parent[1] && e.nombre > 0 && (!retrait || (e.objet[0] && e.objet[1])); }
// Le jeu repartit `nombre` entre les boites de la regle, sans rien changer. Rend ce qui tient.
inline std::int64_t Repartir(RepartirFn f, void* inventaire, std::int64_t nombre, const void* regle, Tableau& t, bool retrait) {
    t.entrees = t.dedans;
    f(inventaire, objets::kArgent, nombre, &t, regle, nullptr);
    if (!t.entrees || t.nombre > kEntrees) t.nombre = 0;
    std::int64_t n = 0;
    for (std::uint32_t i = 0; i < t.nombre; ++i)
        if (Bonne(t.entrees[i], retrait)) n += t.entrees[i].nombre;
    return n;
}
inline void Finir(const Appels& a, Tableau& t) {
    if (t.entrees && t.entrees != t.dedans) a.liberer(t.entrees);
    t.entrees = t.dedans;
    t.capacite = 4;  // la place de « dedans » : le jeu l'a agrandie s'il a pris sa propre memoire
    t.nombre = 0;
}
// Tout l'argent d'un heros : les cinq poches du total du jeu, et l'epargne.
inline std::int64_t Total(const objets::Calls& c, void* inventaire) {
    std::int64_t n = c.poche(inventaire, objets::kArgent, kEpargne);
    for (const std::uint32_t p : objets::kPoches) n += c.poche(inventaire, objets::kArgent, p);
    return n;
}
// Une demande par boite, dans un seul lot. Rend ce qui est parti ; le lot n'existe que s'il y a de quoi le remplir.
inline std::int64_t Envoyer(const Appels& a, void* inventaire, std::int64_t nombre, const void* regle, Tableau& t, std::uint32_t* envoi, bool retrait) {
    const std::int64_t tient = Repartir(retrait ? a.prelever : a.placer, inventaire, nombre, regle, t, retrait);
    void* lot = tient > 0 ? a.lot(inventaire, objets::kRaison, 0, nullptr) : nullptr;
    if (!lot) return 0;
    for (std::uint32_t i = 0; i < t.nombre; ++i) {
        const Entree& e = t.entrees[i];
        if (!Bonne(e, retrait)) continue;
        if (retrait) {
            Retrait d;
            d.table = a.retrait;
            d.objet[0] = e.objet[0];
            d.objet[1] = e.objet[1];
            d.nombre = e.nombre;
            a.joindreRetrait(lot, &d, 0);
        } else {
            Demande d;
            const std::uint64_t vide[2] = {a.vide[0], a.vide[1]};
            a.construire(&d, objets::kArgent, e.nombre, &e, e.place, 0, objets::kRaison, vide, 0, 1);
            a.joindre(lot, &d, 0);
            a.detruire(&d);
        }
    }
    a.envoyer(inventaire, envoi, &lot);
    return tient;
}
inline std::int32_t Changer(const Appels& a, const objets::Calls& c, const objets::PedRef& ped, objets::Geste geste, std::int64_t nombre, objets::Bilan& b, Tableau& t) {
    using objets::Geste;
    std::int32_t code = objets::kPasPret;
    const std::uint8_t* fiche = objets::detail::Fiche(c, objets::kArgent, &code);
    if (!fiche) return code;
    b.sorte = objets::detail::Lit<std::uint32_t>(fiche, 0x10);
    if (nombre < (geste == Geste::kFixer ? 0 : 1) || nombre > objets::kMonnaieParDemande) return objets::kHorsBornes;
    void* inventaire = objets::detail::Inventaire(c, ped, &code);
    if (!inventaire) return code;
    b.sac = objets::detail::Numero(c, inventaire);
    if (objets::detail::DeMission(b.sac)) return objets::kSacPrete;
    const void* regle = a.regle(kCompte);
    if (!regle) return objets::kPasPret;
    b.avant = c.poche(inventaire, objets::kArgent, kCompte);
    if (geste == Geste::kFixer) {
        if (nombre == b.avant) return objets::kDeja;
        geste = nombre > b.avant ? Geste::kAjouter : Geste::kRetirer;
        nombre = nombre > b.avant ? nombre - b.avant : b.avant - nombre;
    }
    const bool retrait = geste == Geste::kRetirer;
    if (retrait && b.avant <= 0) return objets::kRienARetirer;
    const std::int64_t plus = retrait ? b.avant : kTout - Total(c, inventaire);
    if (plus <= 0) return objets::kHorsBornes;
    std::uint32_t envoi = *c.aucun;
    const std::int64_t parti = Envoyer(a, inventaire, nombre < plus ? nombre : plus, regle, t, &envoi, retrait);
    if (envoi == *c.aucun) return objets::kPasEnvoye;
    b.demande = retrait ? -parti : parti;
    return objets::kFait;
}
}  // namespace detail

// Ajouter au compte, en reprendre, ou le mettre a une somme. Une demande, comme objets::Changer : le jeu la traite un peu plus tard. Le
// verrou est rendu, et la memoire du jeu aussi, meme s'il fait une faute en route.
inline std::int32_t Changer(const Appels& a, const objets::Calls& c, const objets::PedRef& ped, objets::Geste geste, std::int64_t nombre, objets::Bilan* bilan = nullptr) {
    objets::Bilan b;
    std::int32_t code = objets::kAutreJeu;
    if (a && c) {
        const objets::PedRef copie = ped;
        Tableau t;
        t.entrees = t.dedans;
        c.prendre(c.verrou);
        __try {
            code = detail::Changer(a, c, copie, geste, nombre, b, t);
            detail::Finir(a, t);
        } __finally {
            c.rendre(c.verrou);
        }
    }
    if (bilan) *bilan = b;
    return code;
}

// Ce que le compte contient, le plus qu'il peut contenir maintenant (0 : le jeu ne l'a pas encore ouvert), et ce qu'il y a dans son premier
// palier, celui dont la limite s'enleve. Rend le nombre de nombres (kNombres), ou un code. Rien ne change.
inline constexpr std::int32_t kNombres = 3;
inline std::int32_t Etat(const Appels& a, const objets::Calls& c, const objets::PedRef& ped, std::int64_t* out, std::int32_t max) {
    if (!a || !c) return objets::kAutreJeu;
    const objets::PedRef copie = ped;
    std::int64_t lu[kNombres] = {};
    std::int32_t code = objets::kPasPret;
    Tableau t;
    t.entrees = t.dedans;
    c.prendre(c.verrou);
    __try {
        void* inventaire = *c.base ? objets::detail::Inventaire(c, copie, &code) : nullptr;
        const void* regle = inventaire ? a.regle(kCompte) : nullptr;
        if (inventaire && !regle) code = objets::kPasPret;
        if (inventaire && objets::detail::DeMission(objets::detail::Numero(c, inventaire))) code = objets::kSacPrete;
        if (code == objets::kFait) {
            lu[0] = c.poche(inventaire, objets::kArgent, kCompte);
            const std::int64_t reste = detail::Repartir(a.placer, inventaire, detail::kBeaucoup, regle, t, false);
            if (t.nombre || lu[0] > 0) lu[1] = lu[0] + reste < kTout ? lu[0] + reste : kTout;
            detail::Finir(a, t);
            detail::Repartir(a.prelever, inventaire, detail::kBeaucoup, regle, t, true);
            for (std::uint32_t i = 0; i < t.nombre; ++i)
                if (t.entrees[i].place == kPlace && t.entrees[i].nombre > 0) lu[2] += t.entrees[i].nombre;
            detail::Finir(a, t);
        }
    } __finally {
        c.rendre(c.verrou);
    }
    if (code != objets::kFait) return code;
    for (std::int32_t i = 0; out && i < kNombres && i < max; ++i) out[i] = lu[i];
    return kNombres;
}

// Pour les dons en poche : la meme borne de 2 000 000 000 $ en tout. Rend la somme permise (0 : plus rien), telle quelle si on ne sait pas.
inline std::int64_t Permis(const Appels& a, const objets::Calls& c, const objets::PedRef& ped, objets::Geste geste, std::int64_t nombre) {
    if (!a || !c || geste == objets::Geste::kRetirer || nombre <= 0) return nombre;
    const objets::PedRef copie = ped;
    std::int64_t plus = nombre;
    c.prendre(c.verrou);
    __try {
        std::int32_t code = objets::kPasPret;
        if (void* inventaire = *c.base ? objets::detail::Inventaire(c, copie, &code) : nullptr) {
            plus = kTout - detail::Total(c, inventaire);
            if (geste == objets::Geste::kFixer) plus += c.poche(inventaire, objets::kArgent, objets::kPoches[0]);
            if (plus < 0) plus = 0;
        }
    } __finally {
        c.rendre(c.verrou);
    }
    return nombre < plus ? nombre : plus;
}

}  // namespace shvi::gta6::buckme
