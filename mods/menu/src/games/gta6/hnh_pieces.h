// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : les pieces que CE vehicule accepte, par le chemin du jeu lui-meme, pour la page « Garage » du menu.
//
// La table lue par `Lister` (0xA922F48, hnh_garage.h) range les pieces par CATEGORIE de l'atelier : ses dix-huit cles ne sont celles d'aucun
// vehicule, d'ou les « -3 » de la premiere partie. La fonction du jeu « ce vehicule accepte-t-il cette piece ? » (0x3817CB0, la fonction de
// script 0x2A3EF9B7C56C783A) part du composant du vehicule : la cle de sa fiche d'usine (+2E0), cherchee dans la table 0xA922F20 ; puis
// 0x32EC820 fait la liste : ses pieces a lui, puis celles des groupes de sa fiche et des groupes de ses familles. On lit les memes champs.
//
// Une voiture accepte jusqu'a vingt mille pieces, sur quatre cents emplacements. On ne rend que les emplacements ou elle a une piece a elle et
// ceux que le menu sait nommer, deux cents pieces au plus chacun : les siennes d'abord, puis ses groupes, puis ses familles.
//
// RIEN N'EST ECRIT ICI, et aucune fonction du jeu n'est appelee en dehors des deux qui trouvent le vehicule et son composant. Lu dans le
// programme du jeu (Xbox 1.0.2.1, horodatage 1794606036) ; compare sur 30 voitures d'une partie : 4 374 des 4 405 pieces montees y sont.
#pragma once
#include "hnh_garage.h"

namespace shvi::gta6::garage {

inline constexpr std::uint32_t kFiches = 0xA922F20;
inline constexpr std::uint32_t kParPlace = 200, kPlacesAuPlus = 384, kPiecesParListe = 4096, kGroupesAuPlus = 1024, kFamillesAuPlus = 64, kPlacesParGroupe = 64;

// Les octets attendus : la table et la cle de la fiche, l'entree valide, l'appel qui fait la liste ; dans celle-ci : les pieces a elle (combien
// a +2C de ses donnees, ou a +30), les groupes de la fiche (+5C, +60), ses familles (+4C, +50), les groupes d'une famille (la liste a +28),
// et les pieces d'un groupe (la liste a +20 de ses donnees). Aucun ne touche une lecture de gs:[58h], que notre moteur reecrit.
inline constexpr Site kSitesFiches[] = {
    {0x3817CC7, 24, {0x48, 0x8B, 0x0D, 0x52, 0xB2, 0x10, 0x07, 0x48, 0x85, 0xC9, 0x0F, 0x84, 0x3F, 0x01, 0x00, 0x00, 0x8B, 0x80, 0xE0, 0x02, 0x00, 0x00, 0x85, 0xC0}},
    {0x3817D8B, 10, {0x80, 0x79, 0x19, 0x01, 0x0F, 0x85, 0x81, 0x00, 0x00, 0x00}},
    {0x3817DA5, 5, {0xE8, 0x76, 0x4A, 0xAD, 0xFF}},
    {0x32EC830, 19, {0x48, 0x8B, 0x41, 0x10, 0x48, 0x89, 0xCB, 0x48, 0x89, 0x54, 0x24, 0x28, 0x48, 0x8D, 0x48, 0x28, 0x48, 0x39, 0xD1}},
    {0x32EC84C, 23, {0x8B, 0x70, 0x2C, 0x48, 0x85, 0xF6, 0x74, 0x68, 0x4C, 0x8B, 0x70, 0x30, 0x48, 0x89, 0xF7, 0x48, 0xC1, 0xE7, 0x02, 0x39, 0x32, 0x73, 0x42}},
    {0x32EC8BC, 12, {0x8B, 0x73, 0x5C, 0x48, 0x85, 0xF6, 0x74, 0x35, 0x4C, 0x8B, 0x7B, 0x60}},
    {0x32EC8FB, 52, {0x8B, 0x43, 0x4C, 0x48, 0x85, 0xC0, 0x0F, 0x84, 0xE6, 0x00, 0x00, 0x00, 0x48, 0x8B, 0x4B, 0x50, 0x89, 0xF5, 0x48, 0x8D, 0x04, 0xC1, 0x48, 0x89, 0x44, 0x24,
                     0x38, 0x48, 0x89, 0x4C, 0x24, 0x40, 0x48, 0x8B, 0x09, 0xE8, 0xAD, 0xA9, 0x67, 0xFD, 0x8B, 0x48, 0x04, 0x48, 0x85, 0xC9, 0x0F, 0x84, 0xA8, 0x00, 0x00, 0x00}},
    {0x32ECA05, 40, {0x49, 0x8B, 0x06, 0x48, 0x8B, 0x48, 0x10, 0xE8, 0xCF, 0x7A, 0x08, 0xFD, 0x4C, 0x8B, 0x4C, 0x24, 0x28, 0x8B, 0x48, 0x04, 0x48, 0x85, 0xC9, 0x0F, 0x84, 0xC9,
                     0x00, 0x00, 0x00, 0x4C, 0x8B, 0x78, 0x08, 0x4D, 0x8D, 0x24, 0x8F, 0x45, 0x8B, 0x2F}},
    {0x9672D0, 5, {0x48, 0x8D, 0x41, 0x28, 0xC3}},
    {0x3744E0, 5, {0x48, 0x8D, 0x41, 0x20, 0xC3}},
};

// La table des fiches d'usine ; nulle si un seul octet attendu differe : le reste de la page marche. `bad` : le premier endroit qui differe.
inline const std::uint8_t* const* Fiches(const Calls& c, std::uintptr_t base, std::size_t size, std::uint32_t* bad = nullptr) {
    if (bad) *bad = 0;
    if (!c || !c.entite || !c.composant || kFiches + std::size_t{8} > size) return nullptr;
    for (const Site& s : kSitesFiches)
        if (s.rva + std::size_t{s.n} > size || std::memcmp(reinterpret_cast<const void*>(base + s.rva), s.bytes, s.n) != 0) {
            if (bad) *bad = s.rva;
            return nullptr;
        }
    return reinterpret_cast<const std::uint8_t* const*>(base + kFiches);
}

namespace detail {
// Une liste du jeu : combien (borne), puis ou.
struct Suite { const std::uint8_t* ou; std::uint32_t n; };
inline Suite LaSuite(const std::uint8_t* p, std::size_t combien, std::uint32_t auPlus) {
    Suite s{Lit<const std::uint8_t*>(p, combien + 4), Lit<std::uint32_t>(p, combien)};
    if (!s.ou) s.n = 0;
    if (s.n > auPlus) s.n = auPlus;
    return s;
}

// Ce qui est retenu, par emplacement : jamais deux fois la meme piece. Trois cents Kio, donc pas sur la pile ; un seul suffit, le verrou des
// fonctions de script est pris.
struct Tri {
    struct Place { std::uint32_t cle, n; };
    Place places[kPlacesAuPlus];
    std::uint32_t vues[kPlacesAuPlus][kParPlace];
    std::uint32_t combien;
    const std::uint8_t *socle, *pieces;
    Piece* out;
    std::int32_t max, n;
};
inline Tri g_tri;

inline std::uint32_t Rang(const Tri& t, std::uint32_t cle) {
    for (std::uint32_t k = 0; k < t.combien; ++k) if (t.places[k].cle == cle) return k;
    return kPlacesAuPlus;
}
inline void Montrer(Tri& t, std::uint32_t cle) {
    if (cle && t.combien < kPlacesAuPlus && Rang(t, cle) == kPlacesAuPlus) t.places[t.combien++] = {cle, 0};
}
inline bool Pleine(const Tri& t, std::uint32_t rang) { return rang != kPlacesAuPlus && t.places[rang].n >= kParPlace; }

// `source` : le groupe d'ou elles viennent ; 0 : les siennes, dont l'emplacement se montre toujours. `seul` : le rang de l'emplacement unique du
// groupe, pour s'arreter des qu'il est plein ; kPlacesAuPlus sinon.
inline void Retenir(Tri& t, const Suite& cles, std::uint32_t source, std::uint32_t seul) {
    for (std::uint32_t k = 0; k < cles.n && t.n < t.max && !Pleine(t, seul); ++k) {
        Piece x;
        x.piece = Lit<std::uint32_t>(cles.ou, std::size_t{k} * 4);
        const std::uint8_t* q = Trouver(t.pieces, t.socle, x.piece);  // une piece que le jeu ne saurait pas monter n'est pas rendue
        if (!q) continue;
        x.emplacement = Lit<std::uint32_t>(q, 0x0C);
        if (!source) Montrer(t, x.emplacement);
        const std::uint32_t r = Rang(t, x.emplacement);
        if (r == kPlacesAuPlus || Pleine(t, r)) continue;
        bool deja = false;
        for (std::uint32_t j = 0; j < t.places[r].n && !deja; ++j) deja = t.vues[r][j] == x.piece;
        if (deja) continue;
        t.vues[r][t.places[r].n++] = x.piece;
        x.sorte = Lit<std::uint32_t>(q, 0x10);
        x.nom = Lit<std::uint32_t>(q, 0x18);
        x.ligne = source;
        t.out[t.n++] = x;
    }
}
// Les pieces d'un groupe, s'il touche un emplacement a montrer qui a encore de la place.
inline void Groupe(Tri& t, const std::uint8_t* g) {
    const auto* d = g ? Lit<const std::uint8_t*>(g, 0x10) : nullptr;
    if (!d) return;
    const Suite places = LaSuite(d, 0x14, kPlacesParGroupe);
    bool utile = false;
    std::uint32_t r = kPlacesAuPlus;
    for (std::uint32_t k = 0; k < places.n && !utile; ++k) {
        r = Rang(t, Lit<std::uint32_t>(places.ou, std::size_t{k} * 4));
        utile = r != kPlacesAuPlus && !Pleine(t, r);
    }
    if (utile) Retenir(t, LaSuite(d, 0x24, kPiecesParListe), Lit<std::uint32_t>(g, 0x20), places.n == 1 ? r : kPlacesAuPlus);
}

inline std::int32_t Acceptees(const Calls& c, const std::uint8_t* const* fiches, const std::uint64_t* reference, const std::uint32_t* connus, std::int32_t combien, Piece* out, std::int32_t max) {
    const std::uint8_t *socle = *c.socle, *pieces = *c.pieces, *table = *fiches;
    if (!socle || !pieces || !table) return kPasPret;
    const std::uint8_t* v = c.entite(reference);
    const std::uint8_t* x = v ? c.composant(Lit<std::uint32_t>(v, 0x9C)) : nullptr;
    if (!x) return 0;
    const std::uint8_t* f = Entree(table, socle, Lit<std::uint32_t>(x, 0x2E0));
    const std::uint8_t* d = f ? Lit<const std::uint8_t*>(f, 0x10) : nullptr;
    if (!d) return kInconnue;
    Tri& t = g_tri;
    t.combien = 0;
    t.socle = socle;
    t.pieces = pieces;
    t.out = out;
    t.max = max;
    t.n = 0;
    for (std::int32_t k = 0; connus && k < combien; ++k) Montrer(t, connus[k]);
    Retenir(t, LaSuite(d, 0x2C, kPiecesParListe), 0, kPlacesAuPlus);
    const Suite groupes = LaSuite(f, 0x5C, kGroupesAuPlus), familles = LaSuite(f, 0x4C, kFamillesAuPlus);
    for (std::uint32_t k = 0; k < groupes.n; ++k) Groupe(t, Lit<const std::uint8_t*>(groupes.ou, std::size_t{k} * 8));
    for (std::uint32_t k = 0; k < familles.n; ++k) {
        const auto* famille = Lit<const std::uint8_t*>(familles.ou, std::size_t{k} * 8);
        const Suite siens = famille ? LaSuite(famille, 0x2C, kGroupesAuPlus) : Suite{nullptr, 0};
        for (std::uint32_t j = 0; j < siens.n; ++j) Groupe(t, Lit<const std::uint8_t*>(siens.ou, std::size_t{j} * 8));
    }
    return t.n;
}
}  // namespace detail

// Les pieces que ce vehicule accepte : aux emplacements `connus`, et a tous ceux ou il en a une a lui. `ligne` de chacune : le groupe d'ou elle
// vient, 0 pour les siennes. Rend combien il y en a dans `out` ; 0 : pas un vehicule ; ou un code negatif.
inline std::int32_t Acceptees(const Calls& c, const std::uint8_t* const* fiches, std::uint64_t lo, std::uint64_t hi, const std::uint32_t* connus, std::int32_t combien, Piece* out, std::int32_t max) {
    if (!c || !fiches || !c.entite || !c.composant || !lo || !out || max <= 0) return kAutreJeu;
    const std::uint64_t reference[2] = {lo, hi};
    std::int32_t n = kPasPret;
    c.prendre(c.verrou);
    __try {
        __try {
            n = detail::Acceptees(c, fiches, reference, connus, combien, out, max);
        } __except (1) {
            n = kPasPret;
        }
    } __finally {
        c.rendre(c.verrou);
    }
    return n;
}

}  // namespace shvi::gta6::garage
