// HNH : les actions de l'hote (samples/trainer/hnh_online_pouvoirs.hpp), et qui voit quoi dans la fenetre pendant une partie en ligne. Avec la fausse
// bibliotheque et le jeu imite de hnh_online_page_tests.hpp, qui inclut ce fichier dans son espace de noms.
#pragma once

namespace pv = hnh_online::pouvoirs;

constexpr std::uint32_t kPourTous = 0xFFFFFFFFu;

HnhEvenement Ordre(pv::Action a, std::uint64_t valeur = 0, std::uint32_t de = 0) {
    static std::uint32_t n = 100000;  // au-dessus de l'horloge des bancs : toujours plus grand
    HnhEvenement e{};
    e.sorte = HNH_EV_MESSAGE;
    e.de = de;
    e.vers = 1;
    e.numero = 0x484D0000u | static_cast<std::uint32_t>(a);
    e.a = valeur;
    e.b = ++n;
    return e;
}
HnhEvenement Venir(float x, float y, float z) {
    HnhEvenement e = Ordre(pv::Action::kVenir);
    e.pos[0] = x, e.pos[1] = y, e.pos[2] = z;
    return e;
}
// Les actions qu'un hote a envoyees, puis on l'oublie. L'etat de ce qui dure (0x20, 1.17) part a part, juste apres : tests\\Hote1170.cpp.
std::vector<HnhEvenement> Partis() {
    std::vector<HnhEvenement> l;
    for (const HnhEvenement& e : g_f.partis)
        if (e.sorte == HNH_EV_MESSAGE && e.numero >> 16 == 0x484Du && (e.numero & 0xFFFFu) < 0x20u) l.push_back(e);
    g_f.partis.clear();
    return l;
}
void Livrer(Banc& b, const std::vector<HnhEvenement>& l, int images = 3) {
    g_f.evenements = l;
    b.Attendre(images);
    CHECK(g_f.evenements.empty());
}
std::set<std::string> Pages(const Banc& b) {
    std::set<std::string> s;
    for (const auto& l : b.vu) if (l[0] == "C") s.insert(l[1]);
    return s;
}
bool Tenue(Banc& b, const char* id) { return b.O(id).on; }
// Ce jeu sait faire naitre une voiture : la demande est comptee, et n'aboutit jamais ici.
int& Demandes() { static int n = 0; return n; }
struct Essai {  // l'accord que le launcher donne a ce jeu ; a poser avant le banc
    std::string avant;
    Essai() {
        const char* v = std::getenv("SHVI_EXPERIMENTAL_VEHICLE");
        avant = v ? v : "";
        VehicleExperimentEnv("1");
    }
    ~Essai() { VehicleExperimentEnv(avant.c_str()); }
};
std::uint64_t* Tache() { static std::uint64_t t[32]; return t; }  // la memoire de la demande : le jeu y ecrit la voiture nee
void AvecVoitures(Banc& b) {
    std::fill_n(Tache(), 32, std::uint64_t{0});
    Demandes() = 0;
    b.fx.api.script_object_pin = [](std::uint64_t, std::uint64_t*) { return SHVI_OK; };
    b.fx.api.script_object_unpin = [](std::uint64_t) { return SHVI_OK; };
    b.fx.t.SetScriptCall([] { return true; }, [](std::uint32_t, std::uint32_t, const std::uint64_t*, std::uint32_t, std::uint64_t* r, std::uint32_t) {
        ++Demandes();
        *r = reinterpret_cast<std::uint64_t>(Tache() + 8);
        return SHVI_OK;
    });
    b.fx.t.SetPin([](std::uint64_t t, std::uint64_t* p) { *p = t; return SHVI_OK; }, [](std::uint64_t) { return SHVI_OK; });
    b.fx.t.Refresh();
    b.fx.t.SetModelList({"sultan  0x17E47FD641C94862", "enduro  0xC63881012176A9D4"});  // une sportive, une moto
    b.Attendre(3, 300);
}
// L'hote est la, et sa position est fraiche.
void HoteFrais(float x = 100, float y = 200, float z = 30) {
    HnhEtat& e = g_f.autres[0];
    e.pos[0] = x, e.pos[1] = y, e.pos[2] = z;
    e.drapeaux = HNH_VIVANT;
    e.sante = 1000;
    e.siege = -1;
    g_f.frais[0] = true;
}

// ================================================================== qui voit quoi

// Un invite, un hote a qui la partie ne le permet pas, et un invite qu'un service se dirait permis : « En ligne » et le personnage, et rien d'autre,
// par aucun chemin.
void SeulementEnLigne() {
    const std::string phrase = "Tes mods sont coupés pendant cette partie en ligne.";
    for (const int cas : {0, 1, 2}) {
        Banc b;
        // en solo, une touche soigne
        b.f.LesAides().enfoncee = [](int c) { return aid::g_bas.count(c) != 0; };
        b.f.LesAides().devant = [] { return true; };
        aid::g_bas.clear();
        g_results[H("GET_ENTITY_MAX_HEALTH")] = {200};
        const auto touche = [&] {
            b.Dire("ferme");
            aid::g_bas = {0x71};
            b.Attendre(4);
            aid::g_bas.clear();
            b.Attendre(2);
            b.Dire("ouvre");
        };
        b.Dire("regler\tmenu.cherche\t" + std::to_string(aid::Rang(b, "Santé : Soigner")));
        b.Dire("regler\tmenu.touche\t1");
        const int soins = Count("SET_ENTITY_HEALTH");
        touche();
        CHECK(Count("SET_ENTITY_HEALTH") == soins + 1 && Pages(b).count("joueur") && !Pages(b).count("hote"));

        b.Parler(cas == 1, cas == 2 ? "droits\tmoi\tmods=true" : "droits\tmoi\tmods=false");
        b.Attendre(4, 300);
        const auto seulement = [&] {
            std::set<std::string> p = Pages(b);
            p.erase("createur");
            CHECK(p == std::set<std::string>{"online"});
            for (const auto& l : b.vu) {
                if (l[0] == "O") CHECK(l[1].rfind("online.", 0) == 0 && l[1].rfind("online.hote.", 0) != 0 && l[1].rfind("online.aller.", 0) != 0);
                // rien ne dit qui a des mods, ni pourquoi : une seule phrase, et le nom de la rubrique des defis
                for (const auto& mot : l)
                    if (mot.find("mods") != std::string::npos || mot.find("autorisé") != std::string::npos) CHECK(mot == phrase || mot == "Défis des mods");
            }
        };
        seulement();
        CHECK(b.La("online.etat") && b.La("online.quitter") && b.La("online.joueur.0") && b.La("online.joueur.1"));

        // une page memorisee, un clic en retard, une fenetre modifiee : chaque rangee et chaque bouton du menu, et la page de l'hote
        std::vector<std::string> ids{"menu.fonctions", "menu.alloff", "garage.piece.1", "online.hote.modele", "online.hote.venir", "online.hote.reparer", "online.hote.aller", "online.aller.0", "online.aller.1"};
        for (const auto& v : trainer::hnh::LesVolets())
            for (const auto& r : v.rayons)
                for (const auto& x : r.fiches) {
                    ids.push_back(x.id);
                    for (const auto& bouton : x.boutons) ids.push_back(bouton.id);
                }
        for (const char* mot : {"soigner", "gilet", "armes", "munitions", "invincible", "police", "police.1", "police.3", "police.5", "sortir", "saut", "course", "geler", "arreter", "qui", "categorie", "etat"}) ids.push_back(std::string("online.hote.") + mot);
        struct Etat { bool on; int i; float f; };
        std::vector<Etat> avant;
        for (const auto& f : b.fx.t.Features()) avant.push_back({f.on, f.i, f.f});
        const auto agi = [] {
            int n = 0;
            for (const char* f : {"SET_ENTITY_HEALTH", "SET_ENTITY_INVINCIBLE", "SET_ENTITY_COORDS", "SET_ENTITY_COORDS_NO_OFFSET", "FREEZE_ENTITY_POSITION", "SET_PLAYER_MODEL", "CLEAR_PLAYER_WANTED_LEVEL", "VI_RAISE_PLAYER_WANTED_LEVEL",
                                  "SET_ENTITY_VELOCITY", "TASK_LEAVE_ANY_VEHICLE", "VI_CREATE_VEHICLE_ASYNC", "SET_VEHICLE_FIXED", "SET_CLOCK_TIME", "SET_WEATHER_TYPE", "SET_ENTITY_CAN_BE_DAMAGED"}) n += Count(f);
            return n;
        };
        const int gestes = agi();
        g_f.partis.clear();
        for (const auto& id : ids) {
            b.Dire("agir\t" + id);
            b.Dire("regler\t" + id + "\t1");
            // le launcher, un fichier de commandes : rien ne part et rien ne s'allume (eteindre ce qui l'est deja reste sans effet)
            const trainer::Feature* const f = b.fx.t.Find(id);
            CHECK(!b.fx.t.Set(id, true) && (!f || f->kind == trainer::Kind::Toggle || !b.fx.t.Activate(id)));
        }
        touche();
        b.Attendre(4, 300);
        bool pareil = true;
        std::size_t k = 0;
        for (const auto& f : b.fx.t.Features()) {
            const Etat& e = avant[k++];
            const bool egal = f.on == e.on && f.i == e.i && f.f == e.f;
            if (!egal) std::printf("  %s a change pendant une partie en ligne\n", f.id.c_str());
            pareil = pareil && egal;
        }
        CHECK(pareil && agi() == gestes && Partis().empty() && b.vu[0][3] == "100" && b.vu[0][4] == "94");
        seulement();
        b.Dire("agir\tonline.quitter");
        b.Attendre(4, 300);
        CHECK(Pages(b).count("joueur") && b.La("player.god") && b.La("menu.taille"));
        touche();
        CHECK(Count("SET_ENTITY_HEALTH") == soins + 2);
    }
    // les memes mots en anglais
    Banc b(true);
    b.Parler(false, "droits\tmoi\tmods=false");
    for (const auto& l : b.vu)
        for (const auto& mot : l) CHECK(mot.find("mods") == std::string::npos || mot == "Your mods are off during this online game.");
}

// L'hote autorise garde tout, et a une page de plus. Elle s'en va des qu'il ne l'est plus.
void PageDeLHote() {
    const Essai accord;
    Banc b;
    AvecVoitures(b);
    const std::set<std::string> solo = Pages(b);
    b.Parler(true);
    b.Attendre(3, 300);
    std::set<std::string> attendu = solo;
    attendu.insert("hote");
    std::set<std::string> vues = Pages(b);
    vues.erase("createur");
    CHECK(vues == attendu && (*b.Ligne("C", "hote"))[3] == "Actions de l'hôte" && b.La("player.god") && b.La("menu.taille"));
    CHECK(!b.La("online.carte"));

    // pour qui : tout le monde d'abord, puis chacun par son nom
    CHECK(*b.Ligne("L", "online.hote.qui") == (std::vector<std::string>{"L", "online.hote.qui", "Tout le monde", "Zoé"}) && b.Valeur("online.hote.qui") == "0" && !b.La("online.hote.etat") && !b.La("online.hote.aller"));
    HnhEtat& zoe = g_f.autres[1];
    zoe.pos[0] = 40, zoe.pos[1] = 30, zoe.pos[2] = 20;
    zoe.drapeaux = HNH_VIVANT;
    zoe.sante = 804, zoe.armure = 500;
    g_f.frais[1] = true;
    b.Dire("regler\tonline.hote.qui\t1");
    b.Image(300);
    CHECK(b.Valeur("online.hote.qui") == "1" && b.Nom("online.hote.etat") == "Zoé" && b.Valeur("online.hote.etat") == "santé 80 %" && b.Aide("online.hote.etat").find("Gilet : 50 %. À pied. Où : 50\xC2\xA0m") == 0 && b.La("online.hote.aller"));

    // chaque bouton : un ordre bien ecrit, pour elle seule, toujours plus grand
    struct Bouton { const char* ordre; pv::Action action; std::uint64_t valeur; };
    const std::vector<Bouton> boutons = {
        {"agir\tonline.hote.soigner", pv::Action::kSoigner, 0}, {"agir\tonline.hote.gilet", pv::Action::kGilet, 0}, {"agir\tonline.hote.armes", pv::Action::kArmes, 0}, {"agir\tonline.hote.munitions", pv::Action::kArmes, 1},
        {"agir\tonline.hote.invincible", pv::Action::kInvincible, 1}, {"regler\tonline.hote.invincible\t0", pv::Action::kInvincible, 0}, {"agir\tonline.hote.police", pv::Action::kRecherche, 0}, {"agir\tonline.hote.police.1", pv::Action::kRecherche, 1},
        {"agir\tonline.hote.police.3", pv::Action::kRecherche, 3}, {"agir\tonline.hote.police.5", pv::Action::kRecherche, 5}, {"agir\tonline.hote.sortir", pv::Action::kSortir, 0}, {"regler\tonline.hote.saut\t1", pv::Action::kSaut, 1},
        {"regler\tonline.hote.course\t1", pv::Action::kCourse, 1}, {"regler\tonline.hote.geler\t1", pv::Action::kGeler, 1}, {"agir\tonline.hote.arreter", pv::Action::kArreter, 0}};
    std::uint64_t dernier = 0;
    const int soins = Count("SET_ENTITY_HEALTH");
    Partis();
    for (const Bouton& x : boutons)
        for (const std::uint32_t vers : {1u, kPourTous}) {
            b.Dire(vers == 1 ? "regler\tonline.hote.qui\t1" : "regler\tonline.hote.qui\t0");
            b.Attendre(2, 1000);
            g_f.partis.clear();
            b.Dire(x.ordre);
            const auto l = Partis();
            pv::Ordre o;
            const bool bon = l.size() == 1 && l[0].vers == vers && l[0].numero == (0x484D0000u | static_cast<std::uint32_t>(x.action)) && l[0].a == x.valeur && l[0].b > dernier && pv::Lire(l[0], o) && (vers != 1 || b.Ton() == "ok");
            if (!bon) std::printf("  %s : %zu ordre(s), « %s »\n", x.ordre, l.size(), b.Message().c_str());
            CHECK(bon);
            if (!l.empty()) dernier = l[0].b;
            // pour tous, le menu de l'hote a pu dire ensuite ce que ca a fait chez lui
            CHECK((vers == 1 ? b.Message().find("demandé pour Zoé") != std::string::npos : AuJournal("demandé pour tout le monde")) && !AuJournal("demandé pour Zoé"));
        }
    // « Tout le monde » comprend l'hote : il l'a fait chez lui aussi, une fois par appui
    CHECK(Count("SET_ENTITY_HEALTH") >= soins + 1);

    // une voiture : la liste est celle de la page Vehicules
    b.Dire("regler\tonline.hote.qui\t1");
    b.Attendre(2, 1000);
    CHECK(b.La("online.hote.categorie") && b.La("online.hote.modele") && *b.Ligne("L", "online.hote.modele") != std::vector<std::string>{} && (*b.Ligne("L", "online.hote.modele"))[2] == (*b.Ligne("L", "spawn.model"))[2]);
    b.Dire("regler\tonline.hote.categorie\t1");
    b.Attendre(2, 1000);
    CHECK(b.Valeur("spawn.category") == "1" && b.Valeur("online.hote.categorie") == "1");
    g_f.partis.clear();
    b.Dire("regler\tonline.hote.modele\t0");
    CHECK(Partis().empty() && b.Message().find("Donner") != std::string::npos);  // choisir ne donne rien
    b.Dire("agir\tonline.hote.modele");
    {
        const auto l = Partis();
        CHECK(l.size() == 1 && l[0].a == 0xC63881012176A9D4 && l[0].a == b.fx.t.VoitureChoisie() && l[0].vers == 1);
    }

    // amener : pres de moi, et devant ; a tous, chacun sa place. Pas en l'air, pas en roulant.
    g_results[H("GET_ENTITY_COORDS")] = {PackXY(500, 600), F(33)};
    g_results[H("GET_ENTITY_HEADING")] = {F(0.0f)};
    g_f.presents = 15;
    b.Attendre(3, 1000);
    g_f.partis.clear();
    b.Dire("regler\tonline.hote.qui\t0");
    b.Dire("agir\tonline.hote.venir");
    {
        const auto l = Partis();
        CHECK(l.size() == 3 && b.Ton() == "ok");
        std::set<std::uint32_t> qui;
        for (const auto& e : l) {
            pv::Ordre o;
            const float d = std::hypot(e.pos[0] - 500, e.pos[1] - 600);
            CHECK(pv::Lire(e, o) && qui.insert(e.vers).second && d > 2.0f && d < 2.5f && e.pos[2] == 33 && e.pos[1] > 601);
            for (const auto& autre : l) CHECK(autre.vers == e.vers || std::hypot(autre.pos[0] - e.pos[0], autre.pos[1] - e.pos[1]) > 1.2f);
        }
        CHECK(qui == (std::set<std::uint32_t>{1, 2, 3}));
    }
    b.Attendre(3, 1000);
    b.AuVolant();
    b.Attendre(2, 300);
    g_f.partis.clear();
    b.Dire("agir\tonline.hote.venir");
    for (const auto& e : Partis()) CHECK(std::fabs(std::hypot(e.pos[0] - 500, e.pos[1] - 600) - 5.0f) < 0.1f);
    g_results.erase(H("GET_VEHICLE_PED_IS_USING"));
    g_results[H("IS_PED_JUMPING")] = {1};
    g_results[H("IS_ENTITY_IN_AIR")] = {1};
    g_results[H("IS_PED_FALLING")] = {1};
    b.Attendre(3, 1000);
    g_f.partis.clear();
    b.Dire("agir\tonline.hote.venir");
    CHECK(Partis().empty() && b.Message().find("Arrête-toi") == 0);
    for (const char* n : {"IS_PED_JUMPING", "IS_ENTITY_IN_AIR", "IS_PED_FALLING"}) g_results.erase(H(n));

    // en mission, la page le dit et n'envoie rien ; soigner reste permis
    g_f.presents = 3;
    zoe.drapeaux = HNH_VIVANT | HNH_EN_MISSION;
    b.Attendre(3, 1000);
    b.Dire("regler\tonline.hote.qui\t1");
    g_f.partis.clear();
    for (const char* mot : {"venir", "gilet", "armes", "police", "sortir", "modele"}) {
        b.Dire(std::string("agir\tonline.hote.") + mot);
        CHECK(Partis().empty() && b.Message() == "Zoé est en mission : attends la fin.");
    }
    b.Dire("agir\tonline.hote.soigner");
    CHECK(Partis().size() == 1);
    zoe.drapeaux = HNH_VIVANT;

    // reparer : l'ordre va a celui qui conduit
    b.Attendre(3, 1000);
    b.Dire("agir\tonline.hote.reparer");
    CHECK(Partis().empty() && b.Message() == "Zoé n'est pas en voiture.");
    g_f.presents = 7;
    zoe.vehicule = 4, zoe.siege = 0;
    g_f.autres[2] = zoe;
    g_f.autres[2].siege = -1;
    g_f.frais[2] = true;
    b.Attendre(3, 1000);
    g_f.partis.clear();
    b.Dire("agir\tonline.hote.reparer");
    {
        const auto l = Partis();
        CHECK(l.size() == 1 && l[0].vers == 2 && l[0].numero == 0x484D0007u);
    }

    // trop vite : dit, et rien ne part ; un effet s'eteint au prochain appui
    b.Attendre(5, 1000);
    g_f.partis.clear();
    for (int k = 0; k < 40; ++k) b.Dire("agir\tonline.hote.soigner");
    {
        const std::size_t n = Partis().size();
        CHECK(n >= 5 && n <= 8 && b.Message().find("Doucement") == 0);
    }

    // celui qui etait choisi s'en va : rien ne passe a un autre, il faut choisir de nouveau
    zoe.vehicule = 0;
    b.Attendre(5, 1000);
    HnhEvenement part{};
    part.sorte = HNH_EV_DEPART;
    part.de = 1;
    part.vers = kPourTous;
    g_f.presents = 5;
    Livrer(b, {part});
    b.Image(300);
    CHECK((*b.Ligne("L", "online.hote.qui"))[2] == "Choisis un joueur" && b.Valeur("online.hote.qui") == "0" && !b.La("online.hote.etat"));
    g_f.presents = 7;  // un autre prend sa place
    b.Attendre(3, 1000);
    g_f.partis.clear();
    for (const char* mot : {"soigner", "venir", "aller", "geler", "arreter"}) {
        b.Dire(std::string("agir\tonline.hote.") + mot);
        CHECK(Partis().empty() && b.Message() == "Choisis d'abord un joueur.");
    }
    // il passe la main : la page s'en va, et ses ordres avec
    b.Entendre({"droits\tmoi\tmods=false"});
    CHECK(!b.Ligne("C", "hote") && !b.La("online.hote.soigner"));
    b.Dire("agir\tonline.hote.soigner");
    CHECK(Partis().empty());
}

// ================================================================== le format, chez celui qui recoit

void Format() {
    using A = pv::Action;
    using R = pv::Resultat;
    hnh_online::Contexte c{};
    c.ma_place = 1;
    c.presents = 7;
    c.temps_ms = 5000;
    pv::Memoire m;
    pv::Ordre o;
    const auto dit = [&](const HnhEvenement& e) {  // un par un : ni rejeu ni rafale
        m.dernier = 0;
        m.recus = {};
        return pv::Recevoir(c, m, e, o);
    };
    // chaque action, dans ses bornes et juste au-dela
    const std::map<A, std::uint64_t> plafonds = {{A::kSoigner, 0}, {A::kGilet, 0}, {A::kArmes, 1}, {A::kInvincible, 1}, {A::kRecherche, 5}, {A::kReparer, 0}, {A::kSaut, 1}, {A::kCourse, 1}, {A::kGeler, 1}, {A::kSortir, 0}, {A::kArreter, 0}};
    for (const auto& [a, haut] : plafonds) {
        for (std::uint64_t v = 0; v <= haut; ++v) CHECK(dit(Ordre(a, v)) == R::kFait && o.action == a && o.valeur == v);
        for (const std::uint64_t v : {haut + 1, std::uint64_t{1} << 32, ~std::uint64_t{0}}) CHECK(dit(Ordre(a, v)) == R::kMalEcrit);
        HnhEvenement e = Ordre(a);
        e.pos[1] = 1;
        CHECK(dit(e) == R::kMalEcrit);
    }
    CHECK(dit(Ordre(A::kVoiture)) == R::kMalEcrit && dit(Ordre(A::kVoiture, 0x17E47FD641C94862)) == R::kFait);
    const float nan = std::numeric_limits<float>::quiet_NaN(), infini = std::numeric_limits<float>::infinity();
    CHECK(dit(Venir(1, 2, 3)) == R::kFait && o.pos[2] == 3);
    for (const HnhEvenement& e : {Venir(nan, 0, 0), Venir(0, infini, 0), Venir(0, 0, nan), Venir(20001, 0, 0), Venir(0, -20001, 0), Venir(0, 0, -201), Venir(0, 0, 3001)}) CHECK(dit(e) == R::kMalEcrit);
    // une action inconnue, un numero d'ordre absent ou trop grand, un champ qui devait rester vide
    for (const std::uint32_t n : {0u, 14u, 15u, 0xFFFFu}) CHECK(dit(Ordre(static_cast<A>(n))) == R::kMalEcrit);
    HnhEvenement e = Ordre(A::kSoigner);
    e.b = 0;
    CHECK(dit(e) == R::kMalEcrit);
    e.b = std::uint64_t{1} << 32 | 5;
    CHECK(dit(e) == R::kMalEcrit);
    e = Ordre(A::kSoigner);
    e.force = 1;
    CHECK(dit(e) == R::kMalEcrit);
    HnhEvenement v = Venir(1, 2, 3);
    v.a = 1;
    CHECK(dit(v) == R::kMalEcrit);
    // de qui, et pour qui
    for (const std::uint32_t de : {1u, 2u, 3u}) CHECK(dit(Ordre(A::kSoigner, 0, de)) == R::kPasLHote);
    e = Ordre(A::kSoigner);
    e.vers = 2;
    CHECK(dit(e) == R::kPasLHote);
    e.vers = kPourTous;
    CHECK(dit(e) == R::kFait);
    c.ma_place = 0;  // l'hote lui-meme n'en recoit pas
    CHECK(dit(Ordre(A::kSoigner)) == R::kPasLHote);
    c.ma_place = 1;
    c.presents = 6;  // l'hote n'est pas la
    CHECK(dit(Ordre(A::kSoigner)) == R::kPasLHote);
    c.presents = 7;
    m.mains.hoteRefuse = true;  // la bibliotheque dit que cet hote n'en a pas le droit
    CHECK(dit(Ordre(A::kSoigner)) == R::kPasLHote);
    m.mains.hoteRefuse = false;
    // jamais deux fois ; et un ordre plus vieux que le dernier non plus
    m = {};
    const HnhEvenement un = Ordre(A::kSoigner), deux = Ordre(A::kGilet);
    CHECK(pv::Recevoir(c, m, un, o) == R::kFait && pv::Recevoir(c, m, un, o) == R::kRejeu && pv::Recevoir(c, m, deux, o) == R::kFait && pv::Recevoir(c, m, un, o) == R::kRejeu);
    // une rafale : huit, puis deux par seconde ; eteindre passe toujours
    m = {};
    int pris = 0;
    for (int k = 0; k < 100; ++k) pris += pv::Recevoir(c, m, Ordre(A::kSoigner), o) == R::kFait;
    CHECK(pris == 8 && pv::Recevoir(c, m, Ordre(A::kArreter), o) == R::kFait && pv::Recevoir(c, m, Ordre(A::kGeler, 0), o) == R::kFait && pv::Recevoir(c, m, Ordre(A::kGeler, 1), o) == R::kRafale);
    pris = 0;
    for (int k = 0; k < 100; ++k) c.temps_ms += 100, pris += pv::Recevoir(c, m, Ordre(A::kSoigner), o) == R::kFait;
    CHECK(pris >= 19 && pris <= 21);
    // les autres familles ne sont pas a ce module, et rien ne reste en attente
    pv::M() = {};
    for (const std::uint32_t famille : {0x4850u, 0x4852u, 0x4843u, 0u, 0xFFFFu}) {
        e = Ordre(A::kSoigner);
        e.numero = famille << 16 | 2;
        pv::evenement(c, e);
    }
    CHECK(std::none_of(pv::M().attente.begin(), pv::M().attente.end(), [](const auto& x) { return x.numero != 0; }) && !pv::M().dernier);
    pv::M() = {};
    // chaque appel au jeu que ces actions ajoutent est prouve dans la table des fonctions
    for (const char* n : {"TASK_LEAVE_ANY_VEHICLE", "GET_PED_IN_VEHICLE_SEAT", "GET_ENTITY_SPEED_VECTOR", "SET_ENTITY_COORDS", "FREEZE_ENTITY_POSITION", "GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD", "IS_MODEL_A_VEHICLE", "GET_ENTITY_COORDS"}) {
        const auto preuve = trainer::ConfidenceOf(n);
        if (preuve != trainer::Conf::Verified && preuve != trainer::Conf::Corroborated) std::printf("  %s : preuve %d\n", n, static_cast<int>(preuve));
        CHECK(preuve != trainer::Conf::Unknown);
    }
}

// ================================================================== chez l'invite, avec le vrai menu

// Une fois chacune : l'effet est la, dit en une phrase, sans le menu et sans un mot de plus.
void Recus() {
    using A = pv::Action;
    Banc b;
    g_results[H("GET_ENTITY_MAX_HEALTH")] = {200};
    b.Parler(false, "droits\tmoi\tmods=false");
    HoteFrais();
    b.Attendre(3, 300);
    g_log.clear();
    const int soins = Count("SET_ENTITY_HEALTH");
    const HnhEvenement soin = Ordre(A::kSoigner);
    Livrer(b, {soin});
    CHECK(Count("SET_ENTITY_HEALTH") == soins + 1 && b.Message() == "Santé au maximum." && AuJournal("hnh_pouvoirs action=2 resultat=0"));
    Livrer(b, {soin, soin});  // le meme, redit
    CHECK(Count("SET_ENTITY_HEALTH") == soins + 1 && AuJournal("hnh_pouvoirs action=2 resultat=4"));
    g_f.presents = 7;
    Livrer(b, {Ordre(A::kSoigner, 0, 2)});  // un autre invite
    CHECK(Count("SET_ENTITY_HEALTH") == soins + 1);
    // la police
    const int claires = Count("CLEAR_PLAYER_WANTED_LEVEL");
    Livrer(b, {Ordre(A::kRecherche)});
    CHECK(Count("CLEAR_PLAYER_WANTED_LEVEL") > claires && b.Message() == "La police ne te cherche plus.");
    const int reglee = b.O("player.setwanted").i;
    Livrer(b, {Ordre(A::kRecherche, 3)});
    CHECK(b.Message() == "La police te cherche : 3 étoiles." && b.O("player.setwanted").i == reglee);
    // des armes et des munitions : les lignes du menu solo
    const int armes = Count("HNH_GIVE_ITEM");
    Livrer(b, {Ordre(A::kArmes)});
    CHECK(Count("HNH_GIVE_ITEM") > armes + 20 && Last("HNH_GIVE_ITEM")->args[0] == kPed.lo && AuJournal("hnh_pouvoirs action=4 resultat=0"));
    const int donnees = Count("HNH_GIVE_ITEM");
    b.Attendre(3, 300);
    Livrer(b, {Ordre(A::kArmes, 1)});  // les munitions seules : aucune arme de plus
    CHECK(Count("HNH_GIVE_ITEM") == donnees && b.Message().find("Munitions") == 0);
    // reparer : au volant seulement
    const int repares = Count("SET_VEHICLE_FIXED");
    Livrer(b, {Ordre(A::kReparer)});
    CHECK(Count("SET_VEHICLE_FIXED") == repares && AuJournal("hnh_pouvoirs action=7 resultat=6"));
    b.AuVolant();
    g_results[H("GET_PED_IN_VEHICLE_SEAT")] = {kPed.lo, kPed.hi};
    b.Attendre(10, 100);
    Livrer(b, {Ordre(A::kReparer)});
    CHECK(Count("SET_VEHICLE_FIXED") == repares + 1 && b.Message() == "Ta voiture est réparée.");
    // rien de tout cela n'a ouvert le menu
    CHECK(b.fx.t.Ferme() && !b.La("player.god") && !b.fx.t.Activate("player.heal") && Pages(b).count("online") && !Pages(b).count("joueur"));
    // la bibliotheque dit que cet hote n'en a pas le droit : plus rien
    b.Attendre(5, 1000);
    b.Entendre({"droits\thote\tmods=false"});
    const int apres = Count("SET_ENTITY_HEALTH");
    Livrer(b, {Ordre(A::kSoigner)});
    CHECK(Count("SET_ENTITY_HEALTH") == apres);
    // un chargement : l'ordre attend, puis se fait ; trop long, il s'oublie
    b.Entendre({"droits\thote\tmods=true"});
    b.Attendre(5, 1000);
    g_results[H("GET_IS_LOADING_SCREEN_ACTIVE")] = {1};
    Livrer(b, {Ordre(A::kSoigner)});
    b.Attendre(4, 1000);
    CHECK(Count("SET_ENTITY_HEALTH") == apres);
    g_results.erase(H("GET_IS_LOADING_SCREEN_ACTIVE"));
    b.Attendre(3, 300);
    CHECK(Count("SET_ENTITY_HEALTH") == apres + 1);
    g_results[H("GET_IS_LOADING_SCREEN_ACTIVE")] = {1};
    Livrer(b, {Ordre(A::kSoigner)});
    b.Attendre(70, 1000);  // 1.17 : un soin attend une minute, un long chargement ne le perd plus
    g_results.erase(H("GET_IS_LOADING_SCREEN_ACTIVE"));
    b.Attendre(5, 1000);
    CHECK(Count("SET_ENTITY_HEALTH") == apres + 1 && AuJournal("hnh_pouvoirs action=2 resultat=8"));
}

// Les effets qui durent : allumes, ils tiennent ; et ils s'eteignent quand l'hote le dit, quand il part, quand la partie finit, quelle que soit la fin.
void Eteints() {
    using A = pv::Action;
    const char* const tenus[] = {"player.god", "player.nodamage", "player.superjump", "player.fastrun", "player.freeze"};
    for (int fin = 0; fin < 6; ++fin) {
        Banc b;
        b.Parler(false, "droits\tmoi\tmods=false");
        HoteFrais();
        b.Attendre(3, 300);
        for (const A a : {A::kInvincible, A::kSaut, A::kCourse, A::kGeler}) Livrer(b, {Ordre(a, 1)});
        for (const char* id : tenus) CHECK(Tenue(b, id) && b.O(id).accordee && !b.La(id));
        CHECK(Last("SET_ENTITY_INVINCIBLE")->args[2] == 1 && Last("FREEZE_ENTITY_POSITION")->args[2] == 1 && b.Message() == "Tu ne peux plus bouger pour l'instant.");
        // celui qui joue ne peut ni les eteindre ni en allumer d'autres
        for (const char* id : tenus) {
            b.Dire(std::string("agir\t") + id);
            b.Dire(std::string("regler\t") + id + "\t0");
            CHECK(!b.fx.t.Set(id, false));
        }
        b.Attendre(4, 300);
        for (const char* id : tenus) CHECK(Tenue(b, id));
        HnhEvenement e{};
        switch (fin) {
        case 0:  // un par un
            for (const A a : {A::kInvincible, A::kSaut, A::kCourse, A::kGeler}) Livrer(b, {Ordre(a, 0)});
            CHECK(b.Message() == "Tu peux de nouveau bouger.");
            break;
        case 1:  // tout, d'un coup, dans une rafale
        {
            std::vector<HnhEvenement> l;
            for (int k = 0; k < 20; ++k) l.push_back(Ordre(A::kSoigner));
            l.push_back(Ordre(A::kArreter));
            Livrer(b, l);
            CHECK(b.Message() == "Les effets en cours sont terminés.");
            break;
        }
        case 2:  // l'hote s'en va
            e.sorte = HNH_EV_DEPART;
            e.vers = kPourTous;
            g_f.presents = 2;
            Livrer(b, {e});
            break;
        case 3: b.Dire("agir\tonline.quitter"); break;
        case 4:
            g_f.phase = HNH_PERDU;
            b.Image(300);
            break;
        case 5: b.Entendre({"droits\thote\tmods=false"}); break;
        }
        b.Attendre(3, 100);
        for (const char* id : tenus) {
            if (Tenue(b, id)) std::printf("  fin %d : %s est reste allume\n", fin, id);
            CHECK(!Tenue(b, id) && !b.O(id).accordee);
        }
        CHECK(Last("SET_ENTITY_INVINCIBLE")->args[2] == 0 && Last("FREEZE_ENTITY_POSITION")->args[2] == 0);
        if (fin == 2 || fin == 5) continue;
        b.Dire("agir\tonline.quitter");
        b.Attendre(4, 300);
        CHECK(!b.fx.t.Ferme() && b.La("player.god"));  // en solo, le menu est comme avant
        b.Dire("agir\tplayer.god");
        CHECK(Tenue(b, "player.god") && !b.O("player.god").accordee);
    }
    // rien d'allume : « tout arreter » ne dit rien
    Banc b;
    b.Parler(false, "droits\tmoi\tmods=false");
    HoteFrais();
    b.Attendre(3, 300);
    const std::string avant = b.Message();
    Livrer(b, {Ordre(A::kArreter)});
    CHECK(b.Message() == avant && AuJournal("hnh_pouvoirs action=13 resultat=0"));
}

// Mon personnage, pres de l'hote : a pied, fige jusqu'au sol, et jamais ailleurs que pres de lui.
void Amene() {
    Banc b;
    b.Parler(false, "droits\tmoi\tmods=false");
    HoteFrais(100, 200, 30);
    g_results[H("GET_ENTITY_COORDS")] = {PackXY(900, 900), F(12)};
    float sol = 29.0f;
    bool charge = false;
    g_faux[H("GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD")] = [&](const std::vector<std::uint64_t>& a) {
        if (!charge) return std::uint64_t{0};
        std::memcpy(reinterpret_cast<void*>(static_cast<std::uintptr_t>(a[2])), &sol, 4);
        return std::uint64_t{1};
    };
    b.Attendre(3, 300);
    const int bouges = Count("SET_ENTITY_COORDS"), interdits = Count("SET_ENTITY_COORDS_NO_OFFSET");
    Livrer(b, {Venir(600, 200, 30)});  // cinq cents metres plus loin
    CHECK(Count("SET_ENTITY_COORDS") == bouges && AuJournal("hnh_pouvoirs action=1 resultat=6"));
    Livrer(b, {Venir(102, 200, 30)});
    CHECK(Count("SET_ENTITY_COORDS") == bouges + 1 && Last("SET_ENTITY_COORDS")->args[0] == kPed.lo && Last("SET_ENTITY_COORDS")->args[2] == PackXY(102, 200) && Last("FREEZE_ENTITY_POSITION")->args[2] == 1 && b.Message() == "Tu changes d'endroit.");
    b.Attendre(8, 250);
    CHECK(Last("FREEZE_ENTITY_POSITION")->args[2] == 1);  // le decor n'est pas encore la
    charge = true;
    b.Attendre(3, 250);
    CHECK(Last("FREEZE_ENTITY_POSITION")->args[2] == 0 && std::fabs(shvi_u2f(Last("SET_ENTITY_COORDS")->args[3]) - 30.0f) < 0.01f);
    // un toit dix metres plus bas n'est pas son sol : retour au depart
    sol = 15.0f;
    b.Attendre(5, 1000);
    Livrer(b, {Venir(102, 200, 30)});
    b.Attendre(50, 250);
    CHECK(Last("SET_ENTITY_COORDS")->args[2] == PackXY(900, 900) || Last("FREEZE_ENTITY_POSITION")->args[2] == 1);
    b.Attendre(50, 250);
    CHECK(Last("SET_ENTITY_COORDS")->args[2] == PackXY(900, 900) && Last("FREEZE_ENTITY_POSITION")->args[2] == 0);
    CHECK(Count("SET_ENTITY_COORDS_NO_OFFSET") == interdits);

    // au volant : la voiture s'arrete, il descend par la porte, puis il vient ; la voiture, elle, ne bouge pas
    sol = 29.0f;
    b.Attendre(5, 1000);
    b.AuVolant();
    g_results[H("GET_PED_IN_VEHICLE_SEAT")] = {kPed.lo, kPed.hi};
    b.Attendre(3, 300);
    const int descentes = Count("TASK_LEAVE_ANY_VEHICLE"), avant = Count("SET_ENTITY_COORDS");
    Livrer(b, {Venir(102, 200, 30)});
    b.Attendre(4, 100);
    CHECK(Count("TASK_LEAVE_ANY_VEHICLE") == descentes + 1 && Last("TASK_LEAVE_ANY_VEHICLE")->args[0] == kPed.lo && Count("SET_ENTITY_COORDS") == avant);
    g_results.erase(H("GET_VEHICLE_PED_IS_USING"));
    g_results.erase(H("GET_PED_IN_VEHICLE_SEAT"));
    b.Attendre(6, 300);
    CHECK(Count("SET_ENTITY_COORDS") >= avant + 1 && Last("SET_ENTITY_COORDS")->args[0] == kPed.lo && Last("SET_ENTITY_COORDS")->args[2] == PackXY(102, 200));

    // en mission : ni deplace, ni gele, ni arme ; soigne, oui
    b.Partie().mission = [](const shvi_entity_ref&) { return true; };
    b.Attendre(8, 1000);
    const int fige = Count("SET_ENTITY_COORDS"), soins = Count("SET_ENTITY_HEALTH");
    g_results[H("GET_ENTITY_MAX_HEALTH")] = {200};
    if (b.Partie().EnMission()) {
        Livrer(b, {Venir(102, 200, 30)});
        Livrer(b, {Ordre(pv::Action::kGeler, 1)});
        Livrer(b, {Ordre(pv::Action::kSoigner)});
        CHECK(Count("SET_ENTITY_COORDS") == fige && !Tenue(b, "player.freeze") && Count("SET_ENTITY_HEALTH") == soins + 1);
    } else CHECK(!"la mission n'est pas vue");
}

// Le premier ordre de la soiree arrive sur un mort, ou pendant une scene : rien ne se fait sur son corps, ni au milieu de la scene. Des qu'il est revenu,
// ce qui attendait se fait.
void MortOuEnScene() {
    using A = pv::Action;
    for (const bool mort : {true, false}) {
        Banc b;
        g_results[H("GET_ENTITY_MAX_HEALTH")] = {200};
        g_results[H("IS_GAMEPLAY_CAM_RENDERING")] = {1};
        b.Parler(false, "droits\tmoi\tmods=false");
        HoteFrais();
        b.Attendre(3, 300);
        const int soins = Count("SET_ENTITY_HEALTH"), bouges = Count("SET_ENTITY_COORDS"), armes = Count("HNH_GIVE_ITEM"), gels = Count("FREEZE_ENTITY_POSITION");
        g_results[H(mort ? "IS_PED_DEAD_OR_DYING" : "IS_GAMEPLAY_CAM_RENDERING")] = {mort ? 1u : 0u};
        b.Attendre(3, 300);
        Livrer(b, {Ordre(A::kSoigner), Venir(102, 200, 30), Ordre(A::kArmes), Ordre(A::kGeler, 1)});
        b.Attendre(6, 300);
        CHECK(Count("SET_ENTITY_HEALTH") == soins && Count("SET_ENTITY_COORDS") == bouges && Count("HNH_GIVE_ITEM") == armes && Count("FREEZE_ENTITY_POSITION") == gels && !Tenue(b, "player.freeze"));
        g_results[H(mort ? "IS_PED_DEAD_OR_DYING" : "IS_GAMEPLAY_CAM_RENDERING")] = {mort ? 0u : 1u};
        b.Attendre(8, 300);
        CHECK(Count("SET_ENTITY_HEALTH") == soins + 1 && Count("SET_ENTITY_COORDS") > bouges && Count("HNH_GIVE_ITEM") > armes && Tenue(b, "player.freeze"));
    }
}

// « Geler », « Amener », puis « Geler » eteint ou « Tout arrêter » pendant que le decor se charge autour de lui : il reste fige jusqu'au sol, sinon il
// tomberait sous la carte.
void DegeleAvantLeSol() {
    using A = pv::Action;
    for (const A fin : {A::kGeler, A::kArreter}) {
        Banc b;
        b.Parler(false, "droits\tmoi\tmods=false");
        HoteFrais(100, 200, 30);
        g_results[H("GET_ENTITY_COORDS")] = {PackXY(900, 900), F(12)};
        float sol = 29.0f;
        bool charge = false;
        g_faux[H("GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD")] = [&](const std::vector<std::uint64_t>& a) {
            if (!charge) return std::uint64_t{0};
            std::memcpy(reinterpret_cast<void*>(static_cast<std::uintptr_t>(a[2])), &sol, 4);
            return std::uint64_t{1};
        };
        b.Attendre(3, 300);
        Livrer(b, {Ordre(A::kGeler, 1)});
        CHECK(Tenue(b, "player.freeze") && Last("FREEZE_ENTITY_POSITION")->args[2] == 1);
        const int bouges = Count("SET_ENTITY_COORDS");
        Livrer(b, {Venir(102, 200, 30)});
        CHECK(Count("SET_ENTITY_COORDS") == bouges + 1);
        Livrer(b, {Ordre(fin)});
        CHECK(!Tenue(b, "player.freeze") && Last("FREEZE_ENTITY_POSITION")->args[2] == 1);  // eteint, mais le sol n'est pas encore la
        b.Attendre(4, 250);
        CHECK(Last("FREEZE_ENTITY_POSITION")->args[2] == 1);
        charge = true;
        b.Attendre(3, 250);
        CHECK(Last("FREEZE_ENTITY_POSITION")->args[2] == 0 && Last("FREEZE_ENTITY_POSITION")->args[0] == kPed.lo);  // le sol est la : il bouge
    }
}

// Un chargement de plus de cinq secondes, chez l'hote puis chez l'invite : les effets durent « jusqu'à la fin de la partie ou jusqu'à ce que tu décoches »,
// et la page de l'hote dit toujours ce qui est vraiment allume chez l'invite.
void ApresUnChargement() {
    using A = pv::Action;
    const auto charger = [](Banc& b, const shvi_entity_ref& apres) {
        g_results[H("PLAYER_PED_ID")] = {0, 0};
        b.Attendre(70, 100);
        g_results[H("PLAYER_PED_ID")] = {apres.lo, apres.hi};
        b.Attendre(5, 300);
    };
    {
        Banc h;
        h.Parler(true);
        h.Attendre(3, 300);
        h.Dire("regler\tonline.hote.qui\t1");
        h.Dire("regler\tonline.hote.geler\t1");
        h.Image(300);
        CHECK(Partis().size() == 1 && h.Valeur("online.hote.geler") == "1");
        charger(h, {0x5555, 0x6666});
        CHECK(Partis().empty() && pv::Donne(A::kGeler, 1) && h.Valeur("online.hote.geler") == "1");  // l'ami est toujours gele : la case le dit
        h.Dire("agir\tonline.hote.geler");
        const auto l = Partis();
        CHECK(l.size() == 1 && l[0].a == 0);  // et un seul appui le libere
    }
    const char* const tenus[] = {"player.god", "player.nodamage", "player.superjump", "player.fastrun"};
    Banc b;
    b.Parler(false, "droits\tmoi\tmods=false");
    HoteFrais();
    b.Attendre(3, 300);
    for (const A a : {A::kInvincible, A::kSaut, A::kCourse}) Livrer(b, {Ordre(a, 1)});
    charger(b, {0x5555, 0x6666});  // une autre sauvegarde : son personnage n'est plus le meme
    for (const char* id : tenus) CHECK(Tenue(b, id) && b.O(id).accordee);
    CHECK(Last("SET_ENTITY_INVINCIBLE")->args[0] == 0x5555 && Last("SET_ENTITY_INVINCIBLE")->args[2] == 1);
    Livrer(b, {Ordre(A::kArreter)});
    for (const char* id : tenus) CHECK(!Tenue(b, id) && !b.O(id).accordee);
    CHECK(Last("SET_ENTITY_INVINCIBLE")->args[0] == 0x5555 && Last("SET_ENTITY_INVINCIBLE")->args[2] == 0);
    // quitter apres un chargement eteint tout aussi
    Livrer(b, {Ordre(A::kInvincible, 1)});
    charger(b, kPed);
    CHECK(Tenue(b, "player.god"));
    b.Dire("agir\tonline.quitter");
    b.Attendre(4, 300);
    CHECK(!Tenue(b, "player.god") && !b.O("player.god").accordee && Last("SET_ENTITY_INVINCIBLE")->args[0] == kPed.lo && Last("SET_ENTITY_INVINCIBLE")->args[2] == 0);
}

// La partie tombe pendant que mon personnage n'est pas la (chargement, changement de heros), et c'est l'autre heros qui revient : celui d'avant est rendu
// aussi. Sinon il resterait fige et invincible, et le joueur le retrouverait ainsi, en solo.
void LAutreHerosRevient() {
    using A = pv::Action;
    Banc b;
    b.Parler(false, "droits\tmoi\tmods=false");
    HoteFrais();
    b.Attendre(3, 300);
    for (const A a : {A::kInvincible, A::kGeler}) Livrer(b, {Ordre(a, 1)});
    CHECK(Tenue(b, "player.god") && Tenue(b, "player.freeze"));
    g_results[H("PLAYER_PED_ID")] = {0, 0};
    b.Attendre(3, 100);
    g_f.phase = HNH_PERDU;
    b.Attendre(3, 100);
    CHECK(!b.Partie().Active() && !Tenue(b, "player.god") && !Tenue(b, "player.freeze"));
    g_results[H("DOES_ENTITY_EXIST")] = {1};
    const std::size_t avant = g_calls.size();
    g_results[H("PLAYER_PED_ID")] = {0x5555, 0x6666};
    b.Attendre(6, 300);
    std::map<std::string, std::uint64_t> ancien;  // le dernier mot dit au heros d'avant
    for (std::size_t k = avant; k < g_calls.size(); ++k)
        for (const char* nom : {"FREEZE_ENTITY_POSITION", "SET_ENTITY_INVINCIBLE"})
            if (g_calls[k].hash == H(nom) && g_calls[k].args.size() > 2 && g_calls[k].args[0] == kPed.lo) ancien[nom] = g_calls[k].args[2] + 1;
    CHECK(ancien["FREEZE_ENTITY_POSITION"] == 1 && ancien["SET_ENTITY_INVINCIBLE"] == 1);
    for (const char* id : {"player.god", "player.nodamage", "player.freeze"}) CHECK(!Tenue(b, id) && !b.O(id).accordee);
    CHECK(Last("FREEZE_ENTITY_POSITION")->args[2] == 0 && Last("SET_ENTITY_INVINCIBLE")->args[2] == 0);
}

// Un gilet donne par l'hote, puis le createur de personnage : il s'ouvre quand meme, un essai se fait et s'annule, et rien ne se melange.
void GiletPuisCreateur() {
    using Don = trainer::Trainer::Don;
    constexpr std::uint32_t kLunettes = 41000;
    const std::uint32_t lunettes = trainer::HashName32("glasses");
    gil::Vestiaire v;
    auto& t = v.fx.t;
    v.j.Ajoute(kLunettes, lunettes);
    t.Fermer(true);
    t.CreateurEnLigne(true);
    v.Images(32, 250);
    CHECK(t.CreateurPret() && v.Dessus() == 0);
    CHECK(t.Donner("care.armor") == Don::Fait && t.Donner("care.armor") == Don::Attend);  // une seule tenue change a la fois
    v.Poser();
    v.Images(8, 250);
    CHECK(v.Dessus() == gil::kMien && v.jauge == 150.0f && t.Ferme() && t.CreateurPret());
    std::array<std::uint32_t, 22> tenue{};
    tenue[7] = kLunettes;
    CHECK(t.EssayerEnLigne(tenue) == 1 && t.Donner("care.armor") == Don::Attend);  // pendant l'essayage, l'ordre attend
    v.Images(24, 250);
    CHECK(v.j.Element(lunettes) == kLunettes && v.Dessus() == gil::kMien);
    CHECK(t.AnnulerEssaiEnLigne());
    v.Images(36, 250);
    // annuler rend tout comme avant, gilet compris : la regle du menu solo (« Tout comme avant », hnh_gilet_tests.hpp). Un nouvel ordre le remet.
    CHECK(!v.j.Element(lunettes) && v.Dessus() == 0 && t.CreateurPret());
    CHECK(t.Donner("care.armor") == Don::Fait);
    v.Poser();
    v.Images(8, 250);
    CHECK(v.Dessus() == gil::kMien && v.jauge == 150.0f && t.CreateurPret());
    t.CreateurEnLigne(false);
}

// Une voiture : une creation a la fois, le modele demande, et seulement si c'est une voiture.
void Offerte() {
    const Essai accord;
    Banc b;
    AvecVoitures(b);
    int& demandes = Demandes();
    b.Parler(false, "droits\tmoi\tmods=false");
    b.Attendre(3, 300);
    g_results[H("IS_MODEL_VALID")] = {1};
    const std::uint64_t modele = 0x17E47FD641C94862;
    Livrer(b, {Ordre(pv::Action::kVoiture, modele)});
    CHECK(demandes == 0 && AuJournal("hnh_pouvoirs action=8 resultat=7"));  // le jeu dit que ce n'est pas une voiture
    g_results[H("IS_MODEL_A_VEHICLE")] = {1};
    // un autre morceau de la partie en fait deja naitre une : celle-ci attend son tour, et la sienne fait attendre les autres
    const bool stable = hnh_online::ModeStable();
    const HnhEvenement cadeau = Ordre(pv::Action::kVoiture, modele);
    if (stable) {
        hnh_online::pantins::VoitureEnCreation(b.fx.now);
        g_f.evenements = {cadeau};
        for (int k = 0; k < 8; ++k) hnh_online::pantins::VoitureEnCreation(b.fx.now), b.Attendre(1, 50);
        CHECK(demandes == 0);
        b.Attendre(8, 100);
    } else Livrer(b, {cadeau});
    CHECK(demandes == 1 && !AuJournal("hnh_pouvoirs action=8 resultat=0") && b.fx.t.SpawnPending() && hnh_online::pantins::VoitureOccupee(b.fx.now) == stable);
    Livrer(b, {Ordre(pv::Action::kVoiture, modele)});
    b.Attendre(4, 300);
    CHECK(demandes == 1);  // la premiere n'est pas encore la
    CHECK(!b.fx.t.Activate("spawn.vehicle") && demandes == 1 && !pv::DuMenu().lo);
    // elle est la : les autres morceaux de la partie savent que c'est la sienne, tant qu'il n'y en a pas d'autre
    g_results[H("DOES_ENTITY_EXIST")] = {1};
    Tache()[13] = 0x81, Tache()[14] = 1;
    b.Attendre(3, 1100);
    CHECK(pv::DuMenu().lo == 0x81 && pv::DuMenu().hi == 1 && b.fx.t.ConfirmedSpawn().lo == 0x81);
    b.Attendre(3, 1100);
    CHECK(demandes == 2 && AuJournal("hnh_pouvoirs action=8 resultat=0"));  // la deuxieme, redemandee par-dessus : « fait » seulement une fois la
}

// « Tout le monde » : l'hote aussi, sauf pour venir et geler. Ce qu'il avait allume lui-meme reste a lui.
void AussiLHote() {
    Banc b;
    b.Parler(true);
    b.Attendre(3, 300);
    b.Dire("agir\tplayer.superjump");
    CHECK(Tenue(b, "player.superjump") && !b.O("player.superjump").accordee);
    for (const char* mot : {"invincible", "saut", "course", "geler"}) {
        b.Dire(std::string("regler\tonline.hote.") + mot + "\t1");
        b.Attendre(2, 1000);
        CHECK(b.Valeur(std::string("online.hote.") + mot) == "1");
    }
    CHECK(Tenue(b, "player.god") && Tenue(b, "player.nodamage") && Tenue(b, "player.fastrun") && !Tenue(b, "player.freeze") && b.O("player.god").accordee);
    CHECK(b.Message().find("Plus rien") == std::string::npos);  // il vient d'appuyer : la fenetre lui a deja repondu
    b.Dire("regler\tonline.hote.qui\t1");  // elle seule
    b.Image(300);
    CHECK(b.Valeur("online.hote.invincible") == "1" && b.Valeur("online.hote.geler") == "1");
    b.Dire("agir\tonline.hote.geler");
    b.Attendre(2, 1000);
    CHECK(b.Valeur("online.hote.geler") == "0");
    b.Dire("regler\tonline.hote.qui\t0");
    b.Dire("agir\tonline.hote.arreter");
    b.Attendre(3, 300);
    CHECK(!Tenue(b, "player.god") && !Tenue(b, "player.nodamage") && !Tenue(b, "player.fastrun") && Tenue(b, "player.superjump"));
    for (const char* mot : {"invincible", "saut", "course", "geler"}) CHECK(b.Valeur(std::string("online.hote.") + mot) == "0");
    // a la fin de la partie, ce que « Tout le monde » lui avait allume s'en va aussi
    b.Attendre(3, 1000);
    b.Dire("regler\tonline.hote.invincible\t1");
    b.Attendre(3, 300);
    CHECK(Tenue(b, "player.god"));
    b.Dire("agir\tonline.quitter");
    b.Attendre(3, 300);
    CHECK(!Tenue(b, "player.god") && Tenue(b, "player.superjump") && b.La("player.god"));
}

// De bout en bout : ce que la page de l'hote envoie vraiment, le vrai menu d'un invite le fait, une fois.
void DeBoutEnBout() {
    const Essai accord;
    const char* const mots[] = {"soigner", "armes", "invincible", "police.3", "police", "saut", "course", "geler", "modele", "arreter"};
    std::map<std::string, HnhEvenement> envoyes;
    {
        Banc b;
        AvecVoitures(b);
        b.Parler(true);
        b.Dire("regler\tonline.hote.qui\t1");
        for (const char* mot : mots) {
            b.Attendre(2, 1000);
            g_f.partis.clear();
            b.Dire(std::string("agir\tonline.hote.") + mot);
            const auto l = Partis();
            CHECK(l.size() == 1 && l[0].vers == 1);
            if (!l.empty()) envoyes[mot] = l[0];
        }
    }
    CHECK(envoyes.size() == std::size(mots));
    Banc b;
    AvecVoitures(b);
    g_results[H("GET_ENTITY_MAX_HEALTH")] = {200};
    g_results[H("IS_MODEL_VALID")] = {1};
    g_results[H("IS_MODEL_A_VEHICLE")] = {1};
    b.Parler(false, "droits\tmoi\tmods=false");
    HoteFrais();
    b.Attendre(3, 300);
    const int soins = Count("SET_ENTITY_HEALTH"), etoiles = Count("CLEAR_PLAYER_WANTED_LEVEL");
    for (const char* mot : mots) {
        b.Attendre(2, 1000);
        const std::string m = mot;
        const int etoilesAvant = Count("CLEAR_PLAYER_WANTED_LEVEL");
        Livrer(b, {envoyes[m]});
        if (m == "soigner") CHECK(Count("SET_ENTITY_HEALTH") == soins + 1);
        if (m == "armes") CHECK(Count("HNH_GIVE_ITEM") > 20);
        if (m == "invincible") CHECK(Tenue(b, "player.god") && Tenue(b, "player.nodamage"));
        if (m == "police.3") CHECK(b.Message() == "La police te cherche : 3 étoiles.");
        if (m == "police") CHECK(Count("CLEAR_PLAYER_WANTED_LEVEL") > etoilesAvant && etoilesAvant >= etoiles);
        if (m == "saut") CHECK(Tenue(b, "player.superjump"));
        if (m == "course") CHECK(Tenue(b, "player.fastrun"));
        if (m == "geler") CHECK(Tenue(b, "player.freeze"));
        if (m == "modele") CHECK(Demandes() == 1);
        if (m == "arreter")
            for (const char* id : {"player.god", "player.nodamage", "player.superjump", "player.fastrun", "player.freeze"}) CHECK(!Tenue(b, id));
        Livrer(b, {envoyes[m]});  // redit : rien de plus
    }
    CHECK(Count("SET_ENTITY_HEALTH") == soins + 1 && Demandes() == 1 && b.fx.t.Ferme() && !b.La("player.god"));
}

// ================================================================== les mots de la page

void Mots() {
    // la foule : avec qui, vraiment. Quatre bits par place.
    Banc b;
    b.Parler(false, "droits\tmoi\tmods=false");
    g_f.presents = 7;
    b.Attendre(3, 300);
    auto& page = b.f.LaPageEnLigne();
    auto& c = const_cast<hnh_online::Contexte&>(b.Partie().Ici());
    const auto dit = [&](std::uint32_t maitres, int niveau) { c.maitres = maitres; return page.Passants(niveau); };
    CHECK(dit(0xFFFF, 2).find("Seul ici : les vôtres.") != std::string::npos && dit(0xF210, 2).find("Seul ici : les vôtres.") != std::string::npos);
    CHECK(dit(0xF200, 2).find("Partagés avec l'hôte.") != std::string::npos && dit(0xF200, 2).find("les mêmes voitures") != std::string::npos);
    CHECK(dit(0xF200, 1).find("Partagés avec l'hôte.") != std::string::npos && dit(0xF200, 1).find("La circulation reste à chacun") != std::string::npos);
    CHECK(dit(0xF220, 2).find("Partagés avec un ami proche.") != std::string::npos && dit(0xF110, 2).find("Partagés avec un ami proche.") != std::string::npos);
    for (const std::uint32_t m : {0xFFFFu, 0xF200u, 0xF110u}) CHECK(dit(m, 0).find("Coupé après un arrêt du jeu.") != std::string::npos);
    // chaque rangee de la page de l'hote tient, avec le nom le plus long, dans les deux langues
    for (const bool anglais : {false, true}) {
        const Essai accord;
        Banc h(anglais);
        AvecVoitures(h);
        h.Parler(true);
        h.Entendre({"joueur\tla\tplace=1 id=\"id-ami\" nom=\"" + std::string(60, 'M') + "\" role=\"membre\" present=true ping=31"});
        g_f.autres[1].pos[0] = -9000;
        g_f.autres[1].pos[1] = 9000;
        g_f.autres[1].drapeaux = HNH_VIVANT | HNH_EN_MISSION;
        g_f.autres[1].sante = g_f.autres[1].armure = 1000;
        g_f.autres[1].vehicule = 3;
        g_f.autres[1].siege = 1;
        g_f.frais[1] = true;
        h.Dire("regler\tonline.hote.qui\t1");
        h.Image(300);
        int n = 0;
        const auto tient = [&] {
            const auto* p = h.Ligne("C", "hote");
            CHECK(p && fen::Lettres((*p)[4]) <= 115);
            for (const auto& l : h.vu) {
                if (l[0] == "M") CHECK(fen::Lettres(l[3]) <= 130);
                if (l[0] != "O" || l[1].rfind("online.hote.", 0) != 0) continue;
                ++n;
                const bool bon = l.size() == 13 && !l[4].empty() && !l[11].empty() && !l[12].empty() && fen::Lettres(l[4]) <= 24 && fen::Lettres(l[11]) <= 60 && fen::Lettres(l[12]) <= 130 && Boutons(l[10]);
                if (!bon) std::printf("  hote, %s : un mot manque, ou deborde (%zu lettres)\n", l[1].c_str(), l.size() > 12 ? fen::Lettres(l[12]) : 0);
                CHECK(bon);
            }
        };
        tient();
        CHECK(n == 26 && h.La("online.heure") && h.La("online.ciel"));  // 1.17 : dont « Pour », en haut de huit pages
        for (const char* mot : {"soigner", "venir", "aller", "reparer", "modele", "geler", "arreter"}) h.Dire(std::string("agir\tonline.hote.") + mot), h.Image(300), tient();
    }
}

void Pouvoirs() {
    pv::M() = {};
    SeulementEnLigne();
    PageDeLHote();
    Format();
    Recus();
    Eteints();
    Amene();
    MortOuEnScene();
    DegeleAvantLeSol();
    ApresUnChargement();
    LAutreHerosRevient();
    GiletPuisCreateur();
    Offerte();
    AussiLHote();
    DeBoutEnBout();
    Mots();
    std::printf("actions de l'hote : qui voit quoi, page, format, rejeu, rafale, effets eteints, venir, voiture, tout le monde, de bout en bout, mots\n");
}
