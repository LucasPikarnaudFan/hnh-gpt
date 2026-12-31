// HNH en ligne, a quatre : les morceaux reunis (partie, coups, personnages, vehicules), avec un jeu imite par PC et une fausse bibliotheque du
// reseau qui suit les regles du vrai noyau (online-reunion, noyau/src/noyau.rs, sieges.rs, regles.rs, enregistrement 84a614c). Aucun reseau,
// aucun jeu, aucune touche du joueur. Inclus par trainer_tests.cpp ; il prend CHECK.
//
// Le jeu imite note ce qu'un vrai jeu ne pardonnerait pas : un ordre a pied donne a quelqu'un d'assis, un mort qu'on rassied, une voiture effacee
// sous le joueur, un autre joueur rendu invincible, une fonction que personne n'a prevue. A la fin de la soiree, cette liste doit etre vide.
#pragma once
#include "../samples/trainer/hnh_online.hpp"
#if __has_include("../samples/trainer/hnh_touches.hpp")
#include "../samples/trainer/hnh_touches.hpp"
#define HNH_BANC_TOUCHES 1
#endif

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <deque>
#include <functional>
#include <map>
#include <memory>
#include <set>
#include <string>
#include <type_traits>
#include <unordered_map>
#include <utility>
#include <vector>

namespace quatre {

namespace pa = hnh_online::pantins;
namespace ve = hnh_online::vehicules;
namespace co = hnh_online::combat;
using Ref = shvi_entity_ref;
using ve::V3;

constexpr int kPcs = static_cast<int>(HNH_JOUEURS);
constexpr std::uint32_t kTous = 0xFFFFFFFFu;
constexpr std::uint64_t kBateau = 0xB0A70000CAFE0006ull;  // 1.17 : un bateau libre ; pour les essais d'avant, un modele que ce jeu n'a pas
bool& AvecBateau() { static bool oui = false; return oui; }
constexpr std::uint64_t kModeles[kPcs] = {0x6B13B6B43F959856ull, 0x51C0BA9A11112222ull, 0x7E0C33D455556666ull, 0x2A40C11A77778888ull};  // qui chacun joue
constexpr std::uint64_t kHistoire = 0x4892BE1F9E76DE37ull, kRouge = 0x4A107770FE63D53Aull, kVerte = 0x1D06D681CAFE0001ull, kTaxi = 0x3C2A55E0CAFE0002ull, kPassant = 0x5C14EDFA0BAD0001ull;
constexpr std::uint64_t kChien = 0xD06D06D00BAD0006ull;  // un animal : un personnage aussi, pour les fonctions du jeu
constexpr std::uint64_t kObjet = 0x0B1E70000BAD0002ull, kInconnu = 0xDEAD5E1100BAD003ull;  // un objet ; un modele que ce jeu n'a pas
constexpr std::uint64_t kHelicoptere = 0x8E11C0CACAFE0005ull;  // rien ne le porte : lache en l'air, il tombe
constexpr std::uint64_t kDeux = 0x2D02E5C0CAFE0003ull, kCamion = 0x6CA10000CAFE0004ull;  // une deux places, dont l'ancien compte ment ; un vehicule long
// 1.17 (« voitures ») : une moto (deux places), un velo (une seule), un bateau (quatre). Le jeu les reconnait par la sorte de leur fiche (lu dans le programme :
// 7 et 8 pour les deux-roues, 9 a 11 pour les bateaux). Leurs mesures sont celles de vrais engins : une hypothese.
constexpr std::uint64_t kUneMoto = 0x3070E5C0CAFE0006ull, kUnVelo = 0xBE10E5C0CAFE0007ull, kUnBateau = 0xBA7EA0C0CAFE0008ull;
constexpr bool UnDeuxRoues(std::uint64_t modele) { return modele == kUneMoto || modele == kUnVelo; }
constexpr int Places(std::uint64_t modele) { return modele == kDeux || modele == kUneMoto ? 1 : modele == kUnVelo ? 0 : 3; }  // sans le volant
struct Mesures { float large = 1.0f, longue = 2.3f; };  // la moitie, en metres
constexpr Mesures MesuresDe(std::uint64_t modele) {
    return modele == kUneMoto ? Mesures{0.42f, 1.1f} : modele == kUnVelo ? Mesures{0.28f, 0.9f} : modele == kUnBateau ? Mesures{1.3f, 3.6f} : modele == kCamion ? Mesures{1.3f, 5.0f} : Mesures{};
}
constexpr float kRoule = 55.0f;  // metres par seconde : ce que le jeu connait a toutes ses voitures
constexpr std::uint32_t kPoing = 0xA2719263u, kPistolet = 0x1B06D571u, kRoquettes = 0xB1CA77B1u, kGrenade = 0x93E220BDu, kMolotov = 0x24B17070u;

// Ce que le jeu a dans ses archives. Une fonction de creation qui recoit autre chose que ce qu'elle attend l'arrete net : ici, c'est une faute.
enum class Sorte { kRien, kPersonnage, kVoiture, kObjet };
Sorte Quoi(std::uint64_t m) {
    if (m == kBateau && AvecBateau()) return Sorte::kVoiture;
    for (const std::uint64_t k : kModeles) if (m == k || m == (k ^ 0xFFFF)) return Sorte::kPersonnage;
    if (m == kPassant || m == kChien) return Sorte::kPersonnage;
    if (m == kObjet) return Sorte::kObjet;
    const bool voiture = m == kHistoire || m == kRouge || m == kVerte || m == kTaxi || m == kDeux || m == kCamion || m == kHelicoptere || UnDeuxRoues(m) || m == kUnBateau || (m >= 0x77 && m < 0x77 + kPcs) || (m >= 0xC0DE0000ull && m <= 0xC0DE0008ull);
    return voiture ? Sorte::kVoiture : Sorte::kRien;
}
bool UnCiel(std::uint64_t t) { return t == 0xCF3A0F21u || t == 0x54A69840u; }
bool UneArme(std::uint64_t a) { return a == kPoing || a == kPistolet || a == kRoquettes || a == kGrenade || a == kMolotov; }

// ================================================================== 1.16.1 : a qui est chaque chose
// Le menu n'a pas de script a lui : il passe juste apres l'appel d'un script du jeu, sur le fil du processeur qu'il suit (TickGate, gta6_mode.h), et il a
// les droits de ce script-la. Le script 7, celui de l'histoire, peut tout ; le 33 n'a aucun droit. Partie du 31 decembre, shvi.log :
//   13:51:44.241  « owner instance 0 », « instance id 33 ... may-create rva 0x4810 -> 0 » : la creation est prise, epinglee, et finit sans personne ;
//   13:51:44.434  « owner instance 7 », « may-create rva 0x4870 -> 2 » : la meme, accordee. Encore a 13:51:47.798 (33) puis 13:51:47.987 (7) ;
//   13:51:47.750  « hnh_visible etat=reprise » : l'ancien corps est retire hors des trois secondes ou le menu passe aussi par le script 7. Il est reste la ;
//   13:54:50.236  la voiture nait sur le fil 1087FFB30, celui du script 7, trois minutes apres la derniere creation : sans rien demander, il tombe aussi dessus.
// Lu dans le programme par l'agent « carte » : chaque personnage, voiture et repere est au script qui l'a cree. Retire depuis un autre, il ne se passe rien,
// et la poignee est remise a zero quand meme. Sans droit, les fonctions de repere lisent un proprietaire absent (lecture a l'adresse 0) : une faute,
// et le moteur ne les appelle plus jusqu'a la fermeture du jeu (invoker.cpp, stopped_).
enum class Passage {
    kOuvert,   // toujours sur le script de l'histoire : le faux jeu d'avant, trop gentil
    kAlterne,  // la 1.16.0 : tantot l'un, tantot l'autre, et rien ne dit lequel
    kTrous,    // la 1.16.1 : un seul script, avec des trous ; HNH_SCRIPT_PEUT rend 1, ou 0 pendant un trou
};
constexpr int kScriptHistoire = 7, kScriptSansDroit = 33;
// Pour tous les mondes qui naissent ensuite. HNH_BANC_SCRIPT=alterne ou trous rejoue tout le banc avec cette regle ; un essai peut aussi la choisir monde par monde.
Passage& PassageDuBanc() {
    static Passage p = [] {
        const char* v = std::getenv("HNH_BANC_SCRIPT");
        return v && !std::strcmp(v, "alterne") ? Passage::kAlterne : v && !std::strcmp(v, "trous") ? Passage::kTrous : Passage::kOuvert;
    }();
    return p;
}

// ================================================================== 1.16.1 : les gestes
// Ce qu'un personnage fait, le vrai joueur comme sa copie : une seule liste, remplie par Monde::Faire. Chez le vrai, un essai la remplit et le menu la lit
// (IS_PED_JUMPING...) ; chez la copie, c'est le menu qui la remplit (TASK_JUMP...). L'oeil (hnh_online_vie_tests.hpp) compare les deux.
// Les numeros sont ceux du contrat 0x4847 HG ; au-dela de dix, ils ne sont qu'au banc. Une fonction du jeu de plus pour montrer un geste : sa ligne dans
// Fonctions(), qui finit par m.Faire(*e, kG..., duree).
enum : int { kGSaut = 1, kGPoing, kGPied, kGFranchir, kGRoulade, kGCouverture, kGChute, kGRecharge, kGChoisi, kGLancer, kGTir, kGVise, kGAccroupi, kGAnimation };
struct Action { int geste = 0; std::uint32_t quand = 0, jusqua = 0; bool surPlace = false; };
// Le reste de ce que fait ou subit un corps (hnh_online_gestes_jeu_tests.hpp).
struct Corps {
    std::uint32_t coup = 0, chiffon = 0;           // le numero du coup donne ou recu ; en chiffon jusque-la (un vrai joueur, un passant : jamais une copie)
    bool subi = false, bas = false, vide = false;  // ce coup, il le recoit ; il est accroupi ; son chargeur est vide
    std::uint64_t cible = 0;                       // qui le jeu lui fait frapper
    std::vector<std::uint32_t> donnes;             // chaque coup qu'une copie a refait
};

// 1.17 : le jeu dur (hnh_online_dur_quatre_tests.hpp). Eteint, rien ne change pour les essais d'avant.
struct Dur;
struct Etre;
struct Monde;
void RoulerDur(Monde&, std::uint64_t, Etre&, std::uint32_t image, float s);
void MarcherDur(Monde&, std::uint64_t, Etre&, float s);
// 1.17 : les deux-roues, les bateaux et l'eau (hnh_online_engins_jeu_tests.hpp). Rien pour les autres modeles.
void AvantDeRouler(Monde&, std::uint64_t, Etre&, std::uint32_t image, float s);
void Flotter(Monde&, Etre&, float s);
void DansLEau(Monde&, std::uint64_t, Etre&, std::uint32_t image, float s);

// ================================================================== le jeu imite
struct Etre {
    bool visible = true;
    std::uint32_t alpha = 255;
    bool voiture = false, mort = false, aNous = false, rendue = false;
    std::uint64_t modele = 0, par = 0, dans = 0;
    int siege = ve::kAucunSiege, sante = 200, plein = 200;
    V3 pos, vit;
    float cap = 0, lacet = 0;
    float tangage = 0, roulis = 0;  // 1.17 : le nez leve, le cote penche ; zero dans le jeu plat d'avant
    bool va = false, tire = false;  // va : il marche vers `but`
    V3 but;
    float allure = 0, cadence = 1;
    std::uint32_t sortA = 0, arme = kPoing, lanceA = 0;  // lanceA : quand on lui a donne sa vitesse
    bool saute = false;                         // l'ordre de sortir le fait sauter : il n'attend pas que la voiture s'arrete
    int places = 3;  // sans le volant
    std::uint64_t approche=0;
    int versSiege=ve::kAucunSiege;
    std::uint32_t entreA=0, rendueA=0;
    bool mission = true;                        // un personnage de l'histoire garde sa place ; faux : un passant, il la laisse
    std::uint64_t exclusif = 0;                 // une voiture : le seul conducteur que personne n'arrache
    bool chargee = false;                       // une voiture : le jeu charge le sol autour d'elle
    std::uint32_t assisA = 0, arracheA = 0;     // assis depuis ; il arrache le conducteur depuis
    std::uint32_t neeA = 0;                     // une voiture que le menu a fait naitre : depuis quand
    float moteur = 1, caisse = 1;
    std::uint32_t feuA = 0;  // son moteur est mort : elle brule, et saute trois secondes plus tard
    bool protege = false;    // 1.16 : seul le joueur de ce PC peut lui prendre de la vie
    std::uint32_t brasA = 0; // la derniere fois qu'une main lui a ete demandee, et laquelle
    std::uint64_t bras = 0;
    int visees = 0;          // ordres de visee recus, le dernier point vise, et depuis quand un autre ordre l'a remplace
    bool vise = false;
    V3 pointe;
    int createur = 0;        // 1.16.1 : le script qui l'a fait naitre, ou qui l'a repris ; 0 : le jeu
    std::uint32_t alphaA = 0, heurteA = 0;  // quand il ne sera plus transparent ; la derniere fois qu'une voiture l'a renverse
    std::uint64_t heurtePar = 0;            // et laquelle
    std::deque<Action> actions;  // 1.16.1 : ses gestes, du plus vieux au plus neuf (Monde::Faire)
    float sol = 0;               // la hauteur d'ou il a saute
    bool enLAir = false;
    V3 poussee;                  // 1.17 : la vitesse que le menu vient de lui donner ; elle vaut pour l'image qui suit
    std::uint32_t pousseA = 0;
    float versCap = 0;           // il se tourne vers la, si l'essai veut que cela prenne du temps
    bool seTourne = false;
    float base = 30, chute = 0;  // la hauteur de son bassin, debout la ou il est ne ; et sa vitesse quand il tombe
    bool tombe = false;          // ne d'ici : rien ne dit encore qu'il est debout sur le sol
    bool couche = false, ancre = false, nage = false;  // 1.17 : un deux-roues tombe que personne n'a releve ; un bateau amarre ; quelqu'un dans l'eau
    Corps corps;
    const Action* EnTrain(int geste, std::uint32_t ms) const {  // il fait ce geste en ce moment
        for (auto i = actions.rbegin(); i != actions.rend(); ++i)
            if (i->geste == geste) return static_cast<std::int32_t>(i->jusqua - ms) > 0 ? &*i : nullptr;
        return nullptr;
    }
    float Monte(std::uint32_t ms) const {  // en l'air, sa vitesse vers le haut en quittant le sol, puis il retombe
        const Action* a = enLAir ? EnTrain(kGSaut, ms) : nullptr;
        const float duree = a ? static_cast<float>(a->jusqua - a->quand) : 1;
        return a ? (a->surPlace ? 1.6f : 2.4f) * (1 - 2 * static_cast<float>(ms - a->quand) / duree) * 1000 / duree : 0;
    }
};
struct Tache {
    std::uint64_t mots[8] = {}, modele = 0;
    bool voiture = false, tenue = false, finie = false;
    V3 pos;
    float cap = 0;
    std::uint32_t pretA = 0;
    int createur = 0;      // 1.16.1 : le script ou elle a ete demandee
    bool refusee = false;  // il n'avait pas le droit : elle finit sans personne
    bool pieds = false;    // 1.17 : sa case 10, « cette hauteur est celle du sol » : le jeu y ajoute celle du bassin (0x4bed6ff)
    std::uint32_t etatA = 0;
};
// Le clavier du joueur, comme Windows le dit (GetAsyncKeyState) : la touche est en bas ; et elle a ete appuyee depuis la derniere fois qu'on l'a lue.
struct LesTouches {
    std::set<int> basses, tapees;
    void insert(int t) { basses.insert(t), tapees.insert(t); }
    void erase(int t) { basses.erase(t); }
    void clear() { basses.clear(); }
    std::size_t count(int t) const { return basses.count(t); }
    LesTouches& operator=(std::initializer_list<int> l) { basses = l, tapees.insert(l); return *this; }  // celles-la, et aucune autre
    int Lire(int t) { return (basses.count(t) ? 0x8000 : 0) | (tapees.erase(t) ? 1 : 0); }
};
struct Monde {
    std::map<std::uint64_t, Etre> etres;
    std::deque<Tache> taches;
    std::map<std::uint64_t, std::uint32_t> charges;  // les modeles demandes, et depuis quand
    LesTouches touches;
#ifdef HNH_BANC_TOUCHES
    trainer::hnh::Appuis appuis;  // ce que le menu de ce PC en retient
#endif
    std::vector<std::string> fautes, journal;  // journal : ce que le menu y ecrit
    std::uint64_t suivant = 100, sorte = 0x50;
    static constexpr std::uint64_t moi = 1;
    std::uint32_t ms = 0, creation = 150;
    std::uint32_t etatApres = 0;               // 1.16.1 : la poignee arrive ce temps-la avant que la tache se dise finie
    std::uint32_t temps = 0xCF3A0F21u, leSien = 0xCF3A0F21u;  // le ciel : ce qu'il montre, et le sien sans personne
    float heure = 12 * 3600;
    int appels = 0, modeles = 0, epingles = 0, refuse = 0, balles = 0, assises = 0, refusees = 0, blessures = 0, maVoiture = 0;
    bool pasAssis = false;  // le jeu n'assied personne pour l'instant : celui-la tombe, ou il brule
    bool vise = false;
    int sursauts = 0;                                 // 1.16
    int gestes = 0, gauches = 0;                      // les coups vus : un bras tendu, image apres image, compte une fois ; ceux de la main gauche
    bool compter = false;
    std::unordered_map<std::uint64_t, int> parNom;    // les appels de chaque fonction, si `compter`
    int Vus(const char* nom) const { const auto it = parNom.find(shvi::sdk::EngineHash(nom)); return it == parNom.end() ? 0 : it->second; }
    V3 balleDe, balleVers;                            // la derniere balle montree
    std::uint64_t balleSauf = 0;
    std::uint64_t absente = 0;  // une fonction que ce jeu-la n'a pas
    std::set<std::uint64_t> absentes;  // et d'autres
    int exclusifs = 0, arrachages = 0, ejections = 0, reveils = 0;  // conducteurs exclusifs donnes ; arrachages commences, et alles au bout
    bool sourde = false;               // le jeu perd la vitesse donnee a une copie loin de moi
    bool ecran = false;                // « est a l'ecran » repond pour de vrai ; sinon : jamais
    int contactsFiltres = 0, contactsAutos=0;
    int gardes=0, animeMoi=0, animeAutres=0, annulations=0;
    // 1.16.1 : une copie de voiture passe, solide, sur quelqu'un a pied ; une copie neuve est poussee sans personne au volant.
    std::map<std::pair<std::uint64_t, std::uint64_t>, std::uint32_t> ecartes;  // qui ne touche pas quelle voiture, et a quelle image : ce filtre n'en dure qu'une
    int percutes = 0, sansPilote = 0;
    bool manette=false;
    std::uint32_t dureePorte=280;
    int explosions = 0, souffles = 0, renverses = 0;  // souffles : il etait a moins de quinze metres ; renverses : une voiture lancee est passee sur lui
    float lancee = 0;                                 // la plus grande vitesse donnee a une voiture
    std::set<std::uint32_t> reperes;                  // ceux que le menu a mis sur la carte
    std::set<std::uint32_t> finis;                    // 1.16.1 : ceux qu'il a retires, et ceux dont le jeu lui a deja dit qu'ils ne sont plus la
    std::uint32_t repere = 0;
    std::uint32_t rangement = 800;                     // ce que le jeu met a ranger un personnage qu'on lui rend ; il reste visible jusque-la
    std::map<std::uint32_t, std::uint64_t> amis;      // parmi eux, ceux des autres joueurs : le personnage qui le porte, 0 s'il est pose a un endroit
    std::size_t Lieux() const { return reperes.size() - amis.size(); }  // les autres : un objectif, un point montre
    int etoiles = 0;
    bool pointe = false;                              // le point que le joueur a mis lui-meme
    V3 point;

    // ---- 1.16.1 : le script sur lequel le menu passe (voir Passage)
    Passage passage = PassageDuBanc();
    int script = kScriptHistoire, tenu = 0;            // tenu : un essai garde celui-la, autant qu'il veut
    int dehors = 0;                                    // kAlterne : celui d'en dehors des trois secondes ; 0 : tantot l'un, tantot l'autre
    std::uint32_t changeA = 0, histoireJusqua = 0, tirage = 7;
    std::set<std::uint64_t> coupees;                   // les fonctions qui ont fait une faute : elles rendent zero, et n'existent plus pour le menu
    int creationsRefusees = 0, retraitsPerdus = 0, modelesPerdus = 0;
    // Le noyau de la 1.16.1 (hnh_passage.h, rendus noyau.md), en mode kTrous. L'histoire se tait depuis moins de 250 ms : le menu ne passe pas du tout. Plus
    // longtemps : il passe apres un autre script, et le noyau retient lui-meme les fonctions qui possedent (zero, sans faute, poignee intacte).
    int histoire = kScriptHistoire;                    // le numero de l'histoire ; il change quand elle se termine, ou qu'une sauvegarde se charge
    std::uint32_t trouA = 0;
    bool sansPassage = false;
    int retenues = 0;
    void NouvelleHistoire() {  // lu dans le programme par « carte » (0x2223220, 0x13C6BE0) : ses reperes sont effaces, ses gens et ses voitures ne sont plus a personne
        script = ++histoire;
        reperes.clear(), amis.clear();
    }

    // ---- 1.16.1 : ce que la vraie partie a montre. Eteint par defaut ; hnh_online_vie_tests.hpp allume tout (vie::Vrai)
    // shvi.log, 13:51:47.409 « hnh_visible etat=transparent », 2,75 s apres « pret=1 » : le corps est ne, a sa place, et personne ne le voit.
    std::uint32_t transparence = 0;                    // un corps nait transparent ; il le reste ce temps-la, ou jusqu'a RESET_ENTITY_ALPHA
    // Le joueur, 13:54:50 : « il m'a ecrase ». Ici, une voiture lancee passait a travers les gens, et `renverses` comptait sans que personne ne tombe.
    bool renverser = false;                            // elle fait tomber celui qu'elle touche, et lui prend de la vie
    // Un jeu qui s'arrete (minidump de 13:54:51, 0xC0000005) : il n'y a plus ni image, ni message, ni sortie propre, et les autres restent.
    std::string ferme;                                 // le jeu de ce PC s'est arrete, et pourquoi
    std::shared_ptr<Dur> dur;                          // 1.17 : le jeu dur ; vide pour les essais d'avant
    std::uint32_t pasAuPlus = 0;                       // 1.17 : une image plus longue que cela : le monde n'avance que de ce temps-la
    // Prudence, pas une cause. Temoin de 13:54:50 : voiture nee, conducteur exclusif a 0 ms d'age, poussee a 145 ms, copie assise a 192 ms, fin a 578 ms. L'agent
    // « crash » a prouve ou le jeu tombe (une paire de contact sol et voiture videe pendant son releve, jeu+0x115465), pas ce qui l'a provoque ; la meme
    // faute est arrivee a 01:13:36, dix secondes apres le dernier ordre de siege. Ces gestes trop tot sont donc comptes et dits, sans fermer le jeu.
    std::uint32_t jeunesse = 0;                        // l'age, en ms, ou l'on commence a lui faire confiance ; 0 : rien n'est compte
    std::map<std::string, int> prudences;
    void TropJeune(const Etre& v, const char* quoi) { if (jeunesse && v.voiture && v.aNous && ms - v.neeA < jeunesse) ++prudences[quoi]; }
    void (*severe)(Monde&, std::uint32_t) = nullptr;   // ce qu'un essai verifie a chaque image, avant que les voitures avancent
    bool Droit() const { return script == histoire; }
    std::uint32_t Tirer(std::uint32_t n) { tirage = tirage * 1664525u + 1013904223u; return (tirage >> 8) % n; }
    void Passer() {  // une fois par image : le menu fait tout son tour sur le meme script
        const auto fini = [this](std::uint32_t quand) { return static_cast<std::int32_t>(ms - quand) >= 0; };
        sansPassage = false;
        if (tenu) { script = tenu; return; }
        if (passage == Passage::kOuvert) { script = histoire; return; }
        if (!changeA) script = histoire, changeA = ms ? ms : 1;
        if (passage == Passage::kAlterne) {
            // Une creation tentee ailleurs ouvre trois secondes ou le script de l'histoire fait passer le menu lui aussi (g_wantStoryUntilUs, gta6_profile.cpp)
            if (histoireJusqua && !fini(histoireJusqua)) { script = Tirer(2) ? kScriptSansDroit : histoire; return; }
            if (std::exchange(histoireJusqua, 0)) changeA = ms;
            if (dehors) script = dehors;
            else if (fini(changeA)) script = Tirer(10) < 3 ? histoire : kScriptSansDroit, changeA = ms + 200 + Tirer(3800);
        } else if (fini(changeA)) {
            // Mesure par « carte » (journaux de six parties, 27 releves) : l'histoire passe 270 a 534 fois par seconde, et tous les trous d'un releve reunis
            // font 0,8 s au plus. Plus long : seulement une pause, un chargement ou une scene, que l'essai demande par Trou.
            script = Droit() ? kScriptSansDroit : histoire;
            changeA = ms + (Droit() ? 400 + Tirer(2600) : 20 + Tirer(Tirer(12) ? 380 : 780));
            if (!Droit()) trouA = ms;
        }
        sansPassage = passage == Passage::kTrous && !Droit() && ms - trouA < (echap && !arret ? 50u : 250u);  // hnh_passage.h : kSilenceEcranUs, kSilenceUs
    }
    void Trou(std::uint32_t duree) { script = kScriptSansDroit, trouA = ms, changeA = ms + duree; }  // mode kTrous : plus aucun droit pendant ce temps (vingt secondes au demarrage, c'est possible)
    // La faute, puis plus rien : une seule ligne au journal, comme le moteur.
    void Couper(std::uint64_t fonction, const char* nom) {
        coupees.insert(fonction);
        journal.push_back(std::string("invoker: native ") + nom + " faulted; not called again until the game closes");
        Faute(std::string(nom) + " sans en avoir le droit : elle fait une faute, et reste coupee jusqu'a la fermeture du jeu");
    }

    // Il fait ce geste, pendant `duree`. Redemande avant la fin : c'est le meme geste qui dure.
    void Faire(Etre& e, int geste, std::uint32_t duree) {
        if (e.mort || e.voiture) return;
        for (Action& a : e.actions)
            if (a.geste == geste && static_cast<std::int32_t>(a.jusqua - ms) > 0) { if (geste != kGSaut) a.jusqua = ms + duree; return; }
        if (geste == kGSaut) e.sol = e.pos.z, e.enLAir = true;
        e.actions.push_back({geste, ms, ms + duree, ve::Long({e.vit.x, e.vit.y, 0}) < 0.5f});
        if (e.actions.size() > 32) e.actions.pop_front();
    }

    // Un nouvel ordre coupe le geste en cours : la copie se releve, sort de sa couverture ou lache son coup d'un seul mouvement.
    void Interrompre(Etre& e) {
        for (Action& a : e.actions)
            if (a.geste != kGSaut && a.geste != kGTir && a.geste != kGVise && a.geste != kGAccroupi && static_cast<std::int32_t>(a.jusqua - ms) > 0) a.jusqua = ms;
    }
    float coupsDesPassants = 1;            // ce que valent les coups de tous ses personnages : un seul nombre pour tout le jeu
    int coupsSourds = 0;                   // les prochains coups demandes qu'il laisse tomber
    float bord = 0, enBas = 0;             // un bord : au-dela de ce y, le sol est a cette hauteur. Personne n'y va en marchant ; en sautant, si
    V3 lance, eclat, eclatVu;              // ce que mon joueur a lance, ou cela a eclate, et la derniere explosion que le menu a montree
    std::uint32_t lanceJusqua = 0, eclatA = 0;
    int eclatSorte = -1, eclatsVus = 0;
    void AuBord(Etre& e, float avant, float s) {
        if (e.pos.y <= bord) return;
        if (avant <= bord && !e.enLAir) { e.pos.y = avant; return; }
        if (!e.enLAir) e.pos.z = std::max(enBas, e.pos.z - 9 * s);
    }

    // ---- 1.17 (« corps ») : une personne a pied. Lu dans le programme, ou vu dans la partie (partage\faux-jeu-corps.md).
    float (*terrain)(float x, float y) = nullptr;  // le sol, quand un essai en veut un vrai : on y monte, on y tombe, et on bute contre ses murs
    bool inertie = false;                          // il faut un quart de seconde pour prendre son allure, et une demi-seconde pour un demi-tour sur place
    bool freine = false;                           // mesure par VI:MP : a moins de cinq metres de son but, il ralentit deja
    float tenue = 1;                               // ce que le jeu garde d'une vitesse ecrite a quelqu'un qui marche. On ne le sait pas encore ; 0 : rien
    std::uint32_t calculs = 5;                     // une image sur tant, un calcul d'animation attend : poser cette personne a ce moment fige le vrai jeu
    bool (*fige)(Monde&, std::uint64_t) = nullptr;  // celui-la, le jeu l'a simplifie : il ne bouge plus
    int poses = 0;                                 // combien de personnes le menu a posees
    bool Calcul(std::uint64_t id) const { return calculs && (ms / 8 + id * 7) % calculs == 0; }
    float Appui(std::uint64_t, const Etre&, bool&) const;  // ces trois-la : hnh_online_corps1170_jeu_tests.hpp
    void Marcher(std::uint64_t, Etre&, const V3& vitesseAvant, std::uint32_t image, float s);
    void Tomber(std::uint64_t, Etre&, const V3& etait, float s);

    void Faute(const std::string& f) { if (fautes.size() < 40) fautes.push_back(f); }
    int Lignes(const char* mot) const {  // combien de lignes du journal disent cela
        return static_cast<int>(std::count_if(journal.begin(), journal.end(), [mot](const std::string& l) { return l.find(mot) != std::string::npos; }));
    }
    Ref De(std::uint64_t id) const { return id ? Ref{id, sorte} : Ref{}; }
    Etre* Lui(const Ref& r) {
        if (r.hi != sorte) {
            if ((r.lo || r.hi) && (r.hi & 0xFF) != (sorte & 0xFF)) Faute("la poignee d'un autre monde");
            return nullptr;  // de ce monde, mais d'avant un chargement : plus rien, comme dans le vrai jeu
        }
        const auto it = etres.find(r.lo);
        return it == etres.end() ? nullptr : &it->second;
    }
    Etre& Moi() { return etres[moi]; }
    std::uint64_t Naitre(std::uint64_t id, bool voiture, std::uint64_t modele, const V3& pos, float cap = 0) {
        Etre& e = etres[id];
        e.voiture = voiture;
        e.modele = modele;
        e.pos = pos;
        e.cap = cap;
        e.places = Places(modele);
        return id;
    }
    std::uint64_t Assis(std::uint64_t voiture, int siege) const {
        for (const auto& [id, e] : etres) if (e.dans == voiture && e.siege == siege) return id;
        return 0;
    }
    bool DuJeu(std::uint64_t id) const { return id && !etres.at(id).aNous; }  // le joueur, ou un personnage de l'histoire : pas un des autres joueurs
    void Monter(std::uint64_t qui, std::uint64_t voiture, int siege) {
        Etre& e = etres[qui];
        e.dans = voiture;
        e.approche=0; e.entreA=0;
        e.siege = siege;
        e.sortA = 0;
        e.assisA = ms; e.arracheA = 0;
        e.va = false;
        e.pos = etres[voiture].pos;
    }
    // Mesure par VI:MP dans le vrai jeu : la copie du conducteur passe pour un passant. Sauf si elle est le conducteur exclusif, mon personnage,
    // assis a cote, l'arrache 1,6 s apres s'etre assis ; puis tout le monde est ejecte.
    void Arracher() {
        Etre& e = Moi();
        const std::uint64_t v = e.dans, pilote = v && !e.mort && e.siege >= 0 ? Assis(v, ve::kVolant) : 0;
        if (!pilote || !etres.at(pilote).aNous || etres.at(v).exclusif == pilote) { e.arracheA = 0; return; }
        if (!e.arracheA) {
            if (ms - e.assisA >= 1600) { e.arracheA = ms ? ms : 1; ++arrachages; }
        } else if (ms - e.arracheA >= 400) {
            ++ejections;
            e.arracheA = 0;
            for (auto& [id, x] : etres) if (x.dans == v) Descendre(id);
        }
    }
    float mer = 0;                       // 1.17 : au-dela de ce y, c'est l'eau ; 0 : il n'y en a pas
    int chutes = 0, traverses = 0;       // tombes d'un deux-roues ; passes au travers d'un pont
    void Descendre(std::uint64_t qui) {
        Etre& e = etres[qui];
        const auto bateau = etres.find(e.dans);
        const bool parDessus = bateau != etres.end() && bateau->second.modele == kUnBateau;
        e.dans = 0;
        e.approche=0; e.entreA=0;
        e.siege = ve::kAucunSiege;
        e.sortA = 0;
        e.vit = {};
        if (parDessus) e.pos = ve::Plus(bateau->second.pos, {-1.9f * std::cos(bateau->second.cap), -1.9f * std::sin(bateau->second.cap), 0});  // par-dessus bord, a gauche
        else e.pos.x -= 1.5f;
    }
    // 1.16.1 : cette voiture, pendant cette image, passe sur quelqu'un a pied : il tombe deux secondes et demie, et perd de la vie selon l'allure. Une copie a qui
    // le menu a interdit de tomber (SET_PED_CAN_RAGDOLL) reste debout, mais elle est touchee quand meme. Les voitures du jeu, elles, s'arretent devant les gens.
    void Renverser(std::uint64_t id, const Etre& v, std::uint32_t image, float s) {
        const std::uint64_t volant = Assis(id, ve::kVolant);
        const float n = ve::Long({v.vit.x, v.vit.y, 0});
        if (n < 3 || v.mort || (!v.aNous && volant != moi)) return;
        const float large = MesuresDe(v.modele).large + 0.3f, longue = MesuresDe(v.modele).longue + 0.3f;
        for (auto& [qui, e] : etres) {
            if (e.voiture || e.dans || e.mort || (e.heurteA && ms - e.heurteA < 1500) || (volant != moi && qui != moi && !e.aNous)) continue;
            if (const auto f = ecartes.find({qui, id}); f != ecartes.end() && f->second == image) continue;  // le menu vient de les ecarter l'un de l'autre
            const V3 d = ve::Moins(e.pos, ve::Plus(v.pos, ve::Fois(v.vit, s)));
            if (std::fabs(d.z) > 1.8f || std::fabs(std::cos(v.cap) * d.x + std::sin(v.cap) * d.y) > large || std::fabs(std::cos(v.cap) * d.y - std::sin(v.cap) * d.x) > longue) continue;
            e.heurteA = ms ? ms : 1, e.heurtePar = id;
            if (e.protege && volant != moi) continue;  // seul le joueur de ce PC lui prend de la vie
            e.sante = std::max(qui == moi ? 1 : 0, e.sante - std::min(120, static_cast<int>(n * 5)));
            e.par = volant ? volant : id;
            if (!e.sante) e.mort = true;
            if (qui == moi || !e.aNous) Faire(e, kGChute, 2500), e.corps.chiffon = ms + 2500;
        }
    }
    void Exploser(std::uint64_t id) {
        Etre& v = etres.at(id);
        if (std::exchange(v.mort, true)) return;
        ++explosions;
        if (ve::Long(ve::Moins(v.pos, Moi().pos)) >= 15) return;
        ++souffles;
        Moi().sante = std::max(1, Moi().sante - 100);
    }
    void Effacer(std::uint64_t id) {
        for (auto& [k, e] : etres) if (e.dans == id) { e.dans = 0; e.siege = ve::kAucunSiege; }
        etres.erase(id);
    }
    // ---- 1.16.1 : la pause (menu Echap, carte, sauvegarde). Lu dans le programme par l'agent « pause » : l'ecran prend une poignee (0x2356A40), le monde et
    // GET_GAME_TIMER s'arretent, et un script qui peut l'etre ne fait plus sa boucle (0x6AE8C0, 0x29D1780). Partie du 31 decembre, shvi.log : le menu passe
    // encore, sur un autre fil, de 6 a 16 fois par seconde au lieu de 40, et son horloge a lui (steady_clock, ici `ms`) continue.
    bool echap = false, autreEcran = false, arret = false;  // un ecran du jeu est ouvert, et ce n'est pas Echap ; le temps du jeu est arrete
    bool prise = false, reel = false;                       // par qui : la poignee de cet ecran ; le jeu lui-meme, qui enregistre ou charge
    int permis = 0, evitees = 0, ordresArretes = 0, scriptAvant = 0;
    std::uint32_t permisA = 0, arretA = 0, horloge = 5000;  // horloge : GET_GAME_TIMER
    bool sansMarche = false, sansGaz = false;               // le menu a retire ces commandes au joueur pendant cette image
    std::set<std::uint32_t> tenues;                         // celles que le noyau retient lui-meme, entre deux passages du menu (HNH_COMMANDES)
    float elan = -1;                                        // la pedale lui est rendue : la voiture repart de la vitesse qu'elle avait, a 8 m/s2, pas d'un coup
    bool Permis(int niveau) const { return permis >= niveau && ms - permisA < 3000; }  // la garde du noyau (hnh_pause.h) : elle s'oublie seule
    void Echap(bool ouvre, bool autre = false) {
        if (ouvre == echap) return;
        echap = ouvre, autreEcran = ouvre && autre;
        prise = ouvre && !Permis(autre ? 2 : 1);
        evitees += ouvre && !prise;
        LeTemps();
    }
    void Arreter(bool oui) { reel = oui, LeTemps(); }  // un vrai arret, que la garde ne change pas : le jeu sauvegarde, ou charge
    void LeTemps() {
        const bool oui = prise || reel;
        if (oui == arret) return;
        if (oui) arret = true, arretA = ms, scriptAvant = script;
        else arret = false, script = scriptAvant;
    }
    void Geler(std::uint32_t dt) {  // rien ne bouge : ce qui devait arriver arrivera d'autant plus tard
        script = kScriptSansDroit;
        sansPassage = passage == Passage::kTrous && ms - arretA < 250;
        Retarder(dt);
    }
    void Retarder(std::uint32_t dt) {
        for (std::uint32_t* q : {&changeA, &histoireJusqua}) if (*q) *q += dt;
        for (Tache& t : taches) if (!t.finie) t.pretA += dt;
        for (auto& [id, e] : etres)
            for (std::uint32_t* q : {&e.sortA, &e.lanceA, &e.entreA, &e.rendueA, &e.assisA, &e.arracheA, &e.neeA, &e.feuA, &e.brasA}) if (*q) *q += dt;
        for (auto& [id, e] : etres) {  // et ce que « vie » y a ajoute : la transparence, la chute, les gestes en cours
            for (std::uint32_t* q : {&e.alphaA, &e.heurteA}) if (*q) *q += dt;
            for (Action& a : e.actions) if (static_cast<std::int32_t>(a.jusqua - (ms - dt)) > 0) a.jusqua += dt;
        }
    }
    // Le ralenti (hnh_ralenti.h) : la roue des armes pose 0,1 a l'echelle du temps (0x2259160). Les images, les scripts et le reseau gardent leur cadence, mais
    // tout ce qui vit dans ce monde avance dix fois moins vite, en gardant la vitesse qu'il annonce, jusqu'a ce qu'elle se ferme.
    float echelle = 1, resteLent = 0;
    bool ralentiRefuse = false;
    void RoueDesArmes(bool ouvre) { echelle = ouvre && !Permis(2) ? 0.1f : 1.0f, ralentiRefuse |= ouvre && Permis(2); }
    std::uint32_t Lentement(std::uint32_t dt) {
        resteLent += static_cast<float>(dt) * echelle;
        const auto la = static_cast<std::uint32_t>(resteLent);
        resteLent -= static_cast<float>(la);
        return Retarder(dt - la), la;
    }
    // Un ordre donne a un monde arrete n'y fait rien : il attend, avec tous les autres, et ils partent d'un coup a la reprise.
    void OrdreArrete() {
        if (!arret) return;
        ++ordresArretes;
        if (ms - arretA > 400 && ordresArretes < 100000) ordresArretes += 100000, Faute("des ordres s'empilent dans un monde arrete");
    }

    int ANous(bool voitures) const {  // ce que le mode en ligne a fait naitre, et n'a ni efface ni rendu au jeu
        int n = 0;
        for (const auto& [id, e] : etres) n += e.aNous && !e.rendue && e.voiture == voitures;
        return n;
    }
    int Voitures(std::uint64_t modele) const {
        int n = 0;
        for (const auto& [id, e] : etres) n += e.voiture && e.modele == modele;
        return n;
    }
    int EnCours(bool voitures) const {
        int n = 0;
        for (const Tache& t : taches) n += !t.finie && t.voiture == voitures;
        return n;
    }
    // Une copie qui bouge rencontre-t-elle quelqu'un a pied pendant cette image ? Moi, ou la copie d'un ami. Ecarte par le menu a l'image d'avant : non.
    void Percuter(std::uint64_t id, const Etre& v, std::uint32_t image, float s) {
        const float n = ve::Long(v.vit);
        if (!v.aNous || v.mort || n < 1 || DuJeu(Assis(id, ve::kVolant))) return;
        const float large = MesuresDe(v.modele).large, longue = MesuresDe(v.modele).longue;
        for (const auto& [qui, p] : etres) {
            if (p.voiture || p.dans || p.mort || (qui != moi && !p.aNous)) continue;
            const V3 d = ve::Moins(p.pos, ve::Plus(v.pos, ve::Fois(v.vit, s)));
            if (std::fabs(d.z) > 2 || std::fabs(std::cos(v.cap) * d.x + std::sin(v.cap) * d.y) > large + 0.3f || std::fabs(std::cos(v.cap) * d.y - std::sin(v.cap) * d.x) > longue + 0.3f) continue;
            const auto f = ecartes.find({qui, id});
            percutes += f == ecartes.end() || f->second != image;
        }
    }
    // Le temps passe : les creations arrivent, chacun avance. Une seconde de jeu est trente fois plus courte, comme dans GTA.
    void Avance(std::uint32_t dt) {
        const std::uint32_t avant = ms, image = ms;
        ms += dt;
        LeTemps();  // une poignee rendue pendant l'image d'avant : le minuteur du jeu ne la recompte qu'ici (0x22264D0)
        if (arret) return Geler(dt);
        if (echelle < 1) dt = Lentement(dt);
        if (pasAuPlus && dt > pasAuPlus) Retarder(dt - pasAuPlus), dt = pasAuPlus;
        horloge += dt;
        Passer();
        const float s = static_cast<float>(dt) / 1000.0f;
        heure = std::fmod(heure + 30.0f * s, 86400.0f);
        for (Tache& t : taches)
            if (!t.finie && static_cast<std::int32_t>(ms - t.pretA) >= 0) {  // au pire : meme ce que plus personne ne tient finit par naitre
                if (t.refusee) { t.mots[2] = 5ull << 16, t.finie = true; continue; }  // 1.16.1 : finie, et personne
                const std::uint64_t id = Naitre(suivant++, t.voiture, t.modele, t.pos, t.cap);
                etres[id].aNous = true;
                etres[id].createur = t.createur;
                if (!t.voiture) etres[id].tombe = true, etres[id].base = std::fabs(t.pos.z - 30) < 4 ? 30 : t.pos.z - (t.pieds ? 1 : 0);
                if (transparence && !t.voiture) etres[id].alpha = 0, etres[id].alphaA = ms + transparence;
                if (jeunesse && t.voiture)
                    for (const auto& [qui, e] : etres) if (!e.voiture && !e.dans && !e.mort && ve::Long(ve::Moins(e.pos, t.pos)) < 1.6f) ++prudences["nait sur quelqu'un"];
                etres[id].neeA = ms ? ms : 1;
                t.mots[5] = id;
                t.mots[6] = sorte;
                if (etatApres) t.etatA = ms + etatApres; else t.mots[2] = 5ull << 16;
                t.finie = true;
            } else if (t.etatA && static_cast<std::int32_t>(ms - t.etatA) >= 0) t.mots[2] = 5ull << 16, t.etatA = 0;
        // Une voiture liberee par le menu reste active tant que quelqu'un
        // y est assis. Le monde de test range ensuite les copies liberees vides.
        for (auto it=etres.begin();it!=etres.end();) {  // un personnage rendu s'en va aussi
            const auto& e=it->second;
            if (!e.voiture && e.aNous && e.rendue && ms-e.rendueA>=rangement) {
                if (const auto v=etres.find(e.dans); e.dans && v!=etres.end() && v->second.aNous && !v->second.rendue) Faute("un personnage rendu au jeu reste dans une voiture partagee : il partirait avec");
                it=etres.erase(it);
            } else if (e.voiture && e.aNous && e.rendue && ms-e.rendueA>=800u &&
                std::none_of(etres.begin(),etres.end(),[&](const auto& entree) { return entree.second.dans==it->first; })) it=etres.erase(it);
            else ++it;
        }
        Arracher();
        if (severe) severe(*this, dt);
        for (auto& [id, e] : etres)
            if (e.voiture) {
                if (dur) { RoulerDur(*this, id, e, avant, s); continue; }
                if (sourde && !DuJeu(Assis(id, ve::kVolant)) && ve::Long(ve::Moins(e.pos, Moi().pos)) > 30) e.vit = {};
                if (ms - e.lanceA > 300 && !DuJeu(Assis(id, ve::kVolant))) e.lacet = 0, e.vit = ve::Fois(e.vit, std::max(0.0f, 1.0f - 2.0f * s));  // personne ne la pousse : elle s'arrete
                e.cap += e.lacet * s;
                if (e.feuA && static_cast<std::int32_t>(ms - e.feuA) >= 0) Exploser(id);
                if (const float n = ve::Long(e.vit); n > 8 && !Moi().dans) {  // assez vite pour blesser : passe-t-elle sur lui pendant cette image ?
                    const V3 d = ve::Moins(Moi().pos, e.pos);
                    const float devant = ve::Scalaire(d, e.vit) / n;
                    renverses += devant > 0 && devant < n * s + 1 && ve::Long(ve::Moins(d, ve::Fois(e.vit, devant / n))) < 1.2f;
                }
                if (renverser) Renverser(id, e, avant, s);
                if (e.modele == kHelicoptere && !DuJeu(Assis(id, ve::kVolant))) e.vit.z -= 9.8f * s;
                Percuter(id, e, avant, s);
                AvantDeRouler(*this, id, e, avant, s);
                e.pos = ve::Plus(e.pos, ve::Fois(e.vit, s));
                Flotter(*this, e, s);
                if (e.modele == kHelicoptere && e.pos.z < 30) e.pos.z = 30, e.vit.z = std::max(0.0f, e.vit.z);  // le sol
            }
        for (auto& [id, e] : etres) {
            if (e.voiture) continue;
            if (dur) MarcherDur(*this, id, e, s);
            if (e.approche && e.entreA && static_cast<std::int32_t>(ms-e.entreA)>=0) {
                if (!e.mort && !pasAssis && etres.count(e.approche) && !Assis(e.approche,e.versSiege))
                    Monter(id,e.approche,e.versSiege);
                else { ++refusees; e.approche=0; e.entreA=0; }
            }
            if (e.alphaA && static_cast<std::int32_t>(ms - e.alphaA) >= 0) e.alpha = 255, e.alphaA = 0;
            if (rangement > 800 && e.rendue && !e.dans && !e.va && !e.mort)  // rendu au jeu, il redevient un passant : il se promene jusqu'a ce que le jeu le range
                e.va = true, e.allure = 1, e.cadence = 1, e.but = {e.pos.x + 12 * std::cos(static_cast<float>(id)), e.pos.y + 12 * std::sin(static_cast<float>(id)), e.pos.z};
            if (e.enLAir) {  // un saut : soixante centimetres de haut, puis le sol ou il etait
                const Action* a = e.dans || e.mort ? nullptr : e.EnTrain(kGSaut, ms);
                const float u = a ? static_cast<float>(ms - a->quand) / static_cast<float>(a->jusqua - a->quand) : 0;
                e.pos.z = e.dans ? e.pos.z : e.sol + (a && a->surPlace ? 1.6f : 2.4f) * u * (1 - u);  // sur place : 2,3 m/s au depart (VI:MP : 1,2 a 2,5)
                e.enLAir = a != nullptr;
            }
            if (e.dans && e.sortA && static_cast<std::int32_t>(ms - e.sortA) >= 0) Descendre(id);
            if (e.dans) {
                const Etre& v = etres[e.dans];
                e.pos = v.pos;
                e.vit = v.vit;
                e.cap = v.cap;
                e.nage = false;
                continue;
            }
            const V3 vitesseAvant = e.vit, etait = e.pos;
            if (id != moi) {
                e.vit = {};
                if (e.va && !e.mort) {
                    const V3 d{e.but.x - e.pos.x, e.but.y - e.pos.y, 0};
                    const float n = ve::Long(d), v = (e.allure >= 2.5f ? 7.0f : e.allure >= 1.5f ? 4.0f : 1.5f) * e.cadence * (freine ? std::clamp(0.25f + n * 0.15f, 0.25f, 1.0f) : 1.0f);
                    if (n < v * s + 0.05f) e.va = false;
                    else {
                        e.vit = ve::Fois(d, v / n);
                        e.cap = std::atan2(-d.x, d.y);
                    }
                }
                Marcher(id, e, vitesseAvant, image, s);
            }
            const float avant = e.pos.y;
            e.pos = ve::Plus(e.pos, ve::Fois(e.vit, s));
            if (bord != 0 && id != moi) AuBord(e, avant, s);
            Tomber(id, e, etait, s);
            if (mer != 0) DansLEau(*this, id, e, image, s);
        }
    }
};
Monde* g_m = nullptr;
bool LireTouche(int t) {  // la meme lecture que le menu (trainer::hnh::Enfoncee), sur le clavier de ce PC
#ifdef HNH_BANC_TOUCHES
    return g_m->appuis.Enfoncee(t, g_m->ms, [](int vk) { return g_m->touches.Lire(vk); });
#else
    return (g_m->touches.Lire(t) & 0x8000) != 0;
#endif
}
std::uint64_t g_nom = 0;
std::vector<std::uint64_t> g_cases;
alignas(16) std::uint64_t g_rendu[4];

using Fait = void (*)(Monde&, const std::uint64_t*, std::uint64_t*);
Etre* E(Monde& m, const std::uint64_t* a) { return m.Lui({a[0], a[1]}); }
V3 Vec(const std::uint64_t* a) { return {shvi_u2f(a[0]), shvi_u2f(a[0] >> 32), shvi_u2f(a[1])}; }
void Rend(std::uint64_t* r, const V3& v) { r[0] = shvi_f2u(v.x) | shvi_f2u(v.y) << 32; r[1] = shvi_f2u(v.z); }
void Rend(std::uint64_t* r, const Ref& v) { r[0] = v.lo; r[1] = v.hi; }
template <class T> T& A(const std::uint64_t* a) { return *reinterpret_cast<T*>(static_cast<std::uintptr_t>(a[0])); }
// Trop loin pour un ordre : ce que dit l'essai de la foule quand il imite lui-meme la simplification, comme le menu la lit dans la memoire du jeu ;
// sinon la distance, avec dix metres de marge au-dela des 80 pour ce qui bouge entre deux lectures.
bool TropLoin(Monde& m, const Etre& e, const std::uint64_t* a) {
    const auto simple = hnh_online::tables::Essai().simplifie;
    return simple ? simple({a[0], a[1]}) : ve::Long(ve::Moins(e.pos, m.Moi().pos)) > 90;
}
// 1.17, lu dans le programme (0x1e18e8e, puis 0x1e190ce) : poser une entite ecrit une « place d'avant » chez elle et chez chacun de ses occupants, sans regarder s'ils
// l'ont. Simplifie, un personnage est suppose l'avoir perdue ; HNH_BANC_PLACE=garde : il la garde. Les deux doivent passer.
bool PlacesGardees() { static const bool oui = [] { const char* v = std::getenv("HNH_BANC_PLACE"); return v && *v == 'g'; }(); return oui; }
bool SansPlace(Monde& m, const Etre& e, const std::uint64_t* a) {
    return !PlacesGardees() && !e.voiture && a[0] != Monde::moi && TropLoin(m, e, a);
}
bool PlacePerdue(Monde& m, const Etre& e, const std::uint64_t* a) {  // chez elle, ou chez l'un de ses occupants
    bool oui = SansPlace(m, e, a);
    for (const auto& [id, x] : m.etres) {
        if (!e.voiture || x.voiture || x.dans != a[0]) continue;
        const Ref r = m.De(id);
        const std::uint64_t b[2] = {r.lo, r.hi};
        oui = oui || SansPlace(m, x, b);
    }
    return oui;
}
// Combien sont assis dans cette voiture ; ou combien de ceux-la le jeu a simplifies.
int Dedans(Monde& m, std::uint64_t voiture, bool simplifies) {
    int n = 0;
    for (const auto& [id, e] : m.etres) {
        const Ref r = m.De(id);
        const std::uint64_t a[2] = {r.lo, r.hi};
        n += !e.voiture && e.dans == voiture && (!simplifies || (id != Monde::moi && TropLoin(m, e, a)));
    }
    return n;
}
// Un ordre a pied, ou un deplacement, donne a quelqu'un qui est en voiture : dans le vrai jeu, il en sort.
void APied(Monde& m, const std::uint64_t* a, const char* quoi) {
    Etre* e = E(m, a);
    // 1.16 : au-dela de 80 m le jeu simplifie ses personnages, un ordre peut l'arreter. Dix metres de marge pour ce qui bouge entre deux lectures.
    if (e && !e->voiture && a[0] != Monde::moi && hnh_online::ModeStable() && TropLoin(m, *e, a)) m.Faute(std::string(quoi) + " : cette copie est trop loin");
    if (e) e->vise = false;
    if (e && a[0] != Monde::moi) m.Interrompre(*e);
    if (!e || !e->dans) return;
    m.Faute(std::string(quoi) + (a[0] == Monde::moi ? " : le joueur est assis" : " : un autre joueur est assis"));
    e->dans = 0;
}
// 1.16 : asseoir quelqu'un, ou le prier de sortir. La meme limite.
Etre* Siege80(Monde& m, const std::uint64_t* a) {
    Etre* e = E(m, a);
    if (e && !e->voiture && a[0] != Monde::moi && hnh_online::ModeStable() && TropLoin(m, *e, a)) m.Faute("un ordre de siege a quelqu'un de simplifie : le vrai jeu s'arrete");
    return e;
}
#include "hnh_online_corps1170_jeu_tests.hpp"  // 1.17 : une personne a pied
#include "hnh_online_engins_jeu_tests.hpp"  // 1.17 : les deux-roues, les bateaux et l'eau
void Bouge(Monde& m, const std::uint64_t* a) {  // la voiture que je conduis, ou un taxi : personne ne la deplace a ma place
    if (Etre* e = E(m, a); e && e->voiture && m.DuJeu(m.Assis(a[0], ve::kVolant))) ++m.maVoiture;
}
float Allant(const Etre& e) { return e.dans || e.mort ? 0.0f : ve::Long(e.vit); }

// 1.16 : l'objet que quelqu'un tient en main, un peu devant lui. Son numero : celui de la personne, et ce bit.
constexpr std::uint64_t kEnMain = 1ull << 40;
Etre* Arme(Monde& m, const std::uint64_t* a) { return a[0] & kEnMain ? m.Lui({a[0] & ~kEnMain, a[1]}) : nullptr; }

constexpr std::uint32_t Commande(const char* nom) {  // une commande du joueur, comme les scripts la nomment : le joaat de « INPUT_... » en minuscules
    std::uint32_t h = 0;
    for (; *nom; ++nom) h += static_cast<std::uint8_t>(*nom >= 'A' && *nom <= 'Z' ? *nom + 32 : *nom), h += h << 10, h ^= h >> 6;
    h += h << 3, h ^= h >> 11, h += h << 15;
    return h;
}
#include "hnh_online_gestes_jeu_tests.hpp"  // 1.16.1 : les fonctions des gestes

// Ce qu'un essai ajoute au jeu imite, sans toucher aux autres : des fonctions a lui (elles passent devant), et ce qu'il regarde avant chaque appel.
std::unordered_map<std::uint64_t, Fait>& Ajouts() { static std::unordered_map<std::uint64_t, Fait> t; return t; }
std::vector<void (*)(Monde&, std::uint64_t, const std::uint64_t*)>& Avant() { static std::vector<void (*)(Monde&, std::uint64_t, const std::uint64_t*)> t; return t; }
const std::unordered_map<std::uint64_t, Fait>& Fonctions() {
    static const std::unordered_map<std::uint64_t, Fait> f = [] {
        std::unordered_map<std::uint64_t, Fait> t;
        const auto n = [&t](const char* nom, Fait q) { t[shvi::sdk::EngineHash(nom)] = q; };
        const Fait rien = [](Monde&, const std::uint64_t*, std::uint64_t*) {};
        // tout le monde
        n("DOES_ENTITY_EXIST", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { r[0] = Arme(m, a) || E(m, a) != nullptr; });
        n("IS_ENTITY_VISIBLE", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (auto* e=E(m,a)) r[0]=e->visible; });
        n("GET_ENTITY_ALPHA", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (auto* e=E(m,a)) r[0]=e->alpha; });
        n("SET_ENTITY_VISIBLE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            auto* e=E(m,a);
            if (!e) return;
            if (!e->voiture && a[0]!=Monde::moi && TropLoin(m,*e,a)) m.Faute("quelqu'un de simplifie est cache ou montre : le vrai jeu s'arrete");  // 0xb19f82
            // Une voiture passe l'ordre a tous ceux qui y sont assis (0xb19ee8) : un seul simplifie suffit.
            if (e->voiture && hnh_online::ModeStable() && Dedans(m,a[0],true)) m.Faute("une voiture est cachee ou montree avec quelqu'un de simplifie dedans : le vrai jeu s'arrete");
            e->visible=a[2]!=0;
        });
        n("SET_ENTITY_ALPHA", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (auto* e=E(m,a)) e->alpha=static_cast<std::uint32_t>(a[2]), e->alphaA=0; });
        n("RESET_ENTITY_ALPHA", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (auto* e=E(m,a)) e->alpha=255, e->alphaA=0; });
        n("GET_ENTITY_COORDS", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) Rend(r, e->pos); });
        n("GET_ENTITY_HEADING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = shvi_f2u(std::remainder(e->cap, 6.2831853f)); });
        n("GET_ENTITY_ROTATION", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) Rend(r, V3{0, 0, std::remainder(e->cap, 6.2831853f)}); });
        n("GET_ENTITY_FORWARD_VECTOR", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) Rend(r, V3{-std::sin(e->cap), std::cos(e->cap), 0}); });
        n("GET_ENTITY_SPEED_VECTOR", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) Rend(r, V3{e->vit.x, e->vit.y, e->vit.z + e->Monte(m.ms)}); });
        n("IS_ENTITY_IN_AIR", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = e->enLAir; });

        n("GET_ENTITY_MODEL", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = e->modele; });
        n("GET_ENTITY_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = static_cast<std::uint64_t>(e->sante); });
        n("GET_ENTITY_MAX_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = static_cast<std::uint64_t>(e->plein); });
        n("GET_ENTITY_CAN_BE_DAMAGED", [](Monde&, const std::uint64_t*, std::uint64_t* r) { r[0] = 1; });
        n("SET_ENTITY_INVINCIBLE", [](Monde& m, const std::uint64_t*, std::uint64_t*) { m.Faute("quelqu'un est rendu invincible"); });
        n("SET_ENTITY_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            Etre* e = E(m, a);
            if (!e) return;
            if (a[0] != Monde::moi && hnh_online::ModeStable() && TropLoin(m, *e, a)) m.Faute("sante ecrite a une copie trop loin");
            e->sante = std::clamp(static_cast<int>(a[2]), 0, e->plein);
            if (a[3]) e->par = a[3];
            m.blessures += a[0] == Monde::moi;
            if (!e->sante) { e->mort = true; e->va = false; }
        });
        n("SET_PED_MAX_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Etre* e = E(m, a)) e->plein = static_cast<int>(a[2]); });
        n("RESURRECT_PED", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Etre* e = E(m, a)) { e->mort = false; e->sante = 100; } });
        n("HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            Etre* e = E(m, a);
            if (e && hnh_online::ModeStable() && TropLoin(m, *e, a)) m.Faute("question sur une copie trop loin");
            if (e) r[0] = e->par && e->par == a[2];
        });
        n("CLEAR_ENTITY_LAST_DAMAGE_ENTITY", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Etre* e = E(m, a)) e->par = 0; });
        n("SET_ENTITY_COORDS_NO_OFFSET", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            if (PoserQuelquun(m, a)) return;  // 1.17
            APied(m, a, "deplace");
            Bouge(m, a);
            if (a[0] == Monde::moi) m.Faute("le joueur est deplace");
            Etre* e = E(m, a);
            if (!e) return;
            // 1.17, lu dans le programme (1A3A9DF) : deplacee de plus de cinq metres d'un coup, une voiture donne un ordre a chacun de ses occupants, sans regarder s'il
            // est entier ; si l'un d'eux est simplifie, le jeu s'arrete. Par petits pas, rien : c'est ainsi qu'une copie est tenue a sa place. La mienne, jamais.
            const float saut = ve::Long(ve::Moins(Vec(a + 2), e->pos));
            if (e->voiture && m.Moi().dans == a[0]) m.Faute("la voiture ou je suis assis est posee");
            static const bool posees = [] { const char* v = std::getenv("HNH_COPIE_POSEE"); return !v || *v != '0'; }();
            if (e->voiture && hnh_online::ModeStable() && Dedans(m, a[0], false)) {
                if (!posees) m.Faute("une voiture occupee est deplacee d'un coup en mode stable");
                else if (saut > 5) m.Faute(Dedans(m, a[0], true) ? "une voiture est posee a plus de cinq metres avec quelqu'un de simplifie dedans : le vrai jeu s'arrete"
                                                                  : "une voiture occupee est posee a plus de cinq metres d'un coup");
            }
            if (hnh_online::ModeStable() && PlacePerdue(m, *e, a)) m.Faute("une place d'avant manque : le vrai jeu s'arrete");
            e->pos = Vec(a + 2), e->va = false;
        });
        n("SET_ENTITY_HEADING", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { Bouge(m, a); QuiConque(m, a, "tourne"); if (Etre* e = E(m, a)) e->cap = shvi_u2f(a[2]); });
        // Lu dans le programme du jeu (0x3C25EB6, 0x2080950, 0x4E44170) : tourner une voiture la remet a la vitesse du sol, donc a zero.
        n("SET_ENTITY_ROTATION", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { Bouge(m, a); if (Etre* e = E(m, a)) { e->cap = Vec(a + 2).z; if (e->voiture) e->vit = {}; } });
        n("SET_ENTITY_VELOCITY", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            Bouge(m, a);
            Etre* e = E(m, a);
            if (!e) return;
            if (PousserQuelquun(m, a, *e)) return;  // 1.17
            if (ve::Long(Vec(a + 2)) > 0.1f) m.TropJeune(*e, "est poussee");
            e->vit = Vec(a + 2), e->lanceA = m.ms;
            // Vu le 31/12 a 13:54:50 : la copie neuve etait poussee 47 ms avant que l'ami y soit assis.
            if (e->voiture && e->aNous && m.ms - e->neeA < 1400 && ve::Long(e->vit) > 0.5f && !m.Assis(a[0], ve::kVolant)) ++m.sansPilote;
            m.lancee = std::max(m.lancee, ve::Long(e->vit));
            if (ve::Long(e->vit) > kRoule * 1.3f + 9) m.Faute("une copie est lancee plus vite qu'aucune voiture ne roule");
        });
        n("SET_ENTITY_AS_MISSION_ENTITY", rien);
        // Lu dans le programme (0x11712A0, 0x3C35030) : le numero que le jeu donne au script du moment, zero s'il n'a aucun droit ; et la question que le jeu
        // se pose avant d'effacer. Un personnage rendu n'est plus a personne.
        n("GET_ID_OF_THIS_THREAD", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { r[0] = m.Droit() ? static_cast<std::uint64_t>(m.script) : 0; });
        n("DOES_ENTITY_BELONG_TO_THIS_SCRIPT", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = e->aNous && !e->rendue && m.Droit() && (!e->createur || e->createur == m.script); });  // sans createur : pose la par l'essai lui-meme
        n("HNH_SCRIPT_PEUT", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { r[0] = m.Droit(); });  // 1.16.1 : le script du moment peut creer, retirer, et tenir un repere
        n("VI_GET_SECONDARY_PLAYER_PED", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { Rend(r, m.etres.count(2) ? m.De(2) : Ref{}); });  // l'autre heros : le numero 2, quand un essai le pose
        n("HNH_SCRIPT_NUMERO", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { r[0] = static_cast<std::uint64_t>(m.script); });  // et lequel c'est
        n("IS_ENTITY_A_MISSION_ENTITY", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = e->aNous || e->mission; });
        n("IS_ENTITY_ON_SCREEN", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {  // devant lui, a moins de deux cents metres
            const Etre* e = E(m, a);
            if (!e || !m.ecran) return;
            const V3 d = ve::Moins(e->pos, m.Moi().pos);
            const float n = ve::Long(d);
            r[0] = n < 5 || (n < 200 && (-std::sin(m.Moi().cap) * d.x + std::cos(m.Moi().cap) * d.y) > n * 0.5f);
        });
        // les personnages
        n("IS_PED_IN_GROUP", rien);
        n("IS_PED_JACKING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = e->arracheA != 0; });
        n("GET_IS_TASK_ACTIVE", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = a[2] == 161 && e->arracheA; });
        n("PLAYER_PED_ID", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { Rend(r, m.De(Monde::moi)); });
        n("GET_PLAYER_INDEX", rien);
        n("IS_PLAYER_FREE_AIMING", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { r[0] = m.vise; });
        n("IS_PLAYER_TARGETTING_ANYTHING", rien);

        for (const char* q : {"SET_PED_CAN_RAGDOLL", "SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT"})
            n(q, [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (a[0] == Monde::moi || a[2]) m.Faute("une copie peut tomber, ou le joueur ne le peut plus"); });
        n("SET_ENTITY_ONLY_DAMAGED_BY_PLAYER", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            if (a[0] == Monde::moi) m.Faute("le joueur est protege");
            if (Etre* e = E(m, a)) e->protege = a[2] != 0;
        });
        n("_TOGGLE_PLAYER_PED_FLINCH", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            Etre* e = E(m, a);
            if (!e || e->mort || e->dans) return m.Faute("un sursaut pour quelqu'un d'assis, de mort ou d'absent");
            ++m.sursauts;
        });
        n("SET_IK_TARGET", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {  // cases : qui 0-1, partie 2, vers qui 3-4, os 5, ou 6-7, options 8, aller 9, retour 10
            Etre* e = E(m, a);
            if (!e || e->mort || e->dans || e->voiture || a[0] == Monde::moi) return m.Faute("un bras tendu pour le joueur, ou quelqu'un d'assis, de mort ou d'absent");
            if ((a[2] != 3 && a[2] != 4) || a[3] || a[4] || static_cast<std::int32_t>(a[5]) != -1 || a[8] || a[9] > 500 || a[10] > 500) m.Faute("un bras tendu autrement que prevu");
            const Etre& j = m.etres[Monde::moi];
            if (ve::Long(ve::Moins(e->pos, j.pos)) > 80) m.Faute("un bras tendu trop loin : le jeu a simplifie ce personnage");
            const V3 d = ve::Moins(Vec(a + 6), e->pos);
            if (!(std::hypot(d.x, d.y) < 0.65f) || !(std::fabs(d.z - 0.45f) < 0.01f) || !(-std::sin(e->cap) * d.x + std::cos(e->cap) * d.y > 0.25f)) m.Faute("une main hors de portee, ou dans le dos");
            if (!e->brasA || m.ms - e->brasA > 60 || e->bras != a[2]) ++m.gestes, m.gauches += a[2] == 3, m.Faire(*e, kGPoing, 60);
            e->brasA = m.ms, e->bras = a[2];
        });
        n("IS_PED_DEAD_OR_DYING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = e->mort; });
        n("IS_PED_WALKING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = Allant(*e) > 0.2f && Allant(*e) < 2.5f; });
        n("IS_PED_RUNNING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = Allant(*e) >= 2.5f && Allant(*e) < 5.5f; });
        n("IS_PED_SPRINTING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = Allant(*e) >= 5.5f; });
        for (const char* q : {"IS_PED_SWIMMING", "IS_PED_GETTING_INTO_A_VEHICLE", "IS_PED_JUMPING_OUT_OF_VEHICLE",
                              "SET_BLOCKING_OF_NON_TEMPORARY_EVENTS", "SET_PED_KEEP_TASK", "GET_PED_RELATIONSHIP_GROUP_HASH", "SET_PED_RELATIONSHIP_GROUP_HASH"})
            n(q, rien);
        // 1.16.1 : ce banc repondait toujours non a ces questions. Un saut, un coup, une chute n'y arrivaient donc jamais, et rien ne pouvait dire qu'on ne les voyait pas.
        // Un saut sur place n'en est pas un pour cette fonction. Mesure en jeu par VI:MP, meme version : « a standing jump has IS_PED_JUMPING false and rises at
        // 1.2 to 2.5 m/s ». Seules sa montee et IS_ENTITY_IN_AIR le disent : la 1.16.0 ne l'envoyait donc jamais (le joueur : « on voit pas quand on saute surplace »).
        n("IS_PED_JUMPING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (const Etre* e = E(m, a)) if (const Action* s = e->EnTrain(kGSaut, m.ms)) r[0] = !s->surPlace; });
        n("IS_PED_FALLING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (const Etre* e = E(m, a)) r[0] = e->EnTrain(kGChute, m.ms) != nullptr; });
        n("IS_PED_IN_MELEE_COMBAT", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (const Etre* e = E(m, a)) r[0] = e->EnTrain(kGPoing, m.ms) || e->EnTrain(kGPied, m.ms); });
        n("IS_PED_RELOADING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (const Etre* e = E(m, a)) r[0] = e->EnTrain(kGRecharge, m.ms) != nullptr; });
        n("HNH_GIVE_ITEM", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (!UneArme(a[2])) m.Faute("une arme que le jeu n'a pas est donnee"); });
        n("IS_WEAPON_VALID", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { r[0] = UneArme(a[0]); });
        n("IS_PED_SHOOTING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = e->tire; });
        n("GET_CURRENT_PED_WEAPON", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            Etre* e = E(m, a);
            if (e) A<std::uint32_t>(a + 2) = e->arme;
            r[0] = e != nullptr;
        });
        n("SET_CURRENT_PED_WEAPON", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            if (!UneArme(a[2])) m.Faute("une arme que le jeu n'a pas est prise en main");
            if (Etre* e = E(m, a)) e->arme = static_cast<std::uint32_t>(a[2]);
        });
        n("HAS_PED_GOT_WEAPON", [](Monde&, const std::uint64_t*, std::uint64_t* r) { r[0] = 1; });
        n("DELETE_PED", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            const Ref r = A<Ref>(a);
            const Etre* e = m.Lui(r);
            if (!e || e->voiture) return;
            if (!e->aNous) return m.Faute("un personnage du jeu est efface");
            for (const auto& [n, id] : m.amis) if (id == r.lo) m.Faute("un personnage est efface avant son repere");
            const auto simple = hnh_online::tables::Essai().simplifie;
            if (simple && simple(r)) return m.Faute("un personnage simplifie est efface : le vrai jeu ne fait rien, et il reste la");
            m.Effacer(r.lo);
        });
        n("SET_PED_AS_NO_LONGER_NEEDED", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            const Ref r = A<Ref>(a);
            Etre* e = m.Lui(r);
            if (!e || e->voiture) return;
            if (!e->aNous) return m.Faute("un personnage du jeu lui est rendu");
            for (const auto& [n, id] : m.amis) if (id == r.lo) m.Faute("un personnage est rendu avant son repere");
            e->rendue = true;
            e->rendueA = m.ms;
        });
        n("TASK_GO_TO_COORD_ANY_MEANS", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            APied(m, a, "marche");
            if (Etre* e = E(m, a)) { e->va = true; e->but = Vec(a + 2); e->allure = shvi_u2f(a[4]); }
        });
        n("TASK_GO_TO_COORD_WHILE_AIMING_AT_COORD", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            if (hnh_online::ModeStable() && !pa::Montre(1)) m.Faute("ordre de visee sur une copie en mode stable");
            APied(m, a, "marche en visant");
            Etre* e = E(m, a);
            if (!e) return;
            if (e->arme != kPistolet || e->mort || a[0] == Monde::moi || a[8] || a[10] || a[11]) m.Faute("ordre de visee mal fait, a un mort, ou sans arme a feu");
            e->vise = true, e->pointe = Vec(a + 4), ++e->visees;
            m.Faire(*e, kGVise, 3000);
            e->allure = shvi_u2f(a[6]);  // zero : il tient la pose sur place, tourne vers le point
            e->va = e->allure > 0, e->but = Vec(a + 2);
            if (!e->va) e->cap = std::atan2(e->pos.x - e->pointe.x, e->pointe.y - e->pos.y);
        });
        n("TASK_STAND_STILL", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { APied(m, a, "arret"); if (Etre* e = E(m, a)) e->va = false; });
        n("TASK_TURN_PED_TO_FACE_COORD", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            APied(m, a, "demi-tour");
            if (Etre* e = E(m, a)) {
                const V3 d = ve::Moins(Vec(a + 2), e->pos);
                e->va = false;
                if (m.inertie && a[0] != Monde::moi) { e->versCap = std::atan2(-d.x, d.y), e->seTourne = true; return; }  // 1.17
                e->cap = std::atan2(-d.x, d.y);
            }
        });
        n("TASK_JUMP", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { APied(m, a, "saut"); if (Etre* e = E(m, a)) m.Faire(*e, kGSaut, 700); });
        n("SET_PED_MOVE_RATE_OVERRIDE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Etre* e = E(m, a)) e->cadence = shvi_u2f(a[2]); });
        n("SET_PED_DESIRED_MOVE_BLEND_RATIO", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Etre* e = E(m, a)) e->allure = shvi_u2f(a[2]); });
        n("CLEAR_PED_TASKS_IMMEDIATELY", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            Etre* e = E(m, a);
            if (e && a[0] == Monde::moi && e->arracheA) {  // le seul geste du joueur que le menu coupe : il quittait sa place pour arracher un ami
                e->arracheA = 0, e->dans = 0, e->siege = ve::kAucunSiege;
                return;
            }
            if (a[0] == Monde::moi) m.Faute("les gestes du joueur sont coupes");
            if (!e) return;
            e->va = false;
            e->sortA = 0;
            if (a[2]) e->dans = 0, e->siege = ve::kAucunSiege;  // lu dans le programme (0x1c97b40) : hors de sa voiture seulement si ce mot est vrai
        });
        // les modeles
        n("IS_MODEL_VALID", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { r[0] = Quoi(a[0]) != Sorte::kRien; });
        n("IS_MODEL_A_PED", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { r[0] = Quoi(a[0]) == Sorte::kPersonnage; });
        n("IS_MODEL_A_VEHICLE", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { r[0] = Quoi(a[0]) == Sorte::kVoiture; });
        n("_0x535078529427C5E3", [](Monde&, const std::uint64_t*, std::uint64_t* r) { r[0] = 0; });                            // un avion ?
        n("_0x6241EB3F464A92E9", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { r[0] = a[0] == kHelicoptere; });       // un helicoptere ?
        n("REQUEST_MODEL", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            if (Quoi(a[0]) == Sorte::kRien) m.Faute("un modele que le jeu n'a pas est demande");
            if (m.passage == Passage::kTrous && !m.Droit()) return m.Faute("un modele est demande sans droit : refuse, et perdu");
            ++m.modeles;
            m.charges.emplace(a[0], m.ms);
        });
        n("HAS_MODEL_LOADED", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { const auto it = m.charges.find(a[0]); r[0] = it != m.charges.end() && m.ms - it->second >= 60 && Quoi(a[0]) != Sorte::kRien; });
        n("SET_MODEL_AS_NO_LONGER_NEEDED", [](Monde& m, const std::uint64_t*, std::uint64_t*) { --m.modeles; });
        // les voitures
        n("GET_GAME_TIMER", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { r[0] = m.horloge; });
        n("HNH_SANS_PAUSE", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {  // le noyau de la 1.16.1 : 0 rien, 1 Echap et sa carte, 2 aussi les autres ecrans
            if (a[0] > 2) m.Faute("HNH_SANS_PAUSE : un niveau qui n'existe pas");
            m.permis = static_cast<int>(a[0]), m.permisA = m.ms;
            if (m.prise && m.Permis(m.autreEcran ? 2 : 1)) m.prise = false, ++m.evitees;  // l'ecran etait deja ouvert : le noyau lui fait rendre sa poignee (0x59A31D0)
            r[0] = static_cast<std::uint64_t>(m.evitees);
        });
        n("HNH_COMMANDES", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            const auto liste = reinterpret_cast<const std::uint32_t*>(a[0]);
            m.tenues = {liste, liste + a[1]}, r[0] = a[1];
        });
        n("HNH_PAUSE_ETAT", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { r[0] = (m.arret ? 1 : 0) | (m.echap && !m.prise && m.Permis(1) ? (m.autreEcran ? 16 : 8) : 0) | (m.echelle < 1 ? 32 : 0) | (std::exchange(m.ralentiRefuse, false) ? 64 : 0); });
        n("DISABLE_CONTROL_ACTION", [](Monde& m,const std::uint64_t* a,std::uint64_t*) {
            if (m.echap && !m.arret && !a[0] && !a[2]) {  // un ecran du jeu est ouvert et le monde tourne : le joueur n'y touche plus
                m.sansMarche |= a[1] == Commande("INPUT_MOVE_UD");
                m.sansGaz |= a[1] == Commande("INPUT_VEH_CAR_ACCELERATE");
                return;
            }
            if (a[0] || a[1]!=0xCEFD9220u || a[2] || m.Moi().dans) m.Faute("le menu a bloque autre chose que l'entree a pied");
            ++m.gardes;
        });
        n("IS_CONTROL_JUST_PRESSED", [](Monde& m,const std::uint64_t* a,std::uint64_t* r) {
            r[0]=(a[1]==ve::kActionMonter && std::exchange(m.manette,false));
        });
        n("GET_VEHICLE_PED_IS_ENTERING", [](Monde& m,const std::uint64_t* a,std::uint64_t* r) {
            if (const auto* e=E(m,a)) Rend(r,m.De(e->approche));
        });
        n("CLEAR_PED_TASKS", [](Monde& m,const std::uint64_t* a,std::uint64_t*) {
            if (auto* e=Siege80(m,a)) {
                if (!e->approche || e->dans) return m.Faute("annulation hors entree");
                ++m.annulations; e->approche=0; e->entreA=0;
            }
        });
        n("TASK_ENTER_VEHICLE", [](Monde& m,const std::uint64_t* a,std::uint64_t*) {
            Etre *e=Siege80(m,a), *v=E(m,a+2);
            const int s=static_cast<int>(a[5]);
            if (!e || !v || e->mort || v->mort || !v->voiture || e->dans || e->approche ||
                s<0 || s>=v->places || m.Assis(a[2],s) || a[4]<1000 || a[7]!=0 || shvi_u2f(a[6])!=1.0f)
                return m.Faute("ordre de montee invalide ou relance");
            if (a[0]==Monde::moi) ++m.animeMoi; else ++m.animeAutres;
            e->va=false; e->approche=a[2]; e->versSiege=s; e->entreA=m.ms+m.dureePorte;
        });
        n("GET_VEHICLE_PED_IS_USING", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) Rend(r, m.De(e->dans)); });
        n("GET_PED_IN_VEHICLE_SEAT", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            const Etre* e = E(m, a);
            if (!e) return;
            if (static_cast<int>(a[2]) < ve::kVolant || static_cast<int>(a[2]) >= e->places) return m.Faute("un siege que cette voiture n'a pas est lu");
            Rend(r, m.De(m.Assis(a[0], static_cast<int>(a[2]))));
        });
        n("GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = e->modele == kDeux ? 3u : static_cast<std::uint64_t>(e->places); });
        n("GET_VEHICLE_MODEL_NUMBER_OF_SEATS", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { if (Quoi(a[0]) == Sorte::kVoiture) r[0] = static_cast<std::uint64_t>(Places(a[0]) + 1); });
        n("GET_MODEL_DIMENSIONS", [](Monde&, const std::uint64_t* a, std::uint64_t*) {
            if (Quoi(a[0]) != Sorte::kVoiture) return;
            const float large = MesuresDe(a[0]).large, longue = MesuresDe(a[0]).longue;
            float *bas = &A<float>(a + 1), *haut = &A<float>(a + 2);
            bas[0] = -large, bas[1] = -longue, bas[2] = -0.6f;
            haut[0] = large, haut[1] = longue, haut[2] = 0.9f;
        });
        n("SET_VEHICLE_EXCLUSIVE_DRIVER", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            Etre* v = E(m, a);
            if (!v || !v->voiture || a[4]) return m.Faute("conducteur exclusif d'autre chose qu'une voiture");
            const Etre* qui = a[2] || a[3] ? E(m, a + 2) : nullptr;
            if ((a[2] || a[3]) && (!qui || qui->voiture || !qui->aNous)) return m.Faute("un conducteur exclusif qui n'est pas la copie d'un joueur");
            v->exclusif = a[2];
            m.exclusifs += a[2] != 0;
        });
        n("ACTIVATE_PHYSICS", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (E(m, a)) ++m.reveils; });
        n("SET_ENTITY_LOAD_COLLISION_FLAG", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Etre* e = E(m, a)) e->chargee = a[2] != 0; });
        n("SET_PED_INTO_VEHICLE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            Etre *e = Siege80(m, a), *v = E(m, a + 2);
            if (!e || !v || !v->voiture) return;
            if (e->mort) return m.Faute("un mort est assis");
            if (e->va) m.Faute("assis avec sa marche en cours");
            // lu (0x4c03030) : le siege est pris, ou cette voiture ne l'a pas ; le jeu ne fait rien
            if (const std::uint64_t la = m.Assis(a[2], static_cast<int>(a[4])); m.pasAssis || (la && la != a[0]) || static_cast<int>(a[4]) >= v->places) { ++m.refusees; return; }
            ++m.assises;
            m.TropJeune(*v, "recoit une copie assise");
            m.Monter(a[0], a[2], static_cast<int>(a[4]));
        });
        n("TASK_LEAVE_ANY_VEHICLE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Etre* e = Siege80(m, a); e && e->dans) { if (e->mort) m.Faute("un mort recoit l'ordre de sortir"); else e->saute = (a[3] & 4096u) != 0, e->sortA = m.ms + 600; } });
        n("IS_ENTITY_DEAD", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = e->mort; });
        n("GET_VEHICLE_ENGINE_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = shvi_f2u(e->moteur); });
        n("GET_VEHICLE_BODY_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { if (Etre* e = E(m, a)) r[0] = shvi_f2u(e->caisse); });
        n("SET_VEHICLE_ENGINE_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            Etre* e = E(m, a);
            if (!e) return;
            e->moteur = shvi_u2f(a[2]);
            e->feuA = e->moteur > 0.05f ? 0 : m.ms + 3000;
        });
        n("SET_VEHICLE_BODY_HEALTH", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Etre* e = E(m, a)) e->caisse = shvi_u2f(a[2]); });
        n("GET_VEHICLE_ESTIMATED_MAX_SPEED", [](Monde&, const std::uint64_t*, std::uint64_t* r) { r[0] = shvi_f2u(kRoule); });
        for (const char* q : {"SET_VEHICLE_ENGINE_ON", "SET_VEHICLE_STEER_BIAS"}) n(q, rien);
        n("SET_ENTITY_NO_COLLISION_ENTITY", [](Monde& m,const std::uint64_t* a,std::uint64_t*) {
            Etre *p=E(m,a), *v=E(m,a+2);
            if (!p || !v || p==v || !v->voiture || a[4]!=1 || (p->voiture && (p->mort || v->mort)))
                return m.Faute("filtre de contact persistant ou invalide");
            if (p->voiture) ++m.contactsAutos;
            ++m.contactsFiltres;
            m.ecartes[{a[0], a[2]}] = m.ms;
        });
        n("EXPLODE_VEHICLE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (E(m, a)) m.Exploser(a[0]); });
        n("DELETE_VEHICLE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            const Ref r = A<Ref>(a);
            const Etre* e = m.Lui(r);
            if (!e || !e->voiture) return;
            if (!e->aNous) return m.Faute("une voiture du jeu est effacee");
            if (hnh_online::ModeStable() && Dedans(m,r.lo,false)) m.Faute("une voiture est effacee avec quelqu'un dedans : personne n'a lu ce que fait le vrai jeu");
            if (m.Moi().dans == r.lo) m.Faute("la voiture est effacee sous le joueur");
            if (m.ms - e->neeA < 3000) m.Faute("une voiture est effacee trop jeune : le jeu la garde pour toujours");
            m.Effacer(r.lo);
        });
        n("SET_VEHICLE_AS_NO_LONGER_NEEDED", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            Etre* e = m.Lui(A<Ref>(a));
            if (!e) return;
            if (e->exclusif || e->chargee) m.Faute("une voiture est rendue avec son conducteur exclusif ou son sol charge");
            if (e->aNous && m.ms - e->neeA < 3000) m.Faute("une voiture est rendue trop jeune : le jeu la garde pour toujours");
            e->rendue=true; e->rendueA=m.ms;
        });
        // la camera, les tirs, le ciel
        n("GET_GAMEPLAY_CAM_COORD", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { Rend(r, m.Moi().pos); });
        n("GET_GAMEPLAY_CAM_ROT", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { Rend(r, V3{0, 0, m.Moi().cap}); });
        n("SHOOT_SINGLE_BULLET_BETWEEN_COORDS_IGNORE_ENTITY", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            ++m.balles;
            m.balleDe = Vec(a), m.balleVers = Vec(a + 2), m.balleSauf = a[12];
            Etre* tireur = (a[12] & kEnMain) ? m.Lui({a[12] & ~kEnMain, a[13]}) : nullptr;  // celui qui a l'air de tirer : celui dont l'arme est nommee, sinon la copie la plus proche
            if (!tireur) {
                float pres = 3;
                for (auto& x : m.etres) if (const float d = ve::Long(ve::Moins(x.second.pos, m.balleDe)); x.first != Monde::moi && !x.second.voiture && x.second.aNous && d < pres) pres = d, tireur = &x.second;
            }
            if (tireur) m.Faire(*tireur, kGTir, 80);
            if (a[4]) m.Faute("une balle montree blesse");
            if (a[6] != kPistolet) m.Faute("une roquette montree explose pour de vrai");
            // Vu en jeu par VI:MP : une balle dont le proprietaire ou l'entite ignoree est une copie est jetee ; sans degat annonce, elle blesse quand meme.
            const Etre* sauf = (a[12] & kEnMain) ? nullptr : m.Lui({a[12], a[13]});
            if (a[7] || a[8] || a[14] || a[15] || !a[5] || !a[9] || a[11] || (sauf && !sauf->voiture)) m.Faute("une balle montree que le jeu jette");
            const V3 d = ve::Moins(m.balleVers, m.balleDe), lui = ve::Moins(m.Moi().pos, m.balleDe);
            const float n2 = std::max(0.01f, d.x * d.x + d.y * d.y), u = std::max(0.0f, (lui.x * d.x + lui.y * d.y) / n2);
            if (std::hypot(lui.x - d.x * u, lui.y - d.y * u) < 0.45f && std::fabs(lui.z - d.z * u) < 1.2f) m.Faute("une balle montree traverse le joueur");
        });
        n("IS_WEAPON_A_GUN", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { r[0] = a[0] == kPistolet; });
        n("GET_CURRENT_PED_WEAPON_ENTITY_INDEX", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            if (Etre* e = E(m, a); e && !e->dans && e->arme != kPoing) Rend(r, m.De(a[0] | kEnMain));
        });
        n("GET_ENTITY_BONE_INDEX_BY_NAME", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) { r[0] = Arme(m, a) && a[2] == 0x614C6A44u ? 7u : ~0ull; });
        n("GET_WORLD_POSITION_OF_ENTITY_BONE", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            if (Etre* e = Arme(m, a); e && a[2] == 7) Rend(r, V3{e->pos.x - std::sin(e->cap) * 0.6f, e->pos.y + std::cos(e->cap) * 0.6f, e->pos.z + 0.6f});
        });
        n("GET_WEAPONTYPE_GROUP", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { r[0] = a[0] == kPistolet ? 0x18D5FA97u : a[0] == kRoquettes ? 0xA27A4F9Fu : 0xA00FC1E4u; });
        n("GET_CURR_WEATHER_STATE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { for (int k : {0, 1}) A<std::uint32_t>(a + k) = m.temps; });
        n("SET_WEATHER_TYPE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            if (!UnCiel(a[0])) m.Faute("un ciel que le jeu n'a pas est demande");
            m.temps = static_cast<std::uint32_t>(a[0]);
        });
        n("CLEAR_OVERRIDE_WEATHER", [](Monde& m, const std::uint64_t*, std::uint64_t*) { m.temps = m.leSien; });
        n("CLEAR_WEATHER_TYPE_PERSIST", rien);
        n("GET_CLOCK_HOURS", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { r[0] = static_cast<std::uint64_t>(m.heure) / 3600; });
        n("GET_CLOCK_MINUTES", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { r[0] = static_cast<std::uint64_t>(m.heure) / 60 % 60; });
        n("GET_CLOCK_SECONDS", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { r[0] = static_cast<std::uint64_t>(m.heure) % 60; });
        // la carte et la police
        n("BLIP_ADD_FOR_COORDS", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            if (a[0] != 0x1857A152u && a[0] != 0x811F9939u) m.Faute("un repere d'un style que le jeu n'a pas");
            const bool ami = a[0] == 0x811F9939u;
            if (ami ? m.amis.size() >= 3 : m.Lieux() >= 8) m.Faute("trop de reperes sur la carte");
            m.reperes.insert(++m.repere);
            if (ami) m.amis[m.repere] = 0;
            r[0] = m.repere;
        });
        n("BLIP_ADD_FOR_ENTITY", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            if (!m.Lui(Ref{a[1], a[2]}) || a[1] == Monde::moi) return m.Faute("un repere sur personne, ou sur moi");
            for (const auto& [n, id] : m.amis) if (id == a[1]) m.Faute("deux reperes sur le meme personnage");
            if (m.amis.size() >= 3) m.Faute("trop de reperes sur la carte");
            m.reperes.insert(++m.repere);
            m.amis[m.repere] = a[1];
            r[0] = m.repere;
        });
        for (const char* k : {"BLIP_ADD_MODIFIER", "_0xDDBB343E2839E45E", "GET_BLIP_FROM_ENTITY"}) n(k, rien);
        n("SET_BLIP_COORDS", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {  // 1.16.1 : rend vrai s'il est encore la, sous n'importe quel script (0x44EF2D0)
            const auto k = static_cast<std::uint32_t>(a[0]);
            const auto it = m.amis.find(k);
            r[0] = it != m.amis.end() && !it->second;
            // Le jeu l'a retire avec son script ou un chargement : le menu l'apprend ici, une fois. L'ancien moteur, lui, le demandait avant.
            const bool permis = r[0] || (it == m.amis.end() && m.passage != Passage::kAlterne && k && k <= m.repere && m.finis.insert(k).second);
            if (!permis) m.Faute("repere de joueur perime, ou deja porte");
        });
        n("HNH_BLIP_CAP", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {  // 1.16.1, hnh_reperes.h : tourne un repere pose ; sans effet s'il n'est plus la
            if (const float cap = shvi_u2f(a[1]); !(cap >= 0 && cap < 360)) m.Faute("un cap que le jeu ne range pas");
            if (const auto it = m.amis.find(static_cast<std::uint32_t>(a[0])); it != m.amis.end() && it->second) m.Faute("un repere porte est tourne");
            r[0] = 1;
        });
        n("DOES_BLIP_EXIST", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            const auto k = static_cast<std::uint32_t>(a[0]);
            if (const auto it = m.amis.find(k); it != m.amis.end() && it->second && !m.etres.count(it->second)) m.reperes.erase(k), m.amis.erase(it);  // parti avec lui
            r[0] = m.reperes.count(k);
        });
        n("REMOVE_BLIP", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
            m.amis.erase(static_cast<std::uint32_t>(A<std::uint64_t>(a)));
            m.finis.insert(static_cast<std::uint32_t>(A<std::uint64_t>(a)));
            if (!m.reperes.erase(static_cast<std::uint32_t>(A<std::uint64_t>(a)))) m.Faute("un repere retire deux fois");
            A<std::uint64_t>(a) = 0;
        });
        n("IS_WAYPOINT_ACTIVE", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { r[0] = m.pointe; });
        n("_GET_WAYPOINT_COORDS", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { Rend(r, m.point); });
        n("GET_PLAYER_WANTED_LEVEL", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { r[0] = static_cast<std::uint64_t>(m.etoiles); });
        n("CLEAR_PLAYER_WANTED_LEVEL", [](Monde& m, const std::uint64_t*, std::uint64_t*) { m.etoiles = 0; });
        n("VI_RAISE_PLAYER_WANTED_LEVEL", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { m.etoiles = std::max(m.etoiles, static_cast<int>(a[2])); });  // elle ne descend jamais
        n("SET_CLOCK_TIME", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { m.heure = static_cast<float>(a[0] * 3600 + a[1] * 60 + a[2]); });
        FonctionsDesGestes(t);
        FonctionsDesEngins(t);
        return t;
    }();
    return f;
}

// 1.16.1 : ce que le script du moment change a un appel (voir Passage). Vrai : c'est regle, la fonction n'a rien fait de plus.
bool SelonLeScript(Monde& m, std::uint64_t fonction, std::uint64_t* a) {
    using shvi::sdk::EngineHash;
    if (m.coupees.count(fonction)) return true;  // coupee : elle rend zero
    static const std::map<std::uint64_t, const char*> reperes = [] {
        std::map<std::uint64_t, const char*> t;
        for (const char* n : {"BLIP_ADD_FOR_COORDS", "BLIP_ADD_FOR_ENTITY", "REMOVE_BLIP", "DOES_BLIP_EXIST"}) t[EngineHash(n)] = n;
        return t;
    }();
    static const std::set<std::uint64_t> effacer{EngineHash("DELETE_PED"), EngineHash("DELETE_VEHICLE"), EngineHash("DELETE_ENTITY")},
        rendre{EngineHash("SET_PED_AS_NO_LONGER_NEEDED"), EngineHash("SET_VEHICLE_AS_NO_LONGER_NEEDED"), EngineHash("SET_ENTITY_AS_NO_LONGER_NEEDED")};
    static const std::uint64_t modele = EngineHash("SET_MODEL_AS_NO_LONGER_NEEDED"), reprendre = EngineHash("SET_ENTITY_AS_MISSION_ENTITY");
    // hnh_passage.h, Possede : pendant un secours, le noyau de la 1.16.1 n'appelle pas ces fonctions-la.
    if (m.passage == Passage::kTrous && !m.Droit() && (reperes.count(fonction) || effacer.count(fonction) || rendre.count(fonction) || fonction == modele || fonction == reprendre)) return ++m.retenues, true;
    if (const auto it = reperes.find(fonction); it != reperes.end() && !m.Droit()) return m.Couper(fonction, it->second), true;
    if (fonction == modele && !m.Droit()) return ++m.modelesPerdus, true;
    // Lu dans le programme (gta6_profile.cpp, HasCoopPedRemovalContext) : reprendre quelqu'un a un autre script lit le proprietaire de celui qui le demande.
    if (fonction == reprendre) {
        if (!m.Droit()) return m.Couper(fonction, "SET_ENTITY_AS_MISSION_ENTITY"), true;
        if (Etre* e = E(m, a); e && a[3]) e->createur = m.script, e->rendue = false;  // meme rendu au jeu, il redevient a nous
        return false;
    }
    if (!effacer.count(fonction) && !rendre.count(fonction)) return false;
    Ref& r = A<Ref>(a);
    const Etre* e = m.Lui(r);
    if (!e || !e->createur || (e->createur == m.script && !e->rendue)) return false;
    ++m.retraitsPerdus;  // il reste la, visible. DELETE_... vide la poignee quand meme (0x1A232E0, 0x1D291E0) ; rendre ne la vide que si le jeu a accepte (0x1556AA0)
    if (effacer.count(fonction)) r = {};
    return true;
}

// 1.16.1 : ce qui est un ordre, ou change quelque chose. Lire est toujours permis, meme quand le monde est arrete.
const std::set<std::uint64_t>& Ordres() {
    static const std::set<std::uint64_t> t = [] {
        std::set<std::uint64_t> s;
        for (const char* n : {"SET_ENTITY_VISIBLE", "SET_ENTITY_ALPHA", "RESET_ENTITY_ALPHA", "SET_ENTITY_HEALTH", "SET_PED_MAX_HEALTH", "RESURRECT_PED", "SET_ENTITY_COORDS_NO_OFFSET", "SET_ENTITY_HEADING",
                              "SET_ENTITY_ROTATION", "SET_ENTITY_VELOCITY", "SET_ENTITY_AS_MISSION_ENTITY", "SET_PED_INTO_VEHICLE", "SET_CURRENT_PED_WEAPON", "HNH_GIVE_ITEM", "SET_IK_TARGET",
                              "SET_PED_DESIRED_MOVE_BLEND_RATIO", "SET_PED_MOVE_RATE_OVERRIDE", "TASK_ENTER_VEHICLE", "TASK_GO_TO_COORD_ANY_MEANS", "TASK_GO_TO_COORD_WHILE_AIMING_AT_COORD",
                              "TASK_JUMP", "TASK_LEAVE_ANY_VEHICLE", "TASK_STAND_STILL", "TASK_TURN_PED_TO_FACE_COORD", "CLEAR_PED_TASKS", "CLEAR_PED_TASKS_IMMEDIATELY", "DELETE_PED", "DELETE_VEHICLE",
                              "DELETE_ENTITY", "SET_PED_AS_NO_LONGER_NEEDED", "SET_VEHICLE_AS_NO_LONGER_NEEDED", "SET_ENTITY_AS_NO_LONGER_NEEDED", "EXPLODE_VEHICLE", "REQUEST_MODEL",
                              "BLIP_ADD_FOR_COORDS", "BLIP_ADD_FOR_ENTITY", "REMOVE_BLIP", "SHOOT_SINGLE_BULLET_BETWEEN_COORDS_IGNORE_ENTITY"}) s.insert(shvi::sdk::EngineHash(n));
        return s;
    }();
    return t;
}

shvi_api Interface() {
    shvi_api a{};
    a.size = sizeof(a);
    a.abi_major = SHVI_ABI_MAJOR;
    a.abi_minor = SHVI_ABI_MINOR;
    a.log = [](const char* l) { g_m->journal.emplace_back(l); };
    a.native_init = [](std::uint64_t h) { g_nom = h; g_cases.clear(); };
    a.native_push64 = [](std::uint64_t v) { g_cases.push_back(v); };
    a.native_call = []() -> std::uint64_t* {
        std::memset(g_rendu, 0, sizeof(g_rendu));
        ++g_m->appels;
        if (g_m->compter) ++g_m->parNom[g_nom];
        g_cases.resize(24);
        if (g_m->arret && Ordres().count(g_nom)) g_m->OrdreArrete();
        for (const auto regarde : Avant()) regarde(*g_m, g_nom, g_cases.data());
        if (SelonLeScript(*g_m, g_nom, g_cases.data())) return g_rendu;
        if (const auto x = Ajouts().find(g_nom); x != Ajouts().end()) return x->second(*g_m, g_cases.data(), g_rendu), g_rendu;
        const auto it = Fonctions().find(g_nom);
        if (it == Fonctions().end()) g_m->Faute("une fonction que personne n'a prevue");
        else it->second(*g_m, g_cases.data(), g_rendu);
        return g_rendu;
    };
    a.native_exists = [](std::uint64_t h) {
        if (g_m->passage == Passage::kAlterne && (h == shvi::sdk::EngineHash("HNH_SANS_PAUSE") || h == shvi::sdk::EngineHash("HNH_PAUSE_ETAT"))) return 0;  // ni la garde de la pause
        if (g_m->coupees.count(h)) return 0;  // Invoker::HasMapped : une fonction coupee n'existe plus
        if (g_m->passage == Passage::kAlterne && (h == shvi::sdk::EngineHash("HNH_SCRIPT_PEUT") || h == shvi::sdk::EngineHash("HNH_SCRIPT_NUMERO"))) return 0;  // le moteur de la 1.16.0 ne les a pas
        if (h == shvi::sdk::EngineHash("HNH_SCRIPT_PEUT") && g_m->passage == Passage::kAlterne) return 0;  // le moteur de la 1.16.0 ne l'a pas
        if (h == shvi::sdk::EngineHash("HNH_BLIP_CAP") && g_m->passage == Passage::kAlterne) return 0;  // ni celle-ci
        return (Fonctions().count(h) || Ajouts().count(h)) && h != g_m->absente && !g_m->absentes.count(h) ? 1 : 0;
    };
    a.script_wait = [](std::uint32_t) {};
    a.world_get_all = [](std::uint32_t sorte, shvi_entity_ref* la, int max) {
        int n = 0;
        for (const auto& [id, e] : g_m->etres)
            if (e.voiture == (sorte == SHVI_ENTITY_VEHICLE)) {
                if (n < max) la[n] = g_m->De(id);
                ++n;
            }
        return n;
    };
    a.script_function_call = [](std::uint32_t programme, std::uint32_t ou, const std::uint64_t* c, std::uint32_t n, std::uint64_t* rendu, std::uint32_t) -> int {
        ++g_m->appels;
        g_m->OrdreArrete();
        if (programme != 0x48391B87u || n != 13 || (ou != 0x18247u && ou != 0xFFFFFF01u)) {
            g_m->Faute("une fonction de script inconnue");
            return -1;
        }
        if (Quoi(c[0]) != (ou == 0x18247u ? Sorte::kPersonnage : Sorte::kVoiture)) {
            g_m->Faute(ou == 0x18247u ? "un personnage nait d'un modele qui n'en est pas un : le jeu s'arrete" : "une voiture nait d'un modele qui n'en est pas une : le jeu s'arrete");
            return -1;
        }
        if (g_m->passage == Passage::kTrous && !g_m->Droit()) return ++g_m->retenues, SHVI_E_NOT_READY;  // le noyau de la 1.16.1 ne demande meme pas
        if (g_m->refuse > 0) return --g_m->refuse, -1;
        Tache& t = g_m->taches.emplace_back();
        t.voiture = ou == 0xFFFFFF01u;
        t.modele = c[0];
        t.pos = Vec(c + (t.voiture ? 4 : 1));
        t.pieds = !t.voiture && (c[10] & 0xFF);
        if (t.pieds) t.pos.z += 1;  // 1.17 : lu a 0x4bed6ff et 0x4bed743. L'ami et le passant naissaient un metre trop haut
        // Mesure par VI:MP : une voiture demandee a moins de trois metres de quelqu'un ne finit jamais de naitre.
        if (t.voiture) for (const auto& [id, e] : g_m->etres)
            if (!e.voiture && !e.dans && ve::Long(ve::Moins(e.pos, t.pos)) < 3) { g_m->Faute("une voiture est demandee a moins de trois metres de quelqu'un"); break; }
        t.cap = shvi_u2f(c[t.voiture ? 6 : 3]);
        t.pretA = g_m->ms + g_m->creation;
        t.createur = g_m->script;
        if (!g_m->Droit()) {  // 1.16.1 : l'appel et l'epingle reussissent, puis la tache finit sans personne (redemandee 193 ms plus tard, dont 100 d'attente du menu)
            ++g_m->creationsRefusees;
            t.refusee = true;
            t.pretA = g_m->ms + 60;
            g_m->histoireJusqua = g_m->ms + 3000;
        }
        rendu[0] = reinterpret_cast<std::uintptr_t>(t.mots);
        return SHVI_OK;
    };
    a.script_object_pin = [](std::uint64_t objet, std::uint64_t* epingle) -> int {
        for (std::size_t k = 0; k < g_m->taches.size(); ++k)
            if (reinterpret_cast<std::uintptr_t>(g_m->taches[k].mots) == objet) {
                g_m->taches[k].tenue = true;
                ++g_m->epingles;
                *epingle = k + 1;
                return SHVI_OK;
            }
        g_m->Faute("on epingle ce qui n'est pas une tache");
        return -1;
    };
    a.script_object_unpin = [](std::uint64_t epingle) -> int {
        if (!epingle || epingle > g_m->taches.size() || !g_m->taches[epingle - 1].tenue) {
            g_m->Faute("une epingle retiree deux fois");
            return -1;
        }
        g_m->taches[epingle - 1].tenue = false;
        --g_m->epingles;
        return SHVI_OK;
    };
    return a;
}

#include "hnh_online_dur_quatre_tests.hpp"  // 1.17 : le jeu aussi dur que le vrai

// ================================================================== la fausse bibliotheque du reseau : les regles du noyau, 40 ms de trajet
// L'hote relaie et verifie. Les etats arrivent parfois dans le desordre, ou pas du tout ; les evenements arrivent toujours, une fois, dans l'ordre.
template <class T> struct Dit { std::uint32_t quand = 0; T quoi{}; };
struct Siege { std::uint32_t vehicule = 0; int siege = 0; };
struct Voiture { std::deque<Dit<HnhVehicule>> dits; std::uint32_t maj = 0, repos = 0, dite = 0; };
struct Proprio { int place = 0, epoque = 0; };      // 1.17 : qui decide d'une voiture (partage.rs) ; personne n'en a rien dit : l'hote
struct Poste {
    bool ouvert = false, coupe = false, connu = false;  // connu : l'hote m'a donne ma place
    int chef = 0;  // 1.17 : la place de l'hote, vue de ce PC
    std::uint32_t phase = HNH_COUPE, presents = 0, fois = 0, jetonsA = 0, degatsA = 0;
    std::array<Siege, kPcs> assis{};
    std::array<std::deque<Dit<HnhEtat>>, kPcs> etats;
    std::map<std::uint32_t, Voiture> voitures;
    std::map<std::uint32_t, Proprio> proprio;
    std::map<std::uint32_t, Dit<HnhVehicule>> miennes;
    std::deque<HnhEvenement> file;
    std::string raison;  // ce que dit `statut` ; quitter l'efface, comme le vrai
    double jetons = 400, degats = 2000;
};
// 1.17 : l'hote est un role, il change de mains et les places restent. `p[0]`, ecrit tel quel : le poste de l'hote du moment ; `p[k]` : celui de la place k.
struct Postes : std::array<Poste, kPcs> {
    int chef = 0;
    Poste& operator[](int&& k) { return data()[k ? k : chef]; }
    template <class T> Poste& operator[](const T& k) { return data()[static_cast<std::size_t>(k)]; }
    const Poste& operator[](int&& k) const { return data()[k ? k : chef]; }
    template <class T> const Poste& operator[](const T& k) const { return data()[static_cast<std::size_t>(k)]; }
};
struct Cable {
    std::array<std::uint32_t, kPcs> trajet{};                                     // 1.17 : l'aller de chaque PC a l'hote ; 0 : kTrajet
    std::uint32_t Trajet(int k) const { return trajet[static_cast<std::size_t>(k)] ? trajet[static_cast<std::size_t>(k)] : kTrajet; }
    std::uint32_t kTrajet = 40, gigue = 12;                                       // un aller, et ce qui s'y ajoute au hasard ; un essai peut les changer
    std::uint32_t ms = 1000;                                                      // l'heure vraie, que personne ne lit
    std::array<std::uint32_t, kPcs> decalage{50000, 123456789, 0xFFFFFFFFu - 30000, 77};  // l'horloge de chaque PC ; celle du troisieme repasse par zero
    Postes p;
    std::multimap<std::uint32_t, std::function<void()>> route;
    std::array<HnhEvenement, 3> monde{};                                          // derniers meteo, heure et mission : redits a qui arrive
    std::map<std::int32_t, int> refus;                                            // chaque refus d'un evenement, par nombre
    std::map<std::uint32_t, int> passes;                                          // chaque evenement accepte par l'hote, par sorte
    std::uint32_t hasard = 1, perte = 2;                                          // sur cent messages, combien se perdent
    int mauvais = 0;                                                              // etats hors bornes
    std::uint32_t renvoi = 0;                                                     // 1.16.1 : sur cent evenements, combien doivent etre renvoyes
    std::array<std::uint32_t, 2 * kPcs> dernier{};
    // Un evenement perdu est renvoye, et ceux d'apres l'attendent : en retard, jamais perdu, jamais double, jamais dans le desordre.
    std::uint32_t Fiable(int lien) {
        std::uint32_t quand = ms + (renvoi && De(100) < renvoi ? 120 + De(180) : 0), &d = dernier[static_cast<std::size_t>(lien)];
        if (static_cast<std::int32_t>(d - quand) > 0) quand = d;
        d = quand;
        return quand - ms;
    }


    std::uint32_t De(std::uint32_t n) { hasard = hasard * 1664525u + 1013904223u; return (hasard >> 8) % n; }
    void Dans(std::uint32_t delai, std::function<void()> f) { route.emplace(ms + delai, std::move(f)); }
    // Vers un PC ; le message se perd si sa liaison a change entre-temps.
    template <class F> void Vers(int k, F f, std::uint32_t retard = 0) {
        const std::uint32_t fois = p[k].fois;
        Dans(Trajet(k) + retard, [this, k, fois, f] { if (p[k].ouvert && !p[k].coupe && p[k].fois == fois) f(p[k]); });
    }
    void Avance() {
        ++ms;
        while (!route.empty() && route.begin()->first <= ms) {
            const auto f = std::move(route.begin()->second);
            route.erase(route.begin());
            f();
        }
        if (ms % 50 == 0 && p[0].connu) Reposer();
    }

    static bool La(const Poste& q, std::uint32_t k) { return k < HNH_JOUEURS && (q.presents >> k & 1u); }
    static HnhEvenement Mouvement(std::uint32_t sorte, std::uint32_t k) { HnhEvenement e{}; e.sorte = sorte; e.de = e.numero = k; e.vers = kTous; return e; }
    // Le mot d'un siege, relu ici avec les regles de sieges.rs, pas avec celles du menu.
    struct Mot { bool bon = false, reponse = false, accorde = false; int siege = 0; std::uint32_t joueur = 0; };
    static Mot Lire(std::uint64_t b) {
        Mot m{false, (b >> 24 & 1) != 0, (b >> 25 & 1) != 0, static_cast<int>(b & 0xFF) - 128, static_cast<std::uint32_t>(b >> 8 & 0xFF)};
        m.bon = b >> 26 == 0 && (m.siege == -100 || (m.siege >= -1 && m.siege < 15)) && m.joueur < HNH_JOUEURS && (b >> 16 & 0xFF) < 16;
        return m;
    }
    static int Conducteur(const Poste& q, std::uint32_t numero) {
        for (int k = 0; k < kPcs; ++k) if (q.assis[k].vehicule == numero && q.assis[k].siege == -1) return k;
        return -1;
    }
    // Le conducteur ; vide, le dernier ; parti, ou son jeu n'en dit plus rien, l'hote. L'hote seul le decide, et tous l'apprennent dans l'ordre.
    static bool AuDernier() { const char* v = std::getenv("HNH_PROPRIETAIRE"); return !v || *v != '0'; }  // 0 : vide, elle est a l'hote, comme en 1.16.1
    static std::uint32_t Autorite(const Poste& q, std::uint32_t numero) { const auto i = q.proprio.find(numero); return static_cast<std::uint32_t>(i == q.proprio.end() ? q.chef : i->second.place); }
    static void Apprendre(Poste& q, std::uint32_t numero, const Proprio& dit) {
        Proprio& a = q.proprio[numero];
        if (dit.epoque > a.epoque) a = dit, q.miennes.erase(numero);
    }
    void Confier(std::uint32_t numero, int place) {
        Poste& h = p[0];
        Proprio& a = h.proprio[numero];
        if (a.place == place) return;
        a = {place, a.epoque + 1};
        h.miennes.erase(numero);
        if (const auto f = h.voitures.find(numero); f != h.voitures.end()) f->second.dite = ms;
        for (int j = 0; j < kPcs; ++j) if (j != p.chef && La(h, static_cast<std::uint32_t>(j))) Vers(j, [numero, a](Poste& q) { Apprendre(q, numero, a); }, Fiable(j));
    }
    void Volants(const std::array<Siege, kPcs>& avant) {  // changement_de_volant
        const std::array<Siege, kPcs>* const tables[] = {&avant, &p[0].assis};
        for (const auto* t : tables) for (const Siege& s : *t) if (s.vehicule && s.siege == -1) {
            if (const int c = Conducteur(p[0], s.vehicule); c >= 0) Confier(s.vehicule, c); else if (!AuDernier()) Confier(s.vehicule, p.chef);
        }
    }
    static void Asseoir(Poste& q, const HnhEvenement& e) {
        const Mot m = Lire(e.b);
        if (e.sorte == HNH_EV_DESCENDRE && e.vers == kTous) {  // comme noyau.rs : une sortie tardive ne libere pas la place accordee depuis
            Siege& s = q.assis[e.de];
            if (m.bon && m.joueur == e.de && (!e.numero || e.numero == s.vehicule) && (m.siege == -100 || (m.siege == s.siege && e.numero))) s = {};
            return;
        }
        if (e.sorte != HNH_EV_MONTER || static_cast<int>(e.de) != q.chef || !e.numero || e.numero > HNH_VEHICULES || !m.bon || !m.reponse || !m.accorde || m.siege < -1 || !La(q, m.joueur)) return;
        for (Siege& s : q.assis) if (s.vehicule == e.numero && s.siege == m.siege) s = {};
        q.assis[m.joueur] = {e.numero, m.siege};
    }

    // ---- arrivees et departs
    static void Presents(Poste& q, int moi, std::uint32_t presents) {
        for (std::uint32_t k = 0; k < HNH_JOUEURS; ++k) {
            if (static_cast<int>(k) == moi || (q.presents >> k & 1u) == (presents >> k & 1u)) continue;
            q.etats[k].clear();
            if (La(q, k)) q.assis[k] = {};
            q.presents ^= 1u << k;
            q.file.push_back(Mouvement(La(q, k) ? HNH_EV_ARRIVEE : HNH_EV_DEPART, k));
        }
    }
    void DirePresents(int sauf) {
        for (int k = 0; k < kPcs; ++k)
            if (k != p.chef && k != sauf && La(p[0], static_cast<std::uint32_t>(k))) Vers(k, [k, presents = p[0].presents](Poste& q) { Presents(q, k, presents); });
    }
    void Arrivee(int k, Siege garde = {}) {
        if (!p[0].connu) return;
        if (La(p[0], static_cast<std::uint32_t>(k))) Depart(k);
        Poste& h = p[0];
        h.presents |= 1u << k;
        h.etats[static_cast<std::size_t>(k)].clear();
        h.assis[static_cast<std::size_t>(k)] = garde;
        h.file.push_back(Mouvement(HNH_EV_ARRIVEE, static_cast<std::uint32_t>(k)));
        Vers(k, [k, presents = h.presents, assis = h.assis, dits = monde, proprio = h.proprio, chef = p.chef](Poste& q) {
            q.proprio = proprio;
            q.connu = true;
            q.chef = chef;
            q.phase = HNH_DEDANS;
            q.presents = 1u << k;
            q.assis = assis;
            q.file.push_back(Mouvement(HNH_EV_ARRIVEE, static_cast<std::uint32_t>(k)));  // moi : ce que mon jeu savait ne vaut plus rien
            Presents(q, k, presents);
            for (const HnhEvenement& e : dits) if (e.sorte) q.file.push_back(e);
        });
        DirePresents(k);
    }
    void Depart(int k) {
        Poste& h = p[0];
        if (!La(h, static_cast<std::uint32_t>(k))) return;
        h.presents &= ~(1u << k);
        h.etats[static_cast<std::size_t>(k)].clear();
        const auto avant = h.assis;
        h.assis[static_cast<std::size_t>(k)] = {};
        Volants(avant);
        for (const auto& [n, a] : std::map<std::uint32_t, Proprio>(h.proprio)) if (a.place == k) Confier(n, p.chef);  // ses voitures restent la : l'hote les reprend
        h.file.push_back(Mouvement(HNH_EV_DEPART, static_cast<std::uint32_t>(k)));
        DirePresents(k);
    }
    // Une coupure longue : l'hote l'oublie, son PC garde la partie ouverte, puis il est relie de nouveau.
    void Couper(int k, std::uint32_t duree) {
        p[k].coupe = true;
        Dans(4000, [this, k] { Depart(k); });
        Dans(4000, [this, k] { Poste& q = p[k]; Presents(q, k, 1u << k); q.connu = false; q.phase = HNH_REJOINT; q.voitures.clear(); q.assis = {}; });
        Dans(duree, [this, k] { p[k].coupe = false; ++p[k].fois; Arrivee(k); });
    }

    // « Passer la main » (salon.rs, changer_d_hote) : l'invite k devient l'hote d'une image a l'autre. Il etait a la place k, il est a la place 0, dans une
    // table neuve ; il n'est pas sorti de la partie, et aucun evenement ne le lui dit. Les autres, l'ancien hote compris, entrent chez lui.
    void Relever(int k) {
        std::swap(decalage[0], decalage[static_cast<std::size_t>(k)]);
        monde = {};
        for (int j = 0; j < kPcs; ++j) {
            const bool la = p[j].ouvert;
            const std::uint32_t fois = p[j].fois + 1;
            p[j] = Poste{};
            p[j].fois = fois;
            p[j].ouvert = la;
            if (la) p[j].phase = j ? HNH_REJOINT : HNH_HOTE;
            if (la && j) Dans(250 + 90 * static_cast<std::uint32_t>(j), [this, j, fois] { if (p[j].ouvert && p[j].fois == fois) Arrivee(j); });
        }
        p[0].connu = true;
        p[0].presents = 1;
    }

    // 1.17 : la partie passe chez k, et personne ne change de place (« serveur » : prendre_la_suite, suivre). Le nouvel hote garde sa table : voitures,
    // sieges, ciel. Les autres se relient a lui l'un apres l'autre ; d'ici la, leur bibliotheque dit « rejoint ». `oubli` : son reseau a perdu les sieges.
    int suivant = -1;       // qui prend la suite quand l'hote s'en va ; -1 : personne, et sa partie finit avec lui
    bool oubli = false;
    float lui[3] = {};      // ou est l'hote
    void Succeder(int k, std::uint32_t delai = 60) {
        const int ancien = p.chef;
        p.chef = k;
        Poste& h = p[k];
        ++h.fois;
        h.chef = k, h.connu = true, h.coupe = false, h.phase = HNH_HOTE, h.presents = 1u << k;
        if (oubli) h.assis = {};
        for (auto& [n, f] : h.voitures) if (!h.proprio.count(n)) h.proprio[n] = {ancien, 0};
        for (auto& [n, a] : h.proprio) if (!p[a.place].ouvert || (a.place == ancien && Conducteur(h, n) != ancien)) a = {k, a.epoque + 1};
        for (int j = 0; j < kPcs; ++j) {
            if (j == k) continue;
            if (!p[j].ouvert) { h.assis[static_cast<std::size_t>(j)] = {}; continue; }
            const std::uint32_t fois = ++p[j].fois;
            p[j].phase = HNH_REJOINT, p[j].connu = false, p[j].chef = k;
            Dans(delai + 45 * static_cast<std::uint32_t>(j), [this, j, fois] {
                if (!p[j].ouvert || p[j].fois != fois) return;
                const Siege garde = p[0].assis[static_cast<std::size_t>(j)];
                Arrivee(j, garde);
            });
        }
    }
    // Son jeu s'arrete net : rien n'est dit a personne. Les autres le croient la quatre secondes, puis leur liaison tombe.
    void Planter(int k) {
        const std::uint32_t fois = p[k].fois + 1;
        p[k] = Poste{};
        p[k].fois = fois;
        if (k != p.chef) return Dans(4000, [this, k] { Depart(k); });
        for (int j = 0; j < kPcs; ++j)
            if (j != k && p[j].ouvert) Dans(4000, [this, j, vu = p[j].fois] { if (p[j].fois == vu) p[j].connu = false, p[j].phase = HNH_REJOINT; });
    }
    // Quitter, quand la partie sait changer de mains.
    bool Partir(int k) {
        if (k != p.chef && !p.chef) return false;
        if (k == p.chef && (suivant < 0 || !p[suivant].ouvert)) return false;
        const std::uint32_t fois = p[k].fois + 1;
        p[k] = Poste{};
        p[k].fois = fois;
        if (k == p.chef) Succeder(suivant);
        else Dans(kTrajet, [this, k] { Depart(k); });
        return true;
    }

    // ---- ce que le jeu appelle
    std::int32_t Heberger(int k) {
        if (k) return -4;
        p.chef = 0;
        const std::uint32_t fois = p[0].fois + 1;
        p[0] = Poste{};
        p[0].fois = fois;
        p[0].ouvert = true;
        p[0].phase = HNH_OUVRE;
        Dans(200, [this] { p[0].connu = true; p[0].presents = 1; p[0].phase = HNH_HOTE; });
        return 0;
    }
    std::int32_t Rejoindre(int k, const std::string& code) {
        if (code != "HNH1-QUATRE") return p[k].raison = "Ce code est mal ecrit.", -2;
        const std::uint32_t fois = p[k].fois + 1;
        p[k] = Poste{};
        p[k].fois = fois;
        p[k].ouvert = true;
        p[k].phase = HNH_REJOINT;
        Dans(250, [this, k, fois] { if (p[k].ouvert && p[k].fois == fois) Arrivee(k); });
        return 0;
    }
    void Quitter(int k) {
        if (!p[k].ouvert || Partir(k)) return;
        const std::uint32_t fois = p[k].fois;
        p[k] = Poste{};
        p[k].fois = fois + 1;
        if (k) Dans(Trajet(k), [this, k] { Depart(k); });
        else for (int j = 1; j < kPcs; ++j) Vers(j, [](Poste& q) { q.phase = HNH_PERDU; q.raison = "L'hote a ferme la partie."; });
    }
    static bool Borne(const float* v, int n, float max) {
        for (int k = 0; k < n; ++k) if (!std::isfinite(v[k]) || std::fabs(v[k]) > max) return false;
        return true;
    }
    void EnvoyerEtat(int k, HnhEtat e) {
        Poste& m = p[k];
        if (!Borne(e.pos, 3, 50000) || !Borne(e.vitesse, 3, 500) || !Borne(&e.cap, 1, 100000) || !Borne(e.vise, 3, 50000) || e.sante > 1000 || e.armure > 1000 || e.siege < -1 || e.siege > 15) { ++mauvais; return; }
        if (!m.connu) return;
        if (k == p.chef) return std::memcpy(lui, e.pos, sizeof(lui)), Relayer(k, ms, e);
        if (m.coupe || De(100) < perte) return;  // deux sur cent se perdent, plus dans SeBattre
        Dans(Trajet(k) + De(gigue), [this, k, vu = ms, e, fois = m.fois] { if (p[k].fois == fois && La(p[0], static_cast<std::uint32_t>(k))) Relayer(k, vu, e); });
    }
    static bool Ranger(Poste& q, int de, std::uint32_t vu, const HnhEtat& e) {
        auto& d = q.etats[static_cast<std::size_t>(de)];
        if (!d.empty() && static_cast<std::int32_t>(vu - d.back().quand) <= 0) return false;  // arrive apres un plus neuf
        d.push_back({vu, e});
        if (d.size() > 40) d.pop_front();
        return true;
    }
    void Relayer(int de, std::uint32_t vu, HnhEtat e) {
        const Siege s = p[0].assis[static_cast<std::size_t>(de)];  // `vehicule` et `siege` viennent de la table de l'hote, jamais du jeu
        e.vehicule = s.vehicule;
        e.siege = s.siege;
        if (de != p.chef && !Ranger(p[0], de, vu, e)) return;
        for (int j = 0; j < kPcs; ++j)
            if (j != p.chef && j != de && La(p[0], static_cast<std::uint32_t>(j)) && De(100) >= perte) Vers(j, [de, vu, e](Poste& q) { if (La(q, static_cast<std::uint32_t>(de))) Ranger(q, de, vu, e); }, De(gigue));
    }
    // Comme lissage.rs : un peu en arriere, entre les deux etats qui encadrent cet instant. Apres le dernier : 250 ms de prolongation, puis
    // immobile, puis plus rien au bout d'une seconde. Une teleportation ne s'etale pas.
    std::uint32_t Retard(int k, std::uint32_t de) const { return k != p.chef && static_cast<int>(de) != p.chef ? 145 : 100; }  // d'un invite a un autre, deux trajets
    template <class T, class F> static bool Lisser(const std::deque<Dit<T>>& d, std::uint32_t quand, T* rendu, F&& entre, bool reste = false) {  // `reste` : une voiture ne disparait pas parce qu'on se tait
        if (d.empty()) return false;
        std::size_t k = d.size() - 1;
        while (k && static_cast<std::int32_t>(d[k].quand - quand) > 0) --k;
        *rendu = d[k].quoi;
        const std::int32_t depuis = static_cast<std::int32_t>(quand - d[k].quand);
        if (depuis <= 0) return true;  // il vient d'arriver : le plus ancien
        if (k + 1 < d.size()) {
            const T& b = d[k + 1].quoi;
            const auto duree = static_cast<float>(d[k + 1].quand - d[k].quand);
            if (duree > 1000) return reste;
            if (ve::Long(ve::Moins(ve::De(b.pos), ve::De(rendu->pos))) <= 10 + 0.2f * duree) entre(*rendu, b, static_cast<float>(depuis) / duree);
            return true;
        }
        if (depuis > 1000 && !reste) return false;
        for (int i = 0; i < 3; ++i) rendu->pos[i] += rendu->vitesse[i] * static_cast<float>(std::min(depuis, 250)) / 1000.0f;
        if (depuis > 250) {
            for (float& v : rendu->vitesse) v = 0;
            if constexpr (std::is_same_v<T, HnhVehicule>) for (float& v : rendu->rotation) v = 0;
        }
        return true;
    }
    static void Milieu(float* a, const float* b, int n, float t) { for (int k = 0; k < n; ++k) a[k] += (b[k] - a[k]) * t; }
    std::int32_t LireEtat(int k, std::uint32_t place, HnhEtat* e) {
        const Poste& m = p[k];
        if (!m.connu || static_cast<int>(place) == k || !La(m, place)) return 0;
        const std::uint32_t quand = ms - Retard(k, place);
        if (!Lisser<HnhEtat>(m.etats[place], quand, e, [](HnhEtat& a, const HnhEtat& b, float t) {
                Milieu(a.pos, b.pos, 3, t);
                Milieu(a.vitesse, b.vitesse, 3, t);
                a.cap += std::remainder(b.cap - a.cap, 360.0f) * t;
            })) return 0;
        e->temps_ms = quand + decalage[static_cast<std::size_t>(k)];  // a l'horloge de celui qui lit
        return 1;
    }
    void EnvoyerVehicule(int k, const HnhVehicule& v) {
        Poste& m = p[k];
        const float commandes[] = {v.volant, v.gaz, v.frein};
        const float norme = std::sqrt(v.orientation[0] * v.orientation[0] + v.orientation[1] * v.orientation[1] + v.orientation[2] * v.orientation[2] + v.orientation[3] * v.orientation[3]);
        if (!v.numero || !Borne(v.pos, 3, 50000) || !Borne(v.vitesse, 3, 500) || !Borne(v.rotation, 3, 200) || !Borne(commandes, 3, 1.001f) || !(norme >= 0.5f && norme <= 2.0f) || v.moteur > 1000 || v.caisse > 1000) { ++mauvais; return; }
        if (!m.connu) return;
        // Vide, et le jeu de son dernier conducteur n'en dit plus rien : celui de l'hote la decrit, elle est a lui (noyau.rs, poser_vehicule).
        if (const auto f = m.voitures.find(v.numero); k == p.chef && static_cast<int>(Autorite(m, v.numero)) != k && Conducteur(m, v.numero) < 0 && f != m.voitures.end() && ms - f->second.dite >= 1500) Confier(v.numero, k);
        if (Autorite(m, v.numero) != static_cast<std::uint32_t>(k)) return;
        m.miennes[v.numero] = {ms, v};
        if (k == p.chef) return Deposer(k, ms, v);
        HnhVehicule sienne = v;  // ce que j'en dis, je le garde : quand elle passe a un autre, elle part d'ou je l'ai laissee (garder_la_mienne)
        sienne.fait_foi = static_cast<std::uint32_t>(k);
        Ranger(m, ms, ms, sienne);
        if (m.coupe || De(100) < perte) return;
        Dans(Trajet(k) + De(gigue), [this, k, vu = ms, v, fois = m.fois] { if (p[k].fois == fois) Deposer(k, vu, v); });
    }
    static bool Ranger(Poste& q, std::uint32_t maintenant, std::uint32_t vu, const HnhVehicule& v) {
        if (!q.voitures.count(v.numero) && q.voitures.size() >= HNH_VEHICULES) return false;
        Voiture& f = q.voitures[v.numero];
        if (!f.dits.empty() && static_cast<std::int32_t>(vu - f.dits.back().quand) <= 0) return false;
        if (!f.dits.empty() && ((f.dits.back().quoi.drapeaux ^ v.drapeaux) & 16u)) f.dits.clear();  // detruite : rien ne se lisse entre avant et apres
        f.dits.push_back({vu, v});
        if (f.dits.size() > 40) f.dits.pop_front();
        f.maj = maintenant;
        f.repos = maintenant + (v.fait_foi ? 1500 : 300);
        return true;
    }
    void Deposer(int de, std::uint32_t vu, HnhVehicule v) {
        if (Autorite(p[0], v.numero) != static_cast<std::uint32_t>(de)) return;  // seul celui qui fait foi est ecoute
        v.fait_foi = static_cast<std::uint32_t>(de);
        if (!Ranger(p[0], ms, vu, v)) return;
        p[0].voitures[v.numero].dite = ms;
        DireLaVoiture(de, vu, v);
    }
    // Une pose d'une epoque passee ne vaut rien ; d'une plus neuve, elle apprend le changement a qui ne le sait pas encore.
    void DireLaVoiture(int sauf, std::uint32_t vu, const HnhVehicule& v) {
        for (int j = 0; j < kPcs; ++j)
            if (j != p.chef && j != sauf && La(p[0], static_cast<std::uint32_t>(j)) && De(100) >= perte)
                Vers(j, [this, vu, v, a = p[0].proprio[v.numero]](Poste& q) { Apprendre(q, v.numero, a); if (q.proprio[v.numero].epoque == a.epoque) Ranger(q, ms, vu, v); }, De(gigue));
    }
    void Reposer() {  // l'hote : une voiture sans conducteur, et que son jeu ne decrit pas, reste la pour tout le monde
        for (auto it = p[0].voitures.begin(); it != p[0].voitures.end();) {  // une epave ou plus personne n'est assis ne revient plus
            const bool vide = std::none_of(p[0].assis.begin(), p[0].assis.end(), [&](const Siege& s) { return s.vehicule == it->first; });
            it = vide && !it->second.dits.empty() && (it->second.dits.back().quoi.drapeaux & 16u) ? p[0].voitures.erase(it) : std::next(it);
        }
        for (auto& [n, f] : p[0].voitures) {
            if (static_cast<std::int32_t>(ms - f.repos) < 0 || f.dits.empty() || Conducteur(p[0], n) >= 0) continue;
            HnhVehicule v = f.dits.back().quoi;
            for (float* x : {v.vitesse, v.rotation}) x[0] = x[1] = x[2] = 0;
            v.volant = v.gaz = 0;
            v.fait_foi = Autorite(p[0], n);
            if (Ranger(p[0], ms, ms, v)) DireLaVoiture(p.chef, ms, v);
            f.repos = ms + 200;
        }
        for (int j = 0; j < kPcs; ++j)
            if (j != p.chef) for (auto it = p[j].voitures.begin(); it != p[j].voitures.end();) it = ms - it->second.maj > 5000 ? p[j].voitures.erase(it) : std::next(it);
    }
    std::int32_t LireVehicules(int k, HnhVehicule* la, std::uint32_t max) {
        const Poste& m = p[k];
        if (!m.connu) return 0;
        std::uint32_t n = 0;
        for (const auto& [numero, f] : m.voitures) {
            if (n >= max) break;
            const std::uint32_t foi = Autorite(m, numero);
            const auto mienne = m.miennes.find(numero);
            std::uint32_t quand = ms - Retard(k, foi);
            HnhVehicule v{};
            if (foi == static_cast<std::uint32_t>(k) && mienne != m.miennes.end() && ms - mienne->second.quand < 1000) { v = mienne->second.quoi; quand = mienne->second.quand; }
            else if (!Lisser<HnhVehicule>(f.dits, quand, &v, [](HnhVehicule& a, const HnhVehicule& b, float t) {
                         Milieu(a.pos, b.pos, 3, t);
                         Milieu(a.vitesse, b.vitesse, 3, t);
                         Milieu(a.rotation, b.rotation, 3, t);
                         float s = 0;
                         for (int i = 0; i < 4; ++i) s += a.orientation[i] * b.orientation[i];
                         for (int i = 0; i < 4; ++i) a.orientation[i] += ((s < 0 ? -b.orientation[i] : b.orientation[i]) - a.orientation[i]) * t;
                     }, true)) continue;
            v.fait_foi = foi;
            v.temps_ms = quand + decalage[static_cast<std::size_t>(k)];
            la[n++] = v;
        }
        return static_cast<std::int32_t>(n);
    }

    // ---- evenements : 0, ou les nombres negatifs du noyau
    bool Prendre(double& jetons, std::uint32_t& a, double plein, double parSeconde, double combien) const {
        jetons = std::min(plein, jetons + (a ? (ms - a) * parSeconde / 1000.0 : 0.0));
        a = ms;
        return jetons >= combien && (jetons -= combien, true);
    }
    static std::int32_t Controler(const Poste& q, HnhEvenement& e) {
        if (e.sorte == HNH_EV_ARRIVEE || e.sorte == HNH_EV_DEPART) return -4;
        const bool invite = static_cast<int>(e.de) != q.chef;
        if ((e.sorte == HNH_EV_METEO || e.sorte == HNH_EV_HEURE) && invite) return -4;
        if ((e.sorte == HNH_EV_MONTER || e.sorte == HNH_EV_MISSION) && invite) e.vers = static_cast<std::uint32_t>(q.chef);
        if (e.vers == e.de || (e.vers != kTous && !La(q, e.vers))) return -5;
        const Mot m = Lire(e.b);
        if (m.bon && e.sorte == HNH_EV_MONTER && invite && (m.reponse || m.accorde || m.joueur != e.de)) return -4;
        if (m.bon && e.sorte == HNH_EV_DESCENDRE && m.joueur != e.de) return -4;
        return 0;
    }
    std::int32_t Trancher(HnhEvenement e) {
        Poste& h = p[0];
        if (const std::int32_t r = Controler(h, e)) return r;
        if (e.sorte == HNH_EV_DEGATS) {
            const auto ou = [&](std::uint32_t k) -> const float* { return h.etats[k].empty() ? nullptr : h.etats[k].back().quoi.pos; };
            const auto chef = static_cast<std::uint32_t>(p.chef);
            const float *a = e.de != chef ? ou(e.de) : lui, *b = e.vers != chef ? ou(e.vers) : lui;
            if (e.vers != kTous && (!a || !b || ve::Long(ve::Moins(ve::De(a), ve::De(b))) > (e.a >> 32 == 1 ? 30.0f : 600.0f))) return -6;
            if (!Prendre(p[e.de].degats, p[e.de].degatsA, 2000, 1000, e.force)) return -7;
        }
        const auto avant = h.assis;
        Asseoir(h, e);
        Volants(avant);
        if (static_cast<int>(e.de) == p.chef && e.vers == kTous && e.sorte >= HNH_EV_METEO && e.sorte < HNH_EV_METEO + 3) monde[e.sorte - HNH_EV_METEO] = e;
        ++passes[e.sorte];
        for (std::uint32_t k = 0; k < HNH_JOUEURS; ++k) {
            if (k == e.de || (e.vers != kTous && e.vers != k) || !La(h, k)) continue;
            if (static_cast<int>(k) == p.chef) h.file.push_back(e);
            else Vers(static_cast<int>(k), [e](Poste& q) { Asseoir(q, e); q.file.push_back(e); }, Fiable(static_cast<int>(k)));
        }
        return 0;
    }
    std::int32_t EnvoyerEvenement(int k, HnhEvenement e) {
        Poste& m = p[k];
        std::int32_t r = 0;
        e.de = static_cast<std::uint32_t>(k);
        if (!m.connu) r = -1;
        else if (e.sorte < 1 || e.sorte > 13 || (e.vers != kTous && e.vers >= HNH_JOUEURS) || !Borne(e.pos, 3, 50000) || !std::isfinite(e.force) || e.force < 0 || e.force > 1000) r = -2;
        else if (!Prendre(m.jetons, m.jetonsA, 400, 200, 1)) r = -3;
        else if (k == p.chef) r = Trancher(e);
        else if (r = Controler(m, e); !r) {
            Asseoir(m, e);
            Dans(Trajet(k) + Fiable(kPcs + k), [this, e, fois = m.fois] { if (p[e.de].fois == fois && La(p[0], e.de)) Trancher(e); });
        }
        if (r) ++refus[r];
        return r;
    }
    float miens[3] = {};  // ou est l'hote : son etat ne passe par personne
};
Cable* g_c = nullptr;
int g_qui = 0;  // le PC dont c'est le tour

bool& PlaceDeLHote() { static bool oui = true; return oui; }  // faux : une bibliotheque d'avant la 1.17, ou l'hote est toujours la place 0
const std::map<std::string, void*>& Bibliotheque() {
    static const std::map<std::string, void*> f = {
        {"hnh_online_version", reinterpret_cast<void*>(+[]() -> std::uint32_t { return HNH_ONLINE_VERSION; })},
        {"hnh_online_heberger", reinterpret_cast<void*>(+[]() -> std::int32_t { return g_c->Heberger(g_qui); })},
        {"hnh_online_code", reinterpret_cast<void*>(+[](char* b, std::uint32_t n) -> std::int32_t { std::snprintf(b, n, "HNH1-QUATRE"); return 11; })},
        {"hnh_online_rejoindre", reinterpret_cast<void*>(+[](const char* c) -> std::int32_t { return g_c->Rejoindre(g_qui, c); })},
        {"hnh_online_quitter", reinterpret_cast<void*>(+[]() { g_c->Quitter(g_qui); })},
        {"hnh_online_phase", reinterpret_cast<void*>(+[]() -> std::uint32_t { return g_c->p[g_qui].phase; })},
        {"hnh_online_place", reinterpret_cast<void*>(+[]() -> std::uint32_t { return static_cast<std::uint32_t>(g_qui); })},
        {"hnh_online_presents", reinterpret_cast<void*>(+[]() -> std::uint32_t { return g_c->p[g_qui].presents; })},
        {"hnh_online_ping_ms", reinterpret_cast<void*>(+[](std::uint32_t j) -> std::uint32_t {
             const auto& t = g_c->trajet;
             return t[1] || t[2] || t[3] ? 2 * ((g_qui ? g_c->Trajet(g_qui) : 0) + (j && j < HNH_JOUEURS ? g_c->Trajet(static_cast<int>(j)) : 0)) : 80;
         })},
        {"hnh_online_envoyer_etat", reinterpret_cast<void*>(+[](const HnhEtat* e) { if (!g_qui) std::memcpy(g_c->miens, e->pos, sizeof(g_c->miens)); g_c->EnvoyerEtat(g_qui, *e); })},
        {"hnh_online_envoyer_vehicule", reinterpret_cast<void*>(+[](const HnhVehicule* v) { g_c->EnvoyerVehicule(g_qui, *v); })},
        {"hnh_online_envoyer_evenement", reinterpret_cast<void*>(+[](const HnhEvenement* e) -> std::int32_t { return g_c->EnvoyerEvenement(g_qui, *e); })},
        {"hnh_online_lire_etat", reinterpret_cast<void*>(+[](std::uint32_t k, HnhEtat* e) -> std::int32_t { return g_c->LireEtat(g_qui, k, e); })},
        {"hnh_online_lire_vehicules", reinterpret_cast<void*>(+[](HnhVehicule* v, std::uint32_t n) -> std::int32_t { return g_c->LireVehicules(g_qui, v, n); })},
        {"hnh_online_evenement", reinterpret_cast<void*>(+[](HnhEvenement* e) -> std::int32_t {
             auto& file = g_c->p[g_qui].file;
             if (file.empty()) return 0;
             *e = file.front();
             file.pop_front();
             return 1;
         })},
        {"hnh_online_place_hote", reinterpret_cast<void*>(+[]() -> std::uint32_t { const auto& q = g_c->p[g_qui]; return q.ouvert ? static_cast<std::uint32_t>(q.chef) : kTous; })},
        {"hnh_online_statut", reinterpret_cast<void*>(+[](char* b, std::uint32_t n, std::int32_t) -> std::int32_t { return std::snprintf(b, n, "%s", g_c->p[g_qui].raison.c_str()); })},
    };
    return f;
}

// ================================================================== quatre PC
// 1.17 : la partie d'un PC peut etre celle de son menu F4 entier (hnh_online_menu_vie_tests.hpp) ; sinon une partie seule, comme avant.
std::function<std::shared_ptr<hnh_online::Partie>(Monde&)>& UneAutrePartie() { static std::function<std::shared_ptr<hnh_online::Partie>(Monde&)> f; return f; }
std::shared_ptr<hnh_online::Partie> SaPartie(Monde& m) { return UneAutrePartie() ? UneAutrePartie()(m) : std::make_shared<hnh_online::Partie>(); }
void (*&AussiAChacun())(int) { static void (*f)(int) = nullptr; return f; }  // et les memoires que ce menu a en plus

struct Pc {
    Monde monde;
    std::shared_ptr<hnh_online::Partie> laPartie = SaPartie(monde);
    hnh_online::Partie& partie = *laPartie;
    std::function<void()> menu;                     // une image du menu entier, a la place de la partie seule
    pa::Tout pantins;
    ve::Memoire vehicules;
    co::Moteur<co::JeuReel> combat;
    hnh_online::monde::Memoire foule;
    hnh_online::tables::Garde lecture;              // ce qu'il sait de ses lectures dans la memoire du jeu
    std::uint32_t pas = 16, vu = 0, prochaine = 0;  // la duree d'une image, l'heure de la derniere, et de la suivante
    float marche = 0, tourne = 0;                   // ce que fait le joueur, a pied
    float roule = 0, vire = 0, monte = 0;           // et au volant ; `monte` : en helicoptere
    bool fenetre = false;                           // la fenetre du menu est ouverte
    bool charge = false, muet = false;              // une sauvegarde se charge : plus de personnage, ou plus un appel au menu
    std::uint32_t tu = 0;                           // le temps ou un tricheur a parle a sa place : son horloge tournait, son menu ne l'a pas lue
    std::size_t debut = 0;                          // combien d'etres avant la partie
    hnh_online::carte::Memoire carte;               // les points de sa carte
    hnh_online::reperes::Memoire lieux;             // ses autres reperes, et ceux qui attendent d'etre retires
    hnh_online::reperes::Attente attente;
    hnh_online::noms::Memoire noms;                  // et ses pseudos
};
struct Trace { std::uint32_t quand = 0; V3 pos; };
#if __has_include("../samples/trainer/hnh_online_placement.hpp")
#define HNH_BANC_CORPS 1
const bool g_repos = (hnh_online::placement::Essai().repos = +[](const Ref& r) -> int { return !g_m || !g_m->Lui(r) ? -1 : g_m->Calcul(r.lo) ? 0 : 1; }, true);  // ce que la memoire du jeu dirait
#endif

struct Soiree {
    Cable cable;
    std::array<std::unique_ptr<Pc>, kPcs> pc;
    std::array<std::deque<Trace>, kPcs> traces;     // ou chaque joueur etait vraiment
    std::array<bool, kPcs> seul{};                  // un personnage du jeu le conduit : pour les autres, il est au volant
    std::array<bool, kPcs> dort{};                  // 1.16.1 : ce PC n'est pas de la soiree, son jeu ne tourne meme pas
    std::function<std::uint32_t(int)> rythme;       // 1.17 : combien de temps dure la prochaine image de ce PC ; vide : pas, et quatre de plus au hasard
    std::function<void(int)> apres;                 // 1.16.1 : l'oeil (hnh_online_vie_tests.hpp) regarde, juste apres chaque image de chacun
    bool mesurer = false;
    float pireAPied = 0, pireAssis = 0;             // l'ecart au chemin du vrai joueur
    std::uint32_t pireRetard = 0;
    int images = 0;

    // Le temps d'un tour, la memoire des morceaux est celle de ce PC : dans la vraie vie, chacun a la sienne.
    struct Chez {
        Pc& p;
        const int lui;
        Chez(Soiree& s, int k) : p(*s.pc[static_cast<std::size_t>(k)]), lui(k) { Echanger(); Carte(); g_m = &p.monde; g_c = &s.cable; g_qui = k; if (AussiAChacun()) AussiAChacun()(k); }
        ~Chez() { Echanger(); Carte(); if (AussiAChacun()) AussiAChacun()(lui); }
        void Carte() { std::swap(hnh_online::carte::M(), p.carte); std::swap(hnh_online::reperes::M(), p.lieux); std::swap(hnh_online::reperes::LAttente(), p.attente); std::swap(hnh_online::noms::M(), p.noms); }  // les points de sa carte
        Chez(const Chez&) = delete;
        Chez& operator=(const Chez&) = delete;
        void Echanger() { std::swap(pa::g, p.pantins); std::swap(ve::M(), p.vehicules); std::swap(co::moteur(), p.combat); std::swap(hnh_online::monde::M(), p.foule); std::swap(hnh_online::tables::G(), p.lecture); }
    };

    Soiree() {
        hnh_online::tables::Essai().sansPlace = [](const Ref& r) {  // ce que le menu lit dans la memoire du jeu avant de poser (tables::SePose)
            const std::uint64_t a[2] = {r.lo, r.hi};
            const Etre* e = g_m ? E(*g_m, a) : nullptr;
            return e && SansPlace(*g_m, *e, a);
        };
        const std::uint32_t pas[kPcs] = {16, 33, 22, 40};  // soixante images par seconde chez l'hote, vingt-cinq chez le dernier
        for (int k = 0; k < kPcs; ++k) {
            pc[k] = std::make_unique<Pc>();
            Pc& p = *pc[k];
            Monde& m = p.monde;
            m.sorte = 0x50u + static_cast<unsigned>(k);
            m.ms = cable.ms + cable.decalage[static_cast<std::size_t>(k)];
            m.heure = static_cast<float>(3600 * (12 - 3 * k));
            m.temps = m.leSien = 0xCF3A0F21u + static_cast<unsigned>(k) * 0x1111u;
            Peupler(k);
            p.pas = pas[k];
            p.vu = p.prochaine = cable.ms;
            p.partie.Brancher({[] { return true; }, [] { return true; }, [](const char* n) -> void* {
                                   const auto it = Bibliotheque().find(n);
                                   return it == Bibliotheque().end() || (!PlaceDeLHote() && it->first == "hnh_online_place_hote") ? nullptr : it->second;
                               }});
        }
    }
    Pc& P(int k) { return *pc[static_cast<std::size_t>(k)]; }
    void Peupler(int k) {  // un monde tout neuf
        Monde& m = P(k).monde;
        m.etres.clear();
        m.reperes.clear();  // et une carte vide
        m.amis.clear();
        m.sorte += 0x100;  // les poignees d'avant ne valent plus rien
        m.Naitre(Monde::moi, false, kModeles[k], {100.0f + 3 * static_cast<float>(k), 90, 30});
        m.Naitre(10, true, kHistoire, {100, 100, 30}, 0.3f);  // garees au meme endroit dans les quatre mondes
        m.Naitre(11, true, kRouge, {140, 100, 30}, 1.2f);
        m.Naitre(12, true, kRouge, {142.4f, 100, 30}, 1.2f);  // la meme, juste a cote
        m.Naitre(20, false, kPassant, {120, 95, 30});
        m.Naitre(21, true, 0x77 + static_cast<unsigned>(k), {60, 60, 30});  // un passant et une voiture que personne d'autre n'a
        P(k).debut = m.etres.size();
    }
    Etre& Joueur(int k) { return P(k).monde.Moi(); }
    const hnh_online::Contexte& Vue(int k) { return P(k).partie.Ici(); }

    void Image(int k) {
        Pc& p = P(k);
        Monde& m = p.monde;
        const std::uint32_t dt = cable.ms - p.vu;
        p.vu = cable.ms;
        p.prochaine = cable.ms + (rythme ? rythme(k) : p.pas + cable.De(5));  // aucune image ne dure exactement comme la precedente

        if (!m.ferme.empty()) return;                  // 1.16.1 : son jeu s'est ferme
        Etre& e = m.Moi();
        const bool sansMarche = std::exchange(m.sansMarche, false), sansGaz = std::exchange(m.sansGaz, false);
        if (m.arret) p.prochaine += 48 + cable.De(112);  // le menu ne passe plus que de 6 a 16 fois par seconde
        else if (e.dans && e.siege == ve::kVolant && !e.mort && sansGaz) {  // plus de pied sur la pedale : elle roule encore un peu, et s'arrete
            Etre& v = m.etres[e.dans];
            v.lacet = 0, v.vit = ve::Fois(v.vit, std::max(0.0f, 1.0f - 0.8f * static_cast<float>(dt) / 1000.0f));
            m.elan = ve::Long(v.vit);
        } else if (e.dans && e.siege == ve::kVolant && !e.mort) {
            Etre& v = m.etres[e.dans];
            v.lacet = p.vire;
            v.vit = {-std::sin(v.cap) * p.roule, std::cos(v.cap) * p.roule, v.modele == kHelicoptere ? p.monte : 0.0f};
            if (m.elan >= 0 && (m.elan += 0.008f * static_cast<float>(dt)) < ve::Long(v.vit)) v.vit = ve::Fois(v.vit, m.elan / ve::Long(v.vit));
            else m.elan = -1;
        } else if (!e.dans) {
            if (!e.mort && !sansMarche) e.cap += p.tourne * m.echelle * static_cast<float>(dt) / 1000.0f;
            e.vit = e.mort || sansMarche ? V3{} : V3{-std::sin(e.cap) * p.marche, std::cos(e.cap) * p.marche, 0};
        }
        m.Avance(dt);
        ++images;
        const Chez ici(*this, k);
        if (p.muet || m.sansPassage) {
            if (m.echap && !m.arret && m.Permis(1)) m.sansMarche = m.tenues.count(Commande("INPUT_MOVE_UD")) != 0, m.sansGaz = m.tenues.count(Commande("INPUT_VEH_CAR_ACCELERATE")) != 0;
            return;
        }
        if (p.menu) return p.menu();
        if (p.partie.Active()) {
            p.partie.Clavier(p.fenetre ? nullptr : &LireTouche);
            p.partie.Tour(p.charge ? Ref{} : m.De(Monde::moi), m.ms);
        } else if (p.partie.AFinir()) p.partie.Finir(m.ms);
        if (mesurer) Mesurer(k);
    }
    // De combien le personnage d'un autre s'ecarte du chemin qu'il a vraiment suivi, et avec quel retard.
    void Mesurer(int k) {
        for (int j = 0; j < kPcs; ++j) {
            Etre* e = j == k ? nullptr : P(k).monde.Lui(Vue(k).pantin[j]);
            if (!e || traces[static_cast<std::size_t>(j)].size() < 600) continue;
            // Un passager est ou est la voiture de son conducteur ; chez lui, elle a jusqu'a un dixieme de seconde de retard sur la vraie, et sur les autres copies (1.17).
            const auto* f = e->dans ? P(j).vehicules.registre.OuEstAssis(j) : nullptr;
            const int chemin = f && f->Conducteur() >= 0 && f->Conducteur() < kPcs ? f->Conducteur() : j;
            float d = 1e9f;
            std::uint32_t retard = 0;
            for (const Trace& t : traces[static_cast<std::size_t>(chemin)])
                if (const float x = ve::Long(ve::Moins(t.pos, e->pos)); x < d - 0.01f) { d = x; retard = cable.ms - t.quand; }
            float& pire = e->dans ? pireAssis : pireAPied;
            pire = std::max(pire, d);
            if (ve::Long(e->vit) > 3) pireRetard = std::max(pireRetard, retard);
        }
    }
    void Passe(std::uint32_t duree) {
        for (std::uint32_t k = 0; k < duree; ++k) {
            cable.Avance();
            for (int j = 0; j < kPcs; ++j)
                if (!dort[static_cast<std::size_t>(j)] && cable.ms >= P(j).prochaine) { Image(j); if (apres) apres(j); }
            if (cable.ms % 5) continue;
            for (int j = 0; j < kPcs; ++j) {
                auto& t = traces[static_cast<std::size_t>(j)];
                t.push_back({cable.ms, Joueur(j).pos});
                if (t.size() > 600) t.pop_front();
            }
        }
    }
    // Jusqu'a ce que ce soit vrai ; faux : jamais arrive.
    template <class F> bool Jusque(std::uint32_t auPlus, F&& vrai) {
        for (std::uint32_t k = 0; k < auPlus; ++k) {
            if (vrai()) return true;
            Passe(1);
        }
        return vrai();
    }

    bool Heberger() { const Chez ici(*this, 0); return P(0).partie.Heberger(P(0).monde.ms); }
    bool Rejoindre(int k, const char* code = "HNH1-QUATRE") { const Chez ici(*this, k); return P(k).partie.Rejoindre(code, P(k).monde.ms); }
    void Quitter(int k) { const Chez ici(*this, k); P(k).partie.Quitter(); }
    // Dans ce banc, le numero d'un PC est sa place : le nouvel hote et l'ancien echangent donc les leurs, chacun avec son monde et sa memoire.
    void PasserLaMain(int k) {
        const auto j = static_cast<std::size_t>(k);
        std::swap(pc[0], pc[j]), std::swap(traces[0], traces[j]), std::swap(seul[0], seul[j]);
        cable.Relever(k);
    }
    void Blessures(bool oui) { const Chez ici(*this, 0); P(0).partie.Blessures(oui); }
    bool Permis(int k) { const Chez ici(*this, k); return P(k).partie.Blessures(); }
    void Appuyer(int k) {
        P(k).monde.touches.insert('G');
        Passe(120);
        P(k).monde.touches.erase('G');
        // Script a trous : le menu peut ne pas etre passe pendant tout ce temps. Le joueur leve le doigt quand meme (avant, ce banc le gardait appuye jusqu'a ce que
        // le menu passe) ; on laisse seulement au menu le temps de repasser.
        if (P(k).monde.passage == Passage::kTrous) Jusque(400, [&] { return !P(k).monde.sansPassage; }), Passe(60);
    }
    void Poser(int k, const V3& ou) { Etre& e = Joueur(k); e.pos = ou; e.vit = {}; P(k).marche = 0; }
    // Mon joueur donne un coup au personnage d'un autre, chez lui.
    void Frapper(int k, int j, int combien) {
        Etre* e = P(k).monde.Lui(Vue(k).pantin[j]);
        CHECK(e != nullptr);
        if (!e) return;
        e->sante = std::max(0, e->sante - combien);
        e->par = Monde::moi;
        if (!e->sante) e->mort = true;
    }

    // Chaque PC montre-t-il la meme chose que les autres vivent ? `ou` : a quel moment de la soiree.
    // Les corps des autres chez lui, sans ceux que le jeu a simplifies dans une voiture lointaine, et qu'aucun ordre ne peut en sortir : a la fin, Propre
    // les compte tous.
    int Corps(int k) {
        const auto& l = P(k).vehicules.laissees;
        return P(k).monde.ANous(false) - static_cast<int>(std::count_if(l.begin(), l.end(), [](const auto& x) { return x.ped.lo != 0; }));
    }
    // Au-dela de cette distance, un ami au volant peut ne pas avoir de copie, seulement sa voiture : 72 m, ou 60 quand le jeu a refuse une pose (VideAuLoin).
    float VideDes(int k) { return P(k).vehicules.refusVu ? 60.0f : 72.0f; }
    // Les amis montres chez lui, et ceux-la.
    int Montres(int k) {
        int n = P(k).monde.ANous(false);
        for (int j = 0; j < kPcs; ++j)
            n += j != k && P(k).pantins.corps[static_cast<std::size_t>(j)].rouleLaBas && Joueur(j).dans && ve::Long(ve::Moins(Joueur(j).pos, Joueur(k).pos)) > VideDes(k);
        return n;
    }
    // `marche` : ce joueur-la marche encore ; l'essai juge sa place lui-meme, un peu plus tard.
    bool Pareil(const char* ou, const float pres = 0.8f, float assis = 1.5f, int marche = -1) {
        bool bon = true;
        for (int k = 0; k < kPcs; ++k)
            for (int j = 0; j < kPcs; ++j) {
                float aPied = j == marche ? 1e9f : pres;
                if (j == k || !P(k).partie.Dedans()) continue;
                const hnh_online::Contexte& c = Vue(k);
                Monde& m = P(k).monde;
                const Etre& vrai = Joueur(j);
                const Etre* e = m.Lui(c.pantin[j]);
                const bool la = P(j).partie.Dedans();
                const std::uint32_t n = la ? Vue(j).assis[j] : 0;
                const Ref v = c.vehicule[n];
                const int siege = seul[static_cast<std::size_t>(j)] ? ve::kVolant : vrai.siege;
                const std::uint64_t pris = n ? m.Assis(v.lo, siege) : 0;  // chez lui, un personnage de l'histoire est a cette place : l'ami est a cote
                // 1.16 : a plus de 80 m de lui, sa copie ne recoit plus d'ordre. En voiture, elle garde sa place ou elle attend, et c'est la voiture qui doit
                // etre a la sienne ; a pied, elle est refaite des qu'elle est a plus de dix metres, ou d'un huitieme de la distance (hnh_online_pantins.hpp, Eloigne).
                const float loin = ve::Long(ve::Moins(vrai.pos, m.Moi().pos));
                const bool auLoin = hnh_online::ModeStable() && loin > 72;
                if (auLoin && !n) aPied = std::max(12.0f, loin * 0.125f + 2);
                const bool ailleurs = pris && pris != Monde::moi && m.DuJeu(pris);
                if (la && auLoin && n && loin > 295 && (!v.lo || !m.Lui(v))) continue;  // sa voiture ne nait qu'a moins de 300 m, et sa copie avec
                std::string faux;
                if (la && !e && hnh_online::ModeStable() && loin > VideDes(k) && n && v.lo && m.Lui(v)) {  // il conduit la-bas : sa voiture est la, a sa place, et sa copie ne naitra qu'a son retour
                    if (const float d = ve::Long(ve::Moins(m.Lui(v)->pos, vrai.pos)); d > assis) faux = "sa voiture sans conducteur est a " + std::to_string(d) + " m de sa place";
                } else if (la != (e != nullptr)) faux = la ? "il manque" : "il est reste";
                else if (!la) continue;
                else if (e->modele != vrai.modele) faux = "ce n'est pas son personnage";
                else if (e->mort != vrai.mort) faux = vrai.mort ? "il est mort, et on le voit vivant" : "il est vivant, et on le voit mort";
                else if (vrai.dans && !n && !vrai.mort) faux = "sa voiture n'est pas partagee";  // mort dans une voiture : sa place est libre pour les autres
                else if (n && (!v.lo || !m.Lui(v))) faux = "sa voiture n'est pas la";
                else if (n && !vrai.mort && !auLoin && (e->dans != v.lo || (e->siege == siege) == ailleurs)) faux = "il n'est pas a sa place dans la voiture " + std::to_string(n) + " (siege " + std::to_string(e->siege) + " au lieu de " + std::to_string(siege) + ")";
                else if (n && m.Lui(v)->modele != P(j).monde.etres[vrai.dans].modele) faux = "ce n'est pas sa voiture";
                else if (!n && e->dans && !vrai.mort && !auLoin) faux = "il est a pied, et on le voit assis";
                else if (const float d = ve::Long(ve::Moins(auLoin && n ? m.Lui(v)->pos : auLoin && e->dans ? vrai.pos : e->pos, vrai.pos)); d > (n ? assis : aPied)) faux = "il est a " + std::to_string(d) + " m de sa place";
                if (faux.empty()) continue;
                bon = false;
                std::printf("  a quatre, %s : chez le joueur %d, le joueur %d : %s\n", ou, k + 1, j + 1, faux.c_str());
            }
        for (int k = 0; k < kPcs; ++k) {  // sur la carte de chacun : un repere par ami, ni plus ni moins
            std::size_t amis = 0;
            for (int j = 0; j < kPcs; ++j) amis += j != k && P(k).partie.Dedans() && P(j).partie.Dedans();
            if (!hnh_online::ReperesPermis()) amis = 0;  // HNH_JOUEURS_CARTE=0 : aucun
            if (P(k).monde.amis.size() == amis) continue;
            bon = false;
            std::printf("  a quatre, %s : chez le joueur %d, %d reperes pour %d amis\n", ou, k + 1, static_cast<int>(P(k).monde.amis.size()), static_cast<int>(amis));
        }
        return bon;
    }
    bool Fautes(const char* ou) {
        bool bon = true;
        for (int k = 0; k < kPcs; ++k) {
            Monde& m = P(k).monde;
            for (const std::string& f : m.fautes) std::printf("  a quatre, %s : chez le joueur %d : %s\n", ou, k + 1, f.c_str());
            if (m.maVoiture) std::printf("  a quatre, %s : chez le joueur %d, la voiture qu'il conduit est deplacee %d fois\n", ou, k + 1, m.maVoiture);
            bon = bon && m.fautes.empty() && !m.maVoiture;
            m.fautes.clear();
            m.maVoiture = 0;
        }
        return bon;
    }
    // Tout est retire : le monde est celui d'avant la partie, a une voiture pres si le joueur est assis dedans.
    bool Propre(int k, const char* ou) {
        Pc& p = P(k);
        Monde& m = p.monde;
        std::size_t rendues = 0;
        for (const auto& [id, e] : m.etres) rendues += e.rendue;
        const bool bon = !p.partie.Active() && !p.partie.AFinir() && m.etres.size() == p.debut + rendues && !m.ANous(false) && !m.ANous(true) && !m.EnCours(false) && !m.EnCours(true) && !m.epingles && !m.modeles && m.temps == m.leSien;
        if (!bon)
            std::printf("  a quatre, %s : chez le joueur %d il reste %zu etres au lieu de %zu (personnages %d, voitures %d), %d epingles, %d modeles, ciel %s\n", ou, k + 1, m.etres.size(), p.debut + rendues, m.ANous(false), m.ANous(true),
                        m.epingles, m.modeles, m.temps == m.leSien ? "rendu" : "garde");
        return bon;
    }
};

// ================================================================== la soiree
// Ils arrivent l'un apres l'autre ; chacun voit les trois autres, une seule fois chacun, et ils suivent son chemin.
void SeVoir(Soiree& s) {
    s.P(1).monde.refuse = 5;  // le jeu refuse parfois une creation, selon le moment : elle est redemandee
    CHECK(s.Heberger());
    s.Passe(500);
    CHECK(!s.Rejoindre(1, "rien") && !s.P(1).partie.Active() && s.P(1).partie.Raison(false) == "Ce code est mal ecrit.");
    for (int k = 1; k < kPcs; ++k) {
        CHECK(s.Rejoindre(k));
        s.Passe(700);
    }
    s.Passe(3000);
    CHECK(s.Pareil("au debut") && s.Fautes("au debut"));
    const float allures[kPcs] = {1.5f, 4.0f, 7.0f, 1.5f}, virages[kPcs] = {0.2f, -0.3f, 0.25f, 0.0f};
    for (int k = 0; k < kPcs; ++k) s.P(k).marche = allures[k], s.P(k).tourne = virages[k];
    s.Passe(3000);
    s.mesurer = true;
    s.Passe(12000);
    s.mesurer = false;
    for (int k = 0; k < kPcs; ++k) s.P(k).marche = s.P(k).tourne = 0;
    s.Passe(2500);
    CHECK(s.Pareil("apres la marche") && s.Fautes("a pied"));
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.ANous(false) == 3 && s.P(k).monde.ANous(true) == 0 && s.P(k).monde.modeles == 0 && s.P(k).monde.epingles == 0);
    CHECK(s.pireAPied < 1.5f && s.pireRetard < 700);
}

// Un coup enleve la vie une seule fois, a celui qui le recoit, et a lui seul.
void Coups(Soiree& s) {
    const auto vie = [&s](int k) { return s.Joueur(k).sante; };
    s.Poser(0, {100, 80, 30}), s.Poser(1, {101.2f, 80, 30}), s.Poser(2, {106, 84, 30}), s.Poser(3, {101.2f, 78.8f, 30});
    // L'hôte change d'arme puis la range. Vérification sur les trois autres
    // mondes et sur les trois personnages locaux, sans modifier la durée du test.
    for(const auto mainHote:{kPistolet,kPoing}) {
        s.Joueur(0).arme=mainHote;
        s.Passe(1250);
        for(int k:{1,2,3}) {
            const Etre* hote=s.P(k).monde.Lui(s.Vue(k).pantin[0]);
            CHECK(hote && hote->arme==mainHote && s.Joueur(k).arme==kPoing);
        }
    }
    CHECK(s.Pareil("cote a cote"));
    s.Frapper(0, 1, 20);
    s.Passe(1500);
    CHECK(vie(1) == 180 && s.P(1).monde.blessures == 1 && s.cable.passes[HNH_EV_DEGATS] == 1 && s.cable.passes[HNH_EV_COUP] == 1);
    CHECK(vie(0) == 200 && vie(2) == 200 && vie(3) == 200);
    for (int k : {0, 2, 3}) {  // la reserve de son personnage est rendue : il n'est ni mort, ni invincible, ni use
        const Etre* e = s.P(k).monde.Lui(s.Vue(k).pantin[1]);
        CHECK(e && e->sante == 2000 && e->plein == 2000 && !e->mort);
    }
    for (int n = 0; n < 5; ++n) s.Frapper(0, 1, 10), s.Passe(40);  // cinq coups de suite, dix de vie chacun
    s.Passe(1000);
    CHECK(vie(1) == 130 && s.P(1).monde.blessures == 6);
    s.Frapper(3, 1, 30);  // d'un invite a un autre : l'hote ne fait que passer le message
    s.Passe(1000);
    CHECK(vie(1) == 100 && vie(0) == 200 && s.P(0).monde.blessures == 0);
    // la case de l'hote vaut pour tous
    s.Blessures(false);
    s.Passe(800);
    for (int k = 0; k < kPcs; ++k) CHECK(!s.Permis(k));
    s.Frapper(0, 1, 20), s.Frapper(1, 0, 20), s.Frapper(3, 1, 20);
    s.Passe(1000);
    CHECK(vie(1) == 100 && vie(0) == 200 && s.cable.passes[HNH_EV_DEGATS] == 7);
    s.Blessures(true);
    s.Passe(800);
    CHECK(s.Permis(1) && s.Permis(3));
    // des coups de feu : les trois autres les voient, personne n'est blesse
    Etre& tireur = s.Joueur(3);
    tireur.arme = kPistolet;
    s.Passe(2500);
    tireur.tire = true;
    s.Passe(1000);
    tireur.tire = false;
    s.Passe(500);
    const bool montres=!hnh_online::ModeStable() || pa::Montre(2);  // 1.16 : au niveau 2, les tirs se montrent de nouveau
    for (int k : {0, 1, 2}) {
        const int effets=s.P(k).monde.balles;
        // Le joueur 2 a le canon contre lui : cette balle-la le traverserait, elle ne se montre pas chez lui.
        CHECK(!montres || k==1 ? effets==0 : (effets>=6 && effets<=12));
    }
    CHECK(s.P(3).monde.balles == 0 && vie(0) == 200 && vie(1) == 100 && vie(2) == 200);
    // des roquettes : on le voit avec son arme, mais aucune ne part une seconde fois ici
    const std::array<int, 3> avant{s.P(0).monde.balles, s.P(1).monde.balles, s.P(2).monde.balles};
    tireur.arme = kRoquettes;
    s.Passe(2500);
    tireur.tire = true;
    s.Passe(1000);
    tireur.tire = false;
    s.Passe(500);
    for (int k : {0, 1, 2}) {
        const Etre* lui = s.P(k).monde.Lui(s.Vue(k).pantin[3]);
        CHECK(lui && lui->arme == kRoquettes && s.P(k).monde.balles == avant[static_cast<std::size_t>(k)]);
    }
    tireur.arme = kPistolet;
    s.Passe(1500);
    // jusqu'a la mort : elle se voit partout, puis il revient ailleurs, et un repit le protege
    for (int n = 0; n < 12 && !s.Joueur(1).mort; ++n) s.Frapper(0, 1, 30), s.Passe(150);
    CHECK(s.Joueur(1).mort && vie(1) == 0);
    s.Passe(1500);
    CHECK(s.cable.passes[HNH_EV_MORT] == 1 && s.Pareil("mort a pied"));
    Etre& e = s.Joueur(1);
    e.mort = false, e.sante = 200;
    s.Poser(1, {130, 60, 30});
    s.Passe(2000);
    s.Frapper(0, 1, 20);
    s.Passe(500);
    CHECK(vie(1) == 200);
    s.Passe(2000);
    CHECK(s.Pareil("de retour a la vie") && s.Fautes("les coups"));
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.ANous(false) == 3);
}

// A cote de cette voiture, a droite et devant : la porte du passager.
V3 Porte(const Etre& v, float droite = 1.6f, float devant = 0.4f) {
    return ve::Plus(v.pos, {std::cos(v.cap) * droite - std::sin(v.cap) * devant, std::sin(v.cap) * droite + std::cos(v.cap) * devant, 0});
}
int Dedans(Soiree& s, int k, int siege) {  // chez ce joueur, le siege est-il bien le sien ?
    const Etre& e = s.Joueur(k);
    const std::uint32_t n = s.Vue(k).assis[k];
    return n && e.dans == s.Vue(k).vehicule[n].lo && e.siege == siege ? static_cast<int>(n) : 0;
}

// La voiture garee devant la maison existe deja dans les quatre mondes : elle n'est pas creee une seconde fois. Trois joueurs dedans, une longue
// route, puis le conducteur descend et un passager prend le volant.
void Ensemble(Soiree& s) {
    const Etre& histoire = s.P(0).monde.etres[10];
    s.Poser(0, Porte(histoire, -1.6f)), s.Poser(1, Porte(histoire)), s.Poser(2, Porte(histoire, 1.6f, -0.6f)), s.Poser(3, {90, 95, 30});
    s.Passe(2000);
    s.P(0).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(1500);
    const int n = Dedans(s, 0, ve::kVolant);
    CHECK(n > 0 && n % kPcs == 0);
    if (!n) return;
    const auto numero = static_cast<std::uint32_t>(n);
    // Script a trous : le joueur 4 vient d'etre deplace de vingt metres d'un coup. Chez qui le menu se tait a ce moment-la, sa copie part plus tard et finit
    // en marchant : sa place se juge quatre dixiemes plus tard, au meme seuil, sans rien decaler dans la suite.
    const bool trous = s.P(0).monde.passage == Passage::kTrous;
    CHECK(s.Pareil("un joueur au volant", 0.8f, 1.5f, trous ? 3 : -1));
    if (trous) s.cable.Dans(400, [&s] {
        for (int k = 0; k < 3; ++k) { const Etre* e = s.P(k).monde.Lui(s.Vue(k).pantin[3]); CHECK(e && ve::Long(ve::Moins(e->pos, s.Joueur(3).pos)) <= 0.8f); }
    });
    for (int k = 0; k < kPcs; ++k) CHECK(s.Vue(k).vehicule[numero].lo == 10 && s.P(k).monde.Voitures(kHistoire) == 1 && s.P(k).monde.ANous(true) == 0);
    s.Appuyer(1);
    s.Passe(800);
    CHECK(Dedans(s, 1, 0) == n && s.Pareil("deux joueurs dans la voiture"));
    CHECK(s.P(0).monde.contactsFiltres>0 && s.P(1).monde.contactsFiltres>0);
    s.P(2).fenetre = true;  // la fenetre du menu est ouverte : la touche n'est pas pour le jeu
    s.Appuyer(2);
    s.Passe(500);
    CHECK(!s.Joueur(2).dans);
    s.P(2).fenetre = false;
    s.Passe(200);
    s.Appuyer(2);
    s.Passe(800);
    CHECK(Dedans(s, 2, 2) == n && s.Pareil("trois joueurs dans la voiture") && s.Fautes("monter"));

    int assises[kPcs] = {};
    for (int k = 0; k < kPcs; ++k) assises[k] = s.P(k).monde.assises;
    s.P(0).roule = 20, s.P(0).vire = 0.25f;
    s.Passe(2000);
    s.mesurer = true;
    s.Passe(10000);
    s.mesurer = false;
    s.P(0).roule = s.P(0).vire = 0;
    s.Passe(2500);
    CHECK(s.Pareil("apres la route") && s.Fautes("la route") && s.pireAssis < 1.5f && s.pireRetard < 700);
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.assises == assises[k]);  // personne n'est rassis en route
    // un choc entre joueurs de la meme voiture ne compte pas : le jeu de chacun s'en charge deja
    s.Frapper(0, 1, 40);
    s.Passe(800);
    CHECK(s.Joueur(1).sante == 200);

    // chez le quatrieme, un passager est ejecte, et le jeu refuse de l'asseoir : on essaie encore, mais pas a chaque image
    s.Poser(3, ve::Plus(s.Joueur(1).pos, {12, 8, 0}));  // 1.16 : de pres ; a plus de 80 m, une copie ne recoit plus d'ordre de siege
    s.Passe(1500);
    Monde& m = s.P(3).monde;
    const std::uint64_t lui = s.Vue(3).pantin[1].lo;
    m.etres[lui].dans = 0, m.etres[lui].siege = ve::kAucunSiege;
    m.pasAssis = true;
    s.Passe(9000);
    CHECK(m.refusees >= 3 && m.refusees <= 6);
    m.pasAssis = false;
    s.Passe(11000);
    CHECK(m.etres[lui].dans == 10 && m.etres[lui].siege == 0 && s.Pareil("rassis") && s.Fautes("un siege pris"));

    s.P(0).monde.Descendre(Monde::moi);
    s.Passe(1500);
    CHECK(!s.Vue(1).assis[0] && s.Pareil("le conducteur est descendu"));
    s.Appuyer(1);
    s.Passe(800);
    CHECK(Dedans(s, 1, ve::kVolant) == n && s.Pareil("le passager a pris le volant"));
    s.P(1).roule = 15, s.P(1).vire = -0.2f;
    s.Passe(5000);
    s.P(1).roule = s.P(1).vire = 0;
    s.Poser(3, ve::Plus(s.Joueur(1).pos, {12, 8, 0}));  // 1.16 : il vient voir de pres ; a plus de 80 m, une copie a pied ne se corrige plus (AuLoin)
    s.P(2).monde.Descendre(Monde::moi);
    s.Passe(2500);
    CHECK(s.Pareil("le nouveau conducteur a roule") && s.Fautes("le volant change de mains"));
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.Voitures(kHistoire) == 1);
}

// Deux joueurs prennent au meme instant la meme voiture garee, chacun dans son monde : l'un conduit, l'autre devient passager.
void Ensemble2(Soiree& s) {
    const Etre& rouge = s.P(2).monde.etres[11];
    s.Poser(2, Porte(rouge, -1.6f)), s.Poser(3, Porte(rouge, -1.6f, 1.0f));
    s.Passe(2000);
    s.P(2).monde.Monter(Monde::moi, 11, ve::kVolant);
    s.Passe(15);
    s.P(3).monde.Monter(Monde::moi, 11, ve::kVolant);
    s.Passe(3000);
    const std::uint32_t n = s.Vue(2).assis[2];
    CHECK(n && s.Vue(3).assis[3] == n && s.Joueur(2).siege != s.Joueur(3).siege && std::min(s.Joueur(2).siege, s.Joueur(3).siege) == ve::kVolant);
    CHECK(s.Pareil("la meme voiture au meme instant") && s.Fautes("la meme voiture au meme instant"));
    for (int k = 0; k < kPcs; ++k) CHECK(s.Vue(k).vehicule[n].lo == 11 && s.P(k).monde.Voitures(kRouge) == 2 && !s.P(k).monde.ANous(true));  // celle d'a cote n'a pas bouge
}

// Un joueur part, puis revient : son monde est rendu, et il retrouve chacun a sa place, y compris ceux qui etaient deja en voiture.
void PartirRevenir(Soiree& s) {
    s.P(1).roule = 10;
    s.Quitter(2);
    s.Passe(1500);
    CHECK(s.Propre(2, "apres son depart") && s.Pareil("le joueur 3 est parti"));
    for (int k : {0, 1, 3}) CHECK(s.P(k).monde.ANous(false) == 2 && !s.Vue(k).assis[2]);
    s.Passe(3000);
    CHECK(s.Rejoindre(2));
    s.Passe(4000);
    s.P(1).roule = 0;
    s.Passe(2500);
    CHECK(s.Pareil("le joueur 3 est revenu") && s.Fautes("partir et revenir") && Dedans(s, 1, ve::kVolant));
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.ANous(false) == 3 && s.P(k).monde.Voitures(kRouge) == 2);
}

// Il meurt au volant : son personnage meurt dans la voiture, personne ne le rassied ; il revient a pied, la voiture reste la, vide.
void MortAuVolant(Soiree& s) {
    const std::uint32_t n = s.Vue(1).assis[1];
    const std::uint64_t voiture = s.Joueur(1).dans;
    CHECK(n && voiture);
    // 1.16 : il meurt pres des autres. A plus de 80 m, plus rien n'est ecrit a sa copie : elle s'en va (AuLoin).
    s.Poser(0, {140, 125, 30});
    Etre& sienne = s.P(1).monde.etres[voiture];
    s.P(1).roule = 20;
    CHECK(s.Jusque(30000, [&] {
        const V3 d = ve::Moins({140, 112, 30}, sienne.pos);
        sienne.cap = std::atan2(-d.x, d.y);
        return ve::Long(d) < 30;
    }));
    s.P(1).roule = 12;
    s.Passe(1500);
    Etre& e = s.Joueur(1);
    e.mort = true, e.sante = 0;
    s.P(1).roule=0;  // fin de la conduite, l'accelerateur ne reste pas enfonce pour le prochain essai
    s.Passe(800);
    s.P(1).monde.etres[voiture].vit = {};
    s.Passe(2500);
    CHECK(s.Pareil("mort au volant"));
    // chez l'hote, son corps a glisse dehors : un mort ne se rassied pas
    Etre* const corps = s.P(0).monde.Lui(s.Vue(0).pantin[1]);
    CHECK(corps && corps->mort);
    if (corps && corps->dans) s.P(0).monde.Descendre(s.Vue(0).pantin[1].lo);
    s.Passe(1500);
    CHECK(corps && corps->mort && !corps->dans);
    s.P(1).monde.Descendre(Monde::moi);
    e.mort = false, e.sante = 200;
    s.Poser(1, {90, 70, 30});
    s.Passe(3000);
    CHECK(s.Pareil("revenu a pied") && s.Fautes("mourir au volant"));
    const V3 la = s.P(1).monde.etres[voiture].pos;
    for (int k = 0; k < kPcs; ++k) {
        const Etre* v = s.P(k).monde.Lui(s.Vue(k).vehicule[n]);
        CHECK(v && !s.P(k).monde.Assis(s.Vue(k).vehicule[n].lo, ve::kVolant) && ve::Long(ve::Moins(v->pos, la)) < 1.5f && s.P(k).monde.ANous(false) == 3);
    }
}

// La liaison d'un joueur se coupe six secondes pendant qu'il roule. L'hote l'a oublie ; il revient, et sa voiture n'est pas en double.
void Coupure(Soiree& s) {
    Pc& p = s.P(3);
    s.P(2).monde.Descendre(Monde::moi);
    s.Passe(1500);
    if (s.Joueur(3).siege != ve::kVolant) s.Appuyer(3);
    s.Passe(1000);
    CHECK(Dedans(s, 3, ve::kVolant));
    p.roule = 12, p.vire = 0.1f;
    s.Passe(1500);
    s.cable.Couper(3, 6000);
    s.Passe(5000);
    for (int k : {0, 1, 2}) CHECK(!s.Vue(k).pantin[3].lo && !s.Vue(k).assis[3]);
    s.Passe(5000);
    p.roule = p.vire = 0;
    // En mode stable, une voiture occupee n'est jamais deplacee d'un coup : quatre-vingts metres de retard se rattrapent en roulant, a allure bornee.
    s.Passe(hnh_online::ModeStable() ? 16000 : 3000);
    CHECK(s.Pareil("apres la coupure") && s.Fautes("la coupure") && Dedans(s, 3, ve::kVolant));
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.Voitures(kRouge) == 2 && s.Montres(k) == 3);
}

// Le passager d'une voiture qui roule perd sa liaison. Chez lui, la voiture s'arrete ; revenu, il y est encore, seul, loin des autres : tous le
// voient la, et lui voit l'autre voiture rouler. Un ami le rejoint. Puis il descend, et retrouve le conducteur.
void PassagerCoupe(Soiree& s) {
    s.Poser(2, Porte(s.P(2).monde.etres[11]));
    s.Passe(1500);
    s.Appuyer(2);
    s.Passe(1000);
    CHECK(Dedans(s, 2, 0) && Dedans(s, 2, 0) == Dedans(s, 3, ve::kVolant) && s.Pareil("un passager monte"));
    s.P(3).roule = 12;
    s.Passe(1000);
    s.cable.Couper(2, 6000);
    s.Passe(8000);
    s.P(3).roule = 0;
    s.Passe(4000);
    CHECK(s.Pareil("le passager est revenu") && s.Fautes("le passager coupe") && Dedans(s, 2, 0) && s.Vue(2).assis[2] != s.Vue(3).assis[3]);
    // un ami monte derriere, puis il prend le volant
    const Etre* sienne = s.P(0).monde.Lui(s.Vue(0).vehicule[s.Vue(2).assis[2]]);
    CHECK(sienne != nullptr);
    if (!sienne) return;
    s.Poser(0, Porte(*sienne));
    s.Passe(1500);
    s.Appuyer(0);
    s.Passe(1500);
    CHECK(Dedans(s, 0, 2) && Dedans(s, 0, 2) == Dedans(s, 2, 0) && s.Pareil("un ami le rejoint"));
    s.Appuyer(2);
    s.Passe(1500);
    CHECK(Dedans(s, 0, 2) && Dedans(s, 0, 2) == Dedans(s, 2, ve::kVolant) && s.Pareil("il prend le volant") && s.Fautes("un ami le rejoint"));
    s.P(0).monde.Descendre(Monde::moi);
    s.P(2).monde.Descendre(Monde::moi);
    s.Passe(1500);
    const Etre* la = s.P(2).monde.Lui(s.Vue(2).vehicule[s.Vue(3).assis[3]]);  // la voiture du conducteur, dans le monde du passager
    CHECK(la != nullptr);
    if (!la) return;
    s.Poser(2, Porte(*la));
    s.Passe(1500);
    s.Appuyer(2);
    s.Passe(1500);
    CHECK(Dedans(s, 2, 0) && s.Vue(2).assis[2] == s.Vue(3).assis[3] && s.Pareil("de nouveau dans la meme voiture") && s.Fautes("le passager revient"));
}

// Un taxi : un personnage du jeu conduit, le joueur est derriere. Les autres voient rouler la voiture, et lui au volant ; chez lui, personne ne
// change de place. Un ami monte avec lui.
void Taxi(Soiree& s) {
    Monde& m = s.P(1).monde;
    m.Naitre(70, true, kTaxi, {90, 110, 30}, 0.2f);
    ++s.P(1).debut;
    m.Monter(20, 70, ve::kVolant);
    m.Monter(Monde::moi, 70, 1);
    s.seul[1] = true;
    s.Passe(2500);
    CHECK(s.Pareil("un taxi") && s.P(0).monde.Voitures(kTaxi) == 1 && s.P(0).monde.ANous(true));
    const Etre* la = s.P(0).monde.Lui(s.Vue(0).vehicule[s.Vue(1).assis[1]]);
    if (!la) return;
    s.Poser(0, Porte(*la));
    s.Passe(1500);
    s.Appuyer(0);
    s.Passe(1000);
    CHECK(Dedans(s, 0, 0) && s.Pareil("un ami dans le taxi"));
    Etre& taxi = m.etres[70];
    taxi.vit = {-std::sin(taxi.cap) * 14, std::cos(taxi.cap) * 14, 0};
    s.Passe(9000);
    taxi.vit = {};
    s.Passe(2500);
    CHECK(s.Pareil("apres le taxi") && s.Fautes("le taxi") && s.Joueur(1).siege == 1 && m.Assis(70, ve::kVolant) == 20 && m.Assis(70, 0) == s.Vue(1).pantin[0].lo);
    CHECK(ve::Long(ve::Moins(s.Joueur(0).pos, taxi.pos)) < 1.5f);
    m.Descendre(20);  // le chauffeur s'en va : chacun est vu a sa vraie place
    s.seul[1] = false;
    s.Passe(2500);
    CHECK(s.Pareil("un taxi sans chauffeur") && Dedans(s, 1, 1) && Dedans(s, 0, 0));
    s.P(0).monde.Descendre(Monde::moi);
    m.Descendre(Monde::moi);
    s.Passe(2500);
    CHECK(s.Pareil("descendus du taxi") && s.Fautes("descendus du taxi"));
}

// Au volant, il charge une autre sauvegarde : son monde est tout neuf, il revient a pied. Les autres ne le croient pas reste au volant. `muet` : le
// garde-fou arrete les scripts pendant l'ecran de chargement, le menu n'est meme plus appele. Les coups et les tirs de ce moment-la sont perdus :
// au retour, ils ne blessent pas et ne se voient pas.
void Recharger(Soiree& s, int k, bool muet) {
    Pc& p = s.P(k);
    if (const int lui = (k + 1) % kPcs; !s.P(lui).monde.Lui(s.Vue(lui).pantin[k])) {  // au volant loin de cet ami, il n'y a pas de copie a frapper
        s.Poser(lui, ve::Plus(s.Joueur(k).pos, {4, -6, 0}));
        s.Passe(4000);
    }
    (muet ? p.muet : p.charge) = true;
    p.roule = p.vire = p.marche = p.tourne = 0;
    const int ami = (k + 1) % kPcs, blessures = p.monde.blessures, balles = p.monde.balles;
    Etre& tireur = s.Joueur(ami);
    tireur.arme = kPistolet, tireur.tire = true;
    s.Frapper(ami, k, 30);
    s.Passe(500);
    s.Frapper(ami, k, 30);
    CHECK(p.monde.balles <= balles + 1);
    s.Peupler(k);
    s.Passe(1000);
    tireur.tire = false;
    if (!k) {  // l'hote ne repond pas : un joueur demande un siege, se lasse et s'en va. Au retour de l'hote, il n'y est pas assis de force
        const Etre* v = s.P(1).monde.Lui(s.Vue(1).vehicule[s.Vue(2).assis[2]]);
        CHECK(v && !s.Joueur(1).dans);
        if (v) s.Poser(1, Porte(*v, 1.6f, -0.6f));
        s.Passe(300);
        s.Appuyer(1);
        s.Passe(2000);
        s.Poser(1, {90, 70, 30});
    }
    s.Passe(5000);
    p.charge = p.muet = false;
    s.Passe(5000);
    CHECK(s.Joueur(k).sante == 200 && p.monde.blessures == blessures && p.monde.balles <= balles + 1 && !s.Joueur(1).dans);
    CHECK(!s.Joueur(k).dans && s.Pareil("une autre sauvegarde") && s.Fautes("une autre sauvegarde") && s.Montres(k) == 3);
}

// Il change de personnage : son corps est refait, a sa place, meme en voiture.
void ChangerDePersonnage(Soiree& s, int k) {
    s.Joueur(k).modele ^= 0xFFFF;
    s.Passe(4000);
    CHECK(s.Pareil("un autre personnage") && s.Fautes("un autre personnage"));
    for (int j = 0; j < kPcs; ++j) CHECK(s.Montres(j) == 3 && s.P(j).monde.modeles == 0);
}

// Chez le conducteur seulement, un personnage de l'histoire est assis a cote de lui. Un ami prend ce siege : le personnage garde sa place, l'ami est
// vu derriere. Le personnage parti, l'ami est vu a sa vraie place.
void Compagnon(Soiree& s) {
    CHECK(Dedans(s, 3, ve::kVolant));
    Monde& m = s.P(3).monde;
    const std::uint64_t voiture = s.Joueur(3).dans;
    m.Monter(20, voiture, 0);
    const Etre* la = s.P(1).monde.Lui(s.Vue(1).vehicule[s.Vue(3).assis[3]]);
    CHECK(la != nullptr);
    if (!la) return;
    s.Poser(1, Porte(*la));
    s.Passe(1500);
    s.Appuyer(1);
    s.Passe(1500);
    CHECK(Dedans(s, 1, 0) && m.Assis(voiture, 0) == 20 && s.Pareil("un compagnon a cette place") && s.Fautes("un compagnon"));
    m.Descendre(20);
    s.Passe(1500);
    CHECK(Dedans(s, 1, 0) && s.Pareil("le compagnon est parti") && s.Fautes("le compagnon est parti"));
    Monde& sien = s.P(1).monde;
    sien.Descendre(Monde::moi);
    s.Passe(2000);
    // et si c'est chez l'ami que quelqu'un est a cette place : il prend celle de derriere, pour tout le monde
    const std::uint64_t copie = s.Vue(1).vehicule[s.Vue(3).assis[3]].lo;
    sien.Monter(20, copie, 0);
    s.Poser(1, Porte(sien.etres[copie]));
    s.Passe(1500);
    s.Appuyer(1);
    s.Passe(1500);
    CHECK(Dedans(s, 1, 2) && sien.Assis(copie, 0) == 20 && s.Pareil("quelqu'un a cette place, chez l'ami") && s.Fautes("quelqu'un a cette place"));
    sien.Descendre(20);
    sien.Descendre(Monde::moi);
    // le conducteur est en mission : la place a cote de lui reste a son compagnon, l'ami monte derriere
    static bool enMission = true;
    s.P(3).partie.mission = [](const Ref&) { return enMission; };
    s.Passe(2500);
    s.Poser(1, Porte(sien.etres[copie]));
    s.Passe(300);
    s.Appuyer(1);
    s.Passe(1500);
    CHECK(Dedans(s, 1, 2) && s.Pareil("le conducteur est en mission") && s.Fautes("le conducteur est en mission"));
    enMission = false;
    sien.Descendre(Monde::moi);
    s.Passe(2000);
    CHECK(s.Pareil("l'ami est descendu") && s.Fautes("l'ami est descendu"));
}

// Deux amis echangent leurs places pendant qu'un troisieme est en pause. A son retour, chez lui, chacun des deux occupe la place de l'autre.
void Echange(Soiree& s) {
    CHECK(Dedans(s, 3, ve::kVolant));
    const auto voiture = [&s](int k) { return s.Vue(k).vehicule[s.Vue(3).assis[3]].lo; };
    s.Poser(0, Porte(s.P(0).monde.etres[voiture(0)]));
    s.Passe(1500);
    s.Appuyer(0);
    s.Passe(1000);
    s.Poser(1, Porte(s.P(1).monde.etres[voiture(1)], 1.6f, -0.6f));
    s.Passe(1500);
    s.Appuyer(1);
    s.Passe(1500);
    CHECK(Dedans(s, 0, 0) && Dedans(s, 1, 2) && s.Pareil("avant l'echange"));
    s.P(2).muet = true;
    s.P(0).monde.Descendre(Monde::moi);
    s.Passe(2500);
    s.P(1).monde.Monter(Monde::moi, voiture(1), 0);
    s.Passe(2500);
    s.Poser(0, Porte(s.P(0).monde.etres[voiture(0)], 1.6f, -0.6f));
    s.Passe(1000);
    s.Appuyer(0);
    s.Passe(2000);
    s.P(2).muet = false;
    s.Passe(4000);
    CHECK(Dedans(s, 1, 0) && Dedans(s, 0, 2) && s.Pareil("apres l'echange") && s.Fautes("l'echange"));
    for (int k : {0, 1}) s.P(k).monde.Descendre(Monde::moi);
    s.Passe(2500);
    CHECK(s.Pareil("descendus apres l'echange") && s.Fautes("descendus apres l'echange"));
}

// Le conducteur descend, et son passager appuie aussitot : chez lui, le conducteur est encore en train de sortir. Il prend quand meme le volant.
void VolantAussitot(Soiree& s) {
    CHECK(Dedans(s, 3, ve::kVolant));
    const std::uint64_t voiture = s.Joueur(3).dans, copie = s.Vue(1).vehicule[s.Vue(3).assis[3]].lo;
    s.Poser(1, Porte(s.P(1).monde.etres[copie]));
    s.Passe(1500);
    s.Appuyer(1);
    s.Passe(1500);
    CHECK(Dedans(s, 1, 0));
    s.P(3).monde.Descendre(Monde::moi);
    s.Passe(300);
    CHECK(s.P(1).monde.Assis(copie, ve::kVolant) == s.Vue(1).pantin[3].lo);  // il en sort encore
    s.Appuyer(1);
    s.Passe(1200);
    CHECK(Dedans(s, 1, ve::kVolant) && s.Pareil("le volant, aussitot") && s.Fautes("le volant, aussitot"));
    // Un redemarrage est aussi teste explicitement, avec le nouveau pilote.
    s.P(1).roule=12;
    s.Passe(1500);
    CHECK(Dedans(s,1,ve::kVolant) && s.Pareil("apres reprise et acceleration") && s.Fautes("apres reprise et acceleration"));
    s.P(1).roule=0;
    s.Passe(2500);
    CHECK(s.Pareil("stationnement apres reprise") && s.Fautes("stationnement apres reprise"));
    s.P(1).monde.Descendre(Monde::moi);
    s.Passe(2500);
    s.P(3).monde.Monter(Monde::moi, voiture, ve::kVolant);
    s.Passe(2500);
    CHECK(Dedans(s, 3, ve::kVolant) && s.Pareil("chacun chez soi") && s.Fautes("chacun chez soi"));
}

// Neuf voitures l'une apres l'autre : il n'a que huit numeros, la neuvieme prend celui de la premiere.
void NeufVoitures(Soiree& s) {
    Monde& m = s.P(0).monde;
    const auto modele = [](int k) { return 0xC0DE0000ull + static_cast<unsigned>(k); };
    for (int k = 0; k < 9; ++k) {
        m.Naitre(60 + static_cast<unsigned>(k), true, modele(k), {80.0f - 6 * static_cast<float>(k), 120, 30}, 0.1f);
        ++s.P(0).debut;
        m.Monter(Monde::moi, 60 + static_cast<unsigned>(k), ve::kVolant);
        s.Passe(1500);
        CHECK(Dedans(s, 0, ve::kVolant) && Dedans(s, 0, ve::kVolant) % kPcs == 0);
        m.Descendre(Monde::moi);
        s.Passe(700);
    }
    s.Passe(2500);
    CHECK(s.Pareil("neuf voitures") && s.Fautes("neuf voitures"));
    for (int k : {1, 2, 3}) CHECK(s.P(k).monde.Voitures(modele(0)) == 0 && s.P(k).monde.Voitures(modele(1)) == 1 && s.P(k).monde.Voitures(modele(8)) == 1);
}

// Le moteur du joueur peut rendre le vehicule en cours d'entree plus tard que
// le debut de l'action. Un occupant existant garde toujours sa place.
void PassagerProtege() {
    const auto banc=std::make_unique<Soiree>();
    auto& s=*banc;
    SeVoir(s);
    auto& h=s.P(0).monde;
    auto& a=s.P(1).monde;
    auto& b=s.P(2).monde;
    auto& d=s.P(3).monde;
    s.Poser(0,Porte(h.etres[10],-1.6f));
    for (int j:{1,2,3}) s.Poser(j,Porte(h.etres[10]));
    s.Passe(1500);
    h.Monter(Monde::moi,10,ve::kVolant);
    s.Passe(1600);
    const int numero=Dedans(s,0,ve::kVolant);
    CHECK(numero>0 && a.gardes>0 && !h.gardes);
    // F de l'invite et entree manette d'un autre a la meme portiere.
    a.dureePorte=2300;
    a.touches.insert('F');
    b.manette=true;
    s.Passe(250);
    CHECK(a.Moi().approche==10 && !a.Moi().dans && a.animeMoi==1 && b.animeMoi==1);
    CHECK(h.Moi().dans==10 && h.Moi().siege==ve::kVolant && !h.Moi().sortA);
    s.Passe(1600);
    CHECK(!a.Moi().dans && a.Moi().approche==10 && s.Vue(1).assis[1]==static_cast<unsigned>(numero));
    s.Passe(1100);
    a.touches.erase('F');
    CHECK(a.Moi().dans==10 && b.Moi().dans==10 && a.Moi().siege!=b.Moi().siege &&
          a.Moi().siege>=0 && b.Moi().siege>=0 && a.animeMoi==1 && b.animeMoi==1);
    CHECK(h.animeAutres==2 && s.Pareil("deux entrees simultanees") && s.Fautes("deux entrees simultanees"));
    // Une action de prise du volant a deja commence dans le jeu, avant notre tour.
    d.Moi().approche=10;
    d.Moi().versSiege=ve::kVolant;
    d.Moi().entreA=d.ms+700;
    s.Passe(2700);  // le PC de a garde un delai de portiere de 2,3 secondes pour ses copies aussi
    CHECK(d.annulations==1 && d.animeMoi==1 && d.Moi().dans==10 && d.Moi().siege>=0);
    CHECK(Dedans(s,0,ve::kVolant)==numero && s.Pareil("entree native") && s.Fautes("entree native"));
    // Une place indisponible sur ce PC ne devient jamais une ejection.
    d.Descendre(Monde::moi);
    s.Passe(2300);
    for (int i=0;i<3;++i) if (!d.Assis(10,i)) d.Monter(20,10,i);
    d.touches.insert('F'); s.Passe(600); d.touches.erase('F');
    CHECK(!d.Moi().dans && !d.Moi().approche && d.animeMoi==1 && !d.etres[20].sortA);
    CHECK(d.Assis(10,ve::kVolant)==s.Vue(3).pantin[0].lo);
    d.Descendre(20);
    s.Poser(3,Porte(h.etres[10]));
    s.Passe(1000);
    // Une animation bloquee : deux secondes et demie, puis il est assis directement a la place que l'hote lui a donnee, et personne n'en bouge.
    d.dureePorte=10000;
    s.Appuyer(3); s.Passe(2300);
    CHECK(!d.Moi().dans && d.Moi().approche==10 && d.annulations==1 && d.animeMoi==2);
    s.Passe(1000);
    CHECK(d.Moi().dans==10 && d.Moi().siege>=0 && !d.Moi().approche && d.annulations==2 && d.animeMoi==2);
    CHECK(s.Vue(0).assis[3]==static_cast<unsigned>(numero) && Dedans(s,0,ve::kVolant)==numero && s.Pareil("entree directe") && s.Fautes("entree directe"));
    d.Descendre(Monde::moi);s.Passe(2400);
    CHECK(!s.Vue(0).assis[3] && !s.Vue(3).assis[3]);
    if(hnh_online::ModeStable()){
        // Entrée demandée explicitement à côté de la portière. Le siège est
        // vérifié chez le passager, le conducteur et les deux autres joueurs.
        s.Poser(3,Porte(h.etres[10]));s.Passe(800);
        d.touches.insert(0x10);s.Appuyer(3);d.touches.erase(0x10);s.Passe(3000);
        CHECK(d.Moi().dans==10 && d.Moi().siege>=0 && d.animeMoi==2);
        CHECK(Dedans(s,0,ve::kVolant)==numero && s.Pareil("passager direct") && s.Fautes("passager direct"));
        d.Descendre(Monde::moi);s.Passe(2400);
        CHECK(!s.Vue(0).assis[3] && !s.Vue(3).assis[3]);
    }
    // Les deux passagers ne demandent pas le volant par accident en changeant de place.
    const int place=a.Moi().siege;
    a.touches.insert(0x10); s.Appuyer(1); a.touches.erase(0x10);
    s.Passe(1350);
    CHECK(a.Moi().siege>=0 && a.Moi().siege!=place && a.Moi().siege!=b.Moi().siege &&
          Dedans(s,0,ve::kVolant)==numero && s.Pareil("changement de siege a bord"));
    // Meme G en meme temps que l'ancien conducteur ouvre sa portiere.
    h.Descendre(Monde::moi);
    s.Appuyer(1);
    s.Passe(1800);
    CHECK(Dedans(s,1,ve::kVolant)==numero && b.Moi().siege>=0 && !h.Moi().dans &&
          s.Pareil("G au premier instant de la sortie") && s.Fautes("reprise apres sortie"));
    // Le conducteur gare peut volontairement laisser le volant libre.
    a.touches.insert(0x10); s.Appuyer(1); a.touches.erase(0x10); s.Passe(1400);
    CHECK(a.Moi().siege>=0 && a.Moi().dans==10 && !a.Assis(10,ve::kVolant) && s.Pareil("volant laisse libre"));
    s.Appuyer(2); s.Passe(1400);
    CHECK(Dedans(s,2,ve::kVolant)==numero && a.Moi().siege>=0 && s.Pareil("nouveau conducteur"));
    // Deux voitures distinctes cote a cote, pas de fusion.
    for (int j=0;j<4;++j) s.P(j).monde.etres[11].pos=ve::Plus(h.etres[10].pos,{4.2f,0,0});
    h.Monter(Monde::moi,11,ve::kVolant);
    bool contact=false;
    for (int i=0;i<18;++i) {
        s.Passe(100);
        contact|=s.P(0).vehicules.contactsVehicules>0;
    }
    CHECK(contact==hnh_online::ModeStable() && (h.contactsAutos>0)==hnh_online::ModeStable());
    CHECK(h.Assis(10,ve::kVolant)==s.Vue(0).pantin[2].lo && b.Assis(11,ve::kVolant)==s.Vue(2).pantin[0].lo);
    CHECK(Dedans(s,0,ve::kVolant) && Dedans(s,0,ve::kVolant)!=numero && Dedans(s,2,ve::kVolant)==numero);
    CHECK(s.Fautes("deux voitures voisines"));
    for (int j=3;j>=0;--j) s.Quitter(j);
}

// Avec la touche du jeu, il tire le conducteur dehors et prend sa place ; mais ce conducteur est un joueur. Il se retrouve a cote de lui.
void Arracher(Soiree& s) {
    CHECK(Dedans(s, 3, ve::kVolant));
    Monde& m = s.P(1).monde;
    const std::uint64_t voiture = s.Vue(1).vehicule[s.Vue(3).assis[3]].lo;
    s.Poser(1, Porte(m.etres[voiture], -1.6f));
    s.Passe(2000);
    m.Descendre(s.Vue(1).pantin[3].lo);
    m.Monter(Monde::moi, voiture, ve::kVolant);
    s.Passe(3000);
    m.maVoiture = 0;  // un instant, il etait au volant d'une voiture qu'un autre conduit
    CHECK(Dedans(s, 1, 0) && Dedans(s, 1, 0) == Dedans(s, 3, ve::kVolant) && s.Pareil("le volant arrache") && s.Fautes("le volant arrache"));
    m.Descendre(Monde::moi);
    s.Passe(2000);
    CHECK(s.Pareil("redescendu") && s.Fautes("redescendu"));
}

// Il s'en va a pres d'un kilometre : sa voiture disparait chez les autres, et revient avec lui, une seule fois.
void Loin(Soiree& s) {
    Pc& p = s.P(3);
    CHECK(Dedans(s, 3, ve::kVolant));
    p.roule = 60;
    s.Passe(16000);
    p.roule = 0;
    s.Passe(1500);
    // 1.16 : trop loin pour un ordre, son corps s'en va avec la voiture ou il est assis. Il en aura un neuf en revenant.
    for (int k : {0, 1, 2}) CHECK(s.P(k).monde.Voitures(kVerte) == 0 && s.P(k).monde.ANous(false) == (hnh_online::ModeStable() && !s.Vue(k).pantin[3].lo ? 2 : 3));
    s.P(3).monde.etres[s.Joueur(3).dans].cap += 3.14159f;
    p.roule = 60;
    s.Passe(16000);
    p.roule = 0;
    s.Passe(4000);
    for(int k: {0,1,2}) {
        const Etre* distant=s.P(k).monde.Lui(s.Vue(k).pantin[3]);
        if(distant)std::printf("  retour veloce PC %d : ecart %.3f m, vitesse residuelle %.3f m/s\n",k+1,
            ve::Long(ve::Moins(distant->pos,s.Joueur(3).pos)),ve::Long(distant->vit));
    }
    CHECK(s.Pareil("revenu de loin") && s.Fautes("loin"));
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.Voitures(kVerte) == 1);
}

// Son point sur la carte de quelqu'un : porte par sa copie, ou pose a sa position.
V3 SonPoint(Soiree& s, int k, int j) {
    const auto& p = s.P(k).carte.points[static_cast<std::size_t>(j)];
    if (!p.tenu.blip) return {1e6f, 0, 0};
    if (p.etat != hnh_online::carte::Etat::kPres) return {p.tenu.ou.x, p.tenu.ou.y, p.tenu.ou.z};
    const Etre* e = s.P(k).monde.Lui(p.porteur);
    return e ? e->pos : V3{1e6f, 0, 0};
}
// A plus de 80 m des autres, il marche, monte en voiture, s'en va a pres d'un kilometre et revient : son point le suit sur leur carte tout du long, et
// personne ne reste plante la ou il etait.
void PartirDeLoin() {
    if (!hnh_online::ReperesPermis() || !hnh_online::ModeStable()) return;
    for (const float distance : {130.0f, 280.0f, 500.0f}) {
        const auto banc = std::make_unique<Soiree>();
        Soiree& s = *banc;
        SeVoir(s);
        Monde& d = s.P(3).monde;
        Etre& sienne = d.etres[10];
        sienne.pos = ve::Plus(s.Joueur(0).pos, {distance, 0, 0});
        sienne.cap = -1.5707963f;  // vers les x qui montent : il s'eloigne
        s.Poser(3, Porte(sienne, -1.6f));
        s.Passe(20000);
        // au pire, chez les trois autres : de son point a lui, et de sa copie a lui. En partant, sa copie a deux secondes pour s'en aller.
        const auto suivre = [&](const char* quoi, int demi, float permis) {
            float point = 0, copie = 0;
            for (int n = 0; n < demi; ++n) {
                s.Passe(500);
                for (int k : {0, 1, 2}) {
                    point = std::max(point, ve::Long(ve::Moins(SonPoint(s, k, 3), s.Joueur(3).pos)));
                    if (const Etre* c = s.P(k).monde.Lui(s.Vue(k).pantin[3])) copie = std::max(copie, ve::Long(ve::Moins(c->pos, s.Joueur(3).pos)));
                }
            }
            if (point > permis || copie > permis) std::printf("  a quatre, parti de %.0f m, %s : son point est a %.1f m de lui, sa copie a %.1f m\n", distance, quoi, point, copie);
            return point <= permis && copie <= permis;
        };
        CHECK(suivre("immobile", 4, 2));
        d.Monter(Monde::moi, 10, ve::kVolant);
        s.P(3).roule = 20;
        s.Passe(3000);
        CHECK(suivre("il s'en va", 70, 12));
        s.P(3).roule = 0;
        s.Passe(1000);
        CHECK(suivre("arrete au loin", 4, 3));
        sienne.cap += 3.14159265f;
        s.P(3).roule = 30;
        CHECK(s.Jusque(60000, [&] { return sienne.pos.x < s.Joueur(0).pos.x + 45; }));
        s.P(3).roule = 0;
        s.Passe(6000);
        CHECK(suivre("revenu", 4, 3) && s.Pareil("revenu pres des autres, au volant") && s.Fautes("parti de loin"));
        const Etre* conducteur = s.P(0).monde.Lui(s.Vue(0).pantin[3]);
        CHECK(conducteur && conducteur->dans && conducteur->dans == s.Vue(0).vehicule[s.Vue(0).assis[3]].lo && conducteur->siege == ve::kVolant);
    }
}

// Il quitte pendant que le jeu lui fabrique un personnage, puis une voiture : ils arrivent apres son depart, et sont retires.
void QuitterEnRoute(Soiree& s) {
    Monde& m = s.P(2).monde;
    s.Quitter(2);
    s.Passe(1500);
    CHECK(s.Propre(2, "avant de revenir"));
    m.creation = 2500;
    CHECK(s.Rejoindre(2) && s.Jusque(5000, [&] { return m.EnCours(false) > 0; }));
    s.Quitter(2);
    CHECK(s.P(2).partie.AFinir() && m.EnCours(false) > 0);
    s.Passe(6500);  // une voiture arrivee apres son depart reste trois secondes, puis elle est rendue : plus tot, le jeu la garderait pour toujours
    CHECK(s.Propre(2, "parti pendant la creation d'un personnage"));
    // une voiture que son monde n'a pas : le joueur 4 l'a fait apparaitre chez lui
    m.creation = 150;
    Monde& chez = s.P(3).monde;
    chez.Descendre(Monde::moi);
    chez.Naitre(50, true, kVerte, {110, 92, 30}, 0.7f);
    ++s.P(3).debut;
    chez.Monter(Monde::moi, 50, ve::kVolant);
    s.Passe(2500);
    CHECK(s.Pareil("une voiture neuve") && s.P(0).monde.Voitures(kVerte) == 1 && s.P(1).monde.Voitures(kVerte) == 1);
    m.creation = 2500;
    CHECK(s.Rejoindre(2) && s.Jusque(5000, [&] { return m.EnCours(true) > 0; }));
    s.Quitter(2);
    s.Passe(6500);
    CHECK(s.Propre(2, "parti pendant la creation d'une voiture") && s.Fautes("quitter en route"));
    m.creation = 150;
    CHECK(s.Rejoindre(2));
    s.Passe(4000);
    CHECK(s.Pareil("de nouveau quatre"));
}

// Un ami dont le menu est trafique, ou d'une autre version que le notre : ce qu'il envoie passe les bornes du reseau, et rien n'en est vrai. Son
// propre menu se tait ; c'est lui, ici, qui parle au reseau.
struct Tricheur {
    Soiree& s;
    const int k;
    HnhEtat e{};
    HnhVehicule v{};  // numero nul : il ne decrit aucune voiture
    std::uint32_t etatA = 0, voitureA = 0;
    const std::uint32_t debut;
    Tricheur(Soiree& soiree, int qui) : s(soiree), k(qui), debut(soiree.cable.ms) {
        s.P(k).muet = true;
        ve::Vers(e.pos, s.Joueur(k).pos);
        e.modele = s.Joueur(k).modele, e.drapeaux = HNH_VIVANT, e.sante = 1000, e.arme = kPoing;
        v.orientation[3] = 1, v.moteur = v.caisse = 1000;
    }
    ~Tricheur() {
        s.P(k).muet = false;
        if (s.cable.ms - debut > 10000) s.P(k).tu += s.cable.ms - debut;  // plus de cinq minutes de jeu d'un coup : un saut, que le menu ne compte pas
    }
    void Pendant(std::uint32_t duree) {
        for (std::uint32_t n = 0; n < duree; ++n) {
            if (s.cable.ms - etatA >= 33) etatA = s.cable.ms, s.cable.EnvoyerEtat(k, e);
            if (v.numero && s.cable.ms - voitureA >= 40) voitureA = s.cable.ms, s.cable.EnvoyerVehicule(k, v);
            s.Passe(1);
        }
    }
    void Monter(std::uint32_t numero, std::uint64_t modele, const V3& la, int siege, int passagers) {
        HnhEvenement m{};
        m.sorte = HNH_EV_MONTER, m.numero = numero, m.a = modele, m.b = ve::Ecrire({siege, k, passagers});
        ve::Vers(m.pos, la);
        CHECK(s.cable.EnvoyerEvenement(k, m) == 0);
        v.numero = siege == ve::kVolant ? numero : 0, v.modele = modele;
        ve::Vers(v.pos, la), ve::Vers(e.pos, la);
    }
    void Descendre(std::uint32_t numero, int siege) {
        HnhEvenement m{};
        m.sorte = HNH_EV_DESCENDRE, m.numero = numero, m.vers = kTous, m.b = ve::Ecrire({siege, k, 0});
        CHECK(s.cable.EnvoyerEvenement(k, m) == 0);
        v.numero = 0;
    }
};

// Son personnage est une voiture, un objet, ou rien que ce jeu connaisse ; sa voiture est un personnage, un objet, ou rien. Donnes tels quels a la
// fonction qui fait naitre, chacun arreterait le jeu des trois autres. Il prend mon apparence, une autre voiture remplace la sienne, et l'on y monte.
void FauxModeles(Soiree& s) {
    const std::uint64_t voiture = s.Joueur(3).dans;
    const V3 ici = s.Joueur(2).pos;  // celui-la est reste assis dans une voiture : les autres viennent a lui
    s.P(3).monde.Descendre(Monde::moi);
    s.Poser(0, ve::Plus(ici, {4, -6, 0})), s.Poser(1, ve::Plus(ici, {7, -6, 0}));
    s.Passe(2000);
    for (int k : {0, 1, 2}) s.P(k).monde.journal.clear();
    {
        Tricheur x(s, 3);
        ve::Vers(x.e.pos, ve::Plus(ici, {10, 0, 0}));
        x.e.arme = 0xBADu;  // et une arme que ce jeu n'a pas
        for (const std::uint64_t faux : {kVerte, kObjet, kInconnu}) {
            x.e.modele = faux;
            x.Pendant(4000);
            for (int k : {0, 1, 2}) {
                const Etre* lui = s.P(k).monde.Lui(s.Vue(k).pantin[3]);
                CHECK(lui && lui->modele == s.Joueur(k).modele && s.Corps(k) == 3 && !s.P(k).monde.modeles);
            }
        }
        CHECK(s.Fautes("un personnage qui n'en est pas un"));
        std::uint32_t numero = 31;  // un des siens
        V3 la = ve::Plus(ici, {14, 0, 0});
        for (const std::uint64_t faux : {kPassant, kObjet, kInconnu}) {
            x.Monter(numero -= 4, faux, la = ve::Plus(la, {0, 8, 0}), ve::kVolant, 3);
            x.Pendant(4000);
            for (int k : {0, 1, 2}) {
                const Etre* v = s.P(k).monde.Lui(s.Vue(k).vehicule[numero]);
                CHECK(v && v->voiture && v->aNous && Quoi(v->modele) == Sorte::kVoiture && s.P(k).monde.Assis(s.Vue(k).vehicule[numero].lo, ve::kVolant) == s.Vue(k).pantin[3].lo);
            }
        }
        CHECK(s.Fautes("une voiture qui n'en est pas une"));
        if (const Etre* v = s.P(1).monde.Lui(s.Vue(1).vehicule[numero])) s.Poser(1, Porte(*v));  // elle en remplace une autre : on y monte comme dans une vraie
        x.Pendant(1500);
        s.P(1).monde.touches.insert('G');
        x.Pendant(120);
        s.P(1).monde.touches.erase('G');
        x.Pendant(1500);
        CHECK(Dedans(s, 1, 0) == static_cast<int>(numero) && s.Vue(0).assis[1] == numero && s.Vue(2).assis[1] == numero);
        s.P(1).monde.Descendre(Monde::moi);
        x.Descendre(numero, ve::kVolant);
        x.Pendant(2500);
        x.Monter(numero, kInconnu, la, 14, 15);  // un siege que cette voiture n'a pas : il est assis sur un vrai
        x.Pendant(2500);
        for (int k : {0, 1, 2}) {
            const Etre* lui = s.P(k).monde.Lui(s.Vue(k).pantin[3]);
            CHECK(lui && lui->dans && lui->dans == s.Vue(k).vehicule[numero].lo && lui->siege >= 0 && lui->siege < 3);
            CHECK(s.P(k).monde.Lignes("n'est pas un personnage") == 3 && s.P(k).monde.Lignes("n'est pas une voiture") == 3);  // chaque refus se dit, une fois
        }
        CHECK(s.Fautes("un siege qui n'existe pas"));
    }
    s.Passe(3000);  // son vrai menu reprend la parole
    s.P(3).monde.Monter(Monde::moi, voiture, ve::kVolant);
    s.Passe(3000);
    CHECK(Dedans(s, 3, ve::kVolant) && s.Pareil("apres un ami trafique") && s.Fautes("apres un ami trafique"));
}

// « Personne ne se blesse » vaut aussi pour les voitures. Chez les autres, la voiture d'un ami qui saute n'explose que loin d'eux, et jamais quand la case
// est decochee ; son moteur mort ne met pas le feu a leur copie ; et une copie, qui est solide, ne devient pas un projectile.
void Explosions(Soiree& s) {
    Monde& chez = s.P(3).monde;
    const std::uint64_t voiture = s.Joueur(3).dans;
    const V3 ici = s.Joueur(2).pos;  // assis dans une voiture ; un autre est a cote de lui, le troisieme a cinquante metres
    s.Poser(0, ve::Plus(ici, {4, -6, 0})), s.Poser(1, ve::Plus(ici, {60, -6, 0}));
    for (int k : {0, 1, 2}) s.Joueur(k).sante = 200, s.P(k).monde.explosions = 0;
    std::uint64_t id = 70;
    for (const bool cochee : {false, true}) {
        s.Blessures(cochee);
        chez.Descendre(Monde::moi);
        ++id;
        chez.Naitre(id, true, 0xC0DE0000ull + (id - 70), ve::Plus(ici, {9, 0, 0}));
        ++s.P(3).debut;
        chez.Monter(Monde::moi, id, ve::kVolant);
        s.Passe(3000);
        const auto n = static_cast<std::uint32_t>(Dedans(s, 3, ve::kVolant));
        CHECK(n && s.Pareil("une voiture qui va sauter"));
        chez.etres[id].moteur = 0;
        s.Passe(5000);
        for (int k : {0, 1, 2}) CHECK(!s.P(k).monde.explosions && s.Vue(k).vehicule[n].lo);
        chez.etres[id].mort = true;
        s.Passe(1500);
        for (int k : {0, 1, 2}) {
            CHECK(!s.P(k).monde.explosions && !s.Vue(k).vehicule[n].lo && !s.P(k).monde.souffles && s.Joueur(k).sante == 200);
        }
    }
    chez.Descendre(Monde::moi);
    s.Passe(2000);
    {
        Tricheur x(s, 3);  // sa voiture ne bouge pas, et il la dit lancee sur le joueur 1, a 150 metres par seconde
        x.Monter(15, kRouge, ve::Plus(ici, {29, -6, 0}), ve::kVolant, 3);
        x.Pendant(1500);
        for (int k : {0, 1, 2}) {
            CHECK(s.Vue(k).vehicule[15].lo);
            s.P(k).monde.lancee = 0, s.P(k).monde.renverses = 0;
        }
        x.v.vitesse[0] = -150;
        x.Pendant(3000);
        for (int k : {0, 1, 2}) {
            const Monde& m = s.P(k).monde;
            if (m.renverses || m.lancee >= 14) std::printf("  a quatre, une vitesse mensongere : chez le joueur %d, sa copie part a %.1f m/s (%d renverses)\n", k + 1, m.lancee, m.renverses);
            CHECK(!m.renverses && m.lancee < 14);
        }
        for (int n = 0; n < 12; ++n) x.v.pos[0] += n % 2 ? 40.0f : -40.0f, x.Pendant(250);  // elle saute d'un endroit a l'autre : le trajet lui donne raison, le jeu non
    }
    s.Passe(3000);
    chez.Monter(Monde::moi, voiture, ve::kVolant);
    s.Passe(3000);
    CHECK(Dedans(s, 3, ve::kVolant) && s.Pareil("apres les explosions") && s.Fautes("les explosions"));
}

// Ce qu'un ami envoie de trop, ou d'impossible, ne se voit pas ; ce que mon jeu ne finit pas est abandonne ; ce qu'il ne sait pas faire est nomme.
void Bornes(Soiree& s) {
    const std::uint64_t voiture = s.Joueur(3).dans;
    const V3 ici = s.Joueur(2).pos, la = ve::Plus(ici, {7, -14, 0});
    s.P(3).monde.Descendre(Monde::moi);
    s.Poser(0, ve::Plus(ici, {4, -6, 0})), s.Poser(1, ve::Plus(ici, {7, -6, 0}));
    s.Passe(1500);
    {
        Tricheur x(s, 3);
        ve::Vers(x.e.pos, ve::Plus(ici, {10, 10, 0}));
        x.e.arme = kPistolet;
        x.Pendant(3000);
        const std::array<int, 3> avant{s.P(0).monde.balles, s.P(1).monde.balles, s.P(2).monde.balles};
        for (int n = 0; n < 400; ++n) {  // deux cents tirs par seconde, pendant deux secondes
            HnhEvenement tir{};
            tir.sorte = HNH_EV_TIR, tir.vers = kTous, tir.numero = kPistolet;
            ve::Vers(tir.pos, ve::Plus(ici, {10, 60, 1}));
            s.cable.EnvoyerEvenement(3, tir);
            x.Pendant(5);
        }
        x.Pendant(500);
        for (int k : {0, 1, 2}) {
            const int vus = s.P(k).monde.balles - avant[static_cast<std::size_t>(k)];
            CHECK(hnh_online::ModeStable() && !pa::Montre(2) ? vus==0 : (vus>=15 && vus<=40));
        }
        // il conduit, un ami est assis a cote : la voiture monte a 45 kilometres, puis sort de l'ile. Personne ne le croit
        x.Monter(15, kRouge, la, ve::kVolant, 3);
        x.Pendant(6000);  // la copie d'avant est a vingt metres de la : elle y vient en roulant, cinq metres par seconde
        if (const Etre* v = s.P(1).monde.Lui(s.Vue(1).vehicule[15])) s.Poser(1, Porte(*v));
        x.Pendant(1500);
        s.P(1).monde.touches.insert('G');
        x.Pendant(120);
        s.P(1).monde.touches.erase('G');
        x.Pendant(1500);
        CHECK(Dedans(s, 1, 0) == 15);
        x.v.pos[2] = 45000;
        x.Pendant(1500);
        x.v.pos[2] = la.z, x.v.pos[0] = 49000;
        x.Pendant(1500);
        CHECK(Dedans(s, 1, 0) == 15 && ve::Long(ve::Moins(s.Joueur(1).pos, la)) < 3);
        x.v.pos[0] = la.x + 2000;  // a deux kilometres : c'est possible, mais son passager n'y est pas emporte
        x.Pendant(3000);
        CHECK(!s.Joueur(1).dans && ve::Long(ve::Moins(s.Joueur(1).pos, la)) < 5);
        x.Descendre(15, ve::kVolant);
        x.Pendant(500);
    }
    s.Passe(3000);
    // l'hote dit un ciel qui n'existe pas : chacun garde celui d'avant
    for (int k : {1, 2, 3}) s.P(k).monde.journal.clear();
    HnhEvenement ciel{};
    ciel.sorte = HNH_EV_METEO, ciel.vers = kTous, ciel.numero = 0x12345678u;
    CHECK(s.cable.EnvoyerEvenement(0, ciel) == 0);
    s.Passe(800);
    for (int k : {1, 2, 3}) CHECK(s.P(k).monde.temps == s.P(0).monde.temps && s.P(k).monde.Lignes("le ciel 0x12345678") == 1);
    // chez l'hote, une creation n'aboutit pas : abandonnee au bout de vingt secondes, redemandee dix secondes plus tard, retiree quand elle arrive enfin
    Monde& m = s.P(0).monde;
    m.creation = 45000;
    s.Joueur(1).modele ^= 0xFFFF;
    s.Passe(15000);
    CHECK(!s.Vue(0).pantin[1].lo && s.Corps(0) == 2);
    m.creation = 150;
    s.Passe(17000);
    CHECK(s.Pareil("une creation abandonnee") && s.Corps(0) == 3 && m.Lignes("n'est pas arrive en vingt secondes") == 1 && m.epingles == 1);
    s.Passe(16000);
    CHECK(s.Pareil("elle arrive enfin") && s.Corps(0) == 3 && !m.epingles && !m.modeles);
    // une fonction que son jeu n'a pas : elle est nommee, et le reste marche
    s.Quitter(1);
    s.Passe(1500);
    Monde& sien = s.P(1).monde;
    sien.absente = shvi::sdk::EngineHash("SET_VEHICLE_STEER_BIAS");
    sien.journal.clear();
    CHECK(s.Rejoindre(1));
    s.Passe(3000);
    {
        const Soiree::Chez lui(s, 1);
        const char* const n = hnh_online::Partie::SansVoitures();
        CHECK(n && std::string(n) == "SET_VEHICLE_STEER_BIAS" && !hnh_online::Partie::SansPersonnages());
    }
    CHECK(sien.Lignes("SET_VEHICLE_STEER_BIAS") == 1 && sien.ANous(false) == 3 && !sien.ANous(true));
    s.Quitter(1);
    s.Passe(1500);
    sien.absente = 0;
    CHECK(s.Rejoindre(1));
    s.P(3).monde.Monter(Monde::moi, voiture, ve::kVolant);
    s.Passe(14000);  // il retrouve toutes les voitures deja partagees, une par demi-seconde
    CHECK(Dedans(s, 3, ve::kVolant) && s.Pareil("les bornes") && s.Fautes("les bornes"));
}

// L'hote ferme : la partie tombe chez tous. L'un d'eux est assis dans une copie : elle ne disparait pas sous lui.
void Fin(Soiree& s) {
    s.Poser(1, Porte(s.P(3).monde.etres[50]));
    s.Passe(1500);
    s.Appuyer(1);
    s.Passe(1000);
    CHECK(Dedans(s, 1, 0) && s.Pareil("le dernier trajet") && s.P(1).monde.etres[s.Joueur(1).dans].aNous);
    s.Quitter(0);
    s.Passe(1000);
    for (int k = 0; k < kPcs; ++k) CHECK(s.Propre(k, "a la fin"));
    for (int k : {1, 2, 3}) CHECK(s.P(k).partie.Fin(false) == "L'hote a ferme la partie.");  // la vraie raison, lue avant de quitter
    CHECK(s.Joueur(1).dans && s.P(1).monde.etres[s.Joueur(1).dans].rendue && s.Fautes("la fin") && s.cable.mauvais == 0);
    for (int k = 0; k < kPcs; ++k) {  // chacun a retrouve son heure, a cinq minutes de jeu pres
        const float voulue = 3600.0f * static_cast<float>(12 - 3 * k) + 30.0f * static_cast<float>(s.cable.ms - 1000 - s.P(k).tu) / 1000.0f;
        const float ecart = std::remainder(s.P(k).monde.heure - voulue, 86400.0f);
        if (std::fabs(ecart) > 300) std::printf("  a quatre, a la fin : chez le joueur %d, l'heure est a %.0f s de la sienne\n", k + 1, ecart);
        CHECK(std::fabs(ecart) <= 300);
    }
    int appels[kPcs] = {};
    for (int k = 0; k < kPcs; ++k) appels[k] = s.P(k).monde.appels;
    s.Passe(3000);
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.appels == appels[k]);  // la partie finie, plus un seul appel au jeu
}

// La meme soiree reprend : rien ne reste de la premiere. Les deux joueurs restes dans la voiture verte, chacun dans son monde, sont de nouveau
// dans la meme. Cette fois, les invites partent d'abord.
void Encore(Soiree& s) {
    CHECK(s.Heberger());
    s.Passe(500);
    for (int k = 1; k < kPcs; ++k) CHECK(s.Rejoindre(k));
    s.Passe(9000);  // le joueur 3 est reste, seul, dans une voiture de la partie d'avant : personne ne la connait, il la presente aux autres
    CHECK(Dedans(s, 2, 0));
    CHECK(s.Pareil("la partie d'apres") && s.Fautes("la partie d'apres") && Dedans(s, 3, ve::kVolant) && Dedans(s, 1, 0) == Dedans(s, 3, ve::kVolant));
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.Voitures(kVerte) == 1 && s.P(k).monde.ANous(false) == 3);
    const int blessures = s.P(2).monde.blessures;
    s.Poser(0, {100, 80, 30}), s.Poser(2, {101.2f, 80, 30});
    s.Passe(2500);
    s.Frapper(0, 2, 20);
    s.Passe(1000);
    // sa copie est encore dans la voiture, a plus de cent metres : au niveau 0, une perte de si loin ne se compte pas (hnh_online_combat.hpp, Mesurer)
    const int compte = hnh_online::ModeStable() && !pa::Montre(1) ? 0 : 1;
    CHECK(s.P(2).monde.blessures == blessures + compte && s.Joueur(2).sante == 200 - 20 * compte);
    // Leurs copies, assises a plus de cent metres de l'hote, sont rendues au jeu avec leur voiture ; celle qui la remplace peut arriver apres le depart
    // de l'hote, et reste alors trois secondes (QuitterEnRoute).
    for (int k : {3, 1, 2, 0}) {
        s.Quitter(k);
        s.Passe(k || !hnh_online::ModeStable() ? 1200 : 4500);
        // Le corps d'un ami, a deux cents metres, ne s'efface pas : il est rendu au jeu, qui le range en 0,8 s, et la fin de partie l'apprend des que le script le
        // permet (PartirAuLoin). Elle seule est attendue : tout est ensuite verifie comme d'habitude.
        if (s.P(k).monde.passage == Passage::kTrous) s.Jusque(1400, [&] { return !s.P(k).partie.AFinir(); });
        CHECK(s.Propre(k, "a la fin de la partie d'apres") && s.Pareil("chacun son tour"));
    }
    CHECK(s.Fautes("la fin de la partie d'apres") && s.cable.mauvais == 0);
}

// 1.16 : les gestes du combat, un par un. Bien fait : rien. Mal fait : une faute, a chaque fois.
void SeveriteDuCombat() {
    Monde m;
    g_m = &m;
    m.Naitre(Monde::moi, false, kModeles[0], {});
    m.Naitre(11, false, kModeles[1], {0, 20, 0});
    m.Naitre(12, true, kRouge, {4, 20, 0});
    m.etres[11].arme = kPistolet;
    const Ref moi = m.De(Monde::moi), lui = m.De(11), voiture = m.De(12), vide{};
    const auto fautes = [&m] { return std::exchange(m.fautes, {}).size(); };
    const auto balle = [&](const V3& vers, int degats, std::uint32_t arme, const Ref& a_qui, bool un, bool deux, const Ref& sauf) {
        ve::Jeu("SHOOT_SINGLE_BULLET_BETWEEN_COORDS_IGNORE_ENTITY", ve::XY({0, 19, 0}), 0.0f, ve::XY(vers), vers.z, degats, true, arme, a_qui.lo, a_qui.hi, un, -1.0f, deux, sauf.lo, sauf.hi, vide.lo, vide.hi);
        return fautes();
    };
    const V3 ailleurs{30, 19, 0};
    CHECK(balle(ailleurs, 0, kPistolet, vide, true, false, vide) == 0 && balle(ailleurs, 0, kPistolet, vide, true, false, voiture) == 0);
    CHECK(balle(ailleurs, 5, kPistolet, vide, true, false, vide) == 1 && balle(ailleurs, 0, kRoquettes, vide, true, false, vide) == 1);
    CHECK(balle(ailleurs, 0, kPistolet, lui, true, false, vide) == 1 && balle(ailleurs, 0, kPistolet, vide, true, false, lui) == 1);
    CHECK(balle(ailleurs, 0, kPistolet, vide, false, false, vide) == 1 && balle(ailleurs, 0, kPistolet, vide, true, true, vide) == 1);
    CHECK(balle({0, 0, 0}, 0, kPistolet, vide, true, false, vide) == 1);  // droit sur le joueur
    const auto viser = [&] { ve::Jeu("TASK_GO_TO_COORD_WHILE_AIMING_AT_COORD", lui.lo, lui.hi, ve::XY({0, 40, 0}), 0.0f, ve::XY({0, 90, 0}), 0.0f, 0.0f, 0.5f, 0, 1, 0, vide.lo, vide.hi); return fautes(); };
    CHECK(viser() == (hnh_online::ModeStable() && !pa::Montre(1) ? 1u : 0u));
    m.etres[11].arme = kPoing;
    CHECK(viser() >= 1);
    const auto geste = [&](const char* nom, const Ref& qui, bool oui) { ve::Jeu(nom, qui.lo, qui.hi, oui); return fautes(); };
    CHECK(geste("SET_PED_CAN_RAGDOLL", lui, false) == 0 && geste("SET_PED_CAN_RAGDOLL", lui, true) == 1 && geste("SET_PED_CAN_RAGDOLL", moi, false) == 1);
    CHECK(geste("SET_ENTITY_ONLY_DAMAGED_BY_PLAYER", lui, true) == 0 && geste("SET_ENTITY_ONLY_DAMAGED_BY_PLAYER", moi, true) == 1);
    const auto loin = [&] {
        std::size_t n = 0;
        ve::Jeu("TASK_STAND_STILL", lui.lo, lui.hi, -1), n += fautes();
        ve::Jeu("SET_ENTITY_HEALTH", lui.lo, lui.hi, 150, vide.lo, vide.hi, false, false), n += fautes();
        ve::Jeu<bool>("HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY", lui.lo, lui.hi, moi.lo, moi.hi, true), n += fautes();
        return n;
    };
    CHECK(loin() == 0);
    m.etres[11].pos = {0, 95, 0};
    CHECK(loin() == (hnh_online::ModeStable() ? 3u : 0u));
    m.etres[11].pos = {2, 20, 0};
    const auto sursaut = [&] { ve::Jeu("_TOGGLE_PLAYER_PED_FLINCH", lui.lo, lui.hi, ve::XY({}), 0.0f, 0.0f); return fautes(); };
    CHECK(sursaut() == 0 && m.sursauts == 1);
    const auto bras = [&](const Ref& qui, int partie, const V3& ou, const Ref& vers) { ve::Jeu("SET_IK_TARGET", qui.lo, qui.hi, partie, vers.lo, vers.hi, -1, ve::XY(ou), ou.z, 0, 80, 160); return fautes(); };
    CHECK(bras(lui, 4, {2, 20.5f, 0.45f}, vide) == 0 && bras(lui, 3, {2, 20.5f, 0.45f}, vide) == 0 && m.gestes == 2 && m.gauches == 1);
    CHECK(bras(moi, 4, {0, 0.5f, 0.45f}, vide) == 1 && bras(lui, 1, {2, 20.5f, 0.45f}, vide) == 1 && bras(lui, 4, {2, 20.5f, 0.45f}, moi) == 1);
    CHECK(bras(lui, 4, {2, 22, 0.45f}, vide) == 1 && bras(lui, 4, {2, 19.5f, 0.45f}, vide) == 1);  // trop loin de lui, dans son dos
    m.etres[11].pos = {0, 95, 0};
    CHECK(bras(lui, 4, {0, 95.5f, 0.45f}, vide) == 1);
    m.etres[11].pos = {2, 20, 0};
    m.Monter(11, 12, 0);
    CHECK(sursaut() == 1 && m.sursauts == 1 && bras(lui, 4, {2, 20.5f, 0.45f}, vide) == 1);
}

// Le jeu imite est-il aussi severe que le vrai, la ou la relecture l'avait trouve trop doux ? Chaque geste qui arreterait le jeu, ou qui blesserait, est
// fait ici une fois, a la main : il doit compter. Sans cela, une soiree sans faute ne prouve rien.
void Severite() {
    Monde m;
    g_m = &m;
    m.Naitre(Monde::moi, false, kModeles[0], {});
    m.Naitre(10, true, kRouge, {5, 0, 0});
    const Ref moi = m.De(Monde::moi), voiture = m.De(10);
    const auto fautes = [&m] { return std::exchange(m.fautes, {}).size(); };
    const auto naitre = [](std::uint32_t ou, std::uint64_t modele, float loin = 20) {
        std::uint64_t a[13] = {modele}, tache = 0;
        if (ou == 0xFFFFFF01u) a[4] = ve::XY({loin, 0, 0});
        return shvi::script_function_call(0x48391B87u, ou, a, 13, &tache, 1) == SHVI_OK;
    };
    for (const std::uint64_t faux : {kRouge, kObjet, kInconnu}) CHECK(!naitre(0x18247u, faux) && fautes() == 1);
    for (const std::uint64_t faux : {kPassant, kObjet, kInconnu}) CHECK(!naitre(0xFFFFFF01u, faux) && fautes() == 1);
    CHECK(naitre(0x18247u, kPassant) && naitre(0xFFFFFF01u, kRouge) && fautes() == 0);
    CHECK(naitre(0xFFFFFF01u, kRouge, 2) && fautes() == 1);  // contre quelqu'un : elle ne finirait jamais de naitre
    ve::Jeu("SET_VEHICLE_EXCLUSIVE_DRIVER", voiture.lo, voiture.hi, moi.lo, moi.hi, 0);
    CHECK(fautes() == 1);  // jamais mon propre personnage
    ve::Jeu("CLEAR_PED_TASKS_IMMEDIATELY", moi.lo, moi.hi, false, false);
    CHECK(fautes() == 1);  // il n'arrachait personne
    m.etres[10].aNous = true, m.etres[10].neeA = m.ms = 5000, m.etres[10].exclusif = 7;
    Ref jeune = voiture;
    ve::Jeu("SET_VEHICLE_AS_NO_LONGER_NEEDED", reinterpret_cast<std::uint64_t>(&jeune));
    CHECK(fautes() == 2);  // trop jeune, et encore tenue
    m.etres[10].aNous = m.etres[10].rendue = false, m.etres[10].exclusif = 0;
    ve::Jeu("REQUEST_MODEL", kInconnu, false);
    CHECK(fautes() == 1);
    ve::Jeu("SET_CURRENT_PED_WEAPON", moi.lo, moi.hi, 0xBADu, true, 0, false, false, 4);
    CHECK(fautes() == 1);
    ve::Jeu<std::int32_t>("HNH_GIVE_ITEM", moi.lo, moi.hi, 0xBADu, 0u, 1);
    CHECK(fautes() == 1);
    ve::Jeu("SET_WEATHER_TYPE", 0x12345678u);
    CHECK(fautes() == 1);
    CHECK(!ve::Asseoir(moi, voiture, 14) && m.refusees==0); // refuse avant le jeu
    ve::Jeu("SET_PED_INTO_VEHICLE",moi.lo,moi.hi,voiture.lo,voiture.hi,14); // le faux jeu doit refuser aussi
    CHECK(!m.Moi().dans && m.refusees == 1 && fautes() == 0);
    CHECK(!ve::Quelquun(ve::SurSiege(voiture, 14)) && fautes() == 1);
    ve::Lancer(voiture, {200, 0, 0});
    CHECK(fautes() == 1);
    ve::Lancer(voiture, {-20, 0, 0});  // elle est a cinq metres, et vient droit sur lui
    for (int k = 0; k < 8; ++k) m.Avance(50);
    CHECK(m.renverses > 0 && !m.explosions);
    ve::Jeu("SET_VEHICLE_ENGINE_HEALTH", voiture.lo, voiture.hi, 0.0f);
    for (int k = 0; k < 80; ++k) m.Avance(50);
    CHECK(m.explosions == 1 && m.souffles == 1 && m.Moi().sante == 100 && ve::Jeu<bool>("IS_ENTITY_DEAD", voiture.lo, voiture.hi) && fautes() == 0);
    CHECK(!ve::Asseoir(moi,voiture,0) && !m.Moi().dans && !m.assises); // epave presente
    m.etres[10].mort=false;
    CHECK(!ve::Asseoir(moi,voiture,0) && !m.Moi().dans && !m.assises); // moteur deja en feu
    m.etres[10].mort=true;
    m.Monter(Monde::moi, 10, 0);
    ve::Jeu("SET_ENTITY_COORDS_NO_OFFSET", voiture.lo, voiture.hi, ve::XY({2000, 0, 0}), 0.0f, false, false, false, -1.0f);
    CHECK(fautes() == (hnh_online::ModeStable() ? 2u : 1u));  // emporte avec elle ; et, en mode stable, une voiture occupee ne se deplace jamais d'un coup
    SeveriteDuCombat();
    g_m = nullptr;
}

// Taches du jeu imite. Une adresse nulle simule la lecture indisponible
// sans dereferencer un pointeur invalide ni lancer le jeu.
void LectureCreationVoiture() {
    const auto banc=std::make_unique<Soiree>();
    Soiree::Chez chez(*banc,0);
    auto& monde=banc->P(0).monde;
    auto& m=ve::M();
    hnh_online::Contexte c{};
    c.moi=monde.De(Monde::moi);
    c.presents=3;
    const auto attendre=[&](std::uint32_t t){
        CHECK(!m.creation.epingle && !monde.epingles);
        auto& tache=monde.taches.emplace_back();
        tache.voiture=true;
        const auto adresse=reinterpret_cast<std::uintptr_t>(tache.mots);
        std::uint64_t epingle=0;
        CHECK(shvi::script_object_pin(adresse,&epingle)==SHVI_OK && epingle);
        m.creation={adresse,epingle,kRouge,1,t,false};
        c.temps_ms=t;
        return adresse;
    };
    m.registre.Connaitre(1,kRouge,{});
    const auto adresse=attendre(1000);
    m.creation.tache=0;
    ve::FinirCreation(c);
    CHECK(m.creation.epingle && monde.epingles==1 && !c.vehicule[1].lo);
    c.temps_ms+=600;
    ve::FinirCreation(c);
    CHECK(m.creation.epingle && monde.epingles==1);
    m.creation.tache=adresse;
    ve::FinirCreation(c);
    CHECK(!m.creation.illisible && monde.epingles==1);
    auto& tache=monde.taches.back();
    tache.mots[5]=monde.Naitre(70,true,kRouge,{});
    tache.mots[6]=monde.sorte;
    tache.mots[2]=5ull<<16;
    ve::FinirCreation(c);
    ve::FinirCreation(c);
    CHECK(c.vehicule[1].lo==70 && m.copies[1].faite && !monde.epingles && monde.taches.size()==1);
    CHECK(monde.Lignes("hnh_veh1157 etape=creee")==1);

    attendre(2000);
    monde.taches.back().mots[2]=5ull<<16; // fin explicite sans voiture
    ve::FinirCreation(c);
    CHECK(!m.creation.epingle && !monde.epingles);
    attendre(0xfffffff0u);
    m.creation.tache=0;
    ve::FinirCreation(c);
    c.temps_ms+=ve::kAbandonMs-1;
    ve::FinirCreation(c);
    CHECK(m.creation.epingle && monde.epingles==1);
    ++c.temps_ms;
    ve::FinirCreation(c);
    CHECK(!m.creation.epingle && !monde.epingles && !ve::finir(c.temps_ms));

    // Une sortie conserve la tache tant que sa lecture peut revenir.
    const auto sortie=attendre(0);
    m.creation.tache=0;
    ve::FinirCreation(c);
    ve::Abandonner(20);
    CHECK(ve::finir(200) && monde.epingles==1);
    m.orphelines.front().tache=sortie;
    monde.taches.back().mots[2]=5ull<<16;
    CHECK(!ve::finir(201) && !monde.epingles);
    attendre(0);
    m.creation.tache=0;
    ve::FinirCreation(c);
    ve::Abandonner(10);
    CHECK(ve::finir(ve::kAbandonMs-1));
    CHECK(!ve::finir(ve::kAbandonMs) && !monde.epingles);
    CHECK(monde.fautes.empty());

    if (hnh_online::ModeStable()) {
        HnhVehicule e{};
        e.numero=2; e.modele=kVerte; e.fait_foi=1;
        c.pantin[1]=monde.De(monde.Naitre(71,false,kModeles[1],{}));
        c.frais[1]=true;
        c.etat[1].drapeaux=HNH_VIVANT;
        m.registre.Accorder(1,2,kVerte,{},ve::kVolant,1000);
        const auto observe=[&](std::uint32_t t,std::uint32_t vehicule,std::uint32_t pilote){
            c.temps_ms=t;
            e.temps_ms=vehicule;
            c.etat[1].temps_ms=pilote;
            ve::Creer(c,e);
            return m.copies[2].vueA;
        };
        CHECK(observe(2000,1450,2000)==2000);
        CHECK(observe(2100,1549,2100)==0);
        CHECK(observe(2200,2200,1649)==0);
        CHECK(observe(2300,2421,2300)==0);
        CHECK(observe(2400,2400,2521)==0);
        CHECK(observe(2500,2620,1950)==2500);
        m.registre.Vider();
        m.registre.Connaitre(2,kVerte,{});
        CHECK(observe(2600,100,100)==2600); // voiture garee
    }
    g_m=nullptr;
    g_c=nullptr;
}

// Le rendu tourne plus vite que la lecture locale. Verifier le controle
// complet en cadence reelle, y compris un habillage entre deux lectures.
void VisibiliteEnContinu() {
    if (!hnh_online::ModeStable()) return;
    enum class Cas { Masque, Transparent, Ecart };
    for (const unsigned fps : {24u, 40u, 60u, 120u}) for (const Cas cas : {Cas::Masque, Cas::Transparent, Cas::Ecart}) {
        const auto banc=std::make_unique<Soiree>();
        Soiree::Chez chez(*banc,0);
        auto& m=banc->P(0).monde;
        hnh_online::Api api{};
        hnh_online::Contexte c{};
        c.api=&api;
        c.presents=3;
        c.frais[1]=true;
        c.moi=m.De(Monde::moi);
        auto& p=pa::g.corps[1];
        p.phase=pa::Phase::kLa;
        p.modele=p.annonce=c.etat[1].modele=kModeles[1];
        p.ped=c.pantin[1]=m.De(m.Naitre(70,false,p.modele,{100,90,30}));
        m.etres[70].aNous=true;
        m.etres[70].visible=cas!=Cas::Masque;
        if(cas==Cas::Transparent)m.etres[70].alpha=0;
        for (auto& e:c.etat) {
            e.drapeaux=HNH_VIVANT;
            e.pos[0]=100; e.pos[1]=90; e.pos[2]=30;
        }
        if(cas==Cas::Ecart)c.etat[1].pos[0]+=17;
        hnh_online::CadenceEtat cadence;
        hnh_online::visibilite::Suivi suivi;
        constexpr unsigned debut=3000;
        unsigned interruption=0;
        for(unsigned i=0;i<fps*10;++i) {
            c.temps_ms=debut+i*1000u/fps;
            const bool lu=cadence.Echeance(c.temps_ms);
            if(lu)c.etat[0].temps_ms=c.temps_ms;
            const bool habillage=!interruption && fps>30 && !lu && c.temps_ms>=debut+1000;
            if(habillage)interruption=c.temps_ms;
            suivi.Tour(c,habillage,[](std::uint32_t){return 0u;});
        }
        const unsigned depuis=interruption ? interruption : debut;
        CHECK((fps<=30 || interruption) && m.fautes.empty());
        const auto& s=suivi.suivis[1];
        if(cas==Cas::Ecart) {
            CHECK(s.aRepris && s.reprise>=depuis+6000 && m.Lignes("hnh_visible etat=reprise")==1);
            CHECK(!c.pantin[1].lo && !m.etres.count(70));
        } else {
            CHECK(s.aRetabli && s.retabli>=depuis+2000 && m.Lignes("hnh_visible etat=retabli")==1);
            CHECK(m.etres.count(70) && m.etres.at(70).visible && m.etres.at(70).alpha==255);
        }
    }
    g_m=nullptr;
    g_c=nullptr;
}

// 1.16 : se voir viser, tirer, se frapper et mourir, a quatre. Au niveau 1, sans les tirs ; au niveau 0, exactement la 1.15.9 : rien de tout cela.
void SeBattre() {
    if (!hnh_online::ModeStable()) return;
    const bool vise = pa::Montre(1), tire = pa::Montre(2);
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    for (auto& p : s.pc) p->monde.compter = true;
    s.P(1).monde.absentes.insert(shvi::sdk::EngineHash("SET_IK_TARGET"));  // le jeu du joueur 2 ne sait pas tendre un bras : il ne lui manque que cela
    CHECK(s.Heberger());
    s.Passe(500);
    for (int k = 1; k < kPcs; ++k) { CHECK(s.Rejoindre(k)); s.Passe(700); }
    const V3 places[kPcs] = {{100, 60, 30}, {112, 60, 30}, {106, 72, 30}, {94, 72, 30}};
    for (int k = 0; k < kPcs; ++k) s.Poser(k, places[k]), s.Joueur(k).arme = kPistolet;
    s.Passe(4000);
    CHECK(s.Pareil("avant le combat") && s.Fautes("avant le combat"));
    const auto copie = [&s](int k, int j) { return s.P(k).monde.Lui(s.Vue(k).pantin[j]); };
    const auto ordres = [&s] { int n = 0; for (int k = 0; k < kPcs; ++k) n += static_cast<int>(s.P(k).pantins.vises); return n; };
    const auto vie = [&s](int k) { return s.Joueur(k).sante; };
    const auto vers = [&s](int k, int j) { const V3 d = ve::Moins(s.Joueur(j).pos, s.Joueur(k).pos); s.Joueur(k).cap = std::atan2(-d.x, d.y); };
    const auto pointe = [&](int j) {  // chez les trois autres, sa copie tient son arme et vise la ou il vise ; au niveau 0, elle ne vise pas
        bool bon = true;
        for (int k = 0; k < kPcs; ++k) {
            const Etre* e = k == j ? nullptr : copie(k, j);
            if (k == j) continue;
            const float ecart = e ? std::fabs(std::remainder(std::atan2(e->pos.x - e->pointe.x, e->pointe.y - e->pos.y) - s.Joueur(j).cap, 6.2831853f)) : 0;
            const bool juste = e && e->arme == kPistolet && (vise ? e->vise && ecart < 0.12f : !e->vise);
            if (!juste) std::printf("  a quatre : chez le joueur %d, le joueur %d %s vise (ecart %.2f)\n", k + 1, j + 1, e && e->vise ? "" : "ne", ecart);
            bon = bon && juste;
        }
        return bon;
    };

    // sur place : la pose suit, avec trois ordres par seconde au plus et par copie, puis se tait
    s.P(0).monde.vise = true;
    s.Passe(1000);
    CHECK(pointe(0));
    int avant = ordres();
    s.P(0).tourne = 1.0f;
    s.Passe(4000);
    s.P(0).tourne = 0;
    CHECK(vise ? ordres() - avant >= 3 * 9 && ordres() - avant <= 3 * 14 : ordres() == 0);
    s.Passe(500);
    CHECK(pointe(0));
    avant = ordres();
    s.Passe(6000);
    CHECK(ordres() - avant <= 3 * 2);
    // en marchant, avec un tiers des messages perdus
    s.cable.perte = 33;
    s.P(0).marche = 1.5f;
    avant = ordres();
    s.Passe(4000);
    CHECK(pointe(0) && ordres() - avant <= 3 * 14);
    s.P(0).marche = 0;
    s.Passe(2000);
    CHECK(pointe(0) && s.Pareil("arrete, en visant") && s.Fautes("viser"));
    s.P(0).monde.vise = false;  // la fin, nette
    s.Passe(900);
    for (int k : {1, 2, 3}) CHECK(copie(k, 0) && !copie(k, 0)->vise);
    s.Poser(0, places[0]);
    s.Passe(2500);

    // une rafale sur un ami, toujours avec des messages perdus : vue par tous, comptee une fois, et la balle montree ne le traverse jamais (Fautes)
    int balles[kPcs], sursauts[kPcs], coups[kPcs];
    const auto noter = [&] { for (int k = 0; k < kPcs; ++k) balles[k] = s.P(k).monde.balles, sursauts[k] = s.P(k).monde.sursauts, coups[k] = s.P(k).monde.gestes; };
    const auto bras = [&](int k) { return s.P(k).monde.gestes - coups[k]; };
    noter();
    vers(2, 1);
    s.P(2).monde.vise = true;
    s.Passe(800);
    s.Joueur(2).tire = true;
    for (int n = 0; n < 4; ++n) s.Passe(250), s.Frapper(2, 1, 20), s.Passe(250);
    CHECK(pointe(2));
    s.Joueur(2).tire = false;
    s.Passe(600);
    CHECK(vie(1) == 120 && s.P(1).monde.blessures == 4 && s.cable.passes[HNH_EV_DEGATS] == 4 && s.cable.passes[HNH_EV_COUP] == 0);
    CHECK(vie(0) == 200 && vie(2) == 200 && vie(3) == 200 && s.P(2).monde.balles == balles[2] && s.P(2).monde.sursauts == sursauts[2]);
    for (int k : {0, 1, 3}) {
        const int vues = s.P(k).monde.balles - balles[k], gestes = s.P(k).monde.sursauts - sursauts[k];
        CHECK(tire ? vues >= 12 && vues <= 18 : !vues);
        CHECK(vise ? gestes >= 3 && gestes <= 4 : !gestes);
        const Etre* e = k == 1 ? nullptr : copie(k, 1);
        CHECK(k == 1 || (e && e->sante == 2000 && !e->mort));  // les balles montrees ne lui prennent rien ici, et sa reserve est rendue
    }
    CHECK(s.Pareil("apres la rafale") && s.Fautes("une rafale"));
    s.P(2).monde.vise = false;
    s.cable.perte = 2;

    // un coup de poing : une fois, et celui qui est touche sursaute chez lui et chez les deux temoins
    s.Poser(3, {101.2f, 60, 30});
    s.Joueur(3).arme = s.Joueur(0).arme = kPoing;
    s.Passe(3000);
    noter();
    s.Frapper(0, 3, 15);
    s.Passe(800);
    CHECK(vie(3) == 185 && s.P(3).monde.blessures == 1 && s.cable.passes[HNH_EV_COUP] == 1 && s.cable.passes[HNH_EV_DEGATS] == 5);
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.sursauts - sursauts[k] == (vise && k ? 1 : 0) && s.P(k).monde.balles == balles[k]);
    // son bras part, une fois, chez celui qui est touche et chez le temoin dont le jeu sait le faire ; jamais chez lui, ou le vrai coup se voit
    for (int k = 0; k < kPcs; ++k) CHECK(bras(k) == (tire && k >= 2 ? 1 : 0) && s.P(k).monde.Vus("SET_IK_TARGET") <= 10 * s.P(k).monde.gestes);
    // dix coups en deux secondes, avec un message sur dix perdu : chacun compte une fois, et presque tous se voient, une main puis l'autre
    noter();
    s.cable.perte = 10;
    const int demandes = s.P(2).monde.Vus("SET_IK_TARGET");
    for (int n = 0; n < 10; ++n) s.Frapper(0, 3, 5), s.Passe(200);
    s.Passe(1000);
    s.cable.perte = 2;
    CHECK(vie(3) == 135 && s.P(3).monde.blessures == 11 && s.cable.passes[HNH_EV_COUP] == 11 && s.Fautes("dix coups en deux secondes"));
    for (int k = 0; k < kPcs; ++k) CHECK(tire && k >= 2 ? bras(k) >= 7 && bras(k) <= 10 && s.P(k).monde.gauches >= 3 : !bras(k));
    CHECK(s.P(2).monde.Vus("SET_IK_TARGET") - demandes <= 10 * 9);
    // il frappe de la crosse, en visant : la visee reste, son bras ne bouge pas
    s.Joueur(0).arme = kPistolet;
    vers(0, 3);
    s.P(0).monde.vise = true;
    s.Passe(1200);
    noter();
    s.Frapper(0, 3, 5);
    s.Passe(800);
    for (int k = 0; k < kPcs; ++k) CHECK(!bras(k));
    CHECK(vie(3) == 130 && (!vise || (copie(2, 0) && copie(2, 0)->vise)) && s.Fautes("la crosse, en visant"));
    s.P(0).monde.vise = false;
    s.Joueur(0).arme = kPoing;
    s.Passe(900);

    // il meurt en visant : tous le voient a terre, personne ne vise plus a sa place ; il revient, et vise de nouveau
    vers(1, 0);
    s.P(1).monde.vise = true;
    s.Passe(1000);
    CHECK(pointe(1));
    for (int n = 0; n < 12 && !s.Joueur(1).mort; ++n) s.Frapper(0, 1, 25), s.Passe(200);
    CHECK(s.Joueur(1).mort);
    avant = ordres();
    s.Passe(1500);
    CHECK(s.Pareil("mort en visant") && ordres() - avant <= 3 && s.Fautes("mort en visant"));
    s.Joueur(1).mort = false, s.Joueur(1).sante = 200;
    s.Poser(1, {118, 64, 30});
    s.Passe(3500);
    CHECK(pointe(1) && s.Pareil("revenu, il vise") && s.Fautes("revenu, il vise"));
    s.P(1).monde.vise = false;

    // au volant : il vise et tire par la vitre. Aucun ordre a pied (Fautes), ses balles traversent sa voiture ; et les miennes comptent sur lui
    s.Joueur(0).arme = kPistolet;
    s.P(0).monde.vise = true;
    s.Poser(0, Porte(s.P(0).monde.etres[10], -1.6f));
    s.Passe(2500);
    s.P(0).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(1500);
    const auto numero = static_cast<std::uint32_t>(Dedans(s, 0, ve::kVolant));
    CHECK(numero && s.Pareil("au volant, arme"));
    avant = ordres();
    noter();
    s.P(0).roule = 6;
    s.Joueur(0).tire = true;
    s.Passe(1000);
    s.Joueur(0).tire = false;
    s.P(0).roule = 0;
    s.Passe(500);
    for (int k : {1, 2, 3}) {
        const int vues = s.P(k).monde.balles - balles[k];
        CHECK(tire ? vues >= 6 && vues <= 9 && s.P(k).monde.balleSauf == s.Vue(k).vehicule[numero].lo : !vues);
        const Etre* e = copie(k, 0);
        CHECK(e && e->dans && e->plein == 2000 && e->sante == 2000);
    }
    CHECK(ordres() == avant);
    s.Joueur(2).tire = true;
    s.Passe(100);
    s.Frapper(2, 0, 30);
    s.Passe(100);
    s.Joueur(2).tire = false;
    s.Passe(800);
    CHECK(vie(0) == 170 && s.P(0).monde.blessures == 1 && copie(2, 0) && copie(2, 0)->sante == 1970);  // assis, rien ne lui est rendu
    s.P(0).monde.Descendre(Monde::moi);
    s.P(0).monde.vise = false;
    s.Passe(3000);
    CHECK(s.Pareil("descendu") && s.Fautes("au volant, arme"));

    // la visee et les ordres, en tout : pas de boucle
    const double secondes = (s.cable.ms - 1000) / 1000.0;
    for (int k = 0; k < kPcs; ++k) {
        const Monde& m = s.P(k).monde;
        CHECK(m.Vus("TASK_GO_TO_COORD_WHILE_AIMING_AT_COORD") == static_cast<int>(s.P(k).pantins.vises));
        CHECK(m.Vus("TASK_STAND_STILL") + m.Vus("TASK_TURN_PED_TO_FACE_COORD") + m.Vus("TASK_GO_TO_COORD_ANY_MEANS") + m.Vus("TASK_GO_TO_COORD_WHILE_AIMING_AT_COORD") < 3 * secondes);
        CHECK(m.Vus("SET_PED_CAN_RAGDOLL") <= 3 * 8 && m.Vus("SET_ENTITY_ONLY_DAMAGED_BY_PLAYER") <= 3 * 8 && m.Vus("SET_PED_RELATIONSHIP_GROUP_HASH") <= 3 * 8);
        const int lignes = m.Lignes("hnh_combat1170 regle=1 ");
        CHECK(lignes >= 1 && lignes <= 1 + static_cast<int>(secondes / 10));  // 1.17 : a tous les niveaux, le bilan du launcher la lit
        // au niveau 0, aucune des fonctions rouvertes par la 1.16 n'est appelee, pas une fois, sauf celle qui coupe la chute ; au niveau 1, aucune balle
        for (const char* nom : {"TASK_GO_TO_COORD_WHILE_AIMING_AT_COORD", "_TOGGLE_PLAYER_PED_FLINCH", "IS_PLAYER_FREE_AIMING", "IS_PLAYER_TARGETTING_ANYTHING", "IS_WEAPON_A_GUN",
                                "SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT", "SET_ENTITY_ONLY_DAMAGED_BY_PLAYER", "GET_GAMEPLAY_CAM_ROT", "GET_GAMEPLAY_CAM_COORD", "IS_ENTITY_ON_SCREEN"})
            CHECK(vise || !m.Vus(nom));
        for (const char* nom : {"SHOOT_SINGLE_BULLET_BETWEEN_COORDS_IGNORE_ENTITY", "GET_CURRENT_PED_WEAPON_ENTITY_INDEX", "GET_ENTITY_BONE_INDEX_BY_NAME", "GET_WORLD_POSITION_OF_ENTITY_BONE"})
            CHECK(tire ? k == 2 || m.Vus(nom) : !m.Vus(nom));  // le joueur 3 n'a vu tirer que par la vitre d'une voiture : pas d'arme en main ou lire le canon
        CHECK(tire && k != 1 ? m.Vus("SET_IK_TARGET") <= 9 * m.gestes : !m.Vus("SET_IK_TARGET"));  // le bras : niveau 2 seulement, et neuf images par coup au plus
        CHECK(m.Vus("SET_ENTITY_COORDS_NO_OFFSET") == m.poses || k);  // chez l'hote, jamais une voiture posee d'un coup ; quelqu'un, depuis la 1.17 (PoserQuelquun), l'est quand ses pas ne suffisent pas
    }

    // un ami a deux cents metres : aucun ordre, aucune sante ecrite (Fautes) ; il est refait a sa place, de moins en moins souvent
    const bool prudent = hnh_online::ModeStable();  // a tous les niveaux du combat visible
    const auto refaits = [&s](int k) { return s.P(k).monde.Lignes("hnh_visible etat=reprise"); };
    int fois[kPcs];
    s.Joueur(3).cap = 0;
    s.Poser(3, {100, 250, 30});
    s.Passe(3000);
    for (int k = 0; k < kPcs; ++k) fois[k] = refaits(k);
    s.P(3).monde.vise = true;
    s.P(3).marche = 1.5f;
    for (int n = 0; n < 30; ++n) {
        s.Passe(1000);
        for (int k : {0, 1, 2}) {
            const Etre* e = copie(k, 3);
            const float d = ve::Long(ve::Moins(s.Joueur(3).pos, s.Joueur(k).pos));
            if (e) CHECK(ve::Long(ve::Moins(e->pos, s.Joueur(3).pos)) < (prudent ? d / 8 + 5 : 1.5f));
            else CHECK(prudent);
        }
    }
    s.P(3).marche = 0;
    for (int k : {0, 1, 2}) CHECK(prudent ? refaits(k) - fois[k] >= 1 && refaits(k) - fois[k] <= 3 : refaits(k) == fois[k]);
    // il court, toujours aussi loin d'eux : refait toutes les huit secondes au plus tard, jamais a plus de quarante metres de sa vraie place
    s.Passe(3000);
    for (int k = 0; k < kPcs; ++k) fois[k] = refaits(k);
    s.Joueur(3).cap = 1.5708f;
    s.P(3).marche = 4.0f;
    float pire = 0;
    for (int n = 0; n < 60; ++n) {
        s.Passe(500);
        for (int k : {0, 1, 2}) if (const Etre* e = copie(k, 3)) pire = std::max(pire, ve::Long(ve::Moins(e->pos, s.Joueur(3).pos)));
    }
    s.P(3).marche = 0;
    CHECK(pire < (prudent ? 40.0f : 3.0f));
    for (int k : {0, 1, 2}) CHECK(prudent ? refaits(k) - fois[k] >= 3 && refaits(k) - fois[k] <= 6 : refaits(k) == fois[k]);
    std::printf("  au loin, en courant : %.0f m de sa vraie place au pire, refait %d fois en 30 s\n", pire, refaits(0) - fois[0]);
    // il y meurt : son corps s'en va ; vivant, il revient
    s.Joueur(3).mort = true, s.Joueur(3).sante = 0;
    s.Passe(1500);
    for (int k : {0, 1, 2}) CHECK(prudent ? !copie(k, 3) : copie(k, 3) && copie(k, 3)->mort);
    s.Joueur(3).mort = false, s.Joueur(3).sante = 200;
    s.Passe(2500);
    for (int k : {0, 1, 2}) CHECK(copie(k, 3) && !copie(k, 3)->mort);
    s.P(3).monde.vise = false;
    s.Poser(3, places[3]);
    s.Passe(4000);
    CHECK(s.Pareil("revenu pres d'eux") && s.Fautes("au loin"));
    s.Quitter(0);
    s.Passe(1500);
    for (int k = 0; k < kPcs; ++k) CHECK(s.Propre(k, "apres le combat"));
    CHECK(s.Fautes("la fin du combat") && s.cable.mauvais == 0 && s.cable.refus.empty());
    std::printf("se battre a quatre, niveau %d : %d ordres de visee, balles montrees %d %d %d %d\n", hnh_online::NiveauCombat(), ordres(), s.P(0).monde.balles, s.P(1).monde.balles, s.P(2).monde.balles, s.P(3).monde.balles);
}

}  // namespace quatre
#include "hnh_online_voitures_quatre_tests.hpp"  // quatre dans la meme voiture : les scenarios de la 1.16.0
#include "hnh_online_voitures1161_tests.hpp"  // naitre, monter, renverser, revenir : un jeu imite plus severe (1.16.1)
#include "hnh_online_deux_roues_tests.hpp"  // les motos, les velos et les bateaux (1.17) ; seulement quand un essai le demande : tests\DeuxRoues1161.cpp
#include "hnh_online_corps_quatre_tests.hpp"  // les corps des autres quand la soiree tourne mal
#include "hnh_online_ecrase_quatre_tests.hpp"  // une voiture arrive, et n'ecrase personne
#include "hnh_online_gestes_quatre_tests.hpp"  // 1.16.1 : ce que fait un joueur a pied se voit chez les autres
#include "hnh_online_doubles_quatre_tests.hpp"  // 1.16.1 : un ami, un corps
#include "hnh_online_pause_quatre_tests.hpp"  // le menu Echap et la carte au milieu de la partie
namespace quatre {

// L'hote passe la main, en voiture, a celui qui est assis a cote de lui. Le nouvel hote ne sort pas de la partie, mais il change de place (de 1 a 0) : ce que
// son PC savait de la place 0, c'etait l'autre. Il n'est donc pas pris pour le conducteur, meme si la main est passee pendant un court chargement chez lui.
void LaMainPasse(bool charge) {
    struct Avant { Avant() { PlaceDeLHote() = false; } ~Avant() { PlaceDeLHote() = true; } } const avant;  // les places changent avec l'hote : la bibliotheque d'avant
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    SeVoir(s);
    s.Poser(0, Porte(s.P(0).monde.etres[10], -1.6f)), s.Poser(1, Porte(s.P(1).monde.etres[10])), s.Poser(2, {104, 90, 30}), s.Poser(3, {90, 95, 30});
    s.Passe(2000);
    s.P(0).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(1500);
    s.Appuyer(1);
    s.Passe(1500);
    const int n = Dedans(s, 0, ve::kVolant);
    CHECK(n && Dedans(s, 1, 0) == n && s.Pareil("avant de passer la main") && s.Fautes("avant de passer la main"));
    s.Blessures(false);  // la regle choisie pendant la partie reste celle de la partie, quel que soit l'hote
    s.Passe(500);
    if (charge) s.P(1).charge = true, s.Passe(2000);
    s.PasserLaMain(1);
    if (charge) s.Passe(1500), s.P(0).charge = false;
    s.Passe(8000);
    CHECK(s.Pareil("la main est passee") && s.Fautes("la main est passee"));
    for (int k = 0; k < kPcs; ++k) CHECK(!s.Permis(k));
    for (int k = 0; k < kPcs; ++k) CHECK(s.P(k).monde.ANous(false) == 3 && s.P(k).monde.Voitures(kHistoire) == 1);
    // l'ancien hote descend, le nouveau prend le volant et roule ; puis la soiree finit proprement
    s.P(1).monde.Descendre(Monde::moi);
    s.Passe(2000);
    s.Appuyer(0);
    s.Passe(1500);
    s.P(0).roule = 12, s.P(0).vire = 0.2f;
    s.Passe(4000);
    s.P(0).roule = s.P(0).vire = 0;
    s.Passe(2500);
    CHECK(Dedans(s, 0, ve::kVolant) && s.Pareil("le nouvel hote a conduit") && s.Fautes("le nouvel hote a conduit"));
    s.Quitter(0);
    s.Passe(4000);
    for (int k = 0; k < kPcs; ++k) CHECK(s.Propre(k, "la fin, apres la main passee"));
}

void Tout() {
    const auto avant = shvi::api();
    const shvi_api jeu = Interface();
    shvi::api() = &jeu;
    const char* const garde = std::getenv("SHVI_EXPERIMENTAL_VEHICLE");
    const std::string mot = garde ? garde : "";
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", "1");
    Severite();
    LectureCreationVoiture();
    VisibiliteEnContinu();
    PassagerProtege();
    VoituresAQuatre();
    Voitures1161();
    SeBattre();
    LesGestes();
    CorpsAQuatre();
    EcraseAQuatre();
    DoublesAQuatre();
    PartirDeLoin();
    LaMainPasse(false);
    LaMainPasse(true);
    LaPause();
    {
        const auto soiree = std::make_unique<Soiree>();
        Soiree& s = *soiree;
        for (auto& p : s.pc) p->monde.ecran = true;
        SeVoir(s);
        Coups(s);
        Ensemble(s);
        Ensemble2(s);
        PartirRevenir(s);
        MortAuVolant(s);
        Coupure(s);
        PassagerCoupe(s);
        Taxi(s);
        ChangerDePersonnage(s, 2);
        Recharger(s, 3, false);
        Recharger(s, 0, true);
        QuitterEnRoute(s);
        ChangerDePersonnage(s, 3);
        Arracher(s);
        Loin(s);
        Compagnon(s);
        Echange(s);
        VolantAussitot(s);
        NeufVoitures(s);
        FauxModeles(s);
        Explosions(s);
        Bornes(s);
        Fin(s);
        Encore(s);
        int appels = 0;
        for (int k = 0; k < kPcs; ++k) appels += s.P(k).monde.appels;
        std::printf("en ligne a quatre : %.0f s de partie, %d images, %d appels au jeu par image ; ecart au pire %.2f m a pied, %.2f m en voiture, %u ms de retard ; evenements refuses :", (s.cable.ms - 1000) / 1000.0, s.images,
                    appels / std::max(1, s.images), s.pireAPied, s.pireAssis, s.pireRetard);
        for (const auto& [r, n] : s.cable.refus) std::printf(" %d fois %d", n, r);
        std::printf("%s\n", s.cable.refus.empty() ? " aucun" : "");
        CHECK(s.cable.refus.empty());
    }
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", mot.c_str());
    shvi::api() = avant;
    g_m = nullptr;
    g_c = nullptr;
}

}  // namespace quatre
