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
};
struct JeuFaux {
    Monde* m = nullptr;
    Ped& De(const Poignee& p) const { return m->peds[p.lo]; }
    std::uint32_t Maintenant() const { return m->ms; }
    bool Existe(const Poignee& p) const { return m->peds.count(p.lo) != 0; }
    bool Mort(const Poignee& p) const { return De(p).sante <= 0; }
    int Sante(const Poignee& p) const { return De(p).sante; }
    int Maximum(const Poignee& p) const { return De(p).maximum; }
    Point Place(const Poignee& p) const { return De(p).ou; }
    bool PeutEtreBlesse(const Poignee&) const { return true; }
    void Blesser(const Poignee& p, int reste, const Poignee& par) const { ++m->blessures; De(p).sante = reste, De(p).par = par.lo; }
    bool BlessePar(const Poignee& lui, const Poignee& moi) const { return De(lui).par == moi.lo; }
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
    void MontrerTir(const Poignee&, std::uint32_t, const Point&, const Point&) const { ++m->balles; }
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
    const int effets=hnh_online::ModeStable()?0:1;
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
    if (!hnh_online::ModeStable()) return;
    for (unsigned source:{0u,1u}) {
        g_fil.clear();
        Pc a(source), b(1-source);
        a.Tour();b.Tour();g_fil.clear();
        a.Moi().tire=true;
        a.Tour();
        CHECK(Combien(Livrer(b),HNH_EV_TIR)==0 && b.monde.balles==0 && b.monde.blessures==0);
        a.Frapper(40);
        a.Tour(100);
        const auto emis=Livrer(b);
        CHECK(Combien(emis,HNH_EV_DEGATS)==1 && Combien(emis,HNH_EV_TIR)==0);
        CHECK(a.monde.lecturesArme==0 && a.monde.lecturesCamera==0);
        CHECK(b.Moi().sante==160 && b.monde.blessures==1 && b.monde.balles==0);
        for (auto e:emis) if (e.sorte==HNH_EV_DEGATS) {
            CHECK((e.a>>32)==static_cast<std::uint64_t>(R::Genre::kTir) && e.vers==b.c.ma_place);
            b.moteur.Evenement(b.c,e);
            CHECK(b.monde.blessures==1 && b.moteur.DernierRefus()==R::Refus::kDouble);
            e.sorte=HNH_EV_TIR;e.numero=0x11;e.vers=R::kTous;e.pos[1]=100;
            b.moteur.Evenement(b.c,e); // un pair plus ancien émet encore l'effet
            CHECK(b.monde.lecturesArme==0 && b.monde.lecturesCamera==0 && b.monde.balles==0 && b.monde.blessures==1);
        }
        // La réplique disparue à l'impact ne doit pas être touchée une seconde fois.
        a.monde.remplace=true;
        a.Frapper(2000);a.Tour(100);
        CHECK(!a.monde.reprises && !a.monde.lecturesTir && a.Lui().sante==0);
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
    for (unsigned source:{0u,1u}) {
        const auto autre=1-source;
        g_fil.clear();
        Pc a(source), b(autre);
        a.Tour();b.Tour();g_fil.clear();
        const int reserves=a.monde.reservations;
        a.c.assis[source]=a.c.assis[autre]=b.c.assis[source]=b.c.assis[autre]=4;
        a.Moi().tire=true;
        a.Frapper(2000); // choc violent au même instant que le tir
        a.Tour();
        CHECK(a.Lui().sante==0 && !a.monde.reprises && a.monde.reservations==reserves);
        CHECK(!Combien(Livrer(b),HNH_EV_DEGATS) && b.Moi().sante==200);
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
        a.Tour();b.Tour();g_fil.clear();
        a.Frapper(40);a.Tour();
        CHECK(Combien(Livrer(b),HNH_EV_DEGATS)==1 && b.Moi().sante==160);
        CHECK(!a.monde.reprises && a.monde.reservations==reserves+1 && !b.monde.balles);
        // Une voiture contre une cible à pied, après la transition.
        a.c.assis[autre]=b.c.assis[autre]=0;
        a.Tour(400);b.Tour(400);g_fil.clear();
        a.Frapper(30);a.Tour();
        CHECK(Combien(Livrer(b),HNH_EV_DEGATS)==1 && b.Moi().sante==130);
        CHECK(!a.monde.lecturesCamera && !a.monde.lecturesArme && !b.monde.balles);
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
        for(auto drapeau:{HNH_ENTRE,HNH_SORT,HNH_EN_MISSION,HNH_PAUSE}) {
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
    }
    g_fil.clear();
}
const bool g_faits = [] { Regles(); Coups(); Melee1157(); Mort(); LaCase(); LeMonde(); LaPaix(); TirsStables(); VoituresStables(); return true; }();

}  // namespace combat_essais
