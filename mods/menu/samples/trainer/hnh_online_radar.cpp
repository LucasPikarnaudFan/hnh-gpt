// SPDX-License-Identifier: GPL-3.0-or-later
#include "hnh_online_radar.hpp"
#include <cwchar>
#include <windows.h>
namespace hnh_online::radar {
namespace {
struct Cadre { LONG sequence; Trame trame; };
static_assert(sizeof(Cadre)==328);
struct Canal {
    HANDLE fichier=nullptr;
    Cadre* cadre=nullptr;
    Canal() noexcept {
        wchar_t nom[72]{};
        constexpr wchar_t prefixe[]=L"Local\\HNH-Radar-";
        const DWORD n=GetEnvironmentVariableW(L"HNH_RADAR_HNH",nom,72);
        constexpr auto k=sizeof(prefixe)/sizeof(wchar_t)-1;
        if (n!=k+32 || std::wcsncmp(nom,prefixe,k)!=0) return;
        for (auto i=k;i<n;++i) if (!(nom[i]>=L'0' && nom[i]<=L'9') && !(nom[i]>=L'a' && nom[i]<=L'f')) return;
        fichier=OpenFileMappingW(FILE_MAP_WRITE,FALSE,nom);
        if (fichier) cadre=static_cast<Cadre*>(MapViewOfFile(fichier,FILE_MAP_WRITE,0,0,sizeof(Cadre)));
    }
    ~Canal() {
        if (cadre) UnmapViewOfFile(cadre);
        if (fichier) CloseHandle(fichier);
    }
};
Canal& Liaison() noexcept { static Canal canal; return canal; }
}
bool Actif() noexcept { return Liaison().cadre!=nullptr; }
void Ecrire(Trame r) noexcept {
    auto* const dst=Liaison().cadre;
    if (!dst) return;
    r.top=GetTickCount();
    InterlockedIncrement(&dst->sequence);
    dst->trame=r;
    InterlockedIncrement(&dst->sequence);
}
}
