// HNH en ligne, a quatre : les morceaux reunis (partie, coups, personnages, vehicules), avec un jeu imite par PC et une fausse bibliotheque du
// reseau qui suit les regles du vrai noyau (online-reunion, noyau/src/noyau.rs, sieges.rs, regles.rs, enregistrement 84a614c). Aucun reseau,
// aucun jeu, aucune touche du joueur. Inclus par trainer_tests.cpp ; il prend CHECK.
//
// Le jeu imite note ce qu'un vrai jeu ne pardonnerait pas : un ordre a pied donne a quelqu'un d'assis, un mort qu'on rassied, une voiture effacee
// sous le joueur, un autre joueur rendu invincible, une fonction que personne n'a prevue. A la fin de la soiree, cette liste doit etre vide.
#pragma once
#include "../samples/trainer/hnh_online.hpp"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <deque>
#include <functional>
#include <map>
#include <memory>
#include <set>
#include <string>
#include <type_traits>
#include <unordered_map>
#include <utility>
#include <vector>

namespace quatre {

namespace pa = hnh_online::pantins;
namespace ve = hnh_online::vehicules;
namespace co = hnh_online::combat;
using Ref = shvi_entity_ref;
using ve::V3;

constexpr int kPcs = static_cast<int>(HNH_JOUEURS);
constexpr std::uint32_t kTous = 0xFFFFFFFFu;
constexpr std::uint64_t kModeles[kPcs] = {0x6B13B6B43F959856ull, 0x51C0BA9A11112222ull, 0x7E0C33D455556666ull, 0x2A40C11A77778888ull};  // qui chacun joue
constexpr std::uint64_t kHistoire = 0x4892BE1F9E76DE37ull, kRouge = 0x4A107770FE63D53Aull, kVerte = 0x1D06D681CAFE0001ull, kTaxi = 0x3C2A55E0CAFE0002ull, kPassant = 0x5C14EDFA0BAD0001ull;
constexpr std::uint64_t kObjet = 0x0B1E70000BAD0002ull, kInconnu = 0xDEAD5E1100BAD003ull;  // un objet ; un modele que ce jeu n'a pas
constexpr float kRoule = 55.0f;  // metres par seconde : ce que le jeu connait a toutes ses voitures
constexpr std::uint32_t kPoing = 0xA2719263u, kPistolet = 0x1B06D571u, kRoquettes = 0xB1CA77B1u;

// Ce que le jeu a dans ses archives. Une fonction de creation qui recoit autre chose que ce qu'elle attend l'arrete net : ici, c'est une faute.
enum class Sorte { kRien, kPersonnage, kVoiture, kObjet };
Sorte Quoi(std::uint64_t m) {
    for (const std::uint64_t k : kModeles) if (m == k || m == (k ^ 0xFFFF)) return Sorte::kPersonnage;
    if (m == kPassant) return Sorte::kPersonnage;
    if (m == kObjet) return Sorte::kObjet;
    const bool voiture = m == kHistoire || m == kRouge || m == kVerte || m == kTaxi || (m >= 0x77 && m < 0x77 + kPcs) || (m >= 0xC0DE0000ull && m <= 0xC0DE0008ull);
    return voiture ? Sorte::kVoiture : Sorte::kRien;
}
bool UnCiel(std::uint64_t t) { return t == 0xCF3A0F21u || t == 0x54A69840u; }
bool UneArme(std::uint64_t a) { return a == kPoing || a == kPistolet || a == kRoquettes; }

// ================================================================== le jeu imite
struct Etre {
    bool visible = true;
    std::uint32_t alpha = 255;
    bool voiture = false, mort = false, aNous = false, rendue = false;
    std::uint64_t modele = 0, par = 0, dans = 0;
    int siege = ve::kAucunSiege, sante = 200, plein = 200;
    V3 pos, vit;
    float cap = 0, lacet = 0;
    bool va = false, tire = false;  // va : il marche vers `but`
    V3 but;
    float allure = 0, cadence = 1;
    std::uint32_t sortA = 0, arme = kPoing, lanceA = 0;  // lanceA : quand on lui a donne sa vitesse
    int places = 3;  // sans le volant
    std::uint64_t approche=0;
    int versSiege=ve::kAucunSiege;
    std::uint32_t entreA=0, rendueA=0;
    float moteur = 1, caisse = 1;
    std::uint32_t feuA = 0;  // son moteur est mort : elle brule, et saute trois secondes plus tard
};
struct Tache {
    std::uint64_t mots[8] = {}, modele = 0;
    bool voiture = false, tenue = false, finie = false;
    V3 pos;
    float cap = 0;
    std::uint32_t pretA = 0;
};
struct Monde {
    std::map<std::uint64_t, Etre> etres;
    std::deque<Tache> taches;
    std::map<std::uint64_t, std::uint32_t> charges;  // les modeles demandes, et depuis quand
    std::set<int> touches;
    std::vector<std::string> fautes, journal;  // journal : ce que le menu y ecrit
    std::uint64_t suivant = 100, sorte = 0x50;
    static constexpr std::uint64_t moi = 1;
    std::uint32_t ms = 0, creation = 150;
    std::uint32_t temps = 0xCF3A0F21u, leSien = 0xCF3A0F21u;  // le ciel : ce qu'il montre, et le sien sans personne
    float heure = 12 * 3600;
    int appels = 0, modeles = 0, epingles = 0, refuse = 0, balles = 0, assises = 0, refusees = 0, blessures = 0, maVoiture = 0;
    bool pasAssis = false;  // le jeu n'assied personne pour l'instant : celui-la tombe, ou il brule
    bool vise = false;
    std::uint64_t absente = 0;  // une fonction que ce jeu-la n'a pas
    int contactsFiltres = 0, contactsAutos=0;
    int gardes=0, animeMoi=0, animeAutres=0, annulations=0;
    bool manette=false;
    std::uint32_t dureePorte=280;
    int explosions = 0, souffles = 0, renverses = 0;  // souffles : il etait a moins de quinze metres ; renverses : une voiture lancee est passee sur lui
    float lancee = 0;                                 // la plus grande vitesse donnee a une voiture
    std::set<std::uint32_t> reperes;                  // ceux que le menu a mis sur la carte
    std::uint32_t repere = 0;
    int etoiles = 0;
    bool pointe = false;                              // le point que le joueur a mis lui-meme
    V3 point;

    void Faute(const std::string& f) { if (fautes.size() < 40) fautes.push_back(f); }
    int Lignes(const char* mot) const {  // combien de lignes du journal disent cela
        return static_cast<int>(std::count_if(journal.begin(), journal.end(), [mot](const std::string& l) { return l.find(mot) != std::string::npos; }));
    }
    Ref De(std::uint64_t id) const { return id ? Ref{id, sorte} : Ref{}; }
    Etre* Lui(const Ref& r) {
        if (r.hi != sorte) {
            if ((r.lo || r.hi) && (r.hi & 0xFF) != (sorte & 0xFF)) Faute("la poignee d'un autre monde");
            return nullptr;  // de ce monde, mais d'avant un chargement : plus rien, comme dans le vrai jeu
        }
        const auto it = etres.find(r.lo);
        return it == etres.end() ? nullptr : &it->second;
    }
    Etre& Moi() { return etres[moi]; }
    std::uint64_t Naitre(std::uint64_t id, bool voiture, std::uint64_t modele, const V3& pos, float cap = 0) {
        Etre& e = etres[id];
        e.voiture = voiture;
        e.modele = modele;
        e.pos = pos;
        e.cap = cap;
        return id;
    }
    std::uint64_t Assis(std::uint64_t voiture, int siege) const {
        for (const auto& [id, e] : etres) if (e.dans == voiture && e.siege == siege) return id;
        return 0;
    }
    bool DuJeu(std::uint64_t id) const { return id && !etres.at(id).aNous; }  // le joueur, ou un personnage de l'histoire : pas un des autres joueurs
    void Monter(std::uint64_t qui, std::uint64_t voiture, int siege) {
        Etre& e = etres[qui];
        e.dans = voiture;
        e.approche=0; e.entreA=0;
        e.siege = siege;
        e.sortA = 0;
        e.va = false;
        e.pos = etres[voiture].pos;
    }
    void Descendre(std::uint64_t qui) {
        Etre& e = etres[qui];
        e.dans = 0;
        e.approche=0; e.entreA=0;
        e.siege = ve::kAucunSiege;
        e.sortA = 0;
        e.vit = {};
        e.pos.x -= 1.5f;
    }
    void Exploser(std::uint64_t id) {
        Etre& v = etres.at(id);
        if (std::exchange(v.mort, true)) return;
        ++explosions;
        if (ve::Long(ve::Moins(v.pos, Moi().pos)) >= 15) return;
        ++souffles;
        Moi().sante = std::max(1, Moi().sante - 100);
    }
    void Effacer(std::uint64_t id) {
        for (auto& [k, e] : etres) if (e.dans == id) { e.dans = 0; e.siege = ve::kAucunSiege; }
        etres.erase(id);
    }
    int ANous(bool voitures) const {  // ce que le mode en ligne a fait naitre, et n'a ni efface ni rendu au jeu
        int n = 0;
        for (const auto& [id, e] : etres) n += e.aNous && !e.rendue && e.voiture == voitures;
        return n;
    }
    int Voitures(std::uint64_t modele) const {
        int n = 0;
        for (const auto& [id, e] : etres) n += e.voiture && e.modele == modele;
        return n;
    }
    int EnCours(bool voitures) const {
        int n = 0;
        for (const Tache& t : taches) n += !t.finie && t.voiture == voitures;
        return n;
    }
    // Le temps passe : les creations arrivent, chacun avance. Une seconde de jeu est trente fois plus courte, comme dans GTA.
    void Avance(std::uint32_t dt) {
        ms += dt;
        const float s = static_cast<float>(dt) / 1000.0f;
        heure = std::fmod(heure + 30.0f * s, 86400.0f);
        for (Tache& t : taches)
            if (!t.finie && static_cast<std::int32_t>(ms - t.pretA) >= 0) {  // au pire : meme ce que plus personne ne tient finit par naitre
                const std::uint64_t id = Naitre(suivant++, t.voiture, t.modele, t.pos, t.cap);
                etres[id].aNous = true;
                t.mots[5] = id;
                t.mots[6] = sorte;
                t.mots[2] = 5ull << 16;
                t.finie = true;
            }
        // Une voiture liberee par le menu reste active tant que quelqu'un
        // y est assis. Le monde de test range ensuite les copies liberees vides.
        for (auto it=etres.begin();it!=etres.end();) {
            const auto& e=it->second;
            if (e.voiture && e.aNous && e.rendue && ms-e.rendueA>=800u &&
                std::none_of(etres.begin(),etres.end(),[&](const auto& entree) { return entree.second.dans==it->first; })) it=etres.erase(it);
            else ++it;
        }
        for (auto& [id, e] : etres)
            if (e.voiture) {
                if (ms - e.lanceA > 300 && !DuJeu(Assis(id, ve::kVolant))) e.lacet = 0, e.vit = ve::Fois(e.vit, std::max(0.0f, 1.0f - 2.0f * s));  // personne ne la pousse : elle s'arrete
                e.cap += e.lacet * s;
                if (e.feuA && static_cast<std::int32_t>(ms - e.feuA) >= 0) Exploser(id);
                if (const float n = ve::Long(e.vit); n > 8 && !Moi().dans) {  // assez vite pour blesser : passe-t-elle sur lui pendant cette image ?
                    const V3 d = ve::Moins(Moi().pos, e.pos);
                    const float devant = ve::Scalaire(d, e.vit) / n;
                    renverses += devant > 0 && devant < n * s + 1 && ve::Long(ve::Moins(d, ve::Fois(e.vit, devant / n))) < 1.2f;
                }
                e.pos = ve::Plus(e.pos, ve::Fois(e.vit, s));
            }
        for (auto& [id, e] : etres) {
            if (e.voiture) continue;
            if (e.approche && e.entreA && static_cast<std::int32_t>(ms-e.entreA)>=0) {
                if (!e.mort && !pasAssis && etres.count(e.approche) && !Assis(e.approche,e.versSiege))
                    Monter(id,e.approche,e.versSiege);
                else { ++refusees; e.approche=0; e.entreA=0; }
            }
            if (e.dans && e.sortA && static_cast<std::int32_t>(ms - e.sortA) >= 0) Descendre(id);
            if (e.dans) {
                const Etre& v = etres[e.dans];
                e.pos = v.pos;
                e.vit = v.vit;
                e.cap = v.cap;
                continue;
            }
            if (id != moi) {
                e.vit = {};
                if (e.va && !e.mort) {
                    const V3 d{e.but.x - e.pos.x, e.but.y - e.pos.y, 0};
                    const float n = ve::Long(d), v = (e.allure >= 2.5f ? 7.0f : e.allure >= 1.5f ? 4.0f : 1.5f) * e.cadence;
                    if (n < v * s + 0.05f) e.va = false;
                    else {
                        e.vit = ve::Fois(d, v / n);
                        e.cap = std::atan2(-d.x, d.y);
                    }
                }
            }
            e.pos = ve::Plus(e.pos, ve::Fois(e.vit, s));
        }
    }
};
Monde* g_m = nullptr;
std::uint64_t g_nom = 0;
std::vector<std::uint64_t> g_cases;
alignas(16) std::uint64_t g_rendu[4];

using Fait = void (*)(Monde&, const std::uint64_t*, std::uint64_t*);
Etre* E(Monde& m, const std::uint64_t* a) { return m.Lui({a[0], a[1]}); }
V3 Vec(const std::uint64_t* a) { return {shvi_u2f(a[0]), shvi_u2f(a[0] >> 32), shvi_u2f(a[1])}; }
void Rend(std::uint64_t* r, const V3& v) { r[0] = shvi_f2u(v.x) | shvi_f2u(v.y) << 32; r[1] = shvi_f2u(v.z); }
void Rend(std::uint64_t* r, const Ref& v) { r[0] = v.lo; r[1] = v.hi; }
template <class T> T& A(const std::uint64_t* a) { return *reinterpret_cast<T*>(static_cast<std::uintptr_t>(a[0])); }
// Un ordre a pied, ou un deplacement, donne a quelqu'un qui est en voiture : dans le vrai jeu, il en sort.
void APied(Monde& m, const std::uint64_t* a, const char* quoi) {
    Etre* e = E(m, a);
    if (!e || !e->dans) return;
    m.Faute(std::string(quoi) + (a[0] == Monde::moi ? " : le joueur est assis" : " : un autre joueur est assis"));
    e->dans = 0;
}
void Bouge(Monde& m, const std::uint64_t* a) {  // la voiture que je conduis, ou un taxi : personne ne la deplace a ma place
    if (Etre* e = E(m, a); e && e->voiture && m.DuJeu(m.Assis(a[0], ve::kVolant))) ++m.maVoiture;
}
float Allant(const Etre& e) { return e.dans || e.mort ? 0.0f : ve::Long(e.vit); }

const std::unordered_map<std::uint64_t, Fait>& Fonctions() {
    static const std::unordered_map<std::uint64_t, Fait> f = [] {
        std::unordered_map<std::uint64_t, Fait> t;
        const auto n = [&t](const char* nom, Fait q) { t[shvi::sdk::EngineHash(nom)] = q; };
        const Fait rien = [](Monde&, const std::uint64_t*, std::uint64_t*) {};
        // tout le monde
        n("DOES_ENTITY_EXIST", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { r[0] = E(m, a) != nullptr; });
        n("IS_ENTITY_VISIBLE", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (auto* e=E(m,a)) r[0]=e->visible; });
        n("GET_ENTITY_ALPHA", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (auto* e=E(m,a)) r[0]=e->alpha; });
        n("SET_ENTITY_VISIBLE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (auto* e=E(m,a)) e->visible=a[2]!=0; });
        n("RESET_ENTITY_ALPHA", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (auto* e=E(m,a)) e->alpha=255; });
        n("GET_ENTITY_COORDS", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) Rend(r, e->pos); });
        n("GET_ENTITY_HEADING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = shvi_f2u(std::remainder(e->cap, 6.2831853f)); });
        n("GET_ENTITY_ROTATION", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) Rend(r, V3{0, 0, std::remainder(e->cap, 6.2831853f)}); });
        n("GET_ENTITY_FORWARD_VECTOR", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) Rend(r, V3{-std::sin(e->cap), std::cos(e->cap), 0}); });
        n("GET_ENTITY_SPEED_VECTOR", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) Rend(r, e->vit); });
        n("GET_ENTITY_MODEL", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = e->modele; });
        n("GET_ENTITY_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = static_cast<std::uint64_t>(e->sante); });
        n("GET_ENTITY_MAX_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = static_cast<std::uint64_t>(e->plein); });
        n("GET_ENTITY_CAN_BE_DAMAGED", [](Monde&, const std::uint64_t*, std::uint64_t* r) { r[0] = 1; });
        n("SET_ENTITY_INVINCIBLE", [](Monde& m, const std::uint64_t*, std::uint64_t*) { m.Faute("quelqu'un est rendu invincible"); });
        n("SET_ENTITY_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            Etre* e = E(m, a);
            if (!e) return;
            e->sante = std::clamp(static_cast<int>(a[2]), 0, e->plein);
            if (a[3]) e->par = a[3];
            m.blessures += a[0] == Monde::moi;
            if (!e->sante) { e->mort = true; e->va = false; }
        });
        n("SET_PED_MAX_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Etre* e = E(m, a)) e->plein = static_cast<int>(a[2]); });
        n("RESURRECT_PED", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Etre* e = E(m, a)) { e->mort = false; e->sante = 100; } });
        n("HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = e->par && e->par == a[2]; });
        n("CLEAR_ENTITY_LAST_DAMAGE_ENTITY", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Etre* e = E(m, a)) e->par = 0; });
        n("SET_ENTITY_COORDS_NO_OFFSET", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            APied(m, a, "deplace");
            Bouge(m, a);
            if (a[0] == Monde::moi) m.Faute("le joueur est deplace");
            Etre* e = E(m, a);
            if (!e) return;
            if (m.Moi().dans == a[0] && ve::Long(ve::Moins(Vec(a + 2), e->pos)) > 100) m.Faute("le joueur est emporte a plus de cent metres");
            e->pos = Vec(a + 2), e->va = false;
        });
        n("SET_ENTITY_HEADING", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { Bouge(m, a); if (Etre* e = E(m, a)) e->cap = shvi_u2f(a[2]); });
        // Lu dans le programme du jeu (0x3C25EB6, 0x2080950, 0x4E44170) : tourner une voiture la remet a la vitesse du sol, donc a zero.
        n("SET_ENTITY_ROTATION", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { Bouge(m, a); if (Etre* e = E(m, a)) { e->cap = Vec(a + 2).z; if (e->voiture) e->vit = {}; } });
        n("SET_ENTITY_VELOCITY", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            Bouge(m, a);
            Etre* e = E(m, a);
            if (!e) return;
            e->vit = Vec(a + 2), e->lanceA = m.ms;
            m.lancee = std::max(m.lancee, ve::Long(e->vit));
            if (ve::Long(e->vit) > kRoule * 1.3f + 9) m.Faute("une copie est lancee plus vite qu'aucune voiture ne roule");
        });
        n("SET_ENTITY_AS_MISSION_ENTITY", rien);
        // les personnages
        n("PLAYER_PED_ID", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { Rend(r, m.De(Monde::moi)); });
        n("GET_PLAYER_INDEX", rien);
        n("IS_PLAYER_FREE_AIMING", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { r[0] = m.vise; });
        n("IS_PED_DEAD_OR_DYING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = e->mort; });
        n("IS_PED_WALKING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = Allant(*e) > 0.2f && Allant(*e) < 2.5f; });
        n("IS_PED_RUNNING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = Allant(*e) >= 2.5f && Allant(*e) < 5.5f; });
        n("IS_PED_SPRINTING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = Allant(*e) >= 5.5f; });
        for (const char* q : {"IS_PED_JUMPING", "IS_PED_FALLING", "IS_PED_SWIMMING", "IS_PED_IN_MELEE_COMBAT", "IS_PED_RELOADING", "IS_PED_GETTING_INTO_A_VEHICLE", "IS_PED_JUMPING_OUT_OF_VEHICLE",
                              "SET_BLOCKING_OF_NON_TEMPORARY_EVENTS", "SET_PED_KEEP_TASK", "GET_PED_RELATIONSHIP_GROUP_HASH", "SET_PED_RELATIONSHIP_GROUP_HASH"})
            n(q, rien);
        n("HNH_GIVE_ITEM", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (!UneArme(a[2])) m.Faute("une arme que le jeu n'a pas est donnee"); });
        n("IS_WEAPON_VALID", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { r[0] = UneArme(a[0]); });
        n("IS_PED_SHOOTING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = e->tire; });
        n("GET_CURRENT_PED_WEAPON", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            Etre* e = E(m, a);
            if (e) A<std::uint32_t>(a + 2) = e->arme;
            r[0] = e != nullptr;
        });
        n("SET_CURRENT_PED_WEAPON", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            if (!UneArme(a[2])) m.Faute("une arme que le jeu n'a pas est prise en main");
            if (Etre* e = E(m, a)) e->arme = static_cast<std::uint32_t>(a[2]);
        });
        n("HAS_PED_GOT_WEAPON", [](Monde&, const std::uint64_t*, std::uint64_t* r) { r[0] = 1; });
        n("DELETE_PED", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            const Ref r = A<Ref>(a);
            const Etre* e = m.Lui(r);
            if (!e || e->voiture) return;
            if (!e->aNous) return m.Faute("un personnage du jeu est efface");
            m.Effacer(r.lo);
        });
        n("TASK_GO_TO_COORD_ANY_MEANS", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            APied(m, a, "marche");
            if (Etre* e = E(m, a)) { e->va = true; e->but = Vec(a + 2); e->allure = shvi_u2f(a[4]); }
        });
        n("TASK_GO_TO_COORD_WHILE_AIMING_AT_COORD", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            if (hnh_online::ModeStable()) m.Faute("ordre de visee sur une copie en mode stable");
            APied(m, a, "marche en visant");
            if (Etre* e = E(m, a)) { e->va = true; e->but = Vec(a + 2); e->allure = 1; }
        });
        n("TASK_STAND_STILL", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { APied(m, a, "arret"); if (Etre* e = E(m, a)) e->va = false; });
        n("TASK_TURN_PED_TO_FACE_COORD", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            APied(m, a, "demi-tour");
            if (Etre* e = E(m, a)) { const V3 d = ve::Moins(Vec(a + 2), e->pos); e->cap = std::atan2(-d.x, d.y); e->va = false; }
        });
        n("TASK_JUMP", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { APied(m, a, "saut"); });
        n("SET_PED_MOVE_RATE_OVERRIDE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Etre* e = E(m, a)) e->cadence = shvi_u2f(a[2]); });
        n("SET_PED_DESIRED_MOVE_BLEND_RATIO", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Etre* e = E(m, a)) e->allure = shvi_u2f(a[2]); });
        n("CLEAR_PED_TASKS_IMMEDIATELY", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            if (a[0] == Monde::moi) m.Faute("les gestes du joueur sont coupes");
            Etre* e = E(m, a);
            if (!e) return;
            e->va = false;
            e->sortA = 0;
            if (a[2]) e->dans = 0, e->siege = ve::kAucunSiege;  // lu dans le programme (0x1c97b40) : hors de sa voiture seulement si ce mot est vrai
        });
        // les modeles
        n("IS_MODEL_VALID", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { r[0] = Quoi(a[0]) != Sorte::kRien; });
        n("IS_MODEL_A_PED", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { r[0] = Quoi(a[0]) == Sorte::kPersonnage; });
        n("IS_MODEL_A_VEHICLE", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { r[0] = Quoi(a[0]) == Sorte::kVoiture; });
        n("REQUEST_MODEL", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            if (Quoi(a[0]) == Sorte::kRien) m.Faute("un modele que le jeu n'a pas est demande");
            ++m.modeles;
            m.charges.emplace(a[0], m.ms);
        });
        n("HAS_MODEL_LOADED", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { const auto it = m.charges.find(a[0]); r[0] = it != m.charges.end() && m.ms - it->second >= 60 && Quoi(a[0]) != Sorte::kRien; });
        n("SET_MODEL_AS_NO_LONGER_NEEDED", [](Monde& m, const std::uint64_t*, std::uint64_t*) { --m.modeles; });
        // les voitures
        n("DISABLE_CONTROL_ACTION", [](Monde& m,const std::uint64_t* a,std::uint64_t*) {
            if (a[0] || a[1]!=0xCEFD9220u || a[2] || m.Moi().dans) m.Faute("le menu a bloque autre chose que l'entree a pied");
            ++m.gardes;
        });
        n("IS_CONTROL_JUST_PRESSED", [](Monde& m,const std::uint64_t* a,std::uint64_t* r) {
            r[0]=(a[1]==ve::kActionMonter && std::exchange(m.manette,false));
        });
        n("GET_VEHICLE_PED_IS_ENTERING", [](Monde& m,const std::uint64_t* a,std::uint64_t* r) {
            if (const auto* e=E(m,a)) Rend(r,m.De(e->approche));
        });
        n("CLEAR_PED_TASKS", [](Monde& m,const std::uint64_t* a,std::uint64_t*) {
            if (auto* e=E(m,a)) {
                if (!e->approche || e->dans) return m.Faute("annulation hors entree");
                ++m.annulations; e->approche=0; e->entreA=0;
            }
        });
        n("TASK_ENTER_VEHICLE", [](Monde& m,const std::uint64_t* a,std::uint64_t*) {
            Etre *e=E(m,a), *v=E(m,a+2);
            const int s=static_cast<int>(a[5]);
            if (!e || !v || e->mort || v->mort || !v->voiture || e->dans || e->approche ||
                s<0 || s>=v->places || m.Assis(a[2],s) || a[4]<1000 || a[7]!=0 || shvi_u2f(a[6])!=1.0f)
                return m.Faute("ordre de montee invalide ou relance");
            if (a[0]==Monde::moi) ++m.animeMoi; else ++m.animeAutres;
            e->va=false; e->approche=a[2]; e->versSiege=s; e->entreA=m.ms+m.dureePorte;
        });
        n("GET_VEHICLE_PED_IS_USING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) Rend(r, m.De(e->dans)); });
        n("GET_PED_IN_VEHICLE_SEAT", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            const Etre* e = E(m, a);
            if (!e) return;
            if (static_cast<int>(a[2]) < ve::kVolant || static_cast<int>(a[2]) >= e->places) return m.Faute("un siege que cette voiture n'a pas est lu");
            Rend(r, m.De(m.Assis(a[0], static_cast<int>(a[2]))));
        });
        n("GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = static_cast<std::uint64_t>(e->places); });
        n("SET_PED_INTO_VEHICLE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            Etre *e = E(m, a), *v = E(m, a + 2);
            if (!e || !v || !v->voiture) return;
            if (e->mort) return m.Faute("un mort est assis");
            if (e->va) m.Faute("assis avec sa marche en cours");
            // lu (0x4c03030) : le siege est pris, ou cette voiture ne l'a pas ; le jeu ne fait rien
            if (const std::uint64_t la = m.Assis(a[2], static_cast<int>(a[4])); m.pasAssis || (la && la != a[0]) || static_cast<int>(a[4]) >= v->places) { ++m.refusees; return; }
            ++m.assises;
            m.Monter(a[0], a[2], static_cast<int>(a[4]));
        });
        n("TASK_LEAVE_ANY_VEHICLE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Etre* e = E(m, a); e && e->dans && !e->mort) e->sortA = m.ms + 600; });
        n("IS_ENTITY_DEAD", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = e->mort; });
        n("GET_VEHICLE_ENGINE_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = shvi_f2u(e->moteur); });
        n("GET_VEHICLE_BODY_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = shvi_f2u(e->caisse); });
        n("SET_VEHICLE_ENGINE_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            Etre* e = E(m, a);
            if (!e) return;
            e->moteur = shvi_u2f(a[2]);
            e->feuA = e->moteur > 0.05f ? 0 : m.ms + 3000;
        });
        n("SET_VEHICLE_BODY_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Etre* e = E(m, a)) e->caisse = shvi_u2f(a[2]); });
        n("GET_VEHICLE_ESTIMATED_MAX_SPEED", [](Monde&, const std::uint64_t*, std::uint64_t* r) { r[0] = shvi_f2u(kRoule); });
        for (const char* q : {"SET_VEHICLE_ENGINE_ON", "SET_VEHICLE_STEER_BIAS"}) n(q, rien);
        n("SET_ENTITY_NO_COLLISION_ENTITY", [](Monde& m,const std::uint64_t* a,std::uint64_t*) {
            Etre *p=E(m,a), *v=E(m,a+2);
            if (!p || !v || p==v || !v->voiture || a[4]!=1 || (p->voiture && (p->mort || v->mort)))
                return m.Faute("filtre de contact persistant ou invalide");
            if (p->voiture) ++m.contactsAutos;
            ++m.contactsFiltres;
        });
        n("EXPLODE_VEHICLE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (E(m, a)) m.Exploser(a[0]); });
        n("DELETE_VEHICLE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            const Ref r = A<Ref>(a);
            const Etre* e = m.Lui(r);
            if (!e || !e->voiture) return;
            if (!e->aNous) return m.Faute("une voiture du jeu est effacee");
            if (m.Moi().dans == r.lo) m.Faute("la voiture est effacee sous le joueur");
            m.Effacer(r.lo);
        });
        n("SET_VEHICLE_AS_NO_LONGER_NEEDED", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Etre* e = m.Lui(A<Ref>(a))) { e->rendue=true; e->rendueA=m.ms; } });
        // la camera, les tirs, le ciel
        n("GET_GAMEPLAY_CAM_COORD", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { Rend(r, m.Moi().pos); });
        n("GET_GAMEPLAY_CAM_ROT", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { Rend(r, V3{0, 0, m.Moi().cap}); });
        n("SHOOT_SINGLE_BULLET_BETWEEN_COORDS", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            ++m.balles;
            if (a[4]) m.Faute("une balle montree blesse");
            if (a[6] == kRoquettes) m.Faute("une roquette montree explose pour de vrai");
        });
        n("GET_WEAPONTYPE_GROUP", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { r[0] = a[0] == kPistolet ? 0x18D5FA97u : a[0] == kRoquettes ? 0xA27A4F9Fu : 0xA00FC1E4u; });
        n("GET_CURR_WEATHER_STATE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { for (int k : {0, 1}) A<std::uint32_t>(a + k) = m.temps; });
        n("SET_WEATHER_TYPE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            if (!UnCiel(a[0])) m.Faute("un ciel que le jeu n'a pas est demande");
            m.temps = static_cast<std::uint32_t>(a[0]);
        });
        n("CLEAR_OVERRIDE_WEATHER", [](Monde& m, const std::uint64_t*, std::uint64_t*) { m.temps = m.leSien; });
        n("CLEAR_WEATHER_TYPE_PERSIST", rien);
        n("GET_CLOCK_HOURS", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { r[0] = static_cast<std::uint64_t>(m.heure) / 3600; });
        n("GET_CLOCK_MINUTES", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { r[0] = static_cast<std::uint64_t>(m.heure) / 60 % 60; });
        n("GET_CLOCK_SECONDS", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { r[0] = static_cast<std::uint64_t>(m.heure) % 60; });
        // la carte et la police
        n("BLIP_ADD_FOR_COORDS", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            if (a[0] != 0x1857A152u) m.Faute("un repere d'un style que le jeu n'a pas");
            if (m.reperes.size() >= 8) m.Faute("trop de reperes sur la carte");
            m.reperes.insert(++m.repere);
            r[0] = m.repere;
        });
#if defined(HNH_ESSAI_CARTE)
        n("SET_BLIP_COORDS", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            if (!m.reperes.count(static_cast<std::uint32_t>(a[0]))) m.Faute("repere de joueur perime");
        });
#endif
        n("DOES_BLIP_EXIST", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { r[0] = m.reperes.count(static_cast<std::uint32_t>(a[0])); });
        n("REMOVE_BLIP", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            if (!m.reperes.erase(static_cast<std::uint32_t>(A<std::uint64_t>(a)))) m.Faute("un repere retire deux fois");
            A<std::uint64_t>(a) = 0;
        });
        n("IS_WAYPOINT_ACTIVE", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { r[0] = m.pointe; });
        n("_GET_WAYPOINT_COORDS", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { Rend(r, m.point); });
        n("GET_PLAYER_WANTED_LEVEL", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { r[0] = static_cast<std::uint64_t>(m.etoiles); });
        n("CLEAR_PLAYER_WANTED_LEVEL", [](Monde& m, const std::uint64_t*, std::uint64_t*) { m.etoiles = 0; });
        n("VI_RAISE_PLAYER_WANTED_LEVEL", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { m.etoiles = std::max(m.etoiles, static_cast<int>(a[2])); });  // elle ne descend jamais
        n("SET_CLOCK_TIME", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { m.heure = static_cast<float>(a[0] * 3600 + a[1] * 60 + a[2]); });
        return t;
    }();
    return f;
}

shvi_api Interface() {
    shvi_api a{};
    a.size = sizeof(a);
    a.abi_major = SHVI_ABI_MAJOR;
    a.abi_minor = SHVI_ABI_MINOR;
    a.log = [](const char* l) { g_m->journal.emplace_back(l); };
    a.native_init = [](std::uint64_t h) { g_nom = h; g_cases.clear(); };
    a.native_push64 = [](std::uint64_t v) { g_cases.push_back(v); };
    a.native_call = []() -> std::uint64_t* {
        std::memset(g_rendu, 0, sizeof(g_rendu));
        ++g_m->appels;
        g_cases.resize(24);
        const auto it = Fonctions().find(g_nom);
        if (it == Fonctions().end()) g_m->Faute("une fonction que personne n'a prevue");
        else it->second(*g_m, g_cases.data(), g_rendu);
        return g_rendu;
    };
    a.native_exists = [](std::uint64_t h) { return Fonctions().count(h) && h != g_m->absente ? 1 : 0; };
    a.script_wait = [](std::uint32_t) {};
    a.world_get_all = [](std::uint32_t sorte, shvi_entity_ref* la, int max) {
        int n = 0;
        for (const auto& [id, e] : g_m->etres)
            if (e.voiture == (sorte == SHVI_ENTITY_VEHICLE)) {
                if (n < max) la[n] = g_m->De(id);
                ++n;
            }
        return n;
    };
    a.script_function_call = [](std::uint32_t programme, std::uint32_t ou, const std::uint64_t* c, std::uint32_t n, std::uint64_t* rendu, std::uint32_t) -> int {
        ++g_m->appels;
        if (programme != 0x48391B87u || n != 13 || (ou != 0x18247u && ou != 0xFFFFFF01u)) {
            g_m->Faute("une fonction de script inconnue");
            return -1;
        }
        if (Quoi(c[0]) != (ou == 0x18247u ? Sorte::kPersonnage : Sorte::kVoiture)) {
            g_m->Faute(ou == 0x18247u ? "un personnage nait d'un modele qui n'en est pas un : le jeu s'arrete" : "une voiture nait d'un modele qui n'en est pas une : le jeu s'arrete");
            return -1;
        }
        if (g_m->refuse > 0) return --g_m->refuse, -1;
        Tache& t = g_m->taches.emplace_back();
        t.voiture = ou == 0xFFFFFF01u;
        t.modele = c[0];
        t.pos = Vec(c + (t.voiture ? 4 : 1));
        t.cap = shvi_u2f(c[t.voiture ? 6 : 3]);
        t.pretA = g_m->ms + g_m->creation;
        rendu[0] = reinterpret_cast<std::uintptr_t>(t.mots);
        return SHVI_OK;
    };
    a.script_object_pin = [](std::uint64_t objet, std::uint64_t* epingle) -> int {
        for (std::size_t k = 0; k < g_m->taches.size(); ++k)
            if (reinterpret_cast<std::uintptr_t>(g_m->taches[k].mots) == objet) {
                g_m->taches[k].tenue = true;
                ++g_m->epingles;
                *epingle = k + 1;
                return SHVI_OK;
            }
        g_m->Faute("on epingle ce qui n'est pas une tache");
        return -1;
    };
    a.script_object_unpin = [](std::uint64_t epingle) -> int {
        if (!epingle || epingle > g_m->taches.size() || !g_m->taches[epingle - 1].tenue) {
            g_m->Faute("une epingle retiree deux fois");
            return -1;
        }
        g_m->taches[epingle - 1].tenue = false;
        --g_m->epingles;
        return SHVI_OK;
    };
    return a;
}

// ================================================================== la fausse bibliotheque du reseau : les regles du noyau, 40 ms de trajet
// L'hote relaie et verifie. Les etats arrivent parfois dans le desordre, ou pas du tout ; les evenements arrivent toujours, une fois, dans l'ordre.
template <class T> struct Dit { std::uint32_t quand = 0; T quoi{}; };
struct Siege { std::uint32_t vehicule = 0; int siege = 0; };
struct Voiture { std::deque<Dit<HnhVehicule>> dits; std::uint32_t maj = 0, repos = 0; };
struct Poste {
    bool ouvert = false, coupe = false, connu = false;  // connu : l'hote m'a donne ma place
    std::uint32_t phase = HNH_COUPE, presents = 0, fois = 0, jetonsA = 0, degatsA = 0;
    std::array<Siege, kPcs> assis{};
    std::array<std::deque<Dit<HnhEtat>>, kPcs> etats;
    std::map<std::uint32_t, Voiture> voitures;
    std::map<std::uint32_t, Dit<HnhVehicule>> miennes;
    std::deque<HnhEvenement> file;
    std::string raison;  // ce que dit `statut` ; quitter l'efface, comme le vrai
    double jetons = 400, degats = 2000;
};
struct Cable {
    static constexpr std::uint32_t kTrajet = 40;
    std::uint32_t ms = 1000;                                                      // l'heure vraie, que personne ne lit
    const std::array<std::uint32_t, kPcs> decalage{50000, 123456789, 0xFFFFFFFFu - 30000, 77};  // l'horloge de chaque PC ; celle du troisieme repasse par zero
    std::array<Poste, kPcs> p;
    std::multimap<std::uint32_t, std::function<void()>> route;
    std::array<HnhEvenement, 3> monde{};                                          // derniers meteo, heure et mission : redits a qui arrive
    std::map<std::int32_t, int> refus;                                            // chaque refus d'un evenement, par nombre
    std::map<std::uint32_t, int> passes;                                          // chaque evenement accepte par l'hote, par sorte
    std::uint32_t hasard = 1;
    int mauvais = 0;                                                              // etats hors bornes

    std::uint32_t De(std::uint32_t n) { hasard = hasard * 1664525u + 1013904223u; return (hasard >> 8) % n; }
    void Dans(std::uint32_t delai, std::function<void()> f) { route.emplace(ms + delai, std::move(f)); }
    // Vers un PC ; le message se perd si sa liaison a change entre-temps.
    template <class F> void Vers(int k, F f, std::uint32_t retard = 0) {
        const std::uint32_t fois = p[k].fois;
        Dans(kTrajet + retard, [this, k, fois, f] { if (p[k].ouvert && !p[k].coupe && p[k].fois == fois) f(p[k]); });
    }
    void Avance() {
        ++ms;
        while (!route.empty() && route.begin()->first <= ms) {
            const auto f = std::move(route.begin()->second);
            route.erase(route.begin());
            f();
        }
        if (ms % 50 == 0 && p[0].connu) Reposer();
    }

    static bool La(const Poste& q, std::uint32_t k) { return k < HNH_JOUEURS && (q.presents >> k & 1u); }
    static HnhEvenement Mouvement(std::uint32_t sorte, std::uint32_t k) { HnhEvenement e{}; e.sorte = sorte; e.de = e.numero = k; e.vers = kTous; return e; }
    // Le mot d'un siege, relu ici avec les regles de sieges.rs, pas avec celles du menu.
    struct Mot { bool bon = false, reponse = false, accorde = false; int siege = 0; std::uint32_t joueur = 0; };
    static Mot Lire(std::uint64_t b) {
        Mot m{false, (b >> 24 & 1) != 0, (b >> 25 & 1) != 0, static_cast<int>(b & 0xFF) - 128, static_cast<std::uint32_t>(b >> 8 & 0xFF)};
        m.bon = b >> 26 == 0 && (m.siege == -100 || (m.siege >= -1 && m.siege < 15)) && m.joueur < HNH_JOUEURS && (b >> 16 & 0xFF) < 16;
        return m;
    }
    static int Conducteur(const Poste& q, std::uint32_t numero) {
        for (int k = 0; k < kPcs; ++k) if (q.assis[k].vehicule == numero && q.assis[k].siege == -1) return k;
        return -1;
    }
    static std::uint32_t Autorite(const Poste& q, std::uint32_t numero) { return static_cast<std::uint32_t>(std::max(0, Conducteur(q, numero))); }
    static void Asseoir(Poste& q, const HnhEvenement& e) {
        if (e.sorte == HNH_EV_DESCENDRE && e.vers == kTous) { q.assis[e.de] = {}; return; }
        const Mot m = Lire(e.b);
        if (e.sorte != HNH_EV_MONTER || e.de || !e.numero || e.numero > HNH_VEHICULES || !m.bon || !m.reponse || !m.accorde || m.siege < -1 || !La(q, m.joueur)) return;
        for (Siege& s : q.assis) if (s.vehicule == e.numero && s.siege == m.siege) s = {};
        q.assis[m.joueur] = {e.numero, m.siege};
    }

    // ---- arrivees et departs
    static void Presents(Poste& q, int moi, std::uint32_t presents) {
        for (std::uint32_t k = 0; k < HNH_JOUEURS; ++k) {
            if (static_cast<int>(k) == moi || (q.presents >> k & 1u) == (presents >> k & 1u)) continue;
            q.etats[k].clear();
            if (La(q, k)) q.assis[k] = {};
            q.presents ^= 1u << k;
            q.file.push_back(Mouvement(La(q, k) ? HNH_EV_ARRIVEE : HNH_EV_DEPART, k));
        }
    }
    void DirePresents(int sauf) {
        for (int k = 1; k < kPcs; ++k)
            if (k != sauf && La(p[0], static_cast<std::uint32_t>(k))) Vers(k, [k, presents = p[0].presents](Poste& q) { Presents(q, k, presents); });
    }
    void Arrivee(int k) {
        if (!p[0].connu) return;
        if (La(p[0], static_cast<std::uint32_t>(k))) Depart(k);
        Poste& h = p[0];
        h.presents |= 1u << k;
        h.etats[static_cast<std::size_t>(k)].clear();
        h.assis[static_cast<std::size_t>(k)] = {};
        h.file.push_back(Mouvement(HNH_EV_ARRIVEE, static_cast<std::uint32_t>(k)));
        Vers(k, [k, presents = h.presents, assis = h.assis, dits = monde](Poste& q) {
            q.connu = true;
            q.phase = HNH_DEDANS;
            q.presents = 1u << k;
            q.assis = assis;
            q.file.push_back(Mouvement(HNH_EV_ARRIVEE, static_cast<std::uint32_t>(k)));  // moi : ce que mon jeu savait ne vaut plus rien
            Presents(q, k, presents);
            for (const HnhEvenement& e : dits) if (e.sorte) q.file.push_back(e);
        });
        DirePresents(k);
    }
    void Depart(int k) {
        Poste& h = p[0];
        if (!La(h, static_cast<std::uint32_t>(k))) return;
        h.presents &= ~(1u << k);
        h.etats[static_cast<std::size_t>(k)].clear();
        h.assis[static_cast<std::size_t>(k)] = {};
        h.file.push_back(Mouvement(HNH_EV_DEPART, static_cast<std::uint32_t>(k)));
        DirePresents(k);
    }
    // Une coupure longue : l'hote l'oublie, son PC garde la partie ouverte, puis il est relie de nouveau.
    void Couper(int k, std::uint32_t duree) {
        p[k].coupe = true;
        Dans(4000, [this, k] { Depart(k); });
        Dans(4000, [this, k] { Poste& q = p[k]; Presents(q, k, 1u << k); q.connu = false; q.phase = HNH_REJOINT; q.voitures.clear(); q.assis = {}; });
        Dans(duree, [this, k] { p[k].coupe = false; ++p[k].fois; Arrivee(k); });
    }

    // ---- ce que le jeu appelle
    std::int32_t Heberger(int k) {
        if (k) return -4;
        const std::uint32_t fois = p[0].fois + 1;
        p[0] = Poste{};
        p[0].fois = fois;
        p[0].ouvert = true;
        p[0].phase = HNH_OUVRE;
        Dans(200, [this] { p[0].connu = true; p[0].presents = 1; p[0].phase = HNH_HOTE; });
        return 0;
    }
    std::int32_t Rejoindre(int k, const std::string& code) {
        if (code != "HNH1-QUATRE") return p[k].raison = "Ce code est mal ecrit.", -2;
        const std::uint32_t fois = p[k].fois + 1;
        p[k] = Poste{};
        p[k].fois = fois;
        p[k].ouvert = true;
        p[k].phase = HNH_REJOINT;
        Dans(250, [this, k, fois] { if (p[k].ouvert && p[k].fois == fois) Arrivee(k); });
        return 0;
    }
    void Quitter(int k) {
        if (!p[k].ouvert) return;
        const std::uint32_t fois = p[k].fois;
        p[k] = Poste{};
        p[k].fois = fois + 1;
        if (k) Dans(kTrajet, [this, k] { Depart(k); });
        else for (int j = 1; j < kPcs; ++j) Vers(j, [](Poste& q) { q.phase = HNH_PERDU; q.raison = "L'hote a ferme la partie."; });
    }
    static bool Borne(const float* v, int n, float max) {
        for (int k = 0; k < n; ++k) if (!std::isfinite(v[k]) || std::fabs(v[k]) > max) return false;
        return true;
    }
    void EnvoyerEtat(int k, HnhEtat e) {
        Poste& m = p[k];
        if (!Borne(e.pos, 3, 50000) || !Borne(e.vitesse, 3, 500) || !Borne(&e.cap, 1, 100000) || !Borne(e.vise, 3, 50000) || e.sante > 1000 || e.armure > 1000 || e.siege < -1 || e.siege > 15) { ++mauvais; return; }
        if (!m.connu) return;
        if (k == 0) return Relayer(0, ms, e);
        if (m.coupe || De(100) < 2) return;  // deux sur cent se perdent
        Dans(kTrajet + De(12), [this, k, vu = ms, e, fois = m.fois] { if (p[k].fois == fois && La(p[0], static_cast<std::uint32_t>(k))) Relayer(k, vu, e); });
    }
    static bool Ranger(Poste& q, int de, std::uint32_t vu, const HnhEtat& e) {
        auto& d = q.etats[static_cast<std::size_t>(de)];
        if (!d.empty() && static_cast<std::int32_t>(vu - d.back().quand) <= 0) return false;  // arrive apres un plus neuf
        d.push_back({vu, e});
        if (d.size() > 40) d.pop_front();
        return true;
    }
    void Relayer(int de, std::uint32_t vu, HnhEtat e) {
        const Siege s = p[0].assis[static_cast<std::size_t>(de)];  // `vehicule` et `siege` viennent de la table de l'hote, jamais du jeu
        e.vehicule = s.vehicule;
        e.siege = s.siege;
        if (de && !Ranger(p[0], de, vu, e)) return;
        for (int j = 1; j < kPcs; ++j)
            if (j != de && La(p[0], static_cast<std::uint32_t>(j)) && De(100) >= 2) Vers(j, [de, vu, e](Poste& q) { if (La(q, static_cast<std::uint32_t>(de))) Ranger(q, de, vu, e); }, De(12));
    }
    // Comme lissage.rs : un peu en arriere, entre les deux etats qui encadrent cet instant. Apres le dernier : 250 ms de prolongation, puis
    // immobile, puis plus rien au bout d'une seconde. Une teleportation ne s'etale pas.
    static std::uint32_t Retard(int k, std::uint32_t de) { return k && de ? 145 : 100; }  // d'un invite a un autre, deux trajets
    template <class T, class F> static bool Lisser(const std::deque<Dit<T>>& d, std::uint32_t quand, T* rendu, F&& entre) {
        if (d.empty()) return false;
        std::size_t k = d.size() - 1;
        while (k && static_cast<std::int32_t>(d[k].quand - quand) > 0) --k;
        *rendu = d[k].quoi;
        const std::int32_t depuis = static_cast<std::int32_t>(quand - d[k].quand);
        if (depuis <= 0) return true;  // il vient d'arriver : le plus ancien
        if (k + 1 < d.size()) {
            const T& b = d[k + 1].quoi;
            const auto duree = static_cast<float>(d[k + 1].quand - d[k].quand);
            if (duree > 1000) return false;
            if (ve::Long(ve::Moins(ve::De(b.pos), ve::De(rendu->pos))) <= 10 + 0.2f * duree) entre(*rendu, b, static_cast<float>(depuis) / duree);
            return true;
        }
        if (depuis > 1000) return false;
        for (int i = 0; i < 3; ++i) rendu->pos[i] += rendu->vitesse[i] * static_cast<float>(std::min(depuis, 250)) / 1000.0f;
        if (depuis > 250) {
            for (float& v : rendu->vitesse) v = 0;
            if constexpr (std::is_same_v<T, HnhVehicule>) for (float& v : rendu->rotation) v = 0;
        }
        return true;
    }
    static void Milieu(float* a, const float* b, int n, float t) { for (int k = 0; k < n; ++k) a[k] += (b[k] - a[k]) * t; }
    std::int32_t LireEtat(int k, std::uint32_t place, HnhEtat* e) {
        const Poste& m = p[k];
        if (!m.connu || static_cast<int>(place) == k || !La(m, place)) return 0;
        const std::uint32_t quand = ms - Retard(k, place);
        if (!Lisser<HnhEtat>(m.etats[place], quand, e, [](HnhEtat& a, const HnhEtat& b, float t) {
                Milieu(a.pos, b.pos, 3, t);
                Milieu(a.vitesse, b.vitesse, 3, t);
                a.cap += std::remainder(b.cap - a.cap, 360.0f) * t;
            })) return 0;
        e->temps_ms = quand + decalage[static_cast<std::size_t>(k)];  // a l'horloge de celui qui lit
        return 1;
    }
    void EnvoyerVehicule(int k, const HnhVehicule& v) {
        Poste& m = p[k];
        const float commandes[] = {v.volant, v.gaz, v.frein};
        const float norme = std::sqrt(v.orientation[0] * v.orientation[0] + v.orientation[1] * v.orientation[1] + v.orientation[2] * v.orientation[2] + v.orientation[3] * v.orientation[3]);
        if (!v.numero || !Borne(v.pos, 3, 50000) || !Borne(v.vitesse, 3, 500) || !Borne(v.rotation, 3, 200) || !Borne(commandes, 3, 1.001f) || !(norme >= 0.5f && norme <= 2.0f) || v.moteur > 1000 || v.caisse > 1000) { ++mauvais; return; }
        if (!m.connu) return;
        m.miennes[v.numero] = {ms, v};
        if (Autorite(m, v.numero) != static_cast<std::uint32_t>(k)) return;
        if (k == 0) return Deposer(0, ms, v);
        if (m.coupe || De(100) < 2) return;
        Dans(kTrajet + De(12), [this, k, vu = ms, v, fois = m.fois] { if (p[k].fois == fois) Deposer(k, vu, v); });
    }
    static bool Ranger(Poste& q, std::uint32_t maintenant, std::uint32_t vu, const HnhVehicule& v) {
        if (!q.voitures.count(v.numero) && q.voitures.size() >= HNH_VEHICULES) return false;
        Voiture& f = q.voitures[v.numero];
        if (!f.dits.empty() && static_cast<std::int32_t>(vu - f.dits.back().quand) <= 0) return false;
        f.dits.push_back({vu, v});
        if (f.dits.size() > 40) f.dits.pop_front();
        f.maj = maintenant;
        f.repos = maintenant + 300;
        return true;
    }
    void Deposer(int de, std::uint32_t vu, HnhVehicule v) {
        if (Autorite(p[0], v.numero) != static_cast<std::uint32_t>(de)) return;  // seul celui qui fait foi est ecoute
        v.fait_foi = static_cast<std::uint32_t>(de);
        if (!Ranger(p[0], ms, vu, v)) return;
        for (int j = 1; j < kPcs; ++j)
            if (j != de && La(p[0], static_cast<std::uint32_t>(j)) && De(100) >= 2) Vers(j, [this, vu, v](Poste& q) { Ranger(q, ms, vu, v); }, De(12));
    }
    void Reposer() {  // l'hote : une voiture sans conducteur, et que son jeu ne decrit pas, reste la pour tout le monde
        for (auto& [n, f] : p[0].voitures) {
            if (static_cast<std::int32_t>(ms - f.repos) < 0 || f.dits.empty() || Conducteur(p[0], n) >= 0) continue;
            HnhVehicule v = f.dits.back().quoi;
            for (float* x : {v.vitesse, v.rotation}) x[0] = x[1] = x[2] = 0;
            v.volant = v.gaz = 0;
            Deposer(0, ms, v);
            f.repos = ms + 200;
        }
        for (int j = 1; j < kPcs; ++j)
            for (auto it = p[j].voitures.begin(); it != p[j].voitures.end();) it = ms - it->second.maj > 5000 ? p[j].voitures.erase(it) : std::next(it);
    }
    std::int32_t LireVehicules(int k, HnhVehicule* la, std::uint32_t max) {
        const Poste& m = p[k];
        if (!m.connu) return 0;
        std::uint32_t n = 0;
        for (const auto& [numero, f] : m.voitures) {
            if (n >= max) break;
            const std::uint32_t foi = Autorite(m, numero);
            const auto mienne = m.miennes.find(numero);
            std::uint32_t quand = ms - Retard(k, foi);
            HnhVehicule v{};
            if (foi == static_cast<std::uint32_t>(k) && mienne != m.miennes.end() && ms - mienne->second.quand < 1000) { v = mienne->second.quoi; quand = mienne->second.quand; }
            else if (!Lisser<HnhVehicule>(f.dits, quand, &v, [](HnhVehicule& a, const HnhVehicule& b, float t) {
                         Milieu(a.pos, b.pos, 3, t);
                         Milieu(a.vitesse, b.vitesse, 3, t);
                         Milieu(a.rotation, b.rotation, 3, t);
                         float s = 0;
                         for (int i = 0; i < 4; ++i) s += a.orientation[i] * b.orientation[i];
                         for (int i = 0; i < 4; ++i) a.orientation[i] += ((s < 0 ? -b.orientation[i] : b.orientation[i]) - a.orientation[i]) * t;
                     })) continue;
            v.fait_foi = foi;
            v.temps_ms = quand + decalage[static_cast<std::size_t>(k)];
            la[n++] = v;
        }
        return static_cast<std::int32_t>(n);
    }

    // ---- evenements : 0, ou les nombres negatifs du noyau
    bool Prendre(double& jetons, std::uint32_t& a, double plein, double parSeconde, double combien) const {
        jetons = std::min(plein, jetons + (a ? (ms - a) * parSeconde / 1000.0 : 0.0));
        a = ms;
        return jetons >= combien && (jetons -= combien, true);
    }
    static std::int32_t Controler(const Poste& q, HnhEvenement& e) {
        if (e.sorte == HNH_EV_ARRIVEE || e.sorte == HNH_EV_DEPART) return -4;
        if ((e.sorte == HNH_EV_METEO || e.sorte == HNH_EV_HEURE) && e.de) return -4;
        if ((e.sorte == HNH_EV_MONTER || e.sorte == HNH_EV_MISSION) && e.de) e.vers = 0;
        if (e.vers == e.de || (e.vers != kTous && !La(q, e.vers))) return -5;
        const Mot m = Lire(e.b);
        if (m.bon && e.sorte == HNH_EV_MONTER && e.de && (m.reponse || m.accorde || m.joueur != e.de)) return -4;
        if (m.bon && e.sorte == HNH_EV_DESCENDRE && m.joueur != e.de) return -4;
        return 0;
    }
    std::int32_t Trancher(HnhEvenement e) {
        Poste& h = p[0];
        if (const std::int32_t r = Controler(h, e)) return r;
        if (e.sorte == HNH_EV_DEGATS) {
            const auto ou = [&](std::uint32_t k) -> const float* { return h.etats[k].empty() ? nullptr : h.etats[k].back().quoi.pos; };
            const float *a = e.de ? ou(e.de) : miens, *b = e.vers ? ou(e.vers) : miens;
            if (e.vers != kTous && (!a || !b || ve::Long(ve::Moins(ve::De(a), ve::De(b))) > (e.a >> 32 == 1 ? 30.0f : 600.0f))) return -6;
            if (!Prendre(p[e.de].degats, p[e.de].degatsA, 2000, 1000, e.force)) return -7;
        }
        Asseoir(h, e);
        if (!e.de && e.vers == kTous && e.sorte >= HNH_EV_METEO && e.sorte < HNH_EV_METEO + 3) monde[e.sorte - HNH_EV_METEO] = e;
        ++passes[e.sorte];
        for (std::uint32_t k = 0; k < HNH_JOUEURS; ++k) {
            if (k == e.de || (e.vers != kTous && e.vers != k) || !La(h, k)) continue;
            if (!k) h.file.push_back(e);
            else Vers(static_cast<int>(k), [e](Poste& q) { Asseoir(q, e); q.file.push_back(e); });
        }
        return 0;
    }
    std::int32_t EnvoyerEvenement(int k, HnhEvenement e) {
        Poste& m = p[k];
        std::int32_t r = 0;
        e.de = static_cast<std::uint32_t>(k);
        if (!m.connu) r = -1;
        else if (e.sorte < 1 || e.sorte > 13 || (e.vers != kTous && e.vers >= HNH_JOUEURS) || !Borne(e.pos, 3, 50000) || !std::isfinite(e.force) || e.force < 0 || e.force > 1000) r = -2;
        else if (!Prendre(m.jetons, m.jetonsA, 400, 200, 1)) r = -3;
        else if (!k) r = Trancher(e);
        else if (r = Controler(m, e); !r) {
            Asseoir(m, e);
            Dans(kTrajet, [this, e, fois = m.fois] { if (p[e.de].fois == fois && La(p[0], e.de)) Trancher(e); });
        }
        if (r) ++refus[r];
        return r;
    }
    float miens[3] = {};  // ou est l'hote : son etat ne passe par personne
};
Cable* g_c = nullptr;
int g_qui = 0;  // le PC dont c'est le tour

const std::map<std::string, void*>& Bibliotheque() {
    static const std::map<std::string, void*> f = {
        {"hnh_online_version", reinterpret_cast<void*>(+[]() -> std::uint32_t { return HNH_ONLINE_VERSION; })},
        {"hnh_online_heberger", reinterpret_cast<void*>(+[]() -> std::int32_t { return g_c->Heberger(g_qui); })},
        {"hnh_online_code", reinterpret_cast<void*>(+[](char* b, std::uint32_t n) -> std::int32_t { std::snprintf(b, n, "HNH1-QUATRE"); return 11; })},
        {"hnh_online_rejoindre", reinterpret_cast<void*>(+[](const char* c) -> std::int32_t { return g_c->Rejoindre(g_qui, c); })},
        {"hnh_online_quitter", reinterpret_cast<void*>(+[]() { g_c->Quitter(g_qui); })},
        {"hnh_online_phase", reinterpret_cast<void*>(+[]() -> std::uint32_t { return g_c->p[g_qui].phase; })},
        {"hnh_online_place", reinterpret_cast<void*>(+[]() -> std::uint32_t { return static_cast<std::uint32_t>(g_qui); })},
        {"hnh_online_presents", reinterpret_cast<void*>(+[]() -> std::uint32_t { return g_c->p[g_qui].presents; })},
        {"hnh_online_ping_ms", reinterpret_cast<void*>(+[](std::uint32_t) -> std::uint32_t { return 80; })},
        {"hnh_online_envoyer_etat", reinterpret_cast<void*>(+[](const HnhEtat* e) { if (!g_qui) std::memcpy(g_c->miens, e->pos, sizeof(g_c->miens)); g_c->EnvoyerEtat(g_qui, *e); })},
        {"hnh_online_envoyer_vehicule", reinterpret_cast<void*>(+[](const HnhVehicule* v) { g_c->EnvoyerVehicule(g_qui, *v); })},
        {"hnh_online_envoyer_evenement", reinterpret_cast<void*>(+[](const HnhEvenement* e) -> std::int32_t { return g_c->EnvoyerEvenement(g_qui, *e); })},
        {"hnh_online_lire_etat", reinterpret_cast<void*>(+[](std::uint32_t k, HnhEtat* e) -> std::int32_t { return g_c->LireEtat(g_qui, k, e); })},
        {"hnh_online_lire_vehicules", reinterpret_cast<void*>(+[](HnhVehicule* v, std::uint32_t n) -> std::int32_t { return g_c->LireVehicules(g_qui, v, n); })},
        {"hnh_online_evenement", reinterpret_cast<void*>(+[](HnhEvenement* e) -> std::int32_t {
             auto& file = g_c->p[g_qui].file;
             if (file.empty()) return 0;
             *e = file.front();
             file.pop_front();
             return 1;
         })},
        {"hnh_online_statut", reinterpret_cast<void*>(+[](char* b, std::uint32_t n, std::int32_t) -> std::int32_t { return std::snprintf(b, n, "%s", g_c->p[g_qui].raison.c_str()); })},
    };
    return f;
}

// ================================================================== quatre PC
struct Pc {
    Monde monde;
    hnh_online::Partie partie;
    pa::Tout pantins;
    ve::Memoire vehicules;
    co::Moteur<co::JeuReel> combat;
    std::uint32_t pas = 16, vu = 0, prochaine = 0;  // la duree d'une image, l'heure de la derniere, et de la suivante
    float marche = 0, tourne = 0;                   // ce que fait le joueur, a pied
    float roule = 0, vire = 0;                      // et au volant
    bool fenetre = false;                           // la fenetre du menu est ouverte
    bool charge = false, muet = false;              // une sauvegarde se charge : plus de personnage, ou plus un appel au menu
    std::uint32_t tu = 0;                           // le temps ou un tricheur a parle a sa place : son horloge tournait, son menu ne l'a pas lue
    std::size_t debut = 0;                          // combien d'etres avant la partie
};
struct Trace { std::uint32_t quand = 0; V3 pos; };

struct Soiree {
    Cable cable;
    std::array<std::unique_ptr<Pc>, kPcs> pc;
    std::array<std::deque<Trace>, kPcs> traces;     // ou chaque joueur etait vraiment
    std::array<bool, kPcs> seul{};                  // un personnage du jeu le conduit : pour les autres, il est au volant
    bool mesurer = false;
    float pireAPied = 0, pireAssis = 0;             // l'ecart au chemin du vrai joueur
    std::uint32_t pireRetard = 0;
    int images = 0;

    // Le temps d'un tour, la memoire des morceaux est celle de ce PC : dans la vraie vie, chacun a la sienne.
    struct Chez {
        Pc& p;
        Chez(Soiree& s, int k) : p(*s.pc[static_cast<std::size_t>(k)]) { Echanger(); g_m = &p.monde; g_c = &s.cable; g_qui = k; }
        ~Chez() { Echanger(); }
        Chez(const Chez&) = delete;
        Chez& operator=(const Chez&) = delete;
        void Echanger() { std::swap(pa::g, p.pantins); std::swap(ve::M(), p.vehicules); std::swap(co::moteur(), p.combat); }
    };

    Soiree() {
        const std::uint32_t pas[kPcs] = {16, 33, 22, 40};  // soixante images par seconde chez l'hote, vingt-cinq chez le dernier
        for (int k = 0; k < kPcs; ++k) {
            pc[k] = std::make_unique<Pc>();
            Pc& p = *pc[k];
            Monde& m = p.monde;
            m.sorte = 0x50u + static_cast<unsigned>(k);
            m.ms = cable.ms + cable.decalage[static_cast<std::size_t>(k)];
            m.heure = static_cast<float>(3600 * (12 - 3 * k));
            m.temps = m.leSien = 0xCF3A0F21u + static_cast<unsigned>(k) * 0x1111u;
            Peupler(k);
            p.pas = pas[k];
            p.vu = p.prochaine = cable.ms;
            p.partie.Brancher({[] { return true; }, [] { return true; }, [](const char* n) -> void* {
                                   const auto it = Bibliotheque().find(n);
                                   return it == Bibliotheque().end() ? nullptr : it->second;
                               }});
        }
    }
    Pc& P(int k) { return *pc[static_cast<std::size_t>(k)]; }
    void Peupler(int k) {  // un monde tout neuf
        Monde& m = P(k).monde;
        m.etres.clear();
        m.sorte += 0x100;  // les poignees d'avant ne valent plus rien
        m.Naitre(Monde::moi, false, kModeles[k], {100.0f + 3 * static_cast<float>(k), 90, 30});
        m.Naitre(10, true, kHistoire, {100, 100, 30}, 0.3f);  // garees au meme endroit dans les quatre mondes
        m.Naitre(11, true, kRouge, {140, 100, 30}, 1.2f);
        m.Naitre(12, true, kRouge, {142.4f, 100, 30}, 1.2f);  // la meme, juste a cote
        m.Naitre(20, false, kPassant, {120, 95, 30});
        m.Naitre(21, true, 0x77 + static_cast<unsigned>(k), {60, 60, 30});  // un passant et une voiture que personne d'autre n'a
        P(k).debut = m.etres.size();
    }
    Etre& Joueur(int k) { return P(k).monde.Moi(); }
    const hnh_online::Contexte& Vue(int k) { return P(k).partie.Ici(); }

    void Image(int k) {
        Pc& p = P(k);
        Monde& m = p.monde;
        const std::uint32_t dt = cable.ms - p.vu;
        p.vu = cable.ms;
        p.prochaine = cable.ms + p.pas + cable.De(5);  // aucune image ne dure exactement comme la precedente
        Etre& e = m.Moi();
        if (e.dans && e.siege == ve::kVolant && !e.mort) {
            Etre& v = m.etres[e.dans];
            v.lacet = p.vire;
            v.vit = {-std::sin(v.cap) * p.roule, std::cos(v.cap) * p.roule, 0};
        } else if (!e.dans) {
            if (!e.mort) e.cap += p.tourne * static_cast<float>(dt) / 1000.0f;
            e.vit = e.mort ? V3{} : V3{-std::sin(e.cap) * p.marche, std::cos(e.cap) * p.marche, 0};
        }
        m.Avance(dt);
        ++images;
        const Chez ici(*this, k);
        if (p.muet) return;
        if (p.partie.Active()) {
            p.partie.Clavier(p.fenetre ? nullptr : +[](int t) { return g_m->touches.count(t) != 0; });
            p.partie.Tour(p.charge ? Ref{} : m.De(Monde::moi), m.ms);
        } else if (p.partie.AFinir()) p.partie.Finir(m.ms);
        if (mesurer) Mesurer(k);
    }
    // De combien le personnage d'un autre s'ecarte du chemin qu'il a vraiment suivi, et avec quel retard.
    void Mesurer(int k) {
        for (int j = 0; j < kPcs; ++j) {
            Etre* e = j == k ? nullptr : P(k).monde.Lui(Vue(k).pantin[j]);
            if (!e || traces[static_cast<std::size_t>(j)].size() < 600) continue;
            float d = 1e9f;
            std::uint32_t retard = 0;
            for (const Trace& t : traces[static_cast<std::size_t>(j)])
                if (const float x = ve::Long(ve::Moins(t.pos, e->pos)); x < d - 0.01f) { d = x; retard = cable.ms - t.quand; }
            float& pire = e->dans ? pireAssis : pireAPied;
            pire = std::max(pire, d);
            if (ve::Long(e->vit) > 3) pireRetard = std::max(pireRetard, retard);
        }
    }
    void Passe(std::uint32_t duree) {
        for (std::uint32_t k = 0; k < duree; ++k) {
            cable.Avance();
            for (int j = 0; j < kPcs; ++j) if (cable.ms >= P(j).prochaine) Image(j);
            if (cable.ms % 5) continue;
            for (int j = 0; j < kPcs; ++j) {
                auto& t = traces[static_cast<std::size_t>(j)];
                t.push_back({cable.ms, Joueur(j).pos});
                if (t.size() > 600) t.pop_front();
            }
        }
    }
    // Jusqu'a ce que ce soit vrai ; faux : jamais arrive.
    template <class F> bool Jusque(std::uint32_t auPlus, F&& vrai) {
        for (std::uint32_t k = 0; k < auPlus; ++k) {
            if (vrai()) return true;
            Passe(1);
        }
        return vrai();
    }

    bool Heberger() { const Chez ici(*this, 0); return P(0).partie.Heberger(P(0).monde.ms); }
    bool Rejoindre(int k, const char* code = "HNH1-QUATRE") { const Chez ici(*this, k); return P(k).partie.Rejoindre(code, P(k).monde.ms); }
    void Quitter(int k) { const Chez ici(*this, k); P(k).partie.Quitter(); }
    void Blessures(bool oui) { const Chez ici(*this, 0); P(0).partie.Blessures(oui); }
    bool Permis(int k) { const Chez ici(*this, k); return P(k).partie.Blessures(); }
    void Appuyer(int k) { P(k).monde.touches.insert('G'); Passe(120); P(k).monde.touches.erase('G'); }
    void Poser(int k, const V3& ou) { Etre& e = Joueur(k); e.pos = ou; e.vit = {}; P(k).marche = 0; }
    // Mon joueur donne un coup au personnage d'un autre, chez lui.
    void Frapper(int k, int j, int combien) {
        Etre* e = P(k).monde.Lui(Vue(k).pantin[j]);
        CHECK(e != nullptr);
        if (!e) return;
        e->sante = std::max(0, e->sante - combien);
        e->par = Monde::moi;
        if (!e->sante) e->mort = true;
    }

    // Chaque PC montre-t-il la meme chose que les autres vivent ? `ou` : a quel moment de la soiree.
    bool Pareil(const char* ou, float aPied = 0.8f, float assis = 1.5f) {
        bool bon = true;
        for (int k = 0; k < kPcs; ++k)
            for (int j = 0; j < kPcs; ++j) {
                if (j == k || !P(k).partie.Dedans()) continue;
                const hnh_online::Contexte& c = Vue(k);
                Monde& m = P(k).monde;
                const Etre& vrai = Joueur(j);
                const Etre* e = m.Lui(c.pantin[j]);
                const bool la = P(j).partie.Dedans();
                const std::uint32_t n = la ? Vue(j).assis[j] : 0;
                const Ref v = c.vehicule[n];
                const int siege = seul[static_cast<std::size_t>(j)] ? ve::kVolant : vrai.siege;
                const std::uint64_t pris = n ? m.Assis(v.lo, siege) : 0;  // chez lui, un personnage de l'histoire est a cette place : l'ami est a cote
                const bool ailleurs = pris && pris != Monde::moi && m.DuJeu(pris);
                std::string faux;
                if (la != (e != nullptr)) faux = la ? "il manque" : "il est reste";
                else if (!la) continue;
                else if (e->modele != vrai.modele) faux = "ce n'est pas son personnage";
                else if (e->mort != vrai.mort) faux = vrai.mort ? "il est mort, et on le voit vivant" : "il est vivant, et on le voit mort";
                else if (vrai.dans && !n) faux = "sa voiture n'est pas partagee";
                else if (n && (!v.lo || !m.Lui(v))) faux = "sa voiture n'est pas la";
                else if (n && !vrai.mort && (e->dans != v.lo || (e->siege == siege) == ailleurs)) faux = "il n'est pas a sa place dans la voiture " + std::to_string(n) + " (siege " + std::to_string(e->siege) + " au lieu de " + std::to_string(siege) + ")";
                else if (n && m.Lui(v)->modele != P(j).monde.etres[vrai.dans].modele) faux = "ce n'est pas sa voiture";
                else if (!n && e->dans) faux = "il est a pied, et on le voit assis";
                else if (const float d = ve::Long(ve::Moins(e->pos, vrai.pos)); d > (n ? assis : aPied)) faux = "il est a " + std::to_string(d) + " m de sa place";
                if (faux.empty()) continue;
                bon = false;
                std::printf("  a quatre, %s : chez le joueur %d, le joueur %d : %s\n", ou, k + 1, j + 1, faux.c_str());
            }
        return bon;
    }
    bool Fautes(const char* ou) {
        bool bon = true;
        for (int k = 0; k < kPcs; ++k) {
            Monde& m = P(k).monde;
            for (const std::string& f : m.fautes) std::printf("  a quatre, %s : chez le joueur %d : %s\n", ou, k + 1, f.c_str());
            if (m.maVoiture) std::printf("  a quatre, %s : chez le joueur %d, la voiture qu'il conduit est deplacee %d fois\n", ou, k + 1, m.maVoiture);
            bon = bon && m.fautes.empty() && !m.maVoiture;
            m.fautes.clear();
            m.maVoiture = 0;
        }
        return bon;
    }
    // Tout est retire : le monde est celui d'avant la partie, a une voiture pres si le joueur est assis dedans.
    bool Propre(int k, const char* ou) {
        Pc& p = P(k);
        Monde& m = p.monde;
        std::size_t rendues = 0;
        for (const auto& [id, e] : m.etres) rendues += e.rendue;
        const bool bon = !p.partie.Active() && !p.partie.AFinir() && m.etres.size() == p.debut + rendues && !m.ANous(false) && !m.ANous(true) && !m.EnCours(false) && !m.EnCours(true) && !m.epingles && !m.modeles && m.temps == m.leSien;
        if (!bon)
            std::printf("  a quatre, %s : chez le joueur %d il reste %zu etres au lieu de %zu (personnages %d, voitures %d), %d epingles, %d modeles, ciel %s\n", ou, k + 1, m.etres.size(), p.debut + rendues, m.ANous(false), m.ANous(true),
                        m.epingles, m.modeles, m.temps == m.leSien ? "rendu" : "garde");
        return bon;
    }
};

// ================================================================== la soiree
// Ils arrivent l'un apres l'autre ; chacun voit les trois autres, une seule fois chacun, et ils suivent son chemin.
void SeVoir(Soiree& s) {
    s.P(1).monde.refuse = 5;  // le jeu refuse parfois une creation, selon le moment : elle est redemandee
    CHECK(s.Heberger());
    s.Passe(500);
    CHECK(!s.Rejoindre(1, "rien") && !s.P(1).partie.Active() && s.P(1).partie.Raison(false) == "Ce code est mal ecrit.");
    for (int k = 1; k < kPcs; ++k) {
        CHECK(s.Rejoindre(k));
        s.Passe(700);
    }
    s.Passe(3000);
    CHECK(s.Pareil("au debut") && s.Fautes("au debut"));
    const float allures[kPcs] = {1.5f, 4.0f, 7.0f, 1.5f}, virages[kPcs] = {0.2f, -0.3f, 0.25f, 0.0f};
    for (int k = 0; k < kPcs; ++k) s.P(k).marche = allures[k], s.P(k).tourne = virages[k];
    s.Passe(3000);
    s.mesurer = true;
    s.Passe(12000);
    s.mesurer = false;
    for (int k = 0; k < kPcs; ++k) s.P(k).marche = s.P(k).tourne = 0;
    s.Passe(2500);
    CHECK(s.Pareil("apres la marche") && s.Fautes("a pied"));
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.ANous(false) == 3 && s.P(k).monde.ANous(true) == 0 && s.P(k).monde.modeles == 0 && s.P(k).monde.epingles == 0);
    CHECK(s.pireAPied < 1.5f && s.pireRetard < 700);
}

// Un coup enleve la vie une seule fois, a celui qui le recoit, et a lui seul.
void Coups(Soiree& s) {
    const auto vie = [&s](int k) { return s.Joueur(k).sante; };
    s.Poser(0, {100, 80, 30}), s.Poser(1, {101.2f, 80, 30}), s.Poser(2, {106, 84, 30}), s.Poser(3, {101.2f, 78.8f, 30});
    // L'hôte change d'arme puis la range. Vérification sur les trois autres
    // mondes et sur les trois personnages locaux, sans modifier la durée du test.
    for(const auto mainHote:{kPistolet,kPoing}) {
        s.Joueur(0).arme=mainHote;
        s.Passe(1250);
        for(int k:{1,2,3}) {
            const Etre* hote=s.P(k).monde.Lui(s.Vue(k).pantin[0]);
            CHECK(hote && hote->arme==mainHote && s.Joueur(k).arme==kPoing);
        }
    }
    CHECK(s.Pareil("cote a cote"));
    s.Frapper(0, 1, 20);
    s.Passe(1500);
    CHECK(vie(1) == 180 && s.P(1).monde.blessures == 1 && s.cable.passes[HNH_EV_DEGATS] == 1 && s.cable.passes[HNH_EV_COUP] == 1);
    CHECK(vie(0) == 200 && vie(2) == 200 && vie(3) == 200);
    for (int k : {0, 2, 3}) {  // la reserve de son personnage est rendue : il n'est ni mort, ni invincible, ni use
        const Etre* e = s.P(k).monde.Lui(s.Vue(k).pantin[1]);
        CHECK(e && e->sante == 2000 && e->plein == 2000 && !e->mort);
    }
    for (int n = 0; n < 5; ++n) s.Frapper(0, 1, 10), s.Passe(40);  // cinq coups de suite, dix de vie chacun
    s.Passe(1000);
    CHECK(vie(1) == 130 && s.P(1).monde.blessures == 6);
    s.Frapper(3, 1, 30);  // d'un invite a un autre : l'hote ne fait que passer le message
    s.Passe(1000);
    CHECK(vie(1) == 100 && vie(0) == 200 && s.P(0).monde.blessures == 0);
    // la case de l'hote vaut pour tous
    s.Blessures(false);
    s.Passe(800);
    for (int k = 0; k < kPcs; ++k) CHECK(!s.Permis(k));
    s.Frapper(0, 1, 20), s.Frapper(1, 0, 20), s.Frapper(3, 1, 20);
    s.Passe(1000);
    CHECK(vie(1) == 100 && vie(0) == 200 && s.cable.passes[HNH_EV_DEGATS] == 7);
    s.Blessures(true);
    s.Passe(800);
    CHECK(s.Permis(1) && s.Permis(3));
    // des coups de feu : les trois autres les voient, personne n'est blesse
    Etre& tireur = s.Joueur(3);
    tireur.arme = kPistolet;
    s.Passe(2500);
    tireur.tire = true;
    s.Passe(1000);
    tireur.tire = false;
    s.Passe(500);
    for (int k : {0, 1, 2}) {
        const int effets=s.P(k).monde.balles;
        CHECK(hnh_online::ModeStable() ? effets==0 : (effets>=6 && effets<=12));
    }
    CHECK(s.P(3).monde.balles == 0 && vie(0) == 200 && vie(1) == 100 && vie(2) == 200);
    // des roquettes : on le voit avec son arme, mais aucune ne part une seconde fois ici
    const std::array<int, 3> avant{s.P(0).monde.balles, s.P(1).monde.balles, s.P(2).monde.balles};
    tireur.arme = kRoquettes;
    s.Passe(2500);
    tireur.tire = true;
    s.Passe(1000);
    tireur.tire = false;
    s.Passe(500);
    for (int k : {0, 1, 2}) {
        const Etre* lui = s.P(k).monde.Lui(s.Vue(k).pantin[3]);
        CHECK(lui && lui->arme == kRoquettes && s.P(k).monde.balles == avant[static_cast<std::size_t>(k)]);
    }
    tireur.arme = kPistolet;
    s.Passe(1500);
    // jusqu'a la mort : elle se voit partout, puis il revient ailleurs, et un repit le protege
    for (int n = 0; n < 12 && !s.Joueur(1).mort; ++n) s.Frapper(0, 1, 30), s.Passe(150);
    CHECK(s.Joueur(1).mort && vie(1) == 0);
    s.Passe(1500);
    CHECK(s.cable.passes[HNH_EV_MORT] == 1 && s.Pareil("mort a pied"));
    Etre& e = s.Joueur(1);
    e.mort = false, e.sante = 200;
    s.Poser(1, {130, 60, 30});
    s.Passe(2000);
    s.Frapper(0, 1, 20);
    s.Passe(500);
    CHECK(vie(1) == 200);
    s.Passe(2000);
    CHECK(s.Pareil("de retour a la vie") && s.Fautes("les coups"));
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.ANous(false) == 3);
}

// A cote de cette voiture, a droite et devant : la porte du passager.
V3 Porte(const Etre& v, float droite = 1.6f, float devant = 0.4f) {
    return ve::Plus(v.pos, {std::cos(v.cap) * droite - std::sin(v.cap) * devant, std::sin(v.cap) * droite + std::cos(v.cap) * devant, 0});
}
int Dedans(Soiree& s, int k, int siege) {  // chez ce joueur, le siege est-il bien le sien ?
    const Etre& e = s.Joueur(k);
    const std::uint32_t n = s.Vue(k).assis[k];
    return n && e.dans == s.Vue(k).vehicule[n].lo && e.siege == siege ? static_cast<int>(n) : 0;
}

// La voiture garee devant la maison existe deja dans les quatre mondes : elle n'est pas creee une seconde fois. Trois joueurs dedans, une longue
// route, puis le conducteur descend et un passager prend le volant.
void Ensemble(Soiree& s) {
    const Etre& histoire = s.P(0).monde.etres[10];
    s.Poser(0, Porte(histoire, -1.6f)), s.Poser(1, Porte(histoire)), s.Poser(2, Porte(histoire, 1.6f, -0.6f)), s.Poser(3, {90, 95, 30});
    s.Passe(2000);
    s.P(0).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(1500);
    const int n = Dedans(s, 0, ve::kVolant);
    CHECK(n > 0 && n % kPcs == 0);
    if (!n) return;
    const auto numero = static_cast<std::uint32_t>(n);
    CHECK(s.Pareil("un joueur au volant"));
    for (int k = 0; k < kPcs; ++k) CHECK(s.Vue(k).vehicule[numero].lo == 10 && s.P(k).monde.Voitures(kHistoire) == 1 && s.P(k).monde.ANous(true) == 0);
    s.Appuyer(1);
    s.Passe(800);
    CHECK(Dedans(s, 1, 0) == n && s.Pareil("deux joueurs dans la voiture"));
    CHECK(s.P(0).monde.contactsFiltres>0 && s.P(1).monde.contactsFiltres>0);
    s.P(2).fenetre = true;  // la fenetre du menu est ouverte : la touche n'est pas pour le jeu
    s.Appuyer(2);
    s.Passe(500);
    CHECK(!s.Joueur(2).dans);
    s.P(2).fenetre = false;
    s.Passe(200);
    s.Appuyer(2);
    s.Passe(800);
    CHECK(Dedans(s, 2, 2) == n && s.Pareil("trois joueurs dans la voiture") && s.Fautes("monter"));

    int assises[kPcs] = {};
    for (int k = 0; k < kPcs; ++k) assises[k] = s.P(k).monde.assises;
    s.P(0).roule = 20, s.P(0).vire = 0.25f;
    s.Passe(2000);
    s.mesurer = true;
    s.Passe(10000);
    s.mesurer = false;
    s.P(0).roule = s.P(0).vire = 0;
    s.Passe(2500);
    CHECK(s.Pareil("apres la route") && s.Fautes("la route") && s.pireAssis < 1.5f && s.pireRetard < 700);
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.assises == assises[k]);  // personne n'est rassis en route
    // un choc entre joueurs de la meme voiture ne compte pas : le jeu de chacun s'en charge deja
    s.Frapper(0, 1, 40);
    s.Passe(800);
    CHECK(s.Joueur(1).sante == 200);

    // chez le quatrieme, un passager est ejecte, et le jeu refuse de l'asseoir : on essaie encore, mais pas a chaque image
    Monde& m = s.P(3).monde;
    const std::uint64_t lui = s.Vue(3).pantin[1].lo;
    m.etres[lui].dans = 0, m.etres[lui].siege = ve::kAucunSiege;
    m.pasAssis = true;
    s.Passe(9000);
    CHECK(m.refusees >= 3 && m.refusees <= 6);
    m.pasAssis = false;
    s.Passe(11000);
    CHECK(m.etres[lui].dans == 10 && m.etres[lui].siege == 0 && s.Pareil("rassis") && s.Fautes("un siege pris"));

    s.P(0).monde.Descendre(Monde::moi);
    s.Passe(1500);
    CHECK(!s.Vue(1).assis[0] && s.Pareil("le conducteur est descendu"));
    s.Appuyer(1);
    s.Passe(800);
    CHECK(Dedans(s, 1, ve::kVolant) == n && s.Pareil("le passager a pris le volant"));
    s.P(1).roule = 15, s.P(1).vire = -0.2f;
    s.Passe(5000);
    s.P(1).roule = s.P(1).vire = 0;
    s.P(2).monde.Descendre(Monde::moi);
    s.Passe(2500);
    CHECK(s.Pareil("le nouveau conducteur a roule") && s.Fautes("le volant change de mains"));
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.Voitures(kHistoire) == 1);
}

// Deux joueurs prennent au meme instant la meme voiture garee, chacun dans son monde : l'un conduit, l'autre devient passager.
void Ensemble2(Soiree& s) {
    const Etre& rouge = s.P(2).monde.etres[11];
    s.Poser(2, Porte(rouge, -1.6f)), s.Poser(3, Porte(rouge, -1.6f, 1.0f));
    s.Passe(2000);
    s.P(2).monde.Monter(Monde::moi, 11, ve::kVolant);
    s.Passe(15);
    s.P(3).monde.Monter(Monde::moi, 11, ve::kVolant);
    s.Passe(3000);
    const std::uint32_t n = s.Vue(2).assis[2];
    CHECK(n && s.Vue(3).assis[3] == n && s.Joueur(2).siege != s.Joueur(3).siege && std::min(s.Joueur(2).siege, s.Joueur(3).siege) == ve::kVolant);
    CHECK(s.Pareil("la meme voiture au meme instant") && s.Fautes("la meme voiture au meme instant"));
    for (int k = 0; k < kPcs; ++k) CHECK(s.Vue(k).vehicule[n].lo == 11 && s.P(k).monde.Voitures(kRouge) == 2 && !s.P(k).monde.ANous(true));  // celle d'a cote n'a pas bouge
}

// Un joueur part, puis revient : son monde est rendu, et il retrouve chacun a sa place, y compris ceux qui etaient deja en voiture.
void PartirRevenir(Soiree& s) {
    s.P(1).roule = 10;
    s.Quitter(2);
    s.Passe(1500);
    CHECK(s.Propre(2, "apres son depart") && s.Pareil("le joueur 3 est parti"));
    for (int k : {0, 1, 3}) CHECK(s.P(k).monde.ANous(false) == 2 && !s.Vue(k).assis[2]);
    s.Passe(3000);
    CHECK(s.Rejoindre(2));
    s.Passe(4000);
    s.P(1).roule = 0;
    s.Passe(2500);
    CHECK(s.Pareil("le joueur 3 est revenu") && s.Fautes("partir et revenir") && Dedans(s, 1, ve::kVolant));
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.ANous(false) == 3 && s.P(k).monde.Voitures(kRouge) == 2);
}

// Il meurt au volant : son personnage meurt dans la voiture, personne ne le rassied ; il revient a pied, la voiture reste la, vide.
void MortAuVolant(Soiree& s) {
    const std::uint32_t n = s.Vue(1).assis[1];
    const std::uint64_t voiture = s.Joueur(1).dans;
    CHECK(n && voiture);
    s.P(1).roule = 12;
    s.Passe(1500);
    Etre& e = s.Joueur(1);
    e.mort = true, e.sante = 0;
    s.P(1).roule=0;  // fin de la conduite, l'accelerateur ne reste pas enfonce pour le prochain essai
    s.Passe(800);
    s.P(1).monde.etres[voiture].vit = {};
    s.Passe(2500);
    CHECK(s.Pareil("mort au volant"));
    // chez l'hote, son corps a glisse dehors : un mort ne se rassied pas
    Etre* const corps = s.P(0).monde.Lui(s.Vue(0).pantin[1]);
    CHECK(corps && corps->mort);
    if (corps && corps->dans) s.P(0).monde.Descendre(s.Vue(0).pantin[1].lo);
    s.Passe(1500);
    CHECK(corps && corps->mort && !corps->dans);
    s.P(1).monde.Descendre(Monde::moi);
    e.mort = false, e.sante = 200;
    s.Poser(1, {90, 70, 30});
    s.Passe(3000);
    CHECK(s.Pareil("revenu a pied") && s.Fautes("mourir au volant"));
    const V3 la = s.P(1).monde.etres[voiture].pos;
    for (int k = 0; k < kPcs; ++k) {
        const Etre* v = s.P(k).monde.Lui(s.Vue(k).vehicule[n]);
        CHECK(v && !s.P(k).monde.Assis(s.Vue(k).vehicule[n].lo, ve::kVolant) && ve::Long(ve::Moins(v->pos, la)) < 1.5f && s.P(k).monde.ANous(false) == 3);
    }
}

// La liaison d'un joueur se coupe six secondes pendant qu'il roule. L'hote l'a oublie ; il revient, et sa voiture n'est pas en double.
void Coupure(Soiree& s) {
    Pc& p = s.P(3);
    s.P(2).monde.Descendre(Monde::moi);
    s.Passe(1500);
    if (s.Joueur(3).siege != ve::kVolant) s.Appuyer(3);
    s.Passe(1000);
    CHECK(Dedans(s, 3, ve::kVolant));
    p.roule = 12, p.vire = 0.1f;
    s.Passe(1500);
    s.cable.Couper(3, 6000);
    s.Passe(5000);
    for (int k : {0, 1, 2}) CHECK(!s.Vue(k).pantin[3].lo && !s.Vue(k).assis[3]);
    s.Passe(5000);
    p.roule = p.vire = 0;
    s.Passe(3000);
    CHECK(s.Pareil("apres la coupure") && s.Fautes("la coupure") && Dedans(s, 3, ve::kVolant));
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.Voitures(kRouge) == 2 && s.P(k).monde.ANous(false) == 3);
}

// Le passager d'une voiture qui roule perd sa liaison. Chez lui, la voiture s'arrete ; revenu, il y est encore, seul, loin des autres : tous le
// voient la, et lui voit l'autre voiture rouler. Un ami le rejoint. Puis il descend, et retrouve le conducteur.
void PassagerCoupe(Soiree& s) {
    s.Poser(2, Porte(s.P(2).monde.etres[11]));
    s.Passe(1500);
    s.Appuyer(2);
    s.Passe(1000);
    CHECK(Dedans(s, 2, 0) && Dedans(s, 2, 0) == Dedans(s, 3, ve::kVolant) && s.Pareil("un passager monte"));
    s.P(3).roule = 12;
    s.Passe(1000);
    s.cable.Couper(2, 6000);
    s.Passe(8000);
    s.P(3).roule = 0;
    s.Passe(4000);
    CHECK(s.Pareil("le passager est revenu") && s.Fautes("le passager coupe") && Dedans(s, 2, 0) && s.Vue(2).assis[2] != s.Vue(3).assis[3]);
    // un ami monte derriere, puis il prend le volant
    const Etre* sienne = s.P(0).monde.Lui(s.Vue(0).vehicule[s.Vue(2).assis[2]]);
    CHECK(sienne != nullptr);
    if (!sienne) return;
    s.Poser(0, Porte(*sienne));
    s.Passe(1500);
    s.Appuyer(0);
    s.Passe(1500);
    CHECK(Dedans(s, 0, 2) && Dedans(s, 0, 2) == Dedans(s, 2, 0) && s.Pareil("un ami le rejoint"));
    s.Appuyer(2);
    s.Passe(1500);
    CHECK(Dedans(s, 0, 2) && Dedans(s, 0, 2) == Dedans(s, 2, ve::kVolant) && s.Pareil("il prend le volant") && s.Fautes("un ami le rejoint"));
    s.P(0).monde.Descendre(Monde::moi);
    s.P(2).monde.Descendre(Monde::moi);
    s.Passe(1500);
    const Etre* la = s.P(2).monde.Lui(s.Vue(2).vehicule[s.Vue(3).assis[3]]);  // la voiture du conducteur, dans le monde du passager
    CHECK(la != nullptr);
    if (!la) return;
    s.Poser(2, Porte(*la));
    s.Passe(1500);
    s.Appuyer(2);
    s.Passe(1500);
    CHECK(Dedans(s, 2, 0) && s.Vue(2).assis[2] == s.Vue(3).assis[3] && s.Pareil("de nouveau dans la meme voiture") && s.Fautes("le passager revient"));
}

// Un taxi : un personnage du jeu conduit, le joueur est derriere. Les autres voient rouler la voiture, et lui au volant ; chez lui, personne ne
// change de place. Un ami monte avec lui.
void Taxi(Soiree& s) {
    Monde& m = s.P(1).monde;
    m.Naitre(70, true, kTaxi, {90, 110, 30}, 0.2f);
    ++s.P(1).debut;
    m.Monter(20, 70, ve::kVolant);
    m.Monter(Monde::moi, 70, 1);
    s.seul[1] = true;
    s.Passe(2500);
    CHECK(s.Pareil("un taxi") && s.P(0).monde.Voitures(kTaxi) == 1 && s.P(0).monde.ANous(true));
    const Etre* la = s.P(0).monde.Lui(s.Vue(0).vehicule[s.Vue(1).assis[1]]);
    if (!la) return;
    s.Poser(0, Porte(*la));
    s.Passe(1500);
    s.Appuyer(0);
    s.Passe(1000);
    CHECK(Dedans(s, 0, 0) && s.Pareil("un ami dans le taxi"));
    Etre& taxi = m.etres[70];
    taxi.vit = {-std::sin(taxi.cap) * 14, std::cos(taxi.cap) * 14, 0};
    s.Passe(9000);
    taxi.vit = {};
    s.Passe(2500);
    CHECK(s.Pareil("apres le taxi") && s.Fautes("le taxi") && s.Joueur(1).siege == 1 && m.Assis(70, ve::kVolant) == 20 && m.Assis(70, 0) == s.Vue(1).pantin[0].lo);
    CHECK(ve::Long(ve::Moins(s.Joueur(0).pos, taxi.pos)) < 1.5f);
    m.Descendre(20);  // le chauffeur s'en va : chacun est vu a sa vraie place
    s.seul[1] = false;
    s.Passe(2500);
    CHECK(s.Pareil("un taxi sans chauffeur") && Dedans(s, 1, 1) && Dedans(s, 0, 0));
    s.P(0).monde.Descendre(Monde::moi);
    m.Descendre(Monde::moi);
    s.Passe(2500);
    CHECK(s.Pareil("descendus du taxi") && s.Fautes("descendus du taxi"));
}

// Au volant, il charge une autre sauvegarde : son monde est tout neuf, il revient a pied. Les autres ne le croient pas reste au volant. `muet` : le
// garde-fou arrete les scripts pendant l'ecran de chargement, le menu n'est meme plus appele. Les coups et les tirs de ce moment-la sont perdus :
// au retour, ils ne blessent pas et ne se voient pas.
void Recharger(Soiree& s, int k, bool muet) {
    Pc& p = s.P(k);
    (muet ? p.muet : p.charge) = true;
    p.roule = p.vire = p.marche = p.tourne = 0;
    const int ami = (k + 1) % kPcs, blessures = p.monde.blessures, balles = p.monde.balles;
    Etre& tireur = s.Joueur(ami);
    tireur.arme = kPistolet, tireur.tire = true;
    s.Frapper(ami, k, 30);
    s.Passe(500);
    s.Frapper(ami, k, 30);
    CHECK(p.monde.balles <= balles + 1);
    s.Peupler(k);
    s.Passe(1000);
    tireur.tire = false;
    if (!k) {  // l'hote ne repond pas : un joueur demande un siege, se lasse et s'en va. Au retour de l'hote, il n'y est pas assis de force
        const Etre* v = s.P(1).monde.Lui(s.Vue(1).vehicule[s.Vue(2).assis[2]]);
        CHECK(v && !s.Joueur(1).dans);
        if (v) s.Poser(1, Porte(*v, 1.6f, -0.6f));
        s.Passe(300);
        s.Appuyer(1);
        s.Passe(2000);
        s.Poser(1, {90, 70, 30});
    }
    s.Passe(5000);
    p.charge = p.muet = false;
    s.Passe(5000);
    CHECK(s.Joueur(k).sante == 200 && p.monde.blessures == blessures && p.monde.balles <= balles + 1 && !s.Joueur(1).dans);
    CHECK(!s.Joueur(k).dans && s.Pareil("une autre sauvegarde") && s.Fautes("une autre sauvegarde") && p.monde.ANous(false) == 3);
}

// Il change de personnage : son corps est refait, a sa place, meme en voiture.
void ChangerDePersonnage(Soiree& s, int k) {
    s.Joueur(k).modele ^= 0xFFFF;
    s.Passe(4000);
    CHECK(s.Pareil("un autre personnage") && s.Fautes("un autre personnage"));
    for (int j = 0; j < kPcs; ++j) CHECK(s.P(j).monde.ANous(false) == 3 && s.P(j).monde.modeles == 0);
}

// Chez le conducteur seulement, un personnage de l'histoire est assis a cote de lui. Un ami prend ce siege : le personnage garde sa place, l'ami est
// vu derriere. Le personnage parti, l'ami est vu a sa vraie place.
void Compagnon(Soiree& s) {
    CHECK(Dedans(s, 3, ve::kVolant));
    Monde& m = s.P(3).monde;
    const std::uint64_t voiture = s.Joueur(3).dans;
    m.Monter(20, voiture, 0);
    const Etre* la = s.P(1).monde.Lui(s.Vue(1).vehicule[s.Vue(3).assis[3]]);
    CHECK(la != nullptr);
    if (!la) return;
    s.Poser(1, Porte(*la));
    s.Passe(1500);
    s.Appuyer(1);
    s.Passe(1500);
    CHECK(Dedans(s, 1, 0) && m.Assis(voiture, 0) == 20 && s.Pareil("un compagnon a cette place") && s.Fautes("un compagnon"));
    m.Descendre(20);
    s.Passe(1500);
    CHECK(Dedans(s, 1, 0) && s.Pareil("le compagnon est parti") && s.Fautes("le compagnon est parti"));
    Monde& sien = s.P(1).monde;
    sien.Descendre(Monde::moi);
    s.Passe(2000);
    // et si c'est chez l'ami que quelqu'un est a cette place : il prend celle de derriere, pour tout le monde
    const std::uint64_t copie = s.Vue(1).vehicule[s.Vue(3).assis[3]].lo;
    sien.Monter(20, copie, 0);
    s.Poser(1, Porte(sien.etres[copie]));
    s.Passe(1500);
    s.Appuyer(1);
    s.Passe(1500);
    CHECK(Dedans(s, 1, 2) && sien.Assis(copie, 0) == 20 && s.Pareil("quelqu'un a cette place, chez l'ami") && s.Fautes("quelqu'un a cette place"));
    sien.Descendre(20);
    sien.Descendre(Monde::moi);
    // le conducteur est en mission : la place a cote de lui reste a son compagnon, l'ami monte derriere
    static bool enMission = true;
    s.P(3).partie.mission = [](const Ref&) { return enMission; };
    s.Passe(2500);
    s.Poser(1, Porte(sien.etres[copie]));
    s.Passe(300);
    s.Appuyer(1);
    s.Passe(1500);
    CHECK(Dedans(s, 1, 2) && s.Pareil("le conducteur est en mission") && s.Fautes("le conducteur est en mission"));
    enMission = false;
    sien.Descendre(Monde::moi);
    s.Passe(2000);
    CHECK(s.Pareil("l'ami est descendu") && s.Fautes("l'ami est descendu"));
}

// Deux amis echangent leurs places pendant qu'un troisieme est en pause. A son retour, chez lui, chacun des deux occupe la place de l'autre.
void Echange(Soiree& s) {
    CHECK(Dedans(s, 3, ve::kVolant));
    const auto voiture = [&s](int k) { return s.Vue(k).vehicule[s.Vue(3).assis[3]].lo; };
    s.Poser(0, Porte(s.P(0).monde.etres[voiture(0)]));
    s.Passe(1500);
    s.Appuyer(0);
    s.Passe(1000);
    s.Poser(1, Porte(s.P(1).monde.etres[voiture(1)], 1.6f, -0.6f));
    s.Passe(1500);
    s.Appuyer(1);
    s.Passe(1500);
    CHECK(Dedans(s, 0, 0) && Dedans(s, 1, 2) && s.Pareil("avant l'echange"));
    s.P(2).muet = true;
    s.P(0).monde.Descendre(Monde::moi);
    s.Passe(2500);
    s.P(1).monde.Monter(Monde::moi, voiture(1), 0);
    s.Passe(2500);
    s.Poser(0, Porte(s.P(0).monde.etres[voiture(0)], 1.6f, -0.6f));
    s.Passe(1000);
    s.Appuyer(0);
    s.Passe(2000);
    s.P(2).muet = false;
    s.Passe(4000);
    CHECK(Dedans(s, 1, 0) && Dedans(s, 0, 2) && s.Pareil("apres l'echange") && s.Fautes("l'echange"));
    for (int k : {0, 1}) s.P(k).monde.Descendre(Monde::moi);
    s.Passe(2500);
    CHECK(s.Pareil("descendus apres l'echange") && s.Fautes("descendus apres l'echange"));
}

// Le conducteur descend, et son passager appuie aussitot : chez lui, le conducteur est encore en train de sortir. Il prend quand meme le volant.
void VolantAussitot(Soiree& s) {
    CHECK(Dedans(s, 3, ve::kVolant));
    const std::uint64_t voiture = s.Joueur(3).dans, copie = s.Vue(1).vehicule[s.Vue(3).assis[3]].lo;
    s.Poser(1, Porte(s.P(1).monde.etres[copie]));
    s.Passe(1500);
    s.Appuyer(1);
    s.Passe(1500);
    CHECK(Dedans(s, 1, 0));
    s.P(3).monde.Descendre(Monde::moi);
    s.Passe(300);
    CHECK(s.P(1).monde.Assis(copie, ve::kVolant) == s.Vue(1).pantin[3].lo);  // il en sort encore
    s.Appuyer(1);
    s.Passe(1200);
    CHECK(Dedans(s, 1, ve::kVolant) && s.Pareil("le volant, aussitot") && s.Fautes("le volant, aussitot"));
    // Un redemarrage est aussi teste explicitement, avec le nouveau pilote.
    s.P(1).roule=12;
    s.Passe(1500);
    CHECK(Dedans(s,1,ve::kVolant) && s.Pareil("apres reprise et acceleration") && s.Fautes("apres reprise et acceleration"));
    s.P(1).roule=0;
    s.Passe(2500);
    CHECK(s.Pareil("stationnement apres reprise") && s.Fautes("stationnement apres reprise"));
    s.P(1).monde.Descendre(Monde::moi);
    s.Passe(2500);
    s.P(3).monde.Monter(Monde::moi, voiture, ve::kVolant);
    s.Passe(2500);
    CHECK(Dedans(s, 3, ve::kVolant) && s.Pareil("chacun chez soi") && s.Fautes("chacun chez soi"));
}

// Neuf voitures l'une apres l'autre : il n'a que huit numeros, la neuvieme prend celui de la premiere.
void NeufVoitures(Soiree& s) {
    Monde& m = s.P(0).monde;
    const auto modele = [](int k) { return 0xC0DE0000ull + static_cast<unsigned>(k); };
    for (int k = 0; k < 9; ++k) {
        m.Naitre(60 + static_cast<unsigned>(k), true, modele(k), {80.0f - 6 * static_cast<float>(k), 120, 30}, 0.1f);
        ++s.P(0).debut;
        m.Monter(Monde::moi, 60 + static_cast<unsigned>(k), ve::kVolant);
        s.Passe(1500);
        CHECK(Dedans(s, 0, ve::kVolant) && Dedans(s, 0, ve::kVolant) % kPcs == 0);
        m.Descendre(Monde::moi);
        s.Passe(700);
    }
    s.Passe(2500);
    CHECK(s.Pareil("neuf voitures") && s.Fautes("neuf voitures"));
    for (int k : {1, 2, 3}) CHECK(s.P(k).monde.Voitures(modele(0)) == 0 && s.P(k).monde.Voitures(modele(1)) == 1 && s.P(k).monde.Voitures(modele(8)) == 1);
}

// Le moteur du joueur peut rendre le vehicule en cours d'entree plus tard que
// le debut de l'action. Un occupant existant garde toujours sa place.
void PassagerProtege() {
    const auto banc=std::make_unique<Soiree>();
    auto& s=*banc;
    SeVoir(s);
    auto& h=s.P(0).monde;
    auto& a=s.P(1).monde;
    auto& b=s.P(2).monde;
    auto& d=s.P(3).monde;
    s.Poser(0,Porte(h.etres[10],-1.6f));
    for (int j:{1,2,3}) s.Poser(j,Porte(h.etres[10]));
    s.Passe(1500);
    h.Monter(Monde::moi,10,ve::kVolant);
    s.Passe(1600);
    const int numero=Dedans(s,0,ve::kVolant);
    CHECK(numero>0 && a.gardes>0 && !h.gardes);
    // F de l'invite et entree manette d'un autre a la meme portiere.
    a.dureePorte=2300;
    a.touches.insert('F');
    b.manette=true;
    s.Passe(250);
    CHECK(a.Moi().approche==10 && !a.Moi().dans && a.animeMoi==1 && b.animeMoi==1);
    CHECK(h.Moi().dans==10 && h.Moi().siege==ve::kVolant && !h.Moi().sortA);
    s.Passe(1600);
    CHECK(!a.Moi().dans && a.Moi().approche==10 && s.Vue(1).assis[1]==static_cast<unsigned>(numero));
    s.Passe(1100);
    a.touches.erase('F');
    CHECK(a.Moi().dans==10 && b.Moi().dans==10 && a.Moi().siege!=b.Moi().siege &&
          a.Moi().siege>=0 && b.Moi().siege>=0 && a.animeMoi==1 && b.animeMoi==1);
    CHECK(h.animeAutres==2 && s.Pareil("deux entrees simultanees") && s.Fautes("deux entrees simultanees"));
    // Une action de prise du volant a deja commence dans le jeu, avant notre tour.
    d.Moi().approche=10;
    d.Moi().versSiege=ve::kVolant;
    d.Moi().entreA=d.ms+700;
    s.Passe(2700);  // le PC de a garde un delai de portiere de 2,3 secondes pour ses copies aussi
    CHECK(d.annulations==1 && d.animeMoi==1 && d.Moi().dans==10 && d.Moi().siege>=0);
    CHECK(Dedans(s,0,ve::kVolant)==numero && s.Pareil("entree native") && s.Fautes("entree native"));
    // Une place indisponible sur ce PC ne devient jamais une ejection.
    d.Descendre(Monde::moi);
    s.Passe(2300);
    for (int i=0;i<3;++i) if (!d.Assis(10,i)) d.Monter(20,10,i);
    d.touches.insert('F'); s.Passe(600); d.touches.erase('F');
    CHECK(!d.Moi().dans && !d.Moi().approche && d.animeMoi==1 && !d.etres[20].sortA);
    CHECK(d.Assis(10,ve::kVolant)==s.Vue(3).pantin[0].lo);
    d.Descendre(20);
    s.Poser(3,Porte(h.etres[10]));
    s.Passe(1000);
    // Une animation bloquee ne doit ni teleporter le joueur, ni retenir la place.
    d.dureePorte=10000;
    s.Appuyer(3); s.Passe(5900);
    CHECK(!d.Moi().dans && !d.Moi().approche && d.annulations==2 && d.animeMoi==2);
    CHECK(!s.Vue(0).assis[3] && !s.Vue(3).assis[3] && Dedans(s,0,ve::kVolant)==numero && s.Fautes("entree annulee"));
    if(hnh_online::ModeStable()){
        // Entrée demandée explicitement à côté de la portière. Le siège est
        // vérifié chez le passager, le conducteur et les deux autres joueurs.
        s.Poser(3,Porte(h.etres[10]));s.Passe(800);
        d.touches.insert(0x10);s.Appuyer(3);d.touches.erase(0x10);s.Passe(3000);
        CHECK(d.Moi().dans==10 && d.Moi().siege>=0 && d.animeMoi==2);
        CHECK(Dedans(s,0,ve::kVolant)==numero && s.Pareil("passager direct") && s.Fautes("passager direct"));
        d.Descendre(Monde::moi);s.Passe(2400);
        CHECK(!s.Vue(0).assis[3] && !s.Vue(3).assis[3]);
    }
    // Les deux passagers ne demandent pas le volant par accident en changeant de place.
    const int place=a.Moi().siege;
    a.touches.insert(0x10); s.Appuyer(1); a.touches.erase(0x10);
    s.Passe(1350);
    CHECK(a.Moi().siege>=0 && a.Moi().siege!=place && a.Moi().siege!=b.Moi().siege &&
          Dedans(s,0,ve::kVolant)==numero && s.Pareil("changement de siege a bord"));
    // Meme G en meme temps que l'ancien conducteur ouvre sa portiere.
    h.Descendre(Monde::moi);
    s.Appuyer(1);
    s.Passe(1800);
    CHECK(Dedans(s,1,ve::kVolant)==numero && b.Moi().siege>=0 && !h.Moi().dans &&
          s.Pareil("G au premier instant de la sortie") && s.Fautes("reprise apres sortie"));
    // Le conducteur gare peut volontairement laisser le volant libre.
    a.touches.insert(0x10); s.Appuyer(1); a.touches.erase(0x10); s.Passe(1400);
    CHECK(a.Moi().siege>=0 && a.Moi().dans==10 && !a.Assis(10,ve::kVolant) && s.Pareil("volant laisse libre"));
    s.Appuyer(2); s.Passe(1400);
    CHECK(Dedans(s,2,ve::kVolant)==numero && a.Moi().siege>=0 && s.Pareil("nouveau conducteur"));
    // Deux voitures distinctes cote a cote, pas de fusion.
    for (int j=0;j<4;++j) s.P(j).monde.etres[11].pos=ve::Plus(h.etres[10].pos,{4.2f,0,0});
    h.Monter(Monde::moi,11,ve::kVolant);
    bool contact=false;
    for (int i=0;i<18;++i) {
        s.Passe(100);
        contact|=s.P(0).vehicules.contactsVehicules>0;
    }
    CHECK(contact==hnh_online::ModeStable() && (h.contactsAutos>0)==hnh_online::ModeStable());
    CHECK(h.Assis(10,ve::kVolant)==s.Vue(0).pantin[2].lo && b.Assis(11,ve::kVolant)==s.Vue(2).pantin[0].lo);
    CHECK(Dedans(s,0,ve::kVolant) && Dedans(s,0,ve::kVolant)!=numero && Dedans(s,2,ve::kVolant)==numero);
    CHECK(s.Fautes("deux voitures voisines"));
    for (int j=3;j>=0;--j) s.Quitter(j);
}

// Avec la touche du jeu, il tire le conducteur dehors et prend sa place ; mais ce conducteur est un joueur. Il se retrouve a cote de lui.
void Arracher(Soiree& s) {
    CHECK(Dedans(s, 3, ve::kVolant));
    Monde& m = s.P(1).monde;
    const std::uint64_t voiture = s.Vue(1).vehicule[s.Vue(3).assis[3]].lo;
    s.Poser(1, Porte(m.etres[voiture], -1.6f));
    s.Passe(2000);
    m.Descendre(s.Vue(1).pantin[3].lo);
    m.Monter(Monde::moi, voiture, ve::kVolant);
    s.Passe(3000);
    m.maVoiture = 0;  // un instant, il etait au volant d'une voiture qu'un autre conduit
    CHECK(Dedans(s, 1, 0) && Dedans(s, 1, 0) == Dedans(s, 3, ve::kVolant) && s.Pareil("le volant arrache") && s.Fautes("le volant arrache"));
    m.Descendre(Monde::moi);
    s.Passe(2000);
    CHECK(s.Pareil("redescendu") && s.Fautes("redescendu"));
}

// Il s'en va a pres d'un kilometre : sa voiture disparait chez les autres, et revient avec lui, une seule fois.
void Loin(Soiree& s) {
    Pc& p = s.P(3);
    CHECK(Dedans(s, 3, ve::kVolant));
    p.roule = 60;
    s.Passe(16000);
    p.roule = 0;
    s.Passe(1500);
    for (int k : {0, 1, 2}) CHECK(s.P(k).monde.Voitures(kVerte) == 0 && s.P(k).monde.ANous(false) == 3);
    s.P(3).monde.etres[s.Joueur(3).dans].cap += 3.14159f;
    p.roule = 60;
    s.Passe(16000);
    p.roule = 0;
    s.Passe(4000);
    for(int k: {0,1,2}) {
        const Etre* distant=s.P(k).monde.Lui(s.Vue(k).pantin[3]);
        if(distant)std::printf("  retour veloce PC %d : ecart %.3f m, vitesse residuelle %.3f m/s\n",k+1,
            ve::Long(ve::Moins(distant->pos,s.Joueur(3).pos)),ve::Long(distant->vit));
    }
    CHECK(s.Pareil("revenu de loin") && s.Fautes("loin"));
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.Voitures(kVerte) == 1);
}

// Il quitte pendant que le jeu lui fabrique un personnage, puis une voiture : ils arrivent apres son depart, et sont retires.
void QuitterEnRoute(Soiree& s) {
    Monde& m = s.P(2).monde;
    s.Quitter(2);
    s.Passe(1500);
    CHECK(s.Propre(2, "avant de revenir"));
    m.creation = 2500;
    CHECK(s.Rejoindre(2) && s.Jusque(5000, [&] { return m.EnCours(false) > 0; }));
    s.Quitter(2);
    CHECK(s.P(2).partie.AFinir() && m.EnCours(false) > 0);
    s.Passe(4000);
    CHECK(s.Propre(2, "parti pendant la creation d'un personnage"));
    // une voiture que son monde n'a pas : le joueur 4 l'a fait apparaitre chez lui
    m.creation = 150;
    Monde& chez = s.P(3).monde;
    chez.Descendre(Monde::moi);
    chez.Naitre(50, true, kVerte, {110, 92, 30}, 0.7f);
    ++s.P(3).debut;
    chez.Monter(Monde::moi, 50, ve::kVolant);
    s.Passe(2500);
    CHECK(s.Pareil("une voiture neuve") && s.P(0).monde.Voitures(kVerte) == 1 && s.P(1).monde.Voitures(kVerte) == 1);
    m.creation = 2500;
    CHECK(s.Rejoindre(2) && s.Jusque(5000, [&] { return m.EnCours(true) > 0; }));
    s.Quitter(2);
    s.Passe(4000);
    CHECK(s.Propre(2, "parti pendant la creation d'une voiture") && s.Fautes("quitter en route"));
    m.creation = 150;
    CHECK(s.Rejoindre(2));
    s.Passe(4000);
    CHECK(s.Pareil("de nouveau quatre"));
}

// Un ami dont le menu est trafique, ou d'une autre version que le notre : ce qu'il envoie passe les bornes du reseau, et rien n'en est vrai. Son
// propre menu se tait ; c'est lui, ici, qui parle au reseau.
struct Tricheur {
    Soiree& s;
    const int k;
    HnhEtat e{};
    HnhVehicule v{};  // numero nul : il ne decrit aucune voiture
    std::uint32_t etatA = 0, voitureA = 0;
    const std::uint32_t debut;
    Tricheur(Soiree& soiree, int qui) : s(soiree), k(qui), debut(soiree.cable.ms) {
        s.P(k).muet = true;
        ve::Vers(e.pos, s.Joueur(k).pos);
        e.modele = s.Joueur(k).modele, e.drapeaux = HNH_VIVANT, e.sante = 1000, e.arme = kPoing;
        v.orientation[3] = 1, v.moteur = v.caisse = 1000;
    }
    ~Tricheur() {
        s.P(k).muet = false;
        if (s.cable.ms - debut > 10000) s.P(k).tu += s.cable.ms - debut;  // plus de cinq minutes de jeu d'un coup : un saut, que le menu ne compte pas
    }
    void Pendant(std::uint32_t duree) {
        for (std::uint32_t n = 0; n < duree; ++n) {
            if (s.cable.ms - etatA >= 33) etatA = s.cable.ms, s.cable.EnvoyerEtat(k, e);
            if (v.numero && s.cable.ms - voitureA >= 40) voitureA = s.cable.ms, s.cable.EnvoyerVehicule(k, v);
            s.Passe(1);
        }
    }
    void Monter(std::uint32_t numero, std::uint64_t modele, const V3& la, int siege, int passagers) {
        HnhEvenement m{};
        m.sorte = HNH_EV_MONTER, m.numero = numero, m.a = modele, m.b = ve::Ecrire({siege, k, passagers});
        ve::Vers(m.pos, la);
        CHECK(s.cable.EnvoyerEvenement(k, m) == 0);
        v.numero = siege == ve::kVolant ? numero : 0, v.modele = modele;
        ve::Vers(v.pos, la), ve::Vers(e.pos, la);
    }
    void Descendre(std::uint32_t numero, int siege) {
        HnhEvenement m{};
        m.sorte = HNH_EV_DESCENDRE, m.numero = numero, m.vers = kTous, m.b = ve::Ecrire({siege, k, 0});
        CHECK(s.cable.EnvoyerEvenement(k, m) == 0);
        v.numero = 0;
    }
};

// Son personnage est une voiture, un objet, ou rien que ce jeu connaisse ; sa voiture est un personnage, un objet, ou rien. Donnes tels quels a la
// fonction qui fait naitre, chacun arreterait le jeu des trois autres. Il prend mon apparence, une autre voiture remplace la sienne, et l'on y monte.
void FauxModeles(Soiree& s) {
    const std::uint64_t voiture = s.Joueur(3).dans;
    const V3 ici = s.Joueur(2).pos;  // celui-la est reste assis dans une voiture : les autres viennent a lui
    s.P(3).monde.Descendre(Monde::moi);
    s.Poser(0, ve::Plus(ici, {4, -6, 0})), s.Poser(1, ve::Plus(ici, {7, -6, 0}));
    s.Passe(2000);
    for (int k : {0, 1, 2}) s.P(k).monde.journal.clear();
    {
        Tricheur x(s, 3);
        ve::Vers(x.e.pos, ve::Plus(ici, {10, 0, 0}));
        x.e.arme = 0xBADu;  // et une arme que ce jeu n'a pas
        for (const std::uint64_t faux : {kVerte, kObjet, kInconnu}) {
            x.e.modele = faux;
            x.Pendant(4000);
            for (int k : {0, 1, 2}) {
                const Etre* lui = s.P(k).monde.Lui(s.Vue(k).pantin[3]);
                CHECK(lui && lui->modele == s.Joueur(k).modele && s.P(k).monde.ANous(false) == 3 && !s.P(k).monde.modeles);
            }
        }
        CHECK(s.Fautes("un personnage qui n'en est pas un"));
        std::uint32_t numero = 31;  // un des siens
        V3 la = ve::Plus(ici, {14, 0, 0});
        for (const std::uint64_t faux : {kPassant, kObjet, kInconnu}) {
            x.Monter(numero -= 4, faux, la = ve::Plus(la, {0, 8, 0}), ve::kVolant, 3);
            x.Pendant(4000);
            for (int k : {0, 1, 2}) {
                const Etre* v = s.P(k).monde.Lui(s.Vue(k).vehicule[numero]);
                CHECK(v && v->voiture && v->aNous && Quoi(v->modele) == Sorte::kVoiture && s.P(k).monde.Assis(s.Vue(k).vehicule[numero].lo, ve::kVolant) == s.Vue(k).pantin[3].lo);
            }
        }
        CHECK(s.Fautes("une voiture qui n'en est pas une"));
        if (const Etre* v = s.P(1).monde.Lui(s.Vue(1).vehicule[numero])) s.Poser(1, Porte(*v));  // elle en remplace une autre : on y monte comme dans une vraie
        x.Pendant(1500);
        s.P(1).monde.touches.insert('G');
        x.Pendant(120);
        s.P(1).monde.touches.erase('G');
        x.Pendant(1500);
        CHECK(Dedans(s, 1, 0) == static_cast<int>(numero) && s.Vue(0).assis[1] == numero && s.Vue(2).assis[1] == numero);
        s.P(1).monde.Descendre(Monde::moi);
        x.Descendre(numero, ve::kVolant);
        x.Pendant(2500);
        x.Monter(numero, kInconnu, la, 14, 15);  // un siege que cette voiture n'a pas : il est assis sur un vrai
        x.Pendant(2500);
        for (int k : {0, 1, 2}) {
            const Etre* lui = s.P(k).monde.Lui(s.Vue(k).pantin[3]);
            CHECK(lui && lui->dans && lui->dans == s.Vue(k).vehicule[numero].lo && lui->siege >= 0 && lui->siege < 3);
            CHECK(s.P(k).monde.Lignes("n'est pas un personnage") == 3 && s.P(k).monde.Lignes("n'est pas une voiture") == 3);  // chaque refus se dit, une fois
        }
        CHECK(s.Fautes("un siege qui n'existe pas"));
    }
    s.Passe(3000);  // son vrai menu reprend la parole
    s.P(3).monde.Monter(Monde::moi, voiture, ve::kVolant);
    s.Passe(3000);
    CHECK(Dedans(s, 3, ve::kVolant) && s.Pareil("apres un ami trafique") && s.Fautes("apres un ami trafique"));
}

// « Personne ne se blesse » vaut aussi pour les voitures. Chez les autres, la voiture d'un ami qui saute n'explose que loin d'eux, et jamais quand la case
// est decochee ; son moteur mort ne met pas le feu a leur copie ; et une copie, qui est solide, ne devient pas un projectile.
void Explosions(Soiree& s) {
    Monde& chez = s.P(3).monde;
    const std::uint64_t voiture = s.Joueur(3).dans;
    const V3 ici = s.Joueur(2).pos;  // assis dans une voiture ; un autre est a cote de lui, le troisieme a cinquante metres
    s.Poser(0, ve::Plus(ici, {4, -6, 0})), s.Poser(1, ve::Plus(ici, {60, -6, 0}));
    for (int k : {0, 1, 2}) s.Joueur(k).sante = 200, s.P(k).monde.explosions = 0;
    std::uint64_t id = 70;
    for (const bool cochee : {false, true}) {
        s.Blessures(cochee);
        chez.Descendre(Monde::moi);
        ++id;
        chez.Naitre(id, true, 0xC0DE0000ull + (id - 70), ve::Plus(ici, {9, 0, 0}));
        ++s.P(3).debut;
        chez.Monter(Monde::moi, id, ve::kVolant);
        s.Passe(3000);
        const auto n = static_cast<std::uint32_t>(Dedans(s, 3, ve::kVolant));
        CHECK(n && s.Pareil("une voiture qui va sauter"));
        chez.etres[id].moteur = 0;
        s.Passe(5000);
        for (int k : {0, 1, 2}) CHECK(!s.P(k).monde.explosions && s.Vue(k).vehicule[n].lo);
        chez.etres[id].mort = true;
        s.Passe(1500);
        for (int k : {0, 1, 2}) {
            CHECK(!s.P(k).monde.explosions && !s.Vue(k).vehicule[n].lo && !s.P(k).monde.souffles && s.Joueur(k).sante == 200);
        }
    }
    chez.Descendre(Monde::moi);
    s.Passe(2000);
    {
        Tricheur x(s, 3);  // sa voiture ne bouge pas, et il la dit lancee sur le joueur 1, a 150 metres par seconde
        x.Monter(15, kRouge, ve::Plus(ici, {29, -6, 0}), ve::kVolant, 3);
        x.Pendant(1500);
        for (int k : {0, 1, 2}) {
            CHECK(s.Vue(k).vehicule[15].lo);
            s.P(k).monde.lancee = 0, s.P(k).monde.renverses = 0;
        }
        x.v.vitesse[0] = -150;
        x.Pendant(3000);
        for (int k : {0, 1, 2}) {
            const Monde& m = s.P(k).monde;
            if (m.renverses || m.lancee >= 14) std::printf("  a quatre, une vitesse mensongere : chez le joueur %d, sa copie part a %.1f m/s (%d renverses)\n", k + 1, m.lancee, m.renverses);
            CHECK(!m.renverses && m.lancee < 14);
        }
        for (int n = 0; n < 12; ++n) x.v.pos[0] += n % 2 ? 40.0f : -40.0f, x.Pendant(250);  // elle saute d'un endroit a l'autre : le trajet lui donne raison, le jeu non
    }
    s.Passe(3000);
    chez.Monter(Monde::moi, voiture, ve::kVolant);
    s.Passe(3000);
    CHECK(Dedans(s, 3, ve::kVolant) && s.Pareil("apres les explosions") && s.Fautes("les explosions"));
}

// Ce qu'un ami envoie de trop, ou d'impossible, ne se voit pas ; ce que mon jeu ne finit pas est abandonne ; ce qu'il ne sait pas faire est nomme.
void Bornes(Soiree& s) {
    const std::uint64_t voiture = s.Joueur(3).dans;
    const V3 ici = s.Joueur(2).pos, la = ve::Plus(ici, {7, -14, 0});
    s.P(3).monde.Descendre(Monde::moi);
    s.Poser(0, ve::Plus(ici, {4, -6, 0})), s.Poser(1, ve::Plus(ici, {7, -6, 0}));
    s.Passe(1500);
    {
        Tricheur x(s, 3);
        ve::Vers(x.e.pos, ve::Plus(ici, {10, 10, 0}));
        x.e.arme = kPistolet;
        x.Pendant(3000);
        const std::array<int, 3> avant{s.P(0).monde.balles, s.P(1).monde.balles, s.P(2).monde.balles};
        for (int n = 0; n < 400; ++n) {  // deux cents tirs par seconde, pendant deux secondes
            HnhEvenement tir{};
            tir.sorte = HNH_EV_TIR, tir.vers = kTous, tir.numero = kPistolet;
            ve::Vers(tir.pos, ve::Plus(ici, {10, 60, 1}));
            s.cable.EnvoyerEvenement(3, tir);
            x.Pendant(5);
        }
        x.Pendant(500);
        for (int k : {0, 1, 2}) {
            const int vus = s.P(k).monde.balles - avant[static_cast<std::size_t>(k)];
            CHECK(hnh_online::ModeStable() ? vus==0 : (vus>=15 && vus<=40));
        }
        // il conduit, un ami est assis a cote : la voiture monte a 45 kilometres, puis sort de l'ile. Personne ne le croit
        x.Monter(15, kRouge, la, ve::kVolant, 3);
        x.Pendant(2500);
        if (const Etre* v = s.P(1).monde.Lui(s.Vue(1).vehicule[15])) s.Poser(1, Porte(*v));
        x.Pendant(1500);
        s.P(1).monde.touches.insert('G');
        x.Pendant(120);
        s.P(1).monde.touches.erase('G');
        x.Pendant(1500);
        CHECK(Dedans(s, 1, 0) == 15);
        x.v.pos[2] = 45000;
        x.Pendant(1500);
        x.v.pos[2] = la.z, x.v.pos[0] = 49000;
        x.Pendant(1500);
        CHECK(Dedans(s, 1, 0) == 15 && ve::Long(ve::Moins(s.Joueur(1).pos, la)) < 3);
        x.v.pos[0] = la.x + 2000;  // a deux kilometres : c'est possible, mais son passager n'y est pas emporte
        x.Pendant(3000);
        CHECK(!s.Joueur(1).dans && ve::Long(ve::Moins(s.Joueur(1).pos, la)) < 5);
        x.Descendre(15, ve::kVolant);
        x.Pendant(500);
    }
    s.Passe(3000);
    // l'hote dit un ciel qui n'existe pas : chacun garde celui d'avant
    for (int k : {1, 2, 3}) s.P(k).monde.journal.clear();
    HnhEvenement ciel{};
    ciel.sorte = HNH_EV_METEO, ciel.vers = kTous, ciel.numero = 0x12345678u;
    CHECK(s.cable.EnvoyerEvenement(0, ciel) == 0);
    s.Passe(800);
    for (int k : {1, 2, 3}) CHECK(s.P(k).monde.temps == s.P(0).monde.temps && s.P(k).monde.Lignes("le ciel 0x12345678") == 1);
    // chez l'hote, une creation n'aboutit pas : abandonnee au bout de vingt secondes, redemandee dix secondes plus tard, retiree quand elle arrive enfin
    Monde& m = s.P(0).monde;
    m.creation = 45000;
    s.Joueur(1).modele ^= 0xFFFF;
    s.Passe(15000);
    CHECK(!s.Vue(0).pantin[1].lo && m.ANous(false) == 2);
    m.creation = 150;
    s.Passe(17000);
    CHECK(s.Pareil("une creation abandonnee") && m.ANous(false) == 3 && m.Lignes("n'est pas arrive en vingt secondes") == 1 && m.epingles == 1);
    s.Passe(16000);
    CHECK(s.Pareil("elle arrive enfin") && m.ANous(false) == 3 && !m.epingles && !m.modeles);
    // une fonction que son jeu n'a pas : elle est nommee, et le reste marche
    s.Quitter(1);
    s.Passe(1500);
    Monde& sien = s.P(1).monde;
    sien.absente = shvi::sdk::EngineHash("SET_VEHICLE_STEER_BIAS");
    sien.journal.clear();
    CHECK(s.Rejoindre(1));
    s.Passe(3000);
    {
        const Soiree::Chez lui(s, 1);
        const char* const n = hnh_online::Partie::SansVoitures();
        CHECK(n && std::string(n) == "SET_VEHICLE_STEER_BIAS" && !hnh_online::Partie::SansPersonnages());
    }
    CHECK(sien.Lignes("SET_VEHICLE_STEER_BIAS") == 1 && sien.ANous(false) == 3 && !sien.ANous(true));
    s.Quitter(1);
    s.Passe(1500);
    sien.absente = 0;
    CHECK(s.Rejoindre(1));
    s.P(3).monde.Monter(Monde::moi, voiture, ve::kVolant);
    s.Passe(14000);  // il retrouve toutes les voitures deja partagees, une par demi-seconde
    CHECK(Dedans(s, 3, ve::kVolant) && s.Pareil("les bornes") && s.Fautes("les bornes"));
}

// L'hote ferme : la partie tombe chez tous. L'un d'eux est assis dans une copie : elle ne disparait pas sous lui.
void Fin(Soiree& s) {
    s.Poser(1, Porte(s.P(3).monde.etres[50]));
    s.Passe(1500);
    s.Appuyer(1);
    s.Passe(1000);
    CHECK(Dedans(s, 1, 0) && s.Pareil("le dernier trajet") && s.P(1).monde.etres[s.Joueur(1).dans].aNous);
    s.Quitter(0);
    s.Passe(1000);
    for (int k = 0; k < kPcs; ++k) CHECK(s.Propre(k, "a la fin"));
    for (int k : {1, 2, 3}) CHECK(s.P(k).partie.Fin(false) == "L'hote a ferme la partie.");  // la vraie raison, lue avant de quitter
    CHECK(s.Joueur(1).dans && s.P(1).monde.etres[s.Joueur(1).dans].rendue && s.Fautes("la fin") && s.cable.mauvais == 0);
    for (int k = 0; k < kPcs; ++k) {  // chacun a retrouve son heure, a cinq minutes de jeu pres
        const float voulue = 3600.0f * static_cast<float>(12 - 3 * k) + 30.0f * static_cast<float>(s.cable.ms - 1000 - s.P(k).tu) / 1000.0f;
        const float ecart = std::remainder(s.P(k).monde.heure - voulue, 86400.0f);
        if (std::fabs(ecart) > 300) std::printf("  a quatre, a la fin : chez le joueur %d, l'heure est a %.0f s de la sienne\n", k + 1, ecart);
        CHECK(std::fabs(ecart) <= 300);
    }
    int appels[kPcs] = {};
    for (int k = 0; k < kPcs; ++k) appels[k] = s.P(k).monde.appels;
    s.Passe(3000);
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.appels == appels[k]);  // la partie finie, plus un seul appel au jeu
}

// La meme soiree reprend : rien ne reste de la premiere. Les deux joueurs restes dans la voiture verte, chacun dans son monde, sont de nouveau
// dans la meme. Cette fois, les invites partent d'abord.
void Encore(Soiree& s) {
    CHECK(s.Heberger());
    s.Passe(500);
    for (int k = 1; k < kPcs; ++k) CHECK(s.Rejoindre(k));
    s.Passe(9000);  // le joueur 3 est reste, seul, dans une voiture de la partie d'avant : personne ne la connait, il la presente aux autres
    CHECK(Dedans(s, 2, 0));
    CHECK(s.Pareil("la partie d'apres") && s.Fautes("la partie d'apres") && Dedans(s, 3, ve::kVolant) && Dedans(s, 1, 0) == Dedans(s, 3, ve::kVolant));
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.Voitures(kVerte) == 1 && s.P(k).monde.ANous(false) == 3);
    const int blessures = s.P(2).monde.blessures;
    s.Poser(0, {100, 80, 30}), s.Poser(2, {101.2f, 80, 30});
    s.Passe(2500);
    s.Frapper(0, 2, 20);
    s.Passe(1000);
    CHECK(s.P(2).monde.blessures == blessures + 1 && s.Joueur(2).sante == 180);
    for (int k : {3, 1, 2, 0}) {
        s.Quitter(k);
        s.Passe(1200);
        CHECK(s.Propre(k, "a la fin de la partie d'apres") && s.Pareil("chacun son tour"));
    }
    CHECK(s.Fautes("la fin de la partie d'apres") && s.cable.mauvais == 0);
}

// Le jeu imite est-il aussi severe que le vrai, la ou la relecture l'avait trouve trop doux ? Chaque geste qui arreterait le jeu, ou qui blesserait, est
// fait ici une fois, a la main : il doit compter. Sans cela, une soiree sans faute ne prouve rien.
void Severite() {
    Monde m;
    g_m = &m;
    m.Naitre(Monde::moi, false, kModeles[0], {});
    m.Naitre(10, true, kRouge, {5, 0, 0});
    const Ref moi = m.De(Monde::moi), voiture = m.De(10);
    const auto fautes = [&m] { return std::exchange(m.fautes, {}).size(); };
    const auto naitre = [](std::uint32_t ou, std::uint64_t modele) {
        std::uint64_t a[13] = {modele}, tache = 0;
        return shvi::script_function_call(0x48391B87u, ou, a, 13, &tache, 1) == SHVI_OK;
    };
    for (const std::uint64_t faux : {kRouge, kObjet, kInconnu}) CHECK(!naitre(0x18247u, faux) && fautes() == 1);
    for (const std::uint64_t faux : {kPassant, kObjet, kInconnu}) CHECK(!naitre(0xFFFFFF01u, faux) && fautes() == 1);
    CHECK(naitre(0x18247u, kPassant) && naitre(0xFFFFFF01u, kRouge) && fautes() == 0);
    ve::Jeu("REQUEST_MODEL", kInconnu, false);
    CHECK(fautes() == 1);
    ve::Jeu("SET_CURRENT_PED_WEAPON", moi.lo, moi.hi, 0xBADu, true, 0, false, false, 4);
    CHECK(fautes() == 1);
    ve::Jeu<std::int32_t>("HNH_GIVE_ITEM", moi.lo, moi.hi, 0xBADu, 0u, 1);
    CHECK(fautes() == 1);
    ve::Jeu("SET_WEATHER_TYPE", 0x12345678u);
    CHECK(fautes() == 1);
    CHECK(!ve::Asseoir(moi, voiture, 14) && m.refusees==0); // refuse avant le jeu
    ve::Jeu("SET_PED_INTO_VEHICLE",moi.lo,moi.hi,voiture.lo,voiture.hi,14); // le faux jeu doit refuser aussi
    CHECK(!m.Moi().dans && m.refusees == 1 && fautes() == 0);
    CHECK(!ve::Quelquun(ve::SurSiege(voiture, 14)) && fautes() == 1);
    ve::Lancer(voiture, {200, 0, 0});
    CHECK(fautes() == 1);
    ve::Lancer(voiture, {-20, 0, 0});  // elle est a cinq metres, et vient droit sur lui
    for (int k = 0; k < 8; ++k) m.Avance(50);
    CHECK(m.renverses > 0 && !m.explosions);
    ve::Jeu("SET_VEHICLE_ENGINE_HEALTH", voiture.lo, voiture.hi, 0.0f);
    for (int k = 0; k < 80; ++k) m.Avance(50);
    CHECK(m.explosions == 1 && m.souffles == 1 && m.Moi().sante == 100 && ve::Jeu<bool>("IS_ENTITY_DEAD", voiture.lo, voiture.hi) && fautes() == 0);
    CHECK(!ve::Asseoir(moi,voiture,0) && !m.Moi().dans && !m.assises); // epave presente
    m.etres[10].mort=false;
    CHECK(!ve::Asseoir(moi,voiture,0) && !m.Moi().dans && !m.assises); // moteur deja en feu
    m.etres[10].mort=true;
    m.Monter(Monde::moi, 10, 0);
    ve::Jeu("SET_ENTITY_COORDS_NO_OFFSET", voiture.lo, voiture.hi, ve::XY({2000, 0, 0}), 0.0f, false, false, false, -1.0f);
    CHECK(fautes() == 1);
    g_m = nullptr;
}

// Taches du jeu imite. Une adresse nulle simule la lecture indisponible
// sans dereferencer un pointeur invalide ni lancer le jeu.
void LectureCreationVoiture() {
    const auto banc=std::make_unique<Soiree>();
    Soiree::Chez chez(*banc,0);
    auto& monde=banc->P(0).monde;
    auto& m=ve::M();
    hnh_online::Contexte c{};
    c.moi=monde.De(Monde::moi);
    c.presents=3;
    const auto attendre=[&](std::uint32_t t){
        CHECK(!m.creation.epingle && !monde.epingles);
        auto& tache=monde.taches.emplace_back();
        tache.voiture=true;
        const auto adresse=reinterpret_cast<std::uintptr_t>(tache.mots);
        std::uint64_t epingle=0;
        CHECK(shvi::script_object_pin(adresse,&epingle)==SHVI_OK && epingle);
        m.creation={adresse,epingle,kRouge,1,t,false};
        c.temps_ms=t;
        return adresse;
    };
    m.registre.Connaitre(1,kRouge,{});
    const auto adresse=attendre(1000);
    m.creation.tache=0;
    ve::FinirCreation(c);
    CHECK(m.creation.epingle && monde.epingles==1 && !c.vehicule[1].lo);
    c.temps_ms+=600;
    ve::FinirCreation(c);
    CHECK(m.creation.epingle && monde.epingles==1);
    m.creation.tache=adresse;
    ve::FinirCreation(c);
    CHECK(!m.creation.illisible && monde.epingles==1);
    auto& tache=monde.taches.back();
    tache.mots[5]=monde.Naitre(70,true,kRouge,{});
    tache.mots[6]=monde.sorte;
    tache.mots[2]=5ull<<16;
    ve::FinirCreation(c);
    ve::FinirCreation(c);
    CHECK(c.vehicule[1].lo==70 && m.copies[1].faite && !monde.epingles && monde.taches.size()==1);
    CHECK(monde.Lignes("hnh_veh1157 etape=creee")==1);

    attendre(2000);
    monde.taches.back().mots[2]=5ull<<16; // fin explicite sans voiture
    ve::FinirCreation(c);
    CHECK(!m.creation.epingle && !monde.epingles);
    attendre(0xfffffff0u);
    m.creation.tache=0;
    ve::FinirCreation(c);
    c.temps_ms+=ve::kAbandonMs-1;
    ve::FinirCreation(c);
    CHECK(m.creation.epingle && monde.epingles==1);
    ++c.temps_ms;
    ve::FinirCreation(c);
    CHECK(!m.creation.epingle && !monde.epingles && !ve::finir(c.temps_ms));

    // Une sortie conserve la tache tant que sa lecture peut revenir.
    const auto sortie=attendre(0);
    m.creation.tache=0;
    ve::FinirCreation(c);
    ve::Abandonner(20);
    CHECK(ve::finir(200) && monde.epingles==1);
    m.orphelines.front().tache=sortie;
    monde.taches.back().mots[2]=5ull<<16;
    CHECK(!ve::finir(201) && !monde.epingles);
    attendre(0);
    m.creation.tache=0;
    ve::FinirCreation(c);
    ve::Abandonner(10);
    CHECK(ve::finir(ve::kAbandonMs-1));
    CHECK(!ve::finir(ve::kAbandonMs) && !monde.epingles);
    CHECK(monde.fautes.empty());

    if (hnh_online::ModeStable()) {
        HnhVehicule e{};
        e.numero=2; e.modele=kVerte; e.fait_foi=1;
        c.pantin[1]=monde.De(monde.Naitre(71,false,kModeles[1],{}));
        c.frais[1]=true;
        c.etat[1].drapeaux=HNH_VIVANT;
        m.registre.Accorder(1,2,kVerte,{},ve::kVolant,1000);
        const auto observe=[&](std::uint32_t t,std::uint32_t vehicule,std::uint32_t pilote){
            c.temps_ms=t;
            e.temps_ms=vehicule;
            c.etat[1].temps_ms=pilote;
            ve::Creer(c,e);
            return m.copies[2].vueA;
        };
        CHECK(observe(2000,1450,2000)==2000);
        CHECK(observe(2100,1549,2100)==0);
        CHECK(observe(2200,2200,1649)==0);
        CHECK(observe(2300,2421,2300)==0);
        CHECK(observe(2400,2400,2521)==0);
        CHECK(observe(2500,2620,1950)==2500);
        m.registre.Vider();
        m.registre.Connaitre(2,kVerte,{});
        CHECK(observe(2600,100,100)==2600); // voiture garee
    }
    g_m=nullptr;
    g_c=nullptr;
}

// Le rendu tourne plus vite que la lecture locale. Verifier le controle
// complet en cadence reelle, y compris un habillage entre deux lectures.
void VisibiliteEnContinu() {
    if (!hnh_online::ModeStable()) return;
    enum class Cas { Masque, Transparent, Ecart };
    for (const unsigned fps : {24u, 40u, 60u, 120u}) for (const Cas cas : {Cas::Masque, Cas::Transparent, Cas::Ecart}) {
        const auto banc=std::make_unique<Soiree>();
        Soiree::Chez chez(*banc,0);
        auto& m=banc->P(0).monde;
        hnh_online::Api api{};
        hnh_online::Contexte c{};
        c.api=&api;
        c.presents=3;
        c.frais[1]=true;
        c.moi=m.De(Monde::moi);
        auto& p=pa::g.corps[1];
        p.phase=pa::Phase::kLa;
        p.modele=p.annonce=c.etat[1].modele=kModeles[1];
        p.ped=c.pantin[1]=m.De(m.Naitre(70,false,p.modele,{100,90,30}));
        m.etres[70].aNous=true;
        m.etres[70].visible=cas!=Cas::Masque;
        if(cas==Cas::Transparent)m.etres[70].alpha=0;
        for (auto& e:c.etat) {
            e.drapeaux=HNH_VIVANT;
            e.pos[0]=100; e.pos[1]=90; e.pos[2]=30;
        }
        if(cas==Cas::Ecart)c.etat[1].pos[0]+=17;
        hnh_online::CadenceEtat cadence;
        hnh_online::visibilite::Suivi suivi;
        constexpr unsigned debut=3000;
        unsigned interruption=0;
        for(unsigned i=0;i<fps*10;++i) {
            c.temps_ms=debut+i*1000u/fps;
            const bool lu=cadence.Echeance(c.temps_ms);
            if(lu)c.etat[0].temps_ms=c.temps_ms;
            const bool habillage=!interruption && fps>30 && !lu && c.temps_ms>=debut+1000;
            if(habillage)interruption=c.temps_ms;
            suivi.Tour(c,habillage,[](std::uint32_t){return 0u;});
        }
        const unsigned depuis=interruption ? interruption : debut;
        CHECK((fps<=30 || interruption) && m.fautes.empty());
        const auto& s=suivi.suivis[1];
        if(cas==Cas::Ecart) {
            CHECK(s.aRepris && s.reprise>=depuis+6000 && m.Lignes("hnh_visible etat=reprise")==1);
            CHECK(!c.pantin[1].lo && !m.etres.count(70));
        } else {
            CHECK(s.aRetabli && s.retabli>=depuis+2000 && m.Lignes("hnh_visible etat=retabli")==1);
            CHECK(m.etres.count(70) && m.etres.at(70).visible && m.etres.at(70).alpha==255);
        }
    }
    g_m=nullptr;
    g_c=nullptr;
}

void Tout() {
    const auto avant = shvi::api();
    const shvi_api jeu = Interface();
    shvi::api() = &jeu;
    const char* const garde = std::getenv("SHVI_EXPERIMENTAL_VEHICLE");
    const std::string mot = garde ? garde : "";
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", "1");
    Severite();
    LectureCreationVoiture();
    VisibiliteEnContinu();
    PassagerProtege();
    {
        const auto soiree = std::make_unique<Soiree>();
        Soiree& s = *soiree;
        SeVoir(s);
        Coups(s);
        Ensemble(s);
        Ensemble2(s);
        PartirRevenir(s);
        MortAuVolant(s);
        Coupure(s);
        PassagerCoupe(s);
        Taxi(s);
        ChangerDePersonnage(s, 2);
        Recharger(s, 3, false);
        Recharger(s, 0, true);
        QuitterEnRoute(s);
        ChangerDePersonnage(s, 3);
        Arracher(s);
        Loin(s);
        Compagnon(s);
        Echange(s);
        VolantAussitot(s);
        NeufVoitures(s);
        FauxModeles(s);
        Explosions(s);
        Bornes(s);
        Fin(s);
        Encore(s);
        int appels = 0;
        for (int k = 0; k < kPcs; ++k) appels += s.P(k).monde.appels;
        std::printf("en ligne a quatre : %.0f s de partie, %d images, %d appels au jeu par image ; ecart au pire %.2f m a pied, %.2f m en voiture, %u ms de retard ; evenements refuses :", (s.cable.ms - 1000) / 1000.0, s.images,
                    appels / std::max(1, s.images), s.pireAPied, s.pireAssis, s.pireRetard);
        for (const auto& [r, n] : s.cable.refus) std::printf(" %d fois %d", n, r);
        std::printf("%s\n", s.cable.refus.empty() ? " aucun" : "");
        CHECK(s.cable.refus.empty());
    }
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", mot.c_str());
    shvi::api() = avant;
    g_m = nullptr;
    g_c = nullptr;
}

}  // namespace quatre
