// SPDX-License-Identifier: GPL-3.0-or-later
// 1.17 : la soiree du 31 decembre au soir, a trois, dans le jeu dur (hnh_online_dur_quatre_tests.hpp), jugee par hnh_online_compare_vie_tests.hpp. Ping de 45 et
// 110 ms, 60, 45 et 25 images par seconde avec leurs a-coups mesures, la regle du vrai launcher, et ce qu'ils ont vraiment fait : rejoindre, voler une voiture,
// rouler a 100 km/h l'un derriere l'autre, se separer de 200 m, se retrouver, monter a deux puis trois, descendre en roulant, se battre, se tirer dessus, un PC
// qui se fige trois secondes, un depart et un retour, et un bateau libre, seul, loin des autres. Avec tests\Soiree1170.cpp, chacun a son menu F4 entier, la
// partie s'ouvre par l'ordre du launcher, et l'hote aide et commande ses amis dans sa fenetre. A la fin, tous dans la meme voiture qui roule, l'hote s'en va
// (graines impaires) ou son jeu s'arrete net (graines paires) ; HNH_BANC_SUITE=0 : la soiree finit avant.
#pragma once
#include "hnh_online_menu_vie_tests.hpp"
#include "hnh_online_compare_vie_tests.hpp"

#include <filesystem>
#include <fstream>
#include <iterator>

namespace partie1170 {

namespace ve = hnh_online::vehicules;
using quatre::Etre;
using quatre::kPcs;
using quatre::Monde;
using quatre::V3;
using vie::Dire;
using vie::Loin;

// La regle des coups que le launcher donne vraiment a une partie ouverte d'un clic : lue dans son source, a cote de cet essai. C'est la que la 1.16.1 perdait
// tous ses coups : l'essai, lui, se battait toujours. HNH_REGLE_COMBAT=tir_allie : une autre, pour comparer.
inline std::string RegleDuLauncher(std::string& dou) {
    if (const char* v = std::getenv("HNH_REGLE_COMBAT"); v && *v) return dou = "HNH_REGLE_COMBAT", v;
    std::string ici = __FILE__;
    for (char& c : ici) if (c == '/') c = '\\';
    const auto racine = ici.rfind("\\mods\\menu\\");
    for (const std::string& f : {(racine == std::string::npos ? std::string(".") : ici.substr(0, racine)) + "\\launcher\\src\\OnlineRapide.cs"}) {
        std::FILE* p = std::fopen(f.c_str(), "rb");
        if (!p) continue;
        std::string s;
        char b[4096];
        for (std::size_t lu; (lu = std::fread(b, 1, sizeof(b), p)) > 0;) s.append(b, lu);
        std::fclose(p);
        const auto a = s.find("{\"combat\",\"");
        if (a == std::string::npos) continue;
        const auto de = a + 11, fin = s.find('"', de);
        if (fin != std::string::npos) return dou = f, s.substr(de, fin - de);
    }
    return dou = "aucun source du launcher trouve : la regle de la 1.16.1", "cooperation";
}

// Le contrat de la 1.17 (partage\hnh_online_api.h) : le budget commun de la rue, et ce que chacun montre vraiment. En nombres bruts : ce banc se compile aussi
// avec un menu qui ne les connait pas encore, et qui ne les demande donc jamais.
struct Accord {
    std::array<std::array<std::uint16_t, 4>, kPcs> budget{};
    std::array<std::vector<std::uint16_t>, kPcs> montre{};
    std::array<int, kPcs> chez{-1, -1, -1, -1};  // le maitre a qui il l'a dit
    int budgets = 0, montres = 0;
};
inline Accord& LAccord() { static Accord a; return a; }
inline int Maitre(int k) { return static_cast<int>(foule::g_r->maitre[static_cast<std::size_t>(k)]); }
inline bool Relie(int k) { const auto& q = quatre::g_c->p[static_cast<std::size_t>(k)]; return q.ouvert && q.connu && !q.coupe; }
inline bool Parle(int k) { return Relie(k) && quatre::g_c->ms - foule::g_s->P(k).vu < 2000; }  // un jeu qui se tait depuis deux secondes ne compte plus
inline void* Fonction(const char* nom) {
    using U16 = std::uint16_t;
    const auto est = [nom](const char* n) { return !std::strcmp(nom, n); };
    if (est("hnh_online_dire_budget")) return reinterpret_cast<void*>(+[](const U16* b) {
        const int k = quatre::g_qui;
        if (!b || !Relie(k)) return;
        const std::array<U16, 4> l{b[0], b[1], b[2], b[3]};
        ++LAccord().budgets;
        quatre::g_c->Dans(quatre::g_c->Trajet(k) + 25, [k, l] { LAccord().budget[static_cast<std::size_t>(k)] = l; });
    });
    if (est("hnh_online_budget")) return reinterpret_cast<void*>(+[](U16* b) -> std::int32_t {
        const int k = quatre::g_qui;
        if (!b || !Relie(k)) return -1;
        int n = 0;
        std::array<U16, 4> l = LAccord().budget[static_cast<std::size_t>(k)];
        for (int j = 0; j < kPcs; ++j) {
            const auto& son = LAccord().budget[static_cast<std::size_t>(j)];
            if (Maitre(j) != Maitre(k) || (j != k && !Parle(j)) || son == std::array<U16, 4>{}) continue;
            ++n;
            for (std::size_t i = 0; i < 4; ++i) l[i] = std::min(l[i], son[i]);
        }
        for (std::size_t i = 0; i < 4; ++i) b[i] = l[i];
        return n < 2 ? 0 : n;
    });
    if (est("hnh_online_dire_montre")) return reinterpret_cast<void*>(+[](const U16* v, std::uint32_t n) -> std::int32_t {
        const int k = quatre::g_qui;
        if (!Relie(k)) return -1;
        if (n > HNH_MONDE_LIRE || (n && !v)) return -2;
        std::vector<U16> l(v, v + n);
        std::sort(l.begin(), l.end()), l.erase(std::unique(l.begin(), l.end()), l.end());
        ++LAccord().montres;
        quatre::g_c->Dans(quatre::g_c->Trajet(k) + 25, [k, l, chez = Maitre(k)] { LAccord().montre[static_cast<std::size_t>(k)] = l, LAccord().chez[static_cast<std::size_t>(k)] = chez; });
        return 0;
    });
    if (est("hnh_online_montre")) return reinterpret_cast<void*>(+[](std::uint32_t place, U16* v, std::uint32_t max) -> std::int32_t {
        const int k = quatre::g_qui;
        if (place >= HNH_JOUEURS || !Relie(k) || LAccord().chez[place] != k || Maitre(static_cast<int>(place)) != k) return -1;
        const auto& l = LAccord().montre[place];
        for (std::size_t i = 0; i < l.size() && i < max; ++i) v[i] = l[i];
        return static_cast<std::int32_t>(l.size());
    });
    if (est("hnh_online_journal")) return reinterpret_cast<void*>(+[](char*, std::uint32_t) -> std::uint32_t { return 0; });  // le reseau n'a rien a dire
    if (void* const f = menus::Symbole(nom, &vie::Fonction)) return f;  // ce que la page du menu demande en plus
    return vie::Fonction(nom);
}

struct Soir1170 : vie::Vraie {
    static constexpr V3 kRue{0, 0, quatre::kPlat};
    const std::uint32_t graine;
    std::uint32_t hasard;
    compare::Comparateur cmp{n, oeil, joueurs};
    struct Etape { V3 ou; float v; };
    std::array<std::deque<Etape>, kPcs> route;
    std::array<std::uint32_t, kPcs> cadreA{};
    std::array<int, kPcs> longues{}, images{};
    std::array<std::uint32_t, kPcs> fuiteA{};   // le dernier passant ne malgre des densites nulles
    std::array<float, kPcs> pointe{};           // la plus grande vitesse de chacun, depuis le debut du moment
    std::vector<std::string> pasJoue;           // les scenes qui n'ont pas eu lieu
    std::string regle, dou;
    std::vector<std::string> mesures;  // les attentes, en clair
    bool raconte;

    std::uint32_t De(std::uint32_t nb) { hasard = hasard * 1103515245u + 12345u; return (hasard >> 12) % nb; }
    float Entre(float a, float b) { return a + (b - a) * static_cast<float>(De(1000)) / 1000.0f; }

    Soir1170(std::uint32_t g, bool dire) : Vraie(3), graine(g), hasard(g * 2654435761u + 97), raconte(dire) {
        lourde = true;
        LAccord() = {};
        for (int k = 0; k < kPcs; ++k) s.P(k).partie.Brancher({[] { return true; }, [] { return true; }, Fonction});
        menus::Preparer(s, Fonction);
        s.cable.hasard = De(1u << 20) | 1;
        s.cable.trajet = {0, 22, 55, 0};  // 45 et 110 ms de ping
        regle = RegleDuLauncher(dou);
        for (int k = 0; k < joueurs; ++k) {
            Monde& m = s.P(k).monde;
            m.tirage = De(1u << 20) | 1;
            quatre::Durcir(m, g * 3 + static_cast<std::uint32_t>(k));
            m.dur->purger = [this, k] {  // fermer la route : toute la circulation d'ici part d'un coup, ses chauffeurs avec
                Monde& w = s.P(k).monde;
                std::vector<std::uint64_t> partent;
                for (const auto& [id, e] : w.etres) {
                    const auto ame = n.R(k).ames.find(id);
                    if (e.voiture && !e.aNous && ame != n.R(k).ames.end() && !ame->second.mission && !cmp.Partage(k, id) && w.Moi().dans != id) partent.push_back(id);
                }
                for (const std::uint64_t id : partent) {
                    std::vector<std::uint64_t> avec;
                    for (const auto& [qui, e] : w.etres) if (e.dans == id && !e.aNous && qui != Monde::moi) avec.push_back(qui);
                    for (const std::uint64_t q : avec) w.Effacer(q);
                    w.Effacer(id);
                }
            };
            // sa rue a lui, la ou ils se retrouvent ; celle de l'hote : 56 passants et 18 voitures, comme le 31 (« decrits=160 » avec les voitures garees)
            n.Ville(k, kRue, k ? 30 : 56, k ? 10 : 18);
            n.R(k).cible = k ? 30 : 52, n.R(k).cibleV = k ? 12 : 18;
            for (auto& [id, e] : m.etres) if (id != Monde::moi) e.pos.z = quatre::Sol(e.pos.x, e.pos.y, quatre::kPlat);
        }
        s.Poser(0, {2, -6, quatre::kPlat}), s.Poser(1, {6, -9, quatre::kPlat}), s.Poser(2, {-5, -10, quatre::kPlat});
        garderobe::Toutes().clear();
        for (int k = 0; k < joueurs; ++k) {  // chacun sa tete et sa tenue, et une garde-robe par monde
            garderobe::Garde& g = garderobe::Toutes()[&s.P(k).monde];
            g.hasard = De(1u << 20) | 1;
            g.gens[Monde::moi].l = garderobe::Tenue(k);
        }
        n.essaimer = [this](int k) { Essaim(k); };
        s.rythme = [this](int k) { return Cadence(k); };
        s.apres = [this](int k) { quatre::Ramasser(s.P(k).monde), Conduire(k), oeil.Noter(k), Surveiller(k); };
        menus::APart() = [this](int k) { Succeder(s.cable, k); };
    }
    ~Soir1170() { cmp.Delier(), menus::APart() = nullptr, menus::Debrancher(s); }
    // 60, 45 et 25 images par seconde. Le troisieme : le PC de l'invite, mesure le 31 (3691 images : la moitie a 37,6 ms, 95 % sous 49,7, 99 % sous 70, douze a plus
    // de 100). Les deux autres : la meme forme, a leur allure.
    std::uint32_t Cadence(int k) {
        const auto z = static_cast<std::size_t>(k);
        ++images[z];
        const std::uint32_t d = De(1000);
        std::uint32_t t = k == 0 ? (d < 960 ? 15 + De(4) : d < 995 ? 19 + De(14) : 40 + De(40)) : k == 1 ? (d < 950 ? 20 + De(5) : d < 990 ? 25 + De(20) : 50 + De(50)) :
                          d < 500 ? 32 + De(6) : d < 950 ? 38 + De(12) : d < 990 ? 50 + De(20) : d < 997 ? 70 + De(30) : 100 + De(60);
        if (cadreA[z]) t = std::exchange(cadreA[z], 0);  // l'essai le fige
        longues[z] += t >= 50;
        return t;
    }
    void Figer(int k, std::uint32_t duree) { cadreA[static_cast<std::size_t>(k)] = duree, cmp.fige[static_cast<std::size_t>(k)] = s.cable.ms + duree + 700; }

    // Le jeu entretient sa foule : partout, et vite. Chez un invite dont les densites sont a zero, il refait quand meme une voiture, et quelqu'un, toutes les
    // 90 ms (journal de l'invite, le 31 : 92 choses coupees, puis refaites), tant que rien ne le coupe a la source (Dur::Roulent, Garees, Gens).
    void Essaim(int k) {
        Monde& m = s.P(k).monde;
        foule::Rue& r = n.R(k);
        quatre::Dur& d = *m.dur;
        if (!r.cible || m.ms - r.essaimA < 90) return;
        r.essaimA = m.ms;
        const bool dites = r.dits && m.ms - r.densiteA < 200;
        const float gensVoulus = dites ? std::clamp(r.pietons, 0.0f, 1.0f) : 1, autosVoulues = dites ? std::clamp(r.voitures, 0.0f, 1.0f) : 1;
        const V3 moi = m.Moi().pos;
        int gens = 0, autos = 0;
        std::vector<std::uint64_t> loin;
        for (const auto& [id, e] : m.etres) {
            if (id == Monde::moi || id == 2 || e.aNous || e.dans || (id >= 500 && id < 600) || id == m.Moi().dans) continue;
            const auto ame = r.ames.find(id);
            if (ame == r.ames.end() || ame->second.mission || ame->second.animal || cmp.Partage(k, id)) continue;
            const float x = Loin(e.pos, moi);
            if (x > 170) loin.push_back(id); else (e.voiture ? autos : gens) += 1;
        }
        const auto partir = [&](std::uint64_t id) {
            std::vector<std::uint64_t> avec;
            for (const auto& [qui, e] : m.etres) if (e.dans == id) avec.push_back(qui);
            if (std::any_of(avec.begin(), avec.end(), [&](std::uint64_t q) { return m.etres[q].aNous || q == Monde::moi; })) return;
            for (const std::uint64_t q : avec) m.Effacer(q);
            m.Effacer(id);
        };
        for (std::size_t i = 0; i < loin.size() && i < 3; ++i) partir(loin[i]);  // le jeu retire ce qui est loin de lui
        const float a = Entre(0, 6.28f), ecart = Entre(35, 80);
        V3 p{moi.x + std::cos(a) * ecart, moi.y + std::sin(a) * ecart, 0};
        p.z = quatre::SolPres(p.x, p.y, moi.z);
        if (p.x < quatre::kCote + 5) return;
        if (r.suivant > 4900) r.suivant = 1000;
        while (m.etres.count(r.suivant)) ++r.suivant;
        const bool vu = foule::Vu(m, p);
        const auto manque = [&](int la, int cible, float voulu, bool coupe) { return voulu > 0.02f ? la < static_cast<float>(cible) * voulu : !coupe && la < cible; };
        // Densites nulles : une voiture toutes les 90 ms, et de temps en temps un passant (faux-jeu-population.md, regle 1).
        auto& fuite = fuiteA[static_cast<std::size_t>(k)];
        if (!vu && manque(gens, r.cible, gensVoulus, m.ms - fuite < 1700)) {
            if (gensVoulus < 0.02f) fuite = m.ms, ++d.recreees;
            n.Gens(k, r.suivant++, foule::Passant(static_cast<int>(De(5))), p, {p.x + 25, p.y, p.z}, 1);
        }
        const V3 q{p.x + 6, p.y, p.z};
        if (!manque(autos, r.cibleV, autosVoulues, !d.Roulent() && !d.Garees(q))) return;
        const bool roule = d.Roulent() && (De(2) || !d.Garees(q));
        if (foule::Vu(m, q)) return;
        while (m.etres.count(r.suivant) || m.etres.count(r.suivant + 1)) ++r.suivant;
        d.recreees += autosVoulues < 0.02f;
        n.Auto(k, r.suivant, 0xC0DE0000ull + De(9), q, a, roule ? 7.0f : 0.0f, roule ? 0.12f : 0.0f, roule ? r.suivant + 1 : 0);
        r.suivant += 2;
    }

    // ---------------------------------------------------------------- les joueurs
    // Au volant : il suit sa route, ralentit pour tourner, et freine avant le bout. 6 m/s de plus par seconde, 9 de moins ; 8 m/s2 dans un virage.
    void Conduire(int k) {
        const auto z = static_cast<std::size_t>(k);
        auto& r = route[z];
        quatre::Pc& pc = s.P(k);
        Etre& e = s.Joueur(k);
        if (menus::Gele(k) && !e.dans) { pc.marche = pc.tourne = 0; return; }  // l'hote l'a gele : il appuie, et ne bouge pas
        if (r.empty() || !e.dans || e.siege != ve::kVolant || e.mort) {
            r.clear();
            if (Pilote& p = pilotes[z]; p.va && !p.conduit) p.allure = std::min(p.allure, std::max(1.2f, 2.5f * std::hypot(p.ou.x - e.pos.x, p.ou.y - e.pos.y)));  // a pied aussi, il ralentit en arrivant
            return Piloter(k);
        }
        const float dt = static_cast<float>(std::min(s.cable.ms - std::exchange(rampeA[z], s.cable.ms), 100u)) / 1000;
        if (pc.monde.arret) return;
        V3 d = ve::Moins(r.front().ou, e.pos);
        while (r.size() > 1 && std::hypot(d.x, d.y) < 5 + pc.roule * 0.4f) r.pop_front(), d = ve::Moins(r.front().ou, e.pos);
        const float loin = std::hypot(d.x, d.y);
        float veut = r.front().v;
        for (float chemin = loin, i = 1; i < static_cast<float>(r.size()) && chemin < 120; ++i) {  // il leve le pied avant un virage plus lent
            const Etape &a = r[static_cast<std::size_t>(i) - 1], &b = r[static_cast<std::size_t>(i)];
            veut = std::min(veut, std::sqrt(b.v * b.v + 2 * 7 * std::max(0.0f, chemin - 4)));
            chemin += std::hypot(b.ou.x - a.ou.x, b.ou.y - a.ou.y);
        }
        if (r.size() == 1) veut = std::min(veut, std::sqrt(2 * 7 * std::max(0.0f, loin - 2)));
        const float ecart = std::remainder(std::atan2(-d.x, d.y) - pc.monde.etres[e.dans].cap, 6.2831853f), tour = std::min(1.1f, 8 / std::max(pc.roule, 1.0f));
        if (r.size() == 1 && (loin < 3 || (loin < 8 && std::fabs(ecart) > 1.2f))) { r.clear(), pc.vire = 0, voulue[z] = 0; return; }
        if (std::fabs(ecart) > 0.6f) veut = std::min(veut, 8.0f);
        pc.vire = std::clamp(ecart * 2.2f, -tour, tour);
        pc.roule = pc.roule < veut ? std::min(veut, pc.roule + 6 * dt) : std::max(veut, pc.roule - 9 * dt);
        pointe[z] = std::max(pointe[z], APlat_(pc.monde.etres[e.dans].vit));
    }
    static float APlat_(const V3& v) { return std::hypot(v.x, v.y); }
    void Rouler(int k, std::initializer_list<Etape> l) { route[static_cast<std::size_t>(k)].assign(l), rampeA[static_cast<std::size_t>(k)] = s.cable.ms; }
    bool Roule(int k) const { return !route[static_cast<std::size_t>(k)].empty() || s.pc[static_cast<std::size_t>(k)]->roule > 0.3f; }

    // « etape=attente » dans le vrai journal, une ligne par seconde : la copie d'un ami attend sa voiture. Le 31, chez l'hote : 423 lignes en une demi-heure.
    struct Attente { std::size_t lu = 0; std::uint32_t de = 0, a = 0, pire = 0; int lignes = 0; };
    std::array<Attente, kPcs> attentes{};
    void LireAttentes() {
        for (int k = 0; k < joueurs; ++k) {
            Attente& w = attentes[static_cast<std::size_t>(k)];
            const auto& j = s.P(k).monde.journal;
            if (w.lu > j.size()) w.lu = 0;
            for (; w.lu < j.size(); ++w.lu) {
                static const int dit = [] { const char* v1 = std::getenv("HNH_JOURNAL"); return v1 ? std::atoi(v1) : 0; }();
                if (dit == k + 1) std::printf("   %s  [PC %d] %s\n", compare::Heure(cmp.Maintenant()).c_str(), dit, j[w.lu].c_str());
                if (j[w.lu].find("hnh_siege1157 etape=attente") == std::string::npos) continue;
                if (!w.lignes++ || s.cable.ms - w.a > 1600) w.de = s.cable.ms;
                w.a = s.cable.ms, w.pire = std::max(w.pire, w.a - w.de + 1000);
            }
        }
    }
    // La verite doit etre possible, elle aussi : une vraie voiture ne saute pas une marche, et personne ne se teleporte. Une fois par moment, et c'est une erreur du banc,
    // jamais du menu. La premiere version posait les joueurs a la portiere, jusqu'a 55 m plus loin, et comptait contre le menu le temps qu'il mettait a les y suivre.
    std::array<V3, kPcs> place{};
    std::array<std::uint64_t, kPcs> dedans{};
    std::array<bool, kPcs> voyage{};  // celui-la voyage pour de vrai (une carte, une mission, l'hote qui l'amene) : une fois
    std::string saut;
    void Plausible() {
        for (int k = 0; k < joueurs; ++k) {
            const auto z = static_cast<std::size_t>(k);
            const Etre& e = s.Joueur(k);
            const float plat = std::hypot(e.pos.x - place[z].x, e.pos.y - place[z].y), haut = std::fabs(e.pos.z - place[z].z);
            const bool conduit = e.dans && e.siege == ve::kVolant && dedans[z] == e.dans && s.P(k).monde.ferme.empty();
            if (conduit && (haut > 0.05f + 0.35f * plat || plat > 6) && saut != cmp.phases.back()) {
                saut = cmp.phases.back();
                Scene(false, Dire("la vraie voiture du joueur %d fait un saut de %.2f m a plat et %.2f m en hauteur, en une image : le relief du banc est faux", k + 1, plat, haut));
            }
            if (!conduit && !e.mort && plat > (e.dans == dedans[z] ? 1.5f : 4.0f) && !e.dans && !std::exchange(voyage[z], false) && images[z] > 5 && saut != cmp.phases.back()) {
                saut = cmp.phases.back();
                Scene(false, Dire("le vrai joueur %d est emporte de %.1f m d'un coup : personne ne fait cela a pied", k + 1, plat));
            }
            place[z] = e.pos, dedans[z] = e.dans;
        }
    }
    // HNH_TRAJET=1 : ou est vraiment chaque joueur, et ou chaque PC le montre, deux fois par seconde.
    void DireTrajet() {
        std::printf("   . %s", compare::Heure(cmp.Maintenant()).c_str());
        for (int j = 0; j < joueurs; ++j) {
            const Etre& e = s.Joueur(j);
            std::printf("  | %d%s (%.0f %.0f %.1f)", j + 1, e.dans ? e.siege == ve::kVolant ? " conduit" : " assis" : "", e.pos.x, e.pos.y, e.pos.z);
            for (int k = 0; k < joueurs; ++k) if (k != j) if (const Etre* c = s.P(k).monde.Lui(s.Vue(k).pantin[j])) std::printf(" %d:%.1f%+.1f", k + 1, std::hypot(c->pos.x - e.pos.x, c->pos.y - e.pos.y), c->pos.z - e.pos.z);
        }
        std::printf("\n");
    }
    void Passe(std::uint32_t duree) {
        for (std::uint32_t t = 0; t < duree; t += 10) {
            n.Passe(10);
            Plausible();
            cmp.Verite();
            if (s.cable.ms / 100 != cmp.dernier) cmp.dernier = s.cable.ms / 100, cmp.Regarder(), LireAttentes();
            if (static const bool trajet = std::getenv("HNH_TRAJET") != nullptr; trajet && s.cable.ms % 500 < 10) DireTrajet();
        }
    }
    template <class F> bool Jusque(std::uint32_t auPlus, F&& vrai) {
        for (std::uint32_t t = 0; t < auPlus; t += 20) { if (vrai()) return true; Passe(20); }
        return vrai();
    }
    // Le banc d'abord : une scene qui n'a pas eu lieu ne mesure rien du menu. Elle est dite sous son nom, et l'essai rate.
    bool Scene(bool ok, const std::string& quoi) {
        if (!ok) pasJoue.push_back(compare::Heure(cmp.Maintenant()) + "  " + quoi);
        CHECK(ok);
        return ok;
    }
    void Moment(const char* nom) {
        cmp.Phase(nom);
        pointe = {};
        if (!raconte) return;
        std::printf("%s  %s\n", compare::Heure(cmp.Maintenant()).c_str(), nom);
        if (std::getenv("HNH_ECRANS")) for (int k = 0; k < joueurs; ++k) std::printf("      ecran du PC %d : %s\n", k + 1, oeil.Ecran(k).c_str());
    }
    void DireRegle(int k) { const quatre::Soiree::Chez ici(s, k); s.P(k).partie.Regle(regle != "cooperation"); }
    // Chacun ouvre, ou rejoint, par l'ordre que le launcher a prepare ; la regle des coups arrive par la page. Sans menu : la partie seule, d'un appel.
    void Entrer(int k) {
        if (menus::Ouverts()) {
            menus::Ordonner(k, "ferme"), menus::OrdreDuLauncher(s, k);
            const std::uint32_t t = s.cable.ms;
            CHECK(Jusque(12000, [&] { return s.P(k).partie.Dedans(); }));
            if (raconte) std::printf("      le joueur %d est dans la partie %.1f s apres l'ordre du launcher\n", k + 1, (s.cable.ms - t) / 1000.0);
            return;
        }
        CHECK(k != lHote ? s.Rejoindre(k) : s.Heberger());
        CHECK(Jusque(3000, [&] { return s.P(k).partie.Dedans(); }));
        DireRegle(k);
    }
    void Partir(int k) {
        if (!menus::Ouverts()) return s.Quitter(k);
        menus::Ordonner(k, "agir\tonline.quitter");
        Scene(Jusque(1500, [&] { return !s.P(k).partie.Active(); }), Dire("le joueur %d n'a pas quitte la partie par sa fenetre", k + 1));
    }
    // ---------------------------------------------------------------- l'hote, dans sa fenetre F4
    int lHote = 0;  // qui tient la partie
    std::uint32_t appuiA = 0;
    std::string actions;  // ce qu'il a fait, et en combien de temps
    void Pour(int qui) {  // « Pour qui »
        menus::Ordonner(lHote, "ouvre");
        Jusque(2500, [&] { return menus::Rang(lHote, menus::kNoms[qui]) >= 0; });
        const int rang = menus::Rang(lHote, menus::kNoms[qui]);
        Scene(rang >= 0, Dire("la fenetre de l'hote ne propose pas le joueur %d", qui + 1));
        menus::Ordonner(lHote, "regler\tonline.hote.qui\t" + std::to_string(std::max(0, rang)));
        Passe(300);
    }
    // Il appuie, jamais deux fois dans la meme seconde, et l'effet se lit dans le jeu de celui qui le recoit.
    template <class F> bool Commander(int k, const char* nom, const std::string& ordre, std::uint32_t auPlus, const std::string& rate, F&& fait) {
        if (const std::uint32_t d = s.cable.ms - appuiA; d < 1100) Passe(1100 - d);
        const std::uint32_t t = appuiA = s.cable.ms;
        menus::Ordonner(lHote, ordre);
        const bool bon = Jusque(auPlus, fait);
        cmp.Action(k, bon, t, rate);
        actions += (actions.empty() ? "" : ", ") + std::string(nom) + (bon ? Dire(" %.1f s", (s.cable.ms - t) / 1000.0) : std::string(" JAMAIS"));
        return bon;
    }
    static std::string Case(const char* mot, bool oui) { return "regler\tonline.hote." + std::string(mot) + (oui ? "\t1" : "\t0"); }
    bool EnBonneSante(int j) {  // chez lui, et pour les autres
        for (int k = 0; k < joueurs; ++k) if (k != j && cmp.Avec(k) && s.Vue(k).etat[j].sante != 1000) return false;
        return s.Joueur(j).sante >= s.Joueur(j).plein;
    }
    // Il y va a pied : il court, et ralentit en arrivant.
    void Courir(int k, const V3& ou) { Arreter(k), route[static_cast<std::size_t>(k)].clear(), Aller(k, ou, Loin(ou, s.Joueur(k).pos) > 5 ? 5.5f : 2.5f); }
    bool ACote(int k, const V3& ou) {
        if (s.Joueur(k).dans) Sortir(k);
        const auto loin = [&] { return std::hypot(ou.x - s.Joueur(k).pos.x, ou.y - s.Joueur(k).pos.y); };
        Courir(k, ou);
        Jusque(static_cast<std::uint32_t>(loin() * 200) + 4000, [&] { return !pilotes[static_cast<std::size_t>(k)].va; });
        Arreter(k);
        return loin() < 1;
    }
    // Il sort par sa portiere : le geste dure, et il n'est dehors qu'a la fin. D'une voiture qui roule, il saute.
    void Sortir(int k) {
        Monde& m = s.P(k).monde;
        const std::uint64_t v = m.Moi().dans;
        if (!v) return;
        if (m.Moi().siege == ve::kVolant) route[static_cast<std::size_t>(k)].clear(), Arreter(k), Jusque(5000, [&] { return !Roule(k); });
        m.Moi().sortA = m.ms + (ve::Long(m.etres[v].vit) > 1 ? 500 : 1300);
        Jusque(3000, [&] { return !m.Moi().dans; });
        CHECK(!m.Moi().dans);
    }
    // Le joueur ouvre la portiere d'une voiture libre de son monde : le jeu le fait entrer, le menu n'y est pour rien. Rend le temps qu'il attend avant d'etre assis.
    std::uint32_t Prendre(int k, std::uint64_t voiture, std::uint32_t porte = 1300) {
        Monde& m = s.P(k).monde;
        if (!m.etres.count(voiture)) return 0;
        ACote(k, quatre::Portiere(m.etres[voiture], ve::kVolant));
        Passe(100);
        const std::uint32_t t = s.cable.ms;
        for (int essai = 0; essai < 6 && s.Joueur(k).dans != voiture; ++essai) {
            Etre& e = m.Moi();
            if (!e.dans && m.etres.count(voiture) && !m.Assis(voiture, ve::kVolant)) e.approche = voiture, e.versSiege = ve::kVolant, e.entreA = m.ms + porte;
            Jusque(porte + 800, [&] { return m.Moi().dans != 0; });
        }
        return s.cable.ms - t;
    }
    std::uint64_t Garee(int k, std::uint64_t modele, const V3& ou, float cap) {
        const std::uint64_t id = Garer(k, modele, ou, cap);
        s.P(k).monde.etres[id].pos.z = quatre::Sol(ou.x, ou.y, ou.z);
        return id;
    }
    // Il appuie sur sa touche, pres de la voiture d'un ami, jusqu'a etre assis. Le temps attendu est note : le 31, jusqu'a 69 secondes.
    void MonterAvec(int k, int j) {
        Monde& m = s.P(k).monde;
        Scene(s.Joueur(j).dans && s.Joueur(j).siege == ve::kVolant && !Roule(j) && ve::Long(s.Joueur(j).vit) < 0.5f, Dire("le joueur %d n'est pas gare, au volant : le joueur %d ne peut pas monter", j + 1, k + 1));
        if (s.Joueur(k).dans) Sortir(k);
        // il va a la portiere de la voiture telle qu'il la voit chez lui ; s'il n'en voit pas, la ou elle est vraiment
        const std::uint32_t num = cmp.Numero(j);
        const Etre* v = num ? m.Lui(s.Vue(k).vehicule[num]) : nullptr;
        int place = 0;  // devant s'il est libre, sinon derriere
        for (int x = 0; x < joueurs; ++x) if (x != k && s.Joueur(x).dans && cmp.Numero(x) == num && s.Joueur(x).siege == place) ++place, x = -1;
        ACote(k, quatre::Portiere(v ? *v : s.P(j).monde.etres[s.Joueur(j).dans], place));
        const std::uint32_t t = s.cable.ms;
        // La voiture de l'ami, telle que chaque PC la connait : la vraie chez lui, sa copie ailleurs. Etre assis dans une autre ne compte pas.
        const auto laSienne = [&](int x) -> std::uint64_t { const std::uint32_t c = cmp.Numero(j); return x == j ? s.Joueur(j).dans : c ? s.Vue(x).vehicule[c].lo : 0; };
        const int coupes = m.dur->gestesCoupes;
        const auto assis = [&] { const std::uint64_t v1 = laSienne(k); return v1 && m.Moi().dans == v1 && m.Moi().siege != ve::kVolant; };
        // Regle 5 : chez un autre que lui, une fois sur deux, le geste de sa copie reste bloque contre la portiere (18:48:49).
        const int bloque = graine % 2 ? -1 : 3 - k - j;
        if (bloque >= 0 && bloque < joueurs) s.P(bloque).monde.dureePorte = 10000;
        // Il appuie une fois, et attend. Toujours dehors, et plus aucun geste en cours : il appuie encore.
        while (!assis() && s.cable.ms - t < 20000) {
            m.touches.insert('G'), Passe(260), m.touches.erase('G');
            const std::uint32_t appui = s.cable.ms;
            Jusque(6500, [&] { return assis() || (!m.Moi().approche && s.cable.ms - appui > 1700); });
        }
        // Assis, et encore assis deux secondes et demie plus tard : le 31, l'hote ressortait 1,8 s apres (18:21:17.921).
        const std::uint32_t assisA = s.cable.ms, attendu = assisA - t;
        const bool monte = assis();
        std::string dit = Dire("PC %d monte avec le joueur %d : ", k + 1, j + 1) + (monte ? Dire("assis en %.1f s", attendu / 1000.0) : Dire("toujours dehors apres %.1f s", attendu / 1000.0));
        const auto vus = [&] {
            int combien = 0;
            for (int x = 0; x < joueurs; ++x) if (x != k && cmp.Avec(x)) { const Etre* c = s.P(x).monde.Lui(s.Vue(x).pantin[k]); const std::uint64_t v1 = laSienne(x); if (!c || !v1 || c->dans != v1) return false; ++combien; }
            return combien == joueurs - 1;
        };
        std::uint32_t vuA = 0;
        bool reste = monte;
        if (monte) {
            Jusque(6000, [&] {
                if (!vuA && vus()) vuA = s.cable.ms;
                reste = reste && (assis() || s.cable.ms - assisA >= 2500);
                return !reste || (vuA && s.cable.ms - assisA >= 2500);
            });
            dit += vuA ? Dire(", vu assis par tous %.1f s plus tard", (vuA - assisA) / 1000.0) : std::string(", pas vu assis par tous");
            if (m.dur->gestesCoupes != coupes) dit += ", son geste coupe par le menu : le jeu dit qu'il arrache le conducteur";
            if (!reste) dit += Dire(", puis dehors tout seul %.1f s apres", (s.cable.ms - assisA) / 1000.0);
        }
        mesures.push_back(dit);
        CHECK(monte && reste && attendu < m.dureePorte + 2100);
        CHECK(m.dur->gestesCoupes == coupes);  // 18:21:17.873 : coupe a 2,5 s, pose, « arrache » 48 ms plus tard
        for (int x = 0; x < joueurs; ++x) s.P(x).monde.dureePorte = m.dureePorte;
    }
    // La meme voiture, dans le monde d'un autre : celle qu'il montre au meme endroit. 0 : il n'en montre pas.
    std::uint64_t Pareille(int k, std::uint64_t modele, const V3& ou, float pres) {
        std::uint64_t mieux = 0;
        for (const auto& [id, e] : s.P(k).monde.etres)
            if (e.voiture && !e.mort && e.visible && e.modele == modele && !cmp.Partage(k, id)) if (const float x = Loin(e.pos, ou); x < pres) pres = x, mieux = id;
        return mieux;
    }
    int MaitreDe(int k) const { const auto m = n.reseau.maitre[static_cast<std::size_t>(k)]; return m < static_cast<std::uint32_t>(joueurs) ? static_cast<int>(m) : k; }
    // Une voiture garee dans la rue commune : elle est au jeu de celui qui mene cette rue, et les autres en voient une copie. La premiere version la posait dans le
    // seul monde de celui qui allait la prendre : la 1.17 la retirait, avec raison, puisque personne d'autre ne l'avait.
    std::uint64_t DansLaRue(int k, std::uint64_t modele, const V3& ou, float cap) {
        const int maitre = MaitreDe(k);
        foule::Rue& r = n.R(maitre);
        while (s.P(maitre).monde.etres.count(r.suivant)) ++r.suivant;
        const V3 la{ou.x, ou.y, quatre::Sol(ou.x, ou.y, ou.z)};
        n.Auto(maitre, r.suivant, modele, la, cap, 0, 0, 0);
        return maitre == k ? r.suivant++ : (++r.suivant, 0);
    }
    // Il prend cette voiture-la, telle qu'il la voit chez lui. Rend 0 si son PC ne la lui montre jamais, ou la lui retire sous les yeux : c'est le menu, pas le banc.
    std::uint64_t Emporter(int k, std::uint64_t modele, const V3& ou, const char* laquelle) {
        const int maitre = MaitreDe(k);
        Monde& m = s.P(k).monde;
        std::uint64_t copie = 0;
        Jusque(8000, [&] { return (copie = Pareille(k, modele, ou, 4)) != 0; });
        if (!copie) return cmp.Dit(k, compare::kAbsent, 8000, Dire("%s n'apparait jamais chez lui : il ne peut pas la prendre", laquelle)), 0;
        const std::uint64_t original = maitre != k ? Pareille(maitre, modele, ou, 6) : 0;
        const std::uint32_t t = s.cable.ms;
        Prendre(k, copie, 1300);
        if (!m.etres.count(copie)) cmp.Dit(k, compare::kAbsent, s.cable.ms - t, Dire("%s disparait devant lui, la main sur la portiere", laquelle));
        if (s.Joueur(k).dans != copie) return 0;
        if (original) cmp.volees.push_back({maitre, original});
        return copie;
    }
    // Il prend a la rue une voiture qui roule : elle s'arrete devant lui, il court jusqu'a elle, telle qu'il la voit, tire son conducteur dehors et s'assoit.
    std::uint64_t Voler(int k) {
        Monde& m = s.P(k).monde;
        const int maitre = MaitreDe(k);
        Monde& la = s.P(maitre).monde;
        const auto arreter = [&](int chez, std::uint64_t id) {
            Monde& w = s.P(chez).monde;
            if (const auto a = n.R(chez).ames.find(id); a != n.R(chez).ames.end()) a->second.roule = 0;
            if (const auto e = w.etres.find(id); e != w.etres.end()) e->second.vit = {}, e->second.lacet = 0;
        };
        std::set<std::uint64_t> dejaVues;
        for (int fois = 0; fois < 5; ++fois) {
            // La plus proche de lui que mene quelqu'un, dans la rue commune, et que son PC lui montre.
            std::uint64_t mieux = 0, original = 0;
            float d = 70;
            for (const auto& [id, e] : la.etres) {
                const auto a = n.R(maitre).ames.find(id);
                if (!e.voiture || e.mort || cmp.Partage(maitre, id) || a == n.R(maitre).ames.end() || a->second.mission || !la.Assis(id, ve::kVolant) || la.Moi().dans == id || dejaVues.count(id)) continue;
                const std::uint64_t copie = maitre == k ? id : Pareille(k, e.modele, e.pos, 6);
                if (const float x = Loin(e.pos, m.Moi().pos); copie && x < d) d = x, mieux = copie, original = id;
            }
            if (!mieux) { Passe(1000); continue; }
            dejaVues.insert(original);
            arreter(maitre, original), arreter(k, mieux);
            Passe(400);
            const std::uint32_t t = s.cable.ms;
            for (int i = 0; i < 4 && m.etres.count(mieux) && Loin(m.etres[mieux].pos, s.Joueur(k).pos) > 2.2f; ++i) ACote(k, quatre::Portiere(m.etres[mieux], ve::kVolant));
            for (int essai = 0; essai < 4 && !s.Joueur(k).dans && m.etres.count(mieux); ++essai) {
                Etre& moi = m.Moi();
                moi.approche = mieux, moi.versSiege = ve::kVolant, moi.entreA = m.ms + 2600;
                // Il tire le conducteur dehors, et prend sa place dans le meme geste : le jeu le fait seul, le menu n'y est pour rien.
                Jusque(9000, [&] { return !m.Moi().approche || !m.etres.count(mieux) || static_cast<std::int32_t>(m.Moi().entreA - m.ms) <= 45; });
                if (!m.etres.count(mieux) || !m.Moi().approche) continue;
                std::vector<std::uint64_t> occupants;
                for (const auto& [id, e] : m.etres) if (e.dans == mieux) occupants.push_back(id);
                for (const std::uint64_t id : occupants) m.Descendre(id);
                Jusque(600, [&] { return m.Moi().dans || !m.Moi().approche; });
            }
            if (s.Joueur(k).dans == mieux) { if (maitre != k) cmp.volees.push_back({maitre, original}); return mieux; }
            // Elle est toujours la chez celui qui mene la rue, et plus chez lui : il courait vers elle.
            if (!m.etres.count(mieux) && la.etres.count(original)) cmp.Dit(k, compare::kAbsent, s.cable.ms - t, "une voiture de la rue disparait devant lui, alors qu'elle y est encore chez " + compare::Comparateur::Qui(maitre));
        }
        return 0;
    }
    // Un coup de poing : le bras part, et touche 250 ms plus tard, si la copie est la (partage\faux-jeu-combat.md, regle 2).
    void Poing(int k, int j) {
        const Etre* c = s.P(k).monde.Lui(s.Vue(k).pantin[j]);
        Arreter(k), Face(k, c ? c->pos : s.Joueur(j).pos), Geste(k, De(3) ? quatre::kGPoing : quatre::kGPied, 450);
        s.cable.Dans(250, [this, k, j] { cmp.Coup(k, j, 8 + static_cast<int>(De(8)), false); });
    }
    void Feu(int k, int j) {
        s.Joueur(k).arme = quatre::kPistolet;
        const Etre* c = s.P(k).monde.Lui(s.Vue(k).pantin[j]);
        Arreter(k), Face(k, c ? c->pos : s.Joueur(j).pos), Tirer(k);
        s.cable.Dans(20, [this, k, j] { cmp.Coup(k, j, 14 + static_cast<int>(De(8)), true); });
    }

    // ================================================================== la soiree
    void Jouer() {
        const float z = quatre::kPlat;
        cmp.debut = oeil.debut = s.cable.ms;
        if (raconte) std::printf("graine %u ; regle des coups : %s (%s)\n", graine, regle.c_str(), dou.c_str());
        Moment("ouverture, et deux amis entrent");
        Entrer(0), Passe(900);
        Entrer(1), Passe(700), Entrer(2), Passe(3300);

        Moment("a pied dans la rue");
        Aller(0, {-8, 6, z}, 1.5f), Aller(1, {10, 10, z}, 4), Aller(2, {-14, -4, z}, 4);
        Passe(4000);
        Aller(0, {4, -4, z}, 4), Aller(1, {2, 2, z}, 1.5f), Aller(2, {-6, 6, z}, 1.5f);
        Passe(3000);

        Moment("une voiture volee a la rue");
        const std::uint64_t volee = Voler(2);
        Scene(volee && s.Joueur(2).dans == volee, "le joueur 3 n'a trouve aucune voiture de la rue a voler");
        constexpr std::uint64_t kUne = 0xC0DE0004ull, kHote = 0xC0DE0006ull, kAutre = 0xC0DE0008ull;  // trois modeles de la rue
        if (!volee) DansLaRue(2, kAutre, {-3, -16, z}, 0), Emporter(2, kAutre, {-3, -16, z}, "une voiture garee");
        DansLaRue(1, kUne, {3, 12, z}, 0);
        const std::uint64_t hote = DansLaRue(0, kHote, {3, -4, z}, 0);
        if (!Emporter(1, kUne, {3, 12, z}, "la voiture garee dans la rue")) Prendre(1, Garee(1, quatre::kRouge, {3, 12, z}, 0));
        Prendre(0, hote);
        Scene(s.Joueur(0).dans && s.Joueur(1).dans && s.Joueur(2).dans, Dire("ils n'ont pas chacun leur voiture : %d %d %d", s.Joueur(0).dans != 0, s.Joueur(1).dans != 0, s.Joueur(2).dans != 0));
        Rouler(2, {{{-3, -34, z}, 9}, {{3, -26, z}, 6}, {{3, -18, z}, 5}});
        Jusque(9000, [&] { return !Roule(2); });

        Moment("a 100 km/h, l'un derriere l'autre");
        const float vite = 27.8f;
        Rouler(1, {{{3, 60, z}, vite}, {{3, 210, 22}, vite}, {{3, 360, z}, vite}, {{3, 520, z}, vite}, {{3, 640, z}, vite}});
        Passe(900);
        Rouler(0, {{{3, 60, z}, vite}, {{3, 210, 22}, vite}, {{3, 360, z}, vite}, {{3, 500, z}, vite}});
        Passe(900);
        Rouler(2, {{{3, 40, z}, vite}, {{3, 95, z}, vite}, {{3, 150, z}, 9}});  // celui-la leve le pied dans la cote
        Passe(8500);
        Scene(pointe[0] > 25 && pointe[1] > 25 && pointe[2] > 20, Dire("ils ne vont pas a 100 km/h : %.0f, %.0f et %.0f m/s", pointe[0], pointe[1], pointe[2]));
        Moment("deux cents metres les separent");
        Rouler(2, {{{3, 260, 22}, 10}, {{3, 300, z}, 12}});
        Passe(9000);
        Scene(Loin(s.Joueur(1).pos, s.Joueur(2).pos) > 180, Dire("%.0f m seulement les separent", Loin(s.Joueur(1).pos, s.Joueur(2).pos)));
        Moment("ils se retrouvent");
        Rouler(1, {{{-3, 660, z}, 8}, {{-3, 640, z}, 8}, {{-3, 480, z}, vite}, {{-3, 392, z}, 14}});
        Rouler(0, {{{-3, 515, z}, 7}, {{-3, 500, z}, 7}, {{-3, 400, z}, 14}});
        Rouler(2, {{{3, 360, z}, vite}, {{3, 384, z}, 12}});
        // Jusqu'a l'arret complet. La premiere version n'attendait que 16 s : le joueur 2 roulait encore, a 260 m, quand les autres devaient monter avec lui.
        Jusque(60000, [&] { return !Roule(0) && !Roule(1) && !Roule(2); });
        Passe(1500);
        Scene(!Roule(0) && !Roule(1) && !Roule(2) && Loin(s.Joueur(0).pos, s.Joueur(1).pos) < 40 && Loin(s.Joueur(2).pos, s.Joueur(1).pos) < 40,
              Dire("ils ne se sont pas gares ensemble : %.0f et %.0f m", Loin(s.Joueur(0).pos, s.Joueur(1).pos), Loin(s.Joueur(2).pos, s.Joueur(1).pos)));

        Moment("a deux, puis trois dans la voiture");
        MonterAvec(0, 1);
        MonterAvec(2, 1);
        Moment("a trois, sur le parking a etages");
        Rouler(1, {{{0, 380, z}, 8}, {{16, 392, z}, 8}, {{34, 404, z}, 10}, {{60, 404, z + 3.2f}, 10}, {{98, 403, z + 3.2f}, 8}, {{110, 410, z + 4}, 7}, {{110, 424, z + 6.4f}, 7}, {{106, 438, z + 6.4f}, 7}, {{84, 440, z + 6.4f}, 9}, {{68, 438, z + 6.4f}, 4}});
        Jusque(30000, [&] { return route[1].size() <= 1; });
        Scene(s.Joueur(1).pos.z > z + 5, Dire("le joueur 2 n'est pas monte dans le parking : hauteur %.1f", s.Joueur(1).pos.z));
        Moment("descendre en roulant");
        Scene(s.Joueur(2).dans && s.P(1).roule > 2, s.Joueur(2).dans ? "la voiture est deja arretee : personne ne descend en roulant" : "le joueur 3 n'est pas dans la voiture : personne ne descend en roulant");
        if (s.Joueur(2).dans) Sortir(2);  // la voiture roule encore, a quatre metres par seconde
        Jusque(4000, [&] { return !Roule(1); });
        if (s.Joueur(0).dans) Sortir(0);
        Passe(300);
        Sortir(1);
        Passe(1600);

        Moment("ils se battent");
        const V3 ici = s.Joueur(1).pos;
        Courir(0, {ici.x + 1.3f, ici.y, ici.z}), Courir(2, {ici.x - 1.4f, ici.y + 0.4f, ici.z});
        Jusque(9000, [&] { return !pilotes[0].va && !pilotes[2].va; });
        Scene(Loin(s.Joueur(0).pos, ici) < 2.2f && Loin(s.Joueur(2).pos, ici) < 2.2f, "ils ne sont pas a portee de poing");
        Passe(1500);
        for (int i = 0; i < 4; ++i) {
            Poing(0, 1), Passe(350), Poing(1, 0), Passe(350);
            if (i % 2) Poing(2, 1), Passe(300);
        }
        Passe(900);
        Moment("ils se tirent dessus");
        Aller(2, {ici.x + 14, ici.y + 3, ici.z}, 4), Aller(0, {ici.x + 3, ici.y - 5, ici.z}, 4);
        Passe(3300);
        for (int i = 0; i < 3; ++i) Feu(2, 0), Passe(450), Feu(1, 2), Passe(450);
        Passe(1200);

        const auto corps = [](int k) -> menus::Corps& { return menus::Le(k).corps; };
        if (menus::Ouverts()) {
            Moment("l'hote aide ses amis");
            s.Joueur(1).sante = std::min(s.Joueur(1).sante, 90);  // les coups d'avant
            Passe(400);
            Pour(1);
            Commander(1, "soigner", "agir\tonline.hote.soigner", 1500, "l'hote l'a soigne : sa vie n'est pas remontee, ou un ami ne le sait pas", [&] { return EnBonneSante(1); });
            Commander(1, "armes", "agir\tonline.hote.armes", 2500, "l'hote lui a donne des armes : il ne les a pas", [&] { return corps(1).armes.size() > 20 && corps(1).munitions > 5; });
            Commander(1, "course", Case("course", true), 1500, "l'hote lui a donne la course rapide : son menu ne la tient pas", [&] { Courir(1, {ici.x + 9, ici.y + 2, ici.z}); return corps(1).courseA && s.P(1).monde.ms - corps(1).courseA < 300; });
            Pour(2);
            if (Commander(2, "invincible", Case("invincible", true), 1500, "l'hote l'a rendu invincible : il ne l'est pas", [&] { return corps(2).invincible && !corps(2).blessable; })) cmp.intouchable[2] = true;
            cmp.Promettre(2, "l'hote l'a rendu invincible, et ce n'est plus vrai", [corps] { return corps(2).invincible && !corps(2).blessable; });
            for (int i = 0; i < 3; ++i) Feu(1, 2), Passe(450);
            Passe(1100);
        }

        Moment("l'un change de tenue");
        {
            garderobe::Habits& l = garderobe::Porte(s.P(0).monde, Monde::moi);
            garderobe::Mettre(l, garderobe::Une("shirt", 4)), garderobe::Mettre(l, garderobe::Une("jacket", 4, garderobe::kUsee)), garderobe::Mettre(l, garderobe::Une("glasses", 2));
            l.erase(std::remove_if(l.begin(), l.end(), [](const auto& p) { return p.part == garderobe::Mot("hat"); }), l.end());
        }
        Aller(0, {ici.x + 8, ici.y - 4, ici.z}, 1.5f), Aller(1, {ici.x + 9, ici.y + 2, ici.z}, 1.5f);
        Passe(9000);

        if (menus::Ouverts()) {
            Moment("l'hote commande ses amis");
            // Il est recherche : ses etoiles sont a tous. « Plus de police » pour le joueur 3 : aucune pour lui, tant que la case est cochee.
            s.P(0).monde.etoiles = 3;
            Aller(1, {ici.x + 46, ici.y + 6, ici.z}, 5.5f);  // le joueur 2 s'en va, en courant
            Pour(2);
            Commander(2, "etoiles", "agir\tonline.hote.police.3", 1500, "l'hote lui a donne trois etoiles : il n'en a pas", [&] { return s.P(2).monde.etoiles >= 3; });
            Passe(1000);
            Commander(2, "plus de police", menus::Rangee(0, "online.hote.calme") ? Case("calme", true) : "agir\tonline.hote.police", 2000, "« Plus de police » : il a encore des etoiles", [&] { return !s.P(2).monde.etoiles; });
            cmp.Promettre(2, "l'hote lui a enleve la police, et ses etoiles sont revenues", [this] { return !s.P(2).monde.etoiles; });
            Pour(1);
            cmp.Promettre(1, "l'hote lui a donne la course rapide, et ce n'est plus vrai", [this, corps] { return s.P(1).marche < 4 || s.Joueur(1).dans || corps(1).gele || s.P(1).monde.ms - corps(1).courseA < 500; });
            const V3 la = s.Joueur(1).pos;
            Commander(1, "geler", Case("geler", true), 1500, "l'hote l'a gele : il bouge encore", [&] { return corps(1).gele; });
            const V3 fige = s.Joueur(1).pos;
            Aller(1, {ici.x + 60, ici.y + 6, ici.z}, 4);
            Passe(3000);
            cmp.Action(1, Loin(s.Joueur(1).pos, fige) < 0.5f && Loin(la, fige) < 60, s.cable.ms - 3000, "l'hote l'a gele, et il est parti quand meme");
            Commander(1, "degeler", Case("geler", false), 1500, "l'hote l'a degele : il ne peut toujours pas bouger", [&] { return !corps(1).gele; });
            Arreter(1);
            corps(1).attendu = voyage[1] = true;  // l'hote l'amene : son jeu a le droit de le deplacer d'un coup, une fois
            Commander(1, "venir", "agir\tonline.hote.venir", 4000, "l'hote l'a amene pres de lui : il n'est pas venu, ou il reste fige", [&] { return Loin(s.Joueur(1).pos, s.Joueur(0).pos) < 4 && !corps(1).gele; });
            corps(1).attendu = voyage[1] = false;
            Passe(2500);
        }

        Moment("un PC se fige trois secondes");
        Aller(0, {ici.x + 12, ici.y - 2, ici.z}, 4), Aller(1, {ici.x + 4, ici.y + 4, ici.z}, 1.5f);
        Figer(2, 3000);
        Passe(5000);
        Moment("un ami part, et revient");
        Partir(1);
        Passe(3000);
        Entrer(1);
        Passe(5200);
        if (menus::Ouverts()) {
            Moment("l'hote donne une voiture, et arrete tout");
            Aller(1, {s.Joueur(1).pos.x + 14, s.Joueur(1).pos.y + 6, ici.z}, 5.5f);
            s.P(0).monde.etoiles = 0;  // la police abandonne
            Passe(1500);
            Pour(1);
            const int avant = s.P(1).monde.Voitures(quatre::kRouge);
            menus::Ordonner(0, "regler\tonline.hote.modele\t0"), Passe(200);
            Commander(1, "voiture", "agir\tonline.hote.modele", 5000, "l'hote lui a donne une voiture : elle n'est pas chez lui", [&] { return s.P(1).monde.Voitures(quatre::kRouge) > avant; });
            Passe(600);
            if (const std::uint64_t v = Pareille(1, quatre::kRouge, s.Joueur(1).pos, 25)) donnee = v, Prendre(1, v);
            Passe(2500);
            if (Scene(s.Joueur(1).dans, "le joueur 2 n'est pas monte dans la voiture que l'hote lui a donnee"))
                Commander(1, "sortir", "agir\tonline.hote.sortir", 5000, "l'hote l'a fait sortir : il est encore assis", [&] { return !s.Joueur(1).dans; });
            cmp.Delier(), cmp.intouchable[2] = false;
            for (const int k : {1, 2}) {
                Pour(k);
                Commander(k, "tout arreter", "agir\tonline.hote.arreter", 2000, "l'hote a tout arrete : il lui en reste", [&, k] { return !corps(k).invincible && corps(k).blessable && !corps(k).gele; });
            }
            const std::uint32_t t = s.cable.ms;
            Aller(1, {ici.x + 6, ici.y + 6, ici.z}, 5.5f);
            Passe(1500);
            cmp.Action(1, s.P(1).monde.ms - corps(1).courseA > 1000, t, "l'hote a tout arrete : la course rapide est restee");
            CHECK(!menus::DepuisInvite());  // un ordre de l'hote ne part que de l'hote
            menus::Ordonner(0, "ferme");
            mesures.push_back("dans la fenetre de l'hote : " + actions);
        }

        Moment("l'hote, seul, prend un bateau libre");
        const std::uint64_t bateau = Garee(0, quatre::kBateau, {quatre::kCote - 20, 5, quatre::kMer}, 1.5f), autre = Garee(1, quatre::kRouge, {ici.x + 14, ici.y + 3, ici.z}, 0);  // l'hote parti, c'est la rue du joueur 2
        s.P(0).monde.etres[bateau].pos.z = quatre::kMer;
        voyage[0] = true, s.Poser(0, {quatre::kCote - 14, 5, quatre::kMer});  // il voyage par la carte : plus de cinq cents metres
        ACote(1, quatre::Portiere(s.P(1).monde.etres[autre], ve::kVolant));
        // au meme moment, un ami prend une voiture a plus de 500 m (18:52:59 : « accord », puis « attente »)
        if (Etre& e = s.Joueur(1); !e.dans) e.approche = autre, e.versSiege = ve::kVolant, e.entreA = s.P(1).monde.ms + 1300;
        Passe(200);
        const std::uint32_t porte = Prendre(0, bateau, 900);
        const std::uint32_t t = s.cable.ms;
        const V3 depart = s.Joueur(0).pos;
        Rouler(0, {{{quatre::kCote - 80, 20, quatre::kMer}, 14}, {{quatre::kCote - 180, 60, quatre::kMer}, 14}});
        const bool parti = Jusque(20000, [&] { return Loin(s.Joueur(0).pos, depart) > 5; });
        mesures.push_back(Dire("le bateau : au volant en %.1f s, il avance de 5 m ", porte / 1000.0) + (parti ? Dire("%.1f s plus tard", (s.cable.ms - t) / 1000.0) : std::string("jamais")));
        CHECK(parti && porte < 3500 && s.cable.ms - t < 3000);
        Passe(4000);
        if (const char* v = std::getenv("HNH_BANC_SUITE"); !v || *v != '0') SansHote();
    }

    // ================================================================== la partie survit a son hote (charte, § 3, regle 8)
    // Ce que le faux reseau sait faire quand l'hote s'en va est a « releve » (hnh_online_quatre_tests.hpp : Succeder, Planter). Sans ses lignes, comme en
    // 1.16.1, la partie finit avec son hote : le banc se compile quand meme, et le comparateur compte les amis perdus.
    template <class C> static constexpr bool Suit(const C&) { return requires(C& c) { c.suivant = 1; c.Succeder(1); c.Planter(0); }; }
    template <class C> static void Suivant(C& c, int k) { if constexpr (requires { c.suivant = k; }) c.suivant = k; }
    template <class C> static void Succeder(C& c, int k) { if constexpr (requires { c.Succeder(k); }) c.Succeder(k); }
    template <class C> static void Planter(C& c) {
        if constexpr (requires { c.Planter(0); }) c.Planter(0);
        else {
            const std::uint32_t fois = c.p[0].fois + 1;
            c.p[0] = {}, c.p[0].fois = fois;
            c.Dans(4000, [&c] { for (std::size_t j = 1; j < kPcs; ++j) if (c.p[j].ouvert) c.p[j].phase = HNH_PERDU, c.p[j].raison = "L'hote ne repond plus."; });
        }
    }
    template <class P> static void DireParti(P& p, std::uint32_t place) { if constexpr (requires { p.EstParti(place); }) p.EstParti(place); }

    // Image par image : celui-la est-il reste assis a sa place, dans la meme voiture ?
    struct Veille { std::uint64_t voiture = 0; int siege = 0, dehors = 0, effacee = 0; float lente = 1e9f; };
    std::array<Veille, kPcs> veilles{};
    void Veiller(std::initializer_list<int> qui) {
        veilles = {};
        for (const int k : qui) veilles[static_cast<std::size_t>(k)] = {s.Joueur(k).dans, s.Joueur(k).siege};
    }
    void Surveiller(int k) {
        Veille& v = veilles[static_cast<std::size_t>(k)];
        if (!v.voiture) return;
        const auto la = s.P(k).monde.etres.find(v.voiture);
        if (la == s.P(k).monde.etres.end()) { ++v.effacee; return; }
        const int siege = s.Joueur(k).siege;  // le volant vide, le jeu y glisse lui-meme le passager avant (VI:MP) : il n'a pas quitte la voiture
        v.dehors += s.Joueur(k).dans != v.voiture || (siege != v.siege && !(siege == ve::kVolant && !v.siege));
        v.lente = std::min(v.lente, ve::Long(la->second.vit));
    }
    bool Assis(const char* quand) {
        bool bon = true;
        for (int k = 0; k < joueurs; ++k)
            if (const Veille& v = veilles[static_cast<std::size_t>(k)]; v.dehors || v.effacee)
                bon = false, mesures.push_back(Dire("%s : le joueur %d est dehors pendant %d images, sa voiture effacee pendant %d", quand, k + 1, v.dehors, v.effacee));
        return bon;
    }
    // En rond, sur le parking : huit metres de rayon, a six metres par seconde.
    void Tourner(int k) {
        const float h = quatre::kPlat + 6.4f;
        auto& r = route[static_cast<std::size_t>(k)];
        r.clear(), rampeA[static_cast<std::size_t>(k)] = s.cable.ms;
        for (int tour = 0; tour < 9; ++tour)
            for (const V3& ou : {V3{104, 429, h}, V3{112, 432, h}, V3{114, 438, h}, V3{110, 444, h}, V3{103, 445, h}, V3{98, 440, h}, V3{98.5f, 433, h}}) r.push_back({ou, 6});
    }
    // Ce que cette partie a laisse dans le monde de ce joueur, une fois finie : rien. La voiture que l'hote lui a donnee est a lui : son menu l'a creee, comme pour lui.
    std::uint64_t donnee = 0;
    bool Rendu(int k) {
        const Monde& m = s.P(k).monde;
        const auto sienne = m.etres.find(donnee);
        const int autos = m.ANous(true) - (k == 1 && sienne != m.etres.end() && sienne->second.aNous && !sienne->second.rendue);
        const bool bon = !s.P(k).partie.Active() && !m.ANous(false) && !autos && !m.EnCours(false) && !m.EnCours(true) && !m.epingles && !m.modeles && m.dur->Rendue();
        if (!bon)
            mesures.push_back(Dire("la partie finie, chez le joueur %d il reste : %d personnes, %d voitures, %d creations epinglees, %d modeles ; la circulation du jeu est %s", k + 1, m.ANous(false), autos, m.epingles, m.modeles,
                                   m.dur->Rendue() ? "rendue" : "encore coupee"));
        return bon;
    }
    void SansHote() {
        const bool plante = graine % 2 == 0, conduit = graine % 4 < 2;
        const int suivant = graine % 3 ? 1 : 2, autre = 3 - suivant, pilote = conduit ? 0 : 1, devant = conduit ? 1 : 0;
        const float h = quatre::kPlat + 6.4f;
        Moment("tous dans la meme voiture");
        Sortir(0), Sortir(1);
        voyage[0] = true, s.Poser(0, {93, 436, h});  // il revient par la carte
        Passe(3000);
        const std::uint64_t voiture = Garee(pilote, quatre::kVerte, {92, 430, h}, -1.57f);
        Passe(300);
        Prendre(pilote, voiture);
        if (!Scene(s.Joueur(pilote).dans == voiture, Dire("le joueur %d n'a pas pris le volant : l'hote ne peut pas partir en route", pilote + 1))) return;
        Passe(1500);
        MonterAvec(devant, pilote), MonterAvec(2, pilote);
        const std::string facon = std::string(plante ? "le jeu de l'hote s'arrete net" : "l'hote s'en va") + (conduit ? ", au volant" : ", passager");
        Moment(facon.c_str());
        Tourner(pilote), Passe(4000);
        if (!Scene(ve::Long(s.P(pilote).monde.etres[voiture].vit) > 4 && s.Joueur(1).dans && s.Joueur(2).dans, "ils ne roulent pas tous ensemble : l'hote ne peut pas partir en route")) return;

        Suivant(s.cable, suivant);
        Veiller({1, 2});
        cmp.tient = 1u << 1 | 1u << 2;
        std::uint32_t t = s.cable.ms;
        const auto dedans = [&] { return s.P(1).partie.Dedans() && s.P(2).partie.Dedans(); };
        const auto ensemble = [&] {  // chacun voit l'autre, assis dans la meme voiture que lui
            const std::uint32_t n1 = cmp.Numero(1);
            if (!n1 || cmp.Numero(2) != n1) return false;
            for (const auto& [k, j] : {std::pair{1, 2}, std::pair{2, 1}}) if (const Etre* c = s.P(k).monde.Lui(s.Vue(k).pantin[j]); !c || !vie::Oeil::SeVoit(*c) || c->dans != s.Joueur(k).dans || c->siege != s.Joueur(j).siege) return false;
            return true;
        };
        if (plante) {
            s.P(0).monde.ferme = "l'essai l'arrete net", cmp.eteint[0] = true;  // plus une image chez lui, et il ne l'a dit a personne
            Planter(s.cable);
            Passe(5500);
            CHECK(Assis("l'hote ne repond plus"));
            // Celui qui continue appuie deux fois sur « Continuer sans lui » ; sans menu, c'est la meme demande.
            if (!menus::Ouverts()) Succeder(s.cable, suivant);
            else if (Suit(s.cable)) {
                menus::Ordonner(suivant, "ouvre"), Passe(1500);
                Scene(static_cast<bool>(menus::Rangee(suivant, "online.pause.seul")), "sa fenetre ne propose pas « Continuer sans lui »");
                menus::Ordonner(suivant, "agir\tonline.pause.seul"), Passe(900), menus::Ordonner(suivant, "agir\tonline.pause.seul");
                t = s.cable.ms;
                Jusque(600, [&] { return foule::LHoteDe(s.cable) == suivant; });
                Scene(foule::LHoteDe(s.cable) == suivant, "« Continuer sans lui », appuye deux fois : rien n'est demande au reseau");
            }
        } else {
            Partir(0);
            for (const int k : {1, 2}) if (!menus::Ouverts()) { const quatre::Soiree::Chez ici(s, k); DireParti(s.P(k).partie, 0); }
        }
        route[0].clear(), Arreter(0);
        lHote = foule::LHoteDe(s.cable);
        std::uint32_t relie = 0;  // le dernier instant ou l'un des deux n'etait pas encore relie au suivant
        const auto relies = [&] { return dedans() || (relie = s.cable.ms - t, false); };
        for (const std::uint32_t a = s.cable.ms; s.cable.ms - a < 300; Passe(10)) relies();  // que la nouvelle arrive partout
        const bool suite = Jusque(3000, relies), revus = Jusque(8000, ensemble);
        mesures.push_back(facon + (!suite ? std::string(" : la partie s'arrete pour les autres") :
                                   Dire(" : la partie est au joueur %d en %.2f s", lHote + 1, relie / 1000.0) + (revus ? Dire(", les deux autres se voient ensemble dans la voiture %.1f s apres", (s.cable.ms - t) / 1000.0) : std::string(", les deux autres ne sont plus dans la meme voiture"))));
        CHECK(suite && lHote == suivant);
        CHECK(revus);
        Passe(5000);
        CHECK(dedans() && Assis(facon.c_str()));
        if (!dedans()) return Passe(10000), Finir();  // seuls, chacun de son cote, comme en 1.16.1
        if (conduit) {  // plus personne au volant : elle s'arrete, et un passager peut le prendre
            CHECK(ve::Long(s.P(1).monde.etres[s.Joueur(1).dans].vit) < 0.5f);
            veilles = {};
            Monde& m = s.P(1).monde;
            const auto auVolant = [&] { return m.Moi().dans && m.Moi().siege == ve::kVolant; };
            const bool glisse = auVolant();
            if (!glisse) m.touches.insert('G'), Passe(260), m.touches.erase('G');
            const bool volant = Jusque(5000, auVolant);
            mesures.push_back(!volant ? "le volant laisse par l'hote ne se prend pas" : glisse ? "le passager avant a glisse au volant laisse par l'hote" : "un passager a pris le volant laisse par l'hote");
            CHECK(volant);
            Passe(1200);
            if (volant) Tourner(1), Passe(4000);
        } else {
            mesures.push_back(Dire("la voiture n'est jamais allee a moins de %.1f m/s chez son conducteur, %.1f chez son passager", veilles[1].lente, veilles[2].lente));
            CHECK(veilles[1].lente > 3.5f);  // celui qui conduit n'a rien senti
        }
        veilles = {};
        if (menus::Ouverts()) {  // devenir hote n'ouvre aucun droit de plus : sa fenetre ne lui propose rien sur ses amis, et un ordre ecrit a la main ne fait rien
            Moment("le nouvel hote n'a aucun droit de plus");
            menus::Ordonner(lHote, "ouvre"), Passe(2500);
            CHECK(!menus::Rangee(lHote, "online.hote.qui") && !menus::Rangee(lHote, "online.hote.soigner"));
            const int avant = s.Joueur(autre).sante = std::min(s.Joueur(autre).sante, 90);
            menus::Ordonner(lHote, "agir\tonline.hote.soigner"), Passe(1500);
            CHECK(s.Joueur(autre).sante <= avant);
            menus::Ordonner(lHote, "ferme"), Passe(300);
        }
        for (const int k : {1, 2}) if (route[static_cast<std::size_t>(k)].size()) route[static_cast<std::size_t>(k)].clear(), Arreter(k);
        Jusque(4000, [&] { return !Roule(1) && !Roule(2); });
        if (!plante) {
            Moment("l'ancien hote revient");
            if (s.Joueur(0).dans) Sortir(0);
            const V3 la = s.Joueur(1).pos;
            voyage[0] = true, s.Poser(0, {std::clamp(la.x + 5, 64.0f, 116.0f), std::clamp(la.y + (la.y > 437 ? -4 : 4), 428.0f, 447.0f), h});
            Passe(1500);
            Entrer(0);
            Passe(15000);
            CHECK(dedans() && s.P(0).partie.Dedans() && lHote == foule::LHoteDe(s.cable));  // il est un joueur comme les autres : la partie reste a celui qui la tient
        }
        Finir();
    }
    // Chacun quitte, l'hote du moment en dernier : le monde de chacun lui est rendu.
    void Finir() {
        Moment("la soiree finit");
        cmp.tient = 0, cmp.Delier();
        Suivant(s.cable, -1);
        for (const bool dernier : {false, true})
            for (int k = 0; k < joueurs; ++k) if ((k == lHote) == dernier && !cmp.eteint[static_cast<std::size_t>(k)] && s.P(k).partie.Active()) Partir(k), Passe(600);
        Passe(5000);
        for (int k = 0; k < joueurs; ++k) if (!cmp.eteint[static_cast<std::size_t>(k)]) CHECK(Rendu(k));
    }

    bool Juger(double voulue) {
        std::printf("\n=== graine %u : trois joueurs, ping 45 et 110 ms, regle des coups « %s »\n", graine, regle.c_str());
        const char* moments = std::getenv("HNH_MOMENTS");  // combien des pires moments sont dits ; quatorze sinon
        cmp.Dire_(moments ? std::max(1, std::atoi(moments)) : 14);
        std::printf("\n");
        for (const std::string& l : mesures) std::printf("  %s\n", l.c_str());
        for (const std::string& l : pasJoue) std::printf("  LE BANC N'A PAS JOUE LA SCENE, a %s\n", l.c_str());
        bool bon = pasJoue.empty();
        for (int k = 0; k < joueurs; ++k) {
            const auto z = static_cast<std::size_t>(k);
            quatre::Ramasser(s.P(k).monde);
            const Monde& m = s.P(k).monde;
            const quatre::Dur& d = *m.dur;
            std::printf("  PC %d : %d images, %d de 50 ms et plus ; coups recus %d sur %d (%d dans le vide) ; choses refaites malgre des densites nulles %d ; poses %d (%d de plus de 5 m) ; copies arretees par la circulation %d ; sous la carte %d\n", k + 1,
                        images[z], longues[z], cmp.recus[z], cmp.donnes[z], cmp.vides[z], d.recreees, d.poses, d.grandesPoses, d.butees, static_cast<int>(d.tombees.size()));
            const garderobe::Garde& g = garderobe::Toutes()[&m];
            std::printf("         tenues : %d posees, %d refusees par le jeu\n", g.poses, g.refus);
            // Ce que la 1.16.1 ecrit elle-meme dans son journal : les memes nombres que dans la vraie partie.
            unsigned conduite = 0, pres = 0, perdue = 0, pire = 0;
            for (const std::string& l : m.journal) {
                unsigned a = 0, b = 0, c = 0, x = 0;
                if (const char* p = std::strstr(l.c_str(), "hnh_voiture1159 "); p && std::sscanf(p, "hnh_voiture1159 conduite_ms=%u pres_ms=%u perdue_ms=%u pire_dm=%u", &a, &b, &c, &x) == 4) conduite += a, pres += b, perdue += c, pire = std::max(pire, x);
            }
            if (conduite) std::printf("         son journal : conduite_ms=%u pres_ms=%u (%.0f %%) perdue_ms=%u pire_dm=%u\n", conduite, pres, 100.0 * pres / conduite, perdue, pire);
            if (attentes[z].lignes) std::printf("         son journal : la copie d'un ami attend sa place %d s en tout, %.0f s d'affilee au pire (« etape=attente »)\n", attentes[z].lignes, attentes[z].pire / 1000.0);
            const std::map<std::string, int>& fautes = d.fautes;
            if (m.maVoiture) {
                const auto miennes = std::count_if(d.poussees.begin(), d.poussees.end(), [](const auto& p) { return p.chauffeur == Monde::moi; });
                std::printf("         faute : le menu pousse %d fois la voiture que ce joueur conduit, %d fois une voiture dont il a deja rendu le conducteur au jeu\n", static_cast<int>(miennes), m.maVoiture - static_cast<int>(miennes));
                for (std::size_t i = 0, de = 0; i < d.poussees.size(); ++i) {  // d'affilee, une seule ligne
                    const auto &p = d.poussees[i], *apres = i + 1 < d.poussees.size() ? &d.poussees[i + 1] : nullptr;
                    if (apres && apres->voiture == p.voiture && apres->chauffeur == p.chauffeur && apres->quand - p.quand < 1000) continue;
                    std::printf("            de %.2f a %.2f s, %d fois : la voiture %llu, tenue par %llu\n", (d.poussees[de].quand - s.cable.decalage[z] - cmp.debut) / 1000.0, (p.quand - s.cable.decalage[z] - cmp.debut) / 1000.0, static_cast<int>(i + 1 - de), static_cast<unsigned long long>(p.voiture), static_cast<unsigned long long>(p.chauffeur));
                    de = i + 1;
                }
            }
            const auto heure = [&](std::uint32_t quand) { return compare::Heure(quand - s.cable.decalage[z] - cmp.debut); };
            for (const auto& [f, fois] : fautes) std::printf("         faute : %s%s, a %s d'abord\n", f.c_str(), fois > 1 ? Dire(" (%d fois)", fois).c_str() : "", heure(d.premiere.at(f)).c_str());
            const double note = std::max(0.0, cmp.notes[z].Note());
            CHECK(note >= voulue);
            for (int i = 0; i < compare::kDomaines; ++i)  // une bonne moyenne ne cache pas un domaine entier de rate
                if (const double x = cmp.notes[z].d[static_cast<std::size_t>(i)].Note(); x >= 0 && x < voulue - 10) {
                    std::printf("         %s : %.0f %%, il faut au moins %.0f\n", compare::kDomaine[i], x, voulue - 10);
                    bon = false;
                    CHECK(!"un domaine est trop bas");
                }
            CHECK(m.ferme.empty() || cmp.eteint[z]);
            CHECK(fautes.empty() && !m.maVoiture);  // aucune poussee, comme dans Vie1161
            bon = bon && note >= voulue && fautes.empty() && !m.maVoiture;
        }
        return bon;
    }
};

struct Branche {
    const vie::Branche b;
    Branche() { quatre::InstallerDur(), garderobe::Installer(), menus::Installer(), quatre::AvecBateau() = true; }
    ~Branche() { quatre::RetirerDur(), quatre::AvecBateau() = false; }
};
// La note a atteindre : la charte 1.17 veut « presque la meme chose ». HNH_NOTE=80 : une autre.
inline double Voulue() { const char* v = std::getenv("HNH_NOTE"); return v ? std::atof(v) : 95; }
// Les noms que le menu cherche et que ce jeu imite n'a pas, relus dans les sources du menu : une fonction neuve qui manque ici eteint le code neuf sans rien dire.
inline void DireManquantes() {
    if (quatre::Manquantes().empty()) return;
    namespace fs = std::filesystem;
    std::map<std::uint64_t, std::string> noms;
    std::error_code e;
    for (const auto& f : fs::directory_iterator(fs::path(__FILE__).parent_path().parent_path() / "samples" / "trainer", e)) {
        if (f.path().extension() != ".hpp" || f.path().filename().string().rfind("hnh_", 0)) continue;
        std::ifstream l(f.path(), std::ios::binary);
        const std::string t((std::istreambuf_iterator<char>(l)), {});
        const auto lettre = [](char c) { return c == '_' || c == 'x' || (c >= '0' && c <= '9') || (c >= 'A' && c <= 'Z'); };
        for (std::size_t i = t.find('"'); i != std::string::npos; i = t.find('"', i + 1)) {
            std::size_t j = i + 1;
            while (j < t.size() && lettre(t[j])) ++j;
            if (j < t.size() && t[j] == '"' && j - i > 6) { const std::string mot = t.substr(i + 1, j - i - 1); noms[shvi::sdk::EngineHash(mot)] = mot; }
        }
    }
    std::printf("\nfonctions que le menu cherche et que ce jeu imite n'a pas (il s'en passe donc) :");
    int autres = 0;
    for (const auto& [h, fois] : quatre::Manquantes())
        if (noms.count(h)) std::printf(" %s", noms[h].c_str()); else if (menus::kLa) ++autres; else std::printf(" 0x%016llX", static_cast<unsigned long long>(h));
    if (autres) std::printf(" ; et %d que seules les lignes du menu F4 emploient (trainer.hpp)", autres);
    std::printf("\n");
}
inline std::vector<std::string> Soirees(std::uint32_t de, std::uint32_t a, bool dire) {
    const Branche ici;
    std::vector<std::string> lignes;
    for (std::uint32_t g = de; g <= a; ++g) {
        std::string dou;
        menus::Brancher(3, RegleDuLauncher(dou));
        const auto p = std::make_unique<Soir1170>(g, dire);
        p->Jouer();
        const bool bon = p->Juger(Voulue());
        std::string l = Dire("graine %u : ", g);
        for (int k = 0; k < p->joueurs; ++k) l += Dire("PC %d %.0f %%, ", k + 1, std::max(0.0, p->cmp.notes[static_cast<std::size_t>(k)].Note()));
        lignes.push_back(l + (bon ? "bon" : "rate"));
    }
    std::printf("\nmeme monde, il faut %.0f %% :\n", Voulue());
    for (const std::string& l : lignes) std::printf("  %s\n", l.c_str());
    DireManquantes();
    return lignes;
}

}  // namespace partie1170
