// HNH : la fenetre du menu, cote menu (samples/trainer/hnh_fenetre.hpp) : ce qu'elle montre, et ce qu'elle fait d'un ordre. Inclus par
// trainer_tests.cpp, dont il prend le jeu imite.
#pragma once
#include "../samples/trainer/hnh_fenetre.hpp"

#include <cmath>
#include <filesystem>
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
    std::filesystem::path ou = std::filesystem::temp_directory_path() / ("hnh-essai-menu-" + std::to_string(reinterpret_cast<std::uintptr_t>(this) & 0xFFFFFF));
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
    CHECK(volets.size() == 9);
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
                                          "world.gravity", "weapon.fillclip"};  // le jeu ne relit pas l'une ; l'autre pouvait le figer, « Remplir » fait son travail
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
        CHECK(pages == 9 && options > 150 && options < 400 && choix > 150 && choix < 4000);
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
    CHECK(b.vu[0][6] == "0" && b.Message() == "Remplir toutes les jauges" + attends && b.Ton() == "non");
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
    CHECK((*b.Ligne("L", "tp.slot"))[4] == "n° 3 : X 1234, Y -56");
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
    CHECK(Last("SET_MAX_WANTED_LEVEL")->args[0] == 5 && b.O("player.maxwanted").i == 5);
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
    // « Jamais recherche » eteint : le maximum que le joueur a choisi, pas toujours 5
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
    CHECK(Last("SET_MAX_WANTED_LEVEL")->args[0] == 5 && Count("CLEAR_OVERRIDE_WEATHER") == ciel + 1 && !b.fx.t.WeatherTaken());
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
    const auto rangees = [&b] { return std::count_if(b.vu.begin(), b.vu.end(), [](const auto& l) { return l[0] == "O"; }); };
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
                              "HNH_UNLOCK_STATE", "HNH_LOOK_WORN", "HNH_LOOK_ITEMS", "HNH_LOOK_STATES", "HNH_LOOK_TAGS"})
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
    CHECK(b.Message() == "Ton personnage n'a pas de jauge à remplir en ce moment. Pour la santé : « Soigner »." && b.Ton() == "non" && Count("VI_SET_PED_VITAL") == 0);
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
    ValeursRendues();
    CeQuOnQuitte();
    PendantUnChargement();
    ArmesRangees();
    SansPreuve();
    Essais();
    JamaisMuette();
    Refus();
    Argent();
    Meteo();
    Noclip();
    Sol();
    Fichiers();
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
