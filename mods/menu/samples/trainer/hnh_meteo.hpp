// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : les temps qu'il peut faire, avec un nom clair (releve de l'equipe meteo, lu dans le programme du jeu). Le jeu les designe par
// un code ; un code qu'il ne connait pas ne fait rien, et le menu le dit.
#pragma once
#include "hnh_langue.hpp"

#include <cstdint>
#include <cstdio>
#include <iterator>

#if defined(_WIN32)
extern "C" {  // celles de Windows : le moteur les lit aussi, alors que `getenv` ne lit qu'une copie a lui
__declspec(dllimport) unsigned long __stdcall GetEnvironmentVariableA(const char* nom, char* texte, unsigned long place);
__declspec(dllimport) int __stdcall SetEnvironmentVariableA(const char* nom, const char* texte);
}
#endif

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

// Tous les combien le temps change, et la part de la pluie : c'est le moteur qui tient ces deux reglages, les memes que dans F10 et dans le
// launcher (apps/larp, meteo.rs). Il est dans ce meme programme : on lui demande dans une variable de ce programme, il repond dans une autre.
// « numero;changements;pluie », en % du jeu. Il fait la derniere demande, une fois le curseur lache, et la garde pour les parties suivantes.
struct MeteoMoteur {
    static constexpr const char* kDemande = "LARP_HNH_METEO_F4";
    static constexpr const char* kReponse = "LARP_HNH_METEO_ETAT";
    int numero = 0, change = 100, pluie = 100;

    // Ce qui vaut maintenant, d'ou que ca vienne. Faux : ce moteur n'en parle pas, il est plus vieux que ce menu.
    bool Lire() {
#if defined(_WIN32)
        char t[48] = {};
        const unsigned long l = GetEnvironmentVariableA(kReponse, t, sizeof(t));
        int n = 0, c = 0, p = 0;
        if (!l || l >= sizeof(t) || std::sscanf(t, "%d;%d;%d", &n, &c, &p) != 3) return false;
        if (n < numero) return true;  // notre derniere demande attend encore : garder ce qu'on a demande
        numero = n;                   // un menu recharge continue la suite
        change = c;
        pluie = p;
        return true;
#else
        return false;
#endif
    }
    void Demander() {
#if defined(_WIN32)
        char t[48];
        std::snprintf(t, sizeof(t), "%d;%d;%d", ++numero, change, pluie);
        SetEnvironmentVariableA(kDemande, t);
#endif
    }
};

}  // namespace trainer::hnh
