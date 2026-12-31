// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne (1.17) : une copie est une marionnette. `Tenir` la met, a chaque image, la ou est la vraie : place avec la hauteur, orientation
// complete, vitesse. De pres comme de loin, vide ou occupee, regardee ou non. Pour la voiture d'un joueur (hnh_online_vehicules.hpp) et pour celles
// de la foule (hnh_online_monde.hpp). Ici, rien ne nait et rien ne part : celui qui appelle dit seulement ou est la vraie.
//
// Ce que fait le jeu, mesure en partie ou lu dans son programme :
//  - a plus de 25 ou 30 m de moi, une vitesse ecrite se relit, mais la voiture n'avance pas et rien ne la porte : il faut la poser a chaque image ;
//  - deplacee de plus de 5 m d'un coup, elle donne un ordre a chacun de ses occupants ; si l'un d'eux est simplifie, le jeu s'arrete : 4,5 m au plus ;
//  - meme pour dix centimetres, il ecrit une « place d'avant » chez elle et chez chaque occupant : on lui demande d'abord s'ils l'ont (tables::SePose) ;
//  - SET_ENTITY_ROTATION lui retire sa vitesse : la place d'abord, puis l'orientation, puis la vitesse ;
//  - SET_ENTITY_COORDS la souleve de 0,81 m, et une vitesse de rotation ecrite empeche d'en descendre : ni l'une ni l'autre, jamais.
#pragma once
#include "hnh_online_contexte.hpp"
#include "hnh_online_tables.hpp"

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <string_view>

namespace hnh_online::fidele {

namespace detail {
struct V { float x = 0, y = 0, z = 0; };
struct Q { float x = 0, y = 0, z = 0, w = 1; };
struct Quatre { float x, y, z, w; };
inline constexpr float kDeg = 57.29578f;
inline V Plus(const V& a, const V& b, float k = 1) { return {a.x + b.x * k, a.y + b.y * k, a.z + b.z * k}; }
inline V Moins(const V& a, const V& b) { return Plus(a, b, -1); }
inline float Point(const V& a, const V& b) { return a.x * b.x + a.y * b.y + a.z * b.z; }
inline float Long(const V& a) { return std::sqrt(Point(a, a)); }
inline V Borner(const V& a, float auPlus) { const float n = Long(a); return n > auPlus ? Plus({}, a, auPlus / n) : a; }
inline bool Fini(const V& a) { return std::isfinite(a.x + a.y + a.z); }
inline Q Mul(const Q& a, const Q& b) {
    return {a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y, a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
            a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w, a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z};
}
inline Q Norme(const Q& q) {
    const float n = std::sqrt(q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w);
    return std::isfinite(n) && n > 1e-6f ? Q{q.x / n, q.y / n, q.z / n, q.w / n} : Q{};
}
inline Q Entre(const Q& a, const Q& b, float part) {
    const float s = a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w < 0 ? -1.0f : 1.0f;
    return Norme({a.x + (s * b.x - a.x) * part, a.y + (s * b.y - a.y) * part, a.z + (s * b.z - a.z) * part, a.w + (s * b.w - a.w) * part});
}
inline float EcartDeg(const Q& a, const Q& b) { return 2 * std::acos(std::min(1.0f, std::fabs(a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w))) * kDeg; }
inline V Devant(const Q& q) { return {2 * (q.x * q.y - q.w * q.z), 1 - 2 * (q.x * q.x + q.z * q.z), 2 * (q.y * q.z + q.w * q.x)}; }
// Ordre 2 du jeu, en radians : lacet z, puis tangage x, puis roulis y.
inline Q DesAngles(const V& r) {
    const Q z{0, 0, std::sin(r.z / 2), std::cos(r.z / 2)}, x{std::sin(r.x / 2), 0, 0, std::cos(r.x / 2)}, y{0, std::sin(r.y / 2), 0, std::cos(r.y / 2)};
    return Norme(Mul(Mul(z, x), y));
}
inline V EnAngles(const Q& q) {
    return {std::asin(std::clamp(2 * (q.y * q.z + q.w * q.x), -1.0f, 1.0f)), std::atan2(-2 * (q.x * q.z - q.w * q.y), 1 - 2 * (q.x * q.x + q.y * q.y)),
            std::atan2(-2 * (q.x * q.y - q.w * q.z), 1 - 2 * (q.x * q.x + q.z * q.z))};
}

template <class R = void, class... Args> inline R Jeu(std::string_view nom, Args... a) { return shvi::invoke<R>(shvi::sdk::EngineHash(nom), a...); }
inline std::uint64_t XY(const V& v) { return shvi_f2u(v.x) | (shvi_f2u(v.y) << 32); }
inline V Lire(const Quatre& q) { return {q.x, q.y, q.z}; }
inline V Place(const shvi_entity_ref& v) { return Lire(Jeu<Quatre>("GET_ENTITY_COORDS", v.lo, v.hi, false)); }

// Radians ou degres ? On compare une fois avec le « devant » que donne le jeu. Tant qu'on ne sait pas, seul le cap suit : lui est en radians.
inline float& Unite() { static float u = 0; return u; }  // 1 : radians ; kDeg : degres ; 0 : pas encore su
inline Q Orientation(const shvi_entity_ref& v) {
    const V a = Lire(Jeu<Quatre>("GET_ENTITY_ROTATION", v.lo, v.hi, 2));
    float& u = Unite();
    if (u <= 0) {
        const V devant = Lire(Jeu<Quatre>("GET_ENTITY_FORWARD_VECTOR", v.lo, v.hi));
        const auto va = [&](float k) { return Long(Moins(Devant(DesAngles(Plus({}, a, 1 / k))), devant)) < 0.05f; };
        const bool r = va(1), d = va(kDeg);
        if (r != d) u = r ? 1.0f : kDeg;
    }
    return DesAngles(u > 0 ? Plus({}, a, 1 / u) : V{0, 0, Jeu<float>("GET_ENTITY_HEADING", v.lo, v.hi)});
}
// Le dernier reglage, « elle a saute », reste faux partout : il ferait oublier leur elan aux tissus et aux ressorts a chaque image, et il previent chaque occupant
// par un morceau que le jeu a pu lui retirer.
inline void Tourner(const shvi_entity_ref& v, const Q& q) {
    const V a = EnAngles(q), b = Plus({}, a, Unite());
    if (Unite() > 0) Jeu("SET_ENTITY_ROTATION", v.lo, v.hi, XY(b), b.z, 2, false);
    else Jeu("SET_ENTITY_HEADING", v.lo, v.hi, a.z);
}
}  // namespace detail

// ================================================================== le contrat
struct Cible {                             // la vraie, maintenant
    float pos[3] = {}, quat[4] = {0, 0, 0, 1}, vitesse[3] = {};
    bool vole = false;                     // en l'air, ou sur l'eau : rien d'ici ne porte sa hauteur
    bool serre = false;                    // jamais poussee vers sa place : posee, au moindre ecart (a peine nee, sans conducteur, ou elle me foncerait dessus)
};
struct Fait {
    float ecart = 0;                       // en metres, hauteur comprise, avant cet appel
    bool posee = false, bloquee = false;   // posee : mise a sa place d'un coup ; bloquee : sa vitesse ne suffisait pas, elle est portee
    float reste = 0, hauteur = 0;          // ce qui manque encore une fois l'ordre donne, et sa part en hauteur : ce que voit le joueur
    bool refusee = false;                  // il fallait la poser, et le jeu s'arreterait : quelqu'un a bord n'a plus sa « place d'avant »
};
struct Tenue {                             // une par copie ; remise a zero quand elle nait
    std::uint32_t quand = 0;               // la derniere fois qu'on s'en est occupe
    std::uint32_t malDepuis = 0;           // un ecart dure depuis
    std::uint32_t porteeA = 0, arretA = 0; // portee depuis ; a l'arret, et presque a sa place, depuis
    bool loin = false, tourne = false, garee = false, portee = false;
    std::uint32_t vueA = 0;                // depuis quand le jeu la montre la
    detail::V but, laissee, vue;           // ou etait la vraie, ou on a laisse la copie, et ou le jeu la montre
    Fait dernier;
};

inline constexpr float kLoinM = 25, kRetourM = 22;         // plus loin de moi que cela : posee a chaque image
inline constexpr float kEntiersM = 45;                     // plus pres, le jeu ne simplifie personne
inline constexpr float kPasM = 4.5f;                       // au plus, par ordre ; plusieurs dans la meme image quand il le faut
inline constexpr int kPasMax = 48;                         // 216 m par image
inline constexpr float kRappelS = 0.10f, kRappelMax = 12;  // de pres, un petit ecart se referme en moins de 0,3 s
inline constexpr float kArret = 0.15f, kVitesseMax = 80;   // metres par seconde

// HNH_COPIE_POSEE=0 : occupee, la vitesse seule ; vide, elle se pose encore. Comme avant la 1.17. Le launcher le met tout seul si une pose a arrete le jeu.
inline bool Permise() { static const bool oui = Niveau("HNH_COPIE_POSEE", 1, 1) > 0; return oui; }

// Pour qui ne connait que des degres (la foule) : lacet z, tangage x, roulis y.
inline void DesDegres(float quat[4], float cap, float tangage, float roulis) {
    const detail::Q q = detail::DesAngles({tangage / detail::kDeg, roulis / detail::kDeg, cap / detail::kDeg});
    quat[0] = q.x, quat[1] = q.y, quat[2] = q.z, quat[3] = q.w;
}

// Le jeu ecrit une « place d'avant » chez elle et chez chacun de ses occupants, sans regarder s'ils l'ont : une seule absente, et il s'arrete. On le lui demande
// donc d'abord, a chaque appel (tables::SePose). Refusee : elle ne bouge pas. `pres` : a moins de 45 m de moi, si la lecture ne repond pas.
// Chaque pas est relu : si le jeu ne l'a pas suivie, le pas suivant serait trop long, et la suite attend l'image d'apres. Rend la ou elle est.
inline detail::V Poser(const shvi_entity_ref& v, detail::V ici, const detail::V& but, std::uint32_t ms, bool pres = false, bool voiture = true, bool* refusee = nullptr) {
    using namespace detail;
    const bool permis = tables::SePose(v, voiture, pres, voiture && !Permise());
    if (refusee) *refusee = !permis;
    if (!permis) return ici;
    static std::uint32_t dit = 0;
    if (!dit || ms - dit >= 1000u) Jalon(Morceau::kVehicules, "poser une copie", ms), dit = ms ? ms : 1;
    for (int pas = 0; pas < kPasMax; ++pas) {
        const V d = Moins(but, ici);
        const float n = Long(d);
        const V la = n > kPasM ? Plus(ici, d, kPasM / n) : but;
        Jeu("SET_ENTITY_COORDS_NO_OFFSET", v.lo, v.hi, XY(la), la.z, false, false, false, -1.0f);
        ici = Place(v);
        if (n <= kPasM || !Fini(ici) || Long(Moins(ici, la)) > 0.5f) break;
    }
    return ici;
}
// La vraie est a l'endroit ou je suis. Posee sur moi, sa copie me blesserait : elle vient au contact par sa vitesse, et c'est moi qui la bloque.
inline bool SurMoi(const detail::V& but, const detail::Q& q, const detail::V& moi, float large) {
    using namespace detail;
    const V d = Moins(moi, but), avant = Devant(q);
    const float devant = Point(d, avant);
    const V cote = Plus(d, avant, -devant);
    return std::fabs(d.z) < 2.5f && std::fabs(devant) < 2.5f + large && std::hypot(cote.x, cote.y) < 1.0f + large;
}

// `moi` : ou je suis. `dedans` : je suis assis dans cette copie, elle n'est donc jamais posee. `large` : ma place au sol, 0,6 m a pied, 2 m en voiture.
inline Fait Tenir(const shvi_entity_ref& v, Tenue& t, const Cible& c, const float moi[3], std::uint32_t ms, bool dedans, float large = 0.6f) {
    using namespace detail;
    const V but{c.pos[0], c.pos[1], c.pos[2]}, va{c.vitesse[0], c.vitesse[1], c.vitesse[2]}, je{moi[0], moi[1], moi[2]};
    const float allure = Long(va);
    const auto rien = [&t] { Fait f = t.dernier; f.posee = f.refusee = false; return f; };
    if (!Fini(but) || !Fini(va)) return rien();
    // Le jeu appelle le menu une a dix fois par image. Une copie garee et bien posee n'est regardee que quatre fois par seconde.
    const std::uint32_t depuis = t.quand ? ms - t.quand : 16u;
    if (t.quand && (depuis < 4u || (t.garee && depuis < 250u && allure < kArret && Long(Moins(but, t.but)) < 0.02f))) return rien();
    const V ici = Place(v), reelle = Lire(Jeu<Quatre>("GET_ENTITY_SPEED_VECTOR", v.lo, v.hi, false));
    if (!Fini(ici) || !Fini(reelle)) return rien();
    const Q q = Orientation(v), veut = Norme({c.quat[0], c.quat[1], c.quat[2], c.quat[3]});
    const float dt = 0.001f * static_cast<float>(std::clamp(depuis, 4u, 80u));
    // Le jeu ne la deplace qu'une fois par image, et il appelle le menu une a dix fois : l'ecart se mesure a l'instant ou cette image a commence.
    if (!t.vueA || Long(Moins(ici, t.vue)) > 0.002f) t.vueA = ms ? ms : 1;
    t.vue = ici;
    const V d = Plus(Moins(but, ici), va, -0.001f * static_cast<float>(std::min(ms - t.vueA, 50u)));
    const float n = Long(d), loin = Long(Moins(but, je)), tourne = EcartDeg(q, veut);
    Fait f{n, false, false, n, std::fabs(d.z)};
    t.quand = ms ? ms : 1;
    t.but = but;
    t.loin = loin > (t.loin ? kRetourM : kLoinM);

    // Garee, et bien garee : la physique dort. Il faut la bouger pour la reprendre. De pres, ses amortisseurs peuvent la porter un peu plus haut.
    // Un trottoir d'ici peut l'empecher d'y etre tout a fait : a moins de 25 cm, elle n'est pas poussee plus de sept dixiemes de seconde.
    const bool arret = allure < kArret && !c.vole && !dedans, presque = arret && std::hypot(d.x, d.y) < 0.25f && f.hauteur < 0.30f && tourne < 3;
    if (!presque) t.arretA = 0;
    else if (!t.arretA) t.arretA = t.quand;
    if (presque && (t.garee || ms - t.arretA > 700u || (std::hypot(d.x, d.y) < 0.06f && f.hauteur < (t.loin ? 0.06f : 0.15f) && tourne < 1.5f))) {
        if (!t.garee || Long(reelle) > 0.3f) Jeu("SET_ENTITY_VELOCITY", v.lo, v.hi, XY({}), 0.0f);
        t.garee = true, t.portee = t.tourne = false, t.malDepuis = 0, t.laissee = ici;
        return t.dernier = f;
    }
    t.garee = false;
    const bool surMoi = !dedans && !t.loin && SurMoi(but, veut, je, large);
    // Arretee la ou est ma voiture : elle attend a cote, sans la pousser. Des que je m'en vais, elle y est posee. A pied, elle vient au pas, et c'est moi qui m'ecarte.
    if (surMoi && arret && large > 1 && n < 25) {
        if (Long(reelle) > 0.3f) Jeu("SET_ENTITY_VELOCITY", v.lo, v.hi, XY({}), reelle.z);
        t.portee = t.tourne = false, t.malDepuis = 0, t.laissee = ici;
        return t.dernier = f;
    }

    // Sa vitesse ne l'amene pas ou il faut depuis 0,2 s : un mur, une voiture qui n'existe qu'ici, ou un jeu qui ne la fait plus avancer. Elle est
    // portee, image apres image, 0,6 s au moins et jusqu'a ce qu'elle avance de nouveau d'elle-meme.
    if (n < 0.30f + 0.02f * allure) t.malDepuis = 0;
    else if (!t.malDepuis) t.malDepuis = t.quand;
    const bool avance = arret || Point(Moins(ici, t.laissee), va) > 0.3f * allure * allure * dt;
    if (!t.portee && t.malDepuis && ms - t.malDepuis > 200u) t.portee = true, t.porteeA = t.quand;
    else if (t.portee && avance && ms - t.porteeA > 600u) t.portee = false, t.malDepuis = 0;
    f.bloquee = t.portee && !t.loin;

    // La place. De pres, une vraie voiture que l'on voit rouler ; de loin, ou des que l'ecart se voit, une pose a chaque image.
    f.posee = !dedans && (surMoi ? n > 9 : t.loin || t.portee || n > (c.serre ? 0.05f : 1.5f + 0.03f * allure));
    V la = ici;
    if (f.posee) {  // sur moi : derriere, la d'ou elle vient
        la = Poser(v, ici, surMoi ? Plus(but, allure > 1 ? va : Devant(veut), -(4.5f + large) / (allure > 1 ? allure : 1.0f)) : but, ms, loin < kEntiersM, true, &f.refusee);
        f.posee = !f.refusee;
    }
    const V reste = f.posee ? Moins(but, la) : d;
    t.vue = la;

    // L'orientation. De pres, la suspension garde la main jusqu'a deux degres d'ecart : chaque ordre secoue les roues.
    if (dedans && !c.vole) {  // moi dedans, sur ses roues : le cap seul, et doucement
        const V a = EnAngles(q);
        const float cap = std::remainder(EnAngles(veut).z - a.z, 6.2831853f);
        t.tourne = std::fabs(cap) * kDeg > (t.tourne ? 0.4f : 2.0f);
        if (t.tourne) Tourner(v, DesAngles({a.x, a.y, a.z + cap * (1 - std::exp(-dt / 0.15f))}));
    } else {
        t.tourne = tourne > (f.posee || c.vole ? 0.2f : t.tourne ? 0.8f : 2.0f);
        if (t.tourne) Tourner(v, f.posee || tourne > 12 ? veut : Entre(q, veut, 1 - std::exp(-dt / 0.03f)));
    }

    // La vitesse, toujours en dernier : la sienne, et de quoi revenir si elle n'est pas a sa place.
    V rappel = c.serre ? V{} : Borner(Plus({}, reste, -std::expm1(-dt / kRappelS) / dt), dedans && n < 8 ? 8.0f : kRappelMax);
    const V versMoi = Moins(je, la);
    const float m = Long(versMoi), fonce = m > 0.1f ? Point(rappel, versMoi) / m : 0;
    if (!dedans && m < 7 && fonce > 2) rappel = Plus(rappel, versMoi, (2 - fonce) / m);  // un rattrapage ne me renverse pas
    V vers = Plus(va, rappel);
    // La route est la meme ici : a moins de 12 cm, et sans pente ni saut, la suspension suffit.
    if (!c.vole && !f.posee && (dedans || (f.hauteur < 0.12f && std::fabs(va.z) < 0.6f))) vers.z = reelle.z;
    vers = Borner(vers, kVitesseMax);
    Jeu("SET_ENTITY_VELOCITY", v.lo, v.hi, XY(vers), vers.z);
    t.laissee = la;
    if (f.posee) f.reste = Long(reste), f.hauteur = std::fabs(reste.z);
    return t.dernier = f;
}

}  // namespace hnh_online::fidele
