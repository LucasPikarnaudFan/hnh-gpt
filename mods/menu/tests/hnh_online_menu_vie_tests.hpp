// SPDX-License-Identifier: GPL-3.0-or-later
// 1.17 : chaque PC de la soiree a son menu F4 entier, comme dans le vrai jeu (trainer.hpp, hnh_fenetre.hpp, hnh_online_page.hpp). Sa partie est celle de la page
// « En ligne », ouverte par l'ordre du launcher, et l'hote n'agit que par sa fenetre ; tout se relit dans le jeu de celui qui recoit. Repris de l'essai de « hote »
// (tests\Hote1170.cpp), dans le jeu dur, au milieu de la soiree. Seul tests\Soiree1170.cpp les a : ils triplent le temps de compilation. Sans eux
// (tests\Partie1170.cpp), chaque PC n'a que sa partie, ouverte d'un appel, et l'hote ne commande personne.
#pragma once
#ifndef HNH_BANC_MENUS
#include "hnh_online_compare_vie_tests.hpp"

namespace menus {
constexpr bool kLa = false;
struct Corps { bool invincible = false, blessable = true, gele = false, attendu = false; std::uint32_t courseA = 0; std::set<std::uint64_t> armes; int munitions = 0; };
struct Menu { Corps corps; };
inline Menu& Le(int) { static Menu m; return m; }
constexpr const char* kNoms[quatre::kPcs] = {};
inline bool Ouverts() { return false; }
inline bool Gele(int) { return false; }
inline bool Rangee(int, const std::string&) { return false; }
inline int Rang(int, const char*) { return -1; }
inline int DepuisInvite() { return 0; }
inline void* Symbole(const char*, void* (*)(const char*)) { return nullptr; }
inline void Installer() {}
inline void Brancher(int, const std::string&) {}
inline void Preparer(quatre::Soiree&, void* (*)(const char*)) {}
inline void Debrancher(quatre::Soiree&) {}
inline void Ordonner(int, const std::string&) {}
inline std::function<void(int)>& APart() { static std::function<void(int)> f; return f; }
inline void OrdreDuLauncher(quatre::Soiree&, int) {}
}  // namespace menus
#else
#include "trainer.hpp"
#include "hnh_fenetre.hpp"
#include "hnh_online_page.hpp"
#include "hnh_online_compare_vie_tests.hpp"

#include <filesystem>
#include <process.h>

namespace menus {

constexpr bool kLa = true;
namespace ve = hnh_online::vehicules;
using quatre::E;
using quatre::Etre;
using quatre::kPcs;
using quatre::Monde;
using quatre::V3;
using Ligne = std::vector<std::string>;

// Ce que le jeu de chacun tient pour son personnage.
struct Corps {
    bool invincible = false, blessable = true, gele = false;
    float endurance = 1;
    std::uint32_t courseA = 0;      // l'allure forcee ne tient qu'un instant : il faut la redemander a chaque image
    std::set<std::uint64_t> armes;
    int munitions = 0, reparees = 0;
    bool attendu = false;           // l'hote l'amene : son personnage a le droit de changer d'endroit d'un coup
};
struct Menu {
    trainer::Trainer t;
    trainer::hnh::Fenetre f{t};
    std::uint32_t n = 0, rafraichiA = 0;
    std::vector<Ligne> vu;                   // la fenetre, telle que le moteur la montrerait
    std::deque<std::string> ordres, lignes;  // du joueur a sa fenetre ; de la bibliotheque a la page
    std::vector<std::string> messages;       // chaque phrase que sa fenetre, ou son ecran, a montree
    std::uint32_t presents = 0, anciens = 0;  // ceux dont la seance lui a deja parle ; ceux qui ont tenu la partie avant
    int hote = 0;                            // qui la tient, d'apres la seance
    bool relie = false, perdu = false;       // perdu : elle lui a dit que l'hote ne repond plus
    std::string dossier;
    Corps corps;
    hnh_online::pouvoirs::Memoire pouvoirs;  // deux memoires que le banc a quatre n'echange pas
    hnh_online::portes::Memoire portes;
};
inline std::array<std::shared_ptr<Menu>, kPcs>& Tous() { static std::array<std::shared_ptr<Menu>, kPcs> m; return m; }
inline std::string& LaRegle() { static std::string r = "cooperation"; return r; }
inline bool Ouverts() { return Tous()[0] != nullptr; }
inline Menu& Le(int k) { return *Tous()[static_cast<std::size_t>(k)]; }
inline bool Gele(int k) { return Tous()[static_cast<std::size_t>(k)] && Le(k).corps.gele; }
inline Corps& LeCorps() { static Corps sansMenu; return Tous()[static_cast<std::size_t>(quatre::g_qui)] ? Le(quatre::g_qui).corps : sansMenu; }
inline bool Moi(const std::uint64_t* a) { return a[0] == Monde::moi; }
// Le clavier de ce PC, lu comme le menu le lit : par son propre lecteur (hnh_touches.hpp) quand il existe.
template <class M> bool Touche(M& m, int t) {
    if constexpr (requires { m.appuis; }) return m.appuis.Enfoncee(t, m.ms, [&m](int vk) { return static_cast<int>(m.touches.Lire(vk)); });
    else return m.touches.count(t) != 0;
}
inline bool LaTouche(int t) { return Touche(*quatre::g_m, t); }
constexpr const char* kNoms[kPcs] = {"Ana", "Zoé", "Léo", "Max"};

// ------------------------------------------------------------------ les fonctions que seul le menu F4 emploie. Donnees au personnage d'un autre, c'est une faute.
inline void Installer() {
    auto& t = quatre::Ajouts();
    const auto n = [&t](const char* nom, quatre::Fait q) { t[shvi::sdk::EngineHash(nom)] = q; };
    const auto neuve = [&](const char* nom, quatre::Fait q) {  // le jeu dur, la foule ou la garde-robe l'ont peut-etre deja
        const auto h = shvi::sdk::EngineHash(nom);
        if (!t.count(h) && !quatre::Fonctions().count(h) && !foule::Fonctions().count(h)) t[h] = q;
    };
    const quatre::Fait rien = [](Monde&, const std::uint64_t*, std::uint64_t*) {};
    n("SET_ENTITY_INVINCIBLE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        if (!Moi(a)) return m.Faute("quelqu'un d'autre est rendu invincible");
        LeCorps().invincible = (a[2] & 0xFF) != 0;
    });
    n("SET_ENTITY_CAN_BE_DAMAGED", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        if (!Moi(a)) return m.Faute("la protection d'un autre est changee");
        LeCorps().blessable = (a[2] & 0xFF) != 0;
    });
    n("GET_ENTITY_CAN_BE_DAMAGED", [](Monde&, const std::uint64_t* a, std::uint64_t* r) { r[0] = !Moi(a) || LeCorps().blessable; });
    n("FREEZE_ENTITY_POSITION", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        if (Moi(a)) LeCorps().gele = (a[2] & 0xFF) != 0;
        else if (const Etre* e = E(m, a); e && !e->voiture) m.Faute("quelqu'un d'autre est gele");
    });
    if (const auto avant = t.find(shvi::sdk::EngineHash("SET_PED_MOVE_RATE_OVERRIDE")); avant != t.end()) {
        static quatre::Fait dure;
        dure = avant->second;
        n("SET_PED_MOVE_RATE_OVERRIDE", [](Monde& m, const std::uint64_t* a, std::uint64_t* r) {
            if (Moi(a) && shvi_u2f(a[2]) > 1.05f && shvi_u2f(a[2]) <= 1.15f) LeCorps().courseA = m.ms;
            dure(m, a, r);
        });
    }
    n("SET_ENTITY_COORDS", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        Etre* e = E(m, a);
        if (!Moi(a) || !e || e->dans) return m.Faute("un autre que le joueur, ou quelqu'un d'assis, est deplace");
        if (!LeCorps().attendu) m.Faute("le joueur est deplace, sans que l'hote l'ait demande");
        const V3 la = quatre::Vec(a + 2);
        e->pos = {la.x, la.y, quatre::SolPres(la.x, la.y, la.z)}, e->vit = {};  // un metre au-dessus du sol : il retombe sur ses pieds
    });
    neuve("_RESTORE_PED_STAMINA", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        if (!Moi(a)) return m.Faute("l'endurance d'un autre est changee");
        LeCorps().endurance = std::min(1.0f, LeCorps().endurance + shvi_u2f(a[2]));
    });
    // Personne ne porte de gilet ce soir : la jauge du torse n'existe pas (hnh_gilet.hpp).
    neuve("VI_GET_PED_VITAL_MAX", [](Monde&, const std::uint64_t*, std::uint64_t* r) { r[0] = shvi_f2u(-1.0f); });
    neuve("VI_GET_PED_VITAL", [](Monde&, const std::uint64_t*, std::uint64_t* r) { r[0] = shvi_f2u(-1.0f); });
    neuve("VI_SET_PED_VITAL", [](Monde& m, const std::uint64_t*, std::uint64_t*) { m.Faute("une jauge qui n'existe pas est ecrite"); });
    // La police. Un script qui met des etoiles remonte d'abord le maximum (0x2367480) : le maximum a zero ne suffit donc pas contre lui.
    n("SET_MAX_WANTED_LEVEL", [](Monde&, const std::uint64_t* a, std::uint64_t*) { foule::LaRue().maximum = static_cast<int>(a[0]); });
    n("VI_RAISE_PLAYER_WANTED_LEVEL", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        const int e = static_cast<int>(a[2]);
        foule::LaRue().maximum = std::max(foule::LaRue().maximum, e);
        m.etoiles = std::max(m.etoiles, e);
    });
    n("GET_WANTED_SCORE", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { r[0] = static_cast<std::uint64_t>(m.etoiles * 100); });
    n("IS_LAW_INCIDENT_ACTIVE", [](Monde& m, const std::uint64_t*, std::uint64_t* r) { r[0] = m.etoiles > 0; });
    n("HNH_GIVE_ITEM", [](Monde& m, const std::uint64_t* a, std::uint64_t*) {
        if (Moi(a)) LeCorps().armes.insert(a[2]);
        else if (!quatre::UneArme(a[2])) m.Faute("une arme que le jeu n'a pas est donnee");
    });
    neuve("SET_PED_AMMO_BY_TYPE", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Moi(a)) ++LeCorps().munitions; else m.Faute("des munitions pour un autre"); });
    neuve("SET_VEHICLE_FIXED", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Etre* e = E(m, a)) e->moteur = e->caisse = 1, ++LeCorps().reparees; });
    neuve("SET_VEHICLE_FORWARD_SPEED", [](Monde& m, const std::uint64_t* a, std::uint64_t*) { if (Etre* e = E(m, a)) e->vit = {}; });
    for (const char* q : {"ARE_WITNESSES_ACTIVE", "HNH_ITEM_TYPE", "_ENABLE_DISPATCH_LAW_2", "_SET_DISABLE_PLAYER_WANTED_LEVEL", "SET_VEHICLE_PETROL_TANK_HEALTH", "VI_CREATE_VEHICLE_ASYNC"}) neuve(q, rien);
}

// ------------------------------------------------------------------ la bibliotheque du reseau : ce que la page demande en plus de la partie
// Une valeur de texte : un guillemet, puis le texte, et pas de guillemet a la fin (hnh_online_lignes.hpp).
inline std::int32_t LigneSuivante(char* b, std::uint32_t taille) {
    const int k = quatre::g_qui, hote = foule::LHoteDe(*quatre::g_c);
    Menu& m = Le(k);
    const auto* const postes = quatre::g_c->p.data();
    const auto& poste = postes[k];
    // 1.17 : la partie change de mains. La seance n'a perdu que celui qui est parti ; les autres se relient au nouvel hote, et elle n'en dit rien. Si l'hote
    // s'est tu, elle dit qu'il ne repond plus, et la partie attend (transport\src\seance.rs, session\src\invite.rs).
    const bool suite = foule::SaitChanger(*quatre::g_c), change = suite && m.relie && poste.ouvert && poste.phase == HNH_REJOINT;
    if (!poste.connu && !change) return m.presents = 0, m.relie = m.perdu = false, 0;
    if (!std::exchange(m.relie, true)) {
        m.hote = hote, m.anciens = 0;
        m.lignes.push_back(k ? "droits\tmoi\tmods=false" : "droits\tmoi\tmods=true");
        m.lignes.push_back("regles\t{\"combat\":\"" + LaRegle() + "\",\"passif_permis\":true}");
    }
    std::uint32_t la = change ? m.presents : poste.presents;
    for (int p = 0; suite && p < kPcs; ++p) {
        if (m.presents >> p & 1u && postes[p].ouvert && postes[p].phase == HNH_REJOINT) la |= 1u << p;
        if (change && !postes[p].ouvert) la &= ~(1u << p);
    }
    if (change && !postes[hote].ouvert) {
        la = m.presents;
        if (!std::exchange(m.perdu, true)) m.lignes.push_back("annonce\thote.perdu\ttexte=\"L'hôte ne répond plus. La partie est en pause, on l'attend.");
    } else if (!change && m.hote != hote) {
        m.anciens |= 1u << m.hote, m.hote = hote, m.perdu = false;
        m.lignes.push_back(std::string("hote\treleve\tms=60\tvoulu=true\tmoi=") + (hote == k ? "true" : "false"));
    }
    if (hote == k && (la & ~m.presents & m.anciens)) m.lignes.push_back("hote\tretour");
    for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) {
        if (!((la ^ m.presents) >> p & 1u)) continue;
        const std::string place = "place=" + std::to_string(p);
        m.lignes.push_back(la >> p & 1u ? "joueur\tla\t" + place + "\tid=\"id-" + std::to_string(p) + "\tnom=\"" + kNoms[p] + "\trole=\"" + (p ? "membre" : "proprietaire") + "\tpresent=true\tping=31"
                                                    : "joueur\tparti\t" + place);
    }
    m.presents = la;
    if (m.lignes.empty()) return 0;
    const std::string s = m.lignes.front();
    m.lignes.pop_front();
    if (s.size() >= taille) return 0;
    std::memcpy(b, s.c_str(), s.size() + 1);
    return static_cast<std::int32_t>(s.size());
}
inline int& DepuisInvite() { static int n = 0; return n; }  // des ordres de l'hote envoyes par un autre : la bibliotheque les refuse
inline std::function<void(int)>& APart() { static std::function<void(int)> f; return f; }  // « Continuer sans lui » : ce joueur-la tient maintenant la partie
inline void* Symbole(const char* nom, void* (*dessous)(const char*)) {
    if (!Ouverts()) return nullptr;
    static void* (*reste)(const char*) = nullptr;
    reste = dessous;
    const auto est = [nom](const char* n) { return !std::strcmp(nom, n); };
    if (est("hnh_online_ouvrir")) return reinterpret_cast<void*>(+[](const char*) -> std::int32_t {  // une seance neuve ; l'ancien hote revient chez le nouveau
        const int k = quatre::g_qui, hote = foule::LHoteDe(*quatre::g_c);
        Le(k).relie = Le(k).perdu = false, Le(k).presents = 0;
        return k || (hote && quatre::g_c->p.data()[hote].ouvert) ? quatre::g_c->Rejoindre(k, "HNH1-QUATRE") : quatre::g_c->Heberger(0);
    });
    if (est("hnh_online_demander")) return reinterpret_cast<void*>(+[](const char* quoi) -> std::int32_t {
        if (quoi && std::strstr(quoi, "a_part") && APart()) APart()(quatre::g_qui);
        return 0;
    });
    if (est("hnh_online_ligne")) return reinterpret_cast<void*>(+[](char* b, std::uint32_t n) -> std::int32_t { return LigneSuivante(b, n); });
    if (est("hnh_online_envoyer_evenement")) return reinterpret_cast<void*>(+[](const HnhEvenement* e) -> std::int32_t {
        if (e->sorte == HNH_EV_MESSAGE && e->numero >> 16 == 0x484Du && quatre::g_qui != foule::LHoteDe(*quatre::g_c)) return ++DepuisInvite(), -4;  // services\noyau : seulement de l'hote
        static const auto envoyer = reinterpret_cast<std::int32_t (*)(const HnhEvenement*)>(reste("hnh_online_envoyer_evenement"));
        return envoyer(e);
    });
    return nullptr;
}

// ------------------------------------------------------------------ une image du menu : l'ordre de trainer_main.cpp
inline std::vector<Ligne> Lire(const std::string& texte) {
    std::vector<Ligne> l;
    for (std::size_t k = 0; k < texte.size();) {
        const std::size_t fin = std::min(texte.find('\n', k), texte.size());
        Ligne mots;
        for (std::size_t d = k; d <= fin;) {
            const std::size_t f = std::min(texte.find('\t', d), fin);
            mots.push_back(texte.substr(d, f - d));
            d = f + 1;
        }
        if (fin > k) l.push_back(std::move(mots));
        k = fin + 1;
    }
    return l;
}
inline void Noter(Menu& m, const std::string& phrase) {
    if (phrase.empty() || (!m.messages.empty() && m.messages.back() == phrase)) return;
    m.messages.push_back(phrase);
    if (std::getenv("HNH_PHRASES")) std::printf("      PC %d lit : %s\n", quatre::g_qui + 1, phrase.c_str());
}
inline void Image(int k) {
    Menu& m = Le(k);
    const std::uint32_t now = quatre::g_m->ms;
    if (now - m.rafraichiA > 2000 || m.t.MenuDirty()) m.t.TakeMenuDirty(), m.rafraichiA = now, m.t.Refresh();
    m.t.SetMenuOuvert(m.f.Ouverte());
    m.f.LaPageEnLigne().Prevenir();
    m.t.Tick();
    m.f.AvantCommandes(now);
    for (; !m.ordres.empty(); m.ordres.pop_front()) {
        trainer::hnh::Ordre o;
        if (trainer::hnh::LireOrdre(std::to_string(++m.n) + "\t" + m.ordres.front(), o)) m.f.Faire(o);
    }
    const std::string texte = m.f.Suite(now);
    if (!texte.empty() && texte != "B\n") {
        auto l = Lire(texte);
        for (const Ligne& x : l) if (x[0] == "M" && x.size() > 3) Noter(m, x[3]);
        if (std::any_of(l.begin(), l.end(), [](const Ligne& x) { return x[0] == "O"; })) m.vu = std::move(l);
    }
    if (!m.f.Ouverte()) Noter(m, m.f.LaPageEnLigne().AEcran(now));
}

// ------------------------------------------------------------------ avant et apres la soiree
// Avant de construire la soiree : chacun de ses PC recoit un menu, et la partie de ce menu a la place de la sienne.
inline void Brancher(int joueurs, const std::string& regle) {
    Tous() = {};
    LaRegle() = regle;
    DepuisInvite() = 0;
    static int suivant, combien;
    suivant = 0, combien = joueurs;
    quatre::UneAutrePartie() = [](Monde& monde) -> std::shared_ptr<hnh_online::Partie> {
        const int k = suivant++;
        if (k >= combien) return std::make_shared<hnh_online::Partie>();
        const auto avant = std::exchange(quatre::g_m, &monde);
        auto& m = Tous()[static_cast<std::size_t>(k)] = std::make_shared<Menu>();
        quatre::g_m = avant;
        return {std::shared_ptr<void>{}, &m->f.LaPageEnLigne().LaPartie()};  // elle est au menu, qui s'en va le premier (Debrancher)
    };
    quatre::AussiAChacun() = [](int k) {
        if (auto& m = Tous()[static_cast<std::size_t>(k)]) std::swap(hnh_online::pouvoirs::M(), m->pouvoirs), std::swap(hnh_online::portes::M(), m->portes);
    };
}
// La soiree construite : le dossier de chacun, son horloge, ses touches.
inline void Preparer(quatre::Soiree& s, void* (*bibliotheque)(const char*)) {
    static quatre::Soiree* la;
    la = &s;
    _putenv_s("SHVI_EXPERIMENTAL_VEHICLE", "1");
    const auto ecrire = [](const std::string& ou, const char* texte) { if (std::FILE* f = std::fopen(ou.c_str(), "wb")) std::fputs(texte, f), std::fclose(f); };
    for (int k = 0; k < kPcs; ++k) {
        if (!Tous()[static_cast<std::size_t>(k)]) continue;
        const quatre::Soiree::Chez ici(s, k);
        Menu& m = Le(k);
        const auto ou = std::filesystem::temp_directory_path() / ("hnh-banc-" + std::to_string(_getpid())) / std::to_string(k);
        std::filesystem::remove_all(ou);
        std::filesystem::create_directories(ou);
        m.dossier = ou.string() + "\\";
        ecrire(m.dossier + "hnh_en_ligne.txt", "1"), ecrire(m.dossier + "ordre.json", "{}");
        m.t.SetClock([k] { return la->P(k).monde.ms; });
        m.t.SetClavier(&LaTouche, [] { return true; });
        m.t.SetModelList({"rouge  0x4A107770FE63D53A"});
        m.t.Refresh();
        auto& page = m.f.LaPageEnLigne();
        m.f.LesAides().enfoncee = &LaTouche, m.f.LesAides().devant = +[] { return true; };
        _putenv_s("HNH_ONLINE_ORDRE", "");
        m.f.Dossier(m.dossier);
        m.t.settings.allowExperimental = !k;  // les autres n'ont jamais coche « Montrer les essais »
        page.attenteDroits = 600000;
        page.lirePapiers = [] { return std::string(); };  // le presse-papiers du joueur n'est jamais touche par un essai
        page.ecrirePapiers = [](const std::string&) { return true; };
        page.LaPartie().Brancher({[] { return true; }, [] { return true; }, bibliotheque});
        page.LaPartie().mission = [](const shvi_entity_ref&) { return false; };
        s.P(k).menu = [k] { Image(k); };
    }
}
inline void Debrancher(quatre::Soiree& s) {
    for (int k = 0; k < kPcs; ++k) {
        auto& m = Tous()[static_cast<std::size_t>(k)];
        if (!m) continue;
        s.P(k).menu = nullptr;
        std::error_code e;
        std::filesystem::remove_all(m->dossier, e);
        const quatre::Soiree::Chez ici(s, k);
        std::swap(hnh_online::pouvoirs::M(), m->pouvoirs), std::swap(hnh_online::portes::M(), m->portes);  // il s'en va d'ici : ce qu'il a branche est a lui
        auto part = std::move(m);
        std::swap(hnh_online::pouvoirs::M(), part->pouvoirs), std::swap(hnh_online::portes::M(), part->portes);
        part.reset();
        hnh_online::pouvoirs::M() = {}, hnh_online::portes::M() = {};
    }
    quatre::UneAutrePartie() = nullptr;
    quatre::AussiAChacun() = nullptr;
}

// ------------------------------------------------------------------ ce que fait un joueur dans sa fenetre
inline void Ordonner(int k, const std::string& ordre) { Le(k).ordres.push_back(ordre); }
// Le launcher a prepare une partie, d'un clic : elle s'ouvre des que son personnage est la.
inline void OrdreDuLauncher(quatre::Soiree& s, int k) {
    const quatre::Soiree::Chez ici(s, k);
    Menu& m = Le(k);
    _putenv_s("HNH_ONLINE_ORDRE", (m.dossier + "ordre.json").c_str());
    m.f.LaPageEnLigne().Dossier(m.dossier);
    _putenv_s("HNH_ONLINE_ORDRE", "");
}
inline const Ligne* Rangee(int k, const std::string& id) {
    for (const Ligne& l : Le(k).vu) if (l[0] == "O" && l.size() > 4 && l[1] == id) return &l;
    return nullptr;
}
inline int Rang(int k, const std::string& nom) {  // dans la liste « Pour qui » que la fenetre montre
    for (const Ligne& l : Le(k).vu)
        if (l[0] == "L" && l.size() > 2 && l[1] == "online.hote.qui")
            for (std::size_t i = 2; i < l.size(); ++i) if (l[i] == nom) return static_cast<int>(i) - 2;
    return -1;
}
inline bool Lu(int k, const std::string& bout, std::size_t depuis = 0) {
    const auto& l = Le(k).messages;
    return std::any_of(l.begin() + static_cast<std::ptrdiff_t>(std::min(depuis, l.size())), l.end(), [&](const std::string& s) { return s.find(bout) != std::string::npos; });
}

}  // namespace menus
#endif
