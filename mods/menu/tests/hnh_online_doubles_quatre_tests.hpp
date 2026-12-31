// HNH en ligne, a quatre : un ami, un corps (1.16.1, « on se voit en double »). Inclus par hnh_online_quatre_tests.hpp, apres
// hnh_online_corps_quatre_tests.hpp. Le menu passe tantot sur le script de l'histoire, tantot sur un autre (Passage) : c'est ce que le banc ne savait pas,
// et c'est pour cela qu'il n'avait rien vu. Chacun de ces scenarios echoue sur la 1.16.0.
#pragma once
#if __has_include("hnh_online_veilleur.hpp")  // absent : la 1.16.0, sur laquelle ces essais doivent echouer
#include "hnh_online_veilleur.hpp"
#define HNH_AVEC_VEILLEUR
#endif

namespace quatre {

// Ce que chacun a sous les yeux, image par image : jamais deux corps visibles d'un meme ami, jamais mon propre visage sur un autre.
struct Veille {
    Soiree& s;
    const char* ou;
    int doubles = 0, pire = 0, arrets = 0;                           // arrets : ce qui aurait ferme le vrai jeu
    std::uint32_t sansCorps = 0;                                     // le plus long moment ou un ami, tout pres et a pied, n'avait pas de corps
    std::array<std::array<std::uint32_t, kPcs>, kPcs> depuis{};
    std::string premier, arret;
    Veille(Soiree& soiree, const char* nom) : s(soiree), ou(nom) {}
    const char* Regle() const { return PassageDuBanc() == Passage::kTrous ? "1.16.1, avec des trous" : PassageDuBanc() == Passage::kAlterne ? "moteur 1.16.0, un script sur deux" : "sans trou"; }
    static bool Lui(const Etre& e, int j) { return !e.voiture && (e.modele == kModeles[j] || e.modele == (kModeles[j] ^ 0xFFFF)); }
    int Vus(int k, int j) const {                                    // rendus au jeu ou non : le joueur, lui, ne fait pas la difference
        const auto& etres = s.P(k).monde.etres;
        return static_cast<int>(std::count_if(etres.begin(), etres.end(), [&](const auto& x) { return x.second.aNous && x.second.visible && x.second.alpha && Lui(x.second, j); }));
    }
    int Restes(int k) const {                                        // visibles ou caches, tout ce qui est ne de nous
        const auto& etres = s.P(k).monde.etres;
        return static_cast<int>(std::count_if(etres.begin(), etres.end(), [&](const auto& x) {
            bool ami = false;
            for (int j = 0; j < kPcs; ++j) ami = ami || Lui(x.second, j);
            return x.second.aNous && ami;
        }));
    }
    void Regarder() {
        for (auto& pc : s.pc) {  // les autres fautes sont celles du moteur d'avant (un repere sans droit) : d'autres essais les comptent
            for (const std::string& f : pc->monde.fautes) if (f.find("vrai jeu s'arrete") != std::string::npos && !arrets++) arret = f;
            pc->monde.fautes.clear();
        }
        for (int k = 0; k < kPcs; ++k)
            for (int j = 0; j < kPcs; ++j) {
                const int n = Vus(k, j);
                pire = std::max(pire, n);
                if (n > (j == k ? 0 : 1) && !doubles++)
                    premier = "chez le joueur " + std::to_string(k + 1) + ", " + std::to_string(n) + " corps du joueur " + std::to_string(j + 1) + " a " + std::to_string(s.cable.ms) + " ms";
                const bool attendu = j != k && !n && s.P(k).partie.Dedans() && s.P(j).partie.Dedans() && !s.P(k).charge && !s.P(k).muet && !s.P(j).charge && !s.P(j).muet && !s.Joueur(j).mort &&
                                     !s.Joueur(j).dans && !s.Joueur(k).dans && ve::Long(ve::Moins(s.Joueur(j).pos, s.Joueur(k).pos)) < 60;
                std::uint32_t& a = depuis[static_cast<std::size_t>(k)][static_cast<std::size_t>(j)];
                if (!attendu) a = 0;
                else if (!a) a = s.cable.ms;
                else sansCorps = std::max(sansCorps, s.cable.ms - a);
            }
    }
    void Passe(std::uint32_t duree) {
        for (std::uint32_t t = 0; t < duree; ++t) {
            const int avant = s.images;
            s.Passe(1);
            if (s.images != avant) Regarder();
        }
    }
    bool Bon(std::uint32_t auPlusSans = 6000) {
        if (doubles) std::printf("  un ami, un corps, %s (%s) : %d fois en double (%d corps au pire), d'abord %s\n", ou, Regle(), doubles, pire, premier.c_str());
        if (sansCorps > auPlusSans) std::printf("  un ami, un corps, %s (%s) : un ami tout pres est reste %u ms sans corps\n", ou, Regle(), sansCorps);
        if (arrets) std::printf("  un ami, un corps, %s (%s) : %d fois, %s\n", ou, Regle(), arrets, arret.c_str());
        return !doubles && !arrets && sansCorps <= auPlusSans;
    }
    // Tout le monde sort, et rien ne reste : ni visible, ni cache.
    bool Vide() {
        for (int k = kPcs - 1; k >= 0; --k) s.Quitter(k);
        for (int n = 0; n < 60 && std::any_of(s.pc.begin(), s.pc.end(), [](const auto& p) { return p->partie.AFinir(); }); ++n) Passe(1000);
        bool bon = true;
        for (int k = 0; k < kPcs; ++k) {
            const int n = Restes(k);
            if (n || s.P(k).monde.epingles) std::printf("  un ami, un corps, %s (%s) : apres la partie, il reste %d corps chez le joueur %d, et %d epingles\n", ou, Regle(), n, k + 1, s.P(k).monde.epingles);
            bon = bon && !n && !s.P(k).monde.epingles;
        }
        return bon;
    }
};
struct Regle {  // la regle des scripts pour tous les mondes de la soiree
    const Passage avant = PassageDuBanc();
    explicit Regle(Passage p) { PassageDuBanc() = p; }
    ~Regle() { PassageDuBanc() = avant; }
};
void Entrent(Soiree& s, Veille& v, int combien = kPcs) {
    for (auto& p : s.pc) p->monde.ecran = true;
    CHECK(s.Heberger());
    v.Passe(500);
    for (int k = 1; k < combien; ++k) { CHECK(s.Rejoindre(k)); v.Passe(900); }
    v.Passe(6000);
}

// La partie du 31 decembre : il arrive, et part aussitot cent dix metres plus loin ; puis il revient. Son ancien corps restait debout la ou il etait.
void SauterCentDixMetres(Passage p) {
    const Regle regle(p);
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Veille v(s, "il saute cent dix metres");
    Entrent(s, v);
    for (int n = 0; n < 4; ++n) {
        s.Poser(1, n % 2 ? V3{103, 90, 30} : V3{103, 200, 30});
        v.Passe(9000);
        for (int k : {0, 2, 3}) CHECK(v.Vus(k, 1) == 1);
    }
    CHECK(v.Bon());
    CHECK(v.Vide());
}
// Il part et revient, change de personnage, meurt et revient a la vie.
void PartirChangerMourir(Passage p) {
    const Regle regle(p);
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Veille v(s, "partir, changer, mourir");
    Entrent(s, v);
    for (int n = 0; n < 3; ++n) {
        s.Quitter(2);
        v.Passe(4000);
        for (int k : {0, 1, 3}) CHECK(v.Vus(k, 2) == 0);
        CHECK(s.Rejoindre(2));
        v.Passe(6000);
        for (int k : {0, 1, 3}) CHECK(v.Vus(k, 2) == 1);
        s.Joueur(3).modele ^= 0xFFFF;
        v.Passe(9000);
        for (int k : {0, 1, 2}) {
            const Etre* e = s.P(k).monde.Lui(s.Vue(k).pantin[3]);
            CHECK(e && e->modele == s.Joueur(3).modele && v.Vus(k, 3) == 1);
        }
        s.Joueur(1).mort = true, s.Joueur(1).sante = 0;
        v.Passe(4000);
        s.Joueur(1).mort = false, s.Joueur(1).sante = 200;
        s.Poser(1, {110.0f + static_cast<float>(n), 85, 30});
        v.Passe(9000);
        for (int k : {0, 2, 3}) CHECK(v.Vus(k, 1) == 1);
    }
    CHECK(v.Bon());
    CHECK(v.Vide());
}
// Il monte en voiture, roule, descend ; puis chacun s'arrete a son tour (une pause, un chargement) pendant que les autres s'en vont plus loin.
void VoiturePauseChargement(Passage p) {
    const Regle regle(p);
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Veille v(s, "voiture, pause, chargement");
    Entrent(s, v);
    s.P(1).monde.Monter(Monde::moi, 10, ve::kVolant);
    v.Passe(3000);
    s.P(1).roule = 10, s.P(1).vire = 0.3f;
    v.Passe(8000);
    s.P(1).roule = s.P(1).vire = 0;
    v.Passe(2000);
    s.P(1).monde.Descendre(Monde::moi);
    v.Passe(8000);
    for (int k : {0, 2, 3}) CHECK(v.Vus(k, 1) == 1);
    s.P(0).muet = true;  // l'hote est dans le menu pause : son jeu ne rend plus la main
    s.Poser(2, {103, 190, 30});
    v.Passe(4000);
    s.P(0).muet = false;
    v.Passe(9000);
    CHECK(v.Vus(0, 2) == 1);
    s.P(3).charge = true;  // le dernier recharge sa sauvegarde ; ses copies sont dans l'ancien monde, ou reviennent avec lui
    s.Poser(2, {103, 90, 30});
    v.Passe(5000);
    s.P(3).charge = false;
    v.Passe(9000);
    for (int j : {0, 1, 2}) CHECK(v.Vus(3, j) == 1);
    CHECK(v.Bon());
    CHECK(v.Vide());
}
// Au loin, le jeu simplifie la copie : DELETE_PED n'y fait rien. Rendue au jeu, elle restait visible, avec son visage, aussi longtemps qu'il le voulait.
void RenduMaisVisible(Passage p) {
    const Regle regle(p);
    const Lecture lecture(82);
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    for (auto& pc : s.pc) pc->monde.rangement = 25000;
    Veille v(s, "simplifie, puis rendu au jeu");
    Entrent(s, v);
    for (int n = 0; n < 3; ++n) {
        s.Poser(1, {103, n % 2 ? 230.0f : 330.0f, 30});
        v.Passe(12000);
        for (int k : {0, 2, 3}) CHECK(v.Vus(k, 1) == 1);
    }
    s.Poser(1, {103, 90, 30});
    v.Passe(9000);
    for (int k : {0, 2, 3}) CHECK(v.Vus(k, 1) == 1);
    CHECK(v.Bon());
    for (auto& pc : s.pc) pc->monde.rangement = 800;
    CHECK(v.Vide());
}
// Le jeu met vingt-cinq secondes a finir une creation : elle est abandonnee, redemandee, et le premier corps arrive quand meme, a cote du second.
void CreationTardive(Passage p) {
    const Regle regle(p);
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Veille v(s, "une creation tardive");
    Entrent(s, v, 1);
    s.P(0).monde.creation = 25000;
    CHECK(s.Rejoindre(1));
    CHECK(s.Jusque(8000, [&] { return s.P(0).monde.EnCours(false) > 0; }));
    s.P(0).monde.creation = 150;
    v.Passe(45000);
    CHECK(v.Vus(0, 1) == 1 && v.Restes(0) == 1);
    CHECK(v.Bon(45000));
    CHECK(v.Vide());
}
// Le reseau coupe, et l'on sort de la partie, pendant que le menu n'a aucun droit : les corps ne partent qu'au passage suivant, mais ils partent.
void PartirSansDroit() {
    const Regle regle(Passage::kTrous);
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Veille v(s, "partir sans aucun droit");
    Entrent(s, v);
    for (auto& pc : s.pc) pc->monde.tenu = kScriptSansDroit;
    s.cable.Couper(1, 20000);  // le noyau le dit parti au bout de quatre secondes
    v.Passe(4600);
    for (int k : {0, 2, 3}) CHECK(v.Vus(1, k) == 0 && v.Vus(k, 1) == 0 && v.Restes(k) == 3);  // caches tout de suite, sans attendre le droit de les effacer
    for (int k = kPcs - 1; k >= 0; --k) s.Quitter(k);
    v.Passe(2000);
    for (int k = 0; k < kPcs; ++k)
        for (int j = 0; j < kPcs; ++j) CHECK(v.Vus(k, j) == 0);
    for (auto& pc : s.pc) pc->monde.tenu = 0;
    v.Passe(6000);
    for (int k = 0; k < kPcs; ++k) CHECK(v.Restes(k) == 0 && !s.P(k).monde.epingles && !s.P(k).partie.AFinir());
    CHECK(v.Bon());
}
// Une autre histoire commence chez lui. Le jeu lache ce qu'il tenait pour nous (0x13C6BE0) : personne n'est efface, il rangera ces gens quand il voudra, et
// DELETE_... ne peut plus rien sur eux tant qu'on ne les a pas repris.
void HistoireRepart(Monde& m) {
    m.NouvelleHistoire();
    for (auto& [id, e] : m.etres) if (e.aNous && e.createur && !e.rendue) e.createur = -1, e.rendue = true, e.rendueA = m.ms;
}
// Le script de l'histoire se termine et repart sous un autre numero : le jeu lache les corps des amis. Ils sont repris aussitot, aucun ne disparait ni ne
// se dedouble, et ils partent encore quand il le faut. Au premier niveau de prudence rien n'est repris : ils sont caches, et le jeu les range.
void HistoireChange() {
    const Regle regle(Passage::kTrous);
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Veille v(s, "l'histoire repart");
    Entrent(s, v);
    for (int n = 0; n < 3; ++n) {
        const auto avant = s.Vue(0).pantin;
        for (auto& pc : s.pc) HistoireRepart(pc->monde);
        v.Passe(3000);
        for (int k = 0; k < kPcs; ++k)
            for (int j = 0; j < kPcs; ++j) CHECK(j == k || v.Vus(k, j) == 1);
        if (pa::Montre(1)) for (int j : {1, 2, 3}) CHECK(s.Vue(0).pantin[j].lo == avant[j].lo);  // le meme corps : repris, pas refait
        s.Poser(1, n % 2 ? V3{103, 90, 30} : V3{103, 200, 30});
        v.Passe(9000);
        for (int k : {0, 2, 3}) CHECK(v.Vus(k, 1) == 1);
    }
    for (auto& pc : s.pc) HistoireRepart(pc->monde);  // et juste avant de partir
    CHECK(v.Bon());
    CHECK(v.Vide());
}
// Mon histoire a deux heros, et un ami joue l'autre : le mien quitte les yeux tant que l'ami est la, jamais en mission ni assis, et il revient toujours.
void AutreHeros() {
    const Regle regle(Passage::kTrous);
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Veille v(s, "l'autre heros");
    static bool enMission;
    enMission = false;
    Monde& m = s.P(0).monde;
    m.Naitre(2, false, kModeles[1], {103, 95, 30});  // chez le premier, le heros que joue le deuxieme
    s.P(0).partie.mission = [](const Ref&) { return enMission; };
    Entrent(s, v, 2);
    const auto visible = [&] { return m.etres[2].visible; };
    CHECK(visible() == !pa::Montre(1) && v.Vus(0, 1) == 1);
    enMission = true;
    v.Passe(2000);
    CHECK(visible());
    enMission = false;
    v.Passe(2000);
    CHECK(visible() == !pa::Montre(1));
    m.Monter(2, 10, 0);
    v.Passe(1000);
    CHECK(visible());
    m.Descendre(2);
    v.Passe(3000);
    CHECK(visible() == !pa::Montre(1));
    s.Poser(1, {103, 250, 30});
    v.Passe(9000);
    CHECK(visible() && v.Vus(0, 1) == 1);
    s.Poser(1, {103, 90, 30});
    v.Passe(9000);
    CHECK(visible() == !pa::Montre(1));
    s.Quitter(1);
    v.Passe(5000);
    CHECK(visible());
    CHECK(s.Rejoindre(1));
    v.Passe(8000);
    CHECK(visible() == !pa::Montre(1));
    m.etres[2].visible = true;  // l'histoire elle-meme le cache : ce n'est pas a nous de le montrer
    CHECK(v.Bon());
    CHECK(v.Vide());
    CHECK(visible());
    m.etres[2].visible = false;
    CHECK(s.Heberger() && s.Rejoindre(1));
    v.Passe(8000);
    CHECK(!visible());
    CHECK(v.Vide() && !visible());
}
// Un ami s'en va alors que sa copie est au loin, simplifiee : a pied, puis au volant. La cacher arreterait le jeu (0xb19f82). Elle est transparente et rendue
// au jeu ; si je la rejoins avant qu'il l'ait rangee, elle est cachee, puis effacee.
void PartirAuLoin(Passage p) {
    const Regle regle(p);
    const Lecture lecture(82);
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    for (auto& pc : s.pc) pc->monde.rangement = 25000;
    Veille v(s, "partir au loin");
    Entrent(s, v);
    for (int n = 0; n < 2; ++n) {
        if (n) s.P(1).monde.Monter(Monde::moi, 10, ve::kVolant), v.Passe(3000);
        for (int k : {0, 2, 3}) s.Poser(k, {103.0f + 2.0f * static_cast<float>(k), 230, 30});  // eux s'en vont : sa copie reste, et se simplifie
        v.Passe(1200);
        s.Quitter(1);
        v.Passe(3000);
        for (int k : {0, 2, 3}) CHECK(v.Vus(k, 1) == 0);
        for (int k : {0, 2, 3}) s.Poser(k, {103.0f + 2.0f * static_cast<float>(k), 90, 30});
        v.Passe(6000);
        for (int k : {0, 2, 3}) {
            const auto& etres = s.P(k).monde.etres;
            CHECK(v.Vus(k, 1) == 0 && std::none_of(etres.begin(), etres.end(), [](const auto& x) { return x.second.aNous && Veille::Lui(x.second, 1); }));
        }
        if (n) s.P(1).monde.Descendre(Monde::moi);
        CHECK(s.Rejoindre(1));
        v.Passe(9000);
        for (int k : {0, 2, 3}) CHECK(v.Vus(k, 1) == 1);
    }
    CHECK(v.Bon());
    for (auto& pc : s.pc) pc->monde.rangement = 800;
    CHECK(v.Vide());
}
// L'autre heros est cache, et je m'en vais loin de lui : simplifie, le remontrer arreterait le jeu. Il redevient visible quand je reviens, meme si la
// partie est finie entre-temps.
void AutreHerosAuLoin() {
    const Regle regle(Passage::kTrous);
    const Lecture lecture(82);
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Veille v(s, "l'autre heros, au loin");
    Monde& m = s.P(0).monde;
    m.Naitre(2, false, kModeles[1], {103, 95, 30});
    Entrent(s, v, 2);
    const auto visible = [&] { return m.etres[2].visible; };
    CHECK(visible() == !pa::Montre(1));
    s.Poser(0, {103, 230, 30});
    v.Passe(3000);
    s.Quitter(1);
    v.Passe(6000);
    CHECK(visible() == !pa::Montre(1));
    s.Poser(0, {103, 90, 30});
    v.Passe(1000);
    CHECK(visible());
    CHECK(s.Rejoindre(1));
    v.Passe(8000);
    CHECK(visible() == !pa::Montre(1));
    s.Poser(0, {103, 230, 30});
    v.Passe(1000);
    s.Quitter(0);
    v.Passe(6000);
    CHECK(visible() == !pa::Montre(1) && s.P(0).partie.AFinir() == pa::Montre(1));
    s.Poser(0, {103, 90, 30});
    v.Passe(1000);
    CHECK(visible() && !s.P(0).partie.AFinir());
    CHECK(v.Bon(60000) && v.Vide());
}
// Une copie de la foule qui a le visage d'un joueur, present ou parti depuis peu. Rendue au jeu sous nos yeux, elle se promenait dans la rue a cote de lui.
// Un passant ordinaire, lui, reste : il ne doit pas disparaitre d'un coup.
void VisageRendu() {
    namespace re = hnh_online::registre;
    const Regle regle(Passage::kTrous);
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Veille v(s, "un visage rendu au jeu");
    Monde& m = s.P(0).monde;
    m.rangement = 25000;
    Entrent(s, v);
    const auto rendre = [&](std::uint64_t id, std::uint64_t modele) {
        m.Naitre(id, false, modele, {104, 96, 30});
        m.etres[id].aNous = true;
        const Soiree::Chez chez(s, 0);
        re::Retirer(hnh_online::Morceau::kMonde, m.De(id), modele, re::Sorte::kPietonRendu, m.ms);
    };
    rendre(9001, kModeles[1]);
    CHECK(v.Vus(0, 1) == 1);
    rendre(9002, 0x5C14EDFA0BAD0001ull);
    s.Quitter(2);
    v.Passe(3000);
    rendre(9003, kModeles[2]);
    CHECK(v.Vus(0, 2) == 0);
    v.Passe(3000);
    CHECK(!m.etres.contains(9001) && !m.etres.contains(9003));
    CHECK(m.etres.contains(9002) && m.etres[9002].visible);
    m.etres.erase(9002);
    CHECK(v.Bon());
    m.rangement = 800;
    CHECK(v.Vide());
}
#ifdef HNH_AVEC_VEILLEUR
// Une faute arrete le menu du deuxieme. Une dizaine de secondes apres, le second script sort de la partie a sa place : plus un corps chez lui, plus de lui
// ailleurs. Mais un menu qui attend seulement un modele, deux cents tours sans battre, n'est pas mort : personne ne le sort de la partie.
void MenuArrete() {
    const Regle regle(Passage::kTrous);
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Veille v(s, "le menu s'arrete");
    Entrent(s, v);
    hnh_online::veilleur::Guet guet;
    std::uint32_t battement = 0;
    const auto tour = [&] {
        const Soiree::Chez chez(s, 1);
        return guet.Tour(battement, &s.P(1).partie, s.P(1).monde.ms);
    };
    for (int n = 0; n < 40; ++n) { ++battement; v.Passe(guet.Pause()); CHECK(tour() && guet.Pause() == 250 && !guet.pas); }  // il bat : rien
    for (int n = 0; n < 250; ++n) { v.Passe(16); CHECK(tour() && !guet.pas); }  // il attend un modele
    ++battement;
    CHECK(tour() && guet.Pause() == 250 && s.P(1).partie.Active() && v.Restes(1) == 3);
    s.P(1).muet = true;
    int tours = 0;
    while (tours < 2000 && tour()) { v.Passe(std::max<std::uint32_t>(16, guet.Pause())); ++tours; }
    CHECK(tours >= 600 && tours < 2000 && guet.pas == 3 && v.Restes(1) == 0 && !s.P(1).monde.epingles && !s.P(1).partie.Active());
    v.Passe(6000);
    for (int k : {0, 2, 3}) CHECK(v.Vus(k, 1) == 0);
    CHECK(v.Bon());
    s.P(1).muet = false;
    CHECK(v.Vide());
}
#endif
void DoublesAQuatre() {
    if (!hnh_online::ModeStable()) return;
    for (const Passage p : {Passage::kTrous, Passage::kAlterne}) {
        SauterCentDixMetres(p);
        PartirChangerMourir(p);
        VoiturePauseChargement(p);
        RenduMaisVisible(p);
        CreationTardive(p);
        PartirAuLoin(p);
    }
    PartirSansDroit();
    HistoireChange();
    AutreHeros();
    AutreHerosAuLoin();
    VisageRendu();
#ifdef HNH_AVEC_VEILLEUR
    MenuArrete();
#endif
}

}  // namespace quatre
