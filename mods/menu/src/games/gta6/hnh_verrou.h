// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : ce qu'une fonction du jeu laisse pris ou change quand une faute l'arrete en plein milieu, et comment le remettre.
//
// Lu dans le programme (build 1794606036). 6 697 des 6 829 fonctions de script prennent le MEME verrou (0xAAD44E0) en entrant (0x4B40)
// et le rendent en sortant (0x4D9DAB0) ; rien d'autre dans le programme ne le prend. Il note le fil qui le tient : ce fil-la le reprend
// sans attendre, les autres attendent sans limite de temps (0x569F0 : WaitForSingleObject, INFINITE). Une fonction quittee par une
// faute ne le rend pas. Or les scripts du jeu tournent sur plusieurs fils de travail, et le menu sur l'un d'eux : le premier script qu'un
// autre fil execute attend alors pour toujours, et l'image se fige.
//
// Avant chaque appel, on note donc combien de fois ce fil tient le verrou, son fil de script en cours, son tas de scripts en cours et les
// piles de ces fils de script. Apres une faute rattrapee, on remet tout cela, puis on rend ce qui a ete pris en trop, avec la fonction du
// jeu. Un autre verrou, pris plus profond par la fonction en faute, ne se voit pas d'ici : on ne pretend pas le rendre. (Celui des tas de
// scripts se compte par fil, 0x644B10 et 0x644920 : s'il a bouge, le journal le dit.)
#pragma once
#include <windows.h>

#include <intrin.h>
#include <xmmintrin.h>

#include <cstddef>
#include <cstdint>
#include <cstring>

namespace shvi::gta6::verrou {

// La section critique du jeu : +0 un mot de 64 bits (en haut le numero du fil qui la tient, -1 : personne ; en bas, lui et ceux qui
// attendent), +0x10 combien de fois ce fil l'a prise.
inline constexpr std::size_t kFois = 0x10;
// Le bloc TLS du jeu, un par fil : son numero (-1 tant qu'il n'a jamais pris de verrou), son tas de scripts en cours, son fil de script en cours.
inline constexpr std::size_t kNumeroDuFil = 0x1454, kTas = 0x1458, kTasPrises = 0x1460, kTasOu = 0x1470, kFilDeScript = 0x1478;
// Un fil de script (vi_script.h, thread::) : l'etat et les entrees en cours, le cadre, le fond, les appels en cours, les locaux, le sommet.
inline constexpr std::size_t kEtat = 0x10, kCadre = 0x48, kFond = 0x50, kAppels = 0x60, kLocaux = 0x70, kSommet = 0x90;

struct Pile {
    std::uintptr_t fil = 0;  // 0 : pas de fil
    std::uint64_t cadre = 0, fond = 0, locaux = 0, sommet = 0;
    std::uint32_t appels = 0;
    std::uint16_t etat = 0;
};
struct Etat {
    std::uintptr_t tls = 0;  // 0 : rien n'a pu etre note
    std::uint32_t prises = 0, tas = 0, calcul = 0;
    std::uint64_t tasOu = 0, tasPrises[2] = {};
    std::uintptr_t fil = 0;
    Pile piles[2];  // le fil de script en cours, et celui que le battement du menu emprunte
};

struct Acces {
    void* verrou = nullptr;
    void (*rendre)(void*) = nullptr;           // la fonction du jeu
    std::uintptr_t (*tls)() = nullptr;         // le bloc TLS du jeu pour ce fil
    std::uintptr_t (*emprunte)() = nullptr;    // le fil de script que le battement emprunte, ou 0
    explicit operator bool() const { return verrou && rendre && tls; }
};

struct Site {
    std::uint32_t rva;
    std::uint8_t n;
    std::uint8_t octets[18];
};
// Les instructions du jeu ou chaque decalage se lit. (Celles qui lisent gs:[58h] n'y sont pas : notre moteur les reecrit en chargeant le jeu.)
inline constexpr Site kSites[] = {
    {0x4B5B, 15, {0x48, 0x89, 0xCE, 0x48, 0x8B, 0x00, 0x8B, 0xB8, 0x54, 0x14, 0x00, 0x00, 0x83, 0xFF, 0xFF}},                    // le numero du fil
    {0x3DE1FE2, 13, {0xFF, 0x46, 0x60, 0x48, 0x8B, 0x46, 0x48, 0x48, 0x83, 0xC0, 0x38, 0x48, 0x3B}},                              // les appels, le cadre
    {0x3DE203E, 17, {0x4C, 0x8B, 0x30, 0x4D, 0x8B, 0xA6, 0x78, 0x14, 0x00, 0x00, 0x49, 0x89, 0xB6, 0x78, 0x14, 0x00, 0x00}},      // le fil en cours
    {0x3DE2054, 18, {0x4D, 0x89, 0xA6, 0x78, 0x14, 0x00, 0x00, 0x48, 0x89, 0x5E, 0x50, 0x48, 0x8B, 0x86, 0x90, 0x00, 0x00, 0x00}},  // le fond, le sommet
    {0x64495F, 6, {0x89, 0xB8, 0x58, 0x14, 0x00, 0x00}},                                                                          // le numero du tas
    {0x6449AE, 7, {0x4C, 0x89, 0xB0, 0x70, 0x14, 0x00, 0x00}},                                                                    // le tas
};
inline bool Reconnu(std::uintptr_t base, std::size_t taille, std::uint32_t* autre = nullptr) {
    if (autre) *autre = 0;
    for (const Site& s : kSites) {
        if (s.rva + std::size_t{s.n} > taille || std::memcmp(reinterpret_cast<const void*>(base + s.rva), s.octets, s.n) != 0) {
            if (autre) *autre = s.rva;
            return false;
        }
    }
    return true;
}

template <class T>
T Lu(std::uintptr_t ou) {
    T v;
    std::memcpy(&v, reinterpret_cast<const void*>(ou), sizeof(v));
    return v;
}
template <class T>
void Mis(std::uintptr_t ou, T v) {
    std::memcpy(reinterpret_cast<void*>(ou), &v, sizeof(v));
}

// Combien de fois CE fil tient le verrou ; 0 quand personne ne le tient, ou un autre.
inline std::uint32_t Prises(const Acces& a, std::uintptr_t tls) {
    const auto moi = Lu<std::uint32_t>(tls + kNumeroDuFil);
    const std::uint64_t mot = *static_cast<const volatile std::uint64_t*>(a.verrou);
    if (moi == 0xFFFFFFFFu || static_cast<std::uint32_t>(mot >> 32) != moi) return 0;
    return Lu<std::uint32_t>(reinterpret_cast<std::uintptr_t>(a.verrou) + kFois);
}

inline void NoterPile(std::uintptr_t fil, Pile* p) {
    p->fil = 0;
    if (!fil) return;
    p->etat = Lu<std::uint16_t>(fil + kEtat);
    p->cadre = Lu<std::uint64_t>(fil + kCadre);
    p->fond = Lu<std::uint64_t>(fil + kFond);
    p->appels = Lu<std::uint32_t>(fil + kAppels);
    p->locaux = Lu<std::uint64_t>(fil + kLocaux);
    p->sommet = Lu<std::uint64_t>(fil + kSommet);
    p->fil = fil;
}
inline bool RemettrePile(const Pile& p) {
    if (!p.fil) return false;
    Pile avant;
    NoterPile(p.fil, &avant);
    if (avant.etat == p.etat && avant.cadre == p.cadre && avant.fond == p.fond && avant.appels == p.appels && avant.locaux == p.locaux && avant.sommet == p.sommet) return false;
    Mis(p.fil + kEtat, p.etat);
    Mis(p.fil + kCadre, p.cadre);
    Mis(p.fil + kFond, p.fond);
    Mis(p.fil + kAppels, p.appels);
    Mis(p.fil + kLocaux, p.locaux);
    Mis(p.fil + kSommet, p.sommet);
    return true;
}

// Avant l'appel. Aucun objet C++ ici : __try ne le supporte pas.
inline void Noter(const Acces& a, Etat* e) {
    e->tls = 0;
    __try {
        const std::uintptr_t tls = a.tls();
        if (tls) {
            e->calcul = _mm_getcsr();
            e->prises = Prises(a, tls);
            e->tas = Lu<std::uint32_t>(tls + kTas);
            e->tasOu = Lu<std::uint64_t>(tls + kTasOu);
            std::memcpy(e->tasPrises, reinterpret_cast<const void*>(tls + kTasPrises), sizeof(e->tasPrises));
            e->fil = Lu<std::uintptr_t>(tls + kFilDeScript);
            const std::uintptr_t emprunte = a.emprunte ? a.emprunte() : 0;
            NoterPile(e->fil, &e->piles[0]);
            NoterPile(emprunte == e->fil ? 0 : emprunte, &e->piles[1]);
            e->tls = tls;  // en dernier : tout est note
        }
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        e->tls = 0;
    }
}

// Ce qui a ete remis : les prises rendues (16 bits du bas), puis ces drapeaux.
enum : std::uint32_t {
    kFilRemis = 1u << 16,
    kTasRemis = 1u << 17,
    kPileRemise = 1u << 18,
    kFilInconnu = 1u << 19,  // la faute est venue d'un script lance par la fonction, sur un fil qu'on ne connait pas : sa pile reste comme elle est
    kEncorePris = 1u << 20,  // le jeu n'a pas voulu rendre le verrou
    kTasBouge = 1u << 21,    // le verrou d'un tas de scripts n'est plus comme avant : laisse comme il est
};

// Apres une faute rattrapee, sur le meme fil. Le verrou en dernier : ceux qui attendent repartent aussitot.
inline std::uint32_t Remettre(const Acces& a, const Etat* e) {
    if (!e->tls) return 0;
    std::uint32_t fait = 0;
    _mm_setcsr(e->calcul);
    if (const auto drapeaux = __readeflags(); drapeaux & 0x400) __writeeflags(drapeaux & ~static_cast<decltype(drapeaux)>(0x400));  // le sens des copies
    __try {
        const auto fil = Lu<std::uintptr_t>(e->tls + kFilDeScript);
        if (fil != e->fil) {
            if (fil && fil != e->piles[1].fil) fait |= kFilInconnu;
            Mis(e->tls + kFilDeScript, e->fil);
            fait |= kFilRemis;
        }
        if (Lu<std::uint32_t>(e->tls + kTas) != e->tas || Lu<std::uint64_t>(e->tls + kTasOu) != e->tasOu) {
            Mis(e->tls + kTas, e->tas);
            Mis(e->tls + kTasOu, e->tasOu);
            fait |= kTasRemis;
        }
        if (std::memcmp(e->tasPrises, reinterpret_cast<const void*>(e->tls + kTasPrises), sizeof(e->tasPrises)) != 0) fait |= kTasBouge;
        for (const Pile& p : e->piles)
            if (RemettrePile(p)) fait |= kPileRemise;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
    }
    __try {
        std::uint32_t rendues = 0;
        while (rendues < 64 && Prises(a, e->tls) > e->prises) {
            a.rendre(a.verrou);
            ++rendues;
        }
        fait |= rendues;
        if (Prises(a, e->tls) > e->prises) fait |= kEncorePris;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        fait |= kEncorePris;
    }
    return fait;
}

}  // namespace shvi::gta6::verrou
