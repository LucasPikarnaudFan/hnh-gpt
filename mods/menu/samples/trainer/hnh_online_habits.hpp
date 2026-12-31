// SPDX-License-Identifier: GPL-3.0-or-later
// Chacun vu par les autres comme il se voit. Seul le personnage créé par pantins peut être habillé.
// La lecture seule suit ce qui est effectivement porté, même hors du créateur, à pied comme au volant.
//
// La copie d'un ami naît avec le corps et les habits que ce jeu lui donne. Jusqu'à la 1.16.1, un corps différent faisait tout refuser : aucune tenue
// complète en 53 minutes le 31 décembre. Ici la copie prend d'abord SON corps, dans le même lot que tout le reste. Lu dans le programme : poser une
// tenue ne demande ni d'être à pied, ni d'être immobile ; il faut un personnage entier (à moins de 72 m) et deux lots espacés, rien d'autre.
#pragma once
#include "hnh_online_style.hpp"
#include "hnh_online_pantins.hpp"
#include "trainer.hpp"
#include <algorithm>
#include <cmath>
#include <cstdlib>
#include <cstring>
#include <string>
#include <unordered_map>
#include <vector>
namespace hnh_online::style {
using namespace trainer::hnh;
using Ped=shvi_entity_ref;
static_assert(kPartieCorps==kCorps);
// La famille d'une partie, pour le bilan et pour changer ensemble ce qui va ensemble. -1 : une partie sans nom, seule dans son groupe.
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
        for(const char* mot:{"dress","dresses","suit","swimwear","undershirt","bra","gilets","vest","vests"}) a.emplace(trainer::HashName32(mot),9);
        a.emplace(trainer::HashName32("underwear"),10);
        return a;
    }();
    const auto f=familles.find(part);
    return f==familles.end()?-1:f->second;
}
inline bool DuVisage(int c) { return c==0 || c==5 || c==8 || c==22; }
inline bool Accessoire(int c) { return c==4 || c==7 || (c>=13 && c<=21); }
inline bool Habit(int c) { return c==9 || c==10 || c==11 || Accessoire(c); }
// Chapeau, lunettes, boucles d'oreilles : leur place se règle sur la tête. Le 31 décembre, sur l'écran d'un ami, une casquette était dessinée à la taille,
// au travers du corps ; la seule tenue que son PC avait montrée l'était sur un autre corps que le sien. Cause pas prouvée : sans son corps, la copie garde
// ce qu'elle a sur la tête.
inline bool SurLaTete(int c) { return c==7 || c==13 || c==17; }
// Ce que couvre cet habit : un bit par famille. Une robe, c'est le haut et le bas.
inline U Couvre(U partie) {
    static const U kDUnePiece[]={trainer::HashName32("dress"),trainer::HashName32("dresses"),trainer::HashName32("suit"),trainer::HashName32("swimwear")};
    const int c=Case(partie);
    if(std::find(std::begin(kDUnePiece),std::end(kDUnePiece),partie)!=std::end(kDUnePiece)) return 1u<<9|1u<<10;
    return c==9 || c==10 || c==11 ? 1u<<c : 0u;
}
inline bool DeLaCarrure(U partie) { return DuCorps(partie) || partie==kPeauHaut || partie==kPeauBas; }
// Un bit par famille, comme le bilan les lit : 1 la corpulence (le corps et sa peau avec), 27 une partie sans nom.
inline int Bit(U partie) { const int c=Case(partie);return c>=0 ? c : DeLaCarrure(partie) ? 1 : 27; }
// Ce que le jeu doit prendre ou refuser d'un bloc : la carrure et ses curseurs, une tête avec ses yeux, un haut avec celui qu'il remplace.
inline int Groupe(U partie,int seule) {
    const int c=Case(partie);
    return DeLaCarrure(partie) ? 1 : DuVisage(c) ? 0 : c<0 ? 100+seule : c;
}
inline Tenue Relever(Mot modele,const std::vector<Look::Piece>& portees) {
    Tenue t{};
    if(portees.size()>kPlaces) return t; // jamais une tenue tronquée
    t.modele=modele;
    for(const auto& p:portees) if(p.item) t.pieces[t.nombre++]={p.item,p.state,p.part,0u};
    return t;
}
// Le corps, la graisse et les muscles règlent les mêmes formes, et la dernière pièce rangée gagne : leur ordre se voit.
inline std::vector<U> OrdreDuCorps(const Tenue& t) {
    std::vector<U> l;
    for(const auto& a:t) if(DuCorps(a.partie)) l.push_back(a.partie);
    return l;
}
// Combien de pièces ne sont pas comme sur lui, manquantes et en trop comprises. Une peau ou des dents en plus ne s'enlèvent pas : elles ne comptent pas.
inline U Ecart(const Tenue& lui,const Tenue& copie) {
    U n=0;
    for(const auto& a:lui) {const auto* b=copie.Dans(a.partie);n+=!b || !(*b==a);}
    for(const auto& b:copie) n+=!lui.Dans(b.partie) && !Look::Vitale(b.partie);
    return n;
}
inline bool Pareille(const Tenue& lui,const Tenue& copie) {
    return lui.modele && lui.modele==copie.modele && !Ecart(lui,copie) && OrdreDuCorps(lui)==OrdreDuCorps(copie);
}
// ------------------------------------------------------------- la plus proche, quand ce PC n'a pas la pièce
// Deux demi-mots : le style et la couleur d'un article ; pour une teinte, sa famille et son numéro. 0 : rien à en dire.
inline U Abrege(U v) { return (v^v>>16)&0xFFFFu; }
inline U Decrire(const Look& look,const Look::Item& i) {
    const auto dites=look.LesDites(i);
    if(garde::PartieDeTeinte(i.part)) {
        const auto* t=garde::LaTeinte(garde::Teinte(i.part,dites));
        return t ? (t->famille+1u)|((t->numero+1u)<<16) : 0u;
    }
    return Abrege(garde::Valeur(dites,garde::kStyle))|(Abrege(garde::Valeur(dites,garde::kCouleur))<<16);
}
inline int Ressemblance(U partie,U a,U b) {
    if(!a || !b) return 0;
    const bool un=(a&0xFFFFu) && (a&0xFFFFu)==(b&0xFFFFu);
    if(garde::PartieDeTeinte(partie)) return un ? 100-std::min(50,std::abs(static_cast<int>(a>>16)-static_cast<int>(b>>16))) : 0;
    return (un?4:0)+((a>>16) && a>>16==b>>16 ? 2 : 0);
}
// Les autres se remplacent par leur voisine (graisse, muscles), en entier (visage), ou restent celles de la copie : rien à en dire.
inline bool SeDecrit(U partie) { const int c=Case(partie);return c>=0 && !DuVisage(c) && !DeLaCarrure(partie); }
inline bool Connue(const Look& look,U item) { return look.Trouver(item) && Look::Connu(item); }
// Le même genre de pièce, du même style puis de la même couleur ; à égalité, celle que la copie porte déjà. 0 : garder ce qu'elle a.
inline U Remplacante(const Look& look,const Article& a) {
    if(a.partie==kGraisse || a.partie==kMuscles) {  // des crans rangés : celui d'à côté
        const int k=a.partie==kGraisse?Silhouette::Graisse:Silhouette::Muscles, cran=Silhouette::Cran(k,a.item);
        if(cran!=Silhouette::kRien) for(int d=1;d<=20;++d) for(int voisin:{cran-d,cran+d})
            if(voisin>=Silhouette::Bas(k) && voisin<=Silhouette::Haut(k) && Connue(look,Silhouette::PieceDe(k,voisin))) return Silhouette::PieceDe(k,voisin);
        return 0;
    }
    const auto* porte=look.Porte(a.partie);
    if(!SeDecrit(a.partie) || (!a.mots && porte)) return 0;
    std::vector<std::pair<int,U>> l;
    for(const auto& i:look.QuiLuiVont(a.partie))
        l.emplace_back(-2*Ressemblance(a.partie,a.mots,Decrire(look,i))-(porte && porte->item==i.item),i.item);
    std::sort(l.begin(),l.end());
    for(const auto& [note,item]:l) if(Look::Connu(item)) return item;
    return 0;
}
// Une tête ne va qu'avec ses yeux. Ce PC a peut-être l'autre version de la même personne.
inline U AutreTete(U tete) {
    for(const auto& v:kVisages) {
        if(v.tetes[0]==tete) return v.tetes[1];
        if(v.tetes[1]==tete) return v.tetes[0];
    }
    return 0;
}
// Homme ou femme, pour un corps du catalogue d'ici : une seule étiquette, ou rien.
inline U CategorieCorps(const Look& look,U corps) {
    const auto* fiche=corps?look.Trouver(corps):nullptr;
    if(!fiche || fiche->part!=kCorps || !Look::Connu(fiche->item) || !shvi::native_exists("HNH_LOOK_TAGS")) return 0;
    Look::Tag tags[64]{};
    const int n=shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("HNH_LOOK_TAGS"),fiche->item,reinterpret_cast<std::uintptr_t>(tags),64);
    if(n<=0 || n>64) return 0;
    U valeur=0;
    for(int i=0;i<n;++i) if(tags[i].type==garde::kSexe) {
        const auto v=tags[i].value;
        if((v!=garde::kHomme && v!=garde::kFemme) || (valeur && valeur!=v)) return 0;
        valeur=v;
    }
    return valeur;
}
// Ce qu'il faut changer sur la copie, en un seul lot, pour qu'elle porte ce qu'il porte : son corps, puis tout le reste, dans son ordre ; et ce
// qu'il n'a pas s'en va. Une pièce absente de ce PC laisse sa place à la plus proche et n'arrête pas les autres ; un habit que rien ne remplace laisse à
// la copie les siens au même endroit, jamais nue. Aucune valeur reçue n'est donnée au jeu sans être d'abord trouvée dans le catalogue d'ici, avec un
// état que l'article accepte.
// `refuses` : un bit par famille que ce PC ne montre pas exactement. Ni article, ni couleur, ni joueur. `absentes` : celles à guetter.
// `tout` faux (HNH_APPARENCE_1170=0), comme avant : ni corps, ni visage ; et sur un autre corps que le sien, les habits d'un corps du même sexe, sans rien
// de neuf sur la tête.
inline std::vector<Look::Swap> Preparer(const Look& look,const Tenue& cible,const Tenue& actuelle,bool& incomplet,U* refuses=nullptr,
                                        std::vector<U>* absentes=nullptr,bool tout=true) {
    std::vector<Look::Swap> lot;
    if(!cible.Valable() || !actuelle.Valable() || cible.modele!=actuelle.modele) return lot;
    struct Voulue { U partie,item,etat; int groupe; };
    std::vector<Voulue> voulues;
    const auto deja=[&](U partie){return std::any_of(voulues.begin(),voulues.end(),[partie](const Voulue& v){return v.partie==partie;});};
    const auto manquer=[&](const Article& a){incomplet=true;if(refuses)*refuses|=1u<<Bit(a.partie);};
    const bool autreCorps=cible.Corps()!=actuelle.Corps(), etranger=autreCorps && !(tout && Connue(look,cible.Corps()));  // elle ne prendra pas le sien
    const U sexe=tout || !autreCorps ? 0u : CategorieCorps(look,actuelle.Corps());
    const bool habits=sexe && sexe==CategorieCorps(look,cible.Corps());
    const auto permise=[&](U partie){
        const int c=Case(partie);
        return !(etranger && SurLaTete(c)) && (tout || (partie!=kCorps && !DuVisage(c) && (!autreCorps || (habits && Habit(c)))));
    };
    // Son visage entier, ou celui de la copie : jamais la tête de l'un avec les yeux de l'autre.
    static const U kTetes=trainer::HashName32("heads"), kYeux=trainer::HashName32("eyes");
    const auto* tete=cible.Dans(kTetes);
    const auto* yeux=cible.Dans(kYeux);
    U autre=0;
    bool visage=true;
    if(tete && !Connue(look,tete->item)) {autre=AutreTete(tete->item);visage=autre && Connue(look,autre);}
    if(yeux && !Connue(look,yeux->item)) visage=false;
    int rang=0;
    U nu=0;
    for(const auto& a:cible) {
        ++rang;
        const auto* fiche=look.Trouver(a.item);
        const bool connue=fiche && Look::Connu(a.item);
        const U partie=connue?fiche->part:a.partie;
        if(deja(partie)) continue;
        const int groupe=Groupe(partie,rang);
        const auto* porte=look.Porte(partie);
        const auto garder=[&]{if(porte)voulues.push_back({partie,porte->item,porte->state,groupe});};
        if(!connue && absentes) absentes->push_back(a.item);
        if(porte && porte->item==a.item && porte->state==a.etat) {garder();continue;}  // elle l'a déjà, dans le bon état
        if(!permise(partie) || (DuVisage(Case(partie)) && !visage)) {manquer(a);garder();continue;}
        U item=a.item, etat=a.etat;
        if(!connue) {
            manquer(a);
            item=porte && porte->item==a.item ? 0u : partie==kTetes ? autre : Remplacante(look,a);
            if(!item) {if(!porte) nu|=Couvre(partie);garder();continue;}
            etat=look.EtatDe(item);
        } else if(!etat || !look.Accepte(*fiche,etat)) {
            manquer(a);
            etat=look.EtatDe(item);
        }
        voulues.push_back({partie,item,etat,groupe});
    }
    const auto change=[&](const Voulue& v){const auto* p=look.Porte(v.partie);return !p || p->item!=v.item || p->state!=v.etat;};
    std::vector<U> sien, sienne;
    bool refaire=false;  // une pièce de la carrure change, ou leur ordre : elles se remettent toutes, dans le sien
    for(const auto& v:voulues) if(DuCorps(v.partie)) {sien.push_back(v.partie);refaire|=change(v);}
    for(const auto& p:look.LesPieces()) if(DuCorps(p.part) && deja(p.part)) sienne.push_back(p.part);
    refaire=tout && (refaire || sien!=sienne);
    for(const auto& v:voulues) {
        if(!change(v) && !(refaire && DuCorps(v.partie))) continue;
        const auto* p=look.Porte(v.partie);
        lot.push_back({v.partie,p?p->item:0u,v.item,v.etat,v.groupe});
    }
    for(const auto& p:look.LesPieces()) {
        ++rang;
        if(deja(p.part) || Look::Vitale(p.part) || !permise(p.part) || (nu&Couvre(p.part))) continue;
        lot.push_back({p.part,p.item,0u,0u,Groupe(p.part,rang)});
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
// HNH_APPARENCE_1170, la nouveauté de la 1.17 : allumée sauf « 0 ». Sans elle, ni corps ni visage : restent les habits.
inline bool Allume(const char* reglage) {
    const char* v=std::getenv(reglage);
    return !(v && v[0]=='0' && !v[1]);
}
// HNH_APPARENCE_ASSIS, habiller aussi une copie assise : éteint sauf « 1 », car jamais vu dans une vraie partie. Elle garde la tenue mise à pied ; née
// assise, elle s'habille dès qu'il descend. Lu dans le programme : ni l'accord (0x2778520) ni la pose (0x4ECCD60) ne regardent la voiture, et le jeu
// remet lui-même la tenue de chaque personnage qui redevient entier (0x410D620), donc de chaque conducteur de la rue qui approche.
inline bool Demande(const char* reglage) {
    const char* v=std::getenv(reglage);
    return v && v[0]=='1' && !v[1];
}
// Une poignée de personnage peut être recyclée, et la première image d'une copie précède la fin de sa fabrication : la voir un peu avant tout ordre.
struct Presence {
    Ped copie{};
    U depuis=0,vue=0,images=0;
    bool Suivre(const Ped& ped,U t) {
        if(!images || !trainer::Same(ped,copie) || t-vue>500u) {copie=ped;depuis=t;images=0;}
        if(!images || t!=vue) ++images;
        vue=t;
        return images>=4u && t-depuis>=250u;
    }
};
// Un personnage simplifié (dès 72 m d'habitude, vu à 52 m dans la partie du 31 décembre) ferme le jeu si on l'habille, et la pose ne part qu'une ou deux
// images après l'ordre : une marge, plus grande quand il s'éloigne vite. La copie et le vrai comptent tous les deux : elle peut être sur le point d'aller
// le rejoindre. Entre 45 et 65 m, il garde donc sa tenue d'avant jusqu'à ce qu'on se rapproche.
inline constexpr float kPortee=45.f;
inline bool APortee(const Contexte& c,U j,const Ped& ped) {
    const auto& e=c.etat[j];
    const auto& moi=c.etat[c.ma_place];
    const auto ici=pantins::A::GET_ENTITY_COORDS(ped,false);
    const float copie[3]={ici.x,ici.y,ici.z};
    float d=0,vrai=0,v=0;
    for(unsigned i=0;i<3;++i) {
        const float a=copie[i]-moi.pos[i], b=e.pos[i]-moi.pos[i], w=e.vitesse[i]-moi.vitesse[i];
        d+=a*a;vrai+=b*b;v+=w*w;
    }
    const float limite=kPortee-0.6f*std::min(std::sqrt(v),70.f);
    return std::max(d,vrai)<=limite*limite;  // faux aussi pour un nombre qui n'en est pas un
}
enum class Moment : std::uint8_t { kAbsente, kLoin, kAttendre, kPrete };
// Une copie, et où elle en est de la tenue reçue.
struct Vue {
    Presence presence{};
    U version=0;            // la tenue que vise ce qui suit
    U vise=0;               // depuis quand elle l'attend, présente et entière
    U essai=0,attente=0;    // le dernier essai, et combien attendre avant le suivant
    U vains=0,ecart=0;      // les essais de suite qui n'ont rien gagné
    U refuses=0,manque=0;   // ce que ce PC ne montre pas exactement : les familles, et combien de pièces
    U veille=0,guet=2000;   // les pièces absentes : quand les avoir redemandées au jeu, et combien attendre avant de recommencer
    std::vector<U> absentes;
    bool essaye=false,faite=false,partielle=false,dite=false,comptee=false;
};
class Studio {
    // Une seule demande asynchrone pour toutes les répliques, avec un catalogue
    // commun. L'atelier local, le fichier de profil et les sauvegardes sont séparés.
    Salon salon_;
    Look atelier_;
    std::array<Vue,HNH_JOUEURS> vues_{};
    U charge_=kTous,version_=0,tenu_=0;  // la copie qui se change, pour quelle tenue, et la dernière image où elle a pu avancer
    Ped copie_{};
    U prochain_=0,tentative_=0,catalogue_=0,t_=0;
    bool verifie_=false,possible_=false,lecture_=false,decrit_=false,tout_=true,assis_=false,assise_=false,arrete_=false;
    std::vector<int> refus_;
    std::unordered_map<U,U> mots_;
    U retenue_=0,recu_=0;
    Ped localLu_{};
    U lectureSeul_=0;
    bool retenu_=false,reception_=false;
    U ligne_=0,attendu_=0,lots_=0;       // le journal : depuis quand, et ce qui s'est passé depuis
    bool compte_=false;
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
    // Les mots qui décrivent mes pièces à un PC qui ne les aurait pas. Une question au jeu par partie, puis plus rien : ils ne changent jamais.
    U Mots(const Article& a) {
        if(!decrit_ || !SeDecrit(a.partie)) return 0;
        if(const auto m=mots_.find(a.item);m!=mots_.end()) return m->second;
        const auto* i=atelier_.Trouver(a.item);
        if(!i && (atelier_.Tout().empty() || t_-catalogue_>=10000u) && atelier_.LireTout()) {catalogue_=t_;i=atelier_.Trouver(a.item);}
        return i?mots_[a.item]=Decrire(atelier_,*i):0u;
    }
    // Ma tenue, dite dès qu'elle change, quoi que je fasse : la lire ne touche à rien.
    void MaTenue(const Contexte& c,const HnhEtat& moi,U t,bool lire) {
        const auto envoyer=[&](const auto& e){return c.api->envoyer_evenement(&e);};
        const bool vivant=trainer::Valid(c.moi) && moi.modele && (moi.drapeaux&HNH_VIVANT);
        if(!trainer::Same(localLu_,c.moi) || (salon_.vue.modele && salon_.vue.modele!=moi.modele)) {
            localLu_=c.moi;
            salon_.vue={};salon_.confirmee={};salon_.echantillon=false;
            salon_.demande=true;
        }
        // Seul dans la partie : la connaître déjà quand un ami arrive.
        const bool seul=!salon_.presents && vivant && t-lectureSeul_>=(salon_.confirmee.modele?5000u:kLecture);
        if(seul) lectureSeul_=t;
        if(!lire && !seul) return;
        Tenue tenue{};
        if(vivant && pantins::A::DOES_ENTITY_EXIST(c.moi) && !pantins::A::IS_PED_DEAD_OR_DYING(c.moi,true) && pantins::Modele(c.moi)==moi.modele)
            tenue=Relever(moi.modele,Look::Porter(c.moi));
        const auto mots=[this](const Article& a){return Mots(a);};
        if(tenue.Valable() ? salon_.Montrer(tenue,t,envoyer,mots) : salon_.Rappeler(moi.modele,t,envoyer,mots))
            Noter("hnh_style envoi=1");
    }
    Moment Regarder(const Contexte& c,U j,const char*& raison) const {
        const auto& r=salon_.amis[j];
        const auto& e=c.etat[j];
        const auto& p=pantins::g.corps[j];
        const auto ped=c.pantin[j];
        raison="modele";
        if(j==c.ma_place || !(c.presents&(1u<<j)) || !trainer::Valid(ped) || trainer::Same(ped,c.moi) || !trainer::Same(pantins::corps(j),ped) ||
           !pantins::A::DOES_ENTITY_EXIST(ped) || !r.complete || pantins::Modele(ped)!=r.lue.modele) return Moment::kAbsente;
        raison="etat";
        if(p.loin || !APortee(c,j,ped) || !tables::Entier(ped,true)) return Moment::kLoin;
        if(pantins::A::IS_PED_DEAD_OR_DYING(ped,true) || p.m.transfert) return Moment::kAttendre;
        raison="vehicule";
        const bool assise=pantins::EncoreAssis(ped);
        if((e.drapeaux&(HNH_ENTRE|HNH_SORT)) || p.m.transition || (assise && !c.assis[j]) || (!assis_ && (assise || c.assis[j])) ||
           (pantins::La("IS_PED_GETTING_INTO_A_VEHICLE") && pantins::A::IS_PED_GETTING_INTO_A_VEHICLE(ped))) return Moment::kAttendre;
        raison="stabilisation";
        return Moment::kPrete;
    }
    // Elle porte tout ce que ce PC peut lui donner. Combien de temps elle a attendu, une fois par tenue.
    void Compter(Vue& v,U t) {
        if(v.comptee) return;
        v.comptee=true;
        attendu_=std::max(attendu_,t-v.vise);
    }
    void Reussir(const Contexte& c,U j,U t) {
        auto& v=vues_[j];
        v.faite=true;v.partielle=false;
        v.refuses=v.manque=v.vains=0;
        v.absentes.clear();
        v.attente=10000;  // le jeu peut la rhabiller : un regard de temps en temps
        Compter(v,t);
        salon_.Acquitter(j,salon_.amis[j].lue,t,[&](const auto& e){return c.api->envoyer_evenement(&e);});
    }
    // Ce qui reste à faire ou à dire quand la copie n'est pas encore comme lui.
    std::vector<Look::Swap> Reste(U j,const Tenue& porte) {
        auto& v=vues_[j];
        const auto& lue=salon_.amis[j].lue;
        bool manque=false;
        v.refuses=0;
        v.absentes.clear();
        auto lot=Preparer(atelier_,lue,porte,manque,&v.refuses,&v.absentes,tout_);
        v.manque=Ecart(lue,porte);
        return lot;
    }
    void DirePartiel(U j,const Tenue& porte) {
        auto& v=vues_[j];
        if(!v.dite) Noter("hnh_style1159 etat=partiel corps=%s refuses=%07x",porte.Corps()==salon_.amis[j].lue.Corps()?"egal":"different",v.refuses);
        v.dite=true;
    }
    void Partielle(U j,const Tenue& porte,U t) {
        auto& v=vues_[j];
        v.faite=false;v.partielle=true;
        v.attente=60000;
        v.veille=t;
        Compter(v,t);
        DirePartiel(j,porte);
    }
    // Le lot est fini : comparer ce qu'elle porte vraiment à ce qu'il porte.
    void Finir(const Contexte& c,U t) {
        const U j=charge_;
        charge_=kTous;
        ++lots_;
        auto& v=vues_[j];
        const auto& r=salon_.amis[j];
        v.essai=t;
        v.attente=0;
        const auto porte=Relever(r.lue.modele,atelier_.LesPieces());
        const bool entiere=!arrete_ && porte.Valable() && v.version==version_;
        const bool fidele=entiere && Pareille(r.lue,porte);
        Noter("hnh_style pose=%u incomplet=%u",!arrete_ && refus_.empty()?1u:0u,fidele?0u:1u);
        if(!entiere) return;
        if(fidele) return Reussir(c,j,t);
        if(Reste(j,porte).empty()) return Partielle(j,porte,t);
        // Le jeu a refusé une pièce, ou l'a remise de lui-même. Recommencer vite ne sert qu'une ou deux fois.
        for(const int g:refus_) v.refuses|=1u<<(g>=100?27:g);
        const U ecart=Ecart(r.lue,porte);
        v.vains=v.essaye && ecart>=v.ecart?v.vains+1u:0u;
        v.ecart=ecart;
        v.essaye=true;
        static constexpr U kAttentes[]={500,2000,15000,60000};
        v.attente=kAttentes[std::min<U>(v.vains,3u)];
        if(v.vains<2u) return;
        Compter(v,t);
        DirePartiel(j,porte);
    }
    void Commencer(const Contexte& c,U j,U t) {
        auto& v=vues_[j];
        const auto& r=salon_.amis[j];
        tentative_=t;
        prochain_=(j+1)%HNH_JOUEURS;
        const bool premier=!v.essai;
        v.essai=t?t:1u;
        const auto deja=Relever(r.lue.modele,Look::Porter(v.presence.copie));
        if(!deja.Valable()) {v.attente=premier||t-v.vise<5000u?100u:2000u;Retenir(t,"catalogue");return;}  // le jeu n'a pas fini de la fabriquer
        if(Pareille(r.lue,deja)) {
            if(!v.faite) Noter("hnh_style identique=1");
            return Reussir(c,j,t);
        }
        if(v.faite) {v.faite=v.comptee=false;v.vise=t;}  // le jeu l'a rhabillée
        Noter("hnh_style preparation=1");
        // Le catalogue change quand le jeu charge d'autres vêtements : le relire dès qu'il connaît une pièce que notre liste n'a pas.
        const auto neuve=[&](const Article& a){return !atelier_.Trouver(a.item) && Look::Connu(a.item);};
        const bool relire=atelier_.Tout().empty() || (t-catalogue_>=2000u && (std::any_of(r.lue.begin(),r.lue.end(),neuve) || std::any_of(deja.begin(),deja.end(),neuve)));
        if(relire) catalogue_=t;
        if(!atelier_.LireReplique(v.presence.copie,relire)) {v.attente=250;Retenir(t,"catalogue");return;}
        auto lot=Reste(j,deja);
        if(lot.empty()) return Partielle(j,deja,t);
        if(v.refuses) Noter("hnh_style diagnostic=partiel");
        charge_=j;version_=v.version;copie_=v.presence.copie;tenu_=t;
        arrete_=true;refus_.clear();
        atelier_.tolerer=v.vains>=1u;
        // Une préparation peut constater que la tenue est déjà identique.
        // Distinguer cette simple lecture de la pose effectivement lancée.
        Noter("hnh_style chargement=1");
        atelier_.Ensemble(copie_,t,std::move(lot),[this](bool stop,const auto& refus){arrete_=stop;refus_=refus;});
        if(!atelier_.EnCours()) Finir(c,t);
    }
    // Une ligne toutes les dix secondes au plus : des nombres seulement, jamais un article ni un nom.
    void Journal(const Contexte& c,U t,const std::array<Moment,HNH_JOUEURS>& moments) {
        if(!compte_) {compte_=true;ligne_=t;return;}
        if(t-ligne_<10000u) return;
        unsigned amis=0,completes=0,partielles=0,loin=0,morceaux=0;
        U attente=attendu_;
        static constexpr const char* kNoms[]={"visage","corps","cheveux","barbe","haut","bas","chaussures","accessoire","autre"};
        unsigned manque[9]={};
        for(U j=0;j<HNH_JOUEURS;++j) {
            if(j==c.ma_place || !(c.presents&(1u<<j)) || !trainer::Valid(c.pantin[j])) continue;
            const auto& v=vues_[j];
            ++amis;
            completes+=v.faite;
            loin+=!v.faite && moments[j]==Moment::kLoin;
            if(v.faite) continue;
            if(!v.comptee && v.vise) attente=std::max(attente,t-v.vise);
            if(!v.comptee) continue;
            ++partielles;
            morceaux+=v.manque;
            unsigned vus=0;
            for(int i=0;i<28;++i) if(v.refuses>>i&1u)
                vus|=1u<<(DuVisage(i)||i==6?0:i==1||i==3?1:i==2||i==12?2:i==23||i==24?3:i==9?4:i==10?5:i==11?6:Accessoire(i)?7:8);
            for(unsigned i=0;i<9;++i) manque[i]+=vus>>i&1u;
        }
        ligne_=t;
        const U lots=lots_;
        attendu_=lots_=0;
        if(!amis) return;
        char b[180];
        std::snprintf(b,sizeof(b),"hnh_apparence1170 amis=%u completes=%u partielles=%u loin=%u morceaux=%u attente_ms=%u lots=%u",amis,completes,partielles,loin,morceaux,attente,lots);
        std::string l=b;
        for(unsigned i=0;i<9;++i) if(manque[i]) l+=std::string(" manque_")+kNoms[i]+"="+std::to_string(manque[i]);
        if(shvi::api() && shvi::api()->log) shvi::api()->log(l.c_str());
    }
public:
    bool Habillage() const { return charge_!=kTous; }
    Studio(){
        atelier_.noter=atelier_.dire=[](const std::string&){};
        // Si le jeu s'arrête sur une copie assise, le launcher n'éteint que cela (HNH_APPARENCE_ASSIS=0), pas toutes les tenues.
        atelier_.geste=[this](const char* quoi){Jalon(Morceau::kTenues,assise_ && !std::strcmp(quoi,"tenue poser")?"tenue poser assis":quoi,t_);};
    }
    Studio(const Studio&)=delete;
    Studio& operator=(const Studio&)=delete;
    void Oublier() {
        Arreter();
        localLu_={};lectureSeul_=0;
        salon_={};vues_={};verifie_=retenu_=reception_=compte_=false;
    }
    void Recevoir(const Contexte& c,const HnhEvenement& e) {
        if(e.sorte!=HNH_EV_MESSAGE && e.sorte!=HNH_EV_DEPART && e.sorte!=HNH_EV_ARRIVEE) return;
        if(e.de>=HNH_JOUEURS || e.de==c.ma_place) return;
        if(salon_.place!=kTous && salon_.place!=c.ma_place) Oublier();
        if(e.sorte!=HNH_EV_MESSAGE){
            if(charge_==e.de) Arreter();
            vues_[e.de]={};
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
        const auto t=t_=c.temps_ms;
        if(!verifie_){
            lecture_=shvi::native_exists("HNH_LOOK_WORN") && shvi::native_exists("GET_ENTITY_MODEL") &&
                     shvi::native_exists("DOES_ENTITY_EXIST") && shvi::native_exists("IS_PED_DEAD_OR_DYING");
            decrit_=shvi::native_exists("HNH_LOOK_ITEMS") && shvi::native_exists("HNH_LOOK_PART_TAGS");
            possible_=lecture_ && Afficher() && Disponible() && shvi::native_exists("GET_ENTITY_COORDS");
            tout_=Allume("HNH_APPARENCE_1170");
            assis_=tout_ && Demande("HNH_APPARENCE_ASSIS");
            verifie_=true;
            Noter("hnh_style activation=%u lecture=%u",possible_?1u:0u,lecture_?1u:0u);
        }
        const bool lire=salon_.Relire(c.ma_place,c.presents,t);
        if(!lecture_) return;
        MaTenue(c,moi,t,lire);
        // Interrupteur local : aucune consultation ni modification native
        // d'une copie. Les tenues reçues et l'envoi local restent opérationnels.
        if(!possible_) return;
        salon_.Reclamer(t,[&](const auto& e){return c.api->envoyer_evenement(&e);});
        std::array<Moment,HNH_JOUEURS> moments{};
        std::array<bool,HNH_JOUEURS> pret{};
        for(U j=0;j<HNH_JOUEURS;++j) {
            auto& v=vues_[j];
            const auto& r=salon_.amis[j];
            const char* raison="";
            moments[j]=Regarder(c,j,raison);
            if(moments[j]==Moment::kAbsente) {
                if(trainer::Valid(c.pantin[j]) && r.complete) Retenir(t,raison);
                if(charge_!=j) v={};
                continue;
            }
            // Une copie qui renaît, ou une tenue neuve : tout de suite, sans reprendre les attentes d'avant.
            if((v.presence.images && !trainer::Same(v.presence.copie,c.pantin[j])) || v.version!=r.version) {
                const Presence presence=v.presence;
                v={};v.presence=presence;v.version=r.version;
            }
            if(moments[j]==Moment::kLoin) {v.presence={};v.vise=v.essai=0;v.comptee=v.faite||v.partielle;}  // elle peut revenir déshabillée : un regard dès son retour
            else {
                pret[j]=v.presence.Suivre(c.pantin[j],t) && moments[j]==Moment::kPrete;
                if(!v.vise) v.vise=t;
            }
            if(!pret[j] && !v.faite && !v.comptee) Retenir(t,raison);
        }
        Journal(c,t,moments);
        if(charge_!=kTous) {
            const U j=charge_;
            const bool elle=trainer::Same(c.pantin[j],copie_) && moments[j]!=Moment::kAbsente;
            const bool voulue=vues_[j].version==version_ || atelier_.Posee();
            if(elle && voulue && moments[j]==Moment::kPrete) {
                tenu_=t;
                assise_=c.assis[j];
                atelier_.Suite(copie_,t);
                // Une pose vient de partir : tant qu'elle attend dans la file du jeu, le registre n'efface pas cette copie.
                if(const auto& pose=Look::LaCadence();pose.copie && pose.quand==t) registre::Habiller(copie_);
                if(!atelier_.EnCours()) Finir(c,t);
                return;
            }
            // Une pose partie va au bout : la demande rendue trop tôt la perdrait. Une tenue chargée peut attendre la fin d'une portière.
            if(t-tenu_<(atelier_.Posee()?1000u:elle && voulue && moments[j]==Moment::kAttendre?10000u:0u)) return;
            Arreter();
            vues_[j].essai=0;
        }
        if(tentative_ && t-tentative_<50u) return;
        // D'abord celles qui ne sont pas encore comme lui, ensuite un regard sur les autres.
        for(const bool finies:{false,true}) for(U i=0;i<HNH_JOUEURS;++i) {
            const U j=(prochain_+i)%HNH_JOUEURS;
            auto& v=vues_[j];
            if(!pret[j] || (v.faite || v.partielle)!=finies) continue;
            if(v.partielle && !v.absentes.empty() && t-v.veille>=v.guet) {  // le jeu a-t-il enfin chargé ce qui manquait ?
                v.veille=t;
                if(std::any_of(v.absentes.begin(),v.absentes.end(),[](U item){return Look::Connu(item);})) {
                    v.essai=0;
                    v.guet=std::min(v.guet*4u,60000u);  // il dit oui et notre liste ne l'a toujours pas : de moins en moins souvent
                }
            }
            if(v.essai && t-v.essai<v.attente) continue;
            return Commencer(c,j,t);
        }
    }
};
} // namespace hnh_online::style
