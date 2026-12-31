// SPDX-License-Identifier: GPL-3.0-or-later
// HNH Club, cote jeu : mes amis, qui est connecte, qui m'invite, qui veut etre mon ami. Rempli par les lignes du module « club » (hnh_online_lignes.hpp),
// dans une partie ou non. Ne connait ni le jeu ni la fenetre : hnh_online_page.hpp le montre et parle pour le joueur.
// Tout est borne, une ligne inconnue est laissee de cote, et ni pseudo ni identite ne va au journal.
//   jeu -> bibliotheque : club lister ; club inviter, accepter, refuser, rejoindre, ecarter id ; club ajouter id nom ; club visible oui
//   bibliotheque -> jeu : club moi id nom visible relais (ma partie passe par le relais du Club) ; club ami id nom etat partie joueurs depuis rejoindre attente ; club parti id ; club demande id nom ;
//                         club rencontre id nom ; club invitation id nom sens etat texte texte_en ; club partir id nom creer (c'est ma partie qui s'ouvre) ; club fin (la liste est
//                         complete) ; refus club.<raison> texte texte_en
#pragma once
#include "hnh_online_lignes.hpp"

#include <algorithm>
#include <cstdint>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace hnh_online {

class Club {
public:
    static constexpr std::size_t kAmis = 64, kAppels = 8, kRencontres = 8, kIdMax = 128, kNom = 24;
    static constexpr std::uint32_t kRevenu = 600000;  // ms : parti depuis moins longtemps, il revient d'un redemarrage ; cela ne se dit pas

    enum class Etat { Absent, Launcher, EnJeu, AvecMoi };
    enum class Acces { Aucune, Ouverte, Pleine };  // sa partie
    // Ce qui vient de changer, et qui merite un mot. Qui() dit de qui il s'agit, Phrase() ce que la bibliotheque en dit, si elle en dit quelque chose.
    enum class Quoi { Rien, Connecte, Invite, Demande, Perimee, Envoyee, Acceptee, Refusee, SansReponse, Echec, Partir };

    struct Ami {
        std::uint32_t numero = 0;  // celui de sa rangee, le meme tant que le jeu tourne : la liste peut bouger entre le regard et le clic
        std::string id, nom;
        Etat etat = Etat::Absent;
        Acces partie = Acces::Aucune;
        std::uint32_t joueurs = 0, depuis = 0;  // dans sa partie ; secondes dans cet etat, quand la ligne est arrivee
        std::uint32_t luA = 0, partiA = 0;
        bool rejoindre = false, attente = false;  // sa partie m'est ouverte ; il n'a pas encore accepte d'etre mon ami
        bool invite = false;                      // il n'a pas encore repondu a mon invitation
        std::string mot;                          // ce que la bibliotheque en dit
        bool Connecte() const { return etat != Etat::Absent && !attente; }
    };
    // Quelqu'un attend ma reponse (il m'invite dans sa partie, ou il veut etre mon ami), ou je l'ai croise dans une partie.
    struct Appel {
        std::uint32_t numero = 0;
        std::string id, nom;
        bool plusTard = false;
    };

    bool Parle() const { return parle_; }      // cette bibliotheque connait le Club
    bool Complet() const { return complet_; }  // la liste est arrivee en entier au moins une fois
    const std::string& MonNom() const { return nom_; }
    // -1 : la bibliotheque n'en dit rien, et le reglage ne se montre pas.
    int Visible() const { return visible_; }
    const std::vector<Ami>& Amis() const { return amis_; }
    const std::vector<Appel>& Invitations() const { return invitations_; }
    const std::vector<Appel>& Demandes() const { return demandes_; }
    const std::vector<Appel>& Rencontres() const { return rencontres_; }
    std::uint32_t Dernier() const { return dernier_; }  // l'appel qui vient d'arriver
    const std::string& Qui() const { return qui_; }
    const std::string& Phrase() const { return phrase_; }
    // L'ordre des amis connectes, par numero.
    const std::vector<std::uint32_t>& EnHaut() const { return haut_; }

    const Ami* LAmi(std::uint32_t numero) const {
        for (const Ami& a : amis_)
            if (a.numero == numero) return &a;
        return nullptr;
    }
    const Ami* ParIdentite(std::string_view id) const {
        for (const Ami& a : amis_)
            if (!id.empty() && a.id == id) return &a;
        return nullptr;
    }
    static const Appel* Trouver(const std::vector<Appel>& liste, std::uint32_t numero) {
        for (const Appel& a : liste)
            if (a.numero == numero) return &a;
        return nullptr;
    }
    static const Appel* De(const std::vector<Appel>& liste, std::string_view id) {
        for (const Appel& a : liste)
            if (!id.empty() && a.id == id) return &a;
        return nullptr;
    }
    bool Attend(std::uint32_t numero) const { return Trouver(invitations_, numero) || Trouver(demandes_, numero); }
    // Deux amis du meme nom : la fin de leur identite les distingue.
    std::string NomDe(const Ami& a) const {
        const auto memes = std::count_if(amis_.begin(), amis_.end(), [&](const Ami& b) { return b.nom == a.nom; });
        return memes < 2 || a.id.size() < 4 || !lignes::NomBon(a.id) ? a.nom : a.nom + " #" + a.id.substr(a.id.size() - 4);
    }

    // Sa case vient d'etre changee : la bibliotheque le redira (« moi »).
    void SeMontrer(bool oui) { visible_ = oui ? 1 : 0; }
    // Repondu : l'appel s'en va. Plus tard : il ne s'affiche plus tout en haut, et reste a la portee du joueur.
    void Repondu(std::uint32_t numero) {
        for (std::vector<Appel>* l : {&invitations_, &demandes_, &rencontres_}) std::erase_if(*l, [numero](const Appel& a) { return a.numero == numero; });
    }
    void PlusTard(std::uint32_t numero) {
        for (std::vector<Appel>* l : {&invitations_, &demandes_})
            for (Appel& a : *l)
                if (a.numero == numero) a.plusTard = true;
    }
    // Les connectes, ceux qu'on peut rejoindre d'abord ; ceux de ma partie ont deja leur carte. Fenetre ouverte (`fige`), personne ne change de place :
    // celui qui s'en va garde sa rangee, celui qui arrive se met a la suite. Sinon la rangee visee glisserait sous le doigt du joueur.
    void Ranger(bool fige) {
        if (!fige) haut_.clear();
        std::erase_if(haut_, [&](std::uint32_t n) { return !LAmi(n); });
        const auto debut = static_cast<std::ptrdiff_t>(haut_.size());
        for (const Ami& a : amis_)
            if (a.Connecte() && a.etat != Etat::AvecMoi && std::find(haut_.begin(), haut_.begin() + debut, a.numero) == haut_.begin() + debut) haut_.push_back(a.numero);
        const auto rang = [&](std::uint32_t n) {
            const Ami& a = *LAmi(n);
            return a.rejoindre ? 0 : a.etat == Etat::EnJeu ? 1 : 2;
        };
        std::stable_sort(haut_.begin() + debut, haut_.end(), [&](std::uint32_t a, std::uint32_t b) {
            const int x = rang(a), y = rang(b);
            return x != y ? x < y : LAmi(a)->nom < LAmi(b)->nom;
        });
    }

    // Une ligne « club » de la bibliotheque. Ses phrases viennent dans les deux langues. `attendue` : le joueur vient de demander quelque chose.
    Quoi Recevoir(const lignes::Ligne& l, std::uint32_t t, bool anglais = false, bool attendue = false) {
        parle_ = true;
        qui_.clear();
        phrase_ = lignes::Montrable(l.Texte(anglais && l.Cherche("texte_en") ? "texte_en" : "texte"), 110);
        if (l.k == "moi") {
            nom_ = lignes::Montrable(l.Texte("nom"), kNom);
            if (l.Cherche("visible")) visible_ = l.Oui("visible") ? 1 : 0;
            return Quoi::Rien;
        }
        if (l.k == "fin") return complet_ = true, Quoi::Rien;  // qui n'a pas change n'est pas redit : seul « parti » enleve quelqu'un
        const std::string_view id = l.Texte("id");
        if (id.empty() || id.size() > kIdMax) return Quoi::Rien;
        if (l.k == "ami") return UnAmi(l, id, t);
        if (l.k == "parti") {
            std::erase_if(amis_, [&](const Ami& a) { return a.id == id; });
            for (std::vector<Appel>* liste : {&invitations_, &demandes_, &rencontres_}) std::erase_if(*liste, [&](const Appel& a) { return a.id == id; });
            return Quoi::Rien;
        }
        if (l.k == "demande") return Appeler(demandes_, l, id, kAppels) ? Quoi::Demande : Quoi::Rien;
        if (l.k == "rencontre") return Appeler(rencontres_, l, id, kRencontres), Quoi::Rien;
        if (l.k == "invitation") {
            const bool redite = FinDite(l, id);
            const Quoi q = UneInvitation(l, id);
            return redite && !attendue ? Quoi::Rien : q;
        }
        if (l.k != "partir") return Quoi::Rien;
        const Ami* const a = ParIdentite(id);
        qui_ = a ? a->nom : UnNom(l);
        return Quoi::Partir;
    }

private:
    static std::string UnNom(const lignes::Ligne& l) {
        std::string n = lignes::Montrable(l.Texte("nom"), kNom);
        for (char& c : n)
            if (c == '|' || c == '=') c = ' ';  // ils separent les boutons d'une rangee
        return n.find_first_not_of(' ') == std::string::npos ? "?" : n;
    }
    Quoi UnAmi(const lignes::Ligne& l, std::string_view id, std::uint32_t t) {
        auto a = std::find_if(amis_.begin(), amis_.end(), [&](const Ami& x) { return x.id == id; });
        const bool neuf = a == amis_.end();
        if (neuf) {
            if (amis_.size() >= kAmis) return Quoi::Rien;
            Ami ami;
            ami.numero = ++numeros_;
            ami.id = id;
            amis_.push_back(std::move(ami));
            a = amis_.end() - 1;
        }
        const bool avant = a->Connecte();
        const std::string_view e = l.Texte("etat"), p = l.Texte("partie");
        a->nom = UnNom(l);
        a->etat = e == "launcher" ? Etat::Launcher : e == "en_jeu" ? Etat::EnJeu : e == "dans_la_partie" ? Etat::AvecMoi : Etat::Absent;
        a->partie = p == "ouverte" ? Acces::Ouverte : p == "pleine" ? Acces::Pleine : Acces::Aucune;
        a->attente = l.Oui("attente");
        a->rejoindre = l.Oui("rejoindre") && a->Connecte() && a->etat != Etat::AvecMoi;
        if (!l.Compte("joueurs", 32, a->joueurs)) a->joueurs = 0;
        if (!l.Compte("depuis", UINT32_MAX, a->depuis)) a->depuis = 0;
        a->luA = t;
        if (!a->Connecte() || a->etat == Etat::AvecMoi) a->invite = false;
        // Il est mon ami : sa demande et la rencontre n'ont plus rien a attendre.
        for (std::vector<Appel>* liste : {&demandes_, &rencontres_}) std::erase_if(*liste, [&](const Appel& x) { return x.id == id; });
        if (avant && !a->Connecte()) a->partiA = t ? t : 1;
        if (neuf || !complet_ || avant || !a->Connecte() || a->etat == Etat::AvecMoi || (a->partiA && t - a->partiA < kRevenu)) return Quoi::Rien;
        qui_ = a->nom;
        return Quoi::Connecte;
    }
    // Vrai : c'est la premiere fois qu'on l'entend.
    bool Appeler(std::vector<Appel>& liste, const lignes::Ligne& l, std::string_view id, std::size_t max) {
        for (Appel& a : liste)
            if (a.id == id) return a.nom = UnNom(l), false;
        if (liste.size() >= max) liste.erase(liste.begin());
        liste.push_back({++numeros_, std::string(id), UnNom(l)});
        dernier_ = numeros_;
        qui_ = liste.back().nom;
        return true;
    }
    // Une invitation finie reste une demi-minute dans la liste, et la liste se redit a chaque ouverture de la fenetre : sa fin ne se dit qu'une fois.
    bool FinDite(const lignes::Ligne& l, std::string_view id) {
        const std::string qui = std::string(l.Texte("sens")) + ' ' + std::string(id);
        const std::string fin = l.Texte("etat") == "attend" ? std::string() : std::string(l.Texte("etat")) + ' ' + phrase_;
        const auto f = std::find_if(finies_.begin(), finies_.end(), [&](const auto& x) { return x.first == qui; });
        if (f != finies_.end()) return std::exchange(f->second, fin) == fin && !fin.empty();
        if (finies_.size() >= kAmis) finies_.erase(finies_.begin());
        finies_.emplace_back(qui, fin);
        return false;
    }
    Quoi UneInvitation(const lignes::Ligne& l, std::string_view id) {
        const std::string_view etat = l.Texte("etat"), sens = l.Texte("sens");
        if (sens == "recue") {
            if (etat == "attend") return Appeler(invitations_, l, id, kAppels) ? Quoi::Invite : Quoi::Rien;
            const Appel* const i = De(invitations_, id);
            const bool connue = i != nullptr;
            qui_ = i ? i->nom : UnNom(l);
            std::erase_if(invitations_, [&](const Appel& a) { return a.id == id; });
            return etat == "echec" ? Quoi::Echec : etat == "expiree" && connue ? Quoi::Perimee : Quoi::Rien;
        }
        if (sens != "envoyee") return Quoi::Rien;
        const auto a = std::find_if(amis_.begin(), amis_.end(), [&](const Ami& x) { return x.id == id; });
        qui_ = a == amis_.end() ? UnNom(l) : a->nom;
        const bool redit = a != amis_.end() && a->invite && a->mot == phrase_;
        if (a != amis_.end()) a->invite = etat == "attend", a->mot = phrase_;
        if (etat == "attend") return redit ? Quoi::Rien : Quoi::Envoyee;
        return etat == "acceptee" ? Quoi::Acceptee : etat == "refusee" ? Quoi::Refusee : etat == "expiree" ? Quoi::SansReponse : Quoi::Echec;
    }

    std::vector<Ami> amis_;
    std::vector<Appel> invitations_, demandes_, rencontres_;
    std::vector<std::pair<std::string, std::string>> finies_;  // de qui et dans quel sens ; sa fin, deja dite
    std::vector<std::uint32_t> haut_;
    std::string nom_, qui_, phrase_;
    std::uint32_t numeros_ = 0, dernier_ = 0;
    int visible_ = -1;
    bool parle_ = false, complet_ = false;
};

}  // namespace hnh_online
