// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : ce que porte un personnage (corps, cheveux, barbe, vetements) et comment en changer, sans passer par un script.
//
// Dans ce jeu, le corps, la coiffure et les vetements sont des « elements » : chacun a une categorie, un ou plusieurs etats
// (couleurs, variantes) et des etiquettes. Pour changer d'apparence, le jeu remplit une « demande » avec tout ce que porte le
// personnage, y change un element, la charge, attend qu'elle soit prete, la pose, puis la rend. Les fonctions de script font
// tout cela sauf charger et poser : ces deux-la fabriquent une « tache » pour le script qui attend, et aucun script n'est
// derriere un menu. On appelle donc les deux fonctions du moteur qu'elles appellent, avec deux rappels vides, comme le jeu
// le fait lui-meme quand personne n'attend (0x3C43C20).
//
// Attendre, c'est attendre la FIN du chargement. La premiere partie (29 decembre 2026) a tout refuse : on demandait a 0x369730, qui dit
// seulement que le chargement est demande (+0x38 de sa fiche), et on posait une image plus tard. La pose, elle, veut que tout soit arrive
// (+0x39). C'est la question de 0x19E4DD0, celle du jeu et de ses scripts (0xFCB8DFE9665755DB).
//
// Lu dans le programme du jeu (Xbox 1.0.2.1, horodatage 1794606036). Rien n'est branche si un seul octet attendu differe. Toutes les
// lectures ici sont protegees : une adresse perdue rend zero, jamais un plantage.
#pragma once
#include <cstddef>
#include <cstdint>
#include <cstring>

namespace shvi::gta6::tenue {

inline constexpr std::uint32_t kBuild = 1794606036u;

struct Piece { std::uint32_t element = 0, etat = 0, categorie = 0, tenue = 0; };
// `communes` : combien d'etiquettes il partage avec l'element de reference ; `memeEtat` : il a aussi l'etat demande.
struct Element { std::uint32_t element = 0, parent = 0, categorie = 0, etat = 0, etats = 0, etiquettes = 0, communes = 0, memeEtat = 0; };
struct Etiquette { std::uint32_t type = 0, valeur = 0; };
static_assert(sizeof(Piece) == 16 && sizeof(Element) == 32 && sizeof(Etiquette) == 8);

// Un rappel vide : le jeu regarde la fonction (+8) et n'appelle rien quand elle est nulle.
struct alignas(32) Rappel { std::uint64_t mots[4] = {}; };
static_assert(sizeof(Rappel) == 32);

using VerrouFn = void (*)(void*);
using CaseFn = std::uint8_t* (*)(std::uint32_t demande);
using ChargerFn = bool (*)(std::uint32_t demande, std::uint8_t sorte, const Rappel* reussi, const Rappel* rate);
using PreteFn = bool (*)(const std::uint32_t* identifiant);
using PoserFn = bool (*)(void* personnage, std::uint32_t demande, const Rappel* reussi, const Rappel* rate);
using ComposantFn = const std::uint8_t* (*)(std::uint32_t numero);
using PersonneFn = void* (*)(const std::uint64_t* reference);  // l'objet d'un personnage, nul si ce n'en est pas un
using FicheFn = const std::uint8_t* (*)(const std::uint32_t* identifiant);  // la fiche de chargement d'une tenue, ou nul
using DirectFn = bool (*)(void* personnage, const std::uint32_t* identifiant, std::uint8_t sorte, std::uint64_t, const Rappel* reussi, const Rappel* rate);
using CalquesFn = std::uint8_t* (*)(std::uint32_t numero);  // ce qu'il porte par-dessus sa tenue pour un moment, ou nul
using RefaireFn = void (*)(std::uint8_t* calques);
using ApplicableFn = bool (*)(const void* personnage);  // peut-on l'habiller en ce moment ?

struct Calls {
    VerrouFn prendre = nullptr, rendre = nullptr;
    void* verrou = nullptr;
    CaseFn laCase = nullptr;
    ChargerFn charger = nullptr;
    PreteFn prete = nullptr;
    PoserFn poser = nullptr;
    ComposantFn composant = nullptr;
    PersonneFn personne = nullptr;
    const std::uint8_t* const* elements = nullptr;  // la table des elements : [0] humains, [1] le reste
    // En plus : utiles, pas indispensables. Nul quand le jeu charge differe a cet endroit.
    FicheFn fiche = nullptr;
    const std::uint8_t* file = nullptr;  // deux compteurs : les poses deja faites, puis les poses demandees
    DirectFn direct = nullptr;
    CalquesFn calques = nullptr;
    RefaireFn refaire = nullptr;
    ApplicableFn applicable = nullptr;
    explicit operator bool() const { return prendre && rendre && verrou && laCase && charger && prete && poser && composant && personne && elements; }
};

struct Site { std::uint32_t rva; std::uint8_t n; std::uint8_t bytes[32]; };
inline constexpr std::uint32_t kPrendre = 0x4B40, kRendre = 0x4D9DAB0, kVerrou = 0x7895AB8, kCase = 0x2772490, kCharger = 0x27993D0,
                               kPrete = 0x19E4DD0, kPoser = 0x27782F0, kComposant = 0x50A16E0, kPersonne = 0x526E340, kElement = 0x65FB0,
                               kElements = 0xAB566C0;
inline constexpr std::uint32_t kFiche = 0x2778940, kVerifier = 0x2778520, kFile = 0x7895ADC, kDirect = 0x19E4E60, kCalques = 0x4EDA820, kRefaire = 0x5EBEF80,
                               kApplicable = 0x7D80;
// Les premiers octets de chaque fonction. Ceux de « charger » et « poser » contiennent l'adresse du verrou, ceux de
// « element » l'adresse de la table. (La suite de 0x4B40 lit gs:[58h] : notre moteur la reecrit en chargeant le jeu.)
inline constexpr Site kSites[] = {
    {kPrendre, 18, {0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x8B, 0x69, 0x1C, 0x48, 0x8B, 0x19}},
    {kRendre, 18, {0x48, 0x8B, 0x01, 0xFF, 0x49, 0x10, 0x75, 0x2A, 0x49, 0xB8, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF}},
    {kCase, 21, {0x0F, 0xB7, 0xC1, 0x3B, 0x05, 0x3B, 0x10, 0x13, 0x05, 0x73, 0x21, 0xC1, 0xE0, 0x07, 0x48, 0x8D, 0x15, 0x2B, 0x10, 0x13, 0x05}},
    {kCharger, 21, {0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0x98, 0x00, 0x00, 0x00, 0x89, 0xCE, 0x48, 0x8D, 0x0D, 0xD3, 0xC6, 0x0F, 0x05}},
    {kPrete, 28, {0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x89, 0xCE, 0x48, 0x8D, 0x7C, 0x24, 0x20, 0x48, 0x89, 0xF9, 0x48, 0x89, 0xF2, 0xE8, 0x87, 0x23, 0x16, 0xFF, 0x8A, 0x56, 0x0A}},
    {kPoser, 23, {0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0x80, 0x00, 0x00, 0x00, 0x48, 0x89, 0xCF, 0x48, 0x8D, 0x0D, 0xB1, 0xD7, 0x11, 0x05}},
    {kComposant, 27, {0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00, 0x75, 0x34, 0x81, 0xE1, 0xFF, 0xFF, 0x01, 0x00, 0x0F, 0xAF, 0x0D, 0xD1, 0xD7, 0xB1, 0x05}},
    {kPersonne, 24, {0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x86, 0x8F, 0x1C, 0xFB, 0x48, 0x85, 0xC0, 0x74, 0x1E, 0x48, 0x89, 0xC6, 0x48, 0x8B, 0x00, 0xBA, 0x59, 0x16}},
    {kElement, 17, {0x0F, 0xB6, 0xC1, 0x48, 0x8D, 0x0C, 0x40, 0xC1, 0xE1, 0x04, 0x48, 0x03, 0x0D, 0xFF, 0x06, 0xAF, 0x0A}},
};
// Celles qui servent en plus, chacune pour elle-meme. « verifier » est la fonction qui dit non a une pose : ses octets contiennent
// l'adresse des compteurs de la file, et la reconnaitre garantit que nos questions (Examiner) sont bien les siennes.
inline constexpr Site kSitesEnPlus[] = {
    {kFiche, 27, {0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x30, 0x48, 0x8D, 0x74, 0x24, 0x28, 0x48, 0x89, 0xCA, 0x48, 0x89, 0xF1, 0xE8, 0x19, 0xE8, 0x3C, 0xFE, 0x8B, 0x3E, 0x85, 0xFF}},
    {kVerifier, 31, {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0x08, 0x01, 0x00, 0x00, 0x48, 0x89, 0xCE, 0x49, 0x89, 0xD6, 0x8B, 0x0D, 0xA1, 0xD5, 0x11, 0x05}},
    {kDirect, 31, {0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0x90, 0x00, 0x00, 0x00, 0x48, 0x8B, 0xB4, 0x24, 0xD8, 0x00, 0x00, 0x00, 0x48, 0x8B, 0x84, 0x24, 0xD0, 0x00, 0x00, 0x00, 0x4C, 0x8D, 0x54, 0x24, 0x70}},
    {kCalques, 27, {0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00, 0x75, 0x3A, 0x81, 0xE1, 0xFF, 0xFF, 0x01, 0x00, 0x0F, 0xAF, 0x0D, 0x91, 0x46, 0xCE, 0x05}},
    {kRefaire, 27, {0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x38, 0x8B, 0x81, 0x74, 0x01, 0x00, 0x00, 0x85, 0xC0, 0x75, 0x0E, 0x48, 0x83, 0xC4, 0x38}},
    {kApplicable, 31, {0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x85, 0xC9, 0x74, 0x22, 0xF6, 0x81, 0xB0, 0x00, 0x00, 0x00, 0x01, 0x75, 0x19, 0x8B, 0xB1, 0x9C, 0x00, 0x00, 0x00, 0x8A, 0x41, 0x30, 0x48, 0x89}},
};

// Les fonctions, ou rien si le jeu charge n'est pas exactement celui qui a ete lu. `bad` : la premiere qui differe.
inline Calls Find(std::uint32_t build, std::uintptr_t base, std::size_t size, std::uint32_t* bad = nullptr) {
    if (bad) *bad = 0;
    if (build != kBuild || !base) return {};
    for (const Site& s : kSites) {
        if (s.rva + std::size_t{s.n} > size || std::memcmp(reinterpret_cast<const void*>(base + s.rva), s.bytes, s.n) != 0) {
            if (bad) *bad = s.rva;
            return {};
        }
    }
    if (kElements + std::size_t{8} > size || kVerrou + std::size_t{0x20} > size) return {};
    Calls c;
    c.prendre = reinterpret_cast<VerrouFn>(base + kPrendre);
    c.rendre = reinterpret_cast<VerrouFn>(base + kRendre);
    c.verrou = reinterpret_cast<void*>(base + kVerrou);
    c.laCase = reinterpret_cast<CaseFn>(base + kCase);
    c.charger = reinterpret_cast<ChargerFn>(base + kCharger);
    c.prete = reinterpret_cast<PreteFn>(base + kPrete);
    c.poser = reinterpret_cast<PoserFn>(base + kPoser);
    c.composant = reinterpret_cast<ComposantFn>(base + kComposant);
    c.personne = reinterpret_cast<PersonneFn>(base + kPersonne);
    c.elements = reinterpret_cast<const std::uint8_t* const*>(base + kElements);
    const auto pareil = [&](std::uint32_t rva) {
        for (const Site& s : kSitesEnPlus)
            if (s.rva == rva) return s.rva + std::size_t{s.n} <= size && std::memcmp(reinterpret_cast<const void*>(base + s.rva), s.bytes, s.n) == 0;
        return false;
    };
    if (pareil(kFiche)) c.fiche = reinterpret_cast<FicheFn>(base + kFiche);
    if (pareil(kVerifier)) c.file = reinterpret_cast<const std::uint8_t*>(base + kFile);
    if (pareil(kDirect)) c.direct = reinterpret_cast<DirectFn>(base + kDirect);
    if (pareil(kCalques) && pareil(kRefaire)) {  // les deux, ou aucune
        c.calques = reinterpret_cast<CalquesFn>(base + kCalques);
        c.refaire = reinterpret_cast<RefaireFn>(base + kRefaire);
    }
    if (pareil(kApplicable)) c.applicable = reinterpret_cast<ApplicableFn>(base + kApplicable);
    return c;
}

namespace detail {
template <class T> inline T Lit(const std::uint8_t* p, std::size_t ou) {
    T v;
    std::memcpy(&v, p + ou, sizeof(T));
    return v;
}
inline constexpr std::uint32_t kGroupesMax = 1u << 16, kEtatsMax = 4096, kEtiquettesMax = 256;

// Appelle f(empreinte, element) pour chaque element des humains ; f rend faux pour s'arreter. Sans protection : l'appelant l'a.
template <class F> inline void Chaque(const std::uint8_t* table, F&& f) {
    if (!table || table[0x28] != 1) return;
    const auto* elements = Lit<const std::uint8_t*>(table, 0x10);
    const auto groupes = Lit<std::uint32_t>(table, 0x18);
    const auto* g = Lit<const std::uint8_t*>(table, 0x20);
    if (!elements || !g || groupes > kGroupesMax) return;
    for (std::uint32_t i = 0; i < groupes; ++i, g += 0xD0)
        for (int k = 0; k < 16; ++k) {
            if (g[k] >= 0x80) continue;  // place vide
            const std::uint8_t* e = g + 0x10 + k * 12;
            if (!f(Lit<std::uint32_t>(e, 0), elements + std::size_t{Lit<std::uint32_t>(e, 4)} * 0x58)) return;
        }
}
// Les etiquettes d'un element : (type, valeur) l'une apres l'autre. Rend combien il y en a, meme au dela de `max`.
inline int Etiquettes(const std::uint8_t* e, Etiquette* out, int max) {
    const auto* t = Lit<const std::uint8_t*>(e, 0x30);
    const unsigned types = Lit<std::uint16_t>(e, 0x38);
    int n = 0;
    if (!t || types > kEtiquettesMax) return 0;
    for (unsigned i = 0; i < types; ++i, t += 24) {
        const auto combien = Lit<std::uint32_t>(t, 0xC);
        const auto* v = Lit<const std::uint8_t*>(t, 0x10);
        if (!v || combien > kEtiquettesMax) continue;
        for (std::uint32_t k = 0; k < combien; ++k, ++n)
            if (out && n < max) out[n] = {Lit<std::uint32_t>(t, 0), Lit<std::uint32_t>(v, std::size_t{k} * 4)};
    }
    return n;
}
inline Element Fiche(std::uint32_t empreinte, const std::uint8_t* e) {
    Element r;
    r.element = empreinte;
    r.parent = Lit<std::uint32_t>(e, 4);
    r.categorie = Lit<std::uint32_t>(e, 0x18);
    r.etats = Lit<std::uint32_t>(e, 0xC);
    const auto* etats = Lit<const std::uint8_t*>(e, 0x10);
    if (r.etats > kEtatsMax || !etats) r.etats = 0;
    if (r.etats) r.etat = Lit<std::uint32_t>(etats, 0);
    r.etiquettes = static_cast<std::uint32_t>(Etiquettes(e, nullptr, 0));
    return r;
}
}  // namespace detail

// Les elements d'une categorie (0 : tous). Rend combien il y en a, meme au dela de `max` ; -1 si la base n'est pas lisible.
// `reference` et `etat` (0 : aucun) : l'element porte ; chaque ligne dit alors combien d'etiquettes elle partage avec lui, et
// son etat est celui-la quand elle l'a.
inline int Elements(const Calls& c, std::uint32_t categorie, std::uint32_t reference, std::uint32_t etat, Element* out, int max) {
    if (!c) return -1;
    int n = 0, connues = 0;
    Etiquette siennes[detail::kEtiquettesMax];
    __try {
        const std::uint8_t* table = *c.elements;
        if (!table || table[0x28] != 1) return -1;
        if (reference)
            detail::Chaque(table, [&](std::uint32_t h, const std::uint8_t* e) {
                if (h != reference) return true;
                connues = detail::Etiquettes(e, siennes, static_cast<int>(detail::kEtiquettesMax));
                if (connues > static_cast<int>(detail::kEtiquettesMax)) connues = static_cast<int>(detail::kEtiquettesMax);
                return false;
            });
        detail::Chaque(table, [&](std::uint32_t h, const std::uint8_t* e) {
            if (categorie && detail::Lit<std::uint32_t>(e, 0x18) != categorie) return true;
            if (out && n < max) {
                Element f = detail::Fiche(h, e);
                Etiquette vues[detail::kEtiquettesMax];
                int m = connues ? detail::Etiquettes(e, vues, static_cast<int>(detail::kEtiquettesMax)) : 0;
                if (m > static_cast<int>(detail::kEtiquettesMax)) m = static_cast<int>(detail::kEtiquettesMax);
                for (int i = 0; i < m; ++i)
                    for (int k = 0; k < connues; ++k)
                        if (vues[i].type == siennes[k].type && vues[i].valeur == siennes[k].valeur) { ++f.communes; break; }
                const auto* etats = detail::Lit<const std::uint8_t*>(e, 0x10);
                for (std::uint32_t k = 0; etat && k < f.etats; ++k)
                    if (detail::Lit<std::uint32_t>(etats, std::size_t{k} * 0xB8) == etat) { f.etat = etat; f.memeEtat = 1; break; }
                out[n] = f;
            }
            ++n;
            return true;
        });
    } __except (1) { return -1; }
    return n;
}

// Les etiquettes de tous les elements d'une categorie, en une seule traversee de la base (Lire en refait une par element : pour 400
// pieces, ce serait une longue image). Seulement les `types` demandes, une ligne par valeur. Rend combien il y en a, meme au dela de
// `max` ; -1 si la base n'est pas lisible.
struct EtiquetteDe { std::uint32_t element = 0, type = 0, valeur = 0; };
inline int EtiquettesDe(const Calls& c, std::uint32_t categorie, const std::uint32_t* types, int combien, EtiquetteDe* out, int max) {
    if (!c || !types) return -1;
    int n = 0;
    __try {
        const std::uint8_t* table = *c.elements;
        if (!table || table[0x28] != 1) return -1;
        detail::Chaque(table, [&](std::uint32_t h, const std::uint8_t* e) {
            if (detail::Lit<std::uint32_t>(e, 0x18) != categorie) return true;
            Etiquette vues[detail::kEtiquettesMax];
            int m = detail::Etiquettes(e, vues, static_cast<int>(detail::kEtiquettesMax));
            if (m > static_cast<int>(detail::kEtiquettesMax)) m = static_cast<int>(detail::kEtiquettesMax);
            for (int i = 0; i < m; ++i)
                for (int k = 0; k < combien; ++k) {
                    if (vues[i].type != types[k]) continue;
                    if (out && n < max) out[n] = {h, vues[i].type, vues[i].valeur};
                    ++n;
                    break;
                }
            return true;
        });
    } __except (1) { return -1; }
    return n;
}

// La fiche d'un element : ses etiquettes et ses etats. Rend 1 s'il existe.
inline int Lire(const Calls& c, std::uint32_t element, Element* fiche, Etiquette* etiquettes, int maxEtiquettes, std::uint32_t* etats, int maxEtats) {
    if (!c || !element) return 0;
    int vu = 0;
    __try {
        detail::Chaque(*c.elements, [&](std::uint32_t h, const std::uint8_t* e) {
            if (h != element) return true;
            vu = 1;
            const Element f = detail::Fiche(h, e);
            if (fiche) *fiche = f;
            if (etiquettes) detail::Etiquettes(e, etiquettes, maxEtiquettes);
            const auto* s = detail::Lit<const std::uint8_t*>(e, 0x10);
            if (etats && s)
                for (std::uint32_t k = 0; k < f.etats && static_cast<int>(k) < maxEtats; ++k) etats[k] = detail::Lit<std::uint32_t>(s, std::size_t{k} * 0xB8);
            return false;
        });
    } __except (1) { return 0; }
    return vu;
}

// La reference d'un personnage, telle que les scripts la gardent.
struct alignas(16) PedRef { std::uint64_t lo = 0, hi = 0; };

// Ce que porte un personnage. Rend combien de pieces, -1 si ce n'est pas lisible.
inline int Porte(const Calls& c, const PedRef& ped, Piece* out, int max) {
    if (!c || !ped.lo) return -1;
    int n = 0;
    __try {
        const void* personnage = c.personne(&ped.lo);
        if (!personnage) return -1;
        const std::uint8_t* k = c.composant(detail::Lit<std::uint32_t>(static_cast<const std::uint8_t*>(personnage), 0x9C));
        if (!k) return -1;
        const auto pieces = detail::Lit<std::uint32_t>(k, 0x160);
        if (pieces > 192) return -1;
        for (std::uint32_t i = 0; i < pieces; ++i) {
            const auto* bloc = detail::Lit<const std::uint8_t*>(k, 0x168 + std::size_t{i / 3} * 8);
            const auto* e = bloc ? detail::Lit<const std::uint8_t*>(bloc, std::size_t{i % 3} * 0x28 + 8) : nullptr;
            if (!e) continue;
            if (out && n < max) out[n] = {detail::Lit<std::uint32_t>(e, 0), detail::Lit<std::uint32_t>(e, 4), detail::Lit<std::uint32_t>(e, 0xC), detail::Lit<std::uint32_t>(e, 0x10)};
            ++n;
        }
    } __except (1) { return -1; }
    return n;
}

enum : std::int32_t { kOui = 1, kNon = 0, kAbsent = -2 };
// Pourquoi le jeu dit non a une pose : ses propres questions, dans son ordre (0x27782F0, puis 0x2778520). Le menu a les memes nombres
// (Look::kMotifs, samples/trainer/hnh_look.hpp).
enum : std::int32_t {
    kSansDemande = -11,   // cette demande n'existe plus
    kPasRemplie = -12,    // elle n'a pas ete finie (+0x7C)
    kPasPartie = -13,     // son chargement n'est pas parti (+0x7D)
    kSansPersonne = -14,  // ce n'est pas un personnage
    kFilePleine = -15,    // plus de 255 poses attendent, dans tout le jeu
    kPasAffiche = -16,    // rien ne le dessine en ce moment (+0x28)
    kSansTenue = -17,     // il n'a pas de quoi porter une tenue
    kSansFiche = -18,     // le chargement n'est pas connu
    kPasCharge = -19,     // il n'est pas fini : ce qui est arrive (+0x39) ne couvre pas ce que la demande exige (+0xA)
    kFichePrise = -20,    // la fiche sert a autre chose (+0x3D8)
    kTropSurLui = -21,    // plus de 23 poses attendent deja, sur lui
    kAutreRaison = -22,   // aucune de ces questions ne l'explique
};
inline const char* Raison(std::int32_t code) {
    switch (code) {
        case kOui: return "oui";
        case kSansDemande: return "cette demande n'existe plus";
        case kPasRemplie: return "la demande n'est pas remplie";
        case kPasPartie: return "son chargement n'est pas parti";
        case kSansPersonne: return "ce n'est pas un personnage";
        case kFilePleine: return "la file des poses est pleine";
        case kPasAffiche: return "le personnage n'est pas affiche";
        case kSansTenue: return "ce personnage ne porte pas de tenue";
        case kSansFiche: return "son chargement n'est pas connu";
        case kPasCharge: return "pas fini de charger";
        case kFichePrise: return "son chargement sert a autre chose";
        case kTropSurLui: return "trop de poses attendent sur lui";
        case kAutreRaison: return "raison inconnue";
        case kAbsent: return "absent de ce jeu";
        default: return "non";
    }
}

// Lance le chargement de la demande. kNon : le jeu n'en veut pas (vide, trop grande, deja partie).
inline std::int32_t Charger(const Calls& c, std::uint32_t demande) {
    if (!c) return kAbsent;
    const Rappel reussi, rate;
    return c.charger(demande, 6, &reussi, &rate) ? kOui : kNon;
}
// La demande est-elle chargee, jusqu'au dernier niveau de detail qu'elle exige ? L'identifiant se copie sous le verrou des demandes, comme
// fait le jeu. kSansDemande : elle n'existe plus, inutile d'attendre.
inline std::int32_t Prete(const Calls& c, std::uint32_t demande) {
    if (!c) return kAbsent;
    std::uint32_t id[3] = {};
    bool la = false;
    c.prendre(c.verrou);
    __try {
        if (const std::uint8_t* k = c.laCase(demande)) {
            std::memcpy(id, k, sizeof(id));
            la = true;
        }
    } __finally {
        c.rendre(c.verrou);
    }
    if (!la) return kSansDemande;
    return id[0] && c.prete(id) ? kOui : kNon;
}

// Ce que le jeu voit au moment de poser. `code` : kOui si rien ne s'y oppose, sinon la premiere question qui dit non. Des lectures, rien
// d'autre : cela ne pose rien et ne change rien. `ped` nul : la demande seule.
struct Examen {
    std::int32_t code = kOui;
    std::uint32_t id[3] = {};
    std::uint32_t tenue = 0, pieces = 0;             // la tenue de base de la demande, et combien de pieces elle y change
    std::uint32_t voulu = 0, arrive = 0, exige = 0;  // un bit par niveau de detail : demande au disque, arrive, exige pour poser
    std::uint32_t enFile = 0, surLui = 0;            // les poses qui attendent : dans tout le jeu, et sur lui
};
// Un niveau comprend tous ceux d'avant (0x55B1FC0).
inline bool Couvre(std::uint32_t arrive, std::uint32_t exige) {
    const std::uint32_t tous = exige & 8 ? 15u : exige & 4 ? 7u : exige & 2 ? 3u : 1u;
    return (arrive & tous) == tous;
}
inline Examen Examiner(const Calls& c, const PedRef* ped, std::uint32_t demande) {
    Examen x;
    if (!c) { x.code = kAbsent; return x; }
    const auto non = [&x](std::int32_t code) { if (x.code == kOui) x.code = code; };
    std::uint8_t k[0x80] = {};
    bool la = false;
    __try {
        c.prendre(c.verrou);
        __try {
            if (const std::uint8_t* p = c.laCase(demande)) {
                std::memcpy(k, p, sizeof(k));
                la = true;
            }
        } __finally {
            c.rendre(c.verrou);
        }
        if (!la) non(kSansDemande);
        else if (!k[0x7C]) non(kPasRemplie);
        else if (!k[0x7D]) non(kPasPartie);
        std::memcpy(x.id, k, sizeof(x.id));
        x.exige = k[0xA];
        x.tenue = detail::Lit<std::uint32_t>(k, 0x10);
        x.pieces = detail::Lit<std::uint32_t>(k, 0x4C);
        const std::uint8_t* tenue = nullptr;
        if (ped) {
            const auto* p = static_cast<const std::uint8_t*>(ped->lo ? c.personne(&ped->lo) : nullptr);
            if (!p) non(kSansPersonne);
            if (c.file) x.enFile = detail::Lit<std::uint32_t>(c.file, 4) - detail::Lit<std::uint32_t>(c.file, 0);
            if (x.enFile > 0xFF) non(kFilePleine);
            if (p && !detail::Lit<std::uint64_t>(p, 0x28)) non(kPasAffiche);
            tenue = p ? c.composant(detail::Lit<std::uint32_t>(p, 0x9C)) : nullptr;
            if (!tenue) non(kSansTenue);
        }
        if (c.fiche && la) {
            const std::uint8_t* f = x.id[0] ? c.fiche(x.id) : nullptr;
            if (!f) non(kSansFiche);
            else {
                x.voulu = f[0x38];
                x.arrive = f[0x39];
                if (!Couvre(x.arrive, x.exige)) non(kPasCharge);
                if (detail::Lit<std::uint64_t>(f, 0x3D8)) non(kFichePrise);
            }
        }
        if (tenue) x.surLui = detail::Lit<std::uint32_t>(tenue, 0x154);
        if (x.surLui > 0x17) non(kTropSurLui);
    } __except (1) { non(kAutreRaison); }
    return x;
}

// Ce que fera la file des poses en arrivant a lui (0x4ECCD60) : 1 elle met la tenue, 0 elle jette la pose sans que personne le sache,
// -1 on ne sait pas. Pour le journal seulement : c'est la seule question que le jeu pose encore apres avoir dit oui.
inline std::int32_t Applicable(const Calls& c, const PedRef& ped) {
    if (!c || !c.applicable) return -1;
    __try {
        const void* personnage = ped.lo ? c.personne(&ped.lo) : nullptr;
        return personnage && c.applicable(personnage) ? 1 : 0;
    } __except (1) { return -1; }
}

// Apres une pose acceptee, la fonction de script du jeu (0xCB938A84ADA7AA53) refait ce qu'il porte pour un moment par-dessus sa tenue :
// nous aussi. Sans rien de tel sur lui, il n'y a rien a faire.
inline void Refaire(const Calls& c, const void* personnage) {
    if (!c.calques || !c.refaire) return;
    if (std::uint8_t* k = c.calques(detail::Lit<std::uint32_t>(static_cast<const std::uint8_t*>(personnage), 0x9C))) c.refaire(k);
}
// Pose la demande. Rend kOui, ou la raison du refus. `vu` : ce que le jeu avait devant lui.
inline std::int32_t Poser(const Calls& c, const PedRef& ped, std::uint32_t demande, Examen* vu = nullptr) {
    if (!c) return kAbsent;
    const Examen x = Examiner(c, &ped, demande);
    if (vu) *vu = x;
    void* personnage = ped.lo ? c.personne(&ped.lo) : nullptr;
    if (!personnage) return kSansPersonne;
    const Rappel reussi, rate;
    if (!c.poser(personnage, demande, &reussi, &rate)) return x.code == kOui ? kAutreRaison : x.code;
    Refaire(c, personnage);
    return kOui;
}
// Les façons de poser, a essayer dans cet ordre. La premiere est celle des magasins et de la garde-robe du jeu. Les deux autres passent par
// la fonction que la pose appelle elle-meme, et que d'autres scripts appellent par 0x33E80177B03DA5B6 : on lui donne l'identifiant de la
// tenue chargee, pas le numero de la demande.
enum : std::int32_t {
    kParDemande = 1,
    kParLaFile = 2,  // par la file des poses, sans essayer d'abord le changement rapide (le troisieme argument du script a 1) : quand la
                     // premiere a dit oui sans que rien ne change, ou non sans raison connue
    kMoinsFin = 3,   // avec les niveaux de detail deja la, quand le dernier n'arrive pas. Dans une vraie partie, presque toutes les fiches des
                     // passants en demandent moins que la sienne. Il en faut trois sur quatre : en dessous, il serait grossier de pres
};
inline const char* Facon(std::int32_t facon) {
    return facon == kParDemande ? "comme les magasins du jeu" : facon == kParLaFile ? "par la file des poses" : facon == kMoinsFin ? "sans le dernier niveau de detail" : "inconnue";
}
inline std::int32_t PoserPar(const Calls& c, const PedRef& ped, std::uint32_t demande, std::int32_t facon, Examen* vu = nullptr) {
    if (facon == kParDemande) return Poser(c, ped, demande, vu);
    if (!c || !c.direct || !c.fiche || (facon != kParLaFile && facon != kMoinsFin)) return kAbsent;
    const Examen x = Examiner(c, &ped, demande);
    if (vu) *vu = x;
    std::uint32_t id[3] = {x.id[0], x.id[1], x.id[2]};
    if (facon == kMoinsFin) {
        if (x.code != kPasCharge) return x.code == kOui ? Poser(c, ped, demande) : x.code;
        if (!Couvre(x.arrive, 7)) return kPasCharge;
        id[2] = (id[2] & 0xFF00FFFFu) | (7u << 16);  // +0xA : ce que la pose exige ; la fiche se retrouve par les deux premiers mots
    }
    void* personnage = ped.lo ? c.personne(&ped.lo) : nullptr;
    if (!personnage) return kSansPersonne;
    const auto sorte = static_cast<std::uint8_t>(facon == kParLaFile ? 1 : 2);
    const Rappel reussi, rate;
    if (!id[0] || !c.direct(personnage, id, sorte, 0, &reussi, &rate)) return facon == kMoinsFin || x.code == kOui ? kAutreRaison : x.code;
    Refaire(c, personnage);
    return kOui;
}

}  // namespace shvi::gta6::tenue
