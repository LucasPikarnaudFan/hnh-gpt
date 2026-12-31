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
#include "hnh_online_gestes.hpp"
#include "hnh_online_placement.hpp"
#include "hnh_online_registre.hpp"
#include "hnh_online_tables.hpp"

#include <shvi/natives_full.hpp>
#include <shvi/shvi.hpp>

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <utility>

namespace hnh_online::pantins {

// 1.16 : voir les autres viser (1), puis tirer (2). `HNH_COMBAT_VISIBLE` a zero : tout ce fichier se conduit comme en 1.15.9.
inline bool Montre(int niveau) { return ModeStable() && NiveauCombat() >= niveau; }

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
inline constexpr float kDevantLoin = 5.0f, kDevantPlus = 9.0f;  // 1.17, en ligne : plus pres que cinq metres, le jeu freine deja (mesure par VI:MP)
inline constexpr std::uint32_t kOrdreEntre = 200;  // ms entre deux ordres, en ligne : chacun reprend son pas
inline constexpr float kTourner = 15.0f;    // degres de travers avant de le tourner, a l'arret
inline constexpr float kCadenceBas = 0.85f, kCadenceHaut = 1.15f;  // la meme limite que « Courir plus vite » dans le menu
inline constexpr std::uint32_t kRedire = 600;     // ms : la tache est redonnee au moins aussi souvent, en mouvement
inline constexpr std::uint32_t kEnLAir = 800;     // ms : pendant un saut, pas d'autre tache
inline constexpr std::uint32_t kRemettre = 1000;   // ms entre deux remises en place
inline constexpr std::uint32_t kReveiller = 1500; // ms entre deux retours a la vie
inline constexpr std::uint32_t kResteMort = 3000; // mort ici, vivant et assis la-bas : au-dela, il lui faut un corps neuf
inline constexpr float kPresVise = 0.8f;          // en visant, il ne refait pas un pas pour si peu
inline constexpr float kRetardVise = 3.5f;        // plus loin que cela de sa place : il court d'abord, il visera une fois la
inline constexpr float kTourneArret = 0.05f, kTourneMarche = 0.17f;  // radians : sa ligne de visee a tourne, la pose est redonnee
inline constexpr std::uint32_t kViseMin = 300, kRedireVise = 3000;   // ms entre deux ordres de visee : jamais plus tot ; et au plus tard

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
    std::uint32_t viseA = 0;                  // quand il s'est mis a viser, ou a arrete
    bool aVise = false, rattrape = false;     // rattrape : trop loin de sa place pour viser
    std::uint32_t mortDepuis = 0;             // mort ici, vivant et assis la-bas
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

// L'angle entre deux points, vus d'ici, en radians.
inline float Angle(const float ici[3], const float a[3], const float b[3]) {
    float s = 0, u = 0, v = 0;
    for (int k = 0; k < 3; ++k) {
        const float x = a[k] - ici[k], y = b[k] - ici[k];
        s += x * y, u += x * x, v += y * y;
    }
    const float n = std::sqrt(u) * std::sqrt(v);
    return n > 0.01f ? std::acos(std::clamp(s / n, -1.0f, 1.0f)) : 0.0f;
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
        if (o.nouveau && o.viser && (e.drapeaux & HNH_VISE)) std::memcpy(m.vise, e.vise, sizeof(m.vise));  // le point donne au jeu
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
    // Mais pas longtemps : revenu a la vie, il a pu reprendre aussitot une voiture. Sa copie restait morte dans l'ancienne tant qu'il conduisait.
    if (!vu.mort || !(e.drapeaux&HNH_VIVANT)) m.mortDepuis=0;
    else if (!m.mortDepuis) m.mortDepuis=t?t:1;
    const bool resteMort=m.mortDepuis && t-m.mortDepuis>=kResteMort;
    if (m.transition && t-m.porte<kPorteMs && (e.drapeaux&HNH_VIVANT) && !resteMort) {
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

    // Viser. Chaque ordre reprend la pose depuis le debut : seulement quand elle commence, quand elle finit, quand sa ligne a tourne vue d'ici,
    // ou au bout de trois secondes. Jamais en l'air ni dans l'eau.
    if (plat > kRetardVise) m.rattrape = true;
    else if (plat < 2.0f) m.rattrape = false;
    o.viser = (e.drapeaux & HNH_VISE) != 0 && !airborne && !m.rattrape;
    if (o.viser != m.visait && m.aVise && t - m.viseA < 150) o.viser = m.visait;  // il change d'avis a chaque nouvelle : pas un ordre a chaque fois
    const bool bascule = o.viser != m.visait;
    const bool viseAutrement = bascule || (o.viser && (e.drapeaux & HNH_VISE) && t - m.quand >= kViseMin &&
        (t - m.quand >= kRedireVise || Angle(vu.pos, e.vise, m.vise) > (m.geste == Geste::kAller ? kTourneMarche : kTourneArret)));
    if (bascule) {
        m.visait = o.viser;
        m.viseA = t;
        m.aVise = true;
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
        const float pres = o.viser ? kPresVise : kPres;
        const bool arrive = plat <= pres || o.replacer || (m.geste == Geste::kRester && plat <= 2.0f * pres);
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
        const float loin = o.viser ? 4.0f : stable ? std::clamp(v * 1.0f + 3.0f, kDevantLoin, kDevantPlus) : std::clamp(v * kHorizon, kDevant, 4.0f);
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
    if (o.viser && o.allure == Allure::kSprint) o.allure = Allure::kCourse;  // personne ne vise en sprintant
    const float bouge = Loin(o.but, m.but);
    const bool oppose=(o.but[0]-vu.pos[0])*(m.but[0]-vu.pos[0])+(o.but[1]-vu.pos[1])*(m.but[1]-vu.pos[1])<0.0f;
    // En visant, le but est quatre metres devant et ne change que tous les deux metres : son pas ne se reprend pas sans cesse.
    const bool change=m.allure!=o.allure || bouge>(o.viser ? 2.0f : stable ? std::max(1.2f,0.45f*v) : std::max(0.75f,0.35f*v));
    o.nouveau = o.replacer || viseAutrement || m.geste!=Geste::kAller || gel || t-m.quand>=(o.viser ? kRedireVise : kRedire) ||
        (change && ((oppose && (!o.viser || t-m.quand>=150u)) || t-m.quand>=(o.viser ? kViseMin : stable ? kOrdreEntre : kOrdreMin)));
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

// Cette arme tire-t-elle ? Demande au jeu une fois par arme : on ne vise pas avec un poing, ni avec une grenade.
struct Feu {
    std::uint32_t arme = 0;
    bool oui = false;
    bool Lire(std::uint32_t a) {
        if (a != arme) arme = a, oui = a && La("IS_WEAPON_A_GUN") && A::IS_WEAPON_A_GUN(a);
        return oui;
    }
};
// Mon arme et ma visee, d'une lecture a l'autre. Le jeu oublie l'une pendant un tir, et change d'avis sur l'autre d'une image a la suivante.
struct Mienne {
    Ref qui{};
    std::uint32_t arme = 0, fin = 0;  // fin : jusqu'a quand la pose tient sans etre relue
    bool vise = false;
    Feu feu{};
};
// 1.16 : le vrai point que je vise, cent metres devant la camera. A pied, l'arme en main, jamais en l'air, dans l'eau ni a une porte.
inline void MaVisee(Mienne& s, HnhEtat& e, const Ref& moi, bool monte, bool mainLue, std::uint32_t t) {
    if (!Meme(s.qui, moi)) s = Mienne{moi};
    const bool libre = (e.drapeaux & HNH_VIVANT) && !(e.drapeaux & (HNH_ENTRE|HNH_SORT));
    if (mainLue) s.arme = e.arme;
    else if (libre) e.arme = s.arme;  // la main ne se lit pas pendant un tir : la derniere lue vaut encore
    static const bool aLaFenetre = Niveau("HNH_SIEGES_VISER", 0, 1) != 0;  // 1.17 : « sieges » montre un passager qui vise. Eteint : rien de plus ne part
    if (!libre || (monte && !aLaFenetre) || (e.drapeaux & (HNH_SAUTE|HNH_TOMBE|HNH_NAGE)) || !s.feu.Lire(e.arme)) { s.vise = false; return; }
    const bool tire = (e.drapeaux & HNH_TIRE) != 0;
    const auto dit = [](const char* nom, auto appel) { return La(nom) && appel(A::GET_PLAYER_INDEX()); };
    if (tire || (La("GET_PLAYER_INDEX") &&
        (dit("IS_PLAYER_FREE_AIMING", [](int j) { return A::IS_PLAYER_FREE_AIMING(j); }) ||
         dit("IS_PLAYER_TARGETTING_ANYTHING", [](int j) { return A::IS_PLAYER_TARGETTING_ANYTHING(j); })))) {
        const std::uint32_t fin = t + (tire ? 800u : 400u);
        if (!s.vise || static_cast<std::int32_t>(fin - s.fin) > 0) s.fin = fin;
        s.vise = true;
    } else if (static_cast<std::int32_t>(t - s.fin) >= 0) s.vise = false;
    if (!s.vise || !La("GET_GAMEPLAY_CAM_COORD") || !La("GET_GAMEPLAY_CAM_ROT")) return;
    const Vec3 o = A::GET_GAMEPLAY_CAM_COORD(), r = A::GET_GAMEPLAY_CAM_ROT(2);  // des radians, comme pour les caps
    const float vise[3] = {o.x - std::sin(r.z) * std::cos(r.x) * 100.0f, o.y + std::cos(r.z) * std::cos(r.x) * 100.0f, o.z + std::sin(r.x) * 100.0f};
    if (!std::isfinite(vise[0]) || !std::isfinite(vise[1]) || !std::isfinite(vise[2])) return;
    std::memcpy(e.vise, vise, sizeof(vise));
    e.drapeaux |= HNH_VISE;
}
inline Mienne& LaMienne();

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
    bool monte = false;
    if (La("GET_VEHICLE_PED_IS_USING")) {
        const Ref auto_ = A::GET_VEHICLE_PED_IS_USING(moi, false);
        monte = Quelquun(auto_);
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
    gestes::Completer(c, moi, e, monte);  // 1.16.1 : le saut sur place et l'accroupi, que le jeu ne dit pas
    if (Montre(1)) MaVisee(LaMienne(), e, moi, monte, !interrompre, c.temps_ms);
    return e;
}

enum class Phase : std::uint8_t { kAucun, kModele, kCreation, kPreparation, kLa };
struct Attente {
    std::uint64_t tache = 0, attache = 0, modele = 0;
    std::uint32_t depuis = 0, vuA=0;
    Ref candidat{};
    std::uint32_t script = 0;  // 1.16.1 : le script qui l'a demande, seul a pouvoir l'effacer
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
    // 1.16. loin : a plus de 80 m de moi, plus aucun ordre. perdu : depuis quand il y est trop loin de sa vraie place.
    bool loin = false, camp = false, rival = false, meurt = false;
    std::uint32_t perdu = 0;
    int vraie = 0;  // sa sante pleine d'avant la reserve (Preparer), pour « combat »
    bool raide = false;  // il ne peut plus tomber (Raidir)
    bool separe = false;       // elle n'est pas la ou il est vraiment : son point sur la carte suit sa vraie place, pas elle
    bool rouleLaBas = false;   // il conduit loin de moi : pas de copie avant qu'il ne revienne, ou ne descende
    std::uint32_t serreA = 0, chercheA = 0;  // depuis quand aucune place n'est libre pour le faire naitre, et la derniere recherche
    std::uint32_t resteA = 0, partA = 0;  // il est descendu, et sa copie reste assise loin de lui : depuis quand ; et depuis quand le registre l'efface
    bool monte = false;        // lui-meme s'est dit dans une voiture depuis que sa copie y est assise
    Feu feu{};
};
// Refaire un corps au bon endroit : tout de suite la premiere fois, puis 2, 4, 8 et 16 secondes. Trente secondes de calme effacent l'ardoise.
struct Reprises {
    std::uint32_t quand = 0, attente = 0;
    bool utile = false;  // 1.17, en voiture : sa derniere copie s'y est vraiment assise
    bool Peut(std::uint32_t t, std::uint32_t auPlus = 16000u) const { return !attente || t - quand >= std::min<std::uint32_t>(attente, auPlus); }
    void Note(std::uint32_t t, std::uint32_t auPlus = 16000u) {
        attente = !attente || t - quand >= 30000u + attente ? 2000u : std::min<std::uint32_t>(attente * 2u, auPlus);
        quand = t;
    }
};
// 1.17 : au loin, le jeu simplifie sa copie, et plus aucun ordre ne peut la faire avancer. Un corps neuf nait la ou il va, invisible ; l'ancien reste visible
// jusqu'a ce que le neuf soit pret, et part dans la meme image. Avant, il disparaissait deux secondes sur quatre et demie (suite-ami-loin).
struct Relais { Ref ped{}; std::uint64_t modele = 0; std::uint32_t depuis = 0; };
inline constexpr float kRelaisM = 40.0f;  // plus loin que cela de sa vraie place, son corps d'avant ne montre plus rien de vrai : il part tout de suite
struct Tout {
    Corps corps[HNH_JOUEURS];
    Attente orphelins[16];  // une creation abandonnee en route : son personnage sera retire des qu'il arrive. Ils survivent a la partie.
    std::uint32_t demandeA=0, voitureA=0, voitureDepuis=0;
    bool demande=false, voiture=false;
    std::uint32_t attendA=0;       // un ami attend son corps ou sa voiture, et la place est prise
    int su = 0;
    const char* manque = nullptr;  // la fonction que ce jeu n'a pas : personne n'apparait
    std::uint32_t ms = 0;          // l'horloge de ce tour, pour le temoin des gestes (hnh_online_jalon.hpp)
    Mienne mienne{};
    Reprises reprises[HNH_JOUEURS], auLoin[HNH_JOUEURS];  // auLoin : quand sa vraie place est loin de moi ; elles ne retardent pas son retour
    Reprises assis[HNH_JOUEURS];  // ses copies nees pendant qu'il est en voiture
    unsigned vises = 0;            // ordres de visee donnes, pour le bilan de « combat »
    registre::Livre nes;           // 1.16.1 : tous les corps nes d'ici, jusqu'a ce que le jeu dise qu'ils n'existent plus. Il survit a la partie.
    std::uint32_t bilanA = 0, balaiA = 0;
    std::uint64_t bilan = 0;
    Ref sosie{};                   // l'autre heros de mon histoire, cache par nous (Sosie)
    std::uint32_t sosieA = 0, sosieVuA = 0;
    bool sosieDu = false;          // il doit etre remontre, des qu'il est assez pres pour cela
    gestes::Memoire gestes{};      // 1.16.1 : ce que je fais, et ce que font les autres (hnh_online_gestes.hpp)
    placement::Suivi suivi[HNH_JOUEURS];   // 1.17 : sa copie ramenee sur lui (hnh_online_placement.hpp)
    placement::Compte compte{};
    Relais relais[HNH_JOUEURS];
    std::uint32_t amiA = 0;
    std::uint32_t occupeA = 0;             // 1.17 : depuis quand je tire, recharge ou frappe. Une demi-seconde : au-dela, un ami degaine quand meme
};
inline Tout g;
inline const bool kLeRegistreEstIci = (registre::Ou() = &g.nes, true);
inline const bool kGestesRanges = (gestes::Ou() = &g.gestes) != nullptr;
inline Mienne& LaMienne() { return g.mienne; }
// Espacer les demandes des deux pools. Une tâche anormalement longue
// n'immobilise pas les autres joueurs pendant toute sa durée de vie.
inline bool EnCreation(std::uint32_t t) {
    if(!ModeStable())return false;
    if(g.demande && t-g.demandeA<160u)return true;
    for(const auto& p:g.corps) if(p.phase==Phase::kCreation && t-p.depuis<900u)return true;
    return false;
}
// La foule enchaine ses naissances dans la meme image, et garde la place : la voiture d'un ami attendait qu'elle soit toute nee (6,4 s). Elle la laisse.
inline void Attendre(std::uint32_t t) { g.attendA=t ? t : 1; }
inline bool AmiAttend(std::uint32_t t) { return ModeStable() && g.attendA && t-g.attendA<250u; }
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
// Il doit partir : cache tout de suite, efface des que le script du moment en a le droit, et garde au registre jusqu'a ce que le jeu ne le trouve plus
// (hnh_online_registre.hpp). Avant la 1.16.1, un seul essai, jamais verifie : le jeu l'ignorait une fois sur deux, et l'ami se voyait en double.
inline void Supprimer(Ref ped,std::uint64_t attendu=0,bool tardif=false) {
    const Ref local = A::PLAYER_PED_ID();
    if (!Quelquun(ped) || Meme(local,ped)) return;
    if (A::DOES_ENTITY_EXIST(ped)) {
        if (AvantEffacer()) AvantEffacer()(ped);  // son point sur la carte part avant lui
        if (GarderAssise() && Quelquun(local)) {
            const Vec3 la = A::GET_ENTITY_COORDS(ped, false), ici = A::GET_ENTITY_COORDS(local, false);
            const bool pres = !ModeStable() || std::hypot(la.x - ici.x, la.y - ici.y, la.z - ici.z) <= registre::kPresM;
            const std::uint64_t modele = attendu ? attendu : Modele(ped);
            if (!tables::Entier(ped, pres) && GarderAssise()(ped, modele)) return registre::Tenir(ped, modele, g.ms);
        }
    }
    registre::Retirer(Morceau::kPantins, ped, attendu, registre::Sorte::kPieton, g.ms, tardif);
}
inline void RendreModele(std::uint64_t modele) { registre::RendreModele(modele); }  // tout de suite, ou au premier passage qui en a le droit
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
// 1.17 : le corps d'avant s'en va, dans l'image ou le neuf se montre, ou des qu'il n'a plus lieu d'etre.
inline void FinRelais(std::size_t place) {
    if (place >= HNH_JOUEURS) return;
    const Relais r = std::exchange(g.relais[place], Relais{});
    if (Quelquun(r.ped) && !DejaPris(r.ped)) Supprimer(r.ped, r.modele);
}
// Il conduit loin de moi, et n'a pas de copie (Eloigne) : sa voiture, elle, peut naitre et rouler sans conducteur visible.
#define HNH_PANTINS_AU_LOIN 1
inline bool (*&AuVolantLoin())(std::uint32_t place, std::uint32_t t) { static bool (*f)(std::uint32_t, std::uint32_t) = nullptr; return f; }  // « voitures » : un essai, une fois par minute
inline bool RouleLaBas(std::uint32_t j) { return j < HNH_JOUEURS && g.corps[j].phase == Phase::kAucun && g.corps[j].rouleLaBas; }
inline void RendreSosie();
// Vrai tant qu'il en reste un. A appeler aussi apres la partie, jusqu'a ce que ce soit faux.
inline bool finir(std::uint32_t t) {
    g.ms = t;
    if (g.sosieDu) RendreSosie();
    bool reste = g.sosieDu;
    registre::Tour(t);
    for (Attente& o : g.orphelins) {
        Ref fait{};
        if (!o.attache) continue;
        if (!o.depuis) o.depuis = t ? t : 1;
        const int a = Arrive(o, &fait);
        if (a == 0 && t - o.depuis < kOrphelin) { reste = true; continue; }
        const bool aRetirer = a > 0 && !DejaPris(fait);
        if (a>0 && ModeStable() && !Confirme(o,fait,t) && t-o.depuis<kOrphelin) {
            if (aRetirer && !registre::EnRetrait(fait)) registre::Tenir(fait,o.modele,t);  // cache des qu'il arrive : son ami a deja son corps
            reste=true;continue;
        }
        if (aRetirer) Supprimer(fait,o.modele,true);
        RendreModele(o.modele);
        Lacher(o);
    }
    reste = gestes::FinirDegats(t) || reste;
    return registre::Reste() || reste;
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
// Loin de moi, le jeu simplifie ses personnages : il leur manque des morceaux, et un ordre ou une sante ecrite peut l'arreter (VI:MP). Au-dela de
// 80 m : plus rien. On lit, on retire, on refait.
inline constexpr float kOrdres = 80.0f, kOrdresRetour = 72.0f;
inline float DeMoi(const Contexte& c, const Vec3& ici) {
    const float la[3] = {ici.x, ici.y, ici.z};
    return Loin(la, c.etat[c.ma_place < HNH_JOUEURS ? c.ma_place : 0].pos);
}
// Juste avant un ordre, dans la meme image : le jeu l'a-t-il encore entiere ? La reponse du debut de l'image ne vaut plus des que nous l'avons bougee.
inline bool EncoreEntiere(const Ref& ped, const Contexte& c) { return tables::Entier(ped, DeMoi(c, A::GET_ENTITY_COORDS(ped, false)) <= kOrdres); }
// 1.17 : la ou il est, a sa hauteur. En voiture : a sa portiere, debout sur le sol. Jamais a moins de trois metres de quelqu'un ou d'une voiture. Au loin, il
// court pendant que son corps neuf nait, puis celui-ci ne bouge plus : la ou il sera au milieu de ce temps-la.
inline constexpr float kAvanceLoin = 1.5f;  // secondes
// Quelqu'un ou une voiture de la rue a moins de trois metres de ce point (hnh_online.hpp le dit : « monde » les connait).
inline bool (*&LaRue())(const float (&)[3]) { static bool (*f)(const float (&)[3]) = nullptr; return f; }
inline placement::Naissance OuNaitre(const Contexte& c, std::uint32_t place, const HnhEtat& recu) {
    HnhEtat e = ModeStable() ? ALaPortiere(recu) : recu;
    const bool assis = recu.vehicule != 0;
    if (!assis && ModeStable() && (Quelquun(g.relais[place].ped) || Loin(e.pos, c.etat[c.ma_place].pos) > kOrdresRetour)) {
        const float x = e.pos[0] + e.vitesse[0] * kAvanceLoin, y = e.pos[1] + e.vitesse[1] * kAvanceLoin;
        float sol = e.pos[2] - placement::kBassin;
        if (!placement::SolSous(x, y, e.pos[2], 2.0f, sol) || std::fabs(sol + placement::kBassin - e.pos[2]) < 4.0f) e.pos[0] = x, e.pos[1] = y, e.pos[2] = sol + placement::kBassin;
    }
    placement::Naissance n = placement::NaitreIci(e.pos, !assis);
    if (!ModeStable()) return n;
    if (n.pieds) n.pos[2] += placement::kBassin, n.pieds = false;  // la hauteur du bassin, comme a pied : le jeu aurait ajoute ce metre
    float la[2 * HNH_JOUEURS + 1 + HNH_VEHICULES][3];
    std::size_t combien = 0;
    const auto noter = [&](const Ref& r) {
        if (!Quelquun(r) || !A::DOES_ENTITY_EXIST(r)) return;
        const Vec3 p = A::GET_ENTITY_COORDS(r, false);
        la[combien][0] = p.x, la[combien][1] = p.y, la[combien][2] = p.z, ++combien;
    };
    noter(c.moi);
    for (std::uint32_t k = 0; k < HNH_JOUEURS; ++k)
        if (k != place && (g.corps[k].phase == Phase::kLa || g.corps[k].phase == Phase::kPreparation)) noter(g.corps[k].ped);
    for (const Relais& r : g.relais) noter(r.ped);  // le corps d'avant aussi, le sien compris
    for (std::uint32_t k = 1; k <= HNH_VEHICULES; ++k) noter(c.vehicule[k]);
    n.serre = !placement::Ecarter(n.pos, assis, [&](float x, float y, float z) {
        const float ici[3] = {x, y, z};
        if (LaRue() && LaRue()(ici)) return true;
        for (std::size_t k = 0; k < combien; ++k) if (Loin(ici, la[k]) < placement::kLoinDesAutres) return true;
        return false;
    });
    return n;
}
// En l'air ou a terre, une copie n'est jamais posee.
inline bool EnLAir(const Ref& ped) { return (La("IS_ENTITY_IN_AIR") && A::IS_ENTITY_IN_AIR(ped)) || (La("IS_PED_RAGDOLL") && A::IS_PED_RAGDOLL(ped)); }
inline bool Creer(Corps& p, const HnhEtat& e, const placement::Naissance& ici) {
    std::uint64_t a[13] = {};
    a[0] = p.modele;
    a[1] = shvi_f2u(ici.pos[0]) | (shvi_f2u(ici.pos[1]) << 32);
    a[2] = shvi_f2u(ici.pos[2]);
    a[3] = shvi_f2u(e.cap * kRad);
    a[6] = 1;
    a[10] = ici.pieds;  // vrai : le jeu ajoute lui-meme la hauteur du bassin (0x4bed6ff). Vrai a tort, il naissait un metre trop haut
    p.attente = Attente{};
    const std::uint32_t script = registre::Script();
    Jalon(Morceau::kPantins, "creer pieton", g.ms);
    if (shvi::script_function_call(0x48391B87u, 0x18247u, a, 13, &p.attente.tache, 1) != SHVI_OK || !p.attente.tache) return false;
    if (shvi::script_object_pin(p.attente.tache, &p.attente.attache) != SHVI_OK || !p.attente.attache) { p.attente = Attente{}; return false; }
    p.attente.script = script;
    return true;
}
// La reserve de « combat », posee ici une fois, des qu'il est pres : arrive en voiture, il n'en recevait jamais et mourait au volant en deux balles.
inline void Reserve(Corps& p) {
    if (p.vraie || !La("SET_PED_MAX_HEALTH") || A::IS_PED_DEAD_OR_DYING(p.ped, true)) return;
    p.vraie = std::clamp(A::GET_ENTITY_MAX_HEALTH(p.ped, false), 1, 100000);
    A::SET_PED_MAX_HEALTH(p.ped, p.vraie * 10);
    A::SET_ENTITY_HEALTH(p.ped, p.vraie * 10, Ref{}, false, false);
}
// Courir dans une copie qui peut tomber a arrete le jeu huit fois sur onze chez VI:MP : la notre ne tombe jamais. Dit des qu'il est pres : ne au loin
// (tous ceux qui arrivent de plus de 80 m), il ne l'entendait pas, et personne ne le lui redisait quand je le rejoignais.
inline void Raidir(Corps& p) {
    if (p.raide || !La("SET_PED_CAN_RAGDOLL")) return;
    p.raide = true;
    A::SET_PED_CAN_RAGDOLL(p.ped, false);
}
// Tant qu'il est de mon camp, le jeu me laisse mal le viser. Quand la partie permet de se blesser et qu'aucun de nous deux n'est passif, il passe
// avec les gens de la rue ; sinon il reste avec moi, comme en 1.15.9.
inline constexpr std::uint32_t kGensDeLaRue = 0xE884F9B9u;  // « CIV »
inline void Camp(Corps& p, const Contexte& c, std::uint32_t j) {
    const bool rival = c.blessures && !((c.passifs >> c.ma_place | c.passifs >> j) & 1u);
    if ((p.camp && p.rival == rival) || !Quelquun(c.moi)) return;
    p.camp = true;
    p.rival = rival;
    A::SET_PED_RELATIONSHIP_GROUP_HASH(p.ped, rival ? kGensDeLaRue : A::GET_PED_RELATIONSHIP_GROUP_HASH(c.moi));
}
inline void Preparer(Corps& p, const Contexte& c, std::uint32_t j) {
    if (!ModeStable()) A::SET_ENTITY_AS_MISSION_ENTITY(p.ped, true, true);               // le jeu ne le range pas avec les passants
    A::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS(p.ped, true);             // ni peur, ni fuite, ni bagarre de son propre chef
    A::SET_PED_KEEP_TASK(p.ped, true);
    const bool pres = tables::Entier(p.ped, DeMoi(c, A::GET_ENTITY_COORDS(p.ped, false)) <= kOrdres);
    if (pres) Raidir(p);  // a tous les niveaux : celui qu'on choisit apres un arret du jeu ne doit pas en garder une cause connue
    if (Montre(1)) {
        if (La("SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT")) A::SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT(p.ped, false);
        // Une balle montree « sans degat » blesse quand meme : ici, seul le joueur de ce PC peut lui prendre de la vie, et « combat » la mesure.
        if (La("SET_ENTITY_ONLY_DAMAGED_BY_PLAYER")) A::SET_ENTITY_ONLY_DAMAGED_BY_PLAYER(p.ped, true);
        if (pres) Reserve(p);
        return Camp(p, c, j);
    }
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
    if (!ModeStable() && o.replacer && !(e.drapeaux & (HNH_ENTRE|HNH_SORT)) && tables::SePose(ped, false, true)) {
        A::SET_ENTITY_COORDS_NO_OFFSET(ped, V(e.pos), false, false, false, -1.0f);
        A::SET_ENTITY_HEADING(ped, e.cap * kRad);
    }
    // Le but, le point vise, l'allure (0 sur place, 1 marche, 2 course), le rayon ou il s'arrete ; puis zero, la pose tout de suite ou non, zero et
    // personne. Vu en jeu par ReVIved-MP et VI:MP. Le motif de tir reste a zero : il vise, il ne tire pas.
    const bool viser = o.viser && La("TASK_GO_TO_COORD_WHILE_AIMING_AT_COORD");
    const auto viserVers = [&](const Vec3& but, float allure, int aussitot) {
        p.ordreMarche=true;
        ++g.vises;
        Jalon(Morceau::kPantins, "viser", g.ms);
        A::TASK_GO_TO_COORD_WHILE_AIMING_AT_COORD(ped, but, V(p.m.vise), allure, 0.5f, 0, aussitot, 0, Ref{});
    };
    switch (o.geste) {
        case Geste::kMourir:
            if (!o.nouveau) break;
            Jalon(Morceau::kPantins, "mort pieton", g.ms);
            if (Montre(1)) {
                // Par le code des degats du jeu, comme le « /kill » de VI:MP : il tombe vraiment. S'il est encore debout au rappel : comme en 1.15.9.
                if (La("SET_ENTITY_ONLY_DAMAGED_BY_PLAYER")) A::SET_ENTITY_ONLY_DAMAGED_BY_PLAYER(ped, false);
                p.meurt = !p.meurt;
                A::SET_ENTITY_HEALTH(ped, 0, Ref{}, p.meurt, p.meurt);
            } else A::SET_ENTITY_HEALTH(ped, 0, Ref{}, false, false);
            break;
        case Geste::kSauter:
            if (o.nouveau) A::TASK_JUMP(ped, true);
            break;
        case Geste::kRester:
            if (viser) {
                // Sur place : un but loin devant lui et aucune allure. Avec sa propre place pour but, la tache finissait aussitot et l'arme retombait.
                const float d = Plat(p.m.vise, e.pos), a = o.cap * kRad;
                if (o.nouveau) viserVers(d > 0.5f ? Vec3{e.pos[0] + (p.m.vise[0] - e.pos[0]) * 20.0f / d, e.pos[1] + (p.m.vise[1] - e.pos[1]) * 20.0f / d, e.pos[2], 0.0f} :
                                                    Vec3{e.pos[0] - std::sin(a) * 20.0f, e.pos[1] + std::cos(a) * 20.0f, e.pos[2], 0.0f}, 0.0f, 1);
            } else if (o.tourner) {
                const float a = o.cap * kRad;
                A::TASK_TURN_PED_TO_FACE_COORD(ped, Vec3{e.pos[0] - std::sin(a) * 5.0f, e.pos[1] + std::cos(a) * 5.0f, e.pos[2], 0.0f}, 700);
            } else if (o.nouveau) {A::TASK_STAND_STILL(ped, -1);p.ordreMarche=false;}
            break;
        case Geste::kAller: {
            const float allure = static_cast<float>(o.allure);
            if (o.nouveau) {p.ordreMarche=true;viser ? viserVers(V(o.but), allure, 0) : A::TASK_GO_TO_COORD_ANY_MEANS(ped, V(o.but), allure, Ref{}, false, 0, -1.0f);}
            if (!viser || ModeStable()) A::SET_PED_DESIRED_MOVE_BLEND_RATIO(ped, allure);
            if (!viser || !ModeStable()) A::SET_PED_MOVE_RATE_OVERRIDE(ped, o.cadence);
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
// 1.17 : cette question-la lit le morceau 0x46 de la personne sans regarder s'il est la (0x2146671). Une copie qui l'a perdu au loin ne monte nulle part.
inline bool EntreEnVoiture(const Ref& ped) {
    return La("IS_PED_GETTING_INTO_A_VEHICLE") && tables::Morceaux(ped, {0x46u}) != tables::Avis::kNon && A::IS_PED_GETTING_INTO_A_VEHICLE(ped);
}
// Le jeu peut déjà avoir pris la main sur l'animation sans renvoyer de
// voiture, y compris si l'accord réseau et le geste arrivent dans le désordre.
inline bool OccupeParUnePorte(const Ref& ped) { return EncoreAssis(ped) || EntreEnVoiture(ped); }
inline bool RepliqueAPied(const Contexte& c,std::uint32_t j,const Corps& p,const HnhEtat& e) {
    return c.api && j<HNH_JOUEURS && j!=c.ma_place && c.ma_place<HNH_JOUEURS &&
        &p==&g.corps[j] && p.phase==Phase::kLa && Quelquun(p.ped) && Quelquun(c.moi) &&
        !Meme(c.moi,p.ped) && Meme(c.pantin[j],p.ped) && (c.presents&(1u<<j)) && c.frais[j] &&
        e.modele && e.modele==p.annonce && (e.drapeaux&HNH_VIVANT) &&
        !(e.drapeaux&(HNH_ENTRE|HNH_SORT|HNH_NAGE|HNH_TOMBE|HNH_TIRE|HNH_RECHARGE|HNH_FRAPPE)) &&
        !((c.etat[c.ma_place].drapeaux&(HNH_TIRE|HNH_RECHARGE|HNH_FRAPPE)) && (!g.occupeA || c.temps_ms-g.occupeA<500u)) &&
        !p.m.transition && !e.vehicule && !c.assis[j];
}
inline void Armer(const Contexte& c,std::uint32_t j,Corps& p,const HnhEtat& recu) {
    HnhEtat e=recu;
    if(Montre(1) && e.arme) e.drapeaux&=~static_cast<std::uint32_t>(HNH_TIRE);  // il tire deja : c'est le moment de lui voir son arme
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
        Jalon(Morceau::kPantins,"prendre arme",t);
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
    Jalon(Morceau::kPantins,"donner arme",t);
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
    if(p.loin || !p.ordreMarche || !A::DOES_ENTITY_EXIST(ped) || !EncoreEntiere(ped,c)) return;  // trop loin pour un ordre : il lui sera donne au retour
    // Si le jeu anime déjà la portière, notre marche a été remplacée.
    // Ne jamais répéter la vérification à chaque image pendant tout le trajet.
    p.ordreMarche=false;
    if(OccupeParUnePorte(ped) || Modele(ped)!=p.modele || A::IS_PED_DEAD_OR_DYING(ped,true))return;
    A::TASK_STAND_STILL(ped,120);
}
inline bool AssezPres(Corps& p, const Contexte& c, const Vec3& ici) {
    // Le jeu dit lui-meme s'il l'a simplifie : entier, il marche a toute distance ; simplifie, plus rien. S'il ne dit rien : quatre-vingts metres.
    // A tous les niveaux du combat visible : le plus prudent des trois est choisi apres un arret du jeu, il ne doit pas en ramener la cause.
    p.loin = ModeStable() && !tables::Entier(p.ped, DeMoi(c, ici) <= (p.loin ? kOrdresRetour : kOrdres));
    return !p.loin;
}
// Un corps neuf au bon endroit, par le chargement normal du modele : jamais un personnage existant pose d'un coup ailleurs.
// `relais` : au loin, l'ancien reste visible jusqu'a ce que le neuf soit pret.
inline void Refaire(Corps& p, Reprises& r, const HnhEtat& e, std::uint32_t t, std::uint32_t auPlus = 16000u, bool relais = false) {
    r.Note(t, auPlus);
    const auto place = static_cast<std::size_t>(&p - g.corps);
    const auto pasLoin = [&] { const Vec3 la = A::GET_ENTITY_COORDS(p.ped, false); const float ici[3] = {la.x, la.y, la.z}; return Loin(e.pos, ici) < kRelaisM; };
    if (relais && place < HNH_JOUEURS && p.phase == Phase::kLa && Quelquun(p.ped) && !Quelquun(g.relais[place].ped) && pasLoin()) {
        g.relais[place] = {p.ped, p.modele, t};  // il reste visible jusqu'a ce que le neuf soit pret (FinRelais)
        ++g.compte.relais;
        p = Corps{};
    } else Retirer(p);
    p.repris=true;p.derniereRupture=t;
    p.arrivant={e.modele,t,t,e.temps_ms,true};
    Noter("hnh_visible etat=reprise");
}
// Sa copie n'est pas la ou il est. Un seuil pour le dire, la moitie pour s'en dedire : a chaque changement, son point est retire et refait.
// Pres de moi aussi : sa voiture d'ici peut rester coincee a ma porte pendant qu'il s'en va. Dans ma voiture, il est la ou je le vois.
inline bool Separe(const Contexte& c, std::uint32_t place, const Corps& p, float ecart) {
    if (!p.loin && c.assis[place] && c.assis[place] == c.assis[c.ma_place]) return false;
    const float seuil = p.loin ? 10.0f : 25.0f;
    return ecart > (p.separe ? seuil * 0.5f : seuil);
}
// Trop loin pour un ordre, il attend la ou il est. S'il n'y est plus a peu pres a sa vraie place (un huitieme de la distance, dix metres au moins),
// il est refait au bon endroit, de moins en moins souvent ; si cette place est hors de portee, il s'en va jusqu'a ce qu'elle y revienne.
inline void Eloigne(const Contexte& c, std::uint32_t place, Corps& p, const HnhEtat& e, const Vu& vu, float distance, bool depart) {
    const std::uint32_t t = c.temps_ms;
    if (depart) {
        // Le dernier ordre, au passage de la limite. Si c'est moi qui viens de sauter a l'autre bout de la carte : aucun.
        // Pas donne : sa marche peut durer encore, et l'arret lui est du avant de l'asseoir (FinDeMarche).
        if (p.ordreMarche && !vu.mort && tables::Entier(p.ped, distance <= kOrdres + 5.0f) && !OccupeParUnePorte(p.ped)) {
            A::TASK_STAND_STILL(p.ped, -1);
            p.ordreMarche = false;
        }
        p.m = Memoire{};
        p.perdu = 0;
    }
    // Mort la-bas : le tuer ici serait lui ecrire. Son corps s'en va ; il en aura un neuf en revenant a la vie.
    if (!(e.drapeaux & HNH_VIVANT)) { if (!DejaPris(p.ped, &p)) Retirer(p); return; }
    const float ecart = Loin(e.pos, vu.pos);
    if (!e.vehicule) p.separe = true;
    // Il est monte en voiture la-bas, et sa copie, restee a pied, ne peut pas l'y suivre : elle ne reste pas plantee. Il en aura une neuve, a sa
    // portiere, des qu'il reviendra pres de moi.
    if (e.vehicule && (vu.mort || ecart > std::max(10.0f, distance * 0.125f))) {
        if (!p.perdu) p.perdu = t ? t : 1;
        if (t - p.perdu < 1000u || (!vu.mort && OccupeParUnePorte(p.ped)) || DejaPris(p.ped, &p) || Modele(p.ped) != p.modele) return;
        Retirer(p);
        p.rouleLaBas = true;
        return;
    }
    const bool relais = placement::ParRelais();
    if (!vu.mort) g.compte.loin += ecart, ++g.compte.loins, g.compte.pireLoin = std::max(g.compte.pireLoin, ecart);
    if (!(vu.mort || ecart > (relais ? std::max(7.0f, distance * 0.08f) : std::max(10.0f, distance * 0.125f))) || !RepliqueAPied(c, place, p, e) || (e.drapeaux & HNH_SAUTE)) { p.perdu = 0; return; }
    if (!p.perdu) p.perdu = t ? t : 1;
    const std::uint32_t depuis = t - p.perdu;
    const bool revenu = Loin(e.pos, c.etat[c.ma_place].pos) <= kOrdres;  // il est pres de moi, seule sa replique est restee la-bas : sans attendre
    Reprises& r = revenu ? g.reprises[place] : g.auLoin[place];
    if (depuis < (ecart >= kRupture || relais ? kRuptureMs : 1000u) || !r.Peut(t)) return;
    // Sous les yeux du joueur, quatre secondes de patience, pour qu'elle sorte de l'ecran.
    if (!relais && !revenu && depuis < 4000u && La("IS_ENTITY_ON_SCREEN") && A::IS_ENTITY_ON_SCREEN(p.ped)) return;
    // Au loin, huit secondes d'attente au plus : seize laisseraient un ami qui court a soixante metres de sa vraie place.
    // Morte assise la-bas, elle n'en sortira pas : elle est rendue avec sa voiture (GarderAssise). Il restait mort a l'ecran pour toujours.
    if ((vu.mort || !OccupeParUnePorte(p.ped)) && !DejaPris(p.ped, &p) && Modele(p.ped) == p.modele) Refaire(p, r, e, t, relais ? 3000u : revenu ? 16000u : 8000u, relais);
}
// 1.17 : sa copie est entiere, a pied et pres de moi : elle est ramenee sur lui a chaque image, ou posee (hnh_online_placement.hpp). Vrai : posee, ou refaite.
inline bool Rejoindre(const Contexte& c, std::uint32_t place, Corps& p, const HnhEtat& e, const Ordre& o, const Vu& vu) {
    const std::uint32_t t = c.temps_ms;
    if (vu.mort || e.vehicule || c.assis[place] || o.geste == Geste::kMourir || o.geste == Geste::kRien || !(e.drapeaux & HNH_VIVANT) ||
        (e.drapeaux & (HNH_ENTRE|HNH_SORT)) || p.m.transition || (o.geste == Geste::kSauter && o.nouveau) || OccupeParUnePorte(p.ped)) return false;
    placement::Demande d;
    d.avance = o.geste == Geste::kAller ? std::hypot(e.vitesse[0], e.vitesse[1]) >= 0.15f : o.geste == Geste::kSauter && std::hypot(e.vitesse[0], e.vitesse[1]) >= 0.5f;
    d.enLAir = (e.drapeaux & (HNH_SAUTE|HNH_TOMBE|HNH_NAGE)) != 0 || o.geste == Geste::kSauter;
    d.vise = o.viser;
    d.geste = gestes::Tient(place);
    const float* moi = c.etat[c.ma_place].pos;
    std::memcpy(d.moi, moi, sizeof(d.moi));
    d.ici = Loin(e.pos, moi) <= kOrdresRetour;  // plus loin, le decor et les personnages y sont simplifies : un corps neuf (Decider, Refaire)
    placement::Suivi& s = g.suivi[place];
    const placement::Fait f = placement::Suivre(s, g.compte, p.ped, e, vu.pos, vu.cap, d, t, [&] { return EnLAir(p.ped); });
    if (f == placement::Fait::kRemis) {
        const bool visait = p.m.visait;
        p.m.geste = Geste::kRien;  // l'ordre de marche est redonne d'ici
        p.m.loin = p.m.transfert = false;
        p.m.visait = visait;
        return true;
    }
    // Ce jeu ne sait pas la poser, ou le reglage l'interdit : un corps neuf, comme en 1.16.1, mais aussi quand il est au mauvais etage.
    if (f != placement::Fait::kImpossible || !s.hautA || t - s.hautA < 2500u || !g.reprises[place].Peut(t) || !RepliqueAPied(c, place, p, e) || (e.drapeaux & HNH_SAUTE) ||
        DejaPris(p.ped, &p) || Modele(p.ped) != p.modele) return false;
    Refaire(p, g.reprises[place], e, t);
    return true;
}
// 1.17 : sa derniere copie s'etait bien assise ? Quatre secondes au plus a moins de soixante-dix metres : seize y laissaient sa voiture rouler sans personne au
// volant. Si le jeu l'avait simplifiee avant (une foule), la suivante ne servirait pas plus : l'attente double, comme avant.
inline std::uint32_t AttenteAssis(std::uint32_t place, float deMoi) { return ModeStable() && g.assis[place].utile && deMoi < 70.0f ? 4000u : 16000u; }
inline constexpr float kResteM = 3.0f;
inline constexpr std::uint32_t kResteMs = 300, kGesteMs = 2500;
// La voiture ou elle est assise roule-t-elle ? A l'arret, le jeu joue le geste pour en sortir, deux secondes : il ne se coupe pas.
inline bool AssiseEnRoulant(const Ref& ped) {
    const Ref v = La("GET_VEHICLE_PED_IS_USING") && La("GET_ENTITY_SPEED_VECTOR") ? A::GET_VEHICLE_PED_IS_USING(ped, false) : Ref{};
    if (!Quelquun(v)) return false;
    const Vec3 a = shvi::invoke<Vec3>(shvi::sdk::EngineHash("GET_ENTITY_SPEED_VECTOR"), v.lo, v.hi, false);
    return std::hypot(a.x, a.y) > 3.0f;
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
            if (!bon || !(e.drapeaux & HNH_VIVANT)) { p.arrivant={};return; }
            // Dans une foule, le jeu peut simplifier a moins de soixante-douze metres : la copie neuve ne s'assied pas, est retiree, refaite, sans fin.
            // De moins en moins souvent alors, et sa voiture roule sans conducteur visible. Tout pres de moi, le jeu ne simplifie personne : sans attendre.
            if (const float la = Loin(e.pos, c.etat[c.ma_place].pos); ModeStable() && e.vehicule && la > tables::kToutPresM && !g.assis[place].Peut(t, AttenteAssis(place, la))) { p.rouleLaBas = true; return; }
            if (p.rouleLaBas) {
                if (e.vehicule && Loin(e.pos, c.etat[c.ma_place].pos) > kOrdresRetour && !(AuVolantLoin() && AuVolantLoin()(place, t))) return;
                p = Corps{};
                p.arrivant = {e.modele,t,t,e.temps_ms,true};  // deja connu : rien a attendre, il roule vers moi
            }
            if (ModeStable() && !p.arrivant.Observer(e,t)) return;
            if(ModeStable() && (!A::DOES_ENTITY_EXIST(c.moi) || !APortee(A::GET_ENTITY_COORDS(c.moi,false),e))) {
                p.arrivant={};
                return;
            }
            if ((p.attend && t - p.depuis < p.prochain) || !Place()) return;
            // Un ami, un corps : l'ancien d'abord s'en va. Et rien ne se demande pendant un passage sans droit : ce serait refuse, et perdu.
            if (registre::Attend(static_cast<std::uint8_t>(place),t) || registre::Plein() || !registre::Peut()) return;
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
        case Phase::kModele: {
            if (!bon) {if(t-p.depuis>=10000u) Retirer(p);return;}
            if(e.modele!=p.annonce || !(e.drapeaux&HNH_VIVANT)){Retirer(p);return;}
            if ((shvi::invoke<std::uint64_t>(shvi::sdk::EngineHash("HAS_MODEL_LOADED"), p.modele) & 0xFF) == 0) {
                if (t - p.depuis < 10000) return;
                Noter("pantins : joueur %u, le modele 0x%llX ne se charge pas", place, static_cast<unsigned long long>(p.modele));
                Retirer(p);
                return Plus_tard(p, t, 10000);
            }
            if (EnCreation(t) || VoitureOccupee(t) || !registre::Peut()) return Attendre(t);
            if(ModeStable() && (!Quelquun(c.moi) || !A::DOES_ENTITY_EXIST(c.moi)))return;
            if (p.serreA && t - p.chercheA < placement::kChercheMs) return;
            const placement::Naissance ou = OuNaitre(c, place, e);
            // Jamais contre quelqu'un tant qu'une place peut se liberer. Au bout de trois secondes, ou si ce jeu ne sait pas dire le sol, a sa place, comme avant : il doit etre vu.
            if (ou.serre && La("GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD")) {
                p.chercheA = t;
                if (!p.serreA) p.serreA = t ? t : 1;
                if (t - p.serreA < placement::kPlaceMs) return;
            }
            g.demande=true;g.demandeA=t;
            if(ModeStable() && !APortee(A::GET_ENTITY_COORDS(c.moi,false),e)){Retirer(p);return;}
            if (!Creer(p, e, ou)) {
                const int refus = p.refus;
                Retirer(p);
                p.refus = refus;
                return Plus_tard(p, t, refus < 30 ? 100 : 5000);  // le jeu refuse selon le fil de script du moment : redemander
            }
            if (e.vehicule) g.assis[place].Note(t, AttenteAssis(place, Loin(e.pos, c.etat[c.ma_place].pos))), g.assis[place].utile = false;  // un corps de plus. Un refus du jeu n'en est pas un : il se redemande aussitot
            p.phase = Phase::kCreation;
            p.depuis = t;
            Noter("hnh_arrivee creation=1");
            return;
        }
        case Phase::kCreation: {
            Ref fait{};
            if(bon && (e.modele!=p.annonce || !(e.drapeaux&HNH_VIVANT))){Retirer(p);return;}
            const int a = Arrive(p.attente, &fait);
            if(a==0)p.attente.candidat={};
            // Connu des sa premiere image : la foule ne le decrit a personne, et il ne peut plus etre oublie.
            if(a>0 && !Meme(fait,c.moi) && !DejaPris(fait,&p) && (!registre::Connait(fait) || registre::EnRetrait(fait)))
            {
                registre::Naitre(Morceau::kPantins,fait,Modele(fait),p.attente.script,static_cast<std::uint8_t>(place));
                // 1.17 : il ne se montre qu'a sa place, et quand le corps d'avant s'en va (kPreparation).
                if (ModeStable() && La("SET_ENTITY_ALPHA")) A::SET_ENTITY_ALPHA(fait, 0, false);
                ++g.compte.neufs;
            }
            if (a == 0 || (a>0 && ModeStable() && !Confirme(p.attente,fait,t))) {
                if (t - p.depuis < kAbandon) return;
                Noter("pantins : joueur %u, son personnage n'est pas arrive en vingt secondes : redemande", place);
                Retirer(p);
                return Plus_tard(p, t, 10000);
            }
            Lacher(p.attente);
            RendreModele(p.modele);
            if (a < 0) return Plus_tard(p, t, p.refus < 30 ? 100 : 5000);
            if (!Quelquun(fait) || Meme(fait,c.moi) || DejaPris(fait,&p) || !A::DOES_ENTITY_EXIST(fait) ||
                (ModeStable() && Modele(fait)!=p.modele)) {
                Noter("hnh_arrivee refuse=1");
                if(!DejaPris(fait,&p))Supprimer(fait);  // ne de notre demande, et de travers : il ne reste pas la
                return Plus_tard(p,t,500);
            }
            p.ped = fait;
            g.suivi[place] = placement::Suivi{};
            g.suivi[place].ped = fait;
            p.phase = Phase::kPreparation;
            p.depuis = t;
            p.refus = 0;
            return;
        }
        case Phase::kPreparation:
            // Ne jamais asseoir, armer ou habiller une référence sur sa première image.
            if(!bon || !Quelquun(c.moi)){
                if(t-p.depuis>=3000u) Retirer(p);
                return;
            }
            if(e.modele!=p.annonce || !(e.drapeaux&HNH_VIVANT)){Retirer(p);return;}
            if(ModeStable() && t-p.depuis<96u)return;
            if(Meme(p.ped,c.moi) || DejaPris(p.ped,&p) || !A::DOES_ENTITY_EXIST(p.ped) ||
               (ModeStable() && Modele(p.ped)!=p.modele)){
                Noter("hnh_arrivee refuse=1");
                if(!DejaPris(p.ped,&p))Supprimer(p.ped);
                return Plus_tard(p,t,500);
            }
            if(!A::DOES_ENTITY_EXIST(c.moi))return;
            if(ModeStable() && !APortee(A::GET_ENTITY_COORDS(c.moi,false),e)){Retirer(p);return;}
            if(!p.prepare) {
                Preparer(p,c,place);
                p.prepare=true;
                return;
            }
            // Le corps d'avant est encore visible, et rien ne s'efface dans ce passage : le neuf attend, invisible. Jamais deux a la fois.
            if (Quelquun(g.relais[place].ped) && !registre::Peut()) return;
            // 1.17 : a sa place d'abord, un peu d'attente s'il le faut, puis montre. Au loin, il est ne la ou l'ami va : il y reste.
            if (ModeStable() && !e.vehicule && !(e.drapeaux & (HNH_ENTRE|HNH_SORT|HNH_SAUTE|HNH_TOMBE)) && t - p.depuis < 700u) {
                const Vec3 la = A::GET_ENTITY_COORDS(p.ped, false);
                const float ici[3] = {la.x, la.y, la.z};
                const bool labas = DeMoi(c, la) > kOrdresRetour;
                if (Loin(e.pos, ici) > (labas ? 14.0f : 0.4f) && (labas || Loin(e.pos, c.etat[c.ma_place].pos) <= kOrdresRetour) && tables::Entier(p.ped, DeMoi(c, la) <= kOrdres) && !OccupeParUnePorte(p.ped) &&
                    (EnLAir(p.ped) || placement::Poser(g.suivi[place], g.compte, p.ped, e.pos, e.cap, t, DeMoi(c, la)) == placement::Fait::kRien)) return;
            }
            // Une copie neuve n'est pas toujours dessinee (VI:MP, meme version). Ici, le 31/12 a 13:51:47 : encore transparente 2,7 s apres sa naissance.
            if(La("SET_ENTITY_ALPHA")) A::SET_ENTITY_ALPHA(p.ped,255,false);
            FinRelais(place);
            p.modeleVerifieA=t;
            p.phase=Phase::kLa;
            p.frais=t;
            Noter("hnh_arrivee pret=1");
            return;
        case Phase::kLa: break;
    }
    // Son corps assis s'en va (plus bas). Tant que le jeu ne l'a pas efface, il reste le sien : sinon « vehicules » le croirait rendu au jeu, assis, et referait la
    // voiture de tous.
    if (p.partA) {
        if (Quelquun(p.ped) && A::DOES_ENTITY_EXIST(p.ped) && t - p.partA < 1500u) return;
        p.phase = Phase::kAucun;  // le registre l'a deja
        return Refaire(p, g.reprises[place], e, t, 4000u);
    }
    if (!Quelquun(p.ped) || Meme(p.ped,c.moi) || !A::DOES_ENTITY_EXIST(p.ped)) {  // le jeu l'a range : on le refait
        if(!DejaPris(p.ped,&p))Supprimer(p.ped,p.modele);  // s'il ne l'avait perdu qu'un instant, il partira quand meme
        return Plus_tard(p, t, 500);
    }
    if(ModeStable() && t-p.modeleVerifieA>=750u) {
        p.modeleVerifieA=t;
        if(Modele(p.ped)!=p.modele){
            Noter("hnh_arrivee refuse=1");
            if(!DejaPris(p.ped,&p))Supprimer(p.ped,p.modele);
            return Plus_tard(p,t,500);
        }
    }
    if (!bon) {
        // Plus de nouvelles : il s'arrete, et il baisse son arme.
        if ((p.m.geste == Geste::kAller || (Montre(1) && p.m.geste == Geste::kRester && p.m.visait)) && !e.vehicule && !(e.drapeaux & (HNH_ENTRE|HNH_SORT)) &&
            t - p.frais > 700 && !OccupeParUnePorte(p.ped)) {
            if ((!ModeStable() || AssezPres(p, c, A::GET_ENTITY_COORDS(p.ped, false))) && !A::IS_PED_DEAD_OR_DYING(p.ped, true)) A::TASK_STAND_STILL(p.ped, -1);
            p.ordreMarche=false; p.m.geste = Geste::kRien; p.m.visait = false;
        }
        return;
    }
    p.frais = t;
    if (e.modele != p.annonce) {
        // Attendre un changement de modèle confirmé et la fin de la
        // transition. Une place attribuée durablement n'est pas une entrée.
        if(ModeStable()) {
            if((e.drapeaux&(HNH_ENTRE|HNH_SORT|HNH_TIRE|HNH_FRAPPE)) ||
               EntreEnVoiture(p.ped) ||
               (EncoreAssis(p.ped) && !e.vehicule && !A::IS_PED_DEAD_OR_DYING(p.ped,true))) {  // mort au volant, il n'en sortira jamais seul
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
    if (ModeStable()) {
        const bool etaitLoin = p.loin;
        const bool assezPres = AssezPres(p, c, ici);
        p.separe = Separe(c, place, p, Loin(e.pos, vu.pos));
        if (!assezPres) return Eloigne(c, place, p, e, vu, DeMoi(c, ici), !etaitLoin);
        if (etaitLoin) { p.m = Memoire{}; p.perdu = 0; p.raide = false; }  // de retour pres de moi : tout est a redire
    } else if (!tables::Entier(p.ped, true)) return;  // ni ordre, ni arme, a un personnage que le jeu a simplifie
    // Il est descendu d'une voiture qui roule, et sa copie y reste assise : le jeu attend qu'elle s'arrete pour l'en laisser sortir (au banc : 5,4 s, a dix-neuf
    // metres de lui). Sa vraie place est connue : a plus de trois metres, elle est refaite la, a pied. Voiture arretee : seulement si le geste normal n'a rien donne.
    // « A pied » se prouve : il marche, il court, ou il ne bouge pas. Une place accordee avant qu'il s'asseye, ou retiree un instant a qui roule, n'est pas une sortie.
    if (const HnhEtat& dit = c.etat[place]; dit.vehicule) p.monte = true, p.resteA = 0;
    else if (p.monte && !EncoreAssis(p.ped)) p.monte = false, p.resteA = 0;
    else if (!p.monte || !ModeStable() || vu.mort || (dit.drapeaux & (HNH_VIVANT|HNH_ENTRE|HNH_SORT)) != HNH_VIVANT || Loin(dit.pos, vu.pos) <= kResteM ||
             (!(dit.drapeaux & (HNH_MARCHE|HNH_COURT|HNH_SPRINTE)) && std::hypot(dit.vitesse[0], dit.vitesse[1]) > 1.0f)) p.resteA = 0;
    else if (!p.resteA) p.resteA = t ? t : 1;
    else if (t - p.resteA >= (AssiseEnRoulant(p.ped) ? kResteMs : kGesteMs) && g.reprises[place].Peut(t) && !DejaPris(p.ped, &p) && Modele(p.ped) == p.modele) {
        p.partA = t ? t : 1;
        return Supprimer(p.ped, p.modele);
    }
    if (!vu.mort) Raidir(p);
    if (Montre(1)) {
        if (!p.vraie && !vu.mort) Reserve(p);
        Camp(p, c, place);
    }
    // Il ne vise qu'avec la bonne arme, vue dans sa main (Armer), et si elle tire. Sinon : rien, comme en 1.15.9.
    if(ModeStable() && !(Montre(1) && e.arme && p.suiviArme.confirmee && p.suiviArme.cible==e.arme && p.feu.Lire(e.arme)))
        e.drapeaux&=~static_cast<std::uint32_t>(HNH_VISE);
    gestes::Devancer(c, place, e, p.m);
    const Ordre o = Decider(e, vu, p.m, t, ModeStable());
    // Véritable changement de zone confirmé. Le nouveau corps passe par
    // le chargement normal du modèle, sans téléporter une entité existante.
    if(ModeStable() && p.m.transfert && t-p.m.transfertDepuis>=kRuptureMs &&
       g.reprises[place].Peut(t) && o.geste==Geste::kAller &&
       RepliqueAPied(c,place,p,e) && !(e.drapeaux&HNH_SAUTE) &&
       !OccupeParUnePorte(p.ped) && !DejaPris(p.ped,&p) && Modele(p.ped)==p.modele &&
       A::DOES_ENTITY_EXIST(c.moi) && APortee(A::GET_ENTITY_COORDS(c.moi,false),e)) {
        Refaire(p, g.reprises[place], e, t);
        return;
    }
    if (o.geste==Geste::kAssis) {
        if (e.vehicule && !g.assis[place].utile && EncoreAssis(p.ped)) g.assis[place].utile = true;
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
    if (o.geste == Geste::kRevenir) {  // vivant de nouveau : un corps neuf, la ou il est. Qui meurt ici sans cesse n'est pas refait sans cesse
        Reprises& r = g.reprises[place];
        if (!r.Peut(t) && t - r.quand < 4000u) return;
        r.Note(t, 4000u);
        Retirer(p);
        return;
    }
    // Sa sante n'est jamais recopiee : « combat » y tient une reserve et y mesure les coups. Seule sa mort se montre (Geste::kMourir).
    if (o.geste != Geste::kAssis && o.geste != Geste::kMourir) Armer(c,place,p,e);
    if (!A::DOES_ENTITY_EXIST(p.ped)) return;
    // Mode classique : d'un coup la ou il est, comme en 1.16.1. Simplifie, il ne se pose pas (tables::SePose, redemande dans Faire) : son corps est refait la-bas.
    if (!ModeStable() && o.replacer && !(e.drapeaux & (HNH_ENTRE|HNH_SORT)) && g.reprises[place].Peut(t) && !tables::SePose(p.ped, false, true)) return Refaire(p, g.reprises[place], e, t);
    if (ModeStable() && Rejoindre(c, place, p, e, o, vu)) return;  // 1.17 : posee dans cette image ; sa marche reprend a la suivante
    // Un petit pas vient peut-etre de la porter plus loin : entiere au debut de cette image, elle ne l'est peut-etre plus. On le redemande juste avant l'ordre.
    if (ModeStable() && !EncoreEntiere(p.ped, c)) { p.m.geste = Geste::kRien; return; }
    // 1.16.1 : un geste en cours tient la copie. Sa fin lui rend aussitot sa marche.
    if (gestes::Suivre(c, place, p.ped, e, vu.pos, vu.cap, o.geste == Geste::kSauter, o.geste == Geste::kMourir, o.geste == Geste::kRester, p.suiviArme.confirmee && p.suiviArme.cible == e.arme,
                        OccupeParUnePorte)) p.m.geste = Geste::kRien;
    else Faire(p, e, o);
}

// ------------------------------------------------------------------ ce que la page appelle
// L'autre heros de mon histoire (Jason ou Lucia), quand un ami joue ce meme personnage pres de moi : deux fois le meme a l'ecran. Le mien quitte les
// yeux, rien d'autre : ni ordre, ni deplacement, ni effacement. Jamais en mission, ni assis (il conduit, ou je le conduis), ni si l'histoire l'avait
// deja cache. Rendu des que ce n'est plus vrai.
inline void RendreSosie() {
    if (Quelquun(g.sosie) && A::DOES_ENTITY_EXIST(g.sosie)) {
        g.sosieDu = !registre::PeutSeCacher(g.sosie);  // simplifie : le montrer arreterait le jeu. « finir » recommence, meme apres la partie
        if (g.sosieDu) return;
        A::SET_ENTITY_VISIBLE(g.sosie, true);
    }
    g.sosie = Ref{};
    g.sosieDu = false;
}
inline void Sosie(const Contexte& c) {
    const std::uint32_t t = c.temps_ms;
    if (t - g.sosieA < (Quelquun(g.sosie) ? 100u : 500u)) return;
    g.sosieA = t;
    if (!Montre(1) || !La("VI_GET_SECONDARY_PLAYER_PED") || !La("SET_ENTITY_VISIBLE") || !La("IS_ENTITY_VISIBLE")) return RendreSosie();
    const Ref lui = registre::Jeu<Ref>("VI_GET_SECONDARY_PLAYER_PED");
    if (Quelquun(g.sosie) && !Meme(g.sosie, lui)) RendreSosie();  // j'ai change de heros, ou l'histoire a change le sien
    if (!Quelquun(lui) || Meme(lui, c.moi) || !A::DOES_ENTITY_EXIST(lui) || (c.etat[c.ma_place].drapeaux & HNH_EN_MISSION) != 0 ||
        Quelquun(registre::Jeu<Ref>("GET_VEHICLE_PED_IS_USING", lui.lo, lui.hi, false))) return RendreSosie();
    const std::uint64_t modele = Modele(lui);
    const Vec3 la = A::GET_ENTITY_COORDS(lui, false);
    bool deux = false;
    for (std::uint32_t k = 0; k < HNH_JOUEURS && !deux; ++k) {
        const Corps& p = g.corps[k];
        if (k == c.ma_place || p.phase != Phase::kLa || p.modele != modele || !Quelquun(p.ped)) continue;
        const Vec3 ici = A::GET_ENTITY_COORDS(p.ped, false);
        deux = std::hypot(ici.x - la.x, ici.y - la.y, ici.z - la.z) < 60.0f;
    }
    if (deux) g.sosieVuA = t, g.sosieDu = false;
    if (Quelquun(g.sosie)) { if (t - g.sosieVuA > 3000u) RendreSosie(); return; }  // trois secondes : le temps que le corps de l'ami renaisse
    if (!deux || !registre::PeutSeCacher(lui) || !A::IS_ENTITY_VISIBLE(lui)) return;
    Jalon(Morceau::kPantins, "cacher sosie", t);
    A::SET_ENTITY_VISIBLE(lui, false);
    g.sosie = lui;
    Noter("hnh_corps1161 sosie=1");
}
inline void tout_retirer(Contexte& c) {
    g.ms = c.temps_ms;
    RendreSosie();
    for (std::uint32_t k = 0; k < HNH_JOUEURS; ++k) {
        g.reprises[k] = g.auLoin[k] = g.assis[k] = Reprises{};
        g.suivi[k] = placement::Suivi{};
        Retirer(g.corps[k]);
        FinRelais(k);
        c.pantin[k] = Ref{};
    }
    g.demande=g.voiture=false;
    gestes::ToutRetirer();
    g.mienne=Mienne{};
    g.su = 0;  // la prochaine partie redemande ce que le jeu sait faire
}
// Une ligne rare : combien d'amis, combien de corps, combien attendent caches, combien sont partis, et combien l'ont fait trop tard.
inline void Bilan(const Contexte& c) {
    unsigned amis = 0, corps = 0;
    for (std::uint32_t k = 0; k < HNH_JOUEURS; ++k) {
        amis += k != c.ma_place && (c.presents >> k & 1u);
        corps += g.corps[k].phase == Phase::kLa || g.corps[k].phase == Phase::kPreparation;
    }
    const std::uint64_t vu = amis | corps << 4 | std::uint64_t{registre::Caches() & 0xFFu} << 8 | std::uint64_t{g.nes.retires} << 16 | std::uint64_t{g.nes.tardifs} << 40;
    if (vu == g.bilan || (g.bilanA && c.temps_ms - g.bilanA < 10000u)) return;
    g.bilan = vu;
    g.bilanA = c.temps_ms ? c.temps_ms : 1;
    Noter("hnh_corps1161 amis=%u corps=%u caches=%u retires=%u tardifs=%u", amis, corps, registre::Caches(), g.nes.retires, g.nes.tardifs);
}
// 1.17 : « hnh_ami1170 », pour les dix secondes d'avant. L'ecart a pied et pres de moi, sa hauteur, ce que le jeu fait de la poussee (tient), les corps remis a
// leur place, ceux refaits, les gestes, et pourquoi un geste ne s'est pas vu. Pas de ligne si personne n'etait a pied.
inline void BilanDesAmis(const Contexte& c) {
    const std::uint32_t t = c.temps_ms;
    if (!g.amiA) g.amiA = t ? t : 1;
    if (t - g.amiA < 10000u) return;
    g.amiA = t ? t : 1;
    const placement::Compte n = std::exchange(g.compte, placement::Compte{});
    const gestes::Raisons r = gestes::Periode();
    if (!n.mesures && !n.loins && !n.neufs && !r.recus) return;
    const double m = std::max(n.mesures, 1u);
    Noter("hnh_ami1170 ecart_cm=%d pire_cm=%d hauteur_cm=%d hauteur_moyenne_cm=%d tient_pct=%d pas=%u remis=%u attentes=%u loin_cm=%d pire_loin_cm=%d neufs=%u relais=%u",
          static_cast<int>(100 * n.ecart / m), static_cast<int>(100 * n.pireEcart), static_cast<int>(100 * n.pireHauteur), static_cast<int>(100 * n.hauteur / m),
          n.demande > 0.5 ? static_cast<int>(100 * n.fait / n.demande) : 100, n.pas, n.remis, n.attentes, n.loins ? static_cast<int>(100 * n.loin / n.loins) : 0,
          static_cast<int>(100 * n.pireLoin), n.neufs, n.relais);
    if (n.refus) Noter("hnh_ami1170 refus=%u refus_m=%d", n.refus, static_cast<int>(n.refusM));  // sa « place d'avant » manquait : pas pose
    if (r.recus) Noter("hnh_gestes1170 recus=%u montres=%u fins=%u tard=%u loin=%u travers=%u occupe=%u bouge=%u plein=%u mort=%u refuses=%u", r.recus, r.montres, r.fins,
                       r.pertes[gestes::kTard], r.pertes[gestes::kTropLoin], r.pertes[gestes::kDeTravers], r.pertes[gestes::kOccupe], r.pertes[gestes::kBouge],
                       r.pertes[gestes::kPlein], r.pertes[gestes::kMort], r.refuses);
}
// Une fois par seconde, sur notre seul registre : un corps ne pour un ami, et qui n'est pas celui qu'il a, s'en va, quel que soit le chemin qui l'a laisse la.
inline void Balayer(std::uint32_t t) {
    if (t - g.balaiA < 1000u) return;
    g.balaiA = t;
    for (std::size_t k = g.nes.fiches.size(); k-- > 0;) {
        const registre::Fiche f = g.nes.fiches[k];
        if (f.retirer || f.place >= HNH_JOUEURS) continue;
        const Corps& p = g.corps[f.place];
        const bool leSien = p.phase == Phase::kCreation ? Meme(p.attente.candidat, f.r) : (p.phase == Phase::kLa || p.phase == Phase::kPreparation) && Meme(p.ped, f.r);
        if (!leSien && !Meme(g.relais[f.place].ped, f.r)) Supprimer(f.r, f.modele, true);
    }
}
inline void tour(Contexte& c) {
    g.ms = c.temps_ms;
    registre::Voir(c);
    finir(c.temps_ms);
    Balayer(c.temps_ms);
    if (!c.api || !Quelquun(c.moi) || c.ma_place>=HNH_JOUEURS || !PeutCreer()) return;
    gestes::Tour(c);
    const std::uint32_t t = c.temps_ms;
    if (!(c.etat[c.ma_place].drapeaux & (HNH_TIRE|HNH_RECHARGE|HNH_FRAPPE))) g.occupeA = 0;
    else if (!g.occupeA) g.occupeA = t ? t : 1;
    for (std::uint32_t k = 0; k < HNH_JOUEURS; ++k) {
        Corps& p = g.corps[k];
        if ((p.phase==Phase::kLa || p.phase==Phase::kPreparation) && Meme(p.ped,c.moi)) { p=Corps{}; c.pantin[k]=Ref{}; continue; }
        if (k == c.ma_place || !(c.presents >> k & 1u)) {
            Retirer(p);
            FinRelais(k);
            c.pantin[k] = Ref{};
            continue;
        }
        // Le corps d'avant ne sert qu'a un ami vivant, a pied, dont le neuf est en route.
        if (Relais& r = g.relais[k]; Quelquun(r.ped)) {
            const Vec3 la = A::GET_ENTITY_COORDS(r.ped, false);
            const float ici[3] = {la.x, la.y, la.z};
            if (t - r.depuis > 15000u || (c.frais[k] && !(c.etat[k].drapeaux & HNH_VIVANT)) || c.etat[k].vehicule || c.assis[k] || Loin(c.etat[k].pos, ici) > kRelaisM ||
                Loin(c.etat[k].pos, c.etat[c.ma_place].pos) > 300.0f) FinRelais(k);
        }
        Avancer(c, k, p);
        c.pantin[k] = Quelquun(corps(k)) ? corps(k) : g.relais[k].ped;
        c.separes = (c.separes & ~(1u << k)) | (p.separe || Quelquun(g.relais[k].ped) ? 1u << k : 0u);
    }
    Sosie(c);
    Bilan(c);
    BilanDesAmis(c);
}
inline void evenement(Contexte& c, const HnhEvenement& ev) {
    if (gestes::Evenement(c, ev)) return;
    if ((ev.sorte != HNH_EV_DEPART && ev.sorte!=HNH_EV_ARRIVEE) || ev.de >= HNH_JOUEURS) return;
    if (ev.de==c.ma_place) return;
    if ((g.corps[ev.de].phase==Phase::kLa || g.corps[ev.de].phase==Phase::kPreparation) && Meme(g.corps[ev.de].ped,c.moi))
        g.corps[ev.de]=Corps{};
    else Retirer(g.corps[ev.de]);
    FinRelais(ev.de);
    c.pantin[ev.de] = Ref{};
    c.assis[ev.de]=0;
    c.frais[ev.de]=false; // ne jamais transmettre le dernier état de l’ancien occupant au nouveau
}

}  // namespace hnh_online::pantins
