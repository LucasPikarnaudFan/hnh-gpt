// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne, cote menu : la bibliotheque du reseau (hnh_online.dll), chargee seulement quand le joueur ouvre une partie, et le tour de
// chaque image. Sans partie, Tour() est un seul test : le jeu en solo ne paie rien.
// Le noyau n'execute ce menu qu'en mode histoire (core/online_guard.h, games/gta6/gta6_mode.h) : hors de l'histoire, ce tour ne passe plus.
// Rien ici n'ecrit dans la sauvegarde ; mais le jeu enregistre seul ce qui s'est passe (une mort, une voiture detruite, l'heure de l'hote) : on ne
// joue en ligne que sur une copie de sa partie, et la page le dit avant d'ouvrir.
#pragma once
#include "hnh_online_contexte.hpp"
#include "hnh_online_lignes.hpp"
#include "hnh_online_registre.hpp"
#include "trainer.hpp"

// Les trois autres morceaux : pris des qu'ils sont la.
#if __has_include("hnh_online_pantins.hpp")
#include "hnh_online_pantins.hpp"
#include "hnh_online_habits.hpp"
#include "hnh_online_visibilite.hpp"
#define HNH_ONLINE_PANTINS 1
#endif
#if __has_include("hnh_online_vehicules.hpp")
#include "hnh_online_vehicules.hpp"
#define HNH_ONLINE_VEHICULES 1
#include "hnh_online_monde.hpp"
#define HNH_ONLINE_MONDE 1
#endif
#if __has_include("hnh_online_combat.hpp")
#include "hnh_online_combat.hpp"
#define HNH_ONLINE_COMBAT 1
#endif
#include "hnh_online_carte.hpp"
#include "hnh_online_noms.hpp"
#include "hnh_online_pause.hpp"
#include "hnh_online_pouvoirs.hpp"

#include <cmath>
#include <cstdint>
#include <deque>
#include <functional>
#include <string>
#include <utility>

#if defined(_WIN32)
struct HINSTANCE__;
extern "C" {  // celles de Windows, sans tout windows.h dans le menu (comme hnh_meteo.hpp)
__declspec(dllimport) HINSTANCE__* __stdcall LoadLibraryExW(const wchar_t* nom, void* rien, unsigned long comment);
__declspec(dllimport) long long(__stdcall* __stdcall GetProcAddress(HINSTANCE__* m, const char* nom))();
__declspec(dllimport) int __stdcall GetModuleHandleExW(unsigned long comment, const wchar_t* ou, HINSTANCE__** m);
__declspec(dllimport) unsigned long __stdcall GetModuleFileNameW(HINSTANCE__* m, wchar_t* nom, unsigned long place);
__declspec(dllimport) unsigned long __stdcall GetFileAttributesW(const wchar_t* nom);
}
#endif

namespace hnh_online {

static_assert(sizeof(HnhEtat) == 72 && sizeof(HnhVehicule) == 96 && sizeof(HnhEvenement) == 48 && sizeof(HnhMonde) == 72, "la frontiere avec le reseau a change de forme");

// D'ou viennent les fonctions du reseau. Les essais en donnent une fausse.
struct Source {
    std::function<bool()> presente;                 // le fichier est a cote du menu ; ne le charge pas
    std::function<bool()> charger;
    std::function<void*(const char*)> fonction;
};

#if defined(_WIN32)
// « hnh_online.dll », dans le dossier de ce menu, par son chemin entier : jamais un fichier du meme nom venu d'ailleurs.
inline std::wstring CheminDeLaDll() {
    static const char ici = 0;
    HINSTANCE__* m = nullptr;
    wchar_t nom[1024] = {};
    if (!GetModuleHandleExW(4 | 2, reinterpret_cast<const wchar_t*>(&ici), &m)) return {};  // par une adresse, sans la retenir
    const unsigned long n = GetModuleFileNameW(m, nom, 1024);
    if (!n || n >= 1024) return {};
    std::wstring s(nom, n);
    const std::size_t k = s.find_last_of(L"\\/");
    return k == std::wstring::npos ? std::wstring() : s.substr(0, k + 1) + L"hnh_online.dll";
}
inline Source LaVraie() {
    struct Etat { HINSTANCE__* m = nullptr; };
    static Etat e;
    Source s;
    s.presente = [] { const std::wstring c = CheminDeLaDll(); return !c.empty() && GetFileAttributesW(c.c_str()) != 0xFFFFFFFFul; };
    s.charger = [] {
        if (e.m) return true;
        const std::wstring c = CheminDeLaDll();
        if (c.empty() || GetFileAttributesW(c.c_str()) == 0xFFFFFFFFul) return false;
        e.m = LoadLibraryExW(c.c_str(), nullptr, 0x100 | 0x800);  // ses voisines : son dossier, puis celui de Windows, et c'est tout
        return e.m != nullptr;  // jamais dechargee : le reseau a ses propres fils
    };
    s.fonction = [](const char* nom) -> void* { return e.m ? reinterpret_cast<void*>(GetProcAddress(e.m, nom)) : nullptr; };
    return s;
}
#else
inline Source LaVraie() { return {[] { return false; }, [] { return false; }, [](const char*) -> void* { return nullptr; }}; }
#endif

inline bool Fini(const float* v, int n, float borne) {
    for (int k = 0; k < n; ++k)
        if (!std::isfinite(v[k]) || std::fabs(v[k]) > borne) return false;
    return true;
}
// Le reseau a deja verifie ; le jeu verifie encore. Une position fausse ferait tomber un personnage hors du monde.
inline bool Sain(const HnhEtat& e) {
    return Fini(e.pos, 3, 100000.0f) && Fini(e.vitesse, 3, 1000.0f) && Fini(&e.cap, 1, 100000.0f) && Fini(e.vise, 3, 1000000.0f) && e.sante <= 1000 && e.armure <= 1000 &&
           e.vehicule <= HNH_VEHICULES && e.siege >= -1 && e.siege <= 15;
}
inline bool Sain(const HnhEvenement& e) { return e.de < HNH_JOUEURS && (e.vers < HNH_JOUEURS || e.vers == 0xFFFFFFFFu) && Fini(e.pos, 3, 1000000.0f) && Fini(&e.force, 1, 1000000.0f); }

// En milliemes de periode. Garder la fraction entre les images empeche de descendre a 20 Hz a 40 i/s.
// Une seule lecture du joueur par image. Au retour d'une pause, on abandonne tout le retard accumule.
struct CadenceEtat {
    std::uint32_t derniere = 0, fraction = 0;
    bool commencee = false;
    bool Echeance(std::uint32_t maintenant) {
        const auto dt = maintenant - derniere;  // horloge de jeu 32 bits, retour a zero compris
        derniere = maintenant;
        if (!commencee || dt >= 67) {
            commencee = true;
            fraction = 29;  // quantification a la milliseconde : 33,33,34 ms donnent trois envois
            return true;
        }
        fraction += dt * 30u;
        if (fraction < 1000u) return false;
        fraction = fraction >= 2000u ? 29u : fraction - 1000u;
        return true;
    }
};

class Partie {
public:
    enum class Panne { Rien, Absente, Refusee, Version, Fonction, Ancienne };
    enum class Nouvelle { Arrive, Part, Perdue, Finie };
    static constexpr std::uint32_t kDemarrage = 5000;    // le reseau n'a pas bouge apres ce temps : il n'a pas demarre
    static constexpr std::uint32_t kAutreMonde = 5000;   // plus de personnage pendant ce temps : une autre partie s'est chargee
    static constexpr int kParImage = 64;                 // evenements par image, au plus
    static constexpr std::uint32_t kTrou = 1000;         // le menu n'a pas ete appele pendant ce temps : un chargement, une pause
    static constexpr std::size_t kFile = 8192;           // evenements que la bibliotheque garde au plus

    void Brancher(Source s) { source_ = std::move(s); prete_ = false; }  // les essais
    std::function<void(Nouvelle, std::uint32_t)> dire;                   // la page le montre
    std::function<bool(const shvi_entity_ref&)> mission;                 // la page le sait : une mission tient-elle mon personnage ? Une fois par seconde
    void Clavier(bool (*enfoncee)(int)) { c_.enfoncee = enfoncee; }      // nul : une touche ne s'adresse pas au jeu en ce moment

    bool Active() const { return c_.api != nullptr; }
    const Contexte& Ici() const { return c_; }
    const HnhEtat& Moi() const { return moi_; }  // mon dernier etat envoye : ou je suis, ou je regarde
    std::uint32_t Phase() const { return Active() ? phase_ : static_cast<std::uint32_t>(HNH_COUPE); }
    bool Dedans() const { return phase_ == HNH_HOTE || phase_ == HNH_DEDANS; }
    // Ne jamais réutiliser le rôle de l'image précédente pour une action privilégiée.
    bool HoteCourant() const {
        return Active() && phase_==HNH_HOTE && c_.ma_place==0 && api_.phase()==HNH_HOTE && api_.place()==0;
    }
    bool EnMission() const { return (moi_.drapeaux & HNH_EN_MISSION) != 0; }
    Panne LaPanne() const { return panne_; }
    const std::string& Manque() const { return manque_; }
    bool Installee() { return prete_ || LaSource().presente(); }

    bool Heberger(std::uint32_t t) { return Ouvrir(t, false, [this] { return api_.heberger(); }); }
    bool Rejoindre(const std::string& code, std::uint32_t t) { return Ouvrir(t, false, [&] { return api_.rejoindre(code.c_str()); }); }
    // La partie preparee dans le launcher : la bibliotheque lit elle-meme son ordre, une seule fois. Une ancienne ne sait pas le faire.
    bool Suivre(std::uint32_t t) {
        if (!Preparer()) return false;
        if (!mots_.ouvrir) return panne_ = Panne::Ancienne, false;
        return Ouvrir(t, true, [this] { return mots_.ouvrir(nullptr); });
    }
    // Avec une seance : tout ce qui n'est pas mouvement passe par des lignes (hnh_online_lignes.hpp). Une ancienne bibliotheque ne parle pas ; et une
    // partie ouverte par un code copie n'a pas de seance : la bibliotheque refuse alors toute demande, seul le launcher lui dit qui joue et avec quoi.
    bool Parle() const { return Active() && seance_ && mots_.Parle(); }
    bool SansSeance() const { return Active() && !seance_ && mots_.Parle(); }
    bool LigneSuivante(lignes::Ligne& l) { return Active() && lecteur_.Suivante(mots_, l); }
    // 0 : partie ; negatif : non (hnh_online_api.h). Une demande mal ecrite est vide, et ne part pas.
    std::int32_t Demander(const std::string& ligne) { return !Parle() ? -1 : ligne.empty() ? -2 : mots_.demander(ligne.c_str()); }
    // Le HNH Club (qui est connecte, qui invite) vit aussi hors d'une partie. `ClubPret` charge la bibliotheque : seulement si le joueur l'a demande.
    bool ClubPret() { return Preparer() && mots_.Parle(); }
    bool ClubParle() const { return prete_ && mots_.Parle(); }
    std::int32_t DemanderAuClub(const std::string& ligne) { return !ClubParle() ? -1 : ligne.empty() ? -2 : mots_.demander(ligne.c_str()); }
    bool LigneDuClub(lignes::Ligne& l) { return ClubParle() && lecteur_.Suivante(mots_, l); }
#if __has_include("hnh_online_gestes.hpp")
    // Un geste choisi dans le menu. Faux : pas maintenant (en voiture, en l'air, a terre, en mission).
    bool Geste(std::uint32_t n) { return Active() && gestes::Choisir(c_, n); }
#endif
    void Quitter() {
        if (!Active()) return;
        Retirer();
        api_.quitter();
        Fermer();
    }
    // La regle de la partie, dite par la bibliotheque a l'ouverture et a l'entree : chacun la suit, sans attendre la case de l'hote.
    void Regle(bool blessures) {
#ifdef HNH_ONLINE_COMBAT
        if (Active()) combat::regle_des_blessures(blessures);
#endif
        (void)blessures;
    }
    // Les joueurs en mode passif, un bit par place (hnh_online_suivi.hpp) : « combat » en tient compte des cette image.
    void Passifs(std::uint32_t places) { c_.passifs = places; }
    // Le pseudo d'un joueur, pour ce qui se dessine hors de la page. Il vient d'un autre PC : range propre, et vide des qu'on ne le connait plus.
    void Nommer(std::uint32_t place, const std::string& pseudo) { if (place < HNH_JOUEURS) noms::Ranger(c_.nom[place], pseudo); }

    std::string Code() const { return Texte([this](char* b, std::uint32_t n) { return api_.code(b, n); }); }
    std::string Statut(bool anglais) const { return Texte([&](char* b, std::uint32_t n) { return api_.statut(b, n, anglais ? 1 : 0); }); }
    // Le reseau n'a pas voulu ouvrir : sa raison, dans ses mots. Vide : il n'en a pas donne.
    std::string Raison(bool anglais) const { return refuse_ ? Lu([&](char* b, std::uint32_t n) { return api_.statut(b, n, anglais ? 1 : 0); }) : std::string(); }
    // Pourquoi la derniere partie est tombee, dans les mots du reseau. Vide : il ne l'a pas dit.
    const std::string& Fin(bool anglais) const { return fin_[anglais ? 1 : 0]; }
    std::uint32_t AgeReseau(std::uint32_t j) const {return Active() && age_ ? age_(j) : 0xffffffffu;}
    // Le rythme choisi pour chaque joueur, et le frein du relais. Tout à un : cette bibliothèque ne sait pas le dire.
    std::uint32_t Freins() const {return Active() && freins_ ? freins_() : 0xffffffffu;}
    std::uint32_t Delai(std::uint32_t place) const { return Active() ? api_.ping_ms(place) : 0; }
    // La fonction que ce jeu n'a pas, et sans laquelle les autres joueurs, ou les voitures, ne se montrent pas. Nul : rien ne manque.
    static const char* SansPersonnages() {
#ifdef HNH_ONLINE_PANTINS
        return pantins::Manque();
#else
        return nullptr;
#endif
    }
    static const char* SansVoitures() {
#ifdef HNH_ONLINE_VEHICULES
        return vehicules::Manque();
#else
        return nullptr;
#endif
    }

    // « Les joueurs peuvent se blesser » : celle de l'hote vaut pour tous, un invite la voit.
    bool Blessures() const {
#ifdef HNH_ONLINE_COMBAT
        return combat::blessures_permises(c_);
#else
        return false;
#endif
    }
    void Blessures(bool oui) {
#ifdef HNH_ONLINE_COMBAT
        if (Active()) combat::permettre_blessures(c_, oui);
#endif
        (void)oui;
    }

    // Les corps des amis d'abord, et rien d'autre (hnh_online_veilleur.hpp).
    void RetirerLesCorps(std::uint32_t t) {
#ifdef HNH_ONLINE_PANTINS
        c_.temps_ms = t;
        pantins::tout_retirer(c_);
#endif
        aFinir_ = true;
    }
    // La partie est finie, mais une voiture ou un personnage demandes juste avant peuvent encore arriver : ils sont retires. Puis plus rien.
    bool AFinir() const { return aFinir_; }
    void Finir(std::uint32_t t) {
        bool reste = false;
#ifdef HNH_ONLINE_PANTINS
        reste = pantins::finir(t) || reste;
#endif
#ifdef HNH_ONLINE_VEHICULES
        reste = vehicules::finir(t) || reste;
#endif
#ifdef HNH_ONLINE_MONDE
        reste = monde::finir(t) || reste;
#endif
        reste = registre::Reste() || reste;  // 1.16.1 : tant que le jeu dit qu'un de nos corps existe encore
        reste = carte::finir(t) || reste;  // les points qui attendent le script de l'histoire
        aFinir_ = reste;
    }

    // A chaque image, sur le fil du jeu. `ped` : mon personnage, vide pendant un chargement.
    void Tour(const shvi_entity_ref& ped, std::uint32_t t) {
        if (!Active()) return;
        const bool trou = t - appele_ >= kTrou;
        appele_ = t;
        phase_ = api_.phase();
        if (phase_ == HNH_PERDU || (phase_ == HNH_COUPE && t - ouverte_ >= kDemarrage)) return Tomber(phase_ == HNH_PERDU ? Nouvelle::Perdue : Nouvelle::Finie);
        if (!Dedans()) {  // la liaison est coupee, elle reviendra peut-etre : en attendant, des personnages figes n'ont rien a faire la
            if (dedans_) {
                if (ped.lo || ped.hi) c_.moi = ped;
                c_.temps_ms = t;
                c_.presents = 0;  // plus personne a qui le dire
                Retirer();
            } else if (aFinir_) Finir(t);
            dedans_ = false;
            return;
        }
        const std::uint32_t place = std::min<std::uint32_t>(api_.place(), HNH_JOUEURS - 1);
        if (std::exchange(dedans_, true) && place != c_.ma_place) {  // on m'a passe la main sans que je sorte : chacun a change de numero
            if (ped.lo || ped.hi) c_.moi = ped;
            c_.temps_ms = t;
            c_.presents = 0;
            gardes_.clear();
            Retirer();
        }
        c_.ma_place = place;
        if (trou || (!ped.lo && !ped.hi)) Garder();
        if (!ped.lo && !ped.hi) {
            if (!sansMoi_) sansMoi_ = t ? t : 1;
            c_.moi = {};
            return;
        }
        if (sansMoi_ && t - sansMoi_ >= kAutreMonde) Retirer(false);  // ce qu'on avait pose etait dans l'autre monde
        sansMoi_ = 0;
        c_.moi = ped;
        c_.temps_ms = t;
        c_.presents = api_.presents() & ((1u << HNH_JOUEURS) - 1);
        c_.maitres = api_.maitres ? api_.maitres() : 0xFFFFu;
        noms::Avant(c_);
        const bool fige = pause_.Tour(c_, t);  // le menu Echap et la carte du jeu : avant tout ordre au jeu

        if (cadence_.Echeance(t)) {
            HnhEtat e = LireMoi(ped);
            if (mission && (!missionA_ || t - missionA_ >= 1000)) {
                missionA_ = t ? t : 1;
                enMission_ = mission(ped);
            }
            if (enMission_) e.drapeaux |= HNH_EN_MISSION;
            pause_.Dire(e);
            if (Sain(e)) {
                e.temps_ms = t;
                moi_ = e;
                api_.envoyer_etat(&e);
            }
        }
        for (std::uint32_t p = 0; p < HNH_JOUEURS; ++p) {
            HnhEtat e{};
            c_.frais[p] = p != c_.ma_place && (c_.presents >> p & 1u) && api_.lire_etat(p, &e) > 0 && Sain(e);
            if (c_.frais[p]) c_.etat[p] = e;
        }
        // Exposer aussi les protections locales avant de traiter les coups.
        // La place locale n'est jamais marquée comme réplique fraîche.
        c_.etat[c_.ma_place]=moi_;
        if (fige) return Garder();  // un ordre donne a un monde arrete attend avec tous les autres, et ils partiraient d'un coup a la reprise
        HnhEvenement e{};
        for (int n = 0; n < kParImage && Suivant(e); ++n) {
            if (!Sain(e)) continue;
            if (e.sorte == HNH_EV_ARRIVEE && e.de == c_.ma_place) {  // moi : j'entre, ou je reviens d'une longue coupure. Mes copies ne valent plus rien
                Retirer();
                continue;
            }
            Distribuer(e);
            if (dire && e.de != c_.ma_place && (e.sorte == HNH_EV_ARRIVEE || e.sorte == HNH_EV_DEPART)) dire(e.sorte == HNH_EV_ARRIVEE ? Nouvelle::Arrive : Nouvelle::Part, e.de);
        }
        // Les coups d'abord : un personnage tue ici se mesure et se releve avant que « pantins » ne le remplace par un corps neuf. Les
        // vehicules a la fin : ils asseyent les personnages de cette image.
#ifdef HNH_ONLINE_COMBAT
        { const Pendant ici(Morceau::kCombat, t); combat::tour(c_); }
#endif
#ifdef HNH_ONLINE_PANTINS
        { const Pendant ici(Morceau::kPantins, t); pantins::tour(c_); }
        { const Pendant ici(Morceau::kTenues, t); studio_.Tour(c_,moi_); }
        { const Pendant ici(Morceau::kPantins, t); visibilite_.Tour(c_,studio_.Habillage(),age_); }
#endif
#ifdef HNH_ONLINE_VEHICULES
        { const Pendant ici(Morceau::kVehicules, t); vehicules::tour(c_); }
#endif
        // La foule apres les vehicules : une voiture qu'un joueur vient de prendre n'est plus a elle.
#ifdef HNH_ONLINE_MONDE
        { const Pendant ici(Morceau::kMonde, t); monde::tour(c_); }
#endif
        { const Pendant ici(Morceau::kPouvoirs, t); pouvoirs::tour(c_); }
        { const Pendant ici(Morceau::kCarte, t); carte::Tenir(c_, t); }  // apres « pantins » : proche ou loin, dans la meme image
        { const Pendant ici(Morceau::kNoms, t); noms::tour(c_); }
    }

private:
    Source& LaSource() {
        if (!source_.charger) source_ = LaVraie();
        return source_;
    }
    template <class T>
    bool Prendre(T& ou, const char* nom) {
        if (!SiElleLa(ou, nom) && manque_.empty()) manque_ = nom;
        return ou != nullptr;
    }
    template <class T>
    bool SiElleLa(T& ou, const char* nom) { return (ou = reinterpret_cast<T>(source_.fonction(nom))) != nullptr; }
    // Toutes les fonctions, et la bonne version ; sinon rien du tout.
    bool Preparer() {
        panne_ = Panne::Rien;
        if (prete_) return true;
        manque_.clear();
        api_ = Api{};
        if (!LaSource().presente()) return panne_ = Panne::Absente, false;
        if (!source_.charger()) return panne_ = Panne::Refusee, false;
        if (Prendre(api_.version, "hnh_online_version") && api_.version() != HNH_ONLINE_VERSION) return panne_ = Panne::Version, false;
        Prendre(api_.heberger, "hnh_online_heberger");
        Prendre(api_.code, "hnh_online_code");
        Prendre(api_.rejoindre, "hnh_online_rejoindre");
        Prendre(api_.quitter, "hnh_online_quitter");
        Prendre(api_.phase, "hnh_online_phase");
        Prendre(api_.place, "hnh_online_place");
        Prendre(api_.presents, "hnh_online_presents");
        Prendre(api_.ping_ms, "hnh_online_ping_ms");
        Prendre(api_.envoyer_etat, "hnh_online_envoyer_etat");
        Prendre(api_.envoyer_vehicule, "hnh_online_envoyer_vehicule");
        Prendre(api_.envoyer_evenement, "hnh_online_envoyer_evenement");
        Prendre(api_.lire_etat, "hnh_online_lire_etat");
        Prendre(api_.lire_vehicules, "hnh_online_lire_vehicules");
        Prendre(api_.evenement, "hnh_online_evenement");
        Prendre(api_.statut, "hnh_online_statut");
        if (!manque_.empty()) return panne_ = Panne::Fonction, false;
        mots_ = {};  // celles-la peuvent manquer : le reste marche sans elles
        SiElleLa(age_, "hnh_online_age_etat_ms");
        SiElleLa(freins_, "hnh_online_freins");
        if (!SiElleLa(api_.maitres, "hnh_online_maitres") || !SiElleLa(api_.envoyer_monde, "hnh_online_envoyer_monde") || !SiElleLa(api_.lire_monde, "hnh_online_lire_monde"))
            api_.maitres = nullptr, api_.envoyer_monde = nullptr, api_.lire_monde = nullptr;  // les trois, ou aucune
        SiElleLa(mots_.ouvrir, "hnh_online_ouvrir");
        SiElleLa(mots_.demander, "hnh_online_demander");
        SiElleLa(mots_.ligne, "hnh_online_ligne");
        return prete_ = true;
    }
    template <class F>
    bool Ouvrir(std::uint32_t t, bool seance, F&& partir) {
        if (Active()) Quitter();
        refuse_ = false;
        if (!Preparer()) return false;
        if (partir() < 0) return refuse_ = true, false;
        c_ = Contexte{};
        c_.api = &api_;
        seance_ = seance;
        moi_ = HnhEtat{};
        ouverte_ = appele_ = t;
        cadence_ = {};
        sansMoi_ = missionA_ = 0;
        enMission_ = dedans_ = false;
        phase_ = api_.phase();
        return true;
    }
    // Pendant un chargement, les messages s'empilent. Les tirs et les coups d'alors ne valent plus rien : au retour, ils blesseraient encore. Une
    // demande de siege non plus : qui en veut encore un le redemande. Le reste (sieges accordes, arrivees, departs) attend mon personnage, dans l'ordre.
    void Garder() {
        HnhEvenement e{};
        for (std::size_t n = 0; n < kFile && api_.evenement(&e) == 1; ++n) {
            if (e.sorte == HNH_EV_TIR || e.sorte == HNH_EV_COUP || e.sorte == HNH_EV_DEGATS || (e.sorte == HNH_EV_MONTER && !(e.b >> 24 & 1u))) continue;
            if (gardes_.size() >= kFile) gardes_.pop_front();
            gardes_.push_back(e);
        }
    }
    bool Suivant(HnhEvenement& e) {
        if (gardes_.empty()) return api_.evenement(&e) == 1;
        e = gardes_.front();
        gardes_.pop_front();
        return true;
    }
    void Fermer() {
        gardes_.clear();
        c_ = Contexte{};
        moi_ = HnhEtat{};
        phase_ = HNH_COUPE;
    }
    void Tomber(Nouvelle n) {
        for (const bool anglais : {false, true}) fin_[anglais ? 1 : 0] = Statut(anglais);  // avant de quitter : apres, le reseau ne dit plus que « coupe »
        Retirer();
        api_.quitter();
        Fermer();
        if (dire) dire(n, 0);
    }
    // Rien ne reste dans le monde : les coups d'abord, puis les vehicules, puis les personnages qui y etaient assis.
    // `sorti` : je ne suis plus dans cette partie, ou plus au meme titre. Un chargement, lui, ne met pas fin a ce que l'hote a allume chez quelqu'un.
    void Retirer(bool sorti = true) {
        pause_.Rendre(c_.temps_ms);
#ifdef HNH_ONLINE_COMBAT
        combat::tout_retirer(c_);
#endif
        carte::Retirer();  // avant les personnages qui portent les points
        noms::tout_retirer(c_);
        if (sorti) pouvoirs::tout_retirer(c_);
#ifdef HNH_ONLINE_MONDE
        monde::tout_retirer(c_);
#endif
#ifdef HNH_ONLINE_VEHICULES
        vehicules::tout_retirer(c_);
#endif
#ifdef HNH_ONLINE_PANTINS
        visibilite_={};
        studio_.Oublier();
        pantins::tout_retirer(c_);
#endif
        for (auto& p : c_.pantin) p = {};
        for (auto& v : c_.vehicule) v = {};
        for (bool& f : c_.frais) f = false;
        for (auto& a : c_.assis) a = 0;
        aFinir_ = true;
    }
    void Distribuer(const HnhEvenement& e) {
#ifdef HNH_ONLINE_PANTINS
        studio_.Recevoir(c_,e);
        pantins::evenement(c_, e);
#endif
#ifdef HNH_ONLINE_VEHICULES
        vehicules::evenement(c_, e);
#endif
#ifdef HNH_ONLINE_MONDE
        monde::evenement(c_, e);
#endif
        pouvoirs::evenement(c_, e);
        noms::evenement(c_, e);
#ifdef HNH_ONLINE_COMBAT
        combat::evenement(c_, e);
#endif
        (void)e;
    }
    // Mon etat. Sans le morceau « pantins » : ou je suis, et qui je suis, rien de plus.
    HnhEtat LireMoi(const shvi_entity_ref& ped) {
#ifdef HNH_ONLINE_PANTINS
        (void)ped;
        return pantins::lire_moi(c_);
#else
        namespace A = shvi::nativedb::all;
        HnhEtat e{};
        const auto p = A::GET_ENTITY_COORDS(ped, true);
        e.pos[0] = p.x;
        e.pos[1] = p.y;
        e.pos[2] = p.z;
        e.cap = A::GET_ENTITY_HEADING(ped) * trainer::kRadToDeg;
        e.modele = trainer::ModelOf(ped);
        e.drapeaux = HNH_VIVANT;
        e.sante = 1000;
        e.siege = -1;
        return e;
#endif
    }
    template <class F>
    std::string Texte(F&& lire) const { return Active() ? Lu(lire) : std::string(); }
    template <class F>
    static std::string Lu(F&& lire) {
        char b[HNH_CODE_MAX] = {};
        const std::int32_t n = lire(b, static_cast<std::uint32_t>(sizeof(b)));
        if (n <= 0) return {};
        b[sizeof(b) - 1] = 0;
        return std::string(b);
    }

    Source source_;
    Api api_;
    decltype(&::hnh_online_age_etat_ms) age_=nullptr;
    decltype(&::hnh_online_freins) freins_=nullptr;
    lignes::Fonctions mots_;
    lignes::Lecteur lecteur_;
    Contexte c_;
    HnhEtat moi_{};
    bool prete_ = false, seance_ = false, refuse_ = false, aFinir_ = false, enMission_ = false, dedans_ = false;
    Panne panne_ = Panne::Rien;
    std::string manque_, fin_[2];
    CadenceEtat cadence_;
    pause::Garde pause_;
    std::uint32_t phase_ = HNH_COUPE, ouverte_ = 0, appele_ = 0, sansMoi_ = 0, missionA_ = 0;
    std::deque<HnhEvenement> gardes_;
#ifdef HNH_ONLINE_PANTINS
    style::Studio studio_;
    visibilite::Suivi visibilite_;
#endif
};

}  // namespace hnh_online
