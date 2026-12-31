// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Threading;
using Dico=System.Collections.Generic.Dictionary<string,object>;
using O=Hnh.Online;

namespace Hnh {
    sealed partial class VuePrincipale {
        bool ouverturePseudo,ouvertureFaite;
        internal bool OuverturePersoEnCours {get{return ouverturePseudo;}}
        internal Task<bool> DemandePseudo(string saisie,string aide,Action<string> edit){
            var demande=Demander(L("Choisis ton pseudo","Choose your name"),
                "HNH Club",L("Enregistrer","Save"),L("Plus tard","Later"));
            var carte=(Border)voile.Children[0];
            var corps=(Panel)carte.Child;
            var oui=questionOui;
            AutomationProperties.SetAutomationId(oui,"pseudo-enregistrer");
            AutomationProperties.SetAutomationId(questionNon,"pseudo-differer");
            var champ=Champ("pseudo-accueil",L("Pseudo","Name"),saisie,NomMax,v=>{
                edit(v);oui.IsEnabled=!String.IsNullOrWhiteSpace(v);
            });
            oui.IsEnabled=!String.IsNullOrWhiteSpace(saisie);
            corps.Children.Insert(2,Nomme(L("Pseudo","Name"),champ));
            corps.Children.Insert(3,Ui.Note(aide).Marge(0,8,0,16));
            Dispatcher.BeginInvoke(DispatcherPriority.Input,new Action(()=>{if(champ.IsVisible)champ.Focus();}));
            return demande;
        }


        // Ne pas deviner de pseudo à partir du compte Windows. Seul un profil
        // vierge déclenche le dialogue, sans obligation de créer un personnage.
        internal async void PseudoAuDemarrage(){
            if(ouvertureFaite||ouverturePseudo||Fenetre==null||!O.Allume||E.JeuLance)return;
            ouverturePseudo=true;
            try{
                for(int i=0;i<80&&(!O.Outil.Present||question!=null||E.Occupe);i++){
                    await Task.Delay(750);
                    if(Fenetre==null||!Fenetre.IsVisible||E.JeuLance||EnLigne(Page)||!O.Allume)return;
                }
                if(!O.Outil.Present||question!=null||E.Occupe||onlineOccupe||EnLigne(Page))return;
                await ProposerPseudo(O.Outil,()=>Fenetre!=null&&Fenetre.IsVisible&&!EnLigne(Page)&&!E.JeuLance&&O.Allume);
            }catch(Exception e){Dire(L("Pseudo inchangé. ","Name unchanged. ")+e.Message,"Alerte");}
            finally{ouverturePseudo=false;}
        }
        // Sans pseudo, les amis liraient « Joueur ». La question se pose donc au moment de jouer, une seule fois, sans changer de page, et le clic du joueur
        // continue tout seul. « Plus tard » joue quand même.
        bool pseudoPropose;
        async Task PseudoPourJouer(){
            if(pseudoPropose)return;
            pseudoPropose=true;
            await PseudoIci();
        }
        async Task PseudoIci(){
            if(question!=null)return;
            try{await ProposerPseudo(O.Outil,()=>!ferme115&&O.Allume&&Page==PageOnlineNo&&!E.JeuLance);}
            catch(Exception e){Dire(L("Pseudo inchangé. ","Name unchanged. ")+e.Message,"Alerte");}
            Rafraichir();
        }
        internal async Task ProposerPseudo(IOnline outil,Func<bool> autorise){
            var r=await Task.Run(()=>outil.Appeler("moi",null));
            if(!r.Ok)return;
            string id=O.Mot(r.R,"id");
            if(id.Length==0)return;
            Designer1151.Activer(id);
            ouvertureFaite=true;
            if(!String.IsNullOrWhiteSpace(O.Mot(r.R,"nom")))return;
            string saisie="",aide=L("Tes amis verront ce pseudo en ligne. Tu pourras le modifier dans Mon pseudo.",
                "Friends will see this name online. Change it later under My name.");
            while(autorise()&&question==null&&!onlineOccupe){
                pseudoPropose=true;
                var demande=DemandePseudo(saisie,aide,v=>saisie=v);
                if(!await demande||String.IsNullOrWhiteSpace(saisie))return;
                string valeur=saisie.Trim();
                var reponse=await Task.Run(()=>Nommer(outil,id,"",valeur));
                if(reponse.Ok){Oublier();monNom=null;return;}
                if(reponse.Code=="identite.modifiee"){Oublier();return;}
                aide=reponse.Texte;
            }
        }
        internal static OnlineReponse Nommer(IOnline outil,string id,string ancien,string nom){
            nom=(nom??"").Trim();
            if(nom.Length==0||nom.Length>NomMax||nom.Any(char.IsControl))
                return OnlineReponse.Refus("nom.long","Choisis un pseudo de 1 à 24 caractères.","Choose a name of 1 to 24 characters.");
            var moi=outil.Appeler("moi",null);
            if(!moi.Ok)return moi;
            if(String.IsNullOrEmpty(id)||O.Mot(moi.R,"id")!=id||O.Mot(moi.R,"nom")!=ancien)
                return OnlineReponse.Refus("identite.modifiee","Le profil a changé. Vérifie le pseudo.","Profile changed. Check your name.");
            if(ancien==nom)return moi;
            return outil.Appeler("moi-nommer",new Dico{{"nom",nom}});
        }
        async void EnregistrerPseudo(string id,string avant){
            if(onlineOccupe||E.JeuLance)return;
            var outil=O.Outil;
            var valeur=monNom;
            onlineOccupe=true;
            try{
                Rafraichir();
                var r=await Task.Run(()=>Nommer(outil,id,avant,valeur));
                if(r.Ok||r.Code=="identite.modifiee"){monNom=null;Oublier();}
                if(r.Ok)Dire(L("Pseudo enregistré.","Name saved."),"Bon");
                else Dire(r.Texte,"Alerte");
            }catch(Exception e){Dire(e.Message,"Alerte");}
            finally{onlineOccupe=false;Rafraichir();}
        }
    }
}
