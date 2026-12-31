// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : une touche, relue a chaque passage du menu. Le script qui le fait passer se tait parfois un quart de seconde (hnh_passage.h) : tapee pendant ce silence,
// elle etait deja relevee quand il revenait, et elle etait perdue. Windows garde la trace d'un appui jusqu'a la lecture suivante (GetAsyncKeyState, bit 0). Mais
// cette trace peut dater d'une heure : elle ne compte que si la touche etait encore lue juste avant le silence. Un appui fait un seul « vrai », puis un « faux » :
// il ne compte jamais deux fois. Rien ici n'appelle Windows, ni le jeu : les essais imitent les deux.
#pragma once
#include <array>
#include <cstddef>
#include <cstdint>
#include <initializer_list>

namespace trainer::hnh {

class Appuis {
public:
    static constexpr std::uint32_t kFraicheMs = 400;  // le silence dure 250 ms au plus, et une image lente s'y ajoute
    static constexpr std::uint32_t kVueMs = 50;       // un appui rattrape se voit pendant tout le passage, pour qui le lit
    static constexpr std::uint32_t kAvecMs = 10;
    // `lire(code)` : ce que Windows dit de cette touche. `t` : des millisecondes. Maj et Alt sont relues au passage : tapees avec une autre touche dans le meme
    // silence, elles comptent avec elle.
    template <class F>
    bool Enfoncee(int code, std::uint32_t t, F&& lire) {
        for (const int avec : {0x10, 0x12, 0xA0, 0xA1})
            if (avec != code && t - De(avec).lue >= kAvecMs) Noter(De(avec), lire(avec), t);
        return Noter(De(code), lire(code), t);
    }

private:
    struct Fiche { std::uint32_t lue = 0, tapee = 0; bool connue = false, vue = false; };
    Fiche& De(int code) { return fiches_[static_cast<std::size_t>(code) & 0xFFu]; }
    static bool Noter(Fiche& f, int etat, std::uint32_t t) {
        const bool basse = (etat & 0x8000) != 0, tapee = (etat & 1) != 0;
        if (!basse && tapee && f.connue && t - f.lue < kFraicheMs) f.vue = true, f.tapee = t;
        if (f.vue && t - f.tapee >= kVueMs) f.vue = false;
        f.connue = true;
        f.lue = t;
        return basse || f.vue;
    }
    std::array<Fiche, 256> fiches_{};
};

}  // namespace trainer::hnh
