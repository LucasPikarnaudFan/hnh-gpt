// HNH en ligne, a deux puis a quatre (1.16.1) : ce que fait un joueur a pied se voit chez tous les autres. Inclus par hnh_online_quatre_tests.hpp.
// Le vrai joueur est imite par Monde::Faire ; sa copie, chez les autres, ne fait que ce que le menu demande au jeu. Sur la 1.16.0, le saut sur place et le
// coup dans le vide echouent ici : le premier n'etait jamais dit, le second jamais envoye.
#pragma once
#if __has_include("../samples/trainer/hnh_online_gestes.hpp")
#define HNH_BANC_GESTES 1
#endif

namespace quatre {
namespace gestuelle {

struct Reseau { int joueurs; std::uint32_t trajet, perte, renvoi, delai; const char* nom; };  // delai : ce qu'on laisse a un geste pour se voir
constexpr Reseau kReseaux[] = {{2, 40, 2, 0, 600, "a deux"}, {4, 40, 2, 0, 700, "a quatre"}, {2, 90, 25, 20, 1000, "a deux, mauvais reseau"}, {4, 90, 25, 20, 1300, "a quatre, mauvais reseau"}};

struct Depuis { std::uint32_t t[kPcs]; };  // a l'horloge de chacun
Depuis Ici(Soiree& s) { Depuis d{}; for (int k = 0; k < kPcs; ++k) d.t[k] = s.P(k).monde.ms; return d; }
Etre* Copie(Soiree& s, int k, int j) { return s.P(k).monde.Lui(s.Vue(k).pantin[j]); }
int Vus(Soiree& s, int k, int j, int geste, const Depuis& d) {  // combien de fois ce geste s'est vu chez k, sur la copie de j
    const Etre* e = Copie(s, k, j);
    int n = 0;
    if (e) for (const Action& a : e->actions) n += a.geste == geste && static_cast<std::int32_t>(a.quand - d.t[k]) >= 0;
    return e ? n : -1;
}
bool Partout(Soiree& s, const Reseau& r, int j, int geste, const Depuis& d, int moins, int plus, const char* quoi) {
    bool bon = true;
    for (int k = 0; k < r.joueurs; ++k) {
        const int n = k == j ? moins : Vus(s, k, j, geste, d);
        if (n >= moins && n <= plus) continue;
        std::printf("  gestes, %s : %s du joueur %d vu %d fois chez le joueur %d, au lieu de %d a %d\n", r.nom, quoi, j + 1, n, k + 1, moins, plus);
        bon = false;
    }
    return bon;
}
template <class F> bool Chacun(Soiree& s, const Reseau& r, int j, const char* quoi, F&& vrai) {
    bool bon = true;
    for (int k = 0; k < r.joueurs; ++k) {
        const Etre* e = k == j ? nullptr : Copie(s, k, j);
        if (k == j || (e && vrai(*e, s.P(k).monde))) continue;
        std::printf("  gestes, %s : %s du joueur %d ne se voit pas chez le joueur %d\n", r.nom, quoi, j + 1, k + 1);
        bon = false;
    }
    return bon;
}
void Fait(Soiree& s, int j, int geste, std::uint32_t duree) { s.P(j).monde.Faire(s.Joueur(j), geste, duree); }
void Coup(Soiree& s, int j, std::uint32_t numero, std::uint64_t cible = 0) {
    s.Joueur(j).corps.coup = numero, s.Joueur(j).corps.cible = cible;
    Fait(s, j, numero == kEcrase ? kGPied : kGPoing, 600);
}
int SansSuite(Soiree& s, int n) { int passees = 0; for (int k = 0; k < n; ++k) passees += s.P(k).monde.blessures; return passees + s.cable.passes[HNH_EV_DEGATS]; }

#ifdef HNH_BANC_GESTES
namespace ge = hnh_online::gestes;
// La memoire du jeu, imitee : le coup en cours et l'etat accroupi. `sait` : 2 tout, 1 rien (la hauteur de la tete reste), 0 rien du tout, 3 elle ment :
// une autre version du jeu, ou « accroupi » se lit toujours.
struct Memoires {
    explicit Memoires(int sait) {
        ge::Essai().coup = sait == 2 ? +[](const Ref& r, std::uint32_t& numero, bool& subi) {
            const Etre* e = g_m->Lui(r);
            if (!e || !EnCoup(*g_m, *e) || !e->corps.coup) return false;
            numero = e->corps.coup, subi = e->corps.subi;
            return true;
        } : +[](const Ref&, std::uint32_t&, bool&) { return false; };
        ge::Essai().accroupi = sait == 2 ? +[](const Ref& r) { const Etre* e = g_m->Lui(r); return e ? static_cast<int>(e->corps.bas) : -1; } : sait == 3 ? +[](const Ref&) { return 1; } : +[](const Ref&) { return -1; };
    }
    ~Memoires() { ge::Essai() = {}; }
};
const ge::Bilan& Bilan(Soiree& s, int k) { return s.P(k).pantins.gestes.bilan; }
bool Choisir(Soiree& s, int k, std::uint32_t choix) { const Soiree::Chez ici(s, k); return ge::Choisir(const_cast<hnh_online::Contexte&>(s.P(k).partie.Ici()), choix); }
#else
struct Memoires { explicit Memoires(int) {} };
#endif

std::unique_ptr<Soiree> Debut(const Reseau& r) {
    auto s = std::make_unique<Soiree>();
    Arrivent(*s, r.joueurs);
    s->cable.kTrajet = r.trajet, s->cable.perte = r.perte, s->cable.renvoi = r.renvoi;
    const V3 places[kPcs] = {{100, 60, 30}, {106, 60, 30}, {103, 66, 30}, {97, 66, 30}};
    for (int k = 0; k < r.joueurs; ++k) s->Poser(k, places[k]), s->Joueur(k).cap = 0;
    s->Passe(4000);
    CHECK(s->Fautes("au debut des gestes"));
    return s;
}
void Finir(Soiree& s, const Reseau& r, const char* ou) {
    s.Passe(3000);
    CHECK(s.Pareil(ou) && s.Fautes(ou) && s.cable.refus.empty() && !s.cable.mauvais);
    for (int k = r.joueurs - 1; k >= 0; --k) s.Quitter(k);
    s.Passe(5000);
    for (int k = 0; k < r.joueurs; ++k) CHECK(s.Propre(k, ou) && s.P(k).monde.coupsDesPassants == 1.0f);
}

// ------------------------------------------------------------------ les deux demandes du joueur, a tous les niveaux pour le saut
void Sauter(const Reseau& r) {
    const Memoires memoire(2);
    const auto soiree = Debut(r);
    Soiree& s = *soiree;
    for (int j = 0; j < r.joueurs; ++j) {  // sur place, chacun son tour : une fois, pas deux
        const Depuis d = Ici(s);
        Fait(s, j, kGSaut, 700);
        s.Passe(r.delai);
        CHECK(Partout(s, r, j, kGSaut, d, 1, 1, "le saut sur place"));
        s.Passe(1500);
        CHECK(Partout(s, r, j, kGSaut, d, 1, 1, "le saut sur place, plus tard"));
    }
    // en courant : le jeu le dit lui-meme, et la copie ne perd pas son chemin
    for (int j = 0; j < r.joueurs; ++j) s.P(j).marche = 4;
    s.Passe(2000);
    Depuis d = Ici(s);
    for (int j = 0; j < r.joueurs; ++j) Fait(s, j, kGSaut, 700), s.Passe(60);
    s.Passe(r.delai + 800);
    for (int j = 0; j < r.joueurs; ++j) CHECK(Partout(s, r, j, kGSaut, d, 1, 1, "le saut en courant"));
    for (int j = 0; j < r.joueurs; ++j) s.P(j).marche = 0;
    s.Passe(3000);
    CHECK(s.Pareil("apres le saut en courant") && s.Fautes("sauter"));
    // dix de suite, sans attendre
    d = Ici(s);
    for (int n = 0; n < 10; ++n) Fait(s, 1, kGSaut, 700), s.Passe(950);
    s.Passe(r.delai);
    CHECK(Partout(s, r, 1, kGSaut, d, r.renvoi ? 7 : 10, 10, "dix sauts de suite"));
    // un ascenseur, une cote : il monte sans sauter
    d = Ici(s);
    for (int n = 0; n < 300; ++n) s.Joueur(0).pos.z += 0.02f, s.Passe(10);
    s.Passe(r.delai);
    CHECK(Partout(s, r, 0, kGSaut, d, 0, 0, "un ascenseur"));
    for (int n = 0; n < 300; ++n) s.Joueur(0).pos.z -= 0.02f, s.Passe(10);
    Finir(s, r, "la fin des sauts");
}
void Frapper(const Reseau& r) {
    const Memoires memoire(2);
    const auto soiree = Debut(r);
    Soiree& s = *soiree;
    const bool montre = pa::Montre(2);
    const int un = montre ? 1 : 0;
    for (int j = 0; j < r.joueurs; ++j) {  // dans le vide
        const Depuis d = Ici(s);
        Coup(s, j, j % 2 ? kCrochet : kDirect);
        s.Passe(r.delai);
        CHECK(Partout(s, r, j, kGPoing, d, un, un, "le coup de poing dans le vide"));
        s.Passe(2000);
        CHECK(Partout(s, r, j, kGPoing, d, un, un, "le coup dans le vide, plus tard"));
        if (montre) CHECK(Chacun(s, r, j, "le meme coup", [&](const Etre& e, const Monde& m) { return e.corps.coup == s.Joueur(j).corps.coup && m.coupsDesPassants == 1.0f; }));
    }
    CHECK(SansSuite(s, r.joueurs) == 0 && s.cable.passes[HNH_EV_COUP] == 0 && s.Fautes("frapper dans le vide"));
    if (!montre) return Finir(s, r, "la fin des coups");
    // un enchainement : trois coups differents en une seconde et demie
    for (int k = 1; k < r.joueurs; ++k) if (Etre* e = Copie(s, k, 0)) e->corps.donnes.clear();
    for (const std::uint32_t coup : {kDirect, kCrochet, kDirect}) Coup(s, 0, coup), s.Passe(500);
    s.Passe(r.delai);
    CHECK(Chacun(s, r, 0, "l'enchainement", [&](const Etre& e, const Monde&) { return e.corps.donnes.size() >= (r.renvoi ? 2u : 3u) && e.corps.donnes.size() <= 4; }));
    // le jeu laisse tomber les deux premiers appels : redemande, il part, une fois
    for (int k = 1; k < r.joueurs; ++k) s.P(k).monde.coupsSourds = 2;
    Depuis d = Ici(s);
    Coup(s, 0, kCrochet);
    s.Passe(r.delai + 300);
    CHECK(Partout(s, r, 0, kGPoing, d, 1, 1, "le coup redemande"));
    s.Passe(1500);
    // sur un joueur : le coup se voit une fois, la blessure compte une fois, et aucun bras ne se tend en plus
    s.Poser(1, {100, 61.1f, 30});
    s.Passe(3000);
    int bras[kPcs] = {};
    for (int k = 0; k < r.joueurs; ++k) bras[k] = s.P(k).monde.gestes;
    const int vie = s.Joueur(1).sante, deja = s.P(1).monde.blessures;
    d = Ici(s);
    Coup(s, 0, kDirect, s.Vue(0).pantin[1].lo);
    s.Passe(200);
    s.Frapper(0, 1, 15);
    s.Passe(r.delai + 600);
    CHECK(Partout(s, r, 0, kGPoing, d, 1, 1, "le coup sur un joueur"));
    CHECK(s.Joueur(1).sante == vie - 15 && s.P(1).monde.blessures == deja + 1 && s.cable.passes[HNH_EV_COUP] == 1);
    for (int k = 0; k < r.joueurs; ++k) CHECK(s.P(k).monde.gestes == bras[k]);
    // il le recoit : son corps le joue dans la meme table, mais ce n'est pas lui qui frappe
    d = Ici(s);
    s.Joueur(1).corps.subi = true;
    Coup(s, 1, kCrochet);
    s.Passe(r.delai + 300);
    s.Joueur(1).corps.subi = false;
    CHECK(Partout(s, r, 1, kGPoing, d, 0, 0, "un coup recu"));
    // sur un passant debout, puis par terre : le pied
    s.Poser(1, {106, 60, 30});
    s.Poser(0, {119, 95, 30});
    s.Passe(6000);
    d = Ici(s);
    Coup(s, 0, kDirect, 20);
    s.Passe(r.delai);
    CHECK(Partout(s, r, 0, kGPoing, d, 1, 1, "le coup sur un passant"));
    s.Passe(1500);
    s.P(0).monde.etres[20].corps.chiffon = s.P(0).monde.ms + 5000;
    d = Ici(s);
    Coup(s, 0, kEcrase, 20);
    s.Passe(r.delai);
    CHECK(Partout(s, r, 0, kGPied, d, 1, 1, "le coup de pied a terre"));
    s.Passe(1500);
    Finir(s, r, "la fin des coups");
}
// Ce jeu ne dit pas quel coup : le bras se tend, comme en 1.16.0, et rien d'autre.
void FrapperSansLire(const Reseau& r) {
    if (!pa::Montre(2)) return;
    const Memoires memoire(1);
    const auto soiree = Debut(r);
    Soiree& s = *soiree;
    const Depuis d = Ici(s);
    Coup(s, 0, kDirect);
    s.Passe(r.delai);
    CHECK(Partout(s, r, 0, kGPoing, d, 1, 1, "le bras, sans lire le coup"));
    s.Passe(1500);
    CHECK(Chacun(s, r, 0, "aucun coup invente", [](const Etre& e, const Monde& m) { return e.corps.donnes.empty() && m.coupsDesPassants == 1.0f; }));
    Finir(s, r, "la fin du bras");
}

#ifdef HNH_BANC_GESTES
// ------------------------------------------------------------------ le reste
// Le menu se tait un quart de seconde (hnh_passage.h), au pire moment : juste apres l'image ou la copie allait lever le bras. Trouve par « vie » (soirees 46, 65,
// 128 et 164) : le geste etait compte montre, et fini avant que son bras ait bouge.
void Grenade(Soiree& s, int sorte);
void LeMenuSeTait(const Reseau& r) {
    if (!pa::Montre(2)) return;
    const Memoires memoire(1);
    const auto soiree = Debut(r);
    Soiree& s = *soiree;
    std::uint32_t vus[kPcs][kPcs] = {}, jusqua[kPcs] = {}, silence = 230;
    int silences = 0;
    s.apres = [&](int k) {
        if (jusqua[k] && static_cast<std::int32_t>(s.cable.ms - jusqua[k]) >= 0) s.P(k).muet = false, jusqua[k] = 0;
        for (int j = 0; j < r.joueurs; ++j)
            if (const ge::Vers& v = s.P(k).pantins.gestes.vers[j]; j != k && v.actif && v.cours.suite != vus[k][j])
                vus[k][j] = v.cours.suite, jusqua[k] = s.cable.ms + silence, s.P(k).muet = true, ++silences;
    };
    for (int n = 0; n < 3; ++n) {
        const Depuis d = Ici(s);
        Coup(s, 0, kDirect);
        s.Passe(r.delai + 300);
        CHECK(Partout(s, r, 0, kGPoing, d, 1, 1, "le bras, quand le menu se tait"));
        s.Passe(1200);
    }
    CHECK(silences == 3 * (r.joueurs - 1));
    // une grenade : son bras reste leve un peu plus longtemps que ce silence, et une image lente fait le reste
    s.Joueur(1).arme = kGrenade;
    s.Passe(2500);
    silence = 265;
    Depuis d = Ici(s);
    Grenade(s, 37);
    s.Passe(r.delai + 300);
    CHECK(Partout(s, r, 1, kGLancer, d, 1, 3, "le bras qui lance, quand le menu se tait"));
    s.Joueur(1).arme = kPoing;
    s.Passe(2500);
    // plus d'une seconde : trop tard, il est oublie, et le journal ne le dit pas montre
    unsigned montres[kPcs] = {}, oublies[kPcs] = {};
    for (int k = 0; k < r.joueurs; ++k) montres[k] = Bilan(s, k).montres, oublies[k] = Bilan(s, k).oublies;
    silence = 1300;
    d = Ici(s);
    Coup(s, 0, kDirect);
    s.Passe(r.delai + 2200);
    CHECK(Partout(s, r, 0, kGPoing, d, 0, 0, "un bras trop vieux"));
    for (int k = 1; k < r.joueurs; ++k) CHECK(Bilan(s, k).montres == montres[k] && Bilan(s, k).oublies == oublies[k] + 1);
    s.apres = nullptr;
    for (int k = 0; k < kPcs; ++k) s.P(k).muet = false;
    Finir(s, r, "la fin des silences");
}
void SAccroupir(const Reseau& r, int sait) {
    const Memoires memoire(sait);
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    if (!sait) for (auto& p : s.pc) p->monde.absentes.insert(shvi::sdk::EngineHash("GET_ENTITY_BONE_INDEX_BY_NAME"));
    Arrivent(s, r.joueurs);
    s.cable.kTrajet = r.trajet, s.cable.perte = r.perte, s.cable.renvoi = r.renvoi;
    for (int k = 0; k < r.joueurs; ++k) s.Poser(k, {100 + 5 * static_cast<float>(k), 60, 30}), s.Joueur(k).cap = 0;
    s.Passe(4000);
    const bool voit = pa::Montre(sait == 2 ? 1 : 2) && sait;  // au niveau 1, seule la memoire du jeu le dit
    const auto bas = [&](bool oui, const char* quoi) { return Chacun(s, r, 1, quoi, [&](const Etre& e, const Monde&) { return e.corps.bas == oui; }); };
    CHECK(bas(false, "debout"));
    s.Joueur(1).corps.bas = true;
    s.Passe(r.delai + 200);
    CHECK(bas(voit, "accroupi"));
    s.P(1).marche = 1.2f;  // il avance accroupi : il y reste, et sa copie avance aussi
    int manque = 0;
    for (int n = 0; n < 20; ++n) { s.Passe(500); for (int k = 0; k < r.joueurs; ++k) if (k != 1) manque += Copie(s, k, 1) && Copie(s, k, 1)->corps.bas != voit; }
    CHECK(manque == 0);
    s.P(1).marche = 0;
    s.Passe(2500);
    CHECK(s.Pareil("accroupi, il a avance") && s.Fautes("accroupi"));
    if (voit) {  // il vise accroupi : l'ordre de visee le redresse, il est redit
        s.Joueur(1).arme = kPistolet;
        s.Passe(2500);
        s.P(1).monde.vise = true;
        s.Passe(1000);
        int la = 0, vues = 0;
        for (int n = 0; n < 40; ++n) {
            s.P(1).tourne = n / 10 % 2 ? 0.6f : -0.6f;
            s.Passe(50);
            for (int k = 0; k < r.joueurs; ++k) if (const Etre* e = k == 1 ? nullptr : Copie(s, k, 1)) ++vues, la += e->corps.bas;
        }
        s.P(1).tourne = 0;
        CHECK(vues && la * 10 >= vues * 8);
        s.P(1).monde.vise = false;
        s.Joueur(1).arme = kPoing;
        s.Passe(1500);
    }
    s.Joueur(1).corps.bas = false;
    s.Passe(r.delai + 300);
    CHECK(bas(false, "il se redresse"));
    Finir(s, r, "la fin, accroupi");
}
void Tomber(const Reseau& r) {
    const Memoires memoire(2);
    const auto soiree = Debut(r);
    Soiree& s = *soiree;
    // renverse : couche tant qu'il l'est, puis debout, et il repart
    s.P(1).marche = 1.5f;
    s.Passe(1000);
    Depuis d = Ici(s);
    s.P(1).marche = 0;
    s.Joueur(1).corps.chiffon = s.P(1).monde.ms + 4000;
    Fait(s, 1, kGChute, 4000);
    s.Passe(250 + r.delai);
    const bool couche = pa::Montre(2), baisse = pa::Montre(1);
    CHECK(couche ? Partout(s, r, 1, kGChute, d, 1, 1, "il tombe") : Partout(s, r, 1, kGAccroupi, d, baisse, baisse, "il se baisse"));
    int debout = 0;
    for (std::uint32_t passe = 250 + r.delai; passe < 3900; passe += 100) {
        s.Passe(100);
        for (int k = 0; k < r.joueurs; ++k) if (const Etre* e = k == 1 ? nullptr : Copie(s, k, 1)) debout += !e->EnTrain(kGChute, s.P(k).monde.ms);
    }
    CHECK(!couche || !debout);
    s.Passe(1600 + r.delai);
    CHECK(Chacun(s, r, 1, "releve", [](const Etre& e, const Monde& m) { return !e.EnTrain(kGChute, m.ms); }));
    s.P(1).marche = 1.5f;
    s.Passe(3000);
    s.P(1).marche = 0;
    s.Passe(2500);
    CHECK(s.Pareil("il repart") && s.Fautes("renverse"));
    // il trebuche un instant : rien a montrer
    d = Ici(s);
    s.Joueur(0).corps.chiffon = s.P(0).monde.ms + 100;
    s.Passe(r.delai + 500);
    CHECK(Partout(s, r, 0, kGChute, d, 0, 0, "un faux pas"));
    // un muret : la copie le passe au meme endroit
    s.Poser(1, {106, 60, 30});
    s.Passe(5000);
    s.P(1).marche = 1.5f;
    s.Passe(2000);
    d = Ici(s);
    Fait(s, 1, kGFranchir, 900);
    s.Passe(900 + r.delai);
    CHECK(Partout(s, r, 1, kGFranchir, d, couche, couche, "le muret"));
    s.P(1).marche = 0;
    s.Passe(3500);
    CHECK(s.Pareil("apres le muret") && s.Fautes("le muret"));
    Finir(s, r, "la fin des chutes");
}
// Il court et tombe d'un toit : sa copie s'arreterait au bord. Elle saute dans le vide au meme endroit, sans etre posee en bas d'un coup.
void TomberDeHaut(const Reseau& r) {
    if (!pa::Montre(2)) return;
    const Memoires memoire(2);
    const auto soiree = Debut(r);
    Soiree& s = *soiree;
    for (auto& p : s.pc) p->monde.bord = 70, p->monde.enBas = 22;
    s.Poser(1, {106, 64, 30});
    s.Passe(4000);
    s.P(1).marche = 4;
    CHECK(s.Jusque(5000, [&] { return s.Joueur(1).pos.y > 70; }));
    const Depuis d = Ici(s);
    Fait(s, 1, kGChute, 1300);
    for (int n = 0; n < 130; ++n) s.Joueur(1).pos.z = std::max(22.0f, s.Joueur(1).pos.z - 0.0615f), s.Passe(10);
    s.Joueur(1).pos.z = 22;
    s.P(1).marche = 0;
    s.Passe(r.delai);
    CHECK(Partout(s, r, 1, kGSaut, d, 1, 1, "le saut dans le vide"));
    s.Passe(4000);
    CHECK(Chacun(s, r, 1, "en bas", [&](const Etre& e, const Monde&) { return ve::Long(ve::Moins(e.pos, s.Joueur(1).pos)) < 1.5f; }));
    for (auto& p : s.pc) p->monde.bord = 0;
    Finir(s, r, "la fin du toit");
}
void RoulerCouvrirRecharger(const Reseau& r) {
    const Memoires memoire(2);
    const auto soiree = Debut(r);
    Soiree& s = *soiree;
    const int un = pa::Montre(1), deux = pa::Montre(2);
    s.P(1).marche = 4;
    s.Passe(1000);
    Depuis d = Ici(s);
    Fait(s, 1, kGRoulade, 800);
    s.Passe(r.delai);
    CHECK(Partout(s, r, 1, kGAccroupi, d, un, un, "la roulade"));
    s.Passe(1200);
    s.P(1).marche = 0;
    CHECK(Chacun(s, r, 1, "releve apres la roulade", [](const Etre& e, const Monde&) { return !e.corps.bas; }));
    s.Passe(3000);
    // a couvert, douze secondes ; puis il en sort
    d = Ici(s);
    Fait(s, 1, kGCouverture, 12000);
    s.Passe(r.delai + 250);
    CHECK(Partout(s, r, 1, kGCouverture, d, deux, deux, "la couverture"));
    s.Passe(11000 - r.delai);
    CHECK(!deux || Chacun(s, r, 1, "toujours a couvert", [](const Etre& e, const Monde& m) { return e.EnTrain(kGCouverture, m.ms) != nullptr; }));
    s.Passe(1000);
    s.P(1).marche = 2;
    s.Passe(2000);
    s.P(1).marche = 0;
    s.Passe(3000);
    CHECK(Chacun(s, r, 1, "sorti", [](const Etre& e, const Monde& m) { return !e.EnTrain(kGCouverture, m.ms); }) && s.Pareil("sorti de sa couverture") && s.Fautes("la couverture"));
    // recharger, debout ; puis en marchant : rien, et la copie n'est pas arretee pour autant
    s.Joueur(1).arme = kPistolet;
    s.Passe(3000);
    d = Ici(s);
    Fait(s, 1, kGRecharge, 1500);
    s.Passe(r.delai + 200);
    CHECK(Partout(s, r, 1, kGRecharge, d, deux, deux, "la recharge"));
    s.Passe(2500);
    s.P(1).marche = 1.5f;
    s.Passe(1000);
    d = Ici(s);
    Fait(s, 1, kGRecharge, 1500);
    s.Passe(2500);
    CHECK(Partout(s, r, 1, kGRecharge, d, 0, 0, "la recharge en marchant"));
    s.P(1).marche = 0;
    s.Joueur(1).arme = kPoing;
    s.Passe(2500);
    Finir(s, r, "la fin de la couverture");
}
void Grenade(Soiree& s, int sorte) {  // le joueur 2 : le bras, une seconde et demie de vol, puis l'explosion a son endroit
    Monde& m = s.P(1).monde;
    m.lance = ve::Plus(s.Joueur(1).pos, {0, 1, 1});
    m.lanceJusqua = m.ms + 1500;
    for (int n = 0; n < 150; ++n) m.lance = ve::Plus(m.lance, {0.02f, 0.08f, -0.006f}), s.Passe(10);
    m.eclat = m.lance, m.eclatSorte = sorte, m.eclatA = m.ms;
}
void Lancer(const Reseau& r) {
    const Memoires memoire(2);
    const auto soiree = Debut(r);
    Soiree& s = *soiree;
    const int deux = pa::Montre(2);
    s.Joueur(1).arme = kGrenade;
    s.Passe(2500);
    int vues[kPcs] = {};
    for (int k = 0; k < r.joueurs; ++k) vues[k] = s.P(k).monde.eclatsVus;
    const Depuis d = Ici(s);
    Grenade(s, 37);
    s.Passe(r.delai + 300);
    CHECK(Partout(s, r, 1, kGLancer, d, deux, 3 * deux, "le bras qui lance"));
    for (int k = 0; k < r.joueurs; ++k) {
        const Monde& m = s.P(k).monde;
        CHECK(m.eclatsVus - vues[k] == (k == 1 ? 0 : deux) && (k == 1 || !deux || ve::Long(ve::Moins(m.eclatVu, s.P(1).monde.eclat)) < 1.0f));
    }
    CHECK(SansSuite(s, r.joueurs) == 0 && s.Fautes("la grenade"));
    // un cocktail Molotov : le meme bras. Ses flammes, jamais : dans ce jeu elles brulent pour de vrai, et celles du lanceur comptent deja
    s.Joueur(1).arme = kMolotov;
    s.Passe(2500);
    for (int k = 0; k < r.joueurs; ++k) vues[k] = s.P(k).monde.eclatsVus;
    const Depuis feu = Ici(s);
    Grenade(s, 3);
    s.Passe(r.delai + 300);
    CHECK(Partout(s, r, 1, kGLancer, feu, deux, 3 * deux, "le bras qui lance un Molotov"));
    for (int k = 0; k < r.joueurs; ++k) CHECK(s.P(k).monde.eclatsVus == vues[k]);
    CHECK(SansSuite(s, r.joueurs) == 0 && s.Fautes("le Molotov"));
    s.Joueur(1).arme = kPoing;
    s.Passe(2500);
    Finir(s, r, "la fin des grenades");
}
// Il degaine et tire aussitot. Ici, sa copie recoit l'arme, puis la prend : un quart a une demi-seconde. Son tir attend qu'elle l'ait en main (« vie », soiree 179).
void DegainerEtTirer(const Reseau& r) {
    if (!pa::Montre(2)) return;
    const Memoires memoire(2);
    const auto soiree = Debut(r);
    Soiree& s = *soiree;
    const auto tirer = [&](int j) { s.Joueur(j).tire = true, s.Passe(60), s.Joueur(j).tire = false; };
    for (int j = 0; j < r.joueurs; ++j) {
        const Depuis d = Ici(s);
        s.Joueur(j).arme = kPistolet;
        s.Passe(120);
        tirer(j);
        s.Passe(1500);
        CHECK(Partout(s, r, j, kGTir, d, 1, 1, "le tir, l'arme a peine sortie"));
        CHECK(Chacun(s, r, j, "son arme", [](const Etre& e, const Monde&) { return e.arme == kPistolet; }));
        s.Joueur(j).arme = kPoing;
        s.Passe(1500);
    }
    // l'arme n'arrive jamais dans sa main : rien ne se voit, rien n'attend plus d'une seconde, et rien ne part plus tard
    g_armeTetue = true;
    s.Joueur(0).arme = kPistolet;
    s.Passe(120);
    const Depuis d = Ici(s);
    tirer(0);
    s.Passe(1500);
    g_armeTetue = false;
    s.Passe(4000);
    CHECK(Partout(s, r, 0, kGTir, d, 0, 0, "un tir trop vieux"));
    CHECK(Chacun(s, r, 0, "son arme, enfin", [](const Etre& e, const Monde&) { return e.arme == kPistolet; }));
    CHECK(SansSuite(s, r.joueurs) == 0);
    s.Joueur(0).arme = kPoing;
    Finir(s, r, "la fin des tirs");
}
// Il quitte la partie au milieu du coup d'une copie. Ce passage du menu n'a pas le droit d'effacer : le corps, cache, reste un instant et finit son geste. Les coups
// des passants ne reprennent leur valeur qu'ensuite, sinon ce corps invisible le blesserait (« vie », soiree 148).
void PartirEnPleinCoup(const Reseau& r) {
    if (!pa::Montre(2)) return;
    const Memoires memoire(2);
    const auto soiree = Debut(r);
    Soiree& s = *soiree;
    const int k = r.joueurs - 1;
    Coup(s, 0, kDirect);
    CHECK(s.Jusque(r.delai, [&] { const Etre* e = Copie(s, k, 0); return e && !e->corps.donnes.empty(); }));
    s.P(k).monde.tenu = kScriptSansDroit;
    s.Passe(40);
    CHECK(s.P(k).monde.coupsDesPassants == 0);
    s.Quitter(k);
    s.Passe(400);
    CHECK(s.P(k).monde.coupsDesPassants == 0);
    s.P(k).monde.tenu = 0;
    Finir(s, r, "partir en plein coup");
}
void ChoisirUnGeste(const Reseau& r) {
    const Memoires memoire(2);
    const auto soiree = Debut(r);
    Soiree& s = *soiree;
    const int un = pa::Montre(1);
    for (const std::uint32_t choix : {ge::kMainsEnLAir, ge::kPeur}) {
        const Depuis d = Ici(s);
        CHECK(Choisir(s, 1, choix) == (un != 0));
        s.Passe(r.delai + 200);
        CHECK(Partout(s, r, 1, kGChoisi, d, un, un, "le geste choisi"));
        s.Passe(5000);
    }
    Depuis d = Ici(s);
    if (un) Fait(s, 1, kGChoisi, 1700);  // pour le salut, le jeu n'a pas de tache : seule sa main se leve
    CHECK(Choisir(s, 1, ge::kSaluer) == (un != 0));
    s.Passe(r.delai + 200);
    CHECK(Partout(s, r, 1, kGLancer, d, un, 9 * un, "le salut"));
    s.Passe(4000);
    // en l'air, a terre, en voiture : refuse, et rien ne part
    d = Ici(s);
    CHECK(!Choisir(s, 1, 0) && !Choisir(s, 1, 9));
    s.Joueur(1).corps.chiffon = s.P(1).monde.ms + 600;
    s.Passe(400);
    CHECK(!Choisir(s, 1, ge::kMainsEnLAir));
    s.Passe(3000);
    CHECK(Partout(s, r, 1, kGChoisi, d, 0, 0, "un geste refuse"));
    Finir(s, r, "la fin des gestes choisis");
}

// ------------------------------------------------------------------ au pire moment
// Son script ne se tait que quand l'essai le demande (Monde::Trou), et a l'instant voulu. Redemande apres un trou : le hasard n'en ajoute pas d'autre.
void Calme(Monde& m) { m.passage = Passage::kTrous, m.script = m.histoire, m.changeA = m.ms + 600000u; }
// Deux sauts de suite se voient tous les deux, meme si le menu ne passe pas entre les deux, ou s'il a vu le premier en retard. Trouve par « vie » (soiree 53) :
// le second passait pour la suite du premier.
void DeuxSauts(const Reseau& r) {
    const Memoires memoire(2);
    const auto soiree = Debut(r);
    Soiree& s = *soiree;
    Monde& m = s.P(1).monde;
    const int moins = r.renvoi ? 1 : 2;
    for (const bool court : {true, false}) {
        Calme(m);  // il ne passe ni a l'arrivee du premier, ni au depart du second
        s.P(1).marche = court ? 4.0f : 0.0f;
        s.Passe(1500);
        Depuis d = Ici(s);
        Fait(s, 1, kGSaut, 700);
        s.Passe(640);
        s.P(1).marche = 0;
        s.Passe(20);
        m.Trou(300);
        s.Passe(200);
        CHECK(m.sansPassage);
        Fait(s, 1, kGSaut, 700);
        s.Passe(150);
        Calme(m);
        s.Passe(r.delai + 750);
        CHECK(Partout(s, r, 1, kGSaut, d, moins, 2, "deux sauts, et un trou entre les deux"));
        // il ne passe pas au depart du premier
        s.P(1).marche = court ? 4.0f : 0.0f;
        s.Passe(1500);
        d = Ici(s);
        m.Trou(300);
        Fait(s, 1, kGSaut, 700);
        s.Passe(350);
        Calme(m);
        s.Passe(430);
        s.P(1).marche = 0;
        s.Passe(70);
        Fait(s, 1, kGSaut, 700);
        s.Passe(r.delai + 900);
        CHECK(Partout(s, r, 1, kGSaut, d, moins, 2, "deux sauts, le premier vu en retard"));
    }
    // et chez celui dont le menu ne passait pas : il voit le premier en retard, juste avant d'apprendre le second
    Calme(m), Calme(s.P(0).monde);
    s.Passe(1500);
    const Depuis d = Ici(s);
    s.P(0).muet = true;
    Fait(s, 1, kGSaut, 700);
    s.Passe(600);
    s.P(0).muet = false;
    s.Passe(150);
    Fait(s, 1, kGSaut, 700);
    s.Passe(r.delai + 1200);
    CHECK(Partout(s, r, 1, kGSaut, d, moins, 2, "deux sauts, montres en retard"));
    Finir(s, r, "la fin des deux sauts");
}
// Et un seul saut n'en fait jamais deux, ou que tombe le trou ; ni quand son jeu s'arrete un instant pendant qu'il est en l'air.
void UnSeulSaut(const Reseau& r) {
    const Memoires memoire(2);
    const auto soiree = Debut(r);
    Soiree& s = *soiree;
    Monde& m = s.P(1).monde;
    for (const bool court : {false, true})
        for (const std::uint32_t quand : {0u, 100u, 200u, 300u, 400u, 500u, 600u}) {
            Calme(m);
            s.P(1).marche = court ? 1.5f : 0.0f;
            s.P(1).tourne = court ? 1.0f : 0.0f;  // en rond : il reste avec les autres
            s.Passe(1000);
            const Depuis d = Ici(s);
            Fait(s, 1, kGSaut, 700);
            s.Passe(quand);
            m.Trou(300);
            s.Passe(350);
            Calme(m);
            s.Passe(r.delai + 700);
            CHECK(Partout(s, r, 1, kGSaut, d, 1, 1, "un seul saut, et un trou"));
        }
    s.P(1).marche = s.P(1).tourne = 0;
    for (const std::uint32_t quand : {150u, 250u, 350u}) {
        Calme(m);
        s.Passe(1500);
        const Depuis d = Ici(s);
        Fait(s, 1, kGSaut, 700);
        s.Passe(quand);
        m.Arreter(true);
        s.Passe(1300);
        m.Arreter(false);
        s.Passe(r.delai + 900);
        CHECK(Partout(s, r, 1, kGSaut, d, 1, 1, "un seul saut, et son jeu s'arrete au milieu"));
    }
    Finir(s, r, "la fin du saut seul");
}
// Son jeu sauvegarde un instant : le coup de poing qu'il recoit alors compte a la reprise, une fois. S'il s'arrete plus longtemps, jamais (CoupsPendantEchap).
void FrapperPendantUneSauvegarde() {
    const Reseau& r = kReseaux[1];
    const Memoires memoire(2);
    const auto soiree = Debut(r);
    Soiree& s = *soiree;
    s.Poser(1, {100, 61.1f, 30});
    s.Passe(3000);
    for (const std::uint32_t duree : {900u, 3500u, 1500u}) {
        const int vie = s.Joueur(1).sante, deja = s.P(1).monde.blessures, un = duree < 2000;
        s.P(1).monde.Arreter(true);
        s.Passe(300);
        s.Frapper(0, 1, 15);
        s.Passe(duree - 300);
        CHECK(s.Joueur(1).sante == vie);
        s.P(1).monde.Arreter(false);
        s.Passe(2000);
        CHECK(s.Joueur(1).sante == vie - 15 * un && s.P(1).monde.blessures == deja + un);
    }
    Finir(s, r, "la fin des sauvegardes");
}

#ifdef HNH_BANC_TOUCHES
// Une touche, sur un Windows imite, relue toutes les huit millisecondes sauf pendant les silences : chaque appui compte une fois.
void TaperDansUnSilence() {
    LesTouches doigts;
    trainer::hnh::Appuis appuis;
    std::uint32_t t = 0xFFFFFC00u;  // l'horloge repasse par zero en route
    bool avant = false;
    int comptes = 0;
    const auto lire = [&](int vk) { return appuis.Enfoncee(vk, t, [&](int k) { return doigts.Lire(k); }); };
    const auto passe = [&](std::uint32_t duree) {
        for (std::uint32_t k = 0; k < duree; k += 8, t += 8) {
            const bool ici = lire('G');
            comptes += ici && !avant, avant = ici;
        }
    };
    passe(500);
    CHECK(comptes == 0);
    doigts.insert('G'), t += 120, doigts.erase('G'), t += 120;  // tout entiere dans un silence
    passe(500);
    CHECK(comptes == 1 && !avant);
    for (int n = 0; n < 60; ++n) doigts.insert('G'), passe(32);  // tenue deux secondes : Windows la repete trente fois par seconde
    CHECK(comptes == 2 && avant);
    doigts.insert('G'), doigts.erase('G');  // une derniere repetition, et le doigt se leve
    passe(500);
    CHECK(comptes == 2 && !avant);
    doigts.insert('G'), t += 100, doigts.erase('G'), t += 5000;  // tapee quand personne ne la lisait (F4 ouvert, une autre fenetre devant) : trop vieille
    passe(500);
    CHECK(comptes == 2);
    doigts.insert(0x10), doigts.insert('G'), t += 90, doigts.erase('G'), doigts.erase(0x10), t += 100;  // Maj et G, dans le meme silence
    CHECK(lire('G') && lire(0x10));
    passe(500);
    doigts.insert('G'), t += 90, doigts.erase('G'), t += 100;  // puis G toute seule
    CHECK(lire('G') && !lire(0x10));
    passe(500);
    CHECK(comptes == 4 && !avant);
}
// Il tape G pendant que son menu ne passe pas : il monte quand meme, et n'en redescend pas.
void TaperG() {
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Arrivent(s);
    Monde& m = s.P(1).monde;
    s.Poser(0, Porte(s.P(0).monde.etres[10], -1.6f)), s.Poser(1, Porte(m.etres[10])), s.Poser(2, {104, 90, 30}), s.Poser(3, {90, 95, 30});
    s.Passe(2000);
    s.P(0).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(2000);
    const int n = Dedans(s, 0, ve::kVolant);
    Calme(m);
    s.Passe(500);
    CHECK(n && !m.Moi().dans);
    m.Trou(300);
    s.Passe(50);
    m.touches.insert('G');
    s.Passe(120);
    m.touches.erase('G');
    CHECK(m.sansPassage);
    s.Passe(2500);
    CHECK(Dedans(s, 1, 0) == n);
    s.Passe(3000);
    CHECK(Dedans(s, 1, 0) == n && s.Pareil("G dans un silence") && s.Fautes("G dans un silence"));
}
#endif

// ------------------------------------------------------------------ ce qui ne doit pas arriver
// Trop loin, mort, au volant, ou revenu d'un chargement : aucun ordre, et rien de vieux n'est rejoue.
void JamaisATort() {
    const Reseau& r = kReseaux[1];
    const Memoires memoire(2);
    const Lecture lecture(82);
    const auto soiree = Debut(r);
    Soiree& s = *soiree;
    // vingt gestes pendant que le jeu du joueur 1 charge : ils arrivent d'un coup, et aucun n'est rejoue
    s.P(0).charge = true;
    s.Passe(500);
    for (int n = 0; n < 10; ++n) Fait(s, 1, kGSaut, 700), s.Passe(900), Coup(s, 1, kDirect), s.Passe(700);
    s.Passe(1500);
    Depuis d = Ici(s);
    s.P(0).charge = false;
    s.Passe(3000);
    CHECK(Vus(s, 0, 1, kGSaut, d) <= 0 && Vus(s, 0, 1, kGPoing, d) <= 0 && s.Fautes("revenu d'un chargement"));
    // puis tout reprend
    s.Passe(2000);
    d = Ici(s);
    Fait(s, 1, kGSaut, 700);
    s.Passe(r.delai);
    CHECK(Partout(s, r, 1, kGSaut, d, 1, 1, "le saut apres un chargement"));
    // le meme, quand son jeu ne nous appelle plus du tout
    s.P(2).muet = true;
    for (int n = 0; n < 6; ++n) Fait(s, 1, kGSaut, 700), s.Passe(900), Coup(s, 1, kDirect), s.Passe(700);
    s.Passe(1500);
    d = Ici(s);
    s.P(2).muet = false;
    s.Passe(1500);
    CHECK(Vus(s, 2, 1, kGSaut, d) <= 0 && Vus(s, 2, 1, kGPoing, d) <= 0 && s.Fautes("revenu d'un gel"));
    // a cent trente metres : le jeu a simplifie sa copie, elle ne recoit rien (Copie, dans le jeu imite, le refuse)
    s.Poser(3, {100, 190, 30});
    s.Passe(8000);
    d = Ici(s);
    Fait(s, 3, kGSaut, 700), s.Passe(900), Coup(s, 3, kDirect), s.Joueur(3).corps.bas = true, s.Passe(2500), s.Joueur(3).corps.bas = false;
    s.Passe(2000);
    CHECK(Partout(s, r, 3, kGPoing, d, 0, 0, "un coup trop loin") && s.Fautes("trop loin"));
    s.Poser(3, {97, 66, 30});
    s.Passe(8000);
    // il frappe, et meurt aussitot
    Coup(s, 1, kDirect);
    s.Passe(60);
    s.Joueur(1).mort = true, s.Joueur(1).sante = 0;
    s.Passe(3000);
    CHECK(s.Pareil("mort en frappant") && s.Fautes("mort en frappant"));
    s.Joueur(1).mort = false, s.Joueur(1).sante = 200;
    s.Poser(1, {106, 60, 30});
    s.Passe(5000);
    // il saute, frappe, puis monte aussitot en voiture : rien ne le retient dehors
    s.Poser(0, Porte(s.P(0).monde.etres[10], -1.6f));
    s.Passe(4000);
    Fait(s, 0, kGSaut, 300), Coup(s, 0, kCrochet), s.Passe(80);
    s.P(0).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(3000);
    CHECK(s.Pareil("monte en frappant") && s.Fautes("monte en frappant"));
    // il descend, et frappe, s'accroupit, leve les mains aussitot : sa copie est encore dans la voiture, rien ne l'en arrache
    s.P(0).monde.Descendre(Monde::moi);
    for (int n = 0; n < 6; ++n) Coup(s, 0, n % 2 ? kDirect : kCrochet), s.Joueur(0).corps.bas = n % 3 == 0, s.Passe(150), Choisir(s, 0, ge::kPeur), s.Passe(150);
    s.Joueur(0).corps.bas = false;
    s.Passe(3000);
    CHECK(s.Pareil("descendu en frappant") && s.Fautes("descendu en frappant"));
    // un message mal forme, un geste inconnu, une cible hors de la partie : sans effet, et personne n'est mis dehors
    const auto envoyer = [&](std::uint32_t numero, std::uint64_t a, std::uint64_t b, float force, float x) {
        HnhEvenement e{};
        e.sorte = HNH_EV_MESSAGE, e.vers = kTous, e.numero = numero, e.a = a, e.b = b, e.force = force, e.pos[0] = x, e.pos[1] = 60, e.pos[2] = 30;
        CHECK(s.cable.EnvoyerEvenement(1, e) == 0);
    };
    const std::uint64_t heure = static_cast<std::uint64_t>(s.P(1).monde.ms) << 32;
    d = Ici(s);
    const unsigned refuses = Bilan(s, 0).refuses;
    envoyer(0x4847000Bu, 0, heure | 900001, 0, 106), envoyer(0x48470000u, 0, heure | 900002, 0, 106), envoyer(0x4847FFFFu, ~0ull, ~0ull, 1000, 50000);
    envoyer(0x48470001u, 200, heure | 900003, 0, 106), envoyer(0x48470002u, 0, heure | 900004, 720, 106), envoyer(0x48470009u, 0, heure | 77, 0, 106);
    envoyer(0x4847000Au, 1ull << 8 | 5000ull << 32, heure | 900005, 0, 106);
    s.Passe(2000);
    CHECK(Partout(s, r, 1, kGSaut, d, 0, 0, "un geste invente") && Partout(s, r, 1, kGPoing, d, 0, 0, "un coup invente") && s.Fautes("messages mal formes") && Bilan(s, 0).refuses - refuses >= 6);
    d = Ici(s);
    Fait(s, 1, kGSaut, 700);
    s.Passe(r.delai);
    CHECK(Partout(s, r, 1, kGSaut, d, 1, 1, "le saut apres des messages mal formes"));
    Finir(s, r, "jamais a tort");
}
// Quatre joueurs qui font n'importe quoi pendant deux minutes, sur un mauvais reseau : presque tout se voit, rien ne reste coince, rien n'est fait a tort.
void Ensemble(const Reseau& r, std::uint32_t graine) {
    const Memoires memoire(2);
    const auto soiree = Debut(r);
    Soiree& s = *soiree;
    std::uint32_t hasard = graine;
    const auto de = [&](std::uint32_t n) { hasard = hasard * 1664525u + 1013904223u; return (hasard >> 8) % n; };
    std::uint32_t suivant[kPcs] = {};
    const std::uint32_t debut = s.cable.ms;
    while (s.cable.ms - debut < 120000u) {
        s.Passe(20);
        for (int k = 0; k < r.joueurs; ++k) {
            Monde& m = s.P(k).monde;
            Etre& e = s.Joueur(k);
            if (static_cast<std::int32_t>(s.cable.ms - suivant[k]) < 0 && suivant[k]) continue;
            suivant[k] = s.cable.ms + 350 + de(1600);
            const V3 centre = ve::Moins({100, 60, 0}, {e.pos.x, e.pos.y, 0});
            if (ve::Long(centre) > 14) e.cap = std::atan2(-centre.x, centre.y);  // il reste avec les autres
            if (EnChiffon(m, e)) continue;
            switch (de(9)) {
                case 0: Fait(s, k, kGSaut, 700); break;
                case 1: Coup(s, k, de(2) ? kDirect : kCrochet); break;
                case 2: e.corps.bas = !e.corps.bas; break;
                case 3: s.P(k).marche = 0, e.corps.bas = false, e.corps.chiffon = m.ms + 1500, Fait(s, k, kGChute, 1500); suivant[k] = s.cable.ms + 1700; break;
                case 4: Fait(s, k, kGFranchir, 900); break;
                case 5: Fait(s, k, kGRoulade, 800); break;
                case 6: Choisir(s, k, 1 + 2 * de(2)); break;
                case 7: s.P(k).marche = static_cast<float>(de(3)) * 2.0f; break;
                case 8: s.P(k).marche = 0; break;
            }
            if (e.corps.bas && s.P(k).marche > 1.5f) s.P(k).marche = 1.2f;
        }
    }
    for (int k = 0; k < r.joueurs; ++k) s.P(k).marche = 0, s.Joueur(k).corps.bas = false;
    s.Passe(8000);
    unsigned recus = 0, montres = 0;
    for (int k = 0; k < r.joueurs; ++k) {
        const ge::Bilan& b = Bilan(s, k);
        CHECK(b.faits && b.envoyes == b.faits && s.P(k).monde.Lignes("hnh_gestes1161 faits=") >= 3 && s.P(k).monde.Lignes("hnh_gestes1161 faits=") <= 20);
        recus += b.recus, montres += b.montres;
    }
    std::printf("  gestes, %s : %u gestes recus, %u montres (%u%%)\n", r.nom, recus, montres, recus ? montres * 100 / recus : 0);
    CHECK(!pa::Montre(2) || montres * 100 >= recus * 60);
    CHECK(Chacun(s, r, 0, "au calme", [](const Etre& e, const Monde& m) { return !e.corps.bas && !e.EnTrain(kGChute, m.ms) && !EnCoup(m, e); }));
    Finir(s, r, "la fin, tous ensemble");
}
#endif  // HNH_BANC_GESTES
}  // namespace gestuelle

void LesGestes() {
    if (!hnh_online::ModeStable()) return;
    namespace q = gestuelle;
    for (const auto& r : q::kReseaux) {
        q::Sauter(r);
        q::Frapper(r);
#ifdef HNH_BANC_GESTES
        q::DeuxSauts(r);
        q::UnSeulSaut(r);
        q::FrapperSansLire(r);
        q::LeMenuSeTait(r);
        q::DegainerEtTirer(r);
        q::PartirEnPleinCoup(r);
        for (const int sait : {2, 1, 0}) q::SAccroupir(r, sait);
        if (pa::Montre(2)) q::SAccroupir(r, 3);
        q::Tomber(r);
        q::TomberDeHaut(r);
        q::RoulerCouvrirRecharger(r);
        q::Lancer(r);
        q::ChoisirUnGeste(r);
        q::Ensemble(r, 7 + r.trajet);
#endif
    }
#ifdef HNH_BANC_GESTES
    q::FrapperPendantUneSauvegarde();
    q::JamaisATort();
#endif
#if defined(HNH_BANC_GESTES) && defined(HNH_BANC_TOUCHES)
    q::TaperDansUnSilence();
    q::TaperG();
#endif
}

}  // namespace quatre
