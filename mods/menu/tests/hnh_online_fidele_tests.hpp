// HNH en ligne (1.17) : la voiture d'un ami est, chez moi, la ou elle est chez lui. Dans un jeu imite aussi dur que le vrai (partage\faux-jeu-voitures.md) :
//  - a plus de 28 m de moi, une vitesse ecrite se relit, mais la voiture n'avance pas, ne tombe pas, et rien ne la porte ;
//  - la route monte (un pont de huit metres) : une copie sans hauteur ni pente s'y voit ;
//  - deplacee de plus de cinq metres d'un coup avec un occupant simplifie, ou tournee au loin en prevenant ses occupants, le jeu s'arrete ;
//  - une voiture d'ici arrete celle qui arrive dedans, et deux voitures l'une dans l'autre, sans etre ecartees, sautent en l'air ;
//  - rien ne nait a moins de trois metres d'une voiture ou de quelqu'un.
// Compile aussi avec les voitures de la 1.16.1, et y echoue. Inclus apres hnh_online_quatre_tests.hpp.
#pragma once

namespace quatre {

// Plate, puis un pont : huit metres de plus en soixante metres, plat, et il redescend.
float Sol(float y) { return 30 + 8 * std::clamp((y - 180) / 60, 0.0f, 1.0f) - 8 * std::clamp((y - 400) / 60, 0.0f, 1.0f); }
struct Relief {
    std::map<std::uint64_t, V3> penche;      // tangage et roulis de chaque voiture, en radians
    std::map<std::uint64_t, float> volant;
    std::map<std::pair<std::uint64_t, std::uint64_t>, std::uint32_t> filtre;
    std::set<std::pair<std::uint64_t, std::uint64_t>> dites;
    std::set<std::uint64_t> connues;
    std::map<std::uint64_t, int> poses;      // combien de fois elle a ete posee d'un coup
    int bloquees = 0;
    std::uint32_t appel = 0;                 // le dernier appel du menu
};
std::map<const Monde*, Relief>& Reliefs() { static std::map<const Monde*, Relief> t; return t; }
constexpr float kDortM = 28;  // plus loin de moi, la physique du jeu dort
bool Emboitees(const Etre& a, const V3& la, const Etre& b) {  // la carrosserie de a, posee la, touche-t-elle celle de b ?
    const V3 d = ve::Moins(la, b.pos);
    const float devant = -std::sin(b.cap) * d.x + std::cos(b.cap) * d.y, cote = std::cos(b.cap) * d.x + std::sin(b.cap) * d.y;
    const bool travers = std::fabs(std::sin(a.cap - b.cap)) > 0.7f;
    return std::fabs(d.z) < 1.5f && std::fabs(devant) < (travers ? 3.2f : 4.4f) && std::fabs(cote) < (travers ? 3.2f : 1.8f);
}
void Terrain(Monde& m, std::uint32_t dt) {
    Heurter(m, dt);
    Relief& r = Reliefs()[&m];
    const float s = std::max(0.001f, static_cast<float>(dt) / 1000.0f);
    for (auto& [id, v] : m.etres) {
        if (!v.voiture || v.modele == kHelicoptere) continue;
        V3& p = r.penche[id];
        const bool mienne = m.DuJeu(m.Assis(id, ve::kVolant));
        const V3 la = ve::Plus(v.pos, ve::Fois(v.vit, s));
        const float pente = std::atan((Sol(la.y + 1.3f * std::cos(v.cap)) - Sol(la.y - 1.3f * std::cos(v.cap))) / 2.6f);
        if (v.aNous && r.connues.insert(id).second)
            for (const auto& [autre, x] : m.etres)
                if (autre != id && x.voiture && Emboitees(v, v.pos, x)) m.Faute("une voiture nait dans une autre : le jeu ne la finit jamais");
        if (mienne) { v.vit.z = (Sol(la.y) - v.pos.z) / s, p = {pente, 0, 0}; continue; }  // la vraie, sur sa route
        if (ve::Long(ve::Moins(v.pos, m.Moi().pos)) > kDortM) {                             // la vitesse se relit, la place ne change pas
            const V3 va = m.ms - v.lanceA > 300 ? ve::Fois(v.vit, std::max(0.0f, 1.0f - 2.0f * s)) : v.vit;
            v.pos = ve::Moins(v.pos, ve::Fois(va, s));
            continue;
        }
        if (v.aNous && !v.mort) for (const auto& [autre, x] : m.etres) {
            if (autre == id || !x.voiture || x.aNous || m.Assis(autre, ve::kVolant)) continue;
            const auto f = r.filtre.find({id, autre});
            if (f != r.filtre.end() && (m.ms - f->second <= dt + 5 || f->second >= r.appel)) continue;  // le menu ne passe plus : il ne peut rien redire
            if (Emboitees(v, v.pos, x)) {
                if (r.dites.insert({id, autre}).second) m.Faute("deux voitures sont l'une dans l'autre, sans etre ecartees : elles sautent en l'air");
            } else if (Emboitees(v, la, x)) { v.pos = ve::Moins(v.pos, ve::Fois(v.vit = {}, s)), ++r.bloquees; break; }
        }
        if (!v.aNous && ve::Long(v.vit) < 0.01f) continue;  // garee, d'ici
        const V3 vers = ve::Plus(v.pos, ve::Fois(v.vit, s));
        const float sol = Sol(vers.y) - vers.z > 1.5f ? 30.0f : Sol(vers.y);  // sous le pont : la route d'en bas
        if (vers.z <= sol + 0.02f) {
            v.vit.z = (sol - v.pos.z) / s;
            const float part = std::min(1.0f, s / 0.25f);
            p.x += (pente - p.x) * part, p.y -= p.y * part;
        } else v.vit.z -= 9.8f * s;
    }
}
const V3& Penchee(Monde& m, std::uint64_t id) { return Reliefs()[&m].penche[id]; }
constexpr const char* kPlus5 = "SET_ENTITY_COORDS_NO_OFFSET : plus de cinq metres d'un coup, et un occupant simplifie";
// Poser ecrit une « place d'avant » chez la voiture et chez chacun de ses occupants, sans controle. Simplifie, un personnage est suppose l'avoir perdue ; avec
// HNH_BANC_PLACE=garde, il la garde (partage\poser-sur.md).
bool PlaceGardee() { static const bool oui = [] { const char* v = std::getenv("HNH_BANC_PLACE"); return v && *v == 'g'; }(); return oui; }
bool SansSaPlace(Monde& m, std::uint64_t id) {
    const Ref r = m.De(id);
    const std::uint64_t a[2] = {r.lo, r.hi};
    const Etre* e = E(m, a);
    return !PlaceGardee() && e && !e->voiture && id != Monde::moi && TropLoin(m, *e, a);
}
bool UnSansPlace(Monde& m, std::uint64_t voiture) {
    bool oui = false;
    for (const auto& [id, x] : m.etres) oui = oui || (!x.voiture && x.dans == voiture && SansSaPlace(m, id));
    return oui;
}
struct JeuVrai {
    JeuDur dur;
    static std::uint64_t H(const char* n) { return shvi::sdk::EngineHash(n); }
    explicit JeuVrai(Soiree& s) : dur(s) {
        for (auto& p : s.pc) p->monde.severe = Terrain;
        Avant().push_back([](Monde& m, std::uint64_t, const std::uint64_t*) { Reliefs()[&m].appel = m.ms; });
        auto& t = Ajouts();
        t[H("SET_ENTITY_COORDS_NO_OFFSET")] = [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            Etre* e = E(m, a);
            if (!e || !e->voiture) return Fonctions().at(H("SET_ENTITY_COORDS_NO_OFFSET"))(m, a, r);
            Bouge(m, a);
            if (m.Moi().dans == a[0]) m.Faute("la voiture ou le joueur est assis est deplacee sous lui");
            else if (ve::Long(ve::Moins(Vec(a + 2), e->pos)) > 5 && Dedans(m, a[0], false)) {
                m.Faute("une voiture occupee est deplacee de plus de cinq metres d'un coup");
                if (Dedans(m, a[0], true)) m.ferme = kPlus5;
            }
            if (UnSansPlace(m, a[0])) m.ferme = "SET_ENTITY_COORDS_NO_OFFSET : une place d'avant manque";
            ++Reliefs()[&m].poses[a[0]];
            e->pos = Vec(a + 2);
        };
        t[H("SET_ENTITY_COORDS")] = [](Monde& m, const std::uint64_t*, std::uint64_t*) { m.Faute("SET_ENTITY_COORDS souleve une voiture de 81 cm"); };
        t[H("GET_ENTITY_ROTATION")] = [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            if (Etre* e = E(m, a)) Rend(r, V3{e->voiture ? Penchee(m, a[0]).x : 0, e->voiture ? Penchee(m, a[0]).y : 0, std::remainder(e->cap, 6.2831853f)});
        };
        t[H("GET_ENTITY_FORWARD_VECTOR")] = [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            if (Etre* e = E(m, a)) { const float x = e->voiture ? Penchee(m, a[0]).x : 0; Rend(r, V3{-std::sin(e->cap) * std::cos(x), std::cos(e->cap) * std::cos(x), std::sin(x)}); }
        };
        t[H("SET_ENTITY_ROTATION")] = [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            Bouge(m, a);
            Etre* e = E(m, a);
            if (!e) return;
            const V3 q = Vec(a + 2);
            e->cap = q.z;
            if (!e->voiture) return;
            e->vit = {}, Reliefs()[&m].penche[a[0]] = {q.x, q.y, 0};
            if (a[5] && ve::Long(ve::Moins(e->pos, m.Moi().pos)) > 45 && Dedans(m, a[0], true)) m.ferme = "SET_ENTITY_ROTATION : un occupant simplifie est prevenu";
        };
        t[H("SET_VEHICLE_STEER_BIAS")] = [](Monde& m, const std::uint64_t* a, std::uint64_t*) { Reliefs()[&m].volant[a[0]] = shvi_u2f(a[2]); };
        t[H("SET_ENTITY_NO_COLLISION_ENTITY")] = [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            Reliefs()[&m].filtre[{a[0], a[2]}] = Reliefs()[&m].filtre[{a[2], a[0]}] = m.ms;
            Fonctions().at(H("SET_ENTITY_NO_COLLISION_ENTITY"))(m, a, r);
        };
        g_delaiLoin = 1500;
        hnh_online::tables::Essai().simplifie = SimplifieAuLoin;
    }
    ~JeuVrai() {
        Ajouts().clear();
        Avant().clear();
        Reliefs().clear();
        hnh_online::tables::Essai() = {};
    }
};
// L'oeil : chez k, a chaque image, ou est la copie de la voiture de j ? A cote du chemin de la vraie, en trois dimensions, depuis 400 ms au plus : le trajet et
// le lissage du reseau ne sont pas un ecart. `trou` : le plus long moment de suite, en millisecondes, ou elle n'y etait pas.
struct Oeil {
    struct Point { std::uint32_t quand; V3 ou; float pente; };
    Soiree& s;
    int k, j;
    std::uint64_t vraie;
    float pres = 0.5f;
    std::deque<Point> chemin;
    std::uint32_t avant = 0, mal = 0, trou = 0, total = 0, bien = 0, absente = 0, manque = 0;
    float pire = 0, haut = 0, incline = 0, ecart = 0, retard = 0;
    Oeil(Soiree& soir, int chez, int qui, std::uint64_t laquelle) : s(soir), k(chez), j(qui), vraie(laquelle) {
        s.apres = [this](int qui) { if (qui == k) Regarder(); };
    }
    ~Oeil() { s.apres = nullptr; }
    void Zero() { avant = mal = trou = total = bien = absente = manque = 0, pire = haut = incline = 0; }
    void Regarder() {
        const std::uint32_t dt = avant ? s.cable.ms - avant : 0;
        avant = s.cable.ms;
        const Etre* v = SaCopie(s, k, j);
        if (!v) { absente += dt, manque = std::max(manque, absente); return; }
        absente = 0;
        float d = 1e9f, h = 0, i = 0;
        const float pente = Penchee(s.P(k).monde, s.Vue(k).vehicule[s.Vue(j).assis[j]].lo).x;
        const Etre& elle = s.P(j).monde.etres[vraie];      // et elle ne s'arrete pas entre deux de ses images : 40 ms de plus, a son allure
        const Point bout{s.cable.ms, ve::Plus(elle.pos, ve::Fois(elle.vit, 0.04f)), Penchee(s.P(j).monde, vraie).x};
        for (std::size_t x = 0; x < chemin.size(); ++x) {  // entre deux images de l'ami, sa voiture n'a pas saute : le segment compte
            const Point &a = chemin[x], &b = x + 1 < chemin.size() ? chemin[x + 1] : bout;
            const V3 ab = ve::Moins(b.ou, a.ou), av = ve::Moins(v->pos, a.ou);
            const float n2 = ab.x * ab.x + ab.y * ab.y + ab.z * ab.z, part = n2 > 1e-6f ? std::clamp((ab.x * av.x + ab.y * av.y + ab.z * av.z) / n2, 0.0f, 1.0f) : 0.0f;
            const V3 la = ve::Plus(a.ou, ve::Fois(ab, part));
            const float n = ve::Long(ve::Moins(la, v->pos));
            if (n < d) d = n, h = std::fabs(la.z - v->pos.z), i = std::fabs(a.pente + (b.pente - a.pente) * part - pente) * ve::kDeg, retard = static_cast<float>(s.cable.ms - a.quand);
        }
        ecart = d;
        total += dt, bien += d <= pres ? dt : 0;
        mal = d <= pres ? 0 : mal + dt;
        trou = std::max(trou, mal);
        pire = std::max(pire, d), haut = std::max(haut, h), incline = std::max(incline, i);
    }
    void Passe(std::uint32_t duree) {
        for (std::uint32_t t = 0; t < duree; ++t) {
            Monde& m = s.P(j).monde;
            chemin.push_back({s.cable.ms, m.etres[vraie].pos, Penchee(m, vraie).x});
            while (chemin.size() > 400) chemin.pop_front();
            s.Passe(1);
        }
    }
    void Dire(const char* ou) const {
        std::printf("  fidele, %s : a moins de %.1f m de sa vraie place %.1f %% du temps ; plus long trou %u ms ; pire %.1f m, %.2f m en hauteur, pente %.0f degres ; absente %u ms\n", ou,
                    static_cast<double>(pres), total ? 100.0 * bien / total : 0.0, trou, static_cast<double>(pire), static_cast<double>(haut), static_cast<double>(incline), manque);
    }
};
bool Ouvert(Soiree& s) {
    bool bon = true;
    for (int k = 0; k < kPcs; ++k) if (!s.P(k).monde.ferme.empty()) std::printf("  fidele : le jeu du joueur %d s'est arrete : %s\n", k + 1, s.P(k).monde.ferme.c_str()), bon = false;
    return bon;
}
void Fermer(Soiree& s, int combien, const char* ou) {
    CHECK(s.Fautes(ou) && Ouvert(s));
    for (int k = combien - 1; k >= 0; --k) s.Quitter(k);
    s.Passe(6000);
    for (int k = 0; k < combien; ++k) CHECK(s.Propre(k, ou));
}
// L'ami monte dans sa voiture, que personne d'autre n'a, au point `ou`, cap `cap`.
void SaVoitureA(Soiree& s, int j, std::uint64_t id, const V3& ou, float cap, std::uint32_t apres = 3000) {
    s.P(j).monde.Naitre(id, true, kVerte, ou, cap);
    ++s.P(j).debut;
    s.Poser(j, {ou.x - 1.6f, ou.y, ou.z});
    s.Passe(400);
    s.P(j).monde.Monter(Monde::moi, id, ve::kVolant);
    s.Passe(apres);
}

// Le premier refus de la partie coute un trou, mesure a part (PremierRefus). Ensuite, la copie du conducteur s'en va avant d'etre simplifiee : les autres essais
// commencent la.
void DejaRefuse([[maybe_unused]] Soiree& s) {
#ifdef HNH_VOITURES_1170
    if (!PlaceGardee()) for (int k = 0; k < kPcs; ++k) s.P(k).vehicules.refusVu = true;
#endif
}

// ================================================================== 1. au loin, et sur le pont
void AuLoinFidele(int combien, const Reseau& r, float allure, float pres) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuVrai vrai(s);
    Arrivent(s, combien);
    SaVoitureA(s, 1, 40, {104, 110, 30}, 0);
    DejaRefuse(s);
    const int chez = combien > 2 ? 2 : 0;
    CHECK(AuVolantChez(s, chez, 1));
    Brancher(s, r);
    Oeil o(s, chez, 1, 40);
    o.pres = pres;
    s.P(1).roule = allure;
    o.Passe(7000);                                   // tout droit, sur le pont
    s.P(1).vire = 0.5f, o.Passe(6283);               // demi-tour
    s.P(1).vire = 0, o.Passe(5000);
    s.P(1).roule = 0, o.Passe(3000);
    o.Dire((std::string(Combien(combien)) + ", il part a " + std::to_string(static_cast<int>(allure)) + " m/s sur le pont, perte " + std::to_string(r.perte)).c_str());
    CHECK(o.total > 15000 && o.bien >= o.total * 97 / 100 && o.trou <= 300);
    CHECK(o.haut <= pres && !o.manque);
    CHECK(o.ecart < 0.1f);                           // arretee : exactement a sa place
    Fermer(s, combien, "au loin");
}
// ================================================================== 2. de pres, la pente et les roues
void LePont() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuVrai vrai(s);
    Arrivent(s, 2);
    SaVoitureA(s, 1, 40, {104, 150, 30}, 0);
    s.Poser(0, {113, 205, Sol(205)});
    s.Passe(1500);
    Oeil o(s, 0, 1, 40);
    s.P(1).roule = 12;
    o.Passe(1500);
    o.Zero();
    o.Passe(6000);
    o.Dire("de pres, il monte sur le pont a 12 m/s");
    CHECK(o.bien >= o.total * 97 / 100 && o.trou <= 300 && o.haut < 0.3f && o.incline < 6);  // sa pente a un dixieme de seconde de retard : au pied du pont, cela se voit a peine
    // Un virage a gauche, puis tout droit : ses roues, chez moi.
    s.Poser(0, {104, s.P(1).monde.etres[40].pos.y + 14, 38});
    s.P(1).roule = 8, s.P(1).vire = 0.9f;
    o.Passe(1200);
    const auto roues = [&] { return Reliefs()[&s.P(0).monde].volant[s.Vue(0).vehicule[s.Vue(1).assis[1]].lo]; };
    const float gauche = roues();
    s.P(1).vire = 0;
    o.Passe(1200);
    const float droit = roues();
    std::printf("  fidele, les roues de l'ami, chez moi : %.2f dans le virage, %.2f tout droit\n", static_cast<double>(gauche), static_cast<double>(droit));
    CHECK(gauche > 0.25f && gauche < 0.75f && std::fabs(droit) < 0.05f);
    s.P(1).roule = 0;
    o.Passe(2000);
    Fermer(s, 2, "le pont");
}
// ================================================================== 3. il se tait, loin, et il reparle
void SilenceAuLoin(float allure, std::uint32_t duree) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuVrai vrai(s);
    Arrivent(s, 2);
    SaVoitureA(s, 1, 40, {104, 110, 30}, 0);
    DejaRefuse(s);
    Oeil o(s, 0, 1, 40);
    s.P(1).roule = allure;
    o.Passe(4000);
    s.cable.p[1].coupe = true;
    o.Passe(duree);
    s.cable.p[1].coupe = false;
    std::uint32_t retour = 0;
    for (std::uint32_t t = 1; t <= 15000 && !retour; ++t) { o.Passe(1); if (o.ecart < 0.5f && !o.absente) retour = t; }
    std::printf("  fidele, il se tait %u ms a %.0f m/s, loin de moi : a sa place %u ms apres avoir reparle\n", duree, static_cast<double>(allure), retour ? retour : 99999);
    CHECK(retour && retour <= 700);                  // le trajet, le lissage, et trois dixiemes de seconde
    o.Zero();
    o.Passe(2000);
    CHECK(o.trou <= 300 && (AuVolantChez(s, 0, 1) || !PlaceGardee()));  // au loin, elle peut rouler sans conducteur visible (PremierRefus)
    s.P(1).roule = 0;
    o.Passe(2000);
    Fermer(s, 2, "le silence");
}
// ================================================================== 4. la place est prise
// « encombre », de 19:08:55 a 19:10:23 le 31 decembre : une voiture garee, et une autre, d'ici, sur sa place. Elle attendait pour toujours.
void PlaceEncombree(bool garee) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuVrai vrai(s);
    Monde& m = s.P(0).monde;
    // Chez moi, une voiture sur sa place, une devant, une derriere, et trois passants : rien n'est libre sur son axe.
    std::uint64_t id = 60;
    for (const float d : {0.0f, 5.5f, -5.5f, 11.0f, -11.0f}) m.Naitre(id++, true, kRouge, {100, 500 + d, 30}, 0), ++s.P(0).debut;
    for (const float x : {-3.0f, 3.0f, 3.4f}) m.Naitre(id++, false, kPassant, {100 + x, 500 + x, 30}), ++s.P(0).debut;
    Arrivent(s, 2);
    SaVoitureA(s, 1, 40, {100, 500, 30}, 0, 1500);   // a quatre cents metres de moi : elle ne nait pas encore ici
    if (garee) {
        s.P(1).monde.Descendre(Monde::moi);
        s.Poser(1, {92, 500, 30});
        s.Passe(2500);
    }
    CHECK(!m.Voitures(kVerte));
    s.Poser(0, {112, 492, 30});                      // j'arrive
    std::uint32_t nee = 0, placee = 0;
    const auto copie = [&]() -> const Etre* { for (const auto& [n, e] : m.etres) if (e.voiture && e.modele == kVerte) return &e; return nullptr; };
    const V3 but{100, 500, 30};
    for (std::uint32_t t = 1; t <= 12000 && !placee; ++t) {
        s.Passe(1);
        const Etre* v = copie();
        if (v && !nee) nee = t;
        if (v && ve::Long(ve::Moins(v->pos, but)) < 0.5f) placee = t;
    }
    std::printf("  fidele, sa place est prise chez moi, %s : nee au bout de %u ms, a sa place au bout de %u ms\n", garee ? "elle est garee" : "il est au volant", nee ? nee : 99999, placee ? placee : 99999);
    CHECK(nee && nee <= 3000 && placee && placee <= 3500);
    s.Passe(4000);
    const Etre* v = copie();
    CHECK(v && ve::Long(ve::Moins(v->pos, but)) < 0.5f && m.Voitures(kVerte) == 1);
    CHECK(garee || AuVolantChez(s, 0, 1));
    CHECK(!m.Lignes("etape=encombre"));
    Fermer(s, 2, "la place prise");
}
// ================================================================== 5. une voiture qui n'existe que chez moi, sur sa route
void ObstacleDIci() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuVrai vrai(s);
    Monde& m = s.P(0).monde;
    m.Naitre(60, true, kRouge, {104, 135, 30}, 0), ++s.P(0).debut;
    Arrivent(s, 2);
    SaVoitureA(s, 1, 40, {104, 110, 30}, 0);
    s.Poser(0, {112, 138, 30});
    s.Passe(1500);
    Oeil o(s, 0, 1, 40);
    s.P(1).roule = 13;
    o.Passe(4000);
    o.Dire("de pres, une voiture qui n'existe que chez moi barre sa route");
    CHECK(o.trou <= 350 && o.ecart < 0.5f);
    s.P(1).roule = 0;
    o.Passe(2000);
    CHECK(ve::Long(ve::Moins(m.etres[60].pos, {104, 135, 30})) < 0.1f);
    Fermer(s, 2, "l'obstacle d'ici");
}
// ================================================================== 6. garee : la meme place pour tous, et elle y reste
void Garee(int combien) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuVrai vrai(s);
    Arrivent(s, combien);
    SaVoitureA(s, 1, 40, {104, 110, 30}, 0);
    s.P(1).roule = 14;
    s.Passe(8000);                                   // sur le pont, a cent metres des autres
    s.P(1).roule = 0;
    s.Passe(1500);
    s.P(1).monde.Descendre(Monde::moi);
    s.Passe(3000);
    const auto places = [&](const char* ou) {
        float pire = 0;
        const V3 la = s.P(1).monde.etres[40].pos;
        for (int k = 0; k < combien; ++k) {
            int n = 0;
            for (const auto& [id, e] : s.P(k).monde.etres) if (e.voiture && e.modele == kVerte) ++n, pire = std::max(pire, ve::Long(ve::Moins(e.pos, la)));
            CHECK(n == 1);
        }
        std::printf("  fidele, %s, garee, %s : les copies sont a %.2f m l'une de l'autre au pire\n", Combien(combien), ou, static_cast<double>(pire));
        return pire;
    };
    CHECK(places("a cent metres") < 0.3f);
    for (auto& [k, x] : Reliefs()) x.poses.clear();
    s.Passe(3000);
    int poses = 0;
    for (auto& [k, x] : Reliefs()) for (const auto& [id, n] : x.poses) poses += n;
    CHECK(poses <= 2);                               // elle dort : personne ne la repose a chaque image
    const V3 la = s.P(1).monde.etres[40].pos;
    s.Poser(0, {la.x + 6, la.y, Sol(la.y)});
    s.Passe(4000);
    CHECK(places("et de pres") < 0.3f);
    Fermer(s, combien, "garee");
}
// ================================================================== 7. j'y suis passager : elle roule, elle ne saute pas
void PassagerFidele() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuVrai vrai(s);
    Arrivent(s, 2);
    SaVoitureA(s, 1, 40, {104, 110, 30}, 0);
    s.Poser(0, {105.8f, 110.3f, 30});
    s.Passe(1500);
    s.Appuyer(0);
    s.Passe(3500);
    CHECK(s.Joueur(0).dans && s.Joueur(0).siege >= 0);
    Reliefs()[&s.P(0).monde].poses.clear();
    Oeil o(s, 0, 1, 40);
    o.pres = 3;
    s.P(1).roule = 20;
    o.Passe(9000);
    s.P(1).roule = 0;
    o.Passe(3000);
    o.Dire("j'y suis passager, a 20 m/s");
    CHECK(s.Joueur(0).dans && Reliefs()[&s.P(0).monde].poses[s.Joueur(0).dans] == 0 && o.ecart < 1.5f && o.trou <= 300);
    Fermer(s, 2, "le passager");
}
// ================================================================== 8. il me passe tout pres
void ToutPres(float cote) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuVrai vrai(s);
    Arrivent(s, 2);
    SaVoitureA(s, 1, 40, {104, 100, 30}, 0);
    s.Poser(0, {104 + cote, 150, 30});
    s.Passe(1500);
    Oeil o(s, 0, 1, 40);
    s.P(1).roule = 20;
    o.Passe(5000);
    char ou[80];
    std::snprintf(ou, sizeof(ou), "il me passe a %.1f m, a 20 m/s", static_cast<double>(cote));
    o.Dire(ou);
    CHECK(o.trou <= 300 && o.haut < 0.3f && !vrai.dur.De(0).chocs && !vrai.dur.De(0).projete);
    s.P(1).roule = 0;
    o.Passe(2000);
    Fermer(s, 2, "tout pres");
}
// ================================================================== 10. le jeu refuse la pose
// L'ami s'en va, et le jeu simplifie sa copie, assise au volant : la poser arreterait le jeu. Sa voiture continue pourtant : une autre, vide, la remplace, une fois.
// Puis il y revient quand je le rejoins, et au depart suivant il n'y a plus de trou du tout.
void PremierRefus() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuVrai vrai(s);
    Monde& m = s.P(0).monde;
    Arrivent(s, 2);
    SaVoitureA(s, 1, 40, {104, 110, 30}, 0);
    Oeil o(s, 0, 1, 40);
    o.pres = 1.5f;
    s.P(1).roule = 20;
    o.Passe(12000);
    const std::uint32_t premier = o.trou;
    o.Zero();
    o.Passe(5000);
    const bool vide = !s.Vue(0).pantin[1].lo;
    const std::uint32_t apres = o.trou;
    CHECK(o.bien >= o.total * 97 / 100 && !o.manque && vide == !PlaceGardee());
    s.P(1).roule = 0;
    o.Passe(1500);
    s.Poser(0, ve::Plus(s.Joueur(1).pos, {12, 4, 0}));  // je le rejoins
    o.Passe(5000);
    CHECK(AuVolantChez(s, 0, 1) && MemesPlaces(s, "je l'ai rejoint"));
    s.P(1).roule = 20;                                  // et il repart
    o.Zero();
    o.Passe(12000);
    std::printf("  fidele, sa copie est simplifiee au volant (%s) : un trou de %u ms, puis %u, et %u ms au depart suivant\n",
                PlaceGardee() ? "elle garde sa place d'avant" : "la poser arreterait le jeu", premier, apres, o.trou);
    CHECK(premier <= (PlaceGardee() ? 300u : 3000u) && apres <= 300 && o.trou <= 300 && o.bien >= o.total * 97 / 100);
    CHECK((m.Lignes("hnh_veh1170 etape=refus") == 1) == !PlaceGardee());
    s.P(1).roule = 0;
    o.Passe(2000);
    Fermer(s, 2, "le premier refus");
}
// ================================================================== 9. la regle des cinq metres, dans le jeu imite de tous les essais
// Trois ordres que la 1.17 ne donne jamais : le jeu imite les refuse tous les trois. Avec HNH_COPIE_POSEE=0, l'ancienne regle reste entiere.
void LaRegle() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s, 2);
    SaVoitureA(s, 1, 40, {104, 110, 30}, 0);
    CHECK(AuVolantChez(s, 0, 1) && s.Fautes("la regle"));
    {
        const Soiree::Chez chez(s, 0);
        Monde& m = s.P(0).monde;
        const Ref v = s.Vue(0).vehicule[s.Vue(1).assis[1]];
        const auto refuse = [&](float de) {
            const V3 la = m.etres[v.lo].pos;
            ve::Jeu("SET_ENTITY_COORDS_NO_OFFSET", v.lo, v.hi, ve::XY(V3{la.x, la.y + de, la.z}), la.z, false, false, false, -1.0f);
            m.etres[v.lo].pos = la;
            const bool oui = !m.fautes.empty();
            m.fautes.clear();
            return oui;
        };
        const char* reglage = std::getenv("HNH_COPIE_POSEE");
        const bool coupee = reglage && *reglage == '0';
        CHECK(refuse(5.5f));                                  // plus de cinq metres, avec quelqu'un dedans
        CHECK(refuse(4.5f) == coupee);                        // par petits pas : permis, sauf si la pose est coupee
        m.etres[Monde::moi].pos.x += 200;
        CHECK(refuse(0.1f) == (coupee || !PlaceGardee()));    // loin de moi, quelqu'un de simplifie dedans : meme d'un cheveu, sauf s'il garde sa place d'avant
        m.etres[Monde::moi].pos.x -= 200;
        m.Descendre(m.Assis(v.lo, ve::kVolant));
        CHECK(!refuse(4.5f) && !refuse(50));                  // vide : rien a craindre
        m.Monter(Monde::moi, v.lo, 0);
        CHECK(refuse(0.1f));                                  // celle ou je suis assis : jamais, meme d'un cheveu
        m.Descendre(Monde::moi);
        m.maVoiture = 0;
    }
    for (int k = 1; k >= 0; --k) s.Quitter(k);
    s.Passe(3000);
}
// ================================================================== 13. il me roule dessus
// Il va et vient sur la route ou je suis debout, et son menu, ou le mien, ou les deux, se taisent un quart de seconde, a tous les moments autour du choc. Chez lui,
// sa voiture m'est passee dessus : je perds de la vie, une fois. Quand elle passe a cote de moi, jamais.
void IlMeRouleDessus(float allure, float cote) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuVrai vrai(s);
    s.P(0).monde.passage = Passage::kTrous;  // mon menu se tait par un trou du script : plus rien n'est filtre, et le jeu imite le sait (Heurter)
    Arrivent(s, 2);
    const V3 la{400, 90, 30};
    const float loin = 12 + allure * 2.2f;
    s.Poser(0, {la.x, la.y + 4, la.z});
    SaVoitureA(s, 1, 40, {la.x - loin, la.y + cote, la.z}, -1.5707963f);  // vers l'est
    Etre& elle = s.P(1).monde.etres[40];
    int passages = 0, touche = 0, deux = 0;
    std::string rates;
    for (const int qui : {0, 1, 2, 3}) for (const float reste : {9.0f, 6.0f, 3.5f, 1.5f, 0.0f, -2.0f}) {
        if (!qui && reste < 9) continue;
        s.Poser(0, la), s.Joueur(0).sante = 400;
        s.Passe(300);
        const int avant = s.Joueur(0).sante, coups = s.P(0).monde.blessures;
        const float sens = elle.pos.x < la.x ? 1.0f : -1.0f;
        std::uint32_t tu = 0;
        s.P(1).roule = allure;
        for (int t = 0; t < 20000 && (elle.pos.x - la.x) * sens < loin; ++t) {
            const float nez = (la.x - elle.pos.x) * sens - 2.3f;  // de son pare-chocs a moi
            if (qui && !tu && nez < reste * std::max(1.0f, allure / 12)) { tu = s.cable.ms; if (qui & 2) s.P(0).monde.Trou(250); }
            s.P(1).muet = tu && s.cable.ms - tu < 250 && (qui & 1);
            s.Passe(1);
        }
        s.P(1).muet = false, s.P(1).roule = 0;
        s.Passe(700);
        const int perdu = avant - s.Joueur(0).sante, fois = s.P(0).monde.blessures - coups;
        ++passages, touche += perdu > 0, deux += fois > 1;
        if (cote < 1.05f ? perdu <= 0 || fois != 1 : perdu || fois)
            rates += " [" + std::string(qui == 0 ? "personne ne se tait" : qui == 1 ? "lui" : qui == 2 ? "moi" : "les deux") + " a " + std::to_string(static_cast<int>(reste * std::max(1.0f, allure / 12))) + " m : " + std::to_string(perdu) + " en " + std::to_string(fois) + "]";
        elle.cap += 3.1415927f;  // demi-tour
        s.Passe(600);
    }
    std::printf("  fidele, il me roule dessus a %.0f m/s, a %.1f m de l'axe : touche %d fois sur %d%s%s\n", static_cast<double>(allure), static_cast<double>(cote), touche, passages, rates.empty() ? "" : " ; faux :", rates.c_str());
    CHECK(rates.empty() && !deux);
    s.Joueur(0).sante = 200;
    Fermer(s, 2, "il me roule dessus");
}

// ================================================================== 12. le calcul seul
// Une pose de cent millisecondes, avancee de son age : la place, le cap, et l'inclinaison. Une rotation folle (un choc) ne l'emporte pas.
void AvanceDeSonAge() {
#ifdef HNH_VOITURES_1170
    HnhVehicule e{};
    e.pos[0] = 100, e.pos[1] = 200, e.pos[2] = 30, e.vitesse[1] = 20, e.orientation[3] = 1;
    e.rotation[1] = 1.0f;  // il se couche a droite, d'un radian par seconde, cap au nord
    const auto roulis = [&](std::uint32_t age) { const auto b = ve::Viser(e, age, false); return ve::EnAngles({b.quat[0], b.quat[1], b.quat[2], b.quat[3]}); };
    CHECK(std::fabs(roulis(100).y - 0.1f) < 0.002f && std::fabs(roulis(100).x) < 0.002f && std::fabs(roulis(100).z) < 0.002f && std::fabs(roulis(0).y) < 1e-4f);
    CHECK(std::fabs(ve::Viser(e, 100, false).pos[1] - 202) < 0.01f);
    e.rotation[1] = -2.5f;  // plus vite qu'aucun virage : bornee
    CHECK(std::fabs(roulis(100).y + 0.15f) < 0.002f);
    e.rotation[1] = 12;
    CHECK(std::fabs(roulis(100).y) < 1e-4f);
    e.rotation[1] = 0, e.rotation[0] = 0.5f;  // le nez se leve
    CHECK(std::fabs(roulis(100).x - 0.05f) < 0.002f);
#endif
}

// ================================================================== 11. partir, un ami a deux cents metres
// Son corps est simplifie : DELETE_PED ne ferait rien, il est donc rendu au jeu, qui le range en 0,8 s. La fin de partie ne le voit parti que quand le script de
// l'histoire repasse. Quel que soit l'instant du depart, et meme si le plus long trou tombe au pire moment, elle finit seule, et il ne reste rien.
void PartirAuLoin() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    for (int k : {0, 1}) s.P(k).monde.passage = Passage::kTrous;
    Arrivent(s, 2);
    const V3 ici = s.Joueur(1).pos;
    constexpr int kFois = 24;
    int moins[2] = {99999, 99999}, plus[2] = {}, tard[2] = {};
    for (int n = 0; n < kFois; ++n) {
        const int pire = n % 2;  // une fois sur deux, huit cents millisecondes sans aucun droit, juste avant que le jeu ait fini de ranger
        s.Poser(1, ve::Plus(ici, {0, 204, 0}));
        s.Passe(1500 + 37 * n);
        s.Quitter(1);
        int fin = 0;
        for (int t = 1; t <= 8000 && !fin; ++t) {
            if (pire && t == 600) s.P(1).monde.Trou(800);
            s.Passe(1);
            if (!s.P(1).partie.AFinir()) fin = t;
        }
        if (!fin) fin = 99999;
        moins[pire] = std::min(moins[pire], fin), plus[pire] = std::max(plus[pire], fin), tard[pire] += fin > 1200;
        CHECK(s.Propre(1, "parti, un ami au loin"));
        s.Poser(1, ici);
        CHECK(s.Rejoindre(1));
        s.Passe(3500);
        CHECK(s.Pareil("revenu") && s.Fautes("partir, un ami au loin"));
    }
    std::printf("  fidele, il part, un ami a 204 m, script a trous : la partie finit seule en %d a %d ms, %d fois sur %d en plus de 1200 ; un trou de 800 ms au pire moment : %d a %d ms, %d fois sur %d\n",
                moins[0], plus[0], tard[0], kFois / 2, moins[1], plus[1], tard[1], kFois / 2);
    CHECK(plus[0] <= 2600 && plus[1] <= 2600);  // un trou, le rangement, un trou
    CHECK(tard[1] > 0);                         // l'essai atteint bien le cas ou 1200 ms ne suffisent pas
    for (int k = 1; k >= 0; --k) s.Quitter(k);
    s.Passe(3000);
}
void Fidele1170() {
    const auto avant = shvi::api();
    const shvi_api jeu = Interface();
    shvi::api() = &jeu;
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", "1");
    const char* quoi = std::getenv("HNH_FIDELE");     // un seul morceau : HNH_FIDELE=4
    const auto veut = [quoi](int n) { return !quoi || std::atoi(quoi) == n; };
    if (veut(1)) AuLoinFidele(2, kBon, 25, 0.5f), AuLoinFidele(3, kBon, 40, 0.8f), AuLoinFidele(2, kMauvais, 25, 1.5f);
    if (veut(2)) LePont();
    if (veut(3)) SilenceAuLoin(25, 2000), SilenceAuLoin(15, 3200);
    if (veut(4)) PlaceEncombree(true), PlaceEncombree(false);
    if (veut(5)) ObstacleDIci();
    if (veut(6)) Garee(2), Garee(3);
    if (veut(7)) PassagerFidele();
    if (veut(8)) ToutPres(2.4f), ToutPres(-3.0f);
    if (veut(9)) LaRegle();
    if (veut(10)) PremierRefus();
    if (veut(11)) PartirAuLoin();
    if (veut(12)) AvanceDeSonAge();
    if (veut(13)) for (const float v : {12.0f, 25.0f, 38.0f}) IlMeRouleDessus(v, 0), IlMeRouleDessus(v, 0.7f), IlMeRouleDessus(v, 1.6f);
    shvi::api() = avant;
}
}  // namespace quatre
