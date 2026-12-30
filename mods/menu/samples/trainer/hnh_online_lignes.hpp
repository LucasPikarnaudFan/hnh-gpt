// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : les lignes entre le jeu et hnh_online.dll (CONTRAT.md, paragraphe 4 ; hnh_online_api.h dit lesquelles). Une ligne :
// module<TAB>k<TAB>cle=valeur<TAB>... ; une valeur est true, false, un nombre, ou un texte : un guillemet, puis le texte, sans guillemet a la fin.
// Ce qui arrive vient au depart d'un autre PC : la taille est bornee avant de lire, une ligne douteuse est jetee entiere, rien ne deborde.
// Rien ici ne connait le jeu. Une ancienne bibliotheque n'a pas ces fonctions : les pointeurs restent nuls, et rien de tout cela ne se montre.
#pragma once
#include "hnh_online_api.h"

#include <algorithm>
#include <charconv>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <string>
#include <string_view>
#include <system_error>
#include <vector>

namespace hnh_online::lignes {

inline constexpr std::size_t kLigneMax = HNH_LIGNE_MAX - 1;  // 4096 octets, sans le zero de la fin
inline constexpr std::size_t kNomMax = 64;                   // module, k, cle
inline constexpr std::size_t kChampsMax = 64;                // une ligne du jeu en a une dizaine ; au-dela, ce n'en est pas une

inline bool NomBon(std::string_view n) {
    if (n.empty() || n.size() > kNomMax) return false;
    for (const char c : n)
        if (!((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '_' || c == '.' || c == ':' || c == '-')) return false;
    return true;
}

// Un nombre comme JSON l'ecrit : ni « +1 », ni « .5 », ni « 01 », ni « nan ».
inline bool NombreBon(std::string_view v) {
    std::size_t k = 0;
    const auto chiffres = [&] {
        const std::size_t a = k;
        while (k < v.size() && v[k] >= '0' && v[k] <= '9') ++k;
        return k - a;
    };
    if (!v.empty() && v[0] == '-') ++k;
    const std::size_t a = k, n = chiffres();
    if (!n || (n > 1 && v[a] == '0')) return false;
    if (k < v.size() && v[k] == '.') {
        ++k;
        if (!chiffres()) return false;
    }
    if (k < v.size() && (v[k] == 'e' || v[k] == 'E')) {
        ++k;
        if (k < v.size() && (v[k] == '+' || v[k] == '-')) ++k;
        if (!chiffres()) return false;
    }
    return k == v.size();
}

// La lettre UTF-8 en k : combien d'octets, et laquelle. Zero : elle est cassee.
inline std::size_t Lettre(std::string_view s, std::size_t k, std::uint32_t& code) {
    const std::uint32_t a = static_cast<unsigned char>(s[k]);
    code = a;
    if (a < 0x80) return 1;
    const std::size_t n = a >= 0xF0 ? 4 : a >= 0xE0 ? 3 : 2;
    if (a < 0xC2 || a > 0xF4 || s.size() - k < n) return 0;
    code = a & (0xFFu >> (n + 1));
    for (std::size_t i = 1; i < n; ++i) {
        const std::uint32_t o = static_cast<unsigned char>(s[k + i]);
        if ((o & 0xC0) != 0x80) return 0;
        code = code << 6 | (o & 0x3F);
    }
    const std::uint32_t moins = n == 4 ? 0x10000u : n == 3 ? 0x800u : 0x80u;
    return code < moins || code > 0x10FFFF || (code >= 0xD800 && code < 0xE000) ? 0 : n;
}
// Une lettre de plus : de l'UTF-16 de Windows vers le texte du menu.
inline void Ajouter(std::string& s, std::uint32_t c) {
    const auto o = [&s](std::uint32_t v) { s += static_cast<char>(static_cast<unsigned char>(v)); };
    if (c < 0x80) return o(c);
    if (c < 0x800) o(0xC0 | c >> 6);
    else {
        if (c < 0x10000) o(0xE0 | c >> 12);
        else {
            o(0xF0 | c >> 18);
            o(0x80 | (c >> 12 & 0x3F));
        }
        o(0x80 | (c >> 6 & 0x3F));
    }
    o(0x80 | (c & 0x3F));
}
inline bool Utf8(std::string_view s) {
    std::uint32_t c = 0;
    for (std::size_t k = 0; k < s.size();) {
        const std::size_t n = Lettre(s, k, c);
        if (!n || !c) return false;  // un zero non plus : le reste de la phrase se perdrait
        k += n;
    }
    return true;
}

// Ce qui peut se montrer, sur une seule rangee : ni retour, ni lettre invisible, ni lettre qui retourne le sens de lecture (un nom truque en
// imiterait un autre). Au-dela de `lettres`, coupe, avec « … ».
inline std::string Montrable(std::string_view s, std::size_t lettres) {
    std::string r;
    std::size_t n = 0, avant = 0;  // avant : la place de la derniere lettre permise
    for (std::size_t k = 0; k < s.size();) {
        std::uint32_t c = 0;
        const std::size_t l = Lettre(s, k, c);
        const std::string_view m = s.substr(k, std::max<std::size_t>(l, 1));
        k += m.size();
        if (!l || (c >= 0x200B && c <= 0x200F) || (c >= 0x2028 && c <= 0x202E) || (c >= 0x2060 && c <= 0x206F) || (c >= 0xFE00 && c <= 0xFE0F) || c == 0xFEFF || c == 0xAD ||
            c == 0x061C || c >= 0xE0000)
            continue;
        if (n == lettres) {
            r.resize(avant);
            return r += "…";
        }
        if (n + 1 == lettres) avant = r.size();
        if (c < 0x20 || (c >= 0x7F && c < 0xA0)) r += ' ';
        else r += m;
        ++n;
    }
    return r;
}

struct Champ {
    std::string cle, valeur;  // un texte sans ses echappements, ou un nombre tel qu'il est ecrit
    char genre = 0;           // '"' : un texte ; '0' : un nombre ; '?' : oui ou non
};

struct Ligne {
    std::string module, k;
    std::vector<Champ> champs;

    const Champ* Cherche(std::string_view cle) const {
        for (const Champ& c : champs)
            if (c.cle == cle) return &c;
        return nullptr;
    }
    bool Est(std::string_view m, std::string_view quoi) const { return module == m && k == quoi; }
    // Absent, ou d'un autre genre : comme s'il n'y etait pas.
    std::string_view Texte(std::string_view cle) const {
        const Champ* const c = Cherche(cle);
        return c && c->genre == '"' ? std::string_view(c->valeur) : std::string_view();
    }
    bool Nombre(std::string_view cle, double& ou) const { return DeChiffres(cle, ou) && std::isfinite(ou); }
    bool Entier(std::string_view cle, std::int64_t& ou) const { return DeChiffres(cle, ou); }
    // Un entier de 0 a `max` : une place, un numero, un delai.
    bool Compte(std::string_view cle, std::uint32_t max, std::uint32_t& ou) const {
        std::int64_t v = 0;
        if (!Entier(cle, v) || v < 0 || v > static_cast<std::int64_t>(max)) return false;
        ou = static_cast<std::uint32_t>(v);
        return true;
    }
    bool Oui(std::string_view cle, bool sinon = false) const {
        const Champ* const c = Cherche(cle);
        return c && c->genre == '?' ? c->valeur == "true" : sinon;
    }

private:
    template <class T>
    bool DeChiffres(std::string_view cle, T& ou) const {
        const Champ* const c = Cherche(cle);
        if (!c || c->genre != '0') return false;
        T v{};
        const char* const fin = c->valeur.data() + c->valeur.size();
        const auto r = std::from_chars(c->valeur.data(), fin, v);
        if (r.ec != std::errc{} || r.ptr != fin) return false;
        ou = v;
        return true;
    }
};

inline bool LireChamp(std::string_view m, Ligne& l) {
    const std::size_t e = m.find('=');
    if (e == std::string_view::npos || l.champs.size() >= kChampsMax) return false;
    const std::string_view cle = m.substr(0, e), v = m.substr(e + 1);
    if (!NomBon(cle) || cle == "k" || l.Cherche(cle)) return false;
    Champ c;
    c.cle = cle;
    if (v == "true" || v == "false") c.genre = '?', c.valeur = v;
    else if (NombreBon(v)) c.genre = '0', c.valeur = v;
    else if (!v.empty() && v[0] == '"' && Utf8(v)) {
        c.genre = '"';
        c.valeur.reserve(v.size());
        for (std::size_t k = 1; k < v.size(); ++k) {
            if (v[k] != '\\') {
                c.valeur += v[k];
                continue;
            }
            const char suit = ++k < v.size() ? v[k] : ' ';
            if (suit == '\\') c.valeur += '\\';
            else if (suit == 't') c.valeur += '\t';
            else if (suit == 'n') c.valeur += '\n';
            else if (suit == 'r') c.valeur += '\r';
            else return false;
        }
    } else return false;
    l.champs.push_back(std::move(c));
    return true;
}

// La seule ligne qui n'a pas la forme des autres : « regles », puis un objet plat, {"combat":"cooperation","passif_permis":true}. Que des textes simples, des
// nombres, oui ou non ; un objet dans un objet, une liste ou un echappement, et rien n'est lu.
inline bool LireObjet(std::string_view s, Ligne& l) {
    std::size_t k = 0;
    const auto mange = [&](char c) {
        while (k < s.size() && s[k] == ' ') ++k;
        return k < s.size() && s[k] == c && ++k;
    };
    const auto mot = [&](std::string& ou) {
        if (!mange('"')) return false;
        const std::size_t b = s.find_first_of("\"\\", k);
        if (b == std::string_view::npos || s[b] != '"') return false;
        ou.append(s.substr(k, b - k));
        k = b + 1;
        return true;
    };
    bool encore = mange('{');
    if (!encore) return false;
    while (encore) {
        std::string champ, valeur;
        if (!mot(champ) || !mange(':')) return false;
        if (mange('"')) {
            --k;
            valeur = "\"";
            if (!mot(valeur)) return false;
        } else {
            const std::size_t b = std::min(s.find_first_of(",} ", k), s.size());
            valeur = s.substr(k, b - k);
            k = b;
        }
        if (champ == "k") {
            if (valeur.size() < 2 || !NomBon(std::string_view(valeur).substr(1))) return false;
            l.k = valeur.substr(1);
        } else if (!LireChamp(champ + "=" + valeur, l)) return false;
        encore = mange(',');
    }
    return mange('}') && k == s.size();
}

// Une ligne entiere, ou rien : au premier doute, `l` revient vide.
inline bool Lire(std::string_view s, Ligne& l) {
    l = Ligne{};
    const auto non = [&] { return l = Ligne{}, false; };
    if (s.size() > kLigneMax) return false;
    if (s.rfind("regles\t{", 0) == 0) {
        l.module = "regles";
        l.k = "dites";
        return LireObjet(s.substr(7), l) || non();
    }
    std::size_t n = 0;
    for (std::size_t a = 0;; ++n) {
        const std::size_t b = std::min(s.find('\t', a), s.size());
        const std::string_view m = s.substr(a, b - a);
        if (n < 2) {
            if (!NomBon(m)) return non();
            (n ? l.k : l.module) = m;
        } else if (!LireChamp(m, l)) return non();
        if (b == s.size()) break;
        a = b + 1;
    }
    return n ? true : non();
}

// Une demande, ecrite champ par champ. Dite() rend une phrase vide si elle n'est pas bonne (un nom impossible, une cle en double, un nombre infini, un
// texte casse, plus de 4096 octets) : rien ne part.
class Ecrire {
public:
    Ecrire(std::string_view module, std::string_view k) : bonne_(NomBon(module) && NomBon(k)) {
        s_.append(module) += '\t';
        s_.append(k);
    }
    Ecrire& Texte(std::string_view cle, std::string_view v) {
        if (!Cle(cle)) return *this;
        if (v.size() > kLigneMax || !Utf8(v)) bonne_ = false;
        s_ += '"';
        for (const char c : bonne_ ? v : std::string_view()) {
            if (c == '\\') s_ += "\\\\";
            else if (c == '\t') s_ += "\\t";
            else if (c == '\n') s_ += "\\n";
            else if (c == '\r') s_ += "\\r";
            else s_ += c;
        }
        return *this;
    }
    Ecrire& Entier(std::string_view cle, std::int64_t v) {
        if (Cle(cle)) s_ += std::to_string(v);
        return *this;
    }
    Ecrire& Nombre(std::string_view cle, double v) {
        if (!Cle(cle)) return *this;
        char b[64];
        if (!std::isfinite(v)) return bonne_ = false, *this;
        const auto r = std::to_chars(b, b + sizeof(b), v);  // un point, quelle que soit la langue de Windows
        if (r.ec != std::errc{}) return bonne_ = false, *this;
        s_.append(b, r.ptr);
        return *this;
    }
    Ecrire& Oui(std::string_view cle, bool v) {
        if (Cle(cle)) s_ += v ? "true" : "false";
        return *this;
    }
    std::string Dite() const { return bonne_ && s_.size() <= kLigneMax ? s_ : std::string(); }

private:
    bool Cle(std::string_view c) {
        if (!bonne_ || !NomBon(c) || c == "k" || s_.find('\t' + std::string(c) + '=') != std::string::npos) return bonne_ = false;
        s_ += '\t';
        s_.append(c) += '=';
        return true;
    }
    std::string s_;
    bool bonne_;
};

// Les trois fonctions d'une bibliotheque qui les a.
struct Fonctions {
    decltype(&::hnh_online_ouvrir) ouvrir = nullptr;
    decltype(&::hnh_online_demander) demander = nullptr;
    decltype(&::hnh_online_ligne) ligne = nullptr;
    bool Parle() const { return demander && ligne; }
};

class Lecteur {
public:
    // Faux : plus rien pour l'instant. Vrai avec un module vide : elle etait illisible, la suivante viendra.
    bool Suivante(const Fonctions& f, Ligne& l) {
        if (!f.ligne) return false;
        if (tampon_.size() != HNH_LIGNE_MAX) tampon_.assign(HNH_LIGNE_MAX, '\0');
        tampon_.front() = '\0';
        const std::int32_t n = f.ligne(tampon_.data(), HNH_LIGNE_MAX);
        if (n <= 0) return false;
        tampon_.back() = '\0';
        const std::size_t la = std::strlen(tampon_.c_str());
        if (la != static_cast<std::size_t>(n) || !Lire(std::string_view(tampon_.data(), la), l)) l = Ligne{};
        return true;
    }

private:
    std::string tampon_;  // pas sur la pile : ce fil est celui du jeu
};

}  // namespace hnh_online::lignes
