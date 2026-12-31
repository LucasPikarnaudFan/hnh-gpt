// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : se frapper et se tirer dessus entre joueurs, la mort, et le temps qu'il fait chez l'hote.
//
// La regle : celui qui touche mesure ce que le personnage de l'autre a perdu chez lui, lui rend aussitot sa sante, et le dit a ce joueur. Un
// seul PC retire de la vie, celui du joueur touche, une seule fois. Ce qui decide (`regles`) ne touche pas au jeu et s'essaie sans lui ; ce
// qui touche au jeu passe par `JeuReel`, que les essais remplacent. Sans partie en ligne (`Contexte::api` nul), rien ne tourne.
#pragma once
#include "hnh_meteo.hpp"
#include "hnh_online_contexte.hpp"
#include "hnh_online_gestes.hpp"
#include "hnh_online_tables.hpp"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <iterator>
#include <type_traits>

#include "shvi/shvi.h"

namespace hnh_online::combat {

// 1.16 : montrer les combats des autres, sous `HNH_COMBAT_VISIBLE`. 0 : rien de plus qu'en 1.15.9 ; 1 : viser et frapper ; 2 : aussi les tirs.
inline bool Montre(int niveau) { return ModeStable() && NiveauCombat() >= niveau; }

using Poignee = shvi_entity_ref;  // un personnage du jeu : 16 octets
struct Point { float x = 0, y = 0, z = 0; };

namespace regles {

constexpr std::uint32_t kTous = 0xFFFFFFFFu;
constexpr float kPleine = 1000.0f;                         // la sante, sur 1000
constexpr float kPlafondCoup = 150.0f, kPlafondTir = 450.0f;  // le plus qu'un coup, ou une balle, peut retirer
constexpr float kPorteeCoup = 6.0f, kPorteeTir = 350.0f;   // metres ; les positions recues ont environ 100 ms de retard
constexpr float kPorteeRecue = 12.0f;                      // 1.17 : le poing arrive chez moi un trajet plus tard ; qui court a fait des metres depuis
constexpr std::uint32_t kFenetreMs = 1000;                 // sur une seconde, d'un meme joueur, au plus :
constexpr int kParFenetre = 20;                            //   tant de touches
constexpr float kPlafondFenetre = 1200.0f;                 //   et tant de sante
constexpr std::uint32_t kRepitMs = 3000;                   // apres un retour a la vie, personne ne me blesse
constexpr std::uint32_t kTirMs = 90;                       // au plus un tir montre tous les tant
constexpr std::uint32_t kMontreMs = 60;                    // et ici, d'un meme joueur, pas plus souvent, quoi qu'il envoie
constexpr std::uint32_t kAttenteTir = 900;                 // 1.16.1 : il degaine et tire aussitot ; sa copie n'a l'arme en main qu'un instant plus tard
constexpr std::uint32_t kRafaleMs = 120, kTirVuMs = 100;   // 1.16 : huit tirs dits par seconde, dix montres au plus, quelle que soit l'arme
constexpr float kPresDeMoi = 80.0f, kRetour = 72.0f;       // metres : au-dela, le jeu simplifie ses personnages ; plus rien ne leur est ecrit
constexpr float kMargeAPied = 0.7f, kMargeMonte = 3.5f;    // metres au moins entre moi, ou ma voiture autour de moi, et la ligne d'une balle montree
constexpr std::uint32_t kBrasMs = 120, kEntreBrasMs = 180;  // 1.16 : la main d'une replique qui frappe est demandee tant ; plus serres, deux coups n'en font qu'un
constexpr int kBrasAllerMs = 80, kBrasRetourMs = 160;      // le jeu mene la main, puis la ramene seul
constexpr float kBras = 0.5f, kEpaule = 0.45f, kCote = 0.1f, kTourDuBras = 0.9f;  // metres depuis le bassin ; radians au plus, de part et d'autre du corps
constexpr std::uint32_t kMainsNues = 0xA2719263u;          // « weapon_unarmed »
constexpr int kTouche = 20;                                // sur 1000 : ce qu'un joueur perd d'un coup quand il est touche
constexpr std::uint32_t kRappelMs = 10000;                 // l'hote redit l'heure et le temps
constexpr int kJour = 86400;

constexpr std::uint32_t kTirRecent = 700;                  // un tir a moi vu il y a moins que cela explique ce que sa copie perd
constexpr float kChutePris = 350.0f;                       // 1.17, HNH_COMBAT_CHUTE=1 : perdre tant, sur 1000, des autres en trois secondes me couche
constexpr std::uint32_t kChuteFenetre = 3000, kChuteMs = 1200, kEntreChutes = 8000;

enum class Genre : std::uint32_t { kCoup = 1, kTir = 2 };
// 1.17 : chaque coup qui ne compte pas dit pourquoi, chez celui qui le donne comme chez celui qui le recoit (`kRaisons`, dans le journal).
enum class Refus { kAucun, kInterdit, kMalFait, kDouble, kMort, kRepit, kLoin, kTropVite, kPassif, kVoiture, kPorte, kMission, kPied, kProtege, kVieux, kAbsent, kNombre };
constexpr const char* kRaisons[] = {"", "regle", "forme", "double", "mort", "repit", "loin", "vite", "passif", "voiture", "porte", "mission", "pied", "protege", "vieux", "absent"};
static_assert(std::size(kRaisons) == static_cast<std::size_t>(Refus::kNombre));

// D'ou vient ce que sa copie a perdu par moi. « Je tire » n'est vrai que pendant l'image du tir, et le script peut la manquer : une arme a feu en main
// le dit alors. Ma voiture qui le renverse n'est ni un poing ni une balle : son PC a lui compte deja ce choc (« voitures »), pas deux fois.
enum class Source { kCoup, kTir, kVoiture };
struct Indices {
    bool tire = false, frappe = false, canon = false;  // moi : j'ai tire il y a un instant ; mon poing part ; une arme a feu en main
    bool monte = false, assis = false, roues = false;  // je suis en voiture ; il l'est ; le jeu dit qu'une voiture l'a touche
    float distance = 0.0f;
    bool inconnu = false;                              // le jeu ne dit rien des voitures (non demande, ou il ne sait pas) : la regle de la 1.16.1
};
inline Source DOu(const Indices& i) {
    if (i.roues && !(i.assis && i.tire)) return Source::kVoiture;
    if (i.distance > kPorteeCoup) return Source::kTir;  // de loin, une balle ou une explosion
    if (i.monte) return i.tire || (i.canon && !i.inconnu) ? Source::kTir : Source::kVoiture;
    return !i.frappe && (i.tire || i.canon) ? Source::kTir : Source::kCoup;
}

inline float Distance(const Point& a, const Point& b) {
    const float x = a.x - b.x, y = a.y - b.y, z = a.z - b.z;
    return std::sqrt(x * x + y * y + z * z);
}
inline bool Fini(const Point& p) { return std::isfinite(p.x) && std::isfinite(p.y) && std::isfinite(p.z); }
inline float Plafond(Genre g) { return g == Genre::kCoup ? kPlafondCoup : kPlafondTir; }

// Une balle montree « sans degat » fait quand meme ceux de l'arme (mesure par VI:MP), et les vrais me sont deja venus par le reseau. Sa ligne,
// prolongee, passe donc toujours a cote de moi : au besoin elle est tournee, du cote ou elle allait deja. Faux : a bout portant, rien a montrer.
inline bool Ecarter(const Point& de, Point& vers, const Point& moi, float marge) {
    const float mx = moi.x - de.x, my = moi.y - de.y, r = std::sqrt(mx * mx + my * my);
    const float dx = vers.x - de.x, dy = vers.y - de.y, n = std::sqrt(dx * dx + dy * dy);
    marge += 0.05f * r;  // la gerbe d'un fusil a pompe s'ouvre avec la distance
    if (n < 0.1f) return r >= marge;
    const float devant = (mx * dx + my * dy) / n, cote = (dx * my - dy * mx) / n;  // cote positif : je suis a gauche de sa ligne
    if (devant <= 0.0f ? r >= 0.5f : std::fabs(cote) >= marge) return true;
    if (devant > 0.0f && std::fabs(de.z + (vers.z - de.z) * devant / n - moi.z) >= marge + 1.0f) return true;  // bien au-dessus, ou bien au-dessous
    if (devant <= 0.0f || r <= marge * 1.02f) return false;
    const float a = std::atan2(my, mx) + (cote > 0.0f ? -1.0f : 1.0f) * std::asin(marge / r);
    vers.x = de.x + std::cos(a) * n;
    vers.y = de.y + std::sin(a) * n;
    return true;
}

// Ou va la main d'une replique qui frappe : devant l'epaule, a une longueur de bras, du cote de la cible, jamais dans son dos. `cap` : ou regarde
// le corps, en radians, comme le jeu.
inline Point Main(const Point& corps, float cap, const Point& cible, bool gauche) {
    const float vers = std::atan2(corps.x - cible.x, cible.y - corps.y), cote = gauche ? -kCote : kCote;
    const float a = cap + std::clamp(std::remainder(vers - cap, 6.2831853f), -kTourDuBras, kTourDuBras);
    return {corps.x - std::sin(a) * kBras + std::cos(cap) * cote, corps.y + std::cos(a) * kBras + std::sin(cap) * cote, corps.z + kEpaule};
}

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

// Un numero deja vu, ou plus vieux que le dernier, est un double. 1.17 : pendant cinq secondes. Apres, c'est que sa numerotation a recommence (son jeu
// est reparti, la partie a change d'hote, sa place aussi) : mieux vaut relire un vieux message qu'un ami dont plus aucun coup ne compte.
constexpr std::uint32_t kMemoireMs = 5000;
inline bool DejaVu(std::uint32_t suite, std::uint32_t dernier, std::uint32_t depuis) { return dernier && static_cast<std::int32_t>(suite - dernier) <= 0 && depuis < kMemoireMs; }

// Ce que je sais d'un envoyeur : son dernier numero, quand il est venu, et ce qu'il m'a pris depuis moins d'une seconde.
struct Envoyeur {
    std::uint32_t dernier = 0, vu = 0, debut = 0;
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
    Refus pourquoi = Refus::kInterdit;         // ce qui l'interdit, si ce n'est pas permis
};
// Un numero vu ne repasse jamais, meme si le coup est refuse. La force rendue est celle a appliquer.
inline Refus Juger(Envoyeur& e, const Recu& r, const Moi& m, const Point* chezMoi, float* force) {
    *force = 0.0f;
    if (r.genre != Genre::kCoup && r.genre != Genre::kTir) return Refus::kMalFait;
    if (!std::isfinite(r.force) || !(r.force > 0.0f) || !Fini(r.de) || !Fini(m.ici) ||
        (chezMoi && !Fini(*chezMoi)) || !r.suite) return Refus::kMalFait;
    if (DejaVu(r.suite, e.dernier, m.maintenant - e.vu)) return Refus::kDouble;
    e.dernier = r.suite;
    e.vu = m.maintenant;
    if (!m.permis) return m.pourquoi;
    if (!m.vivant) return Refus::kMort;
    if (m.revenu && m.maintenant - m.revenu < kRepitMs) return Refus::kRepit;
    // Trop loin d'apres lui, ou d'apres la place de son personnage chez moi (avec une marge pour le retard).
    const bool coup = r.genre == Genre::kCoup;
    if (Distance(r.de, m.ici) > (coup ? kPorteeRecue : kPorteeTir) || (chezMoi && Distance(*chezMoi, m.ici) > (coup ? kPorteeCoup : kPorteeTir) * 1.5f + 6.0f)) return Refus::kLoin;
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

    bool Permis(std::uint32_t maPlace) const { return maPlace == hote_ ? blessures : permis_; }
    // 1.17 : l'hote est un role. La case de celui qui tenait la partie reste la regle quand elle change de mains.
    void Hote(const Contexte& c) {
        if (hote_ == c.hote) return;
        if (c.ma_place == hote_) permis_ = blessures;
        hote_ = c.hote;
    }
    // La regle choisie dans le launcher, dite a tous en ouvrant : l'hote peut encore toucher a sa case ensuite, et la sienne vaut pour tous.
    void RenversePar(std::uint32_t qui, std::uint32_t t) { touchePar_ = qui, toucheA_ = t, toucheArme_ = 0, ++bilan_.renverse; }  // 1.16.1, « voitures » : si j'en meurs, c'est lui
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
        Hote(c);
        const std::uint32_t t = jeu.Maintenant();
        const Poignee moi = c.moi;
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p)
            if (p != c.ma_place && !(c.presents >> p & 1u)) {
                envoyeurs_[p] = {};
                gestes_[p] = {};
                bras_[p] = {};
                suivis_[p] = {};
                Oublier(p, regles::Refus::kAbsent);  // la prochaine personne à cette place n'a reçu aucun coup
                attentes_[p] = {};
                vies_[p] = {};
            }
        if (Valable(moi) && jeu.Existe(moi)) {
            MaVie(c, moi, t);
            if (vivant_) MesTirs(c, moi, t);
            for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p)
                if (p != c.ma_place && (c.presents >> p & 1u)) {
                    Mesurer(c, moi, p, t);
                    if (Montre(1)) Reagir(c, p, t);
                    if (attentes_[p].depuis) Retenter(c, p, t);
                    if (bras_[p].actif) Tendre(c, p, t);
                    if (dus_[p].force>0.0f) DireLesCoups(c, jeu.Place(moi), p, t);
                }
        }
        if (JeTiens(c)) DireLeMonde(c, t);
        else SuivreLeMonde(t);
    }

    void Evenement(Contexte& c, const HnhEvenement& e) {
        if (!c.api || c.ma_place >= HNH_JOUEURS || e.de >= HNH_JOUEURS || e.de == c.ma_place) return;
        Hote(c);
        if (e.vers != regles::kTous && e.vers != c.ma_place) return;
        switch (e.sorte) {
            case HNH_EV_DEGATS: return Recevoir(c, e);
            case HNH_EV_COUP: return Temoin(c, e);
            case HNH_EV_TIR:
                // Un ancien client peut encore envoyer cet effet. Les dégâts
                // restent des événements distincts contrôlés par Recevoir.
                // 1.16 : a partir du niveau 2, il se voit de nouveau (Montrer).
                if (ModeStable() && !Montre(2)) {
                    if (Signaler(effets_,jeu.Maintenant())) Noter("hnh_combat effets_ignores=%u",effets_.compte);
                    return;
                }
                return Montrer(c, e);
            case HNH_EV_METEO:
                if (e.de != c.hote || JeTiens(c) || !e.numero) return;
                if (regles::TempsConnu(e.numero)) temps_ = e.numero;
                else if (tempsRefuse_ != e.numero) Noter("combat : le ciel 0x%X de l'hote n'est pas connu ici, je garde le mien", tempsRefuse_ = e.numero);
                return;
            case HNH_EV_HEURE:
                if (e.de != c.hote || JeTiens(c)) return;
                blessures = permis_ = !(e.b & 1u) || (e.b & 2u);  // bit 0 : la case est dite ; bit 1 : elle est cochee. Si l'hote me passe la main, sa regle reste
                if (e.numero < static_cast<std::uint32_t>(regles::kJour)) {
                    cible_ = static_cast<int>(e.numero);
                    cibleNeuve_ = cibleConnue_ = true;
                }
                return;
            case HNH_EV_ARRIVEE:
            case HNH_EV_DEPART:
                envoyeurs_[e.de] = {};
                Oublier(e.de, regles::Refus::kAbsent);
                attentes_[e.de] = {};
                gestes_[e.de] = {};
                bras_[e.de] = {};
                suivis_[e.de] = {};
                vies_[e.de] = {};
                return;
            default: return;  // HNH_EV_MORT : leur drapeau « vivant » suffit
        }
    }

    // 1.17 : une ligne au plus toutes les dix secondes, si quelqu'un d'autre est la et si quelque chose a bouge. Chaque nombre vaut pour ces dix
    // secondes-la. Les cinq premiers s'expliquent : donnes = envoyes + groupes + mes refus ; recus = comptes + refuses ; chaque refus a sa raison.
    void DireLeBilan(const Contexte& c, std::uint32_t t) {
        if (bilanA_ && t - bilanA_ < 10000u) return;
        const bool regle = Permis(c.ma_place), seul = !(c.presents & ~(1u << c.ma_place));
        if (Bouge() || (!seul && (!bilanA_ || regle != regleDite_))) EcrireLeBilan(regle, t);
    }
    bool Bouge() const {
        const Bilan& b = bilan_;
        return b.donnes || b.envoyes || b.recus || b.chocs || b.renverse || b.tirs || b.montres || b.manques || b.gestes;
    }
    void EcrireLeBilan(bool regle, std::uint32_t t) {
        const Bilan& b = bilan_;
        bilanA_ = t ? t : 1;
        regleDite_ = regle;
        char l[190];  // une ligne du journal en garde moins de deux cents
        int n = std::snprintf(l, sizeof(l), "hnh_combat1170 regle=%d donnes=%u envoyes=%u recus=%u comptes=%u refuses=%u", regle ? 1 : 0, b.donnes, b.envoyes, b.recus, b.comptes, b.refuses);
        unsigned reste = 0;
        const auto mettre = [&](const char* debut, const char* cle, int v) {
            if (!v) return true;
            const int place = static_cast<int>(sizeof(l)) - n, m = std::snprintf(l + n, static_cast<std::size_t>(place), " %s%s=%d", debut, cle, v);
            if (m < place) return n += m, true;
            l[n] = 0;
            return false;
        };
        for (std::size_t k = 1; k < raisons_.size(); ++k)
            if (!mettre("refus_", regles::kRaisons[k], static_cast<int>(raisons_[k]))) reste += raisons_[k];
        mettre("refus_", "autres", static_cast<int>(reste));
        mettre("", "groupes", b.groupes), mettre("", "chocs", static_cast<int>(b.chocs)), mettre("", "renverse", static_cast<int>(b.renverse));
        mettre("", "tirs", static_cast<int>(b.tirs)), mettre("", "montres", static_cast<int>(b.montres)), mettre("", "manques", static_cast<int>(b.manques));
        mettre("", "gestes", static_cast<int>(b.gestes)), mettre("", "pire_pmille", static_cast<int>(b.pire)), mettre("", "pris_pmille", static_cast<int>(b.pris));
        Noter("%s", l);
        bilan_ = {};
        raisons_ = {};
    }

    void ToutRetirer(Contexte& c) {
        for (std::uint32_t p=0;p<HNH_JOUEURS;++p) {
            const auto& s=suivis_[p];
            if (p==c.ma_place || Meme(c.moi,s.qui) || (ModeStable() && (s.enVoiture || VehiculeOuPorte(c,p)))) continue;
            if (ModeStable() && Valable(s.qui) && jeu.Existe(s.qui) && (!Valable(c.moi) || !jeu.Existe(c.moi) || Loin(c.moi,s.qui,false))) continue;
            if (Valable(s.qui) && jeu.Existe(s.qui) && !jeu.Mort(s.qui)) jeu.Preparer(s.qui, s.vraie);
        }
        if (tempsPose_) jeu.RendreTemps();
        if (heureSuivie_) {
            const int lue = jeu.Heure();
            if (lue >= 0) jeu.PoserHeure(regles::Tourner(mienne_ + regles::Avance(heureVue_, lue)));
        }
        // 1.17 : apres un chargement, ou une mort, tout repart ici ; mais les autres se souviennent de mes numeros. Repartis de un, tous mes coups
        // d'apres passaient chez eux pour d'anciens. Mort avant le chargement, j'ai mon repit au retour. Chez un invite, la regle repart de « oui »,
        // comme avant : une autre partie peut commencer, et l'hote la redit dans les dix secondes.
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) Oublier(p, regles::Refus::kAbsent);
        if (Bouge()) EcrireLeBilan(Permis(c.ma_place), jeu.Maintenant());  // les dernieres secondes de la partie comptent aussi
        Moteur neuf;
        neuf.jeu = jeu, neuf.blessures = blessures;
        neuf.suite_ = suite_, neuf.tirs_ = tirs_, neuf.morts_ = morts_, neuf.vivant_ = vivant_;
        neuf.bilanA_ = bilanA_, neuf.regleDite_ = regleDite_;
        *this = neuf;
    }

private:
    struct Suivi {
        Poignee qui{};
        int vraie = 0, plein = 0;  // sa sante pleine d'origine, et la reserve posee pour qu'une balle ne le tue pas ici
        int lue = 0;               // ce que le jeu dit apres l'avoir posee : c'est de la que se compte une perte, il a pu la refuser
        bool pret = false;
        bool enVoiture = false, loin = false;
        std::uint32_t assisA = 0;
    };
    // 1.16. Il est trop loin de moi pour que je lui ecrive quoi que ce soit ; `deja` : il l'etait au tour d'avant.
    bool Loin(const Poignee& moi, const Poignee& lui, bool deja) const {
        return !tables::Entier(lui, regles::Distance(jeu.Place(moi), jeu.Place(lui)) <= (deja ? regles::kRetour : regles::kPresDeMoi));  // le jeu le dit ; sinon, la distance
    }
    static bool Porte(const Contexte& c,std::uint32_t p) {
        return c.frais[p] && (c.etat[p].drapeaux & (HNH_ENTRE|HNH_SORT));
    }
    static bool AvecBalle(regles::Genre g) { return Montre(2) && g == regles::Genre::kTir; }
    static bool VehiculeOuPorte(const Contexte& c,std::uint32_t p) {
        return c.assis[p] || (c.frais[p] && c.etat[p].vehicule) || Porte(c,p);
    }
    static bool Partage(const Contexte& c,std::uint32_t p) {
        const auto n=c.assis[c.ma_place];
        return n && (c.assis[p]==n || (c.frais[p] && c.etat[p].vehicule==n));
    }
    // `touche` : c'est lui qui recoit. Ouvrir Echap ne met pas a l'abri (1.16.1, comme dans GTA Online) ; mais on n'y donne pas de coup.
    // 1.17 : tomber non plus, ni une nouvelle en retard. Cela n'empeche que de montrer un geste ; un coup donne, lui, compte.
    static bool A_Pied(const Contexte& c,std::uint32_t p,bool touche=false) {
        const auto& e=c.etat[p];
        const bool local=p==c.ma_place;
        return (local || ((c.presents>>p&1u) && c.frais[p] && (e.drapeaux&HNH_VIVANT))) &&
               (touche || !e.temps_ms || c.temps_ms-e.temps_ms<=500u) && !c.assis[p] && !e.vehicule &&
               !(e.drapeaux&(HNH_ENTRE|HNH_SORT|(touche ? 0 : HNH_PAUSE|HNH_TOMBE)|HNH_EN_MISSION|HNH_NAGE));
    }
    // Pourquoi un poing ne compte pas pour lui, ou de lui.
    static regles::Refus Empeche(const Contexte& c,std::uint32_t p) {
        const auto& e=c.etat[p];
        if(c.assis[p] || e.vehicule)return regles::Refus::kVoiture;
        if(e.drapeaux&(HNH_ENTRE|HNH_SORT))return regles::Refus::kPorte;
        return e.drapeaux&HNH_EN_MISSION ? regles::Refus::kMission : regles::Refus::kPied;
    }
    // Celui dont le poing m'arrive : son PC a deja verifie, au moment du coup, qu'il pouvait frapper. Ici, sa copie peut etre en train d'etre refaite.
    static bool AuPoing(const Contexte& c,std::uint32_t p) {
        const auto& e=c.etat[p];
        return !c.assis[p] && !(c.frais[p] && (e.vehicule || (e.drapeaux&(HNH_ENTRE|HNH_SORT|HNH_EN_MISSION))));
    }
    void Refuser(regles::Refus r) { ++raisons_[static_cast<std::size_t>(r)]; }
    // Le seul ordre facultatif est l'orientation d'une copie immobile.
    // Ne jamais lancer d'IA de combat qui pourrait blesser une deuxième fois.
    struct Geste { std::uint32_t suite=0, vu=0, quand=0; bool montre=false; };
    std::array<Geste,HNH_JOUEURS> gestes_{};
    bool donne_=false,recu_=false;
    std::uint32_t porteA_=0,recuA_=0;
    void Orienter(Contexte& c,std::uint32_t p,std::uint32_t suite,const Point& cible,std::uint32_t t) {
        auto& g=gestes_[p];
        if(!suite || regles::DejaVu(suite,g.suite,t-g.vu))return;
        g.suite=suite;
        g.vu=t;
        if(ModeStable() && gestes::Frappe(p,t)){++bilan_.gestes;return;}  // 1.16.1 : son coup se voit deja, refait par le jeu
        const bool bras=Frapper(c,p,cible,t);
        if(bras)++bilan_.gestes;
        if((g.montre && t-g.quand<250u) || !A_Pied(c,p) || !regles::Fini(cible) ||
            (c.etat[p].drapeaux&(HNH_VISE|HNH_TIRE|HNH_RECHARGE|HNH_MARCHE|HNH_COURT|HNH_SPRINTE|HNH_SAUTE))) return;
        const auto ped=c.pantin[p];
        if(!Valable(ped) || Meme(ped,c.moi) || !jeu.Existe(ped) || jeu.Mort(ped))return;
        const float d=regles::Distance(jeu.Place(ped),cible);
        if(!(d>.2f && d<=regles::kPorteeCoup))return;
        if(ModeStable() && Loin(c.moi,ped,false))return;
        g.montre=true;g.quand=t;
        if(!bras)++bilan_.gestes;
        Jalon(Morceau::kCombat,"coup montre",t);
        jeu.Face(ped,cible);
    }
    // 1.16, niveau 2. Le coup d'un joueur se voit, une fois : la main de sa replique va vers la cible, puis revient. Le jeu plie le bras lui-meme,
    // image par image (SET_IK_TARGET) : ni animation, ni ordre, ni combat, donc aucun degat. Sans nouvelle demande, le bras revient seul.
    struct Bras { std::uint32_t quand=0,debut=0; bool connu=false,actif=false,parti=false,gauche=false; Point cible{}; };
    std::array<Bras,HNH_JOUEURS> bras_{};
    bool PeutFrapper(const Contexte& c,std::uint32_t p,const Point& cible) const {
        const auto ped=c.pantin[p];
        return Montre(2) && A_Pied(c,p) && !(c.etat[p].drapeaux&(HNH_VISE|HNH_TIRE|HNH_RECHARGE|HNH_SAUTE)) && regles::Fini(cible) &&
               Valable(c.moi) && Valable(ped) && !Meme(ped,c.moi) && jeu.Existe(ped) && !jeu.Mort(ped) &&
               regles::Distance(jeu.Place(ped),cible)<=regles::kPorteeCoup && !Loin(c.moi,ped,false);
    }
    bool Frapper(Contexte& c,std::uint32_t p,const Point& cible,std::uint32_t t) {
        auto& b=bras_[p];
        if((b.connu && t-b.quand<regles::kEntreBrasMs) || !PeutFrapper(c,p,cible))return false;
        // Une main puis l'autre : deux coups serres se voient tous les deux. Une arme reste dans la droite.
        const auto arme=c.etat[p].arme;
        const bool gauche=b.connu && !b.gauche && (!arme || arme==regles::kMainsNues);
        b={t,t,true,true,false,gauche,cible};
        return true;
    }
    void Tendre(Contexte& c,std::uint32_t p,std::uint32_t t) {
        auto& b=bras_[p];
        if(!b.parti)b.debut=t;
        if(t-b.debut>=regles::kBrasMs || !PeutFrapper(c,p,b.cible)){b.actif=false;return;}
        if(!b.parti)Jalon(Morceau::kCombat,"bras tendu",t);
        b.parti=true;
        if(!jeu.Bras(c.pantin[p],b.cible,b.gauche))b.actif=false;
    }
    // 1.16. Un joueur touche : sa replique sursaute, du cote d'ou c'est venu (`dOu` ; inconnu : de face). Si c'est moi qui l'ai touchee, mon jeu
    // l'a deja fait. Rien d'autre qu'un geste : sa sante et sa place ne changent pas.
    struct Vie { int vie=0; std::uint32_t parMoiA=0,sursautA=0; bool connue=false,parMoi=false,sursaut=false; };
    std::array<Vie,HNH_JOUEURS> vies_{};
    Point tirDe_{};              // d'ou est parti le dernier tir montre ici
    std::uint32_t tirVuA_=0;
    void Sursauter(Contexte& c,std::uint32_t p,const Point* dOu,std::uint32_t t) {
        const bool moi=p==c.ma_place;
        auto& v=vies_[p];
        const auto ped=moi ? c.moi : c.pantin[p];
        if(!Montre(1) || !A_Pied(c,p) || (c.etat[p].drapeaux&HNH_SAUTE) || (v.parMoi && t-v.parMoiA<800u) || (v.sursaut && t-v.sursautA<300u) ||
           !Valable(ped) || (!moi && Meme(ped,c.moi)) || !jeu.Existe(ped) || jeu.Mort(ped) || (!moi && Loin(c.moi,ped,false)))return;
        const Point la=jeu.Place(ped);
        float x=dOu?dOu->x-la.x:0.f,y=dOu?dOu->y-la.y:0.f;
        const float n=std::sqrt(x*x+y*y);
        if(n>.05f){x/=n;y/=n;}
        else {const float cap=c.etat[p].cap*0.017453292f;x=-std::sin(cap);y=std::cos(cap);}
        if(!regles::Fini(la) || !std::isfinite(x) || !std::isfinite(y))return;
        v.sursaut=true;v.sursautA=t;
        Jalon(Morceau::kCombat,"sursaut",t);
        jeu.Sursaut(ped,{la.x+x*6.f,la.y+y*6.f,la.z});  // un lieu, six metres du cote du coup : la distance essayee par VI:MP
    }
    // Sa vie, dite par lui, vient de baisser d'un coup : quelqu'un l'a touche.
    void Reagir(Contexte& c,std::uint32_t p,std::uint32_t t) {
        auto& v=vies_[p];
        if(!c.frais[p] || !(c.etat[p].drapeaux&HNH_VIVANT)){v.connue=false;return;}
        const int vie=c.etat[p].sante,perdu=v.connue ? v.vie-vie : 0;
        v.vie=vie;v.connue=true;
        if(perdu>=regles::kTouche) Sursauter(c,p,tirVuA_ && t-tirVuA_<800u ? &tirDe_ : nullptr,t);
    }
    // L'événement visuel ne retire aucune santé. La victime utilise uniquement
    // le DEGATS validé, même si ce second message arrive en premier.
    void Temoin(Contexte& c,const HnhEvenement& e) {
        if(e.vers!=regles::kTous || e.a>=HNH_JOUEURS || e.a==e.de || e.a==c.ma_place ||
           !e.b || e.b>0xffffffffu || e.force!=0.f || !Permis(c.ma_place))return;
        // 1.17 : ce que je fais, moi qui regarde, n'y change rien : en voiture, dans un menu ou en mode passif, je vois les autres se battre.
        const auto cible=static_cast<std::uint32_t>(e.a);
        if(!A_Pied(c,cible,true) || ((c.passifs>>e.de | c.passifs>>cible)&1u))return;
        const auto autre=c.pantin[cible];
        if(!Valable(autre) || Meme(autre,c.moi) || Meme(autre,c.pantin[e.de]) ||
           !jeu.Existe(autre) || jeu.Mort(autre))return;
        const auto la=jeu.Place(autre);
        if(!(regles::Distance(la,{e.pos[0],e.pos[1],e.pos[2]})<=regles::kPorteeCoup))return;
        const auto t=jeu.Maintenant();
        Orienter(c,e.de,static_cast<std::uint32_t>(e.b),la,t);
        if(const auto lui=c.pantin[e.de];Montre(1) && Valable(lui) && jeu.Existe(lui)) {
            const Point de=jeu.Place(lui);
            Sursauter(c,cible,&de,t);
        }
    }
    struct Du {  // ce que j'ai pris a un joueur, et que le reseau n'a pas encore accepte
        float force = 0.0f;
        regles::Genre genre = regles::Genre::kCoup;
        std::uint32_t arme = 0, depuis = 0;
        Point lieu{};
        int fois = 0;  // combien de coups dans ce message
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
        // 1.16 : quand les tirs se montrent, il est lu a chaque image, l'etat (trente fois par seconde) en manquerait.
        const bool dire = Montre(2);
        if (ModeStable() ? !(c.etat[c.ma_place].drapeaux&HNH_TIRE) && !(dire && jeu.Tire(moi)) : !jeu.Tire(moi)) return;
        tireA_ = t ? t : 1;
        if (tirDitA_ && t - tirDitA_ < (dire ? regles::kRafaleMs : regles::kTirMs)) return;
        tirDitA_ = tireA_;
        if (ModeStable()) {
            // Le jeu garde le tir local. Ne pas créer un deuxième projectile
            // sur l'autre PC, ni lire la caméra pour un seul effet visuel.
            ++tirs_;
            if (!dernierSignal_ || t-dernierSignal_>=1000u) {
                dernierSignal_=t?t:1;
                Noter("hnh_combat tirs_locaux=%u",static_cast<unsigned>(tirs_));
            }
            if (!dire) return;
            // L'arme et le point vise de mon etat (lire_moi) ; en voiture, il ne dit pas ce point : la camera.
            const HnhEtat& e = c.etat[c.ma_place];
            const Point ou = (e.drapeaux & HNH_VISE) ? Point{e.vise[0], e.vise[1], e.vise[2]} : jeu.Vise();
            if (e.arme && regles::Fini(ou) && Envoyer(c, HNH_EV_TIR, regles::kTous, e.arme, ou, 0.0f, tirs_, 0)) ++bilan_.tirs;
            return;
        }
        const Point la = jeu.Vise();
        if (regles::Fini(la)) Envoyer(c, HNH_EV_TIR, regles::kTous, jeu.Arme(moi), la, 0.0f, ++tirs_, 0);
    }
    // 1.17 : l'image de ce tir est tombee dans un trou du script, mais il a touche : les autres le voient quand meme, vers celui qu'il a touche.
    void TirManque(Contexte& c, const Point& la, std::uint32_t t) {
        const std::uint32_t arme = c.etat[c.ma_place].arme;
        if (!Montre(2) || !arme || (tirDitA_ && t - tirDitA_ < regles::kRafaleMs)) return;
        tirDitA_ = t ? t : 1;
        if (Envoyer(c, HNH_EV_TIR, regles::kTous, arme, la, 0.0f, ++tirs_, 0)) ++bilan_.tirs;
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
            // 1.16 : a la portiere, si : la replique ne perd de la vie que par ce joueur-ci (Protege), et rien ne lui est ecrit.
            if (Partage(c,p) || (Porte(c,p) && !(Montre(2) && jeu.Protege()))) {
                s.pret=false;
                Oublier(p,Partage(c,p) ? regles::Refus::kVoiture : regles::Refus::kPorte);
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
            s.vraie = std::clamp(jeu.Vraie(lui), 1, 100000);
            s.plein = s.vraie * 10;
        }
        // A plus de 80 m : lire sa sante, rien de plus. Lui en ecrire une, ou demander qui l'a blesse, peut arreter le jeu (VI:MP).
        const bool loin=ModeStable() && Loin(moi,lui,s.loin);
        if (s.loin && !loin) s.pret=false;  // de retour : sa reserve est refaite
        s.loin=loin;
        if (c.frais[p] && !(c.etat[p].drapeaux & HNH_VIVANT)) {  // mort chez lui : son corps ne se mesure plus, et rien ne le releve ici
            s.pret = false;
            return;
        }
        if (!s.pret) {
            if (jeu.Mort(lui)) return;  // il revient a la vie : « pantins » lui fait un corps neuf, la ou il est
            if (assis || loin) s.lue=jeu.Sante(lui);
            else Rendre(s);
            s.pret = true;
            return;
        }
        const int h = jeu.Sante(lui), avant = s.lue;
        if (h >= avant) {
            s.lue = h;
            return;
        }
        // De loin, pas de question : seul le joueur de ce PC peut blesser une replique (pantins::Preparer), sa perte vient donc de moi.
        // (Au niveau 0 rien ne l'en protege : de loin, sa perte peut venir d'un passant, elle ne se compte pas.)
        const bool deMoi = loin ? Montre(1) && jeu.Protege() : jeu.BlessePar(lui, moi);
        if (deMoi) {vies_[p].parMoi=true;vies_[p].parMoiA=t;}
        // La voiture ou je suis l'a-t-elle touche ? A demander avant de tout effacer (Rendre), et jamais de loin. Au niveau 2 seulement :
        // apres un arret du jeu ici, le launcher baisse d'un cran, et ces deux questions neuves ne sont plus posees.
        regles::Indices i;
        i.monte = c.assis[c.ma_place] || c.etat[c.ma_place].vehicule;
        i.assis = assis;
        i.tire = (tireA_ && t - tireA_ < regles::kTirRecent) || (c.etat[c.ma_place].drapeaux & HNH_TIRE);
        if (deMoi && i.monte && !loin) {
            if (Montre(2)) Jalon(Morceau::kCombat,"choc ou balle",t);
            const signed char roues = Montre(2) ? jeu.ParVoiture(lui) : static_cast<signed char>(-1);
            i.roues = roues > 0, i.inconnu = roues < 0;
        }
        const bool trace=ModeStable() && deMoi && Signaler(impacts_,t);
        if (trace) Noter("hnh_combat impacts=%u",impacts_.compte);
        // Garder le lieu de l'impact avant de relever la réplique. Si le jeu
        // la remplace en cours de route, ne plus toucher à l'ancien personnage
        // mais transmettre quand même les dégâts déjà constatés.
        const Point la = deMoi ? jeu.Place(lui) : Point{};
        if (assis || loin) {
            // Pour une cible dans un autre véhicule, constater la perte
            // suffit. Ne pas relever, réarmer ni soigner un corps embarqué.
            // 1.17 : « blesse par moi » s'efface quand meme. Sinon, apres ma premiere balle, chaque choc de sa voiture passait pour une autre.
            if (deMoi && !loin && Montre(2)) {
                Jalon(Morceau::kCombat,"touche en voiture",t);
                jeu.Oublier(lui);
            }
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
        if (!deMoi) return;
        const Point ici = jeu.Place(moi);
        if (!regles::Fini(ici) || !regles::Fini(la)) return;
        const std::uint32_t mien = c.etat[c.ma_place].drapeaux;
        i.distance = regles::Distance(ici, la);
        i.frappe = (mien & HNH_FRAPPE) && !(mien & HNH_TIRE);
        i.canon = Montre(1) && jeu.Canon(c.etat[c.ma_place].arme);
        const regles::Source source = regles::DOu(i);
        if (source == regles::Source::kVoiture) { ++bilan_.chocs; return; }  // renverse, ou cogne dans la sienne : son PC le compte, une seule fois
        const bool balle = source == regles::Source::kTir;
        const regles::Genre g = balle ? regles::Genre::kTir : regles::Genre::kCoup;
        const float f = regles::Perte(avant, h, s.vraie, g);
        if (!(f > 0.0f)) return;
        ++bilan_.donnes;
        bilan_.pire = std::max(bilan_.pire, static_cast<unsigned>(std::min(9999.0f, static_cast<float>(avant - std::max(h, 0)) * regles::kPleine / static_cast<float>(s.vraie))));
        if (!vivant_) return Refuser(regles::Refus::kMort);
        if (!Permis(c.ma_place)) return Refuser(regles::Refus::kInterdit);
        if (EnPaix(c, p)) return Refuser(regles::Refus::kPassif);
        if (Partage(c,p)) return Refuser(regles::Refus::kVoiture);  // un choc de la voiture ou nous sommes tous les deux : son jeu le compte deja
        if (balle && i.canon && !i.tire) TirManque(c, la, t);
        if (!balle && !A_Pied(c,p,true)) return Refuser(Empeche(c,p));
        if (!balle && (!A_Pied(c,c.ma_place,true) || (mien & HNH_PAUSE))) return Refuser(Empeche(c,c.ma_place));
        Du& d = dus_[p];
        if (!(d.force > 0.0f)) d = {0.0f, g, 0, t};
        d.force += f;
        ++d.fois;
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
        // 1.17 : il est tombe, ou je suis tombe, depuis : le coup a ete donne quand meme. Seul ce qui l'aurait empeche en frappant l'annule.
        using regles::Refus;
        const Refus non = t - d.depuis > 2000 ? Refus::kVieux : ModeStable() && Partage(c,p) ? Refus::kVoiture : ModeStable() && Porte(c,p) && !AvecBalle(d.genre) ? Refus::kPorte :
                          !Permis(c.ma_place) ? Refus::kInterdit : EnPaix(c,p) ? Refus::kPassif : !regles::Fini(ici) ? Refus::kMalFait : Refus::kAucun;
        if (non != Refus::kAucun) return Oublier(p, non);
        const float f = std::min(d.force, regles::Plafond(d.genre));
        const std::uint32_t prochain=suite_==0xffffffffu ? 1u : suite_+1u;
        if (!Envoyer(c, HNH_EV_DEGATS, p, d.arme, ici, f, regles::Numero(prochain, d.genre), c.temps_ms)) return;
        suite_=prochain;
        ++bilan_.envoyes;
        bilan_.groupes += d.fois - 1;  // plusieurs coups dans un message, ou un message de plus pour le reste d'un coup
        d.fois = 0;
        if(d.genre==regles::Genre::kCoup) {
            donne_=true;porteA_=t;
            Envoyer(c,HNH_EV_COUP,regles::kTous,d.arme,d.lieu,0.f,p,suite_);
        }
        if (ModeStable() && Signaler(envois_,t)) Noter("hnh_combat envois=%u",envois_.compte);
        c.combat_ms = t ? t : 1;
        d.force -= f;
        if (d.force < 0.5f) d = {};
    }
    // Ce qui attendait pour lui ne partira pas : chaque coup garde sa raison.
    void Oublier(std::uint32_t p, regles::Refus r) {
        raisons_[static_cast<std::size_t>(r)] += static_cast<unsigned>(std::max(0, dus_[p].fois));
        dus_[p] = {};
    }
    void Recevoir(Contexte& c, const HnhEvenement& e) {
        const Poignee moi = c.moi;
        if (e.vers != c.ma_place) return;
        ++bilan_.recus;
        const auto non = [this](regles::Refus r) { ++bilan_.refuses, Refuser(r); };
        if (!(c.presents >> e.de & 1u) || !Valable(moi) || !jeu.Existe(moi)) return non(regles::Refus::kAbsent);
        // Dans la meme voiture, un choc se compte deja ici. A la portiere : sa balle est partie avant qu'il ne monte, ou en sortant ; elle compte.
        if (ModeStable() && Partage(c,e.de)) return non(regles::Refus::kVoiture);
        if (ModeStable() && Porte(c,e.de) && !AvecBalle(static_cast<regles::Genre>(e.a >> 32))) return non(regles::Refus::kPorte);
        const std::uint32_t t = jeu.Maintenant();
        const Poignee lui = c.pantin[e.de];
        const bool la = c.frais[e.de] && Valable(lui) && !Meme(moi,lui) && jeu.Existe(lui);
        // 1.17 : la ou il est, dit par lui. Sa copie peut etre restee bloquee plus loin ; son poing, lui, vient bien de la.
        const Point chezMoi{c.etat[e.de].pos[0], c.etat[e.de].pos[1], c.etat[e.de].pos[2]};
        const regles::Recu r{static_cast<std::uint32_t>(e.a), static_cast<regles::Genre>(e.a >> 32), e.force, {e.pos[0], e.pos[1], e.pos[2]}};
        const bool coup=r.genre==regles::Genre::kCoup;
        const regles::Refus pourquoi = !Permis(c.ma_place) ? regles::Refus::kInterdit : EnPaix(c, e.de) ? regles::Refus::kPassif :
                                       coup && !A_Pied(c,c.ma_place,true) ? Empeche(c,c.ma_place) : coup && !AuPoing(c,e.de) ? Empeche(c,e.de) : regles::Refus::kAucun;
        const regles::Moi m{vivant_ && !jeu.Mort(moi), pourquoi == regles::Refus::kAucun, t, revenu_, jeu.Place(moi), pourquoi};
        float force = 0.0f;
        refus_ = regles::Juger(envoyeurs_[e.de], r, m, la ? &chezMoi : nullptr, &force);
        if (refus_ == regles::Refus::kAucun && !jeu.PeutEtreBlesse(moi)) refus_ = regles::Refus::kProtege;  // « ne peut pas etre blesse », dans son menu
        if (refus_ != regles::Refus::kAucun) return non(refus_);
        ++bilan_.comptes;
        touchePar_ = e.de, toucheA_ = t, toucheArme_ = e.numero;
        c.combat_ms = t ? t : 1;
        const int vie=jeu.Sante(moi), pleine=jeu.Maximum(moi), reste=regles::Reste(vie, pleine, force);
        const bool trace=ModeStable() && Signaler(demandes_,t);
        if (trace) Noter("hnh_combat demandes=%u",demandes_.compte);
        jeu.Blesser(moi, reste, la ? lui : Poignee{});
        if (pleine>0) bilan_.pris += static_cast<unsigned>(std::max(0, vie-std::max(0,jeu.Sante(moi))))*1000u/static_cast<unsigned>(pleine);  // relue : le jeu l'a-t-il vraiment prise ?
        if(coup) {
            recu_=true;recuA_=t;
            if(reste>0) Orienter(c,e.de,r.suite,m.ici,t);
        }
        if(reste>0) Sursauter(c,c.ma_place,&r.de,t);  // jusqu'ici ma vie baissait sans que rien ne le montre
        if(reste>0) Coucher(c,force,t);
        if (trace) Noter("hnh_combat retours=%u",demandes_.compte);
    }
    // 1.17. Roue de coups par les autres, je tombe un peu plus d'une seconde, et le jeu me releve. C'est le seul ordre donne a mon propre personnage,
    // et il n'a jamais ete vu en jeu : eteint au depart, HNH_COMBAT_CHUTE=1 l'allume. Les autres le voient par « gestes » (IS_PED_RAGDOLL).
    void Coucher(Contexte& c, float force, std::uint32_t t) {
        if (!debutChute_ || t - debutChute_ >= regles::kChuteFenetre) debutChute_ = t ? t : 1, prisChute_ = 0.0f;
        prisChute_ += force;
        if (prisChute_ < regles::kChutePris || (tombeA_ && t - tombeA_ < regles::kEntreChutes) || Niveau("HNH_COMBAT_CHUTE",0,1)==0 || !ModeStable() ||
            !A_Pied(c,c.ma_place) || (c.etat[c.ma_place].drapeaux&HNH_SAUTE)) return;
        tombeA_ = t ? t : 1, prisChute_ = 0.0f;
        Jalon(Morceau::kCombat,"tomber",t);
        jeu.Tomber(c.moi, static_cast<int>(regles::kChuteMs));
    }
    // Le tir d'un autre : une balle sans degat, de son personnage vers le point qu'il visait, seulement s'il porte ici cette arme-la.
    void Montrer(Contexte& c, const HnhEvenement& e) {
        const std::uint32_t t = jeu.Maintenant();
        const bool neuf = Montre(2);
        if (montreA_[e.de] && t - montreA_[e.de] < (neuf ? regles::kTirVuMs : regles::kMontreMs)) return;
        auto& a = attentes_[e.de];
        if (a.depuis) ++bilan_.manques;  // un seul attend : le dernier
        a = {};
        const Vu vu = Tirer(c, e, neuf, t);
        if (vu == Vu::kPasEncore && neuf) a = {e, t ? t : 1, t};
        else if (vu != Vu::kOui) ++bilan_.manques;
    }
    // Un tir qui n'a pas pu se voir en arrivant (l'arme n'est pas encore dans sa main, sa ligne passait trop pres de moi) : il se voit des que possible.
    void Retenter(Contexte& c, std::uint32_t p, std::uint32_t t) {
        auto& a = attentes_[p];
        if (t - a.essaye < 50u) return;
        a.essaye = t;
        const Vu vu = Montre(2) && t - a.depuis <= regles::kAttenteTir ? Tirer(c, a.e, true, t) : Vu::kNon;
        if (vu == Vu::kPasEncore) return;
        if (vu == Vu::kNon) ++bilan_.manques;
        a = {};
    }
    enum class Vu { kNon, kPasEncore, kOui };
    Vu Tirer(Contexte& c, const HnhEvenement& e, bool neuf, std::uint32_t t) {
        const Poignee lui = c.pantin[e.de];
        Point la{e.pos[0], e.pos[1], e.pos[2]};
        if (!Valable(lui) || !jeu.Existe(lui) || !regles::Fini(la) || !e.numero) return Vu::kNon;
        if (neuf && (!Valable(c.moi) || !jeu.Existe(c.moi) || !c.frais[e.de] || !(c.etat[e.de].drapeaux & HNH_VIVANT) || jeu.Mort(lui) || Loin(c.moi, lui, false))) return Vu::kNon;
        const std::uint32_t voiture = c.assis[e.de];
        // A pied, l'arme en main ici dit que le jeu l'a chargee. Assis, sa replique n'en a pas : personne ne lui donne d'ordre, seule la balle part.
        if (!(neuf && voiture) && jeu.Arme(lui) != e.numero) return Vu::kPasEncore;
        Point de = jeu.Place(lui), bouche;
        de.z += 0.55f;  // la position d'un personnage est au bassin
        const float d = regles::Distance(de, la);
        if (!(d > 1.0f) || d > 1000.0f) return Vu::kNon;
        // Ce que la balle traverse au depart : la voiture d'ou il tire, ou l'arme qu'il tient. Jamais lui : le jeu jette une balle qui ignore une copie.
        Poignee sauf = voiture && voiture <= HNH_VEHICULES ? c.vehicule[voiture] : Poignee{};
        if (!voiture && jeu.Bouche(lui, &bouche, &sauf) && regles::Distance(bouche, de) <= 3.0f) de = bouche;
        else de = {de.x + (la.x - de.x) * 0.7f / d, de.y + (la.y - de.y) * 0.7f / d, de.z + (la.z - de.z) * 0.7f / d};  // devant lui, pas dans lui
        const bool maVoiture = VehiculeOuPorte(c, c.ma_place) && !Partage(c, e.de);  // la notre a tous les deux est deja traversee
        if (!regles::Ecarter(de, la, jeu.Place(c.moi), maVoiture ? regles::kMargeMonte : regles::kMargeAPied)) return Vu::kPasEncore;
        montreA_[e.de] = t ? t : 1;
        Jalon(Morceau::kCombat, "tir montre", t);
        if (!jeu.MontrerTir(e.numero, de, la, sauf)) return Vu::kNon;
        ++bilan_.montres;
        tirDe_ = de;
        tirVuA_ = t ? t : 1;
        return Vu::kOui;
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
    struct Attente { HnhEvenement e{}; std::uint32_t depuis = 0, essaye = 0; };
    std::array<Attente, HNH_JOUEURS> attentes_{};       // le dernier tir de chacun qui n'a pas encore pu se voir
    // Depuis la derniere ligne du journal. donnes : ce que j'ai pris a une copie ; envoyes : les messages partis ; chocs : laisses a « voitures » ;
    // tirs : les miens, dits ; montres, manques : ceux des autres, vus ici ou non ; gestes : leurs poings vus ici ; pire : la plus grosse perte mesuree ;
    // pris : ce que ces coups m'ont vraiment pris de vie, relu dans le jeu. Zero avec des `comptes` : ce jeu refuse d'ecrire ma vie.
    struct Bilan { unsigned donnes=0,envoyes=0,recus=0,comptes=0,refuses=0,chocs=0,renverse=0,tirs=0,montres=0,manques=0,gestes=0,pire=0,pris=0; int groupes=0; } bilan_{};
    std::array<unsigned, static_cast<std::size_t>(regles::Refus::kNombre)> raisons_{};
    std::uint32_t bilanA_ = 0;
    bool regleDite_ = true;
    std::uint32_t debutChute_ = 0, tombeA_ = 0;
    float prisChute_ = 0.0f;
    std::uint32_t tempsRefuse_ = 0;
    bool vivant_ = true, permis_ = true, caseDite_ = true;
    std::uint32_t hote_ = 0;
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
// Coupe faute de fonction sure : faire tirer le personnage lui-meme (TASK_SHOOT_WITH_WEAPON : ordre des cases en doute ; _SHOOT_TRIGGER_AT_COORDS :
// « guide », jamais vue en jeu), et lire un temps que l'invite avait impose avant la partie (_GET_FORCED_WEATHER : « guide ») : en partant il
// retrouve le temps du jeu.
namespace N = shvi::nativedb::all;
struct JeuReel {
    using P = Poignee;
    std::uint32_t ms = 0;                      // l'horloge du tour, donnee par la page : une seule pour les quatre morceaux
    mutable std::array<signed char, 15> su{};   // ce que le jeu sait faire : 1 oui, -1 non, 0 pas encore demande ; redemande a chaque partie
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
        static constexpr const char* n[] = {"SHOOT_SINGLE_BULLET_BETWEEN_COORDS_IGNORE_ENTITY", "GET_WEAPONTYPE_GROUP", "IS_WEAPON_A_GUN"};
        if (!Sait(3, n) || !N::IS_WEAPON_A_GUN(arme)) return false;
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
    int Vraie(const P& p) const {  // sa sante pleine d'avant la reserve : « pantins » l'a posee des sa creation (1.16)
#ifdef HNH_ONLINE_PANTINS
        for (const auto& k : pantins::g.corps) if (k.vraie > 0 && Meme(k.ped, p)) return k.vraie;
#endif
        return Maximum(p);
    }
    Point Place(const P& p) const { const auto v = N::GET_ENTITY_COORDS(p, true); return {v.x, v.y, v.z}; }
    bool PeutEtreBlesse(const P& p) const {  // « Ne peut pas etre blesse », dans le menu de mods, vaut aussi en ligne
        static constexpr const char* n[] = {"GET_ENTITY_CAN_BE_DAMAGED"};
        return Sait(6, n) ? N::GET_ENTITY_CAN_BE_DAMAGED(p) : !ModeStable();
    }
    void Blesser(const P& p, int reste, const P& par) const {
        // La réplique distante peut être retirée par le jeu. Le crédit de la
        // touche est déjà conservé par le protocole, sans lier les deux corps.
        if (Montre(1) && reste <= 0) {
            // 1.16 : le dernier coup passe par le code des dégâts du jeu, comme le « /kill » de VI:MP. S'il n'en veut pas, comme avant.
            N::SET_ENTITY_HEALTH(p, 0, P{}, true, true);
            if (Mort(p) || Sante(p) <= 0) return;
        }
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
    // Sans proprietaire : le jeu jette une balle dont le proprietaire est une copie. Ces valeurs-la donnent l'eclair, le son, le trait et les
    // impacts (vu en jeu par VI:MP) ; les noms des deux booleens, dans la table, sont faux.
    bool MontrerTir(std::uint32_t arme, const Point& de, const Point& vers, const P& sauf) const {
        if (!Balle(arme) || (Valable(sauf) && !N::DOES_ENTITY_EXIST(sauf))) return false;
        N::SHOOT_SINGLE_BULLET_BETWEEN_COORDS_IGNORE_ENTITY({de.x, de.y, de.z, 0.0f}, {vers.x, vers.y, vers.z, 0.0f}, 0, true, arme, P{}, true, -1.0f, false, sauf, P{});
        return true;
    }
    // La bouche du canon, sur l'objet qu'il tient en main. Faux : pas trouvee ; `objet` est quand meme l'arme, s'il y en a une.
    bool Bouche(const P& lui, Point* ou, P* objet) const {
        static constexpr const char* n[] = {"GET_CURRENT_PED_WEAPON_ENTITY_INDEX", "GET_ENTITY_BONE_INDEX_BY_NAME", "GET_WORLD_POSITION_OF_ENTITY_BONE"};
        if (!Sait(9, n)) return false;
        const P o = N::GET_CURRENT_PED_WEAPON_ENTITY_INDEX(lui, 0);
        if (!Valable(o) || !N::DOES_ENTITY_EXIST(o)) return false;
        *objet = o;
        const int os = N::GET_ENTITY_BONE_INDEX_BY_NAME(o, 0x614C6A44);  // « gun_muzzle »
        if (os < 0) return false;
        const auto v = N::GET_WORLD_POSITION_OF_ENTITY_BONE(o, os);
        *ou = {v.x, v.y, v.z};
        return regles::Fini(*ou);
    }
    bool Protege() const {
        static constexpr const char* n[] = {"SET_ENTITY_ONLY_DAMAGED_BY_PLAYER"};
        return Sait(10, n);
    }
    bool Canon(std::uint32_t arme) const { return arme && Balle(arme); }
    // Une voiture l'a-t-elle touche depuis le dernier « Oublier » ? 1 oui, 0 non, -1 : ce jeu ne sait pas le dire.
    signed char ParVoiture(const P& p) const {
        static constexpr const char* n[] = {"HAS_ENTITY_BEEN_DAMAGED_BY_ANY_VEHICLE"};
        return !Sait(13, n) ? -1 : N::HAS_ENTITY_BEEN_DAMAGED_BY_ANY_VEHICLE(p) ? 1 : 0;
    }
    void Tomber(const P& p, int duree) const {
        static constexpr const char* n[] = {"TASK_KNOCKED_OUT", "GET_VEHICLE_PED_IS_USING"};
        if (Sait(14, n) && !Valable(N::GET_VEHICLE_PED_IS_USING(p, false))) N::TASK_KNOCKED_OUT(p, duree, false);
    }
    void Sursaut(const P& p, const Point& dOu) const {
        static constexpr const char* n[] = {"_TOGGLE_PLAYER_PED_FLINCH", "GET_VEHICLE_PED_IS_USING"};
        // Assis, rien. Relie apres une coupure, le registre des voitures ne sait pas encore qu'il l'est : on le demande au jeu.
        if (Sait(11, n) && !Valable(N::GET_VEHICLE_PED_IS_USING(p, false))) N::_TOGGLE_PLAYER_PED_FLINCH(p, {dOu.x, dOu.y, dOu.z, 0.0f}, 0.0f);
    }
    // Pour cette image, la main droite (4) ou gauche (3) va vers ce point du monde. Lu dans le programme du jeu : la demande est recopiee, aucune
    // adresse n'en est gardee, et sans une autre a l'image d'apres le bras revient seul ; un corps qui ne peut pas la suivre l'ignore.
    bool Bras(const P& p, const Point& cible, bool gauche) const {
        static constexpr const char* n[] = {"SET_IK_TARGET", "GET_ENTITY_HEADING"};
        if (!Sait(12, n)) return false;
        const Point ou = regles::Main(Place(p), N::GET_ENTITY_HEADING(p), cible, gauche);
        if (!regles::Fini(ou)) return false;
        N::SET_IK_TARGET(p, gauche ? 3 : 4, P{}, -1, {ou.x, ou.y, ou.z, 0.0f}, 0, regles::kBrasAllerMs, regles::kBrasRetourMs);
        return true;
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
#if defined(HNH_VOITURES_1161)
    vehicules::QuandRenverse() = [](std::uint32_t qui, std::uint32_t t) { moteur().RenversePar(qui, t); };
#endif
    moteur().Tour(c);
    c.blessures = moteur().Permis(c.ma_place);
    moteur().DireLeBilan(c, c.temps_ms);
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
inline void permettre_blessures(const Contexte& c, bool oui) { if (JeTiens(c)) moteur().blessures = oui; }
inline void regle_des_blessures(bool oui) { moteur().Regle(oui); }

}  // namespace hnh_online::combat
#endif  // HNH_ONLINE_COMBAT_SANS_JEU
