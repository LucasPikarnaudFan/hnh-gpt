// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : les degats realistes des vehicules (inclus par trainer.hpp).
//
// Chaque piece d'un vehicule (moteur, capot, phare, roue…) a une solidite : le degat qu'elle encaisse avant de casser. Le jeu sait la changer
// piece par piece, sur un seul vehicule (lu dans le programme, 0x2B795A0). Ici on la baisse, une fois : le meme choc use alors une plus grande
// part de la piece que le jeu a choisie, et rien ne tourne a chaque image.
//
// Aucun degat n'est jamais ecrit. La solidite posee reste toujours entre le degat deja pris et celle du jeu : la part usee d'une piece ne sort
// donc jamais de 0 a 1, meme en cochant sur une epave, et la voiture ne prend aucune forme que le jeu ne saurait pas faire. Rendre a une piece
// la solidite du jeu, au chiffre pres, efface le changement (0x2B79830). Le reservoir n'est pas dans la liste : pas d'incendie de plus.
#pragma once
#include "hnh_langue.hpp"

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <functional>
#include <iterator>
#include <string>
#include <utility>
#include <vector>

namespace trainer::hnh {

// Les fonctions du jeu qui n'ont pas de nom connu : elles ne sont que dans leur famille, pas dans « all ».
namespace jeu {
using shvi::nativedb::_UNNAMED::_0x127FAA37E18754BC;  // (vehicule, piece) -> sa solidite ; 0 : il n'a pas cette piece
using shvi::nativedb::_UNNAMED::_0x3AF90116C7183177;  // (vehicule, piece) -> le degat deja pris, dans la meme unite
using shvi::nativedb::_UNNAMED::_0xE328B8CEB1FC19FA;  // (vehicule, piece, solidite) : la changer sur ce vehicule seulement
using shvi::nativedb::MISC::_0xDDDB538E4C474272;      // () -> ce qu'a pose SET_MISSION_FLAG : une mission est en cours
}  // namespace jeu

namespace degats {

enum class Zone : std::uint8_t { kTole, kMoteur, kRoues };

// L'empreinte que le jeu donne a un nom de piece.
constexpr std::uint32_t Cle(std::string_view nom) {
    std::uint32_t h = 0;
    for (const char c : nom) {
        h += static_cast<std::uint8_t>(c);
        h += h << 10;
        h ^= h >> 6;
    }
    h += h << 3;
    h ^= h >> 11;
    return h + (h << 15);
}

struct Piece {
    const char* nom;
    Zone zone;
    std::uint32_t cle;
    constexpr Piece(const char* n, Zone z) : nom(n), zone(z), cle(Cle(n)) {}
};
// Les noms ecrits dans le programme (sa table des pieces de vehicule, et les scripts). Un vehicule n'en a qu'une partie : une piece absente
// repond 0 et on l'oublie. Jamais le reservoir.
inline constexpr Piece kPieces[] = {
    {"engine", Zone::kMoteur}, {"engineblock", Zone::kMoteur}, {"engine_l", Zone::kMoteur}, {"engine_r", Zone::kMoteur}, {"transmission", Zone::kMoteur},
    {"transmission_f", Zone::kMoteur}, {"transmission_m", Zone::kMoteur}, {"transmission_r", Zone::kMoteur}, {"gearbox", Zone::kMoteur},
    {"wheel_lf", Zone::kRoues}, {"wheel_rf", Zone::kRoues}, {"wheel_lr", Zone::kRoues}, {"wheel_rr", Zone::kRoues}, {"wheel_lm1", Zone::kRoues},
    {"wheel_rm1", Zone::kRoues}, {"wheel_lm2", Zone::kRoues}, {"wheel_rm2", Zone::kRoues}, {"wheel_lm3", Zone::kRoues}, {"wheel_rm3", Zone::kRoues},
    {"wheel_f", Zone::kRoues}, {"wheel_r", Zone::kRoues}, {"hub_lf", Zone::kRoues}, {"hub_rf", Zone::kRoues}, {"hub_lr", Zone::kRoues},
    {"hub_rr", Zone::kRoues}, {"hub_lm1", Zone::kRoues}, {"hub_rm1", Zone::kRoues}, {"hub_lm2", Zone::kRoues}, {"hub_rm2", Zone::kRoues},
    {"suspension_lf", Zone::kRoues}, {"suspension_rf", Zone::kRoues}, {"suspension_lr", Zone::kRoues}, {"suspension_rr", Zone::kRoues},
    {"suspension_lm", Zone::kRoues}, {"suspension_rm", Zone::kRoues}, {"swingarm", Zone::kRoues}, {"forks_u", Zone::kRoues}, {"forks_l", Zone::kRoues},
    {"bodyshell", Zone::kTole}, {"chassis", Zone::kTole}, {"bonnet", Zone::kTole}, {"boot", Zone::kTole}, {"bumper_f", Zone::kTole},
    {"bumper_r", Zone::kTole}, {"door_dside_f", Zone::kTole}, {"door_dside_r", Zone::kTole}, {"door_pside_f", Zone::kTole}, {"door_pside_r", Zone::kTole},
    {"door_l", Zone::kTole}, {"door_r", Zone::kTole}, {"wing_lf", Zone::kTole}, {"wing_rf", Zone::kTole}, {"wing_l", Zone::kTole}, {"wing_r", Zone::kTole},
    {"windscreen", Zone::kTole}, {"windscreen_r", Zone::kTole}, {"window_lf", Zone::kTole}, {"window_rf", Zone::kTole}, {"window_lm", Zone::kTole},
    {"window_rm", Zone::kTole}, {"window_lr", Zone::kTole}, {"window_rr", Zone::kTole}, {"headlight_l", Zone::kTole}, {"headlight_r", Zone::kTole},
    {"taillight_l", Zone::kTole}, {"taillight_r", Zone::kTole}, {"brakelight_l", Zone::kTole}, {"brakelight_r", Zone::kTole}, {"brakelight_m", Zone::kTole},
    {"indicator_lf", Zone::kTole}, {"indicator_rf", Zone::kTole}, {"indicator_lr", Zone::kTole}, {"indicator_rr", Zone::kTole},
    {"reversinglight_l", Zone::kTole}, {"reversinglight_r", Zone::kTole}, {"mirror_l", Zone::kTole}, {"mirror_r", Zone::kTole}, {"roof", Zone::kTole},
    {"spoiler", Zone::kTole}, {"grill", Zone::kTole}, {"exhaust", Zone::kTole}, {"exhaust_2", Zone::kTole},
};
inline constexpr std::size_t kNoms = std::size(kPieces);

// Ce que le joueur regle, en pour cent. Force 100 : comme le jeu. Les parts : combien de cette force prend chaque zone.
struct Reglage {
    int force = 200, tole = 100, moteur = 50, roues = 50;
    bool operator==(const Reglage&) const = default;
};
inline constexpr int kForceMax = 300;

// De 1 (comme le jeu) a 3 : le meme choc compte tant de fois plus.
inline float Facteur(const Reglage& r, Zone z) {
    const int part = std::clamp(z == Zone::kMoteur ? r.moteur : z == Zone::kRoues ? r.roues : r.tole, 0, 100);
    return 1.0f + static_cast<float>(std::clamp(r.force, 100, kForceMax) - 100) * static_cast<float>(part) / 10000.0f;
}
// La solidite a poser : ce que la piece peut encore prendre est divise par le facteur, ce qu'elle a deja pris ne bouge pas. Jamais sous le
// degat deja pris, jamais au-dessus de celle du jeu ; une piece deja cassee, ou un nombre qui n'en est pas un, garde celle du jeu.
inline float Solidite(float origine, float pris, float facteur) {
    if (!(facteur > 1.0f) || !(pris >= 0.0f) || !(pris < origine)) return origine;
    return std::clamp(pris + (origine - pris) / facteur, pris, origine);
}
inline bool Pareil(float a, float b) { return std::fabs(a - b) <= 0.0001f * std::max(1.0f, std::fabs(b)); }

}  // namespace degats

class Degats {
public:
    // Une voiture proche se prend a moins de 40 metres et se laisse au-dela de 60, six a la fois ; la liste se refait toutes les trois
    // secondes, par tranches : au plus 24 vehicules mesures, ou 24 pieces cherchees ou rendues, par image.
    static constexpr float kPres = 40.0f, kLoin = 60.0f;
    static constexpr std::size_t kVoisines = 6, kParImage = 24, kRonde = 4;
    static constexpr std::uint32_t kRefaire = 3000;

    std::function<void(const std::string&)> dire, noter;
    std::function<bool(const char*)> existe;  // une fonction du jeu est-elle la ?
    degats::Reglage reglage;                  // ce que montrent les lignes du menu

    // Le vehicule du joueur, toutes les 750 ms. Presque rien a faire quand rien n'a change. Vrai : il vient d'etre regle pour la premiere fois.
    bool Suivre(const Ref& veh) {
        if (DeLaMission(veh)) {
            Laisser();
            if (!Same(interdite_, veh)) {
                dire(Dit("Dégâts réalistes : cette voiture sert à la mission, elle garde ceux du jeu.", "Realistic damage: the mission needs this car, it keeps the game's."));
                noter("trainer: degats : voiture laissee au jeu (drapeau de mission leve, et elle est a un script)");
            }
            interdite_ = veh;
            return false;
        }
        interdite_ = Ref{};
        if (!Same(voiture_.qui, veh)) {
            Laisser();
            Prendre(veh);
        }
        Mettre(voiture_);
        if (voiture_.sonde >= degats::kNoms) {
            Relire(voiture_, kRonde);
            return false;
        }
        Chercher(voiture_, degats::kNoms);
        Raconter(voiture_);
        if (voiture_.pieces.empty()) dire(Dit("Dégâts réalistes : rien à régler sur ce véhicule.", "Realistic damage: nothing to set on this vehicle."));
        return !voiture_.pieces.empty();
    }
    // La sienne redevient celle du jeu.
    void Laisser() {
        Rendre(voiture_, degats::kNoms);
        voiture_ = Voiture{};
    }

    // Les voitures proches, une petite tranche de travail par image.
    void Voisines(const Ref& joueur, const Ref& sienne, std::uint32_t maintenant) {
        if (rang_ < tous_.size()) return Mesurer(joueur, sienne);
        for (std::size_t k = 0; k < voisines_.size(); ++k) {
            Voiture& v = voisines_[k];
            if (!v.partie && v.sonde >= degats::kNoms && v.reglage == reglage) continue;
            if (v.partie || !Existe(v.qui)) {
                if (Rendre(v, kParImage)) voisines_.erase(voisines_.begin() + static_cast<std::ptrdiff_t>(k));
            } else if (v.sonde < degats::kNoms) {
                Chercher(v, kParImage);
            } else {
                Mettre(v);
            }
            return;
        }
        if (faite_ && maintenant - faite_ < kRefaire) return;
        faite_ = maintenant ? maintenant : 1;
        tous_.resize(512);
        const int n = shvi::world_get_all(SHVI_ENTITY_VEHICLE, tous_.data(), static_cast<int>(tous_.size()));
        tous_.resize(static_cast<std::size_t>(std::clamp(n, 0, static_cast<int>(tous_.size()))));
        rang_ = 0;
        pres_.clear();
    }
    void LaisserVoisines() {
        for (Voiture& v : voisines_) Rendre(v, degats::kNoms);
        voisines_.clear();
        tous_.clear();
        pres_.clear();
        rang_ = 0;
        faite_ = 0;
    }

    // Pour les essais et le journal.
    std::size_t Pieces() const { return voiture_.pieces.size(); }
    std::size_t CombienDeVoisines() const { return voisines_.size(); }

private:
    struct Reglee { const degats::Piece* piece; float origine, mise, pris; };  // sa solidite dans le jeu, la notre, son degat quand on l'a posee
    struct Voiture {
        Ref qui{};
        degats::Reglage reglage;
        std::size_t sonde = 0;  // le prochain nom a chercher
        std::size_t ronde = 0;  // la prochaine piece a relire
        std::vector<Reglee> pieces;
        bool partie = false;    // trop loin : a rendre
    };

    static std::int32_t C(const Reglee& p) { return static_cast<std::int32_t>(p.piece->cle); }
    static bool Existe(const Ref& r) { return Valid(r) && A::DOES_ENTITY_EXIST(r); }
    // Une mission en cours, et cette voiture est a un script : elle compte peut-etre sur sa solidite. Hors mission, un script tient aussi la
    // voiture personnelle : ce n'est pas une raison de refuser.
    bool DeLaMission(const Ref& veh) const { return existe("_0xDDDB538E4C474272") && jeu::_0xDDDB538E4C474272() && A::IS_ENTITY_A_MISSION_ENTITY(veh); }

    // Celle ou il monte etait peut-etre une voisine deja reglee : garder ce qu'on sait d'elle, sinon notre solidite passerait pour celle du jeu.
    void Prendre(const Ref& veh) {
        const auto it = std::find_if(voisines_.begin(), voisines_.end(), [&](const Voiture& v) { return Same(v.qui, veh); });
        if (it != voisines_.end()) {
            voiture_ = std::move(*it);
            voiture_.partie = false;
            voisines_.erase(it);
        } else {
            voiture_ = Voiture{};
            voiture_.qui = veh;
            voiture_.reglage = reglage;
        }
    }
    // Un curseur a bouge : chaque piece prend sa nouvelle solidite, calculee depuis celle du jeu.
    void Mettre(Voiture& v) const {
        if (v.reglage == reglage) return;
        v.reglage = reglage;
        for (Reglee& p : v.pieces) Regler(v, p);
    }
    static void Regler(const Voiture& v, Reglee& p) {
        p.pris = jeu::_0x3AF90116C7183177(v.qui, C(p));
        const float s = degats::Solidite(p.origine, p.pris, degats::Facteur(v.reglage, p.piece->zone));
        if (s == p.mise) return;
        p.mise = s;
        jeu::_0xE328B8CEB1FC19FA(v.qui, C(p), s);
    }
    static void Chercher(Voiture& v, std::size_t auPlus) {
        for (; auPlus && v.sonde < degats::kNoms; --auPlus, ++v.sonde) {
            const degats::Piece& piece = degats::kPieces[v.sonde];
            const float s = jeu::_0x127FAA37E18754BC(v.qui, static_cast<std::int32_t>(piece.cle));
            if (!std::isfinite(s) || !(s > 0.0f)) continue;
            v.pieces.push_back({&piece, s, s, 0.0f});
            Regler(v, v.pieces.back());
        }
    }
    // Quelques pieces a chaque fois, l'une apres l'autre. Le jeu a pu reparer la voiture ou lui rendre ses solidites : on repart de la. Une
    // solidite qui n'est ni la notre ni celle d'avant a ete choisie par quelqu'un d'autre (une mission) : la piece est a lui, on n'y touche plus.
    void Relire(Voiture& v, std::size_t combien) {
        for (combien = std::min(combien, v.pieces.size()); combien && !v.pieces.empty(); --combien) {
            if (v.ronde >= v.pieces.size()) v.ronde = 0;
            Reglee& p = v.pieces[v.ronde];
            const float lue = jeu::_0x127FAA37E18754BC(v.qui, C(p));
            if (!degats::Pareil(lue, p.mise)) {
                if (!degats::Pareil(lue, p.origine)) {
                    v.pieces.erase(v.pieces.begin() + static_cast<std::ptrdiff_t>(v.ronde));
                    continue;
                }
                p.mise = p.origine;
                Regler(v, p);
            } else {
                const float pris = jeu::_0x3AF90116C7183177(v.qui, C(p));
                if (pris < p.pris) Regler(v, p);
                else if (pris > p.pris) Choc(p, pris);
            }
            ++v.ronde;
        }
    }
    // Rendre, au plus `auPlus` pieces a la fois : ce qui porte encore notre solidite reprend celle du jeu. Vrai : tout est rendu.
    static bool Rendre(Voiture& v, std::size_t auPlus) {
        if (!v.pieces.empty() && !Existe(v.qui)) v.pieces.clear();
        for (; auPlus && !v.pieces.empty(); --auPlus) {
            const Reglee p = v.pieces.back();
            v.pieces.pop_back();
            if (p.mise != p.origine && degats::Pareil(jeu::_0x127FAA37E18754BC(v.qui, C(p)), p.mise)) jeu::_0xE328B8CEB1FC19FA(v.qui, C(p), p.origine);
        }
        return v.pieces.empty();
    }

    // Une tranche de la liste : a quelle distance. Au bout : lesquelles laisser, lesquelles prendre, la plus proche d'abord.
    void Mesurer(const Ref& joueur, const Ref& sienne) {
        const Vec3 moi = A::GET_ENTITY_COORDS(joueur, true);
        for (std::size_t k = 0; k < kParImage && rang_ < tous_.size(); ++k, ++rang_) {
            const Ref& q = tous_[rang_];
            if (Same(q, sienne) || Same(q, voiture_.qui) || !Existe(q)) continue;  // la liste a quelques images : un vehicule a pu partir
            const float d = Dist2(A::GET_ENTITY_COORDS(q, false), moi);
            if (d <= kLoin * kLoin) pres_.emplace_back(d, q);
        }
        if (rang_ < tous_.size()) return;
        std::sort(pres_.begin(), pres_.end(), [](const auto& a, const auto& b) { return a.first < b.first; });
        for (Voiture& v : voisines_) v.partie = std::none_of(pres_.begin(), pres_.end(), [&](const auto& p) { return Same(p.second, v.qui); });
        for (const auto& [d, q] : pres_) {
            if (voisines_.size() >= kVoisines || d > kPres * kPres) break;
            if (std::any_of(voisines_.begin(), voisines_.end(), [&r = q](const Voiture& v) { return Same(v.qui, r); }) || A::IS_ENTITY_A_MISSION_ENTITY(q)) continue;
            Voiture v;
            v.qui = q;
            v.reglage = reglage;
            voisines_.push_back(std::move(v));
        }
    }

    // Au journal : les pieces trouvees et leurs solidites, une fois par voiture ; puis les premiers chocs, pour savoir ce que vaut un choc.
    void Raconter(const Voiture& v) const {
        const degats::Reglage& r = v.reglage;
        noter("trainer: degats : " + std::to_string(v.pieces.size()) + " pieces sur " + std::to_string(degats::kNoms) + ", force " + std::to_string(r.force) + " % (tole " +
              std::to_string(r.tole) + ", moteur " + std::to_string(r.moteur) + ", roues " + std::to_string(r.roues) + "), a un script : " +
              (A::IS_ENTITY_A_MISSION_ENTITY(v.qui) ? "oui" : "non"));
        std::string l;
        for (const Reglee& p : v.pieces) {
            if (!l.empty()) l += ", ";
            l += std::string(p.piece->nom) + " " + Court(p.origine) + ">" + Court(p.mise);
            if (p.pris > 0.0f) l += " (pris " + Court(p.pris) + ")";
            if (l.size() < 500 && &p != &v.pieces.back()) continue;
            noter("trainer: degats : " + l);
            l.clear();
        }
    }
    void Choc(Reglee& p, float pris) {
        if (chocs_ < 60) {
            ++chocs_;
            noter("trainer: degats : choc, " + std::string(p.piece->nom) + " +" + Court(pris - p.pris) + ", en tout " + Court(pris) + " sur " + Court(p.mise) +
                  " (jeu " + Court(p.origine) + ")");
        }
        p.pris = pris;
    }
    static std::string Court(float v) {
        char b[32];
        std::snprintf(b, sizeof(b), "%.4g", static_cast<double>(v));
        return b;
    }

    Voiture voiture_;                             // celle du joueur
    Ref interdite_{};                             // une voiture de mission : dit une fois
    std::vector<Voiture> voisines_;
    std::vector<Ref> tous_;                       // la liste en cours de mesure
    std::vector<std::pair<float, Ref>> pres_;
    std::size_t rang_ = 0;
    std::uint32_t faite_ = 0;                     // quand la derniere liste a ete demandee
    int chocs_ = 0;
};

}  // namespace trainer::hnh
