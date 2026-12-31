// SPDX-License-Identifier: GPL-3.0-or-later
// Une flèche est la position réseau. Une réplique doit aussi exister au bon endroit.
#pragma once
#include "hnh_online_pantins.hpp"
#include <array>
namespace hnh_online::visibilite {
using U=std::uint32_t;
enum class Etat { Rien, Ok, Masque, Transparent, Ecart, Rendre, Reprendre };
struct Observation {
    Etat dernier=Etat::Rien;
    U debut=0,precedent=0;
    float meilleur=0;
    Etat Lire(U t,bool visible,int alpha,float distance,float hauteur,bool bouge) {
        const auto motif=(!visible?Etat::Masque:alpha==0?Etat::Transparent:
            (distance>=9.f || hauteur>=3.5f)?Etat::Ecart:distance<=2.5f?Etat::Ok:Etat::Rien);
        if(motif!=dernier || t-precedent>1050u || (motif==Etat::Ecart && (bouge || distance+.6f<meilleur))) {
            dernier=motif;debut=t;meilleur=distance;
        }
        precedent=t;
        if((motif==Etat::Masque || motif==Etat::Transparent) && t-debut>=2000u) return Etat::Rendre;
        if(motif==Etat::Ecart && !bouge && t-debut>=6000u) return Etat::Reprendre;
        return motif;
    }
};
struct Controle {
    Observation obs{};
    pantins::Ref ped{};
    U lu=0,derniereNote=0,retabli=0,reprise=0;
    bool lecture=false,aRetabli=false,aRepris=false,note=false;
    const char* message=nullptr;
    void Signaler(U t,const char* mot) {
        if(note && ((message==mot && t-derniereNote<30000u) || t-derniereNote<500u))return;
        Noter("hnh_visible etat=%s",mot);
        note=true;derniereNote=t;message=mot;
    }
};
struct Suivi {
    std::array<Controle,HNH_JOUEURS> suivis{};
    void Tour(Contexte& c,bool habillage,decltype(&::hnh_online_age_etat_ms) age) {
        namespace P=pantins;
        namespace A=shvi::nativedb::all;
        if(!ModeStable() || c.ma_place>=HNH_JOUEURS || !age) return;
        const auto t=c.temps_ms;
        const auto& moi=c.etat[c.ma_place];
        constexpr U interdits=HNH_SAUTE|HNH_TOMBE|HNH_NAGE|HNH_VISE|HNH_TIRE|HNH_FRAPPE|HNH_RECHARGE|
                              HNH_ENTRE|HNH_SORT|HNH_EN_MISSION|HNH_PAUSE;
        for(U j=0;j<HNH_JOUEURS;++j) {
            auto& s=suivis[j];
            if(j==c.ma_place || !(c.presents&(1u<<j))){s={};continue;}
            auto& p=P::g.corps[j];
            const auto& e=c.etat[j];
            if(habillage || !P::RepliqueAPied(c,j,p,e) || !(moi.drapeaux&HNH_VIVANT) ||
               ((moi.drapeaux|e.drapeaux)&interdits) || moi.vehicule || c.assis[c.ma_place] ||
               p.modele!=p.annonce || t-p.depuis<2000u ||
               P::Loin(moi.pos,e.pos)>90.f) {s.obs={};continue;}
            // Le rendu peut dépasser les 30 Hz de lecture locale. Une image
            // intermédiaire ne confirme ni n'interrompt l'observation en cours.
            if(moi.temps_ms!=t) continue;
            if(s.lecture && t-s.lu<500u) continue;
            s.lecture=true;s.lu=t;
            if(!P::Meme(s.ped,p.ped)){s.obs={};s.ped=p.ped;}
            const U source=age(j);
            if(source==0xffffffffu || (source&(1u<<25)) || (source&0xffffffu)>450u ||
               !P::La("IS_ENTITY_VISIBLE") || !P::La("GET_ENTITY_ALPHA") ||
               !A::DOES_ENTITY_EXIST(c.moi) || !A::DOES_ENTITY_EXIST(p.ped) ||
               P::Modele(p.ped)!=p.modele || P::DejaPris(p.ped,&p) ||
               A::IS_PED_DEAD_OR_DYING(p.ped,true) || P::OccupeParUnePorte(p.ped) ||
               P::OccupeParUnePorte(c.moi)){s.obs={};continue;}
            const auto ici=A::GET_ENTITY_COORDS(p.ped,false);
            const float reel[3]={ici.x,ici.y,ici.z};
            const float ecart=P::Loin(e.pos,reel);
            if(!std::isfinite(ecart) || (ici.x==0.f && ici.y==0.f && ici.z==0.f)){s.obs={};continue;}
            const bool visible=A::IS_ENTITY_VISIBLE(p.ped);
            const int alpha=A::GET_ENTITY_ALPHA(p.ped);
            if(alpha<0 || alpha>255){s.obs={};continue;}
            const bool bouge=std::abs(e.vitesse[0])+std::abs(e.vitesse[1])+std::abs(e.vitesse[2])>.65f;
            const auto decision=s.obs.Lire(t,visible,alpha,ecart,std::abs(ici.z-e.pos[2]),bouge);
            switch(decision) {
                case Etat::Ok:s.Signaler(t,"verifie");break;
                case Etat::Masque:s.Signaler(t,"masque");break;
                case Etat::Transparent:s.Signaler(t,"transparent");break;
                case Etat::Ecart:s.Signaler(t,"ecart");break;
                case Etat::Rendre:
                    if(s.aRetabli && t-s.retabli<15000u)break;
                    if(!visible && P::La("SET_ENTITY_VISIBLE")) A::SET_ENTITY_VISIBLE(p.ped,true);
                    else if(visible && alpha==0 && P::La("RESET_ENTITY_ALPHA")) A::RESET_ENTITY_ALPHA(p.ped);
                    else {s.Signaler(t,"bloque");break;}
                    s.aRetabli=true;s.retabli=t;s.obs={};s.Signaler(t,"retabli");
                    break;
                case Etat::Reprendre:
                    // Ecart persistant vers une cible immobile. Repasser par le
                    // cycle normal de création. Jamais d'écriture de coordonnées.
                    if((s.aRepris && t-s.reprise<60000u) || P::Meme(A::PLAYER_PED_ID(),p.ped) ||
                       !A::DOES_ENTITY_EXIST(p.ped) || P::Modele(p.ped)!=p.modele ||
                       P::OccupeParUnePorte(p.ped)) {s.Signaler(t,"bloque");break;}
                    s.aRepris=true;s.reprise=t;s.obs={};s.Signaler(t,"reprise");
                    P::Retirer(p);c.pantin[j]={};P::Plus_tard(p,t,500);
                    break;
                default:break;
            }
        }
    }
};
} // namespace hnh_online::visibilite
