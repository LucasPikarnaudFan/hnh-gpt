// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Diagnostics;
using System.Globalization;
using System.IO.MemoryMappedFiles;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;

namespace Hnh {
    // Le pseudo des amis au-dessus de leur tête. Le menu dit où (hnh_online_noms.hpp) dans une petite mémoire partagée,
    // ouverte pour ce lancement seulement ; ici on dessine, dans de petites fenêtres transparentes que la souris traverse,
    // par-dessus le jeu. Rien n'est écrit dans le jeu, sur le disque ou sur le réseau. Fenêtré ou sans bordures.
    // Quand la grande carte du jeu est ouverte, le menu donne la place de leur flèche : le pseudo s'écrit à côté, à toute distance.
    sealed class Etiquettes1160 : IDisposable {
        internal const string Nom="HNH_NOMS_HNH";
        internal const int Taille=216;
        const int Perime=250; // ms sans nouvelle : le jeu est arrêté, ou il charge
        const int Vite=15,Lent=100;
        internal const int Bout=400000; // mètres : plus loin que tout ce que le menu accepte
        MemoryMappedFile fichier;
        MemoryMappedViewAccessor vue;
        readonly byte[] octets=new byte[Taille];
        readonly Ami[] amis={new Ami(),new Ami(),new Ami(),new Ami()};
        readonly Pancarte[] pancartes=new Pancarte[5]; // une par place, puis le dernier coup
        readonly Dispatcher ui;
        DispatcherTimer minuterie;
        int ferme,pid,vuA,luA;
        Etiquettes1160(Dispatcher dispatcher){ui=dispatcher;}

        // Un seul interrupteur, le même que la carte du jeu : HNH_JOUEURS_CARTE, que la prudence met à 0 après un crash.
        internal static Etiquettes1160 Preparer(ProcessStartInfo psi) {
            var env=psi.EnvironmentVariables;
            env.Remove(Nom);
            env.Remove("HNH_RADAR_HNH"); // l'ancienne carte du menu F4 : celle du jeu la remplace
            var app=Application.Current;
            if(env["HNH_JOUEURS_CARTE"]=="0" || app==null || app.Dispatcher.HasShutdownStarted)return null;
            var r=new Etiquettes1160(app.Dispatcher);
            try{
                string nom=@"Local\HNH-Noms-"+Guid.NewGuid().ToString("N");
                r.fichier=MemoryMappedFile.CreateNew(nom,Taille,MemoryMappedFileAccess.ReadWrite);
                r.vue=r.fichier.CreateViewAccessor(0,Taille,MemoryMappedFileAccess.Read);
                env[Nom]=nom;
                return r;
            }catch(Exception){r.Liberer();return null;}
        }
        internal void Attacher(int id){
            pid=id;
            try{ui.BeginInvoke(new Action(()=>{
                if(Volatile.Read(ref ferme)!=0)return;
                minuterie=new DispatcherTimer(DispatcherPriority.Render,ui);
                minuterie.Interval=TimeSpan.FromMilliseconds(Lent);
                minuterie.Tick+=Actualiser;
                minuterie.Start();
            }));}catch(InvalidOperationException){Dispose();}
        }

        internal sealed class Ami {
            internal bool Visible;
            internal double X,Y,Force,Vie;
            internal int Metres,Etat; // Etat : 1 en pause, 2 en voiture
            internal bool Carte;      // à côté de sa flèche, sur la grande carte du jeu
            internal string Pseudo="";
            readonly byte[] lu=new byte[24];
            // Le nom ne change presque jamais : le relire seulement quand ses octets changent.
            internal void Nommer(byte[] b,int i,int place){
                bool meme=Pseudo.Length!=0;
                for(int k=0;k<24;k++)if(lu[k]!=b[i+k]){meme=false;lu[k]=b[i+k];}
                if(!meme)Pseudo=Lisible(b,i,place);
            }
        }
        static readonly UTF8Encoding utf=new UTF8Encoding(false,true);
        // Déjà propre dans le menu, contrôlé encore : il vient d'un autre PC.
        static string Lisible(byte[] b,int i,int place){
            int n=0;
            while(n<24 && b[i+n]!=0)n++;
            if(n>0 && n<24)try{
                string s=utf.GetString(b,i,n).Trim();
                bool bon=s.Length!=0;
                foreach(char c in s)if(char.IsControl(c) || char.GetUnicodeCategory(c)==UnicodeCategory.Format)bon=false;
                if(bon)return s;
            }catch(DecoderFallbackException){}
            return Langue.L("Joueur ","Player ")+(place+1);
        }
        static bool Entre(float v,double bas,double haut){return !float.IsNaN(v) && v>=bas && v<=haut;}
        // Faux : la trame n'est pas à montrer (en cours d'écriture, trop vieille, d'une autre version, ou abîmée).
        internal static bool Lire(byte[] b,int maintenant,Ami[] amis,out int coups){
            coups=0;
            foreach(var a in amis)a.Visible=false;
            if(b==null || b.Length!=Taille || (BitConverter.ToInt32(b,0)&1)!=0 || BitConverter.ToInt32(b,8)!=1160)return false;
            if(unchecked((uint)(maintenant-BitConverter.ToInt32(b,12)))>Perime)return false;
            int visibles=BitConverter.ToInt32(b,16);
            coups=BitConverter.ToInt32(b,20);
            if((visibles&~15)!=0 || (coups&~3)!=0){coups=0;return false;}
            for(int p=0;p<4;p++){
                if((visibles&(1<<p))==0)continue;
                int o=24+48*p;
                float x=BitConverter.ToSingle(b,o),y=BitConverter.ToSingle(b,o+4),force=BitConverter.ToSingle(b,o+8),vie=BitConverter.ToSingle(b,o+12);
                uint metres=BitConverter.ToUInt32(b,o+16);
                int etat=BitConverter.ToInt32(b,o+20);
                bool carte=(etat&~3)==4;
                if(!Entre(x,0,1) || !Entre(y,0,1) || !Entre(force,0,1) || !Entre(vie,-1,1) || metres>(carte?Bout:1000))continue;
                if(carte)etat&=3;
                var a=amis[p];
                a.X=x;a.Y=y;a.Force=force;a.Vie=vie;a.Metres=(int)metres;
                a.Etat=etat==1 || etat==2?etat:0;a.Carte=carte;
                a.Nommer(b,o+24,p);
                a.Visible=force>=.04;
            }
            return true;
        }
        // De près, taille normale ; de loin, un peu plus petit, mais toujours lisible.
        internal static double Echelle(int metres){return Math.Round(20*(1-.38*Math.Min(1,Math.Max(0,metres-12)/110d)))/20;}
        internal const double SurLaCarte=.85; // loin ou près, la même taille : c'est la carte qui dit la distance
        // Trois amis dans la même voiture : leurs têtes se touchent, leurs pseudos s'empilent. L'ordre des places ne change pas : rien ne saute.
        internal static void Ecarter(double[] x,double[] y,Ami[] amis,double large,double haut){
            for(int p=1;p<4;p++){
                if(!amis[p].Visible)continue;
                for(int q=0;q<p;q++)
                    if(amis[q].Visible && Math.Abs(x[p]-x[q])<large && Math.Abs(y[p]-y[q])<haut-.01){y[p]=y[q]-haut;q=-1;} // plus haut, puis revoir les autres
            }
        }

        [StructLayout(LayoutKind.Sequential)] struct XY {internal int X,Y;}
        [StructLayout(LayoutKind.Sequential)] struct Cadre {internal int X,Y,L,H;}
        [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
        [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out int id);
        [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h,out Cadre cadre);
        [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h,ref XY p);
        [DllImport("user32.dll",EntryPoint="GetWindowLongW")] static extern int Style(IntPtr h,int index);
        [DllImport("user32.dll",EntryPoint="SetWindowLongW")] static extern int ChangerStyle(IntPtr h,int index,int valeur);
        [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h,IntPtr ordre,int x,int y,int l,int t,uint options);
        [DllImport("kernel32.dll")] static extern int GetTickCount();

        // Une fenêtre au launcher, jamais un changement de celle du jeu. Créée au premier besoin, puis réemployée.
        sealed class Pancarte {
            internal readonly Etiquette1160 Dessin=new Etiquette1160();
            Window fenetre;
            IntPtr hwnd;
            int x=int.MinValue,y,cacheeA,devantA;
            bool montree;
            internal bool Ouvrir(){
                if(fenetre!=null)return true;
                fenetre=new Window{WindowStyle=WindowStyle.None,AllowsTransparency=true,Background=Brushes.Transparent,Title="HNH",
                    ShowInTaskbar=false,ShowActivated=false,Focusable=false,IsHitTestVisible=false,
                    WindowStartupLocation=WindowStartupLocation.Manual,ResizeMode=ResizeMode.NoResize,
                    Width=Etiquette1160.Largeur,Height=Etiquette1160.Hauteur,Content=Dessin};
                hwnd=new WindowInteropHelper(fenetre).EnsureHandle();
                const int modes=0x08000000|0x80|0x20; // NOACTIVATE, TOOLWINDOW, TRANSPARENT
                ChangerStyle(hwnd,-20,Style(hwnd,-20)|modes);
                return (Style(hwnd,-20)&modes)==modes;
            }
            // `px`, `py` : la tête, en pixels dans l'image du jeu. L'étiquette n'en sort jamais (un autre écran est peut-être à côté) :
            // au bord, elle glisse, et sa flèche montre toujours la tête.
            internal void Placer(IntPtr jeu,XY coin,Cadre c,double px,double py,int maintenant){
                var dpi=VisualTreeHelper.GetDpi(fenetre);
                double sx=dpi.DpiScaleX,sy=dpi.DpiScaleY,z=Grandeur(c.H);
                double l=Etiquette1160.Largeur*z/sx,h=Etiquette1160.Hauteur*z/sy;
                Dessin.Zoom=z/sx;
                if(Math.Abs(fenetre.Width-l)>.01)fenetre.Width=l;
                if(Math.Abs(fenetre.Height-h)>.01)fenetre.Height=h;
                int w=(int)Math.Round(l*sx),t=(int)Math.Round(h*sy);
                int libre=(int)Math.Round(px-w/2d),dedans=Math.Max(0,Math.Min(c.L-w,libre));
                Dessin.Decalage=(libre-dedans)*(double)Etiquette1160.Largeur/w;
                int nx=coin.X+dedans,ny=coin.Y+Math.Max(0,Math.Min(c.H-t,(int)Math.Round(py-t)));
                cacheeA=maintenant;
                // Plein écran sans bordure : le jeu passe devant tout quand il est activé (vodka, WM_ACTIVATE). L'étiquette reprend sa place deux fois par seconde.
                if(montree && nx==x && ny==y && unchecked((uint)(maintenant-devantA))<500)return;
                x=nx;y=ny;devantA=maintenant;
                if(!SetWindowPos(hwnd,new IntPtr(-1),x,y,0,0,0x0011))return; // devant, sans taille ni activation
                if(montree)return;
                if(GetForegroundWindow()!=jeu)return;
                fenetre.Show();montree=true;
            }
            // Vide tout de suite, fermée un peu plus tard : une tête qui passe derrière un poteau ne fait pas clignoter de fenêtre.
            internal void Cacher(int maintenant,bool vite){
                if(!montree)return;
                Dessin.Vider();
                if(vite || unchecked((uint)(maintenant-cacheeA))>600){fenetre.Hide();montree=false;x=int.MinValue;}
            }
            internal void Fermer(){
                Dessin.Vider();
                if(fenetre!=null){fenetre.Content=null;fenetre.Close();fenetre=null;}
                montree=false;
            }
        }
        void ToutCacher(int t,bool vite){
            foreach(var p in pancartes)if(p!=null)p.Cacher(t,vite);
        }
        static double Grandeur(int hauteur){return Math.Max(.8,Math.Min(2.2,hauteur/1080d));}
        readonly double[] px=new double[4],py=new double[4];
        void Rythme(int ms){if((int)minuterie.Interval.TotalMilliseconds!=ms)minuterie.Interval=TimeSpan.FromMilliseconds(ms);}
        void Actualiser(object sender,EventArgs e){
            if(Volatile.Read(ref ferme)!=0)return;
            try{
                int t=GetTickCount(),id;
                Cadre c;var coin=new XY();
                var jeu=GetForegroundWindow();
                if(jeu==IntPtr.Zero || GetWindowThreadProcessId(jeu,out id)==0 || id!=pid ||
                   !GetClientRect(jeu,out c) || c.H<300 || c.L<400 || !ClientToScreen(jeu,ref coin)){ToutCacher(t,true);Rythme(Lent);return;}
                int debut=vue.ReadInt32(0);
                bool entiere=(debut&1)==0;
                if(entiere){
                    Thread.MemoryBarrier();
                    vue.ReadArray(0,octets,0,Taille);
                    Thread.MemoryBarrier();
                    entiere=debut==vue.ReadInt32(0);
                }
                if(!entiere){ // le menu écrit : l'image d'avant reste, mais pas pour toujours
                    if(unchecked((uint)(t-luA))>Perime)ToutCacher(t,true);
                    return;
                }
                t=luA=GetTickCount(); // après la copie : sinon une trame écrite entre les deux semblerait venir du futur
                int coups;
                if(!Lire(octets,t,amis,out coups)){ToutCacher(t,true);Rythme(Lent);return;}
                bool quelquun=coups!=0;
                for(int p=0;p<4;p++){px[p]=amis[p].X*c.L;py[p]=amis[p].Y*c.H;}
                Ecarter(px,py,amis,180*Grandeur(c.H),37*Grandeur(c.H));
                for(int p=0;p<4;p++){
                    var a=amis[p];
                    if(!a.Visible){if(pancartes[p]!=null)pancartes[p].Cacher(t,false);continue;}
                    quelquun=true;
                    var n=pancartes[p]??(pancartes[p]=new Pancarte());
                    if(!n.Ouvrir()){Dispose();return;}
                    n.Dessin.Montrer(a.Pseudo,p,a.Metres,a.Force,a.Vie,a.Carte?SurLaCarte:Echelle(a.Metres),a.Etat);
                    n.Placer(jeu,coin,c,px[p],py[p],t);
                }
                if(coups!=0){
                    var n=pancartes[4]??(pancartes[4]=new Pancarte());
                    if(!n.Ouvrir()){Dispose();return;}
                    n.Dessin.Annoncer(coups);
                    n.Placer(jeu,coin,c,c.L*.5,c.H*.14,t);
                }else if(pancartes[4]!=null)pancartes[4].Cacher(t,false);
                if(quelquun)vuA=t;
                Rythme(quelquun || unchecked((uint)(t-vuA))<1500?Vite:Lent);
            }catch(Exception){Dispose();}
        }
        void Liberer(){
            if(minuterie!=null){minuterie.Stop();minuterie.Tick-=Actualiser;minuterie=null;}
            for(int i=0;i<pancartes.Length;i++)if(pancartes[i]!=null){pancartes[i].Fermer();pancartes[i]=null;}
            Array.Clear(octets,0,Taille);
            for(int i=0;i<4;i++)amis[i]=new Ami();
            if(vue!=null){vue.Dispose();vue=null;}
            if(fichier!=null){fichier.Dispose();fichier=null;}
        }
        public void Dispose(){
            if(Interlocked.Exchange(ref ferme,1)!=0)return;
            if(ui.CheckAccess())Liberer();
            else if(!ui.HasShutdownStarted)try{ui.BeginInvoke(new Action(Liberer));}catch(InvalidOperationException){}
            else Liberer();
        }
    }

    // Une étiquette : une flèche de la couleur du joueur vers sa tête, son pseudo, la distance (une petite voiture à côté s'il est en voiture ;
    // « en pause » à la place s'il a mis son jeu en pause), et sa vie s'il est blessé.
    sealed class Etiquette1160 : FrameworkElement {
        internal const int Largeur=280,Hauteur=62;
        // Les couleurs des places : les mêmes que sur la carte du jeu (hnh_online_carte.hpp, kCouleurs).
        internal static readonly uint[] Couleurs={0xffff729e,0xff54f4e3,0xffffc663,0xffc7a6ff};
        static SolidColorBrush Teinte(uint c){
            var b=new SolidColorBrush(Color.FromArgb((byte)(c>>24),(byte)(c>>16),(byte)(c>>8),(byte)c));b.Freeze();return b;
        }
        static readonly Brush fond=Teinte(0xb8080b16),creux=Teinte(0xff2a3046),blanc=Teinte(0xfffafbff),vert=Teinte(0xff78efa0),jaune=Teinte(0xffffc663),rouge=Teinte(0xffff5d73);
        static readonly Brush[] pinceaux=Array.ConvertAll(Couleurs,Teinte);
        static readonly Pen bord=Trait(0xff080b16,1.2);
        static Pen Trait(uint c,double l){var p=new Pen(Teinte(c),l);p.Freeze();return p;}
        static readonly Geometry fleche=Fleche();
        static Geometry Fleche(){var g=Geometry.Parse("M 0,0 L -8,-10 L 0,-7 L 8,-10 Z");g.Freeze();return g;}
        static readonly Typeface police=new Typeface(new FontFamily("Segoe UI"),FontStyles.Normal,FontWeights.SemiBold,FontStretches.Normal);
        FormattedText titre,detail;
        string texte="",suite="";
        int place=-1,coups;
        double force=1,vie=-1,echelle=1,zoom=1,decalage,densite;
        bool vide=true;
        internal bool Vide {get{return vide;}}
        internal double Zoom {set{if(zoom!=value){zoom=value;InvalidateVisual();}}}
        internal double Decalage {set{if(decalage!=value){decalage=value;InvalidateVisual();}}} // la tête n'est plus au milieu : le bord de l'image
        static string Distance(int m){return m>=1000?m/1000+Langue.L(",",".")+m/100%10+" km":m>=100?(m/10*10)+" m":m+" m";}
        internal static string Detail(int m,int etat){return etat==1?Langue.L("en pause","paused"):etat==2?Distance(m)+" 🚗":Distance(m);}
        internal void Montrer(string pseudo,int p,int metres,double f,double v,double k,int etat=0){
            f=Math.Round(f*16)/16;
            v=v<0?-1:Math.Round(v*50)/50;
            string d=Detail(metres,etat);
            if(!vide && coups==0 && texte==pseudo && suite==d && place==p && force==f && vie==v && echelle==k)return;
            if(texte!=pseudo || place!=p || coups!=0)titre=null;
            if(suite!=d || place!=p || coups!=0)detail=null;
            texte=pseudo;suite=d;place=p;force=f;vie=v;echelle=k;coups=0;vide=false;
            InvalidateVisual();
        }
        // Un coup porté ou reçu, comme le disait l'ancien radar. Ni nom ni santé.
        internal void Annoncer(int c){
            if(!vide && coups==c)return;
            coups=c;vide=false;force=1;echelle=1;vie=-1;titre=detail=null;suite="";
            texte=c==3?Langue.L("ÉCHANGE DE COUPS","TRADED HITS"):c==1?Langue.L("COUP PORTÉ","HIT LANDED"):Langue.L("COUP REÇU","HIT TAKEN");
            InvalidateVisual();
        }
        internal void Vider(){
            if(vide)return;
            vide=true;titre=detail=null;texte=suite="";place=-1;coups=0;
            InvalidateVisual();
        }
        FormattedText Texte(string s,Brush b,double taille,double limite){
            var t=new FormattedText(s,CultureInfo.CurrentUICulture,FlowDirection.LeftToRight,police,taille,b,densite);
            t.MaxTextWidth=limite;t.MaxLineCount=1;t.Trimming=TextTrimming.CharacterEllipsis;
            return t;
        }
        protected override void OnRender(DrawingContext dc){
            if(vide)return;
            double dpi=VisualTreeHelper.GetDpi(this).PixelsPerDip;
            if(densite!=dpi){densite=dpi;titre=detail=null;}
            double tete=Largeur/2d+decalage;
            if(titre==null)titre=Texte(texte,coups==0?blanc:coups==1?pinceaux[1]:pinceaux[0],15,190);
            if(detail==null && suite.Length!=0)detail=Texte(suite,pinceaux[place],12.5,70);
            dc.PushTransform(new ScaleTransform(zoom,zoom));
            dc.PushOpacity(force);
            dc.PushTransform(new ScaleTransform(echelle,echelle,tete,Hauteur));
            bool barre=vie>=0;
            double large=titre.Width+(detail==null?0:8+detail.Width)+20,haut=barre?33:26,y=Hauteur-15-haut;
            double demi=large*echelle/2,milieu=tete+(Math.Max(demi,Math.Min(Largeur-demi,tete))-tete)/echelle,gauche=milieu-large/2;
            dc.DrawRoundedRectangle(fond,null,new Rect(gauche,y,large,haut),9,9);
            dc.DrawText(titre,new Point(gauche+10,y+13-titre.Height/2));
            if(detail!=null)dc.DrawText(detail,new Point(gauche+18+titre.Width,y+13.5-detail.Height/2));
            if(barre){
                dc.DrawRoundedRectangle(creux,null,new Rect(gauche+10,y+25,large-20,4),2,2);
                if(vie>0)dc.DrawRoundedRectangle(vie>.6?vert:vie>.3?jaune:rouge,null,new Rect(gauche+10,y+25,(large-20)*vie,4),2,2);
            }
            if(coups==0){
                dc.PushTransform(new TranslateTransform(tete,Hauteur-1));
                dc.DrawGeometry(pinceaux[place],bord,fleche);
                dc.Pop();
            }
            dc.Pop();dc.Pop();dc.Pop();
        }
    }
}
