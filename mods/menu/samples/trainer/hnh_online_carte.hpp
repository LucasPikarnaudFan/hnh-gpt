// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : les autres joueurs sur la carte du jeu, la grande et la petite. Un point par joueur, jamais deux, de la couleur de sa place, avec une
// petite fleche qui tourne avec lui et son pseudo.
//   le chemin ordinaire (1.16.1) : UN SEUL point pour toute la partie, pose a sa position, deplace a chaque passage et tourne par la fonction du jeu que
//               le noyau appelle (HNH_BLIP_CAP). Pres ou loin, a pied ou en voiture, avec ou sans personnage ici : c'est le meme, rien ne clignote ;
//   le secours (le chemin de la 1.16.0) : porte par son personnage d'ici, que le jeu suit et tourne lui-meme ; loin, un point sans cap, deplace dix fois par
//               seconde. Il sert si le noyau ne sait pas tourner un point, ou si le jeu refuse de poser celui-la ;
//   a terre : gris, la ou il est tombe, jusqu'a ce qu'il se releve.
// Un point appartient au script du jeu qui l'a pose (hnh_online_reperes.hpp, « Droit ») : rien ne nait ni ne part pendant qu'un autre passe, et si le script
// de l'histoire change, le jeu les a retires avec l'ancien : ils se reposent une fois. Deplacer et tourner marchent apres n'importe lequel.
// Un point n'est qu'un dessin de la carte : il ne change rien au monde. Le style, la facon de l'attacher et les couleurs sont ceux des scripts du jeu, et un
// autre projet les a vus en jeu (doc/ETUDE-VIMP.md, § 3). ICI, JAMAIS VU EN JEU. HNH_JOUEURS_CARTE : 0, rien n'est demande au jeu ; 1, les points, nommes
// « Ami », par le chemin de secours ; 2, tout. La couleur dit aussi qui c'est, la meme qu'au-dessus de sa tete (hnh_online_noms.hpp).
// Si le jeu refuse : pas de point pose, celui que son personnage porte ; pas de ce style, celui des objectifs ; pas de couleur, un point sans couleur ; pas
// de fleche, un point ; pas de pseudo, « Ami ». Rien de cela n'est dit a l'ecran : c'est au journal (hnh_carte1161).
#pragma once
#include <utility>
#include <vector>
#include "hnh_online_image.hpp"
#include "hnh_online_reperes.hpp"

namespace hnh_online::carte {

inline constexpr std::uint32_t kAmi = 0x811F9939u;      // le style que le jeu donne a l'autre heros (« buddy »)
inline constexpr std::uint32_t kLien = 0xEA2BE367u;     // la place du point sur un personnage, la meme dans tous les scripts du jeu
inline constexpr std::uint32_t kLegende = 0x4DF0626Bu;  // un texte du jeu : « Ami »
inline constexpr std::uint32_t kGris = 0x4BDC0561u;
inline constexpr std::uint32_t kPas = 100, kTaire = 5000, kJournal = 30000, kVerifieMuet = 1000, kRebaptise = 200;
inline constexpr float kFin = 0.05f;  // en metres : en dessous, il ne bouge pas sur la carte

// La couleur de chaque place : celle du jeu pour le point, et la meme en rouge-vert-bleu pour qui dessine un joueur (page F4, launcher).
struct Couleur { std::uint32_t jeu, rvb; };
inline constexpr Couleur kCouleurs[] = {{0x550E9B04u, 0xFF729Eu} /* rose */, {0xBAA4FFB4u, 0x54F4E3u} /* bleu clair */, {0x5496DDC0u, 0xFFC663u} /* orange */, {0x3B249995u, 0xC7A6FFu} /* violet */};
static_assert(sizeof(kCouleurs) / sizeof(kCouleurs[0]) == HNH_JOUEURS, "une couleur par place");

// Le pseudo sur le point. Le jeu sait donner a un point un texte libre : il le fait pour son propre joueur (SET_BLIP_NAME_TO_PLAYER_NAME). Le meme chemin
// s'ouvre par une fonction sans nom, 0x6D506409F43F5177(point, texte). Lu dans le programme 1.0.2.1 (0x44bc6e0) : elle demande ses lettres a l'objet
// « texte », les RECOPIE dans la memoire du jeu, et oublie l'objet. Elle n'y lit que trois adresses : texte + 0x18, ou sont les « mots » ; le debut des
// mots, leur table ; la quatrieme fonction de la table, qu'elle appelle et qui rend les lettres, finies par un zero. On lui montre donc un petit objet a
// nous, le temps de l'appel. Rien n'est ecrit dans le jeu, aucun code n'est detourne, et c'est lui qui range la copie et la rend avec le point.
// JAMAIS ESSAYE EN JEU : un seul octet different dans les fonctions relues, et elle n'est pas appelee.
namespace nom {

struct Mots;
using Rend = const char* (*)(const Mots*, bool);
struct Mots { const Rend* table; const char* lettres; };
struct Texte { std::uint64_t entete[3]; const Mots* mots; };
static_assert(offsetof(Texte, mots) == 0x18 && offsetof(Mots, table) == 0 && sizeof(Rend) == 8, "la forme que le jeu lit");
inline const char* Lettres(const Mots* m, bool) { return m->lettres; }
inline constexpr Rend kTable[8] = {&Lettres, &Lettres, &Lettres, &Lettres, &Lettres, &Lettres, &Lettres, &Lettres};  // le jeu n'appelle que la quatrieme

// Ce que cet appel traverse : debut, longueur, et empreinte (FNV-1a) des octets. Aucune adresse n'y est corrigee au chargement, et le moteur n'y change rien.
struct Lue { std::uint32_t debut, octets; std::uint64_t empreinte; };
inline constexpr Lue kLues[] = {
    {0x44bc6e0u, 0xb4u, 0x8a7de775ecef0405ull},  // la fonction des scripts : elle porte son propre numero
    {0x44f85e0u, 0x50u, 0xfd33679c7dcbb320ull},  // trouve le point, demande les lettres, nomme le point, rend sa copie de passage
    {0x2055010u, 0x7bu, 0x9302718aa15fd060ull},  // texte + 0x18
    {0x100b8b0u, 0x14u, 0x801823b05810f120ull},  // la quatrieme fonction de la table
    {0x375e010u, 0x56u, 0x47063aba1ba056baull},  // un nom, d'apres des lettres recopiees
    {0x4fb5bf0u, 0x4cu, 0x8273301aa59a0897ull},  // la copie, dans la memoire du jeu
    {0x0c1b770u, 0xdcu, 0x1e4a64a717557285ull},  // le nom passe au point, tout de suite ou a la prochaine mise a jour de la carte
    {0x0c1b890u, 0x2cu, 0x9624d1a5288c31e3ull},  // recopie un nom
    {0x0c1b910u, 0x40u, 0x0588c9bb334c9c3dull},  // le nom que la carte affiche
    {0x0c1b970u, 0x35u, 0xf3fcae7065a40b99ull},  // rend les anciennes lettres, garde les nouvelles
    {0x0c1b950u, 0x1cu, 0x99f6324315a2387eull},  // oublie un nom
    {0x232b930u, 0x1au, 0x7c39b3786f12d058ull},  // des lettres libres passent avant une etiquette
};
// Le programme a verifier. Les essais y mettent le leur.
struct Programme { std::uint64_t base; const Lue* lues; std::size_t combien; };
inline Programme& Jeu() { static Programme p{image::Base(), kLues, sizeof(kLues) / sizeof(kLues[0])}; return p; }
inline bool Conforme(std::uint64_t base, const Lue* lues, std::size_t combien) {
    if (!base || !combien) return false;
    for (std::size_t k = 0; k < combien; ++k) {
        std::uint8_t octets[1024];
        const Lue& f = lues[k];
        if (!f.octets || f.octets > sizeof(octets) || !image::Lire(base + f.debut, octets, f.octets)) return false;
        std::uint64_t e = 0xcbf29ce484222325ull;
        for (std::uint32_t o = 0; o < f.octets; ++o) e = (e ^ octets[o]) * 0x100000001b3ull;
        if (e != f.empreinte) return false;
    }
    return true;
}
inline bool Relu() { return Conforme(Jeu().base, Jeu().lues, Jeu().combien); }
inline void Donner(std::int32_t blip, const char* lettres) {
    const Mots mots{kTable, lettres};
    const Texte texte{{}, &mots};
    shvi::nativedb::_UNNAMED::_0x6D506409F43F5177(blip, static_cast<std::uint64_t>(reinterpret_cast<std::uintptr_t>(&texte)));
}

}  // namespace nom

// La fleche. A chaque image, le jeu ecrit dans un point le cap de celui qui le porte (0x534b2e0) ; un point que personne ne porte garde celui qu'on lui a
// donne (HNH_BLIP_CAP : hnh_reperes.h, dans le noyau). L'image n'en fait rien, sauf si un « effet » s'en sert
// (0x6237a0) : il pose a cote d'elle une petite fleche qui tourne (options 1 et 4), ou la tourne elle-meme (option 2). Un style, une couleur : pour le jeu
// c'est la meme chose, une liste d'effets, dans une table gardee en memoire et rangee par numero (0x13cac80). On la LIT une fois par partie, rien n'y est
// ecrit : si une entree ne fait QUE tourner, elle s'ajoute au point par la meme fonction que sa couleur. Rien de tel, ou le moindre doute : rien.
// LU EN JEU le 31 decembre : 1101 styles, 27 tournent, et le notre est 2df48390, options 4 : la petite fleche, sur la grande carte comme sur la petite.
// JAMAIS VU DESSINE. Les autres sont dits au journal, pour en choisir un meilleur si celui-la ne plait pas.
namespace fleche {

inline constexpr bool kPoser = true;  // faux : la table est lue et dite au journal, et rien ne s'ajoute aux points. Pour couper la fleche seule

inline constexpr nom::Lue kLues[] = {
    {0x44bc2f0u, 0x55u, 0x84eb931de294ee94ull},   // BLIP_ADD_MODIFIER
    {0x44f8ba0u, 0x45u, 0xafd804a1630258bdull},
    {0x0c1bb10u, 0x8au, 0xf9539751fed0e0dbull},   // ou est la table, et combien d'entrees
    {0x13cac80u, 0x57u, 0x9a94ef5a3f48e874ull},   // cherche une entree : 0x28 octets chacune, rangees par numero
    {0x2a56e30u, 0x11du, 0x7e9593a34940be79ull},  // l'ajoute au point ; deux du meme groupe ne vont pas ensemble
    {0x13cab70u, 0xf5u, 0xf661ffe816e5f4c0ull},   // ses effets, apres ceux de son parent
    {0x58cb850u, 0x16u, 0x9d676aba027f7163ull},   // l'effet s'attache : il ne touche qu'au lieu du point, qui existe toujours
    {0x58cb870u, 0x48u, 0xf1cd53c2bddd01e8ull},
    {0x534b2e0u, 0xf8u, 0xdd286281306f2e3bull},   // le cap, a chaque image
    {0x06237a0u, 0x2f6u, 0x262f664e583d60e8ull},  // l'effet se dessine
};
// Ou est la table (son adresse, puis le nombre d'entrees), la liste des fonctions de l'effet, et deux d'entre elles. Les essais y mettent la leur.
struct Programme { const nom::Lue* lues; std::size_t combien; std::uint32_t table, effet, dessin, attache; };
inline Programme& Jeu() { static Programme p{kLues, sizeof(kLues) / sizeof(kLues[0]), 0x999aa00u, 0x630e940u, 0x6237a0u, 0x58cb850u}; return p; }

struct Entree { std::uint32_t numero, vide, parent, groupe, autre, combien; std::uint64_t effets, reste; };
struct Effet { std::uint64_t fonctions; std::uint32_t options, quoi; };
static_assert(sizeof(Entree) == 0x28 && offsetof(Entree, combien) == 0x14 && offsetof(Entree, effets) == 0x18 && sizeof(Effet) == 0x10, "la forme que le jeu lit");
struct Lu {
    std::uint32_t numero = 0, options = 0, entrees = 0, tournent = 0;
    bool deja = false;  // le style de nos points tourne sans qu'on ajoute rien
    std::vector<std::pair<std::uint32_t, std::uint32_t>> tous;  // tous ceux qui tournent, et comment
};

inline Lu Chercher() {
    const Programme& p = Jeu();
    const std::uint64_t base = nom::Jeu().base;
    std::uint64_t ou = 0, dessin = 0, attache = 0;
    std::uint16_t combien = 0;
    if (!nom::Conforme(base, p.lues, p.combien) || !image::Lire(base + p.effet + 0x38, &attache, 8) || !image::Lire(base + p.effet + 0x70, &dessin, 8)
        || attache != base + p.attache || dessin != base + p.dessin || !image::Lire(base + p.table, &ou, 8) || !image::Lire(base + p.table + 8, &combien, 2) || !combien) return {};
    std::vector<Entree> t(combien);
    if (!image::Lire(ou, t.data(), t.size() * sizeof(Entree))) return {};
    for (std::size_t k = 1; k < t.size(); ++k) if (t[k - 1].numero >= t[k].numero) return {};  // pas rangee : ce n'est pas elle
    const auto la = [&](std::uint32_t numero) -> const Entree* {
        for (const Entree& e : t) if (e.numero == numero) return &e;
        return nullptr;
    };
    const auto tourne = [&](const Entree* e) {  // avec quelles options, chez elle ou chez ses parents ; zero : elle ne tourne pas
        std::uint32_t o = 0;
        for (int k = 0; e && k < 8; ++k, e = e->parent ? la(e->parent) : nullptr)
            for (std::uint32_t i = 0; i < e->combien && i < 64; ++i) {
                std::uint64_t a = 0;
                Effet x{};
                if (image::Lire(e->effets + 8 * i, &a, 8) && image::Lire(a, &x, sizeof(x)) && x.fonctions == base + p.effet) o |= x.options & 7;
            }
        return o;
    };
    // Ce que nos points portent deja doit s'y trouver, et y rester : une entree du meme groupe l'enleverait.
    std::vector<std::uint32_t> pris;
    for (const std::uint32_t numero : {kAmi, kGris, kCouleurs[0].jeu, kCouleurs[1].jeu, kCouleurs[2].jeu, kCouleurs[3].jeu}) {
        const Entree* const e = la(numero);
        if (!e) return {};
        if (e->groupe) pris.push_back(e->groupe);
    }
    Lu r;
    r.entrees = combien;
    r.deja = tourne(la(kAmi)) != 0;
    for (const Entree& e : t) {
        const std::uint32_t o = tourne(&e);
        if (!o) continue;
        ++r.tournent;
        r.tous.emplace_back(e.numero, o);
        bool libre = !r.deja && !e.parent && e.combien == 1;
        for (const std::uint32_t g : pris) libre = libre && g != e.groupe;
        if (libre && (!r.numero || ((o & 5) && !(r.options & 5)))) r.numero = e.numero, r.options = o;  // une petite fleche, avant une image qui tourne
    }
    return r;
}

}  // namespace fleche

// kLoin : pose a sa position ; sur le chemin ordinaire, c'est aussi celui d'un ami proche. kPres : porte par son personnage d'ici, le secours.
enum class Etat : std::uint8_t { kRien, kPres, kLoin, kATerre };
struct Point {
    reperes::Tenu tenu;
    Etat etat = Etat::kRien;
    bool debout = false, tombe = false;   // vu vivant ; puis tombe
    bool rechange = false;                // le jeu n'a pas voulu d'un point pose pour lui : son personnage le porte, tant qu'il est la
    bool fleche = false;                  // ce point a la sienne
    bool absent = false;                  // le jeu ne l'a plus, et le script du moment ne peut pas le reposer
    std::int16_t cap = -1;                // le dernier donne au jeu, en degres entiers ; -1 : aucun
    shvi_entity_ref porteur{}, refuse{};  // le personnage qui le porte ; celui sur lequel le jeu n'en a pas voulu
    shvi_entity_ref perdu{};              // celui qui en a deja perdu un
    reperes::Lieu chute;
    std::uint32_t vuA = 0, essaiA = 0;    // sa derniere position ; le dernier point demande, zero si c'est nous qui l'avons retire
    std::uint32_t nomme = 0;              // le point qui porte deja son pseudo,
    char nom[sizeof(Contexte::nom[0])] = {};  // et lequel
};
struct Memoire {
    std::array<Point, HNH_JOUEURS> points{};
    signed char sait = 0;                 // 1 : oui ; -1 : eteint, ou une fonction manque a ce jeu
    bool pose = false, porte = false, retrouve = false, teinte = false, legende = false, nomme = false;  // les fonctions facultatives
    bool cap = false;                     // le noyau sait tourner un point pose : le chemin ordinaire
    bool repond = false;                  // le jeu a deja retrouve un point pose ;
    std::uint32_t muets = 0, muetA = 0;   // sinon, combien de fois il n'en a retrouve aucun
    std::uint32_t style = kAmi;           // celui des points poses a un endroit
    std::uint32_t tourne = 0;             // ce qui met une fleche sur un point ; zero : le jeu n'en a pas
    std::uint32_t script = 0;             // le script de l'histoire du dernier passage permis ; 0 : pas dit
    std::uint32_t pasA = 0, verifieA = 0, ditA = 0;
    std::uint32_t crees = 0, retires = 0, refuses = 0, perdus = 0, noms = 0, secours = 0, scripts = 0;
};
inline Memoire& M() { static Memoire m; return m; }

inline bool Meme(const shvi_entity_ref& a, const shvi_entity_ref& b) { return a.lo == b.lo && a.hi == b.hi; }
// Le point n'est plus la : on l'oublie, sans rien demander au jeu.
inline void Oublier(Point& x) {
    x.tenu = {};
    x.etat = Etat::kRien;
    x.fleche = x.absent = false;
    x.cap = -1;
}
inline void Oter(Point& x, const reperes::Droit& d) {
    if (x.tenu.blip) ++M().retires, reperes::Oter(x.tenu, d);
    Oublier(x);
    x.porteur = {};
    x.essaiA = x.nomme = 0;
}
// Juste avant qu'un personnage ne soit efface (hnh_online_pantins.hpp) : son point part avant lui.
inline void Lacher(const shvi_entity_ref& corps) {
    if (reperes::LAttente().n) reperes::Purger(reperes::LeDroit());  // il attendait peut-etre le script de l'histoire : c'est maintenant
    if (M().sait <= 0) return;
    for (Point& x : M().points)
        if (x.tenu.blip && x.etat == Etat::kPres && Meme(x.porteur, corps)) Oter(x, reperes::LeDroit());
}

inline bool Sait() {
    Memoire& m = M();
    if (m.sait) return m.sait > 0;
    m.sait = ReperesPermis() ? 1 : -1;
    m.pose = reperes::La("BLIP_ADD_FOR_COORDS") && reperes::La("SET_BLIP_COORDS");
    m.porte = reperes::La("BLIP_ADD_FOR_ENTITY");
    const char* manque = nullptr;
    if (!m.porte)  // sinon, sans point pose, il reste celui que son personnage porte
        for (const char* n : {"BLIP_ADD_FOR_COORDS", "SET_BLIP_COORDS"}) if (!manque && !reperes::La(n)) manque = n;
    for (const char* n : {"REMOVE_BLIP", "DOES_BLIP_EXIST"}) if (!manque && !reperes::La(n)) manque = n;
    if (m.sait > 0 && manque) {
        m.sait = -1;
        Noter("carte : la fonction %s manque a ce jeu, les joueurs ne se montrent pas sur sa carte", manque);
    }
    if (m.sait < 0) return false;
    m.retrouve = reperes::La("GET_BLIP_FROM_ENTITY");
    m.teinte = reperes::La("BLIP_ADD_MODIFIER");
    m.legende = reperes::La("_0xDDBB343E2839E45E");
    m.nomme = NiveauCarte() > 1 && reperes::La("_0x6D506409F43F5177") && nom::Relu();
    m.cap = NiveauCarte() > 1 && m.pose && reperes::La("HNH_BLIP_CAP");
    if (NiveauCarte() > 1 && !m.nomme) Noter("carte : ce n'est pas le programme du jeu qui a ete relu, les points ne portent pas de pseudo");
    if (NiveauCarte() > 1 && (m.porte || m.cap) && m.teinte && nom::Jeu().base) {
        const fleche::Lu f = fleche::Chercher();
        m.tourne = fleche::kPoser ? f.numero : 0;
        Noter("carte : fleche=%08x options=%u deja=%u ; %u styles lus, %u tournent", f.numero, f.options, f.deja ? 1u : 0u, f.entrees, f.tournent);
        for (std::size_t k = 0; k < f.tous.size() && k < 48;) {  // douze par ligne
            char l[180];
            int n = 0;
            for (const std::size_t fin = k + 12; k < fin && k < f.tous.size(); ++k) n += std::snprintf(l + n, sizeof(l) - static_cast<std::size_t>(n), " %08x:%u", f.tous[k].first, f.tous[k].second);
            Noter("carte : tournent%s", l);
        }
    }
    AvantEffacer() = &Lacher;
    return true;
}

// Une seule fois par point : en changer rendrait les anciennes lettres pendant que la carte les lit peut-etre. Un autre pseudo : un autre point.
inline void Nommer(Point& x, const char* pseudo, std::uint32_t t) {
    Memoire& m = M();
    const auto blip = static_cast<std::int32_t>(x.tenu.blip);
    if (x.nomme && x.nomme == x.tenu.blip) return;
    if (!m.nomme || !pseudo[0]) {
        if (m.legende) shvi::nativedb::_UNNAMED::_0xDDBB343E2839E45E(blip, static_cast<std::int32_t>(kLegende));
        return;
    }
    const Pendant ici(Morceau::kCarte, t);
    Jalon(Morceau::kCarte, "nom", t);
    x.nomme = static_cast<std::uint32_t>(x.tenu.blip);
    std::snprintf(x.nom, sizeof(x.nom), "%s", pseudo);
    nom::Donner(blip, x.nom);
    ++m.noms;
}

// Le cap d'un ami, donne a son point quand il change d'un degre. Un point porte n'en a pas besoin : le jeu lui donne celui de son personnage.
inline void Tourner(Point& x, float degres) {
    Memoire& m = M();
    if (!m.cap || !m.tourne || x.etat != Etat::kLoin || !std::isfinite(degres) || std::fabs(degres) > 100000.0f) return;
    const auto cap = static_cast<std::int16_t>(((static_cast<int>(std::floor(degres + 0.5f)) % 360) + 360) % 360);
    if (cap == x.cap) return;
    x.cap = cap;
    if (shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_BLIP_CAP"), static_cast<std::int32_t>(x.tenu.blip), static_cast<float>(cap)) >= 0) return;
    m.cap = false;  // le jeu ne le veut plus : des l'image suivante, chacun passe au chemin de secours
    Noter("carte : le jeu ne tourne plus un point pose, les joueurs proches sont portes par leur personnage");
}

// Un seul essai. Faux : le jeu n'en a pas voulu. Seulement quand le script du moment peut posseder (« Droit »).
inline bool Poser(Point& x, std::uint32_t place, Etat etat, const shvi_entity_ref& corps, const reperes::Lieu& ou, float cap, const char* pseudo, const reperes::Droit& d, std::uint32_t t) {
    namespace A = shvi::nativedb::all;
    Memoire& m = M();
    const Pendant ici(Morceau::kCarte, t);
    Jalon(Morceau::kCarte, etat == Etat::kPres ? "point sur un ami" : etat == Etat::kLoin ? "point d'un ami" : "point d'un ami a terre", t);
    x.essaiA = t ? t : 1;
    if (etat != Etat::kPres && !m.pose) return false;
    std::int32_t blip = 0;
    if (etat == Etat::kPres && m.retrouve) blip = A::GET_BLIP_FROM_ENTITY(corps, kLien);  // il en porte deja un a cette place : jamais deux
    const bool neuf = !blip;
    if (neuf) blip = etat == Etat::kPres ? A::BLIP_ADD_FOR_ENTITY(kAmi, corps, kLien, 0, {}, true) : A::BLIP_ADD_FOR_COORDS(m.style, {ou.x, ou.y, ou.z});
    if (!blip) {
        ++m.refuses;
        if (etat != Etat::kPres) m.style = m.style == kAmi ? reperes::kStyle : kAmi;  // l'autre, au prochain essai
        m.pose = m.pose && reperes::La("BLIP_ADD_FOR_COORDS");  // une faute du jeu l'a peut-etre arretee : l'autre chemin reste
        m.porte = m.porte && reperes::La("BLIP_ADD_FOR_ENTITY");
        return false;
    }
    ++m.crees;
    x.tenu.blip = static_cast<std::uint32_t>(blip);
    x.tenu.ou = ou;
    x.tenu.script = d.script;
    x.etat = etat;
    x.porteur = etat == Etat::kPres ? corps : shvi_entity_ref{};
    x.fleche = x.absent = false;
    x.cap = -1;
    if (etat == Etat::kPres) ++m.secours;
    if (etat == Etat::kLoin) x.rechange = false;
    if (m.teinte) A::BLIP_ADD_MODIFIER(blip, etat == Etat::kATerre ? kGris : kCouleurs[place].jeu);
    if (m.tourne && (etat == Etat::kPres || (etat == Etat::kLoin && m.cap))) {
        Jalon(Morceau::kCarte, "fleche", t);
        Tourner(x, cap);  // son cap d'abord : la fleche nait dans le bon sens
        if (etat == Etat::kPres || m.cap) x.fleche = A::BLIP_ADD_MODIFIER(blip, m.tourne);
    }
    if (neuf) x.nomme = 0;                // un numero peut resservir
    Nommer(x, neuf ? pseudo : "", t);     // un point deja la : d'abord « Ami », le pseudo a l'image suivante
    return true;
}
// Au journal, toutes les trente secondes tant que quelqu'un est la, puis a la fin. Personne n'y est nomme.
//   reperes, fleches, noms : ce que la carte montre en ce moment ; refuses : les points que le jeu n'a pas voulus ; secours : ceux que porte un personnage.
inline void Dire(std::uint32_t t, bool fin = false) {
    Memoire& m = M();
    if (!fin && m.ditA && t - m.ditA < kJournal) return;
    unsigned poses = 0, fleches = 0, noms = 0, la = 0;
    for (const Point& x : m.points) la += x.vuA != 0, poses += x.tenu.blip != 0, fleches += x.tenu.blip && x.fleche, noms += x.tenu.blip && x.nomme == x.tenu.blip;
    if (!la && !m.crees && !m.refuses) return;  // personne n'est encore venu
    m.ditA = t ? t : 1;
    Noter("hnh_carte1161 reperes=%u fleches=%u noms=%u refuses=%u secours=%u crees=%u retires=%u perdus=%u scripts=%u attente=%u", poses, fleches, noms, m.refuses, m.secours, m.crees, m.retires, m.perdus, m.scripts,
          static_cast<unsigned>(reperes::LAttente().n));
}

// Le jeu l'a-t-il encore ? Le script qui l'a pose le demande ; apres un autre, un point pose le dit quand on le remet a sa place (SET_BLIP_COORDS cherche
// dans tous les points du jeu, et rend faux s'il n'y est plus : lu, 0x44EF2D0).
inline bool Reste(const Point& x, const reperes::Droit& d) {
    if (x.tenu.script == d.script) return reperes::Vivant(x.tenu);
    return x.etat != Etat::kPres && shvi::nativedb::all::SET_BLIP_COORDS(static_cast<std::int32_t>(x.tenu.blip), {x.tenu.ou.x, x.tenu.ou.y, x.tenu.ou.z});
}
// Un point que le jeu ne retrouve pas. Faux : il n'en a jamais retrouve un seul, en poser d'autres les empilerait.
inline bool Perdre(Point& x, std::uint32_t t) {
    Memoire& m = M();
    ++m.perdus;
    if (x.etat == Etat::kPres) {
        if (Meme(x.perdu, x.porteur)) x.refuse = x.porteur;  // la deuxieme fois sur le meme personnage : a sa position
        x.perdu = x.porteur;
    }
    Oublier(x);
    if (m.repond || (m.muetA && t - m.muetA < kVerifieMuet)) return true;
    m.muetA = t ? t : 1;
    if (++m.muets < 3) return true;
    m.sait = -1;
    Noter("carte : ce jeu ne retrouve pas les points qu'il pose, on n'en pose plus");
    return false;
}

// A chaque image, sur le fil du jeu, apres « pantins ». Par ami : le deplacer s'il a bouge, le tourner s'il a tourne ; le reste du temps, des comparaisons.
inline void Tenir(const Contexte& c, std::uint32_t t) {
    if (!Sait()) return;
    Memoire& m = M();
    const reperes::Couvert couvert;
    const reperes::Droit d = reperes::LeDroit();
    const std::uint32_t la = t ? t : 1;
    // Un autre script de l'histoire : le jeu a retire nos points avec l'ancien. Chacun est verifie tout de suite, et repose dans la meme image.
    const bool autre = d.peut && d.script && m.script && d.script != m.script;
    if (d.peut && d.script) m.script = d.script;
    if (autre) ++m.scripts;
    reperes::Purger(d);
    const bool pas = !m.pasA || t - m.pasA >= kPas;
    const bool verifie = d.peut && (autre || !m.verifieA || t - m.verifieA >= reperes::kVerifie);  // la carte s'est peut-etre videe : un chargement
    if (pas) m.pasA = la;
    if (verifie) m.verifieA = la;
    for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) {
        Point& x = m.points[p];
        const HnhEtat& e = c.etat[p];
        const bool present = p != c.ma_place && (c.presents >> p & 1u);
        const bool connu = present && c.frais[p] && reperes::Bonne(e.pos);
        if (connu) x.vuA = la;
        if (!present || !x.vuA || t - x.vuA >= kTaire) {  // parti, ou sans nouvelle
            if (x.vuA) Oter(x, d), x = Point{};
            continue;
        }
        if (connu && (e.drapeaux & HNH_VIVANT)) x.debout = true, x.tombe = false;
        else if (connu && x.debout && !x.tombe) x.tombe = true, x.chute = reperes::De(e.pos);
        const reperes::Lieu ici = reperes::De(e.pos);

        if (x.tenu.blip && autre && !Reste(x, d)) Oublier(x), x.essaiA = x.nomme = 0;  // parti avec son script : ce n'est ni un refus, ni une perte
        const shvi_entity_ref& corps = c.pantin[p];
        const bool proche = !x.tombe && m.porte && (corps.lo || corps.hi) && !(c.separes >> p & 1u) && !Meme(corps, x.refuse);
        const bool pres = proche && (!m.cap || !m.pose || x.rechange);
        const Etat voulu = x.tombe ? Etat::kATerre : pres ? Etat::kPres : Etat::kLoin;
        const char* const pseudo = c.nom[p];
        const bool ecrit = x.nomme && x.nomme == x.tenu.blip;
        if (d.peut && ecrit && connu && pseudo[0] && std::strcmp(x.nom, pseudo) != 0 && t - x.essaiA >= reperes::kVerifie) {
            Oter(x, d);
            x.essaiA = la - reperes::kVerifie + kRebaptise;  // le temps que le jeu ait fini de retirer l'ancien
            continue;
        }
        if (d.peut && x.tenu.blip && (x.etat != voulu || (pres && !Meme(corps, x.porteur)))) Oter(x, d);  // le suivant nait dans la meme image : rien ne clignote
        if (x.tenu.blip) {
            const reperes::Lieu avant = x.tenu.ou;
            const bool suivi = x.etat == Etat::kLoin && connu && !(x.absent && !d.peut);
            const bool bouge = suivi && (m.cap ? std::fabs(ici.x - avant.x) >= kFin || std::fabs(ici.y - avant.y) >= kFin || std::fabs(ici.z - avant.z) >= kFin : pas && !reperes::Meme(avant, ici));
            bool perdu = false;
            if (d.peut && (verifie || x.absent || (bouge && !m.cap))) perdu = !Reste(x, d), x.absent = false;
            if (!perdu && !x.absent && m.nomme && !ecrit && pseudo[0] && (!d.peut || Reste(x, d))) Nommer(x, pseudo, t);  // le salon a dit son nom apres coup
            if (!perdu && bouge) {
                if (shvi::nativedb::all::SET_BLIP_COORDS(static_cast<std::int32_t>(x.tenu.blip), {ici.x, ici.y, ici.z}) || !m.cap) x.tenu.ou = ici;
                else if (!d.peut) x.absent = true;  // un chargement a vide la carte, ou son script est fini : l'autre nait des que c'est permis
                else perdu = !Reste(x, d);
            }
            if (perdu) {
                if (!Perdre(x, t)) return;
                continue;
            }
            m.repond = m.repond || (d.peut && (verifie || bouge));
            if (suivi) Tourner(x, e.cap);
            continue;
        }
        if (!d.peut || (x.essaiA && t - x.essaiA < reperes::kVerifie)) continue;  // refuse ou perdu : au plus un essai toutes les deux secondes
        if (pres) {
            if (Poser(x, p, voulu, corps, {}, e.cap, pseudo, d, t)) continue;
            x.refuse = corps;  // pas sur celui-la : a sa position, tout de suite
        }
        if (!x.tombe && !connu) continue;
        if (Poser(x, p, x.tombe ? Etat::kATerre : Etat::kLoin, {}, x.tombe ? x.chute : ici, e.cap, pseudo, d, t)) continue;
        if (proche && !pres && !x.rechange) x.rechange = true, Poser(x, p, Etat::kPres, corps, {}, e.cap, pseudo, d, t);  // le jeu n'en veut pas : son personnage le porte
    }
    Dire(t);
}
// Fin de partie, liaison coupee, autre partie. A appeler avant que les personnages ne partent. Ce que le script du moment ne peut pas retirer part ensuite
// (« finir »).
inline void Retirer() {
    Memoire& m = M();
    const signed char su = m.sait;
    if (su > 0) {
        const reperes::Couvert couvert;
        const reperes::Droit d = reperes::LeDroit();
        for (Point& x : m.points)
            if (x.tenu.blip) Oter(x, d);
        Dire(0, true);
    }
    m = Memoire{};
    if (su < 0) m.sait = su;  // ce jeu n'a pas change
}
// A chaque image apres la fin : les points et les lieux qui attendaient le bon script. Vrai tant qu'il en reste.
inline bool finir(std::uint32_t) {
    if (!reperes::LAttente().n) return false;
    reperes::Purger(reperes::LeDroit(), true);
    return reperes::LAttente().n != 0;
}

}  // namespace hnh_online::carte
