// SPDX-License-Identifier: GPL-3.0-or-later
// 1.17 : la garde-robe du jeu dur. Une par personnage : ce que chacun porte vraiment chez lui, et ce que porte sa copie chez les autres. Le 31 decembre au soir,
// aucune tenue complete et une seule partielle : la copie d'un ami nait avec le corps, la tete et les habits d'un inconnu, et la 1.16.1 refuse presque tout des
// que les deux corps different (« hnh_style1159 etat=partiel corps=different »).
// Les fonctions suivent la garde-robe imitee de trainer_tests.cpp (FauxJeu, relevee dans le programme du jeu), avec ce que la partie y ajoute : une piece se
// charge en 0,2 a 1,5 s, une pose se voit un peu plus tard, un personnage cache la refuse, un personnage simplifie arrete le jeu.
#pragma once
#include "hnh_online_vie_tests.hpp"

namespace garderobe {

using L = trainer::hnh::Look;
using quatre::Etre;
using quatre::Monde;
using Habits = std::vector<L::Piece>;
constexpr std::uint32_t kBase = L::kBase, kUsee = 0x0A0B0C01u, kNeuve = 0x0A0B0C02u;  // trois etats ; « base » est le plus courant
constexpr std::uint32_t kCorpsDUnPassant[] = {0x5A110001u, 0x5A110002u};             // deux autres corps d'homme : ceux avec lesquels une copie nait
inline std::uint32_t Mot(const char* m) { return trainer::HashName32(m); }

inline const std::vector<L::Item>& Catalogue() {
    static const std::vector<L::Item> tout = [] {
        std::vector<L::Item> l;
        const auto un = [&l](std::uint32_t item, std::uint32_t part) { if (item && std::none_of(l.begin(), l.end(), [item](const L::Item& i) { return i.item == item; })) l.push_back({item, 0, part, kBase, 3, 1, 1, 1}); };
        un(trainer::hnh::kCorpsDeJason, trainer::hnh::kCorps);
        for (const std::uint32_t c : kCorpsDUnPassant) un(c, trainer::hnh::kCorps);
        for (const auto& p : trainer::hnh::kVisageDeJason) un(p.item, Mot(p.partie));
        for (const auto& v : trainer::hnh::kVisages) un(v.tetes[0], Mot("heads")), un(v.yeux, Mot("eyes")), un(v.sourcils, Mot("brows")), un(v.cils, Mot("lashes"));
        std::uint32_t n = 0x5A200000u;
        for (const char* m : {"hair", "haircolor", "shirt", "jacket", "pants", "shoes", "hat", "glasses", "watch", "necklace"}) {
            for (std::uint32_t k = 1; k <= 8; ++k) un(n + k, Mot(m));
            n += 0x100;
        }
        return l;
    }();
    return tout;
}
inline const L::Item* Fiche(std::uint32_t item) {
    for (const L::Item& i : Catalogue()) if (i.item == item) return &i;
    return nullptr;
}
// La k-ieme piece d'une partie (1 a 8), dans cet etat.
inline L::Piece Une(const char* partie, std::uint32_t k, std::uint32_t etat = kBase) {
    std::uint32_t vu = 0;
    for (const L::Item& i : Catalogue()) if (i.part == Mot(partie) && ++vu == k) return {i.item, etat, i.part, 1};
    return {};
}

struct Garde {
    struct Porte { Habits l; std::uint32_t vuA = 0, aVenirA = 0; Habits aVenir; };
    struct Demande { Habits l; std::uint32_t preteA = 0; bool lancee = false; };
    std::map<std::uint64_t, Porte> gens;
    std::map<std::uint32_t, Demande> demandes;
    std::uint32_t numero = 0x00050000u, hasard = 1;
    int poses = 0, refus = 0;
    std::uint32_t De(std::uint32_t nb) { hasard = hasard * 1103515245u + 12345u; return (hasard >> 12) % nb; }
};
inline std::map<const Monde*, Garde>& Toutes() { static std::map<const Monde*, Garde> g; return g; }

// Ce qu'il porte vraiment, a cet instant. Une copie nait habillee par le jeu : un autre corps, une autre tete, d'autres habits.
inline Habits& Porte(Monde& m, std::uint64_t id) {
    Garde& g = Toutes()[&m];
    const auto la = g.gens.find(id);
    Garde::Porte& p = la != g.gens.end() ? la->second : g.gens[id];
    if (la == g.gens.end()) {
        p.vuA = m.ms;
        const auto& v = trainer::hnh::kVisages[10 + g.De(10)];
        p.l = {{kCorpsDUnPassant[g.De(2)], kBase, trainer::hnh::kCorps, 1}, {v.tetes[0], kBase, Mot("heads"), 1}, {v.yeux, kBase, Mot("eyes"), 1}, {v.sourcils, kBase, Mot("brows"), 1}, {v.cils, kBase, Mot("lashes"), 1},
               Une("hair", 5 + g.De(4)), Une("haircolor", 5 + g.De(4)), Une("shirt", 5 + g.De(4)), Une("pants", 5 + g.De(4)), Une("shoes", 5 + g.De(4))};
        if (g.De(2)) p.l.push_back(Une("jacket", 5 + g.De(4)));
        if (g.De(3) == 0) p.l.push_back(Une("hat", 5 + g.De(4)));
    }
    if (p.aVenirA && static_cast<std::int32_t>(m.ms - p.aVenirA) >= 0) p.l = p.aVenir, p.aVenirA = 0;
    return p.l;
}
// Les trois amis : trois visages, trois tenues, le corps de Jason comme le menu le donne a tous.
inline Habits Tenue(int joueur) {
    const auto visage = [](int k) -> Habits {
        if (k < 0) { Habits l; for (const auto& p : trainer::hnh::kVisageDeJason) l.push_back({p.item, kBase, Mot(p.partie), 1}); return l; }
        const auto& v = trainer::hnh::kVisages[static_cast<std::size_t>(k)];
        return {{v.tetes[0], kBase, Mot("heads"), 1}, {v.yeux, kBase, Mot("eyes"), 1}, {v.sourcils, kBase, Mot("brows"), 1}, {v.cils, kBase, Mot("lashes"), 1}};
    };
    Habits l = visage(joueur == 0 ? -1 : joueur == 1 ? 0 : 5);
    const auto k = static_cast<std::uint32_t>(joueur % 4 + 1);
    l.push_back({trainer::hnh::kCorpsDeJason, kBase, trainer::hnh::kCorps, 1});
    for (const char* p : {"hair", "haircolor", "shirt", "pants", "shoes"}) l.push_back(Une(p, k, p[0] == 's' ? kUsee : kBase));
    if (joueur == 0) l.push_back(Une("hat", 1));
    if (joueur == 1) l.push_back(Une("jacket", 2, kNeuve)), l.push_back(Une("glasses", 1)), l.push_back(Une("watch", 1));
    if (joueur == 2) l.push_back(Une("jacket", 3)), l.push_back(Une("necklace", 1));
    return l;
}
inline void Mettre(Habits& l, const L::Piece& p) {
    l.erase(std::remove_if(l.begin(), l.end(), [&](const L::Piece& x) { return x.part == p.part; }), l.end());
    if (p.item) l.push_back(p);
}
struct Ecart { int fausses = 0; bool corps = false, visage = false; };
inline Ecart Comparer(const Habits& vrai, const Habits& montre) {
    Ecart e;
    const auto dans = [](const Habits& l, const L::Piece& p) { return std::any_of(l.begin(), l.end(), [&](const L::Piece& x) { return x.part == p.part && x.item == p.item && x.state == p.state; }); };
    for (const L::Piece& p : vrai) if (!dans(montre, p)) ++e.fausses, e.corps |= p.part == trainer::hnh::kCorps, e.visage |= p.part == Mot("heads");
    for (const L::Piece& p : montre) if (std::none_of(vrai.begin(), vrai.end(), [&](const L::Piece& x) { return x.part == p.part; })) ++e.fausses;  // une piece qu'il n'a pas
    return e;
}

// ------------------------------------------------------------------ les fonctions du jeu
inline Garde& Ici(Monde& m) { return Toutes()[&m]; }
template <class T> void Ecrire(std::uint64_t ou, std::size_t k, const T& v) { std::memcpy(reinterpret_cast<char*>(static_cast<std::uintptr_t>(ou)) + k * sizeof(T), &v, sizeof(T)); }
inline Etre* Quelquun(Monde& m, const std::uint64_t* a) { Etre* e = quatre::E(m, a); return e && !e->voiture ? e : nullptr; }
constexpr std::uint64_t kNon = 0xFFFFFFFFu;  // -1, en trente-deux bits

inline void Installer() {
    Toutes().clear();
    auto& t = quatre::Ajouts();
    const auto n = [&t](const char* nom, quatre::Fait q) { t[shvi::sdk::EngineHash(nom)] = q; };
    using W = const std::uint64_t*;
    n("HNH_LOOK_WORN", [](Monde& m, W a, std::uint64_t* r) {
        const Etre* e = Quelquun(m, a);
        if (!e || (a[0] != Monde::moi && quatre::TropLoin(m, *e, a))) { r[0] = kNon; return; }
        const Habits& l = Porte(m, a[0]);
        if (a[0] != Monde::moi && m.ms - Ici(m).gens[a[0]].vuA < 300) { r[0] = 0; return; }  // a peine ne : ses morceaux se chargent encore
        for (std::size_t k = 0; k < l.size() && k < a[3]; ++k) Ecrire(a[2], k, l[k]);
        r[0] = l.size();
    });
    n("HNH_LOOK_ITEMS", [](Monde&, W a, std::uint64_t* r) {
        std::uint64_t vus = 0;
        for (const L::Item& i : Catalogue()) {
            if (a[0] && i.part != static_cast<std::uint32_t>(a[0])) continue;
            if (vus < a[4]) Ecrire(a[3], static_cast<std::size_t>(vus), i);
            ++vus;
        }
        r[0] = vus;
    });
    n("HNH_LOOK_STATES", [](Monde&, W a, std::uint64_t* r) {
        if (!Fiche(static_cast<std::uint32_t>(a[0]))) { r[0] = kNon; return; }
        const std::uint32_t etats[] = {kBase, kUsee, kNeuve};
        for (std::size_t k = 0; k < 3 && k < a[2]; ++k) Ecrire(a[1], k, etats[k]);
        r[0] = 3;
    });
    n("HNH_LOOK_TAGS", [](Monde&, W a, std::uint64_t* r) {
        const L::Item* i = Fiche(static_cast<std::uint32_t>(a[0]));
        if (!i) { r[0] = kNon; return; }
        const L::Tag tag = i->part == trainer::hnh::kCorps ? L::Tag{trainer::hnh::garde::kSexe, trainer::hnh::garde::kHomme} : L::Tag{0x7A60001u, i->item};
        if (a[2]) Ecrire(a[1], 0, tag);
        r[0] = 1;
    });
    n("_0xF3C87E2F9F2FF6B1", [](Monde& m, W, std::uint64_t* r) {
        Garde& g = Ici(m);
        if (g.demandes.size() >= 8) { ++g.refus, r[0] = 0; return; }  // plus de place pour une demande
        g.demandes[++g.numero] = {}, r[0] = g.numero;
    });
    n("_0xB50C7619AE6B8700", [](Monde& m, W a, std::uint64_t* r) {
        const auto d = Ici(m).demandes.find(static_cast<std::uint32_t>(a[2]));
        if (d == Ici(m).demandes.end() || !Quelquun(m, a)) { r[0] = 0; return; }
        d->second.l = Porte(m, a[0]), r[0] = 1;
    });
    n("_0x015459341C6A1F83", [](Monde& m, W a, std::uint64_t* r) {
        const auto d = Ici(m).demandes.find(static_cast<std::uint32_t>(a[0]));
        const auto h = static_cast<std::uint32_t>(a[1]);
        if (d == Ici(m).demandes.end() || !Fiche(h)) { r[0] = 0; return; }
        auto& l = d->second.l;
        l.erase(std::remove_if(l.begin(), l.end(), [h](const L::Piece& p) { return p.item == h; }), l.end()), r[0] = 1;
    });
    n("_0x702229C7017811F7", [](Monde& m, W a, std::uint64_t* r) {
        const auto d = Ici(m).demandes.find(static_cast<std::uint32_t>(a[0]));
        const L::Item* i = Fiche(static_cast<std::uint32_t>(a[1]));
        const auto etat = static_cast<std::uint32_t>(a[1] >> 32);
        r[0] = 0;
        if (d == Ici(m).demandes.end() || !i) return;
        for (L::Piece& p : d->second.l) if (p.item == i->item) { if (p.state != etat) p.state = etat, r[0] = 1; return; }
        d->second.l.push_back({i->item, etat, i->part, 2}), r[0] = 1;
    });
    n("HNH_LOOK_LOAD", [](Monde& m, W a, std::uint64_t* r) {
        Garde& g = Ici(m);
        const auto d = g.demandes.find(static_cast<std::uint32_t>(a[0]));
        r[0] = d != g.demandes.end();
        if (r[0] && !d->second.lancee) d->second.lancee = true, d->second.preteA = m.ms + 200 + g.De(1300);
    });
    n("HNH_LOOK_READY", [](Monde& m, W a, std::uint64_t* r) {
        const auto d = Ici(m).demandes.find(static_cast<std::uint32_t>(a[0]));
        r[0] = d != Ici(m).demandes.end() && d->second.lancee && static_cast<std::int32_t>(m.ms - d->second.preteA) >= 0;
    });
    n("HNH_LOOK_PLACE", [](Monde& m, W a, std::uint64_t* r) {
        Garde& g = Ici(m);
        const auto d = g.demandes.find(static_cast<std::uint32_t>(a[2]));
        const auto raison = [r, &g](int c) { ++g.refus, r[0] = static_cast<std::uint32_t>(c); };
        Etre* e = Quelquun(m, a);
        if (!e) return raison(-14);
        if (a[0] != Monde::moi && quatre::TropLoin(m, *e, a)) { m.Faute("une tenue est posee sur quelqu'un de simplifie : le vrai jeu s'arrete"); return raison(-17); }
        if (d == g.demandes.end()) return raison(-11);
        if (!d->second.lancee || static_cast<std::int32_t>(m.ms - d->second.preteA) < 0) return raison(-19);
        if (!e->visible || !e->alpha) return raison(-16);
        Porte(m, a[0]);
        auto& p = g.gens[a[0]];
        p.aVenir = d->second.l, p.aVenirA = m.ms + 60 + g.De(140), ++g.poses, r[0] = 1;
    });
    n("_0x8D7FC24751107432", [](Monde& m, W a, std::uint64_t*) { Ici(m).demandes.erase(static_cast<std::uint32_t>(a[0])); });
    n("_0xB9548C32BD16DC09", [](Monde& m, W a, std::uint64_t* r) {
        if (!Quelquun(m, a)) { r[0] = 0; return; }
        const auto h = static_cast<std::uint32_t>(a[2]);
        const Habits& l = Porte(m, a[0]);
        r[0] = std::any_of(l.begin(), l.end(), [h](const L::Piece& p) { return p.item == h; });
    });
}

}  // namespace garderobe
