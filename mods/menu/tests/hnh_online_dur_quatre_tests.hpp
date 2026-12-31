// SPDX-License-Identifier: GPL-3.0-or-later
// 1.17 : le jeu dur. Nos essais passaient tous, et la vraie partie du 31 decembre au soir (18:17 a 18:53) montrait des voitures a 185 m de leur place : le jeu
// imite pardonnait trop. Chaque regle ici a sa preuve, dans le journal de l'hote (partie-1817) ou dans les recettes de VI:MP (partage\recettes-*.md).
//
// Inclus par hnh_online_quatre_tests.hpp, dans l'espace de noms quatre. Eteint par defaut : seul un monde a qui l'on donne un `Dur` suit ces regles
// (Durcir), et les fonctions d'ici ne passent devant les autres qu'entre InstallerDur() et RetirerDur(). Aucune suite d'avant ne change.
#pragma once

struct Dur {
    // 18:25:14 « conduite_ms=8056 pres_ms=0 perdue_ms=0 pire_dm=1795 » : la vitesse ecrite est relue, et la voiture ne bouge pas. VI:MP : au-dela de 30 m environ.
    float portee = 28;
    // 18:52:26 « conduite_ms=10012 perdue_ms=9564 pire_dm=7956 » : bien plus loin, la vitesse elle-meme est perdue.
    float sourd = 190;
    std::uint32_t volantsA = 0xFFFFFFFFu;                         // qui tient chaque volant, a cette image
    std::unordered_map<std::uint64_t, std::uint64_t> volants;
    std::map<std::uint64_t, std::uint32_t> glisse;                // un passager devant un volant vide : depuis quand
    struct Poussee { std::uint32_t quand = 0; std::uint64_t voiture = 0, chauffeur = 0; };
    std::vector<Poussee> poussees;                               // une voiture qu'un vrai conducteur d'ici tient, et que le menu pousse quand meme
    std::set<std::uint64_t> sansSol;
    std::set<std::uint64_t> tombees;                              // passees sous la carte
    // Mon geste d'entree vient d'etre coupe ; la pose qui suit laisse le jeu « en train d'arracher » (18:21:17.921, 48 ms apres la pose).
    std::uint32_t coupeA = 0, arracheA = 0;
    int gestesCoupes = 0, figees = 0, butees = 0, restes = 0, glissades = 0, poses = 0, grandesPoses = 0, tropVite = 0, tournees = 0;
    // Ce qui coupe la foule a la source (partage\faux-jeu-population.md, lu dans le programme) : sans cela, un invite recree tout, densites nulles ou pas. Chaque
    // valeur reste jusqu'a la suivante, meme apres la partie : Rendue() doit etre vrai quand elle est finie.
    struct Boite { int script = 0; V3 a, b; };
    std::array<float, 2> plafond{1, 1};  // les voitures qui roulent, les garees
    std::set<int> routes;                // une inscription par script, cinq au plus
    std::vector<Boite> boites;           // cinquante-six au plus
    bool bateaux = true;
    std::function<void()> purger;        // fermer la route retire d'un coup la circulation deja la
    int recreees = 0, images = 0;
    std::map<std::string, int> fautes;   // toutes : le faux jeu, lui, n'en garde que quarante
    std::map<std::string, std::uint32_t> premiere;  // et l'heure de la premiere de chaque sorte, a l'horloge de ce PC
    bool Roulent() const { return plafond[0] > 0.02f && routes.empty(); }
    bool Garees(const V3& p) const {
        return plafond[1] > 0.02f && std::none_of(boites.begin(), boites.end(), [&p](const Boite& b) { return p.x >= b.a.x && p.x <= b.b.x && p.y >= b.a.y && p.y <= b.b.y && p.z >= b.a.z && p.z <= b.b.z; });
    }
    bool Rendue() const { return plafond[0] == 1 && plafond[1] == 1 && routes.empty() && boites.empty() && bateaux; }
};
// Ce que le menu a demande au jeu et que ce jeu imite n'a pas : il croit alors que le vrai ne l'a pas non plus, et se passe de ce qui en depend. Dit a la fin.
std::map<std::uint64_t, int>& Manquantes() { static std::map<std::uint64_t, int> t; return t; }

// ------------------------------------------------------------------ le relief : le meme pour tous, comme la vraie carte
// Une rue plate a 10 m ; vers le nord, une cote de 100 m a 12 %, un pont de 100 m dont le dessous est vide, et une descente ; plus loin, un parking a etages
// (3,2 m par etage) et ses deux rampes ; a l'ouest, la mer.
constexpr float kPlat = 10, kMer = 8, kCote = -300;
template <class F> void Niveaux(float x, float y, F&& f) {
    f(x < kCote ? std::max(kMer - 4, kPlat + (x - kCote) * 0.2f) : kPlat);  // la plage descend, puis le fond
    if (std::fabs(x) <= 9 && y >= 60 && y <= 360) f(kPlat + 12 * std::min({1.0f, (y - 60) / 100, (360 - y) / 100}));
    if (y >= 400 && y <= 408 && x >= 35 && x < 60) f(kPlat + 3.2f * (x - 35) / 25);                 // la premiere rampe
    if (x >= 60 && x <= 120 && y >= 400 && y <= 450) {
        // La seconde, dans le parking, raccordee en biais sur huit metres : une marche de 77 cm donnait 48 m/s vers le haut a la vraie voiture.
        if (x >= 92 && y < 425) f(kPlat + 3.2f + 3.2f * (y - 400) / 25 * std::min(1.0f, (x - 92) / 8));
        else f(kPlat + 3.2f);
        if (y >= 425) f(kPlat + 6.4f);
    }
}
constexpr float kMarche = 1.2f;  // ce qu'un etre peut avoir de sol au-dessus de lui et y remonter ; plus bas, il passe dessous
float Sol(float x, float y, float z) {
    float s = -1e9f;
    Niveaux(x, y, [&](float n) { if (n <= z + kMarche && n > s) s = n; });
    return s;
}
float SolPres(float x, float y, float z) {  // l'etage le plus proche de cette hauteur : la ou le jeu pose ce qu'il cree
    float s = kPlat, d = 1e9f;
    Niveaux(x, y, [&](float n) { if (std::fabs(n - z) < d) d = std::fabs(n - z), s = n; });
    return s;
}
void Pencher(Etre& e) {  // la voiture epouse la pente
    const float fx = -std::sin(e.cap), fy = std::cos(e.cap);
    const auto h = [&e](float x, float y) { const float n = Sol(x, y, e.pos.z); return std::fabs(n - e.pos.z) < kMarche ? n : e.pos.z; };
    e.tangage = std::atan((h(e.pos.x + fx * 1.5f, e.pos.y + fy * 1.5f) - h(e.pos.x - fx * 1.5f, e.pos.y - fy * 1.5f)) / 3);
    e.roulis = -std::atan((h(e.pos.x + fy * 0.8f, e.pos.y - fx * 0.8f) - h(e.pos.x - fy * 0.8f, e.pos.y + fx * 0.8f)) / 1.6f);
}
float APlat(const V3& a, const V3& b) { return std::hypot(a.x - b.x, a.y - b.y); }

// La ou l'on se tient pour ouvrir la portiere de cette place : le volant et la place 1 a gauche, les autres a droite ; l'arriere, un metre plus loin.
V3 Portiere(const Etre& v, int siege) {
    const float cote = siege == ve::kVolant || siege == 1 ? -1.7f : 1.7f, long_ = siege == ve::kVolant || !siege ? 0.2f : -0.9f;
    return {v.pos.x + std::cos(v.cap) * cote - std::sin(v.cap) * long_, v.pos.y + std::sin(v.cap) * cote + std::cos(v.cap) * long_, v.pos.z};
}
// Cette voiture, pendant cette image.
void RoulerDur(Monde& m, std::uint64_t id, Etre& e, std::uint32_t image, float s) {
    Dur& d = *m.dur;
    if (d.volantsA != m.ms) {
        d.volantsA = m.ms, d.volants.clear();
        for (const auto& [qui, x] : m.etres) if (x.dans && x.siege == ve::kVolant) d.volants[x.dans] = qui;
    }
    const auto pilote = d.volants.find(id);
    const bool vraiPilote = pilote != d.volants.end() && m.DuJeu(pilote->second);  // le joueur de ce PC, ou le jeu lui-meme : elle roule pour de bon
    if (e.feuA && static_cast<std::int32_t>(m.ms - e.feuA) >= 0) m.Exploser(id);
    if (!vraiPilote) {
        const float loin = ve::Long(ve::Moins(e.pos, m.Moi().pos));
        if (loin > d.portee) {  // pas de physique la-bas : ni mouvement, ni poids, ni sol ; la vitesse ecrite se relit
            if (loin > d.sourd) e.vit = {};
            d.figees += ve::Long(e.vit) > 1;
            return;
        }
        if (m.ms - e.lanceA > 300) { const float f = std::max(0.0f, 1.0f - 2.0f * s); e.lacet = 0, e.vit.x *= f, e.vit.y *= f; }  // personne ne la pousse : elle s'arrete
    }
    e.cap += e.lacet * s;
    if (const float n = ve::Long(e.vit); n > 8 && !m.Moi().dans) {
        const V3 v = ve::Moins(m.Moi().pos, e.pos);
        const float devant = ve::Scalaire(v, e.vit) / n;
        m.renverses += devant > 0 && devant < n * s + 1 && ve::Long(ve::Moins(v, ve::Fois(e.vit, devant / n))) < 1.2f;
    }
    if (m.renverser) m.Renverser(id, e, image, s);
    m.Percuter(id, e, image, s);
    // La circulation de ce PC arrete une copie : le contact est vrai, sauf si le menu les ecarte l'une de l'autre a cette image.
    const float allure = std::hypot(e.vit.x, e.vit.y);
    if (!vraiPilote && e.aNous && allure > 0.5f)
        for (const auto& [autre, o] : m.etres) {
            if (!o.voiture || autre == id || o.mort || std::fabs(o.pos.z - e.pos.z) > 1.8f) continue;
            const V3 v = ve::Moins(o.pos, e.pos);
            const float devant = (v.x * e.vit.x + v.y * e.vit.y) / allure, cote = std::fabs(v.x * e.vit.y - v.y * e.vit.x) / allure;
            if (devant <= 0 || devant > 4.6f + allure * s || cote > 1.8f) continue;
            const auto a = m.ecartes.find({id, autre}), b = m.ecartes.find({autre, id});
            if ((a != m.ecartes.end() && a->second == image) || (b != m.ecartes.end() && b->second == image)) continue;
            e.vit.x = e.vit.y = 0, ++d.butees;
            break;
        }
    const V3 avant = e.pos;
    e.pos.x += e.vit.x * s, e.pos.y += e.vit.y * s;
    if (std::getenv("HNH_TOMBEES") && Sol(avant.x, avant.y, avant.z) < -1e8f && d.sansSol.insert(id).second)
        std::printf("   ~ sans sol : la voiture %llu en %.1f %.1f %.2f, vitesse %.1f %.1f %.1f, nee il y a %u ms, lancee il y a %u ms, %s\n", static_cast<unsigned long long>(id), avant.x, avant.y, avant.z, e.vit.x, e.vit.y, e.vit.z, m.ms - e.neeA, m.ms - e.lanceA, vraiPilote ? "conduite par le jeu" : "sans pilote d'ici");
    if (e.modele == kBateau) {  // il flotte ; a terre, il ne va nulle part
        if (e.pos.x > kCote - 12) e.pos.x = avant.x, e.pos.y = avant.y, e.vit = {};
        e.pos.z = kMer, e.vit.z = 0;
        return;
    }
    if (e.modele == kHelicoptere) {
        if (!vraiPilote) e.vit.z -= 9.8f * s;
        e.pos.z += e.vit.z * s;
        if (const float sol = Sol(e.pos.x, e.pos.y, e.pos.z); e.pos.z < sol) e.pos.z = sol, e.vit.z = std::max(0.0f, e.vit.z);
        return;
    }
    const float solAvant = Sol(avant.x, avant.y, avant.z), sol = Sol(e.pos.x, e.pos.y, avant.z);
    if (avant.z - solAvant < 0.25f && e.vit.z < 2.5f + 0.2f * allure && sol > avant.z - 0.6f) {  // sur ses roues
        e.pos.z = sol, e.vit.z = s > 0 ? (sol - avant.z) / s : 0;
        Pencher(e);
    } else {  // en l'air : elle tombe
        e.vit.z -= 9.8f * s, e.pos.z = avant.z + e.vit.z * s;
        if (e.pos.z <= sol) e.pos.z = sol, e.vit.z = 0, Pencher(e);
        if (e.pos.z < -60) {
            if (d.tombees.insert(id).second && std::getenv("HNH_TOMBEES")) std::printf("   ~ tombe : la voiture %llu (modele %llX, %s), en %.1f %.1f, de %.1f m\n", static_cast<unsigned long long>(id), static_cast<unsigned long long>(e.modele), e.aNous ? "a nous" : "au jeu", e.pos.x, e.pos.y, avant.z);
            e.pos.z = -60, e.vit = {};
        }
    }
}
// Quelqu'un a pied : le sol le porte, sauf une copie trop loin de moi, qui reste a la hauteur ou elle est.
void MarcherDur(Monde& m, std::uint64_t id, Etre& e, float s) {
    if (e.enLAir || e.dans) return;
    if (id != Monde::moi && e.aNous && ve::Long(ve::Moins(e.pos, m.Moi().pos)) > m.dur->portee) return;
    const float sol = Sol(e.pos.x, e.pos.y, e.pos.z);
    e.pos.z = e.pos.z - sol < 0.3f ? sol : std::max({sol, e.pos.z - 6 * s, -60.0f});
}
// Ces fautes-la arretent le vrai jeu : ce PC n'a plus ni image, ni message.
bool FermerDur(const std::string& f) {
    for (const char* mot : {"le vrai jeu s'arrete", "une place d'avant manque", "le jeu s'arrete", "cette copie est trop loin", "le vrai jeu se fige"}) if (f.find(mot) != std::string::npos) return true;
    return false;
}
// Apres chaque passage du menu : ses fautes sont comptees, et celles qui arretent le vrai jeu arretent celui-ci.
void Ramasser(Monde& m) {
    if (!m.dur) return;
    for (const std::string& f : m.fautes) {
        ++m.dur->fautes[f], m.dur->premiere.emplace(f, m.ms);
        if (m.ferme.empty() && FermerDur(f)) m.ferme = f;
    }
    m.fautes.clear();
}
// A chaque image, avant que les voitures avancent (Monde::severe).
void ImageDure(Monde& m, std::uint32_t dt) {
    Dur& d = *m.dur;
    Ramasser(m);
    ++d.images;
    // partage\faux-jeu-sieges.md. Regle 2 : mon geste coupe, puis moi pose, et le jeu dit que j'arrache le conducteur.
    if (d.arracheA && static_cast<std::int32_t>(m.ms - d.arracheA) >= 0) {
        d.arracheA = 0;
        if (m.Moi().dans && !m.Moi().arracheA) m.Moi().arracheA = m.ms ? m.ms : 1, ++m.arrachages;
    }
    for (auto& [id, e] : m.etres) if (!e.voiture) {
        // Regle 4 : un geste qui joue fait avancer le corps, quinze centimetres par seconde ; bloque contre la portiere, il ne bouge plus. Loin de sa portiere, il y
        // marche d'abord (la meme tache, « du premier pas au siege ») : le geste ne commence qu'une fois arrive.
        if (const auto v = m.etres.find(e.approche); e.approche && !e.dans && v != m.etres.end() && static_cast<std::int32_t>(e.entreA - m.ms) < 5000) {
            const V3 porte = Portiere(v->second, e.versSiege), pas = ve::Moins({porte.x, porte.y, e.pos.z}, e.pos), vers = ve::Moins(v->second.pos, e.pos);
            const float loin = ve::Long(pas), avance = 0.0016f * static_cast<float>(dt);
            const bool entre = loin < 1.5f && ve::Long(vers) < 1.4f;  // la portiere passee, il ne revient pas sur ses pas
            if (loin > 0.6f && !entre) e.pos = ve::Plus(e.pos, ve::Fois(pas, std::min(1.0f, avance / loin))), e.entreA += dt;
            else if (ve::Long(vers) > 0.4f) e.pos = ve::Plus(e.pos, ve::Fois(vers, 0.00015f * static_cast<float>(dt) / ve::Long(vers)));
        }
        // Regle 3 (supposee) : une copie ne descend pas d'une voiture qui roule, l'ordre attend qu'elle s'arrete ; elle en saute, si l'ordre le dit.
        if (const auto v = m.etres.find(e.dans); e.aNous && e.sortA && !e.saute && e.dans && v != m.etres.end() && ve::Long(v->second.vit) > 1) e.sortA += dt;
    }
    std::set<std::uint64_t> devant, volant;
    for (auto& [id, e] : m.etres) {
        if (e.voiture) continue;
        if (e.approche) {  // partage\recettes-sieges.md : la portiere d'une voiture qui roule ne s'ouvre pas, il reste sur la route
            const auto v = m.etres.find(e.approche);
            if (v == m.etres.end() || ve::Long(v->second.vit) > 1.2f) ++d.restes, ++m.refusees, e.approche = 0, e.entreA = 0;
        }
        if (e.dans && e.siege == ve::kVolant) volant.insert(e.dans);
        if (e.dans && !e.siege && !e.mort && !e.sortA) devant.insert(e.dans);
    }
    // Un passager seul glisse vers le volant vide au bout de 1,3 a 1,6 s (VI:MP).
    for (auto i = d.glisse.begin(); i != d.glisse.end();) i = devant.count(i->first) && !volant.count(i->first) ? std::next(i) : d.glisse.erase(i);
    for (const std::uint64_t v : devant) {
        if (volant.count(v) || !m.etres.count(v)) continue;
        const std::uint32_t depuis = d.glisse.emplace(v, m.ms).first->second;
        if (m.ms - depuis < 1500) continue;
        if (const std::uint64_t qui = m.Assis(v, 0)) m.etres[qui].siege = ve::kVolant, m.etres[qui].assisA = m.ms, ++d.glissades;
        d.glisse.erase(v);
    }
}

// ------------------------------------------------------------------ les fonctions du jeu qui changent
void InstallerDur() {
    auto& t = Ajouts();
    const auto n = [&t](const char* nom, Fait q) { t[shvi::sdk::EngineHash(nom)] = q; };
    // une fonction que le menu peut appeler par son nom, ou par son seul numero
    const auto deux = [&t, &n](const char* nom, std::uint64_t numero, Fait q) {
        char b[24];
        n(nom, q), t[numero] = q;
        std::snprintf(b, sizeof(b), "_0x%016llX", static_cast<unsigned long long>(numero)), n(b, q);
        std::snprintf(b, sizeof(b), "0x%016llX", static_cast<unsigned long long>(numero)), n(b, q);
    };
    n("GET_ENTITY_ROTATION", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (const Etre* e = E(m, a)) Rend(r, V3{e->tangage, e->roulis, std::remainder(e->cap, 6.2831853f)}); });
    n("GET_ENTITY_FORWARD_VECTOR", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (const Etre* e = E(m, a)) Rend(r, ve::Devant(ve::DesAngles({e->tangage, e->roulis, e->cap}))); });
    n("SET_ENTITY_ROTATION", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        Bouge(m, a);
        Etre* e = E(m, a);
        if (!e) return;
        const V3 v = Vec(a + 2);
        // Lu, jamais vu en partie (faux-jeu-voitures.md, regle 7) : compte et dit, sans arreter le jeu. La 1.16.1 l'a fait des heures, a 185 m, sans tomber.
        if (m.dur && e->voiture && a[5] && ve::Long(ve::Moins(e->pos, m.Moi().pos)) > 45 && Dedans(m, a[0], true)) ++m.dur->tournees;
        e->cap = v.z;
        if (e->voiture) e->tangage = v.x, e->roulis = v.y, e->vit = {};  // tourner une voiture la remet a la vitesse du sol : zero
    });
    // La regle des cinq metres (jamais plus d'un coup avec quelqu'un dedans, jamais moi) est dans hnh_online_quatre_tests.hpp, pour toutes les suites. Ici, on compte.
    n("SET_ENTITY_COORDS_NO_OFFSET", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
        if (const Etre* e = E(m, a); e && e->voiture && m.dur) ++m.dur->poses, m.dur->grandesPoses += ve::Long(ve::Moins(Vec(a + 2), e->pos)) > 5 && Dedans(m, a[0], false);
        Fonctions().at(shvi::sdk::EngineHash("SET_ENTITY_COORDS_NO_OFFSET"))(m, a, r);
    });
    n("SET_ENTITY_VELOCITY", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
        const int avant = m.maVoiture;
        Fonctions().at(shvi::sdk::EngineHash("SET_ENTITY_VELOCITY"))(m, a, r);
        if (m.dur && m.maVoiture != avant) m.dur->poussees.push_back({m.ms, a[0], m.Assis(a[0], ve::kVolant)});
    });
    n("SET_ENTITY_COORDS", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {  // elle leve l'objet de 0,81 m (charte, § 4)
        if (a[0] == Monde::moi) m.Faute("le joueur est deplace");
        Etre* e = E(m, a);
        if (!e) return;
        if (e->voiture) m.Faute("SET_ENTITY_COORDS sur une voiture : elle est soulevee de 0,81 m");
        e->pos = Vec(a + 2), e->pos.z += 0.81f, e->va = false;
    });
    n("SET_PED_MOVE_RATE_OVERRIDE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {  // au-dela de 1,15, le jeu ne fait rien du tout (recettes-corps.md)
        const float v = shvi_u2f(a[2]);
        if (m.dur && v > 1.15f) { ++m.dur->tropVite; return; }
        if (Etre* e = E(m, a)) e->cadence = v;
    });
    n("IS_THIS_MODEL_A_BOAT", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
        if (a[0] == kBateau) r[0] = 1;
        else if (const auto i = Fonctions().find(shvi::sdk::EngineHash("IS_THIS_MODEL_A_BOAT")); i != Fonctions().end()) i->second(m, a, r);
    });
    // Le sol, a sa vraie hauteur pres de moi ; la-bas il n'y en a pas, et la fonction repond non.
    n("GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
        const V3 p{shvi_u2f(a[0]), shvi_u2f(a[0] >> 32), shvi_u2f(a[1])};
        float s = -1e9f;
        if (!m.dur || APlat(p, m.Moi().pos) > m.dur->portee) return;
        Niveaux(p.x, p.y, [&](float n) { if (n <= p.z && n > s) s = n; });
        if (s < -1e8f) return;
        std::memcpy(reinterpret_cast<void*>(static_cast<std::uintptr_t>(a[2])), &s, 4);
        r[0] = 1;
    });
    // ---- les sieges (partage\faux-jeu-sieges.md)
    n("CLEAR_PED_TASKS", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
        if (m.dur && a[0] == Monde::moi && m.Moi().approche) m.dur->coupeA = m.ms ? m.ms : 1, ++m.dur->gestesCoupes;
        Fonctions().at(shvi::sdk::EngineHash("CLEAR_PED_TASKS"))(m, a, r);
    });
    n("SET_PED_INTO_VEHICLE", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
        Fonctions().at(shvi::sdk::EngineHash("SET_PED_INTO_VEHICLE"))(m, a, r);
        if (m.dur && a[0] == Monde::moi && m.dur->coupeA && m.ms - m.dur->coupeA < 500) m.dur->arracheA = m.ms + 40;
    });
    n("IS_PED_GETTING_INTO_A_VEHICLE", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (const Etre* e = E(m, a)) r[0] = e->approche && !e->dans; });  // regle 4 : lu
    n("GET_FRAME_COUNT", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { if (m.dur) r[0] = static_cast<std::uint64_t>(m.dur->images); });
    // ---- la foule, coupee a la source (faux-jeu-population.md)
    deux("SET_AMBIENT_VEHICLE_RANGE_MULTIPLIER_THIS_FRAME", 0xFA3FF61B2CBDA50Cull, [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (m.dur) m.dur->plafond[0] = shvi_u2f(a[0]); });
    n("_0xE0650B81A99AC517", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (m.dur) m.dur->plafond[1] = shvi_u2f(a[0]); });
    deux("DISABLE_AMBIENT_ROAD_POPULATION", 0x577DA37A39233D5Cull, [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        if (!m.Droit()) return m.Faute("la route est fermee au nom d'un script qui ne possede rien");
        if (!m.dur || !(a[0] & 0xFF) || m.dur->routes.size() >= 5 || !m.dur->routes.insert(m.script).second) return;
        if (m.dur->purger) m.dur->purger();
    });
    n("ENABLE_AMBIENT_ROAD_POPULATION", [](Monde& m, const std::uint64_t*, std::uint64_t*) { if (m.dur) m.dur->routes.erase(m.script); });
    deux("SET_ALL_VEHICLE_GENERATORS_ACTIVE_IN_AREA", 0x62AF3F33444ECB04ull, [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        if (!m.Droit()) return m.Faute("les garages sans script qui possede : lecture a l'adresse zero, le vrai jeu s'arrete");
        if (!m.dur) return;
        const V3 bas = Vec(a), haut = Vec(a + 2);
        auto& l = m.dur->boites;
        const auto i = std::find_if(l.begin(), l.end(), [&](const Dur::Boite& b) { return ve::Long(ve::Moins(b.a, bas)) == 0 && ve::Long(ve::Moins(b.b, haut)) == 0; });
        if (!(a[4] & 0xFF)) { if (l.size() < 56) l.push_back({m.script, bas, haut}); else m.Faute("la table des garages est pleine"); }
        else if (i != l.end()) l.erase(i);
        else m.Faute("une boite de garages jamais posee est rendue : le jeu en ajoute une");
    });
    n("SET_ALL_VEHICLE_GENERATORS_ACTIVE", [](Monde& m, const std::uint64_t*, std::uint64_t*) { m.Faute("tous les garages sont rallumes, ceux d'une mission aussi"); });
    n("SET_RANDOM_BOATS", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (m.dur) m.dur->bateaux = (a[0] & 0xFF) != 0; });
    for (const char* q : {"SET_RANDOM_TRAINS", "SET_GARBAGE_TRUCKS", "SET_BOAT_ANCHOR"}) n(q, [](Monde&, const std::uint64_t*, std::uint64_t*) {});
}
void RetirerDur() { Ajouts().clear(); }

// Un monde ordinaire devient dur. `graine` : chaque PC, chaque soiree a sa portee (25 a 30 m : personne ne la connait mieux).
void Durcir(Monde& m, std::uint32_t graine) {
    m.dur = std::make_shared<Dur>();
    m.dur->portee = 25 + static_cast<float>(graine * 2654435761u >> 24) / 51.0f;
    m.dur->sourd = 185 + static_cast<float>(graine * 40503u >> 4 & 15u);
    m.severe = ImageDure;
    m.pasAuPlus = 100;     // une image de trois secondes ne fait pas avancer le monde de trois secondes
    m.dureePorte = 3200;   // regle 1 : sur 21 gestes du journal, 15 au moins n'etaient pas finis a 2,5 s, quand la 1.16.1 les coupe
}
