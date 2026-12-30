// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : l'argent, les outils, les armes, les munitions et les deblocages du menu (inclus par trainer.hpp ; la liste :
// hnh_catalogue.hpp).
//
// Le travail se fait dans le noyau (src/games/gta6/hnh_objets.h), par les fonctions dont le jeu se sert lui-meme. Ici : les
// appels, ce que chaque refus veut dire, et la relecture apres chaque demande, car le jeu la traite un peu plus tard. Une seule
// demande d'argent a la fois : « mettre a » compte sur la somme lue. Un don d'argent qui n'arrive pas essaie l'autre facon tout
// seul, si le noyau la connait. Pendant une mission qui prete un autre sac, vide a la fin, rien ne s'ajoute : on le dit.
#pragma once
#include "hnh_catalogue.hpp"
#include "hnh_langue.hpp"

namespace trainer::hnh {

inline const char* Nom(const Entree& e) { return Dit(e.fr, e.en); }

// Les fonctions du noyau, telles quelles. Tout est borne la-bas ; ici rien ne plante, on lit le code rendu.
namespace objets {

// Ce que rendent Ajouter, Retirer, Mettre et Debloquer : les memes nombres que le noyau (un essai les compare).
enum : std::int32_t {
    kRienRecu = 0,  // ni oui ni non : le garde-fou en ligne, ou une faute du jeu (ecrite dans shvi.log)
    kFait = 1, kDeja = 2, kAutreJeu = -1, kPasDePersonnage = -2, kPasDInventaire = -3, kObjetInconnu = -4, kHorsBornes = -5, kRienARetirer = -6,
    kPasEnvoye = -7, kDeblocageInconnu = -8, kPasPret = -9, kPasParIci = -10, kSacPrete = -11,
};
enum : std::int32_t { kRefermer = 0, kOuvrir = 1, kRemettre = 0x100 };  // les souhaits d'un deblocage ; kRemettre | des bits lus avant
inline constexpr std::int32_t kBitOuvert = 2;                           // dans l'etat d'un deblocage
inline constexpr std::uint32_t kArgent = 0x7C407083u;                   // joaat("currency_cash")

inline const char* Raison(std::int32_t code) {
    switch (code) {
        case kFait: return Dit("c'est fait", "done");
        case kDeja: return Dit("c'est déjà le cas", "already so");
        case kAutreJeu: return Dit("ce n'est pas la version du jeu que je connais", "not the game version I know");
        case kPasDePersonnage: return Dit("pas de personnage", "no character");
        case kPasDInventaire: return Dit("ce personnage n'a pas de sac", "this character has no inventory");
        case kObjetInconnu: return Dit("le jeu ne connaît pas cet objet", "the game does not know this item");
        case kHorsBornes: return Dit("ce nombre n'est pas permis", "this number is not allowed");
        case kRienARetirer: return Dit("il n'y en a pas", "there is none");
        case kPasEnvoye: return Dit("plus de place, ou le jeu est occupé", "no room left, or the game is busy");
        case kDeblocageInconnu: return Dit("le jeu ne connaît pas ce déblocage", "the game does not know this unlock");
        case kPasPret: return Dit("le jeu n'a pas fini de charger", "the game is still loading");
        case kPasParIci: return Dit("cela ne se donne pas par ici", "not given this way");
        case kSacPrete: return Dit("cette mission te prête un autre sac, recommence quand elle est finie", "this mission lends you another bag, try again when it is over");
        default: return Dit("le jeu n'a pas répondu (voir shvi.log)", "the game did not answer (see shvi.log)");
    }
}
// Un refus qui se dit seul. Celui du sac prete a sa phrase entiere : rien n'est casse, il faut attendre la fin de la mission.
inline std::string Refus(const std::string& tete, std::int32_t code) {
    if (code == kSacPrete) return Dit("Cette mission te prête un autre sac : recommence quand elle est finie.", "This mission lends you another bag: try again when it is over.");
    return tete + Raison(code) + ".";
}

inline std::int32_t Ajouter(const Ref& ped, std::uint32_t objet, std::int32_t n) {
    return shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_ITEM_ADD"), ped.lo, ped.hi, objet, n);
}
inline std::int32_t Retirer(const Ref& ped, std::uint32_t objet, std::int32_t n) {  // plus que ce qu'il a : tout
    return shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_ITEM_REMOVE"), ped.lo, ped.hi, objet, n);
}
inline std::int32_t Mettre(const Ref& ped, std::uint32_t objet, std::int32_t n) {
    return shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_ITEM_SET"), ped.lo, ped.hi, objet, n);
}
inline std::int64_t Combien(const Ref& ped, std::uint32_t objet) {  // negatif : un code
    return shvi::invoke<std::int64_t>(shvi::sdk::EngineHash("HNH_ITEM_COUNT"), ped.lo, ped.hi, objet);
}
inline std::uint32_t Sorte(std::uint32_t objet) {  // 0 : ce n'est pas un objet pour le jeu
    return shvi::invoke<std::uint32_t>(shvi::sdk::EngineHash("HNH_ITEM_TYPE"), objet);
}
inline std::int32_t EtatDeblocage(std::uint32_t cle) {  // des bits, ou un code negatif
    return shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_UNLOCK_STATE"), cle);
}
inline std::int32_t Debloquer(std::uint32_t cle, std::int32_t souhait) {
    return shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_UNLOCK_SET"), cle, souhait);
}
// Le don direct d'une ARME (src/games/gta6/hnh_items.h) : le jeu y refuse tout le reste, l'argent compris. 1 demande, 0 refuse.
inline std::int32_t DonnerArme(const Ref& ped, std::uint32_t arme, std::int32_t n) {
    return shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_GIVE_ITEM"), ped.lo, ped.hi, arme, 0u, n);
}
// Combien d'armes de chaque sorte tient le sac de ce heros (src/games/gta6/hnh_sac.h) : 0 lire, 1 agrandir, 2 remettre les limites du jeu.
// `n` : neuf nombres, dont les longues [1], les armes de poing [2] et le corps a corps [5].
inline constexpr int kNombresDuSac = 9;
inline std::int32_t Limites(const Ref& ped, std::int32_t geste, std::int32_t* n) {
    return shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_BAG_LIMITS"), ped.lo, ped.hi, geste, reinterpret_cast<std::uintptr_t>(n), kNombresDuSac);
}

// La somme, par la fonction de script du jeu : elle a deja repondu juste en jeu, et ne passe pas par notre noyau.
inline std::int64_t Somme(const Ref& ped) {
    return A::_INVENTORY_GET_INVENTORY_ITEM_COUNT_WITH_ITEMID(A::_INVENTORY_GET_INVENTORY_ID_FROM_PED(ped), kArgent, false);
}
inline std::string Dollars(std::int64_t n) { return Mesure(static_cast<double>(n), 0, "$"); }
// Son sac : C0000006 a C0000008 sont ceux qu'une mission prete, vides a la fin.
inline std::uint32_t Sac(const Ref& ped) { return static_cast<std::uint32_t>(A::_INVENTORY_GET_INVENTORY_ID_FROM_PED(ped)); }
inline constexpr bool SacDeMission(std::uint32_t sac) { return sac - 0xC0000006u < 3; }
// Son portefeuille, cote noyau (src/games/gta6/hnh_portefeuille.h) : le plus qu'il peut contenir (0 ou moins : on ne sait pas), et la limite du
// jeu, a enlever ou a remettre.
inline constexpr std::int64_t kSansLimite = 999'999'999, kLimiteDuJeu = 20'000;  // les memes que le noyau (un essai les compare)
inline std::int64_t Maximum() { return shvi::invoke<std::int64_t>(shvi::sdk::EngineHash("HNH_WALLET_MAX")); }
inline std::int32_t Limite(bool sans) { return shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_WALLET_LIMIT"), sans ? 1 : 0); }
inline std::string Plein(std::int64_t max) { return Dit("Ton portefeuille est plein : ", "Your wallet is full: ") + Dollars(max) + Dit(" au plus", " at most"); }

// La deuxieme voie de l'argent : une somme sur une personne, que le joueur recoit en la depouillant. Le noyau la pose avec la
// fonction du jeu et la relit. SET_PED_MONEY et GET_PED_MONEY parlent d'une autre case, que le joueur ne recoit jamais.
inline std::int32_t PoserSur(const Ref& ped, const Ref& elle, std::int32_t n) {
    return shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_PED_MONEY_PUT"), ped.lo, ped.hi, elle.lo, elle.hi, n);
}
inline std::int32_t SurElle(const Ref& elle) { return shvi::nativedb::_UNNAMED::_0xFAEE8DE190FD4A1A(elle); }  // ce qu'elle donnerait ; -1 : rien a prendre
// Tout ce qu'il faut pour cette voie. Une seule absente, et le menu n'en parle pas.
inline constexpr const char* kVoieDuPassant[] = {"HNH_PED_MONEY_PUT", "_0xFAEE8DE190FD4A1A", "GET_ENTITY_COORDS", "DOES_ENTITY_EXIST", "IS_PED_HUMAN",
                                                 "IS_PED_DEAD_OR_DYING", "IS_ENTITY_A_MISSION_ENTITY"};

// Les cinq poches ou le jeu range l'argent, pour le journal. Un achat paie avec la premiere, sinon avec la troisieme : c'est ce qui
// dira si l'argent donne se depense.
inline std::string Poches(const Ref& ped) {
    static constexpr const char* kNoms[] = {"96F2DE61", "A1768710", "545AA73A", "3CC9BCDC", "060676CB"};
    std::int64_t v[6] = {};  // le numero du sac, puis les poches
    const std::int32_t n = shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_MONEY_POCKETS"), ped.lo, ped.hi, reinterpret_cast<std::uintptr_t>(v), 6);
    if (n < 6) return std::string("illisibles, ") + Raison(n);
    std::string s = "sac " + Code(static_cast<std::uint32_t>(v[0]));
    for (int k = 0; k < 5; ++k) s += std::string(", ") + kNoms[k] + " = " + std::to_string(v[k + 1]);
    return s + " ; pour payer : " + std::to_string(v[1] + v[3]);
}

// Les sortes d'objets qui se comptent (les memes que le noyau, relevees dans le jeu). Les soins sont parmi « a consommer » ; il n'y en
// a pas pour la protection : le gilet est un vetement (hnh_gilet.hpp).
inline constexpr std::uint32_t kSorteOutils = 0xF5E1198Bu, kSorteConsommable = 0x7C503D13u;
struct SorteConnue { std::uint32_t cle; const char* nom; };
inline constexpr SorteConnue kSortes[] = {{0xBE9763A8u, "argent"}, {0x125B4637u, "munitions"}, {kSorteOutils, "outils"}, {kSorteConsommable, "a consommer"}};
// Les objets d'une sorte que le jeu connait ; `n` : combien, ou un code negatif.
inline std::vector<std::uint32_t> Liste(std::uint32_t sorte, std::int32_t& n) {
    std::vector<std::uint32_t> l(4096);
    n = shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_ITEM_LIST"), sorte, reinterpret_cast<std::uintptr_t>(l.data()), static_cast<std::int32_t>(l.size()));
    l.resize(static_cast<std::size_t>(std::clamp(n, 0, static_cast<std::int32_t>(l.size()))));
    return l;
}

}  // namespace objets

class Objets {
public:
    enum class Geste { kAjouter, kRetirer, kMettre };
    // Relire une demande trois secondes au plus, toutes les demi-secondes ; un don arrive parfois plus tard ; l'argent mis sur un passant se
    // guette deux minutes.
    static constexpr std::uint32_t kPremiereLecture = 250, kDerniereLecture = 3000, kEntreEssais = 500, kDernierDon = 5000, kRelireOutils = 2000, kGuet = 120000;

    std::function<void(const std::string&)> dire, noter;
    std::function<bool(const char*)> existe;   // une fonction du jeu ou du noyau est-elle la ?
    std::function<std::vector<Ref>()> autour;  // les personnes a cote, la plus proche d'abord : vivantes, humaines, hors d'une mission

    // L'argent, une demande a la fois. Voie 1 : le sac du jeu ; tant que rien n'est parti on redemande, puis la somme dit si c'est arrive.
    // Voie 2, d'elle-meme quand la voie 1 n'a rien donne : la somme sur la personne la plus proche. Une demande partie n'est jamais refaite,
    // elle pourrait compter deux fois.
    void Argent(const Ref& ped, std::uint32_t maintenant, Geste geste, std::int32_t n) {
        if (Attends()) return;
        const std::int64_t s = objets::Somme(ped), voulu = geste == Geste::kAjouter ? n : geste == Geste::kRetirer ? -std::min<std::int64_t>(n, s) : n - s;
        // La place qui reste dans son portefeuille : ce qui n'y tient pas n'est pas attendu, et c'est dit.
        const std::int64_t max = Maximum(), place = max > 0 ? std::max<std::int64_t>(max - s, 0) : kPlaceInconnue;
        if (voulu > 0 && place == 0) { dire(objets::Plein(max) + Dit(". Rien n'a été ajouté.", ". Nothing was added.") + Cocher(max)); return; }
        argent_ = Demande{true, geste, n, objets::kFait, s, std::min(voulu, place), maintenant, maintenant, std::max<std::int64_t>(voulu - place, 0)};
        guet_.actif = false;
        qui_ = ped;
        argentVu_ = maintenant;
        NoterPoches(ped, "avant");
        Demander(ped, maintenant);
    }

    // La deuxieme voie, demandee par le joueur. A prendre en depouillant la personne.
    void ArgentDuPassant(const Ref& ped, std::uint32_t maintenant, std::int32_t n) {
        if (Attends()) return;
        if (const std::int64_t max = Maximum(); max > 0 && objets::Somme(ped) >= max) {  // depouiller n'y ajouterait rien non plus
            dire(objets::Plein(max) + Dit(". Tu ne pourrais pas prendre cette somme.", ". You could not take that money.") + Cocher(max));
            return;
        }
        const std::vector<Ref> pres = autour();
        if (pres.empty()) { dire(Tete() + Dit("personne à côté de toi. Approche-toi d'un passant, puis recommence.", "nobody near you. Get close to someone, then try again.")); return; }
        NoterPoches(ped, "avant");
        const std::int32_t rc = Poser(ped, maintenant, pres[0], n, false);
        if (rc == objets::kFait) dire(Tete() + objets::Dollars(n) + Dit(" sur la personne la plus proche. Dépouille-la.", " on the nearest person. Rob them."));
        else if (rc == objets::kPasEnvoye) dire(Tete() + Dit("cette personne n'a rien pris. Essaie avec une autre.", "this person took nothing. Try someone else."));
        else dire(objets::Refus(Tete(), rc));
    }

    // Donner des armes, ou des objets que le jeu range avec elles (jumelles, lampe...) ; puis regarder ce qui est arrive.
    void Armes(const Ref& ped, std::uint32_t maintenant, const std::vector<const Entree*>& quoi, std::int32_t n) {
        std::int32_t rc = 0;
        std::vector<Don> partis;
        for (const Entree* e : quoi) {
            const std::int32_t r = Donner(ped, e->cle, n);
            if (r == 1) partis.push_back({e->cle}); else rc = r;
        }
        const std::string nom = quoi.size() == 1 ? Nom(*quoi[0]) : Dit("Armes", "Weapons"), tete = nom + Dit(" : ", ": ");
        if (partis.empty() && rc == objets::kSacPrete) dire(objets::Refus(tete, rc));
        else if (partis.empty()) dire(tete + (rc == 0 ? Dit("le jeu a refusé.", "refused by the game.") : Dit("la demande n'est pas partie.", "the request was not sent.")));
        else if (quoi.size() == 1) dire(tete + Dit("demandé…", "asked…"));
        else dire(tete + std::to_string(partis.size()) + Dit(" demandées sur ", " asked of ") + std::to_string(quoi.size()) + "…");
        Attendre(ped, maintenant, nom, std::move(partis));
    }

    // Allumer ou eteindre un outil : son deblocage ; et si le jeu en fait aussi un objet du sac, l'objet avec. On ne dit « debloque » que si l'etat
    // relu le montre ; sinon on le relit trois secondes. Rend ce que la case montre : la demande tant qu'elle attend, puis ce que dit le jeu.
    bool Outil(const Ref& ped, std::uint32_t maintenant, const Entree& outil, bool oui) {
        const std::int32_t rc = oui ? Allumer(ped, outil.cle) : Eteindre(ped, outil.cle);
        const std::string tete = std::string(Nom(outil)) + Dit(" : ", ": ");
        std::erase_if(attendus_, [&](const Attendu& a) { return a.outil == &outil; });
        const bool la = EstLa(ped, outil.cle);
        if (la == oui && (oui || rc > 0)) dire(tete + (rc == objets::kDeja ? std::string(objets::Raison(rc)) : Devenu(outil.cle, oui)) + ".");
        else if (rc != objets::kFait && rc != objets::kPasEnvoye) dire(objets::Refus(tete, rc));
        else {
            attendus_.push_back({&outil, oui, false, maintenant});
            qui_ = ped;
            outilsVus_ = maintenant;
            dire(tete + Dit("demandé…", "asked…"));
            return oui;
        }
        return la;
    }
    void TousLesOutils(const Ref& ped, std::uint32_t maintenant) {
        Compte k;
        attendus_.clear();
        for (const Entree* e : Choix(Rang::kOutils, Voie::kDeblocage)) {
            const std::int32_t rc = Allumer(ped, e->cle);
            if (EstLa(ped, e->cle)) k.Ajoute(rc > 0 ? rc : objets::kDeja);
            else if (rc == objets::kFait || rc == objets::kPasEnvoye) attendus_.push_back({e, true, true, maintenant});
            else k.Ajoute(rc);
        }
        k.attendus = static_cast<int>(attendus_.size());
        qui_ = ped;
        outilsVus_ = maintenant;
        relu_ = false;  // les cases suivent tout de suite
        dire(k.Phrase(Dit("Outils", "Tools")));
    }

    // Ouvrir tout un groupe de deblocages ; ToutRemettre annule ce que ce menu a change depuis le lancement, rien d'autre.
    template <std::size_t N>
    void Groupe(const char* nom, const std::uint32_t (&cles)[N]) {
        Compte k;
        for (const std::uint32_t cle : cles) k.Ajoute(Regler(cle, objets::kOuvrir));
        // Apres la fermeture du jeu, plus rien ne dit ce que l'histoire a ouvert elle-meme : le menu ne referme donc que les siens, tant qu'il s'en souvient.
        dire(k.Phrase(nom) + (k.faits ? Dit(" Pour les refermer : « Remettre comme avant », avant de quitter le jeu.", " To lock them again: \"Put back as before\", before you quit the game.") : ""));
    }
    // Un deblocage vaut pour les deux heros ; un objet revient a celui qui l'a recu. Ce qui n'a pas pu se remettre attend la prochaine fois.
    void ToutRemettre() {
        if (traces_.empty()) {
            dire(Dit("Rien à remettre : ce menu n'a rien changé depuis le lancement, ou tout est déjà remis. Ce qu'il a débloqué une autre fois, il ne sait plus le refermer.",
                     "Nothing to put back: this menu changed nothing since the game started, or it is all back already. What it unlocked another time, it can no longer undo."));
            return;
        }
        const std::size_t avant = traces_.size();
        std::vector<Trace> restent;
        std::int32_t raison = objets::kFait;
        for (Trace t : traces_) {
            if (t.bits >= 0) {
                const std::int32_t rc = objets::Debloquer(t.cle, objets::kRemettre | (t.bits & 0xFF));
                if (rc == objets::kFait || rc == objets::kDeja) t.bits = -1; else raison = rc;
            }
            if (t.sac) {
                const std::int32_t rc = t.sac > 0 ? Reprendre(t) : objets::Ajouter(t.qui, t.cle, -t.sac);
                if (rc == objets::kFait || rc == objets::kRienARetirer || rc == objets::kDeja) t.sac = 0; else raison = rc;
            }
            if (t.bits >= 0 || t.sac) restent.push_back(t);
        }
        traces_ = restent;
        attendus_.clear();
        relu_ = false;
        dire(std::string(Dit("Remis comme avant : ", "Put back: ")) + std::to_string(avant - restent.size()) + Dit(" sur ", " of ") + std::to_string(avant) +
             (restent.empty() ? std::string() : Dit(" ; le reste : ", "; the rest: ") + std::string(objets::Raison(raison))) + ".");
    }

    // Une autre sauvegarde a pu se charger : ce qui etait note ne vaut plus. Le refermer lui prendrait ce que son histoire a ouvert.
    void Oublier() { traces_.clear(); }

    // Toutes les munitions au maximum de leur sorte : la fonction du jeu s'y arrete d'elle-meme.
    void Munitions(const Ref& ped) {
        const std::vector<const Entree*> sortes = Choix(Rang::kMunitions, Voie::kMunitions);
        for (const Entree* e : sortes) A::SET_PED_AMMO_BY_TYPE(ped, e->cle, 9999, 0);
        dire(std::string(Dit("Munitions : ", "Ammo: ")) + std::to_string(sortes.size()) + Dit(" sortes demandées au maximum.", " kinds asked to their maximum."));
    }

    // Remplir jusqu'au maximum du jeu : un outil, un soin, ou tous ceux qu'on sait nommer (jamais une sorte entiere, prise sans savoir).
    // Ce qu'il avait deja est garde, et ToutRemettre ne reprend que le reste.
    void Prendre(const Ref& ped, std::uint32_t maintenant, const std::string& nom, const std::vector<const Entree*>& quoi) {
        Compte k;
        std::int64_t a = 0;
        std::vector<Don> partis;
        for (const Entree* e : quoi) {
            a = objets::Combien(ped, e->cle);
            const auto n = static_cast<std::int32_t>(e->auPlus - std::clamp<std::int64_t>(a, 0, e->auPlus));
            const std::int32_t rc = a < 0 ? static_cast<std::int32_t>(a) : n ? objets::Ajouter(ped, e->cle, n) : objets::kDeja;
            if (rc == objets::kFait) {
                NoterSac(ped, e->cle, n, a);
                partis.push_back({e->cle, a, e->auPlus});
            }
            // Un outil a aussi son deblocage : les scripts du jeu le lisent (vu pour les cinq premiers). Deja ouvert ou absent : rien ne change.
            if (rc > 0 && e->rang == Rang::kOutils) Regler(e->cle, objets::kOuvrir);
            k.Ajoute(rc);
        }
        const std::string tete = nom + Dit(" : ", ": ");
        if (quoi.size() != 1) dire(k.Phrase(nom, true));
        else if (k.deja) dire(tete + Tas(a, quoi[0]->auPlus, true));
        else dire(k.faits ? tete + Dit("demandé…", "asked…") : objets::Refus(tete, k.raison));
        Attendre(ped, maintenant, nom, std::move(partis));
    }

    // Ce qu'il a sur lui, sorte par sorte, dans shvi.log, avec les codes de ce que ce menu ne sait pas encore nommer.
    void Ecrire(const Ref& ped) {
        int portes = 0;
        for (const objets::SorteConnue& s : objets::kSortes) {
            std::int32_t n = 0;
            const std::vector<std::uint32_t> liste = objets::Liste(s.cle, n);
            noter("trainer: objets, sorte " + std::string(s.nom) + " : " + (n < 0 ? std::string(objets::Raison(n)) : std::to_string(n) + " connus du jeu"));
            for (const std::uint32_t cle : liste) {
                const std::int64_t c = objets::Combien(ped, cle);
                if (c <= 0) continue;
                ++portes;
                const Entree* e = Connu(cle);
                noter("trainer:   " + Code(cle) + " x " + std::to_string(c) + (e ? std::string("  ") + e->fr : std::string()));
            }
        }
        dire(Dit("Objets : ", "Items: ") + std::to_string(portes) + Dit(" portés, écrits dans shvi.log.", " carried, written to shvi.log."));
    }

    // A chaque image : relire la somme, les dons et les outils apres une demande, et toutes les deux secondes ce que dit le jeu des outils
    // (une mission peut en debloquer un). Vrai quand les outils viennent d'etre relus.
    bool Suite(const Ref& ped, std::uint32_t maintenant) {
        if (!Same(ped, qui_)) {  // ce n'est plus le meme personnage : le sien ne dirait rien
            argent_.actif = guet_.actif = false;
            dons_.clear();
            attendus_.clear();
        }
        if (argent_.actif) SuivreArgent(ped, maintenant);
        if (guet_.actif && maintenant - guet_.vu >= kEntreEssais) SuivrePassant(ped, maintenant);
        if (!dons_.empty() && maintenant - donsVus_ >= kEntreEssais) RelireDons(ped, maintenant);
        bool relire = !relu_ || maintenant - quand_ >= kRelireOutils;
        if (!attendus_.empty()) {  // les cases gardent la demande tant qu'elle n'a pas sa reponse
            if (maintenant - outilsVus_ < kEntreEssais) return false;
            relire = SuivreOutils(ped, maintenant);
        }
        if (!relire) return false;
        relu_ = true;
        quand_ = maintenant;
        bool pret = false;
        outils_.clear();
        for (const Entree* e : Choix(Rang::kOutils, Voie::kDeblocage)) {
            const std::int32_t etat = objets::EtatDeblocage(e->cle);
            pret |= etat != objets::kPasPret;
            outils_.push_back(EstLa(ped, e->cle, etat) ? 1 : 0);
        }
        if (pret && !prouve_) Preuves(ped);
        return true;
    }
    bool ArgentEnCours() const { return argent_.actif; }  // une demande d'argent attend encore sa reponse
    // Le n-ieme outil a deblocage, tel que le jeu l'a dit la derniere fois.
    bool Ouvert(std::size_t n) const { return n < outils_.size() && outils_[n]; }

private:
    struct Demande {
        bool actif = false;
        Geste geste = Geste::kAjouter;
        std::int32_t n = 0, code = objets::kFait;
        std::int64_t avant = 0, voulu = 0;    // la somme lue ; de combien elle doit bouger
        std::uint32_t depuis = 0, essai = 0;  // debut de l'attente ; dernier essai
        std::int64_t trop = 0;                // ce qui ne tient pas dans son portefeuille
    };
    struct Guet {  // l'argent mis sur un passant : le joueur l'a-t-il pris ?
        bool actif = false, partie = false;  // partie : la demande de la voie 1 est partie, elle peut encore arriver
        Ref passant{};
        std::int32_t pose = 0;
        std::int64_t avant = 0;
        std::uint32_t depuis = 0, vu = 0;
    };
    struct Attendu {  // un outil demande, que l'etat lu ne montre pas encore
        const Entree* outil = nullptr;
        bool oui = false, tous = false;
        std::uint32_t depuis = 0;
    };
    // Ce que ce menu a change depuis le lancement, pour pouvoir le remettre.
    struct Trace {
        std::uint32_t cle = 0;
        std::int32_t bits = -1;  // l'etat d'avant du deblocage ; -1 : pas touche
        std::int32_t sac = 0;    // l'objet du meme nom : plus ce qui a ete ajoute, moins ce qui a ete retire
        Ref qui{};               // le personnage dont c'est le sac
        std::int64_t avant = 0;  // combien il en avait quand ce menu lui en a donne
    };
    struct Don {  // demande, pas encore relu
        std::uint32_t cle = 0;
        std::int64_t avant = 0;   // combien il en avait
        std::int32_t auPlus = 0;  // 0 : une arme
    };
    // Combien ont marche, et la raison des autres.
    struct Compte {
        int faits = 0, deja = 0, attendus = 0, non = 0;
        std::int32_t raison = objets::kFait;
        void Ajoute(std::int32_t rc) {
            if (rc == objets::kFait) ++faits;
            else if (rc == objets::kDeja) ++deja;
            else { ++non; raison = rc; }
        }
        std::string Phrase(const std::string& nom, bool objet = false) const {
            std::string s = nom + Dit(" : ", ": ") + std::to_string(faits) + (objet ? Dit(faits > 1 ? " demandés" : " demandé", " asked") : Dit(faits > 1 ? " débloqués" : " débloqué", " unlocked"));
            if (deja) s += ", " + std::to_string(deja) + (objet ? Dit(" déjà au maximum", " already at the maximum") : Dit(deja > 1 ? " l'étaient déjà" : " l'était déjà", " already were"));
            if (attendus) s += ", " + std::to_string(attendus) + Dit(attendus > 1 ? " demandés" : " demandé", " asked");
            if (non) s += ", " + std::to_string(non) + Dit(" non : ", " not: ") + objets::Raison(raison);
            return s + (attendus ? "…" : ".");
        }
    };

    static std::string Tete() { return Dit("Argent : ", "Cash: "); }
    static constexpr std::int64_t kPlaceInconnue = 1'000'000'000'000;
    std::int64_t Maximum() const { return existe && existe("HNH_WALLET_MAX") ? objets::Maximum() : 0; }  // 0 ou moins : on ne sait pas
    std::string Cocher(std::int64_t max) const {
        if (max >= objets::kSansLimite || !existe("HNH_WALLET_LIMIT")) return {};
        return Dit(" Coche « Argent sans limite ».", " Tick \"No money limit\".");
    }
    bool Attends() const {
        if (argent_.actif) dire(Tete() + Dit("attends, la demande d'avant n'est pas finie.", "wait, the last request is not over."));
        return argent_.actif;
    }
    bool VoieDuPassant() const {
        return autour && existe && std::all_of(std::begin(objets::kVoieDuPassant), std::end(objets::kVoieDuPassant), [this](const char* n) { return existe(n); });
    }
    void NoterPoches(const Ref& ped, const char* quand) const {
        if (existe && existe("HNH_MONEY_POCKETS")) noter(std::string("trainer: argent : poches ") + quand + " : " + objets::Poches(ped));
    }
    void Demander(const Ref& ped, std::uint32_t maintenant) {
        using namespace objets;
        const std::int32_t n = argent_.n;
        argent_.code = argent_.geste == Geste::kAjouter ? Ajouter(ped, kArgent, n) : argent_.geste == Geste::kRetirer ? Retirer(ped, kArgent, n) : Mettre(ped, kArgent, n);
        argent_.essai = maintenant;
        switch (argent_.code) {
            case kFait:  // partie : la somme a trois secondes pour bouger
                argent_.depuis = maintenant;
                dire(Tete() + (argent_.geste == Geste::kAjouter ? Dit("demandé, + ", "asked, + ") : argent_.geste == Geste::kRetirer ? Dit("demandé, - ", "asked, - ")
                                                                                                                              : Dit("demandé, mettre à ", "asked, set to ")) + Dollars(n) + "…");
                return;
            case kPasEnvoye: case kPasPret:  // rien n'est parti : redemander ne compte pas deux fois
                if (maintenant == argent_.depuis) dire(Tete() + Dit("le jeu est occupé, je réessaie…", "the game is busy, trying again…"));
                if (maintenant - argent_.depuis < kDerniereLecture) return;
                break;
            case kDeja: case kRienARetirer: case kHorsBornes: case kPasDePersonnage: case kSacPrete:  // l'autre voie n'y changerait rien
                argent_.actif = false;
                dire(Refus(Tete(), argent_.code));
                return;
            default: break;
        }
        Rattraper(ped, maintenant);
    }
    void SuivreArgent(const Ref& ped, std::uint32_t maintenant) {
        // Une pause ou un chargement : ce temps ne compte pas, sinon la deuxieme facon partirait alors que la premiere arrive encore.
        if (maintenant - argentVu_ > 500) argent_.depuis += maintenant - argentVu_;
        argentVu_ = maintenant;
        if (argent_.code != objets::kFait) {
            if (maintenant - argent_.essai >= kEntreEssais) Demander(ped, maintenant);
            return;
        }
        if (maintenant - argent_.depuis < kPremiereLecture) return;
        const bool fini = maintenant - argent_.depuis >= kDerniereLecture;
        const std::int64_t s = objets::Somme(ped), bouge = s - argent_.avant;
        if (bouge && (bouge > 0) == (argent_.voulu > 0)) {
            if (!fini && std::abs(bouge) < std::abs(argent_.voulu)) return;  // une partie seulement : la fin de l'attente le dira
            argent_.actif = false;
            Arrive(ped, "voie 1, le sac du jeu : elle a marche", argent_.avant, s, argent_.voulu, argent_.trop);
            return;
        }
        argent_.avant = s;  // dans l'autre sens, ce n'est pas nous : il a depense, ou gagne, entre-temps
        if (fini) Rattraper(ped, maintenant);
    }
    // La somme a bouge. Le jeu peut n'en prendre qu'une partie (0x2EB8270 : la place qui reste) : les deux nombres sont dits. `trop` : ce
    // qui ne tenait pas dans le portefeuille, en plus de `voulu`.
    void Arrive(const Ref& ped, const std::string& voie, std::int64_t avant, std::int64_t s, std::int64_t voulu, std::int64_t trop = 0) {
        const std::int64_t bouge = std::abs(s - avant), demande = std::abs(voulu) + trop;
        noter("trainer: argent : " + voie + ", de " + std::to_string(avant) + " a " + std::to_string(s) + (bouge < demande ? ", " + std::to_string(demande) + " demandes" : ""));
        NoterPoches(ped, "apres");
        std::string fin = ".";
        if (trop > 0 && bouge + trop >= demande)  // il est plein : le reste n'est alle nulle part
            fin = Dit(". Ton portefeuille est plein : ", ". Your wallet is full: ") + objets::Dollars(trop) + Dit(" n'ont pas pu entrer.", " did not fit.") + Cocher(Maximum());
        else if (bouge < demande)
            fin = (voulu > 0 ? Dit(" : le jeu n'a pris que ", ": the game only took ") : Dit(" : le jeu n'a enlevé que ", ": the game only removed ")) + objets::Dollars(bouge) +
                  Dit(" sur les ", " of the ") + objets::Dollars(demande) + Dit(" demandés.", " asked.");
        dire(Tete() + objets::Dollars(s) + Dit(" (avant : ", " (before: ") + objets::Dollars(avant) + ")" + fin);
    }
    // La voie 1 n'a rien change : le dire, et pour un don essayer la voie 2.
    void Rattraper(const Ref& ped, std::uint32_t maintenant) {
        argent_.actif = false;
        const std::int64_t s = objets::Somme(ped);
        noter("trainer: argent : voie 1, le sac du jeu : rien n'a change (" + std::to_string(s) + "), code " + std::to_string(argent_.code) + " : " + objets::Raison(argent_.code));
        NoterPoches(ped, "apres");
        const std::int64_t manque = argent_.geste == Geste::kAjouter ? argent_.n : argent_.geste == Geste::kMettre ? argent_.n - s : 0;
        const char* const encore = Dit(" ; réessaie dans un instant.", "; try again in a moment.");
        const std::int64_t max = Maximum();
        if (manque > 0 && max > 0 && s >= max) {  // rempli entre-temps : ni le jeu ni un passant n'y ajouterait rien
            dire(objets::Plein(max) + "." + Cocher(max));
            return;
        }
        if (manque <= 0) { dire(Tete() + Dit("rien n'a changé (", "nothing changed (") + objets::Dollars(s) + ")" + encore); return; }
        const std::string tete = Tete() + Dit("le don n'est pas passé, tu as toujours ", "the gift did not go through, you still have ") + objets::Dollars(s);
        if (!VoieDuPassant()) { dire(tete + encore); return; }  // pas de promesse : l'autre voie n'existe pas dans ce jeu
        const std::vector<Ref> pres = autour();
        const std::int32_t n = static_cast<std::int32_t>(std::min<std::int64_t>(max > 0 ? std::min(manque, max - s) : manque, 1'000'000'000));  // ce qui tient
        if (pres.empty()) dire(tete + Dit(" ; recommence près d'un passant, je mettrai la somme sur lui.", "; try again near someone, I will put the money on them."));
        else if (Poser(ped, maintenant, pres[0], n, argent_.code == objets::kFait) != objets::kFait)
            dire(tete + Dit(" ; la mettre sur un passant n'a pas marché non plus, réessaie près d'un autre.", "; putting it on someone did not work either, try again near someone else."));
        else dire(tete + Dit(" ; j'ai mis ", "; I put ") + objets::Dollars(n) + Dit(" sur la personne la plus proche : dépouille-la.", " on the nearest person: rob them."));
    }
    // La voie 2 : le noyau la relit tout de suite ; on la guette ensuite, pour savoir si le joueur a pris l'argent.
    std::int32_t Poser(const Ref& ped, std::uint32_t maintenant, const Ref& passant, std::int32_t n, bool partie) {
        const std::int32_t rc = objets::PoserSur(ped, passant, n);
        noter("trainer: argent : voie 2, sur un passant : " + std::to_string(n) +
              (rc == objets::kFait ? std::string(" poses") : " refuses par le jeu, code " + std::to_string(rc) + " : " + objets::Raison(rc)));
        if (rc != objets::kFait) return rc;
        qui_ = ped;
        guet_ = Guet{true, partie, passant, n, objets::Somme(ped), maintenant, maintenant};
        return rc;
    }
    // Prise : son argent a monte d'au moins la somme posee, ou son portefeuille est plein. Moins que cela, il l'a trouve ailleurs (18 $ sur
    // un autre passant, le 29 decembre), ou ramasse en plusieurs fois : on attend la suite.
    void SuivrePassant(const Ref& ped, std::uint32_t maintenant) {
        guet_.vu = maintenant;
        const std::int64_t s = objets::Somme(ped);
        const auto plein = [&] { const std::int64_t max = Maximum(); return max > 0 && s >= max; };
        if (s > guet_.avant && (s - guet_.avant >= guet_.pose || plein())) {
            guet_.actif = false;
            // Le jeu ne vide pas la fiche quand le joueur a pris la somme (0x333CAE0) : si la voie 1 etait partie, on ne peut pas trancher.
            const std::int32_t reste = A::DOES_ENTITY_EXIST(guet_.passant) ? objets::SurElle(guet_.passant) : -1;
            Arrive(ped, "voie 2, sur un passant : " + std::to_string(guet_.pose) + " poses, " + (guet_.partie && reste == guet_.pose ? "prise, ou la voie 1 en retard" : "prise") +
                            " (sur lui maintenant : " + std::to_string(reste) + ")", guet_.avant, s, 0);
        } else if (maintenant - guet_.depuis >= kGuet) guet_.actif = false;
        else guet_.avant = std::min(guet_.avant, s);  // il a depense entre-temps
    }

    // Par ou passe un don : une arme, et ce que le jeu range avec elles, par le don direct ; tout autre objet par le sac. C'est le jeu qui dit ce que c'est.
    static std::int32_t Donner(const Ref& ped, std::uint32_t cle, std::int32_t n) {
        return !A::IS_WEAPON_VALID(cle) && objets::Sorte(cle) ? objets::Ajouter(ped, cle, n) : objets::DonnerArme(ped, cle, n);
    }
    static bool Venu(const Ref& ped, const Don& d) {
        return objets::Combien(ped, d.cle) > d.avant || (!d.auPlus && A::HAS_PED_GOT_WEAPON(ped, d.cle, 0, false));
    }
    // « tu en as 10, c'est le maximum. » ou « tu en as 4 sur 10. »
    static std::string Tas(std::int64_t n, std::int32_t auPlus, bool deja = false) {
        return Dit(deja ? "tu en as déjà " : "tu en as ", deja ? "you already have " : "you have ") + std::to_string(n) +
               (n >= auPlus ? std::string(Dit(", c'est le maximum.", ", the maximum.")) : Dit(" sur ", " of ") + std::to_string(auPlus) + ".");
    }
    void Attendre(const Ref& ped, std::uint32_t maintenant, const std::string& nom, std::vector<Don> demandes) {
        dons_ = std::move(demandes);
        qui_ = ped;
        donsDepuis_ = donsVus_ = maintenant;
        donsTete_ = nom + Dit(" : ", ": ");
    }
    void RelireDons(const Ref& ped, std::uint32_t maintenant) {
        std::size_t la = 0;
        for (const Don& d : dons_) la += Venu(ped, d) ? 1 : 0;
        donsVus_ = maintenant;
        if (la < dons_.size() && maintenant - donsDepuis_ < kDernierDon) return;
        dire(donsTete_ + (dons_.size() > 1 ? std::to_string(la) + Dit(" dans le sac sur ", " carried of ") + std::to_string(dons_.size()) + "."
                          : la && dons_[0].auPlus ? Tas(objets::Combien(ped, dons_[0].cle), dons_[0].auPlus)
                          : la             ? std::string(Dit("dans le sac.", "carried."))
                                           : std::string(Dit("demandé, mais rien n'est arrivé dans le sac.", "asked, but nothing arrived in the bag."))));
        dons_.clear();
    }

    Trace& Note(std::uint32_t cle) {
        for (Trace& t : traces_)
            if (t.cle == cle) return t;
        traces_.push_back({cle});
        return traces_.back();
    }
    void NoterSac(const Ref& ped, std::uint32_t cle, std::int32_t n, std::int64_t avant = 0) {
        for (Trace& t : traces_)
            if (t.cle == cle && (!t.sac || Same(t.qui, ped))) {
                if (!t.sac) t.avant = avant;
                t.sac += n;
                t.qui = ped;
                return;
            }
        traces_.push_back({cle, -1, n, ped, avant});
    }
    // Reprendre ce que ce menu a donne, jamais ce qu'il avait avant : il a pu s'en servir depuis. Rien a reprendre : la question est
    // posee quand meme (« mettre a ce qu'il a »), car dans le sac prete par une mission il n'en a aucun, et le sien attend encore.
    static std::int32_t Reprendre(const Trace& t) {
        const std::int64_t n = objets::Combien(t.qui, t.cle), trop = std::min<std::int64_t>(t.sac, n - t.avant);
        if (n < 0) return static_cast<std::int32_t>(n);
        return trop > 0 ? objets::Retirer(t.qui, t.cle, static_cast<std::int32_t>(trop)) : objets::Mettre(t.qui, t.cle, static_cast<std::int32_t>(n));
    }
    std::int32_t Regler(std::uint32_t cle, std::int32_t souhait) {
        const std::int32_t bits = objets::EtatDeblocage(cle);
        const std::int32_t rc = objets::Debloquer(cle, souhait);
        if (rc == objets::kFait) {
            Trace& t = Note(cle);
            if (t.bits < 0) t.bits = std::max(bits, 0);  // il manquait : le jeu vient de le creer, ferme
        }
        return rc;
    }
    // Le deblocage, et l'objet si le jeu en fait aussi un : il faut les deux. Rend la premiere raison qui bloque.
    std::int32_t Allumer(const Ref& ped, std::uint32_t cle) {
        const std::int32_t rc = Regler(cle, objets::kOuvrir);
        if (rc <= 0 && rc != objets::kPasEnvoye) return rc;  // sans le deblocage, l'objet ne servirait a rien
        if (!objets::Sorte(cle) || objets::Combien(ped, cle) != 0) return rc;
        const std::int32_t don = objets::Ajouter(ped, cle, 1);
        if (don == objets::kFait) NoterSac(ped, cle, 1);
        return rc > 0 ? don : rc;
    }
    std::int32_t Eteindre(const Ref& ped, std::uint32_t cle) {
        std::int32_t rc = Regler(cle, objets::kRefermer);
        const std::int32_t n = objets::Sorte(cle) ? static_cast<std::int32_t>(std::min<std::int64_t>(objets::Combien(ped, cle), 9999)) : 0;
        if (n > 0 && objets::Retirer(ped, cle, n) == objets::kFait) {
            NoterSac(ped, cle, -n);
            rc = objets::kFait;
        }
        return rc;
    }
    // L'outil est-il la ? Debloque ; et dans le sac, si le jeu en fait aussi un objet.
    static bool EstLa(const Ref& ped, std::uint32_t cle, std::int32_t etat) {
        return etat > 0 && (etat & objets::kBitOuvert) && (!objets::Sorte(cle) || objets::Combien(ped, cle) > 0);
    }
    static bool EstLa(const Ref& ped, std::uint32_t cle) { return EstLa(ped, cle, objets::EtatDeblocage(cle)); }
    static std::string Devenu(std::uint32_t cle, bool oui) {
        const bool sac = objets::EtatDeblocage(cle) == objets::kDeblocageInconnu;  // jamais debloque : il n'y avait que l'objet
        return oui ? Dit("débloqué", "unlocked") : sac ? Dit("enlevé de ton sac", "taken away") : Dit("verrouillé", "locked");
    }
    // Vrai : plus rien a attendre, chaque reponse est dite.
    bool SuivreOutils(const Ref& ped, std::uint32_t maintenant) {
        outilsVus_ = maintenant;
        std::vector<Attendu> restent;
        bool tous = false;
        for (const Attendu& a : attendus_) {
            const bool fait = EstLa(ped, a.outil->cle) == a.oui;
            tous |= a.tous;
            if (!fait && maintenant - a.depuis < kDerniereLecture) restent.push_back(a);
            else if (!a.tous)
                dire(std::string(Nom(*a.outil)) + Dit(" : ", ": ") + (fait ? Devenu(a.outil->cle, a.oui) : Dit("demandé, mais rien n'a changé", "asked, but nothing changed")) + ".");
        }
        attendus_ = std::move(restent);
        if (!attendus_.empty()) return false;
        if (tous) {
            const std::vector<const Entree*> l = Choix(Rang::kOutils, Voie::kDeblocage);
            const auto n = std::count_if(l.begin(), l.end(), [&](const Entree* e) { return EstLa(ped, e->cle); });
            dire(std::string(Dit("Outils : ", "Tools: ")) + std::to_string(n) + Dit(n > 1 ? " débloqués sur " : " débloqué sur ", " unlocked of ") + std::to_string(l.size()) + ".");
        }
        return true;
    }
    // Une fois par partie, des lectures seulement : ce que le jeu dit de l'argent et des outils. C'est la preuve qui manque.
    void Preuves(const Ref& ped) {
        prouve_ = true;
        noter("trainer: preuve : argent " + Code(objets::kArgent) + " : sorte " + Code(objets::Sorte(objets::kArgent)) + ", il en a " +
              std::to_string(objets::Combien(ped, objets::kArgent)) + " (par le script " + std::to_string(objets::Somme(ped)) + "), est-ce une arme pour le jeu : " +
              (A::IS_WEAPON_VALID(objets::kArgent) ? "oui" : "non"));
        NoterPoches(ped, "au premier regard");
        for (const Entree* e : Choix(Rang::kOutils, Voie::kDeblocage))
            noter("trainer: preuve : " + std::string(e->en) + " " + Code(e->cle) + " : etat " + std::to_string(objets::EtatDeblocage(e->cle)) + ", sorte " +
                  Code(objets::Sorte(e->cle)) + ", il en a " + std::to_string(objets::Combien(ped, e->cle)));
        for (const Entree* e : Choix(Rang::kOutils, Voie::kArme))
            noter("trainer: preuve : " + std::string(e->en) + " " + Code(e->cle) + " : est-ce une arme pour le jeu : " + (A::IS_WEAPON_VALID(e->cle) ? "oui" : "non"));
    }

    Demande argent_;
    std::uint32_t argentVu_ = 0;  // la derniere image ou on l'a suivie
    Guet guet_;
    bool relu_ = false, prouve_ = false;
    Ref qui_{};
    std::uint32_t quand_ = 0, donsDepuis_ = 0, donsVus_ = 0, outilsVus_ = 0;
    std::vector<Don> dons_;
    std::string donsTete_;
    std::vector<Attendu> attendus_;
    std::vector<char> outils_;
    std::vector<Trace> traces_;
};

}  // namespace trainer::hnh
