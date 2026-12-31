// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : les joueurs sur la carte du jeu (hnh_online_carte.hpp) et leur pseudo au-dessus de la tete (hnh_online_noms.hpp), avec un jeu imite.
// Il note ce que le vrai ne pardonnerait pas : deplacer un point porte ou perdu, en retirer un deux fois, effacer un personnage avant son point.
// Aucun jeu, aucun reseau, aucune fenetre. Inclus par trainer_tests.cpp ou par tests/Carte1160.cpp ; il prend CHECK.
#pragma once
#include "../samples/trainer/hnh_online_carte.hpp"
#include "../samples/trainer/hnh_online_noms.hpp"

#include <process.h>

#include <algorithm>
#include <cstdio>
#include <cstdlib>
#include <functional>
#include <limits>
#include <map>
#include <memory>
#include <random>
#include <set>
#include <string>
#include <vector>

extern "C" __declspec(dllimport) int __stdcall CloseHandle(void* h);
extern "C" __declspec(dllimport) HINSTANCE__* __stdcall GetModuleHandleW(const wchar_t* nom);

namespace cartes {

namespace ca = hnh_online::carte;
namespace no = hnh_online::noms;
using hnh_online::Contexte;
using Ref = shvi_entity_ref;

struct Pose {
    std::uint32_t style = 0, legende = 0;
    std::uint64_t corps = 0;  // porte par ce personnage ; 0 : pose a un endroit
    float x = 0, y = 0, z = 0;
    std::vector<std::uint32_t> couleurs;
    std::string pseudo;       // le texte libre que le jeu a recopie
};
struct Jeu {
    std::map<std::uint32_t, Pose> poses;
    std::map<std::uint64_t, std::array<float, 3>> corps;  // les personnages, et ou ils sont
    std::vector<std::string> fautes, journal;
    std::map<std::uint64_t, int> appels;
    std::set<std::uint64_t> absentes;
    std::uint32_t dernier = 0x7FFFFFF0u;  // les numeros passent bientot par le bit du signe
    bool refusePorte = false, refuseTout = false, oublie = false, mur = false, camera = true, noir = false, derriere = false;
    bool relu = false;  // son programme est celui que le menu a relu : lui seul accepte un texte libre
    std::uint32_t refuseStyle = 0, fleche = 0;  // fleche : la seule entree, hors les couleurs, que le menu a le droit d'ajouter ; zero : aucune
    float regard = 0;  // de combien le dernier regard passait au-dessus de quelqu'un
    void Faute(const char* f) { if (fautes.size() < 20) fautes.emplace_back(f); }
    int Total() const { int n = 0; for (const auto& [h, k] : appels) n += k; return n; }
    int Fois(const char* n) const { const auto it = appels.find(shvi::sdk::EngineHash(n)); return it == appels.end() ? 0 : it->second; }
    void Effacer(std::uint64_t id) {  // le jeu efface un personnage : son point part avec lui, mais il aurait du partir avant
        for (auto it = poses.begin(); it != poses.end();)
            if (it->second.corps == id) Faute("un personnage efface avant son point"), it = poses.erase(it);
            else ++it;
        corps.erase(id);
    }
};
inline Jeu* g_j = nullptr;
inline std::uint64_t g_nom = 0;
inline std::vector<std::uint64_t> g_cases;
alignas(16) inline std::uint64_t g_rendu[8];

using Fonction = std::function<void(Jeu&, const std::uint64_t*, std::uint64_t*)>;
inline std::map<std::uint64_t, Fonction>& Fonctions() {
    static std::map<std::uint64_t, Fonction> f = [] {
        std::map<std::uint64_t, Fonction> t;
        const auto n = [&t](const char* nom, Fonction g) { t[shvi::sdk::EngineHash(nom)] = std::move(g); };
        const auto naitre = [](Jeu& j, const Pose& p, std::uint64_t* r) {
            if (p.style != ca::kAmi && p.style != hnh_online::reperes::kStyle) j.Faute("un style que ce jeu ne dessine pas");
            if (j.refuseTout || p.style == j.refuseStyle) return;
            j.poses[++j.dernier] = p;
            r[0] = static_cast<std::uint64_t>(static_cast<std::int64_t>(static_cast<std::int32_t>(j.dernier)));  // le jeu etend le signe
        };
        n("BLIP_ADD_FOR_COORDS", [naitre](Jeu& j, const std::uint64_t* a, std::uint64_t* r) {
            naitre(j, {static_cast<std::uint32_t>(a[0]), 0, 0, shvi_u2f(a[1]), shvi_u2f(a[1] >> 32), shvi_u2f(a[2]), {}}, r);
        });
        n("BLIP_ADD_FOR_ENTITY", [naitre](Jeu& j, const std::uint64_t* a, std::uint64_t* r) {
            if (a[3] != ca::kLien || a[4] || a[5] || a[6] || a[7] != 1) j.Faute("un point attache autrement que les scripts du jeu");
            if (!j.corps.count(a[1])) return j.Faute("un point sur personne");
            for (const auto& [id, p] : j.poses) if (p.corps == a[1]) return j.Faute("deux points sur le meme personnage");
            if (!j.refusePorte) naitre(j, {static_cast<std::uint32_t>(a[0]), 0, a[1], 0, 0, 0, {}}, r);
        });
        n("GET_BLIP_FROM_ENTITY", [](Jeu& j, const std::uint64_t* a, std::uint64_t* r) {
            for (const auto& [id, p] : j.poses) if (p.corps == a[0]) r[0] = id;
        });
        n("SET_BLIP_COORDS", [](Jeu& j, const std::uint64_t* a, std::uint64_t* r) {
            const auto it = j.poses.find(static_cast<std::uint32_t>(a[0]));
            if (it == j.poses.end() || it->second.corps) return j.Faute("un point perdu ou porte est deplace");
            it->second.x = shvi_u2f(a[1]), it->second.y = shvi_u2f(a[1] >> 32), it->second.z = shvi_u2f(a[2]);
            r[0] = 1;
        });
        n("DOES_BLIP_EXIST", [](Jeu& j, const std::uint64_t* a, std::uint64_t* r) { r[0] = !j.oublie && j.poses.count(static_cast<std::uint32_t>(a[0])); });
        n("REMOVE_BLIP", [](Jeu& j, const std::uint64_t* a, std::uint64_t*) {
            auto* const boite = reinterpret_cast<std::uint64_t*>(static_cast<std::uintptr_t>(a[0]));
            if (a[0] % 16 || boite[1]) j.Faute("la case du numero n'a pas la forme attendue");
            if (!j.poses.erase(static_cast<std::uint32_t>(boite[0]))) j.Faute("un point retire deux fois");
            boite[0] = 0;
        });
        n("BLIP_ADD_MODIFIER", [](Jeu& j, const std::uint64_t* a, std::uint64_t* r) {
            const auto it = j.poses.find(static_cast<std::uint32_t>(a[0]));
            if (it == j.poses.end()) return j.Faute("la couleur d'un point perdu");
            const auto teinte = static_cast<std::uint32_t>(a[1]);
            bool connue = teinte == ca::kGris;
            for (const auto& c : ca::kCouleurs) connue = connue || c.jeu == teinte;
            if (!connue && (!j.fleche || teinte != j.fleche)) j.Faute("un effet que personne n'a choisi");
            if (!connue && !it->second.corps) j.Faute("une fleche sur un point qui n'a pas de cap");
            it->second.couleurs.push_back(static_cast<std::uint32_t>(a[1]));
            r[0] = 1;
        });
        n("_0xDDBB343E2839E45E", [](Jeu& j, const std::uint64_t* a, std::uint64_t*) {
            const auto it = j.poses.find(static_cast<std::uint32_t>(a[0]));
            if (it == j.poses.end()) return j.Faute("la legende d'un point perdu");
            if (!it->second.pseudo.empty()) j.Faute("des lettres rendues pendant que la carte les lit peut-etre");
            it->second.legende = static_cast<std::uint32_t>(a[1]);
        });
        n("_0x6D506409F43F5177", [](Jeu& j, const std::uint64_t* a, std::uint64_t*) {  // comme le vrai : texte + 0x18, sa table, la quatrieme fonction, une copie
            const auto a_cet_endroit = [](std::uint64_t ou) { return *reinterpret_cast<const std::uint64_t*>(static_cast<std::uintptr_t>(ou)); };
            if (!j.relu) return j.Faute("un pseudo donne a un programme qui n'est pas celui qui a ete relu");
            const auto it = j.poses.find(static_cast<std::uint32_t>(a[0]));
            if (it == j.poses.end()) return j.Faute("le pseudo d'un point perdu");
            const std::uint64_t mots = a_cet_endroit(a[1] + 0x18);
            const auto lettres = reinterpret_cast<const char* (*)(std::uint64_t, std::uint64_t)>(static_cast<std::uintptr_t>(a_cet_endroit(a_cet_endroit(mots) + 0x18)))(mots, 1);
            if (!it->second.pseudo.empty()) j.Faute("des lettres rendues pendant que la carte les lit peut-etre");
            if (!lettres || !*lettres || std::strlen(lettres) > 23 || !hnh_online::lignes::Utf8(lettres) || std::strpbrk(lettres, "~<>\n\r\t")) return j.Faute("un pseudo sale est arrive au jeu");
            it->second.pseudo = lettres;
        });
        n("GET_ENTITY_COORDS", [](Jeu& j, const std::uint64_t* a, std::uint64_t* r) {
            const auto it = j.corps.find(a[0]);
            if (it == j.corps.end()) return;
            r[0] = shvi_f2u(it->second[0]) | shvi_f2u(it->second[1]) << 32;
            r[1] = shvi_f2u(it->second[2]);
        });
        n("GET_SCREEN_COORD_FROM_WORLD_COORD", [](Jeu& j, const std::uint64_t* a, std::uint64_t* r) {  // la camera regarde le nord, cent metres de champ
            const float x = j.derriere ? 0.5f : 0.5f + shvi_u2f(a[0]) / 100.0f, y = j.derriere ? 0.5f : 0.5f - shvi_u2f(a[0] >> 32) / 100.0f;  // derriere : seule la reponse le dit
            if (a[2] % 16 || a[3] % 16) j.Faute("une adresse mal rangee");
            std::memcpy(reinterpret_cast<void*>(static_cast<std::uintptr_t>(a[2])), &x, 4);
            std::memcpy(reinterpret_cast<void*>(static_cast<std::uintptr_t>(a[3])), &y, 4);
            r[0] = !j.derriere;
        });
        n("HAS_ENTITY_CLEAR_LOS_TO_COORD", [](Jeu& j, const std::uint64_t* a, std::uint64_t* r) {  // de moi, vers un point juste au-dessus de quelqu'un
            if (a[0] != 90 || a[1] != 0x50 || a[4] != 1 || a[5] != 1) j.Faute("un regard demande autrement que les scripts du jeu");
            j.regard = 0;
            for (const auto& [id, p] : j.corps) if (shvi_u2f(a[2]) == p[0] && shvi_u2f(a[2] >> 32) == p[1]) j.regard = shvi_u2f(a[3]) - p[2];
            if (!(j.regard > 1.1f && j.regard < 2.5f)) j.Faute("un regard vers nulle part");
            r[0] = !j.mur;
        });
        n("IS_GAMEPLAY_CAM_RENDERING", [](Jeu& j, const std::uint64_t*, std::uint64_t* r) { r[0] = j.camera; });
        n("IS_SCREEN_FADED_OUT", [](Jeu& j, const std::uint64_t*, std::uint64_t* r) { r[0] = j.noir; });
        return t;
    }();
    return f;
}
inline shvi_api Interface() {
    shvi_api a{};
    a.size = sizeof(a);
    a.abi_major = SHVI_ABI_MAJOR;
    a.abi_minor = SHVI_ABI_MINOR;
    a.log = [](const char* l) { g_j->journal.emplace_back(l); };
    a.native_init = [](std::uint64_t h) { g_nom = h; g_cases.clear(); };
    a.native_push64 = [](std::uint64_t v) { g_cases.push_back(v); };
    a.native_call = []() -> std::uint64_t* {
        std::memset(g_rendu, 0, sizeof(g_rendu));
        ++g_j->appels[g_nom];
        // Au loin, le jeu simplifie ses personnages. Seules ces fonctions, relues dans son programme, ne lisent jamais un morceau sans verifier qu'il est la.
        static const std::set<std::uint64_t> relues{shvi::sdk::EngineHash("BLIP_ADD_FOR_ENTITY"), shvi::sdk::EngineHash("GET_BLIP_FROM_ENTITY"), shvi::sdk::EngineHash("GET_ENTITY_COORDS")};
        for (std::size_t k = 0; k + 1 < g_cases.size(); ++k)
            if (g_cases[k + 1] == 0x50 && g_j->corps.count(g_cases[k]) && !relues.count(g_nom)) g_j->Faute("un ami, peut-etre simplifie, est donne a une fonction qui n'a pas ete relue");
        g_cases.resize(16);
        const auto it = Fonctions().find(g_nom);
        if (it == Fonctions().end() || g_j->absentes.count(g_nom)) g_j->Faute("une fonction absente est appelee");
        else it->second(*g_j, g_cases.data(), g_rendu);
        return g_rendu;
    };
    a.native_exists = [](std::uint64_t h) { return Fonctions().count(h) && !g_j->absentes.count(h) ? 1 : 0; };
    a.script_wait = [](std::uint32_t) {};
    return a;
}

inline void Reglage(const char* v) { _putenv_s("HNH_JOUEURS_CARTE", v); }

// Un faux programme du jeu : quatre pages en LECTURE SEULE, rien apres, et trois « fonctions » avec leurs empreintes. Ecrire dedans arreterait l'essai.
// Et, si l'essai la range, une fausse table des styles.
struct Style { std::uint32_t numero, parent, groupe; std::vector<int> effets; };  // -1 : un autre effet ; sinon « tourner », avec ces options
struct Programme {
    static constexpr std::uint32_t kTaille = 0x4000, kTable = 0x1000, kEffet = 0x1100, kAutre = 0x1200, kAttache = 0x1300, kDessin = 0x1400, kEffets = 0x1800, kListes = 0x2000, kEntrees = 0x2800;
    std::uint8_t* dedans = nullptr;  // la meme page, ou l'essai change un octet
    std::uint64_t base = 0;
    std::array<ca::nom::Lue, 3> lues{{{0x40u, 0xb4u, 0}, {0x400u, 0x14u, 0}, {kTaille - 0xdcu, 0xdcu, 0}}};
    ca::nom::Programme avant = ca::nom::Jeu();
    ca::fleche::Programme avant2 = ca::fleche::Jeu();
    Programme() {
        void* const carte = CreateFileMappingW(reinterpret_cast<void*>(static_cast<std::intptr_t>(-1)), nullptr, 4, 0, kTaille, nullptr);
        dedans = carte ? static_cast<std::uint8_t*>(MapViewOfFile(carte, 2, 0, 0, 0)) : nullptr;
        base = carte ? static_cast<std::uint64_t>(reinterpret_cast<std::uintptr_t>(MapViewOfFile(carte, 4, 0, 0, 0))) : 0;
        CHECK(dedans && base);
        if (!dedans || !base) return;
        for (std::size_t k = 0; k < kTaille; ++k) dedans[k] = static_cast<std::uint8_t>(k * 31 + (k >> 5));
        for (auto& f : lues) {
            f.empreinte = 0xcbf29ce484222325ull;
            for (std::uint32_t k = 0; k < f.octets; ++k) f.empreinte = (f.empreinte ^ dedans[f.debut + k]) * 0x100000001b3ull;
        }
        Remettre();
    }
    ~Programme() { ca::nom::Jeu() = avant, ca::fleche::Jeu() = avant2; }
    void Remettre() { ca::nom::Jeu() = {base, lues.data(), lues.size()}, ca::fleche::Jeu() = {lues.data(), lues.size(), kTable, kEffet, kDessin, kAttache}; }
    template <class T> void Mettre(std::uint32_t ou, T v) { std::memcpy(dedans + ou, &v, sizeof(v)); }
    void Ranger(std::vector<Style> s, bool triee = true) {
        if (triee) std::sort(s.begin(), s.end(), [](const Style& a, const Style& b) { return a.numero < b.numero; });
        Mettre<std::uint64_t>(kTable, base + kEntrees), Mettre<std::uint32_t>(kTable + 8, static_cast<std::uint32_t>(s.size()) | 0x00400000u);
        Mettre<std::uint64_t>(kEffet + 0x38, base + kAttache), Mettre<std::uint64_t>(kEffet + 0x70, base + kDessin);
        std::uint32_t effet = kEffets, liste = kListes, entree = kEntrees;
        for (const Style& x : s) {
            const ca::fleche::Entree e{x.numero, 0xCDCDCDCDu, x.parent, x.groupe, 5, static_cast<std::uint32_t>(x.effets.size()), base + liste, 0};
            Mettre(entree, e), entree += sizeof(e);
            for (const int o : x.effets) {
                Mettre<std::uint64_t>(liste, base + effet), liste += 8;
                Mettre(effet, ca::fleche::Effet{base + (o < 0 ? kAutre : kEffet), o < 0 ? 7u : static_cast<std::uint32_t>(o), 0}), effet += 0x10;
            }
        }
    }
    Programme(const Programme&) = delete;
    Programme& operator=(const Programme&) = delete;
};

// Une partie a quatre, vue de la place `moi` : chacun est vivant et connu ; personne n'a encore de personnage ici.
struct Banc {
    Jeu j;
    shvi_api api = Interface();
    const shvi_api* avant = shvi::api();
    Contexte c;
    std::uint32_t t = 1000;
    explicit Banc(std::uint32_t moi = 0) {
        g_j = &j;
        shvi::api() = &api;
        ca::M() = {};
        no::M() = {};
        c.ma_place = moi;
        c.presents = 15;
        c.moi = {90, 0x50};
        c.enfoncee = [](int) { return false; };
        for (int p = 0; p < 4; ++p) {
            c.etat[p].drapeaux = HNH_VIVANT;
            c.etat[p].sante = 1000;
            c.frais[p] = true;  // moi compris : ma place seule dit que je ne suis pas a montrer
            Aller(p, 10.0f * static_cast<float>(p), 20, 5);
        }
    }
    ~Banc() {
        ca::Retirer();
        shvi::api() = avant;
        g_j = nullptr;
    }
    Banc(const Banc&) = delete;
    Banc& operator=(const Banc&) = delete;
    static std::uint64_t Id(int p) { return 100u + static_cast<std::uint64_t>(p); }
    void Aller(int p, float x, float y, float z) {
        c.etat[p].pos[0] = x, c.etat[p].pos[1] = y, c.etat[p].pos[2] = z;
        if (const auto it = j.corps.find(c.pantin[p].lo); it != j.corps.end()) it->second = {x, y, z};
    }
    void Naitre(int p, std::uint64_t id = 0) {
        id = id ? id : Id(p);
        j.corps[id] = {c.etat[p].pos[0], c.etat[p].pos[1], c.etat[p].pos[2]};
        c.pantin[p] = {id, 0x50};
    }
    void Effacer(int p, bool prevenir = true) {  // comme « pantins » : prevenir, effacer, puis ne plus le nommer
        const Ref r = c.pantin[p];
        c.pantin[p] = {};
        if (prevenir && hnh_online::AvantEffacer()) hnh_online::AvantEffacer()(r);
        if (!prevenir)  // le jeu l'a range tout seul : son point est parti avec lui
            for (auto it = j.poses.begin(); it != j.poses.end();) it = it->second.corps == r.lo ? j.poses.erase(it) : std::next(it);
        j.Effacer(r.lo);
    }
    void Image(std::uint32_t ms = 20) { t += ms; c.temps_ms = t; ca::Tenir(c, t); }
    // Le point de ce joueur, et le seul : reconnu a sa couleur.
    const Pose* Point(int p) const {
        const Pose* le = nullptr;
        int n = 0;
        for (const auto& [id, x] : j.poses)
            if (!x.couleurs.empty() && x.couleurs[0] == ca::kCouleurs[p].jeu) le = &x, ++n;
        return n == 1 ? le : nullptr;
    }
};

// Proche, loin, proche : toujours un point et un seul, a chaque image. Proche, le jeu le porte et rien ne lui est demande ; loin, dix deplacements par seconde.
inline void ProchePuisLoin() {
    Banc b;
    b.c.presents = 3;
    b.Naitre(1);
    b.Image();
    CHECK(b.j.poses.size() == 1 && b.Point(1) && b.Point(1)->corps == Banc::Id(1) && b.Point(1)->style == ca::kAmi && b.Point(1)->legende == ca::kLegende);
    const int avant = b.j.Total();
    float x = 10;
    for (int k = 0; k < 500; ++k) b.Aller(1, x += 1, 20, 5), b.Image();
    CHECK(b.j.Total() - avant <= 6 && b.j.poses.size() == 1);  // dix secondes : une verification toutes les deux secondes
    b.Effacer(1);  // il s'eloigne : son personnage d'ici est retire
    CHECK(b.j.poses.empty());
    b.Image();
    CHECK(b.j.poses.size() == 1 && b.Point(1) && !b.Point(1)->corps && b.Point(1)->x == x);
    const int deplaces = b.j.Fois("SET_BLIP_COORDS");
    float ecart = 0;
    for (int k = 0; k < 500; ++k) {  // cinquante metres par seconde
        b.Aller(1, x += 1, 20, 5);
        b.Image();
        if (!b.Point(1)) { CHECK(!"un point, et un seul, a chaque image"); break; }
        ecart = std::max(ecart, std::fabs(b.Point(1)->x - x));
    }
    CHECK(b.j.Fois("SET_BLIP_COORDS") - deplaces == 100 && ecart <= 5.0f && b.j.Fois("BLIP_ADD_FOR_COORDS") == 1);
    b.Naitre(1, 777);  // il revient, avec un autre personnage
    b.Image();
    CHECK(b.j.poses.size() == 1 && b.Point(1) && b.Point(1)->corps == 777);
    b.c.pantin[1] = {};  // son habit change : un autre personnage le remplace dans la meme image
    b.Naitre(1, 778);
    b.Image();
    CHECK(b.j.poses.size() == 1 && b.Point(1) && b.Point(1)->corps == 778);
    b.Effacer(1, false);  // le jeu l'a range tout seul
    b.Image();
    CHECK(b.j.poses.size() == 1 && b.Point(1) && !b.Point(1)->corps);
    CHECK(b.j.fautes.empty());
}

// Quatre joueurs, de chaque place : trois points, trois couleurs, jamais le mien. Un depart, une mort, un silence, la fin.
inline void QuatreJoueurs() {
    for (int moi = 0; moi < 4; ++moi) {
        Banc b(static_cast<std::uint32_t>(moi));
        const int lui = (moi + 1) % 4, autre = (moi + 2) % 4, dernier = (moi + 3) % 4;
        b.Naitre(lui);
        b.Naitre(moi);  // meme si quelqu'un l'ecrivait : je ne suis pas sur ma propre liste
        b.Image();
        CHECK(b.j.poses.size() == 3 && !b.Point(moi) && b.Point(lui) && b.Point(lui)->corps && b.Point(autre) && !b.Point(autre)->corps && b.Point(dernier));
        // mort : le point gris reste ou il est tombe, meme si son corps roule ou si son jeu l'envoie a l'hopital
        b.c.etat[lui].drapeaux = 0;
        b.Aller(lui, 300, 400, 7);
        b.Image();
        const auto gris = [&] { const Pose* g = nullptr; for (const auto& [id, x] : b.j.poses) if (x.couleurs == std::vector<std::uint32_t>{ca::kGris}) g = &x; return g; };
        CHECK(b.j.poses.size() == 3 && !b.Point(lui) && gris() && !gris()->corps && gris()->x == 300 && gris()->y == 400);
        b.Aller(lui, 900, 900, 7);
        for (int k = 0; k < 100; ++k) b.Image();
        CHECK(b.j.poses.size() == 3 && gris() && gris()->x == 300);
        b.c.etat[lui].drapeaux = HNH_VIVANT;
        b.Image();
        CHECK(b.j.poses.size() == 3 && !gris() && b.Point(lui) && b.Point(lui)->corps == Banc::Id(lui));
        // un depart, puis un silence
        b.c.presents &= ~(1u << autre);
        b.Image();
        CHECK(b.j.poses.size() == 2 && !b.Point(autre));
        b.c.frais[dernier] = false;
        for (int k = 0; k < 240; ++k) b.Image();
        CHECK(b.Point(dernier));
        for (int k = 0; k < 20; ++k) b.Image();
        CHECK(b.j.poses.size() == 1 && !b.Point(dernier));
        b.c.frais[dernier] = true;
        b.Image();
        CHECK(b.Point(dernier));
        ca::Retirer();
        CHECK(b.j.poses.empty() && b.j.fautes.empty());
        CHECK(!b.j.journal.empty() && b.j.journal.back().rfind("hnh_carte1160 reperes=0 crees=", 0) == 0);
        const int fini = b.j.Total();
        ca::Retirer();
        CHECK(b.j.Total() == fini);
    }
}

// Le jeu refuse, la carte se vide, une fonction manque, l'horloge repasse par zero.
inline void Refus() {
    {   // porter un point est refuse : a sa position tout de suite, et plus jamais demande pour ce personnage-la
        Banc b;
        b.c.presents = 3;
        b.j.refusePorte = true;
        b.Naitre(1);
        for (int k = 0; k < 500; ++k) b.Image();
        CHECK(b.j.poses.size() == 1 && b.Point(1) && !b.Point(1)->corps && b.j.Fois("BLIP_ADD_FOR_ENTITY") == 1 && b.j.Fois("BLIP_ADD_FOR_COORDS") == 1);
        CHECK(b.j.fautes.empty());
    }
    {   // tout est refuse : un essai toutes les deux secondes, pas plus
        Banc b;
        b.c.presents = 3;
        b.j.refuseTout = true;
        for (int k = 0; k < 500; ++k) b.Image();
        CHECK(b.j.poses.empty() && b.j.Fois("BLIP_ADD_FOR_COORDS") >= 4 && b.j.Fois("BLIP_ADD_FOR_COORDS") <= 6);
        b.j.refuseTout = false;
        for (int k = 0; k < 101; ++k) b.Image();
        CHECK(b.j.poses.size() == 1 && b.j.fautes.empty());
    }
    {   // son personnage porte deja un point a cette place : c'est celui-la, jamais un second
        Banc b;
        b.c.presents = 3;
        b.Naitre(1);
        b.j.poses[77] = {ca::kAmi, 0, Banc::Id(1), 0, 0, 0, {}};
        for (int k = 0; k < 200; ++k) b.Image();
        CHECK(b.j.poses.size() == 1 && b.j.Fois("BLIP_ADD_FOR_ENTITY") == 0 && b.Point(1) && b.Point(1)->legende == ca::kLegende);
        ca::Retirer();
        CHECK(b.j.poses.empty() && b.j.fautes.empty());
    }
    {   // un chargement a vide la carte : ils reviennent
        Banc b;
        b.Naitre(1);
        for (int k = 0; k < 200; ++k) b.Image();
        b.j.poses.clear();
        for (int k = 0; k < 101; ++k) b.Image();
        CHECK(b.j.poses.size() == 3 && b.Point(1) && b.Point(1)->corps && b.j.fautes.empty());
    }
    {   // sans les fonctions facultatives : un point tout simple ; sans une indispensable : rien, dit une seule fois
        Banc b;
        for (const char* n : {"BLIP_ADD_FOR_ENTITY", "GET_BLIP_FROM_ENTITY", "BLIP_ADD_MODIFIER", "_0xDDBB343E2839E45E"}) b.j.absentes.insert(shvi::sdk::EngineHash(n));
        b.Naitre(1);
        for (int k = 0; k < 100; ++k) b.Image();
        CHECK(b.j.poses.size() == 3 && b.j.fautes.empty());
        ca::Retirer();
        ca::M() = {};
        b.j.absentes.insert(shvi::sdk::EngineHash("SET_BLIP_COORDS"));
        b.j.journal.clear();
        const int avant = b.j.Total();
        for (int k = 0; k < 100; ++k) b.Image();
        ca::Retirer();
        for (int k = 0; k < 100; ++k) b.Image();
        CHECK(b.j.poses.empty() && b.j.Total() == avant && b.j.journal.size() == 1);
    }
    {   // l'horloge du jeu repasse par zero
        Banc b;
        b.t = 0xFFFFFFFFu - 3000;
        b.Naitre(1);
        for (int k = 0; k < 500; ++k) {
            b.Aller(2, static_cast<float>(k), 0, 0);
            b.Image();
            if (b.j.poses.size() != 3) { CHECK(!"trois points a chaque image"); break; }
        }
        CHECK(b.j.fautes.empty() && b.Point(2) && b.Point(2)->x > 480);
    }
    {   // des positions folles, venues d'un autre PC
        Banc b;
        b.c.presents = 3;
        for (const float f : {std::numeric_limits<float>::quiet_NaN(), std::numeric_limits<float>::infinity(), 1e9f, -1e6f}) {
            b.c.etat[1].pos[2] = f;
            for (int k = 0; k < 20; ++k) b.Image();
        }
        CHECK(b.j.poses.empty() && b.j.Total() == 0);
    }
}

// Une fonction est la, mais ne repond pas comme prevu : rien ne s'empile, rien ne clignote sans fin, et ce qui peut se montrer se montre.
inline void Replis() {
    const auto dit = [](const Jeu& j, const char* quoi) { return std::count_if(j.journal.begin(), j.journal.end(), [&](const std::string& l) { return l.find(quoi) != std::string::npos; }); };
    {   // ce style n'est pas pris a un endroit : celui des objectifs, deux secondes plus tard, avec la meme couleur
        Banc b;
        b.c.presents = 3;
        b.j.refuseStyle = ca::kAmi;
        for (int k = 0; k < 102; ++k) b.Image();
        CHECK(b.j.poses.size() == 1 && b.Point(1) && b.Point(1)->style == hnh_online::reperes::kStyle && b.j.Fois("BLIP_ADD_FOR_COORDS") == 2);
        b.Naitre(1);  // proche, on ne peut le porter : le meme point, a sa position
        for (int k = 0; k < 102; ++k) b.Image();
        CHECK(b.j.poses.size() == 1 && b.Point(1) && !b.Point(1)->corps && b.j.fautes.empty());
    }
    {   // le jeu ne retrouve jamais un point : trois tours, puis plus un appel, jusqu'a la fin et a la partie suivante
        Banc b;
        b.j.oublie = true;
        for (int k = 0; k < 1000; ++k) b.Image();
        CHECK(b.j.poses.size() <= 9 && ca::M().sait < 0 && dit(b.j, "ne retrouve pas les points") == 1);
        const int avant = b.j.Total();
        for (int k = 0; k < 500; ++k) b.Image();
        ca::Retirer();
        for (int k = 0; k < 500; ++k) b.Image();
        CHECK(b.j.Total() == avant && b.j.fautes.empty());
        b.j.poses.clear();
    }
    {   // trois amis arrivent et un chargement vide la carte aussitot : ce n'est pas un jeu muet
        Banc b;
        for (int p = 1; p < 4; ++p) b.Naitre(p);
        b.Image();
        b.j.poses.clear();
        for (int k = 0; k < 102; ++k) b.Image();
        CHECK(ca::M().sait > 0 && b.j.poses.size() == 3 && b.Point(3) && b.Point(3)->corps);
        // et une seconde fois : les memes personnages le perdent encore, alors chacun a sa position
        b.j.poses.clear();
        for (int k = 0; k < 204; ++k) b.Image();
        CHECK(b.j.poses.size() == 3 && b.Point(3) && !b.Point(3)->corps);
        b.Effacer(3);
        b.Naitre(3, 903);  // un autre personnage : il peut le porter de nouveau
        b.Image();
        CHECK(b.j.poses.size() == 3 && b.Point(3) && b.Point(3)->corps == 903 && b.j.fautes.empty());
    }
    for (const int quoi : {0, 1, 2}) {  // les pseudos : toujours un mur, jamais la camera du joueur, toujours un ecran noir
        Banc b;
        no::Cadre cadre{};
        no::M().cadre = &cadre;
        (quoi == 0 ? b.j.mur : quoi == 1 ? b.j.camera : b.j.noir) = quoi != 1;
        b.Aller(0, 0, 0, 5);
        b.Aller(1, 3, 4, 5);
        b.Naitre(1);
        const auto image = [&](int n) { while (n--) { b.t += 20; b.c.temps_ms = b.t; no::tour(b.c); } };
        image(quoi ? 1400 : 900);
        CHECK(cadre.trame.visibles == 0);
        image(quoi ? 200 : 200);
        CHECK(cadre.trame.visibles == 2 && dit(b.j, "on ne le lui demande plus") == 1);
        const char* const n = quoi == 0 ? "HAS_ENTITY_CLEAR_LOS_TO_COORD" : quoi == 1 ? "IS_GAMEPLAY_CAM_RENDERING" : "IS_SCREEN_FADED_OUT";
        const int avant = b.j.Fois(n);
        image(200);
        CHECK(b.j.Fois(n) == avant && b.j.fautes.empty());
        no::tout_retirer(b.c);
    }
    {   // il a repondu une fois : un vrai mur, ou une longue scene, cache pour de bon
        Banc b;
        no::Cadre cadre{};
        no::M().cadre = &cadre;
        b.Aller(0, 0, 0, 5);
        b.Aller(1, 3, 4, 5);
        b.Naitre(1);
        const auto image = [&](int n) { while (n--) { b.t += 20; b.c.temps_ms = b.t; no::tour(b.c); } };
        image(30);
        CHECK(cadre.trame.visibles == 2);
        b.j.mur = true;
        image(3000);
        CHECK(cadre.trame.visibles == 0);
        b.j.mur = false;
        b.j.camera = false;
        image(3000);
        CHECK(cadre.trame.visibles == 0 && dit(b.j, "on ne le lui demande plus") == 0);
        no::tout_retirer(b.c);
    }
}

// Coupe par le launcher : pas un seul appel au jeu, ni pour la carte ni pour les noms.
inline void Coupee() {
    Reglage("0");
    {
        Banc b;
        no::Cadre cadre{};
        no::M().cadre = &cadre;
        b.Naitre(1);
        hnh_online::reperes::M() = {};
        const hnh_online::reperes::Lieu l{1, 2, 3};
        for (int k = 0; k < 300; ++k) {
            b.Image();
            no::tour(b.c);
            hnh_online::reperes::Tenir(&l, 1, b.t);
        }
        b.Effacer(1);
        no::tout_retirer(b.c);
        ca::Retirer();
        CHECK(b.j.Total() == 0 && b.j.journal.empty() && cadre.sequence == 0);
    }
    Reglage("");
}

// Ou est le jeu ? Le module dont l'en-tete porte la bonne date, et lui seul. Ici, pas de jeu : rien.
inline void OuEstLeJeu() {
    const auto adresse = [](const wchar_t* nom) { return static_cast<std::uint64_t>(reinterpret_cast<std::uintptr_t>(GetModuleHandleW(nom))); };
    const auto date = [](std::uint64_t base) {
        std::uint32_t ou = 0, d = 0;
        CHECK(hnh_online::image::Lire(base + 60, &ou, 4) && hnh_online::image::Lire(base + ou + 8, &d, 4));
        return d;
    };
    for (const wchar_t* const nom : {static_cast<const wchar_t*>(nullptr), L"kernel32.dll", L"ntdll.dll"}) CHECK(adresse(nom) && hnh_online::image::Chercher(date(adresse(nom))) == adresse(nom));
    CHECK(hnh_online::image::Chercher(1) == 0 && hnh_online::image::Base() == 0);
    CHECK(!ca::nom::Relu());
}

// Le pseudo sur le point : le meme de pres, de loin et a terre ; une seule fois par point ; et jamais donne a un jeu qui n'a pas ete relu.
inline void PseudoSurLePoint() {
    const char* const kNom = "_0x6D506409F43F5177";
    const auto dit = [](const Jeu& j) { return std::count_if(j.journal.begin(), j.journal.end(), [](const std::string& l) { return l.find("ne portent pas de pseudo") != std::string::npos; }); };
    Programme programme;
    CHECK(ca::nom::Relu());
    {   // chacun le sien, de chaque place ; pres, a terre, releve, loin, un autre personnage
        Banc b;
        b.j.relu = true;
        const char* const noms[] = {"Moi", "Zoé", "Éloïse 🚗", "ABCDEFGHIJKLMNOPQRSTUVWXYZ"};
        for (int p = 0; p < 4; ++p) no::Ranger(b.c.nom[p], noms[p]);
        b.Naitre(1);
        b.Image();
        CHECK(b.j.poses.size() == 3 && b.Point(1) && b.Point(1)->pseudo == "Zoé" && b.Point(1)->corps && b.Point(2) && b.Point(2)->pseudo == "Éloïse 🚗" && b.Point(3) && b.Point(3)->pseudo == b.c.nom[3]);
        CHECK(b.j.Fois(kNom) == 3 && b.j.Fois("_0xDDBB343E2839E45E") == 0);
        for (int k = 0; k < 300; ++k) b.Aller(2, static_cast<float>(k), 0, 0), b.Image();
        CHECK(b.j.Fois(kNom) == 3 && b.j.Fois("BLIP_ADD_FOR_COORDS") == 2);  // un point nomme ne l'est plus jamais
        const auto le = [&](const std::string& nom) { return std::count_if(b.j.poses.begin(), b.j.poses.end(), [&](const auto& x) { return x.second.pseudo == nom; }); };
        b.c.etat[1].drapeaux = 0;
        b.Image();
        CHECK(b.j.poses.size() == 3 && !b.Point(1) && le("Zoé") == 1);  // a terre : gris, avec son nom
        b.c.etat[1].drapeaux = HNH_VIVANT;
        b.Image();
        CHECK(b.Point(1) && b.Point(1)->corps && b.Point(1)->pseudo == "Zoé");
        b.Effacer(1);
        b.Image();
        CHECK(b.Point(1) && !b.Point(1)->corps && b.Point(1)->pseudo == "Zoé");
        b.Naitre(1, 777);
        b.Image();
        CHECK(b.Point(1) && b.Point(1)->corps == 777 && b.Point(1)->pseudo == "Zoé" && le("Zoé") == 1);
        std::memset(b.c.nom[1], 'x', 3);  // la memoire du menu change ensuite : le jeu a sa copie
        CHECK(b.Point(1)->pseudo == "Zoé");
        no::Ranger(b.c.nom[1], "Zoé");
        b.c.presents &= ~2u;  // un depart
        b.Effacer(1);
        b.Image();
        CHECK(b.j.poses.size() == 2 && le("Zoé") == 0);
        b.j.poses.clear();  // un chargement vide la carte : les points reviennent, nommes
        for (int k = 0; k < 101; ++k) b.Image();
        CHECK(b.j.poses.size() == 2 && b.Point(2) && b.Point(2)->pseudo == "Éloïse 🚗");
        ca::Retirer();
        CHECK(b.j.poses.empty() && b.j.fautes.empty() && dit(b.j) == 0);
        for (const auto& f : b.j.fautes) std::printf("  %s\n", f.c_str());
        CHECK(b.j.journal.back().rfind("hnh_carte1160 reperes=0 ", 0) == 0 && b.j.journal.back().find(" noms=") != std::string::npos);
        for (const auto& l : b.j.journal) CHECK(l.find("Zo") == std::string::npos && l.find("ABC") == std::string::npos);  // personne n'est nomme au journal
    }
    {   // le salon dit le nom apres coup ; puis il en dit un autre ; puis il se tait
        Banc b;
        b.j.relu = true;
        b.c.presents = 3;
        b.Naitre(1);
        no::Ranger(b.c.nom[1], "~~~");
        for (int k = 0; k < 10; ++k) b.Image();
        CHECK(b.Point(1) && b.Point(1)->legende == ca::kLegende && b.j.Fois(kNom) == 0);
        no::Ranger(b.c.nom[1], "Luc");
        for (int k = 0; k < 10; ++k) b.Image();
        CHECK(b.Point(1) && b.Point(1)->pseudo == "Luc" && b.j.Fois(kNom) == 1 && b.j.Fois("BLIP_ADD_FOR_ENTITY") == 1);
        for (int k = 0; k < 1600; ++k) b.Image();
        CHECK(b.j.journal.back().find(" crees=1 ") != std::string::npos && b.j.journal.back().find(" noms=1") != std::string::npos);  // dit au journal, trente secondes plus tard
        no::Ranger(b.c.nom[1], "Ana");
        for (int k = 0; k < 10; ++k) { b.Image(); CHECK(b.j.poses.empty()); }  // jamais renomme : l'ancien part, et un autre ne nait que 200 ms plus tard
        for (int k = 0; k < 2; ++k) b.Image();
        CHECK(b.j.poses.size() == 1 && b.Point(1) && b.Point(1)->pseudo == "Ana" && b.Point(1)->corps && b.j.Fois("BLIP_ADD_FOR_ENTITY") == 2);
        b.c.nom[1][0] = 0;
        for (int k = 0; k < 200; ++k) b.Image();
        CHECK(b.Point(1) && b.Point(1)->pseudo == "Ana" && b.j.Fois(kNom) == 2);
        const int demandes = b.j.Fois("GET_BLIP_FROM_ENTITY");
        b.j.oublie = true;  // le jeu dit un instant que le point n'est plus la, puis on le retrouve sur lui : il garde son nom, sans rien lui redonner
        for (int k = 0; k < 101; ++k) b.Image();
        b.j.oublie = false;
        for (int k = 0; k < 201; ++k) b.Image();
        CHECK(b.j.Fois("GET_BLIP_FROM_ENTITY") > demandes && b.j.poses.size() == 1 && b.Point(1)->pseudo == "Ana" && b.j.Fois(kNom) == 2 && b.j.Fois("BLIP_ADD_FOR_ENTITY") == 2 && b.j.fautes.empty());
        const std::uint32_t meme = b.j.poses.empty() ? 0 : b.j.poses.begin()->first;
        b.j.poses.clear();  // un chargement vide la carte, et le jeu redonne le meme numero : c'est quand meme un point neuf
        b.j.dernier = meme - 1;
        no::Ranger(b.c.nom[1], "Ana");
        for (int k = 0; k < 101; ++k) b.Image();
        CHECK(b.j.poses.size() == 1 && b.j.poses.begin()->first == meme && b.Point(1) && b.Point(1)->pseudo == "Ana");
        const auto nes = [&] { return b.j.Fois("BLIP_ADD_FOR_ENTITY") + b.j.Fois("BLIP_ADD_FOR_COORDS"); };  // perdu deux fois sur ce personnage : a sa position
        const int deja = nes();
        for (int k = 0; k < 500; ++k) no::Ranger(b.c.nom[1], k % 2 ? "Un" : "Deux"), b.Image();  // dix secondes de pseudos qui changent a chaque image
        CHECK(nes() - deja >= 4 && nes() - deja <= 6 && b.j.fautes.empty());  // un autre point toutes les deux secondes, pas plus
    }
    {   // son personnage porte deja un point : « Ami » d'abord, le pseudo a l'image suivante
        Banc b;
        b.j.relu = true;
        b.c.presents = 3;
        no::Ranger(b.c.nom[1], "Luc");
        b.Naitre(1);
        b.j.poses[77] = {ca::kAmi, 0, Banc::Id(1), 0, 0, 0, {}, {}};
        b.Image();
        CHECK(b.Point(1) && b.Point(1)->legende == ca::kLegende && b.Point(1)->pseudo.empty());
        for (int k = 0; k < 200; ++k) b.Image();
        CHECK(b.j.poses.size() == 1 && b.Point(1)->pseudo == "Luc" && b.j.Fois(kNom) == 1 && b.j.fautes.empty());
    }
    // Les refus : un octet change dans chaque fonction, au debut, au milieu, a la fin ; le programme absent, illisible, deplace, trop court, ou sans rien a
    // relire ; la fonction absente ; le niveau 1. Toujours les points et « Ami », et jamais un pseudo donne au jeu.
    const auto refuse = [&](const char* quoi, bool phrase) {
        Banc b;
        for (int p = 0; p < 4; ++p) no::Ranger(b.c.nom[p], "Luc");
        if (!std::strcmp(quoi, "absente")) b.j.absentes.insert(shvi::sdk::EngineHash(kNom));
        b.Naitre(1);
        for (int k = 0; k < 200; ++k) b.Image();
        const bool bon = b.j.poses.size() == 3 && b.Point(1) && b.Point(1)->corps && b.Point(1)->legende == ca::kLegende && b.Point(1)->pseudo.empty() && b.j.Fois(kNom) == 0 && b.j.fautes.empty() && dit(b.j) == (phrase ? 1 : 0);
        if (!bon) std::printf("  %s\n", quoi);
        CHECK(bon);
    };
    for (const auto& f : programme.lues)
        for (const std::uint32_t o : {0u, f.octets / 2, f.octets - 1}) {
            programme.dedans[f.debut + o] ^= 1;
            refuse("un octet change", true);
            programme.dedans[f.debut + o] ^= 1;
        }
    for (const auto& [quoi, base] : std::initializer_list<std::pair<const char*, std::uint64_t>>{{"pas de programme", 0}, {"illisible", 0x1000}, {"deplace", programme.base + 1}, {"trop court", programme.base + 0x800}}) {
        ca::nom::Jeu().base = base;
        refuse(quoi, true);
        programme.Remettre();
    }
    ca::nom::Jeu().combien = 0;
    refuse("rien a relire", true);
    programme.Remettre();
    refuse("absente", true);
    Reglage("1");
    refuse("niveau 1", false);
    for (const char* const v : {"", "2", "3", "x"}) {  // sans reglage, ou avec un reglage qui n'existe pas : tout
        Reglage(v);
        Banc b;
        b.j.relu = true;
        no::Ranger(b.c.nom[2], "Luc");
        b.Image();
        CHECK(b.Point(2) && b.Point(2)->pseudo == "Luc" && b.j.Fois(kNom) == 1 && b.j.fautes.empty());
        programme.dedans[programme.lues[1].debut] ^= 1;  // une autre partie, et ce n'est plus le meme programme : il est relu a chaque partie
        ca::Retirer();
        b.j.relu = false;
        b.Image();
        CHECK(b.Point(2) && b.Point(2)->pseudo.empty() && b.Point(2)->legende == ca::kLegende && b.j.fautes.empty());
        programme.dedans[programme.lues[1].debut] ^= 1;
    }
    Reglage("");
}

// La fleche : ce que la table des styles doit dire pour qu'on en ajoute une, et a qui.
inline void FlecheSurLePoint() {
    constexpr std::uint32_t kF = 0x12345678u, kG = 0x9ABCDEF0u;
    const std::vector<Style> base{{ca::kAmi, 0, 3, {-1, -1}}, {ca::kGris, 0, 7, {-1}}, {ca::kCouleurs[0].jeu, 0, 7, {-1}}, {ca::kCouleurs[1].jeu, 0, 7, {-1}}, {ca::kCouleurs[2].jeu, 0, 7, {-1}}, {ca::kCouleurs[3].jeu, 0, 7, {-1}}, {0x11u, 0, 0, {}}};
    Programme p;
    const auto avec = [&](std::vector<Style> plus) { std::vector<Style> s = base; s.insert(s.end(), plus.begin(), plus.end()); return s; };
    const auto lu = [&](std::vector<Style> plus) { p.Ranger(avec(std::move(plus))); return ca::fleche::Chercher(); };
    const auto rien = [](const ca::fleche::Lu& f) { return !f.numero && !f.entrees && !f.tournent && !f.deja; };
    {   // laquelle ?
        CHECK(lu({}).numero == 0 && lu({}).entrees == 7 && lu({}).tournent == 0);
        const auto f = lu({{kF, 0, 0, {1}}});
        CHECK(f.numero == kF && f.options == 1 && f.entrees == 8 && f.tournent == 1 && !f.deja);
        CHECK(lu({{kF, 0, 9, {4}}}).numero == kF && lu({{kF, 0, 0, {2}}}).numero == kF);
        CHECK(lu({{kF, 0, 0, {2}}, {kG, 0, 0, {1}}}).numero == kG && lu({{kF, 0, 0, {4}}, {kG, 0, 0, {2}}}).numero == kF && lu({{kF, 0, 0, {4}}, {kG, 0, 0, {1}}}).numero == kF);
        for (const Style& x : {Style{kF, 0, 0, {0}}, Style{kF, 0, 0, {8}}, Style{kF, 0, 0, {-1}}, Style{kF, 0, 0, {1, -1}}, Style{kF, 0, 0, {-1, 1}}, Style{kF, 0x11u, 0, {1}}, Style{kF, kF, 0, {1}}, Style{kF, 0x99u, 0, {1}}, Style{kF, 0, 3, {1}}, Style{kF, 0, 7, {1}}})
            CHECK(lu({x}).numero == 0);  // elle ne tourne pas, elle fait autre chose, elle a un parent, ou elle enleverait le style ou la couleur
        std::vector<Style> s = base;
        s[0].effets = {-1, 2};
        p.Ranger(s);
        CHECK(ca::fleche::Chercher().deja && ca::fleche::Chercher().tournent == 1);
        s[0].effets = {-1}, s[0].parent = 0x11u, s[6].effets = {1}, s.push_back({kF, 0, 0, {1}});
        p.Ranger(s);
        CHECK(ca::fleche::Chercher().deja && ca::fleche::Chercher().numero == 0 && ca::fleche::Chercher().tournent == 3);  // le style de nos points tourne deja, par son parent
    }
    {   // les doutes : aucune fleche
        for (std::size_t k = 0; k < 6; ++k) {
            std::vector<Style> s = avec({{kF, 0, 0, {1}}});
            s.erase(s.begin() + static_cast<std::ptrdiff_t>(k));  // ce que nos points portent n'y est pas
            p.Ranger(s);
            CHECK(rien(ca::fleche::Chercher()));
        }
        p.Ranger(avec({{kF, 0, 0, {1}}}), false);
        CHECK(rien(ca::fleche::Chercher()));  // pas rangee
        p.Ranger(avec({{kF, 0, 0, {1}}, {kF, 0, 0, {1}}}));
        CHECK(rien(ca::fleche::Chercher()));  // deux fois le meme numero
        const auto change = [&](std::uint32_t ou, std::uint64_t v, std::size_t n) {
            p.Ranger(avec({{kF, 0, 0, {1}}}));
            CHECK(ca::fleche::Chercher().numero == kF);
            std::memcpy(p.dedans + ou, &v, n);
            CHECK(rien(ca::fleche::Chercher()));
        };
        change(Programme::kTable, 0, 8);                               // absente
        change(Programme::kTable, 0x1000, 8);                          // illisible
        change(Programme::kTable, p.base + Programme::kEntrees + 4, 8);  // deplacee
        change(Programme::kTable + 8, 0, 2);                           // vide
        change(Programme::kTable + 8, 0xFFFF, 2);                      // plus longue que la memoire
        change(Programme::kEffet + 0x38, p.base + 1, 8);               // un autre effet
        change(Programme::kEffet + 0x70, 0, 8);
        for (const auto& f : p.lues) change(f.debut + f.octets - 1, p.dedans[f.debut + f.octets - 1] ^ 1u, 1), p.dedans[f.debut + f.octets - 1] ^= 1;
        p.Ranger(avec({{kF, 0, 0, {1}}}));
        p.Mettre<std::uint64_t>(Programme::kListes, 0x1000);           // une liste d'effets illisible : elle ne compte pas, sans plus
        CHECK(ca::fleche::Chercher().entrees == 8);
    }
    {   // a qui ? a celui qui porte son point, et a lui seul : lui a un cap
        p.Ranger(avec({{kF, 0, 0, {1}}}));
        Banc b;
        b.j.relu = true;
        b.j.fleche = ca::fleche::kPoser ? kF : 0;
        std::vector<std::uint32_t> porte{ca::kCouleurs[1].jeu};
        if (ca::fleche::kPoser) porte.push_back(kF);
        const auto teintes = [&](int q) { const Pose* const x = b.Point(q); return x ? x->couleurs : std::vector<std::uint32_t>{}; };
        b.Naitre(1);
        b.Image();
        CHECK(teintes(1) == porte && teintes(2) == std::vector<std::uint32_t>{ca::kCouleurs[2].jeu});
        const int fois = b.j.Fois("BLIP_ADD_MODIFIER");
        for (int k = 0; k < 300; ++k) b.Aller(1, static_cast<float>(k), 0, 0), b.Image();
        CHECK(b.j.Fois("BLIP_ADD_MODIFIER") == fois);  // une fois par point
        b.Effacer(1);
        b.Image();
        CHECK(teintes(1) == std::vector<std::uint32_t>{ca::kCouleurs[1].jeu});  // loin : personne ne donne son cap au jeu
        b.Naitre(1, 777);
        b.Image();
        CHECK(teintes(1) == porte);
        CHECK(std::count_if(b.j.journal.begin(), b.j.journal.end(), [](const std::string& l) { return l == "carte : fleche=12345678 options=1 deja=0 ; 8 styles lus, 1 tournent"; }) == 1);
        ca::Retirer();
        CHECK(b.j.poses.empty() && b.j.fautes.empty());
        p.Ranger(base);  // une autre partie, une autre table : relue, et plus de fleche
        b.j.fleche = 0;
        b.Image();
        CHECK(teintes(1) == std::vector<std::uint32_t>{ca::kCouleurs[1].jeu} && b.j.fautes.empty());
    }
    p.Ranger(avec({{kF, 0, 0, {1}}}));
    Reglage("1");
    {
        Banc b;
        b.Naitre(1);
        b.Image();
        CHECK(b.Point(1) && b.Point(1)->couleurs.size() == 1 && b.j.fautes.empty());  // niveau 1 : les points, sans pseudo et sans fleche
        for (const auto& l : b.j.journal) CHECK(l.find("fleche") == std::string::npos);
    }
    Reglage("");
}

// Au hasard, longtemps : ce qui doit rester vrai a chaque image.
inline void Hasard(bool pseudos) {
    std::mt19937 de(1160);
    const auto un = [&](int n) { return static_cast<int>(de() % static_cast<unsigned>(n)); };
    const std::unique_ptr<Programme> programme(pseudos ? new Programme : nullptr);
    Banc b;
    b.j.relu = pseudos;
    std::uint64_t id = 1000;
    int trous = 0, fins = 0, nommes = 0;
    const std::uint32_t debut = b.t;
    for (int k = 0; k < 200000; ++k) {
        const int p = 1 + un(3);
        switch (un(400)) {
            case 0: case 1: case 2: if (!b.c.pantin[p].lo) b.Naitre(p, ++id); break;
            case 3: case 4: if (b.c.pantin[p].lo) b.Effacer(p, un(2) != 0); break;
            case 5: if (b.c.pantin[p].lo) b.Effacer(p), b.Naitre(p, ++id); break;
            case 6: b.c.presents ^= 1u << p; if (!(b.c.presents >> p & 1u) && b.c.pantin[p].lo) b.Effacer(p); break;
            case 7: b.c.etat[p].drapeaux ^= HNH_VIVANT; break;
            case 8: b.c.frais[p] = !b.c.frais[p]; break;
            case 9: b.j.refusePorte = !un(4); break;
            case 10: b.j.refuseTout = !un(8); break;
            case 11: if (!un(5)) b.j.poses.clear(); break;
            case 12: if (!un(20)) ca::Retirer(), ++fins; break;
            case 13: if (!un(10)) no::Ranger(b.c.nom[p], std::string(static_cast<std::size_t>(un(30)), static_cast<char>('a' + un(26)))); break;
            default: b.Aller(p, b.c.etat[p].pos[0] + 1, b.c.etat[p].pos[1], 5);
        }
        b.Image(static_cast<std::uint32_t>(5 + un(40)));
        std::size_t presents = 0;
        for (int q = 1; q < 4; ++q) presents += b.c.presents >> q & 1u;
        if (b.j.poses.size() > presents) { CHECK(!"jamais plus d'un point par joueur"); break; }
        std::set<std::uint64_t> porteurs;
        bool double_ = false;
        for (const auto& [n, x] : b.j.poses) double_ = double_ || (x.corps && !porteurs.insert(x.corps).second);
        if (double_) { CHECK(!"deux points sur le meme personnage"); break; }
        for (const auto& [n, x] : b.j.poses) nommes += !x.pseudo.empty();
        trous += b.j.poses.size() < presents;
    }
    const std::uint32_t duree = b.t - debut;
    ca::Retirer();
    CHECK(b.j.poses.empty() && b.j.fautes.empty());
    for (const auto& f : b.j.fautes) std::printf("  %s\n", f.c_str());
    CHECK(trous > 0 && fins > 0 && (nommes > 10000) == pseudos);  // les refus, les silences, les fins et les pseudos ont bien ete joues
    int lignes = 0;
    for (const auto& l : b.j.journal) lignes += l.rfind("hnh_carte1160 ", 0) == 0;
    CHECK(lignes > 10 && lignes <= static_cast<int>(duree / ca::kJournal) + 2 * (fins + 1) + 1);  // une toutes les trente secondes au plus, la premiere et la derniere de chaque partie
}

// Un pseudo venu d'un autre PC.
inline void Pseudos() {
    const auto propre = [](std::string_view s) { char n[24]; std::memset(n, 'x', sizeof(n)); no::Ranger(n, s); CHECK(n[23] == 0); return std::string(n); };
    CHECK(propre("Zoé") == "Zoé" && propre("").empty() && propre("  Luc  ") == "Luc" && propre("秋 🚗") == "秋 🚗");
    CHECK(propre("~r~Rouge~s~<b>gras</b>") == "rRougesbgras/b");
    CHECK(propre("a\nb\tc\x01" "d\x7F") == "a b c d" && propre("\xE2\x80\xAE" "cod\xE2\x80\x8B" "e") == "code");
    CHECK(propre("\xFF\xC3").empty() && propre("ab\xC3") == "ab" && propre("~~~<<<>>>").empty());
    CHECK(propre(std::string(200, 'A')).size() <= 23 && propre("ABCDEFGHIJKLMNOPQRSTUVé").size() == 22);  // la lettre qui depasse part entiere
    CHECK(hnh_online::lignes::Utf8(propre("éééééééééééééééééééé")) && hnh_online::lignes::Utf8(propre("🚗🚗🚗🚗🚗🚗🚗🚗🚗🚗")));
    std::mt19937 de(7);
    for (int k = 0; k < 20000; ++k) {
        std::string s(de() % 64, ' ');
        for (char& x : s) x = static_cast<char>(de());
        const std::string r = propre(s);
        if (r.size() > 23 || !hnh_online::lignes::Utf8(r) || r.find_first_of("~<>\n\r\t") != std::string::npos) { CHECK(!"un pseudo sale est passe"); break; }
    }
}

// Au-dessus des tetes : ou, a quelle distance, blesse ou non ; et tout ce qui le cache.
inline void AuDessusDesTetes() {
    Banc b;
    no::Cadre cadre{};
    no::M().cadre = &cadre;
    const no::Trame& r = cadre.trame;
    const auto image = [&](int n = 1) { while (n--) { b.t += 20; b.c.temps_ms = b.t; no::tour(b.c); } };
    b.Aller(0, 0, 0, 5);
    b.Aller(1, 30, 40, 5);
    b.Aller(2, 0, 400, 5);
    b.Naitre(1);
    b.Naitre(2);  // un personnage encore la, mais loin
    no::Ranger(b.c.nom[1], "Zoé");
    image();
    CHECK(r.version == 1160 && r.visibles == 2 && cadre.sequence == 2 && std::string(r.amis[1].nom) == "Zoé" && r.amis[1].metres == 50);
    CHECK(std::fabs(r.amis[1].x - 0.8f) < 1e-4f && std::fabs(r.amis[1].y - 0.1f) < 1e-4f && r.amis[1].force == 1 && r.amis[1].vie < 0);
    int avant = b.j.Total();
    image(500);  // dix secondes
    const int dix = b.j.Total() - avant;
    CHECK(dix >= 1000 && dix <= 1000 + 40 + 200 + 4);
    const int regards = b.j.Fois("HAS_ENTITY_CLEAR_LOS_TO_COORD");
    CHECK(regards >= 38 && regards <= 41 && std::fabs(b.j.regard - no::kMurPied) < 1e-3f);  // quatre par seconde, a une image pres
    b.c.assis[1] = 7;  // dans sa voiture, moi a pied : le regard passe au-dessus du toit
    image(25);
    CHECK(r.visibles == 2 && std::fabs(b.j.regard - no::kMurAssis) < 1e-3f);
    b.c.assis[1] = 0;
    // blesse, puis mort
    b.c.etat[1].sante = 400;
    image();
    CHECK(std::fabs(r.amis[1].vie - 0.4f) < 1e-4f);
    b.c.etat[1].drapeaux = 0;
    image();
    CHECK(r.visibles == 2 && r.amis[1].vie == 0);
    b.c.etat[1].drapeaux = HNH_VIVANT;
    // un mur : cache en moins d'une demi-seconde, puis revenu ; dans la meme voiture que moi, le mur ne compte pas
    b.j.mur = true;
    image(25);
    CHECK(r.visibles == 0);
    avant = b.j.Total();
    image(50);
    CHECK(b.j.Total() - avant <= 2 * 4 + 20 + 2);  // cache : ou il est et le mur, quatre fois par seconde ; la camera ; rien d'autre
    b.c.assis[0] = b.c.assis[1] = 3;
    image(12);
    CHECK(r.visibles == 2);
    b.c.assis[0] = b.c.assis[1] = 0;
    b.j.mur = false;
    image(25);
    CHECK(r.visibles == 2 && r.amis[1].force == 1);
    // de loin : de plus en plus pale, puis rien, et plus un appel
    b.Aller(1, 0, 120, 5);
    image();
    CHECK(r.visibles == 0);  // hors de l'image
    b.Aller(1, 0, 0, 125);
    image();
    CHECK(r.visibles == 2 && r.amis[1].metres == 120 && std::fabs(r.amis[1].force - 0.5f) < 1e-3f);
    b.Aller(1, 0, 0, 300);
    image();
    CHECK(r.visibles == 0);
    avant = b.j.Total();
    std::uint32_t suite = cadre.sequence;
    image(100);
    CHECK(b.j.Total() == avant && cadre.sequence == suite);
    // le menu ouvert, ou une autre fenetre devant ; une scene ; un ecran noir ; derriere moi ; plus personne au bout de la poignee
    b.Aller(1, 5, 5, 5);
    image();
    CHECK(r.visibles == 2);
    b.c.enfoncee = nullptr;
    image();
    CHECK(r.visibles == 0);
    avant = b.j.Total();
    suite = cadre.sequence;
    image(100);
    CHECK(b.j.Total() == avant && cadre.sequence == suite);
    b.c.enfoncee = [](int) { return false; };
    image();
    CHECK(r.visibles == 2);
    for (bool Jeu::*quoi : {&Jeu::camera, &Jeu::noir, &Jeu::derriere}) {
        b.j.*quoi = !(b.j.*quoi);
        image(6);
        CHECK(r.visibles == 0);
        b.j.*quoi = !(b.j.*quoi);
        image(6);
        CHECK(r.visibles == 2);
    }
    b.j.corps.erase(Banc::Id(1));
    image();
    CHECK(r.visibles == 0);
    b.Naitre(1);
    image();
    CHECK(r.visibles == 2);
    // un depart, un silence, une position folle, la fin
    b.c.presents = 1;
    image();
    CHECK(r.visibles == 0);
    b.c.presents = 15;
    b.c.etat[1].pos[0] = std::numeric_limits<float>::quiet_NaN();
    image();
    CHECK(r.visibles == 0);
    b.Aller(1, 5, 5, 5);
    image();
    CHECK(r.visibles == 2);
    no::tout_retirer(b.c);
    CHECK(r.visibles == 0 && cadre.sequence % 2 == 0);
    CHECK(b.j.fautes.empty());
}

// Sans canal du launcher : rien n'est demande au jeu. Un nom de canal truque n'ouvre rien. Le vrai s'ouvre, et le launcher y lit ce que le menu ecrit.
inline void Canal() {
    Banc b;
    b.Naitre(1);
    const auto image = [&] { b.t += 20; b.c.temps_ms = b.t; no::tour(b.c); };
    // Classique et stable tournent en meme temps : chacun ses canaux. Les huit premiers chiffres sont le numero de ce programme.
    wchar_t numero[9] = {};
    std::swprintf(numero, 9, L"%08x", static_cast<unsigned>(_getpid()));
    const std::wstring debut = L"Local\\HNH-Noms-", nous = debut + numero, vrai = nous + L"00112233445566778899aabb";
    const auto creer = [](const std::wstring& nom) {
        return CreateFileMappingW(reinterpret_cast<void*>(static_cast<std::intptr_t>(-1)), nullptr, 4, 0, static_cast<unsigned long>(sizeof(no::Cadre)), nom.c_str());
    };
    int crees = 0;
    // Le canal au nom truque existe vraiment, quand Windows en veut : ce n'est pas son absence qui protege. Le dernier, lui, n'existe pas.
    for (const auto& [faux, existe] : std::initializer_list<std::pair<std::wstring, bool>>{{L"", false}, {debut, false}, {L"Global\\HNH-Noms-" + std::wstring(numero) + L"00112233445566778899aabb", false},
                                       {nous + L"00112233445566778899AABB", true}, {vrai + L"0", true}, {nous + L"00112233445566778899aab\\", true}, {nous + L"ffffffffffffffffffffffff", false}}) {
        void* const vraiment = existe ? creer(faux) : nullptr;
        crees += vraiment != nullptr;
        _wputenv_s(L"HNH_NOMS_HNH", faux.c_str());
        no::M() = {};
        image();
        CHECK(no::M().cadre == nullptr && b.j.Total() == 0);
        if (vraiment) CloseHandle(vraiment);
    }
    CHECK(crees >= 2);
    CHECK(vrai.size() == debut.size() + 32);
    void* const carte = creer(vrai);
    auto* const lu = carte ? static_cast<no::Cadre*>(MapViewOfFile(carte, 4 /* lecture */, 0, 0, sizeof(no::Cadre))) : nullptr;
    _wputenv_s(L"HNH_NOMS_HNH", vrai.c_str());
    no::M() = {};
    image();
    CHECK(lu && no::M().cadre && lu->sequence == 2 && lu->trame.version == 1160 && lu->trame.visibles == 2);
    _wputenv_s(L"HNH_NOMS_HNH", L"");
    no::M() = {};
    CHECK(b.j.fautes.empty());
}

// Ce que cela coute, en appels au jeu par seconde : trois amis proches, puis trois amis loin qui roulent.
inline void Compte() {
    Banc b;
    no::Cadre cadre{};
    no::M().cadre = &cadre;
    b.Aller(0, 0, 0, 5);
    for (int p = 1; p < 4; ++p) b.Aller(p, 5.0f * static_cast<float>(p), 10, 5), b.Naitre(p);
    const auto dix = [&](bool noms) {
        const int avant = b.j.Total();
        for (int k = 0; k < 600; ++k) {
            for (int p = 1; p < 4; ++p) b.Aller(p, b.c.etat[p].pos[0] + (b.c.pantin[p].lo ? k % 2 ? 0.1f : -0.1f : 0.5f), b.c.etat[p].pos[1], 5);
            b.Image(k % 3 ? 17 : 16);
            if (noms) no::tour(b.c);
        }
        return (b.j.Total() - avant + 9) / 10;
    };
    dix(true);
    const int prochesCarte = dix(false), proches = dix(true);
    for (int p = 1; p < 4; ++p) b.Effacer(p);
    dix(true);
    const int loin = dix(true);
    CHECK(prochesCarte <= 2 && proches <= 60 * 6 + 40 && loin <= 66);
    std::printf("carte et noms : appels au jeu par seconde a 60 images : trois amis proches %d (carte %d, noms %d), trois amis loin %d\n", proches, prochesCarte, proches - prochesCarte, loin);
    CHECK(b.j.fautes.empty());
}

inline void Tout() {
    const char* const v = std::getenv("HNH_JOUEURS_CARTE");
    const std::string avant = v ? v : "";
    Reglage("");
    ProchePuisLoin();
    QuatreJoueurs();
    Refus();
    Replis();
    Coupee();
    OuEstLeJeu();
    PseudoSurLePoint();
    FlecheSurLePoint();
    Hasard(false);
    Hasard(true);
    Pseudos();
    AuDessusDesTetes();
    Canal();
    Compte();
    ca::M() = {};
    no::M() = {};
    hnh_online::reperes::M() = {};
    hnh_online::AvantEffacer() = nullptr;
    Reglage(avant.c_str());
}

}  // namespace cartes
