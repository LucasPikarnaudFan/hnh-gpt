// HNH en ligne, a quatre : le menu Echap et la carte au milieu de la partie. « le jeu se freeze pendant un echap » (31 decembre, 13:52:28 et 13:54:37).
// Inclus par hnh_online_quatre_tests.hpp, apres les corps, dont il prend la sortie de la soiree. Voir Monde::Echap et Monde::Arreter.
#pragma once

namespace quatre {

inline int NiveauDuBanc() {
    const char* v = std::getenv("HNH_PAUSE_EN_LIGNE");
    return v && *v >= '0' && *v <= '2' && !v[1] ? *v - '0' : 2;
}
// Le noyau de la 1.16.0 n'a pas la garde : le monde s'y arrete comme dans une partie seul, et il faut seulement en revenir proprement.
inline bool GardeAuBanc(int niveau) { return PassageDuBanc() != Passage::kAlterne && NiveauDuBanc() >= niveau; }
inline const Etre* CopieDe(Soiree& s, int chez, int qui) { return s.P(chez).monde.Lui(s.Vue(chez).pantin[qui]); }
inline float Ecart(const V3& a, const V3& b) { return ve::Long(ve::Moins(a, b)); }
// Chez les trois autres : il est la, debout, visible, et son etat dit « en pause », ou ne le dit plus.
bool EnPauseChezLesAutres(Soiree& s, int qui, bool attendu, const char* ou) {
    bool bon = true;
    for (int k = 0; k < kPcs; ++k) {
        if (k == qui || !s.P(k).partie.Dedans()) continue;
        const Etre* e = CopieDe(s, k, qui);
        const bool dit = (s.Vue(k).etat[qui].drapeaux & HNH_PAUSE) != 0;
        if (e && e->visible && e->alpha == 255 && !e->mort && dit == attendu) continue;
        std::printf("  a quatre, %s : chez le joueur %d, le joueur %d est %s, et son etat dit %s\n", ou, k + 1, qui + 1, !e ? "absent" : e->mort ? "mort" : e->visible && e->alpha == 255 ? "visible" : "invisible", dit ? "en pause" : "au jeu");
        bon = false;
    }
    return bon;
}
void QuatreDebout(Soiree& s) {
    Arrivent(s);
    s.Poser(0, {104, 90, 30}), s.Poser(1, {100, 84, 30}), s.Poser(2, {110, 92, 30}), s.Poser(3, {96, 92, 30});
    for (int k = 0; k < kPcs; ++k) s.Joueur(k).cap = 0;
    s.Passe(3000);
    CHECK(s.Pareil("avant Echap") && s.Fautes("avant Echap"));
}

// Je lis ma carte huit secondes au milieu des autres. Mon personnage reste sur place, le monde continue chez moi et chez eux.
void EchapEnMarchant() {
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    QuatreDebout(s);
    Monde& m = s.P(0).monde;
    s.P(0).marche = 1.5f, s.P(1).marche = 1.5f, s.P(1).tourne = 0.2f;
    s.Passe(1500);
    const std::uint32_t horloge = m.horloge;
    m.Echap(true);
    s.Passe(400);
    const V3 moi = s.Joueur(0).pos;
    const Etre* lui = CopieDe(s, 0, 1);
    CHECK(lui);
    const V3 la = lui ? lui->pos : V3{};
    s.Passe(7600);
    const bool garde = GardeAuBanc(1);
    if (garde) {
        CHECK(!m.arret);                             // le monde ne s'est pas arrete
        CHECK(m.horloge - horloge > 7500);
        CHECK(Ecart(s.Joueur(0).pos, moi) < 0.3f);   // le joueur lit sa carte : son personnage n'a pas bouge
        lui = CopieDe(s, 0, 1);
        CHECK(lui && Ecart(lui->pos, la) > 3);       // et son ami a continue de marcher sous ses yeux
        CHECK(s.Pareil("Echap ouvert"));
    }
    CHECK(EnPauseChezLesAutres(s, 0, true, "Echap ouvert"));
    s.P(1).marche = s.P(1).tourne = 0;
    m.Echap(false);
    s.Passe(2000);
    CHECK(EnPauseChezLesAutres(s, 0, false, "Echap ferme"));
    CHECK(Ecart(s.Joueur(0).pos, moi) > 1);          // il remarche aussitot : aucune commande n'est restee coupee
    s.P(0).marche = 0;
    s.Passe(3000);
    CHECK(s.Pareil("Echap ferme") && s.Fautes("Echap ferme"));
    // les autres ecrans du jeu qui arretent le temps
    m.Echap(true, true);
    s.Passe(2500);
    CHECK(m.arret == !GardeAuBanc(2) && EnPauseChezLesAutres(s, 0, true, "un autre ecran"));
    m.Echap(false);
    s.Passe(3000);
    CHECK(EnPauseChezLesAutres(s, 0, false, "un autre ecran ferme") && s.Pareil("un autre ecran ferme") && s.Fautes("un autre ecran"));
    // seul dans sa partie, Echap est celui de toujours ; et apres la partie aussi
    for (int k = kPcs - 1; k > 0; --k) s.Quitter(k);
    s.Passe(5000);
    m.Echap(true);
    s.Passe(500);
    CHECK(m.arret);
    m.Echap(false);
    s.Passe(500);
    s.Quitter(0);
    s.Passe(5000);
    m.Echap(true);
    s.Passe(500);
    CHECK(m.arret);
    m.Echap(false);
    s.Passe(500);
    for (int k = 0; k < kPcs; ++k) CHECK(s.Propre(k, "la fin, apres Echap") && s.Fautes("la fin, apres Echap"));
}

// Le monde s'arrete pour de vrai (une sauvegarde, un chargement, ou Echap sans la garde) pendant que les autres vivent : l'un marche, un autre sort et
// revient, le troisieme prend une voiture. Rien n'est ordonne pendant ce temps, et a la reprise il n'y a jamais deux corps du meme ami.
void VraiArret(bool sansPont) {
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    if (sansPont)
        for (auto& p : s.pc) p->monde.absentes.insert(shvi::sdk::EngineHash("HNH_SANS_PAUSE")), p->monde.absentes.insert(shvi::sdk::EngineHash("HNH_PAUSE_ETAT"));
    QuatreDebout(s);
    Monde& m = s.P(0).monde;
    s.P(1).marche = 4;
    s.Poser(3, Porte(s.P(3).monde.etres[10], -1.6f));
    s.Passe(1500);
    m.Arreter(true);
    s.Passe(2000);
    CHECK(EnPauseChezLesAutres(s, 0, true, "un vrai arret"));
    s.Quitter(2);
    s.P(3).monde.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(3000);
    CHECK(s.Rejoindre(2));
    s.P(3).roule = 6;
    s.Passe(3000);
    s.P(1).marche = 0, s.P(3).roule = 0;
    CHECK(EnPauseChezLesAutres(s, 0, true, "un vrai arret, un ami revenu"));  // et celui qui arrive pendant ce temps le voit aussi
    CHECK(m.ordresArretes < 40);  // ce qui etait deja parti dans la meme image, et rien d'autre
    m.Arreter(false);
    int corps = 0;
    for (int n = 0; n < 160; ++n) s.Passe(50), corps = std::max(corps, m.ANous(false));
    CHECK(corps <= kPcs - 1);
    CHECK(EnPauseChezLesAutres(s, 0, false, "apres un vrai arret"));
    CHECK(s.Pareil("apres un vrai arret") && s.Fautes("apres un vrai arret"));
    ToutLeMondeSort(s, "apres un vrai arret");
}

// On ne se met pas a l'abri en ouvrant Echap : un coup compte. Dans un monde arrete, il ne peut pas compter, et il ne revient pas a la reprise.
void CoupsPendantEchap() {
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    QuatreDebout(s);
    s.Poser(0, {104, 90, 30}), s.Poser(1, {105.2f, 90, 30});
    s.Passe(1500);
    Monde& m = s.P(0).monde;
    m.Echap(true);
    s.Passe(1500);
    const int avant = s.Joueur(0).sante;
    s.Frapper(1, 0, 20);
    s.Passe(1500);
    if (GardeAuBanc(1)) CHECK(s.Joueur(0).sante == avant - 20);
    m.Echap(false);
    s.Passe(1500);
    const int apres = s.Joueur(0).sante;
    m.Arreter(true);
    s.Passe(1500);
    s.Frapper(1, 0, 20);
    s.Passe(1500);
    m.Arreter(false);
    s.Passe(2000);
    CHECK(s.Joueur(0).sante == apres);
    CHECK(s.Pareil("des coups pendant Echap") && s.Fautes("des coups pendant Echap"));
}

// Le conducteur ouvre Echap en roulant : il garde sa voiture et son passager. Puis son monde s'arrete pour de vrai : chez les autres, la voiture s'arrete.
void EchapAuVolant() {
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    Arrivent(s);
    Monde& m = s.P(0).monde;
    s.Poser(0, Porte(m.etres[10], -1.6f)), s.Poser(1, Porte(s.P(1).monde.etres[10])), s.Poser(2, {104, 90, 30}), s.Poser(3, {90, 95, 30});
    s.Passe(2000);
    m.Monter(Monde::moi, 10, ve::kVolant);
    s.Passe(1500);
    s.Appuyer(1);
    s.Passe(1500);
    const int n = Dedans(s, 0, ve::kVolant);
    CHECK(n && Dedans(s, 1, 0) == n && s.Pareil("au volant avant Echap") && s.Fautes("au volant avant Echap"));
    if (!n) return;
    s.P(0).roule = 12;
    s.Passe(3000);
    m.Echap(true);
    s.Passe(8000);
    CHECK(Dedans(s, 0, ve::kVolant) == n);
    if (GardeAuBanc(1)) CHECK(ve::Long(m.etres[10].vit) < 3);      // il ne tient plus la pedale : elle s'arrete
    CHECK(s.Pareil("Echap au volant"));
    m.Echap(false);
    s.Passe(3000);
    m.Arreter(true);
    s.Passe(4000);
    for (int k = 1; k < kPcs; ++k) {
        const Etre* v = s.P(k).monde.Lui(s.Vue(k).vehicule[n]);
        CHECK(v && ve::Long(v->vit) < 0.5f && Ecart(v->pos, m.etres[10].pos) < 3);  // arretee la ou elle est chez lui, et pas plus loin sur sa lancee
    }
    CHECK(EnPauseChezLesAutres(s, 0, true, "un vrai arret au volant"));
    m.Arreter(false);
    s.Passe(4000);
    s.P(0).roule = 0;
    s.Passe(3000);
    CHECK(Dedans(s, 0, ve::kVolant) == n && s.Pareil("apres Echap au volant") && s.Fautes("Echap au volant"));
    ToutLeMondeSort(s, "apres Echap au volant");
}

// J'attends un ami, seul dans ma partie, menu Echap ouvert : le jeu est en pause, comme toujours. Il arrive : mon monde repart sans que je ferme rien, et il me
// voit debout, « en pause ». Trouve par « vie » dans deux soirees au hasard (graines 111 et 120).
void AmiPendantEchap(bool autreEcran) {
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    QuatreDebout(s);
    for (int k = kPcs - 1; k > 0; --k) s.Quitter(k);
    s.Passe(5000);
    Monde& m = s.P(0).monde;
    m.Echap(true, autreEcran);
    s.Passe(3000);
    CHECK(m.arret);  // seul : la pause du jeu
    CHECK(s.Rejoindre(1));
    s.P(1).marche = 1.5f, s.P(1).tourne = 0.2f;
    s.Passe(3000);
    const bool garde = GardeAuBanc(autreEcran ? 2 : 1);
    CHECK(m.arret == !garde);
    CHECK(EnPauseChezLesAutres(s, 0, true, "un ami arrive pendant Echap"));
    const V3 la = CopieDe(s, 0, 1) ? CopieDe(s, 0, 1)->pos : V3{};
    s.Passe(3000);
    if (garde) CHECK(CopieDe(s, 0, 1) && Ecart(CopieDe(s, 0, 1)->pos, la) > 1);  // je le vois arriver et marcher derriere mon menu
    CHECK(m.ordresArretes < 40);
    s.P(1).marche = s.P(1).tourne = 0;
    m.Echap(false);
    s.Passe(3000);
    CHECK(!m.arret && EnPauseChezLesAutres(s, 0, false, "l'ami est la, Echap ferme"));
    CHECK(s.Pareil("un ami arrive pendant Echap") && s.Fautes("un ami arrive pendant Echap"));
    // Un vrai arret (le jeu enregistre) n'est pas a rendre, meme avec un ami.
    m.Arreter(true);
    s.Passe(1000);
    CHECK(m.arret);
    m.Arreter(false);
    s.Passe(3000);
    ToutLeMondeSort(s, "un ami arrive pendant Echap");
}

// Je choisis une arme quatre secondes dans la roue, a pied puis au volant, a cote d'un ami. Seul, le jeu ralentit alors tout mon monde a 10 % : chez moi mes
// amis trainent, et chez eux c'est moi et ma voiture. Avec la garde du temps (hnh_ralenti.h) rien ne ralentit ; sans elle, on mesure, et tout doit revenir.
void RoueDesArmes(bool sansPont) {
    const auto soiree = std::make_unique<Soiree>();
    Soiree& s = *soiree;
    if (sansPont) s.P(0).monde.absentes.insert(shvi::sdk::EngineHash("HNH_SANS_PAUSE"));
    const bool garde = !sansPont && GardeAuBanc(2);
    Arrivent(s);
    Monde& m = s.P(0).monde;
    s.Poser(0, {104, 90, 30}), s.Poser(1, {106, 90, 30}), s.Poser(2, {110, 92, 30}), s.Poser(3, {96, 92, 30});
    for (int k = 0; k < kPcs; ++k) s.Joueur(k).cap = 0;
    s.Passe(3000);
    int voiture = 0;
    // Ce que fait mon personnage en quatre secondes, et le plus grand ecart entre une copie et l'original : lui chez moi, moi (ou ma voiture) chez lui.
    struct Mesure { float fait = 0, chezMoi = 0, chezLui = 0; std::uint32_t temps = 0; };
    const auto quatreSecondes = [&](bool roue) {
        Mesure r;
        const auto moi = [&]() -> const Etre& { return voiture ? m.etres[10] : s.Joueur(0); };
        const V3 la = moi().pos;
        const std::uint32_t horloge = m.horloge;
        m.RoueDesArmes(roue);
        for (int n = 0; n < 80; ++n) {
            s.Passe(50);
            const Etre *lui = CopieDe(s, 0, 1), *ici = voiture ? s.P(1).monde.Lui(s.Vue(1).vehicule[voiture]) : CopieDe(s, 1, 0);
            CHECK(lui && ici);
            if (lui) r.chezMoi = std::max(r.chezMoi, Ecart(lui->pos, s.Joueur(1).pos));
            if (ici) r.chezLui = std::max(r.chezLui, Ecart(ici->pos, moi().pos));
        }
        r.fait = Ecart(moi().pos, la), r.temps = m.horloge - horloge;
        m.RoueDesArmes(false);
        return r;
    };
    for (const bool auVolant : {false, true}) {
        if (auVolant) {
            s.Poser(0, Porte(m.etres[10], -1.6f));
            s.Passe(1500);
            m.Monter(Monde::moi, 10, ve::kVolant);
            s.Passe(2000);
            voiture = Dedans(s, 0, ve::kVolant);
            CHECK(voiture);
            if (!voiture) return;
            s.P(0).roule = 8;
        } else s.P(0).marche = 1.5f;
        s.P(1).marche = 1.5f;
        s.Passe(2500);
        const Mesure sans = quatreSecondes(false), avec = quatreSecondes(true);
        std::printf("  la roue des armes, %s, %s : le monde avance de %u ms en 4 s, je fais %.1f m au lieu de %.1f ; ecart d'une copie : %.2f m chez moi (%.2f d'habitude), %.2f m chez lui (%.2f)\n",
                    auVolant ? "au volant" : "a pied", garde ? "avec la garde" : "sans la garde", avec.temps, avec.fait, sans.fait, avec.chezMoi, sans.chezMoi, avec.chezLui, sans.chezLui);
        CHECK(m.echelle == 1);
        if (garde) {
            CHECK(avec.temps > 3900 && avec.fait > 0.9f * sans.fait);
            CHECK(avec.chezMoi < sans.chezMoi + 0.3f && avec.chezLui < sans.chezLui + (auVolant ? 1.0f : 0.3f));  // rien ne se voit, ni chez moi ni chez lui
        } else {
            CHECK(avec.temps < 500 && avec.fait < 0.2f * sans.fait);  // le jeu imite ralentit comme le vrai
        }
        s.P(0).marche = s.P(0).roule = s.P(1).marche = 0;
        s.Passe(4000);
        CHECK(s.Pareil("la roue fermee") && s.Fautes("la roue fermee"));
    }
    ToutLeMondeSort(s, "apres la roue des armes");
}

void LaPause() {
    EchapEnMarchant();
    VraiArret(false);
    VraiArret(true);
    CoupsPendantEchap();
    EchapAuVolant();
    AmiPendantEchap(false);
    AmiPendantEchap(true);
    RoueDesArmes(false);
    RoueDesArmes(true);
}

}  // namespace quatre
