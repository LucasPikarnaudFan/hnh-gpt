// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : « Jamais recherché » (inclus par trainer.hpp).
//
// La police de ce jeu ne se resume pas aux etoiles : un temoin signale, une recherche s'ouvre, des policiers partent, et les etoiles
// ne se montrent qu'apres. Lu dans le programme du jeu :
//   - un maximum de zero etoile refuse tout nouveau delit (0xE6B0E0), mais un script qui met N etoiles le remonte d'abord (0x2367480) ;
//   - GET_PLAYER_WANTED_LEVEL repond 0 alors qu'une recherche est ouverte, tant qu'elle est cachee (0x53C100) : n'effacer que quand on
//     voit des etoiles laissait donc la police chercher ;
//   - « effacer » (0x3EB8530) vide les delits et le score, et ferme les trois recherches du personnage.
// Donc : quatre verrous tenus sur le personnage, l'etat relu en entier, et tout est efface des qu'une recherche apparait. Seul un
// script du jeu peut encore remonter le maximum : s'il insiste, c'est une mission ; elle garde la main, le menu le dit, et reprend quand
// elle a fini.
#pragma once
#include "hnh_langue.hpp"

#include <algorithm>
#include <array>
#include <cstdint>
#include <cstdio>
#include <functional>
#include <string>
#include <utility>

namespace trainer::hnh {

class Police {
public:
    // Ce que le joueur a regle sur les autres lignes de la police : c'est ce qui revient quand la case se decoche.
    struct Voeux {
        int maximum = 6;       // « Étoiles au maximum »
        bool choisi = false;   // ... et il l'a change lui-meme
        bool coupee = false;   // « Couper les recherches »
        bool ignore = false;   // « La police m'ignore »
    };

    void Brancher(std::function<bool(const char*)> existe, std::function<Voeux()> voeux, std::function<void(const std::string&)> dire,
                  std::function<void(const std::string&)> journal) {
        existe_ = std::move(existe);
        voeux_ = std::move(voeux);
        dire_ = std::move(dire);
        journal_ = std::move(journal);
    }

    bool Cochee() const { return etape_ != Etape::Repos; }
    // Les verrous que cette case tient en ce moment sur ce personnage : une autre ligne ne doit pas les enlever.
    bool Tient(const Ref& ped) const { return etape_ == Etape::Tenue && Same(ped, ped_); }

    // A chaque image tant que la case est cochee.
    void Tenir(const Ref& ped, std::uint32_t t) {
        if (etape_ == Etape::Repos) Allumer(ped, t);
        if (!Same(ped, ped_)) {  // l'autre personnage, et l'ancien n'est plus la : les verrous sont a poser sur celui-ci
            ped_ = ped;
            pose_ = false;
            retours_ = 0;
        }
        if (etape_ == Etape::Mission) Regarder(t);
        else Garder(t);
        if (t - ligne_ >= kLigne) Ligne(t);
    }

    // La case se decoche (ou ce personnage est laisse pour l'autre) : tout revient a ce que disent les autres lignes.
    void Rendre(const Ref& ped, std::uint32_t t) {
        if (etape_ == Etape::Repos) return;
        const int maximum = Deverrouiller(ped);
        etape_ = Etape::Repos;
        char b[240];
        std::snprintf(b, sizeof(b), "trainer: police : jamais recherche rendu apres %u s ; maximum %d ; en tout : efface %u fois, maximum remonte %u fois, laisse a une mission %u fois",
                      (t - allume_) / 1000, maximum, tout_.effaces, tout_.remontes, tout_.missions);
        journal_(b);
    }

private:
    enum class Etape { Repos, Tenue, Mission };
    // Ce que le jeu dit de la police pour ce personnage. -1 : il ne sait pas le dire.
    struct Etat {
        int maximum = -1, etoiles = 0, score = -1;
        bool recherche = false, temoins = false;
        bool Cherche() const { return etoiles > 0 || score > 0 || recherche; }
    };
    struct Comptes {
        std::uint32_t effaces = 0, etoiles = 0, recherches = 0, temoins = 0, remontes = 0, missions = 0;
    };
    static constexpr std::uint32_t kLigne = 10000;    // une ligne au journal
    static constexpr std::uint32_t kLecture = 200;    // la recherche et le score ; les etoiles et le maximum sont lus a chaque image
    static constexpr std::uint32_t kTemoins = 1000;   // les temoins
    static constexpr std::uint32_t kVerrous = 1000;   // les verrous, reposes : un script du jeu peut les enlever
    static constexpr std::uint32_t kEntre = 250;      // entre deux effacements : le jeu met quelques images a fermer une recherche
    static constexpr std::uint32_t kDebut = 3000;     // en cochant, ce qui etait deja en route ne compte pas comme une mission
    static constexpr std::uint32_t kInsiste = 12000;  // le maximum remonte quatre fois dans ce temps : une mission insiste
    static constexpr std::uint32_t kFini = 5000;      // plus rien pendant ce temps : elle a fini avec la police
    static constexpr int kNormal = 6;                 // le maximum du jeu quand rien ne le change : le remettre n'impose rien
    static constexpr std::int32_t kParDefaut = 0x11CA4541;  // la recherche ordinaire (0x2DB6770) ; 0 : celle du moment

    static const char* OuiNon(bool b) { return b ? "oui" : "non"; }
    // « etoiles 2, score 300, maximum 0, recherche oui, temoins non »
    static std::string Mots(const Etat& e) {
        char b[120];
        std::snprintf(b, sizeof(b), "etoiles %d, score %d, maximum %d, recherche %s, temoins %s", e.etoiles, e.score, e.maximum, OuiNon(e.recherche), OuiNon(e.temoins));
        return b;
    }

    static bool Refusee() {
        const shvi_api* a = shvi::api();
        return a && SHVI_API_HAS(a, native_call_succeeded) && a->native_call_succeeded && !a->native_call_succeeded();
    }
    // Une fonction en plus des trois de base. Le jeu la refuse alors qu'il accepte les autres : mise de cote, la case tient sans elle.
    // Rend vrai si elle a repondu.
    template <class F>
    bool Avec(bool& sait, const char* nom, F&& appeler) {
        if (!sait) return false;
        appeler();
        if (!Refusee()) return true;
        A::GET_PLAYER_WANTED_LEVEL(ped_);
        if (Refusee()) return false;  // il refuse tout en ce moment : elle n'y est pour rien
        sait = false;
        journal_(std::string("trainer: police : ") + nom + " refusee par le jeu ; la case tient sans elle");
        return false;
    }
    int LeMaximum() {
        int n = -1;
        return Avec(sait_.maximum, "GET_MAX_WANTED_LEVEL", [&] { n = A::GET_MAX_WANTED_LEVEL(); }) ? n : -1;
    }
    int LeScore() {
        int n = -1;
        return Avec(sait_.score, "GET_WANTED_SCORE", [&] { n = A::GET_WANTED_SCORE(ped_); }) ? n : -1;
    }
    bool Recherche(bool toutes) {
        bool oui = false;
        return Avec(sait_.recherche, "IS_LAW_INCIDENT_ACTIVE",
                    [&] { oui = A::IS_LAW_INCIDENT_ACTIVE(ped_, 0, toutes) || A::IS_LAW_INCIDENT_ACTIVE(ped_, kParDefaut, toutes); }) && oui;
    }
    // Combien de gens se battent en ce moment contre le joueur (police ou passants) : lu seulement pour le journal.
    int Combattants() {
        int n = -1;
        return Avec(sait_.combat, "COUNT_PEDS_IN_COMBAT_WITH_TARGET", [&] { n = A::COUNT_PEDS_IN_COMBAT_WITH_TARGET(ped_, 0); }) ? n : -1;
    }
    bool Temoins() {
        bool oui = false;
        return Avec(sait_.temoins, "ARE_WITNESSES_ACTIVE", [&] { oui = A::ARE_WITNESSES_ACTIVE(ped_); }) && oui;
    }
    // Les etoiles et le maximum ; le reste a son rythme, ou tout de suite s'il se passe quelque chose.
    void Lire(std::uint32_t t, bool tout) {
        vu_.maximum = LeMaximum();
        vu_.etoiles = A::GET_PLAYER_WANTED_LEVEL(ped_);
        if (tout || vu_.etoiles > 0 || vu_.maximum > 0 || t - lu_ >= kLecture) {
            lu_ = t;
            vu_.score = LeScore();
            vu_.recherche = Recherche(true);
        }
        if (tout || t - temoinsLus_ >= kTemoins) {
            temoinsLus_ = t;
            vu_.temoins = Temoins();
        }
        plusHaut_ = std::max(plusHaut_, vu_.etoiles);
        plusFort_ = std::max(plusFort_, vu_.score);
    }

    void Allumer(const Ref& ped, std::uint32_t t) {
        sait_ = {existe_("GET_MAX_WANTED_LEVEL"), existe_("GET_WANTED_SCORE"), existe_("IS_LAW_INCIDENT_ACTIVE"), existe_("ARE_WITNESSES_ACTIVE"),
                 existe_("_SET_DISABLE_PLAYER_WANTED_LEVEL"), existe_("SET_POLICE_IGNORE_PLAYER"), existe_("_ENABLE_DISPATCH_LAW_2"),
                 existe_("COUNT_PEDS_IN_COMBAT_WITH_TARGET")};
        etape_ = Etape::Tenue;
        ped_ = ped;
        pose_ = efface_ = false;
        retours_ = plafond_ = remis_ = 0;
        plusHaut_ = plusFort_ = 0;
        ici_ = tout_ = Comptes{};
        allume_ = ligne_ = t;
        Lire(t, true);
        duJeu_ = voeux_().choisi ? -1 : vu_.maximum;  // celui du jeu, lu avant d'y toucher ; choisi par le joueur, c'est sa ligne qui dit quoi rendre
        journal_("trainer: police : jamais recherche coche ; avant : " + Mots(vu_) + " ; verrous : maximum" + (sait_.coupe ? ", recherches coupees" : "") +
                 (sait_.ignore ? ", police qui ignore" : "") + (sait_.signale ? ", signalements coupes" : "") + " ; combattants " + std::to_string(Combattants()));
    }

    // Les verrous : aucun nouveau delit n'est retenu, la police presente ne reagit plus, personne ne signale.
    void Verrouiller(std::uint32_t t) {
        pose_ = true;
        verrouA_ = t;
        Drapeaux(ped_, true, true, true);
        A::SET_MAX_WANTED_LEVEL(0);
    }
    void Drapeaux(const Ref& ped, bool coupee, bool ignore, bool muets) {
        Avec(sait_.coupe, "_SET_DISABLE_PLAYER_WANTED_LEVEL", [&] { A::_SET_DISABLE_PLAYER_WANTED_LEVEL(ped, coupee); });
        Avec(sait_.ignore, "SET_POLICE_IGNORE_PLAYER", [&] { A::SET_POLICE_IGNORE_PLAYER(ped, ignore); });
        // malgre son nom, « vrai » coupe : le signalement s'arrete la (0x30240E0)
        Avec(sait_.signale, "_ENABLE_DISPATCH_LAW_2", [&] { A::_ENABLE_DISPATCH_LAW_2(ped, muets); });
    }
    // Rend le maximum pose : le choix du joueur, sinon celui du jeu.
    int Deverrouiller(const Ref& ped) {
        const Voeux v = voeux_();
        const int maximum = v.choisi || duJeu_ <= 0 ? v.maximum : duJeu_;
        if (etape_ == Etape::Tenue) Drapeaux(ped, v.coupee, v.ignore, false);
        A::SET_MAX_WANTED_LEVEL(maximum);
        return maximum;
    }

    void Garder(std::uint32_t t) {
        Lire(t, !pose_);
        const Etat avant = vu_;
        const bool remonte = pose_ && avant.maximum > 0;  // un script du jeu vient de le changer
        if (!pose_ || t - verrouA_ >= kVerrous) Verrouiller(t);
        else if (remonte) A::SET_MAX_WANTED_LEVEL(0);
        if ((avant.Cherche() || avant.temoins) && !(efface_ && t - effaceA_ < (avant.Cherche() ? kEntre : kTemoins))) Effacer(avant, t);
        if (remonte) Remonte(avant.maximum, t);
    }

    void Effacer(const Etat& e, std::uint32_t t) {
        A::CLEAR_PLAYER_WANTED_LEVEL(ped_);
        for (Comptes* c : {&ici_, &tout_}) {
            ++c->effaces;
            c->etoiles += e.etoiles > 0 ? 1 : 0;
            c->recherches += e.recherche || e.score > 0 ? 1 : 0;
            c->temoins += e.temoins ? 1 : 0;
        }
        if (ici_.effaces <= 3) journal_("trainer: police : efface (" + Mots(e) + ")");  // les autres sont comptes dans la ligne des dix secondes
        efface_ = true;
        effaceA_ = t;
        vu_.temoins = false;
    }

    // Un script a remonte le maximum : ou bien il regle seulement le sien, ou bien il veut mettre des etoiles, et le delit qui doit suivre
    // est refuse par les verrous. Un delit du joueur, lui, ne le remonte jamais. Une fois par seconde au plus, quatre fois en douze
    // secondes : il insiste.
    void Remonte(int n, std::uint32_t t) {
        ++ici_.remontes;
        ++tout_.remontes;
        remis_ = n;
        if (duJeu_ > 0) duJeu_ = std::max(duJeu_, n);  // a rendre : jamais moins que ce que le joueur avait
        if (n >= kNormal || n == plafond_ || t - allume_ < kDebut || (retours_ && t - quand_.back() < 1000)) return;
        std::rotate(quand_.begin(), quand_.begin() + 1, quand_.end());
        quand_.back() = t;
        if (++retours_ < static_cast<int>(quand_.size()) || t - quand_.front() > kInsiste) return;
        const int maximum = Deverrouiller(ped_);
        etape_ = Etape::Mission;
        venue_ = false;
        attente_ = calme_ = t;
        ++ici_.missions;
        ++tout_.missions;
        journal_("trainer: police : un script remonte sans cesse le maximum a " + std::to_string(n) + " ; verrous rendus, maximum " + std::to_string(maximum) +
                 ", pour voir si une mission impose la police");
    }

    // Les verrous sont rendus : regarder, sans rien changer, si la police vient, et quand elle a fini.
    void Regarder(std::uint32_t t) {
        if (t - attente_ < kEntre) return;
        attente_ = t;
        vu_.maximum = LeMaximum();
        vu_.score = LeScore();
        vu_.recherche = Recherche(false);
        vu_.etoiles = A::GET_PLAYER_WANTED_LEVEL(ped_);
        plusHaut_ = std::max(plusHaut_, vu_.etoiles);
        plusFort_ = std::max(plusFort_, vu_.score);
        if (vu_.etoiles > 0 || vu_.recherche) {
            calme_ = t;
            if (venue_) return;
            venue_ = true;
            journal_("trainer: police : la mission impose la police (" + Mots(vu_) + ") : elle garde la main");
            dire_(Dit("« Jamais recherché » : cette mission impose la police. Le menu la laisse faire, et reprend après…",
                      "\"Never wanted\": this mission forces the police on you. The menu lets it, and takes over again afterwards…"));
            return;
        }
        if (t - calme_ < kFini) return;
        etape_ = Etape::Tenue;
        pose_ = false;
        retours_ = 0;
        if (!venue_) {  // il ne faisait que regler son maximum : ne plus s'y arreter
            plafond_ = remis_;
            journal_("trainer: police : aucune police n'est venue, le script ne reglait que son maximum ; jamais recherche reprend");
            return;
        }
        journal_("trainer: police : la mission a fini avec la police, jamais recherche reprend");
        dire_(Dit("« Jamais recherché » : la mission a fini avec la police, c'est de nouveau tenu.",
                  "\"Never wanted\": the mission is done with the police, it holds again."));
    }

    // Une ligne toutes les dix secondes : la prochaine partie doit suffire a dire si ca marche.
    void Ligne(std::uint32_t t) {
        ligne_ = t;
        const int combattants = Combattants();
        char b[360];
        std::snprintf(b, sizeof(b),
                      "trainer: police : jamais recherche %s depuis %u s ; %s ; plus haut en 10 s : etoiles %d, score %d ; efface %u fois (etoiles %u, recherche %u, temoins %u), maximum remonte %u fois (le dernier a %d), combattants %d",
                      etape_ == Etape::Mission ? "laisse a une mission," : "tenu", (t - allume_) / 1000, Mots(vu_).c_str(), plusHaut_, plusFort_, ici_.effaces, ici_.etoiles,
                      ici_.recherches, ici_.temoins, ici_.remontes, remis_, combattants);
        journal_(b);
        ici_ = Comptes{};
        plusHaut_ = plusFort_ = 0;
    }

    struct Sait {
        bool maximum = false, score = false, recherche = false, temoins = false, coupe = false, ignore = false, signale = false, combat = false;
    };
    std::function<bool(const char*)> existe_;
    std::function<Voeux()> voeux_;
    std::function<void(const std::string&)> dire_, journal_;
    Sait sait_;
    Etape etape_ = Etape::Repos;
    Ref ped_{};
    Etat vu_;
    Comptes ici_, tout_;           // depuis la derniere ligne, et depuis que la case est cochee
    int plusHaut_ = 0, plusFort_ = 0;
    int duJeu_ = -1;               // le maximum du jeu, a rendre
    bool pose_ = false, efface_ = false;
    bool venue_ = false;           // la police de la mission est vraiment venue
    int retours_ = 0;              // combien de fois un script a remonte le maximum, une par seconde au plus
    int remis_ = 0, plafond_ = 0;  // la derniere valeur qu'il a mise ; celle qui n'etait que son maximum a lui
    std::array<std::uint32_t, 4> quand_{};
    std::uint32_t allume_ = 0, ligne_ = 0, lu_ = 0, temoinsLus_ = 0, verrouA_ = 0, effaceA_ = 0, attente_ = 0, calme_ = 0;
};

}  // namespace trainer::hnh
