// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : ce que la foule partagee fait de plus que marcher (1.16.1). Lu a la toute fin de hnh_online_monde.hpp, dans son espace de noms.
//   Se battre, tirer. Le maitre lit qui se bat, contre qui et avec quoi, et a chaque image qui tire. Les autres le montrent : l'arme en main, la pose, la
//     balle, le bras. Une balle montree ne blesse personne. Celle qui vise un ami le blesse chez lui, une seule fois : le maitre le decide et le lui dit.
//   La police. Un seul groupe, une seule recherche : celle du maitre. Qui prend des etoiles le lui dit, il les prend aussi, et les dit a tous.
// Ce qui a ferme ou fige des jeux, et n'est donc pas fait ici : l'ordre de se battre donne a une copie (son propre cerveau tuerait le joueur), une balle
// qui passe par moi (« sans degat », elle blesse quand meme), ecrire la vie d'un animal jamais blesse (VI:MP nº 709), un ordre a quelqu'un de simplifie.
#pragma once
#include "hnh_online_combat.hpp"

namespace hnh_online::monde {

inline constexpr std::uint32_t kBlessure = 0x4842u;                       // famille HB : numero = famille << 16 | genre (1 coup, 2 balle, 3 morsure)
inline constexpr std::uint32_t kPolicier = 0xA49E591Cu, kLoi = 0x11CA4541u;  // les groupes « COP » et « LAW »
inline constexpr float kTireurM = 60, kPoingM = 2.2f, kSolM = 45;          // un tireur touche jusque-la ; un poing ; un animal recoit des ordres jusque-la
inline constexpr float kParMessage = 150, kParSeconde = 300;               // sur mille : le plus qu'un message, puis une seconde, peuvent me prendre
inline constexpr std::uint32_t kPoingMs = 900, kBrasTenduMs = 260;

inline combat::Point Pt(const V3& v) { return {v.x, v.y, v.z}; }
inline float Hasard() {
    std::uint32_t& h = M().hasard;
    h ^= h << 13; h ^= h >> 17; h ^= h << 5;
    return static_cast<float>(h >> 8) / 16777216.0f;
}
inline Ref LeJoueur(const Contexte& c, std::uint32_t j) { return j == c.ma_place ? c.moi : j < HNH_JOUEURS ? c.pantin[j] : Ref{}; }
inline std::uint32_t EnMain(const Ref& r) {
    if (!M().a[kArme]) return 0;
    alignas(16) std::uint64_t h[2] = {};
    Jeu<bool>("GET_CURRENT_PED_WEAPON", r.lo, r.hi, shvi_p2u(h), 0, false);
    return static_cast<std::uint32_t>(h[0]);
}
inline bool MonDependant(const Contexte& c, std::uint32_t j) { return j < HNH_JOUEURS && j != c.ma_place && (c.presents >> j & 1u) && Maitre(c, j) == c.ma_place; }
inline bool Envoyer1(Contexte& c, HnhEvenement& e) { e.de = c.ma_place; return c.api && c.api->envoyer_evenement && c.api->envoyer_evenement(&e) >= 0; }

// ================================================================== le maitre lit
// Contre qui, et avec quoi. Un combat se relit a chaque passage ; sinon toutes les six dixiemes de seconde, plus vite quand le jeu dit qu'on vise un joueur.
inline void LireLeCombat(const Contexte& c, Suivie& s, std::uint8_t rond) {
    const Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    const Ref& r = s.r;
    if (!m.a[kCombat]) return;
    const bool alerte = m.alerteA.Recent(t, 3000);
    if (rond % 4 != 1 && !s.combat && !(alerte && rond % 2)) return;
    const bool avant = s.combat, quelquun = Jeu<bool>("IS_PED_IN_COMBAT", r.lo, r.hi, std::uint64_t{0}, std::uint64_t{0});
    s.e.cible = 0xFFFF;
    if (quelquun || alerte || avant || rond % 8 == 1)
        for (std::uint32_t j = 0; j < HNH_JOUEURS && s.e.cible == 0xFFFF; ++j)
            if (const Ref lui = LeJoueur(c, j); Quelquun(lui) && Jeu<bool>("IS_PED_IN_COMBAT", r.lo, r.hi, lui.lo, lui.hi)) s.e.cible = static_cast<std::uint16_t>(j);
    s.combat = quelquun || s.e.cible != 0xFFFF;
    if (rond % 8 == 1 || (s.combat && (!avant || rond % 4 == 1)))
        if (const std::uint32_t arme = EnMain(r); arme != s.e.arme || !avant) s.e.arme = arme, s.fusil = !s.animal && arme && s.combat && combat::moteur().jeu.Balle(arme);
    if (m.s[kGroupe] && !s.animal && (!s.campA.su || (s.combat && !avant))) {
        s.campA.Mettre(t);
        const std::uint32_t camp = static_cast<std::uint32_t>(Jeu<std::uint64_t>("GET_PED_RELATIONSHIP_GROUP_HASH", r.lo, r.hi));
        s.police = camp == kPolicier || camp == kLoi;
        Memoire& n = M();  // un camp qui se bat et que nous ne connaissons pas : note une fois, le journal dira si la police se reconnait bien
        if (s.combat && !s.police && n.campsNotes < n.camps.size() && std::find(n.camps.begin(), n.camps.end(), camp) == n.camps.end()) {
            n.camps[n.campsNotes++] = camp;
            Noter("hnh_foule1161 camp=%08X", camp);
        }
    }
}
inline bool AuxMains(const Suivie& s) { return s.melee || !s.fusil; }
inline std::uint32_t DrapeauxDuCombat(const Suivie& s, std::uint32_t t) {
    std::uint32_t d = s.police ? HNH_W_POLICE : 0u;
    if (!s.combat) return d | (s.melee ? HNH_W_BAGARRE : 0u);
    d |= AuxMains(s) ? HNH_W_BAGARRE : HNH_W_VISE;
    return d | ((AuxMains(s) ? s.coupA : s.tirA).Recent(t, 300) ? HNH_W_TIRE : 0u);
}
// Ce tir, ce coup, touche-t-il l'ami vise ? Chez moi son personnage ne perd rien : c'est ici que cela se decide, et seulement ici.
inline void Toucher(Contexte& c, Suivie& s, std::uint32_t genre) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms, j = s.e.cible;
    if (!MonDependant(c, j) || !c.frais[j]) return;
    if (s.police && pouvoirs::SansPolice(j)) return;  // 1.17 : la police le laisse tranquille
    const HnhEtat& lui = c.etat[j];
    if (!(lui.drapeaux & HNH_VIVANT) || (lui.drapeaux & (HNH_PAUSE | HNH_EN_MISSION))) return;
    const V3 la = De(lui.pos), ici = De(s.e.pos);
    const float loin = Long(Moins(la, ici));
    if (!(loin < (genre == 2 ? kTireurM : 3.5f))) return;
    float chance = genre == 1 ? 0.6f : 0.8f;
    if (genre == 2) {
        const Ref corps = c.pantin[j];
        if (!Quelquun(corps) || !tables::Entier(s.r, Long(Moins(ici, m.moi)) < kEntierM) || !tables::Entier(corps, Long(Moins(la, m.moi)) < kEntierM)) return;
        if (s.ligneA.Depuis(t, 250)) {
            s.ligneA.Mettre(t);
            s.ligne = !m.s[kLigne] || Jeu<bool>("HAS_ENTITY_CLEAR_LOS_TO_ENTITY", s.r.lo, s.r.hi, corps.lo, corps.hi, true, true);
        }
        if (!s.ligne) return;
        const float adresse = m.s[kAdresse] ? static_cast<float>(Jeu<int>("GET_PED_ACCURACY", s.r.lo, s.r.hi)) / 100.0f : 0.35f;
        chance = std::clamp(adresse, 0.1f, 0.9f) * std::clamp(1.2f - loin / 50.0f, 0.15f, 1.0f) * (Long(De(lui.vitesse)) > 4 ? 0.6f : 1.0f) * (lui.vehicule ? 0.4f : 1.0f);
    }
    if (Hasard() > chance) return;
    Memoire::ABlesser& b = m.aBlesser[j];
    b.force = std::min(b.force + (genre == 3 ? 70.0f : 40.0f), 2 * kParMessage);
    b.ou = ici;
    b.genre = genre;
    b.arme = genre == 2 ? s.e.arme : combat::regles::kMainsNues;
    b.numero = s.e.numero;
    b.quand.Mettre(t);
}
// Regroupees : quatre messages par seconde et par ami, au plus. Refuse, le meme est redit.
inline void DireLesBlessures(Contexte& c) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    for (std::uint32_t j = 0; j < HNH_JOUEURS; ++j) {
        Memoire::ABlesser& b = m.aBlesser[j];
        if (!(b.force > 0)) continue;
        if (!MonDependant(c, j) || !b.numero || b.quand.Depuis(t, 3000)) { b.force = 0; continue; }
        if (!b.ditA.Depuis(t, 250)) continue;
        b.ditA.Mettre(t);
        HnhEvenement e{};
        e.sorte = HNH_EV_MESSAGE;
        e.vers = j;
        e.numero = kBlessure << 16 | b.genre;
        e.a = b.numero | static_cast<std::uint64_t>(b.arme) << 32;
        e.b = m.suiteB + 1;
        e.force = std::min(b.force, kParMessage);
        Vers(e.pos, b.ou);
        if (!Envoyer1(c, e)) continue;
        ++m.suiteB;
        ++m.blessuresDites;
        b.force -= e.force;
    }
}
// Aux mains, ou un animal qui mord : le jeu ne dit pas quand le coup part. Un coup toutes les neuf dixiemes de seconde, a longueur de bras.
inline void Cogner(Contexte& c, Suivie& s) {
    const std::uint32_t t = c.temps_ms, j = s.e.cible;
    if (!s.coupA.Depuis(t, kPoingMs) || (j >= HNH_JOUEURS && !s.melee)) return;
    if (j < HNH_JOUEURS) {
        const Ref lui = LeJoueur(c, j);
        if (!Vivant(lui) || Long(Moins(Ou(lui), De(s.e.pos))) > kPoingM) return;
    }
    s.coupA.Mettre(t);
    if (j < HNH_JOUEURS) Toucher(c, s, s.animal ? 3 : 1);
}
// La police du maitre ne connait que lui. Un policier bien plus pres d'un ami du groupe s'en prend a cet ami : un par seconde, et rarement le meme.
inline void Rediriger(Contexte& c) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (m.groupe <= 0 || !m.s[kOrdreCombat] || !combat::Montre(2) || !m.redirigeA.Depuis(t, 1000)) return;
    m.redirigeA.Mettre(t);
    for (Suivie* s : m.rang) {
        if (s->voiture || !s->police || !s->combat || s->e.cible != c.ma_place || Quelquun(s->sur) || s->reactionA.Recent(t, 8000)) continue;
        const V3 ici = De(s->e.pos);
        const float deMoi = Long(Moins(ici, m.moi));
        for (std::uint32_t j = 0; j < HNH_JOUEURS; ++j) {
            const Ref lui = LeJoueur(c, j);
            if (!MonDependant(c, j) || pouvoirs::SansPolice(j) || !c.frais[j] || !Vivant(lui) || (c.etat[j].drapeaux & (HNH_PAUSE | HNH_EN_MISSION)) || !(c.etat[j].drapeaux & HNH_VIVANT)) continue;
            const float deLui = Long(Moins(ici, De(c.etat[j].pos)));
            if (deLui > 40 || deLui > deMoi * 0.5f || !tables::Entier(s->r, deMoi < kEntierM) || !tables::Entier(lui, Long(Moins(De(c.etat[j].pos), m.moi)) < kEntierM)) continue;
            s->reactionA.Mettre(t);
            Ordonner("policier vers un ami", t);
            Jeu("TASK_COMBAT_PED", s->r.lo, s->r.hi, lui.lo, lui.hi, 0u, 0, 0, 16);
            return;
        }
    }
}
// 1.17, « Plus de police » : un policier de ma rue qui se bat deja contre quelqu'un qu'elle doit laisser reprend sa ronde. Un par passage, et deux secondes
// avant de le redire au meme : le jeu met un instant a changer de tache.
inline void CalmerLaPolice(Contexte& c) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    for (Suivie* s : m.rang) {
        const std::uint32_t j = s->e.cible;
        if (s->voiture || !s->police || !s->combat || j >= HNH_JOUEURS || j == c.ma_place || !pouvoirs::SansPolice(j) || s->reactionA.Recent(t, 2000) || s->mission) continue;
        const float loin = Long(Moins(De(s->e.pos), m.moi));
        if (loin > 72 || !tables::Entier(s->r, loin < kEntierM) || !m.a[kFlaner] || Quelquun(SaVoiture(s->r))) continue;
        s->reactionA.Mettre(t);
        Ordonner("policier rappele", t);
        Jeu("TASK_WANDER_STANDARD", s->r.lo, s->r.hi, Jeu<float>("GET_ENTITY_HEADING", s->r.lo, s->r.hi), 0);
        return;
    }
}
// A chaque image : qui tire, qui frappe. IS_PED_SHOOTING n'est vrai qu'un instant : lu six fois par seconde, un tir sur deux passait inapercu.
inline void LireLesTirs(Contexte& c) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (m.s[kCompte] && m.compteA.Depuis(t, 400)) {
        m.compteA.Mettre(t);
        for (std::uint32_t j = 0; j < HNH_JOUEURS; ++j)
            if (const Ref lui = LeJoueur(c, j); Quelquun(lui) && Jeu<int>("COUNT_PEDS_IN_COMBAT_WITH_TARGET", lui.lo, lui.hi, 0u) > 0) { m.alerteA.Mettre(t); break; }
    }
    int regards = 10;
    for (Suivie* s : m.rang) {
        if (s->voiture || !s->combat || (s->e.drapeaux & HNH_W_MORT)) { s->feu = false; continue; }
        if (AuxMains(*s)) { Cogner(c, *s); continue; }
        if (!m.a[kTir] || regards-- <= 0) continue;
        const bool feu = Jeu<bool>("IS_PED_SHOOTING", s->r.lo, s->r.hi);
        if (feu && (!s->feu || s->tirA.Depuis(t, 150))) { s->tirA.Mettre(t); ++m.tirsLus; Toucher(c, *s, 2); }
        s->feu = feu;
    }
    DireLesBlessures(c);
    Rediriger(c);
    CalmerLaPolice(c);
}
// Un ami vient de frapper celui-ci. Le vrai ne le savait pas : sa vie baissait, et il continuait sa route. Il se defend, ou il fuit.
inline void Riposter(Contexte& c, Suivie& s, std::uint32_t de) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    const Ref lui = LeJoueur(c, de), &r = s.r;
    if (!combat::Montre(1) || s.animal || s.mission || (s.police && pouvoirs::SansPolice(de)) || !Vivant(lui) || s.reactionA.Recent(t, 4000) || s.e.cible == de || Quelquun(SaVoiture(r)) ||
        Jeu<bool>("IS_PED_DEAD_OR_DYING", r.lo, r.hi, true)) return;
    if (!tables::Entier(r, Long(Moins(De(s.e.pos), m.moi)) < kEntierM) || !tables::Entier(lui, Long(Moins(Ou(lui), m.moi)) < kEntierM)) return;
    const std::uint32_t arme = EnMain(r);
    const bool brave = s.police || (arme && arme != combat::regles::kMainsNues) || (s.e.numero & 1u);
    s.reactionA.Mettre(t);
    m.alerteA.Mettre(t);
    if (brave && m.s[kOrdreCombat]) {
        Ordonner("riposte", t);
        Jeu("TASK_COMBAT_PED", r.lo, r.hi, lui.lo, lui.hi, 0u, 0, 0, 16);
    } else if (m.s[kOrdreFuite]) {
        Ordonner("fuite", t);
        Jeu("TASK_FLEE_PED", r.lo, r.hi, lui.lo, lui.hi, 0, 0);
    }
}

// ================================================================== les autres montrent
// Son arme dans sa main. Vrai : elle y est. Pour toute la foule, une demarche a la fois ; seulement une arme a balles : une roquette montree serait vraie.
inline bool Equiper(const Contexte& c, Copie& k) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms, cle = k.e.arme;
    const Ref& r = k.r;
    if (!cle || k.bete) return false;
    if (k.enMain != cle || k.mainA.Depuis(t, 1000)) {
        if (k.enMain != cle && k.mainA.Recent(t, 250)) return false;
        k.mainA.Mettre(t);
        k.enMain = EnMain(r);
    }
    if (k.enMain == cle) return true;
    if (!m.s[kPossede] || !m.s[kArmeValide] || !m.s[kPrendreArme] || m.equipeA.Recent(t, 300) || k.armeA.Recent(t, 1000)) return false;
    if (!combat::moteur().jeu.Balle(cle) || !Jeu<bool>("IS_WEAPON_VALID", cle)) return k.armeA.Mettre(t), false;
    if (Jeu<bool>("HAS_PED_GOT_WEAPON", r.lo, r.hi, cle, 0, false)) {
        m.equipeA.Mettre(t);
        k.armeA.Mettre(t);
        Ordonner("prendre arme", t);
        Jeu("SET_CURRENT_PED_WEAPON", r.lo, r.hi, cle, true, 0, false, false, 4);
        return false;
    }
#ifdef HNH_ONLINE_PANTINS
    if (k.dons >= 2 || k.donA.Recent(t, 3000) || !m.s[kDonner] || !m.s[kSac]) return false;
    k.donA.Mettre(t);
    // Jamais dans mon propre sac, meme si le jeu en donnait un seul pour deux.
    if (!pantins::SacsDistincts(Jeu<std::int32_t>("_INVENTORY_GET_INVENTORY_ID_FROM_PED", c.moi.lo, c.moi.hi), Jeu<std::int32_t>("_INVENTORY_GET_INVENTORY_ID_FROM_PED", r.lo, r.hi))) return false;
    ++k.dons;
    m.equipeA.Mettre(t);
    Ordonner("donner arme", t);
    Jeu<std::int32_t>("HNH_GIVE_ITEM", r.lo, r.hi, cle, 0u, 1);
#endif
    return false;
}
// Ou est celui qu'il vise : un joueur, moi compris ; sinon, vingt metres devant lui.
inline V3 SaCible(const Contexte& c, const Copie& k) {
    const std::uint32_t j = k.e.cible;
    if (j == c.ma_place) return M().moi;
    if (j < HNH_JOUEURS && (c.presents >> j & 1u)) {
        if (const Ref lui = c.pantin[j]; Vivant(lui)) return Ou(lui);
        if (c.frais[j]) return De(c.etat[j].pos);
    }
    const float a = k.e.cap * kRad;
    return Plus(k.ici, {-std::sin(a) * 20, std::cos(a) * 20, 0});
}
// Vrai : il vise, l'ordre de ce passage est donne. Les memes ordres que pour les autres joueurs (hnh_online_pantins.hpp).
inline bool Viser(const Contexte& c, Copie& k) {
    const HnhMonde& e = k.e;
    if (!(e.drapeaux & HNH_W_VISE) || k.bete || !combat::Montre(1) || !M().s[kViser] || !Equiper(c, k)) return false;
    const std::uint32_t t = c.temps_ms;
    const Ref& r = k.r;
    const V3 la = De(e.pos), v = De(e.vitesse), vise = SaCible(c, k), d = Moins(vise, k.ici);
    const float allant = Plat(v), plat = Plat(Moins(la, k.ici)), loin = std::max(Plat(d), 0.1f);
    const int allure = allant >= 2.4f || plat > 4 ? 2 : allant >= 0.4f || plat > 1.2f ? 1 : 0;
    // Sur place : un but loin devant lui et aucune allure. Avec sa propre place pour but, la tache finirait aussitot et l'arme retomberait.
    V3 but = allure ? Plus(la, Fois(v, 0.8f)) : Plus(k.ici, {d.x * 20 / loin, d.y * 20 / loin, 0});
    const bool change = k.allure != allure || Long(Moins(vise, k.vise)) > 0.8f || (allure && Plat(Moins(but, k.but)) > 1.0f);
    if (k.geste == Geste::kViser && !k.ordreA.Depuis(t, change ? 350 : 1500)) return true;
    k.geste = Geste::kViser;
    k.allure = allure;
    k.but = but;
    k.vise = vise;
    if (!k.ordreA.Recent(t, 4000)) Ordonner("viser", t);
    k.ordreA.Mettre(t);
    Jeu("TASK_GO_TO_COORD_WHILE_AIMING_AT_COORD", r.lo, r.hi, XY(but), but.z, XY(vise), vise.z, static_cast<float>(allure), 0.5f, 0, allure ? 0 : 1, 0, std::uint64_t{0}, std::uint64_t{0});
    return true;
}
// Une balle, de sa main vers celui qu'il vise, et toujours a cote de moi : meme « sans degat », elle me blesserait.
inline void Tirer(const Contexte& c, Copie& k) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (!k.rafaleA.su) k.rafaleA.Mettre(t);
    if (k.balleA.Recent(t, k.rafaleA.Depuis(t, 600) ? 120 : 260) || k.enMain != k.e.arme || m.balleA.Recent(t, 30)) return;
    const auto& jeu = combat::moteur().jeu;
    V3 de = Plus(k.ici, {0, 0, 0.55f}), vers = SaCible(c, k);
    vers = Plus(vers, {(Hasard() - 0.5f) * 0.8f, (Hasard() - 0.5f) * 0.8f, 0.3f + (Hasard() - 0.5f) * 0.6f});
    const V3 d = Moins(vers, de);
    const float loin = Long(d);
    if (!(loin > 1)) return;
    combat::Point bouche, la = Pt(vers);
    Ref sauf{};
    if (jeu.Bouche(k.r, &bouche, &sauf) && combat::regles::Distance(bouche, Pt(de)) <= 3) de = {bouche.x, bouche.y, bouche.z};
    else de = Plus(de, Fois(d, 0.7f / loin));
    if (!combat::regles::Ecarter(Pt(de), la, Pt(m.moi), Quelquun(m.maVoiture) ? combat::regles::kMargeMonte : combat::regles::kMargeAPied)) return;
    k.balleA.Mettre(t);
    m.balleA.Mettre(t);
    if (!m.rafaleA.Recent(t, 2000)) Ordonner("montrer un tir", t);  // au debut d'une fusillade seulement : le temoin n'a que 64 lignes
    m.rafaleA.Mettre(t);
    m.ballesMontrees += jeu.MontrerTir(k.e.arme, Pt(de), la, sauf);
}
// Son bras part vers celui qu'il frappe, une image apres l'autre ; sans nouvelle demande, il revient seul.
inline void Frapper(const Contexte& c, Copie& k) {
    const std::uint32_t t = c.temps_ms;
    if ((k.e.drapeaux & HNH_W_TIRE) && k.coupA.Depuis(t, 600)) {
        k.coupA.Mettre(t);
        k.gauche = !k.gauche;
        ++M().coupsMontres;
        Ordonner("coup d'un passant", t);
    }
    if (k.coupA.Recent(t, kBrasTenduMs)) combat::moteur().jeu.Bras(k.r, Pt(Plus(SaCible(c, k), {0, 0, 0.4f})), k.gauche);
}
// A chaque image, apres AnimerLaFoule : les balles et les coups de ceux que je vois entiers.
inline void MontrerLesCombats(const Contexte& c) {
    if (!combat::Montre(1)) return;
    for (auto& [cle, k] : M().copies) {
        if (k.voiture || k.bete || k.etape != Etape::kLa || !k.decrite || k.mort) continue;
        const std::uint32_t d = k.e.drapeaux;
        if (!(d & (HNH_W_TIRE | HNH_W_BAGARRE)) || (d & HNH_W_MORT) || k.e.dans || !k.entier || k.pres >= kOrdreM) { k.rafaleA.Oter(); continue; }
        if (d & HNH_W_BAGARRE) Frapper(c, k);
        else if (!(d & HNH_W_TIRE)) k.rafaleA.Oter();
        else if (combat::Montre(2)) Tirer(c, k);
    }
}

// ================================================================== une balle du maitre m'a touche
inline void Souffrir(Contexte& c, const HnhEvenement& e) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms, genre = e.numero & 0xFFFFu, suite = static_cast<std::uint32_t>(e.b);
    if (e.de >= HNH_JOUEURS || e.de == c.ma_place || e.vers != c.ma_place || !(c.presents >> e.de & 1u) || !c.frais[e.de] || Maitre(c, c.ma_place) != e.de) return;
    if (genre < 1 || genre > 3 || !(e.force > 0) || !(e.force <= 1000) || !Fini(De(e.pos))) return;
    Memoire::Recue& q = m.souffrances[e.de];
    if (q.su && !q.a.Depuis(t, 5000) && static_cast<std::int32_t>(suite - q.suite) <= 0) return;  // deja recu : jamais deux fois. Cinq secondes sans rien : son jeu a pu repartir de zero
    q.jetons = std::min(kParSeconde, q.a.su ? q.jetons + static_cast<float>(t - q.a.a) * kParSeconde / 1000.0f : kParSeconde);
    q.a.Mettre(t);
    q.su = true;
    q.suite = suite;
    const auto& jeu = combat::moteur().jeu;
    if (!combat::Montre(1) || !Vivant(c.moi) || jeu.Mort(c.moi) || m.mortA.Recent(t, 3000) || (c.etat[c.ma_place].drapeaux & (HNH_PAUSE | HNH_EN_MISSION))) return;
    if ((m.s[kNoir] && Jeu<bool>("IS_SCREEN_FADED_OUT")) || (m.s[kCamera] && !Jeu<bool>("IS_GAMEPLAY_CAM_RENDERING"))) return;  // un fondu, une cinematique
    if (Long(Moins(De(e.pos), m.moi)) > 130 || !jeu.PeutEtreBlesse(c.moi)) return;
    const float force = std::min({e.force, kParMessage, q.jetons});
    if (!(force > 0)) return;
    q.jetons -= force;
    const int reste = combat::regles::Reste(jeu.Sante(c.moi), jeu.Maximum(c.moi), force);
    Ordonner("blesse par la foule", t);
    jeu.Blesser(c.moi, reste, Ref{});
    if (reste > 0) jeu.Sursaut(c.moi, {e.pos[0], e.pos[1], e.pos[2]});
    ++m.blessuresRecues;
}

// ================================================================== la police : une seule recherche pour le groupe, celle du maitre
inline bool PoliceCommune() { const Memoire& m = M(); return combat::Montre(2) && m.a[kEtoiles] && m.s[kEffacer] && m.s[kRechercher]; }
inline int MesEtoiles(const Contexte& c) { return std::clamp(Jeu<int>("GET_PLAYER_WANTED_LEVEL", c.moi.lo, c.moi.hi), 0, 5); }
inline bool JamaisRecherche() { return M().s[kMaximum] && Jeu<int>("GET_MAX_WANTED_LEVEL") <= 0; }  // la case du menu passe devant le groupe
inline void PoserLesEtoiles(const Contexte& c, int n) {
    Memoire& m = M();
    const int la = MesEtoiles(c);
    if (n == la || (n > 0 && (JamaisRecherche() || pouvoirs::SansPolice(c.ma_place)))) return;
    m.poseeA.Mettre(c.temps_ms);
    m.etoilesVues = m.etoiles = n;
    Ordonner("etoiles du groupe", c.temps_ms);
    if (n < la) Jeu("CLEAR_PLAYER_WANTED_LEVEL", c.moi.lo, c.moi.hi);  // l'autre fonction ne descend jamais
    if (n) Jeu("VI_RAISE_PLAYER_WANTED_LEVEL", c.moi.lo, c.moi.hi, n);
}
inline bool DireLesEtoiles(Contexte& c, std::uint32_t vers, int n, bool duMaitre) {
    HnhEvenement e{};
    e.sorte = HNH_EV_RECHERCHE;
    e.vers = vers;
    e.numero = static_cast<std::uint32_t>(n);
    e.a = duMaitre ? 1 : 0;
    e.b = ++M().suiteE;
    Vers(e.pos, M().moi);
    return Envoyer1(c, e);
}
inline void LaPolice(Contexte& c, bool mission) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (!PoliceCommune() || !m.policeA.Depuis(t, 250)) return;
    m.policeA.Mettre(t);
    const int la = MesEtoiles(c), avant = std::exchange(m.etoilesVues, la);
    m.etoiles = la;
    if (la >= m.groupe) m.baisseA.Oter(); else if (!m.baisseA.su) m.baisseA.Mettre(t);
    if (m.role == 1) {
        // Elles montent tout de suite. Elles baissent quand c'est sur : pendant une recherche cachee, le jeu repond zero (hnh_police.hpp).
        if (!mission && !m.poseeA.Recent(t, 1000) && (la > m.groupe || (la < m.groupe && m.baisseA.Depuis(t, 1500)))) m.groupe = la;
        for (std::uint32_t j = 0; j < HNH_JOUEURS; ++j) {
            if (!MonDependant(c, j)) { m.etoilesDites[j] = 0; continue; }
            const int pour = pouvoirs::SansPolice(j) ? 0 : m.groupe;  // 1.17 : les etoiles du groupe ne sont pas pour lui
            if (m.etoilesDites[j] != pour && c.frais[j] && DireLesEtoiles(c, j, pour, true)) m.etoilesDites[j] = pour;
        }
        return;
    }
    const std::uint32_t chef = Maitre(c, c.ma_place);
    const bool ignore = m.groupe > 0 || JamaisRecherche() || pouvoirs::SansPolice(c.ma_place);  // 1.17 : sinon la case du menu etait defaite toutes les deux secondes
    if (m.verrouA.Depuis(t, 2000) || ignore != m.ignore) {  // sa police a lui ne nait plus ; celle qui le chercherait deja le laisse au maitre
        m.verrouA.Mettre(t);
        m.verrou = true;
        m.ignore = ignore;
        if (m.s[kFlics]) Jeu("SET_CREATE_RANDOM_COPS", false);
        if (m.s[kIgnore]) Jeu("SET_POLICE_IGNORE_PLAYER", c.moi.lo, c.moi.hi, m.ignore);
    }
    if (mission || JamaisRecherche()) { m.etoilesVues = std::min(la, m.groupe); return; }  // la mission garde la main ; ce qu'il en reste a la fin est a tous
    if (la > avant && la > m.groupe && !m.poseeA.Recent(t, 1000)) {  // c'est mon jeu qui vient de me les donner : je le dis, une fois
        if (DireLesEtoiles(c, chef, la, false)) m.groupe = la; else m.etoilesVues = avant;
    } else if (la != m.groupe && (la < m.groupe || m.finA.Recent(t, 8000)) && m.poseeA.Depuis(t, m.groupe ? 10000 : 1500)) PoserLesEtoiles(c, m.groupe);
}
// Ce PC retrouve sa police.
inline void RendreLaPolice(const Contexte& c) {
    Memoire& m = M();
    if (!std::exchange(m.verrou, false)) return;
    if (m.s[kFlics]) Jeu("SET_CREATE_RANDOM_COPS", true);
    if (m.s[kIgnore] && Quelquun(c.moi)) Jeu("SET_POLICE_IGNORE_PLAYER", c.moi.lo, c.moi.hi, false);
    m.ignore = false;
}
inline void ApprendreLesEtoiles(Contexte& c, const HnhEvenement& e) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (!PoliceCommune() || e.numero > 5 || e.de >= HNH_JOUEURS || e.de == c.ma_place || e.vers != c.ma_place || !(c.presents >> e.de & 1u) || !Quelquun(c.moi)) return;
    const int n = static_cast<int>(e.numero);
    if (e.a == 0) {  // un ami vient d'en prendre : le groupe aussi
        if (m.role != 1 || !MonDependant(c, e.de) || EnMission(c, c.ma_place) || pouvoirs::SansPolice(e.de)) return;
        m.etoilesDites[e.de] = n;
        if (n > m.groupe) { m.groupe = n; m.baisseA.Oter(); PoserLesEtoiles(c, n); }
        return;
    }
    if (m.role != 2 || Maitre(c, c.ma_place) != e.de) return;
    m.groupe = n;  // ce qui vient du maitre n'est jamais redit
    if (!n) m.finA.Mettre(t);
    if (!EnMission(c, c.ma_place)) PoserLesEtoiles(c, n);
}
// S'en prendre a un policier chez soi, c'est s'en prendre a la police du groupe : le jeu de l'ami, lui, n'a vu tomber qu'une copie.
inline void PolicierFrappe(Contexte& c, const Suivie& s, bool mort) {
    Memoire& m = M();
    const int n = mort ? 3 : 2;
    if (!s.police || !PoliceCommune() || EnMission(c, c.ma_place) || m.groupe >= n) return;
    m.groupe = n;
    m.baisseA.Oter();
    PoserLesEtoiles(c, n);
}

// La deuxieme ligne du compteur, toutes les dix secondes, seulement s'il y a de quoi dire.
inline void CompterLesCombats() {
    Memoire& m = M();
    unsigned betes = 0;
    for (const auto& [cle, k] : m.copies) betes += k.bete && k.etape == Etape::kLa;
    if (m.tirsLus || m.ballesMontrees || m.coupsMontres || m.blessuresDites || m.blessuresRecues || betes || m.groupe || m.pleineEn)
        Noter("hnh_foule1161 tirs=%u balles=%u coups=%u blessures=%u/%u betes=%u etoiles=%d pleine=%u", m.tirsLus, m.ballesMontrees, m.coupsMontres, m.blessuresDites, m.blessuresRecues, betes, m.groupe, m.pleineEn);
    m.tirsLus = m.ballesMontrees = m.coupsMontres = m.blessuresDites = m.blessuresRecues = m.pleineEn = 0;
}

}  // namespace hnh_online::monde
