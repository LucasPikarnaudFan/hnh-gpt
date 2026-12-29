// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : la langue du menu. Le launcher la choisit ; elle est lue dans shvi\hnh_langue.txt (« fr » ou « en »). Le français par defaut.
// Et comment un nombre s'ecrit dans cette langue, le meme que dans la fenetre du moteur (modele.rs, `ecrire`).
#pragma once
#include <algorithm>
#include <cmath>
#include <cstdio>
#include <string>
#include <string_view>

namespace trainer::hnh {

inline bool anglais = false;
inline const char* Dit(const char* fr, const char* en) { return anglais ? en : fr; }

// « 10 000 » et « 1,5 » en français, « 10,000 » et « 1.5 » en anglais.
inline std::string Nombre(double v, int decimales) {
    char b[400];
    std::snprintf(b, sizeof(b), "%.*f", std::clamp(decimales, 0, 3), std::fabs(v));
    const std::string brut = b;
    const std::size_t point = brut.find('.');
    std::string s = brut.substr(0, point);
    for (int i = static_cast<int>(s.size()) - 3; i > 0; i -= 3) s.insert(static_cast<std::size_t>(i), Dit("\xC2\xA0", ","));
    if (point != std::string::npos) s += Dit(",", ".") + brut.substr(point + 1);
    return v < 0 && brut.find_first_not_of("0.") != std::string::npos ? "-" + s : s;
}
inline std::string Mesure(double v, int decimales, std::string_view unite) {
    const std::string n = Nombre(v, decimales);
    if (unite.empty()) return n;
    if (unite == "×") return "× " + n;
    if (unite == "$" && anglais) return n[0] == '-' ? "-$" + n.substr(1) : "$" + n;
    if (unite == "°" || (unite == "%" && anglais)) return n + std::string(unite);
    return n + "\xC2\xA0" + std::string(unite);
}

}  // namespace trainer::hnh
