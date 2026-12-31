// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Shapes;
using Path=System.IO.Path;

namespace Hnh {
    // Un grand titre aux lettres serrées, sur une ligne ou plusieurs.
    sealed class TitreSerre : FrameworkElement {
        readonly string[] lignes;
        readonly double taille,interligne,serre;
        readonly Brush couleur;
        readonly GlyphTypeface police;
        internal TitreSerre(double taille,double interligne,double serre,Brush couleur,params string[] lignes){
            this.lignes=lignes;this.taille=taille;this.interligne=interligne;this.serre=serre;this.couleur=couleur;
            foreach(string f in new[]{"Segoe UI Variable Display","Segoe UI","Arial"})
                if(new Typeface(new FontFamily(f),FontStyles.Normal,FontWeights.Bold,FontStretches.Normal).TryGetGlyphTypeface(out police))break;
            AutomationProperties.SetName(this,String.Join(" ",lignes));
        }
        sealed class Pair : System.Windows.Automation.Peers.FrameworkElementAutomationPeer {
            internal Pair(TitreSerre t):base(t){}
            protected override System.Windows.Automation.Peers.AutomationControlType GetAutomationControlTypeCore(){return System.Windows.Automation.Peers.AutomationControlType.Text;}
        }
        protected override System.Windows.Automation.Peers.AutomationPeer OnCreateAutomationPeer(){return new Pair(this);}
        IEnumerable<ushort> Signes(string l){ushort g;return l.Select(c=>police.CharacterToGlyphMap.TryGetValue(c,out g)?g:(ushort)0);}
        double Avance(ushort g){return (police.AdvanceWidths[g]+serre)*taille;}
        internal double Largeur {get{return police==null?0:lignes.Max(l=>Signes(l).Sum(g=>Avance(g)));}}
        protected override Size MeasureOverride(Size d){return new Size(Math.Min(Largeur,d.Width),lignes.Length*interligne);}
        protected override void OnRender(DrawingContext dc){
            if(police==null)return;
            double dpi=VisualTreeHelper.GetDpi(this).PixelsPerDip;
            for(int i=0;i<lignes.Length;i++){
                var s=Signes(lignes[i]).ToArray();
                if(s.Length==0)continue;
                // La hauteur d’une capitale, centrée dans la ligne.
                double bas=i*interligne+(interligne+police.CapsHeight*taille)/2;
                dc.DrawGlyphRun(couleur,new GlyphRun(police,0,false,taille,(float)dpi,s,new Point(0,bas),s.Select(g=>Avance(g)).ToArray(),null,null,null,null,null,null));
            }
        }
    }
    // Une chose à savoir avant de jouer : en deux lignes sur l’accueil, en entier sur sa page.
    sealed class Avis {
        internal string Id,Couleur="Alerte",Texte;
        // (Faits à la demande : un bouton n’a qu’une place à la fois, et la carte se dessine à plusieurs tailles.)
        internal Func<Button[]> Boutons=()=>new Button[0];
        internal Func<FrameworkElement> Entier;
    }
    // Montre la plus grande des versions qui tient dans la hauteur donnée.
    sealed class AuPlusGrand : Panel {
        internal Func<int,FrameworkElement> Faire;
        internal int De,A=3;
        readonly FrameworkElement[] faits=new FrameworkElement[4];
        int pose=-1;
        Size vue;
        internal int Niveau {get{return pose;}}
        // La largeur a changé : tout est à refaire à la nouvelle taille.
        internal void Oublier(){Array.Clear(faits,0,faits.Length);pose=-1;InvalidateMeasure();}
        protected override Size MeasureOverride(Size d){
            if(pose<0||vue!=d){
                vue=d;
                for(int n=De;n<=A;n++){
                    if(pose!=n){Children.Clear();Children.Add(faits[n]??(faits[n]=Faire(n)));pose=n;}
                    Children[0].Measure(new Size(d.Width,n==A?d.Height:Double.PositiveInfinity));
                    if(Children[0].DesiredSize.Height<=d.Height)break;
                }
            }else Children[0].Measure(new Size(d.Width,pose==A?d.Height:Double.PositiveInfinity));
            return Children[0].DesiredSize;
        }
        protected override Size ArrangeOverride(Size t){Children[0].Arrange(new Rect(t));return t;}
    }
    // La première page : le grand H, et une carte de verre avec tout ce qu’il faut pour jouer, rien d’autre. Ce qui empêche ou menace de jouer
    // s’y dit en deux lignes ; le reste est à un clic.
    sealed partial class VuePrincipale {
        // La version choisie, telle qu’elle est sur le disque.
        PaquetVodka PaquetChoisi {get{return EnEssai?new PaquetVodka{Dossier=selection.Root,Cle=selection.Key,NotreBuild=true}:PaquetActif;}}

        // Les tailles de la carte, de la plus grande (celle de la photo) à la plus serrée.
        sealed class Tailles {
            internal double Cote,Haut,Bas,Coin,Etat,SousEtat,Titre,SousTitre,SousTrait,Etiquette,SousEtiquette,Choix,Lettres,SousChoix,Rangee,Nom,Commandes,AvantJouer,Jouer,JouerLettres,AvantFin;
            internal bool UneLigne;
            // La carte graphique et la manette : la largeur du plus grand dessin, puis où commencent le nom et les positions.
            internal double Dessin {get{return Cote>=50?44:36;}}
            internal double Colonne {get{return Cote>=50?70:58;}}
        }
        static readonly Tailles[] Niveaux={
            new Tailles{Cote=52,Haut=48,Bas=22,Coin=46,Etat=19.5,SousEtat=24,Titre=67,SousTitre=28,SousTrait=20,Etiquette=13.5,SousEtiquette=13,Choix=68,Lettres=20,SousChoix=12,Rangee=50,Nom=20.5,Commandes=42,AvantJouer=26,Jouer=78,JouerLettres=27.5,AvantFin=10},
            new Tailles{Cote=50,Haut=38,Bas=22,Coin=42,Etat=18,SousEtat=12,Titre=46,UneLigne=true,SousTitre=16,SousTrait=16,Etiquette=13.5,SousEtiquette=10,Choix=60,Lettres=18,SousChoix=9,Rangee=46,Nom=18.5,Commandes=40,AvantJouer=18,Jouer=70,JouerLettres=24,AvantFin=9},
            new Tailles{Cote=40,Haut=24,Bas=13,Coin=36,Etat=16,SousEtat=6,Titre=38,UneLigne=true,SousTitre=11,SousTrait=11,Etiquette=13,SousEtiquette=7,Choix=48,Lettres=16,SousChoix=4,Rangee=42,Nom=17,Commandes=38,AvantJouer=12,Jouer=58,JouerLettres=21,AvantFin=5},
            new Tailles{Cote=34,Haut=17,Bas=9,Coin=32,Etat=15,SousEtat=3,Titre=33,UneLigne=true,SousTitre=8,SousTrait=8,Etiquette=13,SousEtiquette=5,Choix=44,Lettres=15,SousChoix=2,Rangee=38,Nom=16,Commandes=36,AvantJouer=8,Jouer=52,JouerLettres=19,AvantFin=3},
        };

        FrameworkElement PageJouer(){
            var p=PaquetActif;
            bool joue=jeuVu||E.JeuLance;
            var etat=EtatPartie();
            // Un fichier du jeu qui a disparu n’est pas un fichier occupé : l’état le dit.
            bool occupee=VersionOccupee&&etat.Cle!="fichier"&&etat.Cle!="absent";
            bool libre=p.Pret&&!E.Occupe&&E.Charge&&!joue&&!occupee, pret=etat.Pret&&libre;
            eteint=!pret&&!joue&&!occupee;
            var avis=joue||occupee?new List<Avis>():TousLesAvis(etat,libre);
            var derniere=joue?null:DernierePartie();
            if(!joue)CarteVideo.Lire(()=>{if(pageAccueil!=null&&question==null&&CarteVideo.Nom!=carteVue)Rafraichir();});
            carteVue=CarteVideo.Nom;
            var hote=new AuPlusGrand{Faire=n=>CarteAccueil(Niveaux[n],n,etat,avis,derniere,pret,libre,joue,occupee),De=avis.Count>0||joue||occupee?1:0,
                HorizontalAlignment=joue?HorizontalAlignment.Center:HorizontalAlignment.Right,VerticalAlignment=VerticalAlignment.Center,Margin=joue?new Thickness(0,0,0,HautBarre):new Thickness(0,8,30,18),Width=largeurCarte};
            var page=new Grid();
            page.Children.Add(hote);
            carteAccueil=hote;
            pageAccueil=page;
            if(apparition)Ambiance.Entree(hote,14,0,260,40);
            return page;
        }
        AuPlusGrand carteAccueil;
        string carteVue="";

        static Brush Degrade(double x,double y,double x2,double y2,params object[] arrets){
            var b=new LinearGradientBrush{StartPoint=new Point(x,y),EndPoint=new Point(x2,y2)};
            for(int i=0;i<arrets.Length;i+=2)b.GradientStops.Add(new GradientStop((Color)ColorConverter.ConvertFromString((string)arrets[i]),Convert.ToDouble(arrets[i+1])));
            b.Freeze();return b;
        }
        // Le verre de la carte : le fond de la fenêtre, flou, qui se devine ; du bleu par-dessus, plus vif du côté de la lumière ; un reflet en haut
        // et un bord clair. Rien n’est calculé à chaque image.
        static readonly Brush VerreGrand=Degrade(0,.05,1,.6,"#C4105CB8",0,"#C2154E9C",.34,"#C61B3F80",.68,"#CC1B3468",1),
            RefletGrand=Degrade(0,0,0,1,"#3DD2E8FF",0,"#14BFDCFF",.09,"#00BFDCFF",.24,"#00081538",.6,"#38050D24",1),
            BordGrand=Degrade(0,0,1,.3,"#F075BDFF",0,"#B88CBCEE",.4,"#9E9DB8E4",1);

        FrameworkElement CarteAccueil(Tailles t,int niveau,EtatJouer etat,List<Avis> avis,Partie derniere,bool pret,bool libre,bool joue,bool occupee){
            var pile=new StackPanel{Margin=new Thickness(t.Cote,t.Haut,t.Cote,t.Bas)};
            // L’état, et à droite la date de la sauvegarde qui va reprendre.
            var point=new Ellipse{Width=13,Height=13,Fill=Ui.B(joue?"Bon":occupee?"Alerte":etat.Couleur),Margin=new Thickness(5,2,15,0),VerticalAlignment=VerticalAlignment.Center};
            var mot=Ui.Txt(occupee?L("Encore quelques secondes","A few more seconds"):etat.Titre,t.Etat,"Texte",true);
            mot.TextWrapping=TextWrapping.NoWrap;mot.VerticalAlignment=VerticalAlignment.Center;
            var haut=new DockPanel{LastChildFill=false};
            haut.Children.Add(point);haut.Children.Add(mot);
            var sauvee=joue||occupee?new string[0]:PhrasesSauvegarde(libre);
            if(sauvee.Length>0){
                var s=Ui.Txt("",13.5,"Doux");s.TextWrapping=TextWrapping.NoWrap;s.VerticalAlignment=VerticalAlignment.Center;s.Margin=new Thickness(10,2,0,0);
                // La première qui tient à côté de l’état (33 : le point et ses marges).
                var partout=new Size(Double.PositiveInfinity,Double.PositiveInfinity);
                mot.FontFamily=s.FontFamily=Ui.Police;mot.Measure(partout);
                foreach(string x in sauvee){s.Text=x;s.Measure(partout);if(s.DesiredSize.Width<=largeurCarte-2*t.Cote-33-mot.DesiredSize.Width)break;}
                DockPanel.SetDock(s,Dock.Right);haut.Children.Add(s);
            }
            pile.Children.Add(haut);
            // Le titre, sur deux lignes comme en grand, ou sur une.
            double large=largeurCarte-2*t.Cote, taille=t.Titre;
            Func<double,TitreSerre> titre=c=>t.UneLigne?new TitreSerre(c,c*1.16,-.03,Ui.B("Texte"),"Grand Theft Auto VI"):new TitreSerre(c,c*.95,-.04,Ui.B("Texte"),"Grand Theft","Auto VI");
            var grand=titre(taille);
            if(grand.Largeur>large)grand=titre(Math.Floor(taille*large/grand.Largeur*2)/2);
            grand.HorizontalAlignment=HorizontalAlignment.Left;
            pile.Children.Add(grand.Marge(-2,t.SousEtat,0,0));
            if(joue||occupee){
                pile.Children.Add(Briques.Trait(t.SousTitre,t.SousTrait));
                pile.Children.Add(joue?Ui.Txt(L("Bon jeu ! Le launcher se met en veille pendant ta partie : il ne prend presque rien à ton PC.","Have fun! The launcher sleeps while you play: it takes almost nothing from your PC."),16,"Doux"):SuiteVersionAttendue());
            }else{
                // Rien à signaler : la place peut servir, une seule fois, à proposer « Auto » (Objectif60.cs).
                var bande=avis.Count>0?BandeAvis(avis,niveau):Bande60(derniere,niveau,libre);
                if(bande!=null)pile.Children.Add(bande.Marge(-8,t.SousTitre-4,-8,0));
                pile.Children.Add(Briques.Trait(bande!=null?t.SousTitre-2:t.SousTitre,t.SousTrait));
                pile.Children.Add(Split(Briques.Etiquette(L("Partie","Game"),t.Etiquette),LienPlus()));
                pile.Children.Add(ChoixPartie(t,libre).Marge(0,t.SousEtiquette-2,0,t.SousChoix));
                pile.Children.Add(LigneCarteVideo(t));
                if(CommandesAuChoix)pile.Children.Add(LigneCommandes(t,libre).Marge(0,2,0,0));
            }
            if(joue&&CodeSession.Hote)pile.Children.Add(CarteCodeSession());
            else if(!occupee)pile.Children.Add(MenusEnJeu(niveau>=2));
            pile.Children.Add(GrandBouton(t,etat,pret,joue).Marge(-18,t.AvantJouer,-18,0));
            pile.Children.Add(LigneDerniere(derniere,joue).Marge(0,t.AvantFin,-13,0));
            var g=new Grid();
            g.Children.Add(new Plaque{Rayon=t.Coin,Background=joue?Ui.B("CarteDense"):fondCarte,IsHitTestVisible=false});
            if(!joue)g.Children.Add(new Plaque{Rayon=t.Coin,Background=VerreGrand,IsHitTestVisible=false});
            g.Children.Add(new Plaque{Rayon=t.Coin,Background=RefletGrand,BorderBrush=BordGrand,Trait=1.5,IsHitTestVisible=false});
            g.Children.Add(niveau<3?(UIElement)pile:new ScrollViewer{Content=pile,VerticalScrollBarVisibility=ScrollBarVisibility.Auto,HorizontalScrollBarVisibility=ScrollBarVisibility.Disabled,Focusable=false});
            return g;
        }

        // De la plus complète à la plus courte.
        string[] PhrasesSauvegarde(bool libre){
            var rien=new string[0];
            if(!E.Charge||!EnEssai)return rien;
            try{
                if(!ModsActifs&&libre&&selection.Dual&&ProfilSansPartie(selection.Root))return new[]{L("Nouvelle partie","New game")};
                var q=ModsActifs?Copies.DerniereDans(ModsGpt.Progression):Copies.Sauvegarde(selection.Root);
                return q==null?rien:new Partie{Date=q.Value}.DeAuChoix.Select(x=>L("Sauvegarde ","Saved ")+x).ToArray();
            }catch(IOException){return rien;}catch(UnauthorizedAccessException){return rien;}
        }

        // « Ma partie » ou « Avec les mods » : le grand bouton lance l’une ou l’autre.
        FrameworkElement ChoixPartie(Tailles t,bool libre){
            bool present=ModsGpt.Present, bonne=EnEssai&&selection==MoteurTest.V1943R4, on=ModsActifs;
            string dedans="";
            if(on)try{dedans=ModsGpt.Resume(ModsGpt.Lire(),3);}catch(IOException){}catch(UnauthorizedAccessException){}
            return Briques.PositionsDe("partie",L("Ce que lance le bouton Jouer","What the Play button starts"),libre,t.Choix,t.Lettres,true,
                new Position("jouer-normal",L("Ma partie","My game"),!on,()=>ChangerMods(()=>ModsGpt.Allumer(false))){Bulle=L("Le mode histoire, sans rien changer.","Story mode, nothing changed.")},
                new Position("jouer-mods",L("Avec les mods","With mods"),on,()=>ChangerMods(()=>ModsGpt.Allumer(true))){Libre=present&&bonne,
                    Bulle=!present?L("Pas de mods sur ce PC.","No mods on this PC."):!bonne?L("Avec la version PC43 R4 seulement.","With the PC43 R4 version only."):
                        dedans.Length>0?dedans.Substring(0,1).ToUpper(Langue.Culture)+dedans.Substring(1)+".":L("Argent, invincible… sur une copie de ta partie.","Money, god mode… on a copy of your save.")});
        }
        FrameworkElement LienPlus(){
            var d=new StackPanel{Orientation=Orientation.Horizontal};
            d.Children.Add(Ui.Txt(L("Plus de choix","More options"),14,"Doux"));
            var f=Icones.Voir(Icones.Droite,14,Ui.B("Doux"),2.6);f.Margin=new Thickness(4,2,0,0);d.Children.Add(f);
            var b=new Button{Style=Ui.S("Lien"),Content=d,Margin=new Thickness(0,-5,-12,-5)};
            b.Click+=(s,e)=>Aller(PagePlusieursNo);
            return b.Nomme("plus-de-choix",L("Plus de choix","More options"),L("À plusieurs, sur le même écran ou à distance ; les mods ; la version du jeu.","Playing together, on the same screen or online; mods; game version."));
        }
        // La carte graphique ; un clic ouvre « Image ».
        FrameworkElement LigneCarteVideo(Tailles t){
            string nom=CarteVideo.Nom;
            var b=Briques.LigneDe("ligne-carte",Icones.CarteVideo,nom.Length>0?nom:L("Régler l’image","Graphics settings"),null,()=>Aller(5),true,t.Nom,t.Dessin,t.Colonne-t.Dessin);
            b.MinHeight=t.Rangee;
            AutomationProperties.SetName(b,(nom.Length>0?nom+", ":"")+L("régler l’image","graphics settings"));
            b.ToolTip=L("Régler l’image","Graphics settings");
            return b;
        }
        FrameworkElement LigneCommandes(Tailles t,bool libre){
            var d=new DockPanel{LastChildFill=true};
            double cote=Math.Round(t.Dessin*.68);
            var i=Icones.Voir(Icones.Manette,cote,Ui.B("Texte"),1.7);i.VerticalAlignment=VerticalAlignment.Center;i.Margin=new Thickness((t.Dessin-cote)/2,0,t.Colonne-(t.Dessin+cote)/2,0);
            DockPanel.SetDock(i,Dock.Left);d.Children.Add(i);
            var p=PaquetChoisi;
            string c=ChoixCommandes.Lire(p);
            Func<string,string,Position> un=(cle,nom)=>new Position("commandes-"+cle,nom,c==cle,()=>{
                try{ChoixCommandes.Choisir(p,cle);}catch(IOException e){Dire(e.Message,"Alerte");}catch(UnauthorizedAccessException e){Dire(e.Message,"Alerte");}
                Rafraichir();
            }){Bulle=ChoixCommandes.Phrase(cle)};
            d.Children.Add(Briques.PositionsDe("commandes",L("Avec quoi tu joues","What you play with"),libre,t.Commandes,14.5,false,
                un(ChoixCommandes.Auto,"Auto"),un(ChoixCommandes.Clavier,L("Clavier et souris","Keyboard and mouse")),un(ChoixCommandes.Manette,L("Manette","Controller"))));
            return d;
        }
        FrameworkElement GrandBouton(Tailles t,EtatJouer etat,bool pret,bool joue){
            string mot=L("Jouer","Play");
            var b=new Button{Style=Ui.S("Jouer"),Content=mot,IsEnabled=pret&&!E.JeuLance,FontSize=t.JouerLettres,Height=t.Jouer,MinHeight=0,MinWidth=0,Margin=new Thickness(0),HorizontalAlignment=HorizontalAlignment.Stretch};
            b.Click+=(s,e)=>Agir(()=>ContinuerPartie());
            AutomationProperties.SetAutomationId(b,"jouer");
            AutomationProperties.SetName(b,mot+(joue?L(", une partie est déjà en cours",", a game is already running"):ModsActifs?L(", avec les mods",", with mods"):""));
            return b;
        }
        // En bas à droite : les FPS de la dernière partie ; un clic ouvre « Mes parties ».
        FrameworkElement LigneDerniere(Partie p,bool joue){
            var d=new StackPanel{Orientation=Orientation.Horizontal};
            if(p!=null&&p.Fps>0){
                d.Children.Add(Ui.Txt(L("Dernière session","Last session"),15.5,"Doux"));
                var n=Ui.Txt(DerniereSession.Fps(p),16,"Texte",true);n.Margin=new Thickness(9,0,0,0);n.TextWrapping=TextWrapping.NoWrap;d.Children.Add(n);
            }else d.Children.Add(Ui.Txt(p!=null?L("Dernière session","Last session"):L("Mes parties","My sessions"),15,"Doux"));
            var f=Icones.Voir(Icones.Dehors,18,Ui.B("Texte"),1.7);f.Margin=new Thickness(9,2,0,0);f.VerticalAlignment=VerticalAlignment.Center;d.Children.Add(f);
            var b=new Button{Style=Ui.S("Lien"),Content=d,HorizontalAlignment=HorizontalAlignment.Right,Padding=new Thickness(12,3,8,4),IsEnabled=!joue};
            b.Click+=(s,e)=>Aller(2);
            string detail=p==null?L("Pas encore de session.","No session yet."):DerniereSession.Detail(p)+"\n"+DerniereSession.Bulle(p);
            return b.Nomme("derniere-session",L("Mes parties","My sessions")+(p!=null&&p.Fps>0?", "+L("dernière session","last session")+" "+DerniereSession.Fps(p):""),detail);
        }

        // ---------- Ce qu’il faut savoir avant de jouer ----------

        // En une bande : la première chose à savoir, ce qui la règle, et le nombre des autres.
        FrameworkElement BandeAvis(List<Avis> avis,int niveau){
            var a=avis[0];
            var pile=new StackPanel();
            var d=new DockPanel{LastChildFill=true};
            var i=Ui.Icone(a.Couleur,20);i.VerticalAlignment=VerticalAlignment.Top;i.Margin=new Thickness(0,1,11,0);
            DockPanel.SetDock(i,Dock.Left);d.Children.Add(i);
            var t=Ui.Txt(a.Texte,14);
            t.TextTrimming=TextTrimming.CharacterEllipsis;t.MaxHeight=t.LineHeight*(niveau<2?3:2);t.ToolTip=a.Texte;
            d.Children.Add(t);
            pile.Children.Add(d);
            var suite=Ui.Rangee();
            foreach(var b in a.Boutons()){b.MinHeight=31;b.FontSize=13.5;b.Padding=new Thickness(13,2,13,4);b.Margin=new Thickness(0,0,8,0);suite.Children.Add(b);}
            var voir=new Button{Style=Ui.S("Lien"),Foreground=Ui.B("Texte"),Content=avis.Count>1?L("Voir tout (","See all (")+avis.Count+")":L("En savoir plus","Learn more"),FontSize=13.5,Padding=new Thickness(9,4,9,5)};
            voir.Click+=(s,e)=>Aller(PageAvisNo);
            voir.Nomme("avis-voir",L("À savoir avant de jouer","Before you play"));
            suite.Children.Add(voir);
            pile.Children.Add(suite.Marge(niveau<2?31:0,8,0,0));
            var c=a.Couleur=="Mauvais"?Color.FromArgb(40,255,156,150):Color.FromArgb(34,255,212,142);
            var bande=new Border{Background=new SolidColorBrush(c),BorderBrush=new SolidColorBrush(Color.FromArgb(120,c.R,c.G,c.B)),BorderThickness=new Thickness(1),CornerRadius=new CornerRadius(20),
                Padding=new Thickness(14,10,12,10),Child=pile};
            AutomationProperties.SetAutomationId(bande,"avis");
            return bande;
        }
        // Ce qui empêche de jouer, puis ce qui est arrivé à la dernière partie, puis ce qui peut gêner.
        List<Avis> TousLesAvis(EtatJouer etat,bool libre){
            var l=new List<Avis>();
            var p=PaquetActif;
            // « Un instant… » ne dure pas : la ligne du haut le dit, sans une bande qui apparaît puis s’en va.
            bool passe=etat.Cle=="chargement"||etat.Cle=="occupe";
            // L’état sait ce qui manque, et le bouton qui le règle.
            bool serre=etat.Cle=="memoire"||etat.Cle=="place";
            Avis ici=etat.Phrase.Length==0||etat.Couleur=="Bon"||passe?null:
                new Avis{Id=serre?"place":"etat",Couleur=etat.Couleur,Texte=etat.Phrase,
                    Boutons=()=>etat.Bouton.Length>0&&etat.Regler!=null?new[]{Ui.Bouton(etat.Bouton,etat.Regler)}:new Button[0]};
            // (La mémoire et le disque peuvent manquer ensemble : la carte entière dit les deux.)
            if(serre&&ici!=null)ici.Entier=()=>{var q=Place.Lire(PaquetChoisi.Dossier);return q.MemoireJuste||q.DisqueJuste?CartePlace(q):Ui.Carte(Ui.Puce("Bon",L("Il y a de nouveau assez de place : tu peux jouer.","There is enough room again: you can play.")));};
            if(ici!=null&&!etat.Pret)l.Add(ici);
            else if(ici==null&&!passe&&!p.Pret&&E.Charge){
                bool vc=p.ManqueVc;
                l.Add(new Avis{Id="manque",Couleur="Mauvais",Texte=L("Il manque des fichiers pour jouer : ","Some files are missing: ")+String.Join(", ",p.Manques)+".",
                    Boutons=()=>new[]{vc?Ui.Bouton(InstallUnClic.BoutonVc,()=>Ouvrir(InstallUnClic.LienVcRedist)):Ui.Bouton(L("Voir ce qui ne va pas","See what is wrong"),()=>Aller(3))}});
            }
            var panne=AvisFinMods(libre);
            if(panne!=null)l.Add(panne);
            if(ici!=null&&etat.Pret)l.Add(ici);
            if(etat.Cle!="diagnostic"&&E.Diag!=null&&E.Diag.Nombre(Gravite.Bloque)>0)
                l.Add(new Avis{Id="diagnostic",Couleur="Mauvais",Texte=L("Quelque chose empêche le jeu de bien démarrer.","Something is keeping the game from starting properly."),Boutons=()=>new[]{Ui.Bouton(L("Voir ce qui ne va pas","See what is wrong"),()=>Aller(3))}});
            if(E.Vodka.Repli.Length>0)l.Add(new Avis{Id="repli",Texte=E.Vodka.Repli});
            if(Gpt.OverlayWarning.Length>0)l.Add(new Avis{Id="affichage",Texte=Gpt.OverlayWarning});
            if(!EnEssai&&Gpt.Trial!="off")l.Add(new Avis{Id="essai",Texte=L("Essai sur une copie de ta partie : ","Trial on a copy of your save: ")+Gpt.TrialTitle(Gpt.Trial),
                Boutons=()=>new[]{Ui.Bouton(L("Revenir à ma partie","Back to my game"),()=>{Gpt.ChooseTrial("off");Rafraichir();},null,!E.Occupe&&!E.JeuLance)}});
            if(EnEssai&&selection==MoteurTest.V1943R4){
                var choisi=PaquetImage;
                int d=Styles.Distance(choisi);
                if(d>100)l.Add(new Avis{Id="distance",Texte=L("La distance d’affichage est à ","Draw distance is set to ")+Langue.Pourcent(d)+L(" : le jeu peut se fermer tout seul.",": the game may close on its own."),Entier=()=>AlerteDistance(choisi,libre),
                    Boutons=()=>new[]{Button24("distance",L("Remettre à 100\u00a0%","Back to 100%"),false,libre,()=>ImageR4(choisi,Styles.DistanceNormale,L("Distance d’affichage à 100\u00a0% pour la prochaine partie.","Draw distance back to 100% for your next session.")))}});
            }
            var place=serre?null:AvisPlace(libre,etat.Cle=="disque");
            if(place!=null)l.Add(place);
            if(E.Maj!=null&&E.Maj.Disponible&&!MajParGitHubIci)
                l.Add(new Avis{Id="maj",Couleur="Accent",Texte=E.Maj.Phrase,Boutons=()=>new[]{Ui.Bouton(L("Mettre à jour le launcher","Update the launcher"),()=>Agir(()=>MettreAJourLanceur(true)),null,!E.Occupe)}});
            return l;
        }
        // La même chose en entier, sur sa page.
        FrameworkElement PageAvis(){
            bool joue=jeuVu||E.JeuLance;
            var p=PaquetActif;
            bool libre=p.Pret&&!E.Occupe&&E.Charge&&!joue&&!VersionOccupee;
            var page=Ui.Pile(Ui.Titre(NomPage(PageAvisNo)));
            if(VersionOccupee){page.Children.Add(CarteVersionAttendue());return page;}
            var avis=joue?new List<Avis>():TousLesAvis(EtatPartie(),libre);
            foreach(var a in avis){
                var boutons=a.Boutons();
                page.Children.Add(a.Entier!=null?a.Entier():Ui.Carte(Ui.Puce(a.Couleur,a.Texte),boutons.Length==0?null:Ui.Rangee(boutons).Marge(0,6,0,0)));
            }
            if(avis.Count==0)page.Children.Add(Ui.Carte(Ui.Puce("Bon",joue?L("Une partie est en cours : tout va bien.","A game is running: all good."):L("Rien à signaler : tu peux jouer.","Nothing to report: you can play."))));
            return page;
        }

        // ---------- « Plus de choix » ----------

        FrameworkElement PagePlusieurs(){
            bool joue=jeuVu||E.JeuLance;
            var p=PaquetActif;
            bool libre=p.Pret&&!E.Occupe&&E.Charge&&!joue&&!VersionOccupee;
            var page=Ui.Pile(Ui.Titre(NomPage(PagePlusieursNo),Ui.Pastille(L("D’autres façons de jouer.","Other ways to play."))));
            page.Children.Add(Ui.Section(L("À plusieurs","Together")));
            var ici=Briques.Tuile("jouer-coop",Icones.Groupe,L("Même écran","Same screen"),L("2 à 4 joueurs, une manette chacun.","2 to 4 players, one controller each."),()=>{coopDetails=!coopDetails;Rafraichir();},true);
            ici.Tag=Briques.Fleche(coopDetails);
            var loin=Briques.Tuile("online-43",Icones.Personne,L("À distance, à deux","Online, for two"),L("Chacun sur son PC. À l’essai.","Each on their own PC. Experimental."),()=>Agir(OuvrirSalon),libre);
            var club=!Online.Allume?null:Briques.Tuile("plusieurs-club",Icones.Monde,NomPage(PageOnlineNo),L("Avec tes amis, chacun chez soi. Jusqu’à 4 joueurs.","With your friends, each at home. Up to 4 players."),()=>Aller(PageOnlineNo));
            page.Children.Add(Briques.Grille(330,2,new UIElement[]{club,ici,loin}.Where(t=>t!=null).ToArray()).Marge(0,0,0,16));
            if(coopDetails)page.Children.Add(CarteCoopGpt(libre));
            page.Children.Add(Briques.Groupe(L("Et aussi","Also"),
                Briques.Ligne("choisir-mods",Icones.Boite,L("Choisir les mods","Choose the mods"),ModsActifs?L("Allumés","On"):L("Éteints","Off"),()=>Aller(11)),
                Briques.Ligne("choisir-version",Icones.Versions,L("Version du jeu","Game version"),NomVersion,()=>Aller(4))));
            return page;
        }

        // Les autres versions du jeu gardent leurs propres boutons d’image : en tête de la page « Image ».
        FrameworkElement ImageAutresVersions(bool libre){
            if(!EnEssai){
                var commun=new IniVodka(PaquetCommun.Reglages);
                return Ui.Pile(PanneauGpt(commun,PaquetActif),EcranGpt(commun,libre));
            }
            return selection==MoteurTest.V1943R4?null:MoteurTest.Pc43(selection)&&!C21.Private?Rapide43(libre):Profils191(libre);
        }
        FrameworkElement PageImageAutre(FrameworkElement page){
            var pile=page as Panel;
            if(pile==null||pile.Children.Count==0)return page;
            bool libre=PaquetActif.Pret&&!E.Occupe&&E.Charge&&!jeuVu&&!E.JeuLance&&!VersionOccupee;
            var rapide=ImageAutresVersions(libre);
            if(rapide!=null)pile.Children.Insert(1,rapide);
            return page;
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
                c.Children.Add(Ui.Note(L("Tu joues en ce moment. Le résumé arrive à la fin de la partie.","You are playing right now. The summary comes when you quit.")));
                return carte;
            }
            // La plus récente s’est jouée avec les mods : c’est elle que la carte raconte.
            string mods=DerniereAvecMods(ici);
            if(mods!=null){
                var avec=Partie.Lire(mods,true);
                if(avec!=null){
                    c.Children.Add(ResumePartie(avec));
                    if(!avec.Normale)c.Children.Add(Ui.Rangee(Ui.Bouton(L("Que faire ?","What can I do?"),()=>{deplies.Add("aide-ferme");Aller(PageAideNo);})));
                    return carte;
                }
                RelireMods();
                c.Children.Add(Ui.Note(L("Tu as joué avec les mods, ","You played with mods, ")+new Partie{Date=Copies.Date(mods)}.Le+(relecture?L(". Le résumé arrive dans quelques secondes.",". The summary will be here in a few seconds."):
                    L(". Son journal ne se lit pas : pas de résumé cette fois.",". Its log cannot be read: no summary this time."))));
                if(ici==null)return carte;
            }
            if(ici==null){
                c.Children.Add(Ui.Note(L("Joue une première fois : le résumé apparaîtra ici.","Play once and the summary will show up here.")));
                return carte;
            }
            c.Children.Add(ResumePartie(ici));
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
                p.Bas>0?Briques.Chiffre(p.Bas.ToString("0",Langue.Culture),L("FPS dans les pires moments","FPS at the worst moments")):null,
                p.Mods&&p.Fps>0?Briques.Chiffre(p.Gels.ToString(Langue.Culture),p.Gels>1?L("gels","freezes"):L("gel","freeze")):null);
            return Ui.Pile(tete,chiffres.Marge(0,6,0,2));
        }
    }
}
