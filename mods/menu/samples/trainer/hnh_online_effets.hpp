// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne, 1.17 : les effets qui durent, que l'hote allume pour un joueur ou pour tous, et ce que chacun en retient. Les fonctions sont dans
// hnh_online_hote.hpp. Lu par hnh_online_pouvoirs.hpp.
//
// Trois listes fermees de lignes du menu F4 : les interrupteurs (kTenues), les nombres (kNombres), les coups d'un instant (kCoups). Une ligne garde son
// rang pour toujours : c'est le contrat entre les PC. Rien d'ici ne touche a l'argent, aux missions, a la progression ni aux sauvegardes.
//
// « monde » : ce que l'hote regle pour lui dans F4 vaut alors pour tous, sans rien choisir. La rue de l'hote est deja celle de tous ceux qui sont avec lui
// (hnh_online_monde.hpp) : les passants et les voitures ne se reglent donc que chez celui qui mene la sienne, loin de l'hote. Ailleurs, ce serait des doubles.
#pragma once
#include "hnh_online_contexte.hpp"

#include <algorithm>
#include <array>
#include <cstdint>
#include <map>
#include <string>
#include <string_view>

namespace hnh_online::pouvoirs {

inline constexpr std::uint32_t kReponse = 0x4846u;                 // « HF » : ce que celui qui recoit repond a l'hote, fait ou pas
inline constexpr std::uint32_t kReponseOrdre = 0x01u;              // a un ordre
inline constexpr std::uint32_t kEtat = 0x20u;                      // dans la famille HM : ce qui est voulu ; dans HF : ce qui est vraiment allume
inline constexpr std::uint32_t kNombre = 0x21u;                    // dans la famille HM : un nombre de F4 pour cette place
inline bool Neuf() { static const bool oui = Niveau("HNH_HOTE1170", 1, 1) != 0; return oui; }  // 0 : comme la 1.16, des coups et aucune reponse

// La place de l'hote. Tout ce qui suit la demande ici, et nulle part ailleurs : le jour ou ce n'est plus toujours la premiere, une ligne change.
inline std::uint32_t LHote(const Contexte& c) { return c.hote; }
inline bool JeSuisLHote(const Contexte& c) { return c.ma_place == LHote(c); }
inline std::uint32_t LesAutres(const Contexte& c) {  // les places ou il y a quelqu'un, sauf celle de l'hote
    const std::uint32_t h = LHote(c);
    return h < HNH_JOUEURS ? c.presents & ((1u << HNH_JOUEURS) - 1) & ~(1u << h) : 0;
}
inline bool HoteLa(const Contexte& c) { const std::uint32_t h = LHote(c); return h < HNH_JOUEURS && (c.presents >> h & 1u); }

// `mission` : reste permis pendant une mission. Le jeu y tient le personnage, ses armes, la police et la rue : seul ce qui aide sans rien y changer passe.
struct Ligne {
    std::string_view id;  // la ligne du menu solo (trainer.hpp, « Tenir »)
    bool mission = false;
    bool volant = false;  // la voiture qu'il conduit ; passager, elle est a un autre
    bool monde = false;   // ce que l'hote a pour lui vaut pour tous
    bool rue = false;     // ... mais seulement chez celui qui mene sa rue
    bool apres = false;   // ... ou partout, et ne se rend que chez lui : la ou un autre mene, la foule commune tient cette fonction du jeu fermee
};
inline constexpr std::size_t kBits = 48;
inline constexpr std::size_t kBitDieu = 0, kBitBlesse = 1, kBitSaut = 2, kBitCourse = 3, kBitGel = 4, kBitPolice = 5, kBitPoids = 12;
inline constexpr std::array<Ligne, kBits> kTenues = [] {
    std::array<Ligne, kBits> t{};
    t[kBitDieu] = {"player.god", true};
    t[kBitBlesse] = {"player.nodamage", true};
    t[kBitSaut] = {"player.superjump", true};
    t[kBitCourse] = {"player.fastrun", true};
    t[kBitGel] = {"player.freeze", false};
    t[kBitPolice] = {"player.neverwanted", false};
    t[6] = {"player.autoheal", true};
    t[7] = {"player.keepvitals", true};
    t[8] = {"player.stamina", true};
    t[9] = {"player.breath", true};
    t[10] = {"player.noragdoll", true};
    t[11] = {"player.abilityfull", true};
    t[kBitPoids] = {"player.nogravity", false};
    t[13] = {"weapon.infclip", false};
    t[14] = {"weapon.autorefill", false};
    t[15] = {"weapon.keepdrop", false};
    t[16] = {"veh.seatbelt", true};
    t[24] = {"veh.god", true, true};
    t[25] = {"veh.autorepair", true, true};
    t[26] = {"veh.nogravity", false, true};
    t[32] = {"world.nocops", false, false, true, false, true};
    t[33] = {"world.notrains", false, false, true};
    t[34] = {"world.noboats", false, false, true, false, true};
    t[35] = {"time.pause", false, false, true};
    t[36] = {"world.holdtraffic", false, false, true, true};
    t[37] = {"world.holdpeds", false, false, true, true};
    t[38] = {"world.holdambient", false, false, true, true};
    return t;
}();
constexpr std::uint64_t Un(std::size_t bit) { return std::uint64_t{1} << bit; }
inline constexpr std::uint64_t kBitsConnus = [] {
    std::uint64_t b = 0;
    for (std::size_t k = 0; k < kBits; ++k) if (!kTenues[k].id.empty()) b |= Un(k);
    return b;
}();
inline constexpr std::uint64_t kBitsDuMonde = [] {
    std::uint64_t b = 0;
    for (std::size_t k = 0; k < kBits; ++k) if (kTenues[k].monde) b |= Un(k);
    return b;
}();
inline constexpr std::uint64_t kBitsDAvant = Un(kBitPolice + 1) - 1;          // sans « Pour » (HNH_POUR1170=0) : ceux de « Actions de l'hote »
inline constexpr std::uint64_t kInvincibles = Un(kBitDieu) | Un(kBitBlesse);  // les deux ensemble : avec la premiere seule, les coups des joueurs comptent encore
constexpr std::size_t RangTenue(std::string_view id) {  // kBits : pas dans la liste
    for (std::size_t k = 0; k < kBits; ++k) if (!id.empty() && kTenues[k].id == id) return k;
    return kBits;
}

inline bool PourTous() { static const bool oui = Niveau("HNH_POUR1170", 1, 1) != 0; return oui && Neuf(); }  // 0 : F4 ne sert qu'a l'hote, comme avant

// Un nombre de F4, dans l'unite du jeu, et ses bornes : le PC qui recoit refuse tout ce qui en sort.
struct Reglage {
    std::string_view id;
    float min = 0, max = 0;
    bool mission = false, volant = false, monde = false;
};
inline constexpr std::array<Reglage, 11> kNombres = {{
    {"player.maxhealth", 100, 1000},
    {"player.regen", 0, 20, true},
    {"player.moverate", 0.2f, 5, true},
    {"player.jumpheight", 2, 100, true},
    {"body.staminaup", 0, 10, true},
    {"body.staminadown", 0, 5, true},
    {"veh.power", 0.5f, 10, true, true},
    {"veh.maxspeed", 5, 300, true, true},
    {"time.clockspeed", 0.5f, 60, false, false, true},
    {"world.traffic", 0, 3, false, false, true},
    {"world.peds", 0, 3, false, false, true},
}};
constexpr std::size_t RangNombre(std::string_view id) {
    for (std::size_t k = 0; k < kNombres.size(); ++k) if (kNombres[k].id == id) return k;
    return kNombres.size();
}
struct Nombres {  // un bit par ligne de kNombres : celles qui ont une valeur ; les autres sont au jeu
    std::uint32_t la = 0;
    std::array<float, kNombres.size()> v{};
    bool A(std::size_t k) const { return la >> k & 1u; }
    void Mettre(std::size_t k, float x) { la |= 1u << k, v[k] = x; }
    void Oter(std::size_t k) { la &= ~(1u << k), v[k] = 0; }
};

// Un coup d'un instant, sur mon personnage, ou sur la voiture que je conduis. Les treize actions ont les leurs (hnh_online_pouvoirs.hpp).
struct Coup {
    std::string_view id;
    bool mission = false, volant = false;
};
inline constexpr std::array<Coup, 15> kCoups = {{
    {"player.extinguish", true},
    {"player.clean", true},
    {"player.jump"},
    {"player.launch"},
    {"player.abilitycharge", true},
    {"weapon.refill"},
    {"veh.clean", true, true},
    {"veh.fixtyres", true, true},
    {"veh.extinguish", true, true},
    {"veh.flip", true, true},
    {"veh.stop", false, true},
    {"veh.boost", false, true},
    {"veh.launch", false, true},
    {"veh.opendoors", true, true},
    {"veh.closedoors", true, true},
}};
constexpr std::size_t RangCoup(std::string_view id) {
    for (std::size_t k = 0; k < kCoups.size(); ++k) if (kCoups[k].id == id) return k;
    return kCoups.size();
}

// Pourquoi ce n'est pas fait, ou pas encore. Envoye : un rang garde son sens pour toujours.
enum class Raison : std::uint8_t { kRien, kCharge, kMission, kATerre, kScene, kPasAuVolant, kJeu, kTard, kVite, kEnVoiture, kEnRoute, kCombien };  // kEnRoute : la voiture donnee, le jeu la fait naitre

struct Seau {  // tant d'un coup, puis tant par seconde
    float jetons = 0;
    std::uint32_t ms = 0;
    bool Prendre(std::uint32_t t, float plein, float debit) {
        jetons = ms ? std::min(plein, jetons + static_cast<float>(t - ms) * debit / 1000.0f) : plein;
        ms = t ? t : 1;
        if (jetons < 1.0f) return false;
        jetons -= 1.0f;
        return true;
    }
};

// Ce que l'hote veut pour quelqu'un, garde par identite et jamais par place : il part et revient, un autre prend sa place, rien ne se melange.
struct Voulu {
    std::uint64_t propre = 0, sauf = 0;  // en plus de « tout le monde » ; et ce dont lui est excepte
    Nombres nombres;                     // de meme pour les nombres
    std::uint32_t nombresSauf = 0;
};
struct Compte {                                        // depuis la derniere ligne du journal
    unsigned demandes = 0, faits = 0, remis = 0;
    std::array<unsigned, static_cast<std::size_t>(Raison::kCombien)> refus{};
    std::uint32_t attente_ms = 0;
};
struct Effets {
    // ---- Chez celui qui recoit ; chez l'hote, pour ce qu'il demande a « tout le monde ».
    std::uint64_t voulu = 0, tenus = 0;            // ce que l'hote veut ici ; ce que j'ai allume pour lui
    std::uint64_t avant = 0;                       // ce qui etait voulu au passage d'avant
    std::uint64_t vrais = 0, refuses = 0, deja = 0, aRedire = 0;
    Raison raison = Raison::kRien;                 // pourquoi ce qui est voulu n'est pas encore allume
    bool su = false, vivant = true;                // l'hote m'a deja parle ; j'etais debout au passage d'avant
    std::uint32_t vuA = 0;                         // ce passage
    bool presse = false;                           // il reste une difference : l'image suivante, et non le passage suivant
    std::array<std::uint32_t, kBits> essaiA{};
    std::array<std::uint8_t, kBits> remises{};     // eteint par le jeu, rallume, encore eteint…
    std::uint64_t ditVrais = 0, ditRefuses = 0;
    Raison ditRaison = Raison::kRien;
    std::uint32_t ditA = 0, passeA = 0, jalonA = 0, giletA = 0;
    std::uint16_t gilet = 0;                       // sur mille
    struct Recu {                                  // un nombre de l'hote : ce qu'il veut, son numero d'ordre tant qu'il attend sa reponse, le dernier essai
        std::uint32_t numero = 0, recuA = 0, essaiA = 0;
        bool dit = false, mis = false, redire = false;
    };
    Nombres nombres;
    std::array<Recu, kNombres.size()> recus{};
    // ---- Chez tous : un bit par place que la police laisse tranquille. N'importe quel PC peut mener la rue : chacun doit le savoir.
    std::uint32_t proteges = 0;
    // ---- Chez l'hote.
    std::uint64_t tous = 0;                        // voulu pour tous, ceux qui arriveront compris
    std::uint64_t moiSauf = 0;                     // demande a tous, et que l'hote a eteint chez lui
    std::uint64_t monde = 0;                       // ce que l'hote a allume pour lui et qui vaut pour tous
    Nombres tousNombres, mondeNombres;
    std::map<std::string, Voulu> voulus;           // par identite ; « #1 » tant qu'elle n'est pas connue
    struct Chez {
        std::uint64_t vu = 0, dit = 0;             // ce que je veux lui dire ; ce que je lui ai dit
        std::uint64_t vrais = 0, refuses = 0;      // ce qu'il repond
        Raison raison = Raison::kRien;
        std::uint32_t changeA = 0, ditA = 0, arriveA = 0, reponduA = 0;
        bool parle = false, garde = false;         // je lui ai deja dit quelque chose ; la garde du reseau sait qu'il est invincible
        int vides = 0;
        Seau recus;
        struct Nombre {                            // un nombre : ce que je veux lui dire et depuis quand ; ce que je lui ai dit ; ce qu'il en repond
            bool vuLa = false, ditLa = false, repondu = false;
            float vu = 0, dit = 0;
            std::uint32_t changeA = 0, numero = 0, resultat = 0;
            Raison raison = Raison::kRien;
        };
        std::array<Nombre, kNombres.size()> nombres{};
        std::uint32_t nombreA = 0;                 // un nombre a la fois
    };
    std::array<Chez, HNH_JOUEURS> chez{};
    // ---- Partout.
    Compte compte;
    std::uint32_t compteA = 0;
};
// Ce qu'un joueur vient de repondre a l'hote.
struct Repondu {
    std::uint32_t de = 0, numero = 0;  // numero 0 : son etat vient de changer (Effets::chez)
    std::uint32_t resultat = 0;        // un Resultat (hnh_online_pouvoirs.hpp)
    Raison raison = Raison::kRien;
};

}  // namespace hnh_online::pouvoirs
