// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : « Muscles » et « Graisse », deux curseurs, et « Figer ce corps » (inclus par trainer.hpp).
//
// Ce sont les reglages du jeu lui-meme, ceux qu'il donne a ses passants : une partie de la tenue pour le poids (« bodyshapeweight », 21 crans,
// de -1 a +1) et une pour les muscles (« bodyshapemuscle », 11 crans, de 0 a 1). Un cran ecrit la meme valeur sur douze reglages du corps, les
// memes pour un homme et pour une femme ; ni la tete, ni la peau, ni les habits n'y sont. Valeurs relues en partie le 29 decembre 2026.
// Un reglage du corps ne garde que la derniere piece de la tenue qui le touche (0x3997920), et le jeu range a la fin ce qu'on vient de mettre
// (0x1D8E120) : nos deux pieces passent donc devant celles de la carrure. Une carrure choisie apres coup passe devant elles : on les enleve.
// Un reglage par heros, garde sur le disque avec ce qu'il portait avant. « Figer » : le jeu l'a rhabille, on remet ce corps, trois essais.
#pragma once
#include <utility>

#include "hnh_james.hpp"

namespace trainer::hnh {

inline constexpr std::uint32_t kCorpsDeLucia = 0x9D40F390u;  // lu dans une vraie partie, comme celui de Jason

class Silhouette {
public:
    enum { Graisse, Muscles, Carrure, kMorceaux };  // les deux curseurs, puis le corps lui-meme, que « Figer » tient aussi
    static constexpr int kCurseurs = 2, kRien = -100, kEssais = 3;
    static constexpr std::uint32_t kParties[kMorceaux] = {kGraisse, kMuscles, kCorps};
    // Apres un chargement, le jeu finit d'habiller le heros ; ensuite un regard par seconde ; et un corps tenu dix secondes a pris.
    static constexpr std::uint32_t kDebut = 5000, kRegard = 1000, kTenu = 10000;
    static constexpr std::array<std::uint32_t, 21> kCransGraisse = {
        0x810AE21Cu, 0x1BD112A7u, 0x271CACA6u, 0x16828A7Au, 0x87C37056u, 0x4F4DFE20u, 0x36FAD0FEu, 0x975690C4u, 0xEDEC524Eu, 0x2DBD62D3u, 0x00CC9F4Bu,
        0x029A864Cu, 0xC8679107u, 0x6624CB13u, 0xC0177E17u, 0x656A50C6u, 0xDB2F3AF2u, 0x4F4EA24Fu, 0x31C1E632u, 0x14E8A1E0u, 0x5FA94A74u};
    static constexpr std::array<std::uint32_t, 11> kCransMuscles = {
        0x53F4F9B8u, 0x900F9E51u, 0x75D96B01u, 0xD1812C67u, 0xF63C6E35u, 0xB452EB93u, 0xA1264612u, 0xB94A92DFu, 0xB49B8869u, 0xC9E0B64Bu, 0xDBAE3055u};
    // D'ou partent les curseurs quand rien n'est regle : le cran le plus proche de chaque carrure du jeu (moyenne de ses douze reglages).
    struct Depart { std::uint32_t corps; int crans[kCurseurs]; };
    static constexpr Depart kDeparts[] = {
        {kCorpsDeJason, {-1, 2}}, {kCorpsDeLucia, {1, 0}}, {0xD88FE72Du, {3, 2}}, {0xBE8672B5u, {1, 2}}, {0xAC77002Eu, {1, 1}}, {0xBE097CA3u, {1, 4}},
        {0x01B58F25u, {0, 5}}, {0x154286CDu, {0, 3}}, {0x8595C4C1u, {-1, 4}}, {0xD6304F1Eu, {1, 3}}, {0x4515B980u, {-1, 4}}, {0x4EEC8703u, {0, 6}},
        {0x60B2AA8Fu, {0, 6}}, {0x4F23A9D1u, {0, 6}}, {0x29A6278Bu, {4, 0}}, {0x0493F95Du, {2, 0}}, {0x22A15897u, {3, 0}}, {0xD3DD051Du, {2, 1}},
        {0xE3213548u, {1, 2}}, {0x595DFCFCu, {0, 4}}, {0x7A9CF563u, {1, 3}}, {0xC7AC1E45u, {1, 0}}, {0xC91CE06Du, {-3, 1}}, {0xF8BE3FAFu, {-1, 1}}};

    std::function<void(const std::string&)> dire, noter;
    std::function<bool()> occupe;
    std::function<std::uint32_t()> quiJoue;
    std::function<void()> prevenir;  // un changement du corps part : « Toujours cette allure » ne doit pas prendre les habits du moment pour les siens

    static constexpr int Bas(int k) { return k == Graisse ? -10 : 0; }
    static constexpr int Haut(int) { return 10; }
    static std::uint32_t PieceDe(int k, int cran) {
        const std::size_t i = static_cast<std::size_t>(std::clamp(cran, Bas(k), Haut(k)) - Bas(k));
        return k == Graisse ? kCransGraisse[i] : kCransMuscles[i];
    }
    static int Cran(int k, std::uint32_t item) {  // kRien : ce n'est pas un des notres
        for (int c = Bas(k); item && c <= Haut(k); ++c)
            if (PieceDe(k, c) == item) return c;
        return kRien;
    }
    template <class T> static auto& En(T& t, int k) { return t[static_cast<std::size_t>(k)]; }
    static const char* Nom(int k) { return k == Graisse ? Dit("Graisse", "Fat") : k == Muscles ? "Muscles" : Dit("Carrure", "Build"); }

    // Ce que montrent les lignes du menu pour le heros joue.
    bool TakeDirty() { const bool d = change_; change_ = false; return d; }
    int Montre(int k) const { return En(montre_, k); }
    bool Fige() const { const Reglage* r = Sien(); return r && r->fige; }
    std::uint32_t HerosLu() const { return qui_; }
    void SuspendreChoix() { attend_.fill(kRien); }
    bool EssaiPossible() const {
        return Sien() && !Fige() && !enlever_ && Voulu(Graisse) == kRien && Voulu(Muscles) == kRien;
    }
    void DebutEssai() { essai_ = true; }
    void AnnulerEssai(bool retour) {
        if (!essai_) return;
        attend_.fill(kRien);
        if (!retour) essai_ = false;
    }

    // Un curseur : mis tout de suite, ou des que le changement en cours est fini. Seule la derniere valeur compte.
    void Choisir(const Look& l, const Ref& ped, int k, int cran) {
        change_ = true;  // la ligne repart de ce qu'il porte si rien ne se fait
        if (!Pret(l, ped)) return;
        if (!Look::Connu(PieceDe(k, cran))) {
            dire(std::string(Nom(k)) + Dit(" : cette valeur n'est pas dans cette version du jeu.", ": this value is not in this version of the game."));
            return;
        }
        En(attend_, k) = std::clamp(cran, Bas(k), Haut(k));
        Encore();
        Lignes(l);
    }

    void Figer(Look& l, const Ref& ped, bool on) {
        change_ = true;
        Reglage* r = Sien();
        if (!on) {  // il garde ce corps, jusqu'a ce que le jeu en decide autrement
            if (!r || !r->fige) return;
            r->fige = false;
            Ecrire();
            return;
        }
        if (!Pret(l, ped) || r->fige) return;
        if (!l.EnCours()) l.Relever(ped);
        Retenir(l, ped, *r);
        for (int k = 0; k < kMorceaux; ++k) Garder(*r, k, l.Porte(kParties[k]));
        for (int k = 0; k < kCurseurs; ++k)
            if (const int c = Voulu(k); c != kRien) En(r->garde, k) = {PieceDe(k, c), Look::kBase, kParties[k]};
        r->fige = true;
        Encore();
        const std::string fait = Dit("Corps figé : le jeu n'y touche plus. Jason et Lucia ont chacun le leur.", "Body frozen: the game leaves it alone. Jason and Lucia each have their own.");
        dire(Ecrire() ? fait : fait + Dit(" Mais il n'a pas pu être écrit sur le disque.", " But it could not be written to disk."));
    }

    // Rend le corps que le jeu lui avait donne : sa carrure, sans graisse ni muscles ajoutes. La case se decoche.
    void CommeAvant(Look& l, const Ref& ped, std::uint32_t now) {
        change_ = true;
        if (!Pret(l, ped)) return;
        if (l.EnCours()) { dire(Dit("Corps : attends d'abord la fin du changement en cours.", "Body: wait for the current change to finish first.")); return; }
        l.Relever(ped);
        Reglage& r = *Sien();
        Retenir(l, ped, r);
        attend_.fill(kRien);
        r.fige = false;
        std::vector<Look::Swap> s;
        for (int k = kMorceaux - 1; k >= 0; --k) {  // la carrure d'abord : les deux autres se rangent apres elle
            const Look::Piece& a = En(r.avant, k);
            const Look::Piece* p = l.Porte(kParties[k]);
            if ((p ? p->item : 0) != a.item) s.push_back({kParties[k], p ? p->item : 0, a.item, a.state, k});
        }
        if (s.empty()) {
            r = Reglage{};
            Ecrire();
            dire(Dit("Corps : rien à remettre, c'est déjà le tien.", "Body: nothing to put back, it is already yours."));
            return;
        }
        Ecrire();
        Lancer(l, ped, now, std::move(s), Retour);
    }

    // Le joueur vient de demander une carrure de la liste, ou la sienne : c'est elle qu'il veut voir.
    void NouvelleCarrure(const Look& l) {
        const Look::Piece* p = l.Porte(kCorps);
        adopte_ = l.EnCours();
        carrure_ = p ? p->item : 0;
    }

    // Le fichier : « HEROS fige 1 », « HEROS avant PARTIE PIECE ETAT » (ce qu'il portait avant), « HEROS garde PARTIE PIECE ETAT » (le corps fige).
    // PIECE 0 : rien. Une ligne absurde est laissee de cote.
    void Ouvrir(std::string chemin) {
        chemin_ = std::move(chemin);
        reglages_ = {};
        change_ = true;
        std::FILE* f = std::fopen(chemin_.c_str(), "rb");
        if (!f) return;
        char b[128];
        while (std::fgets(b, sizeof(b), f)) {
            char qui[8] = {}, quoi[8] = {};
            unsigned part = 0, item = 0, etat = 0;
            const int n = std::sscanf(b, "%7s %7s %8x %8x %8x", qui, quoi, &part, &item, &etat);
            const std::string heros = qui, mot = quoi;
            if (n < 3 || (heros != kHeros[0].nom && heros != kHeros[1].nom)) continue;
            Reglage& r = reglages_[heros == kHeros[0].nom ? 0 : 1];
            if (mot == "fige") r.fige = part == 1;
            const int k = static_cast<int>(std::find(std::begin(kParties), std::end(kParties), part) - std::begin(kParties));
            if (n != 5 || k == kMorceaux) continue;
            if (mot == "avant") {
                En(r.avant, k) = {item, etat, part};
                En(r.vu, k) = true;
            } else if (mot == "garde" && (k == Carrure || !item || Cran(k, item) != kRien)) {
                En(r.garde, k) = {item, etat, part};
                En(r.lue, k) = true;
            }
        }
        std::fclose(f);
        for (Reglage& r : reglages_) {  // sans savoir quoi garder, ni ce qu'il y avait avant, on ne tient rien
            const bool entier = std::all_of(r.vu.begin(), r.vu.end(), [](bool v) { return v; });
            if (!entier) r = Reglage{};
            else if (!r.lue[Graisse] || !r.lue[Muscles]) r.fige = false;
        }
    }

    // A chaque image, apres Look::Suite.
    void Suite(Look& l, const Ref& ped, std::uint32_t now) {
        if (!Same(ped, ped_)) {  // un autre personnage, ou le meme que le jeu a refait
            ped_ = ped;
            depuis_ = quiVu_ = 0;
            connu_ = notre_ = adopte_ = enlever_ = abandon_ = essai_ = false;
            essais_ = 0;
            attend_.fill(kRien);
            enRoute_.fill(kRien);
            faits_ = l.Faits();
        }
        if (!l.Lu(ped)) return;
        if (!depuis_) depuis_ = now ? now : 1;
        if (!quiVu_ || now - quiVu_ >= 500) {
            quiVu_ = now ? now : 1;
            const std::uint32_t q = Personnage(l, ped);
            if (q != qui_) {
                qui_ = q;
                connu_ = false;
                attend_.fill(kRien);
                change_ = true;
            }
        }
        Reglage* r = Sien();
        if (!r) return;
        if (!connu_) {
            connu_ = true;
            Rappeler(l, ped, *r);
            Lignes(l);
        }
        if (faits_ != l.Faits()) {  // un changement vient de finir, le notre ou celui d'une autre ligne du menu
            faits_ = l.Faits();
            regarde_ = now;  // la demande vient de tout reposer
            if (l.ToutRemis()) {
                // Rétablir la silhouette de l'essayage ne doit pas écraser le
                // fichier du mode solo, même si seul un vêtement a changé.
                if (essai_) essai_ = false;
                else { *r = Reglage{}; Ecrire(); }
            } else if (adopte_ && !notre_) Adopter(l, *r);
            notre_ = adopte_ = false;
            change_ = true;
            Lignes(l);
        }
        if (l.EnCours()) return;
        const bool demande = attend_[Graisse] != kRien || attend_[Muscles] != kRien || enlever_;
        const bool garde = r->vu[Graisse] && now - depuis_ >= kDebut && now - regarde_ >= kRegard;  // sinon il n'y a touche a rien
        if ((!demande && !garde) || (occupe && occupe()) || Mort(ped)) return;
        regarde_ = now;
        if (demande) Appliquer(l, ped, now, *r);
        else Regarder(l, ped, now, *r);
    }

private:
    enum Sorte { Choix, Garde, Retour };  // pourquoi ce changement part
    struct Heros { std::uint32_t cle; const char* nom; std::uint32_t corps; };
    static constexpr Heros kHeros[2] = {{kJason, "jason", kCorpsDeJason}, {kLucia, "lucia", kCorpsDeLucia}};
    struct Reglage {
        bool fige = false, dit = false;
        std::array<bool, kMorceaux> vu{}, lue{};              // « avant » est su ; « garde » a ete lue sur le disque
        std::array<Look::Piece, kMorceaux> avant{}, garde{};  // ce qu'il portait avant qu'on y touche ; ce que « Figer » tient (0 : rien)
    };
    Reglage* Sien() { return qui_ == kJason ? &reglages_[0] : qui_ == kLucia ? &reglages_[1] : nullptr; }
    const Reglage* Sien() const { return const_cast<Silhouette*>(this)->Sien(); }
    int Voulu(int k) const { return En(attend_, k) != kRien ? En(attend_, k) : En(enRoute_, k); }
    void Encore() { essais_ = 0; abandon_ = false; }

    // Ce que dit le jeu ; sinon la carrure portee, celle d'avant si le joueur en a change. 0 : ni Jason ni Lucia, ou on ne sait pas.
    std::uint32_t Personnage(const Look& l, const Ref& ped) const {
        const std::uint32_t q = quiJoue ? quiJoue() : 0;
        if (q == kJason || q == kLucia) return q;
        Look::Piece avant;
        const Look::Piece* c = l.Porte(kCorps);
        const std::uint32_t corps = l.Dorigine(ped, kCorps, avant) ? avant.item : c ? c->item : 0;
        for (const Heros& h : kHeros) if (corps == h.corps) return h.cle;
        return 0;
    }
    // Mort, le jeu va le refaire : on n'y touche pas. Sa reponse ne compte que s'il a deja dit « vivant ».
    bool Mort(const Ref& ped) {
        const bool m = shvi::native_exists("IS_ENTITY_DEAD") && shvi::nativedb::all::IS_ENTITY_DEAD(ped);
        vivant_ = vivant_ || !m;
        return m && vivant_;
    }
    bool Pret(const Look& l, const Ref& ped) const {
        if (!l.Lu(ped) || !Same(ped, ped_)) dire(Dit("Corps : pas encore prêt, attends d'être dans la partie.", "Body: not ready yet, wait until you are in the game."));
        else if (!Sien()) dire(Dit("Corps : joue d'abord Jason ou Lucia.", "Body: play as Jason or Lucia first."));
        else if (occupe && occupe()) dire(Dit("Corps : attends d'abord la fin de la cinématique ou du chargement.", "Body: wait for the cutscene or the loading to finish first."));
        else return true;
        return false;
    }

    static void Garder(Reglage& r, int k, const Look::Piece* p) { En(r.garde, k) = p ? *p : Look::Piece{0, 0, kParties[k]}; }
    // Ce qu'il portait avant qu'on y touche, une fois pour toutes : « Corps d'avant » le rend, meme dans une autre partie.
    static void Retenir(const Look& l, const Ref& ped, Reglage& r) {
        for (int k = 0; k < kMorceaux; ++k) {
            if (En(r.vu, k)) continue;
            Look::Piece a;
            const Look::Piece* p = l.Porte(kParties[k]);
            En(r.avant, k) = l.Dorigine(ped, kParties[k], a) ? a : p ? *p : Look::Piece{0, 0, kParties[k]};
            En(r.vu, k) = true;
        }
    }
    // Le jeu l'a charge, ou refait, avec un corps mis par ce menu : « Tout comme avant » doit savoir ce qu'il y avait la.
    static void Rappeler(Look& l, const Ref& ped, const Reglage& r) {
        for (int k = 0; k < kMorceaux; ++k) {
            const Look::Piece* p = l.Porte(kParties[k]);
            if (!En(r.vu, k) || !p || p->item == En(r.avant, k).item) continue;
            if (k == Carrure ? p->item == En(r.garde, k).item : Cran(k, p->item) != kRien) l.Supposer(ped, En(r.avant, k));
        }
    }
    void Lignes(const Look& l) {
        const Look::Piece* c = l.Porte(kCorps);
        const std::uint32_t corps = c ? c->item : qui_ == kLucia ? kCorpsDeLucia : kCorpsDeJason;
        for (int k = 0; k < kCurseurs; ++k) {
            const Look::Piece* p = l.Porte(kParties[k]);
            int v = Voulu(k);
            if (v == kRien && p) v = Cran(k, p->item);
            for (const Depart& d : kDeparts)
                if (v == kRien && d.corps == corps) v = d.crans[k];
            if (v == kRien) v = 0;
            change_ = change_ || En(montre_, k) != v;
            En(montre_, k) = v;
        }
    }

    void Appliquer(Look& l, const Ref& ped, std::uint32_t now, Reglage& r) {
        l.Relever(ped);  // le jeu a pu le rhabiller depuis la derniere lecture
        if (!essai_) Retenir(l, ped, r);
        std::vector<Look::Swap> s;
        for (int k = kCurseurs - 1; k >= 0; --k) {
            const Look::Piece* p = l.Porte(kParties[k]);
            const std::uint32_t porte = p ? p->item : 0;
            const int c = std::exchange(En(attend_, k), kRien);
            if (c == kRien) {  // l'autre curseur : il s'enleve avec une nouvelle carrure, et repasse devant si le jeu en a mis une par-dessus
                if (enlever_ && porte) s.push_back({kParties[k], porte, 0, 0, k});
                else if (porte && !Devant(l.LesPieces(), k)) s.push_back({kParties[k], porte, porte, p->state, k});
                continue;
            }
            const std::uint32_t item = PieceDe(k, c);
            if (r.fige) En(r.garde, k) = {item, Look::kBase, kParties[k]};
            if (porte == item && Devant(l.LesPieces(), k)) continue;
            En(enRoute_, k) = c;
            s.push_back({kParties[k], porte, item, Look::kBase, k});
        }
        const Sorte pourquoi = enlever_ ? Garde : Choix;
        enlever_ = false;
        if (!essai_) Ecrire();
        if (s.empty()) Lignes(l);
        else Lancer(l, ped, now, std::move(s), pourquoi);
    }

    // Une carrure choisie dans la liste passe devant nos deux pieces : elles ne se verraient plus, on les enleve, et « Figer » la suit.
    void Adopter(const Look& l, Reglage& r) {
        const Look::Piece* p = l.Porte(kCorps);
        if ((p ? p->item : 0) == carrure_) return;  // le jeu n'en a pas voulu
        Encore();
        if (r.fige) {
            Garder(r, Carrure, p);
            for (int k = 0; k < kCurseurs; ++k) Garder(r, k, nullptr);
            Ecrire();
        }
        enlever_ = l.Porte(kGraisse) || l.Porte(kMuscles);
    }

    // Cette piece l'emporte-t-elle sur la carrure ? Oui si elle est apres elle dans la tenue.
    static bool Devant(const std::vector<Look::Piece>& w, int k) {
        std::size_t moi = w.size(), corps = 0;
        for (std::size_t i = 0; i < w.size(); ++i) {
            if (w[i].part == kParties[k]) moi = i;
            if (w[i].part == kCorps) corps = i + 1;
        }
        return moi < w.size() && moi + 1 > corps;
    }
    // Une fois par seconde, des que le joueur a touche a ce corps : la ligne suit ce qu'il porte. Fige : le jeu l'a-t-il change ? Trois essais,
    // puis on le dit et on n'insiste plus.
    void Regarder(Look& l, const Ref& ped, std::uint32_t now, const Reglage& r) {
        if (!l.Relever(ped)) return;
        Lignes(l);
        if (!r.fige || abandon_) return;
        std::vector<Look::Swap> s;
        bool carrure = false;  // elle va se ranger a la fin : les deux autres apres elle
        for (int k = kMorceaux - 1; k >= 0; --k) {
            const Look::Piece& g = En(r.garde, k);
            const Look::Piece* p = l.Porte(kParties[k]);
            const std::uint32_t porte = p ? p->item : 0;
            if (k == Carrure && !g.item) continue;                 // il n'en portait pas : celle du jeu reste
            if (g.item && g.item != porte && !Look::Connu(g.item)) continue;  // pas la pour l'instant : on attend
            const bool change = g.item != porte;
            if (k == Carrure) carrure = change;
            else if (!change && g.item && (carrure || !Devant(l.LesPieces(), k))) { s.push_back({kParties[k], porte, porte, g.state, k}); continue; }
            if (change) s.push_back({kParties[k], porte, g.item, g.state, k});
        }
        if (s.empty()) {
            if (now - mis_ >= kTenu) essais_ = 0;
            return;
        }
        if (++essais_ > kEssais) {
            abandon_ = true;
            dire(Dit("Corps : le jeu refuse de le garder. Trois essais, je n'insiste plus. Bouge un curseur pour réessayer.",
                     "Body: the game refuses to keep it. Three tries, no more. Move a slider to try again."));
            return;
        }
        mis_ = now;
        noter("trainer: corps fige : le jeu l'a change, essai " + std::to_string(essais_));
        Lancer(l, ped, now, std::move(s), Garde);
    }

    void Lancer(Look& l, const Ref& ped, std::uint32_t now, std::vector<Look::Swap> s, Sorte pourquoi) {
        notre_ = true;
        if (l.Ensemble(ped, now, std::move(s), [this, &l, pourquoi](bool arrete, const std::vector<int>& refuses) { Fini(l, arrete, refuses, pourquoi); })) {
            if (prevenir) prevenir();
            return;
        }
        notre_ = false;
        enRoute_.fill(kRien);
    }
    void Fini(const Look& l, bool arrete, const std::vector<int>& refuses, Sorte pourquoi) {
        enRoute_.fill(kRien);
        change_ = true;
        Reglage* r = Sien();
        if (arrete || !r) return;
        std::string non;
        for (int g : refuses)
            if (g >= 0 && g < kMorceaux) non += (non.empty() ? "" : ", ") + std::string(Nom(g)) + " (" + l.Pourquoi(g) + ")";
        if (!non.empty()) {
            if (pourquoi != Garde) dire(Dit("Corps : le jeu ne l'a pas mis : ", "Body: the game did not put it on: ") + non + Dit(". Réessaie dans un instant.", ". Try again in a moment."));
            return;
        }
        if (pourquoi == Retour) {
            *r = Reglage{};
            Ecrire();
            dire(Dit("Corps : remis comme avant.", "Body: back as before."));
        } else if (!essai_ && pourquoi == Choix && !r->fige && !r->dit) {  // une fois par personnage
            r->dit = true;
            dire(Dit("C'est changé. Coche « Figer ce corps » pour que le jeu n'y touche plus.", "Changed. Tick \"Freeze this body\" to keep it."));
        }
    }

    bool Ecrire() const {
        if (chemin_.empty()) return false;
        std::FILE* f = std::fopen(chemin_.c_str(), "wb");
        if (!f) return false;
        for (std::size_t h = 0; h < reglages_.size(); ++h) {
            const Reglage& r = reglages_[h];
            if (!r.vu[Graisse]) continue;
            if (r.fige) std::fprintf(f, "%s fige 1\n", kHeros[h].nom);
            for (int k = 0; k < kMorceaux; ++k) {
                std::fprintf(f, "%s avant %08X %08X %08X\n", kHeros[h].nom, kParties[k], En(r.avant, k).item, En(r.avant, k).state);
                if (r.fige) std::fprintf(f, "%s garde %08X %08X %08X\n", kHeros[h].nom, kParties[k], En(r.garde, k).item, En(r.garde, k).state);
            }
        }
        return std::fclose(f) == 0;
    }

    std::string chemin_;
    bool essai_ = false;
    std::array<Reglage, 2> reglages_{};
    Ref ped_{};
    std::uint32_t qui_ = 0, depuis_ = 0, quiVu_ = 0, regarde_ = 0, mis_ = 0, faits_ = 0, carrure_ = 0;
    std::array<int, kCurseurs> attend_{kRien, kRien}, enRoute_{kRien, kRien}, montre_{};  // demande par le joueur ; en train de se mettre ; sur la ligne
    int essais_ = 0;
    bool connu_ = false, change_ = false, notre_ = false, adopte_ = false, enlever_ = false, abandon_ = false, vivant_ = false;
};

}  // namespace trainer::hnh
