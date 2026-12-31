// SPDX-License-Identifier: GPL-3.0-or-later
// Essai 1.15.7. Relevés éphémères de la rue de l'hôte, opt-in des deux côtés.
// Un modèle commun n'établit pas l'identité d'un PNJ. Aucune commande au jeu.
// Uniquement des compteurs agrégés dans le journal, jamais de poignée réseau.
#pragma once
#include "hnh_online_contexte.hpp"
#include <array>
#include <cmath>
#include <cstdint>
#include <cstdlib>
#ifndef HNH_PASSANTS_SANS_JEU
#include <shvi/natives_full.hpp>
#endif

namespace hnh_online::passants {
using U=std::uint32_t;
using Id=std::uint64_t;
using Ref=shvi_entity_ref;
inline constexpr U kQuestion=0x48500100u; // HP v1, distinct de HS (tenues, 0x4853)
inline constexpr U kNombre=3,kPeriode=1100,kDelai=850,kLecture=450;
struct Position {float x=0,y=0,z=0;};
inline Position Lire(const float* p){return {p[0],p[1],p[2]};}
inline bool Finie(Position p){return std::abs(p.x)<=50000.f && std::abs(p.y)<=50000.f && std::abs(p.z)<=50000.f;}
inline float Ecart2(Position p,Position q){
    const float x=p.x-q.x,y=p.y-q.y,z=p.z-q.z;
    return x*x+y*y+z*z;
}
inline bool Identique(Ref a,Ref b){return a.lo==b.lo && a.hi==b.hi;}
inline bool Exclu(const Contexte& c,Ref p){
    if(!(p.lo|p.hi) || Identique(p,c.moi))return true;
    for(const auto r:c.pantin)if(Identique(p,r))return true;
    return false;
}
inline bool Jouable(const Contexte& c,U place) {
    if(place>=HNH_JOUEURS || !(c.presents&(1u<<place)) || (place!=c.ma_place && !c.frais[place]))return false;
    const auto& e=c.etat[place];
    constexpr U pause=HNH_ENTRE|HNH_SORT|HNH_VISE|HNH_TIRE|HNH_RECHARGE|HNH_FRAPPE|HNH_TOMBE|HNH_PAUSE|HNH_EN_MISSION|HNH_NAGE;
    return !e.vehicule && !c.assis[place] && (e.drapeaux&HNH_VIVANT) && !(e.drapeaux&pause) &&
           c.temps_ms-e.temps_ms<=400u && Finie(Lire(e.pos));
}
inline bool Proches(const Contexte& c,U ami) {
    return c.ma_place<HNH_JOUEURS && ami!=c.ma_place && Jouable(c,c.ma_place) && Jouable(c,ami) &&
           (!c.combat_ms || c.temps_ms-c.combat_ms>=3000u) &&
           Ecart2(Lire(c.etat[c.ma_place].pos),Lire(c.etat[ami].pos))<=30.f*30.f;
}
struct Civil { Id modele=0; Position position{}; };
struct Rue {
    std::array<Civil,12> civils{};
    U n=0;
    void Ajouter(Civil v) {
        if(!v.modele || !Finie(v.position) || n>=civils.size())return;
        for(U i=0;i<n;++i)if(civils[i].modele==v.modele && Ecart2(civils[i].position,v.position)<.01f)return;
        civils[n++]=v;
    }
};
struct Compte {
    U demandes=0,lots=0,emis=0,recus=0,lies=0,ambigus=0,rejetes=0,max_cm=0,indispo=0;
};
inline bool Voisin(Civil a,Civil b) {
    return a.modele && a.modele==b.modele && std::abs(a.position.z-b.position.z)<=1.f && Ecart2(a.position,b.position)<=6.25f;
}
// Un appariement est compté seulement si chaque extrémité a un candidat unique.
inline void Comparer(const Rue& hote,const Rue& ici,Compte& bilan) {
    for(U i=0;i<hote.n;++i) {
        const auto& a=hote.civils[i];
        U j=0,n=0;
        for(U k=0;k<ici.n;++k)if(Voisin(a,ici.civils[k])){j=k;++n;}
        if(!n)continue;
        if(n!=1){++bilan.ambigus;continue;}
        const auto& b=ici.civils[j];
        U inverse=0;
        for(U k=0;k<hote.n;++k)if(Voisin(hote.civils[k],b))++inverse;
        if(inverse!=1){++bilan.ambigus;continue;}
        ++bilan.lies;
        const auto cm=static_cast<U>(std::lround(100.f*std::sqrt(Ecart2(a.position,b.position))));
        if(cm>bilan.max_cm)bilan.max_cm=cm;
    }
}

struct Requete { Id ordre=0; U instant=0; bool attend=false; };
struct Session {
    U place=HNH_JOUEURS,chef=0,masque=0,lecture=0,rapport=0,attendus=0;
    bool lu=false,complet=false;
    Id suite=0;
    Requete envoyee{};
    std::array<Requete,HNH_JOUEURS> requetes{};
    Rue lot{};
    Compte bilan{};
    void Effacer() {
        const auto numero=suite;
        *this=Session{};
        suite=numero; // aucune ancienne réponse ne sera acceptée après une migration
    }
    void Suivre(const Contexte& c) {
        if(place==c.ma_place && chef==c.hote && masque==c.presents)return;
        Effacer();
        place=c.ma_place;chef=c.hote;masque=c.presents;rapport=c.temps_ms;
    }
    void Annuler(){lot={};attendus=0;complet=false;envoyee.attend=false;}
    bool Recevoir(const Contexte& c,const HnhEvenement& e) {
        if(e.sorte==HNH_EV_DEPART || e.sorte==HNH_EV_ARRIVEE){Effacer();return false;}
        if(e.sorte!=HNH_EV_MESSAGE || (e.numero&0xffffff00u)!=kQuestion)return false;
        Suivre(c);
        const auto rejet=[&](){++bilan.rejetes;return false;};
        if(e.vers!=place || e.de>=HNH_JOUEURS || e.force!=0.f || !e.b || !Proches(c,e.de))return rejet();
        const auto t=c.temps_ms;
        const auto vide=!e.a && e.pos[0]==0.f && e.pos[1]==0.f && e.pos[2]==0.f;
        if(place==c.hote) {
            // Le noyau Rust réécrit 'de' selon la liaison (noyau.rs, trancher).
            // Une requête ne donne au serveur aucun modèle ou lieu à rechercher.
            auto& q=requetes[e.de];
            if(e.numero!=kQuestion || !vide || (q.ordre && (e.b<=q.ordre || t-q.instant<800u)))return rejet();
            q={e.b,t,true};++bilan.demandes;return true;
        }
        // Réponse individuelle de l'hôte sur le canal fiable, dans l'ordre.
        if(e.de!=c.hote || !envoyee.attend || complet || e.b!=envoyee.ordre || t-envoyee.instant>kDelai)return rejet();
        const U n=(e.numero>>4)&7u,i=e.numero&15u;
        if(!(e.numero&128u) || n>kNombre || i!=lot.n || (i && n!=attendus))return rejet();
        if(!n) {
            if(i || !vide)return rejet();
        } else {
            const auto v=Lire(e.pos);
            if(!e.a || i>=n || !Finie(v) || Ecart2(v,Lire(c.etat[c.hote].pos))>24.f*24.f ||
               Ecart2(v,Lire(c.etat[place].pos))>24.f*24.f)return rejet();
            lot.Ajouter({e.a,v});
            if(lot.n!=i+1u)return rejet();
        }
        attendus=n;
        if(lot.n==n)complet=true;
        return true;
    }
    template<class LireRue,class Envoyer>
    void Avancer(const Contexte& c,LireRue relever,Envoyer envoyer) {
        Suivre(c);
        const auto t=c.temps_ms;
        if(place>=HNH_JOUEURS)return;
        if(place!=c.hote) {
            if(!Proches(c,c.hote)){Annuler();return;}
            if(envoyee.attend && t-envoyee.instant>kDelai){++bilan.rejetes;Annuler();}
            if(complet){
                ++bilan.lots;bilan.recus+=lot.n;
                if(lot.n){
                    Rue ici{};
                    if(relever(ici)) Comparer(lot,ici,bilan);
                    else ++bilan.indispo;
                }
                Annuler();
            }
            if(envoyee.ordre && t-envoyee.instant<kPeriode)return;
            HnhEvenement q{};q.sorte=HNH_EV_MESSAGE;q.de=place;q.vers=c.hote;q.numero=kQuestion;
            if(!++suite)++suite;
            q.b=suite;
            envoyee={suite,t,envoyer(q)};
            if(envoyee.attend)++bilan.demandes;else ++bilan.rejetes;
            return;
        }
        bool travail=false;
        for(U j=0;j<HNH_JOUEURS;++j) {
            auto& q=requetes[j];
            if(q.attend && (t-q.instant>600u || !Proches(c,j)))q.attend=false;
            travail=travail||q.attend;
        }
        if(!travail || (lu && t-lecture<kLecture))return;
        lu=true;lecture=t;
        Rue rue{};
        if(!relever(rue)){
            for(auto& q:requetes)q.attend=false;
            ++bilan.indispo;return;
        }
        for(U j=0;j<HNH_JOUEURS;++j) {
            auto& q=requetes[j];
            if(!q.attend)continue;
            q.attend=false;
            Rue choix{};
            for(U k=0;k<rue.n && choix.n<kNombre;++k){
                const auto& v=rue.civils[k];
                if(Ecart2(v.position,Lire(c.etat[c.hote].pos))<=20.f*20.f &&
                   Ecart2(v.position,Lire(c.etat[j].pos))<=20.f*20.f)choix.Ajouter(v);
            }
            for(U i=0;i<choix.n || i==0;++i){
                HnhEvenement e{};e.sorte=HNH_EV_MESSAGE;e.vers=j;e.b=q.ordre;
                e.numero=kQuestion|128u|(choix.n<<4)|i;
                const auto& v=choix.civils[i];
                e.a=v.modele;e.pos[0]=v.position.x;e.pos[1]=v.position.y;e.pos[2]=v.position.z;
                if(!envoyer(e)){++bilan.rejetes;break;}
                if(choix.n)++bilan.emis;
                if(i+1u>=choix.n)++bilan.lots;
            }
        }
    }
};

#ifndef HNH_PASSANTS_SANS_JEU
inline bool Actif(){
    static const bool oui=[]{
        const char* valeur=std::getenv("HNH_PASSANTS_PROCHES");
        return valeur && valeur[0]=='1' && valeur[1]==0;
    }();
    return oui;
}
inline Session& Etat(){static Session s;return s;}

// Liste fermée de lectures du SDK, sur le fil du jeu et sur des références
// obtenues localement au même tour. Les champs du réseau n'entrent jamais
// dans un appel natif. Aucun ordre, création, déplacement ou changement d'IA.
inline bool Observer(const Contexte& c,Rue& rue) {
    namespace A=shvi::nativedb::all;
    static const bool disponible=[]{
        constexpr const char* noms[]={"DOES_ENTITY_EXIST","GET_ENTITY_COORDS","GET_ENTITY_MODEL",
            "IS_ENTITY_A_MISSION_ENTITY","IS_PED_A_PLAYER","IS_PED_HUMAN","IS_PED_DEAD_OR_DYING",
            "IS_PED_ON_FOOT","IS_PED_WALKING","IS_PED_FLEEING","IS_PED_ARMED","IS_PED_IN_MELEE_COMBAT",
            "IS_PED_IN_COMBAT","IS_PED_USING_ANY_SCENARIO","IS_PED_IN_GROUP","GET_ENTITY_POPULATION_TYPE"};
        for(auto n:noms)if(!shvi::native_exists(n))return false;
        return true;
    }();
    if(!disponible || !(c.moi.lo|c.moi.hi) || !A::DOES_ENTITY_EXIST(c.moi))return false;
    std::array<Ref,48> liste{};
    const int n=shvi::world_get_all(SHVI_ENTITY_PED,liste.data(),static_cast<int>(liste.size()));
    if(n<0)return false;
    const auto ici=Lire(c.etat[c.ma_place].pos);
    // Budget fixe même dans une foule. Un type de population différent de
    // l'ambiant attendu (5) donne zéro candidat, jamais une sélection élargie.
    U examen=0;
    for(int i=0;i<n && i<static_cast<int>(liste.size()) && examen<8u && rue.n<rue.civils.size();++i) {
        const auto p=liste[static_cast<U>(i)];
        if(Exclu(c,p) || !A::DOES_ENTITY_EXIST(p))continue;
        const auto pos=A::GET_ENTITY_COORDS(p,false);
        const Position v{pos.x,pos.y,pos.z};
        if(!Finie(v) || Ecart2(ici,v)>24.f*24.f || A::IS_ENTITY_A_MISSION_ENTITY(p) ||
           A::IS_PED_A_PLAYER(p) || A::GET_ENTITY_POPULATION_TYPE(p)!=5u)continue;
        ++examen;
        if(!A::IS_PED_HUMAN(p) || A::IS_PED_DEAD_OR_DYING(p,true) || !A::IS_PED_ON_FOOT(p) ||
           !A::IS_PED_WALKING(p) || A::IS_PED_FLEEING(p) || A::IS_PED_ARMED(p,7) ||
           A::IS_PED_IN_MELEE_COMBAT(p) || A::IS_PED_IN_COMBAT(p,c.moi) ||
           A::IS_PED_USING_ANY_SCENARIO(p,false) || A::IS_PED_IN_GROUP(p,false))continue;
        const auto modele=shvi::invoke<Id>(shvi::sdk::EngineHash("GET_ENTITY_MODEL"),p.lo,p.hi);
        bool connu=false;
        for(const auto& e:c.etat)if(modele==e.modele)connu=true;
        if(!connu)rue.Ajouter({modele,v});
    }
    return true;
}
inline void evenement(Contexte& c,const HnhEvenement& e){
    if(c.api && Actif())Etat().Recevoir(c,e);
}
inline void tout_retirer(Contexte&){Etat().Effacer();}
inline void tour(Contexte& c){
    if(!c.api || !c.api->envoyer_evenement || !Actif())return;
    auto& etat=Etat();
    etat.Avancer(c,[&](Rue& r){return Observer(c,r);},
        [&](const HnhEvenement& e){return c.api->envoyer_evenement(&e)==0;});
    if(c.temps_ms-etat.rapport>=10000u){
        const auto& b=etat.bilan;
        Noter("hnh_passants demandes=%u lots=%u emis=%u recus=%u lies=%u ambigus=%u rejetes=%u max_cm=%u indispo=%u",
              b.demandes,b.lots,b.emis,b.recus,b.lies,b.ambigus,b.rejetes,b.max_cm,b.indispo);
        etat.rapport=c.temps_ms;etat.bilan={};
    }
}
#endif
} // namespace hnh_online::passants
