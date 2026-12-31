// SPDX-License-Identifier: GPL-3.0-or-later
// 1.17 : l'examen du comparateur lui-meme. Un juge qui dit toujours non ne sert a rien. Des ecrans fabriques a partir de la verite, vieille de 120 ms comme par le
// reseau : un menu parfait doit avoir au moins 99. Puis un seul defaut a la fois, chez un seul PC : le comparateur doit le voir, le nommer, et ne rien dire d'autre.
#pragma once
#include "hnh_online_partie_vie_tests.hpp"

namespace partie1170 {

struct Examen {
    static constexpr std::uint32_t kRetard = 120;
    static constexpr int kChez = 2;  // le PC dont l'ecran est abime
    Soir1170 p{7, false};
    std::array<Monde, kPcs> ecran;
    std::array<std::array<quatre::Ref, HNH_JOUEURS>, kPcs> pantin{};
    std::array<std::array<quatre::Ref, HNH_VEHICULES + 1>, kPcs> voiture{};
    int casse = -1, fantome = -1;  // fantome : ce joueur est parti, et les autres le montrent encore
    bool perdre = false;

    static const compare::Pose& Alors(const std::deque<compare::Pose>& l, std::uint32_t quand) {
        for (auto i = l.rbegin(); i != l.rend(); ++i) if (static_cast<std::int32_t>(quand - i->quand) >= 0) return *i;
        return l.front();
    }
    static void Mettre(Etre& e, const compare::Pose& a) { e.pos = a.pos, e.cap = a.cap, e.tangage = a.tangage, e.roulis = a.roulis; }

    void Peindre(int k) {
        const auto z = static_cast<std::size_t>(k);
        auto& s = p.s;
        auto& cmp = p.cmp;
        Monde& w = ecran[z];
        const std::uint32_t alors = s.cable.ms - kRetard;
        const bool faux = k == kChez && casse >= 0;
        w.etres.clear(), w.ferme.clear(), w.ms = s.P(k).monde.ms;
        pantin[z] = {}, voiture[z] = {};
        w.etres[Monde::moi] = s.Joueur(k);
        const std::uint32_t mien = cmp.Numero(k);
        w.Moi().dans = 0;
        for (std::uint32_t num = 1; num <= HNH_VEHICULES; ++num) {
            const auto& a = cmp.autos[num];
            if (a.proprio < 0 || a.chemin.empty()) continue;
            Etre e;
            e.voiture = true, e.modele = a.modele;
            Mettre(e, a.proprio == k ? a.chemin.back() : Alors(a.chemin, alors));
            if (faux && casse == compare::kPlat) e.pos.x += 6;
            if (faux && casse == compare::kHaut) e.pos.z += 1.2f;
            if (faux && casse == compare::kSens) e.cap += 1.2f;
            const std::uint64_t id = 700000 + num;
            w.etres[id] = e, voiture[z][num] = w.De(id);
            if (num == mien) w.Moi().dans = id;
            if (faux && casse == compare::kDouble && a.proprio != k) e.pos.x += 1.5f, w.etres[710000 + num] = e;
        }
        for (int j = 0; j < p.joueurs; ++j) {
            const auto y = static_cast<std::size_t>(j);
            if (j == k || cmp.corps[y].empty() || !s.P(j).partie.Dedans()) continue;
            const Etre& vrai = s.Joueur(j);
            Etre c = vrai;
            Mettre(c, Alors(cmp.corps[y], alors));
            const std::uint32_t num = cmp.Numero(j);
            c.dans = num ? voiture[z][num].lo : 0;
            if (vrai.dans && !num) c.dans = 720000u + static_cast<unsigned>(j), w.etres[c.dans].voiture = true, w.etres[c.dans].visible = false;
            if (num && num != mien) if (const Etre* v = w.Lui(voiture[z][num])) c.pos = v->pos, c.cap = v->cap;
            const std::uint64_t id = 730000u + static_cast<unsigned>(j);
            garderobe::Toutes()[&w].gens[id].l = garderobe::Porte(s.P(j).monde, Monde::moi);
            if (faux) {
                if (casse == compare::kAbsent) continue;
                if (casse == compare::kPlat) c.pos.x += 6;
                if (casse == compare::kHaut) c.pos.z += 1.2f;
                if (casse == compare::kSens) c.cap += 1.6f;
                if (casse == compare::kSiege && vrai.dans) c.siege = 1;
                if (casse == compare::kDebout) c.dans = 0;
                if (casse == compare::kTenue) garderobe::Mettre(garderobe::Toutes()[&w].gens[id].l, {garderobe::kCorpsDUnPassant[0], garderobe::kBase, trainer::hnh::kCorps, 1});
                if (casse == compare::kDouble && !vrai.dans) { Etre d = c; d.pos.y += 2, w.etres[740000u + static_cast<unsigned>(j)] = d; }
                if (casse == compare::kArrete) w.ferme = "l'examen l'a arrete";
            }
            w.etres[id] = c, pantin[z][y] = w.De(id);
        }
        if (fantome >= 0 && fantome != k) { Etre c = s.Joueur(fantome); c.dans = 0, w.etres[750000] = c; }
        const int maitre = static_cast<int>(p.n.reseau.maitre[z]);
        if (maitre == k || maitre >= p.joueurs) return;
        const auto miens = std::exchange(cmp.fabrique, nullptr);
        const auto vraies = cmp.Choses(maitre, s.Joueur(k).pos, 100);
        cmp.fabrique = miens;
        for (const auto& v : vraies) {
            Etre e;
            e.voiture = v.voiture, e.modele = v.modele, e.pos = ve::Moins(v.pos, ve::Fois(v.vit, 0.12f)), e.vit = v.vit;
            w.etres[800000 + v.id] = e;
        }
        if (faux && casse == compare::kTrop)
            for (unsigned i = 0; i < 16; ++i) { Etre e; e.modele = foule::Passant(static_cast<int>(i % 5)), e.pos = ve::Plus(s.Joueur(k).pos, {10 + 2.0f * static_cast<float>(i), 9, 0}), w.etres[900000 + i] = e; }
    }
    double Total(int d) const { double t = 0; for (int k = 0; k < p.joueurs; ++k) t += p.cmp.secondes[static_cast<std::size_t>(k)][static_cast<std::size_t>(d)]; return t; }
    // Un seul defaut, pendant quatre secondes ; puis tout redevient juste.
    void Abimer(int d, std::uint32_t duree, const char* nom) {
        std::array<double, compare::kDefauts> avant{};
        for (int i = 0; i < compare::kDefauts; ++i) avant[static_cast<std::size_t>(i)] = Total(i);
        const std::size_t moments = p.cmp.episodes.size();
        casse = d, p.Passe(duree), casse = -1, p.Passe(1500);
        const bool rue = std::any_of(p.cmp.episodes.begin() + static_cast<std::ptrdiff_t>(moments), p.cmp.episodes.end(), [d](const auto& e) { return e.sorte == d && e.chez == kChez; });
        const double vu = Total(d) - avant[static_cast<std::size_t>(d)];
        CHECK(rue && vu > 0.5);
        for (int i = 0; i < compare::kDefauts; ++i)
            if (const double x = Total(i) - avant[static_cast<std::size_t>(i)]; i != d && x > 0.05) {
                std::printf("  %s : le comparateur dit aussi « %s », %.1f s\n", nom, compare::kNoms[i], x);
                CHECK(!"un seul defaut, et il en dit un autre");
            }
        std::printf("  %-26s %s, %.1f s de defaut sur %.1f s\n", nom, rue ? "vu" : "PAS VU", vu, duree / 1000.0);
    }

    void Passer() {
        auto& s = p.s;
        auto& cmp = p.cmp;
        const float z = quatre::kPlat;
        cmp.fabrique = [this](int k) { return compare::Comparateur::Ecran{&ecran[static_cast<std::size_t>(k)], pantin[static_cast<std::size_t>(k)].data(), voiture[static_cast<std::size_t>(k)].data()}; };
        cmp.livrer = [this](int, int j, int force) { if (!perdre && !p.cmp.intouchable[static_cast<std::size_t>(j)]) p.s.cable.Dans(110, [this, j, force] { p.s.Joueur(j).sante -= force; }); };
        cmp.avantDeRegarder = [this] { for (int k = 0; k < p.joueurs; ++k) Peindre(k); };
        cmp.debut = s.cable.ms;
        p.Entrer(0), p.Passe(500), p.Entrer(1), p.Entrer(2), p.Passe(4500);
        p.Aller(0, {-8, 6, z}, 1.5f), p.Aller(1, {10, 10, z}, 4), p.Aller(2, {-14, -4, z}, 4);
        p.Passe(5000);
        const std::uint64_t a = p.Garee(0, quatre::kVerte, {3, -4, z}, 0);
        p.Prendre(0, a);
        p.Rouler(0, {{{3, 60, z}, 27}, {{3, 160, 22}, 27}, {{3, 260, 22}, 27}, {{3, 366, z}, 9}, {{0, 384, z}, 6}, {{-14, 384, z}, 6}, {{-8, 368, z}, 8}, {{-2, 352, z + 1}, 14}, {{-2, 260, 22}, 27}, {{-2, 160, 22}, 27}, {{-3, 40, z}, 12}, {{-3, 6, z}, 4}});
        p.Passe(31000);  // le demi-tour compris : un menu parfait y est parfait aussi
        cmp.Coup(1, 2, 12, false);
        p.Passe(1500);
        // L'hote agit sur le joueur 3 : c'est fait, cela dure, et un coup ne lui prend plus rien.
        bool tient = true;
        cmp.Action(2, true, s.cable.ms, "l'examen : une action faite");
        cmp.Promettre(2, "l'examen : un effet que son menu a oublie", [&tient] { return tient; });
        cmp.intouchable[2] = true, cmp.Coup(1, 2, 12, false);
        p.Passe(3000);
        std::printf("un menu parfait, sous un reseau de %u ms :\n", kRetard);
        for (int k = 0; k < p.joueurs; ++k) {
            const double note = cmp.notes[static_cast<std::size_t>(k)].Note();
            std::printf("  PC %d  meme monde : %.1f %%\n", k + 1, note);
            CHECK(note >= 99);
        }
        for (const auto& e : cmp.episodes) std::printf("  a tort : %s chez PC %d : %s\n", compare::Heure(e.de).c_str(), e.chez + 1, e.dit.c_str());
        CHECK(cmp.episodes.empty());
        std::printf("un seul defaut a la fois, chez le PC %d :\n", kChez + 1);
        Abimer(compare::kPlat, 4000, "six metres a cote");
        Abimer(compare::kHaut, 4000, "un metre vingt trop haut");
        Abimer(compare::kSens, 4000, "tourne");
        Abimer(compare::kAbsent, 4000, "absent");
        Abimer(compare::kTrop, 4000, "seize passants en trop");
        Abimer(compare::kDouble, 4000, "en double");
        Abimer(compare::kSiege, 4000, "sur un autre siege");
        Abimer(compare::kDebout, 4000, "debout a cote de sa voiture");
        Abimer(compare::kTenue, 8000, "un autre corps");
        perdre = true, cmp.intouchable[2] = false;
        const double avant = Total(compare::kCoup);
        cmp.Coup(1, 2, 12, false), p.Passe(1500);
        std::printf("  %-26s %s\n", "un coup perdu", Total(compare::kCoup) > avant ? "vu" : "PAS VU");
        CHECK(Total(compare::kCoup) > avant);
        const auto perdue = [&](const char* nom, double avant1, double auMoins) {
            const double vu = Total(compare::kAction) - avant1;
            std::printf("  %-26s %s, %.1f s de defaut\n", nom, vu >= auMoins ? "vu" : "PAS VU", vu);
            CHECK(vu >= auMoins);
        };
        double deja = Total(compare::kAction);
        cmp.Action(2, false, s.cable.ms - 1500, "l'examen : une action jamais faite"), perdue("une action jamais faite", deja, 1.4);
        deja = Total(compare::kAction), tient = false, p.Passe(2500), tient = true, p.Passe(300), perdue("un effet oublie", deja, 1.2);
        cmp.intouchable[2] = true;
        deja = Total(compare::kAction), cmp.Coup(1, 2, 12, false), p.Passe(100), s.Joueur(2).sante -= 12, p.Passe(1500), perdue("invincible, et blesse", deja, 0.9);
        cmp.Delier(), cmp.intouchable[2] = false;
        Abimer(compare::kArrete, 2000, "son jeu s'arrete");
        // Un ami quitte la partie : rien a redire. On le voit encore, ou la partie s'arrete chez un invite : c'est un defaut (charte, § 3, regle 8).
        s.Quitter(1), p.Passe(4000);
        const auto compte = [&](const char* nom, double avant1, double maintenant, double auMoins) {
            std::printf("  %-26s %s, %.1f s de defaut\n", nom, maintenant - avant1 >= auMoins ? "vu" : "PAS VU", maintenant - avant1);
            CHECK(maintenant - avant1 >= auMoins);
        };
        const double trop = Total(compare::kTrop), absent = Total(compare::kAbsent);
        p.Passe(2000);
        CHECK(Total(compare::kTrop) == trop && Total(compare::kAbsent) == absent);
        fantome = 1, p.Passe(2000), fantome = -1, compte("un ami parti, encore la", trop, Total(compare::kTrop), 3);
        cmp.tient = 1u << 2, s.Quitter(2), p.Passe(2000), cmp.tient = 0, compte("la partie s'arrete pour lui", absent, Total(compare::kAbsent), 1.2);
        for (const std::string& l : p.pasJoue) std::printf("  LE BANC N'A PAS JOUE LA SCENE, a %s\n", l.c_str());
    }
};
// Les fautes qui arretent le vrai jeu ferment ce PC, avec les mots exacts des autres (partage\poser-sur.md, « voitures », « corps ») ; une faute ordinaire, non.
inline void Fermetures() {
    std::printf("ce qui ferme le jeu d'un PC :\n");
    for (const auto& [mot, arrete] : std::initializer_list<std::pair<const char*, bool>>{
             {"une place d'avant manque : le vrai jeu s'arrete", true},
             {"une voiture est posee a plus de cinq metres avec quelqu'un de simplifie dedans : le vrai jeu s'arrete", true},
             {"une personne est posee pendant un calcul d'animation : le vrai jeu se fige", true},
             {"une voiture occupee est posee a plus de cinq metres d'un coup", false}}) {
        Monde m;
        quatre::Durcir(m, 1);
        for (int i = 0; i < 60; ++i) m.Faute("une faute ordinaire");  // meme apres cent autres fautes
        quatre::Ramasser(m), m.Faute(mot), quatre::Ramasser(m);
        std::printf("  %-104s %s\n", mot, m.ferme.empty() ? "continue" : "s'arrete");
        CHECK(m.ferme.empty() != arrete && m.dur->fautes[mot] == 1);
    }
}
inline void Examiner() {
    const Branche ici;
    Fermetures();
    const auto e = std::make_unique<Examen>();
    e->Passer();
}

}  // namespace partie1170
