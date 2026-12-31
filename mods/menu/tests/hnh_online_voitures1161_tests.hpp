// HNH en ligne : les voitures des joueurs, dans un jeu imite plus severe (1.16.1). Inclus par hnh_online_quatre_tests.hpp, apres les autres essais de voitures.
//
// Partie du 31 decembre, chez l'hote : l'ami monte en voiture tout pres ; la voiture met une seconde a naitre, un peu a cote ; elle est poussee 47 ms avant
// que l'ami y soit assis, passe sur l'hote, et son jeu s'arrete. Ici, tout cela est une faute : un ordre a une voiture que le jeu prepare encore, une
// voiture lancee sans son conducteur, une copie qui heurte pour de vrai le joueur. Compile aussi avec les voitures de la 1.16.0, et y echoue.
#pragma once

namespace quatre {

struct Rigueur {
    std::uint32_t pasFinie = 0;          // apres sa naissance, le jeu prepare encore une voiture ce temps-la
    std::map<std::pair<std::uint64_t, std::uint64_t>, std::uint32_t> filtres;  // les contacts filtres, et quand
    std::set<std::uint64_t> dites;       // une faute par voiture et par sorte
    int chocs = 0;                       // une copie lancee a heurte le joueur, sans filtre
    bool aveugle = false;                // a l'image d'avant, le noyau n'a pas laisse passer le menu : il n'a rien pu ecarter (HNH_BANC_SCRIPT=trous)
    int projete = 0;                     // le menu l'a fait tomber
    V3 elan;
    std::uint32_t projeteA = 0;
    std::map<std::uint64_t, std::uint32_t> assisA;  // depuis quand la copie d'un ami est au volant
};
std::map<const Monde*, Rigueur>& Rigueurs() { static std::map<const Monde*, Rigueur> t; return t; }
Rigueur* Rig(const Monde& m) { const auto it = Rigueurs().find(&m); return it == Rigueurs().end() ? nullptr : &it->second; }
bool UneFois(Rigueur& s, std::uint64_t voiture, int sorte) { return s.dites.insert(voiture * 16 + static_cast<std::uint64_t>(sorte)).second; }
bool EnPreparation(const Monde& m, const Rigueur& s, std::uint64_t id) {
    const auto it = m.etres.find(id);
    return it != m.etres.end() && it->second.voiture && it->second.aNous && it->second.neeA && m.ms - it->second.neeA < s.pasFinie;
}
// Les ordres qui touchent une voiture, et la case ou elle est.
const std::map<std::uint64_t, std::pair<int, const char*>>& OrdresVoiture() {
    static const std::map<std::uint64_t, std::pair<int, const char*>> t = [] {
        std::map<std::uint64_t, std::pair<int, const char*>> r;
        const auto n = [&r](const char* nom, int ou) { r[shvi::sdk::EngineHash(nom)] = {ou, nom}; };
        for (const char* k : {"SET_ENTITY_VELOCITY", "SET_ENTITY_ROTATION", "SET_ENTITY_HEADING", "SET_ENTITY_COORDS_NO_OFFSET", "SET_VEHICLE_ENGINE_ON", "SET_VEHICLE_ENGINE_HEALTH", "SET_VEHICLE_BODY_HEALTH",
                              "SET_VEHICLE_EXCLUSIVE_DRIVER", "ACTIVATE_PHYSICS", "SET_ENTITY_LOAD_COLLISION_FLAG", "SET_VEHICLE_DOOR_OPEN", "SET_VEHICLE_DOOR_SHUT", "SET_VEHICLE_LIGHTS", "EXPLODE_VEHICLE"}) n(k, 0);
        n("SET_PED_INTO_VEHICLE", 2), n("TASK_ENTER_VEHICLE", 2), n("SET_ENTITY_NO_COLLISION_ENTITY", 2);
        return r;
    }();
    return t;
}
// Avant chaque appel du menu.
void Regarder(Monde& m, std::uint64_t fonction, const std::uint64_t* a) {
    Rigueur* s = Rig(m);
    if (!s) return;
    static const std::uint64_t vitesse = shvi::sdk::EngineHash("SET_ENTITY_VELOCITY"), filtre = shvi::sdk::EngineHash("SET_ENTITY_NO_COLLISION_ENTITY");
    const auto it = OrdresVoiture().find(fonction);
    if (it == OrdresVoiture().end()) return;
    const std::uint64_t id = a[it->second.first];
    if (EnPreparation(m, *s, id) && UneFois(*s, id, 1)) m.Faute(std::string(it->second.second) + " : le jeu prepare encore cette voiture");
    if (fonction == filtre) { s->filtres[{a[0], a[2]}] = m.ms ? m.ms : 1; return; }
    if (fonction != vitesse) return;
    const float allure = ve::Long(Vec(a + 2));
    if (id == Monde::moi) { ++s->projete, s->elan = Vec(a + 2), s->projeteA = m.ms ? m.ms : 1; return; }
    // Lancee alors que son conducteur est la, debout : le siege d'abord.
    const auto& c = *ve::M().ici;
    for (std::uint32_t n = 1; allure > 3 && n <= HNH_VEHICULES; ++n) {
        if (c.vehicule[n].lo != id) continue;
        const auto* f = ve::M().registre.De(n);
        const int p = f ? f->Conducteur() : -1;
        if (p < 0 || p == static_cast<int>(c.ma_place)) continue;
        const Etre* lui = m.Lui(c.pantin[p]);
        if (lui && !lui->mort && !m.Assis(id, ve::kVolant) && ve::Long(ve::Moins(lui->pos, m.Moi().pos)) < 60 && UneFois(*s, id, 2)) m.Faute("une voiture est lancee avant que son conducteur y soit assis");
    }
}
// A chaque image : une copie lancee qui passe sur le joueur, sans filtre, le heurte pour de vrai.
void Heurter(Monde& m, std::uint32_t dt) {
    Rigueur* s = Rig(m);
    const Etre& moi = m.Moi();
    if (!s) return;
    const bool aveugle = std::exchange(s->aveugle, m.sansPassage);
    for (const auto& [id, v] : m.etres) {
        if (!v.voiture || !v.aNous || v.mort) continue;
        if (const std::uint64_t q = m.Assis(id, ve::kVolant); q && !m.DuJeu(q)) s->assisA.emplace(id, m.ms);
        const float n = ve::Long(v.vit);
        if (n < 3 || moi.dans || moi.mort) continue;
        const V3 d = ve::Moins(moi.pos, v.pos), cap{-std::sin(v.cap), std::cos(v.cap), 0};
        const float devant = d.x * cap.x + d.y * cap.y, cote = d.x * cap.y - d.y * cap.x, avance = n * static_cast<float>(dt) / 1000.0f;
        if (std::fabs(cote) > 1.2f || std::fabs(devant) > 2.3f + avance || std::fabs(d.z) > 1.5f) continue;
        const auto f = s->filtres.find({Monde::moi, id});
        if (f != s->filtres.end() && m.ms - f->second <= dt + 5) continue;
        if (aveugle) continue;
        if (UneFois(*s, id, 3)) ++s->chocs, m.Faute("une copie lancee heurte le joueur pour de vrai : le 31 decembre, le jeu de l'hote s'est arrete la");
    }
}
#if defined(HNH_VOITURES_1161)
bool PasFinieIci(const Ref& r) { const Rigueur* s = g_m ? Rig(*g_m) : nullptr; return s && EnPreparation(*g_m, *s, r.lo); }
#endif
// Le temps d'un essai : quatre mondes severes. creation : le temps que met une voiture a naitre.
struct JeuDur {
    Soiree& s;
    explicit JeuDur(Soiree& soir, std::uint32_t creation = 400, std::uint32_t pasFinie = 300) : s(soir) {
        for (auto& p : s.pc) {
            Rigueurs()[&p->monde].pasFinie = pasFinie;
            p->monde.creation = creation, p->monde.etatApres = 60, p->monde.severe = Heurter;
        }
        Avant().push_back(Regarder);
        Ajouts()[shvi::sdk::EngineHash("IS_PED_FALLING")] = [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            const Rigueur* x = Rig(m);
            r[0] = x && a[0] == Monde::moi && x->projeteA && m.ms - x->projeteA < 900;
        };
#if defined(HNH_VOITURES_1161)
        ve::EssaiPasFinie() = PasFinieIci;
#endif
    }
    ~JeuDur() {
        Avant().clear();
        Ajouts().erase(shvi::sdk::EngineHash("IS_PED_FALLING"));
        Rigueurs().clear();
#if defined(HNH_VOITURES_1161)
        ve::EssaiPasFinie() = nullptr;
#endif
    }
    Rigueur& De(int k) { return Rigueurs()[&s.P(k).monde]; }
};
struct Reseau { std::uint32_t perte = 2, trajet = 40, gigue = 12; };
constexpr Reseau kBon{}, kMauvais{12, 85, 60};
void Brancher(Soiree& s, const Reseau& r) { s.cable.perte = r.perte, s.cable.kTrajet = r.trajet, s.cable.gigue = r.gigue; }
// La copie de la voiture que conduit j, chez k ; nul : pas encore nee.
Etre* SaCopie(Soiree& s, int k, int j) {
    const std::uint32_t n = s.Vue(j).assis[j];
    return n ? s.P(k).monde.Lui(s.Vue(k).vehicule[n]) : nullptr;
}
bool AuVolantChez(Soiree& s, int k, int j) {
    const Etre* v = SaCopie(s, k, j);
    const Etre* lui = s.P(k).monde.Lui(s.Vue(k).pantin[j]);
    return v && lui && lui->dans == s.Vue(k).vehicule[s.Vue(j).assis[j]].lo && lui->siege == ve::kVolant;
}
const char* Combien(int n) { return n > 2 ? "a quatre" : "a deux"; }

// ================================================================== 1. naitre, et monter
// `qui` monte dans une voiture que les autres n'ont pas. L'autre est debout derriere elle, et une voiture garee barre l'avant : la seule place libre pour la
// naissance est derriere lui. En 1.16.0 elle y nait, puis traverse l'autre joueur pour rejoindre l'ami.
void MonterPresDeLui(int combien, int qui, const Reseau& r, bool prevenu) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuDur dur(s);
    Arrivent(s, combien);
    Brancher(s, r);
    const int autre = qui ? 0 : 1;
    const V3 la{100, 130, 30};
    s.P(qui).monde.Naitre(40, true, kVerte, la, 0);  // vers le nord
    ++s.P(qui).debut;
    for (int k = 0; k < combien; ++k) if (k != qui) { s.P(k).monde.Naitre(41, true, kTaxi, ve::Plus(la, {0, 5.2f, 0}), 0); ++s.P(k).debut; }
    s.Poser(qui, ve::Plus(la, {-1.6f, 0.4f, 0}));
    s.Poser(autre, ve::Plus(la, {0, -3.4f, 0}));
    for (int k = 1; k < combien; ++k) if (k != qui && k != autre) s.Poser(k, ve::Plus(la, {8.0f + static_cast<float>(k), -3, 0}));
    s.Passe(3000);
    Monde& m = s.P(qui).monde;
    if (prevenu) {  // il marche jusqu'a la portiere et l'ouvre, comme dans le vrai jeu
        m.Moi().approche = 40, m.Moi().versSiege = ve::kVolant, m.Moi().entreA = m.ms + 1300;
        CHECK(s.Jusque(3000, [&] { return s.Joueur(qui).dans == 40; }));
    } else m.Monter(Monde::moi, 40, ve::kVolant);
    int assis[kPcs] = {};
    float ecart = 0;
    for (int t = 1; t <= 4000; ++t) {
        s.Passe(1);
        for (int k = 0; k < combien; ++k)
            if (k != qui && !assis[k] && AuVolantChez(s, k, qui)) {
                assis[k] = t;
                ecart = std::max(ecart, ve::Long(ve::Moins(SaCopie(s, k, qui)->pos, m.etres[40].pos)));
            }
    }
    int pire = 0;
    for (int k = 0; k < combien; ++k) if (k != qui) pire = std::max(pire, assis[k] ? assis[k] : 9999);
    std::printf("  voitures 1.16.1, %s, %s monte%s, perte %u, trajet %u : l'ami est au volant chez les autres apres %d ms, a %.2f m de sa place\n", Combien(combien), qui ? "l'ami" : "l'hote",
                prevenu ? " par la portiere" : "", r.perte, r.trajet, pire, static_cast<double>(ecart));
    const int attente = prevenu ? 400 : 1700;
    CHECK(pire <= attente + static_cast<int>(2 * (r.trajet - 40) + r.gigue + r.perte * 25) && ecart < 1.5f);
    CHECK(!dur.De(autre).chocs && !s.P(autre).monde.renverses && s.Joueur(autre).sante == 200 && s.Fautes("monter pres de lui"));
    for (int k = 0; k < combien; ++k) CHECK(s.P(k).monde.Voitures(kVerte) == 1);
    // puis il part, la voiture garee s'en va
    for (int k = 0; k < combien; ++k) if (k != qui) { s.P(k).monde.etres.erase(41); --s.P(k).debut; }
    s.P(qui).roule = 14;
    s.Passe(3500);
    for (int k = 0; k < combien; ++k) if (k != qui) CHECK(AuVolantChez(s, k, qui) && ve::Long(ve::Moins(SaCopie(s, k, qui)->pos, m.etres[40].pos)) < 6);
    s.P(qui).roule = 0;
    s.Passe(2500);
    CHECK(MemesPlaces(s, "monter pres de lui") && s.Fautes("il part"));
    for (int k = 0; k < combien; ++k) CHECK(s.P(k).monde.Voitures(kVerte) == 1);
    for (int k = combien - 1; k >= 0; --k) s.Quitter(k);
    s.Passe(5000);
    for (int k = 0; k < combien; ++k) CHECK(s.Propre(k, "monter pres de lui"));
}

// ================================================================== 2. etre renverse
// `qui` arrive a `allure` metres par seconde ; l'autre est debout sur sa route, a `cote` metres de l'axe. perte attendue : 0, rien ne doit le toucher.
void Renverser(int combien, int qui, float allure, float cote, const Reseau& r, bool touche, bool passif = false, bool mission = false) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuDur dur(s);
    Arrivent(s, combien);
    const int autre = qui ? 0 : 1;
    s.P(qui).monde.Naitre(40, true, kVerte, {100, 130, 30}, 0);
    ++s.P(qui).debut;
    s.Poser(qui, {98.4f, 130.4f, 30});
    s.Poser(autre, {104, 126, 30});
    for (int k = 1; k < combien; ++k) if (k != qui && k != autre) s.Poser(k, {112.0f + static_cast<float>(k), 128, 30});
    s.Passe(2500);
    s.P(qui).monde.Monter(Monde::moi, 40, ve::kVolant);
    s.Passe(3000);
    CHECK(AuVolantChez(s, autre, qui) && s.Fautes("avant de renverser"));
    Brancher(s, r);
    s.Poser(autre, {100 + cote, 130 + std::max(30.0f, allure * 2.2f), 30});
    if (passif) for (int k = 0; k < combien; ++k) s.P(k).partie.Passifs(1u << autre);
    if (mission) s.P(autre).partie.mission = [](const Ref&) { return true; };
    s.Passe(1500);
    const int avant = s.Joueur(autre).sante, ecrits = s.P(autre).monde.blessures;
    s.P(qui).roule = allure;
    bool vu = false;
    for (int t = 0; t < 4500; ++t) {
        s.Passe(1);
        for (int k = 0; k < combien; ++k) if (k != autre) vu = vu || (s.Vue(k).etat[autre].drapeaux & HNH_TOMBE);
        if (t == 3300) s.P(qui).roule = 0;
    }
    const int perdu = avant - s.Joueur(autre).sante;
    std::printf("  voitures 1.16.1, %s, %s renverse l'autre a %.0f m/s, a %.1f m de l'axe, perte %u : %d points sur %d, %d fois, projete %d fois%s\n", Combien(combien), qui ? "l'ami" : "l'hote",
                static_cast<double>(allure), static_cast<double>(cote), r.perte, perdu, avant, s.P(autre).monde.blessures - ecrits, dur.De(autre).projete, vu ? ", vu par l'autre" : "");
    CHECK(!dur.De(autre).chocs);
    if (touche) {
        CHECK(perdu > 0 && s.P(autre).monde.blessures - ecrits == 1);  // une fois, une seule
        if (allure >= 27) CHECK(s.Joueur(autre).mort);
        else CHECK(!s.Joueur(autre).mort && dur.De(autre).projete == 1 && dur.De(autre).elan.y > 1 && dur.De(autre).elan.z > 1 && vu);
    } else CHECK(!perdu && !dur.De(autre).projete);
    CHECK(AuVolantChez(s, autre, qui) && s.Fautes("renverser"));
    for (int k = combien - 1; k >= 0; --k) s.Quitter(k);
    s.Passe(5000);
    for (int k = 0; k < combien; ++k) CHECK(s.Fautes("apres avoir renverse"));
}

// ================================================================== 3. au volant, au loin
// Il monte et conduit entre 100 et 220 metres d'ici. Le jeu imite simplifie ceux qui sont a plus de 80 metres, `delai` ms apres leur naissance ; assis avant, il
// le reste. Avec une seconde de delai on le voit au volant ; sans delai, sa voiture roule vide, et rien ne doit s'emballer.
std::uint32_t g_delaiLoin = 0;
bool SimplifieAuLoin(const Ref& r) {
    const Etre* e = g_m ? g_m->Lui(r) : nullptr;
    return e && !e->voiture && r.lo != Monde::moi && ve::Long(ve::Moins(e->pos, g_m->Moi().pos)) > 80 && (!e->aNous || g_m->ms - e->neeA > g_delaiLoin);
}
void AuVolantAuLoin(std::uint32_t delai) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuDur dur(s);
    Arrivent(s, 2);
    g_delaiLoin = delai;
    hnh_online::tables::Essai().simplifie = SimplifieAuLoin;
    s.P(1).monde.Naitre(40, true, kVerte, {100, 230, 30}, 0);
    ++s.P(1).debut;
    s.Poser(1, {98.4f, 230.4f, 30});
    s.Passe(4000);
    s.P(1).monde.Monter(Monde::moi, 40, ve::kVolant);
    s.Passe(500);
    s.P(1).roule = 9, s.P(1).vire = 0.35f;
    int vu = 0, naissances = 0;
    std::uint64_t corps = 0;
    for (int t = 0; t < 45000; ++t) {
        s.Passe(1);
        vu += AuVolantChez(s, 0, 1);
        const std::uint64_t la = s.Vue(0).pantin[1].lo;
        if (la && la != corps) ++naissances;
        if (la) corps = la;
    }
    std::printf("  voitures 1.16.1, il conduit a plus de cent metres, simplifie apres %u ms : au volant %d %% du temps, %d corps en 45 s\n", delai, vu / 450, naissances);
    CHECK(delai ? vu > 30000 : !vu);
    CHECK(naissances <= 4 && s.Fautes("au volant, au loin"));
    s.P(1).roule = 0, s.P(1).vire = 0;
    s.Passe(2000);
    for (int k = 1; k >= 0; --k) s.Quitter(k);
    s.Passe(6000);
    hnh_online::tables::Essai() = {};
}
// ================================================================== 4. le retour apres une coupure
// Il roule, un passager a bord, et sa liaison se tait : `duree` ms. A son retour il est loin de la ou les autres l'avaient vu.
void RevenirVite(int combien, float allure, std::uint32_t duree, const Reseau& r) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuDur dur(s);
    Arrivent(s, combien);
    const int qui = 1, passager = combien > 2 ? 2 : -1;
    s.P(qui).monde.Naitre(40, true, kVerte, {100, 130, 30}, 0);
    ++s.P(qui).debut;
    s.Poser(qui, {98.4f, 130.4f, 30});
    for (int k = 0; k < combien; ++k) if (k != qui) s.Poser(k, {110.0f + 2 * static_cast<float>(k), 128, 30});
    s.Passe(2500);
    s.P(qui).monde.Monter(Monde::moi, 40, ve::kVolant);
    s.Passe(3000);
    if (passager > 0) {
        s.Poser(passager, {101.6f, 130.4f, 30});
        s.Passe(1200);
        s.Appuyer(passager);
        s.Passe(3000);
        CHECK(s.Joueur(passager).dans && s.Joueur(passager).siege >= 0);
    }
    CHECK(AuVolantChez(s, 0, qui) && s.Fautes("avant la coupure"));
    Brancher(s, r);
    s.P(qui).roule = allure;
    s.Passe(1500);
    // Moins de quatre secondes : l'hote ne l'a pas oublie, il ne recoit plus rien. Au-dela, il est parti puis revenu (Cable::Couper).
    const bool oublie = duree >= 4000;
    if (oublie) s.cable.Couper(qui, duree);
    else s.cable.p[qui].coupe = true, s.cable.Dans(duree, [&s, qui] { s.cable.p[qui].coupe = false; });
    s.Passe(duree);
    const auto bien = [&](int k) {
        const Etre* v = SaCopie(s, k, qui);
        return v && AuVolantChez(s, k, qui) && ve::Long(ve::Moins(v->pos, s.P(qui).monde.etres[40].pos)) < 8;
    };
    int retour[kPcs] = {}, sansDroit[kPcs] = {};  // sansDroit : le temps ou le jeu n'y laisse rien naitre ni s'effacer (HNH_BANC_SCRIPT=trous) ; zero autrement
    int pire = 0;
    // L'hote et ceux qui etaient restes au bord de la route : ils le suivent, pour le voir de pres.
    const V3 la = s.P(qui).monde.etres[40].pos;
    for (int k = 0; k < combien; ++k) if (k != qui && k != passager) s.Poser(k, ve::Plus(la, {14.0f + 2 * static_cast<float>(k), allure * 1.5f, 0}));
    const bool trous = s.P(0).monde.passage == Passage::kTrous;
    for (int t = 1; t <= 20000 && (!pire || t <= (trous ? 3500 : 2500)); ++t) {  // 1.17 : tous le revoient bien plus tot ; l'essai dure autant qu'avant
        s.Passe(1);
        int combienBien = 0;
        for (int k = 0; k < combien; ++k) if (k != qui && k != passager) {
            if (!bien(k)) retour[k] = 0; else if (!retour[k]) retour[k] = t;
            sansDroit[k] += !retour[k] && !s.P(k).monde.Droit();
            combienBien += retour[k] && t - retour[k] >= 400;
        }
        if (!pire && combienBien == combien - 1 - (passager > 0)) for (int k = 0; k < combien; ++k) pire = std::max(pire, retour[k] ? std::max(1, retour[k] - sansDroit[k]) : 0);
        if (t == 2500) s.P(qui).roule = 0;
    }
    std::printf("  voitures 1.16.1, %s, coupure de %u ms a %.0f m/s, perte %u : chacun le revoit au volant, a sa place, apres %d ms\n", Combien(combien), duree, static_cast<double>(allure), r.perte, pire ? pire : 99999);
    // Script a trous : une demande tombee dans un trou se refait au passage suivant, une demi-seconde de plus.
    CHECK(pire && pire <= (trous ? 3500 : 3000));
    s.P(qui).roule = 0;
    s.Passe(4000);
    CHECK(s.Pareil("le retour") && s.Fautes("le retour"));
    // Oublie, il revient avec sa voiture, et son passager est reste assis dans l'autre, la ou elle s'est arretee (comme PassagerCoupe) : deux, chez tous.
    for (int k = 0; k < combien; ++k) CHECK(s.P(k).monde.Voitures(kVerte) == (oublie && passager > 0 ? 2 : 1));
    for (int k = combien - 1; k >= 0; --k) s.Quitter(k);
    s.Passe(5000);
    for (int k = 0; k < combien; ++k) CHECK(s.Propre(k, "le retour"));
}

// ================================================================== 5. ce qui casse, s'ouvre et hurle
// La tole de chaque voiture de chaque PC : le faux jeu commun n'en connait que la sante.
struct Tole {
    int creves = 0, jantes = 0, brisees = 0, arrachees = 0, ouvertes = 0;
    bool sirene = false, muette = false;
    float reservoir = 1;
    friend bool operator==(const Tole&, const Tole&) = default;
};
std::map<std::pair<const Monde*, std::uint64_t>, Tole>& Toles() { static std::map<std::pair<const Monde*, std::uint64_t>, Tole> t; return t; }
struct Atelier {
    std::vector<std::uint64_t> poses;
    static Tole& De(Monde& m, const std::uint64_t* a) { return Toles()[{&m, a[0]}]; }
    static bool Dans(Monde& m, const std::uint64_t* a, int combien) {  // le jeu ne verifie pas le numero (hnh_online_degats.hpp) : ici, c'est une faute
        if (a[2] >= static_cast<std::uint64_t>(combien)) m.Faute("une piece qui n'existe pas");
        return a[2] < static_cast<std::uint64_t>(combien);
    }
    static bool Ordre(Monde& m, const std::uint64_t* a, int combien) {
        const auto it = m.etres.find(a[0]);
        if (it == m.etres.end() || !it->second.voiture) return false;
        if (it->second.aNous && m.ms - it->second.neeA < 3000) m.Faute("une copie de moins de trois secondes est abimee");
        return Dans(m, a, combien);
    }
    static void Relire() {  // ce que ce jeu sait faire ne se demande qu'une fois : ici, il vient de changer
#if defined(HNH_VOITURES_1161)
        Monde m;
        Monde* const avant = std::exchange(g_m, &m);
        hnh_online::degats::LesFonctions().relire = true;
        hnh_online::degats::LesFonctions();
        g_m = avant;
#endif
    }
    void Poser(const char* nom, Fait f) { const auto h = shvi::sdk::EngineHash(std::string_view(nom)); poses.push_back(h), Ajouts()[h] = f; }
    Atelier() {
        Poser("IS_VEHICLE_TYRE_BURST", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Dans(m, a, 6)) r[0] = ((a[3] ? De(m, a).jantes : De(m, a).creves) >> a[2]) & 1; });
        Poser("SET_VEHICLE_TYRE_BURST", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Ordre(m, a, 6)) De(m, a).creves |= 1 << a[2], De(m, a).jantes |= a[3] ? 1 << a[2] : 0; });
        Poser("IS_VEHICLE_WINDOW_INTACT", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Dans(m, a, 8)) r[0] = !(De(m, a).brisees >> a[2] & 1); });
        Poser("_0x6E20D1C36CF323AE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Ordre(m, a, 8)) De(m, a).brisees |= 1 << a[2]; });
        Poser("_IS_VEHICLE_DOOR_BROKEN", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Dans(m, a, 6)) r[0] = De(m, a).arrachees >> a[2] & 1; });
        Poser("SET_VEHICLE_DOOR_BROKEN", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Ordre(m, a, 6)) De(m, a).arrachees |= 1 << a[2], De(m, a).ouvertes &= ~(1 << a[2]); });
        Poser("_0x098A5D55219FEBD4", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Dans(m, a, 6)) r[0] = shvi_f2u(De(m, a).ouvertes >> a[2] & 1 ? 0.8f : 0.0f); });
        Poser("SET_VEHICLE_DOOR_OPEN", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Ordre(m, a, 6)) De(m, a).ouvertes |= 1 << a[2]; });
        Poser("SET_VEHICLE_DOOR_SHUT", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Ordre(m, a, 6)) De(m, a).ouvertes &= ~(1 << a[2]); });
        Poser("IS_VEHICLE_SIREN_ON", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { r[0] = De(m, a).sirene; });
        Poser("IS_VEHICLE_SIREN_AUDIO_ON", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { r[0] = De(m, a).sirene && !De(m, a).muette; });
        Poser("_0x1B9107B9A2DDFF65", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { De(m, a).sirene = a[2] != 0; });
        Poser("SET_VEHICLE_HAS_MUTED_SIRENS", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { De(m, a).muette = a[2] != 0; });
        Poser("GET_VEHICLE_PETROL_TANK_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { r[0] = shvi_f2u(De(m, a).reservoir); });
        Poser("SET_VEHICLE_PETROL_TANK_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { De(m, a).reservoir = shvi_u2f(a[2]); });
        Poser("SET_VEHICLE_FIXED", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            const Tole avant = De(m, a);
            De(m, a) = Tole{}, De(m, a).sirene = avant.sirene, De(m, a).muette = avant.muette;
            if (const auto it = m.etres.find(a[0]); it != m.etres.end()) it->second.caisse = it->second.moteur = 1;
        });
        Relire();
    }
    ~Atelier() {
        for (const auto h : poses) Ajouts().erase(h);
        Toles().clear();
        Relire();
    }
};
// Le numero, chez k, de la copie d'une voiture de j ; 0 : il ne l'a pas.
std::uint64_t SaCopieDe(Soiree& s, int k, int j, std::uint64_t voiture) {
    for (std::uint32_t n = 1; n <= HNH_VEHICULES; ++n) if (s.Vue(j).vehicule[n].lo == voiture) return s.Vue(k).vehicule[n].lo;
    return 0;
}
// Une voiture de police abimee pendant qu'il conduit : les autres la voient pareille, un arrivant aussi. Leurs balles crevent la vraie. Reparee, elle l'est partout.
void Abimer(int combien, int qui, const Reseau& r) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuDur dur(s);
    const Atelier atelier;
    Arrivent(s, combien > 2 ? combien - 1 : combien);  // a quatre, le dernier arrive plus tard
    const int autre = qui ? 0 : 1, tard = combien > 2 ? combien - 1 : -1;
    s.P(qui).monde.Naitre(40, true, kVerte, {100, 130, 30}, 0);
    ++s.P(qui).debut;
    s.Poser(qui, {98.4f, 130.4f, 30});
    for (int k = 0; k < (tard < 0 ? combien : tard); ++k) if (k != qui) s.Poser(k, {110.0f + 2 * static_cast<float>(k), 128, 30});
    s.Passe(2500);
    s.P(qui).monde.Monter(Monde::moi, 40, ve::kVolant);
    Brancher(s, r);
    s.Passe(1500);
    Tole& vraie = Toles()[{&s.P(qui).monde, 40}];
    Etre& sienne = s.P(qui).monde.etres[40];
    vraie.creves = 1, vraie.brisees = 4, vraie.arrachees = 2, vraie.ouvertes = 32, vraie.sirene = true;  // tout de suite : leur copie a une seconde
    sienne.caisse = 0.62f, sienne.moteur = 0.5f;
    const auto pareille = [&](int k) {
        const std::uint32_t n = s.Vue(qui).assis[qui];
        const Etre* v = SaCopie(s, k, qui);
        return n && v && Toles()[{&s.P(k).monde, s.Vue(k).vehicule[n].lo}] == vraie && std::fabs(v->caisse - sienne.caisse) < 0.05f && std::fabs(v->moteur - sienne.moteur) < 0.05f;
    };
    const auto tous = [&](int jusqua) { for (int k = 0; k < jusqua; ++k) if (k != qui && !pareille(k)) return false; return true; };
    const int la = tard < 0 ? combien : tard;
    CHECK(s.Jusque(5000, [&] { return tous(la); }));
    std::uint32_t avant = s.cable.ms;
    vraie.creves |= 16, vraie.jantes |= 1, vraie.muette = true;  // en roulant : un pneu de plus, la jante, et la sirene se tait
    CHECK(s.Jusque(1500 + 4 * r.trajet, [&] { return tous(la); }));
    std::printf("  voitures 1.16.1, %s, %s abime sa voiture, perte %u : pareille chez tous apres %u ms\n", Combien(combien), qui ? "l'ami" : "l'hote", r.perte, s.cable.ms - avant);
    if (tard > 0) {
        CHECK(s.Rejoindre(tard));
        s.Passe(700);
        s.Poser(tard, {112, 131, 30});
        CHECK(s.Jusque(9000, [&] { return tous(combien); }));
    }
    // L'autre tire dans un pneu et une vitre de sa copie : c'est la vraie qui casse, puis toutes.
    const auto tirer = [&](int roue, int vitre) {
        const std::uint64_t id = SaCopieDe(s, autre, qui, 40);
        CHECK(id != 0);
        if (!id) return;
        Tole& copie = Toles()[{&s.P(autre).monde, id}];
        copie.creves |= 1 << roue, copie.brisees |= 1 << vitre;
        s.P(autre).monde.etres[id].par = Monde::moi;
    };
    tirer(5, 0);
    avant = s.cable.ms;
    CHECK(s.Jusque(1800 + 6 * r.trajet, [&] { return (vraie.creves >> 5 & 1) && (vraie.brisees & 1) && tous(combien); }));
    std::printf("  voitures 1.16.1, %s, l'autre tire dans la voiture : crevee pour de vrai et chez tous apres %u ms\n", Combien(combien), s.cable.ms - avant);
    for (int k = 0; k < combien; ++k) s.P(k).partie.Passifs(1u << autre);
    s.Passe(500);
    const Tole sauve = vraie;
    tirer(1, 1);
    s.Passe(2500);
    CHECK(vraie == sauve);  // en mode passif, ses balles ne font rien aux autres
    for (int k = 0; k < combien; ++k) s.P(k).partie.Passifs(0);
    // Il la repare : elle l'est chez tous. Puis il en descend, un autre la prend : elle garde ce qu'elle a.
    vraie = Tole{}, sienne.caisse = sienne.moteur = 1;
    CHECK(s.Jusque(3000 + 4 * r.trajet, [&] { return tous(combien); }));
    vraie.creves = 2, vraie.brisees = 8;
    CHECK(s.Jusque(2000 + 4 * r.trajet, [&] { return tous(combien); }));
    s.P(qui).monde.Descendre(Monde::moi);
    s.Passe(2500);
    s.Poser(autre, Porte(s.P(qui).monde.etres[40], -1.6f));
    s.Passe(1500);
    const std::uint64_t lui = SaCopieDe(s, autre, qui, 40);
    CHECK(lui != 0);
    if (lui) s.P(autre).monde.Monter(Monde::moi, lui, ve::kVolant);
    s.Passe(5000);
    const std::uint32_t n = s.Vue(autre).assis[autre];
    CHECK(n && s.Joueur(autre).dans && s.Joueur(autre).siege == ve::kVolant);
    for (int k = 0; k < combien; ++k) {
        const Tole& t = Toles()[{&s.P(k).monde, s.Vue(k).vehicule[n].lo}];
        if (t.creves != 2 || t.brisees != 8) std::printf("  chez le joueur %d : pneus %d vitres %d, voiture %u\n", k + 1, t.creves, t.brisees, n);
        CHECK(t.creves == 2 && t.brisees == 8);
    }
    CHECK(s.Fautes("abimer"));
    for (int k = combien - 1; k >= 0; --k) s.Quitter(k);
    s.Passe(5000);
    for (int k = 0; k < combien; ++k) CHECK(s.Propre(k, "abimer"));
}

// ================================================================== 7. la meme place, a la meme seconde
// Deux joueurs s'assoient au meme siege, chacun chez soi, dans la meme image. L'hote tranche une fois ; tous disent bientot la meme chose.
void MemeSeconde(int combien, int a, int b, bool volant, const Reseau& r) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuDur dur(s);
    Arrivent(s, combien);
    int pilote = -1;
    if (!volant) {  // une voiture deja conduite : c'est la place a cote du conducteur qu'ils veulent
        for (int k = 0; k < combien; ++k) if (k != a && k != b) pilote = k;
        s.Poser(pilote, Porte(s.P(pilote).monde.etres[10], -1.6f));
        s.Passe(1500);
        s.P(pilote).monde.Monter(Monde::moi, 10, ve::kVolant);
        s.Passe(3500);
    }
    for (int k : {a, b}) s.Poser(k, Porte(s.P(k).monde.etres[10], volant ? -1.7f : 1.7f, 0.4f + (k == a ? 0.0f : 0.3f)));
    s.Passe(2000);
    Brancher(s, r);
    const int siege = volant ? ve::kVolant : 0;
    for (int k : {a, b}) s.P(k).monde.Monter(Monde::moi, 10, siege);
    const auto un = [&] {  // un seul des deux y est, chez lui et chez tous
        int gagnant = -1;
        for (int k : {a, b}) if (s.Joueur(k).dans && s.Joueur(k).siege == siege) { if (gagnant >= 0) return false; gagnant = k; }
        if (gagnant < 0) return false;
        for (int k = 0; k < combien; ++k) {
            const auto* f = s.P(k).vehicules.registre.OuEstAssis(gagnant);
            const auto* g = s.P(k).vehicules.registre.OuEstAssis(gagnant == a ? b : a);
            if (!f || f->SiegeDe(gagnant) != siege || (g && g->numero == f->numero && g->SiegeDe(gagnant == a ? b : a) == siege)) return false;
        }
        return true;
    };
    int depuis = 0, reponse = 0;
    for (int t = 1; t <= 6000 && !reponse; ++t) {
        s.Passe(1);
        depuis = un() ? depuis ? depuis : t : 0;
        if (depuis && t - depuis >= 500) reponse = depuis;
    }
    std::printf("  voitures 1.16.1, %s, les joueurs %d et %d prennent %s a la meme image, perte %u : une seule reponse, chez tous, apres %d ms\n", Combien(combien), a + 1, b + 1,
                volant ? "le meme volant" : "la meme place", r.perte, reponse ? reponse : 9999);
    CHECK(reponse && reponse <= 1200 + static_cast<int>(4 * r.trajet));
    s.Passe(3000);
    CHECK(un() && MemesPlaces(s, "la meme seconde"));
    for (int k = 0; k < combien; ++k) CHECK(s.P(k).monde.Voitures(kHistoire) == 1);
    for (int k = combien - 1; k >= 0; --k) s.Quitter(k);
    s.Passe(5000);
    for (int k = 0; k < combien; ++k) CHECK(s.Propre(k, "la meme seconde"));
}

// La liste des voitures a rendre avait vingt-quatre places : la vingt-cinquieme etait effacee aussitot nee, et le jeu la garde alors pour toujours dans sa
// table. Trente d'un coup : aucune ne part avant trois secondes, rien ne nait pendant ce temps, puis toutes s'en vont.
void TrenteRetenues() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuDur dur(s);
    Arrivent(s, 2);
    s.Passe(3000);
    Monde& m = s.P(0).monde;
    const auto la = [&] { int n = 0; for (std::uint64_t id = 700; id < 730; ++id) n += m.etres.count(id) && !m.etres[id].mort; return n; };
    for (std::uint64_t id = 700; id < 730; ++id) {
        m.Naitre(id, true, kVerte, {300.0f + 8.0f * static_cast<float>(id - 700), 300, 30}, 0);
        m.etres[id].aNous = true, m.etres[id].neeA = m.ms;
    }
    {
        const Soiree::Chez chez(s, 0);
        const auto& c = s.Vue(0);
        ve::M().creeA = c.temps_ms - 1000;
        CHECK(ve::PeutCreer(c));
        for (std::uint64_t id = 700; id < 730; ++id) ve::Retenir(Ref{id, m.sorte}, c.temps_ms);
        CHECK(!ve::PeutCreer(c));
    }
    s.Passe(2500);
    CHECK(la() == 30 && s.Fautes("trente voitures a rendre"));
    s.Passe(4000);
    CHECK(la() == 0 && s.Fautes("trente voitures a rendre, apres"));
    std::printf("  voitures 1.16.1 : trente voitures a rendre d'un coup, aucune effacee avant trois secondes, %d de reste\n", la());
}

// ================================================================== 8. sa voiture tarde, et je pars au loin
// L'ami s'assied d'un coup et avance de quelques metres ; ici, sa voiture met deux secondes et demie a naitre. Avant, son corps reste a pied etait cache en
// attendant, et si je changeais de quartier a ce moment-la, il pouvait ne jamais revenir (soirees 168 et 183). 1.17 : plus rien n'est cache.
void SaVoitureTarde() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuDur dur(s);
    Arrivent(s, 2);
    for (auto& p : s.pc) p->monde.creation = 2500;
    g_delaiLoin = 0;
    hnh_online::tables::Essai().simplifie = SimplifieAuLoin;
    s.P(1).monde.Naitre(40, true, kVerte, {100, 130, 30}, 0);
    ++s.P(1).debut;
    s.Poser(1, {98.4f, 130.4f, 30});
    s.Poser(0, {110, 128, 30});
    s.Passe(3000);
    s.P(1).monde.Monter(Monde::moi, 40, ve::kVolant);
    s.P(1).roule = 9;
    int suite = 0, pire = 0, enVoiture = 0;
    for (int t = 0; t < 16000; ++t) {
        if (t == 900) s.Poser(0, {110, 20, 30});    // sa voiture n'est pas encore nee ici, et je pars a cent dix metres
        if (t == 1500) s.P(1).roule = 0;             // huit metres plus loin
        if (t == 7000) s.Poser(0, {110, 134, 30});   // je reviens
        s.Passe(1);
        const Etre* lui = s.P(0).monde.Lui(s.Vue(0).pantin[1]);
        suite = lui && (!lui->visible || !lui->alpha) ? suite + 1 : 0, pire = std::max(pire, suite);
        if (t >= 7000 && !enVoiture && AuVolantChez(s, 0, 1)) enVoiture = t - 6999;
    }
    std::printf("  voitures 1.16.1, sa voiture tarde et je pars a cent dix metres : invisible %d ms ; a mon retour, au volant apres %d ms\n", pire, enVoiture ? enVoiture : 99999);
    CHECK(!pire && enVoiture && s.Fautes("sa voiture tarde, puis je pars"));
    for (int k = 1; k >= 0; --k) s.Quitter(k);
    s.Passe(6000);
    hnh_online::tables::Essai() = {};
}

// ================================================================== 9. la voiture nee d'avance
// La portiere s'ouvre plus vite que la voiture ne nait chez les autres, et il part aussitot : l'accord arrive pendant la naissance. Il y en avait deux, neuf
// secondes : celle qui l'attendait encore, et une autre pour lui.
void AccordPendantLaNaissance(int combien, const Reseau& r) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuDur dur(s);
    Arrivent(s, combien);                                      // le corps des autres d'abord : a 1500 ms chacun, ils n'arrivaient pas a temps
    for (auto& p : s.pc) p->monde.creation = 1500;
    Brancher(s, r);
    s.P(1).monde.Naitre(40, true, kVerte, {100, 130, 30}, 0);
    ++s.P(1).debut;
    s.Poser(1, {98.4f, 130.4f, 30});
    for (int k = 0; k < combien; ++k) if (k != 1) s.Poser(k, {112.0f + 2 * static_cast<float>(k), 126, 30});
    s.Passe(3000);
    Monde& m = s.P(1).monde;
    m.Moi().approche = 40, m.Moi().versSiege = ve::kVolant, m.Moi().entreA = m.ms + 700;
    CHECK(s.Jusque(3000, [&] { return s.Joueur(1).dans == 40; }));
    s.P(1).roule = 14;
    int deux = 0;
    for (int t = 0; t < 8000; ++t) {
        if (t == 3000) s.P(1).roule = 0;
        s.Passe(1);
        bool trop = false;
        for (int k = 0; k < combien; ++k) trop = trop || s.P(k).monde.Voitures(kVerte) > 1;
        deux += trop;
    }
    std::printf("  voitures 1.16.1, %s, l'accord arrive pendant la naissance, perte %u : sa voiture deux fois pendant %d ms\n", Combien(combien), r.perte, deux);
    CHECK(deux < 500);
    for (int k = 0; k < combien; ++k) if (k != 1) CHECK(AuVolantChez(s, k, 1) && s.P(k).monde.Voitures(kVerte) == 1);
    CHECK(s.Fautes("l'accord pendant la naissance"));
    for (int k = combien - 1; k >= 0; --k) s.Quitter(k);
    s.Passe(5000);
    for (int k = 0; k < combien; ++k) CHECK(s.Propre(k, "l'accord pendant la naissance"));
}
// Il ouvre la portiere d'une voiture, change d'avis et se met au volant d'une autre : celle qui etait nee d'avance chez les autres s'en va, sans attendre ses
// neuf secondes.
void ChangeDAvis(int combien, const Reseau& r) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuDur dur(s);
    Arrivent(s, combien);
    Brancher(s, r);
    Monde& m = s.P(1).monde;
    m.Naitre(40, true, kVerte, {100, 130, 30}, 0), m.Naitre(41, true, kTaxi, {106, 130, 30}, 0);
    s.P(1).debut += 2;
    s.Poser(1, {98.4f, 130.4f, 30});
    for (int k = 0; k < combien; ++k) if (k != 1) s.Poser(k, {114.0f + 2 * static_cast<float>(k), 126, 30});
    s.Passe(3000);
    m.Moi().approche = 40, m.Moi().versSiege = ve::kVolant, m.Moi().entreA = m.ms + 3000;
    s.Passe(900);
    int nees = 0;
    for (int k = 0; k < combien; ++k) if (k != 1) nees += s.P(k).monde.Voitures(kVerte);
    m.Moi().approche = 0, m.Moi().entreA = 0;
    m.Monter(Monde::moi, 41, ve::kVolant);
    const std::uint32_t avant = s.cable.ms;
    const bool parties = s.Jusque(5500, [&] {
        for (int k = 0; k < combien; ++k) if (k != 1 && (s.P(k).monde.Voitures(kVerte) || !AuVolantChez(s, k, 1))) return false;
        return true;
    });
    std::printf("  voitures 1.16.1, %s, il change d'avis, perte %u : %d nees d'avance, parties %u ms apres\n", Combien(combien), r.perte, nees, s.cable.ms - avant);
    CHECK(parties && s.Fautes("il change d'avis"));
    for (int k = combien - 1; k >= 0; --k) s.Quitter(k);
    s.Passe(5000);
    for (int k = 0; k < combien; ++k) CHECK(s.Propre(k, "il change d'avis"));
}

// ================================================================== 10. deux voitures pareilles, au meme moment
// L'hote prend une voiture de sa rue, et le dit ; au meme moment, quinze metres plus loin, un ami prend la sienne, du meme modele, que personne d'autre n'a.
// L'hote les prenait pour la meme : l'ami devenait passager, et sa voiture le trainait jusqu'a l'autre (soirees 40 et 112).
void DeuxPareilles(int combien, const Reseau& r) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuDur dur(s);
    Arrivent(s, combien);
    Brancher(s, r);
    const V3 la{100, 130, 30}, plusLoin{106, 143.5f, 30};
    s.P(0).monde.Naitre(40, true, kVerte, la, 0), ++s.P(0).debut;
    s.P(1).monde.Naitre(41, true, kVerte, plusLoin, 0), ++s.P(1).debut;
    s.Poser(0, {98.4f, 130.4f, 30});
    s.Poser(1, {104.4f, 143.9f, 30});
    for (int k = 2; k < combien; ++k) s.Poser(k, {114.0f + 2 * static_cast<float>(k), 136, 30});
    s.Passe(3000);
    Monde& lui = s.P(1).monde;
    lui.Moi().approche = 41, lui.Moi().versSiege = ve::kVolant, lui.Moi().entreA = lui.ms + 1000;
    s.Passe(930);
    s.P(0).monde.Monter(Monde::moi, 40, ve::kVolant);
    {
        const Soiree::Chez chez(s, 0);
        hnh_online::monde::RetenirAnnonce(0, 1, s.Vue(0).temps_ms);
    }
    float pire = 0;
    for (int t = 0; t < 5000; ++t) s.Passe(1), pire = std::max(pire, ve::Long(ve::Moins(lui.etres[41].pos, plusLoin)));
    std::printf("  voitures 1.16.1, %s, deux voitures pareilles prises au meme moment, perte %u : numeros %u et %u, celle de l'ami deplacee de %.1f m\n", Combien(combien), r.perte, s.Vue(0).assis[0],
                s.Vue(0).assis[1], static_cast<double>(pire));
    CHECK(s.Joueur(0).dans == 40 && s.Joueur(1).dans == 41 && s.Joueur(0).siege == ve::kVolant && s.Joueur(1).siege == ve::kVolant && pire < 1);
    CHECK(s.Vue(0).assis[0] && s.Vue(0).assis[1] && s.Vue(0).assis[0] != s.Vue(0).assis[1]);
    for (int k = 0; k < combien; ++k) CHECK(s.P(k).monde.Voitures(kVerte) == 2);
    CHECK(MemesPlaces(s, "deux voitures pareilles") && s.Fautes("deux voitures pareilles"));
    for (int k = combien - 1; k >= 0; --k) s.Quitter(k);
    s.Passe(5000);
    for (int k = 0; k < combien; ++k) CHECK(s.Propre(k, "deux voitures pareilles"));
}

void Voitures1161() {
    if (!hnh_online::ModeStable()) return;  // le mode que le launcher pose toujours ; les gestes par etapes n'existent que la
    for (const int combien : {2, kPcs}) for (const Reseau& r : {kBon, kMauvais}) {
        for (const int qui : {1, 0}) for (const bool prevenu : {false, true}) MonterPresDeLui(combien, qui, r, prevenu);
        for (const int qui : {1, 0}) Renverser(combien, qui, 14, 0.3f, r, true);
        RevenirVite(combien, 20, 6500, r);
        RevenirVite(combien, 25, 2200, r);
        for (const int qui : {1, 0}) Abimer(combien, qui, r);
        MemeSeconde(combien, 0, 1, true, r);
        if (combien > 2) MemeSeconde(combien, 1, 2, true, r), MemeSeconde(combien, 1, 2, false, r), MemeSeconde(combien, 0, 3, false, r);
        AccordPendantLaNaissance(combien, r), ChangeDAvis(combien, r), DeuxPareilles(combien, r);
    }
    TrenteRetenues();
    SaVoitureTarde();
    AuVolantAuLoin(1000), AuVolantAuLoin(0);
    Renverser(2, 1, 30, 0.0f, kBon, true);          // a cent a l'heure, il en meurt
    Renverser(2, 1, 20, 2.4f, kBon, false);         // tout pres, sans le toucher
    Renverser(2, 1, 2, 0.0f, kBon, false);          // au pas : une voiture qui pousse n'est pas un choc
    Renverser(2, 1, 14, 0.0f, kBon, false, true);   // en mode passif, rien
    Renverser(2, 1, 30, 0.0f, kBon, false, false, true);  // en mission, rien non plus : un ami ne la fait pas rater
}

// Seuls, sans le reste de la soiree (tests/Voitures1161.cpp).
void Voitures1161Seules() {
    const auto avant = shvi::api();
    const shvi_api jeu = Interface();
    shvi::api() = &jeu;
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", "1");
    Voitures1161();
    shvi::api() = avant;
}

}  // namespace quatre
