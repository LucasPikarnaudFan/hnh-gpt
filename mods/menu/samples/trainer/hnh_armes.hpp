// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : « Mes armes », l'inventaire a la GTA V. Le jeu limite ce qu'un personnage porte : 2 armes longues, 2 de poing, 1 de corps a corps
// (lu dans le programme ; 29 dec. 2026 : 84 armes donnees d'un coup, 31 dans le sac cinq secondes apres). « Toutes les armes » agrandit son
// sac (hnh_sac.h) et les y met toutes, deux par image, puis compte celles qui y sont vraiment. Sans cette piece du noyau, ou pour celles que
// le jeu ne prend pas : le menu tient la liste complete, rangee en cases comme la roue de GTA V, et demande au jeu l'arme choisie au
// moment ou il la faut : plusieurs grosses armes dans la meme case, une seule se voit sur le personnage.
//
// Changer d'arme : la donner si le jeu ne l'a pas, la prendre en main. Le jeu n'a plus de place ? Alors, et alors seulement, une arme
// de la meme place est retiree par son numero, et reviendra quand on la choisira. La liste et les munitions sont ecrites dans le
// fichier AVANT tout retrait : une panne, une mort ou un chargement au milieu n'y perd rien. Les autres armes portees restent dans le
// sac, cachees sur le corps.
//
// Lu dans le programme du jeu, jamais essaye en jeu : le retrait par numero, et cacher un emplacement. Chaque etape se lit donc dans
// shvi.log, « armes : », avec ce que le jeu a repondu et en combien de temps. Eteint : aucun appel au jeu.
#pragma once
#include "hnh_objets.hpp"

#include <algorithm>
#include <array>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <deque>
#include <functional>
#include <map>
#include <set>
#include <string>
#include <utility>
#include <vector>

namespace trainer::hnh {

namespace armes {

inline constexpr std::uint32_t kRaison = 0xE4DF46D5u;  // joaat("default"), la raison que mettent les scripts
enum Numero : int { kCorps, kPistolets, kMitraillettes, kFusils, kPompe, kPrecision, kLourdes, kLancer, kAutres, kCases };
inline constexpr int kRoue = kAutres;  // celles de la roue ; « Autres » ne se montre que s'il y a quelque chose dedans
struct Mots2 { const char* fr; const char* en; };
inline constexpr Mots2 kNoms[kCases] = {{"Corps à corps", "Melee"}, {"Pistolets", "Handguns"}, {"Mitraillettes", "Submachine guns"}, {"Fusils", "Rifles"}, {"Fusils à pompe", "Shotguns"},
                                        {"Précision", "Sniper rifles"}, {"Lourdes", "Heavy"}, {"À lancer", "Thrown"}, {"Autres", "Other"}};

// Le catalogue est range par sorte : la premiere arme de chacune ouvre sa case. Puis celles que GTA V range ailleurs.
struct Debut { std::uint32_t cle; int laCase; };
inline constexpr Debut kDebuts[] = {{0x5875B5DCu, kPistolets}, {0x9B877501u, kMitraillettes}, {0x298D4E30u, kFusils}, {0xF238661Cu, kPompe},
                                    {0x13A8DC79u, kPrecision}, {0xD1882243u, kLourdes},       {0xC24E18BFu, kLancer}, {0x29E48687u, kCorps}};
inline constexpr Debut kAPart[] = {{0xF591E1D5u, kPistolets}, {0xCECD88ABu, kPistolets}, {0xD39BACD9u, kCorps}, {0xEBA4BBDEu, kCorps}};

struct Arme { const Entree* e = nullptr; int laCase = kAutres; };
inline const std::vector<Arme>& Toutes() {  // par case, dans l'ordre du catalogue
    static const std::vector<Arme> l = [] {
        std::vector<Arme> v;
        int ici = kAutres;
        for (const Entree& e : kCatalogue) {
            if (e.voie != Voie::kArme) continue;
            for (const Debut& d : kDebuts) if (d.cle == e.cle) ici = d.laCase;
            int c = e.rang == Rang::kArmes ? ici : -1;  // jumelles, appareil photo, detecteur : pas des armes
            for (const Debut& d : kAPart) if (d.cle == e.cle) c = d.laCase;
            if (c >= 0) v.push_back({&e, c});
        }
        std::stable_sort(v.begin(), v.end(), [](const Arme& a, const Arme& b) { return a.laCase < b.laCase; });
        return v;
    }();
    return l;
}
inline const Arme* Cherche(std::uint32_t cle) {
    for (const Arme& a : Toutes()) if (a.e->cle == cle) return &a;
    return nullptr;
}
// Ce que le jeu compte ensemble, a peu pres : une place par sorte legere, une pour toutes les grosses.
inline int Place(int laCase) { return laCase == kCorps ? 0 : laCase == kPistolets ? 1 : laCase == kLancer ? 2 : 3; }

// Les touches que rien d'autre n'utilise (reglages d'usine du launcher et du menu), les memes sur un clavier français et anglais.
struct Touche { int vk; const char* fr; const char* en; };
inline constexpr Touche kTouches[] = {{0, "Aucune", "None"}, {0x54, "T", "T"}, {0x59, "Y", "Y"}, {0x42, "B", "B"}, {0x50, "P", "P"}, {0x4D, "M", "M"},
                                      {0x21, "Page précédente", "Page Up"}, {0x22, "Page suivante", "Page Down"}, {0x24, "Début", "Home"}, {0x23, "Fin", "End"},
                                      {0x2D, "Inser", "Insert"}, {0x2E, "Suppr", "Delete"}};
inline int RangDeTouche(int vk) {
    for (int k = 0; k < static_cast<int>(std::size(kTouches)); ++k) if (kTouches[k].vk == vk) return k;
    return 0;
}

// Une mission prete un autre sac (C0000006 a C0000008), vide a la fin : ses armes sont les siennes.
inline bool SacDeMission(const Ref& ped) {
    std::int64_t v[6] = {};
    const std::int32_t n = shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_MONEY_POCKETS"), ped.lo, ped.hi, reinterpret_cast<std::uintptr_t>(v), 6);
    return n >= 1 && static_cast<std::uint32_t>(v[0]) - 0xC0000006u < 3u;
}

// Les deux heros de l'histoire, par leur nom : un seul geste les sert tous les deux (demande du joueur, 29 dec. 2026).
struct Heros { std::uint32_t qui; const char* nom; const char* fr; const char* en; };
inline constexpr Heros kHeros[] = {{0x072B3FF4u, "Jason", "Jason : dès que tu le joues.", "Jason: as soon as you play him."},    // « player_jason »
                                   {0xD058819Fu, "Lucia", "Lucia : dès que tu la joues.", "Lucia: as soon as you play her."}};  // « player_lucia »
inline const Heros& Lequel(std::uint32_t qui) { return kHeros[qui == kHeros[1].qui ? 1 : 0]; }
inline std::uint32_t AutreQue(std::uint32_t qui) { return qui == kHeros[0].qui ? kHeros[1].qui : qui == kHeros[1].qui ? kHeros[0].qui : 0; }  // 0 : aucun des deux
inline const char* PlusTard(std::uint32_t qui) { return Dit(Lequel(qui).fr, Lequel(qui).en); }
inline std::vector<std::string> PourQui() { return {Dit("Jason et Lucia", "Jason and Lucia"), Dit("Celui que je joue", "The one I play")}; }
// « Au maximum », note pour un heros qu'on ne joue pas : plus que tout ce que le jeu accepte, donc jamais un nombre qu'il a rendu.
inline constexpr std::int32_t kPlein = 99999, kDemande = 9999;

}  // namespace armes

class Arsenal {
public:
    enum Geste : int { kSuivante, kPrecedente, kCaseSuivante, kGestes };
    struct Monde {
        Ref ped{};
        std::uint32_t qui = 0, now = 0;  // le heros, et l'heure
        bool pret = false;               // ni chargement, ni scene, ni mort, ni arrete, ni sac prete par une mission
        bool vehicule = false;
    };
    struct Possedee { std::uint32_t cle = 0; bool origine = false, donnee = false; };  // origine : a lui, achetee ou trouvee ; donnee : le menu la lui a donnee
    struct Perso {
        int laCase = armes::kPistolets;
        std::array<std::uint32_t, armes::kCases> choisie{};
        std::vector<Possedee> armes;                  // dans l'ordre des cases
        std::map<std::uint32_t, std::int32_t> balles;  // par sorte, les dernieres vues
        std::uint32_t voulue = 0;                      // choisie, pas encore en main
    };
    // Le temps de choisir (dix appuis font une seule demande), d'attendre une arme donnee, retiree, prise en main ; et une seconde apres un
    // chargement, une scene ou une mort.
    static constexpr std::uint32_t kChoisir = 120, kArrivee = 3000, kDepart = 1500, kEnMain = 1200, kRedemander = 250, kCalme = 1000;
    static constexpr std::uint32_t kRegarder = 300, kEcrire = 2000;
    static constexpr int kParImage = 2, kLectures = 12, kPassages = 2;  // toutes les armes : envoyees et relues par image ; celles qui manquent se redemandent une fois
    static constexpr int kEmplacements = 18, kMains = 2, kRetraits = 2;

    std::function<void(const std::string&)> dire, noter;  // au joueur ; au journal
    std::function<bool(const char*)> existe;
    std::function<void()> donner;  // sans l'inventaire : toutes les armes, a celui qu'on joue

    bool Actif() const { return actif_; }
    bool EnCours() const { return etape_ != Etape::Repos || ARendre() || !versees_.empty() || !rendues_.empty(); }
    bool EnAttente() const {  // meme pour un autre heros
        return etape_ != Etape::Repos || !taches_.empty() || promis_ || std::any_of(persos_.begin(), persos_.end(), [](const auto& x) { return Notees(x.second); });
    }
    bool Sale() const { return change_; }
    bool TakeDirty() { const bool d = change_ || langue_ != anglais; change_ = false; langue_ = anglais; return d; }
    const std::array<int, kGestes>& Touches() const { return touches_; }
    bool Chiffres() const { return chiffres_; }
    void Touche(Geste g, int vk) {  // une touche ne sert qu'a une chose : elle quitte l'autre
        for (int& t : touches_) if (t == vk) t = 0;
        touches_[static_cast<std::size_t>(g)] = vk;
        sale_ = true;
    }
    void Chiffres(bool on) { chiffres_ = on; sale_ = true; }
    // Pour qui : les deux heros, ou celui qu'il joue. LAutre : 0 quand il n'y a que lui, ou quand le jeu ne dit pas lequel des deux il joue.
    int Pour() const { return pour_; }
    void Pour(int k) { pour_ = k ? 1 : 0; sale_ = true; }
    std::uint32_t LAutre(std::uint32_t qui) const { return pour_ ? 0 : armes::AutreQue(qui); }

    // --------------------------------------------------------------- la page
    int Montree() const { return montree_; }
    void Montrer(int laCase) { montree_ = std::clamp(laCase, 0, armes::kCases - 1); change_ = true; }
    std::vector<std::string> LesCases() const {
        std::vector<std::string> l;
        for (int c = 0; c < armes::kCases; ++c)
            if (const std::size_t n = Celles(c).size(); c < armes::kRoue || n) l.push_back(std::string(NomDeCase(c)) + " (" + std::to_string(n) + ")");
        return l;
    }
    std::vector<std::string> LesArmes() const {
        std::vector<std::string> l;
        const Perso* p = Ici();
        for (const std::uint32_t cle : Celles(montree_))
            l.push_back(Nom(cle) + (p && p->choisie[static_cast<std::size_t>(montree_)] == cle ? Dit(" (choisie)", " (selected)") : ""));
        if (l.empty()) l.emplace_back(Dit("(rien dans cette case)", "(nothing in this slot)"));
        return l;
    }
    std::vector<std::uint32_t> Cles() const { return Celles(montree_); }  // la meme liste, par code
    int RangChoisi() const {
        const auto l = Celles(montree_);
        const Perso* p = Ici();
        const auto it = p ? std::find(l.begin(), l.end(), p->choisie[static_cast<std::size_t>(montree_)]) : l.end();
        return it == l.end() ? 0 : static_cast<int>(it - l.begin());
    }

    // --------------------------------------------------------------- allumer, eteindre
    void Allumer(const Monde& m) {
        m_ = m;
        if (actif_) return;
        actif_ = sale_ = change_ = true;
        aLire_ = 0;
        montre_.fill(-1);
        calmeA_ = m.now - kCalme;
        suiteA_ = m.now;
        taches_.clear();  // tout est dans la liste, et vient quand on le choisit
        if (Perso* p = promis_ ? Lu(promis_) : nullptr) ToutDans(*p, -1);  // les armes promises a l'autre heros aussi
        promis_ = 0;
        noter("inventaire a la GTA allume");
        dire(Dit("Inventaire à la GTA allumé : je regarde ce que tu portes…", "GTA-style inventory on: looking at what you carry…"));
        neuf_ = !Ici();
    }
    // Tout redevient visible, et les armes d'avant qui ne sont plus dans le sac y reviennent. La liste reste dans le fichier.
    void Eteindre(const Monde& m) {
        m_ = m;
        if (!actif_) return;
        Decouvrir();
        std::vector<std::uint32_t> reviennent;
        if (Perso* p = Ici()) {
            const bool la = Valid(m.ped);  // sinon tout sera verifie a son retour
            if (la) Remontrer();
            p->voulue = 0;
            for (const Possedee& a : p->armes) if (a.origine && !(la && Porte(a.cle))) reviennent.push_back(a.cle);
            for (const std::uint32_t cle : retirees_) if (!(la && Porte(cle)) && std::find(reviennent.begin(), reviennent.end(), cle) == reviennent.end()) reviennent.push_back(cle);
        }
        actif_ = false;
        redites_ = 0;
        etape_ = Etape::Repos;
        versees_.clear();
        rendues_.clear();
        retirees_.clear();
        taches_.clear();
        for (const std::uint32_t cle : reviennent) taches_.push_back({cle, false, true, m.qui});
        for (const auto& [qui, p] : persos_)  // l'autre heros : les siennes, verifiees et remises quand il revient
            if (qui != m.qui)
                for (const Possedee& a : p.armes) if (a.origine) taches_.push_back({a.cle, false, true, qui});
        change_ = true;
        Ecrire();
        noter("inventaire a la GTA eteint, " + std::to_string(reviennent.size()) + " armes d'avant a remettre");
        dire(reviennent.empty() ? Dit("Inventaire à la GTA coupé : tes armes sont de nouveau celles du jeu.", "GTA-style inventory off: your weapons are the game's again.")
                                : Dit("Inventaire à la GTA coupé : je te remets tes armes d'avant…", "GTA-style inventory off: putting your earlier weapons back…"));
    }

    // --------------------------------------------------------------- ce que le joueur demande
    // Une arme de la liste, par son code ; ajoutee si elle n'y est pas.
    void Vouloir(std::uint32_t cle) {
        const armes::Arme* a = armes::Cherche(cle);
        Perso* p = Ici();
        if (!a || !p) return;
        Ajouter(*p, cle, false);
        p->choisie[static_cast<std::size_t>(a->laCase)] = cle;
        p->laCase = montree_ = a->laCase;
        p->voulue = cle;
        vouluA_ = m_.now;
        sale_ = change_ = true;
        dire(Fiche(cle));
    }
    void Prendre(int rang) {  // celle de la page
        const auto l = Celles(montree_);
        if (l.empty()) return dire(Dit("Il n'y a rien dans cette case : « Tout ajouter à cette case » la remplit.", "This slot is empty. \"Add every weapon of this slot\" fills it."));
        Vouloir(l[static_cast<std::size_t>(std::clamp(rang, 0, static_cast<int>(l.size()) - 1))]);
    }
    void Voisine(int sens) {
        Perso* p = Ici();
        if (!p) return;
        Suivre(*p);
        const auto l = Celles(p->laCase);
        if (l.empty()) return CaseVoisine();
        const auto it = std::find(l.begin(), l.end(), p->choisie[static_cast<std::size_t>(p->laCase)]);
        const int ici = it == l.end() ? (sens > 0 ? -1 : 0) : static_cast<int>(it - l.begin());
        Vouloir(Bonne(l, ici + sens, sens));
    }
    void CaseVoisine() {
        Perso* p = Ici();
        if (!p) return;
        Suivre(*p);
        for (int k = 1; k <= armes::kCases; ++k)
            if (const int c = (p->laCase + k) % armes::kCases; !Celles(c).empty()) return LaCase(c);
        dire(Dit("Tu n'as pas encore d'arme : « Tout ajouter à cette case » dans la page Armes.", "You have no weapon yet: \"Add every weapon of this slot\" on the Weapons page."));
    }
    // Une case par son chiffre : son arme choisie ; deja la, la suivante de la case.
    void Chiffre(int laCase) {
        Perso* p = Ici();
        if (!p || laCase < 0 || laCase >= armes::kRoue) return;
        Suivre(*p);
        if (Celles(laCase).empty()) return dire(std::string(NomDeCase(laCase)) + Dit(" : rien dans cette case.", ": this slot is empty."));
        if (p->laCase == laCase && (p->voulue || EnMain(0) == p->choisie[static_cast<std::size_t>(laCase)])) return Voisine(1);
        LaCase(laCase);
    }
    void Ranger() {
        if (Perso* p = Ici()) p->voulue = 0;
        tache_.prendre = false;  // une arme en route reste dans le sac
        if (!La("_HIDE_PED_WEAPONS")) return dire(Dit("Le jeu n'a pas de quoi la ranger dans cette version.", "The game cannot put it away in this version."));
        A::_HIDE_PED_WEAPONS(m_.ped, 2, false);
        noter("ranger l'arme en main");
        dire(Dit("Arme rangée.", "Weapon put away."));
    }
    // Comment en sortir une : la ligne de la page, et la touche s'il en a garde une. Le 29 decembre, il a rempli sa liste et n'en a sorti aucune.
    std::string Comment() const {
        const armes::Touche& t = armes::kTouches[armes::RangDeTouche(touches_[kSuivante])];
        return std::string(Dit(" Pour en sortir une : page Armes, « Prendre »", " To draw one: Weapons page, \"Take\"")) +
               (t.vk ? std::string(Dit(" ; ou menu fermé, touche ", "; or, menu closed, key ")) + Dit(t.fr, t.en) : std::string()) + ".";
    }
    // « Toutes les armes » : dans son vrai inventaire, celui du jeu (demande du joueur, 29 dec. 2026). Meme celles deja dans la liste. L'autre
    // heros : la meme chose des qu'il est joue. Si le noyau ne sait pas agrandir le sac, la liste seulement, comme avant.
    void Tout() {
        Perso* p = Ici();
        const auto son = aNoter_.find(m_.qui);
        const bool dejaGrand = grand_, leSien = son == aNoter_.end() ? grand_ : son->second;  // agrandi avant ce clic, pour une arme du menu
        if (!p || !Agrandir()) return ToutAjouter(-1);
        const std::uint32_t autre = LAutre(m_.qui);
        Perso* q = autre ? Lu(autre) : nullptr;
        if (!avant_.count(m_.qui)) NoterAvant(*p, Dedans(), leSien);  // un second clic garde le premier « avant »
        aVider_.erase(m_.qui);
        ToutDans(*p, -1);
        rempli_.insert(m_.qui);
        if (q) {
            ToutDans(*q, -1);
            rempli_.insert(autre);
            aVider_.erase(autre);
            if (!avant_.count(autre)) aNoter_.emplace(autre, dejaGrand);  // son sac sera lu a son tour, avant le premier envoi
            NoterPlein(autre);
        }
        jamais_.clear();
        noter("toutes les armes, dans le sac du jeu : " + Code(m_.qui) + (q ? ", et " + Code(autre) + " a son tour" : std::string()));
        Verser(*p, true);
        Ecrire();
        change_ = true;
        dire(std::string(armes::Lequel(m_.qui).nom) + Dit(" : je mets toutes les armes dans ton inventaire…", ": putting every weapon in your inventory…"));
    }
    // Le sac redevient celui d'avant « Toutes les armes », puis les limites du jeu reviennent. La liste reste. L'autre heros : a son tour, et le sac
    // reste agrandi jusque-la. Coupe par une scene, une mort ou un chargement, cela reprend tout seul (`aVider_`, garde dans le fichier).
    void Revenir() {
        Perso* p = Ici();
        if (!p) return;
        if (!La("_REMOVE_WEAPON_FROM_PED_BY_GUID")) return dire(Dit("Le jeu n'a pas de quoi retirer une arme dans cette version.", "The game cannot take a weapon away in this version."));
        if (const auto it = aNoter_.find(m_.qui); it != aNoter_.end()) NoterAvant(*p, Dedans(), it->second);  // son tour venait d'arriver : rien ne lui a ete donne
        rempli_.erase(m_.qui);
        aVider_.insert(m_.qui);
        if (const std::uint32_t autre = LAutre(m_.qui)) {
            const bool jamaisVenu = aNoter_.erase(autre) != 0;
            const auto q = persos_.find(autre);
            const auto donnee = [](const Possedee& a) { return a.donnee && !a.origine; };
            rempli_.erase(autre);
            if (!jamaisVenu && q != persos_.end() && (avant_.count(autre) || std::any_of(q->second.armes.begin(), q->second.armes.end(), donnee))) aVider_.insert(autre);
        }
        butes_.clear();
        sale_ = change_ = true;
        Vider(*p);
    }

    // Rien ne part au jeu, ni pour celui qu'il joue ni pour l'autre : chaque arme viendra quand elle sera choisie.
    void ToutAjouter(int laCase) {  // -1 : toutes les cases
        Perso* p = Ici();
        if (!p) return;
        const std::uint32_t autre = LAutre(m_.qui);
        Perso* q = autre ? Lu(autre) : nullptr;
        const int n = ToutDans(*p, laCase), m = q ? ToutDans(*q, laCase) : 0;
        sale_ = change_ = true;
        std::string ou = laCase < 0 ? Dit("Mes armes", "My weapons") : NomDeCase(laCase);
        noter("ajoutees a « " + ou + " » : " + std::to_string(n) + (q ? ", et " + std::to_string(m) + " pour " + Code(autre) : std::string()));
        if (q) ou = (laCase < 0 ? std::string() : ou + ", ") + armes::PourQui()[0];
        if (!n && !m) return dire(ou + Dit(" : tu avais déjà tout.", ": you already had everything.") + Comment());
        if (q) {
            const auto chacun = std::count_if(armes::Toutes().begin(), armes::Toutes().end(), [laCase](const armes::Arme& a) { return laCase < 0 || a.laCase == laCase; });
            return dire(ou + Dit(" : ", ": ") + std::to_string(chacun) + Dit(" armes chacun.", " weapons each.") + Comment());
        }
        dire(ou + Dit(" : ", ": ") + std::to_string(n) + Dit(n > 1 ? " armes ajoutées." : " arme ajoutée.", n > 1 ? " weapons added." : " weapon added.") + Comment() +
             (pour_ ? "" : Dit(" Pour l'autre héros, recommence quand tu le joues.", " For the other hero, do it again while playing them.")));
    }
    // L'autre heros, « au maximum » : note dans sa liste, donne une fois quand il est joue (RendreBalles), jamais baisse. Rien ne part au jeu.
    void NoterPlein(std::uint32_t qui, const std::vector<std::uint32_t>& quoi) {
        Perso* p = Lu(qui);
        if (!p) return;
        for (const std::uint32_t sorte : quoi) p->balles[sorte] = armes::kPlein;
        sale_ = true;
        noter("munitions au maximum, notees pour " + Code(qui) + " : " + std::to_string(quoi.size()) + " sortes");
    }
    void NoterPlein(std::uint32_t qui) {
        std::vector<std::uint32_t> toutes;
        for (const Entree* s : sortes_) toutes.push_back(s->cle);
        NoterPlein(qui, toutes);
    }
    // Sans l'inventaire : toutes les armes pour l'autre heros, demandees au jeu des qu'il est joue et pret.
    void Promettre(std::uint32_t qui) {
        promis_ = qui;
        sale_ = true;
        noter("toutes les armes, promises a " + Code(qui));
    }
    // Les munitions des armes d'une case, au maximum du jeu.
    void Remplir(int laCase) {
        std::vector<std::uint32_t> faites;
        std::string lu;
        for (const std::uint32_t cle : Celles(laCase)) {
            const std::uint32_t sorte = Sorte(cle);
            if (!sorte || std::find(faites.begin(), faites.end(), sorte) != faites.end()) continue;
            faites.push_back(sorte);
            const std::int32_t avant = A::GET_PED_AMMO_BY_TYPE(m_.ped, sorte);
            A::SET_PED_AMMO_BY_TYPE(m_.ped, sorte, 9999, 0);
            lu += " " + Code(sorte) + " de " + std::to_string(avant) + " a " + std::to_string(A::GET_PED_AMMO_BY_TYPE(m_.ped, sorte));
        }
        noter("remplir les munitions :" + (lu.empty() ? std::string(" rien a remplir") : lu));
        const std::uint32_t autre = faites.empty() ? 0 : LAutre(m_.qui);
        if (autre) NoterPlein(autre, faites);
        dire(std::string(NomDeCase(laCase)) + (faites.empty() ? Dit(" : rien à remplir dans cette case.", ": nothing to fill in this slot.") : Dit(" : munitions au maximum du jeu.", ": ammo at the game's maximum.")) +
             (autre ? std::string(" ") + armes::PlusTard(autre) : std::string()));
    }

    // --------------------------------------------------------------- a chaque image, tant que c'est allume ou qu'un changement finit
    void Suite(const Monde& m) {
        const bool autre = !Same(m.ped, m_.ped) || m.qui != m_.qui || m.now - suiteA_ > 1500;  // sans personnage un moment : un chargement
        suiteA_ = m.now;
        if (autre && etape_ != Etape::Repos) Interrompre("le personnage a change");
        m_ = m;
        Decouvrir();
        if (autre || !m.pret) {
            if (!m.pret && etape_ != Etape::Repos) Interrompre("le jeu est occupe : chargement, scene, mort, arrestation ou sac de mission");
            calmeA_ = m.now;
            montre_.fill(-1);
            ratees_.clear();
            if (!versees_.empty()) noter("mise dans le sac arretee : elle reprend des que ce heros est pret");
            versees_.clear();  // `rempli_` la fait reprendre, apres une nouvelle lecture de son sac
            if (autre) jamais_.clear();  // un autre heros, ou une autre partie : le jeu dira peut-etre oui
            if (!rendues_.empty()) noter("retour a ses armes d'avant arrete : il reprend des que ce heros est pret");
            rendues_.clear();  // `aVider_` le fait reprendre
            aLire_ = 0;
            manquent_ = true;
        }
        if (!m.pret || !Valid(m.ped) || !m.qui || m.now - calmeA_ < kCalme) return;
        if (!actif_ && promis_ == m.qui) {
            promis_ = 0;
            sale_ = true;
            noter("les armes promises a " + Code(m.qui) + " : son tour est venu");
            if (donner) donner();
        }
        if (actif_ && !Ici()) {
            persos_[m.qui] = Perso{};
            neuf_ = true;
        }
        Perso* p = Ici();
        if (!p) return;
        if (actif_ && Releve(*p)) return;
        if (actif_ && etape_ == Etape::Repos) {
            if (relu_) {  // un sac vient d'etre lu : un chargement ou l'autre heros. Ce qui y manque encore y va.
                relu_ = false;
                if (const auto it = aNoter_.find(m_.qui); it != aNoter_.end()) NoterAvant(*p, relevees_, it->second);
                if (aVider_.count(m_.qui)) {
                    if (!butes_.count(m_.qui)) Vider(*p);
                } else if (rempli_.count(m_.qui)) {
                    if (versees_.empty() && Agrandir() && Manque(*p)) Verser(*p, false);
                } else if (!grand_ && elargis_.count(m_.qui)) {
                    Borner();  // vide pendant que l'autre ne l'etait pas encore
                }
            }
            if (EnVerser(*p) || EnRendre(*p)) return;
        }
        const bool toutes = actif_ && manquent_;
        if (toutes || Notees(*p)) {
            if (toutes) manquent_ = false;
            RendreBalles(*p, "au retour", !toutes);
            if (std::erase_if(p->balles, [](const auto& x) { return x.second >= armes::kPlein; })) sale_ = true;  // une fois : ensuite, ce qu'il a vraiment
        }
        Avancer(*p);
        if (actif_ && etape_ == Etape::Repos) Regarder(*p);
    }

    void Garder(std::uint32_t maintenant) {  // les reglages changes, meme eteint : rien du jeu
        m_.now = maintenant;
        if (sale_ && maintenant - ecritA_ >= kEcrire) Ecrire();
    }

    // --------------------------------------------------------------- le fichier
    // Rend vrai si l'inventaire y etait allume. Une ligne abimee ou inconnue est laissee de cote ; le fichier d'avant sert si le dernier manque.
    bool Ouvrir(std::string chemin) {
        chemin_ = std::move(chemin);
        std::FILE* f = std::fopen(chemin_.c_str(), "rb");
        if (!f) f = std::fopen((chemin_ + ".neuf").c_str(), "rb");
        if (!f) return false;
        char ligne[160];
        while (std::fgets(ligne, sizeof(ligne), f)) {
            unsigned qui = 0, cle = 0;
            int a = 0, b = 0, c = 0, d = 0;
            if (std::sscanf(ligne, "actif %d", &a) == 1) actif_ = a == 1;
            else if (std::sscanf(ligne, "touches %d %d %d %d", &a, &b, &c, &d) == 4) {
                const std::array<int, kGestes> lues{a, b, c};
                for (std::size_t k = 0; k < lues.size(); ++k) touches_[k] = lues[k] == armes::kTouches[armes::RangDeTouche(lues[k])].vk ? lues[k] : 0;
                chiffres_ = d != 0;
            } else if (std::sscanf(ligne, "pour %d", &a) == 1) {  // ecrites seulement s'il y a de quoi ; un menu d'avant saute ces deux lignes
                pour_ = a == 1 ? 1 : 0;
            } else if (std::sscanf(ligne, "sac %d", &a) == 1) {  // lue aussi par le noyau, avant la partie (hnh_sac.h)
                grand_ = a == 1;
            } else if (std::sscanf(ligne, "plein %x", &qui) == 1) {
                if (armes::AutreQue(qui)) rempli_.insert(qui);
            } else if (std::sscanf(ligne, "avant %x %x", &qui, &cle) == 2) {  // son sac avant « Toutes les armes » ; 0 seul : il etait vide
                if (!armes::AutreQue(qui)) continue;
                std::vector<std::uint32_t>& v = avant_[qui];
                if (armes::Cherche(cle) && std::find(v.begin(), v.end(), cle) == v.end()) v.push_back(cle);
            } else if (std::sscanf(ligne, "noter %x %d", &qui, &a) == 2) {
                if (armes::AutreQue(qui)) aNoter_[qui] = a == 1;
            } else if (std::sscanf(ligne, "vider %x", &qui) == 1) {
                if (armes::AutreQue(qui)) aVider_.insert(qui);
            } else if (std::sscanf(ligne, "donner %x", &qui) == 1) {
                promis_ = armes::AutreQue(qui) ? qui : 0;
            } else if (std::sscanf(ligne, "case %x %d", &qui, &a) == 2) {
                if (Perso* p = Lu(qui); p && a >= 0 && a < armes::kCases) p->laCase = a;
            } else if (std::sscanf(ligne, "arme %x %x %d %d", &qui, &cle, &a, &b) == 4) {
                const armes::Arme* l = armes::Cherche(cle);
                Perso* p = l ? Lu(qui) : nullptr;
                if (!p) continue;
                Ajouter(*p, cle, a == 1);
                for (Possedee& x : p->armes) if (x.cle == cle) x.donnee = a == 2;
                if (b == 1) p->choisie[static_cast<std::size_t>(l->laCase)] = cle;
            } else if (std::sscanf(ligne, "rendre %x %x", &qui, &cle) == 2) {
                if (armes::Cherche(cle) && Lu(qui) && taches_.size() < 800) taches_.push_back({cle, false, true, qui});
            } else if (std::sscanf(ligne, "balles %x %x %d", &qui, &cle, &a) == 3) {
                const Entree* e = nullptr;
                for (const Entree& x : kCatalogue) if (x.voie == Voie::kMunitions && x.cle == cle) e = &x;
                if (Perso* p = e && a >= 0 && a <= 99999 ? Lu(qui) : nullptr) p->balles[cle] = a;
            }
        }
        std::fclose(f);
        if (actif_) promis_ = 0;  // allume, tout passe par la liste
        change_ = true;
        return actif_;
    }
    bool Ecrire() {
        const bool avant = ecrit_;
        ecritA_ = m_.now;
        ecrit_ = !chemin_.empty() && Poser();
        sale_ = !ecrit_ && !chemin_.empty();  // recommence deux secondes apres
        if (avant && !ecrit_ && noter) noter("la liste ne s'ecrit pas dans « " + chemin_ + " »");
        return ecrit_;
    }
    bool Pret() const { return Ici() && !neuf_; }  // ce heros est connu, et son sac lu une fois
    const Perso* Ici() const { const auto it = persos_.find(m_.qui); return it == persos_.end() ? nullptr : &it->second; }
    bool Possede(std::uint32_t cle) const {
        const Perso* p = Ici();
        return p && std::any_of(p->armes.begin(), p->armes.end(), [cle](const Possedee& a) { return a.cle == cle; });
    }

private:
    enum class Etape { Repos, Arrive, Parti, Prendre };
    struct Tache { std::uint32_t cle = 0; bool prendre = true, retirer = true; std::uint32_t qui = 0; };  // la prendre en main ; peut-on retirer une autre arme pour elle ; a quel heros
    bool ARendre() const { return std::any_of(taches_.begin(), taches_.end(), [this](const Tache& t) { return t.qui == m_.qui; }); }
    bool ReVient() const { return !tache_.prendre || !tache_.retirer || !actif_; }  // une arme rendue, pas une arme demandee

    bool Poser() const {  // le neuf d'abord, puis il prend la place de l'ancien
        const std::string neuf = chemin_ + ".neuf";
        std::FILE* f = std::fopen(neuf.c_str(), "wb");
        if (!f) return false;
        std::fprintf(f, "actif %d\ntouches %d %d %d %d\n", actif_ ? 1 : 0, touches_[0], touches_[1], touches_[2], chiffres_ ? 1 : 0);
        if (grand_) std::fprintf(f, "sac 1\n");  // au debut : le noyau ne lit que les premieres lignes
        if (pour_) std::fprintf(f, "pour %d\n", pour_);
        for (const std::uint32_t qui : rempli_) std::fprintf(f, "plein %08X\n", qui);
        for (const auto& [qui, v] : avant_) {
            if (v.empty()) std::fprintf(f, "avant %08X %08X\n", qui, 0u);
            for (const std::uint32_t cle : v) std::fprintf(f, "avant %08X %08X\n", qui, cle);
        }
        for (const auto& [qui, g] : aNoter_) std::fprintf(f, "noter %08X %d\n", qui, g ? 1 : 0);
        for (const std::uint32_t qui : aVider_) std::fprintf(f, "vider %08X\n", qui);
        if (promis_) std::fprintf(f, "donner %08X\n", promis_);
        for (const auto& [qui, p] : persos_) {
            std::fprintf(f, "case %08X %d\n", qui, p.laCase);
            for (const Possedee& a : p.armes) {
                const armes::Arme* l = armes::Cherche(a.cle);
                std::fprintf(f, "arme %08X %08X %d %d\n", qui, a.cle, a.origine ? 1 : a.donnee ? 2 : 0, l && p.choisie[static_cast<std::size_t>(l->laCase)] == a.cle ? 1 : 0);
            }
            for (const auto& [sorte, n] : p.balles) std::fprintf(f, "balles %08X %08X %d\n", qui, sorte, n);
        }
        for (const Tache& t : taches_) std::fprintf(f, "rendre %08X %08X\n", t.qui, t.cle);
        if (etape_ != Etape::Repos && ReVient()) std::fprintf(f, "rendre %08X %08X\n", m_.qui, tache_.cle);
        const bool bon = !std::ferror(f);
        if (std::fclose(f) != 0 || !bon) return false;  // disque plein : l'ancien reste
        std::remove(chemin_.c_str());
        return std::rename(neuf.c_str(), chemin_.c_str()) == 0;
    }
    bool La(const char* n) const { return existe && existe(n); }
    bool Porte(std::uint32_t cle) const { return cle && A::HAS_PED_GOT_WEAPON(m_.ped, cle, 0, false); }
    std::uint32_t EnMain(int ou) const {
        std::uint64_t h = 0;  // le jeu n'en ecrit que la moitie basse
        A::GET_CURRENT_PED_WEAPON(m_.ped, shvi_p2u(&h), ou, false);
        return static_cast<std::uint32_t>(h);
    }
    std::uint32_t Sorte(std::uint32_t cle) const {
        return La("GET_PED_AMMO_TYPE_FROM_WEAPON") && La("GET_PED_AMMO_BY_TYPE") ? A::GET_PED_AMMO_TYPE_FROM_WEAPON(m_.ped, cle) : 0;
    }
    static const char* NomDeCase(int c) { return Dit(armes::kNoms[c].fr, armes::kNoms[c].en); }
    static std::string Nom(std::uint32_t cle) {
        const armes::Arme* a = armes::Cherche(cle);
        return a ? hnh::Nom(*a->e) : Dit("Arme sans nom", "Unnamed weapon");
    }
    std::string Dite(std::uint32_t cle) const { return Nom(cle) + " (" + Code(cle) + ")"; }  // pour le journal
    Perso* Ici() { const auto it = persos_.find(m_.qui); return it == persos_.end() ? nullptr : &it->second; }
    Perso* Lu(std::uint32_t qui) { return qui && (persos_.count(qui) || persos_.size() < 8) ? &persos_[qui] : nullptr; }
    std::vector<std::uint32_t> Celles(int laCase) const {
        std::vector<std::uint32_t> l;
        if (const Perso* p = Ici())
            for (const Possedee& a : p->armes)
                if (const armes::Arme* x = armes::Cherche(a.cle); x && x->laCase == laCase) l.push_back(a.cle);
        return l;
    }
    static bool Notees(const Perso& p) { return std::any_of(p.balles.begin(), p.balles.end(), [](const auto& x) { return x.second >= armes::kPlein; }); }
    static int ToutDans(Perso& p, int laCase) {  // toutes celles d'une case, ou de toutes (-1) ; combien n'y etaient pas
        int n = 0;
        for (const armes::Arme& a : armes::Toutes()) if (laCase < 0 || a.laCase == laCase) n += Ajouter(p, a.e->cle, false) ? 1 : 0;
        return n;
    }
    static bool Ajouter(Perso& p, std::uint32_t cle, bool origine) {  // a sa place dans l'ordre des cases ; faux : elle y etait
        const auto rang = [](std::uint32_t c) {
            const auto& t = armes::Toutes();
            return std::find_if(t.begin(), t.end(), [c](const armes::Arme& a) { return a.e->cle == c; }) - t.begin();
        };
        for (Possedee& a : p.armes)
            if (a.cle == cle) {
                a.origine = a.origine || (origine && !a.donnee);  // dans son sac, et pas par le menu : a lui
                return false;
            }
        const auto ici = std::find_if(p.armes.begin(), p.armes.end(), [&](const Possedee& a) { return rang(a.cle) > rang(cle); });
        p.armes.insert(ici, {cle, origine});
        return true;
    }
    void LaCase(int c) {
        Perso& p = *Ici();
        const auto l = Celles(c);
        const auto avant = std::find(l.begin(), l.end(), p.choisie[static_cast<std::size_t>(c)]);
        Vouloir(Bonne(l, avant == l.end() ? 0 : static_cast<int>(avant - l.begin()), 1));
    }
    // La premiere, a partir de la, qui n'a pas rate depuis le dernier chargement : une arme que le jeu refuse ne bloque pas la touche. Toutes
    // ont rate : elles ont une nouvelle chance.
    bool Ratee(std::uint32_t cle) const { return std::find(ratees_.begin(), ratees_.end(), cle) != ratees_.end(); }
    std::uint32_t Bonne(const std::vector<std::uint32_t>& l, int depuis, int sens) {
        const int n = static_cast<int>(l.size());
        const auto la = [&](int k) { return l[static_cast<std::size_t>((k % n + n) % n)]; };
        for (int k = 0; k + 1 < n; ++k)
            if (const std::uint32_t c = la(depuis + sens * k); !Ratee(c)) return c;
        ratees_.clear();
        return la(depuis);
    }
    // « Fusils 2/5 : Fusil d'assaut Duke 556, 120 balles. »
    std::string Fiche(std::uint32_t cle) const {
        const armes::Arme* a = armes::Cherche(cle);
        const auto l = Celles(a->laCase);
        const auto rang = std::find(l.begin(), l.end(), cle) - l.begin() + 1;
        std::string s = std::string(NomDeCase(a->laCase)) + " " + std::to_string(rang) + "/" + std::to_string(l.size()) + Dit(" : ", ": ") + Nom(cle);
        const std::uint32_t sorte = a->laCase == armes::kCorps ? 0 : Sorte(cle);
        if (sorte) {
            const std::int32_t n = std::max(0, A::GET_PED_AMMO_BY_TYPE(m_.ped, sorte));
            s += ", " + std::to_string(n) + (a->laCase == armes::kLancer ? Dit(" en réserve", " left") : Dit(n > 1 ? " balles" : " balle", n == 1 ? " round" : " rounds"));
        }
        return s + ".";
    }
    // Le joueur a pu changer d'arme par la roue du jeu : la suivante part de celle qu'il tient.
    void Suivre(Perso& p) {
        if (p.voulue || EnCours()) return;
        const std::uint32_t main = EnMain(0);
        const armes::Arme* a = armes::Cherche(main);
        if (!a) return;
        if (Ajouter(p, main, true)) noter("ajoutee, en main : " + Dite(main));
        if (p.choisie[static_cast<std::size_t>(a->laCase)] == main && p.laCase == a->laCase) return;
        p.choisie[static_cast<std::size_t>(a->laCase)] = main;
        p.laCase = montree_ = a->laCase;
        sale_ = change_ = true;
    }

    // Le premier regard : tout ce qu'il porte, douze armes par image. Vrai tant qu'il n'est pas fini.
    bool Releve(Perso& p) {
        const auto& t = armes::Toutes();
        if (aLire_ >= t.size()) return false;
        if (!aLire_) relevees_.clear();
        for (int k = 0; k < 12 && aLire_ < t.size(); ++k, ++aLire_)
            if (Porte(t[aLire_].e->cle)) relevees_.push_back(t[aLire_].e->cle);
        if (aLire_ < t.size()) return true;
        std::string lu;
        int neuves = 0;
        for (const std::uint32_t cle : relevees_) {
            neuves += Ajouter(p, cle, true) ? 1 : 0;
            lu += (lu.empty() ? "" : ", ") + Dite(cle);
        }
        noter("dans le sac de " + Code(m_.qui) + " : " + std::to_string(relevees_.size()) + " armes, " + std::to_string(neuves) + " de plus dans la liste, " +
              std::to_string(p.armes.size()) + " en tout" + (lu.empty() ? "" : " : " + lu));
        // Sa liste a pu etre remplie pendant qu'il jouait l'autre : rien n'y est encore choisi, et l'arme choisie est d'abord une qu'il a sur lui.
        const bool premier = !p.armes.empty() && std::none_of(p.choisie.begin(), p.choisie.end(), [](std::uint32_t c) { return c != 0; });
        for (std::size_t c = 0; c < p.choisie.size(); ++c)
            if (const auto l = Celles(static_cast<int>(c)); !l.empty() && std::find(l.begin(), l.end(), p.choisie[c]) == l.end()) {
                const auto sur = std::find_first_of(l.begin(), l.end(), relevees_.begin(), relevees_.end());
                p.choisie[c] = sur == l.end() ? l.front() : *sur;
            }
        if (!p.voulue) Suivre(p);
        montree_ = p.laCase;
        if (neuf_ || neuves || premier) dire(Dit("Mes armes : ", "My weapons: ") + std::to_string(p.armes.size()) + Dit(p.armes.size() > 1 ? " armes dans ton inventaire." : " arme dans ton inventaire.", p.armes.size() == 1 ? " weapon in your inventory." : " weapons in your inventory."));
        sale_ = change_ = relu_ = true;
        neuf_ = false;
        return false;
    }

    // --------------------------------------------------------------- toutes les armes, dans le sac du jeu
    struct Versee {
        std::uint32_t cle = 0, quand = 0;
        std::int32_t reponse = 0;
        int demandes = 0;
        bool la = false;
    };
    // Le sac de celui qu'il joue tient jusqu'a cinquante armes de chaque sorte (le plafond du jeu). Faux : le noyau ne sait pas, ou pas maintenant.
    bool Agrandir() {
        if (!La("HNH_BAG_LIMITS")) return false;
        std::int32_t n[objets::kNombresDuSac] = {};
        const std::int32_t rc = objets::Limites(m_.ped, 1, n);
        const bool bon = rc == objets::kFait || rc == objets::kDeja;
        if (rc != objets::kDeja)
            noter("sac de " + Code(m_.qui) + (bon ? " agrandi : " + std::to_string(n[1]) + " longues, " + std::to_string(n[2]) + " de poing, " + std::to_string(n[5]) + " de corps a corps"
                                                  : " pas agrandi, code " + std::to_string(rc)));
        if (bon) elargis_.insert(m_.qui);
        if (bon && !grand_) grand_ = sale_ = true;
        return bon;
    }
    bool Jamais(std::uint32_t cle) const { return std::find(jamais_.begin(), jamais_.end(), cle) != jamais_.end(); }
    bool Manque(const Perso& p) const {
        return std::any_of(p.armes.begin(), p.armes.end(), [this](const Possedee& a) { return !Jamais(a.cle) && std::find(relevees_.begin(), relevees_.end(), a.cle) == relevees_.end(); });
    }
    void Verser(const Perso& p, bool demandee) {
        versees_.clear();
        rendues_.clear();
        for (const Possedee& a : p.armes) if (demandee || !Jamais(a.cle)) versees_.push_back({a.cle});
        envoi_ = relecture_ = 0;
        passage_ = 0;
        versee_ = m_.now;
        tenue_ = EnMain(0);
        demandee_ = demandee_ || demandee;
        plein_.fill(0);
        ratees_.clear();
    }
    // Une image du versement ; vrai tant qu'il dure. Chaque arme : demandee, puis arrivee ou non, avec la reponse du jeu.
    bool EnVerser(Perso& p) {
        if (versees_.empty()) return false;
        int lues = 0;
        for (int n = 0; envoi_ < versees_.size() && n < kParImage && lues < kLectures; ++envoi_) {
            Versee& v = versees_[envoi_];
            if (v.la) continue;
            ++lues;
            if (Porte(v.cle)) {
                Arrivee(p, v);
                continue;
            }
            v.reponse = objets::DonnerArme(m_.ped, v.cle, 1);
            v.quand = versee_ = m_.now;
            ++v.demandes;
            ++n;
        }
        for (std::size_t k = 0; k < versees_.size() && lues < kLectures; ++k) {
            Versee& v = versees_[relecture_++ % versees_.size()];
            if (v.la || v.reponse != 1) continue;
            ++lues;
            if (Porte(v.cle)) Arrivee(p, v);
        }
        const auto partie = [](const Versee& v) { return !v.la && v.reponse == 1; };
        if (envoi_ < versees_.size() || (std::any_of(versees_.begin(), versees_.end(), partie) && m_.now - versee_ < kArrivee)) return true;
        if (++passage_ < kPassages && std::any_of(versees_.begin(), versees_.end(), [](const Versee& v) { return !v.la; })) {
            envoi_ = 0;
            versee_ = m_.now;
            return true;
        }
        FinDeVerser(p);
        return false;
    }
    void Arrivee(Perso& p, Versee& v) {
        v.la = true;
        noter(Dite(v.cle) + (v.demandes ? " : demandee, arrivee en " + std::to_string(m_.now - v.quand) + " ms" : " : deja dans le sac"));
        if (v.demandes) for (Possedee& a : p.armes) if (a.cle == v.cle) a.donnee = true;
    }
    void FinDeVerser(Perso& p) {
        int la = 0, venues = 0;
        std::string non;
        for (Versee& v : versees_) {
            const bool vue = v.la;
            v.la = Porte(v.cle);  // un compte vrai : toutes relues a la fin
            la += v.la ? 1 : 0;
            venues += v.la && v.demandes ? 1 : 0;
            if (v.la) continue;
            noter(Dite(v.cle) + " : demandee " + std::to_string(v.demandes) + " fois, " +
                  (vue ? "arrivee, puis reprise par le jeu" : v.reponse == 1 ? "partie mais jamais arrivee" : v.reponse == 0 ? "refusee : le jeu ne la donne pas a ce heros (0)" : "pas envoyee, pas de place pour elle (" + std::to_string(v.reponse) + ")"));
            if (!Jamais(v.cle)) jamais_.push_back(v.cle);
            non += (non.empty() ? "" : ", ") + Nom(v.cle);
        }
        const int total = static_cast<int>(p.armes.size()), autres = total - la;
        versees_.clear();
        if (demandee_ && La("SET_PED_AMMO_BY_TYPE"))
            for (const Entree* s : sortes_) A::SET_PED_AMMO_BY_TYPE(m_.ped, s->cle, armes::kDemande, 0);
        if (tenue_ && EnMain(0) != tenue_ && Porte(tenue_)) A::SET_CURRENT_PED_WEAPON(m_.ped, tenue_, true, 0, false, false, 4);
        noter("dans l'inventaire du jeu de " + Code(m_.qui) + " : " + std::to_string(la) + " armes sur " + std::to_string(total) + ", " + std::to_string(venues) + " venues du menu" +
              (non.empty() ? std::string() : " ; le jeu n'a pas pris : " + non));
        regardA_ = m_.now - kRegarder;  // une seule se voit sur le corps, tout de suite
        sale_ = change_ = true;
        if (!demandee_ && !venues) return;
        demandee_ = false;
        const std::uint32_t autre = rempli_.count(armes::AutreQue(m_.qui)) && !entendu_ ? LAutre(m_.qui) : 0;
        entendu_ = true;
        dire(std::string(armes::Lequel(m_.qui).nom) + " : " + std::to_string(la) + Dit(" armes sur ", " weapons out of ") + std::to_string(total) + Dit(" dans ton inventaire.", " in your inventory.") +
             (autres ? Dit(" Les autres : page Armes, « Prendre ».", " The others: Weapons page, \"Take\".") : "") + (autre ? std::string(" ") + armes::PlusTard(autre) : std::string()));
    }
    // Ce que son sac tient vraiment, toutes relues.
    std::vector<std::uint32_t> Dedans() const {
        std::vector<std::uint32_t> v;
        for (const armes::Arme& a : armes::Toutes()) if (Porte(a.e->cle)) v.push_back(a.e->cle);
        return v;
    }
    // Avant « Toutes les armes » : ce que son sac gardera au retour. Deja agrandi pour une arme du menu, celle-la n'en est pas.
    void NoterAvant(const Perso& p, const std::vector<std::uint32_t>& sac, bool dejaGrand) {
        std::vector<std::uint32_t>& v = avant_[m_.qui];
        v.clear();
        std::string dit;
        for (const std::uint32_t cle : sac) {
            if (dejaGrand && std::any_of(p.armes.begin(), p.armes.end(), [cle](const Possedee& a) { return a.cle == cle && a.donnee && !a.origine; })) continue;
            v.push_back(cle);
            dit += (dit.empty() ? " : " : ", ") + Dite(cle);
        }
        aNoter_.erase(m_.qui);
        sale_ = true;
        noter("son sac d'avant est note, " + Code(m_.qui) + ", " + std::to_string(v.size()) + " armes" + dit);
    }
    // Revenir a ses armes d'avant : une demande par image, puis chaque depart est vu pour de vrai (le jeu ne fait que recevoir la demande) ; celles qui
    // restent se redemandent une fois. Une arme n'est plus « donnee » que quand le sac ne la tient plus.
    struct Rendue {
        std::uint32_t cle = 0, quand = 0;
        bool demandee = false, partie = false;
    };
    void Vider(Perso& p) {
        versees_.clear();
        rendues_.clear();
        rendue_ = 0;
        passage_ = 0;
        rendre_ = m_.now;
        p.voulue = 0;
        const auto it = avant_.find(m_.qui);
        for (const Possedee& a : p.armes) {
            const bool enTrop = it == avant_.end() ? a.donnee && !a.origine : std::find(it->second.begin(), it->second.end(), a.cle) == it->second.end();
            if (enTrop && Porte(a.cle)) rendues_.push_back({a.cle});
        }
        noter("revenir a ses armes d'avant : " + std::to_string(rendues_.size()) + " a retirer du sac de " + Code(m_.qui) + (it == avant_.end() ? ", son sac d'avant n'a pas ete note" : ""));
        if (rendues_.empty()) return FinDeRevenir(p);
        dire(Dit("Je retire les armes données par le menu…", "Taking back the weapons the menu gave…"));
    }
    void Sortie(Perso& p, Rendue& r) {
        r.partie = true;
        for (Possedee& a : p.armes) if (a.cle == r.cle) a.donnee = false;
        noter("rendue au jeu : " + Dite(r.cle) + ", partie en " + std::to_string(m_.now - r.quand) + " ms");
    }
    bool EnRendre(Perso& p) {
        if (rendues_.empty()) return false;
        while (rendue_ < rendues_.size() && rendues_[rendue_].partie) ++rendue_;
        if (rendue_ < rendues_.size()) {
            Rendue& r = rendues_[rendue_++];
            alignas(16) std::uint64_t g[8] = {};
            std::string comment;
            const bool la = Porte(r.cle), su = la && Guid(r.cle, g, comment);
            const std::int32_t rc = su ? A::_REMOVE_WEAPON_FROM_PED_BY_GUID(m_.ped, shvi_p2u(g), armes::kRaison) : 0;
            r.demandee = true;
            r.quand = rendre_ = m_.now;
            if (la && !rc) noter("retrait pas pris : " + Dite(r.cle) + (su ? ", " + comment + ", reponse 0" : std::string(", numero introuvable")));
        }
        int lues = 0;
        bool reste = false;
        for (Rendue& r : rendues_) {
            if (r.partie || !r.demandee) continue;
            if (++lues > kLectures) {
                reste = true;
                break;
            }
            if (Porte(r.cle)) reste = true;
            else Sortie(p, r);
        }
        if (rendue_ < rendues_.size() || (reste && m_.now - rendre_ < kDepart)) return true;
        if (reste && ++passage_ < kPassages) {
            rendue_ = 0;
            return true;
        }
        FinDeRevenir(p);
        return true;
    }
    void FinDeRevenir(Perso& p) {
        int parties = 0, restent = 0;
        std::string non;
        for (Rendue& r : rendues_) {
            if (Porte(r.cle)) {
                ++restent;
                non += (non.empty() ? "" : ", ") + Dite(r.cle);
                continue;
            }
            ++parties;
            if (!r.partie) Sortie(p, r);
        }
        rendues_.clear();
        sale_ = change_ = true;
        const std::string qui = std::string(armes::Lequel(m_.qui).nom) + Dit(" : ", ": "), n = std::to_string(parties);
        if (restent) {  // le sac reste agrandi, sinon le jeu en couperait au prochain chargement ; il reste « a vider », et cela se dit
            butes_.insert(m_.qui);
            noter("le jeu garde " + std::to_string(restent) + " armes du menu dans le sac de " + Code(m_.qui) + " : " + non);
            return dire(qui + n + Dit(parties > 1 ? " armes du menu retirées, le jeu refuse d'en retirer " : " arme du menu retirée, le jeu refuse d'en retirer ",
                                      parties == 1 ? " menu weapon taken back, the game refuses to take back " : " menu weapons taken back, the game refuses to take back ") +
                        std::to_string(restent) + Dit(". Clique encore pour réessayer.", ". Click again to try once more."));
        }
        aVider_.erase(m_.qui);
        avant_.erase(m_.qui);
        if (aVider_.empty() && rempli_.empty()) {
            grand_ = false;
            Borner();
        }
        aLire_ = 0;  // son sac se relit : la liste et l'arme choisie suivent
        entendu_ = false;
        const std::uint32_t autre = aVider_.count(armes::AutreQue(m_.qui)) ? armes::AutreQue(m_.qui) : 0;
        dire(qui + (parties ? n + Dit(parties > 1 ? " armes du menu retirées. Elles restent dans « Mes armes »." : " arme du menu retirée. Elle reste dans « Mes armes ».",
                                      parties == 1 ? " menu weapon taken back. It stays in \"My weapons\"." : " menu weapons taken back. They stay in \"My weapons\".")
                            : std::string(Dit("ton inventaire est déjà celui d'avant.", "your inventory is already the earlier one."))) +
             (autre ? std::string(" ") + armes::PlusTard(autre) : std::string()));
    }
    void Borner() {  // les limites du jeu, sur le sac de celui qu'il joue et sur les sacs neufs
        elargis_.erase(m_.qui);
        std::int32_t n[objets::kNombresDuSac] = {};
        if (La("HNH_BAG_LIMITS")) noter("limites du jeu remises, " + Code(m_.qui) + ", code " + std::to_string(objets::Limites(m_.ped, 2, n)));
    }

    // Au repos : l'arme en main, une arme trouvee ou achetee, une sorte de munitions, et ce qui se voit sur le corps.
    void Regarder(Perso& p) {
        if (m_.now - regardA_ < kRegarder) return;
        regardA_ = m_.now;
        Suivre(p);
        const auto& t = armes::Toutes();
        for (int k = 0; k < 4; ++k) {
            const std::uint32_t cle = t[tour_++ % t.size()].e->cle;
            if (Porte(cle) && Ajouter(p, cle, true)) {
                noter("ajoutee, trouvee dans le sac : " + Dite(cle));
                sale_ = change_ = true;
            }
        }
        if (La("GET_PED_AMMO_BY_TYPE"))
            for (int k = 0; k < 3; ++k) {
                const std::uint32_t sorte = sortes_[tourBalles_++ % sortes_.size()]->cle;
                const std::int32_t n = A::GET_PED_AMMO_BY_TYPE(m_.ped, sorte);
                if (const auto it = p.balles.find(sorte); n >= 0 && (it == p.balles.end() ? n > 0 : it->second != n)) {
                    p.balles[sorte] = n;
                    sale_ = true;
                }
            }
        Voir(p);
    }
    // Sur le corps, on ne voit que l'arme choisie. Les deux premiers emplacements sont les mains : jamais caches.
    void Voir(const Perso& p) {
        if (!La("_SET_PED_WEAPON_ATTACH_POINT_VISIBILITY")) return;
        const std::uint32_t garde = p.choisie[static_cast<std::size_t>(p.laCase)], main = EnMain(0);
        const bool encore = m_.now - montreA_ >= 2000;  // ce qui est cache le reste, meme si le jeu l'a remis
        if (encore) montreA_ = m_.now;
        std::string dit;
        for (int ou = kMains; ou < kEmplacements; ++ou) {
            const std::uint32_t h = EnMain(ou);
            const bool montrer = !h || h == garde || h == main || !Possede(h);
            signed char& vu = montre_[static_cast<std::size_t>(ou)];
            if (vu == (montrer ? 1 : 0) && (montrer || !encore)) continue;
            if (vu < 0 && !h) continue;  // rien la, rien a remettre
            if (vu != (montrer ? 1 : 0)) dit += " " + std::to_string(ou) + (montrer ? " montre" : " cache") + (h ? " " + Dite(h) : std::string());
            A::_SET_PED_WEAPON_ATTACH_POINT_VISIBILITY(m_.ped, ou, montrer);
            if (!montrer) couvert_ = m_.ped;
            vu = montrer ? 1 : 0;
        }
        if (!dit.empty() && ditesVoir_++ < 60) noter("sur le corps : emplacement" + dit);
    }

    // On ne joue plus celui dont des armes sont cachees (l'autre heros, qui reste souvent la) : elles se voient toutes de nouveau. A son retour,
    // `Voir` les recache.
    void Decouvrir() {
        if (!Valid(couvert_) || !Valid(m_.ped) || Same(couvert_, m_.ped)) return;
        const Ref lui = couvert_;
        couvert_ = Ref{};
        if (!La("_SET_PED_WEAPON_ATTACH_POINT_VISIBILITY") || !La("DOES_ENTITY_EXIST") || !A::DOES_ENTITY_EXIST(lui)) return;
        for (int ou = kMains; ou < kEmplacements; ++ou) A::_SET_PED_WEAPON_ATTACH_POINT_VISIBILITY(lui, ou, true);
        noter("autre personnage : les armes cachees de celui d'avant se voient de nouveau");
    }
    void Remontrer() {  // ce qui a pu etre cache sur le corps se voit de nouveau
        if (La("_SET_PED_WEAPON_ATTACH_POINT_VISIBILITY"))
            for (int ou = kMains; ou < kEmplacements; ++ou)
                if (montre_[static_cast<std::size_t>(ou)] != 1) A::_SET_PED_WEAPON_ATTACH_POINT_VISIBILITY(m_.ped, ou, true);
        montre_.fill(1);
        if (Same(couvert_, m_.ped)) couvert_ = Ref{};
    }

    // --------------------------------------------------------------- les munitions : une sorte est commune a plusieurs armes
    void NoterBalles(Perso& p) {
        if (!La("GET_PED_AMMO_BY_TYPE")) return;
        for (const Entree* s : sortes_)
            if (const std::int32_t n = A::GET_PED_AMMO_BY_TYPE(m_.ped, s->cle); n > 0 || p.balles.count(s->cle)) p.balles[s->cle] = std::max(0, n);
    }
    // Le jeu en a repris avec l'arme : remontees a ce qu'il y avait ; ou au maximum, si c'est note. `notees` : celles-la seulement.
    void RendreBalles(Perso& p, const char* quand, bool notees = false) {
        if (!La("GET_PED_AMMO_BY_TYPE") || !La("SET_PED_AMMO_BY_TYPE")) return;
        std::string dit;
        for (const auto& [sorte, n] : p.balles) {
            const bool plein = n >= armes::kPlein;
            if (notees && !plein) continue;
            const std::int32_t ici = A::GET_PED_AMMO_BY_TYPE(m_.ped, sorte);
            if (ici < 0 || ici >= n) continue;
            A::SET_PED_AMMO_BY_TYPE(m_.ped, sorte, plein ? armes::kDemande : n, 0);
            dit += " " + Code(sorte) + " de " + std::to_string(ici) + " a " + std::to_string(A::GET_PED_AMMO_BY_TYPE(m_.ped, sorte)) + (plein ? " (au maximum)" : " (il y en avait " + std::to_string(n) + ")");
        }
        if (!dit.empty()) noter(std::string("munitions remises ") + quand + " :" + dit);
    }

    // --------------------------------------------------------------- le changement
    void Passer(Etape e) {
        etape_ = e;
        depuis_ = m_.now;
        demandeeA_ = 0;
    }
    // Un changement coupe au milieu : l'arme voulue le reste, et sera redemandee quand ce personnage sera pret.
    void Interrompre(const char* pourquoi) {
        noter("changement arrete, " + std::string(pourquoi) + " ; voulue : " + Dite(tache_.cle));
        if (ReVient()) taches_.push_front(tache_);
        else if (Perso* p = Ici(); p && !p->voulue) p->voulue = tache_.cle;
        etape_ = Etape::Repos;
        retirees_.clear();
        vouluA_ = m_.now;
    }
    void Avancer(Perso& p) {
        switch (etape_) {
            case Etape::Repos:
                if (const auto t = std::find_if(taches_.begin(), taches_.end(), [this](const Tache& x) { return x.qui == m_.qui; }); t != taches_.end()) {
                    tache_ = *t;
                    taches_.erase(t);
                    if (!actif_) Remontrer();
                } else if (actif_ && p.voulue && m_.now - vouluA_ >= kChoisir) {
                    tache_ = {p.voulue, true, true, m_.qui};
                } else {
                    return;
                }
                debut_ = m_.now;
                retirees_.clear();
                NoterBalles(p);
                if (Porte(tache_.cle)) return tache_.prendre ? Passer(Etape::Prendre) : Fini(p, "deja dans le sac");
                etape_ = Etape::Arrive;  // une arme rendue s'ecrit tant qu'elle n'est pas la
                Ecrire();                // avant tout retrait
                // Deja vu plein avec autant d'armes de cette place : lui en faire tout de suite, sans attendre qu'il ne reponde pas.
                if (const int pl = PlaceDe(tache_.cle), n = plein_[static_cast<std::size_t>(pl)]; tache_.retirer && !rempli_.count(m_.qui) && !Ratee(tache_.cle) && n && Portees(p, pl) >= n) return FairePlace(p);
                return Donner(p);
            case Etape::Arrive:
                if (Porte(tache_.cle)) {
                    noter("arrivee en " + Depuis() + " : " + Dite(tache_.cle));
                    for (Possedee& a : p.armes) if (a.cle == tache_.cle) a.donnee = true;
                    std::erase(ratees_, tache_.cle);
                    if (retirees_.empty()) plein_[static_cast<std::size_t>(PlaceDe(tache_.cle))] = 0;  // il restait de la place
                    return tache_.prendre ? Passer(Etape::Prendre) : Fini(p, "remise dans le sac");
                }
                if (!ReVient() && retirees_.empty() && p.voulue && p.voulue != tache_.cle) {  // le joueur a deja change d'avis, et rien n'a bouge
                    noter("laissee, une autre est voulue : " + Dite(tache_.cle));
                    etape_ = Etape::Repos;
                    return;
                }
                if (m_.now - depuis_ < kArrivee) return;
                noter("pas arrivee en " + Depuis() + " : " + Dite(tache_.cle));
                if (retirees_.empty()) plein_[static_cast<std::size_t>(PlaceDe(tache_.cle))] = Portees(p, PlaceDe(tache_.cle));
                return FairePlace(p);
            case Etape::Parti:
                if (!Porte(retirees_.back())) {
                    noter("partie en " + Depuis() + " : " + Dite(retirees_.back()));
                    return Donner(p);
                }
                if (m_.now - depuis_ < kDepart) return;
                noter("le jeu garde " + Dite(retirees_.back()) + " apres " + Depuis());
                retirees_.pop_back();
                return Echec(p, Dit("le jeu n'a pas voulu ranger l'autre arme.", "the game would not put the other weapon away."));
            case Etape::Prendre:
                if (EnMain(0) == tache_.cle) return Fini(p, "en main");
                if (!tache_.prendre || (p.voulue && p.voulue != tache_.cle)) return Fini(p, "dans le sac, une autre est voulue");
                if (!demandeeA_ || m_.now - demandeeA_ >= kRedemander) {
                    A::SET_CURRENT_PED_WEAPON(m_.ped, tache_.cle, true, 0, false, false, 4);
                    demandeeA_ = std::max(1u, m_.now);
                }
                if (m_.now - depuis_ < kEnMain) return;
                noter("pas en main apres " + Depuis() + (m_.vehicule ? " (en vehicule)" : "") + ", il tient " + Code(EnMain(0)));
                if (!m_.vehicule && p.voulue == tache_.cle)
                    dire(Nom(tache_.cle) + Dit(" : elle est dans ton sac, mais le jeu n'a pas voulu la sortir ici.", ": it is in your bag, but the game does not draw it here."));
                return Fini(p, "dans le sac");
        }
    }
    std::string Depuis() const { return std::to_string(m_.now - depuis_) + " ms"; }
    void Donner(Perso& p) {
        std::int32_t rc = objets::DonnerArme(m_.ped, tache_.cle, 1);
        if (rc < 0 && actif_ && Agrandir()) {  // le jeu en portait deja deux : son sac s'agrandit, et elle se redemande
            noter("pas envoyee (" + std::to_string(rc) + "), le sac est agrandi : " + Dite(tache_.cle));
            rc = objets::DonnerArme(m_.ped, tache_.cle, 1);
        }
        noter("demandee : " + Dite(tache_.cle) + (rc == 1 ? " : envoye (1)" : rc == 0 ? " : refuse (0)" : " : pas envoye (" + std::to_string(rc) + ")"));
        // Pas envoyee : le jeu a deja 2 armes longues, 2 de poing ou 1 de corps a corps (0x1614B50), et le noyau n'a pas pu agrandir son sac. (Les 84
        // envoyees d'affilee le 29 dec. 2026 passaient : il ne compte que celles qui sont arrivees.) Rien n'est retire pour elle.
        if (rc != 1) return Echec(p, rc ? Dit("le jeu ne l'a pas donnée.", "the game did not give it.") : Dit("le jeu l'a refusée.", "the game refused it."));
        Passer(Etape::Arrive);
    }
    static int PlaceDe(std::uint32_t cle) {
        const armes::Arme* a = armes::Cherche(cle);
        return armes::Place(a ? a->laCase : armes::kAutres);
    }
    int Portees(const Perso& p, int place) const {
        return static_cast<int>(std::count_if(p.armes.begin(), p.armes.end(), [&](const Possedee& a) { return PlaceDe(a.cle) == place && Porte(a.cle); }));
    }
    // Plus de place : une autre arme de la meme place s'en va. D'abord la meme case, et celles que le menu a donnees ; ses armes d'avant en dernier.
    void FairePlace(Perso& p) {
        const char* const plein = Dit("le jeu n'a plus de place pour elle.", "the game has no room left for it.");
        if (!tache_.retirer || rempli_.count(m_.qui) || static_cast<int>(retirees_.size()) >= kRetraits || !La("_REMOVE_WEAPON_FROM_PED_BY_GUID")) return Echec(p, plein);
        const int laCase = armes::Cherche(tache_.cle)->laCase;
        std::uint32_t qui = 0;
        int mieux = 99;
        const std::uint32_t main = EnMain(0);
        for (const Possedee& a : p.armes) {
            const armes::Arme* x = armes::Cherche(a.cle);
            if (!x || a.cle == tache_.cle || armes::Place(x->laCase) != armes::Place(laCase) || (!actif_ && a.origine)) continue;
            const int note = 2 * ((x->laCase == laCase ? 0 : 1) + (a.origine ? 2 : 0)) + (a.cle == main ? 1 : 0);  // a egalite, pas celle qu'il tient
            if (note < mieux && Porte(a.cle)) { mieux = note; qui = a.cle; }
        }
        if (!qui) return Echec(p, plein);
        if (!ecrit_) return Echec(p, Dit("ta liste n'a pas pu s'écrire sur le disque, donc je ne retire aucune arme.", "your list cannot be saved to disk, so I remove no weapon."));
        alignas(16) std::uint64_t g[8] = {};
        std::string comment;
        if (!Guid(qui, g, comment)) {
            noter("numero introuvable dans le sac : " + Dite(qui));
            return Echec(p, plein);
        }
        const std::int32_t rc = A::_REMOVE_WEAPON_FROM_PED_BY_GUID(m_.ped, shvi_p2u(g), armes::kRaison);
        noter("plus de place, retiree : " + Dite(qui) + ", " + comment + ", reponse " + std::to_string(rc));
        retirees_.push_back(qui);
        Passer(Etape::Parti);
    }
    // Le numero d'une arme dans le sac : la ou elle est portee, sinon par la liste du sac.
    bool Guid(std::uint32_t cle, std::uint64_t* g, std::string& comment) const {
        const auto vide = [g] { std::memset(g, 0, 8 * sizeof(*g)); };
        if (La("GET_PED_WEAPON_GUID_AT_ATTACH_POINT"))
            for (int ou = 0; ou < kEmplacements; ++ou) {
                if (EnMain(ou) != cle) continue;
                vide();  // la bibliotheque se trompe sur cette fonction : lu dans 0x4A853E0, le numero est rendu dans le deuxieme argument
                if (shvi::invoke<bool>(shvi::sdk::EngineHash("GET_PED_WEAPON_GUID_AT_ATTACH_POINT"), m_.ped.lo, m_.ped.hi, shvi_p2u(g), ou, false) && (g[0] || g[1])) {
                    comment = "a l'emplacement " + std::to_string(ou);
                    return true;
                }
            }
        if (La("INVENTORY_GET_GUID_FROM_ITEMID") && La("_INVENTORY_GET_INVENTORY_ID_FROM_PED"))
            for (const std::uint32_t laquelle : {0xA1212100u, 0u}) {  // la premiere : « n'importe quelle case » (0xC16380)
                alignas(16) std::uint64_t aucun[8] = {};
                vide();
                if (A::INVENTORY_GET_GUID_FROM_ITEMID(A::_INVENTORY_GET_INVENTORY_ID_FROM_PED(m_.ped), shvi_p2u(aucun), cle, laquelle, shvi_p2u(g)) && (g[0] || g[1])) {
                    comment = "par le sac (case " + Code(laquelle) + ")";
                    return true;
                }
            }
        return false;
    }
    void Fini(Perso& p, const char* quoi) {
        RendreBalles(p, "apres le changement");
        std::string dit = std::string(quoi) + " en " + std::to_string(m_.now - debut_) + " ms : " + Dite(tache_.cle);
        for (const std::uint32_t cle : retirees_) dit += ", retiree : " + Dite(cle);
        noter(dit);
        const bool enMain = tache_.prendre && EnMain(0) == tache_.cle;
        if (p.voulue == tache_.cle) {
            p.voulue = 0;
            if (enMain) dire(Fiche(tache_.cle));
        }
        retirees_.clear();
        etape_ = Etape::Repos;
        regardA_ = m_.now - kRegarder;  // cacher les autres tout de suite
        sale_ = change_ = true;
        if (!actif_ && !ARendre()) {
            Ecrire();
            const bool toutes = std::none_of(p.armes.begin(), p.armes.end(), [this](const Possedee& a) { return a.origine && !Porte(a.cle); });
            dire(toutes ? Dit("Inventaire à la GTA coupé : tes armes d'avant sont là.", "GTA-style inventory off: your earlier weapons are back.")
                        : Dit("Inventaire à la GTA coupé, mais une de tes armes n'est pas revenue : coche la case, puis décoche-la.",
                              "GTA-style inventory off, but one of your weapons did not come back: tick the box, then untick it."));
        }
    }
    // Ce qui a ete retire pour rien revient, et la case garde l'arme que le joueur a vraiment.
    void Echec(Perso& p, const std::string& pourquoi) {
        const std::uint32_t cle = tache_.cle, revient = retirees_.empty() ? 0 : retirees_.front();
        const int laCase = armes::Cherche(cle)->laCase;
        noter("echec apres " + std::to_string(m_.now - debut_) + " ms : " + Dite(cle));
        if (!ReVient() && !Ratee(cle)) ratees_.push_back(cle);
        for (auto it = retirees_.rbegin(); it != retirees_.rend(); ++it) taches_.push_front({*it, *it == revient && tache_.prendre, false, m_.qui});
        retirees_.clear();
        etape_ = Etape::Repos;
        if (!actif_ && redites_ < 6 && std::any_of(p.armes.begin(), p.armes.end(), [cle](const Possedee& a) { return a.cle == cle && a.origine; })) {
            ++redites_;  // une arme a lui, et l'inventaire est coupe : elle se redemande apres les autres, dans une seconde
            taches_.push_back(tache_);
            calmeA_ = m_.now;
        }
        if (tache_.prendre && p.voulue == cle) {
            p.voulue = 0;
            const std::uint32_t main = EnMain(0);
            for (const std::uint32_t c : {revient, main})
                if (const armes::Arme* a = armes::Cherche(c); a && a->laCase == laCase && c != cle) { p.choisie[static_cast<std::size_t>(laCase)] = c; break; }
        }
        sale_ = change_ = true;
        dire(Nom(cle) + Dit(" : ", ": ") + pourquoi + (revient ? Dit(" Je te rends l'autre.", " Giving you the other one back.") : ""));
    }

    Monde m_;
    std::map<std::uint32_t, Perso> persos_;
    const std::vector<const Entree*> sortes_ = Choix(Rang::kMunitions, Voie::kMunitions);
    std::array<int, kGestes> touches_{0x54, 0x59, 0x42};  // T, Y, B
    std::array<signed char, kEmplacements> montre_{};     // -1 : pas encore vu ; 0 : cache ; 1 : montre
    Ref couvert_{};                                       // celui dont au moins une arme est cachee
    std::vector<std::uint32_t> retirees_, relevees_, ratees_;
    std::deque<Tache> taches_;
    Tache tache_;
    Etape etape_ = Etape::Repos;
    std::string chemin_;
    std::size_t aLire_ = 0, tour_ = 0, tourBalles_ = 0;
    int redites_ = 0;  // les demandes refaites pour ses armes a lui, depuis que l'inventaire est coupe
    int pour_ = 0;                // 0 : les deux heros ; 1 : celui qu'il joue
    std::uint32_t promis_ = 0;    // l'inventaire coupe : a qui toutes les armes sont promises, a son tour
    std::set<std::uint32_t> rempli_;      // les heros dont le sac du jeu tient toute la liste
    std::vector<Versee> versees_;         // en train d'y entrer
    std::vector<std::uint32_t> jamais_;   // celles que le jeu n'a pas prises, dans cette partie
    std::map<std::uint32_t, std::vector<std::uint32_t>> avant_;  // par heros : son sac avant « Toutes les armes »
    std::map<std::uint32_t, bool> aNoter_;                       // celui dont ce sac reste a lire, a son tour ; vrai : deja agrandi avant le clic
    std::set<std::uint32_t> aVider_, butes_, elargis_;           // a ramener a son sac d'avant ; le jeu a refuse, dans cette partie ; sacs agrandis, dans cette partie
    std::vector<Rendue> rendues_;         // en train d'en sortir
    std::size_t envoi_ = 0, relecture_ = 0, rendue_ = 0;
    std::uint32_t versee_ = 0, rendre_ = 0, tenue_ = 0;  // le dernier envoi ; le dernier retrait ; l'arme qu'il tenait
    int passage_ = 0;
    bool grand_ = false, relu_ = false, demandee_ = false, entendu_ = false;
    std::array<int, 4> plein_{};     // par place : avec combien d'armes le jeu n'en a plus voulu ; 0 : pas encore vu
    std::uint32_t depuis_ = 0, debut_ = 0, demandeeA_ = 0, vouluA_ = 0, calmeA_ = 0, suiteA_ = 0, regardA_ = 0, montreA_ = 0, ecritA_ = 0;
    int montree_ = armes::kPistolets, ditesVoir_ = 0;
    bool actif_ = false, ecrit_ = true, chiffres_ = true, sale_ = false, change_ = true, langue_ = false, neuf_ = false, manquent_ = false;
};

}  // namespace trainer::hnh
