// HNH : ce que l'equipe « propre » a corrige : aucun nombre impossible ne part vers le jeu, et aucun objet disparu n'est touche. Inclus par
// trainer_tests.cpp, dont il prend le jeu imite.
#pragma once
#include "../samples/trainer/hnh_appels.hpp"

#include <cmath>
#include <limits>

namespace propre {

namespace A = shvi::nativedb::all;
const float kNan = std::numeric_limits<float>::quiet_NaN(), kInf = std::numeric_limits<float>::infinity();

// La derniere porte avant le jeu (hnh_appels.hpp).
void NombresImpossibles() {
    Reset(true);
    static int reussi;
    reussi = 1;
    static shvi_api jeu;
    jeu = MakeApi();
    jeu.native_call_succeeded = [] { return reussi; };
    const shvi_api* garde = trainer::hnh::appels::Garder(&jeu);
    shvi::api() = garde;
    const auto partis = [](const char* n, const auto& appel) { const int avant = Count(n); appel(); return Count(n) - avant; };
    const auto poser = [&](float x, float y, float z, float f = -1.0f) {
        return partis("SET_ENTITY_COORDS", [&] { A::SET_ENTITY_COORDS(kPed, trainer::V(x, y, z), false, false, false, false, f); });
    };
    CHECK(poser(1.0f, -2.0f, 3.0f) == 1 && garde->native_call_succeeded() == 1);
    CHECK(Last("SET_ENTITY_COORDS")->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, PackXY(1.0f, -2.0f), F(3.0f), 0, 0, 0, 0, F(-1.0f)}));
    CHECK(poser(0.0f, -0.0f, 1.0e7f) == 1 && poser(-1.0e7f, 1.0e-42f, 0.0f) == 1);  // les bornes, et un nombre minuscule, passent
    for (const float mauvais : {kNan, -kNan, kInf, -kInf, 1.1e7f, -3.0e30f}) {
        CHECK(poser(mauvais, 0, 0) == 0 && garde->native_call_succeeded() == 0);
        CHECK(poser(0, mauvais, 0) == 0 && poser(0, 0, mauvais) == 0 && poser(0, 0, 0, mauvais) == 0);
        CHECK(poser(1, 2, 3) == 1 && garde->native_call_succeeded() == 1);  // le suivant, bon, part
        CHECK(partis("SET_ENTITY_VELOCITY", [&] { A::SET_ENTITY_VELOCITY(kVeh, trainer::V(0, 0, mauvais)); }) == 0);
        CHECK(partis("SET_VEHICLE_FORWARD_SPEED", [&] { A::SET_VEHICLE_FORWARD_SPEED(kVeh, mauvais, false); }) == 0);
    }
    // une fonction refusee rend des zeros, et ne se dit qu'une fois au journal
    CHECK(A::GET_ENTITY_COORDS(kPed, true).x == 0.0f);
    int dites = 0;
    for (const auto& l : g_log) dites += l.find("un nombre impossible n'est pas parti") != std::string::npos ? 1 : 0;
    CHECK(dites == 3 && trainer::hnh::appels::g_porte.refuses == 6 * 6);
    // les entiers ne sont pas des nombres a virgule : ceux qui ressemblent a « pas un nombre » passent
    CHECK(partis("SET_ENTITY_HEALTH", [&] { A::SET_ENTITY_HEALTH(kPed, -1, {}, false, false); }) == 1);
    CHECK(partis("SET_ENTITY_HEALTH", [&] { A::SET_ENTITY_HEALTH(kPed, 0x7FC00000, {}, false, false); }) == 1);
    // un refus du jeu reste un refus ; une table plus vieille, qui ne sait pas le dire, le reste
    reussi = 0;
    CHECK(poser(1, 2, 3) == 1 && garde->native_call_succeeded() == 0);
    static shvi_api vieille;
    vieille = MakeApi();
    vieille.size = offsetof(shvi_api, native_call_succeeded);
    garde = trainer::hnh::appels::Garder(&vieille);
    CHECK(!SHVI_API_HAS(garde, native_call_succeeded) && SHVI_API_HAS(garde, native_exists));
    shvi::api() = garde;
    CHECK(poser(1, 2, 3) == 1 && poser(1, kNan, 3) == 0);
}

// La porte ne coupe rien de ce que le menu propose : chaque ligne, du plus petit au plus grand de ses nombres, a pied puis au volant. Une ligne
// ajoutee plus tard qui enverrait un nombre trop grand se voit ici, pas en jeu.
void ToutesLesLignes() {
    for (const bool volant : {false, true}) {
        Fixture fx;
        static shvi_api jeu;
        jeu = MakeApi();
        shvi::api() = trainer::hnh::appels::Garder(&jeu);
        g_results[H("DOES_ENTITY_EXIST")] = {1};
        if (volant) g_results[H("GET_VEHICLE_PED_IS_USING")] = {kVeh.lo, kVeh.hi};
        fx.Frame();
        const std::uint32_t& refus = trainer::hnh::appels::g_porte.refuses;
        for (std::size_t k = 0; k < fx.t.Features().size(); ++k) {
            trainer::Feature& f = fx.t.Features()[k];
            for (const bool haut : {true, false}) {
                if (f.kind == trainer::Kind::Toggle) f.on = haut;
                else if (f.kind == trainer::Kind::Float) f.f = haut ? f.fmax : f.fmin;
                else if (f.kind == trainer::Kind::Int) f.i = haut ? f.imax : f.imin;
                else if (f.kind == trainer::Kind::Choice) f.i = haut && !f.options.empty() ? static_cast<int>(f.options.size()) - 1 : 0;
                const std::uint32_t avant = refus;
                fx.t.Activate(f);
                fx.Frame(100);
                CHECK(refus == avant);
                if (refus != avant) std::printf("  la ligne %s envoie un nombre refuse par hnh_appels.hpp\n", f.id.c_str());
            }
        }
    }
}

// Ce que le jeu rend n'est pas un nombre : rien ne part, et les lignes gardent le leur.
void LecturesFolles() {
    for (const float mauvais : {kNan, kInf}) {
        Fixture fx;
        g_results[H("IS_PED_SPRINTING")] = {1};
        g_results[H("GET_ENTITY_FORWARD_VECTOR")] = {PackXY(0.0f, 1.0f), F(0.0f)};
        fx.t.Find("player.moverate")->f = 2.0f;
        fx.t.Set("player.fastrun", true);
        const auto elan = [&](float x, float y, float z) { g_results[H("GET_ENTITY_SPEED_VECTOR")] = {PackXY(x, y), F(z)}; };
        const auto images = [&] { const int n = Count("SET_ENTITY_VELOCITY"); fx.Frame(); return Count("SET_ENTITY_VELOCITY") - n; };
        elan(0.0f, 6.0f, 0.0f);
        CHECK(images() == 1);  // il court : la poussee part
        elan(mauvais, 6.0f, 0.0f);
        CHECK(images() == 0);
        elan(0.0f, mauvais, 0.0f);
        CHECK(images() == 0);
        elan(0.0f, 6.0f, mauvais);
        CHECK(images() == 0);
        elan(0.0f, 6.0f, 0.0f);
        g_results[H("GET_ENTITY_FORWARD_VECTOR")] = {PackXY(0.0f, kNan), F(0.0f)};
        CHECK(images() == 0);
        fx.t.Set("player.fastrun", false);
        // le super saut
        g_results[H("IS_PED_JUMPING")] = {1};
        g_results[H("IS_ENTITY_IN_AIR")] = {1};
        elan(mauvais, 0.0f, 1.0f);
        fx.t.Set("player.superjump", true);
        CHECK(images() == 0);
        elan(1.0f, 0.0f, 1.0f);
        CHECK(images() == 1);
        fx.t.Set("player.superjump", false);

        // la ligne « Direction », relue
        trainer::Feature* cap = fx.t.Find("tp.heading");
        g_results[H("GET_ENTITY_HEADING")] = {F(1.0f)};
        fx.t.ReadValues();
        const float bon = cap->f;
        CHECK(bon > 57.0f && bon < 58.0f);
        g_results[H("GET_ENTITY_HEADING")] = {F(mauvais)};
        fx.t.ReadValues();
        CHECK(std::isfinite(cap->f) && (mauvais == kInf || cap->f == bon));

        // garder l'endroit, le recopier, y faire apparaitre quelque chose
        fx.t.Find("tp.x")->f = 12.0f;
        fx.t.Find("tp.slot")->i = 4;
        g_results[H("GET_ENTITY_COORDS")] = {PackXY(mauvais, 1.0f), F(2.0f)};
        fx.t.Activate("tp.save");
        CHECK(!fx.t.SlotAt(3) && fx.t.Status() == "Le jeu n'a pas donné ta position. Réessaie dans un instant.");
        fx.t.Activate("tp.fill");
        CHECK(fx.t.Find("tp.x")->f == 12.0f);
        int scripts = 0;
        g_results[H("GET_ENTITY_MODEL")] = {0x42};
        fx.t.SetScriptCall([] { return true; }, [&](std::uint32_t, std::uint32_t, const std::uint64_t*, std::uint32_t, std::uint64_t*, std::uint32_t) { ++scripts; return 0; });
        fx.t.Refresh();
        fx.t.Activate("spawn.clone");
        fx.Frame(200);
        CHECK(scripts == 0 && !fx.t.SpawnPending() && fx.t.Status() == "Le jeu n'a pas donné ta position. Réessaie dans un instant.");
        g_results[H("GET_ENTITY_COORDS")] = {PackXY(10.0f, 1.0f), F(2.0f)};
        fx.t.Activate("tp.save");  // l'endroit est bon, la direction non : elle vaut zero
        CHECK(fx.t.SlotAt(3) && fx.t.SlotAt(3)->x == 10.0f);
        fx.t.Activate("tp.load");
        CHECK(Last("SET_ENTITY_HEADING")->args[2] == F(0.0f));
    }
}

// Un vehicule efface, ou un personnage que le jeu a refait : plus rien ne le touche.
void ObjetsDisparus() {
    const shvi_entity_ref ailleurs{0x7777, 0x8888};
    for (const bool la : {true, false}) {
        Fixture fx;
        g_faux[H("DOES_ENTITY_EXIST")] = [la](const std::vector<std::uint64_t>& a) -> std::uint64_t { return a[0] != kVeh.lo || la; };
        const auto surVoiture = [](const char* n) { int k = 0; for (const auto& c : g_calls) k += c.hash == H(n) && c.args[0] == kVeh.lo ? 1 : 0; return k; };
        // le vol libre tenait la voiture ; il en descend, et elle disparait
        g_results[H("GET_VEHICLE_PED_IS_USING")] = {kVeh.lo, kVeh.hi};
        fx.Frame();
        fx.t.Set("tp.noclip", true);
        const int avant = surVoiture("FREEZE_ENTITY_POSITION");
        CHECK(avant >= 1);
        g_results.erase(H("GET_VEHICLE_PED_IS_USING"));
        fx.Frame();
        CHECK(surVoiture("FREEZE_ENTITY_POSITION") == avant + (la ? 1 : 0));
        fx.t.Set("tp.noclip", false);

        // la recherche du sol, au point GPS, tenait la voiture : pareil
        g_results[H("GET_VEHICLE_PED_IS_USING")] = {kVeh.lo, kVeh.hi};
        g_results[H("IS_WAYPOINT_ACTIVE")] = {1};
        g_results[H("_GET_WAYPOINT_COORDS")] = {PackXY(100.0f, -200.0f), F(0.0f)};
        fx.Frame();
        fx.t.Activate("tp.waypoint");
        const int fige = surVoiture("FREEZE_ENTITY_POSITION");
        g_results.erase(H("GET_VEHICLE_PED_IS_USING"));
        fx.Frame(300);
        CHECK(surVoiture("FREEZE_ENTITY_POSITION") == fige + (la ? 1 : 0));
    }
    // une tenue demandee, posee, puis le jeu refait le personnage : la demande, deja rendue, ne l'est pas deux fois
    Fixture fx;
    FauxJeu j;
    fx.Frame(3000);
    fx.t.Find("body.pick")->i = 1;
    CHECK(fx.t.Activate("body.wear") && j.ouvertes == 1);
    for (int n = 0; n < 5 && !j.poses; ++n) fx.Frame();
    const int rendues = Count("_0x8D7FC24751107432");
    CHECK(j.poses == 1 && rendues == 1 && j.ouvertes == 0);
    g_results[H("PLAYER_PED_ID")] = {ailleurs.lo, ailleurs.hi};
    fx.Frame(100);
    CHECK(fx.t.Status().find("le personnage a changé") != std::string::npos);
    fx.Frame(200);
    CHECK(Count("_0x8D7FC24751107432") == rendues && j.ouvertes == 0);
}

// Rien n'est refait a chaque image quand personne ne regarde, et le resultat reste le meme.
void Economies() {
    {  // ou l'on est : demande au jeu quand on le lit, une fois par image au plus
        Fixture fx;
        fx.Frame(3000);
        const auto lus = [] { return Count("GET_ENTITY_COORDS") + Count("GET_ENTITY_HEADING") + Count("GET_ENTITY_SPEED"); };
        const int avant = lus();
        for (int n = 0; n < 40; ++n) fx.Frame();
        CHECK(lus() == avant);
        g_results[H("GET_ENTITY_COORDS")] = {PackXY(12, 34), F(56)};
        CHECK(fx.t.Place().rfind("X 12.0  Y 34.0  Z 56.0", 0) == 0 && lus() == avant + 3);
        CHECK(!fx.t.Place().empty() && fx.t.Status() == fx.t.Place() && lus() == avant + 3);
        fx.Frame();
        CHECK(!fx.t.Place().empty() && lus() == avant + 6);
        fx.Frame();
        g_results[H("PLAYER_PED_ID")] = {0, 0};  // le jeu charge : rien n'est demande sur un personnage absent, meme si l'image d'avant n'a pas ete lue
        fx.Frame();
        CHECK(!fx.t.Place().empty() && lus() == avant + 6);
        g_results[H("PLAYER_PED_ID")] = {kPed.lo, kPed.hi};
        fx.t.settings.showStatus = false;
        fx.Frame();
        CHECK(!fx.t.Place().empty() && lus() == avant + 6);
    }
    {  // la relecture des deux secondes : les lignes ne sont refaites que si une fonction part ou revient, ou si un reglage change
        Fixture fx;
        const std::uint32_t r = fx.t.Relectures();
        fx.t.Refresh();
        CHECK(fx.t.Relectures() == r);
        trainer::Feature* f = nullptr;
        for (trainer::Feature& x : fx.t.Features())
            if (!f && x.available && !x.needs.empty()) f = &x;
        CHECK(f);
        const char* n = f->needs.front();
        g_bound.erase(H(n));
        fx.t.Refresh();
        CHECK(fx.t.Relectures() == r + 1 && !f->available && f->missing.find(n) != std::string::npos);
        fx.t.Refresh();
        g_bound.insert(H(n));
        CHECK(fx.t.Relectures() == r + 1);
        fx.t.Refresh();
        CHECK(fx.t.Relectures() == r + 2 && f->available && f->missing.empty());
        fx.t.settings.runBlocked = !fx.t.settings.runBlocked;
        fx.t.Refresh();
        fx.t.Refresh();
        CHECK(fx.t.Relectures() == r + 3);
        g_bound.erase(H("PLAYER_PED_ID"));  // le noyau n'est plus la : plus rien n'est utilisable
        fx.t.Refresh();
        CHECK(std::none_of(fx.t.Features().begin(), fx.t.Features().end(), [](const trainer::Feature& x) { return x.available; }));
    }
    {  // une ligne par son identifiant, et le resume d'un nom fait a la construction
        Fixture fx;
        for (trainer::Feature& f : fx.t.Features()) CHECK(fx.t.Find(f.id) == &f);
        CHECK(!fx.t.Find("personne") && !fx.t.Find(""));
        CHECK(shvi::sdk::EngineHash("SET_ENTITY_COORDS") == H("SET_ENTITY_COORDS") && shvi::sdk::EngineHash("_0x8D7FC24751107432") == H("_0x8D7FC24751107432"));
    }
    {  // un look de James Lee choisi, rien a faire : on ne demande pas a chaque image si le jeu est occupe
        jam::Partie p;
        g_results[H("IS_GAMEPLAY_CAM_RENDERING")] = {1};
        CHECK(p.fx.t.Activate("james.wear"));
        p.Images(12, 500);
        const int morts = Count("IS_ENTITY_DEAD"), noirs = Count("IS_SCREEN_FADED_OUT");
        for (int n = 0; n < 120; ++n) p.fx.Frame();  // deux secondes : trois ou quatre fois, au lieu de 120
        CHECK(Count("IS_ENTITY_DEAD") - morts <= 8 && Count("IS_SCREEN_FADED_OUT") - noirs <= 8 && Count("IS_ENTITY_DEAD") > morts);
    }
}

void Tout() {
    NombresImpossibles();
    ToutesLesLignes();
    LecturesFolles();
    ObjetsDisparus();
    Economies();
}

}  // namespace propre
