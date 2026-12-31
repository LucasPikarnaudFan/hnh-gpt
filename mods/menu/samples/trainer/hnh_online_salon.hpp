// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : ce que la partie dit au jeu, en plus des mouvements : qui est la, le groupe, les points montres, la mission et son objectif, le chat,
// qui frappe, les defis des mods, la campagne, l'heure, le ciel, les avis de recherche, les portes. Rempli ligne par ligne (hnh_online_lignes.hpp). Ne
// connait ni le jeu ni la fenetre : hnh_online_page.hpp le montre et parle pour le joueur, hnh_online_suivi.hpp et hnh_online_portes.hpp l'appliquent.
// L'hote a deja tout juge ; ici tout reste borne, et une ligne inconnue est laissee de cote.
// Les noms des lignes : hnh_online_api.h pour la seance ; les modules « social », « mission », « monde », « campagne » et « mod:<id> » pour le reste. Les
// positions de « social » et de « mission » sont en metres entiers, celles d'un defi en metres, celles de « monde » en quarts de metre.
#pragma once
#include "hnh_online_lignes.hpp"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <deque>
#include <map>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>

namespace hnh_online {

// Une porte du decor : son modele, et la place de son gond au quart de metre. La meme sur tous les PC.
struct CleDePorte {
    std::uint32_t modele = 0;
    std::int32_t x = 0, y = 0, z = 0;
    friend bool operator<(const CleDePorte& a, const CleDePorte& b) { return std::tie(a.modele, a.x, a.y, a.z) < std::tie(b.modele, b.x, b.y, b.z); }
    friend bool operator==(const CleDePorte& a, const CleDePorte& b) { return a.modele == b.modele && a.x == b.x && a.y == b.y && a.z == b.z; }
    static CleDePorte De(std::uint32_t modele, float x, float y, float z) {
        const auto q = [](float v) { return static_cast<std::int32_t>(std::lround(v * 4.0f)); };
        return {modele, q(x), q(y), q(z)};
    }
};
enum class EtatDePorte { Fermee, Ouverte, Verrouillee };

// Une phrase de la bibliotheque, trop longue pour sa place : les phrases entieres qui tiennent. Coupee au milieu, elle s'arretait juste avant ce que le
// joueur peut faire. Une seule phrase, plus longue que sa place, se coupe comme avant.
inline std::string EnPhrases(std::string_view texte, std::size_t lettres) {
    std::string r = lignes::Montrable(texte, lettres);
    if (r == lignes::Montrable(texte, lettres + 1)) return r;  // elle tient
    std::size_t fin = 0;
    for (std::size_t k = 0; k + 1 < r.size(); ++k)
        if ((r[k] == '.' || r[k] == '!' || r[k] == '?') && r[k + 1] == ' ') fin = k + 1;
    if (fin) r.resize(fin);
    return r;
}

class Salon {
public:
    static constexpr std::uint32_t kPlaces = 32;  // plus que le mouvement n'en montre aujourd'hui (HNH_JOUEURS)
    static constexpr std::size_t kParoles = 20, kEntrants = 8, kPoints = 128, kGroupes = 64, kMembres = 16, kInvites = 64, kPortes = 512, kIdMax = 128;
    static constexpr std::size_t kActions = 64, kDefis = 16, kAmis = 64;
    static constexpr double kLoin = 20000.0;  // metres : au-dela, ce n'est pas cette carte

    // Ce qui vient de changer, et qui merite d'etre dit au joueur. Phrase() ou la derniere entree de la liste dit quoi.
    enum class Quoi { Rien, Parole, Entrant, Refus, Annonce, Point, Invite, Mission, Etape, Suite, Defi, Campagne };

    struct Joueur {
        bool la = false, present = true;
        std::string nom, role, id;
        std::uint32_t ping = 0;
    };
    struct Parole {
        std::string nom, texte;
        std::uint32_t place = 0;
        bool groupe = false;
    };
    struct Entrant {
        std::uint32_t numero = 0;  // celui de son bouton : la liste peut bouger entre le regard et le clic
        std::string id, nom;
        std::string repere, ami;  // la marque courte de son identite ; le nom que l'hote lui donne dans sa liste d'amis, si c'est bien lui
        bool faux = false;        // il porte le nom d'un ami, d'un membre ou d'un exclu, avec une autre identite
        bool membre = false;      // deja dans la campagne
    };
    // La partie attend quelqu'un : la bibliotheque l'annonce, et annonce aussi quand elle reprend.
    enum class Droits { Inconnus, Coupes, Permis };  // les mods, pendant cette partie
    enum class Pause { Non, HotePerdu, HoteAbsent, HoteParti, Absents };
    struct Point {
        std::string de;
        float pos[3] = {};
        std::uint32_t groupe = 0;  // 0 : pour tous
    };
    struct Groupe {
        std::string chef;
        std::vector<std::string> membres;
        bool A(std::string_view id) const { return std::find(membres.begin(), membres.end(), id) != membres.end(); }
    };
    struct Invite { std::uint32_t groupe = 0; std::string qui, par; };
    struct Mission {
        enum Phase { Aucune, Proposee, EnCours, Ratee } phase = Aucune;
        std::string titre, resume, partie, mission;  // `mission` : son nom, celui de ses actions
        std::vector<std::string> membres, accords;   // par identite
        std::uint32_t parts = 0, essai = 0, etape = 0;
        std::map<std::string, std::uint32_t> part;
        std::map<std::string, std::string> roles;    // par identite : ce que chacun y fait
        std::size_t Combien(std::string_view role) const { return static_cast<std::size_t>(std::count_if(roles.begin(), roles.end(), [role](const auto& r) { return r.second == role; })); }
        // L'objectif en cours.
        std::string objectif;
        bool lieu = false, arrive = false, scene = false;
        bool attente = false;  // il manque quelqu'un : ceux qui restent votent, continuer sans lui ou reprendre au dernier point
        bool vue = false;      // ma scene est finie, et l'hote le sait
        bool sur = true;       // ce lieu a ete vu dans le jeu ; sinon l'auteur de la mission le dit
        float pos[3] = {}, rayon = 0;
        std::uint32_t faits = 0, total = 0;
        std::vector<std::string> accomplies;  // les actions deja comptees a cette etape
        bool ancre = false;                   // le dernier lieu que la mission a donne : ce qu'il faut faire ensuite est autour
        float depuis[3] = {};
        bool Accomplie(std::string_view a) const { return std::find(accomplies.begin(), accomplies.end(), a) != accomplies.end(); }
        bool Dedans(std::string_view id) const { return std::find(membres.begin(), membres.end(), id) != membres.end(); }
        bool Accord(std::string_view id) const { return std::find(accords.begin(), accords.end(), id) != accords.end(); }
    };
    // Le defi commun d'un mod : des points a passer dans l'ordre. L'hote le compte seul ; apres chaque point, la ligne dit ou est le suivant.
    struct Defi {
        std::uint32_t etape = 0, sur = 0;  // les points deja passes, et combien il y en a
        std::string texte;
        bool lieu = false, fini = false;
        float pos[3] = {}, rayon = 0;
    };
    // L'heure et le ciel demandes par l'hote ou un gestionnaire. Les compteurs changent a chaque demande neuve, pas quand un vieux fait est redit.
    struct Monde { std::uint32_t minutes = 0, ciel = 0, heures = 0, ciels = 0; };
    struct Campagne {
        std::string nom;
        std::int64_t argent = 0;            // la caisse commune
        std::uint32_t missions = 0;         // deja reussies
        std::map<std::string, std::string, std::less<>> membres;  // identite, role
        std::map<std::string, std::int64_t, std::less<>> bourses;  // identite, argent : sa part des missions va la, pas dans la caisse
        std::vector<std::string> invites;
        bool Membre(std::string_view id) const { return membres.find(id) != membres.end(); }
        bool Invite(std::string_view id) const { return std::find(invites.begin(), invites.end(), id) != invites.end(); }
        // Le proprietaire et ceux a qui il l'a confiee.
        bool Gere(std::string_view id) const {
            const auto m = membres.find(id);
            return m != membres.end() && (m->second == "proprietaire" || m->second == "gestionnaire");
        }
    };
    // Choisies dans le launcher avant d'ouvrir, dites a tous. `dites` change a chaque fois ; 0 : cette bibliotheque ne les dit pas.
    struct Regles { std::uint32_t dites = 0; bool blessures = false, passif = true; };

    const Joueur* Qui(std::uint32_t place) const { return place < kPlaces && joueurs_[place].la ? &joueurs_[place] : nullptr; }
    // Mon identite, telle que les modules me nomment. Vide : cette bibliotheque ne la donne pas, et ce qui en depend ne se montre pas.
    const std::string& Identite(std::uint32_t place) const { return joueurs_[std::min(place, kPlaces - 1)].id; }
    std::uint32_t Place(std::string_view id) const {
        for (std::uint32_t p = 0; p < kPlaces; ++p)
            if (!id.empty() && joueurs_[p].la && joueurs_[p].id == id) return p;
        return kPlaces;
    }
    const std::deque<Parole>& Paroles() const { return paroles_; }
    const std::vector<Entrant>& Entrants() const { return entrants_; }
    const Entrant* LEntrant(std::uint32_t numero) const {
        for (const Entrant& e : entrants_)
            if (e.numero == numero) return &e;
        return nullptr;
    }
    void Repondu(std::uint32_t numero) { std::erase_if(entrants_, [&](const Entrant& e) { return e.numero == numero; }); }
    const std::map<std::uint32_t, Point>& Points() const { return points_; }
    std::uint32_t DernierPoint() const { return dernierPoint_; }
    // Un point montre a un groupe ne se voit que dans ce groupe. La bibliotheque dit les memes faits a tous les PC : c'est ici qu'on trie.
    bool PourMoi(const Point& p, std::uint32_t ma_place) const { return !p.groupe || p.groupe == GroupeDe(Identite(ma_place)); }
    const Mission& LaMission() const { return mission_; }
    const std::string& Phrase() const { return phrase_; }
    bool Abregee() const { return abregee_; }  // la fin de Phrase() n'a pas tenu
    const std::map<std::string, Defi>& Defis() const { return defis_; }  // par module : « mod:<id> »
    const std::string& DernierDefi() const { return dernierDefi_; }
    const Monde& LeMonde() const { return monde_; }
    std::uint32_t Recherche(std::uint32_t place) const { return recherches_[std::min(place, kPlaces - 1)]; }  // etoiles, de 0 a 5
    const Campagne& LaCampagne() const { return campagne_; }
    const Regles& LesRegles() const { return regles_; }
    bool Pret(std::string_view id) const { return !id.empty() && std::find(prets_.begin(), prets_.end(), id) != prets_.end(); }
    bool Passif(std::string_view id) const { return !id.empty() && std::find(passifs_.begin(), passifs_.end(), id) != passifs_.end(); }
    // Le nom de l'hote qui me propose de prendre sa suite ; vide : personne ne me le demande.
    const std::string& Suite() const { return suite_; }
    void SuiteDite() { suite_.clear(); }
    Pause LaPause() const { return pause_; }
    Droits LesDroits() const { return droits_; }
    void OublierDroits() { droits_ = Droits::Inconnus; }
    void RefuserMods() { droits_ = Droits::Coupes; }
    // Facultatif : la bibliotheque dit que l'hote de cette partie n'a pas ce droit. Alors aucune de ses actions n'est prise (hnh_online_pouvoirs.hpp).
    bool HoteRefuse() const { return hoteRefuse_; }
    const std::map<CleDePorte, EtatDePorte>& Portes() const { return portes_; }
    std::uint32_t Revision() const { return revision_; }  // change des qu'une porte change

    std::uint32_t GroupeDe(std::string_view id) const {
        for (const auto& [n, g] : groupes_)
            if (!id.empty() && g.A(id)) return n;
        return 0;
    }
    const Groupe* LeGroupe(std::uint32_t n) const {
        const auto it = groupes_.find(n);
        return it == groupes_.end() ? nullptr : &it->second;
    }
    // Celui qui m'invite dans son groupe, s'il y en a un.
    const Invite* MonInvitation(std::string_view moi) const {
        for (const Invite& i : invites_)
            if (!moi.empty() && i.qui == moi) return &i;
        return nullptr;
    }
    bool Invitee(std::uint32_t groupe, std::string_view id) const {
        return std::any_of(invites_.begin(), invites_.end(), [&](const Invite& i) { return i.groupe == groupe && i.qui == id; });
    }

    // Une ligne de la bibliotheque. `ma_place` : la mienne.
    Quoi Recevoir(const lignes::Ligne& l, std::uint32_t ma_place) {
        if (l.module == "joueur") return UnJoueur(l);
        if (l.Est("droits", "moi")) {  // tout autre mot que « oui » : non
            droits_ = l.Oui("mods") ? Droits::Permis : Droits::Coupes;
            return Quoi::Rien;
        }
        if (l.Est("droits", "hote")) {  // ne donne jamais rien a ce PC
            hoteRefuse_ = !l.Oui("mods");
            return Quoi::Rien;
        }
        if (l.module == "entree") return QuiFrappe(l);
        if (l.module == "chat") return UneParole(l);
        if (l.Est("hote", "propose")) {
            suite_ = lignes::Montrable(l.Texte("nom"), 24);
            if (suite_.empty()) suite_ = "?";
            return Quoi::Suite;
        }
        // Une demande partie toute seule a croise sa reponse : c'est deja compte, le joueur n'a rien a en savoir.
        if (l.Est("refus", "mission.deja") || l.Est("refus", "point.deja") || l.Est("refus", "etape.passee")) return Quoi::Rien;
        if (l.module == "annonce") Pauser(l.k);
        if (l.module == "refus" || l.module == "annonce") return Phraser(l, l.module == "refus" ? Quoi::Refus : Quoi::Annonce);
        if (l.Est("etat", "neuf")) return Oublier(), Quoi::Rien;
        if (l.module == "social") return Social(l, ma_place);
        if (l.module == "mission") return UneMission(l, ma_place);
        if (l.module == "monde") return DuMonde(l), Quoi::Rien;
        if (l.module == "campagne") return UneCampagne(l, ma_place);
        if (l.module == "regles") return DesRegles(l), Quoi::Rien;
        if (l.module.rfind("mod:", 0) == 0) return UnDefi(l);
        return Quoi::Rien;
    }

private:
    Quoi Phraser(const lignes::Ligne& l, Quoi quoi) {
        phrase_ = EnPhrases(l.Texte("texte"), 110);
        abregee_ = phrase_ != lignes::Montrable(l.Texte("texte"), lignes::kLigneMax);
        return phrase_.empty() ? Quoi::Rien : quoi;
    }
    // Les faits seulement : ceux qui valent encore suivent. Les participants reviennent d'eux-memes toutes les deux secondes ; ce qui a ete dit et ceux
    // qui attendent a la porte ne sont pas des faits.
    void Oublier() {
        points_.clear();
        groupes_.clear();
        invites_.clear();
        portes_.clear();
        suite_.clear();
        pause_ = Pause::Non;  // l'etat qui vaut arrive : celui qui le dit est la
        prets_.clear();
        passifs_.clear();
        recherches_ = {};
        defis_.clear();
        campagne_ = {};
        mission_ = {};
        ++revision_;
        redite_ = true;  // jusqu'aux participants, qui viennent en dernier
    }
    void Pauser(std::string_view k) {
        if (k == "hote.perdu") pause_ = Pause::HotePerdu;
        else if (k == "hote.absent") pause_ = Pause::HoteAbsent;
        else if (k == "hote.parti") pause_ = Pause::HoteParti;
        else if (k == "pause") pause_ = Pause::Absents;
        else if (k == "pause.fin" || k == "pause.sans_eux" || k == "hote.revenu" || k == "releve.faite" || k == "releve.prise" || k == "releve.a_part" ||
                 k == "entree.attente")  // je suis revenu a la porte : l'hote est la, c'est a lui de repondre
            pause_ = Pause::Non;
    }
    static void Mettre(std::vector<std::string>& liste, const std::string& id, bool oui) {
        std::erase(liste, id);
        if (oui && !id.empty() && liste.size() < kAmis) liste.push_back(id);
    }
    static std::string UneIdentite(const lignes::Ligne& l, std::string_view cle) {
        const std::string_view v = l.Texte(cle);
        return v.size() > kIdMax ? std::string() : std::string(v);
    }
    // Trois nombres, en metres, sur cette carte.
    static bool Lieu(const lignes::Ligne& l, float (&ou)[3]) {
        double v[3];
        static constexpr const char* const kCles[] = {"x", "y", "z"};
        for (int k = 0; k < 3; ++k)
            if (!l.Nombre(kCles[k], v[k]) || std::fabs(v[k]) > kLoin) return false;
        for (int k = 0; k < 3; ++k) ou[k] = static_cast<float>(v[k]);
        return true;
    }

    Quoi UnJoueur(const lignes::Ligne& l) {
        std::uint32_t p = 0;
        redite_ = false;
        if (!l.Compte("place", kPlaces - 1, p)) return Quoi::Rien;
        if (l.k == "parti") joueurs_[p] = {};
        if (l.k != "la") return Quoi::Rien;
        const std::string id = UneIdentite(l, "id");
        for (std::uint32_t q = 0; q < kPlaces && !id.empty(); ++q)
            if (q != p && joueurs_[q].id == id) joueurs_[q] = {};  // il a change de place : l'hote n'est plus le meme
        Joueur& j = joueurs_[p];
        j.la = true;
        j.present = l.Oui("present", true);
        j.nom = lignes::Montrable(l.Texte("nom"), 24);
        j.role = lignes::Montrable(l.Texte("role"), 16);
        j.id = id;
        if (!l.Compte("ping", 60000, j.ping)) j.ping = 0;
        return Quoi::Rien;
    }
    Quoi QuiFrappe(const lignes::Ligne& l) {
        const std::string id = UneIdentite(l, "id");
        if (id.empty()) return Quoi::Rien;
        const auto deja = std::find_if(entrants_.begin(), entrants_.end(), [&](const Entrant& e) { return e.id == id; });
        if (l.k == "partie" && deja != entrants_.end()) entrants_.erase(deja);
        if (l.k != "demande" || deja != entrants_.end() || entrants_.size() >= kEntrants) return Quoi::Rien;
        std::string nom = lignes::Montrable(l.Texte("nom"), 24);
        entrants_.push_back({++frappes_, id, nom.empty() ? "?" : std::move(nom), lignes::Montrable(l.Texte("repere"), 6), lignes::Montrable(l.Texte("ami"), 24), l.Oui("nom_d_ami"), l.Oui("membre")});
        return Quoi::Entrant;
    }
    Quoi UneParole(const lignes::Ligne& l) {
        Parole p{lignes::Montrable(l.Texte("nom"), 24), lignes::Montrable(l.Texte("texte"), 200), 0, l.Oui("groupe")};
        if (l.k != "dit" || p.texte.find_first_not_of(' ') == std::string::npos || !l.Compte("place", kPlaces - 1, p.place)) return Quoi::Rien;
        if (paroles_.size() >= kParoles) paroles_.pop_front();
        paroles_.push_back(std::move(p));
        return Quoi::Parole;
    }

    Quoi Social(const lignes::Ligne& l, std::uint32_t ma_place) {
        std::uint32_t n = 0;
        const std::string qui = UneIdentite(l, "qui"), &moi = Identite(ma_place);
        if (l.k == "marqueur") {
            Point p;
            if (!l.Compte("m", UINT32_MAX, n) || !Lieu(l, p.pos) || (!points_.count(n) && points_.size() >= kPoints)) return Quoi::Rien;
            p.de = qui;
            if (l.Cherche("g") && (!l.Compte("g", UINT32_MAX, p.groupe) || !p.groupe)) p.groupe = UINT32_MAX;  // illisible : pour personne
            const bool neuf = !points_.count(n);
            points_[n] = std::move(p);
            dernierPoint_ = n;
            return neuf && !redite_ && (moi.empty() || qui != moi) && PourMoi(points_[n], ma_place) ? Quoi::Point : Quoi::Rien;
        }
        if (l.k == "marqueur_retire") {
            if (l.Compte("m", UINT32_MAX, n)) points_.erase(n);
            return Quoi::Rien;
        }
        if (l.k == "pret") return Mettre(prets_, qui, l.Oui("oui")), Quoi::Rien;
        if (l.k == "passif") return Mettre(passifs_, qui, l.Oui("actif")), Quoi::Rien;  // « passif_sortie » : il dure encore dix secondes
        if (qui.empty() || !l.Compte("g", UINT32_MAX, n) || !n) return Quoi::Rien;
        if (l.k == "groupe") {
            if (groupes_.count(n) || groupes_.size() < kGroupes) groupes_[n] = {qui, {qui}};
            return Quoi::Rien;
        }
        if (l.k == "invite") {
            SansInvitation(n, qui);
            if (invites_.size() >= kInvites) return Quoi::Rien;
            invites_.push_back({n, qui, UneIdentite(l, "par")});
            return !moi.empty() && qui == moi ? Quoi::Invite : Quoi::Rien;
        }
        if (l.k == "invitation_finie" || l.k == "entre") SansInvitation(n, qui);
        const auto it = groupes_.find(n);
        if (it == groupes_.end()) return Quoi::Rien;
        Groupe& g = it->second;
        if (l.k == "entre" && !g.A(qui) && g.membres.size() < kMembres) g.membres.push_back(qui);
        else if (l.k == "chef") g.chef = qui;
        else if (l.k == "sorti") {
            std::erase(g.membres, qui);
            const bool vide = g.membres.empty();  // ses points pour ce groupe s'en vont avec lui, sans autre ligne
            std::erase_if(points_, [&](const auto& p) { return p.second.groupe == n && (vide || p.second.de == qui); });
            if (vide) groupes_.erase(it);
            else if (g.chef == qui) g.chef = g.membres.front();
        }
        return Quoi::Rien;
    }
    void SansInvitation(std::uint32_t n, const std::string& qui) { std::erase_if(invites_, [&](const Invite& i) { return i.groupe == n && i.qui == qui; }); }

    Quoi UneMission(const lignes::Ligne& l, std::uint32_t ma_place) {
        Mission& m = mission_;
        std::uint32_t n = 0;
        const std::string qui = UneIdentite(l, "joueur");
        // Une phrase de l'hote (« Point de reprise. », « Mission ratée »...) : dite telle quelle.
        const auto dite = [&] { return Phraser(l, Quoi::Annonce); };
        if (l.k == "proposee") {
            m = {};
            m.phase = Mission::Proposee;
            m.titre = lignes::Montrable(l.Texte("titre"), 48);
            m.resume = lignes::Montrable(l.Texte("texte"), 130);
            m.partie = UneIdentite(l, "partie");
            m.mission = UneIdentite(l, "mission");
            return Quoi::Mission;
        }
        if (m.phase == Mission::Aucune) return Quoi::Rien;
        if (l.k == "reussie" || l.k == "abandon") return m = {}, dite();
        if (l.k == "joueur" && !qui.empty() && !m.Dedans(qui) && m.membres.size() < kPlaces) m.membres.push_back(qui);
        if (l.k == "joueur" && m.Dedans(qui)) m.roles[qui] = lignes::Montrable(l.Texte("role"), 16);
        else if (l.k == "parti" || l.k == "sorti") std::erase(m.membres, qui), m.roles.erase(qui);
        else if (l.k == "parts") {  // les parts ont change : chacun doit les accepter de nouveau
            if (l.Compte("version", UINT32_MAX, n)) m.parts = n;
            m.part.clear();
            m.accords.clear();
        } else if (l.k == "part" && !qui.empty() && l.Compte("part", 100, n) && m.part.size() < kPlaces) m.part[qui] = n;
        else if (l.k == "accord" && !qui.empty() && !m.Accord(qui) && m.accords.size() < kPlaces) m.accords.push_back(qui);
        else if (l.k == "depart") m.phase = Mission::EnCours;
        else if (l.k == "reprise") {
            m.phase = Mission::EnCours;
            if (l.Compte("essai", UINT32_MAX, n)) m.essai = n;
        } else if (l.k == "etape") {
            if (!l.Compte("etape", 1000, m.etape)) return Quoi::Rien;
            m.objectif = lignes::Montrable(l.Texte("texte"), 200);
            // Au retour en cours d'objectif, seule cette etape est redite. Les anciennes seances
            // 1.15.3 ne donnent pas ses coordonnees : garder alors le dernier trajet connu.
            if (l.Texte("genre") == "objectif" && Lieu(l, m.depuis)) m.ancre = true;
            else if (m.lieu) m.ancre = true, std::copy(m.pos, m.pos + 3, m.depuis);
            m.lieu = l.Texte("genre") == "trajet" && Lieu(l, m.pos);
            m.sur = !l.Oui("a_verifier");
            m.rayon = l.Compte("rayon", 1000, n) ? static_cast<float>(n) : 0.0f;
            m.scene = l.Texte("genre") == "cinematique";
            m.arrive = m.vue = false;
            m.accomplies.clear();
            m.faits = 0;
            m.total = l.Compte("total", 1000, n) ? n : 0;
            return m.objectif.empty() ? Quoi::Rien : Quoi::Etape;
        } else if (l.k == "arrive" || l.k == "cine_fini") {
            // Par identite : apres une coupure, l'hote redit les anciennes places. Sans la mienne, la place suffit.
            const std::string& moi = Identite(ma_place);
            if (moi.empty() || qui.empty() ? l.Compte("place", kPlaces - 1, n) && n == ma_place : qui == moi) (l.k == "arrive" ? m.arrive : m.vue) = true;
        } else if (l.k == "fait") {
            if (l.Compte("compte", 1000, n)) m.faits = n;
            if (l.Compte("total", 1000, n)) m.total = n;
            const std::string a = UneIdentite(l, "action");
            if (!a.empty() && !m.Accomplie(a) && m.accomplies.size() < kActions) m.accomplies.push_back(a);
        } else if (l.k == "ecarte") m.attente = false;
        else if (l.k == "echec") {
            m.phase = Mission::Ratee;
            return dite();
        } else if (l.k == "point" || l.k == "attente" || l.k == "retour") {
            if (l.k != "point") m.attente = l.k == "attente";
            return dite();
        }
        return Quoi::Rien;
    }

    Quoi UnDefi(const lignes::Ligne& l) {
        Defi d;
        if ((l.k != "passe" && l.k != "reussi") || !l.Compte("sur", 100, d.sur) || !l.Compte("etape", d.sur, d.etape) || (!defis_.count(l.module) && defis_.size() >= kDefis)) return Quoi::Rien;
        double r = 0;  // a virgule, comme ses trois nombres
        d.fini = l.k == "reussi";
        d.texte = lignes::Montrable(l.Texte("texte"), 110);
        d.rayon = l.Nombre("rayon", r) && r > 0 && r <= 1000 ? static_cast<float>(r) : 0.0f;
        d.lieu = !d.fini && d.rayon > 0 && Lieu(l, d.pos);
        defis_[l.module] = std::move(d);
        dernierDefi_ = l.module;
        return redite_ ? Quoi::Rien : Quoi::Defi;  // redit : la page le montre, sans le crier
    }

    Quoi UneCampagne(const lignes::Ligne& l, std::uint32_t ma_place) {
        Campagne& c = campagne_;
        const std::string qui = UneIdentite(l, "joueur");
        std::int64_t v = 0;
        if (l.k == "neuf") {  // elle se redit en entier, sauf les invitations
            std::vector<std::string> garde = std::move(c.invites);
            c = {};
            c.invites = std::move(garde);
        }
        else if (l.k == "nom") c.nom = lignes::Montrable(l.Texte("nom"), 48);
        else if (l.k == "membre") {
            if (!qui.empty() && (c.membres.count(qui) || c.membres.size() < kAmis)) c.membres[qui] = lignes::Montrable(l.Texte("role"), 16);
            Mettre(c.invites, qui, false);
        } else if (l.k == "parti") c.membres.erase(qui), c.bourses.erase(qui);
        else if (l.k == "sans_invitation") Mettre(c.invites, qui, false);
        else if (l.k == "argent" && l.Entier("total", v)) {
            const std::string de = UneIdentite(l, "de");
            v = std::clamp<std::int64_t>(v, 0, 1000000000000);
            if (de == "commun") c.argent = v;
            else if (c.Membre(de)) c.bourses[de] = v;
        }
        else if (l.k == "mission") c.missions = std::min(c.missions + 1, 9999u);
        else if (l.k == "invitation") {
            const bool deja = c.Invite(qui);
            Mettre(c.invites, qui, true);
            return !deja && !qui.empty() && qui == Identite(ma_place) ? Quoi::Campagne : Quoi::Rien;
        }
        return Quoi::Rien;
    }

    void DesRegles(const lignes::Ligne& l) {
        const std::string_view c = l.Texte("combat");
        if (c != "cooperation" && c != "tir_allie" && c != "pvp_libre") return;  // une regle que ce menu ne connait pas : la case reste a l'hote
        regles_ = {regles_.dites + 1, c != "cooperation", l.Oui("passif_permis", true)};
    }

    void DuMonde(const lignes::Ligne& l) {
        std::uint32_t n = 0, p = 0;
        if (l.k == "porte") UnePorte(l);
        else if (l.k == "heure" && l.Compte("minutes", 1439, n) && !redite_) monde_.minutes = n, ++monde_.heures;
        else if (l.k == "meteo" && l.Compte("type", UINT32_MAX, n) && !redite_) monde_.ciel = n, ++monde_.ciels;
        else if (l.k == "recherche" && l.Compte("cible", kPlaces - 1, p) && l.Compte("niveau", 5, n)) recherches_[p] = n;
    }

    void UnePorte(const lignes::Ligne& l) {
        CleDePorte c;
        double v[3];
        static constexpr const char* const kCles[] = {"x", "y", "z"};
        for (int k = 0; k < 3; ++k)
            if (!l.Nombre(kCles[k], v[k]) || std::fabs(v[k]) > kLoin * 4) return;
        if (!l.Compte("modele", UINT32_MAX, c.modele) || !c.modele) return;
        c.x = static_cast<std::int32_t>(v[0]);
        c.y = static_cast<std::int32_t>(v[1]);
        c.z = static_cast<std::int32_t>(v[2]);
        const std::string_view e = l.Texte("etat");
        if (e != "ouverte" && e != "fermee" && e != "verrouillee") return;
        if (!portes_.count(c) && portes_.size() >= kPortes) {  // l'hote n'en garde pas plus : il en oublie une, fermee s'il y en a
            const auto fermee = std::find_if(portes_.begin(), portes_.end(), [](const auto& p) { return p.second == EtatDePorte::Fermee; });
            portes_.erase(fermee == portes_.end() ? portes_.begin() : fermee);
        }
        portes_[c] = e == "ouverte" ? EtatDePorte::Ouverte : e == "fermee" ? EtatDePorte::Fermee : EtatDePorte::Verrouillee;
        ++revision_;
    }

    std::array<Joueur, kPlaces> joueurs_;
    std::deque<Parole> paroles_;
    std::vector<Entrant> entrants_;
    std::map<std::uint32_t, Point> points_;
    std::map<std::uint32_t, Groupe> groupes_;
    std::vector<Invite> invites_;
    std::map<CleDePorte, EtatDePorte> portes_;
    Mission mission_;
    std::map<std::string, Defi> defis_;
    Campagne campagne_;
    Regles regles_;
    Monde monde_;
    std::array<std::uint32_t, kPlaces> recherches_{};
    std::vector<std::string> prets_, passifs_;
    bool redite_ = false, hoteRefuse_ = false, abregee_ = false;
    Pause pause_ = Pause::Non;
    Droits droits_ = Droits::Inconnus;
    std::string phrase_, suite_, dernierDefi_;
    std::uint32_t frappes_ = 0, dernierPoint_ = 0, revision_ = 0;
};

}  // namespace hnh_online
