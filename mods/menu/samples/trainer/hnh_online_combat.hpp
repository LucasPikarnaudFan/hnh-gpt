// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : se frapper et se tirer dessus entre joueurs, la mort, et le temps qu'il fait chez l'hote.
//
// La regle : celui qui touche mesure ce que le personnage de l'autre a perdu chez lui, lui rend aussitot sa sante, et le dit a ce joueur. Un
// seul PC retire de la vie, celui du joueur touche, une seule fois. Ce qui decide (`regles`) ne touche pas au jeu et s'essaie sans lui ; ce
// qui touche au jeu passe par `JeuReel`, que les essais remplacent. Sans partie en ligne (`Contexte::api` nul), rien ne tourne.
#pragma once
#include "hnh_meteo.hpp"
#include "hnh_online_contexte.hpp"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <iterator>
#include <type_traits>

#include "shvi/shvi.h"

namespace hnh_online::combat {

using Poignee = shvi_entity_ref;  // un personnage du jeu : 16 octets
struct Point { float x = 0, y = 0, z = 0; };

namespace regles {

constexpr std::uint32_t kTous = 0xFFFFFFFFu;
constexpr float kPleine = 1000.0f;                         // la sante, sur 1000
constexpr float kPlafondCoup = 150.0f, kPlafondTir = 450.0f;  // le plus qu'un coup, ou une balle, peut retirer
constexpr float kPorteeCoup = 6.0f, kPorteeTir = 350.0f;   // metres ; les positions recues ont environ 100 ms de retard
constexpr std::uint32_t kFenetreMs = 1000;                 // sur une seconde, d'un meme joueur, au plus :
constexpr int kParFenetre = 20;                            //   tant de touches
constexpr float kPlafondFenetre = 1200.0f;                 //   et tant de sante
constexpr std::uint32_t kRepitMs = 3000;                   // apres un retour a la vie, personne ne me blesse
constexpr std::uint32_t kTirMs = 90;                       // au plus un tir montre tous les tant
constexpr std::uint32_t kMontreMs = 60;                    // et ici, d'un meme joueur, pas plus souvent, quoi qu'il envoie
constexpr std::uint32_t kRappelMs = 10000;                 // l'hote redit l'heure et le temps
constexpr int kJour = 86400;

enum class Genre : std::uint32_t { kCoup = 1, kTir = 2 };
enum class Refus { kAucun, kInterdit, kMalFait, kDouble, kMort, kRepit, kLoin, kTropVite };

inline float Distance(const Point& a, const Point& b) {
    const float x = a.x - b.x, y = a.y - b.y, z = a.z - b.z;
    return std::sqrt(x * x + y * y + z * z);
}
inline bool Fini(const Point& p) { return std::isfinite(p.x) && std::isfinite(p.y) && std::isfinite(p.z); }
inline float Plafond(Genre g) { return g == Genre::kCoup ? kPlafondCoup : kPlafondTir; }

// Ce que le pantin a perdu, sur 1000 de sa vraie sante, plafonne. Zero : rien a dire a personne.
inline float Perte(int avant, int apres, int vraie, Genre g) {
    if (vraie <= 0 || apres >= avant) return 0.0f;
    const float p = static_cast<float>(avant - std::max(apres, 0)) * kPleine / static_cast<float>(vraie);
    return std::isfinite(p) ? std::min(p, Plafond(g)) : 0.0f;
}
// Ma sante apres ce coup. Tout coup accepte retire au moins un point ; a zero, le jeu me fait mourir comme d'habitude.
inline int Reste(int sante, int maximum, float force) {
    if (sante <= 0 || maximum <= 0 || !(force > 0.0f)) return std::max(sante, 0);
    const int perdu = std::max(1, static_cast<int>(std::lround(std::min(force, kPleine) * static_cast<float>(maximum) / kPleine)));
    return std::max(0, sante - perdu);
}

// Ce que je sais d'un envoyeur : son dernier numero, et ce qu'il m'a pris depuis moins d'une seconde.
struct Envoyeur {
    std::uint32_t dernier = 0, debut = 0;
    int touches = 0;
    float pris = 0.0f;
};
struct Recu {
    std::uint32_t suite = 0;
    Genre genre = Genre::kCoup;
    float force = 0.0f;
    Point de;      // la ou il etait en frappant
};
struct Moi {
    bool vivant = true, permis = true;
    std::uint32_t maintenant = 0, revenu = 0;  // revenu : quand je suis revenu a la vie ; 0 : jamais mort
    Point ici;
};
// Un numero vu ne repasse jamais, meme si le coup est refuse. La force rendue est celle a appliquer.
inline Refus Juger(Envoyeur& e, const Recu& r, const Moi& m, const Point* chezMoi, float* force) {
    *force = 0.0f;
    if (r.genre != Genre::kCoup && r.genre != Genre::kTir) return Refus::kMalFait;
    if (!std::isfinite(r.force) || !(r.force > 0.0f) || !Fini(r.de) || !Fini(m.ici) ||
        (chezMoi && !Fini(*chezMoi)) || !r.suite) return Refus::kMalFait;
    if (static_cast<std::int32_t>(r.suite - e.dernier) <= 0 && e.dernier) return Refus::kDouble;
    e.dernier = r.suite;
    if (!m.permis) return Refus::kInterdit;
    if (!m.vivant) return Refus::kMort;
    if (m.revenu && m.maintenant - m.revenu < kRepitMs) return Refus::kRepit;
    // Trop loin d'apres lui, ou d'apres la place de son personnage chez moi (avec une marge pour le retard).
    const float portee = r.genre == Genre::kCoup ? kPorteeCoup : kPorteeTir;
    if (Distance(r.de, m.ici) > portee || (chezMoi && Distance(*chezMoi, m.ici) > portee * 1.5f + 6.0f)) return Refus::kLoin;
    if (!e.touches || m.maintenant - e.debut >= kFenetreMs) {
        e.debut = m.maintenant;
        e.touches = 0;
        e.pris = 0.0f;
    }
    if (e.touches >= kParFenetre || e.pris >= kPlafondFenetre) return Refus::kTropVite;
    const float f = std::min({r.force, Plafond(r.genre), kPlafondFenetre - e.pris});
    ++e.touches;
    e.pris += f;
    *force = f;
    return Refus::kAucun;
}

// L'heure, en secondes depuis minuit.
inline int Secondes(int h, int m, int s) { return std::clamp(h, 0, 23) * 3600 + std::clamp(m, 0, 59) * 60 + std::clamp(s, 0, 59); }
inline int Tourner(int s) { return ((s % kJour) + kJour) % kJour; }
// De `a` vers `b` par le plus court : de -43200 a 43199.
inline int Ecart(int a, int b) { return Tourner(b - a + kJour / 2) - kJour / 2; }
// L'heure a mettre maintenant : moins d'une minute d'ecart, on ne touche a rien ; jusqu'a une demi-heure, on rattrape par petits pas ; au-dela
// (l'hote a saute des heures), on y va d'un coup.
inline int Suivre(int mienne, int voulue, int pas = 20) {
    const int e = Ecart(mienne, voulue);
    if (std::abs(e) < 60) return mienne;
    if (std::abs(e) > 1800) return Tourner(voulue);
    return Tourner(mienne + std::clamp(e, -pas, pas));
}
// De combien l'horloge a avance d'elle-meme entre deux lectures ; un saut, ou un retour, ne compte pas.
inline int Avance(int avant, int apres) {
    const int e = Ecart(avant, apres);
    return e > 0 && e <= 300 ? e : 0;
}

inline std::uint64_t Numero(std::uint32_t suite, Genre g) { return suite | (static_cast<std::uint64_t>(g) << 32); }

// Le ciel que dit l'hote : seulement un de ceux que le menu sait mettre (hnh_meteo.hpp).
inline bool TempsConnu(std::uint32_t cle) {
    return std::any_of(std::begin(trainer::hnh::kTemps), std::end(trainer::hnh::kTemps), [cle](const trainer::hnh::Temps& t) { return t.cle == cle; });
}

}  // namespace regles

inline bool Valable(const Poignee& p) { return p.lo != 0 || p.hi != 0; }
inline bool Meme(const Poignee& a, const Poignee& b) { return a.lo == b.lo && a.hi == b.hi; }

// J : le jeu, ou celui des essais. Un seul par joueur, toujours sur le fil du jeu.
template <class J>
class Moteur {
public:
    J jeu;
    bool blessures = true;  // la case « Les joueurs peuvent se blesser » : celle de l'hote compte, les invites la recoivent

    bool Permis(std::uint32_t maPlace) const { return maPlace == 0 ? blessures : permis_; }
    // La regle choisie dans le launcher, dite a tous en ouvrant : l'hote peut encore toucher a sa case ensuite, et la sienne vaut pour tous.
    void Regle(bool oui) { blessures = permis_ = oui; }
    // Le mode passif de l'un des deux suffit : ni ses coups ni les miens ne comptent entre nous.
    static bool EnPaix(const Contexte& c, std::uint32_t lui) { return ((c.passifs >> c.ma_place | c.passifs >> lui) & 1u) != 0; }
    // Deux bits locaux pour le radar. Aucune identité ni coordonnée.
    unsigned Impact(std::uint32_t t) const {
        return ((donne_ && t-porteA_<320u)?1u:0u) | ((recu_ && t-recuA_<320u)?2u:0u);
    }
    regles::Refus DernierRefus() const { return refus_; }

    void Tour(Contexte& c) {
        if (!c.api || !c.api->envoyer_evenement || c.ma_place >= HNH_JOUEURS) return;
        const std::uint32_t t = jeu.Maintenant();
        const Poignee moi = c.moi;
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p)
            if (p != c.ma_place && !(c.presents >> p & 1u)) {
                envoyeurs_[p] = {};
                gestes_[p] = {};
                suivis_[p] = {};
                dus_[p] = {};  // la prochaine personne à cette place n'a reçu aucun coup
            }
        if (Valable(moi) && jeu.Existe(moi)) {
            MaVie(c, moi, t);
            if (vivant_) MesTirs(c, moi, t);
            for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p)
                if (p != c.ma_place && (c.presents >> p & 1u)) {
                    Mesurer(c, moi, p, t);
                    if (dus_[p].force>0.0f) DireLesCoups(c, jeu.Place(moi), p, t);
                }
        }
        if (c.ma_place == 0) DireLeMonde(c, t);
        else SuivreLeMonde(t);
    }

    void Evenement(Contexte& c, const HnhEvenement& e) {
        if (!c.api || c.ma_place >= HNH_JOUEURS || e.de >= HNH_JOUEURS || e.de == c.ma_place) return;
        if (e.vers != regles::kTous && e.vers != c.ma_place) return;
        switch (e.sorte) {
            case HNH_EV_DEGATS: return Recevoir(c, e);
            case HNH_EV_COUP: return Temoin(c, e);
            case HNH_EV_TIR:
                // Un ancien client peut encore envoyer cet effet. Les dégâts
                // restent des événements distincts contrôlés par Recevoir.
                if (ModeStable()) {
                    if (Signaler(effets_,jeu.Maintenant())) Noter("hnh_combat effets_ignores=%u",effets_.compte);
                    return;
                }
                return Montrer(c, e);
            case HNH_EV_METEO:
                if (e.de != 0 || c.ma_place == 0 || !e.numero) return;
                if (regles::TempsConnu(e.numero)) temps_ = e.numero;
                else if (tempsRefuse_ != e.numero) Noter("combat : le ciel 0x%X de l'hote n'est pas connu ici, je garde le mien", tempsRefuse_ = e.numero);
                return;
            case HNH_EV_HEURE:
                if (e.de != 0 || c.ma_place == 0) return;
                permis_ = !(e.b & 1u) || (e.b & 2u);  // bit 0 : la case est dite ; bit 1 : elle est cochee
                if (e.numero < static_cast<std::uint32_t>(regles::kJour)) {
                    cible_ = static_cast<int>(e.numero);
                    cibleNeuve_ = cibleConnue_ = true;
                }
                return;
            case HNH_EV_ARRIVEE:
            case HNH_EV_DEPART:
                envoyeurs_[e.de] = {};
                dus_[e.de] = {};
                gestes_[e.de] = {};
                suivis_[e.de] = {};
                return;
            default: return;  // HNH_EV_MORT : leur drapeau « vivant » suffit
        }
    }

    void ToutRetirer(Contexte& c) {
        for (std::uint32_t p=0;p<HNH_JOUEURS;++p) {
            const auto& s=suivis_[p];
            if (p==c.ma_place || Meme(c.moi,s.qui) || (ModeStable() && (s.enVoiture || VehiculeOuPorte(c,p)))) continue;
            if (Valable(s.qui) && jeu.Existe(s.qui) && !jeu.Mort(s.qui)) jeu.Preparer(s.qui, s.vraie);
        }
        if (tempsPose_) jeu.RendreTemps();
        if (heureSuivie_) {
            const int lue = jeu.Heure();
            if (lue >= 0) jeu.PoserHeure(regles::Tourner(mienne_ + regles::Avance(heureVue_, lue)));
        }
        const J garde = jeu;
        const bool laCase = blessures;
        *this = Moteur{};
        jeu = garde;
        blessures = laCase;
    }

private:
    struct Suivi {
        Poignee qui{};
        int vraie = 0, plein = 0;  // sa sante pleine d'origine, et la reserve posee pour qu'une balle ne le tue pas ici
        int lue = 0;               // ce que le jeu dit apres l'avoir posee : c'est de la que se compte une perte, il a pu la refuser
        bool pret = false;
        bool enVoiture = false;
        std::uint32_t assisA = 0;
    };
    static bool Porte(const Contexte& c,std::uint32_t p) {
        return c.frais[p] && (c.etat[p].drapeaux & (HNH_ENTRE|HNH_SORT));
    }
    static bool VehiculeOuPorte(const Contexte& c,std::uint32_t p) {
        return c.assis[p] || (c.frais[p] && c.etat[p].vehicule) || Porte(c,p);
    }
    static bool Partage(const Contexte& c,std::uint32_t p) {
        const auto n=c.assis[c.ma_place];
        return n && (c.assis[p]==n || (c.frais[p] && c.etat[p].vehicule==n));
    }
    static bool A_Pied(const Contexte& c,std::uint32_t p) {
        const auto& e=c.etat[p];
        const bool local=p==c.ma_place;
        return (local || ((c.presents>>p&1u) && c.frais[p] && (e.drapeaux&HNH_VIVANT))) &&
               (!e.temps_ms || c.temps_ms-e.temps_ms<=500u) && !c.assis[p] && !e.vehicule &&
               !(e.drapeaux&(HNH_ENTRE|HNH_SORT|HNH_PAUSE|HNH_EN_MISSION|HNH_NAGE|HNH_TOMBE));
    }
    // Le seul ordre facultatif est l'orientation d'une copie immobile.
    // Ne jamais lancer d'IA de combat qui pourrait blesser une deuxième fois.
    struct Geste { std::uint32_t suite=0, quand=0; bool montre=false; };
    std::array<Geste,HNH_JOUEURS> gestes_{};
    bool donne_=false,recu_=false;
    std::uint32_t porteA_=0,recuA_=0;
    void Orienter(Contexte& c,std::uint32_t p,std::uint32_t suite,const Point& cible,std::uint32_t t) {
        auto& g=gestes_[p];
        if(!suite || (g.suite && static_cast<std::int32_t>(suite-g.suite)<=0))return;
        g.suite=suite;
        if((g.montre && t-g.quand<250u) || !A_Pied(c,p) || !regles::Fini(cible) ||
            (c.etat[p].drapeaux&(HNH_VISE|HNH_TIRE|HNH_RECHARGE|HNH_MARCHE|HNH_COURT|HNH_SPRINTE|HNH_SAUTE))) return;
        const auto ped=c.pantin[p];
        if(!Valable(ped) || Meme(ped,c.moi) || !jeu.Existe(ped) || jeu.Mort(ped))return;
        const float d=regles::Distance(jeu.Place(ped),cible);
        if(!(d>.2f && d<=regles::kPorteeCoup))return;
        g.montre=true;g.quand=t;
        jeu.Face(ped,cible);
    }
    // L'événement visuel ne retire aucune santé. La victime utilise uniquement
    // le DEGATS validé, même si ce second message arrive en premier.
    void Temoin(Contexte& c,const HnhEvenement& e) {
        if(e.vers!=regles::kTous || e.a>=HNH_JOUEURS || e.a==e.de || e.a==c.ma_place ||
           !e.b || e.b>0xffffffffu || e.force!=0.f || !Permis(c.ma_place) ||
           !A_Pied(c,c.ma_place) || !A_Pied(c,e.de) || EnPaix(c,e.de))return;
        const auto cible=static_cast<std::uint32_t>(e.a);
        if(!A_Pied(c,cible) || EnPaix(c,cible))return;
        const auto autre=c.pantin[cible];
        if(!Valable(autre) || Meme(autre,c.moi) || Meme(autre,c.pantin[e.de]) ||
           !jeu.Existe(autre) || jeu.Mort(autre))return;
        const auto la=jeu.Place(autre);
        if(!(regles::Distance(la,{e.pos[0],e.pos[1],e.pos[2]})<=regles::kPorteeCoup))return;
        Orienter(c,e.de,static_cast<std::uint32_t>(e.b),la,jeu.Maintenant());
    }
    struct Du {  // ce que j'ai pris a un joueur, et que le reseau n'a pas encore accepte
        float force = 0.0f;
        regles::Genre genre = regles::Genre::kCoup;
        std::uint32_t arme = 0, depuis = 0;
        Point lieu{};
    };
    // Jalons locaux sans arme, identifiant ni coordonnées. Au plus un
    // échantillon par seconde et par compteur, y compris en tir continu.
    struct Signal { unsigned compte=0; std::uint32_t dernier=0; };
    Signal impacts_{}, envois_{}, demandes_{}, effets_{};
    static bool Signaler(Signal& s,std::uint32_t t) {
        ++s.compte;
        if (s.compte!=1 && t-s.dernier<1000u) return false;
        s.dernier=t;
        return true;
    }
    void Rendre(Suivi& s) {
        jeu.Preparer(s.qui, s.plein);
        jeu.Oublier(s.qui);
        s.lue = jeu.Sante(s.qui);
    }

    // Faux : le reseau n'en prend plus pour l'instant (deux cents evenements par seconde), ou il refuse celui-ci.
    static bool Envoyer(Contexte& c, std::uint32_t sorte, std::uint32_t vers, std::uint32_t numero, const Point& p, float force, std::uint64_t a, std::uint64_t b) {
        HnhEvenement e{};
        e.sorte = sorte;
        e.de = c.ma_place;
        e.vers = vers;
        e.numero = numero;
        e.pos[0] = p.x, e.pos[1] = p.y, e.pos[2] = p.z;
        e.force = force;
        e.a = a, e.b = b;
        return c.api->envoyer_evenement(&e) >= 0;
    }

    // Ma mort se dit une fois ; le retour a la vie est celui du jeu, puis trois secondes de repit.
    void MaVie(Contexte& c, const Poignee& moi, std::uint32_t t) {
        const bool v = !jeu.Mort(moi);
        if (vivant_ && !v) {
            const bool parLui = touchePar_ < HNH_JOUEURS && t - toucheA_ < 5000;
            Envoyer(c, HNH_EV_MORT, regles::kTous, parLui ? toucheArme_ : 0, jeu.Place(moi), 0.0f, parLui ? touchePar_ + 1u : 0u, ++morts_);
        }
        if (!vivant_ && v) {
            revenu_ = t ? t : 1;
            touchePar_ = HNH_JOUEURS;
        }
        vivant_ = v;
    }
    void MesTirs(Contexte& c, const Poignee& moi, std::uint32_t t) {
        // En mode stable l'état lu par pantins contient déjà le tir local.
        // Aucun second appel à IS_PED_SHOOTING, ni caméra, marqueur ou arme.
        if (ModeStable() ? !(c.etat[c.ma_place].drapeaux&HNH_TIRE) : !jeu.Tire(moi)) return;
        tireA_ = t ? t : 1;
        if (tirDitA_ && t - tirDitA_ < regles::kTirMs) return;
        tirDitA_ = tireA_;
        if (ModeStable()) {
            // Le jeu garde le tir local. Ne pas créer un deuxième projectile
            // sur l'autre PC, ni lire la caméra pour un seul effet visuel.
            ++tirs_;
            if (!dernierSignal_ || t-dernierSignal_>=1000u) {
                dernierSignal_=t?t:1;
                Noter("hnh_combat tirs_locaux=%u",static_cast<unsigned>(tirs_));
            }
            return;
        }
        const Point la = jeu.Vise();
        if (regles::Fini(la)) Envoyer(c, HNH_EV_TIR, regles::kTous, jeu.Arme(moi), la, 0.0f, ++tirs_, 0);
    }
    // Le personnage d'un autre joueur : ce qu'il vient de perdre, sa sante rendue, et le message a ce joueur si c'est moi.
    void Mesurer(Contexte& c, const Poignee& moi, std::uint32_t p, std::uint32_t t) {
        const Poignee lui = c.pantin[p];
        Suivi& s = suivis_[p];
        const bool assis=ModeStable() && VehiculeOuPorte(c,p);
        if (assis) {
            s.enVoiture=true;
            s.assisA=t;
            // Une secousse du véhicule partagé n'est jamais un tir, même
            // si le conducteur a appuyé sur la gâchette au même instant.
            if (Partage(c,p) || Porte(c,p)) {
                s.pret=false;
                dus_[p]={};
                return;
            }
        } else if (s.enVoiture) {
            // Le jeu garde la main sur le moteur physique pendant la sortie.
            if (t-s.assisA<350u) return;
            s.enVoiture=false;
            s.pret=false;
        }
        if (!Valable(lui) || Meme(lui,moi) || !jeu.Existe(lui)) {
            s = {};
            return;
        }
        if (!Meme(lui, s.qui)) {
            s = {};
            s.qui = lui;
            s.enVoiture=assis;
            s.assisA=t;
            s.vraie = std::clamp(jeu.Maximum(lui), 1, 100000);
            s.plein = s.vraie * 10;
        }
        if (c.frais[p] && !(c.etat[p].drapeaux & HNH_VIVANT)) {  // mort chez lui : son corps ne se mesure plus, et rien ne le releve ici
            s.pret = false;
            return;
        }
        if (!s.pret) {
            if (jeu.Mort(lui)) return;  // il revient a la vie : « pantins » lui fait un corps neuf, la ou il est
            if (assis) s.lue=jeu.Sante(lui);
            else Rendre(s);
            s.pret = true;
            return;
        }
        const int h = jeu.Sante(lui), avant = s.lue;
        if (h >= avant) {
            s.lue = h;
            return;
        }
        const bool deMoi = jeu.BlessePar(lui, moi);
        const bool trace=ModeStable() && deMoi && Signaler(impacts_,t);
        if (trace) Noter("hnh_combat impacts=%u",impacts_.compte);
        // Garder le lieu de l'impact avant de relever la réplique. Si le jeu
        // la remplace en cours de route, ne plus toucher à l'ancien personnage
        // mais transmettre quand même les dégâts déjà constatés.
        const Point la = deMoi ? jeu.Place(lui) : Point{};
        if (assis) {
            // Pour une cible dans un autre véhicule, constater la perte
            // suffit. Ne pas relever, réarmer ni soigner un corps embarqué.
            s.lue=h;
            s.pret=h>0;
        } else {
            if (h <= 0 || jeu.Mort(lui)) {
                // Ne pas ressusciter un personnage que le jeu peut déjà avoir
                // remplacé à l'impact. Pantins gère le prochain corps vivant.
                if (ModeStable()) s.pret=false;
                else {
                    jeu.Relever(lui);
                    s.pret=jeu.Existe(lui) && !jeu.Mort(lui);
                }
            }
            if (s.pret) Rendre(s);
        }
        if (trace) Noter("hnh_combat mesures=%u",impacts_.compte);
        if (!deMoi || !vivant_ || !Permis(c.ma_place) || EnPaix(c, p)) return;
        if (Partage(c,p)) return;  // un choc de la voiture ou nous sommes tous les deux : son jeu le compte deja
        const Point ici = jeu.Place(moi);
        if (!regles::Fini(ici) || !regles::Fini(la)) return;
        const bool melee=(c.etat[c.ma_place].drapeaux&HNH_FRAPPE) && !(c.etat[c.ma_place].drapeaux&HNH_TIRE);
        const bool balle = (!melee && tireA_ && t - tireA_ < 700) || regles::Distance(ici, la) > regles::kPorteeCoup;
        if(!balle && (!A_Pied(c,p) || !A_Pied(c,c.ma_place)))return;
        const regles::Genre g = balle ? regles::Genre::kTir : regles::Genre::kCoup;
        const float f = regles::Perte(avant, h, s.vraie, g);
        if (!(f > 0.0f)) return;
        Du& d = dus_[p];
        if (!(d.force > 0.0f)) d = {0.0f, g, 0, t};
        d.force += f;
        // Les dégâts ont leur propre genre et force. Aucun besoin de relire
        // l'arme, de viser ou de créer un projectile en mode stable.
        d.arme = ModeStable() ? 0u : jeu.Arme(moi);
        if (balle) d.genre = g;
        else d.lieu=la;
    }
    // Un coup refuse par le reseau n'est pas perdu : il part a l'image d'apres, avec ceux qui l'ont suivi. Au bout de deux secondes, il est trop tard.
    void DireLesCoups(Contexte& c, const Point& ici, std::uint32_t p, std::uint32_t t) {
        Du& d = dus_[p];
        if (!(d.force > 0.0f)) return;
        if (d.genre==regles::Genre::kCoup && (!A_Pied(c,p) || !A_Pied(c,c.ma_place) || !vivant_)) { d={}; return; }
        if (t - d.depuis > 2000 || (ModeStable() && (Partage(c,p) || Porte(c,p))) || !Permis(c.ma_place) || EnPaix(c,p) || !regles::Fini(ici)) { d = {}; return; }
        const float f = std::min(d.force, regles::Plafond(d.genre));
        const std::uint32_t prochain=suite_==0xffffffffu ? 1u : suite_+1u;
        if (!Envoyer(c, HNH_EV_DEGATS, p, d.arme, ici, f, regles::Numero(prochain, d.genre), c.temps_ms)) return;
        suite_=prochain;
        if(d.genre==regles::Genre::kCoup) {
            donne_=true;porteA_=t;
            Envoyer(c,HNH_EV_COUP,regles::kTous,d.arme,d.lieu,0.f,p,suite_);
        }
        if (ModeStable() && Signaler(envois_,t)) Noter("hnh_combat envois=%u",envois_.compte);
        c.combat_ms = t ? t : 1;
        d.force -= f;
        if (d.force < 0.5f) d = {};
    }
    void Recevoir(Contexte& c, const HnhEvenement& e) {
        const Poignee moi = c.moi;
        if (e.vers != c.ma_place || !(c.presents >> e.de & 1u) || !Valable(moi) || !jeu.Existe(moi)) return;
        if (ModeStable() && (Partage(c,e.de) || Porte(c,e.de))) return;
        const std::uint32_t t = jeu.Maintenant();
        const Poignee lui = c.pantin[e.de];
        const bool la = c.frais[e.de] && Valable(lui) && !Meme(moi,lui) && jeu.Existe(lui);
        const Point chezMoi = la ? jeu.Place(lui) : Point{};
        const regles::Recu r{static_cast<std::uint32_t>(e.a), static_cast<regles::Genre>(e.a >> 32), e.force, {e.pos[0], e.pos[1], e.pos[2]}};
        const bool coup=r.genre==regles::Genre::kCoup;
        const bool pied=!coup || (la && A_Pied(c,c.ma_place) && A_Pied(c,e.de));
        const regles::Moi m{vivant_ && !jeu.Mort(moi), pied && Permis(c.ma_place) && !EnPaix(c, e.de), t, revenu_, jeu.Place(moi)};
        float force = 0.0f;
        refus_ = regles::Juger(envoyeurs_[e.de], r, m, la ? &chezMoi : nullptr, &force);
        if (refus_ != regles::Refus::kAucun || !jeu.PeutEtreBlesse(moi)) return;
        touchePar_ = e.de, toucheA_ = t, toucheArme_ = e.numero;
        c.combat_ms = t ? t : 1;
        const int reste=regles::Reste(jeu.Sante(moi), jeu.Maximum(moi), force);
        const bool trace=ModeStable() && Signaler(demandes_,t);
        if (trace) Noter("hnh_combat demandes=%u",demandes_.compte);
        jeu.Blesser(moi, reste, la ? lui : Poignee{});
        if(coup) {
            recu_=true;recuA_=t;
            if(reste>0) Orienter(c,e.de,r.suite,m.ici,t);
        }
        if (trace) Noter("hnh_combat retours=%u",demandes_.compte);
    }
    // Le tir d'un autre : une balle sans degat, de son personnage vers le point qu'il visait, seulement s'il porte ici cette arme-la.
    void Montrer(Contexte& c, const HnhEvenement& e) {
        const std::uint32_t t = jeu.Maintenant();
        if (montreA_[e.de] && t - montreA_[e.de] < regles::kMontreMs) return;
        const Poignee lui = c.pantin[e.de];
        const Point la{e.pos[0], e.pos[1], e.pos[2]};
        if (!Valable(lui) || !jeu.Existe(lui) || !regles::Fini(la) || !e.numero || jeu.Arme(lui) != e.numero) return;
        Point de = jeu.Place(lui);
        de.z += 0.55f;  // la position d'un personnage est au bassin
        const float d = regles::Distance(de, la);
        if (!(d > 1.0f) || d > 1000.0f) return;
        de = {de.x + (la.x - de.x) * 0.7f / d, de.y + (la.y - de.y) * 0.7f / d, de.z + (la.z - de.z) * 0.7f / d};  // devant lui, pas dans lui
        montreA_[e.de] = t ? t : 1;
        jeu.MontrerTir(lui, e.numero, de, la);
    }

    // L'hote : le temps qu'il fait quand il change, l'heure quand elle saute, la case quand il y touche, et le tout toutes les dix secondes.
    void DireLeMonde(Contexte& c, std::uint32_t t) {
        if (mondeVuA_ && t - mondeVuA_ < 250) return;
        mondeVuA_ = t ? t : 1;
        const std::uint32_t temps = jeu.Temps();
        const int h = jeu.Heure();
        const bool rappel = !mondeDitA_ || t - mondeDitA_ >= regles::kRappelMs || presentsDits_ != c.presents;
        if (temps && (rappel || temps != tempsDit_)) {
            Envoyer(c, HNH_EV_METEO, regles::kTous, temps, {}, 0.0f, 0, 0);
            tempsDit_ = temps;
        }
        const bool saut = h >= 0 && heureVue_ >= 0 && std::abs(regles::Ecart(heureVue_, h)) > 300;
        if (rappel || saut || caseDite_ != blessures) {  // sans heure lisible, le numero passe la journee et l'invite garde la sienne
            Envoyer(c, HNH_EV_HEURE, regles::kTous, static_cast<std::uint32_t>(h >= 0 ? h : regles::kJour), {}, 0.0f, 0, 1u | (blessures ? 2u : 0u));
            caseDite_ = blessures;
        }
        heureVue_ = h;
        if (rappel) mondeDitA_ = t ? t : 1, presentsDits_ = c.presents;
    }
    // Un invite : son ciel glisse vers celui de l'hote en quinze secondes, son horloge le rattrape par petits pas.
    void SuivreLeMonde(std::uint32_t t) {
        if (temps_ && temps_ != tempsPose_) {
            jeu.PoserTemps(temps_, 15.0f);
            tempsPose_ = temps_;
        }
        if (!cibleConnue_ || (heureSuivie_ && t - heureA_ < 250)) return;
        const int lue = jeu.Heure();
        if (lue < 0) return;
        if (!heureSuivie_) mienne_ = heureVue_ = lue;  // la sienne, a lui rendre en partant : elle continue d'avancer a cote
        heureSuivie_ = true;
        heureA_ = t;
        const int avance = regles::Avance(heureVue_, lue);
        mienne_ += avance;
        if (!cibleNeuve_) cible_ = regles::Tourner(cible_ + avance);  // entre deux messages, l'heure de l'hote avance comme la mienne
        cibleNeuve_ = false;
        heureVue_ = regles::Suivre(lue, cible_);
        if (heureVue_ != lue) jeu.PoserHeure(heureVue_);
    }

    std::array<Suivi, HNH_JOUEURS> suivis_{};
    std::array<Du, HNH_JOUEURS> dus_{};
    std::array<regles::Envoyeur, HNH_JOUEURS> envoyeurs_{};
    std::array<std::uint32_t, HNH_JOUEURS> montreA_{};  // le dernier tir montre de chacun
    std::uint32_t tempsRefuse_ = 0;
    bool vivant_ = true, permis_ = true, caseDite_ = true;
    std::uint32_t dernierSignal_ = 0;
    std::uint32_t revenu_ = 0, morts_ = 0, suite_ = 0, tirs_ = 0, tireA_ = 0, tirDitA_ = 0;
    std::uint32_t touchePar_ = HNH_JOUEURS, toucheA_ = 0, toucheArme_ = 0;
    std::uint32_t mondeVuA_ = 0, mondeDitA_ = 0, presentsDits_ = 0, tempsDit_ = 0, temps_ = 0, tempsPose_ = 0, heureA_ = 0;
    int heureVue_ = -1, cible_ = 0, mienne_ = 0;
    bool cibleConnue_ = false, cibleNeuve_ = false, heureSuivie_ = false;
    regles::Refus refus_ = regles::Refus::kAucun;
};

}  // namespace hnh_online::combat

#if !defined(HNH_ONLINE_COMBAT_SANS_JEU)
#include <cstring>
#include <string_view>

#include <shvi/natives_full.hpp>
#include <shvi/shvi.hpp>

namespace hnh_online::combat {

// Le vrai jeu. Chaque fonction vient de la table des fonctions trouvees, « verified » ou « corroborated » ; jamais essayees en ligne en jeu.
// Un groupe dont une fonction manque est coupe en entier, et le reste continue.
//
// Coupe faute de fonction sure : montrer le geste d'un coup de poing (TASK_PUT_PED_DIRECTLY_INTO_MELEE n'a pas de personnage dans sa
// signature), faire tirer le personnage lui-meme (_SHOOT_TRIGGER_AT_COORDS : « guide »), et lire un temps que l'invite avait impose avant la
// partie (_GET_FORCED_WEATHER : « guide ») : en partant il retrouve le temps du jeu.
namespace N = shvi::nativedb::all;
struct JeuReel {
    using P = Poignee;
    std::uint32_t ms = 0;                      // l'horloge du tour, donnee par la page : une seule pour les quatre morceaux
    mutable std::array<signed char, 9> su{};   // ce que le jeu sait faire : 1 oui, -1 non, 0 pas encore demande ; redemande a chaque partie
    template <std::size_t N>
    bool Sait(std::size_t groupe, const char* const (&noms)[N]) const {
        signed char& s = su[groupe];
        if (!s) {
            s = 1;
            for (const char* n : noms)
                if (!shvi::native_exists(std::string_view(n))) {
                    s = -1;
                    Noter("combat : la fonction %s manque a ce jeu, ce qui s'en sert est coupe", n);
                }
        }
        return s > 0;
    }

    bool Base() const {
        static constexpr const char* n[] = {"DOES_ENTITY_EXIST", "GET_ENTITY_COORDS", "GET_ENTITY_HEALTH", "GET_ENTITY_MAX_HEALTH", "SET_ENTITY_HEALTH", "IS_PED_DEAD_OR_DYING"};
        return Sait(0, n);
    }
    bool Coups() const {
        static constexpr const char* n[] = {"HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY", "CLEAR_ENTITY_LAST_DAMAGE_ENTITY", "SET_PED_MAX_HEALTH", "RESURRECT_PED"};
        return Base() && Sait(1, n);
    }
    bool Tirs() const {
        static constexpr const char* n[] = {"IS_PED_SHOOTING", "GET_CURRENT_PED_WEAPON", "GET_GAMEPLAY_CAM_COORD", "GET_GAMEPLAY_CAM_ROT"};
        return Base() && Sait(2, n);
    }
    // Cette arme tire-t-elle des balles ? Une roquette ou une grenade montree ici serait une vraie : son explosion blesserait, meme quand l'hote
    // l'interdit. Ce qui n'est pas de ces familles, lues dans le programme du jeu, ne se montre donc pas ; les degats, eux, passent toujours.
    bool Balle(std::uint32_t arme) const {
        static constexpr const char* n[] = {"SHOOT_SINGLE_BULLET_BETWEEN_COORDS", "GET_WEAPONTYPE_GROUP"};
        if (!Sait(3, n)) return false;
        switch (N::GET_WEAPONTYPE_GROUP(arme)) {
        case 0x18D5FA97u:  // GROUP_PISTOL
        case 0xBE5B8969u:  // GROUP_REVOLVER
        case 0xDC8FB3E9u:  // GROUP_REPEATER
        case 0xC6E9A5C5u:  // GROUP_SMG
        case 0x33431399u:  // GROUP_SHOTGUN
        case 0x39D5C192u:  // GROUP_RIFLE
        case 0x451B04BCu:  // GROUP_MG
        case 0xB7BBD827u:  // GROUP_SNIPER
            return true;
        default: return false;
        }
    }
    bool Ciel() const {
        static constexpr const char* n[] = {"GET_CURR_WEATHER_STATE", "SET_WEATHER_TYPE", "CLEAR_OVERRIDE_WEATHER", "CLEAR_WEATHER_TYPE_PERSIST"};
        return Sait(4, n);
    }
    bool Horloge() const {
        static constexpr const char* n[] = {"GET_CLOCK_HOURS", "GET_CLOCK_MINUTES", "GET_CLOCK_SECONDS", "SET_CLOCK_TIME"};
        return Sait(5, n);
    }

    std::uint32_t Maintenant() const { return ms; }
    bool Existe(const P& p) const { return Base() && N::DOES_ENTITY_EXIST(p); }
    bool Mort(const P& p) const { return N::IS_PED_DEAD_OR_DYING(p, true); }
    int Sante(const P& p) const { return N::GET_ENTITY_HEALTH(p); }
    int Maximum(const P& p) const { return N::GET_ENTITY_MAX_HEALTH(p, false); }
    Point Place(const P& p) const { const auto v = N::GET_ENTITY_COORDS(p, true); return {v.x, v.y, v.z}; }
    bool PeutEtreBlesse(const P& p) const {  // « Ne peut pas etre blesse », dans le menu de mods, vaut aussi en ligne
        static constexpr const char* n[] = {"GET_ENTITY_CAN_BE_DAMAGED"};
        return Sait(6, n) ? N::GET_ENTITY_CAN_BE_DAMAGED(p) : !ModeStable();
    }
    void Blesser(const P& p, int reste, const P& par) const {
        // La réplique distante peut être retirée par le jeu. Le crédit de la
        // touche est déjà conservé par le protocole, sans lier les deux corps.
        N::SET_ENTITY_HEALTH(p, reste, ModeStable()?P{}:par, false, false);
    }
    void Face(const P& p,const Point& cible) const {
        static constexpr const char* n[]={"TASK_TURN_PED_TO_FACE_COORD","GET_VEHICLE_PED_IS_USING",
                                         "GET_VEHICLE_PED_IS_ENTERING","IS_PED_JUMPING_OUT_OF_VEHICLE"};
        if(!Sait(8,n) || Valable(N::GET_VEHICLE_PED_IS_USING(p,false)) ||
           Valable(N::GET_VEHICLE_PED_IS_ENTERING(p,false)) || N::IS_PED_JUMPING_OUT_OF_VEHICLE(p))return;
        N::TASK_TURN_PED_TO_FACE_COORD(p,{cible.x,cible.y,cible.z,0.f},180);
    }

    bool BlessePar(const P& lui, const P& moi) const { return Coups() && N::HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY(lui, moi, true, true); }
    void Oublier(const P& p) const { if (Coups()) N::CLEAR_ENTITY_LAST_DAMAGE_ENTITY(p); }
    void Relever(const P& p) const { if (Coups()) N::RESURRECT_PED(p); }
    void Preparer(const P& p, int plein) const {
        if (!Coups()) return;
        if (N::GET_ENTITY_MAX_HEALTH(p, false) != plein) N::SET_PED_MAX_HEALTH(p, plein);
        N::SET_ENTITY_HEALTH(p, plein, P{}, false, false);
    }

    bool Tire(const P& p) const {
        static constexpr const char* nom[]={"IS_PED_SHOOTING"};
        return (ModeStable() ? Base() && Sait(7,nom) : Tirs()) && N::IS_PED_SHOOTING(p);
    }
    std::uint32_t Arme(const P& p) const {
        if (!Tirs()) return 0;
        alignas(16) std::uint64_t h[2] = {};
        N::GET_CURRENT_PED_WEAPON(p, shvi_p2u(h), 0, false);
        return static_cast<std::uint32_t>(h[0]);
    }
    // Le point vise : cent metres devant la camera. Ses angles sont en radians, x pour lever les yeux et z pour tourner (voir « No-clip »).
    Point Vise() const {
        const auto o = N::GET_GAMEPLAY_CAM_COORD();
        const auto r = N::GET_GAMEPLAY_CAM_ROT(2);
        return {o.x - std::sin(r.z) * std::cos(r.x) * 100.0f, o.y + std::cos(r.z) * std::cos(r.x) * 100.0f, o.z + std::sin(r.x) * 100.0f};
    }
    void MontrerTir(const P& lui, std::uint32_t arme, const Point& de, const Point& vers) const {
        if (Balle(arme)) N::SHOOT_SINGLE_BULLET_BETWEEN_COORDS({de.x, de.y, de.z, 0.0f}, {vers.x, vers.y, vers.z, 0.0f}, 0, true, arme, lui, false, -1.0f, true);
    }

    // Le temps vers lequel va le ciel de l'hote ; 0 : illisible. Le jeu range une valeur par case de 16 octets.
    std::uint32_t Temps() const {
        if (!Ciel()) return 0;
        alignas(16) std::uint64_t un[2] = {}, deux[2] = {}, part[2] = {};
        N::GET_CURR_WEATHER_STATE(shvi_p2u(un), shvi_p2u(deux), shvi_p2u(part));
        float f = 0.0f;
        std::memcpy(&f, part, sizeof(f));
        const auto a = static_cast<std::uint32_t>(un[0]), b = static_cast<std::uint32_t>(deux[0]);
        return std::isfinite(f) && f >= 0.5f && b ? b : a ? a : b;
    }
    void PoserTemps(std::uint32_t temps, float secondes) const { if (Ciel()) N::SET_WEATHER_TYPE(temps, true, true, true, secondes, false, true); }
    void RendreTemps() const {
        if (!Ciel()) return;
        N::CLEAR_OVERRIDE_WEATHER();
        N::CLEAR_WEATHER_TYPE_PERSIST();
    }
    int Heure() const { return Horloge() ? regles::Secondes(N::GET_CLOCK_HOURS(), N::GET_CLOCK_MINUTES(), N::GET_CLOCK_SECONDS()) : -1; }
    void PoserHeure(int s) const { if (Horloge()) N::SET_CLOCK_TIME(s / 3600, s / 60 % 60, s % 60, false); }
};

inline Moteur<JeuReel>& moteur() {
    static Moteur<JeuReel> m;
    return m;
}
inline void tour(Contexte& c) {
    moteur().jeu.ms = c.temps_ms;
    moteur().Tour(c);
    c.blessures = moteur().Permis(c.ma_place);
}
inline void evenement(Contexte& c, const HnhEvenement& e) {
    moteur().jeu.ms = c.temps_ms;
    moteur().Evenement(c, e);
}
inline void tout_retirer(Contexte& c) {
    moteur().ToutRetirer(c);
    moteur().jeu = JeuReel{};
}
// La case « Les joueurs peuvent se blesser », pour la page : l'hote la change, un invite la voit seulement.
inline bool blessures_permises(const Contexte& c) { return moteur().Permis(c.ma_place); }
inline void permettre_blessures(const Contexte& c, bool oui) { if (c.ma_place == 0) moteur().blessures = oui; }
inline void regle_des_blessures(bool oui) { moteur().Regle(oui); }

}  // namespace hnh_online::combat
#endif  // HNH_ONLINE_COMBAT_SANS_JEU
