// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : les actions de l'hote sur un joueur ou sur tous. L'hote envoie un ordre court (HNH_EV_MESSAGE, famille HM) ; le PC qui le recoit le
// verifie, puis le fait chez lui, sur son propre personnage, avec les fonctions du menu solo (trainer.hpp, « Donner », « Tenir »), sans ouvrir ce
// menu a celui qui joue. Rien d'ici ne touche a l'argent, aux missions, a la progression ni aux sauvegardes.
//
// Un ordre : numero = 0x484D0000 | action ; a = la valeur ; b = son numero d'ordre (32 bits, jamais nul, toujours plus grand) ; pos = ou aller, pour
// « venir » seulement ; force = 0. Tout ce qui n'a pas exactement cette forme est refuse. Une action garde son numero pour toujours, et une version qui
// ne la connait pas l'ignore.
#pragma once
#include "hnh_online_contexte.hpp"

#include <algorithm>
#include <array>
#include <cmath>
#include <functional>
#include <utility>

namespace hnh_online::pouvoirs {

inline constexpr std::uint32_t kFamille = 0x484Du, kTous = 0xFFFFFFFFu;
inline constexpr std::uint32_t kEntreEssais = 250, kPatience = 12000;  // ms : un ordre qui ne peut pas encore se faire se redemande, puis s'oublie
inline constexpr float kRafale = 8, kDebit = 2;           // ce que je prends de l'hote : huit d'un coup, puis deux par seconde
inline constexpr float kPresses = 6, kParSeconde = 1.5f;  // ce que l'hote peut demander : un peu moins, pour que rien ne se perde en route
inline constexpr float kPresDeLHote = 100.0f;             // m : « venir » amene pres de l'hote, et nulle part ailleurs

enum class Action : std::uint16_t {
    kVenir = 1,       // pos
    kSoigner = 2,
    kGilet = 3,
    kArmes = 4,       // 0 : les armes et leurs munitions ; 1 : les munitions seules
    kInvincible = 5,  // 0 ou 1
    kRecherche = 6,   // 0 a 5 etoiles
    kReparer = 7,
    kVoiture = 8,     // le modele, 64 bits
    kSaut = 9,        // 0 ou 1
    kCourse = 10,     // 0 ou 1
    kGeler = 11,      // 0 ou 1
    kSortir = 12,
    kArreter = 13     // eteint tout ce que l'hote avait allume
};
inline constexpr std::size_t kActions = 14;  // le zero compris, qui n'est rien

// Au journal : « hnh_pouvoirs action=… resultat=… ».
enum class Resultat : std::uint32_t { kFait = 0, kAttend = 1, kMalEcrit = 2, kPasLHote = 3, kRejeu = 4, kRafale = 5, kPasMaintenant = 6, kRefuse = 7, kTropTard = 8 };

struct Ordre {
    Action action{};
    std::uint64_t valeur = 0;
    float pos[3] = {};
    std::uint32_t numero = 0;  // 0 : pas d'ordre
    std::uint32_t recu_ms = 0, essai_ms = 0, note_ms = 0;
};

constexpr bool Bascule(Action a) { return a == Action::kInvincible || a == Action::kSaut || a == Action::kCourse || a == Action::kGeler; }
// Eteindre est toujours pris, meme en rafale et en mission.
constexpr bool Eteint(const Ordre& o) { return o.action == Action::kArreter || (Bascule(o.action) && !o.valeur); }
// En mission, le jeu tient mon personnage, sa tenue, ses armes et ses voitures : seul ce qui l'aide sans rien y changer reste permis.
constexpr bool PasEnMission(Action a) {
    return a == Action::kVenir || a == Action::kGilet || a == Action::kArmes || a == Action::kRecherche || a == Action::kVoiture || a == Action::kGeler || a == Action::kSortir;
}
// « Tout le monde » comprend l'hote, sauf pour ce qui n'a pas de sens sur lui.
constexpr bool PourLHoteAussi(Action a) { return a != Action::kVenir && a != Action::kGeler; }
inline const char* Mot(Action a) {  // pour le temoin : sans accent, 23 lettres au plus
    static constexpr const char* kMots[kActions] = {"", "venir", "soigner", "gilet", "armes", "invincible", "recherche", "reparer", "voiture", "saut", "course", "geler", "sortir", "arreter"};
    return kMots[std::min<std::size_t>(static_cast<std::size_t>(a), kActions - 1)];
}

// Faux : ce n'est pas un ordre bien ecrit, ou une valeur sort de ses bornes.
inline bool Lire(const HnhEvenement& e, Ordre& o) {
    const std::uint32_t n = e.numero & 0xFFFFu;
    if (e.sorte != HNH_EV_MESSAGE || e.numero >> 16 != kFamille || !n || n >= kActions || !e.b || e.b >> 32 || e.force != 0.0f) return false;
    o = {};
    o.action = static_cast<Action>(n);
    o.valeur = e.a;
    o.numero = static_cast<std::uint32_t>(e.b);
    std::copy(e.pos, e.pos + 3, o.pos);
    if (o.action == Action::kVenir)
        return !o.valeur && std::isfinite(o.pos[0]) && std::isfinite(o.pos[1]) && std::isfinite(o.pos[2]) && std::fabs(o.pos[0]) <= 20000.0f && std::fabs(o.pos[1]) <= 20000.0f &&
               o.pos[2] >= -200.0f && o.pos[2] <= 3000.0f;
    if (o.pos[0] != 0.0f || o.pos[1] != 0.0f || o.pos[2] != 0.0f) return false;
    if (o.action == Action::kVoiture) return o.valeur != 0;  // si ce jeu a ce modele, et si c'est une voiture : juste avant de la faire (Executer)
    return o.valeur <= (o.action == Action::kRecherche ? 5u : Bascule(o.action) || o.action == Action::kArmes ? 1u : 0u);
}

// Ce que la page branche : ce module ne connait pas le menu, et son banc d'essai non plus.
struct Mains {
    std::function<Resultat(const Ordre&)> faire;       // sur mon personnage ; kAttend : pas encore, redemander
    std::function<void()> lacher;                      // eteint tout ce que l'hote avait allume
    std::function<void(const Ordre&, Resultat)> dire;  // un ordre vient de finir
    const void* aQui = nullptr;                        // la page qui les a posees
    bool hoteRefuse = false;                           // la bibliotheque dit que l'hote de cette partie n'a pas ce droit
};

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

struct Memoire {
    Mains mains;
    std::array<Ordre, kActions> attente{};  // un ordre par action : le plus neuf remplace celui qui attendait encore
    std::uint32_t dernier = 0;              // le dernier numero d'ordre pris de l'hote : rien ne s'execute deux fois
    Seau recus, presses;
    std::uint32_t place = 0, refus_ms = 0;
    bool connu = false, tenu = false;       // ma place est connue ; un effet qui dure a ete allume ici
    // Chez l'hote.
    std::uint32_t envoye = 0;               // le dernier numero d'ordre donne
    std::uint16_t donne[HNH_JOUEURS] = {};  // ce qu'il a allume chez chacun, un bit par action
    shvi_entity_ref duMenu{};               // ce que le menu a fait naitre en dernier ici, redit a chaque image : a personne d'autre d'y toucher
};
inline Memoire& M() { static Memoire m; return m; }
// Une voiture donnee par l'hote attend, vide, que son joueur monte : la foule partagee ne doit pas la prendre pour une voiture de passage.
inline const shvi_entity_ref& DuMenu() { return M().duMenu; }

inline void Eteindre(Memoire& m) { if (std::exchange(m.tenu, false) && m.mains.lacher) m.mains.lacher(); }
// Rien de ce que l'hote tenait ici ne reste, et rien n'attend plus.
inline void Lacher(Memoire& m) {
    m.attente = {};
    Eteindre(m);
}

inline Resultat Recevoir(const Contexte& c, Memoire& m, const HnhEvenement& e, Ordre& o) {
    if (!c.ma_place || c.ma_place >= HNH_JOUEURS || e.de || !(c.presents & 1u) || (e.vers != kTous && e.vers != c.ma_place) || m.mains.hoteRefuse) return Resultat::kPasLHote;
    if (!Lire(e, o)) return Resultat::kMalEcrit;
    if (m.dernier && static_cast<std::int32_t>(o.numero - m.dernier) <= 0) return Resultat::kRejeu;
    m.dernier = o.numero;
    if (!Eteint(o) && !m.recus.Prendre(c.temps_ms, kRafale, kDebit)) return Resultat::kRafale;
    return Resultat::kFait;
}

inline Resultat Executer(const Contexte& c, Memoire& m, Ordre& o) {
    if (!Eteint(o) && PasEnMission(o.action) && (c.etat[c.ma_place].drapeaux & HNH_EN_MISSION)) return Resultat::kPasMaintenant;
    if (o.action == Action::kVenir) {
        if (!c.frais[0]) return Resultat::kAttend;
        if (!(std::hypot(o.pos[0] - c.etat[0].pos[0], o.pos[1] - c.etat[0].pos[1], o.pos[2] - c.etat[0].pos[2]) <= kPresDeLHote)) return Resultat::kPasMaintenant;
    }
    if (o.action == Action::kVoiture && !Est("IS_MODEL_A_VEHICLE", o.valeur)) return Resultat::kRefuse;
    if (!o.note_ms || c.temps_ms - o.note_ms >= 2000) {  // un ordre qui attend ne remplit pas le temoin
        o.note_ms = c.temps_ms ? c.temps_ms : 1;
        Jalon(Morceau::kPouvoirs, Mot(o.action), c.temps_ms);
    }
    if (o.action == Action::kArreter) {
        o.valeur = m.tenu;  // pour ce qu'on en dit : y avait-il quelque chose a eteindre ?
        Eteindre(m);
        return Resultat::kFait;
    }
    if (!m.mains.faire) return Resultat::kRefuse;
    if (Bascule(o.action) && o.valeur) m.tenu = true;  // avant l'appel : meme a moitie allume, il s'eteindra
    return m.mains.faire(o);
}

// ---- Chez l'hote : ce qu'il demande.
// Un appui sur un bouton. Faux : trop vite, a dire au joueur.
inline bool Presser(std::uint32_t t) { return M().presses.Prendre(t, kPresses, kParSeconde); }
inline bool Donne(Action a, std::uint32_t place) { return place < HNH_JOUEURS && (M().donne[place] >> static_cast<unsigned>(a) & 1u); }
// Rend ce que rend hnh_online_envoyer_evenement : 0, l'ordre est parti. A « tous », l'hote le fait aussi chez lui : la bibliotheque ne renvoie jamais un
// evenement a celui qui l'envoie.
inline std::int32_t Demander(const Contexte& c, std::uint32_t vers, Action action, std::uint64_t valeur = 0, const float* pos = nullptr) {
    Memoire& m = M();
    if (!c.api || !c.api->envoyer_evenement || c.ma_place) return -4;
    HnhEvenement e{};
    e.sorte = HNH_EV_MESSAGE;
    e.vers = vers;
    e.numero = kFamille << 16 | static_cast<std::uint32_t>(action);
    if (pos) std::copy(pos, pos + 3, e.pos);
    e.a = valeur;
    e.b = std::max({m.envoye + 1, c.temps_ms, 1u});
    Ordre o;
    if (!Lire(e, o)) return -2;
    const std::uint32_t autres = c.presents & ((1u << HNH_JOUEURS) - 1) & ~1u, qui = vers == kTous ? autres : vers < HNH_JOUEURS ? 1u << vers & autres : 0;
    const bool aussiMoi = vers == kTous && PourLHoteAussi(action);
    if (!qui && !aussiMoi) return -5;
    if (qui)
        if (const std::int32_t r = c.api->envoyer_evenement(&e)) return r;
    m.envoye = o.numero;
    const auto bit = static_cast<std::uint16_t>(1u << static_cast<unsigned>(action));
    for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) {
        if (!(p ? qui >> p & 1u : aussiMoi)) continue;
        if (action == Action::kArreter) m.donne[p] = 0;
        else if (Bascule(action)) m.donne[p] = static_cast<std::uint16_t>(valeur ? m.donne[p] | bit : m.donne[p] & ~bit);
    }
    if (aussiMoi) {
        if (action == Action::kArreter) m.attente = {};
        o.recu_ms = c.temps_ms;
        m.attente[static_cast<std::size_t>(action)] = o;
    }
    return 0;
}

// ---- Ce que tout morceau offre (hnh_online_contexte.hpp).
inline void tout_retirer(Contexte&) {
    Memoire& m = M();
    Lacher(m);
    Mains mains = std::move(m.mains);
    m = Memoire{};
    m.mains = std::move(mains);
    m.mains.hoteRefuse = false;
}
inline void evenement(Contexte& c, const HnhEvenement& e) {
    Memoire& m = M();
    if ((e.sorte == HNH_EV_ARRIVEE || e.sorte == HNH_EV_DEPART) && e.de < HNH_JOUEURS) {
        m.donne[e.de] = 0;
        if (!e.de && c.ma_place) Lacher(m), m.dernier = 0;  // un autre hote compte ses ordres depuis le debut
        return;
    }
    if (e.sorte != HNH_EV_MESSAGE || e.numero >> 16 != kFamille) return;
    Ordre o;
    if (const Resultat r = Recevoir(c, m, e, o); r != Resultat::kFait) {  // au journal, mais pas mille fois
        if (!m.refus_ms || c.temps_ms - m.refus_ms >= 10000) {
            m.refus_ms = c.temps_ms ? c.temps_ms : 1;
            Noter("hnh_pouvoirs action=%u resultat=%u", static_cast<unsigned>(e.numero & 0xFFFFu), static_cast<unsigned>(r));
        }
        return;
    }
    // Rien ne se fait ici : a la sortie d'un chargement, les evenements gardes arrivent tous dans la meme image.
    o.recu_ms = c.temps_ms;
    if (o.action == Action::kArreter) m.attente = {};
    m.attente[static_cast<std::size_t>(o.action)] = o;
}
inline void tour(Contexte& c) {
    Memoire& m = M();
    if (std::exchange(m.connu, true) && m.place != c.ma_place) Lacher(m), m.dernier = 0;  // l'hote n'est plus le meme
    m.place = c.ma_place;
    if (c.ma_place && (!(c.presents & 1u) || m.mains.hoteRefuse)) Lacher(m);
    for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p)
        if (p != c.ma_place && !(c.presents >> p & 1u)) m.donne[p] = 0;
    Ordre* o = nullptr;  // le plus ancien de ceux qui sont prets : un seul par image
    for (Ordre& x : m.attente)
        if (x.numero && (!x.essai_ms || c.temps_ms - x.essai_ms >= kEntreEssais) && (!o || static_cast<std::int32_t>(x.numero - o->numero) < 0)) o = &x;
    if (!o) return;
    o->essai_ms = c.temps_ms ? c.temps_ms : 1;
    const Resultat r = Executer(c, m, *o);
    if (r == Resultat::kAttend && c.temps_ms - o->recu_ms < kPatience) return;
    const Ordre fini = std::exchange(*o, Ordre{});
    const Resultat dit = r == Resultat::kAttend ? Resultat::kTropTard : r;
    Noter("hnh_pouvoirs action=%u resultat=%u", static_cast<unsigned>(fini.action), static_cast<unsigned>(dit));
    if (m.mains.dire) m.mains.dire(fini, dit);
}
inline bool finir(std::uint32_t) { return false; }  // rien d'ici ne reste a retirer apres la fin

}  // namespace hnh_online::pouvoirs
