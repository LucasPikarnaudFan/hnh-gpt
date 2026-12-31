// SPDX-License-Identifier: GPL-3.0-or-later
// HNH 1.16.1 : dans une partie a plusieurs, la roue des armes et les autres ralentis du jeu n'agissent plus sur le monde. Essaye sans le jeu
// (tests\hnh_tests.cpp), JAMAIS VU EN JEU.
//
// Dans le jeu (programme 1794606036), l'echelle du temps est la plus petite de sept cases voisines (0x6DD88F0). Le minuteur (0x22264D0) la recalcule a chaque
// image pour toutes les horloges, et treize autres fonctions lisent le resultat (0x6DF5B80) : c'est donc la case elle-meme qui doit rester a 1. Ses portes :
//   la vue      0xF51CB0   l'echelle que porte la vue de la camera (+5C)
//   les scripts 0x3E91720  SET_TIME_SCALE, et aussi le reglage « Game speed » du menu
//   la roue     0x2259160  a l'etat 4 (elle s'ouvre) : 0,1 d'un coup ; 0x22595A0 : la meme chose en 250 ms, pour les autres menus rapides
//   le pouvoir  0xC4A7F0   celui du joueur
//   le coup     0x2108DC0  un geste de combat au ralenti
//   le cinema   0xF88FC0   rend l'echelle que veut la camera de cinema
//   le film     0x4C3F050  un moment de film
// Avec la permission du menu (une partie en ligne, au moins un ami, hnh_pause.h au niveau 2), aucune n'ouvre de ralenti ; la roue s'ouvre et se choisit
// comme d'habitude. Un ralenti commence avant finit comme le jeu l'a prevu. Rien n'est ecrit dans le jeu : on change l'argument, on ne fait pas l'appel, ou
// c'est une fonction du jeu (0x1F68ED0) qui remet la case a 1. Le jeu a deja, pour son propre mode en ligne, une roue sans ralenti : c'est la meme.
#pragma once
#include "core/native_context.h"

#include <atomic>
#include <cstddef>
#include <cstdint>
#include <cstring>

namespace shvi::gta6::ralenti {

// Chaque fonction est reconnue en entier : sa taille et l'empreinte de tous ses octets (FNV-1a, 64 bits). Aucune ne contient d'adresse corrigee au chargement.
struct Fonction { std::uint32_t rva, taille; std::uint64_t empreinte; };
inline constexpr Fonction kScripts{0x3E91720, 74, 0x3CE64456DE95876Cull}, kRoue{0x2259160, 987, 0xCB333CEF169541BCull}, kDouceur{0x22595A0, 59, 0x90DAEF3FE9560AE2ull},
                          kRamener{0x1F68ED0, 338, 0x073EC72CC91466BFull}, kPouvoir{0xC4A7F0, 620, 0xD8387F6751DA44D1ull}, kCoup{0x2108DC0, 444, 0xBD2DD04DA4919A3Full},
                          kCinema{0xF88FC0, 386, 0xBFDB06EB9EB4B26Cull}, kFilm{0x4C3F050, 260, 0x277DF9D3D6CDBDD2ull}, kVue{0xF51CB0, 1408, 0xB53DC0EF99A2C597ull};
inline constexpr std::uint32_t kCases = 0x6DD88F0, kResultat = 0x6DF5B80;

constexpr std::uint64_t Empreinte(const std::uint8_t* p, std::size_t n) {
    std::uint64_t h = 0xCBF29CE484222325ull;
    for (std::size_t i = 0; i < n; ++i) h = (h ^ p[i]) * 0x100000001B3ull;
    return h;
}
// A lire avant tout detour. `bad` : la premiere qui differe.
inline bool Reconnu(std::uintptr_t base, std::size_t size, std::uint32_t* bad) {
    if (!base || size < kResultat + sizeof(float)) return false;
    for (const Fonction& f : {kScripts, kRoue, kDouceur, kRamener, kPouvoir, kCoup, kCinema, kFilm, kVue})
        if (Empreinte(reinterpret_cast<const std::uint8_t*>(base + f.rva), f.taille) != f.empreinte) {
            if (bad) *bad = f.rva;
            return false;
        }
    return true;
}

enum class Case : std::uint8_t { kVue, kScripts, kRoue, kPouvoir, kCoup, kCinema, kFilm };
inline constexpr const char* kNoms[] = {"la vue", "un script", "la roue", "le pouvoir", "un coup", "le cinema", "un film"};

// Ce que recoit 0x1F68ED0 : il place la case de la roue entre `de` et 1 (vers = 1) ou 0,1 (toute autre valeur), selon le temps ecoule.
struct Transition { std::int32_t vers; float de, ecoule, duree; std::uint8_t permise, reste[3]; };
static_assert(sizeof(Transition) == 0x14 && offsetof(Transition, permise) == 0x10);

// Les fonctions d'origine, et ce qu'on leur change. `sans` : la permission, lue a chaque appel.
class Temps {
public:
    static constexpr std::uint32_t kOuverte = 4;                         // l'etat ou la roue pose 0,1
    static constexpr std::size_t kVueTaille = 0xB0, kVueEchelle = 0x5C;  // la vue est une variable de 0xB0 octets chez son seul appelant (0xC6C630)

    void (*scripts)(rage::ViNativeContext*) = nullptr;
    void (*roue)(void*, std::uint32_t) = nullptr;
    void (*douceur)(void*, std::int32_t) = nullptr;
    void (*ramener)(Transition*) = nullptr;  // appelee, jamais detournee
    void (*pouvoir)(void*) = nullptr;
    void (*coup)(void*, void*) = nullptr;
    float (*cinema)(void*) = nullptr;
    void (*film)(void*, void*, std::int32_t) = nullptr;
    void (*vue)(const void*) = nullptr;
    const volatile float *cases = nullptr, *resultat = nullptr;  // seulement lues

    bool Lente(Case c) const { return cases && cases[static_cast<int>(c)] < 1; }
    bool MondeLent() const { return resultat && *resultat < 1; }
    std::uint32_t Evites() { return evites_.exchange(0, std::memory_order_relaxed); }  // un bit par case : les ralentis refuses depuis la derniere lecture

    void Scripts(bool sans, rage::ViNativeContext* a) {
        float v = 1;
        if (sans && a->args && static_cast<std::int32_t>(a->argCount) >= 0) std::memcpy(&v, a->args, sizeof(v));
        if (v >= 1) return scripts(a);
        Evite(Case::kScripts), AUn();
    }
    // Un ralenti demande par un script avant que la garde ne commence (la derniere mission, « Game speed ») : personne ne l'enleverait.
    void Reprendre(bool sans) { if (sans && scripts && Lente(Case::kScripts)) AUn(); }
    void Roue(bool sans, void* laRoue, std::uint32_t etat) {
        roue(laRoue, etat);
        if (!sans || etat != kOuverte || !Lente(Case::kRoue)) return;
        Transition t{1, 1.0f, 250.0f, 250.0f, 0, {}};  // de 1 a 1 : la case vaut 1, et seule cette structure-ci est changee
        Evite(Case::kRoue), ramener(&t);
    }
    void Douceur(bool sans, void* t, std::int32_t vers) {
        const bool lent = vers != 0 && vers != 1;
        if (sans && lent) Evite(Case::kRoue);
        douceur(t, sans && lent ? 1 : vers);
    }
    void Pouvoir(bool sans, void* p) { if (!sans || Lente(Case::kPouvoir)) pouvoir(p); }
    // +A9C : 0x20 le geste a pose son ralenti, 0x40 et son bruit ; il doit alors les enlever lui-meme.
    void Coup(bool sans, void* geste, void* corps) { if (!sans || (static_cast<const std::uint8_t*>(geste)[0xA9C] & 0x60)) coup(geste, corps); }
    float Cinema(bool sans, void* c) {
        const float v = cinema(c);
        return sans && !(v >= 1) ? Evite(Case::kCinema), 1.0f : v;
    }
    void Film(bool sans, void* moment, void* scene, std::int32_t quand) { if (!sans || Lente(Case::kFilm)) film(moment, scene, quand); }
    void Vue(bool sans, const void* v) {
        float e = 1;
        if (sans) std::memcpy(&e, static_cast<const std::uint8_t*>(v) + kVueEchelle, sizeof(e));
        if (e >= 1) return vue(v);
        alignas(16) std::uint8_t copie[kVueTaille];
        std::memcpy(copie, v, sizeof(copie));
        e = 1;
        std::memcpy(copie + kVueEchelle, &e, sizeof(e));
        Evite(Case::kVue), vue(copie);
    }

private:
    void Evite(Case c) { evites_.fetch_or(1u << static_cast<int>(c), std::memory_order_relaxed); }
    void AUn() {  // SET_TIME_SCALE(1), avec un argument a nous
        std::uint64_t un = 0x3F800000;
        rage::ViNativeContext a{&un, &un, 1, 0};
        scripts(&a);
    }
    std::atomic<std::uint32_t> evites_{0};
};

}  // namespace shvi::gta6::ralenti
