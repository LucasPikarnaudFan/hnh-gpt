// SPDX-License-Identifier: GPL-3.0-or-later
// La circulation commune (hnh_online_circulation.hpp) sur plusieurs PC imites, avec la rue et le cable de hnh_online_monde_tests.hpp. Ici s'ajoute la tole :
// pneus, vitres, portes, reservoir, phares, sirene, couleur, assiette, ancre, et des regles plus dures que celles du vrai jeu quand on ne les connait pas.
// Ces essais n'appellent rien de hnh_online_circulation.hpp : compiles contre les sources de la 1.16.0, ils montrent ce qui y manque.
#pragma once
#include "hnh_online_monde_tests.hpp"
#if __has_include("hnh_online_circulation.hpp")
#define HNH_AVEC_CIRCULATION 1
#endif

namespace circuler {

using foule::Ame;
using foule::Nuit;
using quatre::E;
using quatre::Etre;
using quatre::Fait;
using quatre::g_m;
using quatre::kPcs;
using quatre::Monde;
using quatre::Ref;
using quatre::Soiree;
using quatre::V3;
using quatre::Vec;
namespace mo = hnh_online::monde;
namespace ta = hnh_online::tables;
namespace ve = hnh_online::vehicules;

constexpr std::uint64_t kBateau = quatre::kCamion, kPolice = quatre::kTaxi, kMoto = quatre::kDeux, kVolee = 0xC0DE0008ull;  // aucun ne sert a la rue des essais (six voitures : 0 a 5)

// ================================================================== la tole
struct Tole {
    std::uint8_t creves = 0, jantes = 0, brisees = 0, arrachees = 0, ouvertes = 0;
    float reservoir = 1, tangage = 0, roulis = 0;
    int phares = 0;
    bool sirene = false, ancree = false, prive = false, feu = false, muette = false;
    std::uint32_t version = 0;
    int explosions = 0, ordres = 0, reparations = 0, peintures = 0;
    std::uint32_t assisA = 0;           // quelqu'un vient d'y etre assis
};
std::map<std::pair<const Monde*, std::uint64_t>, Tole> g_toles;
int g_vides = 0;                                 // une voiture nee il y a moins d'une seconde et quatre dixiemes, lancee sans personne au volant
int g_tropTot = 0, g_suite = 0, g_souffles = 0;  // assis dans une voiture de moins d'une seconde ; puis poussee aussitot : la suite qui a ferme le jeu
bool g_lent = false;                             // le jeu ne simplifie pas quelqu'un au moment ou il nait, mais une demi-seconde apres
Tole& T(const Monde& m, std::uint64_t id) { return g_toles[{&m, id}]; }
Tole& T(const std::uint64_t* a) { return T(*g_m, a[0]); }

bool Simplifie(const Ref& r) {
    const Etre* e = g_m ? g_m->Lui(r) : nullptr;
    if (!e || e->voiture || ve::Long(ve::Moins(e->pos, g_m->Moi().pos)) <= foule::g_simple) return false;
    return !g_lent || !e->neeA || g_m->ms - e->neeA > 500;
}
// Un ordre sur l'etat d'une voiture : elle existe, elle n'est pas morte, et le jeu a fini de la faire naitre.
Tole* Ordre(Monde& m, const std::uint64_t* a, const char* quoi) {
    const Etre* e = E(m, a);
    if (!e) return nullptr;
    if (!e->voiture) return m.Faute(std::string(quoi) + " : ce n'est pas une voiture"), nullptr;
    if (e->mort) m.Faute(std::string(quoi) + " : ordre a une epave");
    if (e->aNous && e->neeA && m.ms - e->neeA < 1000) m.Faute(std::string(quoi) + " : ordre a une voiture que le jeu n'a pas fini de faire naitre");
    ++T(a).ordres;
    return &T(a);
}
void Bit(std::uint8_t& ou, std::uint64_t k, bool oui) { ou = static_cast<std::uint8_t>(oui ? ou | 1u << k : ou & ~(1u << k)); }

std::uint64_t* (*g_avant)() = nullptr;
std::int32_t (*g_connue)(std::uint64_t) = nullptr;
const std::unordered_map<std::uint64_t, Fait>& Fonctions() {
    static const std::unordered_map<std::uint64_t, Fait> f = [] {
        std::unordered_map<std::uint64_t, Fait> t;
        const auto n = [&t](const char* nom, Fait q) { t[shvi::sdk::EngineHash(nom)] = q; };
        n("GET_VEHICLE_PETROL_TANK_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (E(m, a)) r[0] = shvi_f2u(T(a).reservoir); });
        n("SET_VEHICLE_PETROL_TANK_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Tole* o = Ordre(m, a, "reservoir")) o->reservoir = shvi_u2f(a[2]); });
        n("SET_VEHICLE_BODY_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            Etre* e = E(m, a);
            if (Ordre(m, a, "carrosserie")) { if (shvi_u2f(a[2]) > e->caisse + 0.001f) m.Faute("une sante remonte toute seule"); e->caisse = shvi_u2f(a[2]); }
        });
        n("SET_VEHICLE_ENGINE_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            Etre* e = E(m, a);
            if (!Ordre(m, a, "moteur")) return;
            e->moteur = shvi_u2f(a[2]);
            e->feuA = e->moteur > 0.05f ? 0 : m.ms + 3000;
        });
        n("IS_VEHICLE_TYRE_BURST", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            if (!E(m, a)) return;
            if (a[2] > 7) return m.Faute("un pneu hors de la table du jeu");
            r[0] = (a[3] & 1 ? T(a).jantes : T(a).creves) >> a[2] & 1;
        });
        n("SET_VEHICLE_TYRE_BURST", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            if (a[2] > 7) return m.Faute("un pneu hors de la table du jeu");
            if (Tole* o = Ordre(m, a, "pneu")) { Bit(o->creves, a[2], true); if (a[3] & 1) Bit(o->jantes, a[2], true); }
        });
        n("IS_VEHICLE_WINDOW_INTACT", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            const Etre* e = E(m, a);
            if (!e) return;
            if (a[2] > 11) return m.Faute("une vitre hors de la table du jeu");
            r[0] = e->modele != kMoto && !(T(a).brisees >> a[2] & 1);  // une moto n'a pas de vitres : aucune n'est intacte
        });
        const Fait briser = [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            if (a[2] > 7) return m.Faute("une vitre hors de la table du jeu");
            if (Tole* o = Ordre(m, a, "vitre")) { if (E(m, a)->modele == kMoto) m.Faute("une vitre de moto est brisee"); Bit(o->brisees, a[2], true); }
        };
        n("_0x6E20D1C36CF323AE", briser);
        n("REMOVE_VEHICLE_WINDOW", briser);
        n("_IS_VEHICLE_DOOR_BROKEN", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (E(m, a)) r[0] = T(a).arrachees >> (a[2] & 7) & 1; });
        n("_0x098A5D55219FEBD4", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (E(m, a)) r[0] = shvi_f2u(T(a).ouvertes >> (a[2] & 7) & 1 ? 0.9f : 0.0f); });
        n("SET_VEHICLE_DOOR_OPEN", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Tole* o = Ordre(m, a, "porte")) Bit(o->ouvertes, a[2] & 7, true); });
        n("SET_VEHICLE_DOOR_SHUT", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Tole* o = Ordre(m, a, "porte")) Bit(o->ouvertes, a[2] & 7, false); });
        n("SET_VEHICLE_DOOR_BROKEN", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Tole* o = Ordre(m, a, "porte")) Bit(o->arrachees, a[2] & 7, true), Bit(o->ouvertes, a[2] & 7, false); });
        n("IS_ENTITY_ON_FIRE", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (const Etre* e = E(m, a)) r[0] = T(a).feu || e->feuA; });
        n("SET_VEHICLE_FIXED", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            Tole* o = Ordre(m, a, "reparation");
            if (!o) return;
            Etre* e = E(m, a);
            e->caisse = e->moteur = o->reservoir = 1, e->feuA = 0;
            o->creves = o->jantes = o->brisees = o->arrachees = o->ouvertes = 0, o->feu = false;
            ++o->reparations;
        });
        n("SET_VEHICLE_LIGHTS", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (E(m, a)) T(a).phares = static_cast<int>(a[2]); });
        n("IS_VEHICLE_SIREN_ON", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (E(m, a)) r[0] = T(a).sirene; });
        n("_0x1B9107B9A2DDFF65", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Tole* o = Ordre(m, a, "sirene")) o->sirene = a[2] & 1; });
        n("SET_BOAT_ANCHOR", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            const Etre* e = E(m, a);
            if (!e) return;
            if (e->modele != kBateau) m.Faute("une ancre a ce qui n'est pas un bateau");
            T(a).ancree = a[2] & 1;
        });
        n("IS_THIS_MODEL_A_BOAT", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { r[0] = a[0] == kBateau; });
        n("_0x535078529427C5E3", [](Monde&, const std::uint64_t*, std::uint64_t*) {});
        n("HNH_GARAGE_VERSION", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (E(m, a)) r[0] = T(a).version; });
        n("_0x6641A3E95C5A9BCF", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Tole* o = Ordre(m, a, "peinture")) o->version = static_cast<std::uint32_t>(a[2]), ++o->peintures; });
        n("SET_ENTITY_ONLY_DAMAGED_BY_PLAYER", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { g_avant(); if (E(m, a)) T(a).prive = a[2] & 1; });
        n("GET_ENTITY_ROTATION", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (const Etre* e = E(m, a)) quatre::Rend(r, V3{T(a).tangage, T(a).roulis, std::remainder(e->cap, 6.2831853f)}); });
        n("SET_ENTITY_ROTATION", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            const V3 b = Vec(a + 2);
            const std::uint32_t assis = T(a).assisA;
            T(a).tangage = b.x, T(a).roulis = b.y;
            g_avant();
            g_suite += assis && m.ms - assis < 386;
        });
        n("SET_ENTITY_VELOCITY", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            if (const Etre* e = E(m, a); e && e->voiture && e->aNous && e->neeA && m.ms - e->neeA < 1400 && !m.Assis(a[0], ve::kVolant)) {
                float x = 0, y = 0;
                const auto xy = static_cast<std::uint64_t>(a[2]);
                std::memcpy(&x, &xy, 4), std::memcpy(&y, reinterpret_cast<const char*>(&xy) + 4, 4);
                g_vides += std::hypot(x, y) > 0.5f;
            }
            g_suite += T(a).assisA && m.ms - T(a).assisA < 386;
            g_avant();
        });
        n("SET_PED_INTO_VEHICLE", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            const Etre *p = E(m, a), *v = E(m, a + 2);
            if (v && v->aNous && v->neeA && m.ms - v->neeA < 1000) ++g_tropTot;
            if (v) T(m, a[2]).assisA = m.ms;
            // Au loin, ce n'est pas la distance qui interdit l'ordre, c'est l'etat du personnage : le vrai jeu ne regarde que cela.
            if (p && v && !Simplifie(Ref{a[0], a[1]}) && ve::Long(ve::Moins(p->pos, m.Moi().pos)) > 80) return m.Monter(a[0], a[2], static_cast<int>(a[4]));
            g_avant();
            (void)r;
        });
        n("EXPLODE_VEHICLE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            const Etre* e = E(m, a);
            if (!e) return;
            Tole& o = T(a);
            if (e->mort || o.explosions) m.Faute("une voiture saute deux fois");
            if (o.prive) m.Faute("une voiture que seul le joueur peut abimer ne saute pas");
            ++o.explosions;
            o.muette = !(a[2] & 1) && (a[3] & 1);
            const int avant = m.souffles;
            m.Exploser(a[0]);
            if (o.muette && m.souffles != avant) m.Faute("une epave qui arrive blesse le joueur"), ++g_souffles;
        });
        return t;
    }();
    return f;
}
const shvi_api& LeJeu() {
    static shvi_api jeu;
    jeu = foule::LeJeu();
    g_avant = jeu.native_call;
    g_connue = jeu.native_exists;
    jeu.native_call = []() -> std::uint64_t* {
        const auto it = Fonctions().find(quatre::g_nom);
        if (it == Fonctions().end()) return g_avant();
        quatre::g_cases.resize(24);
        const std::vector<std::uint64_t> a(quatre::g_cases.begin(), quatre::g_cases.end());
        std::memset(quatre::g_rendu, 0, sizeof(quatre::g_rendu));
        ++g_m->appels;
        it->second(*g_m, a.data(), quatre::g_rendu);
        return quatre::g_rendu;
    };
    jeu.native_exists = [](std::uint64_t h) -> std::int32_t { return g_connue(h) || (Fonctions().count(h) && h != g_m->absente && !g_m->coupees.count(h)) ? 1 : 0; };
    return jeu;
}

// L'hote de la 1.16.1 : une voiture de la foule n'est prise qu'une fois. La premiere annonce arrivee gagne, trente secondes ; l'autre est jetee sans rien dire.
std::vector<HnhEvenement> g_prises;
int g_jetees = 0;
void* Fonction(const char* nom) {
    static std::int32_t (*suite)(const HnhEvenement*) = nullptr;
    void* const f = foule::Fonction(nom);
    if (std::string(nom) != "hnh_online_envoyer_evenement") return f;
    suite = reinterpret_cast<std::int32_t (*)(const HnhEvenement*)>(f);
    return reinterpret_cast<void*>(+[](const HnhEvenement* e) -> std::int32_t {
        if (e->sorte != HNH_EV_MESSAGE || e->numero >> 16 != 0x4856u) return suite(e);
        HnhEvenement m = *e;
        m.de = static_cast<std::uint32_t>(quatre::g_qui);
        const auto juger = [m] {
            for (const HnhEvenement& p : g_prises) if (p.a == m.a && p.de != m.de) return ++g_jetees, false;
            g_prises.push_back(m);
            quatre::g_c->Trancher(m);
            return true;
        };
        if (!quatre::g_qui) return juger() ? 0 : -4;
        quatre::g_c->Dans(quatre::g_c->kTrajet, [juger] { juger(); });
        return 0;
    });
}

// Le jeu garde-t-il la « place d'avant » de ceux qu'il simplifie (tables::SePose) ? Personne ne l'a lu : non, le pire, ou oui (HNH_BANC_PLACE=garde).
bool PlaceGardee() { const char* v = std::getenv("HNH_BANC_PLACE"); return v && std::strcmp(v, "garde") == 0; }
struct Rue : Nuit {
    std::vector<HnhEvenement> demandes;
    Rue() {
        g_prises.clear(), g_jetees = 0;
        for (int k = 0; k < kPcs; ++k) s.P(k).partie.Brancher({[] { return true; }, [] { return true; }, Fonction});
        g_toles.clear();
        g_vides = g_tropTot = g_suite = g_souffles = 0;
        g_lent = false;
        ta::Essai().simplifie = Simplifie;
        if (PlaceGardee()) ta::Essai().sansPlace = [](const Ref&) { return false; };
    }
    ~Rue() { g_toles.clear(); }
    Monde& Hote() { return s.P(0).monde; }
    Monde& Chez(int k) { return s.P(k).monde; }
    // La copie, chez k, de cette voiture du maitre ; 0 : aucune.
    std::uint64_t Copie(int k, std::uint64_t vraie) {
        for (const auto& [cle, c] : s.P(k).foule.copies)
            if (c.etape == mo::Etape::kLa)
                for (const auto& [r, v] : s.P(static_cast<int>(cle >> 16)).foule.suivies) if (v.r.lo == vraie && v.e.numero == (cle & 0xFFFFu)) return c.r.lo;
        return 0;
    }
    template <class F> bool Attendre(std::uint32_t auPlus, F&& vrai, std::uint32_t* combien = nullptr) {
        for (std::uint32_t k = 0; k <= auPlus; k += 50) {
            if (vrai()) { if (combien) *combien = k; return true; }
            Passe(50);
        }
        return false;
    }
    // Pres de l'invite, au bord de la route : rien d'autre n'y passe.
    std::uint64_t Garer(std::uint64_t id, std::uint64_t modele, const V3& ou, float cap = 0) { Auto(0, id, modele, ou, cap, 0, 0); return id; }
};
// Le noyau 1.16.1 porte quatre-vingt-seize entites par joueur, si ce banc sait le dire.
template <class N> void Large(N& n) { if constexpr (requires { n.reseau.parJoueur; }) n.reseau.parJoueur = 96; }
bool Pareil(Rue& n, int k, std::uint64_t vraie, std::string& quoi) {
    const std::uint64_t copie = n.Copie(k, vraie);
    if (!copie) return quoi = "pas de copie", false;
    const Etre &a = n.Hote().etres[vraie], &b = n.Chez(k).etres[copie];
    const Tole &x = T(n.Hote(), vraie), &y = T(n.Chez(k), copie);
    char l[200];
    std::snprintf(l, sizeof(l), "caisse %.2f/%.2f moteur %.2f/%.2f pneus %x/%x vitres %x/%x arrachees %x/%x ouvertes %x/%x", a.caisse, b.caisse, a.moteur, b.moteur, x.creves, y.creves, x.brisees, y.brisees,
                  x.arrachees, y.arrachees, x.ouvertes, y.ouvertes);
    quoi = l;
    return std::fabs(a.caisse - b.caisse) < 0.03f && std::fabs(a.moteur - b.moteur) < 0.11f && x.creves == y.creves && x.brisees == y.brisees && x.arrachees == y.arrachees && x.ouvertes == y.ouvertes;
}

// ================================================================== 1. les degats
void Etats() {
    Rue n;
    n.Ville(0, {100, 95, 30});
    const std::uint64_t garee = n.Garer(500, 0xC0DE0001ull, {112, 66, 30}), moto = n.Garer(501, kMoto, {118, 66, 30});
    T(n.Hote(), moto).creves = 1;
    n.Commencer({1, 2}, 62000);
    const std::uint64_t roule = 303;
    std::string quoi;
    CHECK(n.Copie(1, garee) && n.Copie(1, roule) && n.Copie(2, garee) && n.Copie(1, moto));
    CHECK(n.Attendre(4000, [&] { return T(n.Chez(1), n.Copie(1, moto)).creves == 1; }));  // creve avant qu'il n'arrive
    for (const std::uint64_t v : {garee, roule}) {
        Etre& e = n.Hote().etres[v];
        Tole& o = T(n.Hote(), v);
        e.caisse = 0.62f, e.moteur = 0.41f, o.creves = 0b010001, o.brisees = 0b1100, o.arrachees = 0b10, o.ouvertes = 0b100000;
        std::uint32_t ms = 0;
        const bool un = n.Attendre(4000, [&] { return Pareil(n, 1, v, quoi); }, &ms), deux = n.Attendre(1000, [&] { return Pareil(n, 2, v, quoi); });
        std::printf("  degats, %s : %s au bout de %u ms ; %s\n", v == garee ? "garee" : "elle roule", un && deux ? "les memes chez les trois" : "PAS les memes", ms, quoi.c_str());
        CHECK(un && deux);
        const int ordres = T(n.Chez(1), n.Copie(1, v)).ordres;
        n.Passe(5000);
        CHECK(T(n.Chez(1), n.Copie(1, v)).ordres == ordres && Pareil(n, 1, v, quoi));  // une fois posee, plus rien
        // Un second choc, puis elle est reparee.
        e.caisse = 0.35f, o.creves |= 0b100000;
        CHECK(n.Attendre(4000, [&] { return Pareil(n, 1, v, quoi); }));
        e.caisse = e.moteur = 1, o = {};
        CHECK(n.Attendre(6000, [&] { return Pareil(n, 1, v, quoi); }) && T(n.Chez(1), n.Copie(1, v)).reparations == 1);
    }
    CHECK(T(n.Chez(1), n.Copie(1, moto)).brisees == 0 && n.Fautes("les degats de la foule"));
    n.s.Quitter(1);
    n.Passe(8000);
    CHECK(n.Vide(1, "les degats de la foule"));
}

// ================================================================== 2. les explosions et les epaves
void Epaves() {
    Rue n;
    n.Ville(0, {100, 95, 30});
    const std::uint64_t vieille = n.Garer(500, 0xC0DE0002ull, {130, 60, 30}), voisine = n.Garer(501, 0xC0DE0003ull, {112, 62, 30}), feu = n.Garer(502, 0xC0DE0004ull, {122, 78, 30});
    n.Hote().etres[vieille].mort = true;  // une epave d'avant son arrivee, a trente metres de lui
    n.Commencer({1, 2}, 62000);
    const auto morte = [&](int k, std::uint64_t v) { const std::uint64_t c = n.Copie(k, v); return c && n.Chez(k).etres[c].mort; };
    CHECK(n.Copie(1, voisine) && n.Copie(1, feu));
    const bool la = n.Attendre(4000, [&] { return morte(1, vieille); });
    std::printf("  une epave d'avant son arrivee : %s\n", la ? "la, sans bruit" : "ABSENTE");
    CHECK(la && T(n.Chez(1), n.Copie(1, vieille)).muette && n.Chez(1).souffles == 0);
    // Une voiture saute chez l'hote, sous les yeux des deux autres.
    n.Hote().Exploser(voisine);
    std::uint32_t ms = 0;
    const bool saute = n.Attendre(2500, [&] { return morte(1, voisine) && morte(2, voisine); }, &ms);
    const auto fois = [&](int k, std::uint64_t v) { return T(n.Chez(k), n.Copie(k, v)).explosions; };
    std::printf("  une voiture saute chez l'hote : %s chez les autres, %u ms apres\n", saute ? "elle saute aussi" : "RIEN", ms);
    CHECK(saute && fois(1, voisine) == 1 && fois(2, voisine) == 1 && !T(n.Chez(1), n.Copie(1, voisine)).muette);
    // Un moteur en feu : il fume, brule, et saute quand le vrai saute ; une fois.
    Etre& e = n.Hote().etres[feu];
    e.moteur = 0, e.feuA = n.Hote().ms + 6000;
    CHECK(n.Attendre(3000, [&] { const std::uint64_t c = n.Copie(1, feu); return c && (n.Chez(1).etres[c].moteur < 0.05f || n.Chez(1).etres[c].mort); }));
    CHECK(n.Attendre(9000, [&] { return n.Hote().etres[feu].mort && morte(1, feu) && morte(2, feu); }));
    n.Passe(8000);
    CHECK(fois(1, feu) <= 1 && fois(1, voisine) == 1 && fois(1, vieille) == 1 && morte(1, voisine));
    CHECK(n.Fautes("les epaves") && !g_souffles);
}

// ================================================================== 3. la sirene, la couleur, la nuit
void Allure() {
    Rue n;
    n.Ville(0, {100, 95, 30});
    n.Auto(0, 500, kPolice, {112, 64, 30}, 0, 6, 0.2f, 520);
    for (std::uint64_t id : {300, 301, 302, 303, 304, 305}) T(n.Hote(), id).version = 0xA0000000u + static_cast<std::uint32_t>(id);
    T(n.Hote(), 500).sirene = true;
    n.Chez(1).heure = 3600 * 23;
    n.Commencer({1}, 62000);
    const auto copie = [&] { return n.Copie(1, 500); };
    CHECK(n.Attendre(3000, [&] { return copie() && T(n.Chez(1), copie()).sirene; }));
    T(n.Hote(), 500).sirene = false;
    CHECK(n.Attendre(3000, [&] { return copie() && !T(n.Chez(1), copie()).sirene; }));
    int bonnes = 0, vues = 0;
    for (std::uint64_t id : {300, 301, 302, 303, 304, 305})
        if (const std::uint64_t c = n.Copie(1, id)) {
            const Tole &a = T(n.Hote(), id), &b = T(n.Chez(1), c);
            const bool bon = b.version == a.version && b.peintures == 1;
            if (n.Chez(1).ms - n.Chez(1).etres[c].neeA < 3000) continue;  // elle vient de renaitre : le jeu finit de la faire
            ++vues, bonnes += bon;
            if (!bon) std::printf("  la voiture %llu : %x chez le maitre, %x ici, peinte %d fois, nee il y a %u ms\n", static_cast<unsigned long long>(id), a.version, b.version, b.peintures, n.Chez(1).ms - n.Chez(1).etres[c].neeA);
        }
    std::printf("  la meme couleur : %d voitures sur %d\n", bonnes, vues);
    CHECK(vues >= 5 && bonnes == vues && n.Fautes("la sirene et la couleur"));
}

// ================================================================== 4. un joueur abime, puis detruit, la copie d'une voiture
void Coups() {
    Rue n;
    n.Ville(0, {100, 95, 30});
    const std::uint64_t a = n.Garer(500, 0xC0DE0005ull, {112, 62, 30}), b = n.Garer(501, 0xC0DE0006ull, {118, 62, 30}), c = n.Garer(502, 0xC0DE0007ull, {124, 62, 30});
    n.Commencer({1, 2}, 62000);
    std::string quoi;
    std::uint64_t ici = n.Copie(1, a);
    CHECK(ici && n.Copie(2, a));
    if (!ici) return;
    Monde &moi = n.Chez(1), &hote = n.Hote();
    const auto frapper = [&](std::uint64_t copie, float caisse) { Etre& e = moi.etres[copie]; e.caisse -= caisse; e.par = Monde::moi; };
    frapper(ici, 0.21f);
    T(moi, ici).creves = 0b100, T(moi, ici).brisees = 0b1001, T(moi, ici).arrachees = 0b1;
    std::uint32_t ms = 0;
    const bool recu = n.Attendre(5000, [&] { return std::fabs(hote.etres[a].caisse - 0.79f) < 0.02f && Pareil(n, 1, a, quoi) && Pareil(n, 2, a, quoi); }, &ms);
    std::printf("  il abime sa copie : %s au bout de %u ms ; %s\n", recu ? "la meme chez les trois" : "LUI SEUL le voit", ms, quoi.c_str());
    CHECK(recu && T(moi, ici).reparations == 0);
    n.Passe(6000);
    CHECK(std::fabs(hote.etres[a].caisse - 0.79f) < 0.02f && Pareil(n, 1, a, quoi) && Pareil(n, 2, a, quoi));  // une seule fois
    // Cote a cote avec une copie usee toute seule (une bosse contre un trottoir) : le maitre n'en entend pas parler.
    if (const std::uint64_t seule = n.Copie(1, b)) { moi.etres[seule].caisse = 0.7f; n.Passe(3000); CHECK(hote.etres[b].caisse == 1); }
    // Une grenade : elle saute chez lui, puis une fois chez chacun.
    ici = n.Copie(1, c);
    CHECK(ici);
    if (!ici) return;
    moi.etres[ici].par = Monde::moi;
    moi.Exploser(ici);
    const auto morte = [&](int k) { const std::uint64_t q = n.Copie(k, c); return q && n.Chez(k).etres[q].mort; };
    const bool tous = n.Attendre(4000, [&] { return hote.etres[c].mort && morte(2); }, &ms);
    std::printf("  il la detruit : %s au bout de %u ms\n", tous ? "detruite chez les trois" : "LUI SEUL le voit", ms);
    CHECK(tous && T(hote, c).explosions == 1 && T(n.Chez(2), n.Copie(2, c)).explosions == 1 && T(moi, ici).explosions == 0);
    n.Passe(9000);
    CHECK(morte(1) && morte(2) && n.Copie(1, c) == ici && T(hote, c).explosions == 1);
    CHECK(n.Fautes("les coups sur une voiture"));
}

// Il percute la copie d'une voiture garee, puis d'une voiture qui roule : la vraie part avec la meme vitesse, et les trois rues disent la meme chose.
void Percutee() {
    Rue n;
    n.Ville(0, {100, 95, 30});
    const std::uint64_t garee = n.Garer(500, 0xC0DE0005ull, {112, 58, 30});
    n.Commencer({1, 2}, 62000);
    const std::uint64_t ici = n.Copie(1, garee);
    CHECK(ici && n.Copie(2, garee));
    if (!ici) return;
    Monde &moi = n.Chez(1), &hote = n.Hote();
    for (std::uint32_t coup = 0; coup < 5; ++coup) {  // la copie est relue quatre fois par seconde, et ses degats aussi, pas toujours a la meme image
        n.Passe(53 * coup);
        const V3 avant = hote.etres[garee].pos;
        Etre& e = moi.etres[ici];
        const float loin = ve::Long(ve::Moins(e.pos, moi.Moi().pos));
        e.vit = {coup % 2 ? -7.0f : 7.0f, 0, 0}, e.lanceA = moi.ms, e.caisse -= 0.06f, e.par = Monde::moi;
        n.Passe(4000);
        const V3 la = hote.etres[garee].pos;
        const float parti = ve::Long(ve::Moins(la, avant)), un = ve::Long(ve::Moins(moi.etres[ici].pos, la)), deux = ve::Long(ve::Moins(n.Chez(2).etres[n.Copie(2, garee)].pos, la));
        std::printf("  il percute une voiture garee, a %.0f m : la vraie part de %.1f m ; sa copie a %.2f m d'elle, celle du troisieme a %.2f m\n", loin, parti, un, deux);
        CHECK(parti > 1 && un < 1 && deux < 1 && n.Copie(1, garee) == ici && n.Fautes("percuter une voiture"));
    }
}

// ================================================================== 5. une demande folle, ou d'un inconnu
void Demandes() {
    Rue n;
    n.Ville(0, {100, 95, 30});
    const std::uint64_t a = n.Garer(500, 0xC0DE0005ull, {112, 62, 30});
    n.Commencer({1}, 62000);
    Soiree& s = n.s;
    std::uint32_t numero = 0, mission = 0;
    for (const auto& [r, v] : s.P(0).foule.suivies) { if (v.r.lo == a) numero = v.e.numero; if (v.r.lo == 341) mission = v.e.numero; }
    CHECK(numero);
    const auto dire = [&](std::uint32_t genre, std::uint32_t qui, std::uint32_t maitre, std::uint64_t b, std::uint32_t vers) {
        HnhEvenement e{};
        e.sorte = HNH_EV_MESSAGE, e.vers = vers, e.numero = 0x48440000u | genre, e.a = 1ull << 63 | static_cast<std::uint64_t>(maitre) << 32 | qui, e.b = b;
        s.cable.EnvoyerEvenement(1, e);
    };
    const std::uint64_t rien = 0;                                   // les trois santes a zero
    if (mission) dire(1, mission, 0, rien, 0), dire(5, mission, 0, 256, 0);  // une voiture de mission, si elle est decrite
    dire(1, 60000, 0, rien, 0), dire(1, numero, 2, rien, 0);         // un numero inconnu, un autre maitre
    dire(1, numero, 0, rien, 0xFFFFFFFFu), dire(5, numero, 0, 256, 0xFFFFFFFFu);  // a tous : ce n'est pas une demande
    dire(2, numero, 0, 200 | 1 << 8, 0), dire(3, numero, 0, 9 | 1 << 8, 0), dire(4, numero, 0, 2 | 2 << 8 | 0x80 << 16, 0), dire(9, numero, 0, 1, 0);  // hors des tables
    n.Passe(1500);
    CHECK(n.Hote().etres[a].caisse == 1 && !n.Hote().etres[a].mort && n.Hote().etres[341].caisse == 1 && !n.Hote().etres[341].mort && !T(n.Hote(), a).ordres);
    dire(1, numero, 0, rien, 0);                                    // un choc : quatre dixiemes au plus d'un coup
    n.Passe(1000);
    std::printf("  un choc fou : la carrosserie du vrai passe a %.2f\n", n.Hote().etres[a].caisse);
    CHECK(std::fabs(n.Hote().etres[a].caisse - 0.6f) < 0.01f && !n.Hote().etres[a].mort);
    CHECK(n.Fautes("des demandes folles"));
}

// ================================================================== 6. une copie morte toute seule ne reste pas une epave pendant que la vraie roule
void MorteSeule() {
    Rue n;
    n.Ville(0, {100, 95, 30});
    n.Commencer({1}, 62000);
    n.s.P(1).tourne = 0.6f;
    const std::uint64_t v = 303, avant = n.Copie(1, v);
    CHECK(avant);
    if (!avant) return;
    n.Chez(1).etres[avant].mort = true;
    std::uint32_t ms = 0;
    const bool refaite = n.Attendre(25000, [&] { const std::uint64_t c = n.Copie(1, v); return c && c != avant && !n.Chez(1).etres[c].mort; }, &ms);
    std::printf("  une copie morte sans raison : %s\n", refaite ? "refaite" : "elle reste une epave, la vraie roule sans elle");
    CHECK(refaite && !n.Hote().etres[v].mort && n.Fautes("une copie morte seule"));
}

// ================================================================== 7. la suite qui a ferme le jeu : ne plus jamais la refaire
void Assise() {
    Rue n;
    n.Ville(0, {100, 95, 30});
    n.Commencer({1}, 64000);
    int assis = 0;
    for (const auto& [id, e] : n.Chez(1).etres) assis += !e.voiture && e.aNous && e.dans;
    std::printf("  %d assis ; %d dans une voiture de moins d'une seconde, %d poussees moins de 386 ms apres\n", assis, g_tropTot, g_suite);
    CHECK(assis >= 5 && !g_tropTot && !g_suite && n.Fautes("asseoir sans se presser"));
}

// ================================================================== une voiture qui roule nait a l'arret, et part quand la vraie passe
void Elan() {
#ifdef HNH_AVEC_CIRCULATION
    namespace ci = hnh_online::circulation;
    namespace fidele = hnh_online::fidele;
    for (const float pente : {0.0f, 0.12f, -0.12f}) for (const float vire : {0.0f, 24.0f}) {  // la ou elle nait : la place de la vraie, sur sa route, dans son virage
        HnhMonde e{};
        ci::Route r;
        const float allure = 12, tourne = vire * 0.017453292f, rayon = vire > 0 ? allure / tourne : 0;  // la reponse, sans passer par le code qu'on juge
        const auto vraie = [&](float s) { return vire > 0 ? V3{100 + std::sin(tourne * s) * rayon, 60 + (1 - std::cos(tourne * s)) * rayon, 0} : V3{100 + allure * s, 60, 0}; };
        for (std::uint32_t t = 1000; t <= 2000; t += 100) {
            const float s = static_cast<float>(t) / 1000.0f - 2, cap = -1.5707963f + tourne * s;
            const V3 p = vraie(s);
            e.temps_ms = t, e.cap = cap * 57.29578f, e.tangage = std::atan(pente) * 57.29578f;  // des degres, comme sur le reseau
            e.pos[0] = p.x, e.pos[1] = p.y, e.pos[2] = 30 + pente * (p.x - 100);
            e.vitesse[0] = -std::sin(cap) * allure, e.vitesse[1] = std::cos(cap) * allure, e.vitesse[2] = pente * e.vitesse[0];
            ci::Suivre(r, e);
        }
        const fidele::Cible c = ci::LaVraie(e, r, 2400, true, false);  // quatre dixiemes plus tard
        const V3 la = vraie(0.4f);
        const float plat = std::hypot(c.pos[0] - la.x, c.pos[1] - la.y), haut = c.pos[2] - (30 + pente * (la.x - 100));
        std::printf("  une pente de %.0f %%, un virage de %.0f degres par seconde : 0,4 s plus tard, a %.2f m de la vraie, %.2f m trop haut\n", pente * 100, vire, plat, haut);
        CHECK(plat < 0.15f && std::fabs(haut) < 0.1f);
        const fidele::Cible perdue = ci::LaVraie(e, r, 9000, false, false);  // plus personne n'en parle : elle s'arrete
        CHECK(perdue.vitesse[0] == 0 && perdue.vitesse[1] == 0 && std::hypot(perdue.pos[0] - 100, perdue.pos[1] - 60) < 20);
    }
#endif
    Rue n;
    n.Ville(0, {100, 95, 30}, 20, 16);
    n.Commencer({1}, 1000);
    struct Depart { bool plein = false; float ecart = 0; };
    std::map<std::uint64_t, Depart> partis;
    float pire = 0, somme = 0, serre = 1e9f;
    int pleins = 0;
    for (int k = 0; k < 1800; ++k) {
        n.Passe(50);
        Monde& la = n.Chez(1);
        std::vector<std::pair<V3, V3>> places;
        for (const auto& [cle, c] : n.s.P(1).foule.copies) {
            if (!c.voiture || c.etape == mo::Etape::kVue || !la.etres.count(c.r.lo)) continue;
            const Etre& e = la.etres[c.r.lo];
            const Etre* vraie = nullptr;
            for (const auto& [r, v] : n.s.P(static_cast<int>(cle >> 16)).foule.suivies)
                if (v.e.numero == (cle & 0xFFFFu) && n.Hote().etres.count(v.r.lo)) vraie = &n.Hote().etres[v.r.lo];
            if (!vraie) continue;
            for (const auto& [q, sienne] : places) if (ve::Long(ve::Moins(sienne, vraie->pos)) > 7) serre = std::min(serre, ve::Long(ve::Moins(q, e.pos)));  // les vraies se traversent : pas d'elles
            places.emplace_back(e.pos, vraie->pos);
            if (!partis.count(c.r.lo) && ve::Long(e.vit) > 1) partis[c.r.lo] = {la.Assis(c.r.lo, ve::kVolant) != 0, ve::Long(ve::Moins(e.pos, vraie->pos))};
        }
    }
    for (const auto& [id, d] : partis) pleins += d.plein, somme += d.ecart, pire = std::max(pire, d.ecart);
    std::printf("  %d voitures parties, %d avec leur conducteur deja assis ; la vraie passait a %.1f m en moyenne, %.1f m au pire ; %d ordres a une voiture neuve et vide ; deux copies a %.1f m au plus pres\n",
                static_cast<int>(partis.size()), pleins, partis.empty() ? 0 : somme / static_cast<float>(partis.size()), pire, g_vides, serre);
    CHECK(partis.size() >= 6 && !g_vides && pire < 6 && serre > 3 && pleins * 10 >= static_cast<int>(partis.size()) * 6 && n.Fautes("le depart arrete"));
}

// ================================================================== 8. les conducteurs au loin
bool AuLoin() { const char* v = std::getenv("HNH_CONDUCTEURS_LOIN"); return v && !std::strcmp(v, "1"); }  // eteint chez le joueur : personne n'y nait au volant
void Loin() {
    for (const bool lent : {true, false}) {
        Rue n;
        g_lent = lent;
        foule::g_simple = 80;
        n.Ville(0, {100, 95, 30}, 10, 0);
        for (unsigned k = 0; k < 6; ++k)  // elles tournent en rond a cent vingt metres du joueur ; la derniere passe et repasse la limite ou un personnage est decrit
            n.Auto(0, 500 + k, 0xC0DE0000ull + k, {k == 5 ? 160.0f : 60.0f + 20 * static_cast<float>(k), k == 5 ? 215.0f : 200.0f, 30}, 0, 3.0f, 0.4f, 520 + k);
        n.Commencer({1}, 62000);
        const auto compter = [&](int& la, int& menees, float& pire) {
            la = menees = 0, pire = 0;
            for (unsigned k = 0; k < 6; ++k)
                if (const std::uint64_t c = n.Copie(1, 500 + k)) {
                    const Etre& e = n.Chez(1).etres[c];
                    const float ecart = ve::Long(ve::Moins(e.pos, n.Hote().etres[500 + k].pos));
                    if (ecart > 3) std::printf("  la voiture %u est a %.1f m de la vraie, nee il y a %u ms\n", 500 + k, ecart, n.Chez(1).ms - e.neeA);
                    ++la, menees += n.Chez(1).Assis(c, ve::kVolant) > 1, pire = std::max(pire, ecart);
                }
        };
        int la = 0, menees = 0;
        float pire = 0;
        std::uint32_t ms = 0;
        const bool conduites = lent && AuLoin() && PlaceGardee();  // sinon sa voiture ne pourrait plus etre posee : elle roule a sa place, vide
        if (conduites) n.Attendre(90000, [&] { compter(la, menees, pire); return la >= 5 && menees >= la - 1; }, &ms);
        else n.Passe(75000);
        n.Passe(5000);
        compter(la, menees, pire);
        int rendus = 0;
        for (const auto& [id, e] : n.Chez(1).etres) rendus += !e.voiture && e.neeA && !e.aNous && !e.dans;
        std::printf("  au loin (%s) : %d voitures montrees, %d avec un conducteur%s, au pire a %.1f m de la vraie ; %d personnages rendus au jeu\n", lent ? "simplifies apres une demi-seconde" : "simplifies des leur naissance", la, menees,
                    conduites ? (" au bout de " + std::to_string(62 + ms / 1000) + " s").c_str() : "", pire, rendus);
        // Place d'avant perdue : un seul part au loin, l'eclaireur, pour savoir si sa voiture s'y laisse encore poser (circulation::Lointains). Et aucun sans
        // HNH_CONDUCTEURS_LOIN=1, comme chez le joueur.
        const int eclaireur = lent && AuLoin() ? 1 : 0;
        if (!conduites && menees > eclaireur)
            for (unsigned k = 0; k < 6; ++k)
                if (const std::uint64_t v = n.Copie(1, 500 + k), lui = v ? n.Chez(1).Assis(v, ve::kVolant) : 0; lui > 1) {
                    const Etre& e = n.Chez(1).etres[lui];
                    std::printf("    dans la voiture %u, a %.0f m : %llu, %s, ne il y a %.1f s\n", 500 + k, ve::Long(ve::Moins(n.Chez(1).etres[v].pos, n.Chez(1).Moi().pos)), static_cast<unsigned long long>(lui),
                                e.aNous ? "a nous" : "au jeu", static_cast<float>(n.Chez(1).ms - e.neeA) / 1000.0f);
                }
        CHECK(la >= 5 && (conduites ? menees >= la - 1 : menees <= eclaireur) && pire < 3 && rendus <= 3);
        CHECK(n.Fautes(lent ? "des conducteurs au loin" : "au loin, jamais d'ordre a quelqu'un de simplifie"));
        foule::g_simple = 1e9f;
    }
}

// ================================================================== 9. ce qui vole, ce qui flotte, ce qui est sur le toit
void Volants() {
    Rue n;
    n.Ville(0, {100, 95, 30}, 12, 6);
    n.Auto(0, 500, quatre::kHelicoptere, {100, 40, 95}, 0, 12, 0.25f, 520);
    T(n.Hote(), 500).tangage = -0.2f, T(n.Hote(), 500).roulis = 0.3f;
    n.Auto(0, 501, kBateau, {60, 60, 30}, 0, 5, 0.2f, 521);
    n.Garer(502, kBateau, {66, 40, 30});
    n.Garer(503, 0xC0DE0003ull, {116, 62, 30});
    T(n.Hote(), 503).roulis = 3.05f;
    n.Commencer({1}, 62000);
    float pireZ = 0, pire = 0, penche = 0;
    int vus = 0;
    for (int k = 0; k < 100; ++k) {
        n.Passe(100);
        const std::uint64_t c = n.Copie(1, 500);
        if (!c) continue;
        ++vus;
        const Etre &e = n.Chez(1).etres[c], &v = n.Hote().etres[500];
        pireZ = std::max(pireZ, std::fabs(e.pos.z - v.pos.z)), pire = std::max(pire, ve::Long(ve::Moins(e.pos, v.pos)));
        penche = std::max(penche, std::fabs(T(n.Chez(1), c).roulis - 0.3f) + std::fabs(T(n.Chez(1), c).tangage + 0.2f));
    }
    std::printf("  un helicoptere a 65 m de haut : vu %d %% du temps, au pire a %.1f m du vrai (%.1f m en hauteur), penche a %.2f rad pres\n", vus, pire, pireZ, penche);
    if (const char* quoi = std::getenv("HNH_CIRCULATION"); quoi && std::strcmp(quoi, "2") == 0) CHECK(vus >= 95 && pire < 3 && pireZ < 2 && penche < 0.1f);
    else CHECK(vus == 0);  // sans HNH_CIRCULATION=2, ce qui vole reste a chacun
    const std::uint64_t vogue = n.Copie(1, 501), amarre = n.Copie(1, 502), toit = n.Copie(1, 503);
    std::printf("  un bateau qui passe : %s ; un bateau a quai : %s ; une voiture sur le toit : %s\n", vogue ? "la" : "ABSENT", amarre ? T(n.Chez(1), amarre).ancree ? "la, a l'ancre" : "la" : "ABSENT",
                toit && std::fabs(T(n.Chez(1), toit).roulis) > 2 ? "sur le toit" : "SUR SES ROUES");
    CHECK(vogue && ve::Long(ve::Moins(n.Chez(1).etres[vogue].pos, n.Hote().etres[501].pos)) < 2 && !T(n.Chez(1), vogue).ancree);
    CHECK(amarre && T(n.Chez(1), amarre).ancree && toit && std::fabs(T(n.Chez(1), toit).roulis) > 2);
    CHECK(n.Fautes("ce qui vole et ce qui flotte"));
}

// ================================================================== 10. une voiture abimee, puis volee : elle garde ses degats, et une seule chez chacun
void Volee() {
    Rue n;
    n.Ville(0, {100, 95, 30}, 30, 6);
    const std::uint64_t a = n.Garer(500, kVolee, {108, 70, 30});
    n.Commencer({1}, 62000);
    Etre& vraie = n.Hote().etres[a];
    vraie.caisse = 0.7f, T(n.Hote(), a).creves = 0b1000;
    std::string quoi;
    CHECK(n.Attendre(4000, [&] { return Pareil(n, 1, a, quoi); }));
    const std::uint64_t ici = n.Copie(1, a);
    CHECK(ici && n.Hote().Voitures(kVolee) == 1 && n.Chez(1).Voitures(kVolee) == 1);
    if (!ici) return;
    Monde& moi = n.Chez(1);
    n.s.Poser(1, quatre::Porte(moi.etres[ici]));
    moi.Monter(Monde::moi, ici, ve::kVolant);
    n.Passe(9000);
    std::printf("  abimee puis volee : %d chez lui, %d chez l'hote, pneu creve %s, plus rien ne la protege %s\n", moi.Voitures(kVolee), n.Hote().Voitures(kVolee), T(moi, ici).creves == 0b1000 ? "garde" : "PERDU",
                T(moi, ici).prive ? "FAUX" : "vrai");
    CHECK(moi.Voitures(kVolee) == 1 && n.Hote().Voitures(kVolee) == 1 && T(moi, ici).creves == 0b1000 && moi.etres[ici].caisse < 0.75f && !T(moi, ici).prive);
    CHECK(n.Fautes("une voiture abimee puis volee"));
}

// ================================================================== un joueur monte par la portiere dans une garee de la rue : une seule chez l'ami, toujours
#ifdef HNH_AVEC_CIRCULATION
// « voitures » y branche sa reponse ; ici, ce que son fichier sait : une annonce toute fraiche, ou une voiture qui attend un ami.
bool PrepareeLa(std::uint64_t modele, const float* ici) {
    const V3 la{ici[0], ici[1], ici[2]};
    for (const auto& a : ve::M().annoncees) if (a.quand && a.modele == modele && ve::Long(ve::Moins(a.pos, la)) < 3) return true;
    for (const auto& r : ve::M().retenues) if ((r.ref.lo || r.ref.hi) && r.modele == modele && ve::Vivant(r.ref) && ve::Long(ve::Moins(ve::Ou(r.ref), la)) < 3) return true;
    return false;
}
#endif
void Montee() {
#ifdef HNH_AVEC_CIRCULATION
    if (!mo::VoitureDeJoueur()) mo::VoitureDeJoueur() = PrepareeLa;
#endif
    for (const int cas : {0, 1, 2}) {  // il ne l'a pas encore vue naitre ; il la voit deja ; elle nait chez lui pendant que l'autre ouvre la portiere
        Rue n;
        n.Ville(0, {100, 95, 30}, 10, 0);
        if (cas == 1) n.Garer(500, kVolee, {108, 70, 30});
        n.Commencer({1}, 62000);
        if (cas != 1) n.Garer(500, kVolee, {108, 70, 30});
        if (cas == 1) CHECK(n.Attendre(20000, [&] { return n.Copie(1, 500) != 0; }));
        if (cas == 2) n.Passe(350);
        n.s.Poser(0, quatre::Porte(n.Hote().etres[500]));
        n.Hote().Moi().approche = 500, n.Hote().Moi().versSiege = ve::kVolant, n.Hote().Moi().entreA = n.Hote().ms + 1300;
        const auto vues = [&] {
            int c = 0;
            for (const auto& [id, e] : n.Chez(1).etres) c += e.voiture && e.modele == kVolee && e.visible && e.alpha > 0;
            return c;
        };
        int plus = 0, deux = 0;
        for (int k = 0; k < 400; ++k) n.Passe(50), plus = std::max(plus, vues()), deux += vues() > 1;
        const std::uint32_t a = n.s.Vue(0).assis[0];
        std::printf("  l'hote monte dans une garee (%s) : %d chez l'ami au plus, deux pendant %.1f s, %d a la fin ; %s\n", cas == 0 ? "que l'ami n'a pas encore" : cas == 1 ? "que l'ami voit deja" : "qui nait chez l'ami", plus,
                    static_cast<float>(deux) * 0.05f, vues(), a ? "partagee" : "PAS PARTAGEE");
        CHECK(plus == 1 && vues() == 1 && a && n.Hote().Moi().dans == 500);
        CHECK(n.Fautes("monter dans une garee"));
    }
}

// ================================================================== une coupure : ce qui nait pour personne ne reste pas, et l'ancienne copie ne fait pas double avec la voiture d'un joueur
void Coupure() {
    const auto vues = [](Rue& n, std::uint64_t modele) {
        int c = 0;
        for (const auto& [id, e] : n.Chez(1).etres) c += e.voiture && e.modele == modele && e.visible && e.alpha > 0;
        return c;
    };
    for (const std::uint32_t apres : {0u, 300u}) {  // il quitte la partie a l'image ou la voiture est demandee, et personne ne l'attend plus ; ou juste apres sa naissance
        Rue n;
        n.Ville(0, {100, 95, 30}, 10, 0);
        n.Commencer({1}, 62000);
        n.Garer(500, kVolee, {108, 70, 30});
        CHECK(n.Attendre(20000, [&] { return n.s.P(1).foule.naissance.epingle && n.s.P(1).foule.naissance.voiture; }));
        if (apres) {
            CHECK(n.Attendre(5000, [&] { return vues(n, kVolee) > 0; }));
            n.Passe(apres);
        }
        n.s.Quitter(1);
        int pire = 0;
        for (int k = 0; k < 40; ++k) n.Passe(100), pire = std::max(pire, vues(n, kVolee));
        int restent = 0;
        for (const auto& [id, e] : n.Chez(1).etres) restent += e.voiture && e.modele == kVolee;
        std::printf("  il part %s : %d voiture(s) vide(s) vue(s) dans sa rue, %d encore la quatre secondes apres\n", apres ? "300 ms apres une naissance" : "pendant une naissance", pire, restent);
        CHECK(!pire && !restent);
        CHECK(n.Fautes("une naissance pour personne"));
    }
    {   // il part et revient ; l'ancienne copie est restee dans la rue ; l'hote prend la vraie et s'eloigne un peu avant qu'il la voie
        Rue n;
        n.Ville(0, {100, 95, 30}, 10, 0);
        n.Garer(500, kVolee, {108, 70, 30});
        n.Commencer({1}, 62000);
        CHECK(n.Attendre(20000, [&] { return n.Copie(1, 500) != 0; }));
        n.Passe(4000);
        n.s.Quitter(1);
        n.Passe(1500);
        const int laissees = vues(n, kVolee);
        CHECK(n.s.Rejoindre(1));
        n.Passe(3000);
        n.Hote().etres[500].pos.y += 3.2f;  // elle a bouge pendant ce temps
        n.s.Poser(0, quatre::Porte(n.Hote().etres[500]));
        n.Hote().Monter(Monde::moi, 500, ve::kVolant);
        int deux = 0, a = 0;
        for (int k = 0; k < 120; ++k) n.Passe(100), deux += vues(n, kVolee) > 1, a = std::max(a, vues(n, kVolee));
        std::printf("  il part et revient, l'hote prend la voiture : %d ancienne(s) copie(s) dans sa rue, %d vue(s) au plus, deux pendant %.1f s, %d a la fin\n", laissees, a, static_cast<float>(deux) * 0.1f, vues(n, kVolee));
        CHECK(laissees == 1 && vues(n, kVolee) == 1 && deux <= 10);
        CHECK(n.Fautes("une ancienne copie en double"));
    }
}

// ================================================================== le jeu sauvegarde : l'heure passe, une voiture neuve n'y vieillit pas. Personne n'en veut plus : elle ne part que finie
void Jeune() {
    for (const std::uint32_t arret : {0u, 4000u}) for (const bool parti : {false, true}) {
        Rue n;
        n.Ville(0, {100, 95, 30}, 10, 0);
        n.Commencer({1}, 40000);
        n.Garer(500, kVolee, {108, 70, 30});
        const auto vues = [&](bool toutes) {
            int c = 0;
            for (const auto& [id, e] : n.Chez(1).etres) c += e.voiture && e.aNous && e.modele == kVolee && (toutes || e.visible);
            return c;
        };
        CHECK(n.Attendre(20000, [&] { return vues(true) != 0; }));
        n.Passe(300);
        if (arret) n.Chez(1).Arreter(true), n.Passe(arret), n.Chez(1).Arreter(false);
        if (parti) n.s.Quitter(1);
        else n.Hote().Effacer(500);
        std::uint32_t la = 0, montree = 0;
        for (int k = 0; k < 90; ++k) n.Passe(100), la += vues(true) != 0, montree += vues(false) != 0;
        std::printf("  neuve, %s, puis %s : elle est la %.1f s encore, visible %.1f s\n", arret ? "et le jeu sauvegarde 4 s" : "sans arret", parti ? "je quitte la partie" : "la vraie s'en va", static_cast<float>(la) * 0.1f,
                    static_cast<float>(montree) * 0.1f);
        CHECK(!vues(true));
        CHECK(n.Fautes("une voiture neuve ne part pas trop jeune"));
    }
}

// ================================================================== prise par un joueur a peine nee chez l'ami, au loin : vide, elle y finit son temps a l'arret
void PriseNeuve() {
    for (const std::uint32_t age : {100u, 500u, 1100u}) {
        Rue n;
        n.Ville(0, {100, 95, 30}, 10, 0);
        n.Commencer({1}, 40000);
        n.s.Poser(1, {104, 190, 30});  // a quatre-vingt-quinze metres : la-bas, le corps de l'hote est simplifie, aucun ordre ne l'assied
        n.Passe(20000);
        n.Garer(500, kVolee, {104, 95, 30});
        const auto neuve = [&]() -> const Etre* {
            for (const auto& [id, e] : n.Chez(1).etres) if (e.voiture && e.aNous && e.modele == kVolee) return &e;
            return nullptr;
        };
        CHECK(n.Attendre(20000, [&] { return neuve() != nullptr; }));
        n.Passe(age);
        n.Chez(1).sansPilote = 0;
        n.Hote().Monter(Monde::moi, 500, ve::kVolant);
        n.s.P(0).roule = 9;
        n.Passe(7000);
        const Etre* e = neuve();
        const float ecart = e ? ve::Long(ve::Moins(e->pos, n.Hote().etres[500].pos)) : 999.0f;
        std::printf("  prise %u ms apres sa naissance chez l'ami, a 95 m : poussee vide et trop jeune %d fois ; a %.1f m de la vraie ensuite\n", age, n.Chez(1).sansPilote, ecart);
        CHECK(e && !n.Chez(1).sansPilote && ecart < 6);
        CHECK(n.Fautes("prise a peine nee"));
    }
}

// ================================================================== 11. deux joueurs prennent la meme voiture au meme instant : une seule, le meme conducteur partout
void Ensemble() {
    for (const int essai : {0, 1, 2, 3, 4, 5, 6, 7}) {  // deux invites, garee puis roulante ; un invite et l'hote, qui est le maitre, garee puis roulante
        const int cas = essai % 4, apres = essai < 4 ? 0 : 80;  // a la meme image ; puis le second quatre-vingts millisecondes apres le premier
        Rue n;
        const bool roule = cas % 2 != 0;
        const int un = 1, deux = cas < 2 ? 2 : 0;
        n.Ville(0, {100, 95, 30}, 10, 0);
        if (roule) n.Auto(0, 500, kVolee, {100, 70, 30}, 0, 9, 0.35f, 520);
        else n.Garer(500, kVolee, {108, 70, 30});
        n.Commencer({1, 2}, 62000);
        const auto sienne = [&](int k) { return k ? n.Copie(k, 500) : std::uint64_t{500}; };
        CHECK(n.Attendre(20000, [&] { return n.Copie(1, 500) && n.Copie(2, 500); }));
        if (!sienne(un) || !sienne(deux)) continue;
        if (roule) n.Chez(un).etres[sienne(un)].pos.y -= 4;  // chez lui, une image figee : sa copie est quatre metres derriere
        const float ecart = ve::Long(ve::Moins(n.Chez(un).etres[sienne(un)].pos, n.Chez(deux).etres[sienne(deux)].pos));
        for (const int k : {un, deux}) {
            const std::uint64_t v = sienne(k);
            n.s.Poser(k, quatre::Porte(n.Chez(k).etres[v]));
            if (const std::uint64_t la = n.Chez(k).Assis(v, ve::kVolant)) n.Chez(k).Descendre(la);  // le jeu l'arrache de sa place
            n.Chez(k).etres[v].vit = {};
            n.Chez(k).Monter(Monde::moi, v, ve::kVolant);
            if (k == un && apres) n.Passe(apres);
        }
        n.Passe(12000);
        int combien[3], volant = 0, dedans = 0;
        for (int k = 0; k < 3; ++k) combien[k] = n.Chez(k).Voitures(kVolee);
        for (const int k : {un, deux}) {
            const Etre& moi = n.Chez(k).Moi();
            dedans += moi.dans != 0, volant += moi.dans && n.Chez(k).Assis(moi.dans, ve::kVolant) == Monde::moi;
        }
        const std::uint32_t a = n.s.Vue(un).assis[static_cast<std::size_t>(un)], b = n.s.Vue(deux).assis[static_cast<std::size_t>(deux)];
        std::printf("  prise par deux joueurs, a %d ms (%s, %s) : copies a %.1f m l'une de l'autre ; %d, %d et %d voitures chez les trois, %d au volant, %d dedans ; sous les numeros %u et %u ; %d annonce(s) jetee(s)\n",
                    apres, cas < 2 ? "deux invites" : "un invite et l'hote", roule ? "elle roulait" : "garee", ecart, combien[0], combien[1], combien[2], volant, dedans, a, b, g_jetees);
        CHECK(combien[0] == 1 && combien[1] == 1 && combien[2] == 1 && volant == 1 && (!a || !b || a == b));
        CHECK(n.Fautes("une voiture prise par deux joueurs ensemble"));
    }
}

// ================================================================== un ami vole au loin une voiture que quelqu'un conduit
// Chez moi, sa copie a un conducteur que le jeu a simplifie : la cacher, ou l'effacer avec lui, arreterait le vrai jeu (0xb19ee8, 0xb19f82).
void VoleeAuLoin() {
    for (const int voleur : {0, 2}) for (const float y : {130.0f, 185.0f, 200.0f}) {
        if (y > 150 && !AuLoin()) continue;
        Rue n;
        g_lent = true;
        foule::g_simple = 80;
        n.Ville(0, {100, 95, 30}, 10, 0);
        n.Auto(0, 500, kVolee, {100, y, 30}, 0, 3.0f, 0.4f, 520);
        n.Commencer({1, 2}, 62000);
        const auto conduite = [&] { const std::uint64_t c = n.Copie(1, 500); return c && n.Chez(1).Assis(c, ve::kVolant) > 1; };
        const bool vue = n.Attendre(90000, conduite);
        if (voleur) n.Attendre(20000, [&] { return n.Copie(voleur, 500) != 0; });
        const std::uint64_t sienne = voleur ? n.Copie(voleur, 500) : 500;
        const std::uint64_t ici = n.Copie(1, 500);
        const float loin = ici ? ve::Long(ve::Moins(n.Chez(1).etres[ici].pos, n.Chez(1).Moi().pos)) : 0;
        CHECK(vue && sienne);
        if (!vue || !sienne) continue;
        Monde& lui = n.Chez(voleur);
        n.s.Poser(voleur, quatre::Porte(lui.etres[sienne]));
        if (const std::uint64_t la = lui.Assis(sienne, ve::kVolant)) lui.Descendre(la);  // il l'arrache de sa place
        lui.etres[sienne].vit = {};
        lui.Monter(Monde::moi, sienne, ve::kVolant);
        int deux[3] = {}, cachees = 0;  // chez l'hote, chez moi, chez l'autre invite
        for (int k = 0; k < 300; ++k) {
            n.Passe(50);
            for (int j = 0; j < 3; ++j) {
                int vues = 0;
                for (const auto& [id, e] : n.Chez(j).etres) if (e.voiture && e.modele == kVolee) vues += e.visible, cachees += j == 1 && !e.visible;
                deux[j] += vues > 1;
            }
        }
        std::printf("  volee a %.0f m de moi, par %s : %d chez moi a la fin, deux pendant %.1f s (chez l'hote %.1f s, chez l'autre invite %.1f s), cachee pendant %.1f s, au volant %s\n", loin,
                    voleur ? "un autre invite" : "l'hote", n.Chez(1).Voitures(kVolee), static_cast<float>(deux[1]) * 0.05f, static_cast<float>(deux[0]) * 0.05f, static_cast<float>(deux[2]) * 0.05f,
                    static_cast<float>(cachees) * 0.05f, n.s.Vue(1).assis[static_cast<std::size_t>(voleur)] ? "oui" : "NON");
        CHECK(deux[1] < 20 && n.Chez(1).Voitures(kVolee) == 1);  // moins d'une seconde
        // Son conducteur est rendu au jeu un instant avant elle : le menu la pousse encore quelques images. Sans danger ; compte, et borne.
        for (int k = 0; k < kPcs; ++k) CHECK(std::exchange(n.Chez(k).maVoiture, 0) <= 10);
        // Il s'en va avec : la mienne le suit. Je le rejoins : dans cette seule voiture, c'est lui qui est au volant.
        const auto lauto = [&]() -> const Etre* {
            for (const auto& [id, e] : n.Chez(1).etres) if (e.voiture && e.modele == kVolee) return &e;
            return nullptr;
        };
        n.s.P(voleur).roule = 9;
        n.Passe(4000);
        n.s.P(voleur).roule = 0;
        n.Passe(2500);
        const V3 la = n.s.Joueur(voleur).pos;
        const Etre* mienne = lauto();
        const float ecart = mienne ? ve::Long(ve::Moins(mienne->pos, la)) : 999.0f;
        n.s.Poser(1, {la.x + 25, la.y, la.z});
        n.Passe(12000);
        const std::uint64_t ami = n.s.Vue(1).pantin[voleur].lo;
        const Etre* corps = ami ? n.Chez(1).Lui(n.s.Vue(1).pantin[voleur]) : nullptr;
        const bool auVolant = corps && corps->dans && corps->siege == ve::kVolant && corps->visible && n.Chez(1).etres[corps->dans].modele == kVolee;
        std::printf("    il roule : la mienne est a %.1f m de lui ; je le rejoins : %d voiture(s), %s\n", ecart, n.Chez(1).Voitures(kVolee), auVolant ? "lui au volant" : "PERSONNE de lui au volant");
        CHECK(ecart < 6 && n.Chez(1).Voitures(kVolee) == 1 && auVolant);
        CHECK(n.Fautes("une voiture volee au loin, avec son conducteur"));
        foule::g_simple = 1e9f;
    }
}

// La copie en double vient d'etre cachee, trop jeune pour partir, et je monte dedans : elle est a moi, elle se montre.
#ifdef HNH_AVEC_CIRCULATION
void CacheeSousMoi() {
    Rue n;
    n.Ville(0, {100, 95, 30}, 10, 0);
    n.Commencer({1}, 62000);
    n.Garer(500, kVolee, {108, 70, 30});
    CHECK(n.Attendre(20000, [&] { return n.Copie(1, 500) != 0; }));
    const std::uint64_t ici = n.Copie(1, 500);
    if (!ici) return;
    {
        const Soiree::Chez chez(n.s, 1);
        for (auto& [cle, k] : mo::M().copies) if (k.voiture && k.r.lo == ici) { mo::RetirerDouble(k, n.Chez(1).ms); break; }
    }
    Monde& moi = n.Chez(1);
    const bool cachee = moi.etres.count(ici) && !moi.etres[ici].visible;
    if (moi.etres.count(ici)) n.s.Poser(1, quatre::Porte(moi.etres[ici])), moi.Monter(Monde::moi, ici, ve::kVolant);
    n.Passe(6000);
    const bool la = moi.etres.count(ici) && moi.Moi().dans == ici, vue = la && moi.etres[ici].visible;
    std::printf("  en double, cachee, et je monte dedans : %s ; six secondes apres, %s\n", cachee ? "cachee tout de suite" : "PAS CACHEE", !la ? "ELLE A DISPARU SOUS MOI" : vue ? "je la vois" : "TOUJOURS CACHEE");
    CHECK(cachee && la && vue);
    CHECK(n.Fautes("une voiture cachee, et je monte dedans"));
}
#endif

// Celle de la foule est retiree parce que « vehicules » en a fait naitre une autre au meme endroit : vide ou conduite, tout pres ou au loin.
void RetraitDouble() {
    for (const float y : {130.0f, 200.0f}) for (const bool vide : {true, false}) {
        if (y > 150 && !vide && !AuLoin()) continue;
        Rue n;
        g_lent = true;
        foule::g_simple = 80;
        n.Ville(0, {100, 95, 30}, 10, 0);
        n.Auto(0, 500, kVolee, {100, y, 30}, 0, vide ? 0.0f : 3.0f, 0.4f, vide ? 0 : 520);
        n.Commencer({1}, 62000);
        const bool la = n.Attendre(90000, [&] { const std::uint64_t c = n.Copie(1, 500); return c && n.Chez(1).ms - n.Chez(1).etres[c].neeA > 5000 && (vide || n.Chez(1).Assis(c, ve::kVolant) > 1); });
        CHECK(la);
        if (!la) continue;
        const std::uint64_t ici = n.Copie(1, 500), lui = n.Chez(1).Assis(ici, ve::kVolant);
        const float loin = ve::Long(ve::Moins(n.Chez(1).etres[ici].pos, n.Chez(1).Moi().pos));
        {
            const Soiree::Chez chez(n.s, 1);
            for (auto& [cle, k] : mo::M().copies) if (k.voiture && k.r.lo == ici) { mo::RetirerDouble(k, n.Chez(1).ms); break; }
        }
        n.Passe(5000);
        const auto e = n.Chez(1).etres.find(ici);
        const bool rendue = e != n.Chez(1).etres.end() && e->second.rendue, partie = e == n.Chez(1).etres.end();
        std::printf("  un double a %.0f m, %s : %s\n", loin, lui ? "conduit" : "vide", partie ? "parti" : rendue ? e->second.visible ? "rendu au jeu, visible" : "RENDU AU JEU, CACHE" : "TOUJOURS A NOUS");
        CHECK(partie || (rendue && e->second.visible));
        CHECK(n.Fautes("retirer un double"));
        foule::g_simple = 1e9f;
    }
}

// ================================================================== le cout : la meme rue, tout montre, en appels au jeu et en changements d'etat
void Cout() {
    for (const int autos : {24, 44}) {
        double par[2][2] = {};
        int neuves = 0, montrees = 0;
        for (const int niveau : {0, 2}) {
            Rue n;
            for (int k = 0; k < kPcs; ++k) n.s.P(k).foule.niveau = niveau;
            Large(n);
            n.Ville(0, {100, 95, 30}, 30, autos);
            n.Commencer({1}, 74000);
            const int a[2] = {n.Hote().appels, n.Chez(1).appels};
            std::map<std::uint16_t, std::pair<std::uint32_t, std::uint32_t>> avant;
            for (int k = 0; k < 200; ++k) {
                n.Passe(100);
                for (const HnhMonde& e : n.s.P(0).foule.paquet) {
                    if (e.genre != HNH_G_VEHICULE) continue;
                    const std::pair<std::uint32_t, std::uint32_t> q{e.arme, e.habit};
                    if (const auto i = avant.find(e.numero); i != avant.end() && i->second != q) ++neuves;
                    avant[e.numero] = q;
                }
            }
            for (int k : {0, 1}) par[k][niveau / 2] = (n.s.P(k).monde.appels - a[k]) * 16.0 / 20000;
            if (niveau) montrees = n.Copies(1, true);
        }
        std::printf("  avec %d voitures dans la rue, %d montrees : %.0f appels par image au maitre, %.0f a celui qui depend de lui ; %d identites redites en vingt secondes calmes\n", autos, montrees, par[0][1] - par[0][0],
                    par[1][1] - par[1][0], neuves);
        CHECK(par[0][1] - par[0][0] < 90 && par[1][1] - par[1][0] < 220 && neuves == 0);
        CHECK(autos == 24 || montrees >= (HNH_MONDE_LIRE >= 96u ? 30 : 25));  // la 1.16.0 : vingt-quatre au plus, quoi que porte le reseau ; la liste rendue en borne encore le nombre
    }
}

// ================================================================== une remorque : une voiture sans moteur ni conducteur, tiree par son camion
void Remorque() {
    Rue n;
    n.Ville(0, {100, 95, 30}, 10, 0);
    n.Auto(0, 500, 0xC0DE0004ull, {125, 60, 30}, 0, 8, 0.32f, 520);
    n.Garer(501, 0xC0DE0005ull, {125, 51.5f, 30});
    const auto tirer = [&](int images) {  // le faux jeu n'attelle rien : elle suit le trace du camion, huit metres et demi derriere
        for (int k = 0; k < images; ++k) {
            n.Passe(16);
            const Etre& c = n.Hote().etres[500];
            Etre& q = n.Hote().etres[501];
            const float a = c.cap - 0.17f;
            q.pos = {c.pos.x + std::sin(a) * 8.5f, c.pos.y - std::cos(a) * 8.5f, c.pos.z}, q.cap = c.cap - 0.34f;
            q.vit = {-std::sin(q.cap) * 8, std::cos(q.cap) * 8, 0};
        }
    };
    n.Commencer({1}, 50000);
    tirer(1200);
    float pire = 0, court = 1e9f, longue = 0;
    int vues = 0;
    for (int k = 0; k < 100; ++k) {
        tirer(6);
        const std::uint64_t a = n.Copie(1, 500), b = n.Copie(1, 501);
        if (!a || !b) continue;
        ++vues;
        const auto& la = n.Chez(1).etres;
        pire = std::max(pire, ve::Long(ve::Moins(la.at(b).pos, n.Hote().etres[501].pos)));
        const float entre = ve::Long(ve::Moins(la.at(a).pos, la.at(b).pos));
        court = std::min(court, entre), longue = std::max(longue, entre);
    }
    std::printf("  une remorque derriere son camion : vue %d %% du temps, au pire a %.1f m de la vraie, de %.1f a %.1f m du camion\n", vues, pire, court, longue);
    CHECK(vues >= 95 && pire < 1.5f && court > 6 && longue < 11 && n.Fautes("une remorque"));
}

// ================================================================== CLEAR_AREA vise un endroit : jamais une voiture nee de nous, meme tenue par un autre morceau
void Emportee() {
    Rue n;
    n.Ville(0, {100, 95, 30}, 20, 8);
    n.Commencer({1}, 2000);
    // Chez l'invite : une voiture que « voitures » garde encore (trop jeune pour etre rendue), seule ; une autre contre une voiture de la rue.
    Monde& la = n.Chez(1);
    const V3 ou[2] = {{112, 74, 30}, {118, 66, 30}};
    for (int k = 0; k < 2; ++k) {
        la.Naitre(7001 + k, true, 0xC0DE0001ull, ou[k], 0);
        la.etres[7001 + k].aNous = true, la.etres[7001 + k].createur = la.script, la.etres[7001 + k].neeA = la.ms;
    }
    n.Auto(1, 7010, 0xC0DE0002ull, {119, 66, 30}, 0, 0, 0);
    n.Passe(60000);
    const bool deux = la.etres.count(7001) && la.etres.count(7002);
    std::printf("  deux voitures nees de nous, dans la liste d'un autre morceau : %s\n", deux ? "la" : "EMPORTEE");
    CHECK(deux && n.Fautes("CLEAR_AREA et nos voitures"));
}

// ================================================================== la reserve commune du jeu : presque pleine, plus rien ne nait
void Reserve() {
#ifdef HNH_AVEC_CIRCULATION
    Rue n;
    n.Ville(0, {100, 95, 30}, 20, 8);
    hnh_online::circulation::TenuesDEssai() = 20;
    n.Commencer({1}, 62000);
    const int avant = n.Copies(1, true) + n.Copies(1, false);
    hnh_online::circulation::TenuesDEssai() = 500;
    n.Passe(20000);
    const int apres = n.Copies(1, true) + n.Copies(1, false);
    hnh_online::circulation::TenuesDEssai() = -1;
    std::printf("  la reserve du jeu : vingt places libres, %d copies ; cinq cents, %d copies\n", avant, apres);
    CHECK(avant == 0 && apres >= 15 && n.Fautes("la reserve du jeu"));
#else
    std::printf("  la reserve du jeu : ce menu ne la regarde pas\n");
    CHECK(false);
#endif
}

void Tout() {
    const auto avant = shvi::api();
    shvi::api() = &LeJeu();
    const char* const garde = std::getenv("SHVI_EXPERIMENTAL_VEHICLE");
    const std::string mot = garde ? garde : "";
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", "1");
    const auto oublier = [] {  // chaque faux jeu a ses fonctions : tout se redemande
#ifdef HNH_AVEC_CIRCULATION
        hnh_online::circulation::F().relire = true;
        hnh_online::degats::LesFonctions().relire = true;
#endif
    };
    const std::string choix = std::getenv("HNH_ESSAI_CIRCULATION") ? std::getenv("HNH_ESSAI_CIRCULATION") : "";
    const auto essai = [&](const char* nom, void (*f)()) {
        if (choix.size() > 1 && choix != nom) return;
        Monde seul;  // native_exists parle au jeu du moment
        g_m = &seul;
        oublier();
#ifdef HNH_AVEC_CIRCULATION
        hnh_online::circulation::F(), hnh_online::degats::F();
#endif
        std::printf(" circulation : %s\n", nom);
        f();
    };
    essai("degats", Etats);
    essai("epaves", Epaves);
    essai("allure", Allure);
    essai("coups", Coups);
    essai("percutee", Percutee);
    essai("demandes", Demandes);
    essai("morte", MorteSeule);
    essai("assise", Assise);
    essai("elan", Elan);
    essai("loin", Loin);
    essai("volants", Volants);
    essai("volee", Volee);
    essai("montee", Montee);
    essai("priseneuve", PriseNeuve);
    essai("jeune", Jeune);
    essai("coupure", Coupure);
    essai("ensemble", Ensemble);
    essai("voleeauloin", VoleeAuLoin);
#ifdef HNH_AVEC_CIRCULATION
    essai("cacheesousmoi", CacheeSousMoi);
#endif
    essai("retraitdouble", RetraitDouble);
    essai("remorque", Remorque);
    essai("emportee", Emportee);
    essai("reserve", Reserve);
    essai("cout", Cout);
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", mot.c_str());
    shvi::api() = avant;
    Monde seul;
    g_m = &seul;
    oublier();
    g_m = nullptr;
    quatre::g_c = nullptr;
}

}  // namespace circuler
