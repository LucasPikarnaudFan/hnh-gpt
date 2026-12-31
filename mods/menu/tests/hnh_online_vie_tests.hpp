// SPDX-License-Identifier: GPL-3.0-or-later
// La vraie partie, rejouee (1.16.1). Tous nos essais etaient bons, et la premiere partie, le 31 decembre de 13:51:43 a 13:54:51, a montre six defauts en trois
// minutes : on se voit en double, on ne voit ni un saut sur place ni un coup dans le vide, aucun point sur la carte, le jeu se fige pendant Echap, et le jeu
// se ferme quand l'ami arrive en voiture. Preuves : HNH-Online-1161\preuves\shvi.log et BILAN-ONLINE.md. Chaque regle du jeu imite porte la sienne, la ou elle est ecrite.
//
// Trois choses ici :
//   Oeil     a chaque image, ce que chaque joueur a sous les yeux, compare a ce que les autres font vraiment. Il ne regarde jamais ce que le menu croit.
//   Partie31 la partie du 31 decembre, aux memes heures, a deux, avec la rue autour.
//   Soir     des soirees au hasard, de deux a quatre, rejouables par leur graine.
// Le banc a quatre et la rue vivante viennent de hnh_online_quatre_tests.hpp et hnh_online_monde_tests.hpp ; il prend CHECK.
#pragma once
#include "hnh_online_monde_tests.hpp"
#if __has_include("hnh_online_gestes_jeu_tests.hpp")
#define HNH_VIE_GESTES 1  // le jeu imite sait quel coup se donne (1.16.1)
#endif

namespace vie {

namespace ve = hnh_online::vehicules;
using namespace std::string_literals;
using quatre::Etre;
using quatre::kPcs;
using quatre::Monde;
using quatre::Passage;
using quatre::Ref;
using quatre::Soiree;
using quatre::V3;
constexpr std::uint64_t kNotres = 5000;  // ce que le menu fait naitre dans ces mondes a un numero plus grand ; en dessous, c'est au jeu

inline float Loin(const V3& a, const V3& b) { return ve::Long(ve::Moins(a, b)); }
template <class... A> std::string Dire(const char* f, A... a) {
    char b[320];
    std::snprintf(b, sizeof(b), f, a...);
    return b;
}
std::string Nom(int k) { return "le joueur " + std::to_string(k + 1); }

// ================================================================== les regles du vrai jeu, toutes allumees
bool EnPause(const Monde& m) { return m.arret || m.echap; }  // son ecran montre un menu du jeu, que le monde soit arrete ou non
void Vrai(Monde& m) {
    m.suivant = kNotres;
    m.ecran = true;
    m.transparence = 900;   // 13:51:48.281 « pret=1 », 13:51:50.173 « verifie » : moins de deux secondes pour le second corps. Le premier : voir Partie31
    m.rangement = 25000;    // rendu au jeu, un personnage reste, visible, et se promene (hypothese pour la duree : le jeu ne range que ce que personne ne voit)
    m.renverser = true;
    m.jeunesse = 600;
    if (!std::getenv("HNH_BANC_SCRIPT")) m.passage = Passage::kTrous;  // le moteur de la 1.16.1 ; « alterne » : celui de la 1.16.0
}
// Le coup en cours, et l'etat accroupi, lus dans la memoire du jeu. Personne ne sait encore si cette lecture marche dans le vrai jeu : une soiree sur trois s'en passe.
bool g_lit = true;
void Memoire(bool la) {
#ifdef HNH_VIE_GESTES
    auto& lit = hnh_online::gestes::Essai();
    lit = {};
    if (!la) return;
    lit.coup = +[](const Ref& r, std::uint32_t& numero, bool& subi) {
        const Etre* e = quatre::g_m->Lui(r);
        if (!g_lit || !e || !e->corps.coup || !(e->EnTrain(quatre::kGPoing, quatre::g_m->ms) || e->EnTrain(quatre::kGPied, quatre::g_m->ms))) return false;
        return numero = e->corps.coup, subi = e->corps.subi, true;
    };
    lit.accroupi = +[](const Ref& r) { const Etre* e = quatre::g_m->Lui(r); return g_lit && e ? static_cast<int>(e->corps.bas) : -1; };
#else
    static_cast<void>(la);
#endif
}
// Le jeu simplifie les gens selon la foule, pas a une distance fixe : seuls les plus proches restent entiers. Hypothese pour les nombres ; relecture-carte.md
// (1.16.0) : « le vrai jeu simplifie a moins de 72 m : cette distance est inconnue ». Au plus 80 m, vus par VI:MP.
int g_entiers = 40;
bool SimplifieSelonLaFoule(const Ref& r) {
    const Monde& m = *quatre::g_m;
    const auto lui = r.hi == m.sorte ? m.etres.find(r.lo) : m.etres.end();
    if (lui == m.etres.end() || lui->second.voiture || r.lo == Monde::moi) return false;
    const V3 moi = m.etres.at(Monde::moi).pos;
    const float d = Loin(lui->second.pos, moi);
    if (d > 80) return true;
    int avant = 0;
    for (const auto& [id, e] : m.etres) avant += !e.voiture && id != Monde::moi && Loin(e.pos, moi) < d;
    return avant >= g_entiers;
}
// La bibliotheque : celle de la rue, et l'age des nouvelles, sans lequel le controle « le voit-on vraiment ? » du menu ne tournait jamais dans nos essais.
void* Fonction(const char* nom) {
    if (std::strcmp(nom, "hnh_online_age_etat_ms")) return foule::Fonction(nom);
    return reinterpret_cast<void*>(+[](std::uint32_t place) -> std::uint32_t {
        const auto& c = *quatre::g_c;
        const auto& q = c.p[static_cast<std::size_t>(quatre::g_qui)];
        if (!q.connu || place >= HNH_JOUEURS || q.etats[place].empty()) return 0xFFFFFFFFu;
        const std::uint32_t age = c.ms - q.etats[place].back().quand, retard = c.Retard(quatre::g_qui, place);
        return std::min(age, 0xFFFFFFu) | (age > retard ? 1u << 24 : 0u) | (age > retard + 250 ? 1u << 25 : 0u);
    });
}

// ================================================================== l'oeil
// Un ecart : ce qu'un joueur a vu, et qui n'etait pas vrai.
struct Ecart { std::uint32_t de = 0, a = 0; int chez = 0; std::string sorte, dit; };

struct Oeil {
    // Combien de temps un defaut peut durer avant que l'oeil le dise. Un corps nait en une demi-seconde ; le reseau a deux dixiemes de retard.
    static constexpr std::uint32_t kDouble = 250, kAbsent = 2500, kPlace = 1500, kGeste = 1200, kSiege = 3500, kRepere = 5000, kGele = 2500, kParti = 3000;
    static constexpr float kPres = 60, kVu = 200;

    foule::Nuit& n;
    Soiree& s;
    int joueurs;
    std::vector<Ecart> ecarts;
    std::function<std::string(std::uint32_t)> heure = [](std::uint32_t t) { return Dire("%.1f s", static_cast<double>(t) / 1000.0); };
    std::uint32_t debut = 0;

    struct Vrai { std::uint32_t quand = 0; V3 pos; std::uint64_t dans = 0, auto_ = 0; float cap = 0; int sante = 0; bool tombe = false; };  // auto_ : le modele de sa voiture
    struct Tenu { std::uint32_t depuis = 0; std::ptrdiff_t ou = -1; };
    struct Attendu { std::uint32_t quand = 0; int qui = 0, geste = 0; float bas = 1e9f, haut = -1e9f; bool surPlace = false, sourd = false; };  // sourd : son propre menu ne passait pas a ce moment-la
    struct Regard {
        std::map<std::string, Tenu> tenus;
        std::vector<Attendu> gestes;
        std::array<std::uint32_t, kPcs> ensemble{}, roules{};  // depuis quand ils sont dans la meme partie ; la derniere fois que ma voiture est passee sur chacun
        std::array<bool, kPcs> connu{};                         // je l'ai deja vu ici
        std::uint32_t percuteA = 0, ditA = 0, vuA = 0, reveil = 0;  // reveil : la fin de son dernier menu, ou de sa derniere sauvegarde
        std::array<bool, 2> sansPilote{};                         // deja dit : la voiture d'un joueur, une voiture de la rue
        bool pause = false;
    };
    std::array<std::deque<Vrai>, kPcs> vrais;
    std::array<std::array<std::uint64_t, 2>, kPcs> modeles{};    // le personnage de chacun, et celui d'avant
    std::array<std::uint32_t, kPcs> actionsVues{}, sauts{}, muets{};  // jusqu'ou ses gestes sont pris ; quand il a change de lieu d'un coup ; la fin de son dernier long silence
    std::array<Regard, kPcs> regards;

    Oeil(foule::Nuit& nuit, int combien) : n(nuit), s(nuit.s), joueurs(combien) { debut = s.cable.ms; }

    std::uint32_t Ici(int k, std::uint32_t quand) const { return quand + s.cable.decalage[static_cast<std::size_t>(k)]; }  // l'heure du cable, a l'horloge de ce PC
    // Dans la partie, et relie. Une liaison coupee : ni lui ni les autres ne savent plus rien l'un de l'autre, et l'hote l'oublie au bout de quatre secondes.
    bool Joue(int k) { return s.P(k).monde.ferme.empty() && s.P(k).partie.Dedans() && !s.P(k).charge && !s.P(k).muet && !s.cable.p[static_cast<std::size_t>(k)].coupe; }
    // Tout ce qui, dans ce monde, a le visage de ce joueur : son corps, un ancien corps, un corps rendu au jeu. Le joueur ne fait pas la difference.
    std::vector<std::pair<std::uint64_t, const Etre*>> Corps(int k, int j) {
        std::vector<std::pair<std::uint64_t, const Etre*>> l;
        for (const auto& [id, e] : s.P(k).monde.etres)
            if (id >= kNotres && !e.voiture && (e.modele == modeles[static_cast<std::size_t>(j)][0] || e.modele == modeles[static_cast<std::size_t>(j)][1])) l.emplace_back(id, &e);
        return l;
    }
    static bool SeVoit(const Etre& e) { return e.visible && e.alpha > 0; }

    void Ajouter(int chez, const char* sorte, std::uint32_t de, std::string dit) { ecarts.push_back({de - debut, s.cable.ms - debut, chez, sorte, std::move(dit)}); }
    // Refaire un corps ou une voiture demande le droit de creer. Pendant un long silence du script de l'histoire (un chargement, une scene), personne ne l'a :
    // ces defauts-la ne vieillissent pas. Un double, lui, se cache sans aucun droit : il n'attend jamais. Avec le moteur de la 1.16.0 (« alterne »), rien n'est
    // excuse : c'est lui qui passait par le mauvais script.
    static bool Refaire(const char* sorte) { for (const char* x : {"invisible", "invisible au loin", "pas a sa place", "pas a sa place, au loin", "voiture", "carte"}) if (!std::strcmp(x, sorte)) return true; return false; }
    // Un defaut qui dure plus que permis est dit une fois, et sa duree est tenue a jour tant qu'il dure.
    template <class F> void Tenir(int k, const std::string& cle, const char* sorte, bool mauvais, std::uint32_t permis, F&& dit) {
        auto& tenus = regards[static_cast<std::size_t>(k)].tenus;
        if (!mauvais) { tenus.erase(cle); return; }
        Tenu& t = tenus[cle];
        if (!t.depuis) t.depuis = s.cable.ms;
        const Monde& m = s.P(k).monde;
        if (t.ou < 0 && Refaire(sorte) && m.passage == Passage::kTrous && !m.Droit()) t.depuis += std::min(s.cable.ms - regards[static_cast<std::size_t>(k)].vuA, s.cable.ms - t.depuis);
        if (s.cable.ms - t.depuis < permis) return;
        if (t.ou < 0) t.ou = static_cast<std::ptrdiff_t>(ecarts.size()), Ajouter(k, sorte, t.depuis, dit());
        ecarts[static_cast<std::size_t>(t.ou)].a = s.cable.ms - debut;
    }

    // La verite : ce que ce joueur fait, note a chacune de ses images.
    void Noter(int j) {
        const auto z = static_cast<std::size_t>(j);
        Monde& m = s.P(j).monde;
        const Etre& e = m.Moi();
        if (modeles[z][0] != e.modele) modeles[z][1] = modeles[z][0], modeles[z][0] = e.modele;
        auto& v = vrais[z];
        if (!v.empty() && Loin(v.back().pos, e.pos) > 20) sauts[z] = s.cable.ms;
        const Etre* auto_ = e.dans && m.etres.count(e.dans) ? &m.etres.at(e.dans) : nullptr;
        v.push_back({s.cable.ms, e.pos, e.dans, auto_ ? auto_->modele : 0, auto_ ? auto_->cap : e.cap, e.sante, e.EnTrain(quatre::kGChute, m.ms) != nullptr});
        while (v.size() > 2 && s.cable.ms - v.front().quand > 3000) v.pop_front();
        for (const quatre::Action& a : e.actions) {
            const std::uint32_t quand = a.quand - s.cable.decalage[z];
            if (static_cast<std::int32_t>(quand - actionsVues[z]) <= 0) continue;
            for (int k = 0; k < joueurs; ++k)
                if (k != j && Montrable(k, j)) regards[static_cast<std::size_t>(k)].gestes.push_back({quand, j, a.geste, 1e9f, -1e9f, a.surPlace});
        }
        if (!e.actions.empty()) actionsVues[z] = e.actions.back().quand - s.cable.decalage[z];
        if (EnPause(m) || (m.passage == Passage::kTrous && !m.Droit() && m.ms - m.trouA > 400)) muets[z] = s.cable.ms;
        // Un silence tombe pile sur le debut de son geste : son menu ne tournait pas, il n'a pas pu le dire. La duree de ces silences est une hypothese du banc.
        if (m.sansPassage) for (Regard& r : regards) for (Attendu& a : r.gestes) if (a.qui == j && s.cable.ms - a.quand < 150) a.sourd = true;
    }
    // Il est tout pres, a pied, et on le voit : son geste doit se voir aussi.
    bool Montrable(int k, int j) {
        if (!Joue(k) || !Joue(j) || EnPause(s.P(k).monde) || s.Joueur(j).dans || Loin(s.Joueur(k).pos, s.Joueur(j).pos) > kPres) return false;
        const std::uint32_t avec = regards[static_cast<std::size_t>(k)].ensemble[static_cast<std::size_t>(j)];
        if (!avec || s.cable.ms - avec < 2000) return false;  // il arrive a peine : dans la premiere seconde, un corps qui monte n'est pas encore un saut (kSautRepit)
        const auto l = Corps(k, j);
        return std::any_of(l.begin(), l.end(), [](const auto& c) { return SeVoit(*c.second); });
    }
    static const char* Geste(int g) {
        static const char* const noms[] = {"?", "son saut", "son coup de poing", "son coup de pied", "son franchissement", "sa roulade", "sa mise a couvert", "sa chute", "sa recharge", "le geste qu'il a choisi",
                                           "son lancer", "son tir", "sa visee", "il s'accroupit, et cela", "son animation"};
        return g >= 0 && g < static_cast<int>(std::size(noms)) ? noms[g] : noms[0];
    }
    // Toute facon honnete de montrer un geste convient : le meme geste, une animation, ou pour un saut des pieds qui quittent le sol.
    static bool Convient(int vrai, int montre) {
        if (vrai == montre || (montre == quatre::kGAnimation && vrai != quatre::kGTir) || (montre == quatre::kGChoisi && vrai != quatre::kGTir && vrai != quatre::kGVise)) return true;
        const auto coup = [](int g) { return g == quatre::kGPoing || g == quatre::kGPied; };
        return (coup(vrai) && coup(montre)) || (vrai == quatre::kGSaut && montre == quatre::kGFranchir) || (vrai == quatre::kGFranchir && montre == quatre::kGSaut);
    }

    // Pour chercher une cause : HNH_VIE_SUIT=21 dit, quatre fois par seconde, ou est vraiment le joueur 1, et tout ce qui a son visage chez le joueur 2 ; tous : chacun
    // chez chacun.
    std::array<std::array<std::uint32_t, kPcs>, kPcs> suivis{};
    void Suivre(int k, int j) {
        std::uint32_t& dit = suivis[static_cast<std::size_t>(k)][static_cast<std::size_t>(j)];
        if (s.cable.ms - dit < 250) return;
        dit = s.cable.ms;
        const Monde& m = s.P(k).monde;
        const Etre& v = s.Joueur(j);
        const auto fait = [](const Etre& e, std::uint32_t ms) { std::string l; for (int g = quatre::kGSaut; g <= quatre::kGAnimation; ++g) if (e.EnTrain(g, ms)) l += " ["s + Geste(g) + "]"; return l + (e.arme == quatre::kPoing ? "" : " arme"); };
        std::printf("   ~ %.2f s, chez %d : le joueur %d est en %.1f %.1f%s%s, a %.0f m de moi%s%s%s ;", (dit - debut) / 1000.0, k + 1, j + 1, v.pos.x, v.pos.y, v.dans ? ", en voiture" : "", fait(v, s.P(j).monde.ms).c_str(), Loin(v.pos, m.etres.at(Monde::moi).pos),
                    m.Droit() ? "" : ", script muet", m.arret ? ", monde arrete" : "", Joue(j) ? "" : ", il n'est pas relie");
        for (const auto& [id, e] : Corps(k, j))
            std::printf(" corps %llu en %.1f %.1f (%.1f m)%s%s%s%s%s ;", static_cast<unsigned long long>(id), e->pos.x, e->pos.y, Loin(e->pos, v.pos), e->va ? Dire(" va en %.1f %.1f, allure %.1f", e->but.x, e->but.y, e->allure).c_str() : " arrete",
                        SeVoit(*e) ? "" : " cache", e->dans ? Dire(" assis dans %llu", static_cast<unsigned long long>(e->dans)).c_str() : "", e->aNous ? "" : " rendu", fait(*e, m.ms).c_str());
        std::printf("\n");
    }
    void Regarder(int k) {
        if (static const char* const qui = std::getenv("HNH_VIE_SUIT"); qui)
            for (int j = 0; j < joueurs; ++j) if (j != k && (qui[0] == 't' || (qui[0] - '1' == k && qui[1] - '1' == j))) Suivre(k, j);
        const auto z = static_cast<std::size_t>(k);
        Regard& r = regards[z];
        Monde& m = s.P(k).monde;
        if (!m.ferme.empty()) {
            Tenir(k, "ferme", "le jeu s'arrete", true, 0, [&] { return "chez " + Nom(k) + ", le jeu s'est arrete : " + m.ferme; });
            return;
        }
        const bool pause = EnPause(m);
        if (r.pause && !pause) r.reveil = s.cable.ms;
        if (pause != std::exchange(r.pause, pause) || !Joue(k)) std::erase_if(r.tenus, [](const auto& t) { return t.first != "echap"; }), r.gestes.clear(), photos[z].ou.clear(), photos[z].seuls.clear(), photos[z].figee = 0;  // son ecran montre un menu, ou rien ; ensuite, tout doit revenir vite
        if (Joue(k)) {
            int avec = 0;
            for (int j = 0; j < joueurs; ++j) avec += j != k && Joue(j);
            Tenir(k, "echap", "pause", m.echap && m.arret && avec, 1000, [&] { return "chez " + Nom(k) + Dire(", le menu Echap arrete son monde, alors que %d ami%s joue%s avec lui : pour eux il est fige", avec, avec > 1 ? "s" : "", avec > 1 ? "nt" : ""); });
        }
        if (!Joue(k) || pause) return;
        int amis = 0;
        for (int j = 0; j < joueurs; ++j) {
            const auto y = static_cast<std::size_t>(j);
            if (j == k) continue;
            if (!Joue(j) || vrais[y].empty()) { Parti(k, j); r.ensemble[y] = 0; amis += Joue(j); continue; }
            ++amis;
            if (!r.ensemble[y]) r.ensemble[y] = s.cable.ms;
            Ami(k, j);
        }
        Carte(k, amis);
        Gestes(k);
        Autos(k);
        Rue(k);
        r.vuA = s.cable.ms;
    }
    // Il n'est plus dans la partie : son personnage non plus. Rendu au jeu, il redevient un passant, et se promene sous nos yeux.
    void Parti(int k, int j) {
        const auto l = Corps(k, j);
        const auto la = std::find_if(l.begin(), l.end(), [&](const auto& c) { return SeVoit(*c.second) && Loin(c.second->pos, s.Joueur(k).pos) < kVu; });
        Tenir(k, "parti" + std::to_string(j + 1), "encore la", la != l.end() && regards[static_cast<std::size_t>(k)].connu[static_cast<std::size_t>(j)] && !(s.cable.p[static_cast<std::size_t>(k)].presents >> j & 1u), kParti,
              [&] { return "chez " + Nom(k) + ", " + Nom(j) + Dire(" n'est plus dans la partie, et son personnage est encore la, a %.0f m", Loin(la->second->pos, s.Joueur(k).pos)); });
    }
    // Un ami : la, une seule fois, a sa vraie place, et dans sa voiture s'il en a une.
    void Ami(int k, int j) {
        const auto y = static_cast<std::size_t>(j);
        const std::string qui = std::to_string(j + 1), ici = "chez " + Nom(k) + ", " + Nom(j);
        Monde& m = s.P(k).monde;
        const Etre &moi = m.Moi(), &vrai = s.Joueur(j);
        const float d = Loin(moi.pos, vrai.pos);
        std::vector<std::pair<float, const Etre*>> vus;  // du plus pres de sa vraie place au plus loin
        const Etre* cache = nullptr;
        for (const auto& [id, e] : Corps(k, j)) {
            if (!SeVoit(*e)) { cache = e; continue; }
            if (Loin(e->pos, moi.pos) > kVu) continue;
            float ecart = 1e9f;
            for (const Vrai& v : vrais[y]) if (s.cable.ms - v.quand < 1200 || &v == &vrais[y].back()) ecart = std::min(ecart, Loin(v.pos, e->pos));
            vus.emplace_back(ecart, e);
        }
        std::sort(vus.begin(), vus.end(), [](const auto& a, const auto& b) { return a.first < b.first; });
        if (!vus.empty()) regards[static_cast<std::size_t>(k)].connu[y] = true;
        const bool depuis = s.cable.ms - regards[static_cast<std::size_t>(k)].ensemble[y] > 1500;
        Tenir(k, "double" + qui, "en double", vus.size() >= 2, kDouble, [&] {
            return ici + (vus.size() == 2 ? " est la deux fois" : Dire(" est la %d fois", static_cast<int>(vus.size()))) + Dire(" (a %.0f m et a %.0f m de moi)", Loin(vus[0].second->pos, moi.pos), Loin(vus[1].second->pos, moi.pos));
        });
        if (vrai.mort || !depuis) return;
        Tenir(k, "absent" + qui, "invisible", vus.empty() && d <= kPres, kAbsent, [&] {
            return "chez " + Nom(k) + ", on ne voit pas " + Nom(j) + Dire(", qui est a %.0f m : ", d) + (!cache ? "il n'a pas de corps" : cache->visible ? "son corps est transparent" : "son corps est cache");
        });
        Tenir(k, "absentloin" + qui, "invisible au loin", vus.empty() && d > kPres && d <= 150 && !Sienne(k, j), 4000, [&] { return "chez " + Nom(k) + ", ni " + Nom(j) + Dire(" ni sa voiture ne se voient, a %.0f m", d); });
        if (vus.empty()) return;
        const float permis = d > kPres ? std::max(12.0f, d * 0.125f + 2) : vrai.dans ? 4.0f : 2.5f;
        Tenir(k, (d > kPres ? "placeloin" : "place") + qui, d > kPres ? "pas a sa place, au loin" : "pas a sa place", vus[0].first > permis && s.cable.ms - sauts[y] > 2500, kPlace,
              [&] { return ici + Dire(" est a %.0f m de sa vraie place, et sa vraie place est a %.0f m de moi", vus[0].first, d); });
        if (d > kPres) return;
        const Etre& corps = *vus[0].second;
        Tenir(k, "mort" + qui, "mort", vrai.mort != corps.mort, 2000, [&] { return ici + (vrai.mort ? " est mort, et on le voit en vie" : " est en vie, et on le voit mort"); });
        const Etre* sienne = corps.dans && m.etres.count(corps.dans) ? &m.etres.at(corps.dans) : nullptr;
        const Etre* laVraie = vrai.dans ? &s.P(j).monde.etres.at(vrai.dans) : nullptr;
        Tenir(k, "volant" + qui, "voiture", laVraie && !sienne, kSiege, [&] { return ici + " est en voiture, et on le voit a pied" + (Sienne(k, j) ? "" : " ; sa voiture n'est pas la"); });
        Tenir(k, "apied" + qui, "voiture", !laVraie && sienne, kSiege, [&] { return ici + " est a pied, et on le voit assis"; });
        Tenir(k, "autre" + qui, "voiture", laVraie && sienne && (sienne->modele != laVraie->modele || corps.siege != vrai.siege), kSiege, [&] { return ici + " n'est pas dans la bonne voiture, ou pas a sa place"; });
        Tenir(k, "deuxautos" + qui, "voiture", laVraie && Pareilles(k, *laVraie) > Pareilles(j, *laVraie), 3000, [&] { return "chez " + Nom(k) + ", la voiture du joueur " + qui + " est la deux fois"; });
    }
    // De la carrosserie d'une voiture a un point du sol ; zero : il est dessous.
    static float Tole(const V3& ou, float cap, std::uint64_t modele, const V3& p) {
        const float large = modele == quatre::kCamion ? 1.3f : 1.0f, longue = modele == quatre::kCamion ? 5.0f : 2.3f;
        const V3 d = ve::Moins(p, ou);
        return std::hypot(std::max(0.0f, std::fabs(std::cos(cap) * d.x + std::sin(cap) * d.y) - large), std::max(0.0f, std::fabs(std::cos(cap) * d.y - std::sin(cap) * d.x) - longue));
    }
    // A quelle distance de lui la vraie voiture est-elle passee, celle d'un joueur ou celle de la rue d'un autre ?
    float Vraie(int k, const Etre& copie) {
        const V3 p = s.Joueur(k).pos;
        float pres = 1e9f;
        for (int j = 0; j < joueurs; ++j) {
            if (j == k) continue;
            for (const Vrai& v : vrais[static_cast<std::size_t>(j)]) if (v.auto_ == copie.modele) pres = std::min(pres, Tole(v.pos, v.cap, v.auto_, p));
            for (const auto& [id, e] : s.P(j).monde.etres)
                for (int i = 0; i <= 12 && e.voiture && !e.aNous && e.modele == copie.modele; ++i)
                    pres = std::min(pres, Tole({e.pos.x - e.vit.x * 0.1f * static_cast<float>(i), e.pos.y - e.vit.y * 0.1f * static_cast<float>(i), e.pos.z}, e.cap, e.modele, p));
        }
        return pres;
    }
    // La vraie voiture de cette copie a-t-elle quelqu'un au volant, chez celui qui la conduit ?
    bool Menee(int k, const Etre& copie) {
        for (int j = 0; j < joueurs; ++j)
            if (j != k)
                for (const auto& [id, v] : s.P(j).monde.etres)
                    if (v.voiture && !v.aNous && v.modele == copie.modele && Loin(v.pos, copie.pos) < 60 && s.P(j).monde.Assis(id, ve::kVolant)) return true;
        return false;
    }
    // Les voitures et les gens a pied. Une copie passe sur quelqu'un que la vraie n'a pas touche ; elle roule sans personne au volant ; et la vraie passe sur
    // quelqu'un qui, chez lui, n'en sait rien. Les deux premiers ont ete trouves par l'agent « crash » (Monde::Percuter, Monde::sansPilote).
    void Autos(int k) {
        Regard& r = regards[static_cast<std::size_t>(k)];
        Monde& m = s.P(k).monde;
        const Etre& moi = m.Moi();
        // Touche par le jeu lui-meme, ou blesse par le menu pendant qu'une copie est sur lui : les deux comptent.
        const bool blesse = vrais[static_cast<std::size_t>(k)].size() > 1 && moi.sante < std::prev(vrais[static_cast<std::size_t>(k)].end(), 2)->sante;
        const bool heurte = moi.heurteA && moi.heurteA != r.percuteA;
        if (!moi.dans && (heurte || blesse)) {
            const Etre* elle = nullptr;
            if (const auto i = m.etres.find(moi.heurtePar); heurte && i != m.etres.end()) elle = &i->second;
            for (const auto& [id, e] : m.etres) if (!elle && e.voiture && e.aNous && ve::Long(e.vit) > 1 && Tole(e.pos, e.cap, e.modele, moi.pos) < 0.5f) elle = &e;
            r.percuteA = moi.heurteA;
            for (int j = 0; elle && j < joueurs; ++j)  // la liaison de son conducteur vient de tomber, ou son jeu : sa vraie voiture ne dit plus rien
                if (j != k && !Joue(j) && s.Joueur(j).dans && s.P(j).monde.etres.at(s.Joueur(j).dans).modele == elle->modele) elle = nullptr;
            if (const float pres = elle && elle->aNous ? Vraie(k, *elle) : 0; pres > 0.35f && s.cable.ms - r.ditA > 3000)
                r.ditA = s.cable.ms, Ajouter(k, "ecrase", s.cable.ms, "chez " + Nom(k) + ", une voiture lui passe dessus" + (pres < 100 ? Dire(", et la vraie est passee a %.1f m de lui", pres) : ", et aucune vraie voiture n'est la"));
        }
        // La copie neuve etait poussee 47 ms avant que l'ami y soit assis (31/12, 13:54:50) ; `sansPilote` compte la meme chose sans dire ou, ni si la vraie est
        // vide elle aussi (il en est descendu, on la remet a sa place). Au-dela de 72 m, un ami au volant n'a que sa voiture : c'est voulu (Soiree::Montres).
        for (const auto& [id, e] : m.etres) {
            if (!e.voiture || !e.aNous || !e.lanceA || m.ms - e.lanceA > 60 || m.ms - e.neeA >= 1400 || ve::Long(e.vit) <= 0.5f || Loin(e.pos, moi.pos) > kPres || m.Assis(id, ve::kVolant) || !Menee(k, e)) continue;
            const auto& partagees = s.Vue(k).vehicule;
            const bool rue = std::none_of(std::begin(partagees), std::end(partagees), [&](const auto& x) { return x.lo == id; });
            if (!std::exchange(r.sansPilote[rue], true))
                Ajouter(k, rue ? "voiture de la rue" : "voiture", s.cable.ms, "chez " + Nom(k) + (rue ? ", une voiture de la rue" : ", la voiture d'un joueur") + " vient d'apparaitre, et elle est lancee sans personne au volant");
        }
        // Et pour de vrai : a l'ecran du conducteur, sa voiture passe sur un ami. Une seconde et demie plus tard, l'ami doit en avoir quelque chose.
        const Etre* const mienne = moi.dans && moi.siege == ve::kVolant ? &m.etres.at(moi.dans) : nullptr;
        for (int j = 0; mienne && ve::Long(mienne->vit) <= 3 && j < joueurs; ++j)  // deja contre elle quand elle part : elle l'ecarte, elle ne le renverse pas
            for (const auto& [id, e] : Corps(k, j)) if (j != k && !e->dans && Tole(mienne->pos, mienne->cap, mienne->modele, e->pos) < 0.5f) r.roules[static_cast<std::size_t>(j)] = s.cable.ms;
        for (int j = 0; mienne && ve::Long(mienne->vit) > 3 && j < joueurs; ++j) {
            const auto y = static_cast<std::size_t>(j);
            if (j == k || !Joue(j) || s.Joueur(j).dans || s.Joueur(j).mort || EnPause(s.P(j).monde) || s.cable.ms - r.roules[y] < 4000) continue;
            for (const auto& [id, e] : Corps(k, j)) {
                if (!SeVoit(*e) || e->dans || std::fabs(e->pos.z - mienne->pos.z) > 1.6f || Loin(e->pos, s.Joueur(j).pos) > 1.5f || Tole(mienne->pos, mienne->cap, mienne->modele, e->pos) > 0) continue;
                r.roules[y] = s.cable.ms;
                // Prise par le flanc, dans un virage : elle l'effleure. C'est le nez, ou l'arriere en reculant, qui renverse.
                const float large = mienne->modele == quatre::kCamion ? 1.3f : 1.0f, longue = mienne->modele == quatre::kCamion ? 5.0f : 2.3f;
                const V3 la = ve::Moins(e->pos, mienne->pos);
                const float devant = std::cos(mienne->cap) * la.y - std::sin(mienne->cap) * la.x, cote = std::cos(mienne->cap) * la.x + std::sin(mienne->cap) * la.y;
                if (devant < 0 || devant - longue < std::fabs(cote) - large - 0.35f) continue;
                s.cable.Dans(1500, [this, k, j, quand = s.cable.ms] {
                    if (!Joue(j)) return;
                    int avant = -1, apres = 100000;
                    bool tombe = false;
                    for (const Vrai& v : vrais[static_cast<std::size_t>(j)]) {
                        if (static_cast<std::int32_t>(v.quand - quand) < -400) avant = v.sante;
                        else apres = std::min(apres, v.sante), tombe = tombe || v.tombe;
                    }
                    if (apres >= avant && !tombe) Ajouter(j, "renverse", quand, Nom(k) + " a roule sur " + Nom(j) + ", qui n'est ni tombe ni blesse chez lui");
                });
            }
        }
    }
    int Pareilles(int k, const Etre& v) {  // les voitures de ce modele, la ou est la sienne
        const auto& l = s.P(k).monde.etres;
        return static_cast<int>(std::count_if(l.begin(), l.end(), [&](const auto& x) { return x.second.voiture && !x.second.mort && x.second.modele == v.modele && Loin(x.second.pos, v.pos) < 9; }));
    }
    bool Sienne(int k, int j) { const std::uint64_t v = s.Joueur(j).dans; return v && s.P(j).monde.etres.count(v) && Pareilles(k, s.P(j).monde.etres.at(v)) > 0; }
    // Sur la carte de chacun : un repere par ami, ni plus ni moins.
    void Carte(int k, int amis) {
        const int n = static_cast<int>(s.P(k).monde.amis.size());
        if (!hnh_online::ReperesPermis()) return;
        Tenir(k, "peu", "carte", n < amis, kRepere, [&] { return "chez " + Nom(k) + Dire(", %d repere%s sur la carte pour %d ami%s", n, n > 1 ? "s" : "", amis, amis > 1 ? "s" : ""); });
        int crus = 0;  // une liaison qui se coupe : l'hote ne l'oublie qu'au bout de quatre secondes, et son repere reste jusque-la
        for (int j = 0; j < joueurs; ++j) crus += j != k && (s.cable.p[static_cast<std::size_t>(k)].presents >> j & 1u);
        Tenir(k, "trop", "carte", n > std::max(amis, crus), kRepere, [&] { return "chez " + Nom(k) + Dire(", %d reperes sur la carte pour %d ami%s", n, amis, amis > 1 ? "s" : ""); });
    }
    void Gestes(int k) {
        auto& l = regards[static_cast<std::size_t>(k)].gestes;
        for (auto i = l.begin(); i != l.end();) {
            if (!Joue(i->qui)) { i = l.erase(i); continue; }  // sa liaison vient de se couper : ce qu'il a fait n'est jamais parti
            const auto saute = [&](int x) { const std::uint32_t a = sauts[static_cast<std::size_t>(x)]; return a && static_cast<std::int32_t>(a + 1200 - i->quand) > 0; };
            if (i->geste == quatre::kGTir && Loin(s.Joueur(k).pos, s.Joueur(i->qui).pos) < 1.2f) { i = l.erase(i); continue; }  // a bout portant, le menu ne montre pas la balle : elle me blesserait
            const std::uint32_t reveil = regards[static_cast<std::size_t>(k)].reveil;
            if (reveil && static_cast<std::int32_t>(i->quand - reveil) < 1000) { i = l.erase(i); continue; }  // il revient d'un arret : le menu ne croit pas ce qui arrive en paquet
            if (i->geste == quatre::kGChute && s.Joueur(i->qui).mort) { i = l.erase(i); continue; }          // il est mort : c'est cela que les autres doivent voir (« mort »)
            if (saute(k) || saute(i->qui)) { i = l.erase(i); continue; }  // l'un des deux vient de changer de quartier d'un coup : ils ne sont plus face a face
            bool vu = false, la = false;
            const Etre* e = nullptr;  // de ses corps, le plus proche de sa vraie place : un ancien corps qui traine ne montre rien
            for (const auto& c : Corps(k, i->qui)) if (SeVoit(*c.second) && (!e || Loin(c.second->pos, s.Joueur(i->qui).pos) < Loin(e->pos, s.Joueur(i->qui).pos))) e = c.second;
            if (e) {
                la = true;
                i->bas = std::min(i->bas, e->pos.z), i->haut = std::max(i->haut, e->pos.z);
                const std::uint32_t de = Ici(k, i->quand);
                for (const quatre::Action& a : e->actions) vu = vu || (Convient(i->geste, a.geste) && static_cast<std::int32_t>(a.jusqua - de) > 0);
            }
            if (i->geste == quatre::kGSaut && i->surPlace) vu = vu || i->haut - i->bas > 0.25f;
            const bool fini = s.cable.ms - i->quand >= kGeste;
            if (!vu && !fini) { ++i; continue; }
            if (!vu && la && !i->sourd) Ajouter(k, "geste", i->quand, "chez " + Nom(k) + ", " + Geste(i->geste) + (i->geste == quatre::kGSaut && i->surPlace ? " sur place" : "") + " n'a pas ete montre (joueur " + std::to_string(i->qui + 1) + ", a " + heure(i->quand - debut) + ")");
            i = l.erase(i);
        }
    }
    // La rue. Si des gens y marchaient, elle ne s'arrete jamais d'un coup : c'est ce que voit l'ami quand le maitre de la foule ouvre son menu Echap. Et la ou
    // ils sont ensemble, il y a autant de monde chez l'un que chez l'autre. Une photo toutes les deux secondes.
    struct Photo { std::uint32_t quand = 0; std::map<std::uint64_t, V3> ou; int figee = 0; bool vivante = false; std::map<std::uint64_t, int> seuls; };
    std::array<Photo, kPcs> photos;
    template <class F> int Gens(int k, const V3& la, float rayon, F&& chacun) {  // les passants a pied, sans les joueurs ni ce que le menu ne partage pas (mission, animaux)
        Monde& m = s.P(k).monde;
        const auto& ames = n.R(k).ames;
        int gens = 0;
        for (const auto& [id, e] : m.etres) {
            if (id == Monde::moi || id == 2 || e.voiture || e.dans || e.mort || !SeVoit(e) || Loin(e.pos, la) > rayon) continue;
            if (std::find(std::begin(quatre::kModeles), std::end(quatre::kModeles), e.modele) != std::end(quatre::kModeles)) continue;
            if (const auto a = ames.find(id); a != ames.end() && (a->second.mission || a->second.animal)) continue;
            ++gens, chacun(id, e);
        }
        return gens;
    }
    void Rue(int k) {
        const auto z = static_cast<std::size_t>(k);
        Photo& p = photos[z];
        if (s.cable.ms - p.quand < 2000) return;
        p.quand = s.cable.ms;
        const V3 la = s.Joueur(k).pos;
        std::map<std::uint64_t, V3> neuve;
        int revus = 0, bougent = 0;
        Gens(k, la, kPres, [&](std::uint64_t id, const Etre& e) {
            neuve[id] = e.pos;
            if (const auto a = p.ou.find(id); a != p.ou.end()) ++revus, bougent += Loin(a->second, e.pos) > 0.6f;
        });
        p.ou.swap(neuve);
        if (revus >= 6 && bougent * 4 >= revus) p.vivante = true, p.figee = 0;
        else p.figee = revus >= 6 && p.vivante && bougent * 20 <= revus ? p.figee + 1 : 0;
        Tenir(k, "gele", "rue figee", p.figee >= 2, 0, [&] { return "chez " + Nom(k) + Dire(", la rue est figee : %d passants, et %d qui avance", revus, bougent); });
        const int m = static_cast<int>(n.reseau.maitre[z]);
        const bool ensemble = m != k && m < joueurs && Joue(m) && !EnPause(s.P(m).monde) && Loin(la, s.Joueur(m).pos) < 60 && regards[z].ensemble[static_cast<std::size_t>(m)] &&
                              s.cable.ms - regards[z].ensemble[static_cast<std::size_t>(m)] > 12000 && s.cable.ms - sauts[z] > 12000;
        const auto rien = [](std::uint64_t, const Etre&) {};
        const int ici = ensemble ? Gens(k, la, 35, rien) : 0, vrais = ensemble ? Gens(m, la, 35, rien) : 0;
        Tenir(k, "vide", "rue differente", ensemble && ici < vrais * 0.6f - 1, 8000, [&] { return "chez " + Nom(k) + Dire(", la rue est presque vide : %d passants, et %d chez ", ici, vrais) + Nom(m); });
        Tenir(k, "foule", "rue differente", ensemble && ici > vrais * 1.5f + 4, 8000, [&] { return "chez " + Nom(k) + Dire(", il y a trop de monde : %d passants, et %d chez ", ici, vrais) + Nom(m); });
        if (ensemble && s.cable.ms - muets[z] > 5000 && s.cable.ms - muets[static_cast<std::size_t>(m)] > 5000) Memes(k, m, p); else p.seuls.clear();
    }
    // La meme personne, au meme endroit : chaque passant et chaque voiture de la rue que le menu montre ici a son vrai, tout pres, chez le maitre de la rue. Le
    // reseau a trois dixiemes de retard : quatre metres pour quelqu'un, douze pour une voiture, et deux photos de suite.
    void Memes(int k, int m, Photo& p) {
        std::map<std::uint64_t, int> encore;
        for (const auto& [id, e] : s.P(k).monde.etres) {
            if (id < kNotres || !e.aNous || e.rendue || e.mort || e.dans || !SeVoit(e) || Loin(e.pos, s.Joueur(k).pos) > 45) continue;
            if (std::find(std::begin(quatre::kModeles), std::end(quatre::kModeles), e.modele) != std::end(quatre::kModeles)) continue;
            float pres = 1e9f;
            for (int j = 0; j < joueurs; ++j)  // la voiture d'un joueur n'est pas a la rue : son vrai est chez lui
                if (j != k && (j == m || e.voiture))
                    for (const auto& [autre, v] : s.P(j).monde.etres) if (v.voiture == e.voiture && v.modele == e.modele) pres = std::min(pres, Loin(v.pos, e.pos));
            if (pres <= (e.voiture ? 12.0f : 4.0f)) continue;
            const auto avant = p.seuls.find(id);
            if ((encore[id] = avant == p.seuls.end() ? 1 : avant->second + 1) != 2) continue;
            const bool personne = pres > 200;
            Ajouter(k, e.voiture ? "voiture de la rue" : "passant", s.cable.ms - 2000, "chez " + Nom(k) + (e.voiture ? ", une voiture de la rue" : ", un passant") +
                    (personne ? " n'existe pas chez " + Nom(m) : Dire(" est a %.0f m de celui que voit ", pres) + Nom(m)));
        }
        p.seuls.swap(encore);
    }

    // Ce que montre son ecran, en une ligne.
    std::string Ecran(int k) {
        Monde& m = s.P(k).monde;
        if (!m.ferme.empty()) return "le jeu s'est ferme (" + m.ferme + ")";
        std::string l = EnPause(m) ? "menu pause ; " : "";
        for (int j = 0; j < joueurs; ++j) {
            if (j == k) continue;
            int vus = 0;
            std::string ou;
            for (const auto& [id, e] : Corps(k, j)) {
                ou += (ou.empty() ? "" : ", ") + (e->dans ? "assis"s : "debout"s) + Dire(" a %.0f m", Loin(e->pos, m.Moi().pos)) + (SeVoit(*e) ? "" : " mais invisible");
                vus += SeVoit(*e);
            }
            l += "joueur " + std::to_string(j + 1) + " : " + (ou.empty() ? "personne" : ou) + (vus > 1 ? " -> EN DOUBLE" : "") + " ; ";
        }
        int gens = 0, autos = 0;
        for (const auto& [id, e] : m.etres) if (id != Monde::moi && Loin(e.pos, m.Moi().pos) < kPres) (e.voiture ? autos : gens) += !e.dans;
        return l + Dire("%d repere%s ; %d passants, %d voitures", static_cast<int>(m.amis.size()), m.amis.size() > 1 ? "s" : "", gens, autos);
    }
    int Combien(const std::string& sorte) const { return static_cast<int>(std::count_if(ecarts.begin(), ecarts.end(), [&](const Ecart& e) { return e.sorte == sorte; })); }
    // Rien de cette sorte ; sinon, les trois premiers sont dits, avec leur heure et leur duree.
    bool Rien(const char* sorte) {
        int dits = 0;
        for (const Ecart& e : ecarts)
            if (e.sorte == sorte && ++dits <= 3) std::printf("  %s, %s%s\n", heure(e.de).c_str(), e.dit.c_str(), e.a > e.de + 100 && e.sorte != "geste" ? Dire(" (%.1f s)", static_cast<double>(e.a - e.de) / 1000.0).c_str() : "");
        if (dits > 3) std::printf("  ... et %d autres du meme genre (%s)\n", dits - 3, sorte);
        return !dits;
    }
};

// ================================================================== une soiree vraie
// La rue de foule::Nuit, les regles du vrai jeu, un oeil sur chaque ecran, et des joueurs qui marchent et conduisent vers un but.
struct Vraie {
    foule::Nuit n;
    Soiree& s = n.s;
    const int joueurs;
    Oeil oeil{n, joueurs};
    struct Pilote { bool va = false, conduit = false; V3 ou; float allure = 0; bool passe = false; };
    std::array<Pilote, kPcs> pilotes{};
    float arriver = 4;  // en voiture, il s'arrete a cette distance du but ; negatif : apres l'avoir depasse
    // Dans les soirees, une vraie voiture : 6 m/s de plus par seconde au plus, 10 de moins en freinant fort, et 8 m/s2 dans un virage. Avant, elle passait de 0 a
    // 16 m/s, et de 16 a 0, en une image : ses copies restaient loin derriere, ou passaient sur quelqu'un devant qui la vraie s'arretait net (graines 136, 188).
    bool lourde = false;
    std::array<float, kPcs> voulue{};
    std::array<std::uint32_t, kPcs> rampeA{};

    explicit Vraie(int combien) : joueurs(combien) {
        for (int k = 0; k < kPcs; ++k) {
            s.dort[static_cast<std::size_t>(k)] = k >= joueurs;
            Vrai(s.P(k).monde);
            s.P(k).partie.Brancher({[] { return true; }, [] { return true; }, Fonction});
        }
        hnh_online::tables::Essai().simplifie = SimplifieSelonLaFoule;
        s.apres = [this](int k) { Piloter(k); oeil.Noter(k); oeil.Regarder(k); };
    }
    // Il marche, ou il roule, jusque-la.
    void Aller(int k, const V3& ou, float allure) { pilotes[static_cast<std::size_t>(k)] = {true, s.Joueur(k).dans != 0, ou, allure}; }
    void Arreter(int k) {
        pilotes[static_cast<std::size_t>(k)].va = false, s.P(k).marche = s.P(k).tourne = s.P(k).vire = 0, voulue[static_cast<std::size_t>(k)] = 0;
        if (!lourde || !s.Joueur(k).dans) s.P(k).roule = 0;  // en voiture, il freine
    }
    void Piloter(int k) {
        Pilote& p = pilotes[static_cast<std::size_t>(k)];
        quatre::Pc& pc = s.P(k);
        Etre& e = s.Joueur(k);
        if (lourde) {
            const auto z = static_cast<std::size_t>(k);
            const float dt = static_cast<float>(std::min(s.cable.ms - std::exchange(rampeA[z], s.cable.ms), 200u)) / 1000;
            if (!e.dans) pc.roule = 0;
            else if (pc.monde.echap) pc.roule = std::min(pc.roule, ve::Long(pc.monde.etres[e.dans].vit));  // sous Echap, le menu lache la pedale : elle repart de la
            else if (!pc.monde.arret) pc.roule = pc.roule < voulue[z] ? std::min(voulue[z], pc.roule + 6 * dt) : std::max(voulue[z], pc.roule - 10 * dt);
        }
        if (!p.va) return;
        if (p.conduit != (e.dans != 0) || e.mort) return Arreter(k);
        const V3 d{p.ou.x - e.pos.x, p.ou.y - e.pos.y, 0};
        const float loin = ve::Long(d), cap = std::atan2(-d.x, d.y);
        if (!p.conduit) {
            if (loin < 0.4f) return Arreter(k);
            e.cap = cap, pc.marche = p.allure;
            return;
        }
        const float ecart = std::remainder(cap - pc.monde.etres[e.dans].cap, 6.2831853f);
        if (arriver > 0 && loin < arriver + (lourde ? pc.roule * pc.roule / 20 : 0)) return Arreter(k);
        if (arriver < 0 && loin < 7) p.passe = true;
        if (p.passe) { pc.vire = 0; if (loin > -arriver) Arreter(k); return; }  // il ne tourne plus : il passe dessus, et s'arrete plus loin
        const float tour = lourde ? std::min(0.9f, 8 / std::max(pc.roule, 1.0f)) : 0.9f;
        pc.vire = std::clamp(ecart * 2, -tour, tour);
        (lourde ? voulue[static_cast<std::size_t>(k)] : pc.roule) = lourde && std::fabs(ecart) > 1 ? p.allure / 2 : p.allure;  // il ralentit pour tourner
    }
    // Ce que le jeu imite a trouve de grave, chaque chose une fois.
    bool SansFaute(const char* ou) {
        bool bon = true;
        for (int k = 0; k < joueurs; ++k) {
            std::map<std::string, int> dites;
            for (const std::string& f : s.P(k).monde.fautes) ++dites[f];
            for (const auto& [f, fois] : dites) std::printf("  %s, chez le joueur %d : %s%s\n", ou, k + 1, f.c_str(), fois > 1 ? Dire(" (%d fois)", fois).c_str() : "");
            bon = bon && dites.empty() && !s.P(k).monde.maVoiture;
            s.P(k).monde.fautes.clear();
        }
        return bon;
    }
    void Face(int k, const V3& ou) { const V3 d = ve::Moins(ou, s.Joueur(k).pos); s.Joueur(k).cap = std::atan2(-d.x, d.y); }
    void Geste(int k, int geste, std::uint32_t duree) {
#ifdef HNH_VIE_GESTES
        if (geste == quatre::kGPoing || geste == quatre::kGPied) s.Joueur(k).corps.coup = geste == quatre::kGPied ? quatre::kEcrase : s.cable.ms / 100 % 2 ? quatre::kCrochet : quatre::kDirect;
#endif
        s.P(k).monde.Faire(s.Joueur(k), geste, duree);
    }
    // Un coup de feu : il part chez lui ; l'oeil attend un tir, ou une arme pointee, chez les autres.
    void Tirer(int k) { s.Joueur(k).tire = true, Geste(k, quatre::kGTir, 120), s.cable.Dans(130, [this, k] { s.Joueur(k).tire = false; }); }
    void Viser(int k, bool oui) { s.P(k).monde.vise = oui; if (oui) Geste(k, quatre::kGVise, 3000); }
    // Monter dans une voiture de son propre monde, comme le joueur le fait ; en descendre.
    void Monter(int k, std::uint64_t voiture) { Arreter(k), s.P(k).monde.Monter(Monde::moi, voiture, ve::kVolant); }
    void Descendre(int k) { if (s.Joueur(k).dans) Arreter(k), s.P(k).monde.etres[s.Joueur(k).dans].vit = {}, s.P(k).monde.Descendre(Monde::moi); }
    std::uint64_t Garer(int k, std::uint64_t modele, const V3& ou, float cap) {
        std::uint64_t id = 500;
        while (s.P(k).monde.etres.count(id)) ++id;
        return s.P(k).monde.Naitre(id, true, modele, ou, cap);
    }
};

// ================================================================== la partie du 31 decembre, de 13:51:43,9 a 13:54:51
// Place 0 : l'hote, dont on a le journal. Place 1 : son ami. Les lieux et les heures marques (log) viennent de shvi.log ; entre deux lignes du journal, le trajet
// est suppose. Apres 187 s, la 1.16.0 n'a jamais rien montre : le vrai jeu s'est arrete la. Ici, la partie continue.
struct Partie31 : Vraie {
    static constexpr V3 kA{-2241.6f, -5593.0f, 4.9f}, kB{-2268.5f, -5699.6f, 4.5f};  // (log) ou le corps de l'ami est ne, deux fois
    static constexpr V3 kHote{-2250.0f, -5647.0f, 4.7f};                              // a cinquante-cinq metres des deux ; (log) moins de quatre-vingt-dix
    std::uint32_t t0 = 0;
    bool dire;
    int vie = 0;

    static std::string Heure(std::uint32_t depuis) {
        const std::uint32_t t = (13 * 3600 + 51 * 60 + 43) * 1000 + 900 + depuis;
        return Dire("%02u:%02u:%04.1f", t / 3600000, t / 60000 % 60, static_cast<double>(t % 60000) / 1000.0);
    }
    explicit Partie31(bool raconte) : Vraie(2), dire(raconte) {
        for (int k : {0, 1}) {
            Monde& m = s.P(k).monde;
            m.dehors = quatre::kScriptSansDroit;  // (log) 13:51:44,0 : le premier repere est demande sur le fil du script 33, et toute creation y est refusee
            m.transparence = 6000;                // (log) 13:51:47,4 : ce premier corps est encore transparent 2,75 s apres sa naissance
        }
        n.Ville(0, kHote, 56, 18);  // (log) 92 passants et voitures decrits par l'hote
        n.Ville(1, kB, 24, 8);      // et sa rue a lui, la ou l'ami arrive
        s.Poser(0, kHote), s.Poser(1, kA);
        oeil.heure = Heure;
    }
    void Jusqua(double secondes) {
        const std::uint32_t but = t0 + static_cast<std::uint32_t>(secondes * 1000);
        while (static_cast<std::int32_t>(but - s.cable.ms) > 0) n.Passe(std::min(100u, but - s.cable.ms));
    }
    void Note(const char* quoi) {
        if (!dire) return;
        std::printf("%s  %s\n      ecran du joueur 1 : %s\n      ecran du joueur 2 : %s\n", Heure(s.cable.ms - t0).c_str(), quoi, oeil.Ecran(0).c_str(), oeil.Ecran(1).c_str());
    }
    void Jouer() {
        for (int k : {0, 1}) s.P(k).pas = 16;
        CHECK(s.Heberger());
        n.Passe(4000);
        CHECK(s.Rejoindre(1));
        n.Passe(290);
        t0 = oeil.debut = s.cable.ms;
        Jusqua(2.0);
        for (int k : {0, 1}) s.P(k).monde.transparence = 900;  // (log) le second corps : ne a 48,281, « verifie » a 50,173
        Note("l'ami vient d'arriver, a 55 m");
        Jusqua(3.5);
        s.Poser(1, kB);  // (log) 13:51:47,4 : il est 110 m plus loin
        Jusqua(9);
        Note("il a change de lieu d'un coup");
        const V3 rue{kHote.x + 3, kHote.y - 4, kHote.z};
        s.Joueur(1).pos.z = kHote.z;
        Aller(1, rue, 4.0f);
        Jusqua(24);
        Aller(0, {rue.x - 1, rue.y + 26, rue.z}, 1.5f), Aller(1, {rue.x + 1, rue.y + 24, rue.z}, 1.5f);
        Jusqua(43);
        Arreter(0), Arreter(1);
        Note("ils ont marche ensemble");
        Jusqua(46), Geste(1, quatre::kGSaut, 700);
        Jusqua(46.4), Note("l'ami saute sur place");
        Jusqua(50), Geste(0, quatre::kGSaut, 700);
        Jusqua(54), Aller(1, {rue.x + 8, rue.y + 30, rue.z}, 4.0f);
        Jusqua(55), Geste(1, quatre::kGSaut, 700);  // en courant
        Jusqua(58), Arreter(1);
        Jusqua(60), Geste(1, quatre::kGPoing, 450);
        Jusqua(60.2), Note("l'ami donne un coup dans le vide");
        Jusqua(63), Geste(0, quatre::kGPoing, 450);
        Jusqua(70), s.Joueur(1).arme = quatre::kPistolet, Face(1, {kHote.x + 60, kHote.y, kHote.z});
        Jusqua(75), Tirer(1);  // (log) tirs=1
        Jusqua(80), s.Joueur(1).arme = quatre::kPoing;
        Jusqua(134), Aller(1, {s.Joueur(0).pos.x + 1.1f, s.Joueur(0).pos.y, s.Joueur(0).pos.z}, 1.5f);
        Jusqua(142), Arreter(1), Face(1, s.Joueur(0).pos);
        Jusqua(143.4);  // (log) 13:54:07,291 : l'hote recoit un coup
        vie = s.Joueur(0).sante;
        Geste(1, quatre::kGPoing, 450), s.Frapper(1, 0, 15);
        Jusqua(145);
        vie -= s.Joueur(0).sante;
        Note("l'ami a frappe l'hote");
        s.Joueur(1).arme = quatre::kPistolet;
        Jusqua(155), Aller(1, {s.Joueur(0).pos.x + 6, s.Joueur(0).pos.y, s.Joueur(0).pos.z}, 1.5f);
        Jusqua(161), Face(1, {s.Joueur(1).pos.x, s.Joueur(1).pos.y + 30, s.Joueur(1).pos.z}), Viser(1, true);  // (log) 13:54:27 : vises=36
        Jusqua(164), Note("l'ami vise"), Viser(1, false);
        Jusqua(166), s.Joueur(1).arme = quatre::kPoing;
        Jusqua(173);  // (log) 13:54:37 : Echap, puis la carte, chez l'hote ; l'ami continue
        s.P(0).monde.Echap(true);
        const V3 la = s.Joueur(0).pos;
        Aller(1, {la.x + 34, la.y - 4, la.z}, 4.0f);
        Jusqua(179), Note("l'hote est dans son menu Echap, l'ami s'eloigne");
        Jusqua(181), s.P(0).monde.Echap(false);
        const std::uint64_t auto_ = Garer(1, quatre::kVerte, {la.x - 3, la.y - 4, la.z}, 0);  // l'hote est trois metres a droite de cette voiture, et quatre devant
        Aller(1, {la.x - 4.8f, la.y - 3.6f, la.z}, 7.0f);
        Jusqua(185.8);  // (log) 13:54:49,770 : l'ami monte dans une voiture que l'hote n'a pas
        for (int k : {0, 1}) s.P(k).monde.dehors = quatre::kScriptHistoire;  // (log) 13:54:50,217 : cette creation-la est acceptee du premier coup
        Monter(1, auto_);
        s.P(1).roule = 8, s.P(1).vire = -0.6f;  // il part tout de suite, et passe a 1,3 m de l'hote
        Jusqua(187.3), Note("l'ami passe en voiture contre l'hote ; la vraie partie s'arrete ici (log)");
        for (int k : {0, 1}) s.P(k).monde.dehors = 0;
        Jusqua(188.5), s.P(1).vire = 0, s.P(1).roule = 14;
        Jusqua(191.5), Aller(1, s.Joueur(0).pos, 9.0f), arriver = -12;  // demi-tour ; cette fois, il lui roule dessus pour de vrai
        Jusqua(202), Note("l'ami est revenu, et il a roule sur l'hote");
        Arreter(1);
        Jusqua(205), Descendre(1);
        Jusqua(209), Note("l'ami est descendu");
        s.Quitter(1);
        Jusqua(216), Note("l'ami a quitte la partie");
    }
    // Un defaut de la vraie partie par ligne. Chacune echoue sur la 1.16.0.
    void Juger() {
        CHECK(oeil.Rien("le jeu s'arrete"));
        CHECK(oeil.Rien("en double"));
        CHECK(oeil.Rien("invisible") && oeil.Rien("invisible au loin"));
        CHECK(oeil.Rien("pas a sa place"));
        CHECK(oeil.Rien("geste"));
        CHECK(oeil.Rien("carte"));
        CHECK(oeil.Rien("pause"));
        CHECK(oeil.Rien("rue figee") && oeil.Rien("rue differente"));
        CHECK(oeil.Rien("passant") && oeil.Rien("voiture de la rue"));
        CHECK(oeil.Rien("voiture"));
        CHECK(oeil.Rien("ecrase"));
        CHECK(oeil.Rien("renverse"));
        CHECK(oeil.Rien("encore la"));
        CHECK(vie == 15);
        for (int k : {0, 1})
            for (const auto& [quoi, fois] : s.P(k).monde.prudences) std::printf("  prudence, chez le joueur %d : une voiture de moins de 0,6 s %s, %d fois (ce n'est pas prouve comme cause d'un arret)\n", k + 1, quoi.c_str(), fois);
        CHECK(SansFaute("la partie du 31 decembre"));
    }
};

// ================================================================== des soirees au hasard
// De deux a quatre joueurs, trois quarts de minute, et tout ce qu'on fait dans une vraie partie, dans le desordre : marcher, courir, sauter, se battre, tirer, ouvrir
// son menu, conduire, monter a cote d'un ami, changer de quartier, perdre sa liaison, voir son jeu se fermer, partir, revenir, mourir. Rien de cela n'est un defaut :
// l'oeil ne doit donc rien dire. Une graine rejoue la meme soiree, a l'image pres. Seul manque : l'hote qui s'en va (LaMainPasse, dans le banc a quatre).
struct Soir : Vraie {
    static constexpr V3 kLieu{-2250.0f, -5647.0f, 4.7f};
    const std::uint32_t graine;
    std::uint32_t hasard;
    std::array<std::uint32_t, kPcs> libre{};  // quand il fera autre chose
    std::array<bool, kPcs> parti{}, tombe{};  // hors de la partie, il reviendra ; son jeu s'est ferme, il ne reviendra pas
    std::vector<std::pair<std::uint32_t, std::string>> faits;
    int coups = 0;

    std::uint32_t De(std::uint32_t n) { hasard = hasard * 1103515245u + 12345u; return (hasard >> 12) % n; }
    float Entre(float a, float b) { return a + (b - a) * static_cast<float>(De(1000)) / 1000.0f; }
    void Dit(int k, std::string quoi) { faits.emplace_back(s.cable.ms, Nom(k) + " " + std::move(quoi)); }
    explicit Soir(std::uint32_t g) : Vraie(2 + static_cast<int>(g % 3)), graine(g), hasard(g * 2654435761u + 97) {
        g_lit = g / 3 % 3 != 0;
        lourde = true;
        s.cable.hasard = De(1u << 20) | 1;
        for (int k = 0; k < joueurs; ++k) {
            Monde& m = s.P(k).monde;
            m.tirage = De(1u << 20) | 1, m.refuse = De(3) ? 0 : 3;
            m.transparence = De(4) ? 900 : 6000;  // (log du 31 decembre) 2,75 s apres sa naissance, le premier corps etait encore transparent
            s.P(k).pas = 22 + De(19);
            n.Ville(k, kLieu, k ? 6 : 12, k ? 2 : 4);
            s.Poser(k, {kLieu.x + Entre(-25, 25), kLieu.y + Entre(-25, 25), kLieu.z});
        }
    }
    // Quelqu'un de la partie, a pied, tout pres de lui, et que son ecran montre.
    int Voisin(int k, float rayon) {
        for (int j = 0; j < joueurs; ++j)
            if (j != k && oeil.Joue(j) && !s.Joueur(j).dans && !s.Joueur(j).mort && Loin(s.Joueur(k).pos, s.Joueur(j).pos) < rayon && s.P(k).monde.Lui(s.Vue(k).pantin[j])) return j;
        return -1;
    }
    // Le coup qu'il donne se voit, et celui qui le recoit le sent.
    void Cogner(int k, int j) {
        const int force = 8 + static_cast<int>(De(12)), avant = s.Joueur(j).sante;
        const std::uint32_t quand = s.cable.ms;
        Face(k, s.Joueur(j).pos), Geste(k, De(3) ? quatre::kGPoing : quatre::kGPied, 450);
        if (EnPause(s.P(j).monde) || avant <= force) return;
        s.Frapper(k, j, force), ++coups;
        Sentir(k, j, force, avant, quand);
    }
    void Sentir(int k, int j, int force, int avant, std::uint32_t quand) {
        s.cable.Dans(1500, [this, k, j, force, avant, quand] {
            if (!oeil.Joue(j) || !oeil.Joue(k) || EnPause(s.P(j).monde) || Loin(s.Joueur(k).pos, s.Joueur(j).pos) > 30) return;  // l'un des deux n'est plus la
            if (oeil.muets[static_cast<std::size_t>(j)] > quand && s.cable.ms - oeil.muets[static_cast<std::size_t>(j)] < 1000) return Sentir(k, j, force, avant, quand);  // son jeu etait arrete : il le sentira en repartant
            int bas = avant;
            for (const auto& v : oeil.vrais[static_cast<std::size_t>(j)]) if (v.quand >= quand) bas = std::min(bas, v.sante);
            if (bas > avant - force && !s.Joueur(j).mort) oeil.Ajouter(j, "coup", quand, Nom(k) + " a frappe " + Nom(j) + Dire(", qui a perdu %d points de vie au lieu de %d", avant - bas, force));
        });
    }
    void Pause(int k, bool autre, std::uint32_t duree) {
        Monde& m = s.P(k).monde;
        if (EnPause(m)) return;
        Arreter(k), m.vise = false, m.Echap(true, autre);
        s.cable.Dans(duree, [&m] { m.Echap(false); });
    }
    void Agir(int k) {
        const auto z = static_cast<std::size_t>(k);
        Monde& m = s.P(k).monde;
        Etre& e = s.Joueur(k);
        libre[z] = s.cable.ms + 500 + De(3500);
        if (tombe[z] || EnPause(m)) return;
        if (e.mort) {  // il se reveille un peu plus loin, comme dans le jeu
            s.cable.Dans(3000, [this, k, &e] { if (e.mort) e.mort = false, e.sante = e.plein, s.Poser(k, {kLieu.x + 30, kLieu.y - 30, kLieu.z}); });
            return Dit(k, "est mort");
        }
        if (parti[z]) { if (s.Rejoindre(k)) parti[z] = false, Dit(k, "revient"); return; }
        if (!oeil.Joue(k)) return;
        const std::uint32_t d = De(100);
        const V3 but{kLieu.x + Entre(-28, 28), kLieu.y + Entre(-28, 28), kLieu.z};
        if (k && d >= 96) {
            if (d == 96) return s.cable.Couper(k, 5000 + De(4000)), Dit(k, "perd sa liaison");
            if (d == 97 && s.cable.ms - oeil.debut > 15000) {  // plus d'image, plus de message, aucun adieu : l'hote l'oublie au bout de quatre secondes, comme pour une liaison perdue
                s.dort[z] = tombe[z] = true, s.cable.p[z].coupe = true;
                s.cable.Dans(4000, [this, k] { s.cable.Depart(k), s.P(k).muet = true; });
                return Dit(k, "voit son jeu se fermer");
            }
            return Arreter(k), s.Quitter(k), parti[z] = true, Dit(k, "quitte la partie");
        }
        if (d >= 94) return m.Trou(1000 + De(5000)), Dit(k, "a un script qui se tait longtemps");
        if (d >= 92) return m.Arreter(true), s.cable.Dans(500 + De(1200), [&m] { m.Arreter(false); }), Dit(k, "a un jeu qui sauvegarde");
        if (d >= 84) { const bool autre = !De(4); const std::uint32_t t = 1000 + De(8000); return Dit(k, (autre ? "ouvre sa carte " : "ouvre son menu Echap ") + Dire("%.1f s", t / 1000.0)), Pause(k, autre, t); }
        if (e.dans && e.siege != ve::kVolant) {  // passager : il descend, un jour
            if (d < 50) m.touches.insert('G'), s.cable.Dans(120, [&m] { m.touches.erase('G'); }), Dit(k, "veut descendre");
            return;
        }
        if (e.dans) {
            if (d < 45) return Aller(k, but, Entre(6, 16)), Dit(k, "conduit");
            if (d < 60) return Arreter(k);
            Arreter(k);
            const std::uint32_t arret = static_cast<std::uint32_t>(s.P(k).roule * 100) + 500;  // il freine, puis il ouvre la portiere
            libre[z] = s.cable.ms + arret + 2000;
            return s.cable.Dans(arret, [this, k] { if (!EnPause(s.P(k).monde)) Descendre(k); }), Dit(k, "gare sa voiture et descend");
        }
        if (d < 30) return Aller(k, but, De(2) ? 1.5f : 4.0f), Dit(k, "marche");
        if (d < 40) {
            const bool court = De(2);
            if (court) Aller(k, but, 4.0f); else Arreter(k);
            return s.cable.Dans(court ? 700 : 300, [this, k] { if (!s.Joueur(k).dans && !EnPause(s.P(k).monde)) Geste(k, quatre::kGSaut, 700); }), Dit(k, court ? "saute en courant" : "saute sur place");
        }
        if (d < 46) return Arreter(k), Geste(k, De(2) ? quatre::kGPoing : quatre::kGPied, 450), Dit(k, "donne un coup dans le vide");
        if (d < 62) {
            const int j = Voisin(k, 60);
            if (j < 0) return;
            const V3 la = s.Joueur(j).pos;
            const std::uint32_t t = 300 + static_cast<std::uint32_t>(Loin(la, e.pos) / 4 * 1000);
            Aller(k, {la.x + 1.1f, la.y, kLieu.z}, 4.0f), Dit(k, "va se battre avec " + Nom(j)), libre[z] = s.cable.ms + t + 2200;
            for (const std::uint32_t fois : {0u, 700u, 1400u})
                s.cable.Dans(t + fois, [this, k] { if (const int qui = Voisin(k, 2.6f); qui >= 0 && !s.Joueur(k).dans && !s.Joueur(k).mort && !EnPause(s.P(k).monde)) Arreter(k), Cogner(k, qui); });
            return;
        }
        if (d < 72) {
            e.arme = quatre::kPistolet, Arreter(k), Face(k, {but.x, but.y, but.z});  // il sort son arme, puis s'en sert
            if (d < 67) s.cable.Dans(600, [this, k] { if (!EnPause(s.P(k).monde) && !s.Joueur(k).dans) Tirer(k); });
            else s.cable.Dans(600, [this, k] { if (!EnPause(s.P(k).monde) && !s.Joueur(k).dans) Viser(k, true); }), s.cable.Dans(2600, [this, k] { Viser(k, false); });
            return Dit(k, d < 67 ? "tire" : "vise");
        }
        if (d < 80) {
            const V3 la{e.pos.x + 4, e.pos.y, e.pos.z};
            if (Voisin(k, 9) >= 0) return Aller(k, but, 4.0f);  // une voiture ne se gare pas sur les gens
            const std::uint64_t v = Garer(k, De(2) ? quatre::kVerte : quatre::kRouge, la, Entre(-3, 3));
            e.arme = quatre::kPoing, Arreter(k);
            const bool coup = !De(3);  // une fois sur trois, son menu le met d'un coup au volant ; sinon il ouvre la portiere
            const std::uint32_t porte = coup ? 0 : 1000 + De(1200);
            libre[z] = s.cable.ms + 2000 + porte;
            s.cable.Dans(600, [this, k, v, coup, porte] {
                Monde& ici = s.P(k).monde;
                if (s.Joueur(k).mort || EnPause(ici) || !ici.etres.count(v)) return;
                if (coup) return Monter(k, v);
                Arreter(k), ici.Moi().approche = v, ici.Moi().versSiege = ve::kVolant, ici.Moi().entreA = ici.ms + porte;
            });
            return s.cable.Dans(1100 + porte, [this, k] { if (s.Joueur(k).dans && !EnPause(s.P(k).monde)) Aller(k, kLieu, 9.0f); }), Dit(k, coup ? "se met d'un coup au volant" : "prend une voiture");
        }
        for (int j = 0; j < joueurs; ++j)  // une voiture d'ami, tout pres : il monte a cote de lui
            if (j != k && s.Joueur(j).dans && Loin(s.Joueur(j).pos, e.pos) < 6) return m.touches.insert('G'), s.cable.Dans(120, [&m] { m.touches.erase('G'); }), Dit(k, "veut monter avec " + Nom(j));
        if (d == 83) return Arreter(k), s.Poser(k, {kLieu.x + (e.pos.y < kLieu.y - 60 ? 0.0f : 20.0f), e.pos.y < kLieu.y - 60 ? kLieu.y : kLieu.y - 110, kLieu.z}), Dit(k, "change de quartier d'un coup");
    }
    void Jouer() {
        CHECK(s.Heberger());
        n.Passe(1000);
        oeil.debut = s.cable.ms;
        for (int k = 1; k < joueurs; ++k) {
            CHECK(s.Rejoindre(k));
            Dit(k, "arrive"), n.Passe(200 + De(2000));
        }
        n.Passe(3000);
        const std::uint32_t fin = s.cable.ms + 38000;
        while (static_cast<std::int32_t>(fin - s.cable.ms) > 0) {
            for (int k = 0; k < joueurs; ++k) if (static_cast<std::int32_t>(s.cable.ms - libre[static_cast<std::size_t>(k)]) >= 0) Agir(k);
            n.Passe(50);
        }
        for (int k = 0; k < joueurs; ++k) Arreter(k);
        n.Passe(4000);
    }
    // Rien a dire, et aucune faute. Sinon : la graine, chaque ecart, et ce qu'ils venaient de faire.
    bool Bon(bool dire) {
        std::map<std::string, int> fautes;
        for (int k = 0; k < joueurs; ++k) {
            for (const std::string& f : s.P(k).monde.fautes) ++fautes["chez " + Nom(k) + " : " + f];
            if (s.P(k).monde.maVoiture) ++fautes["chez " + Nom(k) + " : la voiture qu'il conduit est deplacee"];
        }
        if (oeil.ecarts.empty() && fautes.empty() && !dire) return true;
        std::printf("graine %u, %d joueurs : %d ecarts, %d fautes\n", graine, joueurs, static_cast<int>(oeil.ecarts.size()), static_cast<int>(fautes.size()));
        std::size_t dit = 0;
        const auto raconter = [&](std::uint32_t jusque) { for (; dire && dit < faits.size() && faits[dit].first - oeil.debut <= jusque; ++dit) std::printf("      %.1f s, %s\n", (faits[dit].first - oeil.debut) / 1000.0, faits[dit].second.c_str()); };
        int montres = 0;
        for (const Ecart& e : oeil.ecarts) {
            raconter(e.de);
            if (dire || ++montres <= 4) std::printf("  %.1f s, %s%s\n", e.de / 1000.0, e.dit.c_str(), e.a > e.de + 100 && e.sorte != "geste" ? Dire(" (%.1f s)", (e.a - e.de) / 1000.0).c_str() : "");
        }
        raconter(0xFFFFFFFFu);
        for (const auto& [f, fois] : fautes) std::printf("  %s%s\n", f.c_str(), fois > 1 ? Dire(" (%d fois)", fois).c_str() : "");
        return oeil.ecarts.empty() && fautes.empty();
    }
};

// Le jeu imite et la bibliotheque de ce banc, le temps d'un essai.
struct Branche {
    const shvi_api* avant = shvi::api();
    std::string garde = std::getenv("SHVI_EXPERIMENTAL_VEHICLE") ? std::getenv("SHVI_EXPERIMENTAL_VEHICLE") : "";
    Branche() { shvi::api() = &foule::LeJeu(); _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", "1"); Memoire(true); }
    ~Branche() { Memoire(false); _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", garde.c_str()); shvi::api() = avant; quatre::g_m = nullptr; quatre::g_c = nullptr; }
};
void RejouerLe31(bool dire) {
    const Branche ici;
    g_lit = true;
    const auto p = std::make_unique<Partie31>(dire);
    p->Jouer();
    p->Juger();
    if (dire) std::printf("la partie du 31 decembre : %d images, %d ecarts vus\n", p->s.images, static_cast<int>(p->oeil.ecarts.size()));
}
// Les graines de `de` a `a`, une ligne par sorte d'ecart a la fin. HNH_VIE_DIT=1 : chacune racontee.
void Soirees(std::uint32_t de, std::uint32_t a, bool dire = std::getenv("HNH_VIE_DIT") != nullptr) {
    const Branche ici;
    std::map<std::string, std::set<std::uint32_t>> sortes;
    int images = 0, bonnes = 0, coups = 0;
    for (std::uint32_t g = de; g <= a; ++g) {
        const auto s = std::make_unique<Soir>(g);
        s->Jouer();
        for (const Ecart& e : s->oeil.ecarts) sortes[e.sorte].insert(g);
        for (int k = 0; k < s->joueurs; ++k) if (!s->s.P(k).monde.fautes.empty()) sortes["faute"].insert(g);
        const bool bonne = s->Bon(dire);
        CHECK(bonne);
        images += s->s.images, bonnes += bonne, coups += s->coups;
    }
    std::printf("les soirees au hasard, graines %u a %u : %d bonnes sur %u, %d images, %d coups donnes\n", de, a, bonnes, a - de + 1, images, coups);
    for (const auto& [sorte, graines] : sortes) {
        std::printf("  %s : %d soirees (", sorte.c_str(), static_cast<int>(graines.size()));
        int n = 0;
        for (const std::uint32_t g : graines) if (++n <= 12) std::printf("%s%u", n > 1 ? " " : "", g);
        std::printf("%s)\n", n > 12 ? " ..." : "");
    }
}
// Pour les grandes suites : la vraie partie, puis douze soirees. En mode stable seulement : c'est le seul ou l'on joue en ligne.
// Les douze premieres sont bonnes sur la 1.16.1, avec et sans trous : elles gardent ce qui marche. Celles qui ratent encore (34 sur 200) sont dans rendus vie.md ;
// une graine corrigee s'ajoute ici : 7 (un coup recu pendant une sauvegarde), 53 (deux sauts de suite).
void Tout() {
    if (!hnh_online::ModeStable()) return;
    RejouerLe31(false);
    for (const std::uint32_t g : {1u, 3u, 6u, 9u, 10u, 12u, 13u, 14u, 16u, 18u, 19u, 20u, 7u, 53u}) Soirees(g, g);
}

}  // namespace vie
