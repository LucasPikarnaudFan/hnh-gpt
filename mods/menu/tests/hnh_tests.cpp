// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : le don d'objet et l'entree du moteur, hors du jeu. Une image de jeu en petit porte les octets attendus ; les
// fonctions du jeu sont remplacees par des fausses qui notent ce qu'on leur donne.
#include "core/hnh_host.h"
#include "core/invoker.h"
#include "games/gta6/hnh_buckme.h"
#include "games/gta6/hnh_items.h"
#include "games/gta6/hnh_objets.h"
#include "games/gta6/hnh_portefeuille.h"
#include "games/gta6/hnh_sac.h"
#include "games/gta6/hnh_tenue.h"
#include "games/gta6/hnh_verrou.h"
#include "shvi/shvi.h"

#include <windows.h>

#include <intrin.h>

#include <algorithm>
#include <cstdio>
#include <cstring>
#include <map>
#include <string>
#include <thread>
#include <vector>

namespace items = shvi::gta6::items;

namespace {

int g_fail = 0, g_checks = 0;
#define CHECK(x) do { ++g_checks; if (!(x)) { ++g_fail; std::printf("FAIL %s:%d  %s\n", __FILE__, __LINE__, #x); } } while (0)

std::string g_ordre;
bool g_accepte = true, g_faute = false;
std::uint32_t g_envoye = 42;
std::uint32_t g_rien = 7;
int g_verrou = 0;
std::uint8_t g_objet[0x30], g_demande[0x90];
std::uint64_t g_ped[2], g_ped2[2];
std::uint32_t g_inventaire = 0;

bool Prepare(const items::PedRef* ped, const items::Item* item, items::Request* out) {
    g_ordre += 'p';
    std::memcpy(g_ped, ped, 16);
    std::memcpy(g_objet, item, sizeof(g_objet));
    std::memcpy(g_demande, out->bytes, sizeof(g_demande));
    CHECK((reinterpret_cast<std::uintptr_t>(ped) & 15) == 0 && (reinterpret_cast<std::uintptr_t>(item) & 31) == 0 &&
          (reinterpret_cast<std::uintptr_t>(out) & 31) == 0);
    if (g_faute) *reinterpret_cast<volatile int*>(8) = 1;
    out->bytes[0x64] = 0x55;  // la demande rendue est celle qu'on envoie
    return g_accepte;
}
void Send(std::uint32_t* result, const items::PedRef* ped, std::uint32_t* inventory, items::Request* request) {
    g_ordre += 'e';
    std::memcpy(g_ped2, ped, 16);
    g_inventaire = *inventory;
    CHECK(request->bytes[0x64] == 0x55);
    CHECK(*result == g_rien);
    *result = g_envoye;
}
void Lock(void* v) { CHECK(v == &g_verrou); ++g_verrou; g_ordre += '('; }
void Unlock(void* v) { CHECK(v == &g_verrou); --g_verrou; g_ordre += ')'; }

items::Calls Faux() {
    items::Calls c;
    c.prepare = Prepare;
    c.send = Send;
    c.lock = Lock;
    c.unlock = Unlock;
    c.mutex = &g_verrou;
    c.none = &g_rien;
    return c;
}

std::int32_t Donner(items::Item item, std::uint64_t lo = 0x1111, std::uint64_t hi = 0x2222) {
    g_ordre.clear();
    items::PedRef ped;
    ped.lo = lo;
    ped.hi = hi;
    return items::Give(Faux(), ped, item);
}
bool DonnerFaute(const items::Item& item) {
    g_ordre.clear();
    items::PedRef ped;
    ped.lo = 1;
    const items::Calls c = Faux();
    __try {
        items::Give(c, ped, item);
        return false;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return true;
    }
}

std::uint32_t Mot(const std::uint8_t* p, int ou) {
    std::uint32_t v;
    std::memcpy(&v, p + ou, 4);
    return v;
}

void TestDemande() {
    items::Item argent;
    argent.item = 0x7C407083;
    argent.mode = items::kDirect;
    argent.amount = 10000;
    CHECK(Donner(argent) == items::kSent && g_ordre == "(pe)" && g_verrou == 0);
    CHECK(g_ped[0] == 0x1111 && g_ped[1] == 0x2222 && g_ped2[0] == 0x1111 && g_ped2[1] == 0x2222 && g_inventaire == 0xFFFFFFFFu);
    // le bloc de 48 octets : objet, lot, sorte, quantite, poche, raison, genre
    const std::uint32_t attendu[12] = {0, 0, 0, 0, 0x7C407083, 0, 1, 10000, 0, 0xE4DF46D5, 1, 0};
    for (int k = 0; k < 12; ++k) CHECK(Mot(g_objet, 4 * k) == attendu[k]);
    // la demande : tout a zero, sauf un mot a +0x78
    for (int k = 0; k < 0x24; ++k) CHECK(Mot(g_demande, 4 * k) == (k == 0x1E ? 0xA1212100u : 0u));

    g_envoye = g_rien;
    CHECK(Donner(argent) == items::kNotSent && g_ordre == "(pe)");
    g_envoye = 42;
    g_accepte = false;
    CHECK(Donner(argent) == items::kRefused && g_ordre == "(p)" && g_verrou == 0);
    g_accepte = true;
    CHECK(Donner(argent, 0, 0) == items::kRefused && g_ordre.empty());  // pas de personnage
    CHECK(Donner(items::Item{}) == items::kRefused && g_ordre.empty());  // pas d'objet
    CHECK(items::Give(items::Calls{}, items::PedRef{}, argent) == items::kUnavailable);
    // une faute dans le jeu remonte a l'appelant, verrou rendu
    g_faute = true;
    CHECK(DonnerFaute(argent) && g_ordre == "(p)" && g_verrou == 0);
    g_faute = false;
}

void TestReconnaitreLeJeu() {
    // L'image entiere : de la memoire reservee, dont seules les pages utiles existent.
    const std::size_t taille = 0xAB40000;
    auto* image = static_cast<std::uint8_t*>(VirtualAlloc(nullptr, taille, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE));
    CHECK(image != nullptr);
    if (!image) return;
    for (const auto& s : items::kSites) std::memcpy(image + s.rva, s.bytes, s.n);
    const auto base = reinterpret_cast<std::uintptr_t>(image);
    std::uint32_t ou = 1;
    items::Calls c = items::Find(items::kBuild, base, taille, &ou);
    CHECK(c && ou == 0);
    CHECK(reinterpret_cast<std::uintptr_t>(c.prepare) == base + 0x192DA80 && reinterpret_cast<std::uintptr_t>(c.send) == base + 0x192D2A0);
    CHECK(reinterpret_cast<std::uintptr_t>(c.lock) == base + 0x4B40 && reinterpret_cast<std::uintptr_t>(c.unlock) == base + 0x4D9DAB0);
    CHECK(reinterpret_cast<std::uintptr_t>(c.mutex) == base + 0xAAD44E0 && reinterpret_cast<std::uintptr_t>(c.none) == base + 0xAB3CD80);
    CHECK(!items::Find(items::kBuild + 1, base, taille));
    CHECK(!items::Find(items::kBuild, 0, taille));
    CHECK(!items::Find(items::kBuild, base, 0x4D9DAB0 + 4));
    for (const auto& s : items::kSites)
        for (int k = 0; k < s.n; ++k) {
            image[s.rva + k] ^= 0x40;
            ou = 0;
            CHECK(!items::Find(items::kBuild, base, taille, &ou) && ou == s.rva);
            image[s.rva + k] ^= 0x40;
        }
    CHECK(items::Find(items::kBuild, base, taille));
    // les adresses du verrou et du numero « pas envoye », telles que les deux fonctions les calculent
    std::int32_t d;
    std::memcpy(&d, items::kSites[0].bytes + 18, 4);
    CHECK(items::kHandler + 22 + d == items::kMutex);
    std::memcpy(&d, items::kSites[1].bytes + 17, 4);
    CHECK(items::kTaskMaker + 21 + d == items::kNone);
    VirtualFree(image, 0, MEM_RELEASE);
}

// ------------------------------------------------------------------ le corps et la tenue (hnh_tenue.h)
namespace tenue = shvi::gta6::tenue;
template <class T> void Ecrire(std::uint8_t* p, std::size_t ou, T v) { std::memcpy(p + ou, &v, sizeof(T)); }

// Une petite base d'elements, rangee comme celle du jeu.
struct Base {
    alignas(16) std::uint8_t table[0x60] = {}, groupes[2 * 0xD0] = {}, elements[8 * 0x58] = {}, etats[8][3 * 0xB8] = {}, etiquettes[8][2 * 24] = {};
    std::uint32_t valeurs[8][2][2] = {};
    int n = 0;
    Base() {
        std::memset(groupes, 0x80, sizeof(groupes));
        Ecrire(table, 0x10, &elements[0]);
        Ecrire(table, 0x18, std::uint32_t{2});
        Ecrire(table, 0x20, &groupes[0]);
        table[0x28] = 1;
    }
    void Ajouter(int groupe, int place, std::uint32_t h, std::uint32_t parent, std::uint32_t categorie, int combienEtats, std::uint32_t v0, std::uint32_t v1) {
        std::uint8_t* g = groupes + groupe * 0xD0;
        g[place] = static_cast<std::uint8_t>(h & 0x7F);
        Ecrire(g, 0x10 + static_cast<std::size_t>(place) * 12, h);
        Ecrire(g, 0x14 + static_cast<std::size_t>(place) * 12, static_cast<std::uint32_t>(n));
        std::uint8_t* e = elements + n * 0x58;
        Ecrire(e, 0, h);
        Ecrire(e, 4, parent);
        Ecrire(e, 0xC, static_cast<std::uint32_t>(combienEtats));
        Ecrire(e, 0x10, &etats[n][0]);
        for (int k = 0; k < combienEtats; ++k) Ecrire(etats[n], static_cast<std::size_t>(k) * 0xB8, 0x70u + static_cast<std::uint32_t>(k));
        Ecrire(e, 0x18, categorie);
        for (int k = 0; k < 2; ++k) {
            Ecrire(etiquettes[n], static_cast<std::size_t>(k) * 24, 0xE0u + static_cast<std::uint32_t>(k));
            Ecrire(etiquettes[n], static_cast<std::size_t>(k) * 24 + 0xC, k ? 2u : 1u);
            Ecrire(etiquettes[n], static_cast<std::size_t>(k) * 24 + 0x10, &valeurs[n][k][0]);
        }
        valeurs[n][0][0] = v0;
        valeurs[n][1][0] = v1;
        valeurs[n][1][1] = 0x99;
        Ecrire(e, 0x30, &etiquettes[n][0]);
        Ecrire(e, 0x38, std::uint16_t{2});
        ++n;
    }
};
Base* g_base = nullptr;
const std::uint8_t* g_table = nullptr;
std::uint8_t g_composant[0x400], g_personne[0x100], g_laCase[0x80];
std::string g_suite;
bool g_non = false;
tenue::Calls FauxTenue() {
    tenue::Calls c;
    c.prendre = [](void*) { g_suite += "("; };
    c.rendre = [](void*) { g_suite += ")"; };
    c.verrou = &g_suite;
    c.laCase = [](std::uint32_t d) -> std::uint8_t* { return d == 0x20001 ? g_laCase : nullptr; };
    c.charger = [](std::uint32_t d, std::uint8_t s, const tenue::Rappel* a, const tenue::Rappel* b) {
        CHECK(d == 0x20001 && s == 6 && !a->mots[0] && !a->mots[1] && !b->mots[1] && a != b);
        g_suite += "c";
        return !g_non;
    };
    c.prete = [](const std::uint32_t* id) { g_suite += "?"; return id[0] == 0xAAAA && id[1] == 0xBBBB && id[2] == 0xCCCC; };
    c.poser = [](void* p, std::uint32_t d, const tenue::Rappel* a, const tenue::Rappel* b) {
        CHECK(p == g_personne && d == 0x20001 && !a->mots[1] && !b->mots[1]);
        g_suite += "p";
        return !g_non;
    };
    c.composant = [](std::uint32_t n) -> const std::uint8_t* { return n == 0x1234 ? g_composant : nullptr; };
    c.personne = [](const std::uint64_t* r) -> void* { return r[0] == 0x1111 && r[1] == 0x2222 ? g_personne : nullptr; };
    c.elements = &g_table;
    return c;
}

void TestTenue() {
    static Base b;
    g_base = &b;
    g_table = b.table;
    //        groupe place element parent categorie etats valeurs
    b.Ajouter(0, 3, 0x501, 0x500, 0xC0, 3, 1, 2);
    b.Ajouter(0, 9, 0x502, 0x500, 0xC0, 1, 1, 3);
    b.Ajouter(1, 0, 0x503, 0, 0xC0, 2, 4, 5);
    b.Ajouter(1, 15, 0x601, 0, 0xC1, 0, 1, 2);
    const tenue::Calls c = FauxTenue();
    tenue::Element e[8];
    CHECK(tenue::Elements(c, 0, 0, 0, nullptr, 0) == 4 && tenue::Elements(c, 0xC0, 0, 0, e, 2) == 3);  // compte tout, n'ecrit pas trop loin
    CHECK(tenue::Elements(c, 0xC0, 0x501, 0x71, e, 8) == 3);
    CHECK(e[0].element == 0x501 && e[0].parent == 0x500 && e[0].categorie == 0xC0 && e[0].etats == 3 && e[0].etiquettes == 3);
    CHECK(e[0].communes == 3 && e[0].memeEtat == 1 && e[0].etat == 0x71);  // l'etat demande, quand il l'a
    CHECK(e[1].element == 0x502 && e[1].communes == 2 && e[1].memeEtat == 0 && e[1].etat == 0x70);  // sinon le premier
    CHECK(e[2].element == 0x503 && e[2].communes == 1 && e[2].memeEtat == 1);
    CHECK(tenue::Elements(c, 0xC1, 0x501, 0, e, 8) == 1 && e[0].etats == 0 && e[0].etat == 0 && e[0].communes == 3);
    tenue::Etiquette t[8];
    std::uint32_t s[8] = {};
    CHECK(tenue::Lire(c, 0x502, e, t, 8, s, 8) == 1 && e[0].etiquettes == 3 && t[0].type == 0xE0 && t[0].valeur == 1 && t[1].valeur == 3 && t[2].valeur == 0x99 && s[0] == 0x70 && s[1] == 0);
    CHECK(tenue::Lire(c, 0x777, e, t, 8, s, 8) == 0);
    // les etiquettes de toute une categorie, en une seule traversee : seulement les types demandes
    tenue::EtiquetteDe d[16];
    const std::uint32_t un = 0xE1, deux[] = {0xE1, 0xE0};
    CHECK(tenue::EtiquettesDe(c, 0xC0, &un, 1, d, 16) == 6 && d[0].element == 0x501 && d[0].type == 0xE1 && d[0].valeur == 2 && d[1].element == 0x501 && d[1].valeur == 0x99);
    CHECK(tenue::EtiquettesDe(c, 0xC0, deux, 2, nullptr, 0) == 9 && tenue::EtiquettesDe(c, 0xC1, deux, 2, d, 1) == 3 && tenue::EtiquettesDe(c, 0xC7, deux, 2, d, 16) == 0);
    CHECK(tenue::EtiquettesDe(tenue::Calls{}, 0xC0, &un, 1, d, 16) == -1 && tenue::EtiquettesDe(c, 0xC0, nullptr, 0, d, 16) == -1);
    // une base pas prete, absente, ou abimee : rien, et pas de plantage
    b.table[0x28] = 0;
    CHECK(tenue::Elements(c, 0, 0, 0, e, 8) == -1);
    b.table[0x28] = 1;
    g_table = nullptr;
    CHECK(tenue::Elements(c, 0, 0, 0, e, 8) == -1 && tenue::Lire(c, 0x501, e, nullptr, 0, nullptr, 0) == 0);
    g_table = b.table;
    Ecrire(b.table, 0x20, std::uint64_t{0x10});
    CHECK(tenue::Elements(c, 0, 0, 0, e, 8) == -1 && tenue::Lire(c, 0x501, e, nullptr, 0, nullptr, 0) == 0);
    Ecrire(b.table, 0x20, &b.groupes[0]);
    CHECK(tenue::Elements(c, 0, 0, 0, e, 8) == 4);

    // ce qu'il porte : quatre pieces, dans deux blocs de trois
    static std::uint8_t blocs[2][0x78] = {}, entrees[4][0x14] = {};
    Ecrire(g_personne, 0x9C, std::uint32_t{0x1234});
    Ecrire(g_composant, 0x160, std::uint32_t{4});
    Ecrire(g_composant, 0x168, &blocs[0][0]);
    Ecrire(g_composant, 0x170, &blocs[1][0]);
    for (std::uint32_t k = 0; k < 4; ++k) {
        Ecrire(entrees[k], 0, 0x501u + k);
        Ecrire(entrees[k], 4, 0x70u + k);
        Ecrire(entrees[k], 0xC, 0xC0u + k);
        Ecrire(entrees[k], 0x10, 0xF0u + k);
        Ecrire(blocs[k / 3], (k % 3) * 0x28 + 8, &entrees[k][0]);
    }
    tenue::PedRef ped;
    ped.lo = 0x1111;
    ped.hi = 0x2222;
    tenue::Piece p[8];
    CHECK(tenue::Porte(c, ped, p, 8) == 4 && p[3].element == 0x504 && p[3].etat == 0x73 && p[3].categorie == 0xC3 && p[3].tenue == 0xF3);
    CHECK(tenue::Porte(c, ped, p, 1) == 4 && tenue::Porte(c, tenue::PedRef{}, p, 8) == -1);
    Ecrire(g_composant, 0x170, std::uint64_t{0x10});
    CHECK(tenue::Porte(c, ped, p, 8) == -1);
    Ecrire(g_composant, 0x160, std::uint32_t{5000});
    CHECK(tenue::Porte(c, ped, p, 8) == -1);

    // charger, prete, poser
    g_suite.clear();
    CHECK(tenue::Charger(c, 0x20001) == tenue::kOui && tenue::Prete(c, 0x20001) == tenue::kNon && g_suite == "c()");  // pas d'identifiant : on n'appelle pas
    Ecrire(g_laCase, 0, std::uint32_t{0xAAAA});
    Ecrire(g_laCase, 4, std::uint32_t{0xBBBB});
    Ecrire(g_laCase, 8, std::uint32_t{0xCCCC});
    g_suite.clear();
    CHECK(tenue::Prete(c, 0x20001) == tenue::kOui && g_suite == "()?" && tenue::Prete(c, 0x30001) == tenue::kSansDemande);
    CHECK(tenue::Poser(c, ped, 0x20001) == tenue::kOui && tenue::Poser(c, tenue::PedRef{}, 0x20001) == tenue::kSansPersonne);
    g_non = true;
    CHECK(tenue::Charger(c, 0x20001) == tenue::kNon && tenue::Poser(c, ped, 0x20001) == tenue::kPasRemplie);  // la raison, pas seulement non
    g_non = false;
    CHECK(tenue::Charger(tenue::Calls{}, 1) == tenue::kAbsent && tenue::Prete(tenue::Calls{}, 1) == tenue::kAbsent && tenue::Poser(tenue::Calls{}, ped, 1) == tenue::kAbsent);
}

// Pourquoi le jeu dit non a une pose : ses questions, une par une, dans son ordre. Le faux jeu a ici les regles du vrai (0x2778520) sur de
// fausses donnees. Dans la premiere partie, tout a ete refuse : on prenait « demande » (+0x38 de la fiche) pour « arrive » (+0x39).
std::uint8_t g_fiche[0x400], g_file[8];
bool g_ficheLa = true;
int g_poses = 0, g_refaits = 0;
std::uint32_t g_directe[3], g_sorte = 0;
bool LeJeuAccepte(std::uint32_t exige) {
    std::uint32_t surLui = 0;
    std::uint64_t affiche = 0, prise = 0;
    std::memcpy(&surLui, g_composant + 0x154, 4);
    std::memcpy(&affiche, g_personne + 0x28, 8);
    std::memcpy(&prise, g_fiche + 0x3D8, 8);
    const std::uint32_t tous = exige & 8 ? 15u : exige & 4 ? 7u : exige & 2 ? 3u : 1u;
    return affiche && g_ficheLa && (g_fiche[0x39] & tous) == tous && !prise && surLui <= 0x17;
}
void TestPourquoiNon() {
    std::memset(g_laCase, 0, sizeof(g_laCase));
    std::memset(g_personne, 0, sizeof(g_personne));
    std::memset(g_composant, 0, sizeof(g_composant));
    Ecrire(g_laCase, 0, std::uint32_t{0xAAAA});
    Ecrire(g_laCase, 4, std::uint32_t{0xBBBB});
    Ecrire(g_laCase, 8, std::uint32_t{0x000F0002});  // les quatre niveaux de detail sont exiges
    Ecrire(g_laCase, 0x10, std::uint32_t{0x2ECA5F61});
    Ecrire(g_laCase, 0x4C, std::uint32_t{7});
    g_laCase[0x7C] = g_laCase[0x7D] = 1;
    Ecrire(g_personne, 0x28, std::uint64_t{1});
    Ecrire(g_personne, 0x9C, std::uint32_t{0x1234});
    tenue::Calls c = FauxTenue();
    c.fiche = [](const std::uint32_t* id) -> const std::uint8_t* { return g_ficheLa && id[0] == 0xAAAA ? g_fiche : nullptr; };
    c.file = g_file;
    c.prete = [](const std::uint32_t* id) { return g_ficheLa && tenue::Couvre(g_fiche[0x39], (id[2] >> 16) & 0xFF); };
    c.poser = [](void*, std::uint32_t, const tenue::Rappel*, const tenue::Rappel*) { ++g_poses; return LeJeuAccepte(0xF); };
    c.direct = [](void* p, const std::uint32_t* id, std::uint8_t sorte, std::uint64_t rien, const tenue::Rappel* a, const tenue::Rappel* b) {
        CHECK(p == g_personne && rien == 0 && !a->mots[1] && !b->mots[1] && a != b);
        std::memcpy(g_directe, id, sizeof(g_directe));
        g_sorte = sorte;
        return LeJeuAccepte((id[2] >> 16) & 0xFF);
    };
    c.calques = [](std::uint32_t n) -> std::uint8_t* { return n == 0x1234 ? g_composant : nullptr; };
    c.refaire = [](std::uint8_t* k) { CHECK(k == g_composant); ++g_refaits; };
    tenue::PedRef ped;
    ped.lo = 0x1111;
    ped.hi = 0x2222;
    const auto code = [&] { return tenue::Examiner(c, &ped, 0x20001).code; };

    // la partie du 29 decembre 2026 : tout est demande, rien n'est arrive
    g_fiche[0x38] = 0xF;
    CHECK(tenue::Prete(c, 0x20001) == tenue::kNon && tenue::Poser(c, ped, 0x20001) == tenue::kPasCharge && g_refaits == 0);
    for (const int arrive : {1, 3, 7}) {  // les niveaux arrivent un par un : c'est le dernier qui compte
        g_fiche[0x39] = static_cast<std::uint8_t>(arrive);
        CHECK(tenue::Prete(c, 0x20001) == tenue::kNon && code() == tenue::kPasCharge);
    }
    g_fiche[0x39] = 0xF;
    g_poses = 0;
    tenue::Examen x;
    CHECK(tenue::Prete(c, 0x20001) == tenue::kOui && tenue::Poser(c, ped, 0x20001, &x) == tenue::kOui && g_poses == 1 && g_refaits == 1);
    CHECK(x.voulu == 0xF && x.arrive == 0xF && x.exige == 0xF && x.tenue == 0x2ECA5F61u && x.pieces == 7 && x.enFile == 0 && x.surLui == 0);

    // chaque question du jeu
    CHECK(tenue::Examiner(c, &ped, 0x30001).code == tenue::kSansDemande);
    g_laCase[0x7C] = 0;
    CHECK(code() == tenue::kPasRemplie);
    g_laCase[0x7C] = 1;
    g_laCase[0x7D] = 0;
    CHECK(code() == tenue::kPasPartie);
    g_laCase[0x7D] = 1;
    const tenue::PedRef personne{};
    CHECK(tenue::Examiner(c, &personne, 0x20001).code == tenue::kSansPersonne && tenue::Examiner(c, nullptr, 0x20001).code == tenue::kOui);
    Ecrire(g_file, 0, std::uint32_t{0xFFFFFF80});  // 272 poses attendent, et le compteur a fait le tour
    Ecrire(g_file, 4, std::uint32_t{0x90});
    CHECK(code() == tenue::kFilePleine);
    Ecrire(g_file, 4, std::uint32_t{0x7F});  // 255 : encore une place
    CHECK(code() == tenue::kOui);
    Ecrire(g_personne, 0x28, std::uint64_t{0});
    CHECK(code() == tenue::kPasAffiche);
    Ecrire(g_personne, 0x28, std::uint64_t{1});
    Ecrire(g_personne, 0x9C, std::uint32_t{0x9999});
    CHECK(code() == tenue::kSansTenue);
    Ecrire(g_personne, 0x9C, std::uint32_t{0x1234});
    g_ficheLa = false;
    CHECK(code() == tenue::kSansFiche);
    g_ficheLa = true;
    Ecrire(g_fiche, 0x3D8, std::uint64_t{5});
    CHECK(code() == tenue::kFichePrise);
    Ecrire(g_fiche, 0x3D8, std::uint64_t{0});
    Ecrire(g_composant, 0x154, std::uint32_t{0x18});
    CHECK(code() == tenue::kTropSurLui);
    Ecrire(g_composant, 0x154, std::uint32_t{0x17});
    CHECK(code() == tenue::kOui);
    // ce que fera la file en arrivant a lui : pour le journal, jamais une raison de refuser
    CHECK(tenue::Applicable(c, ped) == -1 && tenue::Applicable(tenue::Calls{}, ped) == -1);
    c.applicable = [](const void* p) { return p == g_personne && !g_personne[0xB0]; };
    CHECK(tenue::Applicable(c, ped) == 1 && tenue::Applicable(c, personne) == 0);
    g_personne[0xB0] = 1;
    CHECK(tenue::Applicable(c, ped) == 0 && code() == tenue::kOui);
    g_personne[0xB0] = 0;
    std::map<std::string, std::int32_t> phrases;  // chaque raison a sa phrase
    for (std::int32_t k = tenue::kAutreRaison; k <= tenue::kSansDemande; ++k) CHECK(phrases.emplace(tenue::Raison(k), k).second);
    CHECK(tenue::Couvre(1, 1) && tenue::Couvre(3, 1) && tenue::Couvre(3, 2) && tenue::Couvre(7, 7) && tenue::Couvre(15, 15));
    CHECK(!tenue::Couvre(0, 0) && !tenue::Couvre(1, 2) && !tenue::Couvre(3, 4) && !tenue::Couvre(7, 8) && !tenue::Couvre(8, 8));

    // sans le dernier niveau de detail : trois sur quatre suffisent, deux non
    g_fiche[0x39] = 3;
    g_directe[0] = 0;
    CHECK(tenue::PoserPar(c, ped, 0x20001, tenue::kMoinsFin) == tenue::kPasCharge && g_directe[0] == 0);
    g_fiche[0x39] = 7;
    CHECK(tenue::PoserPar(c, ped, 0x20001, tenue::kMoinsFin, &x) == tenue::kOui && g_directe[0] == 0xAAAA && g_directe[1] == 0xBBBB && g_directe[2] == 0x00070002u);
    CHECK(g_sorte == 2 && g_refaits == 2 && x.arrive == 7);
    g_fiche[0x39] = 0xF;  // tout est arrive entre-temps : la pose normale
    g_poses = 0;
    CHECK(tenue::PoserPar(c, ped, 0x20001, tenue::kMoinsFin) == tenue::kOui && g_poses == 1 && g_refaits == 3);
    // non, sans qu'aucune question ne l'explique : la meme tenue par la file, avec tous ses niveaux
    c.poser = [](void*, std::uint32_t, const tenue::Rappel*, const tenue::Rappel*) { return false; };
    CHECK(tenue::Poser(c, ped, 0x20001) == tenue::kAutreRaison && tenue::PoserPar(c, ped, 0x20001, tenue::kParDemande) == tenue::kAutreRaison);
    CHECK(tenue::PoserPar(c, ped, 0x20001, tenue::kParLaFile, &x) == tenue::kOui && g_sorte == 1 && g_directe[0] == 0xAAAA && g_directe[2] == 0x000F0002u && g_refaits == 4 && x.code == tenue::kOui);
    g_fiche[0x39] = 1;  // elle a les memes questions, et la meme raison de dire non
    CHECK(tenue::PoserPar(c, ped, 0x20001, tenue::kParLaFile) == tenue::kPasCharge && g_refaits == 4);
    g_fiche[0x39] = 0xF;
    CHECK(tenue::PoserPar(c, personne, 0x20001, tenue::kParLaFile) == tenue::kSansPersonne && tenue::PoserPar(c, ped, 0x30001, tenue::kParLaFile) == tenue::kSansDemande);
    CHECK(tenue::PoserPar(c, ped, 0x20001, 0) == tenue::kAbsent && tenue::PoserPar(c, ped, 0x20001, 4) == tenue::kAbsent);
    c.direct = nullptr;
    CHECK(tenue::PoserPar(c, ped, 0x20001, tenue::kMoinsFin) == tenue::kAbsent && tenue::Examiner(tenue::Calls{}, &ped, 1).code == tenue::kAbsent);
    // une adresse perdue ne plante pas
    c.composant = [](std::uint32_t) -> const std::uint8_t* { return reinterpret_cast<const std::uint8_t*>(0x10); };
    CHECK(code() == tenue::kAutreRaison);
}

void TestReconnaitreLaTenue() {
    const std::size_t taille = 0xAB60000;
    auto* image = static_cast<std::uint8_t*>(VirtualAlloc(nullptr, taille, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE));
    CHECK(image != nullptr);
    if (!image) return;
    for (const auto& s : tenue::kSites) std::memcpy(image + s.rva, s.bytes, s.n);
    const auto base = reinterpret_cast<std::uintptr_t>(image);
    std::uint32_t ou = 1;
    const tenue::Calls c = tenue::Find(tenue::kBuild, base, taille, &ou);
    CHECK(c && ou == 0 && reinterpret_cast<std::uintptr_t>(c.charger) == base + 0x27993D0 && reinterpret_cast<std::uintptr_t>(c.poser) == base + 0x27782F0);
    CHECK(reinterpret_cast<std::uintptr_t>(c.elements) == base + 0xAB566C0 && reinterpret_cast<std::uintptr_t>(c.verrou) == base + 0x7895AB8);
    CHECK(!tenue::Find(tenue::kBuild + 1, base, taille) && !tenue::Find(tenue::kBuild, 0, taille) && !tenue::Find(tenue::kBuild, base, 0x526E340 + 4));
    for (const auto& s : tenue::kSites) {
        image[s.rva + s.n - 1] ^= 0x40;
        ou = 0;
        CHECK(!tenue::Find(tenue::kBuild, base, taille, &ou) && ou == s.rva);
        image[s.rva + s.n - 1] ^= 0x40;
    }
    // l'adresse du verrou et celle de la table, telles que les fonctions les calculent
    auto deplacement = [](std::uint32_t rva, int fin) {
        std::int32_t d = 0;
        for (const auto& s : tenue::kSites) if (s.rva == rva) std::memcpy(&d, s.bytes + fin - 4, 4);
        return rva + static_cast<std::uint32_t>(fin) + static_cast<std::uint32_t>(d);
    };
    CHECK(deplacement(tenue::kCharger, 21) == tenue::kVerrou && deplacement(tenue::kPoser, 23) == tenue::kVerrou && deplacement(tenue::kElement, 17) == tenue::kElements);
    // celles qui servent en plus : sans elles, le reste marche ; et chacune ne manque que pour elle-meme
    CHECK(!c.fiche && !c.file && !c.direct && !c.calques && !c.refaire && !c.applicable);
    for (const auto& s : tenue::kSitesEnPlus) std::memcpy(image + s.rva, s.bytes, s.n);
    const tenue::Calls d = tenue::Find(tenue::kBuild, base, taille);
    CHECK(d && reinterpret_cast<std::uintptr_t>(d.fiche) == base + 0x2778940 && reinterpret_cast<std::uintptr_t>(d.file) == base + 0x7895ADC &&
          reinterpret_cast<std::uintptr_t>(d.direct) == base + 0x19E4E60 && reinterpret_cast<std::uintptr_t>(d.prete) == base + 0x19E4DD0 && d.calques && d.refaire && reinterpret_cast<std::uintptr_t>(d.applicable) == base + 0x7D80);
    for (const auto& s : tenue::kSitesEnPlus) {
        image[s.rva + 5] ^= 0x40;
        const tenue::Calls e = tenue::Find(tenue::kBuild, base, taille);
        CHECK(e && (e.fiche != nullptr) == (s.rva != tenue::kFiche) && (e.file != nullptr) == (s.rva != tenue::kVerifier) && (e.direct != nullptr) == (s.rva != tenue::kDirect));
        CHECK((e.calques != nullptr) == (s.rva != tenue::kCalques && s.rva != tenue::kRefaire) && (e.refaire != nullptr) == (e.calques != nullptr));
        CHECK((e.applicable != nullptr) == (s.rva != tenue::kApplicable));
        image[s.rva + 5] ^= 0x40;
    }
    std::uint32_t versLaFile = 0;  // le second compteur, tel que la fonction qui dit non le lit
    for (const auto& s : tenue::kSitesEnPlus) if (s.rva == tenue::kVerifier) std::memcpy(&versLaFile, s.bytes + 27, 4);
    CHECK(tenue::kVerifier + 31u + versLaFile == tenue::kFile + 4u);
    VirtualFree(image, 0, MEM_RELEASE);
}

// ------------------------------------------------------------------ l'argent, les objets, les deblocages (hnh_objets.h)
namespace objets = shvi::gta6::objets;

// Un jeu en petit : une base d'objets rangee comme la sienne, un sac, une table de deblocages. Les fausses fonctions notent
// l'ordre et ce qu'on leur donne : ( prendre, ) rendre, a ajouter, r retirer, d appliquer un deblocage, p poser sur une personne.
struct FauxJeu {
    static constexpr std::uint32_t kPistolet = 0x743D4F54, kArme = 0x5875B5DC, kCloneur = 0x80718941, kOutil = 0x111, kCrochet = 0xEE916660;
    // Le sac commence par l'adresse de sa table de fonctions, comme ceux du jeu ; la deuxieme rend son numero.
    const std::uintptr_t* methodes = lesMethodes;
    std::uintptr_t lesMethodes[2] = {0, reinterpret_cast<std::uintptr_t>(&LeNumero)};
    std::uint32_t numero = 0xC0000001;
    int numerosLus = 0;
    static std::uint32_t LeNumero(void* sac) {
        ++static_cast<FauxJeu*>(sac)->numerosLus;
        return static_cast<FauxJeu*>(sac)->numero;
    }
    std::string suite;
    int verrou = 0;
    alignas(16) std::uint8_t base[0x70] = {}, fiches[5 * 0x68] = {}, table[0x80] = {};
    const std::uint8_t* laBase = base;
    std::uint8_t* laTable = table;
    std::uint32_t aucun = 7, prochain = 42;
    std::int64_t argent = 1500, balles = 0;
    bool faute = false, sourd = false;
    std::uint32_t objet = 0, raison = 0;
    std::int64_t nombre = 0;
    std::uint8_t drapeau = 0xFF, bitsCloneur = 0, demandeBits = 0;
    std::map<std::uint32_t, std::uint8_t> crees;  // ce qui manquait a la table : le jeu le cree (0x2B24F80)
    alignas(16) std::uint8_t butin[0x200] = {};  // la fiche de butin de la personne
    bool avecButin = false, butinSourd = false;
    std::int64_t* Case(std::uint32_t o) { return o == objets::kArgent ? &argent : o == kPistolet ? &balles : nullptr; }
    FauxJeu() {
        const std::uint32_t lignes[5][2] = {{kOutil, objets::kSorteOutils}, {kArme, 0xE68A4A98}, {kPistolet, objets::kSorteMunitions},
                                            {objets::kArgent, objets::kSorteMonnaie}, {kCloneur, 0x12345678}};
        for (std::size_t k = 0; k < 5; ++k) {
            Ecrire(fiches, k * 0x68, lignes[k][0]);
            Ecrire(fiches, k * 0x68 + 0x18, lignes[k][1]);
        }
        Ecrire(base, 0x58, &fiches[0]);
        Ecrire(base, 0x60, std::uint16_t{5});
        Ecrire(table, 0, std::uint32_t{16});
        Ecrire(table, 4, std::uint32_t{1});
    }
};
FauxJeu* g_jeu = nullptr;
alignas(16) std::uint8_t g_joueur[0x100];

objets::Calls FauxObjets(FauxJeu& j) {
    g_jeu = &j;
    Ecrire(g_joueur, 0x9C, std::uint32_t{0x1234});
    Ecrire(g_personne, 0x9C, std::uint32_t{0x9999});
    objets::Calls c;
    c.verrou = &j.verrou;
    c.prendre = [](void* v) { CHECK(v == &g_jeu->verrou); ++g_jeu->verrou; g_jeu->suite += '('; };
    c.rendre = [](void* v) { CHECK(v == &g_jeu->verrou); --g_jeu->verrou; g_jeu->suite += ')'; };
    c.personne = [](const objets::PedRef* r) -> const std::uint8_t* {
        CHECK((reinterpret_cast<std::uintptr_t>(r) & 15) == 0 && g_jeu->verrou == 1);
        return r->lo == 0x1111 && r->hi == 0x2222 ? g_joueur : r->lo == 0x5555 ? g_personne : nullptr;
    };
    c.inventaire = [](std::uint32_t n) -> void* { return n == 0x1234 ? g_jeu : nullptr; };
    c.compter = [](void* inv, std::uint32_t o, std::uint64_t poche) -> std::int64_t {
        CHECK(inv == g_jeu && poche == 0 && g_jeu->verrou == 1);
        const std::int64_t* v = g_jeu->Case(o);
        return v ? *v : 0;
    };
    c.ajouter = [](void* inv, std::uint32_t* envoi, std::uint32_t o, std::int64_t n, std::uint32_t raison, std::uint8_t* drapeau) {
        CHECK(inv == g_jeu && *envoi == g_jeu->aucun && g_jeu->verrou == 1);
        g_jeu->suite += 'a';
        g_jeu->objet = o;
        g_jeu->nombre = n;
        g_jeu->raison = raison;
        g_jeu->drapeau = *drapeau;
        if (g_jeu->faute) *reinterpret_cast<volatile int*>(8) = 1;
        *envoi = g_jeu->prochain;
        if (std::int64_t* v = g_jeu->Case(o); v && g_jeu->prochain != g_jeu->aucun) *v += n;
    };
    c.retirer = [](void* inv, std::uint32_t* envoi, std::uint32_t o, std::int64_t n, std::uint32_t raison) {
        CHECK(inv == g_jeu && *envoi == g_jeu->aucun && g_jeu->verrou == 1);
        g_jeu->suite += 'r';
        g_jeu->objet = o;
        g_jeu->nombre = n;
        g_jeu->raison = raison;
        *envoi = g_jeu->prochain;
        if (std::int64_t* v = g_jeu->Case(o); v && g_jeu->prochain != g_jeu->aucun) *v -= n;
    };
    c.trouver = [](const std::uint8_t* base, std::uint32_t o) -> const std::uint8_t* {
        CHECK(base == g_jeu->base && g_jeu->verrou == 1);
        for (int k = 0; k < 5; ++k)
            if (Mot(g_jeu->fiches, k * 0x68) == o) return g_jeu->fiches + k * 0x68 + 8;
        return nullptr;
    };
    c.deblocTrouver = [](std::uint8_t* t, std::uint32_t cle) -> const std::uint8_t* {
        CHECK(t == g_jeu->table && g_jeu->verrou == 1);
        const auto cree = g_jeu->crees.find(cle);
        return cle == FauxJeu::kCloneur ? &g_jeu->bitsCloneur : cree != g_jeu->crees.end() ? &cree->second : nullptr;
    };
    c.deblocAppliquer = [](std::uint8_t* t, const objets::Voeu* v, std::uint32_t raison) {
        CHECK(t == g_jeu->table && g_jeu->verrou == 1 && objets::SeCree(v->cle));
        g_jeu->suite += 'd';
        g_jeu->raison = raison;
        g_jeu->demandeBits = v->bits;
        if (g_jeu->sourd) return;
        std::uint8_t& bits = v->cle == FauxJeu::kCloneur ? g_jeu->bitsCloneur : g_jeu->crees[v->cle];
        bits = static_cast<std::uint8_t>((bits & 1) | v->bits);  // comme le jeu (0x93EA00)
    };
    c.debut = 1;  // ici les fausses fonctions sont n'importe ou
    c.fin = ~std::uintptr_t{0};
    c.poserSur = [](const std::int32_t* bornes, const void* const* qui) {
        CHECK(g_jeu->verrou == 1 && bornes[0] == 0 && bornes[1] == 0 && bornes[2] == bornes[3] && !qui[0] && qui[1] == g_personne);
        g_jeu->suite += 'p';
        g_jeu->nombre = bornes[2];
        if (g_jeu->faute) *reinterpret_cast<volatile int*>(8) = 1;
        if (g_jeu->butinSourd) return;
        g_jeu->avecButin = true;  // la fiche manquait : le jeu la cree
        Ecrire(g_jeu->butin, 0x1F0, bornes[2]);
    };
    c.butin = [](std::uint32_t n) -> const std::uint8_t* { CHECK(n == 0x9999 && g_jeu->verrou == 1); return g_jeu->avecButin ? g_jeu->butin : nullptr; };
    c.poche = [](void* inv, std::uint32_t o, std::uint32_t poche) -> std::int64_t {
        CHECK(inv == g_jeu && o == objets::kArgent && g_jeu->verrou == 1);
        return poche == 0x96F2DE61 ? g_jeu->argent : poche == 0x545AA73A ? 3'000'000'000 : 0;
    };
    c.aucun = &j.aucun;
    c.base = &j.laBase;
    c.deblocages = &j.laTable;
    return c;
}
objets::PedRef Joueur(std::uint64_t lo = 0x1111, std::uint64_t hi = 0x2222) {
    objets::PedRef p;
    p.lo = lo;
    p.hi = hi;
    return p;
}
bool AjouterFaute(const objets::Calls& c, bool surPersonne = false) {
    const objets::PedRef p = Joueur(), elle = Joueur(0x5555);
    __try {
        if (surPersonne) objets::PoserSur(c, p, elle, 5);
        else objets::Changer(c, p, objets::kArgent, objets::Geste::kAjouter, 5);
        return false;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return true;
    }
}

void TestObjets() {
    using objets::Geste;
    FauxJeu j;
    const objets::Calls c = FauxObjets(j);
    CHECK(c);
    objets::Bilan b;
    auto fait = [&](std::uint32_t objet, Geste geste, std::int64_t n, std::uint64_t lo = 0x1111) {
        j.suite.clear();
        j.nombre = -1;
        const std::int32_t rc = objets::Changer(c, Joueur(lo), objet, geste, n, &b);
        CHECK(j.verrou == 0);
        return rc;
    };
    // ajouter de l'argent : une seule demande, sous le verrou, avec la raison et le drapeau que met le jeu
    CHECK(fait(objets::kArgent, Geste::kAjouter, 10000) == objets::kFait && j.suite == "(a)");
    CHECK(j.objet == 0x7C407083 && j.nombre == 10000 && j.raison == 0xE4DF46D5 && j.drapeau == 0);
    CHECK(b.avant == 1500 && b.demande == 10000 && b.sorte == 0xBE9763A8 && j.argent == 11500);
    // en retirer : jamais plus que ce qu'il a
    CHECK(fait(objets::kArgent, Geste::kRetirer, 500) == objets::kFait && j.suite == "(r)" && j.nombre == 500 && b.demande == -500 && j.raison == 0xE4DF46D5);
    CHECK(fait(objets::kArgent, Geste::kRetirer, 1'000'000) == objets::kFait && j.nombre == 11000 && j.argent == 0);
    CHECK(fait(objets::kArgent, Geste::kRetirer, 1) == objets::kRienARetirer && j.suite == "()" && b.demande == 0);
    // mettre a une somme : la difference, dans le bon sens
    CHECK(fait(objets::kArgent, Geste::kFixer, 5000) == objets::kFait && j.suite == "(a)" && j.nombre == 5000);
    CHECK(fait(objets::kArgent, Geste::kFixer, 5000) == objets::kDeja && j.suite == "()" && b.avant == 5000 && b.demande == 0);
    CHECK(fait(objets::kArgent, Geste::kFixer, 1200) == objets::kFait && j.suite == "(r)" && j.nombre == 3800 && b.demande == -3800);
    CHECK(fait(objets::kArgent, Geste::kFixer, 0) == objets::kFait && j.argent == 0);
    CHECK(fait(objets::kArgent, Geste::kFixer, 2'000'000'000) == objets::kFait && j.argent == 2'000'000'000);
    // les bornes : rien n'est demande au jeu
    for (const std::int64_t n : {std::int64_t{0}, std::int64_t{-5}, std::int64_t{1'000'000'001}, INT64_MAX, INT64_MIN}) {
        CHECK(fait(objets::kArgent, Geste::kAjouter, n) == objets::kHorsBornes && j.suite == "()");
        CHECK(fait(objets::kArgent, Geste::kRetirer, n) == objets::kHorsBornes && j.suite == "()");
    }
    CHECK(fait(objets::kArgent, Geste::kFixer, -1) == objets::kHorsBornes && fait(objets::kArgent, Geste::kFixer, 2'000'000'001) == objets::kHorsBornes && j.suite == "()");
    CHECK(fait(objets::kArgent, Geste::kAjouter, 1) == objets::kHorsBornes && j.suite == "()");  // deja au total permis
    j.argent = 1'999'999'500;
    CHECK(fait(objets::kArgent, Geste::kAjouter, 1000) == objets::kFait && j.nombre == 500 && b.demande == 500);  // rabote au total permis
    CHECK(fait(FauxJeu::kPistolet, Geste::kAjouter, 9999) == objets::kFait && j.nombre == 9999 && fait(FauxJeu::kPistolet, Geste::kAjouter, 10000) == objets::kHorsBornes);
    CHECK(fait(FauxJeu::kPistolet, Geste::kFixer, 10000) == objets::kHorsBornes && fait(FauxJeu::kPistolet, Geste::kFixer, 30) == objets::kFait && j.nombre == 9969);
    // ce qui ne passe pas par la, ce que le jeu ne connait pas, ce qui n'est pas pret
    CHECK(fait(FauxJeu::kArme, Geste::kAjouter, 1) == objets::kPasParIci && j.suite == "()" && b.sorte == 0xE68A4A98);
    CHECK(fait(FauxJeu::kCloneur, Geste::kAjouter, 1) == objets::kFait && fait(FauxJeu::kOutil, Geste::kAjouter, 1) == objets::kFait);  // un outil connu, un gilet
    CHECK(fait(0x99, Geste::kAjouter, 1) == objets::kObjetInconnu && fait(0, Geste::kAjouter, 1) == objets::kObjetInconnu && j.suite == "()");
    CHECK(fait(objets::kArgent, Geste::kAjouter, 1, 0) == objets::kPasDePersonnage && fait(objets::kArgent, Geste::kAjouter, 1, 0x3333) == objets::kPasDePersonnage);
    CHECK(fait(objets::kArgent, Geste::kAjouter, 1, 0x5555) == objets::kPasDInventaire && j.suite == "()" && b.avant == -1);
    j.laBase = nullptr;
    CHECK(fait(objets::kArgent, Geste::kAjouter, 1) == objets::kPasPret && objets::Compter(c, Joueur(), objets::kArgent) == objets::kPasPret);
    CHECK(objets::Sorte(c, objets::kArgent) == 0 && objets::Lister(c, 0, nullptr, 0) == objets::kPasPret && j.verrou == 0);
    j.laBase = j.base;
    // le jeu n'a rien envoye (plus de place)
    j.prochain = j.aucun;
    j.argent = 100;
    CHECK(fait(objets::kArgent, Geste::kAjouter, 1) == objets::kPasEnvoye && j.suite == "(a)" && b.demande == 0 && b.avant == 100);
    CHECK(fait(objets::kArgent, Geste::kRetirer, 1) == objets::kPasEnvoye && j.suite == "(r)");
    j.prochain = 42;
    // un sac prete par une mission : rien ne s'y ajoute, rien ne s'en retire, la somme ne s'y met pas
    for (const std::uint32_t sac : {0xC0000006u, 0xC0000007u, 0xC0000008u}) {
        j.numero = sac;
        for (const Geste g : {Geste::kAjouter, Geste::kRetirer, Geste::kFixer})
            CHECK(fait(objets::kArgent, g, 100) == objets::kSacPrete && j.suite == "()" && b.sac == sac && b.demande == 0 && b.avant == 100);
        CHECK(fait(FauxJeu::kOutil, Geste::kAjouter, 1) == objets::kSacPrete && j.suite == "()");
    }
    for (const std::uint32_t sac : {0xC0000005u, 0xC0000009u, 6u, 0u, 0xC0000001u}) {
        j.numero = sac;
        CHECK(fait(FauxJeu::kOutil, Geste::kAjouter, 1) == objets::kFait && b.sac == sac);
    }
    // une fonction qui n'est pas dans le programme charge n'est jamais appelee : le numero reste a 0
    objets::Calls ailleurs = c;
    ailleurs.debut = 1;
    ailleurs.fin = 0x100;
    const int lus = j.numerosLus;
    CHECK(objets::Changer(ailleurs, Joueur(), FauxJeu::kOutil, Geste::kAjouter, 1, &b) == objets::kFait && b.sac == 0 && j.numerosLus == lus);
    // une faute dans le jeu remonte a l'appelant, verrou rendu
    j.faute = true;
    j.suite.clear();
    CHECK(AjouterFaute(c) && j.suite == "(a)" && j.verrou == 0);
    j.faute = false;
    // lire
    CHECK(objets::Compter(c, Joueur(), objets::kArgent) == 100 && objets::Compter(c, Joueur(), 0x99) == objets::kObjetInconnu);
    CHECK(objets::Compter(c, Joueur(0), objets::kArgent) == objets::kPasDePersonnage && objets::Compter(c, Joueur(0x5555), objets::kArgent) == objets::kPasDInventaire);
    CHECK(objets::Sorte(c, objets::kArgent) == objets::kSorteMonnaie && objets::Sorte(c, FauxJeu::kArme) == 0xE68A4A98 && objets::Sorte(c, 0x99) == 0);
    std::uint32_t l[8] = {};
    CHECK(objets::Lister(c, 0, l, 2) == 5 && l[0] == FauxJeu::kOutil && l[1] == FauxJeu::kArme && l[2] == 0);  // compte tout, n'ecrit pas trop loin
    CHECK(objets::Lister(c, objets::kSorteOutils, l, 8) == 1 && l[0] == FauxJeu::kOutil && objets::Lister(c, 0x77, l, 8) == 0);
    // les sortes relevees dans le jeu ; ni un vetement, ni une arme, ni celles qui n'y existent pas
    static_assert(objets::SeDonne(objets::kSorteOutils, 1) && objets::SeDonne(objets::kSorteConsommable, 1) && objets::SeDonne(objets::kSorteMunitions, 1));
    static_assert(!objets::SeDonne(0xC2286F01u, 1) && !objets::SeDonne(0xE68A4A98u, 1) && !objets::SeDonne(0x609AE393u, 1) && !objets::SeDonne(0x72E6EF74u, 1));
    Ecrire(j.base, 0x58, std::uint64_t{0x10});  // une base abimee : pas de plantage
    CHECK(objets::Lister(c, 0, l, 8) == objets::kPasPret && j.verrou == 0);
    // sans les fonctions du jeu
    const objets::Calls rien;
    CHECK(!rien && objets::Changer(rien, Joueur(), objets::kArgent, Geste::kAjouter, 1, &b) == objets::kAutreJeu && b.demande == 0);
    CHECK(objets::Compter(rien, Joueur(), objets::kArgent) == objets::kAutreJeu && objets::Sorte(rien, objets::kArgent) == 0 && objets::Lister(rien, 0, l, 8) == objets::kAutreJeu);
    CHECK(objets::EtatDeblocage(rien, FauxJeu::kCloneur) == objets::kAutreJeu && objets::Debloquer(rien, FauxJeu::kCloneur, true) == objets::kAutreJeu);
}

// Une somme sur une personne : par la fonction du jeu, dans la fiche que le joueur recoit en la depouillant.
void TestArgentSurUnePersonne() {
    FauxJeu j;
    objets::Calls c = FauxObjets(j);
    std::int64_t dessus = 0;
    auto fait = [&](std::int64_t n, std::uint64_t lui = 0x1111, std::uint64_t elle = 0x5555) {
        j.suite.clear();
        const std::int32_t rc = objets::PoserSur(c, Joueur(lui), Joueur(elle), n, &dessus);
        CHECK(j.verrou == 0);
        return rc;
    };
    // sans fiche de butin le jeu la cree ; puis il la remplace. La somme exacte, au dela de 65 535
    CHECK(fait(1'000'000) == objets::kFait && j.suite == "(p)" && j.nombre == 1'000'000 && dessus == 1'000'000);
    CHECK(fait(1) == objets::kFait && dessus == 1 && fait(1'000'000'000) == objets::kFait && dessus == 1'000'000'000);
    CHECK(j.argent == 1500 && j.suite.find('a') == std::string::npos);  // le sac du joueur n'a pas bouge
    // hors bornes : rien n'est demande au jeu
    for (const std::int64_t n : {std::int64_t{0}, std::int64_t{-1}, std::int64_t{1'000'000'001}, INT64_MAX, INT64_MIN}) CHECK(fait(n) == objets::kHorsBornes && j.suite == "()" && dessus == -1);
    // ni soi-meme, ni ce qui n'est pas une personne ; ni sans personnage, ni sans sac
    CHECK(fait(5, 0x1111, 0x1111) == objets::kPasDePersonnage && fait(5, 0x1111, 0x3333) == objets::kPasDePersonnage && fait(5, 0x1111, 0) == objets::kPasDePersonnage);
    CHECK(fait(5, 0x3333) == objets::kPasDePersonnage && fait(5, 0x5555) == objets::kPasDInventaire && j.suite == "()");
    // pendant une mission qui prete un sac, l'argent pris irait dans ce sac
    j.numero = 0xC0000007;
    CHECK(fait(5) == objets::kSacPrete && j.suite == "()");
    j.numero = 0xC0000001;
    // le jeu n'a pas suivi : la relecture le dit. Pareil si la fiche est marquee « pas pour le joueur »
    j.butinSourd = true;
    CHECK(fait(7) == objets::kPasEnvoye && j.suite == "(p)" && dessus == 1'000'000'000);
    j.avecButin = false;
    CHECK(fait(7) == objets::kPasEnvoye && dessus == -1);
    j.butinSourd = false;
    j.butin[0x182] = 4;
    CHECK(fait(7) == objets::kPasEnvoye && dessus == 7);
    j.butin[0x182] = 0xFB;
    CHECK(fait(7) == objets::kFait);
    j.faute = true;
    j.suite.clear();
    CHECK(AjouterFaute(c, true) && j.suite == "(p)" && j.verrou == 0);
    j.faute = false;
    // les poches : le numero du sac, puis les cinq, en 64 bits
    std::int64_t p[8] = {};
    CHECK(objets::Poches(c, Joueur(), p, 8) == 6 && p[0] == 0xC0000001 && p[1] == 1500 && p[2] == 0 && p[3] == 3'000'000'000 && p[4] == 0 && p[5] == 0 && p[6] == 0);
    std::int64_t q[2] = {-7, -7};
    CHECK(objets::Poches(c, Joueur(), q, 1) == 6 && q[0] == 0xC0000001 && q[1] == -7 && objets::Poches(c, Joueur(), nullptr, 8) == 6);  // n'ecrit pas trop loin
    CHECK(objets::Poches(c, Joueur(0x5555), q, 1) == objets::kPasDInventaire && objets::Poches(c, Joueur(0), q, 1) == objets::kPasDePersonnage && j.verrou == 0);
    // chaque groupe a part : s'il manque, lui seul ne repond plus
    j.suite.clear();
    c.butin = nullptr;
    CHECK(c && objets::PoserSur(c, Joueur(), Joueur(0x5555), 5, &dessus) == objets::kAutreJeu && dessus == -1);
    c.poche = nullptr;
    CHECK(objets::Poches(c, Joueur(), p, 8) == objets::kAutreJeu && j.suite.empty());
    CHECK(objets::Changer(c, Joueur(), objets::kArgent, objets::Geste::kAjouter, 5) == objets::kFait);
}

void TestDeblocages() {
    FauxJeu j;
    const objets::Calls c = FauxObjets(j);
    std::int32_t avant = 0;
    j.bitsCloneur = 0x11;  // jamais ouvert, avec deux autres bits a garder
    CHECK(objets::EtatDeblocage(c, FauxJeu::kCloneur) == 0x11);
    j.suite.clear();
    CHECK(objets::Debloquer(c, FauxJeu::kCloneur, true, &avant) == objets::kFait && j.suite == "(d)" && avant == 0x11);
    CHECK(j.bitsCloneur == 0x17 && j.demandeBits == 0x17 && j.raison == 0xE4DF46D5 && objets::EtatDeblocage(c, FauxJeu::kCloneur) == 0x17);
    j.suite.clear();
    CHECK(objets::Debloquer(c, FauxJeu::kCloneur, true, &avant) == objets::kDeja && j.suite == "()" && avant == 0x17);
    CHECK(objets::Debloquer(c, FauxJeu::kCloneur, false, &avant) == objets::kFait && j.bitsCloneur == 0x15);  // on n'enleve que « ouvert »
    CHECK(objets::Debloquer(c, FauxJeu::kCloneur, false) == objets::kDeja);
    // remettre l'etat exact d'avant : cache comme il l'etait ; deux fois ne change rien, un souhait qui n'existe pas est refuse
    CHECK(objets::Debloquer(c, FauxJeu::kCloneur, objets::kOuvrir) == objets::kFait && j.bitsCloneur == 0x17);
    CHECK(objets::Debloquer(c, FauxJeu::kCloneur, objets::kRemettre | 0x11, &avant) == objets::kFait && j.bitsCloneur == 0x11 && avant == 0x17);
    CHECK(objets::Debloquer(c, FauxJeu::kCloneur, objets::kRemettre | 0x11) == objets::kDeja && objets::Debloquer(c, FauxJeu::kCloneur, objets::kRemettre | 0x10) == objets::kDeja);
    CHECK(objets::Debloquer(c, FauxJeu::kCloneur, 2) == objets::kHorsBornes && objets::Debloquer(c, FauxJeu::kCloneur, -1) == objets::kHorsBornes &&
          objets::Debloquer(c, FauxJeu::kCloneur, 0x200) == objets::kHorsBornes && j.bitsCloneur == 0x11);
    // le jeu n'a pas suivi : on le dit
    j.sourd = true;
    CHECK(objets::Debloquer(c, FauxJeu::kCloneur, true) == objets::kPasEnvoye && j.verrou == 0);
    j.sourd = false;
    // absent de la table : le jeu le cree, seulement pour l'ouvrir ; ensuite c'est un deblocage comme les autres. Un outil, puis des codes de
    // triche et des courses (les premiers et les derniers de leur liste).
    for (const std::uint32_t cle : {FauxJeu::kCrochet, objets::kTriches[0], objets::kTriches[60], objets::kCourses[0], objets::kCourses[16]}) {
        j.suite.clear();
        CHECK(objets::EtatDeblocage(c, cle) == objets::kDeblocageInconnu);
        CHECK(objets::Debloquer(c, cle, objets::kRefermer, &avant) == objets::kDeblocageInconnu && avant == -1);
        CHECK(objets::Debloquer(c, cle, objets::kRemettre | 6, &avant) == objets::kDeblocageInconnu && avant == -1 && j.suite.find('d') == std::string::npos);
        j.sourd = true;  // le jeu n'a pas suivi : il est toujours absent
        CHECK(objets::Debloquer(c, cle, objets::kOuvrir, &avant) == objets::kDeblocageInconnu && avant == -1);
        j.sourd = false;
        CHECK(objets::Debloquer(c, cle, objets::kOuvrir, &avant) == objets::kFait && avant == 0 && j.demandeBits == 6 && j.raison == 0xE4DF46D5);
        CHECK(objets::EtatDeblocage(c, cle) == 6 && objets::Debloquer(c, cle, objets::kOuvrir) == objets::kDeja);
        CHECK(objets::Debloquer(c, cle, objets::kRemettre | 0, &avant) == objets::kFait && avant == 6 && objets::EtatDeblocage(c, cle) == 0);
    }
    // un nom que le jeu ne connait pas n'est pas cree ; un drapeau d'histoire n'est jamais touche ; une table vide non plus
    j.suite.clear();
    CHECK(objets::Debloquer(c, 0x99, true, &avant) == objets::kDeblocageInconnu && avant == -1 && objets::Debloquer(c, 0, true) == objets::kDeblocageInconnu);
    CHECK(objets::EtatDeblocage(c, 0x99) == objets::kDeblocageInconnu && objets::EtatDeblocage(c, 0) == objets::kDeblocageInconnu);
    for (const std::uint32_t h : objets::kHistoire) CHECK(objets::Debloquer(c, h, true) == objets::kPasParIci);
    CHECK(j.suite.find('d') == std::string::npos);
    Ecrire(j.table, 4, std::uint32_t{0});
    CHECK(objets::Debloquer(c, FauxJeu::kCloneur, true) == objets::kPasPret && objets::EtatDeblocage(c, FauxJeu::kCloneur) == objets::kPasPret);
    j.laTable = nullptr;
    CHECK(objets::Debloquer(c, FauxJeu::kCloneur, true) == objets::kPasPret && objets::EtatDeblocage(c, FauxJeu::kCloneur) == objets::kPasPret && j.verrou == 0);
    // chaque code a sa raison, differente des autres
    std::vector<std::string> dites;
    for (std::int32_t code = objets::kSacPrete; code <= objets::kDeja; ++code) {
        if (!code) continue;
        const std::string r = objets::Raison(code);
        CHECK(r != "code inconnu");
        for (const std::string& d : dites) CHECK(d != r);
        dites.push_back(r);
    }
    CHECK(dites.size() == 13 && std::string(objets::Raison(0)) == "code inconnu" && std::string(objets::Raison(-12)) == "code inconnu");
}

// La limite du portefeuille : une base d'objets en petit, avec les formes lues dans la partie. L'argent et quatre de ses maximums.
namespace wallet = shvi::gta6::portefeuille;
struct FausseBase {
    std::uint8_t base[0x70] = {}, fiches[3 * 0x68] = {};
    alignas(16) std::uint8_t places[4 * 16] = {};
    const std::uint8_t* la = base;
    wallet::Limite l;
    FausseBase() {
        Ecrire(base, 0x58, static_cast<const std::uint8_t*>(fiches));
        Ecrire(base, 0x60, std::uint16_t{3});
        Ecrire(fiches, 0, std::uint32_t{0x1111});
        Ecrire(fiches, 0x68, objets::kArgent);
        Ecrire(fiches, 0x68 + 0x48, static_cast<const std::uint8_t*>(places));
        Ecrire(fiches, 0x68 + 0x50, std::uint16_t{4});
        Place(0, 0xCE548CF5u, -1);
        Place(1, 0x81CC2559u, 85000);
        Place(2, wallet::kPlace, 20000);
        Place(3, 0xD7E2D44Au, 0);
        l.base = &la;
    }
    void Place(int k, std::uint32_t nom, std::int64_t max) {
        Ecrire(places, static_cast<std::size_t>(k) * 16, max);
        Ecrire(places, static_cast<std::size_t>(k) * 16 + 8, nom);
    }
    std::int64_t Max(int k) const {
        std::int64_t v = 0;
        std::memcpy(&v, places + static_cast<std::size_t>(k) * 16, 8);
        return v;
    }
    bool Autres() const { return Max(0) == -1 && Max(1) == 85000 && Max(3) == 0; }  // les autres maximums ne bougent jamais
};

void TestPortefeuille() {
    {
        FausseBase b;
        CHECK(wallet::Maximum(b.l) == 20000 && b.l.duJeu == 0);
        CHECK(wallet::Regler(b.l, false) == objets::kDeja && b.Max(2) == 20000);  // rien n'a ete enleve : rien a remettre
        CHECK(wallet::Regler(b.l, true) == objets::kFait && wallet::Maximum(b.l) == wallet::kSansLimite && b.l.duJeu == 20000 && b.Autres());
        CHECK(wallet::Regler(b.l, true) == objets::kDeja && b.l.duJeu == 20000);
        CHECK(wallet::Regler(b.l, false) == objets::kFait && b.Max(2) == 20000 && b.Autres());
        // le maximum du jeu, quel qu'il soit, est celui qui revient
        b.Place(2, wallet::kPlace, 35000);
        CHECK(wallet::Regler(b.l, true) == objets::kFait && wallet::Regler(b.l, false) == objets::kFait && b.Max(2) == 35000);
    }
    {  // deja enlevee avant nous : on remet les 20 000 $ lus dans la partie
        FausseBase b;
        b.Place(2, wallet::kPlace, wallet::kSansLimite);
        CHECK(wallet::Regler(b.l, true) == objets::kDeja && wallet::Regler(b.l, false) == objets::kFait && b.Max(2) == wallet::kDuJeu);
    }
    for (const std::int64_t aucune : {std::int64_t{-1}, std::int64_t{5'000'000'000}}) {  // le jeu n'en met pas la : on n'y touche pas
        FausseBase b;
        b.Place(2, wallet::kPlace, aucune);
        CHECK(wallet::Maximum(b.l) == objets::kMonnaieTotal);
        CHECK(wallet::Regler(b.l, true) == objets::kDeja && wallet::Regler(b.l, false) == objets::kDeja && b.Max(2) == aucune);
    }
    {  // la base n'est pas encore chargee, puis elle l'est
        FausseBase b;
        auto rien = [&] { return wallet::Maximum(b.l) == objets::kPasPret && wallet::Regler(b.l, true) == objets::kPasPret && wallet::Regler(b.l, false) == objets::kPasPret; };
        b.la = nullptr;
        CHECK(rien());
        b.la = reinterpret_cast<const std::uint8_t*>(std::uintptr_t{8});  // illisible
        CHECK(rien());
        b.la = b.base;
        Ecrire(b.base, 0x60, std::uint16_t{1});  // l'argent n'est pas encore dans la liste
        CHECK(rien());
        Ecrire(b.base, 0x60, std::uint16_t{3});
        Ecrire(b.fiches, 0x68 + 0x48, static_cast<const std::uint8_t*>(nullptr));  // sans table
        CHECK(rien());
        Ecrire(b.fiches, 0x68 + 0x48, static_cast<const std::uint8_t*>(b.places));
        Ecrire(b.fiches, 0x68 + 0x50, std::uint16_t{2});  // la table s'arrete avant cette place
        CHECK(rien() && b.Max(2) == 20000);
        Ecrire(b.fiches, 0x68 + 0x50, std::uint16_t{4});
        b.Place(3, wallet::kPlace, 7);  // deux fois la meme place : ce n'est pas la table lue
        CHECK(rien() && b.Max(2) == 20000 && b.Max(3) == 7);
        b.Place(3, 0xD7E2D44Au, 0);
        CHECK(wallet::Regler(b.l, true) == objets::kFait && b.Autres());
    }
    {  // la case refuse l'ecriture : on le dit, rien n'a change
        FausseBase b;
        auto* page = static_cast<std::uint8_t*>(VirtualAlloc(nullptr, 4096, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE));
        CHECK(page != nullptr);
        if (page) {
            std::memcpy(page, b.places, sizeof(b.places));
            Ecrire(b.fiches, 0x68 + 0x48, static_cast<const std::uint8_t*>(page));
            DWORD avant = 0;
            CHECK(VirtualProtect(page, 4096, PAGE_READONLY, &avant) != 0);
            CHECK(wallet::Regler(b.l, true) == objets::kPasEnvoye && wallet::Maximum(b.l) == 20000);
            VirtualFree(page, 0, MEM_RELEASE);
        }
    }
    wallet::Limite sans;  // le jeu differe : rien n'est branche
    CHECK(!sans && wallet::Maximum(sans) == objets::kAutreJeu && wallet::Regler(sans, true) == objets::kAutreJeu);
    // jamais plus que ce que ce noyau permet, ni que ce que les scripts du jeu savent compter ; un don d'un million y tient mille fois
    static_assert(wallet::kSansLimite <= objets::kMonnaieParDemande && 2 * wallet::kSansLimite < 0x7FFFFFFFll && wallet::kDuJeu == 20000);
    // le choix garde dans le fichier du menu
    auto choix = [](const char* t) { return wallet::ChoixSans(t, std::strlen(t)); };
    CHECK(choix("sans 1") && choix("sans 1\n") && choix("sans 1\r\n") && choix("sans 1\nsac C0000003 1015000\n"));
    CHECK(!choix("") && !choix("sans") && !choix("sans 0\n") && !choix("sans 12") && !choix("sac C0000003 1\nsans 1\n") && !choix("SANS 1"));
}

// Le sac d'armes d'un heros (hnh_sac.h) : ses limites lues, agrandies, remises ; rien n'est ecrit si une seule chose n'a pas la forme lue.
namespace sac = shvi::gta6::sac;
alignas(16) std::uint8_t g_sac[0x600];
std::uint32_t g_sacNumero = 0xC0000002u;
void TestSac(std::uint8_t* image, const objets::Calls& vrai, std::size_t taille) {
    const auto base = reinterpret_cast<std::uintptr_t>(image);
    std::uint32_t ou = 0;
    CHECK(!sac::Find(vrai, base, taille, &ou) && ou == sac::kSites[0].rva);
    for (const auto& s : sac::kSites) std::memcpy(image + s.rva, s.bytes, s.n);
    const sac::Acces a = sac::Find(vrai, base, taille, &ou);
    CHECK(a && ou == 0 && a.base == base && !sac::Find(objets::Calls{}, base, taille) && !sac::Find(vrai, 0, taille));
    for (const auto& s : sac::kSites)
        for (int k = 0; k < s.n; ++k) {
            image[s.rva + k] ^= 0x40;
            CHECK(!sac::Find(vrai, base, taille, &ou) && ou == s.rva);
            image[s.rva + k] ^= 0x40;
        }
    std::int32_t ecart = 0;
    std::memcpy(&ecart, image + 0xCDFDB4, 4);
    CHECK(0xCDFDB8 + ecart == static_cast<std::int32_t>(sac::kUsineOu));  // le constructeur copie bien ces 32 octets
    auto* const usine = reinterpret_cast<std::int32_t*>(image + sac::kUsineOu);
    CHECK(sac::Usine(a, true) == objets::kFait && !std::memcmp(usine, sac::kGrand, 32) && sac::Usine(a, true) == objets::kDeja);
    CHECK(sac::Usine(a, false) == objets::kFait && !std::memcmp(usine, sac::kUsine, 32) && sac::Usine({}, true) == objets::kAutreJeu);
    // un sac, celui que ce heros porte
    const std::uintptr_t methodes[2] = {0, reinterpret_cast<std::uintptr_t>(+[](void*) -> std::uint32_t { return g_sacNumero; })};
    std::memcpy(image + sac::kTableSac, methodes, sizeof(methodes));
    FauxJeu jeu;
    objets::Calls c = FauxObjets(jeu);
    c.debut = 0;
    c.fin = ~std::uintptr_t{0};
    c.inventaire = [](std::uint32_t n) -> void* { return n == 0x1234 ? g_sac : nullptr; };
    objets::PedRef lui;
    lui.lo = 0x1111;
    lui.hi = 0x2222;
    std::int32_t n[sac::kNombres] = {};
    const auto neuf = [&] {
        std::memset(g_sac, 0, sizeof(g_sac));
        g_sacNumero = 0xC0000002u;
        Ecrire(g_sac, 0, base + sac::kTableSac);
        Ecrire(g_sac, 0x190, base + sac::kTableArmes);
        Ecrire(g_sac, 0x198, reinterpret_cast<std::uintptr_t>(g_sac));
        std::memcpy(g_sac + 0x3C0, sac::kUsine, sizeof(sac::kUsine));
    };
    neuf();
    CHECK(sac::Regler(a, c, lui, sac::kLire, n) == objets::kFait && n[1] == 2 && n[2] == 2 && n[5] == 1 && !std::memcmp(g_sac + 0x3C0, sac::kUsine, sizeof(sac::kUsine)));
    CHECK(sac::Regler(a, c, lui, sac::kAgrandir, n) == objets::kFait && !std::memcmp(g_sac + 0x3C0, sac::kGrand, sizeof(sac::kGrand)) && n[1] == 50 && n[5] == 50);
    CHECK(sac::Regler(a, c, lui, sac::kAgrandir, n) == objets::kDeja && jeu.verrou == 0);
    CHECK(sac::Regler(a, c, lui, sac::kRemettre, n) == objets::kFait && !std::memcmp(g_sac + 0x3C0, sac::kUsine, sizeof(sac::kUsine)) && jeu.verrou == 0);
    CHECK(sac::Regler({}, c, lui, sac::kAgrandir, n) == objets::kAutreJeu && sac::Regler(a, c, lui, 3, n) == objets::kHorsBornes && sac::Regler(a, c, lui, -1, n) == objets::kHorsBornes);
    CHECK(sac::Regler(a, c, objets::PedRef{}, sac::kAgrandir, n) == objets::kPasDePersonnage);
    const auto rien = [&](std::int32_t code) {  // refuse, et pas un octet du sac n'a bouge
        std::uint8_t avant[sizeof(g_sac)];
        std::memcpy(avant, g_sac, sizeof(g_sac));
        CHECK(sac::Regler(a, c, lui, sac::kAgrandir, n) == code && !std::memcmp(avant, g_sac, sizeof(g_sac)) && jeu.verrou == 0);
        neuf();
    };
    for (const std::uint32_t mission : {0xC0000006u, 0xC0000007u, 0xC0000008u}) { g_sacNumero = mission; rien(objets::kSacPrete); }
    g_sacNumero = 0xD0000001u;
    rien(objets::kPasParIci);
    for (const int ou2 : {0x0, 0x190, 0x198}) { g_sac[ou2] ^= 0x10; rien(objets::kPasPret); }  // une autre sorte d'objet
    for (int k = 1; k < 9; ++k) { Ecrire(g_sac, 0x3C0 + 4 * static_cast<std::size_t>(k), std::int32_t{51}); rien(objets::kPasPret); }  // un nombre jamais vu la
    auto choix = [](const char* t) { return sac::ChoixGrand(t, std::strlen(t)); };
    CHECK(choix("actif 1\ntouches 84 89 66 1\nsac 1\npour 1\n") && choix("sac 1\r\n"));
    CHECK(!choix("") && !choix("actif 1\ntouches 84 89 66 1\n") && !choix("sac 0\n") && !choix("sac 12\n") && !choix("unsac 1\n") && !choix("sac 1"));
}

void TestReconnaitreLesObjets() {
    const std::size_t taille = 0xABB8000;
    auto* image = static_cast<std::uint8_t*>(VirtualAlloc(nullptr, taille, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE));
    CHECK(image != nullptr);
    if (!image) return;
    for (const auto& s : objets::kSites) std::memcpy(image + s.rva, s.bytes, s.n);
    const auto base = reinterpret_cast<std::uintptr_t>(image);
    std::uint32_t ou = 1, manque = 1;
    // sans les octets des deux groupes a part : l'argent du sac marche, eux n'existent pas
    const objets::Calls seul = objets::Find(objets::kBuild, base, taille, &ou, &manque);
    CHECK(seul && ou == 0 && manque && !seul.poserSur && !seul.butin && !seul.poche);
    for (const auto& s : objets::kSitesButin) std::memcpy(image + s.rva, s.bytes, s.n);
    for (const auto& s : objets::kSitesPoches) std::memcpy(image + s.rva, s.bytes, s.n);
    const objets::Calls c = objets::Find(objets::kBuild, base, taille, &ou, &manque);
    CHECK(c && ou == 0 && manque == 0 && c.debut == base && c.fin == base + taille);
    auto a = [&](auto p) { return static_cast<std::uint32_t>(reinterpret_cast<std::uintptr_t>(p) - base); };
    CHECK(a(c.ajouter) == 0x2EC47E0 && a(c.retirer) == 0x2ED70E0 && a(c.compter) == 0xB1EE10 && a(c.personne) == 0x526E340 && a(c.inventaire) == 0x4DD470);
    CHECK(a(c.trouver) == 0xB1ED80 && a(c.deblocTrouver) == 0x93E950 && a(c.deblocAppliquer) == 0x93E830 && a(c.prendre) == 0x4B40 && a(c.rendre) == 0x4D9DAB0);
    CHECK(a(c.verrou) == 0xAAD44E0 && a(c.aucun) == 0xAB3CD80 && a(c.base) == 0xABB75A0 && a(c.deblocages) == 0xA922F90);
    CHECK(a(c.poserSur) == 0x2080C90 && a(c.butin) == 0x4FA4E80 && a(c.poche) == 0xB1EF00);
    auto un = [&](const objets::Site& s, bool butin) {  // un octet different : ce groupe seul disparait
        for (int k = 0; k < s.n; ++k) {
            image[s.rva + k] ^= 0x40;
            manque = 0;
            const objets::Calls d = objets::Find(objets::kBuild, base, taille, &ou, &manque);
            CHECK(d && ou == 0 && manque == s.rva && !d.poserSur == butin && !d.butin == butin && !d.poche == !butin);
            image[s.rva + k] ^= 0x40;
        }
    };
    for (const auto& s : objets::kSitesButin) un(s, true);
    for (const auto& s : objets::kSitesPoches) un(s, false);
    CHECK(!objets::Find(objets::kBuild + 1, base, taille) && !objets::Find(objets::kBuild, 0, taille));
    CHECK(!objets::Find(objets::kBuild, base, objets::kBase + 4) && objets::Find(objets::kBuild, base, objets::kBase + 8));  // la derniere adresse tient tout juste
    for (const auto& s : objets::kSites)
        for (int k = 0; k < s.n; ++k) {
            image[s.rva + k] ^= 0x40;
            ou = 0;
            CHECK(!objets::Find(objets::kBuild, base, taille, &ou) && ou == s.rva);
            image[s.rva + k] ^= 0x40;
        }
    CHECK(objets::Find(objets::kBuild, base, taille));
    // la limite du portefeuille a trois endroits a elle : un octet different, et elle seule manque
    CHECK(!wallet::Find(c, base, taille, &ou) && ou == wallet::kSites[0].rva);
    for (const auto& s : wallet::kSites) std::memcpy(image + s.rva, s.bytes, s.n);
    const wallet::Limite limite = wallet::Find(c, base, taille, &ou);
    CHECK(limite && ou == 0 && limite.base == c.base && limite.duJeu == 0 && !wallet::Find(objets::Calls{}, base, taille) && !wallet::Find(c, 0, taille));
    for (const auto& s : wallet::kSites)
        for (int k = 0; k < s.n; ++k) {
            image[s.rva + k] ^= 0x40;
            CHECK(!wallet::Find(c, base, taille, &ou) && ou == s.rva && objets::Find(objets::kBuild, base, taille));
            image[s.rva + k] ^= 0x40;
        }
    TestSac(image, c, taille);
    // les adresses des donnees, telles que ces fonctions les calculent (fin : ou se termine l'instruction qui la porte)
    auto vise = [](std::uint32_t rva, int fin) {
        std::int32_t d = 0;
        for (const auto& s : objets::kSites) if (s.rva == rva) std::memcpy(&d, s.bytes + fin - 4, 4);
        return rva + static_cast<std::uint32_t>(fin) + static_cast<std::uint32_t>(d);
    };
    CHECK(vise(objets::kAjouterFin, 13) == objets::kAucun);
    CHECK(vise(objets::kConnu, 13) == objets::kBase && vise(objets::kConnu, 18) == objets::kTrouver);
    CHECK(vise(objets::kDebloque, 13) == objets::kDeblocages);
    CHECK(vise(objets::kDemandeur, 22) == objets::kVerrou && vise(objets::kDemandeur, 30) == objets::kPrendre);
    CHECK(vise(objets::kDeblocTrouver, 24) == objets::kPrendre);
    CHECK(vise(objets::kSacNumero, 21) == objets::kSacDeMission);
    // la fin de 0x93E830 revient a la suite de la meme fonction ; le depouillement et la liste du butin lisent bien la meme fiche
    auto appelle = [](const auto& sites, std::uint32_t rva, int fin) {
        std::int32_t d = 0;
        for (const auto& s : sites) if (s.rva == rva) std::memcpy(&d, s.bytes + fin - 4, 4);
        return rva + static_cast<std::uint32_t>(fin) + static_cast<std::uint32_t>(d);
    };
    CHECK(vise(objets::kDeblocCreer, 19) == objets::kDeblocAppliquer + 0x4C);
    CHECK(appelle(objets::kSitesButin, 0x333CB04, 7) == objets::kButin && appelle(objets::kSitesButin, 0xB4940C, 5) == objets::kButin);
    CHECK(appelle(objets::kSitesPoches, 0xB7CA15, 16) == objets::kPoche && appelle(objets::kSitesPoches, 0xB7C9C5, 16) == objets::kPoche &&
          appelle(objets::kSitesPoches, 0xB7C94B, 19) == objets::kPoche && appelle(objets::kSitesPoches, 0xB7C94B, 41) == objets::kPoche &&
          appelle(objets::kSitesPoches, 0xB7CADF, 19) == objets::kPoche);
    // les cinq poches, telles que le total du jeu les nomme
    std::vector<std::uint32_t> nommees;
    for (const auto& s : objets::kSitesPoches)
        for (int k = 0; k + 6 <= s.n; ++k)
            if (s.bytes[k] == 0x41 && s.bytes[k + 1] == 0xB8) nommees.push_back(Mot(s.bytes, k + 2));
    CHECK(nommees == std::vector<std::uint32_t>(std::begin(objets::kPoches), std::end(objets::kPoches)));
    VirtualFree(image, 0, MEM_RELEASE);
}

struct Vu { std::string texte; int fois = 0; };
void Panneau(const char* t, std::uint32_t n, void* user) {
    auto* v = static_cast<Vu*>(user);
    v->texte.assign(t, n);
    ++v->fois;
}

void TestMoteur() {
    using namespace shvi;
    Vu vu;
    hnh::Panel("avant");  // personne : rien
    CHECK(!hnh::Present());
    hnh::Host h{sizeof(hnh::Host), hnh::kFenetre, Panneau, &vu};
    char o[hnh::kOrdre];
    hnh::Order("1\touvre", 7);  // personne : pas garde
    CHECK(!hnh::Fenetre() && hnh::NextOrder(o, sizeof(o)) == 0);
    CHECK(hnh::SetHost(nullptr) == SHVI_E_INVALID_ARG);
    hnh::Host sans = h;
    sans.panel = nullptr;
    CHECK(hnh::SetHost(&sans) == SHVI_E_INVALID_ARG);
    hnh::Host petit = h;
    petit.struct_size = 16;
    CHECK(hnh::SetHost(&petit) == SHVI_E_ABI_MISMATCH);
    for (std::uint32_t version : {0u, 3u}) {
        hnh::Host autre = h;
        autre.version = version;
        CHECK(hnh::SetHost(&autre) == SHVI_E_ABI_MISMATCH && !hnh::Present());
    }
    CHECK(hnh::SetHost(&h) == SHVI_OK && hnh::Present() && hnh::Fenetre());
    CHECK(hnh::SetHost(&h) == SHVI_E_INVALID_ARG);  // une seule fois
    hnh::Panel("T\tMODS SOLO\n");
    CHECK(vu.fois == 1 && vu.texte == "T\tMODS SOLO\n");
    hnh::Panel(nullptr);
    CHECK(vu.fois == 2 && vu.texte.empty());
    // Les ordres : dans l'ordre, une fois chacun, jamais plus grands que la place, et les derniers quand il y en a trop.
    hnh::Order("1\touvre reste", 7);
    hnh::Order("2\tagir\tplayer.heal", 19);
    CHECK(hnh::NextOrder(o, sizeof(o)) == 7 && std::string(o) == "1\touvre");
    CHECK(hnh::NextOrder(o, 7) == 6 && std::string(o) == "2\tagir");
    CHECK(hnh::NextOrder(o, sizeof(o)) == 0 && !o[0]);
    hnh::Order(nullptr, 7);
    hnh::Order("", 0);
    hnh::Order(std::string(5000, 'a').c_str(), 5000);
    CHECK(hnh::NextOrder(o, sizeof(o)) == 0 && hnh::NextOrder(nullptr, 9) == 0 && hnh::NextOrder(o, 0) == 0);
    for (int k = 0; k < 300; ++k) {
        const std::string t = std::to_string(k);
        hnh::Order(t.c_str(), static_cast<std::uint32_t>(t.size()));
    }
    CHECK(hnh::NextOrder(o, sizeof(o)) == 2 && std::string(o) == "44");
    int reste = 0;
    while (hnh::NextOrder(o, sizeof(o))) ++reste;
    CHECK(reste == 255 && std::string(o).empty());
}

// ------------------------------------------------------------------ le verrou des scripts
// Le verrou du jeu en petit : la meme forme que 0xAAD44E0, avec de vrais fils. Celui qui le tient le reprend sans attendre, les autres
// attendent : ici un temps compte, pour que l'essai se termine ; dans le jeu, sans fin.
namespace faux {

namespace verrou = shvi::gta6::verrou;
constexpr std::uint64_t kLibre = 0xFFFFFFFF00000000ull;
constexpr std::uint32_t kPersonne = 0xFFFFFFFFu;
alignas(16) std::uint8_t g_verrouDuJeu[0x30];
alignas(16) thread_local std::uint8_t t_tls[0x1600];
alignas(16) std::uint8_t g_fils[3][0x120];  // trois fils de script : celui du menu, un autre, un que personne ne connait
int g_passages = 0;

template <class T>
T& Case(void* p, std::size_t ou) { return *reinterpret_cast<T*>(static_cast<std::uint8_t*>(p) + ou); }
void NouveauFil() {
    std::memset(t_tls, 0, sizeof(t_tls));
    Case<std::uint32_t>(t_tls, verrou::kNumeroDuFil) = kPersonne;
    Case<std::uint32_t>(t_tls, verrou::kTas) = 4;
}
std::uintptr_t Tls() { return reinterpret_cast<std::uintptr_t>(t_tls); }
std::uintptr_t Fil(int k) { return reinterpret_cast<std::uintptr_t>(g_fils[k]); }
std::uint32_t Fois() { return Case<std::uint32_t>(g_verrouDuJeu, verrou::kFois); }

bool Prendre(DWORD ms = 5000) {
    std::uint32_t& moi = Case<std::uint32_t>(t_tls, verrou::kNumeroDuFil);
    if (moi == kPersonne) moi = GetCurrentThreadId();
    auto* mot = reinterpret_cast<volatile LONG64*>(g_verrouDuJeu);
    if (static_cast<std::uint64_t>(*mot) >> 32 == moi) {
        ++Case<std::uint32_t>(g_verrouDuJeu, verrou::kFois);
        return true;
    }
    const auto libre = static_cast<LONG64>(kLibre), a_moi = static_cast<LONG64>((std::uint64_t{moi} << 32) | 1);
    for (const ULONGLONG fin = GetTickCount64() + ms; InterlockedCompareExchange64(mot, a_moi, libre) != libre; Sleep(1))
        if (GetTickCount64() >= fin) return false;
    Case<std::uint32_t>(g_verrouDuJeu, verrou::kFois) = 1;
    return true;
}
void Rendre(void* v) {
    CHECK(v == g_verrouDuJeu && Fois() > 0);
    if (--Case<std::uint32_t>(v, verrou::kFois) == 0) InterlockedExchange64(static_cast<volatile LONG64*>(v), static_cast<LONG64>(kLibre));
}
// Le premier script qu'un autre fil de travail execute : passe-t-il ?
bool UnAutrePasse() {
    bool pris = false;
    std::thread([&pris] {
        NouveauFil();
        pris = Prendre(150);
        if (pris) Rendre(g_verrouDuJeu);
    }).join();
    return pris;
}

using Ctx = shvi::rage::NativeCallContext;
void Planter() { *reinterpret_cast<volatile int*>(8) = 1; }
void Bonne(Ctx* c) {
    Prendre();
    ++g_passages;
    Case<std::uint64_t>(t_tls, verrou::kFilDeScript) = Fil(1);  // elle le garde : ce n'est pas a nous de le lui reprendre
    Rendre(g_verrouDuJeu);
    const std::uint64_t sept = 7;
    std::memcpy(c->ret, &sept, 8);
}
// Elle tient le verrou, a change de fil de script, de tas, de pile et de calcul, puis plante.
void Mauvaise(Ctx* c) {
    Prendre();
    ++g_passages;
    std::memset(c->ret, 0x55, 8);
    Case<std::uint64_t>(t_tls, verrou::kFilDeScript) = Fil(1);
    Case<std::uint32_t>(t_tls, verrou::kTas) = 2;
    Case<std::uint64_t>(t_tls, verrou::kTasOu) = 0x1234;
    Case<std::uint16_t>(g_fils[0], verrou::kEtat) = 0x0302;
    for (const std::size_t ou : {verrou::kCadre, verrou::kFond, verrou::kLocaux, verrou::kSommet}) Case<std::uint64_t>(g_fils[0], ou) += 0x38;
    ++Case<std::uint32_t>(g_fils[0], verrou::kAppels);
    _mm_setcsr(_mm_getcsr() | 0x6000);
    __writeeflags(__readeflags() | 0x400);
    Planter();
}
void MauvaiseDeuxFois(Ctx*) { Prendre(); Prendre(); Planter(); }
void MauvaiseQuiRend(Ctx*) {
    Prendre();
    __try { Planter(); } __finally { Rendre(g_verrouDuJeu); }
}
void MauvaiseSansVerrou(Ctx*) { Planter(); }
void MauvaiseAilleurs(Ctx*) {
    Prendre();
    Case<std::uint64_t>(t_tls, verrou::kFilDeScript) = Fil(2);
    Case<std::uint32_t>(t_tls, verrou::kTasPrises + 4) = 1;
    Planter();
}
#pragma warning(push)
#pragma warning(disable : 4717)  // sans fin, expres
int Sans(volatile int* n) {
    volatile int place[512];
    place[0] = *n + 1;
    return Sans(&place[0]) + place[1];
}
#pragma warning(pop)
void SansFin(Ctx*) {
    volatile int n = 0;
    Prendre();
    n = Sans(&n);
}

verrou::Acces g_garde;
shvi::CallGuard Garde() {
    static_assert(sizeof(verrou::Etat) <= shvi::CallGuard::kMots * sizeof(std::uint64_t));
    return {[](std::uint64_t* m) { verrou::Noter(g_garde, reinterpret_cast<verrou::Etat*>(m)); },
            [](const std::uint64_t* m) { return verrou::Remettre(g_garde, reinterpret_cast<const verrou::Etat*>(m)); }};
}
shvi::Invoker Appels() {
    return shvi::Invoker([](std::uint64_t h) -> shvi::rage::NativeHandler {
        constexpr shvi::rage::NativeHandler l[] = {nullptr, Bonne, Mauvaise, MauvaiseDeuxFois, MauvaiseQuiRend, MauvaiseSansVerrou, MauvaiseAilleurs, SansFin};
        return h < std::size(l) ? l[h] : nullptr;
    });
}
void Depart() {
    const std::uint64_t libre = kLibre;
    std::memset(g_verrouDuJeu, 0, sizeof(g_verrouDuJeu));
    std::memcpy(g_verrouDuJeu, &libre, 8);
    std::memset(g_fils, 0, sizeof(g_fils));
    for (auto& f : g_fils) {
        Case<std::uint8_t>(f, verrou::kEtat) = 1;
        for (const std::size_t ou : {verrou::kCadre, verrou::kFond, verrou::kLocaux, verrou::kSommet}) Case<std::uint64_t>(f, ou) = 0x10000 + ou;
        Case<std::uint32_t>(f, verrou::kAppels) = 3;
    }
    NouveauFil();
    g_garde = {g_verrouDuJeu, Rendre, Tls, [] { return Fil(0); }};
}

}  // namespace faux

void TestVerrou() {
    using namespace faux;
    // Sans la garde, l'essai voit bien le defaut : la faute est rattrapee, et l'autre fil attend pour toujours.
    {
        Depart();
        shvi::Invoker inv = Appels();
        CHECK(UnAutrePasse());
        CHECK(inv.Invoke<int>(3) == 0 && inv.LastCallFailed() && Fois() == 2 && !UnAutrePasse());
        CHECK(inv.Invoke<int>(1) == 7);  // le menu, lui, continue : c'est son fil qui tient le verrou
    }
    // Avec la garde : tout est remis, et l'autre fil passe aussitot.
    Depart();
    shvi::Invoker inv = Appels();
    inv.SetGuard(Garde());
    const std::uint32_t fautes = shvi::g_fautes;
    std::uint8_t avant[sizeof(g_fils)], tls[0x30];
    std::memcpy(avant, g_fils, sizeof(avant));
    std::memcpy(tls, t_tls + verrou::kTas, sizeof(tls));
    const unsigned calcul = _mm_getcsr();
    const int passages = g_passages;
    CHECK(inv.Invoke<std::uint64_t>(2) == 0 && inv.LastCallFailed() && inv.FaultCount() == 1 && shvi::g_fautes == fautes + 1);
    CHECK(Fois() == 0 && UnAutrePasse());
    CHECK(std::memcmp(avant, g_fils, sizeof(avant)) == 0 && std::memcmp(tls, t_tls + verrou::kTas, sizeof(tls)) == 0);
    CHECK((_mm_getcsr() & 0xFFC0u) == (calcul & 0xFFC0u) && !(__readeflags() & 0x400));
    CHECK(inv.LastRestored() == (1u | verrou::kFilRemis | verrou::kFilInconnu | verrou::kTasRemis | verrou::kPileRemise));
    // Elle n'est plus appelee, et le menu l'apprend ; les autres marchent.
    CHECK(g_passages == passages + 1 && inv.Stopped(2) && !inv.HasMapped(2) && !inv.Stopped(1) && inv.HasMapped(1));
    CHECK(inv.Invoke<std::uint64_t>(2) == 0 && inv.LastCallFailed() && g_passages == passages + 1 && inv.FaultCount() == 1);
    CHECK(inv.Invoke<int>(1) == 7 && !inv.LastCallFailed() && Case<std::uint64_t>(t_tls, verrou::kFilDeScript) == Fil(1));
    // Ce que le jeu tenait avant l'appel, il le tient encore ; ce qui a ete pris en plus est rendu.
    Depart();
    CHECK(Prendre() && inv.Invoke<int>(3) == 0 && (inv.LastRestored() & 0xFFFF) == 2 && Fois() == 1 && !UnAutrePasse());
    Rendre(g_verrouDuJeu);
    CHECK(UnAutrePasse());
    // Rendu en route par la fonction, ou jamais pris : rien de trop. Tenu par un autre fil : on n'y touche pas.
    CHECK(inv.Invoke<int>(4) == 0 && inv.LastRestored() == 0 && Fois() == 0 && UnAutrePasse());
    const std::uint64_t autre = (0x12345678ull << 32) | 1;
    std::memcpy(g_verrouDuJeu, &autre, 8);
    Case<std::uint32_t>(g_verrouDuJeu, verrou::kFois) = 3;
    CHECK(inv.Invoke<int>(5) == 0 && inv.LastRestored() == 0 && Fois() == 3 && std::memcmp(g_verrouDuJeu, &autre, 8) == 0);
    // Un fil de script que personne ne connait, et le verrou d'un tas : remis ou laisses, mais dits.
    Depart();
    CHECK(inv.Invoke<int>(6) == 0 && inv.LastRestored() == (1u | verrou::kFilRemis | verrou::kFilInconnu | verrou::kTasBouge) && UnAutrePasse());
    CHECK(Case<std::uint64_t>(t_tls, verrou::kFilDeScript) == 0 && Case<std::uint32_t>(t_tls, verrou::kTasPrises + 4) == 1);
    // La pile epuisee : rattrapee, et la suivante aussi. (Sur un petit fil a part.)
    Depart();
    int rattrapees = 0;
    std::thread([&] {
        NouveauFil();
        for (int k = 0; k < 2; ++k) {
            shvi::Invoker neuf = Appels();
            neuf.SetGuard(Garde());
            if (neuf.Invoke<int>(7) == 0 && neuf.FaultCount() == 1 && Fois() == 0) ++rattrapees;
        }
    }).join();
    CHECK(rattrapees == 2 && UnAutrePasse());
    // Le garde-fou « hors ligne » pose ses questions sans passer par la : une faute ne le fait pas taire.
    const int encore = g_passages;
    CHECK(inv.InvokeUnchecked<std::uint64_t>(2) == 0 && g_passages == encore + 1 && Fois() == 0);
    // Rien a noter (pas de bloc du jeu, ou illisible) : comme avant, sans planter.
    Depart();
    for (std::uintptr_t (*rien)() : {+[]() -> std::uintptr_t { return 0; }, +[]() -> std::uintptr_t { return 0x10; }}) {
        g_garde.tls = rien;
        shvi::Invoker neuf = Appels();
        neuf.SetGuard(Garde());
        CHECK(neuf.Invoke<int>(1) == 7 && neuf.Invoke<int>(5) == 0 && neuf.LastRestored() == 0);
    }
    shvi::Invoker demi = Appels();
    demi.SetGuard({Garde().note, nullptr});  // une moitie de garde n'en est pas une
    CHECK(demi.Invoke<int>(5) == 0 && demi.LastRestored() == 0);
}

#include "hnh_buckme_noyau_tests.hpp"

void TestReconnaitreLeVerrou() {
    namespace verrou = shvi::gta6::verrou;
    const std::size_t taille = 0x3E00000;
    auto* image = static_cast<std::uint8_t*>(VirtualAlloc(nullptr, taille, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE));
    CHECK(image != nullptr);
    if (!image) return;
    for (const auto& s : verrou::kSites) std::memcpy(image + s.rva, s.octets, s.n);
    const auto base = reinterpret_cast<std::uintptr_t>(image);
    std::uint32_t ou = 1;
    CHECK(verrou::Reconnu(base, taille, &ou) && ou == 0 && !verrou::Reconnu(base, 0x3DE2054, &ou) && ou == 0x3DE2054);
    for (const auto& s : verrou::kSites)
        for (int k = 0; k < s.n; ++k) {
            image[s.rva + k] ^= 0x40;
            CHECK(!verrou::Reconnu(base, taille, &ou) && ou == s.rva);
            image[s.rva + k] ^= 0x40;
        }
    CHECK(verrou::Reconnu(base, taille));
    // les decalages, tels que les instructions les portent
    const auto lu = [&](int site, int a) { std::uint32_t v; std::memcpy(&v, verrou::kSites[site].octets + a, 4); return v; };
    CHECK(lu(0, 8) == verrou::kNumeroDuFil && lu(2, 6) == verrou::kFilDeScript && lu(2, 13) == verrou::kFilDeScript && lu(3, 3) == verrou::kFilDeScript);
    CHECK(lu(3, 14) == verrou::kSommet && lu(4, 2) == verrou::kTas && lu(5, 3) == verrou::kTasOu);
    CHECK(verrou::kSites[1].octets[2] == verrou::kAppels && verrou::kSites[1].octets[6] == verrou::kCadre && verrou::kSites[3].octets[10] == verrou::kFond);
    VirtualFree(image, 0, MEM_RELEASE);
}

}  // namespace

#include "hnh_online_pantins_tests.hpp"  // les autres joueurs en ligne : passe avant main, ses echecs comptent ici
#include "hnh_online_vehicules_tests.hpp"
#include "hnh_online_combat_tests.hpp"
int main() {
    TestDemande();
    TestReconnaitreLeJeu();
    TestTenue();
    TestPourquoiNon();
    TestReconnaitreLaTenue();
    TestObjets();
    TestArgentSurUnePersonne();
    TestDeblocages();
    TestReconnaitreLesObjets();
    TestPortefeuille();
    TestBuckme();
    TestReconnaitreBuckme();
    TestMoteur();
    TestVerrou();
    TestReconnaitreLeVerrou();
    std::printf("hnh tests: %d checks, %d failed\n", g_checks, g_fail);
    return g_fail ? 1 : 0;
}
