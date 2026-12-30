// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once
#include "hnh_online_contexte.hpp"
#include <cmath>
#include <cstring>
#include <string>

namespace hnh_online::radar {
// Une seule trame locale, sans écriture sur disque ni échange réseau.
// Les seules positions exposées sont des écarts en mètres au joueur local.
struct Point { float est, nord, cap; char alias[64]; };
struct Trame {
    std::uint32_t version, top, moi, visibles;
    float cap;
    Point amis[4];
};
static_assert(HNH_JOUEURS == 4 && sizeof(Point)==76 && sizeof(Trame)==324);
inline bool Position(const HnhEtat& e) {
    return std::isfinite(e.pos[0]) && std::isfinite(e.pos[1]) && std::isfinite(e.cap)
        && std::abs(e.pos[0])<100000.f && std::abs(e.pos[1])<100000.f && std::abs(e.cap)<100000.f;
}
template<class Nom>
inline Trame Preparer(const Contexte& c, const HnhEtat& moi, std::uint32_t t, Nom nom) {
    Trame r{};
    r.version=1153;
    if (c.ma_place>=4 || !Position(moi) || t-moi.temps_ms>1000) return r;
    r.moi=c.ma_place;
    r.cap=moi.cap;
    for (unsigned i=0;i<4;i++) {
        const auto& e=c.etat[i];
        if (i==r.moi || !(c.presents&(1u<<i)) || !c.frais[i] || !Position(e) || t-e.temps_ms>1000) continue;
        auto& p=r.amis[i];
        p.est=e.pos[0]-moi.pos[0]; p.nord=e.pos[1]-moi.pos[1]; p.cap=e.cap;
        const std::string alias=nom(i);
        auto n=alias.size();
        if (n>=sizeof(p.alias)) {
            n=sizeof(p.alias)-1;
            while (n && (static_cast<unsigned char>(alias[n])&0xc0)==0x80) --n;
        }
        if (n) std::memcpy(p.alias,alias.data(),n);
        r.visibles|=1u<<i;
    }
    return r;
}
// Les quatre bits bas restent ceux de 1153. Les bits auparavant réservés
// donnent au launcher la place du menu F4 et l'âge de chaque échantillon.
// Pas de coordonnées supplémentaires ni de seconde prédiction du noyau Rust.
inline constexpr std::uint32_t pas_ms=15;
inline void Preciser(Trame& r,const Contexte& c,std::uint32_t t,bool menu,unsigned taille,bool anglais) {
    r.visibles&=15u;
    if(!r.visibles || r.moi>=4) return;
    if(menu) r.visibles|=16u | ((taille>=70 && taille<=150 ? taille : 100u)<<6);
    if(anglais) r.visibles|=32u;
    for (unsigned i=0;i<4;i++) if(r.visibles & (1u<<i)) {
        const auto age=(t-c.etat[i].temps_ms)/64u;
        r.visibles|=(age<15u ? age : 15u)<<(14u+4u*i);
    }
}
#ifdef HNH_RADAR_1153
bool Actif() noexcept;
void Ecrire(Trame trame) noexcept;
#endif
}
