// SPDX-License-Identifier: GPL-3.0-or-later
// Tenue visible uniquement. Canal fiable, ordonné et authentifié par la place.
// Aucun texte, chemin, objet ou numéro d'action fourni par un autre joueur.
#pragma once
#include "hnh_online_api.h"
#include <array>
#include <cstdint>
namespace hnh_online::style {
using U = std::uint32_t;
using Mot = std::uint64_t;
inline constexpr U kMarque=0x48530000u, kTous=0xFFFFFFFFu, kCases=28;
inline constexpr U kDuree=12000, kIntervalle=500, kLecture=200;
inline constexpr Mot Paire(U a,U b) { return a | (Mot{b}<<32); }
inline constexpr U Bas(Mot a) { return static_cast<U>(a); }
inline constexpr U Haut(Mot a) { return static_cast<U>(a>>32); }
struct Tenue {
    Mot modele{};
    U corps{};
    std::array<Mot,kCases> pieces{}; // article et état. La famille est donnée par l'indice local.
    bool operator==(const Tenue&) const = default;
    U Masque() const {
        U masque=0;
        for(U i=0;i<kCases;++i) if(pieces[i]) masque|=1u<<i;
        return masque;
    }
};
// Une poignée de personnage peut être recyclée, et la première vue d'un
// participant précède souvent la fin du chargement. Observer son identité,
// sa continuité et la progression de l'horloge avant tout appel d'habillage.
struct Stabilite {
    Mot lo{},hi{},modele{};
    U debut{},precedent{},horloge{},nouveau{},observations{};
    std::array<float,3> position{};
    bool Suivre(Mot l,Mot h,const HnhEtat& e,U t,U delai) {
        float distance=0;
        for(unsigned i=0;i<3;i++){const float d=e.pos[i]-position[i];distance+=d*d;}
        if(!observations || l!=lo || h!=hi || e.modele!=modele || t-precedent>500u ||
           !(distance<36.f) || (horloge==e.temps_ms && t-nouveau>=750u)) {
            *this={};lo=l;hi=h;modele=e.modele;debut=t;nouveau=t;
        }
        if(e.temps_ms!=horloge){horloge=e.temps_ms;nouveau=t;}
        if(!observations || t!=precedent)++observations;
        for(unsigned i=0;i<3;i++)position[i]=e.pos[i];
        precedent=t;
        return observations>=8u && t-debut>=delai;
    }
};
inline constexpr U kVu=0x48410000u; // retour privé, aucun vêtement en clair dans le bilan
struct Reception {
    Tenue lue{}, brouillon{};
    U manque{}, numero{}, depuis{}, acceptee{};
    bool commence=false, complete=false, confirme=false;
    U sequenceLue=0;
    void Lire(const HnhEvenement& e,U t) {
        const U no=(e.numero>>8)&255u, index=e.numero&255u;
        if(!index){
            // Le réseau réécrit de depuis le lien. Une seule réception bornée par place.
            if(complete && t-acceptee<200u) return;
            if(commence && t-depuis<kDuree && ((no-numero-1u)&255u)>=127u) return;
            if(!e.a || !Bas(e.b) || !Haut(e.b) || (Haut(e.b)>>kCases)) return;
            brouillon={e.a,Bas(e.b),{}};
            commence=true;
            numero=no;
            manque=Haut(e.b);
            depuis=t;
            return;
        }
        if(!manque || !commence || no!=numero || index>kCases/2 || t-depuis>4500u) return;
        const U i=(index-1u)*2u;
        const U pair=(manque>>i)&3u;
        if(!pair || bool(pair&1u)!=bool(Bas(e.a)) || bool(pair&2u)!=bool(Bas(e.b)) ||
                (!Bas(e.a)&&e.a) || (!Bas(e.b)&&e.b)) return;
        brouillon.pieces[i]=e.a;
        brouillon.pieces[i+1]=e.b;
        manque&=~(3u<<i);
        if(!manque){
            lue=brouillon;
            complete=true;
            confirme=false;
            sequenceLue=numero;
            acceptee=t;
        }
    }
};
struct Salon {
    std::array<Reception,HNH_JOUEURS> amis{};
    Tenue vue{}, partie{};
    // Copie locale bornée, en mémoire, invalidée à la migration ou au changement de modèle.
    Tenue confirmee{};
    U observee=0;
    template<class Envoi> bool Rappeler(Mot modele,U t,Envoi envoyer) {
        if(!demande || !modele || confirmee.modele!=modele || vue!=confirmee || t-observee>120000u)
            return false;
        const auto instant=observee;
        const bool ok=Montrer(confirmee,t,envoyer);
        observee=instant; // un rappel n'est pas une nouvelle lecture
        return ok;
    }
    U place=kTous, presents=0, lecture=0, diffusion=0, tentative=0, numero=0;
    bool echantillon=false, demande=true, envoi=false, lu=false;
    U attendus=0, retours=0, sequenceEmise=0;
    template<class Envoi> bool Acquitter(U j,const Tenue& relue,U t,Envoi envoyer) {
        if(j>=HNH_JOUEURS || place>=HNH_JOUEURS || j==place || !(presents&(1u<<j))) return false;
        auto& r=amis[j];
        if(!r.complete || r.confirme || r.lue!=relue || t-r.acceptee>kDuree) return false;
        HnhEvenement e{};
        e.sorte=HNH_EV_MESSAGE;e.de=place;e.vers=j;e.numero=kVu|r.sequenceLue;
        if(envoyer(e)!=0) return false;
        r.confirme=true;return true;
    }
    void Place(U p) {
        if(p!=place){*this={};place=p;}
    }
    void Recevoir(U p,U masque,U t,const HnhEvenement& e) {
        if(p>=HNH_JOUEURS || e.de>=HNH_JOUEURS || e.de==p) return;
        Place(p);
        if(e.sorte==HNH_EV_DEPART || e.sorte==HNH_EV_ARRIVEE){
            amis[e.de]={};
            attendus&=~(1u<<e.de);
            demande=true;
        } else if(e.sorte==HNH_EV_MESSAGE && e.vers==p && e.numero==(kVu|sequenceEmise) &&
                  (attendus&masque&(1u<<e.de)) && t-diffusion<=kDuree && !e.a && !e.b &&
                  !e.force && !e.pos[0] && !e.pos[1] && !e.pos[2]) {
            retours|=1u<<e.de;
        } else if (e.sorte==HNH_EV_MESSAGE && e.vers==kTous && (masque&(1u<<e.de))
                   && (e.numero&0xFFFF0000u)==kMarque && !e.force && !e.pos[0] && !e.pos[1] && !e.pos[2])
            amis[e.de].Lire(e,t);
    }
    bool Relire(U p,U masque,U t) {
        if(p>=HNH_JOUEURS) return false;
        Place(p);
        masque&=((1u<<HNH_JOUEURS)-1u)&~(1u<<p);
        if(masque!=presents) {
            for(U j=0;j<HNH_JOUEURS;++j) if(!(masque&(1u<<j))) amis[j]={};
            attendus&=masque;
            presents=masque;
            demande=true;
        }
        if(!masque || (lu && t-lecture<kLecture)) return false;
        lecture=t; lu=true;
        return true;
    }
    template<class Envoi> bool Montrer(const Tenue& actuel,U t,Envoi envoyer) {
        // Deux observations identiques pour ne pas envoyer une tenue de transition.
        if(!echantillon || actuel!=vue){vue=actuel;echantillon=true;return false;}
        if(!actuel.modele || !actuel.corps || !actuel.Masque()) return false;
        confirmee=actuel;
        observee=t;
        if(!presents ||
           (envoi && (t-tentative<kIntervalle || (!demande && actuel==partie && t-diffusion<kDuree)))) return false;
        tentative=t; envoi=true; demande=true;
        const U marque=kMarque|((++numero&255u)<<8);
        const auto envoyerDeux=[&](U i,Mot a,Mot b) {
            HnhEvenement e{};
            e.sorte=HNH_EV_MESSAGE; e.de=place; e.vers=kTous; e.numero=marque|i; e.a=a; e.b=b;
            return envoyer(e)==0;
        };
        if(!envoyerDeux(0,actuel.modele,Paire(actuel.corps,actuel.Masque()))) return false;
        for(U i=0;i<kCases;i+=2)
            if((actuel.pieces[i] || actuel.pieces[i+1]) && !envoyerDeux(i/2+1,actuel.pieces[i],actuel.pieces[i+1])) return false;
        demande=false; diffusion=t; partie=actuel;
        attendus=presents;retours=0;sequenceEmise=numero&255u;
        return true;
    }
};
} // namespace hnh_online::style
