// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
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
        protected override Size MeasureOverride(Size dispo){
            var vus=Vus;
            int c=Colonnes(dispo.Width,vus.Count);
            double w=Double.IsInfinity(dispo.Width)?Largeur:Math.Max(0,(dispo.Width-Espace*(c-1))/c), h=0;
            foreach(UIElement e in vus)e.Measure(new Size(w,Double.PositiveInfinity));
            for(int i=0;i<vus.Count;i+=c)h+=vus.Skip(i).Take(c).Max(e=>e.DesiredSize.Height)+(i>0?Espace:0);
            return new Size(c*w+Espace*(c-1),h);
        }
        protected override Size ArrangeOverride(Size taille){
            var vus=Vus;
            int c=Colonnes(taille.Width,vus.Count);
            double w=Math.Max(0,(taille.Width-Espace*(c-1))/c), y=0;
            for(int i=0;i<vus.Count;i+=c){
                double h=vus.Skip(i).Take(c).Max(e=>e.DesiredSize.Height);
                for(int k=i;k<Math.Min(i+c,vus.Count);k++)vus[k].Arrange(new Rect((k-i)*(w+Espace),y,w,h));
                y+=h+Espace;
            }
            return taille;
        }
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
        internal static FrameworkElement Dessin(Geometry forme,double cote=22,string couleur="Accent"){
            var place=new Canvas{Width=18,Height=18};
            place.Children.Add(new Path{Data=forme,Stroke=Ui.B(couleur),StrokeThickness=1.5,StrokeStartLineCap=PenLineCap.Round,StrokeEndLineCap=PenLineCap.Round,StrokeLineJoin=PenLineJoin.Round});
            return new Viewbox{Width=cote,Height=cote,Child=place,IsHitTestVisible=false};
        }
        static FrameworkElement Deux(string titre,string aide,string couleur="Texte"){
            return Ui.Pile(Ui.Txt(titre,15.5,couleur,true),String.IsNullOrEmpty(aide)?null:Ui.Txt(aide,13.5,"Doux").Marge(0,1,0,0));
        }
        static FrameworkElement AvecDessin(Geometry dessin,FrameworkElement texte){
            if(dessin==null)return texte;
            var d=new DockPanel{LastChildFill=true};
            var image=Dessin(dessin,24);image.VerticalAlignment=VerticalAlignment.Top;image.Margin=new Thickness(0,1,14,0);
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
                Content=Deux(titre,aide,choisie?"Accent":"Texte")};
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
            b.Tag=Fleche(ouvert);b.Background=Ui.B("Carte");
            return b;
        }
        // Une touche du clavier, dessinée.
        internal static FrameworkElement Touche(string nom){
            var t=Ui.Txt(nom,13.5,"Texte",true);t.TextAlignment=TextAlignment.Center;t.TextWrapping=TextWrapping.NoWrap;
            return new Border{Background=Ui.B("Champ"),BorderBrush=Ui.B("Bord"),BorderThickness=new Thickness(1,1,1,3),CornerRadius=new CornerRadius(7),
                Padding=new Thickness(9,1,9,2),MinWidth=44,HorizontalAlignment=HorizontalAlignment.Left,VerticalAlignment=VerticalAlignment.Top,Child=t};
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
            var n=Ui.Etroit(valeur,31,couleur,true);n.TextWrapping=TextWrapping.NoWrap;
            return Ui.Pile(n,Ui.Txt(nom,13,"Doux").Marge(0,2,0,0)).Marge(0,0,0,6);
        }
        internal static FrameworkElement Avec(this FrameworkElement haut,FrameworkElement bas){return Ui.Pile(haut,bas);}
        // Un petit titre au-dessus d’une rangée de boutons.
        internal static FrameworkElement Reglage(string titre,string aide,params UIElement[] boutons){
            var rangee=Ui.Rangee(boutons);
            foreach(var b in rangee.Children.OfType<FrameworkElement>())b.Margin=new Thickness(b.Margin.Left,b.Margin.Top,7,7);
            return Ui.Pile(Ui.Txt(titre,15.5,"Texte",true),String.IsNullOrEmpty(aide)?null:Ui.Txt(aide,13.5,"Doux").Marge(0,1,0,0),rangee.Marge(0,8,0,0)).Marge(0,0,0,14);
        }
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
            tete.Margin=new Thickness(0,0,0,14);
            return Ui.Pile(tete,ouvert?suite():null);
        }
    }
}
