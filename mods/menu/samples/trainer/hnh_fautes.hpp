// SPDX-License-Identifier: GPL-3.0-or-later
// HNH 1.16.1 : les fautes du jeu pour lesquelles le menu a une solution de rechange. Le noyau les compte toutes (HNH_CALL_FAULTS) et arrete la fonction ;
// le menu le dit au joueur (trainer.hpp). Quand la meme chose se fait par un autre chemin, il n'a rien a en faire : elles vont au journal, pas a l'ecran.
#pragma once
#include <cstdint>

namespace hnh {
inline std::uint32_t& FautesCouvertes() { static std::uint32_t n = 0; return n; }  // depuis le lancement, comme HNH_CALL_FAULTS
inline std::uint32_t SansCouvertes(std::uint32_t total) { return total > FautesCouvertes() ? total - FautesCouvertes() : 0; }
}  // namespace hnh
