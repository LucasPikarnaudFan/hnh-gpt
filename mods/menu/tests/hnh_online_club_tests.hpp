// Le HNH Club dans F4 (hnh_online_club.hpp, hnh_online_page.hpp), avec un faux fournisseur : les lignes « club » de la charte, telles que la bibliotheque
// les ecrit. Inclus par hnh_online_page_tests.hpp, dans son espace `enl`. Aucun vrai nom, aucune vraie identite.

// Toute la page, a chaque etape : rien ne manque, rien ne deborde, pas deux rangees du meme nom, trois boutons au plus.
void Tenir(const Banc& b, int ligne) {
    std::set<std::string> vus;
    const auto* c = b.Ligne("C", "online");
    bool bon = c && c->size() == 5 && fen::Lettres((*c)[4]) <= 115;
    if (!bon) std::printf("  club, ligne %d : l'en-tete deborde ou manque\n", ligne);
    CHECK(bon);
    for (const auto& l : b.vu) {
        if (l[0] == "M") CHECK(fen::Lettres(l[3]) <= 130);
        if (l[0] == "C" && l[1] == "createur") break;  // la suite est a une autre page
        if (l[0] == "P") {
            bon = l.size() == 3 && l[2].size() == 6 && vus.count(l[1]);  // le point suit sa rangee
            if (!bon) std::printf("  club, ligne %d : point sans rangee, %s\n", ligne, l.size() > 1 ? l[1].c_str() : "");
            CHECK(bon);
        }
        if (l[0] != "O" || l[1].rfind("online.", 0) != 0) continue;
        bon = l.size() == 13 && !l[4].empty() && !l[11].empty() && !l[12].empty() && fen::Lettres(l[4]) <= 24 && fen::Lettres(l[11]) <= 60 && fen::Lettres(l[12]) <= 130 && Boutons(l[10]) &&
              std::count(l[10].begin(), l[10].end(), '|') <= 2 && vus.insert(l[1]).second && l[12].back() != ' ';
        if (!bon) std::printf("  club, ligne %d : %s [%s] [%s] [%s] [%s]\n", ligne, l[1].c_str(), l.size() > 4 ? l[4].c_str() : "", l.size() > 11 ? l[11].c_str() : "", l.size() > 12 ? l[12].c_str() : "", l.size() > 10 ? l[10].c_str() : "");
        CHECK(bon);
    }
}
#define TENIR(b) Tenir(b, __LINE__)

const std::string kMoiClub = "club\tmoi\tid=\"id-hote\" nom=\"Ana\" visible=true";
std::string UnAmi(const char* id, const char* nom, const char* etat, const char* suite = "partie=\"aucune\" joueurs=0 depuis=60 rejoindre=false") {
    return std::string("club\tami\tid=\"") + id + "\" nom=\"" + nom + "\" etat=\"" + etat + "\" " + suite;
}
const char* const kChezLui = "partie=\"ouverte\" joueurs=2 depuis=120 rejoindre=true";
// La rangee d'un ami : son numero ne se devine pas, son nom si.
std::string Rangee(const Banc& b, const std::string& nom, const char* debut = "online.club.") {
    for (const auto& l : b.vu)
        if (l[0] == "O" && l[1].rfind(debut, 0) == 0 && l[11].rfind(nom, 0) == 0) return l[1];
    return {};
}
std::vector<std::string> Ordre(const Banc& b) {
    std::vector<std::string> r;
    for (const auto& l : b.vu)
        if (l[0] == "O" && l[1].rfind("online.club.", 0) == 0) r.push_back(l[1]);
    return r;
}
std::string SectionDe(const Banc& b, const std::string& id) {
    std::string s;
    for (const auto& l : b.vu) {
        if (l[0] == "S") s = l[1];
        if (l[0] == "O" && l[1] == id) return s;
    }
    return {};
}
// Dans un jeu lance en ligne par le launcher, la bibliotheque parle aussi hors d'une partie.
struct EnLigneDuLauncher {
    EnLigneDuLauncher() { _putenv_s("HNH_ONLINE_RACINE", "C:\\essai"); }
    ~EnLigneDuLauncher() { _putenv_s("HNH_ONLINE_RACINE", ""); }
};

// Le launcher dit aussi ou garder les choix du personnage : sa page est la pendant une partie. Dans un dossier d'essai, jamais celui du joueur.
struct AvecPersonnage {
    fen::Dossier d;
    std::wstring local = std::wstring(32767, L'\0');
    AvecPersonnage() {
        local.resize(GetEnvironmentVariableW(L"LOCALAPPDATA", local.data(), 32767));
        const auto codes = d.ou / L"HNH Online codes";
        std::filesystem::create_directories(codes);
        _wputenv_s(L"LOCALAPPDATA", d.ou.c_str());
        _wputenv_s(L"HNH_CREATEUR_FICHIER", (codes / L"0123456789abcdef0123456789abcdef.perso").c_str());
        CHECK(!hnh_online::CodeLocal::Profil().empty());
    }
    ~AvecPersonnage() {
        _wputenv_s(L"HNH_CREATEUR_FICHIER", L"");
        _wputenv_s(L"LOCALAPPDATA", local.c_str());
    }
};

// La camera du joueur, ou celle d'une scene du jeu. Chaque banc neuf l'oublie.
void Camera(bool duJoueur) {
    g_bound.insert(H("IS_GAMEPLAY_CAM_RENDERING"));
    g_results[H("IS_GAMEPLAY_CAM_RENDERING")] = {duJoueur ? 1u : 0u};
}
// Hors d'une seance, les lignes se lisent deux fois par seconde.
void Donner(Banc& b, const std::vector<std::string>& l) {
    for (const std::string& s : l) g_f.lignes.push_back(EnVrai(s));
    b.Attendre(4, 300);
    CHECK(g_f.lignes.empty());
}

// La liste : personne, un ami, trois amis ; ce qu'on peut faire avec chacun, en un appui.
void ClubListe() {
    for (bool anglais : {false, true}) {
        Banc b(anglais);
        b.Parler(true);
        CHECK(b.Valeur("online.personne") == (anglais ? "one moment…" : "un instant…"));
        TENIR(b);
        b.Attendre(30, 300);  // le Club n'a rien dit : on dit quoi faire
        CHECK(b.Valeur("online.personne") == (anglais ? "no news" : "pas de nouvelles") && b.Aide("online.personne").find("launcher HNH") != std::string::npos == !anglais);
        b.Entendre({kMoiClub, "club\tfin"});
        CHECK(b.Nom("online.personne") == (anglais ? "Add a friend in the launcher" : "Ajoute un ami dans le launcher") && Ordre(b).empty() && !b.La("online.absents"));
        TENIR(b);
        b.Entendre({UnAmi("a1", "Éloïse", "absent", "partie=\"aucune\" joueurs=0 depuis=7300 rejoindre=false")});
        CHECK(b.Nom("online.personne") == (anglais ? "No friends online" : "Aucun ami connecté") && b.Nom("online.absents").find("(1)") != std::string::npos && Rangee(b, "Éloïse", "online.absent.").empty());
        b.Dire("agir\tonline.absents");
        CHECK(b.Valeur(Rangee(b, "Éloïse", "online.absent.")) == (anglais ? "seen 2 h ago" : "vu il y a 2 h"));
        TENIR(b);
        b.Entendre({UnAmi("a1", "Éloïse", "launcher")});
        const std::string e = Rangee(b, "Éloïse");
        CHECK(!e.empty() && !b.La("online.personne") && !b.La("online.absents") && b.Valeur(e) == (anglais ? "Invite" : "Inviter") && b.Nom(e.c_str()).find(anglais ? "launcher open" : "launcher ouvert") != std::string::npos);
        CHECK(b.Ligne("P", e) && SectionDe(b, e) == (anglais ? "Friends online" : "Amis connectés"));
        TENIR(b);
    }
    Banc b;
    b.Parler(true);
    b.Entendre({kMoiClub, UnAmi("a1", "Éloïse", "launcher"), UnAmi("a2", "Malik", "en_jeu", kChezLui), UnAmi("a3", "Un pseudo de vingt-quatre", "en_jeu", "partie=\"pleine\" joueurs=4 depuis=9 rejoindre=false"),
                UnAmi("id-ami", "Zoé", "dans_la_partie"), UnAmi("a4", "Noé", "absent", "partie=\"aucune\" joueurs=0 depuis=0 rejoindre=false attente=true"), "club\tfin"});
    g_f.demandes.clear();
    CHECK(b.Partie().Parle() && b.Ligne("C", "online") && (*b.Ligne("C", "online"))[3] == "HNH Club" && (*b.Ligne("C", "online"))[4].rfind("Ana · 2 joueurs, 2 places libres · liaison ", 0) == 0);
    const std::string e = Rangee(b, "Éloïse"), m = Rangee(b, "Malik"), u = Rangee(b, "Un pseudo");
    CHECK(Ordre(b) == (std::vector<std::string>{m, u, e}) && Rangee(b, "Zoé").empty());  // celui qu'on peut rejoindre d'abord ; Zoé a deja sa carte
    CHECK(b.Nom(m.c_str()) == "Malik · en partie, 2 joueurs" && b.Valeur(m) == "Inviter" && b.Boutons(m.c_str()) == "online.club.rejoindre." + m.substr(12) + "=Rejoindre");
    CHECK(b.Nom(u.c_str()).find("partie pleine") != std::string::npos && b.Valeur(u) == "Inviter" && b.Boutons(u.c_str()).empty());
    CHECK(b.Nom("online.absents") == "Amis absents (1)");
    TENIR(b);
    // inviter : un appui
    b.Dire("agir\t" + e);
    CHECK(b.Demande() == "club\tinviter\tid=\"a1\"");
    b.Entendre({"club\tinvitation\tid=\"a1\" nom=\"Éloïse\" sens=\"envoyee\" etat=\"attend\" texte=\"Invitation envoyée à Éloïse. En attente de sa réponse.\""});
    CHECK(b.Valeur(e) == "invitation envoyée" && b.Aide(e.c_str()) == "Invitation envoyée à Éloïse. En attente de sa réponse." && b.Message().find("Invitation envoyée") == 0);
    b.Dire("agir\t" + e);
    CHECK(g_f.demandes.empty());  // une fois suffit
    TENIR(b);
    b.Entendre({"club\tinvitation\tid=\"a1\" nom=\"Éloïse\" sens=\"envoyee\" etat=\"refusee\" texte=\"Éloïse ne vient pas cette fois.\""});
    CHECK(b.Valeur(e) == "Inviter" && b.Message() == "Éloïse ne vient pas cette fois.");
    // rejoindre quitte ma partie : deux appuis
    const std::string rejoindre = "agir\tonline.club.rejoindre." + m.substr(12);
    b.Dire(rejoindre);
    CHECK(g_f.demandes.empty() && b.Message().find("Tu quitteras cette partie") == 0 && b.Boutons(m.c_str()).find("=Confirmer") != std::string::npos);
    b.Dire(rejoindre);
    CHECK(b.Demande() == "club\trejoindre\tid=\"a2\"");
    // sa phrase, telle quelle
    b.Entendre({"refus\tclub.pleine\ttexte=\"La partie de Malik est pleine. Attends qu'une place se libère.\" texte_en=\"Full.\""});
    CHECK(b.Ton() == "non" && b.Message() == "La partie de Malik est pleine. Attends qu'une place se libère.");
    // un invite ne peut pas inviter : il n'a que « Rejoindre »
    Banc i;
    i.Parler(false);
    i.Entendre({kMoiClub, UnAmi("a1", "Éloïse", "launcher"), UnAmi("a2", "Malik", "en_jeu", kChezLui), "club\tfin"});
    CHECK(i.Champ(Rangee(i, "Éloïse").c_str(), 2) == "i" && i.Aide(Rangee(i, "Éloïse").c_str()).find("Seul l'hôte") == 0 && i.Valeur(Rangee(i, "Malik")) == "Rejoindre" && i.Boutons(Rangee(i, "Malik").c_str()).empty());
    TENIR(i);
    CHECK(!AuJournal("Malik") && !AuJournal("Éloïse"));  // aucun nom au journal
}

// Les amis changent d'etat pendant que le joueur navigue : aucune rangee ne bouge, et un appui ne fait jamais autre chose que ce qu'il montrait.
void ClubSansSaut() {
    Banc b;
    b.Parler(true);
    b.Entendre({kMoiClub, UnAmi("a1", "Bao", "launcher"), UnAmi("a2", "Chloé", "launcher"), UnAmi("a3", "Dario", "launcher"), "club\tfin"});
    g_f.demandes.clear();
    const std::vector<std::string> avant = Ordre(b);
    const std::string bao = Rangee(b, "Bao"), chloe = Rangee(b, "Chloé"), dario = Rangee(b, "Dario");
    CHECK(avant == (std::vector<std::string>{bao, chloe, dario}));
    b.Attendre(5, 300);
    b.Entendre({UnAmi("a1", "Bao", "absent"), UnAmi("a3", "Dario", "en_jeu", kChezLui), UnAmi("a4", "Aya", "en_jeu", kChezLui)});  // un part, un change, une arrive
    CHECK(Ordre(b) == (std::vector<std::string>{bao, chloe, dario, Rangee(b, "Aya")}));
    CHECK(b.Champ(bao.c_str(), 2) == "i" && b.Nom(bao.c_str()).find("Bao") == 0);  // parti : sa rangee reste, sans verbe
    TENIR(b);
    b.Dire("agir\t" + bao);
    CHECK(g_f.demandes.empty());
    // le verbe vient de changer : l'appui qui visait l'ancien ne compte pas, le suivant oui
    b.Entendre({"club\tinvitation\tid=\"a2\" nom=\"Chloé\" sens=\"recue\" etat=\"attend\" texte=\"Chloé t'invite dans sa partie.\""});
    CHECK(b.Valeur(chloe) == "Accepter" && Ordre(b)[1] == chloe);
    b.Dire("agir\t" + chloe);
    CHECK(g_f.demandes.empty() && b.Message().find("Chloé vient de changer") == 0);
    b.Attendre(3, 300);
    b.Dire("agir\t" + chloe);
    b.Dire("agir\t" + chloe);  // elle quitte ma partie : confirmer
    CHECK(b.Demande() == "club\taccepter\tid=\"a2\"");
    // un ami retire pendant ce temps
    b.Entendre({"club\tparti\tid=\"a3\""});
    CHECK(Rangee(b, "Dario").empty());
    b.Dire("agir\t" + dario);
    CHECK(g_f.demandes.empty() && b.Message().find("plus dans ta liste") != std::string::npos);
    // F4 fermee puis rouverte : l'ordre se refait, et le Club est devant
    b.Dire("ferme");
    CHECK(b.f.Modele().find("\nC\tclub\tmonde\tHNH Club\t") != std::string::npos && b.f.Modele().find("\nC\tonline\t") == std::string::npos);
    b.Dire("ouvre");
    CHECK(b.Ligne("C") && (*b.Ligne("C"))[1] == "online" && Rangee(b, "Bao").empty() && !b.Ligne("C", "club"));
    CHECK(Ordre(b).front() == Rangee(b, "Aya") || Ordre(b).front() == Rangee(b, "Chloé"));
    TENIR(b);
}

// Une invitation : un bandeau discret F4 fermee, jamais par-dessus une visee ni une scene ; « Accepter » et « Plus tard » dans la page ; puis elle se perime.
void ClubInvitations() {
    const std::string recue = "club\tinvitation\tid=\"a2\" nom=\"Malik\" sens=\"recue\" etat=\"attend\" texte=\"Malik t'invite dans sa partie.\" texte_en=\"Malik invites you to their game.\"";
    Banc b;
    b.Parler(true);
    b.Entendre({kMoiClub, UnAmi("a2", "Malik", "en_jeu", kChezLui), "club\tfin"});
    b.Attendre(30, 300);  // les annonces d'avant sont passees
    b.Dire("ferme");
    b.Attendre(30, 300);
    CHECK(b.AEcran().empty());
    // une scene du jeu : la camera n'est plus celle du joueur
    Camera(true);
    b.Entendre({recue});
    CHECK(b.AEcran() == "Malik t'invite dans sa partie. F4 pour répondre.");
    Camera(false);
    b.Attendre(2, 300);
    CHECK(b.AEcran().empty());
    b.Attendre(60, 300);  // elle attend la fin de la scene, meme longue
    CHECK(b.AEcran().empty());
    Camera(true);
    b.Attendre(2, 300);
    CHECK(b.AEcran().find("Malik t'invite") == 0);
    b.Attendre(40, 300);
    CHECK(b.AEcran().empty());  // dite une fois, huit secondes
    b.Entendre({recue});
    CHECK(b.AEcran().empty());  // redite par la bibliotheque : pas une de plus
    b.Dire("ouvre");
    std::string a = Rangee(b, "Malik t'invite", "online.appel.");
    CHECK(!a.empty() && SectionDe(b, a) == "À toi de répondre" && b.Valeur(a) == "Accepter" && b.Boutons(a.c_str()) == "online.plustard." + a.substr(13) + "=Plus tard");
    const auto attendent = [&] { const auto* n = b.Ligne("N", "online"); return n ? (*n)[2] : std::string("?"); };  // le nombre a cote du nom de la page
    CHECK(attendent() == "1");
    TENIR(b);
    b.Dire("agir\tonline.plustard." + a.substr(13));
    CHECK(attendent() == "0" && Rangee(b, "Malik t'invite", "online.appel.").empty() && b.Valeur(Rangee(b, "Malik")) == "Accepter" && b.Boutons(Rangee(b, "Malik").c_str()).find("=Non merci") != std::string::npos);
    TENIR(b);
    // elle se perime : plus rien a accepter, et un clic en retard le dit
    b.Entendre({"club\tinvitation\tid=\"a2\" nom=\"Malik\" sens=\"recue\" etat=\"expiree\" texte=\"L'invitation de Malik a expiré. Demande-lui de t'inviter de nouveau.\""});
    CHECK(b.Message().find("L'invitation de Malik a expiré.") == 0 && b.Valeur(Rangee(b, "Malik")) == "Inviter");
    g_f.demandes.clear();
    b.Dire("agir\t" + a);
    CHECK(g_f.demandes.empty() && b.Message().find("Trop tard") == 0);
    // perimee avant d'avoir ete dite : elle ne s'affiche pas
    b.Dire("ferme");
    b.Attendre(40, 300);
    Camera(false);
    b.Entendre({recue});
    b.Entendre({"club\tinvitation\tid=\"a2\" nom=\"Malik\" sens=\"recue\" etat=\"expiree\" texte=\"x\""});
    Camera(true);
    b.Attendre(3, 300);
    CHECK(b.AEcran().find("t'invite") == std::string::npos);
    // une demande d'ami, plus discrete ; accepter, refuser
    b.Dire("ouvre");
    b.Attendre(3, 300);
    b.Entendre({"club\tdemande\tid=\"n1\" nom=\"Inès\"", "club\tdemande\tid=\"n2\" nom=\"Tom\""});
    a = Rangee(b, "Inès", "online.appel.");
    const std::string t = Rangee(b, "Tom", "online.appel.");
    CHECK(attendent() == "2" && SectionDe(b, a) == "Amis connectés" && b.Nom(a.c_str()) == "Inès veut être ton ami" && b.Boutons(a.c_str()) == "online.non." + a.substr(13) + "=Refuser");
    TENIR(b);
    g_f.demandes.clear();
    b.Dire("agir\t" + a);
    CHECK(b.Demande() == "club\tajouter\tid=\"n1\" nom=\"Inès\"" && Rangee(b, "Inès", "online.appel.").empty());
    b.Dire("agir\tonline.non." + t.substr(13));
    CHECK(b.Demande() == "club\tecarter\tid=\"n2\"" && Rangee(b, "Tom", "online.appel.").empty());
    // croise dans une partie : l'ajouter ; encore la, c'est sur sa carte
    b.Entendre({"club\trencontre\tid=\"id-ami\" nom=\"Zoé\"", "club\trencontre\tid=\"n3\" nom=\"Sacha\""});
    CHECK(Rangee(b, "Zoé", "online.croise.").empty() && b.Nom(Rangee(b, "Sacha", "online.croise.").c_str()) == "Sacha · croisé dans une partie");
    g_f.demandes.clear();
    b.Dire("agir\t" + Rangee(b, "Sacha", "online.croise."));
    CHECK(b.Demande() == "club\tajouter\tid=\"n3\" nom=\"Sacha\"");
    TENIR(b);
    // en anglais, la phrase anglaise de la bibliotheque
    Banc e(true);
    e.Parler(true);
    e.Entendre({kMoiClub, UnAmi("a2", "Malik", "en_jeu", kChezLui), "club\tfin"});
    e.Entendre({"club\tinvitation\tid=\"a2\" nom=\"Malik\" sens=\"envoyee\" etat=\"acceptee\" texte=\"Malik arrive.\" texte_en=\"Malik is on the way.\""});
    CHECK(e.Message() == "Malik is on the way." && e.Ton() == "ok");
    e.Entendre({"refus\tclub.absent\ttexte=\"Malik est absent.\" texte_en=\"Malik is away.\""});
    CHECK(e.Message() == "Malik is away.");
    TENIR(e);
}

// Viser : le bandeau attend.
void ClubPasEnVisant() {
    Banc b;
    b.Parler(true);
    b.Entendre({kMoiClub, UnAmi("a2", "Malik", "en_jeu", kChezLui), "club\tfin"});
    b.Attendre(30, 300);
    b.Dire("ferme");
    b.Attendre(30, 300);
    Camera(true);
    for (const char* n : {"IS_PLAYER_FREE_AIMING", "GET_PLAYER_INDEX", "IS_PED_SHOOTING"}) g_bound.insert(H(n));
    g_results[H("IS_PLAYER_FREE_AIMING")] = {1};
    g_results[H("IS_PED_SHOOTING")] = {1};
    b.Attendre(5, 300);
    const bool vise = (b.Partie().Moi().drapeaux & (HNH_VISE | HNH_TIRE)) != 0;
    b.Entendre({"club\tinvitation\tid=\"a2\" nom=\"Malik\" sens=\"recue\" etat=\"attend\" texte=\"x\""});
    CHECK(vise && b.AEcran().empty());
    g_results[H("IS_PLAYER_FREE_AIMING")] = {0};
    g_results[H("IS_PED_SHOOTING")] = {0};
    b.Attendre(5, 300);
    CHECK((b.Partie().Moi().drapeaux & (HNH_VISE | HNH_TIRE)) == 0 && b.AEcran().find("Malik t'invite") == 0);
}

// « club partir » : le menu ouvre la partie de l'ami au bon moment, jamais pendant une mission ni une scene.
void ClubPartir() {
    static bool mission;
    const std::string partir = "club\tpartir\tid=\"a2\" nom=\"Malik\"";
    for (int cas : {0, 1, 2, 3}) {  // tout de suite ; une mission ; une scene ; annule
        Banc b;
        Camera(true);
        mission = cas == 1;
        b.Partie().mission = [](const shvi_entity_ref&) { return mission; };
        b.Parler(true);
        b.Entendre({kMoiClub, UnAmi("a2", "Malik", "en_jeu", kChezLui), "club\tfin"});
        b.Attendre(3, 300);
        if (cas == 2) Camera(false);
        const int ordres = g_f.ordres, quittes = g_f.quittes;
        b.Entendre({partir});
        b.Attendre(4, 300);
        if (cas == 1 || cas == 2) {
            CHECK(g_f.ordres == ordres && b.Nom("online.depart") == "Tu rejoins Malik" && b.Valeur("online.depart") == (cas == 1 ? "après ta mission" : "après la scène") && SectionDe(b, "online.depart") == "À toi de répondre");
            CHECK(b.Message() == (cas == 1 ? "Tu rejoindras Malik après ta mission." : "Tu rejoindras Malik après la scène."));
            TENIR(b);
            b.Attendre(200, 300);  // une minute : elle attend toujours, sans le redire
            CHECK(g_f.ordres == ordres && b.La("online.depart"));
            mission = false;
            Camera(true);
            b.Attendre(4, 300);
        }
        CHECK(g_f.ordres == ordres + 1 && g_f.quittes == quittes + 1 && !b.La("online.depart") && b.Partie().Active());
        b.Attendre(20, 300);
        CHECK(g_f.ordres == ordres + 1);  // une seule fois
        if (cas != 3) continue;
        g_f.phase = HNH_HOTE;
        mission = true;
        b.Attendre(3, 300);
        b.Entendre({partir});
        b.Attendre(4, 300);
        CHECK(b.La("online.depart"));
        g_f.demandes.clear();
        b.Dire("agir\tonline.depart.annuler");
        CHECK(b.Demande() == "club\tannuler\tid=\"a2\"");  // sinon la bibliotheque dirait, cinq minutes plus tard, que ce depart a trop attendu
        mission = false;
        b.Attendre(10, 300);
        CHECK(g_f.ordres == ordres + 1 && !b.La("online.depart"));
        // oublie avant la bibliotheque : passe ce delai, elle rouvrirait l'ancienne partie
        mission = true;
        b.Attendre(3, 300);
        b.Entendre({partir});
        b.Attendre(300, 1000);
        mission = false;
        b.Attendre(10, 300);
        CHECK(g_f.ordres == ordres + 1 && !b.La("online.depart"));
    }
    mission = false;
}

// Hors d'une partie : dans un jeu lance en ligne, les amis se voient des la premiere ouverture de F4, et on part les rejoindre d'un appui.
void ClubEnSolo() {
    {   // un jeu lance en solo : rien n'est charge, la page dit comment faire
        Banc b;
        b.Attendre(50, 300);
        CHECK(g_f.charges == 0 && b.Valeur("online.personne") == "dans le launcher" && !b.La("online.voir") && !b.La("online.solo"));
        b.Dire("agir\tonline.voir");
        CHECK(g_f.charges == 0);
        TENIR(b);
    }
    EnLigneDuLauncher ici;
    Banc b(false, true, {}, true);
    CHECK(g_f.charges == 1 && g_f.demandes == std::vector<std::string>{"club\tlister"} && !b.Partie().Active());
    g_f.demandes.clear();
    Camera(true);
    b.Attendre(3, 300);
    Donner(b, {kMoiClub, UnAmi("a1", "Éloïse", "launcher"), UnAmi("a2", "Malik", "en_jeu", kChezLui), "club\tfin"});
    CHECK((*b.Ligne("C", "online"))[4] == "Ana · 2 amis connectés. Invite-les, ou rejoins-les.");
    const std::string m = Rangee(b, "Malik"), e = Rangee(b, "Éloïse");
    CHECK(b.Valeur(m) == "Rejoindre" && b.Boutons(m.c_str()).find("=Inviter") != std::string::npos && b.Valeur(e) == "Inviter");
    TENIR(b);
    // pas un appel de plus au jeu, F4 fermee ; la bibliotheque, elle, toutes les deux secondes
    b.Dire("ferme");
    b.Attendre(10, 300);
    std::size_t appels = g_calls.size();
    g_f.appels = 0;
    b.Attendre(200, 100);
    const std::size_t avec = g_calls.size() - appels;
    CHECK(g_f.appels >= 9 && g_f.appels <= 11);
    {
        Banc sans(false, false);  // les memes pas, la page absente
        sans.Attendre(7, 300);
        sans.Dire("ferme");
        sans.Attendre(10, 300);
        appels = g_calls.size();
        sans.Attendre(200, 100);
        if (g_calls.size() - appels != avec) std::printf("  club, solo : %zu appels au jeu au lieu de %zu\n", avec, g_calls.size() - appels);
        CHECK(g_calls.size() - appels == avec);
    }
    // rejoindre : une demande, puis la bibliotheque dit de partir
    Banc c(false, true, {}, true);
    Camera(true);
    Donner(c, {kMoiClub, UnAmi("a2", "Malik", "en_jeu", kChezLui), "club\tfin"});
    g_f.demandes.clear();
    c.Dire("agir\t" + Rangee(c, "Malik"));
    CHECK(c.Demande() == "club\trejoindre\tid=\"a2\"");
    g_f.lignes.push_back(EnVrai("club\tpartir\tid=\"a2\" nom=\"Malik\""));
    c.Attendre(6, 300);
    CHECK(g_f.ordres == 1 && c.Partie().Active() && !c.La("online.depart"));
    g_f.phase = HNH_DEDANS;
    g_f.place = 1;
    g_f.presents = 3;
    c.Attendre(3, 300);
    CHECK(c.Partie().Parle() && std::count(g_f.demandes.begin(), g_f.demandes.end(), "club\tlister") == 1);  // une seance neuve : la liste est redemandee
    // inviter depuis le solo : la partie s'ouvre d'elle-meme
    Banc d(false, true, {}, true);
    Camera(true);
    Donner(d, {kMoiClub, UnAmi("a1", "Éloïse", "launcher"), "club\tfin"});
    g_f.demandes.clear();
    d.Dire("agir\t" + Rangee(d, "Éloïse"));
    CHECK(d.Demande() == "club\tinviter\tid=\"a1\"" && d.Message().find("Ta partie s'ouvre") == 0);
    d.Partie().mission = [](const shvi_entity_ref&) { return true; };
    Donner(d, {"club\tpartir\tid=\"a1\" nom=\"Éloïse\""});
    CHECK(d.Nom("online.depart") == "Ta partie s'ouvre" && d.Message() == "Ta partie s'ouvrira après ta mission." && g_f.ordres == 0);
    TENIR(d);
    // annulee : la bibliotheque l'apprend aussi, sinon ma prochaine partie l'inviterait encore
    d.Dire("agir\tonline.depart.annuler");
    CHECK(d.Demande() == "club\tannuler\tid=\"a1\"");
    CHECK(!d.La("online.depart") && d.Message() == "Annulé : tu restes ici.");
    d.Partie().mission = [](const shvi_entity_ref&) { return false; };
    d.Attendre(10, 300);
    CHECK(g_f.ordres == 0);
    // une longue scene des le debut : on ne part pas au milieu, et trois minutes sans jamais voir la camera du joueur, on ne la croit plus
    for (bool longue : {false, true}) {
        Banc s(false, true, {}, true);
        Camera(!longue);
        s.Attendre(4, 300);
        Camera(false);
        Donner(s, {kMoiClub, UnAmi("a2", "Malik", "en_jeu", kChezLui), "club\tfin", "club\tpartir\tid=\"a2\" nom=\"Malik\""});
        s.Attendre(150, 1000);
        CHECK(g_f.ordres == 0 && s.La("online.depart"));
        s.Attendre(60, 1000);
        CHECK(g_f.ordres == (longue ? 1 : 0));
    }
    // sans reponse du tout, on le dit
    Banc r(false, true, {}, true);
    Donner(r, {kMoiClub, UnAmi("a1", "Éloïse", "launcher"), "club\tfin"});
    r.Dire("agir\t" + Rangee(r, "Éloïse"));
    r.Attendre(60, 300);
    CHECK(r.Message().find("Le Club ne répond pas") == 0);
    // le launcher se ferme : la page le dit, sans rien crier ; il revient, tout revient
    g_f.demandes.clear();
    Donner(r, {UnAmi("a1", "Éloïse", "absent"), "refus\tclub.ferme\ttexte=\"Le launcher est fermé. Ouvre-le pour voir tes amis.\" texte_en=\"x\""});
    CHECK(r.Valeur(Rangee(r, "Éloïse")) != "Inviter" && r.Message().find("fermé") == std::string::npos);
    CHECK(r.Valeur("online.personne") == "launcher fermé" && Rangee(r, "Éloïse").empty());  // tout de suite : « partie a l'instant » serait faux, elle joue peut-etre encore
    TENIR(r);
    r.Dire("ferme");
    r.Dire("ouvre");
    CHECK(r.Valeur("online.personne") == "launcher fermé");
    TENIR(r);
    r.Attendre(40, 300);
    CHECK(std::count(g_f.demandes.begin(), g_f.demandes.end(), "club\tlister") >= 1);
    Donner(r, {UnAmi("a1", "Éloïse", "launcher"), "club\tfin"});
    CHECK(r.Valeur(Rangee(r, "Éloïse")) == "Inviter" && !r.La("online.personne"));
    // la case du joueur : coupee, plus rien ; elle se garde
    r.Dire("regler\tonline.solo\t0");
    CHECK(r.dossier.Texte("hnh_club.txt") == "annonces 1\nsolo 0\n");
    r.Attendre(4, 300);
    CHECK(r.La("online.voir") && Rangee(r, "Éloïse").empty());
    g_f.appels = 0;
    r.Attendre(50, 300);
    CHECK(g_f.appels == 0);
    r.Dire("agir\tonline.voir");
    r.Dire("regler\tonline.annonces\t0");
    r.Attendre(3, 300);
    CHECK(g_f.appels > 0);
    Donner(r, {kMoiClub, "club\tfin"});
    r.Dire("regler\tonline.annonces\t0");
    CHECK(r.dossier.Texte("hnh_club.txt") == "annonces 0\nsolo 1\n" && r.Valeur("online.annonces") == "0");
}

// La carte d'un joueur : sa couleur, son etat en mots, sa distance, sa liaison ; les gestes a un appui.
void ClubCarte() {
    Banc b;
    b.Parler(true);
    b.Entendre({"joueur\tla\tplace=2 id=\"id-3\" nom=\"Jean-Émile de la Tourette\" role=\"invite\" present=true ping=300", kMoiClub, UnAmi("id-3", "Jean-Émile", "dans_la_partie"), "club\tfin"});
    g_f.presents = 7;
    b.Image(300);
    TENIR(b);
    CHECK(SectionDe(b, "online.joueur.1") == "Dans la partie" && b.Nom("online.joueur.1") == "Zoé" && b.Valeur("online.joueur.1").rfind("liaison ", 0) == 0);  // pas encore de position : rien d'invente
    CHECK((b.Ligne("P", "online.joueur.1") != nullptr) == hnh_online::ReperesPermis() && !b.Ligne("P", "online.joueur.0"));
    if (const auto* p = b.Ligne("P", "online.joueur.1")) CHECK((*p)[2] == "54F4E3");
    CHECK(b.Boutons("online.joueur.1").find("online.mots.1=Message|") == 0 && b.Boutons("online.joueur.1").find("|online.plus.1=Plus") != std::string::npos);
    // plus : ami, silence, et les gestes de l'hote ; une seule carte depliee a la fois
    b.Dire("agir\tonline.plus.1");
    CHECK(b.La("online.muet.1") && b.Valeur("online.ajouter.1") == "Ajouter" && b.La("online.sortir.1") && SectionDe(b, "online.sortir.1") == "Dans la partie");
    TENIR(b);
    b.Dire("agir\tonline.plus.2");
    CHECK(!b.La("online.muet.1") && b.Valeur("online.ajouter.2") == "ton ami" && SectionDe(b, "online.sortir.1") == "Pour l'hôte");
    TENIR(b);
    g_f.demandes.clear();
    b.Dire("agir\tonline.ajouter.1");
    CHECK(b.Demande() == "club\tajouter\tid=\"id-ami\" nom=\"Zoé\"");
    // un message tout pret : son nom devant, a plus de deux
    b.Dire("agir\tonline.mots.1");
    CHECK(b.La("online.motsa.1") && b.La("online.motsb.1") && b.Boutons("online.motsa.1").find("online.mot.1.0=Viens ici|") == 0);
    TENIR(b);
    b.Dire("agir\tonline.mot.1.0");
    CHECK(b.Demande() == "chat\tdire\ttexte=\"Zoé, viens ici !\" groupe=false");
    b.Attendre(20, 300);
    b.Dire("agir\tonline.vite.1");
    CHECK(b.Demande() == "chat\tdire\ttexte=\"On y va !\" groupe=false");
    b.Attendre(20, 300);
    b.Dire("agir\tonline.mots.1");
    CHECK(!b.La("online.motsa.1"));  // un second appui replie
    for (const char* o : {"agir\tonline.mot.0.0", "agir\tonline.mot.3.0", "agir\tonline.mot.1.9", "agir\tonline.mot.1.", "agir\tonline.vite.9", "agir\tonline.plus.9", "agir\tonline.club.999", "agir\tonline.appel.999", "agir\tonline.croise.7"}) b.Dire(o);
    CHECK(g_f.demandes.empty());
    // couper ses messages : chez moi, par identite
    b.Dire("agir\tonline.muet.1");
    b.Entendre({"chat\tdit\tplace=1 nom=\"Zoé\" texte=\"Allô ?\" groupe=false", "chat\tdit\tplace=2 nom=\"Jean-Émile\" texte=\"Salut\" groupe=false"});
    CHECK(b.Message().find("Allô") == std::string::npos);
    int paroles = 0;
    for (const auto& l : b.vu) paroles += l[0] == "O" && l[1].rfind("online.parole.", 0) == 0 && l[12].find("Allô") != std::string::npos;
    CHECK(!paroles);
    b.Dire("agir\tonline.plus.1");
    CHECK(b.Valeur("online.muet.1") == "Remettre");
    b.Entendre({"joueur\tla\tplace=1 id=\"id-neuf\" nom=\"Max\" role=\"invite\" present=true ping=9"});  // un autre a sa place : ni sa carte depliee, ni son silence
    CHECK(!b.La("online.muet.1"));
    b.Dire("agir\tonline.plus.1");
    CHECK(b.Valeur("online.muet.1") == "Couper");
    TENIR(b);
    // il part : la carte s'en va, et la page le dit en mots simples
    b.Dire("agir\tonline.plus.2");
    g_f.presents = 3;
    b.Image(300);
    CHECK(!b.La("online.joueur.2") && !b.La("online.muet.2"));
    TENIR(b);
}

// Ce qu'un joueur fait, en mots, et ou il est. Rien n'est dit de ce qu'on ne sait pas.
void ClubEtats() {
    Banc b;
    b.Parler(true);
    b.Entendre({"joueur\tla\tplace=2 id=\"id-3\" nom=\"Marc\" role=\"invite\" present=true ping=20"});
    g_f.presents = 7;
    for (std::uint32_t p : {1u, 2u}) {
        HnhEtat& e = g_f.autres[p];
        e.pos[0] = 30.0f * static_cast<float>(p);
        e.pos[1] = 40.0f * static_cast<float>(p);
        e.pos[2] = 5;
        e.modele = 0x1234;
        e.drapeaux = HNH_VIVANT;
        e.sante = 150;
        e.siege = -1;
        g_f.frais[p] = true;
    }
    g_results[H("GET_ENTITY_COORDS")] = {PackXY(0, 0), F(5)};
    const auto nom = [&](const char* id) { b.Image(300); return b.Nom(id); };
    CHECK(nom("online.joueur.1") == "Zoé · à pied" && b.Valeur("online.joueur.1").rfind("50\xC2\xA0m · liaison ", 0) == 0);
    TENIR(b);
    g_f.autres[1].vehicule = 7;
    CHECK(nom("online.joueur.1") == "Zoé · en voiture");
    g_f.autres[2].vehicule = 7;
    g_f.autres[2].siege = 0;
    CHECK(nom("online.joueur.2") == "Marc · passager de Zoé");
    g_f.frais[1] = false;  // le conducteur ne se voit plus : on ne l'invente pas
    CHECK(nom("online.joueur.2") == "Marc · passager" && b.Nom("online.joueur.1") == "Zoé");
    g_f.autres[2].drapeaux = HNH_VIVANT | HNH_EN_MISSION;
    CHECK(nom("online.joueur.2") == "Marc · en mission");
    g_f.autres[2].drapeaux = HNH_VIVANT | HNH_EN_MISSION | HNH_PAUSE;
    CHECK(nom("online.joueur.2") == "Marc · en pause");
    g_f.autres[2].drapeaux = 0;
    CHECK(nom("online.joueur.2") == "Marc · mort");
    // un nom long cede la place : l'etat se lit toujours en entier (vu coupe sur les images)
    g_f.autres[2].drapeaux = HNH_VIVANT;
    g_f.frais[1] = true;
    b.Entendre({"joueur\tla\tplace=2 id=\"id-3\" nom=\"Jean-Émile de la Tourette\" role=\"invite\" present=true ping=20"});
    CHECK(nom("online.joueur.2").rfind("Jean-Émile", 0) == 0 && b.Nom("online.joueur.2").ends_with("… · passager de Zoé") && b.Nom("online.joueur.2").size() <= 44);
    g_f.autres[2].vehicule = 0;
    CHECK(nom("online.joueur.2").ends_with(" · à pied") && b.Nom("online.joueur.2").size() > 30);
    // l'en-tete et les cartes disent la meme liaison ; le retard se dit en mots, le chiffre entre parentheses
    CHECK((*b.Ligne("C", "online"))[4].find("liaison très bonne") == std::string::npos);
    CHECK(b.Aide("online.joueur.1").find("Tu le vois ") != std::string::npos);
    for (float loin : {900.0f, 4321.0f, 15000.0f}) {
        g_f.autres[2].pos[0] = loin;
        b.Image(300);
        TENIR(b);
        CHECK(b.Valeur("online.joueur.2").find(loin < 1000 ? "m · liaison" : "km · liaison") != std::string::npos);
    }
}

// Les gestes choisis : un bloc a part, seulement dans une partie. Grise quand ce n'est pas possible, sans un mot d'erreur.
void ClubGestes() {
    Banc b;
    const bool sait = [](auto& p) { return requires { p.Geste(1u); }; }(b.Partie()) && hnh_online::ModeStable() && hnh_online::NiveauCombat() >= 1;
    CHECK(!b.La("online.gestes"));
    b.Parler(true);
    b.Attendre(5, 300);
    CHECK(b.La("online.gestes") == sait);
    if (!sait) return;
    const auto libre = [&] { return b.Champ("online.gestes", 3) == "u" && b.Valeur("online.gestes") == "les autres le voient"; };
    const auto grise = [&] { return b.Champ("online.gestes", 3).empty() && b.Valeur("online.gestes") == "pas maintenant"; };
    CHECK(libre() && SectionDe(b, "online.gestes") == "Gestes" && b.Boutons("online.gestes") == "online.geste.1=Mains en l'air|online.geste.2=Saluer|online.geste.3=Avoir peur");
    TENIR(b);
    g_f.demandes.clear();
    const std::string dit = b.Message();
    b.Dire("agir\tonline.geste.2");  // fait, ou refuse par le geste lui-meme : grise alors un instant
    CHECK((libre() || grise()) && b.Message() == dit && g_f.demandes.empty());
    TENIR(b);
    b.Attendre(8, 300);
    CHECK(libre());
    b.Dire("agir\tonline.geste.0");
    b.Dire("agir\tonline.geste.4");
    CHECK(libre() && b.Message() == dit);  // pas un geste : rien
    b.Partie().mission = [](const shvi_entity_ref&) { return true; };
    b.Attendre(8, 300);
    CHECK(grise());
    b.Dire("agir\tonline.geste.1");
    CHECK(grise() && b.Message() == dit && g_f.demandes.empty());
    TENIR(b);
}

// Sans droit de mods, la fenetre ne montre que le HNH Club et le personnage, comme avant ; aucun texte n'en parle.
void ClubDroits() {
    for (const char* droits : {"droits\tmoi\tmods=false", static_cast<const char*>(nullptr)}) {
        Banc b;
        b.Parler(false, droits);
        b.Entendre({kMoiClub, UnAmi("a2", "Malik", "en_jeu", kChezLui), "club\tfin"});
        b.Attendre(20, 300);
        std::vector<std::string> pages;
        for (const auto& l : b.vu) if (l[0] == "C") pages.push_back(l[1]);
        CHECK(!pages.empty() && pages[0] == "online" && std::all_of(pages.begin(), pages.end(), [](const std::string& p) { return p == "online" || p == "createur"; }));
        CHECK(!b.La("player.god") && !b.La("online.sortir.0") && !b.La("online.sortir.1") && !b.La("online.passer.1"));
        for (const auto& l : b.vu)
            for (std::size_t k = 3; k < l.size(); ++k) CHECK(l[0] != "O" || l[k].find("autoris") == std::string::npos);
        TENIR(b);
    }
}

// « X est connecté » : rare, reglable, jamais au premier chargement ni a un simple redemarrage.
void ClubAnnonces() {
    Banc b;
    Camera(true);
    b.Parler(true);
    b.Entendre({kMoiClub, UnAmi("a1", "Éloïse", "launcher"), UnAmi("a2", "Malik", "absent"), UnAmi("a3", "Inès", "absent"), "club\tfin"});
    b.Attendre(30, 300);
    b.Dire("ferme");
    b.Attendre(30, 300);
    CHECK(b.AEcran().empty());
    b.Entendre({UnAmi("a2", "Malik", "launcher"), UnAmi("a3", "Inès", "launcher")});
    CHECK(b.AEcran() == "Malik est connecté.");
    b.Attendre(40, 300);
    CHECK(b.AEcran().empty());  // une seule : la seconde arrivait dans la demi-minute
    b.Attendre(150, 300);
    b.Entendre({UnAmi("a2", "Malik", "absent")});
    b.Entendre({UnAmi("a2", "Malik", "launcher")});  // il relance son launcher
    CHECK(b.AEcran().empty());
    b.f.LaPageEnLigne().Regler("online.annonces", 0);
    b.Entendre({UnAmi("a4", "Nour", "absent")});
    b.Entendre({UnAmi("a4", "Nour", "launcher")});
    CHECK(b.AEcran().empty());
    // les joueurs de la partie, eux, s'annoncent : arrive, puis parti
    HnhEvenement e{};
    e.sorte = HNH_EV_ARRIVEE;
    e.de = 1;
    e.vers = 0xFFFFFFFFu;
    g_f.evenements = {e};
    b.Image(300);
    CHECK(b.AEcran() == "Zoé a rejoint la partie." || b.AEcran().find("Zoé") == 0);
}

// Le nom de la fenetre : « Club » quand elle ne montre que lui et le personnage. Sans ligne T, « Mods » : l'hote, et le solo.
void ClubTitre() {
    AvecPersonnage ici;
    const auto nom = [](const Banc& b) {
        std::string s;
        for (const auto& l : b.vu)
            if (l[0] == "T") s += l.size() == 3 ? l[1] + ", " + l[2] : "?";
        return s;
    };
    for (bool anglais : {false, true}) {
        Banc b(anglais);
        CHECK(nom(b).empty() && b.La("player.god"));  // en solo
        b.Parler(false, "droits\tmoi\tmods=false");
        CHECK(nom(b) == "Club, F4" && b.Ligne("C", "online") && b.Ligne("C", "createur") && !b.La("player.god"));
        TENIR(b);
        b.Dire("ferme");
        CHECK(b.f.Modele().find("\nT\tClub\tF4\n") != std::string::npos);  // fenetre fermee : pret pour sa premiere image
        b.Dire("ouvre");
        b.Dire("agir\tonline.quitter");
        b.Attendre(5, 300);
        CHECK(nom(b).empty() && b.La("player.god"));
    }
    Banc h;
    h.Parler(true);
    CHECK(nom(h).empty() && h.La("player.god"));  // l'hote
    h.Dire("ferme");
    CHECK(h.f.Modele().find("\nT\t") == std::string::npos);
    h.Dire("ouvre");
    h.Entendre({"droits\tmoi\tmods=false"});  // il a passe la main : le nom suit ce que la fenetre montre
    CHECK(nom(h) == "Club, F4" && !h.La("player.god"));
}

// Une partie quittee : la page revient au solo, sans rien de la partie, et sans appel de trop.
void ClubApres() {
    Banc b;
    b.Parler(true);
    b.Entendre({kMoiClub, UnAmi("a2", "Malik", "en_jeu", kChezLui), "club\tfin"});
    b.Dire("agir\tonline.plus.1");
    b.Dire("agir\tonline.quitter");
    b.Attendre(5, 300);
    CHECK(b.La("online.creer") && !b.La("online.joueur.0") && !b.La("online.muet.1") && Rangee(b, "Malik").empty() && b.Valeur("online.personne") == "dans le launcher");
    TENIR(b);
}

// Trouve par le banc a deux programmes (menu-quatre/club-reel.ps1), avec la vraie bibliotheque.
void ClubReel() {
    const auto places = [](int n) { return "invitation\tprete\tcode=\"hnh-essai-0001\" numero=1 places=" + std::to_string(n) + " salon=true"; };
    const auto entete = [](const Banc& b) { return (*b.Ligne("C", "online"))[4]; };
    {   // les places de MA partie, pas toujours quatre ; pleine, elle n'invite plus
        Banc b;
        b.Parler(true);
        b.Entendre({kMoiClub, UnAmi("a2", "Malik", "en_jeu"), "club\tfin"});
        CHECK(entete(b).find("2 joueurs, 2 places libres") != std::string::npos && b.Valeur(Rangee(b, "Malik")) == "Inviter");
        for (int n : {0, 5, 99}) {
            b.Entendre({places(n)});  // impossible : pas cru
            CHECK(entete(b).find("2 joueurs, 2 places libres") != std::string::npos);
        }
        b.Entendre({places(3)});
        CHECK(entete(b).find("2 joueurs, 1 place libre") != std::string::npos && b.Valeur(Rangee(b, "Malik")) == "Inviter");
        b.Entendre({places(2)});
        CHECK(entete(b).find("2 joueurs, partie complète") != std::string::npos && b.Valeur(Rangee(b, "Malik")) != "Inviter" && b.Aide(Rangee(b, "Malik").c_str()).find("Ta partie est complète") == 0);
        TENIR(b);
        g_f.presents = 1;
        b.Attendre(3, 300);
        CHECK(b.Valeur("online.seul") == "1 place libre" && b.Valeur(Rangee(b, "Malik")) == "Inviter");
        TENIR(b);
    }
    {   // chez un autre, je ne connais pas ses places ; pleine, un ami qui y joue me le dit
        Banc b;
        b.Parler(false);
        b.Entendre({kMoiClub, UnAmi("id-hote", "Ana", "dans_la_partie", "partie=\"ouverte\" joueurs=2 depuis=9 rejoindre=false"), "club\tfin"});
        CHECK(entete(b).find("2 joueurs, 2 places libres") != std::string::npos);
        b.Entendre({UnAmi("id-hote", "Ana", "dans_la_partie", "partie=\"pleine\" joueurs=2 depuis=9 rejoindre=false")});
        CHECK(entete(b).find("2 joueurs, partie complète") != std::string::npos);
    }
    {   // je quitte ma partie : dans la meme demi-seconde, « Inviter » ne part pas pour celle qui se ferme. Apres, il ouvre la suivante.
        EnLigneDuLauncher ici;
        Banc b(false, true, {}, true);
        Camera(true);
        Donner(b, {kMoiClub, UnAmi("a1", "Éloïse", "launcher"), "club\tfin"});
        g_f.lignes.push_back(EnVrai("club\tpartir\tid=\"a1\" nom=\"Éloïse\""));
        b.Attendre(6, 300);
        g_f.phase = HNH_HOTE;
        b.Attendre(3, 300);
        b.Entendre({kMoiClub, UnAmi("a1", "Éloïse", "launcher"), "club\tfin"});
        CHECK(b.Partie().Active() && b.Valeur(Rangee(b, "Éloïse")) == "Inviter");
        b.Dire("agir\tonline.quitter");
        g_f.demandes.clear();
        CHECK(!b.Partie().Active() && b.Valeur(Rangee(b, "Éloïse")) == "Inviter");
        b.Dire("agir\t" + Rangee(b, "Éloïse"));
        CHECK(g_f.demandes.empty() && b.Message().find("Éloïse vient de changer") == 0);
        b.Attendre(2, 300);
        b.Dire("agir\t" + Rangee(b, "Éloïse"));
        CHECK(b.Demande() == "club\tinviter\tid=\"a1\"" && b.Message().find("Ta partie s'ouvre") == 0);
    }
}

// Une invitation finie reste une demi-minute dans la liste, et la bibliotheque redit toute la liste a chaque ouverture : sa fin ne se dit qu'une fois.
void ClubUneFois() {
    EnLigneDuLauncher ici;
    Banc b(false, true, {}, true);
    Camera(true);
    const std::vector<std::string> liste = {kMoiClub, UnAmi("a1", "Éloïse", "en_jeu", kChezLui), UnAmi("a2", "Malik", "en_jeu")};
    const std::string pleine = "club\tinvitation\tid=\"a1\" nom=\"Éloïse\" sens=\"recue\" etat=\"echec\" texte=\"La partie d'Éloïse est pleine.\"";
    const std::string non = "club\tinvitation\tid=\"a2\" nom=\"Malik\" sens=\"envoyee\" etat=\"refusee\" texte=\"Malik ne vient pas cette fois.\"";
    const auto redire = [&](std::vector<std::string> plus) {
        std::vector<std::string> l = liste;
        l.insert(l.end(), plus.begin(), plus.end());
        l.push_back("club\tfin");
        Donner(b, l);
    };
    const auto dits = [&] { const auto* m = b.Ligne("M"); return m ? std::stoi((*m)[1]) : 0; };  // le numero du dernier message
    const auto rouvrir = [&](std::vector<std::string> plus) {
        b.Dire("ferme");
        b.Attendre(3, 300);
        b.Dire("ouvre");
        b.Attendre(1, 16);
        const int avant = dits();
        redire(std::move(plus));
        return dits() - avant;
    };
    redire({});
    int n = dits();
    Donner(b, {pleine});
    CHECK(b.Message() == "La partie d'Éloïse est pleine." && b.Ton() == "non" && dits() == n + 1);
    Donner(b, {non});
    CHECK(b.Message() == "Malik ne vient pas cette fois." && dits() == n + 2);
    // trois ouvertures : la liste les redit, la page non
    for (int k = 0; k < 3; ++k) CHECK(rouvrir({pleine, non}) == 0);
    // il demande de nouveau : la meme reponse est une reponse
    CHECK(b.Valeur(Rangee(b, "Éloïse")) == "Rejoindre");
    g_f.demandes.clear();
    b.Dire("agir\t" + Rangee(b, "Éloïse"));
    CHECK(b.Demande() == "club\trejoindre\tid=\"a1\"");
    n = dits();
    Donner(b, {pleine});
    CHECK(b.Message() == "La partie d'Éloïse est pleine." && dits() == n + 1);
    CHECK(rouvrir({pleine, non}) == 0);
    // une autre invitation a sa propre fin, meme avec les memes mots
    Donner(b, {"club\tinvitation\tid=\"a2\" nom=\"Malik\" sens=\"envoyee\" etat=\"attend\" texte=\"Invitation envoyée à Malik.\""});
    CHECK(b.Message() == "Invitation envoyée à Malik.");
    Donner(b, {non});
    CHECK(b.Message() == "Malik ne vient pas cette fois.");
    TENIR(b);
}

// L'hote s'arrete d'un coup : ce que son ami lit, en phrases entieres, et ce qu'il peut faire.
void ClubHotePerdu() {
    const std::string reste = " La partie en est restée à ce que tu as vu en dernier.", absent = "L'hôte ne revient pas." + reste, parti = "L'hôte a quitté la partie." + reste;
    const std::string seul = " Tu peux continuer de ton côté : ce sera une version à part, la sienne ne changera pas.\"";
    Banc b;
    b.Parler(false);
    b.Entendre({kMoiClub, UnAmi("id-hote", "Ana", "dans_la_partie"), "club\tfin"});
    b.Entendre({"annonce\thote.perdu\ttexte=\"L'hôte ne répond plus. La partie est en pause, on l'attend.\""});
    CHECK(b.Message() == "L'hôte ne répond plus. La partie est en pause, on l'attend." && b.Nom("online.pause") == "L'hôte ne répond plus");
    g_f.phase = HNH_REJOINT;
    b.Image(300);
    b.Entendre({"annonce\thote.absent\ttexte=\"" + absent + seul});
    CHECK(b.Message() == absent + " F4 pour choisir.");
    // 1.17 : sans campagne, son monde ne s'arrete pas. Une phrase, et deux choix : l'attendre, ou continuer sans lui.
    CHECK(b.Nom("online.pause") == "L'hôte ne revient pas" && b.Aide("online.pause").find("Tu restes dans le monde : tu peux bouger et jouer en attendant. Ton histoire n'a pas bougé.") == 0);
    CHECK(b.Nom("online.pause.attendre") == "Attendre l'hôte" && b.Aide("online.pause.attendre").find("La partie reprend toute seule quand il revient.") == 0);
    CHECK(b.Nom("online.pause.seul") == "Continuer sans lui" && b.Valeur("online.pause.seul") == "Continuer");
    TENIR(b);
    // il est parti : quelqu'un prend la suite, et rien n'est a choisir ; ou personne ne le peut
    b.Entendre({"annonce\thote.parti\ttexte=\"L'hôte a quitté la partie. Quelqu'un d'autre prend la suite.\""});
    CHECK(b.Message() == "L'hôte a quitté la partie. Quelqu'un d'autre prend la suite.");
    b.Entendre({"annonce\thote.parti\ttexte=\"" + parti + seul});
    CHECK(b.Message() == parti + " F4 pour choisir.");
    const std::string mot(200, 'a');  // une seule phrase, trop longue : coupee, comme avant
    b.Entendre({"annonce\tessai\ttexte=\"" + mot + ". Fin.\""});
    CHECK(fen::Lettres(b.Message()) <= 131 && b.Message().find("…") != std::string::npos);
    // fenetre fermee : a l'ecran, rien n'est coupe non plus
    b.Dire("ferme");
    b.Entendre({"annonce\thote.absent\ttexte=\"" + absent + seul});
    CHECK(b.AEcran() == absent + " F4 pour choisir.");
}

// Une partie sur ce PC ou sur le reseau de la maison : y inviter un ami la ferme, et une autre s'ouvre par Internet. Le joueur le lit d'abord ; rien ne se
// ferme sans son appui.
void ClubInviterFerme() {
    const std::string dici = kMoiClub + " relais=false", partir = "club\tpartir\tid=\"a1\" nom=\"Éloïse\" creer=true";
    const std::string lit = "Inviter Éloïse ferme cette partie et en ouvre une par Internet.";
    const auto muet = [] { return std::none_of(g_f.demandes.begin(), g_f.demandes.end(), [](const std::string& d) { return d.rfind("club\t", 0) == 0; }); };
    {
        Banc b;
        Camera(true);
        b.Parler(true);
        b.Entendre({dici, UnAmi("a1", "Éloïse", "launcher"), "club\tfin"});
        b.Attendre(3, 300);
        const std::string e = Rangee(b, "Éloïse");
        const int ordres = g_f.ordres, quittes = g_f.quittes;
        CHECK(b.Valeur(e) == "Inviter" && b.Aide(e.c_str()).find("Cette partie se ferme et une autre s'ouvre par Internet.") == 0);
        TENIR(b);
        g_f.demandes.clear();
        b.Dire("agir\t" + e);
        CHECK(muet() && b.Message() == lit + " Appuie encore pour confirmer." && b.Valeur(e) == "Confirmer");
        TENIR(b);
        b.Attendre(30, 300);  // il change d'avis : rien n'est parti, et le bouton redevient « Inviter »
        CHECK(muet() && b.Valeur(e) == "Inviter" && g_f.quittes == quittes && b.Partie().Active());
        b.Dire("agir\t" + e);
        g_f.demandes.clear();
        b.Dire("agir\t" + e);
        CHECK(b.Demande() == "club\tinviter\tid=\"a1\"" && b.Message() == "Ta partie s'ouvre, puis on invite Éloïse…");
        CHECK(g_f.quittes == quittes);
        b.Entendre({partir});  // il l'a dit : celle-ci se ferme, l'autre s'ouvre
        b.Attendre(4, 300);
        CHECK(g_f.ordres == ordres + 1 && g_f.quittes == quittes + 1);
    }
    // demande faite dans le launcher, ou avant de savoir par ou passe ma partie : elle ne se ferme pas, et la phrase dit comment le vouloir
    for (bool ouverte : {true, false}) {
        Banc b;
        Camera(true);
        b.Parler(true);
        b.Entendre({kMoiClub, UnAmi("a1", "Éloïse", "launcher"), "club\tfin"});
        b.Attendre(3, 300);
        const int ordres = g_f.ordres, quittes = g_f.quittes;
        if (!ouverte) b.Dire("ferme");
        g_f.demandes.clear();
        b.Entendre({partir});
        CHECK(b.Demande() == "club\tannuler\tid=\"a1\"");  // sinon ma prochaine partie l'inviterait encore
        b.Entendre({"club\tinvitation\tid=\"a1\" nom=\"Éloïse\" sens=\"envoyee\" etat=\"expiree\" texte=\"Invitation annulée. Tu peux inviter Éloïse de nouveau.\""});
        CHECK(ouverte ? b.Message() == lit + " Appuie sur « " + b.Valeur(Rangee(b, "Éloïse")) + " » si tu es d'accord." : b.AEcran() == lit + " F4 pour choisir.");  // la phrase nomme le bouton tel qu'il est
        b.Attendre(3, 300);
        CHECK(g_f.ordres == ordres && g_f.quittes == quittes && b.Partie().Active());
        if (!ouverte) continue;
        CHECK(!b.La("online.depart") && b.Valeur(Rangee(b, "Éloïse")) == "Confirmer");
        TENIR(b);
        g_f.demandes.clear();
        b.Dire("agir\t" + Rangee(b, "Éloïse"));
        CHECK(b.Demande() == "club\tinviter\tid=\"a1\"");
        b.Entendre({partir});
        b.Attendre(4, 300);
        CHECK(g_f.ordres == ordres + 1 && g_f.quittes == quittes + 1);
    }
    {   // par le relais : un appui, comme toujours
        Banc b;
        b.Parler(true);
        b.Entendre({kMoiClub + " relais=true", UnAmi("a1", "Éloïse", "launcher"), "club\tfin"});
        CHECK(b.Aide(Rangee(b, "Éloïse").c_str()) == "Il reçoit ton invitation tout de suite.");
        g_f.demandes.clear();
        b.Dire("agir\t" + Rangee(b, "Éloïse"));
        CHECK(b.Demande() == "club\tinviter\tid=\"a1\"" && b.Message() == "Invitation pour Éloïse…");
    }
    for (bool anglais : {false, true}) {  // le plus long des noms, et quelqu'un joue deja avec moi : tout tient, jusqu'a ce qu'il faut faire
        Banc b(anglais);
        b.Parler(true);
        b.Entendre({dici, UnAmi("a3", "Un pseudo de vingt-quatre", "launcher"), "club\tfin"});
        b.Dire("agir\t" + Rangee(b, "Un pseudo"));
        CHECK(b.Message().ends_with(anglais ? "Press again to confirm." : "Appuie encore pour confirmer."));
        TENIR(b);
    }
}

// Le modele du Club seul : borne, et rien d'inconnu ne le derange.
void ClubBornes() {
    using C = hnh_online::Club;
    C c;
    const auto dit = [&c](const std::string& l, std::uint32_t t = 1000) {
        hnh_online::lignes::Ligne x;
        CHECK(hnh_online::lignes::Lire(EnVrai(l), x));
        return c.Recevoir(x, t);
    };
    for (int k = 0; k < 500; ++k) {
        const std::string n = std::to_string(k);
        dit("club\tami\tid=\"i" + n + "\" nom=\"N" + n + "\" etat=\"en_jeu\"");
        dit("club\tdemande\tid=\"d" + n + "\" nom=\"D\"");
        dit("club\trencontre\tid=\"r" + n + "\" nom=\"R\"");
        dit("club\tinvitation\tid=\"v" + n + "\" nom=\"V\" sens=\"recue\" etat=\"attend\"");
    }
    CHECK(c.Amis().size() == C::kAmis && c.Demandes().size() == C::kAppels && c.Rencontres().size() == C::kRencontres && c.Invitations().size() == C::kAppels);
    CHECK(dit("club\tdemain\tid=\"i1\" x=5") == C::Quoi::Rien && dit("club\tami\tnom=\"sans identite\"") == C::Quoi::Rien && dit("club\tami\tid=\"" + std::string(300, 'z') + "\"") == C::Quoi::Rien);
    CHECK(dit("club\tinvitation\tid=\"i1\" sens=\"autre\" etat=\"attend\"") == C::Quoi::Rien);
    dit("club\tami\tid=\"i1\" nom=\"a|b=c\" etat=\"plus tard\"");
    CHECK(c.ParIdentite("i1")->nom == "a b c" && c.ParIdentite("i1")->etat == C::Etat::Absent);
    dit("club\tami\tid=\"i2\" nom=\"\" etat=\"launcher\" joueurs=99999999999 depuis=-4");
    CHECK(c.ParIdentite("i2")->nom == "?" && c.ParIdentite("i2")->joueurs == 0 && c.ParIdentite("i2")->depuis == 0);
    c.Ranger(false);
    CHECK(c.EnHaut().size() == C::kAmis - 1);
    dit("club\tparti\tid=\"i2\"");
    c.Ranger(true);
    CHECK(!c.ParIdentite("i2") && c.EnHaut().size() == C::kAmis - 2);
}

void LeClub() {
    ClubListe();
    ClubSansSaut();
    ClubInvitations();
    ClubPasEnVisant();
    ClubPartir();
    ClubEnSolo();
    ClubCarte();
    ClubEtats();
    ClubGestes();
    ClubDroits();
    ClubAnnonces();
    ClubTitre();
    ClubApres();
    ClubReel();
    ClubUneFois();
    ClubHotePerdu();
    ClubInviterFerme();
    ClubBornes();
    std::printf("HNH Club : liste, rangees fixes, invitations, viser, partir, solo, cartes, etats, gestes, droits, annonces, nom de la fenetre, partie quittee, places, une seule fois, hote perdu, inviter ferme, bornes\n");
}

// Les pages a regarder : ce que la fenetre recoit dans chaque scene, pour les images dessinees hors jeu (« --club dossier »).
int EcrireLeClub(const std::filesystem::path& ou) {
    std::filesystem::create_directories(ou);
    EnLigneDuLauncher ici;
    const auto garder = [&](Banc& b, bool anglais, const char* nom) {
        const std::string s = b.f.Modele();
        if (std::FILE* f = std::fopen((ou / ((anglais ? "en-" : "fr-") + std::string(nom) + ".txt")).string().c_str(), "wb")) {
            std::fwrite(s.data(), 1, s.size(), f);
            std::fclose(f);
        }
    };
    const auto placer = [](std::uint32_t p, float x, float y, std::uint32_t drapeaux, std::uint32_t vehicule, int siege) {
        HnhEtat& e = g_f.autres[p];
        e.pos[0] = x; e.pos[1] = y; e.pos[2] = 5;
        e.modele = 0x1234;
        e.drapeaux = drapeaux;
        e.sante = 150;
        e.vehicule = vehicule;
        e.siege = siege;
        g_f.frais[p] = true;
    };
    for (bool anglais : {false, true}) {
        const std::vector<std::string> amis{kMoiClub, UnAmi("a1", "Éloïse", "launcher"), UnAmi("a2", "Malik", "en_jeu", kChezLui), UnAmi("a3", "Un pseudo de vingt-quatre", "en_jeu", "partie=\"pleine\" joueurs=4 depuis=9 rejoindre=false"),
                                            UnAmi("a5", "Noé", "absent", "partie=\"aucune\" joueurs=0 depuis=0 rejoindre=false attente=true"), UnAmi("a6", "Inès", "absent", "partie=\"aucune\" joueurs=0 depuis=7300 rejoindre=false"),
                                            "club\tdemande\tid=\"n1\" nom=\"Tom\"", "club\trencontre\tid=\"n3\" nom=\"Sacha\"", "club\tfin"};
        const std::string invite = "club\tinvitation\tid=\"a2\" nom=\"Malik\" sens=\"recue\" etat=\"attend\" texte=\"Malik t'invite dans sa partie.\" texte_en=\"Malik invites you to their game.\"";
        g_results[H("GET_ENTITY_COORDS")] = {PackXY(0, 0), F(5)};
        {
            Banc b(anglais, true, {}, true);
            for (const std::string& s : {kMoiClub, std::string("club\tfin")}) g_f.lignes.push_back(EnVrai(s));
            b.Attendre(5, 300);
            garder(b, anglais, "1-solo-sans-ami");
            for (const std::string& s : amis) g_f.lignes.push_back(EnVrai(s));
            g_f.lignes.push_back(EnVrai(invite));
            b.Attendre(5, 300);
            garder(b, anglais, "2-solo-amis");
        }
        for (bool hote : {true, false}) {
            AvecPersonnage perso;
            Banc b(anglais, true, {}, true);
            b.Parler(hote, hote ? "droits\tmoi\tmods=true" : "droits\tmoi\tmods=false");
            g_f.presents = 15;
            b.Entendre({"joueur\tla\tplace=2 id=\"id-3\" nom=\"Jean-Émile de la Tourette\" role=\"invite\" present=true ping=300", "joueur\tla\tplace=3 id=\"id-4\" nom=\"Lili\" role=\"membre\" present=true ping=120"});
            placer(hote ? 1 : 0, 30, 40, HNH_VIVANT, 7, -1);
            placer(2, 31, 40, HNH_VIVANT, 7, 0);
            placer(3, 2400, 300, HNH_VIVANT | HNH_EN_MISSION, 0, -1);
            b.Entendre(amis);
            if (!hote) b.Entendre({"club\tmoi\tid=\"moi\" nom=\"Zoé\" visible=true"});
            b.Entendre({"chat\tdit\tplace=2 nom=\"Jean-Émile\" texte=\"J'arrive, attendez-moi au pont.\" groupe=false"});
            b.Attendre(30, 300);
            garder(b, anglais, hote ? "3-hote" : "4-invite");
            if (hote) {
                b.Entendre({invite});
                b.Dire("agir\tonline.plus.1");
                b.Attendre(30, 300);
                garder(b, anglais, "5-hote-plus");
                b.Dire("agir\tonline.mots.2");
                b.Attendre(30, 300);
                garder(b, anglais, "6-hote-message");
            } else {
                b.Dire("agir\tonline.suivre.2");
                b.Partie().mission = [](const shvi_entity_ref&) { return true; };
                b.Attendre(5, 300);
                b.Entendre({"club\tpartir\tid=\"a2\" nom=\"Malik\""});
                b.Attendre(3, 300);
                garder(b, anglais, "7-invite-depart");
            }
        }
        {
            Banc b(anglais);
            b.Dire("agir\tonline.creer");
            g_f.phase = HNH_HOTE;
            b.Attendre(5, 300);
            garder(b, anglais, "8-ancienne");
        }
    }
    return g_fail ? 1 : 0;
}
