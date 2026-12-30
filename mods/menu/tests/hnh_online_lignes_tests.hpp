// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : les lignes entre le jeu et hnh_online.dll (samples/trainer/hnh_online_lignes.hpp). Surtout les refus : ce qui arrive vient d'un autre PC.
#pragma once
#include "../samples/trainer/hnh_online_lignes.hpp"

#include <string>

namespace lig {

using namespace hnh_online::lignes;

bool Lue(const std::string& s) {
    Ligne l;
    l.module = "avant";
    const bool oui = Lire(s, l);
    if (!oui) CHECK(l.module.empty() && l.k.empty() && l.champs.empty());  // jetee entiere : il n'en reste pas la moitie
    return oui;
}

// Les exemples du contrat et de l'en-tete, lus comme ils sont ecrits.
void Bonnes() {
    Ligne l;
    CHECK(Lire("mission\tobjectif\ttexte=\"Rejoins le pont\tx=-120.5\ty=3e2\trayon=12\ta_verifier=false", l));
    double x = 0, y = 0;
    std::int64_t r = 0;
    CHECK(l.Est("mission", "objectif") && l.Texte("texte") == "Rejoins le pont" && l.Nombre("x", x) && x == -120.5 && l.Nombre("y", y) && y == 300.0);
    CHECK(l.Entier("rayon", r) && r == 12 && !l.Oui("a_verifier", true) && l.champs.size() == 5);
    CHECK(!l.Entier("x", r) && r == 12 && !l.Nombre("texte", x) && l.Texte("rayon").empty() && l.Oui("absent", true) && !l.Oui("rayon"));  // un autre genre : comme absent
    std::uint32_t p = 7;
    CHECK(!l.Compte("rayon", 11, p) && p == 7 && l.Compte("rayon", 12, p) && p == 12);
    CHECK(Lire("etat\tneuf", l) && l.Est("etat", "neuf") && l.champs.empty());
    CHECK(Lire("chat\tdit\tplace=0\ttexte=\"tabulation \\t, retour \\n\\r, barre \\\\, egal =, guillemet \" et été", l));
    CHECK(l.Texte("texte") == "tabulation \t, retour \n\r, barre \\, egal =, guillemet \" et été");
    CHECK(Lire("a\tb\tvide=\"\tgrand=18446744073709551615\tneg=-7", l) && l.Cherche("vide") && l.Texte("vide").empty());
    CHECK(!l.Entier("grand", r) && l.Nombre("grand", x) && x > 1.8e19 && l.Entier("neg", r) && r == -7 && !l.Compte("neg", 9, p));
}

void Refusees() {
    for (const char* s : {"", "\t", "chat", "chat\t", "\tdit", "ch at\tdit", "chat\tdit\t", "chat\tdit\ttexte", "chat\tdit\t=1", "chat\tdit\ta=", "chat\tdit\ta=vrai", "chat\tdit\ta=1\ta=2",
                          "chat\tdit\tk=\"autre", "chat\tdit\tt=\"fin\\", "chat\tdit\tt=\"\\u0041", "chat\tdit\tt=\"\\\"", "chat\tdit\ta=1\t", "é\tdit"})
        if (Lue(s)) {
            CHECK(!"une ligne fausse est lue");
            std::printf("  lignes : « %s » est passee\n", s);
        }
    for (const char* v : {"+1", ".5", "1.", "01", "-", "-01", "1e", "1e+", "nan", "inf", "0x10", "1 ", " 1", "1,5", "--1", "True", "null", "[1]", "{}"})
        if (Lue(std::string("a\tb\tc=") + v)) {
            CHECK(!"un nombre faux est lu");
            std::printf("  lignes : « %s » est passe\n", v);
        }
    for (const char* v : {"0", "-0", "1.50", "1e5", "1E-5", "-12.25e+3", "true", "false"}) CHECK(Lue(std::string("a\tb\tc=") + v));
    // Un zero au milieu, une lettre cassee, une demi-paire, une forme trop longue : jamais dans la fenetre.
    CHECK(!Lue(std::string("a\tb\tc=\"x\0y", 10)) && !Lue(std::string("a\tb\tc=1\0", 8)) && !Lue(std::string("a\0\tb", 4)));
    for (const char* v : {"\x80", "\xC3", "\xC0\xAF", "\xE0\x80\x80", "\xED\xA0\x80", "\xF4\x90\x80\x80", "\xF8\x88\x80\x80\x80", "bon\xFF"}) CHECK(!Lue(std::string("a\tb\tc=\"") + v));
    // Les tailles : a la limite, oui ; un octet de plus, non.
    const std::string debut = "a\tb\tc=\"";
    CHECK(Lue(debut + std::string(kLigneMax - debut.size(), 'x')) && !Lue(debut + std::string(kLigneMax + 1 - debut.size(), 'x')));
    CHECK(Lue(std::string(kNomMax, 'm') + "\tb") && !Lue(std::string(kNomMax + 1, 'm') + "\tb") && !Lue("a\t" + std::string(kNomMax + 1, 'm')));
    std::string beaucoup = "a\tb";
    for (std::size_t k = 0; k < kChampsMax; ++k) beaucoup += "\tc" + std::to_string(k) + "=1";
    CHECK(Lue(beaucoup) && !Lue(beaucoup + "\tencore=1"));
    // N'importe quels octets : jamais un debordement, jamais une moitie de ligne.
    std::uint32_t g = 20261230;
    const auto hasard = [&](std::uint32_t n) { g = g * 1664525u + 1013904223u; return (g >> 8) % n; };
    int lues = 0;
    for (int tour = 0; tour < 20000; ++tour) {
        std::string s = "chat\tdit\ttexte=\"Bonjour \\n toi\tplace=3\toui=true\tn=-1.5e3";
        for (std::uint32_t k = hasard(4) + 1; k; --k) {
            const std::size_t ou = hasard(static_cast<std::uint32_t>(s.size()));
            if (hasard(3)) s[ou] = "\t=\"\\\0kn1.-e+\x80\xC3 "[hasard(16)];
            else s.erase(ou, hasard(9));
            if (s.empty()) s = "x";
        }
        lues += Lue(s);
    }
    CHECK(lues > 100 && lues < 19000);
}

// Ce que le jeu ecrit se relit pareil, et ce qui n'est pas bon ne part pas.
void Ecrites() {
    CHECK(Ecrire("chat", "dire").Texte("texte", "On y va \t« là »\\ \n").Oui("groupe", false).Dite() == "chat\tdire\ttexte=\"On y va \\t« là »\\\\ \\n\tgroupe=false");
    CHECK(Ecrire("joueur", "sortir").Entier("place", 2).Texte("texte", "").Dite() == "joueur\tsortir\tplace=2\ttexte=\"");
    Ligne l;
    double x = 0;
    for (const double v : {0.0, -0.25, 1234567.875, 1e-7, 1e21, -9.75e-300}) CHECK(Lire(Ecrire("a", "b").Nombre("x", v).Dite(), l) && l.Nombre("x", x) && x == v);
    CHECK(Lire(Ecrire("a", "b").Entier("x", INT64_MIN).Dite(), l) && l.champs[0].valeur == "-9223372036854775808");
    CHECK(Ecrire("a", "b").Nombre("x", std::nan("")).Dite().empty() && Ecrire("a", "b").Nombre("x", HUGE_VAL).Dite().empty());
    CHECK(Ecrire("", "b").Dite().empty() && Ecrire("a", "b c").Dite().empty() && Ecrire("a", "b").Oui("c d", true).Dite().empty() && Ecrire("a", "b").Oui("k", true).Dite().empty());
    CHECK(Ecrire("a", "b").Oui("c", true).Entier("c", 1).Dite().empty() && Ecrire("a", "b").Texte("c", "\xFF").Oui("d", true).Dite().empty());
    CHECK(Ecrire("a", "b").Texte("c", std::string("x\0y", 3)).Dite().empty());
    CHECK(!Ecrire("a", "b").Texte("c", "\tc=1").Entier("d", 1).Dite().empty());  // un texte qui ressemble a un champ n'en est pas un
    CHECK(!Ecrire("a", "b").Texte("c", std::string(kLigneMax - 7, 'x')).Dite().empty() && Ecrire("a", "b").Texte("c", std::string(kLigneMax - 6, 'x')).Dite().empty());
    CHECK(Ecrire("a", "b").Texte("c", std::string(kLigneMax / 2, '\\')).Dite().empty());  // les echappements comptent
}

// Ce qui se montre : une seule rangee, rien d'invisible, jamais une lettre coupee.
void Montrees() {
    CHECK(Montrable("Léa", 24) == "Léa" && Montrable("", 5).empty());
    CHECK(Montrable("éèêëà", 5) == "éèêëà" && Montrable("éèêëàù", 5) == "éèêë…");
    CHECK(Montrable("a\nb\tc", 9) == "a b c" && Montrable("bon\xFFjour", 9) == "bonjour");
    CHECK(Montrable("L\xE2\x80\x8B" "ea\xE2\x80\xAE" "x\xEF\xBB\xBF", 9) == "Leax");  // une lettre invisible, puis un demi-tour du sens de lecture
}

// La bibliotheque : une ancienne n'a pas ces fonctions ; une ligne illisible est passee, pas la file entiere ; une longueur fausse ne fait rien lire.
std::vector<std::string> g_file;
std::int32_t g_ment = 0;
void Bibliotheque() {
    Lecteur r;
    Ligne l;
    Fonctions f;
    CHECK(!f.Parle() && !r.Suivante(f, l));
    f.demander = +[](const char*) -> std::int32_t { return 0; };
    CHECK(!f.Parle());
    f.ligne = +[](char* b, std::uint32_t n) -> std::int32_t {
        if (g_file.empty()) return 0;
        const std::string s = g_file.front();
        if (s.size() >= n) return -static_cast<std::int32_t>(s.size() + 1);
        std::memcpy(b, s.data(), s.size());
        b[s.size()] = '\0';
        g_file.erase(g_file.begin());
        return static_cast<std::int32_t>(s.size()) + g_ment;
    };
    g_file = {"etat\tneuf", "pas une ligne", std::string("a\tb\tc=1\0d", 10), "chat\tdit\ttexte=\"" + std::string(kLigneMax - 16, 'x'), "joueur\tparti\tplace=1"};
    CHECK(f.Parle() && r.Suivante(f, l) && l.Est("etat", "neuf"));
    CHECK(r.Suivante(f, l) && l.module.empty());
    CHECK(r.Suivante(f, l) && l.module.empty());
    CHECK(r.Suivante(f, l) && l.Est("chat", "dit") && l.Texte("texte").size() == kLigneMax - 16);
    CHECK(r.Suivante(f, l) && l.Est("joueur", "parti") && !r.Suivante(f, l));
    for (const std::int32_t ment : {-1, 1, 5000, 2000000000}) {
        g_ment = ment;
        g_file = {"etat\tneuf"};
        CHECK(r.Suivante(f, l) && l.module.empty());
    }
    g_ment = 0;
}

void Tout() {
    Bonnes();
    Refusees();
    Ecrites();
    Montrees();
    Bibliotheque();
    std::printf("lignes : lues, refusees, ecrites, montrees\n");
}

}  // namespace lig
