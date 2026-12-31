// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : la page « Mon personnage » de la fenetre du menu, pendant une partie en ligne (membre de PageEnLigne, hnh_online_page.hpp).
//
// La meme pour chaque joueur, des qu'il est dans la partie, pour Jason et pour Lucia. Un choix dans une liste se met tout de suite ; s'il ne peut pas (voiture, mission,
// chargement), la page dit pourquoi et le met toute seule apres. « Garder ce personnage » l'ecrit sur ce PC, et il revient a la prochaine partie.
// Tout passe par la liste fermee de hnh_personnage.hpp : aucun ordre de cette page n'atteint une autre option du menu. Reglage qui la coupe : HNH_PERSONNAGE=0.
#pragma once
#include <charconv>
#include <cmath>
#include <functional>
#include <map>
#include <string>
#include <vector>

#include "hnh_code_local.hpp"
#include "hnh_langue.hpp"
#include "hnh_online_lignes.hpp"

namespace trainer::hnh {

// Profil d'apparence local à l'éditeur en jeu. Jamais de données sociales ou de progression.
using LookSession=std::array<std::uint32_t,22>;
inline constexpr std::string_view kChampsPerso[]={
    "modele","graisse","coiffure","muscles","collier","sourcils","teinte_sourcils","lunettes","visage","haut","bas","chaussures","teinte",
    "chapeau","montre","bracelet","bague","boucles","gants","echarpe","ceinture","chaussettes"};
static_assert(std::size(kChampsPerso)==std::tuple_size_v<LookSession>);
inline std::string EcrireStyleSession(const LookSession& codes) {
    std::string s="version=3\n";
    for (std::size_t i=0;i<codes.size();++i) s+=std::string(kChampsPerso[i])+"="+std::to_string(codes[i])+"\n";
    return s;
}
// Les profils 2 et 3, un style pour les deux heros ; du profil 4, le style du premier des deux qui en a un.
inline LookSession LireStyleSession(std::string_view texte,bool* valide=nullptr) {
    if (valide) *valide=false;
    if (texte.starts_with("version=4\n")) {
        FichesPerso f;
        const bool bon=LirePersos(texte,f);
        if (valide) *valide=bon;
        return f[f[0].Habille() ? 0 : 1].traits;
    }
    const bool ancien=texte.starts_with("version=2\n");
    if (!ancien && !texte.starts_with("version=3\n")) return {};
    texte.remove_prefix(10);
    LookSession codes{};
    for (std::size_t i=0;i<(ancien ? 13u : codes.size());++i) {
        const auto nom=ancien && i==7 ? std::string_view("reserve") : kChampsPerso[i];
        if (!texte.starts_with(nom)) return {};
        texte.remove_prefix(nom.size());
        if (!texte.starts_with("=")) return {};
        texte.remove_prefix(1);
        const auto fin=texte.find('\n');
        if (fin==std::string_view::npos || !fin || fin>10) return {};
        auto r=std::from_chars(texte.data(),texte.data()+fin,codes[i]);
        if (r.ec!=std::errc{} || r.ptr!=texte.data()+fin) return {};
        texte.remove_prefix(fin+1);
    }
    if (!texte.empty()) return {};
    if (ancien) codes[7]=0; // 1.15.1 réservait ce champ, ne pas l'interpréter comme des lunettes.
    if (valide) *valide=true;
    return codes;
}
// Le personnage garde, quel que soit l'age du profil. Un ancien sert aux deux heros : chacun n'en prend que ce qui lui va.
inline bool LirePersonnage(std::string_view texte, FichesPerso& fiches) {
    if (LirePersos(texte, fiches)) return true;
    bool bon = false;
    LookSession codes = LireStyleSession(texte, &bon);
    if (!bon) return false;
    const std::uint32_t qui = std::exchange(codes[0], 0u);
    if (qui != kLucia) fiches[0].traits = codes;
    if (qui != kJason) fiches[1].traits = codes;
    return true;
}
// Petites listes utilisables à la souris. Le numéro choisi est stable dans
// le catalogue et les index présentés ne sont valides que dans le lot affiché.
struct LotCreateur {
    static constexpr std::size_t kParPage=1024;
    std::size_t numero=0, nombre=0, choix=0, debut=0, fin=0;
    template<class Liste> void Construire(const Liste& liste,std::uint32_t article,std::size_t demande) {
        const auto n=liste.size();
        if (n<2) { *this={}; return; }
        nombre=1+(n-2)/kParPage;
        const auto actuel=std::find_if(liste.begin(),liste.end(),[&](const auto& a){return a.first==article;});
        choix=actuel==liste.end()?0:static_cast<std::size_t>(actuel-liste.begin());
        numero=demande && demande<=nombre ? demande-1 : choix ? (choix-1)/kParPage : 0;
        debut=1+numero*kParPage;
        fin=std::min(n,debut+kParPage);
    }
    bool Epingler() const { return choix && (choix<debut || choix>=fin); }
};

template <class F>
class PagePerso {
public:
    using Dire = std::function<void(bool bien, bool mal, const std::string&)>;
    PagePerso(F& f, Dire dire) : f_(f), dire_(std::move(dire)) {}

    // Le personnage garde sur ce PC : dans le profil que donne le launcher ; sans lui, dans le dossier du menu.
    void Dossier(const std::string& dossier) {
#if defined(_WIN32)
        char v[8] = {};
        const unsigned long n = GetEnvironmentVariableA("HNH_PERSONNAGE", v, sizeof(v));
        coupe_ = n == 1 && v[0] == '0';
#endif
        profil_ = hnh_online::CodeLocal::Profil();
        local_ = dossier + "hnh_personnage.txt";
        gardees_ = {};
        connu_ = LirePersonnage(profil_.empty() ? LireLocal() : hnh_online::CodeLocal::LirePetit(profil_, kTaille), gardees_);
        proposer_ = !profil_.empty() && !connu_;
        f_.t_.SetPersoFile(dossier + "hnh_personnage_depart.txt");
    }
    // A chaque image pendant une partie, et une fois a sa fin.
    void Suivre(bool dedans, bool enMission, std::uint32_t now) {
        const bool actif = dedans && !coupe_, mission = actif && enMission;
        if (actif != actif_ || mission != mission_) {
            const bool entre = actif && !actif_;
            actif_ = actif;
            mission_ = mission;
            f_.t_.CreateurEnLigne(actif, mission);
            if (entre) f_.t_.ChargerPersos(gardees_);
            if (!actif) {
                ouvrir_ = false;
                Oublier();
            }
        }
        if (!actif) return;
        if (f_.ouverte_ && (!vue_ || now - relueA_ >= kRelire)) {  // les vetements que le jeu a ici, en ce moment
            relueA_ = now;
            f_.t_.RelirePerso();
        }
        vue_ = f_.ouverte_;
        if (proposer_ && now - proposeA_ >= 600) {
            proposeA_ = now;
            if (f_.t_.CreateurPret() && DesChoix()) {
                proposer_ = false;
                ouvrir_ = true;
                dire_(false, false, Dit("F4  ·  Crée ton personnage pour la partie.", "F4  ·  Create your character for the session."));
            }
        }
        Journal(now);
    }
    bool AOuvrir() const { return ouvrir_ && actif_; }
    void Accuser() { ouvrir_ = false; }
    bool Actif() const { return actif_; }
    bool Tient() const { return f_.t_.LePerso().Tient(); }
    // Pour le suivi : 0 absente, 1 la page, 2 un personnage choisi, 3 un changement en route.
    unsigned Etat() const { return !actif_ ? 0u : f_.t_.LePerso().Travaille() ? 3u : f_.t_.LePerso().Choix().Vide() ? 1u : 2u; }

    bool Agir(const std::string& id) {
        int n = 0;
        const GestePerso g = LeGestePerso(id, false, n);
        if (!actif_ || g == GestePerso::Aucun || g == GestePerso::Etat) return false;
        Accuser();
        const int rang = f_.t_.HerosPerso();
        if (rang < 0) return Attendre();
        FichePerso f = f_.t_.LePerso().Choix();
        switch (g) {
        case GestePerso::Garder: return Garder(rang, f), true;
        case GestePerso::Remettre:
            if (!Garde(rang, f)) return false;
            f = gardees_[static_cast<std::size_t>(rang)];
            break;
        case GestePerso::Depart:
            if (!f_.t_.LePerso().Tient() && f.Vide()) dire_(true, false, Dit("C'est déjà ton apparence de départ.", "This is already your starting look."));
            else f_.t_.RendrePerso(), Prevenir();
            lots_.clear();
            return true;
        case GestePerso::Laver:
            if (f_.t_.LaverPerso()) dire_(true, false, Dit("C'est propre.", "All clean."));
            else if (!Prevenir()) dire_(false, true, Dit("Le jeu ne veut pas le laver maintenant.", "The game will not wash them now."));
            f.proprete = -1;
            f_.t_.ChoisirPerso(std::move(f));
            return true;
        case GestePerso::James:
            if (rang) return false;
            LAllure(f);
            break;
        case GestePerso::Hasard: AuHasard(f); break;
        default: return false;
        }
        lots_.clear();
        f_.t_.ChoisirPerso(std::move(f));
        Prevenir();
        return true;
    }
    bool Regler(const std::string& id, double v) {
        int n = 0;
        const GestePerso g = LeGestePerso(id, true, n);
        if (!actif_ || g == GestePerso::Aucun || !std::isfinite(v) || v < 0 || v > 4096 || v != std::floor(v)) return false;
        const int rang = f_.t_.HerosPerso();
        if (rang < 0) return Attendre();
        const auto i = static_cast<std::size_t>(v);
        const int entier = static_cast<int>(v);
        FichePerso f = f_.t_.LePerso().Choix();
        std::uint32_t code = 0;
        switch (g) {
        case GestePerso::Lot: {
            const auto r = rangees_.find(n ? n : kModele);
            if (r == rangees_.end() || r->second.lots < 2 || i >= r->second.lots) return false;
            lots_[n ? n : kModele] = i + 1;
            r->second.lue = false;
            Accuser();
            return true;
        }
        case GestePerso::Trait:
            if (!Code(n, i, code)) return false;
            f.traits[static_cast<std::size_t>(n)] = code;
            for (const std::uint32_t part : PartiesDuTrait(n)) f.Oter(part);  // le dernier clic compte : une piece precise ne le cache pas
            break;
        case GestePerso::Carrure:
            if (!Code(kCarrure, i, code)) return false;
            f.carrure = code;
            break;
        case GestePerso::Partie:
            if (!Code(kPartie, i, code)) return false;
            partie_ = code;
            lots_.erase(kModele);
            Accuser();
            return true;
        case GestePerso::Modele:
            if (!Code(kModele, i, code) || !PartiePermise(partie_)) return false;
            f.Oter(partie_);
            if (code && f.pieces.size() >= FichePerso::kPieces) {
                dire_(false, true, Dit("Huit pièces précises au plus : remets-en d'abord une sur « Origine ».", "Eight exact pieces at most: first set one back to \"Original\"."));
                return true;
            }
            if (code) f.pieces.push_back({code == kRienIci ? 0u : code, 0u, partie_, 0u});
            break;
        case GestePerso::Variante: {
            if (!Code(kVariante, i, code)) return false;
            const auto p = std::find_if(f.pieces.begin(), f.pieces.end(), [&](const Look::Piece& x) { return x.part == partie_ && x.item; });
            if (p == f.pieces.end()) return false;
            p->state = code;
            break;
        }
        case GestePerso::Demarche:
            if (entier >= kDemarches) return false;
            f.demarche = entier;
            break;
        case GestePerso::Humeur:
            if (entier >= kHumeurs) return false;
            f.humeur = entier;
            break;
        case GestePerso::Proprete:
            if (entier > kSaletes) return false;
            f.proprete = entier - 1;
            break;
        default: return false;
        }
        Accuser();
        f_.t_.ChoisirPerso(std::move(f));
        Prevenir();
        return true;
    }

    std::string Page() {
        if (!actif_) return {};
        std::string s = F::Ligne({"C", "createur", "joueur", Dit("Mon personnage", "My character"), Dit("Ton apparence dans la partie. Un choix se voit tout de suite.", "Your look in the session. A choice shows right away.")});
        const Personnage& p = f_.t_.LePerso();
        const auto o = f_.t_.ObstaclePerso();
        const int rang = f_.t_.HerosPerso();
        const std::string phrase = Personnage::Phrase(o);
        s += Section(rang == 1 ? "Lucia" : rang == 0 ? "Jason" : Dit("Ton personnage", "Your character"));
        s += Rangee("online.perso.etat", "i", Court(o, p), Dit("En ce moment", "Right now"),
                    !phrase.empty() ? phrase
                    : p.Arrete() && Garde(rang, p.Choix()) ? Dit("Le jeu s'est arrêté pendant un changement de tenue. Ton personnage gardé attend : clique sur « Remettre ».", "The game stopped during an outfit change. Your kept character is waiting: click \"Wear\".")
                    : p.Laisse() ? Dit("Le jeu remet sa tenue. Choisis une ligne pour remettre la tienne.", "The game puts its own outfit back. Pick a line to put yours on again.")
                                                          : Dit("Choisis dans les listes : le changement se voit tout de suite sur ton personnage.", "Pick from the lists: the change shows right away on your character."));
        if (rang < 0) return s;
        if (rang != rang_ || en_ != anglais) {
            Oublier();
            rang_ = rang;
            en_ = anglais;
        }
        const FichePerso& f = p.Choix();
        s += Rangee("online.perso.enregistrer", "b", Dit("Garder", "Keep"), Dit("Garder ce personnage", "Keep this character"),
                    connu_ && f == gardees_[static_cast<std::size_t>(rang)] ? Dit("Déjà gardé sur ce PC : il revient à chaque partie.", "Already kept on this PC: it comes back in every session.")
                                                                           : Dit("Enregistré sur ce PC : il revient tout seul à ta prochaine partie.", "Saved on this PC: it comes back by itself in your next session."));
        if (Garde(rang, f)) s += Rangee("online.perso.garde", "b", Dit("Remettre", "Wear"), Dit("Ton personnage gardé", "Your kept character"), Dit("Celui que tu as gardé sur ce PC, tel quel.", "The one you kept on this PC, as it is."));
        s += Rangee("online.perso.retablir", "b", Dit("Reprendre", "Restore"), Dit("Reprendre l'apparence de départ", "Restore the starting look"),
                    Dit("Celle que tu avais en entrant dans la partie. Ce que tu as gardé reste gardé.", "The one you had when you joined. What you kept stays kept."));
        if (!rang) s += Rangee("online.perso.james", "b", Dit("Mettre", "Wear"), Dit("L'allure de James Lee", "The James Lee look"), Dit("Cheveux, teinte, haut, pantalon, collier et chaussures.", "Hair, tint, top, trousers, necklace and shoes."));
        s += Rangee("online.perso.hasard", "b", Dit("Au hasard", "Random"), Dit("Une tenue au hasard", "A random outfit"), Dit("Coiffure, tenue et accessoires. Le visage et la silhouette ne changent pas.", "Hair, outfit and accessories. Face and body stay the same."));
        struct Trait { int indice, section; const char *fr, *en; };
        static constexpr Trait traits[] = {
            {8, 0, "Visage", "Face"}, {2, 0, "Coiffure", "Hair"}, {12, 0, "Couleur des cheveux", "Hair colour"}, {5, 0, "Sourcils", "Brows"}, {6, 0, "Couleur des sourcils", "Brow colour"},
            {1, 1, "Corpulence", "Build"}, {3, 1, "Musculature", "Muscles"},
            {9, 2, "Haut", "Top"}, {10, 2, "Pantalon", "Pants"}, {11, 2, "Chaussures", "Shoes"}, {21, 2, "Chaussettes", "Socks"},
            {13, 3, "Chapeau", "Hat"}, {7, 3, "Lunettes", "Glasses"}, {19, 3, "Écharpe", "Scarf"}, {18, 3, "Gants", "Gloves"}, {20, 3, "Ceinture", "Belt"},
            {4, 4, "Collier", "Necklace"}, {14, 4, "Montre", "Watch"}, {15, 4, "Bracelet", "Bracelet"}, {16, 4, "Bague", "Ring"}, {17, 4, "Boucles d'oreilles", "Earrings"}};
        const char* const sections[] = {Dit("Visage et coiffure", "Face and hair"), Dit("Silhouette et allure", "Body and manner"), Dit("Tenue", "Outfit"), Dit("Accessoires", "Accessories"), Dit("Bijoux", "Jewellery")};
        bool desChoix = false;
        for (int k = 0; k < static_cast<int>(std::size(sections)); ++k) {
            std::string un;
            if (k == 1) un += Liste(kCarrure, "carrure", &f_.t_.CarruresPerso(), f.carrure, Dit("Carrure", "Frame"), Dit("Le corps lui-même. Corpulence et musculature se règlent par-dessus.", "The body itself. Build and muscles are set on top."));
            for (const Trait& t : traits)
                if (t.section == k) un += Liste(t.indice, "trait." + std::to_string(t.indice), f_.t_.ChoixPrets(t.indice), f.traits[static_cast<std::size_t>(t.indice)], Dit(t.fr, t.en), {});
            desChoix = desChoix || !un.empty();
            if (k == 1) un += Manieres(f);
            if (!un.empty()) s += Section(sections[k]) + un;
        }
        if (!desChoix) s += Rangee("online.perso.etat", "i", Dit("Chargement", "Loading"), Dit("Garde-robe", "Wardrobe"), Dit("Les choix apparaissent dès que le jeu les a chargés.", "Choices appear as soon as the game has loaded them."));
        else s += PieceParPiece(f);
        return s;
    }

private:
    static constexpr std::size_t kTaille = 1024;            // du profil sur le disque
    static constexpr std::uint32_t kRelire = 20000;         // la fenetre reste ouverte : la garde-robe d'ici, de temps en temps
    enum : int { kCarrure = 30, kPartie, kModele, kVariante };  // apres les traits
    struct UneListe {
        std::string texte, avant, id, nom, aide, choses;  // la rangee entiere ; ses morceaux, pour n'en changer que le rang
        std::vector<std::uint32_t> codes;                 // le code de chaque rang montre
        std::uint64_t revision = 0;
        std::uint32_t choix = 0, pour = 0;
        std::size_t taille = 0, lots = 0, lot = 0;
        bool lue = false;
    };

    static std::string Section(const char* nom) { return F::Ligne({"S", nom, "0"}); }
    static std::string Rangee(const std::string& id, const char* genre, const std::string& valeur, const std::string& nom, const std::string& aide) {
        return F::Ligne({"O", id, genre, genre[0] == 'i' ? "u" : "ue", valeur, "0", "0", "0", "0", "", "", nom, aide});
    }
    static std::string EnTete(const std::string& id, std::size_t rang, std::size_t combien, const std::string& nom, const std::string& aide) {
        return F::Ligne({"O", id, "c", "ue", std::to_string(rang), "0", std::to_string(combien - 1), "1", "0", "", "", nom, aide});
    }
    static std::string Choses(const std::string& id, const std::vector<std::string>& choix) {
        std::vector<std::string> l{"L", id};
        for (const std::string& c : choix) l.push_back(hnh_online::lignes::Montrable(c, 64));
        return F::Ligne(l);
    }
    static std::string Choix(const std::string& id, std::size_t rang, const std::vector<std::string>& choix, const std::string& nom, const std::string& aide) {
        return EnTete(id, rang, choix.size(), nom, aide) + Choses(id, choix);
    }
    static std::string Court(Personnage::Obstacle o, const Personnage& p) {
        using O = Personnage::Obstacle;
        switch (o) {
        case O::Rien: return p.Travaille() ? Dit("Ça change…", "Changing…") : p.Laisse() ? Dit("Tenue du jeu", "Game outfit") : Dit("Prêt", "Ready");
        case O::Mission: return Dit("En mission", "In a mission");
        case O::Voiture: return Dit("En voiture", "In a vehicle");
        case O::Mort: return Dit("À terre", "Down");
        case O::AutreHeros: return Dit("Autre personnage", "Other character");
        default: return Dit("Chargement", "Loading");
        }
    }
    // Un clic pendant que rien ne peut changer : la raison, et quoi faire. Le choix est garde.
    bool Prevenir() {
        const std::string s = Personnage::Phrase(f_.t_.ObstaclePerso());
        if (!s.empty()) dire_(false, false, s);
        return !s.empty();
    }
    bool Attendre() {
        Prevenir();
        return true;
    }
    void Oublier() {
        rangees_.clear();
        lots_.clear();
        partie_ = 0;
        rang_ = -1;
    }
    // Un personnage garde sur ce PC, autre que celui qu'il porte.
    bool Garde(int rang, const FichePerso& f) const { return connu_ && rang >= 0 && !gardees_[static_cast<std::size_t>(rang)].Vide() && !(f == gardees_[static_cast<std::size_t>(rang)]); }
    bool DesChoix() {
        for (int g = 1; g < CatalogueSession::kChamps; ++g)
            if (const auto* l = f_.t_.ChoixPrets(g); l && l->size() > 1) return true;
        return false;
    }
    bool Code(int cle, std::size_t rang, std::uint32_t& code) const {
        const auto r = rangees_.find(cle);
        if (r == rangees_.end() || rang >= r->second.codes.size()) return false;
        code = r->second.codes[rang];
        return true;
    }
    // Une liste et son texte, refaits seulement quand quelque chose change : la fenetre ouverte redemande toute la page quatre a dix fois par seconde. Pas encore
    // relue par le menu : la rangee d'avant reste, elle ne clignote pas. `pour` : de quoi depend la liste.
    std::string Liste(int cle, const std::string& nomCourt, const CatalogueSession::Ligne* liste, std::uint32_t choix, const std::string& nom, std::string aide, std::uint32_t pour = 0) {
        UneListe& r = rangees_[cle];
        const std::size_t lot = lots_.count(cle) ? lots_[cle] : 0;
        const std::uint64_t revision = f_.t_.RevisionPerso();
        if (!liste) {
            if (r.pour != pour) return {};
            if (const auto k = std::find(r.codes.begin(), r.codes.end(), choix); r.choix != choix && k != r.codes.end()) {
                r.choix = choix;
                r.texte = r.avant + EnTete(r.id, static_cast<std::size_t>(k - r.codes.begin()), r.codes.size(), r.nom, r.aide) + r.choses;
            }
            return r.texte;
        }
        if (r.lue && r.revision == revision && r.choix == choix && r.pour == pour && r.taille == liste->size() && r.lot == lot) return r.texte;
        r = {};
        r.lue = true;
        r.revision = revision;
        r.choix = choix;
        r.pour = pour;
        r.taille = liste->size();
        r.lot = lot;
        if (liste->empty() || (liste->size() < 2 && cle != kPartie)) return {};
        const std::string id = std::string(kPerso) + nomCourt;
        std::vector<std::string> noms;
        std::size_t rang = 0;
        const auto ajouter = [&](std::uint32_t code, const std::string& texte) {
            if (code == choix) rang = r.codes.size();
            r.codes.push_back(code);
            noms.push_back(texte);
        };
        if (cle == kPartie) {
            for (const auto& [code, texte] : *liste) ajouter(code, texte);
        } else {
            LotCreateur l;
            l.Construire(*liste, choix, lot);
            r.lots = l.nombre;
            ajouter((*liste)[0].first, (*liste)[0].second);
            if (choix && !l.choix) ajouter(choix, Dit("Ton choix, pas chargé ici", "Your choice, not loaded here"));
            if (l.Epingler()) ajouter((*liste)[l.choix].first, (*liste)[l.choix].second);
            for (std::size_t i = l.debut; i < l.fin; ++i) ajouter((*liste)[i].first, (*liste)[i].second);
            if (l.nombre > 1) {
                std::vector<std::string> pages;
                for (std::size_t i = 0; i < l.nombre; ++i) {
                    const std::size_t a = 1 + i * l.kParPage;
                    pages.push_back(std::to_string(a) + " – " + std::to_string(std::min(liste->size() - 1, a + l.kParPage - 1)));
                }
                r.avant = Choix(std::string(kPerso) + "lot." + std::to_string(cle == kModele ? 0 : cle), l.numero, pages, nom + " · page",
                                Dit("Feuillette sans changer ta sélection.", "Browse without changing your selection."));
            }
            if (choix && !l.choix) aide = Dit("Le jeu n'a pas chargé ton choix ici. Il se mettra tout seul dès qu'il arrive.", "The game has not loaded your choice here. It will go on by itself when it comes.");
        }
        if (aide.empty()) aide = Dit("Clique pour ouvrir la liste, ou change avec les flèches : cela se voit tout de suite.", "Click to open the list, or change with the arrows: it shows right away.");
        r.id = id;
        r.nom = nom;
        r.aide = std::move(aide);
        r.choses = Choses(id, noms);
        r.texte = r.avant + EnTete(id, rang, r.codes.size(), nom, r.aide) + r.choses;
        return r.texte;
    }
    // La demarche, l'humeur, la proprete : les memes noms que dans le menu.
    std::string Manieres(const FichePerso& f) {
        std::string s;
        const auto une = [&](const char* ligne, const char* id, int valeur, int combien, const char* nom, const char* aide) {
            const auto* const x = f_.t_.Find(ligne);
            if (!x || !f_.t_.Usable(*x)) return;
            std::vector<std::string> noms = NomsDesChoix(ligne, x->options);
            if (static_cast<int>(noms.size()) != combien) return;
            s += Choix(std::string(kPerso) + id, static_cast<std::size_t>(std::clamp(valeur, 0, combien - 1)), noms, nom, aide);
        };
        une("body.walk", "demarche", f.demarche, kDemarches, Dit("Démarche", "Way of walking"), Dit("Sa façon de marcher.", "How they walk."));
        une("body.mood", "humeur", f.humeur, kHumeurs, Dit("Humeur", "Mood"), Dit("Son humeur se voit quand il marche et attend.", "Their mood shows when they walk and wait."));
        if (const auto* const x = f_.t_.Find("body.dirt"); x && f_.t_.Usable(*x))
            s += Choix(std::string(kPerso) + "proprete", static_cast<std::size_t>(std::clamp(f.proprete + 1, 0, kSaletes)),
                       {Dit("Comme maintenant", "As it is"), Dit("Propre", "Clean"), Dit("Un peu sale", "A little dirty"), Dit("Sale", "Dirty"), Dit("Très sale", "Very dirty")},
                       Dit("Propreté", "Cleanliness"), Dit("L'état de sa peau et de ses habits.", "How clean the skin and clothes are."));
        if (const auto* const x = f_.t_.Find("body.wash"); x && f_.t_.Usable(*x))
            s += Rangee("online.perso.laver", "b", Dit("Laver", "Wash"), Dit("Laver ton personnage", "Wash your character"), Dit("Plus de saleté, de sang ni d'eau.", "No more dirt, blood or water."));
        return s;
    }
    std::string PieceParPiece(const FichePerso& f) {
        const auto& parties = f_.t_.PartiesPerso();
        if (parties.empty()) return {};
        if (std::none_of(parties.begin(), parties.end(), [&](const auto& x) { return x.first == partie_; })) partie_ = parties.front().first;
        const std::string aide = Dit("Une partie précise : une robe, un masque, une barbe, des tatouages… Elle passe avant les listes du dessus.", "One exact part: a dress, a mask, a beard, tattoos… It goes over the lists above.");
        std::string s = Section(Dit("Pièce par pièce", "Piece by piece")) + Liste(kPartie, "partie", &parties, partie_, Dit("Partie", "Part"), aide, f_.t_.TheLook().Faits());
        const Look::Piece* const p = f.Piece(partie_);
        s += Liste(kModele, "modele", &f_.t_.ModelesPerso(partie_), !p ? 0u : p->item ? p->item : kRienIci, Dit("Modèle", "Model"), {}, partie_);
        if (p && p->item) s += Liste(kVariante, "variante", &f_.t_.VariantesPerso(p->item), p->state, Dit("Variante", "Variant"), {}, p->item);
        return s;
    }
    // Les pieces de James Lee que le jeu a ici, la meilleure d'abord (James::Sortes).
    void LAllure(FichePerso& f) {
        static constexpr std::pair<int, int> places[] = {{James::Coiffure, 2}, {James::Teinte, 12}, {James::Sourcils, 6}, {James::Haut, 9}, {James::Pantalon, 10}, {James::Collier, 4}, {James::Chaussures, 11}};
        for (const auto& [groupe, g] : places) {
            const auto* const l = f_.t_.ChoixPrets(g);
            if (!l) continue;
            for (const std::uint32_t h : James::Sortes()[static_cast<std::size_t>(groupe)].voulus)
                if (std::any_of(l->begin(), l->end(), [&](const auto& x) { return x.first == h; })) {
                    Prendre(f, g, h);
                    break;
                }
        }
    }
    void AuHasard(FichePerso& f) {
        static constexpr std::pair<int, std::uint32_t> places[] = {{2, 100}, {12, 100}, {9, 100}, {10, 100}, {11, 100}, {13, 25}, {7, 35}, {4, 30}, {14, 35}};  // sur cent
        for (const auto& [g, chance] : places) {
            const auto* const l = f_.t_.ChoixPrets(g);
            if (!l || l->size() < 2) continue;
            const bool oui = Tirer() % 100 < chance;
            Prendre(f, g, oui ? (*l)[1 + Tirer() % (l->size() - 1)].first : 0u);
        }
    }
    static void Prendre(FichePerso& f, int g, std::uint32_t code) {
        f.traits[static_cast<std::size_t>(g)] = code;
        for (const std::uint32_t part : PartiesDuTrait(g)) f.Oter(part);
    }
    std::uint32_t Tirer() {
        chance_ = (chance_ ^ f_.t_.Context().nowMs) * 1664525u + 1013904223u;
        return chance_ >> 8;
    }
    void Garder(int rang, const FichePerso& f) {
        FichesPerso neuves = gardees_;
        neuves[static_cast<std::size_t>(rang)] = f;
        const std::string texte = EcrirePersos(neuves);
        if (!(profil_.empty() ? EcrireLocal(texte) : hnh_online::CodeLocal::Garder(profil_, texte))) {
            dire_(false, true, Dit("Impossible d'enregistrer ce personnage. Celui d'avant est conservé.", "Could not save this character. The previous one is safe."));
            return;
        }
        gardees_ = std::move(neuves);
        connu_ = true;
        proposer_ = false;
        dire_(true, false, Dit("Personnage gardé sur ce PC : il revient à ta prochaine partie.", "Character kept on this PC: it comes back in your next session."));
    }
    std::string LireLocal() const {
        std::FILE* f = std::fopen(local_.c_str(), "rb");
        if (!f) return {};
        std::string t(kTaille + 1, '\0');
        t.resize(std::fread(t.data(), 1, t.size(), f));
        std::fclose(f);
        return t.size() > kTaille ? std::string() : t;
    }
    bool EcrireLocal(const std::string& t) const {
        const std::string neuf = local_ + ".neuf";
        std::FILE* f = local_.empty() || t.size() > kTaille ? nullptr : std::fopen(neuf.c_str(), "wb");
        if (!f) return false;
        const bool ecrit = std::fwrite(t.data(), 1, t.size(), f) == t.size(), ferme = std::fclose(f) == 0;
        if (ecrit && ferme) {
            std::remove(local_.c_str());
            if (!std::rename(neuf.c_str(), local_.c_str())) return true;
        }
        std::remove(neuf.c_str());
        return false;
    }
    // Une ligne toutes les dix secondes, quand il y a quelque chose a dire : des nombres, pour les dix secondes d'avant.
    void Journal(std::uint32_t now) {
        const Personnage& p = f_.t_.LePerso();
        if (now - noteA_ < 10000) return;
        noteA_ = now;
        const std::uint32_t demandes = p.Demandes() - demandes_, refus = p.Refus() - refus_;
        if (!demandes && !refus && !p.Travaille()) return;
        demandes_ += demandes;
        refus_ += refus;
        hnh_online::Noter("hnh_personnage1170 demandes=%u refus=%u travaille=%u empeche=%u tient=%u", demandes, refus, p.Travaille() ? 1u : 0u, static_cast<unsigned>(f_.t_.ObstaclePerso()), p.Tient() ? 1u : 0u);
    }

    F& f_;
    Dire dire_;
    FichesPerso gardees_{};  // ce que le disque garde
    std::wstring profil_;
    std::string local_;
    bool coupe_ = false, connu_ = false, proposer_ = false, ouvrir_ = false, actif_ = false, mission_ = false, vue_ = false, en_ = false;
    int rang_ = -1;
    std::map<int, UneListe> rangees_;
    std::map<int, std::size_t> lots_;  // la page demandee d'une longue liste, a partir de 1
    std::uint32_t partie_ = 0, relueA_ = 0, proposeA_ = 0, noteA_ = 0, demandes_ = 0, refus_ = 0, chance_ = 0x9E3779B9u;
};

}  // namespace trainer::hnh
