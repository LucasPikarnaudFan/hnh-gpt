// HNH : les vehicules par categorie (samples/trainer/hnh_vehicules.hpp), sans le jeu. Inclus par trainer_tests.cpp, dont il prend le jeu imite.
#pragma once
#include "hnh_fenetre_tests.hpp"  // une fenetre ouverte (fen::Banc)

namespace veh {

using trainer::hnh::vehicules::Categorie;
using trainer::hnh::vehicules::kCategories;
using trainer::hnh::vehicules::PourRanger;
using trainer::hnh::vehicules::Ranger;
namespace v = trainer::hnh::vehicules;

std::string Ligne(const char* mot, std::uint64_t cle) {
    char b[96];
    std::snprintf(b, sizeof(b), "%s%s0x%016llX", mot, *mot ? "  " : "", static_cast<unsigned long long>(cle));
    return b;
}
// La liste livree avec le menu, celle que le joueur a.
std::vector<std::string> Livree() {
    std::vector<std::string> l;
    const auto ou = std::filesystem::path(__FILE__).parent_path().parent_path() / "samples" / "trainer" / "trainer_models_vehicles.txt";
    if (std::FILE* f = std::fopen(ou.string().c_str(), "rb")) {
        char b[256];
        while (std::fgets(b, sizeof(b), f)) {
            std::string s = b;
            while (!s.empty() && (s.back() == '\n' || s.back() == '\r' || s.back() == ' ')) s.pop_back();
            if (!s.empty()) l.push_back(s);
        }
        std::fclose(f);
    } else std::printf("  liste introuvable : %s\n", ou.string().c_str());
    return l;
}
std::uint64_t Cle(const char* mot) {
    const auto* f = v::FicheDuMot(mot);
    CHECK(f);
    return f ? f->cle : 0;
}
// Le rang d'une categorie dans la ligne du menu, par le debut de son nom ; -1 : elle n'y est pas.
int Rang(Fixture& fx, const std::string& nom) {
    const auto& o = fx.t.Find("spawn.category")->options;
    for (std::size_t k = 0; k < o.size(); ++k) if (o[k].rfind(nom + " (", 0) == 0) return static_cast<int>(k);
    return -1;
}
bool Aller(Fixture& fx, const std::string& nom) {
    auto& c = *fx.t.Find("spawn.category");
    c.i = Rang(fx, nom);
    return c.i >= 0 && fx.t.Activate(c) && c.i == Rang(fx, nom);
}
bool Montre(const Fixture& fx, const std::string& nom) {
    const auto l = fx.t.LeParc().Noms();
    return std::find(l.begin(), l.end(), nom) != l.end();
}

// Une fiche par vehicule de la liste livree, chaque nom une seule fois dans chaque langue.
void Table() {
    std::set<std::uint64_t> cles, livrees;
    std::set<std::string> mots, fr, en;
    std::set<Categorie> vues;
    const auto propre = [](const char* s) { return s[0] && !std::strpbrk(s, "\t\n|="); };
    for (const auto& f : v::kVehicules) {
        const bool bon = f.cle > 0xFFFFFFFFull && cles.insert(f.cle).second && mots.insert(f.mot).second && propre(f.fr) && (!f.en || propre(f.en)) && fr.insert(f.fr).second &&
                         en.insert(f.en ? f.en : f.fr).second && f.categorie < Categorie::kCombien;
        if (!bon) std::printf("  fiche %s : a revoir\n", f.mot);
        CHECK(bon);
        vues.insert(f.categorie);
    }
    CHECK(vues.size() == std::size(kCategories));
    for (const auto& c : kCategories) CHECK(propre(c.fr) && propre(c.en));
    for (const std::string& l : Livree())
        if (l[0] != '#') livrees.insert(trainer::ParseHashEntry(l));
    CHECK(livrees.size() == 327 && livrees == cles);
    CHECK(PourRanger("Übermacht") == "ubermacht" && PourRanger("ÉPANDEUR à") == "epandeur a" && PourRanger("Bison 900") < PourRanger("Bison 1800"));
    CHECK(PourRanger("Bison") < PourRanger("Bison 4") && PourRanger("Modèle") == "modele");
    CHECK(v::EstSpecial("bus2_dmg") && v::EstSpecial("bus2_frag2") && !v::EstSpecial("sandking_4dr") && !v::EstSpecial("sultan"));
}

// Chaque vehicule dans une seule categorie, aucune categorie vide, l'ordre demande, l'ordre alphabetique ; et la case.
void Rangement() {
    Fixture fx;
    fx.t.SetModelList(Livree());
    auto &c = *fx.t.Find("spawn.category"), &m = *fx.t.Find("spawn.model");
    CHECK(c.options.size() == std::size(kCategories) && c.options.front() == "Sportives (27)" && c.options.back() == "Autres (40)");
    std::map<std::string, int> places;
    int avant = -1;
    for (int k = 0; k < static_cast<int>(c.options.size()); ++k) {
        c.i = k;
        CHECK(fx.t.Activate(c) && c.i == k);
        const auto quoi = fx.t.LeParc().Categories()[static_cast<std::size_t>(k)];
        const auto noms = fx.t.LeParc().Noms();
        CHECK(static_cast<int>(quoi.first) > avant && quoi.second > 0 && noms.size() == static_cast<std::size_t>(quoi.second) && m.options.size() == noms.size());
        CHECK(std::is_sorted(noms.begin(), noms.end(), [](const std::string& a, const std::string& b) { return PourRanger(a) < PourRanger(b); }));
        avant = static_cast<int>(quoi.first);
        for (const std::string& l : m.options) ++places[l];
    }
    CHECK(places.size() == 325);  // deux modeles speciaux attendent la case
    for (const auto& [l, n] : places) CHECK(n == 1);

    CHECK(!fx.t.Find("spawn.special")->on && Aller(fx, "Bus et services") && m.options.size() == 5 && !Montre(fx, "Bus 2 (abîmé)"));
    CHECK(fx.t.Set("spawn.special", true) && m.options.size() == 7 && Montre(fx, "Bus 2 (abîmé)") && Montre(fx, "Bus 2 (épave)") && Rang(fx, "Bus et services") == c.i);
    CHECK(c.options[static_cast<std::size_t>(c.i)] == "Bus et services (7)");
    CHECK(fx.t.Set("spawn.special", false) && m.options.size() == 5);

    // une categorie que la case remplit seule disparait avec elle, et le menu montre autre chose
    fx.t.SetModelList({"bus2_dmg  0x04183F18C5BB63B7", "sultan  0x17E47FD641C94862"});
    CHECK(c.options == std::vector<std::string>{"Sportives (1)"});
    CHECK(fx.t.Set("spawn.special", true) && c.options.size() == 2 && Aller(fx, "Bus et services"));
    CHECK(fx.t.Set("spawn.special", false) && c.options == std::vector<std::string>{"Sportives (1)"} && c.i == 0 && m.options.size() == 1);
    fx.t.SetModelList({});
    CHECK(c.options.size() == 1 && m.options.size() == 1 && c.i == 0 && m.i == 0 && fx.t.LeParc().Noms().empty());
}

// Le dernier vehicule choisi dans chaque categorie.
void Memoire() {
    Fixture fx;
    fx.t.SetModelList(Livree());
    auto& m = *fx.t.Find("spawn.model");
    CHECK(Aller(fx, "Motos") && m.i == 0);
    m.i = 3;
    const std::string moto = m.options[3];
    CHECK(Aller(fx, "Avions") && m.i == 0);
    m.i = 2;
    fx.Frame();
    const std::string avion = m.options[2];
    CHECK(Aller(fx, "Motos") && m.i == 3 && m.options[3] == moto && Aller(fx, "Avions") && m.i == 2 && m.options[2] == avion && Aller(fx, "Vélos") && m.i == 0);
    // le meme vehicule reste choisi quand la liste bouge sous lui
    CHECK(Aller(fx, "Bus et services"));
    m.i = 4;
    const std::string bus = m.options[4];
    CHECK(fx.t.Set("spawn.special", true) && m.options[static_cast<std::size_t>(m.i)] == bus && fx.t.Set("spawn.special", false) && m.i == 4);
}

// Dans la fenetre : les deux lignes, le message, les deux langues.
void Langues() {
    for (const bool anglais : {false, true}) {
        fen::Banc b(true, anglais);
        b.fx.t.SetModelList(Livree());
        b.Image(400);
        const auto dit = [&](const char* fr, const char* en) { return std::string(anglais ? en : fr); };
        const auto noms = [&](const char* id) {
            const auto* l = b.Ligne("L", id);
            return l ? std::vector<std::string>(l->begin() + 2, l->end()) : std::vector<std::string>();
        };
        CHECK(noms("spawn.category").size() == std::size(kCategories) && noms("spawn.category")[0] == dit("Sportives (27)", "Sports cars (27)") && noms("spawn.model").size() == 27);
        CHECK(noms("spawn.model").front() == "Albany V-STR" && noms("spawn.model").back() == "Übermacht Sentinel (1985)");
        b.Dire("regler\tspawn.category\t10");
        CHECK(b.Message() == dit("Catégorie : Motos (15).", "Category: Motorcycles (15).") && b.Ton() == "ok" && b.Valeur("spawn.category") == "10");
        CHECK(noms("spawn.model").size() == 15 && noms("spawn.model").front() == "Dinka Double-T" && b.Valeur("spawn.model") == "0");
        b.Dire("regler\tspawn.model\t1");
        CHECK(b.Message().rfind(dit("Véhicule : Dinka Enduro (1972).", "Vehicle: Dinka Enduro (1972)."), 0) == 0 && b.Valeur("spawn.model") == "1");
        b.Dire("regler\tspawn.special\t1");
        CHECK(b.O("spawn.special").on && b.Valeur("spawn.special") == "1" && b.Valeur("spawn.category") == "10" && b.Valeur("spawn.model") == "1");
        CHECK(noms("spawn.category")[18] == dit("Bus et services (7)", "Buses and services (7)"));
        // la langue change en cours de route : les noms suivent, le choix reste
        b.fx.t.SetEnglish(!anglais);
        b.Image(400);
        b.Image(400);
        CHECK(noms("spawn.category")[10] == dit("Motorcycles (15)", "Motos (15)") && b.Valeur("spawn.category") == "10" && b.Valeur("spawn.model") == "1");
        b.fx.t.SetModelList({});  // un fichier absent ou vide
        b.Image(400);
        CHECK(noms("spawn.category") == std::vector<std::string>{dit("(empty list)", "(liste vide)")} && noms("spawn.model") == noms("spawn.category"));
    }
}

// Le jeu dit la classe : seulement quand la page est ouverte, quelques-uns par image, une seule fois chacun.
void ParLeJeu() {
    Fixture fx;
    const char* const kClasse = v::kLaClasse;
    std::map<std::uint64_t, std::uint64_t> classes;
    std::set<std::uint64_t> inconnus;
    for (const char* n : {v::kLaClasse, v::kVoiture, v::kAvion, v::kQuad, v::kHelico, v::kVelo, v::kDeuxRoues}) g_bound.insert(H(n));
    g_faux[H("IS_MODEL_A_VEHICLE")] = [&](const std::vector<std::uint64_t>& a) { return inconnus.count(a[0]) ? 0u : 1u; };
    g_faux[H(kClasse)] = [&](const std::vector<std::uint64_t>& a) { const auto it = classes.find(a[0]); return it == classes.end() ? 0u : it->second; };
    const std::uint64_t sansNom = 0x1111222233334444ull, compacte = 0x2222333344445555ull, vide = 0x3333444455556666ull;
    g_faux[H(v::kVoiture)] = [&](const std::vector<std::uint64_t>& a) { return a[0] == compacte || a[0] == Cle("asterope2") ? 1u : 0u; };
    classes = {{Cle("sultan"), 19}, {sansNom, 6}, {Cle("trailerfuel"), 11}, {Cle("tractor2"), 11}, {Cle("airtug"), 11}, {Cle("reclaimer"), 29}, {Cle("train"), 21},
               {Cle("greta"), 1}, {Cle("banshee"), 6}, {Cle("animus"), 26}, {Cle("woodland"), 31}};
    inconnus = {Cle("banshee")};
    auto liste = Livree();
    for (const std::uint64_t k : {sansNom, compacte, vide}) liste.push_back(Ligne("", k));
    fx.t.SetModelList(liste);
    for (int k = 0; k < 30; ++k) fx.Frame();
    CHECK(Count(kClasse) == 0);
    fx.t.Find("spawn.category")->i = Rang(fx, "Motos");
    fx.Frame();
    fx.t.Find("spawn.model")->i = 5;
    CHECK(Count(kClasse) == 0);
    fx.t.RegarderVehicules();
    int avant = 0, images = 0;
    for (; images < 40; ++images) {
        fx.Frame();
        const int n = Count("IS_MODEL_A_VEHICLE");
        CHECK(n - avant <= 16);
        if (n == avant) break;
        avant = n;
    }
    CHECK(images == 21 && avant == 330 && Count(kClasse) == 329);  // 330 modeles, 16 par image ; un que le jeu ne connait pas
    fx.t.RegarderVehicules();
    fx.Frame();
    CHECK(Count(kClasse) == 329);  // une fois pour toutes
    CHECK(fx.t.Find("spawn.category")->i == Rang(fx, "Motos") && fx.t.Find("spawn.model")->i == 5);  // ce qu'il avait choisi reste choisi

    const auto dans = [&](const char* ou, const std::string& nom) { return Aller(fx, ou) && Montre(fx, nom); };
    CHECK(dans("Militaires", "Emperor Sultan") && dans("Sportives", "Modèle sans nom n° 1") && dans("Berlines", "BF Greta") && dans("Tout-terrain et pick-up", "Vapid Reclaimer"));
    CHECK(dans("Sportives", "Bravado Banshee") && dans("Remorques", "Remorque de carburant") && dans("Chantier et agricole", "Tracteur Jack Sheepe Fieldmaster (1999)"));
    CHECK(dans("Utilitaires et camionnettes", "Tracteur à bagages HVY") && dans("Autres", "Train AML 205") && dans("Autres", "Animus") && dans("Autres", "Schyster Woodland (1985)"));
    CHECK(dans("Compactes", "Modèle sans nom n° 2") && dans("Berlines", "Karin Asterope GZ") && dans("Autres", "Modèle sans nom n° 3"));  // fiche vide : notre table, sinon la sorte
    const auto dit = [](const char* mot) { return std::any_of(g_log.begin(), g_log.end(), [mot](const std::string& s) { return s.find(mot) != std::string::npos; }); };
    CHECK(dit("trainer: vehicles: 330 models, 7 sorted by the game") && dit("trainer: vehicles: class 19 VC_MILITARY: sultan") && dit("trainer: vehicles: no class: banshee"));

    using C = Categorie;
    const auto range = [](int classe, const char* mot) { return Ranger(classe, C::kAutre, mot ? v::FicheDuMot(mot) : nullptr); };
    CHECK(range(0, nullptr) == std::pair(C::kAutre, false) && range(8, nullptr) == std::pair(C::kMoto, true) && range(22, nullptr).first == C::kToutTerrain && range(40, "sultan").first == C::kSport);
    CHECK(range(17, "shuttle") == std::pair(C::kBus, true) && range(17, "taco") == std::pair(C::kUtilitaire, false) && range(10, "rubble").first == C::kChantier && range(10, "mule").first == C::kCamion);
    CHECK(range(21, "sultan").first == C::kAutre && range(23, "golfcarthotrod").first == C::kUtilitaire && range(27, "stockade").first == C::kCamion && range(27, nullptr).first == C::kAutre);
}

// Toutes les voitures a la classe zero : des fiches vides, pas des compactes. Celles que personne ne connait restent dans « Autres ».
void FichesVides() {
    Fixture fx;
    for (const char* n : {v::kLaClasse, v::kVoiture}) g_bound.insert(H(n));
    g_faux[H("IS_MODEL_A_VEHICLE")] = [](const std::vector<std::uint64_t>&) { return 1u; };
    g_faux[H(v::kVoiture)] = [](const std::vector<std::uint64_t>&) { return 1u; };
    fx.t.SetModelList(Livree());
    fx.t.RegarderVehicules();
    for (int k = 0; k < 30; ++k) fx.Frame();
    CHECK(Count(v::kLaClasse) == 327 && Aller(fx, "Compactes") && fx.t.LeParc().Noms() == std::vector<std::string>{"Dinka Blista (1985)"});
    CHECK(fx.t.Find("spawn.category")->options.back() == "Autres (40)");
}

// Une ligne ajoutee a la main marche, comme avant : une cle, un nom et une cle, un nom que nous connaissons ; et « Ajouter les vehicules autour ».
void ALaMain() {
    Fixture fx;
    auto& m = *fx.t.Find("spawn.model");
    fx.t.SetModelList({"# commentaire", "; autre", "", "0x0000000012345678", "mon_bolide  0x1111222233334444", "0x9999888877776666", "sultan", "sultan  0x17E47FD641C94862",
                       "ma_preferee  0x4892BE1F9E76DE37"});
    CHECK(fx.t.LeParc().Tous().size() == 5 && Aller(fx, "Sportives") && fx.t.LeParc().Cles() == (std::vector<std::uint64_t>{0x17E47FD641C94862ull, 0x4892BE1F9E76DE37ull}));
    CHECK(fx.t.LeParc().Noms() == (std::vector<std::string>{"Emperor Sultan", "Ma Preferee"}));
    CHECK(Aller(fx, "Autres") && fx.t.LeParc().Noms() == (std::vector<std::string>{"Mon Bolide", "Modèle sans nom n° 1", "Modèle sans nom n° 2"}));
    CHECK(fx.t.LeParc().Cles() == (std::vector<std::uint64_t>{0x1111222233334444ull, 0x12345678ull, 0x9999888877776666ull}));
    // un nom a lui pour un vehicule deja dans la liste : le sien l'emporte, et il n'y est pas deux fois
    fx.t.SetModelList({"sultan  0x17E47FD641C94862", "0x9999888877776666", "la_mienne  0x17E47FD641C94862", "gros_camion  0x9999888877776666", "sultan  0x17E47FD641C94862"});
    CHECK(fx.t.LeParc().Tous().size() == 2 && Aller(fx, "Sportives") && fx.t.LeParc().Noms() == std::vector<std::string>{"La Mienne"} && fx.t.LeParc().Cles()[0] == 0x17E47FD641C94862ull);
    CHECK(Aller(fx, "Autres") && fx.t.LeParc().Noms() == std::vector<std::string>{"Gros Camion"});

    fx.t.SetModelList({"mon_bolide  0x1111222233334444", "0x12345678", "0x9999888877776666"});
    trainer::hnh::anglais = true;
    CHECK(fx.t.LeParc().Noms()[1] == "Unnamed model no. 1");
    trainer::hnh::anglais = false;

    // un vehicule croise dans la rue : ajoute une seule fois, et le choix ne bouge pas
    m.i = 1;
    g_vehicles = {kVeh};
    g_results[H("GET_ENTITY_MODEL")] = {0x7777666655554444ull};
    CHECK(fx.t.Activate("spawn.collectvehicles") && fx.t.Status() == "Véhicules ajoutés à la liste : 1." && m.options.size() == 4 && m.i == 1);
    CHECK(fx.t.LeParc().Noms().back() == "Modèle sans nom n° 3");
    CHECK(fx.t.Activate("spawn.collectvehicles") && fx.t.Status().find("ils y étaient tous déjà") != std::string::npos && m.options.size() == 4);
}

// Ou il apparait : devant, un avion et un helicoptere plus loin et poses sur le sol, un bateau sur l'eau ou pas du tout.
void Placement() {
    const char* const garde = std::getenv("SHVI_EXPERIMENTAL_VEHICLE");
    const std::string avant = garde ? garde : "";
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", "1");
    static std::vector<std::vector<std::uint64_t>> demandes;
    static float bord;  // l'eau commence a cette abscisse
    static std::map<std::uint64_t, std::uint64_t> autour;  // les vehicules deja la
    static std::uint64_t tache[32];
    const std::uint64_t cle = 0x1111222233334444ull;
    const auto essai = [&](const char* sorte, float eau, float sol, const std::vector<std::uint64_t>& deja = {}, bool arrive = false) {
        Fixture fx;
        demandes.clear();
        bord = eau;
        fx.api.script_object_pin = [](std::uint64_t, std::uint64_t*) { return SHVI_OK; };
        fx.api.script_object_unpin = [](std::uint64_t) { return SHVI_OK; };
        fx.t.SetScriptCall([] { return true; }, [](std::uint32_t, std::uint32_t, const std::uint64_t* a, std::uint32_t n, std::uint64_t* r, std::uint32_t) {
            demandes.emplace_back(a, a + n);
            *r = reinterpret_cast<std::uint64_t>(&tache[8]);
            return SHVI_OK;
        });
        fx.t.SetPin([](std::uint64_t t, std::uint64_t* p) { *p = t; return SHVI_OK; }, [](std::uint64_t) { return SHVI_OK; });
        fx.t.Refresh();
        fx.t.SetModelList({Ligne("", cle)});
        autour.clear();
        for (std::uint64_t k = 0; k < deja.size(); ++k) {
            g_vehicles.push_back({0x900 + k, 1});
            autour[0x900 + k] = deja[k];
        }
        g_results[H("GET_ENTITY_COORDS")] = {0, F(30.0f)};  // il est en (10, 20, 30) et regarde vers +x
        g_faux[H("GET_ENTITY_COORDS")] = [](const std::vector<std::uint64_t>& a) { const auto it = autour.find(a[0]); return it == autour.end() ? PackXY(10.0f, 20.0f) : it->second; };
        g_results[H("GET_ENTITY_FORWARD_VECTOR")] = {PackXY(1.0f, 0.0f), F(0.0f)};
        if (sorte) {
            g_bound.insert(H(sorte));
            g_faux[H(sorte)] = [=](const std::vector<std::uint64_t>& a) { return a[0] == cle ? 1u : 0u; };
        }
        g_faux[H("GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD")] = [=](const std::vector<std::uint64_t>& a) {
            if (shvi_u2f(static_cast<std::uint32_t>(a[1])) < sol) return 0u;  // la question part de dessous le sol
            *reinterpret_cast<float*>(a[2]) = sol;
            return 1u;
        };
        g_faux[H("GET_WATER_HEIGHT_NO_WAVES")] = [](const std::vector<std::uint64_t>& a) {
            if (shvi_u2f(static_cast<std::uint32_t>(a[0])) < bord) return 0u;
            *reinterpret_cast<float*>(a[2]) = 5.0f;
            return 1u;
        };
        std::memset(tache, 0, sizeof(tache));
        CHECK(fx.t.Activate("spawn.vehicle"));
        if (arrive && !demandes.empty()) {  // le jeu l'a cree : sa tache le dit
            g_results[H("DOES_ENTITY_EXIST")] = {1};
            g_vehicles.push_back({tache[13] = 0xA00, tache[14] = 1});
            autour[0xA00] = demandes[0][4];
            fx.Frame(1100);
        }
        return fx.t.Status();
    };
    const auto la = [](float x, float y, float z) {
        const bool bon = demandes.size() == 1 && demandes[0][4] == PackXY(x, y) && static_cast<std::uint32_t>(demandes[0][5]) == F(z);
        if (!bon && !demandes.empty())
            std::printf("  apparu en %.2f %.2f %.2f\n", static_cast<double>(shvi_u2f(static_cast<std::uint32_t>(demandes[0][4]))),
                        static_cast<double>(shvi_u2f(static_cast<std::uint32_t>(demandes[0][4] >> 32))), static_cast<double>(shvi_u2f(static_cast<std::uint32_t>(demandes[0][5]))));
        return bon;
    };
    constexpr float kLoin = 1e6f;  // pas d'eau
    essai(nullptr, kLoin, 28.0f);
    CHECK(la(16.0f, 20.0f, 30.0f));   // une voiture : comme avant
    essai(v::kAvion, kLoin, 28.0f);
    CHECK(la(50.0f, 20.0f, 29.0f));
    essai(v::kAvion, kLoin, 38.0f);
    CHECK(la(50.0f, 20.0f, 39.0f));   // une colline devant : au-dessus d'elle, pas dedans
    CHECK(essai(v::kAvion, kLoin, 28.0f, {PackXY(48.0f, 22.0f)}, true) == "Véhicule : il est là, devant toi.");  // a cinquante metres : il ne dit pas « trop loin »
    CHECK(la(50.0f, -10.0f, 29.0f));  // un avion y est deja : a cote, au large
    essai(v::kHelico, kLoin, 28.0f);
    CHECK(la(25.0f, 20.0f, 29.0f));
    essai(v::kHelico, kLoin, 28.0f, {PackXY(25.0f, 20.0f)});
    CHECK(la(25.0f, 6.0f, 29.0f));
    essai(v::kHelico, kLoin, 10.0f);
    CHECK(la(16.0f, 20.0f, 30.0f));   // le joueur est sur un toit : avec lui, pas dans la rue
    CHECK(essai("IS_THIS_MODEL_A_BOAT", kLoin, 28.0f).rfind("Cherche de l'eau pour ce bateau", 0) == 0 && demandes.empty());
    CHECK(essai("IS_THIS_MODEL_A_BOAT", 23.0f, 28.0f).rfind("Véhicule : demandé au jeu", 0) == 0 && la(24.0f, 20.0f, 5.5f));  // a 14 m : l'eau, et encore de l'eau derriere
    essai("IS_THIS_MODEL_A_BOAT", 23.0f, 28.0f, {PackXY(24.0f, 20.0f)});
    CHECK(la(38.0f, 20.0f, 5.5f));    // la place est prise : plus loin
    essai("IS_THIS_MODEL_A_BOAT", 45.5f, 28.0f);
    CHECK(la(46.0f, 20.0f, 5.5f));    // tout au bout
    Fixture vide;  // un fichier absent
    vide.t.SetModelList({});
    CHECK(vide.t.Activate("spawn.vehicle") && vide.t.Status().rfind("Pas de modèle à faire apparaître", 0) == 0);
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", avant.c_str());
}

void Tout() {
    Table();
    Rangement();
    Memoire();
    Langues();
    ParLeJeu();
    FichesVides();
    ALaMain();
    Placement();
}

}  // namespace veh
