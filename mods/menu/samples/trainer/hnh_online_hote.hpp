// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne, 1.17 : les effets que l'hote allume pour un joueur, ou pour tous, sont un etat et non plus un coup. L'hote redit ce qui est voulu pour chacun ;
// celui qui recoit compare avec ce qui est vraiment allume chez lui, et n'applique que la difference. Un effet tient donc apres une mort, un chargement, une
// coupure ou une arrivee tardive, et tout s'eteint quand la partie finit ou que l'hote part. En retour, il dit ce qui est fait, ou pourquoi pas encore.
//
// De l'hote, famille HM (0x484D), en plus des treize actions ; b = le numero d'ordre, comme pour elles :
//   0x20 : a = ce qui est voulu, un bit par ligne de kTenues (0 a 47), puis les places que la police laisse tranquilles (48 a 51).
//   0x21 : a = un rang de kNombres (0 a 7), « rendre celui du jeu » (8), puis la valeur, un nombre a virgule (32 a 63).
//   0x22 : a = un rang de kCoups. C'est un ordre comme les treize autres (hnh_online_pouvoirs.hpp).
// A l'hote, famille HF (0x4846) :
//   0x01 : a = le numero d'ordre, ou celui d'un nombre ; b = le resultat (0 a 7), la raison (8 a 15).
//   0x20 : a = ce qui est allume ici, parmi ce qui est voulu ; b = ce que ce jeu refuse (0 a 47), la raison de ce qui attend (56 a 63).
//
// Lu au milieu de hnh_online_pouvoirs.hpp, dans son espace de noms : il lui faut sa Memoire.
#pragma once

inline constexpr std::uint32_t kRedireEtat = 10000, kDireApres = 50;    // ms : l'etat est redit toutes les dix secondes ; d'abord l'appui, puis son etat
inline constexpr std::uint32_t kEssaiEffet = 250, kPauseEffet = 30000;  // rallumer ce que le jeu a eteint ; quatre fois pour rien : trente secondes
inline constexpr std::uint8_t kRemisesMax = 4;
inline constexpr std::uint32_t kPatienceSoin = 60000;                   // un soin attend la fin d'un chargement ou d'une scene
inline constexpr std::uint32_t kIdentiteMs = 500;                       // celui qui arrive : son identite peut encore etre celle du precedent a cette place
inline constexpr std::uint32_t kNombreStable = 200, kEntreNombres = 100;  // une glissiere qu'on tire : sa derniere valeur, pas toutes les autres

constexpr std::uint64_t BitsDe(Action a) {
    return a == Action::kInvincible ? kInvincibles : a == Action::kSaut ? Un(kBitSaut) : a == Action::kCourse ? Un(kBitCourse) : a == Action::kGeler ? Un(kBitGel) : 0;
}
inline std::uint32_t Patience(Action a) {
    return Neuf() && (a == Action::kSoigner || a == Action::kGilet || a == Action::kArmes || a == Action::kRecherche || a == Action::kVoiture) ? kPatienceSoin : kPatience;
}
// « Plus de police » : cette place est-elle laissee tranquille ? Vrai sur tous les PC, donc chez le maitre de la rue, quel qu'il soit.
inline bool SansPolice(std::uint32_t place) { return Neuf() && place < HNH_JOUEURS && (M().effets.proteges >> place & 1u); }

// Mon gilet, sur mille, comme la sante. Personne ne l'ecrivait : les autres me voyaient toujours sans gilet, meme plein.
inline void LireLeGilet(const shvi_entity_ref& ped, std::uint32_t t, HnhEtat& e) {
    if (!Neuf()) return;
    Effets& f = M().effets;
    if (!f.giletA || t - f.giletA >= 250) {
        f.giletA = t ? t : 1;
        f.gilet = 0;
        if (shvi::native_exists(std::string_view("VI_GET_PED_VITAL")) && shvi::native_exists(std::string_view("VI_GET_PED_VITAL_MAX"))) {
            constexpr int kTorse = 1;  // hnh_gilet.hpp : la jauge du torse, qui n'existe qu'avec un gilet
            const float plein = shvi::invoke<float>(shvi::sdk::EngineHash("VI_GET_PED_VITAL_MAX"), ped.lo, ped.hi, kTorse);
            const float reste = plein > 0.0f ? shvi::invoke<float>(shvi::sdk::EngineHash("VI_GET_PED_VITAL"), ped.lo, ped.hi, kTorse) : 0.0f;
            if (std::isfinite(plein) && std::isfinite(reste) && reste > 0.0f) f.gilet = static_cast<std::uint16_t>(std::clamp(reste / plein, 0.0f, 1.0f) * 1000.0f + 0.5f);
        }
    }
    e.armure = f.gilet;
}

// ================================================================== chez l'hote
inline std::string ParPlace(std::uint32_t place) { return std::string("#") + static_cast<char>('0' + place); }
inline std::string Cle(const Memoire& m, std::uint32_t place) {
    const std::string id = m.mains.identite ? m.mains.identite(place) : std::string();
    return id.empty() ? ParPlace(place) : id;
}
inline Voulu& LeSien(Memoire& m, std::uint32_t place) {
    const std::string cle = Cle(m, place), avant = ParPlace(place);
    if (cle != avant)
        if (const auto i = m.effets.voulus.find(avant); i != m.effets.voulus.end()) {  // demande avant de savoir son identite : c'etait pour lui
            const Voulu v = i->second;
            m.effets.voulus.erase(i);
            m.effets.voulus[cle] = v;
        }
    return m.effets.voulus[cle];
}
inline const Voulu* Sien(const Memoire& m, std::uint32_t place, std::uint32_t t) {  // ce qu'une place a en propre ; nul : rien
    const Effets& f = m.effets;
    if (place >= HNH_JOUEURS || (f.chez[place].arriveA && t - f.chez[place].arriveA < kIdentiteMs)) return nullptr;
    auto i = f.voulus.find(Cle(m, place));
    if (i == f.voulus.end()) i = f.voulus.find(ParPlace(place));
    return i == f.voulus.end() ? nullptr : &i->second;
}
// Ce qui est voulu pour une place. Pour l'hote lui-meme : ce qu'il demande a tout le monde, sauf le gel et le poids, qui n'ont pas de sens sur lui.
inline std::uint64_t VouluPour(const Memoire& m, std::uint32_t place, std::uint32_t t) {
    const Effets& f = m.effets;
    if (place == m.hote) return f.tous & ~(Un(kBitGel) | Un(kBitPoids) | f.moiSauf);
    if (place >= HNH_JOUEURS) return 0;
    const Voulu* const v = Sien(m, place, t);
    return (v ? (f.tous & ~v->sauf) | v->propre : f.tous) | f.monde;
}
// Le nombre voulu pour une place ; nul : celui du jeu. L'hote regle les siens dans F4, comme d'habitude.
inline const float* NombrePour(const Memoire& m, std::uint32_t place, std::size_t k, std::uint32_t t) {
    const Effets& f = m.effets;
    if (place >= HNH_JOUEURS || place == m.hote || k >= kNombres.size()) return nullptr;
    const Voulu* const v = kNombres[k].monde ? nullptr : Sien(m, place, t);
    if (v && v->nombres.A(k)) return &v->nombres.v[k];
    if (v && (v->nombresSauf >> k & 1u)) return nullptr;
    const Nombres& n = kNombres[k].monde ? f.mondeNombres : f.tousNombres;
    return n.A(k) ? &n.v[k] : nullptr;
}
// `v` nul : rendre celui du jeu.
inline void SouhaiterNombre(std::uint32_t qui, std::size_t k, const float* v) {
    Effets& f = M().effets;
    if (k >= kNombres.size() || kNombres[k].monde) return;
    const std::uint32_t un = 1u << k;
    if (qui == kTous) {
        v ? f.tousNombres.Mettre(k, *v) : f.tousNombres.Oter(k);
        for (auto& [cle, x] : f.voulus) x.nombres.Oter(k), x.nombresSauf &= ~un;
    } else if (qui < HNH_JOUEURS && qui != M().hote) {
        Voulu& x = LeSien(M(), qui);
        v ? x.nombres.Mettre(k, *v) : x.nombres.Oter(k);
        x.nombresSauf = !v && f.tousNombres.A(k) ? x.nombresSauf | un : x.nombresSauf & ~un;
    }
}
// L'hote allume ou eteint pour une place, ou pour tous : ceux qui sont la, et ceux qui arriveront.
inline void Souhaiter(std::uint32_t qui, std::uint64_t bits, bool oui) {
    Effets& f = M().effets;
    bits &= kBitsConnus & ~kBitsDuMonde;
    if (qui == kTous) {
        f.tous = oui ? f.tous | bits : f.tous & ~bits;
        f.moiSauf &= ~bits;
        for (auto& [cle, v] : f.voulus) v.propre &= ~bits, v.sauf &= ~bits;
    } else if (qui < HNH_JOUEURS && qui != M().hote) {
        Voulu& v = LeSien(M(), qui);
        if (oui) v.sauf &= ~bits, v.propre |= bits & ~f.tous;
        else v.propre &= ~bits, v.sauf |= bits & f.tous;
    }
}
inline bool Emettre(const Contexte& c, Memoire& m, std::uint32_t vers, std::uint32_t quoi, std::uint64_t a) {
    if (!c.api || !c.api->envoyer_evenement) return false;
    HnhEvenement e{};
    e.sorte = HNH_EV_MESSAGE;
    e.vers = vers;
    e.numero = kFamille << 16 | quoi;
    e.a = a;
    const std::uint32_t n = std::max({m.envoye + 1, c.temps_ms, 1u});
    e.b = n;
    if (c.api->envoyer_evenement(&e)) return false;
    m.envoye = n;
    return true;
}
// Ce que l'hote a regle pour lui et qui vaut pour tous : l'heure arretee, sa vitesse, les trains, les bateaux, les patrouilles.
inline void LireLeMonde(Memoire& m) {
    Effets& f = m.effets;
    f.monde = 0;
    if (!PourTous()) return;
    for (std::size_t k = 0; k < kBits; ++k)
        if (kTenues[k].monde && m.mains.allume && m.mains.allume(k) > 0) f.monde |= Un(k);
    for (std::size_t k = 0; k < kNombres.size(); ++k) {
        if (!kNombres[k].monde || !m.mains.leMien) continue;
        const float v = m.mains.leMien(k);  // pas un nombre : il n'y a pas touche
        if (v >= kNombres[k].min && v <= kNombres[k].max) f.mondeNombres.Mettre(k, v);
        else f.mondeNombres.Oter(k);
    }
}
// Un nombre part quand il n'a pas bouge depuis un moment, un seul a la fois. Les messages arrivent toujours, et dans l'ordre : il n'est pas redit.
inline void DireLesNombres(const Contexte& c, Memoire& m, std::uint32_t p) {
    const std::uint32_t t = c.temps_ms;
    Effets::Chez& x = m.effets.chez[p];
    for (std::size_t k = 0; k < kNombres.size(); ++k) {
        auto& n = x.nombres[k];
        const float* const v = NombrePour(m, p, k, t);
        const float vu = v ? *v : 0.0f;
        if ((v != nullptr) != n.vuLa || vu != n.vu) n.vuLa = v != nullptr, n.vu = vu, n.changeA = t;
        if ((n.vuLa == n.ditLa && n.vu == n.dit) || t - n.changeA < kNombreStable || (x.nombreA && t - x.nombreA < kEntreNombres)) continue;
        x.nombreA = t ? t : 1;
        if (!Emettre(c, m, p, kNombre, k | (n.vuLa ? 0u : 1u << 8) | static_cast<std::uint64_t>(std::bit_cast<std::uint32_t>(n.vu)) << 32)) continue;
        n.ditLa = n.vuLa;
        n.dit = n.vu;
        n.numero = m.envoye;
        n.repondu = false;
    }
}
// A chaque image : ce que chacun doit savoir, quand ca change, et de temps en temps. Rien n'a jamais ete demande : rien ne part.
inline void DireLesEtats(const Contexte& c, Memoire& m) {
    Effets& f = m.effets;
    const std::uint32_t t = c.temps_ms;
    LireLeMonde(m);
    const std::uint32_t autres = LesAutres(c);
    std::uint32_t proteges = m.mains.allume && m.mains.allume(kBitPolice) > 0 ? 1u << c.ma_place : 0u;  // l'hote, par sa propre case ou par « tout le monde »
    for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p)
        if ((autres >> p & 1u) && (VouluPour(m, p, t) & Un(kBitPolice))) proteges |= 1u << p;
    f.proteges = proteges;
    for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) {
        if (!(autres >> p & 1u)) continue;
        Effets::Chez& x = f.chez[p];
        const std::uint64_t voulu = VouluPour(m, p, t), mot = voulu | static_cast<std::uint64_t>(proteges) << kBits;
        if (mot != x.vu) x.vu = mot, x.changeA = t;
        if (!mot && !x.parle) continue;
        const bool neuf = mot != x.dit || !x.parle;
        if (neuf ? t - x.changeA >= kDireApres && (!x.ditA || t - x.ditA >= kDireApres) : t - x.ditA >= kRedireEtat && x.vides < 3) {
            x.ditA = t ? t : 1;
            if (Emettre(c, m, p, kEtat, mot)) {
                x.vides = mot ? 0 : x.vides + 1;
                x.dit = mot;
                x.parle = true;
            }
        }
        // La garde du reseau ne connait que l'action ordinaire, et l'oublie quand il part : a son retour, elle lui est redite avant le reste.
        if (const bool oui = (voulu & kInvincibles) != 0; oui != x.garde && x.parle && x.dit == mot && Emettre(c, m, p, static_cast<std::uint32_t>(Action::kInvincible), oui)) x.garde = oui;
    }
    if (PourTous())
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) if (autres >> p & 1u) DireLesNombres(c, m, p);
}
inline void RecevoirReponse(const Contexte& c, Memoire& m, const HnhEvenement& e) {
    if (!Neuf() || !JeSuisLHote(c) || e.de >= HNH_JOUEURS || e.vers != c.ma_place || !(LesAutres(c) >> e.de & 1u) || e.force != 0.0f || e.pos[0] != 0.0f || e.pos[1] != 0.0f || e.pos[2] != 0.0f) return;
    Effets& f = m.effets;
    Effets::Chez& x = f.chez[e.de];
    if (!x.recus.Prendre(c.temps_ms, 12, 6)) return;
    Repondu r;
    r.de = e.de;
    if ((e.numero & 0xFFFFu) == kReponseOrdre) {
        const std::uint64_t raison = e.b >> 8;
        if (!e.a || e.a >> 32 || (e.b & 0xFFu) > static_cast<std::uint32_t>(Resultat::kTropTard) || raison >= static_cast<std::uint64_t>(Raison::kCombien)) return;
        r.numero = static_cast<std::uint32_t>(e.a);
        r.resultat = static_cast<std::uint32_t>(e.b & 0xFFu);
        r.raison = static_cast<Raison>(raison);
        for (auto& n : x.nombres) if (n.numero == r.numero) n.repondu = true, n.resultat = r.resultat, n.raison = r.raison;
        if (r.resultat == static_cast<std::uint32_t>(Resultat::kFait)) ++f.compte.faits;
        else ++f.compte.refus[static_cast<std::size_t>(r.raison)];
    } else if ((e.numero & 0xFFFFu) == kEtat) {
        const std::uint64_t raison = e.b >> 56, refuses = e.b & (Un(kBits) - 1);
        if ((e.a & ~kBitsConnus) || (refuses & ~kBitsConnus) || (e.b >> kBits & 0xFFu) || raison >= static_cast<std::uint64_t>(Raison::kCombien)) return;
        x.reponduA = c.temps_ms ? c.temps_ms : 1;
        f.compte.faits += static_cast<unsigned>(std::popcount(e.a & ~x.vrais));
        x.vrais = e.a;
        x.refuses = refuses & ~e.a;
        x.raison = static_cast<Raison>(raison);
    } else return;
    if (m.mains.repondu) m.mains.repondu(r);
}

// ================================================================== chez celui qui recoit
inline void EnvoyerReponse(const Contexte& c, std::uint32_t quoi, std::uint64_t a, std::uint64_t b) {
    if (!Neuf() || JeSuisLHote(c) || !HoteLa(c) || !c.api || !c.api->envoyer_evenement) return;
    HnhEvenement e{};
    e.sorte = HNH_EV_MESSAGE;
    e.vers = LHote(c);
    e.numero = kReponse << 16 | quoi;
    e.a = a;
    e.b = b;
    c.api->envoyer_evenement(&e);
}
inline void Repondre(const Contexte& c, std::uint32_t numero, Resultat r, Raison raison) {
    if (numero) EnvoyerReponse(c, kReponseOrdre, numero, static_cast<std::uint64_t>(r) | static_cast<std::uint64_t>(raison) << 8);
}
inline Raison Pourquoi(const Contexte& c, const Memoire& m, Resultat r, Action a = {}) {
    if (r == Resultat::kFait) return Raison::kRien;
    if (r == Resultat::kTropTard) return Raison::kTard;
    if (r == Resultat::kRafale) return Raison::kVite;
    if (r == Resultat::kPasMaintenant && c.ma_place < HNH_JOUEURS && (c.etat[c.ma_place].drapeaux & HNH_EN_MISSION)) return Raison::kMission;
    if (r == Resultat::kPasMaintenant) return a == Action::kVoiture || a == Action::kGeler ? Raison::kEnVoiture : a == Action::kReparer || a == Action::kCoup ? Raison::kPasAuVolant : Raison::kTard;
    if (r != Resultat::kAttend) return Raison::kJeu;
    const Raison dite = m.mains.raison ? m.mains.raison() : Raison::kRien;
    return dite != Raison::kRien ? dite : a == Action::kVoiture ? Raison::kEnRoute : Raison::kCharge;
}
// Un ordre, ou un etat : il vient de l'hote, il est pour moi, et cette partie le permet.
inline bool DeLHote(const Contexte& c, const Memoire& m, const HnhEvenement& e) {
    return !JeSuisLHote(c) && c.ma_place < HNH_JOUEURS && HoteLa(c) && e.de == LHote(c) && (e.vers == kTous || e.vers == c.ma_place) && !m.mains.hoteRefuse;
}
// Vrai : c'etait un etat, ou un nombre. Les memes regles que les treize actions (Recevoir) : seulement de l'hote, bien ecrit, jamais deux fois.
inline bool RecevoirEtat(const Contexte& c, Memoire& m, const HnhEvenement& e, Resultat& dit) {
    const std::uint32_t quoi = e.numero & 0xFFFFu;
    if (!Neuf() || (quoi != kEtat && quoi != kNombre)) return false;
    dit = Resultat::kPasLHote;
    if (!DeLHote(c, m, e)) return true;
    dit = Resultat::kMalEcrit;
    if (!e.b || e.b >> 32 || e.force != 0.0f || e.pos[0] != 0.0f || e.pos[1] != 0.0f || e.pos[2] != 0.0f) return true;
    const std::size_t k = e.a & 0xFFu;
    const bool rendre = e.a >> 8 & 1u;
    const float v = std::bit_cast<float>(static_cast<std::uint32_t>(e.a >> 32));
    if (quoi == kEtat ? e.a >> (kBits + HNH_JOUEURS) != 0 : !PourTous() || k >= kNombres.size() || (e.a >> 9 & 0x7FFFFFu) || !(rendre ? v == 0.0f : v >= kNombres[k].min && v <= kNombres[k].max)) return true;
    const auto n = static_cast<std::uint32_t>(e.b);
    dit = Resultat::kRejeu;
    if (m.dernier && static_cast<std::int32_t>(n - m.dernier) <= 0) return true;
    m.dernier = n;
    dit = Resultat::kFait;
    if (quoi == kNombre) {
        rendre ? m.effets.nombres.Oter(k) : m.effets.nombres.Mettre(k, v);
        Effets::Recu& r = m.effets.recus[k];
        r = {n, c.temps_ms, 0, false, r.mis, r.redire};
        return true;
    }
    m.effets.voulu = e.a & (PourTous() ? kBitsConnus : kBitsDAvant);
    m.effets.proteges = static_cast<std::uint32_t>(e.a >> kBits);
    m.effets.su = true;
    return true;
}
// Il se releve, ou il sort d'un chargement : le jeu a pu lui rendre ses reglages d'avant. Ce qui est allume se redit une fois.
inline void Revenir(const Contexte& c, Memoire& m) {
    Effets& f = m.effets;
    const std::uint32_t t = c.temps_ms;
    const bool vivant = (c.etat[c.ma_place].drapeaux & HNH_VIVANT) != 0, trou = f.vuA && t - f.vuA > 1000;
    f.vuA = t ? t : 1;
    if (!vivant || (std::exchange(f.vivant, vivant) && !trou)) { f.vivant = vivant; return; }
    f.aRedire = f.tenus;
    for (auto& r : f.recus) r.redire = r.mis;
}
// Les nombres : ce qui est voulu et pas encore regle, un par passage. Un nombre de voiture attend que je conduise, et suit la voiture que je prends.
inline void ReglerLesNombres(const Contexte& c, Memoire& m) {
    Effets& f = m.effets;
    const std::uint32_t t = c.temps_ms, d = c.etat[c.ma_place].drapeaux;
    if (!m.mains.regler || !m.mains.reglee) return;
    const bool mission = (d & HNH_EN_MISSION) != 0;
    bool fait = false;
    for (std::size_t k = 0; k < kNombres.size(); ++k) {
        Effets::Recu& r = f.recus[k];
        const bool veut = f.nombres.A(k);
        if (!veut && !r.mis && !r.numero) continue;
        const auto repondre = [&](Resultat q, Raison raison) {
            if (q == Resultat::kAttend && (r.dit || (raison != Raison::kMission && raison != Raison::kPasAuVolant && t - r.recuA < 1000))) return;  // une attente d'un instant ne se dit pas
            r.dit = true;
            Repondre(c, r.numero, q, raison);
            if (q == Resultat::kFait && r.numero) ++f.compte.faits;
            else if (r.numero) ++f.compte.refus[static_cast<std::size_t>(raison)];
            if (q != Resultat::kAttend) r.numero = 0;
        };
        const bool pause = veut && mission && !kNombres[k].mission, volant = veut && kNombres[k].volant && !(m.mains.auVolant && m.mains.auVolant());
        if (veut && !pause && !r.redire && m.mains.reglee(k, f.nombres.v[k])) { r.mis = true; repondre(Resultat::kFait, Raison::kRien); continue; }
        if (pause ? !r.mis : volant) { repondre(Resultat::kAttend, pause ? Raison::kMission : Raison::kPasAuVolant); continue; }
        if (fait || (r.essaiA && static_cast<std::int32_t>(t - r.essaiA) < static_cast<std::int32_t>(kEssaiEffet))) continue;  // signe : apres un refus, le prochain essai est dans l'avenir
        r.essaiA = t ? t : 1;
        fait = true;
        const bool oui = veut && !pause;
        Jalon(Morceau::kPouvoirs, oui ? "nombre regle" : "nombre rendu", t);
        if (oui) m.tenu = true;  // avant l'appel : il sera rendu
        const Resultat q = m.mains.regler(k, oui ? &f.nombres.v[k] : nullptr);
        if (q == Resultat::kFait) {
            const bool neuf = r.mis != oui || r.numero;
            r.mis = oui;
            r.redire = false;
            if (neuf && !pause && m.mains.nombre) m.mains.nombre(k, oui);
            if (!pause) repondre(q, Raison::kRien);
        } else if (q == Resultat::kRefuse) {
            r.essaiA = t + kPauseEffet;  // ce jeu ne sait pas : pas toutes les quatre fois par seconde
            repondre(q, Raison::kJeu);
        } else repondre(Resultat::kAttend, Pourquoi(c, m, q, q == Resultat::kPasMaintenant ? Action::kCoup : Action{}));
    }
}
// La difference entre ce qui est voulu et ce qui est allume, un effet par image. Tout est comme voulu : un regard toutes les cinquante millisecondes. Ce que
// le joueur a allume lui-meme reste a lui.
inline void Appliquer(const Contexte& c, Memoire& m, std::uint64_t voulu) {
    Effets& f = m.effets;
    const std::uint32_t t = c.temps_ms;
    if (!m.mains.tenir || !m.mains.allume) return;
    if (const std::uint64_t neuf = voulu ^ std::exchange(f.avant, voulu)) {  // une demande neuve s'essaie tout de suite, et compte comme une premiere fois
        f.presse = true;
        f.deja &= ~neuf;
        for (std::size_t k = 0; k < kBits; ++k) if (neuf & Un(k)) f.essaiA[k] = 0, f.remises[k] = 0;
    }
    if (!voulu && !f.tenus) {
        f.vrais = f.refuses = 0;
        f.raison = Raison::kRien;
        return;
    }
    if (f.passeA && !f.presse && t - f.passeA < 50) return;
    f.passeA = t ? t : 1;
    const std::uint32_t d = c.etat[c.ma_place].drapeaux;
    const bool mission = (d & HNH_EN_MISSION) != 0, conduit = m.mains.auVolant && m.mains.auVolant(), mene = Maitre(c, c.ma_place) == c.ma_place;
    std::uint64_t vrais = 0, refuses = 0;
    Raison raison = Raison::kRien;
    bool fait = false;
    for (std::size_t k = 0; k < kBits; ++k) {
        const std::uint64_t un = Un(k);
        if (!((voulu | f.tenus) & un)) continue;
        const int la = m.mains.allume(k);  // -1 : ce jeu ne l'a pas ; 0 : eteint ; 1 : allume pour l'hote ; 2 : par le joueur
        if (la < 0) {
            f.tenus &= ~un;
            refuses |= voulu & un;
            continue;
        }
        const bool enMission = mission && !kTenues[k].mission, ailleurs = kTenues[k].rue && !mene;
        const bool pause = (voulu & un) && (enMission || ailleurs || (kTenues[k].volant && !conduit)), oui = (voulu & un) && !pause;  // il reprendra apres
        if (pause && !ailleurs && raison == Raison::kRien) raison = enMission ? Raison::kMission : Raison::kPasAuVolant;
        if (!oui && la == 1 && kTenues[k].apres && !mene) continue;  // plus tard : maintenant, ses patrouilles et ses bateaux doubleraient ceux de la rue commune
        if (oui ? la > 0 : la != 1) {
            if (!oui) {  // deja eteint, ou le joueur l'a repris : le menu ne doit plus croire que c'est pour l'hote
                if (f.tenus & un) m.mains.tenir(k, false);
                f.tenus &= ~un;
                continue;
            }
            vrais |= un;
            if (la == 1) f.tenus |= un, f.deja |= un;
            if (f.remises[k] && t - f.essaiA[k] > 20000) f.remises[k] = 0;
            if ((f.aRedire & un) && !fait && la == 1 && m.mains.redire) f.aRedire &= ~un, fait = true, m.mains.redire(k);
            continue;
        }
        const bool vain = oui && f.remises[k] >= kRemisesMax;
        if (vain) refuses |= un;
        if (fait || (f.essaiA[k] && t - f.essaiA[k] < (vain ? kPauseEffet : kEssaiEffet))) {
            if (oui && !vain && raison == Raison::kRien) raison = f.raison;
            continue;
        }
        if (vain) f.remises[k] = 0;
        f.essaiA[k] = t ? t : 1;
        fait = true;
        if (!f.jalonA || t - f.jalonA >= 2000 || !oui) f.jalonA = t ? t : 1, Jalon(Morceau::kPouvoirs, oui ? "effet allume" : "effet eteint", t);
        if (oui) m.tenu = true;  // avant l'appel : meme a moitie allume, il s'eteindra
        const Resultat r = m.mains.tenir(k, oui);
        if (r == Resultat::kFait) {
            f.tenus = oui ? f.tenus | un : f.tenus & ~un;
            if (oui) {
                vrais |= un;
                if (f.deja & un) ++f.compte.remis, ++f.remises[k];
                else if (++f.compte.faits, m.mains.change) m.mains.change(k, true);
                f.deja |= un;
            } else if (voulu & un) f.remises[k] = 0;  // il attend la fin d'une mission, ou le volant : le jeu n'y est pour rien
            else if (m.mains.change) m.mains.change(k, false);
        } else if (oui) {
            const Raison dite = Pourquoi(c, m, r, k == kBitGel ? Action::kGeler : Action{});
            if (raison == Raison::kRien) raison = dite;
            if (r == Resultat::kRefuse) refuses |= un, f.remises[k] = kRemisesMax, ++f.compte.refus[static_cast<std::size_t>(dite)];
        }
    }
    f.presse = fait;
    f.vrais = vrais;
    f.refuses = refuses;
    f.raison = raison;
}
// Ce qui est vraiment allume ici, quand ca change, et toutes les dix secondes tant qu'il y a quelque chose a dire.
inline void DireMonEtat(const Contexte& c, Memoire& m) {
    Effets& f = m.effets;
    const std::uint32_t t = c.temps_ms;
    if (!f.su) return;
    const std::uint64_t vrais = f.vrais & f.voulu, refuses = f.refuses & f.voulu;
    const bool change = vrais != f.ditVrais || refuses != f.ditRefuses || f.raison != f.ditRaison;
    if (f.ditA && t - f.ditA < (change ? 100u : kRedireEtat)) return;
    if (!change && !vrais && !refuses && f.raison == Raison::kRien) return;
    f.ditA = t ? t : 1;
    f.ditVrais = vrais;
    f.ditRefuses = refuses;
    f.ditRaison = f.raison;
    EnvoyerReponse(c, kEtat, vrais, refuses | static_cast<std::uint64_t>(f.raison) << 56);
}
// Une ligne toutes les dix secondes, seulement s'il y a de quoi dire. Chaque nombre vaut pour les dix secondes d'avant ; « allumes » et « sans_police », pour cet instant.
inline void Compter(const Contexte& c, Memoire& m) {
    Effets& f = m.effets;
    const std::uint32_t t = c.temps_ms;
    if (!f.compteA) f.compteA = t ? t : 1;
    if (t - f.compteA < 10000) return;
    f.compteA = t ? t : 1;
    const Compte n = std::exchange(f.compte, Compte{});
    unsigned refus = 0;
    for (const unsigned x : n.refus) refus += x;
    int allumes = std::popcount(f.vrais);
    if (JeSuisLHote(c))
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) allumes += LesAutres(c) >> p & 1u ? std::popcount(f.chez[p].vrais) : 0;
    if (!n.demandes && !n.faits && !n.remis && !refus && !allumes) return;
    static constexpr const char* kMots[] = {"", "charge", "mission", "terre", "scene", "volant", "jeu", "tard", "vite", "voiture", "route"};
    static_assert(std::size(kMots) == static_cast<std::size_t>(Raison::kCombien));
    std::string s;  // les refus qu'il y a eu, et eux seuls : une ligne du journal est courte
    for (std::size_t k = 1; k < std::size(kMots); ++k) if (n.refus[k]) s += std::string(" refus_") + kMots[k] + "=" + std::to_string(n.refus[k]);
    Noter("hnh_hote1170 demandes=%u faits=%u remis=%u allumes=%d sans_police=%d attente_ms=%u%s", n.demandes, n.faits, n.remis, allumes, std::popcount(f.proteges), n.attente_ms, s.c_str());
}
