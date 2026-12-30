// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : la page « En ligne » de la fenetre du menu (hnh_fenetre.hpp), a quatre joueurs. Coupee par defaut : elle ne se montre que si
// shvi\hnh_en_ligne.txt commence par 1, ou si LARP_HNH_EN_LIGNE vaut 1. Rien n'est charge avant « Créer une partie » ou « Rejoindre ».
// Le presse-papiers n'est lu qu'au clic sur « Rejoindre » ou sur « Dire le texte copié » (et le texte se montre avant de partir), et ecrit qu'au clic
// sur « Copier le code ». Avec une bibliotheque qui parle (hnh_online_lignes.hpp), la page montre aussi qui frappe, les noms, la mission, les points
// montres, le chat et le groupe (hnh_online_salon.hpp) ; avec une ancienne, elle reste comme avant.
#pragma once
#include "hnh_langue.hpp"
#include "hnh_online.hpp"
#include "hnh_code_local.hpp"
#include "hnh_online_portes.hpp"
#include "hnh_online_reperes.hpp"
#include "hnh_online_carte.hpp"
#include "hnh_online_salon.hpp"
#include "hnh_online_suivi.hpp"

#include <charconv>
#include <cmath>
#include <cstring>
#include <deque>
#include <string>
#include <vector>

#if defined(_WIN32)
struct HWND__;
extern "C" {
__declspec(dllimport) int __stdcall OpenClipboard(HWND__* f);
__declspec(dllimport) int __stdcall CloseClipboard();
__declspec(dllimport) int __stdcall EmptyClipboard();
__declspec(dllimport) void* __stdcall GetClipboardData(unsigned int forme);
__declspec(dllimport) void* __stdcall SetClipboardData(unsigned int forme, void* m);
__declspec(dllimport) void* __stdcall GlobalAlloc(unsigned int comment, unsigned long long taille);
__declspec(dllimport) void* __stdcall GlobalLock(void* m);
__declspec(dllimport) int __stdcall GlobalUnlock(void* m);
__declspec(dllimport) void* __stdcall GlobalFree(void* m);
__declspec(dllimport) unsigned long long __stdcall GlobalSize(void* m);
}
#endif

namespace trainer::hnh {

namespace papiers {
#if defined(_WIN32)
inline std::string Lire() {
    std::string s;
    if (!OpenClipboard(nullptr)) return s;
    if (void* m = GetClipboardData(13))  // du texte
        if (const auto* t = static_cast<const wchar_t*>(GlobalLock(m))) {
            const std::size_t n = std::min<std::size_t>(static_cast<std::size_t>(GlobalSize(m) / sizeof(wchar_t)), 4096);
            for (std::size_t k = 0; k < n && t[k]; ++k) {
                std::uint32_t c = t[k];
                if (c >= 0xD800 && c < 0xE000) {  // une paire entiere, ou rien
                    if (c >= 0xDC00 || k + 1 >= n || t[k + 1] < 0xDC00 || t[k + 1] >= 0xE000) continue;
                    c = 0x10000 + ((c - 0xD800) << 10) + (t[++k] - 0xDC00u);
                }
                hnh_online::lignes::Ajouter(s, c);
            }
            GlobalUnlock(m);
        }
    CloseClipboard();
    return s;
}
inline bool Ecrire(const std::string& s) {
    void* m = GlobalAlloc(2, (s.size() + 1) * sizeof(wchar_t));
    if (!m) return false;
    if (auto* t = static_cast<wchar_t*>(GlobalLock(m))) {
        for (std::size_t k = 0; k < s.size(); ++k) t[k] = static_cast<unsigned char>(s[k]);
        t[s.size()] = 0;
        GlobalUnlock(m);
        if (OpenClipboard(nullptr)) {
            const bool pris = EmptyClipboard() && SetClipboardData(13, m);  // pris : il est a Windows maintenant
            CloseClipboard();
            if (pris) return true;
        }
    }
    GlobalFree(m);
    return false;
}
#else
inline std::string Lire() { return {}; }
inline bool Ecrire(const std::string&) { return false; }
#endif
}  // namespace papiers

template <class F>
class PageEnLigne {
public:
    explicit PageEnLigne(F& f) : f_(f) {
        partie_.dire = [this](hnh_online::Partie::Nouvelle n, std::uint32_t place) { Nouvelle(n, place); };
        // Ce que le menu sait lire : une mission qui impose ses armes. Les autres missions ne se voient pas encore.
        partie_.mission = [](const shvi_entity_ref& ped) { return shvi::native_exists(shvi::sdk::EngineHash("HNH_MONEY_POCKETS")) && armes::SacDeMission(ped); };
        suivi_.jamaisRecherche = [this] {
            const Feature* const v = f_.t_.Find("player.neverwanted");
            return v && v->on;
        };
    }
    // Les essais y mettent les leurs : le presse-papiers du joueur n'est jamais touche par un essai.
    std::function<std::string()> lirePapiers = papiers::Lire;
    std::function<bool(const std::string&)> ecrirePapiers = papiers::Ecrire;
    hnh_online::Partie& LaPartie() { return partie_; }
    std::uint32_t attenteDroits = 3000;  // ms : si la bibliotheque ne dit pas ce que la partie permet, c'est non

    void Dossier(const std::string& dossier) {
        codeLocal_.Ouvrir();
        montree_ = false;
        if (std::FILE* f = std::fopen((dossier + "hnh_en_ligne.txt").c_str(), "rb")) {
            montree_ = std::fgetc(f) == '1';
            std::fclose(f);
        }
#if defined(_WIN32)
        char v[8] = {};
        const unsigned long n = GetEnvironmentVariableA("LARP_HNH_EN_LIGNE", v, sizeof(v));
        if (n && n < sizeof(v)) montree_ = v[0] == '1';
        // Le launcher a prepare une partie, d'un clic du joueur : elle s'ouvrira une fois dans le monde. La bibliotheque lit l'ordre, puis l'efface.
        std::wstring o(32767, L'\0');
        const unsigned long m = GetEnvironmentVariableW(L"HNH_ONLINE_ORDRE", o.data(), static_cast<unsigned long>(o.size()));
        ordre_ = false;
        if (m && m < o.size())
            if (std::FILE* f = _wfopen(o.c_str(), L"rb")) {
                std::fclose(f);
                montree_ = ordre_ = true;
            }
#endif
    }
    bool Montree() const { return montree_; }

    // A chaque image. Sans partie : deux tests, et c'est tout ; ni le jeu, ni le clavier, ni la bibliotheque du reseau.
    void Suite(std::uint32_t now) {
        maintenant_ = now;
        if (partie_.Active()) {
            partie_.Clavier(!f_.ouverte_ && f_.aides_.devant() ? f_.aides_.enfoncee : nullptr);  // une touche tapee ailleurs n'est pas pour le jeu
            partie_.Tour(f_.t_.Context().ped, now);
            if (partie_.Parle()) Seance(now);
            if (partie_.Active()) LesDroits(now);
            const auto& c=partie_.Ici();
            if (guide_ == Guide::Joueur && (guideJoueur_ >= HNH_JOUEURS || guideJoueur_ == c.ma_place ||
                    !(c.presents >> guideJoueur_ & 1u))) guide_=Guide::Rien;
        } else {
            if (droitsVus_) FinDesDroits();
            if (partie_.AFinir()) partie_.Finir(now);
            if (ordre_ && Valid(f_.t_.Context().ped)) SuivreLOrdre();
        }
        codeLocal_.Suivre(partie_.Phase()==HNH_HOTE, now, [this]{return partie_.Code();});
    }
    // Ce que l'ecran dit, fenetre fermee : ce qui vient d'arriver, un court instant, sinon le chemin vers un point. Sans partie : rien.
    std::string AEcran(std::uint32_t now) {
        while (!avis_.empty()) {
            if (!avisA_) avisA_ = now ? now : 1;
            if (now - avisA_ < (avis_.size() > 1 ? 2500u : 6000u)) return hnh_online::lignes::Montrable(avis_.front(), kEcranMax);
            avis_.pop_front();
            avisA_ = 0;
        }
        if (!partie_.Active() || guide_ == Guide::Rien) return {};
        if (guide_==Guide::Joueur) {
            const auto& c=partie_.Ici();
            if (guideJoueur_>=HNH_JOUEURS || !Valid(c.moi) || !c.frais[guideJoueur_] || !hnh_online::Sain(c.etat[guideJoueur_])) return {};
            return Joueur(guideJoueur_)+"  "+Vers(c.etat[guideJoueur_].pos);
        }
        const hnh_online::Salon::Mission& m = salon_.LaMission();
        float ici[3];
        if (guide_ == Guide::Objectif && OuAller(ici)) return hnh_online::lignes::Montrable(m.objectif, 60) + " " + Vers(ici);
        const auto d = salon_.Defis().find(guideDefi_);
        if (guide_ == Guide::Defi && d != salon_.Defis().end() && d->second.lieu) return Dit("Prochain point : ", "Next point: ") + Vers(d->second.pos);
        const auto p = salon_.Points().find(guidePoint_);
        if (guide_ == Guide::Point && p != salon_.Points().end() && salon_.PourMoi(p->second, MaPlace())) return DuPoint(p->second) + " : " + Vers(p->second.pos);
        return {};
    }

    static bool ANous(const std::string& id) { return id.rfind("online.", 0) == 0; }

    bool Agir(const std::string& id) {
        if (!montree_ || !ANous(id)) return false;
        if (id == "online.creer") Creer();
        else if (id == "online.copier") Copier();
        else if (id == "online.rejoindre") Rejoindre();
        else if (id == "online.quitter") Quitter();
        else if (id.rfind("online.aller.", 0) == 0 && id.size() == 14 && id[13] >= '0' && id[13] < '0' + static_cast<int>(HNH_JOUEURS)) Aller(static_cast<std::uint32_t>(id[13] - '0'));
        else if (id.rfind("online.suivre.",0)==0 && id.size()==15 && id[14]>='0' && id[14]<'0'+static_cast<int>(HNH_JOUEURS)) {
            const auto p=static_cast<std::uint32_t>(id[14]-'0');
            const auto& c=partie_.Ici();
            if (!partie_.Dedans() || p==c.ma_place || !(c.presents >> p & 1u)) return false;
            guide_=guide_==Guide::Joueur && guideJoueur_==p ? Guide::Rien : Guide::Joueur;
            guideJoueur_=p;
            f_.Dire(F::Info,guide_==Guide::Joueur ? Dit("Ferme F4 pour voir la direction de ton ami.","Close F4 to see the direction to your friend.") : Dit("Suivi arrêté.","Tracking off."),false);
        }
        else if (id == "online.blessures") Blessures(!partie_.Blessures());
        else if (partie_.Parle() && AgirEnSeance(id)) return true;
        else if (id != "online.etat" && id.rfind("online.joueur.", 0) != 0) return false;
        return true;
    }
    // Une case cochee ou decochee dans la fenetre. Faux : elle n'est pas a cette page.
    bool Regler(const std::string& id, double v) {
        if (!montree_) return false;
        if (id == "online.dire") {
            vite_ = v > 0 ? static_cast<int>(std::min(v, static_cast<double>(LesPhrases().size() - 1)) + 0.5) : 0;
            return true;
        }
        if (id == "online.portes") return Portes(v != 0), true;
        if (id != "online.blessures") return false;
        Blessures(v != 0);
        return true;
    }

    std::string Page() {
        if (!montree_) return {};
        const std::uint32_t phase = partie_.Phase();
        std::string s = F::Ligne({"C", "online", "joueur", Dit("En ligne", "Online"), Dit("Invite des amis, suis leur position et gère la partie depuis ce menu.", "Invite friends, track their location and manage your session here.")});
        s += Frappent();
        s += F::Ligne({"S", Dit("Ta partie", "Your game"), "0"});
        s += Rangee("online.etat", "i", Court(phase), Dit("En ce moment", "Right now"), Phrase(phase), "");
        s += LaSuite() + LaPause();
        if (!partie_.Active()) {
            // Avant d'ouvrir, pas apres : le jeu enregistre seul, et garderait une mort, une voiture detruite, l'heure et le ciel de l'hote.
            s += Rangee("online.sauvegarde", "i", Dit("une copie", "a copy"), Dit("Ta sauvegarde", "Your save"),
                        Dit("Joue en ligne sur une copie de ta partie avec mods : le jeu enregistre seul, et garderait une mort ou une voiture détruite.",
                            "Play online on a copy of your modded game: the game saves by itself, and would keep a death or a wrecked car."), "");
            s += Rangee("online.creer", "b", Dit("Créer", "Create"), Dit("Créer une partie", "Create a game"),
                        Dit("Tu deviens l'hôte. Un code apparaît : trois amis peuvent te rejoindre avec lui.", "You become the host. A code appears: three friends can join you with it."), "");
            s += Rangee("online.rejoindre", "b", Dit("Rejoindre", "Join"), Dit("Rejoindre avec le code copié", "Join with the copied code"),
                        Dit("Copie le code reçu de ton ami, puis appuie ici. Ce que tu as copié n'est lu qu'à cet instant.", "Copy the code your friend sent you, then press here. What you copied is only read at that moment."), "");
            return s;
        }
        if (phase == HNH_HOTE)
            s += Rangee("online.copier", "b", Dit("Copier", "Copy"), Dit("Copier le code", "Copy the code"),
                        CodeChange() ? Dit("Le code a changé : celui que tu as donné n'ouvre plus la partie. Copie-le de nouveau.", "The code has changed: the one you gave no longer opens the game. Copy it again.")
                                     : Dit("Envoie-le ensuite à tes amis, et seulement à eux : ce code ouvre ta partie.", "Then send it to your friends, and only to them: this code opens your game."), "");
        s += Rangee("online.quitter", "b", Dit("Quitter", "Leave"), Dit("Quitter la partie", "Leave the game"),
                    phase == HNH_HOTE ? Dit("La partie se ferme pour tout le monde. Toi, tu continues ton histoire en solo.", "The game closes for everyone. You carry on with your story on your own.")
                                      : Dit("Tu continues ton histoire en solo.", "You carry on with your story on your own."), "");
        if (!partie_.Dedans()) return s;
        if (partie_.SansSeance())
            s += Rangee("online.sansseance", "i", Dit("par le launcher", "from the launcher"), Dit("Chat, groupe et missions", "Chat, group and missions"),
                        Dit("Ils marchent dans une partie ouverte depuis le launcher HNH. Celle-ci partage les joueurs et leurs voitures.",
                            "They work in a game opened from the HNH launcher. This one shares the players and their cars."), "");
        const bool blessures = partie_.Blessures();
        const char* const seBlesser = Dit("Les joueurs peuvent se blesser", "Players can hurt each other");
        if (phase == HNH_HOTE)
            s += F::Ligne({"O", "online.blessures", "t", "ue", blessures ? "1" : "0", "0", "1", "1", "0", "", "", seBlesser,
                           Dit("Cochée : vos coups et vos tirs comptent entre vous. Décochée : personne ne se blesse. Elle vaut pour toute la partie.",
                               "On: your punches and shots count between you. Off: nobody gets hurt. It applies to the whole game.")});
        else
            s += Rangee("online.blessures", "i", blessures ? Dit("oui", "yes") : Dit("non", "no"), seBlesser, Dit("C'est l'hôte qui le choisit, pour toute la partie.", "The host chooses this for the whole game."), "");
        // Ce que ce jeu ne sait pas faire se dit, avec le nom de ce qui manque : sinon, on croirait a une panne.
        if (const char* n = P::SansPersonnages())
            s += Rangee("online.manque.joueurs", "i", Dit("coupé", "off"), Dit("Voir les autres joueurs", "Seeing the other players"),
                        std::string(Dit("Ton jeu n'a pas la fonction ", "Your game does not have the function ")) + n + Dit(" : personne n'apparaît.", ": nobody appears."), "");
        if (const char* n = P::SansVoitures())
            s += Rangee("online.manque.voitures", "i", Dit("coupé", "off"), Dit("Partager les voitures", "Sharing cars"),
                        std::string(Dit("Ton jeu n'a pas la fonction ", "Your game does not have the function ")) + n + Dit(" : chacun garde les siennes.", ": everyone keeps their own."), "");
        s += Rangee("online.passants", "i", Dit("à chacun les siens", "everyone has their own"), Dit("Passants et circulation", "Passers-by and traffic"),
                    Dit("Vous partagez les joueurs et leurs voitures. Les passants et la circulation ne sont pas les mêmes chez tes amis.",
                        "You share the players and their cars. Passers-by and traffic are not the same in your friends' games."), "");
        s += F::Ligne({"S", Dit("Joueurs", "Players"), "0"});
        const hnh_online::Contexte& c = partie_.Ici();
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) {
            if (!(c.presents >> p & 1u) && p != c.ma_place) continue;
            const std::string n = std::to_string(p);
            const bool moi = p == c.ma_place;
            const std::string etats = Etats(p);
            s += Rangee("online.joueur." + n, "i", moi ? std::string(Dit("toi", "you")) : Mesure(static_cast<double>(partie_.Delai(p)), 0, "ms"), Joueur(p),
                        Role(p) + etats + (moi ? Dit("C'est toi.", "That is you.") : !etats.empty() ? "" : Dit("Le temps que mettent ses gestes à arriver chez toi. Sous 100 ms, tout va bien.", "How long their moves take to reach you. Below 100 ms, all is well.")),
                        moi ? MesBoutons() : BoutonsDe(p));
        }
        for (std::uint32_t p = 0; p < HNH_JOUEURS && phase == HNH_HOTE && partie_.Parle(); ++p) {
            if (!Peut(p)) continue;
            const std::string n = std::to_string(p);
            s += Rangee("online.passer." + n, "b", Sur("passer" + n + Joueur(p)) ? Dit("Confirmer", "Confirm") : Dit("Passer la main", "Hand over"), Dit("Passer la main à ", "Hand the game over to ") + Joueur(p),
                        Dit("S'il dit oui, son PC tiendra la partie pour tout le monde. Toi, tu y restes.", "If they say yes, their PC will hold the game for everyone. You stay in it."), "");
        }
        return partie_.Parle() ? s + LaMission() + LesDefis() + LesPoints() + LeChat() + LeGroupe() + LaCampagne() + LeCiel() + LaPorte() : s;
    }

private:
    using P = hnh_online::Partie;
    using S = hnh_online::Salon;
    using Ecrire = hnh_online::lignes::Ecrire;
    static constexpr int kLignesParImage = 64;        // au-dela, la suite a l'image suivante
    static constexpr std::size_t kParoleMax = 130;    // lettres : ce qui tient sur une rangee
    static constexpr std::size_t kEcranMax = 104;     // lettres : deux lignes a l'ecran, fenetre fermee
    static constexpr std::uint32_t kSurMs = 8000;     // le temps de confirmer
    enum class Guide { Rien, Objectif, Point, Defi, Joueur };

    static std::string Rangee(const std::string& id, const char* genre, const std::string& valeur, const std::string& nom, const std::string& aide, const std::string& boutons) {
        return F::Ligne({"O", id, genre, genre[0] == 'i' ? "u" : "ue", valeur, "0", "0", "0", "0", "", boutons, nom, aide});
    }
    std::string Joueur(std::uint32_t p) const {
        const S::Joueur* const j = salon_.Qui(p);
        return (j && !j->nom.empty() ? j->nom : Dit("Joueur ", "Player ") + std::to_string(p + 1)) + (p ? "" : Dit(" (l'hôte)", " (host)"));
    }
    bool Nomme(std::uint32_t p) const { return salon_.Qui(p) && !salon_.Qui(p)->nom.empty(); }
    static const char* Court(std::uint32_t phase) {
        switch (phase) {
        case HNH_OUVRE: return Dit("ouverture…", "opening…");
        case HNH_HOTE: return Dit("ta partie est ouverte", "your game is open");
        case HNH_REJOINT: return Dit("connexion…", "connecting…");
        case HNH_DEDANS: return Dit("dans la partie", "in the game");
        default: return Dit("pas de partie", "no game");
        }
    }
    // L'etat, en une phrase. Le reseau sait mieux que nous ou il en est : sa phrase passe devant, une fois la partie lancee.
    std::string Phrase(std::uint32_t phase) {
        if (!partie_.Active()) return partie_.Installee() ? std::string(Dit("Tu joues en solo. Rien n'est ouvert, rien n'est envoyé.", "You are playing on your own. Nothing is open, nothing is sent.")) : Panne(P::Panne::Absente);
        if (partie_.EnMission()) return Dit("Tu es en mission : elle avance chez toi. Les autres te voient, mais n'ont pas encore les mêmes étapes.", "You are in a mission: it moves on in your game. Others see you, but do not have the same steps yet.");
        if (std::string s = partie_.Statut(anglais); !s.empty()) return s.substr(0, Coupe(s, 130));
        switch (phase) {
        case HNH_OUVRE: return Dit("La partie s'ouvre. Le code arrive dans quelques secondes.", "The game is opening. The code comes in a few seconds.");
        case HNH_HOTE: return Dit("Ta partie est ouverte. Copie le code et envoie-le à tes amis.", "Your game is open. Copy the code and send it to your friends.");
        case HNH_REJOINT: return Dit("On cherche la partie de ton ami.", "Looking for your friend's game.");
        case HNH_DEDANS: return Dit("Tu es dans la partie de ton ami.", "You are in your friend's game.");
        default: return Dit("Le jeu en ligne démarre.", "Online play is starting.");
        }
    }
    static std::string Panne(P::Panne p) {
        switch (p) {
        case P::Panne::Absente: return Dit("Le jeu en ligne n'est pas installé : il manque hnh_online.dll à côté du menu. Le solo n'est pas touché.", "Online play is not installed: hnh_online.dll is missing next to the menu. Solo play is not affected.");
        case P::Panne::Refusee: return Dit("Windows n'a pas pu ouvrir hnh_online.dll. Le jeu en ligne reste coupé, le solo n'est pas touché.", "Windows could not open hnh_online.dll. Online play stays off, solo play is not affected.");
        case P::Panne::Version: return Dit("hnh_online.dll n'est pas de la même version que ce menu : mets le jeu à jour. Le jeu en ligne reste coupé.", "hnh_online.dll is not the same version as this menu: update the game. Online play stays off.");
        case P::Panne::Ancienne: return Dit("hnh_online.dll est trop ancienne pour ouvrir la partie préparée dans le launcher : mets le jeu en ligne à jour.", "hnh_online.dll is too old to open the game prepared in the launcher: update online play.");
        case P::Panne::Fonction: return Dit("hnh_online.dll n'est pas complète : réinstalle le jeu en ligne. Il reste coupé.", "hnh_online.dll is not complete: reinstall online play. It stays off.");
        default: return Dit("Le jeu en ligne n'a pas pu démarrer. Réessaie dans un instant.", "Online play could not start. Try again in a moment.");
        }
    }
    // Ou s'arreter pour ne garder que `lettres` lettres, sans en casser une accentuee : au-dela, la phrase sort de la fenetre.
    static std::size_t Coupe(const std::string& s, std::size_t lettres) {
        for (std::size_t k = 0; k < s.size(); ++k)
            if ((static_cast<unsigned char>(s[k]) & 0xC0) != 0x80 && !lettres--) return k;
        return s.size();
    }
    bool DansLeMonde() {
        if (Valid(f_.t_.Context().ped)) return true;
        f_.Dire(F::Non, Dit("Attends d'être dans le monde, puis recommence.", "Wait until you are in the world, then try again."));
        return false;
    }

    void Creer() {
        if (partie_.Active()) return f_.Dire(F::Info, Dit("Tu es déjà dans une partie : quitte-la d'abord.", "You are already in a game: leave it first."));
        if (!DansLeMonde()) return;
        if (!partie_.Heberger(maintenant_)) return f_.Dire(F::Non, Refus(Panne(partie_.LaPanne())));
        Vider();
        f_.Dire(F::Info, Dit("Ta partie s'ouvre… Le code arrive.", "Your game is opening… The code is coming."));
    }
    void Copier() {
        const std::string code = partie_.Active() ? partie_.Code() : std::string();
        if (code.empty()) return f_.Dire(F::Info, Dit("Le code n'est pas encore prêt : attends un instant.", "The code is not ready yet: wait a moment."));
        if (!ecrirePapiers(code)) return f_.Dire(F::Non, Dit("Le code n'a pas pu être copié. Recommence.", "The code could not be copied. Try again."));
        codeDonne_ = code;
        f_.Dire(F::Bien, Dit("Code copié. Colle-le dans un message à tes amis.", "Code copied. Paste it in a message to your friends."));
    }
    // Faire sortir quelqu'un annule le code avec lequel il est entre : celui que l'hote a donne ne vaut peut-etre plus rien.
    bool CodeChange() const {
        if (codeDonne_.empty() || partie_.Phase() != HNH_HOTE) return false;
        const std::string code = partie_.Code();
        return !code.empty() && code != codeDonne_;
    }
    void Rejoindre() {
        if (partie_.Active()) return f_.Dire(F::Info, Dit("Tu es déjà dans une partie : quitte-la d'abord.", "You are already in a game: leave it first."));
        if (!DansLeMonde()) return;
        const std::string code = Propre(lirePapiers());
        if (code.empty()) return f_.Dire(F::Non, Dit("Ce que tu as copié n'est pas un code de partie. Copie celui de ton ami, puis recommence.", "What you copied is not a game code. Copy the one from your friend, then try again."));
        if (!partie_.Rejoindre(code, maintenant_))
            return f_.Dire(F::Non, partie_.LaPanne() == P::Panne::Rien ? Refus(Dit("Ce code n'est pas bon, ou il n'est plus valable. Demande-en un nouveau à ton ami.", "This code is wrong, or no longer valid. Ask your friend for a new one.")) : Panne(partie_.LaPanne()));
        Vider();
        f_.Dire(F::Info, Dit("Connexion à la partie de ton ami…", "Connecting to your friend's game…"));
    }
    // Pourquoi la partie ne s'est pas ouverte : le reseau le sait mieux que nous, sa phrase passe devant.
    std::string Refus(const std::string& sinon) const {
        const std::string s = partie_.Raison(anglais);
        return s.empty() ? sinon : s.substr(0, Coupe(s, 130));
    }
    void Blessures(bool oui) {
        if (partie_.Phase() != HNH_HOTE) return f_.Dire(F::Info, Dit("C'est l'hôte de la partie qui le choisit.", "The host of the game chooses this."));
        partie_.Blessures(oui);
        f_.Dire(oui ? F::Bien : F::Info, oui ? Dit("Les joueurs peuvent se blesser : activé, pour toute la partie.", "Players can hurt each other: on, for the whole game.")
                                             : Dit("Les joueurs peuvent se blesser : désactivé, pour toute la partie.", "Players can hurt each other: off, for the whole game."));
    }
    void Quitter() {
        if (!partie_.Active()) return f_.Dire(F::Info, Dit("Tu n'es dans aucune partie en ligne.", "You are not in an online game."));
        partie_.Quitter();
        Vider();
        f_.Dire(F::Bien, Dit("Partie quittée. Tu es de nouveau en solo.", "You left the game. You are on your own again."));
    }
    // Un code : une suite de lettres simples, sans espace au milieu. Vide : ce n'en est pas un.
    static std::string Propre(const std::string& s) {
        const std::size_t a = s.find_first_not_of(" \t\r\n"), b = s.find_last_not_of(" \t\r\n");
        if (a == std::string::npos) return {};
        const std::string c = s.substr(a, b - a + 1);
        if (c.size() < 8 || c.size() >= HNH_CODE_MAX) return {};
        for (char l : c)
            if (l <= 0x20 || l >= 0x7F) return {};
        return c;
    }
    // Par la ligne « Aller aux coordonnées » du menu, qui emmene aussi la voiture ; les nombres que le joueur y avait mis reviennent.
    void Aller(std::uint32_t p) {
        const hnh_online::Contexte& c = partie_.Ici();
        if (!partie_.Active() || p == c.ma_place || !(c.presents >> p & 1u)) return f_.Dire(F::Info, Dit("Ce joueur n'est plus là.", "This player is gone."));
        if (!c.frais[p]) return f_.Dire(F::Info, Dit("Sa position n'est pas encore arrivée : attends un instant.", "Their position has not come in yet: wait a moment."));
        if (!DansLeMonde()) return;
        Trainer& t = f_.t_;
        Feature* const v[3] = {t.Find("tp.x"), t.Find("tp.y"), t.Find("tp.z")};
        if (!v[0] || !v[1] || !v[2]) return;
        const float avant[3] = {v[0]->f, v[1]->f, v[2]->f};
        v[0]->f = c.etat[p].pos[0] + 2.0f;  // a cote de lui, pas dedans
        v[1]->f = c.etat[p].pos[1];
        v[2]->f = c.etat[p].pos[2];
        const bool pris = t.Activate("tp.go");
        for (int k = 0; k < 3; ++k) v[k]->f = avant[k];
        if (!pris) return f_.Dire(F::Non, Dit("Le jeu a refusé. Réessaie dans un instant.", "The game refused. Try again in a moment."));
        f_.Dire(F::Bien, Joueur(p) + Dit(" : tu es à côté de lui.", ": you are next to them."), !Nomme(p));
    }
    void Nouvelle(P::Nouvelle n, std::uint32_t place) {
        switch (n) {
        case P::Nouvelle::Arrive: return Annoncer(F::Bien, Joueur(place) + Dit(" : il est dans la partie.", ": joined the game."), !Nomme(place));
        case P::Nouvelle::Part: return Annoncer(F::Info, Joueur(place) + Dit(" : il a quitté la partie.", ": left the game."), !Nomme(place));
        default: Vider();
        }
        switch (n) {
        case P::Nouvelle::Perdue: {
            const std::string& raison = partie_.Fin(anglais);  // « L'hôte a fermé la partie », « La partie est pleine »...
            if (!raison.empty()) return Annoncer(F::Non, raison.substr(0, Coupe(raison, 100)) + Dit(" Tu continues en solo.", " You carry on alone."));
            return Annoncer(F::Non, Dit("La liaison est perdue. Tu continues en solo ; pour revenir, redemande un code.", "The connection was lost. You carry on alone; to come back, ask for a new code."));
        }
        default: return Annoncer(F::Non, Panne(P::Panne::Rien));
        }
    }

    // ---- Avec une seance : ce que la partie dit, et ce que le joueur demande.
    void SuivreLOrdre() {
        ordre_ = false;  // une seule fois, quoi qu'il arrive
        if (!partie_.Suivre(maintenant_)) return f_.Dire(F::Non, Refus(Panne(partie_.LaPanne())));
        Vider();
        Annoncer(F::Info, Dit("La partie préparée dans le launcher s'ouvre…", "The game prepared in the launcher is opening…"));
    }
    // Ce que la partie permet ici. Pas encore dit : rien ne part. Non, ou rien ne vient : tout est rendu comme avant, et c'est dit une fois.
    void LesDroits(std::uint32_t now) {
        if constexpr (requires { f_.CouperLesMods(); f_.FermerLesMods(true); }) {
            if (!droitsVus_) droitsVus_ = true, droitsA_ = now, droitsDits_ = false;
            const auto droits = salon_.LesDroits();
            const bool permis = droits == S::Droits::Permis;
            if (modsFermes_ == permis) modsFermes_ = !permis, f_.FermerLesMods(modsFermes_);
            if (permis || (droits == S::Droits::Inconnus && now - droitsA_ < attenteDroits)) return;
            f_.CouperLesMods();
            if (!std::exchange(droitsDits_, true)) Annoncer(F::Info, Dit("Tes mods sont coupés pendant cette partie en ligne.", "Your mods are off during this online game."));
        }
    }
    void FinDesDroits() {  // de nouveau en solo : le menu se rouvre, rien ne se rallume
        droitsVus_ = false;
        salon_.OublierDroits();
        if constexpr (requires { f_.FermerLesMods(false); })
            if (std::exchange(modsFermes_, false)) f_.FermerLesMods(false);
    }
    void Vider() {
        salon_ = S{};
        avis_.clear();
        brouillon_.clear();
        codeDonne_.clear();
        codeLocal_.Effacer();
        accueillis_.clear();
        sur_.clear();
        guide_ = Guide::Rien;
        avisA_ = 0;
        attend_ = false;
        portes_ = false;
        suivi_.Vider();
        hnh_online::reperes::Retirer();
        hnh_online::carte::Retirer();
        hnh_online::portes::Retirer();
    }
    void Seance(std::uint32_t now) {
        if (f_.ouverte_) avis_.clear(), avisA_ = 0;  // la fenetre le montre deja
        hnh_online::lignes::Ligne l;
        for (int k = 0; k < kLignesParImage && partie_.LigneSuivante(l); ++k) Entendre(l);
        if (salon_.LaPause() == S::Pause::Non) attend_ = false;
        if (!accueillis_.empty()) Accueillir();
        suivi_.Tour(partie_, salon_, now);
        SurLaCarte(now);
        if (portes_) hnh_online::portes::Tour(partie_.Ici(), salon_);
    }
    // Ou est l'objectif en cours : le lieu qu'il donne, ou la prochaine action. Faux : il n'y a nulle part ou aller.
    bool OuAller(float (&ou)[3]) const {
        const S::Mission& m = salon_.LaMission();
        if (m.phase != S::Mission::EnCours) return false;
        if (!m.lieu) return suivi_.Action(salon_, partie_.Moi(), ou);
        std::copy(m.pos, m.pos + 3, ou);
        return !m.arrive;
    }
    // L'objectif, le prochain point de chaque defi, et les points des autres, les plus neufs d'abord : le mien, la carte du jeu le montre deja.
    void SurLaCarte(std::uint32_t now) {
        if (!partie_.Dedans() || !Valid(partie_.Ici().moi) || !Valid(f_.t_.Context().ped)) return;
        std::array<hnh_online::reperes::Lieu, hnh_online::reperes::kMax> l;
        std::size_t n = 0;
        const auto poser = [&](const float (&p)[3]) { if (n < l.size() && hnh_online::Fini(p,3,100000.0f)) l[n++] = {p[0], p[1], p[2]}; };
        float ou[3];
        if (OuAller(ou)) poser(ou);
        for (const auto& [nom, d] : salon_.Defis())
            if (d.lieu) poser(d.pos);
        for (auto it = salon_.Points().rbegin(); it != salon_.Points().rend(); ++it)
            if ((it->second.de.empty() || it->second.de != MonIdentite()) && salon_.PourMoi(it->second, MaPlace())) poser(it->second.pos);
        hnh_online::reperes::Tenir(l.data(), n, now);
        hnh_online::carte::Tenir(partie_.Ici(), now);  // les autres joueurs
    }
    // Dans la fenetre, et a l'ecran si elle est fermee. Le nom d'un joueur et ce qu'il dit ne vont pas au journal.
    template <class Ton>  // F n'est pas encore entiere ici
    void Annoncer(Ton ton, const std::string& phrase, bool auJournal = true) {
        const std::string texte = hnh_online::lignes::Montrable(phrase, kParoleMax);
        f_.Dire(ton, texte, auJournal);
        if (f_.ouverte_) return;
        if (avis_.size() >= 8) avis_.pop_front();
        avis_.push_back(texte);
    }
    std::uint32_t MaPlace() const { return partie_.Ici().ma_place; }
    const std::string& MonIdentite() const { return salon_.Identite(MaPlace()); }
    std::string DeQui(const std::string& identite) const {
        const std::uint32_t p = salon_.Place(identite);
        return p < S::kPlaces ? Joueur(p) : std::string(Dit("Un joueur", "A player"));
    }
    std::string DuPoint(const S::Point& p) const { return !p.de.empty() && p.de == MonIdentite() ? std::string(Dit("Ton point", "Your point")) : Dit("Point de ", "Point from ") + DeQui(p.de); }

    void Entendre(const hnh_online::lignes::Ligne& l) {
        if (l.Est("invitation", "prete")) {
            if (CodeChange()) Annoncer(F::Info, Dit("Le code de ta partie a changé : copie-le de nouveau pour tes amis (F4, page En ligne).", "Your game's code has changed: copy it again for your friends (F4, Online page)."));
            return;
        }
        switch (salon_.Recevoir(l, MaPlace())) {
        case S::Quoi::Rien: return;
        case S::Quoi::Parole: {
            const S::Parole& p = salon_.Paroles().back();
            if (p.place != MaPlace()) Annoncer(F::Info, (p.nom.empty() ? Joueur(p.place) : p.nom) + (p.groupe ? Dit(" (groupe) : ", " (group): ") : Dit(" : ", ": ")) + p.texte, false);
            return;
        }
        case S::Quoi::Entrant: {
            const S::Entrant& e = salon_.Entrants().back();
            if (e.faux) return Annoncer(F::Non, Dit("Quelqu'un frappe sous le nom de ", "Someone is knocking under the name of ") + e.nom + Dit(", mais ce n'est PAS lui : réponds dans le menu (F4), page En ligne.", ", but it is NOT them: answer in the menu (F4), Online page."), false);
            return Annoncer(F::Info, e.nom + Dit(" veut entrer dans ta partie : réponds-lui dans le menu (F4), page En ligne.", " wants to join your game: answer in the menu (F4), Online page."), false);
        }
        case S::Quoi::Suite:
            return Annoncer(F::Info, salon_.Suite() + Dit(" te propose d'être l'hôte à sa place : réponds dans le menu (F4).", " offers you to be the host instead: answer in the menu (F4)."), false);
        case S::Quoi::Refus: return Annoncer(F::Non, salon_.Phrase());
        case S::Quoi::Annonce: return Annoncer(F::Info, salon_.Phrase(), false);
        case S::Quoi::Point: {
            const auto p = salon_.Points().find(salon_.DernierPoint());
            if (p != salon_.Points().end()) Annoncer(F::Info, DuPoint(p->second) + " : " + Vers(p->second.pos), false);
            return;
        }
        case S::Quoi::Invite:
            if (const S::Invite* const i = salon_.MonInvitation(MonIdentite())) Annoncer(F::Info, DeQui(i->par) + Dit(" t'invite dans son groupe.", " invites you to their group."), false);
            return;
        case S::Quoi::Mission: return Annoncer(F::Info, std::string(Dit("Mission proposée : ", "Mission offered: ")) + salon_.LaMission().titre);
        case S::Quoi::Defi: {
            const S::Defi& d = salon_.Defis().at(salon_.DernierDefi());
            if (d.lieu && guide_ != Guide::Objectif) guide_ = Guide::Defi, guideDefi_ = salon_.DernierDefi();
            if (!d.etape) return Annoncer(F::Info, std::string(Dit("Défi commun : ", "Shared challenge: ")) + d.texte);
            return Annoncer(F::Info, d.texte + (d.fini ? "" : " " + std::to_string(d.etape) + Dit(" sur ", " of ") + std::to_string(d.sur) + "."));
        }
        case S::Quoi::Campagne: return Annoncer(F::Info, Dit("On t'invite dans la campagne : réponds dans le menu (F4), page En ligne.", "You are invited to the campaign: answer in the menu (F4), Online page."));
        case S::Quoi::Etape:
            guide_ = salon_.LaMission().lieu || salon_.LaMission().total ? Guide::Objectif : Guide::Rien;
            return Annoncer(F::Info, std::string(Dit("Objectif : ", "Objective: ")) + salon_.LaMission().objectif);
        }
    }
    Ecrire DeLEtape(const char* k) const { return hnh_online::Suivi::DeLEtape(salon_, k); }

    // La distance, et de quel cote : par rapport a la ou regarde mon personnage.
    std::string Vers(const float (&la)[3]) const {
        const HnhEtat& e = partie_.Moi();
        const double dx = static_cast<double>(la[0]) - e.pos[0], dy = static_cast<double>(la[1]) - e.pos[1], d = std::hypot(dx, dy);
        if (d < 8) return Dit("tu y es.", "you are there.");
        static const char* const kFr[] = {"devant toi", "devant, à gauche", "à gauche", "derrière, à gauche", "derrière toi", "derrière, à droite", "à droite", "devant, à droite"};
        static const char* const kEn[] = {"ahead", "ahead, to the left", "to the left", "behind, to the left", "behind you", "behind, to the right", "to the right", "ahead, to the right"};
        const double tourne = std::remainder(std::atan2(-dx, dy) * 57.29577951308232 - e.cap, 360.0);  // positif : a gauche
        const int k = (static_cast<int>(std::lround(tourne / 45.0)) + 8) % 8;
        return Loin(d) + ", " + Dit(kFr[k], kEn[k]) + ".";
    }
    static std::string Loin(double d) { return d < 1000 ? Mesure(d < 100 ? d : std::round(d / 10) * 10, 0, "m") : Mesure(d / 1000, 1, "km"); }
    double Distance(const float (&la)[3]) const { return std::hypot(static_cast<double>(la[0]) - partie_.Moi().pos[0], static_cast<double>(la[1]) - partie_.Moi().pos[1]); }

    std::string Role(std::uint32_t p) const {
        const S::Joueur* const j = salon_.Qui(p);
        if (!j) return {};
        struct Nom { const char *mot, *fr, *en; };
        static constexpr Nom kNoms[] = {{"proprietaire", "Propriétaire. ", "Owner. "}, {"gestionnaire", "Gestionnaire. ", "Manager. "}, {"membre", "Membre. ", "Member. "}, {"invite", "Invité. ", "Guest. "},
                                        {"inconnu", "Venu par une partie publique. ", "Came through a public game. "}};
        // Dans une campagne, c'est elle qui dit ce que chacun y est ; sinon, le role que l'hote a donne a la porte.
        const auto& membres = salon_.LaCampagne().membres;
        const auto m = membres.find(j->id);
        const std::string& role = m == membres.end() ? j->role : m->second;
        std::string r;
        for (const Nom& n : kNoms)
            if (role == n.mot) r = Dit(n.fr, n.en);
        return j->present ? r : r + Dit("Coupé pour l'instant. ", "Cut off for now. ");
    }
    std::string BoutonsDe(std::uint32_t p) const {
        const std::string n = std::to_string(p);
        std::string b;
        if (!modsFermes_) b = "online.aller." + n + "=" + Dit("Se téléporter", "Teleport");  // d'un clic, c'est se teleporter
        if (!partie_.Parle()) return b;
        const std::uint32_t mien = salon_.GroupeDe(MonIdentite());
        const S::Joueur* const j = salon_.Qui(p);
        if (mien && j && !j->id.empty() && !salon_.GroupeDe(j->id) && !salon_.Invitee(mien, j->id)) b += "|online.inviter." + n + "=" + Dit("Dans mon groupe", "To my group");
        if (partie_.Phase() == HNH_HOTE) b += "|online.sortir." + n + "=" + (Sur("sortir" + n + Joueur(p)) ? Dit("Oui, dehors", "Yes, out") : Dit("Faire sortir", "Remove"));
        b += "|online.suivre."+n+"="+(guide_==Guide::Joueur && guideJoueur_==p ? Dit("Arrêter le suivi","Stop tracking") : Dit("Suivre","Track"));
        return b.rfind('|', 0) == 0 ? b.substr(1) : b;
    }
    // Il est la, et son role lui permet de tenir la partie.
    bool Peut(std::uint32_t p) const {
        const S::Joueur* const j = salon_.Qui(p);
        return j && j->present && p != MaPlace() && (j->role == "membre" || j->role == "gestionnaire" || j->role == "proprietaire");
    }
    // Pret, en paix, recherche : ce que chacun montre aux autres. Vide : rien de particulier.
    std::string Etats(std::uint32_t p) const {
        const std::string& id = salon_.Identite(p);
        const std::uint32_t n = salon_.Recherche(p);
        return std::string(salon_.Pret(id) ? Dit("Prêt. ", "Ready. ") : "") + (salon_.Passif(id) ? Dit("En mode passif. ", "In passive mode. ") : "") +
               (n ? Dit("Recherché : ", "Wanted: ") + std::to_string(n) + (n > 1 ? Dit(" étoiles. ", " stars. ") : Dit(" étoile. ", " star. ")) : std::string());
    }
    std::string MesBoutons() const {
        const std::string& moi = MonIdentite();
        if (!partie_.Parle() || moi.empty()) return {};
        const std::string b = std::string(salon_.Pret(moi) ? "online.pret.non=" : "online.pret.oui=") + (salon_.Pret(moi) ? Dit("Pas encore prêt", "Not ready yet") : Dit("Je suis prêt", "I'm ready"));
        if (!salon_.LesRegles().passif) return b;  // la partie ne le permet pas
        return b + "|" + (salon_.Passif(moi) ? "online.passif.non=" : "online.passif.oui=") + (salon_.Passif(moi) ? Dit("Fin du mode passif", "Leave passive mode") : Dit("Mode passif", "Passive mode"));
    }
    static std::string Section(const char* nom) { return F::Ligne({"S", nom, "0"}); }

    // L'hote et ceux a qui il a confie la partie : eux seuls lancent, recommencent ou arretent une mission.
    bool Mene() const {
        const S::Joueur* const j = salon_.Qui(MaPlace());
        return partie_.Phase() == HNH_HOTE || (j && (j->role == "proprietaire" || j->role == "gestionnaire"));
    }
    std::string LaSuite() const {
        if (!partie_.Parle() || salon_.Suite().empty()) return {};
        return Rangee("online.suite", "i", Dit("attend", "waiting"), salon_.Suite() + Dit(" te laisse la place d'hôte", " hands the game over to you"),
                      Dit("Ton PC tiendra la partie pour tout le monde. Dis oui seulement si ta connexion est bonne.", "Your PC will hold the game for everyone. Say yes only if your connection is good."),
                      std::string("online.suite.oui=") + Dit("Accepter", "Accept") + "|online.suite.non=" + Dit("Refuser", "Refuse"));
    }
    // La partie attend quelqu'un : ce qui est garde, et ce que je peux faire. Personne ne prend jamais la place de l'hote tout seul.
    std::string LaPause() const {
        using Pause = S::Pause;
        const Pause p = salon_.LaPause();
        if (!partie_.Parle() || p == Pause::Non) return {};
        const S::Campagne& c = salon_.LaCampagne();
        const char* const etat = attend_ ? Dit("on attend", "waiting") : Dit("en pause", "paused");
        if (p == Pause::Absents) {
            std::string qui;
            int combien = 0;
            for (std::uint32_t k = 0; k < HNH_JOUEURS; ++k)
                if (const S::Joueur* const j = salon_.Qui(k); j && !j->present) qui = Joueur(k), ++combien;
            const std::string s = Rangee("online.pause", "i", etat, combien == 1 ? Dit("Ne répond plus : ", "Not answering: ") + qui : std::string(Dit("Des joueurs ne répondent plus", "Some players are not answering")),
                                         std::string(Dit("La partie est en pause, et leur place est gardée.", "The game is paused, and their place is kept.")) +
                                             (partie_.Phase() == HNH_HOTE ? "" : Dit(" L'hôte peut continuer sans eux.", " The host can go on without them.")), "");
            if (partie_.Phase() != HNH_HOTE) return s;
            return s + Rangee("online.pause.sans", "b", Sur("sans") ? Dit("Confirmer", "Confirm") : Dit("Continuer", "Go on"), Dit("Continuer sans les absents", "Go on without them"),
                              Dit("La partie repart tout de suite. Ceux qui manquent reviendront avec ton code.", "The game goes on right away. The missing ones will come back with your code."), "");
        }
        const std::string quoi = p == Pause::HoteParti ? Dit("L'hôte a quitté la partie", "The host left the game") : p == Pause::HoteAbsent ? Dit("L'hôte ne revient pas", "The host is not coming back") : Dit("L'hôte ne répond plus", "The host is not answering");
        const std::string attendre = attend_ ? std::string() : Rangee("online.pause.attendre", "b", Dit("Attendre", "Wait"), Dit("Attendre l'hôte", "Wait for the host"), Dit("La partie reprend toute seule quand il revient.", "The game resumes by itself when they come back."), "");
        if (!c.Membre(MonIdentite()))
            return Rangee("online.pause", "i", etat, quoi,
                          Dit("La campagne est gardée chez l'hôte : tu n'en es pas membre. Tu peux aussi quitter la partie, ton histoire n'a pas bougé.", "The campaign is kept by the host: you are not a member. You can also leave, your story has not changed."), "") + attendre;
        const auto b = c.bourses.find(MonIdentite());
        const std::string garde = Dit("Gardé sur ton PC : ", "Kept on your PC: ") + (c.nom.empty() ? std::string(Dit("la campagne", "the campaign")) : "« " + hnh_online::lignes::Montrable(c.nom, 30) + " »") + ", " + std::to_string(c.missions) +
                                  Dit(" mission(s), caisse ", " mission(s), shared fund ") + std::to_string(c.argent) + " $" + (b == c.bourses.end() ? std::string() : Dit(", à toi ", ", yours ") + std::to_string(b->second) + " $") + ".";
        return Rangee("online.pause", "i", etat, quoi, hnh_online::lignes::Montrable(garde, 130), "") + attendre +
               Rangee("online.pause.seul", "b", Sur("seul") ? Dit("Confirmer", "Confirm") : Dit("Continuer", "Go on"), Dit("Continuer de mon côté", "Go on by myself"),
                      Dit("Une autre version de la campagne : celle de l'hôte ne bouge pas, et les deux ne se rejoignent plus.", "Another version of the campaign: the host's does not change, and the two never merge."), "");
    }
    std::string Frappent() const {
        if (!partie_.Parle() || partie_.Phase() != HNH_HOTE || salon_.Entrants().empty()) return {};
        std::string s = Section(Dit("On frappe à ta porte", "Someone is at your door"));
        for (const S::Entrant& e : salon_.Entrants()) {
            const std::string n = std::to_string(e.numero);
            const std::string repere = e.repere.empty() ? std::string(". ") : Dit(", repère ", ", marker ") + e.repere + ". ";
            const std::string voir = Dit("Cette personne verra les noms des membres et l'argent de la campagne.", "This person will see the members' names and the campaign's money.");
            if (e.faux) {  // il se fait peut-etre passer pour un autre : jamais « membre » ici, et « Refuser » d'abord
                s += Rangee("online.entrant." + n, "i", Dit("méfie-toi", "careful"), Dit("Ce n'est PAS ton ami ", "This is NOT your friend ") + e.nom, Dit("Même nom, autre identité", "Same name, other identity") + repere + voir,
                            "online.refuse." + n + "=" + Dit("Refuser", "Refuse") + "|online.entre." + n + "=" + Dit("Accepter ce soir", "Accept tonight"));
                continue;
            }
            const std::string qui = !e.ami.empty() ? Dit("C'est bien ton ami ", "This is your friend ") + e.ami + repere : e.membre ? Dit("Déjà membre de la campagne", "Already a campaign member") + repere
                                    : e.repere.empty() ? std::string() : Dit("Pas dans ta liste d'amis", "Not in your friends list") + repere;
            s += Rangee("online.entrant." + n, "i", Dit("attend", "waiting"), e.nom + Dit(" veut entrer", " wants to join"), qui + voir,
                        "online.entre." + n + "=" + Dit("Accepter", "Accept") + "|online.membre." + n + "=" + Dit("Comme membre", "As a member") + "|online.refuse." + n + "=" + Dit("Refuser", "Refuse"));
        }
        return s + Rangee("online.entrants", "i", Dit("à savoir", "to know"), Dit("Avant de dire oui", "Before you say yes"),
                          Dit("Accepter : pour ce soir. Membre : invité aussi dans la campagne. Un doute ? Demande à ton ami, hors du jeu.", "Accept: for tonight. Member: also invited to the campaign. In doubt? Ask your friend, outside the game."), "");
    }
    // Les deux roles des « colis » : la bibliotheque donne le premier qui est libre, donc a deux joueurs deux fois le meme, et la mission ne partirait pas.
    struct Role2 { const char *mot, *fr, *en; };
    static constexpr Role2 kRoles[] = {{"eclaireur", "éclaireur", "scout"}, {"porteur", "porteur", "carrier"}};
    std::string MonRole() const {
        const auto r = salon_.LaMission().roles.find(MonIdentite());
        return r == salon_.LaMission().roles.end() ? std::string() : r->second;
    }
    std::string DuRole(const std::string& mot) const {
        for (const Role2& r : kRoles)
            if (mot == r.mot) return std::string(" (") + Dit(r.fr, r.en) + ")";
        return {};
    }
    std::string LaMission() const {
        const S::Mission& m = salon_.LaMission();
        const std::string& moi = MonIdentite();
        if (m.phase == S::Mission::Aucune)  // la bibliotheque n'en porte qu'une pour l'instant, et ne dit pas lesquelles : son nom est donc ecrit ici
            return moi.empty() ? std::string()
                               : Section("Mission") + Rangee("online.proposer.colis", "b", Dit("Proposer", "Offer"), Dit("Les colis oubliés", "The lost parcels"),
                                                             Dit("De 2 à 4 joueurs. Chacun dit s'il en est, accepte sa part, puis l'hôte lance la mission.", "2 to 4 players. Everyone says they are in, accepts their share, then the host starts it."), "");
        const bool mene = Mene(), dedans = m.Dedans(moi);
        const auto part = m.part.find(moi);
        std::string b;
        const auto bouton = [&b](const char* id, const std::string& nom) { b += (b.empty() ? "" : "|") + std::string("online.mission.") + id + "=" + nom; };
        if (m.phase == S::Mission::Proposee) {
            if (!dedans) bouton("oui", Dit("J'en suis", "I'm in"));
            else if (!m.Accord(moi) && part != m.part.end()) bouton("part", Dit("J'accepte ", "I accept ") + std::to_string(part->second) + Dit(" %", "%"));
            if (dedans && m.mission == "colis") bouton("role", MonRole() == kRoles[0].mot ? Dit("Être porteur", "Be a carrier") : Dit("Être éclaireur", "Be a scout"));
            if (dedans || moi.empty()) bouton("non", Dit("Je n'en suis plus", "I'm out"));
            if (partie_.Phase() == HNH_HOTE) bouton("partir", Dit("C'est parti", "Let's go"));
        } else {
            if (mene && m.phase == S::Mission::Ratee) bouton("reprendre", Dit("Recommencer", "Try again"));
            if (mene) bouton("abandonner", Sur("abandonner") ? Dit("Oui, abandonner", "Yes, give up") : Dit("Abandonner", "Give up"));
            else bouton("non", Dit("Je n'en suis plus", "I'm out"));
        }
        std::string s = Section("Mission");
        s += Rangee("online.mission", "i", m.phase == S::Mission::Proposee ? Dit("proposée", "offered") : m.phase == S::Mission::EnCours ? Dit("en cours", "under way") : Dit("ratée", "failed"),
                    m.titre.empty() ? "?" : m.titre, m.resume.empty() ? Dit("Une mission à plusieurs.", "A mission for several players.") : m.resume, b);
        if (m.phase == S::Mission::Proposee && partie_.Phase() == HNH_HOTE)
            for (const auto& [id, n] : m.part) {
                const std::uint32_t p = salon_.Place(id);
                if (id == moi || p >= S::kPlaces || !m.Dedans(id)) continue;
                const std::string place = std::to_string(p);
                s += Rangee("online.part." + place, "i", std::to_string(n) + Dit(" %", "%") + (m.Accord(id) ? Dit(", accepté", ", accepted") : ""), Dit("La part de ", "Share of ") + Joueur(p) + DuRole(m.roles.count(id) ? m.roles.at(id) : std::string()),
                            Dit("Elle se prend sur la tienne. Si tu changes une part, chacun doit accepter de nouveau.", "It comes out of yours. If you change a share, everyone must accept again."),
                            "online.part.plus." + place + "=" + Dit("Plus 5 %", "5% more") + "|online.part.moins." + place + "=" + Dit("Moins 5 %", "5% less"));
            }
        if (m.attente && dedans && m.phase == S::Mission::EnCours)
            s += Rangee("online.mission.attente", "i", "vote", Dit("Il manque un joueur", "A player is missing"),
                        Dit("La majorité décide. Continuer sans lui : il garde sa place et peut revenir. Ou reprendre tous au dernier point.",
                            "The majority decides. Go on without them: they keep their place and can come back. Or all go back to the last checkpoint."),
                        std::string("online.mission.reduit=") + Dit("Continuer sans lui", "Go on without") + "|online.mission.point=" + Dit("Reprendre au point", "Back to checkpoint"));
        if (m.phase != S::Mission::EnCours || m.objectif.empty()) return s;
        const bool guide = guide_ == Guide::Objectif;
        float ou[3];
        return s + Rangee("online.objectif", "i", m.arrive ? std::string(Dit("tu y es", "you are there")) : m.lieu ? Loin(Distance(m.pos)) : m.total ? std::to_string(m.faits) + Dit(" sur ", " of ") + std::to_string(m.total) : Dit("en cours", "under way"),
                          Dit("Objectif", "Objective"), hnh_online::lignes::Montrable(m.objectif, m.sur ? 130 : 92) + (m.sur ? "" : Dit(" (Lieu pas encore vérifié en jeu.)", " (Place not checked in game yet.)")),
                          OuAller(ou) ? std::string("online.objectif.guide=") + (guide ? Dit("Ne plus guider", "Stop guiding") : Dit("Me guider", "Guide me"))
                          : m.scene && dedans ? std::string("online.mission.passer=") + Dit("Passer la scène", "Skip the scene") : std::string());
    }
    // Les defis communs des mods. Avant le premier point, la partie n'en dit rien : ils n'apparaissent qu'ensuite.
    std::string LesDefis() const {
        std::string s;
        for (const auto& [nom, d] : salon_.Defis()) {
            const std::string id = nom.substr(4);
            const bool guide = guide_ == Guide::Defi && guideDefi_ == nom;
            s += Rangee("online.defi." + id, "i", d.fini ? std::string(Dit("réussi", "done")) : !d.etape ? std::string(Dit("à faire", "to do")) : std::to_string(d.etape) + Dit(" sur ", " of ") + std::to_string(d.sur), Dit("Défi commun", "Shared challenge"),
                        hnh_online::lignes::Montrable(d.texte, 70) + (d.lieu ? Dit(" Prochain point : ", " Next point: ") + Vers(d.pos) : ""),
                        d.lieu ? "online.guide." + id + "=" + (guide ? Dit("Ne plus guider", "Stop guiding") : Dit("Me guider", "Guide me")) : std::string());
        }
        return s.empty() ? s : Section(Dit("Défis des mods", "Mod challenges")) + s;
    }
    std::string LaCampagne() const {
        const S::Campagne& c = salon_.LaCampagne();
        const std::string& moi = MonIdentite();
        std::string s;
        if (!moi.empty() && c.Invite(moi))
            s += Rangee("online.campagne.invitation", "i", Dit("invitation", "invitation"),
                        c.nom.empty() ? std::string(Dit("Rejoindre la campagne ?", "Join the campaign?")) : Dit("Rejoindre la campagne « ", "Join the campaign “") + hnh_online::lignes::Montrable(c.nom, 30) + Dit(" » ?", "”?"),
                        Dit("Oui : tu en gardes une copie sur ton PC, et tu peux la reprendre demain, même sans l'hôte.", "Yes: you keep a copy on your PC, and can carry on with it tomorrow, even without the host."),
                        std::string("online.campagne.oui=") + Dit("Oui", "Yes") + "|online.campagne.non=" + Dit("Non", "No"));
        if (!c.nom.empty())
            s += Rangee("online.campagne", "i", std::to_string(c.argent) + " $", c.nom,
                        std::to_string(c.membres.size()) + Dit(" membre(s), ", " member(s), ") + std::to_string(c.missions) + Dit(" mission(s) réussie(s). ", " mission(s) done. ") + (moi.empty() || !c.bourses.count(moi) ? std::string() : Dit("À toi : ", "Yours: ") + std::to_string(c.bourses.find(moi)->second) + " $. ") +
                            Dit("À côté, la caisse commune. Cet argent reste dans la campagne.", "Beside it, the shared fund. This money stays in the campaign."), "");
        for (std::uint32_t p = 0; p < HNH_JOUEURS && c.Gere(moi); ++p) {  // le proprietaire ou un gestionnaire invite ceux qui sont la
            const S::Joueur* const j = salon_.Qui(p);
            if (!j || !j->present || j->id.empty() || c.Membre(j->id)) continue;
            const std::string n = "online.campagne.inviter." + std::to_string(p);
            if (c.Invite(j->id)) s += Rangee(n, "i", Dit("invité", "invited"), Joueur(p), Dit("Il n'a pas encore répondu à ton invitation dans la campagne.", "They have not answered your campaign invitation yet."), "");
            else
                s += Rangee(n, "b", Dit("Inviter", "Invite"), Dit("Dans la campagne : ", "To the campaign: ") + Joueur(p),
                            Dit("Il en garde une copie, et peut la reprendre demain, même sans toi. L'inviter ne le fait pas sortir de la partie.", "They keep a copy, and can carry on with it tomorrow, even without you. They stay in this game."), "");
        }
        return s.empty() ? s : Section(Dit("Campagne", "Campaign")) + s;
    }
    std::string LeCiel() const {
        if (!Mene()) return {};
        return Section(Dit("Heure et ciel", "Time and sky")) +
               Rangee("online.heure", "i", Dit("pour tous", "for everyone"), Dit("L'heure de la partie", "The time of day"), Dit("L'hôte la change dans son jeu, et les autres la suivent.", "The host's game changes, and the others follow."),
                      std::string("online.heure.480=") + Dit("Matin", "Morning") + "|online.heure.1170=" + Dit("Soir", "Evening") + "|online.heure.60=" + Dit("Nuit", "Night")) +
               Rangee("online.ciel", "i", Dit("pour tous", "for everyone"), Dit("Le ciel de la partie", "The sky"), Dit("Il change en quelques secondes, chez tout le monde.", "It changes in a few seconds, for everyone."),
                      std::string("online.ciel.0=") + Dit("Dégagé", "Clear") + "|online.ciel.14=" + Dit("Pluie", "Rain") + "|online.ciel.18=" + Dit("Orage", "Storm"));
    }
    std::string LesPoints() const {
        const std::string& moi = MonIdentite();
        std::string s = Section(Dit("Points sur la carte", "Points on the map"));
        s += Rangee("online.point", "b", Dit("Montrer", "Show"), Dit("Montrer mon point de la carte", "Show my map point"),
                    Dit("Pose d'abord un point sur la carte du jeu. Tous les joueurs le verront ici, avec la distance.", "First set a point on the game's map. Every player will see it here, with the distance."),
                    salon_.GroupeDe(moi) ? std::string("online.point.groupe=") + Dit("À mon groupe", "To my group") : std::string());
        int montres = 0;
        for (auto it = salon_.Points().rbegin(); it != salon_.Points().rend() && montres < 6; ++it) {  // les plus neufs
            const auto& [m, p] = *it;
            if (!salon_.PourMoi(p, MaPlace())) continue;
            ++montres;
            const std::string n = std::to_string(m);
            std::string b = "online.point.guide." + n + "=" + (guide_ == Guide::Point && guidePoint_ == m ? Dit("Ne plus guider", "Stop guiding") : Dit("Me guider", "Guide me"));
            if (!moi.empty() && p.de == moi) b += "|online.point.efface." + n + "=" + Dit("Effacer", "Remove");
            s += Rangee("online.point.m" + n, "i", Loin(Distance(p.pos)), DuPoint(p) + (p.groupe ? Dit(" (groupe)", " (group)") : ""), Dit("Pour toi : ", "From where you are: ") + Vers(p.pos), b);
        }
        return s;
    }
    std::string LeChat() const {
        const bool groupe = salon_.GroupeDe(MonIdentite()) != 0;
        const auto boutons = [&](const std::string& id, const char* dire) { return id + ".tous=" + dire + (groupe ? "|" + id + ".groupe=" + Dit("À mon groupe", "To my group") : ""); };
        const auto& phrases = LesPhrases();
        std::string s = Section("Chat");
        s += F::Ligne({"O", "online.dire", "c", "ue", std::to_string(vite_), "0", std::to_string(phrases.size() - 1), "1", "0", "", boutons("online.dire", Dit("Dire", "Say")), Dit("Dire vite", "Quick words"),
                       Dit("Choisis une phrase, puis « Dire ». Les autres joueurs la voient à l'écran.", "Choose a sentence, then “Say”. The other players see it on screen.")});
        std::vector<std::string> l{"L", "online.dire"};
        for (const char* p : phrases) l.push_back(p);
        s += F::Ligne(l);
        if (brouillon_.empty())
            s += Rangee("online.coller", "b", Dit("Préparer", "Prepare"), Dit("Dire le texte copié", "Say the copied text"),
                        Dit("Écris ton message ailleurs, copie-le, puis appuie ici : tu le verras avant de l'envoyer.", "Write your message elsewhere, copy it, then press here: you will see it before sending."), "");
        else
            s += Rangee("online.brouillon", "i", Dit("pas encore envoyé", "not sent yet"), Dit("Ton message", "Your message"), brouillon_, boutons("online.brouillon", Dit("Envoyer", "Send")) + "|online.brouillon.jeter=" + Dit("Effacer", "Remove"));
        const auto& t = salon_.Paroles();
        for (std::size_t k = t.size() > 5 ? t.size() - 5 : 0; k < t.size(); ++k)  // les cinq dernieres, dans l'ordre
            s += Rangee("online.parole." + std::to_string(k), "i", t[k].groupe ? Dit("au groupe", "to the group") : Dit("à tous", "to everyone"),
                        t[k].place == MaPlace() ? std::string(Dit("Toi", "You")) : t[k].nom.empty() ? Joueur(t[k].place) : t[k].nom, hnh_online::lignes::Montrable(t[k].texte, kParoleMax), "");
        return s;
    }
    std::string LeGroupe() const {
        const std::string& moi = MonIdentite();
        if (moi.empty()) return {};  // sans mon identite, rien ne dit dans quel groupe je suis
        std::string s = Section(Dit("Groupe", "Group"));
        const S::Invite* const i = salon_.MonInvitation(moi);
        const std::uint32_t mien = salon_.GroupeDe(moi);
        if (i && !mien) {
            const std::string n = std::to_string(i->groupe);
            s += Rangee("online.groupe.invitation", "i", Dit("invitation", "invitation"), DeQui(i->par) + Dit(" t'invite dans son groupe", " invites you to their group"),
                        Dit("Un groupe a ses points sur la carte et son chat à lui.", "A group has its own map points and its own chat."),
                        "online.groupe.oui." + n + "=" + Dit("Accepter", "Accept") + "|online.groupe.non." + n + "=" + Dit("Refuser", "Refuse"));
        }
        const S::Groupe* const g = salon_.LeGroupe(mien);
        if (!g)
            return s + Rangee("online.groupe.creer", "b", Dit("Créer", "Create"), Dit("Faire un groupe", "Make a group"),
                              Dit("Il a ses points sur la carte et son chat à lui. Invite ensuite les joueurs avec leur bouton.", "It has its own map points and chat. Then invite players with their button."), "");
        std::string noms;
        for (const std::string& m : g->membres) noms += (noms.empty() ? "" : ", ") + (m == moi ? std::string(Dit("toi", "you")) : DeQui(m)) + (m == g->chef ? Dit(" (chef)", " (leader)") : "");
        return s + Rangee("online.groupe", "i", std::to_string(g->membres.size()) + (g->membres.size() > 1 ? Dit(" joueurs", " players") : Dit(" joueur", " player")), Dit("Ton groupe", "Your group"),
                          hnh_online::lignes::Montrable(noms, 130), std::string("online.groupe.quitter=") + Dit("Quitter", "Leave"));
    }
    // Jamais vu en jeu : coupe tant que le joueur ne le demande pas, et chacun pour soi.
    std::string LaPorte() const {
        std::string s = Section(Dit("Portes, à l'essai", "Doors, being tested"));
        s += F::Ligne({"O", "online.portes", "t", "ue", portes_ ? "1" : "0", "0", "1", "1", "0", "", "", Dit("Portes communes", "Shared doors"),
                       Dit("Cochée : une porte ouverte par un joueur s'ouvre aussi chez toi. Les portes coulissantes n'en sont pas encore.", "On: a door opened by a player opens in your game too. Sliding doors are not covered yet.")});
        if (portes_)
            s += Rangee("online.porte", "b", Dit("Ouvrir, fermer", "Open, close"), Dit("La porte devant toi", "The door in front of you"),
                        Dit("Mets-toi juste devant, puis appuie : elle s'ouvre, ou se ferme, pour tous ceux qui ont coché la case.", "Stand right in front, then press: it opens, or closes, for everyone who ticked the box."), "");
        return s;
    }
    void Portes(bool oui) {
        if (!partie_.Parle()) return;
        const char* const manque = oui ? hnh_online::portes::Manque() : nullptr;
        if (manque) return f_.Dire(F::Non, std::string(Dit("Ton jeu n'a pas la fonction ", "Your game does not have the function ")) + manque + ".");
        portes_ = oui;
        if (!oui) hnh_online::portes::Retirer();
        f_.Dire(oui ? F::Bien : F::Info, oui ? Dit("Portes communes : activé, à l'essai.", "Shared doors: on, being tested.") : Dit("Portes communes : désactivé.", "Shared doors: off."));
    }
    void OuvrirLaPorte() {
        hnh_online::CleDePorte c;
        if (!portes_) return f_.Dire(F::Info, Dit("Coche d'abord « Portes communes ».", "Tick “Shared doors” first."));
        if (!DansLeMonde()) return;
        if (!hnh_online::portes::Trouver(partie_.Ici().moi, c)) return f_.Dire(F::Info, Dit("Aucune porte reconnue juste devant toi.", "No door recognised right in front of you."));
        const hnh_online::EtatDePorte etat = hnh_online::portes::Voulu(salon_, c);
        if (etat == hnh_online::EtatDePorte::Verrouillee && partie_.Phase() != HNH_HOTE) return f_.Dire(F::Info, Dit("Cette porte est verrouillée par l'hôte.", "This door is locked by the host."));
        Demander(Ecrire("monde", "porte").Entier("modele", c.modele).Entier("x", c.x).Entier("y", c.y).Entier("z", c.z).Texte("etat", etat == hnh_online::EtatDePorte::Fermee ? "ouverte" : "fermee"),
                 Dit("C'est demandé.", "Requested."));
    }
    static const std::vector<const char*>& LesPhrases() {
        static const std::vector<const char*> fr{"Salut !", "Suivez-moi.", "J'arrive.", "Attendez-moi.", "Monte, je conduis.", "Regarde la carte.", "Couvre-moi.", "J'ai besoin d'aide.", "On y va ?", "Prêt !", "Bien joué !", "Merci !",
                                                 "Une minute, je reviens.", "On arrête là."};
        static const std::vector<const char*> en{"Hi!", "Follow me.", "On my way.", "Wait for me.", "Get in, I'm driving.", "Check the map.", "Cover me.", "I need help.", "Shall we go?", "Ready!", "Well played!", "Thanks!",
                                                 "One minute, I'll be back.", "Let's stop here."};
        return anglais ? en : fr;
    }

    // « online.sortir.2 » : 2. Faux : ce n'est pas ce bouton.
    static bool Avec(const std::string& id, std::string_view debut, std::uint32_t& n) {
        if (id.size() <= debut.size() || id.compare(0, debut.size(), debut) != 0) return false;
        const char* const fin = id.data() + id.size();
        const auto r = std::from_chars(id.data() + debut.size(), fin, n);
        return r.ec == std::errc{} && r.ptr == fin;
    }
    // Un geste qu'on ne rattrape pas : le premier appui le demande, le second, dans les huit secondes, le fait.
    bool Sur(const std::string& quoi) const { return sur_ == quoi && maintenant_ - surA_ < kSurMs; }
    bool Confirme(const std::string& quoi, const std::string& question, bool auJournal = true) {
        if (Sur(quoi)) return sur_.clear(), true;
        sur_ = quoi;
        surA_ = maintenant_;
        f_.Dire(F::Info, question, auJournal);
        return false;
    }
    // Une demande part. La reponse viendra par une ligne : les faits si c'est oui, sa raison si c'est non.
    bool Demander(const Ecrire& e, const char* dit) {
        const std::int32_t r = partie_.Demander(e.Dite());
        if (r) f_.Dire(F::Non, r == -3 ? Dit("Doucement : trop de demandes d'un coup. Attends un instant.", "Easy: too many requests at once. Wait a moment.")
                             : r == -1 ? Dit("Tu n'es pas encore dans la partie : attends un instant.", "You are not in the game yet: wait a moment.")
                                       : Dit("La demande n'est pas partie. Réessaie dans un instant.", "The request was not sent. Try again in a moment."));
        else if (dit) f_.Dire(F::Bien, dit);
        return !r;
    }
    bool AgirEnSeance(const std::string& id) {
        const char* const demande = Dit("C'est demandé.", "Requested.");
        const S::Mission& m = salon_.LaMission();
        std::uint32_t n = 0;
        if (Avec(id, "online.entre.", n)) Repondre(n, "invite");
        else if (Avec(id, "online.membre.", n)) Repondre(n, "membre");
        else if (Avec(id, "online.refuse.", n)) Repondre(n, nullptr);
        else if (Avec(id, "online.sortir.", n)) Sortir(n);
        else if (Avec(id, "online.passer.", n)) Passer(n);
        else if (id == "online.pause.attendre" && salon_.LaPause() != S::Pause::Non) attend_ = true;
        else if (id == "online.pause.seul") Continuer();
        else if (id == "online.pause.sans") SansEux();
        else if (Avec(id, "online.inviter.", n)) {
            const S::Joueur* const j = salon_.Qui(n);
            if (!j || j->id.empty()) f_.Dire(F::Info, Dit("Ce joueur n'est plus là.", "This player is gone."));
            else Demander(Ecrire("social", "inviter").Texte("qui", j->id), Dit("Invitation envoyée : elle vaut une minute.", "Invitation sent: it lasts a minute."));
        } else if (id == "online.groupe.creer") Demander(Ecrire("social", "creer"), demande);
        else if (id == "online.groupe.quitter") Demander(Ecrire("social", "quitter"), Dit("Tu quittes ton groupe.", "You are leaving your group."));
        else if (Avec(id, "online.groupe.oui.", n)) Demander(Ecrire("social", "accepter").Entier("g", n), Dit("Tu entres dans le groupe.", "You are joining the group."));
        else if (Avec(id, "online.groupe.non.", n)) Demander(Ecrire("social", "decliner").Entier("g", n), Dit("Invitation refusée.", "Invitation declined."));
        else if (id == "online.point" || id == "online.point.groupe") Montrer(id == "online.point");
        else if ((id == "online.suite.oui" || id == "online.suite.non") && !salon_.Suite().empty()) {
            if (Demander(Ecrire("hote", id == "online.suite.oui" ? "oui" : "non"), demande)) salon_.SuiteDite();
        }
        else if (Avec(id, "online.point.guide.", n)) {
            const bool oui = salon_.Points().count(n) && !(guide_ == Guide::Point && guidePoint_ == n);
            guide_ = oui ? Guide::Point : Guide::Rien;
            guidePoint_ = n;
            f_.Dire(F::Info, oui ? Dit("Ferme la fenêtre : la distance et la direction s'affichent à l'écran.", "Close the window: the distance and direction show on screen.") : Dit("Le guide est coupé.", "The guide is off."));
        } else if (id == "online.objectif.guide") guide_ = guide_ == Guide::Objectif ? Guide::Rien : Guide::Objectif;
        else if (Avec(id, "online.point.efface.", n)) Demander(Ecrire("social", "effacer").Entier("m", n), Dit("Ton point est effacé.", "Your point is removed."));
        else if (id == "online.dire" || id == "online.dire.tous" || id == "online.dire.groupe") Parler(LesPhrases()[static_cast<std::size_t>(vite_)], id == "online.dire.groupe");
        else if (id == "online.coller") Coller();
        else if (id == "online.portes") Portes(!portes_);
        else if (id == "online.porte") OuvrirLaPorte();
        else if ((id == "online.brouillon.tous" || id == "online.brouillon.groupe") && !brouillon_.empty()) {
            if (Parler(brouillon_, id == "online.brouillon.groupe")) brouillon_.clear();
        } else if (id == "online.brouillon.jeter") brouillon_.clear();
        else if (id == "online.pret.oui" || id == "online.pret.non") Demander(Ecrire("social", "pret").Oui("oui", id == "online.pret.oui"), demande);
        else if (id == "online.passif.oui") Demander(Ecrire("social", "passif").Oui("actif", true), Dit("Mode passif : demandé. Personne ne te blessera, et tu ne blesseras personne.", "Passive mode: requested. Nobody will hurt you, and you will hurt nobody."));
        else if (id == "online.passif.non") Demander(Ecrire("social", "passif").Oui("actif", false), Dit("Il s'arrête dans dix secondes.", "It stops in ten seconds."));
        else if (id == "online.proposer.colis") Demander(Ecrire("mission", "proposer").Texte("mission", "colis"), demande);
        else if (id == "online.campagne.oui" || id == "online.campagne.non") Demander(Ecrire("campagne", id == "online.campagne.oui" ? "accepter" : "refuser"), demande);
        else if (Avec(id, "online.campagne.inviter.", n)) {
            const S::Joueur* const j = salon_.Qui(n);
            if (!j || j->id.empty()) f_.Dire(F::Info, Dit("Ce joueur n'est plus là.", "This player is gone."));
            else Demander(Ecrire("campagne", "inviter").Texte("joueur", j->id).Texte("nom", j->nom.empty() ? "?" : j->nom).Texte("role", "membre"), Dit("Invitation envoyée : il répond dans son menu (F4).", "Invitation sent: they answer in their menu (F4)."));
        } else if (Avec(id, "online.part.plus.", n)) Partager(n, 5);
        else if (Avec(id, "online.part.moins.", n)) Partager(n, -5);
        else if (Avec(id, "online.heure.", n) && n < 1440) Demander(Ecrire("monde", "heure").Entier("minutes", n), demande);
        else if (Avec(id, "online.ciel.", n) && n < std::size(kTemps)) Demander(Ecrire("monde", "meteo").Entier("type", kTemps[n].cle), demande);
        else if (id.rfind("online.guide.", 0) == 0) {
            const std::string nom = "mod:" + id.substr(13);
            const bool oui = salon_.Defis().count(nom) && !(guide_ == Guide::Defi && guideDefi_ == nom);
            guide_ = oui ? Guide::Defi : Guide::Rien;
            guideDefi_ = nom;
        }
        else if (id == "online.mission.oui" || id == "online.mission.role") {
            Ecrire e("mission", "pret");
            e.Oui("pret", true);
            if (m.mission == "colis") e.Texte("role", id == "online.mission.role" ? kRoles[MonRole() == kRoles[0].mot].mot : kRoles[m.Combien(kRoles[0].mot) > m.Combien(kRoles[1].mot)].mot);
            Demander(e, demande);
        }
        else if (id == "online.mission.non") Demander(Ecrire("mission", "pret").Oui("pret", false), demande);
        else if (id == "online.mission.part") Demander(Ecrire("mission", "accepter").Entier("version", m.parts), demande);
        else if (id == "online.mission.partir") Demander(Ecrire("mission", "demarrer"), demande);
        else if (id == "online.mission.reprendre") Demander(Ecrire("mission", "reprendre"), demande);
        else if (id == "online.mission.passer") Demander(DeLEtape("cine_passer"), Dit("Tu veux passer la scène : elle passe si les autres aussi.", "You want to skip the scene: it is skipped if the others do too."));
        else if (id == "online.mission.reduit") Demander(DeLEtape("continuer").Texte("choix", "reduit"), Dit("Ton vote : continuer sans lui.", "Your vote: go on without them."));
        else if (id == "online.mission.point") Demander(DeLEtape("continuer").Texte("choix", "point"), Dit("Ton vote : reprendre au dernier point.", "Your vote: back to the last checkpoint."));
        else if (id == "online.mission.abandonner") {
            if (Confirme("abandonner", Dit("La mission s'arrête pour tout le monde. Appuie encore pour confirmer.", "The mission stops for everyone. Press again to confirm."))) Demander(Ecrire("mission", "abandonner"), demande);
        } else return false;
        return true;
    }
    // L'hote change la part d'un joueur, sur la sienne. Le total reste 100 : la bibliotheque refuse tout autre partage.
    void Partager(std::uint32_t place, int de) {
        const S::Mission& m = salon_.LaMission();
        std::map<std::uint32_t, int> parts;
        for (const auto& [id, n] : m.part)
            if (const std::uint32_t p = salon_.Place(id); p < S::kPlaces) parts[p] = static_cast<int>(n);
        const auto lui = parts.find(place), moi = parts.find(MaPlace());
        if (m.phase != S::Mission::Proposee || lui == parts.end() || lui == moi) return f_.Dire(F::Info, Dit("Ce joueur n'est pas dans la mission.", "This player is not in the mission."));
        if (moi == parts.end()) return f_.Dire(F::Info, Dit("Dis d'abord « J'en suis » : la différence se prend sur ta part.", "Say “I'm in” first: the difference comes out of your share."));
        const int bouge = de > 0 ? std::min(de, moi->second) : -std::min(-de, lui->second);
        if (!bouge) return f_.Dire(F::Info, Dit("Il n'y a plus rien à déplacer.", "There is nothing left to move."));
        lui->second += bouge;
        moi->second -= bouge;
        Ecrire e("mission", "parts");
        for (const auto& [p, n] : parts) e.Entier("p" + std::to_string(p), n);
        Demander(e, Dit("Parts proposées : chacun doit les accepter.", "Shares offered: everyone must accept them."));
    }
    void Repondre(std::uint32_t numero, const char* role) {
        const S::Entrant* const e = salon_.LEntrant(numero);
        if (!e) return f_.Dire(F::Info, Dit("Il n'attend plus.", "They are no longer waiting."));
        if (e->faux && role && std::string_view(role) == "membre") return f_.Dire(F::Non, Dit("Pas comme membre : ce n'est pas l'ami dont il porte le nom.", "Not as a member: this is not the friend whose name they use."));
        Ecrire d("entree", role ? "oui" : "non");
        d.Texte("id", e->id);
        if (role) d.Texte("role", role);
        if (!Demander(d, nullptr)) return;
        f_.Dire(F::Bien, e->nom + (role ? Dit(" : tu lui as ouvert.", ": you let them in.") : Dit(" : tu as dit non.", ": you said no.")), false);
        if (role && std::string_view(role) == "membre" && accueillis_.size() < HNH_JOUEURS) accueillis_.push_back(e->id);
        salon_.Repondu(numero);
    }
    // Accepte « comme membre » : dans une campagne, seuls ses membres le sont. L'invitation part donc des que la personne est la ; elle dit oui ou non.
    void Accueillir() {
        std::erase_if(accueillis_, [&](const std::string& id) {
            const std::uint32_t p = salon_.Place(id);
            const S::Joueur* const j = p < HNH_JOUEURS ? salon_.Qui(p) : nullptr;
            if (!j || !j->present) return false;
            const S::Campagne& c = salon_.LaCampagne();
            if (c.Gere(MonIdentite()) && !c.Membre(id)) Demander(Ecrire("campagne", "inviter").Texte("joueur", id).Texte("nom", j->nom.empty() ? "?" : j->nom).Texte("role", "membre"), nullptr);
            return true;
        });
    }
    void Sortir(std::uint32_t p) {
        const hnh_online::Contexte& c = partie_.Ici();
        if (partie_.Phase() != HNH_HOTE) return f_.Dire(F::Info, Dit("Seul l'hôte de la partie peut faire sortir quelqu'un.", "Only the host of the game can remove someone."));
        if (p >= HNH_JOUEURS || p == c.ma_place || !(c.presents >> p & 1u)) return f_.Dire(F::Info, Dit("Ce joueur n'est plus là.", "This player is gone."));
        const std::string nom = Joueur(p);  // avec la place : si un autre l'a prise entre les deux appuis, il faut redemander
        if (!Confirme("sortir" + std::to_string(p) + nom, nom + Dit(" : dehors pour toute la partie, même avec le code. Appuie encore pour confirmer.", ": out for the whole game, even with the code. Press again to confirm."), false)) return;
        if (Demander(Ecrire("joueur", "sortir").Entier("place", p).Texte("texte", Dit("L'hôte t'a fait sortir de la partie.", "The host removed you from the game.")), nullptr))
            f_.Dire(F::Bien, nom + Dit(" : il sort de la partie.", ": they are leaving the game."), false);
    }
    // L'hote confie la partie a un membre : son PC la tiendra. En deux appuis, et l'autre doit encore dire oui.
    void Passer(std::uint32_t p) {
        if (partie_.Phase() != HNH_HOTE) return f_.Dire(F::Info, Dit("Seul l'hôte de la partie peut passer la main.", "Only the host of the game can hand it over."));
        if (!Peut(p)) return f_.Dire(F::Info, Dit("Il faut un membre de la campagne qui soit là.", "It takes a campaign member who is here."));
        const std::string nom = Joueur(p);
        if (!Confirme("passer" + std::to_string(p) + nom, nom + Dit(" : son PC tiendra la partie pour tout le monde. Appuie encore pour confirmer.", ": their PC will hold the game for everyone. Press again to confirm."), false)) return;
        if (Demander(Ecrire("hote", "ceder").Entier("place", p), nullptr)) f_.Dire(F::Info, nom + Dit(" : on lui demande s'il prend la suite.", ": they are being asked to take over."), false);
    }
    // L'hote ne revient pas : un membre continue sur sa copie. En deux appuis : les deux versions ne se rejoignent plus.
    void Continuer() {
        const S::Pause p = salon_.LaPause();
        if (p == S::Pause::Non || p == S::Pause::Absents || partie_.Phase() == HNH_HOTE) return f_.Dire(F::Info, Dit("L'hôte est là : rien à reprendre.", "The host is here: nothing to take over."));
        if (!salon_.LaCampagne().Membre(MonIdentite())) return f_.Dire(F::Info, Dit("Il faut être membre de la campagne pour la continuer.", "Only a campaign member can go on with it."));
        if (!Confirme("seul", Dit("Ce sera une autre version de la campagne, à part de celle de l'hôte. Appuie encore pour confirmer.", "It will be another version of the campaign, apart from the host's. Press again to confirm."))) return;
        Demander(Ecrire("hote", "a_part"), Dit("Tu continues de ton côté. Les autres devront te rejoindre avec ton code.", "You are going on by yourself. The others will have to join you with your code."));
    }
    // Chez l'hote : la partie repart sans attendre. En deux appuis : la bibliotheque en fait une version a part, meme un joueur encore la doit revenir.
    void SansEux() {
        if (salon_.LaPause() != S::Pause::Absents || partie_.Phase() != HNH_HOTE) return f_.Dire(F::Info, Dit("La partie n'est pas en pause.", "The game is not paused."));
        if (!Confirme("sans", Dit("La partie repart sans attendre. Ceux qui étaient encore là devront peut-être revenir avec ton code. Appuie encore pour confirmer.", "The game goes on without waiting. Those who were still here may have to come back with your code. Press again to confirm."), false)) return;
        Demander(Ecrire("hote", "a_part"), Dit("La partie reprend sans eux.", "The game goes on without them."));
    }
    // Le point que le joueur a pose sur la carte du jeu : les memes questions que « Aller au point de la carte ».
    void Montrer(bool tous) {
        namespace A = shvi::nativedb::all;
        for (const char* n : {"IS_WAYPOINT_ACTIVE", "_GET_WAYPOINT_COORDS"})
            if (!shvi::native_exists(shvi::sdk::EngineHash(n))) return f_.Dire(F::Non, std::string(Dit("Ton jeu n'a pas la fonction ", "Your game does not have the function ")) + n + ".");
        if (!A::IS_WAYPOINT_ACTIVE()) return f_.Dire(F::Info, Dit("Pose d'abord un point sur la carte du jeu.", "Set a point on the game's map first."));
        const auto v = A::_GET_WAYPOINT_COORDS();
        if (!std::isfinite(v.x) || !std::isfinite(v.y) || !std::isfinite(v.z) || (v.x == 0.0f && v.y == 0.0f)) return f_.Dire(F::Non, Dit("Le jeu n'a pas donné ce point. Repose-le sur la carte.", "The game did not give this point. Set it again on the map."));
        Demander(Ecrire("social", "marquer").Entier("x", std::llround(v.x)).Entier("y", std::llround(v.y)).Entier("z", std::llround(v.z)).Entier("genre", 0).Oui("tous", tous),
                 Dit("Ton point est montré pendant deux minutes.", "Your point is shown for two minutes."));
    }
    bool Parler(const std::string& texte, bool groupe) { return Demander(Ecrire("chat", "dire").Texte("texte", texte).Oui("groupe", groupe), Dit("C'est dit.", "Said.")); }
    void Coller() {
        brouillon_ = hnh_online::lignes::Montrable(lirePapiers(), kParoleMax);
        if (brouillon_.find_first_not_of(' ') != std::string::npos) return f_.Dire(F::Info, Dit("Relis ton message, puis appuie sur « Envoyer ».", "Read your message again, then press “Send”."));
        brouillon_.clear();
        f_.Dire(F::Info, Dit("Rien à dire : copie d'abord un texte.", "Nothing to say: copy some text first."));
    }

    F& f_;
    hnh_online::Partie partie_;
    S salon_;
    hnh_online::Suivi suivi_;
    hnh_online::CodeLocal codeLocal_;
    std::uint32_t guideJoueur_ = HNH_JOUEURS;
    bool montree_ = false, ordre_ = false, portes_ = false;
    bool attend_ = false;  // l'hote a disparu, et le joueur a choisi de l'attendre
    std::uint32_t maintenant_ = 0;
    std::deque<std::string> avis_;  // a dire a l'ecran, fenetre fermee
    std::uint32_t avisA_ = 0, surA_ = 0, guidePoint_ = 0;
    std::vector<std::string> accueillis_;  // acceptes « comme membre », pas encore invites dans la campagne
    std::uint32_t droitsA_ = 0;  // depuis quand on attend de savoir
    bool droitsVus_ = false, droitsDits_ = false, modsFermes_ = false;
    std::string brouillon_, codeDonne_, sur_, guideDefi_;
    int vite_ = 0;
    Guide guide_ = Guide::Rien;
};

}  // namespace trainer::hnh
