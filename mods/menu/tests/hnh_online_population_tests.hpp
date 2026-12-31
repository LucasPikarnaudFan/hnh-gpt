// SPDX-License-Identifier: GPL-3.0-or-later
// 1.17 : une seule foule, la meme pour tous (hnh_online_population.hpp, hnh_online_rue.hpp). Le jeu et le cable du banc a quatre, la rue de la foule, et en
// plus ce que la vraie partie du 31 decembre (18:17 a 18:53) a montre et que ce banc pardonnait :
//   * le jeu de l'invite continue a creer, densites nulles ou pas, tant que rien ne ferme ce qui les fabrique (une voiture toutes les 90 ms) ;
//   * une vraie ville : cent passants et soixante voitures chez l'hote, pas trente et douze ;
//   * chaque PC a ses images par seconde, et la foule se juge comme on la voit : les memes gens, aux memes endroits, au meme instant.
// Les regles du jeu imite sont ecrites dans partage\faux-jeu-population.md. Rien ici ne lit la memoire neuve du menu : l'ancien code s'essaie tel quel.
#pragma once
#include <map>
#include <numeric>
#include "hnh_online_monde_tests.hpp"

namespace population {

inline bool Detail() { static const bool oui = std::getenv("HNH_DETAIL") != nullptr; return oui; }  // HNH_DETAIL=1 : dit qui manque, qui est en trop
namespace mo = hnh_online::monde;
namespace ve = hnh_online::vehicules;
using foule::Nuit;
using foule::Soiree;
using quatre::Etre;
using quatre::g_m;
using quatre::kPcs;
using quatre::Monde;
using quatre::Ref;
using quatre::V3;

// ================================================================== ce qui fabrique la foule, dans le jeu de chacun
struct Fabrique {
    std::array<float, 2> plafond{1, 1};                          // qui roulent, garees : ils restent jusqu'a ce qu'on ecrive autre chose
    struct Route { int script = 0; bool interdit = false; };
    std::vector<Route> routes;                                   // cinq au plus, une par script
    struct Boite { V3 a, b; int script = 0; };
    std::vector<Boite> boites;                                   // cinquante-six au plus
    bool bateaux = true, sourds = false;                         // sourds : ses garages n'ecoutent pas le plafond, il faut leur boite
    std::array<float, 4> densite{1, 1, 1, 1};                    // passants, scenes, qui roulent, garees : remises a un a chaque image
    int images = 0, histoire = 0;
    int gens = 0, autos = 0, garees = 0;                         // ce que ce jeu entretient autour de son joueur quand rien ne l'en empeche
    int nesP = 0, nesV = 0, purges = 0, posees = 0;              // combien il en a fait naitre ; combien de boites ont ete posees
    int miennes = 0;                                             // combien de fois la voiture ou je suis assis a ete poussee a ma place
    std::uint32_t gensA = 0, autosA = 0, gareesA = 0, fuiteA = 0, rangeA = 0, tirage = 12345;
    std::uint64_t suivant = 100000;
    std::uint32_t De(std::uint32_t n) { tirage = tirage * 1664525u + 1013904223u; return (tirage >> 8) % n; }
    float Part(float a, float b) { return a + (b - a) * static_cast<float>(De(10001)) / 10000.0f; }
    bool Interdite() const { return std::any_of(routes.begin(), routes.end(), [](const Route& r) { return r.interdit; }); }
    bool Fermee(const V3& p) const {
        return std::any_of(boites.begin(), boites.end(), [&p](const Boite& b) { return p.x >= b.a.x && p.x <= b.b.x && p.y >= b.a.y && p.y <= b.b.y && p.z >= b.a.z && p.z <= b.b.z; });
    }
    bool Rendue() const { return plafond[0] == 1 && plafond[1] == 1 && routes.empty() && boites.empty() && bateaux; }
};
std::map<const Monde*, Fabrique> g_fabriques;
Fabrique& LaFabrique() { return g_fabriques[g_m]; }

bool DeLaRue(const Monde& m, const foule::Rue& rue, std::uint64_t id, const Etre& e) {  // un passant ou une voiture de ce jeu-la : ni joueur, ni copie, ni mission
    const auto ame = rue.ames.find(id);
    return id != Monde::moi && id != 2 && !e.aNous && !(ame != rue.ames.end() && (ame->second.mission || ame->second.animal)) && m.etres.at(Monde::moi).dans != id;
}
void Purger(Monde& m, const foule::Rue& rue) {  // d'un coup, et sans regarder si le joueur vient d'en descendre : rien ne prouve qu'elle l'epargne
    std::vector<std::uint64_t> partent;
    for (const auto& [id, e] : m.etres) if (e.voiture && DeLaRue(m, rue, id, e)) partent.push_back(id);
    for (const std::uint64_t id : partent) {
        std::vector<std::uint64_t> avec;
        for (const auto& [qui, e] : m.etres) if (e.dans == id && !e.aNous) avec.push_back(qui);
        for (const std::uint64_t q : avec) m.Effacer(q);
        m.Effacer(id);
        ++g_fabriques[&m].purges;
    }
}
void Densite(const char* nom, std::initializer_list<int> qui, Monde& m, const std::uint64_t* a, std::uint64_t* r) {  // le plus petit de l'image gagne
    for (const int k : qui) { float& d = LaFabrique().densite[static_cast<std::size_t>(k)]; d = std::min(d, shvi_u2f(a[0])); }
    foule::Fonctions().at(shvi::sdk::EngineHash(nom))(m, a, r);
}
const std::unordered_map<std::uint64_t, quatre::Fait>& Fonctions() {
    static const std::unordered_map<std::uint64_t, quatre::Fait> f = [] {
        std::unordered_map<std::uint64_t, quatre::Fait> t;
        const auto n = [&t](const char* nom, quatre::Fait q) { t[shvi::sdk::EngineHash(nom)] = q; };
        n("SET_PED_DENSITY_MULTIPLIER_THIS_FRAME", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { Densite("SET_PED_DENSITY_MULTIPLIER_THIS_FRAME", {0}, m, a, r); });
        n("SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { Densite("SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME", {1}, m, a, r); });
        n("SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { Densite("SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", {2}, m, a, r); });
        n("SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { Densite("SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", {3}, m, a, r); });
        n("SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { Densite("SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", {2, 3}, m, a, r); });
        n("SET_AMBIENT_VEHICLE_RANGE_MULTIPLIER_THIS_FRAME", [](Monde&, const std::uint64_t* a, std::uint64_t*) { LaFabrique().plafond[0] = shvi_u2f(a[0]); });
        n("_0xE0650B81A99AC517", [](Monde&, const std::uint64_t* a, std::uint64_t*) { LaFabrique().plafond[1] = shvi_u2f(a[0]); });
        n("DISABLE_AMBIENT_ROAD_POPULATION", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            Fabrique& g = LaFabrique();
            if (!m.Droit()) return m.Faute("la route est fermee au nom d'un script qui ne possede rien");
            if (g.routes.size() >= 5 || std::any_of(g.routes.begin(), g.routes.end(), [&m](const auto& r) { return r.script == m.script; })) return;
            g.routes.push_back({m.script, (a[0] & 0xFF) != 0});
            if (a[0] & 0xFF) Purger(m, foule::LaRue());
        });
        n("ENABLE_AMBIENT_ROAD_POPULATION", [](Monde& m, const std::uint64_t*, std::uint64_t*) { std::erase_if(LaFabrique().routes, [&m](const auto& r) { return r.script == m.script; }); });
        n("SET_ALL_VEHICLE_GENERATORS_ACTIVE_IN_AREA", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            Fabrique& g = LaFabrique();
            if (!m.Droit()) return m.Faute("les garages sans script qui possede : lecture a l'adresse zero, le vrai jeu s'arrete");
            const V3 bas = quatre::Vec(a), haut = quatre::Vec(a + 2);
            if (!(bas.x < haut.x && bas.y < haut.y && bas.z < haut.z)) return m.Faute("une boite a l'envers");
            const auto pareille = [&](const Fabrique::Boite& b) { return ve::Long(ve::Moins(b.a, bas)) == 0 && ve::Long(ve::Moins(b.b, haut)) == 0; };
            if (a[4] & 0xFF) {
                if (!std::erase_if(g.boites, pareille)) m.Faute("une boite qui n'a jamais ete posee est rendue : le jeu en ajoute une");
            } else if (g.boites.size() >= 56) m.Faute("la table des boites est pleine");
            else g.boites.push_back({bas, haut, m.script}), ++g.posees;
        });
        n("SET_ALL_VEHICLE_GENERATORS_ACTIVE", [](Monde& m, const std::uint64_t*, std::uint64_t*) { m.Faute("tous les garages rallumes, ceux d'une mission aussi"); });
        // Une histoire finie : ses gens et ses voitures ne sont plus a personne (Monde::NouvelleHistoire), le menu ne peut plus ni les rendre ni les reprendre. Tant
        // qu'il ne les montre plus, ce sont des passants comme les autres.
        n("CLEAR_AREA", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            for (auto& [id, e] : m.etres) {
                if (!e.aNous || e.rendue || ve::Long(ve::Moins(e.pos, quatre::Vec(a))) > shvi_u2f(a[2]) + 0.5f) continue;
                const std::uint64_t lui = id;
                const bool copie = std::any_of(mo::M().copies.begin(), mo::M().copies.end(), [lui](const auto& c) { return c.second.etape != mo::Etape::kVue && c.second.r.lo == lui; });
                if (Detail()) std::printf("      [%u ms] chez %d, CLEAR_AREA sur n%llu : %s%s, script %d (histoire %d), ne depuis %u ms\n", m.ms, quatre::g_qui + 1, static_cast<unsigned long long>(id), e.voiture ? "voiture" : "personne", copie ? ", copie montree" : "", e.createur, m.histoire, m.ms - e.neeA);
                if (!copie && e.createur && e.createur != m.histoire) e.aNous = false;
            }
            foule::Fonctions().at(shvi::sdk::EngineHash("CLEAR_AREA"))(m, a, r);
        });
        n("SET_RANDOM_BOATS", [](Monde&, const std::uint64_t* a, std::uint64_t*) { LaFabrique().bateaux = (a[0] & 0xFF) != 0; });
        n("GET_FRAME_COUNT", [](Monde&, const std::uint64_t*, std::uint64_t* r) { r[0] = static_cast<std::uint64_t>(LaFabrique().images); });
        n("SET_PED_MOVE_RATE_OVERRIDE", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {  // au-dessus de 1,15 le jeu n'en tient aucun compte (VI:MP)
            if (shvi_u2f(a[2]) <= 1.1501f) quatre::Fonctions().at(shvi::sdk::EngineHash("SET_PED_MOVE_RATE_OVERRIDE"))(m, a, r);
        });
        return t;
    }();
    return f;
}
bool Pousse(std::uint64_t nom) {
    static const std::set<std::uint64_t> gestes{shvi::sdk::EngineHash("SET_ENTITY_VELOCITY"), shvi::sdk::EngineHash("SET_ENTITY_ROTATION"), shvi::sdk::EngineHash("SET_ENTITY_HEADING"), shvi::sdk::EngineHash("SET_ENTITY_COORDS_NO_OFFSET")};
    return gestes.count(nom) != 0;
}
void QuiPousse(Monde& m, std::uint64_t v) {  // HNH_DETAIL=1 : une voiture que le jeu conduit
    if (!m.etres.count(v) || !m.etres.at(v).voiture || !m.DuJeu(m.Assis(v, ve::kVolant))) return;
    const Etre& e = m.etres.at(v);
    std::printf("      [%u ms] chez %d, une voiture conduite par le jeu est poussee : n%llu%s%s, a %.0f m de moi\n", m.ms, quatre::g_qui + 1, static_cast<unsigned long long>(v), e.aNous ? ", nee du menu" : "", e.rendue ? ", rendue" : "", ve::Long(ve::Moins(e.pos, m.Moi().pos)));
}
decltype(shvi_api::native_call) g_avant = nullptr;
decltype(shvi_api::native_exists) g_connue = nullptr;
decltype(shvi_api::script_function_call) g_creer = nullptr;
const shvi_api& LeJeu() {
    static shvi_api jeu;
    jeu = foule::LeJeu();
    g_avant = jeu.native_call, g_connue = jeu.native_exists, g_creer = jeu.script_function_call;
    jeu.native_call = []() -> std::uint64_t* {
        if (Pousse(quatre::g_nom)) {
            Monde& m = *g_m;
            const std::uint64_t v = quatre::g_cases[0];
            if (v && v == m.Moi().dans && m.DuJeu(m.Assis(v, ve::kVolant))) ++LaFabrique().miennes;
            if (Detail()) QuiPousse(m, v);
        }
        const auto i = Fonctions().find(quatre::g_nom);
        if (i == Fonctions().end()) return g_avant();
        quatre::g_cases.resize(24);
        const std::vector<std::uint64_t> a(quatre::g_cases.begin(), quatre::g_cases.end());
        std::memset(quatre::g_rendu, 0, sizeof(quatre::g_rendu));
        ++g_m->appels;
        i->second(*g_m, a.data(), quatre::g_rendu);
        return quatre::g_rendu;
    };
    jeu.native_exists = [](std::uint64_t h) -> std::int32_t { return g_connue(h) || (Fonctions().count(h) && h != g_m->absente && !g_m->coupees.count(h)) ? 1 : 0; };
    // La case 10 : « cette hauteur est celle du sol », et le jeu y ajoute celle du bassin (lu par « corps » : 0x4bed6ff, 0x4bed743). Les joueurs sont a lui.
    jeu.script_function_call = [](std::uint32_t a, std::uint32_t b, const std::uint64_t* c, std::uint32_t d, std::uint64_t* rendu, std::uint32_t f) -> int {
        std::vector<std::uint64_t> mots(c, c + d);
        const bool joueur = std::find(std::begin(quatre::kModeles), std::end(quatre::kModeles), c[0]) != std::end(quatre::kModeles);
        if (b == 0x18247u && d == 13 && !joueur && (mots[10] & 0xFF)) mots[2] = shvi_f2u(shvi_u2f(c[2]) + 1.0f);
        return g_creer(a, b, mots.data(), d, rendu, f);
    };
    return jeu;
}

// ================================================================== la bibliotheque de la 1.17 : le budget commun, et ce que chacun montre (contrat, version 2)
struct Biblio {
    struct Poste { HnhBudget b{}; bool su = false, dit = false; std::vector<std::uint16_t> montre; int changes = 0; std::uint32_t parleA = 0; };
    std::array<Poste, kPcs> p{};
};
Biblio g_b;
bool Egal(const HnhBudget& a, const HnhBudget& b) { return a.pietons == b.pietons && a.roulent == b.roulent && a.garees == b.garees && a.betes == b.betes; }
void* Fonction(const char* nom) {
    const std::string n = nom;
    if (n == "hnh_online_dire_budget") return reinterpret_cast<void*>(+[](const HnhBudget* b) {
        foule::g_r->s->cable.Dans(80, [k = quatre::g_qui, b = *b] {
            if (!foule::g_r) return;
            Biblio::Poste& p = g_b.p[static_cast<std::size_t>(k)];
            const bool su = b.pietons || b.roulent || b.garees || b.betes;
            p.changes += su && p.su && !Egal(p.b, b);
            p.b = b, p.su = su, p.parleA = foule::g_r->s->cable.ms;
        });
    });
    if (n == "hnh_online_budget") return reinterpret_cast<void*>(+[](HnhBudget* commun) -> std::int32_t {
        const std::size_t k = static_cast<std::size_t>(quatre::g_qui);
        const auto& r = *foule::g_r;
        if (!g_b.p[k].su) return -1;
        *commun = g_b.p[k].b;
        int combien = 1;
        for (std::size_t j = 0; j < kPcs; ++j) {
            const auto& lui = g_b.p[j];
            if (j == k || !lui.su || !(r.s->cable.p[0].presents >> j & 1u) || r.maitre[j] != r.maitre[k] || r.s->cable.ms - lui.parleA > 3000) continue;
            ++combien;
            commun->pietons = std::min(commun->pietons, lui.b.pietons), commun->roulent = std::min(commun->roulent, lui.b.roulent);
            commun->garees = std::min(commun->garees, lui.b.garees), commun->betes = std::min(commun->betes, lui.b.betes);
        }
        return combien > 1 ? combien : 0;
    });
    if (n == "hnh_online_dire_montre") return reinterpret_cast<void*>(+[](const std::uint16_t* l, std::uint32_t c) -> std::int32_t {
        if (c > HNH_MONDE_LIRE) return g_m->Faute("trop d'entites montrees d'un coup"), -2;
        std::vector<std::uint16_t> v(l, l + c);
        std::sort(v.begin(), v.end());
        if (std::adjacent_find(v.begin(), v.end()) != v.end() || (c && !v.front())) return g_m->Faute("un numero montre deux fois, ou zero"), -2;
        foule::g_r->s->cable.Dans(80, [k = static_cast<std::size_t>(quatre::g_qui), v] { g_b.p[k].montre = v, g_b.p[k].dit = true; });
        return 0;
    });
    if (n == "hnh_online_montre") return reinterpret_cast<void*>(+[](std::uint32_t place, std::uint16_t* l, std::uint32_t au_plus) -> std::int32_t {
        if (place >= HNH_JOUEURS || static_cast<int>(place) == quatre::g_qui || foule::g_r->maitre[place] != static_cast<std::uint32_t>(quatre::g_qui) || !g_b.p[place].dit) return -1;
        const auto& v = g_b.p[place].montre;
        std::copy_n(v.begin(), std::min<std::size_t>(v.size(), au_plus), l);
        return static_cast<std::int32_t>(v.size());
    });
    return foule::Fonction(nom);
}

// « circulation » retire une voiture qui n'est plus a montrer ; sans sa rustine, elle reste dans la rue de l'ami, vide, et personne d'autre ne la voit. Son
// champ `rendues` dit si elle est la : l'essai devient alors plus severe tout seul.
template <class M> constexpr bool kAvecCirculation = requires(M& m) { m.rendues; };
constexpr bool kReuni = kAvecCirculation<mo::Memoire>;

// ================================================================== une ville, telle que le jeu l'entretient
struct Ecart {  // ce que l'invite voit, contre ce que voit l'hote au meme instant
    int vrais = 0, manquants = 0, trop = 0, pireTrop = 0, fois = 0, haut = 0, autrement = 0;  // autrement : l'un marche et l'autre pas
    float Manque() const { return vrais ? static_cast<float>(manquants) / static_cast<float>(vrais) : 0.0f; }
    float Trop() const { return fois ? static_cast<float>(trop) / static_cast<float>(fois) : 0.0f; }
    float Autrement() const { return vrais > manquants ? static_cast<float>(autrement) / static_cast<float>(vrais - manquants) : 0.0f; }
    int Vrais() const { return fois ? vrais / fois : 0; }
};
struct Ville : Nuit {
    Ville() {
        g_fabriques.clear();
        g_b = {};
        reseau.parJoueur = HNH_MONDE_LIRE;
        for (int k = 0; k < kPcs; ++k) {
            Monde& m = s.P(k).monde;
            m.rangement = 25000;  // rendu au jeu, un personnage reste, visible, et se promene (vie::Vrai)
            for (const std::uint64_t id : {10, 11, 12, 20, 21}) m.etres.erase(id);  // ce qui est gare la dans les quatre mondes : ici, chaque rue est la sienne
            s.P(k).partie.Brancher({[] { return true; }, [] { return true; }, Fonction});
            g_fabriques[&m].tirage = 777u + 1000u * static_cast<unsigned>(k);
        }
        s.apres = [this](int k) { Fabriquer(k); };
    }
    ~Ville() { s.apres = nullptr; g_fabriques.clear(); g_b = {}; }
    Fabrique& F(int k) { return g_fabriques[&s.P(k).monde]; }
    // Le banc a quatre compte toute voiture conduite par le jeu. Ici, un conducteur trop loin est rendu au jeu et reste dans sa copie, qui suit toujours la vraie
    // (circulation) : seule compte celle ou je suis assis.
    bool Fautes(const char* ou) {
        for (int k = 0; k < kPcs; ++k) s.P(k).monde.maVoiture = std::exchange(F(k).miennes, 0);
        return s.Fautes(ou);
    }
    V3 Moi(int k) { return s.Joueur(k).pos; }
    V3 Allure(int k) { return s.Joueur(k).dans ? s.P(k).monde.etres[s.Joueur(k).dans].vit : V3{}; }

    void UnPassant(int k, const V3& p) {
        Fabrique& f = F(k);
        const float a = f.Part(0, 6.28f), d = f.Part(14, 30);
        const std::uint32_t sorte = f.De(6);
        Quartier::Gens(k, f.suivant++, foule::Passant(static_cast<int>(f.De(5))), p, {p.x + std::cos(a) * d, p.y + std::sin(a) * d, p.z}, sorte == 5 ? 0.0f : sorte == 4 ? 2.0f : 1.0f);
        ++f.nesP;
    }
    void UneVoiture(int k, const V3& p, float cap, float roule) {
        Fabrique& f = F(k);
        const std::uint64_t id = f.suivant++;
        Auto(k, id, 0xC0DE0000ull + f.De(9), p, cap, roule, 0, roule > 0 ? f.suivant++ : 0);
        ++f.nesV;
    }
    bool Libre(int k, const V3& p, float marge) {
        for (const auto& [id, e] : s.P(k).monde.etres) if (!e.dans && ve::Long(ve::Moins(e.pos, p)) < marge) return false;
        return true;
    }
    // Les places de stationnement sont a la carte : les memes chez tous. Trente metres de l'une a l'autre.
    template <class Fx> void Places(const V3& c, float rayon, Fx&& fx) {
        const int n = static_cast<int>(rayon / 30) + 1, x0 = static_cast<int>(std::floor(c.x / 30)), y0 = static_cast<int>(std::floor(c.y / 30));
        for (int i = -n; i <= n; ++i)
            for (int j = -n; j <= n; ++j) {
                const std::uint32_t h = static_cast<std::uint32_t>(x0 + i) * 73856093u ^ static_cast<std::uint32_t>(y0 + j) * 19349663u;
                const V3 p{static_cast<float>(x0 + i) * 30 + 5 + static_cast<float>(h % 17), static_cast<float>(y0 + j) * 30 + 5 + static_cast<float>(h / 17 % 17), c.z};
                if (ve::Long(ve::Moins(p, c)) < rayon) fx(p, static_cast<float>(h % 628) / 100.0f);
            }
    }
    // Sa rue, deja pleine : ce jeu tourne depuis un moment.
    void Peupler(int k, int gens, int autos, int garees) {
        Fabrique& f = F(k);
        f.gens = gens, f.autos = autos, f.garees = garees;
        const V3 moi = Moi(k);
        for (int i = 0; i < gens; ++i) {
            const float a = f.Part(0, 6.28f), d = 9 + 116 * std::sqrt(f.Part(0, 1));
            UnPassant(k, {moi.x + std::cos(a) * d, moi.y + std::sin(a) * d, moi.z});
        }
        for (int i = 0; i < autos; ++i) Circuler(k, 25, 205);
        int places = 0;
        Places(moi, 110, [&](const V3& p, float cap) { if (places < garees && ve::Long(ve::Moins(p, moi)) > 9 && Libre(k, p, 6)) UneVoiture(k, p, cap, 0), ++places; });
        f.nesP = f.nesV = 0;
    }
    void Circuler(int k, float de, float a) {  // elle traverse le quartier
        Fabrique& f = F(k);
        const V3 moi = Moi(k), v = Allure(k);
        float angle = f.Part(0, 6.28f);
        if (ve::Long(v) > 8 && f.De(10) < 7) angle = std::atan2(v.y, v.x) + f.Part(-0.6f, 0.6f);
        const float d = f.Part(de, a);
        const V3 p{moi.x + std::cos(angle) * d, moi.y + std::sin(angle) * d, moi.z}, vers{moi.x + f.Part(-60, 60), moi.y + f.Part(-60, 60), moi.z};
        if (Libre(k, p, 9)) UneVoiture(k, p, std::atan2(-(vers.x - p.x), vers.y - p.y), f.Part(7, 13));
    }
    // Une image du jeu de ce PC : le menu vient d'y ecrire ce qu'il voulait.
    void Fabriquer(int k) {
        Monde& m = s.P(k).monde;
        Fabrique& f = F(k);
        ++f.images;
        if (f.histoire != m.histoire) {  // une histoire finit : ses inscriptions partent avec elle
            if (f.histoire) std::erase_if(f.routes, [&f](const auto& r) { return r.script == f.histoire; }), std::erase_if(f.boites, [&f](const auto& b) { return b.script == f.histoire; });
            f.histoire = m.histoire;
        }
        const std::array<float, 4> d = f.densite;
        f.densite = {1, 1, 1, 1};
        if (m.arret || !(f.gens || f.autos || f.garees)) return;
        const V3 moi = Moi(k);
        const foule::Rue& rue = R(k);
        if (m.ms - f.rangeA >= 500) {  // trop loin : le jeu les range
            f.rangeA = m.ms;
            std::vector<std::uint64_t> partent;
            for (const auto& [id, e] : m.etres) if (!e.dans && DeLaRue(m, rue, id, e) && ve::Long(ve::Moins(e.pos, moi)) > (e.voiture ? 250.0f : 145.0f)) partent.push_back(id);
            for (const std::uint64_t id : partent) {
                std::vector<std::uint64_t> avec;
                for (const auto& [qui, e] : m.etres) if (e.dans == id) avec.push_back(qui);
                if (std::any_of(avec.begin(), avec.end(), [&](std::uint64_t q) { return m.etres[q].aNous; })) continue;
                for (const std::uint64_t q : avec) m.Effacer(q);
                m.Effacer(id);
            }
        }
        const auto combien = [&](bool voitures, bool garees) {
            int n = 0;
            for (const auto& [id, e] : m.etres) n += e.voiture == voitures && !e.dans && DeLaRue(m, rue, id, e) && (!voitures || garees == !m.Assis(id, ve::kVolant));
            return n;
        };
        if (m.ms - f.gensA >= 120) {
            f.gensA = m.ms;
            const float part = 0.6f * d[0] + 0.4f * d[1];
            // Meme tout a zero, il en vient encore un de temps en temps : VI:MP en compte de 22 a 39 apres avoir tout ferme.
            const bool fuite = part <= 0 && m.ms - f.fuiteA >= 8000;
            if (fuite) f.fuiteA = m.ms;
            if (fuite || combien(false, false) < static_cast<int>(static_cast<float>(f.gens) * part)) {
                const V3 v = Allure(k);
                float a = f.Part(0, 6.28f);
                if (ve::Long(v) > 8 && f.De(10) < 7) a = std::atan2(v.y, v.x) + f.Part(-0.7f, 0.7f);
                const float loin = f.Part(45, 125);
                const V3 p{moi.x + std::cos(a) * loin, moi.y + std::sin(a) * loin, moi.z};
                if (loin > 85 || !foule::Vu(m, p)) UnPassant(k, p);
            }
        }
        if (m.ms - f.autosA >= 90) {
            f.autosA = m.ms;
            // Densites nulles : il en refait quand meme, huit au moins, tant que rien d'autre ne l'en empeche. C'est ce qu'a vecu l'ami.
            const int voulues = f.Interdite() || f.plafond[0] <= 0 ? 0 : std::max(8, static_cast<int>(static_cast<float>(f.autos) * std::min(d[2], f.plafond[0])));
            if (combien(true, false) < std::min(voulues, f.autos)) Circuler(k, 100, 205);
        }
        if (m.ms - f.gareesA >= 250) {
            f.gareesA = m.ms;
            const int voulues = f.plafond[1] <= 0 && !f.sourds ? 0 : std::max(6, static_cast<int>(static_cast<float>(f.garees) * std::min(d[3], f.plafond[1])));
            if (combien(true, true) < std::min(voulues, f.garees)) {
                std::vector<std::pair<V3, float>> la;
                Places(moi, 110, [&](const V3& p, float cap) { if (const float x = ve::Long(ve::Moins(p, moi)); x > 25 && (x > 70 || !foule::Vu(m, p)) && !f.Fermee(p)) la.emplace_back(p, cap); });
                if (!la.empty()) if (const auto [p, cap] = la[f.De(static_cast<std::uint32_t>(la.size()))]; Libre(k, p, 6)) UneVoiture(k, p, cap, 0);
            }
        }
    }

    void Debut(std::initializer_list<int> invites, std::array<std::uint32_t, kPcs> pas, std::uint32_t apres) {
        for (int k = 0; k < kPcs; ++k) {
            s.P(k).pas = pas[static_cast<std::size_t>(k)];
            s.dort[static_cast<std::size_t>(k)] = k && std::find(invites.begin(), invites.end(), k) == invites.end();
        }
        CHECK(s.Heberger());
        Passe(4000);
        for (const int k : invites) { CHECK(s.Rejoindre(k)); Passe(300); }
        Passe(apres);
    }
    // Tout ce qui se voit autour de l'invite k : ce que l'hote a, et ce que lui a. Au meme instant, a la meme place, le meme modele : le meme.
    void Regarder(int k, bool voitures, float rayon, Ecart& x) {
        const auto liste = [&](int q) {
            std::vector<const Etre*> l;
            const auto& vue = s.Vue(q);
            for (const auto& [id, e] : s.P(q).monde.etres) {
                if (id == Monde::moi || id == 2 || e.voiture != voitures || e.dans || e.mort) continue;
                const std::uint64_t lui = id;
                const auto est = [lui](const Ref& r) { return r.lo == lui; };
                if (std::any_of(std::begin(vue.pantin), std::end(vue.pantin), est) || std::any_of(std::begin(vue.vehicule), std::end(vue.vehicule), est)) continue;
                if (std::find(std::begin(quatre::kModeles), std::end(quatre::kModeles), e.modele) != std::end(quatre::kModeles)) continue;
                if (const auto ame = R(q).ames.find(id); ame != R(q).ames.end() && (ame->second.mission || ame->second.animal)) continue;
                l.push_back(&e);
            }
            return l;
        };
        const auto chez = liste(0), ici = liste(k);
        const V3 moi = Moi(k);
        const auto seuls = [&](int q, const std::vector<const Etre*>& a, const std::vector<const Etre*>& b, int* combien) {  // combien de `a`, pres de lui, n'ont personne dans `b`
            std::set<const Etre*> pris;
            int n = 0;
            for (const Etre* e : a) {
                if (ve::Long(ve::Moins(e->pos, moi)) > rayon) continue;
                if (combien) ++*combien;
                const Etre* mieux = nullptr;
                float d = voitures ? 3 + 0.5f * ve::Long(e->vit) : 3.0f;
                for (const Etre* o : b)
                    if (o->modele == e->modele && !pris.count(o))
                        if (const float l = std::hypot(o->pos.x - e->pos.x, o->pos.y - e->pos.y); l < d) d = l, mieux = o;
                if (!mieux) {
                    ++n;
                    if (Detail()) Raconter(q, combien ? "manque" : "en trop", e, b);
                    continue;
                }
                pris.insert(mieux);
                x.haut += combien && std::fabs(mieux->pos.z - e->pos.z) > 0.5f;
                x.autrement += combien && !voitures && (ve::Long(e->vit) > 0.3f) != (ve::Long(mieux->vit) > 0.3f);
            }
            return n;
        };
        int vrais = 0;
        const int manquent = seuls(0, chez, ici, &vrais), enTrop = seuls(k, ici, chez, nullptr);
        x.vrais += vrais, x.manquants += manquent, x.trop += enTrop, x.pireTrop = std::max(x.pireTrop, enTrop), ++x.fois;
    }
    void Raconter(int k, const char* quoi, const Etre* e, const std::vector<const Etre*>& autres) {
        const Monde& m = s.P(k).monde;
        std::uint64_t id = 0;
        for (const auto& [i, x] : m.etres) if (&x == e) id = i;
        float d = 1e9f;
        for (const Etre* o : autres) if (o->modele == e->modele) d = std::min(d, ve::Long(ve::Moins(o->pos, e->pos)));
        std::string suite;
        if (k) {
            for (const auto& [cle, c] : s.P(k).foule.copies)
                if (c.r.lo == id && c.etape != mo::Etape::kVue) {
                    char b[160];
                    std::snprintf(b, sizeof(b), " ; copie %s depuis %u ms, a %.1f m de la place dite, nee depuis %u ms", c.decrite ? "decrite" : "plus decrite", m.ms - c.vueA.a, ve::Long(ve::Moins(e->pos, {c.e.pos[0], c.e.pos[1], c.e.pos[2]})), m.ms - c.neeA.a);
                    suite = b;
                }
            if (suite.empty()) suite = " ; plus une copie";
        }
        const auto suivie = std::find_if(s.P(k).foule.suivies.begin(), s.P(k).foule.suivies.end(), [id](const auto& i) { return i.second.r.lo == id; });
        const bool su = suivie != s.P(k).foule.suivies.end();
        std::printf("      [%u ms] chez %d, %s : n%llu, %s%s%s%s, %.0f m de l'invite, %.1f m/s ; son pareil le plus proche a %.1f m%s\n", m.ms, k + 1, quoi, static_cast<unsigned long long>(id), e->voiture ? "voiture" : "passant", e->aNous ? ", nee du menu" : "",
                    e->rendue ? ", rendue" : "", e->voiture && m.Assis(id, ve::kVolant) ? ", conduite" : "", ve::Long(ve::Moins(e->pos, Moi(k ? k : 1))), ve::Long(e->vit), d, k ? suite.c_str() : !su ? " ; pas suivie" : suivie->second.enListe ? " ; decrite" : " ; pas decrite");
    }
    int Voit(int k, bool voitures, float rayon) const { return voitures ? Autos(k, rayon) : Nuit::Gens(k, rayon); }
};
void Dire(const char* qui, const Ecart& gens, const Ecart& autos) {
    std::printf("    %s : passants manquants %.0f %% (sur %d), en trop %.1f (pire %d), trop hauts %d, qui font autre chose %.0f %% ; voitures manquantes %.0f %% (sur %d), en trop %.1f (pire %d)\n", qui, 100 * gens.Manque(), gens.Vrais(), gens.Trop(), gens.pireTrop,
                gens.haut, 100 * gens.Autrement(), 100 * autos.Manque(), autos.Vrais(), autos.Trop(), autos.pireTrop);
}

// ================================================================== 1. l'invite ne cree plus rien, et retrouve sa rue
void LaSource() {
    Ville n;
    Soiree& s = n.s;
    n.Peupler(0, 60, 25, 16);
    n.Peupler(1, 60, 25, 16);
    s.P(0).tourne = 0.3f, s.P(1).tourne = 0.7f;
    Monde& moi = s.P(1).monde;
    const bool trous = moi.passage != quatre::Passage::kOuvert;
    n.Auto(1, 50, quatre::kTaxi, {97, 84, 30}, 0, 0, 0);  // la voiture avec laquelle il est venu : elle reste
    n.Gens(1, 51, quatre::kPassant, {90, 70, 30}, {90, 70, 30}, 0).mission = true;
    n.Auto(1, 52, quatre::kVerte, {80, 60, 30}, 0, 0, 0).mission = true;
    foule::g_derniere = 50;
    n.Debut({1}, {14, 20, 16, 16}, 25000);
    const int avantV = n.F(1).nesV, avantP = n.F(1).nesP;
    n.Passe(30000);
    const int nesV = n.F(1).nesV - avantV, nesP = n.F(1).nesP - avantP;
    std::printf("  la source : en 30 s, le jeu de l'invite a cree %d voitures et %d passants que personne d'autre ne voit\n", nesV, nesP);
    CHECK(nesV == 0);
    CHECK(nesP <= (trous ? 40 : 6));                                  // la fuite du jeu ; pendant un silence du script, ses densites reviennent a un
    CHECK(moi.etres.count(50) && moi.etres.count(51) && moi.etres.count(52));
    CHECK(n.F(0).routes.empty() && n.F(0).boites.empty() && !n.F(0).posees && !n.F(1).posees);  // les plafonds suffisent : aucune boite
    CHECK(n.Fautes("la source"));

    // Une mission : le jeu retrouve ses reglages, et rien n'est retire.
    bool mission = true;
    s.P(1).partie.mission = [&mission](const Ref&) { return mission; };
    n.Passe(2500);
    const int coupes = n.R(1).coupes;
    n.Passe(8000);
    std::printf("  une mission : %s ; %d retraits pendant ce temps\n", n.F(1).Rendue() ? "tout est rendu au jeu" : "le jeu reste ferme", n.R(1).coupes - coupes);
    CHECK(n.F(1).Rendue() && n.R(1).coupes == coupes);
    mission = false;
    n.Passe(20000);
    s.P(1).partie.mission = nullptr;

    // Il s'eloigne : sa rue lui revient.
    s.Poser(1, {100, 400, 30});
    n.Passe(20000);
    std::printf("  au loin : %s ; %d passants et %d voitures autour de lui\n", n.F(1).Rendue() ? "tout est rendu au jeu" : "le jeu reste ferme", n.Voit(1, false, 130), n.Voit(1, true, 220));
    CHECK(n.F(1).Rendue() && n.Voit(1, false, 130) >= 35 && n.Voit(1, true, 220) >= 20);
    s.Poser(1, {103, 90, 30});
    n.Passe(20000);
    s.Quitter(1);
    n.Passe(20000);
    std::printf("  la partie finie : %s ; %d passants et %d voitures autour de lui\n", n.F(1).Rendue() ? "tout est rendu au jeu" : "le jeu reste ferme", n.Voit(1, false, 130), n.Voit(1, true, 220));
    CHECK(n.F(1).Rendue() && n.F(0).Rendue() && n.Voit(1, false, 130) >= 35 && n.Voit(1, true, 220) >= 20);
    CHECK(moi.etres.count(51) && moi.etres.count(52));
    CHECK(n.Vide(1, "la source") && n.Fautes("la source, a la fin"));
    foule::g_derniere = 0;
}

// ================================================================== 2. ce qui n'est pas encore prouve en jeu : eteint, et garde quand on l'allume
// Un jeu dont les garages n'ecoutent pas le plafond. La boite les ferme ; sans script qui possede, elle arrete le vrai jeu : ici, c'est une faute.
void LaGarde() {
    const auto deux = [](Ville& n, quatre::Passage passage) {
        n.Peupler(0, 30, 12, 12);
        n.Peupler(1, 30, 12, 20);
        n.F(1).sourds = true;
        n.s.P(1).tourne = 0.7f;
        n.s.P(1).monde.passage = passage;
    };
    {   // sans reglage : rien de plus que les plafonds, meme si des voitures naissent encore
        Ville n;
        deux(n, quatre::Passage::kOuvert);
        n.Debut({1}, {14, 20, 16, 16}, 30000);
        const int coupes = n.R(1).coupes;
        n.Passe(10000);
        std::printf("  sans reglage : %d boite, %zu route, %d voitures nees malgre les plafonds ; %d coupees en 10 s\n", n.F(1).posees, n.F(1).routes.size(), n.F(1).nesV, n.R(1).coupes - coupes);
        CHECK(!n.F(1).posees && n.F(1).routes.empty() && n.F(1).nesV > 5 && n.Fautes("sans reglage"));
        CHECK(n.R(1).coupes - coupes <= 30);                          // le PC de l'ami en coupait une toutes les 113 ms, sans fin
    }
    _putenv_s("HNH_GARAGES", "1");
    {
        Ville n;
        Soiree& s = n.s;
        deux(n, quatre::Passage::kTrous);
        Monde& moi = s.P(1).monde;
        n.Debut({1}, {14, 20, 16, 16}, 6000);
        moi.Trou(9000);                                               // l'histoire se tait juste quand il faudrait fermer
        n.Passe(8500);
        const int pendant = n.F(1).posees;
        n.Passe(25000);
        const int avant = n.F(1).nesV;
        n.Passe(15000);
        std::printf("  la garde : %d boite posee sans droit, %d ensuite ; %d voitures creees en 15 s\n", pendant, n.F(1).posees, n.F(1).nesV - avant);
        CHECK(!pendant && n.F(1).posees >= 1 && n.F(1).boites.size() == 1 && n.F(1).nesV == avant && n.F(1).routes.empty());
        // Une autre histoire commence : ce qui etait ferme au nom de la premiere se rouvre tout seul, et se referme au nom de la nouvelle.
        moi.NouvelleHistoire();
        n.Passe(5000);
        const int apres = n.F(1).nesV;
        n.Passe(10000);
        CHECK(n.F(1).boites.size() == 1 && n.F(1).nesV == apres);
        // Ils traversent la ville : une seule boite, toujours autour de lui.
        for (int k = 1; k <= 6; ++k) for (int q : {0, 1}) s.Poser(q, {100 + 3 * static_cast<float>(q), 90 + 80 * static_cast<float>(k), 30}), n.Passe(1500);
        CHECK(n.F(1).boites.size() == 1 && n.F(1).Fermee(n.Moi(1)));
        // La partie se coupe pendant un silence : tout est rendu des que le script du moment en a le droit, et pas avant.
        moi.Trou(4000);
        n.Passe(300);
        s.Quitter(1);
        n.Passe(2000);
        const bool encore = !n.F(1).boites.empty();
        n.Passe(12000);
        std::printf("  la fin pendant un silence : %s, puis %s\n", encore ? "la boite attend" : "la boite est deja partie", n.F(1).Rendue() ? "tout est rendu au jeu" : "le jeu reste ferme");
        CHECK(encore && n.F(1).Rendue());
        CHECK(n.Fautes("la garde des garages"));
    }
    {   // un noyau qui ne sait pas dire si le script possede : jamais de boite, meme allumee
        Ville n;
        deux(n, quatre::Passage::kOuvert);
        n.s.P(1).monde.absentes.insert(shvi::sdk::EngineHash("HNH_SCRIPT_PEUT"));
        n.Debut({1}, {14, 20, 16, 16}, 35000);
        std::printf("  un noyau muet : %d boite, %zu route\n", n.F(1).posees, n.F(1).routes.size());
        CHECK(!n.F(1).posees && n.F(1).routes.empty() && n.Fautes("un noyau muet"));
    }
    _putenv_s("HNH_GARAGES", "");
    _putenv_s("HNH_ROUTE", "1");
    for (const bool loin : {false, true}) {  // la purge : jamais tant que la voiture ou il est venu est dans les parages
        Ville n;
        deux(n, quatre::Passage::kOuvert);
        Monde& moi = n.s.P(1).monde;
        n.Auto(1, 50, quatre::kTaxi, loin ? V3{100, 480, 30} : V3{97, 84, 30}, 0, 0, 0).mission = false;
        foule::g_derniere = 50;
        n.R(1).ames[50].mission = loin;                               // au loin, le jeu imite l'aurait rangee : elle est gardee par une mission
        n.Debut({1}, {14, 20, 16, 16}, 35000);
        std::printf("  la route, sa voiture %s : %zu fermee, %d voitures purgees, la sienne %s\n", loin ? "au loin" : "tout pres", n.F(1).routes.size(), n.F(1).purges, moi.etres.count(50) ? "est la" : "a disparu");
        CHECK(n.F(1).routes.size() == (loin ? 1u : 0u) && moi.etres.count(50));
        n.s.Quitter(1);
        n.Passe(3000);
        CHECK(n.F(1).Rendue() && n.Fautes("la route"));
        foule::g_derniere = 0;
    }
    _putenv_s("HNH_ROUTE", "");
}

// ================================================================== 3. trois PC, 60, 45 et 25 images par seconde : la meme rue
void LaMemeRue() {
    Ville n;
    Soiree& s = n.s;
    for (int k = 0; k < 3; ++k) n.Peupler(k, 100, 40, 24), s.P(k).tourne = 0.3f + 0.2f * static_cast<float>(k);
    n.Debut({1, 2}, {14, 20, 38, 16}, 45000);
    Ecart gens[2], autos[2];
    int decrits = 0, chezLui = 0, autour = 1000, appels[3], images[3];
    for (int k = 0; k < 3; ++k) appels[k] = s.P(k).monde.appels, images[k] = n.F(k).images;
    for (int t = 0; t < 40; ++t) {
        n.Passe(1000);
        for (int k : {1, 2}) n.Regarder(k, false, 58, gens[k - 1]), n.Regarder(k, true, 105, autos[k - 1]);
        decrits = std::max(decrits, n.reseau.decrits);
        chezLui = std::max(chezLui, n.Voit(0, false, 58));
        autour = std::min(autour, n.Voit(0, false, 58));
    }
    if (Detail()) for (int k : {0, 1, 2}) for (const std::string& l : s.P(k).monde.journal) if (l.find("hnh_foule1170") != std::string::npos || l.find("hnh_population1170") != std::string::npos) std::printf("      chez %d : %s\n", k + 1, l.c_str());
    std::printf("  la meme rue : l'hote decrit %d entites au plus, et voit de %d a %d passants a moins de 58 m\n", decrits, autour, chezLui);
    std::printf("    appels au jeu par image : %d chez l'hote, %d et %d chez les amis\n", (s.P(0).monde.appels - appels[0]) / (n.F(0).images - images[0]), (s.P(1).monde.appels - appels[1]) / (n.F(1).images - images[1]),
                (s.P(2).monde.appels - appels[2]) / (n.F(2).images - images[2]));
    Dire("chez l'ami a 45 images/s", gens[0], autos[0]);
    Dire("chez l'ami a 25 images/s", gens[1], autos[1]);
    for (int k : {0, 1}) {
        CHECK(gens[k].Manque() <= 0.10f && gens[k].Trop() <= 1.0f && gens[k].pireTrop <= 3);
        CHECK(autos[k].Manque() <= 0.15f && autos[k].Trop() <= (kReuni ? 1.0f : 2.0f) && autos[k].pireTrop <= (kReuni ? 3 : 6));
        CHECK(gens[k].haut == 0 && gens[k].Autrement() <= 0.10f);     // personne ne flotte un metre au-dessus de la rue ; qui marche ici marche la-bas
    }
    CHECK(decrits <= 16 + 8 + 10 + 2);                                // la taille du plus petit PC
    CHECK(autour >= 5);                                               // et une rue vivante quand meme
    CHECK(n.F(0).routes.empty() && n.F(0).boites.empty());
    CHECK(n.Fautes("la meme rue"));
    // L'un court, un autre tombe, le troisieme a peur, le quatrieme meurt chez l'hote : chez les deux amis aussi.
    Monde& hote = s.P(0).monde;
    struct Lui { std::uint64_t vrai, copie[2]; };
    std::vector<Lui> eux;
    for (const auto& [cle, v] : s.P(0).foule.suivies) {
        if (v.voiture || !v.enListe || eux.size() == 4 || !hote.etres.count(v.r.lo) || hote.etres[v.r.lo].dans || ve::Long(ve::Moins(hote.etres[v.r.lo].pos, n.Moi(0))) > 45) continue;
        Lui lui{v.r.lo, {}};
        for (int k : {1, 2})
            if (const auto i = s.P(k).foule.copies.find(v.e.numero); i != s.P(k).foule.copies.end() && i->second.etape == mo::Etape::kLa) lui.copie[k - 1] = i->second.r.lo;
        if (lui.copie[0] && lui.copie[1]) eux.push_back(lui);
    }
    CHECK(eux.size() == 4);
    if (eux.size() == 4) {
        foule::Ame& coureur = n.R(0).ames[eux[0].vrai];
        coureur.allure = 3, coureur.a = hote.etres[eux[0].vrai].pos, coureur.b = ve::Plus(coureur.a, {30, 0, 0}), coureur.pauseA = 0;
        hote.etres[eux[0].vrai].va = false;                           // il repart, en courant
        hote.etres[eux[1].vrai].va = false, n.R(0).ames[eux[1].vrai].solA = hote.ms + 1500;
        hote.etres[eux[2].vrai].va = false, n.R(0).ames[eux[2].vrai].peur = true;
        hote.etres[eux[3].vrai].sante = 0, hote.etres[eux[3].vrai].mort = true;
        bool court[2] = {}, tombe[2] = {};
        for (int t = 0; t < 30; ++t) {
            n.Passe(100);
            for (int k : {0, 1}) court[k] |= ve::Long(s.P(k + 1).monde.etres[eux[0].copie[k]].vit) > 2, tombe[k] |= n.R(k + 1).ames[eux[1].copie[k]].solA != 0;
        }
        for (int k : {0, 1}) {
            const bool peur = n.R(k + 1).ames[eux[2].copie[k]].mains, mort = s.P(k + 1).monde.etres[eux[3].copie[k]].mort;
            std::printf("    chez l'ami %d : il court %s, il tombe %s, il a peur %s, il meurt %s\n", k + 1, court[k] ? "oui" : "NON", tombe[k] ? "oui" : "NON", peur ? "oui" : "NON", mort ? "oui" : "NON");
            CHECK(court[k] && tombe[k] && peur && mort);
        }
    }
    // Ils s'en vont : l'hote retrouve sa ville.
    for (int k : {2, 1}) s.Quitter(k);
    n.Passe(25000);
    std::printf("    seul de nouveau, l'hote a %d passants et %d voitures\n", n.Voit(0, false, 130), n.Voit(0, true, 220));
    CHECK(n.F(0).Rendue() && n.F(1).Rendue() && n.F(2).Rendue() && n.Voit(0, false, 130) >= 70 && n.Voit(0, true, 220) >= 40);
    CHECK(n.Vide(1, "la meme rue") && n.Vide(2, "la meme rue") && n.Fautes("la meme rue, a la fin"));
}

// ================================================================== 4. a cent kilometres a l'heure
void Vite() {
    Ville n;
    Soiree& s = n.s;
    for (int k : {0, 1}) {
        n.Peupler(k, 80, 30, 20);
        const std::uint64_t auto_ = 60 + static_cast<unsigned>(k);
        n.Auto(k, auto_, quatre::kTaxi, {100 + 5 * static_cast<float>(k), 90 - 14 * static_cast<float>(k), 30}, 0, 0, 0);
        s.P(k).monde.Monter(Monde::moi, auto_, ve::kVolant);
    }
    n.Debut({1}, {14, 38, 16, 16}, 15000);
    for (int k : {0, 1}) s.P(k).roule = 28;
    n.Passe(8000);
    Ecart gens, autos;
    for (int t = 0; t < 120; ++t) n.Passe(250), n.Regarder(1, false, 32, gens), n.Regarder(1, true, 45, autos);
    std::printf("  a 100 km/h, sur %d et %d rencontres :\n", gens.vrais, autos.vrais);
    Dire("chez l'ami a 25 images/s", gens, autos);
    CHECK(gens.vrais > 60 && autos.vrais > 60);                       // il y a du monde sur la route
    CHECK(gens.Manque() <= 0.25f && autos.Manque() <= 0.35f && gens.Trop() <= 1.0f && autos.Trop() <= 1.0f);
    CHECK(n.Fautes("a cent a l'heure"));
}

// ================================================================== 5. le budget ne fait pas le yoyo
void LeBudget() {
    Ville n;
    Soiree& s = n.s;
    n.Peupler(0, 20, 8, 6);
    n.Debut({1}, {14, 14, 16, 16}, 8000);
    const auto dit = [](std::size_t k) { return static_cast<int>(g_b.p[k].b.pietons); };
    const int haut = dit(1);
    s.P(1).pas = 60;               // un hoquet de deux secondes : rien ne change
    n.Passe(2000);
    s.P(1).pas = 14;
    n.Passe(15000);
    const int hoquet = dit(1);
    for (int t = 0; t < 30; ++t) { s.P(1).pas = t % 2 ? 14 : 22; n.Passe(2000); }  // une minute entre 62 et 41 : au plus une descente
    const int yoyo = g_b.p[1].changes;
    s.P(1).pas = 38;
    n.Passe(40000);
    const int bas = dit(1);
    std::printf("  le budget : %d passants a 62 images/s, %d apres un hoquet, %d changements en une minute de va-et-vient, %d a 25 images/s ; l'hote dit %d\n", haut, hoquet, yoyo, bas, dit(0));
    CHECK(haut == 40 && hoquet == 40 && yoyo <= 2 && bas == 16 && dit(0) == 40);
    CHECK(n.Fautes("le budget"));
}
// Un petit PC, que le launcher connait : il entre par le palier bas, et monte ensuite si ses images suivent.
void LePetitPc() {
    _putenv_s("HNH_PC_LEGER", "1");
    Ville n;
    n.Peupler(0, 20, 8, 6);
    n.Debut({1}, {14, 14, 16, 16}, 2500);
    const int entree = g_b.p[1].b.pietons;
    n.Passe(100000);
    const int ensuite = g_b.p[1].b.pietons, montees = g_b.p[1].changes;
    std::printf("  un petit PC : %d passants en entrant, %d apres cent secondes a 62 images/s, %d changements\n", entree, ensuite, montees);
    CHECK(entree == 16 && ensuite == 40 && montees == 2 && n.Fautes("un petit PC"));
    _putenv_s("HNH_PC_LEGER", "");
}

// Les deux jeux garnissent les memes bancs et les memes parkings, souvent des memes gens (la vraie partie : 14 doublons). Quand les deux rues n'en font plus
// qu'une, l'ami ne voit ni deux fois la meme chose, ni un trou qui dure ; et ceux que personne d'autre ne voit, dans son dos, s'en vont tout de suite.
void LesPareils() {
    Ville n;
    Monde& ici = n.s.P(1).monde;
    const V3 la = n.Moi(1);
    const float cap = n.s.Joueur(1).cap;
    std::vector<std::pair<std::uint64_t, V3>> choses;  // le modele, la place ; les voitures d'abord
    for (int i = 0; i < 16; ++i) {
        const bool voiture = i < 6;
        const float a = voiture ? 1.05f * static_cast<float>(i) : 0.6283f * static_cast<float>(i), d = voiture ? 27 + 6 * static_cast<float>(i) : 15 + 2.7f * static_cast<float>(i - 6);
        const V3 p{la.x + std::cos(a) * d, la.y + std::sin(a) * d, la.z};
        choses.emplace_back(voiture ? 0xC0DE0000ull + static_cast<std::uint64_t>(i) : foule::Passant(i % 5), p);
        for (int k = 0; k < 2; ++k)
            if (voiture) n.Auto(k, 2000ull + static_cast<std::uint64_t>(i), choses.back().first, p, a, 0, 0, 0);
            else n.Gens(k, 2000ull + static_cast<std::uint64_t>(i), choses.back().first, p, p, 0);
    }
    for (int i = 0; i < 10; ++i) {  // chez lui seulement, derriere lui
        const float a = cap - 1.5708f + 0.12f * static_cast<float>(i - 5);
        V3 p;
        for (float d = 20 + 3 * static_cast<float>(i); d < 70; d += 3) {  // loin des autres
            p = {la.x + std::cos(a) * d, la.y + std::sin(a) * d, la.z};
            if (std::none_of(choses.begin(), choses.end(), [&p](const auto& c) { return ve::Long(ve::Moins(c.second, p)) < 7; })) break;
        }
        n.Gens(1, 2100ull + static_cast<std::uint64_t>(i), foule::Passant(i % 5), p, p, 0);
    }
    n.Debut({1}, {14, 14, 16, 16}, 0);
    std::array<int, 16> deux{}, aucun{}, pireTrou{};
    int tardDeux = 0, depuisRole = -1, dernier = -1, pireVu = 0;  // pireVu : le plus long trou sous ses yeux
    for (int t = 0; t < 30000; t += 100) {
        n.Passe(100);
        if (n.s.P(1).foule.role == 2 && depuisRole < 0) depuisRole = t;
        if (depuisRole < 0) continue;
        for (std::size_t i = 0; i < choses.size(); ++i) {
            int vus = 0;
            for (const auto& [id, e] : ici.etres) vus += id != Monde::moi && e.visible && !e.dans && e.modele == choses[i].first && ve::Long(ve::Moins(e.pos, choses[i].second)) < (i < 6 ? 5.0f : 3.6f);
            deux[i] += vus > 1 ? 100 : 0;
            aucun[i] = vus ? 0 : aucun[i] + 100;
            pireTrou[i] = std::max(pireTrou[i], aucun[i]);
            if (foule::Vu(ici, choses[i].second)) pireVu = std::max(pireVu, aucun[i]);
            if (vus > 1) tardDeux = t - depuisRole;
        }
        for (std::uint64_t id = 2100; id < 2110; ++id) if (ici.etres.count(id)) dernier = t - depuisRole;
    }
    const int pire = *std::max_element(pireTrou.begin(), pireTrou.end()), doubles = std::accumulate(deux.begin(), deux.end(), 0);
    std::printf("  les memes gens et les memes voitures aux memes places : vus deux fois pendant %.1f s en tout, pour la derniere fois a %.1f s ; pire trou %.1f s, sous ses yeux %.1f s ; ceux de derriere, partis en %.1f s\n", doubles / 1000.0, tardDeux / 1000.0,
                pire / 1000.0, pireVu / 1000.0, (dernier + 100) / 1000.0);
    CHECK(depuisRole >= 0 && doubles <= 6000 && tardDeux <= 9000 && pire <= 3000 && pireVu <= 1000);
    CHECK(dernier + 100 <= 6000 && n.Fautes("les memes gens"));
}
// Entre deux listes du menu, le jeu de l'ami fait naitre quelqu'un a deux metres de la place d'une voiture de l'hote. Elle ne se demande pas contre lui (elle ne
// finirait jamais de naitre), et elle est la des qu'il est parti. Il change sans cesse : le menu n'a jamais le temps de le connaitre.
void LInconnu() {
    Ville n;
    Monde& ici = n.s.P(1).monde;
    const V3 la = n.Moi(1), p{la.x + 28, la.y + 4, la.z}, lui{p.x + 2, p.y, p.z};
    n.Debut({1}, {14, 14, 16, 16}, 4000);
    const auto nee = [&] { return std::any_of(ici.etres.begin(), ici.etres.end(), [&p](const auto& i) { return i.second.voiture && i.second.aNous && i.second.modele == 0xC0DE0003ull && ve::Long(ve::Moins(i.second.pos, p)) < 1.5f; }); };
    std::uint64_t id = 3100;
    bool avant = false;
    for (int t = 0; t < 12000; t += 50) {
        ici.etres.erase(id), n.R(1).ames.erase(id);
        if (t < 9000) n.Gens(1, ++id, foule::Passant(1), lui, lui, 0), avant = avant || nee();
        if (t == 1000) n.Auto(0, 3000, 0xC0DE0003ull, p, 0, 0, 0, 0);  // l'hote vient de la voir
        n.Passe(50);
    }
    std::printf("  quelqu'un que le menu ne connait pas encore, a deux metres de la place : la voiture %s, puis %s\n", avant ? "NAIT CONTRE LUI" : "attend", nee() ? "elle est la" : "ELLE MANQUE");
    CHECK(!avant && nee() && n.Fautes("quelqu'un que le menu ne connait pas encore"));
}
// Il quitte la partie juste apres une sauvegarde : son jeu etait arrete, et une voiture nee juste avant n'a pas vecu ses trois secondes.
void LArret() {
    Ville n;
    Monde& m = n.s.P(1).monde;
    n.Peupler(0, 14, 10, 12);
    n.Debut({1}, {14, 14, 16, 16}, 0);
    const auto jeune = [&] {  // le menu l'a deja en main, et elle vient de naitre
        return std::any_of(n.s.P(1).foule.copies.begin(), n.s.P(1).foule.copies.end(), [&m](const auto& i) {
            const auto e = m.etres.find(i.second.r.lo);
            return i.second.voiture && i.second.etape != hnh_online::monde::Etape::kVue && e != m.etres.end() && m.ms - e->second.neeA < 700;
        });
    };
    for (int i = 0; i < 600 && !jeune(); ++i) n.Passe(50);
    const bool vue = jeune();
    m.Arreter(true);
    n.Passe(1500);
    m.Arreter(false);
    n.Passe(200);
    n.s.Quitter(1);
    std::map<std::uint64_t, std::uint32_t> vecu;  // ce que chacune avait vraiment vecu, la derniere fois qu'on l'a vue
    for (int i = 0; i < 180; ++i) {
        for (const auto& [id, e] : m.etres) if (e.voiture && e.aNous && !e.rendue) vecu[id] = m.ms - e.neeA;
        n.Passe(50);
    }
    int restent = 0;
    std::uint32_t jeunesse = 99999;
    for (const auto& [id, a] : vecu) {
        const auto e = m.etres.find(id);
        if (e != m.etres.end() && e->second.aNous && !e->second.rendue) ++restent;
        else jeunesse = std::min(jeunesse, a);  // effacee, ou rendue au jeu
    }
    std::printf("  il quitte juste apres une sauvegarde : %d voitures a retirer, la plus jeune avait vecu %.1f s, %d jamais retirees\n", static_cast<int>(vecu.size()), jeunesse / 1000.0, restent);
    CHECK(vue && !vecu.empty() && jeunesse >= 2950 && !restent && n.Fautes("quitter juste apres une sauvegarde"));
}
// Soixante personnes d'un coup, dont une a deux metres de la place : elles sont dans la liste du menu, et pas encore lues. La voiture ne se demande pas contre elle.
void LesPasLus() {
    for (int fois = 0; fois < 10; ++fois) {
        Ville n;
        Monde& ici = n.s.P(1).monde;
        const V3 la = n.Moi(1), p{la.x + 28, la.y + 4, la.z};
        n.Debut({1}, {14, 14, 16, 16}, 4000 + 130 * fois);
        n.Auto(0, 3000, 0xC0DE0003ull, p, 0, 0, 0, 0);  // l'hote vient de la voir
        std::uint64_t id = 5000;
        for (int t = 0; t < 6000; t += 50) {
            if (t % 700 == 0) {
                for (std::uint64_t k = 0; k < 60; ++k) ici.etres.erase(id + k), n.R(1).ames.erase(id + k);
                id += 60;
                for (std::uint64_t k = 0; k < 60; ++k) {
                    const float a = 0.1047f * static_cast<float>(k), d = 45 + static_cast<float>(k % 4) * 4;
                    const V3 q = k == 59 ? V3{p.x + 2, p.y, p.z} : V3{la.x + std::cos(a) * d, la.y + std::sin(a) * d, la.z};
                    n.Gens(1, id + k, foule::Passant(static_cast<int>(k % 5)), q, q, 0);
                }
            }
            n.Passe(50);
        }
        CHECK(n.Fautes("soixante personnes d'un coup"));
    }
}

// Sous ses yeux, les memes gens aux memes places, l'un apres l'autre, et un script a trous (HNH_BANC_SCRIPT=trous) : l'echange demande un modele. Demande sans
// droit, le jeu le refuse et n'en dit rien ; le menu l'attendait douze secondes, puis se passait de ces gens-la une minute.
void LeDroit() {
    int nes = 0, attendus = 0;
    for (std::uint32_t g = 1; g <= 6; ++g) {
        Ville n;
        Monde& ici = n.s.P(1).monde;
        ici.tirage = g * 7919u | 1u;
        const V3 la = n.Moi(1);
        const float cap = n.s.Joueur(1).cap;
        n.Debut({1}, {14, 14, 16, 16}, 6000);
        for (int i = 0; i < 25; ++i) {
            const float a = cap + 1.5708f + 0.22f * static_cast<float>(i % 5 - 2), d = 16 + 4.0f * static_cast<float>(i / 5);
            const V3 p{la.x + std::cos(a) * d, la.y + std::sin(a) * d, la.z};
            for (int k = 0; k < 2; ++k) n.Gens(k, 4000ull + static_cast<std::uint64_t>(i), foule::Passant(i % 5), p, p, 0);
            n.Passe(600);
        }
        n.Passe(4000);
        attendus += 25;
        for (int i = 0; i < 25; ++i) nes += !ici.etres.count(4000ull + static_cast<std::uint64_t>(i));
        CHECK(n.Fautes("un echange sous ses yeux"));
    }
    std::printf("  sous ses yeux, %d echanges faits sur %d\n", nes, attendus);
}

// Relecture : la voiture avec laquelle l'ami est venu est garee ; une autre, que son jeu conduit, s'est arretee contre elle. La deuxieme doit partir, mais
// l'ordre du jeu vise un endroit, pas une voiture : la sienne partait avec.
void LaDerniere() {
    Ville n;
    Soiree& s = n.s;
    Monde& moi = s.P(1).monde;
    n.Peupler(0, 20, 8, 6);  // tant que l'hote ne decrit aucune voiture, celles d'ici restent
    n.Auto(1, 50, quatre::kTaxi, {97, 74, 30}, 0, 0, 0);
    n.Auto(1, 52, 0xC0DE0001ull, {99.3f, 74, 30}, 0, 0, 0, 53);
    n.Auto(1, 54, 0xC0DE0002ull, {111, 72, 30}, 0, 0, 0, 55);  // la meme chose, sans rien a cote
    foule::g_derniere = 50;
    n.Debut({1}, {14, 20, 16, 16}, 40000);
    std::printf("  la voiture avec laquelle il est venu, une autre arretee contre elle : %s ; celle d'a cote %s, celle qui est seule %s\n", moi.etres.count(50) ? "toujours la" : "EFFACEE",
                moi.etres.count(52) ? "attend" : "partie", moi.etres.count(54) ? "attend" : "partie");
    CHECK(moi.etres.count(50) && !moi.etres.count(54));
    foule::g_derniere = 0;
    n.Passe(20000);  // il a pris une autre voiture : celles-la ne sont plus rien pour lui
    CHECK(!moi.etres.count(52) && n.Fautes("la derniere voiture"));
}
// Relecture : tout ce qui change son role pendant que la rue de l'ami est fermee. Apres chacun, elle est rouverte, ou refermee ; a la fin, tout est rendu.
void LesRetours() {
    Ville n;
    Soiree& s = n.s;
    for (int k = 0; k < 3; ++k) n.Peupler(k, 40, 14, 10);
    n.Debut({1, 2}, {14, 16, 20, 16}, 20000);
    const auto ferme = [&](int k) { return n.F(k).plafond[0] <= 0 && n.F(k).plafond[1] <= 0; };
    const auto maitre = [&](int k) { return s.P(k).foule.role == 1 && n.F(k).plafond[1] > 0; };  // une rue pleine met a zero celles qui roulent, le temps que l'une parte
    const auto dire = [&](const char* quoi) {
        std::printf("  %-34s", quoi);
        for (int k = 0; k < 3; ++k) std::printf(" | %d : role %d, plafonds %.2f %.2f, %2d gens, %2d voitures, nees %d", k + 1, s.P(k).foule.role, n.F(k).plafond[0], n.F(k).plafond[1], n.Voit(k, false, 90), n.Voit(k, true, 110), n.F(k).nesV);
        std::printf("\n");
    };
    dire("tous ensemble");
    CHECK(maitre(0) && ferme(1) && ferme(2));
    s.Poser(0, {100, 600, 30});  // l'hote s'en va au loin : le deuxieme devient le maitre du troisieme
    n.Passe(25000);
    dire("l'hote est au loin");
    CHECK(n.F(0).Rendue() && maitre(1) && ferme(2) && n.Voit(1, false, 130) >= 12 && n.Voit(1, true, 220) >= 6);
    s.Poser(0, {100, 95, 30});
    n.Passe(25000);
    dire("l'hote revient");
    CHECK(maitre(0) && ferme(1) && ferme(2));
    bool mission = true;
    s.P(0).partie.mission = [&mission](const Ref&) { return mission; };
    n.Passe(15000);
    dire("l'hote est en mission");
    CHECK(n.F(0).Rendue() && n.F(1).Rendue() && n.F(2).Rendue());
    mission = false;
    n.Passe(25000);
    s.P(0).partie.mission = nullptr;
    dire("sa mission est finie");
    CHECK(maitre(0) && ferme(1) && ferme(2));
    s.cable.Couper(1, 10000);
    n.Passe(9500);
    dire("coupure du 2, dix secondes");
    n.Passe(25000);
    dire("il est relie de nouveau");
    CHECK(maitre(0) && ferme(1) && ferme(2));
    for (const bool muet : {false, true}) {  // il charge une sauvegarde : le jeu remet ses plafonds a un, et tout ce qui etait la disparait
        (muet ? s.P(1).muet : s.P(1).charge) = true;
        n.Passe(500);
        s.Peupler(1);
        for (const std::uint64_t id : {10, 11, 12, 20, 21}) s.P(1).monde.etres.erase(id);
        n.R(1).ames.clear();
        n.F(1).plafond = {1, 1};
        n.Passe(8000);
        dire(muet ? "le 2 charge, menu muet" : "le 2 charge");
        s.P(1).muet = s.P(1).charge = false;
        s.Poser(1, {103, 90, 30});
        n.Passe(25000);
        dire("il a fini de charger");
        CHECK(maitre(0) && ferme(1) && ferme(2));
        CHECK(n.Fautes("le retour d'un chargement"));
    }
    s.Quitter(0);  // l'hote ferme la partie, ou son jeu s'arrete
    n.Passe(12000);
    dire("l'hote a ferme la partie");
    CHECK(n.F(0).Rendue() && n.F(1).Rendue() && n.F(2).Rendue());
    CHECK(n.Vide(1, "l'hote parti") && n.Vide(2, "l'hote parti") && n.Fautes("les retours"));
}

void Tout() {
    const auto avant = shvi::api();
    shvi::api() = &LeJeu();
    const char* const garde = std::getenv("SHVI_EXPERIMENTAL_VEHICLE");
    const std::string mot = garde ? garde : "";
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", "1");
    for (const char* q : {"HNH_ROUTE", "HNH_GARAGES", "HNH_PC_LEGER"}) _putenv_s(q, "");  // l'essai les allume lui-meme
    const std::string choix = std::getenv("HNH_ESSAI_POPULATION") ? std::getenv("HNH_ESSAI_POPULATION") : "";
    const auto essai = [&](const char* nom, void (*f)()) { if (choix.empty() || choix == nom) f(); };
    essai("source", LaSource);
    essai("garde", LaGarde);
    essai("rue", LaMemeRue);
    essai("vite", Vite);
    essai("budget", LeBudget);
    essai("petit", LePetitPc);
    essai("pareils", LesPareils);
    essai("arret", LArret);
    essai("inconnu", LInconnu);
    essai("droit", LeDroit);
    essai("paslus", LesPasLus);
    essai("derniere", LaDerniere);
    essai("retours", LesRetours);
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", mot.c_str());
    shvi::api() = avant;
    g_m = nullptr;
    quatre::g_c = nullptr;
}

}  // namespace population
