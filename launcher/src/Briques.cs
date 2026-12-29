// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Shapes;

namespace Hnh {
    // Des éléments de même largeur, sur autant de colonnes que la place en permet ; chaque rangée prend la hauteur de son plus grand.
    sealed class Mosaique : Panel {
        internal double Largeur=280, Espace=12;
        internal int Max=4;
        List<UIElement> Vus {get{return InternalChildren.Cast<UIElement>().Where(e=>e.Visibility!=Visibility.Collapsed).ToList();}}
        int Colonnes(double w,int n){
            int place=Double.IsInfinity(w)?Max:(int)Math.Floor((w+Espace)/(Largeur+Espace));
            return Math.Max(1,Math.Min(Math.Min(n,Max),place));
        }
        // Des largeurs entières, au point de l’écran près : sans cela, une largeur impaire pousse la dernière colonne d’un demi-point dehors, et son bord droit est coupé.
        double Une(double w,int c){double s=VisualTreeHelper.GetDpi(this).DpiScaleX;return Math.Max(0,Math.Floor((w-Espace*(c-1))/c*s+.001)/s);}
        protected override Size MeasureOverride(Size dispo){
            var vus=Vus;
            int c=Colonnes(dispo.Width,vus.Count);
            double w=Double.IsInfinity(dispo.Width)?Largeur:Une(dispo.Width,c), h=0;
            foreach(UIElement e in vus)e.Measure(new Size(w,Double.PositiveInfinity));
            for(int i=0;i<vus.Count;i+=c)h+=vus.Skip(i).Take(c).Max(e=>e.DesiredSize.Height)+(i>0?Espace:0);
            return new Size(Double.IsInfinity(dispo.Width)?c*w+Espace*(c-1):dispo.Width,h);
        }
        protected override Size ArrangeOverride(Size taille){
            var vus=Vus;
            int c=Colonnes(taille.Width,vus.Count);
            double w=Une(taille.Width,c), y=0;
            for(int i=0;i<vus.Count;i+=c){
                double h=vus.Skip(i).Take(c).Max(e=>e.DesiredSize.Height);
                for(int k=i;k<Math.Min(i+c,vus.Count);k++){
                    double x=(k-i)*(w+Espace);
                    vus[k].Arrange(new Rect(x,y,k-i==c-1?Math.Max(0,taille.Width-x):w,h));      // la dernière colonne prend le reste
                }
                y+=h+Espace;
            }
            return taille;
        }
    }
    // Les positions d’un choix, côte à côte : chacune a la place de son texte, et le reste se partage. Trop serrées, elles passent sur deux
    // rangées ; encore trop, elles se partagent la largeur.
    sealed class RangPositions : Panel {
        internal bool Egales;       // toutes de la même largeur, si le texte de chacune y tient
        internal double Hauteur=40, Air=13;     // Air : à gauche et à droite de chaque mot
        static double Mots(IEnumerable<UIElement> l){return l.Sum(e=>e.DesiredSize.Width);}
        // Au-delà de trois positions, deux rangées quand la place manque ; jusqu’à trois, moins d’air autour des mots, jamais moins de mots.
        int Rangees(double w){int n=InternalChildren.Count;return !Double.IsInfinity(w)&&n>3&&Mots(InternalChildren.Cast<UIElement>())+2*Air*n>w+.5?2:1;}
        static double[] Largeurs(double w,double[] d,bool egales){
            double somme=d.Sum();
            if(d.Length==0||Double.IsInfinity(w))return d;
            if(egales&&d.Max()*d.Length<=w)return d.Select(x=>w/d.Length).ToArray();
            return somme<=w?d.Select(x=>x+(w-somme)/d.Length).ToArray():d.Select(x=>x*w/somme).ToArray();
        }
        protected override Size MeasureOverride(Size dispo){
            foreach(UIElement e in InternalChildren)e.Measure(new Size(Double.PositiveInfinity,Hauteur));
            int r=Rangees(dispo.Width);
            double l=Mots(InternalChildren.Cast<UIElement>())+2*Air*InternalChildren.Count;
            return new Size(Double.IsInfinity(dispo.Width)?l:Math.Min(l,dispo.Width),r*Hauteur+(r-1)*3);
        }
        protected override Size ArrangeOverride(Size taille){
            int n=InternalChildren.Count,r=Rangees(taille.Width),par=(n+r-1)/r;
            for(int k=0;k<r;k++){
                var suite=InternalChildren.Cast<UIElement>().Skip(k*par).Take(par).ToArray();
                if(suite.Length==0)break;
                double air=Math.Max(4,Math.Min(Air,(taille.Width-Mots(suite))/(2*suite.Length)));
                var l=Largeurs(taille.Width,suite.Select(e=>e.DesiredSize.Width+2*air).ToArray(),Egales||r>1);
                double x=0;
                for(int i=0;i<suite.Length;i++){suite[i].Arrange(new Rect(x,k*(Hauteur+3),l[i],Hauteur));x+=l[i];}
            }
            return taille;
        }
    }
    // Un texte à gauche, un contrôle à droite ; dessous quand la place manque.
    sealed class DeuxParts : Panel {
        internal double Texte=250, Espace=22;       // la largeur qu’il faut au moins au texte
        bool Serre(double w){return !Double.IsInfinity(w)&&w-InternalChildren[1].DesiredSize.Width-Espace<Math.Min(Texte,InternalChildren[0].DesiredSize.Width+1);}
        protected override Size MeasureOverride(Size dispo){
            if(InternalChildren.Count!=2)return new Size();
            UIElement a=InternalChildren[0],b=InternalChildren[1];
            b.Measure(new Size(dispo.Width,Double.PositiveInfinity));
            a.Measure(new Size(Double.PositiveInfinity,Double.PositiveInfinity));
            if(Serre(dispo.Width)){
                a.Measure(new Size(dispo.Width,Double.PositiveInfinity));
                return new Size(Math.Min(dispo.Width,Math.Max(a.DesiredSize.Width,b.DesiredSize.Width)),a.DesiredSize.Height+10+b.DesiredSize.Height);
            }
            double reste=Double.IsInfinity(dispo.Width)?dispo.Width:Math.Max(0,dispo.Width-b.DesiredSize.Width-Espace);
            a.Measure(new Size(reste,Double.PositiveInfinity));
            double l=a.DesiredSize.Width+Espace+b.DesiredSize.Width;
            return new Size(Double.IsInfinity(dispo.Width)?l:dispo.Width,Math.Max(a.DesiredSize.Height,b.DesiredSize.Height));
        }
        protected override Size ArrangeOverride(Size t){
            if(InternalChildren.Count!=2)return t;
            UIElement a=InternalChildren[0],b=InternalChildren[1];
            bool dessous=a.DesiredSize.Height+10+b.DesiredSize.Height<=t.Height+.5&&a.DesiredSize.Width+Espace+b.DesiredSize.Width>t.Width+.5;
            if(dessous){
                a.Arrange(new Rect(0,0,t.Width,a.DesiredSize.Height));
                b.Arrange(new Rect(0,a.DesiredSize.Height+10,Math.Min(t.Width,b.DesiredSize.Width),b.DesiredSize.Height));
            }else{
                double lb=Math.Min(t.Width,b.DesiredSize.Width);
                a.Arrange(new Rect(0,(t.Height-a.DesiredSize.Height)/2,Math.Max(0,t.Width-lb-Espace),a.DesiredSize.Height));
                b.Arrange(new Rect(t.Width-lb,(t.Height-b.DesiredSize.Height)/2,lb,b.DesiredSize.Height));
            }
            return t;
        }
    }
    // Une position d’un choix.
    sealed class Position {
        internal readonly string Id,Texte;
        internal readonly bool Choisie;
        internal readonly Action Clic;
        internal string Bulle;
        internal bool Libre=true;
        internal Position(string id,string texte,bool choisie,Action clic){Id=id;Texte=texte;Choisie=choisie;Clic=clic;}
    }
    // Les briques des pages : le même geste a partout le même dessin.
    static class Briques {
        static Geometry Fige(string trace){var g=Geometry.Parse(trace);g.Freeze();return g;}
        static readonly Geometry Droite=Fige("M0,0 L5,5 L0,10"), Bas=Fige("M0,0 L5,5 L10,0"), Haut=Fige("M0,5 L5,0 L10,5");

        internal static Geometry Fleche(bool ouvert){return ouvert?Haut:Bas;}
        internal static Mosaique Grille(double largeur,int max,params UIElement[] elements){
            var m=new Mosaique{Largeur=largeur,Max=max};
            foreach(var e in elements)if(e!=null)m.Children.Add(e);
            return m;
        }
        internal static FrameworkElement Dessin(Geometry forme,double cote=22,string couleur="Accent"){return Icones.Voir(forme,cote,Ui.B(couleur));}
        static FrameworkElement Deux(string titre,string aide,string phrase="Doux"){
            return Ui.Pile(Ui.Txt(titre,15.5,"Texte",true),String.IsNullOrEmpty(aide)?null:Ui.Txt(aide,13.5,phrase).Marge(0,1,0,0));
        }
        static FrameworkElement AvecDessin(Geometry dessin,FrameworkElement texte){
            if(dessin==null)return texte;
            var d=new DockPanel{LastChildFill=true};
            var image=Dessin(dessin,26,"Texte");image.VerticalAlignment=VerticalAlignment.Top;image.Margin=new Thickness(0,0,15,0);
            DockPanel.SetDock(image,Dock.Left);d.Children.Add(image);d.Children.Add(texte);
            return d;
        }
        // Une grande case qui ouvre quelque chose : un dessin, un nom, une phrase, une flèche.
        internal static Button Tuile(string id,Geometry dessin,string titre,string aide,Action clic,bool libre=true){
            var b=new Button{Style=Ui.S("Tuile"),Content=AvecDessin(dessin,Deux(titre,aide)),IsEnabled=libre,Tag=Droite,
                VerticalContentAlignment=dessin==null?VerticalAlignment.Center:VerticalAlignment.Top};
            if(clic!=null)b.Click+=(s,e)=>clic();
            AutomationProperties.SetAutomationId(b,id);AutomationProperties.SetName(b,titre);
            return b;
        }
        // Une carte qui se choisit parmi d’autres : un nom, une phrase. Déjà choisie, un clic ne fait rien, sauf si « encore » répond oui.
        internal static RadioButton Carte(string id,string groupe,string titre,string aide,bool choisie,bool libre,Action choisir,Func<bool> encore=null){
            var r=new RadioButton{Style=Ui.S("Choix"),GroupName=groupe,IsChecked=choisie,IsEnabled=libre,Margin=new Thickness(0),
                Content=Deux(titre,aide,choisie?"Texte":"Doux")};       // (sur le fond plus clair d’une carte choisie, le gris ne se lirait pas assez)
            r.Click+=(s,e)=>{if(!choisie||encore!=null&&encore())choisir();};
            AutomationProperties.SetAutomationId(r,id);AutomationProperties.SetName(r,titre);
            return r;
        }
        // Allumé ou éteint.
        internal static CheckBox Interrupteur(string id,string titre,string aide,bool allume,bool libre,Action<bool> choisir){
            var c=new CheckBox{Style=Ui.S("Interrupteur"),IsChecked=allume,IsEnabled=libre,Content=Deux(titre,aide)};
            c.Click+=(s,e)=>choisir(c.IsChecked==true);
            AutomationProperties.SetAutomationId(c,id);AutomationProperties.SetName(c,titre);
            return c;
        }
        // Un titre qui montre ou cache la suite.
        internal static Button Tete(string id,string titre,string aide,bool ouvert,Action clic){
            var b=Tuile(id,null,titre,aide,clic);
            b.Tag=Fleche(ouvert);b.Background=Ui.B("Carte");b.Padding=new Thickness(26,16,20,16);      // aligné sur le titre des cartes
            return b;
        }
        // Une touche du clavier, dessinée.
        internal static FrameworkElement Touche(string nom){
            var t=Ui.Txt(nom,13.5,"Texte",true);t.TextAlignment=TextAlignment.Center;t.TextWrapping=TextWrapping.NoWrap;
            return new Border{Background=Ui.B("Champ"),BorderBrush=Ui.B("Bord"),BorderThickness=new Thickness(1,1,1,3),CornerRadius=new CornerRadius(9),
                Padding=new Thickness(10,1,10,2),MinWidth=46,HorizontalAlignment=HorizontalAlignment.Left,VerticalAlignment=VerticalAlignment.Top,Child=t};
        }
        internal static FrameworkElement LigneTouche(string touche,string texte){
            var d=new DockPanel{LastChildFill=true};
            var t=Touche(touche);t.Margin=new Thickness(0,0,14,0);
            DockPanel.SetDock(t,Dock.Left);d.Children.Add(t);
            var phrase=Ui.Txt(texte,14.5);phrase.VerticalAlignment=VerticalAlignment.Center;d.Children.Add(phrase);
            return d;
        }
        // Un nombre en grand, son nom dessous.
        internal static FrameworkElement Chiffre(string valeur,string nom,string couleur="Texte"){
            var n=Ui.Grand(valeur,28,couleur);n.TextWrapping=TextWrapping.NoWrap;n.HorizontalAlignment=HorizontalAlignment.Left;
            return Ui.Pile(n,Ui.Txt(nom,13.5,"Doux").Marge(0,1,0,0)).Marge(0,0,0,6);
        }
        internal static FrameworkElement Avec(this FrameworkElement haut,FrameworkElement bas){return Ui.Pile(haut,bas);}
        // Un petit titre au-dessus d’une rangée de boutons.
        internal static FrameworkElement Reglage(string titre,string aide,params UIElement[] boutons){
            var rangee=Ui.Rangee(boutons);
            foreach(var b in rangee.Children.OfType<FrameworkElement>())b.Margin=new Thickness(b.Margin.Left,b.Margin.Top,7,7);
            return Ui.Pile(Ui.Txt(titre,15.5,"Texte",true),String.IsNullOrEmpty(aide)?null:Ui.Txt(aide,13.5,"Doux").Marge(0,1,0,0),rangee.Marge(0,9,0,0)).Marge(0,0,0,15);
        }

        // ---------- Le nouveau style ----------

        // Un trait fin, plus clair au milieu.
        internal static Border Trait(double haut=0,double bas=0){
            return new Border{Height=1,Background=Ui.B("Bord"),Margin=new Thickness(0,haut,0,bas),SnapsToDevicePixels=true};
        }
        // De petites capitales espacées. (WPF n’espace pas les lettres : une espace fine entre chacune ; le lecteur d’écran lit le mot entier.)
        internal static TextBlock Etiquette(string mot,double taille=13){
            string texte=Langue.F(mot??"").ToUpper(Langue.Culture);
            var t=new Lettres{Text=String.Join("\u200A",texte.Select(c=>c.ToString())),FontSize=taille,FontWeight=FontWeights.SemiBold,Foreground=Ui.B("Doux"),TextWrapping=TextWrapping.NoWrap,Entier=texte};
            return t;
        }
        // Un choix à positions : la choisie est en blanc.
        internal static FrameworkElement Positions(string id,string nom,bool libre,params Position[] p){return PositionsDe(id,nom,libre,46,15,false,p);}
        internal static FrameworkElement PositionsDe(string id,string nom,bool libre,double hauteur,double lettres,bool egales,params Position[] p){
            var g=new Grid{MinHeight=hauteur};
            double bord=hauteur>54?7:4, rayon=hauteur*.34;
            g.Children.Add(new Plaque{Background=Ui.B("Rail"),BorderBrush=Ui.B("RailBord"),Trait=1.1,Rayon=rayon,IsHitTestVisible=false});
            var rang=new RangPositions{Egales=egales,Hauteur=hauteur-2*bord,Air=hauteur<44?11:13,Margin=new Thickness(bord)};
            foreach(var x in p.Where(x=>x!=null)){
                var b=new RadioButton{Style=Ui.S("Segment"),GroupName="positions-"+id,Content=x.Texte,FontSize=lettres,IsChecked=x.Choisie,IsEnabled=libre&&x.Libre,Tag=Math.Max(8,rayon-bord*.8)};
                b.Padding=new Thickness(0,0,0,2);
                bool fait=false;
                Action choisir=()=>{if(fait||x.Choisie||x.Clic==null)return;fait=true;x.Clic();};
                b.Checked+=(s,e)=>choisir();b.Click+=(s,e)=>choisir();
                AutomationProperties.SetAutomationId(b,x.Id);AutomationProperties.SetName(b,x.Texte);
                AutomationProperties.SetHelpText(b,String.Join(". ",new[]{nom,x.Bulle}.Where(y=>!String.IsNullOrEmpty(y))));
                if(!String.IsNullOrEmpty(x.Bulle)){b.ToolTip=x.Bulle;ToolTipService.SetShowOnDisabled(b,true);}
                rang.Children.Add(b);
            }
            KeyboardNavigation.SetDirectionalNavigation(rang,KeyboardNavigationMode.Cycle);KeyboardNavigation.SetTabNavigation(rang,KeyboardNavigationMode.Once);
            g.Children.Add(rang);
            return g;
        }
        // Une ligne qui ouvre une page : un dessin, un nom, une valeur à droite, une flèche.
        internal static Button Ligne(string id,Geometry icone,string texte,string valeur,Action clic,bool libre=true,double lettres=15.5){return LigneDe(id,icone,texte,valeur,clic,libre,lettres,26,18);}
        internal static Button LigneDe(string id,Geometry icone,string texte,string valeur,Action clic,bool libre,double lettres,double cote,double marge){
            var d=new DockPanel{LastChildFill=true};
            if(icone!=null){
                var i=Icones.Voir(icone,cote,Ui.B("Texte"),cote>30?1.35:1.6);i.Margin=new Thickness(0,0,marge,0);i.VerticalAlignment=VerticalAlignment.Center;
                DockPanel.SetDock(i,Dock.Left);d.Children.Add(i);
            }
            if(clic!=null){
                var f=Icones.Voir(Icones.Droite,lettres>17?22:19,Ui.B("Texte"),2.6);f.VerticalAlignment=VerticalAlignment.Center;f.Margin=new Thickness(6,0,-5,0);
                DockPanel.SetDock(f,Dock.Right);d.Children.Add(f);
            }
            if(!String.IsNullOrEmpty(valeur)){
                var v=Ui.Txt(valeur,Math.Max(13.5,lettres-1.5),"Doux");v.TextWrapping=TextWrapping.NoWrap;v.VerticalAlignment=VerticalAlignment.Center;v.Margin=new Thickness(14,0,0,0);
                DockPanel.SetDock(v,Dock.Right);d.Children.Add(v);
            }
            var t=Ui.Txt(texte,lettres,"Texte",true);t.TextWrapping=TextWrapping.NoWrap;t.TextTrimming=TextTrimming.CharacterEllipsis;t.VerticalAlignment=VerticalAlignment.Center;d.Children.Add(t);
            var b=new Button{Style=Ui.S("Rangee"),Content=d,IsEnabled=libre,HorizontalAlignment=HorizontalAlignment.Stretch,HorizontalContentAlignment=HorizontalAlignment.Stretch};
            if(clic!=null)b.Click+=(s,e)=>clic();
            AutomationProperties.SetAutomationId(b,id);AutomationProperties.SetName(b,String.IsNullOrEmpty(valeur)?texte:texte+" : "+valeur);
            return b;
        }
        // Une carte dont les lignes sont séparées par des traits fins.
        internal static Border Groupe(string titre,params FrameworkElement[] lignes){
            var c=Ui.Carte(String.IsNullOrEmpty(titre)?null:Ui.Section(titre));
            var p=(StackPanel)c.Child;
            bool premiere=true;
            foreach(var l in lignes.Where(l=>l!=null)){
                if(!premiere)p.Children.Add(Trait(11,11));
                premiere=false;p.Children.Add(l);
            }
            return c;
        }
        // Un réglage : son nom et sa phrase à gauche, son contrôle à droite.
        internal static FrameworkElement LigneReglage(string titre,string aide,FrameworkElement controle){
            var d=new DeuxParts();
            d.Children.Add(Deux(titre,aide));d.Children.Add(controle);
            return d;
        }
        // Un bouton rond ou carré qui ne montre qu’un dessin : il a toujours un nom et une bulle.
        internal static T Nomme<T>(this T b,string id,string nom,string bulle=null) where T:FrameworkElement{
            AutomationProperties.SetAutomationId(b,id);AutomationProperties.SetName(b,nom);
            b.ToolTip=bulle??nom;
            ToolTipService.SetInitialShowDelay(b,350);
            return b;
        }
    }
    // Un mot dont les lettres sont espacées ; le lecteur d’écran reçoit le mot entier.
    sealed class Lettres : TextBlock {
        internal string Entier;
        sealed class Pair : System.Windows.Automation.Peers.TextBlockAutomationPeer {
            internal Pair(Lettres l):base(l){}
            protected override string GetNameCore(){return ((Lettres)Owner).Entier;}
        }
        protected override System.Windows.Automation.Peers.AutomationPeer OnCreateAutomationPeer(){return new Pair(this);}
    }
    sealed partial class VuePrincipale {
        readonly HashSet<string> deplies=new HashSet<string>(StringComparer.Ordinal);
        // La suite ne se construit que montrée : une page courte s’ouvre vite.
        FrameworkElement Repli(string id,string titre,string aide,Func<FrameworkElement> suite){
            bool ouvert=deplies.Contains(id);
            var tete=Briques.Tete("repli-"+id,titre,aide,ouvert,()=>{
                if(!deplies.Remove(id))deplies.Add(id);
                Rafraichir();
            });
            tete.Margin=new Thickness(0,0,0,16);
            return Ui.Pile(tete,ouvert?suite():null);
        }
    }
}
