// HNH en ligne (1.17, « corps ») : un ami a pied est vu exactement comme il se voit. Inclus apres hnh_online_quatre_tests.hpp, dont il prend la soiree imitee.
// La mesure : sa copie chez l'autre, contre la place que le reseau y montre au meme instant. Le trajet ne compte donc pas ; seul le menu est juge.
// Le jeu imite est ici plus proche du vrai : le corps nait ou le jeu le fait naitre, tombe, se tient sur ce qu'il touche, met un quart de seconde a prendre son
// allure, freine a l'approche de son but, et une image sur cinq un calcul d'animation interdit de le poser. La 1.16.1 echoue ici partout, comme dans la partie.
#pragma once

namespace quatre {
namespace corps17 {

// Script a trous : le menu peut se taire un quart de seconde de suite (le noyau n'en fait pas passer un autre avant). Personne ne corrige rien pendant ce temps :
// chaque duree s'allonge d'autant, sa copie finit son dernier ordre pendant qu'il fait demi-tour, et un corps qui nait a ce moment-la n'est cache qu'apres.
std::uint32_t Silence() { return PassageDuBanc() == Passage::kTrous ? 270u : 0u; }
struct Oeil {  // ce que voit k de l'ami j, image apres image
    Soiree* s = nullptr;
    int k = 0, j = 1;
    float seuil = 0.5f, seuilHaut = 0.35f;     // au-dela, il n'est pas a sa place
    double somme = 0;
    int images = 0, absent = 0, doubles = 0, sautsDImage = 0;
    float pire = 0, pireHaut = 0;
    std::uint32_t horsA = 0, hors = 0, hautA = 0, haut = 0, vuA = 0, absentA = 0, absence = 0;  // la plus longue periode de chaque defaut
    V3 avant;
    float ecart = 0;
    std::uint64_t corps = 0;
    void Zero() { const Oeil o = *this; *this = Oeil{}; s = o.s, k = o.k, j = o.j, seuil = o.seuil, seuilHaut = o.seuilHaut; }
    static void Durer(bool faux, std::uint32_t t, std::uint32_t& depuis, std::uint32_t& pire) {
        if (!faux) { depuis = 0; return; }
        if (!depuis) depuis = t;
        pire = std::max(pire, t - depuis);
    }
    void Regarder() {
        const hnh_online::Contexte& c = s->Vue(k);
        if (!c.frais[j] || !s->P(k).partie.Dedans()) return;
        const float* ou = c.etat[j].pos;
        const std::uint32_t t = s->cable.ms;
        int visibles = 0;
        const Etre* e = nullptr;
        std::uint64_t qui = 0;
        for (const auto& [id, x] : s->P(k).monde.etres)
            if (x.aNous && !x.voiture && x.modele == kModeles[j] && x.visible && x.alpha > 0) {
                ++visibles;
                if (!e || std::hypot(x.pos.x - ou[0], x.pos.y - ou[1]) < std::hypot(e->pos.x - ou[0], e->pos.y - ou[1])) e = &x, qui = id;
            }
        ++images;
        absent += visibles == 0, doubles += visibles > 1;
        Durer(!visibles, t, absentA, absence);
        if (!e) { corps = 0; return; }
        const float plat = std::hypot(e->pos.x - ou[0], e->pos.y - ou[1]), dz = std::fabs(e->pos.z - ou[2]);
        somme += plat, pire = std::max(pire, plat), pireHaut = std::max(pireHaut, dz);
        Durer(plat > seuil, t, horsA, hors);
        Durer(dz > seuilHaut, t, hautA, haut);
        // Ce qu'aucune marche ne fait en une image : un bond. Posee parce qu'elle etait trop loin, elle devait bondir.
        if (corps == qui && ecart < 1.4f && std::hypot(e->pos.x - avant.x, e->pos.y - avant.y) > 0.25f + 14.0f * static_cast<float>(t - vuA) / 1000.0f) ++sautsDImage;
        corps = qui, avant = e->pos, vuA = t, ecart = plat;
    }
    void Dire(const char* quoi) const {
        std::printf("  corps, %s : chez %d, l'ami %d : ecart %.2f m en moyenne, %.2f au pire, hors de sa place %u ms de suite ; hauteur %.2f au pire, fausse %u ms ; absent %u ms, double %d images, %d bonds\n", quoi, k + 1,
                    j + 1, images ? somme / images : 0.0, pire, hors, pireHaut, haut, absence, doubles, sautsDImage);
    }
};
struct Yeux {  // tous chez tous
    Soiree& s;
    std::vector<Oeil> tous;
    Yeux(Soiree& s_, int joueurs) : s(s_) {
        for (int k = 0; k < joueurs; ++k) for (int j = 0; j < joueurs; ++j) if (k != j) { Oeil o; o.s = &s, o.k = k, o.j = j; tous.push_back(o); }
        s.apres = [this](int k) { for (Oeil& o : tous) if (o.k == k) o.Regarder(); };
    }
    ~Yeux() { s.apres = nullptr; }
    void Zero() { for (Oeil& o : tous) o.Zero(); }
    Oeil& De(int k, int j) { for (Oeil& o : tous) if (o.k == k && o.j == j) return o; return tous.front(); }
    template <class F> bool Tous(const char* quoi, F&& bon) {
        bool oui = true;
        for (const Oeil& o : tous) if (!bon(o)) oui = false, o.Dire(quoi);
        return oui;
    }
    template <class F> bool Sur(int j, const char* quoi, F&& bon) {  // tous ceux qui regardent j
        bool oui = true;
        for (const Oeil& o : tous) if (o.j == j && !bon(o)) oui = false, o.Dire(quoi);
        return oui;
    }
};
float Rue(float x, float y) {
    if (x > 150 && x < 172 && y > 50 && y < 90) return 33;                                                 // un immeuble : son toit, quatre metres plus haut
    if (x > 20 && x < 50 && y > 100) return 29 + 0.18f * std::floor(std::min(y - 100, 12.0f) / 0.6f);      // un escalier de vingt marches
    if (y > 100) return 29 + 0.2f * std::min(y - 100, 30.0f);                                              // une cote : six metres sur trente
    return 29;
}
void Vrai(Soiree& s, bool terrain) {
    for (auto& p : s.pc) {
        p->monde.inertie = p->monde.freine = true;
        if (terrain) p->monde.terrain = Rue;
    }
}
void Venir(Soiree& s, int combien) {
    for (auto& p : s.pc) p->monde.ecran = true;
    CHECK(s.Heberger());
    s.Passe(500);
    for (int k = 1; k < combien; ++k) { CHECK(s.Rejoindre(k)); s.Passe(700); }
    s.Passe(3500);
}

// 1. Ils arrivent alors que deux d'entre eux se touchent : personne n'est debout sur un autre, ni ne tombe du ciel.
void Naitre() {
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Vrai(s, false);
    s.Poser(0, {104, 60, 30}), s.Poser(1, {110, 60, 30}), s.Poser(2, {110.25f, 60, 30}), s.Poser(3, {104.2f, 60.1f, 30});
    Yeux yeux(s, kPcs);
    Venir(s, kPcs);
    CHECK(yeux.Tous("a la naissance", [](const Oeil& o) { return o.images > 60 && o.haut <= 60 + Silence() && o.pireHaut < 0.5f && !o.doubles; }));
    yeux.Zero();
    s.Passe(2000);
    CHECK(yeux.Tous("debout cote a cote", [](const Oeil& o) { return o.pireHaut < 0.1f && o.pire < 0.8f && !o.absent && !o.doubles; }));
    CHECK(s.Fautes("naitre"));
}
// 2. Une cote, un escalier, un toit ou il a grimpe, puis la rue.
void Etages() {
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Vrai(s, true);
    Yeux yeux(s, 2);
    Venir(s, 2);
    const auto aller = [&](int j, V3 ou, float cap, float allure, std::uint32_t duree) { s.Poser(j, ou), s.Joueur(j).cap = cap, s.Passe(1500), yeux.Zero(), s.P(j).marche = allure, s.Passe(duree), s.P(j).marche = 0; };
    const auto juste = [](const Oeil& o) { return o.haut <= 120 + Silence() && !o.absent && !o.doubles; };
    s.Poser(0, {80, 98, 30});
    aller(1, {70, 96, 30}, 0, 4, 9000);
    CHECK(s.Joueur(1).pos.z > 35.8f && yeux.Sur(1, "la cote", juste));
    aller(1, {40, 97, 30}, 0, 3, 6000);
    CHECK(s.Joueur(1).pos.z > 33 && yeux.Sur(1, "l'escalier", juste));
    // il grimpe : une seconde le long du mur, puis trois pas sur le toit
    s.Poser(0, {140, 75, 30}), s.Poser(1, {149.2f, 70, 30}), s.Joueur(1).cap = -1.5708f;
    s.Passe(2000);
    s.P(1).monde.Faire(s.Joueur(1), kGFranchir, 1300);
    for (int n = 0; n < 50; ++n) s.Joueur(1).pos.z += 0.085f, s.Passe(20);
    for (int n = 0; n < 15; ++n) s.Joueur(1).pos.x += 0.2f, s.Passe(20);
    CHECK(s.Joueur(1).pos.x > 151 && s.Joueur(1).pos.z > 33.5f);
    s.Passe(900);
    yeux.Zero();
    s.Passe(1500);
    CHECK(yeux.Sur(1, "sur le toit", [](const Oeil& o) { return o.pireHaut < 0.3f && o.pire < 0.6f && !o.absent && !o.doubles; }));
    // il traverse le toit et saute dans la rue
    s.P(1).marche = 4;
    s.Passe(6500);
    s.P(1).marche = 0;
    CHECK(s.Joueur(1).pos.x > 172 && s.Joueur(1).pos.z < 30.1f);
    s.Passe(900);
    yeux.Zero();
    s.Passe(1500);
    CHECK(yeux.Sur(1, "redescendu du toit", [](const Oeil& o) { return o.pireHaut < 0.3f && o.pire < 0.6f && !o.absent && !o.doubles; }));
    CHECK(s.Fautes("les etages"));
}
// 3. Marche, course, sprint, et des allures entre deux ; arret net, demi-tour, zigzag. Ni retard, ni patinage, ni bond.
void Allures(float tenue) {
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Vrai(s, false);
    for (auto& p : s.pc) p->monde.tenue = tenue;
    Yeux yeux(s, 2);
    Venir(s, 2);
    s.Poser(0, {95, 40, 30});
    for (const float v : {1.5f, 3.0f, 4.6f, 7.0f}) {
        s.Poser(1, {100, 30, 30}), s.Joueur(1).cap = 0;
        s.Passe(2500);
        yeux.Zero();
        const int poses = s.P(0).monde.poses;
        s.P(1).marche = v, s.Passe(3000);                               // tout droit
        s.Joueur(1).cap += 3.14159f, s.Passe(1500);                     // demi-tour
        s.P(1).marche = 0, s.Passe(1000);                               // arret net
        s.P(1).marche = v;
        for (int n = 0; n < 6; ++n) s.Joueur(1).cap += n % 2 ? -1.2f : 1.2f, s.Passe(400);  // zigzag
        s.P(1).marche = 0, s.Passe(1000);
        char quoi[60];
        std::snprintf(quoi, sizeof(quoi), "a %.1f m/s%s", v, tenue > 0 ? "" : ", sans la poussee");
        CHECK(yeux.Sur(1, quoi, [&](const Oeil& o) { return (tenue > 0 ? o.hors <= 300 + Silence() && o.pire < 0.5f + v * (0.12f + 0.002f * static_cast<float>(Silence())) : o.hors <= 900 + Silence()) && !o.absent && !o.doubles && !o.sautsDImage; }));
        CHECK(yeux.De(0, 1).somme / yeux.De(0, 1).images < (tenue > 0 ? 0.25f : 0.5f));
        if (tenue > 0) CHECK(s.P(0).monde.poses == poses);               // en marchant, jamais pose
        std::printf("  corps, %s : chez l'hote %.2f m en moyenne, %.2f au pire\n", quoi, yeux.De(0, 1).somme / yeux.De(0, 1).images, yeux.De(0, 1).pire);
    }
    CHECK(s.Fautes("les allures"));
}
// 4. Un pas de cote, une bousculade, un bond que ses pas ne rattrapent pas : referme en moins de trois dixiemes de seconde, une image de plus au pire.
void Decaler(float tenue, bool jamaisPose = false, bool sansPlace = false) {
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Vrai(s, false);
    for (auto& p : s.pc) p->monde.tenue = tenue;
#ifdef HNH_BANC_PLACE
    // La Soiree met en naissant la regle du banc (qui a encore sa « place d'avant ») : celle-ci vient apres, et la lui rend. Ici, personne ne l'a.
    auto& regle = hnh_online::tables::Essai().sansPlace;
    struct Rendre { decltype(regle) ou; std::remove_reference_t<decltype(regle)> avant; ~Rendre() { ou = avant; } } rendre{regle, regle};
    if (sansPlace) regle = +[](const Ref& r) { const Etre* e = g_m ? g_m->Lui(r) : nullptr; return e && !e->voiture && r.lo != Monde::moi; };
#endif
    if (jamaisPose && !sansPlace) for (auto& p : s.pc) p->monde.calculs = 1;  // un calcul d'animation attend a chaque image : la poser figerait le jeu, il ne reste que la poussee
    Yeux yeux(s, 2);
    Venir(s, 2);
    s.Poser(0, {95, 40, 30});
    for (const bool court : {false, true})
        for (const float d : {0.6f, 1.2f, 3.0f, 7.0f, 25.0f}) {
            if (jamaisPose && d > 5) continue;
            s.Poser(1, {100, 30, 30}), s.Joueur(1).cap = 0;
            s.Passe(2500);
            s.P(1).marche = court ? 5.0f : 0.0f;
            s.Passe(1500);
            for (Oeil& o : yeux.tous) o.seuil = court ? 0.45f : 0.3f;
            yeux.Zero();
            s.Joueur(1).pos.x += d;
            s.Passe(1500);
            s.P(1).marche = 0;
            char quoi[60];
            std::snprintf(quoi, sizeof(quoi), "decale de %.1f m, %s%s", d, court ? "en courant" : "arrete", tenue <= 0 ? ", sans la poussee" : sansPlace ? ", sans place d'avant" : jamaisPose ? ", jamais pose" : "");
            CHECK(yeux.Sur(1, quoi, [&](const Oeil& o) { return o.hors <= (tenue > 0 && !jamaisPose ? 340u : 1000u) + Silence() && !o.absent && !o.doubles; }));
        }
    CHECK(s.Fautes("decaler") && (!jamaisPose || !s.P(0).monde.poses));
    if (sansPlace) CHECK(s.P(0).lecture.posesNon > 0);  // la question a ete posee, et la reponse etait non : sinon cette scene ne prouve rien
}
#ifdef HNH_BANC_GESTES
namespace ge = hnh_online::gestes;
// 5. Un geste ne se perd que pour une vraie raison, et chaque perte dit la sienne.
void Raisons() {
    if (!pa::Montre(2)) return;
    const gestuelle::Memoires memoire(2);
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Vrai(s, false);
    Venir(s, 2);
    s.Poser(0, {95, 40, 30}), s.Poser(1, {100, 30, 30}), s.Joueur(1).cap = 0;
    s.Passe(3000);
    // un quart de tour sur place, et il grimpe aussitot : sa copie est encore de travers
    for (int n = 0; n < 6; ++n) {
        s.Joueur(1).cap += 1.7f;
        s.Passe(60);
        const gestuelle::Depuis d = gestuelle::Ici(s);
        gestuelle::Fait(s, 1, kGFranchir, 900);
        s.Passe(900);
        CHECK(gestuelle::Vus(s, 0, 1, kGFranchir, d) == 1);
        s.Passe(2000);
    }
    // il court, frappe, court encore : dix coups, presque tous vus
    int vus = 0;
    s.Joueur(1).cap = 0;
    for (int n = 0; n < 10; ++n) {
        s.P(1).marche = 5, s.Joueur(1).cap += 3.14159f, s.Passe(500);
        const gestuelle::Depuis d = gestuelle::Ici(s);
        gestuelle::Coup(s, 1, n % 2 ? kCrochet : kDirect);
        s.Passe(700);
        vus += gestuelle::Vus(s, 0, 1, kGPoing, d) >= 1;
    }
    s.P(1).marche = 0;
    s.Passe(2000);
    CHECK(vus >= 9);
    // il se releve d'une chute que personne n'a vue commencer : ce n'est pas un geste oublie
    const ge::Bilan avant = gestuelle::Bilan(s, 0);
    { const Soiree::Chez ici(s, 1); ge::Dire(const_cast<hnh_online::Contexte&>(s.P(1).partie.Ici()), ge::kChute, 0, 0, ge::kReleve); }
    s.Passe(500);
    CHECK(gestuelle::Bilan(s, 0).recus == avant.recus + 1 && gestuelle::Bilan(s, 0).oublies == avant.oublies && gestuelle::Bilan(s, 0).refuses == avant.refuses);
    const ge::Bilan& b = gestuelle::Bilan(s, 0);
    std::printf("  corps, les gestes : %u recus, %u montres, %u oublies, %u refuses\n", b.recus, b.montres, b.oublies, b.refuses);
    CHECK(b.montres * 100 >= b.recus * 85 && s.Fautes("les raisons"));
}
#endif
// 6. Au loin, le jeu simplifie sa copie : aucun ordre, et elle ne bouge plus. Il court de soixante a cent cinquante metres, et revient : un corps, toujours un seul.
void AuLoin() {
    const Lecture lecture(72);
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Vrai(s, false);
    for (auto& p : s.pc) p->monde.fige = [](Monde& m, std::uint64_t id) {
        const auto it = m.etres.find(id);
        return it != m.etres.end() && !it->second.voiture && id != Monde::moi && ve::Long(ve::Moins(it->second.pos, m.Moi().pos)) > g_simplifieA;
    };
    Yeux yeux(s, 2);
    Venir(s, 2);
    s.Poser(0, {100, 0, 30}), s.Poser(1, {100, 60, 30}), s.Joueur(1).cap = 0;
    s.Passe(4000);
    CHECK(yeux.Sur(1, "avant de courir", [](const Oeil& o) { return o.pire < 200; }));
    yeux.Zero();
    const std::uint64_t nes = s.P(0).monde.suivant;
    s.P(1).marche = 5;
    for (int tour = 0; tour < 2; ++tour) {
        s.Passe(18000);
        s.Joueur(1).cap += 3.14159f;
        s.Passe(18000);
        s.Joueur(1).cap += 3.14159f;
    }
    s.P(1).marche = 0;
    const int neufs = static_cast<int>(s.P(0).monde.suivant - nes);
    yeux.De(0, 1).Dire("il court au loin");
    std::printf("  corps, au loin : %d corps nes en 72 s\n", neufs);
    CHECK(yeux.Sur(1, "il court au loin", [](const Oeil& o) { return o.absence <= 60 && o.doubles <= 3 + static_cast<int>(Silence() / 15) && o.pire < 22 && o.somme / o.images < 7; }));
    CHECK(neufs <= 24);
    s.Passe(4000);
    CHECK(s.Pareil("revenu de loin") && s.Fautes("au loin"));
    s.Quitter(1), s.Quitter(0);
    s.Passe(5000);
    CHECK(s.Propre(0, "au loin") && s.Propre(1, "au loin"));
}
// Sa « place d'avant » manque (partage\poser-sur.md) : la poser arreterait le jeu, meme de dix centimetres. Il ne reste que la poussee, ou un corps neuf.
void SansPlace() {
#ifdef HNH_BANC_PLACE
    Decaler(1, true, true);
#endif
}
// Demande de « sieges » : un ami conduit a soixante metres, et le jeu range sa copie, plusieurs fois de suite. Elle s'y etait assise : elle revient au volant en
// six secondes au plus, chaque fois. La 1.16.1 attendait 2, 4, 8, puis 16 secondes, et sa voiture roulait sans personne.
void AuVolant() {
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Arrivent(s, 1);
    const V3 moi = s.Joueur(0).pos;
    s.P(1).monde.etres[21].pos = {moi.x + 60, moi.y, 30};
    s.P(1).monde.Monter(Monde::moi, 21, ve::kVolant);
    CHECK(s.Rejoindre(1));
    Monde& m = s.P(0).monde;
    const auto assis = [&] { const Etre* e = m.Lui(s.Vue(0).pantin[1]); return e && e->dans && e->siege == ve::kVolant; };
    CHECK(s.Jusque(8000, assis));
    std::uint32_t pire = 0;
    for (int k = 0; k < 5; ++k) {
        s.Passe(1000);
        m.etres.erase(s.Vue(0).pantin[1].lo);
        const std::uint32_t a = m.ms;
        s.Jusque(20000, assis);
        pire = std::max(pire, m.ms - a);
    }
    std::printf("  corps, au volant : revenu en %u ms au pire\n", pire);
    CHECK(pire <= 6000u + Silence());
    CHECK(s.Fautes("au volant"));
}
struct Scene { const char* nom; void (*f)(); };
const Scene kScenes[] = {
    {"naitre", Naitre}, {"etages", Etages}, {"allures", [] { Allures(1); }}, {"decaler", [] { Decaler(1); }},
#ifdef HNH_BANC_GESTES
    {"raisons", Raisons},
#endif
    {"loin", AuLoin}, {"petits pas", [] { Allures(0), Decaler(0); }}, {"jamais pose", [] { Decaler(1, true); }}, {"sans place", SansPlace}, {"au volant", AuVolant},
};
void Tout() {
    const char* seule = std::getenv("HNH_SCENE");
    // Le vrai jeu sait dire ou est le sol. Ce banc ne le savait pas : la recherche d'une place libre pour naitre n'y tournait jamais (relecture).
    const std::uint64_t leSol = shvi::sdk::EngineHash("GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD");
    Ajouts()[leSol] = [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
        const float sol = m.terrain ? m.terrain(shvi_u2f(a[0]), shvi_u2f(a[0] >> 32)) : 29.0f;
        if (shvi_u2f(a[1]) < sol) return;
        std::memcpy(reinterpret_cast<void*>(static_cast<std::uintptr_t>(a[2])), &sol, sizeof(sol));
        r[0] = 1;
    };
    for (const Scene& c : kScenes) {
        if (seule && std::string(c.nom) != seule) continue;
        const int avant = g_checks, rates = g_fail;
        c.f();
        std::printf("corps, %s : %d controles, %d rates\n", c.nom, g_checks - avant, g_fail - rates);
    }
    Ajouts().erase(leSol);
}
}  // namespace corps17
}  // namespace quatre
