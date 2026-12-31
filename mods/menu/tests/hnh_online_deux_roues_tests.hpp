// HNH en ligne, suite de la 1.16.1 : les motos, les velos et les bateaux. Inclus par hnh_online_quatre_tests.hpp, apres les voitures.
//
// Ils passent par le chemin des voitures, et rien ne disait s'ils y marchent. Chaque scene est vue par les quatre joueurs. Compile aussi avec les voitures de
// la 1.16.1 telles quelles, et y echoue. Ce que le jeu imite suppose est ecrit la ou il l'imite (hnh_online_quatre_tests.hpp, « suite de la 1.16.1 »).
#pragma once

namespace quatre {

// Le meme engin, gare au meme endroit dans les quatre mondes. `qui` : seulement chez lui, les autres le font naitre.
void Garer4(Soiree& s, std::uint64_t id, std::uint64_t modele, const V3& la, float cap = 0, int qui = -1) {
    for (int k = 0; k < kPcs; ++k) if (qui < 0 || k == qui) s.P(k).monde.Naitre(id, true, modele, la, cap), ++s.P(k).debut;
}
const char* NomEngin(std::uint64_t modele) { return modele == kUneMoto ? "une moto" : modele == kUnVelo ? "un velo" : modele == kUnBateau ? "un bateau" : "une voiture"; }
bool UnSeul(Soiree& s, std::uint64_t modele, int combien = 1) {  // chacun en voit autant, ni plus ni moins
    bool bon = true;
    for (int k = 0; k < kPcs; ++k) if (const int n = s.P(k).monde.Voitures(modele); n != combien) {
        std::printf("  deux-roues, chez le joueur %d : %d fois %s au lieu de %d\n", k + 1, n, NomEngin(modele), combien);
        bon = false;
    }
    return bon;
}
void ToutFinir(Soiree& s, const char* ou) {
    for (int k = 0; k < kPcs; ++k) s.P(k).roule = s.P(k).vire = 0;
    s.Passe(1500);
    ToutLeMondeDescend(s);
    CHECK(s.Fautes(ou));
    for (int k = kPcs - 1; k >= 0; --k) s.Quitter(k);
    s.Passe(5000);
    for (int k = 0; k < kPcs; ++k) CHECK(s.Propre(k, ou));
}

// ================================================================== 1. conduire, un passager derriere, descendre
// Il roule dans un virage : les trois autres le voient a sa place, et penche comme lui. `connu` : l'engin est gare chez tous ; sinon il nait chez les autres.
void EnSelle(std::uint64_t modele, bool connu, const Reseau& r) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuDur dur(s);
    Arrivent(s);
    const bool deux = Places(modele) > 0;
    Garer4(s, 40, modele, {100, 130, 30}, 0, connu ? -1 : 1);
    s.Poser(1, {99, 130.2f, 30}), s.Poser(2, {101.3f, 129.5f, 30}), s.Poser(0, {92, 128, 30}), s.Poser(3, {90, 128, 30});
    s.Passe(2500);
    s.P(1).monde.Monter(Monde::moi, 40, ve::kVolant);
    s.Passe(3000);
    for (int k : {0, 2, 3}) CHECK(AuVolantChez(s, k, 1));
    CHECK(MemesPlaces(s, "en selle") && s.Fautes("en selle") && UnSeul(s, modele));
    Brancher(s, r);
    s.Appuyer(2);  // sur un velo, il n'y a pas de deuxieme place : rien ne se passe
    s.Passe(3500);
    CHECK(deux ? Dedans(s, 2, 0) != 0 : !s.Joueur(2).dans);
    CHECK(MemesPlaces(s, "derriere lui") && s.Fautes("derriere lui"));
    s.P(1).roule = 12, s.P(1).vire = 0.5f;
    s.Passe(2000);
    double manque[kPcs] = {}, vrai = 0;
    float loin = 0, aCote = 0;  // de sa place au meme instant ; et de son chemin de la derniere demi-seconde : la, le trajet du reseau ne compte pas
    int vus[kPcs] = {}, fois = 0;
    std::deque<V3> chemin;
    for (int t = 0; t < 5000; ++t) {
        s.Passe(1);
        const Etre& sien = s.P(1).monde.etres[40];
        vrai += std::fabs(sien.roulis), ++fois;
        chemin.push_back(sien.pos);
        if (chemin.size() > 600) chemin.pop_front();
        for (int k : {0, 2, 3}) {
            const Etre* v = SaCopie(s, k, 1);
            if (!v) continue;
            loin = std::max(loin, ve::Long(ve::Moins(v->pos, sien.pos)));
            float d = 1e9f;
            for (const V3& la : chemin) d = std::min(d, ve::Long(ve::Moins(v->pos, la)));
            if (t >= 600) aCote = std::max(aCote, d);
            manque[k] += std::fabs(v->roulis - sien.roulis), ++vus[k];
        }
    }
    double pire = 0;
    for (int k : {0, 2, 3}) pire = std::max(pire, vus[k] ? manque[k] / vus[k] : 9.0);
    std::printf("  deux-roues, %s%s, perte %u : dans le virage il penche de %.0f degres, vu a %.0f degres pres, au pire a %.1f m de sa place et a %.2f m de son chemin\n", NomEngin(modele), connu ? "" : " qui nait chez les autres", r.perte,
                vrai / fois * 57.2958, pire * 57.2958, static_cast<double>(loin), static_cast<double>(aCote));
    // Un trou du script : pendant un quart de seconde, personne ne corrige la copie, et il faut le compter dans son retard. Jamais dans son ecart au chemin.
    CHECK(vrai / fois > 0.45 && pire < 0.14 && loin < (PassageDuBanc() == Passage::kTrous ? 5 + 12 * 0.25f : 5) && aCote < 0.8f);
    for (int k : {0, 2, 3}) CHECK(vus[k] == 5000 && AuVolantChez(s, k, 1));
    s.P(1).roule = 0, s.P(1).vire = 0;
    s.Passe(3000);
    CHECK(MemesPlaces(s, "apres le virage") && s.Fautes("apres le virage") && UnSeul(s, modele));
    if (deux) {
        s.P(2).monde.Descendre(Monde::moi);
        s.Passe(3000);
        CHECK(!s.Joueur(2).dans && MemesPlaces(s, "le passager descend"));
    }
    s.P(1).monde.Descendre(Monde::moi);
    s.Passe(3500);
    CHECK(MemesPlaces(s, "il descend") && s.Fautes("il descend") && UnSeul(s, modele));
    for (int k = 0; k < kPcs; ++k) CHECK(!s.Joueur(k).dans && !s.P(k).monde.chutes);
    ToutFinir(s, "en selle");
}

// ================================================================== 2. le passager prend le guidon
void ChangerDePilote(const Reseau& r) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuDur dur(s);
    Arrivent(s);
    Garer4(s, 40, kUneMoto, {100, 130, 30});
    s.Poser(1, {99, 130.2f, 30}), s.Poser(2, {101.3f, 129.5f, 30}), s.Poser(0, {92, 128, 30}), s.Poser(3, {90, 128, 30});
    s.Passe(2500);
    s.P(1).monde.Monter(Monde::moi, 40, ve::kVolant);
    s.Passe(2500);
    s.Appuyer(2);
    s.Passe(3000);
    CHECK(Dedans(s, 2, 0) && MemesPlaces(s, "a deux dessus"));
    Brancher(s, r);
    s.P(1).roule = 10;
    s.Passe(3000);
    s.P(1).roule = 0;
    s.Passe(2500);
    s.P(1).monde.Descendre(Monde::moi);
    s.Passe(3000);
    CHECK(MemesPlaces(s, "le pilote est descendu"));
    s.P(2).monde.Monter(Monde::moi, 40, ve::kVolant);
    s.Passe(3000);
    for (int k : {0, 1, 3}) CHECK(AuVolantChez(s, k, 2));
    CHECK(MemesPlaces(s, "le passager a pris le guidon"));
    s.Poser(1, Porte(s.P(1).monde.etres[40], 1.2f, -0.4f));
    s.Passe(1500);
    s.Appuyer(1);
    s.Passe(3500);
    CHECK(Dedans(s, 1, 0) && MemesPlaces(s, "l'ancien pilote derriere"));
    s.P(2).roule = 12, s.P(2).vire = -0.4f;
    s.Passe(4000);
    s.P(2).roule = 0, s.P(2).vire = 0;
    s.Passe(3000);
    CHECK(MemesPlaces(s, "apres le changement") && s.Fautes("apres le changement") && UnSeul(s, kUneMoto));
    ToutFinir(s, "changer de pilote");
}

// ================================================================== 3. un pieton sur sa route
// `cote` : de l'axe, en metres. Un velo fait un demi-metre de large : a un metre, il ne touche personne.
void PasserPres(std::uint64_t modele, float allure, float cote, bool touche, const Reseau& r) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuDur dur(s);
    Arrivent(s);
    Garer4(s, 40, modele, {100, 130, 30});
    s.Poser(1, {99, 130.2f, 30}), s.Poser(0, {104, 126, 30}), s.Poser(2, {112, 128, 30}), s.Poser(3, {114, 128, 30});
    s.Passe(2500);
    s.P(1).monde.Monter(Monde::moi, 40, ve::kVolant);
    s.Passe(3000);
    CHECK(AuVolantChez(s, 0, 1) && s.Fautes("avant de passer"));
    Brancher(s, r);
    s.Poser(0, {100 + cote, 160, 30});
    s.Passe(1500);
    const int avant = s.Joueur(0).sante, ecrits = s.P(0).monde.blessures;
    s.P(1).roule = allure;
    const int arret = static_cast<int>(30000 / allure) + 1200;
    for (int t = 0; t < arret + 1500; ++t) { s.Passe(1); if (t == arret) s.P(1).roule = 0; }
    const int perdu = avant - s.Joueur(0).sante;
    std::printf("  deux-roues, %s a %.0f m/s passe a %.1f m d'un ami, perte %u : %d points, %d fois, projete %d fois\n", NomEngin(modele), static_cast<double>(allure), static_cast<double>(cote), r.perte, perdu,
                s.P(0).monde.blessures - ecrits, dur.De(0).projete);
    CHECK(touche ? perdu > 0 && s.P(0).monde.blessures - ecrits == 1 && dur.De(0).projete == 1 : !perdu && !dur.De(0).projete);
    for (int k : {0, 2, 3}) CHECK(AuVolantChez(s, k, 1));
    CHECK(!s.P(1).monde.chutes && s.Fautes("un pieton sur sa route"));
    ToutFinir(s, "passer pres");
}

// ================================================================== 4. un motard percute
// L'ami arrive en voiture derriere lui. Il tombe une fois, perd de la vie une fois, tous le voient a pied, et personne ne le remet en selle. Puis il y remonte.
void MotardPercute(const Reseau& r, bool passif) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s);
    Garer4(s, 40, kUneMoto, {100.2f, 160, 30});
    Garer4(s, 41, kVerte, {100, 130, 30});
    s.Poser(1, {99, 160.2f, 30}), s.Poser(0, {98.4f, 130.4f, 30}), s.Poser(2, {112, 160, 30}), s.Poser(3, {114, 160, 30});
    s.Passe(2500);
    s.P(1).monde.Monter(Monde::moi, 40, ve::kVolant);
    s.P(0).monde.Monter(Monde::moi, 41, ve::kVolant);
    s.Passe(3000);
    CHECK(MemesPlaces(s, "avant le choc") && s.Fautes("avant le choc"));
    if (passif) for (int k = 0; k < kPcs; ++k) s.P(k).partie.Passifs(1u << 1);
    Brancher(s, r);
    s.Passe(1000);
    const int ecrits = s.P(1).monde.blessures;
    s.P(1).roule = 3, s.P(0).roule = 17;
    bool vu[kPcs] = {}, remis = false;
    int tombeA = 0;
    for (int t = 1; t <= 6000; ++t) {
        s.Passe(1);
        if (!tombeA && !s.Joueur(1).dans) tombeA = t, s.P(1).roule = 0;
        remis = remis || (tombeA && s.Joueur(1).dans);
        for (int k : {0, 2, 3})  // chacun des trois voit sa copie par terre (hnh_online_gestes.hpp, kChute)
            if (const Etre* lui = s.P(k).monde.Lui(s.Vue(k).pantin[1])) vu[k] = vu[k] || (!lui->dans && lui->EnTrain(kGChute, s.P(k).monde.ms));
        if (t == 4000) s.P(0).roule = 0;
        if (t == 5000) s.P(1).roule = 0;
    }
    std::printf("  deux-roues, un motard percute par un ami, perte %u%s : il tombe %d fois apres %d ms, %d fois blesse%s\n", r.perte, passif ? ", en mode passif" : "", s.P(1).monde.chutes, tombeA,
                s.P(1).monde.blessures - ecrits, vu[0] && vu[2] && vu[3] ? ", vu par les trois autres" : "");
    const bool trous = s.P(1).monde.passage == Passage::kTrous;  // pendant un trou, plus rien n'est filtre : c'est le jeu qui le fait tomber, et le menu n'y est pour rien
    if (passif) CHECK(trous || (!s.P(1).monde.chutes && s.P(1).monde.blessures == ecrits));
    else {
        CHECK(s.P(1).monde.chutes == 1 && tombeA && !remis && vu[0] && vu[2] && vu[3]);
        CHECK(s.P(1).monde.blessures - ecrits == 1 || (trous && s.P(1).monde.blessures - ecrits <= 1));
        CHECK(!s.Joueur(1).mort && s.P(0).monde.blessures == 0 && s.Joueur(0).dans == 41);
        s.Passe(4000);
        CHECK(MemesPlaces(s, "apres le choc") && s.Fautes("apres le choc") && UnSeul(s, kUneMoto) && UnSeul(s, kVerte, 1));
        for (int k = 0; k < kPcs; ++k) CHECK(ve::Long(ve::Moins(s.P(k).monde.etres[40].pos, s.P(0).monde.etres[40].pos)) < 2);
        s.Poser(1, Porte(s.P(1).monde.etres[40], -1.0f, 0.2f));
        s.Passe(2000);
        s.P(1).monde.Monter(Monde::moi, 40, ve::kVolant);
        s.Passe(3000);
        for (int k : {0, 2, 3}) CHECK(AuVolantChez(s, k, 1));
        CHECK(MemesPlaces(s, "remis en selle"));
    }
    ToutFinir(s, "un motard percute");
}
// Il suit l'ami de pres, puis le double : personne ne l'a touche, il ne tombe pas.
void SuivreEtDoubler(const Reseau& r) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    Arrivent(s);
    Garer4(s, 40, kUneMoto, {100, 122, 30});
    Garer4(s, 41, kVerte, {100, 130, 30});
    s.Poser(1, {99, 122.2f, 30}), s.Poser(0, {98.4f, 130.4f, 30}), s.Poser(2, {112, 130, 30}), s.Poser(3, {114, 130, 30});
    s.Passe(2500);
    s.P(1).monde.Monter(Monde::moi, 40, ve::kVolant);
    s.P(0).monde.Monter(Monde::moi, 41, ve::kVolant);
    s.Passe(3000);
    CHECK(MemesPlaces(s, "avant de le suivre"));
    Brancher(s, r);
    s.P(0).roule = s.P(1).roule = 14;
    s.Passe(2500);
    s.P(1).roule = 18;  // il se rapproche vite, a un metre de son pare-chocs
    s.Passe(900);
    s.P(1).roule = 14;
    s.Passe(1500);
    const int derriere = s.P(1).monde.chutes;
    s.P(1).monde.etres[40].pos.x = s.P(1).monde.etres[41].pos.x + 2.4f;  // il deboite
    s.P(1).roule = 18;
    s.Passe(4000);
    std::printf("  deux-roues, il suit un ami de pres puis le double, perte %u : tombe %d fois derriere lui, %d fois a cote\n", r.perte, derriere, s.P(1).monde.chutes - derriere);
    CHECK((!s.P(1).monde.chutes && !s.P(1).monde.blessures) || s.P(1).monde.passage == Passage::kTrous);
    CHECK(!s.P(1).monde.blessures && s.Fautes("suivre et doubler"));
    ToutFinir(s, "suivre et doubler");
}

// ================================================================== 5. deux engins pareils, cote a cote
// Chacun prend le sien. Pris pour un seul, le second joueur etait refuse : pour les autres, il restait debout a cote.
void DeuxPareils(std::uint64_t modele, float ecart, const Reseau& r) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuDur dur(s);
    Arrivent(s);
    Garer4(s, 40, modele, {100, 130, 30}), Garer4(s, 41, modele, {100 + ecart, 130, 30});
    s.Poser(1, {99, 130.2f, 30}), s.Poser(2, {101 + ecart, 130.2f, 30}), s.Poser(0, {92, 128, 30}), s.Poser(3, {90, 128, 30});
    s.Passe(2500);
    Brancher(s, r);
    s.P(1).monde.Monter(Monde::moi, 40, ve::kVolant);
    s.Passe(1500);
    s.P(2).monde.Monter(Monde::moi, 41, ve::kVolant);
    s.Passe(3500);
    const std::uint32_t un = s.Vue(1).assis[1], deux = s.Vue(2).assis[2];
    std::printf("  deux-roues, %s et un autre pareil a %.1f m, perte %u : numeros %u et %u\n", NomEngin(modele), static_cast<double>(ecart), r.perte, un, deux);
    CHECK(un && deux && un != deux && MemesPlaces(s, "cote a cote") && UnSeul(s, modele, 2));
    s.P(1).roule = 10, s.P(2).roule = 8, s.P(2).vire = -0.2f;
    s.Passe(3500);
    for (int k : {0, 2, 3}) CHECK(AuVolantChez(s, k, 1));
    for (int k : {0, 1, 3}) CHECK(AuVolantChez(s, k, 2));
    s.P(1).roule = s.P(2).roule = s.P(2).vire = 0;
    s.Passe(3000);
    CHECK(MemesPlaces(s, "chacun le sien") && s.Fautes("chacun le sien") && UnSeul(s, modele, 2));
    ToutFinir(s, "deux pareils");
}

// ================================================================== 6. un bateau a quatre
constexpr V3 kQuai{100, 146.3f, 29};     // le long du quai, le nez vers l'est
constexpr float kVersLEst = -1.5707963f;
void MettreLaMer(Soiree& s) { for (int k = 0; k < kPcs; ++k) s.P(k).monde.mer = 145; }
// `amarre` : dans les quatre mondes, comme les bateaux d'un port (hypothese). Chacun a ses vagues.
void Croisiere(bool amarre, const Reseau& r) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuDur dur(s);
    Arrivent(s);
    MettreLaMer(s);
    Garer4(s, 40, kUnBateau, kQuai, kVersLEst);
    for (int k = 0; k < kPcs; ++k) s.P(k).monde.etres[40].ancre = amarre, s.Poser(k, {98 + 1.4f * static_cast<float>(k), 144.4f, 30});
    s.Passe(2500);
    s.P(1).monde.Monter(Monde::moi, 40, ve::kVolant);
    s.Passe(2500);
    Touches(s, {0, 2, 3}, 'G');
    s.Passe(4000);
    CHECK(Assis4(s, 40) == kPcs && MemesPlaces(s, "a bord") && s.Fautes("a bord"));
    Brancher(s, r);
    s.P(1).roule = 9, s.P(1).vire = 0.05f;
    s.Passe(1500);
    float loin = 0;
    for (int t = 0; t < 6000; ++t) {
        s.Passe(1);
        for (int k : {0, 2, 3}) if (const Etre* v = SaCopie(s, k, 1)) loin = std::max(loin, ve::Long(ve::Moins(v->pos, s.P(1).monde.etres[40].pos))); else loin = 999;
    }
    std::printf("  un bateau a quatre%s, perte %u : au pire a %.1f m du vrai\n", amarre ? ", amarre au depart" : "", r.perte, static_cast<double>(loin));
    CHECK(loin < 5);
    s.P(1).roule = 0, s.P(1).vire = 0;
    s.Passe(3500);
    CHECK(Assis4(s, 40) == kPcs && MemesPlaces(s, "en mer") && s.Fautes("en mer") && UnSeul(s, kUnBateau));

    // il saute a l'eau pendant que le bateau avance : il nage, tous le voient nager, et personne ne le remet a bord
    s.P(1).roule = 4;
    s.Passe(1500);
    s.P(2).monde.Descendre(Monde::moi);
    bool remis = false;
    for (int t = 0; t < 7000; ++t) { s.Passe(1); remis = remis || s.Joueur(2).dans; if (t == 3000) s.P(1).roule = 0; }
    CHECK(!remis && s.Joueur(2).nage);
    for (int k : {0, 1, 3}) {
        const Etre* lui = s.P(k).monde.Lui(s.Vue(k).pantin[2]);
        CHECK(lui && !lui->dans && lui->nage && (s.Vue(k).etat[2].drapeaux & HNH_NAGE));
    }
    CHECK(s.Pareil("a l'eau", 1.5f) && s.Fautes("a l'eau"));
    // et il remonte
    const Etre& sien = s.P(2).monde.etres[40];
    s.Poser(2, Porte(sien, -2.0f, -0.6f));
    s.Passe(2000);
    s.Appuyer(2);
    s.Passe(4000);
    CHECK(Assis4(s, 40) == kPcs && MemesPlaces(s, "remonte a bord") && s.Fautes("remonte a bord"));

    // le barreur saute a son tour : un passager prend la barre
    s.P(1).monde.Descendre(Monde::moi);
    s.Passe(3500);
    s.P(0).monde.Monter(Monde::moi, 40, ve::kVolant);
    s.Passe(3000);
    for (int k : {1, 2, 3}) CHECK(AuVolantChez(s, k, 0));
    s.P(0).roule = 8;
    s.Passe(3000);
    s.P(0).roule = 0;
    s.Passe(3000);
    for (int k : {2, 3}) CHECK(s.Joueur(k).dans == 40);
    CHECK(s.Fautes("un autre a la barre") && UnSeul(s, kUnBateau));
    for (int k = 0; k < kPcs; ++k) CHECK(ve::Long(ve::Moins(s.P(k).monde.etres[40].pos, s.P(0).monde.etres[40].pos)) < 2);
    ToutFinir(s, "un bateau a quatre");
}
// Debout sur le pont du bateau d'un ami : la coque le porte, chez lui comme chez les autres. A quai, puis au pas.
void DeboutSurLePont(const Reseau& r) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuDur dur(s);
    Arrivent(s);
    MettreLaMer(s);
    Garer4(s, 40, kUnBateau, kQuai, kVersLEst);
    s.Poser(1, {98.6f, 144.4f, 30}), s.Poser(2, {101.2f, 144.4f, 30}), s.Poser(0, {93, 143, 30}), s.Poser(3, {91, 143, 30});
    s.Passe(2500);
    s.P(1).monde.Monter(Monde::moi, 40, ve::kVolant);
    s.Passe(3000);
    Brancher(s, r);
    s.Poser(2, {101.2f, 144.86f, 30});  // au bord du quai, contre la coque ; puis il l'enjambe
    s.Passe(600);
    s.Poser(2, {101.2f, 146.2f, 30});
    s.Passe(5000);
    const int quai = s.P(2).monde.traverses;
    int autres = 0;
    for (int k : {0, 1, 3}) {
        autres += s.P(k).monde.traverses;
        const Etre* lui = s.P(k).monde.Lui(s.Vue(k).pantin[2]);
        CHECK(lui && !lui->nage && !lui->dans);
    }
    CHECK(!s.Joueur(2).nage && s.Pareil("sur le pont", 1.5f));
    s.P(1).roule = 1.5f;
    s.Passe(4000);
    std::printf("  un bateau, un ami debout sur le pont, perte %u : passe au travers %d fois a quai, %d fois au pas, %d fois chez les autres\n", r.perte, quai, s.P(2).monde.traverses - quai, autres);
    CHECK(!s.P(2).monde.traverses && !autres && !s.Joueur(2).nage && !s.P(2).monde.blessures && s.Fautes("sur le pont"));
    s.P(1).roule = 0;
    s.Passe(2000);
    ToutFinir(s, "debout sur le pont");
}

// ================================================================== 7. il s'eloigne, puis il revient
// A un demi-kilometre, sa copie peut s'en aller ; a son retour, elle est la, une seule fois, et lui dessus.
void PartirEtRevenir(std::uint64_t modele, const Reseau& r) {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuDur dur(s);
    Arrivent(s);
    g_delaiLoin = 1000;
    hnh_online::tables::Essai().simplifie = SimplifieAuLoin;
    const bool bateau = modele == kUnBateau;
    if (bateau) MettreLaMer(s);
    Garer4(s, 40, modele, bateau ? kQuai : V3{100, 130, 30}, bateau ? kVersLEst : 0, 1);  // seulement chez lui
    s.Poser(1, bateau ? V3{99, 144.4f, 30} : V3{99, 130.2f, 30});
    for (int k : {0, 2, 3}) s.Poser(k, {90 + 1.5f * static_cast<float>(k), bateau ? 142.0f : 128.0f, 30});
    s.Passe(2500);
    s.P(1).monde.Monter(Monde::moi, 40, ve::kVolant);
    s.Passe(3000);
    for (int k : {0, 2, 3}) CHECK(AuVolantChez(s, k, 1));
    CHECK(UnSeul(s, modele) && s.Fautes("avant de partir"));
    Brancher(s, r);
    const float allure = modele == kUnVelo ? 20.0f : 40.0f;
    const auto aller = static_cast<std::uint32_t>(500000 / allure);
    s.P(1).roule = allure;
    s.Passe(aller);
    s.P(1).roule = 0;
    s.Passe(1500);
    const float loin = ve::Long(ve::Moins(s.Joueur(1).pos, s.Joueur(0).pos));
    int restent = 0;
    for (int k : {0, 2, 3}) restent += s.P(k).monde.Voitures(modele);
    CHECK(loin > 460 && s.Fautes("a un demi-kilometre"));
    s.P(1).monde.etres[40].cap += 3.1415927f;  // demi-tour
    s.P(1).roule = allure;
    s.Passe(aller - 400);
    s.P(1).roule = 0;
    s.Passe(6000);
    int assis = 0;
    for (int k : {0, 2, 3}) assis += AuVolantChez(s, k, 1);
    std::printf("  deux-roues, %s s'en va a %.0f m (%d copies encore la) et revient, perte %u : %d joueurs sur 3 le voient a sa place\n", NomEngin(modele), static_cast<double>(loin), restent, r.perte, assis);
    CHECK(assis == 3 && MemesPlaces(s, "revenu") && s.Fautes("revenu") && UnSeul(s, modele));
    ToutFinir(s, "partir et revenir");
    hnh_online::tables::Essai() = {};
}

// Un velo n'a pas de moteur. On ignore ce que le jeu en dit : ici, zero, le pire. Il se partage quand meme.
void VeloSansMoteur() {
    const auto banc = std::make_unique<Soiree>();
    Soiree& s = *banc;
    JeuDur dur(s);
    Arrivent(s);
    Garer4(s, 40, kUnVelo, {100, 130, 30});
    for (int k = 0; k < kPcs; ++k) s.P(k).monde.etres[40].moteur = 0;
    s.Poser(1, {99, 130.2f, 30}), s.Poser(0, {92, 128, 30}), s.Poser(2, {88, 128, 30}), s.Poser(3, {90, 128, 30});
    s.Passe(2500);
    s.P(1).monde.Monter(Monde::moi, 40, ve::kVolant);
    s.Passe(4000);
    int assis = 0;
    for (int k : {0, 2, 3}) assis += AuVolantChez(s, k, 1);
    std::printf("  un velo dont le moteur se lit a zero : %d joueurs sur 3 le voient en selle\n", assis);
    CHECK(assis == 3 && MemesPlaces(s, "un velo sans moteur") && s.Fautes("un velo sans moteur"));
    ToutFinir(s, "un velo sans moteur");
}

void DeuxRoues1161() {
    if (!hnh_online::ModeStable()) return;  // le mode que le launcher pose toujours
    for (const Reseau& r : {kBon, kMauvais}) {
        for (const bool connu : {true, false}) EnSelle(kUneMoto, connu, r), EnSelle(kUnVelo, connu, r);
        ChangerDePilote(r);
        PasserPres(kUneMoto, 14, 0.1f, true, r);
        PasserPres(kUnVelo, 8, 1.0f, false, r);
        MotardPercute(r, false);
        SuivreEtDoubler(r);
        DeuxPareils(kUneMoto, 0.9f, r), DeuxPareils(kUnVelo, 0.6f, r);
        for (const bool amarre : {false, true}) Croisiere(amarre, r);
        DeboutSurLePont(r);
        PartirEtRevenir(kUneMoto, r), PartirEtRevenir(kUnBateau, r);
    }
    PasserPres(kUnVelo, 8, 0.0f, true, kBon);
    PartirEtRevenir(kUnVelo, kBon);
    MotardPercute(kBon, true);
    VeloSansMoteur();
}

// Seuls, sans le reste de la soiree (tests/DeuxRoues1161.cpp).
void DeuxRoues1161Seules() {
    const auto avant = shvi::api();
    const shvi_api jeu = Interface();
    shvi::api() = &jeu;
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", "1");
    DeuxRoues1161();
    shvi::api() = avant;
}

}  // namespace quatre
