// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Automation.Peers;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Threading;

namespace Hnh {
    // Les images par seconde et les gels d’une partie, du début à la fin. Relus une seule fois dans son journal, le jeu fermé et hors du fil de la
    // fenêtre, avec les mêmes règles que le résumé d’une partie avec mods ; gardés ensuite dans un petit fichier du launcher.
    sealed class Releve {
        internal double[] Quand=new double[0], Fps=new double[0];   // une valeur toutes les cinq secondes de jeu ; « Quand » en minutes depuis le début
        internal double[] Gels;         // la minute de chacun ; rien : le journal n’est plus là, ils ne sont pas connus
        internal double Minutes;
        internal double Moyenne {get{return Fps.Length==0?0:Fps.Average();}}
        // Les pires moments : la moyenne des cinq pour cent les plus lents.
        internal double Pires {get{return Fps.Length==0?0:Fps.OrderBy(x=>x).Take(Math.Max(1,Fps.Length/20)).Average();}}

        const long Plafond=256L<<20;
        const int Gardes=60;
        static string Coin {get{return Path.Combine(Chemins.DonneesAppli,"courbes");}}
        internal static string Cle(Partie p){return p.Date.ToString("yyyyMMdd-HHmmss",CultureInfo.InvariantCulture)+(p.Mods?"-m":"-n");}
        static string Fichier(Partie p){return Path.Combine(Coin,Cle(p)+".txt");}
        static string JournalDe(Partie p){
            string f=Path.Combine(p.Dossier,"play.log");
            return !p.Mods&&File.Exists(f)&&new FileInfo(f).Length>0?f:FinMods.CheminJournal(p.Dossier);
        }
        static bool Nombre(string t,out double n){return Double.TryParse(t,NumberStyles.Float,CultureInfo.InvariantCulture,out n);}
        static bool Entre(string l,int de,int a,out double n){n=0;return a>de&&Nombre(l.Substring(de,a-de),out n);}
        static bool Apres(string l,string mot,out double n){
            n=0;
            int i=l.IndexOf(mot,StringComparison.Ordinal);
            if(i<0)return false;
            int de=i+mot.Length,a=l.IndexOf(' ',de);
            return Entre(l,de,a<0?l.Length:a,out n);
        }
        // Rien si « arret » dit d’arrêter : une partie vient de commencer.
        internal static Releve DeJournal(TextReader r,Func<bool> arret){
            var quand=new List<double>();var fps=new List<double>();var gels=new List<double>();
            string l,dernier=null;
            DateTime? debut=null;
            int vues=0;
            while((l=r.ReadLine())!=null){
                if((++vues&0x3FFFF)==0&&arret!=null&&arret())return null;
                if(l.Length<40||l[4]!='-'||l[10]!='T')continue;
                if(debut==null)debut=FinMods.Date(l);
                dernier=l;
                double n,dessins;
                int i=l.IndexOf(" fps, ",StringComparison.Ordinal);
                bool image=i>0;
                if(image){
                    // Moins de 1000 dessins : un menu ou un chargement.
                    int d=l.IndexOf(" draws/frame",i,StringComparison.Ordinal);
                    if(d<0||!Entre(l,l.LastIndexOf(' ',i-1)+1,i,out n)||!Entre(l,l.LastIndexOf(' ',d-1)+1,d,out dessins)||dessins<1000||n<=0)continue;
                }else if(l.IndexOf("hitch: frame interval",StringComparison.Ordinal)<=0||!Apres(l," dt_ms=",out n)||n<100||!Apres(l," draws=",out dessins)||dessins<1000)continue;
                var t=FinMods.Date(l);
                if(t==null||debut==null)continue;
                double m=Math.Max(0,(t.Value-debut.Value).TotalMinutes);
                if(image){quand.Add(m);fps.Add(n);}else gels.Add(m);
            }
            var fin=FinMods.Date(dernier);
            return new Releve{Quand=quand.ToArray(),Fps=fps.ToArray(),Gels=gels.ToArray(),Minutes=debut==null||fin==null?0:Math.Max(0,(fin.Value-debut.Value).TotalMinutes)};
        }
        // La cadence notée à la fin d’une partie : une valeur par ligne, sans l’heure. Elle s’étale sur toute la durée.
        static Releve DeCadence(Partie p){
            string f=Path.Combine(p.Dossier,"cadence.txt");
            if(p.Minutes<=0||!File.Exists(f)||new FileInfo(f).Length>128000)return null;
            var l=new List<double>();
            foreach(string t in File.ReadLines(f).Take(3000)){double n;if(Nombre(t,out n)&&n>=0&&n<=1000)l.Add(n);}
            return l.Count<2?null:new Releve{Fps=l.ToArray(),Quand=l.Select((x,i)=>p.Minutes*(i+.5)/l.Count).ToArray(),Minutes=p.Minutes};
        }
        static readonly Dictionary<string,Tuple<string,Releve>> lus=new Dictionary<string,Tuple<string,Releve>>(StringComparer.Ordinal);
        static string Marque(Partie p,out long taille){
            var g=new FileInfo(Fichier(p));var j=new FileInfo(JournalDe(p));
            taille=j.Exists?j.Length:-1;
            return (g.Exists?g.Length+"|"+g.LastWriteTimeUtc.Ticks:"")+"|"+taille;
        }
        // Ce que le launcher sait déjà de cette partie. « complet » : faux tant que son journal reste à relire.
        internal static Releve Lire(Partie p,out bool complet){
            complet=true;
            try{
                long taille;
                string marque=Marque(p,out taille);
                Tuple<string,Releve> su;
                if(lus.TryGetValue(Cle(p),out su)&&su.Item1==marque){complet=su.Item2!=null&&su.Item2.Gels!=null||taille<0;return su.Item2;}
                var r=DuFichier(Fichier(p),taille);
                complet=r!=null||taille<0;
                if(r==null)r=DeCadence(p);
                lus[Cle(p)]=Tuple.Create(marque,r);
                return r;
            }catch(IOException){return null;}catch(UnauthorizedAccessException){return null;}
        }
        // « taille » : celle du journal ; -1, il n’est plus là et le fichier gardé fait foi.
        static Releve DuFichier(string f,long taille){
            if(!File.Exists(f)||new FileInfo(f).Length>1<<20)return null;
            var quand=new List<double>();var fps=new List<double>();var gels=new List<double>();
            double minutes=0,la=0;
            foreach(string l in File.ReadLines(f)){
                double a,b;
                int i=l.IndexOf(';'),e=l.IndexOf('=');
                if(e>0){
                    if(!Nombre(l.Substring(e+1),out a))return null;
                    if(l.StartsWith("journal=",StringComparison.Ordinal))la=a;else if(l.StartsWith("minutes=",StringComparison.Ordinal))minutes=a;
                }else if(i==1&&l[0]=='g'){if(Nombre(l.Substring(2),out a))gels.Add(a);}
                else if(i>0&&Nombre(l.Substring(0,i),out a)&&Nombre(l.Substring(i+1),out b)){quand.Add(a);fps.Add(b);}
            }
            return la<=0||taille>=0&&la!=taille?null:new Releve{Quand=quand.ToArray(),Fps=fps.ToArray(),Gels=gels.ToArray(),Minutes=minutes};
        }
        // Jamais dans le fil de la fenêtre. Faux : à refaire plus tard, une partie a commencé.
        internal static bool Noter(Partie p,Func<bool> arret){
            try{
                string f=JournalDe(p);
                if(!File.Exists(f))return true;
                Releve r;long taille;
                using(var s=new FileStream(f,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete,1<<20,FileOptions.SequentialScan)){
                    taille=s.Length;
                    if(taille>Plafond)s.Seek(taille-Plafond,SeekOrigin.Begin);
                    using(var t=new StreamReader(s,Encoding.ASCII,false,1<<16))r=DeJournal(t,arret);
                }
                if(r==null)return false;
                var c=CultureInfo.InvariantCulture;
                var o=new StringBuilder("journal="+taille.ToString(c)+"\r\nminutes="+r.Minutes.ToString("0.00",c)+"\r\n");
                for(int i=0;i<r.Fps.Length;i++)o.Append(r.Quand[i].ToString("0.00",c)).Append(';').Append(r.Fps[i].ToString("0.##",c)).Append("\r\n");
                foreach(double g in r.Gels)o.Append("g;").Append(g.ToString("0.000",c)).Append("\r\n");
                Gpt.Atomic(Fichier(p),Encoding.ASCII.GetBytes(o.ToString()));
                foreach(var vieux in new DirectoryInfo(Coin).GetFiles("*.txt").OrderByDescending(x=>x.Name,StringComparer.Ordinal).Skip(Gardes))vieux.Delete();
            }catch(IOException e){Journal.Erreur("Courbe d’une partie",e);}catch(UnauthorizedAccessException e){Journal.Erreur("Courbe d’une partie",e);}
            return true;
        }
    }

    // La courbe d’une partie : ses images par seconde au fil du temps, la moyenne de la partie d’avant en pointillé (nommée au-dessus), un trait par gel. Sous la
    // souris ou avec les flèches du clavier, elle dit la valeur du moment.
    sealed class Courbe : FrameworkElement {
        const double Haut=12, Pas=4;
        static double Gauche {get{return Langue.Anglais?52:40;}}   // la place du mot « freezes », plus long que « gels »
        internal const double Droite=6;
        readonly Releve r;
        readonly double avant;          // 0 : pas de partie d’avant
        readonly string resume;
        int curseur=-1;
        Case[] cases=new Case[0];
        sealed class Case {internal double De,Fps;internal int Tranches,Gels;}
        internal Courbe(Releve r,double avant,string resume){
            this.r=r;this.avant=avant;this.resume=resume;
            Height=214;Focusable=true;FocusVisualStyle=Ui.S("Focus");UseLayoutRounding=false;
            AutomationProperties.SetAutomationId(this,"courbe");
            AutomationProperties.SetLiveSetting(this,AutomationLiveSetting.Polite);
        }
        bool Connus {get{return r.Gels!=null;}}
        double Bas {get{return ActualHeight-24-(Connus?22:0);}}
        double Large {get{return Math.Max(1,ActualWidth-Gauche-Droite);}}
        double Max {get{double m=Math.Max(r.Fps.Length==0?0:cases.Max(c=>c.Fps),avant);return Math.Max(60,Math.Ceiling(m/30-.05)*30);}}
        double Y(double fps){return Bas-(Bas-Haut)*Math.Min(1,fps/Max);}
        // Une case tous les quatre points : autant de détail que l’écran en montre, sans bruit.
        void Ranger(){
            int n=Math.Max(1,(int)Math.Floor(Large/Pas));
            double m=Math.Max(.01,r.Minutes);
            var a=Enumerable.Range(0,n).Select(i=>new Case{De=m*i/n}).ToArray();
            for(int i=0;i<r.Fps.Length;i++){var c=a[Math.Max(0,Math.Min(n-1,(int)(r.Quand[i]/m*n)))];c.Fps+=r.Fps[i];c.Tranches++;}
            foreach(var c in a)if(c.Tranches>0)c.Fps/=c.Tranches;
            if(Connus)foreach(double g in r.Gels)a[Math.Max(0,Math.Min(n-1,(int)(g/m*n)))].Gels++;
            cases=a;
            if(curseur>=n)curseur=-1;
        }
        double X(int i){return Gauche+Large*(i+.5)/cases.Length;}
        static Brush Voile(string cle,double part){
            var b=Ui.B(cle).Clone();b.Opacity=part;b.Freeze();return b;
        }
        static Pen Crayon(Brush b,double e){var p=new Pen(b,e){StartLineCap=PenLineCap.Round,EndLineCap=PenLineCap.Round,LineJoin=PenLineJoin.Round};p.Freeze();return p;}
        FormattedText Mot(string t,double taille,string couleur,bool gras=false){
            return new FormattedText(t,Langue.Culture,FlowDirection.LeftToRight,new Typeface(Ui.Police,FontStyles.Normal,gras?FontWeights.SemiBold:FontWeights.Normal,FontStretches.Normal),taille,Ui.B(couleur),VisualTreeHelper.GetDpi(this).PixelsPerDip);
        }
        // « 12 min », « 1 h », « 1 h 30 ».
        internal static string Moment(double minutes){
            int n=(int)Math.Round(minutes);
            return n<60?n+" min":n/60+" h"+(n%60==0?"":" "+(n%60).ToString("00"));
        }
        protected override Size ArrangeOverride(Size t){InvalidateVisual();return t;}
        protected override void OnRender(DrawingContext dc){
            if(ActualWidth<120||ActualHeight<90)return;
            Ranger();
            dc.DrawRectangle(Brushes.Transparent,null,new Rect(0,0,ActualWidth,ActualHeight));
            double max=Max,bas=Bas,fin=ActualWidth-Droite;
            var grille=Crayon(Voile("Doux",.16),1);
            for(double v=0;v<=max+.1;v+=30){
                double y=Math.Round(Y(v))+.5;
                dc.DrawLine(grille,new Point(Gauche,y),new Point(fin,y));
                var m=Mot(v.ToString("0"),13,"Doux");
                dc.DrawText(m,new Point(Gauche-10-m.Width,y-m.Height/2));
            }
            // Le temps, en bas : des repères ronds, jamais serrés.
            double total=Math.Max(.01,r.Minutes);
            double pas=new[]{1.0,2,5,10,15,20,30,60,120,180}.FirstOrDefault(p=>total/p*78<=Large);
            if(pas<=0)pas=240;
            double sol=ActualHeight-20;
            for(double t=0;t<=total;t+=pas){
                var m=Mot(t==0?"0":Moment(t),13,"Doux");
                double x=Gauche+Large*t/total;
                if(x-m.Width/2>fin-m.Width+2&&t>0)break;
                dc.DrawText(m,new Point(t==0?x-2:x-m.Width/2,sol));
            }
            // Un trou de plus de vingt secondes : un menu ou un chargement, la ligne s’y coupe.
            double trou=Math.Max(3,Math.Ceiling(.34/total*cases.Length));
            var pleines=Enumerable.Range(0,cases.Length).Where(i=>cases[i].Tranches>0).ToList();
            var suites=new List<List<int>>();
            foreach(int i in pleines){
                if(suites.Count==0||i-suites[suites.Count-1].Last()>trou)suites.Add(new List<int>());
                suites[suites.Count-1].Add(i);
            }
            var fond=new LinearGradientBrush(((SolidColorBrush)Ui.B("Accent")).Color,((SolidColorBrush)Ui.B("Accent")).Color,90);
            fond.GradientStops[0].Color=Color.FromArgb(0x3D,fond.GradientStops[0].Color.R,fond.GradientStops[0].Color.G,fond.GradientStops[0].Color.B);
            fond.GradientStops[1].Color=Color.FromArgb(0x05,fond.GradientStops[1].Color.R,fond.GradientStops[1].Color.G,fond.GradientStops[1].Color.B);
            fond.MappingMode=BrushMappingMode.Absolute;fond.StartPoint=new Point(0,Haut);fond.EndPoint=new Point(0,bas);fond.Freeze();
            var ligne=Crayon(Ui.B("Accent"),2);
            foreach(var s in suites){
                if(s.Count==1){dc.DrawEllipse(Ui.B("Accent"),null,new Point(X(s[0]),Y(cases[s[0]].Fps)),1.6,1.6);continue;}
                var g=new StreamGeometry();var a=new StreamGeometry();
                using(var c=g.Open())using(var d=a.Open()){
                    c.BeginFigure(new Point(X(s[0]),Y(cases[s[0]].Fps)),false,false);
                    d.BeginFigure(new Point(X(s[0]),bas),true,true);
                    foreach(int i in s){var p=new Point(X(i),Y(cases[i].Fps));c.LineTo(p,true,true);d.LineTo(p,false,false);}
                    d.LineTo(new Point(X(s[s.Count-1]),bas),false,false);
                }
                g.Freeze();a.Freeze();
                dc.DrawGeometry(fond,null,a);dc.DrawGeometry(null,ligne,g);
            }
            if(avant>0){
                var p=new Pen(Ui.B("Texte"),1.5){DashStyle=new DashStyle(new double[]{3,3.4},0),DashCap=PenLineCap.Round};p.Freeze();
                double y=Y(avant);
                dc.DrawLine(p,new Point(Gauche,y),new Point(fin,y));
            }
            if(Connus){
                var m=Mot(Langue.L("gels","freezes"),13,"Doux");
                double y=bas+8;
                dc.DrawText(m,new Point(Math.Max(0,Gauche-10-m.Width),y-1.5));
                dc.DrawRoundedRectangle(Voile("Doux",.10),null,new Rect(Gauche,y+1,Large,12),3,3);
                var t=Crayon(Ui.B("Alerte"),2);
                for(int i=0;i<cases.Length;i++)if(cases[i].Gels>0)dc.DrawLine(t,new Point(X(i),y+3.5),new Point(X(i),y+10.5));
            }
            if(curseur>=0)Dire(dc,fin,bas);
        }
        void Dire(DrawingContext dc,double fin,double bas){
            var c=cases[curseur];
            double x=X(curseur);
            dc.DrawLine(Crayon(Voile("Texte",.5),1),new Point(x,Haut),new Point(x,Connus?bas+21:bas));
            if(c.Tranches>0){
                dc.DrawEllipse(Ui.B("Fond"),null,new Point(x,Y(c.Fps)),6.5,6.5);
                dc.DrawEllipse(Ui.B("Blanc"),null,new Point(x,Y(c.Fps)),4.5,4.5);
            }
            var a=Mot(Valeur(c),14.5,"Texte",true);var b=Mot(Quand(c),13,"Doux");
            double l=Math.Max(a.Width,b.Width)+26,h=a.Height+b.Height+14,gx=x+14+l>fin?x-14-l:x+14;
            var ici=new Rect(Math.Max(0,gx),Haut-4,l,h);
            dc.DrawRoundedRectangle(Ui.B("CarteDense"),Crayon(Ui.B("BordCarte"),1),ici,12,12);
            dc.DrawText(a,new Point(ici.X+13,ici.Y+6));dc.DrawText(b,new Point(ici.X+13,ici.Y+7+a.Height));
        }
        static string Valeur(Case c){return c.Tranches==0?Langue.L("menu ou chargement","menu or loading"):c.Fps.ToString("0",Langue.Culture)+Langue.L(" images par seconde"," frames per second");}
        string Quand(Case c){
            return Langue.L("à ","at ")+Moment(c.De)+(c.Gels==0?"":"   ·   "+c.Gels+(c.Gels>1?Langue.L(" gels"," freezes"):Langue.L(" gel"," freeze")));
        }
        void Poser(int i){
            if(cases.Length==0)return;
            i=i<0?-1:Math.Min(i,cases.Length-1);
            if(i==curseur)return;
            curseur=i;InvalidateVisual();
        }
        protected override void OnMouseMove(MouseEventArgs e){
            base.OnMouseMove(e);
            double x=e.GetPosition(this).X-Gauche;
            Poser(x<-6||x>Large+6?-1:Math.Max(0,(int)(x/Large*cases.Length)));
        }
        protected override void OnMouseLeave(MouseEventArgs e){base.OnMouseLeave(e);if(!IsKeyboardFocused)Poser(-1);}
        protected override void OnLostKeyboardFocus(KeyboardFocusChangedEventArgs e){base.OnLostKeyboardFocus(e);Poser(-1);}
        protected override void OnKeyDown(KeyEventArgs e){
            base.OnKeyDown(e);
            if(cases.Length==0)return;
            int saut=Math.Max(1,cases.Length/40), ici=curseur<0?0:curseur;
            int vers=e.Key==Key.Right?(curseur<0?0:ici+saut):e.Key==Key.Left?Math.Max(0,ici-saut):e.Key==Key.Home?0:e.Key==Key.End?cases.Length-1:-1;
            if(vers<0)return;
            e.Handled=true;Poser(vers);
            var p=UIElementAutomationPeer.FromElement(this);
            if(p!=null)p.RaiseAutomationEvent(AutomationEvents.LiveRegionChanged);
        }
        string Nom {get{return resume+(curseur<0||curseur>=cases.Length?"":" "+Valeur(cases[curseur])+", "+Quand(cases[curseur]).Replace("   ·   ",", ")+".");}}
        sealed class Lecteur : FrameworkElementAutomationPeer {
            internal Lecteur(Courbe c):base(c){}
            protected override string GetNameCore(){return ((Courbe)Owner).Nom;}
            protected override string GetClassNameCore(){return "Courbe";}
            protected override AutomationControlType GetAutomationControlTypeCore(){return AutomationControlType.Image;}
        }
        protected override AutomationPeer OnCreateAutomationPeer(){return new Lecteur(this);}
    }

    // Une grande carte et une petite à sa droite ; dessous quand la fenêtre est étroite.
    sealed class DeuxCartes : Panel {
        internal double Petite=336, Espace=16, Assez=930;
        bool Cote(double w){return !Double.IsInfinity(w)&&w>=Assez;}
        protected override Size MeasureOverride(Size d){
            if(InternalChildren.Count!=2)return new Size();
            UIElement a=InternalChildren[0],b=InternalChildren[1];
            var sans=Double.PositiveInfinity;
            if(Cote(d.Width)){
                a.Measure(new Size(d.Width-Petite-Espace,sans));b.Measure(new Size(Petite,sans));
                return new Size(d.Width,Math.Max(a.DesiredSize.Height,b.DesiredSize.Height));
            }
            a.Measure(new Size(d.Width,sans));b.Measure(new Size(d.Width,sans));
            return new Size(Math.Max(a.DesiredSize.Width,b.DesiredSize.Width),a.DesiredSize.Height+b.DesiredSize.Height);
        }
        protected override Size ArrangeOverride(Size t){
            if(InternalChildren.Count!=2)return t;
            UIElement a=InternalChildren[0],b=InternalChildren[1];
            if(Cote(t.Width)){
                a.Arrange(new Rect(0,0,t.Width-Petite-Espace,t.Height));b.Arrange(new Rect(t.Width-Petite,0,Petite,t.Height));
            }else{
                a.Arrange(new Rect(0,0,t.Width,a.DesiredSize.Height));b.Arrange(new Rect(0,a.DesiredSize.Height,t.Width,b.DesiredSize.Height));
            }
            return t;
        }
    }

    sealed partial class VuePrincipale {
        // La partie montrée ; rien : la plus récente.
        string partieMontree;
        bool releveEnCours;
        readonly HashSet<string> relevees=new HashSet<string>(StringComparer.Ordinal);
        const int PartiesCourtes=7;

        // Relit les journaux de ces parties, une fois chacun, puis refait la page si elle est encore là.
        void Relever(IEnumerable<Partie> lesquelles){
            if(releveEnCours||relecture||E.JeuLance||LancementVodka.VodkaTourne())return;
            bool complet;
            var l=lesquelles.Where(p=>p!=null&&!relevees.Contains(Releve.Cle(p))).ToList();
            l=l.Where(p=>{Releve.Lire(p,out complet);return !complet;}).ToList();
            if(l.Count==0)return;
            releveEnCours=true;
            relevees.UnionWith(l.Select(Releve.Cle));
            var fil=Dispatcher.CurrentDispatcher;
            var t=new Thread(()=>{
                var plusTard=new List<string>();
                try{foreach(var p in l)if(!Releve.Noter(p,LancementVodka.VodkaTourne))plusTard.Add(Releve.Cle(p));}
                finally{fil.BeginInvoke(new Action(()=>{
                    releveEnCours=false;relevees.ExceptWith(plusTard);
                    if(Page==2&&question==null&&E.Charge)Rafraichir();
                }));}
            }){IsBackground=true,Priority=ThreadPriority.BelowNormal,Name="courbes des parties"};
            t.Start();
        }

        FrameworkElement PageParties(){
            if(!EnEssai)return PageGptPerf();
            var page=Ui.Pile(Ui.Titre(L("Mes parties","My sessions"),Ui.Pastille(L("Tes parties avec la version ","Your sessions with version ")+NomVersion+L(". Rien ne quitte ce PC.",". Nothing leaves this PC."))));
            bool joue=E.JeuLance||LancementVodka.VodkaTourne();
            var ici=Partie.Lire(selection.Logs,false);
            string mods=DerniereAvecMods(ici);
            // Pendant une partie, ce qui s’écrit dans le dossier du moment n’est pas fini : seules les parties d’avant se montrent.
            var toutes=Partie.Historique(selection.Logs,12);
            if(ici!=null&&(!joue||mods!=null))toutes.Add(ici);
            if(selection==MoteurTest.V1943R4){
                toutes.AddRange(ModsGpt.Parties(12).Where(d=>!joue||d!=mods).Select(d=>Partie.Lire(d,true)).Where(p=>p!=null));
                RelireMods();
            }
            toutes=toutes.OrderByDescending(p=>p.Date).Take(13).ToList();
            if(joue)page.Children.Add(Ui.Carte(Ui.Section(L("Ta dernière partie","Your last session")),
                Ui.Puce("Accent",L("Tu joues en ce moment. Le résumé arrive à la fin de la partie.","You are playing right now. The summary comes when you quit."))));
            else if(mods!=null&&toutes.All(p=>p.Dossier!=mods))page.Children.Add(Ui.Carte(Ui.Puce("Accent",L("Tu as joué avec les mods, ","You played with mods, ")+new Partie{Date=Copies.Date(mods)}.Le+(relecture?
                L(". Le résumé arrive dans quelques secondes.",". The summary will be here in a few seconds."):L(". Son journal ne se lit pas : pas de résumé cette fois.",". Its log cannot be read: no summary this time.")))));
            if(toutes.Count==0){
                if(!joue&&mods==null)page.Children.Add(Ui.Carte(Ui.Section(L("Ta dernière partie","Your last session")),Ui.Note(L("Joue une première fois : le résumé apparaîtra ici.","Play once and the summary will show up here."))));
            }else if(joue)page.Children.Add(ListeParties(toutes,null));
            else{
                int n=Math.Max(0,toutes.FindIndex(p=>Releve.Cle(p)==partieMontree));
                var une=toutes[n];
                // Celle d’avant qui a été mesurée ; une partie trop courte ne compare rien.
                var avant=toutes.Skip(n+1).FirstOrDefault(p=>p.Fps>0);
                Relever(new[]{une,avant});
                var cote=new DeuxCartes();
                cote.Children.Add(CartePartie(une,avant,n==0));cote.Children.Add(ListeParties(toutes,une));
                page.Children.Add(cote);
            }
            var captures=LigneCaptures();
            if(captures!=null)page.Children.Add(captures);
            bool moderne=selection.Modern||selection==MoteurTest.V1919;
            if(moderne)page.Children.Add(Repli("comparer",L("Comparer deux parties","Compare two sessions"),L("FPS, saccades, mémoire et réglages, côte à côte.","FPS, stutters, memory and settings, side by side."),()=>Comparaison24()));
            page.Children.Add(Repli("details",L("Détails techniques","Technical details"),L("Préparation du jeu, latence, mémoire, fichiers de relevés.","Game preparation, latency, memory, measurement files."),()=>Ui.Pile(E.DernierePartie.Count>0?CarteDernierePartie():null,moderne?Pipelines24():null,ResultatEssai(false))));
            return page;
        }

        static double FpsDe(Partie p,Releve r){return p.Fps>0?p.Fps:r==null?0:r.Moyenne;}
        static double PiresDe(Partie p,Releve r){return p.Bas>0?p.Bas:r==null?0:r.Pires;}
        static int GelsDe(Partie p,Releve r){return r!=null&&r.Gels!=null?r.Gels.Length:p.Mods&&p.Fps>0?p.Gels:-1;}
        // « 1 toutes les 34 s », « 1 par minute », « 1 toutes les 2 min ».
        static string Rythme(int gels,double minutes){
            if(gels<=0||minutes<=0)return "";
            double s=minutes*60/gels;
            if(s>=55&&s<90)return L("1\u00a0par minute","1\u00a0per minute");
            return L("1\u00a0toutes les ","1\u00a0every ")+(s<55?Math.Max(1,Math.Round(s)).ToString("0",Langue.Culture)+"\u00a0s":s<5400?Math.Round(s/60).ToString("0",Langue.Culture)+"\u00a0min":Math.Round(s/3600).ToString("0",Langue.Culture)+"\u00a0h");
        }
        // Un chiffre de la partie, et ce qui a changé depuis celle d’avant. « mieux » : 1, c’est mieux ; -1, moins bien ; 0, sans avis.
        static FrameworkElement ChiffrePartie(string valeur,string nom,string change,int mieux,string couleur="Texte"){
            FrameworkElement bas=null;
            if(!String.IsNullOrEmpty(change)){
                var t=Ui.Txt(change,13,mieux>0?"Bon":mieux<0?"Alerte":"Doux");
                if(mieux==0)bas=t;
                else{
                    var d=new DockPanel{LastChildFill=true};
                    var f=Icones.Voir(mieux>0?Icones.Haut:Icones.Bas,14,Ui.B(mieux>0?"Bon":"Alerte"),2.6);f.VerticalAlignment=VerticalAlignment.Top;f.Margin=new Thickness(0,3,5,0);
                    DockPanel.SetDock(f,Dock.Left);d.Children.Add(f);d.Children.Add(t);bas=d;
                }
            }
            return Ui.Pile(Briques.Chiffre(valeur,nom,couleur).Marge(0,0,0,0),bas==null?null:bas.Marge(0,3,0,0));
        }
        static string Ecart(double ici,double avant,out int mieux){
            double e=Math.Round(ici)-Math.Round(avant);
            mieux=Math.Sign(e);
            return e==0?L("pareil qu’avant","same as before"):Math.Abs(e).ToString("0",Langue.Culture)+(e>0?L(" de plus qu’avant"," more than before"):L(" de moins qu’avant"," fewer than before"));
        }
        FrameworkElement CartePartie(Partie p,Partie avant,bool derniere){
            bool fini,finiAvant=true;
            var r=Releve.Lire(p,out fini);
            var ra=avant==null?null:Releve.Lire(avant,out finiAvant);
            double fps=FpsDe(p,r), pires=PiresDe(p,r), fa=avant==null?0:FpsDe(avant,ra), pa=avant==null?0:PiresDe(avant,ra);
            int gels=GelsDe(p,r), ga=avant==null?-1:GelsDe(avant,ra);
            var carte=Ui.Carte(Briques.Etiquette(derniere?L("Ta dernière partie","Your last session"):L("Une partie d’avant","An earlier session")).Marge(0,0,0,8),Ui.Puce(!p.Normale?"Alerte":p.Fps>0&&p.Fps<30?"Accent":"Bon",p.Phrase,16));
            var c=(StackPanel)carte.Child;
            if(!p.Normale)c.Children.Add(Ui.Rangee(Ui.Bouton(L("Que faire ?","What can I do?"),()=>{deplies.Add("aide-ferme");Aller(PageAideNo);})).Marge(0,4,0,0));
            var chiffres=new List<UIElement>();
            if(p.Minutes>0)chiffres.Add(ChiffrePartie(p.Duree,L("de jeu","played"),avant!=null&&avant.Minutes>0?L("avant : ","before: ")+avant.Duree:"",0));
            int mieux;
            string ecart;
            if(fps>0){
                ecart=fa>0?Ecart(fps,fa,out mieux):Rien(out mieux);
                chiffres.Add(ChiffrePartie(fps.ToString("0",Langue.Culture),p.Affiches>fps+1?L("FPS réels, ","real FPS, ")+p.Affiches.ToString("0",Langue.Culture)+L(" à l’écran"," on screen"):L("FPS réels en moyenne","real FPS on average"),ecart,mieux,"Accent"));
            }
            if(pires>0){
                ecart=pa>0?Ecart(pires,pa,out mieux):Rien(out mieux);
                chiffres.Add(ChiffrePartie(pires.ToString("0",Langue.Culture),L("FPS dans les pires moments","FPS at the worst moments"),ecart,mieux));
            }
            if(gels>=0&&p.Minutes>0){
                double ici=gels/p.Minutes, la=ga<0||avant.Minutes<=0?-1:ga/avant.Minutes;
                mieux=la<0||Math.Abs(ici-la)<=.1*Math.Max(ici,la)?0:ici<la?1:-1;
                chiffres.Add(ChiffrePartie(gels.ToString(Langue.Culture),(gels>1?L("gels","freezes"):L("gel","freeze"))+(gels>0?", "+Rythme(gels,p.Minutes):""),
                    la<0?"":mieux==0?L("comme avant","as before"):mieux>0?L("moins souvent qu’avant","less often than before"):L("plus souvent qu’avant","more often than before"),mieux));
            }
            if(chiffres.Count>0)c.Children.Add(Briques.Grille(132,4,chiffres.ToArray()).Marge(0,14,0,16));
            if(r!=null&&r.Fps.Length>1){
                var titre=new DockPanel{LastChildFill=true,Margin=new Thickness(0,0,Courbe.Droite,6)};
                if(fa>0){
                    var trait=new System.Windows.Shapes.Line{X2=24,Stroke=Ui.B("Texte"),StrokeThickness=1.5,StrokeDashArray=new DoubleCollection(new double[]{3,3.4}),StrokeDashCap=PenLineCap.Round,VerticalAlignment=VerticalAlignment.Center,Margin=new Thickness(12,3,9,0)};
                    var repere=Ui.RangeeCentree(trait,Ui.Txt(L("partie d’avant : ","session before: ")+fa.ToString("0",Langue.Culture),13,"Texte"));
                    DockPanel.SetDock(repere,Dock.Right);titre.Children.Add(repere);
                }
                titre.Children.Add(Ui.Txt(L("Images par seconde pendant la partie","Frames per second during the session"),14.5,"Texte",true));
                c.Children.Add(titre);
                c.Children.Add(new Courbe(r,fa,L("Courbe des images par seconde : ","Frames per second: ")+fps.ToString("0",Langue.Culture)+L(" en moyenne, "," on average, ")+pires.ToString("0",Langue.Culture)+L(" dans les pires moments"," at the worst moments")+
                    (gels<0?"":", "+gels+(gels>1?L(" gels"," freezes"):L(" gel"," freeze")))+(fa>0?L(". Partie d’avant : ",". Session before: ")+fa.ToString("0",Langue.Culture):"")+L(". Les flèches donnent chaque moment.",". Use the arrow keys for each moment.")));
            }
            string note=!fini&&releveEnCours?L("Les gels et la courbe complète arrivent dans quelques secondes.","The freezes and the full curve will be here in a few seconds."):
                r==null||r.Fps.Length<2?L("Pas de courbe pour cette partie : elle était trop courte, ou son journal n’est plus là. Les autres sont dans la liste.","No curve for this session: it was too short, or its log is gone. The others are in the list."):
                gels>0?L("Un gel : l’image reste bloquée plus d’un dixième de seconde.","A freeze: the picture is stuck for more than a tenth of a second.")+(gels>1?L(" Un trait peut en regrouper plusieurs."," One mark can stand for several."):""):null;
            if(note!=null)c.Children.Add(Ui.Txt(note,13.5,"Doux").Marge(0,8,0,2));
            return carte;
        }
        static string Rien(out int mieux){mieux=0;return "";}

        // Toutes les parties, la plus récente en haut : un clic montre la sienne.
        FrameworkElement ListeParties(List<Partie> toutes,Partie choisie){
            var carte=Ui.Carte(Ui.Section(L("Toutes tes parties","All your sessions")));
            var c=(StackPanel)carte.Child;
            bool tout=deplies.Contains("parties");
            var vues=toutes.Where((p,i)=>tout||i<PartiesCourtes||p==choisie).ToList();
            foreach(var p in vues)c.Children.Add(LignePartie(p,p==choisie,choisie!=null));
            if(toutes.Count>PartiesCourtes){
                var b=Ui.Bouton(tout?L("Montrer moins","Show fewer"):L("Tout montrer","Show all")+" ("+toutes.Count+")",()=>{if(!deplies.Remove("parties"))deplies.Add("parties");Rafraichir();});
                b.Margin=new Thickness(0,10,0,4);
                AutomationProperties.SetAutomationId(b,"parties-toutes");
                c.Children.Add(b);
            }
            return carte;
        }
        FrameworkElement LignePartie(Partie p,bool choisie,bool libre){
            string fin=!p.Normale?L("fermée toute seule","closed on its own"):p.Verdict.Length>0?p.Verdict:L("trop courte","too short");
            var g=new Grid();
            g.ColumnDefinitions.Add(new ColumnDefinition());g.ColumnDefinitions.Add(new ColumnDefinition{Width=GridLength.Auto});
            var quand=Ui.Pile(Ui.Txt(p.Quand,14.5,"Texte",true),Ui.Txt(String.Join("   ·   ",new[]{p.Minutes>0?p.Duree:"",p.Mods?p.Court:""}.Where(x=>x.Length>0)),13,choisie?"Texte":"Doux"));
            var fps=Ui.Txt(p.Fps>0?p.Fps.ToString("0",Langue.Culture)+" FPS":"",14.5,"Texte",true);fps.TextAlignment=TextAlignment.Right;
            var dit=Ui.Txt(fin,13,!p.Normale?"Alerte":choisie?"Texte":"Doux");dit.TextAlignment=TextAlignment.Right;
            var droite=Ui.Pile(fps,dit);droite.Margin=new Thickness(10,0,0,0);
            Grid.SetColumn(droite,1);g.Children.Add(quand);g.Children.Add(droite);
            var tout=new Grid{Margin=new Thickness(-12,0,-12,0)};
            if(choisie)tout.Children.Add(new Plaque{Rayon=14,Background=Ui.B("OngletChoisi"),BorderBrush=Ui.B("Bord"),Trait=1,Opacity=.7});
            g.Margin=new Thickness(12,7,12,8);tout.Children.Add(g);
            string nom=p.Quand+(p.Mods?p.Avec:"")+(p.Minutes>0?", "+p.Duree:"")+(p.Fps>0?", "+p.Fps.ToString("0",Langue.Culture)+L(" FPS réels"," real FPS"):"")+
                (p.Affiches>0?", "+p.Affiches.ToString("0",Langue.Culture)+L(" affichés"," on screen"):"")+", "+fin+(choisie?L(", sélectionnée",", selected"):"");
            if(!libre){AutomationProperties.SetName(tout,nom);return tout.Marge(-12,2,-12,2);}
            var b=new Button{Style=Ui.S("Rangee"),Content=tout,HorizontalAlignment=HorizontalAlignment.Stretch,HorizontalContentAlignment=HorizontalAlignment.Stretch,Margin=new Thickness(0,1,0,1)};
            b.Click+=(s,e)=>{
                if(choisie)return;
                bool souris=!(InputManager.Current.MostRecentInputDevice is KeyboardDevice);
                partieMontree=Releve.Cle(p);Rafraichir();
                if(souris)defilement.ScrollToTop();
            };
            if(p.Affiches>0)b.ToolTip=p.Fps.ToString("0",Langue.Culture)+L(" FPS réels, "," real FPS, ")+p.Affiches.ToString("0",Langue.Culture)+L(" affichés à l’écran"," on screen");
            AutomationProperties.SetAutomationId(b,"partie-"+Releve.Cle(p));AutomationProperties.SetName(b,nom);
            return b;
        }
    }
}
