// HNH : les degats realistes (samples/trainer/hnh_degats.hpp) contre un jeu imite : des voitures, leurs pieces, leur solidite et leurs degats.
// Inclus par trainer_tests.cpp, dont il prend le jeu imite.
#pragma once

namespace deg {

namespace regle = trainer::hnh::degats;

const shvi_entity_ref kAutre{0x5555, 0x6666};
constexpr const char* kLire = "_0x127FAA37E18754BC";
constexpr const char* kPris = "_0x3AF90116C7183177";
constexpr const char* kPoser = "_0xE328B8CEB1FC19FA";

struct Piece { float jeu = 0, solidite = 0, pris = 0; };

struct Monde {
    std::map<std::uint64_t, std::map<std::uint32_t, Piece>> voitures;  // par le debut de leur reference
    std::map<std::uint64_t, float> metres;                             // leur distance au joueur
    std::set<std::uint64_t> script;                                    // celles qu'un script tient
    bool mission = false;
    int poses = 0;
    bool bon = true;  // chaque solidite posee etait entre le degat deja pris et celle du jeu, sur une piece qui existe

    Monde() {
        g_faux[H(kLire)] = [this](const std::vector<std::uint64_t>& a) { const Piece* p = Trouver(a); return F(p ? p->solidite : 0.0f); };
        g_faux[H(kPris)] = [this](const std::vector<std::uint64_t>& a) { const Piece* p = Trouver(a); return F(p ? p->pris : 0.0f); };
        g_faux[H(kPoser)] = [this](const std::vector<std::uint64_t>& a) -> std::uint64_t {
            Piece* p = Trouver(a);
            const float s = shvi_u2f(a[3]);
            ++poses;
            bon = bon && p && s > 0.0f && s >= p->pris && s <= p->jeu;
            if (p) p->solidite = s;
            return 0;
        };
        g_faux[H("DOES_ENTITY_EXIST")] = [this](const std::vector<std::uint64_t>& a) -> std::uint64_t { return voitures.count(a[0]) ? 1 : 0; };
        g_faux[H("IS_ENTITY_A_MISSION_ENTITY")] = [this](const std::vector<std::uint64_t>& a) -> std::uint64_t { return script.count(a[0]) ? 1 : 0; };
        g_faux[H("_0xDDDB538E4C474272")] = [this](const std::vector<std::uint64_t>&) -> std::uint64_t { return mission ? 1 : 0; };
        g_faux[H("GET_ENTITY_COORDS")] = [this](const std::vector<std::uint64_t>& a) { const auto it = metres.find(a[0]); return PackXY(it == metres.end() ? 0.0f : it->second, 0.0f); };
    }
    ~Monde() { g_faux.clear(); }
    Piece* Trouver(const std::vector<std::uint64_t>& a) {
        const auto v = voitures.find(a[0]);
        if (v == voitures.end()) return nullptr;
        const auto p = v->second.find(static_cast<std::uint32_t>(a[2]));
        return p == v->second.end() ? nullptr : &p->second;
    }
    void Voiture(std::uint64_t qui, float loin = 5.0f) {
        for (const auto& [nom, s] : std::map<std::string, float>{{"engine", 100.0f}, {"bonnet", 40.0f}, {"headlight_l", 5.0f}, {"wheel_lf", 60.0f}, {"hub_lf", 90.0f},
                                                                 {"bodyshell", 500.0f}, {"fueltank", 80.0f}})
            voitures[qui][regle::Cle(nom)] = Piece{s, s, 0.0f};
        metres[qui] = loin;
    }
    Piece& P(std::uint64_t qui, const char* nom) { return voitures[qui][regle::Cle(nom)]; }
    float S(const char* nom, std::uint64_t qui = kVeh.lo) { return P(qui, nom).solidite; }
    bool CommeLeJeu(std::uint64_t qui) const {  // au chiffre pres
        for (const auto& [cle, p] : voitures.at(qui)) if (p.solidite != p.jeu) return false;
        return true;
    }
};
void Monter(const shvi_entity_ref& v) { g_results[H("GET_VEHICLE_PED_IS_USING")] = {v.lo, v.hi}; }
void Descendre() { g_results.erase(H("GET_VEHICLE_PED_IS_USING")); }
bool Proche(float a, float b) { return std::fabs(a - b) < 0.01f; }
bool Mettre(Fixture& fx, const char* id, int v) { fx.t.Find(id)->i = v; return fx.t.Activate(id); }
bool Dit(const Fixture& fx, const char* mots) { return fx.t.Notice().find(mots) != std::string::npos; }

void Calcul() {
    using regle::Zone;
    CHECK(regle::Cle("engine") == 0x1324C9DAu && regle::Cle("bonnet") == 0x659DA09Bu && regle::Cle("headlight_r") == 0xE7ACEA50u && regle::Cle("wheel_lf") == 0xC5632281u);
    std::set<std::uint32_t> cles;
    for (const regle::Piece& p : regle::kPieces) {
        CHECK(cles.insert(p.cle).second);
        CHECK(std::string(p.nom).find("tank") == std::string::npos && std::string(p.nom).find("petrol") == std::string::npos);  // jamais le reservoir
    }
    const regle::Reglage depart;
    CHECK(regle::Facteur(depart, Zone::kTole) == 2.0f && regle::Facteur(depart, Zone::kMoteur) == 1.5f && regle::Facteur(depart, Zone::kRoues) == 1.5f);
    CHECK(regle::Facteur({100, 100, 100, 100}, Zone::kTole) == 1.0f && regle::Facteur({300, 100, 100, 0}, Zone::kMoteur) == 3.0f && regle::Facteur({300, 100, 100, 0}, Zone::kRoues) == 1.0f);
    CHECK(regle::Facteur({9999, 400, -5, 0}, Zone::kTole) == 3.0f && regle::Facteur({9999, 400, -5, 0}, Zone::kMoteur) == 1.0f && regle::Facteur({-50, 100, 0, 0}, Zone::kTole) == 1.0f);
    CHECK(regle::Solidite(100, 0, 1) == 100.0f && regle::Solidite(100, 0, 2) == 50.0f && regle::Solidite(100, 50, 2) == 75.0f);
    CHECK(regle::Solidite(100, 100, 3) == 100.0f && regle::Solidite(100, 150, 3) == 100.0f && regle::Solidite(100, -1, 3) == 100.0f);  // cassee, ou n'importe quoi
    const float rien = std::numeric_limits<float>::quiet_NaN();
    CHECK(regle::Solidite(100, rien, 3) == 100.0f && regle::Solidite(100, 0, rien) == 100.0f);
    for (float origine : {0.01f, 1.0f, 37.5f, 1.0e6f})
        for (int d = 0; d <= 40; ++d)
            for (float f = 1.0f; f <= 3.0f; f += 0.1f) {
                const float pris = origine * static_cast<float>(d) / 40.0f, s = regle::Solidite(origine, pris, f);
                CHECK(s >= pris && s <= origine && s > 0.0f);
            }
}

// Cocher a pied, monter, decocher : une seule pose, puis presque rien, puis tout comme avant.
void UneVoiture() {
    Fixture fx;
    Monde m;
    m.Voiture(kVeh.lo);
    m.script.insert(kVeh.lo);  // la voiture personnelle est a un script : hors mission, ce n'est pas un refus
    CHECK(fx.t.Set("veh.damage", true) && m.poses == 0 && Count(kLire) == 0);
    Monter(kVeh);
    fx.Frame(800);
    CHECK(Proche(m.S("bonnet"), 20.0f) && Proche(m.S("headlight_l"), 2.5f) && Proche(m.S("bodyshell"), 250.0f));
    CHECK(Proche(m.S("engine"), 66.667f) && Proche(m.S("wheel_lf"), 40.0f) && Proche(m.S("hub_lf"), 60.0f) && m.poses == 6);
    for (const Call& c : g_calls)  // le reservoir n'est ni lu ni change
        if (c.hash == H(kLire) || c.hash == H(kPoser)) CHECK(static_cast<std::uint32_t>(c.args[2]) != regle::Cle("fueltank"));
    CHECK(std::any_of(g_log.begin(), g_log.end(), [](const std::string& l) { return l.find("degats : 6 pieces") != std::string::npos; }));
    // rien n'a bouge : pas une pose de plus, et huit lectures au plus toutes les 750 ms
    for (int k = 0; k < 30; ++k) {
        const int avant = Count(kLire) + Count(kPris);
        fx.Frame(760);
        CHECK(Count(kLire) + Count(kPris) - avant <= 8);
    }
    const std::size_t entre = g_calls.size();
    fx.Frame(16);
    CHECK(m.poses == 6 && g_calls.size() - entre < 12);  // entre deux, aucune lecture de piece
    CHECK(fx.t.Set("veh.damage", false) && m.CommeLeJeu(kVeh.lo) && m.poses == 12 && m.bon);
    fx.Frame(800);
    CHECK(m.poses == 12);
}

void Curseurs() {
    Fixture fx;
    Monde m;
    m.Voiture(kVeh.lo);
    m.Voiture(kAutre.lo);
    // a pied, une valeur ne part pas, comme toutes celles des vehicules
    CHECK(!Mettre(fx, "veh.damageforce", 300) && fx.t.Find("veh.damageforce")->i == 200 && Dit(fx, "Monte d'abord dans un véhicule."));
    Monter(kVeh);
    fx.Frame();
    CHECK(Mettre(fx, "veh.damageforce", 300) && m.poses == 0);  // la case n'est pas cochee
    CHECK(fx.t.Set("veh.damage", true) && Proche(m.S("bonnet"), 13.333f) && Proche(m.S("engine"), 50.0f) && Proche(m.S("wheel_lf"), 30.0f));
    CHECK(Mettre(fx, "veh.damagewheels", 0) && m.S("wheel_lf") == 60.0f && m.S("hub_lf") == 90.0f && Proche(m.S("bonnet"), 13.333f));
    CHECK(Mettre(fx, "veh.damageengine", 100) && Proche(m.S("engine"), 33.333f));
    CHECK(Mettre(fx, "veh.damagebody", 0) && m.S("bonnet") == 40.0f && m.S("bodyshell") == 500.0f);
    CHECK(Mettre(fx, "veh.damageforce", 100) && m.CommeLeJeu(kVeh.lo));  // 100 % : le jeu
    CHECK(Mettre(fx, "veh.damageforce", 250) && Mettre(fx, "veh.damagebody", 100) && Proche(m.S("bonnet"), 16.0f));
    // une autre voiture : l'ancienne est rendue, les reglages restent
    Monter(kAutre);
    fx.Frame();
    fx.Frame();
    CHECK(m.CommeLeJeu(kVeh.lo) && Proche(m.S("bonnet", kAutre.lo), 16.0f) && Proche(m.S("engine", kAutre.lo), 40.0f) && m.S("wheel_lf", kAutre.lo) == 60.0f);
    CHECK(fx.t.Find("veh.damageforce")->i == 250 && fx.t.Find("veh.damagewheels")->i == 0 && fx.t.Find("veh.damage")->on);
    // descendu : elle reste comme elle est ; decocher a pied la rend
    Descendre();
    fx.Frame(800);
    fx.Frame(800);
    CHECK(Proche(m.S("bonnet", kAutre.lo), 16.0f));
    CHECK(fx.t.Set("veh.damage", false) && m.CommeLeJeu(kAutre.lo) && m.bon);
}

// Une voiture deja abimee : la part usee d'une piece ne sort jamais de 0 a 1, et une piece cassee n'est pas touchee.
void Epave() {
    Fixture fx;
    Monde m;
    m.Voiture(kVeh.lo);
    m.P(kVeh.lo, "bonnet").pris = 30.0f;
    m.P(kVeh.lo, "engine").pris = 100.0f;
    Monter(kVeh);
    fx.Frame();
    CHECK(fx.t.Set("veh.damage", true) && Proche(m.S("bonnet"), 35.0f) && m.S("engine") == 100.0f);
    m.P(kVeh.lo, "bonnet").pris = 35.0f;  // le choc suivant la casse : le jeu s'arrete a la solidite
    const int poses = m.poses;
    for (int k = 0; k < 6; ++k) fx.Frame(760);
    CHECK(m.poses == poses && Proche(m.S("bonnet"), 35.0f));
    CHECK(std::any_of(g_log.begin(), g_log.end(), [](const std::string& l) { return l.find("choc, bonnet +5, en tout 35 sur 35 (jeu 40)") != std::string::npos; }));
    CHECK(Mettre(fx, "veh.damageforce", 300) && Proche(m.S("bonnet"), 36.667f));
    CHECK(fx.t.Set("veh.damage", false) && m.CommeLeJeu(kVeh.lo) && m.bon);
}

// Le jeu repare la voiture, ou lui rend ses solidites : on recommence. Une mission choisit la sienne : on la lui laisse. Rien ne se cumule.
void Reparee() {
    Fixture fx;
    Monde m;
    m.Voiture(kVeh.lo);
    m.P(kVeh.lo, "bonnet").pris = 30.0f;
    Monter(kVeh);
    fx.Frame();
    CHECK(fx.t.Set("veh.damage", true) && Proche(m.S("bonnet"), 35.0f));
    m.P(kVeh.lo, "bonnet").pris = 0.0f;  // reparee, nos solidites y sont encore
    for (int k = 0; k < 4; ++k) fx.Frame(760);
    CHECK(Proche(m.S("bonnet"), 20.0f));
    for (auto& [cle, p] : m.voitures[kVeh.lo]) p.solidite = p.jeu;  // reparee, elles n'y sont plus
    for (int k = 0; k < 4; ++k) fx.Frame(760);
    CHECK(Proche(m.S("bonnet"), 20.0f) && Proche(m.S("engine"), 66.667f) && Proche(m.S("bodyshell"), 250.0f));
    m.P(kVeh.lo, "hub_lf").solidite = 7.0f;  // quelqu'un d'autre
    const int poses = m.poses;
    for (int k = 0; k < 40; ++k) fx.Frame(760);
    CHECK(m.S("hub_lf") == 7.0f && m.poses == poses && Proche(m.S("bonnet"), 20.0f) && Proche(m.S("wheel_lf"), 40.0f));
    m.P(kVeh.lo, "engine").solidite = 12.0f;  // et juste avant de decocher
    CHECK(fx.t.Set("veh.damage", false) && m.S("hub_lf") == 7.0f && m.S("engine") == 12.0f && m.S("bonnet") == 40.0f && m.S("wheel_lf") == 60.0f && m.bon);
}

void Mission() {
    Fixture fx;
    Monde m;
    m.Voiture(kVeh.lo);
    m.Voiture(kAutre.lo);
    m.script.insert(kVeh.lo);
    m.mission = true;
    Monter(kVeh);
    fx.Frame();
    fx.t.Set("veh.damage", true);
    CHECK(m.poses == 0 && Dit(fx, "cette voiture sert à la mission") && fx.t.Find("veh.damage")->on);
    const std::uint32_t dites = fx.t.Notices();
    for (int k = 0; k < 5; ++k) fx.Frame(760);
    CHECK(m.poses == 0 && fx.t.Notices() == dites);  // dit une seule fois
    CHECK(std::count_if(g_log.begin(), g_log.end(), [](const std::string& l) { return l.find("degats : voiture laissee au jeu") != std::string::npos; }) == 1);
    m.mission = false;  // finie : elle prend, sans rien recocher
    fx.Frame(760);
    CHECK(Proche(m.S("bonnet"), 20.0f));
    m.mission = true;  // une autre commence avec cette voiture : elle est rendue
    fx.Frame(760);
    CHECK(m.CommeLeJeu(kVeh.lo) && fx.t.Notices() == dites + 1 && Dit(fx, "cette voiture sert à la mission"));
    Monter(kAutre);  // une voiture de la rue, pendant la mission
    fx.Frame(760);
    CHECK(Proche(m.S("bonnet", kAutre.lo), 20.0f) && m.CommeLeJeu(kVeh.lo) && m.bon);
    // le noyau ne connait pas la question : la voiture est reglee, comme hors mission
    g_bound.erase(H("_0xDDDB538E4C474272"));
    Monter(kVeh);
    fx.Frame(760);
    CHECK(Proche(m.S("bonnet"), 20.0f));
}

// La voiture d'avant n'existe plus : on ne l'appelle plus. Et ce que le menu dit.
void Disparue() {
    Fixture fx;
    Monde m;
    m.Voiture(kVeh.lo);
    m.Voiture(kAutre.lo);
    Monter(kVeh);
    fx.Frame();
    fx.t.Set("veh.damage", true);
    m.voitures.erase(kVeh.lo);
    Monter(kAutre);
    g_calls.clear();
    fx.Frame(760);
    fx.Frame(760);
    for (const Call& c : g_calls)
        if (c.hash == H(kLire) || c.hash == H(kPris) || c.hash == H(kPoser)) CHECK(c.args[0] == kAutre.lo);
    CHECK(Proche(m.S("bonnet", kAutre.lo), 20.0f) && m.bon);
    fx.t.Set("veh.damage", false);
    fx.t.Set("veh.god", true);
    fx.t.Set("veh.damage", true);
    CHECK(Dit(fx, "éteins aussi « Véhicule indestructible »"));
    m.voitures[0x7777][regle::Cle("fueltank")] = Piece{80.0f, 80.0f, 0.0f};  // un vehicule sans aucune piece de la liste
    Monter({0x7777, 1});
    fx.Frame(760);
    CHECK(Dit(fx, "rien à régler sur ce véhicule"));
    const std::uint32_t dites = fx.t.Notices();
    for (int k = 0; k < 5; ++k) fx.Frame(760);
    CHECK(fx.t.Notices() == dites && m.CommeLeJeu(0x7777));
}

// Les voitures proches : six au plus, les plus proches d'abord, jamais celle d'un script ; un travail borne a chaque image ; tout se rend.
void Proches() {
    Fixture fx;
    Monde m;
    m.Voiture(kVeh.lo, 0.0f);
    g_vehicles = {kVeh};
    for (std::uint64_t k = 1; k <= 60; ++k) {  // 4 m, 8 m, 12 m…
        m.Voiture(0x9000 + k, 4.0f * static_cast<float>(k));
        g_vehicles.insert(g_vehicles.begin(), {0x9000 + k, 1});
    }
    m.script.insert(0x9002);
    Monter(kVeh);
    fx.Frame();
    CHECK(fx.t.Set("veh.damagenear", true));
    std::size_t auPlus = 0;
    const auto images = [&](int n) {
        for (int k = 0; k < n; ++k) {
            const std::size_t avant = g_calls.size();
            fx.Frame(16);
            auPlus = std::max(auPlus, g_calls.size() - avant);
        }
    };
    const auto reglees = [&] {
        std::string s;
        for (std::uint64_t k = 1; k <= 60; ++k) if (!m.CommeLeJeu(0x9000 + k)) s += std::to_string(k) + " ";
        return s;
    };
    images(120);
    CHECK(reglees() == "1 3 4 5 6 7 " && Proche(m.S("bonnet", 0x9001), 20.0f) && Proche(m.S("engine", 0x9007), 66.667f) && m.CommeLeJeu(kVeh.lo));
    CHECK(auPlus <= 90);
    if (auPlus > 90) std::printf("  degats : %d appels dans une image\n", static_cast<int>(auPlus));
    // une image sans rien a faire ne demande rien aux vehicules
    const int lues = Count(kLire) + Count(kPris) + Count(kPoser);
    images(20);
    CHECK(Count(kLire) + Count(kPris) + Count(kPoser) == lues);
    // l'une s'en va : elle est rendue, et la suivante la remplace
    m.metres[0x9003] = 70.0f;
    images(400);
    CHECK(reglees() == "1 4 5 6 7 8 ");
    // la force change : elles la prennent
    CHECK(Mettre(fx, "veh.damageforce", 300));
    images(20);
    CHECK(Proche(m.S("bonnet", 0x9001), 13.333f) && Proche(m.S("bonnet", 0x9008), 13.333f));
    // monter dans l'une d'elles : sa solidite ne se divise pas une deuxieme fois
    fx.t.Set("veh.damage", true);
    CHECK(Proche(m.S("bonnet"), 13.333f));
    Monter({0x9001, 1});
    fx.Frame(760);
    images(400);
    CHECK(Proche(m.S("bonnet", 0x9001), 13.333f) && m.bon);
    // l'ancienne est rendue ; a zero metre, elle devient une voisine comme une autre
    fx.t.Set("veh.damage", false);
    CHECK(m.CommeLeJeu(0x9001));
    CHECK(fx.t.Set("veh.damagenear", false) && reglees().empty() && m.CommeLeJeu(kVeh.lo) && m.bon);
    const int fini = m.poses;
    images(300);
    CHECK(m.poses == fini && auPlus <= 90);
}

// Monter dans une voiture proche dont les pieces sont encore en train d'etre cherchees : chaque piece n'est posee qu'une fois.
void AMoitie() {
    Fixture fx;
    Monde m;
    m.Voiture(kAutre.lo);
    g_vehicles = {kAutre};
    fx.Frame();
    CHECK(fx.t.Set("veh.damagenear", true) && fx.t.Set("veh.damage", true));
    for (int k = 0; k < 3; ++k) fx.Frame(16);
    CHECK(Count(kLire) > 0 && Count(kLire) < static_cast<int>(regle::kNoms) && Proche(m.S("engine", kAutre.lo), 66.667f) && m.S("headlight_l", kAutre.lo) == 5.0f);
    Monter(kAutre);
    fx.Frame(760);
    fx.Frame(760);
    CHECK(m.poses == 6 && Proche(m.S("engine", kAutre.lo), 66.667f) && Proche(m.S("bonnet", kAutre.lo), 20.0f) && Proche(m.S("headlight_l", kAutre.lo), 2.5f) && m.bon);
    CHECK(fx.t.Set("veh.damagenear", false) && Proche(m.S("bonnet", kAutre.lo), 20.0f));  // la sienne reste reglee
    CHECK(fx.t.Set("veh.damage", false) && m.CommeLeJeu(kAutre.lo));
}

// Par la fenetre : bouger un curseur coche la case ; a pied, chaque ligne repond.
void Fenetre() {
    for (bool anglais : {false, true}) {
        fen::Banc b(true, anglais);
        Monde m;
        m.Voiture(kVeh.lo);
        for (const char* id : {"veh.damage", "veh.damageforce", "veh.damagebody", "veh.damageengine", "veh.damagewheels", "veh.damagenear"})
            CHECK((*b.Ligne("O", id))[3].find('e') != std::string::npos);  // chaque ligne porte la marque « a l'essai »
        b.Dire("regler\tveh.damageforce\t250");
        CHECK(b.Message() == (anglais ? "Get in a vehicle first." : "Monte d'abord dans un véhicule.") && !b.O("veh.damage").on);
        b.Dire("regler\tveh.damagenear\t1");
        CHECK(b.Message() == (anglais ? "Nearby cars too: on." : "Aussi les voitures proches : activé."));
        b.Dire("regler\tveh.damagenear\t0");
        b.AuVolant();
        b.Dire("regler\tveh.damageforce\t250");
        CHECK(b.O("veh.damage").on && b.Message() == (anglais ? "Damage strength: 250%." : "Force des dégâts : 250\xC2\xA0%.") && Proche(m.S("bonnet"), 16.0f));
        b.Dire("regler\tveh.damageforce\t9999");
        CHECK(b.O("veh.damageforce").i == 300 && Proche(m.S("bonnet"), 13.333f));
        b.Dire("agir\tmenu.alloff");
        CHECK(!b.O("veh.damage").on && m.CommeLeJeu(kVeh.lo) && b.O("veh.damageforce").i == 300 && m.bon);
    }
}

void Tout() {
    Calcul();
    UneVoiture();
    Curseurs();
    Epave();
    Reparee();
    Mission();
    Disparue();
    Proches();
    AMoitie();
    Fenetre();
}

}  // namespace deg
