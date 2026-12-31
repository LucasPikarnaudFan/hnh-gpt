// HNH : la page « En ligne » (samples/trainer/hnh_online_page.hpp) et son tour, avec une fausse bibliotheque du reseau : aucun reseau, et le
// presse-papiers du joueur n'est jamais touche. Inclus par trainer_tests.cpp, apres hnh_fenetre_tests.hpp dont il prend la fenetre.
#pragma once
#include "../samples/trainer/hnh_online_page.hpp"

namespace enl {

using P = hnh_online::Partie;

struct Fausse {
    bool la = true, ouvre = true;
    std::string manque, statut, code = "HNH1-ABCDEF0123456789", rejoint;
    std::uint32_t version = HNH_ONLINE_VERSION, phase = HNH_COUPE, place = 0, presents = 1;
    std::int32_t accepte = 0;
    int charges = 0, heberges = 0, quittes = 0, envois = 0;
    HnhEtat moi{}, autres[HNH_JOUEURS]{};
    bool frais[HNH_JOUEURS]{};
    std::vector<HnhEvenement> evenements, partis;
    std::uint32_t freins = 0;  // hnh_online_freins, facultative
    bool aLesFreins = false;
    int appels = 0;  // tout ce qui a ete demande a la bibliotheque
    // Celle qui parle (hnh_online_lignes.hpp) : trois fonctions de plus. Sans `parle`, c'est l'ancienne.
    bool parle = false;
    std::vector<std::string> lignes, demandes;
    std::int32_t reponse = 0;
    int ordres = 0;
};
Fausse g_f;

std::int32_t Ecrire(const std::string& s, char* b, std::uint32_t n) {
    if (s.empty() || s.size() >= n) return 0;
    std::memcpy(b, s.c_str(), s.size() + 1);
    return static_cast<std::int32_t>(s.size());
}
const std::map<std::string, void*>& Fonctions() {
    static const std::map<std::string, void*> f = {
        {"hnh_online_version", reinterpret_cast<void*>(+[]() -> std::uint32_t { ++g_f.appels; return g_f.version; })},
        {"hnh_online_heberger", reinterpret_cast<void*>(+[]() -> std::int32_t { ++g_f.heberges; if (!g_f.accepte) g_f.phase = HNH_OUVRE; return g_f.accepte; })},
        {"hnh_online_code", reinterpret_cast<void*>(+[](char* b, std::uint32_t n) -> std::int32_t { return g_f.phase == HNH_HOTE ? Ecrire(g_f.code, b, n) : 0; })},
        {"hnh_online_rejoindre", reinterpret_cast<void*>(+[](const char* c) -> std::int32_t { g_f.rejoint = c; if (!g_f.accepte) g_f.phase = HNH_REJOINT; return g_f.accepte; })},
        {"hnh_online_quitter", reinterpret_cast<void*>(+[]() { ++g_f.quittes; g_f.phase = HNH_COUPE; if (!g_f.statut.empty()) g_f.statut = "Jeu en ligne coupé."; })},
        {"hnh_online_phase", reinterpret_cast<void*>(+[]() -> std::uint32_t { ++g_f.appels; return g_f.phase; })},
        {"hnh_online_place", reinterpret_cast<void*>(+[]() -> std::uint32_t { return g_f.place; })},
        {"hnh_online_presents", reinterpret_cast<void*>(+[]() -> std::uint32_t { return g_f.presents; })},
        {"hnh_online_ping_ms", reinterpret_cast<void*>(+[](std::uint32_t p) -> std::uint32_t { return 45 + p; })},
        {"hnh_online_envoyer_etat", reinterpret_cast<void*>(+[](const HnhEtat* e) { ++g_f.envois; g_f.moi = *e; })},
        {"hnh_online_envoyer_vehicule", reinterpret_cast<void*>(+[](const HnhVehicule*) {})},
        {"hnh_online_envoyer_evenement", reinterpret_cast<void*>(+[](const HnhEvenement* e) -> std::int32_t { ++g_f.appels; g_f.partis.push_back(*e); return 0; })},
        {"hnh_online_lire_etat", reinterpret_cast<void*>(+[](std::uint32_t p, HnhEtat* e) -> std::int32_t { if (p >= HNH_JOUEURS || !g_f.frais[p]) return 0; *e = g_f.autres[p]; return 1; })},
        {"hnh_online_lire_vehicules", reinterpret_cast<void*>(+[](HnhVehicule*, std::uint32_t) -> std::int32_t { return 0; })},
        {"hnh_online_evenement", reinterpret_cast<void*>(+[](HnhEvenement* e) -> std::int32_t {
             if (g_f.evenements.empty()) return 0;
             *e = g_f.evenements.front();
             g_f.evenements.erase(g_f.evenements.begin());
             return 1;
         })},
        {"hnh_online_statut", reinterpret_cast<void*>(+[](char* b, std::uint32_t n, std::int32_t) -> std::int32_t { ++g_f.appels; return Ecrire(g_f.statut, b, n); })},
    };
    return f;
}

// Dans ces essais, une ligne s'ecrit plus lisiblement : un espace entre deux champs, et un guillemet ferme chaque texte. En vrai, c'est une tabulation,
// et rien ne ferme un texte.
std::string EnVrai(const std::string& s) {
    std::string r;
    bool texte = false;
    for (std::size_t k = 0; k < s.size(); ++k) {
        if (texte && s[k] == '\\' && k + 1 < s.size()) {
            if (s[++k] != '"') r += '\\';
            r += s[k];
        } else if (s[k] == '"') {
            if (!texte) r += '"';
            texte = !texte;
        } else r += s[k] == ' ' && !texte ? '\t' : s[k];
    }
    return r;
}
std::string Lisible(const std::string& s) {
    std::string r;
    int n = 0;
    bool texte = false;
    for (std::size_t k = 0; k <= s.size(); ++k) {
        const bool fin = k == s.size() || s[k] == '\t';
        if (fin && texte) r += '"', texte = false;
        if (k == s.size()) break;
        if (s[k] == '"' && k && s[k - 1] == '=' && !texte) texte = true;
        r += fin && ++n > 2 ? ' ' : s[k];
    }
    return r;
}
const std::map<std::string, void*>& Parlantes() {
    static const std::map<std::string, void*> f = {
        {"hnh_online_ouvrir", reinterpret_cast<void*>(+[](const char* o) -> std::int32_t { g_f.ordres += o == nullptr; if (!g_f.accepte) g_f.phase = HNH_REJOINT; return g_f.accepte; })},
        {"hnh_online_demander", reinterpret_cast<void*>(+[](const char* l) -> std::int32_t { ++g_f.appels; g_f.demandes.push_back(Lisible(l)); return g_f.reponse; })},
        {"hnh_online_ligne", reinterpret_cast<void*>(+[](char* b, std::uint32_t n) -> std::int32_t {
             ++g_f.appels;
             if (g_f.lignes.empty()) return 0;
             const std::string s = g_f.lignes.front();
             g_f.lignes.erase(g_f.lignes.begin());
             return Ecrire(s, b, n);
         })},
    };
    return f;
}

struct Banc : fen::Banc {
    std::string papiers = "bonjour, comment vas-tu ?";
    int lus = 0;
    explicit Banc(bool anglais = false, bool montree = true, const std::string& ordre = {}, bool parle = false) : fen::Banc(true, anglais) {
        g_f = Fausse{};
        g_f.parle = parle;
        if (montree) dossier.Ecrire("hnh_en_ligne.txt", "1");
        auto& page = f.LaPageEnLigne();
        _putenv_s("HNH_ONLINE_ORDRE", ordre.c_str());  // vide : la variable n'existe pas
        page.Dossier(dossier.Nom());
        _putenv_s("HNH_ONLINE_ORDRE", "");
        page.LaPartie().Brancher({[] { return g_f.la; }, [] { ++g_f.charges; return g_f.ouvre; }, [](const char* nom) -> void* {
                                      if (g_f.aLesFreins && !std::strcmp(nom, "hnh_online_freins")) return reinterpret_cast<void*>(+[]() -> std::uint32_t { return g_f.freins; });
                                      const auto& ou = g_f.parle && Parlantes().count(nom) ? Parlantes() : Fonctions();
                                      const auto it = ou.find(nom);
                                      return it == ou.end() || g_f.manque == nom ? nullptr : it->second;
                                  }});
        page.attenteDroits = 600000;  // l'essai « Droits » met la vraie
        page.lirePapiers = [this] { ++lus; return papiers; };
        page.ecrirePapiers = [this](const std::string& s) { papiers = s; return true; };
        Image(300);
    }
    P& Partie() { return f.LaPageEnLigne().LaPartie(); }
    bool La(const char* id) const { return Ligne("O", id) != nullptr; }
    void Attendre(int images, std::uint32_t ms = 16) { for (int k = 0; k < images; ++k) Image(ms); }
    // Dans une partie, avec la bibliotheque qui parle : hote, ou invite a la place 1. Ouverte par un ordre du launcher : sans lui, pas de seance.
    void Parler(bool hote, const char* droits = "droits\tmoi\tmods=true") {
        g_f.parle = true;
        g_f.presents = 3;
        dossier.Ecrire("ordre.json", "{}");
        _putenv_s("HNH_ONLINE_ORDRE", (dossier.Nom() + "ordre.json").c_str());
        f.LaPageEnLigne().Dossier(dossier.Nom());
        _putenv_s("HNH_ONLINE_ORDRE", "");
        Image(300);
        CHECK(Partie().Parle());
        g_f.phase = hote ? HNH_HOTE : HNH_DEDANS;
        g_f.place = hote ? 0 : 1;
        Image(300);
        std::vector<std::string> premieres{"joueur\tla\tplace=0 id=\"id-hote\" nom=\"Ana\" role=\"proprietaire\" present=true ping=0", "joueur\tla\tplace=1 id=\"id-ami\" nom=\"Zoé\" role=\"membre\" present=true ping=31"};
        if (droits) premieres.insert(premieres.begin(), droits);
        Entendre(premieres);
        g_f.demandes.clear();
    }
    void Entendre(const std::vector<std::string>& l) {
        g_f.lignes.clear();
        for (const std::string& s : l) g_f.lignes.push_back(EnVrai(s));
        Image(300);
        CHECK(g_f.lignes.empty());
    }
    std::string Champ(const char* id, std::size_t k) const { const auto* l = Ligne("O", id); return l && l->size() > k ? (*l)[k] : "?"; }
    std::string Nom(const char* id) const { return Champ(id, 11); }
    std::string Aide(const char* id) const { return Champ(id, 12); }
    std::string Boutons(const char* id) const { return Champ(id, 10); }
    // La derniere demande, puis on l'oublie.
    std::string Demande() {
        const std::string s = g_f.demandes.size() == 1 ? g_f.demandes.front() : std::to_string(g_f.demandes.size()) + " demandes";
        g_f.demandes.clear();
        return s;
    }
    std::string AEcran() { return f.LaPageEnLigne().AEcran(fx.now); }
};
bool AuJournal(const char* quoi) { return std::any_of(g_log.begin(), g_log.end(), [&](const std::string& l) { return l.find(quoi) != std::string::npos; }); }

// Sans l'interrupteur : pas de page, et ses ordres ne font rien.
void Coupee() {
    Banc b(false, false);
    CHECK(!b.Ligne("C", "online") && !b.La("online.creer"));
    b.Dire("agir\tonline.creer");
    CHECK(!b.Partie().Active() && g_f.charges == 0 && g_f.heberges == 0);
}

// La page montree, en solo : rien n'est charge, rien n'est envoye, le presse-papiers n'est pas lu, et pas un appel de plus au jeu.
void Solo() {
    std::size_t appels[2] = {};
    for (int montree : {0, 1}) {
        Banc b(false, montree != 0);
        const std::size_t avant = g_calls.size();
        b.Attendre(200);
        appels[montree] = g_calls.size() - avant;
        CHECK(g_f.charges == 0 && g_f.envois == 0 && b.lus == 0 && !b.Partie().Active());
        if (montree) CHECK(b.Ligne("C", "online") && b.La("online.creer") && b.La("online.rejoindre") && !b.La("online.quitter") && !b.La("online.copier"));
    }
    CHECK(appels[0] == appels[1]);
    // La fenetre fermee, en solo : la partie en ligne ne lit ni touche ni rien d'autre. Et apres une partie, tout redevient comme avant : pas un
    // appel de plus au jeu, pas un a la bibliotheque.
    for (int etape : {0, 1, 2}) {
        Banc b(false, etape != 0);
        static int touches = 0;
        b.f.LesAides().enfoncee = [](int c) { touches += c == 'G'; return false; };
        const auto ordre = [&](const char* o) { etape == 2 ? b.Dire(o) : b.Image(16); };  // le meme temps passe dans les trois cas
        ordre("agir\tonline.creer");
        if (etape == 2) g_f.phase = HNH_HOTE;
        b.Attendre(30);
        CHECK(b.Partie().Active() == (etape == 2) && (g_f.envois > 0) == (etape == 2));
        ordre("agir\tonline.quitter");
        b.Attendre(30);
        CHECK(!b.Partie().Active() && !b.Partie().AFinir() && g_f.quittes == (etape == 2 ? 1 : 0));
        b.Dire("ferme");
        b.Attendre(30);
        touches = g_f.appels = 0;
        const std::size_t avant = g_calls.size();
        b.Attendre(200);
        static std::size_t reference = 0;
        const std::size_t n = g_calls.size() - avant;
        if (!etape) reference = n;
        if (n != reference) std::printf("  en ligne, solo, etape %d : %zu appels au jeu au lieu de %zu\n", etape, n, reference);
        CHECK(n == reference && touches == 0 && g_f.appels == 0 && g_f.charges == (etape == 2 ? 1 : 0));
        if (etape == 2) std::printf("en ligne, en solo : %zu appels au jeu en 200 images, page absente, page montree ou partie quittee ; reseau appele %d fois, touche G lue %d fois\n", n, g_f.appels, touches);
    }
}

// « Les joueurs peuvent se blesser » : une case chez l'hote, une phrase chez un invite.
void Blesser() {
    Banc b;
    b.Dire("agir\tonline.creer");
    CHECK(!b.La("online.blessures"));  // la partie s'ouvre : il n'y a encore personne a proteger
    g_f.phase = HNH_HOTE;
    g_f.presents = 3;
    b.Image(300);
    const auto* l = b.Ligne("O", "online.blessures");
    CHECK(l && (*l)[2] == "t" && (*l)[4] == "1" && b.Partie().Blessures());
    b.Dire("regler\tonline.blessures\t0");
    b.Image(300);
    CHECK(b.Valeur("online.blessures") == "0" && !b.Partie().Blessures() && b.Message().find("désactivé") != std::string::npos);
    CHECK(std::any_of(g_f.partis.begin(), g_f.partis.end(), [](const HnhEvenement& e) { return e.sorte == HNH_EV_HEURE && e.b == 1; }));  // les autres le savent
    b.Dire("regler\tonline.blessures\t1");
    b.Image(300);
    CHECK(b.Valeur("online.blessures") == "1" && b.Partie().Blessures());
    b.Dire("agir\tonline.quitter");
    b.papiers = "HNH1-ABCDEF0123456789";
    b.Dire("agir\tonline.rejoindre");
    g_f.phase = HNH_DEDANS;
    g_f.place = 1;
    b.Image(300);
    l = b.Ligne("O", "online.blessures");
    CHECK(l && (*l)[2] == "i" && (*l)[4] == "oui");
    b.Dire("regler\tonline.blessures\t0");
    CHECK(b.Partie().Blessures() && b.Message().find("hôte") != std::string::npos);  // ce n'est pas a lui de le choisir
}

// La touche G est au jeu quand il est devant et la fenetre fermee ; sinon, personne ne la lit.
void Clavier() {
    Banc b;
    static bool devant;
    static int lues;
    b.f.LesAides().enfoncee = [](int c) { lues += c == 'G'; return false; };
    b.f.LesAides().devant = [] { return devant; };
    b.Dire("agir\tonline.creer");
    g_f.phase = HNH_HOTE;
    const auto compte = [&](bool d) {
        devant = d;
        b.Attendre(5);
        lues = 0;
        b.Attendre(100);
        return lues;
    };
    CHECK(compte(true) == 0 && !b.Partie().Ici().enfoncee);  // la fenetre est ouverte : « G » y est une lettre
    b.Dire("ferme");
    CHECK(compte(false) == 0 && !b.Partie().Ici().enfoncee);  // le joueur ecrit dans un autre programme
    CHECK(compte(true) >= 90 && b.Partie().Ici().enfoncee);  // lue a chaque image
    CHECK(compte(false) == 0 && !b.Partie().Ici().enfoncee);
}

// Le reseau refuse : sa phrase est montree telle quelle ; sans phrase, la notre.
void Refus() {
    Banc b;
    b.papiers = "HNH1-ABCDEF0123456789";
    g_f.accepte = -1;
    g_f.statut = "La sortie sur internet est coupée.";
    b.Dire("agir\tonline.creer");
    CHECK(b.Ton() == "non" && b.Message() == "La sortie sur internet est coupée." && !b.Partie().Active());
    g_f.accepte = -2;
    g_f.statut = "Ce code est mal écrit.";
    b.Dire("agir\tonline.rejoindre");
    CHECK(b.Ton() == "non" && b.Message() == "Ce code est mal écrit." && !b.Partie().Active());
    g_f.statut.clear();
    b.Dire("agir\tonline.rejoindre");
    CHECK(b.Message().find("Ce code n'est pas bon") == 0);
}

// La bibliotheque manque, n'est pas la bonne, ou n'est pas complete : tout reste coupe, avec une phrase claire.
void Pannes() {
    Banc b;
    g_f.la = false;
    b.Image(300);
    CHECK((*b.Ligne("O", "online.etat"))[12].find("pas installé") != std::string::npos);
    b.Dire("agir\tonline.creer");
    CHECK(b.Ton() == "non" && b.Message().find("hnh_online.dll") != std::string::npos && g_f.charges == 0 && !b.Partie().Active());
    g_f.la = true;
    g_f.ouvre = false;
    b.Dire("agir\tonline.creer");
    CHECK(b.Ton() == "non" && b.Partie().LaPanne() == P::Panne::Refusee && !b.Partie().Active());
    g_f.ouvre = true;
    g_f.version = HNH_ONLINE_VERSION + 1;
    b.Dire("agir\tonline.creer");
    CHECK(b.Ton() == "non" && b.Message().find("version") != std::string::npos && !b.Partie().Active());
    g_f.version = HNH_ONLINE_VERSION;
    CHECK(Fonctions().size() == 16);
    for (const auto& f : Fonctions()) {
        g_f.manque = f.first;
        b.Dire("agir\tonline.creer");
        CHECK(b.Ton() == "non" && b.Partie().LaPanne() == P::Panne::Fonction && b.Partie().Manque() == f.first && !b.Partie().Active());
    }
    CHECK(g_f.heberges == 0 && g_f.quittes == 0);
    g_f.manque.clear();
    g_f.accepte = -1;  // le reseau refuse : pas de partie a moitie ouverte
    b.Dire("agir\tonline.creer");
    CHECK(b.Ton() == "non" && g_f.heberges == 1 && !b.Partie().Active());
}

// Creer, copier le code, voir les autres, quitter.
void Heberger() {
    Banc b;
    b.Dire("agir\tonline.creer");
    CHECK(b.Partie().Active() && g_f.charges == 1 && g_f.heberges == 1 && b.La("online.quitter") && !b.La("online.creer") && !b.La("online.copier"));
    b.Dire("agir\tonline.copier");
    CHECK(b.Message().find("pas encore prêt") != std::string::npos && g_f.envois == 0);  // la partie s'ouvre : rien ne part
    g_f.phase = HNH_HOTE;
    b.Image(300);
    CHECK(b.La("online.copier") && b.Valeur("online.joueur.0") == "toi" && !b.La("online.joueur.1") && b.La("online.passants"));
    b.Dire("agir\tonline.copier");
    CHECK(b.papiers == g_f.code && b.lus == 0 && b.Ton() == "ok");
    // trente envois par seconde au plus, vingt au moins
    g_f.envois = 0;
    b.Attendre(300, 7);
    CHECK(g_f.envois <= 63 && g_f.envois >= 42 && g_f.moi.sante <= 1000);
    // un ami arrive : il est dans la liste, avec son delai
    g_f.presents = 3;
    HnhEvenement e{};
    e.sorte = HNH_EV_ARRIVEE;
    e.de = 1;
    e.vers = 0xFFFFFFFFu;
    g_f.evenements = {e};
    b.Image(300);
    CHECK((b.Aide("online.joueur.1").find("Sur la carte : point bleu clair. ") != std::string::npos) == hnh_online::ReperesPermis() && b.Aide("online.joueur.0").find("Sur la carte") == std::string::npos);  // qui est qui : sa couleur, jamais la mienne
    CHECK(b.La("online.joueur.1") && b.Valeur("online.joueur.1") == "très bonne" && b.Aide("online.joueur.1").find("46\xC2\xA0ms") != std::string::npos && b.Message().find("Joueur 2") == 0);
    // un evenement impossible est laisse
    e.de = 9;
    g_f.evenements = {e};
    b.Image(300);
    CHECK(g_f.evenements.empty() && b.Message().find("Joueur 2") == 0);
    b.Dire("agir\tonline.quitter");
    CHECK(!b.Partie().Active() && g_f.quittes == 1 && b.La("online.creer") && !b.La("online.joueur.0"));
    const int envois = g_f.envois;
    b.Attendre(100);
    CHECK(g_f.envois == envois && g_f.quittes == 1);
}

// Le code change quand quelqu'un est mis dehors : l'hote l'apprend, sinon ses amis essaient l'ancien. Jamais un code dans le journal.
void CodeEtSuivi() {
#if defined(_WIN32)
    namespace fs = std::filesystem;
    fen::Dossier d;
    const auto variable = [](const wchar_t* nom) {
        std::wstring w(32767, L'\0');
        w.resize(GetEnvironmentVariableW(nom,w.data(),32767));
        return w;
    };
    const auto local=variable(L"LOCALAPPDATA"), cible=variable(L"HNH_CODE_FICHIER");
    const char* nom="HNH Online codes\\0123456789abcdef0123456789abcdef.txt";
    const auto chemin=d.ou/nom;
    _wputenv_s(L"LOCALAPPDATA", d.ou.c_str());
    _wputenv_s(L"HNH_CODE_FICHIER", chemin.c_str());
    fs::create_directories(chemin.parent_path());
    const std::string id(64,'b');
    d.Ecrire((std::string(nom)+".amis").c_str(),id+"\tZoé\r\n"+id+"\tdoublon\nmalformed\n");
    const std::string req=std::string(nom)+".inviter";
    const auto envPerso=variable(L"HNH_CREATEUR_FICHIER");
    const auto perso=chemin.parent_path()/L"0123456789abcdef0123456789abcdef.perso";
    _wputenv_s(L"HNH_CREATEUR_FICHIER",perso.c_str());
    CHECK(hnh_online::CodeLocal::Profil()==perso.wstring());
    const std::string styleDisque="version=2\nmodele=1\ngraisse=2\ncoiffure=3\nmuscles=4\ncollier=5\nsourcils=6\nteinte_sourcils=7\nreserve=8\nvisage=9\nhaut=10\nbas=11\nchaussures=12\nteinte=4294967295\n";
    const auto styleLu=trainer::hnh::LireStyleSession(styleDisque);
    CHECK(styleLu[7]==0 && styleLu[13]==0 && styleLu[21]==0);
    auto profil3=styleLu;
    profil3[7]=19; profil3[21]=81;
    const auto v3=trainer::hnh::EcrireStyleSession(profil3);
    CHECK(v3.starts_with("version=3\n") && trainer::hnh::LireStyleSession(v3)==profil3);
    CHECK(trainer::hnh::LireStyleSession(v3+"x")==trainer::hnh::LookSession{});
    CHECK(trainer::hnh::LireStyleSession(v3.substr(0,v3.size()-1))==trainer::hnh::LookSession{});
    CHECK(hnh_online::CodeLocal::Garder(perso.wstring(),styleDisque));
    CHECK(hnh_online::CodeLocal::LirePetit(perso.wstring(),1024)==styleDisque && !fs::exists(perso.wstring()+L".tmp"));
    CHECK(!hnh_online::CodeLocal::Garder(chemin.wstring(),styleDisque));
    _wputenv_s(L"HNH_CREATEUR_FICHIER",chemin.c_str());
    CHECK(hnh_online::CodeLocal::Profil().empty());
    _wputenv_s(L"HNH_CREATEUR_FICHIER",perso.c_str());
    CHECK(styleLu[0]==1 && styleLu[8]==9 && styleLu[12]==4294967295u);
    CHECK(!trainer::hnh::LireStyleSession(styleDisque.substr(0,styleDisque.size()-1))[0]);
    CHECK(!trainer::hnh::LireStyleSession(styleDisque.substr(0,styleDisque.size()-2)+"6\n")[0]);
    CHECK(!trainer::hnh::LireStyleSession(styleDisque+"teinte=1\n")[0]);
    {
        Banc b;
        b.Parler(true);
        CHECK(d.Texte(nom)==g_f.code && !AuJournal(g_f.code.c_str()));
        CHECK(b.La("online.perso.ouvrir"));
        b.Dire("agir\tonline.perso.ouvrir"); CHECK(b.La("online.perso.fermer"));
        b.Dire("agir\tonline.perso.fermer"); b.Attendre(5,300); CHECK(b.La("online.perso.ouvrir"));
        CHECK(b.La("online.amis") && b.Nom("online.ami.0")=="Zoé" && !b.La("online.ami.1"));
        b.Dire("agir\tonline.ami.0"); CHECK(!fs::exists(d.ou/req));
        b.Dire("agir\tonline.ami.0"); CHECK(d.Texte(req.c_str())==id && !AuJournal(id.c_str()));
        fs::remove(d.ou/req);
        b.Dire("agir\tonline.amis"); CHECK(d.Texte(req.c_str())=="ami");
        if (fs::exists(chemin)) {
            const auto quand=fs::last_write_time(chemin);
            b.Attendre(6,300);
            CHECK(fs::last_write_time(chemin)==quand);
        }
        g_f.code.back()='B';
        b.Image(300);
        CHECK(d.Texte(nom)==g_f.code && !AuJournal(g_f.code.c_str()));
        CHECK(!fs::exists(chemin.wstring()+L".tmp"));
        g_f.phase=HNH_DEDANS;
        b.Image(30);
        CHECK(!fs::exists(chemin));
        g_f.phase=HNH_HOTE;
        b.Image(300);
        CHECK(d.Texte(nom)==g_f.code);
        b.Dire("agir\tonline.quitter");
        CHECK(!fs::exists(chemin));
    }
    {
        Banc b;
        b.Parler(false,"droits\tmoi\tmods=false");
        CHECK(b.La("online.perso.ouvrir") && b.Ligne("C","createur") && !b.La("online.perso.fermer") && !b.La("player.god"));
        b.Dire("agir\tonline.perso.ouvrir");
        CHECK(!b.La("online.perso.apercu") && !b.La("online.perso.enregistrer"));
        CHECK(!fs::exists(chemin) && !fs::exists(d.ou/req) && !b.La("online.amis"));
        b.Dire("agir\tonline.amis"); CHECK(!fs::exists(d.ou/req));
        g_f.frais[0]=true;
        g_f.autres[0].pos[0]=50;
        b.Image(300);
        CHECK(b.La("online.quitter") && b.Boutons("online.joueur.0").find("online.suivre.0=")!=std::string::npos);
        CHECK(b.Boutons("online.joueur.0").find("online.aller.0")==std::string::npos);
        b.Dire("agir\tonline.suivre.0");
        b.Dire("ferme");
        for (int k=0;k<16;++k) { b.Image(1100); (void)b.AEcran(); }
        CHECK(b.AEcran().find("Ana")!=std::string::npos);
        g_f.presents=2;
        b.Image(300);
        CHECK(b.AEcran().empty());
    }
    {
        Banc b;
        b.Parler(true,"droits\tmoi\tmods=false");
        CHECK(b.La("online.amis") && b.La("online.perso.ouvrir") && !b.La("player.god"));
        b.Dire("agir\tonline.amis"); CHECK(d.Texte(req.c_str())=="ami");
        b.Dire("agir\tonline.quitter");
        CHECK(!fs::exists(chemin) && !fs::exists(d.ou/req));
    }
    _wputenv_s(L"HNH_CREATEUR_FICHIER",envPerso.c_str());
    {
        d.Ecrire(nom,"deja present");
        Banc b;
        b.Parler(true);
        b.Dire("agir\tonline.quitter");
        CHECK(d.Texte(nom)=="deja present");
    }
    {
        const auto autre=d.ou/"0123456789abcdef0123456789abcdef.txt";
        _wputenv_s(L"HNH_CODE_FICHIER", autre.c_str());
        Banc b;
        b.Parler(true);
        CHECK(!fs::exists(autre));
    }
    _wputenv_s(L"HNH_CODE_FICHIER",cible.c_str());
    _wputenv_s(L"LOCALAPPDATA",local.c_str());
#endif
}
void Cadence() {
    for (unsigned ips : {20u,30u,33u,40u,60u,90u,120u,144u,240u}) {
        hnh_online::CadenceEtat c;
        unsigned n=0;
        for (unsigned image=0;image<5*ips;++image) {
            const auto t=0xffffff00u+(image*1000u)/ips;  // passage du compteur par zero
            n+=c.Echeance(t);
            CHECK(!c.Echeance(t)); // meme instant
        }
        CHECK(n==5*std::min(30u,ips));
        CHECK(c.Echeance(100000) && !c.Echeance(100001) && !c.Echeance(100032) && c.Echeance(100034));
    }
    for (unsigned ips : {33u,40u}) {
        Banc b;
        b.Parler(true);
        b.Image(500);
        g_f.envois=0;
        for (unsigned image=1;image<=ips;++image)
            b.Image((image*1000u)/ips-((image-1)*1000u)/ips);
        CHECK(g_f.envois==30);
    }
}
void Recoder() {
    Banc b;
    b.Parler(true);
    b.Entendre({"invitation\tprete\tnumero=1 code=\"HNH1-NEUF\" minutes=120 usages=3"});
    CHECK(b.Message().find("a changé") == std::string::npos);  // il n'en a encore donne aucun
    b.Dire("agir\tonline.copier");
    CHECK(b.papiers == g_f.code && b.Aide("online.copier").find("seulement à eux") != std::string::npos);
    const std::string avant = g_f.code;
    g_f.code = "HNH1-0123456789ABCDEF";
    b.Dire("ferme");
    b.Attendre(60, 300);
    b.Entendre({"invitation\tfermee\tnumero=1", "invitation\tprete\tnumero=2 code=\"HNH1-0123456789ABCDEF\" minutes=120 usages=3"});
    CHECK(b.AEcran().find("Le code de ta partie a changé") == 0 && b.AEcran().find("HNH1") == std::string::npos);
    b.Dire("ouvre");
    b.Image(300);
    CHECK(b.Aide("online.copier").find("n'ouvre plus la partie") != std::string::npos && b.papiers == avant);
    b.Dire("agir\tonline.copier");
    b.Image(300);
    CHECK(b.papiers == "HNH1-0123456789ABCDEF" && b.Aide("online.copier").find("n'ouvre plus") == std::string::npos && !AuJournal("0123456789ABCDEF"));
}

// Rejoindre avec le code copie, aller vers l'hote, perdre la liaison.
void Rejoindre() {
    Banc b;
    b.Dire("agir\tonline.rejoindre");
    CHECK(b.lus == 1 && b.Ton() == "non" && !b.Partie().Active() && g_f.rejoint.empty());  // ce n'est pas un code
    b.papiers = "  HNH1-ABCDEF0123456789\r\n";
    b.Dire("agir\tonline.rejoindre");
    CHECK(b.lus == 2 && g_f.rejoint == "HNH1-ABCDEF0123456789" && b.Partie().Active() && b.La("online.quitter"));
    b.Dire("agir\tonline.aller.0");
    CHECK(b.Ton() == "info");  // pas encore dedans
    g_f.phase = HNH_DEDANS;
    g_f.place = 2;
    g_f.presents = 5;
    g_f.autres[0].pos[0] = 100.0f;
    g_f.autres[0].pos[1] = -50.0f;
    g_f.autres[0].pos[2] = 12.0f;
    b.Image(300);
    CHECK(b.La("online.joueur.0") && b.Valeur("online.joueur.2") == "toi" && !b.La("online.copier"));
    b.Dire("agir\tonline.aller.0");
    CHECK(b.Message().find("position") != std::string::npos);  // rien de frais
    g_f.frais[0] = true;
    b.Image(300);
    CHECK(b.Partie().Ici().frais[0] && !b.Partie().Ici().frais[2]);
    b.O("tp.x").f = 7.0f;
    CHECK(b.Boutons("online.joueur.0").find("online.aller.") == std::string::npos);  // rien n'a dit que cette partie le permet : ni bouton, ni effet
    b.Dire("agir\tonline.aller.0");
    CHECK(b.Ton() == "non" && b.O("tp.x").f == 7.0f);
    // une position impossible n'entre pas
    g_f.autres[0].pos[2] = std::numeric_limits<float>::quiet_NaN();
    b.Image(300);
    CHECK(!b.Partie().Ici().frais[0]);
    g_f.phase = HNH_PERDU;
    b.Image(300);
    CHECK(!b.Partie().Active() && g_f.quittes == 1 && b.Message().find("La liaison est perdue") == 0 && b.La("online.creer"));
    const int envois = g_f.envois;
    b.Attendre(100);
    CHECK(g_f.envois == envois && b.lus == 2);
    // pourquoi elle est finie : dans les mots du reseau, lus avant de quitter ; apres, il ne dit plus que « coupe »
    b.Dire("agir\tonline.rejoindre");
    g_f.phase = HNH_DEDANS;
    b.Image(300);
    g_f.statut = "L'hôte a fermé la partie.";
    g_f.phase = HNH_PERDU;
    b.Image(300);
    CHECK(!b.Partie().Active() && g_f.quittes == 2 && b.Ton() == "non" && b.Message() == "L'hôte a fermé la partie. Tu continues en solo.");
}

// Pendant un chargement, je n'ai plus de personnage : qui arrive et qui part se dit au retour. Et si l'hote m'a cru parti, tout recommence a zero.
void Charger() {
    Banc b;
    b.Dire("agir\tonline.creer");
    g_f.phase = HNH_HOTE;
    g_f.presents = 3;
    b.Image(300);
    const auto moi = g_results[H("PLAYER_PED_ID")];
    HnhEvenement e{};
    e.sorte = HNH_EV_ARRIVEE;
    e.de = 1;
    e.vers = 0xFFFFFFFFu;
    g_results[H("PLAYER_PED_ID")] = {0, 0};
    b.Image(300);
    g_f.evenements = {e};
    b.Attendre(20);
    CHECK(g_f.evenements.empty() && b.Message().find("Joueur 2") == std::string::npos);  // ote de la file, mais pas encore dit
    g_results[H("PLAYER_PED_ID")] = moi;
    b.Image(300);
    CHECK(b.Message().find("Joueur 2") == 0);
    // j'arrive de nouveau, sans avoir vu la coupure : ce que je croyais des voitures ne vaut plus rien
    hnh_online::vehicules::M().registre.Connaitre(4, 0x1234, {1, 2, 3});
    CHECK(hnh_online::vehicules::M().registre.De(4) != nullptr);
    e.de = 0;
    g_f.evenements = {e};
    b.Image(300);
    CHECK(hnh_online::vehicules::M().registre.De(4) == nullptr);
}

// Une fonction que ce jeu n'a pas : la page dit laquelle, et ce qui s'arrete. Toutes la : elle n'en parle pas.
void Manquante() {
    for (bool toutes : {true, false}) {
        Banc b;
        for (const char* n : hnh_online::pantins::kIlFaut) g_bound.insert(H(n));
        for (const char* n : hnh_online::vehicules::kBesoins) g_bound.insert(H(n));
        if (!toutes) g_bound.erase(H("TASK_JUMP")), g_bound.erase(H("SET_VEHICLE_STEER_BIAS"));
        b.Dire("agir\tonline.creer");
        g_f.phase = HNH_HOTE;
        b.Image(300);
        b.Image(300);
        const auto dit = [&b](const char* id, const char* quoi) {
            const auto* l = b.Ligne("O", id);
            return l && (*l)[12].find(quoi) != std::string::npos && fen::Lettres((*l)[12]) <= 130;
        };
        CHECK(b.La("online.manque.joueurs") == !toutes && b.La("online.manque.voitures") == !toutes);
        CHECK(toutes || (dit("online.manque.joueurs", "TASK_JUMP") && dit("online.manque.voitures", "SET_VEHICLE_STEER_BIAS")));
        b.Dire("agir\tonline.quitter");
    }
}

// Trois boutons au plus sur une rangee, « id=nom|id=nom », chacun assez court.
bool Boutons(const std::string& s) {
    if (s.empty()) return true;
    int n = 0;
    for (std::size_t a = 0;; ++n) {
        const std::size_t b = std::min(s.find('|', a), s.size()), e = s.find('=', a);
        if (e == std::string::npos || e == a || e + 1 >= b || fen::Lettres(s.substr(e + 1, b - e - 1)) > 18) return false;
        if (b == s.size()) return n < 3;
        a = b + 1;
    }
}

// Chaque mot tient dans la fenetre, dans les deux langues et dans tous les etats.
void Textes() {
    for (bool anglais : {false, true}) {
        Banc b(anglais);
        const auto tient = [&] {
            const auto* c = b.Ligne("C", "online");
            CHECK(c && c->size() == 5 && fen::Lettres((*c)[4]) <= 115);
            for (const auto& l : b.vu) {
                if (l[0] == "M") CHECK(fen::Lettres(l[3]) <= 130);
                if (l[0] != "O" || l[1].rfind("online.", 0) != 0) continue;
                const bool bon = l.size() == 13 && !l[4].empty() && !l[11].empty() && !l[12].empty() && fen::Lettres(l[4]) <= 24 && fen::Lettres(l[11]) <= 60 && fen::Lettres(l[12]) <= 130 && Boutons(l[10]);
                if (!bon) std::printf("  en ligne, %s : un mot manque, ou deborde (%zu lettres)\n", l[1].c_str(), l.size() > 12 ? fen::Lettres(l[12]) : 0);
                CHECK(bon);
            }
        };
        tient();
        // avant d'ouvrir une partie, la page dit de jouer sur une copie : le jeu enregistre seul ; une fois dedans, elle n'en parle plus
        CHECK(b.La("online.sauvegarde") && (*b.Ligne("O", "online.sauvegarde"))[12].find(anglais ? "a copy of your modded game" : "une copie de ta partie avec mods") != std::string::npos);
        g_f.la = false;
        b.Dire("agir\tonline.creer");
        tient();
        g_f.la = true;
        g_f.manque = "hnh_online_phase";
        b.Dire("agir\tonline.creer");
        tient();
        g_f.manque.clear();
        g_f.version = 7;
        b.Dire("agir\tonline.creer");
        tient();
        g_f.version = HNH_ONLINE_VERSION;
        b.Dire("agir\tonline.rejoindre");
        tient();
        b.Dire("agir\tonline.creer");
        g_f.presents = 15;
        for (std::uint32_t phase : {HNH_OUVRE, HNH_HOTE, HNH_REJOINT, HNH_DEDANS}) {
            g_f.phase = phase;
            b.Image(300);
            tient();
            CHECK(!b.La("online.sauvegarde"));
        }
        g_f.statut = std::string(300, 'e') + "é";  // une phrase trop longue du reseau est coupee
        b.Image(300);
        tient();
        g_f.phase = HNH_PERDU;
        b.Image(300);
        tient();
        // et avec tout ce qu'une partie peut dire, dans les noms et les phrases les plus longs
        g_f.statut.clear();
        const std::string nom(60, 'M'), long_(900, 'W'), qui = "id=\"id-long\" nom=\"" + nom + "\"";
        for (bool hote : {true, false}) {
            Banc d(anglais);
            d.Parler(hote);
            d.vu.clear();
            const std::string moi = hote ? "id-hote" : "id-ami", lui = hote ? "id-ami" : "id-hote";
            std::vector<std::string> l{"entree\tdemande\t" + qui, "hote\tpropose\t" + qui};
            for (const char* role : {"proprietaire", "gestionnaire", "membre", "invite", "inconnu"}) {
                l.push_back(std::string("joueur\tla\tplace=2 present=false ping=59999 role=\"") + role + "\" " + qui);
                l.push_back("chat\tdit\tplace=2 nom=\"" + nom + "\" texte=\"" + long_ + "\" groupe=true");
                l.push_back("social\tinvite\tg=7 qui=\"" + moi + "\" par=\"id-long\" fin=9");
                l.push_back("social\tmarqueur\tm=5 qui=\"id-long\" x=-9000 y=9000 z=1 genre=0 fin=9");
                g_f.presents = 7;
                d.Entendre(l);
                b.vu = d.vu;
                tient();
                CHECK(!d.vu.empty() && d.La("online.joueur.2") && d.La("online.point.m5") && d.La("online.groupe.invitation") && d.La("online.entrant.1") == hote);
                l.clear();
            }
            d.Entendre({"social\tgroupe\tg=8 qui=\"" + moi + "\"", "social\tentre\tg=8 qui=\"id-long\"", "social\tentre\tg=8 qui=\"" + lui + "\""});
            b.vu = d.vu;
            tient();
            CHECK(d.La("online.groupe"));
            d.papiers = long_;
            for (const char* ordre : {"agir\tonline.coller", "agir\tonline.sortir.2", "agir\tonline.point", "agir\tonline.dire", "agir\tonline.point.guide.5", "agir\tonline.portes", "agir\tonline.porte"}) {
                d.Dire(ordre);
                d.Image(300);
                b.vu = d.vu;
                tient();
            }
            CHECK(d.La("online.brouillon"));
            // la porte : un ami, un membre, un inconnu, un faux ami
            d.Entendre({"entree\tdemande\tid=\"a\" repere=\"a1b2c3\" ami=\"" + nom + "\" nom=\"" + nom + "\"", "entree\tdemande\tid=\"b\" repere=\"a1b2c3\" membre=true nom=\"" + nom + "\"",
                        "entree\tdemande\tid=\"c\" repere=\"a1b2c3\" nom=\"" + nom + "\"", "entree\tdemande\tid=\"d\" repere=\"a1b2c3\" nom_d_ami=true nom=\"" + nom + "\""});
            b.vu = d.vu;
            tient();
            CHECK(d.La("online.entrants") == hote);
            // la campagne, avec beaucoup d'argent, et l'autre membre la : inviter, passer la main ; puis chaque pause, au premier et au second appui
            d.Entendre({"campagne\tnom\tnom=\"" + long_ + "\"", "campagne\tmembre\tjoueur=\"" + moi + "\" nom=\"" + nom + "\" role=\"proprietaire\"", "campagne\tmembre\tjoueur=\"id-autre\" nom=\"" + nom + "\" role=\"gestionnaire\"",
                        "campagne\targent\tde=\"commun\" total=1999999999", "campagne\targent\tde=\"" + moi + "\" total=1999999999", "campagne\tmission\tmission=\"m\"",
                        "joueur\tla\tplace=2 present=true ping=59999 role=\"gestionnaire\" " + qui, "joueur\tla\tplace=1 present=true ping=59999 role=\"gestionnaire\" id=\"" + (hote ? lui : moi) + "\" nom=\"" + nom + "\""});
            b.vu = d.vu;
            tient();
            CHECK(d.La("online.campagne") && d.La("online.passer.2") == hote);
            d.Dire("agir\tonline.passer.2");
            d.Image(300);
            b.vu = d.vu;
            tient();
            for (const char* k : {"pause", "hote.perdu", "hote.absent", "hote.parti"}) {
                d.Entendre({std::string("annonce\t") + k + "\ttexte=\"" + long_ + "\"", "joueur\tla\tplace=2 present=false ping=59999 role=\"gestionnaire\" " + qui});
                CHECK(d.La("online.pause") && d.La("online.pause.sans") == (hote && k[0] == 'p') && d.La("online.pause.seul") == (k[0] == 'h'));
                b.vu = d.vu;
                tient();
                for (const char* o : {"agir\tonline.pause.sans", "agir\tonline.pause.seul", "agir\tonline.pause.attendre"}) d.Dire(o);
                d.Image(300);
                b.vu = d.vu;
                tient();
            }
            d.Entendre({"annonce\tpause.fin\ttexte=\"x\""});
            for (const char* m : {"proposee\tmission=\"m\" partie=\"p\" argent=5 min=2 max=4 place=0 ", "etape\tetape=0 genre=\"trajet\" x=5000 y=1 z=2 rayon=20 a_verifier=false ", "etape\tetape=1 genre=\"objectif\" total=900 ", "echec\t"}) {
                const std::string dit = std::string("mission\t") + m + "titre=\"" + nom + "\" texte=\"" + long_ + "\"";
                d.Entendre(m[0] == 'p' ? std::vector<std::string>{dit, "mission\tjoueur\tjoueur=\"" + moi + "\" place=0 role=0", "mission\tpart\tjoueur=\"" + moi + "\" place=0 part=100", "mission\tparts\tversion=3",
                                                                  "mission\tpart\tjoueur=\"" + moi + "\" place=0 part=100"}
                                       : std::vector<std::string>{"mission\tdepart\tpartie=\"p\"", dit});
                if (m[0] == 'e' && m[1] == 't') d.Entendre({"mission\tattente\ttexte=\"" + long_ + "\""});
                d.Dire("agir\tonline.mission.abandonner");
                d.Image(300);
                b.vu = d.vu;
                tient();
                CHECK(d.La("online.mission"));
            }
        }
    }
}

// ================================================================== avec la bibliotheque qui parle

// Des amis frappent : le bon entre, meme si la liste bouge entre le regard et le clic ; et rien ne repond pour le joueur.
void Frapper() {
    Banc b;
    b.Parler(true);
    CHECK(b.Nom("online.joueur.1") == "Zoé" && b.Aide("online.joueur.1").find("Membre") == 0 && b.Nom("online.joueur.0").find("Ana") == 0);
    b.Entendre({"entree\tdemande\tid=\"id-un\" nom=\"Un\"", "entree\tdemande\tid=\"id-deux\" nom=\"Deux\"", "entree\tdemande\tid=\"id-un\" nom=\"Un\""});
    CHECK(b.La("online.entrant.1") && b.La("online.entrant.2") && !b.La("online.entrant.3") && g_f.demandes.empty());
    b.Entendre({"entree\tpartie\tid=\"id-un\""});  // le premier s'en va
    CHECK(!b.La("online.entrant.1") && b.Nom("online.entrant.2").find("Deux") == 0);
    b.Dire("agir\tonline.entre.1");
    CHECK(g_f.demandes.empty() && b.Message().find("attend plus") != std::string::npos);  // pas le suivant a sa place
    b.Dire("agir\tonline.entre.2");
    CHECK(b.Demande() == "entree\toui\tid=\"id-deux\" role=\"invite\"" && b.Ton() == "ok");
    b.Image(300);
    CHECK(!b.La("online.entrant.2"));
    b.Entendre({"entree\tdemande\tid=\"id-trois\" nom=\"Trois\"", "entree\tdemande\tid=\"id-quatre\" nom=\"Quatre\""});
    b.Dire("agir\tonline.membre.3");
    CHECK(b.Demande() == "entree\toui\tid=\"id-trois\" role=\"membre\"");
    g_f.reponse = -3;
    b.Dire("agir\tonline.refuse.4");
    b.Image(300);
    CHECK(b.Demande() == "entree\tnon\tid=\"id-quatre\"" && b.Ton() == "non" && b.La("online.entrant.4"));  // pas parti : il attend encore
    // un nom truque ne sort pas de sa rangee, et une identite absente n'est personne
    b.Entendre({"entree\tdemande\tid=\"id-cinq\" nom=\"A\\nB|C=D\"", "entree\tdemande\tnom=\"Sans identite\"", "entree\tdemande\tid=\"\" nom=\"Vide\""});
    CHECK(b.Nom("online.entrant.5").find("A B|C=D") == 0 && !b.La("online.entrant.6") && !AuJournal("Deux") && !AuJournal("Trois") && !AuJournal("Zoé"));
}

// « Comme membre » : l'invitation dans la campagne part toute seule, une fois, quand la personne est la. « Accepter » n'invite pas.
void Accueillir() {
    Banc b;
    b.Parler(true);
    b.Entendre({"campagne\tnom\tnom=\"Nos soirées\"", "campagne\tmembre\tjoueur=\"id-hote\" nom=\"Ana\" role=\"proprietaire\"", "entree\tdemande\tid=\"id-un\" nom=\"Un\"", "entree\tdemande\tid=\"id-deux\" nom=\"Deux\""});
    b.Dire("agir\tonline.membre.1");
    CHECK(b.Demande() == "entree\toui\tid=\"id-un\" role=\"membre\"");
    b.Dire("agir\tonline.entre.2");
    CHECK(b.Demande() == "entree\toui\tid=\"id-deux\" role=\"invite\"");
    b.Attendre(5, 300);
    CHECK(g_f.demandes.empty());  // pas encore la
    const std::vector<std::string> la{"joueur\tla\tplace=2 id=\"id-un\" nom=\"Un\" role=\"invite\" present=true", "joueur\tla\tplace=3 id=\"id-deux\" nom=\"Deux\" role=\"invite\" present=true"};
    b.Entendre(la);
    CHECK(b.Demande() == "campagne\tinviter\tjoueur=\"id-un\" nom=\"Un\" role=\"membre\"");
    b.Entendre(la);
    b.Attendre(5, 300);
    CHECK(g_f.demandes.empty());
}

// Un ami est nomme comme tel ; celui qui porte seulement son nom ne l'est jamais, et n'est jamais propose comme membre.
void Reconnaitre() {
    Banc b;
    b.Parler(true);
    b.Entendre({"entree\tdemande\tid=\"id-sam\" nom=\"Sam\" repere=\"a1b2c3\" ami=\"Sam du lycée\"", "entree\tdemande\tid=\"id-max\" nom=\"Max\" repere=\"d4e5f6\"", "entree\tdemande\tid=\"id-vieux\" nom=\"Lou\"",
                "entree\tdemande\tid=\"id-zed\" nom=\"Zed\" repere=\"778899\" membre=true"});
    CHECK(b.Aide("online.entrant.4").find("Déjà membre de la campagne, repère 778899.") == 0);
    b.Entendre({"entree\tpartie\tid=\"id-zed\""});
    CHECK(b.Aide("online.entrant.1").find("C'est bien ton ami Sam du lycée, repère a1b2c3.") == 0 && b.Aide("online.entrant.1").find("a1b2c3") != std::string::npos && b.Boutons("online.entrant.1").find("online.membre.1") != std::string::npos);
    CHECK(b.Aide("online.entrant.2").find("Pas dans ta liste d'amis, repère d4e5f6.") == 0 && b.Aide("online.entrant.3").find("Cette personne verra") == 0);  // l'ancienne bibliotheque ne sait pas : on n'en dit rien
    CHECK(b.Aide("online.entrants").find("Membre : invité aussi dans la campagne") != std::string::npos);
    for (const char* id : {"online.entrant.1", "online.entrant.2", "online.entrant.3"}) CHECK(b.Aide(id).find("verra les noms des membres et l'argent de la campagne") != std::string::npos);
    b.Dire("ferme");
    b.Attendre(60, 300);
    b.Entendre({"entree\tdemande\tid=\"id-faux\" nom=\"Sam\" repere=\"0099ff\" nom_d_ami=true"});
    CHECK(b.AEcran().find("PAS lui") != std::string::npos);
    b.Dire("ouvre");
    b.Image(300);
    const std::string f = b.Boutons("online.entrant.5");
    CHECK(b.Nom("online.entrant.5") == "Ce n'est PAS ton ami Sam" && b.Aide("online.entrant.5").find("Même nom, autre identité, repère 0099ff.") == 0 && f.find("online.refuse.5=") == 0 && f.find("membre") == std::string::npos && f.find("online.entre.5=") != std::string::npos);
    CHECK(b.Aide("online.entrant.5").find("0099ff") != std::string::npos && b.Aide("online.entrant.5").find("verra les noms des membres") != std::string::npos);
    b.Dire("agir\tonline.membre.5");  // le bouton n'existe pas, mais une vieille fenetre pourrait encore le demander
    b.Image(300);
    CHECK(g_f.demandes.empty() && b.Ton() == "non" && b.La("online.entrant.5"));
    b.Dire("agir\tonline.entre.5");
    CHECK(b.Demande() == "entree\toui\tid=\"id-faux\" role=\"invite\"");
    CHECK(!AuJournal("Sam") && !AuJournal("Max") && !AuJournal("a1b2c3"));
}

// L'hote disparait : la partie attend. Un membre peut continuer sur sa copie, en deux appuis ; un invite ne peut qu'attendre.
void Attendre() {
    const std::vector<std::string> campagne{"campagne\tnom\tnom=\"Nos soirées\"", "campagne\tmembre\tjoueur=\"id-hote\" nom=\"Ana\" role=\"proprietaire\"", "campagne\tmembre\tjoueur=\"id-ami\" nom=\"Zoé\" role=\"membre\"",
                                            "campagne\targent\tde=\"commun\" total=750", "campagne\targent\tde=\"id-ami\" nom=\"Zoé\" total=150", "campagne\targent\tde=\"id-inconnu\" total=9", "campagne\tmission\tmission=\"colis\""};
    Banc b;
    b.Parler(false);
    b.Entendre(campagne);
    CHECK(b.Valeur("online.campagne") == "750 $" && b.Aide("online.campagne").find("À toi : 150 $") != std::string::npos);
    for (const char* o : {"agir\tonline.pause.attendre", "agir\tonline.pause.seul", "agir\tonline.pause.seul", "agir\tonline.pause.sans"}) b.Dire(o);
    CHECK(!b.La("online.pause") && g_f.demandes.empty());  // l'hote est la
    b.Entendre({"annonce\thote.perdu\ttexte=\"L'hôte ne répond plus.\""});
    g_f.phase = HNH_REJOINT;  // la bibliotheque cherche : la page montre quand meme la pause
    b.Image(300);
    CHECK(b.Nom("online.pause") == "L'hôte ne répond plus" && b.Aide("online.pause").find("Nos soirées") != std::string::npos && b.Aide("online.pause").find("à toi 150 $") != std::string::npos);
    b.Dire("agir\tonline.pause.attendre");
    b.Image(300);
    CHECK(b.Valeur("online.pause") == "on attend" && !b.La("online.pause.attendre") && g_f.demandes.empty());
    b.Entendre({"annonce\thote.absent\ttexte=\"L'hôte ne revient pas.\""});
    CHECK(b.Nom("online.pause") == "L'hôte ne revient pas");
    b.Dire("agir\tonline.pause.seul");
    b.Image(300);
    CHECK(g_f.demandes.empty() && b.Valeur("online.pause.seul") == "Confirmer" && b.Aide("online.pause.seul").find("autre version") != std::string::npos);
    b.Dire("agir\tonline.pause.seul");
    CHECK(b.Demande() == "hote\ta_part");
    b.Entendre({"annonce\treleve.a_part\ttexte=\"Tu continues de ton côté.\""});
    CHECK(!b.La("online.pause"));
    for (const char* fin : {"annonce\thote.revenu\ttexte=\"L'hôte est de retour.\"", "annonce\treleve.faite\ttexte=\"Ana est l'hôte.\"", "etat\tneuf"}) {
        b.Entendre({"annonce\thote.perdu\ttexte=\"L'hôte ne répond plus.\""});
        CHECK(b.La("online.pause") && b.Valeur("online.pause") == "en pause");  // l'attente d'avant est oubliee
        b.Entendre({fin});
        CHECK(!b.La("online.pause") && !b.La("online.pause.attendre") && !b.La("online.pause.seul"));
    }
    Banc i;  // pas membre : rien a continuer
    i.Parler(false);
    i.Entendre({campagne[0], campagne[1], "annonce\thote.parti\ttexte=\"L'hôte a quitté la partie.\""});
    CHECK(i.Nom("online.pause") == "L'hôte a quitté la partie" && i.Aide("online.pause").find("tu n'en es pas membre") != std::string::npos && i.La("online.pause.attendre") && !i.La("online.pause.seul"));
    for (int k = 0; k < 2; ++k) i.Dire("agir\tonline.pause.seul");
    CHECK(g_f.demandes.empty());
    for (bool hote : {true, false}) {  // des joueurs manquent : l'hote seul peut continuer sans eux
        Banc a;
        a.Parler(hote);
        a.Entendre({"joueur\tla\tplace=2 id=\"id-max\" nom=\"Max\" role=\"invite\" present=false", "annonce\tpause\ttexte=\"Des joueurs ne répondent plus.\""});
        CHECK(a.Nom("online.pause") == "Ne répond plus : Max" && a.La("online.pause.sans") == hote && (!hote || a.Nom("online.pause.sans") == "Continuer sans les absents"));
        a.Dire("agir\tonline.pause.sans");
        a.Image(300);
        CHECK(g_f.demandes.empty() && (a.Valeur("online.pause.sans") == "Confirmer") == hote);
        a.Dire("agir\tonline.pause.sans");
        CHECK(hote ? a.Demande() == "hote\ta_part" : g_f.demandes.empty());
        a.Entendre({"annonce\tpause.fin\ttexte=\"La partie reprend.\""});
        CHECK(!a.La("online.pause") && !a.La("online.pause.sans"));
        a.Entendre({"annonce\tpause\ttexte=\"Des joueurs ne répondent plus.\""});
        CHECK(a.La("online.pause"));
        a.Entendre({"annonce\tpause.sans_eux\ttexte=\"La partie continue sans ceux qui ne répondent plus.\""});
        CHECK(!a.La("online.pause") && !a.La("online.pause.sans"));
    }
}

// Revenu apres une absence, il attend a la porte : l'hote est la, la page ne dit plus qu'il ne repond pas.
void RevenirALaPorte() {
    Banc b;
    b.Parler(false);
    b.Entendre({"annonce\thote.perdu\ttexte=\"L'hôte ne répond plus.\""});
    CHECK(b.La("online.pause"));
    b.Entendre({"annonce\tentree.attente\ttexte=\"On attend que l'hôte te laisse entrer.\""});
    CHECK(!b.La("online.pause") && b.Message().find("te laisse entrer") != std::string::npos);
}

// Ce que la partie permet (« droits »). Non, ou un autre mot : tout est rendu, ferme, et dit une fois. Oui : rien ne change et rien n'est dit.
void Droits() {
    const std::string phrase = "Tes mods sont coupés pendant cette partie en ligne.";
    for (const char* ligne : {"droits\tmoi\tmods=false", "droits\tmoi", "droits\tmoi\tmods=\"true\"", "droits\tmoi\tmods=1"}) {
        Banc b;
        b.Dire("agir\tplayer.god");
        CHECK(b.O("player.god").on && b.La("player.god"));
        b.Parler(true, ligne);
        CHECK(b.Message() == phrase && !b.O("player.god").on);
        const std::string numero = b.Ligne("M") ? (*b.Ligne("M"))[1] : "?";
        CHECK(!b.La("player.god") && !b.La("tp.waypoint") && !b.Ligne("C", "joueur") && !b.Ligne("C", "favoris") && !b.Ligne("C", "armes") && !b.La("menu.taille") && b.La("online.quitter"));
        const std::string lui = b.Boutons("online.joueur.1");
        CHECK(lui.find("online.aller.") == std::string::npos && lui.rfind("online.sortir.1=", 0) == 0);  // ni teleportation, ni bouton vide
        b.Dire("agir\tplayer.god");  // un clic en retard, ou un raccourci
        b.Dire("regler\tplayer.god\t1");
        CHECK(!b.O("player.god").on);
        CHECK(!b.fx.t.Set("player.god", true) && !b.O("player.god").on && !b.fx.t.Activate("tp.waypoint"));  // le launcher, un fichier de commandes
        b.Entendre({ligne});
        b.Attendre(10, 300);
        CHECK(b.Ligne("M") && (*b.Ligne("M"))[1] == numero);
        b.Dire("agir\tonline.quitter");
        b.Attendre(10, 300);
        CHECK(!b.Partie().Active() && b.La("player.god") && !b.O("player.god").on);  // rouvert, rien ne se rallume
        b.Dire("agir\tplayer.god");
        CHECK(b.O("player.god").on);
    }
    {
        Banc b;
        b.Dire("agir\tplayer.god");
        g_log.clear();
        b.Parler(true);
        b.Attendre(20, 300);
        CHECK(b.O("player.god").on && b.La("player.god") && b.Message().find("mods") == std::string::npos && !AuJournal("Tes mods") && !AuJournal("droits"));
        b.Dire("agir\tplayer.superjump");
        CHECK(b.O("player.superjump").on);
        g_f.autres[1].pos[0] = 100.0f;
        g_f.autres[1].pos[1] = -50.0f;
        g_f.autres[1].pos[2] = 12.0f;
        g_f.frais[1] = true;
        b.Image(300);
        b.O("tp.x").f = 7.0f;
        CHECK(b.Boutons("online.joueur.1").find("online.aller.1=") != std::string::npos);
        b.Dire("agir\tonline.aller.1");
        CHECK(b.Ton() == "ok" && b.O("tp.x").f == 7.0f);
        b.Dire("agir\tonline.quitter");
        b.Attendre(10, 300);
        CHECK(!b.Partie().Active() && b.O("player.god").on && b.O("player.superjump").on);
    }
    for (const bool aTemps : {false, true}) {  // la bibliotheque se tait : ferme tout de suite, rendu au bout de trois secondes
        Banc b;
        b.f.LaPageEnLigne().attenteDroits = 3000;
        b.Dire("agir\tplayer.god");
        b.Parler(true, nullptr);
        CHECK(!b.La("player.god") && b.O("player.god").on && b.Message() != phrase);
        b.Dire("agir\tplayer.superjump");
        CHECK(!b.O("player.superjump").on);
        if (aTemps) b.Entendre({"droits\tmoi\tmods=true"});
        b.Attendre(12, 300);
        CHECK(b.O("player.god").on == aTemps && b.La("player.god") == aTemps && (b.Message() == phrase) == !aTemps);
        b.Entendre({"droits\tmoi\tmods=true"});  // apres coup : rouvert, rien ne se rallume
        CHECK(b.La("player.god") && b.O("player.god").on == aTemps);
    }
    {  // ouverte par les boutons de la page : la bibliotheque n'y dit rien, donc c'est non
        Banc b;
        b.f.LaPageEnLigne().attenteDroits = 3000;
        b.Dire("agir\tplayer.god");
        b.Dire("agir\tonline.creer");
        g_f.phase = HNH_HOTE;
        b.Attendre(15, 300);
        CHECK(b.Partie().Active() && !b.O("player.god").on && !b.La("player.god") && b.Message() == phrase);
    }
}

// L'hote passe la main, en deux appuis, et a un membre seulement.
void Passer() {
    Banc b;
    b.Parler(true);
    b.Entendre({"joueur\tla\tplace=2 id=\"id-max\" nom=\"Max\" role=\"invite\" present=true", "joueur\tla\tplace=3 id=\"id-lou\" nom=\"Lou\" role=\"membre\" present=false"});
    g_f.presents = 15;
    b.Image(300);
    CHECK(b.Valeur("online.passer.1") == "Passer la main" && b.Nom("online.passer.1") == "Passer la main à Zoé" && !b.La("online.passer.0") && !b.La("online.passer.2") && !b.La("online.passer.3"));
    b.Dire("agir\tonline.passer.1");
    b.Image(300);
    CHECK(g_f.demandes.empty() && b.Valeur("online.passer.1") == "Confirmer");
    b.Dire("agir\tonline.passer.1");
    CHECK(b.Demande() == "hote\tceder\tplace=1");
    for (const char* o : {"agir\tonline.passer.0", "agir\tonline.passer.2", "agir\tonline.passer.3", "agir\tonline.passer.9"})
        for (int k = 0; k < 2; ++k) b.Dire(o);
    CHECK(g_f.demandes.empty() && !AuJournal("Zoé"));
    Banc i;
    i.Parler(false);
    CHECK(!i.La("online.passer.0") && !i.La("online.passer.1"));
    for (int k = 0; k < 2; ++k) i.Dire("agir\tonline.passer.0");
    CHECK(g_f.demandes.empty() && i.Message().find("Seul l'hôte") == 0);
}

// Faire sortir quelqu'un : l'hote seul, et en deux appuis sur la meme personne.
void Exclure() {
    Banc b;
    b.Parler(true);
    CHECK(b.Boutons("online.joueur.1").find("online.sortir.1=Faire sortir") != std::string::npos && b.Boutons("online.joueur.0").find("sortir") == std::string::npos);
    b.Dire("agir\tonline.sortir.1");
    b.Image(300);
    CHECK(g_f.demandes.empty() && b.Message().find("Zoé") == 0 && b.Boutons("online.joueur.1").find("Oui, dehors") != std::string::npos);
    b.Attendre(30, 300);  // trop tard : il faut redemander
    b.Dire("agir\tonline.sortir.1");
    CHECK(g_f.demandes.empty());
    b.Entendre({"joueur\tla\tplace=1 id=\"id-autre\" nom=\"Max\" role=\"invite\" present=true ping=9"});  // un autre a pris sa place
    b.Dire("agir\tonline.sortir.1");
    CHECK(g_f.demandes.empty() && b.Message().find("Max") == 0);
    b.Dire("agir\tonline.sortir.1");
    CHECK(b.Demande().find("joueur\tsortir\tplace=1 texte=\"") == 0 && b.Ton() == "ok");
    for (const char* o : {"agir\tonline.sortir.0", "agir\tonline.sortir.2", "agir\tonline.sortir.9", "agir\tonline.sortir.", "agir\tonline.sortir.-1", "agir\tonline.sortir.4294967297"})
        for (int k = 0; k < 2; ++k) b.Dire(o);
    CHECK(g_f.demandes.empty());
    Banc i;  // un invite
    i.Parler(false);
    CHECK(i.Boutons("online.joueur.0").find("sortir") == std::string::npos);
    for (int k = 0; k < 2; ++k) i.Dire("agir\tonline.sortir.0");
    CHECK(g_f.demandes.empty() && i.Message().find("Seul l'hôte") == 0);
}

// L'hote passe la main : celui a qui il le propose repond, une fois.
void Succeder() {
    Banc b;
    b.Parler(false);
    for (const char* o : {"agir\tonline.suite.oui", "agir\tonline.suite.non"}) b.Dire(o);
    CHECK(!b.La("online.suite") && g_f.demandes.empty());  // personne ne l'a demande
    b.Entendre({"hote\tpropose\tid=\"id-hote\" nom=\"Ana\""});
    CHECK(b.Nom("online.suite").find("Ana") == 0 && b.Message().find("Ana te propose") == 0 && g_f.demandes.empty());
    b.Dire("agir\tonline.suite.oui");
    b.Image(300);
    CHECK(b.Demande() == "hote\toui" && !b.La("online.suite"));
    b.Dire("agir\tonline.suite.oui");
    CHECK(g_f.demandes.empty());
    b.Entendre({"hote\tpropose\tid=\"id-hote\""});
    b.Dire("agir\tonline.suite.non");
    CHECK(b.Demande() == "hote\tnon");
}

// Le chat : lu dans la fenetre, a l'ecran si elle est fermee, jamais au journal ; ecrit d'une phrase toute prete, ou d'un texte copie, relu avant de partir.
void Bavarder() {
    Banc b;
    b.Parler(true);
    b.Entendre({"chat\tdit\tplace=1 nom=\"Zoé\" texte=\"On se retrouve au port\" groupe=false"});
    CHECK(b.Message() == "Zoé : On se retrouve au port" && b.Aide("online.parole.0") == "On se retrouve au port" && b.Nom("online.parole.0") == "Zoé" && b.AEcran().empty());
    b.Dire("regler\tonline.dire\t2");
    b.Dire("agir\tonline.dire.tous");
    CHECK(b.Demande() == "chat\tdire\ttexte=\"J'arrive.\" groupe=false" && b.Boutons("online.dire").find("groupe") == std::string::npos);
    for (const double v : {-5.0, 1e300, static_cast<double>(NAN)}) {
        CHECK(b.f.LaPageEnLigne().Regler("online.dire", v));
        b.Dire("agir\tonline.dire.tous");
    }
    CHECK(g_f.demandes.size() == 3);  // toujours une phrase de la liste
    g_f.demandes.clear();
    b.papiers = "Rendez-vous\r\nà \"midi\"\t!";
    b.Dire("agir\tonline.coller");
    b.Image(300);
    CHECK(b.lus == 1 && g_f.demandes.empty() && b.Aide("online.brouillon") == "Rendez-vous  à \"midi\" !" && !b.La("online.coller"));  // montre, pas parti
    g_f.reponse = -3;
    b.Dire("agir\tonline.brouillon.tous");
    b.Image(300);
    CHECK(b.Ton() == "non" && b.La("online.brouillon"));  // refuse : le texte reste
    g_f.reponse = 0;
    g_f.demandes.clear();
    b.Dire("agir\tonline.brouillon.tous");
    b.Image(300);
    CHECK(b.Demande() == "chat\tdire\ttexte=\"Rendez-vous  à \"midi\" !\" groupe=false" && b.La("online.coller"));
    b.Dire("agir\tonline.brouillon.tous");
    b.papiers = " \r\n ";
    b.Dire("agir\tonline.coller");
    CHECK(g_f.demandes.empty() && b.Message().find("Rien à dire") == 0);
    // la fenetre fermee : a l'ecran, un court instant, puis plus rien
    b.Dire("ferme");
    b.Entendre({"chat\tdit\tplace=1 nom=\"Zoé\" texte=\"Tu viens ?\" groupe=true"});
    CHECK(b.AEcran() == "Zoé (groupe) : Tu viens ?");
    b.Attendre(25, 300);
    CHECK(b.AEcran().empty() && !AuJournal("Zoé") && !AuJournal("retrouve au port") && !AuJournal("Tu viens") && !AuJournal("midi"));
}

// Montrer un point, suivre celui d'un ami, effacer le sien.
void Montrer() {
    Banc b;
    b.Parler(true);
    b.Dire("agir\tonline.point");
    CHECK(g_f.demandes.empty() && b.Message().find("Pose d'abord un point") == 0);
    g_results[H("IS_WAYPOINT_ACTIVE")] = {1};
    b.Dire("agir\tonline.point");
    CHECK(g_f.demandes.empty() && b.Ton() == "non");  // pose, mais le jeu ne dit pas ou
    g_results[H("_GET_WAYPOINT_COORDS")] = {PackXY(500.4f, -600.6f), F(0.0f)};
    b.Dire("agir\tonline.point");
    CHECK(b.Demande() == "social\tmarquer\tx=500 y=-601 z=0 genre=0 tous=true" && b.Ton() == "ok");
    // un ami montre le sien : droit devant, puis derriere ; la distance a plat
    const auto& moi = b.Partie().Moi();
    const auto point = [&](int m, const char* qui, int dx, int dy) {
        return "social\tmarqueur\tm=" + std::to_string(m) + " qui=\"" + qui + "\" x=" + std::to_string(std::lround(moi.pos[0]) + dx) + " y=" + std::to_string(std::lround(moi.pos[1]) + dy) + " z=900 genre=0 fin=9";
    };
    b.Entendre({point(11, "id-ami", 0, 340), point(12, "id-hote", -70, 0), "social\tmarqueur\tm=13 qui=\"id-ami\" x=1e300 y=0 z=0", "social\tmarqueur\tm=14 qui=\"id-ami\" x=\"a\" y=0 z=0", "social\tmarqueur\tm=15 qui=\"id-ami\" x=1"});
    CHECK(b.Nom("online.point.m11") == "Point de Zoé" && b.Valeur("online.point.m11") == "340\xC2\xA0m" && b.Aide("online.point.m11").find("devant toi") != std::string::npos);
    CHECK(b.Nom("online.point.m12") == "Ton point" && b.Aide("online.point.m12").find("à gauche") != std::string::npos && b.Boutons("online.point.m12").find("Effacer") != std::string::npos);
    CHECK(!b.La("online.point.m13") && !b.La("online.point.m14") && !b.La("online.point.m15") && b.Boutons("online.point.m11").find("Effacer") == std::string::npos);
    b.Dire("agir\tonline.point.efface.12");
    CHECK(b.Demande() == "social\teffacer\tm=12");
    b.Dire("agir\tonline.point.guide.11");
    b.Dire("ferme");
    b.Attendre(3);
    CHECK(b.AEcran() == "Point de Zoé : 340\xC2\xA0m, devant toi.");
    b.Entendre({"social\tmarqueur_retire\tm=11"});
    CHECK(b.AEcran().empty());
    // tout oublier : les faits suivants disent ce qui vaut encore
    b.Entendre({point(20, "id-ami", 5, 5), "etat\tneuf"});
    b.Dire("ouvre");
    b.Image(300);
    CHECK(!b.La("online.point.m20") && b.Nom("online.joueur.1") == "Zoé");
}

// Le groupe : inviter par un bouton, accepter, voir ses membres, quitter.
void Grouper() {
    Banc b;
    b.Parler(true);
    CHECK(b.La("online.groupe.creer") && b.Boutons("online.joueur.1").find("inviter") == std::string::npos);
    b.Dire("agir\tonline.groupe.creer");
    CHECK(b.Demande() == "social\tcreer");
    b.Entendre({"social\tgroupe\tg=3 qui=\"id-hote\""});
    CHECK(b.Aide("online.groupe") == "toi (chef)" && b.Boutons("online.dire").find("online.dire.groupe=") != std::string::npos);
    b.Dire("agir\tonline.inviter.1");
    CHECK(b.Demande() == "social\tinviter\tqui=\"id-ami\"");
    b.Entendre({"social\tinvite\tg=3 qui=\"id-ami\" par=\"id-hote\" fin=9"});
    CHECK(b.Boutons("online.joueur.1").find("inviter") == std::string::npos);  // deja invitee
    b.Entendre({"social\tentre\tg=3 qui=\"id-ami\""});
    CHECK(b.Aide("online.groupe") == "toi (chef), Zoé" && b.Valeur("online.groupe") == "2 joueurs");
    b.Entendre({"social\tsorti\tg=3 qui=\"id-hote\""});
    CHECK(!b.La("online.groupe") && b.La("online.groupe.creer"));
    b.Entendre({"social\tinvite\tg=3 qui=\"id-hote\" par=\"id-ami\" fin=9"});
    CHECK(b.Nom("online.groupe.invitation").find("Zoé t'invite") == 0);
    b.Dire("agir\tonline.groupe.oui.3");
    CHECK(b.Demande() == "social\taccepter\tg=3");
    b.Entendre({"social\tinvitation_finie\tg=3 qui=\"id-hote\""});
    CHECK(!b.La("online.groupe.invitation"));
    // un point montre a un groupe : dit a tous les PC, montre dans ce groupe seulement
    b.Dire("ferme");
    b.Attendre(60, 300);
    b.Entendre({"social\tmarqueur\tm=31 qui=\"id-ami\" x=10 y=20 z=30 genre=0 fin=9 g=3", "social\tmarqueur\tm=32 qui=\"id-ami\" x=10 y=20 z=30 genre=0 fin=9 g=\"a\""});
    CHECK(b.AEcran().empty());
    b.Dire("ouvre");
    b.Image(300);
    CHECK(!b.La("online.point.m31") && !b.La("online.point.m32"));
    b.Entendre({"social\tentre\tg=3 qui=\"id-hote\""});
    CHECK(b.Nom("online.point.m31") == "Point de Zoé (groupe)" && !b.La("online.point.m32"));
    b.Entendre({"social\tmarqueur\tm=33 qui=\"id-hote\" x=10 y=20 z=30 genre=0 fin=9 g=3", "social\tsorti\tg=3 qui=\"id-ami\""});
    CHECK(!b.La("online.point.m31") && b.Nom("online.point.m33") == "Ton point (groupe)");  // ses points s'en vont avec lui
    b.Entendre({"social\tsorti\tg=3 qui=\"id-hote\"", "social\tgroupe\tg=3 qui=\"id-hote\""});
    CHECK(b.La("online.groupe") && !b.La("online.point.m33"));
}

// La mission : proposee, acceptee, l'objectif et sa distance ; l'arrivee part toute seule, une fois tant que l'hote n'a pas repondu.
void Missionner() {
    Banc b;
    b.Parler(false);
    const auto& moi = b.Partie().Moi();
    const auto etape = [&](int n, int dy) {
        return "mission\tetape\tetape=" + std::to_string(n) + " genre=\"trajet\" texte=\"Rejoins le port\" x=" + std::to_string(std::lround(moi.pos[0])) + " y=" + std::to_string(std::lround(moi.pos[1]) + dy) + " z=" + std::to_string(std::lround(moi.pos[2])) + " rayon=20 a_verifier=false";
    };
    b.Entendre({etape(0, 0)});
    CHECK(!b.La("online.mission") && g_f.demandes.empty());  // aucune mission : une etape seule ne fait rien
    b.Entendre({"mission\tproposee\tmission=\"port\" partie=\"p7\" titre=\"Le port\" texte=\"Une livraison.\" argent=100 min=2 max=4 place=0"});
    CHECK(b.Nom("online.mission") == "Le port" && b.Boutons("online.mission").find("J'en suis") != std::string::npos && b.Boutons("online.mission").find("partir") == std::string::npos);
    b.Dire("agir\tonline.mission.oui");
    CHECK(b.Demande() == "mission\tpret\tpret=true");
    b.Entendre({"mission\tjoueur\tjoueur=\"id-ami\" place=1 role=0", "mission\tparts\tversion=2", "mission\tpart\tjoueur=\"id-ami\" place=1 part=50"});
    b.Dire("agir\tonline.mission.part");
    CHECK(b.Demande() == "mission\taccepter\tversion=2" && b.Boutons("online.mission").find("50") != std::string::npos);
    b.Entendre({"mission\taccord\tjoueur=\"id-ami\" place=1", "mission\tdepart\tpartie=\"p7\"", etape(0, 500)});
    CHECK(b.Valeur("online.objectif") == "500\xC2\xA0m" && b.Aide("online.objectif") == "Rejoins le port" && b.Boutons("online.mission").find("abandonner") == std::string::npos);
    b.Attendre(20, 300);
    CHECK(g_f.demandes.empty());  // pas arrive : rien ne part
    b.Entendre({etape(1, 5)});
    CHECK(g_f.demandes.size() == 1 && g_f.demandes[0].find("mission\tarrive\tpartie=\"p7\" essai=0 etape=1 x=") == 0);
    b.Attendre(3, 300);
    CHECK(g_f.demandes.size() == 1);
    b.Attendre(5, 300);
    CHECK(g_f.demandes.size() == 2);  // sans reponse, une fois de plus
    b.Entendre({"mission\tarrive\tjoueur=\"id-hote\" place=0", "mission\tarrive\tjoueur=\"id-ami\" place=1"});
    g_f.demandes.clear();
    b.Attendre(20, 300);
    CHECK(g_f.demandes.empty() && b.Valeur("online.objectif") == "tu y es");
    // il manque quelqu'un : ceux qui restent votent ; puis une scene, que l'on peut vouloir passer
    CHECK(!b.La("online.mission.attente"));
    b.Entendre({"mission\tattente\ttexte=\"Il manque un joueur.\""});
    CHECK(b.La("online.mission.attente") && b.Message() == "Il manque un joueur.");
    b.Dire("agir\tonline.mission.reduit");
    CHECK(b.Demande() == "mission\tcontinuer\tpartie=\"p7\" essai=0 etape=1 choix=\"reduit\"");
    b.Dire("agir\tonline.mission.point");
    CHECK(b.Demande() == "mission\tcontinuer\tpartie=\"p7\" essai=0 etape=1 choix=\"point\"");
    b.Entendre({"mission\tecarte\tjoueur=\"id-hote\"", "mission\tetape\tetape=2 genre=\"cinematique\" nom=\"quai\" texte=\"Le quai\" delai_s=60"});
    CHECK(!b.La("online.mission.attente") && b.Boutons("online.objectif").find("online.mission.passer=") == 0 && b.Valeur("online.objectif") == "en cours");
    b.Dire("agir\tonline.mission.passer");
    CHECK(b.Demande() == "mission\tcine_passer\tpartie=\"p7\" essai=0 etape=2");
    b.Entendre({"mission\techec\ttexte=\"Un joueur est tombé.\""});
    CHECK(b.Valeur("online.mission") == "ratée" && b.Message() == "Un joueur est tombé." && !b.La("online.objectif") && b.Boutons("online.mission").find("reprendre") == std::string::npos);
    b.Dire("agir\tonline.mission.reprendre");
    CHECK(b.Demande() == "mission\treprendre");
    b.Entendre({"mission\treprise\tetape=1 essai=4", etape(1, 0)});
    CHECK(g_f.demandes.size() == 1 && g_f.demandes[0].find("essai=4") != std::string::npos);
    b.Entendre({"mission\treussie\ttexte=\"Mission réussie.\""});
    CHECK(!b.La("online.mission") && b.Message() == "Mission réussie.");
    // l'hote l'arrete pour tout le monde : en deux appuis
    Banc h;
    h.Parler(true);
    h.Entendre({"mission\tproposee\tmission=\"port\" partie=\"p7\" titre=\"Le port\"", "mission\tdepart\tpartie=\"p7\""});
    h.Dire("agir\tonline.mission.abandonner");
    CHECK(g_f.demandes.empty());
    h.Dire("agir\tonline.mission.abandonner");
    CHECK(h.Demande() == "mission\tabandonner");
}

void Ici(float x, float y, float z) { g_results[H("GET_ENTITY_COORDS")] = {PackXY(x, y), F(z)}; }

// Ce que le jeu dit de lui-meme pendant une mission : une action quand j'y suis, la fin d'une scene, ma mort. Une fois, puis toutes les deux secondes.
void Jouer() {
    Banc b;
    b.Parler(false);
    Ici(100, 200, 10);
    b.Entendre({"mission\tproposee\tmission=\"colis\" partie=\"p1\" titre=\"Les colis\"", "mission\tdepart\tpartie=\"p1\"", "mission\tetape\tetape=0 genre=\"trajet\" texte=\"Venez\" x=100 y=200 z=10 rayon=12 a_verifier=true"});
    b.Attendre(10, 300);
    CHECK(g_f.demandes.empty() && b.Aide("online.objectif").find("pas encore vérifié") != std::string::npos);  // je n'en suis pas : l'hote refuserait
    b.Entendre({"mission\tjoueur\tjoueur=\"id-ami\" place=1 role=\"porteur\""});
    CHECK(b.Demande() == "mission\tarrive\tpartie=\"p1\" essai=0 etape=0 x=100 y=200 z=10");
    // trois actions, en cercle autour du lieu rejoint : rien au milieu, une seule a la fois, et jamais celle qui est deja comptee
    b.Entendre({"mission\tarrive\tjoueur=\"id-ami\" place=0", "mission\tetape\tetape=1 genre=\"objectif\" texte=\"Ramassez\" total=3"});  // ma place a change, pas mon identite
    b.Attendre(10, 300);
    CHECK(g_f.demandes.empty() && b.Valeur("online.objectif") == "0 sur 3" && b.Boutons("online.objectif").find("guide") != std::string::npos);
    Ici(107, 201, 10);
    b.Attendre(3, 300);
    CHECK(b.Demande() == "mission\tfait\tpartie=\"p1\" essai=0 etape=1 action=\"colis_1\"");
    b.Attendre(7, 300);
    CHECK(b.Demande() == "mission\tfait\tpartie=\"p1\" essai=0 etape=1 action=\"colis_1\"");  // sans reponse
    b.Entendre({"mission\tfait\taction=\"colis_1\" place=1 compte=1 total=3"});
    b.Attendre(20, 300);
    CHECK(g_f.demandes.empty() && b.Valeur("online.objectif") == "1 sur 3");
    Ici(96, 207, 30);  // au-dessus : un autre etage
    b.Attendre(10, 300);
    CHECK(g_f.demandes.empty());
    Ici(96, 207, 10);
    b.Attendre(1, 300);
    CHECK(b.Demande().find("action=\"colis_2\"") != std::string::npos);
    // une scene n'est encore qu'un texte : elle est finie quand on a eu le temps de le lire, et l'hote l'apprend une fois
    b.Entendre({"mission\tetape\tetape=2 genre=\"cinematique\" nom=\"m\" texte=\"Vite\" delai_s=30"});
    b.Attendre(19, 300);
    CHECK(g_f.demandes.empty());
    b.Attendre(3, 300);
    CHECK(b.Demande() == "mission\tcine_fini\tpartie=\"p1\" essai=0 etape=2");
    b.Entendre({"mission\tcine_fini\tjoueur=\"id-hote\" place=1"});
    b.Attendre(7, 300);
    CHECK(b.Demande().find("cine_fini") != std::string::npos);  // celle d'un autre : la mienne n'est pas arrivee
    b.Entendre({"mission\tcine_fini\tjoueur=\"id-ami\" place=1"});
    b.Attendre(20, 300);
    CHECK(g_f.demandes.empty());
    // je meurs : ratee. Une seule fois, et pas une seconde fois si l'hote relance pendant que je suis encore a terre
    b.Entendre({"mission\tetape\tetape=3 genre=\"trajet\" texte=\"Rentrez\" x=900 y=900 z=10 rayon=5"});
    g_results[H("IS_PED_DEAD_OR_DYING")] = {1};
    b.Attendre(2, 300);
    CHECK(b.Demande() == "mission\techec\tpartie=\"p1\" essai=0 etape=3");
    b.Entendre({"refus\tetape.passee\ttexte=\"Cette étape est déjà passée.\"", "mission\techec\ttexte=\"Mission ratée.\""});
    CHECK(b.Message() == "Mission ratée.");
    b.Entendre({"mission\treprise\tetape=3 essai=1", "mission\tetape\tetape=3 genre=\"trajet\" texte=\"Rentrez\" x=900 y=900 z=10 rayon=5"});
    b.Attendre(20, 300);
    CHECK(g_f.demandes.empty());
    g_results[H("IS_PED_DEAD_OR_DYING")] = {0};
    b.Attendre(10, 300);
    g_results[H("IS_PED_DEAD_OR_DYING")] = {1};
    b.Attendre(2, 300);
    CHECK(b.Demande().find("echec\tpartie=\"p1\" essai=1") != std::string::npos);
    // hors mission, mourir ne dit rien
    Banc c;
    c.Parler(false);
    g_results[H("IS_PED_DEAD_OR_DYING")] = {1};
    c.Attendre(10, 300);
    CHECK(g_f.demandes.empty());
    CHECK(c.La("online.proposer.colis"));
    c.Dire("agir\tonline.proposer.colis");
    CHECK(c.Demande() == "mission\tproposer\tmission=\"colis\"");
}

// Le defi d'un mod : l'hote compte seul. Au point, si rien ne vient, une question toutes les douze secondes ; sa reponse dit ce qui manque.
void Defier() {
    Banc b;
    b.Parler(false);
    Ici(0, 0, 10);
    CHECK(!b.La("online.defi.hnh.convoi"));
    // avant le premier point : la bibliotheque n'en dit encore rien ; le jour ou elle le dira ainsi, il se montre
    b.Entendre({"mod:hnh.convoi\tpasse\tetape=0 sur=3 texte=\"Convoi\" x=90 y=0 z=10 rayon=8"});
    CHECK(b.Valeur("online.defi.hnh.convoi") == "à faire" && b.Message() == "Défi commun : Convoi");
    b.Entendre({"mod:hnh.convoi\tpasse\tetape=1 sur=3 texte=\"Départ du convoi\" vehicule=5 couleur=\"#ff2a6d\" x=250.5 y=0.0 z=10.0 rayon=8.0"});
    CHECK(b.Valeur("online.defi.hnh.convoi") == "1 sur 3" && b.Aide("online.defi.hnh.convoi").find("Prochain point : 250") != std::string::npos && b.Message() == "Départ du convoi 1 sur 3.");
    b.Dire("ferme");
    b.Attendre(2);
    CHECK(b.AEcran().find("Prochain point : 250") == 0);
    b.Dire("ouvre");
    b.Attendre(20, 300);
    CHECK(g_f.demandes.empty());
    Ici(247, 2, 10);
    b.Attendre(8, 300);
    CHECK(g_f.demandes.empty());  // l'hote l'a peut-etre deja vu
    b.Attendre(3, 300);
    CHECK(b.Demande() == "mod:hnh.convoi\tpasser\tetape=2");
    b.Entendre({"refus\tequipe.passager\ttexte=\"Il manque un passager.\""});
    CHECK(b.Message() == "Il manque un passager.");
    b.Attendre(30, 300);
    CHECK(g_f.demandes.empty());
    b.Entendre({"refus\tpoint.deja\ttexte=\"Ce point est déjà compté.\""});
    CHECK(b.Message() == "Il manque un passager.");  // la question a croise la reponse : le joueur n'a rien a en savoir
    b.Entendre({"mod:hnh.convoi\treussi\tetape=3 sur=3 texte=\"Convoi arrivé !\" x=1 y=1 z=1 rayon=5"});
    CHECK(b.Message() == "Convoi arrivé !" && b.Valeur("online.defi.hnh.convoi") == "réussi" && b.Boutons("online.defi.hnh.convoi").empty());
    Ici(1, 1, 1);
    b.Attendre(60, 300);
    CHECK(g_f.demandes.empty());
}

// Ce que la partie a decide pour le monde et pour nous : etoiles, heure, ciel, mode passif, pret, campagne.
void Appliquer() {
    for (bool hote : {false, true}) {
        Banc b;
        b.Parler(hote);
        const std::string moi = hote ? "0" : "1", lui = hote ? "1" : "0";
        const int avant = Count("VI_RAISE_PLAYER_WANTED_LEVEL"), claires = Count("CLEAR_PLAYER_WANTED_LEVEL");
        b.Entendre({"monde\trecherche\tcible=" + lui + " niveau=4"});
        CHECK(Count("VI_RAISE_PLAYER_WANTED_LEVEL") == avant && b.Aide(("online.joueur." + lui).c_str()).find("4 étoiles") != std::string::npos);  // les siennes, pas les miennes
        b.Entendre({"monde\trecherche\tcible=" + moi + " niveau=3"});
        CHECK(Count("VI_RAISE_PLAYER_WANTED_LEVEL") == avant + 1 && Last("VI_RAISE_PLAYER_WANTED_LEVEL")->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, 3}) && Count("CLEAR_PLAYER_WANTED_LEVEL") == claires + 1);
        b.Attendre(20, 300);
        CHECK(Count("VI_RAISE_PLAYER_WANTED_LEVEL") == avant + 1);  // une fois : la police me perd ensuite comme d'habitude
        g_results[H("GET_PLAYER_WANTED_LEVEL")] = {2};
        b.Entendre({"monde\trecherche\tcible=" + moi + " niveau=2"});
        CHECK(Count("CLEAR_PLAYER_WANTED_LEVEL") == claires + 1);  // j'en ai deja autant
        b.fx.t.Find("player.neverwanted")->on = true;
        b.Entendre({"monde\trecherche\tcible=" + moi + " niveau=5"});
        CHECK(Count("VI_RAISE_PLAYER_WANTED_LEVEL") == avant + 1);  // « Jamais recherche » passe devant
        b.fx.t.Find("player.neverwanted")->on = false;

        // l'heure et le ciel : l'hote les pose, les autres suivent deja les siens ; et un vieux fait redit ne ramene pas l'heure en arriere
        const int heures = Count("SET_CLOCK_TIME"), ciels = Count("SET_WEATHER_TYPE");
        b.Entendre({"monde\theure\tminutes=1170", "monde\tmeteo\ttype=1420204096"});
        CHECK(Count("SET_CLOCK_TIME") == heures + hote && Count("SET_WEATHER_TYPE") == ciels + hote);
        if (hote) CHECK(Last("SET_CLOCK_TIME")->args == (std::vector<std::uint64_t>{19, 30, 0, 0}) && Last("SET_WEATHER_TYPE")->args[0] == 0x54A69840u);
        b.Entendre({"etat\tneuf", "monde\theure\tminutes=60", "monde\tmeteo\ttype=1420204096", "joueur\tla\tplace=0 id=\"id-hote\" nom=\"Ana\" role=\"proprietaire\"", "joueur\tla\tplace=1 id=\"id-ami\" nom=\"Zoé\" role=\"membre\""});
        b.Entendre({"monde\tmeteo\ttype=77"});  // un ciel que ce menu ne connait pas
        CHECK(Count("SET_CLOCK_TIME") == heures + hote && Count("SET_WEATHER_TYPE") == ciels + hote);
        CHECK(b.La("online.heure") == hote && b.La("online.ciel") == hote);
        if (hote) {
            b.Dire("agir\tonline.heure.480");
            CHECK(b.Demande() == "monde\theure\tminutes=480");
            b.Dire("agir\tonline.ciel.14");
            CHECK(b.Demande() == "monde\tmeteo\ttype=1420204096");
            b.Dire("agir\tonline.ciel.99");
            b.Dire("agir\tonline.heure.1440");
            CHECK(g_f.demandes.empty());
        }

        // pret et en paix : demandes par mes boutons, montres quand le fait revient
        const std::string ligne = "online.joueur." + moi, moiId = hote ? "id-hote" : "id-ami", luiId = hote ? "id-ami" : "id-hote";
        b.Dire("agir\tonline.pret.oui");
        CHECK(b.Demande() == "social\tpret\toui=true" && b.Boutons(ligne.c_str()).find("online.pret.oui") == 0);
        b.Dire("agir\tonline.passif.oui");
        CHECK(b.Demande() == "social\tpassif\tactif=true" && b.Partie().Ici().passifs == 0);
        b.Entendre({"social\tpret\tqui=\"" + moiId + "\" oui=true", "social\tpassif\tqui=\"" + luiId + "\" actif=true"});
        CHECK(b.Partie().Ici().passifs == (hote ? 2u : 1u) && b.Aide(ligne.c_str()).find("Prêt.") != std::string::npos && b.Boutons(ligne.c_str()).find("online.pret.non") == 0);
        CHECK(b.Aide(("online.joueur." + lui).c_str()).find("En mode passif.") != std::string::npos);
        b.Entendre({"social\tpassif_sortie\tqui=\"" + luiId + "\" fin=99"});
        CHECK(b.Partie().Ici().passifs != 0);  // encore dix secondes
        b.Entendre({"social\tpassif\tqui=\"" + luiId + "\" actif=false"});
        CHECK(b.Partie().Ici().passifs == 0);

        // la campagne : redite en entier, l'argent commun, et une invitation a accepter
        b.Entendre({"campagne\tneuf", "campagne\tnom\tnom=\"Vice\"", "campagne\tmembre\tjoueur=\"id-hote\" nom=\"Ana\" role=\"proprietaire\"", "campagne\targent\tde=\"commun\" nom=\"commun\" total=500", "campagne\targent\tde=\"id-hote\" nom=\"Ana\" total=9",
                    "campagne\tmission\tmission=\"colis\""});
        CHECK(b.Nom("online.campagne") == "Vice" && b.Valeur("online.campagne") == "500 $" && b.Aide("online.campagne").find("1 membre(s), 1 mission(s)") == 0);
        CHECK(b.La("online.campagne.inviter.1") == hote && !b.La("online.campagne.inviter.0"));  // qui la gere invite, un joueur a la fois, et pas lui-meme
        if (hote) {
            b.Dire("agir\tonline.campagne.inviter.1");
            CHECK(b.Demande() == "campagne\tinviter\tjoueur=\"id-ami\" nom=\"Zoé\" role=\"membre\"");
        }
        b.Entendre({"campagne\tinvitation\tjoueur=\"id-ami\" nom=\"Zoé\" role=\"membre\" par=\"id-hote\"", "campagne\tneuf", "campagne\tnom\tnom=\"Vice\"", "campagne\targent\tde=\"commun\" nom=\"commun\" total=700"});
        CHECK(b.La("online.campagne.invitation") == !hote && b.Valeur("online.campagne") == "700 $" && b.Aide("online.campagne").find("0 membre(s), 0 mission(s)") == 0);
        if (!hote) {
            CHECK(b.Nom("online.campagne.invitation") == "Rejoindre la campagne « Vice » ?");
            b.Dire("agir\tonline.campagne.non");
            CHECK(b.Demande() == "campagne\trefuser");
            b.Dire("agir\tonline.campagne.oui");
            CHECK(b.Demande() == "campagne\taccepter");
        }
        b.Entendre({"campagne\tmembre\tjoueur=\"id-hote\" nom=\"Ana\" role=\"gestionnaire\""});
        CHECK(!hote || b.Valeur("online.campagne.inviter.1") == "invité");
        b.Entendre({"campagne\tmembre\tjoueur=\"id-ami\" nom=\"Zoé\" role=\"membre\""});
        CHECK(!b.La("online.campagne.invitation") && !b.La("online.campagne.inviter.1") && !b.La("online.campagne.inviter.0"));  // un membre n'invite pas d'ici
    }
}

// Les regles choisies dans le launcher : la case « Les joueurs peuvent se blesser » les suit chez tous, et le mode passif se cache s'il est interdit.
void Reglementer() {
    for (bool hote : {true, false}) {
        Banc b;
        b.Parler(hote);
        const std::string moi = std::string("online.joueur.") + (hote ? "0" : "1");
        const auto regle = [&](const std::string& l) { g_f.lignes = {l}; b.Image(300); CHECK(g_f.lignes.empty()); };  // telle quelle : ce n'est pas la forme des autres
        CHECK(b.Partie().Blessures());
        regle("regles\t{\"combat\":\"cooperation\",\"passif_permis\":false}");
        CHECK(!b.Partie().Blessures() && b.Boutons(moi.c_str()).find("passif") == std::string::npos && b.Valeur("online.blessures") == (hote ? "0" : "non"));
        // illisible, inconnue, ou un objet dans un objet : rien ne change
        for (const char* faux : {"regles\t{\"combat\":\"pvp_libre\"", "regles\t{\"combat\":\"guerre\"}", "regles\t{\"combat\":{\"combat\":\"pvp_libre\"}}", "regles\t{\"combat\":[\"pvp_libre\"]}", "regles\t{\"combat\":\"pvp\\u005flibre\"}",
                                 "regles\t{\"combat\":\"pvp_libre\"} ", "regles\t{}", "regles\t{\"combat\":\"pvp_libre\",\"combat\":\"pvp_libre\"}", "regles\t{", "regles\t{\"combat\":", "regles\t{\"combat\":\"pvp_libre\",}"})
            regle(faux);
        CHECK(!b.Partie().Blessures());
        regle("regles\t{\"combat\": \"pvp_libre\", \"places\": 4, \"passif_permis\": true}");
        CHECK(b.Partie().Blessures() && b.Boutons(moi.c_str()).find("online.passif.oui") != std::string::npos);
        regle("regles\tdites\tcombat=\"cooperation");  // la forme des autres lignes marche aussi
        CHECK(!b.Partie().Blessures());
        if (hote) {  // et l'hote garde la main ensuite
            b.Dire("regler\tonline.blessures\t1");
            CHECK(b.Partie().Blessures());
            regle("etat\tneuf");
            CHECK(b.Partie().Blessures());
        }
        regle("regles\tdites\tcombat=\"cooperation");
        b.Dire("agir\tonline.quitter");  // la regle d'une partie ne suit pas dans la suivante
    }
}

// L'hote propose, regle les parts sur la sienne, puis lance ; un invite ne voit pas ces boutons-la.
void Partager() {
    const std::vector<std::string> prets{"mission\tproposee\tmission=\"colis\" partie=\"p1\" titre=\"Les colis\" place=0", "mission\tjoueur\tjoueur=\"id-hote\" place=0", "mission\tjoueur\tjoueur=\"id-ami\" place=1", "mission\tparts\tversion=3",
                                         "mission\tpart\tjoueur=\"id-hote\" place=0 part=52", "mission\tpart\tjoueur=\"id-ami\" place=1 part=48"};
    Banc b;
    b.Parler(true);
    CHECK(b.La("online.proposer.colis"));
    b.Entendre(prets);
    CHECK(!b.La("online.proposer.colis") && b.Valeur("online.part.1") == "48 %" && !b.La("online.part.0"));
    b.Dire("agir\tonline.part.plus.1");
    CHECK(b.Demande() == "mission\tparts\tp0=47 p1=53");
    b.Dire("agir\tonline.part.moins.1");
    CHECK(b.Demande() == "mission\tparts\tp0=57 p1=43");
    b.Entendre({"mission\tparts\tversion=4", "mission\tpart\tjoueur=\"id-hote\" place=0 part=3", "mission\tpart\tjoueur=\"id-ami\" place=1 part=97", "mission\taccord\tjoueur=\"id-ami\" place=1"});
    CHECK(b.Valeur("online.part.1") == "97 %, accepté");
    b.Dire("agir\tonline.part.plus.1");
    CHECK(b.Demande() == "mission\tparts\tp0=0 p1=100");  // jamais sous zero
    for (const char* id : {"online.part.plus.0", "online.part.plus.9", "online.part.moins.31"}) b.Dire(std::string("agir\t") + id);
    CHECK(g_f.demandes.empty());
    b.Entendre({"mission\tdepart\tpartie=\"p1\""});
    b.Dire("agir\tonline.part.plus.1");
    CHECK(!b.La("online.part.1") && g_f.demandes.empty());  // figees apres le depart
    Banc i;
    i.Parler(false);
    i.Entendre(prets);
    CHECK(i.La("online.mission") && !i.La("online.part.0") && i.Boutons("online.mission").find("partir") == std::string::npos);
    i.Entendre({"joueur\tla\tplace=1 id=\"id-ami\" nom=\"Ami\" role=\"gestionnaire\" present=true"});  // un gerant arrete une mission, il ne la lance pas
    CHECK(i.Boutons("online.mission").find("partir") == std::string::npos);
    i.Entendre({"mission\tdepart\tpartie=\"p1\""});
    CHECK(i.Boutons("online.mission").find("abandonner") != std::string::npos);
    // a deux, la bibliotheque donnerait deux fois le premier role : on demande celui qui manque, et on peut en changer
    Banc r;
    r.Parler(false);
    r.Entendre({"mission\tproposee\tmission=\"colis\" partie=\"p1\" titre=\"Les colis\" place=0", "mission\tjoueur\tjoueur=\"id-hote\" place=0 role=\"eclaireur\""});
    r.Dire("agir\tonline.mission.oui");
    CHECK(r.Demande() == "mission\tpret\tpret=true role=\"porteur\"");
    r.Entendre({"mission\tjoueur\tjoueur=\"id-ami\" place=1 role=\"porteur\""});
    CHECK(r.Boutons("online.mission").find("Être éclaireur") != std::string::npos);
    r.Dire("agir\tonline.mission.role");
    CHECK(r.Demande() == "mission\tpret\tpret=true role=\"eclaireur\"");
    r.Entendre({"mission\tparti\tjoueur=\"id-hote\"", "mission\tjoueur\tjoueur=\"id-ami\" place=1 role=\"eclaireur\""});
    CHECK(r.Boutons("online.mission").find("Être porteur") != std::string::npos);
    r.Entendre({"mission\tparti\tjoueur=\"id-ami\""});
    r.Dire("agir\tonline.mission.oui");
    CHECK(r.Demande() == "mission\tpret\tpret=true role=\"eclaireur\"");  // ceux qui sont partis ne comptent plus
}

// 1.16, demande du joueur : les autres se voient sur la carte du jeu, aussi en mode stable. Seul HNH_JOUEURS_CARTE=0 coupe les reperes.
// L'attente du test depend du lancement, independamment du code du menu.
static bool ReperesAttendus() {
    const char* carte = std::getenv("HNH_JOUEURS_CARTE");
    return !carte || std::strcmp(carte, "0") != 0;
}
// Reperes coupes : aucun appel aux reperes natifs, meme pendant les transitions.
static bool ReperesInactifs(const std::map<std::uint64_t, std::vector<std::uint64_t>>& poses) {
    return poses.empty() && Count("BLIP_ADD_FOR_COORDS") == 0 && Count("REMOVE_BLIP") == 0 &&
           Count("DOES_BLIP_EXIST") == 0 && Count("SET_BLIP_COORDS") == 0;
}
static void SansAppelAuxReperes() {
    for (const char* nom : {"BLIP_ADD_FOR_COORDS", "SET_BLIP_COORDS", "DOES_BLIP_EXIST", "REMOVE_BLIP"})
        CHECK(Count(nom) == 0);
}

// Sur la carte du jeu : l'objectif, le prochain point d'un defi, les points des autres ; retires des qu'ils ne comptent plus, et tous a la fin.
void Reperer() {
    Banc b;
    const bool afficher = ReperesAttendus();
    hnh_online::carte::M().sait = -1;  // ici, seulement les lieux
    std::uint64_t dernier = 100;
    std::map<std::uint64_t, std::vector<std::uint64_t>> poses;
    g_faux[H("BLIP_ADD_FOR_COORDS")] = [&](const std::vector<std::uint64_t>& a) { poses[++dernier] = a; return dernier; };
    g_faux[H("DOES_BLIP_EXIST")] = [&](const std::vector<std::uint64_t>& a) -> std::uint64_t { return poses.count(a[0]); };
    g_faux[H("REMOVE_BLIP")] = [&](const std::vector<std::uint64_t>& a) -> std::uint64_t {
        auto& ou = *reinterpret_cast<std::uint64_t*>(static_cast<std::uintptr_t>(a[0]));
        CHECK(poses.erase(ou) == 1);
        ou = 0;
        return 0;
    };
    b.Parler(false);
    b.Attendre(10, 300);
    CHECK(Count("BLIP_ADD_FOR_COORDS") == 0 && Count("DOES_BLIP_EXIST") == 0);
    b.Entendre({"social\tmarqueur\tm=1 qui=\"id-ami\" x=5 y=6 z=7", "social\tmarqueur\tm=2 qui=\"id-hote\" x=50 y=60 z=70", "mission\tproposee\tmission=\"m\" partie=\"p\"", "mission\tdepart\tpartie=\"p\"", "mission\tetape\tetape=0 genre=\"trajet\" texte=\"a\" x=100 y=200 z=10 rayon=3"});
    CHECK(afficher ? poses.size() == 2 && poses.begin()->second == (std::vector<std::uint64_t>{0x1857A152u, PackXY(100, 200), F(10)}) && poses.rbegin()->second[1] == PackXY(50, 60) : ReperesInactifs(poses));  // pas le mien
    b.Attendre(30, 300);
    CHECK(afficher ? dernier == 102 : ReperesInactifs(poses) && dernier == 100);
    poses.clear();  // un chargement a vide la carte : ils reviennent
    b.Attendre(8, 300);
    CHECK(afficher ? poses.size() == 2 && dernier == 104 : ReperesInactifs(poses));
    b.Entendre({"social\tmarqueur_retire\tm=2", "mission\tetape\tetape=1 genre=\"trajet\" texte=\"b\" x=900 y=200 z=10 rayon=3"});
    CHECK(afficher ? poses.size() == 1 && poses.begin()->second[1] == PackXY(900, 200) : ReperesInactifs(poses));
    for (int k = 0; k < 20; ++k) b.Entendre({"social\tmarqueur\tm=" + std::to_string(30 + k) + " qui=\"id-hote\" x=" + std::to_string(1000 + 10 * k) + " y=0 z=0"});
    CHECK(afficher ? poses.size() == hnh_online::reperes::kMax : ReperesInactifs(poses));
    b.Dire("agir\tonline.quitter");
    CHECK(poses.empty());
    const int fini = Count("DOES_BLIP_EXIST");
    b.Attendre(30, 300);
    CHECK(Count("DOES_BLIP_EXIST") == fini);
    if (!afficher) SansAppelAuxReperes();
}

// Les autres joueurs sur la carte : un repere chacun, jamais le mien ; il suit sans etre refait ; parti, muet ou partie quittee : il s'en va.
void JoueursSurLaCarte() {
    Banc b;
    const bool afficher = ReperesAttendus();
    b.Parler(false);
    bool perime = false;
    std::uint64_t dernier = 200;
    std::map<std::uint64_t, std::vector<std::uint64_t>> poses;
    g_faux[H("BLIP_ADD_FOR_COORDS")] = [&](const std::vector<std::uint64_t>& a) { poses[++dernier] = a; return dernier; };
    g_faux[H("SET_BLIP_COORDS")] = [&](const std::vector<std::uint64_t>& a) -> std::uint64_t { return poses.count(a[0]) ? (poses[a[0]][1] = a[1], 1) : (perime=true,0); };
    g_faux[H("DOES_BLIP_EXIST")] = [&](const std::vector<std::uint64_t>& a) -> std::uint64_t { return poses.count(a[0]); };
    g_faux[H("REMOVE_BLIP")] = [&](const std::vector<std::uint64_t>& a) -> std::uint64_t {
        auto& ou = *reinterpret_cast<std::uint64_t*>(static_cast<std::uintptr_t>(a[0]));
        CHECK(poses.erase(ou) == 1);
        ou = 0;
        return 0;
    };
    hnh_online::carte::M() = {};
    hnh_online::Contexte c;
    c.presents = 7;
    for (int p = 0; p < 3; ++p) c.frais[p] = p != 0, c.etat[p].pos[0] = 100.f * p, c.etat[p].pos[1] = 20;
    std::uint32_t t = 1000;
    const auto tour = [&](int n) { while (n--) hnh_online::carte::Tenir(c, t += 50); };
    tour(1);
    CHECK(afficher ? poses.size() == 2 && poses.begin()->second[1] == PackXY(100, 20) && poses.rbegin()->second[1] == PackXY(200, 20) : ReperesInactifs(poses));
    c.etat[1].pos[0] = 140;
    tour(10);
    CHECK(afficher ? poses.size() == 2 && dernier == 202 && poses.begin()->second[1] == PackXY(140, 20) : ReperesInactifs(poses));
    poses.clear();  // un chargement a vide la carte : ils reviennent
    tour(60);
    CHECK(afficher ? poses.size() == 2 && dernier == 204 : ReperesInactifs(poses));
    c.presents = 3;
    tour(10);
    CHECK(afficher ? poses.size() == 1 : ReperesInactifs(poses));
    c.frais[1] = false;
    tour(150);
    CHECK(poses.empty());
    c.frais[1] = true;
    tour(60);
    CHECK(afficher ? poses.size() == 1 : ReperesInactifs(poses));
    poses.clear();
    c.etat[1].pos[0]+=10;
    tour(6);
    CHECK(!perime);
    c.etat[1].pos[0]=std::numeric_limits<float>::quiet_NaN();
    tour(110);
    CHECK(poses.empty());
    c.etat[1].pos[0]=150;
    tour(10);
    CHECK(afficher ? poses.size()==1 : ReperesInactifs(poses));
    hnh_online::carte::Retirer();
    CHECK(poses.empty());
    hnh_online::carte::M().sait = -1;  // les autres essais comptent leurs propres reperes
    if (!afficher) SansAppelAuxReperes();
}

// La bibliotheque sait parler, mais la partie a ete ouverte par un code copie : pas de seance. La page le dit, et rien n'est demande.
void SansSeance() {
    Banc b(false, true, {}, true);
    b.Dire("agir\tonline.creer");
    g_f.phase = HNH_HOTE;
    g_f.presents = 3;
    g_f.lignes = {"entree\tdemande\tid=\"x\" nom=\"X\""};
    b.Image(300);
    CHECK(b.Partie().Active() && !b.Partie().Parle() && b.Partie().SansSeance() && b.La("online.sansseance") && g_f.lignes.size() == 1);
    for (const char* id : {"online.point", "online.dire", "online.pret.oui", "online.passif.oui", "online.proposer.colis", "online.heure.480"}) {
        CHECK(!b.La(id));
        b.Dire(std::string("agir\t") + id);
    }
    CHECK(g_f.demandes.empty());
}

// Rien de ce qui arrive ne grandit sans fin, et ce qui n'a pas de sens est laisse de cote.
void Bornes() {
    using S = hnh_online::Salon;
    S s;
    const auto dit = [&s](const std::string& l) {
        hnh_online::lignes::Ligne x;
        CHECK(hnh_online::lignes::Lire(EnVrai(l), x));
        return s.Recevoir(x, 0);
    };
    for (int k = 0; k < 700; ++k) {
        const std::string n = std::to_string(k), id = "\"id" + n + "\"";
        dit("chat\tdit\tplace=1 texte=" + id);
        dit("entree\tdemande\tid=" + id);
        dit("joueur\tla\tplace=" + n + " id=" + id + " nom=" + id);
        dit("social\tmarqueur\tm=" + n + " qui=" + id + " x=1 y=2 z=3");
        dit("social\tgroupe\tg=" + std::to_string(k + 1) + " qui=" + id);
        dit("social\tentre\tg=1 qui=" + id);
        dit("social\tinvite\tg=1 qui=" + id + " par=" + id);
        dit("monde\tporte\tmodele=9 x=" + n + " y=0 z=0 etat=" + (k % 100 == 99 ? "\"ouverte\"" : "\"fermee\""));
        dit("social\tpret\tqui=" + id + " oui=true");
        dit("social\tpassif\tqui=" + id + " actif=true");
        dit("mod:m" + n + "\tpasse\tetape=1 sur=3 texte=\"a\" x=1 y=1 z=1 rayon=5");
        dit("monde\trecherche\tcible=" + n + " niveau=" + std::to_string(k % 9));
        dit("campagne\tmembre\tjoueur=" + id + " role=\"membre\"");
        dit("campagne\tinvitation\tjoueur=\"i" + n + "\"");
        if (!k) dit("mission\tproposee\tmission=\"m\" partie=\"p\"");
        dit("mission\tfait\taction=" + id + " compte=1 total=3");
    }
    CHECK(s.Pret("id63") && !s.Pret("id64") && !s.Passif("id64") && s.Defis().size() == S::kDefis && s.LaCampagne().membres.size() == S::kAmis && s.LaCampagne().invites.size() == S::kAmis);
    CHECK(s.LaMission().accomplies.size() == S::kActions && s.Recherche(5) == 5 && s.Recherche(8) == 0 && s.Recherche(4000000000u) == s.Recherche(31));
    for (const char* faux : {"mod:x\tpasse\tetape=4 sur=3", "mod:x\tpasse\tetape=1 sur=3000", "mod:x\tautre\tetape=1 sur=3", "monde\theure\tminutes=1440", "monde\theure\tminutes=-1", "monde\tmeteo\ttype=\"beau\"", "campagne\targent\tde=\"commun\" total=1.5"}) dit(faux);
    CHECK(!s.Defis().count("mod:x") && !s.LeMonde().heures && !s.LeMonde().ciels && s.LaCampagne().argent == 0);
    dit("mission\tabandon\ttexte=\"\"");
    CHECK(s.Paroles().size() == S::kParoles && s.Paroles().back().texte == "id699" && s.Entrants().size() == S::kEntrants && s.Points().size() == S::kPoints);
    CHECK(s.Qui(31) && !s.Qui(32) && !s.Qui(4000000000u) && s.Identite(4000000000u) == "id31" && s.LeGroupe(64) && !s.LeGroupe(65) && s.LeGroupe(1)->membres.size() == S::kMembres);
    CHECK(s.Portes().size() == S::kPortes && std::count_if(s.Portes().begin(), s.Portes().end(), [](const auto& p) { return p.second == hnh_online::EtatDePorte::Ouverte; }) == 7);  // une porte ouverte ne s'oublie pas
    const std::uint32_t avant = s.Revision();
    const std::string trop(200, 'i');
    for (const std::string& l : {std::string("inconnu\tchose\ta=1"), std::string("joueur\tla\tplace=-1"), std::string("joueur\tla\tnom=\"x\""), "entree\tdemande\tid=\"" + trop + "\"", std::string("chat\tdit\tplace=1 texte=\"  \""),
                                 std::string("monde\tporte\tmodele=0 x=1 y=1 z=1 etat=\"ouverte\""), std::string("monde\tporte\tmodele=5 x=1 y=1 z=1 etat=\"cassee\""), std::string("monde\tporte\tmodele=5 x=1e300 y=1 z=1 etat=\"ouverte\""),
                                 std::string("monde\tporte\tmodele=5 y=1 z=1 etat=\"ouverte\""), std::string("mission\tetape\tetape=0 texte=\"x\""), std::string("social\tentre\tg=999 qui=\"id1\"")})
        CHECK(dit(l) == S::Quoi::Rien);
    CHECK(s.Revision() == avant && s.Paroles().size() == S::kParoles && s.LaMission().phase == S::Mission::Aucune);
    // un joueur change de place : il n'est qu'a un endroit
    dit("joueur\tla\tplace=0 id=\"id5\" nom=\"Cinq\"");
    CHECK(s.Place("id5") == 0 && !s.Qui(5) && s.Place("") == S::kPlaces && s.Place("personne") == S::kPlaces);
    dit("etat\tneuf");
    CHECK(s.Points().empty() && s.Portes().empty() && !s.LeGroupe(1) && s.Revision() != avant && s.Qui(0) && !s.Paroles().empty());
    CHECK(!s.Pret("id5") && !s.Passif("id5") && s.Defis().empty() && !s.Recherche(5) && s.LaCampagne().membres.empty() && s.LaCampagne().invites.empty());
}

// Une porte : reconnue a sa forme, demandee, et tournee seulement quand le fait revient de l'hote ; remise en place a la fin.
void Portes() {
    namespace po = hnh_online::portes;
    using V = po::V3;
    CHECK(po::RessembleAUnePorte({0, -0.03f, 0}, {0.95f, 0.03f, 2.1f}) && po::RessembleAUnePorte({-0.03f, -1.0f, -1.0f}, {0.03f, 0.0f, 1.1f}));
    for (const auto& [a, b] : std::vector<std::pair<V, V>>{{{-0.5f, -0.03f, 0}, {0.5f, 0.03f, 2.1f}},  // le gond au milieu : un panneau
                                                           {{0, -0.03f, 0}, {0.95f, 0.03f, 1.0f}}, {{0, -0.3f, 0}, {0.95f, 0.3f, 2.1f}}, {{0, -0.03f, 0}, {4.0f, 0.03f, 2.1f}}, {{0, 0, 0}, {0, 0, 0}}, {{0, 0, 0}, {0.95f, 0, 2.1f}},
                                                           {{NAN, 0, 0}, {0.95f, 0.05f, 2.1f}}})
        CHECK(!po::RessembleAUnePorte(a, b));
    CHECK(po::Devant({0, 0, 0}, 0, {0, 1.5f, 1}) > 1.4f && po::Devant({0, 0, 0}, 0, {0, -1.5f, 1}) < 0 && po::Devant({0, 0, 0}, 0, {0, 3, 0}) < 0 && po::Devant({0, 0, 0}, 0, {0, 1, 5}) < 0);
    CHECK(po::Devant({0, 0, 0}, po::kQuart, {-1.5f, 0, 0}) > 1.4f);  // un quart de tour a gauche : je regarde vers les x negatifs

    struct Objet { std::uint64_t modele; V ou; float cap; bool gele; V mini, maxi; };
    static std::map<std::uint64_t, Objet> decor;
    constexpr std::uint64_t kModele = 0x4892BE1F9E76DE37ull;
    decor = {{0x51, {kModele, {-0.5f, 1.5f, 0}, 0, false, {0, -0.03f, 0}, {0.95f, 0.03f, 2.1f}}},   // devant moi
             {0x52, {kModele, {-0.5f, -1.5f, 0}, 0, false, {0, -0.03f, 0}, {0.95f, 0.03f, 2.1f}}},  // derriere
             {0x53, {0x77ull, {0, 1.0f, 0}, 0, false, {-0.3f, -0.3f, 0}, {0.3f, 0.3f, 0.9f}}}};     // une caisse, plus pres
    for (bool hote : {true, false}) {
        Banc b;
        for (const char* n : po::kBesoins) g_bound.insert(H(n));
        for (const auto& [r, o] : decor) g_objets.push_back({r, 1});
        const auto de = [](const std::vector<std::uint64_t>& a) { const auto it = decor.find(a[0]); return it == decor.end() ? nullptr : &it->second; };
        g_faux[H("DOES_ENTITY_EXIST")] = [](const auto&) -> std::uint64_t { return 1; };
        g_faux[H("GET_ENTITY_COORDS")] = [de](const auto& a) -> std::uint64_t { const Objet* o = de(a); g_ret[1] = F(o ? o->ou.z : 0); return o ? PackXY(o->ou.x, o->ou.y) : 0; };
        g_faux[H("GET_ENTITY_HEADING")] = [de](const auto& a) -> std::uint64_t { const Objet* o = de(a); return F(o ? o->cap : 0); };
        g_faux[H("SET_ENTITY_HEADING")] = [de](const auto& a) -> std::uint64_t { if (Objet* o = de(a)) std::memcpy(&o->cap, &a[2], 4); return 0; };
        g_faux[H("FREEZE_ENTITY_POSITION")] = [de](const auto& a) -> std::uint64_t { if (Objet* o = de(a)) o->gele = a[2] != 0; return 0; };
        g_faux[H("GET_ENTITY_MODEL")] = [de](const auto& a) -> std::uint64_t { const Objet* o = de(a); return o ? o->modele : 0; };
        g_faux[H("GET_MODEL_DIMENSIONS")] = [](const auto& a) -> std::uint64_t {
            for (const auto& [r, o] : decor)
                if (o.modele == a[0]) std::memcpy(reinterpret_cast<void*>(a[1]), &o.mini, 12), std::memcpy(reinterpret_cast<void*>(a[2]), &o.maxi, 12);
            return 0;
        };
        b.Parler(hote);
        const std::string cle = "modele=" + std::to_string(po::Plie(kModele)) + " x=-2 y=6 z=0", fait = "monde\tporte\t" + cle + " etat=";
        b.Entendre({fait + "\"ouverte\""});
        b.Attendre(20, 100);
        CHECK(decor[0x51].cap == 0 && !decor[0x51].gele && !b.La("online.porte"));  // coupe par defaut : le fait est su, la porte ne bouge pas
        b.Entendre({fait + "\"fermee\""});
        b.Dire("regler\tonline.portes\t1");
        b.Image(300);
        b.Dire("agir\tonline.porte");
        CHECK(b.Demande() == "monde\tporte\t" + cle + " etat=\"ouverte\"" && decor[0x51].cap == 0);  // demandee ; rien ne bouge avant la reponse
        b.Entendre({fait + "\"ouverte\""});
        b.Attendre(10, 100);
        CHECK(std::fabs(decor[0x51].cap - po::kQuart) < 0.001f && decor[0x51].gele && decor[0x52].cap == 0 && decor[0x53].cap == 0);
        b.Entendre({fait + "\"fermee\""});
        b.Attendre(10, 100);
        CHECK(std::fabs(decor[0x51].cap) < 0.001f && !decor[0x51].gele && po::M().tenues.empty());
        b.Entendre({fait + "\"verrouillee\""});
        b.Attendre(10, 100);
        CHECK(decor[0x51].gele && std::fabs(decor[0x51].cap) < 0.001f);
        g_f.demandes.clear();
        b.Dire("agir\tonline.porte");
        CHECK(hote ? b.Demande() == "monde\tporte\t" + cle + " etat=\"fermee\"" : g_f.demandes.empty() && b.Message().find("verrouillée") != std::string::npos);
        // ouverte de nouveau, puis la partie finit : tout est remis en place
        b.Entendre({fait + "\"ouverte\"", "monde\tporte\tmodele=1 x=4 y=4 z=0 etat=\"ouverte\""});  // la seconde n'existe pas ici
        b.Attendre(10, 100);
        CHECK(std::fabs(decor[0x51].cap - po::kQuart) < 0.001f && po::M().tenues.size() == 1);
        if (!hote) {  // ancienne porte detruite, identifiant repris par un element de decor
            decor[0x51].modele^=1;
            decor[0x51].cap=0.25f;
            decor[0x51].gele=false;
            b.Image(100);
            CHECK(po::M().tenues.empty() && decor[0x51].cap==0.25f && !decor[0x51].gele);
            b.Dire("agir\tonline.quitter");
            CHECK(decor[0x51].cap==0.25f && !decor[0x51].gele);
            continue;
        }
        b.Dire("agir\tonline.quitter");
        CHECK(std::fabs(decor[0x51].cap) < 0.001f && !decor[0x51].gele && po::M().tenues.empty());
    }
    // une fonction manque : la case ne se coche pas, et la page dit laquelle
    Banc b;
    b.Parler(true);
    for (const char* n : po::kBesoins) g_bound.insert(H(n));
    g_bound.erase(H("GET_MODEL_DIMENSIONS"));
    b.Dire("regler\tonline.portes\t1");
    CHECK(b.Message().find("GET_MODEL_DIMENSIONS") != std::string::npos);
    b.Image(300);
    CHECK(b.Valeur("online.portes") == "0" && !b.La("online.porte"));
}

// L'ancienne bibliotheque : rien de tout cela ne se montre, et aucun de ces ordres ne fait quoi que ce soit.
void Ancienne() {
    Banc b;
    b.Dire("agir\tonline.creer");
    g_f.phase = HNH_HOTE;
    g_f.presents = 3;
    g_f.lignes = {"entree\tdemande\tid=\"x\" nom=\"X\""};
    b.Image(300);
    CHECK(b.Partie().Active() && !b.Partie().Parle() && g_f.lignes.size() == 1 && b.Nom("online.joueur.1") == "Joueur 2" && b.Boutons("online.joueur.1").find('|') == std::string::npos);
    for (const char* id : {"online.point", "online.dire", "online.coller", "online.groupe.creer", "online.entrant.1"}) {
        CHECK(!b.La(id));
        b.Dire(std::string("agir\t") + id);
    }
    b.Dire("agir\tonline.sortir.1");
    CHECK(g_f.demandes.empty() && b.lus == 0);
    // et apres une partie qui parle, plus rien ne reste
    Banc c;
    c.Parler(true);
    c.Entendre({"chat\tdit\tplace=1 nom=\"Zoé\" texte=\"Salut\" groupe=false", "social\tmarqueur\tm=1 qui=\"id-ami\" x=1 y=2 z=3"});
    c.Dire("agir\tonline.quitter");
    c.Attendre(30);
    g_f.appels = 0;
    c.Attendre(50, 300);
    CHECK(!c.Partie().Parle() && !c.La("online.parole.0") && c.AEcran().empty() && g_f.appels == 0);
    c.Parler(true);
    CHECK(!c.La("online.parole.0") && !c.La("online.point.m1"));
}

// La partie preparee dans le launcher : elle s'ouvre une seule fois, dans le monde, et la bibliotheque lit l'ordre elle-meme.
void Preparee() {
    fen::Dossier ailleurs;
    ailleurs.Ecrire("ordre.json", "{}");
    for (bool parle : {true, false}) {
        Banc b(false, false, ailleurs.Nom() + "ordre.json", parle);  // sans l'interrupteur : l'ordre suffit, c'est le joueur qui l'a donne
        CHECK(b.Ligne("C", "online") && (parle || b.Message().find("trop ancienne") != std::string::npos));
        b.Attendre(5, 300);
        CHECK(g_f.ordres == (parle ? 1 : 0) && b.Partie().Active() == parle && g_f.charges == 1);
        CHECK(parle || b.Partie().LaPanne() == P::Panne::Ancienne);
        b.Dire("agir\tonline.quitter");
        b.Attendre(20, 300);
        CHECK(!b.Partie().Active() && g_f.ordres == (parle ? 1 : 0));
    }
    Banc b(false, false, ailleurs.Nom() + "absent.json", true);
    b.Attendre(5, 300);
    CHECK(!b.Ligne("C", "online") && g_f.charges == 0 && g_f.ordres == 0);
}

static void ParcoursCreateur() {
#if defined(_WIN32)
    namespace fs=std::filesystem;
    fen::Dossier d;
    const auto variable = [](const wchar_t* nom) {
        std::wstring w(32767, L'\0');
        w.resize(GetEnvironmentVariableW(nom,w.data(),32767));
        return w;
    };
    const auto local=variable(L"LOCALAPPDATA"), cible=variable(L"HNH_CREATEUR_FICHIER");
    const auto perso=d.ou/L"HNH Online codes"/L"ab1234567890ab1234567890ab123456.perso";
    fs::create_directories(perso.parent_path());
    _wputenv_s(L"LOCALAPPDATA",d.ou.c_str());
    _wputenv_s(L"HNH_CREATEUR_FICHIER",perso.c_str());
    {
        enl::Banc b;
        jam::Penderie j;
        b.Dire("ferme");
        b.Parler(true);
        b.Attendre(32,250);
        CHECK(b.Ligne("A","createur") && b.Ligne("C","createur") && b.Ligne("C","online"));
        auto lire=[&]{b.fx.Frame(1200);return b.f.Suite(b.fx.now);};
        CHECK(lire().find("\nA\tcreateur\t1\n")!=std::string::npos);
        CHECK(lire().find("\nA\tcreateur\t1\n")!=std::string::npos);
        b.Dire("ouvre");
        CHECK(!b.Ligne("A","createur"));
        CHECK(b.La("player.god"));
        CHECK(b.La("online.perso.apercu") && b.La("online.perso.trait.2") && b.La("online.amis")==false);
        b.Dire("agir\tonline.perso.fermer"); b.Attendre(8,250); CHECK(!b.La("online.perso.apercu") && b.La("online.perso.ouvrir"));
        b.Dire("agir\tonline.perso.ouvrir");
        CHECK(!b.f.LaPageEnLigne().Regler("online.perso.trait.2",99999.0));
        b.Dire("regler\tonline.perso.trait.2\t1");
        CHECK(b.Valeur("online.perso.trait.2")=="1");
        b.Dire("agir\tonline.perso.apercu"); b.Attendre(12,400);
        CHECK(b.La("online.perso.retablir") && !fs::exists(perso) && j.Element(jam::M("hair"))==jam::kRideau);
        b.Dire("agir\tonline.perso.enregistrer"); b.Attendre(3,250);
        CHECK(fs::exists(perso) && b.La("online.perso.ouvrir"));
        CHECK(trainer::hnh::LireStyleSession(hnh_online::CodeLocal::LirePetit(perso.wstring(),1024))[2]==jam::kRideau);
        b.Dire("agir\tonline.perso.ouvrir");
        b.Dire("agir\tonline.perso.retablir"); b.Attendre(8,600);
        CHECK(j.Comme() && !b.La("online.perso.retablir"));
    }
    {
        enl::Banc b;
        jam::Penderie j;
        b.Parler(false); b.Attendre(40,250);
        CHECK(j.Element(jam::M("hair"))==jam::kRideau && b.La("online.perso.ouvrir"));
        b.Entendre({"droits\tmoi\tmods=false"});
        b.Attendre(8,600);
        CHECK(b.La("online.perso.ouvrir") && !b.La("player.god") && j.Element(jam::M("hair"))==jam::kRideau);
        b.Dire("agir\tonline.quitter"); b.Attendre(12,400);
        CHECK(!b.Ligne("C","createur") && j.Comme());
    }
    fs::remove(perso);
    {
        enl::Banc b;
        jam::Penderie j;
        b.Dire("ferme");
        b.Parler(false,"droits\tmoi\tmods=false"); b.Attendre(36,250);
        CHECK(b.Ligne("A","createur") && b.Ligne("C","createur") && !b.Ligne("C","joueur") && !b.La("player.god"));
        b.Dire("ouvre"); CHECK(!b.Ligne("A","createur") && b.La("online.perso.trait.2"));
        CHECK(!b.f.LaPageEnLigne().Regler("online.perso.trait.0",0));
        CHECK(!b.f.LaPageEnLigne().Regler("online.perso.trait.22",1));
        b.Dire("regler\tonline.perso.trait.2\t1");
        b.Dire("agir\tonline.perso.apercu"); b.Attendre(10,400);
        CHECK(j.Element(jam::M("hair"))==jam::kRideau && !fs::exists(perso));
        b.Dire("agir\tplayer.god");
        CHECK(!b.O("player.god").on && !b.fx.t.Activate("tp.waypoint"));
        b.Dire("agir\tonline.perso.fermer"); b.Attendre(10,400);
        CHECK(j.Comme() && !fs::exists(perso) && !b.Ligne("A","createur"));
        b.Dire("agir\tonline.perso.ouvrir");
        b.Dire("regler\tonline.perso.trait.2\t1");
        b.Dire("agir\tonline.perso.enregistrer"); b.Attendre(10,400);
        CHECK(j.Element(jam::M("hair"))==jam::kRideau && fs::exists(perso) && !b.La("player.god"));
        b.Dire("agir\tonline.quitter"); b.Attendre(12,400);
        CHECK(j.Comme() && !b.Ligne("C","createur"));

    }
    _wputenv_s(L"HNH_CREATEUR_FICHIER",cible.c_str());
    _wputenv_s(L"LOCALAPPDATA",local.c_str());
#endif
}
void SuiviAnonyme() {
    Banc b;
    g_log.clear();
    b.Parler(true);
    b.Attendre(6,1000);
    const auto compte=[] {
        return std::count_if(g_log.begin(),g_log.end(),[](const auto& l){return l.starts_with("hnh_suivi ");});
    };
    CHECK(compte()>=2 && compte()<8);
    const auto avant=compte();
    b.Attendre(50,5); CHECK(compte()==avant);
    b.Attendre(5,1000); CHECK(compte()==avant+1);
    bool trouve=false;
    for (const auto& l:g_log) if (l.starts_with("hnh_suivi ")) {
        CHECK(l.size()<200 && l.find("Ana")==std::string::npos && l.find(g_f.code)==std::string::npos && l.find("id-")==std::string::npos);
        CHECK(l.ends_with("conflits=0 doublons=0 corrections=0"));
        if (l.find("hot=1 nb=2 etat=2 mods=1")!=std::string::npos) trouve=true;
    }
    CHECK(trouve);
    b.Dire("agir\tonline.quitter");
    CHECK(AuJournal("hot=0 nb=0 etat=0 mods=0"));
    const auto fin=compte();
    b.Attendre(12,1000); CHECK(compte()==fin);
}

// Un ami venu avec une version d'avant garde ses propres passants : c'est dit une fois, avec le remede, et sa ligne le rappelle tant qu'il est la.
void AutresVersions() {
    const bool partage = hnh_online::NiveauMonde() > 0;  // coupe ici (HNH_MONDE_PARTAGE=0) : chacun a ses passants de toute facon, rien a dire
    constexpr std::uint32_t kDit = 1u << 31, kLuiAussi = 1u << 17, kLHote = 1u << 16;
    const auto dits = [] { return std::count_if(g_log.begin(), g_log.end(), [](const std::string& l) { return l.find("les mêmes passants") != std::string::npos; }); };
    const auto rappel = [](const Banc& b, const char* id) { return b.Aide(id).starts_with("Pas les mêmes passants que toi"); };
    const auto entendu = [](Banc& b) {  // a l'ecran, fenetre fermee : plusieurs avis peuvent se suivre
        for (int k = 0; k < 40; ++k, b.Image(500)) if (b.AEcran().find("ne voit pas les mêmes passants que toi : il lui faut la même version du launcher HNH.") != std::string::npos) return true;
        return false;
    };
    {
        Banc b;
        g_f.aLesFreins = true;
        b.Parler(true);
        g_log.clear();
        g_f.freins = kDit;
        b.Attendre(30, 1000);
        CHECK(!dits() && !rappel(b, "online.joueur.1"));  // il charge : rien n'est sur
        g_f.frais[1] = true;
        b.Attendre(19, 1000);
        CHECK(!dits());
        b.Attendre(90, 1000);
        CHECK(rappel(b, "online.joueur.1") == partage && !rappel(b, "online.joueur.0"));
        g_f.freins = kDit | kLuiAussi;  // il revient avec la bonne : plus rien a dire
        b.Image(300);
        CHECK(!rappel(b, "online.joueur.1"));
    }
    for (const auto& [hote, freins, attendu] : {std::tuple{true, kDit, true}, {true, kDit | kLuiAussi, false}, {true, 0u, false}, {false, kDit, true}, {false, kDit | kLHote, false}}) {
        Banc b;
        g_f.aLesFreins = true;
        b.Parler(hote);
        b.Dire("ferme");
        g_f.freins = freins;
        g_f.frais[hote ? 1 : 0] = true;
        b.Attendre(22, 1000);
        CHECK(entendu(b) == (attendu && partage));
        b.Attendre(60, 1000);
        CHECK(!entendu(b));  // une seule fois
    }
}

void LotsCreateur() {
    trainer::hnh::LotCreateur lot;
    std::vector<std::pair<std::uint32_t,std::string>> liste;
    lot.Construire(liste,0,8); CHECK(!lot.nombre);
    for (std::uint32_t i=0;i<=4096u;++i) liste.emplace_back(i,std::to_string(i));
    lot.Construire(liste,4096u,0); CHECK(lot.choix==4096u && lot.fin==liste.size() && !lot.Epingler());
    lot.Construire(liste,4096u,1); CHECK(lot.Epingler() && lot.debut==1 && lot.fin==1025);
    std::size_t suivant=1;
    for (auto i=std::size_t(1);i<=lot.nombre;++i) {
        lot.Construire(liste,18,i);
        CHECK(lot.fin>lot.debut && lot.fin-lot.debut<=lot.kParPage && lot.debut==suivant);
        suivant=lot.fin;
    }
    CHECK(suivant==liste.size());
    lot.Construire(liste,9999,9999); CHECK(!lot.choix && !lot.numero);
}

void DroitsALaReleve() {
    {
        Banc h;
        h.Dire("agir\tplayer.god");
        h.Parler(true);
        CHECK(h.La("player.god") && h.O("player.god").on);
        g_f.phase=HNH_REJOINT;
        h.Dire("agir\tplayer.superjump");
        CHECK(!h.O("player.god").on && !h.O("player.superjump").on && !h.La("player.god"));
        g_f.phase=HNH_HOTE;
        h.Image(300);
        CHECK(!h.La("player.god"));
        h.Entendre({"droits\tmoi\tmods=true"}); CHECK(h.La("player.god") && !h.O("player.god").on);
    }
    Banc b;
    b.Parler(false,"droits\tmoi\tmods=true");  // même un ancien service accordant un droit d'invité ne suffit pas
    CHECK(!b.La("player.god") && !b.La("tp.waypoint") && b.La("online.quitter"));
    b.Dire("agir\tplayer.god");
    CHECK(!b.O("player.god").on && !b.fx.t.Set("player.god",true));
    g_f.phase=HNH_HOTE;
    g_f.place=0;
    b.Image(300);
    CHECK(!b.La("player.god"));  // la permission reçue comme invité ne prend jamais effet
    b.Entendre({"droits\tmoi\tmods=true"});
    CHECK(b.La("player.god") && !b.O("player.god").on);
    b.Dire("agir\tplayer.god");
    CHECK(b.O("player.god").on);
    g_f.phase=HNH_DEDANS; g_f.place=1;
    b.Dire("agir\tplayer.superjump"); // avant même la mise à jour visuelle
    CHECK(!b.O("player.god").on && !b.O("player.superjump").on && !b.La("player.god"));
    b.Entendre({"droits\tmoi\tmods=true"});
    CHECK(!b.La("player.god"));
    g_f.phase=HNH_HOTE;
    b.Entendre({"droits\tmoi\tmods=true"});
    CHECK(!b.La("player.god"));  // toujours à la place de l'invité
    g_f.place=0; b.Image(300); CHECK(!b.La("player.god"));
    b.Entendre({"droits\tmoi\tmods=true"});
    b.Dire("agir\tplayer.god"); CHECK(b.O("player.god").on);
    b.Entendre({"droits\tmoi\tmods=false"});
    CHECK(!b.O("player.god").on && !b.La("player.god") && b.La("online.copier"));
    b.Dire("agir\tonline.quitter");
    b.Attendre(5,300); CHECK(b.La("player.god") && !b.O("player.god").on);
}

#include "hnh_online_pouvoirs_tests.hpp"

void Tout() {
    Pouvoirs();
    SuiviAnonyme();
    AutresVersions();
    LotsCreateur();
    DroitsALaReleve();
    ParcoursCreateur();
    Coupee();
    Solo();
    Pannes();
    Heberger();
    Rejoindre();
    Charger();
    Cadence();
    CodeEtSuivi();
    Recoder();
    Manquante();
    Blesser();
    Clavier();
    Refus();
    Textes();
    Frapper();
    Accueillir();
    Droits();
    RevenirALaPorte();
    Reconnaitre();
    Exclure();
    Succeder();
    Passer();
    Attendre();
    Bavarder();
    Montrer();
    Grouper();
    Missionner();
    Jouer();
    Defier();
    Appliquer();
    Reglementer();
    Partager();
    Reperer();
    JoueursSurLaCarte();
    SansSeance();
    Bornes();
    Portes();
    Ancienne();
    Preparee();
    std::printf("en ligne : entree, faux ami, exclusion, main passee, hote disparu, absents, chat, points, groupe, mission, actions, scene, mort, defi, etoiles, heure, ciel, passif, campagne, reperes, portes, sans seance, ancienne bibliotheque, partie preparee\n");
}

}  // namespace enl
