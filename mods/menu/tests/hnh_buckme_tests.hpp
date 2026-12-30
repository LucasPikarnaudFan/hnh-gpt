// HNH : le compte BuckMe dans la page Argent (samples/trainer/hnh_buckme.hpp), sans le jeu. Inclus par trainer_tests.cpp, dont il prend le
// portefeuille imite, et par-dessus le compte : un seul pour les deux heros, 500 000 $ au plus tant que sa limite n'est pas enlevee.
#pragma once
#include "../src/games/gta6/hnh_buckme.h"

namespace buc {

using trainer::hnh::Buckme;
static_assert(Buckme::kPremier == shvi::gta6::buckme::kDuJeu && Buckme::kPaliers == shvi::gta6::buckme::kPaliers && shvi::gta6::buckme::kNombres == 3);
static_assert(static_cast<int>(Buckme::Geste::kAjouter) == static_cast<int>(noyau::Geste::kAjouter) && static_cast<int>(Buckme::Geste::kRetirer) == static_cast<int>(noyau::Geste::kRetirer) &&
              static_cast<int>(Buckme::Geste::kMettre) == static_cast<int>(noyau::Geste::kFixer));

struct FauxCompte : FauxPortefeuille {
    static constexpr std::int64_t kLibre = 998'389'999;
    std::int64_t premier = 0, autres = 411432, maxCompte = 500000, coupe = -1;  // le premier palier, les autres ; coupe : le jeu n'en prend pas plus
    std::int32_t etat = 3, refusCompte = 0;
    bool enRetard = false;
    std::int64_t retard = 0;
    std::int64_t Solde() const { return premier + autres; }
    void Bouge(std::int64_t n) {
        if (n < 0) { const std::int64_t la = std::min(-n, premier); premier -= la; autres += n + la; }
        else { const std::int64_t la = std::min(n, (maxCompte > 500000 ? maxCompte - 485000 : 15000) - premier); premier += la; autres += n - la; }
    }
    FauxCompte() {
        g_faux[H("HNH_BUCKME_STATE")] = [this](const V& a) {
            if (etat < 3) return Rend(etat);
            const std::int64_t v[3] = {Solde(), maxCompte, premier};
            CHECK(a[3] == 3);
            std::memcpy(reinterpret_cast<void*>(static_cast<std::uintptr_t>(a[2])), v, sizeof(v));
            return Rend(3);
        };
        g_faux[H("HNH_BUCKME_CHANGE")] = [this](const V& a) {
            if (refusCompte) return Rend(refusCompte);
            const int geste = static_cast<int>(a[2]);
            const std::int64_t n = static_cast<std::int32_t>(a[3]);
            std::int64_t d = geste == 0 ? n : geste == 1 ? -std::min(n, Solde()) : n - Solde();
            if (d > 0) d = std::min(d, maxCompte - Solde());
            if (d > 0 && coupe >= 0) d = std::min(d, coupe);
            if (!d) return Rend(geste == 2 ? noyau::kDeja : geste == 1 ? noyau::kRienARetirer : noyau::kPasEnvoye);
            if (enRetard) retard = d; else Bouge(d);
            return Rend(noyau::kFait);
        };
        const auto poche = g_faux[H("HNH_WALLET_LIMIT")];
        g_faux[H("HNH_WALLET_LIMIT")] = [this, poche](const V& a) {
            const std::uint64_t rc = poche(a);
            if (!refusLimite) maxCompte = a[0] ? kLibre : 500000;  // le noyau regle les deux ensemble
            return rc;
        };
    }
};
using V = FauxSac::V;

void LesBoutons() {
    Fixture fx(true, false);
    FauxCompte j;
    auto images = [&](int ms) { for (int k = 0; k < ms / 100; ++k) fx.Frame(100); };
    auto* ou = fx.t.Find("money.ou");
    CHECK(ou && fx.t.Usable(*ou) && ou->i == 0 && ou->options == (std::vector<std::string>{"BuckMe", "My pocket"}) && fx.t.Tag(*ou) == "NEW");
    // au depart, tout va sur BuckMe ; la poche ne bouge pas
    CHECK(fx.t.Activate("money.1k") && Last("HNH_BUCKME_CHANGE")->args == (V{kPed.lo, kPed.hi, 0, 1000}) && fx.t.Status() == Somme("BuckMe : demandé, + 1 000 $…"));
    images(400);
    CHECK(fx.t.Status() == Somme("BuckMe : 412 432 $ (avant : 411 432 $).") && j.Moi() == 1500 && Count("HNH_ITEM_ADD") == 0);
    CHECK(fx.t.Activate("money.show") && fx.t.Status() == Somme("Argent : 1 500 $, BuckMe 412 432 $."));
    // « En poche » : comme avant, le compte ne bouge pas
    ou->i = 1;
    const int demandes = Count("HNH_BUCKME_CHANGE");
    CHECK(fx.t.Activate("money.1k") && Last("HNH_ITEM_ADD")->args == (V{kPed.lo, kPed.hi, FauxSac::kArgent, 1000}));
    images(400);
    CHECK(fx.t.Status() == Somme("Argent : 2 500 $ (avant : 1 500 $).") && Count("HNH_BUCKME_CHANGE") == demandes && j.Solde() == 412432);
    ou->i = 0;
    // la limite du jeu : ce qui tient entre, le reste est dit ; plein, rien ne part
    CHECK(fx.t.Activate("money.1m"));
    images(400);
    CHECK(fx.t.Status() == Somme("BuckMe : 500 000 $ (avant : 412 432 $). Ton compte est plein : 912 432 $ n'ont pas pu entrer. Coche « Argent sans limite »."));
    const int pleines = Count("HNH_BUCKME_CHANGE");
    CHECK(fx.t.Activate("money.1k") && fx.t.Status() == Somme("Ton compte BuckMe est plein : 500 000 $ au plus. Rien n'a été ajouté. Coche « Argent sans limite »."));
    trainer::hnh::anglais = true;
    CHECK(fx.t.Activate("money.1k") && fx.t.Status() == "Your BuckMe account is full: $500,000 at most. Nothing was added. Tick \"No money limit\".");
    trainer::hnh::anglais = false;
    CHECK(Count("HNH_BUCKME_CHANGE") == pleines);
    // la case : les deux limites s'en vont ensemble, un million passe en entier
    CHECK(fx.t.Set("money.nolimit", true) && j.maxCompte == FauxCompte::kLibre && j.max == FauxPortefeuille::kSans);
    CHECK(fx.t.Activate("money.1m"));
    images(400);
    CHECK(fx.t.Status() == Somme("BuckMe : 1 500 000 $ (avant : 500 000 $).") && j.premier == 1015000);
    // decocher : ce que le compte perdrait est dit d'abord, et rien ne change ; la deuxieme fois le fait
    CHECK(fx.t.Set("money.nolimit", false) && fx.t.Find("money.nolimit")->on && j.maxCompte == FauxCompte::kLibre);
    CHECK(fx.t.Status() == Somme("Sans cette case, ton compte BuckMe perdra 1 000 000 $ en rechargeant. Décoche encore une fois pour le faire quand même…"));
    j.Moi() = 30000;
    fx.t.Find("money.nolimit")->on = true;
    images(21000);
    CHECK(fx.t.Set("money.nolimit", false) && fx.t.Status() == Somme("Un de tes héros a 30 000 $. Sans cette case, le jeu n'en gardera que 20 000 $ en rechargeant. "
                                                                    "Sans cette case, ton compte BuckMe perdra 1 000 000 $ en rechargeant. Décoche encore une fois pour le faire quand même…"));
    CHECK(fx.t.Set("money.nolimit", false) && !fx.t.Find("money.nolimit")->on && j.maxCompte == 500000 && j.Solde() == 1500000);
    // enlever, mettre a
    fx.t.Find("money.amount")->i = 1450000;
    CHECK(fx.t.Activate("money.remove"));
    images(400);
    CHECK(fx.t.Status() == Somme("BuckMe : 50 000 $ (avant : 1 500 000 $).") && Last("HNH_BUCKME_CHANGE")->args == (V{kPed.lo, kPed.hi, 1, 1450000}));
    fx.t.Find("money.amount")->i = 70000;
    CHECK(fx.t.Activate("money.set") && Last("HNH_BUCKME_CHANGE")->args[2] == 2);
    images(400);
    CHECK(fx.t.Status() == Somme("BuckMe : 70 000 $ (avant : 50 000 $).") && fx.t.Activate("money.set") && fx.t.Status() == "BuckMe : c'est déjà le cas.");
}

void LesRefus() {
    Fixture fx(true, false);
    FauxCompte j;
    auto images = [&](int ms) { for (int k = 0; k < ms / 100; ++k) fx.Frame(100); };
    // pas encore ouvert dans l'histoire : rien n'est demande
    j.maxCompte = j.autres = 0;
    CHECK(fx.t.Activate("money.1k") && fx.t.Status() == "Ton compte BuckMe n'est pas encore ouvert dans l'histoire. Choisis « En poche »." && Count("HNH_BUCKME_CHANGE") == 0);
    CHECK(fx.t.Activate("money.show") && fx.t.Status() == Somme("Argent : 1 500 $."));
    j.maxCompte = 500000;
    j.autres = 1000;
    j.etat = noyau::kSacPrete;
    CHECK(fx.t.Activate("money.1k") && fx.t.Status() == "Cette mission te prête un autre sac : recommence quand elle est finie." && Count("HNH_BUCKME_CHANGE") == 0);
    j.etat = 3;
    j.refusCompte = noyau::kAutreJeu;
    CHECK(fx.t.Activate("money.1k") && fx.t.Status() == std::string("BuckMe : ") + trainer::hnh::objets::Raison(noyau::kAutreJeu) + ".");
    // occupe : redemande, puis abandonne apres trois secondes ; une deuxieme demande attend
    j.refusCompte = noyau::kPasEnvoye;
    CHECK(fx.t.Activate("money.1k") && fx.t.Status() == "BuckMe : le jeu est occupé, je réessaie…");
    CHECK(fx.t.Activate("money.1k") && fx.t.Status() == "BuckMe : attends, la demande d'avant n'est pas finie.");
    images(4000);
    CHECK(fx.t.Status() == std::string("BuckMe : ") + trainer::hnh::objets::Raison(noyau::kPasEnvoye) + "." && j.Solde() == 1000);
    CHECK(fx.t.Activate("money.1k"));
    j.refusCompte = 0;
    images(1000);
    CHECK(fx.t.Status() == Somme("BuckMe : 2 000 $ (avant : 1 000 $)."));
    // le jeu n'en prend qu'une partie, ou rien ; une demande partie n'est jamais refaite
    j.coupe = 400;
    int n = Count("HNH_BUCKME_CHANGE");
    CHECK(fx.t.Activate("money.1k"));
    images(3500);
    CHECK(fx.t.Status() == Somme("BuckMe : 2 400 $ (avant : 2 000 $) : le jeu n'a pris que 400 $ sur les 1 000 $ demandés.") && Count("HNH_BUCKME_CHANGE") == n + 1);
    j.coupe = -1;
    j.enRetard = true;
    CHECK(fx.t.Activate("money.1k"));
    images(3500);
    CHECK(fx.t.Status() == Somme("BuckMe : rien n'a changé (2 400 $). Réessaie dans un instant.") && Count("HNH_BUCKME_CHANGE") == n + 2);
    // il paye pendant l'attente : ce n'est pas la reponse du jeu
    CHECK(fx.t.Activate("money.1k"));
    j.autres -= 400;
    images(500);
    CHECK(fx.t.Status() == Somme("BuckMe : demandé, + 1 000 $…"));
    j.Bouge(j.retard);
    images(500);
    CHECK(fx.t.Status() == Somme("BuckMe : 3 000 $ (avant : 2 000 $)."));
    // le noyau ne repond ni oui ni non, ou ne connait pas BuckMe : la poche, comme avant
    j.etat = 0;
    CHECK(fx.t.Activate("money.1k") && Count("HNH_ITEM_ADD") == 1);
    images(400);
    CHECK(fx.t.Status() == Somme("Argent : 2 500 $ (avant : 1 500 $)."));
    for (const char* k : {"HNH_BUCKME_CHANGE", "HNH_BUCKME_STATE"}) g_bound.erase(H(k));
    fx.t.Refresh();
    n = Count("HNH_BUCKME_STATE");
    CHECK(!fx.t.Usable(*fx.t.Find("money.ou")) && fx.t.Activate("money.1k"));
    images(3000);
    CHECK(fx.t.Status() == Somme("Argent : 3 500 $ (avant : 2 500 $).") && Count("HNH_BUCKME_STATE") == n);
}

// « Argent toujours plein » remplit les deux, chacun jusqu'a sa limite ; sans limite, jusqu'a la plus grosse somme vue.
void ToujoursPlein() {
    Fixture fx(true, false);
    FauxCompte j;
    auto images = [&](int ms) { for (int k = 0; k < ms / 100; ++k) fx.Frame(100); };
    images(3000);
    CHECK(Count("HNH_BUCKME_CHANGE") == 0);
    CHECK(fx.t.Set("money.full", true));
    images(1500);
    CHECK(j.Moi() == 20000 && j.Solde() == 500000 && Count("HNH_BUCKME_CHANGE") == 1);
    j.Bouge(-3000);
    images(4500);
    CHECK(j.Solde() == 500000 && Count("HNH_BUCKME_CHANGE") == 2);
    CHECK(fx.t.Set("money.nolimit", true));
    images(4500);
    CHECK(j.Solde() == 500000 && Count("HNH_BUCKME_CHANGE") == 2);  // sans limite : pas un milliard d'un coup
    j.Bouge(700000);
    images(4500);
    j.Bouge(-200000);
    images(4500);
    CHECK(j.Solde() == 1200000 && Count("HNH_BUCKME_CHANGE") == 3 && Last("HNH_BUCKME_CHANGE")->args[3] == 200000);
    CHECK(fx.t.Set("money.full", false));
    j.Bouge(-200000);
    images(4500);
    CHECK(j.Solde() == 1000000);
}

// La fenetre : les deux soldes sur une ligne, le choix, et ce que le fichier garde d'une partie a l'autre.
void LaFenetre() {
    const char* const poche = "hnh_portefeuille.txt";
    const char* const compte = "hnh_buckme.txt";
    {
        fen::Banc b;
        FauxCompte j;
        b.Image(2100);
        b.Image(300);
        CHECK((*b.Ligne("O", "money.show"))[2] == "i" && b.Valeur("money.show") == Somme("1 500 $, BuckMe 411 432 $"));
        CHECK(b.Ligne("O", "money.ou") && (*b.Ligne("O", "money.ou"))[2] == "c" && *b.Ligne("L", "money.ou") == (std::vector<std::string>{"L", "money.ou", "BuckMe", "En poche"}));
        CHECK(b.dossier.Texte(compte).empty());
        b.Dire("regler\tmoney.nolimit\t1");
        b.Dire("regler\tmoney.amount\t2000000");
        b.Dire("agir\tmoney.add");
        b.Image(400);
        CHECK(b.Message() == Somme("BuckMe : 2 411 432 $ (avant : 411 432 $).") && b.Ton() == "ok");
        b.Image(2100);
        b.Image(2100);
        CHECK(b.dossier.Texte(compte) == "premier 2000000\n" && b.dossier.Texte(poche).rfind("sans 1\n", 0) == 0);
        b.Dire("regler\tmoney.ou\t1");
        CHECK(b.O("money.ou").i == 1);
        b.Dire("agir\tmoney.1k");
        b.Image(400);
        CHECK(b.Message() == Somme("Argent : 2 500 $ (avant : 1 500 $)."));
        b.Dire("regler\tmoney.nolimit\t0");  // prevenu
        b.Dire("regler\tmoney.nolimit\t0");
        CHECK(!b.O("money.nolimit").on && b.dossier.Texte(compte) == "premier 0\n");
    }
    const auto relance = [&](std::int64_t premier, auto suite) {
        fen::Banc b;
        FauxCompte j;
        j.max = FauxPortefeuille::kSans;
        j.maxCompte = FauxCompte::kLibre;
        j.premier = premier;
        b.dossier.Ecrire(poche, "sans 1\n");
        b.dossier.Ecrire(compte, "premier 2000000\n");
        b.fx.t.SetWalletFile(b.dossier.Nom() + poche);
        b.fx.t.SetBuckmeFile(b.dossier.Nom() + compte);
        suite(b, j);
    };
    // la limite est partie avant le chargement : tout est la, rien n'est demande
    relance(2000000, [&](fen::Banc& b, FauxCompte& j) {
        for (int k = 0; k < 3; ++k) b.Image(2100);
        CHECK(Count("HNH_BUCKME_CHANGE") == 0 && j.premier == 2000000 && b.dossier.Texte(compte) == "premier 2000000\n");
    });
    // trop tard, le jeu l'a coupe a 15 000 $ tout juste : le menu le redonne, une fois, et le dit
    relance(15000, [&](fen::Banc& b, FauxCompte& j) {
        b.Image(2100);
        b.Image(2100);
        b.Image(400);
        CHECK(Count("HNH_BUCKME_CHANGE") == 1 && j.premier == 2000000 && b.Message() == Somme("BuckMe : 2 411 432 $ (avant : 426 432 $). Ils sont remis, le jeu les avait coupés en chargeant."));
        for (int k = 0; k < 4; ++k) b.Image(2100);
        CHECK(Count("HNH_BUCKME_CHANGE") == 1 && b.dossier.Texte(compte) == "premier 2000000\n");
        j.Bouge(-1990000);  // il depense, meme jusqu'en bas : rien n'est redonne
        for (int k = 0; k < 4; ++k) b.Image(2100);
        CHECK(Count("HNH_BUCKME_CHANGE") == 1 && b.dossier.Texte(compte) == "premier 10000\n");
    });
    // le jeu refuse d'abord : la somme gardee n'est pas oubliee, et elle revient plus tard
    relance(15000, [&](fen::Banc& b, FauxCompte& j) {
        j.refusCompte = noyau::kPasPret;
        for (int k = 0; k < 6; ++k) b.Image(2100);
        CHECK(j.premier == 15000 && b.dossier.Texte(compte) == "premier 2000000\n");
        j.refusCompte = 0;
        for (int k = 0; k < 8; ++k) b.Image(500);
        CHECK(j.premier == 2000000);
    });
    // le sac n'est pas encore rempli : on attend au lieu d'oublier
    relance(0, [&](fen::Banc& b, FauxCompte& j) {
        for (int k = 0; k < 4; ++k) b.Image(2100);
        CHECK(Count("HNH_BUCKME_CHANGE") == 0 && b.dossier.Texte(compte) == "premier 2000000\n" && j.premier == 0);
    });
    // un fichier absurde, ou une case decochee : rien
    for (const char* texte : {"premier -5\n", "premier 99999999999\n", "autre 2000000\n", ""})
        relance(15000, [&](fen::Banc& b, FauxCompte& j) {
            b.dossier.Ecrire(compte, texte);
            b.fx.t.SetBuckmeFile(b.dossier.Nom() + compte);
            for (int k = 0; k < 3; ++k) b.Image(2100);
            CHECK(Count("HNH_BUCKME_CHANGE") == 0 && j.premier == 15000 && b.dossier.Texte(compte) == "premier 15000\n");
        });
}

void Tout() {
    LesBoutons();
    LesRefus();
    ToujoursPlein();
    LaFenetre();
}

}  // namespace buc
