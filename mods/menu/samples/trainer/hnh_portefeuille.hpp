// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : les deux cases du portefeuille (inclus par trainer.hpp) : « Argent sans limite » et « Argent toujours plein ».
//
// Le jeu arrete un portefeuille a 20 000 $ ; le noyau (src/games/gta6/hnh_portefeuille.h) sait enlever cette limite, en memoire. Une
// somme plus grande reste entiere tant que la partie dure, limite remise ou pas ; mais quand le jeu relit une sauvegarde, il la ramene
// au maximum du moment. Le choix est donc garde dans shvi\hnh_portefeuille.txt : au lancement suivant, le noyau enleve la limite
// avant ce chargement. Le meme fichier garde la derniere somme vue dans chaque sac : si le jeu l'a quand meme ramenee a 20 000 $ tout
// juste, le menu la remet. Case decochee : ni noyau, ni fichier, ni somme remise.
#pragma once
#include "hnh_objets.hpp"

namespace trainer::hnh {

class Portefeuille {
public:
    static constexpr std::uint32_t kRelire = 2000, kArriver = 3000, kRemettre = 10000;  // relire la somme ; un don arrive ; une somme remise arrive
    static constexpr std::uint32_t kDebut = 60000;  // la premiere minute, le jeu peut remplir le sac plus tard que le menu ne le lit
    static constexpr std::uint32_t kPrevenu = 20000;  // decocher : le temps de confirmer
    static constexpr int kEssais = 60;              // au plus, un a chaque relecture : deux minutes, tant que le jeu est occupe

    std::function<void(const std::string&)> dire, noter;
    std::function<std::int64_t(const Ref&)> enTrop;  // ce que le compte BuckMe perdrait aussi (hnh_buckme.hpp)

    // Ou le choix se garde. Une ligne mal ecrite est laissee ; sans fichier, la case n'est pas cochee.
    void Fichier(std::string f) {
        fichier_ = std::move(f);
        veut_ = false;
        sacs_.clear();
        std::FILE* t = std::fopen(fichier_.c_str(), "rb");
        if (!t) return;
        char ligne[96];
        while (std::fgets(ligne, sizeof(ligne), t)) {
            unsigned sac = 0;
            long long somme = 0;
            int oui = 0;
            if (std::sscanf(ligne, "sans %d", &oui) == 1) veut_ = oui == 1;
            else if (std::sscanf(ligne, "sac %8X %lld", &sac, &somme) == 2 && sac && somme >= 0 && somme <= objets::kSansLimite && sacs_.size() < 8) LeSac(sac).somme = somme;
        }
        std::fclose(t);
    }

    // La case « Argent sans limite ». Rend ce qu'elle montre ensuite. L'argent qu'il a n'est jamais touche.
    // Decocher avec plus de 20 000 $, ce heros ou l'autre : le jeu les ramenerait a 20 000 $ en rechargeant. La premiere fois rien ne change,
    // et c'est dit ; une deuxieme fois dans les vingt secondes le fait.
    bool Choisir(const Ref& ped, bool sans) {
        if (!sans && sans_) {
            const std::uint32_t sien = objets::Sac(ped);
            std::int64_t plus = objets::Somme(ped);
            for (const Vu& v : sacs_)
                if (v.sac != sien) plus = std::max(plus, v.somme);
            const std::int64_t compte = enTrop ? enTrop(ped) : 0;
            if ((plus > objets::kLimiteDuJeu || compte > 0) && (!prevenu_ || image_ - prevenu_ > kPrevenu)) {
                prevenu_ = image_ ? image_ : 1;
                std::string m;
                if (plus > objets::kLimiteDuJeu)
                    m = Dit("Un de tes héros a ", "One of your heroes has ") + objets::Dollars(plus) + Dit(". Sans cette case, le jeu n'en gardera que ", ". Without this box, the game will keep only ") +
                        objets::Dollars(objets::kLimiteDuJeu) + Dit(" en rechargeant. ", " when it loads. ");
                if (compte > 0)
                    m += Dit("Sans cette case, ton compte BuckMe perdra ", "Without this box, your BuckMe account will lose ") + objets::Dollars(compte) + Dit(" en rechargeant. ", " when the game loads. ");
                dire(m + Dit("Décoche encore une fois pour le faire quand même…", "Untick it again to do it anyway…"));
                return true;
            }
        }
        prevenu_ = 0;
        const std::int32_t rc = objets::Limite(sans);
        if (rc != objets::kFait && rc != objets::kDeja) {
            dire(rc == objets::kPasEnvoye ? std::string(Dit("Portefeuille : le jeu ne veut pas, sa limite n'a pas changé.", "Wallet: the game refuses, its limit did not change."))
                                          : objets::Refus(Dit("Portefeuille : ", "Wallet: "), rc));
            return sans_;
        }
        sans_ = veut_ = sans;
        sacs_.clear();
        const std::int64_t s = objets::Somme(ped), max = objets::Maximum();
        if (sans) {
            Noter(ped, s);
            dire(Dit("Argent sans limite : jusqu'à ", "No money limit: up to ") + objets::Dollars(max) +
                 Dit(". Garde-la cochée, sinon le jeu ramène ton argent à ", ". Keep it ticked, or the game cuts your cash to ") + objets::Dollars(objets::kLimiteDuJeu) +
                 Dit(" en rechargeant.", " when it loads."));
        } else if (max > 0 && s > max) {
            dire(Dit("Limite remise : ", "Limit back: ") + objets::Dollars(max) + Dit(". Tes ", ". Your ") + objets::Dollars(s) +
                 Dit(" restent, mais le jeu les ramènera à ", " stay, but the game will cut them to ") + objets::Dollars(max) +
                 Dit(" au prochain chargement : dépense-les, ou recoche.", " at the next load: spend them, or tick again."));
        } else {
            dire(Dit("Limite remise : ", "Limit back: ") + objets::Dollars(max) + Dit(" au plus dans ton portefeuille.", " at most in your wallet."));
        }
        Garder();
        return sans_;
    }

    // A chaque image, avec un personnage. Toutes les deux secondes : la case suit ce que dit le jeu, la somme est notee. Vrai : c'est relu.
    bool Suite(const Ref& ped, std::uint32_t maintenant) {
        Image(maintenant);
        if (lu_ && maintenant - lu_ < kRelire) return false;
        lu_ = maintenant ? maintenant : 1;
        std::int64_t max = objets::Maximum();
        if (max <= 0) return false;  // le jeu charge, ou ce n'est pas celui que je connais
        if (veut_ && max < objets::kSansLimite && essais_ < kEssais) {  // le noyau n'a pas pu l'enlever avant la partie
            ++essais_;
            const std::int32_t rc = objets::Limite(true);
            max = objets::Maximum();
            if (essais_ == 1 || max >= objets::kSansLimite) noter("trainer: portefeuille : limite enlevee par le menu, le noyau ne l'avait pas fait : code " + std::to_string(rc) + ", maximum " + std::to_string(max));
        }
        sans_ = max >= objets::kSansLimite;
        const std::uint32_t sac = objets::Sac(ped);
        if (!sans_ || !veut_ || !sac || objets::SacDeMission(sac)) return true;
        const std::int64_t s = objets::Somme(ped);
        Vu& v = LeSac(sac);
        if (v.remise) {  // demandee : rien n'est note tant qu'elle n'est pas arrivee
            if (s == objets::kLimiteDuJeu && maintenant - v.remise < kRemettre) return true;
            v.remise = 0;
            if (s > objets::kLimiteDuJeu)
                dire(Dit("Argent : tes ", "Cash: your ") + objets::Dollars(s) + Dit(" sont remis, le jeu les avait ramenés à ", " are back, the game had cut them to ") +
                     objets::Dollars(objets::kLimiteDuJeu) + Dit(" en chargeant.", " while loading."));
        } else if (!v.vu) {
            if (!v.debut) {
                v.debut = maintenant ? maintenant : 1;
                noter("trainer: portefeuille : sac " + Code(sac) + " : " + std::to_string(s) + ", la derniere fois " + std::to_string(v.somme));
            }
            // Ramenee tout juste a la limite du jeu : c'est le chargement, le noyau n'a pas pu l'enlever a temps.
            if (v.somme > objets::kLimiteDuJeu && s == objets::kLimiteDuJeu && v.essais < kEssais) {
                ++v.essais;
                const std::int32_t rc = objets::Mettre(ped, objets::kArgent, static_cast<std::int32_t>(v.somme));
                if (rc != v.code) noter("trainer: portefeuille : rabotee au chargement, " + std::to_string(v.somme) + " a remettre : code " + std::to_string(rc) + " : " + objets::Raison(rc));
                v.code = rc;
                if (rc == objets::kFait) {
                    v.remise = maintenant ? maintenant : 1;
                    v.vu = true;
                }
                return true;
            }
            if (v.somme > objets::kLimiteDuJeu && s < objets::kLimiteDuJeu && maintenant - v.debut < kDebut) return true;  // la somme gardee n'est pas oubliee trop vite
        }
        v.vu = true;
        if (v.somme != s) {
            v.somme = s;
            Garder();
        }
        return true;
    }
    bool Sans() const { return sans_; }

    // La case « Argent toujours plein », tant qu'elle est cochee. Jusqu'au maximum du portefeuille ; sans limite, jusqu'a la plus grosse somme vue
    // depuis qu'elle est cochee. Une demande a la fois : la suivante attend que la somme ait monte, ou trois secondes.
    void Remplir(const Ref& ped, std::uint32_t maintenant) {
        Image(maintenant);
        const std::uint32_t sac = objets::Sac(ped);
        const std::int64_t max = objets::Maximum();
        if (!sac || objets::SacDeMission(sac) || max <= 0) return;  // pas de sac, celui qu'une mission prete, ou le jeu charge
        if (plein_.sac != sac) plein_ = Plein{sac};                 // chaque heros a le sien
        const std::int64_t s = objets::Somme(ped);
        if (plein_.attend && s <= plein_.avant && maintenant - plein_.quand < kArriver) return;
        plein_.attend = false;
        plein_.haut = std::max(plein_.haut, s);
        const std::int64_t cible = max < objets::kSansLimite ? max : std::clamp(plein_.haut, objets::kLimiteDuJeu, objets::kSansLimite);
        if (s >= cible) return;
        const std::int32_t rc = objets::Ajouter(ped, objets::kArgent, static_cast<std::int32_t>(cible - s));
        plein_.attend = true;  // refusee aussi : pas de nouvel essai avant trois secondes
        plein_.avant = s;
        plein_.quand = maintenant;
        noter("trainer: argent toujours plein : de " + std::to_string(s) + " a " + std::to_string(cible) + ", code " + std::to_string(rc) + " : " + objets::Raison(rc));
    }
    void Lacher() { plein_ = Plein{}; }

private:
    struct Vu {
        std::uint32_t sac = 0;
        std::int64_t somme = 0;
        bool vu = false;           // deja regarde depuis le lancement
        std::uint32_t debut = 0;   // quand il a ete regarde la premiere fois
        std::uint32_t remise = 0;  // quand la somme rabotee a ete redemandee ; 0 : rien en route
        int essais = 0;
        std::int32_t code = 0;  // la derniere reponse du jeu, pour ne pas la redire
    };
    struct Plein {
        std::uint32_t sac = 0;
        bool attend = false;
        std::int64_t avant = 0, haut = 0;
        std::uint32_t quand = 0;
    };
    // Une pause ou un chargement : ce temps ne compte pas, sinon un deuxieme don partirait alors que le premier arrive encore.
    void Image(std::uint32_t maintenant) {
        if (image_ && maintenant - image_ > 500) plein_.quand += maintenant - image_;
        image_ = maintenant;
    }
    Vu& LeSac(std::uint32_t sac) {
        for (Vu& v : sacs_)
            if (v.sac == sac) return v;
        sacs_.push_back(Vu{sac});
        return sacs_.back();
    }
    void Noter(const Ref& ped, std::int64_t s) {
        const std::uint32_t sac = objets::Sac(ped);
        if (!sac || objets::SacDeMission(sac)) return;
        Vu& v = LeSac(sac);
        v.somme = s;
        v.vu = true;
    }
    // La premiere ligne est celle que le noyau lit au lancement.
    void Garder() const {
        if (fichier_.empty()) return;
        std::FILE* f = std::fopen(fichier_.c_str(), "wb");
        if (!f) return;
        std::fprintf(f, "sans %d\n", veut_ ? 1 : 0);
        if (veut_)
            for (const Vu& v : sacs_) std::fprintf(f, "sac %08X %lld\n", v.sac, static_cast<long long>(v.somme));
        std::fclose(f);
    }

    std::string fichier_;
    bool veut_ = false, sans_ = false;  // ce que le joueur a choisi ; ce que dit le jeu
    std::uint32_t lu_ = 0, image_ = 0, prevenu_ = 0;
    int essais_ = 0;
    std::vector<Vu> sacs_;
    Plein plein_;
};

}  // namespace trainer::hnh
