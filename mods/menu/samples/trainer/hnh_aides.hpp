// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : les petites aides de la page « Favoris », cote fenetre : chercher une ligne, la garder sous la main, lui donner une touche, et
// retrouver au prochain lancement ce qui etait allume. Rien ici n'appelle le jeu : tout passe par les lignes du menu, avec leurs refus
// et leurs mots. Ce qu'elles gardent est dans shvi\hnh_aides.txt, une chose par ligne. Les aides cote jeu : hnh_aides_jeu.hpp.
#pragma once
#include "hnh_fr.hpp"
#include "hnh_langue.hpp"
#include "hnh_textes.hpp"
#include "hnh_touches.hpp"
#include "trainer.hpp"

#include <algorithm>
#include <array>
#include <chrono>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <iterator>
#include <set>
#include <string>
#include <utility>
#include <vector>

#ifdef _WIN32  // les memes declarations que <windows.h>, dont ce fichier n'a pas besoin
struct HWND__;
extern "C" {
__declspec(dllimport) short __stdcall GetAsyncKeyState(int);
__declspec(dllimport) HWND__* __stdcall GetForegroundWindow();
__declspec(dllimport) unsigned long __stdcall GetWindowThreadProcessId(HWND__*, unsigned long*);
__declspec(dllimport) unsigned long __stdcall GetCurrentProcessId();
__declspec(dllimport) int __stdcall MessageBeep(unsigned);
}
#endif

namespace trainer::hnh {

// Des touches que ni le jeu, ni notre moteur (F4 a F11), ni le profil de touches n'utilisent.
struct Touche { int code; const char* fr; const char* en; };
inline constexpr Touche kTouches[] = {
    {0x71, "F2", "F2"}, {0x72, "F3", "F3"}, {0x2D, "Inser", "Insert"}, {0x2E, "Suppr", "Delete"}, {0x24, "Début", "Home"}, {0x23, "Fin", "End"},
};
inline constexpr std::size_t kNombreDeTouches = std::size(kTouches);
// « Raccourcis conseillés » : dans l'ordre des touches.
inline constexpr const char* kConseils[] = {"player.heal", "veh.neuf", "veh.appeler", "tp.retour", "veh.preferee", "tp.waypoint"};
static_assert(std::size(kConseils) == kNombreDeTouches);

inline bool Enfoncee([[maybe_unused]] int code) {
#ifdef _WIN32
    static Appuis appuis;  // un seul pour tout le menu : lire une touche efface sa trace pour les autres
    const auto t = std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::steady_clock::now().time_since_epoch()).count();
    return appuis.Enfoncee(code, static_cast<std::uint32_t>(t), [](int vk) { return static_cast<int>(GetAsyncKeyState(vk)); });
#else
    return false;
#endif
}
inline bool JeuDevant() {  // une touche tapee dans une autre fenetre n'est pas pour nous
#ifdef _WIN32
    unsigned long a = 0;
    GetWindowThreadProcessId(GetForegroundWindow(), &a);
    return a == GetCurrentProcessId();
#else
    return true;
#endif
}
inline void PetitSon([[maybe_unused]] bool oui) {  // un des sons de Windows, joue a part : rien n'attend
#ifdef _WIN32
    MessageBeep(oui ? 0x40u : 0x10u);
#endif
}

// `F` : la fenetre (hnh_fenetre.hpp). Un modele, pour etre ecrit avant elle.
template <class F>
class Aides {
public:
    explicit Aides(F& f) : f_(f) { bas_.fill(true); }
    // les essais mettent les leurs
    bool (*enfoncee)(int) = &Enfoncee;
    bool (*devant)() = &JeuDevant;
    void (*son)(bool) = &PetitSon;

    static constexpr std::size_t kFavoris = 20, kDernieres = 6;
    static constexpr std::uint32_t kAvantDeRemettre = 8000, kEntreDeux = 150, kEpreuve = 60000, kEcrire = 1500;

    void Lire(const std::string& dossier) {
        fichier_ = dossier + "hnh_aides.txt";
        std::FILE* f = std::fopen(fichier_.c_str(), "rb");
        if (!f) return;
        char l[200];
        for (int n = 0; n < 400 && std::fgets(l, sizeof(l), f); ++n) {
            char mot[16] = {}, id[64] = {};
            double v = 0;
            const int lus = std::sscanf(l, "%15s %63s %lf", mot, id, &v);
            if (lus < 2 || !std::isfinite(v)) continue;
            const std::string m = mot;
            if (m == "raccourcis") raccourcis_ = id[0] != '0';
            else if (m == "son") sonne_ = id[0] != '0';
            else if (m == "garder") garder_ = id[0] != '0';
            else if (m == "essai") suspect_ = id[0] != '0';
            else if (m == "voiture") f_.t_.aides.preferee = std::strtoull(id, nullptr, 16);
            else if (!Connue(id)) continue;
            else if (m == "favori" && favoris_.size() < kFavoris && !Dans(favoris_, id)) favoris_.emplace_back(id);
            else if (m == "recent" && dernieres_.size() < kDernieres && !Dans(dernieres_, id)) dernieres_.emplace_back(id);
            else if (m == "touche" && lus == 3) {
                for (std::size_t k = 0; k < kNombreDeTouches; ++k)
                    if (kTouches[k].code == static_cast<int>(v)) touches_[k] = id;
            } else if (m == "allume") allumees_.emplace_back(id);
            else if (m == "valeur" && lus == 3) valeurs_.emplace_back(id, v);
        }
        std::fclose(f);
        if (!suspect_) return;  // sinon le jeu s'est arrete juste apres : cette fois, rien ne se remet tout seul, et la marque s'efface
        phase_ = Finie;
        sale_ = true;
    }

    void Ouvre() {
        montrees_ = dernieres_;
        avant_ = touches_;
        entrees_.clear();  // la recherche suit ce que le menu montre : James Lee n'y est qu'avec Jason
        if (suspect_ && !dit_) {
            dit_ = true;
            f_.Dire(F::Non, Dit("Tes réglages n'ont pas été remis : la dernière fois, le jeu s'est arrêté juste après. « Remettre » les rallume.",
                                "Your settings were not put back: last time, the game stopped right after. \"Put back\" turns them on again."));
        }
    }

    // A chaque image, fenetre ouverte ou fermee.
    void Suite(std::uint32_t now) {
        f_.t_.SuivreAides();
        if (phase_ != Finie) Remettre(now);
        else if (epreuve_ && now - remisA_ >= kEpreuve) {  // une minute sans arret : ces reglages-la sont bons
            epreuve_ = false;
            Salir(now);
        }
        Raccourcis();
        if (sale_ && now - saleA_ >= kEcrire) Ecrire();
    }

    // Une partie en ligne coupe : ce qui restait a rallumer ne se rallumera pas, et le fichier garde la liste d'avant la coupure.
    void Arreter() {
        if (phase_ != Finie) change_ = false;  // rien n'etait encore remis : la liste est celle de la derniere fois
        phase_ = Finie;
        if (!epreuve_ && !sale_) return;
        epreuve_ = false;
        Ecrire();
    }
    void Reprendre() { change_ = false; }  // ce qu'une partie a coupe n'est pas un choix du joueur

    // Un ordre de la fenetre, ou une touche. Vrai : c'etait pour ici.
    bool Agir(const std::string& id) {
        const std::uint32_t now = f_.t_.Context().nowMs;
        if (id.rfind("tp.", 0) == 0 || id.rfind("teleport.", 0) == 0) f_.t_.NoterDepart(id);
        Changer(now);
        if (id == "menu.lancer") {
            if (!Lancable(trouvee_)) f_.Dire(F::Info, Dit("Choisis d'abord une ligne dans la liste.", "Pick a line in the list first."));
            else f_.Agir(trouvee_);
        } else if (id == "menu.etoile") Etoile(Rangee(trouvee_));
        else if (id.rfind("menu.plus.", 0) == 0 || id.rfind("menu.moins.", 0) == 0) Etoile(id.substr(id.find('.', 5) + 1));
        else if (id.rfind("menu.sans.", 0) == 0) Detacher(id.substr(10));
        else if (id == "menu.conseilles") Conseiller();
        else if (id == "menu.remettre") {
            if (allumees_.empty() && valeurs_.empty()) f_.Dire(F::Info, Dit("Rien n'est gardé pour l'instant.", "Nothing is kept yet."));
            else {
                Commencer(now);
                suspect_ = false;
                parMain_ = true;
                f_.Dire(F::Info, Dit("Tes réglages se remettent…", "Your settings are being put back…"));
            }
        } else {
            if (id == "menu.alloff") phase_ = Finie;  // ce qui restait a rallumer ne se rallumera pas
            Servir(id);
            return false;
        }
        return true;
    }
    bool Regler(const std::string& id, double v) {
        const std::uint32_t now = f_.t_.Context().nowMs;
        Changer(now);
        const int n = static_cast<int>(std::lround(std::clamp(v, 0.0, 10000.0)));
        const auto bascule = [&](bool& b) {
            b = n != 0;
            f_.Dire(b ? F::Bien : F::Info, f_.Nom(id) + (b ? Dit(" : activé.", ": on.") : Dit(" : désactivé.", ": off.")));
        };
        if (id == "menu.cherche") {
            const auto& l = Entrees();
            const std::size_t k = std::min(static_cast<std::size_t>(n), l.size() - 1);
            trouvee_ = l[k].first;
            avant_ = touches_;
            if (trouvee_.empty()) return true;
            f_.Dire(F::Info, l[k].second + (Lancable(trouvee_) ? Dit(" : trouvé. « Lancer » s'en sert tout de suite.", ": found. \"Run\" uses it right away.")
                                                               : Dit(" : trouvé, juste en dessous.", ": found, just below.")));
        } else if (id == "menu.touche") Attacher(trouvee_, n - 1);
        else if (id == "menu.raccourcis") bascule(raccourcis_);
        else if (id == "menu.son") bascule(sonne_);
        else if (id == "menu.garder") {
            bascule(garder_);
            suspect_ = false;  // la case, decochee ou recochee, repart de ce qui est allume maintenant
            if (garder_) f_.Dire(F::Bien, Dit("Retrouver mes réglages : activé. Ce qui est allumé est gardé.", "Keep my settings: on. What is on is kept."));
        } else {
            Servir(id);
            return false;
        }
        return true;
    }

    // Les lignes de cette page qui ne sont pas des fonctions du jeu. Faux : pas une des siennes.
    bool Ligne(std::string& out, const Fiche& x, const std::string& id) {
        const std::string aide = Dit(x.aide, x.help);
        const typename F::Bornes rien{0, 0, 0}, oui{0, 1, 1};
        const auto liste = [&](const std::vector<std::string>& noms, std::size_t k, const std::string& boutons) {
            out += F::Option(x, "c", "u", std::to_string(k), {0, static_cast<double>(noms.size() - 1), 1}, boutons, aide);
            std::vector<std::string> champs{"L", id};
            champs.insert(champs.end(), noms.begin(), noms.end());
            out += F::Ligne(champs);
        };
        if (id == "menu.cherche") {
            const auto& l = Entrees();
            std::size_t k = 0;
            for (std::size_t i = 1; i < l.size(); ++i)
                if (l[i].first == trouvee_) { k = i; break; }
            std::string boutons;
            if (k) {
                if (Lancable(trouvee_)) boutons = std::string("menu.lancer=") + Dit("Lancer", "Run") + "|";
                boutons += std::string("menu.etoile=") + (Dans(favoris_, Rangee(trouvee_)) ? Dit("Retirer des favoris", "Remove favourite") : Dit("Mettre en favori", "Add to favourites"));
            }
            std::vector<std::string> noms;
            for (const auto& e : l) noms.push_back(e.second);
            liste(noms, k, boutons);
        } else if (id == "menu.touche") {
            if (!Lancable(trouvee_)) return true;
            std::vector<std::string> noms{Dit("Aucune", "None")};
            std::size_t k = 0;
            for (std::size_t i = 0; i < kNombreDeTouches; ++i) {
                noms.emplace_back(NomDeTouche(i));
                if (touches_[i] == trouvee_) k = i + 1;
                else if (!touches_[i].empty()) noms.back() += Dit(" (remplace : ", " (replaces: ") + f_.Nom(touches_[i]) + ")";
            }
            liste(noms, k, "");
        } else if (id == "menu.preferee") {
            const std::string nom = f_.t_.NomDuModele(f_.t_.aides.preferee);
            std::string boutons;
            for (const Bouton& b : x.boutons)
                if (const Feature* g = f_.t_.Find(b.id); g && f_.Montree(*g)) boutons += (boutons.empty() ? "" : "|") + std::string(b.id) + "=" + Dit(b.fr, b.en);
            if (!boutons.empty()) out += F::Option(x, "i", f_.BoutonAlEssai(x) ? "ue" : "u", nom.empty() ? Dit("Aucun", "None") : nom, rien, boutons, aide);
        } else if (id == "menu.raccourcis") out += F::Option(x, "t", "u", raccourcis_ ? "1" : "0", oui, "", aide);
        else if (id == "menu.son") out += F::Option(x, "t", "u", sonne_ ? "1" : "0", oui, "", aide);
        else if (id == "menu.garder") out += F::Option(x, "t", "u", garder_ ? "1" : "0", oui, std::string("menu.remettre=") + Dit("Remettre", "Put back"), aide);
        else return false;
        return true;
    }

    // Un endroit garde, dit comme on le comprend : « à 340 m », « à 1,2 km ». Vide tant que le joueur n'est pas dans le monde.
    std::string Loin(const Vec3& p) const {
        const double m = static_cast<double>(f_.t_.Loin(p));
        if (m < 0) return {};
        if (m < 15) return Dit("ici", "here");
        return Dit("à ", "") + (m < 1000 ? Mesure(std::round(m / 10) * 10, 0, "m") : Mesure(m / 1000, 1, "km")) + Dit("", " away");
    }

    static bool EstLaPage(const Volet& v) { return !std::strcmp(v.id, "favoris"); }
    // La page « Favoris » : ce qui y est toujours, et ce que le joueur y met. Une ligne n'y est jamais deux fois : les fleches du clavier
    // se perdraient entre deux lignes du meme nom.
    std::string Page(const Volet& v) {
        std::set<std::string> deja;
        for (const Rayon& r : v.rayons)
            for (const Fiche& x : r.fiches) deja.insert(x.id);
        const auto copie = [&](const std::string& id, const char* bouton, const char* texte) {
            std::string s;
            const Fiche* x = f_.LaFiche(id);
            if (!x || deja.count(id)) return s;
            f_.Rangee(s, *x);
            if (!s.empty()) deja.insert(id);
            return bouton && !s.empty() ? AvecBouton(s, bouton + id, texte) : s;
        };
        const auto section = [](const char* fr, const char* en, const std::string& lignes) {
            return lignes.empty() ? lignes : F::Ligne({"S", Dit(fr, en), "0"}) + lignes;
        };
        std::string s = F::Ligne({"C", v.id, v.icone, Dit(v.fr, v.en), Dit(v.resume, v.summary)}), l;
        for (const std::string& id : favoris_) l += copie(id, "menu.moins.", Dit("Enlever", "Remove"));
        s += section("Mes favoris", "My favourites", l);
        for (const Rayon& r : v.rayons) {
            l.clear();
            const bool cherche = &r == &v.rayons.front();
            for (const Fiche& x : r.fiches) {
                f_.Rangee(l, x);
                if (!std::strcmp(x.id, "menu.cherche") && !trouvee_.empty()) {
                    const std::string id = Rangee(trouvee_);
                    if (deja.count(id))
                        l += F::Ligne({"O", "menu.trouvee", "i", "u", Dit("déjà sur cette page", "already on this page"), "0", "0", "0", "0", "", "", f_.Nom(id),
                                       Dit("Tu l'as déjà sous la main : dans tes favoris, ou plus bas sur cette page.", "You already have it at hand: in your favourites, or further down this page.")});
                    else l += copie(id, nullptr, nullptr);
                }
            }
            if (r.fiches.front().id == std::string("menu.conseilles"))
                for (std::size_t k = 0; k < kNombreDeTouches; ++k)
                    if (!touches_[k].empty())
                        l += F::Ligne({"O", "menu.touche." + std::to_string(kTouches[k].code), "i", "u", NomLong(touches_[k]), "0", "0", "0", "0", "",
                                       "menu.sans." + std::to_string(kTouches[k].code) + "=" + Dit("Enlever", "Remove"), std::string(Dit("Touche ", "Key ")) + NomDeTouche(k),
                                       Dit("Ferme le menu, puis appuie sur cette touche.", "Close the menu, then press this key.")});
            s += section(r.fr, r.en, l);
            if (!cherche) continue;
            l.clear();
            for (const std::string& id : montrees_) l += copie(id, favoris_.size() < kFavoris ? "menu.plus." : nullptr, Dit("Favori", "Favourite"));
            s += section("Dernières utilisées", "Recently used", l);
        }
        return s;
    }

private:
    enum Phase { Attend, EnTrain, Finie };

    static bool Dans(const std::vector<std::string>& l, const std::string& id) { return std::find(l.begin(), l.end(), id) != l.end(); }
    static const char* NomDeTouche(std::size_t k) { return Dit(kTouches[k].fr, kTouches[k].en); }
    // Une ligne ou un bouton du menu. « Tout éteindre » est la seule ligne du menu lui-meme qu'on peut chercher, ou lancer d'une touche.
    bool Connue(const std::string& id) const { return id == "menu.alloff" || (id.rfind("menu.", 0) != 0 && (f_.fiches_.count(id) || f_.boutons_.count(id))); }
    // La ligne qui porte ce bouton ; la ligne elle-meme sinon.
    std::string Rangee(const std::string& id) const {
        if (f_.fiches_.count(id)) return id;
        const auto it = f_.boutons_.find(id);
        return it == f_.boutons_.end() ? std::string() : it->second.first->id;
    }
    // « Santé : Soigner » : un bouton ne se comprend qu'avec le nom de sa ligne.
    std::string NomLong(const std::string& id) const {
        const std::string r = Rangee(id);
        return r.empty() || r == id ? f_.Nom(id) : f_.Nom(r) + Dit(" : ", ": ") + f_.Nom(id);
    }
    bool Lancable(const std::string& id) const {
        if (id == "menu.alloff") return true;
        const Feature* f = f_.t_.Find(id);
        return f && (f->kind == Kind::Action || f->kind == Kind::Toggle);
    }
    static std::string AvecBouton(const std::string& rangee, const std::string& id, const char* texte) {
        const std::size_t fin = rangee.find('\n');
        std::size_t de = 0;
        for (int k = 0; k < 10; ++k) de = rangee.find('\t', de) + 1;
        const std::size_t a = rangee.find('\t', de);
        const std::string boutons = rangee.substr(de, a - de);
        if (a > fin || std::count(boutons.begin(), boutons.end(), '=') >= 3) return rangee;
        return rangee.substr(0, a) + (boutons.empty() ? "" : "|") + id + "=" + texte + rangee.substr(a);
    }

    // Tout ce qui se cherche : chaque ligne du menu, et chaque bouton avec le nom de sa ligne.
    const std::vector<std::pair<std::string, std::string>>& Entrees() {
        const bool essais = f_.t_.settings.allowExperimental;
        if (!entrees_.empty() && en_ == anglais && essais_ == essais) return entrees_;
        en_ = anglais;
        essais_ = essais;
        entrees_.assign(1, {"", Dit("Tape ta recherche", "Type to search")});
        const auto montree = [&](const std::string& id) {
            const Feature* g = f_.t_.Find(id);
            return g && !g->cachee && f_.Montree(*g);
        };
        for (const Volet& v : LesVolets())
            for (const Rayon& r : v.rayons)
                for (const Fiche& x : r.fiches) {
                    if (std::string(x.id) == "menu.alloff" || montree(x.id)) entrees_.emplace_back(x.id, Dit(x.fr, x.en));
                    for (const Bouton& b : x.boutons)
                        if (montree(b.id)) entrees_.emplace_back(b.id, std::string(Dit(x.fr, x.en)) + Dit(" : ", ": ") + Dit(b.fr, b.en));
                }
        return entrees_;
    }

    void Etoile(const std::string& id) {
        if (id.empty() || !Connue(id)) return f_.Dire(F::Info, Dit("Choisis d'abord une ligne dans la liste.", "Pick a line in the list first."));
        if (const auto it = std::find(favoris_.begin(), favoris_.end(), id); it != favoris_.end()) {
            favoris_.erase(it);
            return f_.Dire(F::Info, f_.Nom(id) + Dit(" : enlevé des favoris.", ": removed from your favourites."));
        }
        if (favoris_.size() >= kFavoris) return f_.Dire(F::Non, Dit("Tu as déjà vingt favoris : enlèves-en un d'abord.", "You already have twenty favourites: remove one first."));
        favoris_.push_back(id);
        f_.Dire(F::Bien, f_.Nom(id) + Dit(" : en haut de la page « Favoris ».", ": at the top of the \"Favourites\" page."));
    }
    void Attacher(const std::string& id, int k) {
        if (!Lancable(id)) return f_.Dire(F::Info, Dit("Choisis d'abord une ligne dans la liste.", "Pick a line in the list first."));
        touches_ = avant_;  // les fleches passent d'une touche a l'autre : celles qu'on ne fait que traverser gardent leur ligne
        for (std::string& t : touches_)
            if (t == id) t.clear();
        if (k < 0 || k >= static_cast<int>(kNombreDeTouches)) return f_.Dire(F::Info, f_.Nom(id) + Dit(" : plus de touche.", ": no key any more."));
        touches_[static_cast<std::size_t>(k)] = id;
        raccourcis_ = true;
        f_.Dire(F::Bien, std::string(NomDeTouche(static_cast<std::size_t>(k))) + Dit(" : ", ": ") + NomLong(id) + Dit(". Ferme le menu pour t'en servir.", ". Close the menu to use it."));
    }
    void Detacher(const std::string& code) {
        for (std::size_t k = 0; k < kNombreDeTouches; ++k)
            if (std::to_string(kTouches[k].code) == code) {
                touches_[k].clear();
                avant_ = touches_;
                return f_.Dire(F::Info, std::string(NomDeTouche(k)) + Dit(" : ne fait plus rien.", ": does nothing any more."));
            }
    }
    void Conseiller() {  // celles que le joueur a choisies restent
        int n = 0;
        for (std::size_t k = 0; k < kNombreDeTouches; ++k)
            if (touches_[k].empty() && std::find(touches_.begin(), touches_.end(), kConseils[k]) == touches_.end()) touches_[k] = kConseils[k], ++n;
        raccourcis_ = true;
        avant_ = touches_;
        f_.Dire(n ? F::Bien : F::Info, n ? Dit("Touches prêtes : la liste est juste en dessous. Ferme le menu pour t'en servir.", "Keys ready: the list is just below. Close the menu to use them.")
                                         : Dit("Toutes les touches ont déjà un rôle.", "Every key already does something."));
    }
    // Ce qui vient de servir. La liste a l'ecran ne bouge pas sous la souris : elle se remet en ordre a la prochaine ouverture, sauf si
    // la ligne n'y etait pas (elle a servi sur une autre page).
    void Servir(const std::string& id) {
        const std::string r = Rangee(id);
        if (parTouche_ || r.empty() || r.rfind("menu.", 0) == 0) return;
        const auto enTete = [&](std::vector<std::string>& l) {
            l.erase(std::remove(l.begin(), l.end(), r), l.end());
            l.insert(l.begin(), r);
            if (l.size() > kDernieres) l.pop_back();
        };
        enTete(dernieres_);
        if (!Dans(montrees_, r)) enTete(montrees_);
    }

    // Une touche appuyee, fenetre fermee, le jeu devant, ni chargement ni cinematique : sa ligne fait ce qu'elle ferait d'un clic.
    void Raccourcis() {
        if (!raccourcis_ || f_.ouverte_) {
            bas_.fill(true);
            return;
        }
        for (std::size_t k = 0; k < kNombreDeTouches; ++k) {
            if (touches_[k].empty()) continue;
            const bool avant = std::exchange(bas_[k], enfoncee(kTouches[k].code));
            if (avant || !bas_[k] || !devant() || !f_.t_.Tranquille()) continue;
            const std::uint32_t dits = f_.message_, avis = f_.t_.Notices();
            parTouche_ = true;
            f_.Agir(touches_[k]);
            parTouche_ = false;
            // la ligne a parle elle-meme : la fenetre ne le lira que juste apres
            const bool refus = f_.message_ != dits ? f_.ton_ == F::Non : f_.t_.Notices() != avis && F::Mauvais(anglais ? f_.t_.Notice() : Fr(f_.t_.Notice()));
            if (sonne_) son(!refus);
        }
    }

    // ------------------------------------------------------------ d'une partie a l'autre
    // Ces pages-la seulement : l'heure, le temps qu'il fait, les apparitions et l'allure repartent comme le jeu les veut.
    static bool PageGardee(const char* id) {
        for (const char* p : {"joueur", "police", "armes", "vehicules"})
            if (!std::strcmp(id, p)) return true;
        return false;
    }
    // Ce qu'on ne veut pas retrouver sans l'avoir demande : ne plus pouvoir bouger, traverser le sol, un vehicule qui ne roule plus, disparaitre.
    static bool Jamais(const std::string& id) {
        for (const char* non : {"tp.noclip", "player.freeze", "player.nocollision", "player.nogravity", "player.entitygravity", "player.autowalk", "player.abilityoff",
                                "veh.engine", "veh.handbrake", "veh.burnout", "veh.nogravity", "veh.alarm", "veh.hazards", "look.james", "player.invisible", "veh.invisible"})
            if (id == non) return true;
        return false;
    }
    void Noter() {
        allumees_.clear();
        valeurs_.clear();
        for (const Volet& v : LesVolets()) {
            if (!PageGardee(v.id)) continue;
            for (const Rayon& r : v.rayons)
                for (const Fiche& x : r.fiches) {
                    const Feature* g = f_.t_.Find(x.id);
                    if (!g || g->blocked || g->mirror || g->accordee || Jamais(x.id)) continue;
                    if (g->kind == Kind::Toggle && g->on && !g->duLauncher) allumees_.emplace_back(x.id);
                    else if ((g->kind == Kind::Int || g->kind == Kind::Float) && (x.lien[0] || (x.neutre && !x.vehicule)) && !F::Neutre(*g))
                        valeurs_.emplace_back(x.id, g->kind == Kind::Float ? static_cast<double>(g->f) : g->i);
                }
        }
    }
    void Commencer(std::uint32_t now) {
        rang_ = 0;
        remis_ = 0;
        phase_ = EnTrain;
        epreuve_ = true;
        remisA_ = now;
        Ecrire();  // la marque, avant le premier reglage
    }
    // Huit secondes apres l'entree dans le monde (le launcher a deja allume ce qui est coche sur sa page), un reglage a la fois. Avant de
    // commencer, une marque dans le fichier : si le jeu s'arrete dans la minute, le prochain lancement ne remet rien tout seul.
    void Remettre(std::uint32_t now) {
        if (!Valid(f_.t_.Context().ped)) {
            depuis_ = 0;
            return;
        }
        if (phase_ == Attend) {
            if (!garder_ || (allumees_.empty() && valeurs_.empty())) {
                phase_ = Finie;
                return;
            }
            if (!depuis_) depuis_ = vueA_ = now ? now : 1;
            if (now - depuis_ < kAvantDeRemettre || now - vueA_ < 500) return;
            vueA_ = now;
            if (!f_.t_.Tranquille()) return;
            Commencer(now);
            return;
        }
        if (now - poseA_ < kEntreDeux) return;
        poseA_ = now;
        if (!f_.t_.Tranquille()) return;
        while (rang_ < valeurs_.size() + allumees_.size()) {
            const std::size_t k = rang_++;
            if (k < valeurs_.size() ? RemettreValeur(valeurs_[k]) : Rallumer(allumees_[k - valeurs_.size()])) {
                ++remis_;
                return;  // un a la fois
            }
        }
        phase_ = Finie;
        remisA_ = now;
        if (remis_ || parMain_)
            f_.Dire(F::Info, remis_ ? Dit("Réglages de la dernière fois remis : ", "Settings from last time put back: ") + std::to_string(remis_) + "."
                                    : std::string(Dit("Tes réglages étaient déjà en place.", "Your settings were already in place.")));
        parMain_ = false;
        if (change_) Salir(now);
    }
    bool RemettreValeur(const std::pair<std::string, double>& p) {
        Feature* g = f_.t_.Find(p.first);
        const Fiche* x = f_.LaFiche(p.first);
        if (!g || !x || (g->kind != Kind::Int && g->kind != Kind::Float) || g->change || !F::Neutre(*g) || !f_.t_.Usable(*g) || !Trainer::Fixer(*g, p.second)) return false;
        if (g->garde) return f_.t_.Garder(*g);    // la force des degats : sa case ne relit pas la ligne, il faut la lui donner
        return x->lien[0] || f_.t_.Activate(*g);  // une valeur liee sert quand son interrupteur s'allume, juste apres
    }
    bool Rallumer(const std::string& id) {
        Feature* g = f_.t_.Find(id);
        if (!g || g->kind != Kind::Toggle || g->on || g->mirror || g->blocked || Jamais(id) || !f_.t_.Usable(*g)) return false;
        f_.t_.Set(id, true);
        return g->on;
    }

    void Changer(std::uint32_t now) {
        change_ = true;
        Salir(now);
    }
    void Salir(std::uint32_t now) {
        sale_ = true;
        saleA_ = now;
    }
    void Ecrire() {
        sale_ = false;
        if (phase_ == Finie && change_ && !suspect_) {  // avant, la liste est encore celle de la derniere fois ; apres un arret, elle attend « Remettre »
            Noter();
            change_ = false;
        }
        std::string s = std::string("raccourcis ") + (raccourcis_ ? "1" : "0") + "\nson " + (sonne_ ? "1" : "0") + "\ngarder " + (garder_ ? "1" : "0") + "\nessai " + (epreuve_ || suspect_ ? "1" : "0") + "\n";
        char b[96];
        if (f_.t_.aides.preferee) {
            std::snprintf(b, sizeof(b), "voiture %llx\n", static_cast<unsigned long long>(f_.t_.aides.preferee));
            s += b;
        }
        for (const std::string& id : favoris_) s += "favori " + id + "\n";
        for (const std::string& id : dernieres_) s += "recent " + id + "\n";
        for (std::size_t k = 0; k < kNombreDeTouches; ++k)
            if (!touches_[k].empty()) s += "touche " + touches_[k] + " " + std::to_string(kTouches[k].code) + "\n";
        for (const std::string& id : allumees_) s += "allume " + id + "\n";
        for (const auto& [id, v] : valeurs_) {
            std::snprintf(b, sizeof(b), " %.4f\n", v);
            s += "valeur " + id + b;
        }
        if (fichier_.empty() || s == ecrit_) return;
        std::FILE* f = std::fopen(fichier_.c_str(), "wb");
        if (!f) return;
        std::fwrite(s.data(), 1, s.size(), f);
        std::fclose(f);
        ecrit_ = std::move(s);
    }

    F& f_;
    std::string fichier_, ecrit_;
    std::vector<std::string> favoris_, dernieres_, montrees_;  // des lignes ; `montrees_` : les dernieres, dans l'ordre a l'ecran
    std::array<std::string, kNombreDeTouches> touches_{}, avant_{};  // la ligne ou le bouton de chaque touche ; et avant d'en choisir une
    std::array<bool, kNombreDeTouches> bas_{};
    std::vector<std::string> allumees_;                        // ce qui se rallume au prochain lancement
    std::vector<std::pair<std::string, double>> valeurs_;
    std::vector<std::pair<std::string, std::string>> entrees_;
    std::string trouvee_;
    bool en_ = false, essais_ = false;
    bool raccourcis_ = true, sonne_ = true, garder_ = true;
    bool suspect_ = false, dit_ = false, epreuve_ = false, parTouche_ = false, parMain_ = false;
    bool sale_ = false, change_ = false;
    Phase phase_ = Attend;
    std::size_t rang_ = 0;
    int remis_ = 0;
    std::uint32_t saleA_ = 0, depuis_ = 0, vueA_ = 0, poseA_ = 0, remisA_ = 0;
};

}  // namespace trainer::hnh
