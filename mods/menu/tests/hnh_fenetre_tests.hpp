// HNH : la fenetre du menu, cote menu (samples/trainer/hnh_fenetre.hpp) : ce qu'elle montre, et ce qu'elle fait d'un ordre. Inclus par
// trainer_tests.cpp, dont il prend le jeu imite.
#pragma once
#include "../samples/trainer/hnh_fenetre.hpp"

#include <cmath>
#include <filesystem>
#include <process.h>  // _getpid : deux suites lancees ensemble n'ont plus le meme dossier
#include <limits>

namespace fen {

using trainer::hnh::Fenetre;
using trainer::hnh::Ordre;
using Lignes = std::vector<std::vector<std::string>>;

std::vector<std::string> Couper(const std::string& s, char par) {
    std::vector<std::string> v(1);
    for (char c : s) {
        if (c == par) v.emplace_back();
        else v.back() += c;
    }
    return v;
}
Lignes Lire(const std::string& texte) {
    Lignes l;
    for (const std::string& ligne : Couper(texte, '\n'))
        if (!ligne.empty()) l.push_back(Couper(ligne, '\t'));
    return l;
}
std::size_t Lettres(std::string_view s) {
    return static_cast<std::size_t>(std::count_if(s.begin(), s.end(), [](char c) { return (static_cast<unsigned char>(c) & 0xC0) != 0x80; }));
}

// Un dossier shvi a nous, efface ensuite.
struct Dossier {
    std::filesystem::path ou = std::filesystem::temp_directory_path() / ("hnh-essai-menu-" + std::to_string(_getpid()) + "-" + std::to_string(reinterpret_cast<std::uintptr_t>(this) & 0xFFFFFF));
    Dossier() { std::filesystem::remove_all(ou); std::filesystem::create_directories(ou); }
    ~Dossier() { std::error_code e; std::filesystem::remove_all(ou, e); }
    std::string Nom() const { return ou.string() + "\\"; }
    void Ecrire(const char* nom, const std::string& texte) const {
        std::FILE* f = std::fopen((ou / nom).string().c_str(), "wb");
        std::fwrite(texte.data(), 1, texte.size(), f);
        std::fclose(f);
    }
    std::string Texte(const char* nom) const {
        std::string s;
        if (std::FILE* f = std::fopen((ou / nom).string().c_str(), "rb")) {
            char b[512];
            for (std::size_t n; (n = std::fread(b, 1, sizeof(b), f)) > 0;) s.append(b, n);
            std::fclose(f);
        }
        return s;
    }
};

// Une fenetre ouverte sur le jeu imite.
struct Banc {
    Fixture fx;
    Dossier dossier;
    Fenetre f{fx.t};
    std::uint32_t n = 0;
    Lignes vu;
    explicit Banc(bool bindAll = true, bool anglais = false) : fx(bindAll) {
        if (anglais) dossier.Ecrire("hnh_langue.txt", "en");
        f.Dossier(dossier.Nom());
        Dire("ouvre");
    }
    ~Banc() { fx.t.SetEnglish(false); }
    // Un ordre, puis ce que la fenetre envoie.
    void Dire(const std::string& ordre) {
        Ordre o;
        CHECK(trainer::hnh::LireOrdre(std::to_string(++n) + "\t" + ordre, o) && o.numero == n);
        f.Faire(o);
        Image(16);
    }
    void Image(std::uint32_t ms) {
        fx.Frame(ms);
        const std::string s = f.Suite(fx.now);
        if (!s.empty() && s != "B\n") vu = Lire(s);
    }
    const std::vector<std::string>* Ligne(const char* genre, const std::string& id = {}) const {
        for (const auto& l : vu)
            if (l[0] == genre && (id.empty() || (l.size() > 1 && l[1] == id))) return &l;
        return nullptr;
    }
    std::string Valeur(const std::string& id) const { const auto* l = Ligne("O", id); return l ? (*l)[4] : "?"; }
    std::string Drapeaux(const std::string& id) const { const auto* l = Ligne("O", id); return l ? (*l)[3] : "?"; }
    std::string Message() const { const auto* l = Ligne("M"); return l ? (*l)[3] : ""; }
    std::string Ton() const { const auto* l = Ligne("M"); return l ? (*l)[2] : ""; }
    trainer::Feature& O(const char* id) { return *fx.t.Find(id); }
    void AuVolant() { g_results[H("GET_VEHICLE_PED_IS_USING")] = {kVeh.lo, kVeh.hi}; fx.Frame(); }
};

// Chaque fonction du menu a sa place, une seule, avec tous ses mots dans les deux langues ; et rien d'autre n'y est.
void Textes() {
    Fixture fx;
    std::map<std::string, int> places;
    const auto& volets = trainer::hnh::LesVolets();
    CHECK(volets.size() == 10);
    std::set<std::string> pages;
    const auto propre = [](const char* s) { return s[0] && !std::strpbrk(s, "\t\n|="); };
    for (const auto& v : volets) {
        CHECK(pages.insert(v.id).second && propre(v.fr) && propre(v.en) && propre(v.resume) && propre(v.summary) && v.icone[0]);
        CHECK(!v.rayons.empty() && Lettres(v.resume) <= 115 && Lettres(v.summary) <= 115);
        for (const auto& r : v.rayons) {
            CHECK(propre(r.fr) && propre(r.en) && !r.fiches.empty());
            for (const auto& x : r.fiches) {
                ++places[x.id];
                const bool bon = propre(x.fr) && propre(x.en) && propre(x.aide) && propre(x.help) && Lettres(x.aide) <= 130 && Lettres(x.help) <= 130 &&
                                 Lettres(x.fr) <= 60 && Lettres(x.en) <= 60 && x.boutons.size() <= 3 && x.facteur > 0 && x.min <= x.max && x.pas >= 0;
                if (!bon) std::printf("  fiche %s : un mot manque, ou deborde\n", x.id);
                CHECK(bon);
                for (const auto& b : x.boutons) {
                    ++places[b.id];
                    CHECK(propre(b.fr) && propre(b.en) && Lettres(b.fr) <= 18 && Lettres(b.en) <= 18);
                }
                if (std::string(x.id).rfind("menu.", 0) == 0) continue;
                const trainer::Feature* f = fx.t.Find(x.id);
                if (!f) std::printf("  fiche %s : aucune fonction de ce nom\n", x.id);
                CHECK(f);
                if (!f) continue;
                CHECK((f->kind == trainer::Kind::Action) == (x.verbe[0] != 0) || f->kind == trainer::Kind::Choice);
                CHECK((x.verbe[0] != 0) == (x.verb[0] != 0));
                if (x.lien[0]) CHECK(fx.t.Find(x.lien) && fx.t.Find(x.lien)->kind == trainer::Kind::Toggle);
                if (x.neutre) CHECK(f->kind != trainer::Kind::Action && f->kind != trainer::Kind::Toggle);
            }
        }
    }
    // pas de ligne morte : celles-ci ont fait planter le jeu, ou n'y ont rien fait (parties 55 et 56). « Vider l'endroit » les remplace.
    const std::set<std::string> mortes = {"world.deletepeds", "spawn.deletepeds", "world.deletevehicles", "spawn.deletevehicles", "veh.delete",
                                          "world.gravity", "weapon.fillclip",  // le jeu ne relit pas l'une ; l'autre pouvait le figer, « Remplir » fait son travail
                                          "world.pause"};                      // le jeu en pause arretait aussi ce menu
    for (const auto& f : fx.t.Features()) {
        const int attendu = mortes.count(f.id) ? 0 : 1;
        if (places[f.id] != attendu) std::printf("  %s : %d place(s) dans la fenetre\n", f.id.c_str(), places[f.id]);
        CHECK(places[f.id] == attendu && (!f.blocked || !attendu || f.id == "spawn.vehicle" || f.id == "spawn.vehiclecopy"));
    }
    for (const auto& [id, n] : places) CHECK(mortes.count(id) || (n == 1 && (id.rfind("menu.", 0) == 0 || fx.t.Find(id))));
    // la page de la meteo dit qui gagne, elle ou le reglage du launcher
    const auto ciel = std::find_if(volets.begin(), volets.end(), [](const auto& v) { return std::string(v.fr) == "Météo et heure"; });
    CHECK(ciel != volets.end() && std::strstr(ciel->resume, "gagne sur « Changements de temps »") && std::strstr(ciel->resume, "« Rendre la météo au jeu »"));
    // les mots que tout le monde connait
    const auto nom = [&](const char* id) -> std::string {
        for (const auto& v : volets) for (const auto& r : v.rayons) for (const auto& x : r.fiches) if (!std::strcmp(x.id, id)) return x.fr;
        return {};
    };
    CHECK(nom("player.god") == "God mode (invincible)" && nom("player.neverwanted") == "Jamais recherché" && nom("weapon.autorefill") == "Munitions infinies");
    CHECK(nom("weapon.infclip") == "Sans recharger" && nom("tp.noclip") == "Noclip (voler à travers les murs)" && nom("tp.waypoint") == "Téléporter au point GPS");
    CHECK(nom("veh.repair") == "Réparer le véhicule" && nom("tool.cloner") == "Cloneur de clés" && nom("money.amount") == "Montant");
    CHECK(nom("weather.freeze") == "Garder ce temps" && nom("weather.clear") == "Rendre la météo au jeu");
}

// Le texte envoye : la forme que la fenetre du moteur attend, dans les deux langues.
void Forme() {
    for (bool anglais : {false, true}) {
        Banc b(true, anglais);
        CHECK(b.vu.size() > 200);
        CHECK(b.vu[0] == (std::vector<std::string>{"V", "2", anglais ? "en" : "fr", "100", "94", "1", "1"}));
        const std::string envoye = b.f.Modele();
        CHECK(envoye.back() == '\n' && envoye.size() < 150000);
        int pages = 0, options = 0, choix = 0;
        std::string derniere;
        for (const auto& l : Lire(envoye)) {
            for (const auto& c : l) CHECK(Lettres(c) <= 400);
            if (l[0] == "V") CHECK(l.size() == 7);
            else if (l[0] == "C") { CHECK(l.size() == 5); ++pages; }
            else if (l[0] == "S") CHECK(l.size() == 3 && (l[2] == "0" || l[2] == "1"));
            else if (l[0] == "O") {
                ++options;
                derniere = l[1];
                CHECK(l.size() == 13 && l[2].size() == 1 && std::string("btnci").find(l[2]) != std::string::npos);
                CHECK(l[3].find_first_not_of("udser") == std::string::npos && !l[11].empty() && !l[12].empty());
                if (l[2] == "b" || l[2] == "i") { CHECK(!l[4].empty()); continue; }
                const double v = std::atof(l[4].c_str()), min = std::atof(l[5].c_str()), max = std::atof(l[6].c_str());
                if (!(min <= v && v <= max && (max > min || l[2] == "c"))) std::printf("  %s : %s hors de %s a %s\n", l[1].c_str(), l[4].c_str(), l[5].c_str(), l[6].c_str());
                CHECK(min <= v && v <= max && (max > min || l[2] == "c") && std::atof(l[7].c_str()) >= 0);
            } else if (l[0] == "L") {
                CHECK(l[1] == derniere && l.size() > 2 && l.size() - 3 == static_cast<std::size_t>(std::atof((*b.Ligne("O", l[1]))[6].c_str())));
                for (std::size_t k = 2; k < l.size(); ++k) CHECK(!l[k].empty() && l[k].find("0x") == std::string::npos);
                choix += static_cast<int>(l.size()) - 2;
            } else CHECK(l[0] == "M" || l[0] == "X");
        }
        CHECK(pages == 10 && options > 150 && options < 400 && choix > 150 && choix < 4000);
        CHECK((*b.Ligne("O", "player.god"))[11] == "God mode (invincible)");
        CHECK((*b.Ligne("C", "vehicules"))[3] == (anglais ? "Vehicles" : "Véhicules"));
    }
    CHECK(!trainer::hnh::anglais);
}

// Rien n'est branche : les lignes sont la, eteintes, et rien n'est appele.
void Rien() {
    Banc b(false);
    const std::size_t avant = g_calls.size();
    // une ligne absente le montre, et le dit quand on la touche ; ses boutons aussi
    CHECK(b.vu[0][6] == "0" && b.Drapeaux("player.god") == "ur" && !(*b.Ligne("O", "player.health"))[10].empty());
    CHECK((*b.Ligne("O", "player.god"))[12] == "Absent de cette version du jeu : rien à faire de ton côté.");
    for (const auto& v : trainer::hnh::LesVolets()) for (const auto& r : v.rayons) for (const auto& x : r.fiches) {
        std::vector<std::string> ids{x.id};
        for (const auto& c : x.boutons) ids.push_back(c.id);
        for (const std::string& id : ids) {
            if (id.rfind("menu.", 0) == 0 || b.O(id.c_str()).needs.empty()) continue;
            b.Dire((b.O(id.c_str()).kind == trainer::Kind::Action ? "agir\t" + id : "regler\t" + id + "\t1"));
            CHECK(b.Message().find("absent de cette version du jeu") != std::string::npos || b.Message().find("coupé") != std::string::npos);
            CHECK(b.Ton() == "non" && !b.O(id.c_str()).on);
        }
    }
    b.Dire("agir\tmenu.alloff");
    CHECK(b.Message() == "Rien n'était allumé.");
    CHECK(g_calls.size() == avant);
}

void Ordres() {
    Ordre o;
    for (const char* faux : {"", "1", "x\touvre", "-1\touvre", "1\t", "1\tdetruire\tplayer.god", "1\tagir", "1\tagir\t", "1\tregler\tplayer.god", "1\tregler\tplayer.god\t",
                             "1\tregler\tplayer.god\toui", "1\tregler\tplayer.god\t1\t2", "1\touvre\tx", "99999999999\touvre", "1\tregler\tx\t1 2"})
        CHECK(!trainer::hnh::LireOrdre(faux, o));
    CHECK(trainer::hnh::LireOrdre("7\tregler\ttp.x\t-12.5", o) && o.numero == 7 && o.verbe == Ordre::Regler && o.option == "tp.x" && o.valeur == -12.5);

    Banc b;
    // une case
    b.Dire("regler\tplayer.god\t1");
    CHECK(b.O("player.god").on && b.Valeur("player.god") == "1" && b.vu[0][5] == "2" && b.Message() == "God mode (invincible) : activé." && b.Ton() == "ok");
    CHECK(Count("SET_ENTITY_INVINCIBLE") >= 1);
    b.Dire("agir\tplayer.god");  // le clavier peut aussi la retourner
    CHECK(!b.O("player.god").on && b.Message() == "God mode (invincible) : désactivé." && b.Ton() == "info");
    // un nombre, toujours dans ses bornes
    g_results[H("GET_ENTITY_MAX_HEALTH")] = {200};
    g_results[H("GET_ENTITY_HEALTH")] = {120};
    b.Dire("regler\tplayer.health\t150");
    CHECK(Last("SET_ENTITY_HEALTH")->args[2] == 150 && b.Message() == "Santé : 150.");
    for (const auto& [tape, pris] : {std::pair<const char*, int>{"1e30", 200}, {"-1e30", 1}, {"99999999999999999999", 200}, {"0", 1}, {"57.4", 57}}) {
        b.Dire(std::string("regler\tplayer.health\t") + tape);
        CHECK(b.O("player.health").i == pris && Last("SET_ENTITY_HEALTH")->args[2] == static_cast<std::uint64_t>(pris));
    }
    for (const char* absurde : {"nan", "inf", "-inf", "1e999"}) {
        const int avant = Count("SET_ENTITY_HEALTH");
        b.Dire(std::string("regler\tplayer.health\t") + absurde);
        CHECK(Count("SET_ENTITY_HEALTH") == avant && b.Message() == "Ce n'est pas un nombre." && b.Ton() == "non");
    }
    // une valeur montree dans une autre unite que celle du jeu
    b.Dire("regler\tplayer.alpha\t50");
    CHECK(b.O("player.alpha").i == 128 || b.O("player.alpha").i == 127);
    // une liste : hors de la liste, la derniere
    b.Dire("regler\tweather.type\t9999");
    CHECK(b.O("weather.type").i == static_cast<int>(std::size(trainer::hnh::kTemps)) - 1);
    b.Dire("regler\tweather.type\t-4");
    CHECK(b.O("weather.type").i == 0 && b.Message() == "Temps qu'il fait : Ciel dégagé.");
    // un bouton pose sur une rangee
    b.Dire("agir\tplayer.heal");
    CHECK(b.Message() == "Soigner : c'est fait.");
    // une option inconnue, ou qui n'est pas la : une ligne au journal, rien d'autre
    const std::size_t appels = g_calls.size();
    b.Dire("agir\tplayer.explose");
    b.Dire("regler\tsettings.runblocked\t1");
    b.Dire("regler\tplayer.heal\t1");
    CHECK(AuJournal("option inconnue « player.explose »") && AuJournal("« settings.runblocked »") && !b.fx.t.settings.runBlocked);
    CHECK(g_calls.size() - appels < 400);  // rien que les lectures des images
    // ce qui est coupe le reste, et n'a plus de ligne
    b.Dire("agir\tworld.deletepeds");
    CHECK(AuJournal("option inconnue « world.deletepeds »") && Count("DELETE_PED") == 0);
    // un vehicule qu'on n'a pas
    b.Dire("agir\tveh.repair");
    CHECK(b.Message() == "Monte d'abord dans un véhicule." && Count("SET_VEHICLE_FIXED") == 0);
    b.Dire("regler\tveh.speed\t300");
    CHECK(b.Ton() == "non" && Count("SET_VEHICLE_FORWARD_SPEED") == 0);
    b.Dire("regler\tveh.god\t1");
    CHECK(b.O("veh.god").on && b.Message().find("dès que tu es au volant") != std::string::npos);
    b.AuVolant();
    b.Dire("agir\tveh.repair");
    CHECK(Count("SET_VEHICLE_FIXED") >= 1);
    b.Dire("regler\tveh.speed\t100");
    CHECK(std::fabs(shvi_u2f(Last("SET_VEHICLE_FORWARD_SPEED")->args[2]) - 27.7778f) < 0.01f && b.Message() == "Vitesse : 100\xC2\xA0km/h.");
    b.Dire("regler\tveh.speed\t99999");
    CHECK(shvi_u2f(Last("SET_VEHICLE_FORWARD_SPEED")->args[2]) <= 140.0f);
}

// Sans personnage : ce qui se garde allume attend la partie, le reste le dit.
void SansPartie() {
    Banc b;
    g_results.erase(H("PLAYER_PED_ID"));
    b.fx.Frame();
    const std::string attends = " : ça ne marche qu'une fois dans le monde. Attends d'y être, puis recommence.";
    b.Dire("agir\tplayer.vitals");
    CHECK(b.vu[0][6] == "0" && b.Message() == "Remplir le gilet" + attends && b.Ton() == "non");
    b.Dire("regler\tplayer.setwanted\t3");
    CHECK(b.Message().find(attends) != std::string::npos && b.O("player.setwanted").i == 0);
    for (const auto& v : trainer::hnh::LesVolets()) for (const auto& r : v.rayons) for (const auto& x : r.fiches) {  // toutes le disent
        if (std::string(x.id).rfind("menu.", 0) == 0 || b.O(x.id).kind != trainer::Kind::Action || !b.O(x.id).available) continue;
        b.Dire(std::string("agir\t") + x.id);
        CHECK(b.Message() == x.fr + attends);
    }
    b.Dire("regler\tplayer.god\t1");
    CHECK(b.O("player.god").on && b.Message().find("s'allumera dans la partie") != std::string::npos && Count("SET_ENTITY_INVINCIBLE") == 0);
    b.Dire("regler\tmenu.taille\t120");
    CHECK(b.vu[0][3] == "120");
    g_results[H("PLAYER_PED_ID")] = {kPed.lo, kPed.hi};
    b.Image(800);
    b.Image(800);
    CHECK(Count("SET_ENTITY_INVINCIBLE") >= 1 && b.vu[0][6] == "1");
}

// Courir vraiment vite, et sauter tres haut : le jeu n'offre ni l'un ni l'autre, le menu pousse le personnage.
void CourseEtSaut() {
    Banc b;
    g_results[H("GET_ENTITY_FORWARD_VECTOR")] = {PackXY(0.6f, 0.8f), F(0.0f)};
    const auto va = [](float x, float y, float z) { g_results[H("GET_ENTITY_SPEED_VECTOR")] = {PackXY(x, y), F(z)}; };
    const auto poussees = [] { return Count("SET_ENTITY_VELOCITY"); };
    const auto pousse = [](float x, float y, float z) {
        const Call* c = Last("SET_ENTITY_VELOCITY");
        if (!c || c->args.size() != 4 || c->args[0] != kPed.lo) return false;
        const std::uint64_t xy = c->args[2];
        return std::fabs(shvi_u2f(xy & 0xFFFFFFFF) - x) < 0.05f && std::fabs(shvi_u2f(xy >> 32) - y) < 0.05f && std::fabs(shvi_u2f(c->args[3]) - z) < 0.05f;
    };
    b.Dire("regler\tplayer.moverate\t2");
    b.Image(16);
    CHECK(b.O("player.fastrun").on && poussees() == 0);  // a l'arret : rien
    CHECK(std::fabs(shvi_u2f(Last("SET_PED_MOVE_RATE_OVERRIDE")->args[2]) - 1.15f) < 0.001f);  // jamais plus que ce que le jeu accepte
    g_results[H("IS_PED_RUNNING")] = {1};
    b.Image(16);
    CHECK(poussees() == 0);  // il court contre un mur : il n'avance pas, on ne l'y pousse pas
    va(3.2f, -2.4f, 0.0f);
    b.Image(16);
    CHECK(poussees() == 0);  // de cote, en visant : pas vers l'avant non plus
    va(2.4f, 3.2f, 0.5f);
    b.Image(16);
    CHECK(poussees() == 1 && pousse(4.8f, 6.4f, 0.5f));  // la montee reste celle du jeu : une pente, une marche
    CHECK(Last("GET_ENTITY_SPEED_VECTOR")->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, 0}));
    CHECK(AuJournal("course : poussee 1, demande 8.0 m/s, il allait a 4.0"));
    g_results[H("IS_PED_SPRINTING")] = {1};
    b.Image(16);
    CHECK(pousse(8.4f, 11.2f, 0.5f));
    int n = poussees();
    g_results[H("IS_ENTITY_IN_AIR")] = {1};
    b.Image(16);
    CHECK(poussees() == n);  // en l'air : le jeu garde la main
    g_results[H("IS_ENTITY_IN_AIR")] = {0};
    b.Dire("regler\tplayer.fastrun\t0");
    n = poussees();
    b.Image(16);
    CHECK(poussees() == n);
    // le saut : une seule poussee, quand les pieds quittent le sol ; l'elan reste celui du jeu, meme s'il ne regarde pas ou il va
    const auto haut = [](float z) { g_results[H("GET_ENTITY_COORDS")] = {PackXY(0.0f, 0.0f), F(z)}; };
    haut(5.0f);
    b.Dire("regler\tplayer.superjump\t1");
    b.Image(16);
    CHECK(poussees() == n);
    g_results[H("IS_PED_JUMPING")] = {1};
    va(3.0f, -4.0f, 2.0f);
    b.Image(16);
    CHECK(poussees() == n);
    g_results[H("IS_ENTITY_IN_AIR")] = {1};
    b.Image(16);
    CHECK(poussees() == n + 1 && pousse(3.0f, -4.0f, 14.007f));  // racine de 2 x 9,81 x 10
    va(3.0f, -4.0f, 13.8f);
    haut(12.5f);
    b.Image(16);
    CHECK(poussees() == n + 1);  // elle tient : on n'y revient pas
    va(3.0f, -4.0f, 1.0f);
    b.Image(16);
    CHECK(poussees() == n + 2 && pousse(3.0f, -4.0f, 14.007f));  // le debut du saut l'a reprise : redonnee
    b.Image(400);
    CHECK(poussees() == n + 2);  // plus tard, il retombe : c'est normal
    g_results[H("IS_PED_JUMPING")] = {0};
    g_results[H("IS_ENTITY_IN_AIR")] = {0};
    haut(5.0f);
    b.Image(16);
    CHECK(AuJournal("saut : monte de 7.5 m, demande 10 m, fini 448 ms apres la poussee"));
    // le jeu ne dit jamais « en l'air » : un quart de seconde, et le saut part quand meme
    g_results[H("IS_PED_JUMPING")] = {1};
    b.Image(16);
    CHECK(poussees() == n + 2);
    b.Image(260);
    CHECK(poussees() == n + 3);
    // en vehicule : rien
    g_results[H("IS_PED_JUMPING")] = {0};
    b.Image(16);
    b.AuVolant();
    g_results[H("IS_PED_JUMPING")] = {1};
    b.Image(300);
    b.Image(300);
    CHECK(poussees() == n + 3);
}

// Un personnage de l'histoire qui n'est pas encore la : guette quinze secondes, amene une fois, ou dit absent.
void PersonnageQuiArrive() {
    Banc b;
    const auto amenes = [] { return Count("SET_ENTITY_COORDS"); };
    const shvi_entity_ref la{0x72, 1};
    g_results[H("_CREATE_PERSISTENT_CHARACTER")] = {0x71, 1};
    g_results[H("_IS_PERSISTENT_CHARACTER_VALID")] = {1};
    b.Dire("agir\tspawn.charspawn");
    CHECK(b.Message() == "Personnage : demandé, il arrive…" && b.Ton() == "info" && amenes() == 0);
    b.Dire("agir\tspawn.charbring");  // pas encore la : ne pas dire de le demander
    CHECK(b.Message() == "Personnage : demandé, il arrive…" && amenes() == 0);
    b.Image(5000);
    g_results[H("_GET_PERSCHAR_PED_INDEX")] = {la.lo, la.hi};
    b.Image(300);
    CHECK(b.Message() == "Personnage : le voilà." && b.Ton() == "ok" && amenes() == 1 && Last("SET_ENTITY_COORDS")->args[0] == la.lo);
    b.Image(300);
    CHECK(amenes() == 1);
    // il ne vient pas : dit, et pas comme une bonne nouvelle
    g_results[H("_GET_PERSCHAR_PED_INDEX")] = {0, 0};
    b.Dire("agir\tspawn.charspawn");
    b.Image(16000);
    CHECK(b.Message() == "Personnage : le jeu ne l'a pas fait venir ici." && b.Ton() == "non" && amenes() == 1);
    b.Dire("agir\tspawn.charbring");
    CHECK(b.Message() == "Fais-le d'abord apparaître : bouton « Apparaître »." && b.Ton() == "non");
    // « Enlever » pendant l'attente : on ne l'attend plus
    b.Dire("agir\tspawn.charspawn");
    b.Dire("agir\tspawn.chardespawn");
    CHECK(Count("_FORCE_DESPAWN_PERSCHAR") == 1);
    g_results[H("_GET_PERSCHAR_PED_INDEX")] = {la.lo, la.hi};
    b.Image(300);
    CHECK(amenes() == 1 && b.Message().find("le voilà") == std::string::npos);
}

// Ce qui est autour : l'autre heros n'en est jamais. S'il n'y a que lui, rien n'est fait, et c'est dit.
void Autour() {
    {
        Banc b;
        const shvi_entity_ref heros{0x53, 1}, passant{0x52, 1};
        g_results[H("VI_GET_SECONDARY_PLAYER_PED")] = {heros.lo, heros.hi};
        g_peds = {kPed, heros};
        for (const char* id : {"world.killpeds", "world.freezepeds"}) {
            b.Dire(std::string("agir\t") + id);
            CHECK(b.Message() == "Personne à moins de 30 mètres. Monte « Jusqu'où », ou approche-toi." && b.Ton() == "non");
        }
        CHECK(Count("SET_ENTITY_HEALTH") == 0 && Count("CLEAR_PED_TASKS_IMMEDIATELY") == 0);
        g_peds = {kPed, heros, passant};
        b.Dire("agir\tworld.freezepeds");
        CHECK(b.Message() == "Arrêter les passants : c'est fait." && Count("CLEAR_PED_TASKS_IMMEDIATELY") == 1 && Last("CLEAR_PED_TASKS_IMMEDIATELY")->args[0] == passant.lo);
        b.Dire("agir\tworld.killpeds");
        CHECK(Count("SET_ENTITY_HEALTH") == 1 && Last("SET_ENTITY_HEALTH")->args[0] == passant.lo);
    }
    for (const bool anglais : {false, true}) {  // un vehicule, mais quelqu'un au volant : rien n'est fait, dans les deux langues
        Banc b(true, anglais);
        g_vehicles = {shvi_entity_ref{0x61, 1}};
        b.Dire("agir\tveh.warpnearest");
        CHECK(b.Message() == (anglais ? "No free vehicle around you: they all have a driver." : "Aucun véhicule libre autour de toi : ils ont tous un conducteur."));
        CHECK(b.Ton() == "non" && Count("SET_PED_INTO_VEHICLE") == 0);
        g_results[H("IS_VEHICLE_SEAT_FREE")] = {1};
        b.Dire("agir\tveh.warpnearest");
        CHECK(b.Ton() == "ok" && Count("SET_PED_INTO_VEHICLE") == 1 && Last("IS_VEHICLE_SEAT_FREE")->args[2] == ~0ull);  // -1 : le conducteur
    }
}

// Une valeur et l'interrupteur qui s'en sert.
void Lies() {
    Banc b;
    b.Dire("regler\tplayer.moverate\t2");
    CHECK(b.O("player.fastrun").on && std::fabs(b.O("player.moverate").f - 2.0f) < 0.01f);
    b.Dire("regler\tplayer.moverate\t1");
    CHECK(!b.O("player.fastrun").on);
    b.Dire("regler\tplayer.fastrun\t1");
    CHECK(b.O("player.fastrun").on && std::fabs(b.O("player.moverate").f - 2.0f) < 0.01f);
    b.Dire("regler\ttime.holdscale\t1");
    CHECK(b.O("time.holdscale").on && std::fabs(b.O("time.scale").f - 0.5f) < 0.01f);
    b.Dire("regler\ttime.scale\t100");
    CHECK(!b.O("time.holdscale").on);
    b.Dire("regler\tworld.traffic\t0");
    CHECK(b.O("world.holdtraffic").on && b.Message() == "Voitures : × 0,0.");
    // le lot d'armes : le choisir ne le prend pas
    const int avant = Count("GIVE_WEAPON_COLLECTION_TO_PED");
    b.Dire("regler\tweapon.collection\t4");
    CHECK(b.O("weapon.collection").i == 4 && Count("GIVE_WEAPON_COLLECTION_TO_PED") == avant && b.Message().find("Poings ou couteau. Appuie sur « Prendre »") != std::string::npos);
    const std::size_t appels = g_calls.size();
    b.Dire("agir\tweapon.collection");
    CHECK(g_calls.size() > appels && b.Ton() != "non");
    // une hauteur n'a pas de valeur « normale » : la choisir allume, meme si c'est celle du depart
    b.Dire("regler\tplayer.jumpheight\t10");
    CHECK(b.O("player.superjump").on && b.Message() == "Hauteur du super saut : 10\xC2\xA0m.");
    b.Dire("regler\tplayer.jumpheight\t25");
    CHECK(b.O("player.superjump").on && b.O("player.jumpheight").f == 25.0f);
    // les endroits
    b.Dire("regler\ttp.slot\t2");
    CHECK(b.O("tp.slot").i == 3 && b.Message() == "Endroit n° 3 : libre.");
    g_results[H("GET_ENTITY_COORDS")] = {PackXY(1234.4f, -56.0f), F(7.0f)};
    b.Dire("agir\ttp.save");
    CHECK((*b.Ligne("L", "tp.slot"))[4] == "n° 3 : ici");  // hors du monde : « X 1234, Y -56 » (hnh_aides_tests.hpp)
    CHECK(b.dossier.Texte("hnh_positions.txt").rfind("3 1234.4", 0) == 0);
}

void ToutEteindre() {
    Banc b;
    FauxSac sac;
    b.Image(2100);  // les outils sont relus
    for (const char* id : {"player.god", "weapon.infclip", "world.nocops"}) b.Dire(std::string("regler\t") + id + "\t1");
    b.Dire("regler\ttime.clockspeed\t10");
    b.Dire("regler\tplayer.moverate\t2");
    b.Dire("regler\tweather.type\t3");
    b.O("tool.cloner").on = true;
    const int verrous = Count("HNH_UNLOCK_SET");
    b.Dire("agir\tmenu.alloff");
    for (const auto& f : b.fx.t.Features())
        if (f.kind == trainer::Kind::Toggle && !f.mirror) CHECK(!f.on);
    CHECK(b.O("tool.cloner").on && Count("HNH_UNLOCK_SET") == verrous);  // les outils debloques le restent
    CHECK(b.O("time.clockspeed").f == 1.0f && b.O("player.moverate").f == 1.0f && Count("CLEAR_OVERRIDE_WEATHER") == 1);
    CHECK(b.Message().rfind("Tout est éteint. Réglages remis : ", 0) == 0 && b.Ton() == "ok");
    b.Dire("agir\tmenu.alloff");
    CHECK(b.Message() == "Rien n'était allumé." && Count("CLEAR_OVERRIDE_WEATHER") == 1);
    // l'essai des lots d'armes en donnerait encore un toutes les cinq secondes
    b.Dire("agir\tweapon.bestcollection");
    b.Image(16);
    const int lots = Count("_GIVE_WEAPON_COLLECTION_TO_PED");
    b.Dire("agir\tmenu.alloff");
    CHECK(lots == 1 && b.Message() == "Tout est éteint. Réglages remis : 1.");
    b.Image(6000);
    b.Image(6000);
    CHECK(Count("_GIVE_WEAPON_COLLECTION_TO_PED") == lots);
}

// Les deux cases du portefeuille dans la fenetre, ce que « tout eteindre » en laisse, et ce que le fichier garde d'une partie a l'autre.
void LePortefeuille() {
    const char* const fichier = "hnh_portefeuille.txt";
    {
        Banc b;
        FauxPortefeuille j;
        b.Image(2100);
        CHECK(b.Ligne("O", "money.nolimit") && b.Ligne("O", "money.full") && !b.O("money.nolimit").on && b.dossier.Texte(fichier).empty());
        b.Dire("regler\tmoney.nolimit\t1");
        CHECK(b.O("money.nolimit").on && b.Ton() == "ok" && b.Message().rfind("Argent sans limite : jusqu'à ", 0) == 0);
        CHECK(b.dossier.Texte(fichier) == "sans 1\nsac 0000004D 1500\n");  // la premiere ligne est celle que le noyau lit au lancement
        const std::string garde = b.dossier.Texte(fichier);
        CHECK(shvi::gta6::portefeuille::ChoixSans(garde.data(), garde.size()));
        b.Dire("agir\tmoney.1m");
        b.Image(300);
        CHECK(b.Message() == Somme("Argent : 1 001 500 $ (avant : 1 500 $).") && b.Ton() == "ok");
        b.Image(2100);
        CHECK(b.dossier.Texte(fichier) == "sans 1\nsac 0000004D 1001500\n");
        b.Dire("regler\tmoney.full\t1");
        CHECK(b.O("money.full").on);
        b.Dire("agir\tmenu.alloff");
        CHECK(!b.O("money.full").on && b.O("money.nolimit").on && j.max == FauxPortefeuille::kSans && j.Moi() == 1001500);
        b.Dire("regler\tmoney.nolimit\t0");  // la premiere fois : ce que le jeu en ferait est dit, rien ne change
        CHECK(b.O("money.nolimit").on && j.max == FauxPortefeuille::kSans && b.Ton() == "info" && b.dossier.Texte(fichier).rfind("sans 1", 0) == 0);
        b.Dire("regler\tmoney.nolimit\t0");
        CHECK(!b.O("money.nolimit").on && j.max == 20000 && j.Moi() == 1001500 && b.dossier.Texte(fichier) == "sans 0\n");
        b.Dire("agir\tmoney.1k");
        CHECK(b.Ton() == "non" && b.Message().find("est plein") != std::string::npos);
        b.Image(4000);
        CHECK(b.dossier.Texte(fichier) == "sans 0\n");
    }
    const std::string garde = "sans 1\nsac 0000004D 1015000\n";
    const auto relance = [&](std::int64_t max, std::int64_t somme, const std::string& texte, auto suite) {
        Banc b;
        FauxPortefeuille j;
        j.max = max;
        j.Moi() = somme;
        if (!texte.empty()) b.dossier.Ecrire(fichier, texte);
        b.fx.t.SetWalletFile(b.dossier.Nom() + fichier);
        suite(b, j);
    };
    const std::string remis = Somme("Argent : tes 1 015 000 $ sont remis, le jeu les avait ramenés à 20 000 $ en chargeant.");
    // le noyau a enleve la limite avant le chargement : tout est la, rien a faire
    relance(FauxPortefeuille::kSans, 1015000, garde, [&](Banc& b, FauxPortefeuille& j) {
        b.Image(2100);
        b.Image(2100);
        CHECK(b.O("money.nolimit").on && Count("HNH_WALLET_LIMIT") == 0 && Count("HNH_ITEM_SET") == 0 && j.Moi() == 1015000 && b.dossier.Texte(fichier) == garde);
    });
    // trop tard : le jeu l'a ramenee a 20 000 $ tout juste, le menu la remet, une fois
    relance(FauxPortefeuille::kSans, 20000, garde, [&](Banc& b, FauxPortefeuille& j) {
        b.Image(2100);
        CHECK(Count("HNH_ITEM_SET") == 1 && Last("HNH_ITEM_SET")->args[3] == 1015000 && j.Moi() == 1015000);
        b.Image(2100);
        CHECK(b.Message() == remis && b.dossier.Texte(fichier) == garde);
        j.Moi() = 20000;  // il depense tout le reste : c'est son affaire
        b.Image(2100);
        b.Image(2100);
        CHECK(Count("HNH_ITEM_SET") == 1 && j.Moi() == 20000 && b.dossier.Texte(fichier) == "sans 1\nsac 0000004D 20000\n");
    });
    // le noyau n'a rien enleve : le menu le fait, puis remet la somme ; un jeu occupe est redemande, un jeu lent n'est pas redemande deux fois
    relance(20000, 20000, garde, [&](Banc& b, FauxPortefeuille& j) {
        j.refus = noyau::kPasEnvoye;
        for (int k = 0; k < 3; ++k) b.Image(2100);
        CHECK(b.O("money.nolimit").on && Count("HNH_WALLET_LIMIT") == 1 && Last("HNH_WALLET_LIMIT")->args[0] == 1 && Count("HNH_ITEM_SET") == 3 && b.dossier.Texte(fichier) == garde);
        j.refus = 0;
        j.lent = true;
        for (int k = 0; k < 3; ++k) b.Image(2100);
        CHECK(Count("HNH_ITEM_SET") == 4 && j.Moi() == 20000 && b.dossier.Texte(fichier) == garde);
        j.Arrive();
        b.Image(2100);
        CHECK(j.Moi() == 1015000 && b.Message() == remis);
    });
    // une autre somme, un autre sac, une case decochee, un fichier abime ou absent : rien n'est remis
    relance(FauxPortefeuille::kSans, 12000, garde, [&](Banc& b, FauxPortefeuille& j) {
        for (int k = 0; k < 10; ++k) b.Image(2100);
        CHECK(Count("HNH_ITEM_SET") == 0 && b.dossier.Texte(fichier) == garde);  // la premiere minute, la somme gardee attend
        for (int k = 0; k < 20; ++k) b.Image(2100);
        CHECK(Count("HNH_ITEM_SET") == 0 && j.Moi() == 12000 && b.dossier.Texte(fichier) == "sans 1\nsac 0000004D 12000\n");
    });
    // le menu a lu le sac avant que le jeu l'ait rempli
    relance(FauxPortefeuille::kSans, 0, garde, [&](Banc& b, FauxPortefeuille& j) {
        b.Image(2100);
        b.Image(2100);
        CHECK(Count("HNH_ITEM_SET") == 0);
        j.Moi() = 20000;
        b.Image(2100);
        CHECK(Count("HNH_ITEM_SET") == 1 && j.Moi() == 1015000);
        b.Image(2100);
        CHECK(b.Message() == remis && b.dossier.Texte(fichier) == garde);
    });
    relance(FauxPortefeuille::kSans, 20000, "sans 1\nsac C0000002 1015000\n", [&](Banc& b, FauxPortefeuille&) {
        b.Image(2100);
        CHECK(Count("HNH_ITEM_SET") == 0 && b.dossier.Texte(fichier) == "sans 1\nsac C0000002 1015000\nsac 0000004D 20000\n");  // celle de l'autre heros reste notee
    });
    for (const std::string& texte : {std::string(), std::string("sans 0\nsac 0000004D 1015000\n"), std::string("sac 0000004D 1015000\n"), std::string("sans x\n\x01\xFF\n")})
        relance(20000, 20000, texte, [&](Banc& b, FauxPortefeuille& j) {
            for (int k = 0; k < 3; ++k) b.Image(2100);
            CHECK(!b.O("money.nolimit").on && Count("HNH_WALLET_LIMIT") == 0 && Count("HNH_ITEM_SET") == 0 && j.max == 20000 && b.dossier.Texte(fichier) == texte);
        });
    relance(FauxPortefeuille::kSans, 20000, "sans 1\nsac 0000004D 99999999999\nsac 0000004D -5\nsac 0 7\n", [&](Banc& b, FauxPortefeuille& j) {
        b.Image(2100);
        CHECK(Count("HNH_ITEM_SET") == 0 && j.Moi() == 20000);
    });
    // le sac d'une mission n'est ni note ni rempli ; le sien est regarde quand il revient
    relance(FauxPortefeuille::kSans, 20000, garde, [&](Banc& b, FauxPortefeuille& j) {
        j.celui = 0xC0000007u;
        b.Image(2100);
        b.Image(2100);
        CHECK(Count("HNH_ITEM_SET") == 0 && b.dossier.Texte(fichier) == garde && b.O("money.nolimit").on);
        j.celui = 77;
        b.Image(2100);
        CHECK(Count("HNH_ITEM_SET") == 1 && j.Moi() == 1015000);
    });
}

// Les valeurs reviennent a ce que le jeu avait avant le menu ; ce qui n'a pas pu etre lu est nomme.
void ValeursRendues() {
    Banc b;
    g_results[H("DOES_ENTITY_EXIST")] = {1};
    g_results[H("GET_ENTITY_MAX_HEALTH")] = {175};
    g_results[H("GET_PED_ACCURACY")] = {37};
    g_results[H("GET_VEHICLE_DOOR_LOCK_STATUS")] = {7};  // le menu n'a pas ce choix : c'est quand meme lui qu'on rend
    b.AuVolant();
    b.Dire("regler\tplayer.maxhealth\t500");
    CHECK(Last("SET_PED_MAX_HEALTH")->args[2] == 500);
    g_results[H("GET_ENTITY_MAX_HEALTH")] = {500};
    b.Dire("regler\tplayer.maxhealth\t600");  // c'est la premiere lecture qui compte
    for (const char* o : {"player.accuracy\t90", "veh.locks\t2", "player.maxwanted\t0", "weather.rain\t50", "weather.wind\t20", "weather.winddir\t90"})
        b.Dire(std::string("regler\t") + o);
    CHECK(Last("SET_VEHICLE_DOORS_LOCKED")->args[2] == 2 && Last("SET_MAX_WANTED_LEVEL")->args[0] == 0 && shvi_u2f(Last("SET_RAIN")->args[0]) == 0.5f);
    b.Dire("agir\tmenu.alloff");
    CHECK(b.Message() == "Tout est éteint. Réglages remis : 7." && b.Ton() == "ok");
    CHECK(Last("SET_PED_MAX_HEALTH")->args[2] == 175 && Last("SET_PED_ACCURACY")->args[2] == 37 && Last("SET_VEHICLE_DOORS_LOCKED")->args[2] == 7);
    CHECK(Last("SET_MAX_WANTED_LEVEL")->args[0] == 6 && b.O("player.maxwanted").i == 6);  // le jeu part de 6
    for (const char* n : {"SET_RAIN", "SET_WIND_SPEED", "SET_WIND_DIRECTION"}) CHECK(shvi_u2f(Last(n)->args[0]) == -1.0f);  // la main au jeu
    b.Dire("agir\tmenu.alloff");
    CHECK(b.Message() == "Rien n'était allumé.");
    // rendre la meteo au jeu rend aussi la pluie et le vent
    b.Dire("regler\tweather.rain\t80");
    b.Dire("agir\tweather.clear");
    CHECK(shvi_u2f(Last("SET_RAIN")->args[0]) == -1.0f && !b.O("weather.rain").change);
    // sans lecture, la valeur d'avant n'est pas connue : on ne pretend pas l'avoir remise
    g_bound.erase(H("GET_PED_ACCURACY"));
    b.fx.t.Refresh();
    b.Dire("regler\tplayer.accuracy\t90");
    const int avant = Count("SET_PED_ACCURACY");
    b.Dire("agir\tmenu.alloff");
    CHECK(b.Message() == "Tout est éteint. Pas remis : Précision au tir." && b.Ton() == "non" && Count("SET_PED_ACCURACY") == avant);
    // « Jamais recherche » eteint : le maximum que le joueur a choisi, pas toujours 6
    b.Dire("regler\tplayer.maxwanted\t3");
    b.Dire("regler\tplayer.neverwanted\t1");
    CHECK(Last("SET_MAX_WANTED_LEVEL")->args[0] == 0);
    b.Dire("regler\tplayer.neverwanted\t0");
    CHECK(Last("SET_MAX_WANTED_LEVEL")->args[0] == 3);
}

// La voiture dont on descend et le personnage qu'on laisse ne gardent rien.
void CeQuOnQuitte() {
    const shvi_entity_ref neuve{0x5555, 0x6666}, second{0x7777, 0x8888};
    using V = std::vector<std::uint64_t>;
    const auto appels = [](const char* n) {  // a qui, et quoi, dans l'ordre
        std::vector<V> l;
        for (const Call& c : g_calls) if (c.hash == H(n)) l.push_back(c.args);
        return l;
    };
    Banc b;
    g_results[H("DOES_ENTITY_EXIST")] = {1};
    b.AuVolant();
    for (const char* id : {"veh.invisible", "veh.hazards"}) b.Dire(std::string("regler\t") + id + "\t1");
    b.Dire("regler\tveh.maxspeed\t50");
    // descendu : decocher, ou tout eteindre, vaut pour la voiture qu'il vient de quitter ; allumer demande d'y remonter
    g_results.erase(H("GET_VEHICLE_PED_IS_USING"));
    b.Image(16);
    b.Dire("regler\tveh.hazards\t0");
    CHECK(b.Message() == "Feux de détresse : désactivé." && Last("SET_VEHICLE_INDICATOR_LIGHTS")->args == (V{kVeh.lo, kVeh.hi, 1, 0}));
    b.Dire("regler\tveh.hazards\t1");
    CHECK(b.Message() == "Monte d'abord dans un véhicule." && !b.O("veh.hazards").on);
    b.Dire("agir\tmenu.alloff");
    CHECK(b.Message() == "Tout est éteint. Réglages remis : 2.");
    CHECK(Last("SET_ENTITY_VISIBLE")->args == (V{kVeh.lo, kVeh.hi, 1}) && Last("SET_ENTITY_MAX_SPEED")->args == (V{kVeh.lo, kVeh.hi, F(-1.0f)}));
    // une autre voiture : l'ancienne est remise, l'option tenue passe a la neuve, la valeur redevient normale
    b.AuVolant();
    b.Dire("regler\tveh.invisible\t1");
    b.Dire("regler\tveh.maxspeed\t50");
    g_results[H("GET_VEHICLE_PED_IS_USING")] = {neuve.lo, neuve.hi};
    g_calls.clear();
    g_log.clear();
    b.Image(16);
    CHECK(appels("SET_ENTITY_VISIBLE") == (std::vector<V>{{kVeh.lo, kVeh.hi, 1}, {neuve.lo, neuve.hi, 0}}) && b.O("veh.invisible").on);
    CHECK(appels("SET_ENTITY_MAX_SPEED") == (std::vector<V>{{kVeh.lo, kVeh.hi, F(-1.0f)}}) && b.O("veh.maxspeed").f == 300.0f);
    CHECK(AuJournal("trainer: vehicule change : 2 options remises sur l'ancien"));
    // si l'ancienne n'existe plus, rien ne lui est envoye
    g_results[H("DOES_ENTITY_EXIST")] = {0};
    b.AuVolant();
    g_calls.clear();
    g_results[H("GET_VEHICLE_PED_IS_USING")] = {neuve.lo, neuve.hi};
    b.Image(16);
    CHECK(appels("SET_ENTITY_VISIBLE") == (std::vector<V>{{neuve.lo, neuve.hi, 0}}));
    // l'autre personnage : le premier est remis comme il etait, l'option tenue passe au second
    g_results[H("DOES_ENTITY_EXIST")] = {1};
    g_results[H("GET_PED_ACCURACY")] = {37};
    b.Dire("regler\tplayer.god\t1");
    b.Dire("regler\tplayer.accuracy\t90");
    g_results[H("PLAYER_PED_ID")] = {second.lo, second.hi};
    g_calls.clear();
    b.Image(16);
    CHECK(appels("SET_ENTITY_INVINCIBLE") == (std::vector<V>{{kPed.lo, kPed.hi, 0}, {second.lo, second.hi, 1}}) && b.O("player.god").on);
    CHECK(appels("SET_PED_ACCURACY") == (std::vector<V>{{kPed.lo, kPed.hi, 37}}) && !b.O("player.accuracy").change);
    b.Dire("regler\tplayer.god\t0");
    CHECK(Last("SET_ENTITY_INVINCIBLE")->args == (V{second.lo, second.hi, 0}));
}

// Ivresse, demarche, voix… : le jeu ne les recoit qu'une fois. D'un heros a l'autre elles restent affichees, et le nouveau les recoit une fois,
// quand il est pret : ni pendant un chargement, une scene ou la mort. Remises a la normale entre-temps, elles ne partent pas.
void ValeursQuiSuivent() {
    using V = std::vector<std::uint64_t>;
    const shvi_entity_ref second{0x7777, 0x8888}, troisieme{0x9999, 0xAAAA};
    const auto a = [](const char* n, const shvi_entity_ref& r) {  // ce que ce personnage a recu
        std::vector<V> l;
        for (const Call& c : g_calls) if (c.hash == H(n) && c.args.size() > 1 && c.args[0] == r.lo) l.push_back(V(c.args.begin() + 2, c.args.end()));
        return l;
    };
    const auto heros = [](const shvi_entity_ref& r) { g_results[H("PLAYER_PED_ID")] = {r.lo, r.hi}; };
    Banc b;
    g_results[H("DOES_ENTITY_EXIST")] = {1};
    g_results[H("GET_PED_ACCURACY")] = {37};
    g_results[H("IS_GAMEPLAY_CAM_RENDERING")] = {1};  // la camera du jeu, vue une fois : apres, « non » veut dire une scene
    for (const char* o : {"body.drunk\t50", "body.wet\t30", "body.walk\t2", "body.mood\t1", "body.voice\t2", "player.accuracy\t90"}) b.Dire(std::string("regler\t") + o);
    const float ivre = b.O("body.drunk").f, voix = b.O("body.voice").f;
    CHECK(ivre > 0 && voix > 1 && b.O("body.walk").i == 2 && b.O("body.mood").i == 1);
    b.Image(16);
    // Une scene fait passer a l'autre heros : l'ancien est remis, le nouveau ne recoit rien tant qu'elle dure.
    g_results[H("IS_GAMEPLAY_CAM_RENDERING")] = {0};
    g_results[H("GET_PED_ACCURACY")] = {41};
    b.Image(16);
    heros(second);
    g_calls.clear();
    for (int k = 0; k < 5; ++k) b.Image(700);
    CHECK(a("_SET_PED_DRUNKNESS", kPed) == (std::vector<V>{{0, F(0.0f)}}) && a("SET_PED_ACCURACY", kPed) == (std::vector<V>{{37}}));
    CHECK(a("_SET_PED_DRUNKNESS", second).empty() && a("SET_PED_ACCURACY", second).empty() && a("_SET_PED_VOICE_VOLUME", second).empty());
    CHECK(b.O("body.drunk").f == ivre && b.O("body.walk").i == 2 && b.O("player.accuracy").i == 90);  // toujours affichees, meme relues
    // ... ni pendant un chargement, ni mort
    g_results[H("IS_GAMEPLAY_CAM_RENDERING")] = {1};
    for (const char* n : {"GET_IS_LOADING_SCREEN_ACTIVE", "IS_SCREEN_FADED_OUT", "IS_PLAYER_SWITCH_IN_PROGRESS", "IS_PED_DEAD_OR_DYING"}) {
        g_results[H(n)] = {1};
        for (int k = 0; k < 3; ++k) b.Image(700);
        CHECK(a("_SET_PED_DRUNKNESS", second).empty() && a("_SET_PED_WETNESS_AMOUNT", second).empty());
        g_results.erase(H(n));
    }
    // il remet une ligne a la normale en attendant : celle-la ne partira plus
    g_results[H("IS_PED_DEAD_OR_DYING")] = {1};
    b.Dire("regler\tbody.wet\t0");
    g_results.erase(H("IS_PED_DEAD_OR_DYING"));
    g_calls.clear();
    g_log.clear();
    for (int k = 0; k < 6; ++k) b.Image(700);
    CHECK(a("_SET_PED_DRUNKNESS", second) == (std::vector<V>{{1, F(ivre)}}) && a("_SET_PED_VOICE_VOLUME", second) == (std::vector<V>{{F(voix)}}));
    CHECK(a("SET_PED_ACCURACY", second) == (std::vector<V>{{90}}) && a("_SET_PED_WETNESS_AMOUNT", second).empty());
    CHECK(a("_SET_PED_DESIRED_LOCO_MOTION_TYPE", second).size() == 1 && a("_PED_EMOTIONAL_PRESET_LOCO_MOTION", second).size() == 1);
    CHECK(AuJournal("trainer: personnage change : 5 valeurs redites au nouveau") && a("_SET_PED_DRUNKNESS", kPed).empty());
    // « Tout eteindre » rend a celui-ci ce qu'il avait, lui
    b.Dire("agir\tmenu.alloff");
    CHECK(b.Message() == "Tout est éteint. Réglages remis : 5." && b.Ton() == "ok");
    CHECK(a("SET_PED_ACCURACY", second) == (std::vector<V>{{90}, {41}}) && a("_SET_PED_DRUNKNESS", second) == (std::vector<V>{{1, F(ivre)}, {0, F(0.0f)}}));
    // « Tout eteindre » avant qu'il soit pret : oubliees, rien ne part, ni a lui ni au suivant
    for (const char* o : {"body.drunk\t50", "player.accuracy\t90"}) b.Dire(std::string("regler\t") + o);
    heros(troisieme);
    b.Image(16);
    b.Dire("agir\tmenu.alloff");
    CHECK(b.Message() == "Tout est éteint. Réglages remis : 2." && b.O("body.drunk").f == 0 && !b.O("player.accuracy").suivre);
    for (int k = 0; k < 4; ++k) b.Image(700);
    CHECK(a("_SET_PED_DRUNKNESS", troisieme).empty() && a("SET_PED_ACCURACY", troisieme).empty());
    // deux changements de suite : seul celui qui reste la recoit, et personne d'autre n'est touche
    b.Dire("regler\tbody.drunk\t50");
    heros(second);
    b.Image(16);
    heros(kPed);
    g_calls.clear();
    for (int k = 0; k < 4; ++k) b.Image(700);
    CHECK(a("_SET_PED_DRUNKNESS", kPed) == (std::vector<V>{{1, F(ivre)}}) && a("_SET_PED_DRUNKNESS", second).empty() && a("_SET_PED_DRUNKNESS", troisieme).empty());
    // un jeu qui dirait toujours « mort » : il n'a jamais dit « vivant », on ne le croit pas, et la valeur part quand meme
    Banc c;
    g_results[H("IS_PED_DEAD_OR_DYING")] = {1};
    g_results[H("DOES_ENTITY_EXIST")] = {1};
    c.Dire("regler\tbody.drunk\t50");
    for (int k = 0; k < 3; ++k) c.Image(700);
    heros(second);
    g_calls.clear();
    for (int k = 0; k < 4; ++k) c.Image(700);
    CHECK(a("_SET_PED_DRUNKNESS", second) == (std::vector<V>{{1, F(ivre)}}));
}

// « Mettre le jeu en pause » arretait aussi ce menu : plus rien ne pouvait enlever la pause. La fenetre ne la montre plus, et aucun des deux
// menus ne peut l'allumer, meme avec les options a l'essai.
void PasDePause() {
    Banc b;
    for (const auto& l : b.vu) CHECK(l.size() < 2 || l[1] != "world.pause");
    b.fx.t.settings.allowExperimental = true;
    b.fx.t.Refresh();
    b.Dire("regler\tworld.pause\t1");
    b.Dire("agir\tworld.pause");
    CHECK(!b.fx.t.Set("world.pause", true) && !b.O("world.pause").on && b.O("world.pause").blocked);
    b.Image(3000);
    CHECK(Count("SET_GAME_PAUSED") == 0 && b.fx.t.Tag(b.O("world.pause")) == "BLOCKED");
}

// Eteindre pendant un chargement : la demande est gardee, et part des que le personnage est la.
void PendantUnChargement() {
    Banc b;
    b.Dire("regler\tplayer.god\t1");
    b.Dire("regler\tplayer.maxwanted\t0");
    b.Dire("regler\tweather.type\t3");
    g_results.erase(H("PLAYER_PED_ID"));
    b.Image(16);
    const int avant = Count("SET_ENTITY_INVINCIBLE"), ciel = Count("CLEAR_OVERRIDE_WEATHER");
    b.Dire("regler\tplayer.god\t0");
    CHECK(b.Message() == "God mode (invincible) : désactivé." && !b.O("player.god").on);
    b.Dire("agir\tmenu.alloff");
    CHECK(b.Message() == "Tout est éteint. Réglages remis : 2." && b.Ton() == "ok");
    CHECK(Count("SET_ENTITY_INVINCIBLE") == avant && Count("CLEAR_OVERRIDE_WEATHER") == ciel);
    g_results[H("PLAYER_PED_ID")] = {kPed.lo, kPed.hi};
    b.Image(16);
    CHECK(Count("SET_ENTITY_INVINCIBLE") == avant + 1 && Last("SET_ENTITY_INVINCIBLE")->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, 0}));
    CHECK(Last("SET_MAX_WANTED_LEVEL")->args[0] == 6 && Count("CLEAR_OVERRIDE_WEATHER") == ciel + 1 && !b.fx.t.WeatherTaken());
    b.Image(3000);
    CHECK(Count("SET_ENTITY_INVINCIBLE") == avant + 1);  // une fois
}

// Ranger les armes : la fonction les range, elle ne sait pas les ressortir. Rien a envoyer en decochant.
void ArmesRangees() {
    Banc b;
    b.Dire("regler\tweapon.hide\t1");
    b.Image(800);
    const int avant = Count("_HIDE_PED_WEAPONS");
    CHECK(avant == 2 && b.O("weapon.hide").on);
    b.Dire("regler\tweapon.hide\t0");
    b.Image(800);
    CHECK(Count("_HIDE_PED_WEAPONS") == avant && b.Message() == "Ranger mes armes : désactivé.");
}

// Ce qui n'a pas de preuve en jeu le dit dans l'aide du bas ; la ligne garde sa marque pour les nouveautes.
void SansPreuve() {
    for (bool anglais : {false, true}) {
        Banc b(true, anglais);
        const std::string mots = anglais ? " Still being tested." : " À l'essai.";
        int dites = 0;
        for (const auto& l : b.vu) {
            if (l[0] != "O") continue;
            const bool dit = l[12].size() > mots.size() && l[12].compare(l[12].size() - mots.size(), mots.size(), mots) == 0;
            dites += dit ? 1 : 0;
            CHECK(Lettres(l[12]) <= 150 && !(dit && l[3].find('e') != std::string::npos));
        }
        std::printf("  aides qui disent « a l'essai » : %d\n", dites);
        CHECK(dites >= 60 && dites <= 100);
        const auto aide = [&](const char* id) { return (*b.Ligne("O", id))[12]; };
        CHECK(aide("veh.interiorlight").find(mots) != std::string::npos && aide("player.policeignore").find(mots) != std::string::npos);
        CHECK(aide("player.god").find(mots) == std::string::npos && aide("tp.noclip").find(mots) == std::string::npos);
    }
}

// Les options a l'essai : cachees, elles s'eteignent d'abord ; sauf ce qui montre l'etat du jeu.
void Essais() {
    Banc b;
    CHECK(b.Drapeaux("tp.noclip").find('e') != std::string::npos && b.Drapeaux("player.god").find('e') == std::string::npos);
    // un bouton a l'essai le dit sur sa ligne, dans toute la fenetre : l'argent, les outils...
    CHECK(b.Drapeaux("money.amount").find('e') != std::string::npos && b.Drapeaux("tool.carry").find('e') != std::string::npos);
    CHECK(b.Drapeaux("money.show").find('e') == std::string::npos && b.Drapeaux("player.health").find('e') == std::string::npos);
    for (const auto& v : trainer::hnh::LesVolets()) for (const auto& r : v.rayons) for (const auto& x : r.fiches) for (const auto& c : x.boutons) {
        const bool essai = b.O(c.id).fresh || b.O(c.id).experimental, dit = b.Drapeaux(x.id).find('e') != std::string::npos;
        if (essai && !dit) std::printf("  %s : son bouton %s est a l'essai, la ligne ne le dit pas\n", x.id, c.id);
        CHECK(!essai || dit);
    }
    const auto rangees = [&b] {  // une ligne peut aussi se montrer sur la page « Favoris »
        std::set<std::string> ids;
        for (const auto& l : b.vu) if (l[0] == "O") ids.insert(l[1]);
        return ids.size();
    };
    const auto toutes = rangees();
    b.Dire("regler\ttp.noclip\t1");
    b.O("tool.cloner").on = true;
    const int verrous = Count("HNH_UNLOCK_SET");
    b.Dire("regler\tmenu.essais\t0");
    CHECK(!b.O("tp.noclip").on && !b.Ligne("O", "tp.noclip") && b.Ligne("O", "player.god") && rangees() < toutes);
    // une ligne qui ne servait qu'a ces boutons s'en va avec eux ; celle qui sert encore reste
    CHECK(!b.Ligne("O", "money.amount") && !b.Ligne("O", "tool.carry") && b.Ligne("O", "money.show") && b.Ligne("O", "tp.slot"));
    CHECK(Count("HNH_UNLOCK_SET") == verrous && !b.fx.t.settings.allowExperimental);
    for (const auto& l : b.vu) if (l[0] == "O") CHECK(l[3].find('e') == std::string::npos);
    b.Dire("regler\tmenu.essais\t1");
    CHECK(rangees() == toutes);
}

// Aucune ligne grise ni muette : a pied, dans un monde vide, chacune repond ; et ce qui n'a rien pu faire ne dit pas « c'est fait ».
void JamaisMuette() {
    const auto lecture = [](const std::string& n) {
        for (const char* d : {"GET_", "_GET_", "VI_GET_", "IS_", "_IS_", "HAS_", "DOES_", "DECOR_GET_", "_INVENTORY_GET_", "HNH_ITEM_LIST", "HNH_ITEM_COUNT", "HNH_ITEM_TYPE",
                              "HNH_UNLOCK_STATE", "HNH_BUCKME_STATE", "HNH_LOOK_WORN", "HNH_LOOK_ITEMS", "HNH_LOOK_STATES", "HNH_LOOK_TAGS"})
            if (n.rfind(d, 0) == 0) return true;
        return false;
    };
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", "1");  // comme dans une vraie partie (jouer-mods.ps1)
    for (bool anglais : {false, true}) {
        Banc b(true, anglais);
        FauxSac sac;
        b.fx.t.SetScriptCall([] { return true; }, [](std::uint32_t, std::uint32_t, const std::uint64_t*, std::uint32_t, std::uint64_t*, std::uint32_t) { return SHVI_OK; });
        b.fx.t.Refresh();
        b.Image(300);
        std::map<std::string, std::vector<std::string>> lignes;
        for (const auto& l : b.vu) {
            if (l[0] != "O") continue;
            lignes[l[1]] = l;
            const bool bon = l[3].find('u') != std::string::npos && l[3].find('r') == std::string::npos && !l[11].empty() && !l[12].empty();
            if (!bon) std::printf("  %s : grise, ou sans un mot (%s)\n", l[1].c_str(), l[3].c_str());
            CHECK(bon);
        }
        CHECK(lignes.size() >= 180);
        for (const auto& v : trainer::hnh::LesVolets()) for (const auto& r : v.rayons) for (const auto& x : r.fiches) {
            if (!lignes.count(x.id) || lignes[x.id][2] == "i") continue;  // pas montree, ou seulement a lire
            std::vector<std::string> ids{x.id};
            for (const auto& c : x.boutons) ids.push_back(c.id);
            for (const std::string& id : ids) {
                if (id.rfind("menu.", 0) == 0) continue;
                trainer::Feature& f = b.O(id.c_str());
                CHECK(id == x.id || f.kind == trainer::Kind::Action);
                if (id != x.id && f.kind != trainer::Kind::Action) continue;
                for (int k = 0; k < 12; ++k) b.Image(500);  // ce qu'on a touche avant a fini de repondre
                g_peds.clear();
                const std::string avant = b.Ligne("M") ? (*b.Ligne("M"))[1] : "0";
                std::string ordre = "agir\t" + id;
                if (f.kind == trainer::Kind::Toggle) ordre = "regler\t" + id + "\t1";
                else if (f.kind != trainer::Kind::Action) ordre = "regler\t" + id + "\t" + (lignes[id][4] == lignes[id][5] ? lignes[id][6] : lignes[id][5]);
                Ordre o;
                CHECK(trainer::hnh::LireOrdre(std::to_string(++b.n) + "\t" + ordre, o));
                const std::size_t debut = g_calls.size();
                b.f.Faire(o);
                bool agi = std::all_of(f.needs.begin(), f.needs.end(), [&](const char* n) { return lecture(n); });
                for (std::size_t k = debut; k < g_calls.size(); ++k)
                    for (const char* n : f.needs) agi |= !lecture(n) && g_calls[k].hash == H(n);
                b.Image(16);
                const std::string m = b.Message();
                const bool repond = b.Ligne("M") && (*b.Ligne("M"))[1] != avant && !m.empty();
                // une option allumee attend son heure ; une liste qui a son bouton ne fait que choisir
                const bool ment = !agi && b.Ton() == "ok" && f.kind != trainer::Kind::Toggle && (id != x.id || x.boutons.empty());
                if (!repond || ment) std::printf("  %s : %s « %s »\n", id.c_str(), repond ? "n'a rien fait, et dit" : "muette", m.c_str());
                CHECK(repond && !ment);
            }
        }
    }
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", "");
    // les phrases disent quoi faire
    Banc b;
    b.Dire("agir\tplayer.vitals");
    CHECK(b.Message() == "Tu ne portes pas de gilet : il n'y a rien à remplir. « Gilet pare-balles » t'en met un." && b.Ton() == "non" && Count("VI_SET_PED_VITAL") == 0);
    b.Dire("agir\tworld.killpeds");
    CHECK(b.Message() == "Personne à moins de 30 mètres. Monte « Jusqu'où », ou approche-toi." && b.Ton() == "non" && Count("SET_ENTITY_HEALTH") == 0);
    b.Dire("agir\tveh.warpnearest");
    CHECK(b.Message() == "Aucun véhicule à moins de 80 mètres. Approche-toi, puis recommence." && b.Ton() == "non" && Count("SET_PED_INTO_VEHICLE") == 0);
    g_peds = {shvi_entity_ref{0x51, 1}};
    b.Dire("agir\tworld.killpeds");
    CHECK(b.Message() == "Tuer les passants : c'est fait." && b.Ton() == "ok" && Count("SET_ENTITY_HEALTH") == 1);
    b.Dire("regler\tweapon.equip\t0");
    CHECK(b.Message() == "Pistolet Klose K17 : appuie sur « Donner » pour l'avoir…" && b.Ton() == "info");
    g_results[H("HAS_PED_GOT_WEAPON")] = {1};
    b.Dire("regler\tweapon.equip\t0");
    CHECK(b.Message() == "Arme : Pistolet Klose K17." && b.Ton() == "ok");
    b.Dire("agir\tweapon.collection");
    CHECK(b.Message() == "Choisis d'abord un lot dans la liste." && b.Ton() == "non" && Count("_GIVE_WEAPON_COLLECTION_TO_PED") == 0);
    // un modele de vehicule n'est ni un personnage ni un objet : rien ne part ; un modele que le jeu ne range pas encore est essaye
    static int demandes = 0;
    demandes = 0;
    b.fx.t.SetScriptCall([] { return true; }, [](std::uint32_t, std::uint32_t, const std::uint64_t*, std::uint32_t, std::uint64_t*, std::uint32_t) { ++demandes; return SHVI_OK; });
    b.fx.t.Refresh();
    b.fx.t.SetModelList({"0x123456789ABCDEF0"});
    g_results[H("IS_MODEL_VALID")] = {1};
    g_results[H("IS_MODEL_A_VEHICLE")] = {1};
    for (const auto& [id, debut] : std::map<std::string, std::string>{{"player.model", "Ce modèle n'est pas un personnage."}, {"spawn.ped", "Ce modèle n'est pas un personnage, c'est un véhicule."},
                                                                      {"spawn.object", "Ce modèle n'est pas un objet."}}) {
        b.Dire("agir\t" + id);
        CHECK(b.Message().rfind(debut, 0) == 0 && b.Ton() == "non" && demandes == 0 && Count("SET_PLAYER_MODEL") == 0);
    }
    g_results.erase(H("IS_MODEL_A_VEHICLE"));
    b.Dire("agir\tspawn.ped");
    CHECK(b.Message() == "Personnage : demandé au jeu…" && b.Ton() == "info" && demandes == 1);
}

// Ce que le jeu refuse : dit une fois au journal ; une option qui se repete s'eteint au bout de deux secondes.
std::set<std::uint64_t> g_refuse;
void Refus() {
    Banc b;
    b.fx.api.native_call_succeeded = [] { return g_refuse.count(g_hash) ? 0 : 1; };
    g_refuse = {H("SET_ENTITY_HEALTH"), H("SET_ENTITY_INVINCIBLE")};
    b.Dire("regler\tplayer.health\t50");
    CHECK(b.Message() == "Santé : le jeu a refusé. Réessaie dans un instant." && b.Ton() == "non" && b.Drapeaux("player.health").find('r') != std::string::npos);
    b.Dire("regler\tplayer.god\t1");
    CHECK(b.O("player.god").on == true || b.O("player.god").refused);
    const auto lignes = [] { return std::count(g_log.begin(), g_log.end(), "trainer: player.god: refused by the game"); };
    for (int k = 0; k < 12; ++k) b.Image(500);
    CHECK(!b.O("player.god").on && lignes() == 1 && b.Message() == "God mode (invincible) : le jeu refuse, c'est éteint.");
    const int appels = Count("SET_ENTITY_INVINCIBLE");
    for (int k = 0; k < 12; ++k) b.Image(500);
    CHECK(Count("SET_ENTITY_INVINCIBLE") == appels);  // plus jamais demandee
    g_refuse.clear();
    b.Dire("regler\tplayer.health\t60");
    CHECK(b.Message() == "Santé : 60." && b.Drapeaux("player.health").find('r') == std::string::npos);
}

// L'argent et les outils, par la fenetre.
void Argent() {
    Banc b;
    FauxSac sac;
    b.Image(300);
    b.Image(300);
    CHECK((*b.Ligne("O", "money.show"))[2] == "i" && b.Valeur("money.show") == "1\xC2\xA0""500\xC2\xA0$");
    b.Dire("regler\tmoney.amount\t250000");
    CHECK(b.O("money.amount").i == 250000 && b.Message() == "Montant : 250\xC2\xA0""000\xC2\xA0$." && sac.sac[FauxSac::kArgent] == 1500);
    b.Dire("agir\tmoney.add");
    CHECK(sac.sac[FauxSac::kArgent] == 251500);
    b.Image(300);
    CHECK(b.Message() == Somme("Argent : 251 500 $ (avant : 1 500 $).") && b.Ton() == "ok");
    b.Dire("agir\tmoney.1k");
    b.Image(300);
    CHECK(sac.sac[FauxSac::kArgent] == 252500);
    // le jeu est occupe : le menu redemande seul, puis met la somme sur un passant, et le dit
    sac.refus = noyau::kPasEnvoye;
    b.Dire("agir\tmoney.add");
    CHECK(b.Message() == "Argent : le jeu est occupé, je réessaie…" && b.Ton() == "info");
    for (int k = 0; k < 7; ++k) b.Image(500);
    CHECK(b.Message() == Somme("Argent : le don n'est pas passé, tu as toujours 252 500 $ ; recommence près d'un passant, je mettrai la somme sur lui.") && b.Ton() == "non");
    g_peds = {shvi_entity_ref{0x51, 1}};
    g_results[H("IS_PED_HUMAN")] = {1};
    sac.refus = noyau::kPasParIci;
    b.Dire("agir\tmoney.add");
    CHECK(b.Message() == Somme("Argent : le don n'est pas passé, tu as toujours 252 500 $ ; j'ai mis 250 000 $ sur la personne la plus proche : dépouille-la.") && b.Ton() == "info");
    g_peds.clear();
    sac.refus = 0;
    b.Dire("regler\ttool.cloner\t1");
    CHECK(b.Message() == "Cloneur de clés : débloqué." && b.Ton() == "ok" && b.O("tool.cloner").on && b.Valeur("tool.cloner") == "1");
    b.Dire("regler\ttool.cloner\t0");
    CHECK(b.Message() == "Cloneur de clés : verrouillé." && !b.O("tool.cloner").on);
    // la mission qui prete un autre sac : la phrase du menu, en rouge ; et le don incomplet, avec les deux nombres
    sac.numero = 0xC0000006u;
    b.Dire("agir\tmoney.1k");
    CHECK(b.Message() == "Cette mission te prête un autre sac : recommence quand elle est finie." && b.Ton() == "non");
    sac.numero = 0xC0000001u;
    sac.place = 400;
    b.Dire("agir\tmoney.1k");
    for (int k = 0; k < 7; ++k) b.Image(500);
    CHECK(b.Message() == Somme("Argent : 252 900 $ (avant : 252 500 $) : le jeu n'a pris que 400 $ sur les 1 000 $ demandés.") && b.Ton() == "non");
    sac.place = -1;
    sac.etats.erase(FauxSac::kCloneur);  // il manque : le jeu le cree
    b.Dire("regler\ttool.cloner\t1");
    CHECK(b.Message() == "Cloneur de clés : débloqué." && b.Valeur("tool.cloner") == "1");
    sac.etats.erase(FauxSac::kCloneur);
    sac.cree = false;
    b.Dire("regler\ttool.cloner\t1");
    CHECK(b.Message() == "Cloneur de clés : le jeu ne connaît pas ce déblocage." && b.Ton() == "non" && b.Valeur("tool.cloner") == "0");
    b.Dire("regler\ttool.carry\t3");
    CHECK(b.Message() == "Jumelles, lampe, pied-de-biche… : Pied-de-biche.");
    b.Dire("agir\ttool.give");
    b.Image(600);
    CHECK(sac.armes.count(0xD39BACD9u) && b.Message() == "Pied-de-biche : dans le sac.");
    CHECK((*b.Ligne("L", "weapon.equip"))[2] == "Pistolet Klose K17" && (*b.Ligne("L", "weapon.ammotype"))[2] == "Munitions de pistolet");
}

void Meteo() {
    Banc b;
    b.fx.t.SetClock([&b] { return b.fx.now; });
    std::uint32_t pris = 0;
    g_faux[H("_GET_FORCED_WEATHER")] = [&pris](const std::vector<std::uint64_t>& a) {
        std::memcpy(reinterpret_cast<void*>(static_cast<std::uintptr_t>(a[0])), &pris, 4);
        return std::uint64_t{0};
    };
    pris = trainer::hnh::kTemps[2].cle;
    b.Dire("regler\tweather.type\t2");
    CHECK(Last("SET_WEATHER_TYPE")->args == (std::vector<std::uint64_t>{0x57F53C65u, 1, 1, 0, 0, 0, 1}) && b.Message() == "Temps qu'il fait : Soleil.");
    CHECK(AuJournal("trainer: meteo : choisi « Soleil » (0x57F53C65), tout de suite"));
    b.Image(1100);
    CHECK(b.Message() == "Temps qu'il fait : Soleil.");  // le jeu confirme : rien de plus
    CHECK(AuJournal("trainer: meteo : le jeu confirme 0x57F53C65 (impose 0x57F53C65, arrive 0x00000000)"));
    b.Dire("regler\tweather.smooth\t1");
    b.Dire("regler\tweather.type\t4");
    CHECK(Last("SET_WEATHER_TYPE")->args == (std::vector<std::uint64_t>{0x744768B7u, 1, 1, 1, F(15.0f), 0, 1}) && b.Message() == "Temps qu'il fait : Nuageux (à l'essai).");
    b.Image(1100);
    CHECK(b.Message().find("ne confirme pas") != std::string::npos && b.Ton() == "non");  // il est reste sur le soleil
    CHECK(AuJournal("choisi « Nuageux » (0x744768B7), en 15 secondes") && AuJournal("le jeu ne confirme pas 0x744768B7"));
    b.Dire("regler\tweather.type\t1");
    pris = 0x1234;  // il a pris le meme ciel, sous un autre nom
    b.Image(1100);
    CHECK(b.Ton() == "ok" && b.Message().rfind("Temps qu'il fait : ", 0) == 0);
    b.Dire("regler\tweather.type\t1");  // redemande : rien ne change, et c'est normal
    b.Image(1100);
    CHECK(b.Ton() == "ok");
    pris = 0;  // le jeu decide de nouveau : ce n'est pas un oui
    b.Dire("regler\tweather.type\t1");
    b.Image(1100);
    CHECK(b.Ton() == "non");
    for (int k = 0; k < 40; ++k) {
        const int avant = b.O("weather.type").i;
        b.Dire("agir\tweather.random");
        const trainer::hnh::Temps* t = trainer::hnh::TempsAt(b.O("weather.type").i);
        CHECK(t && t->sur && b.O("weather.type").i != avant && Last("SET_WEATHER_TYPE")->args[0] == t->cle);
    }
    CHECK(Count("SET_RANDOM_WEATHER_TYPE") == 0);
    const auto lignes = [](const char* mots) { return std::count_if(g_log.begin(), g_log.end(), [&](const std::string& l) { return l.find(mots) != std::string::npos; }); };
    CHECK(lignes("meteo : choisi") == 45);  // une par temps choisi : ni plus, ni moins
    b.Dire("regler\tweather.hold\t1");
    for (int k = 0; k < 6; ++k) b.Image(800);
    CHECK(Count("SET_WEATHER_TYPE") >= 50 && lignes("redemande sans arret") == 1);
    b.Dire("regler\tweather.freeze\t1");
    CHECK(Last("_SET_WEATHER_TYPE_FROZEN")->args == (std::vector<std::uint64_t>{1}) && lignes("meteo : figee") == 1 && lignes("meteo : rendue") == 0);
    b.Dire("agir\tweather.clear");
    CHECK(b.Message() == "Rendre la météo au jeu : c'est fait." && lignes("meteo : rendue au jeu") == 1);
    CHECK(!b.O("weather.hold").on && !b.O("weather.freeze").on && Last("_SET_WEATHER_TYPE_FROZEN")->args == (std::vector<std::uint64_t>{0}));
    const int apres = Count("SET_WEATHER_TYPE");
    for (int k = 0; k < 6; ++k) b.Image(800);
    CHECK(Count("SET_WEATHER_TYPE") == apres && Count("CLEAR_WEATHER_TYPE_PERSIST") == 1);
    // « Tout eteindre » rend le ciel si le menu le tenait, meme seulement fige ; sinon il n'y touche pas
    b.Dire("agir\tmenu.alloff");
    CHECK(Count("CLEAR_WEATHER_TYPE_PERSIST") == 1);
    b.Dire("regler\tweather.freeze\t1");
    b.Dire("agir\tmenu.alloff");
    CHECK(Count("CLEAR_WEATHER_TYPE_PERSIST") == 2 && lignes("meteo : rendue au jeu") == 2 && Last("_SET_WEATHER_TYPE_FROZEN")->args[0] == 0);
    b.Dire("regler\tweather.type\t5");
    b.Dire("agir\tmenu.alloff");
    CHECK(Count("CLEAR_WEATHER_TYPE_PERSIST") == 3 && Count("CLEAR_OVERRIDE_WEATHER") == 3);
}

// Le temps qui change tout seul, et la part de pluie : le menu demande, le moteur repond (meteo.rs). Ici, l'essai joue le moteur.
void TempsQuiChange() {
#ifdef _WIN32
    using M = trainer::hnh::MeteoMoteur;
    const auto dit = [](const char* texte) { SetEnvironmentVariableA(M::kReponse, texte); };
    const auto demande = [] {
        char t[64] = {};
        GetEnvironmentVariableA(M::kDemande, t, sizeof(t));
        return std::string(t);
    };
    for (bool anglais : {false, true}) {
        dit(nullptr);
        SetEnvironmentVariableA(M::kDemande, nullptr);
        Banc b(true, anglais);
        CHECK(!b.Ligne("O", "weather.rhythm") && !b.Ligne("O", "weather.wet") && b.Ligne("O", "weather.freeze"));  // un vieux moteur : rien a montrer
        for (const char* abime : {"", "300", "a;b;c"}) {
            dit(abime);
            b.Image(300);
            CHECK(!b.Ligne("O", "weather.rhythm"));
        }
        dit("4;300;100");
        b.Image(300);
        CHECK(b.Valeur("weather.rhythm") == "300" && b.Valeur("weather.wet") == "100");
        const auto& l = *b.Ligne("O", "weather.rhythm");
        CHECK(l[2] == "n" && l[5] == "100" && l[6] == "1000" && l[7] == "50" && l[9] == "%" && l[11] == (anglais ? "Weather changes" : "Changements de temps"));
        CHECK((*b.Ligne("O", "weather.wet"))[5] == "50" && demande().empty());  // regarder ne demande rien

        b.Dire("regler\tweather.rhythm\t450");
        CHECK(demande() == "5;450;100" && b.Ton() == "ok");
        CHECK(b.Message() == (anglais ? "Weather changes: 450%." : "Changements de temps : 450\xC2\xA0%."));
        CHECK(AuJournal("meteo : demande au moteur : changements 450 %, pluie 100 %"));
        b.Dire("regler\tweather.wet\t9999");  // borne ; et le moteur n'a pas encore repondu : le 450 n'est pas perdu
        CHECK(demande() == "6;450;1000");
        b.Image(1600);
        CHECK(b.Valeur("weather.rhythm") == "450" && b.Valeur("weather.wet") == "1000");
        dit("6;450;1000");
        b.Image(300);
        CHECK(b.Valeur("weather.rhythm") == "450" && b.Valeur("weather.wet") == "1000");
        dit("6;200;100");  // change dans F10, ou refuse parce qu'il est impose au lancement : la ligne montre ce qui vaut
        b.Image(300);
        CHECK(b.Valeur("weather.rhythm") == "200" && b.Valeur("weather.wet") == "100" && demande() == "6;450;1000");

        // « Tout eteindre » rend ce que le moteur disait avant ce menu, et ne touche pas au ciel.
        const int ciel = Count("CLEAR_WEATHER_TYPE_PERSIST");
        b.Dire("agir\tmenu.alloff");
        CHECK(demande() == "8;300;100");
        CHECK(Count("CLEAR_WEATHER_TYPE_PERSIST") == ciel);

        // Un temps choisi a la main ne change plus tout seul : le menu le dit, jusqu'a ce qu'il soit rendu.
        const std::string clair = anglais ? "Weather changes: 600%." : "Changements de temps : 600\xC2\xA0%.";
        b.Dire("regler\tweather.type\t9");
        b.Dire("regler\tweather.rhythm\t600");
        CHECK(demande() == "9;600;100" && b.Ton() == "info" && b.Message().rfind(clair + " ", 0) == 0);
        CHECK(b.Message().find(anglais ? "Give the weather back to the game" : "Rendre la météo au jeu") != std::string::npos);
        b.Dire("agir\tweather.clear");
        b.Dire("regler\tweather.rhythm\t600");
        CHECK(demande() == "10;600;100" && b.Ton() == "ok" && b.Message() == clair);
    }
    dit(nullptr);
    SetEnvironmentVariableA(M::kDemande, nullptr);
#endif
}

// Voler : la ou regarde la camera, sur les cotes, en haut, en bas ; sans touche, on ne bouge pas.
void Noclip() {
    Banc b;
    g_results[H("GET_ENTITY_COORDS")] = {PackXY(100.0f, 200.0f), F(50.0f)};
    g_results[H("GET_GAMEPLAY_CAM_ROT")] = {PackXY(0.0f, 0.0f), F(0.0f)};
    b.Dire("regler\ttp.noclip\t1");
    CHECK(Last("FREEZE_ENTITY_POSITION")->args[2] == 1);
    int sauts = Count("SET_ENTITY_COORDS_NO_OFFSET");
    b.fx.Frame();
    CHECK(Count("SET_ENTITY_COORDS_NO_OFFSET") == sauts);
    const auto pas = [&](float devant, float cote, float haut, bool vite, float x, float y, float z) {
        b.fx.t.SetFlight(devant, cote, haut, vite);
        b.fx.Frame(100);
        const Call* c = Last("SET_ENTITY_COORDS_NO_OFFSET");
        const std::uint64_t xy = c->args[2];
        const float dx = shvi_u2f(xy & 0xFFFFFFFF) - 100.0f, dy = shvi_u2f(xy >> 32) - 200.0f, dz = shvi_u2f(c->args[3]) - 50.0f;
        const bool bon = std::fabs(dx - x) < 0.02f && std::fabs(dy - y) < 0.02f && std::fabs(dz - z) < 0.02f;
        if (!bon) std::printf("  vol : %.2f %.2f %.2f au lieu de %.2f %.2f %.2f\n", dx, dy, dz, x, y, z);
        CHECK(bon);
    };
    pas(1, 0, 0, false, 0, 2, 0);  // 20 m/s, un dixieme de seconde, vers le nord
    pas(1, 0, 0, true, 0, 8, 0);
    pas(0, 1, 0, false, 2, 0, 0);
    pas(0, 0, 1, false, 0, 0, 2);
    pas(-1, 0, 0, false, 0, -2, 0);
    g_results[H("GET_GAMEPLAY_CAM_ROT")] = {PackXY(0.0f, 0.0f), F(1.5707963f)};  // un quart de tour a gauche : vers l'ouest
    pas(1, 0, 0, false, -2, 0, 0);
    pas(0, 1, 0, false, 0, 2, 0);
    g_results[H("GET_GAMEPLAY_CAM_ROT")] = {PackXY(1.5707963f, 0.0f), F(0.0f)};  // les yeux au ciel
    pas(1, 0, 0, false, 0, 0, 2);
    b.fx.Frame(30000);  // un long arret ne projette pas au loin
    CHECK(std::fabs(shvi_u2f(Last("SET_ENTITY_COORDS_NO_OFFSET")->args[3]) - 52.0f) < 0.02f);
    b.Dire("regler\ttp.noclipspeed\t99999");
    CHECK(b.O("tp.noclipspeed").f == 200.0f);
    b.Dire("regler\ttp.noclip\t0");
    CHECK(Last("FREEZE_ENTITY_POSITION")->args[2] == 0);
}

// Le point GPS : on cherche le sol, personnage fige, puis on le libere.
void Sol() {
    Banc b;
    g_results[H("IS_WAYPOINT_ACTIVE")] = {1};
    g_results[H("_GET_WAYPOINT_COORDS")] = {PackXY(500.0f, 600.0f), F(0.0f)};
    float sol = 33.0f;
    int essais = 0;
    g_faux[H("GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD")] = [&](const std::vector<std::uint64_t>& a) {
        if (++essais < 3) return std::uint64_t{0};
        std::memcpy(reinterpret_cast<void*>(static_cast<std::uintptr_t>(a[2])), &sol, 4);
        return std::uint64_t{1};
    };
    b.Dire("agir\ttp.waypoint");
    CHECK(Last("SET_ENTITY_COORDS") && Last("SET_ENTITY_COORDS")->args[2] == PackXY(500.0f, 600.0f) && Last("FREEZE_ENTITY_POSITION")->args[2] == 1);
    for (int k = 0; k < 8; ++k) b.Image(250);
    CHECK(essais == 3 && std::fabs(shvi_u2f(Last("SET_ENTITY_COORDS")->args[3]) - 34.0f) < 0.01f && Last("FREEZE_ENTITY_POSITION")->args[2] == 0);
    essais = -1000;  // jamais de sol
    b.Dire("agir\ttp.waypoint");
    for (int k = 0; k < 40; ++k) b.Image(250);  // deux tours
    CHECK(b.Message() == "Point GPS : le sol n'a pas été trouvé." && b.Ton() == "non" && Last("FREEZE_ENTITY_POSITION")->args[2] == 0);
}

// Ce qui reste d'une fois a l'autre : les reglages, les endroits. Un fichier absurde ne fait rien.
void Fichiers() {
    Banc b;
    b.dossier.Ecrire("hnh_menu.txt", "taille 9000\nopacite -4\netat 0\nessais 1\nrythme 1\nrien\n\xFF\xFE\n");
    b.dossier.Ecrire("hnh_positions.txt", "2 10 20 30 1\n9 nan 0 0 0\n4 1e30 0 0 0\n77 1 2 3 0\n-1 1 2 3 0\nbla\n5 1 2\n");
    {
        Fenetre g(b.fx.t);
        g.Dossier(b.dossier.Nom());
        const Lignes l = Lire(g.Modele());
        CHECK(l[0][3] == "150" && l[0][4] == "40" && b.fx.t.settings.reapplyMs == 250);
        CHECK(b.fx.t.SlotAt(1) && b.fx.t.SlotAt(1)->x == 10.0f);
        for (int k : {0, 2, 3, 4, 5, 6, 7, 8}) CHECK(!b.fx.t.SlotAt(k));
        CHECK(!b.fx.t.SlotAt(-1) && !b.fx.t.SlotAt(9));
    }
    b.Dire("regler\tmenu.taille\t85");
    b.Dire("regler\tmenu.opacite\t70");
    CHECK(b.Message() == "Opacité du fond : 70\xC2\xA0%." && b.vu[0][3] == "85" && b.vu[0][4] == "70");
    for (int k = 0; k < 8; ++k) b.Image(250);
    CHECK(b.dossier.Texte("hnh_menu.txt").rfind("taille 85\nopacite 70\n", 0) == 0);
    // la langue se relit a chaque ouverture
    b.dossier.Ecrire("hnh_langue.txt", "en\r\n");
    b.Dire("ferme");
    b.Dire("ouvre");
    CHECK(b.vu[0][2] == "en" && (*b.Ligne("C", "police"))[3] == "Police and people" && trainer::hnh::anglais);
    b.Dire("regler\tplayer.regen\t1.5");
    CHECK(b.Message() == "Healing speed: × 1.5.");
    b.Dire("regler\tmoney.amount\t1234567");
    CHECK(b.Message() == "Amount: $1,234,567.");
}

// Quand envoyer : tout de suite apres un ordre, puis un signe de vie quand rien ne change.
// Les apparitions demandees de suite : une a la fois, aucune perdue, chacune avec sa reponse, et jamais l'une dans l'autre.
void Apparitions() {
    const char* const garde = std::getenv("SHVI_EXPERIMENTAL_VEHICLE");
    const std::string avant = garde ? garde : "";
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", "1");  // comme dans une vraie partie (jouer-mods.ps1)
    static std::uint64_t taches[32][32];
    static std::vector<std::vector<std::uint64_t>> demandes;  // ce que le jeu a recu
    static std::vector<std::uint64_t> lachees;
    static int reponse;
    for (const bool anglais : {false, true}) {
        Banc b(true, anglais);
        const auto dit = [&](const char* fr, const char* en) { return std::string(anglais ? en : fr); };
        const auto dernier = [&](const std::string& m, const char* ton) {
            const bool bon = b.Message() == m && b.Ton() == ton;
            if (!bon) std::printf("  dit « %s » (%s), attendu « %s »\n", b.Message().c_str(), b.Ton().c_str(), m.c_str());
            return bon;
        };
        std::memset(taches, 0, sizeof(taches));
        demandes.clear();
        lachees.clear();
        reponse = SHVI_OK;
        b.fx.api.script_object_pin = [](std::uint64_t, std::uint64_t*) { return SHVI_OK; };
        b.fx.api.script_object_unpin = [](std::uint64_t) { return SHVI_OK; };
        b.fx.t.SetScriptCall([] { return true; }, [](std::uint32_t, std::uint32_t, const std::uint64_t* a, std::uint32_t n, std::uint64_t* r, std::uint32_t) {
            demandes.emplace_back(a, a + n);
            if (reponse == SHVI_OK) *r = reinterpret_cast<std::uint64_t>(&taches[demandes.size() - 1][8]);
            return reponse;
        });
        b.fx.t.SetPin([](std::uint64_t t, std::uint64_t* p) { *p = t; return SHVI_OK; }, [](std::uint64_t p) { lachees.push_back(p); return SHVI_OK; });
        b.fx.t.Refresh();
        b.fx.t.SetModelList({"0x51", "0x52"});
        // le joueur en (10, 20), tourne vers +x ; ce qui est apparu a sa place a lui
        std::map<std::uint64_t, std::uint64_t> ou;
        std::uint64_t moi = PackXY(10.0f, 20.0f);
        g_results[H("GET_ENTITY_COORDS")] = {0, F(30.0f)};
        g_faux[H("GET_ENTITY_COORDS")] = [&](const std::vector<std::uint64_t>& a) { const auto it = ou.find(a[0]); return it == ou.end() ? moi : it->second; };
        g_results[H("GET_ENTITY_FORWARD_VECTOR")] = {PackXY(1.0f, 0.0f), F(0.0f)};
        g_results[H("DOES_ENTITY_EXIST")] = {1};
        g_results[H("GET_ENTITY_MODEL")] = {0xCAFE};
        b.O("spawn.distance").f = 6.0f;
        std::uint64_t cle = 0x80;
        const auto arrive = [&](std::size_t k, bool vehicule) {
            CHECK(k < demandes.size());
            if (k >= demandes.size()) return;
            const shvi_entity_ref r{++cle, 1};
            taches[k][13] = r.lo;
            taches[k][14] = r.hi;
            ou[r.lo] = demandes[k][vehicule ? 4 : 1];
            (vehicule ? g_vehicles : g_peds).push_back(r);
        };
        const std::string vehicule = dit("Véhicule", "Vehicle"), personne = dit("Personnage", "Person");
        const std::string la = dit(" : il est là, devant toi.", ": it is there, in front of you."), noter = dit(" : noté, il vient juste après…", ": noted, it comes right after…");
        const std::string rien = dit(" : rien n'est apparu. Réessaie, ou prends un autre modèle.", ": nothing appeared. Try again, or pick another model.");
        const std::string faute = dit(" : le jeu a fait une faute en le créant. Ça ne marchera plus avant de relancer le jeu.",
                                      ": the game hit an error while creating it. It will not work again until you restart the game.");
        const auto reste = [&](int n) { return dit(" En attente : ", " Waiting: ") + std::to_string(n) + "."; };

        // Deux vehicules et une personne, demandes d'affilee : la premiere tache reste gardee, les autres attendent.
        b.O("spawn.model").i = 0;
        b.Dire("agir\tspawn.vehicle");
        CHECK(demandes.size() == 1 && dernier(vehicule + dit(" : demandé au jeu…", ": asked the game…"), "info"));
        b.O("spawn.model").i = 1;
        b.Dire("agir\tspawn.vehicle");
        CHECK(demandes.size() == 1 && lachees.empty() && dernier(vehicule + noter + reste(1), "info"));
        b.Dire("agir\tspawn.clone");
        CHECK(demandes.size() == 1 && lachees.empty() && dernier(personne + noter + reste(2), "info"));
        arrive(0, true);
        b.Image(1100);
        CHECK(dernier(vehicule + la + reste(2), "ok") && lachees.size() == 1 && demandes.size() == 1);  // le temps de lire
        b.Image(800);
        CHECK(demandes.size() == 2 && demandes[1][0] == 0x52 && demandes[0][4] == PackXY(16.0f, 20.0f) && demandes[1][4] == PackXY(16.0f, 16.5f));  // a cote, pas dedans
        arrive(1, true);
        b.Image(1100);
        CHECK(dernier(vehicule + la + reste(1), "ok"));
        b.Image(800);
        CHECK(demandes.size() == 3 && demandes[2][0] == 0xCAFE);
        arrive(2, false);
        b.Image(1100);
        CHECK(dernier(personne + la, "ok") && lachees.size() == 3);

        // Rien en dix secondes, refuse, trop loin : chacune sa reponse, et la suivante part quand meme.
        for (const char* id : {"spawn.vehicle", "spawn.vehicle", "spawn.clone"}) b.Dire(std::string("agir\t") + id);
        CHECK(demandes.size() == 4 && demandes[3][4] == PackXY(16.0f, 23.5f));  // devant et a droite sont pris
        b.Image(9900);
        CHECK(dernier(personne + noter + reste(2), "info"));
        b.Image(100);
        CHECK(dernier(vehicule + rien + reste(2), "non") && demandes.size() == 4 && lachees.size() == 4);
        reponse = SHVI_E_INVALID_ARG;
        b.Image(800);
        CHECK(demandes.size() == 5 && dernier(vehicule + faute + reste(1), "non") && lachees.size() == 4);
        reponse = SHVI_OK;
        b.Image(800);
        CHECK(demandes.size() == 6);
        moi = PackXY(210.0f, 20.0f);  // il a roule
        arrive(5, false);
        b.Image(1100);
        CHECK(dernier(personne + dit(" : trop loin, il est apparu à 194\xC2\xA0m de toi. Arrête-toi, puis recommence.", ": too far, it appeared 194\xC2\xA0m from you. Stop, then try again."), "non"));
        moi = PackXY(10.0f, 20.0f);

        // Quatre au plus attendent ; « Tout eteindre » les oublie, et celle que le jeu a deja prise finit.
        for (int k = 0; k < 5; ++k) b.Dire("agir\tspawn.clone");
        CHECK(demandes.size() == 7 && dernier(personne + noter + reste(4), "info"));
        b.Dire("agir\tspawn.clone");
        CHECK(dernier(dit("Quatre attendent déjà : celui-ci n'est pas demandé. Laisse-les d'abord apparaître.", "Four are already waiting: this one is not requested. Let them appear first."), "non"));
        b.Dire("agir\tmenu.alloff");
        CHECK(dernier(dit("Tout est éteint. Apparitions annulées : 4.", "Everything is off. Spawns cancelled: 4."), "ok"));
        arrive(6, false);
        b.Image(1100);
        CHECK(dernier(personne + la, "ok"));
        for (int k = 0; k < 4; ++k) b.Image(3000);
        CHECK(demandes.size() == 7);
        b.Dire("agir\tmenu.alloff");
        CHECK(dernier(dit("Rien n'était allumé.", "Nothing was on."), "info"));

        // Un chargement, ou plus de personnage : tout est oublie, celle en cours aussi, et c'est dit une fois.
        for (int tour = 0; tour < 2; ++tour) {
            const std::size_t n = demandes.size(), l = lachees.size();
            for (int k = 0; k < 3; ++k) b.Dire("agir\tspawn.clone");
            CHECK(demandes.size() == n + 1);
            if (tour) g_results[H("PLAYER_PED_ID")] = {0, 0};
            else g_results[H("GET_IS_LOADING_SCREEN_ACTIVE")] = {1};
            b.Image(16);
            CHECK(dernier(dit("Apparitions annulées : le jeu charge.", "Spawns cancelled: the game is loading."), "info") && lachees.size() == l + 1);
            const std::size_t dites = static_cast<std::size_t>(b.fx.t.Notices());
            for (int k = 0; k < 4; ++k) b.Image(3000);
            CHECK(demandes.size() == n + 1 && b.fx.t.Notices() == dites);
            g_results[H("PLAYER_PED_ID")] = {kPed.lo, kPed.hi};
            b.Image(16);
        }
        // Le jeu dirait toujours « je charge » : ce n'est qu'au debut que ca compte, on peut encore demander.
        const std::size_t n = demandes.size();
        b.Dire("agir\tspawn.clone");
        b.Image(16);
        arrive(n, false);
        b.Image(1100);
        CHECK(demandes.size() == n + 1 && dernier(personne + la, "ok"));
        g_results.erase(H("GET_IS_LOADING_SCREEN_ACTIVE"));

        // Quelqu'un de l'histoire passe par la meme file.
        g_results[H("_CREATE_PERSISTENT_CHARACTER")] = {0x71, 1};
        g_results[H("_IS_PERSISTENT_CHARACTER_VALID")] = {1};
        b.O("spawn.character").i = 1;
        b.Dire("agir\tspawn.charspawn");
        b.O("spawn.character").i = 2;
        b.Dire("agir\tspawn.charspawn");
        CHECK(Count("_CREATE_PERSISTENT_CHARACTER") == 1 && dernier(personne + noter + reste(1), "info"));
        g_results[H("_GET_PERSCHAR_PED_INDEX")] = {0x72, 1};
        b.Image(300);
        CHECK(dernier(dit("Personnage : le voilà.", "Character: here they are.") + reste(1), "ok") && Count("SET_ENTITY_COORDS") == 1);
        const std::uint64_t premier = Last("_CREATE_PERSISTENT_CHARACTER")->args[0];
        b.Image(800);
        CHECK(Count("_CREATE_PERSISTENT_CHARACTER") == 2 && Last("_CREATE_PERSISTENT_CHARACTER")->args[0] != premier);
        CHECK(dernier(dit("Personnage : il est là, devant toi.", "Character: right there, in front of you."), "ok"));
    }
    g_faux.clear();
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", avant.c_str());
}

// Une fonction du jeu qui plante : le noyau la rattrape, l'arrete, et le dit par un compteur. Sa ligne s'eteint et le dit une fois, les lignes
// qui ont besoin d'elle le disent quand on y touche, et tout le reste marche.
void FauteDuJeu() {
    for (const bool anglais : {false, true}) {
        Banc b(true, anglais);
        const auto dit = [&](const char* fr, const char* en) { return std::string(anglais ? en : fr); };
        std::uint64_t fautes = 3;  // celles d'avant le menu ne le regardent pas
        ::hnh::FautesCouvertes() = 0;
        int appels = 0;
        g_bound.insert(H("HNH_CALL_FAULTS"));
        g_faux[H("HNH_CALL_FAULTS")] = [&fautes](const std::vector<std::uint64_t>&) { return fautes; };
        // comme le noyau : une faute, puis plus jamais appelee
        const auto plante = [&](const char* nom) {
            g_faux[H(nom)] = [&fautes, &appels, h = H(nom)](const std::vector<std::uint64_t>&) {
                if (g_bound.erase(h)) ++fautes, ++appels;
                return std::uint64_t{0};
            };
        };
        b.Image(16);
        b.fx.t.Refresh();
        b.Dire("ouvre");
        const std::string avant = b.Message();
        b.Image(300);
        CHECK(b.Message() == avant && !b.O("player.god").arretee);
        const std::string fin = dit(" : le jeu a fait une faute. Cette ligne est arrêtée jusqu'à la fermeture du jeu ; le reste marche.",
                                    ": the game hit an error. This line stays off until you close the game; everything else works.");
        // allumee depuis un moment, elle plante a une remise : eteinte, dite, plus redemandee
        b.Dire("regler\tplayer.god\t1");
        CHECK(b.O("player.god").on);
        plante("SET_ENTITY_INVINCIBLE");
        b.Image(800);
        CHECK(appels == 1 && b.Message() == "God mode (invincible)" + fin && b.Ton() == "non" && b.Valeur("player.god") == "0");
        CHECK(!b.O("player.god").on && b.O("player.god").arretee && !b.fx.t.Usable(b.O("player.god")));
        const int n = Count("SET_ENTITY_INVINCIBLE");
        for (int k = 0; k < 5; ++k) b.Image(800);
        CHECK(Count("SET_ENTITY_INVINCIBLE") == n && fautes == 4);
        // elle dit pourquoi, sur la ligne et quand on y touche ; une autre ligne qui a besoin de la meme fonction aussi
        const auto aide = [&](const char* id) { const auto* l = b.Ligne("O", id); return l ? l->back() : std::string(); };
        const std::string pourquoi = dit("Arrêtée : le jeu a fait une faute avec elle. Elle revient au prochain lancement du jeu.",
                                         "Off: the game hit an error with it. It comes back the next time you start the game.");
        CHECK(aide("player.god") == pourquoi && b.Drapeaux("player.god").find('r') != std::string::npos);
        b.Dire("regler\tplayer.god\t1");
        CHECK(b.Message().find(dit("arrêtée, le jeu a fait une faute", "off, the game hit an error")) != std::string::npos && b.Ton() == "non" && !b.O("player.god").on);
        CHECK(b.O("veh.god").arretee && !b.O("player.nodamage").arretee);
        // le reste marche
        b.Dire("regler\tplayer.nodamage\t1");
        CHECK(b.O("player.nodamage").on && b.Ton() == "ok");
        // des le premier appui : la phrase de la faute, pas « le jeu a refuse, reessaie »
        plante("SET_ENTITY_HEALTH");
        b.Dire("agir\tplayer.heal");
        CHECK(appels == 2 && b.Message() == dit("Soigner", "Heal") + fin && b.Ton() == "non");
        b.Dire("agir\tmenu.alloff");
        CHECK(b.Ton() == "ok" && !b.O("player.nodamage").on);
        // une faute qui a une solution de rechange (hnh_fautes.hpp) : le joueur n'en entend pas parler
        const std::string dernier = b.Message();
        ++fautes, ++::hnh::FautesCouvertes();
        for (int k = 0; k < 5; ++k) b.Image(16);
        CHECK(b.Message() == dernier && b.Ton() == "ok");
        // hors d'une ligne du menu : une phrase generale, une fois
        ++fautes;
        b.Image(16);
        CHECK(b.Message() == dit("Le jeu a fait une faute dans une de ses fonctions : elle est arrêtée jusqu'à la fermeture du jeu. Le reste du menu marche.",
                                 "The game hit an error in one of its functions: it stays off until you close the game. The rest of the menu works.") && b.Ton() == "non");
        b.Dire("regler\tplayer.nodamage\t1");
        b.Image(300);
        CHECK(b.Ton() == "ok");
        // meme la fonction de base : tout le dit, rien ne pretend « absent de cette version »
        plante("PLAYER_PED_ID");
        b.Image(16);
        b.Image(16);
        CHECK(b.O("time.clockspeed").arretee && !b.fx.t.Usable(b.O("time.clockspeed")));
    }
    ::hnh::FautesCouvertes() = 0;
    g_faux.clear();
}

// Deux options tiennent la meme fonction du jeu : quand elle plante, les deux s'eteignent, et « Tout eteindre » ne pretend pas en avoir remis une.
void FauteVoisine() {
    Banc b;
    std::uint64_t fautes = 0;
    g_bound.insert(H("HNH_CALL_FAULTS"));
    g_faux[H("HNH_CALL_FAULTS")] = [&fautes](const std::vector<std::uint64_t>&) { return fautes; };
    b.fx.t.Refresh();
    b.AuVolant();
    b.Dire("regler\tveh.god\t1");
    b.Dire("regler\tplayer.god\t1");
    CHECK(b.O("veh.god").on && b.O("player.god").on);
    g_faux[H("SET_ENTITY_INVINCIBLE")] = [&fautes](const std::vector<std::uint64_t>&) {
        if (g_bound.erase(H("SET_ENTITY_INVINCIBLE"))) ++fautes;
        return std::uint64_t{0};
    };
    b.Image(800);
    CHECK(fautes == 1 && b.O("veh.god").arretee && b.O("player.god").arretee && !b.O("player.god").on);
    CHECK(!b.O("veh.god").on && b.Valeur("veh.god") == "0");
    b.Dire("agir\tmenu.alloff");
    CHECK(b.Message() == "Rien n'était allumé.");
    g_faux.clear();
}

// Le panneau en texte : la vitesse aussi demande un vehicule ; et une ligne coupee dit sa vraie raison.
void PanneauEnTexte() {
    Fixture fx;
    fx.Frame();
    fx.t.Find("veh.speed")->f = 20.0f;
    CHECK(!fx.t.Activate("veh.speed") && fx.t.Status() == "Monte d'abord dans un véhicule.");
    const auto raison = [&](const char* id) { return trainer::hnh::Fr("Blocked: " + std::string(fx.t.Find(id)->blocked)); };
    CHECK(raison("world.pause") == "Coupé : le menu s'arrêterait avec le jeu" && raison("world.gravity") == "Coupé : le jeu n'en tient pas compte" &&
          raison("spawn.deletepeds") == "Coupé : fait planter le jeu");
}

void Rythme() {
    Banc b;
    std::uint32_t t = b.fx.now;
    CHECK(b.f.Suite(t).empty());
    int vie = 0, tout = 0;
    for (int k = 0; k < 100; ++k) {
        t += 16;
        const std::string s = b.f.Suite(t);
        vie += s == "B\n";
        tout += s.size() > 10;
    }
    CHECK(vie >= 4 && vie <= 8 && tout == 0);
    b.Dire("ferme");
    CHECK(!b.f.Ouverte());
    t = b.fx.now;
    vie = tout = 0;
    for (int k = 0; k < 300; ++k) {
        t += 16;
        const std::string s = b.f.Suite(t);
        vie += s == "B\n";
        tout += s.size() > 10;
    }
    CHECK(vie >= 3 && vie <= 5 && tout == 0);
}

void Nombres() {
    using trainer::hnh::Mesure;
    using trainer::hnh::Nombre;
    CHECK(Nombre(1234567, 0) == "1\xC2\xA0""234\xC2\xA0""567" && Nombre(-0.04, 1) == "0,0" && Nombre(-1500.25, 1) == "-1\xC2\xA0""500,2" && Nombre(999, 0) == "999");
    CHECK(Mesure(1.5, 1, "×") == "× 1,5" && Mesure(50, 0, "%") == "50\xC2\xA0%" && Mesure(90, 0, "°") == "90°" && Mesure(3, 0, "") == "3");
    CHECK(!Nombre(std::numeric_limits<double>::max(), 3).empty());
    trainer::hnh::anglais = true;
    CHECK(Nombre(1234567.5, 1) == "1,234,567.5" && Mesure(50, 0, "%") == "50%" && Mesure(5000, 0, "$") == "$5,000" && Mesure(-5, 0, "$") == "-$5");
    trainer::hnh::anglais = false;
    CHECK(trainer::hnh::Joli("baller2") == "Baller 2" && trainer::hnh::Joli("apc") == "APC" && trainer::hnh::Joli("bus2_dmg") == "Bus 2 Dmg");
    CHECK(trainer::hnh::SansCle("towtruck  0x9A13") == "towtruck" && trainer::hnh::SansCle("0x9A13").empty() && trainer::hnh::SansCle("Hawk & Little .38 (revolver)") == "Hawk & Little .38 (revolver)");
    const auto l = trainer::hnh::NomsDesChoix("spawn.model", {"towtruck  0x1", "infernus2  0x2", "0x3", "0x4", "(none)"});
    CHECK(l == (std::vector<std::string>{"Dépanneuse", "Infernus 2", "Sans nom n° 1", "Sans nom n° 2", "(aucun)"}));
}

void Tout() {
    Textes();
    Forme();
    Rien();
    Ordres();
    SansPartie();
    CourseEtSaut();
    PersonnageQuiArrive();
    Autour();
    Lies();
    ToutEteindre();
    LePortefeuille();
    ValeursRendues();
    CeQuOnQuitte();
    ValeursQuiSuivent();
    PasDePause();
    PendantUnChargement();
    ArmesRangees();
    SansPreuve();
    Essais();
    JamaisMuette();
    Refus();
    Argent();
    Meteo();
    TempsQuiChange();
    Noclip();
    Sol();
    Fichiers();
    Apparitions();
    FauteDuJeu();
    FauteVoisine();
    PanneauEnTexte();
    Rythme();
    Nombres();
}

// Les vrais textes de la fenetre, une partie en cours, pour les images que dessine le moteur (HNH_MENU_TEXTES).
int Ecrire(const std::filesystem::path& ou, const char* modeles) {
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", "1");  // comme dans une vraie partie (jouer-mods.ps1)
    for (bool anglais : {false, true}) {
        Banc b(true, anglais);
        FauxSac sac;
        sac.sac[FauxSac::kArgent] = 48250;
        sac.etats[FauxSac::kCloneur] = 6;
        FauxJeu jeu;
        std::vector<std::string> liste;
        if (std::FILE* f = modeles ? std::fopen(modeles, "rb") : nullptr) {
            char l[256];
            while (std::fgets(l, sizeof(l), f)) {
                std::string s = l;
                while (!s.empty() && (s.back() == '\r' || s.back() == '\n' || s.back() == ' ')) s.pop_back();
                if (!s.empty()) liste.push_back(s);
            }
            std::fclose(f);
        }
        b.fx.t.SetModelList(liste);
        g_results[H("VI_GET_PLAYER_CHARACTER_HASH")] = {trainer::hnh::kJason};  // avec les lignes « James Lee »
        g_results[H("GET_ENTITY_COORDS")] = {PackXY(-1184.3f, 742.9f), F(12.4f)};
        g_results[H("GET_ENTITY_SPEED")] = {F(21.4f)};
        g_results[H("GET_ENTITY_HEADING")] = {F(1.57f)};
        g_results[H("GET_ENTITY_MAX_HEALTH")] = {200};
        g_results[H("GET_ENTITY_HEALTH")] = {164};
        g_results[H("GET_CLOCK_HOURS")] = {18};
        g_results[H("GET_CLOCK_MINUTES")] = {42};
        b.AuVolant();
        b.Dire("agir\tlook.read");
        for (int k = 0; k < 10; ++k) b.Image(500);
        for (const char* ordre : {"regler\tplayer.god\t1", "regler\tplayer.stamina\t1", "regler\tplayer.neverwanted\t1", "regler\tweapon.autorefill\t1", "regler\tweapon.infclip\t1",
                                  "regler\tveh.god\t1", "regler\tveh.seatbelt\t1", "regler\tworld.traffic\t1.6", "regler\tspawn.model\t10", "regler\tweather.type\t2",
                                  "agir\ttp.save", "regler\tmoney.amount\t250000", "agir\tmoney.add"})
            b.Dire(ordre);
        b.Image(400);
        b.Image(400);
        std::filesystem::create_directories(ou);
        std::FILE* f = std::fopen((ou / (anglais ? "en.txt" : "fr.txt")).string().c_str(), "wb");
        if (!f) return 1;
        const std::string s = b.f.Modele();
        std::fwrite(s.data(), 1, s.size(), f);
        std::fclose(f);
        // ce que coute, au fil des scripts du jeu, une page entiere a ecrire
        const auto debut = std::chrono::steady_clock::now();
        std::size_t octets = 0;
        for (int k = 0; k < 500; ++k) octets += b.f.Modele().size();
        const double us = std::chrono::duration<double, std::micro>(std::chrono::steady_clock::now() - debut).count() / 500;
        std::printf("%s : %zu octets en %.0f us, message « %s »\n", anglais ? "en.txt" : "fr.txt", octets / 500, us, b.Message().c_str());
    }
    return 0;
}

}  // namespace fen
