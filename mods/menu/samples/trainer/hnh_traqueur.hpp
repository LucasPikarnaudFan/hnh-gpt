// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : les voitures sans traqueur (inclus par trainer.hpp, apres hnh_garage.hpp).
//
// Dans ce jeu le traqueur est une PIECE montee sur la voiture, a l'emplacement « tracker » : integre, avance, militaire ou d'avion. Les
// versions toutes faites du jeu en portent un, ou non (698 sur 3 887). « A moi » et « volee » n'y changent rien : ces deux fonctions
// n'ecrivent qu'un drapeau chacune (0x213B6F0, 0x4A9CFF0) et ne touchent pas aux pieces. On l'enleve donc comme un atelier : lire la piece
// de l'emplacement, l'enlever, relire. Elle est retenue, pour etre remise quand le joueur decoche la case.
//
// Une voiture suivie est relue souvent pendant ses dix premieres secondes (le jeu peut poser ses pieces un peu apres elle), puis de loin en
// loin : si le jeu remet un traqueur, il repart, et le journal le dit. Rien pendant un chargement ou une scene ; une voiture prise dans la
// rue est laissee tranquille pendant une mission.
//
// Lu dans le programme du jeu (Xbox 1.0.2.1, horodatage 1794606036), jamais essaye en jeu.
#pragma once
#include "hnh_garage.hpp"
#include "hnh_langue.hpp"

#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <functional>
#include <string>
#include <utility>
#include <vector>

namespace trainer::hnh {

class Traqueur {
public:
    static constexpr std::uint32_t kEmplacement = 0x8C570222u;  // « tracker »
    static constexpr std::uint32_t kSouvent = 500, kRarement = 5000, kDebut = 10000, kPatience = 5000, kAvantDeDire = 1500;
    static constexpr std::size_t kVoitures = 32;
    static constexpr int kFois = 8;  // une piece que le jeu remet sans cesse : on n'insiste pas

    std::function<void(const std::string&)> dire, noter;
    std::function<bool(const char*)> existe;     // une fonction du jeu est-elle la ?
    std::function<bool()> occupe;                // un chargement, une cinematique
    std::function<bool()> mission;               // une mission est en cours, ou on ne sait pas
    std::function<bool(const Ref&)> vivante;     // ce vehicule existe-t-il encore ?

    bool Pret() const { return existe && existe(garage::kLireLaPiece) && existe(garage::kEnlever) && existe(garage::kMonter); }
    bool Actif() const { return actif_; }        // les voitures que le menu fait apparaitre
    bool Partout() const { return partout_; }    // et celles que le joueur prend
    std::size_t Suivies() const { return suivies_.size(); }

    // Le choix du joueur, garde d'une partie a l'autre : deux chiffres. Pas de fichier : la premiere case est cochee, pas l'autre.
    void Fichier(std::string chemin) {
        fichier_ = std::move(chemin);
        std::FILE* f = std::fopen(fichier_.c_str(), "rb");
        if (!f) return;
        char l[32] = {};
        int a = 1, p = 0;
        if (std::fgets(l, sizeof(l), f) && std::sscanf(l, "%d %d", &a, &p) == 2) {
            actif_ = a != 0;
            partout_ = actif_ && p != 0;  // « aussi » : sans la premiere, la seconde n'a pas de sens
        }
        std::fclose(f);
    }

    // Ce qu'une case change : les voitures qu'elle ne couvre plus retrouvent leur traqueur, les autres sont regardees tout de suite.
    void Regler(bool actif, bool partout) {
        int remis = 0;
        bool plusTard = false;
        for (Suivie& s : suivies_) {
            if (Couverte(s, actif_, partout_) && !Couverte(s, actif, partout)) {
                if (s.enleve && ((occupe && occupe()) || (s.rue && mission && mission()))) plusTard = true;
                else if (Remettre(s)) ++remis;
            }
            s.relireA = now_;
        }
        actif_ = actif;
        partout_ = partout;
        Ecrire();
        if (remis) dire(Dit("Traqueurs remis : ", "Trackers put back: ") + std::to_string(remis) + ".");
        else if (plusTard) dire(Dit("Pas maintenant : coche puis décoche après la scène ou la mission.", "Not now: tick then untick after the scene or the mission."));
    }

    // Une voiture que le menu vient de faire apparaitre, ou (`rue`) que le joueur vient de prendre.
    void Suivre(const Ref& v, bool rue) {
        if (!Valid(v)) return;
        const std::uint64_t modele = ModelOf(v);
        for (Suivie& s : suivies_)
            if (Meme(s.ref, v) && s.modele == modele) {
                s.rue = s.rue && rue;
                return;
            }
        if (suivies_.size() >= kVoitures) suivies_.erase(suivies_.begin());
        Suivie s;
        s.ref = v;
        s.modele = modele;
        s.rue = rue;
        s.vueA = s.relireA = now_;
        suivies_.push_back(s);
    }

    // A chaque image. `permis` : les lignes a l'essai ne sont pas cachees ; sinon plus rien ne part.
    void Suite(const Ref& veh, bool dedans, std::uint32_t maintenant, bool permis) {
        now_ = maintenant;
        if (!permis || !actif_ || (suivies_.empty() && !partout_) || !Pret()) return;
        if (partout_ && dedans && now_ - rueA_ >= kSouvent) {
            rueA_ = now_;
            if (!Connue(veh) && !(mission && mission())) Suivre(veh, true);
        }
        for (std::size_t k = 0; k < suivies_.size();) {
            Suivie& s = suivies_[k];
            if (static_cast<std::int32_t>(now_ - s.relireA) < 0) { ++k; continue; }
            if (!vivante || !vivante(s.ref) || ModelOf(s.ref) != s.modele) {
                suivies_.erase(suivies_.begin() + static_cast<std::ptrdiff_t>(k));
                continue;
            }
            if (!Couverte(s, actif_, partout_) || (s.rue && mission && mission())) s.relireA = now_ + kRarement;
            else if (occupe && occupe()) s.relireA = now_ + kSouvent;
            else Regarder(s);
            ++k;
        }
    }

private:
    struct Suivie {
        Ref ref{};
        std::uint64_t modele = 0;
        bool rue = false;           // prise par le joueur, pas apparue par le menu
        std::uint32_t vueA = 0, relireA = 0, demandeA = 0;
        std::uint32_t enleve = 0;   // le traqueur qu'elle avait ; 0 : le menu ne lui en a pas enleve
        int fois = 0;
        bool attend = false;        // demande partie, pas encore relue
        bool refuse = false;        // le jeu n'a pas voulu, ou le remet toujours
        bool aDire = false, dite = false;
    };

    static bool Meme(const Ref& a, const Ref& b) { return a.lo == b.lo && a.hi == b.hi; }
    static bool Couverte(const Suivie& s, bool actif, bool partout) { return actif && (partout || !s.rue); }
    bool Connue(const Ref& v) const {
        return std::any_of(suivies_.begin(), suivies_.end(), [&v](const Suivie& s) { return Meme(s.ref, v); });
    }

    void Regarder(Suivie& s) {
        const std::uint32_t la = garage::Montee(s.ref, kEmplacement);
        if (!la) {
            if (s.attend) {
                s.attend = false;
                s.aDire = !s.dite;
                noter("trainer: traqueur : " + Code(s.enleve) + " enleve");
            }
            if (s.aDire && now_ - s.vueA >= kAvantDeDire) {  // pas par-dessus « il est la »
                s.aDire = false;
                s.dite = true;
                dire(Dit("Cette voiture avait un traqueur : il est enlevé.", "This car had a tracker: it is gone."));
            }
        } else if (s.attend) {
            if (now_ - s.demandeA >= kPatience) {
                s.attend = false;
                s.refuse = true;
                noter("trainer: traqueur : le jeu n'a pas enleve " + Code(la));
                dire(Dit("Le jeu a refusé d'enlever le traqueur de cette voiture.", "The game refused to take the tracker off this car."));
            }
        } else if (!s.refuse) {
            if (++s.fois > kFois) {
                s.refuse = true;
                noter("trainer: traqueur : " + Code(la) + " revient toujours, on le laisse");
            } else {
                noter("trainer: traqueur : " + Code(la) + " sur " + std::string(s.rue ? "une voiture prise" : "une voiture apparue") + ", on l'enleve (" + std::to_string(s.fois) + ")");
                s.enleve = la;
                s.attend = true;
                s.demandeA = now_;
                garage::Enlever(s.ref, la);
            }
        }
        s.relireA = now_ + (s.attend || s.aDire || now_ - s.vueA < kDebut ? kSouvent : kRarement);
    }

    // Vrai : un traqueur est reparti sur la voiture. Elle reste suivie, comme si elle venait d'arriver.
    bool Remettre(Suivie& s) {
        const std::uint32_t piece = s.enleve;
        s.enleve = 0;
        s.fois = 0;
        s.attend = s.refuse = s.aDire = s.dite = false;
        if (!piece || !Pret() || !vivante || !vivante(s.ref) || ModelOf(s.ref) != s.modele || garage::Montee(s.ref, kEmplacement)) return false;
        noter("trainer: traqueur : " + Code(piece) + " remis");
        garage::Monter(s.ref, piece);
        return true;
    }

    void Ecrire() const {
        if (fichier_.empty()) return;
        std::FILE* f = std::fopen(fichier_.c_str(), "wb");
        if (!f) return noter("trainer: traqueur : impossible d'ecrire " + fichier_);
        std::fprintf(f, "%d %d\n", actif_ ? 1 : 0, partout_ ? 1 : 0);
        std::fclose(f);
    }

    std::vector<Suivie> suivies_;
    std::string fichier_;
    std::uint32_t now_ = 0, rueA_ = 0;
    bool actif_ = true, partout_ = false;
};

}  // namespace trainer::hnh
