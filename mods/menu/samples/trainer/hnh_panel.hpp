// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : le menu en texte, pour le panneau de notre moteur. Une ligne par rangee, les champs separes par une tabulation :
//   T  titre  chemin  numero  combien
//   S  section
//   R  sorte (b bouton, t oui/non, v valeur, p page)  choisie  grisee  libelle  valeur  etiquette
//   P  avant  apres            (combien de rangees cachees au-dessus et au-dessous)
//   H  aide de la rangee choisie
//   M  message
// Un texte vide cache le panneau.
#pragma once
#include "hnh_fr.hpp"

#include <shvi/ui.hpp>

#include <algorithm>
#include <cstdio>
#include <string>

namespace trainer::hnh {

inline std::string Champ(std::string s) {
    for (char& c : s)
        if (c == '\t' || c == '\n' || c == '\r') c = ' ';
    return s;
}

inline std::string Valeur(const shvi::ui::Item& it, bool choisie) {
    using shvi::ui::Item;
    std::string v;
    char b[48];
    switch (it.kind) {
    case Item::Toggle: return it.flag && *it.flag ? "OUI" : "NON";
    case Item::Submenu: return ">";
    case Item::Int: v = it.ival ? std::to_string(*it.ival) : ""; break;
    case Item::Float:
        std::snprintf(b, sizeof(b), "%.*f", it.precision, it.fval ? *it.fval : 0.0f);
        v = b;
        break;
    case Item::Choice:
        if (it.ival && *it.ival >= 0 && *it.ival < static_cast<int>(it.options.size())) v = Fr(it.options[static_cast<std::size_t>(*it.ival)]);
        break;
    default: return {};
    }
    return choisie ? "< " + v + " >" : v;
}

inline const char* Aide(const shvi::ui::Item& it) {
    using shvi::ui::Item;
    switch (it.kind) {
    case Item::Toggle: return "Entrée : allumer ou éteindre";
    case Item::Int: case Item::Float: case Item::Choice: return "Gauche et Droite : changer";
    case Item::Submenu: return "Entrée : ouvrir.  Retour arrière : revenir.  F4 : fermer";
    default: return "Entrée : lancer";
    }
}

inline std::string PanelText(const shvi::ui::Menu& menu, const shvi::ui::Style& style, const std::string& message) {
    using shvi::ui::Item;
    std::string out;
    if (menu.IsOpen()) {
        const auto& items = menu.Current().Items();
        const auto [k, total] = menu.Position();
        std::string chemin;
        if (menu.Path().size() > 1) chemin = Fr("VI TRAINER");
        out += "T\t" + Champ(Fr(menu.Current().Title())) + "\t" + Champ(chemin) + "\t" + std::to_string(k) + "\t" + std::to_string(total) + "\n";
        const int n = static_cast<int>(items.size());
        const int haut = std::clamp(menu.ScrollTop(style), 0, std::max(0, n - 1));
        const int bas = std::min(n, haut + std::max(1, style.maxVisible));
        for (int i = haut; i < bas; ++i) {
            const Item& it = items[static_cast<std::size_t>(i)];
            if (it.kind == Item::Section) {
                out += "S\t" + Champ(Fr(it.label)) + "\n";
                continue;
            }
            const bool choisie = i == menu.Cursor();
            const char sorte = it.kind == Item::Toggle ? 't' : it.kind == Item::Submenu ? 'p' : it.kind == Item::Button ? 'b' : 'v';
            out += std::string("R\t") + sorte + "\t" + (choisie ? "1" : "0") + "\t" + (it.dim ? "1" : "0") + "\t" + Champ(Fr(it.label)) + "\t" +
                   Champ(Valeur(it, choisie)) + "\t" + Champ(Fr(it.tag)) + "\n";
        }
        if (haut > 0 || bas < n) out += "P\t" + std::to_string(haut) + "\t" + std::to_string(n - bas) + "\n";
        const int c = menu.Cursor();
        if (c >= 0 && c < n) {
            const Item& it = items[static_cast<std::size_t>(c)];
            out += "H\t" + Champ(it.hint.empty() ? Aide(it) : Fr(it.hint)) + "\n";
        }
    }
    if (!message.empty()) out += "M\t" + Champ(Fr(message)) + "\n";
    return out;
}

// Quand renvoyer : le texte a change, ou il est montre depuis un quart de seconde (le moteur cache un panneau muet).
struct Envoi {
    std::string dernier;
    std::uint32_t quand = 0;
    bool AEnvoyer(const std::string& texte, std::uint32_t maintenant) {
        if (texte == dernier && (texte.empty() || maintenant - quand < 250)) return false;
        dernier = texte;
        quand = maintenant;
        return true;
    }
};

}  // namespace trainer::hnh
