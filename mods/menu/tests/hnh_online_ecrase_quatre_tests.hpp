// HNH en ligne : une voiture arrive, et n'ecrase personne (samples/trainer/hnh_online_vehicules.hpp). Inclus par hnh_online_quatre_tests.hpp, dont il prend
// la soiree imitee. Le 31/12/2026 a 13:54:50, l'ami prend une voiture que l'hote n'a pas. Sa copie nait, elle est lancee avant qu'il y soit assis, elle
// rattrape son retard en passant sur l'hote, a pied, que la vraie voiture n'a jamais touche ; le jeu s'arrete une demi-seconde plus tard. La 1.16.0
// echoue ici.
#pragma once

namespace quatre {

struct Depart {
    int percutes = 0, sansPilote = 0;
    float vraie = 1e9f;  // au plus pres, de la carrosserie de la vraie voiture a celui qui est a pied
    bool assis = false;
};
// L'ami est debout a sa portiere, puis au volant, et il part tout de suite. Quelqu'un est a pied tout pres, vu de la voiture (a droite, devant) : l'hote,
// ou un troisieme joueur, dont l'hote montre la copie.
Depart PartAussitot(float droite, float devant, float allure, float vire, std::uint64_t modele, bool lHote) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s, lHote ? 2 : 3);
    s.P(1).monde.Naitre(40, true, modele, {104, 84, 30});  // l'hote n'a pas cette voiture : une copie nait chez lui
    ++s.P(1).debut;
    const Etre& sienne = s.P(1).monde.etres[40];
    s.Poser(1, Porte(sienne, -1.8f, 0.4f));
    const int qui = lHote ? 0 : 2;
    if (!lHote) s.Poser(0, {80, 60, 30});
    s.Poser(qui, Porte(sienne, droite, devant));
    s.Passe(1500);
    Monde& m = s.P(0).monde;
    m.percutes = m.sansPilote = 0;
    s.P(1).monde.Monter(Monde::moi, 40, ve::kVolant);
    s.P(1).roule = allure, s.P(1).vire = vire;
    const float large = modele == kCamion ? 1.3f : 1.0f, longue = modele == kCamion ? 5.0f : 2.3f;
    Depart r;
    for (int k = 0; k < 6000; ++k) {
        s.Passe(1);
        const V3 d = ve::Moins(s.Joueur(qui).pos, sienne.pos);
        r.vraie = std::min(r.vraie, std::hypot(std::max(0.0f, std::fabs(std::cos(sienne.cap) * d.x + std::sin(sienne.cap) * d.y) - large),
                                               std::max(0.0f, std::fabs(std::cos(sienne.cap) * d.y - std::sin(sienne.cap) * d.x) - longue)));
    }
    const Etre* e = m.Lui(s.Vue(0).pantin[1]);
    r.assis = e && e->dans && e->siege == ve::kVolant;
    r.percutes = m.percutes, r.sansPilote = m.sansPilote;
    CHECK(s.Fautes("il part aussitot"));
    return r;
}
// Le faux jeu lui-meme : une copie lancee sur quelqu'un le percute, sauf si le menu l'en ecarte, a chaque image.
void SeveriteDesChocs() {
    for (const bool ecarte : {false, true}) {
        Monde m;
        g_m = &m;
        m.Naitre(Monde::moi, false, kModeles[0], {0, 6, 0});
        m.Naitre(10, true, kRouge, {});
        m.etres[10].aNous = true, m.etres[10].neeA = 1, m.ms = 1;
        const Ref v = m.De(10), moi = m.De(Monde::moi);
        for (int k = 0; k < 60; ++k) {
            ve::Lancer(v, {0, 10, 0});
            if (ecarte) ve::Jeu("SET_ENTITY_NO_COLLISION_ENTITY", moi.lo, moi.hi, v.lo, v.hi, true);
            m.Avance(20);
        }
        CHECK(ecarte ? !m.percutes : m.percutes > 5);
        CHECK(m.sansPilote > 0 && m.fautes.empty());
        g_m = nullptr;
    }
}
void EcraseAQuatre() {
    SeveriteDesChocs();
    if (!hnh_online::ModeStable()) return;  // le mode du joueur
    struct Cas { float droite, devant, allure, vire; std::uint64_t modele; };
    for (const bool lHote : {true, false})
        for (const Cas& c : {Cas{-3, 4, 8, 0.6f, kVerte}, Cas{-3, 6, 8, 0.6f, kVerte}, Cas{3, 6, 8, -0.6f, kVerte}, Cas{-3, 9, 14, 0.6f, kVerte},
                             Cas{3, -5, 8, 0.6f, kCamion}, Cas{-3, 4, 8, 0.6f, kCamion}}) {
            const Depart d = PartAussitot(c.droite, c.devant, c.allure, c.vire, c.modele, lHote);
            const bool bon = d.assis && d.vraie > 0.1f && !d.percutes && !d.sansPilote;  // la vraie voiture ne touche personne : sa copie non plus
            if (!bon)
                std::printf("  a quatre, il part aussitot a %.0f m/s, %s a %.0f m a droite et %.0f m devant : percute %d images, la vraie voiture passe a %.2f m, sa copie est poussee %d fois sans lui, %s\n",
                            c.allure, lHote ? "l'hote" : "un ami", c.droite, c.devant, d.percutes, d.vraie, d.sansPilote, d.assis ? "il est au volant" : "il n'est pas au volant");
            CHECK(bon);
        }
}

}  // namespace quatre
