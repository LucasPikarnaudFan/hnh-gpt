// HNH : l'allure de James Lee (samples/trainer/hnh_james.hpp) et les noms de la garde-robe (hnh_garde.hpp), sans le jeu. Inclus par
// trainer_tests.cpp, dont il prend le jeu imite.
#pragma once

namespace jam {

using trainer::hnh::James;
using trainer::hnh::Look;
namespace garde = trainer::hnh::garde;

std::uint32_t M(const char* mot) { return trainer::HashName32(mot); }
constexpr std::uint32_t kTete = 0x1FFA54DCu, kYeux = 0x90355D25u, kSourcils = 0x025F155Au, kCils = 0x5D08BCE5u, kBarbe = 0x1F9F4954u, kCheveux = 0xE2E1E38Bu,
                        kChemise = 0x27B29C32u, kPantalon = 0xA6FB1D31u, kSouliers = 0xF2180BBEu, kTeinteDuSien = 0xBDBFEF4Du, kPeau = 0x3D95302Fu;
constexpr std::uint32_t kRideau = 0xE77F53FCu, kMieux = 0x9109CE55u, kRose = 0x48A1C06Fu, kSourcilsRoses = 0x388E78B9u, kSweat = 0xE9FBD290u, kChino = 0xEF1F4807u,
                        kPerles = 0x5A5DABECu, kBaskets = 0x0A233319u, kJeune = 0x014D4878u, kFemme = 0x00F0F0F0u;

// La garde-robe de Jason en petit : ce qu'il porte, les pieces du look, une piece de femme. Le jeu n'a pas encore la meilleure coiffure
// ni la tete jeune : les essais les ajoutent (Ajoute) ou les retirent (Retire) en route, comme lui.
struct Penderie : FauxJeu {
    std::vector<garde::Etiquette> dites;
    std::uint32_t refuse = 0, refuseAussi = 0;  // des pieces dont le jeu ne veut pas
    using Mots = std::vector<std::pair<std::uint32_t, std::uint32_t>>;
    void Ajoute(std::uint32_t h, std::uint32_t partie, const Mots& mots = {}) {
        L::Item i;
        i.item = h;
        i.part = partie;
        i.state = L::kBase;
        i.states = 1;
        base.push_back(i);
        for (const auto& m : mots) dites.push_back({h, m.first, m.second});
    }
    void Retire(std::uint32_t h) {
        base.erase(std::remove_if(base.begin(), base.end(), [h](const L::Item& i) { return i.item == h; }), base.end());
    }
    void Porte(std::uint32_t h, std::uint32_t partie, const Mots& mots = {}) {
        Ajoute(h, partie, mots);
        porte.push_back({h, L::kBase, partie, 1});
    }
    Penderie() {
        using V = std::vector<std::uint64_t>;
        const std::uint32_t style = garde::kStyle, couleur = garde::kCouleur, qui = garde::kQui, teinte = garde::kTeinte;
        base.clear();
        porte.clear();
        Porte(kPeau, trainer::hnh::kCorps);
        Porte(kTete, M("heads"));
        Porte(kYeux, M("eyes"));
        Porte(kSourcils, M("brows"));
        Porte(kCils, M("lashes"));
        Porte(kBarbe, M("beard"));
        Porte(kCheveux, M("hair"), {{style, M("crew")}, {qui, garde::kHomme}});
        Porte(kTeinteDuSien, trainer::hnh::kTeinteSourcils);
        Porte(kChemise, M("shirts"), {{style, M("casual")}, {couleur, M("olive")}, {qui, garde::kHomme}});
        Porte(kPantalon, M("pants"), {{style, M("jeans")}, {couleur, M("blue")}, {qui, garde::kHomme}});
        Porte(kSouliers, M("shoes"), {{style, M("sneakers")}, {couleur, M("black")}});
        Ajoute(kRideau, M("hair"), {{style, M("curtains")}, {qui, garde::kHomme}});
        Ajoute(kFemme, M("hair"), {{style, M("ponytail")}, {qui, garde::kFemme}});
        Ajoute(kRose, M("haircolor"), {{teinte, M("hair")}, {teinte, 0x246A51F9u}});
        Ajoute(0x00000BBBu, M("haircolor"), {{teinte, M("hair")}, {teinte, 0x12345678u}});
        Ajoute(kSourcilsRoses, trainer::hnh::kTeinteSourcils, {{teinte, M("brows")}, {teinte, 0x246A51F9u}});
        Ajoute(kSweat, M("sweatshirts"), {{style, M("crewneck")}, {couleur, M("cream")}, {qui, garde::kHomme}});
        Ajoute(kChino, M("pants"), {{style, M("chinos")}, {couleur, M("pink")}, {qui, garde::kHomme}});
        Ajoute(kPerles, M("necklaces"), {{style, M("bead")}});
        Ajoute(kBaskets, M("shoes"), {{style, M("sneakers")}, {couleur, M("white")}});
        Ajoute(0x672ED8CEu, M("eyes"));
        Ajoute(0x6894377Cu, M("brows"));
        Ajoute(0x4A5DE794u, M("lashes"));
        g_results[H("VI_GET_PLAYER_CHARACTER_HASH")] = {trainer::hnh::kJason};
        g_bound.insert(H("HNH_LOOK_PART_TAGS"));
        g_faux[H("HNH_LOOK_PART_TAGS")] = [this](const V& a) -> std::uint64_t {
            std::uint64_t n = 0;
            for (const garde::Etiquette& e : dites) {
                const L::Item* i = Cherche(e.item);
                if (!i || i->part != a[0]) continue;
                if (n < a[4]) Mettre(a[3] + n * sizeof(e), &e, sizeof(e));
                ++n;
            }
            return n;
        };
        g_faux[H("HNH_LOOK_TAGS")] = [](const V& a) -> std::uint64_t {  // le corps porte : un homme
            if (a[0] != kPeau) return 0;
            const std::uint32_t t[2] = {garde::kSexe, garde::kHomme};
            Mettre(a[1], t, sizeof(t));
            return 1;
        };
        g_faux[H("HNH_LOOK_STATES")] = [this](const V& a) -> std::uint64_t {
            if (!Cherche(static_cast<std::uint32_t>(a[0]))) return static_cast<std::uint32_t>(-1);  // le jeu ne le connait pas en ce moment
            const std::uint32_t etat = L::kBase;
            Mettre(a[1], &etat, sizeof(etat));
            return 1;
        };
        const auto ajouter = g_faux[H("_0x702229C7017811F7")];
        g_faux[H("_0x702229C7017811F7")] = [this, ajouter](const V& a) -> std::uint64_t {
            const auto h = static_cast<std::uint32_t>(a[1]);
            return h == refuse || h == refuseAussi ? 0 : ajouter(a);
        };
        const auto poser = g_faux[H("HNH_LOOK_PLACE")];
        g_faux[H("HNH_LOOK_PLACE")] = [this, poser](const V& a) -> std::uint64_t {
            int tetes = 0;
            for (const L::Piece& p : demande) tetes += p.part == M("heads") ? 1 : 0;
            CHECK(tetes == 1);  // jamais sans tete, jamais deux
            return poser(a);
        };
    }
    bool Allure() const {  // tout le look est mis
        return Element(M("beard")) == 0 && Element(M("hair")) == kRideau && Element(M("haircolor")) == kRose && Element(trainer::hnh::kTeinteSourcils) == kSourcilsRoses &&
               Element(M("shirts")) == 0 && Element(M("sweatshirts")) == kSweat && Element(M("pants")) == kChino && Element(M("necklaces")) == kPerles &&
               Element(M("shoes")) == kBaskets;
    }
    bool Comme() const {  // tout est comme au debut
        return Element(M("beard")) == kBarbe && Element(M("hair")) == kCheveux && Element(M("haircolor")) == 0 && Element(trainer::hnh::kTeinteSourcils) == kTeinteDuSien &&
               Element(M("shirts")) == kChemise && Element(M("sweatshirts")) == 0 && Element(M("pants")) == kPantalon && Element(M("necklaces")) == 0 &&
               Element(M("shoes")) == kSouliers && Element(M("heads")) == kTete;
    }
    bool Jeune() const {
        return Element(M("heads")) == kJeune && Element(M("eyes")) == 0x672ED8CEu && Element(M("brows")) == 0x6894377Cu && Element(M("lashes")) == 0x4A5DE794u;
    }
};

struct Partie {
    Fixture fx;
    Penderie j;
    Partie() { Images(13, 250); Images(14); }  // la premiere lecture, puis une liste par image
    void Images(int combien, std::uint32_t ms = 16) { for (int k = 0; k < combien; ++k) fx.Frame(ms); }
    void Poser() { fx.Frame(); fx.Frame(600); fx.Frame(); }
    trainer::Feature& O(const char* id) { return *fx.t.Find(id); }
    bool Dit(const char* mots) const { return fx.t.Notice().find(mots) != std::string::npos; }
    // Une ligne du menu, sur la piece dont le texte commence ainsi.
    bool Choisir(const char* id, const std::string& debut) {
        trainer::Feature& f = O(id);
        for (std::size_t k = 0; k < f.options.size(); ++k) {
            if (f.options[k].rfind(debut, 0) != 0) continue;
            f.i = static_cast<int>(k);
            return fx.t.Activate(f);
        }
        return false;
    }
};

// Les tables : rien en double, tout se retrouve ; et les noms qu'on en fait.
void Noms() {
    std::set<std::pair<std::uint32_t, std::uint32_t>> styles;
    for (const auto& s : garde::kStyles) {
        CHECK(styles.insert({M(s.partie), M(s.mot)}).second && s.fr[0] && s.en[0]);
        CHECK(garde::LeStyle(M(s.partie), M(s.mot)) == &s && trainer::hnh::RangDePartie(M(s.partie)) >= 0);
    }
    std::set<std::uint32_t> mots;
    for (const auto& c : garde::kCouleurs) CHECK(mots.insert(M(c.mot)).second && garde::Cherche(garde::kCouleurs, M(c.mot)) == &c);
    for (const auto& m : garde::kMotifs) CHECK(mots.insert(M(m.mot)).second && garde::Cherche(garde::kMotifs, M(m.mot)) == &m);
    std::set<std::string> familles;
    for (const auto& f : garde::kFamilles) CHECK(familles.insert(f.fr).second);
    std::uint32_t avant = 0;
    for (const auto& t : garde::kTeintes) {
        CHECK(t.valeur > avant && t.famille < std::size(garde::kFamilles) && garde::LaTeinte(t.valeur) == &t);  // rangees : on cherche par moities
        avant = t.valeur;
    }
    const auto nom = [](const char* partie, const char* style, const char* couleur, const char* motif = "") {
        garde::Dites d{{garde::kQui, garde::kHomme}, {garde::kStyle, M(style)}};
        if (couleur[0]) d.emplace_back(garde::kCouleur, M(couleur));
        if (motif[0]) d.emplace_back(garde::kMotif, M(motif));
        return garde::Nom(M(partie), d);
    };
    CHECK(nom("pants", "chinos", "pink") == "Chino rose" && nom("sweatshirts", "crewneck", "cream") == "Sweat ras du cou crème");
    CHECK(nom("shoes", "sneakers", "white") == "Baskets blanches" && nom("shirts", "casual", "green", "striped") == "Chemise verte à rayures");
    CHECK(nom("hair", "curtains", "") == "Coiffure rideau" && nom("necklaces", "multi", "gold") == "Plusieurs colliers dorés");
    CHECK(nom("pants", "mot inconnu", "pink").empty() && nom("hair", "chinos", "pink").empty() && garde::Nom(M("pants"), {}).empty());
    const garde::Dites rose{{garde::kTeinte, M("hair")}, {garde::kTeinte, 0x246A51F9u}};
    CHECK(garde::Nom(M("haircolor"), rose) == "Teinte rose 1" && garde::Teinte(M("haircolor"), rose) == 0x246A51F9u && garde::Teinte(M("hair"), rose) == 0);
    CHECK(garde::RangRose(0x246A51F9u) == 0 && garde::RangRose(0x568C1BFBu) == 1 && garde::RangRose(0x799A6C85u) == 2 && garde::RangRose(0x12345678u) == 99);
    trainer::hnh::anglais = true;
    CHECK(nom("pants", "chinos", "pink") == "Pink chinos" && nom("shoes", "sneakers", "white") == "White sneakers" && nom("tshirts", "crewneck", "black") == "Black T-shirt");
    CHECK(nom("shirts", "casual", "green", "striped") == "Green shirt, striped" && garde::Nom(M("haircolor"), rose) == "Tint: rose 1");
    trainer::hnh::anglais = false;
    CHECK(Look::Numeroter({"Chino rose", "", "Chino rose", "Jean noir"}) == (std::vector<std::string>{"Chino rose, n° 1 sur 2", "n° 2 sur 4", "Chino rose, n° 2 sur 2", "Jean noir"}));
    CHECK(trainer::hnh::kJason == M("player_jason") && trainer::hnh::kLucia == M("player_lucia") && trainer::hnh::kCorpsDeJason == kPeau);
}

// La liste generale : seulement ce qui va a un homme ; ce qui n'a pas d'etiquette va aux deux ; les noms a la place des numeros.
void Filtre() {
    Partie p;
    CHECK(p.Choisir("look.part", "Cheveux"));
    CHECK(p.O("look.item").options == (std::vector<std::string>{"Coupe en brosse (le tien)", "Coiffure rideau"}));
    CHECK(p.Choisir("look.part", "Chaussures"));
    CHECK(p.O("look.item").options == (std::vector<std::string>{"Baskets noires (le tien)", "Baskets blanches"}));
    // les lignes James Lee : « comme avant », puis les candidats, puis le reste ; les roses d'abord
    CHECK(p.O("james.hair").options == (std::vector<std::string>{"Coupe en brosse (comme avant)", "Coiffure rideau", "Coupe en brosse"}));
    CHECK(p.O("james.tint").options == (std::vector<std::string>{"Rien (comme avant)", "Teinte rose 1", "n° 2 sur 2"}));
    CHECK(p.O("james.face").options == (std::vector<std::string>{"Jason", "Jeune 1 (à l'essai)", "Jeune 2 (à l'essai)"}) && p.O("james.face").i == 0);
    CHECK(p.O("james.shoes").i == 2 && !p.O("james.wear").cachee && !p.O("look.james").on);
}

// Le bouton : la liste des echanges, en une seule demande ; le visage ne bouge pas ; puis tout revient.
void Bouton() {
    Partie p;
    CHECK(p.fx.t.Activate("james.wear") && p.Dit("un instant") && p.j.ouvertes == 1);
    std::set<std::uint64_t> otes, mis;
    for (const Call& c : g_calls) {
        if (c.hash == H("_0x015459341C6A1F83")) otes.insert(c.args[1] & 0xFFFFFFFFu);
        if (c.hash == H("_0x702229C7017811F7")) { mis.insert(c.args[1] & 0xFFFFFFFFu); CHECK(c.args[1] >> 32 == Look::kBase); }
    }
    CHECK(otes == (std::set<std::uint64_t>{kBarbe, kCheveux, kTeinteDuSien, kChemise, kPantalon, kSouliers}));
    CHECK(mis == (std::set<std::uint64_t>{kRideau, kRose, kSourcilsRoses, kSweat, kChino, kPerles, kBaskets}));
    p.Poser();
    CHECK(p.j.Allure() && p.j.Element(M("heads")) == kTete && p.j.poses == 1 && p.j.ouvertes == 0 && p.Dit("c'est mis"));
    CHECK(p.O("james.hair").i == 1 && p.O("james.pants").options[static_cast<std::size_t>(p.O("james.pants").i)] == "Chino rose");
    CHECK(p.fx.t.Activate("james.wear") && p.Dit("déjà mis") && p.j.poses == 1);
    CHECK(p.fx.t.Activate("james.back"));
    p.Poser();
    CHECK(p.j.Comme() && p.Dit("remis comme avant") && p.j.ouvertes == 0);
    // une ligne : le dernier clic seulement, un instant apres ; la teinte des sourcils suit celle des cheveux
    CHECK(p.Choisir("james.tint", "n° 2") && p.Choisir("james.tint", "Teinte rose 1") && p.j.poses == 2);
    p.fx.Frame(400);
    p.Poser();
    CHECK(p.j.poses == 3 && p.j.Element(M("haircolor")) == kRose && p.j.Element(trainer::hnh::kTeinteSourcils) == kSourcilsRoses && p.j.Element(M("hair")) == kCheveux);
}

// Une piece refusee n'empeche pas les autres, et la phrase la nomme.
void Refus() {
    Partie p;
    p.j.refuse = kBaskets;
    CHECK(p.fx.t.Activate("james.wear"));
    p.Poser();
    CHECK(p.j.Element(M("shoes")) == kSouliers && p.j.Element(M("pants")) == kChino && p.j.Element(M("sweatshirts")) == kSweat && p.j.Element(M("beard")) == 0);
    CHECK(p.fx.t.Notice() == "James Lee : c'est mis, mais le jeu refuse : chaussures (Baskets blanches)." && p.j.ouvertes == 0);
    p.j.refuse = 0;
    CHECK(p.fx.t.Activate("james.back"));
    p.Poser();
    CHECK(p.j.Comme());
}

// « Tout comme avant » : une piece que le jeu n'a plus n'empeche pas les autres de revenir ; ce qu'il a deja remis lui-meme ne gene pas.
void Retour() {
    {
        Partie p;
        CHECK(p.fx.t.Set("look.james", true));
        p.Images(40, 500);
        CHECK(p.j.Allure());
        p.j.refuse = kChemise;
        CHECK(p.fx.t.Activate("james.back") && p.Dit("un instant"));
        p.Poser();
        CHECK(p.fx.t.Notice() == "Apparence : remis comme avant, mais le jeu refuse : Haut (Chemise olive). Réessaie dans un instant.");
        CHECK(p.j.Element(M("sweatshirts")) == kSweat && p.j.Element(M("shirts")) == 0 && p.j.Element(M("hair")) == kCheveux && p.j.Element(M("beard")) == kBarbe);
        p.Images(20, 500);
        CHECK(!p.O("look.james").on && p.j.Element(M("hair")) == kCheveux);  // la case ne le rhabille pas
        p.j.refuse = 0;
        CHECK(p.fx.t.Activate("james.back"));
        p.Poser();
        CHECK(p.j.Comme() && p.Dit("remis comme avant.") && p.j.ouvertes == 0);
    }
    {  // le jeu a deja remis ses chaussures
        Partie p;
        CHECK(p.fx.t.Activate("james.wear"));
        p.Poser();
        for (auto& w : p.j.porte)
            if (w.item == kBaskets) w = {kSouliers, Look::kBase, M("shoes"), 1};
        CHECK(p.fx.t.Activate("james.back"));
        p.Poser();
        CHECK(p.j.Comme() && p.Dit("remis comme avant."));
    }
    {  // la pose de l'ensemble est refusee : un endroit apres l'autre, puis une phrase ; le visage jeune, lui, est redemande
        Partie p;
        p.j.Ajoute(kJeune, M("heads"));
        CHECK(p.fx.t.Activate("james.wear"));
        p.Poser();
        CHECK(p.Choisir("james.face", "Jeune 1"));
        p.Images(40, 100);
        CHECK(p.j.Allure() && p.j.Jeune());
        p.j.pose = false;
        CHECK(p.fx.t.Activate("james.back"));
        p.Images(40, 100);
        CHECK(p.Dit("rien voulu remettre") && p.j.Allure() && p.j.Jeune() && p.j.ouvertes == 0);
        p.j.pose = true;
        p.j.refuse = kTete;
        CHECK(p.fx.t.Activate("james.back"));
        p.Poser();
        CHECK(p.j.Element(M("hair")) == kCheveux && p.j.Element(M("heads")) == kJeune && p.Dit("mais le jeu refuse : "));
        p.j.refuse = 0;
        p.Images(12, 500);
        CHECK(p.j.Comme() && p.j.Element(M("eyes")) == kYeux);
    }
}

// Une piece portee que le jeu a « oubliee » (il range ses vetements pendant la partie) : il ne la recopie plus dans une demande, et ne
// sait plus l'enlever. Rien ne doit disparaitre pour autant, et tout doit pouvoir revenir.
void Oubliees() {
    const auto habille = [](Partie& p) {
        CHECK(p.fx.t.Activate("james.wear"));
        p.Poser();
        CHECK(p.j.Allure());
    };
    {  // « Tout comme avant » : tout revient
        Partie p;
        habille(p);
        p.j.Retire(kSweat);
        p.j.Retire(kChino);
        CHECK(p.fx.t.Activate("james.back"));
        p.Poser();
        CHECK(p.j.Comme() && p.fx.t.Notice() == "Apparence : remis comme avant." && p.j.ouvertes == 0);
    }
    {  // un autre changement : sa chemise revient a la place du sweat oublie, le torse n'est jamais vide
        Partie p;
        habille(p);
        p.j.Retire(kSweat);
        CHECK(p.Choisir("james.hair", "Coupe en brosse (comme avant)"));
        p.fx.Frame(400);
        p.Poser();
        CHECK(p.j.Element(M("hair")) == kCheveux && p.j.Element(M("sweatshirts")) == 0 && p.j.Element(M("shirts")) == kChemise && p.j.Element(M("pants")) == kChino);
    }
    {  // une autre piece de la liste est la : elle prend la place toute seule
        Partie p;
        habille(p);
        p.j.Retire(kSweat);
        p.j.Ajoute(0x488790C6u, M("sweatshirts"), {{garde::kStyle, M("crewneck")}, {garde::kQui, garde::kHomme}});
        p.Images(40, 500);
        CHECK(p.j.Element(M("sweatshirts")) == 0x488790C6u && p.j.Element(M("shirts")) == 0);
    }
    {  // le visage jeune est oublie, et les cheveux changent au meme moment : celui de Jason revient, une seule tete
        Partie p;
        p.j.Ajoute(kJeune, M("heads"));
        CHECK(p.Choisir("james.face", "Jeune 1"));
        p.Images(40, 100);
        CHECK(p.j.Jeune() && p.j.Element(M("beard")) == 0);
        p.j.Retire(kJeune);
        CHECK(p.Choisir("james.hair", "Coiffure rideau"));
        p.Images(60, 100);
        CHECK(p.j.Element(M("heads")) == kTete && p.j.Element(M("eyes")) == kYeux && p.j.Element(M("hair")) == kRideau && p.j.Element(M("beard")) == kBarbe);
    }
    {  // une piece a lui, qu'on n'a jamais touchee : plutot que de la perdre, on ne pose rien
        Partie p;
        p.j.Retire(kPantalon);
        CHECK(p.Choisir("james.hair", "Coiffure rideau"));
        p.fx.Frame(400);
        p.Poser();
        CHECK(p.j.poses == 0 && p.j.Comme() && p.Dit("a rangé une pièce que tu portes") && p.j.ouvertes == 0);
    }
    {  // le sweat est refuse, et la chemise ne peut pas revenir dans la meme demande : celle-ci est jetee, le reste part dans une neuve
        Partie p;
        p.j.refuse = kSweat;
        p.j.refuseAussi = kChemise;
        CHECK(p.fx.t.Activate("james.wear"));
        p.Poser();
        CHECK(p.j.poses == 1 && p.j.Element(M("shirts")) == kChemise && p.j.Element(M("sweatshirts")) == 0 && p.j.Element(M("hair")) == kRideau && p.j.ouvertes == 0);
    }
    {  // une piece oubliee un court instant seulement : la liste du jeu se refait, le visage reste
        Partie p;
        p.j.Ajoute(kJeune, M("heads"));
        CHECK(p.Choisir("james.face", "Jeune 1"));
        p.Images(40, 100);
        CHECK(p.j.Jeune());
        const int poses = p.j.poses;
        p.j.Retire(kJeune);
        const int questions = Count("HNH_LOOK_STATES");
        for (int k = 0; k < 80 && Count("HNH_LOOK_STATES") == questions; ++k) p.fx.Frame(100);
        CHECK(Count("HNH_LOOK_STATES") > questions);  // le menu a vu qu'elle manque
        p.j.Ajoute(kJeune, M("heads"));
        p.Images(80, 100);
        CHECK(p.j.Jeune() && p.j.poses == poses);
    }
}

// Le jeu refuse la meilleure piece : la suivante de la liste est essayee toute seule, une seule fois.
void Suivante() {
    {
        Partie p;
        p.j.Ajoute(kMieux, M("hair"), {{garde::kStyle, M("curtains")}, {garde::kQui, garde::kHomme}});
        p.j.refuse = kMieux;
        CHECK(p.fx.t.Activate("james.wear"));
        p.Images(40, 100);
        CHECK(p.j.Allure() && p.fx.t.Notice() == "James Lee : c'est mis." && p.j.poses == 2);
        p.Images(40, 500);
        CHECK(p.j.Allure() && p.j.poses == 2);
    }
    {  // la tete de « Jeune 1 » est refusee : l'autre version de la meme personne
        Partie p;
        p.j.Ajoute(kJeune, M("heads"));
        p.j.Ajoute(0xB4072DEDu, M("heads"));
        p.j.refuse = kJeune;
        CHECK(p.Choisir("james.face", "Jeune 1"));
        p.Images(80, 100);
        CHECK(p.j.Element(M("heads")) == 0xB4072DEDu && p.j.Element(M("eyes")) == 0x672ED8CEu && p.O("james.face").i == 1 && p.j.Element(M("beard")) == 0);
    }
}

// Le jeu refait Jason (une mort, un detour par Lucia) : « avant » reste ce qu'il portait au debut, et le visage garde sa garde.
void Refait() {
    const auto refaire = [](Partie& p) {
        g_results[H("PLAYER_PED_ID")] = {0x9999, 0x8888};
        p.Images(14, 250);
        p.Images(14);
    };
    for (const bool parLaGarde : {false, true}) {
        Partie p;
        p.j.Ajoute(kJeune, M("heads"));
        CHECK(p.fx.t.Activate("james.wear"));
        p.Poser();
        CHECK(p.Choisir("james.face", "Jeune 1"));
        p.Images(40, 100);
        CHECK(p.j.Allure() && p.j.Jeune());
        refaire(p);
        CHECK(p.j.Jeune() && p.O("james.face").i == 1);
        if (parLaGarde) p.j.Retire(kJeune);
        else CHECK(p.fx.t.Activate("james.back"));
        p.Images(80, 100);
        CHECK(p.j.Element(M("heads")) == kTete && p.j.Element(M("eyes")) == kYeux && (parLaGarde ? p.j.Allure() : p.j.Comme()));
    }
    for (const bool parLaGarde : {false, true}) {  // une autre partie : le jeu l'a charge avec ce visage, on ne sait plus rien d'avant
        Partie p;
        p.j.Ajoute(kJeune, M("heads"));
        const std::map<std::uint32_t, std::uint32_t> jeune{{kTete, kJeune}, {kYeux, 0x672ED8CEu}, {kSourcils, 0x6894377Cu}, {kCils, 0x4A5DE794u}};
        for (auto& w : p.j.porte)
            if (const auto k = jeune.find(w.item); k != jeune.end()) w.item = k->second;
        p.j.porte.erase(std::remove_if(p.j.porte.begin(), p.j.porte.end(), [](const auto& w) { return w.item == kBarbe; }), p.j.porte.end());
        refaire(p);
        CHECK(p.j.Jeune() && p.O("james.face").i == 1);
        if (parLaGarde) p.j.Retire(kJeune);
        else CHECK(p.Choisir("james.face", "Jason"));
        p.Images(80, 100);
        CHECK(p.j.Comme() && p.j.Element(M("eyes")) == kYeux && p.O("james.face").i == 0);
        CHECK(p.fx.t.Activate("james.back"));  // et rien ne ramene le visage jeune
        p.Images(40, 100);
        CHECK(p.j.Comme() && p.j.Element(M("eyes")) == kYeux);
    }
    for (const bool barbu : {false, true}) {  // une autre partie : le jeu n'avait plus cette tete, il l'a charge sans. La sienne revient seule
        Partie p;
        p.j.porte.erase(std::remove_if(p.j.porte.begin(), p.j.porte.end(), [&](const auto& w) { return w.item == kTete || w.item == kYeux || (w.item == kBarbe && !barbu); }), p.j.porte.end());
        refaire(p);
        p.Images(40, 100);
        CHECK(p.j.Element(M("heads")) == kTete && p.j.Element(M("eyes")) == kYeux && p.j.Element(M("hair")) == kCheveux && p.j.Element(M("shirts")) == kChemise);
        CHECK(p.j.poses == 1 && p.j.ouvertes == 0);
    }
}

// La case : elle met le look, le remet quand le jeu rhabille Jason, trois essais puis une phrase ; decochee, tout revient.
void Case() {
    Partie p;
    CHECK(p.fx.t.Set("look.james", true) && p.j.poses == 0);
    p.Images(40, 500);
    CHECK(p.j.Allure() && p.j.poses == 1 && p.j.Element(M("heads")) == kTete);
    for (auto& w : p.j.porte)
        if (w.item == kSweat) w = {kChemise, Look::kBase, M("shirts"), 1};  // le jeu le rhabille
    p.Images(6, 500);
    CHECK(p.j.Allure() && p.j.poses == 2);
    p.Images(24, 500);
    // le jeu ne veut plus : trois essais, une phrase, et on n'insiste pas
    for (auto& w : p.j.porte)
        if (w.item == kSweat) w = {kChemise, Look::kBase, M("shirts"), 1};
    p.j.garde = true;
    p.Images(80, 500);
    CHECK(p.j.poses == 5 && p.fx.t.Find("look.james")->on);
    int phrases = 0;
    for (const std::string& s : g_log) phrases += s.find("Trois essais") != std::string::npos ? 1 : 0;
    CHECK(phrases == 1);
    p.j.garde = false;
    CHECK(p.fx.t.Set("look.james", false));
    p.Images(4, 600);
    CHECK(p.j.Comme() && p.Dit("remis comme avant"));
    // « Tout comme avant » decoche la case
    CHECK(p.fx.t.Set("look.james", true));
    p.Images(6, 500);
    CHECK(p.j.Allure() && p.fx.t.Activate("james.back"));
    p.Images(4, 600);
    CHECK(p.j.Comme() && !p.O("look.james").on);
    p.Images(10, 500);
    CHECK(p.j.Comme());
    {  // mort : le jeu va le refaire, on attend qu'il soit de nouveau debout
        Partie m;
        CHECK(m.fx.t.Set("look.james", true));
        m.Images(4, 500);
        g_results[H("IS_ENTITY_DEAD")] = {1};
        m.Images(60, 500);
        CHECK(m.j.poses == 0 && m.j.Comme());
        g_results[H("IS_ENTITY_DEAD")] = {0};
        m.Images(6, 500);
        CHECK(m.j.Allure() && m.j.poses == 1);
    }
    {  // et si le jeu repond « mort » depuis toujours, on ne le croit pas
        Partie m;
        g_results[H("IS_ENTITY_DEAD")] = {1};
        CHECK(m.fx.t.Set("look.james", true));
        m.Images(40, 500);
        CHECK(m.j.Allure());
    }
}

// Le visage : on attend que le jeu l'ait, il se met avec ses yeux, ses sourcils et ses cils, et celui de Jason revient s'il disparait.
void Visage() {
    Partie p;
    CHECK(p.Choisir("james.face", "Jeune 1"));
    p.Images(20, 500);
    int phrases = 0;
    for (const std::string& s : g_log) phrases += s.find("pas encore chargé ce visage") != std::string::npos ? 1 : 0;
    CHECK(phrases == 1 && p.j.ouvertes == 0 && p.j.poses == 0 && p.j.Comme() && p.O("james.face").i == 1);
    p.j.Ajoute(kJeune, M("heads"));
    p.Images(10, 500);
    CHECK(p.j.Jeune() && p.j.poses == 1 && p.j.Element(M("beard")) == 0 && p.j.Element(M("shirts")) == kChemise && p.Dit("c'est mis"));
    p.Images(40, 500);
    CHECK(p.j.Jeune() && p.j.poses == 1);
    p.j.Retire(kJeune);  // le jeu le decharge
    p.Images(20, 500);
    CHECK(p.j.Comme() && p.j.Element(M("eyes")) == kYeux && p.j.Element(M("brows")) == kSourcils && p.j.Element(M("lashes")) == kCils && p.j.poses == 2);
    CHECK(p.O("james.face").i == 0);
    // refuse par le jeu : rien ne bouge, la barbe non plus
    p.j.Ajoute(kJeune, M("heads"));
    p.j.refuse = kJeune;
    CHECK(p.Choisir("james.face", "Jeune 1"));
    p.Images(20, 500);
    CHECK(p.j.Comme() && p.j.Element(M("eyes")) == kYeux && p.O("james.face").i == 0 && p.j.poses == 2 && p.fx.t.Notice() == "James Lee : le jeu refuse : visage.");
}

// Deux visages jeunes de suite, et ce que devient la barbe ; un visage refuse, ou un retour refuse, ne laisse jamais une tete sans garde.
void DeuxVisages() {
    constexpr std::uint32_t kAutre = 0x2F192801u;
    const auto pret = [](Partie& p) {
        p.j.Ajoute(kJeune, M("heads"));
        p.j.Ajoute(kAutre, M("heads"));
        p.j.Ajoute(0x177C4114u, M("eyes"));
        p.j.Ajoute(0x794DBB4Eu, M("brows"));
        CHECK(p.Choisir("james.face", "Jeune 1"));
        p.Images(40, 100);
        CHECK(p.j.Jeune() && p.j.Element(M("beard")) == 0);
    };
    {  // Jeune 1, Jeune 2, puis Jason : sa barbe revient avec lui
        Partie p;
        pret(p);
        CHECK(p.Choisir("james.face", "Jeune 2"));
        p.Images(40, 100);
        CHECK(p.j.Element(M("heads")) == kAutre && p.j.Element(M("eyes")) == 0x177C4114u && p.j.poses == 2 && p.O("james.face").i == 2);
        CHECK(p.Choisir("james.face", "Jason"));
        p.Images(40, 100);
        CHECK(p.j.Comme() && p.j.Element(M("eyes")) == kYeux && p.j.poses == 3 && p.O("james.face").i == 0);
    }
    {  // Jeune 2 refuse : Jeune 1 reste, et reste garde a l'oeil ; ses yeux disparaissent, tout Jason revient
        Partie p;
        pret(p);
        p.j.refuse = kAutre;
        CHECK(p.Choisir("james.face", "Jeune 2"));
        p.Images(40, 100);
        CHECK(p.j.Jeune() && p.j.poses == 1 && p.O("james.face").i == 1 && p.fx.t.Notice() == "James Lee : le jeu refuse : visage.");
        p.j.Retire(0x672ED8CEu);
        p.Images(40, 100);
        CHECK(p.j.Comme() && p.j.Element(M("eyes")) == kYeux && p.O("james.face").i == 0 && p.Dit("celui de Jason revient"));
    }
    {  // le jeu refuse d'abord de rendre celui de Jason : redemande jusqu'a ce qu'il revienne, puis la barbe
        Partie p;
        pret(p);
        p.j.refuse = kTete;
        CHECK(p.Choisir("james.face", "Jason"));
        p.Images(60, 500);
        CHECK(p.j.Jeune() && p.j.poses == 1);
        p.j.refuse = 0;
        p.Images(24, 500);
        CHECK(p.j.Comme() && p.j.Element(M("eyes")) == kYeux);
        const int poses = p.j.poses;
        p.Images(40, 500);
        CHECK(p.j.poses == poses && p.j.ouvertes == 0);
    }
    {  // avec le look en plus, la barbe reste partie quand le visage de Jason revient
        Partie p;
        pret(p);
        CHECK(p.fx.t.Activate("james.wear"));
        p.Poser();
        CHECK(p.j.Allure() && p.j.Jeune() && p.Choisir("james.face", "Jason"));
        p.Images(40, 100);
        CHECK(p.j.Allure() && p.j.Element(M("heads")) == kTete);
    }
}

// Une meilleure piece arrive : on change, sauf si le joueur a choisi lui-meme, ou si le jeu l'a rhabille entre-temps.
void Mieux() {
    {
        Partie p;
        CHECK(p.fx.t.Activate("james.wear"));
        p.Images(6, 500);
        CHECK(p.j.Element(M("hair")) == kRideau);
        for (auto& w : p.j.porte)
            if (w.item == kRideau) w = {kCheveux, Look::kBase, M("hair"), 1};
        p.j.Ajoute(kMieux, M("hair"), {{garde::kStyle, M("curtains")}, {garde::kQui, garde::kHomme}});
        p.Images(40, 500);
        CHECK(p.j.Element(M("hair")) == kCheveux && p.j.poses == 1);
    }
    for (const bool choisie : {false, true}) {
        Partie p;
        CHECK(choisie ? p.Choisir("james.hair", "Coiffure rideau") : p.fx.t.Activate("james.wear"));
        p.Images(6, 500);
        CHECK(p.j.Element(M("hair")) == kRideau);
        p.j.Ajoute(kMieux, M("hair"), {{garde::kStyle, M("curtains")}, {garde::kQui, garde::kHomme}});
        p.Images(40, 500);
        CHECK(p.j.Element(M("hair")) == (choisie ? kRideau : kMieux));
    }
}

// Pendant un chargement ou une cinematique, rien ne part ; un autre que Jason : les lignes se cachent.
void Attendre() {
    {  // le jeu ne dit pas un nom connu : le corps de Jason suffit
        Partie q;
        g_results[H("VI_GET_PLAYER_CHARACTER_HASH")] = {0x12345678};
        q.Images(2, 600);
        CHECK(!q.O("james.wear").cachee && q.fx.t.Activate("james.wear") && q.Dit("un instant"));
    }
    Partie p;
    g_results[H("IS_SCREEN_FADED_OUT")] = {1};
    CHECK(p.fx.t.Activate("james.wear") && p.Dit("fin de la cinématique") && p.j.ouvertes == 0);
    g_results.erase(H("IS_SCREEN_FADED_OUT"));
    p.Images(4);
    CHECK(Count("IS_GAMEPLAY_CAM_RENDERING") == 0);  // rien a faire : on ne demande rien au jeu
    g_results[H("IS_GAMEPLAY_CAM_RENDERING")] = {1};
    CHECK(p.fx.t.Set("look.james", true));
    p.fx.Frame();
    g_results[H("IS_GAMEPLAY_CAM_RENDERING")] = {0};
    p.Images(40, 500);
    CHECK(p.j.ouvertes == 0 && p.j.poses == 0 && p.j.Comme());
    g_results[H("IS_GAMEPLAY_CAM_RENDERING")] = {1};
    p.Images(6, 500);
    CHECK(p.j.Allure());
    g_results[H("VI_GET_PLAYER_CHARACTER_HASH")] = {M("player_lucia")};
    p.Images(2, 600);
    CHECK(p.O("james.wear").cachee && p.O("look.james").cachee && !p.O("look.wear").cachee);
    const int poses = p.j.poses;
    CHECK(p.fx.t.Activate("james.wear") && p.Dit("joue d'abord Jason"));
    p.Images(10, 500);
    CHECK(p.j.poses == poses);
    CHECK(p.fx.t.Set("look.james", false));  // « Tout eteindre » pendant qu'on joue Lucia : rendu en revenant a Jason
    p.Images(4, 600);
    CHECK(p.j.Allure());
    g_results[H("VI_GET_PLAYER_CHARACTER_HASH")] = {trainer::hnh::kJason};
    p.Images(6, 600);
    CHECK(p.j.Comme());
}

// Le look garde sur le disque revient au chargement suivant ; la case du launcher essaie aussi le visage.
void Fichier() {
    fen::Dossier d;
    {
        Partie p;
        p.fx.t.SetJamesFile(d.Nom() + "hnh_james.txt");
        CHECK(!p.O("look.james").on && p.fx.t.Activate("james.wear"));
        p.Poser();
        CHECK(p.Choisir("james.shoes", "Baskets noires (comme avant)"));
        p.fx.Frame(400);
        p.Poser();
        CHECK(p.j.Element(M("shoes")) == kSouliers && p.fx.t.Set("look.james", true) && p.fx.t.Activate("james.save") && p.Dit("look gardé"));
        const std::string t = d.Texte("hnh_james.txt");
        CHECK(t.rfind("case 1\nvisage 0\n", 0) == 0 && t.find("44D2709F 0 0\n") != std::string::npos && t.find("D7C6BADD F2180BBE 44E21C90\n") != std::string::npos);
    }
    {
        Partie p;
        p.fx.t.SetJamesFile(d.Nom() + "hnh_james.txt");
        CHECK(p.O("look.james").on);
        p.Images(40, 500);
        CHECK(p.j.Element(M("hair")) == kRideau && p.j.Element(M("shoes")) == kSouliers && p.j.Element(M("beard")) == 0 && p.j.Element(M("heads")) == kTete);
        CHECK(p.fx.t.Set("look.james", false) && d.Texte("hnh_james.txt").rfind("case 0\n", 0) == 0);
    }
    {  // la case du launcher : le look, sans toucher au visage, et rien d'ecrit (il la redonne lui-meme)
        fen::Dossier e;
        Partie p;
        p.fx.t.SetJamesFile(e.Nom() + "hnh_james.txt");
        p.j.Ajoute(kJeune, M("heads"));
        p.fx.t.FromLauncher(true);
        CHECK(p.fx.t.Set("look.james", true));
        p.fx.t.FromLauncher(false);
        p.Images(40, 500);
        CHECK(p.j.Allure() && p.j.Element(M("heads")) == kTete && p.j.Element(M("eyes")) == kYeux && e.Texte("hnh_james.txt").empty());
        CHECK(p.fx.t.Activate("james.save") && p.Dit("il reviendra tout seul"));  // et la decocher dans le launcher suffira
        CHECK(e.Texte("hnh_james.txt").rfind("case 0\n", 0) == 0);
        CHECK(p.fx.t.Set("look.james", false));
        p.Images(4, 600);
        CHECK(p.j.Comme());
    }
    fen::Dossier e;
    {  // la case du menu : ce qu'il a choisi s'ecrit, et revient a la partie suivante
        Partie p;
        p.fx.t.SetJamesFile(e.Nom() + "hnh_james.txt");
        CHECK(p.Choisir("james.tint", "Teinte rose 1"));
        p.fx.Frame(400);
        p.Poser();
        CHECK(p.fx.t.Set("look.james", true));
        const std::string t = e.Texte("hnh_james.txt");
        CHECK(t.rfind("case 1\n", 0) == 0 && t.find(" 48A1C06F 44E21C90\n") != std::string::npos && t.find(" 0 0\n") == std::string::npos);
    }
    {
        Partie p;
        p.fx.t.SetJamesFile(e.Nom() + "hnh_james.txt");
        CHECK(p.O("look.james").on);
        p.Images(40, 500);
        CHECK(p.j.Element(M("haircolor")) == kRose && p.j.Element(trainer::hnh::kTeinteSourcils) == kSourcilsRoses && p.j.Element(M("hair")) == kCheveux &&
              p.j.Element(M("shirts")) == kChemise && p.j.Element(M("beard")) == kBarbe);
    }
    {  // le bouton, puis la case : les pieces du bouton, la meilleure que le jeu connait ce jour-la
        fen::Dossier b;
        {
            Partie p;
            p.fx.t.SetJamesFile(b.Nom() + "hnh_james.txt");
            CHECK(p.fx.t.Activate("james.wear"));
            p.Poser();
            CHECK(p.fx.t.Set("look.james", true) && b.Texte("hnh_james.txt").find("E77F53FC") == std::string::npos);
        }
        Partie p;
        p.j.Ajoute(kMieux, M("hair"), {{garde::kStyle, M("curtains")}, {garde::kQui, garde::kHomme}});
        p.fx.t.SetJamesFile(b.Nom() + "hnh_james.txt");
        p.Images(40, 500);
        CHECK(p.j.Element(M("hair")) == kMieux && p.j.Element(M("sweatshirts")) == kSweat && p.j.Element(M("shirts")) == 0 && p.j.Element(M("beard")) == 0);
    }
    {  // une barbe gardee que le jeu n'a pas encore : on l'attend, sans toucher a la sienne ni parler de refus
        fen::Dossier b;
        b.Ecrire("hnh_james.txt", "case 1\n44D2709F 0BA4BE00 44E21C90\n");
        Partie p;
        p.fx.t.SetJamesFile(b.Nom() + "hnh_james.txt");
        p.Images(60, 500);
        CHECK(p.O("look.james").on && p.j.poses == 0 && p.j.Comme());
        for (const std::string& s : g_log) CHECK(s.find("refuse") == std::string::npos);
        p.j.Ajoute(0x0BA4BE00u, M("beard"));
        p.Images(10, 500);
        CHECK(p.j.Element(M("beard")) == 0x0BA4BE00u && p.j.Element(M("hair")) == kCheveux && p.j.poses == 1);
    }
    // un look garde dont une piece n'est pas encore chargee : celle de secours, sans parler de refus, puis la vraie des qu'elle est la
    fen::Dossier g;
    {
        Partie p;
        p.j.Ajoute(kMieux, M("hair"), {{garde::kStyle, M("curtains")}, {garde::kQui, garde::kHomme}});
        p.fx.t.SetJamesFile(g.Nom() + "hnh_james.txt");
        CHECK(p.fx.t.Activate("james.wear"));
        p.Poser();
        CHECK(p.j.Element(M("hair")) == kMieux && p.fx.t.Activate("james.save") && p.Dit("Coche « Toujours cette allure »") && p.fx.t.Set("look.james", true));
        const std::string t = g.Texte("hnh_james.txt");
        CHECK(t.rfind("case 1\n", 0) == 0 && t.find("9109CE55") != std::string::npos);
    }
    Partie p;
    p.fx.t.SetJamesFile(g.Nom() + "hnh_james.txt");
    p.Images(80, 500);
    CHECK(p.j.Allure());
    for (const std::string& s : g_log) CHECK(s.find("refuse") == std::string::npos);
    p.j.Ajoute(kMieux, M("hair"), {{garde::kStyle, M("curtains")}, {garde::kQui, garde::kHomme}});
    p.Images(20, 500);
    CHECK(p.j.Element(M("hair")) == kMieux);
}

void Tout() {
    Noms();
    Filtre();
    Bouton();
    Refus();
    Retour();
    Oubliees();
    Suivante();
    Refait();
    Case();
    Visage();
    DeuxVisages();
    Mieux();
    Attendre();
    Fichier();
}

}  // namespace jam
