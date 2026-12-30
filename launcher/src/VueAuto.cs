// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Collections.Specialized;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;

namespace Hnh {
    sealed partial class VuePrincipale {
        bool autoOccupe,partageOccupe;
        string bilanAuto="",faitPour="";
        bool pretAuto;
        bool DisponibleAuto {get{return (pretAuto&&!autoOccupe&&faitPour==OnlineXS.Serie);}}
        async void PartagerLauncher() {
            if(partageOccupe)return;
            partageOccupe=true;
            try {
                string fichier=typeof(VuePrincipale).Assembly.Location;
                await Task.Run(()=>{
                    if(!DetectionLocale.Local(fichier)||GptUpdate.Verified(fichier,fichier+".sig")!=typeof(VuePrincipale).Assembly.GetName().Version)
                        throw new IOException("Vérifie la mise à jour avant de partager le launcher.");
                });
                var fichiers=new StringCollection(); fichiers.Add(fichier);
                Clipboard.SetFileDropList(fichiers);
                Dire(L("Launcher copié. Colle le fichier avec Ctrl + V.","Launcher copied. Paste with Ctrl + V."),"Bon");
            } catch(Exception e){Dire(e.Message,"Alerte");}
            finally{partageOccupe=false;}
        }
        FrameworkElement CartePartageOnline() {
            return Ui.Carte(Ui.Section(L("Inviter un ami","Invite a friend")),
                Ui.Note(L("Partage le launcher signé ou son lien. Chacun utilise sa propre copie du jeu.","Share the signed launcher or its link. Each player needs their own game.")),
                Ui.Rangee(B("ami-launcher",L("Copier le launcher pour un ami","Copy launcher for a friend"),PartagerLauncher,"Principal",!partageOccupe),
                    B("ami-lien",L("Copier le lien","Copy link"),()=>{
                        try{Clipboard.SetText(Gpt.Repo+"/releases/latest/download/HNH-GPT-Launcher.exe");Dire(L("Lien copié.","Link copied."),"Bon");}
                        catch(System.Runtime.InteropServices.ExternalException){Dire("Presse-papiers indisponible.","Alerte");}
                    })));
        }
        void DossierJeuAuto() {
            if(VerrouVersion||onlineOccupe||autoOccupe)return;
            try {
                var d=ChoixDossier.Demander(Fenetre,L("Choisis le dossier contenant game_scarlett_master.exe","Select the folder containing game_scarlett_master.exe"),OnlineXS.Jeu);
                if(String.IsNullOrEmpty(d))return;
                if(!File.Exists(Path.Combine(d,DuoSetup.Bin))&&DuoSetup.Compatible(Path.Combine(d,"jeu",DuoSetup.Bin)))
                    d=Path.Combine(d,"jeu");
                new DuoSetup(OnlineXS.Local).Associate(d,OnlineXS.Serie);
                faitPour="";pretAuto=false;fiche=null;Rafraichir();
                PreparationAuto(false);
            } catch(Exception e){Dire(e.Message,"Alerte");}
        }
        // À l'ouverture d'une page Online, une seule fois par profil. Ne crée ni salon ni progression.
        void ProgrammerAuto(){
            if(!Online.Allume||autoOccupe||onlineOccupe||faitPour==OnlineXS.Serie||VerrouVersion||OnlineXS.Jeu==""||GptUpdate.GameActive)return;
            Dispatcher.BeginInvoke(new Action(()=>{
                if(EnLigne(Page)&&faitPour!=OnlineXS.Serie)PreparationAuto(false);
            }));
        }
        async void PreparationAuto(bool toutes) {
            if(VerrouVersion||onlineOccupe||autoOccupe||OnlineXS.Jeu==""||!Online.Allume||GptUpdate.GameActive)return;
            faitPour=OnlineXS.Serie; pretAuto=false;
            E.Occupe=onlineOccupe=autoOccupe=true;
            bilanAuto=L("Préparation de R8 PC…","Preparing R8 PC…");
            try {
                Rafraichir();
                var bin=OnlineXS.Bin;
                var avancement=new Progress<string>(m=>{if(autoOccupe)Dire(m);});
                Action<string> etape=((IProgress<string>)avancement).Report;
                var result=await Task.Run(()=>{
                    KitMods.InstallerOnline();
                    OnlineFichiers.Installer();
                    OnlineXS.ControlerPaquet(false);
                    var vc=InstallUnClic.ManqueVc(bin);
                    if(vc!=null)throw new IOException("Microsoft Visual C++ x64 requis. Installe-le puis rouvre le launcher.");
                    string m;
                    if(toutes){RuntimesXS.Preparer(bin,etape,true);m="DirectX 12, DLSS et FSR prêts.";}
                    else m=RuntimesXS.Automatique(bin,etape);
                    m+=" "+RuntimesXS.PreparerGeneration(etape);
                    etape("Vérification du rendu…");
                    string manque=OnlineXS.Manque();
                    if(manque!=null)throw new IOException(manque);
                    return m;
                });
                bilanAuto=result;pretAuto=true;
                Dire(bilanAuto,"Bon");
            }catch(Exception e){bilanAuto=e.Message;Dire("Préparation interrompue. "+e.Message,"Alerte");}
            finally{E.Occupe=onlineOccupe=autoOccupe=false;Rafraichir();}
        }
        FrameworkElement ProfilAuto() {
            string jeu=OnlineXS.Jeu;
            bool libre=!VerrouVersion&&!onlineOccupe&&!autoOccupe;
            bool ici=faitPour==OnlineXS.Serie;
            bool ok=DisponibleAuto&&jeu!="";
            var bloc=Ui.Carte(Ui.Section("R8 PC    /    Series "+OnlineXS.Serie),
                Ui.Puce(ok?"Bon":autoOccupe?"Doux":"Alerte",jeu==""?"Indique ton dossier de jeu pour démarrer la préparation.":ici?bilanAuto:"Vérification du PC…"));
            var pile=(Panel)bloc.Child;
            pile.Children.Insert(1,Parmi("console","Profil local",OnlineXS.Serie,ChangerXS,"S|Series S","X|Series X").Marge(0,8,0,10));
            if(jeu=="")pile.Children.Add(Ui.Note("DirectX 12 et les composants de ta carte seront repris sur ce PC ou téléchargés auprès de leurs éditeurs."));
            else pile.Children.Add(Ui.Note(jeu));
            var boutons=Ui.Rangee(B("xs-jeu",jeu==""?"Choisir mon dossier de jeu":"Changer de dossier",DossierJeuAuto,jeu==""?"Principal":null,libre));
            if(jeu!=""&&ici&&!ok&&!autoOccupe)
                boutons.Children.Add(B("xs-reessayer","Réessayer",()=>PreparationAuto(false),"Principal",libre));
            if(ok)boutons.Children.Add(B("xs-options",L("Vérifier DLSS, DLSS-G et FSR","Check DLSS, DLSS-G and FSR"),()=>PreparationAuto(true),null,libre));
            pile.Children.Add(boutons.Marge(0,8,0,0));
            if(InstallUnClic.ManqueVc(OnlineXS.Bin)!=null){
                pile.Children.Add(Ui.Puce("Alerte","Microsoft Visual C++ x64 est requis. Installe-le puis rouvre le launcher."));
                pile.Children.Add(B("xs-vc","Télécharger chez Microsoft",()=>{try{System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(InstallUnClic.LienVcRedist){UseShellExecute=true});}catch(Exception e){Dire(e.Message,"Alerte");}}));
            }
            if(ok)pile.Children.Add(ReglageGenerationOnline(libre));
            if(Directory.Exists(OnlineXS.OrigineOnline)){
                var libreOnline=OnlineXS.Libre;
                Action<bool> choisir=libreChoisie=>{
                    try{
                        if(!libre||onlineOccupe||VerrouVersion||libreChoisie==OnlineXS.Libre)return;
                        OnlineXS.SelectionnerProgression(libreChoisie);reprendreXS=false;Oublier();Rafraichir();
                    }catch(Exception e){Dire(e.Message,"Alerte");}
                };
                pile.Children.Add(Ui.Section(L("Sauvegarde Online","Online save")).Marge(0,12,0,6));
                pile.Children.Add(Briques.Positions("progression-online",L("Progression","Save slot"),libre,
                    new Position("en-ligne-initial",L("Partie Online initiale","Original Online save"),!libreOnline,()=>choisir(false)),
                    new Position("en-ligne-libre",Directory.Exists(OnlineXS.NouvelleOnline)?L("Partie indépendante","Independent save"):L("Nouvelle partie séparée","New separate save"),libreOnline,()=>choisir(true))));
                pile.Children.Add(Ui.Note(L("Les deux emplacements restent séparés du solo. Une nouvelle partie sans copie peut commencer au prologue.",
                    "Both slots are separate from solo. A fresh game may start in the prologue.")));
            }
            if(OnlineXS.PeutReprendre) {
                var copie=new CheckBox{Content=Ui.Txt(OnlineXS.RepriseOnline?L("Reprendre ma progression Online précédente sur une copie","Copy my previous Online progress"):L("Reprendre ma progression solo Series "+OnlineXS.Serie+" sur une copie Online","Copy Series "+OnlineXS.Serie+" solo progress for Online")),IsChecked=reprendreXS,IsEnabled=libre};
                copie.Click+=(s,e)=>reprendreXS=copie.IsChecked==true;
                pile.Children.Add(copie.Marge(0,10,0,0));
            }
            ProgrammerAuto();
            return bloc;
        }
    }
}
