// SPDX-License-Identifier: GPL-3.0-or-later
// 1.17 : « tout le monde voit-il la meme chose ? » Toutes les cent millisecondes, la verite (chez le proprietaire de chaque chose) contre ce que montre chaque PC.
// Une note simple par PC : « meme monde : 97 % », et la liste des pires moments avec leur heure. Le jeu imite est ici aussi dur que le vrai
// (hnh_online_dur_quatre_tests.hpp). Il prend CHECK, comme hnh_online_vie_tests.hpp.
#pragma once
#include "hnh_online_garderobe_vie_tests.hpp"

namespace compare {

namespace ve = hnh_online::vehicules;
using quatre::Etre;
using quatre::kPcs;
using quatre::Monde;
using quatre::Ref;
using quatre::Soiree;
using quatre::V3;
using vie::Dire;
using vie::Loin;

enum Defaut { kPlat, kHaut, kSens, kAbsent, kTrop, kDouble, kSiege, kDebout, kTenue, kCoup, kAction, kArrete, kDefauts };
constexpr const char* kNoms[kDefauts] = {"ecart plat", "ecart de hauteur", "orientation", "absent", "en trop", "en double", "mauvais siege", "debout, il est assis", "tenue incomplete", "coup pas recu", "action de l'hote perdue", "jeu arrete"};
// Ce qui compte dans la note : les amis, les voitures des joueurs, les voitures de la rue, les passants, les coups, les tenues,
// et ce que l'hote fait a un ami dans sa fenetre F4. Un domaine sans rien a comparer ne compte pas.
enum Domaine { kAmis, kAutos, kRue, kPassants, kCoups, kTenues, kActions, kDomaines };
constexpr const char* kDomaine[kDomaines] = {"amis", "voitures", "rue", "passants", "coups", "tenues", "actions"};
constexpr float kPart[kDomaines] = {35, 30, 12.5f, 12.5f, 10, 10, 10};

inline std::string Heure(std::uint32_t t) { return Dire("%u:%04.1f", t / 60000, static_cast<double>(t % 60000) / 1000.0); }

struct Pose { std::uint32_t quand = 0; V3 pos; float cap = 0, tangage = 0, roulis = 0; };
struct Mesure { float plat = 0, haut = 0, angle = 0; std::uint32_t retard = 0; };
struct Episode { int chez = 0; Defaut sorte{}; std::uint32_t de = 0, a = 0; float pire = 0; std::string dit; int phase = 0; };
struct Compte { double bons = 0, tous = 0; double Note() const { return tous > 0 ? 100 * bons / tous : -1; } };
struct Comptes {
    std::array<Compte, kDomaines> d;
    double Note() const {
        double n = 0, p = 0;
        for (int i = 0; i < kDomaines; ++i) if (d[static_cast<std::size_t>(i)].tous > 0) n += kPart[i] * d[static_cast<std::size_t>(i)].Note(), p += kPart[i];
        return p > 0 ? n / p : -1;
    }
};

struct Comparateur {
    // Le reseau a son retard (45 a 110 ms de ping, et la file de lissage) : une copie est jugee contre le chemin des quatre derniers dixiemes de seconde, pas
    // contre l'instant. La charte (§ 3) donne 0,3 s a un ecart pour se refermer : en dessous, il n'est pas compte.
    static constexpr std::uint32_t kChemin = 400, kFermer = 300, kNaitre = 1500, kPlace = 900, kArrivee = 4000, kHabiller = 5000;
    static constexpr float kPresRue = 60;

    foule::Nuit& n;
    Soiree& s;
    vie::Oeil& oeil;
    const int joueurs;
    std::uint32_t debut = 0, dernier = 0;
    std::vector<std::string> phases{"debut"};
    std::array<std::uint32_t, kPcs> ensemble{}, fige{};     // depuis quand il est dans la partie ; son PC est fige (voulu par l'essai) jusque-la
    std::array<std::uint32_t, kPcs> partiA{};                // quand il a quitte la partie ; zero : il y est, ou il n'y est jamais entre
    std::array<bool, kPcs> eteint{};                         // l'essai a arrete net ce PC-la : il ne voit plus rien, et ce n'est la faute de personne
    std::uint32_t tient = 0;                                 // ceux chez qui la partie doit survivre a son hote, un bit chacun (charte, § 3, regle 8)
    std::array<std::deque<Pose>, kPcs> corps;                // chaque joueur, chez lui
    struct Partagee { int proprio = -1; std::deque<Pose> chemin; std::uint64_t modele = 0; std::uint32_t vueA = 0; };
    std::array<Partagee, HNH_VEHICULES + 1> autos;           // chaque voiture partagee, chez celui qui la conduit, ou qui l'a conduite en dernier
    struct Tenu { std::uint32_t depuis = 0; std::ptrdiff_t episode = -1; };
    std::array<std::unordered_map<std::string, Tenu>, kPcs> tenus;
    std::vector<Episode> episodes;
    std::array<std::array<double, kDefauts>, kPcs> secondes{};
    std::array<Comptes, kPcs> notes;
    std::vector<std::array<Comptes, kPcs>> parPhase{1};
    struct Rue { std::map<std::uint64_t, std::uint32_t> manque, trop; double attendus = 0, montres = 0, absents = 0, enTrop = 0, doubles = 0, deplaces = 0; int photos = 0; };
    std::array<Rue, kPcs> rues;
    std::array<double, kPcs> retards{}, mesures{};
    std::array<float, kPcs> pireVoiture{};
    // les coups : ce que chacun aurait du perdre, et ce qu'il a perdu
    std::array<int, kPcs> attendu{}, perdu{}, sante{}, donnes{}, recus{}, vides{};
    struct Volee { int chez = -1; std::uint64_t id = 0; };  // l'original d'une voiture volee a la rue, chez le maitre de la rue : ecrit des que le voleur est au volant
    std::vector<Volee> volees;
    std::array<int, kPcs> maVoiture{};  // combien de fois le menu a pousse la voiture que ce joueur conduit lui-meme

    // Ce qui est juge : l'ecran de chaque PC. L'examen du comparateur (hnh_online_examen_vie_tests.hpp) lui donne des ecrans fabriques, parfaits ou faux.
    struct Ecran { Monde* m = nullptr; const Ref* pantin = nullptr; const Ref* vehicule = nullptr; };
    std::function<Ecran(int)> fabrique;
    Ecran De(int k) { return fabrique ? fabrique(k) : Ecran{&s.P(k).monde, s.Vue(k).pantin, s.Vue(k).vehicule}; }
    std::function<void()> avantDeRegarder;
    std::function<void(int, int, int)> livrer;               // le meme examen : un coup qui arrive, chez celui qui le recoit

    Comparateur(foule::Nuit& nuit, vie::Oeil& o, int combien) : n(nuit), s(nuit.s), oeil(o), joueurs(combien) { debut = s.cable.ms; }

    std::uint32_t Maintenant() const { return s.cable.ms - debut; }
    void Phase(std::string nom) { phases.push_back(std::move(nom)), parPhase.emplace_back(); }
    std::array<Comptes, kPcs>& Ici() { return parPhase.back(); }
    void Noter(int k, Domaine d, bool bon, double poids = 1) {
        const auto z = static_cast<std::size_t>(k), i = static_cast<std::size_t>(d);
        for (Compte* c : {&notes[z].d[i], &Ici()[z].d[i]}) c->tous += poids, c->bons += bon ? poids : 0;
    }
    static Pose De(const Etre& e, std::uint32_t quand) { return {quand, e.pos, e.cap, e.tangage, e.roulis}; }

    // ---------------------------------------------------------------- la verite, toutes les dix millisecondes
    bool Joue(int k) { return oeil.Joue(k); }
    void Verite() {
        const std::uint32_t t = s.cable.ms;
        for (int k = 0; k < joueurs; ++k) {
            const auto z = static_cast<std::size_t>(k);
            const int n1 = s.P(k).monde.maVoiture;
            if (n1 > maVoiture[z] && !maVoiture[z] && !fabrique) {
                const auto& p = s.P(k).monde.dur->poussees;
                const bool moi = !p.empty() && p.back().chauffeur == Monde::moi;
                episodes.push_back({k, kTrop, t - debut, t - debut + 1000, 60, moi ? "le menu pousse la voiture que ce joueur conduit lui-meme" : "le menu pousse une voiture de sa rue, que son vrai chauffeur conduit", static_cast<int>(phases.size()) - 1});
            }
            maVoiture[z] = n1;
        }
        const auto ranger = [t](std::deque<Pose>& l, const Pose& p) {
            if (!l.empty() && Loin(l.back().pos, p.pos) > 12) l.clear();  // il a change de lieu d'un coup : pas de chemin entre les deux
            l.push_back(p);
            while (l.size() > 2 && t - l.front().quand > kChemin) l.pop_front();
        };
        for (int j = 0; j < joueurs; ++j) {
            const auto z = static_cast<std::size_t>(j);
            const Etre& e = s.Joueur(j);
            const bool joue = Reste(j);
            if (joue && !ensemble[z]) ensemble[z] = t, partiA[z] = 0;
            if (!joue && ensemble[z] && (eteint[z] || s.P(j).monde.ferme.empty())) ensemble[z] = 0, partiA[z] = t;
            ranger(corps[z], De(e, t));
            if (e.sante < sante[z] && std::getenv("HNH_COUPS")) std::printf("   ~ %s : le joueur %d perd %d points%s\n", Heure(t - debut).c_str(), j + 1, sante[z] - e.sante, s.P(j).monde.ms - e.heurteA > 150 ? "" : ", renverse");
            if (e.sante < sante[z] && s.P(j).monde.ms - e.heurteA > 150) perdu[z] += sante[z] - e.sante;  // renverse par une voiture de sa rue : ce n'est pas un coup
            sante[z] = e.sante;
        }
        const int hote = foule::LHoteDe(s.cable);
        for (std::uint32_t num = 1; num <= HNH_VEHICULES; ++num) {
            Partagee& a = autos[num];
            for (int j = 0; j < joueurs; ++j) if (Conduit(j) == num) a.proprio = j;
            if (a.proprio >= 0 && !Reste(a.proprio)) a.proprio = Joue(hote) ? hote : -1;  // son conducteur est parti : elle est a l'hote du moment
            const Etre* v = a.proprio >= 0 ? s.P(a.proprio).monde.Lui(s.Vue(a.proprio).vehicule[num]) : nullptr;
            if (!v || v->mort) { a.chemin.clear(), a.vueA = 0; if (!v) a.proprio = -1; continue; }
            if (a.modele != v->modele) a.chemin.clear(), a.vueA = 0, a.modele = v->modele;
            if (!a.vueA) a.vueA = t;
            ranger(a.chemin, De(*v, t));
        }
    }
    // Le numero partage de la voiture que ce joueur conduit vraiment, dans son propre monde ; 0 : aucune, ou personne ne la partage encore.
    std::uint32_t Conduit(int j) {
        const Etre& e = s.Joueur(j);
        return e.dans && e.siege == ve::kVolant && Joue(j) ? Numero(j) : 0;
    }
    std::uint32_t Numero(int j) {
        const Etre& e = s.Joueur(j);
        if (!e.dans) return 0;
        const auto& v = s.Vue(j).vehicule;
        for (std::uint32_t num = 1; num <= HNH_VEHICULES; ++num) if (v[num].lo == e.dans && s.P(j).monde.Lui(v[num])) return num;
        return 0;
    }
    // Contre le chemin : le point le plus proche, et de combien il est vieux.
    static Mesure Contre(const std::deque<Pose>& l, const Etre& e, std::uint32_t t) {
        Mesure m;
        float mieux = 1e9f;
        for (const Pose& p : l) {
            const float plat = quatre::APlat(p.pos, e.pos), haut = std::fabs(p.pos.z - e.pos.z);
            if (plat + haut >= mieux - 0.01f) continue;
            mieux = plat + haut;
            m = {plat, haut, ve::EcartDeg(ve::DesAngles({p.tangage, p.roulis, p.cap}), ve::DesAngles({e.tangage, e.roulis, e.cap})), t - p.quand};
        }
        return m;
    }
    // Un defaut qui dure plus que permis compte, et devient un moment : son debut, sa duree, son pire. Vrai : il compte a cet instant.
    template <class F> bool Tenir(int k, const std::string& cle, Defaut sorte, bool mauvais, std::uint32_t permis, float valeur, F&& dit) {
        auto& t = tenus[static_cast<std::size_t>(k)];
        const auto la = t.find(cle);
        if (!mauvais) { if (la != t.end()) t.erase(la); return false; }
        Tenu& x = la != t.end() ? la->second : (t[cle] = Tenu{s.cable.ms, -1});
        if (s.cable.ms - x.depuis < permis) return false;
        if (x.episode < 0) x.episode = static_cast<std::ptrdiff_t>(episodes.size()), episodes.push_back({k, sorte, x.depuis - debut, 0, valeur - 1, {}, static_cast<int>(phases.size()) - 1});
        Episode& e = episodes[static_cast<std::size_t>(x.episode)];
        e.a = Maintenant();
        if (valeur > e.pire) e.pire = valeur, e.dit = dit();
        secondes[static_cast<std::size_t>(k)][sorte] += 0.1;
        return true;
    }
    // Un defaut que la scene a vu elle-meme, sur le moment : il compte dans les secondes de defaut et dans les moments.
    void Dit(int k, Defaut sorte, std::uint32_t duree, const std::string& quoi) {
        const std::uint32_t a = Maintenant();
        episodes.push_back({k, sorte, a > duree ? a - duree : 0, a, 50, quoi, static_cast<int>(phases.size()) - 1});
        secondes[static_cast<std::size_t>(k)][sorte] += duree / 1000.0;
    }
    // Il n'est plus la, ou trop loin pour en juger : ce qu'on lui reprochait s'arrete ici, et ne reprend pas tout seul vingt secondes plus tard.
    void Oublier(int k, const std::string& cle, std::initializer_list<const char*> quoi) { for (const char* q : quoi) tenus[static_cast<std::size_t>(k)].erase(cle + q); }
    static std::string Qui(int j) { return "le joueur " + std::to_string(j + 1); }
    static std::string Du(int j) { return "du joueur " + std::to_string(j + 1); }

    // ---------------------------------------------------------------- ce que montre chaque PC, toutes les cent millisecondes
    void Regarder() {
        if (avantDeRegarder) avantDeRegarder();
        for (int k = 0; k < joueurs; ++k) {
            const auto z = static_cast<std::size_t>(k);
            Monde& m = *De(k).m;
            if (eteint[z]) continue;
            const bool finie = tient >> k & 1u && !Joue(k) && !s.P(k).partie.Active() && m.ferme.empty();  // le menu l'a fermee : ses amis ne sont plus la
            if (Tenir(k, "seul", kAbsent, finie, kFermer, 80, [] { return std::string("la partie s'est arretee chez lui, avec son hote : il ne voit plus aucun ami"); }))
                for (const Domaine d : {kAmis, kAutos}) Noter(k, d, false);
            if (finie) continue;
            if (!m.ferme.empty()) {  // son jeu s'est arrete : il ne voit plus rien
                Tenir(k, "arrete", kArrete, true, 0, 1000, [&] { return "son jeu s'est arrete : " + m.ferme; });
                for (const Domaine d : {kAmis, kAutos, kRue, kPassants}) Noter(k, d, false);
                continue;
            }
            if (!ensemble[z] || s.cable.ms - ensemble[z] < kArrivee || static_cast<std::int32_t>(fige[z] - s.cable.ms) > 0) continue;
            for (int j = 0; j < joueurs; ++j) if (j != k && Avec(j)) Ami(k, j), Tenue(k, j);
            for (int j = 0; j < joueurs; ++j) {  // parti depuis trois secondes (dix si son jeu s'est arrete net, le temps que le reseau s'en rende compte) : plus personne n'a son visage
                const std::uint32_t depuis = partiA[static_cast<std::size_t>(j)] ? s.cable.ms - partiA[static_cast<std::size_t>(j)] : 0;
                const bool reste = j != k && depuis > (eteint[static_cast<std::size_t>(j)] ? 10000u : 3000u) && Visages(k, j) > 0;
                if (Tenir(k, "parti" + std::to_string(j), kTrop, reste, 0, 30, [&] { return Qui(j) + Dire(" est parti depuis %.0f s, et on le voit encore", depuis / 1000.0); })) Noter(k, kAmis, false);
            }
            for (std::uint32_t num = 1; num <= HNH_VEHICULES; ++num) Voiture(k, num);
            for (int j = 0; j < joueurs; ++j)  // il conduit, et personne ne le sait
                if (j != k && Avec(j)) {
                    const Etre& e = s.Joueur(j);
                    const bool seul = e.dans && e.siege == ve::kVolant && !e.mort && !Conduit(j) && Loin(e.pos, m.Moi().pos) < 300;
                    if (seul || tenus[z].count("seul" + std::to_string(j)))
                        if (Tenir(k, "seul" + std::to_string(j), kAbsent, seul, kNaitre, 30, [&] { return "la voiture que conduit " + Qui(j) + " n'est pas partagee"; })) Noter(k, kAutos, false);
                }
            LaRue(k);
        }
        for (std::size_t i = 0; i < promesses.size(); ++i) {
            const Promesse& p = promesses[i];
            const auto z = static_cast<std::size_t>(p.k);
            const std::string cle = "promesse" + std::to_string(i);
            // Parti, fige, ou tout juste revenu : ce que l'hote tient l'attend. Il compte de nouveau une fois qu'il est la.
            if (!p.tenue || !ensemble[z] || s.cable.ms - ensemble[z] < kArrivee || static_cast<std::int32_t>(fige[z] - s.cable.ms) > 0 || !s.P(p.k).monde.ferme.empty()) { tenus[z].erase(cle); continue; }
            Noter(p.k, kActions, !Tenir(p.k, cle, kAction, !p.tenue(), 1000, 40, [&] { return p.quoi; }), 0.02);
        }
        for (const Volee& v : volees) {
            if (!Avec(v.chez)) { tenus[static_cast<std::size_t>(v.chez)].erase("volee" + std::to_string(v.id)); continue; }  // il a quitte la partie : sa rue est a lui
            Monde& m = s.P(v.chez).monde;
            const auto la = m.etres.find(v.id);
            bool sienne = false;
            for (std::uint32_t num = 1; num <= HNH_VEHICULES; ++num) sienne = sienne || s.Vue(v.chez).vehicule[num].lo == v.id;
            const float loin = la != m.etres.end() ? Loin(la->second.pos, m.Moi().pos) : 0;  // a plus de deux cents metres de lui, il ne la voit pas
            Tenir(v.chez, "volee" + std::to_string(v.id), kDouble, la != m.etres.end() && la->second.visible && !sienne && loin < 200, kNaitre, 60, [&] { return Dire("la voiture volee a la rue y est encore, a %.0f m, en plus de celle que conduit son voleur", loin); });
        }
    }
    // Quand son hote s'en va ou plante, la partie doit tenir : ces joueurs-la sont juges sans interruption, meme pendant que leur PC se relie au suivant.
    bool Reste(int j) { return Joue(j) || ((tient >> j & 1u) && ensemble[static_cast<std::size_t>(j)] && !eteint[static_cast<std::size_t>(j)] && s.P(j).monde.ferme.empty()); }
    bool Avec(int j) const { const auto z = static_cast<std::size_t>(j); return ensemble[z] && s.cable.ms - ensemble[z] >= kArrivee; }

    // Ce que porte vraiment chacun, et ce que porte sa copie : le corps, la tete, les cheveux, les habits, leurs etats. A pied et a moins de 45 m, la ou on le voit.
    void Tenue(int k, int j) {
        const Ecran ici = De(k);
        const Etre& vrai = s.Joueur(j);
        const Etre* c = ici.m->Lui(ici.pantin[j]);
        const std::string cle = "tenue" + std::to_string(j);
        if (vrai.dans || vrai.mort || !c || c->dans || c->mort || !vie::Oeil::SeVoit(*c) || Loin(vrai.pos, ici.m->Moi().pos) > 45 || Loin(c->pos, ici.m->Moi().pos) > 60) { tenus[static_cast<std::size_t>(k)].erase(cle); return; }
        const garderobe::Ecart e = garderobe::Comparer(garderobe::Porte(s.P(j).monde, Monde::moi), garderobe::Porte(*ici.m, ici.pantin[j].lo));
        const bool mal = Tenir(k, cle, kTenue, e.fausses > 0, kHabiller, static_cast<float>(e.fausses), [&] { return Qui(j) + Dire(" n'a pas son apparence : %d pieces fausses", e.fausses) + (e.corps ? ", un autre corps" : "") + (e.visage ? ", une autre tete" : ""); });
        if (mal || !e.fausses) Noter(k, kTenues, !mal);  // le temps de l'habiller ne compte ni pour ni contre
    }
    int Visages(int k, int j) {  // combien de gens, chez ce joueur, ont le visage de celui-la
        int combien = 0;
        if (!fabrique) { for (const auto& [id, e] : oeil.Corps(k, j)) combien += vie::Oeil::SeVoit(*e); return combien; }
        for (const auto& [id, e] : De(k).m->etres) combien += id != Monde::moi && !e.voiture && e.modele == s.Joueur(j).modele && vie::Oeil::SeVoit(e);
        return combien;
    }
    void Ami(int k, int j) {
        const Ecran ici = De(k);
        Monde& m = *ici.m;
        const Etre& vrai = s.Joueur(j);
        const std::string cle = "ami" + std::to_string(j);
        const float loin = Loin(vrai.pos, m.Moi().pos);
        const Etre* c = m.Lui(ici.pantin[j]);
        const bool vu = c && vie::Oeil::SeVoit(*c);
        if (loin > 400) return Oublier(k, cle, {"absent", "double", "debout", "siege", "plat", "haut", "sens"});  // personne n'y voit rien
        const std::uint32_t num = Numero(j);
        const Ref saVoiture = num ? ici.vehicule[num] : Ref{};
        const bool auLoin = vrai.dans && loin > 75 && m.Lui(saVoiture);  // a cette distance le jeu simplifie les gens : sa voiture suffit
        bool mal = Tenir(k, cle + "absent", kAbsent, !vu && !auLoin, kNaitre, 40, [&] { return "on ne voit pas " + Qui(j) + Dire(", a %.0f m", loin); });
        const int visages = Visages(k, j);
        mal = Tenir(k, cle + "double", kDouble, visages > 1, kFermer, static_cast<float>(20 * visages), [&] { return "on voit " + Qui(j) + Dire(" %d fois", visages); }) || mal;
        if (vu) {
            const bool debout = vrai.dans && !vrai.mort && !c->dans, assis = !vrai.dans && !vrai.mort && c->dans;
            const bool siege = vrai.dans && !vrai.mort && c->dans && (c->dans != saVoiture.lo || c->siege != vrai.siege);
            mal = Tenir(k, cle + "debout", kDebout, debout, kPlace, 30, [&] { return Qui(j) + " est assis, on le voit debout" + Dire(", a %.0f m", loin); }) || mal;
            mal = Tenir(k, cle + "siege", kSiege, siege || assis, kPlace, 25, [&] { return assis ? Qui(j) + " est a pied, on le voit assis" : Qui(j) + " n'est pas sur le bon siege, ou pas dans la bonne voiture"; }) || mal;
            // Un passager est la ou est la voiture chez celui qui la conduit.
            const auto& chemin = vrai.dans && vrai.siege != ve::kVolant && num && !autos[num].chemin.empty() ? autos[num].chemin : corps[static_cast<std::size_t>(j)];
            if (!chemin.empty() && !vrai.mort) mal = Ecarts(k, cle, *c, chemin, vrai.dans ? 2.5f : 1.2f, vrai.dans ? 15.0f : 60.0f, Qui(j)) || mal;
        } else Oublier(k, cle, {"debout", "siege", "plat", "haut", "sens"});
        Noter(k, kAmis, !mal);
    }
    bool Ecarts(int k, const std::string& cle, const Etre& c, const std::deque<Pose>& chemin, float plat, float angle, const std::string& qui) {
        const Mesure e = Contre(chemin, c, s.cable.ms);
        const auto z = static_cast<std::size_t>(k);
        if (e.plat < 2.5f) retards[z] += e.retard, ++mesures[z];  // plus loin, le retard ne veut plus rien dire
        bool mal = Tenir(k, cle + "plat", kPlat, e.plat > plat, kFermer, e.plat, [&] { return qui + Dire(" est a %.0f m de sa place", e.plat); });
        mal = Tenir(k, cle + "haut", kHaut, e.haut > 0.6f, kFermer, 3 * e.haut, [&] { return qui + Dire(" est %.1f m trop haut ou trop bas", e.haut); }) || mal;
        // De loin, ou trop loin de sa place, on ne juge plus son sens.
        return Tenir(k, cle + "sens", kSens, e.plat < 10 && e.angle > angle, kFermer, e.angle / 10, [&] { return qui + Dire(" est tourne de %.0f degres", e.angle); }) || mal;
    }
    void Voiture(int k, std::uint32_t num) {
        const Partagee& a = autos[num];
        const std::string cle = "auto" + std::to_string(num);
        const Ecran ici = De(k);
        Monde& m = *ici.m;
        if (a.proprio < 0 || a.proprio == k || a.chemin.empty() || !Avec(a.proprio)) return;
        const float loin = Loin(a.chemin.back().pos, m.Moi().pos);
        const Etre* c = m.Lui(ici.vehicule[num]);
        if (loin > 400 || (loin > 295 && !c)) return Oublier(k, cle, {"absent", "double", "plat", "haut", "sens"});
        const std::string qui = "la voiture " + Du(a.proprio);
        const bool vu = c && c->visible && c->alpha > 0;
        bool mal = Tenir(k, cle + "absent", kAbsent, !vu, s.cable.ms - a.vueA < 3000 ? 3000 : kNaitre, 40, [&] { return "on ne voit pas " + qui + Dire(", a %.0f m", loin); });
        if (vu) {
            mal = Ecarts(k, cle, *c, a.chemin, 2.5f, 15, qui) || mal;
            pireVoiture[static_cast<std::size_t>(k)] = std::max(pireVoiture[static_cast<std::size_t>(k)], Contre(a.chemin, *c, s.cable.ms).plat);
            int jumelles = 0;
            for (const auto& [id, e] : m.etres)
                jumelles += e.voiture && id != ici.vehicule[num].lo && id != m.Moi().dans && e.modele == a.modele && id >= vie::kNotres && e.visible && !e.mort && Loin(e.pos, c->pos) < 5 && !Partage(k, id);
            mal = Tenir(k, cle + "double", kDouble, jumelles > 0, kFermer, 30, [&] { return "on voit deux fois " + qui; }) || mal;
        } else Oublier(k, cle, {"double", "plat", "haut", "sens"});
        Noter(k, kAutos, !mal);
    }
    bool Partage(int k, std::uint64_t id) {
        const Ecran c = De(k);
        const auto lui = [id](const Ref& r) { return r.lo == id; };
        return std::any_of(c.vehicule, c.vehicule + HNH_VEHICULES + 1, lui) || std::any_of(c.pantin, c.pantin + HNH_JOUEURS, lui);
    }

    // ---------------------------------------------------------------- la rue : les memes gens et les memes voitures, au meme endroit
    struct Chose { std::uint64_t id = 0, modele = 0; bool voiture = false; V3 pos, vit; bool pris = false; };
    std::vector<Chose> Choses(int k, const V3& ou, float rayon) {
        std::vector<Chose> l;
        const auto& ames = n.R(k).ames;
        Monde& m = *De(k).m;
        for (const auto& [id, e] : m.etres) {
            if (id == Monde::moi || id == 2 || e.dans || e.mort || !vie::Oeil::SeVoit(e) || Loin(e.pos, ou) > rayon || id == m.Moi().dans) continue;
            if (!e.voiture && std::find(std::begin(quatre::kModeles), std::end(quatre::kModeles), e.modele) != std::end(quatre::kModeles)) continue;
            if (const auto a = ames.find(id); a != ames.end() && (a->second.mission || a->second.animal)) continue;
            if (foule::Bete(e.modele) || (id >= 500 && id < 600) || Partage(k, id)) continue;  // 500 a 600 : les voitures garees par l'essai pour un joueur
            l.push_back({id, e.modele, e.voiture, e.pos, e.vit});
        }
        return l;
    }
    void LaRue(int k) {
        const auto z = static_cast<std::size_t>(k);
        const int maitre = static_cast<int>(n.reseau.maitre[z]);
        Rue& r = rues[z];
        if (maitre == k || maitre >= joueurs || !Avec(maitre) || Loin(s.Joueur(maitre).pos, s.Joueur(k).pos) > 100 || !s.P(maitre).monde.ferme.empty()) { r.manque.clear(), r.trop.clear(); return; }
        const V3 ici = s.Joueur(k).pos;
        const std::uint32_t t = s.cable.ms;
        const auto fabriques = std::exchange(fabrique, nullptr);  // la verite se lit toujours chez le maitre lui-meme
        auto vrais = Choses(maitre, ici, kPresRue);
        fabrique = fabriques;
        auto montres = Choses(k, ici, kPresRue + 8);
        std::map<std::uint64_t, std::uint32_t> manque, trop;
        const auto ecart = [](const Chose& a, const Chose& b) {  // le retard du reseau : le long de sa route, jusqu'a trois dixiemes
            float d = Loin(a.pos, b.pos);
            for (const float r1 : {0.1f, 0.2f, 0.3f}) d = std::min(d, Loin(ve::Moins(a.pos, ve::Fois(a.vit, r1)), b.pos));
            return d;
        };
        int bonsG = 0, bonsV = 0, tousG = 0, tousV = 0, absents = 0, enTrop = 0, doubles = 0, deplaces = 0;
        for (Chose& v : vrais) {
            Chose* mieux = nullptr;
            float d = v.voiture ? 9.0f : 6.0f;
            for (Chose& c : montres) if (!c.pris && c.voiture == v.voiture && c.modele == v.modele) if (const float x = ecart(v, c); x < d) d = x, mieux = &c;
            (v.voiture ? tousV : tousG) += 1;
            if (mieux) {
                mieux->pris = true;
                const bool bon = d < (v.voiture ? 3.5f : 2.0f);
                deplaces += !bon, (v.voiture ? bonsV : bonsG) += bon;
                continue;
            }
            const auto a = r.manque.find(v.id);
            const std::uint32_t depuis = manque[v.id] = a == r.manque.end() ? t : a->second;
            if (t - depuis >= kNaitre) ++absents; else (v.voiture ? bonsV : bonsG) += 1;
        }
        for (const Chose& c : montres) {
            if (c.pris || Loin(c.pos, ici) > kPresRue) continue;
            const auto a = r.trop.find(c.id);
            const std::uint32_t depuis = trop[c.id] = a == r.trop.end() ? t : a->second;
            if (t - depuis < kNaitre / 3) continue;  // une creation qui dure une image se voit a peine ; une demi-seconde, si
            ++enTrop, (c.voiture ? tousV : tousG) += 1;
            for (const Chose& v : vrais) if (v.voiture == c.voiture && v.modele == c.modele && Loin(v.pos, c.pos) < 4) { ++doubles; break; }
        }
        r.manque.swap(manque), r.trop.swap(trop);
        r.attendus += static_cast<double>(vrais.size()), r.montres += static_cast<double>(montres.size()), r.absents += absents, r.enTrop += enTrop, r.doubles += doubles, r.deplaces += deplaces, ++r.photos;
        for (const Domaine d : {kRue, kPassants}) {
            const int bons = d == kRue ? bonsV : bonsG, tous = d == kRue ? tousV : tousG;
            if (!tous) continue;
            for (Compte* c : {&notes[z].d[static_cast<std::size_t>(d)], &Ici()[z].d[static_cast<std::size_t>(d)]}) c->tous += 1, c->bons += static_cast<double>(bons) / tous;
        }
        const int faux = absents + enTrop + deplaces, tous = tousG + tousV;
        Tenir(k, "rue", kTrop, tous > 6 && faux * 4 > tous, 1000, static_cast<float>(faux) / static_cast<float>(std::max(1, tous)) * 20, [&] {
            return Dire("la rue n'est pas la meme : %d choses chez ", static_cast<int>(vrais.size())) + Qui(maitre) + Dire(", ici %d manquent, %d en trop, %d deplacees", absents, enTrop, deplaces);
        });
    }

    // ---------------------------------------------------------------- les actions de l'hote sur un ami
    // Ce qu'il a demande est fait chez lui, a temps, ou pas. Et ce qui dure est juge dix fois par seconde, tant qu'il ne l'eteint pas.
    struct Promesse { int k = 0; std::string quoi; std::function<bool()> tenue; };
    std::vector<Promesse> promesses;
    std::array<bool, kPcs> intouchable{};  // l'hote l'a rendu invincible : un coup ne lui prend rien
    void Action(int k, bool bon, std::uint32_t depuis, const std::string& quoi) {
        Noter(k, kActions, bon);
        if (!bon) Dit(k, kAction, s.cable.ms - depuis, quoi);
    }
    std::size_t Promettre(int k, std::string quoi, std::function<bool()> tenue) { return promesses.push_back({k, std::move(quoi), std::move(tenue)}), promesses.size() - 1; }
    void Delier() { for (Promesse& p : promesses) p.tenue = nullptr; }

    // ---------------------------------------------------------------- les coups
    // Le joueur `k` touche `j` : la copie perd de la vie dans le monde de k, comme dans le vrai jeu. Dans la seconde, j doit l'avoir perdue chez lui.
    bool Coup(int k, int j, int force, bool tir) {
        const auto z = static_cast<std::size_t>(j);
        Monde& m = s.P(k).monde;
        const std::uint32_t quand = s.cable.ms;
        Etre* c = m.Lui(s.Vue(k).pantin[j]);
        if (intouchable[z]) {
            if (c && !c->mort && !livrer) c->sante = std::max(1, c->sante - force), c->par = Monde::moi;  // `livrer` : l'examen, ou les vrais menus ne comptent pas
            s.cable.Dans(1000, [this, k, j, z, avant = perdu[z], quand] { Action(j, perdu[z] == avant, quand, Qui(j) + " est invincible, et " + Qui(k) + Dire(" lui a pris %d points", perdu[z] - avant)); });
            return true;
        }
        ++donnes[z];
        const bool touche = c && !c->mort && Loin(c->pos, m.Moi().pos) < (tir ? 60.0f : 3.5f);
        attendu[z] = std::max(attendu[z], perdu[z]) + force;  // ce qu'il a perdu avant, d'une autre facon, ne paie pas ce coup-la
        if (livrer) livrer(k, j, force);
        else if (touche) {
            c->sante = std::max(0, c->sante - force), c->par = Monde::moi;
            if (!c->sante) c->mort = true;
        } else ++vides[z];
        const int but = attendu[z] - force / 2;
        s.cable.Dans(1000, [this, k, j, z, but, quand, touche, tir] {
            const bool bon = perdu[z] >= but;
            recus[z] += bon;
            Noter(j, kCoups, bon);
            if (!bon) {
                attendu[z] = std::min(attendu[z], std::max(perdu[z], but));
                secondes[z][kCoup] += 1;
                episodes.push_back({j, kCoup, quand - debut, quand - debut + 1000, 15, Qui(k) + (tir ? " a tire sur " : " a frappe ") + Qui(j) + (touche ? " : rien n'est arrive chez lui" : " : sa copie n'etait pas la, le coup part dans le vide"), static_cast<int>(phases.size()) - 1});
            }
        });
        return touche;
    }

    // ---------------------------------------------------------------- ce qui se lit a la fin
    void Dire_(int moments = 14) {
        std::printf("\n%-28s", "note par moment");
        for (int k = 0; k < joueurs; ++k) std::printf("  PC %d", k + 1);
        std::printf("\n");
        for (std::size_t p = 0; p < phases.size(); ++p) {
            if (std::all_of(parPhase[p].begin(), parPhase[p].end(), [](const Comptes& c) { return c.Note() < 0; })) continue;
            std::printf("  %-26s", phases[p].c_str());
            for (int k = 0; k < joueurs; ++k) if (const double x = parPhase[p][static_cast<std::size_t>(k)].Note(); x < 0) std::printf("     -"); else std::printf(" %4.0f%%", x);
            std::printf("\n");
        }
        std::printf("\n%-28s", "secondes de defaut");
        for (int k = 0; k < joueurs; ++k) std::printf("  PC %d", k + 1);
        std::printf("\n");
        for (int d = 0; d < kDefauts; ++d) {
            double tous = 0;
            for (int k = 0; k < joueurs; ++k) tous += secondes[static_cast<std::size_t>(k)][static_cast<std::size_t>(d)];
            if (tous < 0.05) continue;
            std::printf("  %-26s", kNoms[d]);
            for (int k = 0; k < joueurs; ++k) std::printf(" %5.1f", secondes[static_cast<std::size_t>(k)][static_cast<std::size_t>(d)]);
            std::printf("\n");
        }
        for (int k = 0; k < joueurs; ++k) if (const Rue& r = rues[static_cast<std::size_t>(k)]; r.photos)
            std::printf("  la rue du PC %d, en moyenne : %.0f choses chez le maitre ; ici %.0f manquent, %.0f en trop (dont %.1f en double), %.1f deplacees\n", k + 1, r.attendus / r.photos, r.absents / r.photos, r.enTrop / r.photos, r.doubles / r.photos, r.deplaces / r.photos);
        auto tries = episodes;
        const auto grave = [](const Episode& e) { return static_cast<double>(e.a - e.de + 300) * std::min(100.0f, std::max(5.0f, e.pire)); };
        std::sort(tries.begin(), tries.end(), [&](const Episode& a, const Episode& b) { return grave(a) > grave(b); });
        if (tries.size() > static_cast<std::size_t>(moments)) tries.resize(static_cast<std::size_t>(moments));
        std::sort(tries.begin(), tries.end(), [](const Episode& a, const Episode& b) { return a.de < b.de; });
        std::printf("\nles pires moments (%d en tout)\n", static_cast<int>(episodes.size()));
        for (const Episode& e : tries) std::printf("  %s  %5.1f s  chez PC %d : %s   [%s]\n", Heure(e.de).c_str(), static_cast<double>(e.a - e.de) / 1000, e.chez + 1, e.dit.c_str(), phases[static_cast<std::size_t>(e.phase)].c_str());
        std::printf("\n");
        for (int k = 0; k < joueurs; ++k) {
            const Comptes& c = notes[static_cast<std::size_t>(k)];
            std::printf("PC %d  meme monde : %3.0f %%  (", k + 1, std::max(0.0, c.Note()));
            bool premier = true;
            for (int d = 0; d < kDomaines; ++d) if (const double x = c.d[static_cast<std::size_t>(d)].Note(); x >= 0) std::printf("%s%s %.0f", std::exchange(premier, false) ? "" : ", ", kDomaine[d], x);
            std::printf(") ; pire voiture %.0f m ; retard moyen %.0f ms\n", pireVoiture[static_cast<std::size_t>(k)], mesures[static_cast<std::size_t>(k)] > 0 ? retards[static_cast<std::size_t>(k)] / mesures[static_cast<std::size_t>(k)] : 0);
        }
    }
};

}  // namespace compare
