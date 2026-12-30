// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : l'argent du compte BuckMe, l'application de paiement du telephone (inclus par trainer.hpp).
//
// Un seul compte pour Jason et Lucia. Le jeu le limite selon son palier : 15 000 $ au depart, 100 000, 500 000, puis 2 000 000 $. Le noyau
// (src/games/gta6/hnh_buckme.h) demande au jeu d'y mettre de l'argent, ou d'en reprendre ; ici on demande, puis on relit le compte pour dire
// ce qui est arrive. La case « Argent sans limite » enleve aussi la limite du compte. Le noyau l'enleve avant que le jeu relise la sauvegarde ;
// s'il n'a pas pu, le jeu a coupe le premier palier a 15 000 $ tout juste : le fichier shvi\hnh_buckme.txt garde ce qu'il contenait, et le menu
// le redonne une fois.
#pragma once
#include "hnh_objets.hpp"

namespace trainer::hnh {

class Buckme {
public:
    using Geste = Objets::Geste;  // les memes nombres que le noyau : ajouter, reprendre, mettre a
    static constexpr std::uint32_t kLire = 250, kArriver = 3000, kEntreEssais = 500, kRelire = 2000, kDebut = 60000;
    // Le premier palier et tous les paliers ensemble, limites du jeu : un essai les compare au noyau.
    static constexpr std::int64_t kPremier = 15'000, kPaliers = 2'110'000;

    std::function<void(const std::string&)> dire, noter;
    std::function<bool(const char*)> existe;

    struct Etat {
        std::int32_t code = 0;
        std::int64_t solde = 0, max = 0, premier = 0;  // ce qu'il contient, le plus qu'il peut contenir, et la part du premier palier
        explicit operator bool() const { return code >= 3; }
        bool Sans() const { return max > kPaliers; }
    };
    static Etat Lire(const Ref& ped) {
        std::int64_t v[3] = {};
        Etat e;
        e.code = shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_BUCKME_STATE"), ped.lo, ped.hi, reinterpret_cast<std::uintptr_t>(v), 3);
        if (e) { e.solde = v[0]; e.max = v[1]; e.premier = v[2]; }
        return e;
    }
    // Absent de ce jeu, ou le noyau ne repond ni oui ni non : l'argent va dans la poche, comme avant.
    bool Existe() const { return existe && existe("HNH_BUCKME_CHANGE") && existe("HNH_BUCKME_STATE"); }
    bool Repond(const Ref& ped) const { return Existe() && Lire(ped).code != objets::kRienRecu; }
    std::int64_t Solde(const Ref& ped) const {  // -1 : pas de compte a montrer
        const Etat e = Existe() ? Lire(ped) : Etat{};
        return e && e.max > 0 ? e.solde : -1;
    }

    // Une demande a la fois. Ce qui ne tient pas dans le compte n'est pas attendu, et c'est dit.
    void Argent(const Ref& ped, std::uint32_t maintenant, Geste geste, std::int32_t n) {
        if (d_.actif) { dire(Tete() + Dit("attends, la demande d'avant n'est pas finie.", "wait, the last request is not over.")); return; }
        const Etat e = Lire(ped);
        if (!e) { dire(objets::Refus(Tete(), e.code)); return; }
        if (e.max <= 0) {
            dire(Dit("Ton compte BuckMe n'est pas encore ouvert dans l'histoire. Choisis « En poche ».", "Your BuckMe account is not open yet in the story. Pick \"My pocket\"."));
            return;
        }
        const std::int64_t voulu = geste == Geste::kAjouter ? n : geste == Geste::kRetirer ? -std::min<std::int64_t>(n, e.solde) : n - e.solde;
        const std::int64_t place = std::max<std::int64_t>(e.max - e.solde, 0);
        if (voulu > 0 && place == 0) { dire(Plein(e) + Dit(". Rien n'a été ajouté.", ". Nothing was added.") + Cocher(e)); return; }
        d_ = Demande{true, false, geste, n, objets::kFait, e.solde, std::min(voulu, place), std::max<std::int64_t>(voulu - place, 0), maintenant, maintenant, maintenant};
        Demander(ped, maintenant);
    }

    // A chaque image. `sans` : la case « Argent sans limite ».
    void Suite(const Ref& ped, std::uint32_t maintenant, bool sans) {
        if (vu_ && maintenant - vu_ > 500) d_.depuis += maintenant - vu_, p_.quand += maintenant - vu_;  // une pause ou un chargement ne compte pas
        vu_ = maintenant ? maintenant : 1;
        if (d_.actif) Suivre(ped, maintenant);
        else if (!relu_ || maintenant - relu_ >= kRelire) {
            relu_ = maintenant ? maintenant : 1;
            if (sans) Garder(ped, maintenant);
        }
    }

    // « Argent toujours plein » : jusqu'a sa limite ; sans limite, jusqu'a la plus grosse somme vue depuis que c'est coche.
    void Remplir(const Ref& ped, std::uint32_t maintenant) {
        if (d_.actif) return;
        const Etat e = Lire(ped);
        if (!e || e.max <= 0 || (p_.attend && e.solde <= p_.avant && maintenant - p_.quand < kArriver)) return;
        p_.attend = false;
        p_.haut = std::max(p_.haut, e.solde);
        const std::int64_t cible = e.Sans() ? std::min(p_.haut, e.max) : e.max;
        if (e.solde >= cible) return;
        const std::int32_t rc = Changer(ped, Geste::kAjouter, static_cast<std::int32_t>(cible - e.solde));
        p_ = {true, e.solde, p_.haut, maintenant};
        noter("trainer: buckme toujours plein : de " + std::to_string(e.solde) + " a " + std::to_string(cible) + ", code " + std::to_string(rc) + " : " + objets::Raison(rc));
    }
    void Lacher() { p_ = {}; }

    // Ce que le jeu couperait au prochain chargement, sa limite remise.
    std::int64_t EnTrop(const Ref& ped) const {
        const Etat e = Existe() ? Lire(ped) : Etat{};
        return e ? std::max<std::int64_t>(e.premier - kPremier, 0) : 0;
    }

    // Ce que le premier palier contenait la derniere fois. Une ligne mal ecrite est laissee.
    void Fichier(std::string f) {
        fichier_ = std::move(f);
        garde_ = debut_ = 0;
        remises_ = 0;
        regarde_ = false;
        std::FILE* t = std::fopen(fichier_.c_str(), "rb");
        if (!t) return;
        long long n = 0;
        if (std::fscanf(t, "premier %lld", &n) == 1 && n > 0 && n <= objets::kSansLimite) garde_ = n;
        std::fclose(t);
    }
    void Oublier() { Ecrire(0); }  // la case est decochee : plus rien a redonner

private:
    struct Demande {
        bool actif = false, remise = false;  // remise : ce que le jeu avait coupe en chargeant
        Geste geste = Geste::kAjouter;
        std::int32_t n = 0, code = 0;
        std::int64_t avant = 0, voulu = 0, trop = 0;
        std::uint32_t debut = 0, depuis = 0, essai = 0;
    };
    struct Plein_ {
        bool attend = false;
        std::int64_t avant = 0, haut = 0;
        std::uint32_t quand = 0;
    };
    static std::string Tete() { return "BuckMe" + std::string(Dit(" : ", ": ")); }
    static std::string Plein(const Etat& e) { return Dit("Ton compte BuckMe est plein : ", "Your BuckMe account is full: ") + objets::Dollars(e.max) + Dit(" au plus", " at most"); }
    static std::string Cocher(const Etat& e) { return e.Sans() ? "" : Dit(" Coche « Argent sans limite ».", " Tick \"No money limit\"."); }
    static std::int32_t Changer(const Ref& ped, Geste geste, std::int32_t n) {
        return shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_BUCKME_CHANGE"), ped.lo, ped.hi, static_cast<std::int32_t>(geste), n);
    }

    void Demander(const Ref& ped, std::uint32_t maintenant) {
        d_.code = Changer(ped, d_.geste, d_.n);
        d_.essai = maintenant;
        const bool occupe = d_.code == objets::kPasEnvoye || d_.code == objets::kPasPret;
        if (d_.code == objets::kFait) {
            d_.depuis = maintenant;
            if (!d_.remise)
                dire(Tete() + (d_.geste == Geste::kAjouter ? Dit("demandé, + ", "asked, + ") : d_.geste == Geste::kRetirer ? Dit("demandé, - ", "asked, - ") : Dit("demandé, mettre à ", "asked, set to ")) +
                     objets::Dollars(d_.n) + "…");
        } else if (occupe && maintenant - d_.debut < kArriver) {
            if (!d_.remise) dire(Tete() + Dit("le jeu est occupé, je réessaie…", "the game is busy, trying again…"));
        } else {
            d_.actif = false;
            if (d_.remise) Reessayer();
            else dire(objets::Refus(Tete(), d_.code));
        }
    }
    // Une remise qui n'est pas passee : encore, a la prochaine relecture, vingt fois au plus. Ce que le fichier garde n'est pas oublie avant.
    void Reessayer() { regarde_ = ++remises_ >= 20; }
    void Suivre(const Ref& ped, std::uint32_t maintenant) {
        if (d_.code != objets::kFait) {
            if (maintenant - d_.essai >= kEntreEssais) Demander(ped, maintenant);
            return;
        }
        if (maintenant - d_.depuis < kLire || maintenant - lu_ < kLire) return;
        lu_ = maintenant;
        const bool fini = maintenant - d_.depuis >= kArriver;
        const Etat e = Lire(ped);
        const std::int64_t bouge = e.solde - d_.avant;
        if (e && bouge && (bouge > 0) == (d_.voulu > 0)) {
            if (!fini && std::abs(bouge) < std::abs(d_.voulu)) return;  // une partie seulement : la fin de l'attente le dira
            d_.actif = false;
            noter("trainer: buckme : de " + std::to_string(d_.avant) + " a " + std::to_string(e.solde) + ", " + std::to_string(d_.voulu) + " attendus, " + std::to_string(d_.trop) + " en trop");
            std::string fin = ".";
            if (d_.remise)
                fin = Dit(". Ils sont remis, le jeu les avait coupés en chargeant.", ". It is back, the game had cut it while loading.");
            else if (std::abs(bouge) < std::abs(d_.voulu))
                fin = (d_.voulu > 0 ? Dit(" : le jeu n'a pris que ", ": the game only took ") : Dit(" : le jeu n'a enlevé que ", ": the game only removed ")) + objets::Dollars(std::abs(bouge)) +
                      Dit(" sur les ", " of the ") + objets::Dollars(std::abs(d_.voulu)) + Dit(" demandés.", " asked.");
            else if (d_.trop > 0)
                fin = Dit(". Ton compte est plein : ", ". Your account is full: ") + objets::Dollars(d_.trop) + Dit(" n'ont pas pu entrer.", " did not fit.") + Cocher(e);
            dire(Tete() + objets::Dollars(e.solde) + Dit(" (avant : ", " (before: ") + objets::Dollars(d_.avant) + ")" + fin);
            return;
        }
        if (e) d_.avant = e.solde;  // dans l'autre sens, ce n'est pas nous : il a paye, ou recu, entre-temps
        if (!fini) return;
        d_.actif = false;
        if (d_.remise) Reessayer();
        else dire(Tete() + Dit("rien n'a changé (", "nothing changed (") + objets::Dollars(d_.avant) + Dit("). Réessaie dans un instant.", "). Try again in a moment."));
    }

    // Case cochee, toutes les deux secondes. La premiere fois : coupe a 15 000 $ tout juste alors qu'il contenait plus, c'est le chargement.
    void Garder(const Ref& ped, std::uint32_t maintenant) {
        const Etat e = Lire(ped);
        if (!e || !e.Sans()) return;
        if (!regarde_) {
            if (!debut_) debut_ = maintenant ? maintenant : 1;
            if (garde_ > kPremier && e.premier < kPremier && maintenant - debut_ < kDebut) return;  // le jeu n'a peut-etre pas fini de remplir le sac
            regarde_ = true;
            if (garde_ > kPremier && e.premier == kPremier) {
                noter("trainer: buckme : coupe au chargement, " + std::to_string(garde_) + " a remettre");
                const std::int64_t n = garde_ - kPremier;
                d_ = Demande{true, true, Geste::kAjouter, static_cast<std::int32_t>(n), objets::kFait, e.solde, n, 0, maintenant, maintenant, maintenant};
                Demander(ped, maintenant);
                return;
            }
        }
        if (e.premier != garde_) Ecrire(e.premier);
    }
    void Ecrire(std::int64_t n) {
        garde_ = n;
        if (fichier_.empty()) return;
        std::FILE* f = std::fopen(fichier_.c_str(), "wb");
        if (!f) return;
        std::fprintf(f, "premier %lld\n", static_cast<long long>(n));
        std::fclose(f);
    }

    Demande d_;
    Plein_ p_;
    std::string fichier_;
    std::int64_t garde_ = 0;
    std::uint32_t vu_ = 0, lu_ = 0, relu_ = 0, debut_ = 0;
    int remises_ = 0;
    bool regarde_ = false;
};

}  // namespace trainer::hnh
