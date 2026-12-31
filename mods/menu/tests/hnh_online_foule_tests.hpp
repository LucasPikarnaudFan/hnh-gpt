// SPDX-License-Identifier: GPL-3.0-or-later
// La foule de la 1.16.1 (agent « passants »). Lu par hnh_online_monde_tests.hpp, dans son espace de noms, avec sa rue et ses quatre PC.
// Chaque essai a d'abord montre le defaut sur la 1.16.0 : la foule commune en 36 s, une coupure qui vide la rue, un tireur que l'ami ne voit pas,
// un animal absent, le corps d'un ami decrit comme un passant, des places perdues, chacun sa police, un retrait que le jeu ignore.
#pragma once

bool g_mur = false;       // un mur entre les tireurs et les joueurs
int g_precision = 100;    // l'adresse des tireurs, sur 100
constexpr std::uint32_t kPolicier = 0xA49E591Cu, kDansLaRue = 0xE884F9B9u;  // « COP », « CIV »

// Ce que la foule demande de plus au jeu. Un ordre de se battre donne a une copie est une faute : son propre cerveau tuerait le joueur.
void PlusDeFonctions(std::unordered_map<std::uint64_t, Fait>& t) {
    const auto n = [&t](const char* nom, Fait q) { t[shvi::sdk::EngineHash(nom)] = q; };
    n("IS_PED_IN_COMBAT", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
        const Ame* e = SonAme(a);
        const Etre* lui = E(m, a);
        if (e && lui && !lui->mort) r[0] = a[2] ? e->contre == a[2] || (e->attaque && a[2] == Monde::moi) : e->contre != 0 || e->attaque;
    });
    n("COUNT_PEDS_IN_COMBAT_WITH_TARGET", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
        for (const auto& [id, e] : LaRue().ames)
            if (const auto i = m.etres.find(id); i != m.etres.end() && !i->second.mort) r[0] += (a[0] && e.contre == a[0]) || (e.attaque && a[0] == Monde::moi);
    });
    n("IS_PED_IN_MELEE_COMBAT", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (DuBanc("IS_PED_IN_MELEE_COMBAT", m, a, r)) return; if (const Ame* e = SonAme(a)) r[0] = e->melee; });
    n("HAS_ENTITY_CLEAR_LOS_TO_ENTITY", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
        if (Simplifie({a[0], a[1]}) || Simplifie({a[2], a[3]})) m.Faute("une ligne de vue demandee a quelqu'un de simplifie : le vrai jeu s'arrete");
        r[0] = !g_mur;
    });
    n("GET_PED_ACCURACY", [](Monde&, const std::uint64_t*, std::uint64_t* r) { r[0] = static_cast<std::uint64_t>(g_precision); });
    n("IS_ENTITY_IN_AIR", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (DuBanc("IS_ENTITY_IN_AIR", m, a, r)) return; if (const Ame* e = SonAme(a)) r[0] = e->vole; });
    n("IS_ENTITY_IN_WATER", [](Monde&, const std::uint64_t*, std::uint64_t*) {});
    n("GET_PED_RELATIONSHIP_GROUP_HASH", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { const Ame* e = SonAme(a); r[0] = e && e->groupe ? e->groupe : kDansLaRue; });
    n("TASK_COMBAT_PED", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        quatre::APied(m, a, "combat");
        Etre *e = E(m, a), *lui = E(m, a + 2);
        if (!e) return;
        if (e->aNous || a[0] == Monde::moi) m.Faute("une copie recoit l'ordre de se battre : son propre cerveau tuerait le joueur");
        if (!lui) return m.Faute("un combat contre personne");
        Ame& ame = LaRue().ames[a[0]];
        ame.contre = a[2], ame.fuit = false, ++ame.combats;
        ame.melee = e->arme == quatre::kPoing;
        e->va = true, e->allure = 2, e->cadence = 1;
        const V3 d = ve::Moins(lui->pos, e->pos);
        const float l = std::max(0.1f, ve::Long(d));
        e->but = ve::Plus(e->pos, ve::Fois(d, std::max(0.0f, l - 1.2f) / l));
    });
    n("TASK_FLEE_PED", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        quatre::APied(m, a, "fuite");
        Etre *e = E(m, a), *lui = E(m, a + 2);
        if (!e) return;
        if (e->aNous || a[0] == Monde::moi) m.Faute("une copie recoit l'ordre de fuir");
        if (!lui) return m.Faute("une fuite devant personne");
        Ame& ame = LaRue().ames[a[0]];
        ame.fuit = true, ame.contre = 0, ++ame.fuites;
        const V3 d = ve::Moins(e->pos, lui->pos);
        e->va = true, e->allure = 3, e->cadence = 1, e->but = ve::Plus(e->pos, ve::Fois(d, 50.0f / std::max(0.1f, ve::Long(d))));
    });
    // Par le code des degats du jeu : le seul chemin permis pour un animal jamais blesse.
    n("APPLY_DAMAGE_TO_PED", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        Etre* e = E(m, a);
        if (!e || e->mort) return;
        e->sante = std::max(0, e->sante - static_cast<int>(a[2]));
        if (a[4]) e->par = a[4];
        m.blessures += a[0] == Monde::moi;
        if (!e->sante) e->mort = true, e->va = false;
    });
    n("GET_MAX_WANTED_LEVEL", [](Monde&, const std::uint64_t*, std::uint64_t* r) { r[0] = static_cast<std::uint64_t>(LaRue().maximum); });
    n("SET_CREATE_RANDOM_COPS", [](Monde&, const std::uint64_t* a, std::uint64_t*) { LaRue().flics = (a[0] & 0xFF) != 0; });
    n("SET_POLICE_IGNORE_PLAYER", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        if (a[0] != Monde::moi) m.Faute("la police ignore quelqu'un d'autre que le joueur de ce PC");
        LaRue().ignore = (a[2] & 0xFF) != 0;
    });
}

// Les passants du maitre a pied, a moins de `rayon` de ce joueur : combien sont vrais, et combien ont leur copie chez lui.
struct Part { int vrais = 0, la = 0; };
Part Communs(Nuit& n, int k, int maitre, float rayon) {
    Part p;
    const Monde& chez = n.s.P(maitre).monde;
    const V3 ou = n.s.Joueur(k).pos;
    std::set<std::uint64_t> montres;
    for (const auto& [cle, c] : n.s.P(k).foule.copies) {
        if (c.etape != mo::Etape::kLa || static_cast<int>(cle >> 16) != maitre) continue;
        for (const auto& [r, v] : n.s.P(maitre).foule.suivies) if (v.e.numero == (cle & 0xFFFFu)) montres.insert(r.first);
    }
    for (const auto& [id, ame] : n.R(maitre).ames) {
        const auto i = chez.etres.find(id);
        if (i == chez.etres.end()) continue;
        const Etre& e = i->second;
        if (e.voiture || e.dans || e.mort || ame.mission || ame.animal || quatre::Quoi(e.modele) != quatre::Sorte::kPersonnage || ve::Long(ve::Moins(e.pos, ou)) > rayon) continue;
        if (std::find(std::begin(quatre::kModeles), std::end(quatre::kModeles), e.modele) != std::end(quatre::kModeles)) continue;
        ++p.vrais;
        p.la += static_cast<int>(montres.count(id));
    }
    return p;
}
// La copie de quelqu'un du maitre 0, chez ce joueur.
Etre* SaCopie(Nuit& n, int k, std::uint64_t vrai) {
    for (const auto& [cle, c] : n.s.P(k).foule.copies) {
        if (c.etape != mo::Etape::kLa || cle >> 16) continue;
        for (const auto& [r, v] : n.s.P(0).foule.suivies)
            if (r.first == vrai && v.e.numero == (cle & 0xFFFFu)) return n.s.P(k).monde.Lui(c.r);
    }
    return nullptr;
}

// ================================================================== 1. la foule commune tout de suite, sans trou
void ToutDeSuite() {
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30});
    n.Ville(1, {108, 80, 30}, 18, 6);
    n.R(1).cible = 14, n.R(1).cibleV = 4;
    for (int k = 0; k < kPcs; ++k) s.P(k).pas = 16;
    s.P(1).tourne = 0.7f, s.P(0).tourne = 0.3f;
    CHECK(s.Heberger());
    n.Passe(500);
    // Depuis cet instant : quand les passants proches du maitre sont-ils la, et la rue s'est-elle videe entre-temps ?
    const auto suivre = [&](const char* quoi, int avant, int moins) {
        int quand = -1;
        for (int t = 100; t <= 60000 && (quand < 0 || t < quand + 8000); t += 100) {
            n.Passe(100);
            moins = std::min(moins, n.Gens(1, 60));
            const Part p = Communs(n, 1, 0, 45);
            if (quand < 0 && p.vrais >= 5 && p.la * 10 >= p.vrais * 8) quand = t;
        }
        const int fin = n.Gens(1, 60);
        const Part p = Communs(n, 1, 0, 45);
        std::printf("  la foule commune, %s : la en %.1f s (%d passants proches sur %d) ; gens autour de lui : %d avant, %d au moins, %d apres\n", quoi, static_cast<float>(quand) / 1000.0f, p.la, p.vrais, avant, moins, fin);
        CHECK(quand > 0 && quand < 10000);                    // la demande : moins de dix secondes
        CHECK(moins * 10 >= std::min(avant, fin) * 7);        // et jamais une rue vide en attendant
    };
    CHECK(s.Rejoindre(1));
    suivre("a l'arrivee", n.Gens(1, 60), 1000);
    CHECK(n.R(0).ecrits == 0 && n.R(0).coupes == 0 && n.R(0).densites == 0);
    CHECK(n.Fautes("la foule tout de suite"));
    // La liaison tombe trois secondes, puis revient.
    n.Passe(8000);
    const int avant = n.Gens(1, 60);
    int moins = avant;
    s.Quitter(1);
    for (int t = 0; t < 3000; t += 100) n.Passe(100), moins = std::min(moins, n.Gens(1, 60));
    CHECK(s.Rejoindre(1));
    suivre("apres une coupure", avant, moins);
    n.Passe(20000);
    CHECK(n.Copies(1, false) >= 20 && n.Ambiants(1, false, 60) <= 3);
    s.Quitter(1);
    n.Passe(6000);
    CHECK(n.Vide(1, "la foule tout de suite") && n.Fautes("la foule tout de suite, a la fin"));
}

// ================================================================== 2. on se bat et on tire : la meme chose chez tous, et seul le vise est blesse
void Fusillade() {
    if (!hnh_online::ModeStable()) return;  // comme pour les joueurs, viser et tirer ne se montrent qu'en mode stable, celui du launcher
    g_mur = false, g_precision = 100;
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30}, 10, 2);
    n.Commencer({1, 2}, 30000);
    Monde& hote = s.P(0).monde;
    const V3 un = s.Joueur(1).pos;
    // 610 vise l'ami, 611 l'hote, 612 un autre passant (613) ; 614 cogne l'ami.
    const auto placer = [&](std::uint64_t id, const V3& ou, std::uint32_t arme) { n.Gens(0, id, Passant(static_cast<int>(id)), ou, ou, 0); hote.etres[id].arme = arme; };
    placer(610, {un.x + 14, un.y - 9, 30}, quatre::kPistolet);
    placer(611, {un.x - 13, un.y - 12, 30}, quatre::kPistolet);
    placer(612, {un.x + 4, un.y - 22, 30}, quatre::kPistolet);
    placer(613, {un.x + 12, un.y - 24, 30}, quatre::kPoing);
    placer(614, {un.x + 1.3f, un.y - 1.0f, 30}, quatre::kPoing);
    n.Passe(12000);
    for (int k : {1, 2}) for (const std::uint64_t id : {610, 611, 612, 614}) CHECK(SaCopie(n, k, id));
    n.R(0).ames[610].contre = s.Vue(0).pantin[1].lo, n.R(0).ames[610].groupe = kPolicier;
    n.R(0).ames[611].attaque = true;
    n.R(0).ames[612].contre = 613;
    int balles[kPcs] = {}, vises[3] = {};
    for (int k = 0; k < kPcs; ++k) balles[k] = s.P(k).monde.balles;
    float pointe = 0;
    int peur = 0;
    for (int coup = 0; coup < 16; ++coup) {
        for (const std::uint64_t id : {610, 611, 612}) hote.etres[id].tire = true;
        n.Passe(40);
        for (const std::uint64_t id : {610, 611, 612}) hote.etres[id].tire = false;
        n.Passe(460);
        if (coup < 5) continue;
        for (int k : {1, 2})
            for (int i = 0; i < 3; ++i)
                if (const Etre* e = SaCopie(n, k, 610 + static_cast<unsigned>(i))) {
                    vises[i] += e->vise && e->arme == quatre::kPistolet;
                    if (i < 2 && e->vise) pointe = std::max(pointe, ve::Long(ve::Moins(e->pointe, s.Joueur(i ? 0 : 1).pos)));
                }
        for (const auto& [num, v] : n.reseau.foules[0]) peur += (v.e.drapeaux & HNH_W_POLICE) != 0;
    }
    const int perdu = s.Joueur(1).plein - s.Joueur(1).sante;
    float dits = 0;
    int fois = 0;
    for (const HnhEvenement& e : n.reseau.blessures) if (e.vers == 1) dits += e.force, ++fois;
    std::printf("  les tireurs : copies qui visent %d, %d et %d fois sur 22, au pire a %.1f m du vise ; balles montrees %d et %d ; l'ami perd %d (dit %.0f sur mille en %d fois), l'autre ami %d, l'hote %d\n", vises[0], vises[1], vises[2], pointe,
                s.P(1).monde.balles - balles[1], s.P(2).monde.balles - balles[2], perdu, dits, fois, s.Joueur(2).plein - s.Joueur(2).sante, s.Joueur(0).plein - s.Joueur(0).sante);
    // HNH_COMBAT_VISIBLE : a 0 rien de tout cela, a 1 l'arme et le bras sans les balles, a 2 tout.
    const bool gestes = hnh_online::combat::Montre(1), tirs = hnh_online::combat::Montre(2);
    CHECK(gestes ? vises[0] >= 18 && vises[1] >= 18 && vises[2] >= 18 && pointe < 2.5f : !vises[0] && !vises[1] && !vises[2]);
    CHECK(tirs ? s.P(1).monde.balles - balles[1] >= 20 && s.P(2).monde.balles - balles[2] >= 20 : s.P(1).monde.balles == balles[1] && s.P(2).monde.balles == balles[2]);
    CHECK(s.P(0).monde.balles == balles[0]);                       // chez le maitre, c'est le vrai qui tire
    CHECK(gestes ? perdu > 0 && fois > 0 && std::fabs(static_cast<float>(perdu) - dits * 0.2f) <= static_cast<float>(fois) + 1 : !perdu);  // ce que le maitre a dit, et rien d'autre
    CHECK(s.Joueur(2).sante == s.Joueur(2).plein && s.Joueur(0).sante == s.Joueur(0).plein);
    CHECK(fois <= 8 * 4 + 2 && peur > 0);
    // Le meme message deux fois, un autre que mon maitre, une force insensee, un mur, et juste apres etre revenu a la vie : rien.
    if (!n.reseau.blessures.empty()) {
        for (const std::uint64_t id : {610, 611, 612}) n.R(0).ames[id].contre = 0, n.R(0).ames[id].attaque = false;
        n.Passe(1500);
        HnhEvenement e = n.reseau.blessures.back();
        const int avant = s.Joueur(1).sante;
        s.cable.EnvoyerEvenement(0, e);
        e.b += 1000, e.vers = 1;
        s.cable.EnvoyerEvenement(2, e);
        n.Passe(600);
        CHECK(s.Joueur(1).sante == avant);
        e.b += 1, e.force = 1000;
        s.cable.EnvoyerEvenement(0, e);
        n.Passe(600);
        CHECK(s.Joueur(1).sante >= avant - 40);  // jamais plus que ce qu'une vraie arme ferait d'un coup : 200 sur mille
        s.Joueur(1).mort = true, s.Joueur(1).sante = 0;
        n.Passe(1000);
        s.Joueur(1).mort = false, s.Joueur(1).sante = 200;
        n.Passe(500);
        e.b += 1;
        s.cable.EnvoyerEvenement(0, e);
        n.Passe(600);
        CHECK(s.Joueur(1).sante == 200);
        n.Passe(4000);
        g_mur = true;
        const std::size_t avantMur = n.reseau.blessures.size();
        n.R(0).ames[610].contre = s.Vue(0).pantin[1].lo;
        for (int coup = 0; coup < 8; ++coup) { hote.etres[610].tire = true; n.Passe(40); hote.etres[610].tire = false; n.Passe(300); }
        CHECK(n.reseau.blessures.size() == avantMur && s.Joueur(1).sante == 200);
        g_mur = false;
        n.R(0).ames[610].contre = 0;
        n.Passe(2000);
    }
    // A coups de poing.
    const int bras[2] = {s.P(1).monde.gestes, s.P(2).monde.gestes}, avant = s.Joueur(1).sante;
    n.reseau.blessures.clear();
    n.R(0).ames[614].contre = s.Vue(0).pantin[1].lo, n.R(0).ames[614].melee = true;
    n.Passe(9000);
    std::printf("  un coup de poing : %d et %d bras tendus, l'ami perd %d en %zu fois\n", s.P(1).monde.gestes - bras[0], s.P(2).monde.gestes - bras[1], avant - s.Joueur(1).sante, n.reseau.blessures.size());
    CHECK(gestes ? s.P(1).monde.gestes - bras[0] >= 4 && s.P(2).monde.gestes - bras[1] >= 4 : s.P(1).monde.gestes == bras[0] && s.P(2).monde.gestes == bras[1]);
    CHECK((gestes ? s.Joueur(1).sante < avant : s.Joueur(1).sante == avant) && s.Joueur(2).sante == s.Joueur(2).plein && std::all_of(n.reseau.blessures.begin(), n.reseau.blessures.end(), [](const HnhEvenement& e) { return (e.numero & 0xFFFFu) == 1 && e.vers == 1; }));
    CHECK(n.Fautes("une fusillade"));
    // L'arme retombe quand c'est fini, et tout s'en va.
    n.R(0).ames[614].contre = 0, n.R(0).ames[614].melee = false;
    n.Passe(4000);
    for (int k : {1, 2}) if (const Etre* e = SaCopie(n, k, 610)) CHECK(!e->vise);
    for (int k : {2, 1}) s.Quitter(k);
    n.Passe(8000);
    CHECK(n.Vide(1, "une fusillade") && n.Vide(2, "une fusillade") && n.Fautes("apres une fusillade"));
}
// Un ami frappe quelqu'un de la rue : chez le maitre, le vrai reagit. Le coup lui-meme ne lie pas les deux corps (comme hnh_online_combat.hpp : le jeu
// peut retirer la copie de l'ami) ; c'est l'ordre recu ensuite qui dit contre qui.
void Riposte() {
    if (!hnh_online::ModeStable()) return;
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30}, 12, 2);
    n.Commencer({1}, 40000);
    Monde &hote = s.P(0).monde, &moi = s.P(1).monde;
    int frappes = 0, reagit = 0;
    for (int fois = 0; fois < 4; ++fois) {
        const auto [copie, vrai] = n.Montre(1, [](const auto& c, const auto& v) { return !c.voiture && !c.e.dans && v.e.genre == HNH_G_PIETON && v.e.sante == 1000 && c.pres < 45 && !(c.e.drapeaux & (HNH_W_MORT | HNH_W_FUIT)); });
        if (!copie || !vrai) break;
        moi.Moi().arme = quatre::kPistolet;
        moi.etres[copie].sante -= 30, moi.etres[copie].par = Monde::moi;
        n.Passe(2500);
        ++frappes;
        reagit += n.R(0).ames[vrai].combats + n.R(0).ames[vrai].fuites > 0;
        CHECK(hote.etres[vrai].sante == 170);
    }
    std::printf("  la riposte : %d passants frappes par l'ami, %d reagissent chez l'hote\n", frappes, reagit);
    CHECK(frappes == 4 && reagit == (hnh_online::combat::Montre(1) ? 4 : 0));
    CHECK(n.Fautes("la riposte"));
}

// ================================================================== 3. les animaux
void Betes() {
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30}, 12, 2);  // avec un chien, le 241
    n.Gens(0, 620, quatre::kChien, {112, 82, 30}, {120, 74, 30}, 1).animal = true;
    Ame& oiseau = n.Gens(0, 621, quatre::kChien, {96, 80, 36}, {96, 80, 36}, 0);
    oiseau.animal = oiseau.vole = true;
    n.Commencer({1}, 45000);
    Monde &hote = s.P(0).monde, &moi = s.P(1).monde;
    const auto chiens = [&] { int c = 0; for (const auto& [id, e] : moi.etres) c += e.aNous && e.modele == quatre::kChien; return c; };
    float pire = 0;
    for (int t = 0; t < 8000; t += 200) {
        n.Passe(200);
        for (const std::uint64_t id : {241, 620}) if (const Etre* e = SaCopie(n, 1, id)) pire = std::max(pire, ve::Long(ve::Moins(e->pos, hote.etres[id].pos)));
    }
    std::printf("  les animaux : %d copies chez l'invite pour deux chiens, un oiseau en vol ; ecart au pire %.2f m\n", chiens(), pire);
    CHECK(SaCopie(n, 1, 241) && SaCopie(n, 1, 620) && !SaCopie(n, 1, 621) && chiens() == 2 && pire < 1.6f);
    CHECK(n.Fautes("les animaux"));
    if (Etre* e = SaCopie(n, 1, 620)) {  // blesse par l'invite : le vrai aussi, sans jamais ecrire sa vie
        moi.Moi().arme = quatre::kPistolet;
        e->sante -= 50, e->par = Monde::moi;
        n.Passe(2000);
        CHECK(hote.etres[620].sante == 150);
        hote.etres[620].sante = 0, hote.etres[620].mort = true;
        n.Passe(3000);
        const Etre* mort = SaCopie(n, 1, 620);
        CHECK(!mort || mort->mort || !mort->va);  // mort, ou au moins immobile
    }
    CHECK(n.Fautes("les animaux blesses"));
    s.Quitter(1);
    n.Passe(8000);
    CHECK(n.Vide(1, "les animaux") && n.Fautes("les animaux, a la fin"));
}

// ================================================================== le maitre ne decrit jamais un joueur, le corps d'un ami, un personnage de mission ni le second heros
void JamaisUnJoueur() {
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30}, 12, 2);
    // Un ancien corps de l'ami que le jeu de l'hote garde comme un passant, et le modele du second heros porte par quelqu'un d'autre.
    n.Gens(0, 630, quatre::kModeles[1], {106, 80, 30}, {112, 76, 30}, 1);
    n.Gens(0, 631, quatre::kModeles[3], {98, 78, 30}, {98, 78, 30}, 0);
    int dits = 0, montres = 0;
    n.Commencer({1}, 500);
    for (int t = 0; t < 45000; t += 200) {
        n.Passe(200);
        for (const auto& [num, v] : n.reseau.foules[0]) dits += v.e.modele == quatre::kModeles[1] || v.e.modele == quatre::kModeles[3] || (v.e.drapeaux & HNH_W_MISSION);
        for (const auto& [id, e] : s.P(1).monde.etres) montres += e.aNous && (e.modele == quatre::kModeles[1] || e.modele == quatre::kModeles[3]);
    }
    std::printf("  jamais un joueur : %d descriptions d'un corps de joueur, du second heros ou de la mission ; %d fois montre chez l'ami\n", dits, montres);
    CHECK(!dits && !montres && n.Copies(1, false) >= 8 && n.Fautes("jamais un joueur"));
}

// ================================================================== 5. les places : ce qui est pres de chaque ami d'abord, et rien ne clignote a la limite
void LesPlaces() {
    Nuit n;
    Soiree& s = n.s;
    s.Poser(1, {100, 205, 30});
    s.Poser(2, {215, 95, 30});
    n.reseau.parJoueur = 96;  // ce que « reseau » doit porter ; la limite d'avant (48) est rejouee par les autres essais
    // Autour de l'hote seul : quatre-vingts passants. Autour de chaque ami : trente. Et la mission, tout pres du premier.
    const auto rond = [&](std::uint64_t id, int combien, const V3& c, float d0, float pas) {
        for (int i = 0; i < combien; ++i) {
            const float a = static_cast<float>(i) * 2.39996f, d = d0 + pas * static_cast<float>(i);
            const V3 p{c.x + std::cos(a) * d, c.y + std::sin(a) * d, c.z};
            n.Gens(0, id + static_cast<unsigned>(i), Passant(i), p, {p.x + 3, p.y + 2, p.z}, i % 3 ? 1.0f : 0.0f);
        }
    };
    rond(2000, 80, {90, 85, 30}, 5, 0.35f);
    rond(2100, 30, {100, 205, 30}, 7, 1.0f);
    rond(2200, 30, {215, 95, 30}, 7, 1.0f);
    for (int i = 0; i < 12; ++i) n.Gens(0, 2300 + static_cast<unsigned>(i), Passant(i), {94 + 4.0f * static_cast<float>(i % 4), 214 + 4.0f * static_cast<float>(i / 4), 30}, {}, 0).mission = true;
    n.Commencer({1, 2}, 60000);
    int proches = 0, dits = 0, changes = 0;
    std::map<std::uint64_t, bool> avant;
    for (int t = 0; t < 12000; t += 120) {
        n.Passe(120);
        proches = dits = 0;
        for (auto& [cle, v] : s.P(0).foule.suivies) {
            if (v.voiture || cle.first == s.Vue(0).pantin[1].lo || cle.first == s.Vue(0).pantin[2].lo) continue;
            if (const auto i = avant.find(cle.first); i != avant.end() && i->second != v.enListe) ++changes;
            avant[cle.first] = v.enListe;
            if (v.mission) continue;
            for (int k : {1, 2}) if (ve::Long(ve::Moins(ve::De(v.e.pos), s.Joueur(k).pos)) < 38) { ++proches; dits += v.enListe; break; }
        }
    }
    const Part a = Communs(n, 1, 0, 35), b = Communs(n, 2, 0, 35);
    std::printf("  les places : %d passants a moins de 38 m d'un ami, %d decrits ; %d et %d copies pour %d et %d vrais ; %d entrees ou sorties de la liste en douze secondes\n", proches, dits, a.la, b.la, a.vrais, b.vrais, changes);
    CHECK(proches >= 50 && dits == proches);
    CHECK(a.la * 10 >= a.vrais * 9 && b.la * 10 >= b.vrais * 9 && changes <= 12);
    CHECK(n.Fautes("les places"));
}

// ================================================================== 4. la police et les etoiles : les memes pour tout le groupe
void Etoiles() {
    if (!hnh_online::combat::Montre(2)) return;
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30}, 12, 2);
    n.Ville(1, {108, 80, 30}, 16, 4);
    n.R(1).cible = 12;
    s.P(1).tourne = 0.7f;
    n.Commencer({1, 2}, 4000);
    const auto toutes = [&](int e) { return s.P(0).monde.etoiles == e && s.P(1).monde.etoiles == e && s.P(2).monde.etoiles == e; };
    const auto dire = [&](const char* quoi, bool bon) {
        if (!bon) std::printf("  les etoiles, %s : %d chez l'hote, %d et %d chez les amis, %zu messages\n", quoi, s.P(0).monde.etoiles, s.P(1).monde.etoiles, s.P(2).monde.etoiles, n.reseau.recherches.size());
        return bon;
    };
    s.P(0).monde.etoiles = 2;
    n.Passe(3000);
    CHECK(dire("l'hote est recherche", toutes(2)));
    s.P(1).monde.etoiles = 3;
    n.Passe(3000);
    CHECK(dire("un ami en prend trois", toutes(3)));
    const std::size_t dits = n.reseau.recherches.size();
    n.Passe(20000);
    CHECK(dire("vingt secondes plus tard", toutes(3) && n.reseau.recherches.size() - dits <= 4));  // elles ne tournent pas en rond
    // Sa police a lui ne nait plus : celle du maitre suffit. Et sa propre foule continue de s'effacer, meme recherche.
    CHECK(!n.R(1).flics && n.R(1).ignore && n.R(0).flics && !n.R(0).ignore);
    CHECK(n.Ambiants(1, false, 60) <= 3 && n.Copies(1, false) >= 8);
    s.P(0).monde.etoiles = 0;
    n.Passe(3000);
    CHECK(dire("c'est fini", toutes(0)));
    // En mission, la mission garde la main ; et qui a coche « jamais recherche » ne l'est jamais.
    bool mission = true;
    s.P(1).partie.mission = [&mission](const Ref&) { return mission; };
    n.R(2).maximum = 0;
    n.Passe(1000);
    s.P(0).monde.etoiles = 4;
    n.Passe(3000);
    CHECK(dire("en mission", s.P(1).monde.etoiles == 0 && s.P(2).monde.etoiles == 0 && s.P(0).monde.etoiles == 4));
    s.P(1).partie.mission = nullptr;
    s.P(0).monde.etoiles = 0;
    n.Passe(2000);
    // Il s'en va : sa police lui revient.
    s.Quitter(1);
    n.Passe(2000);
    CHECK(n.R(1).flics && !n.R(1).ignore && n.Fautes("les etoiles"));
}

// ================================================================== le droit du script : rien ne nait ni ne part sans lui, et ce qui doit partir part vraiment
void SansDroit() {
    Nuit n;
    Soiree& s = n.s;
    for (int k = 0; k < kPcs; ++k) s.P(k).monde.passage = quatre::Passage::kTrous;
    n.Ville(0, {100, 95, 30});
    n.Ville(1, {108, 80, 30}, 12, 4);
    s.P(1).tourne = 0.7f;
    n.Commencer({1}, 40000);
    Monde& moi = s.P(1).monde;
    const auto perdus = [&] { return moi.creationsRefusees + moi.retraitsPerdus + moi.modelesPerdus; };
    std::printf("  le script : apres quarante secondes, %d passants montres, %d creations refusees, %d retraits et %d modeles perdus\n", n.Copies(1, false), moi.creationsRefusees, moi.retraitsPerdus, moi.modelesPerdus);
    CHECK(n.Copies(1, false) >= 18 && !perdus());
    // Quatre secondes sans aucun droit, juste quand toute la foule doit partir : il est loin d'un coup.
    moi.tenu = quatre::kScriptSansDroit;
    const int nees = static_cast<int>(moi.taches.size());
    s.Poser(1, {100, 230, 30});
    n.Passe(4000);
    CHECK(!perdus() && static_cast<int>(moi.taches.size()) == nees);
    moi.tenu = 0;
    n.Passe(9000);
    const auto restent = [&] {  // nes de la foule, encore la, et que plus personne ne suit
        int r = 0;
        for (const auto& [id, e] : moi.etres) {
            if (!e.aNous || std::find(std::begin(quatre::kModeles), std::end(quatre::kModeles), e.modele) != std::end(quatre::kModeles)) continue;
            r += std::none_of(s.P(1).foule.copies.begin(), s.P(1).foule.copies.end(), [&](const auto& c) { return c.second.etape != mo::Etape::kVue && c.second.r.lo == id; }) &&
                 std::none_of(s.P(1).foule.retenues.begin(), s.P(1).foule.retenues.end(), [&](const auto& l) { return l.r.lo == id; });
        }
        return r;
    };
    const int restes = restent();
    std::printf("  le script : quatre secondes sans droit pendant un depart, puis %d corps oublies dans la rue, %d gestes perdus\n", restes, perdus());
    CHECK(!restes && !perdus());
    s.Quitter(1);
    n.Passe(12000);
    CHECK(n.Vide(1, "le droit du script") && !perdus() && n.Fautes("le droit du script"));
}

// ================================================================== le jeu du maitre s'arrete (il charge, il sauvegarde, sa ligne tousse) : la rue de l'ami vit quand meme
void MaitreMuet() {
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30}, 24);
    s.P(1).tourne = 0.7f;
    n.Commencer({1}, 20000);
    std::map<std::uint64_t, V3> avant;
    // Sur deux secondes : combien de copies de passants, et combien ont avance.
    const auto pas = [&](int ms) {
        std::pair<int, int> r{0, 0};
        const auto photo = [&] {
            std::map<std::uint64_t, V3> p;
            for (const auto& [cle, c] : s.P(1).foule.copies)
                if (const Etre* e = c.etape == mo::Etape::kLa && !c.voiture && !c.e.dans ? s.P(1).monde.Lui(c.r) : nullptr; e && !e->mort) p[c.r.lo] = e->pos;
            return p;
        };
        avant = photo();
        n.Passe(ms);
        for (const auto& [id, ou] : photo()) if (const auto i = avant.find(id); i != avant.end()) ++r.first, r.second += ve::Long(ve::Moins(ou, i->second)) > 0.6f;
        return r;
    };
    const auto vit = pas(2000);
    s.P(0).monde.Arreter(true);
    n.Passe(1500);
    const auto arrete = pas(2000);
    s.P(0).monde.Arreter(false);
    n.Passe(6000);
    const auto apres = pas(2000);
    const Part p = Communs(n, 1, 0, 45);
    std::printf("  le maitre muet : %d passants sur %d avancent avant, %d sur %d pendant l'arret, %d sur %d apres ; communs de nouveau %d sur %d\n", vit.second, vit.first, arrete.second, arrete.first, apres.second, apres.first, p.la, p.vrais);
    CHECK(vit.second >= 6 && arrete.first >= vit.first - 2 && arrete.second * 2 >= vit.second);
    CHECK(apres.second >= 5 && p.la * 10 >= p.vrais * 8 && n.Fautes("le maitre muet"));
}

const std::vector<std::pair<const char*, void (*)()>>& MesEssais() {
    static const std::vector<std::pair<const char*, void (*)()>> l = {
        {"tout de suite", ToutDeSuite}, {"fusillade", Fusillade}, {"riposte", Riposte}, {"betes", Betes}, {"jamais un joueur", JamaisUnJoueur},
        {"places", LesPlaces}, {"etoiles", Etoiles}, {"sans droit", SansDroit}, {"muet", MaitreMuet}};
    return l;
}
