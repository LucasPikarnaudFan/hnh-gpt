// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;

namespace Hnh {
    // « Mes parties », « Sauvegardes », « Version du jeu », « Paramètres » et « Aide ».
    sealed partial class VuePrincipale {
        // ---------- Mes parties ----------

        FrameworkElement PageParties(){
            if(!EnEssai)return PageGptPerf();
            var page=Ui.Pile(Ui.Titre(L("Mes parties","My sessions"),Ui.Pastille(L("Tes parties avec la version ","Your sessions with version ")+NomVersion+L(". Rien ne quitte ce PC.",". Nothing leaves this PC."))),CarteDerniere(false));
            var avant=Partie.Historique(selection.Logs,12);
            if(avant.Count>0){
                var liste=Ui.Carte(Ui.Section(L("Les parties d’avant","Earlier sessions")));
                var c=(StackPanel)liste.Child;
                c.Children.Add(LignePartie(null));
                foreach(var p in avant){c.Children.Add(LineGpt(.10).Marge(0,3,0,3));c.Children.Add(LignePartie(p));}
                page.Children.Add(liste);
            }
            bool moderne=selection.Modern||selection==MoteurTest.V1919;
            if(moderne)page.Children.Add(Repli("comparer",L("Comparer deux parties","Compare two sessions"),L("FPS, saccades, mémoire et réglages, côte à côte.","FPS, stutters, memory and settings, side by side."),()=>Comparaison24()));
            page.Children.Add(Repli("details",L("Détails techniques","Technical details"),L("Préparation du jeu, latence, mémoire, fichiers de relevés.","Game preparation, latency, memory, measurement files."),()=>Ui.Pile(E.DernierePartie.Count>0?CarteDernierePartie():null,moderne?Pipelines24():null,ResultatEssai(false))));
            return page;
        }
        // Sans partie : les titres des colonnes.
        FrameworkElement LignePartie(Partie p){
            var g=new Grid{Margin=new Thickness(0,3,0,3)};
            foreach(double part in new[]{3.2,1.5,1.5,1.7,2.4})g.ColumnDefinitions.Add(new ColumnDefinition{Width=new GridLength(part,GridUnitType.Star)});
            var mots=p==null?new[]{L("Quand","When"),L("Durée","Length"),L("FPS réels","Real FPS"),L("FPS affichés","On screen"),L("Comment","How it went")}:
                new[]{p.Quand,p.Duree,p.Fps>0?p.Fps.ToString("0",Langue.Culture):"—",p.Affiches>0?p.Affiches.ToString("0",Langue.Culture):"—",
                    !p.Normale?L("fermée toute seule","closed on its own"):p.Verdict.Length>0?p.Verdict:L("courte","short")};
            for(int i=0;i<mots.Length;i++){
                var t=p==null?LabelGpt(mots[i],12):Ui.Txt(mots[i],14,i==4&&!p.Normale?"Alerte":i==0?"Texte":"Doux",i==2);
                if(p!=null&&i==2)t.Foreground=Ui.B("Texte");
                t.Margin=new Thickness(0,0,10,0);
                Grid.SetColumn(t,i);g.Children.Add(t);
            }
            return g;
        }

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
                copies.Count>0?null:Ui.Rangee(Ui.Bouton(L("Ouvrir le dossier de la partie","Open the save folder"),()=>Ouvrir(partie),null,Directory.Exists(partie))).Marge(0,8,0,0)));
            if(copies.Count>0){
                page.Children.Add(CarteCopies(copies,E.Charge&&!VerrouVersion));
                page.Children.Add(Repli("copies-main",L("Le faire à la main","Do it by hand"),L("Avec l’Explorateur de Windows, si le bouton ne marche pas.","With Windows File Explorer, if the button does not work."),()=>
                    Ui.Carte(Ui.Puce("Accent",L("Quitte le jeu, puis ouvre les deux dossiers.","Quit the game, then open both folders.")),
                        Ui.Puce("Accent",L("Mets de côté ce qu’il y a dans le dossier de la partie, puis copie à la place ce qu’il y a dans la dernière copie.","Move what is in the save folder somewhere safe, then copy what is in the latest copy into it instead.")),
                        Ui.Rangee(Ui.Bouton(L("Ouvrir la dernière copie","Open the latest copy"),()=>Ouvrir(Copies.Progression(copies[0]))),
                            Ui.Bouton(L("Ouvrir le dossier de la partie","Open the save folder"),()=>Ouvrir(partie),null,Directory.Exists(partie))).Marge(0,8,0,0))));
            }
            if(ModsGpt.Present)page.Children.Add(Ui.Carte(Ui.Section(L("La partie avec mods","The game with mods")),
                Ui.Note(L("Elle est à part : ce que tu y fais ne change jamais ta vraie partie. Tu peux la refaire depuis ta vraie partie quand tu veux.","It is separate: what you do there never changes your real game. You can remake it from your real game whenever you want.")),
                Ui.Rangee(Ui.Bouton(L("Ouvrir la page Mods   ›","Open the Mods page   ›"),()=>Aller(11)))));
            page.Children.Add(Repli("autres-parties",L("Les autres versions du jeu","The other game versions"),L("Chaque version garde sa propre partie.","Each version keeps its own save."),()=>
                Ui.Carte(Ui.Note(L("Ta partie avec la version ","Your save with version ")+NomVersion+L(" est séparée de celle des autres versions. Changer de version ne déplace et n’efface rien."," is separate from the other versions. Switching versions never moves or deletes anything.")),
                    Ui.Rangee(Ui.Bouton(L("Changer de version   ›","Switch version   ›"),()=>Aller(4)))).Avec(OptionsRetour191())));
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
                    Ui.Puce(ici?"Bon":"Alerte",ici?L("Tu utilises PC43 R4 en solo avec DirectX 12.","You are using PC43 R4 in solo mode with DirectX 12."):
                        L("Une autre version est choisie : ","Another version is selected: ")+NomVersion+"."),
                    ici?null:Ui.Rangee(Ui.Bouton(L("Prendre PC43 R4","Use PC43 R4"),()=>ChoisirMoteur(r4),"Principal",libre))));
            }
            page.Children.Add(Ui.Carte(Ui.Section(L("Toutes les versions","All versions")),
                Ui.Note(L("Les anciennes restent là pour comparer, ou si la plus récente pose problème.","The older ones stay here to compare, or in case the newest one causes trouble.")),
                ChoixMoteur(libre).Marge(0,2,0,6)));
            page.Children.Add(Ui.Carte(Ui.Section(L("Console imitée","Console to imitate")),
                Ui.Note(L("Series X : la plus belle image. Series S : plus légère, pour les petites cartes graphiques. Une seule installation suffit. Les sauvegardes sont indépendantes.","Series X: the best picture. Series S: lighter, for smaller graphics cards. One installation works for both. Saves are separate.")),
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
        // Une grande case qui mene a une page.
        Button TuilePage(int n,string aide){
            var b=Briques.Tuile("aller-"+n,IconeDe(n),NomPage(n),aide,()=>Aller(n));
            b.Background=Ui.B("Carte");
            return b;
        }
        FrameworkElement PageParametres(){
            return Ui.Pile(Ui.Titre(L("Paramètres","Settings")),
                Ui.Carte(Ui.Section(L("Langue","Language")),
                    Ui.Note(L("Tout le launcher change de langue. Le jeu garde la sienne.","The whole launcher switches. The game keeps its own language.")),ChoixLangue(true).Marge(0,2,0,8)),
                Ui.Carte(Ui.Section(L("Apparence","Appearance")),
                    Briques.Interrupteur("animations",L("Animations","Animations"),L("Elles s’arrêtent toutes seules pendant que tu joues.","They stop on their own while you play."),Ambiance.AnimationLocale,true,ChoisirAnimations)),
                Briques.Grille(330,2,
                    TuilePage(4,L("Choisir la version du jeu, Series X ou Series S.","Choose the game version, Series X or Series S.")),
                    TuilePage(1,L("Chercher une nouvelle version du launcher.","Look for a new version of the launcher.")),
                    TuilePage(9,L("Tous les réglages techniques, sans exception.","Every technical setting, without exception.")),
                    TuilePage(10,L("Chercher ce qui ralentit le jeu sur ce PC.","Find out what slows the game down on this PC."))));
        }

        // ---------- Aide ----------

        FrameworkElement Reponse(string id,string question,params string[] etapes){
            return Repli("aide-"+id,question,null,()=>{
                var carte=Ui.Carte();
                foreach(string e in etapes)((StackPanel)carte.Child).Children.Add(Ui.Puce("Accent",e));
                return carte;
            });
        }
        FrameworkElement PageAide(){
            var page=Ui.Pile(Ui.Titre(L("Aide","Help"),Ui.Pastille(L("Clique sur une question.","Click a question."))),
                Reponse("jouer",L("Comment je joue ?","How do I play?"),
                    L("Page « Jouer », clique sur le grand bouton. Le premier chargement est le plus long : le jeu prépare ses effets.","On the “Play” page, click the big button. The first loading is the longest: the game prepares its effects."),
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
                    L("Sur un seul écran : page « Jouer », « Même écran ». En jeu, F8 ouvre le menu des joueurs.","On one screen: “Play” page, “Same screen”. In game, F8 opens the players menu."),
                    L("À distance, à deux : page « Jouer », « À distance ». L’un crée le salon, l’autre entre le code. C’est encore à l’essai.","Online for two: “Play” page, “Online”. One creates the room, the other types the code. Still experimental.")),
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
