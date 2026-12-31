// SPDX-License-Identifier: GPL-3.0-or-later
// HNH 1.16.1 : dans une partie a plusieurs, le menu Echap et la carte n'arretent plus le monde. Essaye sans le jeu (tests\hnh_tests.cpp).
//
// Dans le jeu (programme 1794606036), le temps s'arrete tant qu'une « poignee de pause » est prise : 0x22269B0 en donne une, 0x59A31D0 la rend, et le
// minuteur (0x22264D0) les recompte a chaque image. Deux endroits seulement en prennent une pour un ecran :
//   * le menu Echap : 0x2356A40, a son ouverture et au retour d'un sous-ecran ; 0x2356E50 la rend en fermant, si elle a ete prise ;
//   * tout autre ecran qui porte le drapeau 4 : 0x5EA9A80 ; 0x22FD570 la rend en fermant, si elle a ete prise. Le jeu a deja la, pour son propre mode en
//     ligne, une regle « ne pas mettre en pause » : c'est le meme endroit.
// Avec la permission du menu (une partie en ligne, au moins un ami), ces deux-la ne prennent rien, et retiennent que l'ecran est ouvert. Si l'ecran etait deja
// ouvert quand l'ami arrive, sa poignee est rendue par la fonction du jeu, celle qu'il appelle en se fermant. Nous n'ecrivons rien nous-memes dans le jeu. La sauvegarde, le chargement, le mode photo et les pauses des scripts restent celles du jeu.
#pragma once
#include "games/gta6/hnh_objets.h"

#include <atomic>
#include <cstdint>
#include <mutex>

namespace shvi::gta6::pause {

using objets::Site;
inline constexpr std::uint32_t kPrendreEchap = 0x2356A40, kFermerEchap = 0x2356E50, kPrendreEcran = 0x5EA9A80, kFermerEcran = 0x22FD570;
inline constexpr std::uint32_t kRendre = 0x59A31D0, kCaseEchap = 0xB8, kCaseEcran = 0x20;  // rend la poignee rangee dans une case, et la vide ; la case de chacun
inline constexpr std::uint32_t kPauseCode = 0x7446278, kPauseScript = 0xABBE2E0, kPauseJoueur = 0xABBE2E1;  // un octet chacun ; seulement lus
inline constexpr std::int32_t kAutreJeu = -1;  // HNH_SANS_PAUSE : la garde n'est pas posee (hors ligne, ou un jeu d'une autre version)

// Les octets attendus : les quatre fonctions, leur seul appelant, et les trois octets de pause que lit le menu Echap avant de prendre la sienne.
inline constexpr Site kSites[] = {
    {0x2356967, 42, {0x80, 0x3D, 0x72, 0x79, 0x86, 0x08, 0x00, 0x75, 0x21, 0xE8, 0x2B, 0x4D, 0xC2, 0x02, 0x84, 0xC0, 0x75, 0x18, 0x80, 0x3D, 0x61,
                     0x79, 0x86, 0x08, 0x00, 0x75, 0x0F, 0x48, 0x89, 0xF1, 0xC6, 0x86, 0xCC, 0x00, 0x00, 0x00, 0x01, 0xE8, 0xAF, 0x00, 0x00, 0x00}},
    {0x4F7B6A0, 11, {0x80, 0x3D, 0xD1, 0xAB, 0x4C, 0x02, 0x00, 0x0F, 0x95, 0xC0, 0xC3}},
    {kPrendreEchap, 38, {0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x83, 0xB9, 0xB8, 0x00, 0x00, 0x00, 0x00, 0x75, 0x11, 0x48, 0x89, 0xCE, 0xB1,
                         0x01, 0xE8, 0x57, 0xFF, 0xEC, 0xFF, 0x48, 0x89, 0x86, 0xB8, 0x00, 0x00, 0x00, 0x48, 0x83, 0xC4, 0x20, 0x5E, 0xC3}},
    {0x2356440, 34, {0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCE, 0xE8, 0x23, 0x8B, 0xFA, 0xFF, 0x48, 0x89, 0xF1, 0xE8,
                     0x5B, 0x06, 0x00, 0x00, 0x48, 0x89, 0xF1, 0x48, 0x83, 0xC4, 0x20, 0x5E, 0xE9, 0xEE, 0x09, 0x00, 0x00}},
    {kFermerEchap, 20, {0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x8D, 0xB9, 0x80, 0x00, 0x00, 0x00, 0x48, 0x89, 0xCE, 0x31, 0xD2, 0x48, 0x89}},
    {0x2356EFB, 24, {0x48, 0x83, 0xBE, 0xB8, 0x00, 0x00, 0x00, 0x00, 0x74, 0x8E, 0x48, 0x8D, 0x8E, 0xB8, 0x00, 0x00, 0x00, 0xE8, 0xBF, 0xC2, 0x64, 0x03, 0xEB, 0x80}},
    {0x22FE404, 12, {0x48, 0x89, 0xF1, 0x89, 0xC3, 0xE8, 0x72, 0xB6, 0xBA, 0x03, 0x8B, 0x2F}},
    {kPrendreEcran, 52, {0x56, 0x48, 0x83, 0xEC, 0x20, 0xF6, 0x41, 0x1D, 0x04, 0x75, 0x06, 0x48, 0x83, 0xC4, 0x20, 0x5E, 0xC3, 0x48,
                         0x8B, 0x05, 0x00, 0x0B, 0x65, 0x01, 0x48, 0x89, 0xCE, 0x48, 0x8B, 0x10, 0x48, 0x89, 0xC1, 0xFF, 0x52, 0x08,
                         0x84, 0xC0, 0x75, 0xE3, 0x48, 0x8B, 0x46, 0x08, 0x48, 0x89, 0xF1, 0x48, 0x83, 0x78, 0x20, 0x00}},
    {0x5EA9AB4, 22, {0x75, 0xD5, 0x48, 0x89, 0xCE, 0xB1, 0x01, 0xE8, 0xF0, 0xCE, 0x37, 0xFC, 0x48, 0x8B, 0x4E, 0x08, 0x48, 0x89, 0x41, 0x20, 0xEB, 0xC1}},
    {0x22FD450, 43, {0x56, 0x57, 0x48, 0x83, 0xEC, 0x38, 0x48, 0x89, 0xCE, 0xE8, 0x92, 0xC5, 0xBA, 0x03, 0x44, 0x8A, 0x46, 0x23, 0x48, 0x89, 0xC1, 0x48,
                     0x89, 0xF2, 0xE8, 0x83, 0x00, 0x00, 0x00, 0xC6, 0x46, 0x23, 0x00, 0x48, 0x8B, 0x4E, 0x08, 0xE8, 0xF6, 0x00, 0x00, 0x00, 0x48}},
    {kFermerEcran, 17, {0x48, 0x83, 0x79, 0x20, 0x00, 0x75, 0x01, 0xC3, 0x48, 0x83, 0xC1, 0x20, 0xE9, 0x4F, 0x5C, 0x6A, 0x03}},
    {kRendre, 52, {0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x8D, 0x3D, 0xA3, 0x30, 0xAA, 0x01, 0x48, 0x89, 0xCE, 0x48, 0x89, 0xF9, 0xE8, 0x58, 0x19, 0x66, 0xFA, 0x48, 0x8B,
                   0x0E, 0xE8, 0x20, 0x00, 0x00, 0x00, 0x48, 0xC7, 0x06, 0x00, 0x00, 0x00, 0x00, 0x48, 0x89, 0xF9, 0x48, 0x83, 0xC4, 0x28, 0x5F, 0x5E, 0xE9, 0xAB, 0xA8, 0x3F}},
    {0x59A3210, 50, {0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x85, 0xC9, 0x74, 0x3E, 0x49, 0x89, 0xC8, 0x31, 0xD2, 0x48, 0x8D, 0x0D, 0x7A, 0x30, 0xAA, 0x01, 0x4C, 0x89, 0xC0,
                     0x48, 0x2B, 0x05, 0x80, 0x30, 0xAA, 0x01, 0x48, 0xF7, 0x35, 0x91, 0x30, 0xAA, 0x01, 0x4C, 0x89, 0xC2, 0x48, 0x89, 0xC6, 0xE8, 0x3E, 0x29, 0x50, 0xFF}},
};
inline bool Reconnu(std::uintptr_t base, std::size_t size, std::uint32_t* bad) {
    return base && size > kPauseJoueur && objets::detail::Pareil(kSites, base, size, bad);
}

// La reserve ou le jeu range ces poignees : son debut, ses places, la taille d'une place, et un bit par place prise.
inline constexpr std::uint32_t kReserve = 0x74462B0, kPlaces = 0x74462B8, kTaille = 0x74462C8, kPrises = 0x74462E0;
// L'heure ou le jeu a fait cette poignee (+8, ecrite en 0x2226A38), ou 0 si elle n'est plus prise. En chargeant une partie, il les reprend toutes sans fermer
// ses ecrans (0x2226430) : la case de l'ecran ouvert a ce moment-la n'existe peut-etre plus, et la meme place peut deja servir a une autre.
inline std::uint64_t Heure(std::uintptr_t base, std::uint64_t poignee) {
    const auto lu = [base](std::uint32_t rva) { return *reinterpret_cast<const volatile std::uint64_t*>(base + rva); };
    const std::uint64_t debut = lu(kReserve), taille = lu(kTaille), prises = lu(kPrises), n = taille ? (poignee - debut) / taille : 0;
    if (!debut || !prises || taille < 16 || poignee < debut || (poignee - debut) % taille || n >= lu(kPlaces)) return 0;
    return reinterpret_cast<const volatile std::uint32_t*>(prises)[n / 32] >> (n % 32) & 1 ? *reinterpret_cast<const volatile std::uint64_t*>(poignee + 8) : 0;
}

// Le menu ecrit la permission depuis le fil des scripts ; les ecrans s'ouvrent et se ferment sur le fil du jeu. `t` : microsecondes.
class Garde {
public:
    static constexpr std::uint64_t kValideUs = 3000000;  // sans nouvelles du menu (chargement, fin de partie), tout s'oublie : le jeu est comme avant
    static constexpr int kEcrans = 4;
    std::uint64_t (*heure)(std::uint64_t poignee) = nullptr;  // Heure, dans le jeu ; posee avant les detours

    // 0 : le jeu est comme seul ; 1 : le menu Echap ; 2 : aussi les autres ecrans, et les ralentis. Rend le nombre de pauses evitees.
    std::int32_t Permettre(std::int32_t niveau, std::uint64_t t) {
        if (!Frais(t)) Oublier();
        niveau_.store(niveau < 0 ? 0 : niveau > 2 ? 2 : niveau, std::memory_order_relaxed);
        vu_.store(t ? t : 1, std::memory_order_release);
        return evitees_.load(std::memory_order_relaxed);
    }
    // Vrai : cet ecran ne met pas le jeu en pause.
    bool OuvrirEchap(std::uint64_t t) {
        if (Niveau(t) < 1) return false;
        echap_.store(true, std::memory_order_relaxed);
        evitees_.fetch_add(1, std::memory_order_relaxed);
        return true;
    }
    void FermerEchap() {
        Lacher([](const Prise& p) { return p.echap; });  // d'abord : ensuite, plus personne ne peut le redire ouvert
        echap_.store(false, std::memory_order_relaxed);
    }
    bool OuvrirEcran(std::uintptr_t ecran, std::uint64_t t) {
        if (Niveau(t) < 2 || !ecran) return false;
        int libre = -1;
        for (int k = kEcrans - 1; k >= 0; --k) {
            const std::uintptr_t la = ecrans_[k].load(std::memory_order_relaxed);
            if (la == ecran) return true;
            if (!la) libre = k;
        }
        if (libre >= 0) ecrans_[libre].store(ecran, std::memory_order_relaxed);
        evitees_.fetch_add(1, std::memory_order_relaxed);
        return true;
    }
    void FermerEcran(std::uintptr_t ecran) {
        Lacher([ecran](const Prise& p) { return !p.echap && p.ecran == ecran; });
        for (auto& e : ecrans_)
            if (ecran && e.load(std::memory_order_relaxed) == ecran) e.store(0, std::memory_order_relaxed);
    }
    // ---- Un ecran ouvert avant la permission : j'attendais un ami, menu Echap ouvert, ou la liaison etait coupee. Le jeu a pris sa poignee, et le monde est arrete.
    // Apres que le jeu l'a prise, ou s'est ferme en la gardant (un sous-ecran s'ouvre par-dessus) : `ou` est la case ou elle est rangee.
    void Tenue(bool echap, std::uintptr_t ecran, std::uintptr_t ou) {
        const std::lock_guard<std::mutex> seul(verrou_);
        const std::uint64_t poignee = *reinterpret_cast<const std::uint64_t*>(ou);
        Prise* la = nullptr;
        for (Prise& p : prises_)
            if (p.ou == ou || (!p.ou && !la)) la = &p;
        const std::uint64_t nee = poignee && heure ? heure(poignee) : 0;
        if (la) *la = poignee && (nee || !heure) ? Prise{ou, ecran, poignee, nee, echap} : Prise{};
        Compter();
    }
    // La permission est la : ces ecrans rendent leur pause, et le monde repart derriere eux. `rendre` : 0x59A31D0, la fonction qu'ils appellent en se fermant. Elle
    // prend le verrou du minuteur et vide la case ; la fermeture regarde cette case, et ne rend rien de plus. Un ecran vit tant qu'il tient sa poignee (lui seul
    // la rend : son destructeur, 0x2356F30, ne le fait pas), et `verrou_` l'empeche de se fermer pendant ce temps-la.
    template <class F>
    int Relancer(std::uint64_t t, F&& rendre) {
        const int niveau = Niveau(t);
        if (niveau < 1 || !tenues_.load(std::memory_order_acquire)) return 0;
        const std::lock_guard<std::mutex> seul(verrou_);
        int faits = 0;
        for (Prise& p : prises_) {
            if (!p.ou || niveau < (p.echap ? 1 : 2)) continue;
            // Toujours prise, et toujours la meme : sinon on n'y touche pas, et si le jeu l'a reprise, la case n'est pas lue.
            if ((!heure || heure(p.poignee) == p.nee) && *reinterpret_cast<const std::uint64_t*>(p.ou) == p.poignee) {
                rendre(p.ou);
                if (p.echap) OuvrirEchap(t);
                else OuvrirEcran(p.ecran, t);
                ++faits;
            }
            p = {};
        }
        Compter();
        return faits;
    }
    // Vrai : ni la roue des armes ni un autre ralenti n'agit sur le monde (hnh_ralenti.h).
    bool SansRalenti(std::uint64_t t) const { return Niveau(t) >= 2; }
    // 8 : le menu Echap est ouvert, et le monde tourne ; 16 : un autre ecran.
    std::uint32_t Ouverts(std::uint64_t t) const {
        if (!Frais(t)) return 0;
        std::uint32_t n = echap_.load(std::memory_order_relaxed) ? 8u : 0u;
        for (const auto& e : ecrans_) n |= e.load(std::memory_order_relaxed) ? 16u : 0u;
        return n;
    }

private:
    struct Prise { std::uintptr_t ou = 0, ecran = 0; std::uint64_t poignee = 0, nee = 0; bool echap = false; };
    template <class F>
    void Lacher(F&& lui) {
        if (!tenues_.load(std::memory_order_acquire)) return;
        const std::lock_guard<std::mutex> seul(verrou_);
        for (Prise& p : prises_)
            if (p.ou && lui(p)) p = {};
        Compter();
    }
    void Compter() {
        int n = 0;
        for (const Prise& p : prises_) n += p.ou != 0;
        tenues_.store(n, std::memory_order_release);
    }
    bool Frais(std::uint64_t t) const {
        const std::uint64_t vu = vu_.load(std::memory_order_acquire);
        return vu && (t < vu || t - vu < kValideUs);
    }
    int Niveau(std::uint64_t t) const { return Frais(t) ? niveau_.load(std::memory_order_relaxed) : 0; }
    void Oublier() {
        echap_.store(false, std::memory_order_relaxed);
        for (auto& e : ecrans_) e.store(0, std::memory_order_relaxed);
    }
    std::atomic<int> niveau_{0};
    std::atomic<std::uint64_t> vu_{0};
    std::atomic<bool> echap_{false};
    std::atomic<std::uintptr_t> ecrans_[kEcrans] = {};
    std::atomic<std::int32_t> evitees_{0};
    std::mutex verrou_;
    Prise prises_[1 + kEcrans];
    std::atomic<int> tenues_{0};
};

// Ce que le joueur ne commande plus pendant qu'il lit sa carte. Le menu donne la liste, et la dit au jeu a chacun de ses passages ; mais cet ordre ne vaut que
// pour une image, et le menu en saute trois quand le script de l'histoire se tait : le noyau le redit donc a chaque image, apres n'importe quel script.
// DISABLE_CONTROL_ACTION n'agit que sur les commandes du joueur (0x4BC94F0, 0x4BED290), jamais au nom d'un script.
class Commandes {
public:
    static constexpr std::int32_t kMax = 48;
    static constexpr std::uint64_t kEcartUs = 4000;  // plus court qu'une image, meme a deux cents par seconde

    std::int32_t Donner(const std::uint32_t* liste, std::int32_t n) {
        n = !liste || n < 0 ? 0 : n > kMax ? kMax : n;
        for (std::int32_t k = 0; k < n; ++k) liste_[k].store(liste[k], std::memory_order_relaxed);
        n_.store(n, std::memory_order_release);
        return n;
    }
    template <class F>
    void Tenir(std::uint64_t t, F&& retenir) {
        const std::int32_t n = n_.load(std::memory_order_acquire);
        std::uint64_t avant = a_.load(std::memory_order_relaxed);
        if (!n || (t >= avant && t - avant < kEcartUs) || !a_.compare_exchange_strong(avant, t, std::memory_order_relaxed)) return;
        for (std::int32_t k = 0; k < n; ++k) retenir(liste_[k].load(std::memory_order_relaxed));
    }

private:
    std::atomic<std::uint32_t> liste_[kMax] = {};
    std::atomic<std::int32_t> n_{0};
    std::atomic<std::uint64_t> a_{0};
};

}  // namespace shvi::gta6::pause
