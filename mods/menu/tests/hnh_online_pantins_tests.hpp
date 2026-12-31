// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : les autres joueurs (samples/trainer/hnh_online_pantins.hpp), sans le jeu : ce qui decide, rien d'autre. Inclus par hnh_tests.cpp, dont il
// prend CHECK ; il passe avant main, et ses echecs comptent avec les autres.
#pragma once
#include "../samples/trainer/hnh_online_pantins.hpp"

namespace pantins_essais {

namespace P = hnh_online::pantins;
using P::Allure;
using P::Geste;

HnhEtat Etat(float x, float y, float vx = 0, float vy = 0, std::uint32_t plus = 0) {
    HnhEtat e{};
    e.pos[0] = x; e.pos[1] = y; e.pos[2] = 10.0f;
    e.vitesse[0] = vx; e.vitesse[1] = vy;
    e.drapeaux = HNH_VIVANT | plus;
    e.modele = 0x6B13B6B43F959856ull;
    e.sante = 1000;
    return e;
}
P::Vu Ici(float x, float y, float cap = 0, bool mort = false) {
    P::Vu v;
    v.pos[0] = x; v.pos[1] = y; v.pos[2] = 10.0f;
    v.cap = cap;
    v.mort = mort;
    return v;
}
bool Pres(float a, float b, float marge = 0.01f) { return std::fabs(a - b) <= marge; }

void Angles() {
    CHECK(Pres(P::EcartDeCap(10, 350), 20) && Pres(P::EcartDeCap(350, 10), -20) && Pres(P::EcartDeCap(180, 0), 180) && Pres(P::EcartDeCap(720, 0), 0));
    const float ici[3] = {0, 0, 0}, nord[3] = {0, 5, 0}, ouest[3] = {-5, 0, 0}, est[3] = {5, 0, 0};
    CHECK(Pres(P::CapVers(ici, nord), 0) && Pres(P::CapVers(ici, ouest), 90) && Pres(P::CapVers(ici, est), -90));
}
void Allures() {
    CHECK(P::ChoisirAllure(0, 0, Allure::kArret) == Allure::kArret);
    CHECK(P::ChoisirAllure(0, 1.4f, Allure::kArret) == Allure::kMarche);
    CHECK(P::ChoisirAllure(0, 4.0f, Allure::kMarche) == Allure::kCourse);
    CHECK(P::ChoisirAllure(0, 8.0f, Allure::kCourse) == Allure::kSprint);
    CHECK(P::ChoisirAllure(HNH_SPRINTE | HNH_COURT, 1.0f, Allure::kArret) == Allure::kSprint);
    // a la limite, il garde son allure au lieu d'en changer a chaque nouvelle
    CHECK(P::ChoisirAllure(0, 2.5f, Allure::kMarche) == Allure::kMarche && P::ChoisirAllure(0, 2.5f, Allure::kCourse) == Allure::kCourse);
}
void Arrete() {
    P::Memoire m;
    P::Ordre o = P::Decider(Etat(100, 100), Ici(100.1f, 100), m, 1000);
    CHECK(o.geste == Geste::kRester && o.nouveau && !o.replacer && !o.tourner);
    o = P::Decider(Etat(100, 100), Ici(100.1f, 100), m, 1016);
    CHECK(o.geste == Geste::kRester && !o.nouveau);  // une seule fois
    HnhEtat e = Etat(100, 100);
    e.cap = 90;
    o = P::Decider(e, Ici(100, 100, 0), m, 1032);
    CHECK(o.tourner && Pres(o.cap, 90));
    CHECK(!P::Decider(e, Ici(100, 100, 5), m, 1048).tourner);   // il est en train de tourner
    CHECK(!P::Decider(e, Ici(100, 100, 80), m, 2000).tourner);  // assez droit
    // il s'arrete trois metres plus loin : le personnage finit a pied, il n'est pas pose
    o = P::Decider(Etat(103, 100), Ici(100, 100), m, 2016);
    CHECK(o.geste == Geste::kAller && o.allure == Allure::kCourse && o.nouveau && !o.replacer && Pres(o.but[0], 103));
    o = P::Decider(Etat(103, 100), Ici(102, 100), m, 2300);
    CHECK(o.geste == Geste::kAller && o.allure == Allure::kMarche);
}
void Marche() {
    P::Memoire m;
    P::Ordre o = P::Decider(Etat(0, 100, 0, 4, HNH_COURT), Ici(0, 100), m, 0);
    CHECK(o.geste == Geste::kAller && o.allure == Allure::kCourse && o.nouveau && Pres(o.but[1], 100+4*P::kHorizon) && Pres(o.cadence, 1));  // le but est devant lui
    o = P::Decider(Etat(0, 100.1f, 0, 4, HNH_COURT), Ici(0, 100.05f), m, 16);
    CHECK(o.geste == Geste::kAller && !o.nouveau && Pres(o.but[1], 100+4*P::kHorizon));  // la tache n'est pas redonnee a chaque image
    int donnees = 0;
    for (std::uint32_t t = 32; t < 2000; t += 16) {
        const float y = 100 + 0.004f * static_cast<float>(t);
        o = P::Decider(Etat(0, y, 0, 4, HNH_COURT), Ici(0, y - 0.1f), m, t);
        CHECK(o.geste == Geste::kAller && !o.replacer);
        donnees += o.nouveau;
    }
    CHECK(donnees >= 3 && donnees <= 8);  // deux a quatre fois par seconde, pas soixante
    CHECK(P::Decider(Etat(0, 120, 0, 4, HNH_COURT), Ici(0, 118), m, 2016).cadence > 1.1f);   // en retard : plus vite
    CHECK(P::Decider(Etat(0, 120, 0, 4, HNH_COURT), Ici(0, 122), m, 2032).cadence < 0.9f);   // en avance : moins vite
    CHECK(P::Cadence(Etat(0, 120, 0, 4), Ici(0, 80)) <= P::kCadenceHaut && P::Cadence(Etat(0, 80, 0, 4), Ici(0, 120)) >= P::kCadenceBas);
    CHECK(P::Decider(Etat(0, 120, 0, 0.05f, HNH_MARCHE), Ici(0, 120), m, 2048).geste == Geste::kRester);  // contre un mur
}
void RemettreEnPlace() {
    P::Memoire m;
    CHECK(!P::Decider(Etat(0, 104.9f, 0, 4), Ici(0, 100), m, 0).replacer);
    P::Ordre o = P::Decider(Etat(0, 105.1f, 0, 4), Ici(0, 100), m, 16);
    CHECK(!o.replacer); // un seul ecart de plus de cinq metres ne fait plus sauter le personnage
    CHECK(!P::Decider(Etat(0, 104.9f, 0, 4), Ici(0, 100), m, 30).replacer);
    CHECK(!P::Decider(Etat(0, 105.1f, 0, 4), Ici(0, 100), m, 50).replacer);
    for (std::uint32_t t=150;t<50+P::kConfirmer;t+=100)
        CHECK(!P::Decider(Etat(0, 105.1f, 0, 4), Ici(0, 100), m, t).replacer);
    CHECK(!P::Decider(Etat(0, 105.1f, 0, 4), Ici(0, 100), m, 49 + P::kConfirmer).replacer);
    const auto correction = 50 + P::kConfirmer;
    o = P::Decider(Etat(0, 105.1f, 0, 4), Ici(0, 100), m, correction);
    CHECK(o.replacer && o.nouveau && o.geste == Geste::kAller);  // pose, puis il repart aussitot : pas de glissade
    CHECK(!P::Decider(Etat(0, 110, 0, 4), Ici(0, 100), m, correction + 16).replacer);  // le jeu n'a pas encore bouge : pas deux fois de suite
    for (std::uint32_t t=100;t<P::kRemettre;t+=100)
        CHECK(!P::Decider(Etat(0, 110, 0, 4), Ici(0, 100), m, correction+t).replacer);
    CHECK(P::Decider(Etat(0, 110, 0, 4), Ici(0, 100), m, correction + P::kRemettre).replacer);
    HnhEtat haut = Etat(0, 100);
    haut.pos[2] = 40;  // un etage : la hauteur compte
    P::Memoire n;
    CHECK(P::Decider(haut, Ici(0, 100), n, 0).replacer);
}
void ReprendreApresGel() {
    for (std::uint32_t pas:{8u,16u,25u,33u,50u}) {
        P::Memoire m;
        P::Decider(Etat(0,100,0,4,HNH_COURT),Ici(0,100),m,0);
        // La pause du PC ne valide pas à elle seule une correction.
        P::Decider(Etat(0,106,0,4,HNH_COURT),Ici(0,100),m,pas);
        auto o=P::Decider(Etat(0,113,0,4,HNH_COURT),Ici(0,100),m,2000);
        CHECK(o.nouveau && !o.replacer && o.allure==Allure::kSprint && o.cadence>1.f);
        int ordres=0, poses=0;
        for(std::uint32_t t=pas;t<5000;t+=pas) {
            const float s=t/1000.f;
            const float ici=std::min(100+7*s,113+4*s);
            o=P::Decider(Etat(0,113+4*s,0,4,HNH_COURT),Ici(0,ici),m,2000+t);
            poses+=o.replacer;
            ordres+=o.nouveau;
        }
        CHECK(poses==0 && ordres<34);
        o=P::Decider(Etat(0,133,0,-4,HNH_COURT),Ici(0,133),m,7000);
        CHECK(o.but[1]<133 && o.nouveau); // demi-tour
        CHECK(P::Decider(Etat(0,133),Ici(0,133),m,7000+pas).geste==Geste::kRester);
    }
    P::Memoire m;
    P::Decider(Etat(0,100),Ici(0,100),m,10);
    auto o=P::Decider(Etat(0,160),Ici(0,100),m,4000);
    CHECK(!o.replacer); // pic isolé après une pause
    CHECK(!P::Decider(Etat(0,100),Ici(0,100),m,4025).replacer);
    for (auto drapeau:{HNH_ENTRE,HNH_SORT}) {
        auto e=Etat(20,130,0,20,drapeau|HNH_EN_MISSION|HNH_TIRE);
        o=P::Decider(e,Ici(0,100,0,true),m,4500);
        CHECK(o.geste==Geste::kAssis && !o.replacer && !o.viser);
        o=P::Decider(Etat(20,130),Ici(0,100),m,4650);
        CHECK(o.geste==Geste::kAssis && !o.replacer);
        o=P::Decider(Etat(20,130),Ici(0,100),m,4900);
        CHECK(o.geste==Geste::kAller && !o.replacer);
    }
    auto e=Etat(0,110,0,10,HNH_TOMBE);
    e.pos[2]+=20;
    CHECK(!P::Decider(e,Ici(0,100),m,5000).replacer);
}
void Sauts() {
    P::Memoire m;
    P::Decider(Etat(0, 100, 0, 4, HNH_COURT), Ici(0, 100), m, 0);
    P::Ordre o = P::Decider(Etat(0, 100, 0, 4, HNH_COURT | HNH_SAUTE), Ici(0, 100), m, 16);
    CHECK(o.geste == Geste::kSauter && o.nouveau);
    o = P::Decider(Etat(0, 101, 0, 4, HNH_COURT | HNH_SAUTE), Ici(0, 101), m, 200);
    CHECK(o.geste == Geste::kSauter && !o.nouveau);  // un saut, pas dix
    o = P::Decider(Etat(0, 102, 0, 4, HNH_COURT), Ici(0, 102), m, 16 + P::kEnLAir);
    CHECK(o.geste == Geste::kAller && o.nouveau);
    CHECK(P::Decider(Etat(0, 102, 0, 4, HNH_COURT | HNH_SAUTE), Ici(0, 102), m, 1200).geste == Geste::kSauter);  // le suivant
}
void MortEtRetour() {
    P::Memoire m;
    HnhEtat mort = Etat(0, 100);
    mort.drapeaux = 0;
    P::Ordre o = P::Decider(mort, Ici(0, 100), m, 0);
    CHECK(o.geste == Geste::kMourir && o.nouveau);
    CHECK(!P::Decider(mort, Ici(0, 100, 0, true), m, 16).nouveau);
    o = P::Decider(Etat(50, 100), Ici(0, 100, 0, true), m, 5000);
    CHECK(o.geste == Geste::kRevenir && o.nouveau && o.replacer);
    CHECK(!P::Decider(Etat(50, 100), Ici(0, 100, 0, true), m, 5016).nouveau);
    CHECK(P::Decider(Etat(50, 100), Ici(50, 100), m, 6000).geste == Geste::kRester);
}
void VoitureEtVisee() {
    P::Memoire m;
    HnhEtat e = Etat(0, 200, 0, 30);
    e.vehicule = 3;
    P::Ordre o = P::Decider(e, Ici(0, 100), m, 0);
    CHECK(o.geste == Geste::kAssis && o.nouveau && !o.replacer);  // les vehicules le portent : ici, plus rien
    CHECK(!P::Decider(e, Ici(0, 100), m, 16).nouveau);
    // Un écart préexistant ne justifie aucun recalage à la sortie du véhicule.
    P::Memoire avant;
    P::Decider(Etat(0,100),Ici(0,100),avant,50);
    CHECK(!P::Decider(Etat(0,160),Ici(0,100),avant,100).replacer && avant.transfert);
    for(unsigned t=150;t<=550;t+=100) {
        e.siege=t<350 ? 0 : 1;
        const auto assis=P::Decider(e,Ici(0,100),avant,t);
        CHECK(assis.geste==Geste::kAssis && !assis.replacer && !avant.transfert);
    }
    for(unsigned t=650;t<900;t+=100) {
        const auto porte=P::Decider(Etat(0,200),Ici(0,100),avant,t);
        CHECK(porte.geste==Geste::kAssis && !porte.replacer);
    }
    const auto sortie=P::Decider(Etat(0,200),Ici(0,190),avant,910);
    CHECK(sortie.geste==Geste::kAller && !sortie.replacer && !avant.transfert);
    HnhEtat v = Etat(0, 100, 0, 0, HNH_VISE);
    v.vise[1] = 120;
    P::Memoire n;
    o = P::Decider(v, Ici(0, 100, 90), n, 0);
    CHECK(o.geste == Geste::kRester && o.viser && o.nouveau && !o.tourner);
    CHECK(!P::Decider(v, Ici(0, 100), n, 16).nouveau);
    v.vise[0] = 5;
    CHECK(P::Decider(v, Ici(0, 100), n, 400).nouveau);  // le point vise a bouge
    o = P::Decider(Etat(0, 100), Ici(0, 100), n, 800);
    CHECK(!o.viser && o.nouveau);  // il baisse son arme
}
// 1.16 : viser. Un ordre quand il commence, quand il finit, quand sa ligne a vraiment tourne, et jamais plus de trois par seconde.
void Visee1160() {
    struct Compte { int ordres = 0; std::uint32_t dernier = 0, serre = 0xFFFFFFFFu; };
    const auto noter = [](Compte& c, const P::Ordre& o, std::uint32_t t) {
        if (!o.nouveau || !o.viser) return;
        if (c.ordres++) c.serre = std::min(c.serre, t - c.dernier);
        c.dernier = t;
    };
    const auto viser = [](HnhEtat& e, float angle) { e.vise[0] = e.pos[0] - 100 * std::sin(angle), e.vise[1] = e.pos[1] + 100 * std::cos(angle), e.vise[2] = 10; };
    const float voulu[] = {0.0f, 0.04f, 1.5f};  // immobile ; la main qui tremble, sous trois degres ; un quart de tour par seconde
    for (int cas = 0; cas < 3; ++cas) {
        P::Memoire m;
        Compte c;
        for (std::uint32_t t = 0; t < 6000; t += 16) {
            HnhEtat e = Etat(0, 100, 0, 0, HNH_VISE);
            viser(e, cas == 1 ? (t / 16 % 2 ? voulu[1] : 0) : voulu[cas] * static_cast<float>(t) / 1000);
            const auto o = P::Decider(e, Ici(0.2f, 100, cas == 2 ? 0.0f : 90.0f), m, t, true);
            CHECK(o.geste == Geste::kRester && o.viser && !o.tourner && !o.replacer);
            noter(c, o, t);
            if (cas == 2 && t > 400) CHECK(P::Angle(e.pos, e.vise, m.vise) < 0.55f);  // l'ordre garde est le dernier donne
        }
        CHECK(cas == 2 ? c.ordres >= 15 && c.ordres <= 20 && c.serre >= P::kViseMin : c.ordres == 2);  // immobile : le premier, puis un rappel a trois secondes
    }
    for (const std::uint32_t allure : {HNH_MARCHE, HNH_COURT, HNH_SPRINTE}) {  // en marchant : le but est loin devant, son pas ne se reprend pas sans cesse
        P::Memoire m;
        Compte c;
        const float v = allure == HNH_MARCHE ? 1.5f : 4.0f;
        for (std::uint32_t t = 0; t < 6000; t += 16) {
            const float y = 100 + v * static_cast<float>(t) / 1000;
            HnhEtat e = Etat(0, y, 0, v, HNH_VISE | allure);
            e.vise[0] = 40, e.vise[1] = 110, e.vise[2] = 10;  // toujours le meme point, qu'il contourne
            const auto o = P::Decider(e, Ici(0, y - 0.3f), m, t, true);
            CHECK(o.geste == Geste::kAller && o.viser && o.allure == (allure == HNH_MARCHE ? Allure::kMarche : Allure::kCourse));
            CHECK(!o.nouveau || Pres(o.but[1], y + 4, 0.05f));
            noter(c, o, t);
        }
        CHECK(c.ordres >= 3 && c.ordres <= 14 && c.serre >= P::kViseMin);
    }
    {  // en retard : il court d'abord, il vise une fois la. En l'air, dans l'eau : jamais
        P::Memoire m;
        HnhEtat e = Etat(0, 100, 0, 0, HNH_VISE);
        viser(e, 0);
        CHECK(!P::Decider(e, Ici(0, 95), m, 0, true).viser && !P::Decider(e, Ici(0, 97.5f), m, 200, true).viser);
        const auto o = P::Decider(e, Ici(0, 98.5f), m, 400, true);
        CHECK(o.viser && o.nouveau);
        std::uint32_t t = 600;
        for (const std::uint32_t enLAir : {HNH_TOMBE, HNH_NAGE, HNH_SAUTE}) {
            e.drapeaux |= enLAir;
            CHECK(!P::Decider(e, Ici(0, 100), m, t += 200, true).viser);
            e.drapeaux &= ~static_cast<std::uint32_t>(enLAir);
            CHECK(P::Decider(e, Ici(0, 100), m, t += 1200, true).viser);
        }
    }
    {  // il change d'avis a chaque nouvelle : pas un ordre a chaque fois. Puis la fin, nette
        P::Memoire m;
        int bascules = 0;
        bool avant = false;
        std::uint32_t t = 0;
        for (; t < 1000; t += 33) {
            HnhEtat e = Etat(0, 100, 0, 0, t / 33 % 2 ? 0u : std::uint32_t{HNH_VISE});
            viser(e, 0);
            const auto o = P::Decider(e, Ici(0, 100), m, t, true);
            bascules += o.viser != avant, avant = o.viser;
        }
        CHECK(bascules >= 1 && bascules <= 7);
        P::Decider(Etat(0, 100), Ici(0, 100), m, t += 200, true);
        const auto fin = P::Decider(Etat(0, 100), Ici(0, 100), m, t += 16, true);
        CHECK(!fin.viser && !fin.nouveau && fin.geste == Geste::kRester);
    }
    P::Reprises n;  // refaire un corps : la premiere fois tout de suite, puis de moins en moins souvent, et l'ardoise s'efface au calme
    std::uint32_t t = 5, refaits = 0;
    for (; t < 60005; t += 100) if (n.Peut(t)) n.Note(t), ++refaits;
    CHECK(refaits == 6 && n.attente == 16000 && !n.Peut(n.quand + 15999) && n.Peut(n.quand + 16000));
    n.Note(n.quand + 47000);
    CHECK(n.attente == 2000);
}
void Impossible() {
    P::Memoire m;
    P::Decider(Etat(0, 100, 0, 4, HNH_COURT), Ici(0, 100), m, 0);
    HnhEtat e = Etat(0, 100, 0, 4);
    e.pos[0] = std::nanf("");
    P::Ordre o = P::Decider(e, Ici(0, 100), m, 16);
    CHECK(o.geste == Geste::kRien && !o.nouveau && !o.replacer && m.geste == Geste::kAller);
    e = Etat(0, 100);
    e.vitesse[2] = 1e9f;
    CHECK(!P::Sain(e) && !P::Sain(HnhEtat{}) && P::Sain(Etat(1, 1)));
    e = Etat(0, 100, 0, 0, HNH_VISE);
    e.vise[2] = std::nanf("");
    CHECK(!P::Sain(e));
}
// Sans partie en ligne : aucun appel au jeu, qui n'est meme pas la (shvi::api() nul).
void PremierContact() {
    P::Arrivant a;
    auto e=Etat(5,6);
    e.temps_ms=1;
    CHECK(!a.Observer(e,100) && !a.Observer(e,310));
    e.temps_ms=2;
    CHECK(a.Observer(e,340));
    ++e.modele;
    CHECK(!a.Observer(e,380));
    e.temps_ms=3;
    CHECK(!a.Observer(e,1100));
    P::Attente r{};
    CHECK(!P::Confirme(r,{1,2},30));
    CHECK(!P::Confirme(r,{2,3},130));
    CHECK(!P::Confirme(r,{2,3},160));
    CHECK(P::Confirme(r,{2,3},181));
    CHECK(!P::Confirme(r,{},200));
    CHECK(!P::Confirme(r,{2,3},210));
    CHECK(P::ALaPortiere(e).pos[0]==e.pos[0]);
    e.vehicule=1;e.siege=-1;e.cap=0;
    CHECK(P::ALaPortiere(e).pos[0]<e.pos[0]-3.f);
    e.siege=0;
    CHECK(P::ALaPortiere(e).pos[0]>e.pos[0]+3.f);
    e.vitesse[0]=10.f;
    CHECK(P::ALaPortiere(e).pos[1]<e.pos[1]-3.f);
    CHECK(P::APortee(P::V(e.pos),e));
    CHECK(!P::APortee(P::Vec3{},e));
    auto loin=e;loin.pos[1]+=450.f;
    CHECK(!P::APortee(P::V(loin.pos),e));
    hnh_online::Contexte c{};
    c.pantin[1]={3,5};c.assis[1]=7;c.frais[1]=true;
    P::g.corps[1].arrivant=a;
    HnhEvenement ev{};ev.sorte=HNH_EV_ARRIVEE;ev.de=1;
    P::evenement(c,ev);
    CHECK(!c.pantin[1].lo && !c.assis[1] && !c.frais[1] && !P::g.corps[1].arrivant.modele);
}
void MainReplique() {
    P::MainDistante controle{};
    CHECK(!controle.Echeance(7,100) && controle.Echeance(7,160));
    controle.delai=1000;
    CHECK(!controle.Echeance(7,300));
    CHECK(!controle.Echeance(9,301) && controle.Echeance(9,370));
    controle.donne=true; controle.donneA=370; controle.dons=1;
    CHECK(!controle.PeutDonner(3369) && controle.PeutDonner(3370));
    controle.dons=2;
    CHECK(!controle.PeutDonner(4500));
    controle.prises=1; controle.prisA=400;
    CHECK(!controle.PeutEquiper(649) && controle.PeutEquiper(650));
    controle.prises=4;
    CHECK(!controle.PeutEquiper(3399) && controle.PeutEquiper(3400));
    CHECK(P::SacsDistincts(5,6) && !P::SacsDistincts(6,6) && !P::SacsDistincts(0,6) && !P::SacsDistincts(5,-1));
    hnh_online::Contexte c{};
    hnh_online::Api api{};
    c.api=&api;c.ma_place=1;c.presents=3;c.moi={10,20};
    auto& p=P::g.corps[0];p={};
    auto e=Etat(5,6);
    p.phase=P::Phase::kLa;p.annonce=p.modele=e.modele;
    p.ped=c.pantin[0]={30,40};c.frais[0]=true;
    CHECK(P::RepliqueAPied(c,0,p,e));
    CHECK(!P::RepliqueAPied(c,1,p,e));
    for(auto drapeau:{HNH_TIRE,HNH_RECHARGE,HNH_ENTRE,HNH_SORT,HNH_TOMBE,HNH_NAGE,HNH_FRAPPE}) {
        auto bloque=e;bloque.drapeaux|=drapeau;
        CHECK(!P::RepliqueAPied(c,0,p,bloque));
    }
    c.etat[1].drapeaux=HNH_TIRE;
    CHECK(!P::RepliqueAPied(c,0,p,e));
    c.etat[1].drapeaux=0;c.assis[0]=5;
    CHECK(!P::RepliqueAPied(c,0,p,e));
    c.assis[0]=0;c.frais[0]=false;
    CHECK(!P::RepliqueAPied(c,0,p,e));
    c.frais[0]=true;c.moi=p.ped;
    CHECK(!P::RepliqueAPied(c,0,p,e));
    p={};
}
void Eteint() {
    hnh_online::Contexte c;
    P::tour(c);
    P::tout_retirer(c);
    HnhEvenement ev{};
    ev.sorte = HNH_EV_DEPART;
    ev.de = 9;
    P::evenement(c, ev);
    ev.de = 2;
    P::evenement(c, ev);
    CHECK(!c.pantin[2].lo && !P::corps(2).lo && !P::corps(99).lo);
}

const bool passes = [] {
    const int avant = g_checks;
    Angles();
    Allures();
    Arrete();
    Marche();
    RemettreEnPlace();
    ReprendreApresGel();
    {
        P::Memoire m;
        bool depart=false;
        for(std::uint32_t t=0;t<=9000;t+=16) {
            const auto o=P::Decider(Etat(60,100,0,0,HNH_TIRE),Ici(0,100),m,t,true);
            CHECK(!o.replacer && o.geste==Geste::kAller);
            depart|=o.nouveau;
        }
        CHECK(depart && !m.aReplace);
        const auto fin=P::Decider(Etat(60,100),Ici(60,100),m,9020,true);
        CHECK(!fin.replacer && fin.geste==Geste::kRester);
    }
    Sauts();
    MortEtRetour();
    VoitureEtVisee();
    Visee1160();
    Impossible();
    PremierContact();
    MainReplique();
    Eteint();
    std::printf("pantins en ligne : %d verifications\n", g_checks - avant);
    return true;
}();

}  // namespace pantins_essais
