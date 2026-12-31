// SPDX-License-Identifier: GPL-3.0-or-later
// Apparences du salon. Seul le personnage créé par pantins peut être habillé.
// La lecture seule suit ce qui est effectivement porté, même hors du créateur.
#pragma once
#include "hnh_online_style.hpp"
#include "hnh_online_pantins.hpp"
#include "trainer.hpp"
#include <algorithm>
#include <cstdlib>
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
// Certains avatars de même modèle naissent avec une variante de corps.
// Comparer les deux fiches du catalogue local. Aucune valeur reçue du
// réseau n'est utilisée directement pour interroger les étiquettes.
inline U CategorieCorps(const Look& look,U corps) {
    const auto* fiche=corps?look.Trouver(corps):nullptr;
    if(!fiche || fiche->part!=kCorps || !Look::Connu(fiche->item) ||
       !shvi::native_exists("HNH_LOOK_TAGS")) return 0;
    Look::Tag tags[64]{};
    const int n=shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_LOOK_TAGS"),
        fiche->item,reinterpret_cast<std::uintptr_t>(tags),64);
    if(n<=0 || n>64) return 0;
    U valeur=0;
    for(int i=0;i<n;++i) if(tags[i].type==garde::kSexe) {
        const auto v=tags[i].value;
        if((v!=garde::kHomme && v!=garde::kFemme) || (valeur && valeur!=v))return 0;
        valeur=v;
    }
    return valeur;
}
inline bool VestiaireCommun(const Look& look,const Tenue& cible,const Tenue& actuelle) {
    if(!cible.modele || cible.modele!=actuelle.modele || !cible.corps || !actuelle.corps ||
       cible.corps==actuelle.corps || !look.RepliqueComplete()) return false;
    const auto* porte=look.Porte(kCorps);
    if(!porte || porte->item!=actuelle.corps)return false;
    const U categorie=CategorieCorps(look,actuelle.corps);
    return categorie && categorie==CategorieCorps(look,cible.corps);
}
// Validation de chaque famille dans le catalogue du PC qui affiche. Un article
// absent ou incompatible ne doit jamais provoquer une suppression sans remplaçant.
// `refuses` : un bit par groupe de pièces que ce PC ne peut pas montrer. Ni article, ni couleur, ni joueur.
inline std::vector<Look::Swap> Preparer(const Look& look,const Tenue& cible,const Tenue& actuelle,bool& incomplet,U* refuses=nullptr) {
    std::vector<Look::Swap> lot;
    const auto refuser=[&](int g){incomplet=true;if(refuses)*refuses|=1u<<g;};
    if(!cible.corps || !actuelle.corps || !cible.modele || cible.modele!=actuelle.modele) return lot;
    const bool partiel=cible.corps!=actuelle.corps;
    if(partiel) {
        incomplet=true;
        if(!VestiaireCommun(look,cible,actuelle))return lot;
    }
    const auto& doit=cible.pieces;
    const auto& a=actuelle.pieces;
    for(int g=0;g<=24;++g) {
        if(Groupe(g)!=g) continue;
        // Corps distincts : aucun échange de peau, visage, coiffure ou
        // morphologie. Seuls les vêtements et les accessoires sont éligibles.
        const bool etranger=partiel && !Accessoire(g) && g!=9 && g!=10 && g!=11;
        bool meme=true,demande=false;
        for(int i=0;i<static_cast<int>(kCases);++i) if(Groupe(i)==g) {
            if(doit[i]!=a[i]) meme=false;
            demande|=doit[i]!=0;
        }
        // Un instantané incomplet ne déshabille ni le corps ni le visage.
        if(meme || (!demande && !Accessoire(g))) continue;
        if(etranger || (g==0 && !VisageCompatible(cible))) { refuser(g);continue; }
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
            if(partiel && (!ancien || !Look::Connu(ancien->item))) {ok=false;break;}
            U etat=Haut(doit[i]);
            if(!etat || !look.Accepte(*article,etat)) etat=look.EtatDe(code);
            if(ancien && ancien->item==code && ancien->state==etat) continue;
            groupe.push_back({article->part,ancien?ancien->item:0u,code,etat,g});
        }
        if(ok) for(const auto& p:look.LesPieces()) {
            const int c=Case(p.part);
            if(c<0 || Groupe(c)!=g || std::find(parties.begin(),parties.end(),p.part)!=parties.end()) continue;
            if(partiel || !Look::Connu(p.item) || !(Accessoire(g) || (g==9 && !parties.empty()))){ok=false;break;}
            groupe.push_back({p.part,p.item,0,0,g});
        }
        if(!ok){refuser(g);continue;}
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
inline bool Afficher() {
    const char* v=std::getenv("HNH_STYLE_REPLIQUES");
    return !v || (v[0]=='1' && !v[1]);
}
inline bool AUnePorte(const Contexte& c,U place,const HnhEtat& e) {
    return e.vehicule || c.assis[place] || (e.drapeaux&(HNH_ENTRE|HNH_SORT));
}
inline float DistanceCarree(const HnhEtat& a,const HnhEtat& b) {
    float distance=0;
    for(unsigned i=0;i<3;++i){const float d=a.pos[i]-b.pos[i];distance+=d*d;}
    return distance;
}
// Les états partagés suffisent : ne jamais interroger un véhicule du monde
// pour décider si une tenue peut être chargée.
inline const char* Transition(const Contexte& c,U j,const HnhEtat& moi) {
    const auto& e=c.etat[j];
    if(!c.frais[j] || !(c.presents&(1u<<j)) || !(e.drapeaux&HNH_VIVANT) ||
       (e.drapeaux&(HNH_PAUSE|HNH_SAUTE|HNH_NAGE|HNH_TOMBE|HNH_TIRE|HNH_RECHARGE|HNH_FRAPPE)) ||
       !(DistanceCarree(e,moi)<120.f*120.f)) return "etat";
    if(e.drapeaux&HNH_EN_MISSION) return "mission";
    if(AUnePorte(c,j,e) || pantins::g.corps[j].m.transition || pantins::g.corps[j].m.transfert) return "vehicule";
    for(U k=0;k<HNH_JOUEURS;++k) {
        if(j==k || k==c.ma_place || !c.frais[k] || !(c.presents&(1u<<k))) continue;
        if(AUnePorte(c,k,c.etat[k]) && DistanceCarree(e,c.etat[k])<=64.f) return "vehicule";
    }
    return nullptr;
}
struct Vue {
    Ped copie{};
    Tenue cible{};
    U essai=0;
    bool faite=false;
    // Vérifications de suite où tout ce que ce PC peut montrer était déjà porté. Recommencer toutes les cinq secondes n'y changeait rien.
    U calmes=0;
    U Attente() const { return faite?10000u:!calmes?5000u:calmes==1?15000u:60000u; }
};
class Studio {
    // Une seule demande asynchrone pour toutes les répliques, avec un catalogue
    // commun. L'atelier local, le fichier de profil et les sauvegardes sont séparés.
    Salon salon_;
    Look atelier_;
    std::array<Vue,HNH_JOUEURS> vues_{};
    U charge_=kTous, prochain_=0, tentative_=0, catalogue_=0;
    bool verifie_=false, possible_=false, actif_=false,lecture_=false;
    std::array<Stabilite,HNH_JOUEURS> stables_{};
    U retenue_=0,recu_=0;
    Ped localLu_{};
    U lectureSeul_=0;
    bool retenu_=false,reception_=false;
    void Retenir(U t,const char* raison) {
        if(retenu_ && t-retenue_<3000u) return;
        retenue_=t;retenu_=true;
        Noter("hnh_style retenue=%s",raison);
    }
    void Arreter() {
        if(charge_!=kTous) Noter("hnh_style annule=1");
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
            // Poser une tenue lit des morceaux qu'un personnage simplifie au loin n'a plus : elle attend qu'il soit entier.
            !pantins::g.corps[j].loin && tables::Entier(ped,DistanceCarree(e,c.etat[c.ma_place])<=80.f*80.f) &&
            !pantins::OccupeParUnePorte(ped) && pantins::A::DOES_ENTITY_EXIST(c.moi) &&
            !pantins::OccupeParUnePorte(c.moi);
    }
public:
    bool Habillage() const { return charge_!=kTous; }
    Studio(){
        atelier_.noter=atelier_.dire=[](const std::string&){};
    }
    void Oublier() {
        Arreter();
        localLu_={};lectureSeul_=0;
        salon_={};vues_={};stables_={};actif_=verifie_=retenu_=reception_=false;
    }
    void Recevoir(const Contexte& c,const HnhEvenement& e) {
        if(e.sorte!=HNH_EV_MESSAGE && e.sorte!=HNH_EV_DEPART && e.sorte!=HNH_EV_ARRIVEE) return;
        if(e.de>=HNH_JOUEURS || e.de==c.ma_place) return;
        if(salon_.place!=kTous && salon_.place!=c.ma_place) Oublier();
        if(e.sorte!=HNH_EV_MESSAGE){
            if(charge_==e.de) Arreter();
            vues_[e.de]={};stables_[e.de]={};
        }
        const auto& r=salon_.amis[e.de];
        const bool recu=r.complete;
        const auto avant=r.acceptee;
        const U avantRetour=salon_.retours;
        salon_.Recevoir(c.ma_place,c.presents,c.temps_ms,e);
        if(salon_.retours & ~avantRetour) Noter("hnh_style confirme=1");
        if(r.complete && (!recu || r.acceptee!=avant) && (!reception_ || c.temps_ms-recu_>=500u)) {
            reception_=true;recu_=c.temps_ms;
            Noter("hnh_style recu=1");
        }
    }
    void Tour(const Contexte& c,const HnhEtat& moi) {
        if(!c.api || !c.api->envoyer_evenement || c.ma_place>=HNH_JOUEURS) return;
        if(salon_.place!=kTous && salon_.place!=c.ma_place) Oublier();
        const auto t=c.temps_ms;
        if(!verifie_){
            lecture_=shvi::native_exists("HNH_LOOK_WORN") && shvi::native_exists("GET_ENTITY_MODEL") &&
                     shvi::native_exists("DOES_ENTITY_EXIST") && shvi::native_exists("IS_PED_DEAD_OR_DYING");
            possible_=lecture_ && Afficher() && Disponible();
            verifie_=true;
            Noter("hnh_style activation=%u lecture=%u",possible_?1u:0u,lecture_?1u:0u);
        }
        const bool lire=salon_.Relire(c.ma_place,c.presents,t);
        if(!lecture_) return;
        const bool local=trainer::Valid(c.moi) && moi.modele && (moi.drapeaux&HNH_VIVANT) &&
            !(moi.drapeaux&(HNH_SAUTE|HNH_TOMBE|HNH_NAGE|HNH_TIRE|HNH_RECHARGE|HNH_FRAPPE|HNH_EN_MISSION|HNH_PAUSE)) &&
            !AUnePorte(c,c.ma_place,moi);
        if(!local) stables_[c.ma_place]={};
        const bool stable=local && stables_[c.ma_place].Suivre(c.moi.lo,c.moi.hi,moi,t,2000u);
        if(!trainer::Same(localLu_,c.moi) || (salon_.vue.modele && salon_.vue.modele!=moi.modele)) {
            localLu_=c.moi;
            salon_.vue={};salon_.confirmee={};salon_.echantillon=false;
            salon_.demande=true;
        }
        // Un ami qui rejoint alors qu'on roule peut recevoir la dernière tenue
        // vérifiée. Aucune lecture de pièce en voiture ni pendant une transition.
        const bool seul=!salon_.presents && stable && t-lectureSeul_>=(salon_.confirmee.modele?5000u:kLecture);
        if(seul) lectureSeul_=t;
        if(lire && !stable && moi.vehicule && (moi.drapeaux&HNH_VIVANT) &&
           !(moi.drapeaux&(HNH_EN_MISSION|HNH_PAUSE|HNH_ENTRE|HNH_SORT)) &&
           salon_.Rappeler(moi.modele,t,[&](const auto& e){return c.api->envoyer_evenement(&e);}))
            Noter("hnh_style envoi=1");
        if((lire || seul) && stable && pantins::A::DOES_ENTITY_EXIST(c.moi) &&
                !pantins::A::IS_PED_DEAD_OR_DYING(c.moi,true) && pantins::Modele(c.moi)==moi.modele &&
                !pantins::OccupeParUnePorte(c.moi)) {
            const auto tenue=Relever(moi.modele,Look::Porter(c.moi));
            if(salon_.Montrer(tenue,t,[&](const auto& e){return c.api->envoyer_evenement(&e);}))
                Noter("hnh_style envoi=1");
        }
        // Interrupteur local : aucune consultation ni modification native
        // d'une copie. Les tenues reçues et l'envoi local restent opérationnels.
        if(!possible_) return;
        std::array<bool,HNH_JOUEURS> pret{};
        for(U j=0;j<HNH_JOUEURS;++j) {
            if(j==c.ma_place) continue;
            const auto ped=c.pantin[j];
            const auto& r=salon_.amis[j];
            const char* raison=Transition(c,j,moi);
            if(!local) raison="local";
            else if(!trainer::Valid(ped) || trainer::Same(ped,c.moi) || !trainer::Same(ped,pantins::corps(j)) ||
                    (r.complete && r.lue.modele!=c.etat[j].modele)) raison="modele";
            if(raison) stables_[j]={};
            else pret[j]=stables_[j].Suivre(ped.lo,ped.hi,c.etat[j],t,4000u) && stable;
            if(r.complete && !pret[j] && !vues_[j].faite && !vues_[j].calmes) Retenir(t,raison?raison:"stabilisation");
        }
        if(charge_!=kTous) {
            const auto j=charge_;
            auto& v=vues_[j];
            if(!pret[j] || !trainer::Same(c.pantin[j],v.copie) || v.cible!=salon_.amis[j].lue || !Possible(c,j)) {
                // La portière peut être animée ici avant l'annonce réseau.
                // Repartir d'une fenêtre de stabilité complète après annulation.
                stables_[j]={};
                Arreter();v={};
            } else {
                atelier_.Suite(v.copie,t);
                if(!atelier_.EnCours()) {
                    charge_=kTous;
                    if(v.faite) salon_.Acquitter(j,v.cible,t,[&](const auto& e){return c.api->envoyer_evenement(&e);});
                }
            }
            return;
        }
        if(!stable || (actif_ && t-tentative_<750u)) return;
        for(U i=0;i<HNH_JOUEURS;++i) {
            const auto j=(prochain_+i)%HNH_JOUEURS;
            auto& v=vues_[j];
            const auto& r=salon_.amis[j];
            if(!r.complete || !pret[j]) continue;
            const bool meme=trainer::Same(v.copie,c.pantin[j]) && r.lue==v.cible;
            if(meme && t-v.essai<v.Attente()) continue;
            if(!Possible(c,j)){stables_[j]={};Retenir(t,"etat");continue;}
            actif_=true;tentative_=t;prochain_=(j+1)%HNH_JOUEURS;
            const U calmes=meme?v.calmes:0u;
            v={c.pantin[j],r.lue,t,false,0u};
            Noter("hnh_style preparation=1");
            const auto deja=Relever(r.lue.modele,Look::Porter(v.copie));
            if(deja==r.lue){
                v.faite=true;
                salon_.Acquitter(j,deja,t,[&](const auto& e){return c.api->envoyer_evenement(&e);});
                Noter("hnh_style identique=1");return;
            }
            if(!deja.corps){Noter("hnh_style diagnostic=absent");Retenir(t,"corps");return;}
            const bool relire=atelier_.Tout().empty() || (meme && t-catalogue_>=15000u);
            if(!atelier_.LireReplique(v.copie,relire)){Retenir(t,"catalogue");return;}
            if(Relever(r.lue.modele,atelier_.LesPieces())!=deja){
                Noter("hnh_style diagnostic=instable");Retenir(t,"corps");return;
            }
            if(relire) catalogue_=t;
            bool manque=false;
            U refuses=0;
            auto lot=Preparer(atelier_,v.cible,deja,manque,&refuses);
            if(lot.empty() && atelier_.RepliqueComplete()) {
                // Rien de plus à poser : les pièces compatibles sont déjà sur elle. Le dire une fois par réplique et par tenue.
                v.calmes=std::min(calmes+1u,3u);
                if(!calmes) Noter("hnh_style1159 etat=partiel corps=%s refuses=%07x",deja.corps==v.cible.corps?"egal":"different",refuses);
            }
            if(deja.corps!=v.cible.corps) {
                if(lot.empty()){Noter("hnh_style diagnostic=different");Retenir(t,"corps");return;}
                Noter("hnh_style diagnostic=partiel");
            }
            if(lot.empty()){v.faite=false;Retenir(t,"catalogue");return;}
            if(!Possible(c,j)){stables_[j]={};Retenir(t,"etat");return;}
            charge_=j;
            // Une préparation peut constater que la tenue est déjà identique.
            // Distinguer cette simple lecture de la pose effectivement lancée.
            Noter("hnh_style chargement=1");
            atelier_.Ensemble(v.copie,t,std::move(lot),[this,j,manque](bool stop,const auto& refus){
                auto& vue=vues_[j];
                // Le succès de la transaction ne garantit pas que le moteur
                // a conservé exactement les états et couleurs demandés.
                vue.faite=!stop && refus.empty() && !manque && atelier_.RepliqueComplete() &&
                    Relever(vue.cible.modele,atelier_.LesPieces())==vue.cible;
                Noter("hnh_style pose=%u incomplet=%u",!stop && refus.empty()?1u:0u,vues_[j].faite?0u:1u);
            });
            if(!atelier_.EnCours()) {
                charge_=kTous;
                if(v.faite) salon_.Acquitter(j,v.cible,t,[&](const auto& e){return c.api->envoyer_evenement(&e);});
            }
            return;
        }
    }
};
} // namespace hnh_online::style
