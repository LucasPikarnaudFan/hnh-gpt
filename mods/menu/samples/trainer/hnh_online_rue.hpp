// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : la rue commune (1.17). Lu a la fin de hnh_online_monde.hpp, dans son espace de noms ; la source et le budget : hnh_online_population.hpp.
//   L'invite. Plus rien ne nait chez lui, et il montre tout ce que le maitre decrit pres de lui.
//   Le maitre. Une seule liste pour tous, lui compris, pas plus longue que ce que montre le plus petit PC ; et sa rue se reduit a cette taille. Avant, il
//     decrivait 160 passants et voitures, et l'ami en montrait 28 : il parlait de gens que l'autre ne pouvait pas voir.
//   L'ecart se mesure : chacun dit ce qu'il montre, une fois par seconde.
// Ce qui n'est jamais touche : une mission (la reduction s'arrete), un joueur, une voiture partagee, la derniere voiture conduite, ce qui est sous les yeux.
#pragma once

namespace hnh_online::monde {

inline bool EstGaree(const Suivie& s) { return s.voiture && !s.conduite && Plat(De(s.e.vitesse)) < 0.5f; }  // la meme regle que Choisir, chez l'invite

// Passant, voiture qui roule, voiture garee : dans l'ordre du budget.
inline std::size_t Sorte(const Suivie& s) { return !s.voiture ? 0 : EstGaree(s) ? 2 : 1; }

// ================================================================== l'invite
// La purge de la route est d'un seul coup, et rien ne prouve qu'elle epargne une voiture ou le joueur n'est plus : seulement quand les communes sont la,
// qu'il est a pied, et que la derniere qu'il a conduite n'est pas dans les parages. Sans elle, les plafonds tiennent deja la rue vide.
inline bool RoutePeutPartir(const Contexte& c) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (m.source.route || !m.source.avecRoute || !m.a[kDerniere] || !m.roleA.Depuis(t, 15000) || !m.source.routeA.Depuis(t, 2000)) return false;
    m.source.routeA.Mettre(t);
    if (m.montresV * 10 < m.butV * 8 || Quelquun(m.maVoiture)) return false;
    const Ref d = Jeu<Ref>("GET_PLAYERS_LAST_VEHICLE");
    return !Quelquun(d) || !Vivant(d) || Jeu<bool>("IS_ENTITY_A_MISSION_ENTITY", d.lo, d.hi) || Long(Moins(Ou(d), m.moi)) > 250;
}
// Ses passants deja la restent jusqu'a ce que les communs les remplacent (Garder) : la rue ne se vide pas. Mais plus aucun ne nait.
inline void CouperLaSource(const Contexte& c, bool voitures, bool mission) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (m.butP > 0 || m.roleA.Depuis(t, 5000)) m.densite = 0;
    if (m.densite < 1) {
        Jeu("SET_PED_DENSITY_MULTIPLIER_THIS_FRAME", m.densite);
        Jeu("SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME", m.densite);
        if (m.a[kAmbiants]) Jeu("_SET_AMBIENT_PED_DENSITY_MULTIPLIER_THIS_FRAME", m.densite);
    }
    if (voitures) Jeu("SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", 0.0f);  // les deux a la fois : celles qui roulent et les garees
    // En mission, le jeu garde ses reglages a lui : les densites seulement, comme avant.
    if (mission || !voitures) Rouvrir(m.source, t);
    else Fermer(m.source, m.moi, RoutePeutPartir(c), t);
}

// ================================================================== le maitre choisit
// Assez pres de l'un de nous pour que son jeu le montre ; un peu plus loin s'il est deja dans la liste. Jamais plus loin que ce que garde l'invite
// (Choisir) : c'est le maitre qui decide, et tout ce qu'il dit est montre.
inline float Portee(const Suivie& s) {
    return s.animal ? s.dite ? kBeteM : kBeteM - 4 : !s.voiture ? s.dite ? kPietonM : kPietonM - 7
         : EstGaree(s) ? s.dite ? kGareeM + 10 : kGareeM - 4 : s.dite ? kRouleM + 9 : kRouleM - 5;
}
inline constexpr float kAssisM = 90;  // plus loin, un occupant n'est montre a personne : ni dit, ni compte
// Trop de monde, au debut surtout : ce que le maitre a sous les yeux ne peut pas lui etre retire. C'est donc cela qu'il raconte d'abord, et le surplus part dans
// son dos ; sinon il verrait longtemps des gens que ses amis ne voient pas.
inline bool SousMesYeux(Suivie& s, std::uint32_t t) {
    const float d = Long(Moins(De(s.e.pos), M().moi));
    if (d > (s.voiture ? 90.0f : 60.0f)) return false;
    if (s.yeuxA.Depuis(t, 700)) s.yeuxA.Mettre(t), s.sousMesYeux = SurEcran(s.r);
    return s.sousMesYeux;
}
inline void ChoisirLaRue(const Contexte& c, int niveau) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    V3 ou[HNH_JOUEURS], va[HNH_JOUEURS];
    std::size_t n = 0;
    ou[n] = m.moi, va[n++] = De(c.etat[c.ma_place].vitesse);  // ma place compte comme les autres : ce que j'ai doit etre ce que je dis
    for (std::uint32_t q = 0; q < HNH_JOUEURS; ++q)
        if (q != c.ma_place && (c.presents >> q & 1u) && c.frais[q] && Maitre(c, q) == c.ma_place) ou[n] = De(c.etat[q].pos), va[n++] = De(c.etat[q].vitesse);
    std::vector<Suivie*> listes[HNH_JOUEURS];
    std::map<const Suivie*, std::vector<Suivie*>> aBord;
    for (auto& [cle, s] : m.suivies) {
        s.dite = std::exchange(s.enListe, false);
        s.note.fill(1e9f);
        s.pres = 1e9f;
        if (!Racontable(c, s, niveau)) continue;
        if (Quelquun(s.sur)) {  // il vient avec sa voiture, ou pas du tout
            if (const auto v = m.suivies.find(CleDe(s.sur)); v != m.suivies.end()) aBord[&v->second].push_back(&s);
            continue;
        }
        const V3 p = De(s.e.pos);
        const float portee = Portee(s);
        const bool serre = !s.animal && m.enTrop[Sorte(s)] > 0, vue = serre && !s.dite && SousMesYeux(s, t);
        for (std::size_t k = 0; k < n; ++k) {
            const V3 d = Moins(p, ou[k]);
            const float x = Long(d);
            s.pres = std::min(s.pres, x);
            if (x > portee) continue;
            float note = std::min(x, Long(Moins(d, Fois(va[k], 1.5f))));             // la ou il sera dans une seconde et demie
            if (Plat(va[k]) > 2 && d.x * va[k].x + d.y * va[k].y > 0) note *= 0.8f;  // devant lui
            if (EstGaree(s)) note *= 1.4f;                                           // une voiture garee ne presse pas
            if (s.combat || s.melee || s.tirA.Recent(t, 5000)) note -= 60;
            if (s.dite) note -= s.entreeA.Recent(t, 3000) ? 40.0f : serre ? 37.0f : 12.0f;  // qui est dans la liste y reste : rien ne clignote
            else if (vue) note -= 25;
            s.note[k] = note;
            listes[k].push_back(&s);
        }
    }
    for (std::size_t k = 0; k < n; ++k) std::sort(listes[k].begin(), listes[k].end(), [k](const Suivie* a, const Suivie* b) { return a->note[k] < b->note[k]; });
    m.rang.clear();
    int pietons = m.commun.b.pietons, roulent = m.commun.b.roulent, garees = m.commun.b.garees, betes = m.commun.b.betes;
    const auto dire = [&](Suivie& s) {
        if (!s.dite) s.entreeA.Mettre(t);
        s.enListe = true;
        if (!s.e.numero) s.e.numero = Numeroter();
        m.rang.push_back(&s);
    };
    const auto prendre = [&](Suivie& s) {
        if (!s.voiture) {
            int& place = s.animal ? betes : pietons;
            return place > 0 && (--place, dire(s), true);
        }
        int& place = EstGaree(s) ? garees : roulent;
        const auto i = s.pres < kAssisM + (s.dite ? 10 : 0) ? aBord.find(&s) : aBord.end();
        const bool pilote = s.conduite && i != aBord.end();
        if (place <= 0 || (pilote && pietons <= 0)) return false;  // une voiture qui roule n'est dite qu'avec son conducteur
        --place;
        dire(s);
        if (i == aBord.end()) return true;
        std::sort(i->second.begin(), i->second.end(), [](const Suivie* a, const Suivie* b) { return a->e.siege < b->e.siege; });
        for (Suivie* const q : i->second) if (pietons > 0 && (q->e.siege == -1 || s.pres < (q->dite ? kPassagerM : kPassagerM - 5))) --pietons, dire(*q);
        return true;
    };
    std::size_t la[HNH_JOUEURS] = {};
    for (bool encore = true; encore;) {  // chacun son tour : au meme endroit, leurs listes sont les memes
        encore = false;
        for (std::size_t k = 0; k < n; ++k)
            while (la[k] < listes[k].size()) {
                Suivie* const s = listes[k][la[k]++];
                if (s->enListe || !prendre(*s)) continue;
                encore = true;
                break;
            }
    }
}

// ================================================================== le maitre reduit sa rue
// Le jeu fait naitre ses gens a une centaine de metres, et ses voitures plus loin encore : ils arrivent ensuite. Pres de nous, pas plus que le budget ; en
// comptant ceux qui ne sont pas encore assez pres pour etre montres, un peu plus. A zero, la rue serait vide des que l'on roule.
inline constexpr float kReserve[3] = {2.0f, 1.5f, 2.0f};
// Quelle part de sa foule ce jeu doit faire pour que la rue ait la bonne taille : cherchee doucement, et gardee. Rouvrir en grand des qu'une place se libere en
// ferait naitre vingt d'un coup, a couper ensuite. `plein` : 1 quand la rue est a sa taille. Appele quatre fois par seconde.
inline void Chercher(float& part, float plein) {
    if (part <= 0) part = 1 / std::max(1.0f, plein);  // la premiere fois : ce qu'il a fait sans personne dit combien il en fait
    else part *= plein > 1 ? 0.93f : plein < 0.9f ? 1.05f : 1.0f;
    part = std::clamp(part, 0.05f, 1.0f);
}
inline void ReduireLaRue(const Contexte& c, bool mission) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (mission || !m.commun.su) {  // seul, ou en mission : ma rue est la mienne
        m.place = {1.0f, 1.0f, 1.0f}, m.part = {};
        Rouvrir(m.source, t);
        return;
    }
    Rendre(m.source, t);  // il y a un instant, je dependais peut-etre d'un autre
    const auto pres = [&](const V3& p) {
        float d = Long(Moins(p, m.moi));
        for (std::uint32_t q = 0; q < HNH_JOUEURS; ++q)
            if (q != c.ma_place && (c.presents >> q & 1u) && c.frais[q] && Maitre(c, q) == c.ma_place) d = std::min(d, Long(Moins(p, De(c.etat[q].pos))));
        return d;
    };
    if (m.triA.Depuis(t, 250)) {
        m.triA.Mettre(t);
        m.aCouper.clear();
        const std::array<int, 3> budget{m.commun.b.pietons, m.commun.b.roulent, m.commun.b.garees};
        std::array<int, 3> la{}, tous{};
        for (const auto& [cle, s] : m.suivies) {
            if (!s.lue || s.jamais || s.mission || s.animal || Reservee(c, s.r)) continue;
            const float d = pres(De(s.e.pos));
            if (d > (s.voiture ? 260.0f : 170.0f)) continue;  // le jeu les range lui-meme
            if (!s.voiture && Quelquun(s.sur)) { la[0] += d < kAssisM, tous[0] += d < kAssisM; continue; }
            const std::size_t k = Sorte(s);
            ++tous[k], la[k] += d < Portee(s);
            if (!s.enListe && !s.pasAvant.Attend(t)) m.aCouper.emplace_back(-d, cle);
        }
        std::sort(m.aCouper.begin(), m.aCouper.end());  // le plus loin d'abord
        m.ambiantsP = la[0], m.ambiantsV = la[1] + la[2];
        for (std::size_t k = 0; k < 3; ++k) {
            const float avecReserve = static_cast<float>(budget[k]) * kReserve[k];
            m.enTrop[k] = la[k] - budget[k];
            m.enReserve[k] = tous[k] - static_cast<int>(avecReserve);
            const float plein = std::max(static_cast<float>(la[k]) / std::max(1.0f, static_cast<float>(budget[k])), static_cast<float>(tous[k]) / std::max(1.0f, avecReserve));
            Chercher(m.part[k], plein);
            m.place[k] = plein >= 1 ? 0.0f : m.part[k];  // pleine : plus personne ne nait, et le surplus s'en va
        }
        if (std::none_of(m.enTrop.begin(), m.enTrop.end(), [](int n) { return n > 0; })) m.tropA.Oter();
        else if (!m.tropA.su) m.tropA.Mettre(t);
    }
    if (m.place[0] < 1) {
        Jeu("SET_PED_DENSITY_MULTIPLIER_THIS_FRAME", m.place[0]);
        Jeu("SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME", m.place[0]);
        if (m.a[kAmbiants]) Jeu("_SET_AMBIENT_PED_DENSITY_MULTIPLIER_THIS_FRAME", m.place[0]);
    }
    if (m.place[1] < 1) Jeu("SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", m.place[1]);
    if (m.place[2] < 1) Jeu("SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", m.place[2]);
    Plafonner(m.source, m.place[1], m.place[2], t);
    if (!m.coupeA.Depuis(t, 90)) return;
    for (int essais = 0; essais < 4 && !m.aCouper.empty(); ++essais) {
        const Cle cle = m.aCouper.front().second;
        m.aCouper.erase(m.aCouper.begin());
        const auto i = m.suivies.find(cle);
        if (i == m.suivies.end() || i->second.enListe) continue;
        Suivie& s = i->second;
        const float d = pres(De(s.e.pos));
        const std::size_t sorte = Sorte(s);
        const bool ici = d < Portee(s), conducteur = s.conduite && d < kAssisM && m.enTrop[0] > 0;  // il part avec elle, et il compte parmi les gens
        if (m.enReserve[sorte] <= 0 && !(ici && m.enTrop[sorte] > 0) && !conducteur) continue;
        if (d < 15) { s.pasAvant.Attendre(t, 1000); continue; }                // un de nous le regarde de pres
        // Jamais sous mes yeux. Le surplus dure depuis cinq secondes, et je ne me retourne pas : jamais sous mes yeux et de pres.
        const bool dure = m.tropA.su && m.tropA.Depuis(t, 5000);
        if (Long(Moins(De(s.e.pos), m.moi)) < (s.voiture ? dure ? 50.0f : 90.0f : dure ? 35.0f : 60.0f) && SurEcran(s.r)) { s.pasAvant.Attendre(t, 700); continue; }
        if (!Couper(c, s)) continue;
        --m.enReserve[sorte], m.enTrop[sorte] -= ici;
        if (conducteur) --m.enTrop[0];
        ++m.retires;
        return;
    }
}

// ================================================================== l'ecart, une fois par seconde
// Celui-la devrait etre montre : assez pres pour l'etre, loin de la frontiere, et annonce depuis assez longtemps pour etre ne.
inline float Attendu(const HnhMonde& e) {
    return e.genre == HNH_G_ANIMAL ? 28.0f : e.genre == HNH_G_PIETON ? e.dans ? 50.0f : 58.0f : (e.drapeaux & HNH_W_MOTEUR) || Plat(De(e.vitesse)) >= 0.5f ? 185.0f : 108.0f;
}
inline void DireCeQueJeMontre(const Contexte& c) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms, chef = Maitre(c, c.ma_place);
    if (!Population() || !m.montreA.Depuis(t, 1000)) return;
    m.montreA.Mettre(t);
    std::array<std::uint16_t, HNH_MONDE_LIRE> la{};
    std::uint32_t n = 0;
    int attendus = 0, montres = 0;
    for (const auto& [cle, k] : m.copies) {
        const bool ici = k.etape == Etape::kLa && cle >> 16 == chef;
        if (ici && n < la.size()) la[n++] = static_cast<std::uint16_t>(cle);
        if (!k.decrite || !k.connueA.Depuis(t, 4000) || k.pres > Attendu(k.e) || (k.e.drapeaux & (HNH_W_MORT | HNH_W_EPAVE)) || k.cacheeA.Recent(t, 1500)) continue;
        ++attendus;
        montres += ici;
    }
    m.ecart.attendus = attendus, m.ecart.montres = montres;
    m.ecart.pire = std::max(m.ecart.pire, attendus - montres);
    if (c.api->dire_montre) c.api->dire_montre(la.data(), n);
}
inline void Comparer(const Contexte& c) {
    Memoire& m = M();
    const std::uint32_t t = c.temps_ms;
    if (!m.commun.su || !c.api->montre || !m.montreA.Depuis(t, 1000)) return;
    m.montreA.Mettre(t);
    for (std::uint32_t q = 0; q < HNH_JOUEURS; ++q) {
        Memoire::Ecart& x = m.ecarts[q];
        std::array<std::uint16_t, HNH_MONDE_LIRE> la{};
        const int n = MonDependant(c, q) && c.frais[q] ? std::min(c.api->montre(q, la.data(), HNH_MONDE_LIRE), static_cast<int>(HNH_MONDE_LIRE)) : -1;
        if (n < 0) { x = {}; continue; }
        x.su = true;
        x.montres = n;
        x.attendus = x.manquants = 0;
        for (const Suivie* s : m.rang) {
            if (!s->entreeA.Depuis(t, 4000) || (s->e.drapeaux & (HNH_W_MORT | HNH_W_EPAVE)) || Long(Moins(De(s->e.pos), De(c.etat[q].pos))) > Attendu(s->e)) continue;
            ++x.attendus;
            x.manquants += !std::binary_search(la.begin(), la.begin() + n, s->e.numero);
        }
        int trop = 0;
        for (int k = 0; k < n; ++k) trop += std::none_of(m.paquet.begin(), m.paquet.end(), [&](const HnhMonde& e) { return e.numero == la[static_cast<std::size_t>(k)]; });
        x.trop = trop;
        x.pire = std::max(x.pire, x.manquants);
    }
}
// Une ligne toutes les dix secondes, lue aussi par le bilan du launcher : des nombres, jamais qui ni ou.
inline void CompterLaRue() {
    Memoire& m = M();
    if (!Population() || !m.role) return;
    char b[400];
    int n = 0;
    const auto ecrire = [&](const char* forme, auto... x) { if (n >= 0 && n < static_cast<int>(sizeof(b))) n += std::snprintf(b + n, sizeof(b) - static_cast<std::size_t>(n), forme, x...); };
    if (m.role == 1) {
        if (!m.commun.su) return;
        int gens = 0, roulent = 0, garees = 0, betes = 0;
        for (const Suivie* s : m.rang) ++(s->animal ? betes : !s->voiture ? gens : EstGaree(*s) ? garees : roulent);
        ecrire("hnh_foule1170 decrits=%d gens=%d roulent=%d garees=%d betes=%d budget_gens=%d budget_roulent=%d budget_garees=%d ici_gens=%d ici_autos=%d retires=%u images=%.0f palier=%d",
               static_cast<int>(m.rang.size()), gens, roulent, garees, betes, m.commun.b.pietons, m.commun.b.roulent, m.commun.b.garees, m.ambiantsP, m.ambiantsV, m.retires, m.rythme.images, m.rythme.palier);
        for (std::uint32_t q = 0; q < HNH_JOUEURS; ++q)
            if (Memoire::Ecart& x = m.ecarts[q]; x.su) ecrire(" attendus_%u=%d montres_%u=%d manquants_%u=%d entrop_%u=%d pire_manquants_%u=%d", q, x.attendus, q, x.montres, q, x.manquants, q, x.trop, q, std::exchange(x.pire, 0));
    } else {
        int doubles = 0;  // un des miens, encore la, a cote de la copie qui le remplace
        for (const auto& [cle, k] : m.copies)
            if (k.etape == Etape::kLa && !k.e.dans)
                for (const auto& [autre, s] : m.suivies)
                    if (s.lue && !s.jamais && !s.mission && s.e.modele == k.e.modele && !Meme(s.r, k.r) && Long(Moins(De(s.e.pos), k.ici)) < 3 && !CopieDe(s.r)) { ++doubles; break; }
        ecrire("hnh_population1170 attendus=%d montres=%d pire_manque=%d trop=%d doubles=%d nees=%u coupees=%u nes_ici=%u source=%d route=%d garages=%d images=%.0f palier=%d", m.ecart.attendus, m.ecart.montres,
               std::exchange(m.ecart.pire, 0), m.ambiantsP + m.ambiantsV, doubles, m.nees, m.coupes, m.nesIci, !m.source.Ouverte(), m.source.route, m.source.boite, m.rythme.images, m.rythme.palier);
    }
    m.retires = m.nesIci = 0;
    if (shvi::api() && shvi::api()->log) shvi::api()->log(b);
}

}  // namespace hnh_online::monde
