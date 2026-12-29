// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : l'allure de James Lee pour Jason, en un bouton, et une ligne par partie (inclus par trainer.hpp).
//
// Rien n'est ajoute au jeu : ce sont des pieces de sa propre garde-robe, trouvees par leurs etiquettes (coupe « curtains », teinte
// « rose », sweat ras du cou clair, chinos roses...). Le jeu charge et decharge des vetements pendant la partie : chaque partie a donc
// une liste de candidats, du meilleur au plus sur, et on prend le premier qu'il connait a ce moment-la.
// Quand une meilleure piece arrive, elle remplace, tant que le joueur n'a rien choisi lui-meme.
// Le visage reste celui de Jason ; en changer est un choix a part, a l'essai : la tete, ses yeux, ses sourcils et ses cils ensemble. Le
// jeu ne connait pas ces tetes partout : on attend qu'il les ait, et si l'une disparait, celle de Jason revient aussitot.
// Une piece refusee n'empeche pas les autres (Look::Ensemble), et la phrase dit laquelle manque.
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

// Les visages proposes a cote de celui de Jason : la tete (et l'autre version de la meme personne), puis ses yeux, ses sourcils et ses
// cils. Le corps et les dents restent ceux de Jason : la couleur au bas du cou est presque la meme.
// Pour en ajouter un : une ligne de plus ici, prise dans missions\donnees-james\visages.tsv.
struct UnVisage { std::uint32_t tetes[2], yeux, sourcils, cils; };
inline const std::vector<UnVisage> kVisages = {
    {{0x014D4878u, 0xB4072DEDu}, 0x672ED8CEu, 0x6894377Cu, 0x4A5DE794u},
    {{0x2F192801u, 0x844AD257u}, 0x177C4114u, 0x794DBB4Eu, 0x4A5DE794u},
};

class James {
public:
    enum Groupe { Barbe, Coiffure, Teinte, Sourcils, Haut, Pantalon, Collier, Chaussures, Visage, kGroupes };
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
    static constexpr int kEssais = 3, kBascules = 6, kSecours = 10;
    static constexpr std::size_t kMontrees = 160;

    static const std::vector<Sorte>& Sortes() {
        const auto p = [](std::initializer_list<const char*> mots) {
            std::vector<std::uint32_t> l;
            for (const char* m : mots) l.push_back(HashName32(m));
            return l;
        };
        static const std::vector<Sorte> sortes = {
            {"", "barbe", "beard", p({"beard", "mustache", "stubble"}), {}, {}},
            // « curtains » (raie au milieu, meches des deux cotes) : la coupe du dessin ; puis « flow », mi-longue
            {"james.hair", "coiffure", "haircut", p({"hair"}), p({"hair"}),
             {0x9109CE55u, 0xE77F53FCu, 0x684BD597u, 0xEB555AB0u, 0x4C4ECAE2u, 0x04CD5553u, 0xA21A9B35u}},
            {"james.tint", "teinte des cheveux", "hair tint", p({"haircolor"}), p({"haircolor"}), {0x48A1C06Fu, 0xA3EBEE3Au, 0x6862FFF1u, 0xAD807FAEu}},
            {"", "teinte des sourcils", "eyebrow tint", {kTeinteSourcils}, {}, {0x388E78B9u, 0xA3F11D67u}},
            {"james.top", "haut", "top", p({"sweatshirts", "hoodies", "shirts", "tshirts", "tanktops", "jackets", "vests", "gilets"}), p({"sweatshirts", "hoodies"}),
             {0xB370D402u, 0x2D0E238Au, 0xE9FBD290u, 0x488790C6u, 0xFD0FA52Eu}},
            {"james.pants", "pantalon", "trousers", p({"pants", "shorts", "skirts"}), p({"pants"}), {0xEF1F4807u, 0x133CED79u, 0x5AEC6E25u, 0x5BFCCE81u}},
            {"james.necklace", "collier", "necklace", p({"necklaces"}), p({"necklaces"}), {0xF7E94BA6u, 0x5A5DABECu, 0x3D959FB4u, 0x6E7629C5u, 0x63BDDA43u}},
            {"james.shoes", "chaussures", "shoes", p({"shoes", "boots"}), p({"shoes"}), {0x0A233319u}},
            {"james.face", "visage", "face", p({"heads", "eyes", "brows", "lashes"}), {}, {}},
        };
        return sortes;
    }

    std::function<void(const std::string&)> dire, noter;
    std::function<std::uint32_t()> quiJoue;  // l'empreinte du personnage joue ; 0 : on ne sait pas
    std::function<bool()> occupe;            // une cinematique ou un chargement : on ne change rien pendant ce temps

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

    // Le bouton : tout sauf le visage.
    void Mettre(Look& l, const Ref& ped, std::uint32_t now) {
        if (!Pret(l, ped)) return;
        std::vector<int> tous;
        for (int g = Barbe; g <= Chaussures; ++g) {
            Souhaite(g, {});
            tous.push_back(g);
        }
        barbeOtee_ = false;  // c'est ce look qui la retire, plus le visage
        refusees_.clear();   // un nouveau clic : tout est essaye de nouveau
        Appliquer(l, ped, now, tous, false);
    }
    // Une ligne : la piece choisie, un instant apres le dernier clic (on peut donc avancer vite).
    void Choisir(Look& l, const Ref& ped, int g, int rang, std::uint32_t now) {
        if (!Pret(l, ped, true)) { change_ = true; return; }
        const Ligne& x = lignes_[static_cast<std::size_t>(g)];
        if (rang < 0 || rang >= static_cast<int>(x.pieces.size())) return;
        presse_[static_cast<std::size_t>(g)] = rang;
        presseDepuis_ = now;
        enAttente_ = true;
    }
    // La case : remettre ce look au debut de la partie, et quand le jeu rhabille Jason. La decocher rend tout comme avant.
    // `launcher` : elle vient de lui, et il la redonne a chaque partie. Cochee par le joueur, elle s'ecrit sur le disque avec ce qu'il a
    // choisi, pour revenir a la partie suivante. Le visage, lui, reste un choix a part.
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
            const bool choisi = !frais && std::any_of(voeux_.begin(), voeux_.end(), [](const Voeu& v) { return v.actif; });
            if (!choisi) LookGarde();
            if (launcher || laCase_) return;
            if (choisi) {
                for (int g = 0; g < Visage; ++g) gardes_[static_cast<std::size_t>(g)] = LeVoeu(g);
                if (teteMise_ || attendu_) gardeVisage_ = teteMise_ ? teteMise_ : attendu_;
            }
            Ecrire(true);
            return;
        }
        for (int g = 0; g < Visage; ++g) LeVoeu(g) = Voeu{};  // le visage garde sa garde jusqu'a ce que tout soit revenu
        attendu_ = 0;
        encore_ = 0;
        rendre_ = true;  // des qu'on joue Jason : la case peut se decocher pendant qu'on joue Lucia (« Tout eteindre »)
        if (laCase_) Ecrire(false);  // sinon elle se recocherait au prochain chargement
    }
    // La case s'est decochee toute seule (« Tout comme avant ») : une seule fois.
    bool TakeRelachee() { const bool r = relachee_; relachee_ = false; return r; }

    // Le fichier du look garde : « case 0 ou 1 », « visage 0, 1 ou 2 », puis « PARTIE PIECE ETAT ». Rend vrai si la case etait cochee.
    bool Ouvrir(std::string chemin) {
        chemin_ = std::move(chemin);
        gardes_ = {};
        gardeVisage_ = -1;
        laCase_ = false;
        std::FILE* f = std::fopen(chemin_.c_str(), "rb");
        if (!f) return false;
        char b[128];
        while (std::fgets(b, sizeof(b), f)) {
            int n = 0;
            unsigned part = 0, item = 0, etat = 0;
            if (std::sscanf(b, "case %d", &n) == 1) laCase_ = n != 0;
            else if (std::sscanf(b, "visage %d", &n) == 1) gardeVisage_ = std::clamp(n, 0, static_cast<int>(kVisages.size()));
            else if (std::sscanf(b, "%8x %8x %8x", &part, &item, &etat) == 3) Retenir(part, item, etat);
        }
        std::fclose(f);
        return laCase_;
    }
    void GarderCeLook(Look& l, const Ref& ped) {
        if (!Pret(l, ped)) return;
        if (!l.Relever(ped)) { dire(Dit("James Lee : pas encore prêt, réessaie dans un instant.", "James Lee: not ready yet, try again in a moment.")); return; }
        gardes_ = {};
        gardeFaits_ = l.Faits() + 1;
        gardeVisage_ = teteMise_ ? teteMise_ : attendu_;
        for (int g = 0; g < Visage; ++g) {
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

    // A chaque image, apres Look::Suite.
    void Suite(Look& l, const Ref& ped, std::uint32_t now) {
        if (!Same(ped, ped_)) {  // un autre personnage, ou le meme que le jeu a refait
            ped_ = ped;
            depuis_ = quiVu_ = 0;
            enAttente_ = false;
            presse_.fill(-1);
            essais_.fill(0);
            abandon_.fill(false);
            bascules_.fill(0);
            refusees_.clear();
            encore_ = 0;
            repris_ = false;
            notre_ = false;
            faits_ = l.Faits();
            if (!tenir_) attendu_ = 0;
            else if (teteMise_ && !attendu_) AttendreTete(teteMise_);  // le jeu a refait Jason : le visage est a redemander
            teteMise_ = secours_ = 0;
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
            Reprendre(l, ped, now);
        }
        if (faits_ != l.Faits()) {  // un changement vient de finir, le notre ou celui d'une autre ligne du menu
            faits_ = l.Faits();
            portait_ = l.LesPieces();
            if (teteMise_) teteDepuis_ = teteVue_ = now;  // la demande l'a repose avec le reste : de nouveau chaque seconde
            if (l.ToutRemis()) Relacher(l, now);
            else if (!notre_) Adopter(l);
            notre_ = false;
            Rangs(l);
        }
        if (l.EnCours()) return;
        // sans rien a faire, on ne demande meme pas au jeu s'il est occupe
        const bool affaire = tenir_ || rendre_ || enAttente_ || attendu_ || teteMise_ || secours_ || std::any_of(voeux_.begin(), voeux_.end(), [](const Voeu& v) { return v.actif; });
        if (affaire && ((occupe && occupe()) || Mort(ped))) return;
        if (GarderLaTete(l, ped, now)) return;
        if (rendre_) {
            rendre_ = false;
            if (l.Touche(ped)) {
                l.Remettre(ped, now, 0);
                return;
            }
        }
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
        if (tenir_ && now - depuis_ >= kDebut && now - regarde_ >= kRegard) {
            regarde_ = now;
            Regarder(l, ped, now);
            if (l.EnCours()) return;
        }
        // le visage apres le reste : s'il ne veut pas, l'allure est deja mise
        if (attendu_ && (!tenir_ || now - depuis_ >= kDebut) && (!demandee_ || now - demandee_ >= kAttenteTete)) {
            demandee_ = now ? now : 1;
            if (MettreLaTete(l, ped, now)) return;
        }
        if (now - mieux_ >= kMieux) {
            mieux_ = now;
            Mieux(l, ped, now);
        }
    }

private:
    struct Voeu {
        bool actif = false;    // ce look s'en occupe
        bool origine = false;  // ce qu'il portait avant qu'on y touche
        std::vector<Look::Piece> pieces;  // vide : le premier candidat que le jeu connait (la barbe : aucune)
    };
    static constexpr std::uint32_t kToutes = (1u << kGroupes) - 1u;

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
        for (int g = 0; g < Visage; ++g) {
            if (garde) LeVoeu(g) = gardes_[static_cast<std::size_t>(g)];
            else Souhaite(g, {});
        }
        if (LeVoeu(Barbe).actif) barbeOtee_ = false;
        if (gardeVisage_ > 0 && !teteMise_) AttendreTete(gardeVisage_);
    }
    void Retenir(std::uint32_t part, std::uint32_t item, std::uint32_t etat) {
        for (int g = 0; g < Visage; ++g) {
            if (!Dans(LaSorte(g).parties, part)) continue;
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
    bool Ecrire(bool laCase) {
        if (chemin_.empty()) return false;
        std::FILE* f = std::fopen(chemin_.c_str(), "wb");
        if (!f) return false;
        laCase_ = laCase;
        std::fprintf(f, "case %d\n", laCase ? 1 : 0);
        if (gardeVisage_ >= 0) std::fprintf(f, "visage %d\n", gardeVisage_);
        for (int g = 0; g < Visage; ++g) {
            const Voeu& v = gardes_[static_cast<std::size_t>(g)];
            if (v.actif && v.pieces.empty()) std::fprintf(f, "%08X 0 0\n", LaSorte(g).parties.front());
            for (const Look::Piece& p : v.pieces) std::fprintf(f, "%08X %08X %08X\n", p.part, p.item, p.state);
        }
        return std::fclose(f) == 0;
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
            if (Refusee(tete)) continue;
            std::vector<Look::Piece> r;
            for (std::uint32_t h : {tete, u.yeux, u.sourcils, u.cils})
                if (const Look::Item* i = l.Trouver(h)) r.push_back(Piece(l, *i, Visage));
            if (r.size() == 4) return r;
        }
        return {};
    }

    // ------------------------------------------------------------- le visage
    void AttendreTete(int k) {
        attendu_ = k;
        demandee_ = 0;
        dite_ = false;
        lignes_[Visage].rang = k;  // la ligne montre ce qu'on attend
        change_ = true;
    }
    // Le visage attendu, des que le jeu l'a. Sinon on le dit une fois, et on redemande dans trois secondes.
    bool MettreLaTete(Look& l, const Ref& ped, std::uint32_t now) {
        const UnVisage& u = kVisages[static_cast<std::size_t>(attendu_ - 1)];
        std::vector<Look::Piece> p;  // quatre petites questions, avant de relire toute la base
        if ((Look::Connu(u.tetes[0]) || Look::Connu(u.tetes[1])) && Look::Connu(u.yeux) && Look::Connu(u.sourcils) && Look::Connu(u.cils) && l.LireTout()) p = UneTete(l, u);
        if (p.empty()) {
            if (!dite_) dire(Dit("James Lee : le jeu n'a pas encore chargé ce visage : je réessaie en ville.", "James Lee: the game has not loaded this face yet: I will try again in town."));
            dite_ = true;
            return false;
        }
        const int k = attendu_;
        attendu_ = 0;
        teteAvant_ = teteMise_;
        voeuAvant_ = LeVoeu(Visage);
        Souhaite(Visage, std::move(p));
        if (!LeVoeu(Barbe).actif) {  // la barbe en relief est faite pour la tete de Jason : elle part avec elle
            Souhaite(Barbe, {});
            barbeOtee_ = true;
        }
        std::vector<int> groupes{Visage};
        if (barbeOtee_) groupes.push_back(Barbe);
        teteMise_ = k;
        secours_ = 0;
        doute_ = false;
        teteDepuis_ = teteVue_ = now;
        if (!Appliquer(l, ped, now, groupes, false) && !EnPlace(Visage, l.LesPieces())) {  // illisible en ce moment : dans trois secondes
            VisageDAvant();
            attendu_ = k;
        }
        return true;
    }
    // Ce visage n'a pas pris : celui d'avant est toujours porte. Si c'etait deja un visage jeune, sa garde reprend.
    void VisageDAvant() {
        teteMise_ = teteAvant_;
        LeVoeu(Visage) = voeuAvant_;
        if (teteMise_) return;
        secours_ = kSecours;  // verifie dans une seconde que c'est bien celui de Jason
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
    // Le jeu a refait Jason, ou l'a charge d'une sauvegarde, et il porte deja un visage jeune : sa garde reprend. Sans tete ou sans yeux
    // (le jeu n'a plus la piece), le sien revient dans une seconde, si c'est toujours vrai.
    void Reprendre(Look& l, const Ref& ped, std::uint32_t now) {
        const std::vector<std::uint32_t>& parties = LaSorte(Visage).parties;  // la tete, puis les yeux
        const Look::Piece* tete = l.Porte(parties[0]);
        if (tete && !Proposee(tete->item)) return;
        SonVisage(l, ped);
        teteDepuis_ = teteVue_ = now;
        doute_ = false;
        if (!tete || !l.Porte(parties[1])) { secours_ = kSecours; return; }
        for (std::size_t k = 0; k < kVisages.size(); ++k)
            if (kVisages[k].tetes[0] == tete->item || kVisages[k].tetes[1] == tete->item) teteMise_ = static_cast<int>(k) + 1;
        if (attendu_ == teteMise_) attendu_ = 0;
        Voeu v;
        v.actif = true;
        for (std::uint32_t h : parties)
            if (const Look::Piece* p = l.Porte(h)) v.pieces.push_back(*p);
        LeVoeu(Visage) = std::move(v);
        const std::vector<Look::Piece>& w = l.LesPieces();
        if (!LeVoeu(Barbe).actif && std::none_of(w.begin(), w.end(), [](const Look::Piece& p) { return Dans(LaSorte(Barbe).parties, p.part); })) {
            Souhaite(Barbe, {});  // elle etait partie avec le visage : elle reviendra avec lui
            barbeOtee_ = true;
        }
        Rang(l, Visage);
        change_ = true;
    }
    static bool Proposee(std::uint32_t tete) {
        return std::any_of(kVisages.begin(), kVisages.end(), [&](const UnVisage& u) { return u.tetes[0] == tete || u.tetes[1] == tete; });
    }
    // Chaque seconde pendant dix secondes, puis toutes les cinq : le visage est-il encore porte, et connu du jeu ? Sinon celui de Jason
    // revient tout de suite, dans la meme demande : jamais de personnage sans tete.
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
        if (connu) return false;
        noter(std::string("trainer: james : le visage a disparu (") + (porte ? "encore porte, plus connu)" : "plus porte)"));
        dire(porte ? Dit("James Lee : ce visage n'est plus chargé, celui de Jason revient.", "James Lee: this face is no longer loaded, Jason's comes back.")
                   : Dit("James Lee : le jeu a repris ce visage, celui de Jason revient.", "James Lee: the game took this face back, Jason's returns."));
        const int k = teteMise_;
        teteMise_ = 0;
        secours_ = kSecours;
        RendreLaTete(l, ped, now, true);
        if (tenir_ && ++tetesPerdues_ < kEssais) {  // la case le redemande, trois fois au plus ; la phrase est deja dite
            AttendreTete(k);
            demandee_ = now ? now : 1;
            dite_ = true;
        }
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
    // Une meilleure piece est arrivee, ou celle qu'il porte n'est plus connue : on change, si le joueur n'a rien choisi lui-meme. Une
    // partie a la fois, chacune est donc revue toutes les cinq secondes.
    void Mieux(Look& l, const Ref& ped, std::uint32_t now) {
        tour_ = tour_ < Coiffure || tour_ >= Chaussures ? static_cast<int>(Coiffure) : tour_ + 1;
        const std::size_t k = static_cast<std::size_t>(tour_);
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
        if (!silence) dire(Dit("James Lee : un instant…", "James Lee: one moment…"));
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
        std::vector<int> demandesDe;  // les groupes vraiment demandes
        for (const Look::Swap& s : demandes)
            if (!Contient(demandesDe, s.groupe)) demandesDe.push_back(s.groupe);
        bool rien = non.size() >= demandesDe.size();
        if (secours_ && non.empty()) secours_ = std::max(secours_, 2);  // le visage de Jason est rendu : reverifie dans une seconde, puis la barbe
        if (rien && !l.Raison().empty()) {  // rien n'est parti, et aucune de ces pieces n'y est pour rien
            if (Contient(non, Visage) && !LeVoeu(Visage).origine) VisageDAvant();
            if (!silence) dire(l.Raison());
            return;
        }
        for (const Look::Swap& s : demandes) {  // une piece refusee : le bouton, la case et l'amelioration passent a la suivante de la liste
            if (!s.add || !Contient(non, s.groupe) || LeVoeu(s.groupe).origine || Refusee(s.add)) continue;
            refusees_.push_back(s.add);
            const std::vector<std::uint32_t>& c = LaSorte(s.groupe).voulus;
            const Voeu& v = LeVoeu(s.groupe);
            if (!v.actif || !v.pieces.empty() || std::none_of(c.begin(), c.end(), [&](std::uint32_t h) { return !Refusee(h) && l.Trouver(h); })) continue;
            encore_ |= 1u << s.groupe;
            encoreMuet_ = silence;
        }
        for (int g : non) {
            if (g == Visage && !LeVoeu(g).origine) {  // le jeu refuse ce visage : celui d'avant n'a pas bouge, ni la barbe
                const int k = teteMise_;
                VisageDAvant();
                rien = true;
                if (k && !UneTete(l, kVisages[static_cast<std::size_t>(k - 1)]).empty()) {  // l'autre version de la meme personne, dans trois secondes
                    AttendreTete(k);
                    demandee_ = teteVue_;
                }
            }
            std::string nom;  // le nom clair de la piece, quand on le connait
            for (const Look::Swap& s : demandes)
                if (s.groupe == g && s.add && nom.empty()) nom = l.NomClair(s.add);
            manque += (manque.empty() ? "" : ", ") + std::string(Dit(LaSorte(g).fr, LaSorte(g).en)) + (nom.empty() ? "" : " (" + nom + ")");
        }
        if (!manque.empty()) {
            if (silence) return;  // le journal le dit deja (Look::Refuser)
            std::string s = (rien ? Dit("James Lee : le jeu refuse : ", "James Lee: the game refuses: ")
                                  : Dit("James Lee : c'est mis, mais le jeu refuse : ", "James Lee: done, but the game refuses: ")) + manque + ".";
            if (!absents.empty()) s += Dit(" Pas chargé : ", " Not loaded: ") + Noms(absents) + ".";
            dire(s);
            return;
        }
        if (!silence) dire(absents.empty() ? std::string(Dit("James Lee : c'est mis.", "James Lee: done.")) : PasCharge(absents));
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
                attendu_ = 0;
                if (rang > 0) {  // il se met des que le jeu l'a ; un nouveau clic oublie un ancien refus
                    const UnVisage& u = kVisages[static_cast<std::size_t>(rang - 1)];
                    refusees_.erase(std::remove_if(refusees_.begin(), refusees_.end(), [&](std::uint32_t h) { return h == u.tetes[0] || h == u.tetes[1]; }), refusees_.end());
                    AttendreTete(rang);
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
            if (!i) Souhaite(g, {}, true);
            else Souhaite(g, {Piece(l, *i, g)});
            groupes.push_back(g);
            if (g != Teinte) continue;
            const std::uint32_t s = i ? Assorti(l, *i) : 0;  // les sourcils suivent les cheveux, quand la meme teinte existe
            const Look::Item* k = s ? l.Trouver(s) : nullptr;
            if (i && !k) continue;
            if (k) Souhaite(Sourcils, {Piece(l, *k, Sourcils)});
            else Souhaite(Sourcils, {}, true);
            groupes.push_back(Sourcils);
        }
        if (!groupes.empty()) Appliquer(l, ped, now, groupes, false);
    }
    // La teinte de sourcils qui porte la meme valeur que cette teinte de cheveux.
    static std::uint32_t Assorti(const Look& l, const Look::Item& cheveux) {
        const std::uint32_t v = l.Teinte(cheveux);
        if (!v) return 0;
        for (const Look::Item& i : l.Tout())
            if (i.part == kTeinteSourcils && l.Teinte(i) == v) return i.item;
        return 0;
    }

    // Une fois par seconde au plus : le jeu l'a-t-il rhabille ? Trois essais par partie, puis on le dit et on n'insiste plus.
    void Regarder(Look& l, const Ref& ped, std::uint32_t now) {
        const std::vector<Look::Piece> w = Look::Porter(ped);
        if (w.empty()) return;
        std::vector<int> groupes;
        std::string trop;
        for (int g = 0; g < kGroupes; ++g) {
            const std::size_t k = static_cast<std::size_t>(g);
            if (!voeux_[k].actif || abandon_[k] || g == Visage) continue;  // le visage a sa propre garde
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
        if (teteMise_ && !Dedans(l.LesPieces(), LeVoeu(Visage).pieces.empty() ? 0 : LeVoeu(Visage).pieces.front().item)) {
            teteMise_ = 0;  // une autre tete choisie dans la liste generale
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
        for (Voeu& v : voeux_) v = Voeu{};
        attendu_ = teteMise_ = secours_ = 0;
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
            x.textes.emplace_back("Jason");
            for (std::size_t k = 0; k < kVisages.size(); ++k) {
                x.pieces.push_back(kVisages[k].tetes[0]);
                x.textes.push_back(Dit("Jeune ", "Young ") + std::to_string(k + 1) + Dit(" (à l'essai)", " (trial)"));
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
            x.textes.push_back(sien + Dit(" (comme avant)", " (as before)"));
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
                const int ra = g == Teinte ? l.RangRose(tous[a]) : 0, rb = g == Teinte ? l.RangRose(tous[b]) : 0;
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
        if (g == Visage) { x.rang = attendu_ ? attendu_ : teteMise_; return; }  // le dernier demande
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
    std::vector<std::uint32_t> refusees_;  // les pieces que le jeu a refusees a ce personnage
    std::vector<Look::Piece> portait_;     // ce que portait le dernier Jason vu, jason_
    std::uint32_t encore_ = 0;             // les groupes dont la piece suivante est a essayer
    std::uint32_t gardeFaits_ = 0;         // Look::Faits() + 1 quand « Garder ce look » a ete dit
    std::string chemin_;
    Ref ped_{}, jason_{};
    std::size_t taille_ = 0;
    std::uint32_t qui_ = 0, quiVu_ = 0, depuis_ = 0, regarde_ = 0, presseDepuis_ = 0, aRefaire_ = 0, faits_ = 0, mieux_ = 0;
    std::uint32_t demandee_ = 0, teteDepuis_ = 0, teteVue_ = 0;
    int tour_ = 0, secours_ = 0, tetesPerdues_ = 0;
    int attendu_ = 0, teteMise_ = 0, teteAvant_ = 0, gardeVisage_ = -1;  // un visage : 1, 2... ; 0 : celui de Jason ; -1 : pas de choix garde
    Voeu voeuAvant_{};
    bool dite_ = false, barbeOtee_ = false, doute_ = false, repris_ = false, encoreMuet_ = false, duLauncher_ = false, vivant_ = false;
    bool tenir_ = false, laCase_ = false, rendre_ = false, relachee_ = false, premier_ = false, notre_ = false;
    bool enAttente_ = false, change_ = false, en_ = false;
};

}  // namespace trainer::hnh
