// SPDX-License-Identifier: GPL-3.0-or-later
// La tenue d'un joueur, telle qu'il la porte : toutes ses pièces, dans l'ordre où son jeu les range. Canal fiable, ordonné et authentifié par la place.
// Jusqu'à la 1.16.1, 28 cases seulement : la moitié de ce que portait vraiment un joueur (23 pièces sur 42 le 31 décembre) ne partait jamais.
// Aucun texte, chemin, objet ou numéro d'action fourni par un autre joueur : des numéros d'articles, que le PC qui les reçoit cherche dans son catalogue.
#pragma once
#include "hnh_online_api.h"
#include <algorithm>
#include <array>
#include <cstdint>
namespace hnh_online::style {
using U = std::uint32_t;
using Mot = std::uint64_t;
// Un lot : 0x4853LLII, LL son numéro, II la ligne. Ligne 0 : le modèle, le nombre de pièces et la forme. Puis une ligne par pièce : l'article et son
// état, sa partie et deux mots qui la décrivent (hnh_online_habits.hpp, Decrire), pour qu'un PC qui ne l'a pas en trouve une proche.
inline constexpr U kMarque=0x48530000u, kForme=0x1170u, kTous=0xFFFFFFFFu, kPlaces=96;
inline constexpr U kVu=0x48410000u;    // retour privé : ta copie, ici, porte exactement ce lot. Aucun vêtement en clair dans le bilan
inline constexpr U kRedis=0x48520000u; // demande privée : je n'ai pas ta tenue
// Tout arrive, dans l'ordre : redire ne sert qu'à se remettre d'un cas imprévu. Une tenue pèse une quarantaine de messages : jamais deux par seconde.
inline constexpr U kDuree=60000, kIntervalle=1000, kReessai=500, kLecture=200, kSansNouvelle=2500;
inline constexpr U kPartieCorps=0x1E047664u;
inline constexpr Mot Paire(U a,U b) { return a | (Mot{b}<<32); }
inline constexpr U Bas(Mot a) { return static_cast<U>(a); }
inline constexpr U Haut(Mot a) { return static_cast<U>(a>>32); }
struct Article {
    U item{},etat{},partie{},mots{};
    // `mots` ne décrit l'article qu'à celui qui ne l'a pas : ce n'est pas une différence.
    bool operator==(const Article& a) const { return item==a.item && etat==a.etat && partie==a.partie; }
};
struct Tenue {
    Mot modele{};
    U nombre{};
    std::array<Article,kPlaces> pieces{};
    const Article* begin() const { return pieces.data(); }
    const Article* end() const { return pieces.data()+nombre; }
    bool operator==(const Tenue& a) const { return modele==a.modele && nombre==a.nombre && std::equal(begin(),end(),a.begin()); }
    const Article* Dans(U partie) const {
        const auto* p=std::find_if(begin(),end(),[partie](const Article& a){return a.partie==partie;});
        return p==end()?nullptr:p;
    }
    U Corps() const { const auto* p=Dans(kPartieCorps);return p?p->item:0u; }
    // Un personnage a un corps et un seul, et chaque pièce dit ce qu'elle est.
    bool Valable() const {
        return modele && nombre>=2 && nombre<=kPlaces &&
            std::count_if(begin(),end(),[](const Article& a){return a.partie==kPartieCorps;})==1 &&
            std::none_of(begin(),end(),[](const Article& a){return !a.item || !a.partie;});
    }
};
struct Reception {
    Tenue lue{}, brouillon{};
    U restent{}, numero{}, depuis{}, acceptee{}, sequenceLue{};
    U version{};  // change avec la tenue, pas avec une redite
    bool commence=false, complete=false, confirme=false;
    void Lire(const HnhEvenement& e,U t) {
        const U no=(e.numero>>8)&255u, ligne=e.numero&255u;
        if(!ligne){
            const U n=Bas(e.b);
            // Un lot plus ancien que le dernier, revenu trop tard, ne le remplace pas.
            if(commence && t-depuis<3000u && ((no-numero-1u)&255u)>=127u) return;
            if(!e.a || Haut(e.b)!=kForme || n<2 || n>kPlaces) return;
            brouillon={};
            brouillon.modele=e.a;
            brouillon.nombre=n;
            commence=true;
            numero=no;
            restent=n;
            depuis=t;
            return;
        }
        if(!restent || !commence || no!=numero || ligne>brouillon.nombre) return;
        auto& a=brouillon.pieces[ligne-1];
        const Article neuf{Bas(e.a),Haut(e.a),Bas(e.b),Haut(e.b)};
        if(a.item || !neuf.item || !neuf.partie) return;
        a=neuf;
        if(--restent || !brouillon.Valable()) return;
        if(!complete || !(lue==brouillon)) ++version;
        lue=brouillon;
        complete=true;
        confirme=false;
        sequenceLue=numero;
        acceptee=t;
    }
};
struct Salon {
    std::array<Reception,HNH_JOUEURS> amis{};
    std::array<U,HNH_JOUEURS> la{}, demandee{};  // depuis quand il est là, et quand je lui ai redemandé sa tenue
    Tenue vue{}, partie{};
    // Copie locale bornée, en mémoire, invalidée à la migration ou au changement de modèle.
    Tenue confirmee{};
    U observee=0;
    U place=kTous, presents=0, lecture=0, diffusion=0, tentative=0, numero=0;
    bool echantillon=false, demande=true, envoi=false, lu=false, refuse=false;
    U attendus=0, retours=0, sequenceEmise=0;
    static U SansMots(const Article& a) { return a.mots; }
    // Un ami arrive pendant que rien n'est lisible (mort, chargement) : il reçoit la dernière tenue vérifiée.
    template<class Envoi,class Mots=U(*)(const Article&)> bool Rappeler(Mot modele,U t,Envoi envoyer,Mots mots=SansMots) {
        if(!demande || !modele || confirmee.modele!=modele || !(vue==confirmee) || t-observee>120000u)
            return false;
        const auto instant=observee;
        const bool ok=Montrer(confirmee,t,envoyer,mots);
        observee=instant; // un rappel n'est pas une nouvelle lecture
        return ok;
    }
    template<class Envoi> bool Acquitter(U j,const Tenue& relue,U t,Envoi envoyer) {
        if(j>=HNH_JOUEURS || place>=HNH_JOUEURS || j==place || !(presents&(1u<<j))) return false;
        auto& r=amis[j];
        if(!r.complete || r.confirme || !(r.lue==relue) || t-r.acceptee>2*kDuree) return false;
        HnhEvenement e{};
        e.sorte=HNH_EV_MESSAGE;e.de=place;e.vers=j;e.numero=kVu|r.sequenceLue;
        if(envoyer(e)!=0) return false;
        r.confirme=true;return true;
    }
    // Il est là, et sa tenue n'est pas venue : la redemander, à lui seul.
    template<class Envoi> bool Reclamer(U t,Envoi envoyer) {
        for(U j=0;j<HNH_JOUEURS;++j) {
            if(!(presents&(1u<<j)) || amis[j].complete || t-la[j]<kSansNouvelle || (demandee[j] && t-demandee[j]<kSansNouvelle)) continue;
            demandee[j]=t?t:1u;
            HnhEvenement e{};
            e.sorte=HNH_EV_MESSAGE;e.de=place;e.vers=j;e.numero=kRedis;
            return envoyer(e)==0;
        }
        return false;
    }
    void Place(U p) {
        if(p!=place){*this={};place=p;}
    }
    void Recevoir(U p,U masque,U t,const HnhEvenement& e) {
        if(p>=HNH_JOUEURS || e.de>=HNH_JOUEURS || e.de==p) return;
        Place(p);
        if(e.sorte==HNH_EV_DEPART || e.sorte==HNH_EV_ARRIVEE){
            amis[e.de]={};
            la[e.de]=t;demandee[e.de]=0;
            attendus&=~(1u<<e.de);
            demande=true;
            return;
        }
        if(e.sorte!=HNH_EV_MESSAGE || !(masque&(1u<<e.de)) || e.force || e.pos[0] || e.pos[1] || e.pos[2]) return;
        if(e.vers==p && !e.a && !e.b) {
            if(e.numero==(kVu|sequenceEmise) && (attendus&(1u<<e.de)) && t-diffusion<=2*kDuree) retours|=1u<<e.de;
            else if(e.numero==kRedis) demande=true;
        } else if(e.vers==kTous && (e.numero&0xFFFF0000u)==kMarque)
            amis[e.de].Lire(e,t);
    }
    bool Relire(U p,U masque,U t) {
        if(p>=HNH_JOUEURS) return false;
        Place(p);
        masque&=((1u<<HNH_JOUEURS)-1u)&~(1u<<p);
        if(masque!=presents) {
            for(U j=0;j<HNH_JOUEURS;++j) {
                if(!(masque&(1u<<j))) amis[j]={};
                else if(!(presents&(1u<<j))) {la[j]=t;demandee[j]=0;}
            }
            attendus&=masque;
            presents=masque;
            demande=true;
        }
        if(!masque || (lu && t-lecture<kLecture)) return false;
        lecture=t; lu=true;
        return true;
    }
    template<class Envoi,class Mots=U(*)(const Article&)> bool Montrer(const Tenue& actuel,U t,Envoi envoyer,Mots mots=SansMots) {
        // Deux observations identiques pour ne pas envoyer une tenue de transition.
        if(!echantillon || !(actuel==vue)){vue=actuel;echantillon=true;return false;}
        if(!actuel.Valable()) return false;
        confirmee=actuel;
        observee=t;
        if(!presents ||
           (envoi && (t-tentative<(refuse?kReessai:kIntervalle) || (!demande && actuel==partie && t-diffusion<kDuree)))) return false;
        tentative=t; envoi=true; demande=true; refuse=true;
        // Le numéro suit l'heure : il avance toujours, même si ce menu a tout oublié entre deux lots.
        numero=(t/250u)&255u;
        const U marque=kMarque|(numero<<8);
        const auto ligne=[&](U i,Mot a,Mot b) {
            HnhEvenement e{};
            e.sorte=HNH_EV_MESSAGE; e.de=place; e.vers=kTous; e.numero=marque|i; e.a=a; e.b=b;
            return envoyer(e)==0;
        };
        if(!ligne(0,actuel.modele,Paire(actuel.nombre,kForme))) return false;
        for(U i=0;i<actuel.nombre;++i) {
            const auto& a=actuel.pieces[i];
            if(!ligne(i+1,Paire(a.item,a.etat),Paire(a.partie,mots(a)))) return false;
        }
        demande=refuse=false; diffusion=t; partie=actuel;
        attendus=presents;retours=0;sequenceEmise=numero;
        return true;
    }
};
} // namespace hnh_online::style
