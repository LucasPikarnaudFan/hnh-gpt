// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : le compte BuckMe cote noyau (src/games/gta6/hnh_buckme.h), sans le jeu. Inclus par hnh_tests.cpp, dont il prend le jeu imite.
#pragma once

namespace bk = shvi::gta6::buckme;

// Le compte tel qu'il a ete lu le 29 decembre 2026 : trois paliers ouverts, dans l'ordre de la regle, et le quatrieme pas encore achete.
struct FauxCompte {
    struct Palier { std::uint32_t boite, place; std::int64_t max, dedans; bool ouvert; };
    Palier p[4] = {{0x26457C8Eu, 0x006854CFu, 15000, 0, true}, {0x33894998u, 0x81CC2559u, 85000, 11432, true}, {0x00FC0216u, 0x9E5F7B71u, 400000, 400000, true},
                   {0xDB44180Cu, 0x33AFF5CFu, 1'500'000, 0, false}};
    std::int64_t maison = 0, epargne = 0;
    bool sansRegle = false, grand = false, fou = false, faute = false, sansLot = false;
    bk::Entree tas[8];
    std::vector<std::pair<std::uint32_t, std::int64_t>> parts;  // ce qui attend dans le lot : la place, et combien
    std::int64_t Solde() const { std::int64_t n = 0; for (const Palier& x : p) n += x.dedans; return n; }
};
FauxCompte* g_compte = nullptr;
std::uint64_t g_vide[2] = {0xA1, 0xA2};
const int g_fonctionsDuRetrait = 0;

bool Reparti(void* inv, std::uint32_t o, std::int64_t n, bk::Tableau* t, const void* regle, const void* parcours, bool retrait) {
    CHECK(inv == g_jeu && o == objets::kArgent && regle == g_compte && !parcours && g_jeu->verrou == 1 && t->entrees == t->dedans && t->capacite == 4 && n > 0);
    g_jeu->suite += retrait ? 'v' : 'p';
    t->nombre = 0;
    if (g_compte->grand) { t->entrees = g_compte->tas; t->capacite = 8; }
    for (const FauxCompte::Palier& x : g_compte->p) {
        if (!x.ouvert || (retrait && !x.dedans)) continue;
        bk::Entree e;
        e.parent[0] = x.boite;
        e.parent[1] = 1;
        if (x.dedans) { e.objet[0] = x.place; e.objet[1] = 2; }
        e.nombre = std::min(n, retrait ? x.dedans : std::max<std::int64_t>(x.max - x.dedans, 0));  // le jeu liste aussi un palier plein, avec 0
        e.place = x.place;
        n -= e.nombre;
        t->entrees[t->nombre++] = e;
    }
    if (g_compte->fou) t->nombre = 1000;
    return t->nombre != 0;
}
bk::Appels FauxBuckme(FauxCompte& f, objets::Calls& c) {
    g_compte = &f;
    c.poche = [](void* inv, std::uint32_t o, std::uint32_t poche) -> std::int64_t {
        CHECK(inv == g_jeu && o == objets::kArgent && g_jeu->verrou == 1);
        return poche == 0x96F2DE61 ? g_jeu->argent : poche == 0x545AA73A ? g_compte->Solde() : poche == 0xA1768710 ? g_compte->maison : poche == 0x54A4FBDB ? g_compte->epargne : 0;
    };
    bk::Appels a;
    a.regle = [](std::uint32_t q) -> const void* { CHECK(q == 0x545AA73A && g_jeu->verrou == 1); return g_compte->sansRegle ? nullptr : g_compte; };
    a.placer = [](void* i, std::uint32_t o, std::int64_t n, bk::Tableau* t, const void* r, const void* q) { return Reparti(i, o, n, t, r, q, false); };
    a.prelever = [](void* i, std::uint32_t o, std::int64_t n, bk::Tableau* t, const void* r, const void* q) { return Reparti(i, o, n, t, r, q, true); };
    a.lot = [](void* inv, std::uint32_t raison, std::uint8_t d, void* parent) -> void* {
        CHECK(inv == g_jeu && raison == 0xE4DF46D5 && d == 0 && !parent);
        g_jeu->suite += 'l';
        g_compte->parts.clear();
        return g_compte->sansLot ? nullptr : &g_compte->parts;
    };
    a.construire = [](bk::Demande* d, std::uint32_t o, std::int64_t n, const bk::Entree* e, std::uint32_t place, std::uint8_t x, std::uint32_t raison, const std::uint64_t* vide,
                      std::uint64_t y, std::uint8_t z) -> void* {
        CHECK((reinterpret_cast<std::uintptr_t>(d) & 15) == 0 && o == objets::kArgent && n == e->nombre && n > 0 && place == e->place && e->parent[0] && e->parent[1]);
        CHECK(x == 0 && raison == 0xE4DF46D5 && vide[0] == 0xA1 && vide[1] == 0xA2 && y == 0 && z == 1);
        g_jeu->suite += 'c';
        if (g_compte->faute) *reinterpret_cast<volatile int*>(8) = 1;
        std::memset(d->octets, 0xEE, 0x1E8);  // il ecrit 1E8 octets
        std::memcpy(d->octets + 0x18, &n, 8);
        std::memcpy(d->octets + 0x40, &place, 4);
        return d;
    };
    a.joindre = [](void* lot, const bk::Demande* d, std::uint8_t drapeau) {
        std::int64_t n = 0;
        std::uint32_t place = 0;
        std::memcpy(&n, d->octets + 0x18, 8);
        std::memcpy(&place, d->octets + 0x40, 4);
        CHECK(lot == &g_compte->parts && drapeau == 0);
        g_jeu->suite += 'j';
        g_compte->parts.emplace_back(place, n);
    };
    a.joindreRetrait = [](void* lot, const bk::Retrait* d, std::uint8_t drapeau) {
        CHECK(lot == &g_compte->parts && drapeau == 0 && d->table == &g_fonctionsDuRetrait && d->a == 0 && d->b == 0 && d->raison == 0xE4DF46D5 && d->drapeau == 0);
        CHECK(d->objet[1] == 2 && d->nombre > 0 && d->sorte == objets::kArgent);
        g_jeu->suite += 'r';
        g_compte->parts.emplace_back(static_cast<std::uint32_t>(d->objet[0]), -d->nombre);
    };
    a.detruire = [](bk::Demande*) { g_jeu->suite += 'x'; };
    a.envoyer = [](void* inv, std::uint32_t* envoi, void** lot) {
        CHECK(inv == g_jeu && *lot == &g_compte->parts && !g_compte->parts.empty() && *envoi == g_jeu->aucun);
        g_jeu->suite += 'e';
        *envoi = g_jeu->prochain;
        if (g_jeu->prochain == g_jeu->aucun) return;
        for (const auto& [place, n] : g_compte->parts)
            for (FauxCompte::Palier& x : g_compte->p) if (x.place == place) x.dedans += n;
    };
    a.liberer = [](void* m) { CHECK(m == g_compte->tas); g_jeu->suite += 'f'; };
    a.vide = g_vide;
    a.retrait = &g_fonctionsDuRetrait;
    return a;
}
bool BuckmeFaute(const bk::Appels& a, const objets::Calls& c) {
    const objets::PedRef p = Joueur();
    __try {
        bk::Changer(a, c, p, objets::Geste::kAjouter, 5);
        return false;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return true;
    }
}

void TestBuckme() {
    using objets::Geste;
    FauxJeu j;
    FauxCompte f;
    objets::Calls c = FauxObjets(j);
    const bk::Appels a = FauxBuckme(f, c);
    CHECK(a && !bk::Appels{});
    objets::Bilan b;
    auto fait = [&](Geste g, std::int64_t n, std::uint64_t lo = 0x1111) {
        j.suite.clear();
        const std::int32_t rc = bk::Changer(a, c, Joueur(lo), g, n, &b);
        CHECK(j.verrou == 0);
        return rc;
    };
    std::int64_t v[4] = {-9, -9, -9, -9};
    CHECK(bk::Etat(a, c, Joueur(), v, 4) == 3 && v[0] == 411432 && v[1] == 500000 && v[2] == 0 && v[3] == -9 && j.verrou == 0);
    // mille dollars : le premier palier a de la place, une seule demande, dans un seul lot
    CHECK(fait(Geste::kAjouter, 1000) == objets::kFait && j.suite == "(plcjxe)" && b.avant == 411432 && b.demande == 1000 && f.p[0].dedans == 1000 && b.sac == 0xC0000001);
    CHECK(j.argent == 1500);  // la poche n'a pas bouge
    CHECK(bk::Etat(a, c, Joueur(), v, 3) == 3 && v[0] == 412432 && v[2] == 1000);
    CHECK(bk::Etat(a, c, Joueur(), v, 1) == 3 && bk::Etat(a, c, Joueur(), nullptr, 3) == 3);
    // un million avec la limite du jeu : ce qui tient, dans deux paliers ; puis plus rien, et aucun lot n'est cree pour rien
    CHECK(fait(Geste::kAjouter, 1'000'000) == objets::kFait && j.suite == "(plcjxcjxe)" && b.demande == 87568 && f.Solde() == 500000);
    CHECK(fait(Geste::kAjouter, 1) == objets::kPasEnvoye && j.suite == "(p)" && b.demande == 0 && f.Solde() == 500000);
    // reprendre : dans l'ordre des paliers, jamais plus que le solde
    CHECK(fait(Geste::kRetirer, 20000) == objets::kFait && j.suite == "(vlrre)" && b.demande == -20000 && f.p[0].dedans == 0 && f.p[1].dedans == 80000);
    CHECK(fait(Geste::kFixer, 480000) == objets::kDeja && j.suite == "()" && fait(Geste::kFixer, 400000) == objets::kFait && b.demande == -80000 && f.Solde() == 400000);
    CHECK(fait(Geste::kFixer, 410000) == objets::kFait && b.demande == 10000 && f.p[0].dedans == 10000);
    CHECK(fait(Geste::kRetirer, 1'000'000'000) == objets::kFait && b.demande == -410000 && f.Solde() == 0 && fait(Geste::kRetirer, 1) == objets::kRienARetirer && j.suite == "()");
    CHECK(bk::Etat(a, c, Joueur(), v, 3) == 3 && v[0] == 0 && v[1] == 500000);
    // les bornes
    for (const std::int64_t n : {std::int64_t{0}, std::int64_t{-1}, std::int64_t{1'000'000'001}, INT64_MAX, INT64_MIN})
        CHECK(fait(Geste::kAjouter, n) == objets::kHorsBornes && fait(Geste::kRetirer, n) == objets::kHorsBornes && j.suite == "()");
    CHECK(fait(Geste::kFixer, -1) == objets::kHorsBornes && fait(Geste::kFixer, 1'000'000'001) == objets::kHorsBornes);
    // sans limite : le compte entier s'arrete sous 999 999 999, meme avec tous les paliers
    f.p[0].max = bk::kSansLimite;
    CHECK(bk::Etat(a, c, Joueur(), v, 3) == 3 && v[1] == 998'389'999);
    CHECK(fait(Geste::kAjouter, 1'000'000) == objets::kFait && b.demande == 1'000'000 && f.p[0].dedans == 1'000'000);
    f.p[3].ouvert = true;
    CHECK(fait(Geste::kAjouter, 1'000'000'000) == objets::kFait && f.Solde() == 999'889'999 && f.Solde() + shvi::gta6::portefeuille::kSansLimite < 0x7FFFFFFF);
    // tout son argent ensemble : 2 000 000 000 au plus, poche, maison et epargne comptees
    fait(Geste::kRetirer, 1'000'000'000);
    j.argent = 999'999'999;
    f.maison = 300'000'000;
    f.epargne = 200'000'000;
    CHECK(fait(Geste::kAjouter, 999'999'999) == objets::kFait && b.demande == 500'000'001 && j.argent + f.maison + f.epargne + f.Solde() == 2'000'000'000);
    CHECK(fait(Geste::kAjouter, 1) == objets::kHorsBornes && j.suite == "()" && b.demande == 0);
    // la poche suit la meme borne
    auto permis = [&](Geste g, std::int64_t n, std::uint64_t lo = 0x1111) { const std::int64_t r = bk::Permis(a, c, Joueur(lo), g, n); CHECK(j.verrou == 0); return r; };
    CHECK(permis(Geste::kAjouter, 5) == 0 && permis(Geste::kRetirer, 5) == 5 && permis(Geste::kFixer, 1'000'000'000) == 999'999'999 && permis(Geste::kFixer, 7) == 7);
    j.argent = 1500;
    CHECK(permis(Geste::kAjouter, 5) == 5 && permis(Geste::kAjouter, 1'000'000'000) == 999'998'499 && permis(Geste::kAjouter, 5, 0x5555) == 5 && permis(Geste::kAjouter, -3) == -3);
    CHECK(bk::Permis(bk::Appels{}, c, Joueur(), Geste::kAjouter, 2'000'000'000) == 2'000'000'000);
    f = FauxCompte{};
    // le jeu n'envoie rien ; pas de lot ; pas de regle ; plus de quatre endroits : sa memoire lui est rendue une fois ; un nombre fou : rien
    j.prochain = j.aucun;
    CHECK(fait(Geste::kAjouter, 5) == objets::kPasEnvoye && j.suite == "(plcjxe)" && b.demande == 0);
    j.prochain = 42;
    f.sansLot = true;
    CHECK(fait(Geste::kAjouter, 5) == objets::kPasEnvoye && j.suite == "(pl)" && b.demande == 0);
    f.sansLot = false;
    f.grand = true;
    CHECK(fait(Geste::kAjouter, 5) == objets::kFait && j.suite == "(plcjxef)" && fait(Geste::kRetirer, 5) == objets::kFait && j.suite == "(vlref)");
    j.suite.clear();
    CHECK(bk::Etat(a, c, Joueur(), v, 3) == 3 && v[0] == 411432 && j.suite == "(pfvf)");
    f.fou = true;
    CHECK(fait(Geste::kAjouter, 5) == objets::kPasEnvoye && j.suite == "(pf)");
    f.grand = f.fou = false;
    f.sansRegle = true;
    CHECK(fait(Geste::kAjouter, 5) == objets::kPasPret && j.suite == "()" && bk::Etat(a, c, Joueur(), v, 3) == objets::kPasPret);
    f.sansRegle = false;
    // un compte pas encore ouvert : 0 au plus, et rien ne part
    for (auto& x : f.p) x.ouvert = false, x.dedans = 0;
    CHECK(bk::Etat(a, c, Joueur(), v, 3) == 3 && v[0] == 0 && v[1] == 0 && fait(Geste::kAjouter, 5) == objets::kPasEnvoye && j.suite == "(p)");
    f = FauxCompte{};
    // le sac d'une mission, personne, pas de sac, base pas chargee, autre jeu
    for (const std::uint32_t sac : {0xC0000006u, 0xC0000007u, 0xC0000008u}) {
        j.numero = sac;
        for (const Geste g : {Geste::kAjouter, Geste::kRetirer, Geste::kFixer}) CHECK(fait(g, 100) == objets::kSacPrete && j.suite == "()" && b.demande == 0);
        CHECK(bk::Etat(a, c, Joueur(), v, 3) == objets::kSacPrete);
    }
    j.numero = 0xC0000003u;
    CHECK(fait(Geste::kAjouter, 1, 0) == objets::kPasDePersonnage && fait(Geste::kAjouter, 1, 0x5555) == objets::kPasDInventaire && bk::Etat(a, c, Joueur(0), v, 3) == objets::kPasDePersonnage);
    j.laBase = nullptr;
    CHECK(fait(Geste::kAjouter, 1) == objets::kPasPret && bk::Etat(a, c, Joueur(), v, 3) == objets::kPasPret && permis(Geste::kAjouter, 5) == 5);
    j.laBase = j.base;
    CHECK(bk::Changer(bk::Appels{}, c, Joueur(), Geste::kAjouter, 1, &b) == objets::kAutreJeu && bk::Etat(bk::Appels{}, c, Joueur(), v, 3) == objets::kAutreJeu);
    // une faute du jeu en route : le verrou est rendu
    f.faute = true;
    j.suite.clear();
    CHECK(BuckmeFaute(a, c) && j.verrou == 0 && j.suite == "(plc)");
    // la limite : une seule valeur de la table, et seulement elle ; celle de la poche ne bouge pas
    static_assert(bk::kSansLimite == 997'904'999 && bk::kPaliers == 2'110'000 && bk::kPlace != wallet::kPlace);
    FausseBase t;
    t.Place(3, bk::kPlace, 15000);
    wallet::Limite l = bk::LaLimite(a, t.l);
    CHECK(l && wallet::Maximum(l) == 15000 && wallet::Regler(l, false) == objets::kDeja && t.Max(3) == 15000);
    CHECK(wallet::Regler(l, true) == objets::kFait && t.Max(3) == bk::kSansLimite && t.Max(2) == 20000 && t.Max(1) == 85000 && t.Max(0) == -1 && wallet::Regler(l, true) == objets::kDeja);
    CHECK(wallet::Regler(l, false) == objets::kFait && t.Max(3) == 15000 && t.Max(2) == 20000);
    t.Place(3, bk::kPlace, bk::kSansLimite);  // enlevee avant nous dans cette partie : la valeur du jeu revient quand meme
    wallet::Limite m = bk::LaLimite(a, t.l);
    CHECK(wallet::Regler(m, false) == objets::kFait && t.Max(3) == 15000 && !bk::LaLimite(bk::Appels{}, t.l) && !bk::LaLimite(a, wallet::Limite{}));
}

void TestReconnaitreBuckme() {
    const std::size_t taille = 0xABB8000;
    auto* image = static_cast<std::uint8_t*>(VirtualAlloc(nullptr, taille, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE));
    CHECK(image != nullptr);
    if (!image) return;
    const auto base = reinterpret_cast<std::uintptr_t>(image);
    for (const auto& s : objets::kSites) std::memcpy(image + s.rva, s.bytes, s.n);
    std::uint32_t ou = 1;
    const objets::Calls sans = objets::Find(objets::kBuild, base, taille);
    for (const auto& s : bk::kSites) std::memcpy(image + s.rva, s.bytes, s.n);
    CHECK(sans && !sans.poche && !bk::Find(sans, base, taille, &ou));  // sans de quoi compter une poche, rien
    for (const auto& s : objets::kSitesPoches) std::memcpy(image + s.rva, s.bytes, s.n);
    const objets::Calls c = objets::Find(objets::kBuild, base, taille);
    const bk::Appels a = bk::Find(c, base, taille, &ou);
    CHECK(c.poche && a && ou == 0 && !bk::Find(objets::Calls{}, base, taille) && !bk::Find(c, 0, taille));
    CHECK(!bk::Find(c, base, bk::kVide + 15) && bk::Find(c, base, bk::kVide + 16));
    for (const auto& s : bk::kSites)
        for (int k = 0; k < s.n; ++k) {
            image[s.rva + k] ^= 0x40;
            CHECK(!bk::Find(c, base, taille, &ou) && ou == s.rva);
            image[s.rva + k] ^= 0x40;
        }
    image[bk::kPlacer] ^= 0x40;  // un octet different la : BuckMe seul manque, l'argent en poche marche
    CHECK(!bk::Find(c, base, taille) && objets::Find(objets::kBuild, base, taille).poche);
    image[bk::kPlacer] ^= 0x40;
    // les adresses appelees, telles que le code du jeu les porte
    const auto vise = [](std::uint32_t rva, int fin) {
        std::int32_t d = 0;
        for (const auto& s : bk::kSites) if (s.rva == rva) std::memcpy(&d, s.bytes + fin - 4, 4);
        return rva + static_cast<std::uint32_t>(fin) + static_cast<std::uint32_t>(d);
    };
    CHECK(vise(0x2EC4811, 11) == bk::kLot && vise(0x2EC4845, 32) == bk::kPlacer && vise(0x2EC48AD, 9) == bk::kVide && vise(0x2EC48E1, 13) == bk::kConstruire);
    CHECK(vise(0x2EC48E1, 28) == bk::kJoindre && vise(0x2EC48E1, 36) == bk::kDetruire && vise(0x2EC4915, 34) == bk::kEnvoyer && vise(0x2EC4966, 48) == bk::kLiberer);
    CHECK(vise(0x2EC1A26, 39) == bk::kPrelever && vise(0x2EC1D61, 22) == bk::kTableRetrait && vise(0x2EC1DF1, 16) == bk::kJoindreRetrait && vise(0x2EC1CBE, 30) == bk::kEnvoyer);
    CHECK(vise(0x3338D41, 7) == objets::kBase && vise(bk::kJoindreRetrait, 5) == 0x1D82990);
    const auto l = [&](auto p) { return static_cast<std::uint32_t>(reinterpret_cast<std::uintptr_t>(p) - base); };
    CHECK(l(a.regle) == 0x3338D40 && l(a.placer) == 0x8F8C70 && l(a.prelever) == 0x2EC22C0 && l(a.lot) == 0x2EC2410 && l(a.construire) == 0x2EBA520 && l(a.joindre) == 0x15A4F20);
    CHECK(l(a.joindreRetrait) == 0x5B66D00 && l(a.detruire) == 0xBFE920 && l(a.envoyer) == 0xDAABA0 && l(a.liberer) == 0x4D9C130 && l(a.vide) == 0xABB6900 && l(a.retrait) == 0x66E4B30);
    VirtualFree(image, 0, MEM_RELEASE);
}
