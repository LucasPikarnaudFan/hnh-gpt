// SPDX-License-Identifier: GPL-3.0-or-later
// HNH en ligne : le temoin des derniers gestes. Un petit fichier projete en memoire, dont le launcher donne le chemin (HNH_JALON) : si le jeu
// s'arrete net, Windows garde ce qui y etait ecrit, et le launcher sait quel morceau travaillait. Deux ecritures en memoire par geste, rien d'autre.
// Aucun nom, aucun code, aucune position dedans. Sans HNH_JALON : rien ne s'ouvre et rien ne s'ecrit.
#pragma once
#include <cstdint>
#include <cstring>

#if defined(_WIN32)
struct _SECURITY_ATTRIBUTES;
extern "C" {  // celles de Windows, sans tout windows.h dans le menu (comme hnh_meteo.hpp)
__declspec(dllimport) void* __stdcall CreateFileMappingW(void* fichier, _SECURITY_ATTRIBUTES* droits, unsigned long comment, unsigned long haut, unsigned long bas, const wchar_t* nom);
__declspec(dllimport) void* __stdcall MapViewOfFile(void* carte, unsigned long comment, unsigned long haut, unsigned long bas, std::size_t n);
}
#endif
#include <cstdio>
#include <cstdlib>
#if defined(_WIN32)
#include <io.h>
#endif

namespace hnh_online {

enum class Morceau : std::uint16_t { kAucun = 0, kCombat = 1, kPantins = 2, kTenues = 3, kVehicules = 4, kMonde = 5, kPouvoirs = 6, kCarte = 7, kNoms = 8, kPage = 9, kMenu = 10, kPause = 11 };

// La forme du fichier, lue aussi par le launcher (petit-boutiste, sans trou) : 64 octets, puis 64 gestes de 32 octets.
struct GesteNote { std::uint32_t t_ms; std::uint16_t morceau, reserve; char quoi[24]; };
struct JalonFichier {
    char marque[8];               // "HNHJAL16"
    std::uint32_t taille, gestes; // 2112, 64
    std::uint32_t suivant;        // combien de gestes ecrits depuis le debut : le dernier est a (suivant - 1) % 64
    std::uint32_t morceau;        // celui qui travaille en ce moment ; 0 : aucun, le jeu a repris la main
    std::uint32_t t_ms;           // l'horloge du jeu au dernier passage
    std::uint32_t reserve[9];
    GesteNote notes[64];
};
static_assert(sizeof(GesteNote) == 32 && sizeof(JalonFichier) == 64 + 64 * 32, "la forme du temoin a change");

inline JalonFichier*& LeJalon() { static JalonFichier* f = nullptr; return f; }
inline JalonFichier* OuvrirJalon() {
#if defined(_WIN32)
#pragma warning(push)
#pragma warning(disable : 4996)
    std::size_t n = 0;
    wchar_t chemin[1024] = {};
    if (_wgetenv_s(&n, chemin, L"HNH_JALON") != 0 || n < 2) return nullptr;
    std::FILE* f = _wfopen(chemin, L"w+b");
#pragma warning(pop)
    if (!f) return nullptr;
    JalonFichier vide{};
    std::memcpy(vide.marque, "HNHJAL16", 8);
    vide.taille = static_cast<std::uint32_t>(sizeof(vide));
    vide.gestes = 64;
    if (std::fwrite(&vide, sizeof(vide), 1, f) != 1 || std::fflush(f) != 0) return std::fclose(f), nullptr;
    void* const poignee = reinterpret_cast<void*>(_get_osfhandle(_fileno(f)));
    void* const carte = CreateFileMappingW(poignee, nullptr, 4 /* lecture et ecriture */, 0, static_cast<unsigned long>(sizeof(JalonFichier)), nullptr);
    void* const vue = carte ? MapViewOfFile(carte, 2 /* ecriture */, 0, 0, sizeof(JalonFichier)) : nullptr;
    return static_cast<JalonFichier*>(vue);  // le fichier reste ouvert jusqu'a la fin du jeu
#else
    return nullptr;
#endif
}
inline JalonFichier* Temoin() {
    static const bool ouvert = (LeJalon() = OuvrirJalon()) != nullptr;
    return ouvert ? LeJalon() : nullptr;
}
// Ce morceau prend la main jusqu'a la fin de la portee.
struct Pendant {
    std::uint32_t avant = 0;
    explicit Pendant(Morceau m, std::uint32_t t) {
        if (JalonFichier* f = Temoin()) avant = f->morceau, f->t_ms = t, f->morceau = static_cast<std::uint32_t>(m);
    }
    ~Pendant() { if (JalonFichier* f = LeJalon()) f->morceau = avant; }
    Pendant(const Pendant&) = delete;
    Pendant& operator=(const Pendant&) = delete;
};
// Juste avant un ordre au jeu qui cree, efface, assoit, deplace ou tire. `quoi` : 23 lettres sans accent, jamais un nom de joueur.
inline void Jalon(Morceau m, const char* quoi, std::uint32_t t) {
    JalonFichier* const f = Temoin();
    if (!f) return;
    GesteNote& g = f->notes[f->suivant % 64];
    g.t_ms = t;
    g.morceau = static_cast<std::uint16_t>(m);
    std::size_t k = 0;
    for (; k + 1 < sizeof(g.quoi) && quoi[k]; ++k) g.quoi[k] = quoi[k];
    for (; k < sizeof(g.quoi); ++k) g.quoi[k] = 0;
    ++f->suivant;
}

}  // namespace hnh_online
