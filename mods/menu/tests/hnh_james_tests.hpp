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
constexpr std::uint32_t kRideau = 0x9109CE55u, kMieux = 0xE77F53FCu, kRouge = 0x504B5756u, kSourcilsNoirs = 0x103632D5u, kRose = 0x48A1C06Fu, kSourcilsRoses = 0x388E78B9u,
                        kSweat = 0xE9FBD290u, kChino = 0xEF1F4807u, kPerles = 0x5A5DABECu, kBaskets = 0x0A233319u, kJeune = 0x014D4878u, kFemme = 0x00F0F0F0u;
constexpr std::uint32_t kRougeFonce = 0x8C24FF97u, kNoirDeJais = 0x2F94D443u, kRoseVif = 0x246A51F9u;  // les etiquettes de ces teintes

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
        Ajoute(kRose, M("haircolor"), {{teinte, M("hair")}, {teinte, kRoseVif}});
        Ajoute(0x00000BBBu, M("haircolor"), {{teinte, M("hair")}, {teinte, 0x12345678u}});
        Ajoute(kRouge, M("haircolor"), {{teinte, M("hair")}, {teinte, kRougeFonce}});
        Ajoute(kSourcilsRoses, trainer::hnh::kTeinteSourcils, {{teinte, M("brows")}, {teinte, kRoseVif}});
        Ajoute(kSourcilsNoirs, trainer::hnh::kTeinteSourcils, {{teinte, M("brows")}, {teinte, kNoirDeJais}});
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
        return Element(M("beard")) == 0 && Element(M("hair")) == kRideau && Element(M("haircolor")) == kRouge && Element(trainer::hnh::kTeinteSourcils) == kSourcilsNoirs &&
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
    bool SaTete() const {  // la tete de Jason, avec ses yeux, ses sourcils et ses cils
        return Element(M("heads")) == kTete && Element(M("eyes")) == kYeux && Element(M("brows")) == kSourcils && Element(M("lashes")) == kCils;
    }
};
// Ce que le jeu lui laisse d'une partie finie avec le premier visage de passant : ses quatre pieces, et pas de barbe.
void AvecLeJeune(std::vector<Look::Piece>& porte) {
    const std::map<std::uint32_t, std::uint32_t> jeune{{kTete, kJeune}, {kYeux, 0x672ED8CEu}, {kSourcils, 0x6894377Cu}, {kCils, 0x4A5DE794u}};
    for (auto& w : porte)
        if (const auto k = jeune.find(w.item); k != jeune.end()) w.item = k->second;
    porte.erase(std::remove_if(porte.begin(), porte.end(), [](const auto& w) { return w.item == kBarbe; }), porte.end());
}

struct Partie {
    Fixture fx;
    Penderie j;
    Partie() { Commencer(); }
    // Lancee avec ce que le jeu lui a laisse de la partie d'avant (vide : comme au debut), et les fichiers du menu lus avant la premiere image,
    // comme dans le vrai.
    Partie(const std::string& dossier, const std::vector<Look::Piece>& porte) {
        if (!porte.empty()) j.porte = porte;
        fx.t.SetJamesFile(dossier + "hnh_james.txt");
        fx.t.SetTeteFile(dossier + "hnh_tete.txt");
        Commencer();
    }
    void Commencer() { Images(13, 250); Images(14); }  // la premiere lecture, puis une liste par image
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
    // les teintes, comme sur le dessin : rouge fonce, bordeaux, rouge, puis les roses ; les sourcils : noir de jais, noir, brun fonce
    const auto rangees = [](std::uint32_t partie, std::initializer_list<std::uint32_t> l) {
        int avant = -1;
        for (std::uint32_t t : l) {
            const int r = garde::RangDeTeinte(partie, t);
            if (r <= avant) return false;
            avant = r;
        }
        return true;
    };
    CHECK(rangees(M("haircolor"), {kRougeFonce, 0xB0F3EB99u, 0xC0517957u, 0x98275927u, kRoseVif, 0x568C1BFBu, 0x12345678u}));
    CHECK(rangees(trainer::hnh::kTeinteSourcils, {kNoirDeJais, 0xBABFF20Au, 0xCBD47BDBu, kRoseVif}));
    CHECK(garde::RangDeTeinte(M("haircolor"), 0x16AF14ADu) == garde::RangDeTeinte(M("haircolor"), kRougeFonce) && garde::RangDeTeinte(M("haircolor"), 0x12345678u) == 99);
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
    // les lignes James Lee : « comme avant », puis les candidats, puis le reste ; les rouges fonces et les sourcils sombres d'abord
    CHECK(p.O("james.hair").options == (std::vector<std::string>{"Coupe en brosse (comme avant)", "Coiffure rideau", "Coupe en brosse"}));
    CHECK(p.O("james.tint").options == (std::vector<std::string>{"Rien (comme avant)", "Teinte rouge foncée 1", "Teinte rose 1", "n° 3 sur 3"}));
    CHECK(p.O("james.browtint").options == (std::vector<std::string>{"Teinte des sourcils (comme avant)", "Teinte noire de jais 1", "Teinte rose 1", "n° 3 sur 3"}));
    CHECK(p.O("james.face").options.size() == trainer::hnh::kVisages.size() + 1 && p.O("james.face").options[0] == "Jason" && p.O("james.face").i == 0);
    CHECK(p.O("james.shoes").i == 2 && !p.O("james.wear").cachee && !p.O("look.james").on);
    // d'autres teintes arrivent, dans le desordre : elles se rangent, les roses apres les rouges, l'inconnue a la fin
    const auto arrive = [&](std::uint32_t h, std::uint32_t partie, const char* chose, std::uint32_t teinte) {
        p.j.Ajoute(h, partie, {{garde::kTeinte, M(chose)}, {garde::kTeinte, teinte}});
    };
    arrive(0x00000B01u, M("haircolor"), "hair", 0xC765F108u);
    arrive(0x00000B02u, M("haircolor"), "hair", 0xDE61E59Fu);
    arrive(0x00000B03u, M("haircolor"), "hair", 0xC0517957u);
    arrive(0x00000B04u, M("haircolor"), "hair", 0xB0F3EB99u);
    arrive(0x00000B05u, trainer::hnh::kTeinteSourcils, "brows", 0xCBD47BDBu);
    arrive(0x00000B06u, trainer::hnh::kTeinteSourcils, "brows", 0xBABFF20Au);
    CHECK(p.Choisir("james.hair", "Coiffure rideau"));  // un changement relit la garde-robe
    p.Images(20, 500);
    CHECK(p.O("james.tint").options == (std::vector<std::string>{"Rien (comme avant)", "Teinte rouge foncée 1", "Teinte bordeaux 1", "Teinte rouge 1", "Teinte auburn 2",
                                                                 "Teinte rose 1", "Teinte rose mêlée 1", "n° 7 sur 7"}));
    CHECK(p.O("james.browtint").options == (std::vector<std::string>{"Teinte des sourcils (comme avant)", "Teinte noire de jais 1", "Teinte noire naturelle 2", "Teinte brune foncée 1",
                                                                     "Teinte rose 1", "n° 5 sur 5"}));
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
    CHECK(mis == (std::set<std::uint64_t>{kRideau, kRouge, kSourcilsNoirs, kSweat, kChino, kPerles, kBaskets}));
    p.Poser();
    CHECK(p.j.Allure() && p.j.SaTete() && p.j.poses == 1 && p.j.ouvertes == 0 && p.Dit("c'est mis"));
    CHECK(p.O("james.hair").i == 1 && p.O("james.pants").options[static_cast<std::size_t>(p.O("james.pants").i)] == "Chino rose");
    CHECK(p.fx.t.Activate("james.wear") && p.Dit("déjà mis") && p.j.poses == 1);
    CHECK(p.fx.t.Activate("james.back"));
    p.Poser();
    CHECK(p.j.Comme() && p.Dit("remis comme avant") && p.j.ouvertes == 0);
    // une ligne : le dernier clic seulement, un instant apres ; les sourcils ne deviennent plus roses avec les cheveux
    CHECK(p.Choisir("james.tint", "n° 3") && p.Choisir("james.tint", "Teinte rose 1") && p.j.poses == 2);
    p.fx.Frame(400);
    p.Poser();
    CHECK(p.j.poses == 3 && p.j.Element(M("haircolor")) == kRose && p.j.Element(trainer::hnh::kTeinteSourcils) == kTeinteDuSien && p.j.Element(M("hair")) == kCheveux);
}

// Une piece refusee n'empeche pas les autres, et la phrase la nomme.
void Refus() {
    Partie p;
    p.j.refuse = kBaskets;
    CHECK(p.fx.t.Activate("james.wear"));
    p.Poser();
    CHECK(p.j.Element(M("shoes")) == kSouliers && p.j.Element(M("pants")) == kChino && p.j.Element(M("sweatshirts")) == kSweat && p.j.Element(M("beard")) == 0);
    CHECK(p.fx.t.Notice() == "James Lee : c'est mis, mais le jeu refuse : chaussures (Baskets blanches, il n'en veut pas)." && p.j.ouvertes == 0);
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
        CHECK(p.Choisir("james.face", "Passant 1 ("));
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
        p.Images(70, 500);
        CHECK(p.j.Element(M("sweatshirts")) == 0x488790C6u && p.j.Element(M("shirts")) == 0);
    }
    {  // le jeu oublie le sweat cinq secondes et le reprend (dans sa partie du 29 decembre, il a change deux fois pour cela) : rien ne bouge
        Partie p;
        habille(p);
        p.j.Ajoute(0x488790C6u, M("sweatshirts"), {{garde::kStyle, M("crewneck")}, {garde::kQui, garde::kHomme}});
        const int poses = p.j.poses;
        for (int fois = 0; fois < 3; ++fois) {
            p.j.Retire(kSweat);
            p.Images(50, 100);
            p.j.Ajoute(kSweat, M("sweatshirts"), {{garde::kStyle, M("crewneck")}, {garde::kQui, garde::kHomme}});
            p.Images(100, 100);
        }
        CHECK(p.j.Element(M("sweatshirts")) == kSweat && p.j.poses == poses);
    }
    {  // le visage jeune est oublie, et les cheveux changent au meme moment : celui de Jason revient, une seule tete
        Partie p;
        p.j.Ajoute(kJeune, M("heads"));
        CHECK(p.Choisir("james.face", "Passant 1 ("));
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
        CHECK(p.Choisir("james.face", "Passant 1 ("));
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
        CHECK(p.j.Allure() && p.fx.t.Notice() == "James Lee : c'est mis. Pour revenir à tes habits : « Tout comme avant », avant de quitter le jeu." && p.j.poses == 2);
        p.Images(40, 500);
        CHECK(p.j.Allure() && p.j.poses == 2);
    }
    {  // la tete de « Passant 1 » est refusee : l'autre version de la meme personne
        Partie p;
        p.j.Ajoute(kJeune, M("heads"));
        p.j.Ajoute(0xB4072DEDu, M("heads"));
        p.j.refuse = kJeune;
        CHECK(p.Choisir("james.face", "Passant 1 ("));
        p.Images(80, 100);
        CHECK(p.j.Element(M("heads")) == 0xB4072DEDu && p.j.Element(M("eyes")) == 0x672ED8CEu && p.O("james.face").i == 1 && p.j.Element(M("beard")) == 0);
    }
}

// Le vrai jeu : une demande n'est prete que quand toutes ses pieces sont arrivees du disque, et une pose demandee avant est refusee. C'est
// ce qui a tout refuse dans la premiere partie. Le noyau sait aussi dire pourquoi, et il a deux autres façons de poser (hnh_tenue.h).
struct Disque : Partie {
    static constexpr std::uint32_t kJamais = 0xFFFFFFFFu;
    std::map<std::uint32_t, std::uint32_t> duree;  // par piece, en millisecondes ; les autres : `partout`
    std::uint32_t partout = 0, depuis = 0;
    std::vector<std::set<std::uint32_t>> lots;     // ce que chaque demande apportait de neuf
    std::int32_t reponse = 1;                      // ce que dit la pose, une fois tout arrive
    bool trois = false;                            // trois niveaux de detail sur quatre sont la : la façon 3 peut poser
    bool sourd = false, parLaFile = true;          // la façon 1 dit oui et ne change rien ; la façon 2 marche
    int demandees = 0, tropTot = 0, moins = 0;
    std::vector<int> facons;                       // celles qu'on a essayees, une fois tout arrive
    std::uint32_t Reste() const {
        std::uint32_t n = 0;
        for (const Look::Piece& d : j.demande) {
            if (std::any_of(j.porte.begin(), j.porte.end(), [&](const Look::Piece& w) { return w.item == d.item; })) continue;
            const auto k = duree.find(d.item);
            n = std::max(n, k == duree.end() ? partout : k->second);
        }
        return n;
    }
    bool Arrive() const { return Reste() != kJamais && fx.now - depuis >= Reste(); }
    Disque() {
        using V = std::vector<std::uint64_t>;
        const auto poser = g_faux[H("HNH_LOOK_PLACE")];
        g_bound.insert(H("HNH_LOOK_PLACE_BY"));
        g_faux[H("HNH_LOOK_LOAD")] = [this](const V&) -> std::uint64_t {
            ++j.chargements;
            depuis = fx.now;
            std::set<std::uint32_t> neuf;
            for (const Look::Piece& d : j.demande)
                if (std::none_of(j.porte.begin(), j.porte.end(), [&](const Look::Piece& w) { return w.item == d.item; })) neuf.insert(d.item);
            lots.push_back(neuf);
            return 1;
        };
        g_faux[H("HNH_LOOK_READY")] = [this](const V&) -> std::uint64_t { return Arrive() ? 1 : 0; };
        g_faux[H("HNH_LOOK_PLACE")] = [this, poser](const V& a) -> std::uint64_t {
            ++demandees;
            if (!Arrive()) { ++tropTot; return static_cast<std::uint32_t>(-19); }
            facons.push_back(1);
            return sourd ? 1 : reponse == 1 ? poser(a) : static_cast<std::uint32_t>(reponse);
        };
        g_faux[H("HNH_LOOK_PLACE_BY")] = [this, poser](const V& a) -> std::uint64_t {
            CHECK(j.ouvertes == 1 && (a[3] == 2 || a[3] == 3));  // la demande sert encore
            if (a[3] == 3) {
                ++moins;
                return trois ? poser(a) : static_cast<std::uint32_t>(-19);
            }
            facons.push_back(2);
            return parLaFile ? poser(a) : static_cast<std::uint32_t>(-22);
        };
    }
};
void Chargement() {
    const std::set<std::uint32_t> teinte{kRouge}, coupe{kRideau}, bas{kChino}, reste{kSourcilsNoirs, kSweat, kPerles, kBaskets};
    {  // tout met une seconde a arriver : on attend, puis du plus petit au plus grand ; ensuite, une seule demande suffit
        Disque p;
        p.partout = 1000;
        CHECK(p.fx.t.Activate("james.wear") && p.Dit("un instant") && p.j.ouvertes == 1);
        p.Images(9, 100);
        CHECK(p.j.poses == 0 && p.demandees == 0 && p.j.ouvertes == 1);
        p.Images(80, 100);
        CHECK(p.j.Allure() && p.Dit("c'est mis") && p.j.ouvertes == 0 && p.tropTot == 0 && p.moins == 0);
        CHECK(p.lots == (std::vector<std::set<std::uint32_t>>{teinte, coupe, bas, reste}));
        CHECK(p.fx.t.Activate("james.back"));
        p.Images(30, 100);
        CHECK(p.j.Comme() && p.j.ouvertes == 0);
        p.lots.clear();
        CHECK(p.fx.t.Activate("james.wear"));
        p.Images(30, 100);
        CHECK(p.j.Allure() && p.lots.size() == 1 && p.tropTot == 0);
    }
    {  // une seule piece n'arrive jamais : tout le reste est mis, et la phrase dit laquelle manque et pourquoi
        Disque p;
        p.partout = 300;
        p.duree[kBaskets] = Disque::kJamais;
        CHECK(p.fx.t.Activate("james.wear"));
        p.Images(300, 250);
        CHECK(p.j.Element(M("shoes")) == kSouliers && p.j.Element(M("hair")) == kRideau && p.j.Element(M("pants")) == kChino && p.j.Element(M("sweatshirts")) == kSweat &&
              p.j.Element(M("necklaces")) == kPerles && p.j.Element(M("beard")) == 0 && p.j.ouvertes == 0 && p.tropTot == 0);
        CHECK(p.fx.t.Notice() == "James Lee : c'est mis, mais le jeu refuse : chaussures (Baskets blanches, pas chargé à temps).");
    }
    for (const bool english : {false, true}) {  // rien n'arrive : deux essais, une phrase, et on n'essaie pas toute la liste
        Disque p;
        p.fx.t.SetEnglish(english);
        p.Images(20);
        p.partout = Disque::kJamais;
        CHECK(p.fx.t.Activate("james.wear"));
        p.Images(140, 250);
        CHECK(p.fx.t.Notice() == (english ? "Looks: nothing could be put on (not loaded in time). Try again in a moment."
                                          : "Apparence : rien n'a pu être mis (pas chargé à temps). Réessaie dans un instant."));
        CHECK(p.j.chargements == 2 && p.moins == 2 && p.j.poses == 0 && p.j.Comme() && p.j.ouvertes == 0);
        p.Images(200, 250);
        CHECK(p.j.chargements == 2 && !p.fx.t.TheLook().EnCours());
        p.fx.t.SetEnglish(false);
    }
    {  // une raison qui passe (trop de changements sur lui) : redemandee quatre fois par seconde au plus, puis mise ; personne n'en parle
        Disque p;
        p.reponse = -21;
        CHECK(p.Choisir("james.pants", "Chino rose"));
        p.Images(150, 16);
        CHECK(p.j.poses == 0 && p.j.ouvertes == 1 && p.demandees >= 5 && p.demandees <= 10);
        p.reponse = 1;
        p.Images(60, 16);
        CHECK(p.j.Element(M("pants")) == kChino && p.Dit("c'est mis") && p.j.ouvertes == 0);
        // une raison qui ne passe pas : dite tout de suite
        p.reponse = -11;
        CHECK(p.Choisir("james.necklace", "Collier"));
        p.Images(40, 16);
        CHECK(p.j.Element(M("necklaces")) == 0 && p.j.ouvertes == 0 && p.fx.t.Notice().find("la demande s'est perdue") != std::string::npos);
    }
    {  // le dernier niveau de detail n'arrive pas : a la fin de l'attente, la tenue part sans lui ; la suivante l'attend moins longtemps
        Disque p;
        p.partout = Disque::kJamais;
        p.trois = true;
        CHECK(p.Choisir("james.pants", "Chino rose"));
        p.Images(56, 250);
        CHECK(p.j.Element(M("pants")) == kPantalon && p.moins == 0);
        p.Images(12, 250);
        CHECK(p.j.Element(M("pants")) == kChino && p.moins == 1 && p.Dit("c'est mis") && p.j.ouvertes == 0);
        CHECK(p.Choisir("james.necklace", "Collier"));
        p.Images(28, 250);
        CHECK(p.j.Element(M("necklaces")) == kPerles && p.moins == 2 && p.j.ouvertes == 0 && p.facons.empty());
    }
    const auto journal = [](const char* mots) { return std::any_of(g_log.begin(), g_log.end(), [mots](const std::string& s) { return s.find(mots) != std::string::npos; }); };
    {  // le jeu dit oui et ne change rien : la meme tenue repart par la file, le journal le dit, et la suivante commence par la
        Disque p;
        p.sourd = true;
        g_log.clear();
        CHECK(p.Choisir("james.pants", "Chino rose"));
        p.Images(50, 100);
        CHECK(p.j.Element(M("pants")) == kChino && p.facons == (std::vector<int>{1, 2}) && p.Dit("c'est mis") && p.j.ouvertes == 0 && p.j.chargements == 1);
        CHECK(journal("il la porte, façon 2") && !journal("il la porte, façon 1"));
        p.facons.clear();
        CHECK(p.Choisir("james.necklace", "Collier"));
        p.Images(20, 100);
        CHECK(p.j.Element(M("necklaces")) == kPerles && p.facons == (std::vector<int>{2}) && p.j.ouvertes == 0);
        // ni l'une ni l'autre ne change rien : c'est dit, et la demande est rendue
        p.j.garde = true;
        CHECK(p.Choisir("james.shoes", "Baskets blanches"));
        p.Images(80, 100);
        CHECK(p.j.Element(M("shoes")) == kSouliers && p.Dit("chaussures (Baskets blanches, il garde l'ancien)") && p.j.ouvertes == 0);
    }
    {  // un refus que rien n'explique : par la file aussitot
        Disque p;
        p.reponse = -22;
        g_log.clear();
        CHECK(p.Choisir("james.pants", "Chino rose"));
        p.Images(90, 16);
        CHECK(p.j.Element(M("pants")) == kChino && p.facons == (std::vector<int>{1, 2}) && p.Dit("c'est mis") && journal("façon 2"));
    }
    {  // la file n'en veut pas non plus : redemande jusqu'a la fin de l'attente, puis dit
        Disque p;
        p.reponse = -22;
        p.parLaFile = false;
        CHECK(p.Choisir("james.pants", "Chino rose"));
        p.Images(70, 250);
        CHECK(p.j.Element(M("pants")) == kPantalon && p.Dit("pantalon (Chino rose, refus sans raison connue)") && p.j.ouvertes == 0);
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
        CHECK(p.Choisir("james.face", "Passant 1 ("));
        p.Images(40, 100);
        CHECK(p.j.Allure() && p.j.Jeune());
        refaire(p);
        CHECK(p.j.Jeune() && p.O("james.face").i == 1);
        if (parLaGarde) p.j.Retire(kJeune);
        else CHECK(p.fx.t.Activate("james.back"));
        p.Images(80, 100);
        CHECK(p.j.Element(M("heads")) == kTete && p.j.Element(M("eyes")) == kYeux && (parLaGarde ? p.j.Allure() : p.j.Comme()));
    }
    for (const bool parLaGarde : {false, true}) {  // une autre partie : le jeu l'a charge avec un visage que le joueur a choisi, on ne sait plus rien d'avant
        fen::Dossier d;
        d.Ecrire("hnh_james.txt", "case 0\nchoix 0 1FFA54DC\nclic 1\n");
        Partie p;
        p.fx.t.SetJamesFile(d.Nom() + "hnh_james.txt");
        p.j.Ajoute(kJeune, M("heads"));
        AvecLeJeune(p.j.porte);
        refaire(p);
        CHECK(p.j.Jeune() && p.O("james.face").i == 1);
        if (parLaGarde) p.j.Retire(kJeune);
        else CHECK(p.Choisir("james.face", "Jason"));
        p.Images(80, 100);
        CHECK(p.j.Comme() && p.j.Element(M("eyes")) == kYeux && p.O("james.face").i == (parLaGarde ? 1 : 0));
        CHECK(p.fx.t.Activate("james.back"));  // et rien ne ramene le visage jeune
        p.Images(40, 100);
        CHECK(p.j.Comme() && p.j.Element(M("eyes")) == kYeux);
    }
    // il n'a jamais rien choisi : ce visage-la, l'ancien bouton l'avait mis tout seul, et le jeu l'a garde. Celui de Jason revient, avec sa barbe
    for (const char* fichier : {"", "case 0\n44D2709F 0 0\n864B03AE 0 0\n", "case 0\nchoix 0 1FFA54DC\n"}) {
        fen::Dossier d;
        if (fichier[0]) d.Ecrire("hnh_james.txt", fichier);
        g_log.clear();
        std::vector<Look::Piece> porte = Penderie().porte;
        AvecLeJeune(porte);
        Partie p(d.Nom(), porte);
        p.j.Ajoute(kJeune, M("heads"));
        p.Images(60, 100);
        CHECK(p.j.Comme() && p.j.SaTete() && p.O("james.face").i == 0 && AuJournal("tete 014D4878, mise par l'ancien bouton"));
        const int poses = p.j.poses;
        p.Images(100, 500);
        CHECK(p.j.Comme() && p.j.SaTete() && p.j.poses == poses);
    }
    {  // la case du launcher arrive juste quand ce visage s'en va : la barbe partie avec lui n'est pas un choix du joueur, l'allure se met
        fen::Dossier d;
        Partie p;
        p.fx.t.SetJamesFile(d.Nom() + "hnh_james.txt");
        p.j.Ajoute(kJeune, M("heads"));
        AvecLeJeune(p.j.porte);
        g_results[H("PLAYER_PED_ID")] = {0x9999, 0x8888};
        for (int k = 0; k < 200 && !AuJournal("mise par l'ancien bouton"); ++k) p.Images(1, 50);
        p.fx.t.FromLauncher(true);
        CHECK(AuJournal("mise par l'ancien bouton") && p.fx.t.Set("look.james", true));
        p.fx.t.FromLauncher(false);
        p.Images(80, 500);
        CHECK(p.j.Allure() && p.j.SaTete());
    }
    for (const bool barbu : {false, true}) {  // une autre partie : le jeu n'avait plus cette tete, il l'a charge sans. La sienne revient seule
        Partie p;
        p.j.porte.erase(std::remove_if(p.j.porte.begin(), p.j.porte.end(), [&](const auto& w) { return w.item == kTete || w.item == kYeux || (w.item == kBarbe && !barbu); }), p.j.porte.end());
        refaire(p);
        p.Images(40, 100);
        CHECK(p.j.Element(M("heads")) == kTete && p.j.Element(M("eyes")) == kYeux && p.j.Element(M("hair")) == kCheveux && p.j.Element(M("shirts")) == kChemise);
        // la tete d'abord ; sa barbe, si elle etait partie avec, une seconde apres et toute seule : la tete n'est jamais reposee
        CHECK(p.j.Element(M("beard")) == kBarbe && p.j.poses == (barbu ? 1 : 2) && p.j.ouvertes == 0);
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
    CHECK(p.Choisir("james.face", "Passant 1 ("));
    p.Images(20, 500);
    int phrases = 0;
    for (const std::string& s : g_log) phrases += s.find("le visage arrive") != std::string::npos ? 1 : 0;
    CHECK(phrases == 1 && p.j.ouvertes == 0 && p.j.poses == 0 && p.j.Comme() && p.O("james.face").i == 1);
    p.j.Ajoute(kJeune, M("heads"));
    p.Images(10, 500);
    CHECK(p.j.Jeune() && p.j.poses == 1 && p.j.Element(M("beard")) == 0 && p.j.Element(M("shirts")) == kChemise && p.Dit("c'est mis"));
    p.Images(40, 500);
    CHECK(p.j.Jeune() && p.j.poses == 1);
    p.j.Retire(kJeune);  // le jeu le decharge
    p.Images(20, 500);
    CHECK(p.j.Comme() && p.j.Element(M("eyes")) == kYeux && p.j.Element(M("brows")) == kSourcils && p.j.Element(M("lashes")) == kCils && p.j.poses == 2);
    CHECK(p.O("james.face").i == 1);  // toujours voulu : il reviendra avec lui
    // refuse par le jeu : rien ne bouge, la barbe non plus
    p.j.Ajoute(kJeune, M("heads"));
    p.j.refuse = kJeune;
    CHECK(p.Choisir("james.face", "Passant 1 ("));
    p.Images(20, 500);
    CHECK(p.j.Comme() && p.j.Element(M("eyes")) == kYeux && p.O("james.face").i == 0 && p.j.poses == 2 && p.fx.t.Notice() == "James Lee : le jeu refuse : visage (il n'en veut pas).");
}

// Deux visages jeunes de suite, et ce que devient la barbe ; un visage refuse, ou un retour refuse, ne laisse jamais une tete sans garde.
void DeuxVisages() {
    constexpr std::uint32_t kAutre = 0x2F192801u;
    const auto pret = [](Partie& p) {
        p.j.Ajoute(kJeune, M("heads"));
        p.j.Ajoute(kAutre, M("heads"));
        p.j.Ajoute(0x177C4114u, M("eyes"));
        p.j.Ajoute(0x794DBB4Eu, M("brows"));
        CHECK(p.Choisir("james.face", "Passant 1 ("));
        p.Images(40, 100);
        CHECK(p.j.Jeune() && p.j.Element(M("beard")) == 0);
    };
    {  // Passant 1, Passant 2, puis Jason : sa barbe revient avec lui
        Partie p;
        pret(p);
        CHECK(p.Choisir("james.face", "Passant 2 ("));
        p.Images(40, 100);
        CHECK(p.j.Element(M("heads")) == kAutre && p.j.Element(M("eyes")) == 0x177C4114u && p.j.poses == 2 && p.O("james.face").i == 2);
        CHECK(p.Choisir("james.face", "Jason"));
        p.Images(40, 100);
        CHECK(p.j.Comme() && p.j.Element(M("eyes")) == kYeux && p.j.poses == 3 && p.O("james.face").i == 0);
    }
    {  // Passant 2 refuse : Passant 1 reste, et reste garde a l'oeil ; ses yeux disparaissent, tout Jason revient
        Partie p;
        pret(p);
        p.j.refuse = kAutre;
        CHECK(p.Choisir("james.face", "Passant 2 ("));
        p.Images(40, 100);
        CHECK(p.j.Jeune() && p.j.poses == 1 && p.O("james.face").i == 1 && p.fx.t.Notice() == "James Lee : le jeu refuse : visage (il n'en veut pas).");
        p.j.Retire(0x672ED8CEu);
        p.Images(40, 100);
        CHECK(p.j.Comme() && p.j.Element(M("eyes")) == kYeux && p.O("james.face").i == 1 && p.Dit("celui de Jason revient"));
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

// Une meilleure piece arrive et reste : on change, sauf si le joueur a choisi lui-meme, ou si le jeu l'a rhabille entre-temps.
void Mieux() {
    {
        Partie p;
        CHECK(p.fx.t.Activate("james.wear"));
        p.Images(6, 500);
        CHECK(p.j.Element(M("hair")) == kRideau);
        for (auto& w : p.j.porte)
            if (w.item == kRideau) w = {kCheveux, Look::kBase, M("hair"), 1};
        p.j.Ajoute(kMieux, M("hair"), {{garde::kStyle, M("curtains")}, {garde::kQui, garde::kHomme}});
        p.Images(80, 500);
        CHECK(p.j.Element(M("hair")) == kCheveux && p.j.poses == 1);
    }
    for (const bool choisie : {false, true}) {
        Partie p;
        CHECK(choisie ? p.Choisir("james.hair", "Coiffure rideau") : p.fx.t.Activate("james.wear"));
        p.Images(6, 500);
        CHECK(p.j.Element(M("hair")) == kRideau);
        p.j.Ajoute(kMieux, M("hair"), {{garde::kStyle, M("curtains")}, {garde::kQui, garde::kHomme}});
        p.Images(24, 500);
        CHECK(p.j.Element(M("hair")) == kRideau);  // pas a chaque coin de rue : quinze secondes d'abord
        p.Images(60, 500);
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

// Le look garde sur le disque revient au chargement suivant ; la case du launcher laisse la tete de Jason.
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
        CHECK(t.rfind("case 1\nchoix 0 1FFA54DC\nvisage 0 1FFA54DC\n44D2709F 0 0\n", 0) == 0 && t.find("D7C6BADD F2180BBE 44E21C90\n") != std::string::npos);
    }
    CHECK(d.Texte("hnh_james.txt.neuf").empty());
    std::filesystem::rename(d.ou / "hnh_james.txt", d.ou / "hnh_james.txt.neuf");  // coupe entre les deux gestes de l'ecriture : le neuf sert
    {
        Partie p;
        p.fx.t.SetJamesFile(d.Nom() + "hnh_james.txt");
        CHECK(p.O("look.james").on);
        p.Images(40, 500);
        CHECK(p.j.Element(M("hair")) == kRideau && p.j.Element(M("shoes")) == kSouliers && p.j.Element(M("beard")) == 0 && p.j.Element(M("heads")) == kTete);
        CHECK(p.fx.t.Set("look.james", false) && d.Texte("hnh_james.txt").rfind("case 0\n", 0) == 0);
    }
    {  // la case du launcher : le look, pas la tete, et rien d'ecrit (il la redonne lui-meme)
        fen::Dossier e;
        Partie p;
        p.fx.t.SetJamesFile(e.Nom() + "hnh_james.txt");
        p.j.Ajoute(kJeune, M("heads"));
        p.fx.t.FromLauncher(true);
        CHECK(p.fx.t.Set("look.james", true));
        p.fx.t.FromLauncher(false);
        p.Images(80, 500);
        CHECK(p.j.Allure() && p.j.SaTete() && e.Texte("hnh_james.txt").empty());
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
        CHECK(p.j.Element(M("haircolor")) == kRose && p.j.Element(trainer::hnh::kTeinteSourcils) == kTeinteDuSien && p.j.Element(M("hair")) == kCheveux &&
              p.j.Element(M("shirts")) == kChemise && p.j.Element(M("beard")) == kBarbe);
    }
    {  // le bouton, puis la case : les pieces du bouton, la meilleure que le jeu connait ce jour-la
        fen::Dossier b;
        {
            Partie p;
            p.fx.t.SetJamesFile(b.Nom() + "hnh_james.txt");
            CHECK(p.fx.t.Activate("james.wear"));
            p.Poser();
            CHECK(p.fx.t.Set("look.james", true) && b.Texte("hnh_james.txt").find("9109CE55") == std::string::npos);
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
        CHECK(t.rfind("case 1\n", 0) == 0 && t.find("E77F53FC") != std::string::npos);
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

// « Tout eteindre » laisse l'allure mise par le menu, et dit comment la rendre ; la case, elle, se decoche et rend tout.
void Eteindre() {
    for (const bool anglais : {false, true}) {
        fen::Banc b(true, anglais);
        Penderie j;
        const auto images = [&](int combien, std::uint32_t ms) { for (int k = 0; k < combien; ++k) b.Image(ms); };
        const std::string rien = anglais ? "Nothing was on." : "Rien n'était allumé.", eteint = anglais ? "Everything is off. Settings put back: 1." : "Tout est éteint. Réglages remis : 1.";
        const std::string reste = anglais ? " The look you put on stays. To get your own clothes back: \"Everything as before\"."
                                          : " L'allure que tu as mise reste. Pour retrouver tes habits : « Tout comme avant ».";
        images(13, 250);
        images(14, 16);
        b.Dire("agir\tmenu.alloff");
        CHECK(b.Message() == rien);
        b.Dire("agir\tjames.wear");
        images(4, 600);
        CHECK(j.Allure());
        b.Dire("agir\tmenu.alloff");
        CHECK(b.Message() == rien + reste && b.Ton() == "info");
        b.Dire("regler\tplayer.god\t1");
        b.Dire("agir\tmenu.alloff");
        CHECK(b.Message() == eteint + reste && b.Ton() == "ok");
        images(20, 600);
        CHECK(j.Allure());  // il n'a rien change
        b.Dire("agir\tlook.allback");
        images(4, 600);
        CHECK(j.Comme());
        b.Dire("agir\tmenu.alloff");
        CHECK(b.Message() == rien);
        // la case cochee : elle est une des options eteintes, et tout revient
        b.Dire("regler\tlook.james\t1");
        images(40, 500);
        CHECK(j.Allure());
        b.Dire("agir\tmenu.alloff");
        CHECK(b.Message() == eteint);
        images(6, 600);
        CHECK(j.Comme() && !b.O("look.james").on);
    }
}

// « Tout eteindre » pendant qu'une allure se charge : elle va arriver, c'est dit ; pendant un retour aux habits, non.
void EteindrePendant() {
    fen::Banc b;
    Penderie j;
    const auto images = [&](int combien, std::uint32_t ms) { for (int k = 0; k < combien; ++k) b.Image(ms); };
    images(13, 250);
    images(14, 16);
    j.prete = false;
    b.Dire("agir\tjames.wear");
    b.Dire("agir\tmenu.alloff");
    CHECK(b.Message() == "Rien n'était allumé. L'allure que tu as mise reste. Pour retrouver tes habits : « Tout comme avant ».");
    j.prete = true;
    images(4, 600);
    CHECK(j.Allure());
    j.prete = false;
    b.Dire("agir\tlook.allback");
    b.Dire("agir\tmenu.alloff");
    CHECK(b.Message() == "Rien n'était allumé.");
    j.prete = true;
    images(4, 600);
    CHECK(j.Comme());
}

// Une longue attente : « un instant » revient toutes les dix secondes tant que le jeu charge, et se tait des que c'est fini.
void LongueAttente() {
    Partie p;
    p.j.prete = false;
    CHECK(p.fx.t.Activate("james.wear") && p.Dit("un instant"));
    const std::uint32_t dites = p.fx.t.Notices();
    p.Images(19, 500);
    CHECK(p.fx.t.Notices() == dites);
    p.Images(1, 500);
    CHECK(p.fx.t.Notices() == dites + 1 && p.Dit("un instant"));
    p.Images(20, 500);
    CHECK(p.fx.t.Notices() == dites + 2 && p.Dit("un instant"));
    p.j.prete = true;
    p.Images(60, 250);
    CHECK(!p.Dit("un instant") && !p.fx.t.TheLook().EnCours());
    const std::uint32_t fini = p.fx.t.Notices();
    p.Images(60, 500);
    CHECK(p.fx.t.Notices() == fini);
}

// Comment revenir a ses habits : dit a la premiere piece mise et a chaque « Mettre », pas a chaque essai d'une ligne ; et en cochant la case.
void Rappel() {
    Partie p;
    const auto dit = [&] { return p.Dit("Pour revenir à tes habits"); };
    CHECK(p.Choisir("james.pants", "Chino rose"));
    p.Images(4, 600);
    CHECK(p.j.Element(M("pants")) == kChino && dit());
    CHECK(p.Choisir("james.hair", "Coiffure rideau"));
    p.Images(4, 600);
    CHECK(p.j.Element(M("hair")) == kRideau && p.fx.t.Notice() == "James Lee : c'est mis.");
    CHECK(p.fx.t.Activate("james.wear"));
    p.Images(4, 600);
    CHECK(p.j.Allure() && dit());
    CHECK(p.fx.t.Set("look.james", true) && p.Dit("décoche avant de quitter le jeu"));
}

void EssayerEnLigne() {
    Partie p;
    std::array<std::uint32_t,13> choix{};
    p.fx.t.CreateurEnLigne(true);
    choix[0]=trainer::hnh::kLucia;
    choix[2]=kRideau;
    choix[4]=kPerles;
    choix[8]=kJeune;
    choix[9]=kSweat;
    choix[10]=kChino;
    choix[11]=kBaskets;
    choix[12]=kRouge;
    CHECK(!p.fx.t.EssayerEnLigne(choix) && p.j.Comme());
    choix[0]=trainer::hnh::kJason;
    CHECK(p.fx.t.EssayerEnLigne(choix)==6);
    p.Images(8,600);
    CHECK(p.j.SaTete() && p.j.Element(M("shoes"))==kBaskets && p.j.Element(M("pants"))==kChino);
    CHECK(p.j.Element(M("hair"))==kRideau && p.j.Element(M("haircolor"))==kRouge);
    CHECK(p.j.Element(M("sweatshirts"))==kSweat && p.j.Element(M("necklaces"))==kPerles);
    CHECK(!p.O("look.james").on && p.fx.t.AnnulerEssaiEnLigne());
    p.Images(8,600);
    CHECK(p.j.Comme() && p.j.SaTete() && !p.O("look.james").on);
}

// Le créateur affiche uniquement les pièces présentes dans cette garde-robe.
void CatalogueEnLigne() {
    using S = trainer::hnh::Silhouette;
    fen::Dossier d;
    Fixture fx;
    Penderie j;
    j.Ajoute(kJeune,M("heads"));
    for (auto h : S::kCransGraisse) j.Ajoute(h,trainer::hnh::kGraisse);
    for (auto h : S::kCransMuscles) j.Ajoute(h,trainer::hnh::kMuscles);
    d.Ecrire("hnh_james.txt","case 0\n");
    d.Ecrire("hnh_corps.txt","profil témoin\n");
    fx.t.SetJamesFile(d.Nom()+"hnh_james.txt");
    fx.t.SetCorpsFile(d.Nom()+"hnh_corps.txt");
    const auto images=[&](int n){for(int i=0;i<n;++i) fx.Frame(250);};
    images(30);
    CHECK(!fx.t.CreateurPret());
    fx.t.CreateurEnLigne(true);
    CHECK(fx.t.CreateurPret());
    CHECK(fx.t.ChoixCreateur(-1).empty() && fx.t.ChoixCreateur(7).empty() && fx.t.ChoixCreateur(13).empty());
    CHECK(fx.t.ChoixCreateur(1).size()==22 && fx.t.ChoixCreateur(3).size()==12);
    const auto visages=fx.t.ChoixCreateur(8);
    CHECK(visages.size()==2 && visages.front().first==0 && visages.back().first==kJeune);
    const auto cheveux=fx.t.ChoixCreateur(2);
    CHECK(std::none_of(cheveux.begin(),cheveux.end(),[](const auto& x){return x.first==kFemme;}));
    std::array<std::uint32_t,13> choix{};
    choix[7]=kPerles;
    choix[2]=kSweat;
    CHECK(!fx.t.EssayerEnLigne(choix) && j.Comme());
    choix[1]=S::PieceDe(S::Graisse,-4);
    choix[2]=kRideau;
    choix[3]=S::PieceDe(S::Muscles,6);
    choix[4]=kPerles;
    choix[5]=0x6894377Cu;
    choix[6]=kSourcilsNoirs;
    choix[7]=0;
    choix[8]=kJeune;
    choix[9]=kSweat;
    choix[10]=kChino;
    choix[11]=kBaskets;
    choix[12]=kRouge;
    for(int k=1;k<=12;++k) if(choix[k]){
        const auto catalogue=fx.t.ChoixCreateur(k);
        CHECK(std::any_of(catalogue.begin(),catalogue.end(),[&](const auto& x){return x.first==choix[k]&&!x.second.empty();}));
    }
    fx.t.CreateurEnLigne(false);
    fx.t.Fermer(true);
    CHECK(!fx.t.CreateurPret() && fx.t.ChoixCreateur(2).empty() && !fx.t.EssayerEnLigne(choix));
    fx.t.CreateurEnLigne(true,true);
    CHECK(!fx.t.CreateurPret() && !fx.t.EssayerEnLigne(choix));
    fx.t.CreateurEnLigne(true,false);
    CHECK(fx.t.CreateurPret() && !fx.t.Activate("james.wear") && !fx.t.Activate("look.allback"));
    CHECK(fx.t.EssayerEnLigne(choix)==11);
    CHECK(!fx.t.CreateurPret());
    images(36);
    CHECK(j.Jeune() && j.Element(trainer::hnh::kTeinteSourcils)==kSourcilsNoirs);
    CHECK(j.Element(trainer::hnh::kGraisse)==choix[1] && j.Element(trainer::hnh::kMuscles)==choix[3]);
    CHECK(j.Element(M("hair"))==kRideau && j.Element(M("haircolor"))==kRouge);
    CHECK(j.Element(M("sweatshirts"))==kSweat && j.Element(M("necklaces"))==kPerles);
    CHECK(j.Element(M("shoes"))==kBaskets && j.Element(M("pants"))==kChino);
    CHECK(d.Texte("hnh_james.txt")=="case 0\n" && d.Texte("hnh_corps.txt")=="profil témoin\n");
    CHECK(fx.t.AnnulerEssaiEnLigne());
    images(36);
    CHECK(j.Comme() && j.SaTete());
    CHECK(!j.Element(trainer::hnh::kGraisse) && !j.Element(trainer::hnh::kMuscles));
    CHECK(d.Texte("hnh_james.txt")=="case 0\n" && d.Texte("hnh_corps.txt")=="profil témoin\n");
    CHECK(fx.t.CreateurPret());
    CHECK(fx.t.EssayerEnLigne(choix)==11 && fx.t.AnnulerEssaiEnLigne());
    images(20);
    CHECK(j.Comme() && j.SaTete() && !j.Element(trainer::hnh::kGraisse) && !j.Element(trainer::hnh::kMuscles));
}

// Les identifiants de cet essai ne proviennent d'aucune donnée de jeu.
void AccessoiresDuSalon() {
    Fixture fx;
    Penderie j;
    constexpr const char* mots[]={"glasses","hats","watches","bracelets","rings","earrings",
                                  "gloves","scarf","belts","socks","jackets","shorts","boots"};
    constexpr int champs[]={7,13,14,15,16,17,18,19,20,21,9,10,11};
    using Tenue=std::array<std::uint32_t,22>;
    Tenue tenue{};
    for (std::size_t k=0;k<std::size(mots);++k) {
        const auto id=static_cast<std::uint32_t>(41000+k);
        j.Ajoute(id,M(mots[k]));
        tenue[champs[k]]=id;
    }
    const auto armure=M("hnh_test_armure"), modele=M("hnh_test_parent");
    j.Ajoute(armure,M("armour"));
    j.Ajoute(modele,M("glasses"));
    j.Ajoute(M("hnh_test_lunettes"),M("glasses"));
    j.base.back().parent=modele;
    const auto images=[&](int n){for (int i=0;i<n;++i) fx.Frame(250);};
    images(32);
    auto& t=fx.t;
    auto& f=*t.Find("player.heal");
    auto& s=*t.Find("player.health");
    f.due=true;
    s.suivre=true;
    t.Fermer(true);
    CHECK(!f.due && !s.suivre && !t.CreateurPret() && !t.EssayerEnLigne(tenue));
    t.CreateurEnLigne(true,false);
    f.due=true;
    s.suivre=true;
    const auto deja=Count("SET_ENTITY_HEALTH");
    images(25);
    CHECK(!f.due && !s.suivre && Count("SET_ENTITY_HEALTH")==deja);
    CHECK(!t.Set("player.god",true) && !t.Activate("look.wear") && !t.Activate("care.armor"));
    CHECK(t.CreateurPret() && t.Ferme());
    const auto lectures=Count("HNH_LOOK_ITEMS"), etiquettes=Count("HNH_LOOK_PART_TAGS");
    for (int champ:champs) {
        const auto liste=t.ChoixCreateur(champ);
        CHECK(!liste.empty() && liste[0].first==0);
        CHECK(std::any_of(liste.begin(),liste.end(),[&](const auto& x){return x.first==tenue[champ] && !x.second.empty();}));
        CHECK(std::none_of(liste.begin(),liste.end(),[&](const auto& x){return x.first==armure || x.first==modele;}));
    }
    CHECK(Count("HNH_LOOK_ITEMS")==lectures && Count("HNH_LOOK_PART_TAGS")==etiquettes);
    Tenue refusee{};
    refusee[7]=modele;
    refusee[9]=armure;
    refusee[13]=tenue[7];
    CHECK(!t.EssayerEnLigne(refusee) && j.Comme());
    g_results[H("GET_VEHICLE_PED_IS_USING")]={kVeh.lo,kVeh.hi};
    images(2);
    CHECK(!t.CreateurPret() && !t.EssayerEnLigne(tenue));
    g_results.erase(H("GET_VEHICLE_PED_IS_USING"));
    images(2);
    CHECK(t.EssayerEnLigne(tenue)==13);
    const int avant=j.poses;
    t.CreateurEnLigne(true,true);
    images(12);
    CHECK(!t.CreateurPret() && !t.AnnulerEssaiEnLigne() && j.poses==avant);
    t.CreateurEnLigne(true,false);
    images(24);
    for (std::size_t k=0;k<std::size(mots);++k) CHECK(j.Element(M(mots[k]))==tenue[champs[k]]);
    CHECK(!t.Activate("look.allback") && !t.Activate("tp.go") && t.Ferme());
    t.CreateurEnLigne(false);
    images(36);
    CHECK(j.Comme() && !t.CreateurPret() && t.Ferme());
    for (auto mot:mots) CHECK(j.Element(M(mot))==0);
    t.CreateurEnLigne(true);
    CHECK(t.EssayerEnLigne(tenue)==13);
    const auto poses=j.poses;
    t.CreateurEnLigne(false);
    images(12);
    CHECK(j.Comme() && !j.Element(M("glasses")) && j.poses==poses);
    t.CreateurEnLigne(true);
    Tenue un{};
    un[7]=tenue[7];
    // Une pièce a changé de famille avec le streaming, sans changement
    // d'identifiant ni de nombre d'éléments. L'ancien choix devient invalide.
    for (auto& i:j.base) if (i.item==un[7]) i.part=M("armour");
    CHECK(!t.EssayerEnLigne(un) && j.Comme());
    const auto actualise=t.ChoixCreateur(7);
    CHECK(std::none_of(actualise.begin(),actualise.end(),[&](const auto& x){return x.first==un[7];}));
    t.CreateurEnLigne(false);
}

void HerosDuSalon() {
    Fixture fx;
    Penderie j;
    g_results[H("VI_GET_PLAYER_CHARACTER_HASH")]={trainer::hnh::kLucia};
    g_faux[H("HNH_LOOK_TAGS")]=[](const std::vector<std::uint64_t>& a)->std::uint64_t {
        if (a[0]!=kPeau) return 0;
        const std::uint32_t t[2]={garde::kSexe,garde::kFemme};
        FauxJeu::Mettre(a[1],t,sizeof(t));
        return 1;
    };
    const auto images=[&](int n){for (int i=0;i<n;++i) fx.Frame(250);};
    auto& t=fx.t;
    t.Fermer(true);
    t.CreateurEnLigne(true);
    images(32);
    CHECK(t.CreateurPret() && t.ChoixCreateur(8).empty());
    const auto coupes=t.ChoixCreateur(2);
    CHECK(std::any_of(coupes.begin(),coupes.end(),[](auto& x){return x.first==kFemme;}));
    CHECK(std::none_of(coupes.begin(),coupes.end(),[](auto& x){return x.first==kRideau;}));
    std::array<std::uint32_t,22> tenue{};
    tenue[0]=trainer::hnh::kJason;
    tenue[2]=kFemme;
    CHECK(!t.EssayerEnLigne(tenue));
    tenue[0]=0;
    CHECK(t.EssayerEnLigne(tenue)==1);
    images(12);
    CHECK(j.Element(M("hair"))==kFemme && j.SaTete());
    t.CreateurEnLigne(false);
    images(16);
    CHECK(j.Comme() && t.Ferme());
}

void Tout() {
    AccessoiresDuSalon();
    HerosDuSalon();
    EssayerEnLigne();
    CatalogueEnLigne();
    Noms();
    Filtre();
    Bouton();
    Refus();
    Retour();
    Oubliees();
    Suivante();
    Chargement();
    Refait();
    Case();
    Visage();
    DeuxVisages();
    Mieux();
    Attendre();
    Fichier();
    Eteindre();
    EteindrePendant();
    LongueAttente();
    Rappel();
}

}  // namespace jam
