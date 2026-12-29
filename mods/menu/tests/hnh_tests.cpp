// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : le don d'objet et l'entree du moteur, hors du jeu. Une image de jeu en petit porte les octets attendus ; les
// fonctions du jeu sont remplacees par des fausses qui notent ce qu'on leur donne.
#include "core/hnh_host.h"
#include "games/gta6/hnh_items.h"
#include "games/gta6/hnh_objets.h"
#include "games/gta6/hnh_tenue.h"
#include "shvi/shvi.h"

#include <windows.h>

#include <cstdio>
#include <cstring>
#include <map>
#include <string>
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
    CHECK(tenue::Prete(c, 0x20001) == tenue::kOui && g_suite == "()?" && tenue::Prete(c, 0x30001) == tenue::kNon);
    CHECK(tenue::Poser(c, ped, 0x20001) == tenue::kOui && tenue::Poser(c, tenue::PedRef{}, 0x20001) == tenue::kNon);
    g_non = true;
    CHECK(tenue::Charger(c, 0x20001) == tenue::kNon && tenue::Poser(c, ped, 0x20001) == tenue::kNon);
    g_non = false;
    CHECK(tenue::Charger(tenue::Calls{}, 1) == tenue::kAbsent && tenue::Prete(tenue::Calls{}, 1) == tenue::kAbsent && tenue::Poser(tenue::Calls{}, ped, 1) == tenue::kAbsent);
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
    VirtualFree(image, 0, MEM_RELEASE);
}

// ------------------------------------------------------------------ l'argent, les objets, les deblocages (hnh_objets.h)
namespace objets = shvi::gta6::objets;

// Un jeu en petit : une base d'objets rangee comme la sienne, un sac, une table de deblocages. Les fausses fonctions notent
// l'ordre et ce qu'on leur donne : ( prendre, ) rendre, a ajouter, r retirer, d appliquer un deblocage, p poser sur une personne.
struct FauxJeu {
    static constexpr std::uint32_t kPistolet = 0x743D4F54, kArme = 0x5875B5DC, kCloneur = 0x80718941, kGilet = 0x111, kCrochet = 0xEE916660;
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
        const std::uint32_t lignes[5][2] = {{kGilet, objets::kSorteProtection}, {kArme, 0xE68A4A98}, {kPistolet, objets::kSorteMunitions},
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
    CHECK(fait(FauxJeu::kCloneur, Geste::kAjouter, 1) == objets::kFait && fait(FauxJeu::kGilet, Geste::kAjouter, 1) == objets::kFait);  // un outil connu, un gilet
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
        CHECK(fait(FauxJeu::kGilet, Geste::kAjouter, 1) == objets::kSacPrete && j.suite == "()");
    }
    for (const std::uint32_t sac : {0xC0000005u, 0xC0000009u, 6u, 0u, 0xC0000001u}) {
        j.numero = sac;
        CHECK(fait(FauxJeu::kGilet, Geste::kAjouter, 1) == objets::kFait && b.sac == sac);
    }
    // une fonction qui n'est pas dans le programme charge n'est jamais appelee : le numero reste a 0
    objets::Calls ailleurs = c;
    ailleurs.debut = 1;
    ailleurs.fin = 0x100;
    const int lus = j.numerosLus;
    CHECK(objets::Changer(ailleurs, Joueur(), FauxJeu::kGilet, Geste::kAjouter, 1, &b) == objets::kFait && b.sac == 0 && j.numerosLus == lus);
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
    CHECK(objets::Lister(c, 0, l, 2) == 5 && l[0] == FauxJeu::kGilet && l[1] == FauxJeu::kArme && l[2] == 0);  // compte tout, n'ecrit pas trop loin
    CHECK(objets::Lister(c, objets::kSorteProtection, l, 8) == 1 && l[0] == FauxJeu::kGilet && objets::Lister(c, 0x77, l, 8) == 0);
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

}  // namespace

int main() {
    TestDemande();
    TestReconnaitreLeJeu();
    TestTenue();
    TestReconnaitreLaTenue();
    TestObjets();
    TestArgentSurUnePersonne();
    TestDeblocages();
    TestReconnaitreLesObjets();
    TestMoteur();
    std::printf("hnh tests: %d checks, %d failed\n", g_checks, g_fail);
    return g_fail ? 1 : 0;
}
