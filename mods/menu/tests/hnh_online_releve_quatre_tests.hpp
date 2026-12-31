// HNH en ligne, 1.17 : la partie change de mains, au volant et a pied. L'hote s'en va, ou son jeu s'arrete net ; les autres restent assis, dans la meme
// voiture, et personne n'est en double. Quatre PC imites (hnh_online_quatre_tests.hpp) ; la place d'un joueur ne change jamais, l'hote est un role.
#pragma once
#include <cstdlib>

namespace quatre {

// La phrase de la seance : « ce joueur est parti ». Un menu d'avant la 1.17 ne la connait pas.
template <class P> void DireParti(P& partie, std::uint32_t place) { if constexpr (requires { partie.EstParti(place); }) partie.EstParti(place); }

// Apres chaque image de chacun : ceux qui doivent rester assis le sont-ils, dans la voiture d'avant, sans une image dehors ?
struct Vigie {
    Soiree& s;
    std::array<std::uint64_t, kPcs> dans{};          // la voiture de chacun, au depart ; zero : on ne le regarde pas
    std::array<int, kPcs> dehors{}, effacee{}, siege{};
    std::array<float, kPcs> lente{}, saut{};         // la plus petite allure de sa voiture, et son plus grand bond d'une image a l'autre
    std::array<V3, kPcs> avant{};
    explicit Vigie(Soiree& la) : s(la) {}
    void Regarder(std::initializer_list<int> qui) {
        for (const int k : qui) dans[k] = s.Joueur(k).dans, siege[k] = s.Joueur(k).siege, lente[k] = 1e9f, avant[k] = s.P(k).monde.etres[dans[k]].pos;
        s.apres = [this](int k) {
            if (!dans[k]) return;
            const auto it = s.P(k).monde.etres.find(dans[k]);
            if (it == s.P(k).monde.etres.end()) { ++effacee[k]; return; }
            if (s.Joueur(k).dans != dans[k] || s.Joueur(k).siege != siege[k]) ++dehors[k];
            lente[k] = std::min(lente[k], ve::Long(it->second.vit));
            saut[k] = std::max(saut[k], ve::Long(ve::Moins(it->second.pos, avant[k])));
            avant[k] = it->second.pos;
        };
    }
    ~Vigie() { s.apres = nullptr; }
    bool Assis(const char* ou) const {
        bool bon = true;
        for (int k = 0; k < kPcs; ++k) {
            if (!dans[k]) continue;
            if (dehors[k] || effacee[k]) std::printf("  la releve, %s : le joueur %d est dehors %d images, sa voiture effacee %d images\n", ou, k + 1, dehors[k], effacee[k]);
            bon = bon && !dehors[k] && !effacee[k];
        }
        return bon;
    }
};

// Son jeu est relance : un programme neuf, un monde neuf, et rien de la partie d'avant en memoire.
void Relancer(Soiree& s, int k) {
    const auto neuve = std::make_unique<Soiree>();
    s.pc[static_cast<std::size_t>(k)] = std::move(neuve->pc[static_cast<std::size_t>(k)]);
    s.P(k).monde.ms = s.cable.ms + s.cable.decalage[static_cast<std::size_t>(k)];
    s.P(k).vu = s.P(k).prochaine = s.cable.ms;
}

struct Facon {
    const char* nom;
    int suivant;        // qui prend la suite
    bool conduit;       // l'hote est au volant ; sinon il est a l'arriere, et le joueur 2 conduit
    bool plante;        // son jeu s'arrete net
    bool oubli;         // le reseau du nouvel hote a perdu les sieges
    bool dit;           // la seance dit aux autres qu'il est parti
    std::uint32_t clic; // apres un arret net : quand un ami continue, compte depuis l'arret
};

// Trois dans la voiture de l'hote (elle n'existe que chez lui : chez les autres, c'est une copie), le quatrieme a pied pres de la route.
void LHoteSEnVa(const Facon& f) {
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    SeVoir(s);
    const int pilote = f.conduit ? 0 : 1, devant = f.conduit ? 1 : 2, derriere = f.conduit ? 2 : 0;
    s.P(pilote).monde.Naitre(70, true, kVerte, {100, 112, 30}, 0.0f);
    ++s.P(pilote).debut;  // la sienne : elle reste apres la partie
    s.Poser(pilote, {98.4f, 112.4f, 30});
    s.Passe(1500);
    s.P(pilote).monde.Monter(Monde::moi, 70, ve::kVolant);
    s.Passe(2500);
    const int n = Dedans(s, pilote, ve::kVolant);
    CHECK(n);
    if (!n) return;
    const auto monter = [&](int k) {
        const Etre* la = s.P(k).monde.Lui(s.Vue(k).vehicule[n]);
        CHECK(la);
        if (!la) return;
        s.Poser(k, Porte(*la));
        s.Passe(1500);
        s.Appuyer(k);
        s.Passe(1500);
    };
    monter(devant), monter(derriere);
    s.Poser(3, {92, 118, 30});
    s.Passe(1500);
    CHECK(Dedans(s, devant, 0) == n && Dedans(s, derriere, 2) == n && s.Pareil("avant que l'hote parte") && s.Fautes("avant que l'hote parte"));
    if (Dedans(s, devant, 0) != n || Dedans(s, derriere, 2) != n) return;
    s.Blessures(false);
    s.P(pilote).roule = 12, s.P(pilote).vire = 0.2f;  // un tour de soixante metres : ils restent tous a portee
    s.Passe(4000);

    s.cable.suivant = f.suivant, s.cable.oubli = f.oubli;
    Vigie vigie(s);
    vigie.Regarder({1, 2});
    const auto dire = [&] { for (int k = 1; k < kPcs; ++k) { const typename Soiree::Chez ici(s, k); DireParti(s.P(k).partie, 0); } };
    if (f.plante) {
        s.P(0).monde.ferme = "essai";  // plus une image chez lui
        s.cable.Planter(0);
        s.Quitter(0);  // plus de jeu, plus de menu : ce PC-la ne compte plus
        s.Passe(f.clic);
        CHECK(vigie.Assis("l'arret net, avant de continuer"));
        s.cable.Succeder(f.suivant);
        if (f.dit) dire();
    } else {
        s.Quitter(0);
        if (f.dit) dire();
    }
    s.Passe(1200);
    for (int k = 1; k < kPcs; ++k) CHECK(s.P(k).partie.Dedans());
    s.Passe(7000);
    std::printf("la releve, %s : au plus lent %.1f et %.1f m/s, au plus grand pas %.2f et %.2f m\n", f.nom, vigie.lente[1], vigie.lente[2], vigie.saut[1], vigie.saut[2]);
    CHECK(vigie.Assis(f.nom));
    // Son jeu s'arrete net : personne ne sait encore qui tient la partie, les copies s'en vont comme avant. Chacun garde sa voiture et sa place ; celui qui
    // conduit et son passager continuent chacun dans la leur.
    const bool ensemble = f.conduit || !f.plante;
    if (f.conduit) {
        // Plus personne au volant : elle s'arrete, et ils sont toujours dedans, tous les deux dans la meme.
        for (int k : {1, 2}) {
            const Etre& e = s.P(k).monde.etres[s.Joueur(k).dans];
            CHECK(ve::Long(e.vit) < 0.5f && !s.P(k).monde.Assis(s.Joueur(k).dans, ve::kVolant));
        }
        CHECK(s.Vue(1).assis[1] && s.Vue(1).assis[1] == s.Vue(2).assis[2]);
    } else if (ensemble) {
        // Celui qui conduit n'a rien senti, et son passager roule toujours avec lui.
        CHECK(vigie.lente[1] > 11.0f && (f.oubli || vigie.lente[2] > 5.0f));
        s.P(1).roule = s.P(1).vire = 0;
        s.Passe(5000);
        CHECK(s.Vue(1).assis[1] && s.Vue(1).assis[1] == s.Vue(2).assis[2]);
    } else s.P(1).roule = s.P(1).vire = 0, s.Passe(5000);
    s.apres = nullptr;
    CHECK(s.Pareil(f.nom) && s.Fautes(f.nom));
    for (int k = 1; k < kPcs; ++k) {
        const int voitures = s.P(k).monde.Voitures(kVerte), montres = s.Montres(k);
        if (voitures != (ensemble ? 1 : 2) || montres != 2) {
            std::printf("  la releve, %s : chez le joueur %d, %d voitures vertes, %d amis\n", f.nom, k + 1, voitures, montres);
            for (const auto& [id, e] : s.P(k).monde.etres) {
                std::uint32_t numero = 0;
                for (std::uint32_t v = 1; v <= HNH_VEHICULES; ++v) if (s.Vue(k).vehicule[v].lo == id) numero = v;
                if (e.voiture && e.modele == kVerte) std::printf("    voiture %llu, numero %u, a nous %d, rendue %d, nee a %u, en %.0f %.0f, a bord %d\n", static_cast<unsigned long long>(id), numero, e.aNous, e.rendue, e.neeA, e.pos.x, e.pos.y,
                                                                         static_cast<int>(std::count_if(s.P(k).monde.etres.begin(), s.P(k).monde.etres.end(), [&](const auto& x) { return x.second.dans == id; })));
            }
        }
        CHECK(voitures == (ensemble ? 1 : 2) && montres == 2 && !s.Permis(k));
    }
    if (!f.plante) CHECK(s.Propre(0, "l'hote est parti"));

    // Un passager prend le volant : la voiture n'est a personne d'autre, et la partie juge toujours les sieges.
    if (f.conduit) {
        s.Appuyer(1);
        s.Passe(1500);
        s.P(1).roule = 12;
        s.Passe(3000);
        s.P(1).roule = 0;
        s.Passe(4000);
        s.P(1).vire = 0;
        CHECK(Dedans(s, 1, ve::kVolant) && s.Vue(1).assis[1] == s.Vue(2).assis[2] && s.Pareil("un passager a repris le volant") && s.Fautes("un passager a repris le volant"));
    }
    // L'ancien hote revient, a sa place d'avant : un joueur comme les autres.
    if (f.plante) Relancer(s, 0);
    else s.P(0).monde.Descendre(Monde::moi);
    s.Passe(1500);
    s.Poser(0, ve::Plus(s.Joueur(1).pos, {5, 3, 0}));  // pres des autres
    s.Passe(500);
    CHECK(s.Rejoindre(0));
    s.Passe(9000);
    CHECK(s.P(0).partie.Dedans() && !s.Permis(0) && s.Pareil("l'ancien hote est revenu") && s.Fautes("l'ancien hote est revenu"));
    for (int k = 0; k < kPcs; ++k) CHECK(s.Montres(k) == 3);
    // Et la soiree finit proprement, dans l'ordre qu'on veut : le nouvel hote en dernier.
    s.cable.suivant = -1;
    for (int k = 0; k < kPcs; ++k) if (k != f.suivant) s.Quitter(k);
    s.Quitter(f.suivant);
    s.Passe(4000);
    for (int k = 0; k < kPcs; ++k) CHECK(s.Propre(k, "la fin, apres la releve"));
    if (!s.cable.refus.empty()) for (const auto& [r, x] : s.cable.refus) std::printf("  la releve, %s : %d evenements refuses (%d)\n", f.nom, x, r);
}

void LaReleve() {
    const Facon facons[] = {
        {"il part au volant, un passager prend la suite", 1, true, false, false, true, 0},
        {"il part au volant, celui qui est a pied prend la suite", 3, true, false, false, true, 0},
        {"il part au volant, sans le mot de la seance", 2, true, false, false, false, 0},
        {"il part au volant, les sieges sont oublies", 3, true, false, true, true, 0},
        {"il part, passager de celui qui conduit", 1, false, false, false, true, 0},
        {"il part, passager, celui qui est a pied prend la suite", 3, false, false, false, true, 0},
        {"il part, passager, les sieges sont oublies", 3, false, false, true, true, 0},
        {"son jeu s'arrete au volant, un ami continue aussitot", 1, true, true, false, true, 5500},
        {"son jeu s'arrete au volant, un ami continue plus tard", 3, true, true, false, true, 20000},
        {"son jeu s'arrete, il etait passager", 1, false, true, false, true, 5500},
        {"son jeu s'arrete, passager, un ami continue plus tard", 3, false, true, false, true, 20000},
        {"son jeu s'arrete, passager, plus tard, les sieges sont oublies", 3, false, true, true, true, 20000},
    };
    const char* const seul = std::getenv("HNH_RELEVE_SEUL");  // un seul scenario, par son numero
    int k = 0;
    for (const Facon& f : facons) {
        if (seul && std::atoi(seul) != k++) continue;
        std::printf("--- %s\n", f.nom);
        LHoteSEnVa(f);
    }
}

}  // namespace quatre
