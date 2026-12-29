// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : la fenetre du menu, cote menu. Rien ne se dessine ici : le menu dit a notre moteur ce qu'il y a a montrer, et fait ce que
// la fenetre lui demande. Du texte dans les deux sens, une ligne par chose, des champs separes par une tabulation. L'autre bout :
// crates/larp-gpu/src/overlay/hnh_fenetre/modele.rs.
//   V  forme (2)  langue  taille  opacite  dernier ordre fait  dans la partie
//   C  page  dessin  nom  resume
//   S  section  avancee
//   O  option  genre (b bouton, t oui/non, n nombre, c choix, i a lire)  drapeaux (u utilisable, d direct, s sans curseur,
//      e a l'essai, r refusee)  valeur  min  max  pas  decimales  unite  boutons (id=texte|...)  nom  aide
//   L  option  choix  choix  ...
//   M  numero  ton (ok, non, info)  texte
//   X  ligne d'etat
//   B  seul : rien de neuf, le menu est vivant
// Les ordres : « numero  ouvre », « numero  ferme », « numero  agir  option », « numero  regler  option  valeur ».
#pragma once
#include "hnh_langue.hpp"
#include "hnh_noms.hpp"
#include "hnh_textes.hpp"
#include "trainer.hpp"

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <string>
#include <string_view>
#include <unordered_map>
#include <utility>
#include <vector>

namespace trainer::hnh {

struct Ordre {
    enum Verbe { Ouvre, Ferme, Agir, Regler };
    std::uint32_t numero = 0;
    Verbe verbe = Ferme;
    std::string option;
    double valeur = 0;
};

// Faux : ce n'est pas un ordre.
inline bool LireOrdre(std::string_view texte, Ordre& o) {
    std::vector<std::string> c(1);
    for (char l : texte) {
        if (l == '\t') c.emplace_back();
        else c.back() += l;
    }
    if (c.size() < 2 || c[0].empty() || c[0].size() > 10 || c[0].find_first_not_of("0123456789") != std::string::npos) return false;
    o.numero = static_cast<std::uint32_t>(std::strtoull(c[0].c_str(), nullptr, 10));
    if (c[1] == "ouvre" && c.size() == 2) { o.verbe = Ordre::Ouvre; return true; }
    if (c[1] == "ferme" && c.size() == 2) { o.verbe = Ordre::Ferme; return true; }
    if (c.size() < 3 || c[2].empty()) return false;
    o.option = c[2];
    if (c[1] == "agir" && c.size() == 3) { o.verbe = Ordre::Agir; return true; }
    if (c[1] != "regler" || c.size() != 4 || c[3].empty()) return false;
    o.verbe = Ordre::Regler;
    char* fin = nullptr;
    o.valeur = std::strtod(c[3].c_str(), &fin);
    return fin && !*fin;
}

inline std::string SansTabulation(std::string s) {
    for (char& c : s)
        if (static_cast<unsigned char>(c) < 0x20) c = ' ';
    return s;
}


class Fenetre {
public:
    explicit Fenetre(Trainer& t) : t_(t) {
        for (const Volet& v : LesVolets())
            for (const Rayon& r : v.rayons)
                for (const Fiche& x : r.fiches) {
                    fiches_.emplace(x.id, &x);
                    for (const Bouton& b : x.boutons) boutons_.emplace(b.id, std::make_pair(&x, &b));
                }
    }

    // Le dossier shvi : la langue, les reglages du menu, les positions gardees. Les options a l'essai sont permises (elles le
    // disent sur leur ligne) tant que le joueur ne les cache pas.
    void Dossier(const std::string& dossier) {
        dossier_ = dossier;
        t_.settings.allowExperimental = true;
        std::vector<std::string> lignes;
        Lire("hnh_menu.txt", lignes);
        for (const std::string& l : lignes) {
            char cle[32] = {};
            int v = 0;
            if (std::sscanf(l.c_str(), "%31s %d", cle, &v) != 2) continue;
            const std::string c = cle;
            if (c == "taille") taille_ = std::clamp(v, 70, 150);
            else if (c == "opacite") opacite_ = std::clamp(v, 40, 100);
            else if (c == "etat") etat_ = v != 0;
            else if (c == "essais") t_.settings.allowExperimental = v != 0;
            else if (c == "rythme") t_.settings.reapplyMs = std::clamp(v, 250, 5000);
        }
        LireLangue();
        t_.SetSlotFile(dossier_ + "hnh_positions.txt");
        avis_ = t_.Notices();
    }

    bool Ouverte() const { return ouverte_; }

    // Fait un ordre de la fenetre. Rien de ce qu'il dit n'est cru : une option inconnue est laissee, une valeur est bornee.
    void Faire(const Ordre& o) {
        fait_ = o.numero;
        switch (o.verbe) {
        case Ordre::Ouvre:
            ouverte_ = true;
            LireLangue();
            t_.ReadValues();
            break;
        case Ordre::Ferme: ouverte_ = false; break;
        case Ordre::Agir: Agir(o.option); break;
        case Ordre::Regler: Regler(o.option, o.valeur); break;
        }
    }

    // A chaque image. Rend ce qu'il faut envoyer au moteur, ou rien.
    std::string Suite(std::uint32_t now) {
        if (ouverte_ && now - lu_ >= 250) {
            lu_ = now;
            t_.ReadValues();
        }
        if (t_.Notices() != avis_) {  // le menu a parle : la raison d'un refus, ou un resultat qui arrive plus tard
            avis_ = t_.Notices();
            const std::string m = anglais ? t_.Notice() : Fr(t_.Notice());
            const auto dit = [&m](const char* mot) { return m.find(mot) != std::string::npos; };
            Dire(dit("dépouille-la") || dit("rob them") ? Info : Mauvais(m) ? Non : dit("…") ? Info : Bien, m);  // un don rattrape n'est pas un echec
        }
        for (const std::string& id : t_.TakeGivenUp()) Dire(Non, Nom(id) + Dit(" : le jeu refuse, c'est éteint.", ": the game refuses, it is off."));
        if (sale_) {
            if (!saleDepuis_) saleDepuis_ = now ? now : 1;
            if (now - saleDepuis_ >= 1000) EcrireReglages();
        }

        const bool presse = !construit_ || fait_ != faitEnvoye_ || message_ != messageEnvoye_;
        if (fait_ != faitEnvoye_) ordre_ = now;
        if (!presse && now - construit_ < (!ouverte_ ? 1000u : now - ordre_ < 1000 ? 100u : 250u)) return {};
        construit_ = now ? now : 1;
        if (presse || ouverte_) {
            std::string texte = Modele();
            faitEnvoye_ = fait_;
            messageEnvoye_ = message_;
            if (texte != dernier_) {
                dernier_ = std::move(texte);
                envoye_ = now;
                return dernier_;
            }
        }
        if (now - envoye_ < (ouverte_ ? 250u : 1000u)) return {};
        envoye_ = now;
        return "B\n";
    }

    // Tout ce qu'il y a a montrer.
    std::string Modele() {
        std::string s = Ligne({"V", "2", Dit("fr", "en"), std::to_string(taille_), std::to_string(opacite_), std::to_string(fait_),
                               Valid(t_.Context().ped) ? "1" : "0"});
        for (const Volet& v : LesVolets()) {
            std::string page;
            for (const Rayon& r : v.rayons) {
                std::string rayon;
                for (const Fiche& x : r.fiches) Rangee(rayon, x);
                if (!rayon.empty()) page += Ligne({"S", Dit(r.fr, r.en), r.avance ? "1" : "0"}) + rayon;
            }
            if (!page.empty()) s += Ligne({"C", v.id, v.icone, Dit(v.fr, v.en), Dit(v.resume, v.summary)}) + page;
        }
        if (message_) s += Ligne({"M", std::to_string(message_), ton_ == Bien ? "ok" : ton_ == Non ? "non" : "info", texte_});
        if (etat_ && !t_.Place().empty()) {
            std::string ici = t_.Place().substr(0, t_.Place().find("  [vehicle]"));
            if (const std::size_t k = ici.find("  H "); k != std::string::npos) ici.replace(k, 4, Dit("  cap ", "  heading "));
            s += Ligne({"X", ici});
        }
        return s;
    }

private:
    enum Ton { Bien, Non, Info };
    struct Bornes { double min, max, pas; };
    struct Liste {
        std::vector<std::string> choix, noms;
        bool en = false;
    };

    static std::string Ligne(const std::vector<std::string>& champs) {
        std::string s;
        for (std::size_t k = 0; k < champs.size(); ++k) s += (k ? "\t" : "") + SansTabulation(champs[k]);
        return s + "\n";
    }
    static std::string Brut(double v) {  // pour l'autre bout : un point, rien de trop
        char b[400];
        std::snprintf(b, sizeof(b), "%.4f", v);
        std::string s = b;
        while (s.back() == '0') s.pop_back();
        if (s.back() == '.') s.pop_back();
        return s == "-0" ? "0" : s;
    }
    bool Lire(const char* nom, std::vector<std::string>& lignes) const {
        std::FILE* f = std::fopen((dossier_ + nom).c_str(), "rb");
        if (!f) return false;
        char b[256];
        while (lignes.size() < 64 && std::fgets(b, sizeof(b), f)) lignes.emplace_back(b);
        std::fclose(f);
        return true;
    }
    void LireLangue() {
        std::vector<std::string> l;
        Lire("hnh_langue.txt", l);
        t_.SetEnglish(!l.empty() && l[0].rfind("en", 0) == 0);
    }
    void EcrireReglages() {
        sale_ = false;
        saleDepuis_ = 0;
        std::FILE* f = std::fopen((dossier_ + "hnh_menu.txt").c_str(), "wb");
        if (!f) return;
        std::fprintf(f, "taille %d\nopacite %d\netat %d\nessais %d\nrythme %d\n", taille_, opacite_, etat_ ? 1 : 0, t_.settings.allowExperimental ? 1 : 0,
                     t_.settings.reapplyMs);
        std::fclose(f);
    }

    const Fiche* LaFiche(const std::string& id) const {
        const auto it = fiches_.find(id);
        return it == fiches_.end() ? nullptr : it->second;
    }
    // Le nom que le joueur a sous les yeux : celui de la rangee, ou du bouton pose dessus.
    std::string Nom(const std::string& id) const {
        if (const Fiche* x = LaFiche(id)) return Dit(x->fr, x->en);
        const auto it = boutons_.find(id);
        return it == boutons_.end() ? id : Dit(it->second.second->fr, it->second.second->en);
    }
    void Dire(Ton ton, std::string texte) {
        ++message_;
        ton_ = ton;
        // Au journal, pour savoir apres une partie ce qui a servi. Une glissiere qu'on tire n'y ecrit qu'une fois par seconde.
        const std::uint32_t t = t_.Context().nowMs;
        std::string sujet = texte.substr(0, texte.find(" : "));
        if (ton == Non || sujet != sujet_ || t - sujetA_ > 1000) {
            sujet_ = std::move(sujet);
            sujetA_ = t;
            Trainer::Log("trainer: fenetre : " + texte);
        }
        texte_ = std::move(texte);
    }
    // Un refus, ou quelque chose qui manque : la fenetre le montre autrement. Les messages du menu ne portent pas de ton.
    static bool Mauvais(const std::string& m) {
        for (const char* mot : {"refus", "n'a pas", "ne l'a pas", "n'est pas", "pas pu", "pas encore", "ne veut pas", "n'en veut", "connaît pas", "ne confirme pas", "ne se donne pas",
                                "pas de ", "plus de place", "d'abord", "rien ", "Aucun", "Personne à", "Pas de ", "personne à côté", "est libre", "te prête un autre sac",
                                "n'a pris que", "n'a enlevé que", "not ", "no ", "first", "nothing", "nobody", "Nobody", "No vehicle", "No free", "No object", "No set", "empty", "knows none", "lends you another bag",
                                "only took", "only removed"})
            if (m.find(mot) != std::string::npos) return true;
        return false;
    }

    static bool Essai(const Feature& f) { return f.experimental || f.fresh; }
    bool Coupee(const Feature& f) const { return f.blocked && !t_.settings.runBlocked; }
    bool Montree(const Feature& f) const { return t_.settings.allowExperimental || !Essai(f); }
    // Un bouton pose sur la rangee qui se montre, et qui est a l'essai : la rangee entiere le dit. « Montant » n'est qu'un nombre, mais
    // « Donner » n'a jamais servi en jeu.
    bool BoutonAlEssai(const Fiche& x) const {
        return std::any_of(x.boutons.begin(), x.boutons.end(), [&](const Bouton& b) { const Feature* g = t_.Find(b.id); return g && Essai(*g) && Montree(*g); });
    }
    // Une fonction du jeu dont aucune partie notee n'a montre l'effet. Elles sont nombreuses : l'aide du bas le dit ; la ligne garde sa marque
    // pour les nouveautes.
    static bool SansPreuve(const Feature& f) { return !f.needs.empty() && !f.checked && !Essai(f) && f.weakest != Conf::Verified; }
    // Une rangee qui n'appelle rien elle-meme ne sert plus quand tous ses boutons sont caches.
    bool SansObjet(const Feature& f, const Fiche& x) const {
        return f.needs.empty() && !x.verbe[0] && !x.boutons.empty() &&
               std::none_of(x.boutons.begin(), x.boutons.end(), [&](const Bouton& b) { const Feature* g = t_.Find(b.id); return !g || Montree(*g); });
    }
    static bool Neutre(const Feature& f) { return f.kind == Kind::Float ? std::fabs(f.f - f.f0) < 0.001f : f.i == f.i0; }
    // Un vehicule est-il necessaire ? Ces deux boutons sont poses sur une rangee qui, elle, n'en demande pas toujours.
    bool AuVolant(const std::string& id) const {
        const Fiche* x = LaFiche(id);
        return x ? x->vehicule : id == "veh.boost" || id == "veh.stop";
    }

    // --------------------------------------------------------------- montrer
    static double Montre(const Feature& f, const Fiche& x) {
        return static_cast<double>(f.kind == Kind::Float ? f.f : static_cast<float>(f.i)) * static_cast<double>(x.facteur);
    }
    static Bornes LesBornes(const Feature& f, const Fiche& x) {
        if (x.min != 0 || x.max != 0 || x.pas != 0) return {x.min, x.max, x.pas};
        const double k = static_cast<double>(x.facteur);
        if (f.kind == Kind::Float) return {static_cast<double>(f.fmin) * k, static_cast<double>(f.fmax) * k, static_cast<double>(f.fstep) * k};
        return {f.imin * k, f.imax * k, f.istep * k};
    }
    const Liste& LaListe(const Feature& f) {
        Liste& l = listes_[f.id];
        if (f.id == "tp.slot") {  // les endroits gardes
            l.noms.clear();
            for (int k = 0; k < Trainer::kSlots; ++k) {  // « n° 3 : X 1234, Y -56 », ou « n° 3 : libre »
                char ou[64];
                if (const Vec3* p = t_.SlotAt(k))
                    std::snprintf(ou, sizeof(ou), "X %.0f, Y %.0f", std::round(static_cast<double>(p->x)) + 0.0, std::round(static_cast<double>(p->y)) + 0.0);
                else
                    std::snprintf(ou, sizeof(ou), "%s", Dit("libre", "empty"));
                l.noms.push_back(Dit("n° ", "No. ") + std::to_string(k + 1) + Dit(" : ", ": ") + ou);
            }
            return l;
        }
        if (l.noms.empty() || l.en != anglais || l.choix != f.options) {
            l.choix = f.options;
            l.en = anglais;
            l.noms = NomsDesChoix(f.id, f.options);
            if (l.noms.empty()) l.noms.emplace_back(Dit("(liste vide)", "(empty list)"));
        }
        return l;
    }
    std::string Ecrit(const Feature& f, const Fiche& x) {
        if (f.kind == Kind::Choice || f.id == "tp.slot") {
            const Liste& l = LaListe(f);
            const std::size_t k = static_cast<std::size_t>(std::max(0, f.id == "tp.slot" ? f.i - 1 : f.i));
            return k < l.noms.size() ? l.noms[k] : std::string();
        }
        return Mesure(Montre(f, x), x.decimales, x.unite);
    }

    static std::string Option(const Fiche& x, const char* genre, const std::string& drapeaux, const std::string& valeur, const Bornes& b, const std::string& boutons,
                              const std::string& aide) {
        return Ligne({"O", x.id, genre, drapeaux, valeur, Brut(b.min), Brut(b.max), Brut(b.pas), std::to_string(x.decimales), x.unite, boutons, Dit(x.fr, x.en), aide});
    }

    void Rangee(std::string& out, const Fiche& x) {
        const std::string id = x.id;
        if (id.rfind("menu.", 0) == 0) return RangeeDuMenu(out, x, id);
        const Feature* f = t_.Find(id);
        if (!f || f->cachee || !Montree(*f) || SansObjet(*f, x)) return;
        const bool utile = t_.Usable(*f);
        std::string drapeaux = "u";  // jamais grise sans un mot : meme absente, la toucher dit pourquoi
        if (x.direct) drapeaux += 'd';
        if (x.sansCurseur) drapeaux += 's';
        if (Essai(*f) || BoutonAlEssai(x)) drapeaux += 'e';
        if (f->refused || !utile) drapeaux += 'r';
        std::string boutons;
        const auto bouton = [&](const char* quoi, const char* texte) { boutons += (boutons.empty() ? "" : "|") + std::string(quoi) + "=" + texte; };
        if (f->kind == Kind::Choice && x.verbe[0]) bouton(x.id, Dit(x.verbe, x.verb));
        for (const Bouton& b : x.boutons)
            if (const Feature* g = t_.Find(b.id); g && Montree(*g)) bouton(b.id, Dit(b.fr, b.en));
        std::string aide = !f->available && !Coupee(*f) ? Dit("Absent de cette version du jeu : rien à faire de ton côté.", "Not in this version of the game: nothing to do on your side.") : Dit(x.aide, x.help);
        if (utile && drapeaux.find('e') == std::string::npos &&
            (SansPreuve(*f) || std::any_of(x.boutons.begin(), x.boutons.end(), [&](const Bouton& b) { const Feature* g = t_.Find(b.id); return g && SansPreuve(*g); })))
            aide += Dit(" À l'essai.", " Still being tested.");
        const Bornes b = LesBornes(*f, x);
        if (id == "money.show" && f->i >= 0) out += Option(x, "i", drapeaux, Ecrit(*f, x), {0, 0, 0}, boutons, aide);  // la somme, deja lue
        else if (f->kind == Kind::Action) out += Option(x, "b", drapeaux, Dit(x.verbe, x.verb), {0, 0, 0}, boutons, aide);
        else if (f->kind == Kind::Toggle) out += Option(x, "t", drapeaux, f->on ? "1" : "0", {0, 1, 1}, boutons, aide);
        else if (f->kind == Kind::Choice || id == "tp.slot") {
            const Liste& l = LaListe(*f);
            const int dernier = static_cast<int>(l.noms.size()) - 1;
            out += Option(x, "c", drapeaux, std::to_string(std::clamp(id == "tp.slot" ? f->i - 1 : f->i, 0, dernier)), {0, static_cast<double>(dernier), 1}, boutons, aide);
            std::vector<std::string> champs{"L", id};
            champs.insert(champs.end(), l.noms.begin(), l.noms.end());
            out += Ligne(champs);
        } else out += Option(x, "n", drapeaux, Brut(std::clamp(Montre(*f, x), b.min, std::max(b.min, b.max))), b, boutons, aide);
    }

    void RangeeDuMenu(std::string& out, const Fiche& x, const std::string& id) {
        const auto nombre = [&](int v) { out += Option(x, "n", x.direct ? "ud" : "u", std::to_string(v), {x.min, x.max, x.pas}, "", Dit(x.aide, x.help)); };
        const auto bascule = [&](bool on) { out += Option(x, "t", "u", on ? "1" : "0", {0, 1, 1}, "", Dit(x.aide, x.help)); };
        if (id == "menu.taille") nombre(taille_);
        else if (id == "menu.opacite") nombre(opacite_);
        else if (id == "menu.rythme") nombre(t_.settings.reapplyMs);
        else if (id == "menu.etat") bascule(etat_);
        else if (id == "menu.essais") bascule(t_.settings.allowExperimental);
        else out += Option(x, "b", "u", Dit(x.verbe, x.verb), {0, 0, 0}, "", Dit(x.aide, x.help));
    }

    // --------------------------------------------------------------- faire
    void Inconnue(const std::string& id) {
        if (inconnues_++ < 8) Trainer::Log("trainer: fenetre : option inconnue « " + SansTabulation(id.substr(0, 64)) + " »");
    }
    // Peut-on la faire maintenant ? Sinon, dit pourquoi. Eteindre une option de vehicule se fait aussi a pied : c'est pour le dernier pris.
    bool Prete(const Feature& f, const std::string& id, bool eteindre = false) {
        const char* non = nullptr;
        if (Coupee(f)) non = Dit(" : coupé, ça fait planter le jeu.", ": turned off, it crashes the game.");
        else if (!f.available) non = Dit(" : absent de cette version du jeu.", ": not in this version of the game.");
        else if (!t_.Usable(f)) non = Dit(" : à permettre dans les réglages.", ": allow it in the settings first.");
        if (non) Dire(Non, Nom(id) + non);
        else if (!Valid(t_.Context().ped))
            Dire(Non, Nom(id) + Dit(" : ça ne marche qu'une fois dans le monde. Attends d'y être, puis recommence.", ": this only works once you are in the world. Wait until you are there, then try again."));
        else if (AuVolant(id) && !t_.Context().inVehicle && !eteindre) Dire(Non, Dit("Monte d'abord dans un véhicule.", "Get in a vehicle first."));
        else return true;
        return false;
    }
    void Refuse(const std::string& id) { Dire(Non, Nom(id) + Dit(" : le jeu a refusé. Réessaie dans un instant.", ": the game refused. Try again in a moment.")); }

    void Agir(const std::string& id) {
        if (id == "menu.alloff") return ToutEteindre();
        if (id == "menu.fonctions") {
            t_.LogAvailability();
            return Dire(Bien, Nom(id) + Dit(" : c'est fait.", ": done."));
        }
        Feature* f = t_.Find(id);
        if (!f || (!LaFiche(id) && !boutons_.count(id))) return Inconnue(id);
        if (f->kind == Kind::Toggle) return Regler(id, f->on ? 0 : 1);
        if (!Prete(*f, id)) return;

        const std::uint32_t avant = t_.Notices();
        const bool pris = t_.Activate(*f);
        if (t_.Notices() != avant) return;  // le menu dit lui-meme ce qui s'est passe
        if (!pris) return Refuse(id);
        Dire(Essai(*f) ? Info : Bien, Nom(id) + (Essai(*f) ? Dit(" : demandé au jeu.", ": asked the game.") : Dit(" : c'est fait.", ": done.")));
    }

    void Regler(const std::string& id, double v) {
        if (!std::isfinite(v)) return Dire(Non, Dit("Ce n'est pas un nombre.", "That is not a number."));
        if (id.rfind("menu.", 0) == 0) return ReglerLeMenu(id, v);
        Feature* f = t_.Find(id);
        const Fiche* x = LaFiche(id);
        if (!f || !x || f->kind == Kind::Action) return Inconnue(id);
        if (f->kind == Kind::Toggle) return Basculer(*f, *x, v != 0);
        if (!Prete(*f, id)) return;
        const Bornes b = LesBornes(*f, *x);
        if (id == "tp.slot") f->i = 1 + static_cast<int>(std::clamp(v, 0.0, static_cast<double>(Trainer::kSlots - 1)) + 0.5);
        else if (f->kind == Kind::Choice) f->i = static_cast<int>(std::clamp(v, 0.0, std::max(0.0, static_cast<double>(f->options.size()) - 1)) + 0.5);
        else {
            const double jeu = std::clamp(v, b.min, std::max(b.min, b.max)) / static_cast<double>(x->facteur);
            if (f->kind == Kind::Float) f->f = std::clamp(static_cast<float>(jeu), f->fmin, f->fmax);
            else f->i = std::clamp(static_cast<int>(std::lround(jeu)), f->imin, f->imax);
        }
        if (f->kind == Kind::Choice && x->verbe[0])  // celle-ci change tout ce qu'on porte : la choisir ne suffit pas
            return Dire(Info, Nom(id) + Dit(" : ", ": ") + Ecrit(*f, *x) + Dit(". Appuie sur « ", ". Press \"") + Dit(x->verbe, x->verb) + Dit(" ».", "\"."));

        const std::uint32_t avant = t_.Notices();
        const bool pris = t_.Activate(*f);
        if (x->lien[0]) {  // la valeur ne compte que si son interrupteur est allume
            Feature* l = t_.Find(x->lien);
            if (l && t_.Usable(*l) && l->on == (x->neutre && Neutre(*f))) t_.Set(l->id, !l->on);
        }
        if (t_.Notices() != avant) return;
        if (!pris) return Refuse(id);
        Dire(Bien, Nom(id) + (id == "tp.slot" ? " " : Dit(" : ", ": ")) + Ecrit(*f, *x) + ".");
    }

    void Basculer(Feature& f, const Fiche& x, bool on) {
        const std::string id = f.id;
        // une option que le menu garde allumee peut attendre la partie
        if (f.hold != Hold::None && t_.Usable(f) && !Valid(t_.Context().ped)) {
            f.on = on;
            if (!on) t_.Activate(f);  // gardee, puis envoyee des que le personnage est la
            return Dire(Info, Nom(id) + (on ? Dit(" : s'allumera dans la partie.", ": will turn on in the game.") : Dit(" : désactivé.", ": off.")));
        }
        if (!Prete(f, id, !on && f.on)) return;
        // allumer une valeur qui ne changerait rien : lui en donner une qui se voit
        if (on && id == "player.fastrun")
            if (Feature* v = t_.Find("player.moverate"); v && Neutre(*v)) v->f = 2.0f;
        if (on && id == "time.holdscale")
            if (Feature* v = t_.Find("time.scale"); v && Neutre(*v)) v->f = 0.5f;

        f.on = on;
        const std::uint32_t avant = t_.Notices();
        const bool pris = t_.Activate(f);
        if (t_.Notices() != avant) return;
        if (!pris) return Refuse(id);
        if (!on) return Dire(Info, Nom(id) + Dit(" : désactivé.", ": off."));
        const bool attend = f.cat == Category::Vehicle && !x.vehicule && id != "veh.seatbelt" && !t_.Context().inVehicle;
        Dire(attend ? Info : Bien, Nom(id) + (attend ? Dit(" : activé, dès que tu es au volant.", ": on, as soon as you drive.") : Dit(" : activé.", ": on.")));
    }

    void ReglerLeMenu(const std::string& id, double v) {
        const Fiche* x = LaFiche(id);
        if (!x) return Inconnue(id);
        const int n = static_cast<int>(std::lround(std::clamp(v, 0.0, 10000.0)));
        if (id == "menu.taille") taille_ = std::clamp(n, 70, 150);
        else if (id == "menu.opacite") opacite_ = std::clamp(n, 40, 100);
        else if (id == "menu.rythme") t_.settings.reapplyMs = std::clamp(n, 250, 5000);
        else if (id == "menu.etat") etat_ = n != 0;
        else if (id == "menu.essais") {
            if (!n)  // ce qu'on ne voit plus ne doit pas rester allume
                for (Feature& f : t_.Features())
                    if (f.kind == Kind::Toggle && f.on && !f.mirror && Essai(f)) t_.Set(f.id, false);
            t_.settings.allowExperimental = n != 0;
        } else return Inconnue(id);
        sale_ = true;
        saleDepuis_ = 0;
        if (x->unite[0]) Dire(Bien, Nom(id) + Dit(" : ", ": ") + Mesure(std::clamp(static_cast<double>(n), x->min, x->max), 0, x->unite) + ".");
        else Dire(n ? Bien : Info, Nom(id) + (n ? Dit(" : activé.", ": on.") : Dit(" : désactivé.", ": off.")));
    }

    // Tout sauf ce qui montre l'etat du jeu (`mirror`) : l'eteindre reverrouillerait les outils debloques.
    // Ce que le jeu n'a pas repris, ou dont la valeur d'avant n'a pas pu etre lue, est nomme.
    void ToutEteindre() {
        int combien = 0;
        std::string restent;
        const auto rendu = [&](bool oui, const std::string& id) {
            if (oui) ++combien;
            else restent += (restent.empty() ? "" : ", ") + Nom(id);
        };
        for (Feature& f : t_.Features())
            if (f.kind == Kind::Toggle && f.on && !f.mirror) rendu(t_.Set(f.id, false) || !f.refused || !Valid(t_.Context().ped), f.id);
        for (const Volet& v : LesVolets())
            for (const Rayon& r : v.rayons)
                for (const Fiche& x : r.fiches)
                    if (Feature* f = t_.Find(x.id); f && (f->depart || f->rendre ? f->change : x.neutre && !Neutre(*f))) rendu(t_.Rendre(*f), x.id);
        if (t_.StopScan()) ++combien;
        if (t_.WeatherTaken()) {  // le menu tenait le ciel : le jeu le reprend
            t_.Activate("weather.clear");
            ++combien;
        }
        t_.TakeGivenUp();
        avis_ = t_.Notices();
        if (!combien && restent.empty()) return Dire(Info, Dit("Rien n'était allumé.", "Nothing was on."));
        Dire(restent.empty() ? Bien : Non, Dit("Tout est éteint.", "Everything is off.") +
                                               (combien ? Dit(" Réglages remis : ", " Settings put back: ") + std::to_string(combien) + "." : std::string()) +
                                               (restent.empty() ? std::string() : Dit(" Pas remis : ", " Not put back: ") + restent + "."));
    }

    Trainer& t_;
    std::unordered_map<std::string, const Fiche*> fiches_;
    std::unordered_map<std::string, std::pair<const Fiche*, const Bouton*>> boutons_;
    std::unordered_map<std::string, Liste> listes_;
    std::string dossier_;
    int taille_ = 100, opacite_ = 94;
    bool etat_ = true;
    bool ouverte_ = false;
    bool sale_ = false;  // des reglages a ecrire
    std::uint32_t saleDepuis_ = 0, lu_ = 0;
    std::uint32_t fait_ = 0, avis_ = 0, message_ = 0;
    Ton ton_ = Info;
    std::string texte_, dernier_, sujet_;
    std::uint32_t sujetA_ = 0;
    std::uint32_t construit_ = 0, envoye_ = 0, faitEnvoye_ = 0, messageEnvoye_ = 0, ordre_ = 0;
    int inconnues_ = 0;
};

}  // namespace trainer::hnh
