// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;

namespace Hnh {
    // « Sauvegardes », « Version du jeu », « Paramètres » et « Aide ». (« Mes parties » : MesParties.cs.)
    sealed partial class VuePrincipale {
        // ---------- Sauvegardes ----------

        FrameworkElement PageSauvegardes(){
            if(!EnEssai)return PageGptProfils();
            string partie=Copies.Progression(selection.Root);
            var copies=Copies.Liste(selection.Root);
            var derniere=Copies.Sauvegarde(selection.Root);
            var page=Ui.Pile(Ui.Titre(L("Sauvegardes","Saves"),Ui.Pastille(L("Ta partie est recopiée avant chaque lancement : tu peux jouer tranquille.","Your save is copied before every launch: play without worry."))));
            page.Children.Add(Ui.Carte(Ui.Section(L("Ta partie","Your game")),
                derniere==null?Ui.Puce("Doux",L("Pas encore de sauvegarde pour cette version.","No save yet for this version.")):
                    Ui.Puce("Bon",L("Le jeu a sauvegardé ","The game last saved ")+new Partie{Date=derniere.Value}.Le+"."),
                Ui.Puce(copies.Count>0?"Bon":"Doux",copies.Count==0?L("La première copie se fera à ton prochain lancement.","The first copy will be made at your next launch."):
                    copies.Count+(copies.Count>1?L(" copies gardées. La dernière date "," copies kept. The latest is "):L(" copie gardée. Elle date "," copy kept, "))+new Partie{Date=Copies.Date(copies[0])}.De+"."),
                copies.Count>0?null:Ui.Rangee(Ui.Bouton(L("Ouvrir le dossier de la partie","Open the save folder"),()=>Ouvrir(partie),null,Directory.Exists(partie))).Marge(Ui.Retrait,6,0,0)));
            if(copies.Count>0)page.Children.Add(CarteCopies(copies,E.Charge&&!VerrouVersion));
            if(ModsGpt.Present){
                var mods=Briques.Tuile("aller-11",IconeDe(11),L("La partie avec mods","The game with mods"),
                    L("Elle est à part : ce que tu y fais ne change jamais ta vraie partie. Tu peux la refaire depuis ta vraie partie quand tu veux, sur la page « Mods ».","It is separate: what you do there never changes your real game. You can remake it from your real game whenever you want, on the “Mods” page."),()=>Aller(11));
                mods.Background=Ui.B("Carte");
                page.Children.Add(mods.Marge(0,0,0,16));
            }
            if(copies.Count>0)
                page.Children.Add(Repli("copies-main",L("Le faire à la main","Do it by hand"),L("Avec l’Explorateur de Windows, si le bouton ne marche pas.","With Windows File Explorer, if the button does not work."),()=>
                    Ui.Carte(UnPoint(L("Quitte le jeu, puis ouvre les deux dossiers.","Quit the game, then open both folders.")),
                        UnPoint(L("Mets de côté ce qu’il y a dans le dossier de la partie, puis copie à la place ce qu’il y a dans la dernière copie.","Move what is in the save folder somewhere safe, then copy what is in the latest copy into it instead.")),
                        Ui.Rangee(Ui.Bouton(L("Ouvrir la dernière copie","Open the latest copy"),()=>Ouvrir(Copies.Progression(copies[0]))),
                            Ui.Bouton(L("Ouvrir le dossier de la partie","Open the save folder"),()=>Ouvrir(partie),null,Directory.Exists(partie))).Marge(Ui.Retrait,6,0,0))));
            page.Children.Add(Repli("autres-parties",L("Les autres versions du jeu","The other game versions"),L("Chaque version garde sa propre partie.","Each version keeps its own save."),()=>
                Ui.Carte(Ui.Note(L("Ta partie avec la version ","Your save with version ")+NomVersion+L(" est séparée de celle des autres versions. Changer de version ne déplace et n’efface rien."," is separate from the other versions. Switching versions never moves or deletes anything.")),
                    Ui.Rangee(Ui.Bouton(L("Changer de version","Switch version"),()=>Aller(4))).Marge(0,2,0,0)).Avec(OptionsRetour191())));
            return page;
        }

        // ---------- Version du jeu ----------

        FrameworkElement PageVersions(){
            var page=Ui.Pile(Ui.Titre(L("Version du jeu","Game version"),Ui.Pastille(L("Chaque version garde sa partie et ses réglages : tu peux en changer sans rien perdre.","Each version keeps its own save and settings: you can switch without losing anything."))));
            if(!ModeVodka||!E.InstallationPresente){page.Children.Add(PageGptProfils());return page;}
            bool libre=E.Charge&&!VerrouVersion;
            if(!ProfilsPrets)page.Children.Add(CarteAssociation(libre));
            var r4=MoteurTest.V1943R4;
            if(r4.Available){
                bool ici=selection==r4;
                page.Children.Add(Ui.Carte(Ui.Section(L("Conseillée : PC43 R4","Recommended: PC43 R4")),
                    Ui.Puce(ici?"Bon":"Alerte",ici?L("C’est celle que tu utilises. La plus récente.","This is the one you are using. The newest."):
                        L("Une autre version est choisie : ","Another version is selected: ")+NomVersion+"."),
                    ici?null:Ui.Rangee(Ui.Bouton(L("Prendre PC43 R4","Use PC43 R4"),()=>ChoisirMoteur(r4),"Principal",libre)).Marge(Ui.Retrait,4,0,0)));
            }
            page.Children.Add(Ui.Carte(Ui.Section(L("Toutes les versions","All versions")),
                Ui.Note(L("Les anciennes restent là pour comparer, ou si la plus récente pose problème.","The older ones stay here to compare, or in case the newest one causes trouble.")),
                ChoixMoteur(libre).Marge(0,2,0,6)));
            page.Children.Add(Ui.Carte(Ui.Section(L("Console imitée","Console to imitate")),
                Ui.Note(L("Series X : la plus belle image. Series S : plus légère, pour les petites cartes graphiques. Une seule copie compatible suffit pour les deux profils. Les sauvegardes restent séparées.","Series X: the best picture. Series S: lighter, for smaller graphics cards. One compatible copy works for both profiles. Saves stay separate.")),
                Ui.Rangee(Console(false,libre),Console(true,libre)).Marge(0,2,0,6)));
            if(!EnEssai)page.Children.Add(Repli("lancement",L("Réglages de lancement","Launch settings"),L("Pour la version habituelle.","For the usual version."),PageLancementVodka));
            return page;
        }

        // La console choisie garde ses couleurs ; un clic dessus ne fait rien.
        Button Console(bool petite,bool libre){
            var b=ChoixConsole(petite,libre);
            string racine=petite?Gpt.ProfileS:Gpt.Root;
            if(Gpt.ProfileRoot==racine&&Gpt.Exists(racine))b.IsEnabled=libre;
            return b;
        }

        // ---------- Paramètres ----------

        void LireAnimations(){
            try{
                string f=Path.Combine(Gpt.Root,"animations.txt");
                Ambiance.AnimationLocale=!File.Exists(f)||File.ReadAllText(f).Trim()!="0";
            }catch(IOException){}catch(UnauthorizedAccessException){}
            Motion43.Enabled=Ambiance.AnimationLocale;
        }
        void ChoisirAnimations(bool oui){
            Gpt.Atomic(Path.Combine(Gpt.Root,"animations.txt"),System.Text.Encoding.ASCII.GetBytes(oui?"1":"0"));
            Motion43.Enabled=oui;Ambiance.AnimationLocale=oui;Ambiance.Evaluer();
        }
        void ChoisirOnline(bool oui){
            try{Online.Allume=oui;if(!oui)CouperInvitations();}catch(Exception e){if(!(e is IOException||e is UnauthorizedAccessException))throw;Dire(e.Message,"Alerte");}
            Relire();
        }
        // Une grande case qui mene a une page.
        Button TuilePage(int n,string aide){
            var b=Briques.Tuile("aller-"+n,IconeDe(n),NomPage(n),aide,()=>Aller(n));
            b.Background=Ui.B("Carte");
            return b;
        }
        FrameworkElement PageParametres(){
            var langue=Briques.Positions("langue-page",L("Langue du launcher","Launcher language"),true,
                new Position("langue-page-fr","Français",!Langue.Anglais,()=>ChangerLangue(false)),new Position("langue-page-en","English",Langue.Anglais,()=>ChangerLangue(true)));
            return Ui.Pile(Ui.Titre(L("Paramètres","Settings")),
                Briques.Groupe(L("Le launcher","The launcher"),
                    Briques.LigneReglage(L("Langue","Language"),L("Tout le launcher change de langue. Le jeu garde la sienne.","The whole launcher switches. The game keeps its own language."),langue).Marge(0,8,0,0),
                    Briques.Interrupteur("animations",L("Animations","Animations"),L("Elles s’arrêtent toutes seules pendant que tu joues.","They stop on their own while you play."),Ambiance.AnimationLocale,true,ChoisirAnimations),
                    Briques.Interrupteur("online","HNH Club",L("Affiche le HNH Club pour jouer avec tes amis. Aucune connexion avant ton accord.","Show HNH Club to play with your friends. No connection before consent."),Online.Allume,true,ChoisirOnline)),
                AccordsInvitations(),
                Briques.Grille(300,2,
                    TuilePage(PageCommandesNo,L("La souris, la caméra et toutes les touches.","Mouse, camera and every key.")),
                    TuilePage(8,L("Revenir à une copie de ta partie.","Go back to a copy of your save.")),
                    TuilePage(4,L("Choisir la version du jeu, Series X ou Series S.","Choose the game version, Series X or Series S.")),
                    TuilePage(1,L("Chercher une nouvelle version du launcher.","Look for a new version of the launcher.")),
                    TuilePage(9,L("Tous les réglages techniques, sans exception.","Every technical setting, without exception.")),
                    TuilePage(10,L("Chercher ce qui ralentit le jeu sur ce PC.","Find out what slows the game down on this PC."))).Marge(0,0,0,16));
        }

        // ---------- Aide ----------

        // Un même bouton répété à chaque ligne : le lecteur d’écran dit aussi de quoi il s’agit.
        static void Pour(Panel boutons,string quoi){foreach(var b in boutons.Children.OfType<Button>())AutomationProperties.SetHelpText(b,quoi);}
        // Avec Tab, le champ vient avant le bouton posé à sa droite.
        static FrameworkElement ChampDAbord(Control champ,FrameworkElement ligne){
            System.Windows.Input.KeyboardNavigation.SetTabNavigation(ligne,System.Windows.Input.KeyboardNavigationMode.Local);champ.TabIndex=0;
            return ligne;
        }
        // Une ligne d’une liste : un petit point, une phrase.
        static FrameworkElement UnPoint(string texte){
            var d=new DockPanel{LastChildFill=true,Margin=new Thickness(0,0,0,7)};
            var rond=new System.Windows.Shapes.Ellipse{Width=6,Height=6,Fill=Ui.B("Accent"),VerticalAlignment=VerticalAlignment.Top,Margin=new Thickness(2,8,14,0)};
            DockPanel.SetDock(rond,Dock.Left);d.Children.Add(rond);d.Children.Add(Ui.Txt(texte));
            return d;
        }
        FrameworkElement Reponse(string id,string question,params string[] etapes){
            return Repli("aide-"+id,question,null,()=>{
                var carte=Ui.Carte();
                foreach(string e in etapes)((StackPanel)carte.Child).Children.Add(UnPoint(e));
                return carte;
            });
        }
        FrameworkElement PageAide(){
            var page=Ui.Pile(Ui.Titre(L("Aide","Help"),Ui.Pastille(L("Clique sur une question.","Click a question."))),
                Reponse("jouer",L("Comment je joue ?","How do I play?"),
                    L("À l’accueil, clique sur le grand bouton « Jouer ». Le premier chargement est le plus long : le jeu prépare ses effets.","On the home page, click the big “Play” button. The first loading is the longest: the game prepares its effects."),
                    L("Ta partie reprend toute seule là où tu l’as laissée.","Your game picks up on its own where you left off.")),
                Reponse("image",L("Comment changer l’image pendant que je joue ?","How do I change the graphics while playing?"),
                    L("Appuie sur F10 dans le jeu : le menu change l’image, la fluidité et les commandes tout de suite.","Press F10 in the game: the menu changes graphics, smoothness and controls right away."),
                    L("Avant de jouer, la page « Image » fait la même chose avec des mots plus simples.","Before playing, the “Graphics” page does the same with simpler words.")),
                Reponse("lent",L("Le jeu n’est pas fluide","The game is not smooth"),
                    L("Page « Image » : prends le style « Le plus rapide ».","“Graphics” page: pick the “Fastest” style."),
                    L("Allume les images ajoutées (×2, ×3 ou ×4) : c’est plus fluide à l’œil.","Turn on the extra frames (×2, ×3 or ×4): it looks smoother."),
                    L("Ferme ton navigateur et les autres programmes : ils prennent de la mémoire au jeu.","Close your browser and other programs: they take memory away from the game."),
                    L("Les saccades des premières minutes sont normales : le jeu prépare ses effets, puis il les garde.","Stutters in the first minutes are normal: the game prepares its effects, then keeps them.")),
                Reponse("ferme",L("Le jeu s’est fermé tout seul","The game closed on its own"),
                    L("Ta partie n’est pas perdue : une copie est faite avant chaque lancement, et la page « Sauvegardes » permet d’y revenir.","Your save is not lost: a copy is made before every launch, and the “Saves” page lets you go back to it."),
                    L("Page « Image » : reviens à « Mes réglages », et la distance d’affichage à 100\u00a0% si le launcher le propose.","“Graphics” page: go back to “My settings”, and put the draw distance back to 100% if the launcher offers it."),
                    L("Avec des mods : décoche le dernier que tu as ajouté.","With mods: untick the last one you added."),
                    L("Si ça recommence, ouvre « Diagnostic » en bas de cette page : il dit comment ta dernière partie s’est arrêtée, et quoi faire.","If it happens again, open “Health check” at the bottom of this page: it tells how your last session stopped, and what to do.")),
                Reponse("mods",L("Comment marchent les mods ?","How do mods work?"),
                    ModsGpt.MenuEnFenetre?L("Page « Mods » : coche ce que tu veux, puis joue. En jeu, F4 ouvre le menu : à la souris, ou avec les flèches, Entrée et Retour arrière. ","“Mods” page: tick what you want, then play. In game, F4 opens the menu: use the mouse, or the arrow keys, Enter and Backspace. ")+ModsGpt.Outils:
                        L("Page « Mods » : coche ce que tu veux, puis joue. En jeu, F4 ouvre le menu ; les flèches, Entrée et Retour arrière servent à s’y déplacer.","“Mods” page: tick what you want, then play. In game, F4 opens the menu; use the arrow keys, Enter and Backspace to move around."),
                    L("Les mods jouent sur une copie : ta vraie partie ne bouge jamais.","Mods run on a copy: your real game never changes."),
                    L("Seulement en solo et hors ligne.","Solo and offline only.")),
                Reponse("plusieurs",L("Comment jouer à plusieurs ?","How do I play with others?"),
                    L("À l’accueil, clique sur « Plus de choix ».","On the home page, click “More options”."),
                    L("Sur un seul écran : « Même écran ». En jeu, F8 ouvre le menu des joueurs.","On one screen: “Same screen”. In game, F8 opens the players menu."),
                    L("Chacun sur son PC : « À distance, à deux ». L’un crée le salon, l’autre entre le code. C’est encore à l’essai.","Each on their own PC: “Online, for two”. One creates the room, the other types the code. Still experimental.")),
                Reponse("partie",L("Où est ma partie ?","Where is my save?"),
                    L("Sur ce PC. La page « Sauvegardes » montre la dernière, et les copies de sécurité.","On this PC. The “Saves” page shows the latest one and the backup copies."),
                    L("Chaque version du jeu a sa propre partie. Si elle semble avoir disparu, regarde quelle version est choisie dans « Paramètres ».","Each game version has its own save. If yours seems gone, check which version is selected in “Settings”.")));
            page.Children.Add(Briques.Grille(280,3,
                TuilePage(3,L("Le launcher vérifie le jeu et ce PC.","The launcher checks the game and this PC.")),
                TuilePage(6,L("Un fichier à envoyer à quelqu’un qui t’aide.","A file to send to someone who helps you.")),
                TuilePage(7,L("Tout ce que le launcher a fait.","Everything the launcher did."))).Marge(0,4,0,14));
            return page;
        }
    }
}
