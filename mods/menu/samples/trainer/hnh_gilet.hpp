// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : le gilet pare-balles (inclus par trainer.hpp).
//
// Dans ce jeu, la protection n'est pas un objet du sac : c'est un vetement, et six jauges du personnage (la tete, le torse, les deux
// bras, les deux jambes ; aucune n'est la sante). Les deux heros n'ont que celle du torse, 150 au plus, et seulement quand ils portent
// une piece de la partie « armortorso » que le jeu marque comme une protection, elle ou un de ses parents (0x225380, 0x2255D0,
// 0x27A8B60). Il refait les jauges a chaque habillage, et celle qui s'ouvre est pleine (0xC65570). Donc : mettre un gilet s'il n'en
// porte pas, remplir la jauge, la relire, et ne dire que ce qui a ete relu.
//
// Lu dans le programme et dans la partie du 29 decembre 2026 : Lucia porte un gilet, 150 sur 150 ; Jason n'en porte pas, aucune jauge.
#pragma once
#include "hnh_look.hpp"
#include "hnh_objets.hpp"

namespace trainer::hnh {

class Gilet {
public:
    static constexpr int kTorse = 1;                                                 // sa place parmi les six jauges
    static constexpr std::uint32_t kPartie = 0xF8BB65BEu;                            // joaat("armortorso")
    static constexpr std::uint32_t kProtege = 0x002F77D9u, kTactique = 0x1868C65Du;  // l'etiquette qui compte ; joaat("tactical_armortorso")
    static constexpr std::uint32_t kHabit = 0xC2286F01u;                             // la sorte des vetements que le joueur peut avoir a lui
    static constexpr std::uint32_t kReglage = 0xA15C4005u;                           // joaat("standard_player_armour"), celui des deux heros
    static constexpr const char* kRefaire = "_0x3A50383585BB93AA";                   // (personnage, reglage) : refaire ses jauges
    static constexpr std::uint32_t kEntreLectures = 250, kInsister = 1000, kAttente = 4000;
    static constexpr std::size_t kEssais = 4;  // de gilets, si le jeu en refuse

    std::function<void(const std::string&)> dire, noter;
    std::function<bool(const char*)> existe;

    // Un gilet sur lui, et sa jauge pleine. S'il en porte deja un, seulement la jauge.
    void Mettre(Look& look, const Ref& ped, std::uint32_t maintenant) {
        if (Attends(look)) return;
        if (Remplir(ped)) { DireJauge(ped); return; }
        if (!look.Relever(ped) || !look.LireTout()) { dire(Tete() + Dit("pas encore prêt, réessaie dans un instant.", "not ready yet, try again in a moment.")); return; }
        ped_ = ped;
        const std::vector<std::uint32_t> marques = Marques();
        const Look::Piece* p = look.Porte(kPartie);
        if (p && Protege(look, marques, p->item)) { Attendre(maintenant); return; }  // il en porte un, mais sa jauge n'est pas ouverte
        gilets_ = LesGilets(look, marques);
        noter("trainer: gilet : " + std::to_string(gilets_.size()) + " possibles pour ce personnage");
        if (gilets_.size() > kEssais) gilets_.resize(kEssais);
        if (gilets_.empty()) { dire(Tete() + Dit("le jeu n'a pas de gilet prêt pour ce personnage. Réessaie ailleurs, ou plus tard.", "the game has no vest ready for this character. Try again elsewhere, or later.")); return; }
        Essayer(look, ped, maintenant);
    }

    void Enlever(Look& look, const Ref& ped, std::uint32_t maintenant) {
        if (Attends(look)) return;
        const Look::Piece* p = look.Relever(ped) ? look.Porte(kPartie) : nullptr;
        if (!p) { dire(Tete() + Dit("rien à enlever, tu n'en portes pas.", "nothing to take off, you are not wearing one.")); return; }
        Look::Swap s;
        s.part = kPartie;
        s.remove = p->item;
        etape_ = Etape::kHabillage;
        look.Patienter(Tete() + Dit("un instant…", "one moment…"), maintenant);
        look.Ensemble(ped, maintenant, {s}, [this](bool arrete, const std::vector<int>& refuses) {
            etape_ = Etape::kRien;
            if (!arrete) dire(Tete() + (refuses.empty() ? Dit("enlevé.", "taken off.") : Dit("le jeu ne veut pas l'enlever maintenant. Réessaie dans un instant.", "the game will not take it off now. Try again in a moment.")));
        });
    }

    // A chaque image, apres Look::Suite : le gilet suivant si le jeu a refuse, puis la jauge.
    void Suite(Look& look, const Ref& ped, std::uint32_t maintenant) {
        if (etape_ == Etape::kRien || etape_ == Etape::kHabillage) return;
        if (!Same(ped, ped_)) { etape_ = Etape::kRien; return; }  // l'autre heros joue : sa jauge ne dirait rien de celui-ci
        if (etape_ == Etape::kRefuse) {
            if (look.EnCours()) return;  // une autre ligne vient de demander un changement
            const std::string moment = PasLaPiece(look);
            if (gilets_.empty() || !moment.empty()) {
                etape_ = Etape::kRien;
                dire(Tete() + Dit("le jeu ne veut pas le mettre maintenant", "the game will not put it on now") + (moment.empty() ? std::string() : " (" + moment + ")") +
                     Dit(". Réessaie dans un instant.", ". Try again in a moment."));
            } else Essayer(look, ped, maintenant);
            return;
        }
        if (etape_ == Etape::kMis) Attendre(maintenant);
        if (maintenant - vu_ < kEntreLectures) return;
        vu_ = maintenant;
        const std::uint32_t attendu = maintenant - depuis_;
        if (Remplir(ped)) {
            etape_ = Etape::kRien;
            DireJauge(ped);
        } else if (!demande_ && attendu >= kInsister && existe && existe(kRefaire)) {
            demande_ = true;  // le jeu ne l'a pas ouverte de lui-meme : ses scripts la demandent ainsi
            shvi::nativedb::PED::_0x3A50383585BB93AA(ped, static_cast<std::int32_t>(kReglage));
            noter("trainer: gilet : la jauge du torse est demandee au jeu");
        } else if (attendu >= kAttente) {
            etape_ = Etape::kRien;
            dire(Tete() + Dit("il est mis, mais le jeu ne veut pas ouvrir la jauge de protection. Réessaie dans un instant.", "it is on, but the game will not open the protection meter. Try again in a moment."));
        }
    }
    bool EnCours() const { return etape_ != Etape::kRien; }

    // Les gilets qui protegent et qui vont a ce personnage : ceux qu'il peut avoir a lui d'abord, puis ceux des passants et de la police.
    static std::vector<std::uint32_t> LesGilets(const Look& look, const std::vector<std::uint32_t>& marques) {
        std::vector<std::uint32_t> siens, autres;
        for (const Look::Item& i : look.QuiLuiVont(kPartie))
            if (Protege(look, marques, i.item)) (objets::Sorte(i.item) == kHabit ? siens : autres).push_back(i.item);
        siens.insert(siens.end(), autres.begin(), autres.end());
        return siens;
    }

private:
    enum class Etape { kRien, kHabillage, kRefuse, kMis, kJauge };

    static std::string Tete() { return Dit("Gilet : ", "Body armour: "); }
    bool Attends(const Look& look) const {
        const bool oui = EnCours() || look.EnCours();
        if (oui) dire(Tete() + Dit("attends la fin du changement d'avant.", "wait for the last change to finish."));
        return oui;
    }
    // La jauge du torse au maximum. Faux : elle n'existe pas, il ne porte pas de gilet.
    static bool Remplir(const Ref& ped) {
        const float plein = A::VI_GET_PED_VITAL_MAX(ped, kTorse);
        if (!(plein > 0.0f)) return false;
        A::VI_SET_PED_VITAL(ped, plein, kTorse);
        return true;
    }
    void DireJauge(const Ref& ped) const {
        const long a = std::lround(A::VI_GET_PED_VITAL(ped, kTorse)), plein = std::lround(A::VI_GET_PED_VITAL_MAX(ped, kTorse));
        noter("trainer: gilet : jauge du torse " + std::to_string(a) + " sur " + std::to_string(plein));
        dire(Tete() + Dit("tu en portes un, protection ", "you are wearing one, protection ") + std::to_string(a) + Dit(" sur ", " of ") + std::to_string(plein) + ".");
    }
    // Pourquoi le jeu a refuse, quand le gilet n'y est pour rien (pas charge a temps, personnage pas affiche) : un autre n'irait pas mieux,
    // et chacun peut attendre le disque. Vide : c'est la piece, ou cette garde-robe ne le dit pas.
    template <class L> static std::string PasLaPiece(const L& look) {
        if constexpr (requires { look.DeLaPiece(0); look.Pourquoi(0); }) return look.DeLaPiece(0) ? std::string() : look.Pourquoi(0);
        else return {};
    }
    void Attendre(std::uint32_t maintenant) {
        etape_ = Etape::kJauge;
        demande_ = false;
        depuis_ = maintenant;
        vu_ = maintenant - kEntreLectures;
    }
    void Essayer(Look& look, const Ref& ped, std::uint32_t maintenant) {
        const Look::Piece* p = look.Porte(kPartie);
        Look::Swap s;
        s.part = kPartie;
        s.remove = p ? p->item : 0;
        s.add = gilets_.front();
        s.state = look.EtatDe(s.add);
        gilets_.erase(gilets_.begin());
        etape_ = Etape::kHabillage;  // avant l'appel : la reponse peut venir tout de suite
        look.Patienter(Tete() + Dit("un instant…", "one moment…"), maintenant);
        const bool parti = look.Ensemble(ped, maintenant, {s}, [this](bool arrete, const std::vector<int>& refuses) {
            etape_ = arrete ? Etape::kRien : refuses.empty() ? Etape::kMis : Etape::kRefuse;
        });
        if (!parti) etape_ = Etape::kRefuse;
    }
    // Les pieces de cette partie qui portent l'etiquette. Une seule lecture de la base ; les autres en heritent par leurs parents.
    static std::vector<std::uint32_t> Marques() {
        std::vector<garde::Etiquette> l(512);
        const int n = shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_LOOK_PART_TAGS"), kPartie, reinterpret_cast<std::uintptr_t>(&kProtege), 1,
                                                 reinterpret_cast<std::uintptr_t>(l.data()), static_cast<std::int32_t>(l.size()));
        l.resize(static_cast<std::size_t>(std::clamp(n, 0, static_cast<int>(l.size()))));
        std::vector<std::uint32_t> m;
        for (const garde::Etiquette& e : l)
            if (e.value == kTactique) m.push_back(e.item);
        return m;
    }
    static bool Protege(const Look& look, const std::vector<std::uint32_t>& marques, std::uint32_t item) {
        for (int n = 0; item && n < 8; ++n) {
            if (std::find(marques.begin(), marques.end(), item) != marques.end()) return true;
            const Look::Item* i = look.Trouver(item);
            item = i ? i->parent : 0;
        }
        return false;
    }

    Etape etape_ = Etape::kRien;
    bool demande_ = false;
    std::uint32_t depuis_ = 0, vu_ = 0;
    Ref ped_{};
    std::vector<std::uint32_t> gilets_;  // ceux qui restent a essayer
};

}  // namespace trainer::hnh
