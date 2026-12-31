// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : le registre de ce que nous avons fait naitre, et de ce qui doit partir. « Un ami = un corps » (1.16.1).
//
// Pourquoi. Dans le jeu, chaque personnage et chaque voiture appartient au script qui l'a cree. Notre menu passe tantot apres un script, tantot apres
// un autre. Lances depuis un autre que le leur, DELETE_PED (0x1A232E0) et DELETE_VEHICLE (0x1D291E0) ne font rien, ne le disent pas, et vident quand
// meme la poignee ; SET_..._AS_NO_LONGER_NEEDED (0x1556B00) ne fait rien non plus, mais laisse la poignee pleine. L'ancien corps d'un ami restait
// donc la, visible, pendant qu'un second naissait ailleurs.
//
// La regle. Rien ne nait ni ne part pendant un passage sans droit (Peut). Ce qui doit partir est cache tout de suite, puis efface ; tant que le jeu dit
// qu'il existe, il reste ici, cache, et on recommence au passage suivant. « pantins » appelle Tour a chaque image, et aussi apres la partie.
//
// Trois choses que « carte » a lues dans le programme, et dont personne d'autre n'a a s'occuper (rendus\noyau.md) :
//   * pendant un secours, le noyau n'appelle pas ces fonctions et rend zero : une reponse vide n'y prouve pas un depart ;
//   * quand le script de l'histoire se termine ou change (HNH_SCRIPT_NUMERO), le jeu lache nos corps et nos voitures (0x13C6BE0). Ils restent la, a
//     personne, et DELETE_... ne peut plus rien sur eux : ils sont repris (SET_ENTITY_AS_MISSION_ENTITY), et alors seulement effaces ;
//   * la reserve des choses tenues est commune a tout le jeu, et pleine elle l'arrete (0xCB5A5B) : ce qui est rendu est verifie, et Plein() arrete les
//     naissances avant.
#pragma once
#include "hnh_online_contexte.hpp"
#include "hnh_online_tables.hpp"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <vector>

namespace hnh_online::registre {

using Ref = shvi_entity_ref;
struct Point { float x, y, z, w; };
// Comment cela doit partir. Efface : cache tout de suite. Rendu : laisse visible au jeu, qui le range quand personne ne regarde ; tenu ici seulement
// jusqu'a ce que le jeu l'ait vraiment repris.
enum class Sorte : std::uint8_t { kPieton, kVoiture, kPietonRendu, kVoitureRendue };
inline constexpr std::uint8_t kPersonne = 255;
inline constexpr float kPresM = 80.0f;               // comme les ordres de « pantins » : au-dela, le jeu a pu simplifier un personnage
inline constexpr float kMuetM = 60.0f;               // la lecture des morceaux ne repond pas : le jeu simplifie des 72 m, parfois avant dans une foule
inline constexpr std::uint32_t kAbsentMs = 500;      // disparu sans nous : une demi-seconde pour en etre sur
inline constexpr std::uint32_t kReprendreMs = 3000;  // noyau d'avant : son script ne repasse pas, on en redevient proprietaire. Avec le nouveau : tout de suite
inline constexpr std::size_t kPlein = 24;            // tant de choses qui refusent de partir : on ne fait plus rien naitre
inline constexpr std::uint32_t kOublierMs = 600000;  // rendu au jeu depuis dix minutes : il est au jeu
inline constexpr std::uint32_t kVisageMs = 120000;   // le visage d'un ami parti, ou celui qu'il avait avant : pas un passant, deux minutes encore
inline constexpr std::uint32_t kJeuneMs = 3000, kEnCoursMs = 20000;  // une voiture neuve : trois secondes, et vingt au plus si le jeu dit qu'elle n'est pas finie
inline constexpr std::uint32_t kFileP = 3;           // passages du menu : le jeu pose une tenue une ou deux images apres l'ordre

struct Fiche {
    Ref r{};
    std::uint64_t modele = 0;
    std::uint32_t script = 0;  // le numero du script qui l'a cree ; 0 : inconnu
    std::uint32_t retireA = 0, essaiA = 0, absentA = 0, renduA = 0, ordreA = 0;
    Morceau qui = Morceau::kPantins;
    Sorte sorte = Sorte::kPieton;
    std::uint8_t place = kPersonne;  // l'ami dont c'est le corps
    bool retirer = false, cache = false, voile = false, rendu = false, ordre = false, tardif = false, dit = false;  // voile : transparent, faute de pouvoir etre cache
    bool tenue = false;              // assise dans une voiture partagee : « vehicules » la rendra avec elle, cachee en attendant
    bool lachee = false;             // le script de l'histoire a change : presente, mais a personne
    std::uint32_t habillee = 0;      // le passage ou sa derniere tenue a ete donnee au jeu ; 0 : jamais
};
struct Livre {
    std::vector<Fiche> fiches;
    std::vector<std::uint64_t> modeles;  // a rendre au jeu des que le script du moment en a le droit
    unsigned retires = 0, tardifs = 0, sansDroit = 0, reprises = 0;
    std::uint32_t numero = 0, lacheeA = 0;  // le script de l'histoire au dernier passage permis
    std::array<Ref, 64> partis{};           // les derniers effaces : la foule partagee garde un instant sa lecture d'eux
    std::size_t parti = 0;
    struct Vu { std::uint64_t modele = 0; std::uint32_t a = 0; };
    std::array<Vu, 2 * HNH_JOUEURS> visages{};  // ceux des joueurs, avec ceux qu'ils avaient avant
    struct Assise { Ref r{}; std::uint32_t a = 0, vuA = 0, ordreA = 0; };
    std::vector<Assise> passagers;          // de vrais passants du jeu, assis dans une voiture qu'un ami a prise (LaisserDedans)
    struct Nee { Ref r{}; std::uint32_t vecu = 0; };
    std::vector<Nee> nees;                  // les voitures nees ici il y a moins de vingt secondes (VoitureNee)
    std::uint32_t heure = 0;
    std::uint32_t passes = 1, passeA = 0;   // les passages du menu, un par image (Tour)
};
// « pantins » le garde dans sa memoire (pantins::Tout) : elle survit a la partie, et chaque PC des essais a la sienne.
inline Livre*& Ou() { static Livre* l = nullptr; return l; }
inline Livre& L() { static Livre seul; return Ou() ? *Ou() : seul; }

template <class R = void, class... X> inline R Jeu(const char* nom, X... x) { return shvi::invoke<R>(shvi::sdk::EngineHash(nom), x...); }
inline bool La(const char* nom) { return shvi::api() && shvi::native_exists(shvi::sdk::EngineHash(nom)); }
inline bool Quelquun(const Ref& r) { return r.lo != 0 || r.hi != 0; }
inline bool Meme(const Ref& a, const Ref& b) { return a.lo == b.lo && a.hi == b.hi; }
inline bool Existe(const Ref& r) { return Quelquun(r) && Jeu<bool>("DOES_ENTITY_EXIST", r.lo, r.hi); }
inline bool Voiture(Sorte s) { return s == Sorte::kVoiture || s == Sorte::kVoitureRendue; }
inline bool Rendre(Sorte s) { return s == Sorte::kPietonRendu || s == Sorte::kVoitureRendue; }

// ------------------------------------------------------------------ le script du moment
// Le numero du script apres lequel nous passons (7 : l'histoire, le 31 decembre) ; 0 : aucun, ou ce jeu ne sait pas le dire.
inline std::uint32_t Script() {
    if (La("HNH_SCRIPT_NUMERO")) return static_cast<std::uint32_t>(Jeu<std::uint64_t>("HNH_SCRIPT_NUMERO"));
    return La("GET_ID_OF_THIS_THREAD") ? static_cast<std::uint32_t>(Jeu<int>("GET_ID_OF_THIS_THREAD")) : 0u;
}
// Ce passage a-t-il le droit de faire naitre et de retirer ? Le noyau 1.16.1 le dit. Un noyau plus ancien ne dit rien : comme avant, on essaie ; il ne
// ramene le menu sur le script de l'histoire qu'apres une creation refusee.
inline bool Peut() { return !La("HNH_SCRIPT_PEUT") || (Jeu<std::uint64_t>("HNH_SCRIPT_PEUT") & 0xFF) != 0; }
// La question que le jeu se pose avant d'effacer (0x3C35030, la meme comparaison que 0x1A232E0). 1 : oui. 0 : non. -1 : ce jeu ne sait pas le dire.
inline int ANous(const Ref& r) { return !La("DOES_ENTITY_BELONG_TO_THIS_SCRIPT") ? -1 : Jeu<bool>("DOES_ENTITY_BELONG_TO_THIS_SCRIPT", r.lo, r.hi) ? 1 : 0; }

// ------------------------------------------------------------------ les fiches
inline Fiche* De(const Ref& r) {
    if (Quelquun(r)) for (Fiche& f : L().fiches) if (Meme(f.r, r)) return &f;
    return nullptr;
}
// Encore dans le monde alors qu'on l'a retire : ni decrit, ni compte, ni repris par personne.
inline bool EnRetrait(const Ref& r) { const Fiche* f = De(r); return f && f->retirer; }
// Un vrai passant de ce jeu, simplifie, au volant d'une voiture qu'un ami vient de prendre : ni a nous, ni a effacer. Il reste assis, sans un ordre, et il en
// descend des qu'il est entier (Tour).
inline bool Dedans(const Ref& r) {
    return Quelquun(r) && std::any_of(L().passagers.begin(), L().passagers.end(), [&r](const Livre::Assise& x) { return Meme(x.r, r); });
}
inline void LaisserDedans(const Ref& r, std::uint32_t t) { if (Quelquun(r) && !Dedans(r)) L().passagers.push_back({r, t, t, 0}); }
inline void OublierDedans(const Ref& r) { std::erase_if(L().passagers, [&r](const Livre::Assise& x) { return Meme(x.r, r); }); }  // sa voiture n'est plus a personne, ils sont de la rue
// Quelqu'un de la rue, retire alors qu'il etait encore assis au loin : simplifie, il ne peut etre ni efface, ni cache. Transparent, il attend dans sa voiture
// d'etre entier. Il ne la conduit pas : elle se pousse comme une voiture vide.
inline bool DeLaRue(const Ref& r) {
    const Fiche* f = De(r);
    return (f && f->retirer && !f->rendu && f->sorte == Sorte::kPieton && f->qui == Morceau::kMonde) || Dedans(r);
}
// Efface il y a peu, et bien parti. Decrit une derniere fois par un maitre de la foule, il renaissait chez tous les autres.
inline bool Parti(const Ref& r) {
    const auto& p = L().partis;
    return Quelquun(r) && std::any_of(p.begin(), p.end(), [&r](const Ref& x) { return Meme(x, r); }) && !Existe(r);
}
inline bool Connait(const Ref& r) { return De(r) || Dedans(r) || Parti(r); }
inline Fiche& Fait(const Ref& r, std::uint64_t modele, std::uint32_t script, Morceau qui, std::uint8_t place) {
    Fiche* f = De(r);
    if (!f) f = &L().fiches.emplace_back();
    f->r = r;
    if (modele) f->modele = modele;
    if (script) f->script = script;
    f->qui = qui;
    if (place != kPersonne) f->place = place;
    return *f;
}
// Les visages des joueurs, a chaque image. « pantins » l'appelle.
inline void Voir(const Contexte& c) {
    Livre& l = L();
    l.heure = c.temps_ms;
    for (std::uint32_t k = 0; k < HNH_JOUEURS; ++k) {
        const std::uint64_t m = c.etat[k].modele;
        if (!m || (k != c.ma_place && !(c.presents >> k & 1u))) continue;
        auto v = std::find_if(l.visages.begin(), l.visages.end(), [m](const Livre::Vu& x) { return x.modele == m; });
        if (v == l.visages.end()) v = std::max_element(l.visages.begin(), l.visages.end(), [&](const Livre::Vu& x, const Livre::Vu& y) {  // le plus ancien cede
            return (x.modele ? l.heure - x.a : ~0u) < (y.modele ? l.heure - y.a : ~0u);
        });
        *v = {m, l.heure};
    }
}
inline bool Porte(std::uint64_t modele) {
    const Livre& l = L();
    return modele && std::any_of(l.visages.begin(), l.visages.end(), [&](const Livre::Vu& x) { return x.modele == modele && l.heure - x.a < kVisageMs; });
}
// Le visage d'un joueur, le mien compris, meme s'il vient de partir ou d'en changer. A pied dans la foule partagee, il serait chez l'ami un second lui, ou
// un second moi.
inline bool Visage(const Contexte& c, std::uint64_t modele) {
    for (std::uint32_t k = 0; k < HNH_JOUEURS && modele; ++k)
        if ((k == c.ma_place || (c.presents >> k & 1u)) && c.etat[k].modele == modele) return true;
    return Porte(modele);
}
// Il vient de naitre. `script` : celui du passage qui l'a demande (Script(), lu juste avant script_function_call), pas celui du passage ou il arrive.
inline void Naitre(Morceau qui, const Ref& r, std::uint64_t modele, std::uint32_t script, std::uint8_t place = kPersonne, Sorte sorte = Sorte::kPieton) {
    if (!Quelquun(r)) return;
    std::erase_if(L().fiches, [&r](const Fiche& f) { return Meme(f.r, r); });  // la meme poignee ressert : une autre vie commence
    Fait(r, modele, script, qui, place).sorte = sorte;
}
// SET_ENTITY_VISIBLE lit le morceau 0x12 d'un personnage sans regarder s'il est la (0xb19f82) : au loin, simplifie, il ne l'a plus, et le jeu s'arrete.
// Un « non » compte a toute distance ; sans reponse, c'est la distance qui decide.
inline bool Proche(const Ref& r, float limite = kPresM) {
    const Ref moi = Jeu<Ref>("PLAYER_PED_ID");
    if (!Quelquun(moi)) return false;
    const Point la = Jeu<Point>("GET_ENTITY_COORDS", r.lo, r.hi, false), ici = Jeu<Point>("GET_ENTITY_COORDS", moi.lo, moi.hi, false);
    return std::hypot(la.x - ici.x, la.y - ici.y, la.z - ici.z) <= limite;
}
inline bool PeutSeCacher(const Ref& r) {
    if (const tables::Avis a = tables::Morceaux(r, {0x12}); a != tables::Avis::kInconnu) return a == tables::Avis::kOui;
    return Proche(r, kMuetM);
}
// Les places viennent du modele, comme dans hnh_online_vehicules.hpp (GabaritDe) : l'autre compte en donne trop a une deux places.
inline int Passagers(const Ref& v) {
    const std::uint64_t modele = La("GET_VEHICLE_MODEL_NUMBER_OF_SEATS") ? Jeu<std::uint64_t>("GET_ENTITY_MODEL", v.lo, v.hi) : 0;
    const int places = modele ? Jeu<int>("GET_VEHICLE_MODEL_NUMBER_OF_SEATS", modele) : 0;
    return places >= 1 && places <= 16 ? places - 1 : std::clamp(Jeu<int>("GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS", v.lo, v.hi), 0, 15);
}
// Cacher une voiture passe l'ordre a ceux qui y sont assis (0xb19ee8) : un seul, simplifie, et le jeu s'arrete. 0 : vide. 1 : ils sont tous entiers.
// 2 : quelqu'un de simplifie, ou rien pour le savoir.
inline int Assis(const Ref& v) {
    if (!La("GET_PED_IN_VEHICLE_SEAT") || !La("GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS")) return 2;
    int pire = 0;
    for (int s = -1, n = Passagers(v); s < n; ++s)
        if (const Ref q = Jeu<Ref>("GET_PED_IN_VEHICLE_SEAT", v.lo, v.hi, s); Quelquun(q)) pire = std::max(pire, PeutSeCacher(q) ? 1 : 2);
    return pire;
}
inline bool VoiturePeutSeCacher(const Ref& v) { return Proche(v) && Assis(v) < 2; }
inline void Cacher(Fiche& f) {
    if (Voiture(f.sorte)) {
        if (!VoiturePeutSeCacher(f.r)) return;  // elle reste visible jusqu'a son depart
    } else if (!PeutSeCacher(f.r)) {  // transparent : cette fonction-la ne lit aucun morceau (0x3c27ec0, puis 0x5459430 a chaque image)
        if (!f.voile && La("SET_ENTITY_ALPHA")) Jeu("SET_ENTITY_ALPHA", f.r.lo, f.r.hi, 0, false), f.voile = true;
        return;
    }
    if (!La("SET_ENTITY_VISIBLE") || (f.cache && !(La("IS_ENTITY_VISIBLE") && Jeu<bool>("IS_ENTITY_VISIBLE", f.r.lo, f.r.hi)))) return;
    Jeu("SET_ENTITY_VISIBLE", f.r.lo, f.r.hi, false);  // n'importe quel script en a le droit (0x3C259A0)
    f.cache = true;
}
// Le noyau 1.16.1 ne dit oui (Peut) que sur le script de l'histoire, celui qui a tout fait naitre ici. Pas a nous a ce moment-la : a personne.
inline bool NoyauNeuf() { return La("HNH_SCRIPT_PEUT"); }
// Le script qui l'a cree n'est plus, ou le jeu a deja repris ce corps. On en redevient proprietaire, dans le meme passage que l'effacement. L'appelant a
// verifie Peut ; jamais sans script (0x1852BB0 lirait une adresse vide), ni sur un personnage simplifie, ni au premier niveau de prudence.
inline bool Reprendre(const Fiche& f, std::uint32_t t) {
    if (!NoyauNeuf() && t - (f.renduA ? f.renduA : f.retireA) < kReprendreMs) return false;
    if (NiveauCombat() < 1 || !Script() || !La("SET_ENTITY_AS_MISSION_ENTITY")) return false;
    Jalon(f.qui, "reprendre corps", t);
    Jeu("SET_ENTITY_AS_MISSION_ENTITY", f.r.lo, f.r.hi, true, true);
    ++L().reprises;
    return ANous(f.r) != 0;
}
inline bool Fini(const Fiche& f, std::uint32_t t) {
    Livre& l = L();
    ++l.retires;
    l.tardifs += f.tardif || t - f.retireA > 1000u;
    if (!Rendre(f.sorte)) l.partis[l.parti++ % l.partis.size()] = f.r;
    return true;
}
// Une tenue vient d'etre donnee a cette copie (hnh_online_habits.hpp). Elle attend dans la file du jeu, et personne n'a lu ce que la file fait de quelqu'un qui
// n'est plus la : jusque-la, la copie reste, cachee si elle doit partir. Compte en passages, pas en millisecondes : une seule image peut durer une demi-seconde.
// Tour les compte, apres la partie aussi : l'attente finit toujours.
inline void Habiller(const Ref& r) { if (Fiche* f = De(r)) f->habillee = L().passes; }
inline bool TenueEnFile(const Fiche& f) { return f.habillee && L().passes - f.habillee < kFileP; }
// ------------------------------------------------------------------ une voiture trop jeune pour partir
// Le jeu prepare chaque voiture neuve dans une table de cent cases, sans controle. Effacee ou rendue avant d'etre finie, elle garde sa case pour toujours, et la
// cent unieme fige le jeu. « monde » et « vehicules » disent ici chaque naissance, a l'image ou elle est la. La regle n'est tenue qu'ici (Essayer), quel que
// soit celui qui retire : trop jeune, elle attend, cachee et sans contact avec moi, puis elle part. L'age est celui qu'elle a vecu, image apres image (Tour) :
// pendant une pause, la carte ou une sauvegarde, l'horloge avance, le menu passe encore, sans droit, et le jeu ne la finit pas.
inline void VoitureNee(const Ref& r) {
    if (!Quelquun(r)) return;
    std::erase_if(L().nees, [&r](const Livre::Nee& x) { return Meme(x.r, r); });
    L().nees.push_back({r, 0});
}
inline bool TropJeune(const Ref& r) {
    for (const Livre::Nee& x : L().nees) if (Meme(x.r, r)) return x.vecu < kJeuneMs || tables::EncoreEnCours(r);
    return false;
}
inline void Vieillir(std::uint32_t ms) {
    std::erase_if(L().nees, [ms](Livre::Nee& x) { return (x.vecu += ms) >= kEnCoursMs; });
}
// Cachee, elle reste solide : je passe au travers, a pied comme en voiture. Une image a la fois (Tour).
inline void Traverser(const Fiche& f) {
    const Ref moi = Jeu<Ref>("PLAYER_PED_ID");
    if (!Quelquun(moi) || !La("SET_ENTITY_NO_COLLISION_ENTITY") || !Existe(f.r) || !Proche(f.r, 15) || Jeu<bool>("IS_ENTITY_DEAD", f.r.lo, f.r.hi)) return;
    const Ref dans = Jeu<Ref>("GET_VEHICLE_PED_IS_USING", moi.lo, moi.hi, false), p = Quelquun(dans) ? dans : moi;
    if (Meme(dans, f.r) || Jeu<bool>("IS_ENTITY_DEAD", p.lo, p.hi)) return;
    Jeu("SET_ENTITY_NO_COLLISION_ENTITY", p.lo, p.hi, f.r.lo, f.r.hi, true);
}
// Un essai. Vrai : c'est fini, sa fiche peut partir.
inline bool Essayer(Fiche& f, std::uint32_t t) {
    f.essaiA = t;
    if (!Existe(f.r)) {
        if (!Peut()) return false;  // un secours : rien ne prouve qu'il est parti
        if (f.ordre || f.rendu) return Fini(f, t);
        if (!f.absentA) f.absentA = t ? t : 1;  // disparu tout seul : le jeu peut aussi ne plus le trouver un instant
        return t - f.absentA >= kAbsentMs && Fini(f, t);
    }
    f.absentA = 0;
    const std::uint64_t modele = Jeu<std::uint64_t>("GET_ENTITY_MODEL", f.r.lo, f.r.hi);
    if (modele && f.modele && modele != f.modele) return true;  // cette poignee designe quelqu'un d'autre
    const Ref moi = Jeu<Ref>("PLAYER_PED_ID");
    if (Meme(moi, f.r)) return true;
    const bool voiture = Voiture(f.sorte);
    // Elle va rester au jeu : elle doit se voir. Cachee avant d'arriver ici (monde::CacherVoiture), cette fiche n'en sait rien : le jeu le dit. Faux : quelqu'un
    // de simplifie y est assis, la remontrer arreterait aussi le jeu ; elle attend.
    const auto montrer = [&f] {
        if (!f.cache && (!La("IS_ENTITY_VISIBLE") || Jeu<bool>("IS_ENTITY_VISIBLE", f.r.lo, f.r.hi))) return true;
        if (!VoiturePeutSeCacher(f.r)) return false;
        Jeu("SET_ENTITY_VISIBLE", f.r.lo, f.r.hi, true);
        f.cache = false;
        return true;
    };
    if (f.sorte == Sorte::kVoiture && Quelquun(moi) && Meme(Jeu<Ref>("GET_VEHICLE_PED_IS_USING", moi.lo, moi.hi, false), f.r)) {
        if (!montrer()) return false;
        f.sorte = Sorte::kVoitureRendue;  // jamais sous le joueur : il la garde, le jeu la rangera
    }
    if (const int assis = f.sorte == Sorte::kVoiture ? Assis(f.r) : 0) {
        // Personne n'a lu ce que fait DELETE_VEHICLE avec quelqu'un dedans. Entiers, ils ont trois secondes pour en partir. Simplifies, ils y resteront : elle
        // est rendue avec eux, comme toute voiture de la rue. Deja cachee, elle attend : la remontrer arreterait aussi le jeu.
        if (assis == 1 && t - f.retireA < 3000u) return Cacher(f), false;
        if (!montrer()) return false;
        f.sorte = Sorte::kVoitureRendue;
    }
    if (!Rendre(f.sorte)) Cacher(f);
    // « vehicules » la tient tant qu'elle est assise. Debout, ou sa voiture partie : personne d'autre que nous ne s'en souvient.
    if (f.tenue && t - f.retireA >= 5000u && !Quelquun(Jeu<Ref>("GET_VEHICLE_PED_IS_USING", f.r.lo, f.r.hi, false))) f.tenue = false;
    if (f.tenue || !Quelquun(moi)) return false;  // personne : un chargement, on reprendra apres
    if (!Peut()) { ++L().sansDroit; return false; }
    if (f.ordre && t - f.ordreA < 250u) return false;  // demande et accepte : le jeu a quelques images pour le faire
    if (TenueEnFile(f) || (voiture && TropJeune(f.r))) return false;  // ni effacee, ni rendue au jeu
    const int nous = ANous(f.r);
    if (!voiture) {
        const Point la = Jeu<Point>("GET_ENTITY_COORDS", f.r.lo, f.r.hi, false), ici = Jeu<Point>("GET_ENTITY_COORDS", moi.lo, moi.hi, false);
        // Sans reponse de la memoire, la copie d'un ami est tenue pour entiere jusqu'a 80 m : la dire simplifiee fait refaire la voiture ou elle est assise.
        const bool pres = !ModeStable() || std::hypot(la.x - ici.x, la.y - ici.y, la.z - ici.z) <= (f.qui == Morceau::kMonde ? kMuetM : kPresM);
        if (!tables::Entier(f.r, pres) && !Rendre(f.sorte) && La("SET_PED_AS_NO_LONGER_NEEDED")) {
            // Simplifie : DELETE_PED ne ferait rien (0x1A233B3). Cache, il est rendu au jeu, qui le range loin des yeux ; on le suit jusqu'a son depart.
            if (f.rendu) return false;
            // Assis dans une voiture partagee, il partirait avec elle, en passant ordinaire. Il etait entier quand on l'a retire, et la voiture s'est eloignee
            // depuis : « vehicules » le garde, comme au premier essai ; sinon il attend, cache, qu'elle ne soit plus a nous.
            // Quelqu'un de la rue attend seulement : sa voiture n'est pas a refaire pour lui.
            if (f.qui != Morceau::kMonde && GarderAssise() && GarderAssise()(f.r, f.modele)) { f.tenue = true; return false; }
            if (const Ref dans = Jeu<Ref>("GET_VEHICLE_PED_IS_USING", f.r.lo, f.r.hi, false); Quelquun(dans)) {
                if (ANous(dans) > 0 || (!nous && !NoyauNeuf())) return false;
                if (const Fiche* elle = De(dans); f.qui == Morceau::kMonde && elle && elle->lachee && !elle->retirer) return false;  // l'histoire a change : elle va etre reprise
                if (f.qui == Morceau::kMonde && !f.cache) {  // sa voiture est au jeu : lui aussi, visible, et il repart avec elle. Le corps d'un ami, jamais
                    Jeu("SET_BLOCKING_OF_NON_TEMPORARY_EVENTS", f.r.lo, f.r.hi, false);
                    Jeu("SET_PED_KEEP_TASK", f.r.lo, f.r.hi, false);
                    if (f.voile) Jeu("SET_ENTITY_ALPHA", f.r.lo, f.r.hi, 255, false), f.voile = false;
                    f.sorte = Sorte::kPietonRendu;
                }
            }
            if (nous) {
                Jalon(f.qui, "rendre pieton", t);
                Ref r = f.r;
                Jeu("SET_PED_AS_NO_LONGER_NEEDED", shvi_p2u(&r));
                if (ANous(f.r) > 0) return false;  // le jeu ne l'a pas repris : on recommence
            } else if (!NoyauNeuf()) return false;  // un autre script le tient peut-etre encore
            f.rendu = true;
            f.renduA = t ? t : 1;
            return false;
        }
    }
    Ref r = f.r;
    if (Rendre(f.sorte)) {  // tenu pour rien, il use la reserve commune : verifie, et redemande
        if (!nous) return NoyauNeuf() && Fini(f, t);  // le jeu l'a deja lache : plus rien a rendre
        Jalon(f.qui, voiture ? "rendre voiture" : "rendre pieton", t);
        Jeu(voiture ? "SET_VEHICLE_AS_NO_LONGER_NEEDED" : "SET_PED_AS_NO_LONGER_NEEDED", shvi_p2u(&r));
        return ANous(f.r) <= 0 && Fini(f, t);
    }
    // Lache par le script d'avant, et loin de moi : le reprendre est un ordre, et de si loin ni un corps ni une voiture n'en recoit. Il est deja au jeu, qui le
    // range loin des yeux ; on le suit jusqu'a son depart, ou jusqu'a ce qu'il soit assez pres.
    if (!nous && (!Proche(f.r) || (!voiture && !tables::Entier(f.r, Proche(f.r, kMuetM))))) {
        if (!f.rendu) f.rendu = true, f.renduA = t ? t : 1;
        return false;
    }
    if (!nous && !Reprendre(f, t)) return false;
    if (!ModeStable()) Jeu("SET_ENTITY_AS_MISSION_ENTITY", f.r.lo, f.r.hi, true, true);
    if (AvantEffacer()) AvantEffacer()(f.r);  // redit : au premier essai, son point sur la carte n'avait peut-etre pas le droit de partir
    Jalon(f.qui, voiture ? "effacer voiture" : "retirer pieton", t);
    Jeu(voiture ? "DELETE_VEHICLE" : "DELETE_PED", shvi_p2u(&r));
    f.ordre = true;
    f.ordreA = t;
    return !Existe(f.r) && Fini(f, t);
}

// ------------------------------------------------------------------ ce que les morceaux appellent
// Il doit partir : cache et efface tout de suite si ce passage en a le droit, sinon aux suivants. L'appelant oublie sa poignee.
inline void Retirer(Morceau qui, const Ref& r, std::uint64_t modele, Sorte sorte, std::uint32_t t, bool tardif = false) {
    if (!Quelquun(r)) return;
    // Rendu, il resterait dans la rue, visible, a cote de l'ami qui a ce visage. Au volant, il part avec sa voiture.
    if (sorte == Sorte::kPietonRendu && Porte(modele) && !Quelquun(Jeu<Ref>("GET_VEHICLE_PED_IS_USING", r.lo, r.hi, false))) sorte = Sorte::kPieton;
    Fiche& f = Fait(r, modele, 0, qui, kPersonne);
    if (!f.retirer) f.retireA = t;
    f.retirer = true;
    f.tenue = false;
    f.tardif = f.tardif || tardif;
    f.sorte = sorte;
    if (Essayer(f, t)) L().fiches.erase(L().fiches.begin() + (&f - L().fiches.data()));
}
// Une copie simplifiee, assise dans une voiture partagee : « vehicules » s'en charge (GarderAssise). Cachee, et connue, jusque-la.
inline void Tenir(const Ref& r, std::uint64_t modele, std::uint32_t t) {
    Fiche& f = Fait(r, modele, 0, Morceau::kPantins, kPersonne);
    if (!f.retirer) f.retireA = t;
    f.retirer = f.tenue = true;
    f.essaiA = t;
    Cacher(f);
}
// Le corps d'avant de cet ami est encore la : le suivant attend. Pas plus d'une seconde et demie, il est cache ; ni s'il est au jeu, ou tenu.
inline bool Attend(std::uint8_t place, std::uint32_t t) {
    return std::any_of(L().fiches.begin(), L().fiches.end(), [&](const Fiche& f) {
        return f.retirer && f.place == place && !f.rendu && !f.tenue && !f.absentA && t - f.retireA < 1500u;
    });
}
// Trop de choses refusent de partir : ne plus rien faire naitre. La reserve du jeu est commune, et pleine elle l'arrete.
inline bool Plein() {
    return static_cast<std::size_t>(std::count_if(L().fiches.begin(), L().fiches.end(), [](const Fiche& f) { return f.retirer && !f.rendu && !f.tenue; })) >= kPlein;
}
inline unsigned Caches() { return static_cast<unsigned>(std::count_if(L().fiches.begin(), L().fiches.end(), [](const Fiche& f) { return f.retirer && f.cache; })); }
// Le modele demande pour une naissance. Le rendre demande le meme droit : sans lui, le jeu l'ignore, et le garde en memoire. Il attend donc ici.
inline void RendreModele(std::uint64_t modele) {
    if (!modele || !La("SET_MODEL_AS_NO_LONGER_NEEDED")) return;
    if (Peut()) Jeu("SET_MODEL_AS_NO_LONGER_NEEDED", modele);
    else L().modeles.push_back(modele);
}
// Vrai tant qu'il reste quelque chose a retirer, ou un modele a rendre.
inline bool Reste() { return !L().modeles.empty() || std::any_of(L().fiches.begin(), L().fiches.end(), [](const Fiche& f) { return f.retirer; }); }
// Les essais suivants : a chaque image pendant trois secondes, puis quatre fois par seconde. Rendu au jeu, ou tenu : on regarde seulement s'il est parti.
inline std::uint32_t Pas(const Fiche& f, std::uint32_t t) {
    if (f.rendu) return t - f.renduA < 3000u ? 100u : 1000u;
    return f.tenue ? 500u : t - f.retireA < 3000u ? 1u : 250u;
}
// Le script de l'histoire a change : le jeu a lache ce que nous tenions. Les corps presents sont repris, un par passage ; sinon il les rangerait quand
// il veut, et nous ne pourrions plus les effacer. Un personnage simplifie attend d'etre entier.
inline void Rattacher(std::uint32_t t) {
    Livre& l = L();
    if (!La("HNH_SCRIPT_NUMERO") || !Peut()) return;
    const std::uint32_t n = Script();
    if (n && l.numero && n != l.numero) {
        Noter("hnh_corps1161 script=%u avant=%u corps=%u", n, l.numero, static_cast<unsigned>(l.fiches.size()));
        for (Fiche& f : l.fiches) f.lachee = true;
    }
    if (n) l.numero = n;
    if (t - l.lacheeA < 50u) return;
    for (Fiche& f : l.fiches) {
        if (!f.lachee || f.retirer) continue;
        l.lacheeA = t;
        if (!Existe(f.r) || ANous(f.r) != 0) { f.lachee = false; continue; }
        if (!Voiture(f.sorte) && (!Proche(f.r) || !tables::Entier(f.r, false))) continue;  // un corps lointain attend d'etre pres
        f.lachee = !Reprendre(f, t);
        if (!f.lachee) f.script = n;
        return;
    }
}
// Quatre fois par seconde. Descendu, parti, rendu avec sa voiture, ou la depuis dix minutes : c'est de nouveau un passant comme un autre.
inline void FaireDescendre(std::uint32_t t) {
    std::erase_if(L().passagers, [t](Livre::Assise& x) {
        if (t - x.vuA < 250u) return false;
        x.vuA = t;
        const Ref dans = t - x.a <= kOublierMs && Existe(x.r) ? Jeu<Ref>("GET_VEHICLE_PED_IS_USING", x.r.lo, x.r.hi, false) : Ref{};
        if (!Quelquun(dans)) return true;
        if ((x.ordreA && t - x.ordreA < 3000u) || !Proche(x.r) || !tables::Entier(x.r, Proche(x.r, kMuetM))) return false;
        x.ordreA = t ? t : 1;
        Jalon(Morceau::kMonde, "faire descendre", t);
        Jeu("TASK_LEAVE_ANY_VEHICLE", x.r.lo, x.r.hi, 0, 0);
        return false;
    });
}
inline bool Tour(std::uint32_t t) {
    Livre& l = L();
    if (t != l.passeA) {  // « pantins » et « vehicules » l'appellent tous deux, dans la meme image
        if (!l.nees.empty() && Peut()) Vieillir(std::min(t - l.passeA, 100u));
        ++l.passes, l.passeA = t;
        for (const Fiche& f : l.fiches) if (f.retirer && f.sorte == Sorte::kVoiture && f.cache) Traverser(f);
    }
    if (!l.passagers.empty()) FaireDescendre(t);
    if (l.fiches.empty() && l.modeles.empty()) return false;
    Rattacher(t);
    if (!l.modeles.empty() && Peut()) {
        for (const std::uint64_t m : l.modeles) Jeu("SET_MODEL_AS_NO_LONGER_NEEDED", m);
        l.modeles.clear();
    }
    for (std::size_t k = l.fiches.size(); k-- > 0;) {
        Fiche& f = l.fiches[k];
        const std::uint32_t age = t - f.retireA;
        if (!f.retirer || t - f.essaiA < Pas(f, t)) continue;
        if (Essayer(f, t) || (f.rendu && t - f.renduA >= kOublierMs)) { l.fiches.erase(l.fiches.begin() + static_cast<std::ptrdiff_t>(k)); continue; }
        if (age < 5000u || f.dit || f.tenue) continue;
        f.dit = true;
        Noter("hnh_corps1161 resiste=1 sorte=%u script=%u ici=%u anous=%d rendu=%d", static_cast<unsigned>(f.sorte), f.script, Script(), ANous(f.r), f.rendu ? 1 : 0);
    }
    return Reste();
}

}  // namespace hnh_online::registre
