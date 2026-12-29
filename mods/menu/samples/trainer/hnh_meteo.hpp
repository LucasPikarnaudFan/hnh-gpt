// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : les temps qu'il peut faire, avec un nom clair (releve de l'equipe meteo, lu dans le programme du jeu). Le jeu les designe par
// un code ; un code qu'il ne connait pas ne fait rien, et le menu le dit.
#pragma once
#include "hnh_langue.hpp"

#include <cstdint>
#include <iterator>

namespace trainer::hnh {

struct Temps {
    std::uint32_t cle;
    const char* en;
    const char* fr;
    bool sur;  // le jeu s'en sert lui-meme, ou il est dans sa table ; sinon : a l'essai
};

inline constexpr Temps kTemps[] = {
    {0xCF3A0F21u, "Clear", "Ciel dégagé", true},              // am_clear
    {0xF1444588u, "Extra sunny", "Grand beau temps", true},   // am_highpressure_su
    {0x57F53C65u, "Sunny", "Soleil", true},                   // am_sunny
    {0xE606165Bu, "Sun and clouds", "Soleil et nuages", true},  // am_mixed
    {0x744768B7u, "Cloudy", "Nuageux", false},                // am_clouds
    {0x5EBC0DF0u, "Overcast", "Couvert", true},               // am_overcast
    {0x19D4F1D9u, "Dark overcast", "Couvert sombre", false},  // overcastdark
    {0x9B48E592u, "Patchy mist", "Nappes de brume", false},   // am_patchymist
    {0x5974E8E5u, "Mist", "Brume", false},                    // misty
    {0x9033FF87u, "Fog", "Brouillard", true},                 // am_fog
    {0x6563BA05u, "Thick fog", "Brouillard épais", true},     // am_veryfoggy
    {0x995C7F44u, "Drizzle", "Bruine", true},                 // drizzle
    {0xE72679D5u, "Shower", "Averse", true},                  // shower
    {0x4C70F697u, "Heavy shower", "Grosse averse", false},    // am_heavyshowera
    {0x54A69840u, "Rain", "Pluie", true},                     // rain
    {0xC989B7CAu, "Heavy rain", "Forte pluie", false},        // am_heavyrain
    {0x65579A43u, "Thunder", "Tonnerre", false},              // am_thunder
    {0xD3219601u, "Lightning", "Éclairs", false},             // am_thunder_lightning
    {0x7C1C4A13u, "Thunderstorm", "Orage", true},             // thunderstorm
    {0x06695AA4u, "Tropical storm", "Tempête tropicale", false},  // am_tropical_storm
    {0x320D0951u, "Hurricane", "Ouragan", true},              // hurricane
    {0x03653F47u, "Hurricane (another one)", "Ouragan (un autre)", true},  // am_hurricane
    {0xA0730CC0u, "Clear autumn sky", "Ciel dégagé d'automne", true},      // am_clear_au
};
inline const Temps* TempsAt(int k) { return k >= 0 && k < static_cast<int>(std::size(kTemps)) ? &kTemps[k] : nullptr; }

}  // namespace trainer::hnh
