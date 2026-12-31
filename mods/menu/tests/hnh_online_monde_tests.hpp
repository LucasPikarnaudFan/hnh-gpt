// SPDX-License-Identifier: GPL-3.0-or-later
// La foule partagee (hnh_online_monde.hpp) sur plusieurs PC imites, avec le jeu et le cable de hnh_online_quatre_tests.hpp. Ici s'ajoutent : une rue
// vivante chez chacun (trente passants et douze voitures chez l'hote, d'autres ailleurs), des entites de mission, la moitie « monde » de la fausse
// bibliotheque, et les fonctions du jeu que seule la foule emploie. Une fonction donnee a qui il ne faut pas compte comme une faute.
#pragma once
#include <functional>
#include "hnh_online_quatre_tests.hpp"

// La derniere version de hnh_online_vehicules.hpp adopte une copie de la foule qui a roule un peu plus loin ; une plus ancienne, non.
namespace hnh_online {
inline constexpr float kAdopterM = 0;
namespace vehicules { inline constexpr bool kAdopteLoin = kAdopterM > 0; }
}

namespace foule {

namespace mo = hnh_online::monde;
static_assert(mo::kAvecLesPantins, "hnh_online_monde.hpp est lu avant que hnh_online_pantins.hpp ne soit annonce");
namespace ta = hnh_online::tables;
namespace ve = hnh_online::vehicules;
using quatre::A;
using quatre::E;
using quatre::Etre;
using quatre::g_m;
using quatre::kPcs;
using quatre::Monde;
using quatre::Ref;
using quatre::Soiree;
using quatre::V3;
using quatre::Vec;

// ================================================================== ce que le banc a quatre ne sait pas d'un passant
struct Ame {
    bool mission = false, animal = false, fuit = false, peur = false, mains = false, marque = false, attaque = false, vit = false;
    std::uint32_t solA = 0, pauseA = 0;      // a terre jusque-la ; arrive au bout, il s'arrete un instant avant de repartir
    V3 a, b;                                 // il va de l'un a l'autre
    float allure = 0, roule = 0, vire = 0;   // a pied ; ou au volant
    int coups = 0;                           // combien de fois sa vie a ete changee
    // 1.16.1 : il se bat (contre qui ; 0 : personne), a coups de poing, il vole ; son camp ; combien d'ordres de combat ou de fuite il a recus
    std::uint64_t contre = 0;
    bool melee = false, vole = false;
    std::uint32_t groupe = 0;
    int combats = 0, fuites = 0;
};
struct Rue {
    std::map<std::uint64_t, Ame> ames;
    std::uint32_t densiteA = 0, essaimA = 0;
    float pietons = 1, voitures = 1;         // les derniers multiplicateurs demandes
    bool dits = false;
    int cible = 0, cibleV = 0;               // combien d'ambiants le jeu entretient autour du joueur ; 0 : il n'en fait pas naitre
    int coupes = 0, ecrits = 0, rendus = 0, listes = 0, densites = 0, joueursLoin = 0;
    std::uint64_t suivant = 1000;
    bool flics = true, ignore = false;       // 1.16.1 : la police de ce PC peut naitre ; elle ne reagit plus a lui
    int maximum = 6;                         // les etoiles que ce joueur accepte
};
std::map<const Monde*, Rue> g_rues;
Rue& LaRue() { return g_rues[g_m]; }
Ame* SonAme(const std::uint64_t* a) { const auto i = LaRue().ames.find(a[0]); return i == LaRue().ames.end() ? nullptr : &i->second; }
const hnh_online::Contexte& g_joueurs(int k);  // les personnages des autres joueurs et les voitures partagees, chez lui
float g_simple = 1e9f;                       // plus loin que cela de mon joueur, le jeu simplifie un passant
// relecture, jetable
std::uint64_t g_jamais = 0;       // un modele que ce jeu ne finit jamais de charger
std::set<std::uint64_t> g_jamaisAussi;
std::uint64_t g_bete = 0;         // le modele d'un animal, que le jeu du maitre n'a pas reconnu
int g_vieBete = 0;                // combien de fois l'invite a ecrit la vie d'une telle copie
int g_fantomes = 0, g_assises = 0; // ordres de s'asseoir vers une voiture qui n'existe plus ; tous les ordres
bool g_sansMoi = false;           // PLAYER_PED_ID ne rend plus personne chez l'invite
std::uint64_t g_derniere = 0;     // la voiture dont l'invite est descendu

bool Bete(std::uint64_t modele) { return modele == quatre::kChien; }
bool Vu(const Monde& m, const V3& p) {       // devant la camera du joueur, a moins de deux cents metres
    const Etre& moi = m.etres.at(Monde::moi);
    const V3 d = ve::Moins(p, moi.pos);
    const float n = std::hypot(d.x, d.y);
    return n < 200 && (n < 0.5f || (-std::sin(moi.cap) * d.x + std::cos(moi.cap) * d.y) / n > 0.5f);
}
bool Simplifie(const Ref& r) {
    const Etre* e = g_m ? g_m->Lui(r) : nullptr;
    return e && !e->voiture && ve::Long(ve::Moins(e->pos, g_m->Moi().pos)) > g_simple;
}
// Un ordre qui ecrit : jamais sur la mission, un animal ou l'autre personnage de l'histoire ; ni a quelqu'un de simplifie.
void Ecrit(Monde& m, std::uint64_t id, const char* quoi, bool corps) {
    const auto i = m.etres.find(id);
    if (i == m.etres.end() || id == Monde::moi) return;
    Rue& rue = LaRue();
    if (g_bete && quatre::g_qui == 1 && i->second.modele == g_bete && (std::string(quoi) == "SET_ENTITY_HEALTH" || std::string(quoi) == "SET_PED_MAX_HEALTH")) ++g_vieBete;
    // VI:MP #709 : ecrire la vie d'un animal jamais blesse fige le vrai jeu. Une copie n'a pas d'ame ici : c'est son modele qui le dit.
    if (Bete(i->second.modele) && (std::string(quoi) == "SET_ENTITY_HEALTH" || std::string(quoi) == "SET_PED_MAX_HEALTH")) m.Faute(std::string(quoi) + " : la vie d'un animal est ecrite, le vrai jeu se fige");
    const auto ame = rue.ames.find(id);
    if (ame != rue.ames.end() && (ame->second.mission || (ame->second.animal && std::string(quoi) != "APPLY_DAMAGE_TO_PED"))) m.Faute(std::string(quoi) + " : une entite de mission ou un animal est touche");
    // 1.16.1, choix de « doubles » (rendus doubles.md, piste d) : l'autre heros peut etre cache, et remontre, quand un ami joue avec son visage. Rien d'autre.
    const bool sosie = std::find(std::begin(quatre::kModeles), std::end(quatre::kModeles), i->second.modele) != std::end(quatre::kModeles);
    if (id == 2 && !(sosie && !std::strcmp(quoi, "SET_ENTITY_VISIBLE"))) m.Faute(std::string(quoi) + " : l'autre personnage de l'histoire est touche");
    if (corps && Simplifie(m.De(id))) {  // les personnages des joueurs ne sont pas a ce morceau : seulement comptes, pour le dire
        if (std::find(std::begin(quatre::kModeles), std::end(quatre::kModeles), i->second.modele) != std::end(quatre::kModeles)) ++rue.joueursLoin;
        else m.Faute(std::string(quoi) + " : ordre a un personnage simplifie, le vrai jeu s'arrete");
    }
    // 1.16.1 : s'asseoir est le seul ordre permis plus loin, et seulement a celui qui vient de naitre, quand le jeu le dit entier (la regle du dessus reste).
    const bool auVolant = std::string(quoi) == "SET_PED_INTO_VEHICLE" && i->second.neeA && m.ms - i->second.neeA <= 1500;
    if (corps && !auVolant && i->second.aNous && ve::Long(ve::Moins(i->second.pos, m.Moi().pos)) > 90 && std::find(std::begin(quatre::kModeles), std::end(quatre::kModeles), i->second.modele) == std::end(quatre::kModeles))
        m.Faute(std::string(quoi) + " : ordre a une copie trop lointaine");  // le jeu simplifie vers 80 m ; dix de marge pour ce qui bouge entre deux lectures
    if (!i->second.aNous) ++rue.ecrits;
}

// Avec un temoin (HNH_JALON) : chaque geste de ce morceau qui cree, efface, rend, assoit ou couche quelqu'un est annonce juste avant, et a part.
std::uint32_t g_dernier = 0;
int g_annonces = 0;
void Annonce(Monde& m, const char* quoi) {
    const auto* f = hnh_online::LeJalon();
    if (!f || f->morceau != static_cast<std::uint32_t>(hnh_online::Morceau::kMonde)) return;
    const auto& g = f->notes[(f->suivant - 1) % 64];
    if (f->suivant == g_dernier || g.morceau != static_cast<std::uint16_t>(hnh_online::Morceau::kMonde) || g.t_ms != f->t_ms) m.Faute(std::string(quoi) + " : geste non annonce au temoin");
    g_dernier = f->suivant;
    ++g_annonces;
}

using Fait = quatre::Fait;
const std::unordered_map<std::uint64_t, const char*>& Ecritures(bool corps) {
    static const auto faire = [](std::initializer_list<const char*> l) {
        std::unordered_map<std::uint64_t, const char*> t;
        for (const char* n : l) t[shvi::sdk::EngineHash(n)] = n;
        return t;
    };
    static const auto ceux = faire({"SET_PED_INTO_VEHICLE", "SET_ENTITY_VISIBLE", "SET_ENTITY_HEALTH", "SET_ENTITY_AS_MISSION_ENTITY", "SET_PED_CAN_RAGDOLL", "TASK_GO_TO_COORD_ANY_MEANS", "TASK_STAND_STILL", "TASK_TURN_PED_TO_FACE_COORD",
                                    "TASK_WANDER_STANDARD", "TASK_HANDS_UP", "TASK_KNOCKED_OUT", "TASK_LEAVE_ANY_VEHICLE",
                                    "TASK_GO_TO_COORD_WHILE_AIMING_AT_COORD", "TASK_COMBAT_PED", "TASK_FLEE_PED", "SET_CURRENT_PED_WEAPON", "HNH_GIVE_ITEM", "SET_IK_TARGET", "APPLY_DAMAGE_TO_PED"});
    static const auto autres = faire({"SET_PED_MAX_HEALTH", "SET_BLOCKING_OF_NON_TEMPORARY_EVENTS", "SET_PED_KEEP_TASK", "SET_ENTITY_ALPHA", "SET_ENTITY_VELOCITY", "SET_ENTITY_ROTATION",
                                      "SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT", "SET_ENTITY_ONLY_DAMAGED_BY_PLAYER", "SET_PED_MOVE_RATE_OVERRIDE", "SET_PED_DESIRED_MOVE_BLEND_RATIO",
                                      "SET_VEHICLE_ENGINE_ON", "CLEAR_ENTITY_LAST_DAMAGE_ENTITY"});
    return corps ? ceux : autres;
}
void PlusDeFonctions(std::unordered_map<std::uint64_t, Fait>& t);  // hnh_online_foule_tests.hpp : les combats, les animaux, la police
// 1.16.1 : un joueur, ou sa copie, suit les regles du banc a quatre (les gestes) ; celles d'ici ne valent que pour les gens de la rue. Sans cela, un joueur
// renverse n'etait jamais dit par terre quand une rue l'entourait.
bool DuBanc(const char* nom, Monde& m, const std::uint64_t* a, std::uint64_t* r) {
    const Etre* e = E(m, a);
    const auto& t = quatre::Fonctions();
    const auto i = t.find(shvi::sdk::EngineHash(nom));
    if (!e || i == t.end() || (a[0] != Monde::moi && std::find(std::begin(quatre::kModeles), std::end(quatre::kModeles), e->modele) == std::end(quatre::kModeles))) return false;
    return i->second(m, a, r), true;
}
const std::unordered_map<std::uint64_t, Fait>& Fonctions() {
    static const std::unordered_map<std::uint64_t, Fait> f = [] {
        std::unordered_map<std::uint64_t, Fait> t;
        const auto n = [&t](const char* nom, Fait q) { t[shvi::sdk::EngineHash(nom)] = q; };
        const Fait rien = [](Monde&, const std::uint64_t*, std::uint64_t*) {};
        n("HAS_MODEL_LOADED", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            if (((g_jamais && a[0] == g_jamais) || g_jamaisAussi.count(a[0])) && quatre::g_qui == 1) return;
            quatre::Fonctions().at(shvi::sdk::EngineHash("HAS_MODEL_LOADED"))(m, a, r);
        });
        n("SET_PED_INTO_VEHICLE", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            ++g_assises;
            if (E(m, a) && !E(m, a + 2)) ++g_fantomes;
            quatre::Fonctions().at(shvi::sdk::EngineHash("SET_PED_INTO_VEHICLE"))(m, a, r);
        });
        n("PLAYER_PED_ID", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { quatre::Rend(r, g_sansMoi && quatre::g_qui == 1 ? Ref{} : m.De(Monde::moi)); });
        n("GET_PLAYERS_LAST_VEHICLE", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { quatre::Rend(r, quatre::g_qui == 1 && m.etres.count(g_derniere) ? m.De(g_derniere) : Ref{}); });
        n("IS_ENTITY_A_MISSION_ENTITY", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { if (const Ame* e = SonAme(a)) r[0] = e->mission || e->marque; });
        n("SET_ENTITY_AS_MISSION_ENTITY", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            Etre* e = E(m, a);
            if (!e) return;
            // 1.16.1 : quelqu'un que le menu a fait naitre, puis rendu au jeu, peut etre repris ; c'est la seule facon de l'effacer encore (rendus noyau.md, 0x1852BB0).
            if (!e->aNous && !e->createur) return m.Faute("un passant du jeu devient une entite de mission");
            e->aNous = true;
            LaRue().ames[a[0]].marque = true;
        });
        n("IS_PED_A_PLAYER", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { r[0] = a[0] == Monde::moi; });
        n("GET_IS_ANIMAL", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            if (const Ame* e = SonAme(a)) r[0] = e->animal;
            if (const Etre* e = E(m, a); e && Bete(e->modele)) r[0] = 1;
            if (const Etre* e = E(m, a); e && g_bete && quatre::g_qui == 1 && e->modele == g_bete) r[0] = 1;
        });
        n("IS_PED_FLEEING", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { if (const Ame* e = SonAme(a)) r[0] = e->fuit; });
        n("IS_PED_RAGDOLL", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (DuBanc("IS_PED_RAGDOLL", m, a, r)) return; if (const Ame* e = SonAme(a)) r[0] = e->solA != 0; });
        n("_IS_PED_INTIMIDATED", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { if (const Ame* e = SonAme(a)) r[0] = e->peur; });
        n("IS_PED_IN_COMBAT", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { if (const Ame* e = SonAme(a)) r[0] = e->attaque && a[2] == Monde::moi; });
        n("SET_ENTITY_ALPHA", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Etre* e = E(m, a)) e->alpha = static_cast<std::uint32_t>(a[2]), e->alphaA = 0; });
        for (const char* q : {"SET_PED_CAN_RAGDOLL", "SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT", "SET_ENTITY_ONLY_DAMAGED_BY_PLAYER", "IS_THIS_MODEL_A_BOAT", "IS_THIS_MODEL_A_TRAIN",
                              "IS_VEHICLE_SIREN_ON"}) n(q, rien);
        n("SET_PED_AS_NO_LONGER_NEEDED", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            const Ref r = A<Ref>(a);
            Etre* e = m.Lui(r);
            if (!e) return;
            if (!e->aNous) return m.Faute("un passant du jeu est rendu au jeu");
            e->aNous = false;  // le jeu le fait vivre comme les autres
            LaRue().ames[r.lo].marque = false;
            ++LaRue().rendus;
        });
        n("SET_VEHICLE_AS_NO_LONGER_NEEDED", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            Etre* e = m.Lui(A<Ref>(a));
            if (!e) return;
            if (e->aNous && m.ms - e->lanceA > 0x7FFFFFFFu) return;
            e->aNous = false;
            ++LaRue().rendus;
        });
        n("TASK_WANDER_STANDARD", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            quatre::APied(m, a, "promenade");
            if (Etre* e = E(m, a)) { e->va = true; e->allure = 1; e->cadence = 1; e->but = ve::Plus(e->pos, {-std::sin(e->cap) * 60, std::cos(e->cap) * 60, 0}); }
        });
        n("TASK_HANDS_UP", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (DuBanc("TASK_HANDS_UP", m, a, r)) return; quatre::APied(m, a, "mains en l'air"); if (Etre* e = E(m, a)) { e->va = false; LaRue().ames[a[0]].mains = true; } });
        n("TASK_KNOCKED_OUT", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            if (DuBanc("TASK_KNOCKED_OUT", m, a, r)) return;
            quatre::APied(m, a, "chute");
            if (Etre* e = E(m, a)) { e->va = false; LaRue().ames[a[0]].solA = m.ms + static_cast<std::uint32_t>(a[2]); }
        });
        // Un endroit, un rayon. Ce qui est a nous, a la mission ou au joueur ne doit pas y etre : le vrai jeu ne promet rien.
        n("CLEAR_AREA", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            const auto& vue = g_joueurs(quatre::g_qui);
            const V3 p = Vec(a);
            const float rayon = shvi_u2f(a[2]);
            const auto masque = static_cast<std::uint32_t>(a[3]);
            Rue& rue = LaRue();
            if (rayon > 3 || (masque != 0x010C0000u && masque != 0x00040000u)) m.Faute("CLEAR_AREA trop large");
            std::vector<std::uint64_t> partent;
            for (const auto& [id, e] : m.etres) {
                if (ve::Long(ve::Moins(e.pos, p)) > rayon + (e.voiture ? 0.0f : 0.5f)) continue;
                const auto ame = rue.ames.find(id);
                if (id == Monde::moi || id == 2 || (ame != rue.ames.end() && ame->second.mission)) { m.Faute("CLEAR_AREA sur le joueur ou la mission"); continue; }
                if (std::any_of(std::begin(vue.pantin), std::end(vue.pantin), [&](const Ref& r) { return r.lo == id; }) || std::any_of(std::begin(vue.vehicule), std::end(vue.vehicule), [&](const Ref& r) { return r.lo == id; })) {
                    m.Faute("CLEAR_AREA sur le personnage d'un joueur ou une voiture partagee");
                    continue;
                }
                if (e.aNous && e.rendue && m.rangement > 800) { partent.push_back(id); continue; }  // 1.16.1 : rendu au jeu, il est un passant comme un autre
                if (e.aNous) { m.Faute(e.voiture ? "CLEAR_AREA emporte une voiture partagee ou une copie" : "CLEAR_AREA emporte un joueur ou une copie"); continue; }
                if (e.voiture ? masque == 0x010C0000u : !e.dans || masque == 0x010C0000u) partent.push_back(id);
            }
            for (const std::uint64_t id : partent) {
                if (m.Moi().dans == id) { m.Faute("CLEAR_AREA emporte la voiture du joueur"); continue; }
                if (m.etres.count(id)) m.Effacer(id);
            }
            rue.coupes += !partent.empty();
        });
        for (const char* q : {"SET_PED_DENSITY_MULTIPLIER_THIS_FRAME", "SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME", "_SET_AMBIENT_PED_DENSITY_MULTIPLIER_THIS_FRAME"})
            n(q, [](Monde& m, const std::uint64_t* a, std::uint64_t*) { Rue& r = LaRue(); r.densiteA = m.ms; r.dits = true; r.pietons = shvi_u2f(a[0]); ++r.densites; });
        for (const char* q : {"SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", "SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", "SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME"})
            n(q, [](Monde& m, const std::uint64_t* a, std::uint64_t*) { Rue& r = LaRue(); r.densiteA = m.ms; r.dits = true; r.voitures = shvi_u2f(a[0]); ++r.densites; });
        n("VI_GET_SECONDARY_PLAYER_PED", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { quatre::Rend(r, m.etres.count(2) ? m.De(2) : Ref{}); });
        n("IS_ENTITY_ON_SCREEN", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (const Etre* e = E(m, a)) r[0] = Vu(m, e->pos); });
        n("IS_SPHERE_VISIBLE", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { r[0] = Vu(m, Vec(a)); });
        n("IS_PED_ARMED", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (const Etre* e = E(m, a)) r[0] = e->arme != quatre::kPoing; });
        PlusDeFonctions(t);
        return t;
    }();
    return f;
}

// ================================================================== la moitie « monde » de la bibliotheque : quatre-vingts millisecondes de trajet
struct Vue { HnhMonde e{}; std::uint32_t quand = 0; int absences = 0; };
struct Reseau {
    Soiree* s = nullptr;
    std::array<std::map<std::uint16_t, Vue>, kPcs> foules;
    std::array<std::uint32_t, kPcs> maitre{0, 1, 2, 3}, envois{};
    std::uint32_t choisiA = 0;
    std::uint32_t caches = 0;     // ces places n'existent plus pour les autres : leur jeu s'est arrete
    bool hoteMuet = false;        // l'hote est encore la, mais il ne dit plus rien
    int decrits = 0;
    struct Porteur { std::uint64_t id = 0; std::uint32_t quand = 0; };
    std::map<std::uint16_t, Porteur> porteurs[kPcs];  // un numero ne passe pas a quelqu'un d'autre avant une minute
    std::vector<HnhEvenement> coups;
    std::size_t parJoueur = 48;   // PAR_JOUEUR du noyau
    std::vector<HnhEvenement> blessures, recherches;  // 1.16.1 : HB et HNH_EV_RECHERCHE
    std::array<std::set<std::uint16_t>, kPcs> connus;                // ce que chacun a recu a sa derniere lecture
    std::array<std::uint32_t, kPcs> rangs{0, 1, 2, 3};               // 1.17 : dans quel ordre les places menent ; l'hote d'abord
    std::uint32_t chef = 0, relies = 0, tuA = 0;                     // l'hote de ces rangs ; qui etait la au dernier choix ; depuis quand l'hote se tait
};
Reseau* g_r = nullptr;
Soiree* g_s = nullptr;  // les quatre PC de la rue en cours
const hnh_online::Contexte& g_joueurs(int k) { return g_s->Vue(k); }

// 1.17 : l'hote est un role, et sa place peut etre une autre que la 0. Un faux reseau sans les lignes de « releve » ne le sait pas : c'est toujours la place 0.
template <class C> constexpr bool SaitChanger(const C&) { return requires(const C& c) { c.p.chef; }; }
template <class C> int LHoteDe(const C& c) { if constexpr (requires { c.p.chef; }) return c.p.chef; else return 0; }

void Maitres() {
    Reseau& r = *g_r;
    Soiree& s = *r.s;
    if (s.cable.ms - r.choisiA < 200) return;
    r.choisiA = s.cable.ms;
    const bool suite = SaitChanger(s.cable);
    const auto chef = static_cast<std::uint32_t>(LHoteDe(s.cable));
    const auto* const postes = s.cable.p.data();
    // L'hote s'est tu net : sa derniere liste vaut trois secondes et demie (MAITRES_VALIDES_MS), puis chacun retrouve sa rue.
    if (suite && !postes[chef].ouvert) {
        if (!r.tuA) r.tuA = s.cable.ms;
        if (s.cable.ms - r.tuA < 3500) return;
    } else r.tuA = 0;
    std::uint32_t la = 0;
    for (std::uint32_t k = 0; k < HNH_JOUEURS; ++k) {  // pendant que la partie change de mains, qui se relie au nouvel hote y est toujours
        const bool relie = (postes[chef].presents >> k & 1u) || (suite && postes[chef].ouvert && postes[k].ouvert && postes[k].phase == HNH_REJOINT);
        if (!(r.caches >> k & 1u) && relie && s.P(static_cast<int>(k)).partie.Dedans()) la |= 1u << k;
    }
    if (suite) {  // « serveur » (noyau\src\monde.rs, « rangs ») : l'hote mene, puis ceux que quelqu'un suivait deja, puis les autres ; qui arrive passe derriere
        if (std::exchange(r.chef, chef) != chef) {
            const auto rang = [&r, chef](std::uint32_t m) {
                bool suivi = false;
                for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) suivi = suivi || (p != m && r.maitre[p] == m);
                return (m == chef ? 0u : suivi ? 10u : 20u) + m;
            };
            std::sort(r.rangs.begin(), r.rangs.end(), [&](std::uint32_t a, std::uint32_t b) { return rang(a) < rang(b); });
        }
        for (std::uint32_t k = 0; k < HNH_JOUEURS; ++k)
            if (k != chef && ((la & ~r.relies) >> k & 1u)) std::stable_partition(r.rangs.begin(), r.rangs.end(), [k](std::uint32_t p) { return p != k; });
        r.relies = la;
    }
    const auto avant = r.maitre;
    for (std::size_t rang = 0; rang < r.rangs.size(); ++rang) {
        const std::uint32_t p = r.rangs[rang];
        r.maitre[p] = p;
        if (!(la >> p & 1u)) continue;
        for (std::size_t i = 0; i < rang; ++i)
            if (const std::uint32_t m = r.rangs[i]; (la >> m & 1u) && r.maitre[m] == m && ve::Long(ve::Moins(s.Joueur(static_cast<int>(p)).pos, s.Joueur(static_cast<int>(m)).pos)) < (avant[p] == m ? 220.0f : 150.0f)) { r.maitre[p] = m; break; }
    }
}
std::int32_t EnvoyerMonde(const HnhMonde* liste, std::uint32_t n) {
    Reseau& r = *g_r;
    const int k = quatre::g_qui;
    ++r.envois[static_cast<std::size_t>(k)];
    if (n > HNH_MONDE_MAX) return g_m->Faute("trop d'entites decrites"), -2;
    std::set<std::uint16_t> voitures, tous;
    std::vector<Vue> neuves;
    for (std::uint32_t i = 0; i < n; ++i) {
        const HnhMonde& e = liste[i];
        const bool bon = e.numero && (e.genre == HNH_G_PIETON || e.genre == HNH_G_VEHICULE || e.genre == HNH_G_ANIMAL) && e.modele && e.sante <= 1000 && std::isfinite(e.pos[0] + e.pos[1] + e.pos[2] + e.vitesse[0] + e.vitesse[1] + e.cap) &&
                         (e.cible < HNH_JOUEURS || e.cible == 0xFFFF) && tous.insert(e.numero).second;
        if (!bon) return g_m->Faute("une entite hors bornes est decrite"), -2;
        if (e.genre == HNH_G_VEHICULE) voitures.insert(e.numero);
        if (e.dans && (!voitures.count(e.dans) || e.siege < -1 || e.siege > 15)) g_m->Faute("un occupant est decrit avant sa voiture");
        const auto& siennes = mo::M().suivies;  // celles de ce PC, en ce moment
        const auto lui = std::find_if(siennes.begin(), siennes.end(), [&e](const auto& s) { return s.second.e.numero == e.numero; });
        Reseau::Porteur& avant = r.porteurs[k][e.numero];
        if (lui == siennes.end()) g_m->Faute("un numero que personne ne porte");
        else if (avant.id && avant.id != lui->first.first && r.s->cable.ms - avant.quand < 60000) g_m->Faute("un numero resert trop tot");
        else avant = {lui->first.first, r.s->cable.ms};
        neuves.push_back({e, e.temps_ms - r.s->cable.decalage[static_cast<std::size_t>(k)], 0});
    }
    r.decrits = static_cast<int>(n);
    r.s->cable.Dans(80, [k, neuves] {
        if (!g_r) return;
        auto& f = g_r->foules[static_cast<std::size_t>(k)];
        for (auto& [num, v] : f) ++v.absences;
        for (const Vue& v : neuves) f[v.e.numero] = v;
        std::erase_if(f, [](const auto& v) { return v.second.absences >= 2; });
    });
    return 0;
}
std::int32_t LireMonde(HnhMonde* liste, std::uint32_t au_plus) {
    Reseau& r = *g_r;
    const int k = quatre::g_qui;
    const std::uint32_t m = r.maitre[static_cast<std::size_t>(k)];
    if (static_cast<int>(m) == k || (r.caches >> m & 1u)) return 0;
    const std::uint32_t voulu = r.s->cable.ms - 100;
    const V3 moi = r.s->Joueur(k).pos;
    std::vector<std::pair<float, HnhMonde>> tete;
    std::map<std::uint16_t, HnhMonde> autos;
    const auto& f = r.foules[m];
    const auto lisse = [&](const Vue& v) {
        HnhMonde e = v.e;
        const float t = static_cast<float>(std::clamp(static_cast<std::int32_t>(voulu - v.quand), -150, 250)) / 1000.0f;
        for (int i = 0; i < 3; ++i) e.pos[i] += e.vitesse[i] * t;
        e.temps_ms = voulu + r.s->cable.decalage[static_cast<std::size_t>(k)];
        e.maitre = static_cast<std::uint8_t>(m);
        return e;
    };
    auto& connus = r.connus[static_cast<std::size_t>(k)];  // comme le vrai service (services\\noyau\\src\\monde.rs, choisir) : qui est deja montre y reste un peu plus facilement
    for (const auto& [num, v] : f) if (!v.e.dans && r.s->cable.ms - v.quand < 2500) { const HnhMonde e = lisse(v); tete.emplace_back(ve::Long(ve::Moins(ve::De(e.pos), moi)) * (connus.count(num) ? 0.85f : 1.0f), e); }
    std::sort(tete.begin(), tete.end(), [](const auto& a, const auto& b) { return a.first < b.first; });
    std::vector<HnhMonde> voitures, gens;
    for (const auto& [d, e] : tete) {
        std::vector<HnhMonde> dedans;
        if (e.genre == HNH_G_VEHICULE)
            for (const auto& [num, v] : f) if (v.e.dans == e.numero) {
                HnhMonde o = v.e;
                std::memcpy(o.pos, e.pos, sizeof(o.pos)); std::memcpy(o.vitesse, e.vitesse, sizeof(o.vitesse));
                o.cap = e.cap; o.temps_ms = e.temps_ms; o.maitre = e.maitre;
                dedans.push_back(o);
            }
        if (voitures.size() + gens.size() + 1 + dedans.size() > std::min<std::size_t>(r.parJoueur, au_plus)) continue;
        (e.genre == HNH_G_VEHICULE ? voitures : gens).push_back(e);
        gens.insert(gens.end(), dedans.begin(), dedans.end());
    }
    voitures.insert(voitures.end(), gens.begin(), gens.end());
    connus.clear();
    for (const HnhMonde& e : voitures) connus.insert(e.numero);
    std::copy(voitures.begin(), voitures.end(), liste);
    return static_cast<std::int32_t>(voitures.size());
}
void* Fonction(const char* nom) {
    const std::string n = nom;
    if (n == "hnh_online_maitres") return reinterpret_cast<void*>(+[]() -> std::uint32_t {
        Maitres();
        std::uint32_t mot = 0;
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) mot |= g_r->maitre[p] << (4 * p);
        return mot;
    });
    if (n == "hnh_online_envoyer_monde") return reinterpret_cast<void*>(+[](const HnhMonde* l, std::uint32_t c) -> std::int32_t { return EnvoyerMonde(l, c); });
    if (n == "hnh_online_lire_monde") return reinterpret_cast<void*>(+[](HnhMonde* l, std::uint32_t c) -> std::int32_t { return LireMonde(l, c); });
    if (n == "hnh_online_presents") return reinterpret_cast<void*>(+[]() -> std::uint32_t { return quatre::g_c->p[quatre::g_qui].presents & ~(g_r->caches & ~(1u << quatre::g_qui)); });
    if (n == "hnh_online_lire_etat") return reinterpret_cast<void*>(+[](std::uint32_t p, HnhEtat* e) -> std::int32_t {
        if ((p == 0 && g_r->hoteMuet) || (g_r->caches >> p & 1u)) return 0;
        return quatre::g_c->LireEtat(quatre::g_qui, p, e);
    });
    if (n == "hnh_online_envoyer_evenement") return reinterpret_cast<void*>(+[](const HnhEvenement* e) -> std::int32_t {
        if (e->sorte == HNH_EV_MESSAGE && e->numero >> 16 == 0x4857u) {
            const std::uint32_t genre = e->numero & 0xFFFFu, cible = static_cast<std::uint32_t>(e->a);
            if (genre < 1 || genre > 3 || cible < 1 || cible > 0xFFFF || g_r->maitre[static_cast<std::size_t>(quatre::g_qui)] != e->vers) return -4;
            g_r->coups.push_back(*e);
        }
        if (e->sorte == HNH_EV_MESSAGE && e->numero >> 16 == 0x4842u) {  // comme le noyau 1.16.1 : seulement un maitre, a qui depend de lui
            if (e->vers >= HNH_JOUEURS || g_r->maitre[e->vers] != static_cast<std::uint32_t>(quatre::g_qui) || !(e->force > 0)) return -4;
            g_r->blessures.push_back(*e);
        }
        if (e->sorte == HNH_EV_RECHERCHE) {
            if (e->numero > 5 || e->vers >= HNH_JOUEURS || (e->a ? g_r->maitre[e->vers] != static_cast<std::uint32_t>(quatre::g_qui) : g_r->maitre[static_cast<std::size_t>(quatre::g_qui)] != e->vers)) return -4;
            g_r->recherches.push_back(*e);
        }
        return quatre::g_c->EnvoyerEvenement(quatre::g_qui, *e);
    });
    const auto it = quatre::Bibliotheque().find(n);
    return it == quatre::Bibliotheque().end() ? nullptr : it->second;
}

// ================================================================== une rue vivante
std::uint64_t Passant(int k) { return k % 5 == 4 ? quatre::kPassant : quatre::kModeles[k % 5] ^ 0xFFFFu; }
struct Quartier {
    Soiree& s;
    float portee = 1e9f;  // plus loin que cela du joueur, le jeu retire ses passants et ses voitures
    std::function<void(int)> essaimer;  // 1.17 : le jeu dur entretient sa foule a sa facon
    int serie = 0;        // chaque PC peut avoir une autre rue (tests\\Reel1160.cpp) ; 0 : celle des essais
    explicit Quartier(Soiree& soiree) : s(soiree) {
        g_rues.clear();
        g_simple = 1e9f;
        g_s = &s;
        ta::Essai() = {};
        ta::Essai().simplifie = Simplifie;
        ta::Essai().referencesLibres = 1 << 20;
        ta::Essai().voituresEnCours = 0;
        for (int k = 0; k < kPcs; ++k) g_rues[&s.P(k).monde];
    }
    ~Quartier() { g_s = nullptr; g_rues.clear(); ta::Essai() = {}; g_simple = 1e9f; }
    Quartier(const Quartier&) = delete;
    Rue& R(int k) { return g_rues[&s.P(k).monde]; }

    Ame& Gens(int k, std::uint64_t id, std::uint64_t modele, const V3& a, const V3& b, float allure) {
        s.P(k).monde.Naitre(id, false, modele, a);
        Ame& e = R(k).ames[id];
        e.a = a; e.b = b; e.allure = allure; e.vit = true;
        return e;
    }
    Ame& Auto(int k, std::uint64_t id, std::uint64_t modele, const V3& ou, float cap, float roule, float vire, std::uint64_t chauffeur = 0) {
        s.P(k).monde.Naitre(id, true, modele, ou, cap);
        Ame& e = R(k).ames[id];
        e.roule = roule; e.vire = vire; e.vit = true;
        if (chauffeur) { Gens(k, chauffeur, Passant(static_cast<int>(chauffeur)), ou, ou, 0); s.P(k).monde.Monter(chauffeur, id, ve::kVolant); }
        return e;
    }
    // Trente passants, douze voitures, deux entites de mission, un chien, et l'autre personnage de l'histoire.
    void Ville(int k, const V3& c, int gens = 30, int autos = 12) {
        const float tour = static_cast<float>(serie) * 0.9f;
        for (int i = 0; i < gens; ++i) {
            const float a = static_cast<float>(i) * 2.39996f + tour, d = 12 + 2.1f * static_cast<float>(i);
            const V3 p{c.x + std::cos(a) * d, c.y + std::sin(a) * d, c.z}, q{p.x - std::sin(a) * 18, p.y + std::cos(a) * 18, c.z};
            Gens(k, 200 + static_cast<unsigned>(i), Passant(i + serie), p, q, i % 6 == 5 ? 0.0f : i % 6 == 4 ? 2.0f : 1.0f);
        }
        for (int i = 0; i < autos; ++i) {
            const float a = static_cast<float>(i) * 1.1f + tour, d = 26 + 5.0f * static_cast<float>(i);
            const V3 p{c.x + std::cos(a) * d, c.y + std::sin(a) * d, c.z};
            const std::uint64_t modele = 0xC0DE0000ull + static_cast<unsigned>((i + serie) % 9);
            if (i % 2) Auto(k, 300 + static_cast<unsigned>(i), modele, p, a, 7 + static_cast<float>(i) * 0.4f, 0.16f, 320 + static_cast<unsigned>(i));
            else Auto(k, 300 + static_cast<unsigned>(i), modele, p, a, 0, 0);
        }
        if (autos > 5) { Gens(k, 340, Passant(3), {}, {}, 0); s.P(k).monde.Monter(340, 305, 0); }
        Gens(k, 240, Passant(1), {c.x + 6, c.y + 14, c.z}, {c.x + 6, c.y + 14, c.z}, 0).mission = true;
        Auto(k, 341, quatre::kVerte, {c.x - 14, c.y + 9, c.z}, 0.4f, 0, 0).mission = true;
        Gens(k, 241, quatre::kChien, {c.x - 8, c.y - 9, c.z}, {c.x - 20, c.y - 9, c.z}, 1).animal = true;
        s.P(k).monde.Naitre(2, false, quatre::kModeles[3], {c.x - 4, c.y + 5, c.z});
    }
    // Le jeu entretient sa foule : il en fait naitre hors de vue tant que personne ne met ses multiplicateurs a zero.
    void Essaimer(int k) {
        if (essaimer) return essaimer(k);
        Monde& m = s.P(k).monde;
        Rue& r = R(k);
        if (!r.cible || m.ms - r.essaimA < 400) return;
        r.essaimA = m.ms;
        const bool coupe = r.dits && m.ms - r.densiteA < 200;
        const V3 moi = m.Moi().pos;
        if (portee < 1e8f) {
            std::vector<std::uint64_t> partent;
            for (const auto& [id, e] : m.etres)
                if (const auto ame = r.ames.find(id); ame != r.ames.end() && !e.aNous && !e.dans && !ame->second.mission && m.Moi().dans != id && ve::Long(ve::Moins(e.pos, moi)) > portee) partent.push_back(id);
            for (const std::uint64_t id : partent) {
                std::vector<std::uint64_t> avec;
                for (const auto& [qui, e] : m.etres) if (e.dans == id) avec.push_back(qui);
                if (std::any_of(avec.begin(), avec.end(), [&](std::uint64_t q) { return m.etres[q].aNous; })) continue;
                for (const std::uint64_t q : avec) m.Effacer(q);
                m.Effacer(id);
            }
        }
        int gens = 0, autos = 0;
        for (const auto& [id, e] : m.etres) if (id != Monde::moi && ve::Long(ve::Moins(e.pos, moi)) < 90 && !(r.ames.count(id) && r.ames[id].mission)) (e.voiture ? autos : gens) += !e.dans;
        const float a = static_cast<float>(s.cable.De(628)) / 100.0f, d = 35 + static_cast<float>(s.cable.De(40));
        const V3 p{moi.x + std::cos(a) * d, moi.y + std::sin(a) * d, moi.z};
        if (Vu(m, p)) return;
        if (gens < r.cible && (!coupe || r.pietons > 0.5f)) Gens(k, r.suivant++, Passant(static_cast<int>(r.suivant)), p, {p.x + 25, p.y, p.z}, 1);
        else if (autos < r.cibleV && (!coupe || r.voitures > 0.5f)) Auto(k, r.suivant++, 0xC0DE0000ull + r.suivant % 9, p, a, 0, 0);
    }
    static bool Devant(const Monde& m, const Etre& v) {  // quelqu'un a pied, dans les neuf metres de son capot
        return std::any_of(m.etres.begin(), m.etres.end(), [&](const auto& x) {
            const V3 d = ve::Moins(x.second.pos, v.pos);
            const float devant = -std::sin(v.cap) * d.x + std::cos(v.cap) * d.y;
            return !x.second.voiture && !x.second.dans && !x.second.mort && devant > 0 && devant < 9 && std::fabs(std::cos(v.cap) * d.x + std::sin(v.cap) * d.y) < 1.8f;
        });
    }
    void Animer(int k) {
        Monde& m = s.P(k).monde;
        if (m.arret) return;  // 1.16.1 : Echap arrete la rue aussi
        Rue& r = R(k);
        for (auto i = r.ames.begin(); i != r.ames.end();) i = m.etres.count(i->first) ? std::next(i) : r.ames.erase(i);
        for (auto& [id, ame] : r.ames) {
            Etre& e = m.etres[id];
            if (ame.solA && static_cast<std::int32_t>(m.ms - ame.solA) >= 0) ame.solA = 0;
            if (e.aNous || !ame.vit || e.mort) continue;
            if (e.voiture) {
                const bool conduite = m.DuJeu(m.Assis(id, ve::kVolant)) && m.Assis(id, ve::kVolant) != Monde::moi && !m.etres[m.Assis(id, ve::kVolant)].sortA;
                if (m.renverser && conduite && ame.roule > 0 && Devant(m, e)) { e.vit = {}, e.lacet = 0; continue; }  // 1.16.1 : une voiture du jeu s'arrete devant les gens
                if (ame.roule > 0 && conduite) { e.lacet = ame.vire; e.vit = {-std::sin(e.cap) * ame.roule, std::cos(e.cap) * ame.roule, 0}; }
            } else if (!e.dans && !e.va && ame.allure > 0 && !ame.solA && !ame.peur) {
                const V3 but = ve::Long(ve::Moins(e.pos, ame.a)) < 2 ? ame.b : ame.a;
                if (!ame.pauseA) ame.pauseA = m.ms + 1200;
                if (static_cast<std::int32_t>(m.ms - ame.pauseA) < 0) continue;
                ame.pauseA = 0;
                e.va = true; e.but = but; e.allure = ame.fuit ? 3.0f : ame.allure; e.cadence = 1;
            }
        }
        Essaimer(k);
    }
};
struct Sienne { std::unique_ptr<Soiree> soiree = std::make_unique<Soiree>(); };
struct Nuit : Sienne, Quartier {
    Reseau reseau;
    float pireP = 0, pireC = 0, pireV = 0; // de combien une copie s'ecarte du vrai, a cet instant : il marche, il court, en voiture
    std::string quiP, quiC, quiV;
    int montres = 0, minGens = 1000, maxGens = 0;
    bool compter = false;

    explicit Nuit(bool partage = true) : Quartier(*soiree) {
        reseau.s = &s;
        g_r = &reseau;
        for (int k = 0; k < kPcs; ++k) {
            if (partage) s.P(k).partie.Brancher({[] { return true; }, [] { return true; }, Fonction});
            s.P(k).foule.niveau = 2;
        }
    }
    ~Nuit() { g_r = nullptr; }
    using Quartier::Gens;
    // Chaque copie, contre le vrai de son maitre a cet instant.
    void Comparer(int k) {
        const auto& foule = s.P(k).foule;
        Monde& ici = s.P(k).monde;
        montres = 0;
        for (const auto& [cle, copie] : foule.copies) {
            if (copie.etape != mo::Etape::kLa || !copie.decrite || !copie.neeA.Depuis(ici.ms, 4000)) continue;
            const int m = static_cast<int>(cle >> 16);
            const auto& siennes = s.P(m).foule.suivies;
            const auto vrai = std::find_if(siennes.begin(), siennes.end(), [n = cle & 0xFFFFu](const auto& v) { return v.second.e.numero == n; });
            const Etre* la = vrai == siennes.end() ? nullptr : s.P(m).monde.Lui(vrai->second.r);
            const Etre* e = ici.Lui(copie.r);
            if (!la || !e || la->mort || e->mort || la->sortA || e->sortA || (e->dans == 0) != (la->dans == 0)) continue;
            if (la->dans && !copie.assisA.Depuis(ici.ms, 1500)) continue;
            ++montres;
            if (e->modele != la->modele || e->siege != la->siege) ici.Faute("une copie n'est pas celle de son numero");
            const float d = ve::Long(ve::Moins(e->pos, la->pos));
            const auto ame = R(m).ames.find(vrai->second.r.lo);
            const bool auto_ = e->voiture || e->dans, court = !auto_ && ame != R(m).ames.end() && ame->second.allure > 1.5f;
            float& pire = auto_ ? pireV : court ? pireC : pireP;
            if (d > pire) {
                pire = d;
                char b[160];
                std::snprintf(b, sizeof(b), "chez %d, n %u (%llu), allure %.1f, a %.0f m, nee il y a %u ms", k + 1, cle & 0xFFFFu, static_cast<unsigned long long>(vrai->second.r.lo), ve::Long(la->vit),
                              ve::Long(ve::Moins(e->pos, ici.Moi().pos)), ici.ms - copie.neeA.a);
                (auto_ ? quiV : court ? quiC : quiP) = b;
            }
        }
    }
    int Gens(int k, float rayon) const {  // tous ceux qu'on voit a pied autour de lui, d'ou qu'ils viennent
        const Monde& m = soiree->P(k).monde;
        int n = 0;
        for (const auto& [id, e] : m.etres) n += id != Monde::moi && !e.voiture && !e.dans && ve::Long(ve::Moins(e.pos, m.etres.at(Monde::moi).pos)) < rayon;
        return n;
    }
    int Autos(int k, float rayon) const {  // les voitures, vides ou non
        const Monde& m = soiree->P(k).monde;
        int n = 0;
        for (const auto& [id, e] : m.etres) n += e.voiture && ve::Long(ve::Moins(e.pos, m.etres.at(Monde::moi).pos)) < rayon;
        return n;
    }
    int Ambiants(int k, bool voitures, float rayon) {
        Monde& m = s.P(k).monde;
        int n = 0;
        for (const auto& [id, e] : m.etres) {
            const auto ame = R(k).ames.find(id);
            n += id != Monde::moi && id != 2 && !e.aNous && e.voiture == voitures && !e.dans && !(ame != R(k).ames.end() && (ame->second.mission || ame->second.animal)) &&
                 ve::Long(ve::Moins(e.pos, m.Moi().pos)) < rayon;
        }
        return n;
    }
    void Passe(std::uint32_t duree, std::initializer_list<int> qui = {}) {
        for (std::uint32_t t = 0; t < duree; ++t) {
            s.Passe(1);
            if (s.cable.ms % 20 == 0) for (int k = 0; k < kPcs; ++k) if (!s.dort[static_cast<std::size_t>(k)]) Animer(k);
            if (s.cable.ms % 100) continue;
            for (const int k : qui) Comparer(k);
            if (compter) { const int n = Gens(1, 60); minGens = std::min(minGens, n); maxGens = std::max(maxGens, n); }
        }
    }
    bool Fautes(const char* ou) { return s.Fautes(ou); }
    int Copies(int k, bool voitures) {
        int n = 0;
        for (const auto& [cle, c] : s.P(k).foule.copies) n += c.etape == mo::Etape::kLa && c.voiture == voitures;
        return n;
    }
    // Une copie qui convient chez lui, et le vrai chez son maitre.
    template <class F> std::pair<std::uint64_t, std::uint64_t> Montre(int k, F&& bon) {
        for (const auto& [cle, c] : s.P(k).foule.copies) {
            if (c.etape != mo::Etape::kLa || !c.decrite || !c.neeA.Depuis(s.P(k).monde.ms, 3000)) continue;
            for (const auto& [r, v] : s.P(static_cast<int>(cle >> 16)).foule.suivies) if (v.e.numero == (cle & 0xFFFFu) && bon(c, v)) return {c.r.lo, v.r.lo};
        }
        return {};
    }
    // Celui qui rejoint arrive dans une rue deja partagee.
    void Commencer(std::initializer_list<int> invites, std::uint32_t apres) {
        for (int k = 0; k < kPcs; ++k) s.P(k).pas = 16;
        CHECK(s.Heberger());
        Passe(500);
        for (const int k : invites) { CHECK(s.Rejoindre(k)); Passe(300); }
        Passe(apres);
    }
    // Personne n'a touche a sa rue, et rien n'y est ne.
    bool Intacte(int k) {
        const Rue& r = R(k);
        return !r.coupes && !r.densites && !r.ecrits && s.P(k).foule.copies.empty() && !s.P(k).foule.naissance.epingle;
    }
    // Plus rien de la foule partagee chez lui, ni en route.
    bool Vide(int k, const char* ou) {
        Monde& m = s.P(k).monde;
        const auto& f = s.P(k).foule;
        const bool bon = f.copies.empty() && !f.naissance.epingle && f.retenues.empty() && f.laissees.empty() && !m.ANous(false) && !m.ANous(true) && !m.epingles && !m.modeles &&
                         std::all_of(m.taches.begin(), m.taches.end(), [](const auto& t) { return t.finie; });
        if (!bon) std::printf("  la foule, %s : chez le joueur %d, il reste %zu copies, %d gens et %d voitures a nous, %d epingles, %d modeles\n", ou, k + 1, f.copies.size(), m.ANous(false), m.ANous(true), m.epingles, m.modeles);
        return bon;
    }
};

// Deux jeux. Celui qui rejoint a sa propre rue ; il finit par voir celle de l'hote, au meme endroit et au meme moment.
void DeuxJeux() {
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30});
    n.Ville(1, {108, 80, 30}, 18, 6);
    n.R(1).cible = 14, n.R(1).cibleV = 4;
    s.P(1).pas = 16;       // soixante images par seconde : toute la foule permise
    s.P(1).tourne = 0.7f;  // il regarde autour de lui
    s.P(0).tourne = 0.3f;
    CHECK(s.Heberger());
    n.Passe(500);
    CHECK(s.Rejoindre(1));
    // 1.16.1 : la foule commune arrive tout de suite (demande du joueur ; il y avait la vingt secondes ou rien ne changeait), mais pas avant que l'ami
    // ne soit bien arrive.
    n.Passe(1000);
    CHECK(n.R(1).coupes == 0 && n.R(1).densites == 0 && s.P(1).foule.copies.empty() && s.P(1).monde.ANous(false) <= 1 && n.R(0).ecrits == 0);
    n.Passe(62500);
    n.Passe(30000, {1});
    const int gens = n.Copies(1, false), autos = n.Copies(1, true);
    std::printf("  la foule a deux : %d decrits, %d passants et %d voitures montres, ecart au pire %.2f m en marchant (%s), %.2f m en courant (%s), %.2f m en voiture (%s) ; des siens, encore la : %d et %d\n", n.reseau.decrits, gens, autos, n.pireP, n.quiP.c_str(),
                n.pireC, n.quiC.c_str(), n.pireV, n.quiV.c_str(), n.Ambiants(1, false, 60), n.Ambiants(1, true, 60));
    CHECK(gens >= 20 && gens <= mo::kPietons && autos >= 10 && autos <= mo::kRoulent + mo::kGarees);
    CHECK(n.pireP < 1.0f && n.pireC < 2.0f && n.pireV < 1.0f);  // qui court et s'arrete net : ses nouvelles ont trois dixiemes de seconde
    CHECK(n.Ambiants(1, false, 60) <= 2 && n.Ambiants(1, true, 60) <= 2);  // la sienne est partie
    CHECK(n.R(1).pietons == 0 && n.R(1).voitures == 0 && s.P(1).monde.ms - n.R(1).densiteA < 100);
    for (int k : {0, 1}) CHECK(s.P(k).monde.etres.count(240) && s.P(k).monde.etres.count(341) && s.P(k).monde.etres.count(241) && s.P(k).monde.etres.count(2));
    CHECK(n.R(0).ecrits == 0 && n.R(0).coupes == 0 && n.R(0).densites == 0);  // le maitre ne touche a rien de sa rue
    CHECK(n.Fautes("la foule a deux"));

    // Un coup sur une copie : le vrai le recoit une fois, et la copie montre ce que le maitre dit.
    Monde &hote = s.P(0).monde, &moi = s.P(1).monde;
    const auto [copie, vrai] = n.Montre(1, [](const auto& c, const auto& v) { return !c.voiture && !c.e.dans && v.e.sante == 1000; });
    CHECK(copie && vrai);
    if (copie && vrai) {
        const auto blesser = [&](int combien) { Etre& e = moi.etres[copie]; e.sante -= combien; e.par = Monde::moi; };
        if (ve::Long(ve::Moins(moi.etres[copie].pos, moi.Moi().pos)) > 10) {  // un coup de poing de si loin : l'hote n'y croit pas
            blesser(60);
            n.Passe(1500);
            CHECK(hote.etres[vrai].sante == 200 && n.reseau.coups.size() == 1);
            n.reseau.coups.clear();
        }
        moi.Moi().arme = quatre::kPistolet;
        blesser(60);
        n.Passe(1500);
        CHECK(hote.etres[vrai].sante == 140 && n.reseau.coups.size() == 1);
        n.Passe(3000);
        CHECK(hote.etres[vrai].sante == 140 && n.reseau.coups.size() == 1 && !moi.etres[copie].mort);
        for (int k = 0; k < 8; ++k) { blesser(10); n.Passe(60); }  // une rafale : regroupee
        n.Passe(1000);
        CHECK(hote.etres[vrai].sante == 60 && n.reseau.coups.size() <= 5);
        moi.etres[copie].sante = 0, moi.etres[copie].mort = true, moi.etres[copie].par = Monde::moi;
        n.Passe(1500);
        CHECK(hote.etres[vrai].mort && moi.etres.count(copie) && moi.etres[copie].mort);
        const std::size_t dits = n.reseau.coups.size();
        n.Passe(3000);
        CHECK(n.reseau.coups.size() == dits);
    }
    // Il tombe, il a peur, il meurt chez le maitre : chez l'autre aussi.
    const auto [copie2, vrai2] = n.Montre(1, [](const auto& c, const auto& v) { return !c.voiture && !c.e.dans && v.e.sante == 1000 && !(c.e.drapeaux & HNH_W_MORT); });
    CHECK(copie2 && vrai2 && copie2 != copie);
    if (copie2 && vrai2) {
        hote.etres[vrai2].va = false;
        n.R(0).ames[vrai2].solA = hote.ms + 1500;
        n.Passe(1000);
        CHECK(n.R(1).ames[copie2].solA != 0);
        n.Passe(3500);
        n.R(0).ames[vrai2].peur = true;
        hote.etres[vrai2].va = false;
        n.Passe(3000);
        CHECK(n.R(1).ames[copie2].mains);
        hote.etres[vrai2].sante = 0, hote.etres[vrai2].mort = true;
        n.Passe(1500);
        CHECK(moi.etres[copie2].mort);
    }
    CHECK(n.Fautes("les coups"));

    // La partie finit : rien ne reste, et la rue de chacun lui revient.
    s.Quitter(1);
    n.Passe(6000);
    CHECK(n.Vide(1, "a la fin") && !s.P(1).partie.AFinir());
    const int densites = n.R(1).densites, coupes = n.R(1).coupes, appels = moi.appels;
    n.Passe(20000);
    CHECK(n.R(1).densites == densites && n.R(1).coupes == coupes && moi.appels == appels && n.Gens(1, 90) >= 12);
    s.Quitter(0);
    n.Passe(1500);
    CHECK(n.Vide(0, "a la fin") && n.Fautes("la fin de la foule"));
}

// Un joueur prend une voiture de la foule : garee, puis qui roule avec son conducteur. Une seule chez chacun, et le maitre cesse de la decrire.
// Un troisieme regarde : chez lui aussi, une seule, meme si sa copie a continue de rouler pendant que l'autre s'arretait (vu avec la vraie bibliotheque).
void PrendreUneVoiture() {
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30});
    bool trois = ve::kAdopteLoin;  // celui qui regarde : seulement avec les voitures d'aujourd'hui
    if (trois) n.Commencer({1, 2}, 62000);
    else n.Commencer({1}, 62000);
    Monde &hote = s.P(0).monde, &moi = s.P(1).monde, &tiers = s.P(2).monde;
    s.P(2).tourne = 0.5f;
    for (const int cas : {0, 1, 2}) {  // garee ; elle roulait, et le jeu de celui qui regarde se fige ; elle roulait, et il ne perd rien
        const bool roule = cas > 0;
        const auto [copie, vraie] = n.Montre(1, [&](const auto& c, const auto& v) { return c.voiture && v.conduite == roule && !v.mission && hote.Voitures(v.e.modele) == 1 && c.pres < 90; });
        CHECK(copie && vraie);
        if (!copie || !vraie) continue;
        const std::uint64_t modele = moi.etres[copie].modele;
        if (const std::uint64_t pilote = moi.Assis(copie, ve::kVolant)) moi.Descendre(pilote);  // le jeu l'arrache de sa place
        moi.etres[copie].vit = {};
        s.Poser(1, quatre::Porte(moi.etres[copie]));
        moi.Monter(Monde::moi, copie, ve::kVolant);
        int pire = 0, ici = 0, autour = 0;
        if (trois && cas == 1) {  // chez celui qui regarde, le jeu se fige deux secondes : sa copie est plus loin quand il apprend la nouvelle
            s.P(2).muet = true;
            n.Passe(2000);
            s.P(2).muet = false;
        }
        for (int k = 0; k < 120; ++k) {
            n.Passe(100);
            pire = std::max(pire, hote.Voitures(modele)), ici = std::max(ici, moi.Voitures(modele)), autour = std::max(autour, tiers.Voitures(modele));
        }
        const std::uint32_t numero = s.Vue(1).assis[1];
        const Etre* chez = numero ? hote.Lui(s.Vue(0).vehicule[numero]) : nullptr;
        if (!numero || ici != 1 || pire > 2 || hote.Voitures(modele) != 1)
            std::printf("  la voiture prise (%s) : partagee sous %u, chez lui %d au plus, chez l'hote %d au plus puis %d\n", roule ? "elle roulait" : "garee", numero, ici, pire, hote.Voitures(modele));
        CHECK(numero && s.Vue(1).vehicule[numero].lo == copie && chez && chez->modele == modele && ve::Long(ve::Moins(chez->pos, moi.etres[copie].pos)) < 1.5f);
        CHECK(ici == 1 && hote.Voitures(modele) == 1 && moi.Moi().dans == copie);
        const Etre* la = numero ? tiers.Lui(s.Vue(2).vehicule[numero]) : nullptr;
        const float ecart = la ? ve::Long(ve::Moins(la->pos, moi.etres[copie].pos)) : -1;
        if (trois) {
            CHECK(la && la->modele == modele && tiers.Voitures(modele) == 1 && ecart < 1.5f);
            CHECK(autour <= 1);  // meme un instant : celui qui la prend l'a dit a tous, sa copie s'est arretee et c'est elle qui devient commune
            if (tiers.Voitures(modele) != 1 || !la || ecart > 1.5f) std::printf("  la voiture prise (%s) : %d chez celui qui regarde, a %.1f m\n", roule ? "elle roulait" : "garee", tiers.Voitures(modele), ecart);
        }
        CHECK(std::none_of(s.P(0).foule.paquet.begin(), s.P(0).foule.paquet.end(), [&](const HnhMonde& e) { return e.modele == modele; }));
        // Il part avec : la foule ne la retient pas, et personne ne la ramene.
        s.P(1).roule = 9;
        n.Passe(4000);
        s.P(1).roule = 0;
        n.Passe(2500);
        chez = hote.Lui(s.Vue(0).vehicule[numero]);
        CHECK(chez && ve::Long(ve::Moins(chez->pos, moi.etres[copie].pos)) < 1.5f && hote.Voitures(modele) == 1 && moi.Voitures(modele) == 1 && (!trois || tiers.Voitures(modele) == 1));
        moi.Descendre(Monde::moi);
        n.Passe(2500);
    }
    CHECK(n.Fautes("une voiture prise"));
    s.Quitter(1);
    n.Passe(8000);
    CHECK(n.Vide(1, "une voiture prise") && n.Fautes("apres une voiture prise"));
}

// Une voiture prise il y a longtemps, puis laissee la : elle n'est pas le double d'une autre du meme modele, qu'un joueur prend plus tard.
void PriseOubliee() {
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30});
    Monde &hote = s.P(0).monde, &moi = s.P(1).monde;
    std::vector<std::uint64_t> garees;
    for (const auto& [id, e] : hote.etres) {
        const auto ame = n.R(0).ames.find(id);
        if (e.voiture && ame != n.R(0).ames.end() && !ame->second.mission && ame->second.roule == 0 && !hote.Assis(id, ve::kVolant) && hote.Voitures(e.modele) == 1 &&
            ve::Long(ve::Moins(e.pos, {100, 95, 30})) < 60) garees.push_back(id);
    }
    CHECK(garees.size() >= 2);
    if (garees.size() < 2) return;
    const std::uint64_t vieille = garees[0], prise = garees[1];
    hote.etres[vieille].modele = hote.etres[prise].modele;
    s.P(0).tourne = 0.5f;  // il regarde partout : chacune passe dans son dos
    n.Commencer({1}, 62000);
    bool dite = false;
    for (auto& [cle, v] : s.P(0).foule.suivies) if (v.r.lo == vieille) v.priseA.Mettre(hote.ms), dite = true;
    n.Passe(20000);
    const auto [copie, vraie] = n.Montre(1, [&](const auto& c, const auto& v) { return c.voiture && v.r.lo == prise; });
    CHECK(dite && copie && vraie);
    if (!copie || !vraie) return;
    s.Poser(1, quatre::Porte(moi.etres[copie]));
    moi.Monter(Monde::moi, copie, ve::kVolant);
    n.Passe(15000);
    const std::uint32_t numero = s.Vue(1).assis[1];
    CHECK(numero && s.Vue(0).vehicule[numero].lo == prise && hote.etres.count(vieille) == 1);
    CHECK(n.Fautes("une prise oubliee"));
}

// Trois jeux. L'hote s'en va : le deuxieme devient le maitre du troisieme, la rue ne se vide ni ne double. Puis l'hote revient.
void TroisJeux() {
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30});
    n.Ville(1, {100, 85, 30}, 12, 4);
    n.Ville(2, {110, 90, 30}, 12, 4);
    for (int k : {1, 2}) { n.R(k).cible = 16; n.R(k).cibleV = 4; s.P(k).tourne = 0.5f; }
    n.Commencer({1, 2}, 65000);
    n.Passe(10000, {1, 2});
    std::printf("  la foule a trois : %d et %d copies de passants, ecart au pire %.2f m en marchant (%s), %.2f m en voiture (%s)\n", n.Copies(1, false), n.Copies(2, false), n.pireP, n.quiP.c_str(), n.pireV, n.quiV.c_str());
    CHECK(n.Copies(1, false) >= 20 && n.Copies(2, false) >= 20 && n.pireP < 1.0f && n.pireV < 1.0f && n.Fautes("trois jeux"));
    // Les memes, sous les memes numeros, chez les deux.
    int communs = 0, tous = 0;
    for (const auto& [cle, c] : s.P(1).foule.copies) if (c.etape == mo::Etape::kLa) {
        ++tous;
        const auto i = s.P(2).foule.copies.find(cle);
        communs += i != s.P(2).foule.copies.end() && i->second.etape == mo::Etape::kLa && i->second.e.modele == c.e.modele;
    }
    CHECK(tous && communs * 10 >= tous * 8);
    struct Compte { int avant = 0, moins = 1000, plus = 0; } g[2], v[2];
    const auto suivre = [&](const char* quoi, std::uint32_t duree) {
        for (int k : {0, 1}) g[k] = {n.Gens(k + 1, 70)}, v[k] = {n.Autos(k + 1, 100)};
        for (std::uint32_t t = 0; t < duree; t += 100) {
            n.Passe(100);
            for (int k : {0, 1}) {
                const int a = n.Gens(k + 1, 70), b = n.Autos(k + 1, 100);
                g[k].moins = std::min(g[k].moins, a), g[k].plus = std::max(g[k].plus, a);
                v[k].moins = std::min(v[k].moins, b), v[k].plus = std::max(v[k].plus, b);
            }
        }
        for (int k : {0, 1})
            std::printf("  %s, chez %d : %d passants (de %d a %d) puis %d, %d voitures (de %d a %d) puis %d\n", quoi, k + 2, g[k].avant, g[k].moins, g[k].plus, n.Gens(k + 1, 70), v[k].avant, v[k].moins, v[k].plus,
                        n.Autos(k + 1, 100));
        // Jamais bien moins que le plus petit des deux, ni bien plus que le plus grand : avant, et a la fin.
        const auto bon = [](const Compte& x, int fin) { return x.moins >= std::min(x.avant, fin) * 7 / 10 - 1 && x.plus <= std::max(x.avant, fin) * 13 / 10 + 2; };
        return bon(g[0], n.Gens(1, 70)) && bon(g[1], n.Gens(2, 70)) && bon(v[0], n.Autos(1, 100)) && bon(v[1], n.Autos(2, 100));
    };
    s.Poser(0, {700, 95, 30});
    CHECK(suivre("l'hote s'en va", 30000));
    CHECK(s.P(1).foule.role == 1 && s.P(2).foule.role == 2 && n.reseau.maitre[2] == 1 && n.Fautes("un autre maitre"));
    CHECK(n.R(1).pietons == 0 && s.P(1).monde.ms - n.R(1).densiteA > 25000);  // au deuxieme, sa foule est rendue
    n.pireP = n.pireC = n.pireV = 0;
    n.Passe(8000, {2});
    std::printf("  un autre maitre : %d compares, %.2f m en marchant (%s), %.2f m en courant, %.2f m en voiture (%s)\n", n.montres, n.pireP, n.quiP.c_str(), n.pireC, n.pireV, n.quiV.c_str());
    CHECK(n.montres >= 12 && n.pireP < 1.0f && n.pireV < 1.0f);
    s.Poser(0, {100, 90, 30});
    CHECK(suivre("l'hote revient", 45000));
    CHECK(s.P(1).foule.role == 2 && s.P(2).foule.role == 2 && n.reseau.maitre[2] == 0 && n.Fautes("l'hote revient"));
    n.pireP = n.pireC = n.pireV = 0;
    n.Passe(5000, {1, 2});
    CHECK(n.Copies(1, false) >= 18 && n.Copies(2, false) >= 18 && n.pireP < 1.0f && n.pireV < 1.0f);
    for (int k : {2, 1, 0}) s.Quitter(k);
    n.Passe(8000);
    for (int k : {0, 1, 2}) CHECK(n.Vide(k, "trois jeux") && s.P(k).monde.etres.count(240) && s.P(k).monde.etres.count(341));
    CHECK(n.Fautes("la fin a trois"));
}

// L'hote se tait, puis disparait, puis revient (son jeu a plante et redemarre). L'invite retrouve sa propre foule tout de suite, et sans trou.
void HotePerdu() {
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30});
    n.R(1).cible = 14, n.R(1).cibleV = 4;
    s.P(1).tourne = 0.7f;
    n.Commencer({1}, 60000);
    Rue& r = n.R(1);
    CHECK(s.P(1).foule.role == 2 && n.Copies(1, false) >= 18);
    const int avant = n.Gens(1, 70);
    n.reseau.hoteMuet = true;
    n.Passe(4500);
    CHECK(s.P(1).foule.role == 0 && s.P(1).foule.copies.empty() && s.P(1).monde.ms - r.densiteA > 500 && n.Gens(1, 70) * 10 >= avant * 7);
    n.reseau.caches = 1;
    n.Passe(20000);
    const int coupes = r.coupes, densites = r.densites;
    CHECK(n.Gens(1, 90) >= 12 && n.Vide(1, "l'hote a disparu"));
    n.reseau.caches = 0, n.reseau.hoteMuet = false;
    n.Passe(1000);  // il revient : une seconde et demie, et non plus vingt secondes ou rien ne change (1.16.1, demande du joueur)
    CHECK(s.P(1).foule.role == 0 && r.coupes == coupes && r.densites == densites && s.P(1).foule.copies.empty());
    n.Passe(62500);
    CHECK(s.P(1).foule.role == 2 && n.Copies(1, false) >= 18 && r.pietons == 0 && n.Ambiants(1, false, 60) <= 3 && n.Fautes("l'hote perdu"));
    s.Quitter(1);
    n.Passe(6000);
    CHECK(n.Vide(1, "l'hote perdu"));
}

// Rien du tout au niveau 0, ni avec une bibliotheque d'avant ; au niveau 1, les passants seulement : la circulation reste a chacun.
void Niveaux() {
    for (const int cas : {0, 1, 2}) {
        Nuit n(cas != 0);
        Soiree& s = n.s;
        if (cas == 1) for (int k = 0; k < kPcs; ++k) s.P(k).foule.niveau = 0;
        if (cas == 2) for (int k = 0; k < kPcs; ++k) s.P(k).foule.niveau = 1;
        n.Ville(0, {100, 95, 30});
        n.Ville(1, {108, 80, 30}, 12, 6);
        const int gens = n.Ambiants(1, false, 200), autos = n.Ambiants(1, true, 200);
        n.Commencer({1}, cas == 2 ? 60000 : 40000);
        if (cas < 2) {
            CHECK(n.Intacte(0) && n.Intacte(1) && s.P(0).foule.suivies.empty() && s.P(1).foule.suivies.empty() && !n.reseau.envois[0] && !n.reseau.envois[1]);
            CHECK(!s.P(0).monde.Lignes("hnh_monde") && !s.P(1).monde.Lignes("hnh_monde") && n.Ambiants(1, false, 200) == gens && n.Ambiants(1, true, 200) == autos);
        } else {
            CHECK(n.Copies(1, false) >= 18 && !n.Copies(1, true) && n.Ambiants(1, true, 200) == autos && n.R(1).voitures == 1 && n.R(1).pietons == 0);
            CHECK(std::all_of(s.P(0).foule.paquet.begin(), s.P(0).foule.paquet.end(), [](const HnhMonde& e) { return e.genre == HNH_G_PIETON && !e.dans; }));
        }
        CHECK(n.Fautes("les niveaux"));
        s.Quitter(1);
        n.Passe(4000);
        CHECK(n.Vide(1, "les niveaux"));
    }
}

// Un passant lointain est simplifie par le jeu : aucun ordre ne lui est donne. Un coup sur lui attend que quelqu'un s'approche.
void Lointains() {
    Nuit n;
    Soiree& s = n.s;
    g_simple = 45;
    n.Ville(0, {150, 95, 30});
    n.Ville(1, {165, 90, 30}, 10, 4);
    s.Poser(1, {165, 95, 30});
    n.Commencer({1}, 55000);
    Monde &hote = s.P(0).monde, &moi = s.P(1).monde;
    CHECK(n.Copies(1, false) >= 12);
    const auto [copie, vrai] = n.Montre(1, [&](const auto& c, const auto& v) { return !c.voiture && !c.e.dans && c.entier && c.prete && c.pres < 30 && ve::Long(ve::Moins(hote.etres[v.r.lo].pos, hote.Moi().pos)) > 60; });
    CHECK(copie && vrai);
    if (copie && vrai) {
        moi.Moi().arme = quatre::kPistolet;
        moi.etres[copie].sante -= 80;
        moi.etres[copie].par = Monde::moi;
        n.Passe(2500);
        CHECK(hote.etres[vrai].sante == 200 && n.reseau.coups.size() == 1);
        s.Poser(0, ve::Plus(hote.etres[vrai].pos, {8, 0, 0}));
        n.Passe(1500);
        CHECK(hote.etres[vrai].sante == 120);
    }
    std::printf("  les lointains : %d et %d ordres donnes aux personnages simplifies des autres joueurs, par les autres morceaux\n", n.R(0).joueursLoin, n.R(1).joueursLoin);
    CHECK(n.Fautes("les lointains"));
    s.Quitter(1);
    n.Passe(6000);
    CHECK(n.Vide(1, "les lointains") && n.Fautes("la fin des lointains"));
}

// Une table du jeu presque pleine : la foule n'est plus listee, ou plus aucune voiture ne nait. Une creation refusee est redemandee de plus en plus tard.
// Ces lectures n'ont encore jamais parle dans le vrai jeu. Chaque mensonge doit laisser tout marcher comme si elles n'existaient pas.
void LectureQuiMent() {
    const auto dit = [](Soiree& s, int k, const char* mot) { return s.P(k).monde.Lignes(mot); };
    // L'hote marche : chez celui qui le regarde, sa copie le suit, a sa place.
    const auto marche = [](Soiree& s, Nuit& n, const char* ou) {
        const V3 avant = s.P(0).monde.Moi().pos;
        s.P(0).marche = 1.5f;
        n.Passe(5000);
        s.P(0).marche = 0;
        n.Passe(2500);
        const V3 vrai = s.P(0).monde.Moi().pos;
        const Etre* e = s.P(1).monde.Lui(s.Vue(1).pantin[0]);
        const float d = e ? ve::Long(ve::Moins(e->pos, vrai)) : -1;
        const bool bon = e && d <= 1 && ve::Long(ve::Moins(vrai, avant)) >= 4;
        if (!bon) std::printf("  %s : la copie de l'ami est a %.1f m de sa place\n", ou, d);
        return bon;
    };
    const auto foule = [](Nuit& n, const char* ou) {
        n.Passe(10000, {1});
        const bool bon = n.Copies(1, false) >= 20 && n.Copies(1, true) >= 8 && n.pireP < 1.0f && n.pireV < 1.0f;
        if (!bon) std::printf("  %s : %d passants et %d voitures, %.2f m (%s) et %.2f m au pire\n", ou, n.Copies(1, false), n.Copies(1, true), n.pireP, n.quiP.c_str(), n.pireV);
        return bon;
    };
    {   // elle dit que tout le monde est simplifie, moi compris : muette, a la premiere seconde
        Nuit n;
        Soiree& s = n.s;
        ta::Essai().ment = [](const Ref&, bool) { return true; };
        n.Ville(0, {100, 95, 30});
        n.Commencer({1}, 62000);
        CHECK(s.P(1).lecture.muette && !s.P(1).lecture.simplifies && dit(s, 1, "lecture muette") == 1 && dit(s, 1, "moi=non") == 1);
        CHECK(foule(n, "une lecture muette") && marche(s, n, "une lecture muette"));
        // Elle redit vrai : crue de nouveau, mais seulement apres trois secondes de suite. Un seul « non » sur moi, et tout recommence.
        ta::Essai().ment = nullptr;
        n.Passe(2500);
        CHECK(s.P(1).lecture.muette);
        n.Passe(3000);
        CHECK(!s.P(1).lecture.muette && dit(s, 1, "lecture crue") == 1);
        ta::Essai().ment = [](const Ref& r, bool vrai) { return vrai || r.lo == Monde::moi; };
        n.Passe(1500);
        CHECK(s.P(1).lecture.muette && dit(s, 1, "lecture muette") == 2 && s.P(1).lecture.entiers);
        CHECK(n.Fautes("une lecture muette"));
    }
    {   // elle ment sur qui est tout pres : un ami a dix metres, les passants d'a cote. Au loin, elle est crue.
        Nuit n;
        Soiree& s = n.s;
        ta::Essai().ment = [](const Ref& r, bool vrai) { const Etre* e = g_m->Lui(r); return vrai || (e && r.lo != Monde::moi && ve::Long(ve::Moins(e->pos, g_m->Moi().pos)) < 28); };
        n.Ville(0, {100, 95, 30});
        n.Commencer({1}, 62000);
        CHECK(!s.P(1).lecture.muette && s.P(1).lecture.ignores && dit(s, 1, "moi=oui") == 1 && dit(s, 1, "hnh_tables") <= 2);
        CHECK(foule(n, "une lecture fausse tout pres") && marche(s, n, "une lecture fausse tout pres") && n.Fautes("une lecture fausse tout pres"));
    }
    {   // les deux tables se disent pleines, pour toujours : une minute de patience, puis tout vient
        Nuit n;
        Soiree& s = n.s;
        ta::Essai().referencesLibres = 0;
        ta::Essai().voituresEnCours = 100;
        n.Ville(0, {100, 95, 30});
        n.Commencer({1}, 50000);
        CHECK(!n.Copies(1, false) && !n.Copies(1, true) && !s.P(1).lecture.references.fausse && !s.P(1).lecture.voitures.fausse);
        n.Passe(62000);
        CHECK(s.P(1).lecture.references.fausse && s.P(1).lecture.voitures.fausse && dit(s, 1, "tenue pour fausse") == 2 && dit(s, 1, "hnh_tables") == 3);
        n.Passe(8000);  // elle vient de naitre : on mesure la foule installee, comme dans les deux essais d'au-dessus
        CHECK(foule(n, "des tables pleines pour toujours") && marche(s, n, "des tables pleines pour toujours"));
        // Une vraie place se libere : crues de nouveau.
        ta::Essai().referencesLibres = 1 << 20;
        ta::Essai().voituresEnCours = 0;
        n.Passe(2000);
        CHECK(!s.P(1).lecture.references.fausse && !s.P(1).lecture.voitures.fausse && n.Fautes("des tables pleines pour toujours"));
    }
    {   // sans la foule (HNH_MONDE_PARTAGE=0), les autres morceaux ont les memes garde-fous
        Nuit n;
        Soiree& s = n.s;
        for (int k = 0; k < kPcs; ++k) s.P(k).foule.niveau = 0;
        ta::Essai().ment = [](const Ref&, bool) { return true; };
        n.Commencer({1}, 8000);
        CHECK(s.P(1).lecture.muette && marche(s, n, "une lecture muette, sans foule") && n.Fautes("une lecture muette, sans foule"));
    }
}

void TablesPleines() {
    {
        Nuit n;
        Soiree& s = n.s;
        ta::Essai().referencesLibres = 100;
        n.Ville(0, {100, 95, 30});
        n.Ville(1, {108, 80, 30}, 12, 6);
        n.Commencer({1}, 45000);
        CHECK(s.P(0).foule.suivies.empty() && s.P(1).foule.suivies.empty() && s.P(1).foule.copies.empty() && !n.R(1).coupes && n.Fautes("une table pleine"));
        n.Passe(30000);  // plus d'une minute en tout : cent places libres, c'est possible, donc cru
        CHECK(s.P(1).foule.suivies.empty() && s.P(1).foule.copies.empty() && !s.P(1).lecture.references.fausse && n.Fautes("une table presque pleine, longtemps"));
    }
    {
        Nuit n;
        ta::Essai().voituresEnCours = 70;
        n.Ville(0, {100, 95, 30});
        n.Commencer({1}, 50000);
        CHECK(n.Copies(1, false) >= 15 && !n.Copies(1, true) && n.Fautes("cent voitures pas finies"));
        // Soixante-dix peut etre vrai pendant des heures : jamais tenu pour faux, sinon les naissances iraient jusqu'a cent et le jeu se figerait.
        n.Passe(40000);
        CHECK(n.Copies(1, false) >= 15 && !n.Copies(1, true) && !n.s.P(1).lecture.voitures.fausse && n.Fautes("soixante-dix voitures pas finies, longtemps"));
    }
    {
        Nuit n;
        Soiree& s = n.s;
        n.Ville(0, {100, 95, 30});
        n.Commencer({1}, 1200);
        CHECK(s.P(1).monde.ANous(false) == 1);
        s.P(1).monde.refuse = 1000;
        n.Passe(35000);
        const int demandes = 1000 - s.P(1).monde.refuse;
        CHECK(demandes >= 2 && demandes <= 5 && s.P(1).foule.copies.size() && !n.Copies(1, false));
        s.P(1).monde.refuse = 0;
        n.Passe(60000);
        CHECK(n.Copies(1, false) >= 18 && n.Fautes("des creations refusees"));
    }
    {   // et si le jeu n'en finit plus de refuser, chacun garde sa foule trois minutes : la rue ne se vide pas pour rien
        Nuit n;
        Soiree& s = n.s;
        n.Ville(0, {100, 95, 30});
        n.Commencer({1}, 1200);
        n.R(1).cible = 14;
        s.P(1).tourne = 0.7f;
        s.P(1).monde.refuse = 100000;
        n.Passe(110000);
        CHECK(s.P(1).foule.role == 0 && s.P(1).foule.copies.empty() && !s.P(1).foule.naissance.epingle && n.Gens(1, 90) >= 10 && s.P(1).monde.ms - n.R(1).densiteA > 5000);
        s.P(1).monde.refuse = 0;
        n.Passe(190000);
        CHECK(s.P(1).foule.role == 2 && n.Copies(1, false) >= 18 && n.Fautes("la foule suspendue"));
    }
}

// En mission, ou recherche par la police : personne n'est efface. En mission, rien ne nait non plus.
void MissionEtPolice() {
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30});
    n.Ville(1, {108, 80, 30}, 14, 6);
    // Il avait deja partage une voiture de sa rue : elle n'est ni a nous ni de mission, et pourtant elle reste.
    n.Auto(1, 400, quatre::kTaxi, {112, 92, 30}, 0, 0, 0);
    s.P(1).monde.Monter(Monde::moi, 400, ve::kVolant);
    for (int k = 0; k < 5; ++k) n.Gens(1, 410 + static_cast<unsigned>(k), Passant(k), {113.5f, 89.0f + 1.5f * static_cast<float>(k), 30}, {}, 0);
    bool mission = true;
    const int gens = n.Ambiants(1, false, 200);
    s.P(1).partie.mission = [&mission](const Ref&) { return mission; };
    n.Commencer({1}, 5000);
    CHECK(s.Vue(1).assis[1] && s.Vue(1).vehicule[s.Vue(1).assis[1]].lo == 400);
    s.P(1).monde.Descendre(Monde::moi);
    n.Passe(40000);
    CHECK(!n.R(1).coupes && !n.Copies(1, false) && !n.Copies(1, true) && n.R(1).pietons == 0 && n.Ambiants(1, false, 200) == gens);
    s.P(1).monde.etoiles = 2;
    n.Passe(1000);
    mission = false;
    n.Passe(20000);
    // 1.16.1 : une seule police pour le groupe, celle du maitre. Recherche, l'ami voit donc quand meme la rue commune, et l'hote a les memes etoiles.
    // Sans police commune (mode classique, ou niveau de prudence plus bas) : comme avant, personne n'est retire.
    if (hnh_online::combat::Montre(2)) CHECK(n.R(1).coupes && n.Copies(1, false) >= 8 && s.P(0).monde.etoiles == 2);
    else CHECK(!n.R(1).coupes && n.Ambiants(1, false, 200) >= gens);
    s.P(0).monde.etoiles = 0;
    s.P(1).monde.etoiles = 0;
    s.P(1).tourne = 0.7f;
    n.Passe(60000);
    // Les cinq qui se tiennent contre la voiture partagee restent : CLEAR_AREA vise un endroit, il pourrait l'emporter avec eux.
    CHECK(n.R(1).coupes && n.Copies(1, false) >= 18 && n.Ambiants(1, false, 60) <= 5 + 3 && n.Fautes("mission et police"));
    CHECK(s.P(1).monde.etres.count(400) && s.P(0).monde.Voitures(quatre::kTaxi) == 1);
    s.P(1).partie.mission = nullptr;
}

// Ce que ce morceau coute au jeu : la meme soiree avec et sans lui, a soixante images par seconde.
void Cout() {
    double par[2][2] = {};
    for (const int niveau : {0, 2}) {
        Nuit n;
        Soiree& s = n.s;
        for (int k = 0; k < kPcs; ++k) s.P(k).foule.niveau = niveau;
        n.Ville(0, {100, 95, 30});
        n.Commencer({1}, 60000);
        const int a[2] = {s.P(0).monde.appels, s.P(1).monde.appels};
        n.Passe(20000);
        for (int k : {0, 1}) par[k][niveau / 2] = (s.P(k).monde.appels - a[k]) * 16.0 / 20000;
    }
    std::printf("  la foule coute %.0f appels au jeu par image au maitre, %.0f a celui qui depend de lui\n", par[0][1] - par[0][0], par[1][1] - par[1][0]);
    if (hnh_online::LeJalon()) std::printf("  %d gestes annonces au temoin\n", g_annonces);
    CHECK(par[0][1] - par[0][0] < 60 && par[1][1] - par[1][0] < 150);
}

// Le jeu du banc a quatre, plus ce que la foule seule lui demande.
const shvi_api& LeJeu() {
    static shvi_api jeu;
    jeu = quatre::Interface();
    jeu.native_call = []() -> std::uint64_t* {
        std::memset(quatre::g_rendu, 0, sizeof(quatre::g_rendu));
        ++g_m->appels;
        quatre::g_cases.resize(24);
        if (quatre::SelonLeScript(*g_m, quatre::g_nom, quatre::g_cases.data())) return quatre::g_rendu;  // 1.16.1 : a qui est chaque chose (Passage)
        for (const char* geste : {"DELETE_PED", "CLEAR_AREA", "SET_PED_AS_NO_LONGER_NEEDED", "SET_VEHICLE_AS_NO_LONGER_NEEDED", "SET_PED_INTO_VEHICLE", "TASK_LEAVE_ANY_VEHICLE", "TASK_HANDS_UP", "TASK_KNOCKED_OUT"})
            if (hnh_online::LeJalon() && shvi::sdk::EngineHash(geste) == quatre::g_nom) Annonce(*g_m, geste);
        if (static const std::uint64_t retirer = shvi::sdk::EngineHash("DELETE_PED"); retirer == quatre::g_nom)
            if (const Ref r = A<Ref>(quatre::g_cases.data()); g_m->etres.count(r.lo)) Ecrit(*g_m, r.lo, "DELETE_PED", true);
        for (const bool corps : {true, false})
            if (const auto w = Ecritures(corps).find(quatre::g_nom); w != Ecritures(corps).end()) Ecrit(*g_m, quatre::g_cases[0], w->second, corps);
        // 1.16.1 : le droit du script du moment (hnh_online_quatre_tests.hpp, Passage) vaut aussi pour la foule.
        static const std::uint64_t reprendre = shvi::sdk::EngineHash("SET_ENTITY_AS_MISSION_ENTITY");
        if (quatre::SelonLeScript(*g_m, quatre::g_nom, quatre::g_cases.data()) && (quatre::g_nom != reprendre || !g_m->Droit())) return quatre::g_rendu;
        const auto it = Fonctions().find(quatre::g_nom);
        const auto autre = quatre::Fonctions().find(quatre::g_nom);
        if (const auto dur = quatre::Ajouts().find(quatre::g_nom); g_m->dur && dur != quatre::Ajouts().end()) dur->second(*g_m, quatre::g_cases.data(), quatre::g_rendu);  // 1.17
        else if (it != Fonctions().end()) it->second(*g_m, quatre::g_cases.data(), quatre::g_rendu);
        else if (autre != quatre::Fonctions().end()) autre->second(*g_m, quatre::g_cases.data(), quatre::g_rendu);
        else g_m->Faute("une fonction que personne n'a prevue");
        return quatre::g_rendu;
    };
    static const auto connue = jeu.native_exists;
    jeu.native_exists = [](std::uint64_t h) { return connue(h) || (Fonctions().count(h) && h != g_m->absente && !g_m->coupees.count(h)) ? 1 : 0; };
    static const auto sues = jeu.native_exists;
    jeu.native_exists = [](std::uint64_t h) { const auto la = sues(h); if (!la && g_m->dur) ++quatre::Manquantes()[h]; return la; };  // 1.17 : dit a la fin de la soiree
    jeu.world_get_all = [](std::uint32_t sorte, shvi_entity_ref* la, int max) {
        ++LaRue().listes;
        static const auto lister = quatre::Interface().world_get_all;
        return lister(sorte, la, max);
    };
    static const auto appeler = jeu.script_function_call;
    jeu.script_function_call = [](std::uint32_t a, std::uint32_t b, const std::uint64_t* c, std::uint32_t d, std::uint64_t* rendu, std::uint32_t f) {
        Annonce(*g_m, "une creation");
        // Mesure par VI:MP : demandee a moins de trois metres de quelqu'un, une voiture ne finit jamais de naitre. (Le banc a quatre ne le savait pas.)
        const auto& siennes = mo::M().copies;  // une voiture partagee qui nait la n'est pas a ce morceau
        if (b == 0xFFFFFF01u && std::any_of(siennes.begin(), siennes.end(), [&](const auto& x) { return x.second.voiture && x.second.e.modele == c[0] && ve::Long(ve::Moins(ve::De(x.second.e.pos), Vec(c + 4))) < 12; }))
            for (const auto& [id, e] : g_m->etres)
                if (!e.voiture && !e.dans && ve::Long(ve::Moins(e.pos, Vec(c + 4))) < 3) { g_m->Faute("une voiture de la foule est demandee a moins de trois metres de quelqu'un"); break; }
        return appeler(a, b, c, d, rendu, f); };
    return jeu;
}

#include "hnh_online_foule_tests.hpp"  // 1.16.1 : la foule tout de suite, les combats, les animaux, la police, les places, les droits du script

// ================================================================== relecture : essais jetables
void RlRelance() {  // B : le jeu d'un ami plante et repart ; ses coups comptent-ils encore ?
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30});
    n.Commencer({1}, 62000);
    Monde& hote = s.P(0).monde;
    const auto tirer = [&](const char* quand) {
        s.P(1).monde.Moi().arme = quatre::kPistolet;
        std::pair<std::uint64_t, std::uint64_t> p = n.Montre(1, [](const auto& c, const auto& v) { return !c.voiture && !c.e.dans && v.e.sante == 1000 && c.pres < 45 && !(c.e.drapeaux & HNH_W_MORT); });
        CHECK(p.first && p.second);
        if (!p.first || !p.second) return -1;
        const int avant = hote.etres[p.second].sante;
        Etre& e = s.P(1).monde.etres[p.first];
        e.sante -= 60; e.par = Monde::moi;
        const std::size_t dits = n.reseau.coups.size();
        n.Passe(1500);
        const int perdu = avant - hote.etres[p.second].sante;
        std::printf("  rl_relance, %s : coup de 60 ; envoyes %d, le vrai a perdu %d (compte garde par l'hote %u, compte de l'ami %u)\n", quand, static_cast<int>(n.reseau.coups.size() - dits), perdu, s.P(0).foule.recues[1].suite, s.P(1).foule.suite);
        return perdu;
    };
    for (int k = 0; k < 4; ++k) CHECK(tirer("avant") == 60);
    s.Quitter(1);
    n.Passe(4000);
    s.P(1).foule = {};
    s.P(1).foule.niveau = 2;  // un jeu relance : sa memoire est neuve
    CHECK(s.Rejoindre(1));
    n.Passe(62000);
    for (int k = 0; k < 4; ++k) CHECK(tirer("apres la relance") == 60);
    // et il tue un passant : chez l'hote, il doit mourir ; ici, il ne doit pas revenir.
    const auto p = n.Montre(1, [](const auto& c, const auto& v) { return !c.voiture && !c.e.dans && v.e.sante == 1000 && c.pres < 45; });
    if (p.first) {
        Etre& e = s.P(1).monde.etres[p.first];
        e.sante = 0; e.mort = true; e.par = Monde::moi;
        n.Passe(1500);
        std::printf("  rl_relance : le passant tue est %s chez l'hote\n", hote.etres[p.second].mort ? "mort" : "vivant");
    }
}
void RlAssise() {  // A : la voiture d'un occupant disparait
    g_fantomes = g_assises = 0;
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30});
    n.Commencer({1}, 62000);
    Monde& moi = s.P(1).monde;
    int retirees = 0;
    for (int tour = 0; tour < 40 && retirees < 12; ++tour) {
        std::uint64_t auto_ = 0;
        for (const auto& [id, e] : moi.etres)
            if (e.voiture && e.aNous && moi.Assis(id, ve::kVolant) > 1 && ve::Long(ve::Moins(e.pos, moi.Moi().pos)) < 55) { auto_ = id; break; }
        if (auto_) { moi.Effacer(auto_); ++retirees; }
        n.Passe(2500);
    }
    std::printf("  rl_assise : %d voitures retirees par le jeu ; %d ordres de s'asseoir, dont %d vers une voiture qui n'existe plus\n", retirees, g_assises, g_fantomes);
    CHECK(retirees > 3 && g_fantomes == 0);
}
void RlGarees() {  // A, voitures garees : un passager attend dedans, sans conducteur
    g_fantomes = g_assises = 0;
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30}, 10, 0);
    for (int i = 0; i < 6; ++i) {
        const std::uint64_t v = 400 + static_cast<unsigned>(i), q = 420 + static_cast<unsigned>(i);
        const V3 p{88.0f + 7 * static_cast<float>(i), 112, 30};
        n.Auto(0, v, 0xC0DE0000ull + static_cast<unsigned>(i), p, 0, 0, 0);
        n.Gens(0, q, Passant(i), p, p, 0);
        s.P(0).monde.Monter(q, v, 0);
    }
    n.Commencer({1}, 62000);
    Monde& moi = s.P(1).monde;
    int retirees = 0;
    for (int tour = 0; tour < 30 && retirees < 8; ++tour) {
        std::uint64_t auto_ = 0;
        for (const auto& [id, e] : moi.etres) if (e.voiture && e.aNous && moi.Assis(id, 0) > 1) { auto_ = id; break; }
        if (auto_) { moi.Effacer(auto_); ++retirees; }
        n.Passe(2500);
    }
    std::printf("  rl_garees : %d voitures garees retirees par le jeu ; %d ordres de s'asseoir, dont %d vers une voiture qui n'existe plus\n", retirees, g_assises, g_fantomes);
    CHECK(retirees > 3 && g_fantomes == 0);
}
void RlAnimal() {  // I : le maitre decrit un animal comme un passant
    g_bete = quatre::kModeles[2], g_vieBete = 0;
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30});
    n.Gens(0, 260, g_bete, {104, 97, 30}, {104, 97, 30}, 0);
    n.Commencer({1}, 62000);
    int la = 0;
    for (const auto& [id, e] : s.P(1).monde.etres) la += e.aNous && e.modele == g_bete;
    std::printf("  rl_animal : %d copie(s) de l'animal chez l'invite, sa vie y est ecrite %d fois\n", la, g_vieBete);
    CHECK(!g_vieBete && !la);
    s.Quitter(1);
    n.Passe(8000);
    CHECK(n.Vide(1, "rl_animal") && !g_vieBete);
    g_bete = 0;
}
void RlMission() {  // J : une voiture de mission apparait chez le maitre, pres de l'invite
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30});
    n.Commencer({1}, 64000);
    int annoncees = 0, nees = 0;
    for (int i = 0; i < 12; ++i) {
        const std::uint64_t id = 700 + static_cast<unsigned>(i);
        n.Auto(0, id, quatre::kVerte, {108.0f + static_cast<float>(i), 84, 30}, 0, 0, 0).mission = true;
        bool vue = false, nee = false;
        for (int k = 0; k < 40 + i; ++k) {
            n.Passe(50);
            for (const auto& [r, v] : s.P(0).foule.suivies)
                if (r.first == id && v.e.numero)
                    if (const auto c = s.P(1).foule.copies.find(v.e.numero); c != s.P(1).foule.copies.end()) { vue = true; nee |= c->second.etape != mo::Etape::kVue; }
        }
        annoncees += vue;
        nees += nee;
        s.P(0).monde.Effacer(id);
        n.Passe(3000);
    }
    std::printf("  rl_mission : 12 voitures de mission apparues chez le maitre ; %d annoncees comme ordinaires a l'invite, %d nees chez lui\n", annoncees, nees);
    CHECK(!annoncees && !nees);
}
void RlTrois() {  // C, trois modeles que l'invite ne charge jamais : la table des demandes n'a que trois places
    g_jamais = 0;
    for (const int k : {0, 1, 3}) g_jamaisAussi.insert(Passant(k));
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30});
    n.Commencer({1}, 75000);
    const int a = n.Copies(1, false), b = n.Copies(1, true);
    n.Passe(60000);
    std::printf("  rl_trois : %d passants et %d voitures montres, puis %d et %d une minute plus tard (douze passants sur trente ont un modele qui charge)\n", a, b, n.Copies(1, false), n.Copies(1, true));
    CHECK(n.Copies(1, false) >= 10 && n.Copies(1, true) >= 6);
    g_jamaisAussi.clear();
}
void RlModele() {  // C : un seul passant dont le modele ne charge jamais chez l'invite
    int vus[2] = {};
    for (const int bloque : {0, 1}) {
        g_jamais = bloque ? quatre::kModeles[2] : 0;
        Nuit n;
        Soiree& s = n.s;
        n.Ville(0, {100, 95, 30});
        n.Gens(0, 260, quatre::kModeles[2], {104, 93, 30}, {104, 93, 30}, 0);  // tout pres de l'invite
        n.Commencer({1}, 75000);
        vus[bloque] = n.Copies(1, false);
        std::printf("  rl_modele, %s : %d passants et %d voitures montres chez l'invite, %d gens a moins de 60 m\n", bloque ? "un modele ne charge jamais" : "tout charge", vus[bloque], n.Copies(1, true), n.Gens(1, 60.0f));
        n.Passe(60000);
        std::printf("  rl_modele, une minute plus tard : %d passants montres, %d gens a moins de 60 m\n", n.Copies(1, false), n.Gens(1, 60.0f));
    }
    g_jamais = 0;
    CHECK(vus[1] >= vus[0] - 3);
}
void RlMaVoiture() {  // E : il est venu en voiture, il en descend, puis il rejoint
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30});
    Monde& moi = s.P(1).monde;
    moi.etres[21].pos = {112, 80, 30};
    moi.Monter(Monde::moi, 21, ve::kVolant);
    moi.Descendre(Monde::moi);
    g_derniere = 21;
    s.Poser(1, {103, 90, 30});
    n.Commencer({1}, 62000);
    std::printf("  rl_voiture : la voiture avec laquelle il est venu, garee a 13 m dans son dos : %s\n", moi.etres.count(21) ? "toujours la" : "effacee");
    CHECK(moi.etres.count(21));
    g_derniere = 0;
}
void RlChien() {  // F : un chien de mission contre un passant ordinaire, dans le dos de l'invite
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30});
    n.Gens(1, 500, quatre::kPassant, {103, 70, 30}, {103, 70, 30}, 0).animal = true;
    n.R(1).ames[500].mission = true;
    n.Gens(1, 501, Passant(1), {103.8f, 70, 30}, {103.8f, 70, 30}, 0);
    n.Commencer({1}, 62000);
    const bool bon = n.Fautes("rl_chien");
    std::printf("  rl_chien : passant %s, chien de mission %s\n", s.P(1).monde.etres.count(501) ? "la" : "coupe", bon ? "epargne" : "a portee de CLEAR_AREA");
    CHECK(bon);
}
void RlChargement() {  // L : la liaison tombe pendant que PLAYER_PED_ID ne rend personne
    Nuit n;
    Soiree& s = n.s;
    n.Ville(0, {100, 95, 30});
    n.Commencer({1}, 62000);
    const int avant = n.Copies(1, false);
    g_sansMoi = true;
    s.P(1).charge = true;
    n.Passe(200);
    s.Quitter(0);
    n.Passe(3000);
    g_sansMoi = false;
    s.P(1).charge = false;
    n.Passe(3000);
    s.Quitter(1);
    n.Passe(8000);
    int foule = 0, joueurs = 0;  // le personnage de l'ami est a hnh_online_pantins.hpp : compte a part
    for (const auto& [id, e] : s.P(1).monde.etres)
        if (e.aNous && !e.rendue && !e.voiture) ++(std::find(std::begin(quatre::kModeles), std::end(quatre::kModeles), e.modele) == std::end(quatre::kModeles) ? foule : joueurs);
    std::printf("  rl_chargement : %d passants montres avant ; apres la fin de la partie, il en reste %d, et %d personnage(s) d'ami\n", avant, foule, joueurs);
    CHECK(!foule);
}

}  // namespace foule
#include "hnh_online_doubles_foule_tests.hpp"  // 1.16.1 : un ami, un corps
namespace foule {

void Tout() {
    const auto avant = shvi::api();
    shvi::api() = &LeJeu();
    const char* const garde = std::getenv("SHVI_EXPERIMENTAL_VEHICLE");
    const std::string mot = garde ? garde : "";
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", "1");
    const std::string choix = std::getenv("HNH_ESSAI_FOULE") ? std::getenv("HNH_ESSAI_FOULE") : "";
    const auto essai = [&](const char* nom, void (*f)()) { if (choix.size() < 2 || choix == nom) f(); };
    for (const auto& [nom, f] : MesEssais()) essai(nom, f);
    essai("rl_relance", RlRelance);
    essai("rl_assise", RlAssise);
    essai("rl_garees", RlGarees);
    essai("rl_trois", RlTrois);
    essai("rl_mission", RlMission);
    essai("rl_animal", RlAnimal);
    essai("rl_modele", RlModele);
    essai("rl_voiture", RlMaVoiture);
    essai("rl_chien", RlChien);
    essai("rl_chargement", RlChargement);
    essai("deux", DeuxJeux);
    essai("voiture", PrendreUneVoiture);
    essai("voiture oubliee", PriseOubliee);
    essai("trois", TroisJeux);
    essai("perdu", HotePerdu);
    essai("niveaux", Niveaux);
    essai("lointains", Lointains);
    essai("tables", TablesPleines);
    essai("lecture", LectureQuiMent);
    essai("mission", MissionEtPolice);
    essai("cout", Cout);
    essai("visages", VisagesDeJoueurs);
    essai("revenir", RevenirVite);
    essai("passant", VisageDePassant);
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", mot.c_str());
    shvi::api() = avant;
    g_m = nullptr;
    quatre::g_c = nullptr;
}

}  // namespace foule
