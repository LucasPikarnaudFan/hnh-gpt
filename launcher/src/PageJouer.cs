// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media;

namespace Hnh {
    // La première page : le grand bouton, les mods, jouer à plusieurs, l’image, la dernière partie. Rien d’autre, sauf si quelque
    // chose empêche de jouer.
    sealed partial class VuePrincipale {
        // La version choisie, telle qu’elle est sur le disque.
        PaquetVodka PaquetChoisi {get{return EnEssai?new PaquetVodka{Dossier=selection.Root,Cle=selection.Key,NotreBuild=true}:PaquetActif;}}

        FrameworkElement PageJouer(){
            var p=PaquetActif;
            bool joue=LancementVodka.VodkaTourne(), occupee=VersionOccupee;
            bool pret=p.Pret&&!E.Occupe&&E.Charge&&!joue&&!occupee, libre=pret&&!E.JeuLance;
            var page=Ui.Pile(Affiche(pret,joue));
            if(occupee){page.Children.Add(CarteVersionAttendue());return page;}
            foreach(var a in Alertes(p,libre))page.Children.Add(a);
            page.Children.Add(CartePartie(libre));
            if(coopDetails)page.Children.Add(CarteCoopGpt(libre));
            page.Children.Add(CarteImageJouer(libre));
            page.Children.Add(CarteDerniere(true));
            if(E.Maj!=null&&E.Maj.Disponible&&!MajParGitHubIci)
                page.Children.Add(Ui.Carte(Ui.Puce("Alerte",E.Maj.Phrase),Ui.Bouton(L("Mettre à jour le launcher","Update the launcher"),()=>Agir(()=>MettreAJourLanceur(true)),null,!E.Occupe)));
            return page;
        }

        // Le décor, l’état, le titre et le grand bouton.
        FrameworkElement Affiche(bool pret,bool joue){
            var haut=new Grid{MinHeight=292,Margin=new Thickness(-30,0,-30,14)};
            var voileGauche=new LinearGradientBrush{StartPoint=new Point(0,.5),EndPoint=new Point(1,.5)};
            voileGauche.GradientStops.Add(new GradientStop(Color.FromArgb(238,16,11,33),0));
            voileGauche.GradientStops.Add(new GradientStop(Color.FromArgb(150,27,13,51),.31));
            voileGauche.GradientStops.Add(new GradientStop(Color.FromArgb(0,40,16,56),.70));
            haut.Background=voileGauche;
            haut.Children.Add(new Border{VerticalAlignment=VerticalAlignment.Bottom,Height=96,IsHitTestVisible=false,
                Background=new LinearGradientBrush(Color.FromArgb(0,14,12,30),Color.FromRgb(14,12,30),90)});
            haut.Children.Add(Illustration43());
            var devant=new StackPanel{Margin=new Thickness(34,28,22,10)};
            bool libre=E.Charge&&!joue&&!E.Occupe&&!E.JeuLance;
            bool mods=!joue&&ModsActifs;
            bool neuve=!mods&&libre&&EnEssai&&selection.Dual&&ProfilSansPartie(selection.Root);
            var point=new System.Windows.Shapes.Ellipse{Width=8,Height=8,Fill=Ui.B(pret?"Bon":"Alerte"),Margin=new Thickness(1,1,9,0)};
            devant.Children.Add(Ui.RangeeCentree(point,LabelGpt(joue?L("PARTIE EN COURS","GAME RUNNING"):pret?L("PRÊT À JOUER","READY TO PLAY"):E.Charge?L("PAS ENCORE PRÊT","NOT READY YET"):L("CHARGEMENT","LOADING"),12,"Texte")));
            var titre=new StackPanel{HorizontalAlignment=HorizontalAlignment.Left,Margin=new Thickness(6,9,0,10),RenderTransform=new SkewTransform(-9,0)};
            var ligne1=Ui.Etroit(L("MODE","STORY"),54,"Texte",true);ligne1.LineHeight=58;
            var ligne2=Ui.Etroit(L("HISTOIRE","MODE"),67,"Neon",true);ligne2.LineHeight=76;ligne2.Margin=new Thickness(0,-15,0,0);
            titre.Children.Add(ligne1);titre.Children.Add(ligne2);devant.Children.Add(titre);
            string phrase=joue?L("Bon jeu ! Le launcher se met en veille pendant ta partie.","Have fun! The launcher sleeps while you play."):
                VersionOccupee?L("Encore quelques secondes : un fichier du jeu est occupé.","A few more seconds: a game file is busy."):
                mods?L("Avec les mods, sur une copie de ta partie.","With mods, on a copy of your save."):
                neuve?L("Nouvelle partie : aucune sauvegarde pour cette version.","New game: no save yet for this version."):
                L("Ta partie reprend là où tu l’as laissée.","Your game picks up where you left off.");
            devant.Children.Add(LabelGpt(phrase,14,neuve?"Alerte":"Texte").Marge(0,0,0,13));
            string mot=joue?L("PARTIE EN COURS","GAME RUNNING"):mods?L("JOUER AVEC LES MODS","PLAY WITH MODS"):neuve?L("COMMENCER","START"):
                !EnEssai&&Gpt.Trial!="off"?L("LANCER L’ESSAI","START THE TRIAL"):L("CONTINUER","CONTINUE");
            var jouer=Ui.BoutonJouer(mot,()=>Agir(()=>ContinuerPartie()),pret&&!E.JeuLance,haloJouer);
            SurvolGpt(jouer,-2,true);
            var maj=BoutonMajDirecte();
            maj.Margin=new Thickness(0,0,0,10);
            maj.MinHeight=Math.Max(42,maj.MinHeight);
            maj.Focusable=true;
            maj.IsTabStop=true;
            if(String.IsNullOrEmpty(AutomationProperties.GetAutomationId(maj)))
                AutomationProperties.SetAutomationId(maj,"maj-directe");
            devant.Children.Add(Ui.RangeeCentree(jouer,maj));
            haut.Children.Add(devant);
            if(apparition){
                Ambiance.Entree(ligne1,-12,0,180);
                Ambiance.Entree(ligne2,-18,0,230,25);
                Ambiance.Entree(jouer,0,7,180,55);
            }
            return haut;
        }

        // Ce qui empêche ou menace de jouer, et le bouton qui le règle.
        IEnumerable<FrameworkElement> Alertes(PaquetVodka p,bool libre){
            if(!p.Pret)yield return Ui.Carte(Ui.Puce("Mauvais",L("Il manque des fichiers pour jouer : ","Some files are missing: ")+String.Join(", ",p.Manques)+"."),
                p.ManqueVc?Ui.Bouton(InstallUnClic.BoutonVc,()=>Ouvrir(InstallUnClic.LienVcRedist)):Ui.Bouton(L("Voir ce qui ne va pas","See what is wrong"),()=>Aller(3)));
            if(E.Vodka.Repli.Length>0)yield return Ui.Carte(Ui.Puce("Alerte",E.Vodka.Repli));
            if(Gpt.OverlayWarning.Length>0)yield return Ui.Carte(Ui.Puce("Alerte",Gpt.OverlayWarning));
            if(!EnEssai&&Gpt.Trial!="off")yield return Ui.Carte(Ui.Puce("Alerte",L("Essai sur une copie de ta partie : ","Trial on a copy of your save: ")+Gpt.TrialTitle(Gpt.Trial)),
                Ui.Bouton(L("Revenir à ma partie","Back to my game"),()=>{Gpt.ChooseTrial("off");Rafraichir();},null,!E.Occupe&&!E.JeuLance));
            if(EnEssai&&selection==MoteurTest.V1943R4){
                var loin=AlerteDistance(PaquetChoisi,libre);
                if(loin!=null)yield return loin;
            }
            if(E.Diag!=null&&E.Diag.Nombre(Gravite.Bloque)>0)
                yield return Ui.Carte(Ui.Puce("Mauvais",L("Quelque chose empêche le jeu de bien démarrer.","Something is keeping the game from starting properly.")),
                    Ui.Bouton(L("Voir ce qui ne va pas","See what is wrong"),()=>Aller(3)));
        }

        // Comment jouer : sa partie, les mods, ou à plusieurs.
        FrameworkElement CartePartie(bool libre){
            bool present=ModsGpt.Present, bonne=EnEssai&&selection==MoteurTest.V1943R4, on=ModsActifs;
            string dedans="";
            if(on)try{dedans=ModsGpt.Resume(ModsGpt.Lire(),3);}catch(IOException){}catch(UnauthorizedAccessException){}
            var normale=Briques.Carte("jouer-normal","partie",L("Ma partie","My game"),L("Le mode histoire, sans rien changer.","Story mode, nothing changed."),!on,libre,()=>ChangerMods(()=>ModsGpt.Allumer(false)));
            var mods=Briques.Carte("jouer-mods","partie",L("Avec les mods","With mods"),
                !present?L("Pas de mods sur ce PC.","No mods on this PC."):!bonne?L("Avec la version PC43 R4 seulement.","With the PC43 R4 version only."):
                dedans.Length>0?dedans.Substring(0,1).ToUpper(Langue.Culture)+dedans.Substring(1)+".":L("Argent, invincible… sur une copie de ta partie.","Money, god mode… on a copy of your save."),
                on,libre&&present&&bonne,()=>ChangerMods(()=>ModsGpt.Allumer(true)));
            var ici=Briques.Tuile("jouer-coop",Dessins[DessinGroupe],L("Même écran","Same screen"),L("2 à 4 joueurs, une manette chacun.","2 to 4 players, one controller each."),
                ()=>{coopDetails=!coopDetails;Rafraichir();},true);
            ici.Tag=Briques.Fleche(coopDetails);
            var loin=Briques.Tuile("online-43",Dessins[DessinMonde],L("À distance, à deux","Online, for two"),L("Chacun sur son PC. À l’essai.","Each on their own PC. Experimental."),()=>Agir(OuvrirSalon),libre);
            var regler=Ui.Bouton(L("Choisir les mods   ›","Choose the mods   ›"),()=>Aller(11));regler.Margin=new Thickness(12,0,0,0);
            return Ui.Carte(Split(Ui.Section(L("Comment veux-tu jouer ?","How do you want to play?")).Marge(0,0,0,0),regler).Marge(0,0,0,12),
                Briques.Grille(212,4,normale,mods,ici,loin).Marge(0,0,0,6));
        }

        // L’image en deux gestes. Les autres versions du jeu gardent leurs propres boutons.
        FrameworkElement CarteImageJouer(bool libre){
            if(!EnEssai){
                var commun=new IniVodka(PaquetCommun.Reglages);
                return Ui.Pile(PanneauGpt(commun,PaquetActif),EcranGpt(commun,libre));
            }
            if(selection!=MoteurTest.V1943R4)return MoteurTest.Pc43(selection)&&!C21.Private?Rapide43(libre):Profils191(libre);
            var p=PaquetChoisi;
            var ini=new IniVodka(p.Reglages);
            var tout=Ui.Bouton(L("Tous les réglages   ›","All settings   ›"),()=>Aller(5));tout.Margin=new Thickness(12,0,0,0);
            var tete=Split(Ui.Section(L("Image","Graphics")).Marge(0,0,0,0),tout).Marge(0,0,0,12);
            if(!ini.Existe||ini.Erreur.Length>0)
                return Ui.Carte(tete,Ui.Puce("Alerte",L("Les réglages d’image sont illisibles.","The graphics settings cannot be read.")));
            return Ui.Carte(tete,ChoixStyle(p,libre,false),ChoixImages(p,ini,libre,false));
        }

        // La dernière partie, en mots simples.
        FrameworkElement CarteDerniere(bool courte){
            string dossier=EnEssai?selection.Logs:BilanPath;
            var ici=Partie.Lire(dossier,false);
            var carte=Ui.Carte();
            var c=(StackPanel)carte.Child;
            var titre=Ui.Section(L("Ta dernière partie","Your last session")).Marge(0,0,0,0);
            Button suite=null;
            if(courte){suite=Ui.Bouton(L("Toutes mes parties   ›","All my sessions   ›"),()=>Aller(2));suite.Margin=new Thickness(12,0,0,0);}
            c.Children.Add(suite==null?(FrameworkElement)titre.Marge(0,0,0,10):Split(titre,suite).Marge(0,0,0,10));
            if(E.JeuLance||LancementVodka.VodkaTourne()){
                c.Children.Add(Ui.Note(ModsActifs?L("Tu joues en ce moment.","You are playing right now."):L("Tu joues en ce moment. Le résumé arrive à la fin de la partie.","You are playing right now. The summary comes when you quit.")));
                return carte;
            }
            var aussi=AussiAvecMods(ici,L(" : ces parties-là n’ont pas de résumé.",": those sessions have no summary."));
            if(ici==null){
                c.Children.Add(Ui.Note(L("Joue une première fois : le résumé apparaîtra ici.","Play once and the summary will show up here.")));
                if(aussi!=null)c.Children.Add(aussi);
                return carte;
            }
            c.Children.Add(ResumePartie(ici));
            if(aussi!=null)c.Children.Add(aussi);
            var courbe=ici.Normale?GraphGpt(Path.Combine(dossier,"cadence.txt")):null;
            if(courbe!=null){
                c.Children.Add(courbe);
                c.Children.Add(Ui.Txt(L("Les FPS réels du début à la fin de la partie.","Real FPS from start to finish."),12.5,"Doux").Marge(0,0,0,4));
            }
            if(!ici.Normale)c.Children.Add(Ui.Rangee(Ui.Bouton(L("Que faire ?","What can I do?"),()=>{deplies.Add("aide-ferme");Aller(PageAideNo);})));
            return carte;
        }
        FrameworkElement ResumePartie(Partie p){
            var tete=Ui.Puce(p.Normale?"Bon":"Alerte",p.Phrase);
            var chiffres=Briques.Grille(130,4,
                Briques.Chiffre(p.Duree,L("de jeu","played")),
                p.Fps>0?Briques.Chiffre(p.Fps.ToString("0",Langue.Culture),L("FPS réels en moyenne","real FPS on average"),"Neon"):null,
                p.Affiches>p.Fps+1?Briques.Chiffre(p.Affiches.ToString("0",Langue.Culture),L("FPS affichés","FPS on screen")):null,
                p.Bas>0?Briques.Chiffre(p.Bas.ToString("0",Langue.Culture),L("FPS dans les pires moments","FPS at the worst moments")):null);
            return Ui.Pile(tete,chiffres.Marge(0,6,0,2));
        }
    }
    // Une partie finie, relue dans ses deux petits fichiers.
    sealed class Partie {
        internal DateTime Date;
        internal double Fps,Affiches,Bas,Minutes;
        internal long Code;     // celui que Windows a rendu à la fin : 0, tout va bien
        internal bool Normale,Mods;
        internal string Dossier;
        static double Nombre(Dictionary<string,string> d,string cle){
            string v;double n;
            return d.TryGetValue(cle,out v)&&Double.TryParse(v,System.Globalization.NumberStyles.Float,System.Globalization.CultureInfo.InvariantCulture,out n)&&n>0&&n<100000?n:0;
        }
        // Rien si aucune partie n’est écrite là.
        internal static Partie Lire(string dossier,bool mods){
            try{
                string s=Path.Combine(dossier,"session.ini");
                if(!File.Exists(s))return null;
                var m=Gpt.Read(s);var b=Gpt.Read(Path.Combine(dossier,"bilan.ini"));
                string date,code;
                var p=new Partie{Dossier=dossier,Mods=mods,Fps=Nombre(b,"fps"),Affiches=Nombre(b,"fps_aff"),Bas=Nombre(b,"bas"),Minutes=Nombre(b,"minutes")};
                p.Normale=m.TryGetValue("code",out code)&&code=="0";
                Int64.TryParse(code,System.Globalization.NumberStyles.Integer,System.Globalization.CultureInfo.InvariantCulture,out p.Code);
                if(!m.TryGetValue("date",out date)||!DateTime.TryParseExact(date.Trim(),new[]{"dd/MM/yyyy HH:mm","dd/MM/yyyy HH:mm:ss"},System.Globalization.CultureInfo.InvariantCulture,System.Globalization.DateTimeStyles.None,out p.Date))
                    p.Date=File.GetLastWriteTime(s);
                return p;
            }catch(IOException){return null;}catch(UnauthorizedAccessException){return null;}
        }
        // Les plus récentes d’abord.
        internal static List<Partie> Historique(string logs,int combien){
            var l=new List<Partie>();
            string h=Path.Combine(logs,"historique");
            try{
                if(!Directory.Exists(h))return l;
                foreach(string d in Directory.EnumerateDirectories(h).OrderByDescending(x=>Path.GetFileName(x),StringComparer.Ordinal).Take(combien)){
                    var p=Lire(d,false);
                    if(p!=null)l.Add(p);
                }
            }catch(IOException){}catch(UnauthorizedAccessException){}
            return l;
        }
        internal string Duree {get{
            if(Minutes<=0)return "—";
            int n=(int)Math.Round(Minutes);
            return n<1?Langue.L("moins d’une min","under a min"):n<60?n+" min":n/60+" h "+(n%60).ToString("00");
        }}
        int Jours {get{return (DateTime.Today-Date.Date).Days;}}
        // « aujourd’hui à 15:10 », « hier à 15:10 », « 28 décembre à 15:10 ».
        internal string Quand {get{
            string heure=Date.ToString("HH:mm",Langue.Culture);
            return Jours==0?Langue.L("aujourd’hui à ","today at ")+heure:Jours==1?Langue.L("hier à ","yesterday at ")+heure:
                Date.ToString(Langue.L("d MMMM 'à' HH:mm","d MMMM 'at' HH:mm"),Langue.Culture);
        }}
        bool Proche {get{return Jours==0||Jours==1;}}
        // Dans une phrase : « le 28 décembre à 15:10 », puis « du 28 décembre à 15:10 » ou « d’hier à 15:10 ».
        internal string Le {get{return (Proche?"":Langue.L("le ","on "))+Quand;}}
        internal string De {get{return Langue.L(Proche?"d’":"du ","from ")+Quand;}}
        internal string Verdict {get{
            return Fps<=0?"":Fps>=55?Langue.L("très fluide","very smooth"):Fps>=40?Langue.L("fluide","smooth"):Fps>=30?Langue.L("correct","fair"):Langue.L("lent","slow");
        }}
        internal string Phrase {get{
            string q=Le;q=q.Substring(0,1).ToUpper(Langue.Culture)+q.Substring(1);
            return q+(!Normale?Langue.L(" : le jeu s’est fermé tout seul.",": the game closed on its own."):
                Verdict.Length>0?Langue.L(" : jeu ",": ")+Verdict+".":".");
        }}
    }
}
