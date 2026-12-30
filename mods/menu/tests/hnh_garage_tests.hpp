// HNH : la page « Garage » (samples/trainer/hnh_garage.hpp) et la lecture des tables du jeu (src/games/gta6/hnh_garage.h), sans le
// jeu. Inclus par trainer_tests.cpp, dont il prend le jeu imite, et la fenetre de hnh_fenetre_tests.hpp.
#pragma once
#include "../src/games/gta6/hnh_garage.h"

#include <deque>

namespace gar {

namespace noyau = shvi::gta6::garage;
using trainer::hnh::Garage;
std::uint32_t M(const char* mot) { return trainer::HashName32(mot); }

// ------------------------------------------------------------------ la lecture des tables
int g_verrou = 0, g_prises = 0;
void Prendre(void*) { ++g_verrou; ++g_prises; }
void Rendre(void*) { --g_verrou; }

// Une table du jeu en petit : le nombre a +14, les decalages a +18, rangee ou non a +20 et +21 ; une entree : ses donnees a +10,
// valide a +19, son empreinte a +20.
struct Memoire {
    std::vector<std::uint8_t> bloc = std::vector<std::uint8_t>(1 << 16);
    std::size_t libre = 0x100;
    template <typename T> void Mettre(std::size_t ou, T v) { std::memcpy(bloc.data() + ou, &v, sizeof(v)); }
    std::size_t Prendre(std::size_t n) { const std::size_t ici = libre; libre += (n + 15) & ~std::size_t{15}; return ici; }
    const std::uint8_t* A(std::size_t ou) const { return bloc.data() + ou; }
    std::size_t Table(const std::vector<std::pair<std::uint32_t, std::size_t>>& entrees, bool rangee, std::uint32_t invalide = 0) {
        const std::size_t t = Prendre(0x30), d = Prendre(entrees.size() * 4 + 4);
        for (std::size_t k = 0; k < entrees.size(); ++k) {
            const std::size_t e = Prendre(0x30);
            Mettre<const std::uint8_t*>(e + 0x10, A(entrees[k].second));
            Mettre<std::uint8_t>(e + 0x19, entrees[k].first == invalide ? 0 : 1);
            Mettre<std::uint32_t>(e + 0x20, entrees[k].first);
            Mettre<std::uint32_t>(d + k * 4, static_cast<std::uint32_t>(e));
        }
        Mettre<std::uint32_t>(t + 0x14, static_cast<std::uint32_t>(entrees.size()));
        Mettre<const std::uint8_t*>(t + 0x18, A(d));
        Mettre<std::uint8_t>(t + 0x20, 1);
        Mettre<std::uint8_t>(t + 0x21, rangee ? 0 : 1);
        return t;
    }
};

void LesTables() {
    for (const bool rangee : {true, false}) {
        Memoire m;
        std::vector<std::pair<std::uint32_t, std::size_t>> pieces;
        for (std::uint32_t k = 1; k <= 9; ++k) {
            const std::size_t d = m.Prendre(0x20);
            m.Mettre<std::uint32_t>(d + 0x0C, k <= 4 ? 0xAAu : 0xBBu);
            m.Mettre<std::uint32_t>(d + 0x10, 0x50u + k);
            m.Mettre<std::uint32_t>(d + 0x18, 0x90u + k);
            pieces.push_back({k * 0x10000000u, d});
        }
        const std::size_t deux = m.Prendre(0x40), une = m.Prendre(0x20), autre = m.Prendre(0x20), donnees = m.Prendre(0x20);
        const std::uint32_t a[] = {0x10000000u, 0x30000000u, 0x77777777u, 0x40000000u}, b[] = {0x90000000u, 0x20000000u};  // 77777777 : inconnue ; 40000000 : invalide
        for (std::size_t k = 0; k < 4; ++k) m.Mettre(une + k * 4, a[k]);
        for (std::size_t k = 0; k < 2; ++k) m.Mettre(autre + k * 4, b[k]);
        m.Mettre<std::uint32_t>(deux + 0x08, 0xAA);
        m.Mettre<std::uint32_t>(deux + 0x14, 4);
        m.Mettre<const std::uint8_t*>(deux + 0x18, m.A(une));
        m.Mettre<std::uint32_t>(deux + 0x28, 0xBB);
        m.Mettre<std::uint32_t>(deux + 0x34, 2);
        m.Mettre<const std::uint8_t*>(deux + 0x38, m.A(autre));
        m.Mettre<std::uint32_t>(donnees + 0x14, 2);
        m.Mettre<const std::uint8_t*>(donnees + 0x18, m.A(deux));
        const std::uint8_t *tp = m.A(m.Table(pieces, rangee, 0x40000000u)), *ta = m.A(m.Table({{0x1234u, donnees}, {0x9999u, donnees}}, rangee)), *socle = m.bloc.data();
        std::uint8_t mission = 0;
        noyau::Calls c;
        c.prendre = &Prendre;
        c.rendre = &Rendre;
        c.verrou = &m;
        c.pieces = &tp;
        c.acceptees = &ta;
        c.socle = &socle;
        c.mission = &mission;
        noyau::Piece l[8];
        g_prises = 0;
        CHECK(noyau::Lister(c, 0x1234, l, 8) == 4 && g_verrou == 0 && g_prises == 1);
        CHECK(l[0].emplacement == 0xAA && l[0].piece == 0x10000000u && l[0].sorte == 0x51 && l[0].nom == 0x91 && l[0].ligne == 0xAA);
        CHECK(l[1].piece == 0x30000000u && l[2].piece == 0x90000000u && l[2].emplacement == 0xBB && l[2].ligne == 0xBB);
        CHECK(l[3].piece == 0x20000000u && l[3].emplacement == 0xAA && l[3].ligne == 0xBB);  // l'emplacement vient de la piece
        noyau::Piece court[2];
        CHECK(noyau::Lister(c, 0x1234, court, 2) == 4 && court[1].piece == 0x30000000u);  // rien au dela de la place donnee
        CHECK(noyau::Lister(c, 0x1234, nullptr, 0) == 4);
        CHECK(noyau::Lister(c, 0x5555, l, 8) == noyau::kInconnue && noyau::Lister(c, 0, l, 8) == noyau::kInconnue);
        const std::uint8_t* rien = nullptr;
        c.acceptees = &rien;
        CHECK(noyau::Lister(c, 0x1234, l, 8) == noyau::kPasPret);
        const std::uint8_t* perdue = reinterpret_cast<const std::uint8_t*>(std::uintptr_t{0x10});
        c.acceptees = &perdue;
        CHECK(noyau::Lister(c, 0x1234, l, 8) == noyau::kPasPret && g_verrou == 0);  // une adresse perdue : le verrou est rendu
        // les versions toutes faites : celles du modele, et celle que porte un vehicule
        CHECK(noyau::Versions(c, 0x77ull, nullptr, 0) == noyau::kAutreJeu && noyau::Version(c, 1, 2) == 0);  // un jeu qui differe la seulement
        const std::size_t tv = m.Table({{0x100u, donnees}, {0x200u, donnees}, {0x300u, donnees}, {0x400u, donnees}}, rangee, 0x300u);
        for (std::size_t k = 0; k < 4; ++k) m.Mettre<std::uint64_t>(noyau::detail::Lit<std::uint32_t>(noyau::detail::Lit<const std::uint8_t*>(m.A(tv), 0x18), k * 4) + 0x28, k == 1 ? 0x88ull : 0x77ull);
        const std::uint8_t* versions = m.A(tv);
        c.versions = &versions;
        std::uint32_t vl[4] = {};
        CHECK(noyau::Versions(c, 0x77ull, vl, 4) == 2 && vl[0] == 0x100 && vl[1] == 0x400 && vl[2] == 0);  // 200 : un autre modele ; 300 : invalide
        CHECK(noyau::Versions(c, 0x77ull, vl, 1) == 2 && noyau::Versions(c, 0x99ull, vl, 4) == 0 && noyau::Versions(c, 0, vl, 4) == noyau::kAutreJeu);
        static std::uint8_t vehicule[0x100], composant[0x300];
        const std::uint32_t numero = 0x40123, portee = 0x400;
        std::memcpy(vehicule + 0x9C, &numero, 4);
        std::memcpy(composant + 0x2E4, &portee, 4);
        c.entite = [](const std::uint64_t* r) -> const std::uint8_t* { return r[0] == 0x3333 && r[1] == 0x4444 ? vehicule : r[0] == 0x10 ? reinterpret_cast<const std::uint8_t*>(std::uintptr_t{0x10}) : nullptr; };
        c.composant = [](std::uint32_t n) -> const std::uint8_t* { return n == 0x40123 ? composant : nullptr; };
        CHECK(noyau::Version(c, 0x3333, 0x4444) == 0x400 && noyau::Version(c, 5, 6) == 0 && noyau::Version(c, 0, 0) == 0 && noyau::Version(c, 0x10, 0) == 0 && g_verrou == 0);
        CHECK(noyau::EnMission(c) == 0);
        mission = 1;
        CHECK(noyau::EnMission(c) == 1);
    }
    CHECK(noyau::Lister({}, 0x1234, nullptr, 0) == noyau::kAutreJeu && noyau::EnMission({}) == noyau::kAutreJeu);
    // un autre jeu, ou un octet different : rien n'est branche
    std::uint32_t bad = 1;
    std::vector<std::uint8_t> faux(0x6000);
    CHECK(!noyau::Find(1, reinterpret_cast<std::uintptr_t>(faux.data()), faux.size(), &bad) && bad == 0);
    CHECK(!noyau::Find(noyau::kBuild, reinterpret_cast<std::uintptr_t>(faux.data()), faux.size(), &bad) && bad == noyau::kSites[0].rva);
    static_assert(sizeof(noyau::Piece) == sizeof(trainer::hnh::garage::Piece));
    static_assert(sizeof(noyau::Peinture) == sizeof(trainer::hnh::garage::Peinture) && offsetof(noyau::Peinture, couleur) == offsetof(trainer::hnh::garage::Peinture, couleur));
    static_assert(offsetof(noyau::Piece, piece) == offsetof(trainer::hnh::garage::Piece, piece) && offsetof(noyau::Piece, ligne) == offsetof(trainer::hnh::garage::Piece, ligne));
}

// Une piece du jeu en petit, avec ses effets : le premier de chaque liste est a sauter, comme dans le jeu.
struct UneFiche { std::uint32_t cle, place; std::vector<std::pair<std::uint32_t, std::uint32_t>> effets; std::uint32_t peinture = 0, region = 1; bool chargee = true; };
std::size_t Fiche(Memoire& m, const UneFiche& f) {
    const std::size_t e = m.Prendre(0x80), d = m.Prendre(0x20), effets = m.Prendre(f.effets.size() * 8 + 16), types = m.Prendre(f.effets.size() * 4 + 16);
    m.Mettre<std::uint32_t>(d + 0x0C, f.place);
    m.Mettre<const std::uint8_t*>(e + 0x10, m.A(d));
    m.Mettre<std::uint8_t>(e + 0x19, f.chargee ? 1 : 0);
    m.Mettre<std::uint32_t>(e + 0x20, f.cle);
    m.Mettre<std::uint32_t>(e + 0x2C, static_cast<std::uint32_t>(f.effets.size()) + 1);
    m.Mettre<const std::uint8_t*>(e + 0x30, m.A(effets));
    m.Mettre<const std::uint8_t*>(e + 0x50, m.A(types));
    m.Mettre<std::uint8_t>(e + 0x70, 1);
    m.Mettre<std::uint8_t>(e + 0x71, 2);
    m.Mettre<std::uint32_t>(types, 0x44);  // sautes : jamais lus
    m.Mettre<std::uint32_t>(types + 4, 0x44);
    for (std::size_t k = 0; k < f.effets.size(); ++k) {
        const std::size_t x = m.Prendre(0x20), y = m.Prendre(0x30);
        m.Mettre<std::uint32_t>(y + 0x10, f.peinture);
        m.Mettre<std::uint32_t>(y + 0x18, f.region);
        m.Mettre<std::uint32_t>(y + 0x1C, f.effets[k].second);
        m.Mettre<const std::uint8_t*>(x + 0x10, m.A(y));
        m.Mettre<const std::uint8_t*>(effets + (k + 1) * 8, m.A(x));
        m.Mettre<std::uint32_t>(types + (k + 2) * 4, f.effets[k].first);
    }
    return e;
}
std::size_t TableDe(Memoire& m, const std::vector<std::size_t>& fiches) {
    const std::size_t t = m.Prendre(0x30), d = m.Prendre(fiches.size() * 4 + 4);
    for (std::size_t k = 0; k < fiches.size(); ++k) m.Mettre<std::uint32_t>(d + k * 4, static_cast<std::uint32_t>(fiches[k]));
    m.Mettre<std::uint32_t>(t + 0x14, static_cast<std::uint32_t>(fiches.size()));
    m.Mettre<const std::uint8_t*>(t + 0x18, m.A(d));
    return t;
}

void LesPeintures() {
    Memoire m;
    const std::vector<UneFiche> f = {
        {0x51u, 0xCC, {{0x44u, 0}}, 0xA1, 9},          // une autre region : apres les autres
        {0x52u, 0xCC, {{0x26u, 0}, {0x44u, 0}}, 0xA1}, // la peinture n'est pas toujours le premier effet
        {0x53u, 0xCC, {{0x26u, 0}}},                   // meme emplacement, mais pas une peinture
        {0x54u, 0xDD, {{0x44u, 0}}, 0xA1},             // une peinture d'un autre emplacement
        {0x55u, 0xCC, {{0x44u, 1}}, 0xA1},             // la seconde couleur
        {0x56u, 0xCC, {{0x44u, 0}}, 0xA1, 1, false},   // pas chargee
        {0x57u, 0xCC, {{0x99u, 0}, {0x6Au, 0}}, 0xA1}, // des types inconnus
        {0x58u, 0xCC, {{0x44u, 0}}, 0xB2},
        {0x59u, 0xCC, {}},
        {0x5Au, 0, {{0x44u, 0}}, 0xA1},                // nulle part ou la monter
        {0x5Bu, 0xCC, {{0x44u, 0}}, 0xEE},             // une peinture que les tables de couleurs n'ont pas
    };
    std::vector<std::size_t> fiches;
    for (const UneFiche& x : f) fiches.push_back(Fiche(m, x));
    // A1 : une ligne par region ; B2 : une liste ; la premiere couleur des deux est celle par defaut
    const std::size_t la = m.Prendre(0x30), da = m.Prendre(0x60), lb = m.Prendre(0x30), db = m.Prendre(0x90), rouge = m.Prendre(0x20), bleu = m.Prendre(0x20), defaut = m.Prendre(0x20);
    m.Mettre<std::uint32_t>(la + 8, noyau::kCouleurParDefaut);
    m.Mettre<std::uint32_t>(la + 0x14 + 8, 0xC1);
    m.Mettre<std::uint32_t>(da + 0x4C, 2);
    m.Mettre<const std::uint8_t*>(da + 0x50, m.A(la));
    m.Mettre<std::uint32_t>(lb + 8, noyau::kCouleurParDefaut);
    m.Mettre<std::uint32_t>(lb + 0x14 + 8, 0xC2);
    m.Mettre<std::uint32_t>(db + 0x7C, 2);
    m.Mettre<const std::uint8_t*>(db + 0x80, m.A(lb));
    const std::size_t ta = m.Table({{0xA1u, da}}, false), tb = m.Table({{0xB2u, db}}, false), tc = m.Table({{0xC1u, rouge}, {0xC2u, bleu}, {noyau::kCouleurParDefaut, defaut}}, false);
    m.Mettre<std::uint32_t>(rouge + 0x0C, 0x0000C8u);  // l'octet haut n'est pas toujours FF dans les donnees
    m.Mettre<std::uint32_t>(bleu + 0x0C, 0x80C80000u);
    const std::uint8_t *tp = m.A(TableDe(m, fiches)), *socle = m.bloc.data(), *pa = m.A(ta), *pb = m.A(tb), *pc = m.A(tc), *versions = tp;
    static std::uint8_t vehicule[0x100], composant[0x400];
    const std::uint32_t numero = 0x40123;
    std::memcpy(vehicule + 0x9C, &numero, 4);
    const std::uint8_t* montees[] = {nullptr, m.A(fiches[2]), m.A(fiches[4]), m.A(fiches[1])};  // un vide, pas une peinture, la seconde couleur, la principale
    const auto porter = [&](std::uint32_t combien) {
        const std::uint8_t* const* ou = montees;
        std::memcpy(composant + 0x304, &combien, 4);
        std::memcpy(composant + 0x308, &ou, 8);
    };
    porter(4);
    noyau::Calls c;
    c.prendre = &Prendre;
    c.rendre = &Rendre;
    c.verrou = &m;
    std::uint8_t mission = 0;
    c.pieces = &tp;
    c.acceptees = &tp;
    c.socle = &socle;
    c.mission = &mission;
    c.versions = &versions;
    c.entite = [](const std::uint64_t* r) -> const std::uint8_t* { return r[0] == 0x3333 ? vehicule : r[0] == 0x10 ? reinterpret_cast<const std::uint8_t*>(std::uintptr_t{0x10}) : nullptr; };
    c.composant = [](std::uint32_t n) -> const std::uint8_t* { return n == 0x40123 ? composant : nullptr; };
    noyau::Peinture l[8];
    CHECK(noyau::Peintures(c, 0x3333, 1, l, 8) == noyau::kAutreJeu);  // ses octets different : rien
    c.peintures = true;
    CHECK(noyau::Peintures(c, 0x3333, 1, l, 8) == 4 && l[0].couleur == 0 && g_verrou == 0);  // sans les tables de couleurs, les peintures quand meme
    c.parRegion = &pa;
    c.parListe = &pb;
    c.couleurs = &pc;
    CHECK(noyau::Peintures(c, 0x3333, 1, l, 8) == 4 && l[0].piece == 0x52 && l[1].piece == 0x58 && l[2].piece == 0x5B && l[3].piece == 0x51 && l[0].emplacement == 0xCC);
    CHECK(l[0].couleur == 0xFF0000C8u && l[1].couleur == 0xFFC80000u && l[2].couleur == 0 && l[3].couleur == 0xFF0000C8u);
    noyau::Peinture court[2] = {};
    CHECK(noyau::Peintures(c, 0x3333, 1, court, 1) == 4 && court[0].piece == 0x52 && court[1].piece == 0 && noyau::Peintures(c, 0x3333, 1, nullptr, 0) == 4);
    porter(3);  // seulement la seconde couleur : celles de son rang
    CHECK(noyau::Peintures(c, 0x3333, 1, l, 8) == 1 && l[0].piece == 0x55);
    porter(2);  // aucune peinture montee
    CHECK(noyau::Peintures(c, 0x3333, 1, l, 8) == 0);
    porter(0xFFFFFFFFu);  // un nombre absurde
    CHECK(noyau::Peintures(c, 0x3333, 1, l, 8) == 0);
    porter(4);
    CHECK(noyau::Peintures(c, 5, 6, l, 8) == 0 && noyau::Peintures(c, 0, 0, l, 8) == noyau::kAutreJeu && noyau::Peintures(c, 0x10, 0, l, 8) == noyau::kPasPret && g_verrou == 0);
    const std::uint8_t *rien = nullptr, *perdue = reinterpret_cast<const std::uint8_t*>(std::uintptr_t{0x10});
    c.pieces = &rien;  // une table pas prete
    CHECK(noyau::Peintures(c, 0x3333, 1, l, 8) == noyau::kPasPret);
    c.pieces = &perdue;
    CHECK(noyau::Peintures(c, 0x3333, 1, l, 8) == noyau::kPasPret && g_verrou == 0);
    c.pieces = &tp;
    c.couleurs = &rien;  // les couleurs pas pretes : les peintures quand meme
    CHECK(noyau::Peintures(c, 0x3333, 1, l, 8) == 4 && l[0].couleur == 0);
}

// Les noms des couleurs, et ce qui n'en est pas une.
void LesTeintes() {
    using trainer::hnh::garage::TeinteDe;
    const auto nom = [](std::uint32_t c) { const int t = TeinteDe(c); return t < 0 ? std::string("?") : trainer::hnh::garage::NomDeTeinte(t); };
    for (const auto& [couleur, fr, en] : std::initializer_list<std::tuple<std::uint32_t, const char*, const char*>>{
             {0xFF000000u, "Noir", "Black"}, {0xFFFFFFFFu, "Blanc", "White"}, {0xFF404040u, "Gris foncé", "Dark grey"}, {0xFF808080u, "Gris", "Grey"}, {0xFFC0C0C0u, "Gris clair", "Light grey"},
             {0xFF0000C8u, "Rouge", "Red"}, {0xFF000060u, "Rouge foncé", "Dark red"}, {0xFFC80000u, "Bleu", "Blue"}, {0xFF600000u, "Bleu foncé", "Dark blue"}, {0xFFFFC090u, "Bleu clair", "Light blue"},
             {0xFF00A000u, "Vert", "Green"}, {0xFF0080FFu, "Orange", "Orange"}, {0xFF00E0FFu, "Jaune", "Yellow"}, {0xFF20406Eu, "Marron", "Brown"}, {0xFFA0C0E0u, "Beige", "Beige"},
             {0xFFC0C000u, "Turquoise", "Turquoise"}, {0xFFC83080u, "Violet", "Purple"}, {0xFFB040FFu, "Rose", "Pink"}, {0u, "?", "?"}, {12u, "?", "?"}, {0x7F0000C8u, "?", "?"}}) {
        trainer::hnh::anglais = false;
        CHECK(nom(couleur) == fr);
        trainer::hnh::anglais = true;
        CHECK(nom(couleur) == en);
        trainer::hnh::anglais = false;
    }
}

// ------------------------------------------------------------------ la page
constexpr std::uint32_t kCollection = 0xC0113C71u, kInconnu = 0x0BADF00Du, kInconnu2 = 0x0BADF00Eu;
constexpr std::uint64_t kModele = 0x6B13B6B43F959856ull, kAutreModele = 0x1111222233334444ull;
const shvi_entity_ref kVeh2{0x5555, 0x6666};

// Un jeu imite : ce que la voiture accepte, ce qu'elle porte, et des changements qui arrivent un peu plus tard, comme dans le vrai.
struct Atelier {
    std::vector<noyau::Piece> liste;
    std::map<std::uint64_t, std::map<std::uint32_t, std::uint32_t>> portees;  // par vehicule : emplacement -> piece
    struct Plus { std::uint64_t veh; std::uint32_t place, piece; int dans; };
    std::vector<Plus> plus;
    std::set<std::uint32_t> refusees;
    std::map<std::uint64_t, std::uint64_t> modeles{{kVeh.lo, kModele}, {kVeh2.lo, kModele}};
    std::vector<std::pair<std::uint32_t, bool>> gestes;  // chaque piece montee (vrai) ou enlevee
    std::uint64_t mission = 0, scene = 0;
    int code = 0;
    std::vector<std::uint32_t> versions, posees;  // celles du modele ; celles que le menu a demandees
    std::map<std::uint64_t, std::uint32_t> version;
    bool versionRefusee = false;
    std::vector<noyau::Peinture> peintures;
    int lecturesDesPeintures = 0;
    void Accepte(std::uint32_t place, std::initializer_list<std::uint32_t> pieces) { for (std::uint32_t p : pieces) liste.push_back({place, p, 0x5, 0x6, place}); }
    std::uint32_t Place(std::uint32_t piece) const {
        for (const auto& p : liste) if (p.piece == piece) return p.emplacement;
        for (const auto& p : peintures) if (p.piece == piece) return p.emplacement;
        return 0;
    }
    void AvecPeintures(std::uint32_t place, std::vector<std::pair<std::uint32_t, std::uint32_t>> l) {
        for (const auto& [piece, couleur] : l) peintures.push_back({place, piece, couleur});
        g_bound.insert(H("HNH_GARAGE_PAINTS"));
        g_faux[H("HNH_GARAGE_PAINTS")] = [this, place](const std::vector<std::uint64_t>& a) -> std::uint64_t {
            ++lecturesDesPeintures;
            if (!portees[a[0]][place]) return 0;  // elle ne porte pas de peinture
            for (std::size_t k = 0; k < peintures.size() && k < a[3]; ++k) std::memcpy(reinterpret_cast<std::uint8_t*>(static_cast<std::uintptr_t>(a[2])) + k * sizeof(noyau::Peinture), &peintures[k], sizeof(noyau::Peinture));
            return peintures.size();
        };
    }
    void Brancher() {
        for (const char* n : {"HNH_GARAGE_PARTS", "HNH_GARAGE_MISSION", "_0x5F92584040AFFA8B", "_0xF8D9720AB9633C40", "_0xBAF45734DD937C4E", "_0x987CB4E695EEC1BF"}) g_bound.insert(H(n));
        using V = std::vector<std::uint64_t>;
        g_results[H("DOES_ENTITY_EXIST")] = {1};
        g_results[H("IS_GAMEPLAY_CAM_RENDERING")] = {1};
        g_faux[H("GET_ENTITY_MODEL")] = [this](const V& a) -> std::uint64_t { return modeles.count(a[0]) ? modeles[a[0]] : 0x99; };
        g_faux[H("HNH_GARAGE_MISSION")] = [this](const V&) { return mission; };
        g_faux[H("GET_IS_LOADING_SCREEN_ACTIVE")] = [this](const V&) { return scene; };
        g_faux[H("_0x987CB4E695EEC1BF")] = [](const V&) -> std::uint64_t { return kCollection; };
        g_faux[H("HNH_GARAGE_PARTS")] = [this](const V& a) -> std::uint64_t {
            if (code < 0) return static_cast<std::uint32_t>(code);
            if (a[0] != kCollection) return static_cast<std::uint32_t>(noyau::kInconnue);
            for (std::size_t k = 0; k < liste.size() && k < a[2]; ++k) std::memcpy(reinterpret_cast<std::uint8_t*>(static_cast<std::uintptr_t>(a[1])) + k * sizeof(noyau::Piece), &liste[k], sizeof(noyau::Piece));
            return liste.size();
        };
        g_faux[H("_0x5F92584040AFFA8B")] = [this](const V& a) -> std::uint64_t { return portees[a[0]][static_cast<std::uint32_t>(a[2])]; };
        g_faux[H("_0xF8D9720AB9633C40")] = [this](const V& a) -> std::uint64_t {
            const auto piece = static_cast<std::uint32_t>(a[2]);
            CHECK(Place(piece) != 0 && a.size() == 3);  // jamais une piece que la voiture n'accepte pas
            gestes.push_back({piece, true});
            if (!refusees.count(piece)) plus.push_back({a[0], Place(piece), piece, 3});
            return 0;
        };
        g_faux[H("_0xBAF45734DD937C4E")] = [this](const V& a) -> std::uint64_t {
            const auto piece = static_cast<std::uint32_t>(a[2]);
            CHECK(Place(piece) != 0 && portees[a[0]][Place(piece)] == piece);  // une piece montee, pas un emplacement
            gestes.push_back({piece, false});
            if (!refusees.count(piece)) plus.push_back({a[0], Place(piece), 0, 3});
            return 0;
        };
    }
    void AvecVersions() {
        versions = {0x5EEDu, M("VEHICLEPRESET_CADDY_UNIQUE_LOWRIDER_PRESET1"), 0x0A11u, M("VEHICLEPRESET_ELEGY_UNIQUE_SB45_INTCON3_PRESET1")};
        version = {{kVeh.lo, 0x0A11u}, {kVeh2.lo, 0x0A11u}};
        for (const char* n : {"HNH_GARAGE_VERSIONS", "HNH_GARAGE_VERSION", "_0x6641A3E95C5A9BCF"}) g_bound.insert(H(n));
        using V = std::vector<std::uint64_t>;
        g_faux[H("HNH_GARAGE_VERSIONS")] = [this](const V& a) -> std::uint64_t {
            if (a[0] != kModele) return 0;
            for (std::size_t k = 0; k < versions.size() && k < a[2]; ++k) reinterpret_cast<std::uint32_t*>(static_cast<std::uintptr_t>(a[1]))[k] = versions[k];
            return versions.size();
        };
        g_faux[H("HNH_GARAGE_VERSION")] = [this](const V& a) -> std::uint64_t { return version[a[0]]; };
        g_faux[H("_0x6641A3E95C5A9BCF")] = [this](const V& a) -> std::uint64_t {
            const auto v = static_cast<std::uint32_t>(a[2]);
            CHECK(!v || std::find(versions.begin(), versions.end(), v) != versions.end());  // jamais une version d'un autre modele
            posees.push_back(v);
            if (versionRefusee) return 0;
            version[a[0]] = v ? v : versions[0];
            for (const char* mot : {"engine", "bumper_f", "bumper_r", "livery"}) plus.push_back({a[0], M(mot), mot[0] == 'e' ? 0xE1u : mot[0] == 'l' ? 0x99u : mot[7] == 'f' ? 0xF2u : 0xF5u, 10});  // ses pieces a elle
            return 0;
        };
    }
    void Passe() {
        for (Plus& p : plus) if (--p.dans == 0) portees[p.veh][p.place] = p.piece;
        std::erase_if(plus, [](const Plus& p) { return p.dans <= 0; });
    }
};

struct Essai {
    fen::Banc b;
    Atelier a;
    explicit Essai(bool anglais = false) : b(true, anglais) {
        a.Accepte(M("engine"), {0xE1, 0xE2, 0xE3});
        a.Accepte(M("brake"), {0xB1, 0xB2});
        a.Accepte(M("bumper_f"), {0xF1, 0xF2, 0xF3});
        a.Accepte(M("bumper_r"), {0xF4, 0xF5, 0xF6});
        a.Accepte(M("spoiler"), {0x51, 0x52});
        a.Accepte(M("livery"), {0x61, 0x62, 0x63});
        a.Accepte(M("rims"), {0x71});  // la sienne seulement : rien a choisir
        a.Accepte(kInconnu, {0x81, 0x82});
        a.Accepte(kInconnu2, {0x91, 0x92});
        for (const auto& v : {kVeh, kVeh2}) a.portees[v.lo] = {{M("engine"), 0xE1}, {M("bumper_f"), 0xF1}, {M("bumper_r"), 0xF4}, {M("rims"), 0x71}, {M("livery"), 0x61}, {kInconnu, 0x81}};
        a.Brancher();
        b.fx.t.Refresh();
    }
    void Au(const shvi_entity_ref& v) { g_results[H("GET_VEHICLE_PED_IS_USING")] = {v.lo, v.hi}; }
    void Attendre(std::uint32_t ms) {
        for (std::uint32_t t = 0; t < ms; t += 20) { a.Passe(); b.Image(20); }
    }
    static std::string Id(std::uint32_t place) { return "garage.p." + trainer::hnh::Code(place); }
    std::string Id(const char* mot) const { return Id(M(mot)); }
    std::vector<std::string> Choix(const std::string& id) const {
        const auto* l = b.Ligne("L", id);
        return l ? std::vector<std::string>(l->begin() + 2, l->end()) : std::vector<std::string>{};
    }
    std::uint32_t Porte(const char* mot, const shvi_entity_ref& v = kVeh) { return a.portees[v.lo][M(mot)]; }
    void Regler(const std::string& id, int k) { b.Dire("regler\t" + id + "\t" + std::to_string(k)); }
    bool Dit(const char* mot) const { return b.Message().find(mot) != std::string::npos; }
};

void LaPage() {
    for (const bool anglais : {false, true}) {
        Essai e(anglais);
        e.Attendre(300);
        CHECK(e.b.Ligne("C", "garage") && (*e.b.Ligne("C", "garage"))[3] == "Garage");
        CHECK(e.b.Valeur("garage.voiture") == (anglais ? "none" : "aucune") && !e.b.Ligne("O", "garage.max"));  // a pied : une phrase, rien d'autre
        e.b.Dire("agir\tgarage.max");
        CHECK(e.Dit(anglais ? "Get in a car" : "Monte d'abord dans une voiture") && e.b.Ton() == "non" && e.a.gestes.empty());

        e.Au(kVeh);
        e.Attendre(300);
        for (const char* id : {"garage.max", "garage.avant", "garage.hasard", "garage.garder"}) {
            const auto* l = e.b.Ligne("O", id);
            CHECK(l && l->size() == 13 && !(*l)[11].empty() && !(*l)[12].empty());
        }
        CHECK(e.b.Ligne("S", anglais ? "Performance" : "Performance") && e.b.Ligne("S", anglais ? "Bodywork" : "Carrosserie") && e.b.Ligne("S", anglais ? "Other parts" : "Autres pièces"));
        CHECK(!e.b.Ligne("S", anglais ? "Horn" : "Klaxon") && !e.b.Ligne("S", anglais ? "Wheels" : "Roues"));  // rien a y choisir : pas montre
        CHECK((*e.b.Ligne("O", e.Id("engine")))[11] == (anglais ? "Engine" : "Moteur") && (*e.b.Ligne("O", e.Id("bumper_f")))[11] == (anglais ? "Front bumper" : "Pare-chocs avant"));
        CHECK((*e.b.Ligne("O", Essai::Id(kInconnu)))[11] == (anglais ? "Special part 1" : "Pièce spéciale 1") && (*e.b.Ligne("O", Essai::Id(kInconnu2)))[11] == (anglais ? "Special part 2" : "Pièce spéciale 2"));
        using T = std::vector<std::string>;
        CHECK((e.Choix(e.Id("engine")) == (anglais ? T{"Original", "Level 1", "Level 2"} : T{"D'origine", "Niveau 1", "Niveau 2"})));
        CHECK((e.Choix(e.Id("bumper_f")) == (anglais ? T{"Original", "No. 1", "No. 2"} : T{"D'origine", "N° 1", "N° 2"})));
        CHECK((e.Choix(e.Id("spoiler")) == (anglais ? T{"Original (none)", "No. 1", "No. 2"} : T{"D'origine (rien)", "N° 1", "N° 2"})));
        CHECK((e.Choix(e.Id("livery")) == (anglais ? T{"Original", "No. 1", "No. 2", "None"} : T{"D'origine", "N° 1", "N° 2", "Sans"})));
        CHECK(e.b.Valeur(e.Id("engine")) == "0" && e.a.gestes.empty());  // montrer la page n'ecrit rien
        // jamais de code interne a l'ecran, et l'essai est dit
        for (const auto& l : e.b.vu)
            if (l[0] == "O" && l[1].rfind("garage.", 0) == 0) {
                CHECK(l[11].find("0BADF00") == std::string::npos && l[11].find('_') == std::string::npos);
                CHECK(l[1] == "garage.voiture" || l[3] == "ue");
            }
        // l'empreinte des inconnus est au journal
        CHECK(std::any_of(g_log.begin(), g_log.end(), [](const std::string& s) { return s.find("0BADF00D (inconnu)") != std::string::npos; }));
        // la fenetre du moteur garde mille options et seize pages
        CHECK(std::count_if(e.b.vu.begin(), e.b.vu.end(), [](const auto& l) { return l[0] == "O"; }) < 1000);
        CHECK(std::count_if(e.b.vu.begin(), e.b.vu.end(), [](const auto& l) { return l[0] == "C"; }) == static_cast<std::ptrdiff_t>(trainer::hnh::LesVolets().size()) + 1);
    }
}

void Monter() {
    Essai e;
    e.Au(kVeh);
    e.Attendre(100);
    e.Regler(e.Id("bumper_f"), 2);
    CHECK(e.Dit("Pare-chocs avant : N° 2…") && e.b.Ton() == "info");
    e.b.Image(20);
    CHECK(e.b.Valeur(e.Id("bumper_f")) == "2");  // la ligne montre deja le choix
    e.Attendre(600);
    CHECK(e.Porte("bumper_f") == 0xF3 && e.Dit("Pare-chocs avant : N° 2. C'est fait.") && e.b.Ton() == "ok");
    CHECK(e.a.gestes == (std::vector<std::pair<std::uint32_t, bool>>{{0xF3, true}}));  // le jeu enleve l'ancienne lui-meme
    e.Regler(e.Id("bumper_f"), 2);
    CHECK(e.Dit("Elle l'a déjà") && e.a.gestes.size() == 1);
    e.Regler(e.Id("bumper_f"), 0);  // celle d'origine
    e.Attendre(600);
    CHECK(e.Porte("bumper_f") == 0xF1 && e.Dit("D'origine. C'est fait."));
    // un aileron, puis rien : celui d'origine n'existe pas, on enleve celui qui est monte
    e.Regler(e.Id("spoiler"), 1);
    e.Attendre(600);
    CHECK(e.Porte("spoiler") == 0x51);
    e.Regler(e.Id("spoiler"), 0);
    e.Attendre(600);
    CHECK(e.Porte("spoiler") == 0 && e.a.gestes.back() == (std::pair<std::uint32_t, bool>{0x51, false}));
    e.Regler(e.Id("livery"), 3);
    e.Attendre(600);
    CHECK(e.Porte("livery") == 0 && e.Dit("Motif : Sans. C'est fait."));
    // un choix hors de la liste, une place qu'elle n'a pas, un nombre absurde : rien ne part
    const std::size_t avant = e.a.gestes.size();
    e.Regler(e.Id("bumper_f"), 3);
    CHECK(e.Dit("pas dans la liste") && e.b.Ton() == "non");
    e.Regler(e.Id("bumper_f"), -1);
    e.Regler(e.Id("horn"), 1);
    CHECK(e.Dit("n'a pas cet emplacement"));
    e.b.Dire("regler\tgarage.p.zzz\t1");
    e.b.Dire("regler\t" + e.Id("bumper_f") + "\tnan");
    e.b.Dire("agir\tgarage.inconnue");
    e.Attendre(600);
    CHECK(e.a.gestes.size() == avant);
    // le jeu refuse : c'est dit, et la ligne remontre ce que la voiture a vraiment
    e.a.refusees.insert(0xF2);
    e.Regler(e.Id("bumper_f"), 1);
    e.Attendre(4000);
    CHECK(e.Dit("Le jeu a refusé") && e.b.Ton() == "non" && e.b.Valeur(e.Id("bumper_f")) == "0");
    // trois clics rapides : seul le dernier choix reste
    e.a.refusees.clear();
    e.Regler(e.Id("bumper_r"), 1);
    e.Regler(e.Id("bumper_r"), 2);
    e.Attendre(800);
    CHECK(e.Porte("bumper_r") == 0xF6);
}

void LesBoutons() {
    Essai e;
    e.Au(kVeh);
    e.Attendre(100);
    e.b.Dire("agir\tgarage.max");
    CHECK(e.Dit("Tout au maximum : 2 pièces demandées…"));
    e.Attendre(800);
    CHECK(e.Porte("engine") == 0xE3 && e.Porte("brake") == 0xB2 && e.Porte("bumper_f") == 0xF1 && e.Dit("Tout au maximum : 2 pièces, c'est fait."));
    e.b.Dire("agir\tgarage.max");
    CHECK(e.Dit("elle l'est déjà"));
    // au hasard : que des pieces permises, le moteur et les inconnues ne bougent pas, les pare-chocs vont ensemble
    for (std::uint32_t g = 1; g <= 40; ++g) {
        e.b.fx.t.LeGarage().graine = g * 7919u;
        e.b.Dire("agir\tgarage.hasard");
        e.Attendre(900);
        CHECK(!e.b.fx.t.LeGarage().Attend() && e.Porte("engine") == 0xE3 && e.Porte("brake") == 0xB2 && e.a.portees[kVeh.lo][kInconnu] == 0x81);
        CHECK(e.Porte("bumper_f") - 0xF2 == e.Porte("bumper_r") - 0xF5 && e.Porte("bumper_f") >= 0xF2);
    }
    // comme avant : exactement l'etat vu a l'ouverture, les emplacements vides aussi
    e.b.Dire("agir\tgarage.avant");
    e.Attendre(1200);
    CHECK(e.Porte("engine") == 0xE1 && e.Porte("brake") == 0 && e.Porte("bumper_f") == 0xF1 && e.Porte("bumper_r") == 0xF4 && e.Porte("spoiler") == 0 && e.Porte("livery") == 0x61);
    e.b.Dire("agir\tgarage.avant");
    CHECK(e.Dit("elle l'est déjà"));
    // une partie refusee : combien, et lesquelles
    e.a.refusees.insert(0xE3);
    e.b.Dire("agir\tgarage.max");
    e.Attendre(4000);
    CHECK(e.Dit("1 sur 2") && e.Dit("Moteur") && !e.Dit("Freins") && e.b.Ton() == "non");
}

void QuandCeNestPasPossible() {
    Essai e;
    e.Au(kVeh);
    e.Attendre(100);
    e.a.scene = 1;  // un chargement
    e.Regler(e.Id("engine"), 1);
    CHECK(e.Dit("Pas maintenant") && e.b.Ton() == "non" && e.a.gestes.empty());
    e.a.scene = 0;
    e.a.mission = 1;
    e.Attendre(300);
    e.Regler(e.Id("engine"), 1);
    CHECK(e.Dit("Une mission est en cours") && e.b.Ton() == "non" && e.a.gestes.empty());
    CHECK((*e.b.Ligne("O", "garage.voiture"))[12].find("mission") != std::string::npos);
    // une mission qui commence pendant que des pieces partent : le reste ne part pas
    e.a.mission = 0;
    e.b.Dire("agir\tgarage.max");
    const std::size_t premieres = e.a.gestes.size();
    e.a.mission = 1;
    e.Attendre(600);
    CHECK(premieres <= 1 && e.a.gestes.size() == premieres && e.Dit("Une mission est en cours") && !e.b.fx.t.LeGarage().Attend());
    e.a.mission = 0;
    // la voiture disparait en route : la suite est abandonnee, et c'est dit
    e.b.Dire("agir\tgarage.max");
    e.Au({0, 0});
    g_results[H("DOES_ENTITY_EXIST")] = {0};
    const std::size_t parties = e.a.gestes.size();
    e.Attendre(600);
    CHECK(e.a.gestes.size() == parties && e.Dit("n'est plus là") && !e.b.fx.t.LeGarage().Attend());
    g_results[H("DOES_ENTITY_EXIST")] = {1};
    // a pied, la derniere voiture reste reglable tant qu'elle existe
    e.Au(kVeh);
    e.Attendre(100);
    e.Au({0, 0});
    e.Attendre(300);
    CHECK(e.b.Ligne("O", "garage.max"));
    // un drapeau de mission toujours leve n'est jamais cru
    {
        Essai f;
        f.a.mission = 1;
        f.Au(kVeh);
        f.Attendre(100);
        f.Regler(f.Id("engine"), 1);
        f.Attendre(600);
        CHECK(f.Porte("engine") == 0xE2);
    }
    // un vehicule qui n'accepte rien, un jeu qui charge encore, un autre jeu, une page cachee
    {
        Essai f;
        f.a.code = noyau::kInconnue;
        f.Au(kVeh);
        f.Attendre(300);
        CHECK(f.b.Valeur("garage.voiture") == "rien à changer" && !f.b.Ligne("O", "garage.max") && AuJournal("pas de piece pour elle dans la table du jeu (code -3)"));
        f.b.Dire("agir\tgarage.max");
        CHECK(f.Dit("n'a pas de pièce") && f.b.Ton() == "non" && f.a.gestes.empty());
        f.a.code = 0;  // ses pieces arrivent : la page les montre d'elle-meme
        f.Attendre(2600);
        CHECK(f.b.Ligne("O", "garage.max"));
        f.b.Dire("regler\tmenu.essais\t0");
        f.Attendre(300);
        CHECK(!f.b.Ligne("C", "garage"));
        f.b.Dire("regler\tmenu.essais\t1");
        g_bound.erase(H("HNH_GARAGE_PARTS"));
        f.Attendre(300);
        CHECK(!f.b.Ligne("C", "garage"));
        f.b.Dire("agir\tgarage.max");
        CHECK(f.a.gestes.empty());
    }
}

void Garder() {
    Essai e;
    fen::Dossier* const dossier = &e.b.dossier;
    e.Au(kVeh);
    e.Attendre(100);
    e.Regler(e.Id("bumper_f"), 2);
    e.Attendre(600);
    e.b.Dire("regler\tgarage.garder\t1");
    CHECK(e.Dit("activé. Pièces gardées : 1.") && e.b.Ton() == "ok");
    e.Regler(e.Id("engine"), 2);  // ce qui se monte ensuite est garde aussi
    e.Attendre(2000);
    CHECK(e.b.Valeur("garage.garder") == "1");
    const std::string texte = dossier->Texte("hnh_garage.txt");
    CHECK(texte.find("6B13B6B43F959856") == 0 && texte.find("000000F3") != std::string::npos && texte.find("000000E3") != std::string::npos);
    // une autre voiture du meme modele : elle reprend ces deux pieces toute seule, une seule fois
    e.a.gestes.clear();
    e.Au(kVeh2);
    e.Attendre(3000);
    CHECK(e.Porte("bumper_f", kVeh2) == 0xF3 && e.Porte("engine", kVeh2) == 0xE3 && e.a.gestes.size() == 2 && e.Dit("Ta voiture gardée : 2 pièces, c'est fait."));
    e.a.portees[kVeh2.lo][M("engine")] = 0xE1;
    e.Au({0, 0});
    e.Attendre(100);
    e.Au(kVeh2);
    e.Attendre(3000);
    CHECK(e.a.gestes.size() == 2);
    // un autre modele n'est pas touche
    e.a.modeles[0x7777] = kAutreModele;
    e.a.gestes.clear();
    e.Au({0x7777, 0x8888});
    e.Attendre(3000);
    CHECK(e.a.gestes.empty());
}

void GarderDUnePartieALAutre() {
    // le fichier suffit ; ce qu'elle n'accepte pas, ou ce qui est absurde, ne part jamais
    {
        Essai f;
        f.b.dossier.Ecrire("hnh_garage.txt", "n'importe quoi\n0 1:2\n6B13B6B43F959856 " + trainer::hnh::Code(M("bumper_f")) + ":000000F3 " + trainer::hnh::Code(M("engine")) + ":DEADBEEF " +
                                                 trainer::hnh::Code(M("horn")) + ":00000001 zz\n");
        f.b.fx.t.LeGarage().Dossier(f.b.dossier.Nom());
        f.a.mission = 0;
        f.Attendre(100);
        f.Au(kVeh);
        f.Attendre(3000);
        CHECK(f.Porte("bumper_f") == 0xF3 && f.Porte("engine") == 0xE1 && f.a.gestes.size() == 1 && f.b.Valeur("garage.garder") == "1");
        f.b.Dire("agir\tgarage.garder");  // la case, d'un clic
        CHECK(f.Dit("désactivé") && f.a.gestes.size() == 1);
        f.Attendre(1500);
        CHECK(f.b.dossier.Texte("hnh_garage.txt").empty() && f.b.Valeur("garage.garder") == "0");
    }
}

// Les versions toutes faites : la peinture vient avec elles. Changer, revenir, garder.
void LesVersions() {
    const std::uint32_t lowrider = M("VEHICLEPRESET_CADDY_UNIQUE_LOWRIDER_PRESET1");
    for (const bool anglais : {false, true}) {
        Essai e(anglais);
        e.a.AvecVersions();
        e.b.fx.t.Refresh();
        e.Au(kVeh);
        e.Attendre(300);
        using T = std::vector<std::string>;
        CHECK((e.Choix("garage.version") == (anglais ? T{"Original", "Lowrider Caddy", "Chameleon Elegy", "Version 3"} : T{"D'origine", "Lowrider Caddy", "Chameleon Elegy", "Version 3"})));
        CHECK(e.b.Ligne("S", anglais ? "Paint: ready-made versions" : "Peinture : versions toutes faites") && e.b.Valeur("garage.version") == "0" && e.a.posees.empty());
    }
    Essai e;
    e.a.AvecVersions();
    e.b.fx.t.Refresh();
    e.Au(kVeh);
    e.Attendre(300);
    e.Regler("garage.version", 4);
    CHECK(e.Dit("pas dans la liste") && e.b.Ton() == "non");
    e.Regler("garage.version", -1);
    e.b.Dire("regler\tgarage.version\tnan");
    e.Attendre(300);
    CHECK(e.a.posees.empty());
    e.Regler("garage.version", 1);
    e.Regler(e.Id("engine"), 2);  // juste apres : la piece attend que la version soit la
    e.Attendre(400);
    CHECK(e.a.posees == (std::vector<std::uint32_t>{lowrider}) && e.a.gestes.empty());
    e.Attendre(2000);
    CHECK(e.Porte("engine") == 0xE3 && e.Porte("bumper_f") == 0xF2 && e.Porte("livery") == 0x99 && e.b.Valeur("garage.version") == "1" && e.b.Ton() == "ok");
    CHECK(e.Choix(e.Id("livery")).size() == 5 && e.b.Valeur(e.Id("livery")) == "1");  // une piece que seule la version apporte se voit aussi
    CHECK((*e.b.Ligne("L", e.Id("bumper_f")))[2] == "D'origine" && e.b.Valeur(e.Id("bumper_f")) == "1");  // son origine ne change pas en route
    e.Regler("garage.version", 1);
    CHECK(e.Dit("Elle l'a déjà") && e.a.posees.size() == 1);
    // comme avant : sa version, puis chacune de ses pieces
    e.b.Dire("agir\tgarage.avant");
    e.Attendre(4000);
    CHECK(e.a.posees.back() == 0x0A11u && e.a.version[kVeh.lo] == 0x0A11u && e.b.Ton() == "ok");
    CHECK(e.Porte("engine") == 0xE1 && e.Porte("bumper_f") == 0xF1 && e.Porte("bumper_r") == 0xF4 && e.Porte("livery") == 0x61 && e.Porte("spoiler") == 0);
    e.b.Dire("agir\tgarage.avant");
    CHECK(e.Dit("elle l'est déjà"));
    // garder : la version revient d'abord, puis ce qui a ete monte dessus
    e.Regler("garage.version", 1);
    e.Attendre(2000);
    e.Regler(e.Id("bumper_r"), 2);
    e.Attendre(1000);
    e.b.Dire("regler\tgarage.garder\t1");
    e.Attendre(1500);
    const std::string garde = e.b.dossier.Texte("hnh_garage.txt");
    CHECK(garde.find("FFFFFFFE:" + trainer::hnh::Code(lowrider)) != std::string::npos);
    e.a.gestes.clear();
    e.Au(kVeh2);
    e.Attendre(6000);
    CHECK(e.a.version[kVeh2.lo] == lowrider && e.Porte("bumper_r", kVeh2) == 0xF6 && e.Porte("bumper_f", kVeh2) == 0xF2 && !e.b.fx.t.LeGarage().Attend());
    CHECK(e.b.dossier.Texte("hnh_garage.txt") == garde && e.a.gestes.size() == 1);  // le reste venait avec la version
    // le jeu refuse la version : ses pieces ne partent pas
    e.a.versionRefusee = true;
    e.a.gestes.clear();
    e.b.Dire("agir\tgarage.avant");
    e.Attendre(5000);
    CHECK(e.a.gestes.empty() && e.Dit("refusée par le jeu") && e.b.Ton() == "non" && !e.b.fx.t.LeGarage().Attend());
}

// La couleur : une peinture se choisit, se pose et se retient comme une piece.
constexpr std::uint32_t kPeinture = 0x9A1A7000u;
void Peindre(Essai& e, std::vector<std::pair<std::uint32_t, std::uint32_t>> l = {{0xC1, 0xFFC80000u}, {0xC2, 0xFF0000C8u}, {0xC3, 0xFF0000D0u}, {0xC4, 0}, {0xC5, 0xFF000000u}}) {
    e.a.portees[kVeh.lo][kPeinture] = e.a.portees[kVeh2.lo][kPeinture] = l.front().first;
    e.a.AvecPeintures(kPeinture, std::move(l));
    e.b.fx.t.Refresh();
}
void LaCouleur() {
    const std::string id = Essai::Id(kPeinture);
    using T = std::vector<std::string>;
    for (const bool anglais : {false, true}) {
        Essai e(anglais);
        Peindre(e);
        e.Au(kVeh);
        e.Attendre(300);
        CHECK(e.b.Ligne("O", id) && (*e.b.Ligne("O", id))[11] == (anglais ? "Colour" : "Couleur") && e.b.Ligne("S", anglais ? "Paint and liveries" : "Peinture et motifs"));
        // sans couleur lue : son numero ; deux rouges : numerotes
        CHECK((e.Choix(id) == (anglais ? T{"Original", "Black", "Red 1", "Red 2", "No. 4"} : T{"D'origine", "Noir", "Rouge 1", "Rouge 2", "N° 4"})));
        CHECK((*e.b.Ligne("O", Essai::Id(kInconnu)))[11] == (anglais ? "Special part 1" : "Pièce spéciale 1"));
        CHECK(e.a.gestes.empty() && e.b.Valeur(id) == "0");
    }
    Essai e;
    Peindre(e);
    e.Au(kVeh);
    e.Attendre(300);
    e.Regler(id, 2);
    CHECK(e.Dit("Couleur : Rouge 1…"));
    e.Attendre(600);
    CHECK(e.a.portees[kVeh.lo][kPeinture] == 0xC2 && e.Dit("Couleur : Rouge 1. C'est fait.") && e.b.Ton() == "ok" && e.b.Valeur(id) == "2");
    CHECK(e.a.gestes == (std::vector<std::pair<std::uint32_t, bool>>{{0xC2, true}}) && e.a.lecturesDesPeintures == 1);
    e.Regler(id, 5);
    CHECK(e.Dit("pas dans la liste") && e.a.gestes.size() == 1);
    // comme avant, puis au hasard : la couleur suit
    e.b.Dire("agir\tgarage.avant");
    e.Attendre(800);
    CHECK(e.a.portees[kVeh.lo][kPeinture] == 0xC1 && e.b.Ton() == "ok");
    std::set<std::uint32_t> tirees;
    for (std::uint32_t g = 1; g <= 30; ++g) {
        e.b.fx.t.LeGarage().graine = g * 7919u;
        e.b.Dire("agir\tgarage.hasard");
        e.Attendre(900);
        tirees.insert(e.a.portees[kVeh.lo][kPeinture]);
    }
    CHECK(tirees.size() >= 3 && !tirees.count(0));
    // gardee : elle revient sur une autre voiture du meme modele
    e.Regler(id, 1);
    e.Attendre(600);
    e.b.Dire("regler\tgarage.garder\t1");
    e.Attendre(1500);
    CHECK(e.b.dossier.Texte("hnh_garage.txt").find(trainer::hnh::Code(kPeinture) + ":000000C5") != std::string::npos);
    e.Au(kVeh2);
    e.Attendre(3000);
    CHECK(e.a.portees[kVeh2.lo][kPeinture] == 0xC5);
    // le jeu refuse : c'est dit
    e.a.refusees.insert(0xC3);
    e.Regler(id, 3);
    e.Attendre(4000);
    CHECK(e.Dit("Le jeu a refusé") && e.b.Ton() == "non" && e.b.Valeur(id) == "1");
}
void LaCouleurSansPieces() {
    const std::string id = Essai::Id(kPeinture);
    // une voiture que l'atelier ne connait pas : la couleur quand meme, et tout ce qui va avec
    {
        Essai e;
        Peindre(e);
        e.a.code = noyau::kInconnue;
        e.Au(kVeh);
        e.Attendre(300);
        CHECK(e.b.Ligne("O", id) && e.b.Ligne("O", "garage.avant") && !e.b.Ligne("O", e.Id("engine")));
        e.Regler(id, 1);
        e.Attendre(600);
        CHECK(e.a.portees[kVeh.lo][kPeinture] == 0xC5 && e.Dit("C'est fait."));
        e.Attendre(5000);
        CHECK(e.a.lecturesDesPeintures == 1);  // la table entiere n'est lue qu'une fois
        e.b.Dire("regler\tgarage.garder\t1");
        e.Attendre(1500);
        e.Au(kVeh2);
        e.Attendre(3000);
        CHECK(e.a.portees[kVeh2.lo][kPeinture] == 0xC5);
        e.Au(kVeh);
        e.Attendre(300);
        e.b.Dire("agir\tgarage.avant");
        e.Attendre(800);
        CHECK(e.a.portees[kVeh.lo][kPeinture] == 0xC1);
        // ses pieces arrivent plus tard : « comme avant » les connait aussi
        e.a.code = 0;
        e.Attendre(2600);
        e.Regler(e.Id("bumper_f"), 2);
        e.Regler(id, 2);
        e.Attendre(900);
        CHECK(e.Porte("bumper_f") == 0xF3 && e.a.portees[kVeh.lo][kPeinture] == 0xC2);
        e.b.Dire("agir\tgarage.avant");
        e.Attendre(1200);
        CHECK(e.Porte("bumper_f") == 0xF1 && e.a.portees[kVeh.lo][kPeinture] == 0xC1);
    }
    // pas de peinture montee, ou un noyau qui ne la connait pas : pas de ligne, le reste marche
    for (const bool lie : {true, false}) {
        Essai e;
        Peindre(e);
        e.a.portees[kVeh.lo][kPeinture] = 0;
        if (!lie) g_bound.erase(H("HNH_GARAGE_PAINTS"));
        e.b.fx.t.Refresh();
        e.Au(kVeh);
        e.Attendre(300);
        CHECK(!e.b.Ligne("O", id) && e.b.Ligne("O", e.Id("engine")));
        e.Regler(id, 1);
        CHECK(e.Dit("n'a pas cet emplacement") && e.a.gestes.empty());
    }
    // une version toute faite : la liste est relue, et « comme avant » rend aussi la couleur
    {
        Essai e;
        e.a.AvecVersions();
        Peindre(e);
        e.Au(kVeh);
        e.Attendre(300);
        e.Regler(id, 1);
        e.Attendre(600);
        e.Regler("garage.version", 1);
        e.Attendre(2500);
        CHECK(e.a.lecturesDesPeintures == 2 && e.b.Valeur(id) == "1" && e.a.portees[kVeh.lo][kPeinture] == 0xC5);
        e.b.Dire("agir\tgarage.avant");
        e.Attendre(4000);
        CHECK(e.a.portees[kVeh.lo][kPeinture] == 0xC1 && e.b.Ton() == "ok");
    }
    // beaucoup de peintures : cent au plus, une de chaque couleur d'abord
    {
        Essai e;
        std::vector<std::pair<std::uint32_t, std::uint32_t>> l;
        for (std::uint32_t k = 0; k < 300; ++k) l.push_back({0xC000 + k, 0xFF0000C8u});
        l.push_back({0xCF00, 0xFFC80000u});
        Peindre(e, l);
        e.Au(kVeh);
        e.Attendre(300);
        const std::vector<std::string> c = e.Choix(id);
        CHECK(c.size() == 101 && c.back() == "Bleu" && c[1] == "Rouge 1" && c[99] == "Rouge 99");  // celle d'origine, et cent choix
        e.Regler(id, 100);
        e.Attendre(600);
        CHECK(e.a.portees[kVeh.lo][kPeinture] == 0xCF00 && e.Dit("Couleur : Bleu. C'est fait."));
    }
    // celles que le jeu dit accepter restent, et prennent leur couleur ; celle qu'une version apporte se voit
    {
        Essai e;
        e.a.Accepte(kPeinture, {0xC3, 0xC9});
        Peindre(e);
        e.Au(kVeh);
        e.Attendre(300);
        CHECK((e.Choix(id) == std::vector<std::string>{"D'origine", "Noir", "Rouge 1", "Rouge 2", "N° 4", "N° 5"}));
        CHECK((*e.b.Ligne("O", Essai::Id(kInconnu2)))[11] == "Pièce spéciale 2");
    }
}

// Une voiture sans version connue au depart : « d'origine » redemande celle d'usine.
void SansVersionAuDepart() {
    Essai e;
    e.a.AvecVersions();
    e.a.version.clear();
    e.b.fx.t.Refresh();
    e.Au(kVeh);
    e.Attendre(300);
    e.b.Dire("agir\tgarage.avant");
    CHECK(e.Dit("elle l'est déjà"));
    e.Regler("garage.version", 1);
    e.Attendre(2000);
    CHECK(e.a.version[kVeh.lo] == M("VEHICLEPRESET_CADDY_UNIQUE_LOWRIDER_PRESET1"));
    e.b.Dire("agir\tgarage.avant");
    e.Attendre(4000);
    CHECK(e.a.posees.back() == 0 && e.b.Ton() == "ok" && e.Porte("bumper_f") == 0xF1);
}

// Les mots : chaque emplacement connu a ses deux noms, aucune empreinte en double.
void LesNoms() {
    std::set<std::uint32_t> cles;
    for (const auto& e : trainer::hnh::garage::kEmplacements) {
        CHECK(cles.insert(M(e.mot)).second && e.fr[0] && e.en[0]);
        CHECK(trainer::hnh::garage::Connu(M(e.mot)) == &e);
    }
    const auto& v = trainer::hnh::garage::kVersions;
    CHECK(std::is_sorted(std::begin(v), std::end(v), [](const auto& a, const auto& b) { return a.version < b.version; }) && std::size(v) > 200);
    CHECK(std::string(trainer::hnh::garage::NomDeLaVersion(M("VEHICLEPRESET_ELEGY_UNIQUE_SB45_INTCON3_PRESET1"))) == "Chameleon Elegy" && !trainer::hnh::garage::NomDeLaVersion(1));
    CHECK(M("livery") == 0x805D8F10u && M("suspension") == 0xE6DE018Fu && !trainer::hnh::garage::Connu(1));
}

void Tout() {
    LesTables();
    LesPeintures();
    LesTeintes();
    LesNoms();
    LaPage();
    Monter();
    LesBoutons();
    QuandCeNestPasPossible();
    Garder();
    GarderDUnePartieALAutre();
    LesVersions();
    SansVersionAuDepart();
    LaCouleur();
    LaCouleurSansPieces();
}

}  // namespace gar
