// HNH : « Muscles », « Graisse » et « Figer ce corps » (samples/trainer/hnh_corps.hpp), sans le jeu. Inclus par trainer_tests.cpp apres
// hnh_james_tests.hpp, dont il prend la garde-robe imitee.
#pragma once

namespace cor {

using S = trainer::hnh::Silhouette;
using trainer::hnh::Look;
using trainer::hnh::kCorps;
using trainer::hnh::kGraisse;
using trainer::hnh::kMuscles;
constexpr std::uint32_t kAutre = 0xD88FE72Du, kDeLucia = trainer::hnh::kCorpsDeLucia;  // deux autres carrures du jeu

// Jason, ce qu'il porte, et les 32 crans du jeu. `fichier` : celui du menu, lu avant la premiere image, comme dans le vrai.
struct Partie {
    Fixture fx;
    jam::Penderie j;
    explicit Partie(const std::string& fichier = {}, const std::vector<Look::Piece>& porte = {}) {
        if (!porte.empty()) j.porte = porte;
        for (const std::uint32_t h : S::kCransGraisse) j.Ajoute(h, kGraisse);
        for (const std::uint32_t h : S::kCransMuscles) j.Ajoute(h, kMuscles);
        j.Ajoute(kAutre, kCorps);
        j.Ajoute(kDeLucia, kCorps);
        if (!fichier.empty()) fx.t.SetCorpsFile(fichier);
        Images(13, 250);
        Images(14);
    }
    void Images(int combien, std::uint32_t ms = 16) { for (int k = 0; k < combien; ++k) fx.Frame(ms); }
    void Poser() { Images(2); Images(1, 600); Images(2); }
    trainer::Feature& O(const char* id) { return *fx.t.Find(id); }
    bool Regler(const char* id, int v) { O(id).i = v; return fx.t.Activate(O(id)); }
    bool Dit(const char* mots) const { return fx.t.Notice().find(mots) != std::string::npos; }
    std::uint32_t G() const { return j.Element(kGraisse); }
    std::uint32_t M() const { return j.Element(kMuscles); }
    int Lignes(const char* id) { return O(id).i; }
    bool Porte(int muscles, int graisse) const { return M() == S::PieceDe(S::Muscles, muscles) && G() == S::PieceDe(S::Graisse, graisse); }
    std::size_t Rang(std::uint32_t part) const {
        for (std::size_t k = 0; k < j.porte.size(); ++k) if (j.porte[k].part == part) return k;
        return j.porte.size();
    }
    // A egalite, le jeu garde la derniere piece de la liste : les notres doivent etre apres la carrure (une piece absente ne gene pas).
    bool Devant() const { return Rang(kGraisse) > Rang(kCorps) && Rang(kMuscles) > Rang(kCorps); }
    // Tout le reste est comme au debut : la tete, les cheveux, les habits, la carrure.
    bool Reste() const { return j.Comme() && j.SaTete() && j.Element(kCorps) == jam::kPeau; }
    void Rhabiller() {  // le jeu lui remet une tenue a lui : nos deux pieces n'y sont pas
        j.porte.erase(std::remove_if(j.porte.begin(), j.porte.end(), [](const Look::Piece& p) { return p.part == kGraisse || p.part == kMuscles; }), j.porte.end());
    }
    void Heros(std::uint32_t qui, std::uint32_t numero, std::uint32_t corps) {  // le joueur passe a l'autre
        g_results[H("VI_GET_PLAYER_CHARACTER_HASH")] = {qui};
        g_results[H("PLAYER_PED_ID")] = {numero, 0x8888};
        Rhabiller();
        for (Look::Piece& p : j.porte) if (p.part == kCorps) p.item = corps;
        Images(20, 250);
    }
};

// Les tables : les mots du jeu, 21 et 11 crans differents, et chacun se retrouve.
void Tables() {
    CHECK(trainer::HashName32("bodyshapeweight") == kGraisse && trainer::HashName32("bodyshapemuscle") == kMuscles);
    std::set<std::uint32_t> tous;
    for (int k = 0; k < S::kCurseurs; ++k)
        for (int c = S::Bas(k); c <= S::Haut(k); ++c) {
            CHECK(tous.insert(S::PieceDe(k, c)).second && S::Cran(k, S::PieceDe(k, c)) == c && S::Cran(1 - k, S::PieceDe(k, c)) == S::kRien);
        }
    CHECK(tous.size() == 32 && S::PieceDe(S::Graisse, 0) == 0x00CC9F4Bu && S::PieceDe(S::Graisse, 10) == 0x5FA94A74u && S::PieceDe(S::Muscles, 6) == 0xA1264612u);
    CHECK(S::PieceDe(S::Graisse, -99) == S::PieceDe(S::Graisse, -10) && S::PieceDe(S::Muscles, 99) == S::PieceDe(S::Muscles, 10) && S::PieceDe(S::Muscles, -1) == S::PieceDe(S::Muscles, 0));
    std::set<std::uint32_t> corps;
    for (const S::Depart& d : S::kDeparts) CHECK(corps.insert(d.corps).second && d.crans[S::Graisse] >= -10 && d.crans[S::Graisse] <= 10 && d.crans[S::Muscles] >= 0 && d.crans[S::Muscles] <= 10);
}

// Les curseurs : le corps change tout de suite, et rien d'autre.
void Curseurs() {
    Partie p;
    CHECK(p.Lignes("corps.muscles") == 2 && p.Lignes("corps.graisse") == -1 && !p.O("corps.figer").on && p.j.poses == 0);  // a peu pres le sien, et rien n'est pose
    const int lectures = Count("HNH_LOOK_WORN");
    p.Images(200, 100);
    CHECK(Count("HNH_LOOK_WORN") == lectures && p.j.ouvertes == 0);  // il n'a touche a rien : on ne demande meme pas ce qu'il porte
    CHECK(p.Regler("corps.muscles", 7));
    p.Images(1);
    CHECK(p.Lignes("corps.muscles") == 7);  // la ligne ne revient pas en arriere pendant que ca charge
    p.Poser();
    CHECK(p.M() == S::PieceDe(S::Muscles, 7) && p.G() == 0 && p.Devant() && p.Reste() && p.j.ouvertes == 0);
    CHECK(p.Dit("Figer ce corps") && p.Lignes("corps.muscles") == 7 && p.Lignes("corps.graisse") == -1);
    CHECK(p.Regler("corps.graisse", -10));
    p.Poser();
    CHECK(p.Porte(7, -10) && p.Devant() && p.Reste() && p.j.poses == 2);
    // on glisse : pendant un changement, seule la derniere valeur compte
    for (int v = -9; v <= 6; ++v) { CHECK(p.Regler("corps.graisse", v)); p.Images(1); }
    CHECK(p.Lignes("corps.graisse") == 6);
    p.Poser();
    p.Poser();
    p.Poser();
    CHECK(p.Porte(7, 6) && p.j.poses == 4 && p.j.ouvertes == 0 && p.Reste());
    CHECK(p.Regler("corps.graisse", 6));  // deja la
    p.Poser();
    CHECK(p.j.poses == 4 && p.j.ouvertes == 0);
    // la meme valeur, alors que le jeu a range la carrure apres elle : elle ne se voyait plus, elle repart
    std::stable_partition(p.j.porte.begin(), p.j.porte.end(), [](const Look::Piece& x) { return x.part != kCorps; });
    CHECK(!p.Devant() && p.Regler("corps.graisse", 6));
    p.Poser();
    CHECK(p.Porte(7, 6) && p.Devant() && p.j.poses == 5 && p.Reste());  // et l'autre avec elle
    // sans « Figer », le jeu reste libre : la ligne suit ce qu'il porte vraiment, et rien n'est repose
    p.Rhabiller();
    p.Images(100, 100);
    CHECK(p.G() == 0 && p.M() == 0 && p.j.poses == 5 && p.Lignes("corps.muscles") == 2 && p.Lignes("corps.graisse") == -1);
    // la partie ne se choisit pas dans la liste generale : elle a ses curseurs
    CHECK(p.Regler("corps.muscles", 3));
    p.Poser();
    for (const std::string& s : p.O("look.part").options) CHECK(s != "Muscles" && s != "Graisse" && s.find("0FB7213C") == std::string::npos);
}

// Figer : ce que le jeu enleve, ajoute ou remplace revient ; trois essais, puis une phrase ; decoche, le corps reste.
void Figer() {
    Partie p;
    CHECK(p.Regler("corps.muscles", 9) && p.Regler("corps.graisse", 4));
    p.Poser();
    CHECK(p.Porte(9, 4) && p.j.poses == 1);  // les deux d'un coup
    CHECK(p.fx.t.Set("corps.figer", true) && p.O("corps.figer").on && p.Dit("Corps figé"));
    p.Images(100, 100);
    CHECK(p.j.poses == 1);  // rien n'a bouge : rien n'est repose
    p.Rhabiller();
    p.Images(30, 100);
    CHECK(p.Porte(9, 4) && p.Devant() && p.Reste() && p.j.poses == 2);
    // le sport, ou un repas : le jeu change la carrure et la range apres les notres
    for (Look::Piece& x : p.j.porte) if (x.part == kCorps) x.item = kAutre;
    std::stable_partition(p.j.porte.begin(), p.j.porte.end(), [](const Look::Piece& x) { return x.part != kCorps; });
    p.Images(30, 100);
    CHECK(p.Porte(9, 4) && p.Devant() && p.Reste() && p.j.poses == 3);
    // la meme carrure, mais remise apres les notres : elles ne se verraient plus
    std::stable_partition(p.j.porte.begin(), p.j.porte.end(), [](const Look::Piece& x) { return x.part != kCorps; });
    CHECK(!p.Devant());
    p.Images(30, 100);
    CHECK(p.Porte(9, 4) && p.Devant() && p.Reste() && p.j.poses == 4);
    // un curseur bouge pendant qu'il est fige : c'est le nouveau qui tient
    CHECK(p.Regler("corps.graisse", -3));
    p.Poser();
    p.Rhabiller();
    p.Images(30, 100);
    CHECK(p.Porte(9, -3) && p.O("corps.figer").on);
    // un chargement, une cinematique, un mort : on attend la fin
    p.Images(120, 100);
    const int avant = p.j.poses;
    for (const char* n : {"GET_IS_LOADING_SCREEN_ACTIVE", "IS_PLAYER_SWITCH_IN_PROGRESS", "IS_ENTITY_DEAD"}) {
        g_results[H(n)] = {1};
        p.Rhabiller();
        p.Images(60, 100);
        CHECK(p.G() == 0 && p.j.poses == avant);
        g_results[H(n)] = {0};
    }
    p.Images(30, 100);
    CHECK(p.Porte(9, -3) && p.j.poses == avant + 1);
    // le jeu n'en veut plus : trois essais, une phrase, et on n'insiste pas ; un curseur relance
    p.Images(120, 100);
    p.Rhabiller();
    p.j.garde = true;
    p.Images(900, 100);
    const int poses = p.j.poses;
    CHECK(p.Dit("le jeu refuse de le garder") && p.G() == 0);
    p.Images(300, 100);
    CHECK(p.j.poses == poses && p.j.ouvertes == 0);
    p.j.garde = false;
    CHECK(p.Regler("corps.muscles", 5));
    p.Images(40, 100);
    CHECK(p.Porte(5, -3));
    // decocher : ce corps reste, le jeu en fait ce qu'il veut
    CHECK(p.fx.t.Set("corps.figer", false) && !p.O("corps.figer").on);
    p.Images(30, 100);
    CHECK(p.Porte(5, -3));
    p.Rhabiller();
    p.Images(60, 100);
    CHECK(p.G() == 0 && p.M() == 0);
    // fige sans avoir rien regle : ce que le jeu ajoute s'enleve
    CHECK(p.fx.t.Set("corps.figer", true));
    p.j.porte.push_back({S::PieceDe(S::Graisse, 8), Look::kBase, kGraisse, 1});
    p.Images(40, 100);
    CHECK(p.G() == 0 && p.Reste());
}

// « Corps d'avant », et « Tout comme avant » : le corps du jeu revient, la case se decoche, et rien ne le ramene.
void Avant() {
    for (const char* bouton : {"corps.avant", "look.allback", "james.back"}) {
        fen::Dossier d;
        Partie p(d.Nom() + "hnh_corps.txt");
        CHECK(p.Regler("corps.muscles", 10) && p.Regler("corps.graisse", -6));
        p.Poser();
        CHECK(p.fx.t.Set("corps.figer", true) && d.Texte("hnh_corps.txt").find("jason fige 1") != std::string::npos);
        p.Images(30, 100);
        CHECK(p.fx.t.Activate(bouton));
        p.Poser();
        CHECK(p.G() == 0 && p.M() == 0 && p.Reste() && !p.O("corps.figer").on && p.Dit("remis comme avant") && p.Lignes("corps.muscles") == 2 && p.Lignes("corps.graisse") == -1);
        CHECK(d.Texte("hnh_corps.txt").empty());
        const int poses = p.j.poses;
        p.Images(200, 100);
        CHECK(p.j.poses == poses && p.G() == 0);
        CHECK(p.fx.t.Activate("corps.avant") && p.Dit("rien à remettre") && p.j.poses == poses);
    }
}

// Une carrure de la liste apres les curseurs : c'est elle qu'on voit, et « Figer » la suit ; la sienne revient avec « Corps d'avant ».
void Carrures() {
    for (const bool fige : {false, true}) {
        Partie p;
        CHECK(p.Regler("corps.muscles", 8) && p.Regler("corps.graisse", 8));
        p.Poser();
        if (fige) CHECK(p.fx.t.Set("corps.figer", true));
        CHECK(p.fx.t.Activate("body.read"));
        trainer::Feature& f = p.O("body.pick");
        const auto& corps = p.fx.t.TheLook().LesCorps();
        for (std::size_t k = 0; k < corps.size(); ++k) if (corps[k].item == kAutre) f.i = static_cast<int>(k);
        CHECK(p.fx.t.Activate("body.wear"));
        p.Images(80, 100);
        CHECK(p.j.Element(kCorps) == kAutre && p.G() == 0 && p.M() == 0 && p.Lignes("corps.graisse") == 3 && p.Lignes("corps.muscles") == 2);
        for (Look::Piece& x : p.j.porte) if (x.part == kCorps) x.item = jam::kPeau;  // le jeu remet la sienne
        p.Images(60, 100);
        CHECK(p.j.Element(kCorps) == (fige ? kAutre : jam::kPeau) && p.G() == 0);
        CHECK(p.fx.t.Activate("corps.avant"));
        p.Poser();
        CHECK(p.Reste() && p.G() == 0 && p.M() == 0);
    }
}

// Avec « Toujours cette allure » : le jeu rhabille Jason de la tete aux pieds, et tout revient, les habits de James Lee et ce corps.
void AvecJames() {
    Partie p;
    const std::vector<Look::Piece> depart = p.j.porte;
    CHECK(p.fx.t.Set("look.james", true));
    p.Images(250, 100);
    CHECK(p.j.Allure());
    CHECK(p.Regler("corps.muscles", 8));
    p.Poser();
    CHECK(p.fx.t.Set("corps.figer", true));
    for (int k = 0; k < 3; ++k) {
        p.Images(150, 100);
        CHECK(p.j.Allure() && p.M() == S::PieceDe(S::Muscles, 8) && p.O("look.james").on && p.O("corps.figer").on);
        p.j.porte = depart;
        p.Images(1 + 7 * k, 100);  // l'une ou l'autre garde regarde la premiere
    }
    p.Images(150, 100);
    CHECK(p.j.Allure() && p.M() == S::PieceDe(S::Muscles, 8));
}

// Un reglage par heros, et d'une partie a l'autre.
void Heros() {
    fen::Dossier d;
    const std::string fichier = d.Nom() + "hnh_corps.txt";
    std::vector<Look::Piece> laisse;  // ce que le jeu garde de Jason a la fin de la premiere partie
    {
        Partie p(fichier);
        CHECK(p.Regler("corps.muscles", 6) && p.Regler("corps.graisse", 2));
        p.Poser();
        CHECK(p.fx.t.Set("corps.figer", true));
        p.Heros(trainer::hnh::kLucia, 0x7777, kDeLucia);
        CHECK(p.G() == 0 && p.M() == 0 && !p.O("corps.figer").on && p.Lignes("corps.graisse") == 1 && p.Lignes("corps.muscles") == 0);  // elle n'a rien regle
        CHECK(p.Regler("corps.graisse", 9));
        p.Poser();
        CHECK(p.G() == S::PieceDe(S::Graisse, 9) && p.M() == 0 && p.fx.t.Set("corps.figer", true));
        p.Heros(trainer::hnh::kJason, 0x9999, jam::kPeau);  // le jeu refait Jason : le sien revient tout seul
        p.Images(80, 100);
        CHECK(p.Porte(6, 2) && p.O("corps.figer").on && p.Lignes("corps.graisse") == 2 && p.Lignes("corps.muscles") == 6);
        laisse = p.j.porte;
    }
    CHECK(d.Texte("hnh_corps.txt").find("lucia garde 2F4A4518 14E8A1E0 44E21C90") != std::string::npos && d.Texte("hnh_corps.txt").find("jason avant 2F4A4518 00000000 00000000") != std::string::npos);
    for (const bool sauve : {true, false}) {  // le jeu l'a sauve avec notre corps, ou l'a rhabille au chargement
        Partie p(fichier, sauve ? laisse : std::vector<Look::Piece>{});
        p.Images(80, 100);
        CHECK(p.Porte(6, 2) && p.O("corps.figer").on && p.j.poses == (sauve ? 0 : 1));
        if (!sauve) continue;
        CHECK(p.fx.t.Activate("look.allback"));  // il sait encore ce qu'il y avait avant, d'une partie a l'autre
        p.Poser();
        CHECK(p.G() == 0 && p.M() == 0 && p.Reste() && !p.O("corps.figer").on);
        CHECK(d.Texte("hnh_corps.txt").find("jason") == std::string::npos && d.Texte("hnh_corps.txt").find("lucia fige 1") != std::string::npos);
        d.Ecrire("hnh_corps.txt", "jason fige 1\njason avant 2F4A4518 0 0\njason garde 2F4A4518 C8679107 44E21C90\njason avant 0FB7213C 0 0\njason garde 0FB7213C A1264612 44E21C90\n"
                                  "jason avant 1E047664 3D95302F 44E21C90\njason garde 1E047664 3D95302F 44E21C90\n");
    }
}

// Ce qui ne va pas : le jeu ne connait pas ce cran, n'en veut pas, est occupe, un autre personnage ; et des fichiers abimes.
void Refus() {
    {
        Partie p;
        p.j.Retire(S::PieceDe(S::Muscles, 7));
        CHECK(p.Regler("corps.muscles", 7) && p.Dit("n'est pas dans cette version du jeu"));
        p.Poser();
        CHECK(p.M() == 0 && p.j.poses == 0 && p.j.ouvertes == 0 && p.Lignes("corps.muscles") == 2);
        p.j.refuse = S::PieceDe(S::Graisse, 5);  // l'un refuse, l'autre passe
        CHECK(p.Regler("corps.graisse", 5) && p.Regler("corps.muscles", 4));
        p.Images(60, 100);
        CHECK(p.G() == 0 && p.M() == S::PieceDe(S::Muscles, 4) && p.Dit("Graisse (") && p.Reste() && p.Lignes("corps.graisse") == -1 && p.Lignes("corps.muscles") == 4);
        for (const char* n : {"GET_IS_LOADING_SCREEN_ACTIVE", "IS_PLAYER_SWITCH_IN_PROGRESS"}) {
            g_results[H(n)] = {1};
            CHECK(p.Regler("corps.muscles", 1) && p.Dit("attends d'abord la fin"));
            CHECK(p.fx.t.Set("corps.figer", true) && p.fx.t.Activate("corps.avant"));
            g_results[H(n)] = {0};
            p.Poser();
            CHECK(p.M() == S::PieceDe(S::Muscles, 4) && p.Lignes("corps.muscles") == 4 && !p.O("corps.figer").on);
        }
        p.Heros(0x12345678u, 0x7777, kAutre);  // ni Jason ni Lucia
        const int poses = p.j.poses;
        CHECK(p.Regler("corps.muscles", 1) && p.Dit("joue d'abord Jason ou Lucia") && p.fx.t.Set("corps.figer", true));
        p.Images(60, 100);
        CHECK(p.M() == 0 && p.j.poses == poses && !p.O("corps.figer").on);
    }
    {   // le jeu ne dit pas qui on joue : la carrure le dit
        Partie p;
        g_results[H("VI_GET_PLAYER_CHARACTER_HASH")] = {0};
        CHECK(p.Regler("corps.graisse", 3));
        p.Images(40, 100);
        CHECK(p.G() == S::PieceDe(S::Graisse, 3));
    }
    for (const char* texte : {"n'importe quoi\n\njason\nlucia fige", "jason fige 1\n", "jason fige 1\njason garde 2F4A4518 DEADBEEF 44E21C90\njason garde 0FB7213C 0 0\n",
                              "jason fige 1\njason avant 2F4A4518 0 0\njason avant 0FB7213C 0 0\njason avant 1E047664 3D95302F 44E21C90\njason garde 2F4A4518 DEADBEEF 44E21C90\njason garde 0FB7213C 0 0\n",
                              "personne fige 1\njason fige 7\njason avant 12345678 1 1\n"}) {
        fen::Dossier d;
        d.Ecrire("hnh_corps.txt", texte);
        Partie p(d.Nom() + "hnh_corps.txt");
        p.Images(100, 100);
        CHECK(!p.O("corps.figer").on && p.j.poses == 0 && p.Reste() && p.G() == 0 && p.M() == 0);
    }
    Partie p(std::string("Z:\\absent\\") + "hnh_corps.txt");  // le disque ne veut pas : le corps est fige quand meme, et c'est dit
    CHECK(p.Regler("corps.muscles", 9));
    p.Poser();
    CHECK(p.fx.t.Set("corps.figer", true) && p.O("corps.figer").on && p.Dit("pas pu être écrit"));
}

void Tout() {
    Tables();
    Curseurs();
    Figer();
    Avant();
    Carrures();
    AvecJames();
    Heros();
    Refus();
}

}  // namespace cor
