// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : les autres joueurs dans mon monde. Un personnage du jeu par joueur present, neutre, qui ne decide rien seul et suit
// l'etat recu. Rien ne tourne sans partie en ligne (Contexte::api nul).
//
// Deux moities. Le haut decide (quelle tache, quand corriger, quand remettre en place) : des fonctions pures, essayees sans le jeu
// (tests/hnh_online_pantins_tests.hpp). Le bas parle au jeu, par les memes appels que le reste du menu.
//
// JAMAIS ESSAYE EN JEU. Les fonctions du jeu viennent de la table (nativedb, 1794606036) ; celles de confiance faible ou absentes sont
// laissees de cote, voir kPasSu.
#pragma once
#include "hnh_online_contexte.hpp"

#include <shvi/natives_full.hpp>
#include <shvi/shvi.hpp>

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>

namespace hnh_online::pantins {

// ------------------------------------------------------------------ ce qui decide, sans le jeu
enum class Allure : std::uint8_t { kArret = 0, kMarche = 1, kCourse = 2, kSprint = 3 };  // aussi le rapport d'allure donne au jeu
enum class Geste : std::uint8_t { kRien, kRester, kAller, kSauter, kMourir, kRevenir, kAssis };

inline constexpr float kLoin = 5.0f;        // ecart persistant a pied
inline constexpr float kRupture = 20.0f;    // un écart important doit lui aussi être confirmé
inline constexpr std::uint32_t kConfirmer = 1500; // ms sans progrès avant d'abandonner la marche
inline constexpr std::uint32_t kGel = 220, kRuptureMs = 320, kPorteMs = 350;
inline constexpr std::uint32_t kOrdreMin = 110;  // pas de réinitialisation de tâche sur chaque variation de vitesse
inline constexpr float kPres = 0.35f;       // a l'arret, assez pres : il ne bouge plus
inline constexpr float kHorizon = 0.72f;     // secondes : on vise la ou il sera, pour qu'il ne freine pas entre deux nouvelles
inline constexpr float kDevant = 1.5f;      // metres au moins devant lui, quand il bouge
inline constexpr float kTourner = 15.0f;    // degres de travers avant de le tourner, a l'arret
inline constexpr float kCadenceBas = 0.85f, kCadenceHaut = 1.15f;  // la meme limite que « Courir plus vite » dans le menu
inline constexpr std::uint32_t kRedire = 600;     // ms : la tache est redonnee au moins aussi souvent, en mouvement
inline constexpr std::uint32_t kEnLAir = 800;     // ms : pendant un saut, pas d'autre tache
inline constexpr std::uint32_t kRemettre = 1000;   // ms entre deux remises en place
inline constexpr std::uint32_t kReveiller = 1500; // ms entre deux retours a la vie

// Ce que le personnage d'ici fait vraiment, lu dans le jeu.
struct Vu {
    float pos[3] = {};
    float cap = 0;  // degres
    bool mort = false;
};
// Le dernier ordre donne a un personnage. Rien d'autre ne garde de souvenir.
struct Memoire {
    Geste geste = Geste::kRien;
    Allure allure = Allure::kArret;
    float but[3] = {};
    std::uint32_t quand = 0, saut = 0, replace = 0, reveil = 0, tourne = 0;
    float vise[3] = {};
    bool loin = false;
    std::uint32_t loinDepuis = 0, lecture = 0, porte = 0;
    bool observe = false, transition = false;
    float meilleur = 0, vx = 0, vy = 0, cible[3]={};
    bool transfert=false;
    std::uint32_t transfertDepuis=0;
    bool visait = false, sautait = false, aSaute = false, aReplace = false, aReveille = false, aTourne = false;
};
struct Ordre {
    Geste geste = Geste::kRien;
    Allure allure = Allure::kArret;
    float but[3] = {};
    float cap = 0;           // degres
    float cadence = 1.0f;
    bool nouveau = false;    // la tache est a donner maintenant
    bool replacer = false;   // le poser sur la position recue
    bool tourner = false;    // l'orienter vers « cap », sur place
    bool viser = false;      // l'arme pointee vers le point vise
};

inline float Carre(float v) { return v * v; }
inline float Plat(const float a[3], const float b[3]) { return std::sqrt(Carre(a[0] - b[0]) + Carre(a[1] - b[1])); }
inline float Loin(const float a[3], const float b[3]) { return std::sqrt(Carre(a[0] - b[0]) + Carre(a[1] - b[1]) + Carre(a[2] - b[2])); }
// De b vers a, entre -180 et 180.
inline float EcartDeCap(float a, float b) {
    float d = std::fmod(a - b, 360.0f);
    if (d > 180.0f) d -= 360.0f;
    if (d < -180.0f) d += 360.0f;
    return d;
}
inline float CapVers(const float de[3], const float vers[3]) {  // zero au nord, comme le jeu : atan2(-x, y)
    return std::atan2(-(vers[0] - de[0]), vers[1] - de[1]) * 57.29578f;
}

// Le reseau verifie deja ; le jeu verifie encore. Une position impossible ne deplace personne.
inline bool Sain(const HnhEtat& e) {
    for (int k = 0; k < 3; ++k)
        if (!std::isfinite(e.pos[k]) || !std::isfinite(e.vitesse[k]) || std::fabs(e.pos[k]) > 30000.0f || std::fabs(e.vitesse[k]) > 200.0f) return false;
    if (!std::isfinite(e.cap)) return false;
    if (e.drapeaux & HNH_VISE)
        for (float v : e.vise) if (!std::isfinite(v)) return false;
    return e.pos[0] != 0.0f || e.pos[1] != 0.0f || e.pos[2] != 0.0f;
}

// Les drapeaux d'abord, la vitesse ensuite. Avec une marge : a la limite, il ne change pas d'allure a chaque nouvelle.
inline Allure ChoisirAllure(std::uint32_t drapeaux, float vitesse, Allure avant) {
    if (drapeaux & HNH_SPRINTE) return Allure::kSprint;
    if (drapeaux & HNH_COURT) return Allure::kCourse;
    if (drapeaux & HNH_MARCHE) return Allure::kMarche;
    const auto marge = [avant](Allure a) { return avant >= a ? 0.8f : 1.2f; };
    if (vitesse >= 6.0f * marge(Allure::kSprint)) return Allure::kSprint;
    if (vitesse >= 2.5f * marge(Allure::kCourse)) return Allure::kCourse;
    if (vitesse >= 0.3f * marge(Allure::kMarche)) return Allure::kMarche;
    return Allure::kArret;
}

// En retard : un peu plus vite. En avance : un peu moins. Les jambes suivent, rien ne glisse.
inline float Cadence(const HnhEtat& e, const Vu& vu) {
    const float v = std::sqrt(Carre(e.vitesse[0]) + Carre(e.vitesse[1]));
    if (v < 0.3f) return 1.0f;
    const float retard = ((e.pos[0] - vu.pos[0]) * e.vitesse[0] + (e.pos[1] - vu.pos[1]) * e.vitesse[1]) / v;
    return std::clamp(1.0f + 0.15f * retard, kCadenceBas, kCadenceHaut);
}

inline Ordre Decider(const HnhEtat& e, const Vu& vu, Memoire& m, std::uint32_t t, bool stable=false) {
    Ordre o;
    o.cap = e.cap;
    const auto garder = [&] {
        m.geste = o.geste;
        m.allure = o.allure;
        std::memcpy(m.but, o.but, sizeof(m.but));
        if (o.nouveau) m.quand = t;
        return o;
    };
    std::memcpy(o.but, e.pos, sizeof(o.but));
    if (!Sain(e)) { o = Ordre{}; return o; }  // rien : il finit ce qu'il faisait, la memoire ne bouge pas

    const bool premier=!m.observe;
    const auto dt=t-m.lecture;
    const bool gel=!premier && dt>=kGel;
    m.observe=true;
    m.lecture=t;
    if (gel) {
        // La pause du PC ne compte jamais dans la confirmation d'un blocage.
        m.loin=false;
        m.vx=m.vy=0;
    }
    // Pendant une porte, immédiatement après une sortie ou pendant un choc,
    // les sièges et le jeu restent maîtres, même si la réplique paraît morte.
    if (e.vehicule || (e.drapeaux & (HNH_ENTRE|HNH_SORT))) {
        m.transition=true;
        m.porte=t;
    }
    if (m.transition && t-m.porte<kPorteMs && (e.drapeaux&HNH_VIVANT)) {
        // La marche précédente ne vaut plus à la sortie. Un rattrapage
        // engagé avant le trajet ne doit pas sauter sa nouvelle confirmation.
        m.sautait=m.visait=m.loin=m.transfert=m.aSaute=false;
        std::memcpy(m.cible,e.pos,sizeof(m.cible));
        m.vx=m.vy=0;
        o.geste=Geste::kAssis;
        o.nouveau=m.geste!=Geste::kAssis;
        return garder();
    }
    m.transition=false;
    if (!(e.drapeaux & HNH_VIVANT) || vu.mort) m.loin = false;
    if (!(e.drapeaux & HNH_VIVANT)) {
        o.geste = Geste::kMourir;
        o.nouveau = !vu.mort && (m.geste != Geste::kMourir || t - m.quand >= kReveiller);
        m.sautait = false;
        return garder();
    }
    if (vu.mort) {  // vivant la-bas, mort ici : il se releve, puis reprend sa place
        o.geste = Geste::kRevenir;
        if (!m.aReveille || t - m.reveil >= kReveiller) {
            o.nouveau = o.replacer = true;
            m.aReveille = true;
            m.reveil = t;
        }
        return garder();
    }
    const float plat = Plat(e.pos, vu.pos);
    const float ecart = Loin(e.pos, vu.pos);
    // Une destination explicitement changée alors que les relevés passent
    // normalement n'est pas le simple retard que l'on accumule après un gel.
    const bool deplace=!premier && !gel && m.geste!=Geste::kAssis && Loin(e.pos,m.cible)>4.0f;
    std::memcpy(m.cible,e.pos,sizeof(m.cible));
    const bool airborne=(e.drapeaux & (HNH_SAUTE|HNH_TOMBE|HNH_NAGE)) || (m.aSaute && t-m.saut<kEnLAir);
    if (gel || ecart<=1.5f || airborne) m.transfert=false;
    if (!m.transfert && !airborne && (ecart>=kRupture || (ecart>kLoin && deplace))) {
        m.transfert=true;
        m.transfertDepuis=t;
    }
    if (ecart <= kLoin || airborne) m.loin = false;
    else if (!m.loin || ecart+0.35f<m.meilleur) {
        // Tant qu'il rattrape son retard par ses propres pas, même lentement,
        // conserver la trajectoire. Les petits écarts de mesure ne suffisent pas.
        m.loin = true;
        m.loinDepuis = t;
        m.meilleur=ecart;
    }
    const bool rupture = ecart >= kRupture || std::fabs(e.pos[2] - vu.pos[2]) > kLoin;
    const auto delai=rupture ? kRuptureMs : kConfirmer;
    const bool transfertConfirme=m.transfert && t-m.transfertDepuis>=kRuptureMs;
    // En ligne stable le rattrapage reste une marche même en cas de rupture.
    // Ne jamais basculer en « arrivé » à cause d'un ordre interdit dans Faire.
    if (!stable && (transfertConfirme || (m.loin && ((premier && rupture) || t-m.loinDepuis>=delai))) &&
        (!m.aReplace || t-m.replace>=kRemettre)) {
        m.loin=m.transfert=false;
        o.replacer = true;
        m.aReplace = true;
        m.replace = t;
    }

    const bool saute = (e.drapeaux & HNH_SAUTE) != 0;
    const bool debut = saute && !m.sautait;
    m.sautait = saute;
    if (debut && (!m.aSaute || t - m.saut >= kEnLAir)) {
        o.geste = Geste::kSauter;
        o.nouveau = true;
        o.allure = m.allure;
        m.aSaute = true;
        m.saut = t;
        return garder();
    }
    if (m.geste == Geste::kSauter && t - m.saut < kEnLAir && !o.replacer) {
        o.geste = Geste::kSauter;
        o.allure = m.allure;
        return garder();
    }

    // Il se met a viser, il arrete, ou son point vise a bouge : la tache change.
    o.viser = (e.drapeaux & HNH_VISE) != 0;
    const bool viseAutrement = o.viser != m.visait || (o.viser && Loin(e.vise, m.vise) > 1.0f && t - m.quand >= 250);
    if (viseAutrement) {
        m.visait = o.viser;
        std::memcpy(m.vise, e.vise, sizeof(m.vise));
    }

    // Le noyau a déjà interpolé la position. Filtrer uniquement l'avance
    // du point de marche, sans retarder les arrêts ni les demi-tours.
    const float suivant=std::sqrt(Carre(e.vitesse[0])+Carre(e.vitesse[1]));
    const float alpha=suivant<0.15f || m.vx*e.vitesse[0]+m.vy*e.vitesse[1]<=0.0f ?
        1.0f : static_cast<float>(dt)/(70.0f+static_cast<float>(dt));
    m.vx+=alpha*(e.vitesse[0]-m.vx);
    m.vy+=alpha*(e.vitesse[1]-m.vy);
    const float v=std::sqrt(Carre(m.vx)+Carre(m.vy));
    o.allure = ChoisirAllure(e.drapeaux, v, m.allure);
    if (v < 0.15f) o.allure = Allure::kArret;  // une marche contre un mur ne marche pas
    if (o.allure == Allure::kArret) {
        const bool arrive = plat <= kPres || o.replacer || (m.geste == Geste::kRester && plat <= 2.0f * kPres);
        if (arrive) {
            o.geste = Geste::kRester;
            o.nouveau = m.geste != Geste::kRester || viseAutrement;
            float cap = e.cap;
            if (o.viser) cap = CapVers(e.pos, e.vise);
            o.cap = cap;
            if (!o.viser && std::fabs(EcartDeCap(cap, vu.cap)) > kTourner && (!m.aTourne || t - m.tourne >= 300)) {
                o.tourner = true;
                m.aTourne = true;
                m.tourne = t;
            }
            return garder();
        }
        o.allure = plat > 2.0f ? Allure::kCourse : Allure::kMarche;  // il finit son chemin a pied
        o.geste = Geste::kAller;
    } else {
        const float loin = std::clamp(v * kHorizon, kDevant, 4.0f);
        o.but[0] += m.vx / v * loin;
        o.but[1] += m.vy / v * loin;
        o.but[2] += std::clamp(e.vitesse[2]*kHorizon,-0.6f,0.6f);
        o.geste = Geste::kAller;
        o.cadence = Cadence(e, vu);
    }
    if (!o.replacer && !o.viser && !airborne && !saute && plat>2.0f) {
        const float retard=v<0.3f ? plat : ((e.pos[0]-vu.pos[0])*m.vx+(e.pos[1]-vu.pos[1])*m.vy)/v;
        if (retard>(m.allure==Allure::kSprint?3.0f:4.5f)) o.allure=Allure::kSprint;
        else if (retard>2.0f && o.allure==Allure::kMarche) o.allure=Allure::kCourse;
    }
    const float bouge = Loin(o.but, m.but);
    const bool oppose=(o.but[0]-vu.pos[0])*(m.but[0]-vu.pos[0])+(o.but[1]-vu.pos[1])*(m.but[1]-vu.pos[1])<0.0f;
    const bool change=m.allure!=o.allure || bouge>std::max(0.75f,0.35f*v);
    o.nouveau = o.replacer || viseAutrement || m.geste!=Geste::kAller || gel || t-m.quand>=kRedire ||
        (change && (oppose || t-m.quand>=kOrdreMin));
    if (!o.nouveau) std::memcpy(o.but, m.but, sizeof(o.but));  // le but garde est celui que le jeu suit
    return garder();
}

// ------------------------------------------------------------------ ce qui parle au jeu
namespace A = shvi::nativedb::all;
using Ref = shvi_entity_ref;
using shvi::nativedb::Vec3;

// Absent de la table ou de confiance faible : jamais appele ici. Le rendu (rendus/online-pantins.md) dit pourquoi.
inline constexpr const char* kPasSu[] = {"IS_PED_DUCKING", "TASK_DUCK", "TASK_SHOOT_WITH_WEAPON", "TASK_GO_STRAIGHT_TO_COORD", "SET_PED_FLEE_ATTRIBUTES", "RESURRECT_PED"};
// Sans une seule d'elles, personne n'apparait.
inline constexpr const char* kIlFaut[] = {
    "IS_MODEL_VALID", "IS_MODEL_A_PED",
    "REQUEST_MODEL", "HAS_MODEL_LOADED", "SET_MODEL_AS_NO_LONGER_NEEDED", "GET_ENTITY_MODEL", "DOES_ENTITY_EXIST", "GET_ENTITY_COORDS", "GET_ENTITY_HEADING",
    "SET_ENTITY_COORDS_NO_OFFSET", "SET_ENTITY_HEADING", "IS_PED_DEAD_OR_DYING", "SET_ENTITY_HEALTH", "GET_ENTITY_MAX_HEALTH", "SET_ENTITY_AS_MISSION_ENTITY", "DELETE_PED",
    "SET_BLOCKING_OF_NON_TEMPORARY_EVENTS", "SET_PED_KEEP_TASK", "GET_PED_RELATIONSHIP_GROUP_HASH", "SET_PED_RELATIONSHIP_GROUP_HASH", "TASK_GO_TO_COORD_ANY_MEANS",
    "TASK_STAND_STILL", "TASK_TURN_PED_TO_FACE_COORD", "TASK_JUMP", "SET_PED_MOVE_RATE_OVERRIDE", "SET_PED_DESIRED_MOVE_BLEND_RATIO"};

inline constexpr float kRad = 0.017453292f, kDeg = 57.29578f;  // le jeu compte les caps en radians
inline bool Quelquun(const Ref& r) { return r.lo != 0 || r.hi != 0; }
inline bool Meme(const Ref& a, const Ref& b) { return a.lo == b.lo && a.hi == b.hi; }
inline Vec3 V(const float p[3]) { return Vec3{p[0], p[1], p[2], 0.0f}; }
inline bool La(const char* nom) { return shvi::native_exists(nom); }
// Les modeles ont 64 bits ; les appels tout faits n'en gardent que la moitie.
inline std::uint64_t Modele(const Ref& r) { return shvi::invoke<std::uint64_t>(shvi::sdk::EngineHash("GET_ENTITY_MODEL"), r.lo, r.hi); }
#if defined(_MSC_VER)
inline bool Lire(std::uint64_t ou, void* dans, std::size_t n) {  // un objet de script qui n'est pas a nous : il peut avoir disparu
    __try {
        std::memcpy(dans, reinterpret_cast<const void*>(static_cast<std::uintptr_t>(ou)), n);
        return true;
    } __except (1) {
        return false;
    }
}
#else
inline bool Lire(std::uint64_t, void*, std::size_t) { return false; }
#endif

// Mon etat, a envoyer. Sans personnage : tout a zero, que l'autre cote refuse (Sain).
inline HnhEtat lire_moi(const Contexte& c) {
    HnhEtat e{};
    e.temps_ms = c.temps_ms;
    const Ref moi = Quelquun(c.moi) ? c.moi : A::PLAYER_PED_ID();
    if (!Quelquun(moi)) return e;
    const Vec3 p = A::GET_ENTITY_COORDS(moi, true);
    const Vec3 v = shvi::invoke<Vec3>(shvi::sdk::EngineHash("GET_ENTITY_SPEED_VECTOR"), moi.lo, moi.hi, false);  // la vraie signature : l'entite, puis un oui ou non
    e.pos[0] = p.x; e.pos[1] = p.y; e.pos[2] = p.z;
    e.vitesse[0] = v.x; e.vitesse[1] = v.y; e.vitesse[2] = v.z;
    e.cap = A::GET_ENTITY_HEADING(moi) * kDeg;
    e.modele = Modele(moi);
    const auto si = [&](const char* nom, std::uint32_t bit, auto appel) { if (La(nom) && appel(moi)) e.drapeaux |= bit; };
    if (!A::IS_PED_DEAD_OR_DYING(moi, true)) e.drapeaux |= HNH_VIVANT;
    si("IS_PED_WALKING", HNH_MARCHE, [](const Ref& r) { return A::IS_PED_WALKING(r); });
    si("IS_PED_RUNNING", HNH_COURT, [](const Ref& r) { return A::IS_PED_RUNNING(r); });
    si("IS_PED_SPRINTING", HNH_SPRINTE, [](const Ref& r) { return A::IS_PED_SPRINTING(r); });
    si("IS_PED_JUMPING", HNH_SAUTE, [](const Ref& r) { return A::IS_PED_JUMPING(r); });
    si("IS_PED_FALLING", HNH_TOMBE, [](const Ref& r) { return A::IS_PED_FALLING(r); });
    si("IS_PED_SWIMMING", HNH_NAGE, [](const Ref& r) { return A::IS_PED_SWIMMING(r); });
    si("IS_PED_SHOOTING", HNH_TIRE, [](const Ref& r) { return A::IS_PED_SHOOTING(r); });
    si("IS_PED_IN_MELEE_COMBAT", HNH_FRAPPE, [](const Ref& r) { return A::IS_PED_IN_MELEE_COMBAT(r); });
    si("IS_PED_RELOADING", HNH_RECHARGE, [](const Ref& r) { return A::IS_PED_RELOADING(r); });
    si("IS_PED_GETTING_INTO_A_VEHICLE", HNH_ENTRE, [](const Ref& r) { return A::IS_PED_GETTING_INTO_A_VEHICLE(r); });
    si("IS_PED_JUMPING_OUT_OF_VEHICLE", HNH_SORT, [](const Ref& r) { return A::IS_PED_JUMPING_OUT_OF_VEHICLE(r); });
    if (!ModeStable() && La("IS_PLAYER_FREE_AIMING") && La("GET_PLAYER_INDEX") && A::IS_PLAYER_FREE_AIMING(A::GET_PLAYER_INDEX())) {
        const Vec3 d = A::GET_ENTITY_FORWARD_VECTOR(moi);  // devant lui, a plat : la hauteur visee n'est pas lue
        e.drapeaux |= HNH_VISE;
        e.vise[0] = p.x + d.x * 20.0f; e.vise[1] = p.y + d.y * 20.0f; e.vise[2] = p.z + d.z * 20.0f;
    }
    // Une lecture de main pendant un tir ou un changement d'arme n'est pas
    // nécessaire pour dessiner la réplique. La prochaine lecture à pied fait foi.
    const bool interrompre=ModeStable() && (!(e.drapeaux&HNH_VIVANT) ||
        (e.drapeaux&(HNH_TIRE|HNH_RECHARGE|HNH_FRAPPE|HNH_ENTRE|HNH_SORT)));
    if (!interrompre && La("GET_CURRENT_PED_WEAPON")) {
        alignas(16) std::uint64_t h[2] = {};
        A::GET_CURRENT_PED_WEAPON(moi, shvi_p2u(h), 0, false);
        e.arme = static_cast<std::uint32_t>(h[0]);
    }
    const std::int32_t plein = A::GET_ENTITY_MAX_HEALTH(moi, false), reste = A::GET_ENTITY_HEALTH(moi);
    if (plein > 0) e.sante = static_cast<std::uint16_t>(std::clamp<std::int64_t>(std::int64_t{1000} * reste / plein, 0, 1000));
    e.siege = -1;
    if (La("GET_VEHICLE_PED_IS_USING")) {
        const Ref auto_ = A::GET_VEHICLE_PED_IS_USING(moi, false);
        if (Quelquun(auto_) && A::DOES_ENTITY_EXIST(auto_) && La("GET_PED_IN_VEHICLE_SEAT") && La("GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS")) {
            // Le jeu peut deja renvoyer le vehicule pendant l'animation de la portiere.
            // Pas de conducteur implicite et jamais une lecture hors de la capacite reelle.
            const auto places=std::clamp(A::GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS(auto_),0,15);
            for (std::uint32_t n=1;n<=HNH_VEHICULES;++n) if (Meme(c.vehicule[n],auto_)) {
                for (int siege=-1;siege<places;++siege) if (Meme(A::GET_PED_IN_VEHICLE_SEAT(auto_,siege),moi)) {
                    e.siege=siege;
                    e.vehicule=n;
                    break;
                }
                break;
            }
        }
    }
    return e;
}

enum class Phase : std::uint8_t { kAucun, kModele, kCreation, kPreparation, kLa };
struct Attente {
    std::uint64_t tache = 0, attache = 0, modele = 0;
    std::uint32_t depuis = 0, vuA=0;
    Ref candidat{};
};
// Le flux de présence précède parfois l'état de jeu. Attendre deux états
// distincts du même modèle, sans extrapoler depuis l'ancien occupant.
struct Arrivant {
    std::uint64_t modele=0;
    std::uint32_t debut=0, dernier=0, echantillon=0;
    bool pret=false;
    bool Observer(const HnhEtat& e, std::uint32_t t) {
        if(!modele || e.modele!=modele || t-dernier>500u) {
            *this={e.modele,t,t,e.temps_ms,false};
            return false;
        }
        dernier=t;
        if(t-debut>=180u && echantillon!=e.temps_ms) pret=true;
        return pret;
    }
};
inline bool Confirme(Attente& a,const Ref& lu,std::uint32_t t) {
    if(!Quelquun(lu)){a.candidat={};return false;}
    if(!Meme(a.candidat,lu)){a.candidat=lu;a.vuA=t;return false;}
    return t-a.vuA>=48u;
}
// Une seule demande à la fois sur un personnage répliqué. Le don est
// asynchrone : vérifier la possession avant de demander la prise en main,
// puis lire la main réelle. Aucun projectile ou stock de munitions n'est créé.
struct MainDistante {
    std::uint32_t cible=0, depuis=0, lu=0, delai=0, donneA=0, prisA=0, noteA=0;
    unsigned dons=0, prises=0;
    bool recue=false, controle=false, donne=false, confirmee=false, note=false;
    const char* dernier=nullptr;
    bool Echeance(std::uint32_t cle,std::uint32_t t) {
        if(!recue || cible!=cle) {
            recue=true; cible=cle; depuis=t;
            dons=prises=0;
            confirmee=false;
            delai=100; // éviter la rafale d'appels si l'autre change plusieurs fois d'avis
        }
        if((controle && t-lu<delai) || t-depuis<60u) return false;
        controle=true;lu=t;delai=100u;
        return true;
    }
    void Signaler(const char* etat,std::uint32_t t) {
        if(note && ((dernier==etat && t-noteA<15000u) || t-noteA<200u))return;
        note=true;dernier=etat;noteA=t;
        Noter("hnh_arme etat=%s",etat);
    }
    bool PeutDonner(std::uint32_t t) const {
        return dons<2 && (!donne || t-donneA>=3000u);
    }
    bool PeutEquiper(std::uint32_t t) const {
        return !prises || t-prisA>=(prises<4u?250u:3000u);
    }
};
inline bool SacsDistincts(std::int32_t local,std::int32_t copie) {
    return local && copie && local!=-1 && copie!=-1 && local!=copie;
}
struct Corps {
    Phase phase = Phase::kAucun;
    Ref ped{};
    Attente attente;
    std::uint64_t modele = 0, annonce = 0;  // annonce : ce que dit l'autre PC. modele : ce que mon jeu fait naitre, le meme ou, refuse, le mien
    std::uint32_t depuis = 0, prochain = 0, frais = 0;
    int refus = 0;
    MainDistante suiviArme{};
    Arrivant arrivant{};
    std::uint32_t modeleVerifieA=0;
    bool prepare=false,ordreMarche=false;
    Arrivant changement{};
    std::uint32_t derniereRupture=0;
    bool repris=false;
    bool attend = false;
    Memoire m;
};
struct Tout {
    Corps corps[HNH_JOUEURS];
    Attente orphelins[16];  // une creation abandonnee en route : son personnage sera retire des qu'il arrive. Ils survivent a la partie.
    std::uint32_t demandeA=0, voitureA=0, voitureDepuis=0;
    bool demande=false, voiture=false;
    int su = 0;
    const char* manque = nullptr;  // la fonction que ce jeu n'a pas : personne n'apparait
};
inline Tout g;
// Espacer les demandes des deux pools. Une tâche anormalement longue
// n'immobilise pas les autres joueurs pendant toute sa durée de vie.
inline bool EnCreation(std::uint32_t t) {
    if(!ModeStable())return false;
    if(g.demande && t-g.demandeA<160u)return true;
    for(const auto& p:g.corps) if(p.phase==Phase::kCreation && t-p.depuis<900u)return true;
    return false;
}
inline void VoitureEnCreation(std::uint32_t t) {
    if(!g.voiture || t-g.voitureA>250u)g.voitureDepuis=t;
    g.voiture=true;g.voitureA=t;
}
inline bool VoitureOccupee(std::uint32_t t) {
    return ModeStable() && g.voiture && t-g.voitureA<160u && t-g.voitureDepuis<900u;
}
inline bool DejaPris(const Ref& r,const Corps* sauf=nullptr) {
    if(!Quelquun(r))return false;
    for(const auto& p:g.corps)
        if(&p!=sauf && (p.phase==Phase::kLa || p.phase==Phase::kPreparation) && Meme(r,p.ped))return true;
    return false;
}
inline constexpr std::uint32_t kAbandon = 20000;   // ms : une creation qui n'arrive pas est abandonnee, et redemandee
inline constexpr std::uint32_t kOrphelin = 600000;  // ms : au-dela, le jeu ne le fera plus
inline constexpr std::uint32_t kChanger = 2000;    // ms : il change de personnage, son corps est refait, mais pas plus souvent

inline Ref corps(std::uint32_t place) { return place < HNH_JOUEURS && g.corps[place].phase == Phase::kLa ? g.corps[place].ped : Ref{}; }

inline bool PeutCreer() {
    if (!g.su) {
        g.su = 1;
        for (const char* n : kIlFaut)
            if (!La(n)) {
                Noter("pantins : la fonction %s manque a ce jeu, personne n'apparaitra", n);
                g.su = -1;
                g.manque = n;
            }
    }
    return g.su > 0;
}
inline const char* Manque() { return g.su < 0 ? g.manque : nullptr; }
// Chaque creation en cours doit pouvoir etre abandonnee sans etre perdue de vue. Plus de place : ce jeu ne finit plus rien, on ne lui demande plus rien.
inline bool Place() {
    return std::count_if(std::begin(g.orphelins), std::end(g.orphelins), [](const Attente& o) { return !o.attache; }) >= static_cast<int>(HNH_JOUEURS);
}
inline void Lacher(Attente& a) {
    if (a.attache) shvi::script_object_unpin(a.attache);
    a = Attente{};
}
// 1 : il est la. 0 : pas encore. -1 : le jeu a refuse.
inline int Arrive(const Attente& a, Ref* fait) {
    std::uint64_t q[7] = {};
    if (!a.attache) return -1;
    if (!Lire(a.tache, q, sizeof(q))) return 0; // une lecture impossible ne prouve pas l'échec
    *fait = Ref{q[5], q[6]};
    if (Quelquun(*fait)) return 1;
    return ((q[2] >> 16) & 0xFF) == 5 ? -1 : 0;
}
inline void Supprimer(Ref ped,std::uint64_t attendu=0) {
    if (!Quelquun(ped) || !A::DOES_ENTITY_EXIST(ped)) return;
    if (ModeStable()) {
        // Ne pas reprendre la propriété d'une entité en cours de retrait.
        const Ref local = A::PLAYER_PED_ID();
        if (!Quelquun(local) || Meme(local,ped) || (attendu && Modele(ped)!=attendu)) return;
    } else A::SET_ENTITY_AS_MISSION_ENTITY(ped, true, true);
    A::DELETE_PED(shvi_p2u(&ped));
}
inline void RendreModele(std::uint64_t modele) { if (modele) shvi::invoke<void>(shvi::sdk::EngineHash("SET_MODEL_AS_NO_LONGER_NEEDED"), modele); }
inline void Retirer(Corps& p) {
    if (p.phase == Phase::kModele) RendreModele(p.modele);
    if (p.phase == Phase::kCreation) {
        bool range = false;
        p.attente.modele = p.modele;  // rendu quand la creation sera finie, pas pendant
        for (Attente& o : g.orphelins) if (!o.attache) { o = p.attente; range = true; break; }
        if (!range) Lacher(p.attente);
    }
    if ((p.phase == Phase::kLa || p.phase==Phase::kPreparation) && !DejaPris(p.ped,&p)) Supprimer(p.ped,p.modele);
    p = Corps{};
}
// Vrai tant qu'il en reste un. A appeler aussi apres la partie, jusqu'a ce que ce soit faux.
inline bool finir(std::uint32_t t) {
    bool reste = false;
    for (Attente& o : g.orphelins) {
        Ref fait{};
        if (!o.attache) continue;
        if (!o.depuis) o.depuis = t ? t : 1;
        const int a = Arrive(o, &fait);
        if (a == 0 && t - o.depuis < kOrphelin) { reste = true; continue; }
        if (a>0 && ModeStable() && !Confirme(o,fait,t) && t-o.depuis<kOrphelin) { reste=true;continue; }
        if (a > 0 && !DejaPris(fait)) Supprimer(fait,o.modele);
        RendreModele(o.modele);
        Lacher(o);
    }
    return reste;
}
// Le meme chemin que « Faire apparaitre une personne » du menu : la fonction de script du jeu, qui rend une tache a suivre.
inline HnhEtat ALaPortiere(HnhEtat e) {
    if(!e.vehicule) return e;
    // Le conducteur doit pouvoir apparaître avant sa voiture. Ne jamais le
    // créer au centre du véhicule annoncé, même s'il n'existe pas encore ici.
    const float v=std::hypot(e.vitesse[0],e.vitesse[1]);
    const float dx=v>2.f ? e.vitesse[1]/v : std::cos(e.cap*kRad);
    const float dy=v>2.f ? -e.vitesse[0]/v : std::sin(e.cap*kRad);
    const float cote=(e.siege==-1 || e.siege==1) ? -3.1f : 3.1f;
    const float arriere=e.siege>0 ? 1.4f : 0.f;
    e.pos[0]+=dx*cote+dy*arriere;
    e.pos[1]+=dy*cote-dx*arriere;
    return e;
}
inline bool APortee(const Vec3& local,const HnhEtat& e) {
    const float x=local.x-e.pos[0], y=local.y-e.pos[1], z=local.z-e.pos[2];
    return (local.x!=0.f || local.y!=0.f || local.z!=0.f) && x*x+y*y+z*z<320.f*320.f;
}
inline bool Creer(Corps& p, const HnhEtat& e) {
    std::uint64_t a[13] = {};
    a[0] = p.modele;
    a[1] = shvi_f2u(e.pos[0]) | (shvi_f2u(e.pos[1]) << 32);
    a[2] = shvi_f2u(e.pos[2]);
    a[3] = shvi_f2u(e.cap * kRad);
    a[6] = a[10] = 1;
    p.attente = Attente{};
    if (shvi::script_function_call(0x48391B87u, 0x18247u, a, 13, &p.attente.tache, 1) != SHVI_OK || !p.attente.tache) return false;
    if (shvi::script_object_pin(p.attente.tache, &p.attente.attache) != SHVI_OK || !p.attente.attache) { p.attente = Attente{}; return false; }
    return true;
}
inline void Preparer(Corps& p, const Contexte& c) {
    if (!ModeStable()) A::SET_ENTITY_AS_MISSION_ENTITY(p.ped, true, true);               // le jeu ne le range pas avec les passants
    A::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS(p.ped, true);             // ni peur, ni fuite, ni bagarre de son propre chef
    A::SET_PED_KEEP_TASK(p.ped, true);
    const Ref moi = Quelquun(c.moi) ? c.moi : A::PLAYER_PED_ID();
    if (Quelquun(moi)) A::SET_PED_RELATIONSHIP_GROUP_HASH(p.ped, A::GET_PED_RELATIONSHIP_GROUP_HASH(moi));  // police et passants le voient comme moi
}
inline void Plus_tard(Corps& p, std::uint32_t t, std::uint32_t attendre) {
    const int refus = p.refus + 1;
    p = Corps{};
    p.refus = refus;
    p.attend = true;
    p.depuis = t;
    p.prochain = attendre;
}
inline void Faire(Corps& p, const HnhEtat& e, const Ordre& o) {
    const Ref ped = p.ped;
    if (!ModeStable() && o.replacer && !(e.drapeaux & (HNH_ENTRE|HNH_SORT))) {
        A::SET_ENTITY_COORDS_NO_OFFSET(ped, V(e.pos), false, false, false, -1.0f);
        A::SET_ENTITY_HEADING(ped, e.cap * kRad);
    }
    // Le motif de tir de la tâche de visée n'a pas de sémantique vérifiée.
    // En mode stable l'arme reste visuelle, sans ordre de viser ou de tirer.
    const bool viser = !ModeStable() && o.viser && La("TASK_GO_TO_COORD_WHILE_AIMING_AT_COORD");
    // Deux nombres a virgule, trois entiers a zero, personne : l'ordre des cases est lu dans le programme (0x44C5F80), leur sens non.
    const auto marcherEnVisant = [&] { p.ordreMarche=true;A::TASK_GO_TO_COORD_WHILE_AIMING_AT_COORD(ped, V(o.but), V(e.vise), 1.0f, 0.5f, 0, 0, 0, Ref{}); };
    switch (o.geste) {
        case Geste::kMourir:
            if (o.nouveau) A::SET_ENTITY_HEALTH(ped, 0, Ref{}, false, false);
            break;
        case Geste::kSauter:
            if (o.nouveau) A::TASK_JUMP(ped, true);
            break;
        case Geste::kRester:
            if (viser) {
                if (o.nouveau) marcherEnVisant();
            } else if (o.tourner) {
                const float a = o.cap * kRad;
                A::TASK_TURN_PED_TO_FACE_COORD(ped, Vec3{e.pos[0] - std::sin(a) * 5.0f, e.pos[1] + std::cos(a) * 5.0f, e.pos[2], 0.0f}, 700);
            } else if (o.nouveau) {A::TASK_STAND_STILL(ped, -1);p.ordreMarche=false;}
            break;
        case Geste::kAller: {
            const float allure = static_cast<float>(o.allure);
            if (o.nouveau) {p.ordreMarche=true;viser ? marcherEnVisant() : A::TASK_GO_TO_COORD_ANY_MEANS(ped, V(o.but), allure, Ref{}, false, 0, -1.0f);}
            if (!viser) A::SET_PED_DESIRED_MOVE_BLEND_RATIO(ped, allure);
            A::SET_PED_MOVE_RATE_OVERRIDE(ped, o.cadence);
            break;
        }
        case Geste::kRien: case Geste::kRevenir: case Geste::kAssis: break;
    }
}
// Le registre peut passer à « à pied » avant que le moteur ait fini
// l'animation de sortie ou le retrait d'une épave.
inline bool EncoreAssis(const Ref& ped) {
    return La("GET_VEHICLE_PED_IS_USING") && Quelquun(A::GET_VEHICLE_PED_IS_USING(ped,false));
}
// Le jeu peut déjà avoir pris la main sur l'animation sans renvoyer de
// voiture, y compris si l'accord réseau et le geste arrivent dans le désordre.
inline bool OccupeParUnePorte(const Ref& ped) {
    return EncoreAssis(ped) || (La("IS_PED_GETTING_INTO_A_VEHICLE") && A::IS_PED_GETTING_INTO_A_VEHICLE(ped));
}
inline bool RepliqueAPied(const Contexte& c,std::uint32_t j,const Corps& p,const HnhEtat& e) {
    return c.api && j<HNH_JOUEURS && j!=c.ma_place && c.ma_place<HNH_JOUEURS &&
        &p==&g.corps[j] && p.phase==Phase::kLa && Quelquun(p.ped) && Quelquun(c.moi) &&
        !Meme(c.moi,p.ped) && Meme(c.pantin[j],p.ped) && (c.presents&(1u<<j)) && c.frais[j] &&
        e.modele && e.modele==p.annonce && (e.drapeaux&HNH_VIVANT) &&
        !(e.drapeaux&(HNH_ENTRE|HNH_SORT|HNH_PAUSE|HNH_NAGE|HNH_TOMBE|HNH_TIRE|HNH_RECHARGE|HNH_FRAPPE)) &&
        !(c.etat[c.ma_place].drapeaux&(HNH_TIRE|HNH_RECHARGE|HNH_FRAPPE)) &&
        !p.m.transition && !e.vehicule && !c.assis[j];
}
inline void Armer(const Contexte& c,std::uint32_t j,Corps& p,const HnhEtat& e) {
    if(!RepliqueAPied(c,j,p,e))return;
    const auto t=c.temps_ms;
    const std::uint32_t cle=e.arme;
    auto& suivi=p.suiviArme;
    if(!suivi.Echeance(cle,t))return;
    // Un paquet sans donnée ne demande pas une arme de substitution.
    if(!cle){suivi.delai=1000u;suivi.Signaler("absente",t);return;}
    if(!La("GET_CURRENT_PED_WEAPON") || !La("SET_CURRENT_PED_WEAPON") ||
       !La("HAS_PED_GOT_WEAPON") || !La("IS_WEAPON_VALID") || !La("PLAYER_PED_ID")) {
        suivi.delai=3000u;suivi.Signaler("indisponible",t);return;
    }
    if(!Meme(A::PLAYER_PED_ID(),c.moi) || !A::DOES_ENTITY_EXIST(p.ped) ||
       Modele(p.ped)!=p.modele || A::IS_PED_DEAD_OR_DYING(p.ped,true) ||
       OccupeParUnePorte(p.ped))return;
    alignas(16) std::uint64_t h[2] = {};
    A::GET_CURRENT_PED_WEAPON(p.ped,shvi_p2u(h),0,false);
    if(static_cast<std::uint32_t>(h[0])==cle) {
        suivi.delai=1000u;
        if(!suivi.confirmee) suivi.Signaler("main",t);
        suivi.confirmee=true;suivi.prises=0;
        return;
    }
    suivi.confirmee=false;
    if(!A::IS_WEAPON_VALID(cle)) {suivi.delai=3000u;suivi.Signaler("invalide",t);return;}
    if(A::HAS_PED_GOT_WEAPON(p.ped,cle,0,false)) {
        suivi.delai=250u;
        if(!suivi.PeutEquiper(t))return;
        if(suivi.prises<4u) ++suivi.prises;
        suivi.prisA=t;
        A::SET_CURRENT_PED_WEAPON(p.ped,cle,true,0,false,false,4);
        suivi.Signaler(suivi.prises==4u?"non_confirmee":"equipement",t);
        return;
    }
    // Ne jamais ajouter quoi que ce soit au joueur local, même si les
    // deux personnages sont du même modèle et partagent un inventaire.
    if(!suivi.PeutDonner(t)) {
        if(suivi.dons>=2u && t-suivi.donneA>=3000u){suivi.delai=1000u;suivi.Signaler("non_recue",t);}
        return;
    }
    if(!La("HNH_GIVE_ITEM") || !La("_INVENTORY_GET_INVENTORY_ID_FROM_PED") ||
       !A::DOES_ENTITY_EXIST(c.moi) ||
       !SacsDistincts(A::_INVENTORY_GET_INVENTORY_ID_FROM_PED(c.moi),
                      A::_INVENTORY_GET_INVENTORY_ID_FROM_PED(p.ped))) {
        suivi.delai=1000u;suivi.Signaler("inventaire",t);return;
    }
    ++suivi.dons;suivi.donne=true;suivi.donneA=t;
    const auto code=shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_GIVE_ITEM"),p.ped.lo,p.ped.hi,cle,0u,1);
    suivi.Signaler(code==1?"demande":"refuse",t);
}
// En cas d'accord de siège dans cette même image, la marche ordonnée
// avant que la réponse ne parvienne au menu est encore active. N'arrêter
// que cette tâche, sur notre propre réplique, hors de toute portière.
inline void FinDeMarche(const Contexte& c,std::uint32_t j,const Ref& ped) {
    if(j>=HNH_JOUEURS || j==c.ma_place || !Quelquun(ped) || Meme(ped,c.moi) ||
       !Meme(c.pantin[j],ped) || !Meme(corps(j),ped))return;
    Corps& p=g.corps[j];
    if(!p.ordreMarche || !A::DOES_ENTITY_EXIST(ped)) return;
    // Si le jeu anime déjà la portière, notre marche a été remplacée.
    // Ne jamais répéter la vérification à chaque image pendant tout le trajet.
    p.ordreMarche=false;
    if(OccupeParUnePorte(ped) || Modele(ped)!=p.modele || A::IS_PED_DEAD_OR_DYING(ped,true))return;
    A::TASK_STAND_STILL(ped,120);
}
inline void Avancer(const Contexte& c, std::uint32_t place, Corps& p) {
    const std::uint32_t t = c.temps_ms;
    HnhEtat e = c.etat[place];
    // Réserver la transition dès l'annonce du véhicule à distance. Une
    // réplique ne doit pas tenter de rattraper une voiture à pied.
    if (c.assis[place]) e.vehicule=c.assis[place];
    const bool bon = c.frais[place] && Sain(e) && e.modele;
    switch (p.phase) {
        case Phase::kAucun:
            if (!bon || !(e.drapeaux & HNH_VIVANT) || (e.drapeaux&HNH_PAUSE)) { p.arrivant={};return; }
            if (ModeStable() && !p.arrivant.Observer(e,t)) return;
            if(ModeStable() && (!A::DOES_ENTITY_EXIST(c.moi) || !APortee(A::GET_ENTITY_COORDS(c.moi,false),e))) {
                p.arrivant={};
                return;
            }
            if ((p.attend && t - p.depuis < p.prochain) || !Place()) return;
            p.attend = false;
            p.annonce = e.modele;
            p.modele = Est("IS_MODEL_A_PED", e.modele) ? e.modele : Modele(c.moi);  // refuse : le mien, que ce jeu montre deja
            if (p.modele != p.annonce && !p.refus)
                Noter("pantins : joueur %u, le modele 0x%llX n'est pas un personnage de ce jeu : il prend le mien", place, static_cast<unsigned long long>(p.annonce));
            if (!p.modele) return Plus_tard(p, t, 10000);
            p.depuis = t;
            p.phase = Phase::kModele;
            shvi::invoke<void>(shvi::sdk::EngineHash("REQUEST_MODEL"), p.modele, false);
            return;
        case Phase::kModele:
            if (!bon) {if(t-p.depuis>=10000u) Retirer(p);return;}
            if(e.modele!=p.annonce || !(e.drapeaux&HNH_VIVANT)){Retirer(p);return;}
            if(e.drapeaux&HNH_PAUSE) return;
            if ((shvi::invoke<std::uint64_t>(shvi::sdk::EngineHash("HAS_MODEL_LOADED"), p.modele) & 0xFF) == 0) {
                if (t - p.depuis < 10000) return;
                Noter("pantins : joueur %u, le modele 0x%llX ne se charge pas", place, static_cast<unsigned long long>(p.modele));
                Retirer(p);
                return Plus_tard(p, t, 10000);
            }
            if (EnCreation(t) || VoitureOccupee(t))return;
            if(ModeStable() && (!Quelquun(c.moi) || !A::DOES_ENTITY_EXIST(c.moi)))return;
            g.demande=true;g.demandeA=t;
            if(ModeStable() && !APortee(A::GET_ENTITY_COORDS(c.moi,false),e)){Retirer(p);return;}
            if (!Creer(p, ModeStable()?ALaPortiere(e):e)) {
                const int refus = p.refus;
                Retirer(p);
                p.refus = refus;
                return Plus_tard(p, t, refus < 30 ? 100 : 5000);  // le jeu refuse selon le fil de script du moment : redemander
            }
            p.phase = Phase::kCreation;
            p.depuis = t;
            Noter("hnh_arrivee creation=1");
            return;
        case Phase::kCreation: {
            Ref fait{};
            if(bon && (e.modele!=p.annonce || !(e.drapeaux&HNH_VIVANT))){Retirer(p);return;}
            const int a = Arrive(p.attente, &fait);
            if(a==0)p.attente.candidat={};
            if (a == 0 || (a>0 && ModeStable() && !Confirme(p.attente,fait,t))) {
                if (t - p.depuis < kAbandon) return;
                Noter("pantins : joueur %u, son personnage n'est pas arrive en vingt secondes : redemande", place);
                Retirer(p);
                return Plus_tard(p, t, 10000);
            }
            Lacher(p.attente);
            shvi::invoke<void>(shvi::sdk::EngineHash("SET_MODEL_AS_NO_LONGER_NEEDED"), p.modele);
            if (a < 0) return Plus_tard(p, t, p.refus < 30 ? 100 : 5000);
            if (!Quelquun(fait) || Meme(fait,c.moi) || DejaPris(fait,&p) || !A::DOES_ENTITY_EXIST(fait) ||
                (ModeStable() && Modele(fait)!=p.modele)) {
                Noter("hnh_arrivee refuse=1");
                return Plus_tard(p,t,500);
            }
            p.ped = fait;
            p.phase = Phase::kPreparation;
            p.depuis = t;
            p.refus = 0;
            return;
        }
        case Phase::kPreparation:
            // Ne jamais asseoir, armer ou habiller une référence sur sa première image.
            if(!bon || (e.drapeaux&HNH_PAUSE) || !Quelquun(c.moi)){
                if(t-p.depuis>=3000u) Retirer(p);
                return;
            }
            if(e.modele!=p.annonce || !(e.drapeaux&HNH_VIVANT)){Retirer(p);return;}
            if(ModeStable() && t-p.depuis<96u)return;
            if(Meme(p.ped,c.moi) || DejaPris(p.ped,&p) || !A::DOES_ENTITY_EXIST(p.ped) ||
               (ModeStable() && Modele(p.ped)!=p.modele)){
                Noter("hnh_arrivee refuse=1");
                return Plus_tard(p,t,500);
            }
            if(!A::DOES_ENTITY_EXIST(c.moi))return;
            if(ModeStable() && !APortee(A::GET_ENTITY_COORDS(c.moi,false),e)){Retirer(p);return;}
            if(!p.prepare) {
                Preparer(p,c);
                p.prepare=true;
                return;
            }
            p.modeleVerifieA=t;
            p.phase=Phase::kLa;
            p.frais=t;
            Noter("hnh_arrivee pret=1");
            return;
        case Phase::kLa: break;
    }
    if (!Quelquun(p.ped) || Meme(p.ped,c.moi) || !A::DOES_ENTITY_EXIST(p.ped)) { p.phase = Phase::kAucun; return Plus_tard(p, t, 500); }  // le jeu l'a range : on le refait
    if(ModeStable() && t-p.modeleVerifieA>=750u) {
        p.modeleVerifieA=t;
        if(Modele(p.ped)!=p.modele){Noter("hnh_arrivee refuse=1");return Plus_tard(p,t,500);}
    }
    if (!bon) {
        if (p.m.geste == Geste::kAller && !e.vehicule && !(e.drapeaux & (HNH_ENTRE|HNH_SORT)) && t - p.frais > 700 && !OccupeParUnePorte(p.ped)) { A::TASK_STAND_STILL(p.ped, -1); p.ordreMarche=false; p.m.geste = Geste::kRien; }  // plus de nouvelles : il s'arrete
        return;
    }
    p.frais = t;
    if (e.modele != p.annonce) {
        // Attendre un changement de modèle confirmé et la fin de la
        // transition. Une place attribuée durablement n'est pas une entrée.
        if(ModeStable()) {
            if((e.drapeaux&(HNH_ENTRE|HNH_SORT|HNH_TIRE|HNH_FRAPPE|HNH_PAUSE)) ||
               (La("IS_PED_GETTING_INTO_A_VEHICLE") && A::IS_PED_GETTING_INTO_A_VEHICLE(p.ped)) ||
               (EncoreAssis(p.ped) && !e.vehicule)) {
                p.changement={};
                return;
            }
            if(!p.changement.Observer(e,t) || t-p.changement.debut<750u ||
               Modele(p.ped)!=p.modele || DejaPris(p.ped,&p))return;
        }
        if(t-p.depuis>=kChanger) Retirer(p);
        return;
    }
    p.changement={};
    Vu vu;
    const Vec3 ici = A::GET_ENTITY_COORDS(p.ped, false);
    vu.pos[0] = ici.x; vu.pos[1] = ici.y; vu.pos[2] = ici.z;
    vu.cap = A::GET_ENTITY_HEADING(p.ped) * kDeg;
    if (!std::isfinite(ici.x) || !std::isfinite(ici.y) || !std::isfinite(ici.z) || !std::isfinite(vu.cap)) return;
    vu.mort = A::IS_PED_DEAD_OR_DYING(p.ped, true);
    if(ModeStable()) e.drapeaux&=~static_cast<std::uint32_t>(HNH_VISE);
    const Ordre o = Decider(e, vu, p.m, t, ModeStable());
    // Véritable changement de zone confirmé. Le nouveau corps passe par
    // le chargement normal du modèle, sans téléporter une entité existante.
    if(ModeStable() && p.m.transfert && t-p.m.transfertDepuis>=kRuptureMs &&
       (!p.repris || t-p.derniereRupture>=2000u) && o.geste==Geste::kAller &&
       RepliqueAPied(c,place,p,e) && !(e.drapeaux&HNH_SAUTE) &&
       !OccupeParUnePorte(p.ped) && !DejaPris(p.ped,&p) && Modele(p.ped)==p.modele &&
       A::DOES_ENTITY_EXIST(c.moi) && APortee(A::GET_ENTITY_COORDS(c.moi,false),e)) {
        Retirer(p);
        p.repris=true;p.derniereRupture=t;
        p.arrivant={e.modele,t,t,e.temps_ms,true};
        Noter("hnh_visible etat=reprise");
        return;
    }
    if (o.geste==Geste::kAssis) {
        // kAssis empêche les nouveaux ordres mais la dernière marche est
        // persistante. L'arrêter une seule fois si elle appartient à HNH.
        if(ModeStable() && p.ordreMarche && e.vehicule && !(e.drapeaux&(HNH_ENTRE|HNH_SORT)))
            FinDeMarche(c,place,p.ped);
        return;
    }
    if (o.geste!=Geste::kMourir && o.geste!=Geste::kRevenir && (o.nouveau || o.tourner || o.replacer) && OccupeParUnePorte(p.ped)) {
        p.m=Memoire{};
        p.m.geste=Geste::kAssis;
        p.m.transition=true;
        p.m.porte=t;
        return;
    }
    if (o.geste == Geste::kRevenir) { Retirer(p); return; }  // vivant de nouveau : un corps neuf, la ou il est
    // Sa sante n'est jamais recopiee : « combat » y tient une reserve et y mesure les coups. Seule sa mort se montre (Geste::kMourir).
    if (o.geste != Geste::kAssis && o.geste != Geste::kMourir) Armer(c,place,p,e);
    if (A::DOES_ENTITY_EXIST(p.ped)) Faire(p, e, o);
}

// ------------------------------------------------------------------ ce que la page appelle
inline void tout_retirer(Contexte& c) {
    for (std::uint32_t k = 0; k < HNH_JOUEURS; ++k) {
        Retirer(g.corps[k]);
        c.pantin[k] = Ref{};
    }
    g.demande=g.voiture=false;
    g.su = 0;  // la prochaine partie redemande ce que le jeu sait faire
}
inline void tour(Contexte& c) {
    for (const Attente& o : g.orphelins) if (o.attache) { finir(c.temps_ms); break; }
    if (!c.api || !Quelquun(c.moi) || c.ma_place>=HNH_JOUEURS || !PeutCreer()) return;
    for (std::uint32_t k = 0; k < HNH_JOUEURS; ++k) {
        Corps& p = g.corps[k];
        if ((p.phase==Phase::kLa || p.phase==Phase::kPreparation) && Meme(p.ped,c.moi)) { p=Corps{}; c.pantin[k]=Ref{}; continue; }
        if (k == c.ma_place || !(c.presents >> k & 1u)) {
            Retirer(p);
            c.pantin[k] = Ref{};
            continue;
        }
        Avancer(c, k, p);
        c.pantin[k] = corps(k);
    }
}
inline void evenement(Contexte& c, const HnhEvenement& ev) {
    if ((ev.sorte != HNH_EV_DEPART && ev.sorte!=HNH_EV_ARRIVEE) || ev.de >= HNH_JOUEURS) return;
    if (ev.de==c.ma_place) return;
    if ((g.corps[ev.de].phase==Phase::kLa || g.corps[ev.de].phase==Phase::kPreparation) && Meme(g.corps[ev.de].ped,c.moi))
        g.corps[ev.de]=Corps{};
    else Retirer(g.corps[ev.de]);
    c.pantin[ev.de] = Ref{};
    c.assis[ev.de]=0;
    c.frais[ev.de]=false; // ne jamais transmettre le dernier état de l’ancien occupant au nouveau
}

}  // namespace hnh_online::pantins
