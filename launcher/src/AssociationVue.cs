// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;

namespace Hnh {
    sealed partial class VuePrincipale {
        AssociationLocale detection;
        bool rechercheConsole;
        string choixJeuLocal,choixBaseLocale;
        bool ProfilsPrets {get{return Gpt.Exists(Gpt.Root)&&Gpt.Exists(Gpt.ProfileS)&&
            (detection==null||!detection.Incomplet);}}

        async Task AssocierLocalement(string console=null,bool manuel=false){
            if(VerrouVersion||rechercheConsole||GptUpdate.GameActive)return;
            rechercheConsole=true;
            try{
                string ancien=Gpt.ProfileRoot;
                bool actif=AssociationLocale.Pret(ancien);
                string[] endroits=null;
                // Une simulation du launcher doit rester strictement dans son propre dossier.
                if(Chemins.DonneesDetournees)endroits=new[]{Gpt.Root};
                var r=await Travailler(L("Recherche du jeu et association des profils Series X et S",
                    "Finding the game and linking Series X and S profiles"),false,(suivi,token)=>
                        AssociationLocale.Appliquer(endroits,choixJeuLocal,choixBaseLocale,token));
                if(r==null||r.Occupe){detection=null;return;}
                rechercheConsole=false;
                detection=r;
                string aChoisir=console??(actif?ancien:AssociationLocale.Pret(Gpt.Root)?Gpt.Root:Gpt.ProfileS);
                if(AssociationLocale.Pret(aChoisir)&&(!actif||aChoisir!=ancien)){
                    Basculer(aChoisir);
                }else if(r.Crees>0){
                    E.InstallationPresente=Installation.EstUneInstallation(E.Racine);
                    Horizon.LireVodka(E);
                }
                if(ProfilsPrets){
                    choixBaseLocale=choixJeuLocal=null;
                    if(r.Crees>0)Dire(r.Repris>0?
                        L("Series X et S associées. La progression a été copiée, les originaux sont conservés.",
                          "Series X and S linked. Progress copied and original saves kept."):
                        L("Series X et S associées. Chaque profil garde ses propres sauvegardes.",
                          "Series X and S linked. Each profile keeps its own saves."),"Bon");
                }else if(manuel)Aller(4);
                Rafraichir();
            }finally{if(rechercheConsole){rechercheConsole=false;if(!ProfilsPrets)Rafraichir();}}
        }

        void ChoisirFichierLocal(bool jeu){
            if(VerrouVersion||rechercheConsole)return;
            var dlg=new Microsoft.Win32.OpenFileDialog{
                Title=jeu?L("Choisis le jeu local","Select the local game"):L("Choisis le moteur HNH local","Select the local HNH engine"),
                Filter=jeu?"Xbox Series|game_scarlett_master.exe":"HNH|vodka.exe",CheckFileExists=true};
            if(dlg.ShowDialog()!=true)return;
            string dossier=Path.GetDirectoryName(dlg.FileName);
            if(jeu){
                if(!DetectionLocale.Local(dlg.FileName)||!DuoSetup.Compatible(dlg.FileName)){
                    Dire(L("Choisis le jeu Xbox Series 1.0.2.1 installé sur ce PC.","Select Xbox Series 1.0.2.1 installed on this PC."),"Alerte");return;
                }
                choixJeuLocal=dossier;
            }else{
                var parent=Directory.GetParent(dossier);
                choixBaseLocale=parent!=null && Path.GetFileName(dossier).Equals("VODKA",StringComparison.OrdinalIgnoreCase)
                    ?parent.FullName:dossier;
            }
            Agir(()=>AssocierLocalement(null,true));
        }

        FrameworkElement CarteAssociation(bool libre){
            bool ok=libre&&!rechercheConsole;
            var contenu=Ui.Pile(Ui.Section(L("Association automatique","Automatic linking")),
                Ui.Note(L("Une seule installation compatible suffit pour les deux consoles. Les sauvegardes, les réglages et les caches restent séparés.",
                          "One compatible installation works for both consoles. Saves, settings and caches remain separate.")));
            var r=detection;
            if(r!=null){
                if(r.Incomplet)contenu.Children.Add(Ui.Note(L("Un profil incomplet a été conservé. Si tu as déplacé le jeu, indique son nouvel emplacement.",
                    "An incomplete profile has been kept. If you moved the game, choose its new location.")));
                if(r.Jeu==null && r.Jeux.Count>1){
                    contenu.Children.Add(Ui.Note(L("Plusieurs installations détectées. Clique sur celle à utiliser.",
                        "Several installations found. Select the one to use.")));
                    foreach(var dir in r.Jeux){
                        string chemin=dir;
                        contenu.Children.Add(Ui.Bouton(chemin,()=>{choixJeuLocal=chemin;Agir(()=>AssocierLocalement(null,true));},null,ok));
                    }
                }else if(r.Jeu==null){
                    contenu.Children.Add(Ui.Note(L("Le jeu Xbox Series 1.0.2.1 manque sur ce PC. Branche le disque contenant ta copie locale. Le launcher reprend la recherche automatiquement. La boutique Xbox concerne la console.",
                        "Xbox Series 1.0.2.1 was not found on this PC. Connect the drive with your local copy. The launcher will scan again automatically. The Xbox store is for the console.")));
                    contenu.Children.Add(Ui.Rangee(Ui.Bouton(L("Fiche officielle Xbox","View on Xbox"),()=>Ouvrir(
                        "https://www.xbox.com/"+L("fr-FR","en-US")+"/games/store/grand-theft-auto-vi/9nl3wwnzlzzn"))));
                }
                else contenu.Children.Add(Ui.Champ(L("Jeu détecté","Game found"),r.Jeu));
                if(r.Base==null && r.Bases.Count>1){
                    contenu.Children.Add(Ui.Note(L("Choisis la base HNH à utiliser pour les nouveaux profils.","Choose the HNH installation to use for new profiles.")));
                    foreach(var dir in r.Bases){
                        string chemin=dir;
                        contenu.Children.Add(Ui.Bouton(chemin,()=>{choixBaseLocale=chemin;Agir(()=>AssocierLocalement(null,true));},null,ok));
                    }
                }else if(r.Base==null && r.Bases.Count==0){
                    contenu.Children.Add(Ui.Note(CoopGpt.Ready?
                        L("La base HNH est incluse. Elle sera préparée dès que le jeu sera détecté.",
                          "HNH is included and will be set up once the game is detected."):
                        L("Le launcher installe la base HNH avec les composants de la coop. Si le téléchargement s’est arrêté, clique sur « Mettre à jour ».",
                          "The launcher sets up HNH with the co-op components. If the download stopped, click Update.")));
                }
            }
            contenu.Children.Add(Ui.Rangee(Ui.Bouton(L("Relancer la détection","Scan again"),()=>{
                choixJeuLocal=choixBaseLocale=null;Agir(()=>AssocierLocalement(null,true));},"Principal",ok),
                Ui.Bouton(L("Choisir le jeu…","Choose game…"),()=>ChoisirFichierLocal(true),null,ok),
                Ui.Bouton(L("Base HNH existante…","Existing HNH folder…"),()=>ChoisirFichierLocal(false),null,ok)));
            return Ui.Carte(contenu);
        }
    }
}
