// HNH : « Mes armes », l'inventaire a la GTA (samples/trainer/hnh_armes.hpp), sans le jeu. Inclus par trainer_tests.cpp, dont il prend le
// jeu imite et le banc de la fenetre.
#pragma once

namespace arm {

using trainer::hnh::Arsenal;
namespace cases = trainer::hnh::armes;
using V = std::vector<std::uint64_t>;

constexpr std::uint32_t kK17 = 0x5875B5DCu, kEs9 = 0x362C337Eu, k556 = 0x298D4E30u, kKz59 = 0x5DD5E66Du, kHind = 0x01B42DD9u, kMoreland = 0xF238661Cu, kVf5 = 0x9B877501u,
                        kGrenade = 0xC24E18BFu, kMachette = 0xED6E6008u, kDrx = 0x9FCAD864u;
constexpr std::uint32_t kBallesFusil = 0x0D05319Fu, kBallesPistolet = 0x743D4F54u, kPoings = 0xA2719263u;
constexpr int kDos = 9, kHanche = 2, kJambe = 4, kCeinture = 6;
// Ce que le menu dit apres avoir rempli la liste : ou aller, et la touche d'usine.
const std::string kSortir = " Pour en sortir une : page Armes, « Prendre » ; ou menu fermé, touche T.", kDraw = " To draw one: Weapons page, \"Take\"; or, menu closed, key T.";

// Un sac comme celui du jeu : une seule grosse arme, un pistolet, une arme de corps a corps et une grenade ; ce qui ne tient pas est « envoye »,
// et n'arrive jamais. L'arme en main est a l'emplacement 0, les autres a leur place sur le corps.
struct Armurerie : FauxSac {
    std::vector<std::uint32_t> sac2;                  // ce que le jeu garde
    std::uint32_t enMain = kPoings;
    std::map<std::uint32_t, std::int32_t> balles{{kBallesFusil, 120}, {kBallesPistolet, 45}};
    std::map<int, bool> visible;                      // par emplacement
    std::vector<std::pair<std::uint32_t, std::uint32_t>> arrivent;  // l'arme, dans combien d'images
    std::uint32_t retard = 3;                         // en images
    std::vector<std::pair<std::uint32_t, std::uint32_t>> partent;   // les retraits, quand le jeu tarde a les faire
    std::uint32_t retardRetrait = 0;                  // en images ; 0 : dans l'appel meme
    int grosses = 1;
    bool guid = true, retire = true, sort = true, perdBalles = false;
    std::function<bool(std::uint32_t)> tient;         // un jeu dont le sac s'agrandit : l'arme qui arrive y tient-elle (struct Grand)
    static int Place(std::uint32_t cle) { const auto* a = cases::Cherche(cle); return a ? cases::Place(a->laCase) : -1; }
    static int Emplacement(std::uint32_t cle) { return Place(cle) == 0 ? kJambe : Place(cle) == 1 ? kHanche : Place(cle) == 2 ? kCeinture : kDos; }
    bool A(std::uint32_t cle) const { return std::find(sac2.begin(), sac2.end(), cle) != sac2.end(); }
    int Combien(int ou) const { return static_cast<int>(std::count_if(sac2.begin(), sac2.end(), [ou](std::uint32_t c) { return Place(c) == ou; })); }
    void Image() {
        for (auto& a : arrivent)
            if (a.second && !--a.second && !A(a.first) && (tient ? tient(a.first) : Combien(Place(a.first)) < (Place(a.first) == 3 ? grosses : 1))) sac2.push_back(a.first);
        std::erase_if(arrivent, [](const auto& a) { return !a.second; });
        for (auto& a : partent)
            if (!--a.second) {
                std::erase(sac2, a.first);
                if (enMain == a.first) enMain = kPoings;
            }
        std::erase_if(partent, [](const auto& a) { return !a.second; });
    }
    std::uint32_t Portee(int ou) const {
        if (!ou) return enMain;
        for (const std::uint32_t c : sac2) if (c != enMain && Emplacement(c) == ou) return c;
        return 0;
    }
    Armurerie() {
        const auto u = [](std::uint64_t v) { return static_cast<std::uint32_t>(v); };
        g_results[H("VI_GET_PLAYER_CHARACTER_HASH")] = {trainer::hnh::kJason};
        g_results[H("IS_GAMEPLAY_CAM_RENDERING")] = {1};
        g_faux[H("HNH_GIVE_ITEM")] = [=, this](const V& a) {
            CHECK(a[4] == 1);
            if (don == 1) arrivent.emplace_back(u(a[2]), retard);
            return Rend(don);
        };
        g_faux[H("HAS_PED_GOT_WEAPON")] = [=, this](const V& a) { return std::uint64_t{A(u(a[2])) ? 1u : 0u}; };
        g_faux[H("GET_CURRENT_PED_WEAPON")] = [=, this](const V& a) {
            const std::uint32_t h = Portee(static_cast<int>(a[3]));
            std::memcpy(reinterpret_cast<void*>(static_cast<std::uintptr_t>(a[2])), &h, 4);  // le jeu n'ecrit que quatre octets
            return std::uint64_t{h ? 1u : 0u};
        };
        g_faux[H("SET_CURRENT_PED_WEAPON")] = [=, this](const V& a) { if (sort && A(u(a[2]))) enMain = u(a[2]); return std::uint64_t{0}; };
        g_faux[H("_HIDE_PED_WEAPONS")] = [this](const V&) { enMain = kPoings; return std::uint64_t{0}; };
        g_faux[H("GET_PED_WEAPON_GUID_AT_ATTACH_POINT")] = [=, this](const V& a) {  // le numero dans le deuxieme argument, comme le vrai
            const std::uint32_t h = guid ? Portee(static_cast<int>(a[3])) : 0;
            const std::uint64_t g[4] = {h, 0x1122334455667788ull, 3, 4};
            if (h) std::memcpy(reinterpret_cast<void*>(static_cast<std::uintptr_t>(a[2])), g, sizeof(g));
            return std::uint64_t{h ? 1u : 0u};
        };
        g_faux[H("INVENTORY_GET_GUID_FROM_ITEMID")] = [=, this](const V& a) {
            CHECK(a[0] == 77 && a[1] && a[4] && (a[3] == 0xA1212100u || a[3] == 0));
            if (!guid || !A(u(a[2]))) return std::uint64_t{0};
            const std::uint64_t g[4] = {a[2], 0x1122334455667788ull, 3, 4};
            std::memcpy(reinterpret_cast<void*>(static_cast<std::uintptr_t>(a[4])), g, sizeof(g));
            return std::uint64_t{1};
        };
        g_faux[H("_REMOVE_WEAPON_FROM_PED_BY_GUID")] = [=, this](const V& a) {
            std::uint64_t g[2];
            std::memcpy(g, reinterpret_cast<const void*>(static_cast<std::uintptr_t>(a[2])), sizeof(g));
            CHECK(g[1] == 0x1122334455667788ull && A(u(g[0])) && a[3] == cases::kRaison);
            if (!retire) return std::uint64_t{0};
            if (retardRetrait) {
                partent.emplace_back(u(g[0]), retardRetrait);
                return std::uint64_t{5};
            }
            std::erase(sac2, u(g[0]));
            if (enMain == u(g[0])) enMain = kPoings;
            if (perdBalles) for (auto& [sorte, n] : balles) n = n / 2;
            return std::uint64_t{5};
        };
        g_faux[H("_SET_PED_WEAPON_ATTACH_POINT_VISIBILITY")] = [this](const V& a) {
            CHECK(a[2] >= 2 && a[2] < 18);  // jamais les mains
            visible[static_cast<int>(a[2])] = a[3] != 0;
            return std::uint64_t{0};
        };
        g_faux[H("GET_PED_AMMO_TYPE_FROM_WEAPON")] = [=](const V& a) {
            const auto* x = cases::Cherche(u(a[2]));
            return std::uint64_t{!x || x->laCase == cases::kCorps ? 0u : x->laCase == cases::kPistolets ? kBallesPistolet : kBallesFusil};
        };
        g_faux[H("GET_PED_AMMO_BY_TYPE")] = [=, this](const V& a) { const auto it = balles.find(u(a[2])); return Rend(it == balles.end() ? 0 : it->second); };
        g_faux[H("SET_PED_AMMO_BY_TYPE")] = [=, this](const V& a) {
            std::int32_t& n = balles[u(a[2])];
            n = std::max(n, std::min(250, static_cast<std::int32_t>(a[3])));  // monte seulement, et s'arrete au maximum
            return std::uint64_t{0};
        };
    }
    bool Cachee(int ou) const { const auto it = visible.find(ou); return it != visible.end() && !it->second; }
};

struct Partie {
    fen::Banc b;
    Armurerie j;
    std::set<int> touches;
    bool devant = true;
    explicit Partie(bool allume = true, bool anglais = false) : b(true, anglais) {
        b.fx.t.SetArmesFile(Fichier());
        b.fx.t.SetClavier([this](int vk) { return touches.count(vk) != 0; }, [this] { return devant; });
        j.sac2 = {k556, kK17, kMachette};
        j.enMain = k556;
        if (allume) Allumer();
    }
    std::string Fichier() const { return b.dossier.Nom() + "hnh_armes.txt"; }
    trainer::Trainer& T() { return b.fx.t; }
    const Arsenal& M() { return b.fx.t.MesArmes(); }
    void Images(int n, std::uint32_t ms = 16) {
        for (int k = 0; k < n; ++k) {
            j.Image();
            b.Image(ms);
        }
    }
    void Allumer() {
        b.Dire("regler\tarme.gta\t1");
        Images(20);
    }
    void Appuyer(int vk) {
        touches.insert(vk);
        Images(1);
        touches.erase(vk);
        Images(1);
    }
    void Finir() { for (int k = 0; k < 1500 && (k < 12 || M().EnCours() || M().Ici()->voulue); ++k) Images(1); }
    bool Tient(std::uint32_t cle) const { return j.enMain == cle && j.A(cle); }
    std::string Rappel() { return T().Rappel(); }
    int Rang(const char* id, const std::string& nom) {
        const auto& o = T().Find(id)->options;
        for (std::size_t k = 0; k < o.size(); ++k) if (o[k].rfind(nom, 0) == 0) return static_cast<int>(k);
        return -1;
    }
};

// Chaque arme du catalogue a sa case, comme la roue de GTA V ; aucun outil n'y est pris pour une arme.
void LesCases() {
    int n[cases::kCases] = {};
    for (const auto& a : cases::Toutes()) ++n[a.laCase];
    const int voulu[cases::kCases] = {29, 14, 8, 11, 11, 5, 7, 4, 0};
    for (int c = 0; c < cases::kCases; ++c) CHECK(n[c] == voulu[c]);
    int armes = 0;
    for (const auto& e : trainer::hnh::kCatalogue)
        if (e.rang == trainer::hnh::Rang::kArmes) { ++armes; CHECK(cases::Cherche(e.cle)); }
    CHECK(armes == 87 && cases::Toutes().size() == 89 && !cases::Cherche(0xA120AF7Bu) && !cases::Cherche(0xA6023444u) && !cases::Cherche(0xD17E2826u));
    CHECK(cases::Cherche(0xF591E1D5u)->laCase == cases::kPistolets && cases::Cherche(0xD39BACD9u)->laCase == cases::kCorps);
    std::set<int> vk;
    for (const auto& t : cases::kTouches) CHECK(vk.insert(t.vk).second && t.fr[0] && t.en[0]);
}

// Eteint : pas un appel au jeu, et les lignes d'avant font comme avant.
void Eteint() {
    Partie p(false);
    for (const char* n : {"GET_CURRENT_PED_WEAPON", "HNH_GIVE_ITEM", "HAS_PED_GOT_WEAPON", "HNH_MONEY_POCKETS"}) {
        const int avant = Count(n);
        p.Appuyer('T');
        p.Images(80, 100);
        CHECK(Count(n) == avant);
    }
    CHECK(p.T().Activate("weapon.giveall") && Count("HNH_GIVE_ITEM") == 87 && !p.M().Actif());
    p.b.Dire("agir\tarme.toutcase");
    CHECK(p.b.Message() == "Allume d'abord « Inventaire à la GTA », juste au-dessus.");
}

// Allume : ce qu'il porte entre dans la liste, range par case ; rien ne quitte le sac.
void Allume() {
    {  // allume, son sac pas encore lu : une ligne le dit
        Partie q(false);
        q.b.Dire("regler\tarme.gta\t1");
        q.b.Dire("agir\tarme.toutcase");
        CHECK(q.b.Message() == "Tes armes ne sont pas encore lues : recommence dans un instant.");
    }
    Partie p;
    CHECK(p.M().Actif() && p.M().Ici() && p.M().Ici()->armes.size() == 3 && Count("HNH_GIVE_ITEM") == 0 && Count("_REMOVE_WEAPON_FROM_PED_BY_GUID") == 0);
    CHECK(AuJournal("armes : dans le sac de") && AuJournal(": 3 armes, 3 de plus dans la liste, 3 en tout"));
    CHECK(p.T().Find("arme.case")->i == cases::kFusils && p.T().Find("arme.case")->options[3] == "Fusils (1)" && p.T().Find("arme.case")->options.size() == 8);
    CHECK(p.T().Find("arme.choix")->options == std::vector<std::string>{"Fusil d'assaut Duke 556 (choisie)"});
    p.b.Dire("regler\tarme.case\t7");
    CHECK(p.T().Find("arme.choix")->options == std::vector<std::string>{"(rien dans cette case)"} && Count("SET_CURRENT_PED_WEAPON") == 0);
    // une arme achetee ou ramassee entre d'elle-meme dans la liste
    p.j.sac2.push_back(kGrenade);
    p.Images(30, 320);
    CHECK(p.M().Possede(kGrenade) && AuJournal("trouvee dans le sac : Grenade à main (C24E18BF)"));
    // une arme de la liste, puis achetee dans le jeu : elle est a lui ; donnee par le menu : non
    p.b.Dire("regler\tarme.case\t1");
    p.b.Dire("agir\tarme.toutcase");
    const auto sienne = [&](std::uint32_t cle) {
        for (const auto& a : p.M().Ici()->armes) if (a.cle == cle) return a.origine ? 1 : a.donnee ? 2 : 0;
        return -1;
    };
    CHECK(sienne(kDrx) == 0);
    p.j.sac2.push_back(kDrx);
    p.Images(30, 320);
    CHECK(sienne(kDrx) == 1 && sienne(kK17) == 1);
}

// Le coeur : une grosse arme de plus que le jeu n'en accepte. La liste est ecrite, l'ancienne part, la nouvelle vient en main, les balles restent.
void Changer() {
    Partie p;
    p.j.perdBalles = true;
    p.b.Dire("regler\tarme.case\t3");
    p.b.Dire("agir\tarme.toutcase");
    CHECK(p.b.Message() == "Fusils, Jason et Lucia : 11 armes chacun." + kSortir && Count("HNH_GIVE_ITEM") == 0);
    CHECK(p.T().Find("arme.choix")->options.size() == 11);
    const int rang = p.Rang("arme.choix", "Fusil d'assaut Kozlov KZ-59");
    p.b.Dire("regler\tarme.choix\t" + std::to_string(rang));  // la choisir dans la liste ne suffit pas : « Prendre »
    p.Finir();
    CHECK(p.Tient(k556) && Count("HNH_GIVE_ITEM") == 0);
    bool ecritAvant = false;
    const auto retirer = g_faux[H("_REMOVE_WEAPON_FROM_PED_BY_GUID")];
    g_faux[H("_REMOVE_WEAPON_FROM_PED_BY_GUID")] = [&, retirer](const V& a) {
        const std::string f = p.b.dossier.Texte("hnh_armes.txt");
        ecritAvant = f.find("298D4E30 1 0") != std::string::npos && f.find("5DD5E66D 0 1") != std::string::npos && f.find("0D05319F 120") != std::string::npos;
        return retirer(a);
    };
    p.b.Dire("agir\tarme.choix");
    CHECK(p.b.Message() == "Fusils 2/11 : Fusil d'assaut Kozlov KZ-59, 120 balles.");
    p.Finir();
    CHECK(p.Tient(kKz59) && !p.j.A(k556) && p.M().Possede(k556) && ecritAvant);
    CHECK(p.j.balles[kBallesFusil] == 120 && p.j.balles[kBallesPistolet] == 45);
    CHECK(AuJournal("plus de place, retiree : Fusil d'assaut Duke 556 (298D4E30), a l'emplacement 0, reponse 5") && AuJournal("munitions remises apres le changement :"));
    CHECK(AuJournal("en main en ") && Count("_REMOVE_WEAPON_FROM_PED_BY_GUID") == 1 && Count("HNH_GIVE_ITEM") == 2);
    // le pistolet et la machette n'ont pas bouge ; l'arme choisie seule se voit
    CHECK(p.j.A(kK17) && p.j.A(kMachette));
    p.Images(30, 100);
    CHECK(p.j.Cachee(kHanche) && p.j.Cachee(kJambe) && !p.j.Cachee(kDos));
    // une arme que le jeu a deja vient sans rien donner ni retirer
    p.b.Dire("regler\tarme.case\t1");
    p.b.Dire("agir\tarme.choix");
    p.Finir();
    CHECK(p.Tient(kK17) && Count("HNH_GIVE_ITEM") == 2 && Count("_REMOVE_WEAPON_FROM_PED_BY_GUID") == 1);
    p.Images(30, 100);
    CHECK(p.j.Cachee(kDos) && !p.j.Cachee(kHanche));
    p.b.Dire("agir\tarme.ranger");
    CHECK(p.b.Message() == "Arme rangée." && p.j.enMain == kPoings && p.j.A(kK17));
    // remplir : au maximum du jeu, une fois par sorte
    p.b.Dire("agir\tarme.munitions");
    CHECK(p.j.balles[kBallesPistolet] == 250 && p.b.Message() == "Pistolets : munitions au maximum du jeu. Lucia : dès que tu la joues.");
}

// Les touches, menu ferme : suivante, precedente, case suivante, chiffres ; dix appuis d'un coup ne font qu'une demande.
void Touches() {
    Partie p;
    p.b.Dire("agir\tarme.toutcase");  // les fusils
    p.b.Dire("ferme");
    p.T().SetMenuOuvert(false);
    p.Appuyer('T');
    CHECK(p.Rappel() == "Fusils 2/11 : Fusil d'assaut Kozlov KZ-59, 120 balles.");
    p.Finir();
    CHECK(p.Tient(kKz59));
    p.Appuyer('Y');
    p.Finir();
    CHECK(p.Tient(k556) && p.Rappel() == "Fusils 1/11 : Fusil d'assaut Duke 556, 120 balles.");
    const int dons = Count("HNH_GIVE_ITEM");
    for (int k = 0; k < 10; ++k) p.Appuyer('T');
    CHECK(Count("HNH_GIVE_ITEM") == dons);
    p.Finir();
    CHECK(p.j.enMain == 0xCF339C0Du && p.M().Ici()->armes.size() == 13 && p.j.balles[kBallesFusil] == 120);
    CHECK(Count("HNH_GIVE_ITEM") == dons + 1);  // le jeu a deja dit « plein » : la place se fait d'abord, puis elle vient du premier coup
    // la case d'apres qui a quelque chose : corps a corps, puis pistolets
    p.Appuyer('B');
    p.Finir();
    CHECK(p.Tient(kMachette));
    p.Appuyer('B');
    p.Finir();
    CHECK(p.Tient(kK17));
    p.Appuyer('4');  // les fusils : l'arme choisie de la case revient
    p.Finir();
    CHECK(p.j.enMain == 0xCF339C0Du);
    p.Appuyer('4');  // encore : la suivante
    p.Finir();
    CHECK(p.Tient(k556));
    p.Appuyer('8');
    CHECK(p.Rappel() == "À lancer : rien dans cette case.");
    // une touche tenue ne compte qu'une fois
    p.touches.insert('T');
    p.Images(200);
    p.touches.clear();
    p.Finir();
    CHECK(p.Tient(kKz59));
    // il a change par la roue du jeu : la suivante part de la
    p.j.enMain = kK17;
    p.Images(40, 100);
    CHECK(p.M().Ici()->laCase == cases::kPistolets);
    // le rappel s'efface ; la ligne « Ranger mes armes » lui aurait repris l'arme
    CHECK(p.Rappel().empty());
    p.T().Set("weapon.hide", true);
    p.Appuyer('4');
    p.Finir();
    CHECK(p.Tient(kKz59) && !p.T().Find("weapon.hide")->on);
}

// Il change d'avis pendant que l'arme demandee tarde : elle est laissee, rien n'est retire pour elle, et l'arme en main ne bouge pas.
void ChangeDAvis() {
    Partie p;
    p.b.Dire("agir\tarme.toutcase");
    p.T().SetMenuOuvert(false);
    p.j.retard = 60;
    p.j.grosses = 9;
    p.Appuyer('T');
    p.Images(15);
    p.Appuyer('Y');
    p.Finir();
    CHECK(p.Tient(k556) && AuJournal("laissee, une autre est voulue : Fusil d'assaut Kozlov KZ-59 (5DD5E66D)"));
    p.Images(100);
    CHECK(p.Tient(k556) && p.j.A(kKz59) && Count("_REMOVE_WEAPON_FROM_PED_BY_GUID") == 0);  // arrivee apres : elle attend dans le sac
    p.Appuyer('T');
    p.Finir();
    CHECK(p.Tient(kKz59) && Count("HNH_GIVE_ITEM") == 1);
}

// Rien ne part : menu ouvert, autre fenetre devant, Alt, scene, mort, arrestation, sac de mission.
void Empeche() {
    Partie p;
    p.b.Dire("agir\tarme.toutcase");
    p.T().SetMenuOuvert(false);
    const auto rien = [&](const char* quoi) {
        const std::uint32_t avant = p.M().Ici()->choisie[cases::kFusils];
        p.Appuyer('T');
        p.Images(20);
        const bool bon = p.M().Ici()->choisie[cases::kFusils] == avant && Count("HNH_GIVE_ITEM") == 0;
        if (!bon) std::printf("  touche prise : %s\n", quoi);
        CHECK(bon);
    };
    p.T().SetMenuOuvert(true);
    rien("menu ouvert");
    p.T().SetMenuOuvert(false);
    p.devant = false;
    rien("autre fenetre devant");
    p.devant = true;
    p.touches.insert(0x12);
    rien("Alt");
    p.touches.clear();
    for (const char* n : {"GET_IS_LOADING_SCREEN_ACTIVE", "IS_SCREEN_FADED_OUT", "IS_PED_DEAD_OR_DYING", "IS_PED_BEING_ARRESTED", "IS_PED_CUFFED"}) {
        g_results[H(n)] = {1};
        rien(n);
        g_results.erase(H(n));
        p.Images(80);
    }
    g_results[H("IS_GAMEPLAY_CAM_RENDERING")] = {0};
    rien("cinematique");
    g_results[H("IS_GAMEPLAY_CAM_RENDERING")] = {1};
    p.j.numero = 0xC0000006u;
    rien("sac de mission");
    CHECK(p.Rappel() == "Cette mission impose ses armes, ce n'est pas le moment : recommence quand elle est finie.");
    p.j.numero = 0xC0000001u;
    p.Images(80);
    p.Appuyer('T');
    p.Finir();
    CHECK(p.Tient(kKz59));  // et tout repart
}

// Le jeu refuse, n'envoie pas, garde l'autre, ou ne la trouve pas : c'est dit, et rien n'est perdu.
void Refus() {
    {
        Partie p;
        p.b.Dire("agir\tarme.toutcase");
        p.T().SetMenuOuvert(false);
        p.j.don = 0;
        p.Appuyer('T');
        p.Finir();
        CHECK(p.Tient(k556) && p.Rappel() == "Fusil d'assaut Kozlov KZ-59 : le jeu l'a refusée." && AuJournal("refuse (0)"));
        CHECK(p.M().Ici()->choisie[cases::kFusils] == k556);
    }
    {
        Partie p;  // un numero introuvable : rien n'est retire
        p.b.Dire("agir\tarme.toutcase");
        p.T().SetMenuOuvert(false);
        p.j.guid = false;
        p.Appuyer('T');
        p.Finir();
        CHECK(p.Tient(k556) && p.Rappel() == "Fusil d'assaut Kozlov KZ-59 : le jeu n'a plus de place pour elle." && AuJournal("numero introuvable dans le sac"));
    }
    {
        Partie p;  // le jeu garde l'autre arme
        p.b.Dire("agir\tarme.toutcase");
        p.T().SetMenuOuvert(false);
        p.j.retire = false;
        p.Appuyer('T');
        p.Finir();
        CHECK(p.Tient(k556) && p.Rappel() == "Fusil d'assaut Kozlov KZ-59 : le jeu n'a pas voulu ranger l'autre arme." && AuJournal("le jeu garde Fusil d'assaut Duke 556"));
    }
    {
        Partie p;  // retiree, puis la nouvelle n'est plus jamais acceptee : l'ancienne revient en main
        p.b.Dire("agir\tarme.toutcase");
        p.T().SetMenuOuvert(false);
        const auto donner = g_faux[H("HNH_GIVE_ITEM")];
        g_faux[H("HNH_GIVE_ITEM")] = [donner](const V& a) { return a[2] == kKz59 ? 1 : donner(a); };
        p.Appuyer('T');
        p.Finir();
        CHECK(p.Tient(k556) && p.j.balles[kBallesFusil] == 120 && p.M().Ici()->choisie[cases::kFusils] == k556);
        CHECK(AuJournal("echec apres ") && p.M().Possede(kKz59));
    }
    {
        Partie p;  // pas envoye : rien n'est retire pour elle, et la touche passe a la suivante
        p.b.Dire("agir\tarme.toutcase");
        p.T().SetMenuOuvert(false);
        const auto donner = g_faux[H("HNH_GIVE_ITEM")];
        g_faux[H("HNH_GIVE_ITEM")] = [donner](const V& a) { return a[2] == kKz59 ? static_cast<std::uint64_t>(-1) : donner(a); };
        p.Appuyer('T');
        p.Finir();
        CHECK(p.Tient(k556) && Count("_REMOVE_WEAPON_FROM_PED_BY_GUID") == 0 && AuJournal("pas envoye (-1)"));
        CHECK(p.Rappel() == "Fusil d'assaut Kozlov KZ-59 : le jeu ne l'a pas donnée.");
        p.Appuyer('T');
        p.Finir();
        const std::uint32_t apres = p.M().Ici()->choisie[cases::kFusils];
        CHECK(p.Tient(apres) && apres != k556 && apres != kKz59);
        const int dons = Count("HNH_GIVE_ITEM");  // choisie dans la liste, elle est quand meme redemandee
        p.T().SetMenuOuvert(true);  // le changement vient de finir, la liste se refait : la ligne designee le reste
        p.b.Dire("regler\tarme.choix\t1");
        p.b.Dire("agir\tarme.choix");
        p.Finir();
        CHECK(Count("HNH_GIVE_ITEM") == dons + 1 && p.Tient(apres));
        CHECK(p.T().Find("arme.choix")->options[2].find("(choisie)") != std::string::npos);
    }
    {
        Partie p;  // dans le sac, mais pas en main : dit
        p.b.Dire("agir\tarme.toutcase");
        p.T().SetMenuOuvert(false);
        p.j.sort = false;
        p.Appuyer('T');
        p.Finir();
        CHECK(p.j.A(kKz59) && p.Rappel() == "Fusil d'assaut Kozlov KZ-59 : elle est dans ton sac, mais le jeu n'a pas voulu la sortir ici.");
    }
}

// Mort, chargement, autre heros au milieu d'un changement, l'ancienne arme deja partie : la liste garde tout, et l'arme voulue finit par venir.
void Coupures() {
    for (const char* quoi : {"IS_PED_DEAD_OR_DYING", "GET_IS_LOADING_SCREEN_ACTIVE", "heros"}) {
        Partie p;
        p.b.Dire("agir\tarme.toutcase");
        p.T().SetMenuOuvert(false);
        p.j.retard = 20;
        p.Appuyer('T');
        for (int k = 0; k < 400 && p.j.A(k556); ++k) p.Images(1);
        CHECK(!p.j.A(k556) && !p.j.A(kKz59) && p.M().EnCours());
        const int dons = Count("HNH_GIVE_ITEM");
        const bool heros = std::string(quoi) == "heros";
        const auto sac = p.j.sac2;
        p.j.arrivent.clear();  // ce qui etait en route est perdu
        p.j.balles[kBallesFusil] = heros ? 120 : 30;
        if (heros) {
            g_results[H("PLAYER_PED_ID")] = {0x7777, 0x8888};
            g_results[H("VI_GET_PLAYER_CHARACTER_HASH")] = {0x1234u};
            p.j.sac2 = {kEs9};
            p.j.enMain = kEs9;
        } else g_results[H(quoi)] = {1};
        p.Images(100);
        CHECK(!p.j.A(kKz59) && Count("HNH_GIVE_ITEM") == dons);  // rien ne part pendant ce temps, ni a l'autre
        if (heros) {
            CHECK(p.M().Ici()->armes.size() == 1 && p.M().Possede(kEs9) && !p.M().Possede(k556));  // chacun sa liste
            g_results[H("PLAYER_PED_ID")] = {kPed.lo, kPed.hi};
            g_results[H("VI_GET_PLAYER_CHARACTER_HASH")] = {trainer::hnh::kJason};
            p.j.sac2 = sac;
            p.j.enMain = kPoings;
        } else g_results.erase(H(quoi));
        p.Images(120);
        p.Finir();
        CHECK(p.Tient(kKz59) && p.M().Possede(k556) && p.M().Ici()->armes.size() == 13);
        CHECK(p.j.balles[kBallesFusil] == 120 && (heros || AuJournal("munitions remises au retour")));
        CHECK(AuJournal("changement arrete, "));
    }
}

// Coupe d'une case : ce qui etait cache se montre, les armes d'avant reviennent ; et les touches ne font plus rien.
void Couper() {
    Partie p;
    p.b.Dire("agir\tarme.toutcase");
    p.T().SetMenuOuvert(false);
    p.Appuyer('T');
    p.Finir();
    p.Images(30, 100);
    CHECK(p.Tient(kKz59) && p.j.Cachee(kHanche));
    p.b.Dire("regler\tarme.gta\t0");
    CHECK(p.b.Message() == "Inventaire à la GTA coupé : je te remets tes armes d'avant…");
    for (int k = 0; k < 1500 && p.M().EnCours(); ++k) p.Images(1);
    CHECK(p.j.A(k556) && !p.j.A(kKz59) && p.j.A(kK17) && p.j.A(kMachette) && !p.j.Cachee(kHanche) && !p.j.Cachee(kJambe) && !p.j.Cachee(kDos));
    CHECK(p.b.Message() == "Inventaire à la GTA coupé : tes armes d'avant sont là.");
    const std::size_t appels = Count("GET_CURRENT_PED_WEAPON") + Count("HAS_PED_GOT_WEAPON");
    p.Appuyer('T');
    p.Images(60, 100);
    CHECK(static_cast<std::size_t>(Count("GET_CURRENT_PED_WEAPON") + Count("HAS_PED_GOT_WEAPON")) == appels);
    CHECK(p.b.dossier.Texte("hnh_armes.txt").rfind("actif 0\n", 0) == 0 && p.M().Ici()->armes.size() == 13);
    // « Tout eteindre » la coupe aussi, et laisse le reglage des chiffres
    p.Allumer();
    CHECK(p.M().Actif());
    p.b.Dire("agir\tmenu.alloff");
    CHECK(!p.M().Actif() && !p.T().Find("arme.gta")->on && p.T().Find("arme.chiffres")->on);
}

// Coupe, et les armes d'avant pas encore revenues : un autre heros arrive, ou le jeu se ferme. Elles reviennent la fois d'apres.
void Rendre() {
    std::string garde;
    {
        Partie p;
        p.b.Dire("agir\tarme.toutcase");
        p.T().SetMenuOuvert(false);
        p.Appuyer('T');
        p.Finir();
        CHECK(!p.j.A(k556));
        p.b.Dire("regler\tarme.gta\t0");
        p.Images(1);
        garde = p.b.dossier.Texte("hnh_armes.txt");
        CHECK(garde.rfind("actif 0\n", 0) == 0 && garde.find("rendre ") != std::string::npos && garde.find(" 298D4E30\n") != std::string::npos);
        const auto sac = p.j.sac2;
        const auto autre = [&](bool oui) {
            g_results[H("PLAYER_PED_ID")] = {oui ? 0x7777 : kPed.lo, oui ? 0x8888 : kPed.hi};
            g_results[H("VI_GET_PLAYER_CHARACTER_HASH")] = {oui ? 0x1234u : trainer::hnh::kJason};
            p.j.sac2 = oui ? std::vector<std::uint32_t>{kEs9} : sac;
        };
        autre(true);
        p.j.arrivent.clear();
        const int dons = Count("HNH_GIVE_ITEM");
        p.Images(300);
        CHECK(Count("HNH_GIVE_ITEM") == dons && p.M().EnAttente() && !p.M().EnCours() && p.j.A(kEs9));
        autre(false);
        p.Images(400);
        CHECK(p.j.A(k556) && !p.j.A(kKz59) && !p.M().EnAttente() && p.b.dossier.Texte("hnh_armes.txt").find("rendre") == std::string::npos);
    }
    {  // coupe pendant qu'il joue l'autre heros : celles du premier reviennent, et se revoient, a son retour
        Partie p;
        p.b.Dire("agir\tarme.toutcase");
        p.T().SetMenuOuvert(false);
        p.Appuyer('T');
        p.Finir();
        p.Images(30, 100);
        CHECK(!p.j.A(k556) && p.j.Cachee(kHanche));
        const auto sac = p.j.sac2;
        g_results[H("PLAYER_PED_ID")] = {0x7777, 0x8888};
        g_results[H("VI_GET_PLAYER_CHARACTER_HASH")] = {0x1234u};
        p.j.sac2 = {kEs9};
        p.Images(120);
        p.b.Dire("regler\tarme.gta\t0");
        p.Images(100);
        CHECK(p.M().EnAttente() && !p.M().EnCours() && !p.j.A(k556) && p.j.A(kEs9));
        g_results[H("PLAYER_PED_ID")] = {kPed.lo, kPed.hi};
        g_results[H("VI_GET_PLAYER_CHARACTER_HASH")] = {trainer::hnh::kJason};
        p.j.sac2 = sac;
        p.Images(500);
        CHECK(p.j.A(k556) && p.j.A(kK17) && p.j.A(kMachette) && !p.j.A(kKz59) && !p.M().EnAttente() && !p.j.Cachee(kHanche));
    }
    {  // il joue l'autre heros, l'inventaire toujours allume : les armes cachees du premier, qui reste la, se voient de nouveau
        static std::set<int> montrees;
        montrees.clear();
        Partie p;
        p.b.Dire("agir\tarme.toutcase");
        p.T().SetMenuOuvert(false);
        p.Appuyer('T');
        p.Finir();
        p.Images(30, 100);
        CHECK(p.j.Cachee(kHanche));
        const auto avant = g_faux[H("_SET_PED_WEAPON_ATTACH_POINT_VISIBILITY")];
        g_faux[H("_SET_PED_WEAPON_ATTACH_POINT_VISIBILITY")] = [avant](const V& a) {
            if (a[0] == kPed.lo && a[1] == kPed.hi && a[3]) montrees.insert(static_cast<int>(a[2]));
            return avant(a);
        };
        g_results[H("DOES_ENTITY_EXIST")] = {1};
        g_results[H("PLAYER_PED_ID")] = {0x7777, 0x8888};
        g_results[H("VI_GET_PLAYER_CHARACTER_HASH")] = {0x1234u};
        p.j.sac2 = {kEs9};
        p.j.enMain = kEs9;
        p.Images(120);
        CHECK(montrees.size() == 16 && AuJournal("celui d'avant se voient de nouveau"));  // tous les emplacements, sauf les mains
        g_results.erase(H("DOES_ENTITY_EXIST"));
        g_results[H("PLAYER_PED_ID")] = {kPed.lo, kPed.hi};
        g_results[H("VI_GET_PLAYER_CHARACTER_HASH")] = {trainer::hnh::kJason};
    }
    Partie q(false);
    q.j.sac2 = {kK17, kKz59};
    q.j.enMain = kKz59;
    q.b.dossier.Ecrire("hnh_armes.txt", garde);
    q.T().SetArmesFile(q.Fichier());
    CHECK(!q.T().Find("arme.gta")->on && q.M().EnAttente());
    q.Images(500);
    CHECK(q.j.A(k556) && !q.j.A(kKz59) && !q.M().EnAttente() && q.b.dossier.Texte("hnh_armes.txt").find("rendre") == std::string::npos);
    const int lus = Count("GET_CURRENT_PED_WEAPON");
    q.Images(100);
    CHECK(Count("GET_CURRENT_PED_WEAPON") == lus);
}

// La liste ne s'ecrit pas : aucune arme n'est retiree, et c'est dit.
void SansDisque() {
    Partie p(false);
    p.T().SetArmesFile(p.b.dossier.Nom() + "absent/hnh_armes.txt");
    p.Allumer();
    p.b.Dire("agir\tarme.toutcase");
    p.T().SetMenuOuvert(false);
    p.Appuyer('T');
    p.Finir();
    CHECK(p.Tient(k556) && Count("_REMOVE_WEAPON_FROM_PED_BY_GUID") == 0 && AuJournal("la liste ne s'ecrit pas dans"));
    CHECK(p.Rappel() == "Fusil d'assaut Kozlov KZ-59 : ta liste n'a pas pu s'écrire sur le disque, donc je ne retire aucune arme.");
}

// D'une partie a l'autre : la liste, les choisies, les munitions, les touches ; un fichier abime ne casse rien.
void Garde() {
    fen::Dossier d;
    d.Ecrire("a.txt", "actif 1\ntouches 80 0 77 0\ncase 0000BEEF 4\narme 0000BEEF F238661C 0 1\narme 0000BEEF 298D4E30 1 0\narme 0000BEEF 12345678 0 1\nballes 0000BEEF 0D05319F 77\n"
                      "balles 0000BEEF 0D05319F -5\nballes 0000BEEF 99999999 5\ncase 0000BEEF 99\ncase 0 2\n\nn'importe quoi\narme zz\ntouches 1 2 3\n");
    g_calls.clear();
    trainer::hnh::Arsenal a;
    a.dire = a.noter = [](const std::string&) {};
    a.existe = [](const char*) { return true; };
    CHECK(a.Ouvrir(d.Nom() + "a.txt") && a.Touches()[0] == 80 && a.Touches()[1] == 0 && a.Touches()[2] == 77 && !a.Chiffres());
    CHECK(a.Ecrire());
    const std::string texte = d.Texte("a.txt");
    CHECK(texte == "actif 1\ntouches 80 0 77 0\ncase 0000BEEF 4\narme 0000BEEF 298D4E30 1 0\narme 0000BEEF F238661C 0 1\nballes 0000BEEF 0D05319F 77\n");
    trainer::hnh::Arsenal encore;
    CHECK(encore.Ouvrir(d.Nom() + "a.txt") && encore.Ecrire() && d.Texte("a.txt") == texte);
    std::filesystem::rename(d.ou / "a.txt", d.ou / "a.txt.neuf");  // coupe entre les deux gestes de l'ecriture : le neuf sert
    trainer::hnh::Arsenal coupe;
    CHECK(coupe.Ouvrir(d.Nom() + "a.txt"));
    trainer::hnh::Arsenal vide;
    CHECK(!vide.Ouvrir(d.Nom() + "rien.txt") && vide.Touches()[0] == 'T' && vide.Touches()[1] == 'Y' && vide.Touches()[2] == 'B' && vide.Chiffres());
    vide.Touche(Arsenal::kPrecedente, 'T');  // une touche ne sert qu'une fois
    CHECK(vide.Touches()[0] == 0 && vide.Touches()[1] == 'T' && g_calls.empty());

    // la partie suivante : allume tout seul, et l'arme gardee vient au premier appui
    std::string garde;
    {
        Partie p;
        p.b.Dire("agir\tarme.toutcase");
        p.Images(130);
        garde = p.b.dossier.Texte("hnh_armes.txt");
    }
    Partie q(false);
    q.b.dossier.Ecrire("hnh_armes.txt", garde);
    q.T().SetArmesFile(q.Fichier());
    CHECK(q.T().Find("arme.gta")->on);
    q.Images(100);
    CHECK(q.M().Ici() && q.M().Ici()->armes.size() == 13 && Count("HNH_GIVE_ITEM") == 0);
    q.T().SetMenuOuvert(false);
    q.Appuyer('T');
    q.Finir();
    CHECK(q.Tient(kKz59));
}

// Les reglages de la page, dans les deux langues ; jamais un code du jeu a l'ecran.
void Page() {
    for (const bool anglais : {false, true}) {
        Partie p(true, anglais);
        p.b.Dire("regler\tarme.suivante\t4");
        CHECK(p.M().Touches()[0] == 'P' && p.T().Find("arme.suivante")->i == 4);
        p.b.Dire("regler\tarme.precedente\t4");
        CHECK(p.M().Touches()[0] == 0 && p.M().Touches()[1] == 'P' && p.T().Find("arme.suivante")->i == 0);
        p.b.Dire("regler\tarme.casesuivante\t7");
        CHECK(p.M().Touches()[2] == 0x22);
        p.b.Dire("regler\tarme.chiffres\t0");
        CHECK(!p.M().Chiffres());
        p.b.Dire("agir\tweapon.giveall");  // avec l'inventaire : toutes dans la liste, rien d'envoye
        CHECK(p.M().Ici()->armes.size() == 89 && Count("HNH_GIVE_ITEM") == 0);
        CHECK(p.b.Message() == (anglais ? "Jason and Lucia: 89 weapons each. To draw one: Weapons page, \"Take\"."
                                          : "Jason et Lucia : 89 armes chacun. Pour en sortir une : page Armes, « Prendre »."));  // plus de touche pour l'arme suivante
        const std::string ici = "0123456789ABCDEF";
        for (int c = 0; c < cases::kRoue; ++c) {
            p.b.Dire("regler\tarme.case\t" + std::to_string(c));
            for (const std::string& o : p.T().Find("arme.choix")->options) {
                std::size_t suite = 0;
                for (const char x : o) { suite = ici.find(x) != std::string::npos ? suite + 1 : 0; CHECK(suite < 6); }
            }
            const auto* l = p.b.Ligne("L", "arme.case");
            CHECK(l && l->size() == 10 && (*l)[2 + static_cast<std::size_t>(c)].rfind(anglais ? cases::kNoms[c].en : cases::kNoms[c].fr, 0) == 0);
        }
        p.b.Dire("regler\tarme.case\t2");
        p.b.Dire("agir\tarme.choix");
        CHECK(p.b.Message() == (anglais ? "Submachine guns 1/8: Vom Feuer VF5 (SMG), 120 rounds." : "Mitraillettes 1/8 : Mitraillette Vom Feuer VF5, 120 balles."));
        p.Finir();
        CHECK(p.Tient(kVf5) && !p.j.A(k556));
        // « Donner » une arme de l'ancienne liste passe aussi par l'inventaire
        p.T().Find("weapon.equip")->i = 6;
        p.b.Dire("agir\tweapon.give");
        p.Finir();
        CHECK(p.Tient(kDrx) && !p.j.A(kK17) && p.M().Possede(kK17));
    }
}

// ------------------------------------------------------------------ les deux heros d'un seul geste (29 dec. 2026)
constexpr std::uint32_t kJason = trainer::hnh::kJason, kLucia = trainer::hnh::kLucia;
const shvi_entity_ref kElle{0x7777, 0x8888};

int Dons(const shvi_entity_ref& qui) {
    const std::uint64_t don = H("HNH_GIVE_ITEM");
    int n = 0;
    for (const Call& c : g_calls) n += c.hash == don && c.args[0] == qui.lo && c.args[1] == qui.hi ? 1 : 0;
    return n;
}
int Lignes(const std::string& texte, const std::string& debut) {
    int n = 0;
    for (std::size_t ou = texte.find("\n" + debut); ou != std::string::npos; ou = texte.find("\n" + debut, ou + 1)) ++n;
    return n;
}
// Il passe a l'autre heros : son personnage, son nom, son sac ; la premiere arme est en main.
void Joue(Partie& p, std::uint32_t qui, const std::vector<std::uint32_t>& sac) {
    const auto& r = qui == kJason ? kPed : kElle;
    g_results[H("PLAYER_PED_ID")] = {r.lo, r.hi};
    g_results[H("VI_GET_PLAYER_CHARACTER_HASH")] = {qui};
    p.j.sac2 = sac;
    p.j.enMain = sac.empty() ? kPoings : sac[0];
    p.j.arrivent.clear();
    p.j.partent.clear();
}
// Quelqu'un que le jeu rend comme « l'autre heros » : son sac a elle, et ce que le jeu dit d'elle.
struct Compagne {
    std::set<std::uint32_t> sac{kEs9};
    explicit Compagne(std::uint32_t nom = kLucia, float loin = 3.0f, bool morte = false, std::uint32_t numero = 0xC0000002u) {
        g_results[H("VI_GET_SECONDARY_PLAYER_PED")] = {kElle.lo, kElle.hi};
        g_results[H("DOES_ENTITY_EXIST")] = {1};
        g_results[H("_GET_PERSCHAR_INDEX_FROM_PED_INDEX")] = {0x55, 0x66};
        g_results[H("VI_GET_PERSCHAR_CHARACTER_HASH")] = {nom};
        g_faux[H("IS_PED_DEAD_OR_DYING")] = [morte](const V& a) { return std::uint64_t{morte && a[0] == kElle.lo ? 1u : 0u}; };
        g_faux[H("GET_ENTITY_COORDS")] = [loin](const V& a) { return F(a[0] == kElle.lo ? loin : 0.0f); };
        const auto poches = g_faux[H("HNH_MONEY_POCKETS")], porte = g_faux[H("HAS_PED_GOT_WEAPON")], donner = g_faux[H("HNH_GIVE_ITEM")];
        g_faux[H("HNH_MONEY_POCKETS")] = [poches, numero](const V& a) {
            if (a[0] != kElle.lo) return poches(a);
            const std::int64_t v[6] = {numero, 0, 0, 0, 0, 0};
            std::memcpy(reinterpret_cast<void*>(static_cast<std::uintptr_t>(a[2])), v, sizeof(v));
            return std::uint64_t{6};
        };
        g_faux[H("HAS_PED_GOT_WEAPON")] = [porte, this](const V& a) { return a[0] == kElle.lo ? std::uint64_t{sac.count(static_cast<std::uint32_t>(a[2])) ? 1u : 0u} : porte(a); };
        g_faux[H("HNH_GIVE_ITEM")] = [donner, this](const V& a) {
            if (a[0] != kElle.lo) return donner(a);
            sac.insert(static_cast<std::uint32_t>(a[2]));
            return std::uint64_t{1};
        };
    }
};

// « Tout ajouter » et « Toutes les armes de la liste » : les deux listes d'un coup, et rien ne part au jeu.
void LesDeux() {
    CHECK(cases::kHeros[0].qui == kJason && cases::kHeros[1].qui == kLucia);
    CHECK(cases::AutreQue(kJason) == kLucia && cases::AutreQue(kLucia) == kJason && !cases::AutreQue(0) && !cases::AutreQue(0x1234u));
    std::uint32_t lame = 0;
    for (const auto& a : cases::Toutes()) if (a.laCase == cases::kCorps) lame = a.e->cle;  // la derniere de sa case, donc jamais prise par defaut
    {
        Partie p;
        CHECK(p.T().Find("arme.pour")->i == 0 && p.T().Find("arme.pour")->options == (std::vector<std::string>{"Jason et Lucia", "Celui que je joue"}));
        p.b.Dire("agir\tarme.toutcase");
        CHECK(p.b.Message() == "Fusils, Jason et Lucia : 11 armes chacun." + kSortir && p.b.Ton() == "ok");
        CHECK(AuJournal("ajoutees a « Fusils » : 10, et 11 pour D058819F"));
        p.b.Dire("agir\tweapon.giveall");
        CHECK(p.b.Message() == "Jason et Lucia : 89 armes chacun." + kSortir && p.M().Ici()->armes.size() == 89);
        p.b.Dire("agir\tweapon.giveall");
        CHECK(p.b.Message() == "Jason et Lucia : tu avais déjà tout." + kSortir);
        p.Images(130);
        const std::string f = p.b.dossier.Texte("hnh_armes.txt");
        CHECK(Lignes(f, "arme 072B3FF4 ") == 89 && Lignes(f, "arme D058819F ") == 89 && !Lignes(f, "pour ") && !Lignes(f, "donner "));
        CHECK(!Count("HNH_GIVE_ITEM") && !Count("SET_PED_AMMO_BY_TYPE") && !Count("SET_CURRENT_PED_WEAPON") && !p.M().EnAttente());
        // a son tour : sa liste est la, et l'arme choisie de chaque case est d'abord une qu'elle a vraiment sur elle
        Joue(p, kLucia, {kEs9, lame});
        p.Images(150);
        CHECK(p.M().Ici()->armes.size() == 89 && p.M().Ici()->laCase == cases::kPistolets && p.M().Ici()->choisie[cases::kPistolets] == kEs9);
        CHECK(p.M().Ici()->choisie[cases::kCorps] == lame && p.M().Ici()->choisie[cases::kFusils] && !Count("HNH_GIVE_ITEM"));
        CHECK(p.b.Message() == "Mes armes : 89 armes dans ton inventaire.");
        // elle en prend une autre : elle vient, a elle ; coupe, les siennes d'avant reviennent, et rien d'autre
        p.T().SetMenuOuvert(false);
        p.Appuyer('T');
        p.Finir();
        CHECK(p.j.enMain != kEs9 && p.Tient(p.M().Ici()->choisie[cases::kPistolets]) && !p.j.A(kEs9) && Dons(kElle) && !Dons(kPed));
        p.b.Dire("regler\tarme.gta\t0");
        for (int k = 0; k < 1500 && p.M().EnCours(); ++k) p.Images(1);
        CHECK(p.j.A(kEs9) && p.j.A(lame) && p.j.sac2.size() == 2 && !Dons(kPed));
    }
    {  // le fichier d'une version d'avant, ou elle n'est pas
        Partie p(false);
        p.b.dossier.Ecrire("hnh_armes.txt", "actif 1\ntouches 84 89 66 1\ncase 072B3FF4 3\narme 072B3FF4 298D4E30 1 1\narme 072B3FF4 5DD5E66D 0 0\nballes 072B3FF4 0D05319F 120\n");
        p.T().SetArmesFile(p.Fichier());
        p.Images(100);
        CHECK(p.M().Actif() && !p.M().Pour() && !p.M().EnAttente());
        p.b.Dire("agir\tarme.toutcase");
        CHECK(p.b.Message() == "Fusils, Jason et Lucia : 11 armes chacun." + kSortir);
    }
    {  // et depuis Lucia, en anglais : Jason a les siennes
        Partie p(false, true);
        Joue(p, kLucia, {kEs9});
        p.Images(100);  // apres un changement de heros, le menu attend une seconde de calme avant de lire son sac
        p.Allumer();
        p.b.Dire("agir\tweapon.giveall");
        CHECK(p.b.Message() == "Jason and Lucia: 89 weapons each." + kDraw && p.b.Ton() == "ok");
        Joue(p, kJason, {k556});
        p.Images(150);
        CHECK(p.M().Ici()->armes.size() == 89 && p.M().Ici()->choisie[cases::kFusils] == k556 && !Count("HNH_GIVE_ITEM"));
    }
}

// Le jeu tel qu'il a ete lu (0x1614B50) : 2 longues, 2 de poing, 1 de corps a corps, comptees dans le sac a l'envoi puis a l'arrivee ; les armes a
// lancer sans limite. Le noyau sait agrandir ce sac. Une arme qui arrive vient en main, le pire cas pour celle qu'il tenait.
struct Grand {
    std::int32_t bornes[9] = {0, 2, 2, 2, 2, 1, 1, 50, 50};
    std::set<std::uint32_t> refusees, perdues;  // celles que ce jeu refuse ; celles qui partent et n'arrivent jamais
    std::int32_t code = 1;                      // ce que repond le noyau quand il change les limites
    Partie& p;
    static std::uint64_t Rend(std::int64_t c) { return FauxSac::Rend(c); }
    static int Sorte(std::uint32_t cle) { const int c = cases::Cherche(cle)->laCase; return c == cases::kCorps ? 5 : c == cases::kPistolets ? 2 : c == cases::kLancer ? 0 : 1; }
    bool Place(std::uint32_t cle) const {
        const int s = Sorte(cle);
        return !s || std::count_if(p.j.sac2.begin(), p.j.sac2.end(), [s](std::uint32_t c) { return cases::Cherche(c) && Sorte(c) == s; }) < bornes[s];
    }
    void Usine() { bornes[1] = bornes[2] = 2; bornes[5] = 1; }
    explicit Grand(Partie& partie) : p(partie) {
        g_bound.insert(H("HNH_BAG_LIMITS"));
        g_faux[H("HNH_BAG_LIMITS")] = [this](const V& a) {
            CHECK(a[2] <= 2 && a[3] && a[4] == 9);
            const std::int32_t avant = bornes[1];
            if (code == 1 && a[2] == 1) bornes[1] = bornes[2] = bornes[5] = 50;
            if (code == 1 && a[2] == 2) Usine();
            std::memcpy(reinterpret_cast<void*>(static_cast<std::uintptr_t>(a[3])), bornes, sizeof(bornes));
            return Rend(code != 1 ? code : avant == bornes[1] ? 2 : 1);
        };
        g_faux[H("HNH_GIVE_ITEM")] = [this](const V& a) {
            const auto cle = static_cast<std::uint32_t>(a[2]);
            if (refusees.count(cle)) return Rend(0);
            if (!Place(cle)) return Rend(-1);
            if (!perdues.count(cle)) p.j.arrivent.emplace_back(cle, p.j.retard);
            return Rend(1);
        };
        p.j.tient = [this](std::uint32_t cle) { if (Place(cle)) p.j.enMain = cle; return Place(cle); };
    }
    int Attendre() {  // jusqu'au bout, et le plus d'armes envoyees dans une seule image
        int plus = 0;
        for (int k = 0; k < 3000 && (k < 12 || p.M().EnCours()); ++k) {
            const int avant = Count("HNH_GIVE_ITEM");
            p.Images(1);
            plus = std::max(plus, Count("HNH_GIVE_ITEM") - avant);
        }
        return plus;
    }
};

// « Toutes les armes » : dans le vrai sac, celui de la roue du jeu. Demande du joueur, 29 dec. 2026.
void DansLeSac() {
    const auto lignes = [](const std::string& f, const char* debut) { return Lignes(f, debut); };
    {
        Partie p;
        Grand g(p);
        p.b.Dire("agir\tweapon.giveall");
        CHECK(p.b.Message() == "Jason : je mets toutes les armes dans ton inventaire…" && g.bornes[1] == 50 && g.bornes[2] == 50 && g.bornes[5] == 50);
        CHECK(g.Attendre() == 2);  // jamais toutes dans la meme image
        CHECK(p.j.sac2.size() == 89 && p.b.Message() == "Jason : 89 armes sur 89 dans ton inventaire. Lucia : dès que tu la joues." && p.b.Ton() == "ok");
        CHECK(Count("HNH_GIVE_ITEM") == 86 && Count("_REMOVE_WEAPON_FROM_PED_BY_GUID") == 0 && p.j.enMain == k556);  // les trois siennes ne sont pas redemandees
        CHECK(p.j.balles[kBallesFusil] == 250 && p.j.balles[kBallesPistolet] == 250);
        CHECK(AuJournal(" : demandee, arrivee en ") && AuJournal("Fusil d'assaut Duke 556 (298D4E30) : deja dans le sac") && AuJournal("072B3FF4 : 89 armes sur 89, 86 venues du menu"));
        p.Images(400);
        CHECK(p.j.sac2.size() == 89 && Count("HNH_GIVE_ITEM") == 86 && !Count("_REMOVE_WEAPON_FROM_PED_BY_GUID") && p.j.Cachee(kHanche) && !p.j.Cachee(0));  // une seule se voit, et plus rien ne bouge
        const std::string f = p.b.dossier.Texte("hnh_armes.txt");
        CHECK(f.find("\nsac 1\n") < 200 && lignes(f, "plein 072B3FF4") == 1 && lignes(f, "plein D058819F") == 1);
        // la touche : elle sort du sac, sans rien demander ni rien retirer
        p.T().SetMenuOuvert(false);
        p.Appuyer('T');
        p.Finir();
        CHECK(p.j.enMain != k556 && p.Tient(p.M().Ici()->choisie[cases::kFusils]) && Count("HNH_GIVE_ITEM") == 86 && !Count("_REMOVE_WEAPON_FROM_PED_BY_GUID"));
        // un chargement ou le jeu a coupe son sac : tout y revient, tout seul
        g_results[H("GET_IS_LOADING_SCREEN_ACTIVE")] = {1};
        p.Images(120);
        p.j.sac2 = {k556, kK17, kMachette};
        p.j.enMain = k556;
        g.Usine();
        g_results[H("GET_IS_LOADING_SCREEN_ACTIVE")] = {0};
        p.Images(100);
        CHECK(g.Attendre() <= 2 && p.j.sac2.size() == 89 && p.b.Message() == "Jason : 89 armes sur 89 dans ton inventaire.");
        // l'autre heros : la meme chose des qu'elle est jouee
        const int avant = Count("HNH_GIVE_ITEM");
        g.Usine();
        Joue(p, kLucia, {kEs9});
        p.Images(100);
        g.Attendre();
        CHECK(p.j.sac2.size() == 89 && Count("HNH_GIVE_ITEM") == avant + 88 && p.b.Message() == "Lucia : 89 armes sur 89 dans ton inventaire." && p.j.enMain == kEs9);
    }
    {  // le jeu en refuse deux, une autre n'arrive jamais : un compte vrai, jamais un message d'echec, et la raison au journal
        Partie p;
        Grand g(p);
        g.refusees = {kKz59, kDrx};
        g.perdues = {kVf5};
        p.b.Dire("agir\tweapon.giveall");
        g.Attendre();
        CHECK(p.j.sac2.size() == 86 && p.b.Ton() == "ok");
        CHECK(p.b.Message() == "Jason : 86 armes sur 89 dans ton inventaire. Les autres : page Armes, « Prendre ». Lucia : dès que tu la joues.");
        CHECK(AuJournal("Fusil d'assaut Kozlov KZ-59 (5DD5E66D) : demandee 2 fois, refusee") && AuJournal("(9B877501) : demandee 2 fois, partie mais jamais arrivee"));
        const int dons = Count("HNH_GIVE_ITEM");
        p.Images(400);
        CHECK(Count("HNH_GIVE_ITEM") == dons && Count("_REMOVE_WEAPON_FROM_PED_BY_GUID") == 0);
    }
    {  // « Revenir a mes armes d'avant » : seulement ce que le menu a donne, puis les limites du jeu
        Partie p;
        Grand g(p);
        p.b.Dire("agir\tweapon.giveall");
        g.Attendre();
        p.j.sac2.push_back(0x1234u);  // une arme que le menu ne connait pas : jamais touchee
        p.b.Dire("agir\tarme.avant");
        g.Attendre();
        CHECK(p.j.sac2 == (std::vector<std::uint32_t>{k556, kK17, kMachette, 0x1234u}) && Count("_REMOVE_WEAPON_FROM_PED_BY_GUID") == 86 && g.bornes[1] == 2 && g.bornes[5] == 1);
        CHECK(p.b.Message() == "Jason : 86 armes du menu retirées. Elles restent dans « Mes armes »." && p.b.Ton() == "ok");  // Lucia n'a rien recu
        p.Images(300);
        const std::string f = p.b.dossier.Texte("hnh_armes.txt");
        CHECK(p.j.sac2.size() == 4 && !lignes(f, "sac 1") && !lignes(f, "plein ") && !lignes(f, "avant ") && !lignes(f, "noter ") && !lignes(f, "vider ") && p.M().Ici()->armes.size() == 89);
        p.b.Dire("agir\tarme.avant");
        CHECK(p.b.Message() == "Jason : ton inventaire est déjà celui d'avant." && p.b.Ton() == "ok");
    }
    {  // la troisieme grosse arme prise dans la liste (22:35:52, « pas envoye (-1) ») : le sac s'agrandit, elle vient, rien n'est retire
        Partie p;
        Grand g(p);
        p.j.sac2.push_back(kMoreland);
        p.b.Dire("agir\tarme.toutcase");
        p.T().SetMenuOuvert(false);
        p.Appuyer('T');
        p.Finir();
        CHECK(p.j.sac2.size() == 5 && p.j.enMain == p.M().Ici()->choisie[cases::kFusils] && p.j.enMain != k556 && p.j.A(kMoreland) && !Count("_REMOVE_WEAPON_FROM_PED_BY_GUID") && AuJournal("le sac est agrandi"));
    }
    {  // le noyau ne peut pas l'agrandir (une mission lui prete son sac, un autre jeu) : la liste seulement, comme avant
        Partie p;
        Grand g(p);
        g.code = -11;
        p.b.Dire("agir\tweapon.giveall");
        p.Images(50);
        CHECK(p.b.Message() == "Jason et Lucia : 89 armes chacun." + kSortir && !Count("HNH_GIVE_ITEM") && p.j.sac2.size() == 3);
    }
}

// « Revenir a mes armes d'avant », relu le 29 dec. 2026 : l'autre heros, un jeu qui tarde ou refuse, une scene au milieu, et le vrai sac d'avant.
void LeRetour() {
    const std::vector<std::uint32_t> siennes{k556, kK17, kMachette};
    const auto lignes = [](const Partie& p, const char* debut) { return Lignes(p.b.dossier.Texte("hnh_armes.txt"), debut); };
    const auto aLui = [](Partie& p) { const auto& l = p.M().Ici()->armes; return std::count_if(l.begin(), l.end(), [](const auto& a) { return a.origine; }); };
    const auto duMenu = [](Partie& p) { const auto& l = p.M().Ici()->armes; return std::count_if(l.begin(), l.end(), [](const auto& a) { return a.donnee; }); };
    const std::string fini = "Jason : 86 armes du menu retirées. Elles restent dans « Mes armes ».";
    {  // les deux remplis : Jason d'abord, Lucia a son tour ; jusque-la le sac reste agrandi, et le fichier le dit
        Partie p;
        Grand g(p);
        p.b.Dire("agir\tweapon.giveall");
        g.Attendre();
        const auto jason = p.j.sac2;
        Joue(p, kLucia, {kEs9});
        p.Images(100);
        g.Attendre();
        const auto lucia = p.j.sac2;
        CHECK(jason.size() == 89 && lucia.size() == 89);
        Joue(p, kJason, jason);
        p.Images(100);
        g.Attendre();
        p.b.Dire("agir\tarme.avant");
        CHECK(g.Attendre() == 0 && p.j.sac2 == siennes && g.bornes[1] == 50 && p.b.Message() == fini + " Lucia : dès que tu la joues." && p.b.Ton() == "ok");
        p.Images(300);
        CHECK(p.j.sac2 == siennes && lignes(p, "sac 1") == 1 && lignes(p, "vider D058819F") == 1 && lignes(p, "vider 072B3FF4") == 0 && lignes(p, "avant D058819F") == 1);
        Joue(p, kLucia, lucia);
        p.Images(100);
        g.Attendre();
        CHECK(p.j.sac2 == (std::vector<std::uint32_t>{kEs9}) && g.bornes[1] == 2 && g.bornes[5] == 1 && p.b.Message() == "Lucia : 88 armes du menu retirées. Elles restent dans « Mes armes ».");
        p.Images(300);
        CHECK(p.j.sac2.size() == 1 && !lignes(p, "sac 1") && !lignes(p, "vider ") && !lignes(p, "avant ") && !lignes(p, "plein "));
    }
    {  // le jeu retire trois images plus tard : rien n'est dit avant, et aucune arme du menu ne devient « a lui »
        Partie p;
        Grand g(p);
        p.b.Dire("agir\tweapon.giveall");
        g.Attendre();
        CHECK(aLui(p) == 3 && duMenu(p) == 86);
        p.j.retardRetrait = 3;
        p.b.Dire("agir\tarme.avant");
        g.Attendre();
        CHECK(p.j.sac2 == siennes && p.b.Message() == fini && g.bornes[1] == 2 && Count("_REMOVE_WEAPON_FROM_PED_BY_GUID") == 86);
        p.Images(400);
        CHECK(p.j.sac2 == siennes && aLui(p) == 3 && duMenu(p) == 0);
    }
    {  // le jeu refuse : cela se dit, le sac reste agrandi, rien ne devient « a lui », et un second clic finit
        Partie p;
        Grand g(p);
        p.b.Dire("agir\tweapon.giveall");
        g.Attendre();
        p.j.retire = false;
        p.b.Dire("agir\tarme.avant");
        g.Attendre();
        CHECK(p.j.sac2.size() == 89 && g.bornes[1] == 50 && Count("_REMOVE_WEAPON_FROM_PED_BY_GUID") == 172);  // chacune redemandee une fois
        CHECK(p.b.Message() == "Jason : 0 arme du menu retirée, le jeu refuse d'en retirer 86. Clique encore pour réessayer." && p.b.Ton() != "ok");
        p.Images(400);
        CHECK(aLui(p) == 3 && duMenu(p) == 86 && lignes(p, "sac 1") == 1 && lignes(p, "vider 072B3FF4") == 1 && lignes(p, "avant 072B3FF4") == 3);
        CHECK(Count("_REMOVE_WEAPON_FROM_PED_BY_GUID") == 172);  // jamais redemandees sans un clic, ni remises
        p.j.retire = true;
        p.b.Dire("agir\tarme.avant");
        g.Attendre();
        CHECK(p.j.sac2 == siennes && p.b.Message() == fini && g.bornes[1] == 2);
    }
    {  // un chargement au milieu : il reprend tout seul, sans un clic
        Partie p;
        Grand g(p);
        p.b.Dire("agir\tweapon.giveall");
        g.Attendre();
        p.b.Dire("agir\tarme.avant");
        p.Images(20);
        CHECK(p.j.sac2.size() > 40 && p.j.sac2.size() < 89);
        g_results[H("GET_IS_LOADING_SCREEN_ACTIVE")] = {1};
        p.Images(120);
        CHECK(p.j.sac2.size() > 40 && lignes(p, "vider 072B3FF4") == 1);
        g_results[H("GET_IS_LOADING_SCREEN_ACTIVE")] = {0};
        p.Images(100);
        g.Attendre();
        CHECK(p.j.sac2 == siennes && g.bornes[1] == 2 && p.b.Message().find(" armes du menu retirées. Elles restent") != std::string::npos);
    }
    {  // une arme « a lui » dans la liste, mais plus dans son sac au moment du clic : le retour ne la garde pas ; et le jeu relance entre les deux
        Partie p;
        Grand g(p);
        p.j.sac2.push_back(kMoreland);
        p.Images(900);
        CHECK(aLui(p) == 4);
        std::erase(p.j.sac2, kMoreland);
        p.b.Dire("agir\tweapon.giveall");
        g.Attendre();
        CHECK(p.j.A(kMoreland) && p.j.sac2.size() == 89 && lignes(p, "avant 072B3FF4") == 3);
        const auto plein = p.j.sac2;
        p.Images(300);
        const std::string f = p.b.dossier.Texte("hnh_armes.txt");
        Partie r(false);
        Grand h(r);
        r.b.dossier.Ecrire("hnh_armes.txt", f);
        r.b.fx.t.SetArmesFile(r.Fichier());
        r.j.sac2 = plein;
        r.Images(200);
        h.Attendre();
        CHECK(r.M().Ici()->armes.size() == 89 && r.j.sac2.size() == 89);
        r.b.Dire("agir\tarme.avant");
        h.Attendre();
        CHECK(r.j.sac2 == siennes && r.b.Message() == fini);
    }
}

// « Pour qui : celui que je joue » : comme avant, mot pour mot, et garde d'une partie a l'autre.
void LuiSeul() {
    std::string garde;
    {
        Partie p;
        p.b.Dire("regler\tarme.pour\t1");
        CHECK(p.M().Pour() == 1 && p.b.Message() == "Pour qui : Celui que je joue.");
        p.b.Dire("agir\tarme.toutcase");
        CHECK(p.b.Message() == "Fusils : 10 armes ajoutées." + kSortir);
        p.b.Dire("agir\tarme.toutcase");
        CHECK(p.b.Message() == "Fusils : tu avais déjà tout." + kSortir);
        p.b.Dire("agir\tarme.munitions");
        CHECK(p.b.Message() == "Fusils : munitions au maximum du jeu.");
        p.Images(130);
        garde = p.b.dossier.Texte("hnh_armes.txt");
        CHECK(Lignes(garde, "pour 1") == 1 && garde.find("D058819F") == std::string::npos);
    }
    {
        Partie p(false);
        p.b.dossier.Ecrire("hnh_armes.txt", garde);
        p.T().SetArmesFile(p.Fichier());
        p.Images(5);
        CHECK(p.M().Pour() == 1 && p.T().Find("arme.pour")->i == 1);
    }
    {  // sans l'inventaire, et l'autre heros a cote : rien pour elle
        Partie p(false);
        p.b.dossier.Ecrire("hnh_armes.txt", "actif 0\npour 1\n");
        p.T().SetArmesFile(p.Fichier());
        Compagne c;
        p.b.Dire("agir\tweapon.giveall");
        CHECK(p.b.Message() == "Armes : 87 demandées sur 87…" && Dons(kPed) == 87 && !Dons(kElle) && !p.M().EnAttente());
        p.b.Dire("agir\tammo.all");
        CHECK(p.b.Message() == "Munitions : 25 sortes demandées au maximum." && !p.M().EnAttente());
        p.b.Dire("agir\tplayer.heal");
        CHECK(Count("SET_ENTITY_HEALTH") == 1 && Last("SET_ENTITY_HEALTH")->args[0] == kPed.lo);
    }
}

// Les munitions de l'autre : notees, donnees une fois a son tour, jamais baissees, et jamais au milieu d'une mort, d'un chargement ou d'une mission.
void BallesDeLAutre() {
    const auto pour = [](const shvi_entity_ref& qui) {
        const std::uint64_t mettre = H("SET_PED_AMMO_BY_TYPE");
        int n = 0;
        for (const Call& c : g_calls) n += c.hash == mettre && c.args[0] == qui.lo ? 1 : 0;
        return n;
    };
    {  // l'inventaire allume : la sorte des fusils, et elle seule
        Partie p;
        p.b.Dire("agir\tarme.munitions");
        CHECK(p.b.Message() == "Fusils : munitions au maximum du jeu. Lucia : dès que tu la joues." && p.b.Ton() == "ok" && !pour(kElle));
        p.Images(130);
        CHECK(Lignes(p.b.dossier.Texte("hnh_armes.txt"), "balles D058819F 0D05319F 99999") == 1);
        Joue(p, kLucia, {kEs9});
        p.j.balles = {{kBallesFusil, 30}, {kBallesPistolet, 60}};
        p.Images(150);
        CHECK(p.j.balles[kBallesFusil] == 250 && p.j.balles[kBallesPistolet] == 60 && pour(kElle) == 1 && !p.M().EnAttente());
        p.j.balles[kBallesFusil] = 10;  // elle tire : ses balles descendent comme avant, et la note est partie du fichier
        p.Images(400);
        CHECK(p.j.balles[kBallesFusil] == 10 && pour(kElle) == 1 && p.b.dossier.Texte("hnh_armes.txt").find("99999") == std::string::npos);
    }
    {  // coupe avant son tour : la sorte notee monte ; une autre, comptee il y a longtemps, ne bouge pas
        Partie p(false);
        p.b.dossier.Ecrire("hnh_armes.txt", "actif 0\nballes D058819F 743D4F54 200\nballes D058819F 0D05319F 99999\n");
        p.T().SetArmesFile(p.Fichier());
        Joue(p, kLucia, {kEs9});
        p.j.balles = {{kBallesFusil, 30}, {kBallesPistolet, 60}};
        p.Images(150);
        CHECK(p.j.balles[kBallesFusil] == 250 && p.j.balles[kBallesPistolet] == 60 && pour(kElle) == 1 && !p.M().EnAttente());
    }
    for (const char* quoi : {"", "IS_PED_DEAD_OR_DYING", "GET_IS_LOADING_SCREEN_ACTIVE", "sac"}) {  // l'inventaire coupe
        Partie p(false);
        p.b.Dire("agir\tammo.all");
        CHECK(p.b.Message() == "Munitions : 25 sortes demandées au maximum. Lucia : dès que tu la joues." && p.M().EnAttente());
        p.Images(150);
        CHECK(pour(kPed) == 25 && !pour(kElle));
        const bool sac = std::string(quoi) == "sac";
        if (*quoi) {
            Joue(p, kLucia, {kEs9});
            if (sac) p.j.numero = 0xC0000007u; else g_results[H(quoi)] = {1};
            p.Images(150);
            CHECK(!pour(kElle) && p.M().EnAttente());
            if (sac) p.j.numero = 0xC0000001u; else g_results.erase(H(quoi));
            Joue(p, kJason, {k556});  // il revient a l'autre avant : rien non plus, ni a l'un ni a l'autre
            p.Images(150);
            CHECK(pour(kPed) == 25 && !pour(kElle) && p.M().EnAttente());
        }
        Joue(p, kLucia, {kEs9});
        p.j.balles.clear();
        p.Images(150);
        CHECK(pour(kElle) == 25 && pour(kPed) == 25 && p.j.balles[kBallesFusil] == 250 && !p.M().EnAttente() && !Count("HNH_GIVE_ITEM"));
        const int lus = Count("GET_PED_AMMO_BY_TYPE");
        p.Images(150);
        CHECK(Count("GET_PED_AMMO_BY_TYPE") == lus && pour(kElle) == 25);  // une fois, puis plus rien
    }
}

// Sans l'inventaire a la GTA. Elle n'est pas la : promises, et demandees une fois a son tour.
void Promises() {
    std::string garde;
    {
        Partie p(false);
        p.b.Dire("agir\tweapon.giveall");
        CHECK(p.b.Message() == "Armes : 87 demandées sur 87… Lucia : dès que tu la joues." && Dons(kPed) == 87 && !Dons(kElle) && p.M().EnAttente());
        p.Images(200);
        garde = p.b.dossier.Texte("hnh_armes.txt");
        CHECK(Lignes(garde, "donner D058819F") == 1 && garde.rfind("actif 0\n", 0) == 0 && Count("HNH_GIVE_ITEM") == 87);
        for (const char* quoi : {"IS_PED_DEAD_OR_DYING", "GET_IS_LOADING_SCREEN_ACTIVE", "sac", "vite"}) {
            const bool sac = std::string(quoi) == "sac", vite = std::string(quoi) == "vite";
            Joue(p, kLucia, {kEs9});
            if (sac) p.j.numero = 0xC0000006u; else if (!vite) g_results[H(quoi)] = {1};
            p.Images(vite ? 30 : 150);
            CHECK(!Dons(kElle) && p.M().EnAttente());
            if (sac) p.j.numero = 0xC0000001u; else if (!vite) g_results.erase(H(quoi));
            Joue(p, kJason, {k556});  // il revient avant : rien, ni a l'un ni a l'autre
            p.Images(150);
            CHECK(!Dons(kElle) && Dons(kPed) == 87 && p.M().EnAttente());
        }
        Joue(p, kLucia, {kEs9});
        p.Images(150);
        CHECK(Dons(kElle) == 87 && Dons(kPed) == 87 && !p.M().EnAttente() && AuJournal("les armes promises a D058819F : son tour est venu"));
        p.Images(400);
        CHECK(Count("HNH_GIVE_ITEM") == 174 && !Lignes(p.b.dossier.Texte("hnh_armes.txt"), "donner "));
    }
    {  // le jeu ferme entre-temps : la promesse est dans le fichier
        Partie p(false);
        p.b.dossier.Ecrire("hnh_armes.txt", garde);
        p.T().SetArmesFile(p.Fichier());
        p.Images(150);
        CHECK(p.M().EnAttente() && !p.M().Actif() && !Count("HNH_GIVE_ITEM"));
        Joue(p, kLucia, {kEs9});
        p.Images(150);
        CHECK(Dons(kElle) == 87 && !Dons(kPed) && !p.M().EnAttente());
    }
    {  // l'inventaire allume avant son tour : tout est dans sa liste, et rien n'est envoye
        Partie p(false);
        p.b.dossier.Ecrire("hnh_armes.txt", garde);
        p.T().SetArmesFile(p.Fichier());
        p.Allumer();
        CHECK(!p.M().EnAttente());
        Joue(p, kLucia, {kEs9});
        p.Images(150);
        CHECK(p.M().Ici()->armes.size() == 89 && !Count("HNH_GIVE_ITEM") && !Lignes(p.b.dossier.Texte("hnh_armes.txt"), "donner "));
    }
    Partie q(false);  // un nom qui n'est aucun des deux : pas de promesse
    q.b.dossier.Ecrire("hnh_armes.txt", "actif 0\ndonner 00001234\ndonner\npour 7\n");
    q.T().SetArmesFile(q.Fichier());
    CHECK(!q.M().EnAttente() && !q.M().Pour());
}

// L'inventaire coupe, et elle est a cote : ses armes attendent qu'il la joue, comme si elle etait loin ; les soins, eux, lui vont tout de suite.
// Quelqu'un d'autre, trop loin ou mort : jamais rien.
void ACote() {
    struct Cas { const char* quoi; std::uint32_t nom; float loin; bool morte; std::uint32_t numero; int soins; };
    const Cas tous[] = {{"elle, tout pres", kLucia, 3.0f, false, 0xC0000002u, 2},
                        {"elle, avec le sac d'une mission", kLucia, 3.0f, false, 0xC0000007u, 2},
                        {"un passant, sans nom", 0, 3.0f, false, 0xC0000002u, 1},
                        {"un autre personnage de l'histoire", 0x1D2E3F40u, 3.0f, false, 0xC0000002u, 1},
                        {"celui qu'il joue deja", kJason, 3.0f, false, 0xC0000002u, 1},
                        {"trop loin", kLucia, 31.0f, false, 0xC0000002u, 1},
                        {"nulle part", kLucia, std::nanf(""), false, 0xC0000002u, 1},
                        {"morte", kLucia, 3.0f, true, 0xC0000002u, 1}};
    for (const Cas& x : tous) {
        Partie p(false);
        Compagne c(x.nom, x.loin, x.morte, x.numero);
        p.b.Dire("agir\tweapon.giveall");
        const bool dit = p.b.Message() == "Armes : 87 demandées sur 87… Lucia : dès que tu la joues.";
        p.b.Dire("agir\tplayer.heal");
        const bool bon = dit && Dons(kPed) == 87 && !Dons(kElle) && p.M().EnAttente() && Count("SET_ENTITY_HEALTH") == x.soins;
        if (!bon) std::printf("  servie, ou mal dite : %s\n", x.quoi);
        CHECK(bon);
    }
    {  // a son tour : une fois, puis plus rien
        Partie p(false);
        Compagne c;
        p.b.Dire("agir\tweapon.giveall");
        Joue(p, kLucia, {kEs9});
        p.Images(150);
        CHECK(Dons(kElle) == 87 && Dons(kPed) == 87 && !p.M().EnAttente());
        p.Images(150);
        CHECK(Dons(kElle) == 87);
    }
    for (const char* manque : {"VI_GET_PERSCHAR_CHARACTER_HASH", "_GET_PERSCHAR_INDEX_FROM_PED_INDEX", "VI_GET_SECONDARY_PLAYER_PED", "GET_ENTITY_COORDS"}) {
        Partie p(false);  // une fonction du jeu manque : elle n'est pas appelee, et lui seul est soigne
        Compagne c;
        g_bound.erase(H(manque));
        const int avant = Count(manque);
        p.b.Dire("agir\tplayer.heal");
        CHECK(Count("SET_ENTITY_HEALTH") == 1 && Count(manque) == avant && p.b.Message() == "Soigner : c'est fait." && p.b.Ton() == "ok");
    }
}

// « Soigner » et « Remplir le gilet » : elle aussi, si elle est a cote.
void SoinsADeux() {
    Partie p(false);
    Compagne c;
    float lui = 200.0f, elle = 150.0f;
    g_faux[H("VI_GET_PED_VITAL_MAX")] = [&](const V& a) { return F(a[2] == 1 ? (a[0] == kElle.lo ? elle : lui) : -1.0f); };
    p.b.Dire("agir\tplayer.heal");
    CHECK(p.b.Message() == "Jason et Lucia : soignés." && p.b.Ton() == "ok" && Count("SET_ENTITY_HEALTH") == 2 && Last("SET_ENTITY_HEALTH")->args[0] == kElle.lo);
    p.b.Dire("agir\tplayer.vitals");
    CHECK(p.b.Message() == "Jason et Lucia : gilets remplis." && p.b.Ton() == "ok" && Count("VI_SET_PED_VITAL") == 2);
    CHECK(Last("VI_SET_PED_VITAL")->args == (V{kElle.lo, kElle.hi, F(150.0f), 1}));
    elle = -1.0f;  // elle n'en porte pas : comme avant
    p.b.Dire("agir\tplayer.vitals");
    CHECK(p.b.Message() == "Remplir le gilet : c'est fait." && Count("VI_SET_PED_VITAL") == 3);
    lui = -1.0f;
    p.b.Dire("agir\tplayer.vitals");
    CHECK(p.b.Message().rfind("Tu ne portes pas de gilet", 0) == 0 && Count("VI_SET_PED_VITAL") == 3);
    elle = 150.0f;  // elle en porte un, pas lui : le sien est rempli, et la phrase le dit
    p.b.Dire("agir\tplayer.vitals");
    CHECK(p.b.Message() == "Lucia : gilet rempli. Toi, tu n'en portes pas : « Gilet pare-balles » t'en met un." && p.b.Ton() == "ok" && Count("VI_SET_PED_VITAL") == 4);
}

// Une des fonctions qui disent le nom de l'autre fait une faute (elles n'ont jamais servi en jeu) : elle est dite une fois, et « Soigner » et
// « Remplir le gilet » continuent pour lui.
void FauteDeLAutre() {
    for (const char* nom : {"_GET_PERSCHAR_INDEX_FROM_PED_INDEX", "VI_GET_PERSCHAR_CHARACTER_HASH"}) {
        std::uint64_t fautes = 0;
        Partie p(false);
        Compagne c;
        g_bound.insert(H("HNH_CALL_FAULTS"));
        g_faux[H("HNH_CALL_FAULTS")] = [&fautes](const V&) { return fautes; };
        g_results.erase(H(nom));
        g_faux[H(nom)] = [&fautes, h = H(nom)](const V&) {  // comme le noyau : une faute, puis plus jamais appelee
            if (g_bound.erase(h)) ++fautes;
            return std::uint64_t{0};
        };
        g_faux[H("VI_GET_PED_VITAL_MAX")] = [](const V& a) { return F(a[2] == 1 ? 200.0f : -1.0f); };
        p.T().Refresh();
        p.b.Dire("agir\tplayer.heal");
        CHECK(fautes == 1 && p.b.Message() == "Soigner : c'est fait." && p.b.Ton() == "ok" && Count("SET_ENTITY_HEALTH") == 1);
        p.b.Image(16);
        CHECK(p.b.Message().rfind("Le jeu a fait une faute", 0) == 0 && !p.b.O("player.heal").arretee && !p.b.O("player.vitals").arretee);
        p.b.Dire("agir\tplayer.heal");
        CHECK(p.b.Message() == "Soigner : c'est fait." && p.b.Ton() == "ok" && Count("SET_ENTITY_HEALTH") == 2 && Last("SET_ENTITY_HEALTH")->args[0] == kPed.lo);
        p.b.Dire("agir\tplayer.vitals");
        CHECK(p.b.Message() == "Remplir le gilet : c'est fait." && p.b.Ton() == "ok" && Count("VI_SET_PED_VITAL") == 1 && fautes == 1);
        g_faux.clear();  // elles tiennent une variable d'ici
    }
}

// Le jeu ne dit pas lequel des deux il joue : lui seul, comme avant, et la liste dit quoi faire pour l'autre.
void SansNom() {
    const auto cache = [] {
        g_results[H("VI_GET_PLAYER_CHARACTER_HASH")] = {0};
        g_results[H("GET_ENTITY_MODEL")] = {0x6B13B6B43F959856ull};
    };
    {
        Partie p(false);
        Compagne c;
        cache();
        p.b.Dire("agir\tweapon.giveall");
        CHECK(p.b.Message() == "Armes : 87 demandées sur 87…" && Dons(kPed) == 87 && !Dons(kElle) && !p.M().EnAttente());
        p.b.Dire("agir\tplayer.heal");
        CHECK(Count("SET_ENTITY_HEALTH") == 1);
    }
    Partie p(false);
    cache();
    p.Allumer();
    p.b.Dire("agir\tweapon.giveall");
    CHECK(p.b.Message() == "Mes armes : 86 armes ajoutées." + kSortir + " Pour l'autre héros, recommence quand tu le joues.");
}

void Tout() {
    LesCases();
    Eteint();
    Allume();
    Changer();
    Touches();
    ChangeDAvis();
    Empeche();
    Refus();
    Coupures();
    Couper();
    Rendre();
    SansDisque();
    Garde();
    Page();
    LesDeux();
    DansLeSac();
    LeRetour();
    LuiSeul();
    BallesDeLAutre();
    Promises();
    ACote();
    SoinsADeux();
    FauteDeLAutre();
    SansNom();
}

}  // namespace arm
