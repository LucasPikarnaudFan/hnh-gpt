// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : l'allure de James Lee pour Jason, en un bouton, et une ligne par partie (inclus par trainer.hpp).
//
// Rien n'est ajoute au jeu : ce sont des pieces de sa propre garde-robe, trouvees par leurs etiquettes (coupe « curtains », teinte
// « red_dark », sweat ras du cou clair, chinos roses...). Le jeu charge et decharge des vetements pendant la partie : chaque partie a donc
// une liste de candidats, du meilleur au plus sur, et on prend le premier qu'il connait a ce moment-la.
// Quand une meilleure piece arrive et reste, elle remplace, tant que le joueur n'a rien choisi lui-meme.
// La tete reste celle de Jason : aucune tete du jeu n'est James Lee, et le joueur n'en veut pas d'autre a la place (29 decembre). Un visage
// de passant ne se met que s'il le choisit dans la ligne, ou s'il l'a garde : la tete, ses yeux, ses sourcils et ses cils ensemble, barbe et
// moustache enlevees. Le jeu ne l'a pas partout : on le redemande doucement, et s'il le range pendant qu'il est porte, l'autre version de la
// meme personne ou la tete de Jason le remplace dans la meme demande : jamais de personnage sans tete.
// Quand le jeu impose une tete (une mission, une cinematique), on la laisse : ce visage revient quand celle de Jason est de retour.
// La vraie tete de James Lee vient du moteur, au lancement, sur celle de Jason (LaVraieTete) : ce menu ne la voit pas. Quand elle est la, il
// ote la barbe en relief, met les cheveux, et note sur le disque ce qu'il y avait avant, pour le rendre le jour ou elle n'y est plus.
// Une piece refusee n'empeche pas les autres (Look::Ensemble), et la phrase dit laquelle manque, et pourquoi.
#pragma once
#include "hnh_look.hpp"

namespace trainer::hnh {

inline constexpr std::uint32_t kJason = 0x072B3FF4u, kLucia = 0xD058819Fu;  // « player_jason », « player_lucia »
inline constexpr std::uint32_t kCorpsDeJason = 0x3D95302Fu;                  // lu dans une vraie partie ; ce look ne change jamais le corps
// Son visage a lui, lu de meme et connu du jeu dans les six releves : pour y revenir quand « avant » est perdu (une autre partie).
struct PieceDeJason { const char* partie; std::uint32_t item; };
inline constexpr PieceDeJason kVisageDeJason[] = {{"heads", 0x1FFA54DCu}, {"eyes", 0x90355D25u}, {"brows", 0x025F155Au}, {"lashes", 0x5D08BCE5u}, {"beard", 0x1F9F4954u}};
// Un collier par-dessus le tissu : l'etat que les tenues du jeu donnent le plus souvent au collier de secours (21 fois sur 33).
inline constexpr std::uint32_t kCollierDessus = 0xF9C6DDD4u;

// Les visages de passants proposes apres celui de Jason : la tete (et l'autre version de la meme personne, ou 0), puis ses yeux, ses
// sourcils et ses cils. Le corps et les dents restent ceux de Jason : la couleur au bas du cou est presque la meme.
// L'ordre est celui de la ressemblance : jeunes et asiatiques, asiatiques plus ages, puis les autres jeunes, ceux que le jeu montre sans
// barbe d'abord. Chaque personne a ses yeux a elle (310 vus sur des passants, aucun sur deux personnes) : pas de couleur a part.
// Pour en ajouter un : une ligne de plus, prise dans missions\atelier\visage\liste.py. Le fichier retient la tete, pas le rang.
enum class Allure : std::uint8_t { JeuneAsiatique, Asiatique, Jeune };
struct UnVisage { std::uint32_t tetes[2], yeux, sourcils, cils; Allure allure; };
inline constexpr std::uint32_t kSourcilsCourants = 0x95CA904Fu, kCilsCourants = 0x73C1EDB8u;  // sur 147 et 196 tetes differentes
inline const std::vector<UnVisage> kVisages = {
    {{0x014D4878u, 0xB4072DEDu}, 0x672ED8CEu, 0x6894377Cu, 0x4A5DE794u, Allure::JeuneAsiatique},
    {{0x2F192801u, 0x844AD257u}, 0x177C4114u, 0x794DBB4Eu, 0x4A5DE794u, Allure::JeuneAsiatique},
    {{0x40070FF4u, 0x57E3BFA9u}, 0x49EA513Eu, kSourcilsCourants, kCilsCourants, Allure::Asiatique},
    {{0x3357AD1Du, 0xB2DA2C24u}, 0x8BC59BC1u, kSourcilsCourants, kCilsCourants, Allure::Asiatique},
    {{0x227778C3u, 0x10C5555Fu}, 0x38375B81u, kSourcilsCourants, kCilsCourants, Allure::Asiatique},
    {{0x49E8E6BEu, 0x1C538B8Cu}, 0x835AE45Bu, kSourcilsCourants, kCilsCourants, Allure::Asiatique},
    {{0x7C22513Bu, 0xD1E7FCC5u}, 0x0ED55A5Cu, kSourcilsCourants, kCilsCourants, Allure::Asiatique},
    {{0xEC2CE913u, 0xD2E3B681u}, 0xAD93AC30u, kSourcilsCourants, kCilsCourants, Allure::Asiatique},
    {{0xED00504Bu, 0}, 0x0754B189u, kSourcilsCourants, kCilsCourants, Allure::Asiatique},
    {{0x4724DAB7u, 0}, 0x5371329Cu, kSourcilsCourants, kCilsCourants, Allure::Asiatique},
    {{0xE36EEDD2u, 0xD12D494Fu}, 0x8C053CDCu, kSourcilsCourants, kCilsCourants, Allure::Asiatique},
    {{0xFF55261Eu, 0xEE1783A3u}, 0xD096F378u, kSourcilsCourants, kCilsCourants, Allure::Asiatique},
    {{0x9C1660EBu, 0x91CC4C57u}, 0x0637DC4Eu, kSourcilsCourants, kCilsCourants, Allure::Jeune},  // connu dans les six releves, toujours sans barbe
    {{0x3509C862u, 0xB7514CEBu}, 0xF1A92DF9u, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0xCCB09DD4u, 0xF666F140u}, 0x960BF0BCu, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0x65F9D9FAu, 0}, 0x1E9A2071u, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0xE811EDEBu, 0xDA36D235u}, 0x2DA4B9FDu, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0xFAC60816u, 0xE1A9D5E2u}, 0x92FC379Au, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0x3442B38Cu, 0}, 0x8B44C271u, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0x2BA0D962u, 0x640DCA5Bu}, 0x9165A66Du, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0x53557AC9u, 0x41C357A5u}, 0xBAABE66Fu, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0xE61C5C51u, 0}, 0xFD1245DDu, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0x943D4BE5u, 0}, 0x7799E4A7u, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0xE47C1549u, 0xF2B9B1C4u}, 0xCC5F8521u, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0x53A47065u, 0x314D2BB7u}, 0x35848770u, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0xB26C5AF4u, 0}, 0xCA3E5822u, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0x6B73E0C1u, 0}, 0xA22D4F3Au, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0x0FEF9444u, 0}, 0xF1E55709u, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0xCB1D9284u, 0}, 0x50F96598u, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0xAE329D83u, 0}, 0xFD4B4114u, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0xC475D7F1u, 0}, 0x769DF435u, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0xB62FAE31u, 0}, 0x59DFB41Cu, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0x240700EEu, 0}, 0x31A60DBDu, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0x0BF4B2DDu, 0}, 0xDAAAD06Eu, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0x8766E96Eu, 0}, 0x9CBE5415u, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0x6B1FFA92u, 0}, 0x461F607Du, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0xA31AF1D1u, 0}, 0x995D8615u, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0xACE76CBBu, 0}, 0xF0173B01u, kSourcilsCourants, kCilsCourants, Allure::Jeune},
    {{0xFEFA7CE8u, 0}, 0x46F12F24u, kSourcilsCourants, kCilsCourants, Allure::Jeune},
};

class James {
public:
    // Sourcils : leur teinte. Forme : leur dessin, quand le joueur en veut d'autres que ceux du visage. Les quatre premiers sont ceux que la
    // vraie tete demande (DeLaTete).
    enum Groupe { Barbe, Coiffure, Teinte, Sourcils, Haut, Pantalon, Collier, Chaussures, Visage, Forme, kGroupes };
    struct Sorte {
        const char* option;                 // sa ligne dans le menu ; vide : pas de ligne
        const char* fr;                     // comment le dire dans une phrase
        const char* en;
        std::vector<std::uint32_t> parties;   // ce qu'il faut enlever pour le mettre (un sweat remplace une chemise)
        std::vector<std::uint32_t> montrees;  // les parties dont la ligne montre les pieces
        std::vector<std::uint32_t> voulus;    // les candidats du bouton, du meilleur au plus sur
    };
    struct Ligne {
        std::vector<std::string> textes{Look::kPasLu};
        std::vector<std::uint32_t> pieces;  // la premiere : 0, « comme avant »
        int rang = 0;
    };
    static constexpr std::uint32_t kDebut = 15000, kPresse = 350, kRegard = 1000, kTenu = 10000, kAttenteTete = 3000, kGardeTete = 5000, kDoute = 250, kMieux = 700;
    // Le visage : redemande au plus tard toutes les minutes ; un visage qui a tenu une minute tient. Une phrase reste cinq secondes a l'ecran
    // avant celle du visage. kInstalle : une meilleure piece doit etre la depuis ce temps-la avant de prendre la place de l'autre.
    static constexpr std::uint32_t kAttenteMax = 60000, kInstalle = 15000, kTenuTete = 60000, kLire = 5000;
    static constexpr int kEssais = 3, kBascules = 6, kSecours = 10, kInconnu = -1;  // kInconnu : une tete qui n'est pas de la liste, ou rien de garde
    static constexpr std::size_t kMontrees = 160;

    static const std::vector<Sorte>& Sortes() {
        const auto p = [](std::initializer_list<const char*> mots) {
            std::vector<std::uint32_t> l;
            for (const char* m : mots) l.push_back(HashName32(m));
            return l;
        };
        static const std::vector<Sorte> sortes = {
            {"", "barbe", "beard", p({"beard", "mustache", "stubble"}), {}, {}},
            // Le dessin : une frange en desordre qui tombe devant. « curtains » (des meches devant, des deux cotes) est la coupe qui y ressemble
            // le plus. D'abord les deux du coiffeur du jeu, la dans les six releves : les cheveux ne changent pas en route. Puis les memes, mi-
            // longues ou d'un passant, que le jeu n'a pas partout ; puis le carre et les mi-longs du coiffeur.
            {"james.hair", "coiffure", "haircut", p({"hair"}), p({"hair"}),
             {0xE77F53FCu, 0x684BD597u, 0xAC8F1995u, 0x9109CE55u, 0x80F330CEu, 0xEB555AB0u, 0x3AA29363u, 0xA21A9B35u, 0x4C4ECAE2u, 0x04CD5553u}},
            // rouge fonce, rouge fonce, bordeaux (red_dark_000, red_dark_001, red_burgundy_000) : du coiffeur, dans les six releves
            {"james.tint", "teinte des cheveux", "hair tint", p({"haircolor"}), p({"haircolor"}), {0x504B5756u, 0x2A730BA6u, 0xE1320B35u}},
            // noir de jais, noir naturel, brun fonce : sombres comme sur le dessin, dans les six releves, et portees par 75, 36 et 220 passants
            {"james.browtint", "teinte des sourcils", "eyebrow tint", {kTeinteSourcils}, {kTeinteSourcils}, {0x103632D5u, 0x534012C7u, 0x776B20B8u}},
            {"james.top", "haut", "top", p({"sweatshirts", "hoodies", "shirts", "tshirts", "tanktops", "jackets", "vests", "gilets"}), p({"sweatshirts", "hoodies"}),
             {0xB370D402u, 0x2D0E238Au, 0xE9FBD290u, 0x488790C6u, 0xFD0FA52Eu}},
            {"james.pants", "pantalon", "trousers", p({"pants", "shorts", "skirts"}), p({"pants"}), {0xEF1F4807u, 0x133CED79u, 0x5AEC6E25u, 0x5BFCCE81u}},
            {"james.necklace", "collier", "necklace", p({"necklaces"}), p({"necklaces"}), {0xF7E94BA6u, 0x5A5DABECu, 0x3D959FB4u, 0x6E7629C5u, 0x63BDDA43u}},
            {"james.shoes", "chaussures", "shoes", p({"shoes", "boots"}), p({"shoes"}), {0x0A233319u}},
            {"james.face", "visage", "face", p({"heads", "eyes", "brows", "lashes"}), {}, {}},
            {"james.brows", "sourcils", "eyebrows", p({"brows"}), p({"brows"}), {0x6894377Cu, 0x794DBB4Eu, 0x82FB85BAu, 0xED8C4ADCu, 0x4C6328D1u, kSourcilsCourants}},
        };
        return sortes;
    }

    std::function<void(const std::string&)> dire, noter;
    std::function<std::uint32_t()> quiJoue;  // l'empreinte du personnage joue ; 0 : on ne sait pas
    std::function<bool()> occupe;            // une cinematique ou un chargement : on ne change rien pendant ce temps
    std::function<bool()> sure;              // cette reponse se croit-elle deja ? Sinon, la demander a chaque image, pour apprendre au plus vite

    // Les lignes ont change, ou il faut les cacher : le menu est a refaire.
    bool TakeDirty() { const bool d = change_; change_ = false; return d; }
    // On joue quelqu'un d'autre que Jason : la page ne montre pas ces lignes.
    bool Cachee() const { return qui_ != 0 && qui_ != kJason; }
    const Ligne& LaLigne(int g) const { return lignes_[static_cast<std::size_t>(g)]; }
    int RangMontre(int g) const {  // le dernier clic, tant qu'il n'est pas applique
        const int p = presse_[static_cast<std::size_t>(g)];
        return p >= 0 ? p : LaLigne(g).rang;
    }
    bool Tenue() const { return tenir_; }
    // Essai ponctuel du vestiaire, sans activer la case persistante ni remplacer le protagoniste.
    // Le profil enregistré est relu une seule fois à l'arrivée. Attendre la fin
    // de toutes les lignes de choix avant de le considérer comme applicable.
    bool EssaiPossible() const { return qui_==kJason && !vraie_ && !tenir_ && !enAttente_ && !laCase_ && !aRefaire_; }
    bool CorpsDeSession(std::uint32_t qui) const {
        return qui==qui_ && (EssaiPossible() ||
            (qui==kLucia && !vraie_ && !tenir_ && !enAttente_ && !laCase_));
    }
    void AnnulerChoixDeSession() { presse_.fill(-1); enAttente_=false; teteDeSession_=false; }
    void FinDeSession() {
        AnnulerChoixDeSession();
        encore_=attendu_=voulu_=0;
        tient_=false;
    }
    // Une variante de tête n'est proposée qu'avec le visage entier. La ligne des
    // visages de l'atelier ordinaire offre aussi ceux que la zone n'a pas chargés.
    bool Essayable(const Look& l, int g, std::uint32_t item) const {
        if (!item || Refusee(item)) return false;
        if (g != Visage) return l.Trouver(item) != nullptr;
        const int indice = IndiceDe(item);
        return indice > 0 && Disponible(indice);
    }


    // Le launcher a-t-il ecrit que la vraie tete est la ? « 1 », avec ou sans fin de ligne ; autre chose, ou pas de fichier : non.
    static bool Annoncee(const std::string& chemin) {
        std::FILE* f = std::fopen(chemin.c_str(), "rb");
        if (!f) return false;
        char b[16] = {};
        std::string s(b, std::fread(b, 1, sizeof(b), f));
        std::fclose(f);
        if (s.rfind("\xEF\xBB\xBF", 0) == 0) s.erase(0, 3);
        while (!s.empty() && (s.back() == '\n' || s.back() == '\r' || s.back() == ' ')) s.pop_back();
        return s == "1";
    }
    // La vraie tete de James Lee : le moteur la donne au lancement a celle de Jason. Elle n'a pas de barbe : celle de Jason, en relief, s'en
    // va, les cheveux viennent, et ce menu ne met aucune autre tete, sauf un clic dans la ligne. A appeler apres Ouvrir : les cheveux et les
    // teintes du look garde comptent, un visage de passant garde attendra le jour ou elle ne sera plus la.
    void LaVraieTete(bool la) {
        vraie_ = tient_ = la;
        if (la) attendu_ = voulu_ = 0;
        for (int g = Barbe; la && DeLaTete(g); ++g) Souhaite(g, g == Barbe ? std::vector<Look::Piece>{} : gardes_[static_cast<std::size_t>(g)].pieces);
    }

    // Le bouton : les habits, les cheveux, les teintes, sans barbe. La tete ne change pas ; seul un visage que le joueur a garde lui-meme
    // part avec, apres le reste : s'il n'est pas charge ici, l'allure est deja mise.
    void Mettre(Look& l, const Ref& ped, std::uint32_t now) {
        if (!Pret(l, ped)) return;
        std::vector<int> tous;
        for (int g = Barbe; g <= Chaussures; ++g) {
            Souhaite(g, {});
            tous.push_back(g);
        }
        rappel_ = true;
        barbeOtee_ = false;  // c'est ce look qui la retire, plus le visage
        tient_ = vraie_;
        refusees_.clear();   // un nouveau clic : tout est essaye de nouveau
        if (choix_ > 0 && !vraie_) {
            LireIci();
            Vouloir(choix_);
        }
        Appliquer(l, ped, now, tous, false);
    }
    // Une ligne : la piece choisie, un instant apres le dernier clic (on peut donc avancer vite).
    void Choisir(Look& l, const Ref& ped, int g, int rang, std::uint32_t now, bool session = false) {
        if (!Pret(l, ped, true)) { change_ = true; return; }
        const Ligne& x = lignes_[static_cast<std::size_t>(g)];
        if (rang < 0 || rang >= static_cast<int>(x.pieces.size())) return;
        presse_[static_cast<std::size_t>(g)] = rang;
        if (g == Visage) teteDeSession_ = session;
        if (g == Visage) tetePressee_ = x.pieces[static_cast<std::size_t>(rang)];  // la ligne peut etre refaite avant qu'il soit mis
        presseDepuis_ = now;
        enAttente_ = true;
    }
    // La case : remettre ce look au debut de la partie, et quand le jeu rhabille Jason. La decocher rend tout comme avant.
    // `launcher` : elle vient de lui, et il la redonne a chaque partie. Cochee par le joueur, elle s'ecrit sur le disque avec ce qu'il a
    // choisi, pour revenir a la partie suivante, visage compris.
    void Tenir(const Look& l, const Ref&, bool on, bool launcher = false) {
        if (on == tenir_) return;
        tenir_ = on;
        essais_.fill(0);
        abandon_.fill(false);
        if (on) {
            rendre_ = false;
            premier_ = true;
            duLauncher_ = launcher;
            const bool frais = gardeFaits_ && gardeFaits_ == l.Faits() + 1;  // « Garder ce look » a ete dit, et rien n'a change depuis
            bool choisi = false;
            for (int g = 0; g < kGroupes; ++g)  // la vraie tete tient deja les siens ; une barbe partie avec un visage n'est pas un choix du joueur
                choisi = choisi || (!frais && LeVoeu(g).actif && !Tenu(g) && !(g == Barbe && barbeOtee_));
            if (!choisi) LookGarde();
            if (launcher || laCase_) return;
            for (int g = 0; g < kGroupes; ++g)
                if (g != Visage) gardes_[static_cast<std::size_t>(g)] = LeVoeu(g);
            if (choisi) gardeVisage_ = voulu_ ? voulu_ : teteMise_;
            Ecrire(true);
            dire(Dit("Toujours cette allure : activé. Pour revenir à tes habits, décoche avant de quitter le jeu.",
                     "Always this look: on. To get your own clothes back, untick before you quit the game."));
            return;
        }
        for (int g = 0; g < kGroupes; ++g)
            if (g != Visage && !Tenu(g)) LeVoeu(g) = Voeu{};  // le visage garde sa garde jusqu'a ce que tout soit revenu
        attendu_ = voulu_ = 0;
        encore_ = 0;
        rendre_ = true;  // des qu'on joue Jason : la case peut se decocher pendant qu'on joue Lucia (« Tout eteindre »)
        if (laCase_) Ecrire(false);  // sinon elle se recocherait au prochain chargement
    }
    // Le changement qui part ne touche que le corps (hnh_corps.hpp) : ce n'est pas une nouvelle tenue a garder.
    void Ignorer() { notre_ = true; }
    // La case s'est decochee toute seule (« Tout comme avant ») : une seule fois.
    bool TakeRelachee() { const bool r = relachee_; relachee_ = false; return r; }

    // Le fichier du look garde : « case 0 ou 1 », « choix N TETE » (le visage garde pour le bouton), « clic 1 » (le visage de passant qu'il
    // porte, il l'a choisi lui-meme), « visage N TETE » (celui du look garde), puis « PARTIE PIECE ETAT », et « rendre PARTIE PIECE ETAT MISE »
    // (ce qu'il avait avant la vraie tete, et ce que ce menu a mis a la place). N = 0 : celui de Jason. Rend vrai si la case etait cochee. Un
    // ancien fichier, sans « choix », donne Jason : son visage etait celui que le bouton mettait tout seul.
    bool Ouvrir(std::string chemin) {
        chemin_ = std::move(chemin);
        gardes_ = {};
        aRendre_.clear();
        gardeVisage_ = kInconnu;
        choix_ = 0;
        laCase_ = choisi_ = false;
        std::FILE* f = std::fopen(chemin_.c_str(), "rb");
        if (!f) f = std::fopen((chemin_ + ".neuf").c_str(), "rb");  // coupe entre les deux gestes de l'ecriture
        if (!f) return false;
        char b[128];
        while (std::fgets(b, sizeof(b), f)) {
            int n = 0;
            unsigned part = 0, item = 0, etat = 0, mise = 0;
            if (std::sscanf(b, "case %d", &n) == 1) laCase_ = n != 0;
            else if (std::sscanf(b, "choix %d %8x", &n, &item) == 2) choix_ = std::max(IndiceDe(item), 0);
            else if (std::sscanf(b, "clic %d", &n) == 1) choisi_ = n != 0;
            else if (std::sscanf(b, "visage %d %8x", &n, &item) == 2) gardeVisage_ = IndiceDe(item);
            else if (std::sscanf(b, "rendre %8x %8x %8x %8x", &part, &item, &etat, &mise) == 4) { if (aRendre_.size() < 16) aRendre_.push_back({item, etat, part, mise}); }
            else if (std::sscanf(b, "%8x %8x %8x", &part, &item, &etat) == 3) Retenir(part, item, etat);
        }
        std::fclose(f);
        choisi_ = choisi_ || choix_ > 0;
        if (!choisi_) gardeVisage_ = kInconnu;
        return laCase_;
    }
    void GarderCeLook(Look& l, const Ref& ped) {
        if (!Pret(l, ped)) return;
        if (!l.Relever(ped)) { dire(Dit("James Lee : pas encore prêt, réessaie dans un instant.", "James Lee: not ready yet, try again in a moment.")); return; }
        gardes_ = {};
        gardeFaits_ = l.Faits() + 1;
        gardeVisage_ = voulu_ ? voulu_ : teteMise_;
        for (int g = 0; g < kGroupes; ++g) {
            if (g == Visage || (g == Forme && !LeVoeu(Forme).actif)) continue;  // les sourcils du visage viennent avec lui
            Voeu& v = gardes_[static_cast<std::size_t>(g)];
            for (const Look::Piece& p : l.LesPieces())
                if (Dans(Sortes()[static_cast<std::size_t>(g)].parties, p.part)) v.pieces.push_back(p);
            v.actif = !v.pieces.empty() || g == Barbe;
        }
        // cochee par le launcher, c'est lui qui la redonne : la decocher la-bas doit suffire
        if (!Ecrire(tenir_ && (laCase_ || !duLauncher_))) { dire(Dit("James Lee : le look n'a pas pu être écrit sur le disque.", "James Lee: the look was not written to disk.")); return; }
        dire(tenir_ ? Dit("James Lee : look gardé, il reviendra tout seul.", "James Lee: look saved, it will come back by itself.")
                    : Dit("James Lee : look gardé. Coche « Toujours cette allure » pour qu'il revienne tout seul.", "James Lee: look saved. Tick \"Always this look\" to bring it back by itself."));
    }

    // « Garder ce visage » : celui qu'il porte (ou qu'il attend) devient celui du bouton et de la case ; celui de Jason aussi peut se garder.
    void GarderCeVisage(const Look& l, const Ref& ped) {
        if (!Pret(l, ped, true)) return;
        const int clic = presse_[Visage];  // un clic pas encore applique compte deja
        choix_ = std::max(clic > 0 ? IndiceDe(tetePressee_) : clic == 0 ? 0 : attendu_ > 0 ? attendu_ : teteMise_, 0);
        if (gardeVisage_ != kInconnu) gardeVisage_ = choix_;  // un look garde le suit
        if (voulu_) voulu_ = choix_;
        if (!Ecrire(laCase_)) { dire(Dit("James Lee : le visage n'a pas pu être écrit sur le disque.", "James Lee: the face was not written to disk.")); return; }
        dire(choix_ ? Dit("James Lee : visage gardé : ", "James Lee: face saved: ") + NomDuVisage(choix_) +
                          (vraie_ ? Dit(". Il servira quand la vraie tête de James Lee ne sera plus là.", ". It will be used once James Lee's real head is off.")
                                  : Dit(". Le bouton et la case le mettront.", ". The button and the box will use it."))
                    : std::string(Dit("James Lee : le bouton laissera la tête comme elle est.", "James Lee: the button will leave the head as it is.")));
    }

    // « Tout comme avant », de cette page ou de l'autre : un visage encore attendu n'arrivera pas apres coup, et sa barbe reste jusqu'au
    // prochain lancement, meme avec la vraie tete.
    void ToutRendre(Look& l, const Ref& ped, std::uint32_t now) {
        attendu_ = voulu_ = 0;
        tient_ = false;
        RangDuVisage();
        change_ = true;
        l.Remettre(ped, now, 0);
    }

    // A chaque image, apres Look::Suite.
    void Suite(Look& l, const Ref& ped, std::uint32_t now) {
        now_ = now;
        if (!Same(ped, ped_)) {  // un autre personnage, ou le meme que le jeu a refait
            ped_ = ped;
            depuis_ = quiVu_ = 0;
            enAttente_ = false;
            presse_.fill(-1);
            essais_.fill(0);
            abandon_.fill(false);
            bascules_.fill(0);
            autre_.fill(0);
            refusees_.clear();
            encore_ = 0;
            rendus_ = 0;
            repris_ = false;
            notre_ = false;
            faits_ = l.Faits();
            if (!tenir_) attendu_ = voulu_ = 0;
            else if (voulu_ > 0) AttendreTete(voulu_);  // le jeu a refait Jason : son visage est a redemander
            teteMise_ = secours_ = 0;
            laisser_ = tenir_;  // il porte peut-etre deja une tete imposee par une mission
            oubliee_ = promis_ = false;
            LeVoeu(Visage) = Voeu{};
            if (barbeOtee_) LeVoeu(Barbe) = Voeu{};
            barbeOtee_ = false;
        }
        if (!l.Lu(ped)) return;
        if (!depuis_) depuis_ = now ? now : 1;
        if (!quiVu_ || now - quiVu_ >= 500) {
            quiVu_ = now ? now : 1;
            const std::uint32_t q = Personnage(l, ped);
            if (q != qui_) {
                qui_ = q;
                change_ = true;
                if (q == kJason) aRefaire_ = kToutes;
            }
        }
        if (qui_ != kJason) return;
        if (!repris_) {  // la premiere fois qu'on voit ce Jason-la
            repris_ = true;
            l.Heriter(jason_, ped, portait_);
            jason_ = ped;
            portait_ = l.LesPieces();
            Rappeler(l, ped);
            Reprendre(l, ped, now);
        }
        if (faits_ != l.Faits()) {  // un changement vient de finir, le notre ou celui d'une autre ligne du menu
            faits_ = l.Faits();
            portait_ = l.LesPieces();
            if (teteMise_) teteDepuis_ = teteVue_ = now;  // la demande l'a repose avec le reste : de nouveau chaque seconde
            if (l.ToutRemis()) {
                rendu_ = rendu_ || !aRendre_.empty();
                Relacher(l, now);
            } else if (!notre_) Adopter(l);
            notre_ = false;
            Rangs(l);
            if (vraie_ || !aRendre_.empty()) NoterAvant(l, ped);
        }
        if (l.EnCours()) return;
        if (!Du(l, now)) return;
        // sans rien a faire, on ne demande meme pas au jeu s'il est occupe
        const bool barbe = !vraie_ && !aRendre_.empty() && rendus_ < kEssais;  // la vraie tete n'est plus la : ce qu'il avait avant est a rendre
        const bool affaire = tenir_ || rendre_ || enAttente_ || attendu_ || teteMise_ || secours_ || barbe || std::any_of(voeux_.begin(), voeux_.end(), [](const Voeu& v) { return v.actif; });
        if (affaire && ((occupe && occupe()) || Mort(ped))) return;
        if (GarderLaTete(l, ped, now)) return;
        if (rendre_) {
            rendre_ = false;
            const std::vector<std::uint32_t> sauf = tient_ ? PartiesDeLaTete() : std::vector<std::uint32_t>{};
            if (l.Touche(ped, sauf)) {
                l.Remettre(ped, now, 0, true, sauf);  // « Tout eteindre », ou la case, vient de repondre
                return;
            }
        }
        if (barbe && now - depuis_ >= kDebut * static_cast<std::uint32_t>(rendus_ + 1) && RendreLesSiens(l, ped, now)) return;
        if (enAttente_ && now - presseDepuis_ >= kPresse) { Presse(l, ped, now); return; }
        if (encore_) {  // le jeu a refuse une piece de la liste : la suivante
            std::vector<int> groupes;
            for (int g = 0; g < Visage; ++g)
                if ((encore_ >> g) & 1u) groupes.push_back(g);
            encore_ = 0;
            if (Appliquer(l, ped, now, groupes, encoreMuet_)) return;
        }
        if (en_ != anglais || taille_ != l.Tout().size()) {
            en_ = anglais;
            taille_ = l.Tout().size();
            aRefaire_ = kToutes;
        }
        if (aRefaire_) {  // une ligne par image : chacune lit les etiquettes d'une partie
            int g = 0;
            while (!((aRefaire_ >> g) & 1u)) ++g;
            aRefaire_ &= ~(1u << g);
            Lister(l, ped, g);
            change_ = change_ || !aRefaire_;  // le menu se refait une fois, a la derniere
            return;
        }
        if ((tenir_ || tient_) && now - depuis_ >= kDebut && now - regarde_ >= kRegard) {
            regarde_ = now;
            Regarder(l, ped, now);
            if (l.EnCours()) return;
        }
        // le visage apres le reste : s'il ne veut pas, l'allure est deja mise
        if (attendu_ && (!tenir_ || now - depuis_ >= kDebut) && (!demandee_ || now - demandee_ >= delai_)) {
            demandee_ = now ? now : 1;
            if (MettreLaTete(l, ped, now)) return;
        }
        if (now - mieux_ >= kMieux) {
            mieux_ = now;
            if (attendu_ || teteMise_) Presence();  // sinon la ligne se relit avec la base du jeu
            Mieux(l, ped, now);
        }
    }

private:
    struct Voeu {
        bool actif = false;    // ce look s'en occupe
        bool origine = false;  // ce qu'il portait avant qu'on y touche
        std::vector<Look::Piece> pieces;  // vide : le premier candidat que le jeu connait (la barbe : aucune)
    };
    struct ARendre {  // ce qu'il portait a cet endroit avant la vraie tete (0 : rien), et ce que ce menu y a mis
        std::uint32_t item = 0, state = 0, part = 0, mise = 0;
        bool operator==(const ARendre&) const = default;
    };
    static constexpr std::uint32_t kToutes = (1u << kGroupes) - 1u;
    static constexpr bool DeLaTete(int g) { return g <= Sourcils; }
    bool Tenu(int g) const { return tient_ && DeLaTete(g); }  // la vraie tete s'en occupe, avec ou sans la case

    // Qui joue-t-on ? Ce que dit le jeu ; et s'il dit autre chose que ces deux noms (sa reponse n'a jamais ete relue en partie), le
    // corps porte, celui d'avant si le joueur en a change. 1 : quelqu'un d'autre ; 0 : on ne sait pas.
    std::uint32_t Personnage(const Look& l, const Ref& ped) const {
        const std::uint32_t q = quiJoue ? quiJoue() : 0;
        if (q == kJason || q == kLucia) return q;
        Look::Piece avant;
        const Look::Piece* c = l.Porte(kCorps);
        const std::uint32_t corps = l.Dorigine(ped, kCorps, avant) ? avant.item : c ? c->item : 0;
        return corps == kCorpsDeJason ? kJason : corps ? 1u : 0u;
    }

    // Une etape de `Suite` a-t-elle quelque chose a faire maintenant ? Entre deux, inutile de demander au jeu, a chaque image, s'il est occupe et
    // si le personnage est mort : six fonctions du jeu. Une etape oubliee ici attendrait kMieux au plus.
    bool Du(const Look& l, std::uint32_t now) const {
        return rendre_ || encore_ || aRefaire_ || en_ != anglais || taille_ != l.Tout().size() || now - mieux_ >= kMieux || !vivant_ || !sure || !sure() ||
               (enAttente_ && now - presseDepuis_ >= kPresse) || (secours_ && now - teteVue_ >= (secours_ > 1 ? kRegard : kGardeTete)) ||
               (teteMise_ && now - teteVue_ >= (doute_ ? kDoute : now - teteDepuis_ <= kTenu ? kRegard : kGardeTete)) ||
               ((tenir_ || tient_) && now - depuis_ >= kDebut && now - regarde_ >= kRegard) ||
               (attendu_ && (!tenir_ || now - depuis_ >= kDebut) && (!demandee_ || now - demandee_ >= delai_));
    }

    // Mort, le jeu va le refaire : on n'y touche pas. Sa reponse, jamais relue en partie, ne compte que s'il a deja dit « vivant ».
    bool Mort(const Ref& ped) {
        const bool m = shvi::native_exists("IS_ENTITY_DEAD") && shvi::nativedb::all::IS_ENTITY_DEAD(ped);
        vivant_ = vivant_ || !m;
        return m && vivant_;
    }

    static bool Dans(const std::vector<std::uint32_t>& l, std::uint32_t h) { return std::find(l.begin(), l.end(), h) != l.end(); }
    static bool Dedans(const std::vector<Look::Piece>& l, std::uint32_t item) {
        return std::any_of(l.begin(), l.end(), [&](const Look::Piece& p) { return p.item == item; });
    }
    static const Sorte& LaSorte(int g) { return Sortes()[static_cast<std::size_t>(g)]; }
    Voeu& LeVoeu(int g) { return voeux_[static_cast<std::size_t>(g)]; }

    bool Pret(const Look& l, const Ref& ped, bool attendre = false) const {
        if (!l.Lu(ped)) dire(Dit("James Lee : pas encore prêt, attends d'être dans la partie.", "James Lee: not ready yet, wait until you are in the game."));
        else if (qui_ != kJason) dire(Dit("James Lee : joue d'abord Jason.", "James Lee: play as Jason first."));
        else if (occupe && occupe()) dire(Dit("James Lee : attends d'abord la fin de la cinématique ou du chargement.", "James Lee: wait for the cutscene or the loading to finish first."));
        else if (l.EnCours() && !attendre) dire(Dit("James Lee : attends d'abord la fin du changement en cours.", "James Lee: wait for the current change to finish first."));
        else return true;
        return false;
    }
    void Souhaite(int g, std::vector<Look::Piece> pieces, bool origine = false) {
        Voeu& v = LeVoeu(g);
        v.actif = !origine;
        v.origine = origine;
        v.pieces = std::move(pieces);
        essais_[static_cast<std::size_t>(g)] = 0;
        abandon_[static_cast<std::size_t>(g)] = false;
    }
    void LookGarde() {  // le look garde sur le disque, sinon celui du bouton
        const bool garde = std::any_of(gardes_.begin(), gardes_.end(), [](const Voeu& v) { return v.actif; });
        for (int g = 0; g < kGroupes; ++g) {
            if (g == Visage || Tenu(g)) continue;
            if (garde) LeVoeu(g) = gardes_[static_cast<std::size_t>(g)];
            else if (g == Forme) LeVoeu(g) = Voeu{};
            else Souhaite(g, {});
        }
        if (LeVoeu(Barbe).actif) barbeOtee_ = false;
        const int k = gardeVisage_ != kInconnu ? gardeVisage_ : choix_;
        if (k > 0 && !vraie_ && !teteMise_) Vouloir(k);
    }
    void Retenir(std::uint32_t part, std::uint32_t item, std::uint32_t etat) {
        for (int g = 0; g < kGroupes; ++g) {
            if (g == Visage || !Dans(LaSorte(g).parties, part)) continue;
            Voeu& v = gardes_[static_cast<std::size_t>(g)];
            v.actif = true;  // sans piece : la meilleure que le jeu connait (la barbe : aucune)
            if (!item || v.pieces.size() >= 8) return;
            Look::Piece p;
            p.item = item;
            p.state = etat;
            p.part = part;
            v.pieces.push_back(p);
            return;
        }
    }
    bool Ecrire(bool laCase) {  // le neuf d'abord, puis il prend la place de l'ancien
        if (chemin_.empty()) return false;
        const std::string neuf = chemin_ + ".neuf";
        std::FILE* f = std::fopen(neuf.c_str(), "wb");
        if (!f) return false;
        laCase_ = laCase;
        std::fprintf(f, "case %d\n", laCase ? 1 : 0);
        std::fprintf(f, "choix %d %08X\n", choix_, LaTete(choix_));
        if (choisi_) std::fprintf(f, "clic 1\n");
        if (gardeVisage_ != kInconnu) std::fprintf(f, "visage %d %08X\n", gardeVisage_, LaTete(gardeVisage_));
        for (int g = 0; g < kGroupes; ++g) {
            if (g == Visage) continue;
            const Voeu& v = gardes_[static_cast<std::size_t>(g)];
            if (v.actif && v.pieces.empty()) std::fprintf(f, "%08X 0 0\n", LaSorte(g).parties.front());
            for (const Look::Piece& p : v.pieces) std::fprintf(f, "%08X %08X %08X\n", p.part, p.item, p.state);
        }
        for (const ARendre& x : aRendre_) std::fprintf(f, "rendre %08X %08X %08X %08X\n", x.part, x.item, x.state, x.mise);
        const bool bon = !std::ferror(f);
        if (std::fclose(f) != 0 || !bon) return false;  // disque plein : l'ancien reste
        std::remove(chemin_.c_str());
        return std::rename(neuf.c_str(), chemin_.c_str()) == 0;
    }

    // ------------------------------------------------------------- la vraie tete : ce qu'il avait avant elle
    static std::vector<std::uint32_t> PartiesDeLaTete() {
        std::vector<std::uint32_t> l;
        for (int g = Barbe; DeLaTete(g); ++g) l.insert(l.end(), LaSorte(g).parties.begin(), LaSorte(g).parties.end());
        return l;
    }
    // Une autre partie l'a laisse avec ce que ce menu avait mis : « avant » reste ce qu'il avait avant la vraie tete. S'il porte autre chose
    // que ce qu'on lui avait mis, c'est le jeu ou le joueur qui l'a change : ce souvenir-la ne sert plus.
    void Rappeler(Look& l, const Ref& ped) const {
        for (const ARendre& x : aRendre_)
            if (CeQuIlPorte(l, x.part) == x.mise) l.Supposer(ped, {x.item, x.state, x.part});
    }
    static std::uint32_t CeQuIlPorte(const Look& l, std::uint32_t partie) {  // 0 : rien
        const Look::Piece* w = l.Porte(partie);
        return w ? w->item : 0;
    }
    // Avec elle, la note suit ce que ce menu met. Une fois tout rendu, elle reste : le joueur peut quitter sans sauvegarder, et le jeu le
    // rechargerait sans sa barbe. Sans la vraie tete ni la case, une ligne ou un bouton qu'il vient de toucher est son choix a lui : rien ne le
    // defera au prochain lancement.
    void NoterAvant(const Look& l, const Ref& ped) {
        std::vector<ARendre> r;
        for (int g = Barbe; DeLaTete(g); ++g) {
            if (!vraie_ && !tenir_ && LeVoeu(g).actif) continue;
            for (std::uint32_t h : LaSorte(g).parties) {
                Look::Piece p;
                const std::uint32_t mise = CeQuIlPorte(l, h);
                const auto deja = std::find_if(aRendre_.begin(), aRendre_.end(), [h](const ARendre& x) { return x.part == h; });
                if (vraie_ && l.Dorigine(ped, h, p) && p.item != mise) r.push_back({p.item, p.state, h, mise});
                else if (deja != aRendre_.end()) r.push_back(*deja);
            }
        }
        if (r == aRendre_) return;
        aRendre_ = std::move(r);
        Ecrire(laCase_);
    }
    // Lance sans la vraie tete : sa barbe, ses cheveux et ses teintes reviennent, sauf ce que la case ou une ligne tient. Trois essais ; et si, au
    // troisieme, il n'y a rien eu a rendre depuis le lancement, le jeu l'a bien garde avec les siens : la note ne sert plus.
    bool RendreLesSiens(Look& l, const Ref& ped, std::uint32_t now) {
        ++rendus_;
        if (!l.Relever(ped)) return false;
        Rappeler(l, ped);
        NoterAvant(l, ped);
        std::vector<int> groupes;
        bool encore = false;  // il porte toujours quelque chose que ce menu avait mis avec la vraie tete
        for (int g = Barbe; DeLaTete(g); ++g) {
            const std::vector<std::uint32_t>& parties = LaSorte(g).parties;
            if (std::none_of(aRendre_.begin(), aRendre_.end(), [&](const ARendre& x) { return Dans(parties, x.part) && CeQuIlPorte(l, x.part) == x.mise; })) continue;
            encore = true;
            if (LeVoeu(g).actif) continue;
            Souhaite(g, {}, true);
            groupes.push_back(g);
        }
        if (!encore && rendus_ >= kEssais && !rendu_ && !aRendre_.empty()) {
            aRendre_.clear();
            Ecrire(laCase_);
        }
        if (groupes.empty() || !Appliquer(l, ped, now, groupes, true)) return false;
        rendu_ = true;
        noter("trainer: james : la vraie tete n'est plus la : sa barbe et ses cheveux d'avant reviennent");
        return true;
    }

    bool Refusee(std::uint32_t h) const { return Dans(refusees_, h); }
    // Le premier candidat que le jeu connait en ce moment, et qu'il n'a pas refuse ; s'il les a tous refuses, le premier qu'il connait.
    std::vector<Look::Piece> Candidat(const Look& l, int g) const {
        for (const bool memeRefusee : {false, true})
            for (std::uint32_t h : LaSorte(g).voulus)
                if (const Look::Item* i = l.Trouver(h); i && (memeRefusee || !Refusee(h))) return {Piece(l, *i, g)};
        return {};
    }
    // Les cheveux gardent l'etat d'avant quand ils peuvent (sous un chapeau) ; un collier se met par-dessus le tissu.
    static Look::Piece Piece(const Look& l, const Look::Item& i, int g) {
        Look::Piece p;
        p.item = i.item;
        p.part = i.part;
        p.state = g == Coiffure ? l.EtatSemblable(i) : g == Collier && l.Accepte(i, kCollierDessus) ? kCollierDessus : l.EtatDe(i.item);
        return p;
    }
    // Les quatre pieces d'un visage, ou rien tant que le jeu ne les a pas toutes. Une tete refusee laisse la place a l'autre version.
    std::vector<Look::Piece> UneTete(const Look& l, const UnVisage& u) const {
        for (std::uint32_t tete : u.tetes) {
            if (!tete || Refusee(tete)) continue;
            std::vector<Look::Piece> r;
            for (std::uint32_t h : {tete, u.yeux, LesSourcils(u), u.cils})
                if (const Look::Item* i = l.Trouver(h)) r.push_back(Piece(l, *i, Visage));
            if (r.size() == 4) return r;
        }
        return {};
    }

    // ------------------------------------------------------------- le visage
    static std::uint32_t LaTete(int k) { return k > 0 ? kVisages[static_cast<std::size_t>(k - 1)].tetes[0] : kVisageDeJason[0].item; }
    // Le visage de cette tete : 1, 2... ; 0 : celui de Jason ; -1 : inconnu de cette liste.
    static int IndiceDe(std::uint32_t tete) {
        for (std::size_t k = 0; k < kVisages.size(); ++k)
            if (tete && (kVisages[k].tetes[0] == tete || kVisages[k].tetes[1] == tete)) return static_cast<int>(k) + 1;
        return tete == kVisageDeJason[0].item ? 0 : kInconnu;
    }
    // « Passant 1 (jeune, asiatique) », « Passant 3 (asiatique) », « Passant 13 (jeune) » : le numero ne depend pas de ce que le jeu a charge.
    static std::string NomDuVisage(int k) {
        const Allure a = kVisages[static_cast<std::size_t>(k - 1)].allure;
        return Dit("Passant ", "Passer-by ") + std::to_string(k) +
               (a == Allure::JeuneAsiatique ? Dit(" (jeune, asiatique)", " (young, Asian)") : a == Allure::Asiatique ? Dit(" (asiatique)", " (Asian)") : Dit(" (jeune)", " (young)"));
    }
    // Les sourcils a mettre avec ce visage : les siens, ou ceux que le joueur a choisis.
    std::uint32_t LesSourcils(const UnVisage& u) const {
        const Voeu& f = voeux_[Forme];
        if (!f.actif || f.pieces.empty()) return u.sourcils;
        const std::uint32_t h = f.pieces.front().item;
        return Look::Connu(h) && !Refusee(h) ? h : u.sourcils;
    }
    // Les tetes, les yeux, les sourcils ou les cils que le jeu a ici. Chaque question au jeu parcourt toute sa base (28 000 pieces) : une
    // par partie, au lieu d'une par piece de la liste.
    void LireIci(std::size_t partie) {
        lus_.resize(4096);
        const int n = shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_LOOK_ITEMS"), LaSorte(Visage).parties[partie], 0u, std::uint32_t{Look::kBase},
                                                 reinterpret_cast<std::uintptr_t>(lus_.data()), static_cast<std::int32_t>(lus_.size()));
        std::vector<std::uint32_t>& ici = ici_[partie];
        ici.clear();
        for (int i = 0; i < std::min(n, static_cast<int>(lus_.size())); ++i) ici.push_back(lus_[static_cast<std::size_t>(i)].item);
        std::sort(ici.begin(), ici.end());
    }
    void LireIci() { for (std::size_t p = 0; p < ici_.size(); ++p) LireIci(p); }
    // Le jeu avait-il ici tout ce visage, a la derniere lecture ?
    bool Disponible(int k) const {
        const UnVisage& u = kVisages[static_cast<std::size_t>(k - 1)];
        const auto la = [&](std::size_t partie, std::uint32_t h) { return h && std::binary_search(ici_[partie].begin(), ici_[partie].end(), h); };
        const auto tete = [&](std::uint32_t h) { return la(0, h) && !Refusee(h); };
        return (tete(u.tetes[0]) || tete(u.tetes[1])) && la(1, u.yeux) && la(2, u.sourcils) && la(3, u.cils);
    }
    // Le visage que le joueur a choisi, ou garde : il est redemande jusqu'a ce qu'il soit la, et revient s'il s'en va.
    void Vouloir(int k) {
        voulu_ = k;
        pertes_ = reprises_ = 0;
        bascules_[Visage] = 0;
        laisser_ = false;
        promis_ = true;
        AttendreTete(k);
    }
    // Le rang du visage attendu, ou porte, dans sa ligne (l'ordre depend de ce que le jeu a charge).
    void RangDuVisage() {
        Ligne& x = lignes_[Visage];
        const int k = attendu_ ? attendu_ : teteMise_;
        x.rang = 0;
        for (std::size_t i = 1; k > 0 && i < x.pieces.size(); ++i)
            if (x.pieces[i] == LaTete(k)) x.rang = static_cast<int>(i);
    }
    void AttendreTete(int k) {
        attendu_ = k;
        demandee_ = 0;
        delai_ = kAttenteTete;
        dite_ = false;
        RangDuVisage();  // la ligne montre ce qu'on attend
        change_ = true;
    }
    // Le visage voulu s'en est alle : il sera redemande tout seul, de plus en plus doucement s'il ne tient pas.
    void Redemander(std::uint32_t now) {
        if (!voulu_) return;
        AttendreTete(voulu_);
        demandee_ = now ? now : 1;
        delai_ = std::min(kAttenteTete << std::min(pertes_++, 5), kAttenteMax);
        dite_ = true;
    }
    // Sa tete a lui : celle de Jason, ou celle qu'il portait avant qu'on y touche.
    static bool LaSienne(const Look& l, const Ref& ped, std::uint32_t tete) {
        Look::Piece a;
        return tete == kVisageDeJason[0].item || (l.Dorigine(ped, LaSorte(Visage).parties.front(), a) && a.item == tete);
    }
    // Le visage attendu, des que le jeu l'a. Sinon on le dit une fois, et on redemande, doucement. `silence` : seulement s'il est refuse.
    bool MettreLaTete(Look& l, const Ref& ped, std::uint32_t now, bool silence = false) {
        if (laisser_) {  // le jeu a impose une tete : on n'y touche pas tant que celle de Jason n'est pas de retour
            if (!l.Relever(ped)) return false;
            const Look::Piece* t = l.Porte(LaSorte(Visage).parties.front());
            if (t && !Proposee(t->item) && !LaSienne(l, ped, t->item)) return false;
        }
        LireIci();
        const int k = attendu_;
        std::vector<Look::Piece> p;
        if (Disponible(k) && l.LireTout()) p = UneTete(l, kVisages[static_cast<std::size_t>(k - 1)]);
        if (p.empty()) {
            if (!dite_ && (!motA_ || now - motA_ >= kLire)) {
                dire(Dit("James Lee : le visage arrive… Le jeu ne l'a pas encore chargé ici, je le redemande tout seul.", "James Lee: the face is coming… The game has not loaded it here yet, I keep asking."));
                dite_ = true;
            }
            delai_ = kAttenteTete;
            return false;
        }
        const bool deja = k == teteMise_;
        attendu_ = 0;
        laisser_ = false;
        teteAvant_ = teteMise_;
        voeuAvant_ = LeVoeu(Visage);
        noter("trainer: james : visage demande : " + NomDuVisage(k) + ", tete " + Code(p[0].item) + ", yeux " + Code(p[1].item) + ", sourcils " + Code(p[2].item));
        Souhaite(Visage, std::move(p));
        if (!LeVoeu(Barbe).actif) {  // la barbe en relief est faite pour la tete de Jason : elle part avec elle
            Souhaite(Barbe, {});
            barbeOtee_ = true;
        }
        std::vector<int> groupes{Visage};
        if (LeVoeu(Barbe).pieces.empty()) groupes.push_back(Barbe);  // le jeu a pu la remettre
        teteMise_ = k;
        secours_ = 0;
        doute_ = false;
        teteDepuis_ = teteVue_ = now;
        RangDuVisage();
        change_ = true;
        const bool muet = silence || !promis_ || (deja && EnPlace(Visage, l.LesPieces()));
        if (!Appliquer(l, ped, now, groupes, muet) && !EnPlace(Visage, l.LesPieces())) {  // illisible en ce moment : dans trois secondes
            VisageDAvant();
            attendu_ = k;
        }
        return true;
    }
    // Quels visages le jeu a-t-il ici ? Une partie a la fois ; la ligne se refait quand la reponse change.
    void Presence() {
        LireIci(vue_);
        vue_ = (vue_ + 1) % ici_.size();
        if (!vue_ && Presents() != montres_) aRefaire_ |= 1u << Visage;
    }
    std::uint64_t Presents() const {
        std::uint64_t bits = 0;
        for (std::size_t k = 0; k < kVisages.size(); ++k)
            if (Disponible(static_cast<int>(k) + 1)) bits |= std::uint64_t{1} << k;
        return bits;
    }
    // Ce visage n'a pas pris : celui d'avant est toujours porte. Si c'etait deja un visage de la liste, sa garde reprend.
    void VisageDAvant() {
        teteMise_ = oubliee_ ? 0 : teteAvant_;
        LeVoeu(Visage) = voeuAvant_;
        RangDuVisage();
        change_ = true;
        if (teteMise_) return;
        secours_ = kSecours;  // verifie dans une seconde que c'est bien celui de Jason
        if (oubliee_) { oubliee_ = false; return; }  // il porte encore une tete que le jeu a rangee : celle de Jason revient, puis sa barbe
        if (barbeOtee_) LeVoeu(Barbe) = Voeu{};
        barbeOtee_ = false;
    }
    // Il porte un visage de ce menu, ou n'a plus de tete, et on ne sait pas ce qu'il avait avant : c'etait son visage a lui.
    static void SonVisage(Look& l, const Ref& ped) {
        Look::Piece p;
        if (l.Dorigine(ped, LaSorte(Visage).parties.front(), p)) return;
        const std::vector<Look::Piece>& w = l.LesPieces();
        const bool barbu = std::any_of(w.begin(), w.end(), [](const Look::Piece& x) { return Dans(LaSorte(Barbe).parties, x.part); });
        for (const PieceDeJason& x : kVisageDeJason) {
            p.part = HashName32(x.partie);
            p.item = x.item;
            p.state = Look::kBase;
            if (!barbu || !Dans(LaSorte(Barbe).parties, p.part)) l.Supposer(ped, p);
        }
    }
    // Le jeu a refait Jason, ou l'a charge d'une sauvegarde, et il porte deja un visage de la liste : sa garde reprend. Sans tete ou sans yeux
    // (le jeu n'a plus la piece), le sien revient dans une seconde, si c'est toujours vrai. De meme quand le joueur n'a jamais rien choisi :
    // ce visage-la, c'est l'ancien bouton qui l'avait mis tout seul. Et de meme avec la vraie tete, qui ne se voit que sur celle de Jason : seul
    // un visage choisi depuis le lancement y reste.
    void Reprendre(Look& l, const Ref& ped, std::uint32_t now) {
        const bool sien = (choisi_ || choix_ > 0) && (!vraie_ || clique_);  // choix_ : garde pour le bouton, donc a lui aussi
        const std::vector<std::uint32_t>& parties = LaSorte(Visage).parties;  // la tete, puis les yeux
        const Look::Piece* tete = l.Porte(parties[0]);
        if (tete && !Proposee(tete->item)) return;
        SonVisage(l, ped);
        teteDepuis_ = teteVue_ = now;
        doute_ = false;
        const std::vector<Look::Piece>& w = l.LesPieces();
        if (!LeVoeu(Barbe).actif && std::none_of(w.begin(), w.end(), [](const Look::Piece& p) { return Dans(LaSorte(Barbe).parties, p.part); })) {
            Souhaite(Barbe, {});  // elle etait partie avec le visage : elle reviendra avec lui
            barbeOtee_ = true;
        }
        if (!tete || !l.Porte(parties[1]) || !sien) {
            noter("trainer: james : le visage de Jason revient : " + (tete ? "tete " + Code(tete->item) + (sien ? ", sans yeux" : vraie_ ? ", a la place de la vraie" : ", mise par l'ancien bouton") : std::string("pas de tete")));
            secours_ = kSecours;
            return;
        }
        teteMise_ = IndiceDe(tete->item);
        if (attendu_ == teteMise_) attendu_ = 0;
        if (!voulu_) voulu_ = teteMise_;
        Voeu v;
        v.actif = true;
        for (std::uint32_t h : parties)
            if (const Look::Piece* p = l.Porte(h)) v.pieces.push_back(*p);
        LeVoeu(Visage) = std::move(v);
        RangDuVisage();
        change_ = true;
    }
    static bool Proposee(std::uint32_t tete) { return IndiceDe(tete) > 0; }
    // Le jeu a mis une autre tete que la notre (une mission, une cinematique, un reveil) : on la laisse. Ce visage revient quand celle de Jason
    // est de retour : toujours avec la case, trois fois au plus sans elle.
    void LaisserLaTete(const Look& l, const Ref& ped, std::uint32_t now, std::uint32_t tete) {
        noter("trainer: james : le jeu a mis une autre tete, " + Code(tete));
        teteMise_ = 0;
        LeVoeu(Visage) = Voeu{};
        const bool revient = voulu_ && (tenir_ || reprises_++ < kEssais);
        if (revient) {
            Redemander(now);
            laisser_ = true;
        } else {
            voulu_ = 0;
            if (barbeOtee_ && LaSienne(l, ped, tete)) secours_ = 2;  // sa barbe, partie avec le visage, revient avec le sien
        }
        if (!laisseDite_ || !revient)
            dire(revient ? Dit("James Lee : le jeu a repris ce visage, il reviendra tout seul après.", "James Lee: the game took this face back, it will return by itself afterwards.")
                         : Dit("James Lee : le jeu a repris ce visage.", "James Lee: the game took this face back."));
        laisseDite_ = true;
        RangDuVisage();
        change_ = true;
    }
    // Chaque seconde pendant dix secondes, puis toutes les cinq : le visage est-il encore porte, et connu du jeu ? Sinon l'autre version de la
    // meme personne, ou celui de Jason, prend sa place tout de suite, dans la meme demande : jamais de personnage sans tete.
    bool GarderLaTete(Look& l, const Ref& ped, std::uint32_t now) {
        if (secours_ && now - teteVue_ >= (secours_ > 1 ? kRegard : kGardeTete)) {  // celle de Jason est-elle bien revenue ?
            const std::vector<Look::Piece> w = Look::Porter(ped);
            if (w.empty()) return false;
            teteVue_ = now;
            if (secours_ > 1) --secours_;  // chaque seconde, dix fois ; puis toutes les cinq, jusqu'a ce qu'elle soit la
            const std::uint32_t tetes = LaSorte(Visage).parties.front();
            const auto t = std::find_if(w.begin(), w.end(), [&](const Look::Piece& p) { return p.part == tetes; });
            if (t == w.end() || Proposee(t->item)) {
                SonVisage(l, ped);
                return RendreLaTete(l, ped, now, false);
            }
            secours_ = 0;  // c'est la sienne, ou une autre que le joueur a prise dans la liste generale
            if (!barbeOtee_) return false;
            barbeOtee_ = false;
            Souhaite(Barbe, {}, true);  // le plus souvent deja revenue avec le visage : il n'y a alors rien a faire
            return Appliquer(l, ped, now, {Barbe}, true);
        }
        if (!teteMise_ || now - teteVue_ < (doute_ ? kDoute : now - teteDepuis_ <= kTenu ? kRegard : kGardeTete)) return false;
        teteVue_ = now;
        const Voeu& v = LeVoeu(Visage);
        const std::vector<Look::Piece> w = Look::Porter(ped);
        if (w.empty() || v.pieces.size() < 2) return false;
        // la tete et les yeux (UneTete les range d'abord) ; un sourcil ou un cil en moins ne laisse pas de trou
        const std::uint32_t tete = v.pieces[0].item, yeux = v.pieces[1].item;
        const bool porte = Dedans(w, tete) && Dedans(w, yeux);
        const bool connu = porte && Look::Connu(tete) && Look::Connu(yeux);
        if (porte && !connu && !doute_) {  // absent de la liste du jeu, qui se refait peut-etre en ce moment : relu un quart de seconde apres
            doute_ = true;
            return false;
        }
        doute_ = false;
        if (connu) {
            if (now - teteDepuis_ >= kTenuTete) pertes_ = reprises_ = bascules_[Visage] = 0;
            return false;
        }
        const std::uint32_t tetes = LaSorte(Visage).parties.front();
        const auto t = std::find_if(w.begin(), w.end(), [&](const Look::Piece& p) { return p.part == tetes; });
        if (t != w.end() && !Proposee(t->item)) {
            LaisserLaTete(l, ped, now, t->item);
            return false;
        }
        noter(std::string("trainer: james : le visage a disparu (") + (porte ? "encore porte, plus connu)" : "plus porte)") + " apres " + std::to_string((now - teteDepuis_) / 1000) + " s");
        LireIci();
        const int mise = teteMise_, encore = !voulu_ ? 0 : Disponible(voulu_) ? voulu_ : Disponible(mise) ? mise : 0;
        if (encore) {  // le jeu a range cette tete : celle qu'il a choisie est la, ou l'autre version de la meme personne
            oubliee_ = true;  // si celle-la est refusee, celle de Jason revient : l'ancienne ne se montre plus
            attendu_ = encore;
            if (MettreLaTete(l, ped, now, true) && l.EnCours()) {
                if (encore != voulu_) Redemander(now);
                return true;
            }
            oubliee_ = false;
            attendu_ = 0;
        }
        dire(porte ? Dit("James Lee : ce visage n'est plus chargé ici, celui de Jason revient en attendant.", "James Lee: this face is no longer loaded here, Jason's comes back meanwhile.")
                   : Dit("James Lee : le jeu a repris ce visage, celui de Jason revient.", "James Lee: the game took this face back, Jason's returns."));
        teteMise_ = 0;
        secours_ = kSecours;
        RendreLaTete(l, ped, now, true);
        Redemander(now);
        return true;
    }
    // Le visage de Jason, et sa barbe si elle etait partie avec : la meme demande enleve et remet. Si le jeu refuse, le visage seul est
    // redemande, et la barbe apres lui.
    bool RendreLaTete(Look& l, const Ref& ped, std::uint32_t now, bool avecLaBarbe) {
        std::vector<int> groupes{Visage};
        Souhaite(Visage, {}, true);
        if (avecLaBarbe && barbeOtee_) {
            Souhaite(Barbe, {}, true);
            groupes.push_back(Barbe);
        }
        return Appliquer(l, ped, now, groupes, true);
    }
    // Une meilleure piece est arrivee, ou celle qu'il porte n'est plus connue : on change, si le joueur n'a rien choisi lui-meme, et si c'est
    // toujours vrai quinze secondes apres. Le jeu oublie une piece portee quelques secondes et la reprend (un sweat a change deux fois en
    // cinq secondes, le 29 decembre) : rien ne doit bouger pour cela. Une partie a la fois, chacune est donc revue toutes les cinq secondes.
    void Mieux(Look& l, const Ref& ped, std::uint32_t now) {
        tour_ = tour_ < Coiffure || tour_ >= Chaussures ? static_cast<int>(Coiffure) : tour_ + 1;
        const std::size_t k = static_cast<std::size_t>(tour_);
        const std::uint32_t avant = std::exchange(autre_[k], 0);
        if (!voeux_[k].actif || !voeux_[k].pieces.empty() || abandon_[k] || bascules_[k] >= kBascules) return;
        const std::vector<std::uint32_t>& c = LaSorte(tour_).voulus;
        const auto porte = std::find_if(c.begin(), c.end(), [&](std::uint32_t h) { return Dedans(l.LesPieces(), h); });
        if (porte == c.end()) return;  // le jeu l'a rhabille : c'est l'affaire de la case
        auto bon = c.begin();
        const auto non = [&](std::uint32_t h) { return Refusee(h) || !Look::Connu(h); };
        while (bon != porte && non(*bon)) ++bon;
        if (bon == porte) {
            if (Look::Connu(*porte)) return;
            while (bon != c.end() && non(*bon)) ++bon;
            if (bon == c.end()) return;
        }
        autre_[k] = *bon;
        if (avant != *bon) autreDepuis_[k] = now;
        if (now - autreDepuis_[k] < kInstalle) return;
        autre_[k] = 0;
        if (!Dedans(Look::Porter(ped), *porte)) return;  // le jeu l'a rhabille depuis la derniere lecture : c'est l'affaire de la case
        ++bascules_[k];
        noter("trainer: james : " + std::string(LaSorte(tour_).fr) + " : une autre piece est la, " + Code(*bon));
        Appliquer(l, ped, now, {tour_}, true);
    }

    // Ce qu'il faut enlever et mettre pour un groupe. Faux : aucune de ses pieces n'est chargee en ce moment.
    bool Echanges(const Look& l, const Ref& ped, int g, std::vector<Look::Swap>& e) const {
        const Voeu& v = voeux_[static_cast<std::size_t>(g)];
        std::vector<std::uint32_t> parties = LaSorte(g).parties;
        std::vector<Look::Piece> pieces;
        if (v.origine) {
            for (std::uint32_t h : parties) {
                Look::Piece p;
                if (l.Dorigine(ped, h, p)) { if (p.item) pieces.push_back(p); }
                else if (const Look::Piece* w = l.Porte(h)) pieces.push_back(*w);
            }
        } else if (g != Barbe || !v.pieces.empty()) {  // la barbe sans piece : tout enlever
            for (const Look::Piece& p : v.pieces)
                if (Dedans(l.LesPieces(), p.item) || l.Trouver(p.item)) pieces.push_back(p);
            if (g == Visage && pieces.size() != v.pieces.size()) return false;  // les quatre, ou rien
            if (pieces.empty()) pieces = Candidat(l, g);
            if (pieces.empty()) return false;
        }
        for (const Look::Piece& w : l.LesPieces()) {
            if (!Dans(parties, w.part) || Dedans(pieces, w.item)) continue;
            Look::Swap s;
            s.part = w.part;
            s.remove = w.item;
            s.groupe = g;
            e.push_back(s);
        }
        for (const Look::Piece& p : pieces) {
            if (Dedans(l.LesPieces(), p.item)) continue;
            Look::Swap s;
            s.part = p.part;
            s.add = p.item;
            s.state = p.state;
            s.groupe = g;
            e.push_back(s);
        }
        return true;
    }
    // Met des groupes. `silence` : ne parler que si quelque chose manque.
    bool Appliquer(Look& l, const Ref& ped, std::uint32_t now, const std::vector<int>& groupes, bool silence) {
        if (!l.Relever(ped) || !l.LireTout()) {
            if (!silence) dire(Dit("James Lee : pas encore prêt, réessaie dans un instant.", "James Lee: not ready yet, try again in a moment."));
            return false;
        }
        std::vector<Look::Swap> e;
        std::vector<int> absents;
        for (int g : groupes) {
            mis_[static_cast<std::size_t>(g)] = now;
            if (!Echanges(l, ped, g, e)) absents.push_back(g);
        }
        if (Contient(groupes, Visage)) {  // la barbe suit le visage : ensemble, ou rien
            if (Contient(absents, Visage)) e.erase(std::remove_if(e.begin(), e.end(), [](const Look::Swap& s) { return s.groupe == Barbe; }), e.end());
            for (Look::Swap& s : e)
                if (s.groupe == Barbe) s.groupe = Visage;
        }
        if (e.empty()) {
            if (!silence) dire(absents.empty() ? std::string(Dit("James Lee : c'est déjà mis.", "James Lee: already on.")) : PasCharge(absents));
            return false;
        }
        if (!silence) l.Patienter(Dit("James Lee : un instant…", "James Lee: one moment…"), now);
        Look* const look = &l;
        notre_ = true;
        const std::vector<Look::Swap> demandes = e;
        const bool parti = l.Ensemble(ped, now, std::move(e), [this, look, absents, silence, demandes](bool arrete, const std::vector<int>& non) {
            if (!arrete) Bilan(*look, non, absents, silence, demandes);
        });
        if (!parti) notre_ = false;
        return parti;
    }
    static bool Contient(const std::vector<int>& groupes, int g) { return std::find(groupes.begin(), groupes.end(), g) != groupes.end(); }
    static std::string Noms(const std::vector<int>& groupes) {
        std::string s;
        for (int g : groupes) s += (s.empty() ? "" : ", ") + std::string(Dit(LaSorte(g).fr, LaSorte(g).en));
        return s;
    }
    static std::string PasCharge(const std::vector<int>& absents) {
        return Dit("James Lee : pas chargé en ce moment, réessaie plus tard : ", "James Lee: not loaded right now, try again later: ") + Noms(absents) + ".";
    }
    void Bilan(const Look& l, const std::vector<int>& non, const std::vector<int>& absents, bool silence, const std::vector<Look::Swap>& demandes) {
        std::string manque;
        bool suivant = false;         // un autre visage part dans trois secondes : rien a dire de ce refus
        std::vector<int> demandesDe;  // les groupes vraiment demandes
        for (const Look::Swap& s : demandes)
            if (!Contient(demandesDe, s.groupe)) demandesDe.push_back(s.groupe);
        bool rien = non.size() >= demandesDe.size();
        const bool lui = Contient(demandesDe, Visage) && !LeVoeu(Visage).origine;  // un visage de la liste, pas le retour de celui de Jason
        if (!silence) motA_ = now_ ? now_ : 1;
        if (!Contient(non, Visage)) oubliee_ = false;
        if (secours_ && non.empty()) secours_ = std::max(secours_, 2);  // le visage de Jason est rendu : reverifie dans une seconde, puis la barbe
        if (rien && !l.Raison().empty()) {  // rien n'est parti, et aucune de ces pieces n'y est pour rien
            if (lui && Contient(non, Visage)) {  // il sera redemande plus tard, sans le redire
                VisageDAvant();
                Redemander(now_);
                promis_ = promis_ && silence;
            }
            if (!silence) dire(l.Raison());
            return;
        }
        // un visage est refuse d'un bloc : en cause, les sourcils que le joueur a choisis s'ils en etaient, sinon la tete
        const Voeu& forme = LeVoeu(Forme);
        const std::uint32_t choisis = forme.actif && !forme.pieces.empty() ? forme.pieces.front().item : 0;
        const auto demande = [&](const auto& test) { return std::any_of(demandes.begin(), demandes.end(), [&](const Look::Swap& x) { return x.groupe == Visage && x.add && test(x.add); }); };
        const bool sourcils = lui && demande([&](std::uint32_t h) { return h == choisis; }), tete = lui && demande(&James::Proposee);
        for (const Look::Swap& s : demandes) {  // une piece refusee : le bouton, la case et l'amelioration passent a la suivante de la liste
            if (!s.add || !Contient(non, s.groupe) || LeVoeu(s.groupe).origine || Refusee(s.add)) continue;
            if (s.groupe == Visage && (sourcils ? s.add != choisis : tete && !Proposee(s.add))) continue;
            if (rien && !l.DeLaPiece(s.groupe)) continue;  // rien ne passe en ce moment, la piece n'y est pour rien : inutile d'essayer toute la liste
            refusees_.push_back(s.add);
            const std::vector<std::uint32_t>& c = LaSorte(s.groupe).voulus;
            const Voeu& v = LeVoeu(s.groupe);
            if (!v.actif || !v.pieces.empty() || std::none_of(c.begin(), c.end(), [&](std::uint32_t h) { return !Refusee(h) && l.Trouver(h); })) continue;
            encore_ |= 1u << s.groupe;
            encoreMuet_ = silence;
        }
        for (int g : non) {
            if (g == Visage && lui) {  // le jeu refuse ce visage : celui d'avant n'a pas bouge, ni la barbe
                const int k = teteMise_;
                VisageDAvant();
                rien = true;
                // une de ses pieces refusee, ou seulement le moment (pas charge a temps, file pleine) ?
                const bool sienne = (sourcils || tete) && demande([&](std::uint32_t h) { return Refusee(h); });
                suivant = sienne && k && Disponible(k);  // l'autre version de la meme personne, ou ses propres sourcils
                if (suivant) {
                    AttendreTete(k);
                    demandee_ = now_ ? now_ : 1;
                } else if (sienne) voulu_ = teteMise_;  // refuse pour de bon : celui qu'il porte reste
                else if (voulu_ != teteMise_) Redemander(now_);  // Redemander ne fait rien si plus rien n'est voulu
            }
            std::string nom;  // le nom clair de la piece, quand on le connait, et pourquoi elle n'est pas mise
            for (const Look::Swap& s : demandes)
                if (s.groupe == g && s.add && nom.empty()) nom = l.NomClair(s.add);
            const std::string pourquoi = l.Pourquoi(g);
            if (!pourquoi.empty()) nom += (nom.empty() ? "" : ", ") + pourquoi;
            manque += (manque.empty() ? "" : ", ") + std::string(Dit(LaSorte(g).fr, LaSorte(g).en)) + (nom.empty() ? "" : " (" + nom + ")");
        }
        if (!manque.empty()) {
            if (silence || suivant) return;  // le journal le dit deja (Look::Refuser)
            std::string s = (rien ? Dit("James Lee : le jeu refuse : ", "James Lee: the game refuses: ")
                                  : Dit("James Lee : c'est mis, mais le jeu refuse : ", "James Lee: done, but the game refuses: ")) + manque + ".";
            if (!absents.empty()) s += Dit(" Pas chargé : ", " Not loaded: ") + Noms(absents) + ".";
            if (lui && attendu_) s += Dit(" Il sera redemandé tout seul.", " It will be asked for again by itself.");
            if (lui) promis_ = false;
            dire(s);
            dite_ = true;  // cette phrase-la compte plus que celle du visage : elle reste a l'ecran
            return;
        }
        if (lui && !attendu_ && teteMise_ && voulu_ != teteMise_) Redemander(now_);  // celui qu'il a choisi est encore attendu
        if (silence) return;
        if (!absents.empty()) { dire(PasCharge(absents)); dite_ = true; return; }
        if (lui) promis_ = false;
        const bool arrive = attendu_ && !dite_ && !Disponible(attendu_);
        dite_ = dite_ || arrive;
        // Le menu ne sait rendre que ce qu'il a change depuis le lancement : c'est dit a la premiere piece mise, et a chaque « Mettre ».
        dire(std::string(Dit("James Lee : c'est mis.", "James Lee: done.")) + (arrive ? Dit(" Le visage arrive…", " The face is coming…") : "") +
             (rappel_ ? Dit(" Pour revenir à tes habits : « Tout comme avant », avant de quitter le jeu.", " To get your own clothes back: \"Everything as before\", before you quit the game.") : ""));
        rappel_ = false;
    }

    // Les lignes sur lesquelles on vient de cliquer.
    void Presse(Look& l, const Ref& ped, std::uint32_t now) {
        enAttente_ = false;
        if (!l.LireTout()) return;
        std::vector<int> groupes;
        for (int g = 0; g < kGroupes; ++g) {
            const int rang = presse_[static_cast<std::size_t>(g)];
            presse_[static_cast<std::size_t>(g)] = -1;
            if (rang < 0) continue;
            if (g == Visage) {
                // Le profil Online utilise sa propre garde-robe. Un aperçu ne modifie
                // ni le choix du joueur hors ligne ni son fichier de préférences.
                const bool local = std::exchange(teteDeSession_, false);
                if (!local) clique_ = true;
                if (!local && choisi_ != (rang > 0)) {  // un passant : desormais, c'est son choix a lui, et le jeu peut le recharger avec ; Jason : plus rien
                    choisi_ = rang > 0;
                    Ecrire(laCase_);
                }
                attendu_ = voulu_ = 0;
                if (const int k = rang > 0 ? IndiceDe(tetePressee_) : 0; k > 0) {  // il se met des que le jeu l'a ; un nouveau clic oublie un ancien refus
                    const UnVisage& u = kVisages[static_cast<std::size_t>(k - 1)];
                    refusees_.erase(std::remove_if(refusees_.begin(), refusees_.end(), [&](std::uint32_t h) { return h && (h == u.tetes[0] || h == u.tetes[1]); }), refusees_.end());
                    motA_ = 0;  // s'il n'est pas la, c'est dit tout de suite
                    Vouloir(k);
                    continue;
                }
                teteMise_ = 0;
                secours_ = kSecours;  // si le jeu refuse de rendre celui de Jason, on le redemande
                teteVue_ = now;
                Souhaite(Visage, {}, true);
                groupes.push_back(Visage);
                if (barbeOtee_) {
                    Souhaite(Barbe, {}, true);
                    groupes.push_back(Barbe);
                }
                continue;
            }
            const Ligne& x = lignes_[static_cast<std::size_t>(g)];
            const std::uint32_t h = rang < static_cast<int>(x.pieces.size()) ? x.pieces[static_cast<std::size_t>(rang)] : 0;
            const Look::Item* i = h ? l.Trouver(h) : nullptr;
            if (h && !i) {
                dire(PasCharge({g}));
                Rangs(l);
                continue;
            }
            if (i) refusees_.erase(std::remove(refusees_.begin(), refusees_.end(), h), refusees_.end());
            if (!i) Souhaite(g, {}, true);
            else Souhaite(g, {Piece(l, *i, g)});
            if (g == Forme && teteMise_) {  // les sourcils d'un visage de la liste se changent avec lui
                if (!i) LeVoeu(Forme) = Voeu{};
                promis_ = true;
                AttendreTete(teteMise_);
                continue;
            }
            groupes.push_back(g);
        }
        if (!groupes.empty()) Appliquer(l, ped, now, groupes, false);
    }

    // Une fois par seconde au plus : le jeu l'a-t-il rhabille ? Trois essais par partie, puis on le dit et on n'insiste plus. Sans la case,
    // seulement ce que tient la vraie tete.
    void Regarder(Look& l, const Ref& ped, std::uint32_t now) {
        const std::vector<Look::Piece> w = Look::Porter(ped);
        if (w.empty()) return;
        std::vector<int> groupes;
        std::string trop;
        for (int g = 0; g < kGroupes; ++g) {
            const std::size_t k = static_cast<std::size_t>(g);
            if (!voeux_[k].actif || abandon_[k] || g == Visage || !(tenir_ || Tenu(g))) continue;  // le visage a sa propre garde
            if (EnPlace(g, w) || Attend(g, w)) {
                if (now - mis_[k] >= kTenu) essais_[k] = 0;
                continue;
            }
            if ((g != Barbe || !voeux_[k].pieces.empty()) && !Possible(g)) continue;  // rien de charge pour l'instant
            if (++essais_[k] <= kEssais) { groupes.push_back(g); continue; }
            abandon_[k] = true;
            trop += (trop.empty() ? "" : ", ") + std::string(Dit(LaSorte(g).fr, LaSorte(g).en));
        }
        if (!trop.empty())
            dire(Dit("James Lee : le jeu refuse de garder : ", "James Lee: the game refuses to keep: ") + trop + Dit(". Trois essais, je n'insiste plus.", ". Three tries, no more."));
        if (groupes.empty()) return;
        const bool premier = premier_;
        premier_ = false;
        Appliquer(l, ped, now, groupes, !premier);
    }
    // Le jeu connait-il en ce moment une des pieces voulues, ou un candidat ?
    bool Possible(int g) const {
        const std::vector<Look::Piece>& p = voeux_[static_cast<std::size_t>(g)].pieces;
        const std::vector<std::uint32_t>& c = LaSorte(g).voulus;
        return std::any_of(p.begin(), p.end(), [](const Look::Piece& x) { return Look::Connu(x.item); }) || std::any_of(c.begin(), c.end(), &Look::Connu);
    }
    // Une piece choisie ou gardee que le jeu n'a pas encore chargee : on l'attend avec ce qu'il a deja mis, ce n'est pas un refus.
    bool Attend(int g, const std::vector<Look::Piece>& w) const {
        bool manque = false, une = false;
        for (const Look::Piece& p : voeux_[static_cast<std::size_t>(g)].pieces) {
            if (Dedans(w, p.item)) une = true;
            else if (Look::Connu(p.item)) return false;  // elle est arrivee : a mettre
            else manque = true;
        }
        return manque && (une || std::any_of(w.begin(), w.end(), [&](const Look::Piece& p) { return Dans(LaSorte(g).voulus, p.item); }));
    }
    bool EnPlace(int g, const std::vector<Look::Piece>& w) const {
        const Voeu& v = voeux_[static_cast<std::size_t>(g)];
        const Sorte& s = LaSorte(g);
        // sans piece choisie : un des candidats, n'importe lequel (la barbe n'en a pas : rien du tout)
        const auto bonne = [&](const Look::Piece& p) { return v.pieces.empty() ? Dans(s.voulus, p.item) : Dedans(v.pieces, p.item); };
        if (v.pieces.empty() && g != Barbe && std::none_of(w.begin(), w.end(), bonne)) return false;
        for (const Look::Piece& p : v.pieces)
            if (!Dedans(w, p.item)) return false;
        return std::none_of(w.begin(), w.end(), [&](const Look::Piece& p) { return Dans(s.parties, p.part) && !bonne(p); });
    }
    // Il s'est habille par une autre ligne du menu : le look garde devient celui-la, sinon on le lui enleverait aussitot.
    void Adopter(const Look& l) {
        const Look::Piece* t = l.Porte(LaSorte(Visage).parties.front());
        const bool autre = teteMise_ ? !Dedans(l.LesPieces(), LeVoeu(Visage).pieces.empty() ? 0 : LeVoeu(Visage).pieces.front().item)
                                     : voulu_ && !laisser_ && t && !LaSienne(l, ped_, t->item);
        if (autre) {
            teteMise_ = attendu_ = voulu_ = 0;  // une autre tete choisie dans la liste generale
            LeVoeu(Visage) = Voeu{};
            if (barbeOtee_) LeVoeu(Barbe) = Voeu{};
            barbeOtee_ = false;
        }
        for (int g = 0; g < kGroupes; ++g) {
            Voeu& v = LeVoeu(g);
            if (!v.actif || g == Visage) continue;
            std::vector<Look::Piece> w;
            for (const Look::Piece& p : l.LesPieces())
                if (Dans(LaSorte(g).parties, p.part)) w.push_back(p);
            if (g == Barbe) {
                v.actif = w.empty();
                barbeOtee_ = barbeOtee_ && v.actif;
            }
            else if (w.empty()) v.actif = false;
            else v.pieces = std::move(w);
        }
    }
    void Relacher(const Look& l, std::uint32_t now) {
        for (int g = 0; g < kGroupes; ++g)
            if (!Tenu(g)) LeVoeu(g) = Voeu{};
        attendu_ = voulu_ = teteMise_ = secours_ = 0;
        encore_ = 0;
        barbeOtee_ = false;
        const std::vector<Look::Piece>& w = l.LesPieces();
        if (std::any_of(w.begin(), w.end(), [](const Look::Piece& p) { return Proposee(p.item); })) {  // tout est revenu, sauf le visage
            secours_ = kSecours;
            teteVue_ = now;
        }
        if (!tenir_) return;
        tenir_ = false;
        relachee_ = true;
        if (laCase_) Ecrire(false);
    }

    // ------------------------------------------------------------- les lignes
    void Lister(const Look& l, const Ref& ped, int g) {
        const Sorte& s = LaSorte(g);
        Ligne x;
        x.textes.clear();
        if (!s.option[0]) return;
        x.pieces.push_back(0);
        if (g == Visage) {
            x.textes.emplace_back(vraie_ ? Dit("James Lee (sa vraie tête)", "James Lee (his real head)") : "Jason");
            const int combien = static_cast<int>(kVisages.size());
            LireIci();
            montres_ = Presents();
            for (const bool ici : {true, false})  // ceux qui se mettent tout de suite d'abord, chacun dans l'ordre de la ressemblance
                for (int k = 1; k <= combien; ++k) {
                    if ((((montres_ >> (k - 1)) & 1u) != 0) != ici) continue;
                    x.pieces.push_back(LaTete(k));
                    x.textes.push_back(NomDuVisage(k) + (ici ? "" : Dit(", pas ici", ", not here")));
                }
        } else {
            // en premier ce qu'il portait avant, puis les candidats du bouton, puis tout ce qui lui va, range par nom
            std::string sien = Dit("Rien", "Nothing");
            for (std::uint32_t h : s.parties) {
                Look::Piece p;
                const Look::Piece* w = l.Porte(h);
                const std::uint32_t avant = l.Dorigine(ped, h, p) ? p.item : w ? w->item : 0;
                if (!avant) continue;
                const std::string n = l.NomClair(avant);
                sien = n.empty() ? l.NomDeLaPartie(h) : n;
                break;
            }
            x.textes.push_back(g == Forme ? std::string(Dit("Ceux du visage", "Those of the face")) : sien + Dit(" (comme avant)", " (as before)"));
            std::vector<Look::Item> tous;
            for (std::uint32_t h : s.voulus)
                if (const Look::Item* i = l.Trouver(h)) tous.push_back(*i);
            const std::size_t premiers = tous.size();
            for (std::uint32_t h : s.montrees)
                for (const Look::Item& i : l.QuiLuiVont(h))
                    if (std::none_of(tous.begin(), tous.begin() + static_cast<std::ptrdiff_t>(premiers), [&](const Look::Item& k) { return k.item == i.item; })) tous.push_back(i);
            std::vector<std::string> noms;
            for (const Look::Item& i : tous) noms.push_back(l.NomClair(i));
            std::vector<std::size_t> ordre(tous.size());
            for (std::size_t k = 0; k < ordre.size(); ++k) ordre[k] = k;
            std::stable_sort(ordre.begin() + static_cast<std::ptrdiff_t>(premiers), ordre.end(), [&](std::size_t a, std::size_t b) {
                const bool teinte = g == Teinte || g == Sourcils;
                const int ra = teinte ? l.RangDeTeinte(tous[a]) : 0, rb = teinte ? l.RangDeTeinte(tous[b]) : 0;
                if (ra != rb) return ra < rb;
                if (noms[a].empty() != noms[b].empty()) return noms[b].empty();
                return noms[a] < noms[b];
            });
            if (ordre.size() > kMontrees) ordre.resize(kMontrees);
            std::vector<std::string> gardes;
            for (std::size_t k : ordre) {
                x.pieces.push_back(tous[k].item);
                gardes.push_back(noms[k]);
            }
            for (std::string& t : Look::Numeroter(gardes)) x.textes.push_back(std::move(t));
        }
        lignes_[static_cast<std::size_t>(g)] = std::move(x);
        Rang(l, g);
    }
    void Rang(const Look& l, int g) {
        Ligne& x = lignes_[static_cast<std::size_t>(g)];
        x.rang = 0;
        if (g == Visage) { RangDuVisage(); return; }  // le dernier demande
        if (g == Forme && !voeux_[Forme].actif) return;  // ceux du visage
        for (std::size_t k = 1; k < x.pieces.size(); ++k)
            if (Dedans(l.LesPieces(), x.pieces[k])) { x.rang = static_cast<int>(k); break; }
    }
    void Rangs(const Look& l) {
        for (int g = 0; g < kGroupes; ++g) Rang(l, g);
        change_ = true;
    }

    std::array<Voeu, kGroupes> voeux_{}, gardes_{};
    std::array<Ligne, kGroupes> lignes_{};
    std::array<int, kGroupes> presse_ = [] { std::array<int, kGroupes> a{}; a.fill(-1); return a; }();
    std::array<int, kGroupes> essais_{};
    std::array<int, kGroupes> bascules_{};
    std::array<bool, kGroupes> abandon_{};
    std::array<std::uint32_t, kGroupes> mis_{};
    std::array<std::uint32_t, kGroupes> autre_{}, autreDepuis_{};  // la meilleure piece vue la derniere fois, et depuis quand
    std::vector<ARendre> aRendre_;
    std::vector<std::uint32_t> refusees_;  // les pieces que le jeu a refusees a ce personnage
    std::vector<Look::Piece> portait_;     // ce que portait le dernier Jason vu, jason_
    std::uint32_t encore_ = 0;             // les groupes dont la piece suivante est a essayer
    std::uint32_t gardeFaits_ = 0;         // Look::Faits() + 1 quand « Garder ce look » a ete dit
    std::string chemin_;
    Ref ped_{}, jason_{};
    std::size_t taille_ = 0;
    std::uint32_t qui_ = 0, quiVu_ = 0, depuis_ = 0, regarde_ = 0, presseDepuis_ = 0, aRefaire_ = 0, faits_ = 0, mieux_ = 0;
    std::uint32_t demandee_ = 0, delai_ = kAttenteTete, teteDepuis_ = 0, teteVue_ = 0, now_ = 0, motA_ = 0, tetePressee_ = 0;
    std::array<std::vector<std::uint32_t>, 4> ici_;  // les tetes, les yeux, les sourcils et les cils que le jeu a ici, ranges
    std::vector<Look::Item> lus_;
    std::uint64_t montres_ = 0;                      // les visages que la ligne montre comme presents
    std::size_t vue_ = 0;                            // la partie a relire
    int tour_ = 0, secours_ = 0, pertes_ = 0, reprises_ = 0, rendus_ = 0;
    // Un visage : 1, 2... ; 0 : celui de Jason. voulu_ : ce que le joueur a demande, tant qu'il ne revient pas dessus. attendu_ : a mettre des
    // que possible. teteMise_ : celui qu'il porte. choix_ : garde pour le bouton. gardeVisage_ : celui du look garde, ou kInconnu.
    int attendu_ = 0, voulu_ = 0, teteMise_ = 0, teteAvant_ = 0, gardeVisage_ = kInconnu, choix_ = 0;
    Voeu voeuAvant_{};
    bool vraie_ = false;    // la vraie tete de James Lee est la (LaVraieTete)
    bool tient_ = false;    // elle tient la barbe, les cheveux et les deux teintes ; plus apres « Tout comme avant »
    bool choisi_ = false;   // le visage de passant qu'il porte, c'est le joueur qui l'a choisi (un clic, ou « Garder ce visage »)
    bool teteDeSession_ = false;
    bool clique_ = false;   // il a clique dans la ligne « Visage » depuis le lancement
    bool rendu_ = false;    // ce qu'il avait avant la vraie tete lui a ete rendu depuis le lancement
    bool laisser_ = false;    // le jeu a impose une tete : on attend que celle de Jason soit de retour
    bool laisseDite_ = false, oubliee_ = false;
    bool promis_ = false;     // le joueur attend une reponse a l'ecran pour ce visage
    bool dite_ = false, barbeOtee_ = false, doute_ = false, repris_ = false, encoreMuet_ = false, duLauncher_ = false, vivant_ = false;
    bool rappel_ = true;  // dire comment revenir a ses habits, la prochaine fois qu'une piece est mise
    bool tenir_ = false, laCase_ = false, rendre_ = false, relachee_ = false, premier_ = false, notre_ = false;
    bool enAttente_ = false, change_ = false, en_ = false;
};

}  // namespace trainer::hnh
