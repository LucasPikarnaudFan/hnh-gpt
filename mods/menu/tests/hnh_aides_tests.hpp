// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : les essais des petites aides (hnh_aides.hpp, hnh_aides_jeu.hpp), sur le jeu imite. Lu par trainer_tests.cpp.
namespace aid {
using fen::Banc;
using fen::Dossier;
using trainer::hnh::Fenetre;
using trainer::hnh::Ordre;

bool Contient(const std::string& s, const std::string& quoi) { return s.find(quoi) != std::string::npos; }

// La page « Favoris », comme la fenetre la recoit.
fen::Lignes Page(Banc& b) {
    fen::Lignes l;
    bool dedans = false;
    for (const auto& x : fen::Lire(b.f.Modele())) {
        if (x[0] == "C") dedans = x[1] == "favoris";
        if (dedans) l.push_back(x);
    }
    return l;
}
// Jamais deux lignes du meme nom sur cette page : les fleches du clavier s'y perdraient. Rend les identifiants, dans l'ordre.
std::vector<std::string> Rangees(Banc& b) {
    std::vector<std::string> ids;
    std::set<std::string> vus;
    for (const auto& x : Page(b)) {
        if (x[0] != "O") continue;
        if (!vus.insert(x[1]).second) std::printf("  %s : deux fois sur la page des favoris\n", x[1].c_str());
        CHECK(vus.count(x[1]) == 1 && ids.size() + 1 == vus.size() && x.size() == 13 && !x[4].empty() && !x[11].empty() && !x[12].empty());
        CHECK(std::count(x[10].begin(), x[10].end(), '=') <= 3);
        ids.push_back(x[1]);
    }
    return ids;
}
std::string Section(Banc& b, const std::string& id) {  // celle ou cette ligne se montre
    std::string s;
    for (const auto& x : Page(b)) {
        if (x[0] == "S") s = x[1];
        if (x[0] == "O" && x[1] == id) return s;
    }
    return {};
}
std::string Boutons(Banc& b, const std::string& id) {
    for (const auto& x : Page(b))
        if (x[0] == "O" && x[1] == id) return x[10];
    return {};
}
int Rang(Banc& b, const std::string& nom) {  // sa place dans la liste a chercher
    const auto* l = b.Ligne("L", "menu.cherche");
    for (std::size_t k = 2; l && k < l->size(); ++k)
        if ((*l)[k] == nom) return static_cast<int>(k) - 2;
    std::printf("  « %s » ne se trouve pas\n", nom.c_str());
    return -1;
}

void Chercher() {
    for (const bool anglais : {false, true}) {
        Banc b(true, anglais);
        const auto dit = [&](const char* fr, const char* en) { return std::string(anglais ? en : fr); };
        g_results[H("GET_ENTITY_MAX_HEALTH")] = {200};
        CHECK((*b.Ligne("C"))[1] == "favoris" && b.Valeur("menu.cherche") == "0" && Boutons(b, "menu.cherche").empty() && Rangees(b)[0] == "menu.cherche");
        CHECK(!b.Ligne("O", "menu.touche") && b.Ligne("L", "menu.cherche")->size() > 250);
        for (const char* id : {"menu.lancer", "menu.etoile"}) {  // rien de choisi : dit, et rien ne part
            b.Dire(std::string("agir\t") + id);
            CHECK(b.Message() == dit("Choisis d'abord une ligne dans la liste.", "Pick a line in the list first."));
        }
        // un bouton se trouve avec le nom de sa ligne, qui se montre juste en dessous
        b.Dire("regler\tmenu.cherche\t" + std::to_string(Rang(b, dit("Santé : Soigner", "Health: Heal"))));
        CHECK(Contient(b.Message(), dit("trouvé", "found")) && b.Ton() == "info");
        auto ids = Rangees(b);
        CHECK(ids[0] == "menu.cherche" && ids[1] == "player.health" && ids[2] == "menu.touche");
        CHECK(Boutons(b, "menu.cherche") == dit("menu.lancer=Lancer|menu.etoile=Mettre en favori", "menu.lancer=Run|menu.etoile=Add to favourites"));
        b.Dire("agir\tmenu.lancer");
        CHECK(Count("SET_ENTITY_HEALTH") == 1 && b.Ton() == "ok");
        // une etoile : la ligne monte tout en haut, et n'est pas repetee sous la recherche
        b.Dire("agir\tmenu.etoile");
        ids = Rangees(b);
        CHECK(ids[0] == "player.health" && ids[1] == "menu.cherche" && ids[2] == "menu.trouvee" && Section(b, "player.health") == dit("Mes favoris", "My favourites"));
        CHECK(Contient(Boutons(b, "player.health"), "player.heal=") && Contient(Boutons(b, "player.health"), "menu.moins.player.health="));
        // une valeur se regle sur place, sans « Lancer »
        b.Dire("regler\tmenu.cherche\t" + std::to_string(Rang(b, dit("Vitesse de course", "Running speed"))));
        CHECK(!Contient(Boutons(b, "menu.cherche"), "menu.lancer") && !b.Ligne("O", "menu.touche") && Rangees(b)[2] == "player.moverate");
        b.Dire("agir\tmenu.lancer");
        CHECK(b.Message() == dit("Choisis d'abord une ligne dans la liste.", "Pick a line in the list first."));
        b.Dire("agir\tmenu.moins.player.health");
        CHECK(Rangees(b)[0] == "menu.cherche" && b.Message() == dit("Santé : enlevé des favoris.", "Health: removed from your favourites."));
        // « Tout éteindre » se cherche aussi ; une ligne deja sur la page le dit
        b.Dire("regler\tmenu.cherche\t" + std::to_string(Rang(b, dit("Tout éteindre", "Turn everything off"))));
        CHECK(Rangees(b)[1] == "menu.alloff");
        b.Dire("regler\tmenu.cherche\t" + std::to_string(Rang(b, dit("Véhicule comme neuf", "Vehicle good as new"))));
        CHECK(Rangees(b)[1] == "menu.trouvee" && Section(b, "veh.neuf") == dit("Tout de suite", "Right away"));
        for (const char* absurde : {"-5", "99999999", "1e30"}) b.Dire(std::string("regler\tmenu.cherche\t") + absurde);
        CHECK(!Rangees(b).empty());
        b.Dire("regler\tmenu.cherche\t0");
        CHECK(Rangees(b)[1] != "menu.trouvee" && !b.Ligne("O", "menu.touche") && Boutons(b, "menu.cherche").empty());
        for (const char* faux : {"agir\tmenu.plus.rien.du.tout", "agir\tmenu.plus.menu.taille", "agir\tmenu.moins."}) b.Dire(faux);
        CHECK(Rangees(b)[0] == "menu.cherche");
    }
}

// Les dernieres utilisees : la plus recente d'abord, sans bouger sous la souris, et vingt favoris au plus.
void Dernieres() {
    Banc b;
    for (const char* o : {"regler\tplayer.god\t1", "agir\tplayer.heal", "regler\tplayer.moverate\t2", "regler\tmenu.taille\t110"}) b.Dire(o);
    const auto dans = [&](const char* id) { return Section(b, id) == "Dernières utilisées"; };
    CHECK(dans("player.god") && dans("player.health") && dans("player.moverate") && !dans("menu.taille"));
    auto ids = Rangees(b);
    const auto ou = [&](const char* id) { return std::find(ids.begin(), ids.end(), id) - ids.begin(); };
    CHECK(ou("player.moverate") < ou("player.health") && ou("player.health") < ou("player.god"));
    b.Dire("regler\tplayer.god\t0");  // deja la : elle ne saute pas sous la souris
    ids = Rangees(b);
    CHECK(ou("player.moverate") < ou("player.god"));
    b.Dire("ferme");
    b.Dire("ouvre");
    ids = Rangees(b);
    CHECK(ou("player.god") < ou("player.moverate"));
    b.Dire("agir\tmenu.plus.player.god");
    CHECK(Section(b, "player.god") == "Mes favoris" && b.Message() == "God mode (invincible) : en haut de la page « Favoris »." && b.Ton() == "ok");
    int mis = 1;
    for (const auto& v : trainer::hnh::LesVolets()) for (const auto& r : v.rayons) for (const auto& x : r.fiches)
        if (std::string(v.id) != "favoris" && std::string(x.id).rfind("menu.", 0) != 0 && std::string(x.id) != "player.god" && mis < 21) b.Dire("agir\tmenu.plus." + std::string(x.id)), ++mis;
    CHECK(b.Message() == "Tu as déjà vingt favoris : enlèves-en un d'abord." && b.Ton() == "non");
    Rangees(b);
    for (int k = 0; k < 10; ++k) b.Image(250);
    const std::string s = b.dossier.Texte("hnh_aides.txt");
    CHECK(Contient(s, "favori player.god\n") && Contient(s, "recent player.god\nrecent player.moverate\n") && Contient(s, "garder 1\n") && Contient(s, "essai 0\n"));
    // un fichier abime : ce qui est bon se lit, le reste est laisse
    b.dossier.Ecrire("hnh_aides.txt", "favori player.god\nfavori player.god\nfavori pas.la\nfavori menu.taille\nfavori\ntouche player.heal 113\ntouche player.heal 9999\ntouche rien 114\n\xFF\xFE\nvaleur player.moverate nan\nson 0\n");
    Fenetre g(b.fx.t);
    g.Dossier(b.dossier.Nom());
    const std::string m = g.Modele();
    CHECK(Contient(m, "S\tMes favoris\t0\nO\tplayer.god\t") && Contient(m, "O\tmenu.touche.113\ti\tu\tSanté : Soigner\t") && !Contient(m, "menu.touche.114") && Contient(m, "O\tmenu.son\tt\tu\t0\t"));
}

std::set<int> g_bas;  // les touches tenues
bool g_devant = true;
std::vector<bool> g_sons;

void Touches() {
    Banc b;
    g_bas.clear();
    g_sons.clear();
    g_devant = true;
    static int lues;
    lues = 0;
    b.f.LesAides().enfoncee = [](int c) { ++lues; return g_bas.count(c) != 0; };
    b.f.LesAides().devant = [] { return g_devant; };
    b.f.LesAides().son = [](bool oui) { g_sons.push_back(oui); };
    g_results[H("GET_ENTITY_MAX_HEALTH")] = {200};
    const auto appuie = [&](int code) {
        g_bas = {code};
        for (int k = 0; k < 5; ++k) b.Image(16);  // tenue : une seule fois
        g_bas.clear();
        b.Image(16);
    };
    // sans touche choisie, rien n'est meme lu
    b.Dire("ferme");
    appuie(0x71);
    CHECK(lues == 0 && Count("SET_ENTITY_HEALTH") == 0);
    b.Dire("ouvre");
    b.Dire("regler\tmenu.cherche\t" + std::to_string(Rang(b, "Santé : Soigner")));
    b.Dire("regler\tmenu.touche\t1");
    CHECK(b.Message() == "F2 : Santé : Soigner. Ferme le menu pour t'en servir." && b.Valeur("menu.touche") == "1" && b.Valeur("menu.touche.113") == "Santé : Soigner");
    appuie(0x71);  // fenetre ouverte : la touche n'est pas a nous
    CHECK(Count("SET_ENTITY_HEALTH") == 0 && g_sons.empty());
    g_bas = {0x71};  // tenue pendant qu'on ferme : pas un appui
    b.Dire("ferme");
    b.Image(16);
    CHECK(Count("SET_ENTITY_HEALTH") == 0);
    g_bas.clear();
    b.Image(16);
    appuie(0x71);
    CHECK(Count("SET_ENTITY_HEALTH") == 1 && g_sons == std::vector<bool>{true});
    appuie(0x72);
    CHECK(Count("SET_ENTITY_HEALTH") == 1);
    // une autre fenetre devant, un chargement, une cinematique : rien
    g_devant = false;
    appuie(0x71);
    g_devant = true;
    for (const char* n : {"GET_IS_LOADING_SCREEN_ACTIVE", "IS_PLAYER_SWITCH_IN_PROGRESS", "IS_SCREEN_FADED_OUT"}) {
        g_results[H(n)] = {1};
        appuie(0x71);
        g_results.erase(H(n));
    }
    g_results[H("IS_GAMEPLAY_CAM_RENDERING")] = {1};
    b.fx.t.Tranquille();
    g_results[H("IS_GAMEPLAY_CAM_RENDERING")] = {0};
    appuie(0x71);
    g_results.erase(H("IS_GAMEPLAY_CAM_RENDERING"));
    g_results[H("IS_GAMEPLAY_CAM_RENDERING")] = {1};
    CHECK(Count("SET_ENTITY_HEALTH") == 1 && g_sons.size() == 1);
    // les conseillees : celle du joueur reste ; une option s'allume et s'eteint ; un refus a son autre son
    b.Dire("ouvre");
    b.Dire("agir\tmenu.conseilles");
    CHECK(b.Ton() == "ok" && b.Valeur("menu.touche.114") == "Véhicule comme neuf" && b.Valeur("menu.touche.45") == "Appeler mon dernier véhicule" && b.Valeur("menu.touche.46") == "Revenir où j'étais");
    CHECK(b.Valeur("menu.touche.36") == "Mon véhicule préféré : Faire venir" && b.Valeur("menu.touche.35") == "Téléporter au point GPS" && b.Valeur("menu.touche.113") == "Santé : Soigner");
    Rangees(b);
    b.Dire("agir\tmenu.conseilles");
    CHECK(b.Message() == "Toutes les touches ont déjà un rôle.");
    b.Dire("regler\tmenu.cherche\t" + std::to_string(Rang(b, "God mode (invincible)")));
    CHECK((*b.Ligne("L", "menu.touche"))[2] == "Aucune" && (*b.Ligne("L", "menu.touche"))[3] == "F2 (remplace : Soigner)");
    b.Dire("regler\tmenu.touche\t1");
    b.Dire("regler\tmenu.touche\t2");  // F2 n'a ete que traversee : « Soigner » y revient
    CHECK(b.Valeur("menu.touche.113") == "Santé : Soigner" && b.Valeur("menu.touche.114") == "God mode (invincible)");
    b.Dire("regler\tmenu.touche\t0");
    CHECK(b.Valeur("menu.touche.114") == "Véhicule comme neuf" && b.Message() == "God mode (invincible) : plus de touche.");
    b.Dire("regler\tmenu.touche\t1");  // prend la place de « Soigner »
    b.Dire("ferme");
    appuie(0x71);
    CHECK(b.O("player.god").on && Count("SET_ENTITY_HEALTH") == 1);
    appuie(0x71);
    CHECK(!b.O("player.god").on);
    g_sons.clear();
    appuie(0x2E);
    CHECK(g_sons == std::vector<bool>{false});  // rien ou revenir
    // sans son ; puis sans raccourcis ; puis une touche enlevee
    b.Dire("ouvre");
    b.Dire("regler\tmenu.son\t0");
    b.Dire("ferme");
    appuie(0x2E);
    CHECK(g_sons.size() == 1);
    b.Dire("ouvre");
    b.Dire("regler\tmenu.raccourcis\t0");
    b.Dire("ferme");
    appuie(0x71);
    CHECK(!b.O("player.god").on);
    b.Dire("ouvre");
    b.Dire("regler\tmenu.raccourcis\t1");
    b.Dire("agir\tmenu.sans.113");
    CHECK(b.Message() == "F2 : ne fait plus rien." && !b.Ligne("O", "menu.touche.113"));
    b.Dire("ferme");
    appuie(0x71);
    CHECK(!b.O("player.god").on);
    for (int k = 0; k < 10; ++k) b.Image(250);
    CHECK(Contient(b.dossier.Texte("hnh_aides.txt"), "touche veh.neuf 114\n") && !Contient(b.dossier.Texte("hnh_aides.txt"), " 113\n"));
    CHECK(!Contient(b.dossier.Texte("hnh_aides.txt"), "recent veh"));  // une touche ne remplit pas « Dernières utilisées »
}

// Le dernier vehicule, le prefere, et « comme neuf ».
void Vehicules() {
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", "1");  // comme dans une vraie partie (jouer-mods.ps1)
    static std::vector<std::vector<std::uint64_t>> demandes;
    demandes.clear();
    constexpr std::uint64_t kDepanneuse = 0x3F0D910B190DB6FCull;  // sa vraie cle : la liste lui donne le nom que le jeu affiche
    {
        Banc b;
        static std::uint64_t tache[32];
        b.fx.t.SetScriptCall([] { return true; }, [](std::uint32_t, std::uint32_t, const std::uint64_t* a, std::uint32_t n, std::uint64_t* r, std::uint32_t) {
            demandes.emplace_back(a, a + n);
            *r = reinterpret_cast<std::uint64_t>(&tache[8]);
            return SHVI_OK;
        });
        b.fx.api.script_object_pin = [](std::uint64_t, std::uint64_t*) { return SHVI_OK; };
        b.fx.api.script_object_unpin = [](std::uint64_t) { return SHVI_OK; };
        b.fx.t.SetPin([](std::uint64_t t, std::uint64_t* p) { *p = t; return SHVI_OK; }, [](std::uint64_t) { return SHVI_OK; });
        b.fx.t.Refresh();
        b.fx.t.SetModelList({"towtruck  0x3F0D910B190DB6FC", "0x52"});
        const auto agir = [&](const char* id) { b.Dire(std::string("agir\t") + id); };
        std::uint64_t moi = PackXY(10.0f, 20.0f), lui = PackXY(900.0f, 20.0f);
        g_faux[H("GET_ENTITY_COORDS")] = [&](const std::vector<std::uint64_t>& a) { return a[0] == kVeh.lo ? lui : moi; };
        g_results[H("GET_ENTITY_FORWARD_VECTOR")] = {PackXY(1.0f, 0.0f), F(0.0f)};
        b.O("spawn.distance").f = 6.0f;
        // jamais monte dans un vehicule : chacune dit quoi faire
        for (const char* id : {"veh.appeler", "veh.preferee", "veh.garderpreferee", "veh.neuf"}) {
            agir(id);
            CHECK(Contient(b.Message(), "d'abord") && b.Ton() == "non");
        }
        CHECK(demandes.empty() && Count("SET_ENTITY_COORDS_NO_OFFSET") == 0 && Count("SET_VEHICLE_FIXED") == 0 && b.Valeur("menu.preferee") == "Aucun");
        // il en prend un, le garde, et en descend
        g_results[H("GET_ENTITY_MODEL")] = {kDepanneuse};
        g_results[H("DOES_ENTITY_EXIST")] = {1};
        b.AuVolant();
        b.Image(16);
        agir("veh.appeler");
        CHECK(b.Message() == "Tu es déjà dans un véhicule : descends d'abord." && b.Ton() == "non" && Count("SET_ENTITY_COORDS_NO_OFFSET") == 0);
        agir("veh.garderpreferee");
        const std::string nom = "Dépanneuse Interstate Yankee (1980)";
        CHECK(b.Message() == "Véhicule préféré : " + nom + "." && b.Ton() == "ok" && b.Valeur("menu.preferee") == nom);
        // le meme mot que dans la liste, meme quand elle montre une autre categorie ; et celui d'un modele que le jeu ne nomme pas
        b.fx.t.RegarderVehicules();
        b.Image(16);
        CHECK(b.fx.t.NomDuModele(0x52) == "Modèle sans nom n° 1" && b.fx.t.NomDuModele(0x53) == "Gardé (sans nom connu)");
        for (const char* rang : {"0", "1"}) {
            b.Dire(std::string("regler\tspawn.category\t") + rang);
            b.Image(16);
            CHECK(b.Valeur("menu.preferee") == nom);
        }
        g_results[H("GET_VEHICLE_PED_IS_USING")] = {0, 0};
        b.Image(16);
        agir("veh.appeler");
        CHECK(b.Message() == "Ton dernier véhicule est devant toi." && b.Ton() == "ok");
        const Call* c = Last("SET_ENTITY_COORDS_NO_OFFSET");
        CHECK(c && c->args[0] == kVeh.lo && c->args[2] == PackXY(16.0f, 20.0f) && Last("SET_VEHICLE_ON_GROUND_PROPERLY")->args[0] == kVeh.lo && demandes.empty());
        // trop loin pour le remettre a neuf ; a cote, oui, et sur ses roues s'il est retourne
        agir("veh.neuf");
        CHECK(Contient(b.Message(), "d'abord") && Count("SET_VEHICLE_FIXED") == 0);
        lui = PackXY(15.0f, 20.0f);
        g_results[H("GET_ENTITY_UPRIGHT_VALUE")] = {F(-1.0f)};
        const int poses = Count("SET_VEHICLE_ON_GROUND_PROPERLY");
        agir("veh.neuf");
        CHECK(b.Message() == "Véhicule comme neuf : réparé et lavé, sur ses roues." && b.Ton() == "ok" && Last("SET_VEHICLE_FIXED")->args[0] == kVeh.lo && Last("SET_VEHICLE_DIRT_LEVEL")->args[0] == kVeh.lo);
        CHECK(Count("SET_VEHICLE_ON_GROUND_PROPERLY") == poses + 1);
        b.AuVolant();
        for (const auto& [droit, vite] : {std::pair<float, float>{1.0f, 0.0f}, {-1.0f, 40.0f}}) {  // deja droit, ou en route : on ne le pose pas
            g_results[H("GET_ENTITY_UPRIGHT_VALUE")] = {F(droit)};
            g_results[H("GET_ENTITY_SPEED")] = {F(vite)};
            agir("veh.neuf");
            CHECK(b.Message() == "Véhicule comme neuf : réparé et lavé." && Count("SET_VEHICLE_ON_GROUND_PROPERLY") == poses + 1);
        }
        g_results[H("GET_VEHICLE_PED_IS_USING")] = {0, 0};
        b.Image(16);
        // le jeu l'a enleve : un pareil apparait ; le prefere aussi
        g_results[H("DOES_ENTITY_EXIST")] = {0};
        agir("veh.appeler");
        CHECK(demandes.size() == 1 && demandes[0][0] == kDepanneuse && b.Ton() == "info" && b.Message() == "Véhicule : demandé au jeu…");
        for (int k = 0; k < 60; ++k) b.Image(250);
        agir("veh.preferee");
        CHECK(demandes.size() == 2 && demandes[1][0] == kDepanneuse);
        for (int k = 0; k < 10; ++k) b.Image(250);
        CHECK(Contient(b.dossier.Texte("hnh_aides.txt"), "voiture 3f0d910b190db6fc\n"));
        // garde d'une partie a l'autre
        Fixture autre;
        Fenetre g(autre.t);
        g.Dossier(b.dossier.Nom());
        CHECK(autre.t.aides.preferee == kDepanneuse && Contient(g.Modele(), "O\tmenu.preferee\ti\tue\t" + nom + "\t"));  // sa liste est vide : le nom vient de la table
    }
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", "");
    Banc b;  // ce jeu-ci ne sait pas faire apparaitre : dit, rien ne part
    b.fx.t.aides.preferee = kDepanneuse;
    b.Dire("agir\tveh.preferee");
    CHECK(Contient(b.Message(), "ne sait pas faire apparaître") && b.Ton() != "ok");
}

// Revenir d'ou l'on vient : aller, retour, et retour encore.
void Retour() {
    Banc b;
    g_results[H("DOES_ENTITY_EXIST")] = {1};
    std::uint64_t moi = PackXY(10.0f, 20.0f);
    g_faux[H("GET_ENTITY_COORDS")] = [&](const std::vector<std::uint64_t>&) { return moi; };
    g_results[H("GET_ENTITY_HEADING")] = {F(1.5f)};
    const auto agir = [&](const char* id) { b.Dire(std::string("agir\t") + id); };
    const auto posees = [] { return Count("SET_ENTITY_COORDS_NO_OFFSET"); };
    agir("tp.retour");
    CHECK(b.Message() == "Téléporte-toi d'abord : ce bouton te ramène d'où tu viens." && b.Ton() == "non" && posees() == 0);
    agir("tp.waypoint");  // pas de point sur la carte : pas un depart
    for (int k = 0; k < 30; ++k) b.Image(250);
    agir("tp.retour");
    CHECK(b.Ton() == "non" && posees() == 0);
    agir("tp.go");
    moi = PackXY(3000.0f, 20.0f);  // il y est
    for (int k = 0; k < 4; ++k) b.Image(100);
    agir("tp.retour");
    CHECK(posees() == 1 && Last("SET_ENTITY_COORDS_NO_OFFSET")->args[2] == PackXY(10.0f, 20.0f) && Last("SET_ENTITY_HEADING")->args[2] == F(1.5f) && b.Ton() == "ok" && Contient(b.Message(), "2\xC2\xA0""990\xC2\xA0m"));
    CHECK(Last("FREEZE_ENTITY_POSITION")->args[2] == 1);  // loin : tenu le temps que le decor arrive
    moi = PackXY(10.0f, 20.0f);
    b.Image(1000);
    CHECK(Last("FREEZE_ENTITY_POSITION")->args[2] == 1);
    b.Image(600);
    CHECK(Last("FREEZE_ENTITY_POSITION")->args[2] == 0);
    const int figes = Count("FREEZE_ENTITY_POSITION");
    for (int k = 0; k < 10; ++k) b.Image(250);
    CHECK(Count("FREEZE_ENTITY_POSITION") == figes);
    agir("tp.retour");
    CHECK(posees() == 2 && Last("SET_ENTITY_COORDS_NO_OFFSET")->args[2] == PackXY(3000.0f, 20.0f));
    // parti au volant, revenu a pied : un demi-metre plus haut, le milieu d'une voiture est plus bas
    g_results[H("GET_ENTITY_COORDS")] = {0, F(5.0f)};
    b.AuVolant();
    moi = PackXY(500.0f, 20.0f);
    b.Image(16);
    agir("tp.go");
    moi = PackXY(3000.0f, 20.0f);
    g_results[H("GET_VEHICLE_PED_IS_USING")] = {0, 0};
    for (int k = 0; k < 4; ++k) b.Image(100);
    agir("tp.retour");
    CHECK(Last("SET_ENTITY_COORDS_NO_OFFSET")->args[2] == PackXY(500.0f, 20.0f) && Last("SET_ENTITY_COORDS_NO_OFFSET")->args[3] == F(5.5f));
    agir("tp.retour");
    // un petit pas ne compte pas comme un voyage
    moi = PackXY(3000.0f, 20.0f);
    b.Image(16);
    agir("tp.forward");
    moi = PackXY(3005.0f, 20.0f);
    for (int k = 0; k < 30; ++k) b.Image(250);
    agir("tp.retour");
    CHECK(Last("SET_ENTITY_COORDS_NO_OFFSET")->args[2] == PackXY(3000.0f, 20.0f));
}

// La recherche ne propose que ce que le menu montre.
void Suivies() {
    Banc b;
    const std::size_t avant = b.Ligne("L", "menu.cherche")->size();
    b.O("player.keepvitals").cachee = true;
    b.Dire("ferme");
    b.Dire("ouvre");
    CHECK(b.Ligne("L", "menu.cherche")->size() == avant - 1);
}

// Les endroits gardes : a quelle distance ils sont, pas deux nombres.
void Endroits() {
    for (const bool anglais : {false, true}) {
        Banc b(true, anglais);
        const auto dit = [&](const char* fr, const char* en) { return std::string(anglais ? en : fr); };
        std::uint64_t moi = PackXY(10.0f, 20.0f);
        g_faux[H("GET_ENTITY_COORDS")] = [&](const std::vector<std::uint64_t>&) { return moi; };
        const auto ou = [&](int k) { return (*b.Ligne("L", "tp.slot"))[static_cast<std::size_t>(k) + 1]; };
        b.Dire("regler\ttp.slot\t1");
        b.Dire("agir\ttp.save");
        b.Image(300);
        CHECK(ou(2) == dit("n° 2 : ici", "No. 2: here") && ou(1) == dit("n° 1 : libre", "No. 1: empty"));
        moi = PackXY(354.0f, 20.0f);
        b.Image(300);
        CHECK(ou(2) == dit("n° 2 : à 340\xC2\xA0m", "No. 2: 340\xC2\xA0m away"));
        moi = PackXY(1210.0f, 20.0f);
        b.Image(300);
        CHECK(ou(2) == dit("n° 2 : à 1,2\xC2\xA0km", "No. 2: 1.2\xC2\xA0km away"));
        g_results[H("PLAYER_PED_ID")] = {0, 0};  // plus personne dans le monde : les nombres, comme avant
        b.Image(300);
        CHECK(ou(2) == dit("n° 2 : X 10, Y 20", "No. 2: X 10, Y 20"));
    }
}

// Une partie de plus, avec le meme dossier.
struct Partie {
    Fixture fx;
    Fenetre f{fx.t};
    std::uint32_t n = 0;
    explicit Partie(const Dossier& d) { f.Dossier(d.Nom()); }
    void Passe(std::uint32_t ms) { for (std::uint32_t t = 0; t < ms; t += 50) { fx.Frame(50); f.Suite(fx.now); } }
    std::string Dire(const std::string& ordre) {  // rend ce que la fenetre dit
        Ordre o;
        CHECK(trainer::hnh::LireOrdre(std::to_string(++n) + "\t" + ordre, o));
        f.Faire(o);
        for (const auto& l : fen::Lire(f.Modele())) if (l[0] == "M") return l[3];
        return {};
    }
    bool On(const char* id) { return fx.t.Find(id)->on; }
};

void Prochain() {
    const Dossier d;
    const auto texte = [&] { return d.Texte("hnh_aides.txt"); };
    {
        Partie p(d);
        for (const char* o : {"ouvre", "regler\tplayer.god\t1", "regler\tplayer.moverate\t2", "regler\tplayer.regen\t3", "regler\tplayer.freeze\t1", "regler\ttp.noclip\t1", "regler\ttime.pause\t1"}) p.Dire(o);
        CHECK(p.On("player.god") && p.On("player.fastrun") && p.On("player.freeze"));
        p.Passe(2500);
        const std::string s = texte();
        CHECK(Contient(s, "allume player.god\n") && Contient(s, "allume player.fastrun\n") && Contient(s, "valeur player.moverate 2.0000\n") && Contient(s, "valeur player.regen 3.0000\n") && Contient(s, "essai 0\n"));
        CHECK(!Contient(s, "allume tp.noclip") && !Contient(s, "allume player.freeze") && !Contient(s, "allume time.pause"));  // jamais ce qui bloque, ni l'heure
    }
    {   // le lancement d'apres : au bout de huit secondes, pas pendant un chargement, et rien de ce qui ne se garde pas
        Partie p(d);
        g_results[H("GET_IS_LOADING_SCREEN_ACTIVE")] = {1};
        p.Passe(12000);
        CHECK(!p.On("player.god"));
        g_results.erase(H("GET_IS_LOADING_SCREEN_ACTIVE"));
        p.Passe(3000);
        CHECK(p.On("player.god") && p.On("player.fastrun") && p.fx.t.Find("player.moverate")->f == 2.0f && p.fx.t.Find("player.regen")->f == 3.0f && !p.On("player.freeze") && !p.On("tp.noclip"));
        CHECK(Contient(texte(), "essai 1\n") && p.Dire("ouvre") == "Réglages de la dernière fois remis : 4.");
        p.Passe(61000);
        CHECK(Contient(texte(), "essai 0\n") && Contient(texte(), "allume player.god\n"));
    }
    { Partie p(d); p.Passe(7000); CHECK(!p.On("player.god")); p.Passe(3000); CHECK(p.On("player.god") && Contient(texte(), "essai 1\n")); }
    {   // le jeu s'est arrete dans la minute : la fois d'apres, rien tout seul ; un clic remet tout
        Partie p(d);
        p.Passe(20000);
        CHECK(!p.On("player.god") && Contient(texte(), "essai 1\n") && Contient(texte(), "allume player.god\n"));  // la marque reste jusqu'a « Remettre »
        CHECK(p.Dire("ouvre").rfind("Tes réglages n'ont pas été remis", 0) == 0);
        CHECK(p.Dire("agir\tmenu.remettre") == "Tes réglages se remettent…");
        p.Passe(2000);
        CHECK(p.On("player.god") && p.On("player.fastrun"));
        p.Passe(61000);
    }
    {   // « Tout éteindre » vide aussi ce qui etait garde
        Partie p(d);
        p.Passe(10000);
        CHECK(p.On("player.god"));
        p.Dire("ouvre");
        p.Dire("agir\tmenu.alloff");
        p.Passe(2000);
        CHECK(!Contient(texte(), "allume ") && !Contient(texte(), "valeur "));
        p.Dire("regler\tplayer.god\t1");
        CHECK(p.Dire("regler\tmenu.garder\t0") == "Retrouver mes réglages : désactivé.");
        p.Passe(62000);
        CHECK(Contient(texte(), "garder 0\n") && Contient(texte(), "essai 0\n"));
    }
    {   // la case est decochee : rien ne revient
        Partie p(d);
        p.Passe(20000);
        CHECK(!p.On("player.god"));
    }
    {   // une ligne changee avant les huit secondes ne fait rien oublier
        d.Ecrire("hnh_aides.txt", "garder 1\nallume player.god\n");
        Partie p(d);
        p.Passe(1000);
        p.Dire("ouvre");
        p.Dire("regler\tplayer.noragdoll\t1");
        p.Passe(4000);
        CHECK(Contient(texte(), "allume player.god\n") && !p.On("player.god"));
        p.Passe(8000);
        CHECK(p.On("player.god") && Contient(texte(), "allume player.god\n") && Contient(texte(), "allume player.noragdoll\n"));
    }
    {   // « Tout éteindre » avant que tout soit remis : rien ne se rallume derriere
        d.Ecrire("hnh_aides.txt", "garder 1\nallume player.god\n");
        Partie p(d);
        p.Passe(3000);
        p.Dire("ouvre");
        p.Dire("agir\tmenu.alloff");
        p.Passe(12000);
        CHECK(!p.On("player.god") && !Contient(texte(), "allume "));
    }
    {   // deja allume par le launcher : rien a refaire, rien a dire
        d.Ecrire("hnh_aides.txt", "garder 1\nallume player.god\nallume pas.la\nallume tp.noclip\nvaleur player.regen 1e30\n");
        Partie p(d);
        p.Passe(1000);
        p.fx.t.Set("player.god", true);
        p.Passe(12000);
        CHECK(p.On("player.god") && !p.On("tp.noclip") && p.fx.t.Find("player.regen")->f == p.fx.t.Find("player.regen")->fmax);
    }
}

// Rien de branche, personne dans le monde : la page se montre, et rien n'est appele.
void Rien() {
    Banc b(false);
    const std::size_t avant = g_calls.size();
    b.f.LesAides().enfoncee = [](int) { return true; };
    b.f.LesAides().devant = [] { return true; };
    b.f.LesAides().son = [](bool) {};
    b.Dire("agir\tmenu.conseilles");
    b.Dire("agir\tmenu.remettre");
    CHECK(b.Message() == "Rien n'est gardé pour l'instant.");
    b.Dire("ferme");
    for (int k = 0; k < 100; ++k) b.Image(250);
    CHECK(g_calls.size() == avant && !Rangees(b).empty());
}

void Tout() {
    Chercher();
    Dernieres();
    Touches();
    Vehicules();
    Retour();
    Suivies();
    Endroits();
    Prochain();
    Rien();
}

}  // namespace aid
