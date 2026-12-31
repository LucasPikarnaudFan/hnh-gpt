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
                        throw new IOException(L("Vérifie la mise à jour avant de partager le launcher.","Check for updates before sharing the launcher."));
                });
                var fichiers=new StringCollection(); fichiers.Add(fichier);
                Clipboard.SetFileDropList(fichiers);
                Dire(L("Launcher copié. Colle le fichier avec Ctrl + V.","Launcher copied. Paste with Ctrl + V."),"Bon");
            } catch(Exception e){Dire(e.Message,"Alerte");}
            finally{partageOccupe=false;}
        }
        FrameworkElement CartePartageOnline() {
            #if ESSAI_LOCAL
            return Ui.Carte(Ui.Section(L("Version d’essai   ·   ","Test build   ·   ")+Appli.VersionTexte),
                Ui.Note(L("Utilisez tous les deux ce même fichier. Version locale non signée, sans installation sur l’autre PC. Aucun jeu ni profil inclus.",
                    "Use the same file on both PCs. Local unsigned build, runs in place. No game or profile included.")),
                Ui.Rangee(B("ami-essai",L("Afficher le fichier","Show file"),()=>{
                    try{
                        string exe=typeof(VuePrincipale).Assembly.Location;
                        if(DetectionLocale.Local(exe))System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(
                            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows),"explorer.exe"),"/select,\""+exe+"\""){UseShellExecute=false});
                    }catch(Exception){Dire(L("Impossible d’ouvrir le dossier.","Could not open folder."),"Alerte");}
                })));
            #else
            return Ui.Carte(Ui.Section(L("Ton ami n’a pas le launcher ?","Your friend does not have the launcher?")),
                Ui.Note(L("Partage le launcher signé ou son lien. Chacun utilise sa propre copie du jeu.","Share the signed launcher or its link. Each player needs their own game.")),
                Ui.Rangee(B("ami-launcher",L("Copier le launcher pour un ami","Copy launcher for a friend"),PartagerLauncher,"Principal",!partageOccupe),
                    B("ami-lien",L("Copier le lien","Copy link"),()=>{
                        try{Clipboard.SetText(Gpt.Repo+"/releases/latest/download/HNH-GPT-Launcher.exe");Dire(L("Lien copié.","Link copied."),"Bon");}
                        catch(System.Runtime.InteropServices.ExternalException){Dire(L("Presse-papiers indisponible.","Clipboard unavailable."),"Alerte");}
                    })));
            #endif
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
            bilanAuto=L("Préparation de R8 PC…","Preparing R8 PC…");etapePrepa=Club1160.Avancee("");
            try {
                Rafraichir();
                var bin=OnlineXS.Bin;
                var avancement=new Progress<string>(m=>{if(autoOccupe)DirePreparation(m,Club1160.Avancee(m));});
                Action<string> etape=((IProgress<string>)avancement).Report;
                var result=await Task.Run(()=>{
                    KitMods.InstallerOnline();
                    OnlineFichiers.Installer();
                    OnlineXS.ControlerPaquet(false);
                    var vc=InstallUnClic.ManqueVc(bin);
                    if(vc!=null)throw new IOException(L("Microsoft Visual C++ x64 requis. Installe-le, puis rouvre le launcher.","Microsoft Visual C++ x64 is needed. Install it, then reopen the launcher."));
                    string m=RuntimesXS.PreparerOnline(bin,etape,toutes);
                    etape("Vérification du rendu…");
                    string manque=OnlineXS.Manque();
                    if(manque!=null)throw new IOException(manque);
                    return m;
                });
                bilanAuto=result;pretAuto=true;
                DirePreparation(bilanAuto,Club1160.Bilan(bilanAuto),"Bon");
            }catch(Exception e){
                Journal.Erreur("Préparation Online",e);bilanAuto=Club1160.Cause(e);
                DirePreparation("Préparation interrompue. "+e.Message,L("Préparation interrompue. ","Getting ready stopped. ")+Club1160.Bilan(bilanAuto),"Alerte");
            }
            finally{E.Occupe=onlineOccupe=autoOccupe=false;Rafraichir();}
            if(pretAuto)await ImagesAuto();
            SuiteClub();
        }
        FrameworkElement ProfilAuto(bool montrerGeneration=true) {
            string jeu=OnlineXS.Jeu;
            bool libre=!VerrouVersion&&!onlineOccupe&&!autoOccupe;
            bool ici=faitPour==OnlineXS.Serie;
            bool ok=DisponibleAuto&&jeu!="";
            var bloc=Ui.Carte(Ui.Section("R8 PC    /    Series "+OnlineXS.Serie),
                Ui.Puce(ok?"Bon":autoOccupe?"Doux":"Alerte",jeu==""?L("Choisis ton dossier de jeu pour démarrer la préparation.","Choose your game folder to start getting ready."):ici?Club1160.Bilan(bilanAuto):L("Vérification du PC…","Checking this PC…")));
            var pile=(Panel)bloc.Child;
            pile.Children.Insert(1,Parmi("console",L("Profil local","Local profile"),OnlineXS.Serie,ChangerXS,"S|Series S","X|Series X").Marge(0,8,0,10));
            if(jeu=="")pile.Children.Add(Ui.Note(L("DirectX 12 et les composants de ta carte seront repris sur ce PC ou téléchargés auprès de leurs éditeurs.",
                "DirectX 12 and your graphics card’s components are taken from this PC, or downloaded from their makers.")));
            else pile.Children.Add(Ui.Note(jeu));
            var boutons=Ui.Rangee(B("xs-jeu",jeu==""?L("Choisir mon dossier de jeu","Choose my game folder"):L("Changer de dossier","Change folder"),DossierJeuAuto,jeu==""?"Principal":null,libre));
            if(jeu!=""&&ici&&!ok&&!autoOccupe)
                boutons.Children.Add(B("xs-reessayer",L("Réessayer","Try again"),()=>PreparationAuto(false),"Principal",libre));
            if(ok)boutons.Children.Add(B("xs-options",L("Vérifier DLSS, DLSS-G et FSR","Check DLSS, DLSS-G and FSR"),()=>PreparationAuto(true),null,libre));
            pile.Children.Add(boutons.Marge(0,8,0,0));
            if(InstallUnClic.ManqueVc(OnlineXS.Bin)!=null){
                pile.Children.Add(Ui.Puce("Alerte",L("Microsoft Visual C++ x64 est requis. Installe-le, puis rouvre le launcher.","Microsoft Visual C++ x64 is needed. Install it, then reopen the launcher.")));
                pile.Children.Add(B("xs-vc",L("Télécharger chez Microsoft","Download from Microsoft"),OuvrirVc));
            }
            if(ok&&montrerGeneration)pile.Children.Add(ReglageGenerationOnline(libre));
            if(Directory.Exists(OnlineXS.OrigineOnline)){
                var libreOnline=OnlineXS.Libre;
                Action<bool> choisir=libreChoisie=>{
                    try{
                        if(!libre||onlineOccupe||VerrouVersion||libreChoisie==OnlineXS.Libre)return;
                        OnlineXS.SelectionnerProgression(libreChoisie);choixGenerationOnline="profil";choixReprise=null;Oublier();Rafraichir();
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
                var copie=new CheckBox{Content=Ui.Txt(OnlineXS.RepriseOnline?L("Reprendre ma progression Online précédente sur une copie","Copy my previous Online progress"):L("Reprendre ma progression solo Series "+OnlineXS.Serie+" sur une copie Online","Copy Series "+OnlineXS.Serie+" solo progress for Online")),IsChecked=Reprise,IsEnabled=libre};
                copie.Click+=(s,e)=>choixReprise=copie.IsChecked==true;
                pile.Children.Add(copie.Marge(0,10,0,0));
            }
            ProgrammerAuto();
            return bloc;
        }
    }
}
