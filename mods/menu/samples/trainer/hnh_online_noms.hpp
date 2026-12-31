// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : le pseudo des autres joueurs au-dessus de leur tete, la distance, ce qu'ils font (en pause, en voiture), et une barre de vie s'ils sont
// blesses. Ici : ou, et s'il faut le montrer. Quand la grande carte du jeu est ouverte, il va a cote de leur fleche, a toute distance (SurLaCarte).
// Le dessin est au launcher (src/Etiquettes1160.cs) : de petites fenetres a lui, transparentes, que la souris traverse, par-dessus le jeu. Le jeu n'a pas de
// fonction de texte connue, et la fenetre du menu couterait environ 2 ms de carte graphique a chaque image.
// Rien n'est cree dans le jeu : on lui demande ou tombe un point du monde a l'ecran, et si un mur est entre nous. JAMAIS VU EN JEU.
// Eteint, sans un seul appel au jeu : HNH_JOUEURS_CARTE=0, ou pas de canal ouvert par le launcher (HNH_NOMS_HNH).
#pragma once
#include "hnh_online_grande.hpp"
#include "hnh_online_lignes.hpp"
#include "hnh_online_reperes.hpp"

#include <atomic>
#include <cwchar>

#if defined(_WIN32)
extern "C" {  // celles de Windows, sans tout windows.h dans le menu (comme hnh_meteo.hpp)
__declspec(dllimport) void* __stdcall OpenFileMappingW(unsigned long comment, int herite, const wchar_t* nom);
__declspec(dllimport) unsigned long __stdcall GetTickCount();
}
#endif

namespace hnh_online::noms {

inline constexpr float kVoir = 150.0f, kPlein = 90.0f, kTete = 1.0f;       // metres : plus rien, encore entier, au-dessus de son centre
inline constexpr float kMurPied = 1.3f, kMurAssis = 2.2f;                 // metres : le regard passe au-dessus de lui, ou du toit de sa voiture
inline constexpr std::uint32_t kMur = 250, kCamera = 100, kFondu = 200;   // ms
inline constexpr float kAuDessus = 0.016f, kBord = 0.02f, kForme = 0.02f;  // sur la grande carte : au-dessus de la fleche ; rien au bord ; la forme, a 2 % pres

// Un pseudo vient d'un autre PC : 23 octets au plus, jamais une moitie de lettre, ni controle, ni lettre invisible, ni signe que le jeu lit comme une balise.
inline void Ranger(char (&ou)[24], std::string_view pseudo) {
    std::string s;
    for (const char x : lignes::Montrable(pseudo, 23))
        if (x != '~' && x != '<' && x != '>' && (x != ' ' || !s.empty())) s += x;
    std::size_t n = std::min(s.size(), sizeof(ou) - 1);
    while (n && (static_cast<unsigned char>(s[n]) & 0xC0) == 0x80) --n;
    while (n && s[n - 1] == ' ') --n;
    std::memset(ou, 0, sizeof(ou));
    std::memcpy(ou, s.data(), n);
}

// La forme lue par le launcher (petit-boutiste, sans trou). Rien ne va sur le disque ni sur le reseau, et aucune position du monde n'y est.
struct Etiquette {
    float x, y;             // sur l'image du jeu, de 0 a 1 : le bas de l'etiquette
    float force;            // de 0 (cachee) a 1
    float vie;              // de 0 a 1 ; negative : pas blesse, pas de barre
    std::uint32_t metres, etat;  // etat : 0 rien a dire, 1 en pause, 2 en voiture (autre que la mienne) ; et 4 en plus : sur la grande carte
    char nom[24];           // fini par un zero ; vide : pas connu
};
struct Trame {
    std::uint32_t version, top;       // 1160 ; l'horloge de Windows
    std::uint32_t visibles, coups;    // un bit par place ; coup porte (1), coup recu (2)
    Etiquette amis[HNH_JOUEURS];
};
struct Cadre { std::uint32_t sequence, reserve; Trame trame; };  // sequence impaire : l'ecriture est en cours
static_assert(sizeof(Etiquette) == 48 && sizeof(Trame) == 208 && sizeof(Cadre) == 216, "la forme du canal a change : src/Etiquettes1160.cs");

struct Suivi { float force = 0; bool libre = false; std::uint32_t murA = 0; };
inline constexpr std::uint32_t kJournal = 30000;
struct Memoire {
    Cadre* cadre = nullptr;           // les essais y mettent le leur
    signed char pret = 0;             // 1 : oui ; -1 : eteint, pas de canal, ou une fonction manque
    bool mur = false, camera = false, noir = false;  // les fonctions facultatives
    bool vue = true, montrait = false;
    // Une question a laquelle le jeu ne repond jamais oui ne doit pas cacher les pseudos pour toujours : au bout de vingt secondes a cote d'un ami (le
    // mur) ou de trente (la camera), on ne la pose plus.
    bool murRepond = false, vueRepond = false;
    std::uint32_t murMuet = 0, vueMuette = 0;
    std::uint32_t tA = 0, cameraA = 0, ditA = 0;
    std::uint32_t images = 0, montrees = 0, murs = 0, dehors = 0, cartes = 0;  // pour le journal
    bool jeu = false;                 // le jeu est devant et la fenetre du menu fermee, meme si un ecran du jeu est ouvert (Avant)
    bool grande = false, grandeDite = false, formeDite = false;  // la grande carte se lit dans ce jeu ; deja dit au journal
    float (*fenetre)() = &grande::Fenetre;  // les essais y mettent la leur
    std::array<Suivi, HNH_JOUEURS> suivis{};
};
inline Memoire& M() { static Memoire m; return m; }

// Le canal que le launcher a ouvert pour ce lancement, et lui seul : « Local\HNH-Noms- » et 32 chiffres.
inline Cadre* Ouvrir() {
#if defined(_WIN32)
    wchar_t nom[72] = {};
    std::size_t n = 0;
    constexpr wchar_t debut[] = L"Local\\HNH-Noms-";
    constexpr std::size_t k = sizeof(debut) / sizeof(wchar_t) - 1;
    if (_wgetenv_s(&n, nom, L"HNH_NOMS_HNH") != 0 || n != k + 33 || std::wcsncmp(nom, debut, k) != 0) return nullptr;
    for (std::size_t i = k; i < k + 32; ++i)
        if (!(nom[i] >= L'0' && nom[i] <= L'9') && !(nom[i] >= L'a' && nom[i] <= L'f')) return nullptr;
    void* const carte = OpenFileMappingW(2 /* ecriture */, 0, nom);
    return carte ? static_cast<Cadre*>(MapViewOfFile(carte, 2, 0, 0, sizeof(Cadre))) : nullptr;  // rendu a Windows a la fin du jeu
#else
    return nullptr;
#endif
}
inline void Ecrire(Trame& r) {
    Cadre* const c = M().cadre;
    r.version = 1160;
#if defined(_WIN32)
    r.top = GetTickCount();
#endif
    std::atomic_ref<std::uint32_t> s(c->sequence);
    s.fetch_add(1);
    std::memcpy(&c->trame, &r, sizeof(r));
    s.fetch_add(1);
}
inline bool Pret() {
    Memoire& m = M();
    if (m.pret) return m.pret > 0;
    m.pret = -1;
    if (!ReperesPermis()) return false;
    if (!m.cadre) m.cadre = Ouvrir();
    if (!m.cadre) return false;
    const auto la = [](const char* n) { return shvi::native_exists(shvi::sdk::EngineHash(n)); };
    for (const char* n : {"GET_ENTITY_COORDS", "GET_SCREEN_COORD_FROM_WORLD_COORD"})
        if (!la(n)) return Noter("noms : la fonction %s manque a ce jeu, les pseudos ne se montrent pas", n), false;
    m.mur = la("HAS_ENTITY_CLEAR_LOS_TO_COORD");
    m.camera = la("IS_GAMEPLAY_CAM_RENDERING");
    m.noir = la("IS_SCREEN_FADED_OUT");
    m.grande = NiveauCarte() > 1 && grande::Relue();
    m.pret = 1;
    Noter("noms : le launcher ecoute, les pseudos se montrent au-dessus des tetes%s", m.grande ? " et sur la grande carte" : "");
    return true;
}
// Un coup porte ou recu il y a un instant : ce que l'ancien radar du launcher disait deja.
inline unsigned Coups([[maybe_unused]] std::uint32_t t) {
#if defined(HNH_ONLINE_COMBAT) && !defined(HNH_ONLINE_COMBAT_SANS_JEU)
    return combat::moteur().Impact(t);
#else
    return 0;
#endif
}

// Il conduit au loin : sa voiture est la, mais pas sa copie (hnh_online_pantins.hpp, Eloigne). Son pseudo suit alors la place que dit le reseau.
inline bool SaVoitureSeule(const Contexte& c, std::uint32_t p) {
    const std::uint32_t n = c.assis[p];
    if (!n || n > HNH_VEHICULES || (!c.vehicule[n].lo && !c.vehicule[n].hi)) return false;
    return (!c.pantin[p].lo && !c.pantin[p].hi) || (c.separes >> p & 1u);
}

// Avant « pause », qui retire le clavier des qu'un ecran du jeu s'ouvre : la fenetre du menu, elle, cacherait la carte.
inline void Avant(const Contexte& c) { M().jeu = c.enfoncee != nullptr; }
// La grande carte est ouverte : un pseudo par ami, a cote de sa fleche (hnh_online_carte.hpp), proche ou loin, dans la meme image qu'elle. Si le jeu a
// refuse sa fleche, le pseudo reste, a sa place. Aucun appel au jeu.
inline void SurLaCarte(const Contexte& c, const grande::Vue& v, Trame& r) {
    Memoire& m = M();
    const float fenetre = m.fenetre();
    if (!(fenetre > 0)) return;
    const bool memeForme = std::fabs(fenetre * v.haute / v.large - 1.0f) <= kForme;
    if (!m.grandeDite || (!memeForme && !m.formeDite)) {
        if (!m.grandeDite) Jalon(Morceau::kNoms, "grande carte", c.temps_ms);
        m.grandeDite = true;
        m.formeDite = m.formeDite || !memeForme;
        Noter("hnh_noms1161 grande carte dessin=%dx%d fenetre=%.3f %s", static_cast<int>(v.large), static_cast<int>(v.haute), static_cast<double>(fenetre), memeForme ? "pseudos montres" : "pas la meme forme : pas de pseudo sur la carte");
    }
    if (!memeForme) return;
    const float (&moi)[3] = c.etat[c.ma_place].pos;
    for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) {
        const carte::Point& x = carte::M().points[p];
        if (p == c.ma_place || !(c.presents >> p & 1u) || !x.vuA) continue;  // parti, ou sans nouvelle : sa fleche s'en va aussi
        const HnhEtat& e = c.etat[p];
        const reperes::Lieu ou = x.tombe ? x.chute : x.tenu.blip && x.etat == carte::Etat::kLoin ? x.tenu.ou : reperes::De(e.pos);
        float ex = 0, ey = 0;
        if (!reperes::Bonne({ou.x, ou.y, ou.z}) || !grande::Poser(v, ou, &ex, &ey) || !(ex >= kBord && ex <= 1 - kBord && ey >= kBord && ey <= 1 - kBord)) continue;
        Etiquette& n = r.amis[p];
        n.x = ex;
        n.y = ey - kAuDessus;
        n.force = 1;
        n.vie = -1;
        n.metres = reperes::Bonne(moi) ? static_cast<std::uint32_t>(std::hypot(ou.x - moi[0], ou.y - moi[1], ou.z - moi[2]) + 0.5f) : 0u;
        n.etat = 4u | (e.drapeaux & HNH_PAUSE ? 1u : c.assis[p] && c.assis[p] != c.assis[c.ma_place] ? 2u : 0u);
        std::memcpy(n.nom, c.nom[p], sizeof(n.nom));
        n.nom[sizeof(n.nom) - 1] = 0;
        r.visibles |= 1u << p;
    }
}

// A chaque image, apres « pantins » et « vehicules ». Sans ami a moins de 150 m : des comparaisons, aucun appel. Avec : deux appels par ami et par image,
// un mur cherche quatre fois par seconde, la camera regardee dix fois par seconde. La grande carte ouverte : aucun appel non plus.
inline void tour(Contexte& c) {
    if (!Pret()) return;
    namespace A = shvi::nativedb::all;
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms, la = t ? t : 1, dt = std::min<std::uint32_t>(t - m.tA, kFondu);
    m.tA = t;
    Trame r{};
    std::array<float, HNH_JOUEURS> loin{};
    bool quelquun = false;
    grande::Vue v;
    const bool carteOuverte = m.grande && m.jeu && (c.presents & ~(1u << c.ma_place)) && grande::Ouverte(&v);
    if (carteOuverte) SurLaCarte(c, v, r);  // et plus rien au-dessus des tetes : la carte les cache
    const float (&moi)[3] = c.etat[c.ma_place].pos;
    for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) {
        const HnhEtat& e = c.etat[p];
        const bool ici = !carteOuverte && p != c.ma_place && (c.presents >> p & 1u) && c.frais[p] && (c.pantin[p].lo || c.pantin[p].hi || SaVoitureSeule(c, p)) && reperes::Bonne(e.pos) && reperes::Bonne(moi);
        loin[p] = ici ? std::hypot(e.pos[0] - moi[0], e.pos[1] - moi[1], e.pos[2] - moi[2]) : kVoir;
        quelquun = quelquun || loin[p] < kVoir;
    }
    // La fenetre du menu est ouverte, ou une autre est devant : `enfoncee` est nul. Une scene du jeu, un ecran noir : ce n'est plus la camera du joueur.
    if (quelquun && c.enfoncee && (!m.cameraA || t - m.cameraA >= kCamera)) {
        m.cameraA = la;
        m.vue = (!m.camera || A::IS_GAMEPLAY_CAM_RENDERING()) && (!m.noir || !A::IS_SCREEN_FADED_OUT());
        if (m.vue) m.vueRepond = true;
        else if (!m.vueRepond && ++m.vueMuette >= 300) {
            m.camera = m.noir = false;
            m.vue = true;
            Noter("noms : ce jeu ne dit jamais que la camera est celle du joueur, on ne le lui demande plus");
        }
    }
    for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) {
        Suivi& s = m.suivis[p];
        if (loin[p] >= kVoir || !c.enfoncee || !m.vue) { s = {}; continue; }
        const shvi_entity_ref& corps = c.pantin[p];
        const bool ensemble = c.assis[p] && c.assis[p] == c.assis[c.ma_place];  // dans la meme voiture : rien entre nous
        const bool sonder = m.mur && !ensemble && (!s.murA || t - s.murA >= kMur);
        if (!sonder && m.mur && !ensemble && !s.libre && !(s.force > 0)) continue;  // toujours derriere son mur
        const auto q = SaVoitureSeule(c, p) ? decltype(A::GET_ENTITY_COORDS(corps, true)){c.etat[p].pos[0], c.etat[p].pos[1], c.etat[p].pos[2]} : A::GET_ENTITY_COORDS(corps, true);
        if (!reperes::Bonne({q.x, q.y, q.z}) || (q.x == 0 && q.y == 0 && q.z == 0)) continue;  // plus personne au bout de la poignee
        if (sonder) {
            s.murA = la;
            // Vers un point, jamais vers lui : au loin le jeu simplifie ses personnages, et HAS_ENTITY_CLEAR_LOS_TO_ENTITY lit un morceau de celui qu'on
            // lui nomme sans verifier qu'il est la (lu : 0x4fa1962). Celle-ci ignore ma voiture et moi, comme l'autre ; les scripts l'emploient ainsi.
            s.libre = A::HAS_ENTITY_CLEAR_LOS_TO_COORD(c.moi, {q.x, q.y, q.z + (c.assis[p] ? kMurAssis : kMurPied)}, true, true);
            if (s.libre) m.murRepond = true;
            else if (++m.murs, !m.murRepond && loin[p] < 8.0f && ++m.murMuet >= 80) {
                m.mur = false;
                Noter("noms : ce jeu voit toujours un mur entre nous, on ne le lui demande plus");
            }
        }
        const float pas = static_cast<float>(dt) / static_cast<float>(kFondu);
        s.force = std::clamp(s.force + (!m.mur || ensemble || s.libre ? pas : -pas), 0.0f, 1.0f);
        if (!(s.force > 0)) continue;
        alignas(16) std::uint64_t x[2] = {}, y[2] = {};
        const bool devant = A::GET_SCREEN_COORD_FROM_WORLD_COORD({q.x, q.y, q.z + kTete}, shvi_p2u(x), shvi_p2u(y));
        const float ex = shvi_u2f(x[0]), ey = shvi_u2f(y[0]);
        if (!devant || !(ex >= 0 && ex <= 1 && ey >= 0 && ey <= 1)) { ++m.dehors; continue; }  // derriere moi, ou hors de l'image
        Etiquette& n = r.amis[p];
        n.x = ex;
        n.y = ey;
        const HnhEtat& e = c.etat[p];
        n.force = s.force * (loin[p] <= kPlein ? 1.0f : (kVoir - loin[p]) / (kVoir - kPlein));
        n.vie = !(e.drapeaux & HNH_VIVANT) ? 0.0f : e.sante < 990 ? static_cast<float>(e.sante) / 1000.0f : -1.0f;
        n.metres = static_cast<std::uint32_t>(loin[p] + 0.5f);
        n.etat = e.drapeaux & HNH_PAUSE ? 1u : c.assis[p] && !ensemble ? 2u : 0u;
        std::memcpy(n.nom, c.nom[p], sizeof(n.nom));
        n.nom[sizeof(n.nom) - 1] = 0;
        r.visibles |= 1u << p;
    }
    r.coups = c.enfoncee ? Coups(t) : 0;
    const bool montre = r.visibles || r.coups;
    if (montre || m.montrait) Ecrire(r);  // une derniere fois, vide, puis plus rien
    m.montrait = montre;
    m.images += quelquun;
    m.montrees += r.visibles != 0 && !carteOuverte;
    m.cartes += r.visibles != 0 && carteOuverte;
    if ((m.images || m.cartes) && (!m.ditA || t - m.ditA >= kJournal)) {  // ce que le prochain bilan doit savoir : se sont-ils montres, et sinon pourquoi
        if (m.ditA) Noter("hnh_noms1160 images=%u montrees=%u murs=%u dehors=%u carte=%u", m.images, m.montrees, m.murs, m.dehors, m.cartes), m.images = m.montrees = m.murs = m.dehors = m.cartes = 0;
        m.ditA = la;
    }
}
inline void evenement(Contexte& c, const HnhEvenement& e) { (void)c; (void)e; }
inline void tout_retirer(Contexte& c) {
    (void)c;
    Memoire& m = M();
    if (m.pret > 0 && m.montrait) { Trame vide{}; Ecrire(vide); }
    m.montrait = false;
    m.suivis = {};
}
inline bool finir(std::uint32_t t) { (void)t; return false; }

}  // namespace hnh_online::noms
