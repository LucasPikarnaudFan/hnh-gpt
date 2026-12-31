// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : les coups, la mort et le temps partages (samples/trainer/hnh_online_combat.hpp), sans le jeu ni le reseau. Inclus par
// hnh_tests.cpp juste avant `main`, dont il prend CHECK ; il s'execute tout seul au demarrage.
#pragma once
#define HNH_ONLINE_COMBAT_SANS_JEU 1
#include "../samples/trainer/hnh_online_combat.hpp"

#include <limits>
#include <map>
#include <vector>

namespace combat_essais {

namespace K = hnh_online::combat;
namespace R = hnh_online::combat::regles;
using hnh_online::Contexte;
using K::Poignee;
using K::Point;

// Un petit monde : des personnages avec une sante, une horloge, un ciel. Chaque PC a le sien.
struct Ped { int sante = 200, maximum = 200; Point ou; std::uint32_t arme = 0x11; bool tire = false; std::uint64_t par = 0; };
struct Monde {
    std::uint32_t ms = 1000, temps = 0xCF3A0F21u, pose = 0, rendu = 0;
    std::map<std::uint64_t, Ped> peds;
    int orientations=0, lecturesTir=0, lecturesArme=0, lecturesCamera=0, blessures=0, reservations=0, reprises=0;
    bool remplace=false;
    int heure = 12 * 3600, balles = 0, poses = 0, auPlus = 100000;
    // 1.16 : les tirs montres et les sursauts. `protege` : ce jeu sait reserver une replique aux coups du joueur de ce PC.
    int sursauts = 0, questions = 0;
    int chutes = 0;                                 // 1.17 : combien de fois mon propre personnage a ete couche
    signed char roues = 0;                          // et ce que le jeu repond a « une voiture l'a-t-elle touche ? »
    int bras = 0, gestes = 0, gauches = 0;  // les demandes de bras, les gestes (une demande apres un silence), et ceux de la main gauche
    std::uint32_t brasA = 0;
    bool saitTendre = true, brasGauche = false;
    std::uint64_t brasDe = 0;
    Point brasVers;
    bool protege = true;
    Point balleDe, balleVers, sursautOu;
    std::uint64_t balleSauf = 0, sursautDe = 0;
};
struct JeuFaux {
    Monde* m = nullptr;
    Ped& De(const Poignee& p) const { return m->peds[p.lo]; }
    std::uint32_t Maintenant() const { return m->ms; }
    bool Existe(const Poignee& p) const { return m->peds.count(p.lo) != 0; }
    bool Mort(const Poignee& p) const { return De(p).sante <= 0; }
    int Sante(const Poignee& p) const { return De(p).sante; }
    int Maximum(const Poignee& p) const { return De(p).maximum; }
    int Vraie(const Poignee& p) const { return De(p).maximum; }
    bool Protege() const { return m->protege; }
    bool Canon(std::uint32_t arme) const { return arme == 0x33; }
    signed char ParVoiture(const Poignee&) const { return m->roues; }
    void Tomber(const Poignee& p, int duree) const { CHECK(p.lo == 1 && duree > 0 && duree <= 2000); ++m->chutes; }
    bool Bouche(const Poignee&, Point*, Poignee*) const { return false; }
    void Sursaut(const Poignee& p, const Point& ou) const { ++m->sursauts, m->sursautDe = p.lo, m->sursautOu = ou; }
    bool Bras(const Poignee& p, const Point& cible, bool gauche) const {
        ++m->bras;
        if (!m->saitTendre) return false;
        CHECK(p.lo != 1 && De(p).sante > 0);
        if (!m->brasA || m->ms - m->brasA > 40 || gauche != m->brasGauche || p.lo != m->brasDe) ++m->gestes, m->gauches += gauche;
        m->brasA = m->ms, m->brasDe = p.lo, m->brasVers = cible, m->brasGauche = gauche;
        return true;
    }
    Point Place(const Poignee& p) const { return De(p).ou; }
    bool PeutEtreBlesse(const Poignee&) const { return true; }
    void Blesser(const Poignee& p, int reste, const Poignee& par) const { ++m->blessures; De(p).sante = reste, De(p).par = par.lo; }
    bool BlessePar(const Poignee& lui, const Poignee& moi) const { ++m->questions; return De(lui).par == moi.lo; }
    void Oublier(const Poignee& p) const { De(p).par = 0; }
    void Relever(const Poignee& p) const {
        ++m->reprises;
        if (m->remplace) m->peds.erase(p.lo);
        else if (De(p).sante <= 0) De(p).sante = 1;
    }
    void Preparer(const Poignee& p, int plein) const { ++m->reservations; De(p).maximum = De(p).sante = std::min(plein, m->auPlus); }
    void Face(const Poignee& p,const Point&) const { CHECK(p.lo==2); ++m->orientations; }
    bool Tire(const Poignee& p) const { ++m->lecturesTir; return De(p).tire; }
    std::uint32_t Arme(const Poignee& p) const { ++m->lecturesArme;return De(p).arme; }
    Point Vise() const { ++m->lecturesCamera;return {0, 100, 0}; }
    bool MontrerTir(std::uint32_t, const Point& de, const Point& vers, const Poignee& sauf) const {
        ++m->balles, m->balleDe = de, m->balleVers = vers, m->balleSauf = sauf.lo;
        return true;
    }
    std::uint32_t Temps() const { return m->temps; }
    void PoserTemps(std::uint32_t t, float) const { m->pose = t, m->temps = t; }
    void RendreTemps() const { ++m->rendu; }
    int Heure() const { return m->heure; }
    void PoserHeure(int s) const { m->heure = s, ++m->poses; }
};

std::vector<HnhEvenement> g_fil;  // le reseau : tout ce qui part, dans l'ordre
bool g_plein = false;             // le noyau n'en prend plus pour l'instant
std::int32_t EnvoyerFaux(const HnhEvenement* e) {
    if (g_plein) return -4;
    g_fil.push_back(*e);
    return 0;
}

// Deux PC : la place 0 (l'hote) et la place 1. Chacun a son personnage (1) et celui de l'autre (2).
struct Pc {
    Monde monde;
    K::Moteur<JeuFaux> moteur;
    Contexte c;
    hnh_online::Api api;
    explicit Pc(std::uint32_t place) {
        api.envoyer_evenement = &EnvoyerFaux;
        c.api = &api, c.ma_place = place, c.presents = 3;
        c.moi = {1, 7}, c.pantin[1 - place] = {2, 7};
        monde.peds[1] = {}, monde.peds[2] = {};
        monde.peds[2].ou = {0, 2, 0};
        c.frais[1 - place] = true, c.etat[1 - place].drapeaux = HNH_VIVANT;
        moteur.jeu.m = &monde;
    }
    Ped& Moi() { return monde.peds[1]; }
    Ped& Lui() { return monde.peds[2]; }
    void Tour(std::uint32_t ms = 16) {
        monde.ms += ms;
        c.temps_ms=monde.ms;
        auto& e=c.etat[c.ma_place];
        e.drapeaux=Moi().tire ? (e.drapeaux|HNH_TIRE) : (e.drapeaux&~static_cast<std::uint32_t>(HNH_TIRE));
        e.arme=Moi().arme;  // comme lire_moi
        moteur.Tour(c);
    }
    void Frapper(int perte) { Lui().sante -= perte, Lui().par = 1; }
};
std::vector<HnhEvenement> Livrer(Pc& a) {  // tout ce qui est parti arrive chez `a`
    const auto fil = g_fil;
    g_fil.clear();
    for (const auto& e : fil) a.moteur.Evenement(a.c, e);
    return fil;
}
int Combien(const std::vector<HnhEvenement>& l, std::uint32_t sorte) { int n = 0; for (const auto& e : l) n += e.sorte == sorte; return n; }

void Regles() {
    using R::Genre;
    using R::Refus;
    CHECK(R::Perte(2000, 1980, 200, Genre::kCoup) == 100.0f && R::Perte(2000, 0, 200, Genre::kTir) == R::kPlafondTir && R::Perte(2000, 0, 200, Genre::kCoup) == R::kPlafondCoup);
    CHECK(R::Perte(2000, 2000, 200, Genre::kTir) == 0.0f && R::Perte(100, 200, 200, Genre::kTir) == 0.0f && R::Perte(100, 50, 0, Genre::kTir) == 0.0f);
    CHECK(R::Reste(200, 200, 100.0f) == 180 && R::Reste(200, 200, 0.1f) == 199 && R::Reste(10, 200, 450.0f) == 0 && R::Reste(0, 200, 100.0f) == 0);
    CHECK(R::Reste(150, 200, std::numeric_limits<float>::quiet_NaN()) == 150 && R::Reste(150, 200, -5.0f) == 150);

    float f = 0;
    const R::Moi moi{true, true, 5000, 0, {0, 0, 0}};
    const auto recu = [](std::uint32_t suite, Genre g, float force, Point de) { R::Recu r; r.suite = suite, r.genre = g, r.force = force, r.de = de; return r; };
    R::Envoyeur e;
    CHECK(R::Juger(e, recu(1, Genre::kCoup, 80, {0, 2, 0}), moi, nullptr, &f) == Refus::kAucun && f == 80.0f);
    CHECK(R::Juger(e, recu(1, Genre::kCoup, 80, {0, 2, 0}), moi, nullptr, &f) == Refus::kDouble && f == 0.0f);  // deux fois le meme
    CHECK(R::Juger(e, recu(2, Genre::kCoup, 9999, {0, 2, 0}), moi, nullptr, &f) == Refus::kAucun && f == R::kPlafondCoup);
    CHECK(R::Juger(e, recu(1, Genre::kTir, 80, {0, 2, 0}), moi, nullptr, &f) == Refus::kDouble);  // un ancien
    CHECK(R::Juger(e, recu(3, Genre::kCoup, 80, {0, 30, 0}), moi, nullptr, &f) == Refus::kLoin);  // un poing a trente metres
    CHECK(R::Juger(e, recu(4, Genre::kTir, 80, {0, 30, 0}), moi, nullptr, &f) == Refus::kAucun);
    {   // 1.17 : ils courent, et le poing arrive un trajet plus tard. La ou sa copie est ici, elle, n'a pas ce retard-la
        R::Envoyeur autre;
        const Point pres{0, 9, 0}, loin{0, 16, 0};
        CHECK(R::Juger(autre, recu(1, Genre::kCoup, 80, {0, 9, 0}), moi, &pres, &f) == Refus::kAucun);
        CHECK(R::Juger(autre, recu(2, Genre::kCoup, 80, {0, 9, 0}), moi, &loin, &f) == Refus::kLoin && R::Juger(autre, recu(3, Genre::kCoup, 80, {0, 13, 0}), moi, &pres, &f) == Refus::kLoin);
    }
    CHECK(R::Juger(e, recu(5, Genre::kTir, 80, {0, 900, 0}), moi, nullptr, &f) == Refus::kLoin);
    const Point ailleurs{0, 3000, 0};
    CHECK(R::Juger(e, recu(6, Genre::kTir, 80, {0, 30, 0}), moi, &ailleurs, &f) == Refus::kLoin);  // il se dit pres, je le vois ailleurs
    const float non = std::numeric_limits<float>::quiet_NaN(), sansFin = std::numeric_limits<float>::infinity();
    CHECK(R::Juger(e, recu(7, Genre::kTir, non, {}), moi, nullptr, &f) == Refus::kMalFait && R::Juger(e, recu(7, Genre::kTir, sansFin, {}), moi, nullptr, &f) == Refus::kMalFait);
    CHECK(R::Juger(e, recu(7, Genre::kTir, 80, {non, 0, 0}), moi, nullptr, &f) == Refus::kMalFait && R::Juger(e, recu(7, Genre::kTir, -80, {}), moi, nullptr, &f) == Refus::kMalFait);
    CHECK(R::Juger(e, recu(0, Genre::kTir, 80, {}), moi, nullptr, &f) == Refus::kMalFait && R::Juger(e, recu(7, static_cast<Genre>(9), 80, {}), moi, nullptr, &f) == Refus::kMalFait);
    R::Moi autre = moi;
    autre.vivant = false;
    CHECK(R::Juger(e, recu(8, Genre::kTir, 80, {}), autre, nullptr, &f) == Refus::kMort && f == 0.0f);
    autre = moi, autre.permis = false;
    CHECK(R::Juger(e, recu(9, Genre::kTir, 80, {}), autre, nullptr, &f) == Refus::kInterdit);
    autre = moi, autre.revenu = 4000;
    CHECK(R::Juger(e, recu(10, Genre::kTir, 80, {}), autre, nullptr, &f) == Refus::kRepit);
    CHECK(R::Juger(e, recu(9, Genre::kTir, 80, {}), moi, nullptr, &f) == Refus::kDouble);  // refuse une fois, il ne repasse pas ensuite

    {   // 1.17 : sa numerotation a recommence. Un vieux numero est un double pendant cinq secondes, puis le debut d'une nouvelle suite
        R::Envoyeur neuf;
        R::Moi la = moi;
        CHECK(R::Juger(neuf, recu(500, Genre::kTir, 80, {}), la, nullptr, &f) == Refus::kAucun);
        la.maintenant += R::kMemoireMs - 1;
        CHECK(R::Juger(neuf, recu(1, Genre::kTir, 80, {}), la, nullptr, &f) == Refus::kDouble && R::Juger(neuf, recu(500, Genre::kTir, 80, {}), la, nullptr, &f) == Refus::kDouble);
        la.maintenant += 1;
        CHECK(R::Juger(neuf, recu(1, Genre::kTir, 80, {}), la, nullptr, &f) == Refus::kAucun);
        CHECK(R::Juger(neuf, recu(1, Genre::kTir, 80, {}), la, nullptr, &f) == Refus::kDouble && R::Juger(neuf, recu(2, Genre::kTir, 80, {}), la, nullptr, &f) == Refus::kAucun);
    }

    R::Envoyeur vite;  // une rafale impossible : la seconde ne prend jamais plus que son plafond
    float total = 0;
    int passes = 0;
    for (std::uint32_t k = 1; k <= 200; ++k)
        if (R::Juger(vite, recu(k, Genre::kTir, 450, {0, 5, 0}), moi, nullptr, &f) == Refus::kAucun) total += f, ++passes;
    CHECK(total == R::kPlafondFenetre && passes == 3);
    R::Envoyeur petits;
    for (std::uint32_t k = passes = 1; k <= 200; ++k) passes += R::Juger(petits, recu(k, Genre::kTir, 1, {0, 5, 0}), moi, nullptr, &f) == Refus::kAucun;
    CHECK(passes == 1 + R::kParFenetre);
    autre = moi, autre.maintenant = 6100;  // la seconde d'apres, il peut de nouveau
    CHECK(R::Juger(vite, recu(201, Genre::kTir, 80, {0, 5, 0}), autre, nullptr, &f) == Refus::kAucun);

    CHECK(R::Ecart(100, 160) == 60 && R::Ecart(160, 100) == -60 && R::Ecart(86390, 10) == 20 && R::Ecart(10, 86390) == -20);
    CHECK(R::Suivre(1000, 1030) == 1000 && R::Suivre(1000, 1500) == 1020 && R::Suivre(1500, 1000) == 1480 && R::Suivre(1000, 40000) == 40000 && R::Suivre(86395, 400) == 15);
    CHECK(R::Avance(86390, 5) == 15 && R::Avance(100, 90) == 0 && R::Avance(100, 5000) == 0);
}

// 1.17 : d'ou vient ce que sa copie a perdu par moi. Dans l'ordre : je tire, je frappe, une arme a feu en main, je suis en voiture, il l'est, une
// voiture l'a touche, la distance.
void DOu() {
    using R::Source;
    const auto dou = [](bool tire, bool frappe, bool canon, bool monte, bool assis, bool roues, float d) { return R::DOu({tire, frappe, canon, monte, assis, roues, d}); };
    CHECK(dou(false, true, false, false, false, false, 1) == Source::kCoup && dou(false, false, false, false, false, false, 1) == Source::kCoup);
    CHECK(dou(true, true, true, false, false, false, 1) == Source::kCoup);    // un coup de crosse
    CHECK(dou(true, false, true, false, false, false, 1) == Source::kTir);
    CHECK(dou(false, false, true, false, false, false, 1) == Source::kTir);   // l'image du tir est tombee dans un trou
    CHECK(dou(false, false, false, false, false, false, 30) == Source::kTir);
    for (const bool canon : {false, true})
        for (const bool tire : {false, true})
            for (const float d : {2.0f, 30.0f}) {
                const bool balle = tire || canon || d > R::kPorteeCoup;  // de loin, une balle ou une explosion : jamais un poing, ni un pare-chocs
                CHECK(dou(tire, false, canon, true, false, true, d) == Source::kVoiture);                       // je le renverse, meme en tirant
                CHECK((dou(tire, false, canon, true, true, true, d) == Source::kTir) == tire);                  // nos voitures se cognent
                CHECK((dou(tire, false, canon, true, false, false, d) == Source::kTir) == balle);               // de ma voiture
                CHECK((dou(tire, false, canon, true, true, false, d) == Source::kTir) == balle);                // d'une voiture a l'autre
                CHECK((dou(tire, false, canon, false, true, false, d) == Source::kTir) == balle);               // a pied, sur sa voiture
                CHECK((R::DOu({tire, false, canon, true, false, false, d, true}) == Source::kTir) == (tire || d > R::kPorteeCoup));  // le jeu ne dit rien : pres, il faut avoir vu le tir
            }
}

// 1.17 : je le renverse avec ma voiture. Son PC compte ce choc ; mon jeu l'a pris aussi a sa copie, et cela ne part pas une deuxieme fois.
void Renverse() {
    if (!hnh_online::ModeStable()) return;
    for (const signed char roues : {1, 0, -1})
        for (const float d : {3.0f, 9.0f})
        for (const bool tire : {false, true}) {
            g_fil.clear();
            Pc a(0), b(1);
            a.c.assis[0] = 7;
            a.Tour(), b.Tour(), g_fil.clear();
            a.Lui().ou = {0, d, 0}, a.monde.roues = roues;
            a.Moi().tire = tire, a.Frapper(60), a.Tour(), a.Tour();
            const signed char dit = K::Montre(2) ? roues : -1;  // plus bas, le jeu n'est pas interroge
            const bool balle = dit <= 0 && (tire || d > R::kPorteeCoup);  // tout pres, sans tir vu : mon pare-chocs. De loin : une balle, comme en 1.16.1
            CHECK(Combien(Livrer(b), HNH_EV_DEGATS) == (balle ? 1 : 0) && b.Moi().sante == (balle ? 140 : 200) && a.Lui().sante == 2000);
        }
    g_fil.clear();
}

// 1.17 : un chargement remet tout a zero ici, mais pas la memoire des autres : mes numeros continuent.
void ApresUnChargement() {
    g_fil.clear();
    Pc a(0), b(1);
    a.Tour(), b.Tour(), Livrer(b);
    for (int k = 0; k < 3; ++k) a.Frapper(5), a.Tour(), Livrer(b);
    CHECK(b.Moi().sante == 185);
    a.moteur.ToutRetirer(a.c), a.Tour(), Livrer(b);
    a.Frapper(5), a.Tour(), Livrer(b);
    CHECK(b.Moi().sante == 180 && b.moteur.DernierRefus() == R::Refus::kAucun);
    b.Moi().sante = 0, b.Tour(), b.moteur.ToutRetirer(b.c), b.Moi().sante = 200, b.Tour(), g_fil.clear();  // mort, puis le chargement : le repit d'apres reste
    a.Frapper(5), a.Tour(), Livrer(b);
    CHECK(b.Moi().sante == 200 && b.moteur.DernierRefus() == R::Refus::kRepit);
    g_fil.clear();
}

// 1.17 : il tombe, ou ses nouvelles tardent : le coup de poing compte. La reponse de celui qui est en voiture ou a la portiere ne change pas.
void ATerre() {
    if (!hnh_online::ModeStable()) return;
    g_fil.clear();
    Pc a(0), b(1);
    a.Tour(), b.Tour(), g_fil.clear();
    a.c.etat[1].drapeaux = b.c.etat[1].drapeaux = HNH_VIVANT | HNH_TOMBE;
    a.Frapper(10), a.Tour(), Livrer(b);
    CHECK(b.Moi().sante == 190);
    a.c.etat[1].drapeaux = b.c.etat[1].drapeaux = HNH_VIVANT;
    a.c.etat[1].temps_ms = a.monde.ms - 700, b.c.etat[0].temps_ms = b.monde.ms - 700;
    a.Frapper(10), a.Tour(), Livrer(b);
    CHECK(b.Moi().sante == 180);
    b.c.frais[0] = false, b.monde.peds.erase(2);  // sa copie est en train d'etre refaite ici
    a.Frapper(10), a.Tour(), Livrer(b);
    CHECK(b.Moi().sante == 170);
    g_fil.clear();
}

// 1.17, HNH_COMBAT_CHUTE=1 seulement : roue de coups, je tombe une fois ; jamais en voiture, en l'air, en mission, ni deux fois de suite.
void Chutes() {
    if (!hnh_online::ModeStable()) return;
    for (const bool allume : {false, true}) {
        _putenv_s("HNH_COMBAT_CHUTE", allume ? "1" : "");
        g_fil.clear();
        Pc a(0), b(1);
        a.Tour(), b.Tour(), g_fil.clear();
        const auto roue = [&](int coups) { for (int k = 0; k < coups; ++k) a.Frapper(8), a.Tour(250), b.Tour(250), Livrer(b), b.Moi().sante = 200; };
        roue(8);
        CHECK(!b.monde.chutes);        // huit coups : 320 sur 1000
        roue(2);
        CHECK(b.monde.chutes == (allume ? 1 : 0));
        roue(12);
        CHECK(b.monde.chutes == (allume ? 1 : 0));  // pas deux fois en huit secondes
        b.Tour(9000), a.Tour(9000);
        for (const std::uint32_t d : {HNH_TOMBE, HNH_SAUTE, HNH_PAUSE}) b.c.etat[1].drapeaux = HNH_VIVANT | d, roue(12);
        CHECK(b.monde.chutes == (allume ? 1 : 0));
        b.c.etat[1].drapeaux = HNH_VIVANT, roue(12);
        CHECK(b.monde.chutes == (allume ? 2 : 0));
    }
    _putenv_s("HNH_COMBAT_CHUTE", "");
    g_fil.clear();
}

void Coups() {
    g_fil.clear();
    Pc hote(0), ami(1);
    hote.Tour(), ami.Tour();
    Livrer(ami);
    CHECK(hote.Lui().sante == 2000 && ami.Lui().sante == 2000);  // la reserve : une balle ne tue pas le pantin ici

    hote.Frapper(20);  // un coup de poing : 20 points sur 200
    hote.Tour();
    CHECK(hote.Lui().sante == 2000 && hote.Lui().par == 0);  // rendu aussitot
    auto parti = Livrer(ami);
    CHECK(Combien(parti, HNH_EV_DEGATS) == 1 && Combien(parti, HNH_EV_COUP) == 1 && ami.Moi().sante == 180 && ami.Moi().par == 2);
    for (const auto& e : parti) CHECK(e.sorte != HNH_EV_DEGATS || e.vers == 1);  // a la victime seule : adresse a tous, il ne blesserait personne
    for (int k = 0; k < 5; ++k) hote.Tour();
    CHECK(Combien(Livrer(ami), HNH_EV_DEGATS) == 0 && ami.Moi().sante == 180);  // une seule fois
    for (const auto& e : parti) ami.moteur.Evenement(ami.c, e);
    CHECK(ami.Moi().sante == 180 && ami.moteur.DernierRefus() == R::Refus::kDouble);

    hote.Lui().sante -= 50, hote.Lui().par = 99;  // un passant l'a blesse ici : ce n'est pas moi
    hote.Tour();
    CHECK(hote.Lui().sante == 2000 && Combien(Livrer(ami), HNH_EV_DEGATS) == 0);

    hote.Lui().ou = {0, 40, 0}, ami.Lui().ou = {0, 40, 0};
    hote.Moi().tire = true;
    hote.Frapper(2000);  // une balle dans la tete : le pantin est mort ici, il se releve
    hote.Tour();
    hote.Moi().tire = false;
    if(hnh_online::ModeStable()) {
        CHECK(hote.Lui().sante==0 && !hote.monde.reprises);
        hote.Lui()=Ped{};hote.Tour(); // simulation du remplacement par pantins
    }
    CHECK(hote.Lui().sante == 2000);
    parti = Livrer(ami);
    const int effets=!hnh_online::ModeStable() || K::Montre(2) ? 1 : 0;  // 1.16 : les tirs se montrent de nouveau, sauf aux niveaux 0 et 1
    CHECK(Combien(parti, HNH_EV_TIR) == effets && Combien(parti, HNH_EV_DEGATS) == 1 && Combien(parti, HNH_EV_COUP) == 0);
    CHECK(ami.Moi().sante == 90 && ami.monde.balles == effets);
    ami.Lui().arme = 0x22;
    HnhEvenement tir{};
    tir.sorte=HNH_EV_TIR;tir.de=0;tir.vers=R::kTous;tir.numero=0x11;tir.pos[1]=100;
    ami.moteur.Evenement(ami.c, tir);
    CHECK(ami.monde.balles == effets);

    // le reseau refuse trois coups de suite (trop d'evenements) : rien n'est perdu, et rien ne compte deux fois
    ami.Moi().sante = 200;
    hote.Lui().ou = {0, 2, 0}, ami.Lui().ou = {0, 2, 0};
    hote.Tour(5000), ami.Tour(5000), Livrer(ami);
    g_plein = true;
    for (int k = 0; k < 3; ++k) hote.Frapper(10), hote.Tour();
    CHECK(g_fil.empty() && ami.Moi().sante == 200 && hote.Lui().sante == 2000);
    g_plein = false;
    hote.Tour();
    CHECK(Combien(Livrer(ami), HNH_EV_DEGATS) == 1 && ami.Moi().sante == 170);
    hote.Tour();
    CHECK(Combien(Livrer(ami), HNH_EV_DEGATS) == 0);
    g_plein = true, hote.Frapper(10), hote.Tour(), hote.Tour(3000), g_plein = false, hote.Tour();
    CHECK(Combien(Livrer(ami), HNH_EV_DEGATS) == 0 && ami.Moi().sante == 170);  // trois secondes plus tard, c'est trop tard

    // dans la meme voiture, un choc ne se compte pas : le jeu du passager le compte deja
    hote.c.assis[0] = hote.c.assis[1] = 4;
    hote.Frapper(20), hote.Tour();
    CHECK(Combien(Livrer(ami), HNH_EV_DEGATS) == 0 && hote.Lui().sante == (hnh_online::ModeStable()?1980:2000));
    hote.c.assis[0] = 8, hote.Tour(), hote.Frapper(20), hote.Tour();
    CHECK(Combien(Livrer(ami), HNH_EV_DEGATS) == 0); // pas de poing entre deux voitures
    hote.Moi().tire=true; hote.Frapper(20); hote.Tour();
    CHECK(Combien(Livrer(ami), HNH_EV_DEGATS) == 1); // un tir réel reste distinct

    Pc sec(0), autre(1);  // un jeu qui refuse la reserve : la perte se compte de ce qu'il a garde, pas de ce qu'on voulait
    sec.monde.auPlus = 200;
    sec.Tour(), autre.Tour(), Livrer(autre);
    sec.Frapper(20), sec.Tour(), Livrer(autre);
    CHECK(autre.Moi().sante == 180 && sec.Lui().sante == 200);
}

void Mort() {
    g_fil.clear();
    Pc hote(0), ami(1);
    hote.Tour(), ami.Tour();
    Livrer(ami);
    ami.Moi().sante = 15;
    hote.Frapper(20), hote.Tour();
    Livrer(ami);
    CHECK(ami.Moi().sante == 0);
    ami.Tour(), ami.Tour();
    auto parti = Livrer(hote);
    CHECK(Combien(parti, HNH_EV_MORT) == 1);  // dite une fois, avec celui qui l'a fait
    for (const auto& e : parti) CHECK(e.sorte != HNH_EV_MORT || (e.a == 1 && e.de == 1 && e.vers == R::kTous));
    hote.Frapper(20), hote.Tour();
    Livrer(ami);
    CHECK(ami.Moi().sante == 0 && ami.moteur.DernierRefus() == R::Refus::kMort);
    hote.c.etat[1].drapeaux = 0;  // son drapeau « vivant » est tombe : je ne mesure plus, je ne releve plus
    hote.Lui().sante = 0, hote.Lui().par = 1, hote.Tour();
    CHECK(hote.Lui().sante == 0 && Combien(Livrer(ami), HNH_EV_DEGATS) == 0);
    hote.c.etat[1].drapeaux = HNH_VIVANT;  // il revient : son corps d'avant reste a terre ici, « pantins » lui en fait un neuf
    hote.Tour();
    CHECK(hote.Lui().sante == 0);
    hote.Lui() = Ped{};
    hote.Lui().ou = {0, 2, 0};
    hote.Tour();
    CHECK(hote.Lui().sante == 2000);
    ami.Moi().sante = 200, ami.Tour();  // le jeu l'a remis debout : trois secondes tranquille
    hote.Frapper(20), hote.Tour(), Livrer(ami);
    CHECK(ami.Moi().sante == 200 && ami.moteur.DernierRefus() == R::Refus::kRepit);
    ami.Tour(R::kRepitMs);
    hote.Frapper(20), hote.Tour(), Livrer(ami);
    CHECK(ami.Moi().sante == 180);
}

void LaCase() {
    g_fil.clear();
    Pc hote(0), ami(1);
    hote.Tour(), ami.Tour(), Livrer(ami);
    CHECK(ami.moteur.Permis(1) && hote.moteur.Permis(0));  // allumee au depart
    hote.moteur.blessures = false;
    hote.Tour(300), Livrer(ami);
    CHECK(!ami.moteur.Permis(1));
    ami.moteur.blessures = true;  // la case d'un invite ne compte pas
    CHECK(!ami.moteur.Permis(1));
    hote.Frapper(20), hote.Tour();
    CHECK(Combien(Livrer(ami), HNH_EV_DEGATS) == 0 && ami.Moi().sante == 200 && hote.Lui().sante == 2000);
    HnhEvenement faux{};  // un invite n'est pas l'hote : ni la case, ni l'heure, ni le temps
    faux.sorte = HNH_EV_HEURE, faux.de = 2, faux.vers = R::kTous, faux.numero = 5, faux.b = 3;
    ami.moteur.Evenement(ami.c, faux);
    CHECK(!ami.moteur.Permis(1));
}

void LeMonde() {
    g_fil.clear();
    Pc hote(0), ami(1);
    hote.monde.heure = 20 * 3600, hote.monde.temps = 0x54A69840u;
    ami.monde.heure = 8 * 3600;
    hote.Tour(), Livrer(ami), ami.Tour(300);
    CHECK(ami.monde.temps == 0x54A69840u && ami.monde.heure == 20 * 3600);  // des heures d'ecart : d'un coup
    int messages = 0;
    for (int k = 0; k < 40; ++k) {  // dix secondes : les deux horloges avancent de 7 ou 8 secondes par quart de seconde
        hote.monde.heure += 8, ami.monde.heure += 7;
        hote.Tour(250), messages += static_cast<int>(Livrer(ami).size()), ami.Tour(250);
    }
    CHECK(messages == 2 && std::abs(R::Ecart(ami.monde.heure, hote.monde.heure)) < 80);  // un seul rappel : le temps et l'heure
    ami.monde.heure -= 600;  // dix minutes de retard : par petits pas, jamais plus de vingt secondes de jeu a la fois
    int avant = ami.monde.heure, plusGrand = 0;
    for (int k = 0; k < 60; ++k) {
        hote.monde.heure += 8, ami.monde.heure += 8, avant = ami.monde.heure;
        hote.Tour(250), Livrer(ami), ami.Tour(250);
        plusGrand = std::max(plusGrand, std::abs(ami.monde.heure - avant));
    }
    CHECK(plusGrand > 0 && plusGrand <= 20 && std::abs(R::Ecart(ami.monde.heure, hote.monde.heure)) < 80);
    hote.monde.temps = 0xCF3A0F21u, hote.Tour(300);
    CHECK(Combien(Livrer(ami), HNH_EV_METEO) == 1);  // il change : dit tout de suite
    ami.Tour(300);
    CHECK(ami.monde.temps == 0xCF3A0F21u);
    ami.moteur.ToutRetirer(ami.c);
    CHECK(ami.monde.rendu == 1 && ami.monde.heure >= 8 * 3600 && ami.monde.heure < 9 * 3600);  // la sienne, avancee du temps passe
    CHECK(ami.Lui().sante == 200 && ami.Lui().maximum == 200);
    const int poses = ami.monde.poses;
    ami.moteur.ToutRetirer(ami.c);
    CHECK(ami.monde.poses == poses && ami.monde.rendu == 1);  // deux fois ne change rien
    ami.c.api = nullptr, g_fil.clear(), ami.Tour();
    CHECK(g_fil.empty() && ami.Lui().maximum == 200);  // sans partie en ligne : rien
}

// Le mode passif de l'un ou de l'autre : aucun coup ne part, et aucun n'est accepte, meme d'un PC qui l'ignore. Sans lui, un coup se note.
void LaPaix() {
    for (std::uint32_t passifs : {0u, 1u, 2u}) {
        g_fil.clear();
        Pc moi(0), lui(1);
        moi.Tour(), lui.Tour(), moi.Tour(), lui.Tour();
        g_fil.clear();
        moi.c.passifs = passifs;  // lui ne le sait pas encore
        moi.Frapper(20), moi.Tour(100), moi.Tour(100);
        const auto fil = Livrer(lui);
        CHECK(Combien(fil, HNH_EV_DEGATS) == (passifs ? 0 : 1) && (moi.c.combat_ms != 0) == !passifs && (lui.c.combat_ms != 0) == !passifs && (lui.Moi().sante < 200) == !passifs);
        g_fil.clear();
        lui.monde.ms += 1000, lui.Frapper(20), lui.Tour(100), lui.Tour(100);
        const int avant = moi.Moi().sante;
        CHECK(Combien(Livrer(moi), HNH_EV_DEGATS) == 1 && (moi.Moi().sante < avant) == !passifs);
    }
    g_fil.clear();
}

void TirsStables() {
    // Même test dans les deux sens. Aucun appel de caméra, aucune lecture
    // d'arme, aucun projectile, et un seul changement de santé par événement.
    // 1.16 : au niveau 2 seulement, un tir montré, et toujours un seul changement de santé.
    if (!hnh_online::ModeStable()) return;
    const int vu=K::Montre(2)?1:0;
    for (unsigned source:{0u,1u}) {
        g_fil.clear();
        Pc a(source), b(1-source);
        a.Tour();b.Tour();g_fil.clear();
        const int lectures=a.monde.lecturesTir;
        CHECK(vu || !lectures);
        a.Moi().tire=true;
        a.c.etat[source].drapeaux|=HNH_VISE;a.c.etat[source].vise[1]=100;
        a.Tour();
        CHECK(Combien(Livrer(b),HNH_EV_TIR)==vu && b.monde.balles==vu && b.monde.blessures==0);
        a.Frapper(40);
        a.Tour(100);
        const auto emis=Livrer(b);
        CHECK(Combien(emis,HNH_EV_DEGATS)==1 && Combien(emis,HNH_EV_TIR)==0);
        CHECK(a.monde.lecturesArme==0 && a.monde.lecturesCamera==0);
        CHECK(b.Moi().sante==160 && b.monde.blessures==1 && b.monde.balles==vu);
        for (auto e:emis) if (e.sorte==HNH_EV_DEGATS) {
            CHECK((e.a>>32)==static_cast<std::uint64_t>(R::Genre::kTir) && e.vers==b.c.ma_place);
            b.moteur.Evenement(b.c,e);
            CHECK(b.monde.blessures==1 && b.moteur.DernierRefus()==R::Refus::kDouble);
            e.sorte=HNH_EV_TIR;e.numero=0x11;e.vers=R::kTous;e.pos[1]=100;
            b.moteur.Evenement(b.c,e); // un pair plus ancien émet encore l'effet
            CHECK(b.monde.lecturesArme==vu && b.monde.lecturesCamera==0 && b.monde.balles==vu && b.monde.blessures==1);
        }
        // La réplique disparue à l'impact ne doit pas être touchée une seconde fois.
        a.monde.remplace=true;
        a.Frapper(2000);a.Tour(100);
        CHECK(!a.monde.reprises && a.monde.lecturesTir==lectures && a.Lui().sante==0);
        a.monde.peds.erase(2);
        CHECK(Combien(Livrer(b),HNH_EV_DEGATS)==1);
        CHECK(b.Moi().sante==70 && b.monde.blessures==2);
        // Aucun tir en attente ne doit arriver au prochain occupant de la place.
        a.monde.remplace=false;
        a.Lui()=Ped{};a.Tour();g_fil.clear();
        g_plein=true;a.Frapper(20);a.Tour();g_plein=false;
        HnhEvenement depart{};
        depart.sorte=HNH_EV_DEPART;depart.de=1-source;depart.vers=R::kTous;
        a.moteur.Evenement(a.c,depart);a.Tour();
        CHECK(Combien(Livrer(b),HNH_EV_DEGATS)==0 && b.Moi().sante==70);
        // Une case passée en mode passif avant le nouvel envoi annule le coup.
        g_plein=true;a.Frapper(20);a.Tour();g_plein=false;
        a.c.passifs=1u<<source;a.Tour();
        CHECK(Combien(Livrer(b),HNH_EV_DEGATS)==0);
    }
    g_fil.clear();
}
void VoituresStables() {
    if (!hnh_online::ModeStable())return;
    const bool vu=K::Montre(2);
    for (unsigned source:{0u,1u}) {
        const auto autre=1-source;
        g_fil.clear();
        Pc a(source), b(autre);
        for(std::uint32_t n=1;n<=HNH_VEHICULES;++n) a.c.vehicule[n]=b.c.vehicule[n]={100+n,7};
        a.c.etat[source].drapeaux|=HNH_VISE;a.c.etat[source].vise[1]=100;
        a.Tour();b.Tour();g_fil.clear();
        const int reserves=a.monde.reservations;
        a.c.assis[source]=a.c.assis[autre]=b.c.assis[source]=b.c.assis[autre]=4;
        a.Moi().tire=true;
        a.Frapper(2000); // choc violent au même instant que le tir
        a.Tour();
        CHECK(a.Lui().sante==0 && !a.monde.reprises && a.monde.reservations==reserves);
        CHECK(!Combien(Livrer(b),HNH_EV_DEGATS) && b.Moi().sante==200);
        CHECK(b.monde.balles==(vu?1:0) && b.monde.balleSauf==(vu?104u:0u));  // son tir se voit, a travers notre voiture
        HnhEvenement ancien{};
        ancien.sorte=HNH_EV_DEGATS;ancien.de=source;ancien.vers=autre;
        ancien.a=R::Numero(1,R::Genre::kTir);ancien.force=200;
        b.moteur.Evenement(b.c,ancien);
        CHECK(!b.monde.blessures && b.Moi().sante==200);
        a.c.assis[source]=a.c.assis[autre]=b.c.assis[source]=b.c.assis[autre]=0;
        a.c.etat[autre].drapeaux=HNH_VIVANT|HNH_SORT;
        a.Tour(500);
        a.c.etat[autre].drapeaux=HNH_VIVANT;
        a.Tour(150);
        CHECK(a.Lui().sante==0 && !a.monde.reprises && a.monde.reservations==reserves);
        a.Lui()=Ped{};a.Tour(400);
        CHECK(a.monde.reservations==reserves+1 && !Combien(Livrer(b),HNH_EV_DEGATS));
        // Deux voitures distinctes pendant la mission. Les dégâts normaux
        // restent possibles sans forcer une deuxième balle ni une réanimation.
        a.c.assis[source]=b.c.assis[source]=5;
        a.c.assis[autre]=b.c.assis[autre]=6;
        a.c.etat[autre].drapeaux=HNH_VIVANT|HNH_EN_MISSION;
        a.Tour();b.Tour(200);g_fil.clear();
        a.Frapper(40);a.Tour(200);
        CHECK(Combien(Livrer(b),HNH_EV_DEGATS)==1 && b.Moi().sante==160);
        CHECK(!a.monde.reprises && a.monde.reservations==reserves+1);
        CHECK(vu ? b.monde.balles>1 && b.monde.balleSauf==105 : !b.monde.balles);
        // Une voiture contre une cible à pied, après la transition.
        a.c.assis[autre]=b.c.assis[autre]=0;
        a.Tour(400);b.Tour(400);g_fil.clear();
        a.Frapper(30);a.Tour();
        CHECK(Combien(Livrer(b),HNH_EV_DEGATS)==1 && b.Moi().sante==130);
        CHECK(!a.monde.lecturesCamera && !a.monde.lecturesArme && (vu || !b.monde.balles));
        CHECK(!b.monde.orientations && !a.monde.orientations && !b.monde.lecturesArme);  // assis : ni ordre a pied, ni question sur son arme
    }
    g_fil.clear();
}
void Melee1157() {
    for(unsigned source:{0u,1u}) {
        const auto autre=1-source;
        Pc a(source),b(autre),observateur(0);
        a.Tour();b.Tour();g_fil.clear();
        observateur.c.ma_place=2;observateur.c.presents=7;
        observateur.c.pantin[source]={2,7};observateur.c.pantin[autre]={3,7};
        observateur.c.frais[source]=observateur.c.frais[autre]=true;
        observateur.c.etat[source].drapeaux=observateur.c.etat[autre].drapeaux=HNH_VIVANT;
        observateur.monde.peds[3]=Ped{};
        g_plein=true;a.Frapper(15);a.Tour();
        CHECK(!a.moteur.Impact(a.monde.ms));
        g_plein=false;a.Tour();
        CHECK(a.moteur.Impact(a.monde.ms)==1 && !a.moteur.Impact(a.monde.ms+320));
        auto fil=Livrer(b);
        CHECK(Combien(fil,HNH_EV_COUP)==1 && b.moteur.Impact(b.monde.ms)==2);
        CHECK(b.Moi().sante==185 && b.monde.blessures==1 && b.monde.orientations==1);
        for(auto e:fil) {
            b.moteur.Evenement(b.c,e);
            observateur.moteur.Evenement(observateur.c,e);
            observateur.moteur.Evenement(observateur.c,e);
        }
        CHECK(b.monde.blessures==1 && b.monde.orientations==1);
        CHECK(observateur.monde.orientations==1 && !observateur.monde.blessures);
        b.Tour(400);observateur.Tour(400);g_fil.clear();
        for(auto e:fil) {
            b.moteur.Evenement(b.c,e);
            observateur.moteur.Evenement(observateur.c,e);
        }
        CHECK(!b.moteur.Impact(b.monde.ms) && b.monde.orientations==1 && observateur.monde.orientations==1);
        for(auto drapeau:{HNH_ENTRE,HNH_SORT,HNH_EN_MISSION}) {
            b.c.etat[autre].drapeaux=HNH_VIVANT|drapeau;
            a.Frapper(10);a.Tour();Livrer(b);
            CHECK(b.monde.blessures==1 && b.monde.orientations==1);
        }
        b.c.etat[autre].drapeaux=HNH_VIVANT;
        b.c.assis[source]=1;
        a.Frapper(10);a.Tour();Livrer(b);
        CHECK(b.monde.blessures==1);
        b.c.assis[source]=0;
        a.c.etat[source].drapeaux=HNH_VIVANT|HNH_EN_MISSION;
        a.Frapper(10);a.Tour();CHECK(!Combien(Livrer(b),HNH_EV_COUP));
        CHECK(b.monde.blessures==1);
        // 1.16.1 : le menu Echap n'est plus un abri. Son monde ne s'arrete plus, et le coup compte, comme dans GTA Online. (Jusque-la, cet essai voulait
        // le contraire ; mais une balle, elle, comptait deja.) Celui qui lit sa carte, lui, ne donne pas de coup.
        a.c.etat[source].drapeaux=HNH_VIVANT;
        a.c.etat[autre].drapeaux=b.c.etat[autre].drapeaux=HNH_VIVANT|HNH_PAUSE;
        a.Frapper(10);a.Tour();CHECK(Combien(Livrer(b),HNH_EV_COUP)==1);
        CHECK(b.monde.blessures==2);
        a.c.etat[source].drapeaux=HNH_VIVANT|HNH_PAUSE;
        a.Frapper(10);a.Tour();CHECK(!Combien(Livrer(b),HNH_EV_COUP));
        CHECK(b.monde.blessures==2);
    }
    g_fil.clear();
}
// 1.16 : la ligne d'une balle montree ne passe jamais sur moi. Elle ne change pas quand elle passait deja a cote, garde sa longueur et sa hauteur.
void LignesDeTir() {
    const Point moi{0, 0, 30};
    bool sure = true, pareille = true, utile = true;
    int montrees = 0, tournees = 0, tues = 0;
    for (const float marge : {R::kMargeAPied, R::kMargeMonte})
        for (int a = 0; a < 360; a += 15)
            for (const float r : {0.3f, 0.9f, 1.5f, 3.0f, 8.0f, 40.0f, 79.0f})
                for (int b = 0; b < 360; b += 3)
                    for (const float monte : {-3.0f, 0.0f, 60.0f}) {
                        const float x = static_cast<float>(a) * 0.0174533f, y = static_cast<float>(b) * 0.0174533f;
                        const Point de{std::cos(x) * r, std::sin(x) * r, 30.5f}, la{de.x + std::cos(y) * 100, de.y + std::sin(y) * 100, 30.5f + monte};
                        const auto passe = [&](const Point& v, float* haut) {  // de combien sa ligne, sans fin, passe a cote de moi
                            const float dx = v.x - de.x, dy = v.y - de.y, u = std::max(0.0f, -(de.x * dx + de.y * dy) / (dx * dx + dy * dy));
                            *haut = std::fabs(de.z + (v.z - de.z) * u - moi.z);
                            return std::hypot(de.x + dx * u, de.y + dy * u);
                        };
                        Point vers = la;
                        float haut = 0, hautAvant = 0;
                        const bool montree = R::Ecarter(de, vers, moi, marge);
                        const float loin = passe(vers, &haut), avant = passe(la, &hautAvant);
                        const bool tournee = vers.x != la.x || vers.y != la.y;
                        montrees += montree, tues += !montree, tournees += tournee;
                        if (montree) sure = sure && (loin >= 0.49f || haut > marge + 0.9f);
                        pareille = pareille && vers.z == la.z && std::fabs(std::hypot(vers.x - de.x, vers.y - de.y) - 100) < 0.1f;
                        if (tournee || !montree) utile = utile && avant < marge + 0.05f * r + 0.01f;  // seulement si elle passait vraiment trop pres
                    }
    CHECK(sure && pareille && utile);
    CHECK(montrees > 0 && tournees > 0 && tues > 0);
    Point seule{0, 0, 90};  // tout droit en l'air : pas de cote ou la tourner
    CHECK(R::Ecarter({0, 9, 30}, seule = {0, 9, 90}, moi, 1) && !R::Ecarter({0, 0.2f, 30}, seule = {0, 0.2f, 90}, moi, 1));
}

// 1.16 : une rafale se dit et se montre huit fois par seconde, dix au plus quoi qu'on recoive, sans jamais me viser ni me blesser.
void Rafales() {
    if (!hnh_online::ModeStable()) return;
    const bool vu = K::Montre(2);
    g_fil.clear();
    Pc a(0), b(1);
    a.Lui().ou = b.Lui().ou = {0, 30, 0};
    a.c.etat[0].drapeaux |= HNH_VISE, a.c.etat[0].vise[1] = -100;  // droit sur moi
    a.Tour(), b.Tour(), g_fil.clear();
    a.Moi().tire = true;
    int dits = 0;
    bool sure = true;
    for (int k = 0; k < 125; ++k) {
        a.Tour(16), b.Tour(16), dits += Combien(Livrer(b), HNH_EV_TIR);
        const Point &d = b.monde.balleDe, &v = b.monde.balleVers;
        if (b.monde.balles) sure = sure && std::fabs(d.x * (v.y - d.y) - d.y * (v.x - d.x)) / std::hypot(v.x - d.x, v.y - d.y) > 1.5f;
    }
    CHECK(vu ? dits >= 14 && dits <= 17 && b.monde.balles == dits && sure : !dits && !b.monde.balles);
    CHECK(b.Moi().sante == 200 && !b.monde.blessures && !b.monde.sursauts);
    HnhEvenement tir{};
    tir.sorte = HNH_EV_TIR, tir.de = 0, tir.vers = R::kTous, tir.numero = 0x11, tir.pos[1] = 100;
    b.Tour(500);
    const int avant = b.monde.balles;
    for (int k = 0; k < 250; ++k) b.Tour(4), b.moteur.Evenement(b.c, tir);  // deux cent cinquante messages en une seconde
    CHECK(b.monde.balles - avant <= (vu ? 10 : 0) && (!vu || b.monde.balles - avant >= 8));
    // mort, sans nouvelles, trop loin, ou avec une autre arme en main : rien
    const auto muet = [&](bool attendu) { b.Tour(200); const int n = b.monde.balles; b.moteur.Evenement(b.c, tir); CHECK((b.monde.balles != n) == (vu && attendu)); };
    muet(true);
    b.c.etat[0].drapeaux = 0, muet(false), b.c.etat[0].drapeaux = HNH_VIVANT, muet(true);
    b.c.frais[0] = false, muet(false), b.c.frais[0] = true;
    b.Lui().ou = {0, 81, 0}, muet(false), b.Lui().ou = {0, 79, 0}, muet(true);
    b.Lui().arme = 0x22, muet(false), b.Lui().arme = 0x11;
    tir.pos[0] = std::numeric_limits<float>::quiet_NaN(), muet(false), tir.pos[0] = 0;
    g_fil.clear();
}

// 1.16 : a plus de 80 m, une replique ne recoit plus rien : ni sante, ni question, ni sursaut. Ce qu'elle perd par moi compte quand meme, une fois.
void AuLoin() {
    if (!hnh_online::ModeStable()) return;
    const int neuf = K::Montre(1) ? 1 : 0;
    g_fil.clear();
    Pc a(0), b(1);
    a.Lui().ou = b.Lui().ou = {0, 120, 0};
    a.Tour(), b.Tour(), g_fil.clear();
    CHECK(!a.monde.reservations && a.Lui().sante == 200);
    a.Moi().tire = true;
    a.Frapper(40), a.Tour(50);
    // au niveau 0, rien ne dit de si loin que la perte vient de moi : elle ne compte pas
    CHECK(Combien(Livrer(b), HNH_EV_DEGATS) == neuf && b.Moi().sante == 200 - 40 * neuf && b.monde.blessures == neuf && !a.monde.questions);
    for (int k = 0; k < 20; ++k) a.Tour(50);
    CHECK(Combien(Livrer(b), HNH_EV_DEGATS) == 0 && b.Moi().sante == 200 - 40 * neuf && !b.monde.balles);
    a.monde.protege = false;  // ce jeu ne sait pas dire que c'est moi : dans le doute, rien
    a.Lui().sante -= 40, a.Lui().par = 99, a.Tour(50);
    CHECK(Combien(Livrer(b), HNH_EV_DEGATS) == 0);
    a.monde.protege = true;
    a.Lui().ou = {0, 60, 0};  // il revient : sa reserve est posee, et ce n'est pas une perte
    a.Tour(50), a.Tour(50);
    CHECK(a.Lui().sante == 2000 && Combien(Livrer(b), HNH_EV_DEGATS) == 0);
    a.Lui().ou = {0, 78, 0}, a.Tour(50);  // tant qu'il n'a pas passe les 80 m, il est encore pres
    const int questions = a.monde.questions;
    a.Frapper(20), a.Tour(50);
    CHECK(Combien(Livrer(b), HNH_EV_DEGATS) == 1 && b.Moi().sante == 180 - 40 * neuf && a.monde.questions == questions + 1 && a.Lui().sante == 2000);
    a.Lui().ou = {0, 120, 0}, a.Tour(50);
    const int reserves = a.monde.reservations;
    a.moteur.ToutRetirer(a.c);
    CHECK(a.monde.reservations == reserves);
    g_fil.clear();
}

// 1.16 : celui qui est touche sursaute, chez lui et chez les autres, du cote d'ou c'est venu. Un geste : jamais une sante, jamais une place.
void Sursauts() {
    if (!hnh_online::ModeStable()) return;
    const int neuf = K::Montre(1) ? 1 : 0;
    g_fil.clear();
    Pc a(0), b(1), vu(0);
    vu.c.ma_place = 2, vu.c.presents = 7;
    vu.c.pantin[0] = {2, 7}, vu.c.pantin[1] = {3, 7};
    vu.c.frais[0] = vu.c.frais[1] = true;
    vu.c.etat[0].drapeaux = vu.c.etat[1].drapeaux = HNH_VIVANT;
    vu.c.etat[1].sante = 1000;
    vu.monde.peds[3] = Ped{};
    vu.Moi().ou = {0, -20, 0}, vu.Lui().ou = {3, 0, 0};
    a.Moi().ou = {3, 0, 0};
    a.Tour(), b.Tour(), vu.Tour(), g_fil.clear();
    a.Frapper(20), a.Tour();
    for (const auto& e : Livrer(b)) vu.moteur.Evenement(vu.c, e);
    const auto deLa = [](const Monde& m, std::uint64_t qui) { return m.sursautDe == qui && std::fabs(m.sursautOu.x - 6) < 0.01f && std::fabs(m.sursautOu.y) < 0.01f; };
    CHECK(b.Moi().sante == 180 && b.monde.sursauts == neuf && (!neuf || deLa(b.monde, 1)));
    CHECK(vu.monde.sursauts == neuf && (!neuf || deLa(vu.monde, 3)) && !vu.monde.blessures);
    CHECK(!a.monde.sursauts);  // chez celui qui frappe, le jeu l'a deja montre
    // sa vie baisse, dite par lui : touche par un tir que je n'ai pas recu. Une fois par baisse, pas a chaque nouvelle
    vu.Tour(1000), vu.c.etat[1].sante = 900;
    for (int k = 0; k < 20; ++k) vu.Tour(16);
    CHECK(vu.monde.sursauts == 2 * neuf && (!neuf || (vu.monde.sursautOu.x == 0 && std::fabs(vu.monde.sursautOu.y - 6) < 0.01f)));  // inconnu : de face
    vu.Tour(1000), vu.c.etat[1].sante = 890, vu.Tour(16);  // une ecorchure
    CHECK(vu.monde.sursauts == 2 * neuf);
    vu.c.assis[1] = 4, vu.Tour(1000), vu.c.etat[1].sante = 500, vu.Tour(16);  // assis : rien
    CHECK(vu.monde.sursauts == 2 * neuf);
    vu.c.assis[1] = 0, vu.monde.peds[3].ou = {0, 90, 0}, vu.Tour(1000), vu.c.etat[1].sante = 300, vu.Tour(16);  // trop loin : rien
    CHECK(vu.monde.sursauts == 2 * neuf);
    // moi, touche : pas quand je suis assis, ni quand j'en meurs
    HnhEvenement balle{};
    balle.sorte = HNH_EV_DEGATS, balle.de = 0, balle.vers = 1, balle.force = 100, balle.pos[0] = 3;
    b.Tour(1000), b.c.assis[1] = 4, balle.a = R::Numero(50, R::Genre::kTir), b.moteur.Evenement(b.c, balle);
    CHECK(b.Moi().sante == 160 && b.monde.sursauts == neuf);
    b.c.assis[1] = 0, b.Moi().sante = 10, b.Tour(1000), balle.a = R::Numero(51, R::Genre::kTir), b.moteur.Evenement(b.c, balle);
    CHECK(b.Moi().sante == 0 && b.monde.sursauts == neuf);
    g_fil.clear();
}

// 1.16 : ou va la main. Toujours a portee du bras, devant le corps, du cote de la cible ; et jamais un nombre qui n'en est pas un.
void OuVaLaMain() {
    const auto pres = [](const Point& a, float x, float y, float z) { return std::fabs(a.x - x) < 0.002f && std::fabs(a.y - y) < 0.002f && std::fabs(a.z - z) < 0.002f; };
    CHECK(pres(R::Main({10, 20, 30}, 0, {10, 22, 30}, false), 10.1f, 20.5f, 30.45f) && pres(R::Main({10, 20, 30}, 0, {10, 22, 30}, true), 9.9f, 20.5f, 30.45f));
    CHECK(pres(R::Main({10, 20, 30}, 1.5707964f, {5, 20, 30}, false), 9.5f, 20.1f, 30.45f));  // tourne vers l'ouest, sa droite est au nord
    bool sure = true;
    for (float cap = -9; cap < 9; cap += 0.37f)
        for (float ou = -3.1f; ou < 3.2f; ou += 0.21f)
            for (const bool gauche : {false, true}) {
                const Point m = R::Main({0, 0, 0}, cap, {-std::sin(ou) * 1.5f, std::cos(ou) * 1.5f, 0.2f}, gauche);
                const float devant = -std::sin(cap) * m.x + std::cos(cap) * m.y;
                sure = sure && std::hypot(m.x, m.y) < 0.62f && devant > 0.3f;
            }
    CHECK(sure);
    const float non = std::numeric_limits<float>::quiet_NaN();
    CHECK(!R::Fini(R::Main({0, 0, 0}, non, {0, 2, 0}, false)) && !R::Fini(R::Main({0, 0, non}, 0, {0, 2, 0}, false)));
    CHECK(R::Fini(R::Main({1, 1, 0}, 0, {1, 1, 0}, false)));  // l'un dans l'autre
}

// 1.16, niveau 2 : le coup d'un ami se voit, une fois, chez celui qui est touche et chez les autres. Un geste : ni sante, ni place, ni ordre de plus.
void LeBras() {
    if (!hnh_online::ModeStable()) return;
    const int vu = K::Montre(2) ? 1 : 0;
    g_fil.clear();
    Pc a(0), b(1), temoin(0);
    temoin.c.ma_place = 2, temoin.c.presents = 7;
    temoin.c.pantin[0] = {2, 7}, temoin.c.pantin[1] = {3, 7};
    temoin.c.frais[0] = temoin.c.frais[1] = true;
    temoin.c.etat[0].drapeaux = temoin.c.etat[1].drapeaux = HNH_VIVANT;
    temoin.c.etat[1].sante = 1000;
    temoin.monde.peds[3] = Ped{};
    temoin.Moi().ou = {0, -20, 0}, temoin.Lui().ou = {1.2f, 0, 0};
    a.Tour(), b.Tour(), temoin.Tour(), g_fil.clear();
    const auto tous = [&](std::uint32_t ms) { for (std::uint32_t k = 0; k < ms; k += 16) a.Tour(), b.Tour(), temoin.Tour(); };
    const auto livrer = [&] { for (const auto& e : Livrer(b)) temoin.moteur.Evenement(temoin.c, e); };
    // un coup : huit images de suite au plus, de la main droite, vers celui qui est touche ; puis plus rien
    a.Frapper(5), a.Tour(), livrer(), tous(1000);
    for (const Pc* q : {&b, &temoin}) {
        const Monde& m = q->monde;
        CHECK(m.gestes == vu && !m.gauches && (vu ? m.bras >= 7 && m.bras <= 8 : !m.bras));
        CHECK(!vu || (m.brasDe == 2 && R::Distance(m.brasVers, Point{}) < 0.01f));
    }
    CHECK(!a.monde.bras && b.Moi().sante == 195 && b.monde.blessures == 1 && !temoin.monde.blessures);
    // dix coups en deux secondes : dix gestes, une main puis l'autre ; la vie baisse dix fois, pas une de plus
    const int gestes = b.monde.gestes, demandes = b.monde.bras, gauches = b.monde.gauches;
    for (int k = 0; k < 10; ++k) a.Frapper(5), a.Tour(), livrer(), tous(184);
    tous(500);
    CHECK(b.monde.gestes - gestes == 10 * vu && b.monde.gauches - gauches == 5 * vu && b.monde.bras - demandes <= 10 * 8 * vu);
    CHECK(temoin.monde.gestes == 11 * vu && b.Moi().sante == 145 && b.monde.blessures == 11);
    // vingt a la seconde : jamais plus de six gestes par seconde
    const int avant = b.monde.gestes;
    for (int k = 0; k < 20; ++k) a.Frapper(1), a.Tour(), livrer(), tous(32);
    tous(500);
    CHECK(b.monde.gestes - avant <= 6 * vu && (!vu || b.monde.gestes - avant >= 4));

    // le meme message deux fois, ou un ancien : rien de plus
    HnhEvenement coup{};
    coup.sorte = HNH_EV_COUP, coup.de = 0, coup.vers = R::kTous, coup.a = 1;
    std::uint32_t suite = 1000;
    Monde& m = temoin.monde;
    const auto frapper = [&](int attendu) {  // un coup neuf, vu par le temoin : combien de gestes ?
        temoin.Tour(400);
        const int n = m.gestes;
        coup.b = ++suite, temoin.moteur.Evenement(temoin.c, coup);
        for (int k = 0; k < 30; ++k) temoin.Tour();
        CHECK(m.gestes - n == attendu * vu);
    };
    frapper(1);
    int n = m.bras;
    temoin.moteur.Evenement(temoin.c, coup), --coup.b, temoin.moteur.Evenement(temoin.c, coup), temoin.Tour(), temoin.Tour();
    CHECK(m.bras == n);
    // en visant, en tirant, en rechargeant, en sautant, en tombant, dans l'eau, a la portiere, en pause, assis, mort, sans nouvelles : rien
    auto& lui = temoin.c.etat[0];
    for (const std::uint32_t d : {HNH_VISE, HNH_TIRE, HNH_RECHARGE, HNH_SAUTE, HNH_TOMBE, HNH_NAGE, HNH_ENTRE, HNH_SORT, HNH_PAUSE, HNH_EN_MISSION}) {
        lui.drapeaux = HNH_VIVANT | d, frapper(0);
        lui.drapeaux = HNH_VIVANT, frapper(1);
        // et si cela arrive pendant le geste, plus une demande ; il ne reprend pas ensuite
        temoin.Tour(400), coup.b = ++suite, temoin.moteur.Evenement(temoin.c, coup), temoin.Tour(), temoin.Tour();
        n = m.bras;
        lui.drapeaux = HNH_VIVANT | d, temoin.Tour(), temoin.Tour(), lui.drapeaux = HNH_VIVANT, temoin.Tour(), temoin.Tour();
        CHECK(m.bras == n);
    }
    lui.drapeaux = HNH_VIVANT | HNH_MARCHE, frapper(1);  // en marchant, le corps ne se tourne pas, mais le bras part
    lui.drapeaux = 0, frapper(0), lui.drapeaux = HNH_VIVANT;
    temoin.c.assis[0] = 4, frapper(0), temoin.c.assis[0] = 0, lui.vehicule = 4, frapper(0), lui.vehicule = 0;
    temoin.c.frais[0] = false, frapper(0), temoin.c.frais[0] = true;
    n = m.bras, temoin.Lui().sante = 0, coup.b = ++suite, temoin.moteur.Evenement(temoin.c, coup), temoin.Tour(), temoin.Tour();
    CHECK(m.bras == n);
    temoin.monde.peds[2] = Ped{}, temoin.Lui().ou = {1.2f, 0, 0}, frapper(1);
    // il meurt, il part, ou le jeu le simplifie pendant le geste : plus une demande
    const auto couper = [&](auto&& avantLaSuite, auto&& apres) {
        temoin.Tour(400), coup.b = ++suite, temoin.moteur.Evenement(temoin.c, coup), temoin.Tour();
        n = m.bras;
        avantLaSuite();
        for (int k = 0; k < 5; ++k) temoin.Tour();
        CHECK(m.bras == n);
        apres();
        frapper(1);
    };
    couper([&] { lui.drapeaux = 0; }, [&] { lui.drapeaux = HNH_VIVANT; });
    couper([&] { temoin.c.presents = 6; }, [&] { temoin.c.presents = 7; });
    couper([&] { hnh_online::tables::Essai().simplifie = [](const shvi_entity_ref&) { return true; }; }, [&] { hnh_online::tables::Essai().simplifie = nullptr; });
    couper([&] { m.peds.erase(2); }, [&] { m.peds[2] = Ped{}, m.peds[2].ou = {1.2f, 0, 0}; });
    // une arme en main : toujours la droite
    lui.arme = 0x11;
    const int deLaGauche = m.gauches;
    for (int k = 0; k < 4; ++k) frapper(1);
    CHECK(m.gauches == deLaGauche);
    lui.arme = R::kMainsNues, frapper(1), frapper(1);
    CHECK(m.gauches == deLaGauche + vu);
    // ce jeu n'a pas la fonction : une seule demande par coup, et tout le reste comme avant
    m.saitTendre = false;
    n = m.bras;
    const int tours = m.orientations;
    frapper(0);
    CHECK(m.bras == n + vu && m.orientations == tours + 1);
    m.saitTendre = true;
    // une image de deux secondes juste apres le coup : il se voit quand meme
    temoin.Tour(400), n = m.gestes, coup.b = ++suite, temoin.moteur.Evenement(temoin.c, coup), temoin.Tour(300);
    CHECK(m.gestes == n + vu);
    g_fil.clear();
}

// 1.16 : tirer depuis une voiture, ou sur quelqu'un qui en sort. Au niveau 2 cela compte et se voit ; avant, exactement la 1.15.9.
void Portieres() {
    if (!hnh_online::ModeStable()) return;
    const int vu = K::Montre(2) ? 1 : 0;
    g_fil.clear();
    Pc a(0), b(1);
    for (std::uint32_t n = 1; n <= HNH_VEHICULES; ++n) a.c.vehicule[n] = b.c.vehicule[n] = {100 + n, 7};
    a.c.etat[0].drapeaux |= HNH_VISE, a.c.etat[0].vise[1] = 100;
    a.Tour(), b.Tour(), g_fil.clear();
    a.Moi().tire = true;
    const int reserves = a.monde.reservations;
    a.c.etat[1].drapeaux = HNH_VIVANT | HNH_SORT;  // il descend : ma balle compte, une fois, et rien n'est ecrit a sa replique
    a.Tour(50), a.Frapper(40), a.Tour(50);
    CHECK(Combien(Livrer(b), HNH_EV_DEGATS) == vu && b.Moi().sante == 200 - 40 * vu && a.monde.reservations == reserves);
    a.Tour(50);
    CHECK(Combien(Livrer(b), HNH_EV_DEGATS) == 0);
    a.monde.protege = false, a.Tour(50), a.Lui().sante -= 40, a.Tour(50), a.monde.protege = true;
    CHECK(Combien(Livrer(b), HNH_EV_DEGATS) == 0);  // ce jeu ne sait pas de qui cela vient : rien, comme en 1.15.9
    a.c.etat[1].drapeaux = HNH_VIVANT;
    a.Moi().tire = false, a.Tour(500), a.Tour(500), a.Lui() = Ped{}, a.Lui().ou = {0, 2, 0}, a.Tour(500), g_fil.clear();
    // il a tire, puis il monte : sa balle arrive pendant qu'il ouvre la portiere. Un coup de poing, non
    b.c.etat[0].drapeaux = HNH_VIVANT | HNH_ENTRE;
    HnhEvenement recu{};
    recu.sorte = HNH_EV_DEGATS, recu.de = 0, recu.vers = 1, recu.force = 100;
    const int vie = b.Moi().sante;
    recu.a = R::Numero(900, R::Genre::kCoup), b.moteur.Evenement(b.c, recu);
    CHECK(b.Moi().sante == vie);
    recu.a = R::Numero(901, R::Genre::kTir), b.moteur.Evenement(b.c, recu), b.moteur.Evenement(b.c, recu);
    CHECK(b.Moi().sante == vie - 20 * vu);
    b.c.etat[0].drapeaux = HNH_VIVANT;
    // assis a cote de moi, il tire devant lui : je le vois, a travers notre voiture. En travers de moi : rien
    b.c.assis[0] = b.c.assis[1] = 9, b.Lui().ou = {0.9f, 0, 0};
    HnhEvenement tir{};
    tir.sorte = HNH_EV_TIR, tir.de = 0, tir.vers = R::kTous, tir.numero = 0x77, tir.pos[0] = 0.9f, tir.pos[1] = 100;  // sa replique n'a pas cette arme en main
    b.Tour(300);
    int balles = b.monde.balles;
    b.moteur.Evenement(b.c, tir);
    CHECK(b.monde.balles == balles + vu && (!vu || b.monde.balleSauf == 109));
    b.Tour(300), balles = b.monde.balles, tir.pos[0] = -100, tir.pos[1] = 0, b.moteur.Evenement(b.c, tir);
    CHECK(b.monde.balles == balles);
    recu.a = R::Numero(902, R::Genre::kTir), b.moteur.Evenement(b.c, recu);  // dans la meme voiture, mon jeu compte deja le choc
    CHECK(b.Moi().sante == vie - 20 * vu && !b.monde.orientations && b.monde.sursauts <= 1);
    g_fil.clear();
}
const bool g_faits = [] { Regles(); DOu(); Renverse(); ApresUnChargement(); ATerre(); Chutes(); LignesDeTir(); Rafales(); AuLoin(); Sursauts(); OuVaLaMain(); LeBras(); Portieres(); Coups(); Melee1157(); Mort(); LaCase(); LeMonde(); LaPaix(); TirsStables(); VoituresStables(); return true; }();

}  // namespace combat_essais
