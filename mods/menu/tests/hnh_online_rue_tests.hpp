// SPDX-License-Identifier: GPL-3.0-or-later
// La rue a trois joueurs (1.17) : les voitures de la foule chez l'hote et chez deux invites, dans un jeu aussi dur que le vrai. Rien d'ici n'appelle le code
// neuf : compile contre la 1.16.1, cet essai rate comme la partie du 31 decembre (a moins de 3 m de leur place 57 % du temps, jusqu'a 106 m, 14 en double).
//
// Ce que ce faux jeu a de plus dur (partage\faux-jeu-voitures.md et faux-jeu-rue.md) :
//   * a plus de 28 m de mon joueur, une vitesse ecrite se relit telle quelle et la place ne change pas ; ni gravite, ni sol, ni pente ;
//   * plus pres, une copie tombe, et la route la porte ; la route monte : une hauteur fausse se voit ;
//   * une voiture occupee deplacee de plus de cinq metres d'un coup arrete le jeu ; celle ou je suis ne se deplace jamais ;
//   * posee, meme de dix centimetres, avec quelqu'un a bord qui n'a plus sa « place d'avant » : le jeu s'arrete. Un personnage simplifie l'a perdue, sauf avec
//     HNH_BANC_PLACE=garde (personne ne sait encore ce que fait le vrai jeu : les deux doivent passer).
#pragma once
#include "hnh_online_circulation_tests.hpp"

namespace rue1170 {

using circuler::T;
using circuler::Tole;
using quatre::E;
using quatre::Etre;
using quatre::Fait;
using quatre::g_m;
using quatre::kPcs;
using quatre::Monde;
using quatre::V3;
using quatre::Vec;
namespace mo = hnh_online::monde;
namespace ve = hnh_online::vehicules;

constexpr float kGelM = 28, kGarde = 0.6f;   // kGarde : du sol au milieu d'une voiture
constexpr std::uint64_t kVolee = circuler::kVolee;
long g_poses = 0, g_ecartees = 0, g_donnees = 0;
float g_pente = 0;                               // la route monte de tant par metre vers l'est ; elle est a 29,4 m a l'abscisse 100
float Route(float x) { return 29.4f + g_pente * (x - 100); }

bool Couchee(const Tole& t) { return std::fabs(std::remainder(t.roulis, 6.2831853f)) > 1 || std::fabs(std::remainder(t.tangage, 6.2831853f)) > 1; }
bool Occupee(const Monde& m, std::uint64_t v) { return std::any_of(m.etres.begin(), m.etres.end(), [v](const auto& x) { return x.second.dans == v; }); }

using circuler::PlaceGardee;
bool PlacePerdue(Monde& m, std::uint64_t v) {
    if (PlaceGardee()) return false;
    for (const auto& [id, e] : m.etres) if (!e.voiture && e.dans == v && id != Monde::moi && foule::Simplifie(m.De(id))) return true;
    return false;
}
// Le vol au loin : la vraie voiture de l'hote devient celle de l'ami, telle quelle (monde::Donner). Un passant d'ici, que le jeu a simplifie, y reste au volant
// jusqu'a ce qu'il puisse en descendre, et elle suit l'ami par petits pas. Le seul cas ou une voiture que ce jeu conduit peut etre menee : partagee, sans moi,
// sans mission. Tout le reste compte comme avant (quatre::Bouge).
quatre::Soiree* g_soiree = nullptr;
bool Donnee(Monde& m, std::uint64_t v) {
    const std::uint64_t lui = m.Assis(v, ve::kVolant);
    if (!g_soiree || !lui || lui == Monde::moi || m.etres.at(lui).aNous) return false;
    for (int k = 0; k < kPcs; ++k) {
        if (&g_soiree->P(k).monde != &m) continue;
        const auto& ames = foule::LaRue().ames;
        if (ames.count(lui) && ames.at(lui).mission) return false;
        for (const auto& r : g_soiree->Vue(k).vehicule) if (r.lo == v) return true;
    }
    return false;
}

std::uint64_t* (*g_dessous)() = nullptr;
const std::unordered_map<std::uint64_t, Fait>& Fonctions() {
    static const std::unordered_map<std::uint64_t, Fait> f = [] {
        std::unordered_map<std::uint64_t, Fait> t;
        const auto n = [&t](const char* nom, Fait q) { t[shvi::sdk::EngineHash(nom)] = q; };
        n("SET_ENTITY_COORDS_NO_OFFSET", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            Etre* e = E(m, a);
            if (!e || !e->voiture) { g_dessous(); return; }
            if (Donnee(m, a[0])) ++g_donnees; else quatre::Bouge(m, a);
            const V3 la = Vec(a + 2);
            if (PlacePerdue(m, a[0])) m.Faute("une place d'avant manque : le vrai jeu s'arrete");
            if (m.Moi().dans == a[0]) m.Faute("la voiture ou je suis est deplacee");
            if (!std::isfinite(la.x + la.y + la.z)) return m.Faute("une voiture est posee nulle part");
            if (ve::Long(ve::Moins(la, e->pos)) > 5 && Occupee(m, a[0])) m.Faute("une voiture occupee est deplacee de plus de cinq metres d'un coup : le vrai jeu s'arrete");
            ++g_poses;
            e->pos = la, e->va = false;
        });
        for (const char* q : {"SET_ENTITY_VELOCITY", "SET_ENTITY_ROTATION", "SET_ENTITY_HEADING"})
            n(q, [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
                const int avant = m.maVoiture;
                const bool donnee = Donnee(m, a[0]);
                g_dessous();
                if (donnee) m.maVoiture = avant, ++g_donnees;
            });
        n("SET_ENTITY_COORDS", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (const Etre* e = E(m, a); e && e->voiture) m.Faute("SET_ENTITY_COORDS souleve la voiture de 0,81 m"); });
        n("SET_ENTITY_NO_COLLISION_ENTITY", [](Monde&, const std::uint64_t*, std::uint64_t*) { ++g_ecartees; g_dessous(); });
        n("GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD", [](Monde&, const std::uint64_t* a, std::uint64_t* r) {
            float x = 0;
            std::memcpy(&x, a, 4);
            if (shvi_u2f(a[1]) < Route(x)) return;                        // sous la route : rien
            *reinterpret_cast<float*>(a[2]) = Route(x), r[0] = 1;
        });
        n("GET_ENTITY_FORWARD_VECTOR", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {  // le vrai jeu y met la montee
            const Etre* e = E(m, a);
            if (!e) return;
            if (!e->voiture) { g_dessous(); return; }
            const float t = T(m, a[0]).tangage;
            quatre::Rend(r, V3{-std::sin(e->cap) * std::cos(t), std::cos(e->cap) * std::cos(t), std::sin(t)});
        });
        return t;
    }();
    return f;
}
std::int32_t (*g_connueDessous)(std::uint64_t) = nullptr;
const shvi_api& LeJeu() {
    static shvi_api jeu;
    jeu = circuler::LeJeu();
    g_dessous = jeu.native_call;
    g_connueDessous = jeu.native_exists;
    jeu.native_call = []() -> std::uint64_t* {
        const auto it = Fonctions().find(quatre::g_nom);
        if (it == Fonctions().end()) return g_dessous();
        quatre::g_cases.resize(24);
        const std::vector<std::uint64_t> a(quatre::g_cases.begin(), quatre::g_cases.end());
        std::memset(quatre::g_rendu, 0, sizeof(quatre::g_rendu));
        ++g_m->appels;
        it->second(*g_m, a.data(), quatre::g_rendu);
        return quatre::g_rendu;
    };
    jeu.native_exists = [](std::uint64_t h) -> std::int32_t { return g_connueDessous(h) || (Fonctions().count(h) && h != g_m->absente && !g_m->coupees.count(h)) ? 1 : 0; };
    return jeu;
}

// Avant que les voitures avancent : celles que leur jeu conduit suivent leur route ; les autres sont des copies, ou une voiture qu'un ami conduit ailleurs.
void Dur(Monde& m, std::uint32_t dt) {
    const float s = static_cast<float>(dt) / 1000.0f;
    const V3 moi = m.Moi().pos;
    std::set<std::uint64_t> ici;                                          // un personnage de ce jeu est au volant
    for (const auto& [id, e] : m.etres) if (!e.voiture && e.dans && e.siege == ve::kVolant && !e.aNous) ici.insert(e.dans);
    for (auto& [id, e] : m.etres) {
        if (!e.voiture) continue;
        const float sol = Route(e.pos.x) + kGarde;
        Tole& t = T(m, id);
        const auto pencher = [&](float part) {                            // sur ses roues, elle prend la pente de la route
            if (Couchee(t)) return;
            t.tangage += (std::atan(-g_pente * std::sin(e.cap)) - t.tangage) * part;
            t.roulis += (-std::atan(g_pente * std::cos(e.cap)) - t.roulis) * part;
        };
        if (ici.count(id) || (!e.aNous && ve::Long(e.vit) < 0.05f)) {
            e.pos.z = sol, e.vit.z = g_pente * e.vit.x;
            pencher(1);
            continue;
        }
        const float garde = m.ms - e.lanceA > 300 ? std::max(0.0f, 1.0f - 2.0f * s) : 1.0f;  // ce que le faux jeu va lui laisser de vitesse a cette image
        if (ve::Long(ve::Moins(e.pos, moi)) > kGelM) {                    // au loin : sa vitesse se relit, sa place ne change pas, et rien ne la porte
            e.pos = ve::Moins(e.pos, ve::Fois(e.vit, garde * s));
            continue;
        }
        if (e.pos.z > sol + 0.02f) e.vit.z -= 9.8f * s;
        else {
            e.pos.z = std::max(e.pos.z, sol);
            e.vit.z = std::max(e.vit.z, g_pente * e.vit.x);
            pencher(std::min(1.0f, 4 * s));
        }
    }
}

// Ce que voit un invite, compare a la vraie rue, image apres image.
struct Note {
    std::vector<float> ecarts;
    long vues = 0, a1m = 0, a3m = 0, haut = 0, absentes = 0, attendues = 0, conduites = 0, sansPilote = 0, images = 0, trop = 0;
    float pire = 0, pireHaut = 0, pireTourne = 0;
    double somme = 0, tourne = 0;
    std::string qui, quiHaut, quiTrop;
    std::map<std::uint64_t, long> manque;                                // les absentes, et combien d'images
    float Part(long n) const { return vues ? 100.0f * static_cast<float>(n) / static_cast<float>(vues) : 0; }
};
struct Trois : circuler::Rue {
    std::array<Note, kPcs> note{};
    std::array<std::map<std::uint64_t, std::uint32_t>, kPcs> depuis;      // depuis quand cette vraie voiture est assez pres de chacun
    bool mesurer = false;
    float rayon = 150;                                                    // une voiture garee ne se montre pas a plus de 120 m (kGareeM), une qui roule a plus de 200
    // le vol : combien chacun voit de voitures de ce modele, image apres image
    std::uint64_t suivi = 0;
    std::array<std::uint32_t, kPcs> vuA{}, deux{}, aucune{};
    std::array<int, kPcs> auPlus{};

    explicit Trois(float pente = 0.08f) {
        g_pente = pente;
        foule::g_simple = 80;                                             // plus loin, le jeu simplifie ses personnages
        circuler::g_lent = true;
        circuler::Large(*this);
        for (int k = 0; k < kPcs; ++k) s.P(k).monde.severe = Dur;
        s.apres = [this](int k) { if (mesurer) Regarder(k); if (suivi) Compter(k); };
        g_poses = g_ecartees = g_donnees = 0;
        g_soiree = &s;
    }
    ~Trois() { g_soiree = nullptr; s.apres = nullptr; g_pente = 0; foule::g_simple = 1e9f; circuler::g_lent = false; }
    static V3 Sur(float x, float y, float haut = kGarde) { return {x, y, Route(x) + haut}; }
    static bool Visible(const Etre& e) { return e.voiture && e.visible && e.alpha > 0; }

    void Regarder(int k) {
        if (k == 0 || !s.P(k).partie.Dedans()) return;
        Monde &ici = Chez(k), &la = Hote();
        Note& n = note[static_cast<std::size_t>(k)];
        ++n.images;
        const V3 moi = ici.Moi().pos;
        const float depuisLui = static_cast<float>(s.cable.ms - s.P(0).vu) / 1000.0f;  // l'image de l'hote date un peu
        std::map<std::uint64_t, std::uint32_t> numeros;
        for (const auto& [cle, v] : s.P(0).foule.suivies) if (v.voiture && v.e.numero) numeros[v.r.lo] = v.e.numero;
        std::map<std::uint64_t, int> ici_, la_;
        for (const auto& [id, e] : ici.etres) if (Visible(e) && e.aNous) ++ici_[e.modele];
        for (const auto& [id, e] : la.etres) if (e.voiture) ++la_[e.modele];
        for (const auto& [modele, combien] : ici_)
            if (const int plus = combien - (la_.count(modele) ? la_[modele] : 0); plus > 0) { n.trop += plus; if (n.quiTrop.empty()) n.quiTrop = "modele " + std::to_string(modele & 0xFF) + ", " + std::to_string(combien) + " au lieu de " + std::to_string(la_[modele]); }
        for (const auto& [id, v] : la.etres) {
            if (!v.voiture || id < 100 || (R(0).ames.count(id) && R(0).ames.at(id).mission)) continue;
            const V3 vraie = ve::Plus(v.pos, ve::Fois(v.vit, depuisLui));
            const float loin = ve::Long(ve::Moins(vraie, moi));
            if (loin > (ve::Long(v.vit) < 0.5f ? std::min(rayon, 115.0f) : rayon)) { depuis[static_cast<std::size_t>(k)].erase(id); continue; }
            const std::uint32_t la_depuis = depuis[static_cast<std::size_t>(k)].try_emplace(id, s.cable.ms).first->second;
            const auto num = numeros.find(id);
            const auto c = num == numeros.end() ? s.P(k).foule.copies.end() : s.P(k).foule.copies.find(num->second);
            const Etre* e = c == s.P(k).foule.copies.end() || c->second.etape == mo::Etape::kVue ? nullptr : ici.Lui(c->second.r);
            if (s.cable.ms - la_depuis > 5000 && (++n.attendues, !e)) ++n.absentes, ++n.manque[id];
            if (!e || ici.ms - e->neeA < 400) continue;                   // un ecart se referme en moins de trois dixiemes de seconde
            const V3 d = ve::Moins(e->pos, vraie);
            const float ecart = ve::Long(d), haut = std::fabs(d.z);
            const Tole &x = T(la, id), &y = T(ici, c->second.r.lo);
            const float tourne = ve::EcartDeg(ve::DesAngles({x.tangage, x.roulis, v.cap}), ve::DesAngles({y.tangage, y.roulis, e->cap}));
            ++n.vues, n.a1m += ecart < 1, n.a3m += ecart < 3, n.haut += haut < 0.5f;
            n.somme += ecart, n.tourne += tourne;
            n.ecarts.push_back(ecart);
            char qui[200];
            std::snprintf(qui, sizeof(qui), "la voiture %llu, a %.0f m, allure %.1f, nee il y a %.1f s", static_cast<unsigned long long>(id), loin, ve::Long(v.vit), static_cast<float>(ici.ms - e->neeA) / 1000.0f);
            if (ecart > n.pire) n.pire = ecart, n.qui = qui;
            if (haut > n.pireHaut) n.pireHaut = haut, n.quiHaut = qui;
            n.pireTourne = std::max(n.pireTourne, tourne);
            if (!v.mort && la.Assis(id, ve::kVolant) && loin < 60 && ici.ms - e->neeA > 4000) ++n.conduites, n.sansPilote += !ici.Assis(c->second.r.lo, ve::kVolant);
        }
    }
    void Compter(int k) {
        const auto j = static_cast<std::size_t>(k);
        if (!s.P(k).partie.Dedans()) return;
        int n = 0;
        for (const auto& [id, e] : Chez(k).etres) n += Visible(e) && e.modele == suivi;
        const std::uint32_t dt = vuA[j] ? s.cable.ms - vuA[j] : 0;
        vuA[j] = s.cable.ms;
        auPlus[j] = std::max(auPlus[j], n);
        if (n > 1) deux[j] += dt;
        if (!n) aucune[j] += dt;
    }
    void Suivre(std::uint64_t modele) { suivi = modele, vuA = {}, deux = {}, aucune = {}, auPlus = {}; }
    // Une ligne du journal « hnh_circulation1170 » : la derniere, et l'une de ses cles ; -1 : absente.
    double Lu(int k, const char* cle) {
        const auto& j = Chez(k).journal;
        const auto l = std::find_if(j.rbegin(), j.rend(), [](const std::string& x) { return x.find("hnh_circulation1170 ") != std::string::npos; });
        if (l == j.rend()) return -1;
        const std::size_t ou = l->find(std::string(" ") + cle + "=");
        return ou == std::string::npos ? -1 : std::atof(l->c_str() + ou + std::strlen(cle) + 2);
    }
};

float Median(std::vector<float> v, float part) {
    if (v.empty()) return 0;
    const auto n = static_cast<std::size_t>(part * static_cast<float>(v.size() - 1));
    std::nth_element(v.begin(), v.begin() + static_cast<std::ptrdiff_t>(n), v.end());
    return v[n];
}

// ================================================================== 1. la rue : loin, pres, en pente, en virage, a l'arret, sur le toit, avec une sirene
void Peupler(Trois& n) {
    n.Ville(0, {100, 95, 30}, 0, 0);
    for (int i = 0; i < 14; ++i) {                                        // elles tournent, la plupart autour de quarante a soixante metres
        const float a = static_cast<float>(i) * 2.39996f, d = 18 + 9.0f * static_cast<float>(i), v = 6 + 2.0f * static_cast<float>(i % 5), r = 38 + 6.0f * static_cast<float>(i % 4);
        n.Auto(0, 500 + static_cast<unsigned>(i), 0xC0DE0000ull + static_cast<unsigned>(i % 8), n.Sur(100 + std::cos(a) * d, 95 + std::sin(a) * d), a, v, i % 2 ? v / r : -v / r, 540 + static_cast<unsigned>(i));
    }
    for (int i = 0; i < 2; ++i)                                           // et deux font le grand tour, vite
        n.Auto(0, 520 + static_cast<unsigned>(i), 0xC0DE0000ull + static_cast<unsigned>(i), n.Sur(i ? -30.0f : 230.0f, 95), i ? 3.14159265f : 0.0f, 15, 15.0f / 130, 560 + static_cast<unsigned>(i));
    for (int i = 0; i < 9; ++i) {
        const float a = 1 + static_cast<float>(i) * 2.39996f, d = 22 + 12.0f * static_cast<float>(i);
        n.Garer(580 + static_cast<unsigned>(i), 0xC0DE0000ull + static_cast<unsigned>(i % 8), n.Sur(100 + std::cos(a) * d, 95 + std::sin(a) * d), a);
    }
    n.Garer(595, quatre::kTaxi, n.Sur(135, 100), 0.4f);                   // sur le toit
    T(n.Hote(), 595).roulis = 3.0f;
    T(n.Hote(), 503).sirene = true;
    n.s.Poser(0, n.Sur(100, 90, 1)), n.s.Poser(1, n.Sur(150, 120, 1)), n.s.Poser(2, n.Sur(55, 40, 1));
}
void LaRue() {
    Trois n;
    Peupler(n);
    n.Commencer({1, 2}, 25000);
    n.mesurer = true;
    n.Passe(45000);
    n.mesurer = false;
    for (const int k : {1, 2}) {
        const Note& x = n.note[static_cast<std::size_t>(k)];
        std::printf("  chez l'invite %d : a moins de 1 m %.1f %%, de 3 m %.1f %% du temps ; ecart moyen %.2f m, neuf fois sur dix sous %.2f m, au pire %.1f m (%s)\n", k, x.Part(x.a1m), x.Part(x.a3m),
                    x.vues ? x.somme / static_cast<double>(x.vues) : 0.0, Median(x.ecarts, 0.9f), x.pire, x.qui.c_str());
        std::printf("    hauteur juste (0,5 m) %.1f %% du temps, au pire %.1f m (%s) ; penchee de %.1f degres de trop en moyenne, %.0f au pire\n", x.Part(x.haut), x.pireHaut, x.quiHaut.c_str(),
                    x.vues ? x.tourne / static_cast<double>(x.vues) : 0.0, x.pireTourne);
        std::printf("    absentes %.1f %% du temps ; en trop %.2f par image (%s) ; sans personne au volant a moins de 60 m %.1f %%\n", x.attendues ? 100.0 * static_cast<double>(x.absentes) / static_cast<double>(x.attendues) : 0.0,
                    static_cast<double>(x.trop) / static_cast<double>(std::max(1L, x.images)), x.quiTrop.c_str(), x.conduites ? 100.0 * static_cast<double>(x.sansPilote) / static_cast<double>(x.conduites) : 0.0);
        for (const auto& [id, combien] : x.manque) {
            const auto v = n.s.P(0).foule.suivies.find(mo::CleDe(n.Hote().De(id)));
            const std::uint32_t numero = v == n.s.P(0).foule.suivies.end() ? 0 : v->second.e.numero;
            const auto c = n.s.P(k).foule.copies.find(numero);
            const V3 la = n.Hote().etres[id].pos;
            std::printf("      absente %ld images : la voiture %llu, a %.0f m, allure %.1f, numero %u, %s, refus %u ms\n", combien, static_cast<unsigned long long>(id), ve::Long(ve::Moins(la, n.Chez(k).Moi().pos)),
                        ve::Long(n.Hote().etres[id].vit), numero, c == n.s.P(k).foule.copies.end() ? "inconnue" : c->second.etape == mo::Etape::kVue ? c->second.voulue ? "voulue" : "pas voulue" : "nee",
                        c == n.s.P(k).foule.copies.end() || !c->second.refus.Attend(n.Chez(k).ms) ? 0u : 1u);
        }
        CHECK(x.vues > 20000);
        CHECK(x.Part(x.a1m) > 97 && x.Part(x.a3m) > 99.5f && x.pire < 4);
        CHECK(x.Part(x.haut) > 99.5f && x.pireHaut < 1);
        CHECK(x.tourne / static_cast<double>(std::max(1L, x.vues)) < 2);
        CHECK(static_cast<double>(x.absentes) < 0.03 * static_cast<double>(std::max(1L, x.attendues)));
        CHECK(x.trop == 0);
        CHECK(static_cast<double>(x.sansPilote) < 0.05 * static_cast<double>(std::max(1L, x.conduites)));
        // Ce que le journal dit de lui-meme doit etre vrai : la note de la partie en depend.
        const double dit = n.Lu(k, "ecart_cm"), vrai = x.vues ? 100 * x.somme / static_cast<double>(x.vues) : 0;
        std::printf("    son journal : attendus=%.0f montres=%.0f doubles=%.0f manquantes=%.0f ecart_cm=%.0f pire_cm=%.0f hauteur_cm=%.0f sans_conducteur=%.0f ; vrai ecart %.0f cm ; refus=%.0f au_loin=%.0f\n", n.Lu(k, "attendus"), n.Lu(k, "montres"),
                    n.Lu(k, "doubles"), n.Lu(k, "manquantes"), dit, n.Lu(k, "pire_cm"), n.Lu(k, "hauteur_cm"), n.Lu(k, "sans_conducteur"), vrai, n.Lu(k, "refus"), n.Lu(k, "au_loin"));
        CHECK(dit >= 0 && std::fabs(dit - vrai) < 40 && n.Lu(k, "attendus") > 10 && n.Lu(k, "montres") >= n.Lu(k, "attendus") - 3 && n.Lu(k, "doubles") == 0);
        // Sur le toit, avec sa sirene : pareil chez lui.
        const std::uint64_t toit = n.Copie(k, 595), hurle = n.Copie(k, 503);
        const bool couchee = toit && Couchee(T(n.Chez(k), toit)), sirene = hurle && T(n.Chez(k), hurle).sirene;
        std::printf("    celle qui est sur le toit : %s ; la sirene : %s\n", !toit ? "ABSENTE" : couchee ? "sur le toit" : "SUR SES ROUES", !hurle ? "pas pres de lui" : sirene ? "allumee" : "MUETTE");
        CHECK(couchee && (!hurle || sirene));
    }
    std::printf("  ordres : %ld places posees, %ld paires ecartees ; neuve poussee vide %d fois, juste apres un siege %d fois, assise trop tot %d fois\n", g_poses, g_ecartees, circuler::g_vides, circuler::g_suite, circuler::g_tropTot);
    CHECK(!circuler::g_vides && !circuler::g_suite && !circuler::g_tropTot);
    CHECK(n.Fautes("la rue a trois"));
}

// ================================================================== 2. une file de voitures arrive : chacune nait a sa vraie place, sans attendre que celle d'avant se pousse
void LaFile() {
    Trois n;
    n.Ville(0, {100, 95, 30}, 0, 0);
    n.s.Poser(0, n.Sur(100, 90, 1)), n.s.Poser(1, n.Sur(150, 120, 1)), n.s.Poser(2, n.Sur(55, 40, 1));
    for (int i = 0; i < 4; ++i) n.Auto(1, 700 + static_cast<unsigned>(i), 0xC0DE0002ull, n.Sur(190, 90 + 9.0f * static_cast<float>(i)), 0, 0, 0);  // dans la rue de l'invite, a lui seul, garees sur leur chemin
    n.Commencer({1, 2}, 20000);
    constexpr int kFile = 10;
    const float r = 60, v = 9;
    for (int i = 0; i < kFile; ++i) {                                     // sur un cercle de soixante metres, a dix metres l'une de l'autre
        const float a = -static_cast<float>(i) * 10 / r;
        n.Auto(0, 600 + static_cast<unsigned>(i), 0xC0DE0000ull + static_cast<unsigned>(i % 8), n.Sur(130 + std::cos(a) * r, 100 + std::sin(a) * r), a, v, v / r, 640 + static_cast<unsigned>(i));
    }
    std::map<std::pair<int, std::uint64_t>, std::uint32_t> connue, nee;
    std::map<std::pair<int, std::uint64_t>, float> loin;                  // a sa naissance, de combien elle est loin de la vraie, trois dixiemes de seconde apres
    const std::uint32_t debut = n.s.cable.ms;
    for (int pas = 0; pas < 1200; ++pas) {
        n.Passe(10);
        for (const int k : {1, 2})
            for (const auto& [cle, c] : n.s.P(k).foule.copies) {
                if (!c.voiture) continue;
                std::uint64_t vraie = 0;
                for (const auto& [q, x] : n.s.P(0).foule.suivies) if (x.e.numero == (cle & 0xFFFFu)) vraie = x.r.lo;
                if (vraie < 600 || vraie >= 600 + kFile) continue;
                const std::pair<int, std::uint64_t> qui{k, vraie};
                connue.try_emplace(qui, n.s.cable.ms);
                if (c.etape == mo::Etape::kVue) continue;
                nee.try_emplace(qui, n.s.cable.ms);
                if (n.s.cable.ms - nee[qui] >= 300 && !loin.count(qui)) loin[qui] = ve::Long(ve::Moins(n.Chez(k).etres[c.r.lo].pos, n.Hote().etres[vraie].pos));
            }
        if (nee.size() == 2 * kFile && loin.size() == 2 * kFile) break;
    }
    float attente = 0, somme = 0, pire = 0;
    for (const auto& [qui, a] : connue) { const float x = nee.count(qui) ? static_cast<float>(nee[qui] - a) / 1000.0f : 99.0f; attente = std::max(attente, x), somme += x; }
    for (const auto& [qui, d] : loin) pire = std::max(pire, d);
    std::printf("  une file de %d voitures : %zu nees sur %d en %.1f s ; attente moyenne %.1f s, au pire %.1f s ; a sa naissance, au pire a %.1f m de la vraie\n", kFile, nee.size(), 2 * kFile,
                static_cast<float>(n.s.cable.ms - debut) / 1000.0f, somme / static_cast<float>(std::max<std::size_t>(1, connue.size())), attente, pire);
    CHECK(nee.size() == 2 * kFile && attente < 5 && pire < 2);
    n.mesurer = true;
    n.Passe(15000);
    for (const int k : {1, 2}) {
        const Note& x = n.note[static_cast<std::size_t>(k)];
        std::printf("    chez l'invite %d, ensuite : a moins de 1 m %.1f %% du temps, au pire %.1f m (%s), absentes %.1f %%, en trop %ld\n", k, x.Part(x.a1m), x.pire, x.qui.c_str(),
                    x.attendues ? 100.0 * static_cast<double>(x.absentes) / static_cast<double>(x.attendues) : 0.0, x.trop);
        CHECK(x.Part(x.a1m) > 97 && x.pire < 4 && x.trop == 0 && static_cast<double>(x.absentes) < 0.02 * static_cast<double>(std::max(1L, x.attendues)));
    }
    CHECK(!circuler::g_vides && !circuler::g_suite && !circuler::g_tropTot);
    CHECK(n.Fautes("une file de voitures"));
}

// ================================================================== 3. le vol : une seule voiture chez chacun, a chaque image, et aucune copie vide laissee derriere
struct Vol { const char* nom; int un, deux; bool mauvaise; std::uint32_t apres; bool garee; };
void LeVol() {
    for (const Vol& cas : {Vol{"un invite, a 110 m de l'hote et du troisieme", 1, -1, false, 0, false}, Vol{"le meme, garee", 1, -1, false, 0, true}, Vol{"le meme, sur une mauvaise ligne", 1, -1, true, 0, false},
                           Vol{"deux invites au meme instant", 1, 2, false, 0, false}, Vol{"deux invites, 120 ms l'un apres l'autre, mauvaise ligne", 1, 2, true, 120, false}, Vol{"l'hote, a 110 m des deux invites", 0, -1, false, 0, false}}) {
        Trois n;
        n.Ville(0, {100, 95, 30}, 0, 0);
        const bool hote = cas.un == 0, ensemble = cas.deux >= 0;
        const V3 loin = n.Sur(100, 90, 1);
        // D'abord tous assez pres : la copie nait chez chacun avec son conducteur. Puis les autres s'eloignent, et le jeu simplifie celui-ci.
        n.s.Poser(0, n.Sur(100, 150, 1)), n.s.Poser(1, n.Sur(125, 185, 1)), n.s.Poser(2, n.Sur(140, 215, 1));
        if (cas.garee) n.Garer(500, kVolee, n.Sur(100, 200)); else n.Auto(0, 500, kVolee, n.Sur(100, 200), 0, 3, 0.4f, 520);
        n.Commencer({1, 2}, 20000);
        const bool prets = n.Attendre(40000, [&] { for (const int k : {1, 2}) { const std::uint64_t c = n.Copie(k, 500); if (!c || (!cas.garee && !n.Chez(k).Assis(c, ve::kVolant))) return false; } return true; });
        CHECK(prets);
        if (!prets) { std::printf("  vol par %s : la copie n'est jamais arrivee\n", cas.nom); continue; }
        if (!hote) n.s.Poser(0, loin);
        else n.s.Poser(1, n.Sur(210, 185, 1));
        if (!ensemble) n.s.Poser(2, n.Sur(205, 230, 1));
        n.Passe(3000);
        const auto sienne = [&](int k) { return k ? n.Copie(k, 500) : std::uint64_t{500}; };
        CHECK(sienne(cas.un) && (!ensemble || sienne(cas.deux)));
        if (!sienne(cas.un) || (ensemble && !sienne(cas.deux))) { std::printf("  vol par %s : sa copie a disparu\n", cas.nom); continue; }
        if (cas.mauvaise) n.s.cable.perte = 30, n.s.cable.kTrajet = 120, n.s.cable.gigue = 150, n.s.cable.renvoi = 30;
        n.Suivre(kVolee);
        for (const int k : {cas.un, cas.deux}) {
            if (k < 0) continue;
            Monde& lui = n.Chez(k);
            const std::uint64_t v = sienne(k);
            n.s.Poser(k, quatre::Porte(lui.etres[v]));
            if (const std::uint64_t la = lui.Assis(v, ve::kVolant)) lui.Descendre(la);  // il l'arrache de sa place
            lui.etres[v].vit = {};
            lui.Monter(Monde::moi, v, ve::kVolant);
            if (k == cas.un && cas.apres) n.Passe(cas.apres);
        }
        n.Passe(9000);
        const auto auVolant = [&](int k) { const Etre& e = n.Chez(k).Moi(); return e.dans && e.siege == ve::kVolant; };
        const int conduit = ensemble && !auVolant(cas.un) ? cas.deux : cas.un;
        n.s.P(conduit).roule = 9, n.s.P(conduit).vire = 0.2f;             // il s'en va avec
        n.Passe(6000);
        const Etre& vraie = n.Chez(conduit).etres[n.Chez(conduit).Moi().dans ? n.Chez(conduit).Moi().dans : sienne(conduit)];
        float pire = 0, avecLui = 0;                                      // vue de dehors ; et celle ou l'autre est assis a cote de lui, qui n'est jamais posee
        int restent[3] = {};
        for (int k = 0; k < 3; ++k)
            for (const auto& [id, e] : n.Chez(k).etres)
                if (e.voiture && e.modele == kVolee) {
                    ++restent[k];
                    float& d = n.Chez(k).Moi().dans == id ? avecLui : pire;
                    if (k != conduit) d = std::max(d, ve::Long(ve::Moins(e.pos, vraie.pos)));
                }
        std::printf("  vol par %s :\n    deux a la fois pendant %.2f s chez l'hote, %.2f et %.2f s chez les invites ; aucune pendant %.2f, %.2f et %.2f s ; a la fin %d, %d et %d ; il roule : au pire a %.1f m, %.1f m pour celui qui est avec lui ; %ld ordres a la vraie, donnee\n", cas.nom,
                    static_cast<float>(n.deux[0]) / 1000.0f, static_cast<float>(n.deux[1]) / 1000.0f, static_cast<float>(n.deux[2]) / 1000.0f, static_cast<float>(n.aucune[0]) / 1000.0f, static_cast<float>(n.aucune[1]) / 1000.0f,
                    static_cast<float>(n.aucune[2]) / 1000.0f, restent[0], restent[1], restent[2], pire, avecLui, g_donnees);
        for (int k = 0; k < 3; ++k) CHECK(!n.deux[static_cast<std::size_t>(k)] && n.aucune[static_cast<std::size_t>(k)] < 500 && restent[k] == 1);
        if (pire >= 5)
            for (int k = 0; k < 3; ++k)
                for (const auto& [id, e] : n.Chez(k).etres)
                    if (e.voiture && e.modele == kVolee) {
                        const std::uint32_t numero = n.s.Vue(k).assis[conduit];
                        const std::uint64_t mene = n.Chez(k).Assis(id, ve::kVolant);
                        std::printf("      chez %d%s : la voiture %llu, a %.1f m de la vraie, a %.0f m de lui, nee il y a %.1f s, %s, au volant %llu ; la sienne pour « vehicules » : %llu (numero %u)\n", k, k == conduit ? " (il conduit)" : "",
                                    static_cast<unsigned long long>(id), ve::Long(ve::Moins(e.pos, vraie.pos)), ve::Long(ve::Moins(e.pos, n.Chez(k).Moi().pos)), static_cast<float>(n.Chez(k).ms - e.neeA) / 1000.0f,
                                    e.aNous ? "a nous" : "rendue", static_cast<unsigned long long>(mene), static_cast<unsigned long long>(numero ? n.s.Vue(k).vehicule[numero].lo : 0), numero);
                    }
        CHECK(auVolant(conduit));
        CHECK(pire < 5);                                                  // sa voiture, menee par hnh_online_vehicules.hpp : il faut la 1.17 de « voitures »
        CHECK(n.Fautes(cas.nom));
        // L'hote le rejoint : dans cette seule voiture, c'est bien l'ami qui est au volant.
        n.s.P(conduit).roule = 0;
        n.Passe(2500);
        const V3 la = n.s.Joueur(conduit).pos;
        const int autre = hote ? 1 : 0;
        n.s.Poser(autre, {la.x + 18, la.y, Route(la.x + 18) + 1});
        n.Passe(9000);
        const Etre* corps = n.Chez(autre).Lui(n.s.Vue(autre).pantin[conduit]);
        const bool bien = corps && corps->dans && corps->siege == ve::kVolant && n.Chez(autre).etres[corps->dans].modele == kVolee;
        std::printf("    l'autre le rejoint : %s, %d voiture(s)\n", bien ? "il est au volant" : "PERSONNE de lui au volant", n.Chez(autre).Voitures(kVolee));
        if (n.Chez(autre).Voitures(kVolee) != 1)
            for (const auto& [id, e] : n.Chez(autre).etres)
                if (e.voiture && e.modele == kVolee)
                    std::printf("      la voiture %llu, nee il y a %.1f s, a %.0f m de la vraie, a %.0f m de lui, %s%s, au volant %llu\n", static_cast<unsigned long long>(id), static_cast<float>(n.Chez(autre).ms - e.neeA) / 1000.0f,
                                ve::Long(ve::Moins(e.pos, n.s.Joueur(conduit).pos)), ve::Long(ve::Moins(e.pos, n.Chez(autre).Moi().pos)), e.aNous ? "a nous" : "rendue", Trois::Visible(e) ? "" : ", cachee",
                                static_cast<unsigned long long>(n.Chez(autre).Assis(id, ve::kVolant)));
        CHECK(bien && n.Chez(autre).Voitures(kVolee) == 1);
        CHECK(n.Fautes("rejoindre celui qui l'a prise"));
    }
}

// ================================================================== 4. une copie garee disparait sans nous (le jeu la range, l'histoire recommence)
// Garee, elle n'est regardee que quatre fois par seconde (Guider) : d'ici la, plus un seul ordre ne doit partir vers elle.
void LesDisparues() {
    Trois n;
    n.Ville(0, {100, 95, 30}, 0, 0);
    for (int i = 0; i < 4; ++i) n.Garer(500 + static_cast<unsigned>(i), 0xC0DE0001ull + static_cast<unsigned>(i), n.Sur(109 + 6.0f * static_cast<float>(i), 66));
    n.s.Poser(0, n.Sur(100, 90, 1)), n.s.Poser(1, n.Sur(118, 80, 1)), n.s.Poser(2, n.Sur(150, 60, 1));
    n.Commencer({1, 2}, 20000);
    int parties = 0;
    for (unsigned i = 0; i < 4; ++i) {
        const std::uint64_t la = n.Copie(1, 500 + i);
        CHECK(la);
        if (!la) continue;
        n.Auto(1, 700 + i, 0xC0DE0006ull, n.Sur(118, 71.5f), 0, 0, 0);    // une voiture qui n'existe que chez lui, au milieu d'elles
        const long avant = g_ecartees;
        if (!n.Attendre(6000, [&] { return g_ecartees > avant + 8; })) continue;
        n.Chez(1).etres.erase(la);
        ++parties;
        n.Passe(500);
    }
    std::printf("  %d copies garees disparues pendant que leurs paires etaient ecartees\n", parties);
    CHECK(parties >= 3 && n.Fautes("une copie garee a disparu"));
}

// ================================================================== 5. son jeu se fige (il sauvegarde) juste apres des naissances ; puis il continue, ou il s'en va
// Fige, le jeu ne finit aucune voiture, et l'heure avance : elles ne doivent ni partir trop jeunes, ni etre lancees avant l'heure.
void LesArrets() {
    int soirees = 0, vides = 0;
    for (const std::uint32_t apres : {100u, 500u, 900u, 1300u, 2000u, 2600u})
        for (const std::uint32_t fige : {600u, 1200u, 2600u})
            for (const bool partir : {false, true}) {
                Trois n;
                circuler::g_vides = 0;
                n.Ville(0, {100, 95, 30}, 0, 0);
                for (int i = 0; i < 6; ++i) {
                    const float a = static_cast<float>(i) * 1.0472f;
                    n.Auto(0, 500 + static_cast<unsigned>(i), 0xC0DE0000ull + static_cast<unsigned>(i), n.Sur(115 + std::cos(a) * 26, 80 + std::sin(a) * 26), a, 7, 7.0f / 26, 540 + static_cast<unsigned>(i));
                }
                n.s.Poser(0, n.Sur(100, 90, 1)), n.s.Poser(1, n.Sur(115, 80, 1)), n.s.Poser(2, n.Sur(140, 60, 1));
                n.Commencer({1, 2}, 0);
                const auto& copies = n.s.P(1).foule.copies;
                if (!n.Attendre(40000, [&] { return std::any_of(copies.begin(), copies.end(), [](const auto& x) { return x.second.voiture && x.second.etape != mo::Etape::kVue; }); })) continue;
                n.Passe(apres);
                n.Chez(1).Arreter(true);
                n.Passe(fige);
                n.Chez(1).Arreter(false);
                n.Passe(partir ? 50 : 4000);
                if (partir) n.s.Quitter(1), n.Passe(7000);
                ++soirees, vides += circuler::g_vides;
                CHECK(!circuler::g_vides && n.Fautes("un jeu fige"));
            }
    std::printf("  %d soirees, jeu fige juste apres des naissances : %d neuves lancees sans personne\n", soirees, vides);
    CHECK(soirees == 36);
}

void Tout() {
    const auto avant = shvi::api();
    shvi::api() = &LeJeu();
    const char* const garde = std::getenv("SHVI_EXPERIMENTAL_VEHICLE");
    const std::string mot = garde ? garde : "", choix = std::getenv("HNH_ESSAI_RUE") ? std::getenv("HNH_ESSAI_RUE") : "";
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", "1");
    const auto essai = [&](const char* nom, void (*f)()) {
        if (!choix.empty() && choix != nom) return;
        Monde seul;                                                       // native_exists parle au jeu du moment
        g_m = &seul;
#ifdef HNH_AVEC_CIRCULATION
        hnh_online::circulation::F().relire = true, hnh_online::degats::LesFonctions().relire = true;
        hnh_online::circulation::F(), hnh_online::degats::F();
#endif
        std::printf(" la rue : %s\n", nom);
        f();
    };
    essai("rue", LaRue);
    essai("file", LaFile);
    essai("vol", LeVol);
    essai("disparues", LesDisparues);
    essai("arrets", LesArrets);
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", mot.c_str());
    shvi::api() = avant;
    g_m = nullptr;
    quatre::g_c = nullptr;
}

}  // namespace rue1170
