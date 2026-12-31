// HNH en ligne, a quatre : les corps des autres quand la soiree tourne mal (relecture de la 1.16.0). Inclus par hnh_online_quatre_tests.hpp, apres
// hnh_online_voitures_quatre_tests.hpp dont il prend la lecture imitee. Chacun de ces scenarios echouait avant son correctif.
#pragma once

namespace quatre {

// Le meme jeu imite, plus severe : il retient a qui la chute a ete coupee, il refuse cet ordre pour un simplifie, et toute marche pour un mort.
struct Severe {
    static inline std::uint64_t* (*avant)() = nullptr;
    static inline std::map<const Monde*, std::set<std::uint64_t>> raides;
    const shvi_api* const garde = shvi::api();
    shvi_api jeu = *garde;
    Severe() {
        raides.clear();
        avant = jeu.native_call;
        jeu.native_call = []() -> std::uint64_t* {
            static const std::uint64_t chute = shvi::sdk::EngineHash("SET_PED_CAN_RAGDOLL"), marche = shvi::sdk::EngineHash("TASK_GO_TO_COORD_ANY_MEANS"),
                                       arret = shvi::sdk::EngineHash("TASK_STAND_STILL");
            if (g_nom != chute && g_nom != marche && g_nom != arret) return avant();
            const Ref r{g_cases[0], g_cases[1]};
            const Etre* e = r.lo == Monde::moi ? nullptr : g_m->Lui(r);
            if (e && g_nom == chute) {
                if (g_simplifieA > 0 && SimplifieIci(r)) g_m->Faute("chute : cette copie est trop loin");
                else if (!(g_cases[2] & 0xFF)) raides[g_m].insert(r.lo);
            } else if (e && e->mort) g_m->Faute("un ordre a un mort");
            return avant();
        };
        shvi::api() = &jeu;
    }
    ~Severe() { shvi::api() = garde; }
};
// Mon propre personnage est lu de travers, ou ce jeu est d'une autre version : le menu ne croit plus la lecture, il ne lui reste que la distance.
void SeTaire() { hnh_online::tables::Essai().ment = [](const Ref&, bool) { return true; }; }
void ToutLeMondeSort(Soiree& s, const char* ou) {
    for (int k = kPcs - 1; k >= 0; --k) s.Quitter(k);
    s.Passe(5000);
    for (int k = 0; k < kPcs; ++k) CHECK(s.Propre(k, ou));
}

// Un ami attend a deux cents metres : sa copie nait la-bas, simplifiee. Je le rejoins en courant. Elle ne doit plus pouvoir tomber quand j'arrive dans
// elle (huit arrets du jeu sur onze chez VI:MP), et l'ordre ne part pas tant qu'elle est loin.
void RejoindreQuiAttend(bool muette) {
    const Lecture lecture(82);
    if (muette) SeTaire();
    const Severe severe;
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Arrivent(s);
    s.Poser(3, {100, 290, 30});
    s.Passe(8000);
    const std::uint64_t la = s.Vue(0).pantin[3].lo;
    const Etre* e = s.P(0).monde.Lui(s.Vue(0).pantin[3]);
    CHECK(e && e->pos.y > 250 && !Severe::raides[&s.P(0).monde].count(la));
    s.Joueur(0).cap = 0;
    s.P(0).marche = 7;
    CHECK(s.Jusque(60000, [&] { return s.Joueur(0).pos.y > 287; }));
    s.P(0).marche = 0;
    CHECK(s.Vue(0).pantin[3].lo == la && Severe::raides[&s.P(0).monde].count(la) == 1u);
    CHECK(s.Fautes("rejoindre qui attend"));
}
// La lecture se tait et un ami court a cent cinquante metres : les corps laisses derriere lui sont rendus au jeu. Effaces de si loin, ils restaient
// pour toujours, et il en naissait un autre toutes les huit secondes.
void CourirAuLoinSansLecture() {
    const Lecture lecture(82);
    SeTaire();
    const Severe severe;
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Arrivent(s);
    s.Poser(3, {100, 240, 30});
    s.Joueur(3).cap = 1.5708f;
    s.P(3).marche = 5;
    s.Passe(40000);
    s.P(3).marche = 0;
    s.Passe(1500);
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.ANous(false) <= 3);
    CHECK(s.Fautes("courir au loin"));
    ToutLeMondeSort(s, "courir au loin");
}
// Sa copie meurt chez moi des qu'elle nait : elle est refaite de moins en moins vite (avant : cent corps par minute), et tout va bien des que cela cesse.
void MourirSansCesse() {
    const Severe severe;
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Arrivent(s);
    std::set<std::uint64_t> corps;
    for (int i = 0; i < 300; ++i) {
        s.Passe(100);
        if (Etre* e = s.P(0).monde.Lui(s.Vue(0).pantin[3])) corps.insert(s.Vue(0).pantin[3].lo), e->mort = true, e->sante = 0;
    }
    CHECK(corps.size() >= 3 && corps.size() <= 12);
    s.Passe(8000);
    CHECK(s.Pareil("mourir sans cesse") && s.Fautes("mourir sans cesse"));
}
// Plus de nouvelles de lui : une voiture bouscule sa copie, qui revient a sa place, puis la tue. L'ordre de s'arreter n'est pas pour un mort.
void MourirSansNouvelles() {
    const Severe severe;
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Arrivent(s);
    const auto copie = [&] { return s.P(0).monde.Lui(s.Vue(0).pantin[3]); };
    s.cable.perte = 100;
    s.Passe(700);
    if (Etre* e = copie()) e->pos.x += 5;
    CHECK(s.Jusque(3000, [&] { return !s.Vue(0).frais[3]; }));
    s.Passe(100);
    Etre* e = copie();
    CHECK(e != nullptr);
    if (e) e->mort = true, e->sante = 0;
    s.Passe(1500);
    s.cable.perte = 2;
    s.Passe(8000);
    CHECK(s.Pareil("mourir sans nouvelles") && s.Fautes("mourir sans nouvelles"));
}
// Relie apres une coupure, il est encore au volant, et la partie ne le sait pas encore. Touche a cet instant, il ne sursaute pas : assis, rien.
void ToucheEnRevenant() {
    const Severe severe;
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Arrivent(s);
    Monde& m = s.P(1).monde;
    m.Naitre(40, true, kVerte, {110, 80, 30}, 0);
    ++s.P(1).debut;
    m.Monter(Monde::moi, 40, ve::kVolant);
    s.Passe(4000);
    s.cable.Couper(1, 6000);
    s.Passe(6000);
    CHECK(s.Jusque(5000, [&] { return s.P(0).monde.Lui(s.Vue(0).pantin[1]) != nullptr; }) && s.Joueur(1).dans == 40);
    for (int i = 0; i < 12; ++i) {
        if (s.P(0).monde.Lui(s.Vue(0).pantin[1])) s.Frapper(0, 1, 10);
        s.Passe(100);
    }
    CHECK(s.Fautes("touche en revenant"));
}
// Il meurt au volant et revient, a pied, dans la peau d'un autre. Sa copie, morte et assise, attendait de sortir pour etre refaite : il restait invisible.
void RevenirAutre() {
    const Severe severe;
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Arrivent(s);
    Monde& m = s.P(3).monde;
    m.Naitre(40, true, kVerte, {116, 90, 30}, 0);
    ++s.P(3).debut;
    m.Monter(Monde::moi, 40, ve::kVolant);
    s.Passe(4000);
    s.Joueur(3).mort = true, s.Joueur(3).sante = 0;
    s.Passe(3000);
    const Etre* e = s.P(0).monde.Lui(s.Vue(0).pantin[3]);
    CHECK(e && e->mort && e->dans);
    m.Descendre(Monde::moi);
    s.Joueur(3).mort = false, s.Joueur(3).sante = 200, s.Joueur(3).modele ^= 0xFFFF;
    s.Poser(3, {112, 80, 30});
    s.Passe(12000);
    CHECK(s.Pareil("revenir autre") && s.Fautes("revenir autre"));
}
// Dans une foule, le jeu peut simplifier a moins de soixante-douze metres : la copie d'un ami en voiture ne s'asseyait pas, s'en allait, et une autre
// naissait, toutes les deux secondes, sans fin. De moins en moins souvent maintenant ; tout pres de moi, il a son corps aussitot.
void TournerDansLaFoule() {
    const Lecture lecture(50);
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Arrivent(s, 2);
    const V3 moi = s.Joueur(0).pos;
    const auto loin = [&] { return ve::Long(ve::Moins(s.Joueur(1).pos, moi)); };
    Etre& voiture = s.P(1).monde.etres[21];
    voiture.pos = {moi.x + 130, moi.y, 30};
    voiture.cap = 1.5707963f;  // vers moi
    s.Poser(1, {moi.x + 132, moi.y + 2, 30});
    s.Passe(12000);
    s.P(1).monde.Monter(Monde::moi, 21, ve::kVolant);
    s.Passe(4000);
    s.P(1).roule = 20;
    CHECK(s.Jusque(20000, [&] { return loin() < 69; }));
    s.P(1).roule = 12, s.P(1).vire = 1.5f;  // des ronds, de 57 a 81 metres de moi
    const auto avant = s.P(0).monde.suivant;
    s.Passe(60000);
    const int nes = static_cast<int>(s.P(0).monde.suivant - avant);
    if (nes > 8) std::printf("  dans la foule : %d corps neufs en une minute\n", nes);
    CHECK(nes <= 8);
    s.P(1).vire = 0;
    const V3 d = ve::Moins(moi, voiture.pos);
    voiture.cap = std::atan2(-d.x, d.y);
    CHECK(s.Jusque(15000, [&] { return loin() < 20; }));
    s.P(1).roule = 0;
    CHECK(s.Jusque(3000, [&] { const Etre* e = s.P(0).monde.Lui(s.Vue(0).pantin[1]); return e && e->dans && e->siege == ve::kVolant; }));
    s.Passe(2000);
    CHECK(MemesPlaces(s, "venu me chercher"));
}
// Le jeu refuse parfois plusieurs naissances de suite, selon le moment. Un ami est au volant a cinquante metres : un refus n'est pas un corps de plus. Il
// comptait, l'attente doublait a chaque fois, et sa voiture restait quinze secondes sans personne au volant.
void RefusDuJeu() {
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Arrivent(s, 1);
    const V3 moi = s.Joueur(0).pos;
    s.P(1).monde.etres[21].pos = {moi.x + 50, moi.y, 30};
    s.P(1).monde.Monter(Monde::moi, 21, ve::kVolant);
    CHECK(s.Rejoindre(1));
    s.P(0).monde.refuse = 8;
    CHECK(s.Jusque(6000, [&] { const Etre* e = s.P(0).monde.Lui(s.Vue(0).pantin[1]); return e && e->dans && e->siege == ve::kVolant; }));
    CHECK(!s.P(0).monde.refuse && s.Fautes("le jeu refuse"));
}
// Sa voiture d'ici reste coincee pres de moi, sa copie au volant, pendant qu'il s'en va : son point et son pseudo s'en vont avec lui, pas avec elle.
void CoinceePresDeMoi() {
    if (!hnh_online::ReperesPermis()) return;
    const Lecture lecture(75);
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Arrivent(s, 2);
    s.P(0).monde.sourde = true;
    s.P(1).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(2500);
    s.P(1).monde.etres[10].cap = -1.5707963f;
    s.P(1).roule = 25;
    float point = 0;
    int pseudo = 0;
    for (int n = 0; n < 200; ++n) {
        s.Passe(100);
        point = std::max(point, ve::Long(ve::Moins(SonPoint(s, 0, 1), s.Joueur(1).pos)));
        const Etre* e = s.P(0).monde.Lui(s.Vue(0).pantin[1]);
        pseudo += e && ve::Long(ve::Moins(e->pos, s.Joueur(1).pos)) > 35 && !hnh_online::noms::SaVoitureSeule(s.Vue(0), 1);
    }
    if (point > 35 || pseudo) std::printf("  coincee pres de moi : son point est a %.0f m de lui, son pseudo reste sur sa copie %d fois sur 200\n", point, pseudo);
    CHECK(point <= 35 && !pseudo && s.Fautes("coincee pres de moi"));
}
// A deux cents a l'heure dans les virages, sa copie est tantot a moins, tantot a plus de dix metres de lui : son point n'est pas retire et refait a chaque fois.
void VirerVite() {
    const Lecture lecture(75);
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Arrivent(s);
    const V3 moi = s.Joueur(0).pos;
    s.P(1).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(2500);
    s.P(1).monde.etres[10].cap = -1.5707963f;
    s.P(1).roule = 25;
    CHECK(s.Jusque(30000, [&] { return ve::Long(ve::Moins(s.Joueur(1).pos, moi)) > 120; }));
    s.P(1).roule = 60, s.P(1).vire = 1;
    s.Passe(3000);
    std::array<int, kPcs> refaits{};
    std::array<hnh_online::carte::Etat, kPcs> avant{};
    for (int k = 0; k < kPcs; ++k) avant[k] = s.P(k).carte.points[1].etat;
    for (int n = 0; n < 6000; ++n) {
        s.Passe(10);
        if (n % 700 == 699) s.P(1).vire = -s.P(1).vire;
        for (int k : {0, 2, 3}) if (const auto e = s.P(k).carte.points[1].etat; e != avant[k]) ++refaits[k], avant[k] = e;
    }
    const int pire = *std::max_element(refaits.begin(), refaits.end());
    if (pire > 10) std::printf("  a deux cents a l'heure : son point refait %d, %d et %d fois en une minute\n", refaits[0], refaits[2], refaits[3]);
    CHECK(pire <= 10 && s.Fautes("virer vite"));
}
void CorpsAQuatre() {
    if (!hnh_online::ModeStable()) return;
    RejoindreQuiAttend(false);
    RejoindreQuiAttend(true);
    CourirAuLoinSansLecture();
    MourirSansCesse();
    MourirSansNouvelles();
    ToucheEnRevenant();
    RevenirAutre();
    TournerDansLaFoule();
    RefusDuJeu();
    CoinceePresDeMoi();
    VirerVite();
}

}  // namespace quatre
