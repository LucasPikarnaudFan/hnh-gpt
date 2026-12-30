// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : ce que le jeu fait de lui-meme pour la partie, sans un geste du joueur. Il dit a l'hote ou en est mon personnage dans la mission
// (« arrive », « fait », « cine_fini », « echec ») et ce qui manque a un point d'un defi (« passer ») ; il applique ce que la partie a decide : l'heure et le
// ciel chez l'hote, l'avis de recherche et le mode passif chez chacun. L'hote juge tout : ici on propose, on ne compte rien.
// Une demande sans reponse se redit toutes les deux secondes, pas plus. Rien ici ne deplace mon personnage.
#pragma once
#include "hnh_online.hpp"
#include "hnh_online_salon.hpp"

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <functional>
#include <string>

namespace hnh_online {

class Suivi {
public:
    using S = Salon;
    static constexpr std::uint32_t kRedit = 2000;    // une demande sans reponse
    static constexpr std::uint32_t kLire = 6000;     // une scene n'est encore qu'un texte : le temps de le lire
    static constexpr std::uint32_t kCombat = 10000;  // « je me bats » vaut trente secondes chez l'hote
    static constexpr std::uint32_t kPatience = 2500, kEncore = 12000;  // au point d'un defi : l'hote voit seul, on ne demande que s'il ne dit rien
    static constexpr float kAutour = 8.0f, kPrendre = 2.5f;            // metres : les actions d'un objectif, en cercle ; et assez pres pour en faire une
    static constexpr std::uint32_t kActions = 32;

    std::function<bool()> jamaisRecherche;  // la case « Jamais recherche » du menu : elle passe devant la partie

    // A chaque image d'une partie qui parle, une fois ses lignes lues.
    void Tour(Partie& partie, const S& salon, std::uint32_t now) {
        const Contexte& c = partie.Ici();
        if (!partie.Dedans() || (!c.moi.lo && !c.moi.hi) || !partie.Moi().temps_ms) return;
        LaMission(partie, salon, now);
        LesDefis(partie, salon, now);
        if (const S::Regles& r = salon.LesRegles(); r.dites != reglesDites_) {
            reglesDites_ = r.dites;
            partie.Regle(r.blessures);
        }
        LaPaix(partie, salon, now);
        LeMonde(partie, salon);
    }
    // La partie est finie : le ciel que nous avons pose chez l'hote est rendu au jeu, s'il est encore le notre.
    void Vider() {
#ifdef HNH_ONLINE_COMBAT
        if (cielPose_ && jeu_.Temps() == cielPose_) jeu_.RendreTemps();
#endif
        std::function<bool()> garde = std::move(jamaisRecherche);
        *this = Suivi{};
        jamaisRecherche = std::move(garde);
    }

    // Ou aller pour l'action la plus proche qui reste a faire. Faux : il n'y en a pas. L'hote ne dit que combien il y en a (rendus\online2-jeu2.md) :
    // elles sont donc placees ici, en cercle autour du dernier lieu rejoint, les memes sur tous les PC.
    bool Action(const S& salon, const HnhEtat& moi, float (&ou)[3], std::string* nom = nullptr) const {
        const S::Mission& m = salon.LaMission();
        if (m.phase != S::Mission::EnCours || m.lieu || m.scene || !m.total || m.mission.empty() || !(etape_ == Etape{m})) return false;
        double pres = 1e30;
        for (std::uint32_t n = 1; n <= std::min(m.total, kActions); ++n) {
            const std::string a = m.mission + "_" + std::to_string(n);
            if (m.Accomplie(a)) continue;
            const double angle = 6.283185307179586 * (n - 1) / m.total;
            const float la[3] = {ancre_[0] + kAutour * static_cast<float>(std::cos(angle)), ancre_[1] + kAutour * static_cast<float>(std::sin(angle)), ancre_[2]};
            const double d = std::hypot(static_cast<double>(la[0]) - moi.pos[0], static_cast<double>(la[1]) - moi.pos[1]);
            if (d >= pres) continue;
            pres = d;
            std::copy(la, la + 3, ou);
            if (nom) *nom = a;
        }
        return pres < 1e30;
    }
    // Dans le cercle, compte comme l'hote le comptera : en metres entiers.
    static bool Dans(const float (&ici)[3], const float (&la)[3], float rayon) {
        double carre = 0;
        for (int k = 0; k < 3; ++k) {
            const double e = static_cast<double>(std::llround(ici[k]) - std::llround(la[k]));
            carre += e * e;
        }
        return carre <= static_cast<double>(rayon) * rayon;
    }
    // Ce qui se dit de l'etape en cours : l'hote refuse ce qui parle d'une autre.
    static lignes::Ecrire DeLEtape(const S& salon, const char* k) {
        const S::Mission& m = salon.LaMission();
        lignes::Ecrire e("mission", k);
        e.Texte("partie", m.partie).Entier("essai", m.essai).Entier("etape", m.etape);
        return e;
    }

private:
    struct Etape {
        std::string partie;
        std::uint32_t essai = 0, etape = 0;
        Etape() = default;
        explicit Etape(const S::Mission& m) : partie(m.partie), essai(m.essai), etape(m.etape) {}
        bool operator==(const Etape&) const = default;
    };

    void LaMission(Partie& partie, const S& salon, std::uint32_t now) {
        const S::Mission& m = salon.LaMission();
        const HnhEtat& moi = partie.Moi();
        const bool vivant = (moi.drapeaux & HNH_VIVANT) != 0, tombe = vivant_ && !vivant;
        vivant_ = vivant;
        const std::string& id = salon.Identite(partie.Ici().ma_place);
        if (m.phase != S::Mission::EnCours || (!id.empty() && !m.Dedans(id))) {
            etape_ = {};
            depuis_ = 0;
            return;
        }
        if (const Etape e{m}; !depuis_ || !(etape_ == e)) {
            etape_ = e;
            depuis_ = now ? now : 1;
            diteA_ = 0;
            tombe_ = false;
            std::copy(m.ancre ? m.depuis : moi.pos, (m.ancre ? m.depuis : moi.pos) + 3, ancre_);
        }
        tombe_ = tombe_ || tombe;  // mon personnage est mort pendant la mission : elle est ratee, l'hote propose de recommencer
        if (diteA_ && now - diteA_ < kRedit) return;
        lignes::Ecrire e = DeLEtape(salon, tombe_ ? "echec" : m.lieu ? "arrive" : m.scene ? "cine_fini" : "fait");
        if (!tombe_) {
            float ou[3];
            std::string action;
            if (m.lieu) {
                if (m.arrive || !Dans(moi.pos, m.pos, m.rayon)) return;
                e.Entier("x", std::llround(moi.pos[0])).Entier("y", std::llround(moi.pos[1])).Entier("z", std::llround(moi.pos[2]));
            } else if (m.scene) {
                if (m.vue || now - depuis_ < kLire) return;
            } else {
                if (!Action(salon, moi, ou, &action) || std::hypot(ou[0] - moi.pos[0], ou[1] - moi.pos[1]) > kPrendre || std::fabs(ou[2] - moi.pos[2]) > 6.0f) return;
                e.Texte("action", action);
            }
        }
        diteA_ = now ? now : 1;
        partie.Demander(e.Dite());
    }

    // L'hote compte un defi avec ce que son PC voit. J'attends au point et rien ne vient : je demande, et sa reponse dit ce qui manque.
    void LesDefis(Partie& partie, const S& salon, std::uint32_t now) {
        for (const auto& [nom, d] : salon.Defis()) {
            if (d.fini || !d.lieu || !Dans(partie.Moi().pos, d.pos, d.rayon)) continue;
            if (auPoint_ != nom || auPointN_ != d.etape) auPoint_ = nom, auPointN_ = d.etape, auPointA_ = now, demandeA_ = 0;
            if (now - auPointA_ < kPatience || (demandeA_ && now - demandeA_ < kEncore)) return;
            demandeA_ = now ? now : 1;
            partie.Demander(lignes::Ecrire(nom, "passer").Entier("etape", d.etape + 1).Dite());
            return;
        }
        auPoint_.clear();
    }

    void LaPaix(Partie& partie, const S& salon, std::uint32_t now) {
        std::uint32_t masque = 0;
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p)
            if (salon.Passif(salon.Identite(p))) masque |= 1u << p;
        partie.Passifs(masque);
        const std::uint32_t coup = partie.Ici().combat_ms;
        if (!coup || coup == coupDit_ || (combatA_ && now - combatA_ < kCombat)) return;
        coupDit_ = coup;
        combatA_ = now ? now : 1;
        partie.Demander(lignes::Ecrire("social", "combat").Dite());
    }

    // L'heure et le ciel se posent chez l'hote seulement : les autres suivent deja les siens (hnh_online_combat.hpp). Un fait redit ne compte pas : il est
    // vieux, et l'heure a tourne depuis.
    void LeMonde(Partie& partie, const S& salon) {
#ifdef HNH_ONLINE_COMBAT
        const S::Monde& w = salon.LeMonde();
        const bool hote = partie.Phase() == HNH_HOTE;
        if (w.heures != heures_) {
            heures_ = w.heures;
            if (hote) jeu_.PoserHeure(static_cast<int>(w.minutes) * 60);
        }
        if (w.ciels != ciels_) {
            ciels_ = w.ciels;
            if (hote && combat::regles::TempsConnu(w.ciel)) jeu_.PoserTemps(cielPose_ = w.ciel, 15.0f);
        }
#endif
        const std::uint32_t n = salon.Recherche(partie.Ici().ma_place);
        if (n == recherche_) return;
        recherche_ = n;
        namespace A = shvi::nativedb::all;
        for (const char* f : {"CLEAR_PLAYER_WANTED_LEVEL", "VI_RAISE_PLAYER_WANTED_LEVEL", "GET_PLAYER_WANTED_LEVEL"})
            if (!shvi::native_exists(shvi::sdk::EngineHash(f))) return;
        const shvi_entity_ref moi = partie.Ici().moi;
        if ((jamaisRecherche && jamaisRecherche()) || A::GET_PLAYER_WANTED_LEVEL(moi) == static_cast<std::int32_t>(n)) return;
        A::CLEAR_PLAYER_WANTED_LEVEL(moi);  // comme la ligne « Etoiles » du menu : l'autre fonction ne descend jamais
        if (n) A::VI_RAISE_PLAYER_WANTED_LEVEL(moi, static_cast<std::int32_t>(n));
    }

    Etape etape_;
    float ancre_[3] = {};
    std::uint32_t depuis_ = 0, diteA_ = 0;
    bool vivant_ = false, tombe_ = false;
    std::string auPoint_;
    std::uint32_t auPointN_ = 0, auPointA_ = 0, demandeA_ = 0;
    std::uint32_t coupDit_ = 0, combatA_ = 0, recherche_ = 0, heures_ = 0, ciels_ = 0, cielPose_ = 0, reglesDites_ = 0;
#ifdef HNH_ONLINE_COMBAT
    combat::JeuReel jeu_;
#endif
};

}  // namespace hnh_online
