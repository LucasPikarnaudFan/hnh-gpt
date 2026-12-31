// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne, 1.17 : la copie d'un ami a pied est la ou il est, a sa hauteur, tournee comme lui. « pantins » lui donne ses ordres de marche ; ici, rien que
// ce que la marche ne fait pas : la ramener doucement sur lui, la tourner, et la poser quand elle est trop loin ou au mauvais etage.
//
// Lu dans le programme (jeu 1.0.2.1), le 31 decembre :
//   * GET_ENTITY_COORDS d'une personne rend son bassin, un metre au-dessus de ses pieds. La naissance (0x4bed600) ajoute ce metre elle-meme quand sa case 10
//     est vraie (0x4bed6ff) : les copies naissaient donc un metre trop haut, tombaient, et restaient debout sur ce qu'il y avait dessous (NaitreIci).
//   * SET_ENTITY_COORDS_NO_OFFSET, premiere case fausse : le jeu coupe les taches et lit le morceau 0x12 sans regarder s'il est la (0x1c97b64). Vraie : il
//     garde la marche en cours, et ne le lit pas (0x1cab031).
//   * La meme fonction attend ensuite la fin des calculs d'animation de cette personne (0x95f180). Demandes mais pas lances, personne ne les finira : le jeu se
//     fige. C'est arrive deux fois (r8b, et l'hote le 31 decembre a 01:22). AuRepos regarde donc, juste avant, la meme chose que cette attente.
//   * Elle ecrit aussi la « place d'avant » de cette personne sans regarder si elle l'a encore (0x1e18e8e) : sans elle, le jeu s'arrete, meme pour dix
//     centimetres. SePosera le demande au jeu juste avant chaque pose, dans la meme image (tables::SePose).
// Rien ici ne touche une personne simplifiee, assise ou a une portiere : l'appelant l'a verifie.
#pragma once
#include "hnh_online_contexte.hpp"
#include "hnh_online_tables.hpp"

#include <shvi/natives_full.hpp>
#include <shvi/shvi.hpp>

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstring>

namespace hnh_online::placement {

namespace A = shvi::nativedb::all;
using Ref = shvi_entity_ref;
using shvi::nativedb::Vec3;

// Un reglage par nouveaute : 0 la coupe, et tout redevient comme en 1.16.1.
inline bool Pose() { static const bool oui = Niveau("HNH_CORPS_POSE", 1, 1) != 0; return oui && ModeStable(); }
inline bool Glisse() { static const bool oui = Niveau("HNH_CORPS_GLISSE", 2, 2) != 0; return oui && ModeStable(); }
inline bool ParPetitsPas() { static const bool oui = Niveau("HNH_CORPS_GLISSE", 2, 2) == 2; return oui && Pose(); }  // 1 : la poussee seule
inline bool ParRelais() { static const bool oui = Niveau("HNH_CORPS_RELAIS", 1, 1) != 0; return oui && ModeStable(); }

inline constexpr float kRad = 0.017453292f, kDeg = 57.29578f;
inline constexpr float kBassin = 1.0f;                          // metres : du sol au bassin
inline constexpr float kPart = 10.0f;                           // par seconde : en 0,3 s, il reste un vingtieme de l'ecart
inline constexpr float kDebut = 0.18f, kFin = 0.05f;            // metres, a l'arret : il commence a etre ramene, et cesse. En marche : toujours
inline constexpr float kElan = 6.0f, kElanArret = 4.0f;         // m/s, la correction au plus : il avance ; il est arrete
inline constexpr float kSourd = 0.35f;                          // metres : un tel ecart qui dure 0,45 s malgre la poussee, c'est que le jeu ne l'ecoute pas
inline constexpr std::uint32_t kSourdMs = 450, kPasMs = 10000, kVainMs = 1000;  // alors, pendant dix secondes, des petits pas poses (VI:MP le fait dans ce jeu)
inline constexpr float kPasPart = 7.5f, kPasMax = 0.30f;        // par seconde (un huitieme de l'ecart par image), et metres au plus par image
inline constexpr float kPoser = 1.5f, kPoserVite = 8.0f;        // metres : au-dela, ses pas ne le rattrapent pas en 0,3 s
inline constexpr std::uint32_t kPoserMs = 120, kPoserViteMs = 50;
inline constexpr float kHaut = 0.6f;                            // metres : ni une pente, ni une marche ; un autre etage, un toit, ou quelqu'un sous ses pieds
inline constexpr std::uint32_t kHautMs = 350;
inline constexpr float kTourneVite = 720.0f;                    // degres par seconde : un demi-tour en un quart de seconde
inline constexpr float kLoinDesAutres = 3.0f;                   // metres : rien ne nait plus pres d'une voiture ou de quelqu'un
inline constexpr std::uint32_t kPlaceMs = 3000, kChercheMs = 250;  // aucune place libre : il attend, trois secondes au plus, et on cherche quatre fois par seconde

// Les essais n'ont pas la memoire du jeu : ils disent ici si un calcul d'animation attend. 1 : non, au repos. 0 : oui. -1 : inconnu.
struct Imitees { int (*repos)(const Ref&) = nullptr; };
inline Imitees& Essai() { static Imitees e; return e; }

// Peut-on la poser dans cette image ? Le meme chemin que l'attente du jeu : le directeur d'animation (0x4d9fa40), puis ses cinq places (0x95f180) ; un objet dont
// l'octet 0xfe n'est pas nul a un calcul en attente (0x542c613).
inline tables::Avis AuRepos(const Ref& ped) {
    using tables::Avis;
    using tables::Lire;
    if (Essai().repos) { const int r = Essai().repos(ped); return r > 0 ? Avis::kOui : r == 0 ? Avis::kNon : Avis::kInconnu; }
    static const std::uint64_t sortes = tables::Designe(0x4d9fa65, 0x488D15, 0xabbf3b0), tampon = tables::Designe(0x95f186, 0x0FB605, 0x9e40e88);
    static const std::uint64_t base = tables::Base();
    const std::uint32_t id = sortes && tampon ? tables::Interne(ped) : 0;
    if ((id & 0x3E0000u) != 0x60000u) return Avis::kInconnu;
    std::uint8_t connue = 0, colonne = 0xFF, b = 0xFF;
    const std::uint64_t sorte = sortes + (id >> 17 & 31u) * 0x238ull;
    std::uint32_t largeur = 0;
    std::uint64_t table = 0, reserves = 0, reserve[2] = {}, directeur = 0;
    std::uint16_t place = 0xFFFF;
    if (!Lire(base + 0x9974ab0, connue) || !connue || !Lire(sorte + 0x14, largeur) || !largeur || largeur > 4096 || !Lire(sorte + 0x38, colonne) || colonne == 0xFF ||
        !Lire(sorte + 0x20, table) || !table || !Lire(sorte + 0x30, reserves) || !reserves || !Lire(table + 2ull * (static_cast<std::uint64_t>(id & 0x1FFFFu) * largeur + colonne), place) ||
        place == 0xFFFF || !Lire(reserves + 16ull * colonne, reserve) || !reserve[0] || !Lire(reserve[0] + place * reserve[1] + 0x30, directeur) || !directeur ||
        !Lire(tampon, b) || b > 3) return Avis::kInconnu;
    std::uint8_t cases[5] = {};
    if (!Lire(directeur + 6u * b + 0x19, cases)) return Avis::kInconnu;
    for (const std::uint8_t c : cases) {
        if (c == 0x1E) continue;
        std::uint64_t objet = 0;
        std::uint8_t attend = 1;
        if (c > 0x1E || !Lire(directeur + 0xa0 + 8ull * c, objet)) return Avis::kInconnu;
        if (!objet) continue;
        if (!Lire(objet + 0xfe, attend)) return Avis::kInconnu;
        if (attend) return Avis::kNon;
    }
    return Avis::kOui;
}

// ------------------------------------------------------------------ naitre
struct Naissance { float pos[3] = {}; bool pieds = false, serre = false; };  // pieds : cette hauteur est celle du sol, et la case 10 le dit au jeu
// Le sol sous ce point, cherche depuis `monte` metres plus haut. Faux : ce jeu ne sait pas le dire, ou le decor n'est pas charge la.
inline bool SolSous(float x, float y, float z, float monte, float& sol) {
    if (!shvi::native_exists("GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD")) return false;
    alignas(16) float ou[4] = {}, vers[4] = {};
    if (!A::GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD(Vec3{x, y, z + monte, 0.0f}, shvi_p2u(ou), shvi_p2u(vers)) || !std::isfinite(ou[0]) || std::fabs(ou[0]) > 5000.0f) return false;
    sol = ou[0];
    return true;
}
// `bassin` : la hauteur recue est celle d'une personne debout ; le corps nait exactement la. Sinon c'est celle du centre d'une voiture : il nait debout sur le sol.
inline Naissance NaitreIci(const float ou[3], bool bassin) {
    Naissance n;
    std::memcpy(n.pos, ou, sizeof(n.pos));
    float sol = 0;
    if (bassin) return n;
    if (SolSous(ou[0], ou[1], ou[2], 1.0f, sol) && sol > ou[2] - 2.5f) n.pos[2] = sol, n.pieds = true;
    else n.pos[2] += 0.5f;
    return n;
}
// Quelqu'un ou une voiture a moins de trois metres : il nait un peu plus loin, sur le meme sol, et il est pose a sa place avant d'etre montre. Faux : aucune place
// libre, et l'appelant attend. `trop(x, y, z)` : c'est encore trop pres de quelqu'un. `assis` : sa voiture l'emmenera, un sol inconnu ne gene pas.
template <class F> inline bool Ecarter(float (&pos)[3], bool assis, F&& trop) {
    if (!trop(pos[0], pos[1], pos[2])) return true;
    for (const float loin : {3.3f, 4.6f, 6.5f})
        for (int k = 0; k < 8; ++k) {
            const float a = static_cast<float>(k) * 0.7853982f, x = pos[0] + loin * std::cos(a), y = pos[1] + loin * std::sin(a);
            float sol = 0;
            if (trop(x, y, pos[2])) continue;
            const bool su = SolSous(x, y, pos[2], 0.6f, sol);
            if (su ? std::fabs(sol + kBassin - pos[2]) > 0.9f : !assis) continue;
            pos[0] = x, pos[1] = y;
            if (su) pos[2] = sol + kBassin;
            return true;
        }
    return false;
}

// ------------------------------------------------------------------ ce que dit le journal, pour les dix dernieres secondes
struct Compte {
    double ecart = 0, hauteur = 0, demande = 0, fait = 0;
    float pireEcart = 0, pireHauteur = 0;
    unsigned mesures = 0, remis = 0, attentes = 0, poussees = 0, pas = 0, neufs = 0, relais = 0;
    unsigned refus = 0;             // poses refusees : il lui manque sa « place d'avant »
    float refusM = 0;               // et la plus proche de moi, en metres
    double loin = 0;                // au loin, simplifiee : sans ordre, elle n'est qu'a peu pres a sa place
    float pireLoin = 0;
    unsigned loins = 0;
};

// ------------------------------------------------------------------ chaque image, pour une copie entiere, a pied, loin de toute portiere
struct Suivi {
    Ref ped{};
    std::uint32_t t = 0, remisA = 0, attendA = 0, loinA = 0, hautA = 0, sourdA = 0, pasA = 0, vainA = 0;
    float avant[2] = {}, voulu[2] = {}, remisOu[3] = {};
    int remis = 0;                  // combien de fois de suite au meme endroit : chaque fois, elle attend deux fois plus
    bool lu = false, pousse = false, pas = false;  // pas : le jeu n'ecoute pas la poussee
};
struct Demande {
    bool avance = false;            // le vrai se deplace
    bool enLAir = false;            // il saute, tombe ou nage : sa hauteur est a lui
    bool vise = false;              // son arme tourne deja son corps
    bool geste = false;             // un geste tient la copie : il la deplace lui-meme
    bool ici = true;                // sa vraie place est pres de moi : sa copie peut y etre posee
    float moi[3] = {};              // ou je suis : une copie ne m'ecrase pas, et ne me pousse pas
};
enum class Fait : std::uint8_t { kRien, kRemis, kImpossible };  // kImpossible : elle devrait etre posee, et ne peut pas l'etre

// Un geste qui dure se note une fois par seconde : si le jeu s'arrete, le temoin dit ce qui se faisait vraiment.
inline void Note(std::uint32_t& dit, const char* quoi, std::uint32_t t) { if (!dit || t - dit >= 1000u) Jalon(Morceau::kPantins, quoi, t), dit = t ? t : 1; }
inline float Reste360(float a) { return std::remainder(a, 360.0f); }
inline Vec3 Vitesse(const Ref& r) { return shvi::invoke<Vec3>(shvi::sdk::EngineHash("GET_ENTITY_SPEED_VECTOR"), r.lo, r.hi, false); }
inline void Orienter(const Ref& ped, float degres) { A::SET_ENTITY_HEADING(ped, Reste360(degres) * kRad); }

// A demander avant chaque pose, meme d'un petit pas, dans la meme image. Refuse : la vitesse et l'orientation seules, ou un corps neuf.
inline bool SePosera(Compte& n, const Ref& ped, float deMoi) {
    if (tables::SePose(ped, false, deMoi <= 45.0f)) return true;
    if (!n.refus++ || deMoi < n.refusM) n.refusM = deMoi;
    return false;
}
// La poser, dans cette image si rien ne l'empeche. kImpossible : refuse, ou une demi-seconde d'attente et ce n'est toujours pas possible.
inline void Mettre(const Ref& ped, float x, float y, float z) { A::SET_ENTITY_COORDS_NO_OFFSET(ped, Vec3{x, y, z, 0.0f}, true, false, false, -1.0f); }
inline Fait Poser(Suivi& s, Compte& n, const Ref& ped, const float ou[3], float cap, std::uint32_t t, float deMoi) {
    if (!Pose() || !shvi::native_exists("SET_ENTITY_COORDS_NO_OFFSET")) return Fait::kImpossible;
    if (s.remis > 1 && std::hypot(ou[0] - s.remisOu[0], ou[1] - s.remisOu[1], ou[2] - s.remisOu[2]) > 1.0f) s.remis = 1;  // il a bouge depuis (un ascenseur, une echelle)
    if (s.remis && t - s.remisA < std::min(600u << std::min(s.remis - 1, 4), 8000u)) return Fait::kRien;
    if (!SePosera(n, ped, deMoi)) return Fait::kImpossible;
    const tables::Avis repos = AuRepos(ped);
    if (repos != tables::Avis::kOui) {
        ++n.attentes;
        if (!s.attendA) s.attendA = t ? t : 1;
        return repos == tables::Avis::kInconnu || t - s.attendA > 500u ? Fait::kImpossible : Fait::kRien;
    }
    Jalon(Morceau::kPantins, "remettre a sa place", t);
    Orienter(ped, cap);  // avant : posee a la limite des soixante-douze metres, elle peut etre simplifiee aussitot
    Mettre(ped, ou[0], ou[1], ou[2]);
    ++n.remis;
    ++s.remis;
    s.remisA = t;
    std::memcpy(s.remisOu, ou, sizeof(s.remisOu));
    s.attendA = s.loinA = s.hautA = s.sourdA = 0;
    s.lu = s.pousse = false;
    return Fait::kRemis;
}

template <class F> inline Fait Suivre(Suivi& s, Compte& n, const Ref& ped, const HnhEtat& e, const float ici[3], float cap, const Demande& d, std::uint32_t t, F&& enLAir) {
    if (s.ped.lo != ped.lo || s.ped.hi != ped.hi) s = Suivi{}, s.ped = ped, s.t = t;
    const std::uint32_t passe = t - s.t;
    const float dt = static_cast<float>(std::clamp(passe, 1u, 125u)) / 1000.0f;
    s.t = t;
    if (passe > 500u) s.loinA = s.hautA = s.attendA = s.sourdA = 0, s.lu = s.pousse = false;  // il etait assis, au loin, ou mon jeu s'est arrete
    const float x = e.pos[0] - ici[0], y = e.pos[1] - ici[1], z = e.pos[2] - ici[2], plat = std::hypot(x, y);
    if (s.lu && passe < 125u) {  // ce que le jeu a fait de la poussee d'avant : le seul moyen de le savoir est la vraie partie
        const float v = std::hypot(s.voulu[0], s.voulu[1]);
        if (v > 0.5f) n.demande += v * dt, n.fait += ((ici[0] - s.avant[0]) * s.voulu[0] + (ici[1] - s.avant[1]) * s.voulu[1]) / v;
    }
    s.lu = false;
    if (!d.geste) {
        n.ecart += plat, n.hauteur += std::fabs(z), ++n.mesures;
        n.pireEcart = std::max(n.pireEcart, plat);
        if (!d.enLAir) n.pireHauteur = std::max(n.pireHauteur, std::fabs(z));
    }
    if (s.remis && t - s.remisA > 5000u) s.remis = 0;

    // Trop loin pour ses pas, ou au mauvais etage : elle est posee, une fois, et la marche reprend a l'image suivante.
    const std::uint32_t la = t ? t : 1;
    if (plat <= kPoser) s.loinA = 0;
    else if (!s.loinA) s.loinA = la;
    if (d.geste || d.enLAir || std::fabs(z) <= kHaut || plat > 3.0f) s.hautA = 0;
    else if (!s.hautA) s.hautA = la;
    const float versMoi[2] = {d.moi[0] - ici[0], d.moi[1] - ici[1]}, deMoi = std::hypot(versMoi[0], versMoi[1]);
    Fait rendu = Fait::kRien;  // elle ne peut pas etre posee : l'appelant le saura, mais elle est poussee quand meme
    const bool loin = s.loinA && t - s.loinA >= (plat > kPoserVite ? kPoserViteMs : kPoserMs), haut = s.hautA && t - s.hautA >= kHautMs;
    if (!loin && !haut) s.attendA = 0;
    else if (!d.geste && d.ici && !enLAir()) {  // en l'air ou a terre, elle n'est jamais posee : elle le sera des qu'elle touche le sol
        float ou[3] = {e.pos[0], e.pos[1], e.pos[2]};
        const float mx = ou[0] - d.moi[0], my = ou[1] - d.moi[1], m = std::hypot(mx, my);  // jamais sur moi : a mon cote
        if (m < 0.7f && std::fabs(ou[2] - d.moi[2]) < 1.5f) ou[0] = d.moi[0] + (m > 0.05f ? mx / m : 1.0f) * 0.7f, ou[1] = d.moi[1] + (m > 0.05f ? my / m : 0.0f) * 0.7f;
        if (rendu = Poser(s, n, ped, ou, e.cap, t, deMoi); rendu == Fait::kRemis) return rendu;
    }

    if (!Glisse() || d.geste) { s.pousse = false, s.sourdA = 0; return rendu; }
    // Tournee comme lui. A l'arret, « pantins » lui donne l'ordre de se tourner : ses pieds bougent.
    if (const float a = Reste360(e.cap - cap); d.avance && !d.vise && std::fabs(a) > 3.0f && shvi::native_exists("SET_ENTITY_HEADING")) {
        const float auPlus = kTourneVite * dt;
        Orienter(ped, cap + std::clamp(a * std::min(1.0f, dt * 14.0f), -auPlus, auPlus));
    }
    // Ramenee sur lui : sa vraie vitesse, plus une part de ce qui manque. La hauteur reste au jeu : une pente, un escalier, un saut.
    s.pousse = plat < 6.0f && (d.avance || plat > (s.pousse ? kFin : kDebut));
    if (!s.pousse) { s.sourdA = 0; return rendu; }
    if (plat <= kSourd || enLAir()) s.sourdA = 0;  // en l'air, elle attend le sol : ce n'est pas la poussee qui manque
    else if (!s.sourdA) s.sourdA = la;
    // Il est arrete, et une seconde de petits pas n'a rien ferme : une voiture ou un mur d'ici la retient. Sans cela, une pose par image, sans fin.
    if (d.avance || plat <= kSourd) s.vainA = 0;
    else if (s.pas && !s.vainA) s.vainA = la;
    const bool vain = s.vainA && t - s.vainA >= kVainMs;
    if (s.pas && t - s.pasA >= kPasMs) s.pas = false, s.sourdA = 0;
    if (!s.pas && s.sourdA && t - s.sourdA >= kSourdMs && ParPetitsPas()) s.pas = true, s.pasA = t;
    const bool contre = deMoi > 0.05f && deMoi < 1.0f && std::fabs(d.moi[2] - ici[2]) < 1.5f;  // tout contre moi : elle ne me pousse pas
    if (s.pas && !vain && plat >= kFin && !(contre && x * versMoi[0] + y * versMoi[1] > 0) && !enLAir() && SePosera(n, ped, deMoi) && AuRepos(ped) == tables::Avis::kOui) {  // sinon la poussee : mieux que rien
        const float pas = std::min(plat * std::min(1.0f, kPasPart * dt), kPasMax);
        ++n.pas;
        static std::uint32_t dit = 0;
        Note(dit, "petits pas", t);
        Mettre(ped, ici[0] + x / plat * pas, ici[1] + y / plat * pas, ici[2]);
        return rendu;
    }
    const float auPlus = d.avance ? kElan : kElanArret;
    const float part = std::min(plat * std::min(kPart, 0.8f / dt), auPlus) / std::max(plat, 0.01f);
    float vx = (d.avance ? e.vitesse[0] : 0.0f) + x * part, vy = (d.avance ? e.vitesse[1] : 0.0f) + y * part;
    if (const float fonce = contre ? (vx * versMoi[0] + vy * versMoi[1]) / deMoi : 0.0f; fonce > 0.5f)
        vx -= versMoi[0] / deMoi * (fonce - 0.5f), vy -= versMoi[1] / deMoi * (fonce - 0.5f);
    if (!shvi::native_exists("SET_ENTITY_VELOCITY")) return rendu;
    const Vec3 reelle = Vitesse(ped);
    if (!std::isfinite(reelle.z) || !std::isfinite(vx) || !std::isfinite(vy) || std::hypot(vx, vy) > 45.0f) return rendu;
    ++n.poussees;
    static std::uint32_t dit = 0;
    Note(dit, "ramener corps", t);
    A::SET_ENTITY_VELOCITY(ped, Vec3{vx, vy, reelle.z, 0.0f});
    s.avant[0] = ici[0], s.avant[1] = ici[1];
    s.voulu[0] = vx, s.voulu[1] = vy;
    s.lu = true;
    return rendu;
}

}  // namespace hnh_online::placement
