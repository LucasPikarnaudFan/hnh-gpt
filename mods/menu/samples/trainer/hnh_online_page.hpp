// SPDX-License-Identifier: GPL-3.0-or-later
// HNH : le « HNH Club », la page en ligne de la fenetre du menu (hnh_fenetre.hpp), a quatre joueurs : qui est dans la partie, quels amis sont connectes,
// qui m'invite, et la discussion. Coupee par defaut : elle ne se montre que si shvi\hnh_en_ligne.txt commence par 1, ou si LARP_HNH_EN_LIGNE vaut 1.
// Rien n'est charge avant « Créer une partie », « Rejoindre » ou « Voir mes amis ».
// Le presse-papiers n'est lu qu'au clic sur « Rejoindre » ou sur « Dire le texte copié » (et le texte se montre avant de partir), et ecrit qu'au clic
// sur « Copier le code ». Avec une bibliotheque qui parle (hnh_online_lignes.hpp), la page montre aussi qui frappe, les noms, la mission, les points
// montres, le chat et le groupe (hnh_online_salon.hpp) ; avec une ancienne, elle reste comme avant.
#pragma once
#include "hnh_langue.hpp"
#include "hnh_online.hpp"
#include "hnh_code_local.hpp"
#include "hnh_online_club.hpp"
#include "hnh_online_portes.hpp"
#include "hnh_online_reperes.hpp"
#include "hnh_online_carte.hpp"
#include "hnh_online_perso.hpp"
#include "hnh_online_radar.hpp"
#include "hnh_online_salon.hpp"
#include "hnh_online_suivi.hpp"

#include <charconv>
#include <cmath>
#include <cstring>
#include <deque>
#include <map>
#include <set>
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
    ~PageEnLigne() {  // ce qu'elle a branche ne lui survit pas
        auto& m = hnh_online::pouvoirs::M().mains;
        if (m.aQui == this) m = {};
    }
    PageEnLigne(const PageEnLigne&) = delete;
    PageEnLigne& operator=(const PageEnLigne&) = delete;
    // Les essais y mettent les leurs : le presse-papiers du joueur n'est jamais touche par un essai.
    std::function<std::string()> lirePapiers = papiers::Lire;
    std::function<bool(const std::string&)> ecrirePapiers = papiers::Ecrire;
    hnh_online::Partie& LaPartie() { return partie_; }
    std::uint32_t attenteDroits = 3000;  // ms : si la bibliotheque ne dit pas ce que la partie permet, c'est non

    void Dossier(const std::string& dossier) {
        codeLocal_.Ouvrir();
        perso_.Dossier(dossier);
        LireLeClub(dossier + "hnh_club.txt");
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
    // « Mon personnage » (hnh_online_perso.hpp).
    bool EssaiEnCours() const { return perso_.Tient(); }
    bool OuvrirCreateur() const { return perso_.AOuvrir(); }
    void AccuserCreateur() { perso_.Accuser(); }
    std::string OngletCreateur() { return perso_.Page(); }
    std::string OngletHote() { return HoteAutorise() ? PageHote() : std::string(); }
    // Appelé avant les raccourcis, commandes de fichier et touches F4. Un transfert
    // de rôle en cours ferme les actions sans attendre la trame des droits suivante.
    void Prevenir() {
        if constexpr (requires { f_.CouperLesMods(); f_.FermerLesMods(true); }) {
            if (ordre_ && !modsFermes_) { f_.FermerLesMods(true); modsFermes_=true; }
            if (!partie_.Active() || modsFermes_ || (partie_.HoteCourant() && salon_.LesDroits()==S::Droits::Permis)) return;
            salon_.OublierDroits();
            f_.FermerLesMods(true);
            modsFermes_=true;
            if (aEuLesMods_) {
                f_.CouperLesMods();
                aEuLesMods_=false;
            }
        }
    }

    // A chaque image. Sans partie : deux tests, et c'est tout ; ni le jeu, ni le clavier, ni la bibliotheque du reseau.
    void Suite(std::uint32_t now) {
        maintenant_ = now;
        if (partie_.Active()) {
            partie_.Clavier(!f_.ouverte_ && f_.aides_.devant() ? f_.aides_.enfoncee : nullptr);  // une touche tapee ailleurs n'est pas pour le jeu
            Brancher();
            hnh_online::pouvoirs::M().duMenu = f_.t_.ConfirmedSpawn();
            f_.t_.Veiller();
#if defined(HNH_ONLINE_PANTINS)
            if (f_.t_.SpawnPending()) hnh_online::pantins::VoitureEnCreation(now);  // le menu en fait naitre une : les autres morceaux attendent leur tour
#endif
            partie_.Tour(f_.t_.Context().ped, now);
            if (partie_.Parle()) Seance(now);
            if (partie_.Active()) {
                LesDroits(now);
                // Le reseau retrouve la partie apres une coupure : elle n'est pas finie, son personnage reste tel quel.
                perso_.Suivre(partie_.Dedans() || (perso_.Actif() && partie_.Phase() == HNH_REJOINT), partie_.EnMission(), now);
            }
            const auto& c=partie_.Ici();
            if (guide_ == Guide::Joueur && (guideJoueur_ >= HNH_JOUEURS || guideJoueur_ == c.ma_place ||
                    !(c.presents >> guideJoueur_ & 1u))) guide_=Guide::Rien;
        } else {
            if (!ordre_ && (droitsVus_ || modsFermes_)) FinDesDroits();
            if (partie_.AFinir()) partie_.Finir(now);
            if (ordre_ && Valid(f_.t_.Context().ped)) SuivreLOrdre();
        }
        SuivreLeClub(now);
        if (depart_.a) Partir(now);
        if (partie_.Active()) SuiviAnonyme(now,partie_.Phase());
        AutresVersions(now);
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
        if (!douces_.empty())
            if (std::string d = LaDouce(now); !d.empty()) return d;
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
        if (PourUnAutre(id, 0, true)) return true;
        if (!montree_ || !ANous(id)) return false;
        std::uint32_t indice=0;
        if (id.starts_with(kPerso)) return perso_.Agir(id);
        if (id.starts_with(kHote)) return ActionHote(id);
        if (AgirAuClub(id)) return true;
        if (id=="online.amis" || Avec(id,"online.ami.",indice)) {
            if (partie_.Phase()!=HNH_HOTE || !codeLocal_.Possible()) return false;
            std::string cible="ami";
            if (id!="online.amis") {
                if (indice>=codeLocal_.Amis().size()) return false;
                const auto& ami=codeLocal_.Amis()[indice];
                if (!Confirme("ami-"+ami.id,std::string(Dit("Inviter ","Invite "))+ami.nom+Dit(" ? Confirme en appuyant une seconde fois.","? Press again to confirm."),false)) return true;
                cible=ami.id;
            }
            if (codeLocal_.Inviter(cible)) f_.Dire(F::Info,Dit("Demande transmise au launcher.","Request sent to the launcher."),false);
            else f_.Dire(F::Non,Dit("Invitation en attente. Vérifie le launcher.","Invitation pending. Check the launcher."),false);
            return true;
        }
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
        if (PourUnAutre(id, v, false)) return true;
        if (!montree_) return false;
        if (id.starts_with(kPerso)) return perso_.Regler(id, v);
        if (id.starts_with(kHote)) return ReglerHote(id, v);
        if (id == "online.dire") {
            vite_ = v > 0 ? static_cast<int>(std::min(v, static_cast<double>(LesPhrases().size() - 1)) + 0.5) : 0;
            return true;
        }
        if (id == "online.portes") return Portes(v != 0), true;
        if (id == "online.annonces" || id == "online.visible" || id == "online.solo") return Regle(id, v != 0), true;
        if (id != "online.blessures") return false;
        Blessures(v != 0);
        return true;
    }

    // Fenetre fermee pendant une partie en ligne : le Club seul part au moteur, sous un autre nom. A l'ouverture suivante, aucune page ne porte plus ce
    // nom : F4 s'ouvre donc toujours sur le Club, tout en haut. En solo, F4 garde la page ou le joueur l'a laisse.
    bool Repliee() const { return montree_ && partie_.Active() && !f_.ouverte_ && !OuvrirCreateur(); }

    std::string Page() {
        if (!montree_) return {};
        if (std::exchange(vueOuverte_, f_.ouverte_) != f_.ouverte_) {  // F4 vient de s'ouvrir ou de se fermer : tout est replie, et les amis remis dans l'ordre
            fiche_ = HNH_JOUEURS;
            absents_ = false;
            club_.Ranger(false);
        } else club_.Ranger(f_.ouverte_);
        const std::uint32_t phase = partie_.Phase();
        const bool dedans = partie_.Active() && partie_.Dedans();
        std::string s = F::Ligne({"C", Repliee() ? "club" : "online", "monde", "HNH Club", EnTete(phase)});
        // A cote du nom de la page : combien de gens attendent une reponse. Une fenetre qui ne connait pas cette ligne la laisse de cote.
        s += F::Ligne({"N", Repliee() ? "club" : "online", std::to_string(Attendent())});
        s += ARepondre() + Frappent();
        if (dedans) s += LesJoueurs();
        // Ce qui se joue en ce moment passe devant ; au repos, chaque morceau attend sous « Options avancées ».
        const bool mission = salon_.LaMission().phase != S::Mission::Aucune, parle = dedans && partie_.Parle();
        if (parle && mission) s += LaMission();
        if (parle) s += LesDefis();
        s += LesAmis();
        if (parle) s += LeChat();
        if (dedans) s += LesGestes();
        if (parle) s += LesPoints();
        s += MaPartie(phase) + Reglages(phase, dedans);
        if (!dedans) return s;
        s += Section(Dit("Ce que vous partagez", "What you share"), true) + Passants(hnh_online::NiveauMonde());
        // L'heure et le ciel sont dans « Actions de l'hôte » pour celui qui a cette page.
        return parle ? s + PourLHote() + (mission ? std::string() : LaMission()) + LeGroupe() + LaCampagne() + (HoteAutorise() ? std::string() : LeCiel()) + LaPorte() : s;
    }
    // Avec qui je partage la foule, en ce moment. Elle suit celui qui la fait vivre autour de moi (hnh_online_monde.hpp).
    std::string Passants(int niveau) const {
        const hnh_online::Contexte& c = partie_.Ici();
        const std::uint32_t maitre = hnh_online::Maitre(c, c.ma_place);
        bool suivi = false;
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) suivi = suivi || (p != c.ma_place && (c.presents >> p & 1u) && hnh_online::Maitre(c, p) == c.ma_place);
        const char* const quoi = niveau > 1 ? Dit(" Vous voyez les mêmes passants et les mêmes voitures.", " You see the same people and the same cars.")
                                            : Dit(" Vous voyez les mêmes passants. La circulation reste à chacun.", " You see the same people. Traffic stays each player's own.");
        const char* valeur = Dit("les vôtres", "your own");
        std::string aide = Dit("Seul ici : les vôtres. Près d'un ami, vous partagez les mêmes.", "Alone here: your own. Near a friend, you share the same ones.");
        if (!niveau) {
            valeur = Dit("coupé", "off");
            aide = Dit("Coupé après un arrêt du jeu. Chacun voit les siens ; les joueurs et leurs voitures restent partagés.",
                       "Off after a game crash. Everyone sees their own; players and their cars are still shared.");
        } else if (maitre != c.ma_place && maitre == c.hote) {
            valeur = Dit("avec l'hôte", "with the host");
            aide = std::string(Dit("Partagés avec l'hôte.", "Shared with the host.")) + quoi;
        } else if (maitre != c.ma_place || suivi) {
            valeur = Dit("avec un ami proche", "with a nearby friend");
            aide = std::string(Dit("Partagés avec un ami proche.", "Shared with a nearby friend.")) + quoi;
        }
        return Rangee("online.passants", "i", valeur, Dit("Passants et circulation", "Passers-by and traffic"), aide, "");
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
    std::string Pseudo(std::uint32_t p) const {
        const S::Joueur* const j = salon_.Qui(p);
        return j && !j->nom.empty() ? j->nom : Dit("Joueur ", "Player ") + std::to_string(p + 1);
    }
    std::string Joueur(std::uint32_t p) const { return Pseudo(p) + (p ? "" : Dit(" (l'hôte)", " (host)")); }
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
        SuiviAnonyme(maintenant_,HNH_COUPE,true);
        partie_.Quitter();
        Vider();
        // « Inviter » ouvre maintenant une autre partie. La bibliotheque finit de fermer celle-ci : dans la meme seconde, l'invitation partirait encore pour elle.
        for (auto& [n, v] : verbes_) v.a = maintenant_;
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
    // Mon personnage seul, et a pied : un autre joueur peut etre assis dans ma voiture.
    void Aller(std::uint32_t p) {
        const hnh_online::Contexte& c = partie_.Ici();
        if (!partie_.Active() || p == c.ma_place || !(c.presents >> p & 1u)) return f_.Dire(F::Info, Dit("Ce joueur n'est plus là.", "This player is gone."));
        if (!c.frais[p]) return f_.Dire(F::Info, Dit("Sa position n'est pas encore arrivée : attends un instant.", "Their position has not come in yet: wait a moment."));
        if (!HoteAutorise()) return f_.Dire(F::Non, Dit("Impossible pour le moment.", "Not possible right now."), false);
        if (!DansLeMonde()) return;
        if (f_.t_.Context().inVehicle) return f_.Dire(F::Info, Dit("Descends d'abord de ta voiture.", "Get out of your car first."));
        hnh_online::Jalon(hnh_online::Morceau::kPage, "aller", maintenant_);
        const Don d = f_.t_.AllerA(V(c.etat[p].pos[0] + 2.0f, c.etat[p].pos[1], c.etat[p].pos[2]));  // a cote de lui, pas dedans
        if (d == Don::Attend) return f_.Dire(F::Info, Dit("Pas encore : attends un instant, puis recommence.", "Not yet: wait a moment, then try again."));
        if (d != Don::Fait) return f_.Dire(F::Non, Dit("Le jeu a refusé. Réessaie dans un instant.", "The game refused. Try again in a moment."));
        f_.Dire(F::Bien, Joueur(p) + Dit(" : tu es à côté de lui.", ": you are next to them."), !Nomme(p));
    }
    void Nouvelle(P::Nouvelle n, std::uint32_t place) {
        switch (n) {
        case P::Nouvelle::Arrive: return Annoncer(F::Bien, Pseudo(place) + Dit(" a rejoint la partie.", " joined the game."), !Nomme(place));
        case P::Nouvelle::Part:
            if (hotePour_ == place) hotePour_ = HNH_JOUEURS;  // un autre peut prendre sa place : ce qui etait choisi pour lui ne passe pas a l'autre
            return Annoncer(F::Info, Pseudo(place) + Dit(" est parti.", " left."), !Nomme(place));
        default:
            SuiviAnonyme(maintenant_,n==P::Nouvelle::Perdue ? HNH_PERDU : HNH_COUPE,true);
            Vider();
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

    // Un ami dont la version ne sait pas partager la foule garde ses propres passants : sans un mot, on croirait a une panne. L'hote le sait de chacun,
    // un invite ne le sait que de l'hote. Dit une fois par ami, quand il est la depuis vingt secondes.
    void AutresVersions(std::uint32_t now) {
        const std::uint32_t f = partie_.Dedans() ? partie_.Freins() : 0xffffffffu;
        const bool su = f != 0xffffffffu && f >> 31 && hnh_online::NiveauMonde();
        const auto& c = partie_.Ici();
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) {
            const bool la = su && p != c.ma_place && (c.presents >> p & 1u) && (partie_.Phase() == HNH_HOTE || p == c.hote);
            if (!la || (f >> (16 + p) & 1u)) { aPart_[p] = 0, aPartDit_[p] = false; continue; }
            if (!c.frais[p] && !aPartDit_[p]) { aPart_[p] = 0; continue; }  // il charge encore : rien n'est sur
            if (!aPart_[p]) aPart_[p] = now ? now : 1;
            if (aPartDit_[p] || now - aPart_[p] < 20000u) continue;
            aPartDit_[p] = true;
            Annoncer(F::Info, Joueur(p) + Dit(" ne voit pas les mêmes passants que toi : il lui faut la même version du launcher HNH.",
                                              " does not see the same passers-by as you: they need the same version of the HNH launcher."), !Nomme(p));
        }
    }

    // ---- Avec une seance : ce que la partie dit, et ce que le joueur demande.
    // Aucune recherche dans le monde. Seuls les comptes numériques sont transmis au journal local.
    void SuiviAnonyme(std::uint32_t now,std::uint32_t phase,bool fin=false) {
        const auto& c=partie_.Ici();
        const bool enJeu=!fin && partie_.Dedans();
#ifdef HNH_RADAR_1153
        if ((fin || now-dernierRadar_>=hnh_online::radar::pas_ms) && hnh_online::radar::Actif()) {
            dernierRadar_=now;
            hnh_online::radar::Trame r{};
            if (enJeu && !f_.ouverte_ && Valid(c.moi)) {  // fenetre ouverte : plus de carte a cote, les joueurs sont sur celle du jeu
                r=hnh_online::radar::Preparer(c,partie_.Moi(),now,[this](unsigned i) {
                    const auto* j=salon_.Qui(i);
                    return j ? j->nom : std::string{};
                });
                unsigned taille=100;
                if constexpr (requires { f_.taille_; }) taille=static_cast<unsigned>(f_.taille_);
                unsigned impacts=0;
#if defined(HNH_ONLINE_COMBAT) && !defined(HNH_ONLINE_COMBAT_SANS_JEU)
                impacts=hnh_online::combat::moteur().Impact(now);
#endif
                std::uint32_t sources[4]={};
                for(unsigned i=0;i<4;++i) if(r.visibles&(1u<<i)) sources[i]=partie_.AgeReseau(i);
                hnh_online::radar::Preciser(r,c,now,f_.ouverte_,taille,anglais,impacts,sources);
            }
            hnh_online::radar::Ecrire(r);
        }
#endif
        const auto hote=static_cast<unsigned>(enJeu && phase==HNH_HOTE && hnh_online::JeTiens(c));
        const auto mods=static_cast<unsigned>(hote && !modsFermes_ && salon_.LesDroits()==S::Droits::Permis);
        const auto crea=static_cast<unsigned>(enJeu ? perso_.Etat() : 0);
        const auto signal=phase | (hote<<3) | (mods<<4) | (crea<<5) | ((c.presents&15u)<<7);
        if (!releve_.actif) {
            if (fin) return;
            releve_={};
            releve_.debut=now;
        }
        // Par place, 0 normal à 3 plus lent ; et combien de fois le relais a annoncé qu'il freine ce PC. Seulement quand cela change.
        if (const auto lu=enJeu ? partie_.Freins() : 0xffffffffu, f=lu==0xffffffffu ? lu : lu&0xffffu;
            f!=0xffffffffu && (!releve_.freinsLus || (f!=releve_.freins && now-releve_.freinsA>=1000u))) {
            releve_.freinsLus=true; releve_.freins=f; releve_.freinsA=now;
            hnh_online::Noter("hnh_freins places=%u,%u,%u,%u relais=%u",f&3u,f>>2&3u,f>>4&3u,f>>6&3u,f>>8&255u);
        }
        if (!fin) {
            releve_.conflits=c.conflits; releve_.doublons=c.doublons; releve_.corrections=c.corrections;
            if (releve_.actif && signal==releve_.signal && now-releve_.dernier<5000u) return;
        }
        unsigned nb=0,rep=0,frais=0,autos=0,assis=0,ping=0;
        unsigned mesures=0,extrapoles=0,figes=0,ageMax=0,sansPing=0;
        if (enJeu) {
            for (std::uint32_t j=0;j<HNH_JOUEURS;++j) if (j==c.ma_place || (c.presents>>j & 1u)) {
                ++nb;
                if (c.assis[j]) ++assis;
                if (j==c.ma_place) continue;
                if (Valid(c.pantin[j])) ++rep;
                if (c.frais[j]) ++frais;
                const auto delai=partie_.Delai(j);
                if (delai && delai<=60000u) ping=std::max<unsigned>(ping,delai);
                else ++sansPing;
                const auto age=partie_.AgeReseau(j);
                if(age!=0xffffffffu) {
                    ++mesures;
                    ageMax=std::max<unsigned>(ageMax,age&0xffffffu);
                    if(age&(1u<<24)) ++extrapoles;
                    if(age&(1u<<25)) ++figes;
                }
            }
            for (const auto& v:c.vehicule) if (Valid(v)) ++autos;
        }
        hnh_online::Noter("hnh_suivi t=%u hot=%u nb=%u etat=%u mods=%u crea=%u rep=%u frais=%u auto=%u assis=%u ping=%u conflits=%u doublons=%u corrections=%u",
            now-releve_.debut,hote,nb,phase,mods,crea,rep,frais,autos,assis,ping,releve_.conflits,releve_.doublons,releve_.corrections);
        if(nb>1) hnh_online::Noter("hnh_liaisons pairs=%u mesures=%u extrapoles=%u figes=%u age_max_ms=%u sans_ping=%u",
            nb-1,mesures,extrapoles,figes,ageMax,sansPing);
        releve_.dernier=now; releve_.signal=signal; releve_.actif=!fin;
    }

    void SuivreLOrdre() {
        ordre_ = false;  // une seule fois, quoi qu'il arrive
        const bool avant = partie_.Active();
        if (!partie_.Suivre(maintenant_)) {
            const bool chez = std::exchange(depart_, {}).a != 0;
            if (avant && !partie_.Active()) Vider();
            const std::string refus = Refus(Panne(partie_.LaPanne()));
            return chez ? Annoncer(F::Non, refus) : f_.Dire(F::Non, refus);
        }
        Vider();
        const Depart d = std::exchange(depart_, {});
        if (!d.a) return Annoncer(F::Info, Dit("La partie préparée dans le launcher s'ouvre…", "The game prepared in the launcher is opening…"));
        Annoncer(F::Info, d.creer ? Dit("Ta partie s'ouvre. Invitation pour ", "Your game is opening. Invitation for ") + d.nom + "." : Dit("Tu rejoins ", "You are joining ") + d.nom + "…", false);
    }
    // Ce que la partie permet ici. Pas encore dit : rien ne part. Non, ou rien ne vient : tout est rendu comme avant, et c'est dit une fois.
    void LesDroits(std::uint32_t now) {
        if constexpr (requires { f_.CouperLesMods(); f_.FermerLesMods(true); }) {
            if (!droitsVus_) droitsVus_=true, droitsA_=now, droitsDits_=false;
            if (partie_.Dedans()) dejaDansLeMonde_=true;
            if (!dejaDansLeMonde_ && now-droitsA_<attenteDroits) {
                salon_.OublierDroits();
                if (!modsFermes_) { f_.FermerLesMods(true); modsFermes_=true; }
                return;
            }
            const auto droits=salon_.LesDroits();
            const bool hote=partie_.HoteCourant();
            const bool permis=hote && droits==S::Droits::Permis && partie_.Parle();
            // Un droit parvenu en tant qu'invité ne devient jamais valable à la relève.
            if (!hote && droits==S::Droits::Permis) salon_.RefuserMods();
            if (modsFermes_==permis) {
                modsFermes_=!permis;
                f_.FermerLesMods(modsFermes_);
            }
            if (permis) { aEuLesMods_=true; droitsDits_=false; return; }
            // Une autorisation inconnue bloque immédiatement les commandes. Seul un
            // démarrage en attente peut conserver les réglages pendant le délai initial.
            if (!aEuLesMods_ && droits==S::Droits::Inconnus && now-droitsA_<attenteDroits) return;
            f_.CouperLesMods();
            aEuLesMods_=false;
            if (!std::exchange(droitsDits_, true)) Annoncer(F::Info, Dit("Tes mods sont coupés pendant cette partie en ligne.", "Your mods are off during this online game."));
        }
    }
    void FinDesDroits() {
        perso_.Suivre(false, false, maintenant_);
        droitsVus_=aEuLesMods_=dejaDansLeMonde_=false;
        salon_.OublierDroits();
        if constexpr (requires { f_.FermerLesMods(false); })
            if (std::exchange(modsFermes_, false)) f_.FermerLesMods(false);
    }
    void Vider() {
        perso_.Suivre(false, false, maintenant_);
        salon_ = S{};
        places_ = 0;
        dejaDansLeMonde_=false;
        if (partie_.Active()) Prevenir();
        avis_.clear();
        brouillon_.clear();
        codeDonne_.clear();
        codeLocal_.Effacer();
        accueillis_.clear();
        sur_.clear();
        fiche_ = HNH_JOUEURS;
        guide_ = Guide::Rien;
        avisA_ = 0;
        attend_ = false;
        portes_ = false;
        hotePour_ = hnh_online::pouvoirs::kTous;
        suivi_.Vider();
        hnh_online::reperes::Retirer();
        hnh_online::portes::Retirer();
    }
    void Seance(std::uint32_t now) {
        if (f_.ouverte_) avis_.clear(), avisA_ = 0;  // la fenetre le montre deja
        hnh_online::lignes::Ligne l;
        for (int k = 0; k < kLignesParImage && partie_.LigneSuivante(l); ++k) Entendre(l);
        if (salon_.LaPause() == S::Pause::Non) attend_ = false;
        if (!accueillis_.empty()) Accueillir();
        suivi_.Tour(partie_, salon_, now);
        if (!nommesA_ || now - nommesA_ >= 500) {  // pour ce qui se dessine hors d'ici : au-dessus des tetes
            nommesA_ = now ? now : 1;
            for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) partie_.Nommer(p, Nomme(p) ? salon_.Qui(p)->nom : std::string());
        }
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
        hnh_online::reperes::Tenir(l.data(), n, now);  // les autres joueurs : la partie s'en charge (hnh_online_carte.hpp)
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
        if (DuClub(l)) return Ecouter(l);
        if (l.Est("invitation", "prete")) {
            std::int64_t n = 0;
            if (l.Entier("places", n) && n >= 1 && n <= HNH_JOUEURS) places_ = static_cast<int>(n);
            if (CodeChange()) Annoncer(F::Info, Dit("Le code de ta partie a changé : copie-le de nouveau pour tes amis (F4, HNH Club).", "Your game's code has changed: copy it again for your friends (F4, HNH Club)."));
            return;
        }
        // 1.17 : la partie a change de mains toute seule ; combien de temps elle s'est arretee ici. Un ancien hote est revenu ; un joueur est vraiment parti.
        std::uint32_t n = 0;
        if (l.Est("hote", "releve")) return l.Compte("ms", 600000, n) ? partie_.MainPassee(n) : void();
        if (l.Est("hote", "retour")) return partie_.Retour();
        if (l.Est("joueur", "parti") && l.Compte("place", S::kPlaces - 1, n)) partie_.EstParti(n);
        switch (salon_.Recevoir(l, MaPlace())) {
        case S::Quoi::Rien: return;
        case S::Quoi::Parole: {
            const S::Parole& p = salon_.Paroles().back();
            if (p.place != MaPlace() && !Muet(p.place)) Annoncer(F::Info, (p.nom.empty() ? Joueur(p.place) : p.nom) + (p.groupe ? Dit(" (groupe) : ", " (group): ") : Dit(" : ", ": ")) + p.texte, false);
            return;
        }
        case S::Quoi::Entrant: {
            const S::Entrant& e = salon_.Entrants().back();
            if (e.faux) return Annoncer(F::Non, Dit("Quelqu'un frappe sous le nom de ", "Someone is knocking under the name of ") + e.nom + Dit(", mais ce n'est PAS lui. F4 pour répondre.", ", but it is NOT them. F4 to answer."), false);
            return Annoncer(F::Info, e.nom + Dit(" veut entrer dans ta partie. F4 pour répondre.", " wants to join your game. F4 to answer."), false);
        }
        case S::Quoi::Suite:
            return Annoncer(F::Info, salon_.Suite() + Dit(" te propose d'être l'hôte à sa place. F4 pour répondre.", " offers you to be the host instead. F4 to answer."), false);
        case S::Quoi::Refus: return Annoncer(F::Non, salon_.Phrase());
        case S::Quoi::Annonce: {
            // L'hote est perdu, et la fin de la phrase n'a pas tenu : ce que le joueur peut faire est dans F4 (LaPause).
            const bool choisir = l.k == "hote.absent" || (l.k == "hote.parti" && salon_.Abregee());
            return Annoncer(F::Info, salon_.Phrase() + (choisir ? Dit(" F4 pour choisir.", " F4 to choose.") : ""), false);
        }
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
        case S::Quoi::Campagne: return Annoncer(F::Info, Dit("On t'invite dans la campagne. F4 pour répondre.", "You are invited to the campaign. F4 to answer."));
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

    // Le point de cet ami sur la carte du jeu, par sa couleur : la carte ne dit son pseudo que quand on choisit le point ; ici, tout de suite, qui est qui.
    std::string SonPoint(std::uint32_t p) const {
        static constexpr const char* kFr[] = {"rose", "bleu clair", "orange", "violet"};
        static constexpr const char* kEn[] = {"pink", "light blue", "orange", "purple"};
        static_assert(sizeof(kFr) == sizeof(kEn) && sizeof(kFr) / sizeof(kFr[0]) == HNH_JOUEURS, "une couleur par place, comme carte::kCouleurs");
        if (p >= HNH_JOUEURS || !hnh_online::ReperesPermis()) return {};
        return std::string(Dit("Sur la carte : point ", "On the map: ")) + Dit(kFr[p], kEn[p]) + Dit(". ", " dot. ");
    }
    // La liaison en mots simples, de la pire a la meilleure. Le bit 25 : il est fige, faute de nouvelles. 5 : pas encore mesuree.
    int Qualite(std::uint32_t p) const {
        const std::uint32_t age = partie_.AgeReseau(p), ms = partie_.Delai(p);
        if (age != 0xffffffffu && (age >> 25 & 1u)) return 0;
        return !ms || ms > 60000 ? 5 : ms <= 80 ? 4 : ms <= 150 ? 3 : ms <= 250 ? 2 : 1;
    }
    static const char* Liaison(int qualite) {
        static constexpr const char* kFr[] = {"liaison coupée", "liaison lente", "liaison moyenne", "liaison bonne", "liaison très bonne", "on mesure la liaison"};
        static constexpr const char* kEn[] = {"cut off", "slow link", "average link", "good link", "very good link", "measuring the link"};
        return Dit(kFr[qualite], kEn[qualite]);
    }
    std::string Retard(std::uint32_t p) const {
        const std::uint32_t ms = partie_.Delai(p);
        if (!ms || ms > 60000) return Dit("La qualité de la liaison avec lui.", "How good the connection with them is.");
        return (ms < 150 ? Dit("Tu le vois presque en direct (", "You see them almost live (") : ms < 400 ? Dit("Tu le vois avec un petit retard (", "You see them slightly late (") : Dit("Tu le vois en retard (", "You see them late (")) +
               Mesure(static_cast<double>(ms), 0, "ms") + ").";
    }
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
    // Trois boutons au plus par rangee : la fenetre n'en montre pas un de plus. Le reste est derriere « Plus ».
    std::string BoutonsDe(std::uint32_t p) const {
        const std::string n = std::to_string(p);
        std::string b;
        const auto bouton = [&](const char* id, const char* nom) { b += (b.empty() ? "" : "|") + std::string(id) + n + "=" + nom; };
        if (partie_.Parle()) bouton("online.mots.", fiche_ == p && ficheMots_ ? Dit("Fermer", "Close") : "Message");
        if (!modsFermes_) bouton("online.aller.", Dit("Y aller", "Go there"));  // d'un clic, c'est se teleporter
        else bouton("online.suivre.", Suivi_(p) ? Dit("Arrêter le suivi", "Stop tracking") : Dit("Suivre", "Track"));
        if (partie_.Parle()) bouton("online.plus.", fiche_ == p && !ficheMots_ ? Dit("Moins", "Less") : Dit("Plus", "More"));
        return b;
    }
    bool Suivi_(std::uint32_t p) const { return guide_ == Guide::Joueur && guideJoueur_ == p; }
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
    // Au repos (`repos`) : la fenetre la range sous « Options avancées », tout en bas de la page.
    static std::string Section(const char* nom, bool repos = false) { return F::Ligne({"S", nom, repos ? "1" : "0"}); }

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
    // La partie attend quelqu'un : ce qui est garde, et ce que je peux faire. Un hote qui s'en va passe la main, et il n'y a pas de pause ; quand il ne
    // repond plus, personne ici ne sait pourquoi : c'est au joueur de choisir.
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
        if (c.membres.empty())  // sans campagne : la mienne, et mes amis y viennent avec mon code
            return Rangee("online.pause", "i", etat, quoi,
                          Dit("Tu restes dans le monde : tu peux bouger et jouer en attendant. Ton histoire n'a pas bougé.", "You stay in the world: you can move and play meanwhile. Your story has not changed."), "") + attendre +
                   Rangee("online.pause.seul", "b", Sur("seul") ? Dit("Confirmer", "Confirm") : Dit("Continuer", "Go on"), Dit("Continuer sans lui", "Go on without them"),
                          Dit("Ton PC tient la partie, là où tu en es. Les autres te rejoignent avec ton code.", "Your PC holds the game, right where you are. The others join you with your code."), "");
        if (!c.Membre(MonIdentite()))
            return Rangee("online.pause", "i", etat, quoi,
                          c.membres.empty() ? Dit("La partie reprend toute seule s'il revient. Tu peux aussi la quitter : ton histoire n'a pas bougé.", "The game resumes by itself if they come back. You can also leave it: your story has not changed.")
                                            : Dit("La campagne est gardée chez l'hôte : tu n'en es pas membre. Tu peux aussi quitter la partie, ton histoire n'a pas bougé.", "The campaign is kept by the host: you are not a member. You can also leave, your story has not changed."), "") + attendre;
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
                               : Section("Mission", true) + Rangee("online.proposer.colis", "b", Dit("Proposer", "Offer"), Dit("Les colis oubliés", "The lost parcels"),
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
        return s.empty() ? s : Section(Dit("Campagne", "Campaign"), !c.Invite(moi)) + s;
    }
    std::string LeCiel() const {
        if (!Mene()) return {};
        return Section(Dit("Heure et ciel", "Time and sky"), true) +
               Rangee("online.heure", "i", Dit("pour tous", "for everyone"), Dit("L'heure de la partie", "The time of day"), Dit("L'hôte la change dans son jeu, et les autres la suivent.", "The host's game changes, and the others follow."),
                      std::string("online.heure.480=") + Dit("Matin", "Morning") + "|online.heure.1170=" + Dit("Soir", "Evening") + "|online.heure.60=" + Dit("Nuit", "Night")) +
               Rangee("online.ciel", "i", Dit("pour tous", "for everyone"), Dit("Le ciel de la partie", "The sky"), Dit("Il change en quelques secondes, chez tout le monde.", "It changes in a few seconds, for everyone."),
                      std::string("online.ciel.0=") + Dit("Dégagé", "Clear") + "|online.ciel.14=" + Dit("Pluie", "Rain") + "|online.ciel.18=" + Dit("Orage", "Storm"));
    }
    std::string LesPoints() const {
        const std::string& moi = MonIdentite();
        std::string s;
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
        return s.empty() ? s : Section(Dit("Points sur la carte", "Points on the map")) + s;
    }
    // Les gestes choisis (hnh_online_gestes.hpp) : un appui, et les autres joueurs le voient. Le bloc n'est la que si la partie sait les montrer.
    template <class X>
    static constexpr bool kSaitLesGestes = requires(X& p) { p.Geste(1u); };
    std::string LesGestes() const {
        if (!kSaitLesGestes<P> || !hnh_online::ModeStable() || hnh_online::NiveauCombat() < 1) return {};
        const bool oui = GestePossible();
        return Section(Dit("Gestes", "Gestures")) +
               F::Ligne({"O", "online.gestes", "i", oui ? "u" : "", oui ? Dit("les autres le voient", "the others see it") : Dit("pas maintenant", "not now"), "0", "0", "0", "0", "",
                         std::string("online.geste.1=") + Dit("Mains en l'air", "Hands up") + "|online.geste.2=" + Dit("Saluer", "Wave") + "|online.geste.3=" + Dit("Avoir peur", "Cower"),
                         Dit("Faire un geste", "Make a gesture"), Dit("Ton personnage le fait tout de suite, et les autres joueurs le voient. À pied, et hors mission.", "Your character does it right away, and the other players see it. On foot, and not in a mission.")});
    }
    // Ce que mon etat dit deja ; le reste (a terre, accroche a un mur), c'est le geste qui le dit en refusant : grise un instant, sans message.
    bool GestePossible() const {
        const hnh_online::Contexte& c = partie_.Ici();
        const HnhEtat& e = partie_.Moi();
        constexpr std::uint32_t kOccupe = HNH_ENTRE | HNH_SORT | HNH_NAGE | HNH_TOMBE | HNH_SAUTE | HNH_EN_MISSION | HNH_TIRE | HNH_FRAPPE;
        return Valid(c.moi) && (e.drapeaux & HNH_VIVANT) && !(e.drapeaux & kOccupe) && !e.vehicule && (!gesteNonA_ || maintenant_ - gesteNonA_ > 1500);
    }
    void FaireLeGeste(std::uint32_t n) {
        if (n - 1u > 2u) return;
        [&](auto& p) {
            if constexpr (kSaitLesGestes<std::remove_cvref_t<decltype(p)>>)
                if (!GestePossible() || !p.Geste(n)) gesteNonA_ = maintenant_ ? maintenant_ : 1;
        }(partie_);
    }
    std::string LeChat() const {
        const bool groupe = salon_.GroupeDe(MonIdentite()) != 0;
        const auto boutons = [&](const std::string& id, const char* dire) { return id + ".tous=" + dire + (groupe ? "|" + id + ".groupe=" + Dit("À mon groupe", "To my group") : ""); };
        const auto& phrases = LesPhrases();
        std::string s = Section(Dit("Discussion", "Chat")), vite;
        for (std::size_t k = 0; k < 3; ++k) vite += (k ? "|online.vite." : "online.vite.") + std::to_string(k) + "=" + Dit(kMots[k].fr, kMots[k].en);
        s += Simple("online.vite", "i", Dit("à tous", "to everyone"), Dit("Message rapide", "Quick message"), Dit("Un appui l'envoie : les autres joueurs le voient à l'écran.", "One press sends it: the other players see it on screen."), vite);
        s += F::Ligne({"O", "online.dire", "c", "u", std::to_string(vite_), "0", std::to_string(phrases.size() - 1), "1", "0", "", boutons("online.dire", Dit("Dire", "Say")), Dit("Autre phrase", "Another sentence"),
                       Dit("Choisis une phrase, puis « Dire ». Les autres joueurs la voient à l'écran.", "Choose a sentence, then “Say”. The other players see it on screen.")});
        std::vector<std::string> l{"L", "online.dire"};
        for (const char* p : phrases) l.push_back(p);
        s += F::Ligne(l);
        s += Simple("online.point", "b", Dit("Montrer", "Show"), Dit("Montrer mon point de la carte", "Show my map point"),
                    Dit("Pose d'abord un point sur la carte du jeu. Tous les joueurs le verront ici, avec la distance.", "First set a point on the game's map. Every player will see it here, with the distance."),
                    groupe ? std::string("online.point.groupe=") + Dit("À mon groupe", "To my group") : std::string());
        if (brouillon_.empty())
            s += Simple("online.coller", "b", Dit("Préparer", "Prepare"), Dit("Dire le texte copié", "Say the copied text"),
                        Dit("Écris ton message ailleurs, copie-le, puis appuie ici : tu le verras avant de l'envoyer.", "Write your message elsewhere, copy it, then press here: you will see it before sending."), "");
        else
            s += Simple("online.brouillon", "i", Dit("pas encore envoyé", "not sent yet"), Dit("Ton message", "Your message"), brouillon_, boutons("online.brouillon", Dit("Envoyer", "Send")) + "|online.brouillon.jeter=" + Dit("Effacer", "Remove"));
        const auto& t = salon_.Paroles();
        for (std::size_t k = t.size() > 5 ? t.size() - 5 : 0; k < t.size(); ++k)  // les cinq dernieres, dans l'ordre
            if (!Muet(t[k].place)) s += Rangee("online.parole." + std::to_string(k), "i", t[k].groupe ? Dit("au groupe", "to the group") : Dit("à tous", "to everyone"),
                        hnh_online::lignes::Montrable((t[k].place == MaPlace() ? std::string(Dit("Toi", "You")) : t[k].nom.empty() ? Joueur(t[k].place) : t[k].nom) + Dit(" : ", ": ") + t[k].texte, 60),
                        hnh_online::lignes::Montrable(t[k].texte, kParoleMax), "");  // se lit sans rien choisir ; entier dessous s'il est long
        return s;
    }
    std::string LeGroupe() const {
        const std::string& moi = MonIdentite();
        if (moi.empty()) return {};  // sans mon identite, rien ne dit dans quel groupe je suis
        const S::Invite* const i = salon_.MonInvitation(moi);
        const std::uint32_t mien = salon_.GroupeDe(moi);
        std::string s = Section(Dit("Groupe", "Group"), !i && !mien);
        if (i && !mien) {
            const std::string n = std::to_string(i->groupe);
            s += Rangee("online.groupe.invitation", "i", Dit("invitation", "invitation"), DeQui(i->par) + Dit(" t'invite dans son groupe", " invites you to their group"),
                        Dit("Un groupe a ses points sur la carte et son chat à lui.", "A group has its own map points and its own chat."),
                        "online.groupe.oui." + n + "=" + Dit("Accepter", "Accept") + "|online.groupe.non." + n + "=" + Dit("Refuser", "Refuse"));
        }
        const S::Groupe* const g = salon_.LeGroupe(mien);
        if (!g)
            return s + Rangee("online.groupe.creer", "b", Dit("Créer", "Create"), Dit("Faire un groupe", "Make a group"),
                              Dit("Il a ses points sur la carte et son chat à lui. Invite ensuite les joueurs, ici même.", "It has its own map points and chat. Then invite players, right here."), "");
        std::string noms;
        for (const std::string& m : g->membres) noms += (noms.empty() ? "" : ", ") + (m == moi ? std::string(Dit("toi", "you")) : DeQui(m)) + (m == g->chef ? Dit(" (chef)", " (leader)") : "");
        s += Rangee("online.groupe", "i", std::to_string(g->membres.size()) + (g->membres.size() > 1 ? Dit(" joueurs", " players") : Dit(" joueur", " player")), Dit("Ton groupe", "Your group"),
                    hnh_online::lignes::Montrable(noms, 130), std::string("online.groupe.quitter=") + Dit("Quitter", "Leave"));
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) {
            const S::Joueur* const j = salon_.Qui(p);
            if (p == MaPlace() || !(partie_.Ici().presents >> p & 1u) || !j || j->id.empty() || salon_.GroupeDe(j->id) || salon_.Invitee(mien, j->id)) continue;
            s += Rangee("online.inviter." + std::to_string(p), "b", Dit("Inviter", "Invite"), Dit("Dans mon groupe : ", "To my group: ") + Joueur(p), Dit("L'invitation vaut une minute.", "The invitation lasts a minute."), "");
        }
        return s;
    }
    // Jamais vu en jeu : coupe tant que le joueur ne le demande pas, et chacun pour soi.
    std::string LaPorte() const {
        std::string s = Section(Dit("Portes, à l'essai", "Doors, being tested"), !portes_);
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
        else if (Avec(id, "online.vite.", n)) DireVite(n);
        else if (id.starts_with("online.mot.") && id.size() == 14 && id[12] == '.') {
            const auto p = static_cast<std::uint32_t>(id[11] - '0');
            if (p < HNH_JOUEURS && p != MaPlace() && (partie_.Ici().presents >> p & 1u)) DireVite(static_cast<std::uint32_t>(id[13] - '0'), p);
            else f_.Dire(F::Info, Dit("Ce joueur n'est plus là.", "This player is gone."));
        }
        else if (Avec(id, "online.ajouter.", n) || Avec(id, "online.muet.", n)) {
            const S::Joueur* const j = salon_.Qui(n);
            if (!j || j->id.empty() || n == MaPlace()) f_.Dire(F::Info, Dit("Ce joueur n'est plus là.", "This player is gone."));
            else if (id[7] == 'a') AjouterEnAmi(j->id, Pseudo(n));
            else if (muets_.erase(j->id)) f_.Dire(F::Info, Pseudo(n) + Dit(" : ses messages s'affichent de nouveau.", ": their messages show again."), false);
            else if (muets_.size() < 64) muets_.insert(j->id), f_.Dire(F::Info, Pseudo(n) + Dit(" : ses messages sont coupés chez toi.", ": their messages are muted for you."), false);
        }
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
        const bool libre = salon_.LaCampagne().membres.empty();
        if (!libre && !salon_.LaCampagne().Membre(MonIdentite())) return f_.Dire(F::Info, Dit("Il faut être membre de la campagne pour la continuer.", "Only a campaign member can go on with it."));
        if (!Confirme("seul", libre ? Dit("Ton PC tiendra la partie. Appuie encore pour confirmer.", "Your PC will hold the game. Press again to confirm.")
                                    : Dit("Ce sera une autre version de la campagne, à part de celle de l'hôte. Appuie encore pour confirmer.", "It will be another version of the campaign, apart from the host's. Press again to confirm."))) return;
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

    // ---- HNH Club : qui est dans la partie, quels amis sont connectes, qui m'invite. Les lignes « club » remplissent club_ (hnh_online_club.hpp), dans une
    // partie ou non. Une seule regle : ce qui est utile se fait en un appui, ce qui ne se rattrape pas en demande deux.
    using Club = hnh_online::Club;
    static constexpr std::uint32_t kReponseMs = 15000;  // une demande au Club sans un mot en retour : la bibliotheque insiste d'abord une dizaine de secondes
    static constexpr std::uint32_t kListeMs = 6000;     // la premiere liste d'amis
    static constexpr std::uint32_t kPasseMs = 290000;   // un passage chez un ami n'attend pas plus : la bibliotheque l'oublie a cinq minutes, et le dit
    static constexpr std::uint32_t kDouceMs = 8000;     // une annonce discrete, a l'ecran
    static constexpr std::uint32_t kChangeMs = 600;     // le verbe d'une rangee vient de changer sous le doigt du joueur
    struct Depart {  // je vais chez un ami, ou ma partie s'ouvre pour l'inviter : la bibliotheque a tout, le menu choisit le moment
        std::string nom, id;
        std::uint32_t a = 0, vuA = 0;  // a : 0, aucun
        bool creer = false;
        const char* attend = nullptr;
    };
    struct Douce {  // une annonce qui ne coupe ni une visee ni une scene
        std::string texte;
        std::uint32_t numero = 0, a = 0;  // numero : l'appel dont elle parle ; il n'attend plus, elle non plus
    };
    struct Mot { const char *fr, *en; };
    static constexpr Mot kMots[] = {{"Viens ici", "Come here"}, {"On y va", "Let's go"}, {"Attends-moi", "Wait for me"}, {"J'arrive", "On my way"}, {"Aide-moi", "Help me"}, {"Merci", "Thanks"}};
    enum class Acte { Rien, Accepter, Rejoindre, Inviter, Refuser };
    using Actes = std::array<Acte, 2>;
    struct Verbe { Acte geste = Acte::Rien; std::uint32_t a = 0; };

    // Quatre fonctions de la partie, neuves a la 1.16.1 (hnh_online.hpp). Sans elles, le Club ne vit que dans une partie ouverte par le launcher.
    template <class X>
    static constexpr bool kHorsPartie = requires(X& p, hnh_online::lignes::Ligne& l) { p.ClubPret(); p.ClubParle(); p.DemanderAuClub(std::string()); p.LigneDuClub(l); };
    bool ClubParle() const {
        return [](const auto& p) {
            if constexpr (kHorsPartie<std::remove_cvref_t<decltype(p)>>) return p.ClubParle();
            else return p.Parle();
        }(partie_);
    }
    // Une seance porte le Club. Hors d'une partie, il vit si le launcher a lance ce jeu en ligne (il en donne alors le dossier) et si le joueur le veut bien.
    bool Suit() const { return partie_.Parle() || (solo_ && enLigne_); }
    // Charge la bibliotheque : a la premiere ouverture de F4, jamais dans un jeu lance en solo.
    bool ChargerLeClub() {
        return [](auto& p) {
            if constexpr (kHorsPartie<std::remove_cvref_t<decltype(p)>>) return p.ClubPret();
            else return p.Parle();
        }(partie_);
    }
    std::int32_t DireAuClub(const std::string& ligne) {
        return [&](auto& p) {
            if constexpr (kHorsPartie<std::remove_cvref_t<decltype(p)>>) return p.DemanderAuClub(ligne);
            else return p.Demander(ligne);
        }(partie_);
    }
    bool LigneDuClub(hnh_online::lignes::Ligne& l) {
        return [&](auto& p) {
            if constexpr (kHorsPartie<std::remove_cvref_t<decltype(p)>>) return p.LigneDuClub(l);
            else return false;
        }(partie_);
    }
    static bool DuClub(const hnh_online::lignes::Ligne& l) { return l.module == "club" || (l.module == "refus" && l.k.starts_with("club.")); }

    // A chaque image. Jeu lance en solo : deux tests. Hors d'une seance, personne d'autre ne lit ses lignes : deux fois par seconde fenetre ouverte ou
    // reponse attendue, sinon toutes les deux secondes.
    void SuivreLeClub(std::uint32_t now) {
        if (!montree_) return;
        if (!Suit()) {
            if (suivi1_) club_ = {}, verbes_.clear(), douces_.clear(), depart_ = {}, reponseA_ = 0, suivi1_ = seance1_ = liste_ = ferme_ = false;
            return;
        }
        if (!charge_ && f_.ouverte_ && !partie_.Active()) charge_ = true, ChargerLeClub();
        if (!ClubParle()) return;
        suivi1_ = true;
        // La camera du joueur, vue une fois : sans cela, la premiere question pourrait tomber en pleine scene, et sa reponse ne rien vouloir dire.
        if (!cameraVue_ && now - calmeA_ >= 1000 && Valid(f_.t_.Context().ped)) calmeA_ = now ? now : 1, calme_ = !Scene();
        if (const bool seance = partie_.Parle(); std::exchange(seance1_, seance) != seance && seance) liste_ = false, listeA_ = 0, relais_ = -1;  // une bibliotheque neuve, peut-etre
        if (ferme_ && f_.ouverte_ && now - listeA_ >= 10000) liste_ = false;  // le launcher est peut-etre revenu
        if (!liste_ && (!listeA_ || now - listeA_ >= 5000)) {
            listeA_ = now ? now : 1;
            liste_ = !DireAuClub(Ecrire("club", "lister").Dite());
            fermeLu_ = false;  // cette liste-la dira elle-meme si le launcher est ferme
        }
        if (reponseA_ && now - reponseA_ > kReponseMs) {
            reponseA_ = 0;
            Annoncer(F::Non, Dit("Le Club ne répond pas. Vérifie que le launcher HNH est ouvert.", "The Club is not answering. Check that the HNH launcher is open."));
        }
        if (partie_.Parle() || now - lueA_ < (f_.ouverte_ || reponseA_ ? 500u : 2000u)) return;
        lueA_ = now;
        hnh_online::lignes::Ligne l;
        for (int k = 0; k < kLignesParImage && LigneDuClub(l); ++k)
            if (DuClub(l)) Ecouter(l);
    }
    void Ecouter(const hnh_online::lignes::Ligne& l) {
        using Q = Club::Quoi;
        if (l.module == "refus") {  // sa phrase, telle quelle
            // Launcher ferme : la rangee des amis le dit. Un mot de plus, seulement si le joueur vient de demander quelque chose.
            if (l.k == "club.ferme" && (fermeLu_ = ferme_ = true) && !reponseA_ && !visibleDit_) return;
            reponseA_ = 0;
            if (std::exchange(visibleDit_, false)) liste_ = false, listeA_ = 0;  // la case dit peut-etre l'inverse de ce qui est : on redemande
            const std::string dit = hnh_online::lignes::Montrable(l.Texte(anglais && l.Cherche("texte_en") ? "texte_en" : "texte"), kParoleMax);
            return Annoncer(F::Non, dit.empty() ? std::string(Dit("Le Club n'a pas pu le faire. Réessaie dans un instant.", "The Club could not do it. Try again in a moment.")) : dit, false);
        }
        const bool attendue = reponseA_ != 0;
        if (l.k == "invitation" || l.k == "partir") reponseA_ = 0;
        if (l.k == "moi") visibleDit_ = false, relais_ = l.Cherche("relais") ? int(l.Oui("relais")) : -1;
        if (l.k == "fin") ferme_ = std::exchange(fermeLu_, false);
        const Q q = club_.Recevoir(l, maintenant_, anglais, attendue);
        if (ferme_ && l.k == "ami" && std::any_of(club_.Amis().begin(), club_.Amis().end(), [](const Club::Ami& a) { return a.Connecte(); })) ferme_ = fermeLu_ = false;  // le launcher est revenu
        const std::string qui = club_.Qui();
        const auto dit = [&](const char* fr, const char* en) { return club_.Phrase().empty() ? qui + Dit(fr, en) : club_.Phrase(); };
        switch (q) {
        case Q::Rien: return;
        case Q::Connecte:
            if (!annonces_ || partie_.EnMission() || (connecteA_ && maintenant_ - connecteA_ < 30000)) return;
            connecteA_ = maintenant_ ? maintenant_ : 1;
            return Doucement(qui + Dit(" est connecté.", " is online."));
        case Q::Invite: return Doucement(qui + Dit(" t'invite dans sa partie.", " invites you to their game."), club_.Dernier());
        case Q::Demande: return Doucement(qui + Dit(" veut être ton ami.", " wants to be your friend."), club_.Dernier());
        case Q::Perimee: return f_.Dire(F::Info, dit(" : l'invitation n'est plus valable.", ": the invitation is no longer valid."), false);
        case Q::Envoyee: return f_.Dire(F::Info, dit(" est invité. On attend sa réponse.", " is invited. Waiting for an answer."), false);
        case Q::Acceptee: return Annoncer(F::Bien, dit(" arrive.", " is on the way."), false);
        case Q::Refusee: return Annoncer(F::Info, dit(" ne vient pas cette fois.", " can't come this time."), false);
        case Q::SansReponse:
            if (Sur("inviter" + std::string(l.Texte("id")))) return;  // celle que le menu vient d'annuler : la phrase qui attend mon appui reste
            return Annoncer(F::Info, dit(" n'a pas répondu. Tu peux l'inviter de nouveau.", " did not answer. You can invite them again."), false);
        case Q::Echec: return Annoncer(F::Non, dit(" : l'invitation n'est pas passée. Réessaie.", ": the invitation did not go through. Try again."), false);
        case Q::Partir: {
            const std::string id(l.Texte("id"));
            const bool ouvre = l.Oui("creer", std::exchange(creer_, false)), voulu = std::exchange(accord_, std::string()) == id && maintenant_ - accordA_ < 60000;
            if (ouvre && partie_.Active() && !voulu) {
                // Demande dans le launcher, ou avant de savoir par ou passe ma partie. Rien ne se ferme sans que son joueur l'ait dit : la bibliotheque
                // oublie ce depart, et le prochain appui sur « Inviter » dira oui.
                DireAuClub(Ecrire("club", "annuler").Texte("id", id).Dite());
                sur_ = "inviter" + id;
                surA_ = maintenant_;
                return Annoncer(F::Info, FermeMaPartie(qui) + (f_.ouverte_ ? Dit(" Appuie sur « Confirmer » si tu es d'accord.", " Press “Confirm” if you agree.") : Dit(" F4 pour choisir.", " F4 to choose.")), false);
            }
            depart_ = {};
            depart_.nom = qui;
            depart_.id = id;
            depart_.a = maintenant_ ? maintenant_ : 1;
            depart_.creer = ouvre;
            return;
        }
        }
    }
    // Ma partie ne passe pas par Internet : y inviter un ami la ferme, et une autre s'ouvre.
    static std::string FermeMaPartie(const std::string& nom) {
        return Dit("Inviter ", "Inviting ") + nom + Dit(" ferme cette partie et en ouvre une par Internet.", " closes this game and opens one over the Internet.");
    }
    // Une demande du joueur. La reponse viendra par une ligne : ce qui change, ou « refus club. » et sa phrase.
    bool DemanderAuClub(const Ecrire& e, const std::string& dit, bool reponse = false) {
        const std::int32_t r = DireAuClub(e.Dite());
        if (r) return f_.Dire(F::Non, r == -3 ? Dit("Doucement : trop de demandes d'un coup. Attends un instant.", "Easy: too many requests at once. Wait a moment.")
                                              : Dit("Le Club n'a pas pris ta demande. Réessaie dans un instant.", "The Club did not take your request. Try again in a moment.")), false;
        if (reponse) reponseA_ = maintenant_ ? maintenant_ : 1;
        f_.Dire(F::Info, dit, false);
        return true;
    }

    // ---- Ce qui se dit a l'ecran sans deranger : une invitation, une demande d'ami, un ami qui se connecte.
    void Doucement(const std::string& phrase, std::uint32_t numero = 0) {
        if (f_.ouverte_) return f_.Dire(F::Info, phrase, false);
        if (douces_.size() >= 4) douces_.pop_front();
        douces_.push_back({hnh_online::lignes::Montrable(phrase + (numero ? Dit(" F4 pour répondre.", " F4 to answer.") : ""), kEcranMax), numero, maintenant_});
    }
    std::string LaDouce(std::uint32_t now) {
        while (!douces_.empty()) {
            const Douce& d = douces_.front();
            const bool vaut = d.numero ? club_.Attend(d.numero) : now - d.a < 30000;  // « connecte » ne se dit pas une demi-minute plus tard
            if (vaut && !Calme(now)) return douceA_ = 0, std::string();
            if (vaut && !douceA_) douceA_ = now ? now : 1;
            if (vaut && now - douceA_ < kDouceMs) return d.texte;
            douces_.pop_front();
            douceA_ = 0;
        }
        return {};
    }
    // Ni visee, ni tir, ni scene du jeu.
    bool Calme(std::uint32_t now) {
        if (calmeA_ && now - calmeA_ < 250) return calme_;
        calmeA_ = now ? now : 1;
        const auto la = [](const char* n) { return shvi::native_exists(shvi::sdk::EngineHash(n)); };
        namespace A = shvi::nativedb::all;
        const bool vise = partie_.Active() ? (partie_.Moi().drapeaux & (HNH_VISE | HNH_TIRE)) != 0
                                           : la("IS_PLAYER_FREE_AIMING") && la("GET_PLAYER_INDEX") && A::IS_PLAYER_FREE_AIMING(A::GET_PLAYER_INDEX());
        return calme_ = !vise && !Scene();
    }
    // Une scene du jeu ou un ecran noir : ce n'est plus la camera du joueur. Un jeu qui ne l'a jamais dite sienne en trois minutes n'est plus cru.
    bool Scene() {
        namespace A = shvi::nativedb::all;
        const auto la = [](const char* n) { return shvi::native_exists(shvi::sdk::EngineHash(n)); };
        if (la("IS_SCREEN_FADED_OUT") && A::IS_SCREEN_FADED_OUT()) return true;
        if (!la("IS_GAMEPLAY_CAM_RENDERING")) return false;
        if (!cameraA_) cameraA_ = maintenant_ ? maintenant_ : 1;
        if (A::IS_GAMEPLAY_CAM_RENDERING()) cameraVue_ = true;
        else return cameraVue_ || maintenant_ - cameraA_ < 180000;
        return false;
    }

    // ---- Aller chez un ami. La bibliotheque a deja tout : il ne reste qu'a ouvrir, hors d'une mission et d'une scene du jeu.
    const char* Empeche() {
        const auto& ped = f_.t_.Context().ped;
        if (!Valid(ped)) return "";  // un chargement : rien a dire, cela passera
        if (partie_.EnMission() || (partie_.mission && partie_.mission(ped))) return Dit("après ta mission", "after your mission");
        return Scene() ? Dit("après la scène", "after the scene") : nullptr;
    }
    void Partir(std::uint32_t now) {
        if (now - depart_.vuA < 250) return;
        depart_.vuA = now;
        if (now - depart_.a > kPasseMs) return void(depart_ = {});
        if (const char* const attend = Empeche()) {
            if (*attend && attend != depart_.attend) {
                depart_.attend = attend;
                Annoncer(F::Info, (depart_.creer ? std::string(Dit("Ta partie s'ouvrira ", "Your game will open ")) : Dit("Tu rejoindras ", "You will join ") + depart_.nom + " ") + attend + ".", false);
            }
            return;
        }
        if (!partie_.Active()) return void(ordre_ = true);  // comme un ordre du launcher : les mods se ferment d'abord, puis la partie s'ouvre (Prevenir, SuivreLOrdre)
        SuiviAnonyme(now, HNH_COUPE, true);
        SuivreLOrdre();
    }

    // ---- Mes amis.
    bool ResteUnePlace() const { return Combien() < Places(); }
    // L'hote le sait de la bibliotheque. Un invite sait seulement qu'elle est pleine, par un ami qui y joue avec lui.
    int Places() const {
        if (places_) return places_;
        for (const Club::Ami& a : club_.Amis())
            if (a.etat == Club::Etat::AvecMoi && a.partie == Club::Acces::Pleine) return Combien();
        return HNH_JOUEURS;
    }
    int Combien() const {
        const hnh_online::Contexte& c = partie_.Ici();
        int n = 0;
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) n += p == c.ma_place || (c.presents >> p & 1u);
        return n;
    }
    // Ce que je peux faire avec lui. Le premier est le verbe de sa rangee : un appui.
    Actes AvecLui(const Club::Ami& a) const {
        if (Club::De(club_.Invitations(), a.id)) return {Acte::Accepter, Acte::Refuser};
        if (!a.Connecte() || a.etat == Club::Etat::AvecMoi) return {};
        const bool hote = partie_.Phase() == HNH_HOTE, invite = !a.invite && (!partie_.Active() || (hote && ResteUnePlace()));
        const Acte un = invite ? Acte::Inviter : Acte::Rien, deux = a.rejoindre ? Acte::Rejoindre : Acte::Rien;
        if (un == Acte::Rien || (deux != Acte::Rien && !hote)) return {deux, un};
        return {un, deux};
    }
    static std::string EtatDe(const Club::Ami& a) {
        switch (a.etat) {
        case Club::Etat::Launcher: return a.attente ? Dit("demande envoyée", "request sent") : Dit("launcher ouvert", "launcher open");
        case Club::Etat::AvecMoi: return Dit("dans ta partie", "in your game");
        case Club::Etat::EnJeu:
            if (a.partie == Club::Acces::Pleine) return Dit("partie pleine", "game full");
            if (a.partie == Club::Acces::Aucune) return Dit("en jeu", "playing");
            return a.joueurs > 1 ? Dit("en partie, ", "in a game, ") + std::to_string(a.joueurs) + Dit(" joueurs", " players") : std::string(Dit("en partie", "in a game"));
        default: return a.attente ? Dit("demande envoyée", "request sent") : Dit("absent", "away");
        }
    }
    std::string Depuis(const Club::Ami& a) const {
        if (a.attente || !a.depuis) return EtatDe(a);
        const std::uint32_t s = a.depuis + (maintenant_ - a.luA) / 1000;
        const std::string n = s < 3600 ? std::to_string(std::max(1u, s / 60)) + " min" : s < 86400 ? std::to_string(s / 3600) + " h" : std::to_string(s / 86400) + Dit(" j", " d");
        return s < 60 ? Dit("parti à l'instant", "just left") : anglais ? "seen " + n + " ago" : "vu il y a " + n;
    }
    std::string LeVerbe(Acte g, const std::string& id) const {
        switch (g) {
        case Acte::Accepter: return Sur("chez" + id) ? Dit("Confirmer", "Confirm") : Dit("Accepter", "Accept");
        case Acte::Rejoindre: return Sur("chez" + id) ? Dit("Confirmer", "Confirm") : Dit("Rejoindre", "Join");
        case Acte::Inviter: return Sur("inviter" + id) ? Dit("Confirmer", "Confirm") : Dit("Inviter", "Invite");
        case Acte::Refuser: return Dit("Non merci", "No thanks");
        default: return {};
        }
    }
    static const char* Bouton(Acte g) { return g == Acte::Accepter ? "accepter." : g == Acte::Rejoindre ? "rejoindre." : g == Acte::Inviter ? "inviter." : "refuser."; }
    std::string Pourquoi(const Club::Ami& a, Acte g) const {
        const bool active = partie_.Active(), hote = partie_.Phase() == HNH_HOTE;
        if (g == Acte::Accepter) return Dit("Il t'a invité dans sa partie.", "They invited you to their game.");
        if (g == Acte::Rejoindre) return active ? Dit("Tu quittes cette partie et tu entres dans la sienne, sans code.", "You leave this game and enter theirs, without a code.") : Dit("Tu entres dans sa partie, sans code.", "You enter their game, without a code.");
        if (g == Acte::Inviter && active && relais_ == 0)
            return std::string(Dit("Cette partie se ferme et une autre s'ouvre par Internet. Puis il est invité.", "This game closes and another one opens over the Internet. Then they are invited.")) +
                   (Combien() > 1 ? Dit(" Invite aussi ceux qui jouent avec toi.", " Invite the players who are with you too.") : "");
        if (g == Acte::Inviter) return active ? Dit("Il reçoit ton invitation tout de suite.", "They get your invitation right away.") : Dit("Ta partie s'ouvre, puis il reçoit ton invitation.", "Your game opens, then they get your invitation.");
        if (a.etat == Club::Etat::AvecMoi) return Dit("Vous jouez ensemble : sa carte est plus haut.", "You are playing together: their card is above.");
        if (a.invite) return a.mot.empty() ? Dit("Invitation envoyée. On attend sa réponse.", "Invitation sent. Waiting for an answer.") : a.mot;
        if (!a.Connecte()) return Dit("Il réapparaîtra ici dès qu'il ouvrira son launcher.", "They will show up here as soon as they open their launcher.");
        return hote ? Dit("Ta partie est complète : attends qu'une place se libère.", "Your game is full: wait for a free spot.") : Dit("Seul l'hôte peut inviter dans cette partie. Demande-lui.", "Only the host can invite to this game. Ask them.");
    }
    std::string UnAmi(const Club::Ami& a) {
        const std::string n = std::to_string(a.numero), id = "online.club." + n, nom = club_.NomDe(a);
        const Actes g = AvecLui(a);
        const auto [v, neuf] = verbes_.try_emplace(a.numero, Verbe{g[0], maintenant_ - kChangeMs});
        if (!neuf && v->second.geste != g[0]) v->second = {g[0], maintenant_};
        const std::string boutons = g[1] == Acte::Rien ? std::string() : "online.club." + std::string(Bouton(g[1])) + n + "=" + LeVerbe(g[1], a.id), etat = a.Connecte() ? EtatDe(a) : Depuis(a);
        const std::string s = g[0] == Acte::Rien ? Simple(id, "i", a.invite ? Dit("invitation envoyée", "invitation sent") : etat, a.invite ? nom + " · " + etat : nom, Pourquoi(a, g[0]), boutons)
                                                  : Simple(id, "b", LeVerbe(g[0], a.id), nom + " · " + etat, Pourquoi(a, g[0]), boutons);
        return s + Pastille(id, a.etat == Club::Etat::Launcher ? 0x6CB6FFu : a.Connecte() ? 0x5BE08Au : 0x6B7482u);
    }
    std::string LesAmis() {
        std::string s = Section(Dit("Amis connectés", "Friends online"));
        if (!Suit() || !club_.Parle()) return s + SansLeClub();
        // Personne ne sait plus qui est la : dire « parti a l'instant » d'un ami qui joue toujours serait faux.
        if (ferme_) return s + Simple("online.personne", "i", Dit("launcher fermé", "launcher closed"), Dit("Tes amis", "Your friends"), Dit("Ouvre le launcher HNH : qui est connecté s'affiche ici tout seul.", "Open the HNH launcher: who is online shows up here by itself."), "");
        for (const Club::Appel& d : club_.Demandes()) {
            const std::string n = std::to_string(d.numero);
            s += Simple("online.appel." + n, "b", Dit("Accepter", "Accept"), d.nom + Dit(" veut être ton ami", " wants to be your friend"),
                        Dit("Amis, vous voyez quand l'autre est là et vous vous invitez d'un appui.", "As friends, you see when the other is around and invite each other with one press."), "online.non." + n + "=" + Dit("Refuser", "Refuse"));
        }
        for (const std::uint32_t n : club_.EnHaut()) s += UnAmi(*club_.LAmi(n));
        int absents = 0, avecMoi = 0;
        std::string la;
        for (const Club::Ami& a : club_.Amis()) {
            avecMoi += a.etat == Club::Etat::AvecMoi;
            if (a.Connecte() || std::count(club_.EnHaut().begin(), club_.EnHaut().end(), a.numero)) continue;
            ++absents;
            if (absents_) la += Simple("online.absent." + std::to_string(a.numero), "i", Depuis(a), club_.NomDe(a), a.attente ? Dit("Il n'a pas encore accepté d'être ton ami.", "They have not accepted to be your friend yet.") : Pourquoi(a, Acte::Rien), "") +
                                Pastille("online.absent." + std::to_string(a.numero), 0x6B7482u);
        }
        if (club_.EnHaut().empty()) {
            const bool personne = club_.Amis().empty(), cache = !club_.Visible();
            s += Simple("online.personne", "i", cache ? Dit("invisible", "invisible") : personne ? Dit("aucun ami", "no friends yet") : avecMoi ? Dit("tous ici", "all here") : Dit("personne", "nobody"),
                        personne ? Dit("Ajoute un ami dans le launcher", "Add a friend in the launcher") : cache ? Dit("Tu es invisible", "You are invisible") : avecMoi ? Dit("Tes amis connectés sont avec toi", "Your online friends are with you") : Dit("Aucun ami connecté", "No friends online"),
                        personne ? Dit("Dans le launcher, ouvre « HNH Club ». Clique sur « Copier mon identifiant ». Envoie-le à ton ami, il pourra t'ajouter.", "In the launcher, open HNH Club. Click “Copy my ID”. Send it to your friend, so they can add you.")
                        : cache  ? Dit("Coche « Mes amis me voient », plus bas, pour voir qui est là et inviter.", "Tick “My friends can see me”, below, to see who is around and to invite.")
                                 : Dit("Un ami apparaît ici dès qu'il ouvre son launcher ou son jeu.", "A friend shows up here as soon as they open their launcher or game."), "");
        }
        if (absents)
            s += Simple("online.absents", "b", absents_ ? Dit("Cacher", "Hide") : Dit("Voir", "Show"), Dit("Amis absents (", "Friends away (") + std::to_string(absents) + ")", Dit("Ceux dont le launcher et le jeu sont fermés.", "Those whose launcher and game are closed."), "") + la;
        int croises = 0;
        for (const Club::Appel& r : club_.Rencontres())
            if (salon_.Place(r.id) >= S::kPlaces && ++croises <= 3)  // encore dans ma partie : le bouton est sur sa carte
                s += Simple("online.croise." + std::to_string(r.numero), "b", Dit("Ajouter", "Add"), r.nom + Dit(" · croisé dans une partie", " · met in a game"), Dit("Ajoute-le en ami : tu verras quand il est là, et vous vous inviterez d'un appui.", "Add them as a friend: you will see when they are around, and invite each other with one press."), "");
        return s;
    }
    // Le Club ne dit rien : la bibliotheque n'est pas chargee, elle est d'avant la 1.16.1, ou le launcher ne lui repond pas.
    std::string SansLeClub() {
        std::string s;
        if (partie_.Phase()==HNH_HOTE && codeLocal_.Possible()) {
            s += Rangee("online.amis","b",Dit("Ouvrir","Open"),Dit("Inviter un ami","Invite a friend"),
                        Dit("Ouvre la liste de tes amis dans le launcher.","Open your friend list in the launcher."),"");
            std::uint32_t index=0;
            for (const auto& a:codeLocal_.Amis()) {
                const auto numero=index++;
                const bool homonyme=std::count_if(codeLocal_.Amis().begin(),codeLocal_.Amis().end(),[&](const auto& j){return a.nom==j.nom;})>1;
                if (homonyme) continue;  // en cas de doute, le selecteur du launcher
                s+=Rangee("online.ami."+std::to_string(numero),"b",Sur("ami-"+a.id)?Dit("Confirmer","Confirm"):Dit("Inviter","Invite"),
                          a.nom,Dit("Appuie deux fois pour inviter cet ami dans ta partie.","Press twice to invite this friend to your session."),"");
            }
            return s;
        }
        const char* const amis = Dit("Tes amis", "Your friends");
        if (!Suit() || !ClubParle()) {
            if (enLigne_ && !solo_)
                return Simple("online.voir", "b", Dit("Voir", "Show"), Dit("Voir mes amis", "Show my friends"), Dit("Qui est connecté, qui t'invite, même sans partie en ligne.", "Who is online, who invites you, even without an online game."), "");
            return Simple("online.personne", "i", Dit("dans le launcher", "in the launcher"), amis, Dit("Ouvre une partie depuis le launcher HNH pour voir ici qui est connecté.", "Open a game from the HNH launcher to see here who is online."), "");
        }
        if (listeA_ && maintenant_ - listeA_ < kListeMs) return Simple("online.personne", "i", Dit("un instant…", "one moment…"), amis, Dit("On regarde qui est connecté.", "Looking for who is online."), "");
        return Simple("online.personne", "i", Dit("pas de nouvelles", "no news"), amis, Dit("Ouvre le launcher HNH : tes amis apparaissent ici tout seuls quand il est ouvert.", "Open the HNH launcher: your friends show up here by themselves once it is open."), "");
    }

    // ---- Ceux qui attendent ma reponse, tout en haut.
    std::size_t Attendent() const {
        const auto& i = club_.Invitations();
        return static_cast<std::size_t>(std::count_if(i.begin(), i.end(), [](const Club::Appel& a) { return !a.plusTard; })) + club_.Demandes().size() +
               (partie_.Parle() && partie_.Phase() == HNH_HOTE ? salon_.Entrants().size() : 0u);
    }
    std::string ARepondre() const {
        std::string s;
        if (depart_.a)
            s += Simple("online.depart", "i", depart_.attend ? depart_.attend : Dit("tout de suite", "right now"), depart_.creer ? std::string(Dit("Ta partie s'ouvre", "Your game is opening")) : Dit("Tu rejoins ", "You are joining ") + depart_.nom,
                        Dit("Cela se fait tout seul, dès que le jeu le permet.", "It happens by itself, as soon as the game allows it."), std::string("online.depart.annuler=") + Dit("Annuler", "Cancel"));
        for (const Club::Appel& i : club_.Invitations()) {
            if (i.plusTard) continue;
            const std::string n = std::to_string(i.numero);
            s += Simple("online.appel." + n, "b", LeVerbe(Acte::Accepter, i.id), i.nom + Dit(" t'invite dans sa partie", " invites you to their game"),
                        partie_.Active() ? Dit("Tu quittes cette partie et tu entres dans la sienne. Plus tard : elle reste à côté de son nom.", "You leave this game and enter theirs. Later: it stays next to their name.")
                                         : Dit("Tu entres dans sa partie, sans code. Plus tard : l'invitation reste à côté de son nom.", "You enter their game, without a code. Later: the invitation stays next to their name."),
                        "online.plustard." + n + "=" + Dit("Plus tard", "Later"));
        }
        s += LaSuite() + LaPause();
        return s.empty() ? s : Section(Dit("À toi de répondre", "Your turn to answer")) + s;
    }

    // ---- Les joueurs de la partie : une carte chacun, moi en dernier.
    std::string LesJoueurs() {
        const hnh_online::Contexte& c = partie_.Ici();
        const auto la = [&](std::uint32_t p) { return p < HNH_JOUEURS && p != c.ma_place && (c.presents >> p & 1u); };
        if (!la(fiche_) || salon_.Identite(fiche_) != ficheDe_) fiche_ = HNH_JOUEURS;  // il est parti, ou un autre a pris sa place
        std::string s = Section(Dit("Dans la partie", "In the game"));
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p)
            if (la(p)) s += Carte(p);
        if (Combien() < 2)
            s += Simple("online.seul", "i", Libres(Places() - 1), Dit("Tu es seul pour l'instant", "You are alone for now"),
                        partie_.Phase() == HNH_HOTE ? Dit("Invite un ami connecté, juste en dessous, ou envoie-lui le code de ta partie.", "Invite an online friend, just below, or send them your game's code.") : Dit("Les autres apparaîtront ici dès qu'ils arrivent.", "The others will show up here as they arrive."), "");
        if (c.ma_place < HNH_JOUEURS) s += Simple("online.joueur." + std::to_string(c.ma_place), "i", Dit("toi", "you"), Joueur(c.ma_place), Tient({Role(c.ma_place), Etats(c.ma_place), Dit("C'est toi.", "That is you.")}), MesBoutons());
        return s;
    }
    std::string Carte(std::uint32_t p) {
        const std::string n = std::to_string(p), etats = Etats(p), etat = EnMots(p);
        const hnh_online::Contexte& c = partie_.Ici();
        std::string s = Simple("online.joueur." + n, "i", OuEtLiaison(p), NomEtEtat(p, etat),
                               Tient({aPartDit_[p] ? Dit("Pas les mêmes passants que toi : il lui faut la même version du launcher HNH. ", "Not the same passers-by as you: they need the same version of the HNH launcher. ") : "",
                                      Role(p), etats, SonPoint(p), etats.empty() ? Retard(p) + " " : std::string(), Situe(p) ? Vers(c.etat[p].pos) : std::string()}),
                               BoutonsDe(p));
        if (hnh_online::ReperesPermis()) s += Pastille("online.joueur." + n, hnh_online::carte::kCouleurs[p].rvb);
        if (fiche_ == p) s += ficheMots_ ? LesMots(p) : LesActes(p);
        return s;
    }
    // Trop long pour la rangee, c'est le nom qui cede : coupe par la fenetre, ce serait l'etat.
    std::string NomEtEtat(std::uint32_t p, const std::string& etat) const {
        std::string s = Joueur(p);
        if (etat.empty()) return s;
        s += " · " + etat;
        const std::size_t place = modsFermes_ && Suivi_(p) ? 27 : 33;  // « Arrêter le suivi » prend plus de place que « Suivre »
        for (std::size_t n = 22; n >= 8 && Coupe(s, place) < s.size(); --n) s = hnh_online::lignes::Montrable(Pseudo(p), n) + " · " + etat;
        return s;
    }
    bool Situe(std::uint32_t p) const {
        const hnh_online::Contexte& c = partie_.Ici();
        return Valid(c.moi) && c.frais[p] && hnh_online::Sain(c.etat[p]);
    }
    // Ce qu'il fait, en deux mots. Vide : on ne le sait pas encore.
    std::string EnMots(std::uint32_t p) const {
        const hnh_online::Contexte& c = partie_.Ici();
        const HnhEtat& e = c.etat[p];
        if (!c.frais[p] || !hnh_online::Sain(e)) return {};
        if (!(e.drapeaux & HNH_VIVANT)) return Dit("mort", "dead");
        if (e.drapeaux & HNH_PAUSE) return Dit("en pause", "paused");
        if (e.drapeaux & HNH_EN_MISSION) return Dit("en mission", "in a mission");
        if (!e.vehicule) return Dit("à pied", "on foot");
        if (e.siege == -1) return Dit("en voiture", "driving");
        for (std::uint32_t q = 0; q < HNH_JOUEURS; ++q) {
            const bool moi = q == c.ma_place;
            const HnhEtat& a = moi ? partie_.Moi() : c.etat[q];
            if (q == p || !(moi || c.frais[q]) || a.vehicule != e.vehicule || a.siege != -1) continue;
            return moi ? std::string(Dit("ton passager", "your passenger")) : Dit("passager de ", "riding with ") + hnh_online::lignes::Montrable(Pseudo(q), 12);
        }
        return Dit("passager", "passenger");
    }
    // Sa distance et sa liaison, dans la place d'une valeur : vingt-quatre lettres.
    std::string OuEtLiaison(std::uint32_t p) const {
        const int q = Qualite(p);
        if (!Situe(p)) return Liaison(q);
        const double d = Distance(partie_.Ici().etat[p].pos);
        const std::string ou = d < 10000 ? Loin(d) : Mesure(d / 1000, 0, "km"), tout = ou + " · " + Liaison(q == 4 ? 3 : q);
        return q == 5 || Coupe(tout, 24) < tout.size() ? ou : tout;
    }
    // Des phrases bout a bout, tant qu'elles tiennent sous la fenetre : la premiere compte le plus.
    static std::string Tient(std::initializer_list<std::string> phrases) {
        std::string s;
        for (const std::string& p : phrases)
            if (Coupe(s + p, 130) == s.size() + p.size()) s += p;
        while (s.ends_with(' ')) s.pop_back();
        return s;
    }
    // Lui parler : la partie n'a qu'une discussion, son nom devant dit a qui l'on parle.
    std::string LesMots(std::uint32_t p) const {
        const std::string n = std::to_string(p);
        const auto rangee = [&](int de, const char* id, const std::string& nom) {
            std::string b;
            for (int k = de; k < de + 3; ++k) b += (b.empty() ? "" : "|") + std::string("online.mot.") + n + "." + std::to_string(k) + "=" + Dit(kMots[k].fr, kMots[k].en);
            return Simple(id + n, "i", Dit("à voix haute", "out loud"), nom, Dit("Un appui l'envoie, avec son nom devant. Toute la partie le voit.", "One press sends it, with their name in front. The whole game sees it."), b);
        };
        return rangee(0, "online.motsa.", Dit("Dire à ", "Say to ") + Pseudo(p)) + rangee(3, "online.motsb.", Dit("Ou bien", "Or"));
    }
    std::string LesActes(std::uint32_t p) const {
        const std::string n = std::to_string(p), nom = Pseudo(p), &id = salon_.Identite(p);
        std::string s;
        if (!modsFermes_)
            s += Simple("online.suivre." + n, "b", Suivi_(p) ? Dit("Arrêter", "Stop") : Dit("Suivre", "Track"), Dit("Suivre ", "Track ") + nom, Dit("Sa distance et sa direction s'affichent à l'écran quand F4 est fermé.", "Their distance and direction show on screen when F4 is closed."), "");
        if (club_.Parle() && !id.empty()) {
            const Club::Ami* const a = club_.ParIdentite(id);
            if (!a) s += Simple("online.ajouter." + n, "b", Dit("Ajouter", "Add"), Dit("Ajouter en ami : ", "Add as a friend: ") + nom, Dit("Tu verras quand il est connecté, et vous vous inviterez d'un appui.", "You will see when they are online, and invite each other with one press."), "");
            else s += Simple("online.ajouter." + n, "i", a->attente ? Dit("demande envoyée", "request sent") : Dit("ton ami", "your friend"), nom, a->attente ? Dit("Il n'a pas encore accepté d'être ton ami.", "They have not accepted to be your friend yet.") : Dit("Il est dans ta liste d'amis.", "They are in your friends list."), "");
        }
        if (!id.empty())
            s += Simple("online.muet." + n, "b", Muet(p) ? Dit("Remettre", "Unmute") : Dit("Couper", "Mute"), (Muet(p) ? Dit("Ses messages sont coupés : ", "Messages muted: ") : Dit("Couper les messages de ", "Mute messages from ")) + nom,
                        Dit("Chez toi seulement, et jusqu'à la fermeture du jeu. Il n'en saura rien.", "Only for you, and until the game closes. They will not know."), "");
        return s + ActesDeLHote(p);
    }
    std::string ActesDeLHote(std::uint32_t p) const {
        const hnh_online::Contexte& c = partie_.Ici();
        if (partie_.Phase() != HNH_HOTE || !partie_.Parle() || p == c.ma_place) return {};
        const std::string n = std::to_string(p);
        std::string s;
        if (Peut(p))
            s += Rangee("online.passer." + n, "b", Sur("passer" + n + Joueur(p)) ? Dit("Confirmer", "Confirm") : Dit("Passer la main", "Hand over"), Dit("Passer la main à ", "Hand the game over to ") + Joueur(p),
                        Dit("S'il dit oui, son PC tiendra la partie pour tout le monde. Toi, tu y restes.", "If they say yes, their PC will hold the game for everyone. You stay in it."), "");
        if (c.presents >> p & 1u)
            s += Simple("online.sortir." + n, "b", Sur("sortir" + n + Joueur(p)) ? Dit("Oui, dehors", "Yes, out") : Dit("Faire sortir", "Remove"), Dit("Faire sortir ", "Remove ") + Joueur(p),
                        Dit("Dehors pour toute la partie, même avec le code. Il faut appuyer deux fois.", "Out for the whole game, even with the code. It takes two presses."), "");
        return s;
    }
    // Les memes gestes pour chacun, ranges au repos : « Plus », sur sa carte, les y montre directement.
    std::string PourLHote() const {
        std::string s;
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p)
            if (fiche_ != p || ficheMots_) s += ActesDeLHote(p);
        return s.empty() ? s : Section(Dit("Pour l'hôte", "For the host"), true) + s;
    }
    bool Muet(std::uint32_t p) const { return p < S::kPlaces && !salon_.Identite(p).empty() && muets_.count(salon_.Identite(p)); }

    // ---- L'en-tete, ma partie et mes reglages.
    static std::string Libres(int n) { return std::to_string(n) + (n > 1 ? Dit(" places libres", " free spots") : Dit(" place libre", " free spot")); }
    std::string EnTete(std::uint32_t phase) const {
        const bool dedans = partie_.Active() && partie_.Dedans();
        const std::string nom = !club_.MonNom().empty() ? club_.MonNom() : dedans && Nomme(MaPlace()) ? Pseudo(MaPlace()) : std::string();
        std::string s = nom.empty() ? nom : nom + " · ";
        if (dedans) {
            const int n = Combien(), libres = Places() - n;
            int pire = 5;
            for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p)
                if (p != MaPlace() && (partie_.Ici().presents >> p & 1u)) pire = std::min(pire, Qualite(p));
            s += std::to_string(n) + (n > 1 ? Dit(" joueurs", " players") : Dit(" joueur", " player"));
            s += libres > 0 ? ", " + Libres(libres) : std::string(Dit(", partie complète", ", game full"));
            return pire > 4 ? s : s + " · " + Liaison(std::min(pire, 3));  // les memes mots que sur les cartes
        }
        if (partie_.Active()) return s + (phase == HNH_REJOINT ? Dit("connexion à la partie…", "joining the game…") : Dit("la partie s'ouvre…", "the game is opening…"));
        const auto la = std::count_if(club_.Amis().begin(), club_.Amis().end(), [](const Club::Ami& a) { return a.Connecte(); });
        if (!la) return s + Dit("Crée une partie, ou rejoins un ami.", "Create a game, or join a friend.");
        return s + std::to_string(la) + (la > 1 ? Dit(" amis connectés. Invite-les, ou rejoins-les.", " friends online. Invite them, or join them.") : Dit(" ami connecté. Invite-le, ou rejoins-le.", " friend online. Invite them, or join them."));
    }
    std::string MaPartie(std::uint32_t phase) {
        const std::string etat = Rangee("online.etat", "i", Court(phase), Dit("En ce moment", "Right now"), Phrase(phase), "");
        if (!partie_.Active())
            return Section(Dit("Jouer ensemble", "Play together")) +
                   Simple("online.creer", "b", Dit("Créer", "Create"), Dit("Créer une partie", "Create a game"),
                          Dit("Tu deviens l'hôte. Un code apparaît : trois amis peuvent te rejoindre avec lui.", "You become the host. A code appears: three friends can join you with it."), "") +
                   Simple("online.rejoindre", "b", Dit("Rejoindre", "Join"), Dit("Rejoindre avec le code copié", "Join with the copied code"),
                          Dit("Copie le code reçu de ton ami, puis appuie ici. Ce que tu as copié n'est lu qu'à cet instant.", "Copy the code your friend sent you, then press here. What you copied is only read at that moment."), "") +
                   // Avant d'ouvrir, pas apres : le jeu enregistre seul, et garderait une mort, une voiture detruite, l'heure et le ciel de l'hote.
                   Rangee("online.sauvegarde", "i", Dit("une copie", "a copy"), Dit("Ta sauvegarde", "Your save"),
                          Dit("Joue en ligne sur une copie de ta partie : le jeu enregistre seul, et garderait une mort ou une voiture détruite.",
                              "Play online on a copy of your game: the game saves by itself, and would keep a death or a wrecked car."), "") + etat;
        std::string s = Section(Dit("Ma partie", "My game")) + etat;
        if (phase == HNH_HOTE)
            s += Simple("online.copier", "b", Dit("Copier", "Copy"), Dit("Copier le code", "Copy the code"),
                        CodeChange() ? Dit("Le code a changé : celui que tu as donné n'ouvre plus la partie. Copie-le de nouveau.", "The code has changed: the one you gave no longer opens the game. Copy it again.")
                                     : Dit("Envoie-le ensuite à tes amis, et seulement à eux : ce code ouvre ta partie.", "Then send it to your friends, and only to them: this code opens your game."), "");
        return s + Simple("online.quitter", "b", Dit("Quitter", "Leave"), Dit("Quitter la partie", "Leave the game"),
                          phase == HNH_HOTE ? Dit("S'il reste un ami, la partie continue chez lui, toute seule. Pour y revenir : « Reprendre » dans le launcher.", "If a friend is still here, the game goes on at their place by itself. To come back: “Resume” in the launcher.")
                                            : Dit("Tu continues ton histoire en solo.", "You carry on with your story on your own."), "");
    }
    std::string Reglages(std::uint32_t phase, bool dedans) const {
        std::string s;
        if (dedans) {
            const bool blessures = partie_.Blessures();
            const char* const seBlesser = Dit("Les joueurs peuvent se blesser", "Players can hurt each other");
            if (phase == HNH_HOTE)
                s += Case("online.blessures", blessures, seBlesser, Dit("Cochée : vos coups et vos tirs comptent entre vous. Décochée : personne ne se blesse. Elle vaut pour toute la partie.",
                                                                        "On: your punches and shots count between you. Off: nobody gets hurt. It applies to the whole game."));
            else
                s += Simple("online.blessures", "i", blessures ? Dit("oui", "yes") : Dit("non", "no"), seBlesser, Dit("C'est l'hôte qui le choisit, pour toute la partie.", "The host chooses this for the whole game."), "");
        }
        if (club_.Parle()) {
            if (club_.Visible() >= 0)
                s += Case("online.visible", club_.Visible() != 0, Dit("Mes amis me voient", "My friends can see me"), Dit("Décochée : tu parais absent, tu ne vois plus qui est connecté et personne ne peut t'inviter.", "Off: you look away, you no longer see who is online and nobody can invite you."));
            s += Case("online.annonces", annonces_, Dit("Me dire quand un ami se connecte", "Tell me when a friend comes online"), Dit("Un mot discret à l'écran, jamais pendant une mission, une visée ou une scène du jeu.", "A quiet word on screen, never during a mission, while aiming or in a scene."));
            if (enLigne_)
                s += Case("online.solo", solo_, Dit("Voir mes amis même en solo", "Show my friends in solo too"), Dit("Dès que tu ouvres F4, même sans partie en ligne.", "As soon as you open F4, even without an online game."));
        }
        if (dedans) {
            if (partie_.SansSeance())
                s += Rangee("online.sansseance", "i", Dit("par le launcher", "from the launcher"), Dit("Chat, groupe et missions", "Chat, group and missions"),
                            Dit("Ils marchent dans une partie ouverte depuis le launcher HNH. Celle-ci partage les joueurs et leurs voitures.",
                                "They work in a game opened from the HNH launcher. This one shares the players and their cars."), "");
            // Ce que ce jeu ne sait pas faire se dit, avec le nom de ce qui manque : sinon, on croirait a une panne.
            if (const char* n = P::SansPersonnages())
                s += Rangee("online.manque.joueurs", "i", Dit("coupé", "off"), Dit("Voir les autres joueurs", "Seeing the other players"),
                            std::string(Dit("Ton jeu n'a pas la fonction ", "Your game does not have the function ")) + n + Dit(" : personne n'apparaît.", ": nobody appears."), "");
            if (const char* n = P::SansVoitures())
                s += Rangee("online.manque.voitures", "i", Dit("coupé", "off"), Dit("Partager les voitures", "Sharing cars"),
                            std::string(Dit("Ton jeu n'a pas la fonction ", "Your game does not have the function ")) + n + Dit(" : chacun garde les siennes.", ": everyone keeps their own."), "");
        }
        return s.empty() ? s : Section(Dit("Réglages en ligne", "Online settings")) + s;
    }
    // Une rangee de tous les jours : sans la pastille « à l'essai » des autres.
    static std::string Simple(const std::string& id, const char* genre, const std::string& valeur, const std::string& nom, const std::string& aide, const std::string& boutons) {
        return F::Ligne({"O", id, genre, "u", valeur, "0", "0", "0", "0", "", boutons, nom, aide});
    }
    static std::string Case(const char* id, bool oui, const char* nom, const char* aide) { return F::Ligne({"O", id, "t", "u", oui ? "1" : "0", "0", "1", "1", "0", "", "", nom, aide}); }
    // Le point de couleur devant le nom, dans cette fenetre comme sur la carte. Un moteur qui ne connait pas cette ligne la laisse de cote.
    static std::string Pastille(const std::string& id, std::uint32_t rvb) {
        char c[8];
        std::snprintf(c, sizeof(c), "%06X", rvb & 0xFFFFFFu);
        return F::Ligne({"P", id, c});
    }

    // ---- Les boutons du Club. Vrai : c'en etait un.
    bool AgirAuClub(const std::string& id) {
        std::uint32_t n = 0;
        if (Avec(id, "online.club.", n)) SonGeste(n, Acte::Rien);
        else if (Avec(id, "online.club.accepter.", n)) SonGeste(n, Acte::Accepter);
        else if (Avec(id, "online.club.rejoindre.", n)) SonGeste(n, Acte::Rejoindre);
        else if (Avec(id, "online.club.inviter.", n)) SonGeste(n, Acte::Inviter);
        else if (Avec(id, "online.club.refuser.", n)) SonGeste(n, Acte::Refuser);
        else if (Avec(id, "online.appel.", n) || Avec(id, "online.plustard.", n) || Avec(id, "online.non.", n)) RepondreA(n, id[7]);
        else if (Avec(id, "online.croise.", n)) {
            if (const Club::Appel* const r = Club::Trouver(club_.Rencontres(), n)) AjouterEnAmi(std::string(r->id), std::string(r->nom));
        } else if (Avec(id, "online.geste.", n)) FaireLeGeste(n);
        else if (id == "online.absents") absents_ = !absents_;
        else if (id == "online.voir") VoirMesAmis();
        else if (id == "online.annonces") Regle(id, !annonces_);
        else if (id == "online.solo") Regle(id, !solo_);
        else if (id == "online.visible") Regle(id, club_.Visible() < 1);
        else if (id == "online.depart.annuler") {
            const Depart d = std::exchange(depart_, {});
            // La bibliotheque s'en souvient : ma prochaine partie l'inviterait encore, ou elle dirait dans cinq minutes que ce depart a trop attendu.
            if (d.a) DireAuClub(Ecrire("club", "annuler").Texte("id", d.id).Dite());
            if (d.a) f_.Dire(F::Info, Dit("Annulé : tu restes ici.", "Cancelled: you stay here."));
        } else if (Avec(id, "online.mots.", n) && n < HNH_JOUEURS) Deplier(n, true);
        else if (Avec(id, "online.plus.", n) && n < HNH_JOUEURS) Deplier(n, false);
        else if (id == "online.club" || id.starts_with("online.absent.") || id == "online.personne" || id == "online.seul" || id == "online.depart") return true;
        else return false;
        return true;
    }
    void Deplier(std::uint32_t p, bool mots) {
        const bool ferme = fiche_ == p && ficheMots_ == mots;
        fiche_ = ferme ? HNH_JOUEURS : p;
        ficheMots_ = mots;
        ficheDe_ = salon_.Identite(p);
    }
    // Le verbe d'une rangee peut changer pendant qu'il la regarde (« Inviter » devient « Rejoindre ») : un appui qui tombe a cet instant ne compte pas.
    void SonGeste(std::uint32_t numero, Acte g) {
        const Club::Ami* const a = club_.LAmi(numero);
        if (!a) return f_.Dire(F::Info, Dit("Il n'est plus dans ta liste.", "They are no longer in your list."));
        const Actes la = AvecLui(*a);
        const std::string nom = club_.NomDe(*a), qui = a->id;
        const auto v = verbes_.find(numero);
        if (g == Acte::Rien) {
            if (la[0] == Acte::Rien) return f_.Dire(F::Info, Pourquoi(*a, Acte::Rien), false);
            if (v == verbes_.end() || v->second.geste != la[0] || maintenant_ - v->second.a < kChangeMs)
                return f_.Dire(F::Info, nom + Dit(" vient de changer. Regarde sa ligne, puis appuie de nouveau.", " just changed. Look at their line, then press again."), false);
            g = la[0];
        } else if (g != la[0] && g != la[1])
            return f_.Dire(F::Info, nom + Dit(" vient de changer. Regarde sa ligne, puis appuie de nouveau.", " just changed. Look at their line, then press again."), false);
        FaireLeGeste(g, qui, nom);
    }
    void FaireLeGeste(Acte g, const std::string& qui, const std::string& nom) {
        if (g == Acte::Refuser) {
            if (DemanderAuClub(Ecrire("club", "refuser").Texte("id", qui), nom + Dit(" : invitation refusée.", ": invitation declined.")))
                if (const Club::Appel* const i = Club::De(club_.Invitations(), qui)) club_.Repondu(i->numero);
            return;
        }
        const bool active = partie_.Active();
        if (g == Acte::Inviter) {
            if (!active && !DansLeMonde()) return;
            const bool ferme = active && (relais_ == 0 || Sur("inviter" + qui)), ouvre = ferme || !active;
            if (ferme && !Confirme("inviter" + qui, FermeMaPartie(nom) + Dit(" Appuie encore pour confirmer.", " Press again to confirm."), false)) return;
            if (!DemanderAuClub(Ecrire("club", "inviter").Texte("id", qui), (ouvre ? Dit("Ta partie s'ouvre, puis on invite ", "Your game opens, then we invite ") : Dit("Invitation pour ", "Inviting ")) + nom + "…", true)) return;
            creer_ = ouvre;
            accord_ = ferme ? qui : std::string();
            accordA_ = maintenant_;
            return;
        }
        if (active && !Confirme("chez" + qui, Dit("Tu quitteras cette partie pour aller chez ", "You will leave this game to join ") + nom + Dit(". Appuie encore pour confirmer.", ". Press again to confirm."), false)) return;
        if (DemanderAuClub(Ecrire("club", g == Acte::Accepter ? "accepter" : "rejoindre").Texte("id", qui), Dit("On prévient ", "Letting them know: ") + nom + "…", true)) creer_ = false;
    }
    // `quoi` : la lettre du bouton, « appel », « plustard » ou « non ».
    void RepondreA(std::uint32_t numero, char quoi) {
        const Club::Appel *const i = Club::Trouver(club_.Invitations(), numero), *const d = Club::Trouver(club_.Demandes(), numero);
        if (!i && !d) return f_.Dire(F::Info, Dit("Trop tard : cette invitation n'est plus valable.", "Too late: this invitation is no longer valid."));
        const std::string qui = i ? i->id : d->id, nom = i ? i->nom : d->nom;
        if (quoi == 'p') return club_.PlusTard(numero), f_.Dire(F::Info, Dit("Plus tard. L'invitation reste à côté de son nom.", "Later. The invitation stays next to their name."));
        if (i) return FaireLeGeste(quoi == 'a' ? Acte::Accepter : Acte::Refuser, qui, nom);
        if (quoi == 'a' ? AjouterEnAmi(qui, nom, true) : DemanderAuClub(Ecrire("club", "ecarter").Texte("id", qui), nom + Dit(" : demande refusée.", ": request declined."))) club_.Repondu(numero);
    }
    bool AjouterEnAmi(const std::string& qui, const std::string& nom, bool oui = false) {
        return DemanderAuClub(Ecrire("club", "ajouter").Texte("id", qui).Texte("nom", nom), nom + (oui ? Dit(" est maintenant ton ami.", " is now your friend.") : Dit(" : demande d'ami envoyée.", ": friend request sent.")));
    }
    void VoirMesAmis() {
        if (!enLigne_) return;
        solo_ = true;
        EcrireLeClub();
        if (!ChargerLeClub()) return f_.Dire(F::Non, Panne(partie_.LaPanne()));
        charge_ = true;
        f_.Dire(F::Info, Dit("On regarde qui est connecté…", "Looking for who is online…"));
    }
    void Regle(const std::string& id, bool oui) {
        if (id == "online.visible") {
            if (club_.Visible() < 0 || !DemanderAuClub(Ecrire("club", "visible").Oui("oui", oui), oui ? Dit("Tes amis te voient de nouveau.", "Your friends can see you again.") : Dit("Tu parais absent à tes amis.", "You look away to your friends."))) return;
            club_.SeMontrer(oui);  // la bibliotheque le redit, ou refuse
            visibleDit_ = true;
            return;
        }
        (id == "online.solo" ? solo_ : annonces_) = oui;
        EcrireLeClub();
        f_.Dire(F::Info, id == "online.solo" ? (oui ? Dit("Tes amis se montreront dès que tu ouvres F4.", "Your friends will show as soon as you open F4.") : Dit("En solo, tes amis ne se montreront plus.", "In solo, your friends will no longer show."))
                                             : (oui ? Dit("Tu sauras quand un ami se connecte.", "You will know when a friend comes online.") : Dit("Les connexions ne se diront plus.", "You will no longer be told.")));
    }
    // shvi\hnh_club.txt : deux reglages du joueur. Ni pseudo, ni ami.
    void LireLeClub(const std::string& chemin) {
        reglagesDuClub_ = chemin;
        annonces_ = solo_ = true;
#if defined(_WIN32)
        enLigne_ = kHorsPartie<P> && GetEnvironmentVariableW(L"HNH_ONLINE_RACINE", nullptr, 0) > 1;
#endif
        std::FILE* const f = std::fopen(chemin.c_str(), "rb");
        if (!f) return;
        char l[64];
        while (std::fgets(l, sizeof(l), f)) {
            char cle[16] = {};
            int v = 0;
            if (std::sscanf(l, "%15s %d", cle, &v) != 2) continue;
            if (!std::strcmp(cle, "annonces")) annonces_ = v != 0;
            else if (!std::strcmp(cle, "solo")) solo_ = v != 0;
        }
        std::fclose(f);
    }
    void EcrireLeClub() const {
        if (std::FILE* const f = std::fopen(reglagesDuClub_.c_str(), "wb")) {
            std::fprintf(f, "annonces %d\nsolo %d\n", annonces_ ? 1 : 0, solo_ ? 1 : 0);
            std::fclose(f);
        }
    }
    // Un mot tout pret, a tous ; ou a l'un d'eux, son nom devant s'ils sont plus de deux.
    void DireVite(std::uint32_t k, std::uint32_t a = HNH_JOUEURS) {
        if (k >= std::size(kMots)) return;
        std::string t = Dit(kMots[k].fr, kMots[k].en);
        if (a < HNH_JOUEURS && Combien() > 2) {
            t[0] = static_cast<char>(t[0] >= 'A' && t[0] <= 'Z' ? t[0] + 32 : t[0]);
            t = Pseudo(a) + ", " + t;
        }
        Parler(t + Dit(" !", "!"), false);
    }

    // ---- « Actions de l'hôte » (hnh_online_pouvoirs.hpp). Une page a elle, que seul l'hote autorise voit. Le module envoie et verifie ; ici, les boutons,
    // et, chez celui qui recoit, les lignes du menu solo.
    static constexpr std::string_view kHote = "online.hote.";
    using Pa = hnh_online::pouvoirs::Action;
    using PaFait = hnh_online::pouvoirs::Resultat;
    using PaRaison = hnh_online::pouvoirs::Raison;
    using Don = Trainer::Don;
    static constexpr std::uint32_t kTous = hnh_online::pouvoirs::kTous;

    bool HoteAutorise() const {
        return partie_.Active() && partie_.Dedans() && partie_.Parle() && !modsFermes_ && partie_.HoteCourant() && salon_.LesDroits() == S::Droits::Permis;
    }
    void Brancher() {
        auto& m = hnh_online::pouvoirs::M().mains;
        m.hoteRefuse = salon_.HoteRefuse();
        SuivreLesDemandes();
        if (m.aQui == this) return;
        m.aQui = this;
        hnh_online::pouvoirs::M().effets = {};  // une page neuve : rien de ce qui etait voulu avant elle
        m.faire = [this](const hnh_online::pouvoirs::Ordre& o) { return Faire(o); };
        m.lacher = [this] { f_.t_.ToutLacher(); };
        m.dire = [this](const hnh_online::pouvoirs::Ordre& o, PaFait r) { Recu(o, r); };
        // 1.17 : ce qui dure, et les reponses (hnh_online_hote.hpp).
        m.tenir = [this](std::size_t k, bool oui) {
            if (oui && k == hnh_online::pouvoirs::kBitGel && f_.t_.Context().inVehicle) return PaFait::kPasMaintenant;
            return De(f_.t_.Tenir(hnh_online::pouvoirs::kTenues[k].id, oui));
        };
        m.allume = [this](std::size_t k) { return f_.t_.Allumee(hnh_online::pouvoirs::kTenues[k].id); };
        m.redire = [this](std::size_t k) { f_.t_.Redire(hnh_online::pouvoirs::kTenues[k].id); };
        m.change = [this](std::size_t k, bool oui) { Change(k, oui); };
        m.raison = [this] {
            const int n = f_.t_.Empeche();
            return n == 1 ? PaRaison::kCharge : n == 2 ? PaRaison::kATerre : n == 3 ? PaRaison::kScene : PaRaison::kRien;
        };
        m.auVolant = [this] { return AuVolantMoi(); };
        m.regler = [this](std::size_t k, const float* v) { return De(f_.t_.Regler(hnh_online::pouvoirs::kNombres[k].id, v)); };
        m.reglee = [this](std::size_t k, float v) { return f_.t_.Reglee(hnh_online::pouvoirs::kNombres[k].id, v); };
        m.nombre = [this](std::size_t k, bool oui) { NombreChange(k, oui); };
        m.leMien = [this](std::size_t k) { return LeMien(k); };
        m.identite = [this](std::uint32_t p) { return salon_.Qui(p) ? salon_.Identite(p) : std::string(); };
        m.repondu = [this](const hnh_online::pouvoirs::Repondu& r) { Reponse(r); };
    }

    bool AuVolantMoi() const { return f_.t_.Context().inVehicle && partie_.Moi().siege == -1; }  // passager, la voiture est a un autre
    // Un ordre deja verifie, sur mon personnage.
    static PaFait De(Don d) { return d == Don::Fait ? PaFait::kFait : d == Don::Attend ? PaFait::kAttend : d == Don::PasMaintenant ? PaFait::kPasMaintenant : PaFait::kRefuse; }
    PaFait Faire(const hnh_online::pouvoirs::Ordre& o) {
        Trainer& t = f_.t_;
        const bool oui = o.valeur != 0, enVoiture = t.Context().inVehicle;
        switch (o.action) {
        case Pa::kVenir:
            if (enVoiture)
                if (const Don d = t.Descendre(); d != Don::Fait) return De(d);
            return De(t.AllerA(V(o.pos[0], o.pos[1], o.pos[2])));
        case Pa::kSoigner: return De(t.Remettre());
        case Pa::kGilet: return De(t.Donner("care.armor"));
        case Pa::kArmes:
            if (!oui)
                if (const Don d = t.Donner("weapon.giveall"); d != Don::Fait) return De(d);
            return De(t.Donner("ammo.all"));
        case Pa::kInvincible: {  // les deux lignes : avec la premiere seule, les coups des joueurs comptent encore
            const Don a = t.Tenir("player.god", oui), b = t.Tenir("player.nodamage", oui);
            return De(a == Don::Attend || b == Don::Attend ? Don::Attend : a == Don::Fait ? a : b);
        }
        case Pa::kRecherche: return De(t.Etoiles(static_cast<int>(o.valeur)));
        case Pa::kReparer: return enVoiture && partie_.Moi().siege != -1 ? PaFait::kPasMaintenant : De(t.Donner("veh.repair"));  // celui qui conduit tient cette voiture
        case Pa::kVoiture: return De(t.DonnerVoiture(o.valeur, o.numero, !Creation() && hnh_online::registre::Peut()));
        case Pa::kSaut: return De(t.Tenir("player.superjump", oui));
        case Pa::kCourse: return De(t.Tenir("player.fastrun", oui));
        case Pa::kGeler: return oui && enVoiture ? PaFait::kPasMaintenant : De(t.Tenir("player.freeze", oui));
        case Pa::kSortir: return De(t.Descendre());
        case Pa::kCoup: {
            const auto& q = hnh_online::pouvoirs::kCoups[static_cast<std::size_t>(o.valeur)];  // borne par Lire
            return q.volant && !AuVolantMoi() ? PaFait::kPasMaintenant : De(t.Donner(q.id));
        }
        default: return PaFait::kRefuse;
        }
    }
    // La partie fait naitre quelqu'un ou une voiture en ce moment : une creation a la fois.
    bool Creation() const {
#if defined(HNH_ONLINE_VEHICULES)
        if (hnh_online::vehicules::M().creation.epingle) return true;
#endif
#if defined(HNH_ONLINE_PANTINS)
        if (hnh_online::pantins::EnCreation(partie_.Ici().temps_ms) || hnh_online::pantins::VoitureOccupee(partie_.Ici().temps_ms)) return true;
#endif
        return false;
    }
    // Ce qui vient de changer pour moi, en une phrase.
    void Recu(const hnh_online::pouvoirs::Ordre& o, PaFait r) {
        if (hnh_online::pouvoirs::JeSuisLHote(partie_.Ici())) {  // « Tout le monde », lui compris : il voit le reste
            if (o.action == Pa::kVoiture && (r == PaFait::kRefuse || r == PaFait::kTropTard)) Annoncer(F::Non, Dit("Ta voiture n'a pas pu apparaître. Réessaie, ou prends un autre modèle.", "Your car could not appear. Try again, or pick another model."), false);
            return;
        }
        if (r != PaFait::kFait) return;
        const bool oui = o.valeur != 0;
        std::string s;
        switch (o.action) {
        case Pa::kVenir: s = Dit("Tu changes d'endroit.", "You are moving somewhere else."); break;
        case Pa::kSoigner: s = Dit("Santé au maximum.", "Full health."); break;
        case Pa::kGilet: s = Dit("Gilet pare-balles : il arrive.", "Body armour: on its way."); break;
        case Pa::kArmes: s = oui ? Dit("Munitions au maximum.", "Full ammo.") : Dit("Des armes et des munitions arrivent.", "Weapons and ammo are on their way."); break;
        case Pa::kInvincible: s = oui ? Dit("Plus rien ne peut te blesser.", "Nothing can hurt you any more.") : Dit("Les coups comptent de nouveau pour toi.", "You can be hurt again."); break;
        case Pa::kRecherche:
            s = !oui ? std::string(Dit("La police ne te cherche plus.", "The police are no longer after you."))
                     : Dit("La police te cherche : ", "The police are after you: ") + std::to_string(o.valeur) + (o.valeur > 1 ? Dit(" étoiles.", " stars.") : Dit(" étoile.", " star."));
            break;
        case Pa::kReparer: s = Dit("Ta voiture est réparée.", "Your car is repaired."); break;
        case Pa::kVoiture: s = Dit("Une voiture est là, devant toi.", "A car is there, in front of you."); break;
        case Pa::kSaut: s = oui ? Dit("Super saut : activé.", "Super jump: on.") : Dit("Super saut : terminé.", "Super jump: over."); break;
        case Pa::kCourse: s = oui ? Dit("Course rapide : activée.", "Fast run: on.") : Dit("Course rapide : terminée.", "Fast run: over."); break;
        case Pa::kGeler: s = oui ? Dit("Tu ne peux plus bouger pour l'instant.", "You cannot move for now.") : Dit("Tu peux de nouveau bouger.", "You can move again."); break;
        case Pa::kArreter:
            if (oui) s = Dit("Les effets en cours sont terminés.", "The current effects are over."), Depasser();
            break;
        case Pa::kCoup: s = f_.Nom(std::string(hnh_online::pouvoirs::kCoups[static_cast<std::size_t>(o.valeur)].id)) + Dit(" : c'est fait.", ": done."); break;
        default: break;
        }
        if (!s.empty()) Annoncer(F::Info, s);
    }
    // Un effet qui dure vient de s'allumer pour moi, ou de s'eteindre : la meme phrase que pour l'ordre d'un instant. Quatre effets reviennent d'un coup apres
    // une coupure : ce qui attend encore d'etre montre a l'ecran est depasse, et une seule phrase dit tout ce qui est allume.
    void Change(std::size_t bit, bool oui) {
        namespace po = hnh_online::pouvoirs;
        if (po::JeSuisLHote(partie_.Ici()) || bit == po::kBitBlesse || po::kTenues[bit].monde) return;  // celui-la va avec « invincible » ; le monde est a tous
        if (Depasser()) return Effet(EnCours());
        switch (bit) {
        case po::kBitDieu: return Effet(oui ? Dit("Plus rien ne peut te blesser.", "Nothing can hurt you any more.") : Dit("Les coups comptent de nouveau pour toi.", "You can be hurt again."));
        case po::kBitSaut: return Effet(oui ? Dit("Super saut : activé.", "Super jump: on.") : Dit("Super saut : terminé.", "Super jump: over."));
        case po::kBitCourse: return Effet(oui ? Dit("Course rapide : activée.", "Fast run: on.") : Dit("Course rapide : terminée.", "Fast run: over."));
        case po::kBitGel: return Effet(oui ? Dit("Tu ne peux plus bouger pour l'instant.", "You cannot move for now.") : Dit("Tu peux de nouveau bouger.", "You can move again."));
        case po::kBitPolice: return Effet(oui ? Dit("La police te laisse tranquille.", "The police leave you alone.") : Dit("La police peut de nouveau te chercher.", "The police can look for you again."));
        default: return Effet(f_.Nom(std::string(po::kTenues[bit].id)) + (oui ? Dit(" : activé.", ": on.") : Dit(" : terminé.", ": over.")));
        }
    }
    void Effet(const std::string& phrase) {
        if (dEffets_.size() >= 8) dEffets_.pop_front();
        dEffets_.push_back(hnh_online::lignes::Montrable(phrase, kParoleMax));
        Annoncer(F::Info, phrase);
    }
    bool Depasser() {  // vrai : une phrase d'effet attendait encore d'etre montree, elle ne le sera plus
        bool un = false;
        for (std::size_t k = avis_.size(); k-- > (avisA_ ? 1u : 0u);)
            if (std::find(dEffets_.begin(), dEffets_.end(), avis_[k]) != dEffets_.end()) avis_.erase(avis_.begin() + static_cast<std::ptrdiff_t>(k)), un = true;
        return un;
    }
    std::string EnCours() {
        namespace po = hnh_online::pouvoirs;
        const std::pair<std::size_t, const char*> noms[] = {{po::kBitDieu, Dit("invincible", "invincible")}, {po::kBitSaut, Dit("super saut", "super jump")}, {po::kBitCourse, Dit("course rapide", "fast run")},
                                                            {po::kBitPolice, Dit("plus de police", "no more police")}, {po::kBitGel, Dit("gelé sur place", "frozen in place")}};
        std::string s;
        for (const auto& [k, nom] : noms) if (f_.t_.Allumee(po::kTenues[k].id) == 1) s += (s.empty() ? "" : ", ") + std::string(nom);
        for (std::size_t k = po::kBitPolice + 1; k < po::kBits; ++k) {
            if (po::kTenues[k].id.empty() || po::kTenues[k].monde || f_.t_.Allumee(po::kTenues[k].id) != 1) continue;
            std::string nom = f_.Nom(std::string(po::kTenues[k].id));
            if (!nom.empty() && nom[0] >= 'A' && nom[0] <= 'Z') nom[0] = static_cast<char>(nom[0] + 32);
            s += (s.empty() ? "" : ", ") + nom;
        }
        return s.empty() ? std::string(Dit("Les effets en cours sont terminés.", "The current effects are over.")) : Dit("En ce moment, pour toi : ", "On you right now: ") + s + ".";
    }

    // ---- Ce que l'hote vient de demander, et ce que chacun repond : « Soigner : fait chez Zoé. », ou la raison.
    static constexpr std::size_t kSansNombre = hnh_online::pouvoirs::kNombres.size();
    struct Demandee {
        std::string nom;
        std::array<std::uint32_t, HNH_JOUEURS> numeros{};  // un ordre d'un instant ; 0 : un effet qui dure
        std::uint64_t bits = 0;                            // ... lequel, et s'il s'allume
        std::size_t nombre = kSansNombre;                  // ou un nombre, par son rang dans kNombres
        std::size_t rang = 0;                              // sa case chez l'ami, pour un ordre d'un instant
        bool oui = false, aDire = false;
        std::uint32_t a = 0, quand = 0;                    // a qui, un bit par place ; l'heure de l'appui
        enum class Mot : std::uint8_t { Rien, Fait, Attend, Non };
        std::array<Mot, HNH_JOUEURS> mots{};
        std::array<PaRaison, HNH_JOUEURS> raisons{};
    };
    void Demandee1(const std::string& nom, std::uint32_t qui, std::uint64_t bits, bool oui, std::size_t nombre = kSansNombre) {
        if (!hnh_online::pouvoirs::Neuf()) return;
        const std::uint32_t autres = hnh_online::pouvoirs::LesAutres(partie_.Ici());
        Demandee d;
        d.nom = nom;
        d.a = qui == kTous ? autres : qui < HNH_JOUEURS ? 1u << qui & autres : 0;
        d.bits = bits;
        d.nombre = nombre;
        d.oui = oui;
        d.quand = maintenant_;
        if (nombre != kSansNombre) std::erase_if(demandees_, [&](const Demandee& x) { return x.nombre == nombre; });
        else if (!bits) {
            d.rang = hnh_online::pouvoirs::M().rang;
            for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) if (d.a >> p & 1u) d.numeros[p] = hnh_online::pouvoirs::M().envoye;
            for (Demandee& x : demandees_) if (x.rang == d.rang) x.a &= ~d.a;  // le meme, redemande avant sa reponse : chez l'ami, le neuf a pris sa place
            std::erase_if(demandees_, [](const Demandee& x) { return !x.a; });
        }
        if (bits) std::erase_if(demandees_, [&](const Demandee& x) { return (x.bits & bits) != 0; });  // allume puis eteint : seul le dernier compte
        if (!d.a) return;
        if (demandees_.size() >= 6) demandees_.pop_front();
        demandees_.push_back(std::move(d));
    }
    static void Repondre(Demandee& d, std::uint32_t p, typename Demandee::Mot mot, PaRaison raison) {
        if (d.mots[p] == mot && d.raisons[p] == raison) return;
        d.mots[p] = mot;
        d.raisons[p] = raison;
        d.aDire = true;
    }
    void Reponse(const hnh_online::pouvoirs::Repondu& r) {
        using Mot = typename Demandee::Mot;
        for (Demandee& d : demandees_)
            if ((d.a >> r.de & 1u) && r.numero && d.numeros[r.de] == r.numero && d.mots[r.de] != Mot::Fait)
                Repondre(d, r.de, r.resultat == static_cast<std::uint32_t>(PaFait::kFait) ? Mot::Fait : r.resultat == static_cast<std::uint32_t>(PaFait::kAttend) ? Mot::Attend : Mot::Non, r.raison);
    }
    // A chaque image. Un effet qui dure se lit dans l'etat que chacun renvoie ; sans un mot de quelqu'un pendant quatre secondes, l'hote le sait aussi. Son
    // personnage n'envoie plus rien non plus : il charge, et cela se sait plus tot.
    void SuivreLesDemandes() {
        using Mot = typename Demandee::Mot;
        if (!HoteAutorise()) return pourMoi_ = true, demandees_.clear();
        RevenirAMoi();
        if (demandees_.empty()) return;
        const hnh_online::Contexte& c = partie_.Ici();
        for (Demandee& d : demandees_) {
            const std::uint32_t age = maintenant_ - d.quand;
            bool tous = true;
            for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) {
                if (!(d.a >> p & 1u) || d.mots[p] == Mot::Fait || d.mots[p] == Mot::Non) continue;
                if (!(c.presents >> p & 1u)) { d.a &= ~(1u << p); continue; }  // parti : la partie l'a deja dit
                const auto& x = hnh_online::pouvoirs::M().effets.chez[p];
                if (d.bits && age >= 100) {
                    if (d.oui && (x.refuses & d.bits)) Repondre(d, p, Mot::Non, PaRaison::kJeu);
                    else if (d.oui ? (x.vrais & d.bits) == d.bits : !(x.vrais & d.bits)) Repondre(d, p, Mot::Fait, PaRaison::kRien);
                    else if (d.oui && x.raison != PaRaison::kRien) Repondre(d, p, Mot::Attend, x.raison);
                }
                if (d.nombre != kSansNombre)
                    if (const auto& n = x.nombres[d.nombre]; n.repondu && n.vuLa == n.ditLa && n.vu == n.dit)
                        Repondre(d, p, n.resultat == static_cast<std::uint32_t>(PaFait::kFait) ? Mot::Fait : n.resultat == static_cast<std::uint32_t>(PaFait::kAttend) ? Mot::Attend : Mot::Non, n.raison);
                if (d.mots[p] == Mot::Rien && age >= (c.frais[p] ? 4000u : 1500u)) Repondre(d, p, Mot::Attend, PaRaison::kCharge);
                tous = tous && d.mots[p] != Mot::Rien;
            }
            if (d.aDire && (tous || age >= 400)) d.aDire = false, DireLaDemandee(d);
        }
        std::erase_if(demandees_, [&](const Demandee& d) {
            bool reste = false;
            for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) reste = reste || ((d.a >> p & 1u) && (d.mots[p] == Mot::Rien || d.mots[p] == Mot::Attend));
            return !reste || (!d.bits && d.nombre == kSansNombre && maintenant_ - d.quand > 90000);  // un ordre d'un instant s'oublie ; un effet, lui, est toujours voulu
        });
    }
    static const char* Excuse(PaRaison r, bool reviendra) {
        switch (r) {
        case PaRaison::kCharge: return reviendra ? Dit(" charge encore, ce sera fait dès son retour.", " is still loading, it will be done once they are back.") : Dit(" charge encore. Redemande dans un instant.", " is still loading. Ask again in a moment.");
        case PaRaison::kMission: return reviendra ? Dit(" est en mission, ce sera fait après.", " is in a mission, it will be done after it.") : Dit(" est en mission. Redemande après.", " is in a mission. Ask again after it.");
        case PaRaison::kATerre: return reviendra ? Dit(" est à terre, ce sera fait dès son retour.", " is down, it will be done once they are back.") : Dit(" est à terre. Redemande dans un instant.", " is down. Ask again in a moment.");
        case PaRaison::kScene: return reviendra ? Dit(" regarde une scène, ce sera fait après.", " is watching a scene, it will be done after it.") : Dit(" regarde une scène. Redemande après.", " is watching a scene. Ask again after it.");
        case PaRaison::kPasAuVolant: return reviendra ? Dit(" n'est pas au volant, ce sera fait dès le prochain trajet.", " is not driving, it will be done on the next drive.") : Dit(" n'est pas au volant.", " is not driving.");
        case PaRaison::kEnVoiture: return reviendra ? Dit(" est en voiture, ce sera fait quand il en sortira.", " is in a car, it will be done once they get out.") : Dit(" est en voiture : il faut être à pied.", " is in a car: they must be on foot.");
        case PaRaison::kEnRoute: return Dit(" la reçoit dans un instant.", " gets it in a moment.");
        case PaRaison::kVite: return Dit(" a reçu trop de demandes d'un coup. Attends un instant.", " got too many requests at once. Wait a moment.");
        case PaRaison::kTard: return Dit(" n'a pas pu le recevoir à temps. Redemande.", " could not get it in time. Ask again.");
        default: return Dit(" ne peut pas : son jeu refuse.", " cannot: their game refuses.");
        }
    }
    void DireLaDemandee(const Demandee& d) {
        using Mot = typename Demandee::Mot;
        std::string faits, autres;
        auto ton = F::Bien;
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) {
            if (!(d.a >> p & 1u) || d.mots[p] == Mot::Rien) continue;
            if (d.mots[p] == Mot::Fait) { faits += (faits.empty() ? "" : ", ") + Pseudo(p); continue; }
            autres += (autres.empty() ? "" : " ") + Pseudo(p) + Excuse(d.raisons[p], d.mots[p] == Mot::Attend);
            ton = d.mots[p] == Mot::Non ? F::Non : ton == F::Non ? ton : F::Info;
        }
        if (!faits.empty()) faits = Dit("fait chez ", "done for ") + faits + ".";
        Annoncer(ton, d.nom + Dit(" : ", ": ") + faits + (faits.empty() || autres.empty() ? "" : " ") + autres, false);
    }

    // Pour qui : tout le monde, une place, ou HNH_JOUEURS : celui qui etait choisi n'est plus la.
    std::uint32_t Cible() const { return hotePour_ == kTous || (hotePour_ < HNH_JOUEURS && hotePour_ != MaPlace() && (partie_.Ici().presents >> hotePour_ & 1u)) ? hotePour_ : HNH_JOUEURS; }
    // Ce que l'hote a deja allume pour lui, ou pour tous.
    bool Allume(Pa a) const {
        const std::uint32_t qui = Cible();
        bool un = false;
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) {
            if (qui != kTous ? p != qui : p != MaPlace() ? !(partie_.Ici().presents >> p & 1u) : !hnh_online::pouvoirs::PourLHoteAussi(a)) continue;
            if (!hnh_online::pouvoirs::Donne(a, p)) return false;
            un = true;
        }
        return un;
    }
    bool Appui() {
        if (hnh_online::pouvoirs::Presser(maintenant_)) return true;
        f_.Dire(F::Info, Dit("Doucement : attends une seconde, puis recommence.", "Easy: wait a second, then try again."));
        return false;
    }
    void DitAuJoueur(std::uint32_t p, const char* fr, const char* en) { f_.Dire(F::Info, Joueur(p) + Dit(fr, en), !Nomme(p)); }
    // L'ordre est parti, ou non. Ce qui en est fait se decide chez celui qui le recoit : ici, il est seulement demande.
    void Parti(std::int32_t r, const std::string& nom, std::uint32_t qui) {
        if (!r) return f_.Dire(F::Bien, nom + Dit(" : demandé pour ", ": requested for ") + (qui < HNH_JOUEURS ? Joueur(qui) : std::string(Dit("tout le monde", "everyone"))) + ".", qui >= HNH_JOUEURS || !Nomme(qui));
        f_.Dire(r == -5 ? F::Info : F::Non, r == -5 ? Dit("Personne d'autre n'est là pour l'instant.", "Nobody else is here right now.")
                                          : r == -3 ? Dit("Doucement : trop de demandes d'un coup. Attends un instant.", "Easy: too many requests at once. Wait a moment.")
                                                    : Dit("La demande n'est pas partie. Réessaie dans un instant.", "The request was not sent. Try again in a moment."));
    }
    // Celui qui etait choisi est parti ; ou ce qu'on lui demande attendra la fin de sa mission.
    bool Possible(std::uint32_t qui, Pa a, bool eteindre) {
        if (qui == HNH_JOUEURS) return f_.Dire(F::Info, Dit("Choisis d'abord un joueur.", "Choose a player first.")), false;
        if (qui < HNH_JOUEURS && !eteindre && hnh_online::pouvoirs::PasEnMission(a) && (partie_.Ici().etat[qui].drapeaux & HNH_EN_MISSION))
            return DitAuJoueur(qui, " est en mission : attends la fin.", " is in a mission: wait for it to end."), false;
        return true;
    }
    void Ordonner(std::uint32_t qui, Pa a, std::uint64_t valeur, const std::string& nom, bool eteindre = false) {
        if (!Possible(qui, a, eteindre) || !Appui()) return;
        const std::int32_t r = hnh_online::pouvoirs::Demander(partie_.Ici(), qui, a, valeur);
        Parti(r, nom, qui);
        if (!r) Demandee1(nom, qui, hnh_online::pouvoirs::BitsDe(a), valeur != 0);
    }
    // « Plus de police » : ses etoiles s'effacent tout de suite, puis la police le laisse tant que la case est cochee, sur tous les PC (hnh_online_hote.hpp).
    static constexpr std::uint64_t kSansPolice = hnh_online::pouvoirs::Un(hnh_online::pouvoirs::kBitPolice);
    bool Laisse(std::uint32_t qui) const {
        const hnh_online::Contexte& c = partie_.Ici();
        const auto un = [&](std::uint32_t p) { return (hnh_online::pouvoirs::VouluPour(hnh_online::pouvoirs::M(), p, 0) & kSansPolice) != 0; };
        if (qui != kTous) return qui < HNH_JOUEURS && un(qui);
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) if ((p == c.ma_place || (c.presents >> p & 1u)) && !un(p)) return false;
        return true;
    }
    void Calmer(bool oui) {
        const std::uint32_t qui = Cible();
        if (!Possible(qui, Pa::kRecherche, true) || !Appui()) return;  // en mission aussi : l'effet attendra la fin
        const std::string nom = std::string(Dit(kCalme.fr, kCalme.en)) + (oui ? Dit(", activé", ", on") : Dit(", arrêté", ", off"));
        const std::int32_t r = oui ? hnh_online::pouvoirs::Demander(partie_.Ici(), qui, Pa::kRecherche, 0) : 0;
        if (!r) hnh_online::pouvoirs::Souhaiter(qui, kSansPolice, oui);
        Parti(r, nom, qui);
        if (!r) Demandee1(nom, qui, kSansPolice, oui);
    }
    // Chacun a sa place devant moi, ou autour de ma voiture. Leur PC refuse tout ce qui n'est pas pres de moi.
    void Amener() {
        const hnh_online::Contexte& c = partie_.Ici();
        const HnhEtat& e = partie_.Moi();
        const std::uint32_t qui = Cible();
        if (!Possible(qui, Pa::kVenir, false) || !DansLeMonde()) return;
        if (!(e.drapeaux & HNH_VIVANT) || (e.drapeaux & (HNH_SAUTE | HNH_TOMBE | HNH_NAGE | HNH_ENTRE | HNH_SORT)) || !(std::hypot(e.vitesse[0], e.vitesse[1], e.vitesse[2]) < 5.0f))
            return f_.Dire(F::Info, Dit("Arrête-toi d'abord sur un sol ferme, puis recommence.", "Stop on solid ground first, then try again."));
        if (!Appui()) return;
        static constexpr float kAPied[] = {0, 40, -40}, kEnVoiture[] = {90, -90, 180};
        const bool assis = f_.t_.Context().inVehicle;
        std::int32_t r = -5;
        std::size_t k = 0;
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) {
            if (p == c.ma_place || (qui != kTous ? p != qui : !(c.presents >> p & 1u))) continue;
            const float d = assis ? 5.0f : 2.2f, a = (e.cap + (assis ? kEnVoiture : kAPied)[k++ % 3]) * 0.01745329f;
            const float la[3] = {e.pos[0] - std::sin(a) * d, e.pos[1] + std::cos(a) * d, e.pos[2]};
            r = hnh_online::pouvoirs::Demander(c, p, Pa::kVenir, 0, la);
            if (r) break;
            Demandee1(Dit("Amener près de moi", "Bring to me"), p, 0, true);
        }
        Parti(r, Dit("Amener près de moi", "Bring to me"), qui);
    }
    // Celui qui conduit tient la voiture : c'est a lui qu'on le demande, meme si un passager est choisi.
    void Reparer() {
        const hnh_online::Contexte& c = partie_.Ici();
        const char* const nom = Dit("Réparer la voiture", "Repair the car");
        std::uint32_t qui = Cible();
        if (qui < HNH_JOUEURS) {
            const std::uint32_t voiture = c.etat[qui].vehicule;
            if (!voiture) return DitAuJoueur(qui, " n'est pas en voiture.", " is not in a car.");
            std::uint32_t auVolant = HNH_JOUEURS;
            for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p)
                if ((p == c.ma_place || (c.presents >> p & 1u)) && c.etat[p].vehicule == voiture && c.etat[p].siege == -1) auVolant = p;
            if (auVolant == HNH_JOUEURS) return f_.Dire(F::Info, Dit("Personne n'est au volant de cette voiture.", "Nobody is driving this car."));
            if (auVolant == c.ma_place) {
                if (!Appui()) return;
                hnh_online::Jalon(hnh_online::Morceau::kPage, "reparer", maintenant_);
                if (f_.t_.Donner("veh.repair") != Don::Fait) return f_.Dire(F::Non, Dit("Le jeu a refusé. Réessaie dans un instant.", "The game refused. Try again in a moment."));
                return f_.Dire(F::Bien, std::string(nom) + Dit(" : c'est fait.", ": done."));
            }
            qui = auVolant;
        }
        Ordonner(qui, Pa::kReparer, 0, nom);
    }
    struct Geste { std::string_view mot; Pa action; std::uint64_t valeur; const char *fr, *en; };
    static constexpr Geste kGestes[] = {
        {"soigner", Pa::kSoigner, 0, "Soigner", "Heal"},           {"gilet", Pa::kGilet, 0, "Gilet pare-balles", "Body armour"}, {"armes", Pa::kArmes, 0, "Armes et munitions", "Weapons and ammo"},
        {"munitions", Pa::kArmes, 1, "Munitions", "Ammo"},         {"police", Pa::kRecherche, 0, "Plus recherché", "No longer wanted"}, {"police.1", Pa::kRecherche, 1, "1 étoile", "1 star"},
        {"police.3", Pa::kRecherche, 3, "3 étoiles", "3 stars"},   {"police.5", Pa::kRecherche, 5, "5 étoiles", "5 stars"},       {"sortir", Pa::kSortir, 0, "Sortir de voiture", "Get out of the car"},
        {"arreter", Pa::kArreter, 0, "Tout arrêter", "Stop everything"}};
    static constexpr Geste kCases[] = {{"invincible", Pa::kInvincible, 0, "Invincible", "Invincible"}, {"saut", Pa::kSaut, 0, "Super saut", "Super jump"},
                                       {"course", Pa::kCourse, 0, "Course rapide", "Fast run"},        {"geler", Pa::kGeler, 0, "Geler", "Freeze"}};
    static constexpr Geste kCalme{"calme", Pa::kRecherche, 0, "Plus de police", "No more police"};
    void Cocher(const Geste& g, bool oui) { Ordonner(Cible(), g.action, oui, std::string(Dit(g.fr, g.en)) + (oui ? Dit(", activé", ", on") : Dit(", arrêté", ", off")), !oui); }
    bool ActionHote(const std::string& id) {
        if (!HoteAutorise()) return false;
        const std::string_view mot = std::string_view(id).substr(kHote.size());
        if (hnh_online::pouvoirs::Neuf() && mot == kCalme.mot) return Calmer(!Laisse(Cible())), true;
        for (const Geste& g : kGestes)
            if (mot == g.mot && g.action == Pa::kRecherche && g.valeur && Laisse(Cible()))
                return f_.Dire(F::Info, Dit("« Plus de police » est allumé : décoche-le d'abord.", "“No more police” is on: untick it first.")), true;
        for (const Geste& g : kGestes)
            if (mot == g.mot) return Ordonner(Cible(), g.action, g.valeur, Dit(g.fr, g.en), g.action == Pa::kArreter), true;
        for (const Geste& g : kCases)
            if (mot == g.mot) return Cocher(g, !Allume(g.action)), true;
        if (mot == "venir") return Amener(), true;
        if (mot == "reparer") return Reparer(), true;
        if (mot == "aller") {
            if (const std::uint32_t qui = Cible(); qui < HNH_JOUEURS) Aller(qui);
            else f_.Dire(F::Info, Dit("Choisis d'abord un joueur.", "Choose a player first."));
            return true;
        }
        if (mot == "modele") {
            const ModelKey m = f_.t_.VoitureChoisie();
            if (m) Ordonner(Cible(), Pa::kVoiture, m, Dit("Une voiture", "A car"));
            else f_.Dire(F::Info, Dit("Choisis d'abord une voiture.", "Choose a car first."));
            return true;
        }
        return mot == "qui" || mot == "categorie" || mot == "etat" || mot.starts_with("pour.");
    }
    bool ReglerHote(const std::string& id, double v) {
        if (!HoteAutorise()) return false;
        const std::string_view mot = std::string_view(id).substr(kHote.size());
        if (mot.starts_with("pour.")) return ChoisirPour(v), true;
        if (hnh_online::pouvoirs::Neuf() && mot == kCalme.mot) return Calmer(v != 0), true;
        for (const Geste& g : kCases)
            if (mot == g.mot) return Cocher(g, v != 0), true;
        if (mot == "qui") {
            if (v >= 0 && v < static_cast<double>(hoteListe_.size())) hotePour_ = hoteListe_[static_cast<std::size_t>(v)];
            return true;
        }
        if (mot != "categorie" && mot != "modele") return false;
        f_.Regler(mot == "modele" ? "spawn.model" : "spawn.category", v);  // les memes listes que la page Vehicules
        if (mot == "modele") f_.Dire(F::Info, Dit("Appuie sur « Donner » pour l'offrir.", "Press “Give” to hand it over."));
        return true;
    }

    static std::string Gros(const char* mot, const char* verbe, const char* nom, const char* aide, const std::string& boutons = {}) { return Rangee(std::string(kHote) + mot, "b", verbe, nom, aide, boutons); }
    static std::string Choix(const std::string& id, const std::vector<std::string>& noms, std::size_t choisi, const std::string& boutons, const char* nom, const char* aide) {
        std::vector<std::string> l{"L", id};
        l.insert(l.end(), noms.begin(), noms.end());
        return F::Ligne({"O", id, "c", "ue", std::to_string(std::min(choisi, noms.size() - 1)), "0", std::to_string(noms.size() - 1), "1", "0", "", boutons, nom, aide}) + F::Ligne(l);
    }
    std::string Coche(const Geste& g, const char* aide) const {
        return F::Ligne({"O", std::string(kHote) + std::string(g.mot), "t", "ue", Allume(g.action) ? "1" : "0", "0", "1", "1", "0", "", "", Dit(g.fr, g.en), aide});
    }
    std::string PageHote() {
        const hnh_online::Contexte& c = partie_.Ici();
        const std::uint32_t qui = Cible();
        std::string s = F::Ligne({"C", "hote", "commandes", Dit("Actions de l'hôte", "Host actions"), Dit("Choisis un joueur ou tout le monde, puis appuie. L'heure et le ciel valent pour tous.", "Choose a player or everyone, then press. Time and sky are for everyone.")});
        s += Section(Dit("Pour qui", "For whom"));
        std::vector<std::string> noms;
        hoteListe_.clear();
        const auto ajouter = [&](std::uint32_t p, std::string nom) { hoteListe_.push_back(p); noms.push_back(std::move(nom)); };
        if (qui == HNH_JOUEURS) ajouter(HNH_JOUEURS, Dit("Choisis un joueur", "Choose a player"));
        ajouter(kTous, Dit("Tout le monde", "Everyone"));
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p)
            if (p != c.ma_place && (c.presents >> p & 1u)) ajouter(p, Joueur(p));
        s += Choix("online.hote.qui", noms, static_cast<std::size_t>(std::find(hoteListe_.begin(), hoteListe_.end(), qui) - hoteListe_.begin()), "", Dit("Joueur", "Player"),
                   Dit("Tout ce qui suit est pour lui. « Tout le monde » : toi aussi, sauf pour amener et geler.", "Everything below is for them. “Everyone” includes you, except for bringing and freezing."));
        if (qui < HNH_JOUEURS) {
            const HnhEtat& e = c.etat[qui];
            const bool su = c.frais[qui] && hnh_online::Sain(e);
            const auto pourcent = [](std::uint32_t n) { return std::to_string((std::min(n, 1000u) + 5) / 10) + Dit(" %", "%"); };
            s += Rangee("online.hote.etat", "i", !su ? std::string(Dit("on attend", "waiting")) : !(e.drapeaux & HNH_VIVANT) ? std::string(Dit("à terre", "down")) : Dit("santé ", "health ") + pourcent(e.sante), Joueur(qui),
                        !su ? std::string(Dit("Ses nouvelles arrivent.", "Their news is on the way."))
                            : Dit("Gilet : ", "Armour: ") + pourcent(e.armure) + ". " + (!e.vehicule ? Dit("À pied. ", "On foot. ") : e.siege == -1 ? Dit("Au volant. ", "Driving. ") : Dit("Passager. ", "Passenger. ")) +
                                  (e.drapeaux & HNH_EN_MISSION ? Dit("En mission. ", "In a mission. ") : "") + Dit("Où : ", "Where: ") + Vers(e.pos), "");
        }
        s += Section(Dit("Se retrouver", "Getting together"));
        s += Gros("venir", Dit("Amener", "Bring"), Dit("Amener près de moi", "Bring to me"), Dit("À pied et hors mission. En voiture, il descend d'abord.", "On foot and outside missions. In a car, they get out first."));
        if (qui < HNH_JOUEURS) s += Gros("aller", Dit("Y aller", "Go"), Dit("Aller vers lui", "Go to them"), Dit("Ton personnage seul, à pied.", "Your character only, on foot."));
        s += Section(Dit("Aider", "Helping"));
        s += Gros("soigner", Dit("Soigner", "Heal"), Dit("Santé au maximum", "Full health"),
                  hnh_online::pouvoirs::Neuf() ? Dit("Santé, endurance, et le gilet s'il en porte un. Même en mission.", "Health, stamina, and the vest if they wear one. Even in a mission.")
                                               : Dit("Tout de suite, même en mission.", "At once, even in a mission."));
        s += Gros("gilet", Dit("Donner", "Give"), Dit("Gilet pare-balles", "Body armour"), Dit("Un gilet neuf, porté tout de suite.", "A new vest, put on at once."));
        s += Gros("armes", Dit("Tout donner", "Give all"), Dit("Armes et munitions", "Weapons and ammo"), Dit("Elles restent après la partie, comme celles d'une armurerie.", "They stay after the game, like the ones from a gun shop."),
                  std::string("online.hote.munitions=") + Dit("Munitions", "Ammo only"));
        s += Coche(kCases[0], Dit("Rien ne le blesse, jusqu'à la fin de la partie ou jusqu'à ce que tu décoches.", "Nothing hurts them, until the game ends or you untick it."));
        s += Gros("police", Dit("Plus recherché", "Not wanted"), Dit("La police", "The police"), Dit("Effacer ses étoiles, ou lui en donner.", "Clear their stars, or give some."),
                  std::string("online.hote.police.1=") + Dit("1 étoile", "1 star") + "|online.hote.police.3=" + Dit("3 étoiles", "3 stars") + "|online.hote.police.5=" + Dit("5 étoiles", "5 stars"));
        if (hnh_online::pouvoirs::Neuf())
            s += F::Ligne({"O", std::string(kHote) + std::string(kCalme.mot), "t", "ue", Laisse(qui) ? "1" : "0", "0", "1", "1", "0", "", "", Dit(kCalme.fr, kCalme.en),
                           Dit("Zéro étoile, et les policiers le laissent, jusqu'à la fin de la partie ou jusqu'à ce que tu décoches.", "No stars, and the police leave them alone, until the game ends or you untick it.")});
        s += Section(Dit("Voiture", "Car"));
        const Feature *const cat = f_.t_.Find("spawn.category"), *const mod = f_.t_.Find("spawn.model"), *const nait = f_.t_.Find("spawn.vehicle");
        if (cat && mod && nait && f_.t_.Usable(*nait)) {
            s += Choix("online.hote.categorie", f_.LaListe(*cat).noms, static_cast<std::size_t>(std::max(0, cat->i)), "", Dit("Catégorie", "Category"), Dit("La liste du dessous ne montre que cette sorte de véhicule.", "The list below only shows this kind of vehicle."));
            s += Choix("online.hote.modele", f_.LaListe(*mod).noms, static_cast<std::size_t>(std::max(0, mod->i)), std::string("online.hote.modele=") + Dit("Donner", "Give"), Dit("Donner une voiture", "Give a car"),
                       Dit("Elle apparaît devant lui, s'il est à pied. Vous la partagez dès qu'il monte.", "It appears in front of them, if they are on foot. You share it as soon as they get in."));
        }
        s += Gros("reparer", Dit("Réparer", "Repair"), Dit("Réparer sa voiture", "Repair their car"), Dit("Celle où il est assis.", "The one they are sitting in."));
        s += Gros("sortir", Dit("Descendre", "Get out"), Dit("Sortir de voiture", "Get out of the car"), Dit("La voiture s'arrête, puis il descend par la porte.", "The car stops, then they get out through the door."));
        s += Section(Dit("Effets", "Effects"));
        s += Coche(kCases[1], Dit("Il saute bien plus haut.", "They jump much higher."));
        s += Coche(kCases[2], Dit("Il court deux fois plus vite.", "They run twice as fast."));
        s += Coche(kCases[3], Dit("Il ne bouge plus, à pied. Toi, tu restes libre.", "They cannot move, on foot. You stay free."));
        s += Gros("arreter", Dit("Tout arrêter", "Stop all"), Dit("Arrêter les effets", "Stop the effects"), hnh_online::pouvoirs::Neuf() ? Dit("Invincible, plus de police, super saut, course rapide et gel s'éteignent. Ils s'arrêtent aussi avec la partie.", "Invincible, no more police, super jump, fast run and freeze go off. They also stop with the game.")
                                                                                                                          : Dit("Invincible, super saut, course rapide et gel s'éteignent. Ils s'arrêtent aussi avec la partie.", "Invincible, super jump, fast run and freeze go off. They also stop with the game."));
        return s + LeCiel();
    }

#include "hnh_online_pour.hpp"

    F& f_;
    hnh_online::Partie partie_;
    std::uint32_t dernierRadar_=0;
    S salon_;
    hnh_online::Suivi suivi_;
    PagePerso<F> perso_{f_, [this](bool bien, bool mal, const std::string& s) { Annoncer(mal ? F::Non : bien ? F::Bien : F::Info, s, false); }};
    bool aEuLesMods_=false, dejaDansLeMonde_=false;
    hnh_online::CodeLocal codeLocal_;
    std::uint32_t guideJoueur_ = HNH_JOUEURS;
    bool montree_ = false, ordre_ = false, portes_ = false;
    bool attend_ = false;  // l'hote a disparu, et le joueur a choisi de l'attendre
    std::uint32_t maintenant_ = 0;
    std::uint32_t gesteNonA_ = 0;  // le dernier geste refuse
    std::deque<std::string> avis_;  // a dire a l'ecran, fenetre fermee
    std::uint32_t avisA_ = 0, surA_ = 0, guidePoint_ = 0, nommesA_ = 0;
    std::vector<std::string> accueillis_;  // acceptes « comme membre », pas encore invites dans la campagne
    struct Releve {
        std::uint32_t debut=0, dernier=0, signal=0;
        unsigned conflits=0, doublons=0, corrections=0;
        bool actif=false;
        std::uint32_t freins=0, freinsA=0;
        bool freinsLus=false;
    } releve_;
    std::uint32_t aPart_[HNH_JOUEURS] = {};  // depuis quand cet ami est la avec une version qui ne partage pas la foule ; 0 : non
    bool aPartDit_[HNH_JOUEURS] = {};
    std::uint32_t droitsA_ = 0;  // depuis quand on attend de savoir
    bool droitsVus_ = false, droitsDits_ = false, modsFermes_ = false;
    std::string brouillon_, codeDonne_, sur_, guideDefi_;
    int vite_ = 0;
    Guide guide_ = Guide::Rien;
    std::uint32_t hotePour_ = hnh_online::pouvoirs::kTous;  // « Actions de l'hôte » : pour qui. HNH_JOUEURS : personne, il est parti
    std::vector<std::uint32_t> hoteListe_;                  // ce que la liste « Pour qui » montrait
    std::deque<std::string> dEffets_;                       // mes dernieres phrases d'effet (Depasser)
    std::deque<Demandee> demandees_;                        // ce que l'hote vient de demander, en attente d'une reponse
    // HNH Club. Il dure tant que le jeu tourne : une partie quittee ne vide pas la liste d'amis.
    Club club_;
    std::map<std::uint32_t, Verbe> verbes_;                 // le verbe que montre la rangee de chaque ami, et depuis quand
    std::set<std::string> muets_;                           // ceux dont je ne veux plus lire les messages, par identite
    std::deque<Douce> douces_;
    Depart depart_;
    int places_ = 0;                                        // de ma partie, dites par la bibliotheque ; 0 : pas dites
    int relais_ = -1;                                       // ma partie passe par le relais du Club : 1, oui ; 0, non ; -1, pas encore dit
    std::string accord_;                                    // l'ami pour qui le joueur a bien voulu fermer sa partie, et quand
    std::uint32_t accordA_ = 0;
    std::string reglagesDuClub_, ficheDe_;
    std::uint32_t listeA_ = 0, lueA_ = 0, reponseA_ = 0, connecteA_ = 0, douceA_ = 0, calmeA_ = 0, cameraA_ = 0;
    std::uint32_t fiche_ = HNH_JOUEURS;                     // la carte depliee, et pour qui : la place peut changer de joueur
    bool ficheMots_ = false, vueOuverte_ = false, absents_ = false, liste_ = false, charge_ = false, creer_ = false, visibleDit_ = false;
    bool enLigne_ = false, suivi1_ = false, seance1_ = false, ferme_ = false, fermeLu_ = false;  // lance en ligne ; suivi, en seance a l'image d'avant ; launcher ferme
    bool annonces_ = true, solo_ = true, calme_ = true, cameraVue_ = false;
};

}  // namespace trainer::hnh
