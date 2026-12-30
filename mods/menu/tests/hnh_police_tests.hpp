// HNH : « Jamais recherché » (samples/trainer/hnh_police.hpp) face a une police imitee, qui se conduit comme le programme du jeu qu'on a lu.
// Inclus par trainer_tests.cpp, dont il prend le jeu imite.
#pragma once

namespace pol {

using V = std::vector<std::uint64_t>;

struct Verrous { bool coupe = false, ignore = false, signale = false; };  // recherches coupees, police qui ignore, signalements coupes

// La police du jeu, en petit : un delit n'est retenu que si le maximum n'est pas zero et que rien n'est coupe ; un maximum a zero ramene les
// etoiles a zero mais laisse la recherche ouverte ; un script qui met des etoiles remonte d'abord le maximum.
struct FauxFlics {
    int maximum = 6, etoiles = 0, score = 0;
    bool recherche = false, temoins = false;
    int demande = 0;  // des etoiles acceptees, qui viennent a l'image suivante
    std::map<std::uint64_t, Verrous> verrous;

    FauxFlics() {
        const auto n = [](const char* nom, std::function<std::uint64_t(const V&)> f) { g_faux[H(nom)] = std::move(f); };
        n("SET_MAX_WANTED_LEVEL", [this](const V& a) { maximum = static_cast<int>(a[0]); return std::uint64_t{0}; });
        n("GET_MAX_WANTED_LEVEL", [this](const V&) { return static_cast<std::uint64_t>(maximum); });
        n("GET_PLAYER_WANTED_LEVEL", [this](const V&) { return static_cast<std::uint64_t>(etoiles); });
        n("GET_WANTED_SCORE", [this](const V&) { return static_cast<std::uint64_t>(score); });
        n("IS_LAW_INCIDENT_ACTIVE", [this](const V&) { return std::uint64_t{recherche ? 1u : 0u}; });
        n("ARE_WITNESSES_ACTIVE", [this](const V&) { return std::uint64_t{temoins ? 1u : 0u}; });
        n("CLEAR_PLAYER_WANTED_LEVEL", [this](const V&) { Vider(); return std::uint64_t{0}; });
        n("VI_RAISE_PLAYER_WANTED_LEVEL", [this](const V& a) { Mettre(a[0], static_cast<int>(a[2])); return std::uint64_t{0}; });
        n("_SET_DISABLE_PLAYER_WANTED_LEVEL", [this](const V& a) { verrous[a[0]].coupe = a[2] != 0; return std::uint64_t{0}; });
        n("SET_POLICE_IGNORE_PLAYER", [this](const V& a) { verrous[a[0]].ignore = a[2] != 0; return std::uint64_t{0}; });
        n("_ENABLE_DISPATCH_LAW_2", [this](const V& a) { verrous[a[0]].signale = a[2] != 0; return std::uint64_t{0}; });
    }
    ~FauxFlics() { g_faux.clear(); }

    void Vider() { etoiles = score = demande = 0; recherche = temoins = false; }
    void Delit(std::uint64_t qui, int n) { if (maximum > 0 && !verrous[qui].coupe) demande = std::min(n, maximum); }
    // VI_RAISE_PLAYER_WANTED_LEVEL : le maximum d'abord, puis un delit comme un autre (0x2367480)
    void Mettre(std::uint64_t qui, int n) { maximum = std::max(maximum, n); Delit(qui, n); }
    void Image() {
        if (demande) {
            etoiles = demande;
            score = 100 * demande;
            recherche = true;
            demande = 0;
        }
        if (!maximum) etoiles = score = 0;
    }
    bool Tenus(std::uint64_t qui) { return verrous[qui].coupe && verrous[qui].ignore && verrous[qui].signale; }
    bool Rendus(std::uint64_t qui) { return !verrous[qui].coupe && !verrous[qui].ignore && !verrous[qui].signale; }
};

struct Scene {
    Fixture fx;
    FauxFlics flics;
    void Passer(std::uint32_t ms) {
        for (std::uint32_t k = 0; k < ms; k += 50) {
            flics.Image();
            fx.Frame(50);
        }
    }
    bool Mettre(const char* id, bool on) { return fx.t.Set(id, on); }
    void Regler(const char* id, int v) {
        fx.t.Find(id)->i = v;
        fx.t.Activate(id);
    }
};
int Lignes(const std::string& debut) {
    return static_cast<int>(std::count_if(g_log.begin(), g_log.end(), [&](const std::string& l) { return l.rfind(debut, 0) == 0; }));
}

// Une recherche ouverte sans une etoile a montrer : c'est elle que l'ancienne case laissait courir.
void RechercheCachee() {
    Scene s;
    s.flics.recherche = true;
    s.flics.score = 0;
    CHECK(s.Mettre("player.neverwanted", true));
    CHECK(!s.flics.recherche && s.flics.maximum == 0 && Count("CLEAR_PLAYER_WANTED_LEVEL") == 1);
    CHECK(AuJournal("trainer: police : jamais recherche coche ; avant : etoiles 0, score 0, maximum 6, recherche oui, temoins non ; verrous : maximum, recherches coupees, police qui ignore, signalements coupes"));
    CHECK(AuJournal("trainer: police : efface (etoiles 0, score 0, maximum 6, recherche oui, temoins non)"));
    s.Passer(2000);
    CHECK(Count("CLEAR_PLAYER_WANTED_LEVEL") == 1);  // plus rien a effacer
    // une autre s'ouvre pendant que la case est cochee : partie en moins d'un tiers de seconde
    s.flics.recherche = true;
    s.Passer(300);
    CHECK(!s.flics.recherche && Count("CLEAR_PLAYER_WANTED_LEVEL") == 2);
    s.flics.temoins = true;
    s.Passer(1100);
    CHECK(!s.flics.temoins && Count("CLEAR_PLAYER_WANTED_LEVEL") == 3);
    s.Passer(300);
    s.flics.etoiles = 4;
    s.flics.recherche = true;
    s.flics.maximum = 6;
    s.fx.Frame(16);
    CHECK(!s.flics.etoiles && !s.flics.recherche && s.flics.maximum == 0);  // des etoiles : a l'image meme
}

// Les quatre verrous tiennent, et reviennent quand un script du jeu les enleve.
void LesVerrous() {
    Scene s;
    s.Mettre("player.neverwanted", true);
    CHECK(s.flics.Tenus(kPed.lo) && s.flics.maximum == 0);
    for (int k = 0; k < 20; ++k) {
        s.flics.Delit(kPed.lo, 3);
        s.Passer(100);
        CHECK(!s.flics.etoiles && !s.flics.recherche);
    }
    CHECK(Count("CLEAR_PLAYER_WANTED_LEVEL") == 0);
    s.flics.verrous.clear();
    s.flics.maximum = 6;
    s.fx.Frame(16);
    CHECK(s.flics.maximum == 0);
    s.Passer(1100);
    CHECK(s.flics.Tenus(kPed.lo) && AuJournal("trainer: police :"));
    CHECK(s.Mettre("player.neverwanted", false));
    CHECK(s.flics.Rendus(kPed.lo) && s.flics.maximum == 6);
    s.flics.Delit(kPed.lo, 3);
    s.Passer(100);
    CHECK(s.flics.etoiles == 3);  // tout est vraiment rendu
}

// « Jamais recherché » passe devant les autres lignes de la police, et leur rend ce qu'elles disent.
void Priorite() {
    Scene s;
    s.Mettre("player.neverwanted", true);
    s.Regler("player.setwanted", 5);
    CHECK(Count("VI_RAISE_PLAYER_WANTED_LEVEL") == 0 && s.fx.t.Find("player.setwanted")->i == 0);
    CHECK(s.fx.t.Notice() == "Étoiles : elles n'ont pas d'effet tant que « Jamais recherché » est allumé. Décoche-le d'abord.");
    s.Regler("player.maxwanted", 6);  // ce qu'il avait fait juste avant que ca ne marche pas
    CHECK(s.flics.maximum == 0 && s.fx.t.Notice() == "Étoiles au maximum : 6. Noté : ça comptera quand « Jamais recherché » sera décoché…");
    s.Regler("player.maxwanted", 3);
    s.Passer(1000);
    CHECK(s.flics.maximum == 0);
    // une autre case qu'on allume puis qu'on eteint n'enleve pas un verrou
    for (const char* id : {"player.wantedoff", "player.policeignore"}) {
        s.Mettre(id, true);
        s.Mettre(id, false);
        CHECK(s.flics.Tenus(kPed.lo));
    }
    s.Mettre("player.policeignore", true);
    s.Mettre("player.neverwanted", false);
    CHECK(s.flics.maximum == 3 && s.flics.verrous[kPed.lo].ignore && !s.flics.verrous[kPed.lo].coupe && !s.flics.verrous[kPed.lo].signale);
    s.Mettre("player.policeignore", false);
    CHECK(s.flics.Rendus(kPed.lo));
    // la suite exacte de sa partie, puis la case : elle tient
    s.Regler("player.setwanted", 5);
    s.flics.Image();
    CHECK(s.flics.etoiles == 5);
    s.Regler("player.setwanted", 0);
    s.Regler("player.maxwanted", 6);
    s.Regler("player.setwanted", 5);
    s.Regler("player.setwanted", 0);
    s.fx.t.Activate("player.clearwanted");
    for (const char* id : {"player.neverwanted", "player.policeignore", "player.wantedoff"}) {
        s.Mettre(id, true);
        s.Passer(1400);
        s.Mettre(id, false);
    }
    CHECK(s.flics.Rendus(kPed.lo) && s.flics.maximum == 6);
    s.Mettre("player.neverwanted", true);
    CHECK(s.flics.Tenus(kPed.lo) && s.flics.maximum == 0);
    s.flics.Delit(kPed.lo, 5);
    s.Passer(500);
    CHECK(!s.flics.etoiles && !s.flics.recherche);
}

// Le maximum remis a la normale pendant que la case est cochee : c'est la normale qui revient, pas l'ancien choix.
void ChoixOublie() {
    Scene s;
    s.Regler("player.maxwanted", 3);
    s.Mettre("player.neverwanted", true);
    trainer::Feature& m = *s.fx.t.Find("player.maxwanted");
    CHECK(s.fx.t.Rendre(m) && s.flics.maximum == 0 && m.i == 6 && !m.change);
    s.Mettre("player.neverwanted", false);
    CHECK(s.flics.maximum == 6);
}

// Ce que le jeu refuse : une fonction en plus est mise de cote, une fois, et la case tient ; s'il refuse tout, la case s'eteint comme les autres.
void Refus() {
    {
        Scene s;
        s.fx.api.native_call_succeeded = [] { return fen::g_refuse.count(g_hash) ? 0 : 1; };
        fen::g_refuse = {H("_ENABLE_DISPATCH_LAW_2"), H("IS_LAW_INCIDENT_ACTIVE"), H("GET_MAX_WANTED_LEVEL")};
        s.flics.etoiles = 3;
        CHECK(s.Mettre("player.neverwanted", true) && !s.flics.etoiles && s.flics.maximum == 0);
        s.Passer(5000);
        const trainer::Feature& f = *s.fx.t.Find("player.neverwanted");
        CHECK(f.on && !f.refused && s.flics.verrous[kPed.lo].coupe && s.flics.verrous[kPed.lo].ignore);
        CHECK(Count("_ENABLE_DISPATCH_LAW_2") == 1 && Count("IS_LAW_INCIDENT_ACTIVE") <= 2 && Count("GET_MAX_WANTED_LEVEL") == 1);
        CHECK(AuJournal("trainer: police : _ENABLE_DISPATCH_LAW_2 refusee par le jeu ; la case tient sans elle") && Lignes("trainer: player.neverwanted: refused") == 0);
        CHECK(s.Mettre("player.neverwanted", false) && s.flics.maximum == 6);
    }
    {
        Scene s;
        s.fx.api.native_call_succeeded = [] { return fen::g_refuse.count(g_hash) ? 0 : 1; };
        fen::g_refuse = {H("GET_MAX_WANTED_LEVEL"), H("SET_MAX_WANTED_LEVEL"), H("GET_PLAYER_WANTED_LEVEL"), H("GET_WANTED_SCORE"), H("IS_LAW_INCIDENT_ACTIVE"), H("ARE_WITNESSES_ACTIVE"),
                         H("CLEAR_PLAYER_WANTED_LEVEL"), H("_SET_DISABLE_PLAYER_WANTED_LEVEL"), H("SET_POLICE_IGNORE_PLAYER"), H("_ENABLE_DISPATCH_LAW_2")};
        CHECK(!s.Mettre("player.neverwanted", true));
        s.Passer(3000);
        CHECK(!s.fx.t.Find("player.neverwanted")->on && !AuJournal("la case tient sans elle"));
        CHECK(Lignes("trainer: player.neverwanted: refused by the game") == 1 && Lignes("trainer: player.neverwanted: refused again and again, switched off") == 1);
    }
    fen::g_refuse.clear();
}

// Une mission qui insiste garde la main : le menu le dit, ne touche plus a rien, et reprend quand elle a fini.
void UneMission() {
    Scene s;
    s.Mettre("player.neverwanted", true);
    s.Passer(4000);
    s.flics.Mettre(kPed.lo, 2);  // une fois : refuse
    s.Passer(3000);
    CHECK(!s.flics.etoiles && s.flics.maximum == 0 && s.flics.Tenus(kPed.lo));
    int fois = 0;
    while (!s.flics.etoiles && fois < 20) {
        ++fois;
        s.flics.Mettre(kPed.lo, 2);
        s.Passer(600);
    }
    CHECK(s.flics.etoiles == 2 && fois >= 4 && fois <= 10 && s.flics.Rendus(kPed.lo) && s.flics.maximum == 6);
    CHECK(s.fx.t.Notice() == "« Jamais recherché » : cette mission impose la police. Le menu la laisse faire, et reprend après…");
    const int effaces = Count("CLEAR_PLAYER_WANTED_LEVEL"), maximums = Count("SET_MAX_WANTED_LEVEL");
    s.Passer(12000);
    CHECK(s.flics.etoiles == 2 && Count("CLEAR_PLAYER_WANTED_LEVEL") == effaces && Count("SET_MAX_WANTED_LEVEL") == maximums);
    CHECK(Lignes("trainer: police : jamais recherche laisse a une mission, depuis ") >= 1);
    s.flics.Vider();
    s.Passer(4000);
    CHECK(s.flics.maximum == 6);  // elle a peut-etre fini, on attend un peu
    s.Passer(1600);
    CHECK(s.flics.maximum == 0 && s.flics.Tenus(kPed.lo) && s.fx.t.Notice().find("c'est de nouveau tenu") != std::string::npos);
    // decocher pendant que la mission a la main : rien de plus a rendre
    while (!s.flics.etoiles && fois++ < 60) {
        s.flics.Mettre(kPed.lo, 4);
        s.Passer(600);
    }
    CHECK(s.flics.etoiles == 4);
    s.Mettre("player.neverwanted", false);
    CHECK(s.flics.etoiles == 4 && s.flics.maximum == 6 && s.flics.Rendus(kPed.lo));
    CHECK(AuJournal("laisse a une mission 2 fois"));
}

// Un script qui ne fait que regler son maximum n'impose rien : le menu regarde une fois, sans rien dire, puis tient.
void SonMaximum() {
    Scene s;
    s.Mettre("player.neverwanted", true);
    s.Passer(4000);
    const std::uint32_t dits = s.fx.t.Notices();
    for (int k = 0; k < 60; ++k) {
        s.flics.maximum = 3;
        s.Passer(500);
    }
    CHECK(s.flics.maximum == 0 && s.fx.t.Notices() == dits && s.flics.Tenus(kPed.lo));
    CHECK(Lignes("trainer: police : un script remonte sans cesse le maximum a 3") == 1);
    s.Mettre("player.neverwanted", false);
    CHECK(s.flics.maximum == 6);
    // le maximum normal remis sans cesse, et des recherches qui viennent d'ailleurs : la case tient toujours
    s.Mettre("player.neverwanted", true);
    for (int k = 0; k < 60; ++k) {
        s.flics.maximum = 6;
        s.flics.recherche = true;
        s.Passer(500);
        CHECK(s.flics.maximum == 0 && !s.flics.recherche);
    }
    CHECK(Lignes("trainer: police : un script remonte sans cesse") == 1 && s.fx.t.Notices() == dits);
}

// L'autre personnage : le premier est rendu comme il etait, le second est tenu tout de suite.
void AutrePersonnage() {
    const shvi_entity_ref second{0x7777, 0x8888};
    Scene s;
    g_results[H("DOES_ENTITY_EXIST")] = {1};
    s.Mettre("player.neverwanted", true);
    g_results[H("PLAYER_PED_ID")] = {second.lo, second.hi};
    s.fx.Frame(16);
    CHECK(s.flics.Rendus(kPed.lo) && s.flics.Tenus(second.lo) && s.flics.maximum == 0 && s.fx.t.Find("player.neverwanted")->on);
    // le second disparait : rien ne lui est envoye, le premier est tenu
    g_results[H("DOES_ENTITY_EXIST")] = {0};
    g_results[H("PLAYER_PED_ID")] = {kPed.lo, kPed.hi};
    g_calls.clear();
    s.fx.Frame(16);
    CHECK(s.flics.Tenus(kPed.lo) && s.flics.maximum == 0);
    for (const Call& c : g_calls)
        if (c.hash == H("_SET_DISABLE_PLAYER_WANTED_LEVEL") || c.hash == H("SET_POLICE_IGNORE_PLAYER")) CHECK(c.args[0] == kPed.lo);
    s.Mettre("player.neverwanted", false);
    CHECK(s.flics.Rendus(kPed.lo) && s.flics.maximum == 6);
}

// Le journal : une ligne toutes les dix secondes tant que la case est cochee, avec ce qui a ete efface ; et presque rien a payer par image.
void Journal() {
    Scene s;
    g_results[H("COUNT_PEDS_IN_COMBAT_WITH_TARGET")] = {2};  // des policiers deja la tirent encore : le journal doit le dire
    const std::string tenu = "trainer: police : jamais recherche tenu depuis ";
    s.Passer(20000);
    CHECK(Lignes("trainer: police") == 0);  // decochee : rien
    s.Mettre("player.neverwanted", true);
    s.Passer(10100);
    CHECK(Lignes(tenu) == 1 && AuJournal("tenu depuis 10 s ; etoiles 0, score 0, maximum 0, recherche non, temoins non ; plus haut en 10 s : etoiles 0, score 0 ; efface 0 fois"));
    s.flics.recherche = true;
    s.Passer(20000);
    CHECK(Lignes(tenu) == 3 && AuJournal("efface 1 fois (etoiles 0, recherche 1, temoins 0), maximum remonte 0 fois (le dernier a 0), combattants 2"));
    CHECK(Count("COUNT_PEDS_IN_COMBAT_WITH_TARGET") == 4 && Last("COUNT_PEDS_IN_COMBAT_WITH_TARGET")->args == (V{kPed.lo, kPed.hi, 0}));  // en cochant, puis une fois par ligne
    s.Mettre("player.neverwanted", false);
    CHECK(AuJournal("trainer: police : jamais recherche rendu apres 30 s ; maximum 6 ; en tout : efface 1 fois, maximum remonte 0 fois, laisse a une mission 0 fois"));
    s.Passer(20000);
    CHECK(Lignes(tenu) == 3);
    s.Mettre("player.neverwanted", true);
    g_calls.clear();
    for (int k = 0; k < 60; ++k) s.fx.Frame(16);
    int police = 0;
    for (const char* n : {"GET_MAX_WANTED_LEVEL", "SET_MAX_WANTED_LEVEL", "GET_PLAYER_WANTED_LEVEL", "GET_WANTED_SCORE", "IS_LAW_INCIDENT_ACTIVE", "ARE_WITNESSES_ACTIVE",
                          "CLEAR_PLAYER_WANTED_LEVEL", "_SET_DISABLE_PLAYER_WANTED_LEVEL", "SET_POLICE_IGNORE_PLAYER", "_ENABLE_DISPATCH_LAW_2"})
        police += Count(n);
    CHECK(police >= 120 && police <= 160);
}

// Un jeu ou seules les trois fonctions sures sont branchees : la case marche quand meme, et n'appelle pas les autres.
void SansLesAutres() {
    Scene s;
    const char* const kAutres[] = {"GET_MAX_WANTED_LEVEL", "GET_WANTED_SCORE", "IS_LAW_INCIDENT_ACTIVE", "ARE_WITNESSES_ACTIVE", "_SET_DISABLE_PLAYER_WANTED_LEVEL",
                                   "SET_POLICE_IGNORE_PLAYER", "_ENABLE_DISPATCH_LAW_2", "COUNT_PEDS_IN_COMBAT_WITH_TARGET"};
    for (const char* n : kAutres) g_bound.erase(H(n));
    s.fx.t.Refresh();
    s.flics.etoiles = 2;
    CHECK(s.Mettre("player.neverwanted", true) && !s.flics.etoiles && s.flics.maximum == 0);
    s.flics.maximum = 6;
    s.flics.etoiles = 3;
    s.Passer(1100);
    CHECK(!s.flics.etoiles && s.flics.maximum == 0);
    s.Mettre("player.neverwanted", false);
    CHECK(s.flics.maximum == s.fx.t.Find("player.maxwanted")->i);
    for (const char* n : kAutres) CHECK(Count(n) == 0);
}

// Dans la fenetre, dans les deux langues : ce que disent les trois lignes.
void DansLaFenetre() {
    for (const bool anglais : {false, true}) {
        fen::Banc b(true, anglais);
        FauxFlics flics;
        b.Dire("regler\tplayer.neverwanted\t1");
        CHECK(b.Message() == (anglais ? "Never wanted: on." : "Jamais recherché : activé.") && b.Ton() == "ok" && flics.maximum == 0);
        b.Dire("regler\tplayer.setwanted\t3");
        CHECK(b.Message() == (anglais ? "Stars: they do nothing while \"Never wanted\" is on. Turn it off first."
                                      : "Étoiles : elles n'ont pas d'effet tant que « Jamais recherché » est allumé. Décoche-le d'abord."));
        CHECK(b.Ton() == "non" && b.O("player.setwanted").i == 0 && Count("VI_RAISE_PLAYER_WANTED_LEVEL") == 0);
        b.Dire("regler\tplayer.maxwanted\t2");
        CHECK(b.Message() == (anglais ? "Most stars: 2. Noted: it will count once \"Never wanted\" is off…"
                                      : "Étoiles au maximum : 2. Noté : ça comptera quand « Jamais recherché » sera décoché…"));
        CHECK(b.Ton() == "info" && flics.maximum == 0);
        b.Dire("regler\tplayer.neverwanted\t0");
        CHECK(flics.maximum == 2 && flics.Rendus(kPed.lo));
        b.Dire("regler\tplayer.neverwanted\t1");
        b.Dire("agir\tmenu.alloff");
        CHECK(flics.Rendus(kPed.lo) && flics.maximum == b.O("player.maxwanted").i0 && !b.O("player.neverwanted").on);
    }
}

void Tout() {
    RechercheCachee();
    LesVerrous();
    Priorite();
    ChoixOublie();
    Refus();
    UneMission();
    SonMaximum();
    AutrePersonnage();
    Journal();
    SansLesAutres();
    DansLaFenetre();
}

}  // namespace pol
