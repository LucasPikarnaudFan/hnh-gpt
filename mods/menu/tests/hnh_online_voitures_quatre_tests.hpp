// HNH en ligne, a quatre : monter ensemble dans la meme voiture (samples/trainer/hnh_online_vehicules.hpp). Inclus par hnh_online_quatre_tests.hpp,
// dont il prend la soiree imitee. Au bout de chaque scenario, les quatre PC, l'hote et le noyau disent la meme chose : qui est assis, ou.
#pragma once

namespace quatre {

float g_simplifieA = 0;  // plus loin que cela de mon joueur, le jeu imite retire des morceaux aux personnages, et la lecture du menu le dit
std::uint64_t g_simplifie = 0;  // et celui-la, ou qu'il soit
bool SimplifieIci(const Ref& r) {
    const Etre* e = g_m ? g_m->Lui(r) : nullptr;
    if (e && r.lo == g_simplifie) return true;
    return e && !e->voiture && r.lo != Monde::moi && ve::Long(ve::Moins(e->pos, g_m->Moi().pos)) > g_simplifieA;
}
struct Lecture {
    explicit Lecture(float a) { g_simplifieA = a; if (a > 0) hnh_online::tables::Essai().simplifie = SimplifieIci; }
    ~Lecture() { hnh_online::tables::Essai() = {}; g_simplifie = 0; }
};
// Quatre joueurs a pied, qui se voient.
void Arrivent(Soiree& s, int combien = kPcs) {
    for (auto& p : s.pc) p->monde.ecran = true;
    CHECK(s.Heberger());
    s.Passe(500);
    for (int k = 1; k < combien; ++k) { CHECK(s.Rejoindre(k)); s.Passe(700); }
    s.Passe(2500);
    CHECK(s.Pareil("arrivee") && s.Fautes("arrivee"));
}
// Qui est ou : son propre jeu, le registre de chaque PC et la table du noyau disent la meme place.
bool MemesPlaces(Soiree& s, const char* ou) {
    bool bon = s.Pareil(ou);
    for (int j = 0; j < kPcs; ++j) {
        if (!s.P(j).partie.Dedans()) continue;
        const Etre& vrai = s.Joueur(j);
        const std::uint32_t n = vrai.dans && !vrai.mort ? s.Vue(j).assis[j] : 0;
        for (int k = 0; k < kPcs; ++k) {
            if (!s.P(k).partie.Dedans()) continue;
            const auto* f = s.P(k).vehicules.registre.OuEstAssis(j);
            if (n ? f && f->numero == n && f->SiegeDe(j) == vrai.siege : !f) continue;
            std::printf("  a quatre, %s : le joueur %d est au siege %d de la voiture %u, et le joueur %d le croit au siege %d de la voiture %u\n", ou, j + 1, vrai.siege, n, k + 1, f ? f->SiegeDe(j) : -100, f ? f->numero : 0);
            bon = false;
        }
        const Siege& la = s.cable.p[0].assis[static_cast<std::size_t>(j)];
        if (la.vehicule != n || (n && la.siege != vrai.siege)) {
            std::printf("  a quatre, %s : le joueur %d est au siege %d de la voiture %u, et le noyau dit le siege %d de la voiture %u\n", ou, j + 1, vrai.siege, n, la.siege, la.vehicule);
            bon = false;
        }
    }
    return s.Fautes(ou) && bon;
}
// Combien de joueurs sont assis dans cette voiture, chacun chez lui, chacun a sa place.
int Assis4(Soiree& s, std::uint64_t voiture) {
    std::set<int> sieges;
    for (int k = 0; k < kPcs; ++k) if (s.Joueur(k).dans == voiture) sieges.insert(s.Joueur(k).siege);
    return static_cast<int>(sieges.size());
}
int Somme(Soiree& s, int Monde::*quoi) { int n = 0; for (int k = 0; k < kPcs; ++k) n += s.P(k).monde.*quoi; return n; }
// Chacun a une portiere de la voiture 10, garee dans les quatre mondes.
void AuxPortieres(Soiree& s) {
    const Etre& v = s.P(0).monde.etres[10];
    s.Poser(0, Porte(v, -1.6f, 0.4f)), s.Poser(1, Porte(v, 1.6f, 0.4f)), s.Poser(2, Porte(v, -1.6f, -0.6f)), s.Poser(3, Porte(v, 1.6f, -0.6f));
    s.Passe(1500);
}
void Touches(Soiree& s, std::initializer_list<int> qui, int touche) {
    for (int k : qui) s.P(k).monde.touches.insert(touche);
    s.Passe(120);
    for (int k : qui) s.P(k).monde.touches.erase(touche);
    // Script a trous : le menu peut ne pas etre passe pendant tout ce temps. Le joueur leve le doigt quand meme ; on laisse seulement au menu le temps de repasser.
    if (s.P(0).monde.passage == Passage::kTrous) s.Jusque(400, [&] { return std::none_of(qui.begin(), qui.end(), [&](int k) { return s.P(k).monde.sansPassage; }); }), s.Passe(60);
}
void ToutLeMondeDescend(Soiree& s) {
    for (int k = 0; k < kPcs; ++k) if (s.Joueur(k).dans) s.P(k).monde.Descendre(Monde::moi);
    s.Passe(3000);
}

// Le conducteur est installe ; les trois autres appuient au meme instant, sur F, sur G, ou sur la manette. Puis une route, un changement de
// conducteur, et tout le monde descend. `perte` : sur cent messages, combien se perdent. `porte` : le temps que dure l'animation du jeu.
void QuatreEnsemble(std::uint32_t perte, std::uint32_t porte) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    s.cable.perte = perte;
    Arrivent(s);
    for (int k = 0; k < kPcs; ++k) s.P(k).monde.dureePorte = porte;
    AuxPortieres(s);
    s.P(0).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(1500);
    s.P(3).monde.manette = true;
    s.P(1).monde.touches.insert('F');
    s.P(2).monde.touches.insert('G');
    s.Passe(120);
    s.P(1).monde.touches.clear(), s.P(2).monde.touches.clear();
    CHECK(s.Jusque(5500, [&] { return Assis4(s, 10) == 4; }));
    s.Passe(1500);
    CHECK(Assis4(s, 10) == 4 && MemesPlaces(s, "quatre dans la meme voiture"));
    const std::uint32_t n = s.Vue(0).assis[0];
    // une longue route : personne n'arrache personne, personne ne tombe
    s.P(0).roule = 14, s.P(0).vire = 0.15f;
    s.Passe(9000);
    CHECK(Assis4(s, 10) == 4 && MemesPlaces(s, "quatre en route") && !Somme(s, &Monde::ejections) && !Somme(s, &Monde::arrachages));
    s.P(0).roule = s.P(0).vire = 0;
    s.Passe(2500);
    // la voiture est pleine : une demande de plus est refusee par l'hote, et rien ne bouge
    HnhEvenement plus{};
    plus.sorte = HNH_EV_MONTER, plus.numero = n, plus.a = kHistoire, plus.b = ve::Ecrire({3, 3, 3});
    ve::Vers(plus.pos, s.P(0).monde.etres[10].pos);
    CHECK(s.cable.EnvoyerEvenement(3, plus) == 0);
    s.Passe(1500);
    CHECK(Assis4(s, 10) == 4 && MemesPlaces(s, "une cinquieme place demandee") && s.P(0).monde.Lignes("hnh_siege_refus1160 raison=2") >= 1);
    // le conducteur ouvre sa portiere : personne ne tombe avec lui ; un passager prend le volant, et l'ancien conducteur remonte a cote
    s.P(0).monde.etres[Monde::moi].sortA = s.P(0).monde.ms + 600;
    s.Passe(2500);
    CHECK(!s.Joueur(0).dans && Assis4(s, 10) == 3 && MemesPlaces(s, "le conducteur est descendu") && !Somme(s, &Monde::ejections));
    s.Appuyer(1);
    s.Passe(2000);
    CHECK(Dedans(s, 1, ve::kVolant) == static_cast<int>(n) && MemesPlaces(s, "un passager conduit"));
    s.Poser(0, Porte(s.P(0).monde.etres[10]));
    s.Passe(500);
    Touches(s, {0}, 'F');
    CHECK(s.Jusque(5500, [&] { return Assis4(s, 10) == 4; }));
    s.Passe(1500);
    s.P(1).roule = 12;
    s.Passe(4000);
    s.P(1).roule = 0;
    s.Passe(2500);
    CHECK(Assis4(s, 10) == 4 && s.Joueur(0).siege >= 0 && MemesPlaces(s, "l'ancien conducteur est passager") && !Somme(s, &Monde::ejections));
    ToutLeMondeDescend(s);
    CHECK(!Assis4(s, 10) && MemesPlaces(s, "tous descendus"));
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.Voitures(kHistoire) == 1 && !s.P(k).monde.ANous(true));
    for (int k = kPcs - 1; k >= 0; --k) s.Quitter(k);
    s.Passe(4000);
    for (int k = 0; k < kPcs; ++k) CHECK(s.Propre(k, "quatre ensemble"));
    CHECK(s.cable.refus.empty());
}
// Personne au volant : tous vont vers la portiere du conducteur avec la touche du jeu, et y arrivent au meme instant, chacun dans son monde. Un seul
// conduit, les autres glissent a une place libre ; personne ne reste dehors, deux joueurs n'ont jamais la meme place.
void QuatreAuVolant() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s);
    AuxPortieres(s);
    for (int k = 0; k < kPcs; ++k) {
        Monde& m = s.P(k).monde;
        m.Moi().approche = 10, m.Moi().versSiege = ve::kVolant, m.Moi().entreA = m.ms + 700;
    }
    s.Passe(7000);
    CHECK(Assis4(s, 10) == 4 && MemesPlaces(s, "quatre au volant en meme temps") && !Somme(s, &Monde::ejections));
    ToutLeMondeDescend(s);
    CHECK(MemesPlaces(s, "descendus du volant"));
}
// Deux places, et l'ancien compte du jeu en annonce quatre. Un passager monte ; les deux autres sont refuses, et restent debout a cote.
void DeuxPlaces() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s);
    for (int k = 0; k < kPcs; ++k) s.P(k).monde.etres[10].modele = kDeux, s.P(k).monde.etres[10].places = Places(kDeux);
    AuxPortieres(s);
    s.P(0).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(1500);
    Touches(s, {1, 2, 3}, 'G');
    s.Passe(6000);
    CHECK(Assis4(s, 10) == 2 && MemesPlaces(s, "deux places"));
    for (int k = 0; k < kPcs; ++k) CHECK(!s.P(k).monde.refusees && (s.Joueur(k).dans || !s.Joueur(k).approche));
    // le passager laisse sa place : un autre la prend
    int dedans = 0;
    for (int k = 1; k < kPcs; ++k) if (s.Joueur(k).dans) dedans = k;
    CHECK(dedans);
    s.P(dedans).monde.Descendre(Monde::moi);
    s.Poser(dedans, {90, 70, 30});
    s.Passe(1500);
    const int autre = dedans == 3 ? 2 : 3;
    s.Appuyer(autre);
    s.Passe(3000);
    CHECK(Dedans(s, autre, 0) && Assis4(s, 10) == 2 && MemesPlaces(s, "deux places, un autre passager"));
}
// Ce que VI:MP a mesure : sans conducteur exclusif, le passager arrache la copie du conducteur, et tout le monde tombe. Avec l'une ou l'autre des
// deux protections, tout le monde reste assis.
void Arrachage() {
    enum class Cas { Rien, Garde, Exclusif, LesDeux };
    for (const Cas cas : {Cas::Rien, Cas::Garde, Cas::Exclusif, Cas::LesDeux}) {
        const auto banc = std::make_unique<Soiree>();
        Soiree& s = *banc;
        for (int k = 0; k < kPcs; ++k) {
            auto& sans = s.P(k).monde.absentes;
            if (cas == Cas::Rien || cas == Cas::Garde) sans.insert(shvi::sdk::EngineHash("SET_VEHICLE_EXCLUSIVE_DRIVER"));
            if (cas == Cas::Rien || cas == Cas::Exclusif) sans.insert(shvi::sdk::EngineHash("IS_PED_JACKING")), sans.insert(shvi::sdk::EngineHash("GET_IS_TASK_ACTIVE"));
        }
        Arrivent(s);
        AuxPortieres(s);
        s.P(0).monde.Monter(Monde::moi, 10, ve::kVolant);
        s.Passe(1500);
        Touches(s, {1, 2, 3}, 'G');
        s.Passe(3000);
        s.P(0).roule = 10;
        s.Passe(8000);
        const int tombes = Somme(s, &Monde::ejections), gestes = Somme(s, &Monde::arrachages);
        if (cas == Cas::Rien) { CHECK(tombes > 0); continue; }  // le bogue, tel que les joueurs l'ont vecu
        CHECK(!tombes && Assis4(s, 10) == 4 && MemesPlaces(s, "arrachage"));
        CHECK(cas == Cas::Garde ? gestes > 0 : !gestes);
        CHECK(cas == Cas::Garde || Somme(s, &Monde::exclusifs) > 0);
    }
}
// Une voiture de la circulation, son conducteur et un passager. Dans le monde du voleur ils s'enfuient ; dans les autres, la meme voiture a roule
// trois metres de plus : elle est adoptee, ses passants descendent, aucune seconde ne nait. `mission` : ce passager-la est de l'histoire.
void Vol(bool mission) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s);
    for (int k = 0; k < kPcs; ++k) {
        Monde& m = s.P(k).monde;
        m.Naitre(40, true, kVerte, {110.0f + (k == 1 ? 0 : 3), 70, 30}, 1.5708f);  // la rue va vers l'ouest : ils ont roule un peu plus loin, ou moins
        m.Naitre(41, false, kPassant, {110, 70, 30}), m.Naitre(42, false, kPassant, {110, 70, 30});
        m.etres[41].mission = false, m.etres[42].mission = mission && k == 2;
        m.Monter(41, 40, ve::kVolant), m.Monter(42, 40, 0);
        s.P(k).debut += 3;
#ifdef HNH_MONDE_BOUCHON
        hnh_online::monde::Copies().push_back(m.De(40));
#endif
    }
    s.Poser(1, {110, 72.0f, 30}), s.Poser(2, {112, 67.5f, 30}), s.Poser(0, {120, 74, 30}), s.Poser(3, {122, 66, 30});
    s.Passe(1500);
    Monde& voleur = s.P(1).monde;
    voleur.Descendre(41), voleur.Descendre(42);
    voleur.Monter(Monde::moi, 40, ve::kVolant);
    s.Passe(6000);
    CHECK(MemesPlaces(s, "voiture volee"));
    const std::uint32_t n = s.Vue(1).assis[1];
    CHECK(n);
    for (int k = 0; k < kPcs; ++k) {
        Monde& m = s.P(k).monde;
        if (mission && k == 2) {  // chez lui, un personnage de l'histoire y est : personne ne la lui prend, et il ne recoit aucun ordre
            CHECK(m.etres[42].dans == 40 && !m.etres[42].sortA && s.Vue(k).vehicule[n].lo != 40);
            continue;
        }
        CHECK(m.Voitures(kVerte) == 1 && s.Vue(k).vehicule[n].lo == 40 && !m.etres[41].dans && !m.etres[42].dans);
#ifdef HNH_MONDE_BOUCHON
        CHECK(!hnh_online::monde::EstUneCopie(m.De(40)));
#endif
    }
    if (!mission) {
        for (int k : {0, 2, 3}) s.Poser(k, Porte(s.P(k).monde.etres[40], k == 0 ? -1.6f : 1.6f, k == 3 ? -0.6f : 0.4f));
        s.Passe(1200);
        Touches(s, {0, 2, 3}, 'F');
        CHECK(s.Jusque(6000, [&] { return Assis4(s, 40) == 4; }));
        s.P(1).roule = 15;
        s.Passe(5000);
        s.P(1).roule = 0;
        s.Passe(2500);
        CHECK(Assis4(s, 40) == 4 && MemesPlaces(s, "quatre dans la voiture volee"));
    }
#ifdef HNH_MONDE_BOUCHON
    hnh_online::monde::Copies().clear();
#endif
}
// Le quatrieme arrive pendant que les trois autres roulent. Il les voit assis dans leur voiture ; elle s'arrete, il monte.
void ArriveeEnRoute() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s, 3);
    s.Poser(3, {112, 130, 30});
    AuxPortieres(s);
    s.P(1).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(1500);
    Touches(s, {0, 2}, 'F');
    CHECK(s.Jusque(5500, [&] { return Assis4(s, 10) == 3; }));
    s.P(1).roule = 11, s.P(1).vire = 0.35f;
    s.Passe(2000);
    CHECK(s.Rejoindre(3));
    s.Passe(8000);
    CHECK(Assis4(s, 10) == 3 && MemesPlaces(s, "arrive pendant la route"));
    s.P(1).roule = s.P(1).vire = 0;
    s.Passe(4000);
    CHECK(MemesPlaces(s, "arrives a l'arret"));
    const Etre* v = s.P(3).monde.Lui(s.Vue(3).vehicule[s.Vue(1).assis[1]]);
    CHECK(v != nullptr);
    if (!v) return;
    const std::uint64_t sienne = s.Vue(3).vehicule[s.Vue(1).assis[1]].lo;
    s.Poser(3, Porte(*v, 1.6f, -0.6f));
    s.Passe(800);
    s.Appuyer(3);
    s.Passe(4000);
    CHECK(s.Joueur(3).dans == sienne && s.Joueur(3).siege >= 0 && MemesPlaces(s, "le dernier est monte") && !Somme(s, &Monde::ejections));
}
// Le conducteur plante en route : sa liaison se coupe. Les passagers restent assis, l'un d'eux prend le volant ; il revient, et remonte avec eux.
// Puis le nouveau conducteur quitte la partie en roulant : un troisieme prend le volant, personne n'est tombe.
void ConducteurQuiPart() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s);
    AuxPortieres(s);
    s.P(1).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(1500);
    Touches(s, {0, 2, 3}, 'F');
    CHECK(s.Jusque(5500, [&] { return Assis4(s, 10) == 4; }));
    s.P(1).roule = 10;
    s.Passe(2500);
    s.cable.Couper(1, 9000);
    s.Passe(300);
    s.P(1).roule = 0;
    s.Passe(5200);
    for (int k : {0, 2, 3}) CHECK(!s.Vue(k).pantin[1].lo && s.Joueur(k).dans == 10 && s.Joueur(k).siege >= 0);
    CHECK(s.Pareil("le conducteur a plante") && s.Fautes("le conducteur a plante"));
    s.Appuyer(2);
    s.Passe(2000);
    CHECK(Dedans(s, 2, ve::kVolant));
    s.Passe(6000);
    CHECK(Assis4(s, 10) == 4 && Dedans(s, 2, ve::kVolant) && s.Joueur(1).siege >= 0 && MemesPlaces(s, "il est revenu parmi eux"));
    s.P(2).roule = 10;
    s.Passe(3000);
    s.P(2).roule = 0;
    s.Quitter(2);
    s.Passe(4500);
    CHECK(s.Propre(2, "le conducteur a quitte"));
    for (int k : {0, 1, 3}) CHECK(s.Joueur(k).dans == 10);
    CHECK(MemesPlaces(s, "le conducteur a quitte") && !Somme(s, &Monde::ejections));
    s.Appuyer(3);
    s.Passe(2000);
    CHECK(Dedans(s, 3, ve::kVolant));
    s.P(3).roule = 12;
    s.Passe(4000);
    s.P(3).roule = 0;
    s.Passe(2500);
    CHECK(MemesPlaces(s, "un troisieme conducteur") && !Somme(s, &Monde::ejections));
}
// Un passager meurt en route : une seconde plus tard sa place est libre partout, et personne ne le rassied. Il revient, et remonte. Puis la voiture
// explose : tout le monde en sort, aucune place ne reste prise, aucune voiture neuve ne nait a la place de l'epave.
void MourirEtExploser() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s);
    AuxPortieres(s);
    s.P(0).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(1500);
    Touches(s, {1, 2, 3}, 'F');
    s.Passe(4500);
    CHECK(Assis4(s, 10) == 4);
    s.P(0).roule = 10;
    s.Passe(1500);
    Etre& mort = s.Joueur(2);
    mort.mort = true, mort.sante = 0;
    s.Passe(2500);
    CHECK(MemesPlaces(s, "un passager est mort") && !s.cable.p[0].assis[2].vehicule);
    s.P(0).roule = 0;
    s.Passe(1500);
    s.P(2).monde.Descendre(Monde::moi);
    mort.mort = false, mort.sante = 200;
    s.Poser(2, {90, 70, 30});
    s.Passe(3500);
    CHECK(MemesPlaces(s, "il est revenu"));
    s.Poser(2, Porte(s.P(2).monde.etres[10], 1.6f, -0.6f));
    s.Passe(800);
    s.Appuyer(2);
    s.Passe(4000);
    CHECK(Assis4(s, 10) == 4 && MemesPlaces(s, "il est remonte"));
    const std::uint32_t n = s.Vue(0).assis[0];
    s.P(0).monde.etres[10].mort = true;  // chez son conducteur ; les autres l'apprennent de lui
    s.Passe(4500);
    for (int k = 0; k < kPcs; ++k) CHECK(!s.Joueur(k).dans && !s.cable.p[0].assis[static_cast<std::size_t>(k)].vehicule);
    s.Passe(4000);
    CHECK(MemesPlaces(s, "sortis de l'epave"));
    for (int k = 0; k < kPcs; ++k) CHECK(!s.Vue(k).vehicule[n].lo && s.P(k).monde.Voitures(kHistoire) == 1 && !s.P(k).monde.explosions);
    // F pres de l'epave : personne n'y est accorde
    s.Poser(1, Porte(s.P(1).monde.etres[10]));
    Touches(s, {1}, 'G');
    s.Passe(2500);
    CHECK(!s.Joueur(1).dans && MemesPlaces(s, "pres de l'epave"));
}
// Un vehicule long : sa portiere est a cinq metres de son milieu. F y suffit, et n'ejecte pas l'ami qui conduit.
void VehiculeLong() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s);
    for (int k = 0; k < kPcs; ++k) s.P(k).monde.etres[10].modele = kCamion;
    const Etre& v = s.P(0).monde.etres[10];
    s.P(0).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Poser(1, Porte(v, 1.9f, 4.6f)), s.Poser(2, Porte(v, -1.9f, 4.6f)), s.Poser(3, Porte(v, 1.9f, -4.6f));
    s.Passe(2500);
    Touches(s, {1, 2, 3}, 'F');
    s.Passe(5000);
    CHECK(Assis4(s, 10) == 4 && Dedans(s, 0, ve::kVolant) && MemesPlaces(s, "un vehicule long") && !s.Joueur(0).sortA);
}
// Une copie toute neuve perd son numero, puis le retrouve. Elle est trop jeune pour etre rendue : elle attend, et c'est elle qui ressert. Une fois
// reprise, elle n'est plus a rendre : personne ne roule dans une voiture que le jeu peut retirer.
void CopieReprise() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s);
    s.P(1).monde.Naitre(40, true, kVerte, {120, 100, 30}, 0);
    ++s.P(1).debut;
    s.Poser(1, Porte(s.P(1).monde.etres[40]));
    s.Passe(500);
    s.P(1).monde.Monter(Monde::moi, 40, ve::kVolant);
    CHECK(s.Jusque(6000, [&] { const auto n = s.Vue(1).assis[1]; return n && s.Vue(0).vehicule[n].lo; }));
    const std::uint32_t n = s.Vue(1).assis[1];
    const std::uint64_t neuve = s.Vue(0).vehicule[n].lo;
    CHECK(neuve && s.P(0).monde.etres[neuve].aNous);
    {
        const Soiree::Chez chez(s, 0);
        hnh_online::Contexte c = s.Vue(0);
        ve::Rendre(c, n);
        CHECK(!c.vehicule[n].lo && !s.P(0).monde.etres[neuve].rendue && ve::M().retenues[0].ref.lo == neuve);
        const_cast<hnh_online::Contexte&>(s.Vue(0)).vehicule[n] = {};
    }
    s.Passe(7000);
    CHECK(s.Vue(0).vehicule[n].lo == neuve && s.P(0).monde.Voitures(kVerte) == 1 && !s.P(0).monde.etres[neuve].rendue);
    s.P(1).roule = 10;
    s.Passe(4000);
    s.P(1).roule = 0;
    s.Passe(2500);
    CHECK(MemesPlaces(s, "une copie reprise"));
    for (int k = kPcs - 1; k >= 0; --k) s.Quitter(k);
    s.Passe(4000);
    CHECK(!s.P(0).monde.etres.count(neuve) || s.P(0).monde.etres[neuve].rendue);
    for (int k = 0; k < kPcs; ++k) CHECK(s.Propre(k, "une copie reprise"));
}
// Loin de lui, le jeu d'un joueur ne fait pas avancer la copie : la vitesse donnee se perd. Elle est posee a chaque image, avec ses occupants (1.17).
// Simplifies par le jeu, la poser l'arreterait peut-etre : elle s'en va alors avec eux, et une autre nait a la bonne place.
void CopieSourde(bool simplifies) {
    if (!hnh_online::ModeStable()) return;  // en classique elle est remise en place d'un coup, au-dela de quinze metres
    const Lecture lecture(simplifies ? 75.0f : 1e9f);
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s);
    AuxPortieres(s);
    s.Poser(2, {100, 40, 30});
    s.Joueur(2).cap = 3.1416f;  // il leur tourne le dos
    s.P(2).monde.sourde = true;
    s.P(0).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(1500);
    Touches(s, {1, 3}, 'F');
    s.Passe(4500);
    CHECK(MemesPlaces(s, "avant de partir loin"));
    s.P(0).roule = 15;
    s.Passe(9000);
    s.P(0).roule = 0;
    s.Passe(18000);
    // 1.17 : elle est posee a chaque image, et personne n'en descend plus pour cela. Simplifies, ses occupants ne sont remplaces que si la poser arreterait le jeu.
    const bool laissee = simplifies && !PlacesGardees();
    CHECK(MemesPlaces(s, "une copie sourde") && !s.P(2).monde.Lignes("hnh_veh1160 etape=replacer"));
    CHECK((s.P(2).monde.Lignes("hnh_veh1160 etape=remplacer") > 0) == laissee);
    s.Poser(2, ve::Plus(s.Joueur(0).pos, {14, 6, 0}));  // il les rejoint : chacun est a sa place, sous ses yeux
    s.Passe(4000);
    CHECK(MemesPlaces(s, "une copie sourde, de pres"));
    for (int j : {0, 1, 3}) CHECK(s.P(2).monde.Lui(s.Vue(2).pantin[j])->dans == s.Vue(2).vehicule[s.Vue(0).assis[0]].lo);
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.Voitures(kHistoire) == (k == 2 && laissee ? 2 : 1));  // celle de la rue est restee la-bas, vide
    CHECK(s.P(2).monde.ANous(false) == 3 && !s.P(2).monde.Assis(laissee ? 10 : 0, ve::kVolant));
}

// A plus de quatre-vingts metres, le jeu simplifie ses personnages : aucune copie n'y recoit d'ordre (Fautes). L'ami monte la-bas, dans une voiture qui
// n'est que chez lui, et vient me chercher : il arrive au volant, jamais une voiture vide. Puis un passager descend au loin, et revient a pied.

// Voiture volee, adoptee ici avec son conducteur de la rue, que le jeu simplifie avant qu'il en soit descendu : plus aucun ordre. Elle lui est laissee
// au bout de cinq secondes, et l'ami en a une autre, a la bonne place.
void VolAuLoin() {
    const Lecture lecture(1e9f);
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s);
    for (int k = 0; k < kPcs; ++k) {
        Monde& m = s.P(k).monde;
        m.Naitre(40, true, kVerte, {110, 70, 30}, 1.5708f), m.Naitre(41, false, kPassant, {110, 70, 30});
        m.etres[41].mission = false;
        m.Monter(41, 40, ve::kVolant);
        s.P(k).debut += 2;
    }
    // Les trois autres sont a plus de trente metres : plus pres, un « simplifie » n'est pas cru (hnh_online_tables.hpp).
    s.Poser(1, {110, 72, 30}), s.Poser(0, {145, 76, 30}), s.Poser(2, {144, 62, 30}), s.Poser(3, {148, 71, 30});
    s.Passe(1500);
    s.P(1).monde.Descendre(41);
    s.P(1).monde.Monter(Monde::moi, 40, ve::kVolant);
    bool adoptee = false;
    for (int i = 0; i < 750; ++i) {
        s.Passe(16);
        const std::uint32_t n = s.Vue(1).assis[1];
        adoptee = adoptee || (n && s.Vue(0).vehicule[n].lo == 40);
        if (adoptee) g_simplifie = 41;
        for (int k : {0, 2, 3}) s.P(k).monde.etres[41].sortA = 0;  // il s'accroche
    }
    const std::uint32_t n = s.Vue(1).assis[1];
    CHECK(adoptee && n && MemesPlaces(s, "un conducteur simplifie"));
    CHECK(s.P(0).monde.Lignes("hnh_veh1160 etape=remplacer") == 1);
    for (int k : {0, 2, 3}) CHECK(s.Vue(k).vehicule[n].lo && s.Vue(k).vehicule[n].lo != 40 && s.P(k).monde.etres[41].dans == 40 && s.P(k).monde.Voitures(kVerte) == 2);
}
// `simplifieA` : 0, la lecture ne dit rien, et c'est la distance qui compte ; tres grand, tous sont entiers, et ils obeissent a toute distance.
void VenirDeLoin(float simplifieA) {
    const Lecture lecture(simplifieA);
    const bool entiers = simplifieA > 1000 || !hnh_online::ModeStable();  // la voiture garde cette prudence a tous les niveaux du combat visible
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s);
    s.P(3).monde.Naitre(40, true, kVerte, {100, 330, 30}, 3.1416f);  // il roulera vers eux
    ++s.P(3).debut;
    s.Poser(3, Porte(s.P(3).monde.etres[40]));
    s.Passe(4000);
    s.P(3).monde.Monter(Monde::moi, 40, ve::kVolant);
    s.Passe(4000);
    CHECK(Dedans(s, 3, ve::kVolant) && MemesPlaces(s, "il monte au loin"));
    const std::uint32_t n = s.Vue(3).assis[3];
    const auto dedans = [&s, n](int k, int j) { const Etre* e = s.P(k).monde.Lui(s.Vue(k).pantin[j]); return e && e->dans && e->dans == s.Vue(k).vehicule[n].lo; };
    for (int k = 0; k < 3; ++k) CHECK(dedans(k, 3) == entiers);  // simplifie : la voiture est la, sans lui
    // il fait un tour la-bas, en descend et y remonte : aucun ordre tant qu'il est simplifie
    s.P(3).roule = 8;
    s.Passe(2500);
    s.P(3).roule = 0;
    s.Passe(2000);
    s.P(3).monde.Descendre(Monde::moi);
    s.Passe(2500);
    CHECK(MemesPlaces(s, "il descend la-bas"));
    s.P(3).monde.Monter(Monde::moi, 40, ve::kVolant);
    s.Passe(3000);
    CHECK(Dedans(s, 3, ve::kVolant) && s.Vue(3).assis[3] == n && MemesPlaces(s, "il remonte la-bas"));
    s.P(3).roule = 16;
    int vides = 0, vus = 0, attente[3] = {};
    for (int i = 0; i < 300 && s.Joueur(3).pos.y > 120; ++i) {
        s.Passe(50);
        for (int k = 0; k < 3; ++k) {
            const float loin = ve::Long(ve::Moins(s.Joueur(3).pos, s.Joueur(k).pos));
            if (loin < 70 && !dedans(k, 3)) attente[k] += 50;
            if (loin > 45) continue;
            ++vus;
            vides += !dedans(k, 3) || s.P(k).monde.Lui(s.Vue(k).pantin[3])->siege != ve::kVolant;
        }
    }
    CHECK(attente[0] <= 1200 && attente[1] <= 1200 && attente[2] <= 1200);  // un corps neuf pres de lui, puis assis aussitot
    s.P(3).roule = 0;
    s.Passe(3000);
    CHECK(vus > 20 && !vides && MemesPlaces(s, "il arrive au volant"));
    // il repart avec un passager, qui descend la-bas ; les autres ne donnent aucun ordre a sa copie simplifiee, assise ou non
    const Etre* la = s.P(1).monde.Lui(s.Vue(1).vehicule[n]);
    CHECK(la != nullptr);
    if (!la) return;
    s.Poser(1, Porte(*la, 1.6f, 0.4f));
    s.Passe(600);
    s.Appuyer(1);
    s.Passe(3500);
    CHECK(Dedans(s, 1, 0) && MemesPlaces(s, "il prend un passager"));
    s.P(3).monde.etres[40].cap = 0;
    s.P(3).roule = 16;
    s.Passe(11000);
    s.P(3).roule = 0;
    s.Passe(2500);
    s.P(1).monde.Descendre(Monde::moi);
    s.Passe(3000);
    CHECK(MemesPlaces(s, "il descend au loin"));
    for (int k : {0, 2}) CHECK(dedans(k, 1) == !entiers && dedans(k, 3));
    // l'hote s'approche de la voiture : la copie du passager, entiere de nouveau, en sort d'elle-meme
    const V3 depart = s.Joueur(0).pos;
    s.Poser(0, ve::Plus(s.Joueur(3).pos, {5, -4, 0}));
    s.Passe(4000);
    CHECK(!dedans(0, 1) && dedans(0, 3) && MemesPlaces(s, "l'hote s'approche"));
    s.Poser(0, depart);
    s.Passe(3000);
    // chez le troisieme, elle est toujours assise la-bas ; le passager revient a pied, et il en voit une seule, debout, pres de lui
    CHECK(dedans(2, 1) == !entiers);
    s.Poser(1, ve::Plus(s.Joueur(0).pos, {6, 3, 0}));
    s.Joueur(1).modele ^= 0xFFFF;  // et il a change de personnage en route
    s.Passe(6000);
    CHECK(MemesPlaces(s, "il revient a pied"));
    for (int k : {0, 2}) CHECK(!s.P(k).monde.Lui(s.Vue(k).pantin[1])->dans);
    CHECK(s.P(2).monde.ANous(false) == (entiers ? 3 : 4) && s.P(0).monde.ANous(false) == 3);  // l'ancienne attend dans la voiture, sans ordre ni conduite
    s.Poser(2, ve::Plus(s.Joueur(3).pos, {5, -4, 0}));
    s.Passe(4000);
    CHECK(s.P(2).monde.ANous(false) == 3 && !s.P(2).monde.Assis(s.Vue(2).vehicule[n].lo, 0) && MemesPlaces(s, "le troisieme s'approche de la voiture"));
    // il quitte la partie au volant, loin de l'hote : la voiture reste la pour tous, vide, une seule
    const V3 garee = s.Joueur(3).pos;
    s.Quitter(3);
    s.Passe(9000);
    for (int k = 0; k < 3; ++k) {
        const Etre* v = s.P(k).monde.Lui(s.Vue(k).vehicule[n]);
        CHECK(v && ve::Long(ve::Moins(v->pos, garee)) < 6 && !s.P(k).monde.Assis(s.Vue(k).vehicule[n].lo, ve::kVolant) && s.P(k).monde.Voitures(kVerte) == 1);
    }
    CHECK(s.Fautes("il quitte au loin"));
    for (int k = kPcs - 2; k >= 0; --k) s.Quitter(k);
    s.Passe(4000);
    CHECK(s.Fautes("venir de loin"));
    for (int k = 0; k < kPcs; ++k) CHECK(s.Propre(k, "venir de loin"));
}

// ---- relecture de la 1.16 : des suites ordinaires de gestes qui bloquaient, ou remplissaient sans fin une table du jeu
// Le jeu retire notre copie juste apres sa naissance (trop loin, mission, endroit vide par un menu) : elle n'est pas refaite a la chaine. Une voiture
// partie trop jeune garde une case pour toujours dans une table de cent, et la cent unieme fige le jeu.
void CopieRetiree() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s, 2);
    s.P(0).monde.Monter(Monde::moi, 21, ve::kVolant);  // une voiture que l'autre n'a pas
    Monde& m = s.P(1).monde;
    std::set<std::uint64_t> nees;
    for (int i = 0; i < 6000; ++i) {
        s.Passe(20);
        std::uint64_t vieille = 0;
        for (const auto& [id, e] : m.etres) if (e.voiture && e.aNous) { nees.insert(id); if (m.ms - e.neeA > 1000) vieille = id; }
        if (vieille) m.Effacer(vieille);
    }
    if (nees.size() > 8) std::printf("  a quatre, une copie que le jeu retire : %zu naissances en deux minutes\n", nees.size());
    CHECK(nees.size() >= 4 && nees.size() <= 8);
    s.Passe(33000);  // le jeu la garde enfin : elle revient toute seule
    CHECK(m.Voitures(0x77) == 1 && MemesPlaces(s, "la copie retiree est revenue"));
}
// La voiture des amis n'existe pas chez le troisieme : une deux places la remplace. L'un d'eux est a l'arriere, puis le troisieme s'en va a cent metres.
void SiegeQuiManque() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s, 3);
    for (int k : {0, 1}) { s.P(k).monde.Naitre(40, true, kInconnu, {100, 80, 30}); ++s.P(k).debut; }
    s.P(2).monde.Naitre(41, true, kDeux, {112, 86, 30});
    ++s.P(2).debut;
    s.P(0).monde.Monter(Monde::moi, 40, ve::kVolant);
    s.Passe(1500);
    s.P(1).monde.Monter(Monde::moi, 40, 2);
    s.Passe(4000);
    const auto passager = [&] { const Etre* e = s.P(2).monde.Lui(s.Vue(2).pantin[1]); return e ? e->siege : ve::kAucunSiege; };
    CHECK(passager() == 0 && s.Fautes("une deux places remplace la voiture"));
    const Lecture lecture(75.0f);
    s.Poser(2, {100, 190, 30});
    s.Passe(4000);
    CHECK(passager() == 0 && s.Fautes("a l'arriere d'une deux places, au loin"));
    s.Poser(2, {112, 90, 30});
    s.Passe(3000);
    CHECK(passager() == 0 && s.Fautes("a l'arriere d'une deux places, revenu"));
}
// Trois voitures laissees dans la rue. Chez celui qui arrive, la place de la plus proche est prise par une autre : les trois naissent quand meme (1.17 : une place
// prise ne retarde plus), et elle est toujours la quand sa place se libere. `dedans` : un ami est assis dans celle qui ne peut pas naitre.
void UneSeuleBloquee(bool dedans) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s, 3);
    for (std::uint64_t id : {50, 51, 52}) {
        s.P(0).monde.Naitre(id, true, kVerte, {110.0f + 14 * static_cast<float>(id - 50), 60, 30});
        ++s.P(0).debut;
        s.P(0).monde.Monter(Monde::moi, id, ve::kVolant);
        s.Passe(1600);
        s.P(0).monde.Descendre(Monde::moi);
        s.Passe(700);
    }
    if (dedans) s.P(0).monde.Monter(Monde::moi, 50, ve::kVolant);
    s.Passe(1500);
    Monde& m = s.P(3).monde;
    for (int i = 0; i < (dedans ? 9 : 1); ++i) { m.Naitre(60 + static_cast<unsigned>(i), true, kTaxi, {110, 60.6f + (i % 2 ? -3.0f : 3.0f) * static_cast<float>((i + 1) / 2), 30}); ++s.P(3).debut; }
    s.Poser(3, {108, 72, 30});
    CHECK(s.Rejoindre(3));
    s.Passe(12000);
    if (m.Voitures(kVerte) != 3) std::printf("  a quatre, une place prise : chez l'arrivant, %d voitures vertes au lieu de 3\n", m.Voitures(kVerte));
    CHECK(m.Voitures(kVerte) == 3 && MemesPlaces(s, "une place prise") && s.Fautes("une seule voiture bloquee"));
    for (int i = 0; i < (dedans ? 9 : 1); ++i) { m.Effacer(60 + static_cast<unsigned>(i)); --s.P(3).debut; }
    s.Passe(4000);
    CHECK(m.Voitures(kVerte) == 3 && MemesPlaces(s, "sa place est libre"));
}
// Prise a la circulation. Chez un autre joueur, le conducteur de la meme voiture n'en descend jamais, ou il meurt au volant pendant qu'on le lui
// demande : elle lui est laissee, et l'ami roule dans une autre au lieu de rester plante la.
void IlNeDescendPas(bool meurt) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s, 2);
    for (int k : {0, 1}) { s.P(k).monde.Naitre(70, true, kTaxi, {106, 80, 30}); ++s.P(k).debut; }
    Monde& m = s.P(1).monde;
    m.Naitre(71, false, kPassant, {106, 80, 30});
    ++s.P(1).debut;
    m.etres[71].mission = false;
    m.Monter(71, 70, ve::kVolant);
    s.P(0).monde.Monter(Monde::moi, 70, ve::kVolant);
    for (int i = 0; i < 1500; ++i) {  // il ne termine jamais sa sortie
        s.Passe(10);
        m.etres[71].sortA = 0;
        if (meurt && i == 90) m.etres[71].mort = true;
        if (i == 300) s.P(0).roule = 12, s.P(0).vire = 0.1f;
    }
    const Etre* v = m.Lui(s.Vue(1).vehicule[s.Vue(0).assis[0]]);
    const float ecart = v ? ve::Long(ve::Moins(v->pos, s.Joueur(0).pos)) : 1e9f;
    if (ecart > 3) std::printf("  a quatre, son conducteur d'ici %s : la voiture de l'ami est a %.0f m de sa place\n", meurt ? "meurt au volant" : "ne descend pas", ecart);
    CHECK(ecart < 3 && m.etres.count(70) && m.etres[71].dans == 70 && s.Fautes("il ne descend pas"));
}
// Neuf voitures du meme modele prises l'une apres l'autre par le meme joueur : le premier numero resert, loin de la premiere voiture. Chez les autres,
// l'ami est dans la neuvieme, pas dans la premiere restee la-bas.
void NumeroResert() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s, 3);
    for (std::uint64_t id = 80; id < 89; ++id) { s.P(1).monde.Naitre(id, true, kVerte, {60.0f + 25 * static_cast<float>(id - 80), 130, 30}); ++s.P(1).debut; }
    for (std::uint64_t id = 80; id < 89; ++id) {
        s.P(1).monde.Monter(Monde::moi, id, ve::kVolant);
        s.Passe(1600);
        if (id == 88) break;
        s.P(1).monde.Descendre(Monde::moi);
        s.Passe(700);
    }
    s.Passe(2500);
    CHECK(MemesPlaces(s, "la neuvieme du meme modele"));
}
// Une voiture partagee disparait, et le jeu donne sa poignee a une autre, de l'histoire. Elle n'est pas a nous : ni poussee, ni rendue.
void PoigneeReprise() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s, 2);
    s.P(0).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.P(0).roule = 8;
    s.Passe(4000);
    Monde& m = s.P(1).monde;
    const V3 la = ve::Plus(m.etres[10].pos, {9, 6, 0});
    m.Effacer(10);
    m.Naitre(10, true, kCamion, la);
    s.Passe(4000);
    CHECK(ve::Long(ve::Moins(m.etres[10].pos, la)) < 0.1f && !m.etres[10].rendue && !m.etres[10].exclusif && !m.etres[10].chargee);
    CHECK(MemesPlaces(s, "la poignee resert"));
    for (int k : {1, 0}) s.Quitter(k);
    s.Passe(2000);
    CHECK(ve::Long(ve::Moins(m.etres[10].pos, la)) < 0.1f && !m.etres[10].rendue && s.Fautes("la poignee resert"));
}

// Un ami laisse sa voiture a cent cinquante metres du premier et revient pres de lui a pied : la-bas, son ancien corps, simplifie, est reste au volant de
// la copie. Un autre ami prend cette voiture et rentre : il conduit, chez tout le monde, et sa voiture est la.
void CorpsLaisseAuVolant() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s, 3);
    const Lecture lecture(75.0f);
    s.P(1).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(1500);
    s.P(1).roule = 25;
    s.Passe(7000);
    s.P(1).roule = 0;
    s.Passe(2500);
    s.P(1).monde.Descendre(Monde::moi);
    s.Poser(1, {112, 92, 30});
    s.Passe(5000);
    const auto laisses = [&](int k) { int n = 0; for (const auto& l : s.P(k).vehicules.laissees) n += l.ped.lo != 0; return n; };
    CHECK(laisses(0) == 1 && MemesPlaces(s, "revenu a pied"));
    Etre& v = s.P(2).monde.etres[10];
    s.Poser(2, Porte(v));
    s.Passe(1500);
    s.P(2).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(2500);
    v.cap += 3.14159f;
    s.P(2).roule = 25;
    s.Passe(6500);
    s.P(2).roule = 0;
    s.Passe(4000);
    CHECK(ve::Long(ve::Moins(s.Joueur(2).pos, s.Joueur(0).pos)) < 60 && MemesPlaces(s, "un autre ramene la voiture") && !laisses(0));
}

// Il conduit loin du premier. Chez celui-ci, sa copie, trop loin pour un ordre, meurt au volant (un choc, un passant arme). Lui va bien : il descend, puis
// quitte la partie, et la copie est rendue au jeu la ou elle est assise. La voiture s'en va avec elle : elle ne reste pas partagee, un corps au volant.
void CopieMorteAuVolant() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s, 3);
    const Lecture lecture(75.0f);
    s.P(1).monde.Monter(Monde::moi, 21, ve::kVolant);
    s.Passe(1500);
    s.P(1).roule = 25;
    s.Passe(7000);
    s.P(1).roule = 0;
    s.Passe(2500);
    Etre* corps = s.P(0).monde.Lui(s.Vue(0).pantin[1]);
    CHECK(corps && corps->dans);
    if (corps) corps->mort = true, corps->sante = 0;
    s.Passe(300);
    s.P(1).monde.Descendre(Monde::moi);
    s.Passe(1500);
    s.Quitter(1);
    s.Passe(4000);
    CHECK(s.Fautes("sa copie morte au volant, il quitte"));
}

// Un ami arrive en voiture. A peine sa copie assise, le premier part a l'autre bout de la carte (ou quitte la partie, `quitte`) : la voiture, trop jeune,
// ne peut pas encore etre rendue au jeu, et le corps simplifie qui la conduit attend donc avec elle. Rendu seul, il deviendrait un passant au volant.
void VoitureTropJeune(bool quitte) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s, 3);
    const Lecture lecture(75.0f);
    s.P(1).monde.Naitre(40, true, kVerte, {104, 84, 30});  // les autres n'ont pas cette voiture : une copie nait chez eux
    ++s.P(1).debut;
    s.P(1).monde.Monter(Monde::moi, 40, ve::kVolant);
    const auto assis = [&] { const Etre* e = s.P(2).monde.Lui(s.Vue(2).pantin[1]); return e && e->dans && e->siege == ve::kVolant; };
    CHECK(s.Jusque(3000, assis));
    s.Poser(2, {104, 700, 30});
    s.Passe(120);
    if (quitte) s.Quitter(2);
    s.Passe(6000);
    int corps = 0;
    for (const auto& [id, e] : s.P(2).monde.etres) corps += !e.voiture && e.aNous && !e.rendue;
    CHECK(s.Fautes("une voiture trop jeune, un corps au volant") && (!quitte || !corps));
}
// Un ami arrive en voiture, et le premier s'eloigne de cent cinquante metres : la copie, simplifiee, est au volant d'une voiture encore jeune. L'ami meurt
// (0), ou il change de personnage (1), ou le premier quitte la partie (2). La copie est rendue au jeu avec sa voiture, pas avant elle.
void RenduAvecSaVoiture(int comment) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s, 3);
    const Lecture lecture(75.0f);
    s.P(1).monde.Naitre(40, true, kVerte, {104, 84, 30});
    ++s.P(1).debut;
    s.P(1).monde.Monter(Monde::moi, 40, ve::kVolant);
    CHECK(s.Jusque(3000, [&] { const Etre* e = s.P(2).monde.Lui(s.Vue(2).pantin[1]); return e && e->dans && e->siege == ve::kVolant; }));
    s.Poser(2, {104, 230, 30});
    s.Passe(120);
    Etre& e = s.Joueur(1);
    if (comment == 0) e.mort = true, e.sante = 0;
    else if (comment == 1) e.modele ^= 0xFFFF;
    else s.Quitter(2);
    s.Passe(6000);
    CHECK(s.Fautes("sa copie au volant, au loin, rendue au jeu") && (comment != 2 || s.Propre(2, "parti, une copie au volant au loin")));
}
// Un ami meurt a l'arriere d'une voiture. Il revient a la vie, et prend aussitot le volant d'une autre : sa copie ne reste pas morte dans la premiere.
void RevenuAuVolantDUneAutre() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s, 3);
    s.P(0).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(1500);
    s.P(1).monde.Monter(Monde::moi, 10, 1);
    s.Passe(3000);
    Etre& e = s.Joueur(1);
    e.mort = true; e.sante = 0;
    s.Passe(3000);
    e.mort = false; e.sante = 200;
    s.P(1).monde.Monter(Monde::moi, 11, ve::kVolant);  // avant meme que les autres l'aient vu debout
    s.Passe(9000);
    for (int k : {0, 2}) { const Etre* c = s.P(k).monde.Lui(s.Vue(k).pantin[1]); CHECK(c && !c->mort && c->dans); }
    CHECK(MemesPlaces(s, "revenu a la vie au volant d'une autre"));
}
// Il quitte la partie au volant, roule seul deux cents metres, et revient pres d'un ami, toujours au volant. Chez les autres, sa voiture n'est pas celle
// restee la ou il etait parti : il est a sa place en quelques secondes.
void RevenuPlusLoin() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s, 3);
    s.P(1).monde.Monter(Monde::moi, 21, ve::kVolant);
    s.Passe(1500);
    s.P(1).roule = 25;
    s.Passe(8000);
    s.P(1).roule = 0;
    s.Passe(2500);
    s.Quitter(1);
    s.Passe(3000);
    s.P(1).monde.etres[21].cap += 3.14159f;
    s.P(1).roule = 25;
    s.Passe(7300);
    s.P(1).roule = 0;
    s.Passe(1500);
    CHECK(ve::Long(ve::Moins(s.Joueur(1).pos, s.Joueur(0).pos)) < 60);
    CHECK(s.Rejoindre(1));
    s.Passe(7000);
    CHECK(MemesPlaces(s, "revenu au volant, ailleurs"));
}

// La meme chose, mais la place ou il revient n'est pas vide chez le premier : un passant y est debout, ou un ami attend a la portiere. Sa voiture ne
// leur tombe pas dessus, et il est quand meme a sa place.
void PlacePrise(bool ami) {
    if (!hnh_online::ModeStable()) return;  // en classique, les voitures ont toujours ete deplacees d'un coup
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s, 3);
    Etre& sienne = s.P(1).monde.etres[21];
    s.P(1).monde.Monter(Monde::moi, 21, ve::kVolant);
    s.Passe(1500);
    s.P(1).roule = 25;
    s.Passe(8000);
    s.P(1).roule = 0;
    s.Passe(2500);
    s.Quitter(1);
    s.Passe(3000);
    sienne.cap += 3.14159f;
    s.P(1).roule = 25;
    s.Passe(7300);
    s.P(1).roule = 0;
    s.Passe(1500);
    const V3 la = sienne.pos;
    s.Poser(0, {la.x + 25, la.y, 30});
    s.Poser(2, ami ? Porte(sienne, 1.6f, 0.4f) : V3{la.x + 28, la.y + 3, 30});
    if (!ami) s.P(0).monde.etres[20].pos = la;
    s.Passe(2500);
    CHECK(s.Rejoindre(1));
    Monde& m = s.P(0).monde;
    int dessus = 0;
    for (int n = 0; n < 9000; ++n) {
        std::map<std::uint64_t, V3> avant;
        for (const auto& [id, e] : m.etres) if (e.voiture) avant[id] = e.pos;
        s.Passe(1);
        for (const auto& [id, v] : m.etres) {
            if (!v.voiture || !avant.count(id) || ve::Long(ve::Moins(v.pos, avant[id])) < 15) continue;
            for (const auto& [qui, p] : m.etres) {
                const auto coupe = m.ecartes.find({qui, id});  // 1.17 : elle y est posee tout de suite, et ne le touche pas (Dessous)
                if (coupe != m.ecartes.end() && m.ms - coupe->second <= 45) continue;
                const V3 d = ve::Moins(p.pos, v.pos);
                dessus += !p.voiture && !p.dans && std::fabs(std::cos(v.cap) * d.y - std::sin(v.cap) * d.x) < 2.6f && std::fabs(std::cos(v.cap) * d.x + std::sin(v.cap) * d.y) < 1.3f;
            }
        }
    }
    CHECK(!dessus && MemesPlaces(s, ami ? "un ami attendait la" : "un passant etait la"));
}

// Le premier a conduit une voiture, et l'a laissee garee. Un autre en prend le volant pendant que son menu ne tourne pas, et part avec. Quand il demande,
// l'hote la connait vide, a l'ancienne place, et ne lui donne pas ce numero : elle en prend un a lui, et tout le monde le voit conduire.
void NumeroDUnAutre() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s, 3);
    s.P(1).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(1500);
    s.P(1).monde.Descendre(Monde::moi);
    s.Poser(1, {90, 70, 30});
    s.Passe(2500);
    s.P(2).charge = true;
    s.Passe(200);
    s.P(2).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.P(2).roule = 20;
    s.Passe(3000);
    s.P(2).roule = 0;
    s.P(2).charge = false;
    CHECK(ve::Long(ve::Moins(s.Joueur(2).pos, {100, 100, 30})) > 40);
    s.Passe(12000);
    CHECK(s.Vue(0).assis[2] && s.Vue(1).assis[2] && MemesPlaces(s, "parti avec la voiture d'un autre"));
}
// Deux joueurs prennent le volant de la meme voiture a deux places, chacun dans son jeu ; le menu du second ne tournait pas, et le passager est deja la.
// Il n'y a pas de place pour lui : il descend. L'ordre, redonne sans arret, faisait recommencer sa sortie, et il ne sortait jamais.
void PlusDePlace() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s, 3);
    for (int k = 0; k < kPcs; ++k) s.P(k).monde.etres[10].modele = kDeux, s.P(k).monde.etres[10].places = Places(kDeux);
    s.P(2).charge = true;
    s.Passe(200);
    s.P(2).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.P(1).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(1500);
    s.P(0).monde.Monter(Monde::moi, 10, 0);
    s.Passe(2500);
    s.P(2).charge = false;
    s.Passe(9000);
    CHECK(!s.Joueur(2).dans && Dedans(s, 1, ve::kVolant) && Dedans(s, 0, 0) && s.Fautes("plus de place pour lui"));
    s.Poser(2, {90, 70, 30});
    s.Passe(2500);
    CHECK(MemesPlaces(s, "plus de place pour lui"));
}
// Pareil, mais la voiture qu'il a laissee derriere lui n'est pas vide : un ami y est encore passager (0), ou un autre la conduit (1). Les deux voitures ont
// chacune leur numero, et chacun voit les deux.
void DeuxVoituresUnNumero(bool conduite) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s);
    s.P(1).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(1500);
    s.P(3).monde.Monter(Monde::moi, 10, 1);
    s.Passe(2500);
    CHECK(Assis4(s, 10) == 2);
    s.P(2).charge = true;
    s.Passe(200);
    if (!conduite) {
        s.P(1).monde.Descendre(Monde::moi);
        s.Poser(1, {90, 70, 30});
    }
    s.Passe(1500);
    if (Etre* e = s.P(2).monde.Lui(s.Vue(2).pantin[1]); e && e->dans) s.P(2).monde.Descendre(s.Vue(2).pantin[1].lo);
    s.P(2).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.P(2).roule = 20;
    s.Passe(3500);
    s.P(2).roule = 0;
    s.P(2).charge = false;
    CHECK(ve::Long(ve::Moins(s.Joueur(2).pos, {100, 100, 30})) > 40);
    s.Passe(14000);
    CHECK(s.Vue(0).assis[2] && s.Vue(0).assis[2] != s.Vue(0).assis[3] && MemesPlaces(s, conduite ? "la meme voiture, conduite par deux" : "la meme voiture, un ami encore dedans"));
}
// Dans un seul des quatre jeux, deux places sont echangees : je suis au volant, et la copie du conducteur est a ma place. Chacun reprend la sienne.
void PlacesEchangees() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s, 3);
    s.P(0).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(1500);
    s.P(2).monde.Monter(Monde::moi, 10, 0);
    s.Passe(3000);
    CHECK(Assis4(s, 10) == 2 && MemesPlaces(s, "avant l'echange"));
    Etre* lui = s.P(2).monde.Lui(s.Vue(2).pantin[0]);
    CHECK(lui && lui->dans);
    if (!lui) return;
    lui->siege = 0;
    s.Joueur(2).siege = ve::kVolant;
    s.Passe(12000);
    CHECK(Assis4(s, 10) == 2 && Dedans(s, 2, 0) && MemesPlaces(s, "apres l'echange"));
}

// Pareil, mais le conducteur meurt juste avant que sa copie recoive l'ordre de descendre. On ne demande rien a un mort.
void EchangeAvecUnMort() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s, 3);
    s.P(0).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(1500);
    s.P(2).monde.Monter(Monde::moi, 10, 0);
    s.Passe(3000);
    Etre* lui = s.P(2).monde.Lui(s.Vue(2).pantin[0]);
    CHECK(lui && lui->dans);
    if (!lui) return;
    lui->siege = 0;
    s.Joueur(2).siege = ve::kVolant;
    s.Passe(1800);  // pendant les deux secondes d'attente
    s.Joueur(0).mort = true;
    s.Joueur(0).sante = 0;
    s.Passe(8000);
    CHECK(s.Fautes("un echange avec un mort"));
}

// Un ami pilote un helicoptere, un autre est a cote de lui, les deux derniers regardent du sol. Il decolle, avance en tournant, reste en l'air sans bouger,
// puis se pose. Chez tout le monde il est a sa hauteur ; le passager vole avec lui. Avant, la hauteur etait laissee a la route : il restait par terre.
void EnHelicoptere() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s);
    for (int k = 0; k < kPcs; ++k) { s.P(k).monde.Naitre(45, true, kHelicoptere, {104, 84, 30}); ++s.P(k).debut; }
    s.P(1).monde.Monter(Monde::moi, 45, ve::kVolant);
    s.Passe(1500);
    s.P(2).monde.Monter(Monde::moi, 45, 0);
    s.Passe(2000);
    CHECK(Assis4(s, 45) == 2 && MemesPlaces(s, "dans un helicoptere pose"));
    Pc& p = s.P(1);
    float pire = 0, passager = 0, plusHaut = 0;
    const auto vol = [&](float roule, float vire, float monte, std::uint32_t duree) {
        p.roule = roule, p.vire = vire, p.monte = monte;
        for (std::uint32_t t = 0; t < duree; t += 50) {
            s.Passe(50);
            const Etre& vrai = s.P(1).monde.etres[45];
            plusHaut = std::max(plusHaut, vrai.pos.z);
            for (int k : {0, 2, 3}) if (const Etre* v = s.P(k).monde.Lui(s.Vue(k).vehicule[s.Vue(1).assis[1]])) {
                pire = std::max(pire, std::fabs(v->pos.z - vrai.pos.z));
                if (k == 2) passager = std::max(passager, std::fabs(s.Joueur(2).pos.z - vrai.pos.z));
            }
        }
    };
    vol(0, 0, 5, 6000);
    vol(15, 0.3f, 1, 6000);
    vol(0, 0, 0, 6000);
    if (plusHaut < 60 || pire > 2.5f || passager > 2.5f) std::printf("  a quatre, en helicoptere : il monte a %.0f m, et sa copie est a %.1f m de sa hauteur (chez le passager, %.1f m)\n", plusHaut, pire, passager);
    CHECK(plusHaut > 60 && pire <= 2.5f && passager <= 2.5f && Assis4(s, 45) == 2 && s.Fautes("en vol"));
    CHECK(MemesPlaces(s, "arrete en l'air"));
    vol(0, 0, -5, static_cast<std::uint32_t>((s.P(1).monde.etres[45].pos.z - 30) * 200));
    p.monte = 0;
    s.Passe(2000);
    CHECK(MemesPlaces(s, "repose au sol"));
    ToutLeMondeDescend(s);
    s.Passe(2000);
    for (int k = 0; k < kPcs; ++k) CHECK(std::fabs(s.P(k).monde.etres[45].pos.z - 30) < 0.5f);
    CHECK(MemesPlaces(s, "descendus de l'helicoptere"));
}

void VoituresAQuatre() {
    QuatreEnsemble(2, 280);
    QuatreEnsemble(5, 2300);
    QuatreEnsemble(5, 10000);  // l'animation n'aboutit jamais : chacun est assis directement, deux secondes et demie apres
    QuatreAuVolant();
    DeuxPlaces();
    Arrachage();
    Vol(false);
    Vol(true);
    ArriveeEnRoute();
    ConducteurQuiPart();
    MourirEtExploser();
    VehiculeLong();
    CopieReprise();
    for (float a : {0.0f, 75.0f, 1e9f}) if (a != 75.0f || hnh_online::ModeStable()) VenirDeLoin(a);
    VolAuLoin();
    CopieSourde(false);
    CopieSourde(true);
    CopieRetiree();
    SiegeQuiManque();
    UneSeuleBloquee(false);
    UneSeuleBloquee(true);
    IlNeDescendPas(false);
    IlNeDescendPas(true);
    NumeroResert();
    PoigneeReprise();
    CorpsLaisseAuVolant();
    CopieMorteAuVolant();
    VoitureTropJeune(false);
    VoitureTropJeune(true);
    for (int comment : {0, 1, 2}) RenduAvecSaVoiture(comment);
    RevenuAuVolantDUneAutre();
    RevenuPlusLoin();
    PlacePrise(false);
    PlacePrise(true);
    NumeroDUnAutre();
    PlusDePlace();
    DeuxVoituresUnNumero(false);
    DeuxVoituresUnNumero(true);
    PlacesEchangees();
    EchangeAvecUnMort();
    if (hnh_online::ModeStable()) EnHelicoptere();
}

}  // namespace quatre
