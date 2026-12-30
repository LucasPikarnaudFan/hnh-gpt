// HNH : le gilet pare-balles (samples/trainer/hnh_gilet.hpp), sans le jeu. Inclus par trainer_tests.cpp apres hnh_james_tests.hpp, dont
// il prend la garde-robe imitee.
#pragma once

namespace gil {

using trainer::hnh::Gilet;
using trainer::hnh::Look;
constexpr std::uint32_t kModele = 0x6A000001u, kMien = 0x2A434C52u, kAussi = 0x3CB0712Cu, kPassant = 0x10000001u, kFemme = 0x39FC8BAAu, kDecor = 0x20000002u;

std::uint64_t F(float v) { std::uint32_t b; std::memcpy(&b, &v, 4); return b; }
float Reel(std::uint64_t v) { const auto b = static_cast<std::uint32_t>(v); float f; std::memcpy(&f, &b, 4); return f; }

// Les gilets du jeu en petit : un modele qui porte l'etiquette, deux gilets a lui et un de passant qui en heritent, un de femme, et une
// piece de la meme partie qui ne protege pas. La jauge du torse n'existe qu'avec un gilet, et le jeu l'ouvre pleine en habillant.
struct Vestiaire {
    Fixture fx;
    jam::Penderie j;
    std::map<std::uint32_t, std::uint32_t> sortes{{kMien, Gilet::kHabit}, {kAussi, Gilet::kHabit}, {kFemme, Gilet::kHabit}, {kPassant, 0x0BADBEEFu}};
    float jauge = 0;
    bool existe = false, ouvre = true, surDemande = true;  // la jauge ; le jeu l'ouvre en habillant ; ou quand on la demande
    int demandees = 0;
    std::uint32_t Dessus() const { return j.Element(Gilet::kPartie); }
    bool Protege() const { const std::uint32_t h = Dessus(); return h && h != kDecor; }
    void Ouvrir(bool oui) { existe = oui && Protege(); jauge = existe ? 150.0f : 0.0f; }
    Vestiaire() {
        using V = std::vector<std::uint64_t>;
        const std::uint32_t qui = trainer::hnh::garde::kQui, homme = trainer::hnh::garde::kHomme, femme = trainer::hnh::garde::kFemme;
        j.Ajoute(kModele, Gilet::kPartie, {{Gilet::kProtege, Gilet::kTactique}});
        for (const std::uint32_t h : {kMien, kAussi, kPassant}) Fils(h, {{qui, homme}});
        Fils(kFemme, {{qui, femme}});
        j.Ajoute(kDecor, Gilet::kPartie, {{qui, homme}, {Gilet::kProtege, 0x12345678u}});
        g_faux[H("HNH_ITEM_TYPE")] = [this](const V& a) -> std::uint64_t { const auto i = sortes.find(static_cast<std::uint32_t>(a[0])); return i == sortes.end() ? 0 : i->second; };
        g_faux[H("VI_GET_PED_VITAL_MAX")] = [this](const V& a) { return F(existe && a[2] == 1 ? 150.0f : -1.0f); };
        g_faux[H("VI_GET_PED_VITAL")] = [this](const V& a) { return F(existe && a[2] == 1 ? jauge : -1.0f); };
        g_faux[H("VI_SET_PED_VITAL")] = [this](const V& a) -> std::uint64_t {
            CHECK(existe && static_cast<std::uint32_t>(a[3]) == 1);  // jamais une jauge qui n'existe pas, jamais une autre
            jauge = Reel(a[2]);
            return 0;
        };
        g_faux[H(Gilet::kRefaire)] = [this](const V& a) -> std::uint64_t {
            CHECK(static_cast<std::uint32_t>(a[2]) == 0xA15C4005u);
            ++demandees;
            Ouvrir(surDemande);
            return 0;
        };
        const auto poser = g_faux[H("HNH_LOOK_PLACE")];
        g_faux[H("HNH_LOOK_PLACE")] = [this, poser](const V& a) -> std::uint64_t {
            const std::uint64_t rc = poser(a);
            if (rc == 1) Ouvrir(ouvre);
            return rc;
        };
        Images(13, 250);
        Images(14);
    }
    void Fils(std::uint32_t h, const jam::Penderie::Mots& mots) {
        j.Ajoute(h, Gilet::kPartie, mots);
        j.base.back().parent = kModele;
    }
    void Images(int combien, std::uint32_t ms = 16) { for (int k = 0; k < combien; ++k) fx.Frame(ms); }
    void Poser() { fx.Frame(); fx.Frame(600); fx.Frame(); fx.Frame(300); }
    bool Clic(const char* id) { return fx.t.Activate(id); }
    bool Dit(const std::string& phrase) const { return fx.t.Notice() == phrase; }
};

// Mettre, remplir, enlever : et seulement ce qui a ete relu est dit.
void Mettre() {
    Vestiaire v;
    CHECK(trainer::HashName32("armortorso") == Gilet::kPartie && trainer::HashName32("tactical_armortorso") == Gilet::kTactique &&
          trainer::HashName32("standard_player_armour") == Gilet::kReglage);
    CHECK(v.Dessus() == 0 && v.Clic("care.armor") && v.Dit("Gilet : un instant…") && v.j.ouvertes == 1);
    CHECK(v.Clic("care.armor") && v.Dit("Gilet : attends la fin du changement d'avant.") && v.j.ouvertes == 1);
    v.Poser();
    // celui qu'il peut avoir a lui, pas celui du passant dont le numero vient avant ; ni le modele, ni celui de femme, ni la piece sans protection
    CHECK(v.Dessus() == kMien && v.jauge == 150.0f && v.demandees == 0 && v.j.poses == 1 && v.j.ouvertes == 0);
    CHECK(v.Dit("Gilet : tu en portes un, protection 150 sur 150."));
    CHECK(Count("VI_SET_PED_VITAL") > 0 && Last("VI_SET_PED_VITAL")->args == (std::vector<std::uint64_t>{kPed.lo, kPed.hi, F(150.0f), 1}));
    // touche par des balles : le meme bouton, et « Remplir le gilet », remontent la jauge sans le rhabiller
    v.jauge = 40.0f;
    CHECK(v.Clic("care.armor") && v.jauge == 150.0f && v.j.poses == 1 && v.Dit("Gilet : tu en portes un, protection 150 sur 150."));
    v.jauge = 10.0f;
    CHECK(v.Clic("player.vitals") && v.jauge == 150.0f);
    // enlever
    CHECK(v.Clic("care.armoroff") && v.Dit("Gilet : un instant…"));
    v.Poser();
    CHECK(v.Dessus() == 0 && !v.existe && v.Dit("Gilet : enlevé.") && v.j.ouvertes == 0);
    CHECK(v.Clic("care.armoroff") && v.Dit("Gilet : rien à enlever, tu n'en portes pas."));
    // « Tout comme avant » l'enleve aussi : c'est un vetement comme les autres
    CHECK(v.Clic("care.armor"));
    v.Poser();
    CHECK(v.Dessus() == kMien && v.Clic("look.allback"));
    v.Poser();
    CHECK(v.Dessus() == 0 && v.j.Comme());
}

// Le jeu refuse un gilet : le suivant ; il les refuse tous : c'est dit, et rien ne reste ouvert.
void Refus() {
    {
        Vestiaire v;
        v.j.refuse = kMien;
        CHECK(v.Clic("care.armor"));
        v.Poser();
        v.Poser();
        CHECK(v.Dessus() == kAussi && v.jauge == 150.0f && v.Dit("Gilet : tu en portes un, protection 150 sur 150.") && v.j.ouvertes == 0);
    }
    {
        Vestiaire v;
        v.j.accepte = false;
        CHECK(v.Clic("care.armor"));
        v.Images(8);
        CHECK(v.Dessus() == 0 && v.Dit("Gilet : le jeu ne veut pas le mettre maintenant. Réessaie dans un instant.") && v.j.ouvertes == 0 && v.j.poses == 0);
        // le refus passe, le bouton remarche
        v.j.accepte = true;
        CHECK(v.Clic("care.armor"));
        v.Poser();
        CHECK(v.Dessus() == kMien && v.jauge == 150.0f);
    }
    {
        Vestiaire v;  // aucun gilet charge pour lui : ni celui de femme, ni la piece qui ne protege pas
        for (const std::uint32_t h : {kMien, kAussi, kPassant}) v.j.Retire(h);
        CHECK(v.Clic("care.armor") && v.Dit("Gilet : le jeu n'a pas de gilet prêt pour ce personnage. Réessaie ailleurs, ou plus tard.") && v.j.ouvertes == 0);
        v.Poser();
        CHECK(v.Dessus() == 0 && v.jauge == 0.0f);
    }
}

// Le gilet est mis, mais la jauge ne s'ouvre pas toute seule : la demande des scripts du jeu, une fois ; puis la verite.
void Jauge() {
    {
        Vestiaire v;
        v.ouvre = false;
        CHECK(v.Clic("care.armor"));
        v.Poser();
        CHECK(v.Dessus() == kMien && v.demandees == 0 && v.Dit("Gilet : un instant…"));
        v.Images(10, 250);
        CHECK(v.demandees == 1 && v.jauge == 150.0f && v.Dit("Gilet : tu en portes un, protection 150 sur 150."));
    }
    {
        Vestiaire v;
        v.ouvre = v.surDemande = false;
        CHECK(v.Clic("care.armor"));
        v.Poser();
        v.Images(24, 250);
        CHECK(v.demandees == 1 && v.Dessus() == kMien && Count("VI_SET_PED_VITAL") == 0);
        CHECK(v.Dit("Gilet : il est mis, mais le jeu ne veut pas ouvrir la jauge de protection. Réessaie dans un instant."));
        // il en porte un : le bouton ne le rhabille pas, il redemande la jauge
        v.surDemande = true;
        const int poses = v.j.poses;
        CHECK(v.Clic("care.armor"));
        v.Images(10, 250);
        CHECK(v.j.poses == poses && v.demandees == 2 && v.jauge == 150.0f && v.Dit("Gilet : tu en portes un, protection 150 sur 150."));
    }
    {
        Vestiaire v;  // l'autre heros prend la place : plus rien n'est demande ni dit pour le premier
        v.ouvre = false;
        CHECK(v.Clic("care.armor"));
        v.Poser();
        g_results[H("PLAYER_PED_ID")] = {0x7777, 0x8888};
        v.Images(24, 250);
        CHECK(v.demandees == 0 && Count("VI_SET_PED_VITAL") == 0 && !v.Dit("Gilet : tu en portes un, protection 150 sur 150."));
    }
}

// En anglais ; et la fenetre montre un refus comme un refus.
void Mots() {
    Vestiaire v;
    v.fx.t.SetEnglish(true);
    CHECK(v.Clic("care.armoroff") && v.Dit("Body armour: nothing to take off, you are not wearing one."));
    CHECK(v.Clic("care.armor") && v.Dit("Body armour: one moment…"));
    v.Poser();
    CHECK(v.Dit("Body armour: you are wearing one, protection 150 of 150."));
    v.fx.t.SetEnglish(false);
    fen::Banc b;
    b.O("care.pick");
    b.Dire("agir\tcare.armor");
    CHECK(b.Message() == "Gilet : pas encore prêt, réessaie dans un instant." && b.Ton() == "non");
}

void Tout() {
    Mettre();
    Refus();
    Jauge();
    Mots();
}

}  // namespace gil
