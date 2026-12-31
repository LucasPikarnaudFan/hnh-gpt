// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : « Mon personnage » en ligne, pour Jason et pour Lucia (inclus par trainer.hpp).
//
// La page donne des choix ; cette couche les met par la garde-robe du menu (hnh_look.hpp), un lot a la fois, et les tient pendant la partie. Elle ne depend
// ni de la vraie tete, ni de « Toujours cette allure », ni de « Figer ce corps » : ces lignes attendent tant que la page tient le heros, puis reprennent. Aucun
// de leurs fichiers n'est ecrit d'ici.
// Ce qui empeche un changement un instant (voiture, mission, chargement) ne perd rien : le choix attend, et se met tout seul.
// Ce qu'il portait est note partie par partie, juste avant le premier changement, et aussi sur le disque : quitter la partie le rend, et un jeu ferme d'un coup
// le rend au lancement suivant. Une partie que le jeu a rhabillee lui-meme entre-temps n'est plus a nous : on n'y touche pas.
#pragma once
#include <charconv>
#include <cstdio>
#include <map>

#include "hnh_corps.hpp"
#include "hnh_createur.hpp"
#include "hnh_gilet.hpp"
#include "hnh_online_jalon.hpp"

namespace trainer::hnh {

// ------------------------------------------------------------------ ce que la page peut demander
// La liste fermee : un ordre « online.perso.… » absent d'ici ne fait rien, meme ecrit a la main, et aucun ne designe une autre ligne du menu.
enum class GestePerso : std::uint8_t { Aucun, Etat, Depart, Garder, Remettre, James, Hasard, Laver, Trait, Lot, Carrure, Partie, Modele, Variante, Demarche, Humeur, Proprete };
struct OptionPerso { std::string_view id; GestePerso geste; bool valeur, numero; };  // valeur : une liste ; sinon un bouton. numero : « trait.2 »
inline constexpr OptionPerso kOptionsPerso[] = {
    {"etat", GestePerso::Etat, false, false},         {"retablir", GestePerso::Depart, false, false},   {"enregistrer", GestePerso::Garder, false, false},
    {"james", GestePerso::James, false, false},       {"hasard", GestePerso::Hasard, false, false},     {"laver", GestePerso::Laver, false, false},
    {"garde", GestePerso::Remettre, false, false},
    {"trait.", GestePerso::Trait, true, true},        {"lot.", GestePerso::Lot, true, true},            {"carrure", GestePerso::Carrure, true, false},
    {"partie", GestePerso::Partie, true, false},      {"modele", GestePerso::Modele, true, false},      {"variante", GestePerso::Variante, true, false},
    {"demarche", GestePerso::Demarche, true, false},  {"humeur", GestePerso::Humeur, true, false},      {"proprete", GestePerso::Proprete, true, false}};
inline constexpr std::string_view kPerso = "online.perso.";
// Lit un ordre de la page. Le nom entier doit etre dans la liste ; un numero n'a que des chiffres, sans zero devant, et designe un trait qui existe.
inline GestePerso LeGestePerso(std::string_view id, bool valeur, int& numero) {
    numero = 0;
    if (!id.starts_with(kPerso)) return GestePerso::Aucun;
    id.remove_prefix(kPerso.size());
    for (const OptionPerso& o : kOptionsPerso) {
        if (o.valeur != valeur) continue;
        if (!o.numero) {
            if (id == o.id) return o.geste;
            continue;
        }
        if (!id.starts_with(o.id)) continue;
        const std::string_view n = id.substr(o.id.size());
        if (n.empty() || n.size() > 2 || (n.size() > 1 && n[0] == '0')) return GestePerso::Aucun;
        for (const char c : n) {
            if (c < '0' || c > '9') return GestePerso::Aucun;
            numero = numero * 10 + (c - '0');
        }
        // le lot 0 : les pages de la liste « Modele »
        return numero < CatalogueSession::kChamps && (numero || o.geste == GestePerso::Lot) ? o.geste : GestePerso::Aucun;
    }
    return GestePerso::Aucun;
}

// ------------------------------------------------------------------ ce qu'il a choisi, et le fichier
struct FichePerso {
    std::array<std::uint32_t, CatalogueSession::kChamps> traits{};  // les codes des profils 2 et 3 ; 0 : comme au depart
    std::vector<Look::Piece> pieces;                                 // une partie precise, par-dessus les traits ; item 0 : rien a cet endroit
    std::uint32_t carrure = 0;
    int demarche = 0, humeur = 0, proprete = -1;  // -1 : on n'y touche pas
    static constexpr std::size_t kPieces = 8;

    bool Habille() const { return carrure || !pieces.empty() || std::any_of(traits.begin(), traits.end(), [](std::uint32_t t) { return t != 0; }); }
    bool Vide() const { return !Habille() && !demarche && !humeur && proprete < 0; }
    const Look::Piece* Piece(std::uint32_t part) const {
        const auto p = std::find_if(pieces.begin(), pieces.end(), [&](const Look::Piece& x) { return x.part == part; });
        return p == pieces.end() ? nullptr : &*p;
    }
    void Oter(std::uint32_t part) {
        pieces.erase(std::remove_if(pieces.begin(), pieces.end(), [&](const Look::Piece& x) { return x.part == part; }), pieces.end());
    }
    bool MemesHabits(const FichePerso& a) const {
        return traits == a.traits && carrure == a.carrure &&
               std::equal(pieces.begin(), pieces.end(), a.pieces.begin(), a.pieces.end(),
                          [](const Look::Piece& x, const Look::Piece& y) { return x.item == y.item && x.part == y.part && x.state == y.state; });
    }
    bool operator==(const FichePerso& a) const { return MemesHabits(a) && demarche == a.demarche && humeur == a.humeur && proprete == a.proprete; }
};
using FichesPerso = std::array<FichePerso, 2>;  // Jason, puis Lucia
inline constexpr int kDemarches = 6, kHumeurs = 12, kSaletes = 4;

// Une ligne par heros : les traits (deux chiffres, puis la piece), les parties precises (partie, piece, etat), la carrure, les manieres. Mille lettres au plus.
inline std::string EcrirePersos(const FichesPerso& fiches) {
    std::string s = "version=4\n";
    char b[40];
    for (std::size_t k = 0; k < fiches.size(); ++k) {
        const FichePerso& f = fiches[k];
        s += k ? "lucia=" : "jason=";
        for (std::size_t g = 1; g < f.traits.size(); ++g) {
            if (!f.traits[g]) continue;
            std::snprintf(b, sizeof(b), "%02u%08X", static_cast<unsigned>(g), static_cast<unsigned>(f.traits[g]));
            s += b;
        }
        s += ';';
        for (std::size_t p = 0; p < f.pieces.size() && p < FichePerso::kPieces; ++p) {
            std::snprintf(b, sizeof(b), "%08X%08X%08X", static_cast<unsigned>(f.pieces[p].part), static_cast<unsigned>(f.pieces[p].item), static_cast<unsigned>(f.pieces[p].state));
            s += b;
        }
        std::snprintf(b, sizeof(b), ";%08X;%d,%d,%d\n", static_cast<unsigned>(f.carrure), f.demarche, f.humeur, f.proprete);
        s += b;
    }
    return s;
}
// Faux, et des fiches vides : ce n'est pas un profil de cette version. Rien n'est devine.
inline bool LirePersos(std::string_view texte, FichesPerso& fiches) {
    fiches = {};
    const auto prendre = [&texte](std::string_view mot) {
        if (!texte.starts_with(mot)) return false;
        texte.remove_prefix(mot.size());
        return true;
    };
    const auto lire = [&texte](std::size_t n, int base, std::uint32_t& v) {
        if (texte.size() < n) return false;
        const auto r = std::from_chars(texte.data(), texte.data() + n, v, base);
        if (r.ec != std::errc{} || r.ptr != texte.data() + n) return false;
        texte.remove_prefix(n);
        return true;
    };
    const auto entier = [&texte](int bas, int haut, int& v) {
        const auto r = std::from_chars(texte.data(), texte.data() + texte.size(), v);
        if (r.ec != std::errc{} || v < bas || v > haut) return false;
        texte.remove_prefix(static_cast<std::size_t>(r.ptr - texte.data()));
        return true;
    };
    const auto tout = [&] {
        if (!prendre("version=4\n")) return false;
        for (std::size_t k = 0; k < fiches.size(); ++k) {
            FichePerso& f = fiches[k];
            if (!prendre(k ? "lucia=" : "jason=")) return false;
            while (!prendre(";")) {
                std::uint32_t g = 0, code = 0;
                if (!lire(2, 10, g) || !lire(8, 16, code) || !g || g >= f.traits.size() || f.traits[g] || !code) return false;
                f.traits[g] = code;
            }
            while (!prendre(";")) {
                Look::Piece p;
                if (!lire(8, 16, p.part) || !lire(8, 16, p.item) || !lire(8, 16, p.state) || !p.part || f.Piece(p.part) || f.pieces.size() >= FichePerso::kPieces) return false;
                f.pieces.push_back(p);
            }
            if (!lire(8, 16, f.carrure) || !prendre(";") || !entier(0, kDemarches - 1, f.demarche) || !prendre(",") || !entier(0, kHumeurs - 1, f.humeur) || !prendre(",") ||
                !entier(-1, kSaletes - 1, f.proprete) || !prendre("\n")) return false;
        }
        return texte.empty();
    };
    if (tout()) return true;
    fiches = {};
    return false;
}

// ------------------------------------------------------------------ les visages de Lucia
// Comme ceux de Jason (kVisages) : la tete et l'autre version de la meme personne, ses yeux a elle, ses sourcils et ses cils, lus sur des passantes dans six releves du
// jeu. Les plus souvent chargees d'abord. Le corps reste celui de Lucia : seulement des teints proches du sien, pour que le cou ne se voie pas.
struct VisageDeFemme { std::uint32_t tetes[2], yeux, sourcils, cils; bool jeune; };
inline constexpr std::uint32_t kSourcilsDeFemme = 0xED030E9Au, kCilsDeFemme = 0xDC8C5595u;  // les plus portes : 127 et 87 fois
inline constexpr VisageDeFemme kVisagesDeFemme[] = {
    {{0xA392AAD2u, 0x95E10F6Fu}, 0x9489247Fu, kSourcilsDeFemme, 0x803BAB3Du, true},
    {{0xE92336BEu, 0xD3BF0BF6u}, 0xD999F689u, 0x7733F39Eu, kCilsDeFemme, true},
    {{0x5258C32Fu, 0x649167A0u}, 0x73DE0AFCu, kSourcilsDeFemme, 0x2C95832Eu, true},
    {{0xB3D2EC8Fu, 0x5721332Du}, 0x24F99D85u, 0x7733F39Eu, 0xDA4D2C04u, true},
    {{0x0729C39Eu, 0xB818A57Du}, 0x3CD8BA84u, 0x7733F39Eu, 0x8EE41E40u, true},
    {{0x139CCA0Eu, 0}, 0xE5C98E19u, 0x7733F39Eu, 0x8EE41E40u, true},
    {{0xF587C838u, 0xBF19DB5Du}, 0x70C6A996u, 0x7A55D8EAu, 0x6FC9C623u, true},
    {{0x8AF697F2u, 0xBC37FA74u}, 0xB70BB068u, kSourcilsDeFemme, kCilsDeFemme, true},
    {{0x6A37D124u, 0xB310E2D5u}, 0x854153B3u, kSourcilsDeFemme, kCilsDeFemme, true},
    {{0x6F5BB2C5u, 0xEAE7A9DFu}, 0xAACC1C6Bu, kSourcilsDeFemme, 0x803BAB3Du, true},
    {{0xDB4F1B9Fu, 0xDD802001u}, 0x93540E5Bu, 0xB233FC57u, 0x8EE41E40u, true},
    {{0x473D5A03u, 0xF305B195u}, 0x9D41F263u, 0x7A55D8EAu, 0x363897D8u, true},
    {{0x35DC7E2Bu, 0x05959D9Eu}, 0x9CFC3E3Du, kSourcilsDeFemme, 0x81BA8D7Bu, true},
    {{0xDFC0670Fu, 0}, 0xC400AB68u, kSourcilsDeFemme, kCilsDeFemme, true},
    {{0xE7F624A9u, 0x41D7D86Fu}, 0xDADBBF70u, kSourcilsDeFemme, 0xFD36818Cu, true},
    {{0xCA544199u, 0x131E5330u}, 0x2219C752u, kSourcilsDeFemme, 0x803BAB3Du, true},
    {{0xE62A7719u, 0xD432D32Au}, 0xF692E241u, kSourcilsDeFemme, kCilsDeFemme, true},
    {{0x522D69AAu, 0x37643418u}, 0xDFCA8D6Bu, kSourcilsDeFemme, kCilsDeFemme, true},
    {{0x1A90B060u, 0x0CD814EFu}, 0xF7BA7885u, 0x20EAFFA6u, 0x363897D8u, true},
    {{0xEDD4EE2Eu, 0xBC1B0ABBu}, 0x0247D7BBu, kSourcilsDeFemme, kCilsDeFemme, true},
    {{0xDFAAB8BFu, 0xE5D0C50Bu}, 0x3ABD7DFDu, kSourcilsDeFemme, kCilsDeFemme, true},
    {{0xF5A1BD79u, 0}, 0xE5BAF2A0u, kSourcilsDeFemme, 0x803BAB3Du, true},
    {{0xBE62B43Au, 0x4277BC62u}, 0x4393B664u, kSourcilsDeFemme, 0xDA4D2C04u, true},
    {{0x12040710u, 0x1FFBA2FFu}, 0xAD6860FCu, kSourcilsDeFemme, 0xB5D23A86u, true},
    {{0xC1EDD2FDu, 0}, 0x288FDB6Bu, 0x59BA7F9Eu, 0x2C95832Eu, true},
    {{0x151CC8FCu, 0}, 0x5DCE1AEFu, 0x8E800746u, 0x8EE41E40u, true},
    {{0xD511DBFDu, 0}, 0x42F2C536u, kSourcilsDeFemme, kCilsDeFemme, true},
    {{0x5E0D37C9u, 0}, 0x7D2B022Au, kSourcilsDeFemme, kCilsDeFemme, true},
    {{0x58A8C527u, 0x1C9D4D0Du}, 0xA93CECDAu, 0x59BA7F9Eu, 0xB5D23A86u, true},
    {{0x5A3A689Eu, 0xD62D6086u}, 0x23B38032u, kSourcilsDeFemme, kCilsDeFemme, true},
    {{0x2245D5D5u, 0}, 0x14FF94BAu, kSourcilsDeFemme, kCilsDeFemme, true},
    {{0xE6E69DD5u, 0}, 0x0B3B43E0u, kSourcilsDeFemme, kCilsDeFemme, true},
    {{0x144E6EE3u, 0}, 0x9B098D4Eu, 0x2E50B2E8u, 0x5305781Bu, false},
    {{0x158BE655u, 0x68C68CC1u}, 0x9601F89Fu, 0x8E800746u, 0xDA4D2C04u, false},
    {{0x9B06DCC7u, 0x84CDB055u}, 0x03D49F6Fu, 0xAC0EE7D7u, kCilsDeFemme, false},
    {{0x7CA2D907u, 0x481AEFF8u}, 0x3C112D1Bu, kSourcilsDeFemme, kCilsDeFemme, false},
    {{0xDBF27B54u, 0x89F6D74Eu}, 0x80BDDC9Eu, kSourcilsDeFemme, 0xDA4D2C04u, false},
    {{0x2DA39BD5u, 0x13716771u}, 0xE5623F63u, 0x7A55D8EAu, 0x8EE41E40u, false},
    {{0x4DFDAFE1u, 0x06009FE8u}, 0xD7C029AEu, kSourcilsDeFemme, 0x363897D8u, false},
    {{0x1765F06Eu, 0x46CE4F3Eu}, 0xEC8EEAB8u, kSourcilsDeFemme, kCilsDeFemme, false},
    {{0x281DA2E5u, 0xF088B3BCu}, 0xEE1E6F1Fu, kSourcilsDeFemme, kCilsDeFemme, false},
    {{0x57B8E725u, 0x090549BBu}, 0x7C13F016u, kSourcilsDeFemme, kCilsDeFemme, false},
    {{0x4BB8A95Du, 0}, 0x54401DA0u, kSourcilsDeFemme, kCilsDeFemme, false},
    {{0x5DDBA06Fu, 0}, 0x216386BDu, 0xD96DCAC6u, kCilsDeFemme, false},
};

// Un visage de la liste d'un heros, d'ou qu'il vienne. `rang` : 0 Jason, 1 Lucia.
struct VisagePerso { std::uint32_t tetes[2], yeux, sourcils, cils; };
inline std::size_t CombienDeVisages(int rang) { return rang ? std::size(kVisagesDeFemme) : kVisages.size(); }
inline VisagePerso LeVisagePerso(int rang, std::size_t k) {
    if (rang) return {{kVisagesDeFemme[k].tetes[0], kVisagesDeFemme[k].tetes[1]}, kVisagesDeFemme[k].yeux, kVisagesDeFemme[k].sourcils, kVisagesDeFemme[k].cils};
    return {{kVisages[k].tetes[0], kVisages[k].tetes[1]}, kVisages[k].yeux, kVisages[k].sourcils, kVisages[k].cils};
}
inline bool TrouverVisage(int rang, std::uint32_t tete, VisagePerso& v) {
    for (std::size_t k = 0; tete && k < CombienDeVisages(rang); ++k) {
        v = LeVisagePerso(rang, k);
        if (v.tetes[0] == tete || v.tetes[1] == tete) return true;
    }
    return false;
}
inline std::string NomDeVisage(int rang, std::size_t k) {
    const std::string n = std::to_string(k + 1);
    if (rang) return Dit("Passante ", "Passer-by ") + n + (kVisagesDeFemme[k].jeune ? Dit(" (jeune)", " (young)") : "");
    const Allure a = kVisages[k].allure;
    return Dit("Passant ", "Passer-by ") + n +
           (a == Allure::JeuneAsiatique ? Dit(" (jeune, asiatique)", " (young, Asian)") : a == Allure::Asiatique ? Dit(" (asiatique)", " (Asian)") : Dit(" (jeune)", " (young)"));
}

// ------------------------------------------------------------------ les parties
enum : int { kTraitGraisse = 1, kTraitCollier = 4, kTraitMuscles = 3, kTraitSourcils = 5, kTraitTeinteSourcils = 6, kTraitVisage = 8 };
inline bool Parmi(const std::vector<std::uint32_t>& l, std::uint32_t h) { return std::find(l.begin(), l.end(), h) != l.end(); }
// Ce qu'un trait remplace. Une tete part avec sa barbe : elle est faite pour elle.
inline const std::vector<std::uint32_t>& PartiesDuTrait(int g) {
    static const std::vector<std::uint32_t> graisse{kGraisse}, muscles{kMuscles}, sourcils{HashName32("brows")}, teinte{kTeinteSourcils},
        visage{HashName32("heads"), HashName32("eyes"), HashName32("brows"), HashName32("lashes"), HashName32("beard"), HashName32("mustache"), HashName32("stubble")};
    switch (g) {
    case kTraitGraisse: return graisse;
    case kTraitMuscles: return muscles;
    case kTraitSourcils: return sourcils;
    case kTraitTeinteSourcils: return teinte;
    case kTraitVisage: return visage;
    default: return CatalogueSession::Parties(g);
    }
}
// « Piece par piece » : une liste fermee aussi. Ni le corps ni la peau, ni ce qui sert en mission ou protege (sacs, etuis, casques, gilets pare-balles, badge).
inline bool PartiePermise(std::uint32_t part) {
    static const std::vector<std::uint32_t> permises = [] {
        std::vector<std::uint32_t> l;
        for (const char* mot : {"hair", "haircolor", "beard", "beards", "beardcolor", "mustache", "mustachecolor", "stubble", "stubblecolor", "brows", "eyebrows", "bodyhair", "nails",
                                "makeup", "tattoo", "tattoos", "hat", "hats", "headwear", "hood", "glasses", "eyewear", "mask", "masks", "earring", "earrings", "piercing", "piercings",
                                "necklace", "necklaces", "neckwear", "chain", "scarf", "tie", "shirt", "shirts", "top", "tops", "tshirts", "tanktops", "sweatshirts", "hoodies", "undershirt",
                                "hoodie", "jacket", "jackets", "outerwear", "coat", "coats", "suit", "dress", "dresses", "skirt", "skirts", "pants", "trousers", "bottoms", "shorts",
                                "underwear", "bra", "swimwear", "belt", "belts", "shoes", "boots", "footwear", "socks", "gloves", "watch", "watches", "bracelet", "bracelets", "ring",
                                "rings", "jewelry", "accessories", "gilets", "vest", "vests"})
            l.push_back(HashName32(mot));
        return l;
    }();
    return Parmi(permises, part);
}
inline constexpr std::uint32_t kRienIci = 1;  // le choix « Rien » de la liste « Modele » : aucune piece n'a ce numero

// ------------------------------------------------------------------ les listes que CatalogueSession n'a pas
// Une lecture par liste et par etat de la base ; la fenetre les reprend d'une image a l'autre.
class ListesPerso {
public:
    using Ligne = CatalogueSession::Ligne;
    enum : int { kLesCarrures = 40, kLesParties, kLesModeles, kLesVariantes };

    // Corpulence, musculature, sourcils, leur teinte, visage. La premiere : « Origine ». Vide : rien a choisir ici.
    const Ligne& Trait(const Look& l, const Ref& ped, int rang, int champ) {
        const auto [ligne, neuve] = Prendre(l, ped, rang, champ, 0);
        if (!neuve) return *ligne;
        switch (champ) {
        case kTraitGraisse:
        case kTraitMuscles: {
            const int k = champ == kTraitGraisse ? Silhouette::Graisse : Silhouette::Muscles;
            for (int cran = Silhouette::Bas(k); cran <= Silhouette::Haut(k); ++cran) {
                const std::uint32_t code = Silhouette::PieceDe(k, cran);
                const Look::Item* i = l.Trouver(code);
                if (i && i->part == Silhouette::kParties[k]) ligne->emplace_back(code, (cran > 0 ? "+" : "") + std::to_string(cran));
            }
            break;
        }
        case kTraitSourcils:
        case kTraitTeinteSourcils: Nommer(l, PartiesDuTrait(champ).front(), *ligne); break;
        case kTraitVisage: {
            const auto la = [&](std::uint32_t h) { return h && l.Trouver(h); };
            for (std::size_t k = 0; k < CombienDeVisages(rang); ++k) {
                const VisagePerso v = LeVisagePerso(rang, k);
                if ((la(v.tetes[0]) || la(v.tetes[1])) && la(v.yeux) && la(v.sourcils) && la(v.cils)) ligne->emplace_back(v.tetes[0], NomDeVisage(rang, k));
            }
            break;
        }
        default: break;
        }
        return Fermer(*ligne);
    }
    // Les carrures du jeu qui sont du meme sexe que le heros.
    const Ligne& Carrures(const Look& l, const Ref& ped, int rang) {
        const auto [ligne, neuve] = Prendre(l, ped, rang, kLesCarrures, 0);
        if (!neuve) return *ligne;
        std::vector<std::uint32_t> parents;
        for (const Look::Item& i : l.Tout()) if (i.part == kCorps && i.parent) parents.push_back(i.parent);
        int n = 0;
        for (const Look::Item& i : l.Tout()) {
            if (i.part != kCorps || Parmi(parents, i.item) || Sexe(i.item) != (rang ? garde::kFemme : garde::kHomme)) continue;
            ligne->emplace_back(i.item, i.item == (rang ? kCorpsDeLucia : kCorpsDeJason) ? std::string(rang ? "Lucia" : "Jason") : Dit("Carrure n° ", "Build no. ") + std::to_string(++n));
            if (ligne->size() > 400) break;
        }
        return Fermer(*ligne);
    }
    // Les parties que « Piece par piece » peut changer : portees d'abord, puis les autres. Le code est la partie.
    const Ligne& Parties(const Look& l, const Ref& ped, int rang) {
        const auto [ligne, neuve] = Prendre(l, ped, rang, kLesParties, l.Faits() + 1);
        if (!neuve) return *ligne;
        ligne->clear();
        for (const std::uint32_t part : l.LesParties())
            if (PartiePermise(part)) ligne->emplace_back(part, l.NomDeLaPartie(part) + (l.Porte(part) ? "" : Dit(" (rien)", " (none)")));
        return *ligne;
    }
    const Ligne& Modeles(const Look& l, const Ref& ped, int rang, std::uint32_t part) {
        const auto [ligne, neuve] = Prendre(l, ped, rang, kLesModeles, part);
        if (!neuve) return *ligne;
        if (!PartiePermise(part)) return Fermer(*ligne);
        ligne->emplace_back(kRienIci, Dit("Rien", "None"));
        Nommer(l, part, *ligne);
        if (ligne->size() == 2) ligne->clear();  // aucune piece ici : rien a choisir
        return *ligne;
    }
    // Les variantes d'une piece : ses etats, ou ceux de son plus proche parent qui en a.
    const Ligne& Variantes(const Look& l, const Ref& ped, int rang, std::uint32_t item) {
        const auto [ligne, neuve] = Prendre(l, ped, rang, kLesVariantes, item);
        if (!neuve) return *ligne;
        std::uint32_t v[Look::kEtats] = {};
        int n = 0;
        std::uint32_t h = item;
        for (int k = 0; h && n <= 0 && k < 8; ++k) {
            n = shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_LOOK_STATES"), h, reinterpret_cast<std::uintptr_t>(v), Look::kEtats);
            const Look::Item* i = l.Trouver(h);
            h = i ? i->parent : 0;
        }
        n = std::clamp(n, 0, Look::kEtats);
        (*ligne)[0].second = Dit("Celle du jeu", "The game's own");
        for (int k = 0; n > 1 && k < n; ++k)
            if (v[k]) ligne->emplace_back(v[k], Dit("Variante ", "Variant ") + std::to_string(k + 1));
        return Fermer(*ligne);
    }

private:
    struct Une { bool lue = false; std::uint32_t pour = 0; Ligne ligne; };
    std::pair<Ligne*, bool> Prendre(const Look& l, const Ref& ped, int rang, int quoi, std::uint32_t pour) {
        if (l.Revision() != revision_ || en_ != anglais || rang != rang_ || !Same(ped, ped_)) {
            lignes_.clear();
            revision_ = l.Revision();
            en_ = anglais;
            rang_ = rang;
            ped_ = ped;
        }
        Une& u = lignes_[quoi];
        if (rang < 0 || !l.Lu(ped)) {
            u = {};
            return {&u.ligne, false};
        }
        if (u.lue && u.pour == pour) return {&u.ligne, false};
        u.lue = true;
        u.pour = pour;
        u.ligne.clear();
        u.ligne.emplace_back(0u, Dit("Origine", "Original"));
        return {&u.ligne, true};
    }
    static const Ligne& Fermer(Ligne& l) {
        if (l.size() < 2) l.clear();
        return l;
    }
    // Toutes les pieces d'une partie qui lui vont, avec un nom clair ; les teintes du plus proche du dessin au plus loin.
    static void Nommer(const Look& l, std::uint32_t part, Ligne& ligne) {
        struct Une { std::uint32_t item; int rang; std::string nom; };
        std::vector<Une> t;
        for (const Look::Item& i : l.QuiLuiVont(part)) {
            std::string nom = l.NomClair(i);
            t.push_back({i.item, l.RangDeTeinte(i), nom.empty() ? l.NomDeLaPartie(part) : std::move(nom)});
        }
        std::sort(t.begin(), t.end(), [](const Une& a, const Une& b) { return a.rang != b.rang ? a.rang < b.rang : a.nom != b.nom ? a.nom < b.nom : a.item < b.item; });
        if (t.size() > static_cast<std::size_t>(Look::kDansUnePartie)) t.resize(Look::kDansUnePartie);
        std::vector<std::string> noms;
        for (Une& u : t) noms.push_back(std::move(u.nom));
        noms = Look::Numeroter(noms);
        for (std::size_t k = 0; k < t.size(); ++k) ligne.emplace_back(t[k].item, std::move(noms[k]));
    }
    std::uint32_t Sexe(std::uint32_t corps) {
        const auto [it, neuf] = sexes_.try_emplace(corps, 0u);
        if (!neuf) return it->second;
        Look::Tag t[64];
        const int n = shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_LOOK_TAGS"), corps, reinterpret_cast<std::uintptr_t>(t), 64);
        for (int k = 0; k < std::min(n, 64); ++k)
            if (t[k].type == garde::kSexe) it->second = t[k].value;
        return it->second;
    }
    std::map<int, Une> lignes_;
    std::map<std::uint32_t, std::uint32_t> sexes_;
    std::uint64_t revision_ = 0;
    Ref ped_{};
    int rang_ = -1;
    bool en_ = false;
};

// ------------------------------------------------------------------ mettre, tenir, rendre
class Personnage {
public:
    enum class Obstacle : std::uint8_t { Rien, PasLa, Chargement, Mort, Mission, Voiture, GardeRobe, AutreHeros };
    static constexpr std::uint32_t kRegard = 1000, kDoute = 250, kAttente = 3000, kAttenteMax = 60000, kTenu = 10000, kRafale = 400, kApresClic = 200, kRelire = 5000, kNaissance = 2000,
                                   kSansPersonne = 5000, kVeille = 30000;
    static constexpr int kReprises = 3, kGroupeCarrure = 40, kGroupePiece = 50, kGroupeRetour = 100;

    std::function<void(const std::string&)> dire, noter;
    std::function<std::uint32_t()> quiJoue;         // l'empreinte du heros joue ; 0 : on ne sait pas
    std::function<bool(const char*, int)> maniere;  // demarche, humeur, proprete ; -1 : ce que le joueur a mis dans le menu
    std::function<void()> rendu;                    // tout est rendu : les autres lignes d'apparence reprennent

    // Ce qui empeche un changement en ce moment, et quoi faire. Vide : rien.
    static std::string Phrase(Obstacle o) {
        switch (o) {
        case Obstacle::PasLa: return Dit("Ton personnage n'est pas encore dans le monde. La page s'ouvre toute seule dès qu'il arrive.", "Your character is not in the world yet. The page opens on its own when they arrive.");
        case Obstacle::Chargement: return Dit("Une scène ou un chargement est en cours. Ton choix se mettra tout seul juste après.", "A scene or a loading screen is on. Your choice will go on by itself right after.");
        case Obstacle::Mort: return Dit("Ton personnage est à terre. Ton choix se mettra tout seul à son retour.", "Your character is down. Your choice will go on by itself when they are back.");
        case Obstacle::Mission: return Dit("Tu es en mission : ta tenue ne bouge pas. Ton choix se mettra tout seul à la fin.", "You are in a mission: your outfit stays as it is. Your choice will go on by itself at the end.");
        case Obstacle::Voiture: return Dit("Descends de voiture : ton choix se mettra tout seul.", "Get out of the vehicle: your choice will go on by itself.");
        case Obstacle::GardeRobe: return Dit("Le jeu prépare ta garde-robe. Les choix arrivent dans un instant.", "The game is getting your wardrobe ready. Choices will be here in a moment.");
        case Obstacle::AutreHeros: return Dit("Cette page sert à Jason et à Lucia. Reprends l'un des deux.", "This page is for Jason and Lucia. Switch to one of them.");
        default: return {};
        }
    }

    // A chaque image, meme quand la page dort : depuis quand ce personnage est la. Une comparaison, aucune question au jeu.
    void Regarder(const Ref& ped, std::uint32_t now) {
        const bool charge = vueA_ && now - vueA_ >= kSansPersonne;
        vueA_ = now ? now : 1;
        if (Same(ped, ne_)) return;
        // Cinq secondes sans personnage, puis un autre : une partie s'est chargee. Le jeu a pu l'enregistrer avec la tenue de la page. Pareil si l'on attend encore
        // la bonne partie : au lancement, le jeu peut montrer quelqu'un d'autre avant elle.
        for (Sien& s : siens_) {
            if (!charge && !s.ailleurs) continue;
            s.touchees = Toutes(s);
            s.rendues.clear();
            s.charge = !s.touchees.empty();
        }
        ne_ = ped;
        neA_ = now;
        entier_ = fait_ = false;
    }
    // Un personnage tout juste apparu n'est pas encore entier : ses premieres lectures n'ont que quelques pieces, et le jeu l'habille encore. Ni photo de
    // depart, ni habits avant qu'il ait son corps, sa tete, et deux secondes.
    bool Entier(Look& l, const Ref& ped, std::uint32_t now) {
        if (!Same(ped, ne_)) return false;
        if (entier_ || now - neA_ < kNaissance || now - entierA_ < kDoute || l.EnCours()) return entier_;
        entierA_ = now;
        return entier_ = l.Relever(ped) && l.Porte(kCorps) && l.Porte(HashName32("heads"));
    }

    // 0 : Jason, 1 : Lucia, -1 : quelqu'un d'autre, ou pas encore lisible.
    int Reconnaitre(const Look& l, const Ref& ped) {
        if (Same(ped, ped_) && rang_ >= 0 && maintenant_ - vuA_ < 500) return rang_;
        ped_ = ped;
        vuA_ = maintenant_;
        const std::uint32_t qui = quiJoue ? quiJoue() : 0;
        rang_ = qui == kJason ? 0 : qui == kLucia ? 1 : -1;
        if (!qui && l.Lu(ped)) {  // le jeu ne le dit pas : son corps de depart le dit
            Look::Piece c;
            if (!l.Dorigine(ped, kCorps, c))
                if (const Look::Piece* p = l.Porte(kCorps)) c = *p;
            rang_ = c.item == kCorpsDeJason ? 0 : c.item == kCorpsDeLucia ? 1 : -1;
        }
        return rang_;
    }
    int Rang() const { return rang_; }
    std::uint32_t Heros() const { return rang_ == 0 ? kJason : rang_ == 1 ? kLucia : 0u; }
    const FichePerso& Choix() const {
        static const FichePerso vide;
        return rang_ < 0 ? vide : Le(rang_).choix;
    }
    // Rien de choisi, rien a rendre, pour aucun des deux heros.
    bool Dort() const { return !Tient(siens_[0]) && !Tient(siens_[1]) && !notre_ && siens_[0].posees == kSansManiere && siens_[1].posees == kSansManiere; }
    bool Tient() const { return rang_ >= 0 && Tient(Le(rang_)); }                              // le heros joue porte, ou doit rendre, ce qui vient de la page
    bool Travaille() const { return notre_ || (rang_ >= 0 && Tient() && Le(rang_).neuf); }     // un changement part, ou va partir
    bool Laisse() const { return rang_ >= 0 && Le(rang_).laisse; }
    std::uint32_t Demandes() const { return demandes_; }
    std::uint32_t Refus() const { return refus_; }

    // Le choix entier du heros joue. Il part tout de suite, ou des que rien ne l'empeche ; seul le dernier compte.
    void Choisir(FichePerso f, std::uint32_t now) {
        if (rang_ < 0) return;
        Sien& s = Le(rang_);
        if (arrete_) arrete_ = false, Marquer(false);  // il choisit lui-meme : la note a servi
        const bool manieres = f.MemesHabits(s.choix) && !(f == s.choix);
        s.gilet = false;
        s.choix = std::move(f);
        if (!manieres) Neuf(s, now, true);
    }
    // Le personnage garde sur ce PC, a l'entree dans la partie. Faux : le jeu s'est ferme pendant le dernier changement de tenue. Le remettre tout seul pourrait le
    // refermer a chaque partie : il attend un clic.
    bool Charger(const FichesPerso& f, std::uint32_t now) {
        if (arrete_) return false;
        for (std::size_t k = 0; k < siens_.size(); ++k) {
            siens_[k].choix = f[k];
            Neuf(siens_[k], now, false);
        }
        return true;
    }
    bool Arrete() const { return arrete_; }
    void Rendre(std::uint32_t now) {
        if (rang_ < 0) return;
        Sien& s = Le(rang_);
        s.gilet = Tient(s);
        s.choix = {};
        Neuf(s, now, true);
    }
    // La partie est finie. Seulement des notes : ce signal arrive avant la lecture du personnage, et le retour attend un moment sur.
    void ToutRendre(std::uint32_t now) {
        for (Sien& s : siens_) {
            s.gilet = Tient(s);
            s.choix = {};
            Neuf(s, now, false);
        }
    }

    // Avant Look::Suite : un lot a nous qui n'est plus voulu, ou que le moment interdit, s'arrete avant la pose.
    void Couper(Look& l, Obstacle o) {
        if (notre_ && l.EnCours() && (perimee_ || o != Obstacle::Rien)) l.AnnulerEssayage();
    }
    // Apres Look::Suite et Gilet::Suite.
    void Suite(Look& l, const Ref& ped, std::uint32_t now, Obstacle o) {
        maintenant_ = now;
        if (!Valid(ped) || o == Obstacle::PasLa || o == Obstacle::Chargement || !Entier(l, ped, now) || !l.Lu(ped)) return;
        if (Reconnaitre(l, ped) < 0) return;
        Sien& s = Le(rang_);
        if (!Same(s.ped, ped)) {
            if (l.EnCours()) return;
            Reporter(l, ped, now, s);
        }
        if (o != Obstacle::Rien) return;
        Manieres(s, now);
        if (!Tient(s) || l.EnCours() || s.laisse || static_cast<std::int32_t>(now - prochaine_) < 0) return;
        Appliquer(l, ped, now, s);
    }

    // En solo, une fois tout rendu. S'il porte de nouveau une piece que la page avait mise, c'est son choix a lui (une ligne du menu, le coiffeur) : elle sort de
    // la note, et rien ne la defera au prochain lancement. Une lecture toutes les trente secondes, et seulement tant que la note sert.
    bool AVeiller(std::uint32_t now) const {
        return now - veilleA_ >= kVeille && std::any_of(siens_.begin(), siens_.end(), [](const Sien& s) { return !s.rendues.empty() && !s.ailleurs; });
    }
    void Veiller(Look& l, const Ref& ped, std::uint32_t now) {
        veilleA_ = maintenant_ = now;
        if (l.EnCours() || !l.Lu(ped) || !Entier(l, ped, now) || !l.Relever(ped) || Reconnaitre(l, ped) < 0) return;
        if (Le(rang_).ailleurs) return;
        std::vector<Touchee>& r = Le(rang_).rendues;
        const std::size_t avant = r.size();
        r.erase(std::remove_if(r.begin(), r.end(), [&](const Touchee& t) { return Mise(l, t); }), r.end());
        if (r.size() != avant) Ecrire();
    }

    // Ce qu'il portait, sur le disque : « HEROS PARTIE PIECE ETAT MISE MISE… ». Le jeu enregistre seul, meme pendant la partie en ligne : une fois tout rendu, la
    // note reste donc jusqu'au lancement d'apres. S'il y porte encore la tenue de la page, elle lui est reprise ; sinon la note a servi. Une ligne absurde est
    // laissee de cote.
    void Ouvrir(std::string chemin) {
        chemin_ = std::move(chemin);
        std::FILE* f = std::fopen((chemin_ + ".pose").c_str(), "rb");
        arrete_ = marque_ = f != nullptr;
        if (f) std::fclose(f);
        f = std::fopen(chemin_.c_str(), "rb");
        if (!f) return;
        char b[512];
        while (std::fgets(b, sizeof(b), f)) {
            char* suite = b;
            const auto lire = [&suite](std::uint32_t& v) {
                char* fin = nullptr;
                const unsigned long x = std::strtoul(suite, &fin, 16);
                if (fin == suite) return false;
                suite = fin;
                v = static_cast<std::uint32_t>(x);
                return true;
            };
            std::uint32_t qui = 0, mise = 0;
            Touchee t;
            if (!lire(qui) || (qui != kJason && qui != kLucia) || !lire(t.depart.part) || !lire(t.depart.item) || !lire(t.depart.state)) continue;
            while (t.mises.size() < 32 && lire(mise)) t.mises.push_back(mise);
            std::vector<Touchee>& l = siens_[qui == kJason ? 0 : 1].touchees;
            const bool permise = t.depart.part == kCorps || t.depart.part == kGraisse || t.depart.part == kMuscles || t.depart.part == kTeinteSourcils ||
                                 t.depart.part == Gilet::kPartie || Parmi(PartiesDuTrait(kTraitVisage), t.depart.part) || PartiePermise(t.depart.part);
            if (permise && !t.mises.empty() && l.size() < 64 && std::none_of(l.begin(), l.end(), [&](const Touchee& x) { return x.depart.part == t.depart.part; })) l.push_back(std::move(t));
        }
        std::fclose(f);
        for (Sien& s : siens_)
            if (!s.touchees.empty()) s.note = s.charge = true, s.ped = Ref{};
    }

private:
    struct Touchee { Look::Piece depart; std::vector<std::uint32_t> mises; };  // ce qu'il portait la (item 0 : rien), et ce que la page y a mis (0 : elle l'a vide)
    struct Voulu { std::uint32_t item = 0, part = 0, etat = 0; };
    struct But { int groupe = 0; std::vector<std::uint32_t> parties; std::vector<Voulu> pieces; };  // dans ces parties : ces pieces-la, et aucune autre
    struct Plan { std::vector<But> buts; std::vector<std::uint32_t> prises, manquent; };
    static constexpr std::array<int, 3> kSansManiere{0, 0, -1};
    struct Sien {
        FichePerso choix;
        std::vector<Touchee> touchees, rendues;                         // a rendre ; deja rendu, mais peut-etre enregistre par le jeu
        std::vector<std::uint32_t> refusees;                            // jusqu'au prochain clic
        std::vector<std::pair<std::uint32_t, std::uint32_t>> etats;     // les variantes deja demandees : le jeu ne dit pas toujours celle qu'il montre
        std::array<int, 3> posees = kSansManiere;
        Ref ped{};
        bool neuf = false, parle = false, relu = false, place = false, laisse = false, attendu = false, gilet = false;  // gilet : le rendre aussi
        bool note = false, charge = false, ailleurs = false;            // lues au lancement ; a comparer a la partie chargee ; ce n'est pas la partie jouee en ligne
        int reprises = 0;
        std::uint32_t placeA = 0;
    };
    enum class Vue { La, Attendue, Non };

    Sien& Le(int k) { return siens_[static_cast<std::size_t>(k)]; }
    const Sien& Le(int k) const { return siens_[static_cast<std::size_t>(k)]; }
    static bool Tient(const Sien& s) { return s.choix.Habille() || !s.touchees.empty(); }
    static std::uint32_t Porte(const Look& l, std::uint32_t part) {
        const Look::Piece* p = l.Porte(part);
        return p ? p->item : 0;
    }
    static std::string Tete() { return Dit("Personnage : ", "Character: "); }
    // Il porte la une piece mise par la page, et pas celle d'avant.
    static bool Mise(const Look& l, const Touchee& t) {
        const std::uint32_t la = Porte(l, t.depart.part);
        return la != t.depart.item && Parmi(t.mises, la);
    }
    static void Fondre(std::vector<Touchee>& l, const Touchee& t) {  // une ligne par partie : le dernier depart, et tout ce que la page y a mis
        const auto x = std::find_if(l.begin(), l.end(), [&](const Touchee& y) { return y.depart.part == t.depart.part; });
        if (x == l.end()) return l.push_back(t);
        x->depart = t.depart;
        for (const std::uint32_t m : t.mises) {
            if (Parmi(x->mises, m)) continue;
            if (x->mises.size() >= 32) x->mises.erase(x->mises.begin());
            x->mises.push_back(m);
        }
    }
    static std::vector<Touchee> Toutes(const Sien& s) {
        std::vector<Touchee> l = s.rendues;
        for (const Touchee& t : s.touchees) Fondre(l, t);
        return l;
    }
    // Ce qu'il ne porte plus n'est plus a rendre : la ligne attend dans la note, sauf si elle en venait.
    void Ranger(const Look& l, Sien& s, const std::vector<std::uint32_t>& prises) {
        const std::size_t avant = s.touchees.size();
        s.touchees.erase(std::remove_if(s.touchees.begin(), s.touchees.end(), [&](const Touchee& t) {
            if (Parmi(prises, t.depart.part) || Mise(l, t)) return false;
            if (!s.note) Fondre(s.rendues, t);
            return true;
        }), s.touchees.end());
        if (s.touchees.size() != avant) Ecrire();
    }

    void Neuf(Sien& s, std::uint32_t now, bool parle) {
        s.neuf = true;
        s.parle = parle;
        s.relu = s.place = s.laisse = s.attendu = false;
        s.reprises = 0;
        s.refusees.clear();
        s.etats.clear();
        attente_ = kAttente;
        perimee_ = notre_;
        // des clics a la suite, une fleche tenue : seul le dernier part
        prochaine_ = now + (clic_ && now - clic_ < kRafale ? kApresClic : 0);
        clic_ = now ? now : 1;
    }
    // Un personnage refait par le jeu : la ou il porte encore ce que la page avait mis, on sait toujours ce qu'il portait avant. Ailleurs, le jeu l'a habille.
    void Reporter(Look& l, const Ref& ped, std::uint32_t now, Sien& s) {
        if (std::exchange(s.charge, false)) {
            // La ou la page avait touche, il porte au moins autant d'habits jamais vus que de pieces a elle : une autre partie que celle jouee en ligne, et la meme
            // piece par hasard. Ses habits ne bougent pas, et la note attend l'autre partie. Le gilet s'use et se rachete : il ne dit rien.
            int siennes = 0, autres = 0;
            for (const Touchee& t : s.touchees)
                if (t.depart.part != Gilet::kPartie && Porte(l, t.depart.part) != t.depart.item) ++(Mise(l, t) ? siennes : autres);
            s.ailleurs = autres && autres >= siennes;
            if (s.ailleurs) {
                s.rendues = Toutes(s);
                s.touchees.clear();
            }
        }
        Ranger(l, s, {});
        s.note = false;
        for (const Touchee& t : s.touchees) l.Supposer(ped, t.depart);
        s.ped = ped;
        s.posees = kSansManiere;
        const bool parle = s.neuf && s.parle;
        Neuf(s, now, parle);
        s.neuf = Tient(s);
        prochaine_ = now;
    }
    void Manieres(Sien& s, std::uint32_t now) {
        static constexpr const char* ids[] = {"body.walk", "body.mood", "body.dirt"};
        const std::array<int, 3> v{s.choix.demarche, s.choix.humeur, s.choix.proprete};
        if (v == s.posees || !maniere || (manieresA_ && now - manieresA_ < kRegard)) return;
        for (std::size_t k = 0; k < v.size(); ++k)
            if (v[k] != s.posees[k] && maniere(ids[k], v[k] == kSansManiere[k] ? -1 : v[k])) s.posees[k] = v[k];
        manieresA_ = v == s.posees ? 0 : now ? now : 1;  // le jeu a refuse : pas a chaque image
    }

    Vue Voir(const Look& l, const Sien& s, std::uint32_t item, const std::vector<std::uint32_t>& parties, std::uint32_t& part) const {
        for (const Look::Piece& p : l.LesPieces())
            if (p.item == item) {
                part = p.part;
                return Parmi(parties, part) ? Vue::La : Vue::Non;
            }
        if (Parmi(s.refusees, item)) return Vue::Non;
        const Look::Item* i = l.Trouver(item);
        if (!i) return Vue::Attendue;
        part = i->part;
        return Parmi(parties, part) && l.Convient(*i) ? Vue::La : Vue::Non;
    }
    // Ce qu'il doit porter, partie par partie. Une piece que le jeu n'a pas chargee ici est attendue, sans defaire ce qu'il porte.
    Plan Prevoir(const Look& l, const Sien& s) const {
        Plan plan;
        const auto libres = [&plan](const std::vector<std::uint32_t>& parties) {
            std::vector<std::uint32_t> r;
            for (const std::uint32_t p : parties) if (!Parmi(plan.prises, p)) r.push_back(p);
            return r;
        };
        // Une piece seule : son but, si elle est la.
        const auto une = [&](int groupe, const std::vector<std::uint32_t>& parties, std::uint32_t item, std::uint32_t etat) {
            Voulu v{item, 0, etat};
            const Vue vue = Voir(l, s, item, parties, v.part);
            if (vue == Vue::Attendue) plan.manquent.push_back(item);
            plan.prises.insert(plan.prises.end(), parties.begin(), parties.end());
            if (vue == Vue::La) plan.buts.push_back({groupe, parties, {v}});
        };
        const FichePerso& f = s.choix;
        // une partie precise passe avant la famille ou elle se trouve
        for (std::size_t k = 0; k < f.pieces.size(); ++k) {
            const Look::Piece& p = f.pieces[k];
            if (!PartiePermise(p.part) || Parmi(plan.prises, p.part)) continue;
            std::vector<std::uint32_t> parties{p.part};
            if (!p.item) {
                plan.prises.push_back(p.part);
                plan.buts.push_back({kGroupePiece + static_cast<int>(k), parties, {}});
                continue;
            }
            if (p.part == HashName32("dress") || p.part == HashName32("dresses"))  // une robe remplace le haut et le bas, sauf ceux qu'il a choisis lui-meme
                for (const int g : {9, 10})
                    if (!f.traits[static_cast<std::size_t>(g)])
                        for (const std::uint32_t x : PartiesDuTrait(g)) if (!f.Piece(x) && !Parmi(plan.prises, x)) parties.push_back(x);
            une(kGroupePiece + static_cast<int>(k), parties, p.item, p.state);
        }
        for (int g = 1; g < CatalogueSession::kChamps; ++g) {
            const std::uint32_t code = f.traits[static_cast<std::size_t>(g)];
            const std::vector<std::uint32_t> parties = code ? libres(PartiesDuTrait(g)) : std::vector<std::uint32_t>{};
            if (parties.empty()) continue;
            if (g == kTraitVisage) UnVisage(l, s, code, parties, plan);
            else une(g, parties, code, 0);
        }
        if (f.carrure) {
            std::vector<std::uint32_t> parties = libres({kCorps, kGraisse, kMuscles});  // sans graisse ni muscles choisis, la carrure se montre telle quelle
            Voulu v{f.carrure, 0, 0};
            const Vue vue = Voir(l, s, f.carrure, {kCorps}, v.part);
            if (vue == Vue::Attendue) plan.manquent.push_back(f.carrure);
            plan.prises.insert(plan.prises.end(), parties.begin(), parties.end());
            if (vue == Vue::La) plan.buts.push_back({kGroupeCarrure, std::move(parties), {v}});
        }
        // Une partie que plus rien ne demande revient a ce qu'il portait. Le visage, le haut, le bas : chacun d'un seul geste.
        std::map<int, But> retours;
        std::vector<int> attendus;
        int seule = kGroupeRetour + 10;
        for (const Touchee& t : s.touchees) {
            ++seule;
            const std::uint32_t la = Porte(l, t.depart.part);
            if (Parmi(plan.prises, t.depart.part) || (la != t.depart.item && !Parmi(t.mises, la))) continue;
            const int g = Endroit(t.depart.part, seule);
            But& b = retours[g];
            b.groupe = g;
            b.parties.push_back(t.depart.part);
            if (!t.depart.item) continue;
            b.pieces.push_back({t.depart.item, t.depart.part, t.depart.state});
            if (la != t.depart.item && !l.Trouver(t.depart.item)) {
                plan.manquent.push_back(t.depart.item);
                attendus.push_back(g);
            }
        }
        for (auto& [g, b] : retours)
            if (std::find(attendus.begin(), attendus.end(), g) == attendus.end()) plan.buts.push_back(std::move(b));
        return plan;
    }
    // Les quatre pieces d'un visage, ou rien tant que le jeu ne les a pas toutes. Une tete refusee laisse la place a l'autre version.
    void UnVisage(const Look& l, const Sien& s, std::uint32_t code, const std::vector<std::uint32_t>& parties, Plan& plan) const {
        VisagePerso v;
        const bool connu = TrouverVisage(rang_, code, v);
        plan.prises.insert(plan.prises.end(), parties.begin(), parties.end());
        if (!connu) return;
        But b{kTraitVisage, parties, {}};
        const std::uint32_t portee = Porte(l, HashName32("heads"));
        std::uint32_t tete = 0, attendue = 0;
        for (const std::uint32_t t : {portee == v.tetes[1] ? v.tetes[1] : v.tetes[0], portee == v.tetes[1] ? v.tetes[0] : v.tetes[1]}) {
            std::uint32_t part = 0;
            if (!t || tete) continue;
            const Vue vue = Voir(l, s, t, parties, part);
            if (vue == Vue::La) tete = t;
            else if (vue == Vue::Attendue && !attendue) attendue = t;
        }
        if (!tete) {
            if (attendue) plan.manquent.push_back(attendue);
            return;
        }
        bool complet = true;
        for (const std::uint32_t h : {tete, v.yeux, v.sourcils, v.cils}) {
            Voulu x{h, 0, 0};
            if (h == v.sourcils && !Parmi(parties, HashName32("brows"))) continue;  // les siens, choisis a part
            const Vue vue = Voir(l, s, h, parties, x.part);
            if (vue == Vue::Attendue) plan.manquent.push_back(h);
            if (vue != Vue::La) complet = false;
            else b.pieces.push_back(x);
        }
        if (complet) plan.buts.push_back(std::move(b));
    }
    static int Endroit(std::uint32_t part, int seule) {
        if (Parmi(PartiesDuTrait(kTraitVisage), part)) return kGroupeRetour;
        if (Parmi(PartiesDuTrait(9), part) || part == HashName32("dress") || part == HashName32("dresses")) return kGroupeRetour + 1;
        if (Parmi(PartiesDuTrait(10), part)) return kGroupeRetour + 2;
        if (Parmi(PartiesDuTrait(11), part)) return kGroupeRetour + 3;
        if (DuCorps(part)) return kGroupeRetour + 4;
        return seule;
    }
    // Les cheveux gardent l'etat d'avant quand ils peuvent (sous un chapeau) ; un collier se met par-dessus le tissu.
    static std::uint32_t EtatPour(const Look& l, const Voulu& v) {
        if (v.etat) return v.etat;
        const Look::Item* i = l.Trouver(v.item);
        if (!i) return Look::kBase;
        if (v.part == HashName32("hair")) return l.EtatSemblable(*i);
        if (Parmi(PartiesDuTrait(kTraitCollier), v.part) && l.Accepte(*i, kCollierDessus)) return kCollierDessus;
        return l.EtatDe(v.item);
    }
    // Ce qui separe ce qu'il porte de ce qu'il doit porter.
    std::vector<Look::Swap> Ecarts(const Look& l, Sien& s, Plan& plan) const {
        std::vector<Look::Swap> lot;
        for (const But& b : plan.buts) {
            std::vector<Look::Swap> un;
            std::vector<Look::Piece> retirer;
            std::vector<Voulu> ajouter = b.pieces;
            for (const Look::Piece& p : l.LesPieces()) {
                if (!Parmi(b.parties, p.part)) continue;
                const auto v = std::find_if(ajouter.begin(), ajouter.end(), [&](const Voulu& x) { return x.item == p.item; });
                if (v == ajouter.end()) {
                    retirer.push_back(p);
                    continue;
                }
                if (v->etat && v->etat != p.state && std::find(s.etats.begin(), s.etats.end(), std::pair{v->item, v->etat}) == s.etats.end()) {
                    s.etats.emplace_back(v->item, v->etat);
                    un.push_back({p.part, p.item, p.item, v->etat, b.groupe});
                }
                ajouter.erase(v);
            }
            bool la = true;
            for (const Voulu& v : ajouter) {
                if (!Look::Connu(v.item)) {  // le jeu l'a rangee depuis la derniere lecture : le groupe entier attend
                    plan.manquent.push_back(v.item);
                    la = false;
                    break;
                }
                Look::Swap w{v.part, 0, v.item, EtatPour(l, v), b.groupe};
                if (const auto r = std::find_if(retirer.begin(), retirer.end(), [&](const Look::Piece& p) { return p.part == v.part; }); r != retirer.end()) {
                    w.remove = r->item;
                    retirer.erase(r);
                }
                if (v.etat) s.etats.emplace_back(v.item, v.etat);
                un.push_back(w);
            }
            if (!la) continue;
            for (const Look::Piece& p : retirer) un.push_back({p.part, p.item, 0, 0, b.groupe});
            lot.insert(lot.end(), un.begin(), un.end());
        }
        // La graisse et les muscles ne comptent que ranges apres la carrure : si elle change, ils repassent derriere elle.
        if (std::any_of(lot.begin(), lot.end(), [](const Look::Swap& w) { return w.part == kCorps && w.add; }))
            for (const std::uint32_t part : {kGraisse, kMuscles}) {
                const Look::Piece* p = l.Porte(part);
                if (p && std::none_of(lot.begin(), lot.end(), [&](const Look::Swap& w) { return w.part == part; }))
                    lot.push_back({part, p->item, p->item, p->state, part == kGraisse ? kTraitGraisse : kTraitMuscles});
            }
        const auto rang = [](const Look::Swap& w) { return w.part == kCorps ? 1 : w.part == kGraisse ? 2 : w.part == kMuscles ? 3 : 0; };
        std::stable_sort(lot.begin(), lot.end(), [&](const Look::Swap& a, const Look::Swap& b) { return rang(a) < rang(b); });
        return lot;
    }
    void Appliquer(Look& l, const Ref& ped, std::uint32_t now, Sien& s) {
        if (!l.Relever(ped)) {
            prochaine_ = now + kDoute;
            return;
        }
        if (s.neuf && !s.relu) {
            s.relu = true;
            luA_ = now;
            l.LireTout();
        }
        if (std::exchange(s.gilet, false)) Gilets(l, ped, s);
        Plan plan = Prevoir(l, s);
        std::vector<Look::Swap> lot = Ecarts(l, s, plan);
        if (!plan.manquent.empty() && now - luA_ >= kRelire && std::any_of(plan.manquent.begin(), plan.manquent.end(), [](std::uint32_t h) { return Look::Connu(h); })) {
            luA_ = now;  // le jeu vient de la charger : elle n'est pas encore dans notre lecture
            if (l.LireTout()) {
                plan = Prevoir(l, s);
                lot = Ecarts(l, s, plan);
            }
        }
        if (lot.empty()) return EnPlace(l, now, s, plan);
        if (s.place && !s.neuf) {  // tout y etait, et le jeu l'a rhabille
            if (now - s.placeA >= kTenu) s.reprises = 0;
            if (++s.reprises > kReprises && s.choix.Habille()) {
                s.laisse = true;
                dire(Tete() + Dit("le jeu remet sa tenue à chaque fois. Choisis une ligne pour remettre la tienne.", "the game keeps changing the outfit back. Pick a line to put yours on again."));
                return;
            }
        }
        s.place = false;
        Retenir(l, s, lot);
        notre_ = true;  // avant l'appel : la reponse peut venir tout de suite
        perimee_ = false;
        ++demandes_;
        hnh_online::Jalon(hnh_online::Morceau::kPage, "perso", now);
        Marquer(true);
        l.Patienter(s.parle ? Tete() + Dit("un instant…", "one moment…") : std::string(), now, !s.parle);
        const int rang = rang_;
        std::vector<Look::Swap> copie = lot;
        if (!l.Ensemble(ped, now, std::move(lot), [this, &l, rang, copie = std::move(copie)](bool arrete, const std::vector<int>& refuses) { Fini(l, rang, arrete, refuses, copie); })) {
            notre_ = false;
            prochaine_ = now + kDoute;
            Marquer(false);
        }
    }
    // Une petite note le temps d'un changement. Encore la au lancement suivant : le jeu s'est ferme pendant celui-la.
    void Marquer(bool oui) {
        if (chemin_.empty() || oui == marque_ || arrete_) return;
        marque_ = oui;
        const std::string note = chemin_ + ".pose";
        if (!oui) std::remove(note.c_str());
        else if (std::FILE* f = std::fopen(note.c_str(), "wb")) std::fputs("1\n", f), std::fclose(f);
    }
    // Un gilet recu pendant la partie part avec le reste : il redevient celui d'avant.
    static void Gilets(const Look& l, const Ref& ped, Sien& s) {
        Look::Piece a;
        const std::uint32_t la = Porte(l, Gilet::kPartie);
        if (l.Dorigine(ped, Gilet::kPartie, a) && la != a.item && std::none_of(s.touchees.begin(), s.touchees.end(), [](const Touchee& t) { return t.depart.part == Gilet::kPartie; }))
            s.touchees.push_back({a, {la}});
    }
    // Ce qu'il portait, note juste avant le premier contact, et sur le disque avant la pose. Si le jeu l'a rhabille depuis, c'est cet habit-la qu'il faudra rendre.
    void Retenir(const Look& l, Sien& s, const std::vector<Look::Swap>& lot) {
        bool change = false;
        if (std::exchange(s.ailleurs, false)) s.rendues.clear(), change = true;  // en ligne sur cette partie-ci : la note la suit, elle
        for (const Look::Swap& w : lot) {
            const Look::Piece* p = l.Porte(w.part);
            Look::Piece la = p ? *p : Look::Piece{};
            la.part = w.part;
            auto t = std::find_if(s.touchees.begin(), s.touchees.end(), [&](const Touchee& x) { return x.depart.part == w.part; });
            if (t == s.touchees.end()) {
                s.touchees.push_back({la, {}});
                t = std::prev(s.touchees.end());
                change = true;
            } else if (la.item != t->depart.item && !Parmi(t->mises, la.item)) {
                Fondre(s.rendues, *t);
                *t = {la, {}};
                change = true;
            }
            if (w.add != t->depart.item && !Parmi(t->mises, w.add)) {
                if (t->mises.size() >= 32) t->mises.erase(t->mises.begin());
                t->mises.push_back(w.add);
                change = true;
            }
        }
        if (change) Ecrire();
    }
    void Fini(const Look& l, int rang, bool arrete, const std::vector<int>& refuses, const std::vector<Look::Swap>& lot) {
        notre_ = false;
        fait_ = fait_ || Same(Le(rang).ped, ne_);
        prochaine_ = maintenant_;
        Marquer(false);
        if (arrete || perimee_) return;  // un choix plus recent, une voiture, une mission : tout sera compare a nouveau
        Sien& s = Le(rang);
        bool moment = false, piece = false;
        std::string nom;
        for (const int g : refuses) {
            ++refus_;
            const std::size_t avant = s.refusees.size();
            if (g < kGroupeRetour && l.DeLaPiece(g))
                for (const Look::Swap& w : lot) {
                    if (w.groupe != g || !w.add || w.add == w.remove || (g == kTraitVisage && w.part != HashName32("heads"))) continue;  // d'un visage, seule la tete est en cause
                    s.refusees.push_back(w.add);
                    if (nom.empty()) nom = l.NomClair(w.add).empty() ? l.NomDeLaPartie(w.part) : l.NomClair(w.add);
                }
            (s.refusees.size() == avant ? moment : piece) = true;
        }
        if (piece) dire(Tete() + Dit("le jeu ne veut pas mettre « ", "the game will not put on \"") + nom + Dit(" ». Essaie une autre pièce.", "\". Try another piece."));
        if (!moment) return;
        prochaine_ = maintenant_ + attente_;
        attente_ = std::min(attente_ * 2, kAttenteMax);
    }
    // Rien a changer : tout est mis, ou ce qui manque n'est pas encore charge ici.
    void EnPlace(const Look& l, std::uint32_t now, Sien& s, const Plan& plan) {
        Ranger(l, s, plan.prises);
        const bool neuf = std::exchange(s.neuf, false);
        if (!plan.manquent.empty()) {
            prochaine_ = now + attente_;
            attente_ = std::min(attente_ * 2, kAttenteMax);
            if (!std::exchange(s.attendu, true) && s.parle)
                dire(Tete() + Dit("ce choix arrive… Le jeu doit encore le charger ici, il se mettra tout seul.", "this choice is coming… The game still has to load it here, it will go on by itself."));
            return;
        }
        attente_ = kAttente;
        prochaine_ = now + kRegard;
        if (!s.place) {
            s.place = true;
            s.placeA = now;
        }
        if ((neuf || std::exchange(s.attendu, false)) && std::exchange(s.parle, false) && s.refusees.empty())
            dire(Tete() + (Tient(s) ? Dit("c'est fait.", "done.") : Dit("ton apparence de départ est remise.", "your starting look is back.")));
        if (!Tient(s) && std::exchange(fait_, false) && rendu) rendu();  // sans changement a nous, le prochain du joueur ne doit pas passer pour le notre
    }
    void Ecrire() const {
        if (chemin_.empty()) return;
        std::string t;
        char b[64];
        for (std::size_t k = 0; k < siens_.size(); ++k)
            for (const Touchee& x : Toutes(siens_[k])) {
                std::snprintf(b, sizeof(b), "%08X %08X %08X %08X", k ? kLucia : kJason, x.depart.part, x.depart.item, x.depart.state);
                t += b;
                for (const std::uint32_t m : x.mises) std::snprintf(b, sizeof(b), " %08X", m), t += b;
                t += '\n';
            }
        if (t.empty()) {
            std::remove(chemin_.c_str());
            return;
        }
        const std::string neuf = chemin_ + ".neuf";
        std::FILE* f = std::fopen(neuf.c_str(), "wb");
        if (!f) return;
        const bool bon = std::fwrite(t.data(), 1, t.size(), f) == t.size();
        if (std::fclose(f) || !bon) {
            std::remove(neuf.c_str());
            return;
        }
        std::remove(chemin_.c_str());
        if (std::rename(neuf.c_str(), chemin_.c_str()) && noter) noter("trainer: personnage : la note de depart n'a pas pu etre ecrite");
    }

    std::array<Sien, 2> siens_;  // Jason, puis Lucia
    std::string chemin_;
    Ref ped_{}, ne_{};
    int rang_ = -1;
    bool notre_ = false, perimee_ = false, entier_ = false;  // le lot en cours est a nous ; il n'est plus voulu
    bool fait_ = false;                                      // un de nos changements a fini, et l'allure solo ne le sait pas encore
    bool marque_ = false, arrete_ = false;                   // la note d'un changement est sur le disque ; elle y etait au lancement
    std::uint32_t maintenant_ = 0, vuA_ = 0, neA_ = 0, entierA_ = 0, vueA_ = 0, veilleA_ = 0, prochaine_ = 0, attente_ = kAttente, clic_ = 0, luA_ = 0, manieresA_ = 0, demandes_ = 0, refus_ = 0;
};

}  // namespace trainer::hnh
