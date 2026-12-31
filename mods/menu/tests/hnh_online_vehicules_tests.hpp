// HNH en ligne : les vehicules partages (samples/trainer/hnh_online_vehicules.hpp), la partie qui decide, sans le jeu. Inclus par hnh_tests.cpp,
// dont il prend CHECK. Il s'ajoute tout seul a la liste des essais.
#pragma once
#include "../samples/trainer/hnh_online_vehicules.hpp"

namespace onlineveh {

namespace v = hnh_online::vehicules;
constexpr std::uint64_t kA = 0x4892BE1F9E76DE37ull, kB = 0x4A107770FE63D53Aull;

void Sieges() {
    v::Registre r;
    r.Asseoir(0, 4, v::kVolant, 1000);
    CHECK(r.De(4) && r.De(4)->foi == 0 && r.De(4)->Conducteur() == 0 && r.De(4)->modele == 0 && r.Combien() == 1);
    r.Asseoir(1, 4, 0, 1100);
    r.Asseoir(2, 4, 1, 1200);
    r.Asseoir(3, 4, 2, 1300);
    int vus = 0;
    for (int j = 0; j < 4; ++j) for (int k = j + 1; k < 4; ++k) vus += r.De(4)->SiegeDe(j) == r.De(4)->SiegeDe(k);
    CHECK(vus == 0 && r.Combien() == 1 && r.OuEstAssis(3)->SiegeDe(3) == 2 && !r.De(4)->Libre(2) && r.De(4)->Libre(3));
    // un joueur n'est que sur un siege, et un siege n'a qu'un joueur : le dernier mot du noyau l'emporte
    r.Asseoir(2, 4, 3, 1400);
    CHECK(r.De(4)->Libre(1) && r.De(4)->SiegeDe(2) == 3);
    r.Asseoir(1, 4, v::kVolant, 1500);
    CHECK(r.De(4)->Conducteur() == 1 && !r.OuEstAssis(0) && r.De(4)->foi == 1 && r.De(4)->foiDepuis == 1500);
    // des numeros, des places et des sieges impossibles ne touchent a rien
    r.Asseoir(1, 0, 0, 0), r.Asseoir(1, 33, 0, 0), r.Asseoir(4, 4, 0, 0), r.Asseoir(-1, 4, 0, 0), r.Asseoir(1, 4, 15, 0), r.Asseoir(1, 4, -2, 0);
    CHECK(r.Combien() == 1 && r.De(4)->Conducteur() == 1 && !r.De(0) && !r.De(33));
}

void Volant() {
    v::Registre r;
    r.Asseoir(1, 1, v::kVolant, 1000);
    r.Asseoir(2, 1, 0, 1000);
    CHECK(r.De(1)->foi == 1);
    CHECK(r.Descendre(1, 5000) == 1 && r.De(1)->foi == 1 && r.De(1)->foiDepuis == 1000);  // 1.17 : plus de conducteur, elle reste au dernier...
    r.Confier(1, 0, 5500);
    CHECK(r.De(1)->foi == 0 && r.De(1)->foiDepuis == 5500);  // ... jusqu'a ce que le reseau dise autre chose
    CHECK(r.Descendre(1, 5000) == 0);
    r.Asseoir(2, 1, v::kVolant, 6000);  // le passager prend le volant libre
    CHECK(r.De(1)->foi == 2 && r.De(1)->SiegeDe(2) == v::kVolant && r.De(1)->Libre(0));
    r.Confier(1, 0, 6100);
    CHECK(r.De(1)->foi == 2);  // quelqu'un conduit : c'est lui, quoi que dise un paquet en retard
    // changer de voiture : il quitte la premiere, qui roule encore, et c'est lui qui la decrit ; puis elle passe a l'hote
    r.Asseoir(2, 2, v::kVolant, 7000);
    CHECK(r.De(1)->Vide() && r.De(1)->foi == 2 && r.De(2)->foi == 2 && r.OuEstAssis(2)->numero == 2);
    HnhVehicule e{};
    e.fait_foi = 2;
    CHECK(v::Croire(*r.De(1), e, 7050));
    r.Confier(1, 0, 7060);
    CHECK(!v::Croire(*r.De(1), e, 7100) && !v::Croire(*r.De(1), e, 7000 + v::kPassageMs));  // l'ancien conducteur ne deplace plus la voiture, meme pendant le passage
    e.fait_foi = 0;
    CHECK(v::Croire(*r.De(1), e, 9000));
}

// La regle du noyau : numero % 4 == place, jamais 0 ; deux joueurs ne prennent jamais le meme.
void Numeros() {
    std::array<int, HNH_VEHICULES + 1> pris{};
    for (std::uint32_t place = 0; place < HNH_JOUEURS; ++place)
        for (int k = 0; k < v::kParPlace; ++k) {
            const std::uint32_t n = v::Numero(place, k);
            CHECK(n && n <= HNH_VEHICULES && n % HNH_JOUEURS == place);
            ++pris[n];
        }
    CHECK(pris[0] == 0 && std::all_of(pris.begin() + 1, pris.end(), [](int n) { return n == 1; }));
    v::Registre r;
    for (int k = 0; k < v::kParPlace; ++k) {
        CHECK(r.Nouveau(1) == v::Numero(1, k));
        r.Asseoir(1, r.Nouveau(1), v::kVolant, 1000 + static_cast<std::uint32_t>(k));  // il change huit fois de voiture
    }
    CHECK(r.Combien() == 8 && r.De(29)->Conducteur() == 1 && r.Nouveau(1) == 1 && r.Nouveau(2) == 2 && r.Nouveau(0) == 4);  // la neuvieme reprend le plus vieux
    r.Asseoir(3, 1, 0, 2000);
    CHECK(r.Nouveau(1) == 5);  // quelqu'un y est assis : le suivant
    r.Descendre(3, 3000);
    CHECK(r.Nouveau(1) == 5);  // vide depuis peu
    for (int k = 0; k < v::kParPlace; ++k) r.Asseoir(k % 4, v::Numero(1, k), k / 4 ? 0 : v::kVolant, 4000);
    CHECK(r.Nouveau(1) != 0);  // quatre joueurs n'occupent jamais les huit
    // ce que dit un etat : le modele, la position, et si le numero designe une autre voiture
    v::Registre s;
    CHECK(!s.Connaitre(7, kA, {1, 2, 3}) && s.De(7)->modele == kA && s.De(7)->pos.y == 2 && s.De(7)->Vide());
    CHECK(!s.Connaitre(7, kA, {500, 2, 3}) && s.Connaitre(7, kB, {500, 2, 3}) && s.De(7)->modele == kB);
    s.Asseoir(3, 7, v::kVolant, 10);
    CHECK(s.Connaitre(7, kA, {0, 0, 0}) && s.De(7)->Conducteur() == 3);  // la voiture change, pas celui qui la conduit
    CHECK(!s.Connaitre(0, kA, {}) && !s.Connaitre(33, kA, {}) && !s.Connaitre(6, 0, {}) && !s.Connaitre(6, kA, {NAN, 0, 0}) && s.Combien() == 1);
    s.Vider();
    CHECK(s.Combien() == 0);
}

// Le jeu de l'hote tranche : un siege n'a qu'un joueur, un numero neuf est a celui qui le propose, une voiture deja partagee est reconnue.
void Juger() {
    v::Registre r;
    const v::V3 ici{100, 200, 30}, cote{102.4f, 200, 30}, loin{400, 200, 30};
    const auto juge = [&r](int j, std::uint32_t n, std::uint64_t m, const v::V3& p, int s) { return r.Juger(j, n, m, p, s, 3); };
    CHECK(juge(1, 1, kA, ici, v::kVolant).oui && juge(1, 1, kA, ici, v::kVolant).numero == 1 && r.Combien() == 0);  // juger n'ecrit rien
    CHECK(!juge(1, 2, kA, ici, v::kVolant).oui && !juge(2, 1, kA, ici, v::kVolant).oui && !juge(0, 1, kA, ici, v::kVolant).oui);  // pas son numero
    r.Accorder(1, 1, kA, ici, v::kVolant, 1000);
    CHECK(r.De(1)->Conducteur() == 1 && r.De(1)->modele == kA && r.De(1)->accordeA == 1000);
    CHECK(!juge(2, 1, kA, ici, v::kVolant).oui && juge(2, 1, kA, ici, 0).oui && juge(1, 1, kA, ici, v::kVolant).oui && juge(1, 1, kA, ici, 2).oui);
    CHECK(!juge(2, 1, kA, ici, 3).oui && !juge(2, 1, kA, ici, -2).oui && !r.Juger(2, 1, kA, ici, 0, 0).oui && !juge(4, 1, kA, ici, 0).oui && !juge(-1, 1, kA, ici, 0).oui);
    // le meme jeu, la meme voiture garee, deux mondes : le second apprend qu'elle est deja partagee, et sous quel numero
    CHECK(juge(2, 2, kA, ici, v::kVolant).numero == 1 && !juge(2, 2, kA, ici, v::kVolant).oui && juge(2, 2, kA, ici, 0).numero == 1 && juge(2, 2, kA, ici, 0).oui);
    // la meme a cote, ou un autre modele au meme endroit : une autre voiture
    CHECK(juge(2, 2, kA, cote, v::kVolant).numero == 2 && juge(2, 2, kA, cote, v::kVolant).oui && juge(2, 2, kB, ici, v::kVolant).numero == 2);
    // un numero redonne : seulement par celui a qui il est, et si personne d'autre n'est assis dans la premiere
    CHECK(juge(1, 1, kB, loin, v::kVolant).oui && juge(1, 1, kA, loin, 0).oui && !juge(2, 1, kA, loin, 0).oui);
    r.Accorder(3, 1, kA, ici, 0, 1100);
    CHECK(!juge(1, 1, kB, loin, v::kVolant).oui);
    r.Descendre(3, 1200);
    CHECK(juge(1, 1, kB, loin, v::kVolant).oui);
    CHECK(!juge(1, 0, kA, ici, 0).oui && !juge(1, 33, kA, ici, 0).oui && !juge(1, 5, 0, ici, 0).oui && !juge(1, 5, kA, {NAN, 0, 0}, 0).oui);
    // une coupure : il a roule pendant ce temps, dans une voiture au numero d'un autre. C'est la meme, tant que personne d'autre n'est dedans
    v::Registre s;
    const auto revient = [&s, &loin](int j, std::uint64_t m) { return s.Juger(j, 5, m, loin, v::kVolant, 3).oui; };
    s.Accorder(1, 5, kA, ici, v::kVolant, 1000);
    s.Descendre(1, 1100);
    CHECK(!revient(2, kA));
    s.Accorder(2, 5, kA, ici, v::kVolant, 1200);
    s.Descendre(2, 1300);
    CHECK(revient(2, kA) && revient(1, kA) && !revient(3, kA) && !revient(2, kB));
    s.Accorder(3, 5, kA, ici, 0, 1400);
    CHECK(!revient(2, kA) && s.De(5)->dernier == 2);
}

void Mots() {
    for (int s = -1; s < 15; ++s)
        for (int j = 0; j < 4; ++j) {
            v::Mot m;
            CHECK(v::Lire(v::Ecrire({s, j, 3, true, j % 2 == 0}), m) && m.siege == s && m.joueur == j && m.passagers == 3 && m.reponse && m.accorde == (j % 2 == 0));
        }
    v::Mot m;
    CHECK(v::Ecrire({v::kVolant, 2, 3}) == (127ull | 2ull << 8 | 3ull << 16) && v::Ecrire({0, 1, 3, true, true}) == (128ull | 1ull << 8 | 3ull << 16 | 3ull << 24));  // sieges.rs
    CHECK(v::Lire(v::Ecrire({}), m) && m.siege == v::kAucunSiege && !v::Lire(0, m) && !v::Lire(~0ull, m) && !v::Lire(128ull | 4ull << 8, m) && !v::Lire(128ull | 1ull << 26, m));
    const auto tous = [](int) { return true; };
    CHECK(v::SiegeProche(1.5f, 0.4f, 3, false, tous) == 0 && v::SiegeProche(-1.5f, 0.4f, 3, true, tous) == v::kVolant);
    CHECK(v::SiegeProche(-1.5f, 0.4f, 3, false, tous) != v::kVolant && v::SiegeProche(-1.5f, -1.0f, 3, false, tous) == 1 && v::SiegeProche(1.5f, -1.0f, 3, false, tous) == 2);
    CHECK(v::SiegeProche(1.5f, 0.4f, 3, false, [](int s) { return s != 0; }) == 2 && v::SiegeProche(0, 0, 3, true, [](int) { return false; }) == v::kAucunSiege);
}

HnhVehicule Etat(v::V3 pos, v::V3 vit, v::Quat q = {}) {
    HnhVehicule e{};
    v::Vers(e.pos, pos);
    v::Vers(e.vitesse, vit);
    e.orientation[0] = q.x; e.orientation[1] = q.y; e.orientation[2] = q.z; e.orientation[3] = q.w;
    return e;
}

void Orientation() {
    for (const v::V3 r : {v::V3{0, 0, 0}, v::V3{0.3f, -0.2f, 2.8f}, v::V3{-1.2f, 0.9f, -3.0f}, v::V3{0.05f, 3.0f, 1.0f}}) {
        const v::Quat q = v::DesAngles(r);
        CHECK(v::EcartDeg(q, v::DesAngles(v::EnAngles(q))) < 0.1f);
        const v::V3 d = v::Devant(q);  // le « devant » connu du jeu : (-sin z cos x, cos z cos x, sin x)
        CHECK(v::Long(v::Moins(d, {-std::sin(r.z) * std::cos(r.x), std::cos(r.z) * std::cos(r.x), std::sin(r.x)})) < 1e-4f);
        CHECK(std::fabs(v::Scalaire(d, v::Droite(q))) < 1e-4f);
    }
    const v::V3 w = v::Tourne(v::DesAngles({0, 0, 1.0f}), v::DesAngles({0, 0, 1.1f}), 0.1f);
    CHECK(std::fabs(w.z - 1.0f) < 1e-3f && std::fabs(w.x) < 1e-3f);
    CHECK(v::EcartDeg(v::Avancer(v::DesAngles({0, 0, 1.0f}), w, 0.1f), v::DesAngles({0, 0, 1.1f})) < 0.1f);
    const v::V3 rad{0.2f, 0.1f, 2.0f};
    CHECK(v::Reconnaitre(rad, v::Devant(v::DesAngles(rad))) == v::Unite::kRadians);
    CHECK(v::Reconnaitre(v::Fois(rad, v::kDeg), v::Devant(v::DesAngles(rad))) == v::Unite::kDegres);
    CHECK(v::Reconnaitre({0, 0, 0}, {0, 1, 0}) == v::Unite::kInconnue && v::Reconnaitre(rad, {1, 0, 0}) == v::Unite::kInconnue);
}

void Suivi() {
    using v::Geste;
    CHECK(v::Suivre({0, 0, 0}, {}, Etat({0.01f, 0, 0}, {}), 50).geste == Geste::kRien);                       // garee
    CHECK(v::Suivre({0, 0, 0}, {}, Etat({2.9f, 0, 0}, {}), 0).geste == Geste::kSuivre);                       // 2,9 m : sans saut
    CHECK(v::Suivre({0, 0, 0}, {}, Etat({3.1f, 0, 0}, {}), 0).geste == Geste::kSuivre);
    CHECK(v::Suivre({0, 0, 0}, v::DesAngles({0, 0, 24 * v::kRad}), Etat({}, {}), 0).geste == Geste::kSuivre);
    CHECK(v::Suivre({0, 0, 0}, v::DesAngles({0, 0, 26 * v::kRad}), Etat({}, {}), 0).geste == Geste::kSuivre);
    const auto c = v::Suivre({0, 0, 0}, {}, Etat({0, 0, 0}, {0, 30, 0}), 90);  // 90 ms de retard a 30 m/s : il est deja 2,7 m plus loin
    CHECK(std::fabs(c.pos.y - 2.7f) < 1e-3f && c.geste == Geste::kSuivre && c.vitesse.y > 30.0f && c.vitesse.y <= 38.0f);
    CHECK(std::fabs(v::Suivre({0, 0, 0}, {}, Etat({0, 0, 0}, {0, 10, 0}), 60000).pos.y - 1.45f) < 1e-3f);      // au plus 145 ms devinees
    CHECK(v::Suivre({0, 0, 0}, {}, Etat({NAN, 0, 0}, {}), 0).geste == Geste::kRien);
    // Une vraie minute : une voiture tourne en rond a 25 m/s, vingt etats par seconde vieux de 100 ms, soixante images. Le conducteur
    // change a mi-chemin, et le nouveau part de sa propre copie : jamais une remise en place, jamais un bond, jamais loin.
    const float rayon = 40, w = 25 / rayon;
    const auto vrai = [&](float t) { return v::V3{rayon * std::cos(w * t), rayon * std::sin(w * t), 0}; };
    const auto allure = [&](float t) { return v::V3{-25 * std::sin(w * t), 25 * std::cos(w * t), 0}; };
    v::V3 ici = vrai(0), avant = allure(0);
    v::Quat q = v::DesAngles({0, 0, 0});
    float pire = 0, bond = 0;
    int poses = 0;
    for (int k = 0; k < 3600; ++k) {
        const float t = static_cast<float>(k) / 60, recu = std::floor((t - 0.1f) * 20) / 20;
        HnhVehicule e = Etat(vrai(recu), allure(recu), v::DesAngles({0, 0, w * recu}));
        e.rotation[2] = w;
        if (k >= 1800) v::Vers(e.pos, v::Plus(v::De(e.pos), {0.8f, -0.6f, 0}));  // la copie du nouveau conducteur etait a un metre
        const auto s = v::Suivre(ici, q, e, static_cast<std::uint32_t>((t - recu) * 1000));
        poses += s.geste == Geste::kReposer;
        bond = std::max(bond, v::Long(v::Moins(s.vitesse, avant)));
        avant = s.vitesse;
        ici = v::Plus(ici, v::Fois(s.vitesse, 1.0f / 60));
        q = s.orientation;
        const v::V3 but = k >= 1800 ? v::Plus(vrai(t + 1.0f / 60), {0.8f, -0.6f, 0}) : vrai(t + 1.0f / 60);
        if (k > 60 && (k < 1800 || k > 1860)) pire = std::max(pire, v::Long(v::Moins(ici, but)));
    }
    std::printf("vehicules partages : ecart au pire %.2f m, changement de vitesse au pire %.2f m/s, remises en place %d\n", pire, bond, poses);
    CHECK(poses == 0 && pire < 0.6f && bond < 6.0f);
    CHECK(v::Volant(20, 0) == 0 && v::Volant(10, 1.0f) > 0.3f && v::Volant(10, -1.0f) < -0.3f && v::Volant(0.2f, 5) == 0 && v::Volant(-10, 1.0f) < 0);
    CHECK(v::EnMille(1.0f) == 1000 && v::EnMille(-3) == 0 && v::EnMille(NAN) == 0 && v::EnMille(0.5f) == 500);
}

// La vitesse d'une copie vient du chemin, pas de ce que l'autre annonce. Un etat perdu fait deviner la suite : ce saut-la n'est pas du chemin.
void Chemin() {
    v::Trajet ment, roule, neuf;
    float auPlus = 0, auMoins = 1000;
    for (std::uint32_t t = 1; t < 6000; t += 16) {
        const bool devine = t / 40 % 23 == 5;  // arretee, elle se dit lancee : de temps en temps, le reseau la met six metres trop loin
        const float a = ment.Voir({devine ? 6.0f : 0.0f, 0, 0}, t, 70), b = roule.Voir({0.02f * static_cast<float>(t), 0, 0}, t, 70);
        if (t > 500) auPlus = std::max(auPlus, a), auMoins = std::min(auMoins, b);
    }
    CHECK(auPlus < 0.01f && auMoins > 19.9f);
    CHECK(neuf.Voir({1, 2, 3}, 0, 70) == 70 && neuf.Voir({1, 2, 3}, 100, 70) == 70 && neuf.Voir({1, 2, 3}, 200, 70) == 0);  // sans mesure encore : ce que le jeu connait a cette voiture
}

void Stabilite54() {
    using v::Geste;
    CHECK(v::EmettrePose(1039,1000,true) && v::EmettrePose(1064,1039,true));
    CHECK(!v::EmettrePose(1023,1000,true) && !v::EmettrePose(1450,1000,false));
    CHECK(v::EmettrePose(1500,1000,false) && v::EmettrePose(3,0xffffffe0u,true));
    v::Poursuite p;
    CHECK(!p.Confirme(true,false,1000,910,0));
    CHECK(!p.Confirme(true,false,1221,910,0)); // une seule pose
    CHECK(p.Confirme(true,false,1240,1150,0) == !hnh_online::ModeStable());
    if (hnh_online::ModeStable()) {
        CHECK(!p.Confirme(true,false,1250,1160,0)); // limite de la seule prediction
        CHECK(p.Confirme(true,false,1251,1161,0));
        CHECK(!p.Confirme(true,false,3000,2990,0));
        CHECK(!p.Confirme(true,false,3240,2989,0)); // paquet anterieur
        CHECK(p.Confirme(true,false,3252,3241,0));
        constexpr std::uint32_t avant=0xffffff80u;
        CHECK(!p.Confirme(true,false,avant,avant,0));
        CHECK(!p.Confirme(true,false,avant+250u,avant+250u,0));
        CHECK(p.Confirme(true,false,avant+251u,avant+251u,0));
    }
    CHECK(v::PoseRecente(550,0) && !v::PoseRecente(551,0));
    CHECK(v::PoseRecente(0,120) && !v::PoseRecente(0,121));
    CHECK(v::PoseRecente(100,0xffffff00u) && !v::PoseRecente(400,0xffffff00u));
    CHECK(v::PoseRecente(0xfffffff0u,104) && !v::PoseRecente(0xfffffff0u,105));
    CHECK(!p.Confirme(true,false,1260,1170,1240));
    CHECK(!p.Confirme(true,true,3600,3510,1240));
    CHECK(!p.Confirme(true,true,4400,4310,1240));
    CHECK(!p.Confirme(true,false,4500,4410,1240));
    CHECK(!p.Confirme(false,false,4700,4610,1240) && !p.attend);
    p.Pas(4900); p.Confirme(true,false,4900,4810,0);
    CHECK(p.Pas(5350)<=0.081f && !p.attend);
    CHECK(!p.Confirme(true,false,5600,4700,0));
    CHECK(v::ContactProche({0,0,0},{5,0,0}) && !v::ContactProche({0,0,0},{8.5f,0,0}) && !v::ContactProche({0,0,0},{NAN,0,0}));
    CHECK(v::Suivre({}, {}, Etat({16,0,0},{}),0).geste==Geste::kReposer);
    CHECK(v::Suivre({}, {}, Etat({16,0,0},{50,0,0}),0).geste==Geste::kSuivre);
    for (float dt: {1.f/24,1.f/30,1.f/60,1.f/120}) {
        auto q=v::DesAngles({0,0,2.95f});
        for(int i=0;i<static_cast<int>(1.f/dt);++i){
            auto s=v::Suivre({},q,Etat({},{}),0,dt);
            CHECK(s.geste!=Geste::kReposer);
            if(s.geste==Geste::kSuivre){
                CHECK(v::EcartDeg(q,s.orientation)<280.f*dt+0.1f);
                q=s.orientation;
            }
        }
        CHECK(v::EcartDeg(q,{})<2.0f);
    }
    HnhVehicule e=Etat({},{});
    CHECK(v::Plausible(e));
    e.volant=NAN; CHECK(!v::Plausible(e));
    e.volant=0; e.orientation[0]=INFINITY; CHECK(!v::Plausible(e));
    e.orientation[0]=0; e.rotation[2]=1e6f; CHECK(!v::Plausible(e));
}
// Une copie contre un mur : sa force baisse par moities, sans jamais remonter tant qu'elle n'avance pas ; le mur parti, elle revient entiere.
void Blocage() {
    v::Butee b;
    v::V3 ici{};
    std::uint32_t t = 0xFFFFF800u;  // l'horloge du PC repasse par zero pendant l'essai
    float force = 1;
    const auto tour = [&](float gagne) { t += 16; force = b.Voir(t, ici, {5 * force, 0, 0}); ici.x += gagne * 5 * 0.016f; };  // la commande est deja reduite
    for (int k = 0; k < 120; ++k) { tour(1); CHECK(force == 1.0f); }
    float avant = 1;
    for (int k = 0; k < 120; ++k) { tour(0); CHECK(force <= avant); avant = force; }
    CHECK(force == 0.15f);
    for (int k = 0; k < 40; ++k) tour(force);
    CHECK(force == 1.0f);
    // rien ne lui est demande : une voiture arretee n'est pas une voiture bloquee
    for (int k = 0; k < 120; ++k) { t += 16; force = b.Voir(t, ici, {}); }
    CHECK(force == 1.0f);
    // le cap : au-dela de deux degres, jusqu'a moins d'un demi ; jamais un va-et-vient autour du seuil
    v::Barre c;
    CHECK(!c.Voir(1.9f) && c.Voir(2.1f) && c.Voir(1.0f) && c.Voir(0.5f) && !c.Voir(0.3f) && !c.Voir(1.9f));
}
// Une epave : personne ne la prend pour la voiture neuve garee au meme endroit, et un nouvel accord efface la marque.
void Epave() {
    v::Registre r;
    r.Accorder(1, 1, kA, {10, 10, 0}, v::kVolant, 1000);
    CHECK(r.DejaPartagee(kA, {10, 10.5f, 0}) == 1);
    r.De(1)->detruite = true;
    r.Descendre(1, 2000);
    CHECK(!r.DejaPartagee(kA, {10, 10.5f, 0}) && r.De(1)->detruite && r.De(1)->Vide());
    CHECK(r.Juger(2, 2, kA, {10, 10.5f, 0}, v::kVolant, 3).numero == 2);  // la neuve prend son propre numero
    CHECK(!r.Connaitre(1, kA, {10, 10, 0}) && r.De(1)->detruite);
    CHECK(r.Connaitre(1, kB, {10, 10, 0}) && !r.De(1)->detruite);          // le numero designe une autre voiture
    r.De(1)->detruite = true;
    r.Accorder(1, 1, kB, {10, 10, 0}, v::kVolant, 3000);
    CHECK(!r.De(1)->detruite);
}
[[maybe_unused]] const bool g_fait = (Stabilite54(), Sieges(), Volant(), Numeros(), Juger(), Mots(), Orientation(), Suivi(), Chemin(), Blocage(), Epave(), true);

}  // namespace onlineveh
