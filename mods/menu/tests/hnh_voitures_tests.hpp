// HNH : les voitures sans traqueur (samples/trainer/hnh_traqueur.hpp) et les pieces qu'une voiture accepte par sa fiche d'usine
// (src/games/gta6/hnh_pieces.h), sans le jeu. Inclus par trainer_tests.cpp apres hnh_garage_tests.hpp : il en prend la petite memoire, les
// tables et l'atelier imite.
#pragma once
#include "../src/games/gta6/hnh_pieces.h"

#include <cstdlib>

namespace voi {

namespace noyau = shvi::gta6::garage;
using gar::M;
using gar::Memoire;
using trainer::hnh::Traqueur;
using Suite32 = std::vector<std::uint32_t>;
constexpr std::uint32_t kIntegre = 0x3A402C7Eu, kAvance = 0xBCD8A25Fu;
bool AuJournal(const char* mot) { return std::any_of(g_log.begin(), g_log.end(), [mot](const std::string& s) { return s.find(mot) != std::string::npos; }); }

// ------------------------------------------------------------------ la fiche du vehicule, en petit
std::size_t Mots(Memoire& m, const Suite32& l) {
    const std::size_t o = m.Prendre(l.size() * 4 + 4);
    for (std::size_t k = 0; k < l.size(); ++k) m.Mettre(o + k * 4, l[k]);
    return o;
}
std::size_t Adresses(Memoire& m, const std::vector<std::size_t>& l) {
    const std::size_t o = m.Prendre(l.size() * 8 + 8);
    for (std::size_t k = 0; k < l.size(); ++k) m.Mettre<const std::uint8_t*>(o + k * 8, m.A(l[k]));
    return o;
}
void Liste(Memoire& m, std::size_t ou, std::size_t combien, std::size_t liste) {
    m.Mettre<std::uint32_t>(ou, static_cast<std::uint32_t>(combien));
    m.Mettre<const std::uint8_t*>(ou + 4, m.A(liste));
}
std::size_t Groupe(Memoire& m, std::uint32_t cle, const Suite32& places, const Suite32& pieces) {
    const std::size_t e = m.Prendre(0x30), d = m.Prendre(0x30), lp = Mots(m, places), l = Mots(m, pieces);
    Liste(m, d + 0x14, places.size(), lp);
    Liste(m, d + 0x24, pieces.size(), l);
    m.Mettre<const std::uint8_t*>(e + 0x10, m.A(d));
    m.Mettre<std::uint32_t>(e + 0x20, cle);
    return e;
}
std::size_t Famille(Memoire& m, const std::vector<std::size_t>& groupes) {
    const std::size_t e = m.Prendre(0x40), l = Adresses(m, groupes);
    Liste(m, e + 0x2C, groupes.size(), l);
    return e;
}
std::size_t FicheDUsine(Memoire& m, std::uint32_t cle, const Suite32& siennes, const std::vector<std::size_t>& groupes, const std::vector<std::size_t>& familles, bool valide = true) {
    const std::size_t e = m.Prendre(0x70), d = m.Prendre(0x40), ls = Mots(m, siennes), lg = Adresses(m, groupes), lf = Adresses(m, familles);
    Liste(m, d + 0x2C, siennes.size(), ls);
    Liste(m, e + 0x5C, groupes.size(), lg);
    Liste(m, e + 0x4C, familles.size(), lf);
    m.Mettre<const std::uint8_t*>(e + 0x10, m.A(d));
    m.Mettre<std::uint8_t>(e + 0x19, valide ? 1 : 0);
    m.Mettre<std::uint32_t>(e + 0x20, cle);
    return e;
}

std::uint8_t g_vehicule[0x100], g_composant[0x400];
void PorteLaFiche(std::uint32_t cle) { std::memcpy(g_composant + 0x2E0, &cle, 4); }
noyau::Calls Appels(Memoire& m, const std::uint8_t* const* pieces, const std::uint8_t* const* socle) {
    static const std::uint8_t mission = 0;
    const std::uint32_t numero = 0x40123;
    std::memcpy(g_vehicule + 0x9C, &numero, 4);
    noyau::Calls c;
    c.prendre = &gar::Prendre;
    c.rendre = &gar::Rendre;
    c.verrou = &m;
    c.pieces = pieces;
    c.acceptees = pieces;
    c.socle = socle;
    c.mission = &mission;
    c.entite = [](const std::uint64_t* r) -> const std::uint8_t* { return r[0] == 0x3333 && r[1] == 0x4444 ? g_vehicule : r[0] == 0x10 ? reinterpret_cast<const std::uint8_t*>(std::uintptr_t{0x10}) : nullptr; };
    c.composant = [](std::uint32_t n) -> const std::uint8_t* { return n == 0x40123 ? g_composant : nullptr; };
    return c;
}

constexpr std::uint32_t kMoteur = 0xAA, kFreins = 0xBB, kASoi = 0xCC, kAilleurs = 0xDD;  // deux que le menu connait ; un ou elle a une piece a elle ; un autre

void SaFiche() {
    for (const bool rangee : {true, false}) {
        Memoire m;
        std::vector<std::pair<std::uint32_t, std::size_t>> pieces;
        const auto piece = [&](std::uint32_t cle, std::uint32_t place) {
            const std::size_t d = m.Prendre(0x20);
            m.Mettre<std::uint32_t>(d + 0x0C, place);
            m.Mettre<std::uint32_t>(d + 0x10, cle + 1);
            m.Mettre<std::uint32_t>(d + 0x18, cle + 2);
            pieces.push_back({cle, d});
        };
        for (std::uint32_t k = 0x10; k <= 0x90; k += 0x10) piece(k * 0x1000000u, k == 0x20 || k == 0x60 ? kASoi : k == 0x70 || k == 0x80 ? kAilleurs : kMoteur);
        const std::uint8_t *tp = m.A(m.Table(pieces, rangee, 0x50000000u)), *socle = m.bloc.data();  // 50000000 : le jeu la dit invalide
        const std::size_t g1 = Groupe(m, 0xA1, {kMoteur}, {0x30000000u, 0x40000000u, 0x50000000u, 0x77777777u});  // 77777777 : une piece inconnue
        const std::size_t g2 = Groupe(m, 0xA2, {kASoi}, {0x60000000u}), g3 = Groupe(m, 0xA3, {kAilleurs}, {0x70000000u}), g4 = Groupe(m, 0xA4, {kAilleurs, kMoteur}, {0x80000000u, 0x90000000u, 0x10000000u});
        const std::size_t famille = Famille(m, {g4, g1});  // g1 y est aussi : ses pieces ne reviennent pas
        const std::size_t bonne = FicheDUsine(m, 0xF1, {0x10000000u, 0x20000000u}, {g1, g2, g3}, {famille}), autre = FicheDUsine(m, 0xF2, {0x10000000u}, {}, {}, false), une = FicheDUsine(m, 0xF4, {0x20000000u}, {g1, g2}, {});
        const std::uint8_t *tf = m.A(gar::TableDe(m, {bonne, autre, une})), *rien = nullptr, *perdue = reinterpret_cast<const std::uint8_t*>(std::uintptr_t{0x10});
        noyau::Calls c = Appels(m, &tp, &socle);
        const std::uint32_t connus[] = {kMoteur, kFreins, 0, kMoteur};
        PorteLaFiche(0xF1);
        noyau::Piece l[16] = {};
        gar::g_prises = 0;
        const auto lire = [&](const std::uint8_t* const* t, std::uint64_t lo, std::uint64_t hi, noyau::Piece* ou, std::int32_t max) { return noyau::Acceptees(c, t, lo, hi, connus, 4, ou, max); };
        CHECK(lire(&tf, 0x3333, 0x4444, l, 16) == 6 && gar::g_verrou == 0 && gar::g_prises == 1);
        // les siennes, ses groupes, puis ceux de sa famille ; kAilleurs ne se montre pas : ni connu, ni a elle
        const std::uint32_t attendues[][3] = {{0x10000000u, kMoteur, 0}, {0x20000000u, kASoi, 0}, {0x30000000u, kMoteur, 0xA1}, {0x40000000u, kMoteur, 0xA1}, {0x60000000u, kASoi, 0xA2}, {0x90000000u, kMoteur, 0xA4}};
        for (std::size_t k = 0; k < 6; ++k)
            CHECK(l[k].piece == attendues[k][0] && l[k].emplacement == attendues[k][1] && l[k].ligne == attendues[k][2] && l[k].sorte == l[k].piece + 1 && l[k].nom == l[k].piece + 2);
        noyau::Piece court[3] = {};
        CHECK(lire(&tf, 0x3333, 0x4444, court, 2) == 2 && court[1].piece == 0x20000000u && court[2].piece == 0);  // rien au dela de la place donnee
        PorteLaFiche(0xF4);
        CHECK(lire(&tf, 0x3333, 0x4444, l, 16) == 4 && l[0].piece == 0x20000000u && l[3].piece == 0x60000000u);
        CHECK(noyau::Acceptees(c, &tf, 0x3333, 0x4444, nullptr, 4, l, 16) == 2 && l[1].piece == 0x60000000u);  // le menu ne connait rien : seulement les endroits ou elle a une piece a elle
        PorteLaFiche(0xF1);
        // ce qui n'est pas un vehicule, une fiche absente ou invalide, des tables pas pretes, une adresse perdue
        CHECK(lire(&tf, 5, 6, l, 16) == 0 && lire(&tf, 0x10, 0, l, 16) == noyau::kPasPret && gar::g_verrou == 0);
        CHECK(lire(&tf, 0, 0, l, 16) == noyau::kAutreJeu && lire(nullptr, 0x3333, 0x4444, l, 16) == noyau::kAutreJeu && lire(&tf, 0x3333, 0x4444, nullptr, 16) == noyau::kAutreJeu && lire(&tf, 0x3333, 0x4444, l, 0) == noyau::kAutreJeu);
        CHECK(lire(&rien, 0x3333, 0x4444, l, 16) == noyau::kPasPret && lire(&perdue, 0x3333, 0x4444, l, 16) == noyau::kPasPret && gar::g_verrou == 0);
        for (const std::uint32_t cle : {0xF2u, 0xF3u, 0u}) {
            PorteLaFiche(cle);
            CHECK(lire(&tf, 0x3333, 0x4444, l, 16) == noyau::kInconnue);
        }
        c.composant = nullptr;
        CHECK(lire(&tf, 0x3333, 0x4444, l, 16) == noyau::kAutreJeu);
    }
}

// Deux cents par emplacement, et un nombre absurde n'emmene nulle part.
void SaFicheTropGrande() {
    Memoire m;
    std::vector<std::pair<std::uint32_t, std::size_t>> pieces;
    const std::size_t d = m.Prendre(0x20), d2 = m.Prendre(0x20);
    m.Mettre<std::uint32_t>(d + 0x0C, kMoteur);
    m.Mettre<std::uint32_t>(d2 + 0x0C, kFreins);
    Suite32 toutes;
    for (std::uint32_t k = 1; k <= 230; ++k) {
        pieces.push_back({k, d});
        toutes.push_back(k);
    }
    pieces.push_back({231, d2});
    toutes.push_back(231);
    const std::uint8_t *tp = m.A(m.Table(pieces, true)), *socle = m.bloc.data();
    const std::size_t grand = Groupe(m, 0xA1, {kMoteur, kFreins}, toutes);
    const std::size_t fiche = FicheDUsine(m, 0xF1, {1}, {grand}, {}), absurde = FicheDUsine(m, 0xF2, {1}, {grand}, {});
    m.Mettre<std::uint32_t>(absurde + 0x4C, 0xFFFFFFFFu);  // des familles sans nombre, et sans liste
    m.Mettre<const std::uint8_t*>(absurde + 0x50, nullptr);
    const std::uint8_t* tf = m.A(gar::TableDe(m, {fiche, absurde}));
    const noyau::Calls c = Appels(m, &tp, &socle);
    const std::uint32_t connus[] = {kMoteur, kFreins};
    for (const std::uint32_t cle : {0xF1u, 0xF2u}) {
        PorteLaFiche(cle);
        std::vector<noyau::Piece> l(512);
        CHECK(noyau::Acceptees(c, &tf, 0x3333, 0x4444, connus, 2, l.data(), 512) == 201 && l[199].piece == 200 && l[200].piece == 231 && l[200].emplacement == kFreins);  // l'emplacement plein ne cache pas l'autre
    }
}

// Un seul octet du jeu qui differe : rien n'est branche, et on sait ou.
void LesOctetsDeLaFiche() {
    const std::size_t taille = noyau::kFiches + std::size_t{0x100};
    auto* image = static_cast<std::uint8_t*>(std::calloc(taille, 1));
    CHECK(image);
    if (!image) return;
    const auto base = reinterpret_cast<std::uintptr_t>(image);
    for (const auto& s : noyau::kSitesFiches) std::memcpy(image + s.rva, s.bytes, s.n);
    Memoire m;
    const std::uint8_t* socle = m.bloc.data();
    noyau::Calls c = Appels(m, &socle, &socle);
    std::uint32_t la = 1;
    CHECK(noyau::Fiches(c, base, taille, &la) == reinterpret_cast<const std::uint8_t* const*>(image + noyau::kFiches) && la == 0);
    for (const auto& s : noyau::kSitesFiches)
        for (const std::size_t k : {std::size_t{0}, std::size_t{s.n} - 1}) {
            const std::uint8_t vrai = image[s.rva + k];
            image[s.rva + k] = static_cast<std::uint8_t>(vrai ^ 1u);
            CHECK(!noyau::Fiches(c, base, taille, &la) && la == s.rva);
            image[s.rva + k] = vrai;
        }
    CHECK(!noyau::Fiches(c, base, noyau::kFiches, &la) && la == 0 && !noyau::Fiches({}, base, taille, &la));
    c.composant = nullptr;  // les fonctions qui trouvent le vehicule ne sont pas celles attendues
    CHECK(!noyau::Fiches(c, base, taille, &la));
    std::free(image);
}

// ------------------------------------------------------------------ la page, comme dans sa partie : la table des categories dit -3
struct ParSaFiche : gar::Essai {
    std::int32_t code = 1;  // 1 : sa liste ; sinon ce que le noyau repond
    int lues = 0;
    Suite32 connus;
    void Met(std::uint32_t place, std::uint32_t groupe, const Suite32& pieces) { for (const std::uint32_t p : pieces) a.liste.push_back({place, p, 0x5, 0x6, groupe}); }
    ParSaFiche() {
        a.code = noyau::kInconnue;
        a.liste.clear();
        Met(M("engine"), 0, {0xE1});
        Met(M("engine"), 0xA1, {0xE2, 0xE3, 0xE4});
        Met(M("engine"), 0xA2, {0xC1, 0xC2, 0xC3, 0xC4});
        Met(M("brakes"), 0xA3, {0xB1, 0xB2, 0xB3});
        Met(M("boost"), 0xA4, {0xD1});
        Met(M("transmission"), 0xA5, {0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19});  // neuf : un choix, pas des niveaux
        Met(M("suspension"), 0xA6, {0x21, 0x22, 0x23});
        Met(M("rims"), 0xA7, {0x71, 0x72, 0x73});
        Met(M("tracker"), 0xA8, {kIntegre, kAvance});
        Met(M("livery"), 0, {0x61, 0x62});
        Met(M("livery"), 0xA9, {0x63, 0x64});
        Met(trainer::hnh::garage::kNumeroDePlaque, 0, {0x31, 0x32});
        Met(gar::kInconnu, 0, {0x81, 0x82});
        a.portees[kVeh.lo] = {{M("engine"), 0xE1}, {M("brakes"), 0xB3}, {M("suspension"), 0x21}, {M("rims"), 0x71}, {M("tracker"), kIntegre}, {M("livery"), 0x61},
                              {trainer::hnh::garage::kNumeroDePlaque, 0x31}, {gar::kInconnu, 0x81}};
        g_bound.insert(H("HNH_GARAGE_FITS"));
        g_faux[H("HNH_GARAGE_FITS")] = [this](const std::vector<std::uint64_t>& x) -> std::uint64_t {
            ++lues;
            CHECK(x.size() == 6 && x[0] == kVeh.lo && x[1] == kVeh.hi);
            const auto* mots = reinterpret_cast<const std::uint32_t*>(static_cast<std::uintptr_t>(x[2]));
            connus.assign(mots, mots + x[3]);
            if (code <= 0) return static_cast<std::uint32_t>(code);
            for (std::size_t k = 0; k < a.liste.size() && k < x[5]; ++k) std::memcpy(reinterpret_cast<std::uint8_t*>(static_cast<std::uintptr_t>(x[4])) + k * sizeof(noyau::Piece), &a.liste[k], sizeof(noyau::Piece));
            return a.liste.size();
        };
        b.fx.t.Refresh();
    }
    std::string NomDe(const std::string& id) const { const auto* l = b.Ligne("O", id); return l ? (*l)[11] : ""; }
};

void LaPageParLaFiche() {
    using T = std::vector<std::string>;
    ParSaFiche e;
    e.a.AvecPeintures(M("livery"), {{0x65, 0xFF0000C8u}, {0x66, 0xFF000000u}});
    e.b.fx.t.Refresh();
    e.Au(kVeh);
    e.Attendre(300);
    CHECK(e.lues == 1 && Count("HNH_GARAGE_PARTS") == 0 && AuJournal("(sa fiche) : ") && AuJournal("0BADF00D (inconnu)"));
    CHECK(e.connus.size() == std::size(trainer::hnh::garage::kEmplacements) && std::find(e.connus.begin(), e.connus.end(), M("tracker")) != e.connus.end());
    CHECK((e.Choix(e.Id("engine")) == T{"D'origine", "Niveau 1", "Niveau 2", "Niveau 3", "N° 4", "N° 5", "N° 6", "N° 7"}));  // sa serie d'abord : la plus proche d'elle
    CHECK(e.Choix(e.Id("transmission")).size() == 10 && e.Choix(e.Id("transmission"))[1] == "N° 1" && (e.Choix(e.Id("suspension")) == T{"D'origine", "N° 1", "N° 2"}));
    CHECK((e.Choix(e.Id("brakes")) == T{"D'origine", "Niveau 1", "Niveau 2"}));
    CHECK(e.NomDe(e.Id("tracker")) == "Traqueur" && (e.Choix(e.Id("tracker")) == T{"D'origine", "N° 1", "Sans"}));
    CHECK(e.NomDe(gar::Essai::Id(trainer::hnh::garage::kNumeroDePlaque)) == "Numéro de plaque" && e.NomDe(gar::Essai::Id(gar::kInconnu)) == "Pièce spéciale 1");
    CHECK(e.NomDe(e.Id("livery")) == "Couleur" && (e.Choix(e.Id("livery")) == T{"D'origine", "Noir", "Rouge", "N° 3"}));  // celles de sa fiche ne chassent pas les couleurs
    CHECK(e.a.gestes.empty());

    // tout au maximum : la derniere de chaque serie. Les freins y sont deja : ils ne redescendent pas ; ce qui n'est pas une serie ne bouge pas
    e.b.Dire("agir\tgarage.max");
    CHECK(e.Dit("Tout au maximum : 2 pièces demandées"));
    e.Attendre(1500);
    CHECK(e.Porte("engine") == 0xE4 && e.Porte("boost") == 0xD1 && e.Porte("brakes") == 0xB3 && e.Porte("suspension") == 0x21 && e.Porte("transmission") == 0 && e.Dit("2 pièces, c'est fait."));
    e.b.Dire("agir\tgarage.max");
    CHECK(e.Dit("elle l'est déjà"));
    // le traqueur s'enleve aussi a la main, et « comme avant » remet tout
    e.Regler(e.Id("tracker"), 2);
    e.Attendre(600);
    CHECK(e.Porte("tracker") == 0 && e.Dit("Traqueur : Sans. C'est fait."));
    e.b.Dire("agir\tgarage.avant");
    e.Attendre(1500);
    CHECK(e.Porte("engine") == 0xE1 && e.Porte("boost") == 0 && e.Porte("tracker") == kIntegre && e.lues == 1);
}

// Sa fiche n'est pas la, ou pas encore : la table d'avant repond comme avant, et la page se remplit d'elle-meme des que la fiche vient.
void SansSaFiche() {
    ParSaFiche e;
    e.code = noyau::kInconnue;
    e.a.code = 0;
    e.Au(kVeh);
    e.Attendre(300);
    CHECK(e.lues == 1 && Count("HNH_GARAGE_PARTS") >= 1 && e.b.Ligne("O", e.Id("engine")));
    ParSaFiche f;
    f.code = noyau::kPasPret;
    f.Au(kVeh);
    f.Attendre(300);
    CHECK(f.b.Valeur("garage.voiture") == "rien à changer" && (*f.b.Ligne("O", "garage.voiture"))[12].find("n'a pas fini de charger") != std::string::npos);
    f.code = 1;
    f.Attendre(2300);
    CHECK(f.lues >= 2 && f.b.Ligne("O", f.Id("engine")) && f.b.Ligne("O", "garage.max"));
}

// ------------------------------------------------------------------ le traqueur
struct Suivi {
    gar::Essai e;  // les fonctions du jeu imitees, avec leurs trois images de retard
    Traqueur t;
    std::vector<std::string> dits, notes;
    std::set<std::uint64_t> morts;
    std::uint32_t now = 100000;
    bool occupe = false, mission = false;
    Suivi() {
        e.a.Accepte(M("tracker"), {kIntegre, kAvance});
        t.dire = [this](const std::string& s) { dits.push_back(s); };
        t.noter = [this](const std::string& s) { notes.push_back(s); };
        t.existe = [](const char* n) { return Exists(H(n)) != 0; };
        t.occupe = [this] { return occupe; };
        t.mission = [this] { return mission; };
        t.vivante = [this](const trainer::Ref& r) { return !morts.count(r.lo); };
    }
    std::uint32_t& Porte(const shvi_entity_ref& v = kVeh) { return e.a.portees[v.lo][M("tracker")]; }
    std::size_t Gestes() const { return e.a.gestes.size(); }
    void Attendre(std::uint32_t ms, const shvi_entity_ref& veh = {}, bool permis = true) {
        for (std::uint32_t k = 0; k < ms; k += 20) {
            e.a.Passe();
            now += 20;
            t.Suite(veh, veh.lo != 0, now, permis);
        }
    }
    bool Note(const char* mot) const { return std::any_of(notes.begin(), notes.end(), [mot](const std::string& s) { return s.find(mot) != std::string::npos; }); }
};
const char* const kEnleve = "Cette voiture avait un traqueur : il est enlevé.";

void IlEstEnleve() {
    Suivi s;
    CHECK(M("tracker") == Traqueur::kEmplacement && s.t.Pret() && s.t.Actif() && !s.t.Partout());
    s.Porte() = kAvance;
    s.Attendre(3000, kVeh);
    CHECK(s.Porte() == kAvance && s.Gestes() == 0 && s.t.Suivies() == 0);  // une voiture que le menu n'a pas fait apparaitre
    s.t.Suivre(kVeh, false);
    s.t.Suivre(kVeh, false);
    CHECK(s.t.Suivies() == 1);
    s.Attendre(700);
    CHECK(s.Porte() == 0 && (s.e.a.gestes == std::vector<std::pair<std::uint32_t, bool>>{{kAvance, false}}) && s.dits.empty());  // pas par-dessus « il est la »
    s.Attendre(1500);
    CHECK(s.dits == std::vector<std::string>{kEnleve});
    s.Attendre(30000);
    CHECK(s.Gestes() == 1 && s.dits.size() == 1 && s.t.Suivies() == 1);  // une fois, dite une fois
    // le jeu en remet un bien plus tard : il repart, sans redire la phrase
    s.Porte() = kIntegre;
    s.Attendre(6000);
    CHECK(s.Porte() == 0 && s.Gestes() == 2 && s.dits.size() == 1 && s.Note("3A402C7E enleve"));

    // il arrive un peu apres la voiture
    Suivi r;
    r.Attendre(20);  // le menu passe a chaque image : son heure est toujours juste quand une voiture arrive
    r.t.Suivre(kVeh, false);
    r.Attendre(4000);
    CHECK(r.Gestes() == 0 && r.dits.empty());
    r.Porte() = kIntegre;
    r.Attendre(700);
    CHECK(r.Porte() == 0 && r.Gestes() == 1);
}

void IlEstRemis() {
    Suivi s;
    s.Porte() = kAvance;
    s.t.Suivre(kVeh, false);
    s.t.Suivre(gar::kVeh2, false);  // celle-ci n'en avait pas : rien a lui remettre
    s.Attendre(3000);
    CHECK(s.Porte() == 0 && s.Gestes() == 1);
    s.t.Regler(false, false);
    CHECK(!s.t.Actif() && s.dits.back() == "Traqueurs remis : 1." && s.Gestes() == 2 && (s.e.a.gestes.back() == std::pair<std::uint32_t, bool>{kAvance, true}));
    s.Attendre(12000);
    CHECK(s.Porte() == kAvance && s.Porte(gar::kVeh2) == 0 && s.Gestes() == 2);  // decochee : plus rien ne part
    s.t.Regler(true, false);
    s.Attendre(700);
    CHECK(s.Porte() == 0 && s.Gestes() == 3);  // recochee : tout de suite, la meme voiture
}

void LeJeuNeVeutPas() {
    Suivi s;
    s.e.a.refusees.insert(kAvance);
    s.Porte() = kAvance;
    s.t.Suivre(kVeh, false);
    s.Attendre(30000);
    CHECK(s.Gestes() == 1 && s.dits == std::vector<std::string>{"Le jeu a refusé d'enlever le traqueur de cette voiture."} && s.Note("n'a pas enleve BCD8A25F"));  // dit une fois, sans insister
    // il le remet sans cesse : huit fois, pas plus
    Suivi r;
    r.t.Suivre(kVeh, false);
    for (int k = 0; k < 20; ++k) {
        r.Porte() = kIntegre;
        r.Attendre(6000);
    }
    CHECK(r.Gestes() == static_cast<std::size_t>(Traqueur::kFois) && r.Porte() == kIntegre && r.Note("revient toujours"));
    // une de ses fonctions n'est pas dans ce jeu : rien ne part
    for (const char* n : {trainer::hnh::garage::kLireLaPiece, trainer::hnh::garage::kEnlever, trainer::hnh::garage::kMonter}) {
        Suivi q;
        q.Porte() = kIntegre;
        g_bound.erase(H(n));
        q.t.Suivre(kVeh, false);
        const int lectures = Count(trainer::hnh::garage::kLireLaPiece);
        q.Attendre(3000);
        CHECK(!q.t.Pret() && q.Gestes() == 0 && Count(trainer::hnh::garage::kLireLaPiece) == lectures && q.Porte() == kIntegre);
    }
}

void PasNImporteQuand() {
    Suivi s;
    s.Porte() = kAvance;
    s.t.Suivre(kVeh, false);
    s.occupe = true;  // un chargement, une scene
    s.Attendre(3000);
    CHECK(s.Gestes() == 0);
    s.occupe = false;
    s.Attendre(3000, {}, false);  // les lignes a l'essai sont cachees
    CHECK(s.Gestes() == 0);
    s.Attendre(700);
    CHECK(s.Gestes() == 1 && s.Porte() == 0);
    // elle n'est plus la, ou son numero sert a une autre
    s.morts.insert(kVeh.lo);
    s.Porte() = kAvance;
    s.Attendre(6000);
    CHECK(s.Gestes() == 1 && s.t.Suivies() == 0);
    s.morts.clear();
    s.t.Suivre(kVeh, false);
    s.e.a.modeles[kVeh.lo] = gar::kAutreModele;
    s.Attendre(6000);
    CHECK(s.Gestes() == 1 && s.t.Suivies() == 0);
    s.t.Suivre({}, false);
    CHECK(s.t.Suivies() == 0);
    for (std::uint64_t k = 0; k < 40; ++k) s.t.Suivre({0x9000 + k, 1}, false);
    CHECK(s.t.Suivies() == Traqueur::kVoitures);
}

void DansLaRue() {
    Suivi s;
    s.Porte() = kIntegre;
    s.Porte(gar::kVeh2) = kAvance;
    s.Attendre(3000, kVeh);
    CHECK(s.Gestes() == 0);  // la deuxieme case n'est pas cochee
    s.t.Regler(true, true);
    s.mission = true;
    s.Attendre(6000, kVeh);
    CHECK(s.Gestes() == 0 && s.t.Suivies() == 0);
    s.t.Suivre(gar::kVeh2, false);
    s.Attendre(700, kVeh);
    CHECK(s.Gestes() == 1 && s.Porte(gar::kVeh2) == 0 && s.Porte() == kIntegre);  // la mission n'empeche que pour celles de la rue
    s.mission = false;
    s.Attendre(1300, kVeh);
    CHECK(s.Gestes() == 2 && s.Porte() == 0 && s.Note("sur une voiture prise") && s.Note("sur une voiture apparue"));
    // une mission commence : il n'y touche plus
    s.mission = true;
    s.Porte() = kIntegre;
    s.Attendre(20000, kVeh);
    CHECK(s.Gestes() == 2 && s.Porte() == kIntegre);
    s.mission = false;
    s.Attendre(6000, kVeh);
    CHECK(s.Gestes() == 3 && s.Porte() == 0);
    // la deuxieme case decochee : celle de la rue retrouve le sien, pas celle du menu
    s.t.Regler(true, false);
    s.Attendre(200, kVeh);
    CHECK(s.Porte() == kIntegre && s.Porte(gar::kVeh2) == 0 && s.dits.back() == "Traqueurs remis : 1.");
}

void SonFichier() {
    fen::Dossier d;
    const std::string chemin = d.Nom() + "hnh_traqueur.txt";
    Suivi s;
    s.t.Fichier(chemin);
    CHECK(s.t.Actif() && !s.t.Partout() && d.Texte("hnh_traqueur.txt").empty());
    s.t.Regler(true, true);
    CHECK(d.Texte("hnh_traqueur.txt") == "1 1\n");
    s.t.Regler(false, false);
    CHECK(d.Texte("hnh_traqueur.txt") == "0 0\n" && s.dits.empty());
    for (const auto& [texte, actif, partout] : std::initializer_list<std::tuple<const char*, bool, bool>>{{"0 0\n", false, false}, {"1 1\n", true, true}, {"0 1\n", false, false}, {"rien\n", true, false}, {"1", true, false}, {"", true, false}}) {
        d.Ecrire("hnh_traqueur.txt", texte);
        Suivi r;
        r.t.Fichier(chemin);
        CHECK(r.t.Actif() == actif && r.t.Partout() == partout);
    }
}

// Les deux cases de la fenetre, dans les deux langues.
void LesCases() {
    for (const bool anglais : {false, true}) {
        gar::Essai e(anglais);
        e.a.Accepte(M("tracker"), {kIntegre, kAvance});
        const auto valent = [&](const char* une, const char* deux) { return e.b.Valeur("spawn.notracker") == une && e.b.Valeur("spawn.notrackertaken") == deux; };
        const auto choisir = [&](const char* id, const char* v) { e.b.Dire(std::string("regler\t") + id + "\t" + v); };
        CHECK(valent("1", "0") && (*e.b.Ligne("O", "spawn.notracker"))[11] == (anglais ? "Cars without a tracker" : "Voitures sans traqueur"));
        choisir("spawn.notrackertaken", "1");
        CHECK(valent("1", "1") && e.b.Ton() == "ok" && e.b.dossier.Texte("hnh_traqueur.txt") == "1 1\n");
        e.b.Dire("agir\tmenu.alloff");
        CHECK(valent("1", "1"));  // un reglage, pas une triche allumee
        choisir("spawn.notracker", "0");
        CHECK(valent("0", "0") && e.Dit(anglais ? "Cars without a tracker: off." : "Voitures sans traqueur : désactivé.") && e.b.dossier.Texte("hnh_traqueur.txt") == "0 0\n");
        choisir("spawn.notrackertaken", "1");
        CHECK(valent("1", "1"));  // « aussi » : elle allume la premiere
        e.b.dossier.Ecrire("hnh_traqueur.txt", "0 0\n");  // une autre partie
        e.b.f.Dossier(e.b.dossier.Nom());
        e.b.Dire("ouvre");
        CHECK(valent("0", "0"));

        // une voiture de la rue : rien pendant une mission, puis il part
        e.a.portees[kVeh.lo][M("tracker")] = kIntegre;
        e.Au(kVeh);
        e.Attendre(2500);
        CHECK(e.Porte("tracker") == kIntegre);
        e.a.mission = 1;
        e.Attendre(1200);
        choisir("spawn.notrackertaken", "1");
        e.Attendre(3000);
        CHECK(e.Porte("tracker") == kIntegre && e.a.gestes.empty());
        e.a.mission = 0;
        e.Attendre(4000);
        CHECK(e.Porte("tracker") == 0 && e.Dit(anglais ? "This car had a tracker: it is gone." : kEnleve));
        choisir("spawn.notracker", "0");
        CHECK(e.Dit(anglais ? "Trackers put back: 1." : "Traqueurs remis : 1."));
        e.Attendre(200);
        CHECK(e.Porte("tracker") == kIntegre);
    }
}

// Toute la chaine : « Faire apparaitre », la voiture arrive, son traqueur part ; une pareille qui passe garde le sien.
void QuandElleApparait() {
    const char* const garde = std::getenv("SHVI_EXPERIMENTAL_VEHICLE");
    const std::string avant = garde ? garde : "";
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", "1");  // comme dans une vraie partie (jouer-mods.ps1)
    static std::vector<std::vector<std::uint64_t>> demandes;
    static std::uint64_t tache[32];
    static std::map<std::uint64_t, std::uint64_t> ou;
    enum { kCochee, kParSaTache, kDecochee };
    for (const int cas : {kCochee, kParSaTache, kDecochee}) {
        gar::Essai e;
        e.a.Accepte(M("tracker"), {kIntegre, kAvance});
        demandes.clear();
        ou.clear();
        std::memset(tache, 0, sizeof(tache));
        e.b.fx.api.script_object_pin = [](std::uint64_t, std::uint64_t*) { return SHVI_OK; };
        e.b.fx.api.script_object_unpin = [](std::uint64_t) { return SHVI_OK; };
        e.b.fx.t.SetScriptCall([] { return true; }, [](std::uint32_t, std::uint32_t, const std::uint64_t* a, std::uint32_t n, std::uint64_t* r, std::uint32_t) {
            demandes.emplace_back(a, a + n);
            *r = reinterpret_cast<std::uint64_t>(&tache[8]);
            return SHVI_OK;
        });
        e.b.fx.t.SetPin([](std::uint64_t t, std::uint64_t* p) { *p = t; return SHVI_OK; }, [](std::uint64_t) { return SHVI_OK; });
        e.b.fx.t.Refresh();
        e.b.fx.t.SetModelList({"0x51"});
        g_results[H("GET_ENTITY_COORDS")] = {0, F(30.0f)};
        g_faux[H("GET_ENTITY_COORDS")] = [](const std::vector<std::uint64_t>& a) { const auto it = ou.find(a[0]); return it == ou.end() ? PackXY(10.0f, 20.0f) : it->second; };
        g_results[H("GET_ENTITY_FORWARD_VECTOR")] = {PackXY(1.0f, 0.0f), F(0.0f)};
        e.b.O("spawn.distance").f = 6.0f;
        if (cas == kDecochee) e.b.Dire("regler\tspawn.notracker\t0");
        e.b.O("spawn.model").i = 0;
        e.b.Dire("agir\tspawn.vehicle");
        CHECK(demandes.size() == 1);
        if (demandes.size() != 1) break;
        const shvi_entity_ref sienne{0xA00, 1}, pareille{0xB00, 1};
        ou[sienne.lo] = demandes[0][4];
        ou[pareille.lo] = PackXY(110.0f, 20.0f);
        for (const auto& v : {sienne, pareille}) {
            e.a.modeles[v.lo] = 0x51;
            e.a.portees[v.lo][M("tracker")] = kAvance;
            if (cas != kParSaTache) g_vehicles.push_back(v);
        }
        if (cas == kParSaTache) {  // la tache du jeu dit laquelle, avant que la liste du monde ne la montre
            tache[13] = sienne.lo;
            tache[14] = sienne.hi;
        }
        e.Attendre(5000);
        CHECK(e.a.portees[sienne.lo][M("tracker")] == (cas == kDecochee ? kAvance : 0u) && e.a.portees[pareille.lo][M("tracker")] == kAvance);
        CHECK(cas == kDecochee ? e.a.gestes.empty() : e.Dit(kEnleve));
    }
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", avant.c_str());
}

void Tout() {
    SaFiche();
    SaFicheTropGrande();
    LesOctetsDeLaFiche();
    LaPageParLaFiche();
    SansSaFiche();
    IlEstEnleve();
    IlEstRemis();
    LeJeuNeVeutPas();
    PasNImporteQuand();
    DansLaRue();
    SonFichier();
    LesCases();
    QuandElleApparait();
}

}  // namespace voi
