// HNH : la tete de Jason avec l'allure de James Lee, les visages de passants, et la vraie tete (samples/trainer/hnh_james.hpp), sans le jeu.
// Inclus par trainer_tests.cpp apres hnh_james_tests.hpp, dont il prend la garde-robe imitee.
#pragma once

namespace vis {

using namespace jam;
using trainer::hnh::Allure;
using trainer::hnh::kVisages;
constexpr std::uint32_t kImposee = 0x0BADF00Du;  // la tete d'une mission
constexpr int kAdulte = 3, kPassant = 13;        // le premier adulte asiatique ; le premier jeune qui ne l'est pas

const trainer::hnh::UnVisage& U(int k) { return kVisages[static_cast<std::size_t>(k - 1)]; }
// Le jeu charge ce visage : sa tete, ses yeux, ses sourcils et ses cils.
void Charge(Partie& p, int k) {
    const auto une = [&](std::uint32_t h, const char* partie) { if (!p.j.Cherche(h)) p.j.Ajoute(h, M(partie)); };
    une(U(k).tetes[0], "heads");
    une(U(k).yeux, "eyes");
    une(U(k).sourcils, "brows");
    une(U(k).cils, "lashes");
}
bool Porte(const Partie& p, int k) {
    return p.j.Element(M("heads")) == U(k).tetes[0] && p.j.Element(M("eyes")) == U(k).yeux && p.j.Element(M("brows")) == U(k).sourcils && p.j.Element(M("lashes")) == U(k).cils;
}
bool ToutJason(const Partie& p) {  // exactement comme au debut, jusqu'aux cils
    return p.j.Comme() && p.j.SaTete();
}
// Le jeu lui met cette tete a la place de la sienne.
void Impose(Partie& p, std::uint32_t tete) {
    for (auto& w : p.j.porte)
        if (w.part == M("heads")) w.item = tete;
}
std::string Montre(Partie& p, const char* id) { return p.O(id).options[static_cast<std::size_t>(p.O(id).i)]; }

// La table : personne en double, les plus ressemblants d'abord ; et des noms qui disent ce que c'est, des passants, et qui ne changent pas de numero.
void Table() {
    std::set<std::uint32_t> tetes, yeux;
    int avant = 0;
    for (const auto& u : kVisages) {
        CHECK(u.tetes[0] && u.yeux && u.sourcils && u.cils && tetes.insert(u.tetes[0]).second && yeux.insert(u.yeux).second);
        CHECK(!u.tetes[1] || tetes.insert(u.tetes[1]).second);
        CHECK(static_cast<int>(u.allure) >= avant && u.tetes[0] != kTete && u.tetes[1] != kTete);
        avant = static_cast<int>(u.allure);
    }
    CHECK(kVisages.size() <= 64 && U(1).tetes[0] == kJeune && U(kAdulte).allure == Allure::Asiatique && U(kPassant).allure == Allure::Jeune);
    Partie p;
    Charge(p, kAdulte);
    p.Images(10, 250);
    p.fx.t.SetJamesFile("");  // rien a lire ni a ecrire
    CHECK(p.Choisir("james.hair", "Coiffure rideau"));
    p.Images(20, 500);
    std::vector<std::string> o = p.O("james.face").options;
    CHECK(o.size() == kVisages.size() + 1 && o[0] == "Jason" && o[1] == "Passant 3 (asiatique)" && o[2] == "Passant 1 (jeune, asiatique), pas ici" &&
          o[3] == "Passant 2 (jeune, asiatique), pas ici");
    CHECK(o.back() == "Passant " + std::to_string(kVisages.size()) + " (jeune), pas ici" && std::set<std::string>(o.begin(), o.end()).size() == o.size());
    trainer::hnh::anglais = true;
    p.Images(30, 100);
    o = p.O("james.face").options;
    CHECK(o[0] == "Jason" && o[1] == "Passer-by 3 (Asian)" && o[2] == "Passer-by 1 (young, Asian), not here" && p.O("james.brows").options[0] == "Those of the face");
    trainer::hnh::anglais = false;
}

// Le bouton et la case ne touchent pas a la tete, meme quand le jeu a tous les visages de passants sous la main (29 decembre : « laisse la tete
// de jason »).
void Bouton() {
    for (const int comment : {0, 1, 2}) {  // le bouton, la case, la case cochee par le launcher
        Partie p;
        for (int k = 1; k <= static_cast<int>(kVisages.size()); ++k) Charge(p, k);
        p.fx.t.FromLauncher(comment == 2);
        CHECK(comment ? p.fx.t.Set("look.james", true) : p.fx.t.Activate("james.wear"));
        p.fx.t.FromLauncher(false);
        p.Images(200, 500);
        CHECK(p.j.Allure() && p.j.SaTete() && p.j.poses == 1 && p.j.ouvertes == 0 && p.O("james.face").i == 0);
        CHECK(p.fx.t.Activate("james.wear"));  // un deuxieme clic ne refait rien
        p.Images(20, 300);
        CHECK(p.j.Allure() && p.j.SaTete() && p.j.poses == 1 && p.Dit("déjà mis"));
        CHECK(p.fx.t.Activate("james.back"));
        p.Images(60, 500);
        CHECK(ToutJason(p) && p.j.poses == 2 && p.O("james.face").i == 0);
    }
}

// Le visage choisi n'est pas la : c'est dit une seule fois, et il se met des que le jeu l'a. Un autre passant ne prend jamais sa place.
// « Tout comme avant » annule l'attente, meme de la page des tenues.
void Arrive() {
    for (const bool annule : {false, true}) {
        Partie p;
        Charge(p, kPassant);
        CHECK(p.fx.t.Activate("james.wear"));
        p.Images(6, 300);
        CHECK(p.j.Allure() && p.Choisir("james.face", "Passant 2 ("));
        p.Images(30, 60);  // moins de deux secondes, mais des images : le menu refait d'abord ses lignes, une par image
        CHECK(p.j.Allure() && p.j.SaTete() && p.Dit("le visage arrive…") && Montre(p, "james.face") == "Passant 2 (jeune, asiatique), pas ici");
        const std::uint32_t dites = p.fx.t.Notices();
        p.Images(80, 500);
        CHECK(p.fx.t.Notices() == dites && p.j.poses == 1 && p.j.SaTete());
        if (annule) {
            CHECK(p.fx.t.Activate("look.allback"));
            p.Images(6, 300);
        }
        Charge(p, 1);
        p.Images(60, 500);
        CHECK(p.j.SaTete());
        Charge(p, 2);
        p.Images(60, 500);
        CHECK(annule ? ToutJason(p) : p.j.Allure() && Porte(p, 2) && p.Dit("c'est mis"));
    }
    Partie p;  // sans l'allure : la barbe s'en va avec la tete de Jason, les habits restent
    CHECK(p.Choisir("james.face", "Passant 15 ("));
    p.Images(3, 400);
    CHECK(p.Dit("le visage arrive…") && p.j.poses == 0 && Montre(p, "james.face") == "Passant 15 (jeune), pas ici");
    Charge(p, 15);
    p.Images(30, 500);
    CHECK(Porte(p, 15) && p.j.Element(M("beard")) == 0 && p.j.Element(M("shirts")) == kChemise && Montre(p, "james.face") == "Passant 15 (jeune)");
}

// Le jeu range le visage porte : l'autre version de la meme personne prend sa place, sans un mot ; sinon celui de Jason, et le visage choisi
// revient des que le jeu l'a de nouveau. Jamais un autre passant, et jamais sans tete.
void Secours() {
    Partie p;
    Charge(p, 1);
    Charge(p, kAdulte);
    p.j.Ajoute(U(1).tetes[1], M("heads"));
    CHECK(p.fx.t.Activate("james.wear"));
    p.Images(6, 300);
    CHECK(p.Choisir("james.face", "Passant 1 ("));
    p.Images(40, 100);
    CHECK(p.j.Allure() && Porte(p, 1));
    const std::uint32_t dites = p.fx.t.Notices();
    p.j.Retire(kJeune);
    p.Images(14, 500);
    CHECK(p.j.Element(M("heads")) == U(1).tetes[1] && p.j.Element(M("eyes")) == U(1).yeux && p.j.Allure() && p.fx.t.Notices() == dites);
    p.j.Retire(U(1).tetes[1]);  // plus aucune : celle de Jason, sans sa barbe tant que l'allure est mise
    p.Images(14, 500);
    CHECK(p.j.SaTete() && p.j.Allure() && p.Dit("celui de Jason revient"));
    p.Images(40, 500);
    CHECK(p.j.SaTete());
    Charge(p, 1);
    p.Images(60, 500);
    CHECK(Porte(p, 1) && p.j.Allure());
    CHECK(p.fx.t.Activate("james.back"));
    p.Images(20, 500);
    CHECK(ToutJason(p));
}

// Une tete refusee par le jeu, puis l'autre version de la meme personne : celle de Jason reste, c'est dit une fois, et on n'essaie personne d'autre.
void Refuse() {
    for (const bool deux : {false, true}) {
        Partie p;
        Charge(p, 1);
        Charge(p, 2);
        if (deux) p.j.Ajoute(U(1).tetes[1], M("heads"));
        p.j.refuse = U(1).tetes[0];
        p.j.refuseAussi = U(1).tetes[1];
        CHECK(p.fx.t.Activate("james.wear"));
        p.Images(6, 300);
        CHECK(p.Choisir("james.face", "Passant 1 ("));
        p.Images(60, 500);
        CHECK(p.j.Allure() && p.j.SaTete() && p.j.poses == 1 && p.O("james.face").i == 0 && p.Dit("le jeu refuse : visage"));
        const int demandes = Count("_0xF3C87E2F9F2FF6B1");
        p.Images(200, 500);
        CHECK(p.j.Allure() && p.j.SaTete() && p.j.poses == 1 && p.j.ouvertes == 0 && Count("_0xF3C87E2F9F2FF6B1") == demandes);
    }
}

// Le jeu impose une tete (une mission, une cinematique) : on la laisse, et le visage choisi revient quand celle de Jason est de retour.
void Mission() {
    for (const bool laCase : {false, true}) {
        Partie p;
        Charge(p, 1);
        p.j.Ajoute(kImposee, M("heads"));
        if (laCase) CHECK(p.fx.t.Set("look.james", true));
        else CHECK(p.fx.t.Activate("james.wear"));
        p.Images(80, 500);
        CHECK(p.j.Allure() && p.Choisir("james.face", "Passant 1 ("));
        p.Images(40, 100);
        CHECK(p.j.Allure() && Porte(p, 1));
        for (int fois = 1; fois <= 5; ++fois) {
            Impose(p, kImposee);
            const int poses = p.j.poses;
            p.Images(100, 500);
            CHECK(p.j.Element(M("heads")) == kImposee && p.j.poses == poses);
            Impose(p, kTete);
            p.Images(100, 500);
            const bool revient = laCase || fois <= 3;
            CHECK(p.j.Element(M("heads")) == (revient ? kJeune : kTete) && p.j.Allure());
            if (!revient) { CHECK(p.Dit("le jeu a repris ce visage.")); break; }
        }
    }
    // pendant la cinematique, rien ne part, meme si le jeu change la tete
    Partie p;
    Charge(p, 1);
    g_results[H("IS_GAMEPLAY_CAM_RENDERING")] = {1};
    CHECK(p.fx.t.Activate("james.wear"));
    p.Images(6, 300);
    CHECK(p.Choisir("james.face", "Passant 1 ("));
    p.Images(30, 500);
    CHECK(Porte(p, 1));
    g_results[H("IS_GAMEPLAY_CAM_RENDERING")] = {0};
    Impose(p, kTete);
    const int poses = p.j.poses, ouvertes = p.j.ouvertes;
    p.Images(60, 500);
    CHECK(p.j.poses == poses && p.j.ouvertes == ouvertes && p.j.Element(M("heads")) == kTete);
    g_results[H("IS_GAMEPLAY_CAM_RENDERING")] = {1};
    p.Images(40, 500);
    CHECK(Porte(p, 1));
    g_results.erase(H("IS_GAMEPLAY_CAM_RENDERING"));
}

// « Toujours cette allure » : une mort, un chargement, un detour par Lucia refont Jason ; le visage qu'il a choisi revient avec les habits. Une
// tete de mission sur ce nouveau Jason n'est pas remplacee.
void Toujours() {
    for (const bool mission : {false, true}) {
        Partie p;
        const auto avant = p.j.porte;
        Charge(p, 1);
        p.j.Ajoute(kImposee, M("heads"));
        CHECK(p.fx.t.Set("look.james", true));
        p.Images(80, 500);
        CHECK(p.j.Allure() && p.j.SaTete() && p.Choisir("james.face", "Passant 1 ("));
        p.Images(40, 100);
        CHECK(p.j.Allure() && Porte(p, 1));
        p.j.porte = avant;
        if (mission) Impose(p, kImposee);
        g_results[H("PLAYER_PED_ID")] = {0x9999, 0x8888};
        p.Images(100, 500);
        CHECK(p.j.Allure() && (mission ? p.j.Element(M("heads")) == kImposee : Porte(p, 1)));
        if (!mission) continue;
        Impose(p, kTete);
        p.Images(60, 500);
        CHECK(Porte(p, 1));
    }
}

// Avec la case, s'il n'est pas charge la ou le jeu refait Jason : celui de Jason en attendant, jamais un autre passant ; puis lui.
void ToujoursLeSien() {
    Partie p;
    const auto avant = p.j.porte;
    Charge(p, 1);
    Charge(p, kPassant);
    CHECK(p.fx.t.Set("look.james", true));
    p.Images(80, 500);
    CHECK(p.j.Allure() && p.Choisir("james.face", "Passant 13 ("));
    p.Images(40, 100);
    CHECK(Porte(p, kPassant));
    p.j.Retire(U(kPassant).tetes[0]);
    p.j.porte = avant;
    g_results[H("PLAYER_PED_ID")] = {0x9999, 0x8888};
    p.Images(100, 500);
    CHECK(p.j.Allure() && p.j.SaTete());
    Charge(p, kPassant);
    p.Images(80, 500);
    CHECK(p.j.Allure() && Porte(p, kPassant));
}

// Une tete que le disque tarde a donner : elle est redemandee toute seule, sans que la phrase se repete ; rien d'autre ne bouge.
void Lent() {
    Disque p;
    Charge(p, 1);
    p.duree[kJeune] = Disque::kJamais;
    CHECK(p.fx.t.Activate("james.wear"));
    p.Images(20, 100);
    CHECK(p.j.Allure() && p.Choisir("james.face", "Passant 1 ("));
    p.Images(200, 500);
    CHECK(p.j.Allure() && p.j.SaTete());
    int phrases = 0;
    for (const std::string& s : g_log) phrases += s.find("Il sera redemandé tout seul") != std::string::npos ? 1 : 0;
    CHECK(phrases == 1);
    p.duree.erase(kJeune);
    p.Images(200, 500);
    CHECK(Porte(p, 1) && p.j.Allure());
}

// « Garder ce visage » : le choix du joueur. Le bouton le mettra, a la partie suivante aussi ; celui de Jason peut se garder.
void Garder() {
    fen::Dossier d;
    {
        Partie p;
        p.fx.t.SetJamesFile(d.Nom() + "hnh_james.txt");
        Charge(p, 1);
        Charge(p, kPassant);
        p.Images(30, 500);
        CHECK(p.Choisir("james.face", "Passant 13 ("));
        p.Images(40, 100);
        CHECK(Porte(p, kPassant) && d.Texte("hnh_james.txt") == "case 0\nchoix 0 1FFA54DC\nclic 1\n");  // ce visage est a lui, meme sans le garder
        CHECK(p.fx.t.Activate("james.keepface") && p.Dit("visage gardé : Passant 13 (jeune). Le bouton et la case le mettront."));
        CHECK(d.Texte("hnh_james.txt") == "case 0\nchoix 13 9C1660EB\nclic 1\n");
        CHECK(p.fx.t.Activate("james.back"));
        p.Images(40, 100);
        CHECK(ToutJason(p) && p.fx.t.Activate("james.wear"));
        p.Images(40, 100);
        CHECK(p.j.Allure() && Porte(p, kPassant));
        // « Jason », puis le bouton, puis un detour par l'autre heros : le visage garde pour le bouton est a lui, il reste
        CHECK(p.Choisir("james.face", "Jason"));
        p.Images(40, 100);
        CHECK(p.j.Element(M("heads")) == kTete && p.fx.t.Activate("james.wear"));
        p.Images(40, 100);
        CHECK(Porte(p, kPassant));
        g_results[H("PLAYER_PED_ID")] = {0x9999, 0x8888};
        p.Images(14, 250);
        p.Images(40, 100);
        CHECK(Porte(p, kPassant));
    }
    {
        Partie p;
        p.fx.t.SetJamesFile(d.Nom() + "hnh_james.txt");
        Charge(p, 1);
        CHECK(p.fx.t.Activate("james.wear"));  // il n'est pas la : les habits d'abord, la tete de Jason en attendant, puis lui
        p.Images(6, 300);
        CHECK(p.j.Allure() && p.j.SaTete() && p.Dit("Le visage arrive…") && Montre(p, "james.face") == "Passant 13 (jeune), pas ici");
        p.Images(60, 500);
        CHECK(p.j.Allure() && p.j.SaTete());
        Charge(p, kPassant);
        p.Images(60, 500);
        CHECK(Porte(p, kPassant));
        CHECK(p.Choisir("james.face", "Jason"));
        p.Images(40, 100);
        CHECK(p.j.Element(M("heads")) == kTete && p.fx.t.Activate("james.keepface") && p.Dit("le bouton laissera la tête comme elle est"));
        CHECK(d.Texte("hnh_james.txt") == "case 0\nchoix 0 1FFA54DC\n" && p.fx.t.Activate("james.wear"));
        p.Images(40, 500);
        CHECK(p.j.Allure() && p.j.SaTete());
    }
    // un ancien fichier, sans « choix » : la tete de Jason, meme si l'ancien menu y avait ecrit un visage et que le jeu l'a sous la main. Le
    // reste de ce fichier sert encore (ici, sans barbe).
    for (const char* ancien : {"case 1\n44D2709F 0 0\n", "case 1\nvisage 0\n44D2709F 0 0\n", "case 1\nvisage 1 014D4878\n44D2709F 0 0\n"}) {
        d.Ecrire("hnh_james.txt", ancien);
        Partie p(d.Nom(), {});
        Charge(p, 1);
        p.Images(80, 500);
        CHECK(p.O("look.james").on && p.j.SaTete() && p.j.Element(M("beard")) == 0 && p.j.Element(M("hair")) == kCheveux && p.O("james.face").i == 0);
        CHECK(p.fx.t.Activate("james.keepface") && p.Dit("le bouton laissera la tête comme elle est"));
    }
    d.Ecrire("hnh_james.txt", "case 1\nchoix 1 014D4878\n44D2709F 0 0\n");  // avec son choix a lui, la case le met
    Partie p(d.Nom(), {});
    Charge(p, 1);
    p.Images(80, 500);
    CHECK(p.O("look.james").on && Porte(p, 1) && p.j.Element(M("beard")) == 0 && p.j.Element(M("hair")) == kCheveux);
}

// Les sourcils : ceux du visage, ou d'autres ; leur teinte se regle a part ; et tout revient.
void LesSourcils() {
    constexpr std::uint32_t kDroits = 0x82FB85BAu;
    Partie p;
    Charge(p, 1);
    Charge(p, kAdulte);
    p.j.Ajoute(kDroits, M("brows"), {{garde::kStyle, M("flat")}});
    p.Images(30, 500);
    CHECK(p.fx.t.Activate("james.wear"));
    p.Images(40, 100);
    CHECK(p.j.SaTete() && p.j.Element(trainer::hnh::kTeinteSourcils) == kSourcilsNoirs);  // l'allure fonce les siens, sans en changer le dessin
    CHECK(p.Choisir("james.face", "Passant 1 ("));
    p.Images(40, 100);
    CHECK(Porte(p, 1) && Montre(p, "james.brows") == "Ceux du visage" && p.Choisir("james.brows", "Sourcils droits"));
    p.Images(40, 100);
    CHECK(p.j.Element(M("brows")) == kDroits && p.j.Element(M("heads")) == kJeune && p.j.Element(M("eyes")) == U(1).yeux && Montre(p, "james.brows").rfind("Sourcils droits", 0) == 0);
    CHECK(p.Choisir("james.face", "Passant 3 ("));  // un autre visage garde les sourcils choisis
    p.Images(40, 100);
    CHECK(p.j.Element(M("heads")) == U(kAdulte).tetes[0] && p.j.Element(M("brows")) == kDroits);
    CHECK(p.Choisir("james.brows", "Ceux du visage"));
    p.Images(40, 100);
    CHECK(Porte(p, kAdulte) && p.O("james.brows").i == 0);
    CHECK(p.Choisir("james.browtint", "Teinte des sourcils (comme avant)"));
    p.Images(40, 100);
    CHECK(p.j.Element(trainer::hnh::kTeinteSourcils) == kTeinteDuSien && p.Choisir("james.browtint", "Teinte rose"));
    p.Images(40, 100);
    CHECK(p.j.Element(trainer::hnh::kTeinteSourcils) == kSourcilsRoses);
    CHECK(p.fx.t.Activate("james.back"));
    p.Images(40, 100);
    CHECK(ToutJason(p));
    CHECK(p.Choisir("james.brows", "Sourcils droits"));  // sur le visage de Jason aussi
    p.Images(40, 100);
    CHECK(p.j.Element(M("brows")) == kDroits && p.j.Element(M("heads")) == kTete && p.j.Element(M("beard")) == kBarbe && p.Choisir("james.brows", "Ceux du visage"));
    p.Images(40, 100);
    CHECK(ToutJason(p));
}

// Des sourcils choisis que le jeu refuse avec un visage : le visage se met quand meme, avec les siens.
void SourcilsRefuses() {
    constexpr std::uint32_t kDroits = 0x82FB85BAu;
    Partie p;
    Charge(p, 1);
    p.j.Ajoute(kDroits, M("brows"), {{garde::kStyle, M("flat")}});
    CHECK(p.Choisir("james.hair", "Coiffure rideau"));  // un changement relit la garde-robe : la ligne des sourcils a les nouveaux
    p.Images(40, 100);
    CHECK(p.Choisir("james.brows", "Sourcils droits"));
    p.Images(40, 100);
    CHECK(p.j.Element(M("brows")) == kDroits && p.j.Element(M("heads")) == kTete);
    for (auto& w : p.j.porte)
        if (w.item == kDroits) w.item = kSourcils;  // le jeu a remis les siens, et n'en veut plus d'autres
    p.j.refuse = kDroits;
    CHECK(p.Choisir("james.face", "Passant 1 ("));
    p.Images(40, 500);
    CHECK(Porte(p, 1) && p.j.ouvertes == 0);
}

// Une autre tete prise dans la liste generale : c'est elle qui reste.
void ListeGenerale() {
    constexpr std::uint32_t kAutre = 0x00ABCDEFu;
    Partie p;
    Charge(p, 1);
    p.j.Ajoute(kAutre, M("heads"));
    p.Images(30, 500);
    CHECK(p.fx.t.Activate("james.wear"));
    p.Images(40, 100);
    CHECK(p.Choisir("james.face", "Passant 1 ("));
    p.Images(40, 100);
    CHECK(Porte(p, 1) && p.Choisir("look.part", "Tête"));
    trainer::Feature& f = p.O("look.item");
    bool mise = false;
    for (std::size_t k = 0; k < f.options.size() && !mise; ++k) {
        f.i = static_cast<int>(k);
        CHECK(p.fx.t.Activate("look.wear"));
        p.Images(6, 300);
        mise = p.j.Element(M("heads")) == kAutre;
    }
    CHECK(mise);
    p.Images(60, 500);
    CHECK(p.j.Element(M("heads")) == kAutre && p.O("james.face").i == 0);
}

// ------------------------------------------------------------- la vraie tete de James Lee
// Le moteur la donne, au lancement, a celle de Jason ; le launcher l'annonce dans un petit fichier a cote du menu (« 1 »). Le menu ne la voit
// pas : il ote la barbe en relief, met les cheveux et les teintes, et ne met aucune autre tete.
bool AvecLaVraie(const Partie& p) {  // ses habits a lui, sa tete, sans barbe, la frange, les teintes sombres
    return p.j.SaTete() && p.j.Element(M("beard")) == 0 && p.j.Element(M("hair")) == kRideau && p.j.Element(M("haircolor")) == kRouge &&
           p.j.Element(trainer::hnh::kTeinteSourcils) == kSourcilsNoirs && p.j.Element(M("shirts")) == kChemise && p.j.Element(M("sweatshirts")) == 0 &&
           p.j.Element(M("pants")) == kPantalon && p.j.Element(M("necklaces")) == 0 && p.j.Element(M("shoes")) == kSouliers;
}
// Ce fichier : « 1 », avec ou sans fin de ligne. Absent, vide ou autre chose : rien de tout cela.
void Annonce() {
    fen::Dossier d;
    const std::string chemin = d.Nom() + "hnh_tete.txt";
    CHECK(!trainer::hnh::James::Annoncee(chemin));
    for (const char* oui : {"1", "1\n", "1\r\n", "1 ", "\xEF\xBB\xBF" "1\r\n"}) {
        d.Ecrire("hnh_tete.txt", oui);
        CHECK(trainer::hnh::James::Annoncee(chemin));
    }
    for (const char* non : {"", "0", "0\r\n", "11", "10", "oui", " 1", "1\n1", "\n", "11111111111111111111111111"}) {
        d.Ecrire("hnh_tete.txt", non);
        CHECK(!trainer::hnh::James::Annoncee(chemin));
    }
    CHECK(!trainer::hnh::James::Annoncee(d.Nom()));  // un dossier de ce nom
    for (const char* sans : {"absent", "", "0", "non"}) {  // et sans elle, exactement comme avant : aucune demande au jeu, rien d'ecrit
        if (std::strcmp(sans, "absent")) d.Ecrire("hnh_tete.txt", sans);
        else std::filesystem::remove(d.ou / "hnh_tete.txt");
        Partie p(d.Nom(), {});
        p.Images(100, 500);
        CHECK(ToutJason(p) && p.j.poses == 0 && Count("_0xF3C87E2F9F2FF6B1") == 0 && d.Texte("hnh_james.txt").empty() && p.O("james.face").options[0] == "Jason");
    }
}
// Elle est la : sans un clic, la barbe part et les cheveux viennent. La tete, les habits et la case ne bougent pas. Rend ce qui s'ecrit sur le
// disque pour pouvoir tout rendre un autre jour.
std::string LaVraieTete(const fen::Dossier& d, std::vector<Look::Piece>& laisse) {
    d.Ecrire("hnh_tete.txt", "1\r\n");
    Partie p(d.Nom(), {});
    const auto debut = p.j.porte;
    Charge(p, 1);
    p.Images(16, 500);
    CHECK(ToutJason(p) && p.j.poses == 0);  // le jeu finit d'abord de l'habiller
    p.Images(40, 500);
    CHECK(AvecLaVraie(p) && p.j.poses == 1 && !p.O("look.james").on && p.O("james.face").i == 0 && p.O("james.face").options[0] == "James Lee (sa vraie tête)");
    p.j.porte.push_back({kBarbe, Look::kBase, M("beard"), 1});  // le jeu lui remet sa barbe : elle repart
    p.Images(10, 500);
    CHECK(AvecLaVraie(p) && p.j.poses == 2);
    CHECK(p.fx.t.Set("look.james", true));  // la case met les habits ; la decocher ne rend qu'eux
    p.Images(10, 500);
    CHECK(p.j.Allure() && p.j.SaTete() && p.j.poses == 3);
    CHECK(p.fx.t.Set("look.james", false));
    p.Images(10, 500);
    CHECK(AvecLaVraie(p) && p.j.poses == 4 && p.Dit("remis comme avant"));
    CHECK(p.Choisir("james.face", "Passant 1 ("));  // une autre tete : seulement s'il la choisit ; et la vraie revient, toujours sans barbe
    p.Images(40, 100);
    CHECK(Porte(p, 1) && p.j.Element(M("hair")) == kRideau && p.fx.t.Activate("james.keepface") && p.Dit("Il servira quand la vraie tête de James Lee ne sera plus là"));
    CHECK(p.Choisir("james.face", "James Lee (sa vraie tête)"));
    p.Images(40, 100);
    CHECK(AvecLaVraie(p) && p.fx.t.Activate("james.keepface") && p.Dit("le bouton laissera la tête comme elle est"));
    p.j.porte = debut;  // une mort : le jeu refait Jason comme au debut, tout se remet
    g_results[H("PLAYER_PED_ID")] = {0x9999, 0x8888};
    p.Images(100, 500);
    CHECK(AvecLaVraie(p));
    const std::string t = d.Texte("hnh_james.txt");
    CHECK(t.rfind("case 0\nchoix 0 1FFA54DC\n44D2709F 0 0\n", 0) == 0 && t.find("clic") == std::string::npos &&
          t.find("\nrendre 44D2709F 1F9F4954 44E21C90 00000000\nrendre 864B03AE E2E1E38B 44E21C90 9109CE55\nrendre 83BC550A 00000000 ") != std::string::npos &&
          t.find(" 504B5756\nrendre BC5D1108 BDBFEF4D 44E21C90 103632D5\n") != std::string::npos);
    laisse = p.j.porte;
    return t;
}
// Elle n'est plus la au lancement suivant, et le jeu a garde ce que le menu avait mis : sa barbe, ses cheveux et ses teintes reviennent seuls.
void SansLaVraie() {
    fen::Dossier d;
    std::vector<Look::Piece> laisse;
    const std::string note = LaVraieTete(d, laisse);
    const auto reste = [&](const char* mots = "rendre") { return d.Texte("hnh_james.txt").find(mots) != std::string::npos; };
    const auto demandes = [] { return Count("_0xF3C87E2F9F2FF6B1"); };
    d.Ecrire("hnh_tete.txt", "0\r\n");
    for (int fois = 0; fois < 2; ++fois) {  // il quitte sans sauvegarder : le jeu le recharge encore sans sa barbe, elle revient encore
        Partie p(d.Nom(), laisse);
        p.Images(16, 500);
        CHECK(AvecLaVraie(p) && p.j.poses == 0);
        p.Images(40, 500);
        CHECK(ToutJason(p) && p.j.poses == 1 && AuJournal("sa barbe et ses cheveux d'avant reviennent"));
        p.Images(200, 500);
        CHECK(ToutJason(p) && p.j.poses == 1 && reste());
    }
    {  // cette fois le jeu l'a garde avec les siens : rien a faire, et la note s'en va
        Partie p(d.Nom(), {});
        p.Images(100, 500);
        CHECK(ToutJason(p) && demandes() == 0 && !reste() && d.Texte("hnh_james.txt").rfind("case 0\n", 0) == 0);
    }
    {  // le jeu refuse la barbe : le reste revient, elle est redemandee trois fois en tout, pas plus
        d.Ecrire("hnh_james.txt", note);
        Partie p(d.Nom(), laisse);
        p.j.refuse = kBarbe;
        p.Images(200, 500);
        CHECK(p.j.Element(M("beard")) == 0 && p.j.Element(M("hair")) == kCheveux && p.j.Element(M("haircolor")) == 0 && reste() && p.j.ouvertes == 0);
        const int avant = demandes();
        p.Images(200, 500);
        CHECK(demandes() == avant);
    }
    {  // il est passe chez le coiffeur du jeu entre-temps : cette coupe-la reste
        d.Ecrire("hnh_james.txt", note);
        auto coiffe = laisse;
        for (auto& w : coiffe)
            if (w.part == M("hair")) w.item = kFemme;
        Partie p(d.Nom(), coiffe);
        p.Images(80, 500);
        CHECK(p.j.Element(M("hair")) == kFemme && p.j.Element(M("beard")) == kBarbe && p.j.Element(M("haircolor")) == 0);
    }
    {  // il choisit lui-meme une coupe avant que tout revienne, la meme que celle du menu : elle reste, au lancement d'apres aussi
        d.Ecrire("hnh_james.txt", note);
        std::vector<Look::Piece> sienne;
        {
            Partie p(d.Nom(), laisse);
            CHECK(p.O("james.hair").options[0] == "Coupe en brosse (comme avant)" && p.Choisir("james.hair", "Coiffure rideau"));
            p.Images(80, 500);
            CHECK(p.j.Element(M("hair")) == kRideau && p.j.Element(M("beard")) == kBarbe && p.j.Element(M("haircolor")) == 0);
            CHECK(!reste("rendre 864B03AE") && reste("rendre 44D2709F"));
            sienne = p.j.porte;
        }
        Partie p(d.Nom(), sienne);
        p.Images(100, 500);
        CHECK(p.j.Element(M("hair")) == kRideau && p.j.Element(M("beard")) == kBarbe && demandes() == 0 && !reste());
    }
    {  // la case est cochee : elle garde l'allure ; la decocher rend ce qu'il avait avant la vraie tete
        d.Ecrire("hnh_james.txt", "case 1" + note.substr(6));
        Partie p(d.Nom(), laisse);
        p.Images(100, 500);
        CHECK(p.O("look.james").on && p.j.Allure() && p.j.SaTete() && reste());
        CHECK(p.fx.t.Set("look.james", false));
        p.Images(20, 500);
        CHECK(ToutJason(p) && reste());
    }
}
// Avec elle : « Tout comme avant » rend la barbe jusqu'au prochain lancement ; un visage de passant garde, ou deja porte, ne prend pas sa place.
void AutourDeLaVraie() {
    {
        fen::Dossier d;
        d.Ecrire("hnh_tete.txt", "1");
        Partie p(d.Nom(), {});
        p.Images(60, 500);
        CHECK(AvecLaVraie(p) && p.fx.t.Activate("james.back"));
        p.Images(100, 500);
        CHECK(ToutJason(p) && p.j.poses == 2);
        CHECK(p.fx.t.Activate("james.wear"));
        p.Images(10, 500);
        CHECK(p.j.Allure() && p.j.SaTete());
        p.j.porte.push_back({kBarbe, Look::kBase, M("beard"), 1});  // elle la tient de nouveau
        p.Images(10, 500);
        CHECK(p.j.Allure());
    }
    {  // le launcher coche aussi la case : une seule demande pour tout
        fen::Dossier d;
        d.Ecrire("hnh_tete.txt", "1");
        Partie p(d.Nom(), {});
        Charge(p, 1);
        p.fx.t.FromLauncher(true);
        CHECK(p.fx.t.Set("look.james", true));
        p.fx.t.FromLauncher(false);
        p.Images(100, 500);
        CHECK(p.j.Allure() && p.j.SaTete() && p.j.poses == 1);
    }
    for (const bool vraie : {true, false}) {
        fen::Dossier d;
        d.Ecrire("hnh_james.txt", "case 1\nchoix 1 014D4878\nclic 1\n");
        d.Ecrire("hnh_tete.txt", vraie ? "1" : "0");
        std::vector<Look::Piece> porte = Penderie().porte;
        AvecLeJeune(porte);
        Partie p(d.Nom(), porte);
        Charge(p, 1);
        p.Images(100, 500);
        CHECK(p.j.Allure() && (vraie ? p.j.SaTete() && p.O("james.face").i == 0 : Porte(p, 1)));
        CHECK(p.fx.t.Activate("james.wear"));
        p.Images(60, 500);
        CHECK(p.j.Allure() && (vraie ? p.j.SaTete() : Porte(p, 1)));
    }
}

void Tout() {
    Table();
    Bouton();
    Arrive();
    Secours();
    Refuse();
    Mission();
    Toujours();
    ToujoursLeSien();
    Lent();
    Garder();
    LesSourcils();
    SourcilsRefuses();
    ListeGenerale();
    Annonce();
    SansLaVraie();
    AutourDeLaVraie();
}

}  // namespace vis
