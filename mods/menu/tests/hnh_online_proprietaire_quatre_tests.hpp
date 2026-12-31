// HNH, 31 dec. 2026 : une voiture vide reste a son dernier conducteur (charte § 3.1), avec la regle du vrai reseau (services\noyau\src\partage.rs).
// Le menu disait encore « vide, elle est a l'hote » : lachee en marche, elle roulait chez son conducteur et s'arretait chez tous les autres.
#pragma once
namespace quatre {
const Etre* SaCopie(Soiree& s, int k, std::uint32_t n) { return s.P(k).monde.Lui(s.Vue(k).vehicule[n]); }
const ve::Fiche* SaFiche(Soiree& s, int k, std::uint32_t n) { return s.P(k).vehicules.registre.De(n); }
// L'ecart de chaque copie au chemin de la vraie, image apres image. Une copie a quelques images de retard : le chemin des 450 dernieres millisecondes.
struct Suivi {
    Soiree& s;
    int maitre;
    std::uint32_t n;
    std::deque<Trace> chemin{};
    float pire = 0;
    int absente = 0;
    void Pendant(std::uint32_t duree, const std::function<void()>& avant = {}) {
        for (std::uint32_t t = 0; t < duree; t += 20) {
            if (avant) avant();
            s.Passe(20);
            if (const Etre* v = SaCopie(s, maitre, n)) chemin.push_back({s.cable.ms, v->pos});
            while (!chemin.empty() && s.cable.ms - chemin.front().quand > 450) chemin.pop_front();
            for (int k = 0; k < kPcs; ++k) {
                if (k == maitre || !s.P(k).partie.Dedans()) continue;
                const Etre* e = SaCopie(s, k, n);
                if (!e) { ++absente; continue; }
                float d = 1e9f;
                for (const Trace& x : chemin) d = std::min(d, ve::Long(ve::Moins(x.pos, e->pos)));
                pire = std::max(pire, d);
            }
        }
    }
};
bool TousDisent(Soiree& s, std::uint32_t n, int place) {
    bool oui = true;
    for (int k = 0; k < kPcs; ++k) if (s.P(k).partie.Dedans()) {
        const ve::Fiche* f = SaFiche(s, k, n);
        const bool la = f && f->foi == place && f->Conducteur() == ve::kPersonne;
        if (!la) std::printf("  proprietaire : chez le joueur %d, la voiture %u est a %d, conduite par %d\n", k + 1, n, f ? f->foi : -9, f ? f->Conducteur() : -9);
        oui = oui && la;
    }
    return oui;
}
float Ecart(Soiree& s, int maitre, std::uint32_t n) {  // au repos : la pire copie
    const Etre* v = SaCopie(s, maitre, n);
    float d = v ? 0 : 1e9f;
    for (int k = 0; k < kPcs && v; ++k) if (s.P(k).partie.Dedans()) { const Etre* e = SaCopie(s, k, n); d = std::max(d, e ? ve::Long(ve::Moins(e->pos, v->pos)) : 1e9f); }
    return d;
}

// Un invite roule, saute en marche, et sa voiture descend la rue toute seule ; puis il quitte la partie ; puis un autre la prend, la gare, et s'en va si loin
// que son jeu l'oublie.
void VoitureVide() {
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    for (auto& p : s.pc) p->monde.ecran = true;
    CHECK(s.Heberger());
    s.Passe(500);
    for (int k = 1; k < kPcs; ++k) { CHECK(s.Rejoindre(k)); s.Passe(700); }
    for (int k = 0; k < kPcs; ++k) s.Poser(k, {96.0f + 4 * static_cast<float>(k), 84, 30});
    s.Passe(3000);
    Monde& m = s.P(1).monde;
    s.Poser(1, {138, 99, 30});
    s.Passe(500);
    m.Monter(Monde::moi, 11, ve::kVolant);
    s.Passe(1500);
    const std::uint32_t n = s.Vue(1).assis[1];
    CHECK(n != 0);
    if (!n) return;
    s.P(1).roule = 12;
    s.Passe(3000);
    s.P(1).roule = 0;
    Etre& vraie = m.etres[11];
    m.Descendre(Monde::moi);
    Suivi seule{s, 1, n};
    seule.Pendant(4000, [&] { vraie.vit = {-std::sin(vraie.cap) * 6, std::cos(vraie.cap) * 6, 0}, vraie.lanceA = m.ms; });
    const float pente = seule.pire;
    vraie.vit = {};
    s.Passe(1500);
    std::printf("  lachee en marche, 6 m/s pendant 4 s : au pire a %.2f m de la vraie, absente %d fois ; arretee, a %.2f m\n", pente, seule.absente, Ecart(s, 1, n));
    CHECK(pente < 1.0f && !seule.absente);
    CHECK(Ecart(s, 1, n) < 0.35f && TousDisent(s, n, 1));
    CHECK(s.Fautes("lachee en marche"));

    // Il quitte la partie : elle reste ou elle est, et l'hote en repond.
    const V3 la = vraie.pos;
    s.Quitter(1);
    float bouge = 0;
    for (int t = 0; t < 200; ++t) {
        s.Passe(20);
        for (int k : {0, 2, 3}) { const Etre* e = SaCopie(s, k, n); bouge = std::max(bouge, e ? ve::Long(ve::Moins(e->pos, la)) : 1e9f); }
    }
    std::printf("  son conducteur quitte la partie : elle bouge de %.2f m au pire\n", bouge);
    CHECK(bouge < 0.4f && TousDisent(s, n, 0));
    CHECK(s.Fautes("son conducteur est parti"));

    // Un autre la prend, la gare plus loin, puis s'en va si loin que son jeu l'oublie : une voiture n'est jamais a personne.
    s.Poser(3, ve::Plus(la, {-1.6f, 0, 0}));
    s.Passe(600);
    s.P(3).monde.Monter(Monde::moi, s.Vue(3).vehicule[n].lo, ve::kVolant);
    s.Passe(1500);
    CHECK(s.Vue(3).assis[3] == n);
    s.P(3).roule = 6;
    s.Passe(2000);
    s.P(3).roule = 0;
    s.Passe(1200);
    s.P(3).monde.Descendre(Monde::moi);
    s.Passe(1500);
    CHECK(TousDisent(s, n, 3) && Ecart(s, 3, n) < 0.35f);
    const std::uint64_t sienne = s.Vue(3).vehicule[n].lo;
    const V3 garee = s.P(3).monde.etres[sienne].pos;
    s.Poser(3, {1500, 1500, 30});
    s.P(3).monde.etres.erase(sienne);
    s.Passe(4500);
    CHECK(TousDisent(s, n, 0));
    for (int k : {0, 2}) { const Etre* e = SaCopie(s, k, n); CHECK(e && ve::Long(ve::Moins(e->pos, garee)) < 0.5f); }
    CHECK(s.Fautes("il est parti loin"));
}
// Le conducteur descend, son passager reste : personne ne conduit, et le passager n'est jamais pris pour le conducteur.
void PassagerReste() {
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    CHECK(s.Heberger());
    s.Passe(500);
    for (int k = 1; k < kPcs; ++k) { CHECK(s.Rejoindre(k)); s.Passe(700); }
    for (int k = 0; k < kPcs; ++k) s.Poser(k, {128.0f + 3 * static_cast<float>(k), 92, 30});
    s.Passe(3000);
    s.P(1).monde.Monter(Monde::moi, 11, ve::kVolant);
    s.Passe(1500);
    const std::uint32_t n = s.Vue(1).assis[1];
    CHECK(n != 0);
    if (!n) return;
    s.P(2).monde.Monter(Monde::moi, s.Vue(2).vehicule[n].lo, 0);
    s.Passe(1500);
    CHECK(s.Vue(2).assis[2] == n);
    s.P(1).monde.Descendre(Monde::moi);
    s.Passe(1000);
    int conducteurs = 0;
    for (int t = 0; t < 500; ++t) { s.Passe(20); for (int k = 0; k < kPcs; ++k) if (const auto* f = SaFiche(s, k, n)) conducteurs += f->Conducteur() != ve::kPersonne; }
    CHECK(!conducteurs && s.Vue(2).assis[2] == n && TousDisent(s, n, 1));
    CHECK(s.Pareil("le passager est reste") && s.Fautes("le passager est reste"));
}
// Le jeu de l'hote s'arrete (une sauvegarde). Pendant ce temps, un ami qui roule quitte la partie. Quand l'hote revient, la voiture est a lui, et sa copie est
// restee en arriere : elle ne doit pas y ramener celle des autres.
void HoteArrete() {
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    CHECK(s.Heberger());
    s.Passe(500);
    for (int k = 1; k < kPcs; ++k) { CHECK(s.Rejoindre(k)); s.Passe(700); }
    for (int k = 0; k < kPcs; ++k) s.Poser(k, {96.0f + 4 * static_cast<float>(k), 84, 30});
    s.Passe(3000);
    s.Poser(1, {138, 99, 30});
    s.Passe(500);
    s.P(1).monde.Monter(Monde::moi, 11, ve::kVolant);
    s.Passe(1500);
    const std::uint32_t n = s.Vue(1).assis[1];
    CHECK(n != 0);
    if (!n) return;
    s.P(1).roule = 12;
    s.Passe(1500);
    const Etre* chezLui = SaCopie(s, 0, n);
    CHECK(chezLui != nullptr);
    if (!chezLui) return;
    const V3 figee = chezLui->pos;
    const std::uint64_t la = s.Vue(0).vehicule[n].lo;
    s.P(0).muet = true;
    const auto arretee = [&](std::uint32_t duree) {  // un jeu arrete : rien n'y bouge
        for (std::uint32_t t = 0; t < duree; t += 20) { s.Passe(20); if (Etre* e = s.P(0).monde.Lui({la, s.Vue(0).vehicule[n].hi})) e->pos = figee, e->vit = {}; }
    };
    arretee(2200);
    const Etre* vraie = SaCopie(s, 1, n);
    const V3 derniere = vraie ? vraie->pos : figee;
    s.Quitter(1);
    arretee(800);
    CHECK(ve::Long(ve::Moins(derniere, figee)) > 20);
    s.P(0).muet = false;
    float recule = 0;
    for (int t = 0; t < 200; ++t) {
        s.Passe(20);
        for (int k : {2, 3}) if (const Etre* e = SaCopie(s, k, n)) recule = std::max(recule, ve::Long(ve::Moins(e->pos, derniere)));
    }
    const Etre* chezHote = SaCopie(s, 0, n);
    std::printf("  l'hote etait arrete, le conducteur est parti : la voiture recule de %.2f m au pire chez les autres ; chez l'hote, a %.2f m\n", recule, chezHote ? ve::Long(ve::Moins(chezHote->pos, derniere)) : -1.0f);
    CHECK(recule < 3.6f && chezHote && ve::Long(ve::Moins(chezHote->pos, derniere)) < 3.6f);  // la derniere place dite : trois dixiemes de seconde a 12 m/s, trous du script compris
    CHECK(TousDisent(s, n, 0) && s.Fautes("l'hote etait arrete"));
}
void Proprietaire1170() {
    const auto avant = shvi::api();
    const shvi_api jeu = Interface();
    shvi::api() = &jeu;
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", "1");
    VoitureVide();
    PassagerReste();
    HoteArrete();
    shvi::api() = avant;
}
}  // namespace quatre
