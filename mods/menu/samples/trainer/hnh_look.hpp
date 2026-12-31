// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : choisir le corps, la coiffure et les vetements du personnage (inclus par trainer.hpp).
//
// Dans ce jeu tout cela est fait d'elements portes, un par partie du corps. On suit la suite du jeu : remplir une demande avec
// tout ce que porte le personnage, y changer un element, la charger, attendre, la poser, la rendre (src/games/gta6/hnh_tenue.h).
// Attendre veut dire : jusqu'a ce que tout soit arrive du disque. Le jeu refuse toute pose avant, quelle que soit la piece.
// Trois façons de poser, l'une apres l'autre, jusqu'a ce qu'il la porte vraiment ; celle qui a marche est dans le journal.
// Un seul changement a la fois ; ce qu'il portait avant est garde, pour le remettre ; tout est ecrit dans shvi.log.
#pragma once
#include "hnh_garde.hpp"
#include "hnh_langue.hpp"

namespace trainer::hnh {

// Les fonctions du jeu qui n'ont pas de nom connu : elles ne sont que dans leur famille, pas dans « all ».
namespace jeu {
using shvi::nativedb::PLAYER::_0xF3C87E2F9F2FF6B1;    // une demande vide -> son numero
using shvi::nativedb::_UNNAMED::_0xB50C7619AE6B8700;  // (personnage, demande) : y mettre tout ce qu'il porte
using shvi::nativedb::_UNNAMED::_0x015459341C6A1F83;  // (demande, element) : l'enlever
using shvi::nativedb::MISC::_0x702229C7017811F7;      // (demande, element | etat << 32) : l'ajouter
using shvi::nativedb::_UNNAMED::_0x8D7FC24751107432;  // (demande) : la rendre
using shvi::nativedb::_UNNAMED::_0xB9548C32BD16DC09;  // (personnage, element) : le porte-t-il ?
}  // namespace jeu

// Les parties connues : le mot du jeu, et comment le dire (en anglais : le mot lui-meme, sauf mention). Une partie inconnue garde
// son numero.
struct Partie { const char* mot; const char* fr; const char* en = nullptr; };
inline constexpr Partie kParties[] = {
    {"hair", "Cheveux"}, {"haircolor", "Teinte des cheveux", "Hair tint"}, {"beard", "Barbe"}, {"beards", "Barbe"}, {"beardcolor", "Teinte de la barbe", "Beard tint"},
    {"mustache", "Moustache"}, {"mustachecolor", "Teinte de la moustache", "Moustache tint"}, {"stubble", "Barbe naissante"}, {"stubblecolor", "Teinte de la barbe naissante", "Stubble tint"},
    {"brows", "Sourcils"}, {"eyebrows", "Sourcils"}, {"lashes", "Cils"},
    {"bodyhair", "Poils", "Body hair"}, {"head", "Tête"}, {"heads", "Tête"}, {"face", "Visage"}, {"eyes", "Yeux"}, {"teeth", "Dents"}, {"skin", "Peau"},
    {"torso", "Torse"}, {"upper", "Haut du corps", "Upper body"}, {"lower", "Bas du corps", "Lower body"}, {"legs", "Jambes"}, {"arms", "Bras"}, {"hands", "Mains"},
    {"feet", "Pieds"}, {"body", "Corps"}, {"nails", "Ongles"}, {"makeup", "Maquillage"}, {"tattoo", "Tatouages"}, {"tattoos", "Tatouages"},
    {"hat", "Chapeau"}, {"hats", "Chapeau"}, {"headwear", "Chapeau"}, {"helmet", "Casque"}, {"helmets", "Casque"}, {"hood", "Capuche"},
    {"glasses", "Lunettes"}, {"eyewear", "Lunettes"}, {"mask", "Masque"}, {"masks", "Masque"}, {"earring", "Boucles d'oreilles"},
    {"earrings", "Boucles d'oreilles"}, {"piercing", "Piercings"}, {"piercings", "Piercings"}, {"necklace", "Collier"},
    {"necklaces", "Collier"}, {"neck", "Cou"}, {"neckwear", "Collier"}, {"chain", "Chaîne"}, {"scarf", "Écharpe"}, {"tie", "Cravate"},
    {"shirt", "Haut"}, {"shirts", "Haut"}, {"top", "Haut"}, {"tops", "Haut"}, {"tshirts", "T-shirt", "T-shirt"}, {"tanktops", "Débardeur", "Tank top"},
    {"sweatshirts", "Sweat", "Sweatshirt"}, {"hoodies", "Sweat à capuche", "Hoodie"}, {"undershirt", "Sous le haut"}, {"hoodie", "Sweat"},
    {"jacket", "Veste"}, {"jackets", "Veste"}, {"outerwear", "Veste"}, {"coat", "Manteau"}, {"coats", "Manteau"}, {"suit", "Costume"},
    {"dress", "Robe"}, {"dresses", "Robe"}, {"skirt", "Jupe"}, {"skirts", "Jupe"}, {"pants", "Pantalon"}, {"trousers", "Pantalon"}, {"bottoms", "Pantalon"},
    {"shorts", "Short"}, {"underwear", "Sous-vêtements"}, {"bra", "Soutien-gorge"}, {"swimwear", "Maillot de bain"}, {"belt", "Ceinture"},
    {"belts", "Ceinture"}, {"shoes", "Chaussures"}, {"boots", "Bottes"}, {"footwear", "Chaussures"}, {"socks", "Chaussettes"}, {"gloves", "Gants"},
    {"watch", "Montre"}, {"watches", "Montre"}, {"bracelet", "Bracelet"}, {"bracelets", "Bracelet"}, {"ring", "Bague"}, {"rings", "Bague"},
    {"jewelry", "Bijoux"}, {"accessories", "Accessoires"}, {"bag", "Sac"}, {"bags", "Sac"}, {"backpack", "Sac à dos"},
    {"backpacks", "Sac à dos"}, {"holster", "Étui"}, {"holsters", "Étui"}, {"armor", "Gilet pare-balles", "Body armour"}, {"armour", "Gilet pare-balles", "Body armour"},
    {"armortorso", "Gilet pare-balles", "Body armour"}, {"gilets", "Gilet", "Vest"}, {"vest", "Gilet"}, {"vests", "Gilet"}, {"badge", "Badge"},
};
// Le corps lui-meme : son nom n'a pas ete retrouve, mais c'est la que le jeu lit le physique du joueur (0x2465310).
inline constexpr std::uint32_t kCorps = 0x1E047664u;
// Les deux curseurs du corps (hnh_corps.hpp) : « bodyshapeweight » et « bodyshapemuscle », les mots du jeu.
inline constexpr std::uint32_t kGraisse = 0x2F4A4518u, kMuscles = 0x0FB7213Cu;
inline constexpr bool DuCorps(std::uint32_t h) { return h == kCorps || h == kGraisse || h == kMuscles; }  // pas dans la liste des parties
// Trois autres parties dont on n'a que le numero : la peau du haut et du bas du corps, et la teinte des sourcils.
inline constexpr std::uint32_t kPeauHaut = 0x3817131Du, kPeauBas = 0x44925BFDu, kTeinteSourcils = 0xBC5D1108u;

inline std::string Code(std::uint32_t h) {
    char b[16];
    std::snprintf(b, sizeof(b), "%08X", h);
    return b;
}
// Sa place dans kParties, ou -1 : le nom, et l'ordre de la liste.
inline int RangDePartie(std::uint32_t h) {
    static const auto* const rangs = [] {
        auto* m = new std::unordered_map<std::uint32_t, int>();
        int k = 0;
        for (const Partie& p : kParties) m->emplace(HashName32(p.mot), k++);
        return m;
    }();
    auto it = rangs->find(h);
    return it == rangs->end() ? -1 : it->second;
}
inline std::string NomDePartie(std::uint32_t h) {  // vide : on ne le connait pas
    if (h == kCorps) return Dit("Corps", "Body");
    if (h == kGraisse) return Dit("Graisse", "Fat");
    if (h == kMuscles) return "Muscles";
    if (h == kPeauHaut) return Dit("Peau du haut du corps", "Upper body skin");
    if (h == kPeauBas) return Dit("Peau du bas du corps", "Lower body skin");
    if (h == kTeinteSourcils) return Dit("Teinte des sourcils", "Eyebrow tint");
    const int k = RangDePartie(h);
    if (k < 0) return {};
    const Partie& p = kParties[k];
    if (!anglais) return p.fr;
    if (p.en) return p.en;
    std::string s = p.mot;
    if (s[0] >= 'a' && s[0] <= 'z') s[0] = static_cast<char>(s[0] - 'a' + 'A');
    return s;
}

class Look {
public:
    struct Piece { std::uint32_t item = 0, state = 0, part = 0, outfit = 0; };
    struct Item { std::uint32_t item = 0, parent = 0, part = 0, state = 0, states = 0, tags = 0, shared = 0, sameState = 0; };
    struct Tag { std::uint32_t type = 0, value = 0; };
    struct Swap { std::uint32_t part = 0, remove = 0, add = 0, state = 0; int groupe = 0; };
    using Fin = std::function<void(bool arrete, const std::vector<int>& refuses)>;
    static constexpr int kPieces = 192, kDansUnePartie = 4096, kEnTout = 65536, kMontres = 400, kEtats = 64;
    // L'etat « base » : celui que les tenues du jeu donnent 87 fois sur 100. L'etat 0, elles ne le donnent jamais.
    static constexpr std::uint32_t kBase = 0x44E21C90u;
    // Jusqu'a quand attendre un chargement : tout un lot, ou un groupe seul ; au-dela, ce n'est plus une question de disque lent. Une pose
    // refusee pour une raison qui passe est redemandee quatre fois par seconde pendant ce temps.
    static constexpr std::uint32_t kAttente = 30000, kAttenteSeul = 15000, kVerification = 5000, kReessai = 250, kRedire = 10000;
    // Pourquoi un morceau n'est pas mis : le mot du journal, et comment le dire au joueur. `code` : ce que rend le noyau, dans l'ordre des
    // questions du jeu (hnh_tenue.h, Raison) ; 0 : autre chose que ces questions. `piece` : c'est elle que le jeu refuse, une autre peut aller.
    struct Motif { int code; bool piece; const char* note; const char* fr; const char* en; };
    static constexpr int kPasCharge = -19, kPeutPasser = -12, kSansRaison = -22;  // de -12 a -22 : une raison qui peut passer
    // Les façons de poser (hnh_tenue.h, PoserPar). Un noyau qui n'a que la premiere n'a pas HNH_LOOK_PLACE_BY.
    static constexpr int kParDemande = 1, kParLaFile = 2, kMoinsFin = 3;
    static constexpr Motif kMotifs[] = {
        {0, true, "pose refusee", "il n'en veut pas", "it does not want it"},
        {-11, false, "la demande n'existe plus", "la demande s'est perdue", "the request was lost"},
        {-12, false, "la demande n'est pas remplie", "la demande est restée vide", "the request stayed empty"},
        {-13, false, "le chargement n'est pas parti", "le chargement n'est pas parti", "the loading did not start"},
        {-14, false, "personnage introuvable", "personnage introuvable", "character not found"},
        {-15, false, "file des poses pleine", "trop de personnages se changent en même temps", "too many characters are changing at once"},
        {-16, false, "personnage pas affiche", "le personnage n'est pas affiché", "the character is not on screen"},
        {-17, false, "personnage sans tenue", "ce personnage n'a pas de tenue", "this character has no outfit"},
        {-18, false, "chargement pas connu", "le chargement s'est perdu", "the loading was lost"},
        {-19, false, "pas charge a temps", "pas chargé à temps", "not loaded in time"},
        {-20, false, "chargement pris par autre chose", "le chargement sert à autre chose", "the loading is used by something else"},
        {-21, false, "trop de poses sur lui", "trop de changements attendent déjà", "too many changes are already waiting"},
        {-22, true, "refus sans raison connue", "refus sans raison connue", "refused for an unknown reason"},
        {0, true, "garde l'ancien", "il garde l'ancien", "it keeps the old one"},
        {0, true, "n'enleve pas l'ancien", "il n'enlève pas l'ancien", "it will not take the old one off"},
        {0, true, "n'en veut pas", "il n'en veut pas", "it does not want it"},
        {0, true, "chargement refuse", "il ne veut pas le charger", "it will not load it"},
        {0, false, "plus de place", "plus de place pour une demande", "no room for a request"},
        {0, false, "ce qu'il porte n'est pas donne", "le jeu n'a pas dit ce que tu portes", "the game did not say what you wear"},
        {0, false, "une piece portee est oubliee du jeu", "une pièce que tu portes est rangée", "a piece you wear was put away"},
    };

    std::function<void(const std::string&)> dire, noter;
    std::function<void(const char*)> geste;  // juste avant de charger, puis de poser la tenue d'une copie : le temoin des derniers gestes
    bool tolerer = false;                    // une copie peut perdre une piece sans nom que le jeu a rangee, plutot que d'attendre toujours

    // Deux tenues posees trop pres l'une de l'autre ferment le jeu (VI:MP : un lot toutes les 350 ms). Une seule horloge pour mon personnage et pour
    // les copies : une copie attend apres n'importe quelle pose, mon personnage seulement apres celle d'une copie. C'est leur seul lien.
    struct Cadence { std::uint32_t quand = 0; bool vue = false, copie = false; };
    static Cadence& LaCadence() { static Cadence c; return c; }
    static constexpr std::uint32_t kEspace = 350, kAttenteCopie = 8000, kVerifieCopie = 200;

    // Les listes a montrer.
    std::vector<std::string> corps{kPasLu}, parties{kPasLu}, choix{kPasLu}, etats{kPasLu};
    static constexpr const char* kPasLu = "(pas encore lu)";
    bool TakeDirty() { const bool d = change_; change_ = false; return d; }

    void Nommer(std::uint32_t h, std::string nom) { if (h) noms_[h] = std::move(nom); }
    bool Lu(const Ref& ped) const { return !porte_.empty() && Same(ped, ped_); }
    bool EnCours() const { return etape_ != 0 || !attente_.empty(); }
    bool Arrive() const { return EnCours() && !retour_; }  // une piece demandee se charge encore, et ce n'est pas un retour
    bool Posee() const { return etape_ == 2; }              // envoyee au jeu : la demande doit vivre jusqu'a la verification
    const std::vector<Item>& LesCorps() const { return lesCorps_; }
    const std::vector<Item>& LesChoix() const { return lesChoix_; }
    const std::vector<std::uint32_t>& LesParties() const { return lesParties_; }
    const Piece* Porte(std::uint32_t part) const {
        for (const Piece& p : porte_) if (p.part == part) return &p;
        return nullptr;
    }

    const std::vector<Piece>& LesPieces() const { return porte_; }
    // Ce qu'il porte en ce moment, sans rien changer aux listes : une petite lecture (une vingtaine de pieces). Vide : illisible.
    static std::vector<Piece> Porter(const Ref& ped) {
        Piece w[kPieces];
        const int n = shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_LOOK_WORN"), ped.lo, ped.hi, reinterpret_cast<std::uintptr_t>(w), kPieces);
        return n > 0 ? std::vector<Piece>(w, w + std::min(n, kPieces)) : std::vector<Piece>{};
    }
    // Ce qu'il portait a cette partie avant qu'on y touche ; rien si on n'y a pas touche.
    bool Dorigine(const Ref& ped, std::uint32_t part, Piece& p) const {
        for (const Avant& a : avant_)
            if (Same(a.ped, ped) && a.part == part) { p.item = a.item; p.state = a.state; p.part = part; return true; }
        return false;
    }

    // A-t-il en ce moment autre chose que ce qu'il portait avant qu'on y touche ? `sauf` : les parties qui ne comptent pas.
    bool Touche(const Ref& ped, const std::vector<std::uint32_t>& sauf = {}) const {
        return std::any_of(avant_.begin(), avant_.end(), [&](const Avant& a) { return Same(a.ped, ped) && !Dejala(a) && std::find(sauf.begin(), sauf.end(), a.part) == sauf.end(); });
    }
    // Seulement ce qu'il porte, sans refaire les listes : le jeu a pu le rhabiller depuis la derniere lecture.
    bool Relever(const Ref& ped) {
        std::vector<Piece> w = Lu(ped) ? Porter(ped) : std::vector<Piece>{};
        if (w.empty()) return false;
        porte_ = std::move(w);
        return true;
    }
    // Le jeu a refait le meme personnage avec ce qu'on avait mis a l'ancien : « avant » reste alors ce que portait l'ancien. La ou le
    // nouveau porte autre chose, c'est le jeu qui l'a habille : rien a retenir. `portait` : ce que l'ancien portait en dernier.
    void Heriter(const Ref& ancien, const Ref& ped, const std::vector<Piece>& portait) {
        std::vector<Avant> l;
        for (const Avant& a : avant_) {
            if (!Same(a.ped, ancien) || Same(ancien, ped)) continue;
            Piece deja;
            const Piece* p = Porte(a.part);
            const auto w = std::find_if(portait.begin(), portait.end(), [&](const Piece& x) { return x.part == a.part; });
            if (Dorigine(ped, a.part, deja) || Dejala(a) || (p ? p->item : 0) != (w != portait.end() ? w->item : 0)) continue;
            l.push_back(a);
            l.back().ped = ped;
        }
        avant_.insert(avant_.end(), l.begin(), l.end());
    }
    // Ce qu'il portait avant, quand on le sait autrement : le jeu l'a charge avec une piece mise par ce menu dans une autre partie.
    void Supposer(const Ref& ped, const Piece& p) {
        Piece deja;
        if (Dorigine(ped, p.part, deja)) return;
        Avant a;
        a.ped = ped;
        a.part = p.part;
        a.item = p.item;
        a.state = p.state;
        avant_.push_back(a);
    }
    // Combien de changements sont finis ; et si le dernier etait « Tout comme avant ».
    std::uint32_t Faits() const { return faits_; }
    bool ToutRemis() const { return toutRemis_; }

    // Toute la base, rangee par numero. Une seule traversee : relire un element tout seul en coute une aussi. Elle change pendant la
    // partie (le jeu charge et decharge des vetements), donc on la relit avant de s'en servir.
    bool LireTout() {
        std::vector<Item> t(static_cast<std::size_t>(kEnTout));
        if (Demander(0, 0, kBase, t) <= 0) return false;
        std::sort(t.begin(), t.end(), [](const Item& a, const Item& b) { return a.item < b.item; });
        // Les numéros restent parfois les mêmes après un chargement, tandis que
        // le parent, le type ou les étiquettes ont changé. Ne garder ni pointeurs
        // ni noms provenant de la version précédente du catalogue.
        if (!std::equal(t.begin(), t.end(), tout_.begin(), tout_.end(), [](const Item& a, const Item& b) {
            return a.item==b.item && a.parent==b.parent && a.part==b.part && a.tags==b.tags &&
                a.states==b.states && a.state==b.state && a.shared==b.shared && a.sameState==b.sameState;
        })) {
            dites_.clear();
            tout_.assign(t.begin(), t.end());
            parPartie_.clear();
            for (std::size_t k=0;k<tout_.size();++k) parPartie_[tout_[k].part].push_back(k);
            ++revision_;
        }
        return true;
    }
    const std::vector<Item>& Tout() const { return tout_; }
    std::uint64_t Revision() const { return revision_; }
    const Item* Trouver(std::uint32_t item) const {
        const auto i = std::lower_bound(tout_.begin(), tout_.end(), item, [](const Item& a, std::uint32_t h) { return a.item < h; });
        return i != tout_.end() && i->item == item ? &*i : nullptr;
    }
    // L'etat a donner a un element quand rien ne dit mieux : « base », ou son premier. La plupart n'ont pas d'etat a eux : c'est alors
    // la liste du plus proche parent qui compte, comme dans les tenues du jeu.
    std::uint32_t EtatDe(std::uint32_t item) const {
        const Item* i = Trouver(item);
        for (int n = 0; i && n < 8; ++n) {
            if (i->states && i->state) return i->state;
            i = i->parent ? Trouver(i->parent) : nullptr;
        }
        return kBase;
    }

    // Le jeu connait-il cet element en ce moment ? Une seule question, sans relire la base.
    static bool Connu(std::uint32_t item) {
        std::uint32_t v[kEtats] = {};
        return item && shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_LOOK_STATES"), item, reinterpret_cast<std::uintptr_t>(v), kEtats) >= 0;
    }
    std::uint32_t EtatSemblable(const Item& i) const { return Naturel(i, LesEtatsDe(i)); }
    bool Accepte(const Item& i, std::uint32_t etat) const {
        const std::vector<std::uint32_t> l = LesEtatsDe(i);
        return std::find(l.begin(), l.end(), etat) != l.end();
    }
    // Pourquoi le dernier lot entier n'est pas parti (vide : une piece ou une autre a ete refusee).
    const std::string& Raison() const { return raison_; }
    // Pourquoi ce groupe n'a pas ete mis la derniere fois. Vide : il l'a ete.
    std::string Pourquoi(int groupe) const {
        const auto it = motifs_.find(groupe);
        return it == motifs_.end() ? std::string() : std::string(Dit(it->second->fr, it->second->en));
    }
    // Est-ce la piece que le jeu refuse, ou seulement le moment ?
    bool DeLaPiece(int groupe) const {
        const auto it = motifs_.find(groupe);
        return it == motifs_.end() || it->second->piece;
    }

    // ------------------------------------------------------------- les noms, et ce qui lui va (hnh_garde.hpp)
    // Ce que le jeu dit d'une piece : ses etiquettes, et celles de ses parents pour les sujets dont elle ne dit rien.
    garde::Dites LesDites(const Item& i) const {
        garde::Dites d;
        const std::vector<garde::Etiquette>& l = Etiquettes(i.part);
        std::uint32_t h = i.item, parent = i.parent;
        for (int n = 0; h && n < 6; ++n) {
            const std::size_t deja = d.size();
            for (auto k = std::lower_bound(l.begin(), l.end(), h, [](const garde::Etiquette& a, std::uint32_t x) { return a.item < x; }); k != l.end() && k->item == h; ++k)
                if (std::none_of(d.begin(), d.begin() + static_cast<std::ptrdiff_t>(deja), [&](const auto& x) { return x.first == k->type; })) d.emplace_back(k->type, k->value);
            if (n) {
                const Item* p = Trouver(h);
                parent = p ? p->parent : 0;
            }
            h = parent;
        }
        return d;
    }
    std::string NomClair(const Item& i) const {
        const auto it = noms_.find(i.item);
        return it != noms_.end() ? it->second : garde::Nom(i.part, LesDites(i));
    }
    std::string NomClair(std::uint32_t item) const {
        const Item* i = Trouver(item);
        return i ? NomClair(*i) : std::string();
    }
    std::string NomDeLaPartie(std::uint32_t h) const { return NomPartie(h); }
    // La place de sa teinte (cheveux, sourcils) dans la ligne : les plus proches du dessin d'abord, 99 pour les autres.
    int RangDeTeinte(const Item& i) const { return garde::RangDeTeinte(i.part, garde::Teinte(i.part, LesDites(i))); }
    // Homme ou femme : ce que dit l'etiquette de la piece, ou de ses parents. Sans etiquette, elle va aux deux.
    bool Convient(const Item& i) const {
        if (!sexe_ || i.part == kCorps) return true;
        bool parle = false;
        for (const auto& [type, valeur] : LesDites(i)) {
            if (type != garde::kQui) continue;
            if (valeur == sexe_) return true;
            parle = true;
        }
        return !parle;
    }
    // Les pieces d'une partie qui lui vont, sans les modeles qui ne servent que de parents.
    std::vector<Item> QuiLuiVont(std::uint32_t part) const {
        std::vector<Item> l;
        std::vector<std::uint32_t> parents;
        const auto ligne = parPartie_.find(part);
        if (ligne == parPartie_.end()) return {};
        l.reserve(ligne->second.size());
        for (std::size_t k : ligne->second) {
            const Item& i=tout_[k];
            l.push_back(i);
            if (i.parent) parents.push_back(i.parent);
        }
        std::sort(parents.begin(), parents.end());
        l.erase(std::remove_if(l.begin(), l.end(), [&](const Item& i) { return std::binary_search(parents.begin(), parents.end(), i.item) || !Convient(i); }), l.end());
        return l;
    }
    // « Chino rose », ou « Chino rose, n° 2 sur 3 » quand plusieurs ont le meme nom ; sans nom : « n° 12 sur 80 », sa place dans la liste.
    static std::vector<std::string> Numeroter(const std::vector<std::string>& noms) {
        std::unordered_map<std::string, std::size_t> combien, vus;
        for (const std::string& n : noms) if (!n.empty()) ++combien[n];
        std::vector<std::string> t;
        for (std::size_t k = 0; k < noms.size(); ++k) {
            const std::string& n = noms[k];
            if (n.empty()) t.push_back(Numero(k, noms.size()));
            else if (const std::size_t c = combien[n]; c > 1) t.push_back(n + ", " + Numero(vus[n]++, c));
            else t.push_back(n);
        }
        return t;
    }

    // Relit ce que porte le personnage, et ce qu'il pourrait porter. Faux si le jeu n'a pas fini de charger.
    // Une instance réservée à l'habillage des répliques Online. Elle garde le
    // catalogue entre deux joueurs, jamais la tenue du joueur précédent.
    bool LireReplique(const Ref& ped, bool actualiser) {
        if (EnCours() || (!replique_ && Valid(ped_))) return false;
        replique_=true;
        avant_.clear();
        corpsReplique_=corpsVoulu_=0;
        if ((actualiser || tout_.empty()) && !LireTout()) return false;
        if (!Lire(ped) || !RepliqueComplete()) return false;
        corpsReplique_=Porte(kCorps)->item;
        return true;
    }
    bool RepliqueComplete() const {
        // Un chargement peut momentanément ne fournir qu'une partie des
        // composants. Une telle lecture ne doit pas servir de tenue de départ.
        if (!replique_ || porte_.size()<2 || porte_.size()>=kPieces) return false;
        // Le corps change avec le reste (1.17) : celui d'avant, ou celui qu'on vient de lui donner.
        const auto* pieceCorps=Porte(kCorps);
        return pieceCorps && (!corpsReplique_ || pieceCorps->item==corpsReplique_ || (corpsVoulu_ && pieceCorps->item==corpsVoulu_)) &&
               std::count_if(porte_.begin(),porte_.end(),[](const Piece& p){return p.part==kCorps;})==1 &&
               std::none_of(porte_.begin(),porte_.end(),[](const Piece& p){return !p.item || !p.part;});
    }
    void AbandonnerReplique() {
        if (!replique_) return;
        Rendre();
        attente_.clear();
        echanges_.clear();
        avant_.clear();
        porte_.clear();
        ped_={};
        doux_=false;
        fin_=nullptr;
    }
    bool Lire(const Ref& ped) {
        std::vector<Piece> w = Porter(ped);
        if (w.empty()) return false;
        const bool nouveau = !Same(ped, ped_);
        porte_ = std::move(w);
        ped_ = ped;
        if (nouveau || replique_ || !sexe_) sexe_ = LireSexe();  // une premiere lecture sans corps ne dit rien : les listes resteraient sans tri
        if (replique_) return !tout_.empty();
        if (toutes_.empty()) {
            if (!LireTout()) { porte_.clear(); return false; }
            for (const Item& i : tout_)
                if (std::find(toutes_.begin(), toutes_.end(), i.part) == toutes_.end()) toutes_.push_back(i.part);
            noter("trainer: apparence : " + std::to_string(tout_.size()) + " elements, " + std::to_string(toutes_.size()) + " parties");
        }
        lesCorps_ = Semblables(kCorps);
        corps = Textes(lesCorps_);
        // d'abord les parties portees, puis celles dont le nom est connu
        lesParties_.clear();
        for (const Piece& p : porte_)
            if (!DuCorps(p.part) && std::find(lesParties_.begin(), lesParties_.end(), p.part) == lesParties_.end()) lesParties_.push_back(p.part);
        const std::size_t portees = lesParties_.size();
        for (std::uint32_t h : toutes_)
            if (h != kCorps && RangDePartie(h) >= 0 && std::find(lesParties_.begin(), lesParties_.end(), h) == lesParties_.end()) lesParties_.push_back(h);
        // toujours dans le meme ordre : le jeu, lui, range la derniere piece changee a la fin
        auto avant = [](std::uint32_t x, std::uint32_t y) {
            const auto rx = static_cast<unsigned>(RangDePartie(x)), ry = static_cast<unsigned>(RangDePartie(y));  // -1 : apres les autres
            return rx != ry ? rx < ry : x < y;
        };
        const auto milieu = lesParties_.begin() + static_cast<std::ptrdiff_t>(portees);
        std::sort(lesParties_.begin(), milieu, avant);
        std::sort(milieu, lesParties_.end(), avant);
        parties.clear();
        for (std::size_t k = 0; k < lesParties_.size(); ++k) parties.push_back(NomPartie(lesParties_[k]) + (k < portees ? "" : Dit(" (rien)", " (nothing)")));
        if (parties.empty()) parties.emplace_back(Dit("(aucune)", "(none)"));
        if (std::find(lesParties_.begin(), lesParties_.end(), partie_) == lesParties_.end()) partie_ = lesParties_.empty() ? 0 : lesParties_.front();
        ChoisirPartie(partie_);
        if (nouveau) Noter();
        change_ = true;
        return true;
    }
    int RangPartie() const {
        auto it = std::find(lesParties_.begin(), lesParties_.end(), partie_);
        return it == lesParties_.end() ? 0 : static_cast<int>(it - lesParties_.begin());
    }
    void ChoisirRang(int k) {
        if (k >= 0 && k < static_cast<int>(lesParties_.size())) ChoisirPartie(lesParties_[static_cast<std::size_t>(k)]);
    }
    void ChoisirElement(int k) {
        lesEtats_.clear();
        etats.clear();
        if (k >= 0 && k < static_cast<int>(lesChoix_.size())) {
            const Item& i = lesChoix_[static_cast<std::size_t>(k)];
            const std::vector<std::uint32_t> v = LesEtatsDe(i);
            const std::uint32_t naturel = Naturel(i, v);
            if (naturel) lesEtats_.push_back(naturel);  // celui qui irait de soi, en premier
            for (std::uint32_t e : v)
                if (e != naturel) lesEtats_.push_back(e);
            for (std::size_t e = 0; e < lesEtats_.size(); ++e) etats.push_back(Numero(e, lesEtats_.size()));
        }
        if (etats.empty()) etats.emplace_back(Dit("(une seule)", "(only one)"));
        change_ = true;
    }

    // Mettre un element de la liste. `etat` : le rang de la variante, -1 = celle qui va de soi.
    void Mettre(const Ref& ped, std::uint32_t now, bool leCorps, int k, int etat) {
        const std::vector<Item>& l = leCorps ? lesCorps_ : lesChoix_;
        if (!Lu(ped) || k < 0 || k >= static_cast<int>(l.size())) { dire(Dit("Apparence : rien à mettre, relis d'abord.", "Looks: nothing to put on, read again first.")); return; }
        if (!EnCours()) Relever(ped);  // le jeu a pu le rhabiller depuis la derniere lecture
        const Item& i = l[static_cast<std::size_t>(k)];
        Swap s;
        s.part = i.part;
        s.add = i.item;
        s.state = !leCorps && etat >= 0 && etat < static_cast<int>(lesEtats_.size()) ? lesEtats_[static_cast<std::size_t>(etat)] : Naturel(i, LesEtatsDe(i));
        if (const Piece* p = Porte(i.part)) {
            if (p->item == s.add && p->state == s.state) { dire(Dit("Apparence : c'est déjà ce que tu portes.", "Looks: you are already wearing it.")); return; }
            s.remove = p->item;
        }
        Changer(ped, now, {s}, false);
    }
    void Enlever(const Ref& ped, std::uint32_t now) {
        if (!EnCours()) Relever(ped);
        const Piece* p = Lu(ped) ? Porte(partie_) : nullptr;
        if (!p) { dire(Dit("Apparence : il n'y a rien à enlever là.", "Looks: there is nothing to take off there.")); return; }
        Swap s;
        s.part = p->part;
        s.remove = p->item;
        Changer(ped, now, {s}, false);
    }
    // Remettre comme avant : une partie, ou toutes (0). Pour toutes, une piece que le jeu refuse (il a pu la decharger) n'empeche pas
    // les autres de revenir : elle est nommee a la fin. `muet` : le depart ne se dit pas, une autre reponse vient d'etre donnee. `sauf` : les
    // parties qui restent comme elles sont.
    void Remettre(const Ref& ped, std::uint32_t now, std::uint32_t part, bool muet = false, const std::vector<std::uint32_t>& sauf = {}) {
        // un personnage pas encore lu : le comparer aux habits du precedent ne dirait rien de juste
        if (!Lu(ped)) { dire(Dit("Apparence : pas encore prêt, réessaie dans un instant.", "Looks: not ready yet, try again in a moment.")); return; }
        if (!EnCours()) Relever(ped);  // le jeu a pu le rhabiller depuis la derniere lecture
        std::vector<Swap> l;
        for (const Avant& a : avant_) {
            if (!Same(a.ped, ped) || (part && a.part != part) || std::find(sauf.begin(), sauf.end(), a.part) != sauf.end()) continue;
            const Piece* p = Porte(a.part);
            if (Dejala(a)) continue;
            Swap s;
            s.part = a.part;
            s.remove = p ? p->item : 0;
            s.add = a.item;
            s.state = a.state;
            s.groupe = part ? 0 : Endroit(a.part, static_cast<int>(l.size()));
            l.push_back(s);
        }
        if (l.empty()) { dire(Dit("Apparence : rien n'a été changé, ou tout est déjà remis.", "Looks: nothing was changed, or it is all back already.")); return; }
        if (part || EnCours()) { Changer(ped, now, std::move(l), true); return; }
        Patienter(Dit("Apparence : un instant…", "Looks: one moment…"), now, muet);
        rend_ = true;
        rendus_ = 0;
        sauf_ = sauf;
        Oublier();
        fin_ = nullptr;
        attente_.push_back(std::move(l));
        Prochain(ped, now);
    }
    void RemettrePartie(const Ref& ped, std::uint32_t now) { Remettre(ped, now, partie_); }

    // Plusieurs changements d'un coup, par groupes (Swap::groupe), sans tout perdre pour une piece : le groupe que le jeu refuse est
    // remis comme il etait, les autres continuent. Si le jeu refuse l'ensemble au chargement ou a la pose, chaque groupe est retente
    // seul. `fin` recoit les groupes refuses ; `arrete` : le personnage a change en route.
    bool Ensemble(const Ref& ped, std::uint32_t now, std::vector<Swap> l, Fin fin) {
        if (EnCours() || !Lu(ped)) return false;
        Oublier();
        rend_ = false;
        fin_ = std::move(fin);
        if (replique_)
            for (const Swap& s : l) if (s.part == kCorps && s.add) corpsVoulu_ = s.add;
        if (!replique_ && !prouve_ && Autres()) ParEtapes(l);  // une copie : tout d'un coup, son corps avec
        if (!l.empty()) attente_.push_back(std::move(l));
        Prochain(ped, now);
        return true;
    }

    // La phrase d'attente d'un changement qui part. Le jeu met parfois une minute a tout charger : elle se redit toutes les dix secondes.
    void Patienter(std::string phrase, std::uint32_t now, bool muet = false) {
        attends_ = std::move(phrase);
        ditA_ = now;
        if (!muet) dire(attends_);
    }
    // Une annulation invalide les demandes d'essayage qui ne sont pas encore
    // parties. Une pose déjà envoyée (étape 2) finit d'abord sa vérification.
    void AnnulerEssayage() {
        if (!doux_ || retour_ || !EnCours()) return;
        attente_.clear();
        if (etape_==1) {
            Rendre();
            Finir(true);
        }
    }
    // A chaque image : la suite du changement en cours, et la premiere lecture d'un nouveau personnage.
    void Suite(const Ref& ped, std::uint32_t now) {
        Avancer(ped, now);
        if (!EnCours()) attends_.clear();
        else if (!attends_.empty() && now - ditA_ >= kRedire) Patienter(attends_, now);
    }
    void Avancer(const Ref& ped, std::uint32_t now) {
        if (!etape_) {
            if (!Same(ped, ped_) && (!essai_ || now - essai_ >= 3000)) {
                essai_ = now ? now : 1;
                Lire(ped);
            }
            return;
        }
        if (!Same(ped, enCours_)) {
            Rendre();
            attente_.clear();
            if (doux_) Finir(true);
            dire(Dit("Apparence : le personnage a changé, rien n'a été fait.", "Looks: the character changed, nothing was done."));
            return;
        }
        if (etape_ == 1) {
            // (quand la tenue d'avant a du partir sans son dernier niveau de detail, inutile de l'attendre aussi longtemps)
            const bool tard = now - depuis_ >= (marche_ == kMoinsFin ? kVerification : replique_ ? kAttenteCopie : seul_ ? kAttenteSeul : kAttente);
            if (refuseA_ && !tard && now - refuseA_ < kReessai) return;
            if (TropPres(now)) return;
            int rc = shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_LOOK_READY"), demande_);
            const bool prete = rc == 1;
            facon_ = marche_ == kParLaFile ? kParLaFile : kParDemande;  // d'abord celle qui a marche
            if (replique_ && geste && (prete || tard)) geste("tenue poser");
            if (prete) rc = Poser(ped, facon_);
            else if (!rc) rc = kPasCharge;
            if (rc == kSansRaison && facon_ == kParDemande && Autres()) rc = Poser(ped, facon_ = kParLaFile);
            if (!tard && rc <= kPeutPasser && rc >= kSansRaison) {  // pas encore charge, ou une raison qui passe : ce n'est pas un refus
                if (prete) refuseA_ = now ? now : 1;
                return;
            }
            if (rc == kPasCharge && Autres()) rc = Poser(ped, facon_ = kMoinsFin);  // l'attente est finie : ce qui est deja arrive
            if (rc != 1 || !Autres()) Rendre();  // sinon elle sert encore : si rien ne change, elle repart d'une autre façon
            if (rc != 1) {
                marche_ = kParDemande;  // la suivante reprend au debut, avec toute son attente
                const Motif& m = MotifDe(rc);
                if (doux_) { Echec(ped, now, m.note); return; }
                noter(std::string("trainer: apparence : ") + m.note + " (" + std::to_string(rc) + ")");
                dire(rc == kPasCharge ? std::string(Dit("Apparence : le jeu n'a pas pu charger ça à temps, réessaie dans un instant.", "Looks: the game could not load that in time, try again in a moment."))
                                      : Dit("Apparence : le jeu a refusé de le mettre (", "Looks: the game refused to put it on (") + std::string(Dit(m.fr, m.en)) + ").");
                return;
            }
            etape_ = 2;
            depuis_ = now;
            Battre(now);
            return;
        }
        if (now - depuis_ < (replique_ ? kVerifieCopie : 500u)) return;
        // Une copie : des qu'elle porte une piece neuve, la pose est passee. Ce qui manque alors, le jeu n'en veut pas : inutile de tout reposer, et
        // les autres copies attendent. Sans piece neuve (un etat, un ordre), rien ne le prouve : lui laisser le meme temps qu'a mon personnage.
        bool bon = true, passee = false;
        for (const Swap& s : echanges_) {
            const bool fait = Fait(ped, s);
            bon = bon && fait;
            passee = passee || (replique_ && fait && s.add != s.remove);
        }
        if (replique_ && !passee && now - depuis_ < 500) return;
        const bool autre = !bon && !passee && facon_ == kParDemande && Autres();
        if (!bon && now - depuis_ < (passee ? 1000u : autre ? kVerification / 2 : kVerification)) return;
        if (autre && TropPres(now)) return;  // entre-temps un autre a pu changer d'habits : celle-ci attend son tour aussi
        if (autre && replique_ && geste) geste("tenue poser");
        if (autre && Poser(ped, facon_ = kParLaFile) == 1) {  // le jeu a dit oui, et rien n'a change : la meme tenue, par la file
            depuis_ = now;
            Battre(now);
            return;
        }
        Rendre();
        marche_ = bon ? facon_ : kParDemande;
        if (bon) noter("trainer: apparence : il la porte, façon " + std::to_string(facon_) + (facon_ == kParDemande ? " (comme les magasins du jeu)" : facon_ == kParLaFile ? " (par la file des poses)" : " (sans le dernier niveau de detail)"));
        if (doux_)  // le jeu a dit oui, mais ne l'a pas mis
            for (const Swap& s : echanges_) {
                if (!Fait(ped, s)) Refuser(s.groupe, "garde l'ancien");
                else ++bons_;
            }
        if (doux_ && bon && !seul_ && !retour_) prouve_ = true;
        Lire(ped);
        if (retour_)
            for (const Swap& s : echanges_) {
                if (doux_ ? !Fait(ped, s) : !bon) continue;
                ++rendus_;
                avant_.erase(std::remove_if(avant_.begin(), avant_.end(), [&](const Avant& a) { return Same(a.ped, ped) && a.part == s.part; }), avant_.end());
            }
        if (doux_) { Prochain(ped, now); return; }
        ++faits_;
        toutRemis_ = false;
        dire(bon ? retour_ ? Dit("Apparence : remis comme avant.", "Looks: back as before.") : Dit("Apparence : c'est changé.", "Looks: changed.")
                 : Dit("Apparence : le jeu a gardé l'ancienne.", "Looks: the game kept the old one."));
    }

    // Tout ecrire dans le journal : ce qu'il porte, les corps possibles, les etiquettes du corps porte.
    void Noter() const {
        for (const Piece& p : porte_)
            noter("trainer: porte " + Code(p.part) + " (" + NomPartie(p.part) + ") : element " + Code(p.item) + ", etat " + Code(p.state) + ", tenue " + Code(p.outfit));
        const Piece* c = Porte(kCorps);
        noter("trainer: corps : " + std::to_string(lesCorps_.size()) + " possibles, porte " + (c ? Code(c->item) : std::string("aucun")));
        for (std::size_t k = 0; k < lesCorps_.size() && k < 60; ++k) {
            const Item& i = lesCorps_[k];
            noter("trainer: corps n° " + std::to_string(k + 1) + " : " + Code(i.item) + ", parent " + Code(i.parent) + ", etat " + Code(i.state) + " (" +
                  std::to_string(i.states) + "), etiquettes " + std::to_string(i.shared) + "/" + std::to_string(i.tags));
        }
        if (!c) return;
        Tag t[64];
        const int n = shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_LOOK_TAGS"), c->item, reinterpret_cast<std::uintptr_t>(t), 64);
        for (int k = 0; k < std::min(n, 64); ++k) noter("trainer: corps porte, etiquette " + Code(t[k].type) + " = " + Code(t[k].value));
    }

    // Sans elles, un personnage a un trou : elles se remplacent, elles ne s'enlevent pas.
    static bool Vitale(std::uint32_t part) {
        static const std::uint32_t l[] = {kCorps, HashName32("heads"), HashName32("eyes"), HashName32("teeth"), kPeauHaut, kPeauBas};
        return std::find(std::begin(l), std::end(l), part) != std::end(l);
    }

private:
    struct Avant { Ref ped{}; std::uint32_t part = 0, item = 0, state = 0; };

    static int Demander(std::uint32_t part, std::uint32_t comme, std::uint32_t etat, std::vector<Item>& out) {
        const int n = shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_LOOK_ITEMS"), part, comme, etat, reinterpret_cast<std::uintptr_t>(out.data()),
                                                 static_cast<std::int32_t>(out.size()));
        out.resize(static_cast<std::size_t>(std::clamp(n, 0, static_cast<int>(out.size()))));
        return n;
    }
    bool Dejala(const Avant& a) const {
        const Piece* p = Porte(a.part);
        return p ? p->item == a.item && p->state == a.state : !a.item;
    }
    // Homme ou femme : le corps porte le dit (une seule etiquette de ce type dans tout le jeu, sur les corps). 0 : on ne sait pas.
    std::uint32_t LireSexe() const {
        const Piece* c = Porte(kCorps);
        if (!c) return 0;
        Tag t[64];
        const int n = shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_LOOK_TAGS"), c->item, reinterpret_cast<std::uintptr_t>(t), 64);
        for (int k = 0; k < std::min(n, 64); ++k)
            if (t[k].type == garde::kSexe && (t[k].value == garde::kHomme || t[k].value == garde::kFemme)) return t[k].value;
        return 0;
    }
    // Les etiquettes utiles de toute une partie, rangees par element, en une traversee de la base (hnh_tenue.h, EtiquettesDe) : les
    // demander piece par piece en couterait une chacune. Gardees jusqu'a ce que le jeu charge d'autres pieces.
    const std::vector<garde::Etiquette>& Etiquettes(std::uint32_t part) const {
        const auto [it, neuve] = dites_.try_emplace(part);
        std::vector<garde::Etiquette>& l = it->second;
        if (!neuve || !shvi::native_exists("HNH_LOOK_PART_TAGS")) return l;
        l.resize(static_cast<std::size_t>(kEnTout));
        const int n = shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_LOOK_PART_TAGS"), part, reinterpret_cast<std::uintptr_t>(garde::kTypes),
                                                 static_cast<std::int32_t>(std::size(garde::kTypes)), reinterpret_cast<std::uintptr_t>(l.data()), kEnTout);
        l.resize(static_cast<std::size_t>(std::clamp(n, 0, kEnTout)));
        l.shrink_to_fit();
        std::stable_sort(l.begin(), l.end(), [](const garde::Etiquette& a, const garde::Etiquette& b) { return a.item < b.item; });
        return l;
    }
    static bool Fait(const Ref& ped, const Swap& s) {
        return s.add ? jeu::_0xB9548C32BD16DC09(ped, static_cast<std::int32_t>(s.add)) != 0 : !jeu::_0xB9548C32BD16DC09(ped, static_cast<std::int32_t>(s.remove));
    }
    // Ce qui doit revenir ensemble : une tete avec ses yeux, un haut avec celui qu'il remplace. Les autres parties : chacune seule.
    static int Endroit(std::uint32_t part, int seule) {
        static constexpr const char* kEnsemble[][10] = {{"heads", "eyes", "brows", "lashes"},
                                                        {"sweatshirts", "hoodies", "shirts", "tshirts", "tanktops", "jackets", "vests", "gilets", "dresses"},
                                                        {"pants", "shorts", "skirts"}, {"shoes", "boots"}};
        for (std::size_t k = 0; k < std::size(kEnsemble); ++k)
            for (const char* mot : kEnsemble[k])
                if (mot && HashName32(mot) == part) return static_cast<int>(k);
        return 100 + seule;
    }
    static bool MemeEndroit(std::uint32_t a, std::uint32_t b) {
        const int x = Endroit(a, -1000);
        return a == b || (x >= 0 && x == Endroit(b, -1000));
    }
    static bool Autres() { return shvi::native_exists("HNH_LOOK_PLACE_BY"); }
    void Battre(std::uint32_t now) const { LaCadence() = {now, true, replique_}; }
    bool TropPres(std::uint32_t now) const { const Cadence& c = LaCadence(); return c.vue && (replique_ || c.copie) && now - c.quand < kEspace; }
    int Poser(const Ref& ped, int facon) const {
        return facon == kParDemande ? shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_LOOK_PLACE"), ped.lo, ped.hi, demande_)
                                    : shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_LOOK_PLACE_BY"), ped.lo, ped.hi, demande_, facon);
    }
    static const Motif& MotifDe(int code) {
        for (const Motif& m : kMotifs) if (m.code == code) return m;
        return kMotifs[0];
    }
    void Refuser(int groupe, const char* pourquoi) {
        if (std::find(refuses_.begin(), refuses_.end(), groupe) != refuses_.end()) return;
        refuses_.push_back(groupe);
        for (const Motif& m : kMotifs) if (std::string(m.note) == pourquoi) motifs_[groupe] = &m;
        noter("trainer: apparence : groupe " + std::to_string(groupe) + " : " + pourquoi);
    }
    // Un nouveau changement : ce que le jeu avait refuse avant ne compte plus.
    void Oublier() {
        refuses_.clear();
        motifs_.clear();
        raison_.clear();
        bons_ = rates_ = 0;
    }
    // Tant qu'aucun grand changement n'est passe depuis le lancement, du plus petit au plus grand : une teinte, une coiffure, un pantalon,
    // puis tout le reste d'un coup. Ce qui passe est deja mis quand la suite est refusee, et le journal dit ou cela s'arrete.
    void ParEtapes(std::vector<Swap>& l) {
        // une piece portee que le jeu a oubliee ne tient que dans une demande qui la remplace : alors tout ensemble
        if (std::any_of(l.begin(), l.end(), [](const Swap& s) { return s.remove && !Connu(s.remove); })) return;
        for (const char* mot : {"haircolor", "hair", "pants"}) {
            const std::uint32_t part = HashName32(mot);
            const auto s = std::find_if(l.begin(), l.end(), [&](const Swap& x) { return x.add && x.part == part; });
            if (s == l.end()) continue;
            const int g = s->groupe;
            std::vector<Swap> un;
            for (const Swap& x : l) if (x.groupe == g) un.push_back(x);
            l.erase(std::remove_if(l.begin(), l.end(), [&](const Swap& x) { return x.groupe == g; }), l.end());
            attente_.push_back(std::move(un));
        }
    }
    // Un lot entier a echoue : ses groupes un par un, ou, s'il n'en avait qu'un, c'est lui que le jeu refuse.
    void Separer(const char* pourquoi) {
        std::vector<int> groupes;
        for (const Swap& s : echanges_)
            if (std::find(groupes.begin(), groupes.end(), s.groupe) == groupes.end()) groupes.push_back(s.groupe);
        if (groupes.size() < 2) {
            if (!groupes.empty()) Refuser(groupes.front(), pourquoi);
        } else if (replique_) {  // quarante pieces : la fautive se trouve en quelques lots, pas en quarante
            const auto milieu = groupes.begin() + static_cast<std::ptrdiff_t>((groupes.size() + 1) / 2);
            std::vector<Swap> un, deux;
            for (const Swap& s : echanges_) (std::find(groupes.begin(), milieu, s.groupe) != milieu ? un : deux).push_back(s);
            attente_.insert(attente_.begin(), std::move(deux));
            attente_.insert(attente_.begin(), std::move(un));
        } else {
            noter(std::string("trainer: apparence : ") + pourquoi + ", les groupes un par un");
            for (int g : groupes) {
                std::vector<Swap> un;
                for (const Swap& s : echanges_) if (s.groupe == g) un.push_back(s);
                attente_.push_back(std::move(un));
            }
            // d'abord ceux qui remplacent une piece oubliee du jeu : la demande des autres ne pourrait pas la garder
            std::stable_partition(attente_.begin(), attente_.end(), [](const std::vector<Swap>& lot) {
                return std::any_of(lot.begin(), lot.end(), [](const Swap& s) { return s.remove && !Connu(s.remove); });
            });
        }
    }
    void Echec(const Ref& ped, std::uint32_t now, const char* pourquoi) {
        const bool piece = std::any_of(std::begin(kMotifs), std::end(kMotifs), [&](const Motif& m) { return m.piece && std::string(m.note) == pourquoi; });
        if (piece || bons_ || ++rates_ < 2) Separer(pourquoi);
        else Arreter(pourquoi);
        Prochain(ped, now);
    }
    // Deux lots de suite, rien de mis, et les pieces n'y sont pour rien (le disque, ou le personnage) : les suivants attendraient pour la
    // meme reponse. On s'arrete la, et la phrase dit pourquoi.
    void Arreter(const char* pourquoi) {
        noter(std::string("trainer: apparence : ") + pourquoi + ", rien ne passe : la suite n'est pas demandee");
        attente_.insert(attente_.begin(), std::move(echanges_));
        echanges_.clear();
        const std::vector<std::vector<Swap>> lots = std::move(attente_);
        attente_.clear();
        for (const std::vector<Swap>& lot : lots)
            for (const Swap& s : lot) Refuser(s.groupe, pourquoi);
        const std::string dit = lots.front().empty() ? std::string(pourquoi) : Pourquoi(lots.front().front().groupe);
        raison_ = Dit("Apparence : rien n'a pu être mis (", "Looks: nothing could be put on (") + dit + Dit("). Réessaie dans un instant.", "). Try again in a moment.");
    }
    void Prochain(const Ref& ped, std::uint32_t now) {
        while (!attente_.empty() && !etape_) {
            std::vector<Swap> l = std::move(attente_.front());
            attente_.erase(attente_.begin());
            Changer(ped, now, std::move(l), rend_, true);
        }
        if (!etape_) Finir(false);
    }
    void Finir(bool arrete) {
        doux_ = false;
        ++faits_;
        toutRemis_ = rend_ && !arrete && rendus_ > 0;
        if (rend_ && !arrete) DireRendu();
        rend_ = false;
        const Fin f = std::move(fin_);
        fin_ = nullptr;
        const std::vector<int> r = std::move(refuses_);
        refuses_.clear();
        if (f) f(arrete, r);
    }
    void DireRendu() const {
        std::string manque;
        for (int tour = 0; tour < 2 && manque.empty(); ++tour)  // les pieces a remettre ; s'il n'y en a pas, les parties a vider
            for (const Avant& a : avant_) {
                if (!Same(a.ped, ped_) || Dejala(a) || (tour == 0 && !a.item) || std::find(sauf_.begin(), sauf_.end(), a.part) != sauf_.end()) continue;
                const std::string n = NomClair(a.item);
                manque += (manque.empty() ? "" : ", ") + NomPartie(a.part) + (n.empty() ? "" : " (" + n + ")");
            }
        if (!rendus_) dire(raison_.empty() ? std::string(Dit("Apparence : le jeu n'a rien voulu remettre, réessaie plus tard.", "Looks: the game would not put anything back, try again later.")) : raison_);
        else if (manque.empty()) dire(Dit("Apparence : remis comme avant.", "Looks: back as before."));
        else dire(Dit("Apparence : remis comme avant, mais le jeu refuse : ", "Looks: back as before, but the game refuses: ") + manque +
                  Dit(". Réessaie dans un instant.", ". Try again in a moment."));
    }
    // Les etats qu'un element accepte : les siens, sinon ceux de son plus proche parent qui en a (la plupart n'en ont pas a eux).
    std::vector<std::uint32_t> LesEtatsDe(const Item& i) const {
        std::vector<std::uint32_t> l;
        std::uint32_t h = i.item, parent = i.parent;
        for (int n = 0; h && n < 8 && l.empty(); ++n) {
            std::uint32_t v[kEtats] = {};
            const int c = shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_LOOK_STATES"), h, reinterpret_cast<std::uintptr_t>(v), kEtats);
            for (int e = 0; e < std::min(c, kEtats); ++e)
                if (v[e]) l.push_back(v[e]);
            if (n) {
                const Item* p = Trouver(h);
                parent = p ? p->parent : 0;
            }
            h = parent;
        }
        return l;
    }
    // Celui qui va de soi : l'etat de la piece portee si l'element l'a aussi, sinon « base », sinon son premier. Jamais 0 quand il y en a.
    std::uint32_t Naturel(const Item& i, const std::vector<std::uint32_t>& l) const {
        const auto a = [&](std::uint32_t e) { return e && std::find(l.begin(), l.end(), e) != l.end(); };
        if (i.states && i.sameState && i.state) return i.state;  // le noyau l'a deja regarde
        const Piece* p = Porte(i.part);
        if (!i.states && p && a(p->state)) return p->state;
        if (a(kBase)) return kBase;
        return i.state ? i.state : l.empty() ? 0 : l.front();
    }
    // Les elements d'une partie : celui qu'il porte d'abord, puis ceux qui ressemblent le plus au sien (memes etiquettes).
    std::vector<Item> Semblables(std::uint32_t part) const {
        const Piece* p = Porte(part);
        const Piece* c = Porte(kCorps);
        std::vector<Item> l(static_cast<std::size_t>(kDansUnePartie));
        Demander(part, p ? p->item : c ? c->item : 0, p ? p->state : 0, l);
        const std::uint32_t sien = p ? p->item : 0;
        std::uint32_t parent = 0;
        for (const Item& i : l) if (i.item == sien) parent = i.parent;
        // d'abord ce qui lui va ; la piece portee reste toujours, et si rien d'autre ne va, on montre tout
        std::vector<Item> vont;
        for (const Item& i : l) if (i.item == sien || Convient(i)) vont.push_back(i);
        if (vont.size() > (sien ? 1u : 0u)) l = std::move(vont);
        std::sort(l.begin(), l.end(), [&](const Item& a, const Item& b) {
            if ((a.item == sien) != (b.item == sien)) return a.item == sien;
            if (a.shared != b.shared) return a.shared > b.shared;
            if (parent && (a.parent == parent) != (b.parent == parent)) return a.parent == parent;
            return a.item < b.item;
        });
        if (l.size() > static_cast<std::size_t>(kMontres)) l.resize(static_cast<std::size_t>(kMontres));
        return l;
    }
    std::string NomPartie(std::uint32_t h) const {
        if (auto it = noms_.find(h); it != noms_.end()) return it->second;
        const std::string n = NomDePartie(h);
        return n.empty() ? Dit("Partie ", "Part ") + Code(h) : n;
    }
    static std::string Numero(std::size_t k, std::size_t n) {
        return Dit("n° ", "no. ") + std::to_string(k + 1) + Dit(" sur ", " of ") + std::to_string(n);
    }
    std::vector<std::string> Textes(const std::vector<Item>& l) const {
        std::vector<std::string> noms;
        for (const Item& i : l) noms.push_back(noms_.count(i.item) ? std::string() : garde::Nom(i.part, LesDites(i)));
        std::vector<std::string> t = Numeroter(noms);
        for (std::size_t k = 0; k < l.size(); ++k) {
            const auto it = noms_.find(l[k].item);
            const Piece* p = Porte(l[k].part);
            if (it != noms_.end()) t[k] = it->second + ", " + t[k];
            if (p && p->item == l[k].item) t[k] += Dit(" (le tien)", " (yours)");
        }
        if (t.empty()) t.emplace_back(Dit("(aucun)", "(none)"));
        return t;
    }
    void ChoisirPartie(std::uint32_t part) {
        partie_ = part;
        lesChoix_ = part ? Semblables(part) : std::vector<Item>{};
        choix = Textes(lesChoix_);
        ChoisirElement(0);
    }
    // Remplit la demande : d'abord tout ce qui s'enleve, puis tout ce qui se met (une chemise et un sweat sont deux parties : l'une
    // part avant que l'autre arrive). Rend la phrase du refus, ou rien. En `doux_`, un groupe refuse est defait et retire de `l`.
    std::string Remplir(std::vector<Swap>& l) {
        const auto d = static_cast<std::int32_t>(demande_);
        const auto enlever = [d](std::uint32_t e) { return jeu::_0x015459341C6A1F83(d, static_cast<std::int32_t>(e)) != 0; };
        const auto mettre = [d](std::uint32_t e, std::uint32_t etat) { return jeu::_0x702229C7017811F7(d, e | (std::uint64_t{etat} << 32)) != 0; };
        std::vector<char> enleve(l.size(), 0), mis(l.size(), 0);
        std::vector<int> non;
        const auto refuse = [&](int g) { return std::find(non.begin(), non.end(), g) != non.end(); };
        const auto defaire = [&](int g, const char* pourquoi) {
            for (std::size_t k = 0; k < l.size(); ++k)
                if (l[k].groupe == g && mis[k]) enlever(l[k].add);
            for (std::size_t k = 0; k < l.size(); ++k) {
                if (l[k].groupe != g || !enleve[k]) continue;
                std::uint32_t etat = 0;
                for (const Piece& p : porte_) if (p.item == l[k].remove) etat = p.state;
                if (!mettre(l[k].remove, etat)) perdue_ = true;
            }
            non.push_back(g);
            Refuser(g, pourquoi);
        };
        for (std::size_t k = 0; k < l.size(); ++k) {
            const Swap& s = l[k];
            if (!s.remove || refuse(s.groupe)) continue;
            enleve[k] = enlever(s.remove) ? 1 : 0;
            if (enleve[k] || !Connu(s.remove)) continue;  // oubliee du jeu : il ne l'a pas recopiee dans la demande, elle n'y est deja plus
            if (!doux_) return Dit("Apparence : le jeu n'a pas enlevé l'ancien.", "Looks: the game did not take the old one off.");
            defaire(s.groupe, "n'enleve pas l'ancien");
        }
        for (std::size_t k = 0; k < l.size(); ++k) {
            const Swap& s = l[k];
            if (!s.add || refuse(s.groupe)) continue;
            mis[k] = mettre(s.add, s.state) ? 1 : 0;
            if (mis[k]) continue;
            if (!doux_) return Dit("Apparence : le jeu n'en veut pas.", "Looks: the game does not want it.");
            defaire(s.groupe, "n'en veut pas");
        }
        l.erase(std::remove_if(l.begin(), l.end(), [&](const Swap& s) { return refuse(s.groupe); }), l.end());
        return {};
    }
    // La demande remplace toute la tenue, et le jeu n'y recopie pas une piece portee dont il n'a plus la fiche (il range ses vetements
    // pendant la partie) : la poser telle quelle l'enleverait, jusqu'a la tete. A cet endroit du corps, ce qu'il portait avant qu'on y
    // touche revient donc dans la meme demande. Faux : on n'a rien a mettre a la place, il ne faut rien poser.
    bool Completer(const Ref& ped, const std::vector<Swap>& l) const {
        const auto d = static_cast<std::int32_t>(demande_);
        std::vector<std::uint32_t> refaits;
        for (const Piece& p : porte_) {
            if (Connu(p.item) || std::any_of(l.begin(), l.end(), [&](const Swap& s) { return s.remove == p.item; })) continue;
            // Une copie n'a pas d'avant. Un habit de moins ne se perd pas longtemps : le vrai revient des que le jeu le recharge. Jamais la tete ni le corps.
            if (replique_ && !Vitale(p.part) && (tolerer || !NomDePartie(p.part).empty())) continue;
            if (std::any_of(refaits.begin(), refaits.end(), [&](std::uint32_t h) { return MemeEndroit(h, p.part); })) continue;
            Piece a;
            if (!Dorigine(ped, p.part, a) || a.item == p.item || std::any_of(l.begin(), l.end(), [&](const Swap& s) { return MemeEndroit(s.part, p.part); })) return false;
            refaits.push_back(p.part);
            noter("trainer: apparence : " + Code(p.item) + " (" + NomPartie(p.part) + ") est oubliee du jeu, celle d'avant revient");
            for (const Avant& v : avant_) {
                if (!Same(v.ped, ped) || !MemeEndroit(v.part, p.part) || Dejala(v)) continue;
                if (const Piece* w = Porte(v.part); w && Connu(w->item) && !jeu::_0x015459341C6A1F83(d, static_cast<std::int32_t>(w->item))) return false;
                if (v.item && !jeu::_0x702229C7017811F7(d, v.item | (std::uint64_t{v.state} << 32))) return false;
            }
        }
        return true;
    }
    void Changer(const Ref& ped, std::uint32_t now, std::vector<Swap> l, bool retour, bool doux = false) {
        if (etape_ || (!doux && !attente_.empty())) { dire(Dit("Apparence : attends la fin du changement d'avant.", "Looks: wait for the last change to finish.")); return; }
        if ((!Relever(ped) || (replique_ && !RepliqueComplete())) && replique_) {
            for (const Swap& s : l) Refuser(s.groupe, "ce qu'il porte n'est pas donne");
            return;
        }
        perdue_ = false;
        doux_ = doux;
        seul_ = doux && std::all_of(l.begin(), l.end(), [&](const Swap& s) { return s.groupe == l.front().groupe; });
        const auto rate = [&](const std::string& phrase, const char* pourquoi) {
            if (!doux) { dire(phrase); return; }
            raison_ = phrase;
            for (const Swap& s : l) Refuser(s.groupe, pourquoi);
        };
        demande_ = static_cast<std::uint32_t>(jeu::_0xF3C87E2F9F2FF6B1());
        if ((demande_ & 0xFFFF) == 0xFFFF) { demande_ = 0xFFFFFFFFu; rate(Dit("Apparence : le jeu n'a pas de place pour ça.", "Looks: the game has no room for that."), "plus de place"); return; }
        for (const Swap& s : l)
            noter("trainer: apparence : " + Code(s.part) + " (" + NomPartie(s.part) + ") : " + Code(s.remove) + " -> " + Code(s.add) + ", etat " + Code(s.state));
        if (!jeu::_0xB50C7619AE6B8700(ped, static_cast<std::int32_t>(demande_))) {
            Rendre();
            rate(Dit("Apparence : le jeu n'a pas donné ce que tu portes.", "Looks: the game did not say what you wear."), "ce qu'il porte n'est pas donne");
            return;
        }
        if (const std::string non = Remplir(l); !non.empty()) { Rendre(); dire(non); return; }
        if (perdue_ || l.empty()) {  // en doux : il ne reste rien a mettre, ou cette demande a un trou et le reste repart dans une neuve
            Rendre();
            if (!l.empty()) attente_.insert(attente_.begin(), std::move(l));
            return;
        }
        if (!Completer(ped, l)) {
            Rendre();
            rate(Dit("Apparence : le jeu a rangé une pièce que tu portes, je ne change rien pour ne pas la perdre. Réessaie plus tard.",
                     "Looks: the game put away a piece you wear, so nothing is changed to keep it. Try again later."), "une piece portee est oubliee du jeu");
            return;
        }
        if (replique_ && geste) geste("tenue charger");
        if (shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_LOOK_LOAD"), demande_) != 1) {
            Rendre();
            if (!doux) { dire(Dit("Apparence : le jeu ne veut pas charger ça.", "Looks: the game will not load that.")); return; }
            echanges_ = std::move(l);
            Separer("chargement refuse");
            return;
        }
        // ce qu'il portait avant qu'on y touche, une fois par partie
        if (!retour)
            for (const Swap& s : l) {
                if (std::any_of(avant_.begin(), avant_.end(), [&](const Avant& a) { return Same(a.ped, ped) && a.part == s.part; })) continue;
                const Piece* p = Porte(s.part);
                Avant a;
                a.ped = ped;
                a.part = s.part;
                a.item = p ? p->item : 0;
                a.state = p ? p->state : 0;
                avant_.push_back(a);
            }
        echanges_ = std::move(l);
        retour_ = retour;
        enCours_ = ped;
        depuis_ = now;
        refuseA_ = 0;
        etape_ = 1;
        if (!doux) Patienter(Dit("Apparence : un instant…", "Looks: one moment…"), now);
    }
    void Rendre() {
        if (demande_ != 0xFFFFFFFFu) jeu::_0x8D7FC24751107432(static_cast<std::int32_t>(demande_));
        demande_ = 0xFFFFFFFFu;
        etape_ = 0;
    }

    std::unordered_map<std::uint32_t, std::string> noms_;
    std::vector<Piece> porte_;
    std::vector<Item> lesCorps_, lesChoix_, tout_;
    std::unordered_map<std::uint32_t, std::vector<std::size_t>> parPartie_;
    std::uint64_t revision_ = 0;
    bool replique_ = false;
    std::uint32_t corpsReplique_ = 0, corpsVoulu_ = 0;
    mutable std::unordered_map<std::uint32_t, std::vector<garde::Etiquette>> dites_;  // par partie
    std::vector<std::uint32_t> toutes_, lesParties_, lesEtats_;
    std::uint32_t partie_ = 0, sexe_ = 0, faits_ = 0;
    Ref ped_{}, enCours_{};
    std::vector<Avant> avant_;
    std::vector<std::uint32_t> sauf_;  // les parties que le dernier « comme avant » a laissees
    std::vector<Swap> echanges_;
    std::uint32_t demande_ = 0xFFFFFFFFu, depuis_ = 0, essai_ = 0;
    int etape_ = 0;  // 0 rien, 1 se charge, 2 pose et a verifier
    int rendus_ = 0;  // les pieces revenues, pendant « Tout comme avant »
    bool retour_ = false, change_ = false;
    // les changements par groupes : les lots qui attendent, les groupes refuses, ce qu'il faut appeler a la fin
    std::vector<std::vector<Swap>> attente_;
    std::unordered_map<int, const Motif*> motifs_;  // par groupe : pourquoi il n'est pas mis
    std::uint32_t refuseA_ = 0;                     // la derniere pose refusee pour une raison qui passe
    int facon_ = kParDemande, marche_ = kParDemande;  // la façon de cette pose, et celle qui a mis la tenue d'avant
    int bons_ = 0, rates_ = 0;                      // dans ce changement : les pieces mises, et les lots rates sans qu'une piece y soit pour rien
    bool prouve_ = false;                           // un lot entier est deja passe depuis le lancement
    std::vector<int> refuses_;
    Fin fin_;
    bool doux_ = false, seul_ = false, rend_ = false, toutRemis_ = false, perdue_ = false;
    std::string raison_, attends_;  // attends_ : la phrase a redire tant que ca dure
    std::uint32_t ditA_ = 0;
};

}  // namespace trainer::hnh
