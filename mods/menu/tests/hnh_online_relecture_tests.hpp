// HNH en ligne (1.17) : ce qu'un relecteur neuf a cherche dans les voitures, et que les autres essais ne rejouaient pas. Inclus apres hnh_online_fidele_tests.hpp.
#pragma once

namespace quatre {

// Le jeu simplifie a cette distance : 52 m vus le 31 decembre au soir ; les autres essais disent 80.
float g_simpleM = 80;
bool SimplifieDes(const Ref& r) {
    const Etre* e = g_m ? g_m->Lui(r) : nullptr;
    return e && !e->voiture && r.lo != Monde::moi && ve::Long(ve::Moins(e->pos, g_m->Moi().pos)) > g_simpleM && (!e->aNous || g_m->ms - e->neeA > g_delaiLoin);
}
// ================================================================== 1. il tourne autour de moi, juste a la mauvaise distance
// La pose est refusee, une autre voiture nait, son conducteur y revient parce qu'il est a moins de 60 m, et tout recommence. `muette` : le jeu ne repond pas
// quand on lui demande si une pose est sure, et tout ce qui est occupe a plus de 45 m est refuse.
void TourneAutour(float rayon, float simple, bool muette, float allure) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuVrai vrai(s);
    g_simpleM = simple;
    hnh_online::tables::Essai().simplifie = SimplifieDes;
    Arrivent(s, 2);
    if (muette) hnh_online::tables::Essai().sansPlace = [](const Ref& r) { return r.lo == Monde::moi; };
    Monde& m = s.P(0).monde;
    s.Poser(0, {400, 90, 30});
    SaVoitureA(s, 1, 40, {400 + rayon, 90, 30}, 0);
    Oeil o(s, 0, 1, 40);
    o.pres = 1.5f;
    s.P(1).roule = allure, s.P(1).vire = allure / rayon;
    o.Passe(12000);                                  // le premier refus coute un trou (PremierRefus)
    const int avant = m.Lignes("hnh_veh1170 etape=sans_place"), nees = m.Lignes("hnh_veh1161 etape=commandee");
    const std::uint64_t prochain = m.suivant;
    o.Zero();
    o.Passe(60000);
    const int encore = m.Lignes("hnh_veh1170 etape=sans_place") - avant;
    std::printf("  relecture, il tourne a %.0f m de moi a %.0f m/s, simplifie des %.0f m%s : %d voitures remplacees en douze secondes, puis %d en une minute ; %d naissances ; plus long trou %u ms, absente %u ms, a sa place %.0f %% du temps ; %d voitures vertes ici\n",
                static_cast<double>(rayon), static_cast<double>(allure), static_cast<double>(simple), muette ? ", lecture muette" : "", avant, encore, static_cast<int>(m.suivant - prochain), o.trou, o.manque,
                o.total ? 100.0 * o.bien / o.total : 0.0, m.Voitures(kVerte));
    (void)nees;
    CHECK(encore <= 1 && o.trou <= 300 && !o.manque && o.bien >= o.total * 97 / 100);
    s.P(1).roule = 0, s.P(1).vire = 0;
    o.Passe(1500);
    s.Poser(0, ve::Plus(s.Joueur(1).pos, {12, 4, 0}));  // je le rejoins : il est au volant
    o.Passe(6000);
    CHECK(AuVolantChez(s, 0, 1) && MemesPlaces(s, "je l'ai rejoint"));
    Fermer(s, 2, "il tourne autour de moi");
}
// ================================================================== 2. la voiture elle-meme refuse la pose
// Au loin, le jeu repond non pour la voiture, meme vide. La remplacer n'y change rien : la suivante refuse aussi.
void VoitureQuiRefuse() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuVrai vrai(s);
    Arrivent(s, 2);
    static constexpr float kLoin = 100;
    hnh_online::tables::Essai().sansPlace = [](const Ref& r) {
        const Etre* e = g_m ? g_m->Lui(r) : nullptr;
        return e && r.lo != Monde::moi && ve::Long(ve::Moins(e->pos, g_m->Moi().pos)) > kLoin;
    };
    Monde& m = s.P(0).monde;
    s.Poser(0, {500, 90, 30});
    SaVoitureA(s, 1, 40, {650, 90, 30}, 0);
    s.P(1).roule = 20, s.P(1).vire = 20.0f / 150;
    s.Passe(5000);
    const int avant = m.Lignes("hnh_veh1170 etape=sans_place");
    const std::uint64_t prochain = m.suivant;
    int pire = 0;
    for (int t = 0; t < 60000; ++t) s.Passe(1), pire = std::max(pire, m.Voitures(kVerte));
    const int encore = m.Lignes("hnh_veh1170 etape=sans_place") - avant;
    std::printf("  relecture, a 150 m la voiture elle-meme refuse la pose : %d remplacees en une minute, %d naissances, jusqu'a %d a la fois\n", encore, static_cast<int>(m.suivant - prochain), pire);
    CHECK(encore <= 6 && pire <= 2);
    s.P(1).roule = 0, s.P(1).vire = 0;
    s.Passe(1500);
    s.Poser(0, ve::Plus(s.Joueur(1).pos, {12, 4, 0}));
    s.Passe(6000);
    CHECK(AuVolantChez(s, 0, 1) && MemesPlaces(s, "je l'ai rejoint"));
    Fermer(s, 2, "la voiture refuse la pose");
}
// ================================================================== 3. aucune pose sans l'avoir demande
// La voiture nee d'avance, pendant que l'ami ouvre sa portiere, est posee une fois a sa place : le jeu a dit non.
int g_poseesQuandMeme = 0;
void NeeDAvance() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuVrai vrai(s);
    Arrivent(s, 2);
    hnh_online::tables::Essai().sansPlace = [](const Ref& r) { const Etre* e = g_m ? g_m->Lui(r) : nullptr; return e && e->voiture && e->aNous; };
    g_poseesQuandMeme = 0;
    Avant().push_back([](Monde& m, std::uint64_t f, const std::uint64_t* a) {
        if (f != shvi::sdk::EngineHash("SET_ENTITY_COORDS_NO_OFFSET")) return;
        const Etre* e = m.Lui({a[0], a[1]});
        g_poseesQuandMeme += e && e->voiture && e->aNous;
    });
    Monde& m = s.P(1).monde;
    m.Naitre(40, true, kVerte, {100, 130, 30}, 0);
    ++s.P(1).debut;
    s.Poser(1, {98.4f, 130.4f, 30});
    s.Poser(0, {112, 126, 30});
    s.Passe(3000);
    m.Moi().approche = 40, m.Moi().versSiege = ve::kVolant, m.Moi().entreA = m.ms + 4000;
    s.Passe(3500);
    const int nees = s.P(0).monde.Voitures(kVerte);
    s.Passe(3000);
    std::printf("  relecture, nee d'avance et le jeu refuse : %d voiture, posee %d fois quand meme\n", nees, g_poseesQuandMeme);
    CHECK(nees == 1 && !g_poseesQuandMeme);
    hnh_online::tables::Essai().sansPlace = nullptr;
    s.Passe(4000);
    CHECK(AuVolantChez(s, 0, 1));
    Fermer(s, 2, "nee d'avance");
}
// ================================================================== 4. tourner une copie ne previent jamais ses occupants
// Je suis passager chez l'ami, qui vire : le dernier reglage de SET_ENTITY_ROTATION doit etre faux, pour une copie, sur tous les chemins.
int g_prevenus = 0, g_tournees = 0;
void PassagerQuiTourne(std::uint64_t modele, float monte) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuVrai vrai(s);
    Arrivent(s, 2);
    s.P(1).monde.Naitre(40, true, modele, {104, 110, 30}, 0);
    ++s.P(1).debut;
    s.Poser(1, {102.4f, 110, 30});
    s.Passe(400);
    s.P(1).monde.Monter(Monde::moi, 40, ve::kVolant);
    s.Passe(3000);
    s.Poser(0, {105.8f, 110.3f, 30});
    s.Passe(1500);
    s.Appuyer(0);
    s.Passe(3500);
    CHECK(s.Joueur(0).dans && s.Joueur(0).siege >= 0);
    g_prevenus = g_tournees = 0;
    Avant().push_back([](Monde& m, std::uint64_t f, const std::uint64_t* a) {
        if (f != shvi::sdk::EngineHash("SET_ENTITY_ROTATION")) return;
        const Etre* e = m.Lui({a[0], a[1]});
        if (e && e->voiture && e->aNous) ++g_tournees, g_prevenus += (a[5] & 0xFF) != 0;
    });
    s.P(1).roule = 14, s.P(1).monte = monte;
    s.Passe(2500);
    for (int n = 0; n < 6; ++n) s.P(1).vire = n % 2 ? -1.4f : 1.4f, s.Passe(900);
    s.P(1).roule = 0, s.P(1).vire = 0, s.P(1).monte = 0;
    s.Passe(2500);
    std::printf("  relecture, passager d'un ami qui vire (%s) : la copie est tournee %d fois, dont %d en prevenant ses occupants\n", modele == kHelicoptere ? "helicoptere" : "voiture", g_tournees, g_prevenus);
    CHECK(s.Joueur(0).dans && !g_prevenus);
    if (modele == kHelicoptere) CHECK(g_tournees > 0);
    Fermer(s, 2, "le passager qui tourne");
}
// ================================================================== 5. au hasard, sous l'oeil d'un gendarme
// Chaque ordre donne a une voiture, sur tous les chemins, confronte aux regles de partage\relecture-1170.md. Plus severe que le jeu imite : une pose doit avoir ete
// demandee (tables::SePose) dans la meme image, rien n'est ecrit a une voiture disparue, et aucun nombre n'est fou.
struct Gendarme {
    std::map<std::string, int> fautes;
    std::map<std::pair<const Monde*, std::uint64_t>, std::uint32_t> demandee;
    std::uint64_t interdite = 0;                     // une poignee qui a resservi : plus aucun ordre
    int poses = 0, dIci = 0, tournees = 0, poussees = 0;
    void Zero() { *this = {}; }
    bool Bon(const char* ou) const {
        for (const auto& [f, n] : fautes) std::printf("  relecture, %s : %d fois : %s\n", ou, n, f.c_str());
        return fautes.empty();
    }
};
Gendarme& LeGendarme() { static Gendarme g; return g; }
bool Sages(const V3& v, float borne) { return std::isfinite(v.x) && std::isfinite(v.y) && std::isfinite(v.z) && ve::Long(v) <= borne; }
void Controler(Monde& m, std::uint64_t f, const std::uint64_t* a) {
    const auto h = [](const char* n) { return shvi::sdk::EngineHash(n); };
    static const std::uint64_t pose = h("SET_ENTITY_COORDS_NO_OFFSET"), tourne = h("SET_ENTITY_ROTATION"), pousse = h("SET_ENTITY_VELOCITY"), cap = h("SET_ENTITY_HEADING");
    static const std::set<std::uint64_t> aUneVoiture{h("SET_VEHICLE_STEER_BIAS"), h("SET_VEHICLE_ENGINE_ON"), h("SET_VEHICLE_ENGINE_HEALTH"), h("SET_VEHICLE_BODY_HEALTH")};
    if (f != pose && f != tourne && f != pousse && f != cap && !aUneVoiture.count(f)) return;
    Gendarme& g = LeGendarme();
    if (g.interdite && a[0] == g.interdite && a[1] == m.sorte && &m == g_m && g_qui == 0) ++g.fautes["un ordre a une poignee qui a resservi"];
    const auto it = m.etres.find(a[0]);
    if (it == m.etres.end() || a[1] != m.sorte) { ++g.fautes["un ordre a quelqu'un ou quelque chose de disparu"]; return; }
    const Etre& e = it->second;
    if (!e.voiture) return;
    if (f == pose) {
        ++g.poses, g.dIci += !e.aNous;
        if (const auto d = g.demandee.find({&m, a[0]}); d == g.demandee.end() || d->second != m.ms) ++g.fautes["une pose sans l'avoir demande dans la meme image"];
        if (m.Moi().dans == a[0]) ++g.fautes["la voiture ou je suis assis est posee"];
        if (!Sages(Vec(a + 2), 60000)) ++g.fautes["une pose a une place folle"];
    } else if (f == tourne) {
        ++g.tournees;
        if (a[5] & 0xFF) ++g.fautes["une rotation previent les occupants"];
        if (!Sages(Vec(a + 2), 400)) ++g.fautes["une rotation folle"];
        if (m.Moi().dans == a[0] && m.Moi().siege == ve::kVolant) ++g.fautes["la voiture que je conduis est tournee"];
    } else if (f == pousse) {
        ++g.poussees;
        if (!Sages(Vec(a + 2), 220)) ++g.fautes["une vitesse folle"];
        if (m.Moi().dans == a[0] && m.Moi().siege == ve::kVolant) ++g.fautes["la voiture que je conduis est poussee"];
    }
}
void PosterLeGendarme() {
    LeGendarme().Zero();
    Avant().push_back(Controler);
    hnh_online::tables::Essai().sansPlace = [](const Ref& r) {
        if (!g_m) return false;
        LeGendarme().demandee[{g_m, r.lo}] = g_m->ms;
        const std::uint64_t a[2] = {r.lo, r.hi};
        const Etre* e = E(*g_m, a);
        return e && SansPlace(*g_m, *e, a);
    };
}
// HNH_TOUT=1 : a chaque faute du jeu imite, les voitures de ce monde et les derniers mots du menu.
struct Conteur {
    Soiree& s;
    std::array<std::size_t, kPcs> vues{};
    static bool Oui() { static const bool oui = std::getenv("HNH_TOUT") != nullptr; return oui; }
    void Regarder(int k) {
        Monde& m = s.P(k).monde;
        auto& n = vues[static_cast<std::size_t>(k)];
        if (m.fautes.size() <= n) { n = m.fautes.size(); return; }
        std::printf("   ~ %u ms, chez le joueur %d : %s\n", s.cable.ms, k + 1, m.fautes.back().c_str());
        n = m.fautes.size();
        for (const auto& [id, e] : m.etres) if (e.voiture && (e.aNous || m.Assis(id, ve::kVolant)))
            std::printf("     voiture %llu, %s, modele %llX, en %.1f %.1f %.1f, agee de %u ms, au volant %llu\n", static_cast<unsigned long long>(id), e.aNous ? e.rendue ? "rendue" : "a nous" : "d'ici", static_cast<unsigned long long>(e.modele >> 32),
                        static_cast<double>(e.pos.x), static_cast<double>(e.pos.y), static_cast<double>(e.pos.z), m.ms - e.neeA, static_cast<unsigned long long>(m.Assis(id, ve::kVolant)));
        for (std::size_t i = m.journal.size() > 7 ? m.journal.size() - 7 : 0; i < m.journal.size(); ++i) std::printf("     dit : %s\n", m.journal[i].c_str());
    }
};
void AuHasard(std::uint32_t graine, int combien, float simple, int duree) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuVrai vrai(s);
    g_simpleM = simple;
    hnh_online::tables::Essai().simplifie = SimplifieDes;
    Arrivent(s, combien);
    PosterLeGendarme();
    std::uint32_t h = graine * 2654435761u + 12345u;
    const auto de = [&h](std::uint32_t n) { h = h * 1664525u + 1013904223u; return (h >> 8) % n; };
    const std::uint64_t modeles[4] = {kVerte, kTaxi, kDeux, kHelicoptere};
    for (int j = 0; j < combien; ++j)
        for (int n = 0; n < 3; ++n) s.P(j).monde.Naitre(40 + static_cast<unsigned>(n), true, modeles[(j + n) % 4], {200.0f + 30 * static_cast<float>(j), 60 + 22 * static_cast<float>(n), 30}, 0), ++s.P(j).debut;
    std::array<std::uint32_t, kPcs> coupe{}, dehors{};
    int gestes = 0, arrets = 0;
    Conteur conteur{s};
    for (const std::uint32_t fin = s.cable.ms + static_cast<std::uint32_t>(duree); static_cast<std::int32_t>(fin - s.cable.ms) > 0;) {
        const int j = static_cast<int>(de(static_cast<std::uint32_t>(combien)));
        Pc& p = s.P(j);
        Monde& m = p.monde;
        Etre& lui = m.Moi();
        const int autre = static_cast<int>(de(static_cast<std::uint32_t>(combien)));
        ++gestes;
        if (!dehors[static_cast<std::size_t>(j)]) switch (de(12)) {
            case 0: case 1: case 2: case 3:
                if (lui.dans && lui.siege == ve::kVolant) p.roule = 14.0f * static_cast<float>(de(5)), p.vire = 0.3f * (static_cast<float>(de(5)) - 2), p.monte = m.etres[lui.dans].modele == kHelicoptere ? static_cast<float>(de(5)) - 2 : 0;
                else p.marche = 2.5f * static_cast<float>(de(3)), p.tourne = 0.3f * (static_cast<float>(de(5)) - 2);
                break;
            case 4: case 5:
                if (!lui.dans) {
                    const std::uint64_t id = 40 + de(3);
                    if (m.etres.count(id) && !m.etres[id].mort && !m.Assis(id, ve::kVolant)) s.Poser(j, ve::Plus(m.etres[id].pos, {-1.6f, 0.4f, 0})), s.Passe(100), m.Monter(Monde::moi, id, ve::kVolant), p.roule = p.vire = p.monte = 0;
                }
                break;
            case 6: if (lui.dans) p.roule = p.vire = p.monte = 0, m.Descendre(Monde::moi); break;
            case 7:  // il va d'un coup pres d'un autre, avec sa voiture s'il en a une
                if (autre != j) {
                    const V3 la = ve::Plus(s.Joueur(autre).pos, {12.0f + static_cast<float>(de(60)), 9.0f + static_cast<float>(de(30)), 0});
                    if (lui.dans && lui.siege == ve::kVolant) m.etres[lui.dans].pos = {la.x, la.y, 30};
                    else if (!lui.dans) s.Poser(j, {la.x, la.y, 30});
                }
                break;
            case 8: s.cable.p[static_cast<std::size_t>(j)].coupe = true, coupe[static_cast<std::size_t>(j)] = s.cable.ms + 200 + de(6000); break;
            case 9: case 10:  // il monte avec un ami, a la touche
                if (autre != j && !lui.dans && s.Joueur(autre).dans) {
                    if (const Etre* v = SaCopie(s, j, autre)) s.Poser(j, ve::Plus(v->pos, {1.8f * std::cos(v->cap), 1.8f * std::sin(v->cap), 0})), s.Passe(60), s.Appuyer(j);
                }
                break;
            default:
                if (j && !lui.dans && de(3) == 0) s.Quitter(j), dehors[static_cast<std::size_t>(j)] = s.cable.ms + 3000 + de(5000);
        }
        for (std::uint32_t t = 150 + de(1700); t; --t) {
            s.Passe(1);
            if (Conteur::Oui()) for (int k = 0; k < combien; ++k) conteur.Regarder(k);
        }
        for (std::size_t k = 0; k < coupe.size(); ++k) {
            if (coupe[k] && static_cast<std::int32_t>(s.cable.ms - coupe[k]) >= 0) s.cable.p[k].coupe = false, coupe[k] = 0;
            if (dehors[k] && static_cast<std::int32_t>(s.cable.ms - dehors[k]) >= 0) s.Rejoindre(static_cast<int>(k)), dehors[k] = 0;
        }
    }
    for (int k = 0; k < combien; ++k) arrets += !s.P(k).monde.ferme.empty(), s.cable.p[static_cast<std::size_t>(k)].coupe = false, s.P(k).roule = s.P(k).vire = s.P(k).monte = s.P(k).marche = s.P(k).tourne = 0;
    s.Passe(3000);
    const Gendarme& g = LeGendarme();
    int remplacees = 0;
    for (int k = 0; k < combien; ++k) remplacees += s.P(k).monde.Lignes("hnh_veh1170 etape=sans_place");
    std::printf("  relecture, au hasard, graine %u, a %d, simplifies des %.0f m : %d gestes, %d poses (%d sur une voiture de ce monde), %d rotations, %d vitesses, %d remplacees apres un refus\n", graine, combien, static_cast<double>(simple), gestes, g.poses, g.dIci,
                g.tournees, g.poussees, remplacees);
    char ou[48];
    std::snprintf(ou, sizeof(ou), "au hasard, graine %u", graine);
    CHECK(g.Bon(ou));
    CHECK(Ouvert(s) && !arrets);
    if (std::getenv("HNH_TOUT")) s.Fautes(ou);  // mes sauts en font aussi : deux vraies voitures au meme endroit
    for (int k = 0; k < combien; ++k) s.P(k).monde.fautes.clear();
    for (int k = combien - 1; k >= 0; --k) s.Quitter(k);
    s.Passe(8000);
    for (int k = 0; k < combien; ++k) {
        CHECK(s.P(k).monde.ANous(true) == 0 && s.P(k).monde.ANous(false) == 0);
        if (s.P(k).monde.ANous(true) || s.P(k).monde.ANous(false)) std::printf("  relecture, %s : chez le joueur %d, il reste %d voitures et %d corps\n", ou, k + 1, s.P(k).monde.ANous(true), s.P(k).monde.ANous(false));
    }
}
// ================================================================== 6. des valeurs folles, et une poignee qui ressert
void ValeursFolles(std::uint32_t graine) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuVrai vrai(s);
    Arrivent(s, 2);
    s.Poser(0, {400, 90, 30});                       // loin des voitures garees : un cap fou suffirait a en faire naitre une contre elles
    SaVoitureA(s, 1, 40, {404, 110, 30}, 0);
    PosterLeGendarme();
    s.P(1).roule = 14, s.P(1).vire = 0.3f;
    std::uint32_t h = graine * 2654435761u + 77u;
    const auto de = [&h](std::uint32_t n) { h = h * 1664525u + 1013904223u; return (h >> 8) % n; };
    const float non = std::numeric_limits<float>::quiet_NaN(), infini = std::numeric_limits<float>::infinity();
    const float fous[8] = {non, infini, -infini, 1e9f, -1e9f, 1e30f, 0, 35000};
    int abimes = 0;
    Conteur conteur{s};
    for (int t = 0; t < 30000; ++t) {
        for (auto& [n, v] : s.cable.p[0].voitures) {
            if (v.dits.empty() || de(40)) continue;
            HnhVehicule& e = v.dits.back().quoi;
            const float fou = fous[de(8)];
            ++abimes;
            switch (de(9)) {
                case 0: e.pos[de(3)] = fou; break;
                case 1: e.orientation[de(4)] = fou; break;
                case 2: for (float& x : e.orientation) x = 0; break;
                case 3: for (float& x : e.orientation) x *= 40; break;
                case 4: e.vitesse[de(3)] = fou; break;
                case 5: e.rotation[de(3)] = fou; break;
                case 6: e.volant = e.gaz = e.frein = fou; break;
                case 7: e.fait_foi = 4 + de(200); break;
                default: e.temps_ms += de(2) ? 40000 : 0u - 40000;
            }
        }
        s.Passe(1);
        if (Conteur::Oui()) conteur.Regarder(0);
    }
    for (const auto& [id, e] : s.P(0).monde.etres) CHECK(Sages(e.pos, 60000) && Sages(e.vit, 400));
    std::printf("  relecture, %d valeurs folles en trente secondes : %d poses, %d rotations\n", abimes, LeGendarme().poses, LeGendarme().tournees);
    CHECK(LeGendarme().Bon("des valeurs folles") && Ouvert(s));
    s.P(1).roule = 0, s.P(1).vire = 0;
    s.Passe(1500);
    s.Poser(0, ve::Plus(s.Joueur(1).pos, {12, 4, 0}));  // je le rejoins
    s.Passe(6000);
    CHECK(AuVolantChez(s, 0, 1) && MemesPlaces(s, "apres les valeurs folles"));
    s.P(0).monde.fautes.clear();
    for (int k = 1; k >= 0; --k) s.Quitter(k);
    s.Passe(6000);
}
// Le jeu retire la copie, et donne sa poignee a un autre a la meme image : une voiture de l'histoire, ou quelqu'un.
void PoigneeReprise(bool quelquun) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuVrai vrai(s);
    Arrivent(s, 2);
    SaVoitureA(s, 1, 40, {104, 110, 30}, 0);
    s.P(1).roule = 14, s.P(1).vire = 0.3f;
    s.Passe(4000);
    PosterLeGendarme();
    Monde& m = s.P(0).monde;
    const Ref v = s.Vue(0).vehicule[s.Vue(1).assis[1]];
    CHECK(m.Lui(v));
    const V3 la = m.etres[v.lo].pos;
    m.Effacer(v.lo);
    m.Naitre(v.lo, !quelquun, quelquun ? kPassant : kTaxi, la);
    LeGendarme().interdite = v.lo;
    s.Passe(8000);
    s.P(1).roule = 0, s.P(1).vire = 0;
    s.Passe(1500);
    s.Poser(0, ve::Plus(s.Joueur(1).pos, {12, 4, 0}));
    s.Passe(6000);
    std::printf("  relecture, la poignee de la copie ressert pour %s\n", quelquun ? "quelqu'un" : "une voiture de l'histoire");
    CHECK(LeGendarme().Bon("la poignee ressert") && m.etres.count(v.lo) && AuVolantChez(s, 0, 1) && Ouvert(s));
    for (int k = 1; k >= 0; --k) s.Quitter(k);
    s.Passe(6000);
    CHECK(m.etres.count(v.lo));
}
// ================================================================== 7. HNH_COPIE_POSEE=0, le reglage de secours du launcher
// L'ami monte dans une voiture que je n'ai pas : ici, elle nait a cote de sa place, et vide elle y est posee. Puis sa liaison se coupe, et il est deja loin.
void PoseCoupee() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuVrai vrai(s);
    Arrivent(s, 2);
    PosterLeGendarme();
    const V3 la{404, 110, 30};
    s.P(0).monde.Naitre(41, true, kTaxi, ve::Plus(la, {0, 5.2f, 0}), 0), ++s.P(0).debut;
    s.Poser(0, ve::Plus(la, {6, -3.4f, 0}));
    s.P(1).monde.Naitre(40, true, kVerte, la, 0), ++s.P(1).debut;
    s.Poser(1, ve::Plus(la, {-1.6f, 0.4f, 0}));
    s.Passe(3000);
    s.P(1).monde.Monter(Monde::moi, 40, ve::kVolant);
    float pire = 0;
    for (int t = 0; t < 3500; ++t) {
        s.Passe(1);
        if (AuVolantChez(s, 0, 1)) pire = std::max(pire, ve::Long(ve::Moins(SaCopie(s, 0, 1)->pos, la)));
    }
    s.P(0).monde.Effacer(41), --s.P(0).debut;
    Oeil o(s, 0, 1, 40);
    o.pres = 1.5f;
    s.P(1).roule = 20, s.P(1).vire = 0.2f;
    o.Passe(1000);
    s.cable.p[1].coupe = true, o.Passe(5000), s.cable.p[1].coupe = false;
    o.Zero();
    o.Passe(8000);
    const std::uint32_t retour = o.trou + o.manque;
    o.Zero();
    o.Passe(20000);
    std::printf("  relecture, pose %s : au volant, jusqu'a %.1f m de sa place ; revenue %u ms apres une coupure de cinq secondes ; ensuite a sa place %.0f %% du temps\n", hnh_online::fidele::Permise() ? "permise" : "coupee", static_cast<double>(pire), retour,
                o.total ? 100.0 * o.bien / o.total : 0.0);
    CHECK(pire < 1.5f && retour <= 3500 && o.bien >= o.total * 90 / 100 && LeGendarme().Bon("la pose coupee"));
    s.P(1).roule = 0, s.P(1).vire = 0;
    o.Passe(1500);
    s.Poser(0, ve::Plus(s.Joueur(1).pos, {12, 4, 0}));
    o.Passe(6000);
    CHECK(AuVolantChez(s, 0, 1) && MemesPlaces(s, "je l'ai rejoint"));
    Fermer(s, 2, "la pose coupee");
}
// ================================================================== 8. une epave au bord de la route
// La voiture de l'ami est posee a chaque image, et passe a trois metres d'une voiture d'ici qui a saute : aucun filtre de contact avec une epave (Fautes).
void EpaveACote() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuVrai vrai(s);
    Arrivent(s, 2);
    s.Poser(0, {400, 90, 30});
    Monde& m = s.P(0).monde;
    m.Naitre(41, true, kTaxi, {433, 130, 30}, 0), ++s.P(0).debut;
    m.etres[41].mort = true;
    SaVoitureA(s, 1, 40, {430, 80, 30}, 0);
    Oeil o(s, 0, 1, 40);
    s.P(1).roule = 12;
    o.Passe(1000);                                   // ni le depart ni l'arret ne comptent : ici, elle passe de 0 a 12 m/s d'un coup
    o.Zero();
    o.Passe(4500);                                   // elle passe a cote, et reste a moins de 72 m de moi
    std::printf("  relecture, une epave au bord de la route : a sa place %.0f %% du temps, %zu fautes\n", o.total ? 100.0 * o.bien / o.total : 0.0, m.fautes.size());
    CHECK(o.bien >= o.total * 97 / 100 && s.Fautes("une epave au bord de la route"));
    s.P(1).roule = 0;
    s.Passe(1500);
    for (int k = 1; k >= 0; --k) s.Quitter(k);
    s.Passe(6000);
}
void Relecture1170() {
    const auto avant = shvi::api();
    const shvi_api jeu = Interface();
    shvi::api() = &jeu;
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", "1");
    const char* quoi = std::getenv("HNH_RELECTURE");
    const auto veut = [quoi](int n) { return !quoi || std::atoi(quoi) == n; };
    if (veut(1)) TourneAutour(56, 52, false, 12), TourneAutour(54, 80, true, 12), TourneAutour(63, 52, false, 20);
    if (veut(2)) VoitureQuiRefuse();
    if (veut(3)) NeeDAvance();
    if (veut(4)) PassagerQuiTourne(kVerte, 0), PassagerQuiTourne(kHelicoptere, 2);
    if (veut(5)) {
        const char* n = std::getenv("HNH_GRAINES");   // HNH_GRAINES=40 : quarante soirees
        for (std::uint32_t g = 1; g <= static_cast<std::uint32_t>(n ? std::atoi(n) : 4); ++g) AuHasard(g, g % 2 ? 2 : 4, g % 3 ? 80.0f : 52.0f, 90000);
    }
    if (veut(6)) ValeursFolles(1), ValeursFolles(2), PoigneeReprise(false), PoigneeReprise(true);
    if (veut(7)) PoseCoupee();                       // a lancer aussi avec HNH_COPIE_POSEE=0
    if (veut(8)) EpaveACote();
    shvi::api() = avant;
}
}  // namespace quatre
