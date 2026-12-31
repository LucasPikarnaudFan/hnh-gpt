// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : quatre lectures dans la memoire du jeu, jamais une ecriture. Elles evitent quatre facons connues de le fermer :
//   - la table des references de 16 octets : une case par entite que le menu liste ; pleine, le jeu s'arrete (lu : 0xd3bb32, puis int3 a 0xd3bbef) ;
//   - la table des voitures « pas finies » : cent cases et aucun controle ; au-dela, le jeu ecrit sur son propre verrou et se fige (lu : 0x20a34a0,
//     la table est a +0x3290, le verrou a +0x3458) ;
//   - les morceaux d'un personnage : au loin, le jeu le simplifie et lui en retire. SET_ENTITY_HEALTH, SET_ENTITY_AS_MISSION_ENTITY,
//     SET_PED_CAN_RAGDOLL, SET_PED_INTO_VEHICLE, CLEAR_PED_TASKS_IMMEDIATELY et tous les ordres TASK_ lisent alors le morceau 0x12 (ou 3) sans
//     regarder s'il est la (lu : 0x4befb14, 0x1c97b64, 0x4e59124, 0x1a5f97d). DELETE_PED regarde, et ne fait rien : il faut le rendre au jeu ;
//   - la « place d'avant » : SET_ENTITY_COORDS_NO_OFFSET l'ecrit chez l'entite qu'il pose, puis chez chacun de ses occupants, siege apres siege, sans
//     regarder s'ils l'ont (lu : 0x1e18e8e, puis 0x1e190ce et 0x1e1903a). Voir SePose, tout en bas.
// Chaque lecture verifie d'abord les octets du programme (jeu 1.0.2.1, 1794606036) : une autre version repond « inconnu », et l'appelant reste prudent.
// Et aucune n'est crue sur parole, car un « non » faux figerait la copie d'un ami sous mes yeux (Image, une fois par image) :
//   - mon personnage est toujours entier. S'il ne l'est pas, la lecture des morceaux est muette, jusqu'a trois secondes de suite de « oui » ;
//   - a moins de trente metres de moi, le jeu ne simplifie personne : « non » n'y compte pas ;
//   - une table « pleine » plus d'une minute de suite est fausse : le jeu, lui, tourne toujours.
// Muet ou faux veut dire « inconnu » : tout se passe comme en 1.15.9, a la distance. Le journal le dit, une ligne a chaque changement.
// Ce fichier ne depend de rien : les autres morceaux peuvent s'en servir.
#pragma once
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <initializer_list>
#include <shvi/shvi.hpp>
#include "hnh_online_image.hpp"

namespace hnh_online::tables {

// Les essais n'ont pas la memoire du jeu : ils disent ici ce qu'elle contiendrait. -1 : lire pour de vrai.
struct Imitees {
    int referencesLibres = -1, voituresEnCours = -1;
    bool (*simplifie)(const shvi_entity_ref&) = nullptr;
    bool (*ment)(const shvi_entity_ref&, bool vrai) = nullptr;  // ce que la lecture repond a la place du vrai : simplifie, ou non
    bool (*sansPlace)(const shvi_entity_ref&) = nullptr;  // qui n'a pas de « place d'avant » ; sans reponse, le pire : tout personnage simplifie
};
inline Imitees& Essai() { static Imitees e; return e; }

// Ce qu'on sait de chaque lecture, pour la partie en cours.
struct Garde {
    struct Table { std::uint32_t pleineA = 0; bool pleine = false, fausse = false; };  // pleine depuis quand, et depuis trop longtemps
    shvi_entity_ref moi{};                       // mon personnage
    std::uint32_t t = 0, debut = 0, sondeA = 0;  // l'heure de cette image, de la premiere, du dernier etalonnage
    std::uint32_t ouiA = 0;                      // depuis quand mon personnage est de nouveau lu entier
    float ou[3] = {};
    bool commence = false, ouSu = false, muette = false, dit = false;
    Table references, voitures;
    int demande = 0;                             // combien d'entites on a voulu lister la derniere fois
    unsigned entiers = 0, simplifies = 0, ignores = 0;  // les reponses : oui, non, et « non » tout pres
    float presNon = 1e9f;                        // le « non » cru le plus proche
    bool posesMuettes = false;                   // la meme precaution pour la « place d'avant »
    std::uint32_t posesOuiA = 0;
    unsigned poses = 0, posesNon = 0;            // demandes de pose, et celles refusees
};
inline Garde& G() { static Garde g; return g; }
template <class... X> inline void Dire(const char* forme, X... x) {
    char b[200];
    std::snprintf(b, sizeof(b), forme, x...);
    if (shvi::api() && shvi::api()->log) shvi::api()->log(b);
}

#if defined(_MSC_VER)
inline bool Lire(std::uint64_t ou, void* dans, std::size_t n) {
    if (!ou) return false;
    __try { std::memcpy(dans, reinterpret_cast<const void*>(static_cast<std::uintptr_t>(ou)), n); return true; } __except (1) { return false; }
}
inline std::uint64_t Base() { return image::Base(); }  // le jeu, pas le moteur qui le charge
#else
inline bool Lire(std::uint64_t, void*, std::size_t) { return false; }
inline std::uint64_t Base() { return 0; }
#endif
template <class T> inline bool Lire(std::uint64_t ou, T& dans) { return Lire(ou, &dans, sizeof(T)); }

// L'adresse que designe une instruction du jeu (trois octets, puis un ecart de 32 bits). 0 : ce n'est pas l'instruction attendue.
inline std::uint64_t Designe(std::uint32_t code, std::uint32_t octets, std::uint32_t attendu) {
    std::uint8_t o[7] = {};
    const std::uint64_t base = Base();
    if (!base || !Lire(base + code, o, sizeof(o)) || o[0] != (octets >> 16 & 0xFF) || o[1] != (octets >> 8 & 0xFF) || o[2] != (octets & 0xFF)) return 0;
    std::int32_t ecart = 0;
    std::memcpy(&ecart, o + 3, 4);
    const std::int64_t rva = static_cast<std::int64_t>(code) + 7 + ecart;
    return rva == static_cast<std::int64_t>(attendu) ? base + attendu : 0;
}

// La table des references : combien de places, combien de prises. Faux : inconnu.
inline bool References(std::uint32_t& places, std::uint32_t& prises) {
    static const std::uint64_t ou = Designe(0xd3bb32, 0x488B0D, 0x98f84a0);
    std::uint64_t table = 0;
    std::uint32_t n[2] = {};
    if (!ou || !Lire(ou, table) || !Lire(table + 0x0C, n) || !n[0] || n[0] > (1u << 22) || n[1] > n[0]) return false;
    places = n[0];
    prises = n[1];
    return true;
}
// Ce qui doit rester libre apres nous. Un quart d'une grande table serait trop : aux trois quarts pleine toute la soiree, la foule ne viendrait jamais.
inline constexpr std::int64_t kReferencesDeReste = 512;
inline bool AssezDeReferences(int combien) {
    if (Essai().referencesLibres >= 0) return Essai().referencesLibres - combien >= 1024;
    std::uint32_t places = 0, prises = 0;
    if (!References(places, prises)) return true;
    return static_cast<std::int64_t>(places) - prises - combien >= std::min<std::int64_t>(places / 4, kReferencesDeReste);
}
// Peut-on lister `combien` entites de plus ? Chaque nouvelle prend une case, rendue quand l'entite disparait. On en laisse toujours 512 libres, ou un quart d'une petite table.
// Inconnu : oui, comme le menu l'a toujours fait.
inline bool PeutLister(int combien) {
    G().demande = std::max(G().demande, combien);
    return G().references.fausse || AssezDeReferences(combien);
}
// Combien de voitures le jeu n'a pas fini de preparer (cent au plus). -1 : inconnu.
inline std::uint64_t TableVoitures() {
    static const std::uint64_t ou = Designe(0xf3de62, 0x488B0D, 0x99aad30);
    std::uint64_t table = 0;
    return ou && Lire(ou, table) && table ? table + 0x3290 : 0;
}
inline int VoituresEnCours() {
    if (Essai().voituresEnCours >= 0) return Essai().voituresEnCours;
    const std::uint64_t table = TableVoitures();
    std::uint32_t n = 0;
    return table && Lire(table + 4, n) && n <= 112 ? static_cast<int>(n) : -1;
}
inline constexpr int kVoituresAuPlus = 60;  // au-dela, plus personne ne fait naitre de voiture
inline bool TropDeVoitures() { return !G().voitures.fausse && VoituresEnCours() >= kVoituresAuPlus; }

// Le numero interne d'une entite. 0 : inconnu.
inline std::uint32_t Interne(const shvi_entity_ref& r) {
    const auto objet = static_cast<std::uint64_t>(reinterpret_cast<std::uintptr_t>(shvi::entity_ptr(r)));
    std::uint32_t n = 0;
    return objet && Lire(objet + 0x9c, n) ? n : 0;
}
// Cette voiture est encore dans la table : l'effacer maintenant y laisserait sa case pour toujours.
inline bool EncoreEnCours(const shvi_entity_ref& voiture) {
    const std::uint64_t table = TableVoitures();
    std::uint32_t n = 0, cases[112] = {};
    if (!table || !Lire(table + 4, n) || !n || n > 112) return false;
    const std::uint32_t moi = Interne(voiture);
    if (!moi || !Lire(table + 8, cases, n * sizeof(std::uint32_t))) return false;
    for (std::uint32_t k = 0; k < n; ++k) if (cases[k] == moi) return true;
    return false;
}

enum class Avis : std::uint8_t { kInconnu, kNon, kOui };
// Ce personnage a-t-il tous ces morceaux ? Le meme calcul que le jeu (0x4e59150). La reponse brute, pour ce fichier seulement.
inline Avis MorceauxLus(const shvi_entity_ref& ped, std::initializer_list<std::uint32_t> voulus) {
    if (Essai().simplifie) {
        const bool vrai = Essai().simplifie(ped);
        return (Essai().ment ? Essai().ment(ped, vrai) : vrai) ? Avis::kNon : Avis::kOui;
    }
    static const std::uint64_t pas = Designe(0x4e59164, 0x0FAF0D, 0xabbeecc), carte = Designe(0x4e5916b, 0x488B05, 0xabbeed8);
    std::uint32_t largeur = 0;
    std::uint64_t table = 0;
    if (!pas || !carte || !Lire(pas, largeur) || !Lire(carte, table) || !table || !largeur || largeur > 4096) return Avis::kInconnu;
    const std::uint32_t moi = Interne(ped);
    if (!moi || (moi & 0x3E0000u) != 0x60000u) return Avis::kInconnu;
    for (const std::uint32_t v : voulus) {
        std::uint16_t place = 0xFFFF;
        if (v >= largeur || !Lire(table + 2ull * (static_cast<std::uint64_t>(moi & 0x1FFFFu) * largeur + v), place)) return Avis::kInconnu;
        if (place == 0xFFFF) return Avis::kNon;
    }
    return Avis::kOui;
}
// Cette entite a-t-elle une « place d'avant » ? Le meme calcul que le jeu (0x4e29d60), pour une personne comme pour une voiture : ce morceau est range
// par sorte d'entite, et sa colonne est lue, pas supposee.
inline Avis PlaceLue(const shvi_entity_ref& e) {
    if (Essai().sansPlace) return Essai().sansPlace(e) ? Avis::kNon : Avis::kOui;
    if (Essai().simplifie) return Essai().simplifie(e) ? Avis::kNon : Avis::kOui;
    static const std::uint64_t sortes = Designe(0x4e29d65, 0x488D15, 0xabbf3b0);
    const std::uint32_t moi = sortes ? Interne(e) : 0;
    if (!moi) return Avis::kInconnu;
    const std::uint64_t sorte = sortes + 0x238ull * (moi >> 17 & 0x1Fu);
    std::uint32_t largeur = 0;
    std::uint64_t carte = 0;
    std::uint8_t colonne = 0xFF;
    std::uint16_t place = 0xFFFF;
    if (!Lire(sorte + 0x14, largeur) || !Lire(sorte + 0x68, colonne) || largeur > 4096) return Avis::kInconnu;
    if (!largeur || colonne == 0xFF) return Avis::kNon;
    if (!Lire(sorte + 0x20, carte) || !carte || !Lire(carte + 2ull * (static_cast<std::uint64_t>(moi & 0x1FFFFu) * largeur + colonne), place)) return Avis::kInconnu;
    return place == 0xFFFF ? Avis::kNon : Avis::kOui;
}
struct Quatre { float x, y, z, w; };
inline bool Place(const shvi_entity_ref& r, float (&p)[3]) {
    const auto v = shvi::invoke<Quatre>(shvi::sdk::EngineHash("GET_ENTITY_COORDS"), r.lo, r.hi, false);
    p[0] = v.x; p[1] = v.y; p[2] = v.z;
    return std::isfinite(v.x) && std::isfinite(v.y) && std::isfinite(v.z);
}
// Une fois par image, au debut : mon personnage et l'heure du jeu. Une fois par seconde, ce qu'on sait deja sert a verifier chaque lecture.
inline constexpr float kToutPresM = 30.0f;
inline constexpr std::uint32_t kEntier[] = {0x12, 0x03, 0x40};
inline void Veiller(Garde::Table& table, bool pleine, const char* nom, std::uint32_t t) {
    if (!pleine) {
        if (table.fausse) Dire("hnh_tables %s : plus pleine, crue de nouveau", nom);
        table = {};
        return;
    }
    if (!table.pleine) { table.pleine = true; table.pleineA = t; }
    if (table.fausse || t - table.pleineA < 60000u) return;
    table.fausse = true;
    Dire("hnh_tables %s : pleine depuis une minute, tenue pour fausse", nom);
}
inline void Image(const shvi_entity_ref& moi, std::uint32_t t) {
    Garde& g = G();
    if (g.commence && t == g.t) return;
    if (g.commence && t - g.t > 10000u) g = {};  // une autre partie
    g.moi = moi;
    g.t = t;
    g.ouSu = false;
    if (!g.commence) { g.commence = true; g.debut = t; g.sondeA = t - 1000u; }
    if (t - g.sondeA < 1000u) return;
    g.sondeA = t;
    const bool existe = Essai().simplifie || Base();  // sinon tout est deja « inconnu »
    if (existe && MorceauxLus(moi, {kEntier[0], kEntier[1], kEntier[2]}) != Avis::kOui) {
        g.ouiA = 0;
        if (!g.muette) Dire("hnh_tables morceaux : mon personnage n'est pas lu entier, lecture muette");
        g.muette = true;
    } else if (g.muette) {
        if (!g.ouiA) g.ouiA = t ? t : 1;
        if (t - g.ouiA >= 3000u) { g.muette = false; Dire("hnh_tables morceaux : mon personnage est lu entier, lecture crue"); }
    }
    if (existe && PlaceLue(moi) == Avis::kNon) {  // la mienne est toujours la : un « non » sur moi rend toute cette lecture muette
        g.posesOuiA = 0;
        if (!g.posesMuettes) Dire("hnh_tables poses : ma place d'avant n'est pas lue, lecture muette");
        g.posesMuettes = true;
    } else if (g.posesMuettes) {
        if (!g.posesOuiA) g.posesOuiA = t ? t : 1;
        if (t - g.posesOuiA >= 3000u) { g.posesMuettes = false; Dire("hnh_tables poses : ma place d'avant est lue, lecture crue"); }
    }
    // Fausse seulement si le jeu n'y survivrait pas : aux trois quarts pleine, elle peut dire vrai pendant des heures.
    std::uint32_t la = 0, pris = 0;
    Veiller(g.references, Essai().referencesLibres >= 0 ? !Essai().referencesLibres : References(la, pris) && pris >= la, "references", t);
    Veiller(g.voitures, VoituresEnCours() >= 100, "voitures", t);
    if (g.dit || t - g.debut < 60000u) return;
    g.dit = true;  // une fois par partie : sans cette ligne, on ne saurait jamais si ces lectures marchent
    std::uint32_t places = 0, prises = 0;
    const bool su = References(places, prises);
    Dire("hnh_tables jeu=%d references=%d/%d voitures=%d moi=%s entiers=%u simplifies=%u des=%dm ignores=%u poses=%s", Base() != 0, su ? static_cast<int>(prises) : -1,
         su ? static_cast<int>(places) : -1, VoituresEnCours(), g.muette ? "non" : "oui", g.entiers, g.simplifies, g.presNon < 1e8f ? static_cast<int>(g.presNon) : -1,
         g.ignores, g.posesMuettes ? "muettes" : PlaceLue(moi) == Avis::kOui ? "lues" : "inconnues");
}
// Tout pres de moi, un « non » est une erreur de lecture. Sa distance n'est demandee au jeu que pour un « non ».
inline bool ToutPres(const shvi_entity_ref& ped) {
    Garde& g = G();
    if (!g.commence) return false;
    if (!g.ouSu) g.ouSu = Place(g.moi, g.ou);
    float p[3];
    if (!g.ouSu || !Place(ped, p)) return false;
    const float d = std::sqrt((p[0] - g.ou[0]) * (p[0] - g.ou[0]) + (p[1] - g.ou[1]) * (p[1] - g.ou[1]) + (p[2] - g.ou[2]) * (p[2] - g.ou[2]));
    if (d < kToutPresM) return true;
    g.presNon = std::min(g.presNon, d);
    return false;
}
// La meme question pour un morceau precis, si la lecture est crue. Ici un « non » compte a toute distance : ce morceau peut manquer a quelqu'un
// d'entier, et la fonction du jeu qui s'en sert le lit sans regarder. Elle n'est alors pas appelee, et ce n'est jamais grave.
inline Avis Morceaux(const shvi_entity_ref& ped, std::initializer_list<std::uint32_t> voulus) { return G().muette ? Avis::kInconnu : MorceauxLus(ped, voulus); }
// Peut-on lui donner un ordre, le blesser, changer son corps ? `pres` : assez pres pour que le jeu ne l'ait pas simplifie, si la lecture ne dit rien.
// Assis, il a ces trois morceaux : les scripts du jeu font descendre les gens par TASK_LEAVE_ANY_VEHICLE, qui les lit tous les trois sans regarder.
inline bool Entier(const shvi_entity_ref& ped, bool pres) {
    Garde& g = G();
    const Avis a = Morceaux(ped, {kEntier[0], kEntier[1], kEntier[2]});
    if (a == Avis::kOui) return ++g.entiers, true;
    if (a == Avis::kInconnu) return pres;
    if (ToutPres(ped)) return ++g.ignores, pres;
    if (!g.simplifies++) Dire("hnh_tables premier personnage simplifie, a %d m", g.presNon < 1e8f ? static_cast<int>(g.presNon) : -1);
    return false;
}

// Peut-on poser cette entite ailleurs par SET_ENTITY_COORDS_NO_OFFSET (cinq metres au plus par ordre) ? A demander juste avant chaque pose, dans la meme
// image. Un « non » compte a toute distance : la fonction du jeu n'a aucun controle. Sans reponse, une voiture vide ou une personne se pose comme en
// 1.16.1, et une voiture occupee seulement si `pres` : assez pres de moi pour que personne n'y soit simplifie.
// `vide` : non des que quelqu'un y est assis (HNH_COPIE_POSEE=0).
inline bool SePose(const shvi_entity_ref& e, bool voiture, bool pres, bool vide = false) {
    Garde& g = G();
    const auto avis = [&g](const shvi_entity_ref& r) { return g.posesMuettes ? Avis::kInconnu : PlaceLue(r); };
    ++g.poses;
    if (avis(e) == Avis::kNon) return ++g.posesNon, false;
    if (!voiture) return true;
    // Les memes places que le jeu : celles du modele (0x4db6280). L'autre compte en donne trop a une deux places, et peut en oublier a un bus.
    const auto modele = shvi::invoke<std::uint64_t>(shvi::sdk::EngineHash("GET_ENTITY_MODEL"), e.lo, e.hi);
    const int lues = modele ? shvi::invoke<int>(shvi::sdk::EngineHash("GET_VEHICLE_MODEL_NUMBER_OF_SEATS"), modele) : 0;
    const int places = lues >= 1 && lues <= 16 ? lues : 16;
    for (int siege = -1; siege < places - 1; ++siege) {
        const auto lui = shvi::invoke<shvi_entity_ref>(shvi::sdk::EngineHash("GET_PED_IN_VEHICLE_SEAT"), e.lo, e.hi, siege);
        if (!lui.lo && !lui.hi) continue;
        if (vide) return ++g.posesNon, false;
        if (const Avis a = avis(lui); a == Avis::kNon || (a == Avis::kInconnu && !pres)) return ++g.posesNon, false;
    }
    return true;
}

}  // namespace hnh_online::tables
