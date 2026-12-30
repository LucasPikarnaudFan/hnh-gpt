// SPDX-License-Identifier: GPL-3.0-or-later
// Apparences du salon. Seul le personnage créé par pantins peut être habillé.
// La lecture seule suit ce qui est effectivement porté, même hors du créateur.
#pragma once
#include "hnh_online_style.hpp"
#include "hnh_online_pantins.hpp"
#include "trainer.hpp"
#include <algorithm>
#include <vector>
namespace hnh_online::style {
using namespace trainer::hnh;
using Ped=shvi_entity_ref;
inline int Case(U part) {
    if(!part) return -1;
    static const auto familles=[]{
        std::unordered_map<U,int> a;
        for(int i=1;i<CatalogueSession::kChamps;++i)
            for(auto p:CatalogueSession::Parties(i)) a.emplace(p,i);
        a.emplace(kGraisse,1);a.emplace(kMuscles,3);a.emplace(kTeinteSourcils,6);
        for(auto [mot,i]:std::initializer_list<std::pair<const char*,int>>{
              {"heads",0},{"brows",5},{"eyes",8},{"lashes",22},{"beard",23},{"beardcolor",24}})
            a.emplace(trainer::HashName32(mot),i);
        return a;
    }();
    const auto f=familles.find(part);
    return f==familles.end()?-1:f->second;
}
inline Tenue Relever(Mot modele,const std::vector<Look::Piece>& portees) {
    Tenue t{}; t.modele=modele;
    std::array<Mot,4> hauts{};
    unsigned n=0;
    for(const auto& p:portees) {
        if(!p.item) continue;
        if(p.part==kCorps){ t.corps=p.item;continue; }
        const int c=Case(p.part);
        if(c<0) continue;
        const Mot article=Paire(p.item,p.state);
        if(c==9) {
            if(n>=hauts.size()) return {}; // pas de tenue tronquée
            hauts[n++]=article;
        } else t.pieces[c]=article;
    }
    std::sort(hauts.begin(),hauts.begin()+n);
    if(n) t.pieces[9]=hauts[0];
    for(unsigned i=1;i<n;++i) t.pieces[24+i]=hauts[i];
    return t;
}
inline bool VisageCompatible(const Tenue& t) {
    const auto tete=Bas(t.pieces[0]), yeux=Bas(t.pieces[8]), cils=Bas(t.pieces[22]);
    if(t.corps!=kCorpsDeJason || !tete || !yeux || !cils) return false;
    if(tete==kVisageDeJason[0].item && yeux==kVisageDeJason[1].item && cils==kVisageDeJason[3].item) return true;
    for(const auto& v:kVisages)
        if((tete==v.tetes[0] || tete==v.tetes[1]) && yeux==v.yeux && cils==v.cils) return true;
    return false;
}
inline int Famille(int i) { return i>=25 ? 9 : i; }
inline int Groupe(int i) { return i==0 || i==5 || i==8 || i==22 ? 0 : Famille(i); }
inline bool Accessoire(int i) { return i==4 || i==7 || (i>=13 && i<=21); }
inline bool Compatible(int i,const Look::Item& article) {
    if(Case(article.part)!=Famille(i)) return false;
    if(i==1 || i==3)
        return Silhouette::Cran(i==1 ? Silhouette::Graisse : Silhouette::Muscles,article.item)!=Silhouette::kRien;
    return true;
}
// Validation de chaque famille dans le catalogue du PC qui affiche. Un article
// absent ou incompatible ne doit jamais provoquer une suppression sans remplaçant.
inline std::vector<Look::Swap> Preparer(const Look& look,const Tenue& cible,const Tenue& actuelle,bool& incomplet) {
    std::vector<Look::Swap> lot;
    if(!cible.corps || cible.corps!=actuelle.corps || cible.modele!=actuelle.modele) return lot;
    const auto& doit=cible.pieces;
    const auto& a=actuelle.pieces;
    for(int g=0;g<=24;++g) {
        if(Groupe(g)!=g) continue;
        bool meme=true,demande=false;
        for(int i=0;i<static_cast<int>(kCases);++i) if(Groupe(i)==g) {
            if(doit[i]!=a[i]) meme=false;
            demande|=doit[i]!=0;
        }
        // Un instantané incomplet ne déshabille ni le corps ni le visage.
        if(meme || (!demande && !Accessoire(g))) continue;
        if(g==0 && !VisageCompatible(cible)) { incomplet=true;continue; }
        if((g==23 || g==24) && cible.corps!=kCorpsDeJason) continue;
        std::vector<Look::Swap> groupe;
        std::vector<U> parties;
        bool ok=true;
        for(int i=0;i<static_cast<int>(kCases) && ok;++i) if(Groupe(i)==g && doit[i]){
            const U code=Bas(doit[i]);
            const auto* article=look.Trouver(code);
            if(!article || !Compatible(i,*article) || !Look::Connu(code) || !look.Convient(*article)
                 || std::find(parties.begin(),parties.end(),article->part)!=parties.end()){
                ok=false;break;
            }
            parties.push_back(article->part);
            if(a[i]==doit[i]) continue;
            const auto* ancien=look.Porte(article->part);
            U etat=Haut(doit[i]);
            if(!etat || !look.Accepte(*article,etat)) etat=look.EtatDe(code);
            if(ancien && ancien->item==code && ancien->state==etat) continue;
            groupe.push_back({article->part,ancien?ancien->item:0u,code,etat,g});
        }
        if(ok) for(const auto& p:look.LesPieces()) {
            const int c=Case(p.part);
            if(c<0 || Groupe(c)!=g || std::find(parties.begin(),parties.end(),p.part)!=parties.end()) continue;
            if(!Look::Connu(p.item) || !(Accessoire(g) || (g==9 && !parties.empty()))){ok=false;break;}
            groupe.push_back({p.part,p.item,0,0,g});
        }
        if(!ok){incomplet=true;continue;}
        lot.insert(lot.end(),groupe.begin(),groupe.end());
    }
    return lot;
}
inline bool Disponible() {
    for(const auto* n:{"HNH_LOOK_WORN","HNH_LOOK_ITEMS","HNH_LOOK_STATES","HNH_LOOK_TAGS",
                       "HNH_LOOK_LOAD","HNH_LOOK_READY","HNH_LOOK_PLACE","_0xF3C87E2F9F2FF6B1",
                       "_0xB50C7619AE6B8700","_0x015459341C6A1F83","_0x702229C7017811F7",
                       "_0x8D7FC24751107432","_0xB9548C32BD16DC09","IS_PED_DEAD_OR_DYING",
                       "DOES_ENTITY_EXIST","GET_ENTITY_MODEL"})
        if(!shvi::native_exists(n)) return false;
    return true;
}
struct Vue {
    Ped copie{};
    Tenue cible{};
    U essai=0;
    bool faite=false;
};
class Studio {
    // Une seule demande asynchrone pour toutes les répliques, avec un catalogue
    // commun. L'atelier local, le fichier de profil et les sauvegardes sont séparés.
    Salon salon_;
    Look atelier_;
    std::array<Vue,HNH_JOUEURS> vues_{};
    U charge_=kTous, prochain_=0, tentative_=0, catalogue_=0;
    bool verifie_=false, possible_=false, actif_=false;
    void Arreter() {
        atelier_.AbandonnerReplique();
        charge_=kTous;
    }
    bool Possible(const Contexte& c,U j) const {
        const auto& e=c.etat[j];
        const auto& r=salon_.amis[j];
        const auto ped=c.pantin[j];
        return j!=c.ma_place && r.complete && (c.presents&(1u<<j)) && c.frais[j] &&
            e.modele==r.lue.modele && (e.drapeaux&HNH_VIVANT) &&
            !(e.drapeaux&(HNH_ENTRE|HNH_SORT|HNH_TOMBE|HNH_EN_MISSION|HNH_PAUSE)) &&
            !e.vehicule && !c.assis[j] && trainer::Valid(ped) && !trainer::Same(ped,c.moi) &&
            trainer::Same(pantins::corps(j),ped) && pantins::A::DOES_ENTITY_EXIST(ped) &&
            !pantins::A::IS_PED_DEAD_OR_DYING(ped,true) && pantins::Modele(ped)==e.modele &&
            !pantins::EncoreAssis(ped);
    }
public:
    Studio(){
        atelier_.noter=atelier_.dire=[](const std::string&){};
    }
    void Oublier() {
        Arreter();
        salon_={};vues_={};actif_=false;verifie_=false;
    }
    void Recevoir(const Contexte& c,const HnhEvenement& e) {
        if(e.sorte!=HNH_EV_MESSAGE && e.sorte!=HNH_EV_DEPART && e.sorte!=HNH_EV_ARRIVEE) return;
        if(e.de>=HNH_JOUEURS || e.de==c.ma_place) return;
        if(salon_.place!=kTous && salon_.place!=c.ma_place) Oublier();
        if(e.sorte!=HNH_EV_MESSAGE){
            if(charge_==e.de) Arreter();
            vues_[e.de]={};
        }
        salon_.Recevoir(c.ma_place,c.presents,c.temps_ms,e);
    }
    void Tour(const Contexte& c,const HnhEtat& moi) {
        if(!c.api || !c.api->envoyer_evenement || c.ma_place>=HNH_JOUEURS) return;
        if(salon_.place!=kTous && salon_.place!=c.ma_place) Oublier();
        const auto t=c.temps_ms;
        if(!verifie_){possible_=Disponible();verifie_=true;}
        if(!possible_) return;
        if(salon_.Relire(c.ma_place,c.presents,t) && moi.modele && (moi.drapeaux&HNH_VIVANT) &&
                !(moi.drapeaux&(HNH_ENTRE|HNH_SORT|HNH_EN_MISSION|HNH_PAUSE)) &&
                trainer::Valid(c.moi) && pantins::A::DOES_ENTITY_EXIST(c.moi) && pantins::Modele(c.moi)==moi.modele) {
            const auto tenue=Relever(moi.modele,Look::Porter(c.moi));
            if(salon_.Montrer(tenue,t,[&](const auto& e){return c.api->envoyer_evenement(&e);}))
                Noter("hnh_style envoi=1");
        }
        const bool pause=(moi.drapeaux&(HNH_EN_MISSION|HNH_PAUSE))!=0 || !(moi.drapeaux&HNH_VIVANT);
        if(charge_!=kTous) {
            const auto j=charge_;
            auto& v=vues_[j];
            if(pause || !trainer::Same(c.pantin[j],v.copie) || v.cible!=salon_.amis[j].lue || !Possible(c,j)) {
                Arreter();v={};
            } else {
                atelier_.Suite(v.copie,t);
                if(!atelier_.EnCours()) charge_=kTous;
            }
            return;
        }
        if(pause || (actif_ && t-tentative_<350u)) return;
        for(U i=0;i<HNH_JOUEURS;++i) {
            const auto j=(prochain_+i)%HNH_JOUEURS;
            auto& v=vues_[j];
            const auto& r=salon_.amis[j];
            if(!r.complete || !c.frais[j] || !trainer::Valid(c.pantin[j])) continue;
            const bool meme=trainer::Same(v.copie,c.pantin[j]) && r.lue==v.cible;
            if(meme && t-v.essai<(v.faite?10000u:5000u)) continue;
            if(!Possible(c,j)) continue;
            actif_=true;tentative_=t;prochain_=(j+1)%HNH_JOUEURS;
            v={c.pantin[j],r.lue,t,false};
            const auto deja=Relever(r.lue.modele,Look::Porter(v.copie));
            if(deja==r.lue){v.faite=true;return;}
            if(!deja.corps || deja.corps!=r.lue.corps) return;
            const bool relire=atelier_.Tout().empty() || (meme && t-catalogue_>=15000u);
            if(!atelier_.LireReplique(v.copie,relire)) return;
            if(relire) catalogue_=t;
            bool manque=false;
            auto lot=Preparer(atelier_,v.cible,Relever(r.lue.modele,atelier_.LesPieces()),manque);
            if(lot.empty()){v.faite=!manque;return;}
            charge_=j;
            atelier_.Ensemble(v.copie,t,std::move(lot),[this,j,manque](bool stop,const auto& refus){
                vues_[j].faite=!stop && refus.empty() && !manque;
                Noter("hnh_style pose=%u incomplet=%u",!stop && refus.empty()?1u:0u,vues_[j].faite?0u:1u);
            });
            if(!atelier_.EnCours()) charge_=kTous;
            return;
        }
    }
};
} // namespace hnh_online::style
