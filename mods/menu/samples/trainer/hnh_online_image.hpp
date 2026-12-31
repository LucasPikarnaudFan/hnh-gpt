// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : ou est le programme du jeu, dans ce processus ? Notre moteur (vodka.exe) le charge comme une bibliotheque : GetModuleHandleW(nullptr) rend
// le moteur, pas le jeu. On cherche donc, parmi les modules charges, celui dont l'en-tete porte la date de compilation du jeu 1.0.2.1. Un autre jeu, une
// autre version, un essai hors jeu : zero, et personne ne lit rien. Des lectures seulement, jamais une ecriture. Ce fichier ne depend de rien.
#pragma once
#include <cstddef>
#include <cstdint>
#include <cstring>

#if defined(_MSC_VER)
struct HINSTANCE__;
extern "C" __declspec(dllimport) int __stdcall K32EnumProcessModules(void* processus, HINSTANCE__** modules, unsigned long octets, unsigned long* voulus);
#endif

namespace hnh_online::image {

inline constexpr std::uint32_t kJeu = 1794606036u;  // jeu 1.0.2.1 : le meme numero que la base des fonctions du SDK

#if defined(_MSC_VER)
inline bool Lire(std::uint64_t ou, void* dans, std::size_t n) {
    if (!ou) return false;
    __try { std::memcpy(dans, reinterpret_cast<const void*>(static_cast<std::uintptr_t>(ou)), n); return true; } __except (1) { return false; }
}
inline std::uint64_t Chercher(std::uint32_t date) {
    HINSTANCE__* modules[1024];
    unsigned long octets = 0;
    int lus = 0;
    for (int k = 0; k < 3 && !lus; ++k)  // la liste peut changer pendant qu'on la lit
        lus = K32EnumProcessModules(reinterpret_cast<void*>(static_cast<std::intptr_t>(-1)), modules, sizeof(modules), &octets);
    const std::size_t n = !lus ? 0 : (octets < sizeof(modules) ? octets : sizeof(modules)) / sizeof(modules[0]);
    for (std::size_t k = 0; k < n; ++k) {
        const auto base = static_cast<std::uint64_t>(reinterpret_cast<std::uintptr_t>(modules[k]));
        std::uint8_t tete[64], pe[12];
        std::uint32_t ou = 0, d = 0;
        if (!Lire(base, tete, sizeof(tete)) || tete[0] != 'M' || tete[1] != 'Z') continue;
        std::memcpy(&ou, tete + 60, 4);
        if (ou > 0x1000 || !Lire(base + ou, pe, sizeof(pe)) || std::memcmp(pe, "PE\0\0", 4) != 0) continue;
        std::memcpy(&d, pe + 8, 4);
        if (d == date) return base;
    }
    return 0;
}
#else
inline bool Lire(std::uint64_t, void*, std::size_t) { return false; }
inline std::uint64_t Chercher(std::uint32_t) { return 0; }
#endif
inline std::uint64_t Base() { static const std::uint64_t ou = Chercher(kJeu); return ou; }

}  // namespace hnh_online::image
