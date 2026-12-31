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
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Threading;

namespace Hnh {
    // Carte relative indépendante des objectifs natifs. Uniquement dans la session
    // de ce lancement, sans historique des positions, lecture des fichiers ou réseau.
    sealed class Radar1153 : IDisposable {
        const string Nom="HNH_RADAR_HNH";
        MemoryMappedFile fichier;
        MemoryMappedViewAccessor vue;
        readonly byte[] octets=new byte[328];
        readonly Dispatcher ui;
        int ferme,pid;
        DispatcherTimer minuterie;
        Window fenetre;
        Carte1153 carte;
        IntPtr hwnd;
        Radar1153(Dispatcher dispatcher){ui=dispatcher;}
        internal static Radar1153 Preparer(ProcessStartInfo psi,bool permis) {
            psi.EnvironmentVariables.Remove(Nom);
            var app=Application.Current;
            if(!permis || app==null || app.Dispatcher.HasShutdownStarted)return null;
            var r=new Radar1153(app.Dispatcher);
            try{
                string nom=@"Local\HNH-Radar-"+Guid.NewGuid().ToString("N");
                r.fichier=MemoryMappedFile.CreateNew(nom,328,MemoryMappedFileAccess.ReadWrite);
                r.vue=r.fichier.CreateViewAccessor(0,328,MemoryMappedFileAccess.Read);
                psi.EnvironmentVariables[Nom]=nom;
                return r;
            }catch(Exception){r.Liberer();return null;}
        }
        internal void Attacher(int id){
            pid=id;
            try{ui.BeginInvoke(new Action(()=>{
                if(Volatile.Read(ref ferme)!=0)return;
                minuterie=new DispatcherTimer(DispatcherPriority.Background,ui);
                minuterie.Interval=TimeSpan.FromMilliseconds(250);
                minuterie.Tick+=Actualiser;
                minuterie.Start();
            }));}catch(InvalidOperationException){Dispose();}
        }
        [StructLayout(LayoutKind.Sequential)] struct XY {internal int X,Y;}
        [StructLayout(LayoutKind.Sequential)] struct Cadre {internal int X,Y,L,H;}
        [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
        [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out int id);
        [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h,out Cadre cadre);
        [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h,ref XY p);
        [DllImport("user32.dll")] static extern bool GetCursorPos(out XY p);
        [DllImport("user32.dll",EntryPoint="GetWindowLongW")] static extern int Style(IntPtr h,int index);
        [DllImport("user32.dll",EntryPoint="SetWindowLongW")] static extern int ChangerStyle(IntPtr h,int index,int valeur);
        [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h,IntPtr ordre,int x,int y,int l,int t,uint options);
        [DllImport("kernel32.dll")] static extern int GetTickCount();
        int xAvant=int.MinValue,yAvant;
        // La fenêtre F4 par défaut est centrée. Réserver son espace physique
        // avant de choisir la vue à droite, même avec une mise à l'échelle DPI.
        internal static double EchelleCarte(int l,int h,double sx,double sy,int indicateurs) {
            if((indicateurs&16)==0 || l<=0 || h<=0 || !(sx>0 && sy>0))return 0;
            int taille=(indicateurs>>6)&255;
            if(taille<70 || taille>150)taille=100;
            double k=Math.Max(.35,Math.Min(h*taille/144000d,Math.Min(l*.96/1400,h*.94/900)));
            double place=(l-1452*k)*.5-Math.Max(6,l/80);
            double zoom=Math.Min(1,Math.Min(place/(Carte1153.CarteL*sx),(h-24)/(Carte1153.CarteH*sy)));
            return zoom>=.68 ? zoom : 0;
        }
        void Cacher(){
            if(fenetre!=null && fenetre.IsVisible)fenetre.Hide();
            xAvant=int.MinValue;
            if(carte!=null)carte.Vider();
            Array.Clear(octets,0,octets.Length);
            if(minuterie!=null)minuterie.Interval=TimeSpan.FromMilliseconds(250);
        }
        void Actualiser(object sender,EventArgs e) {
            if(Volatile.Read(ref ferme)!=0)return;
            try{
                int id; Cadre c; var coin=new XY();
                var jeu=GetForegroundWindow();
                if(jeu==IntPtr.Zero || GetWindowThreadProcessId(jeu,out id)==0 || id!=pid ||
                   !GetClientRect(jeu,out c) || c.H<420 || c.L<540 || !ClientToScreen(jeu,ref coin)) {Cacher();return;}
                int debut=vue.ReadInt32(0);
                if(debut==0 || (debut&1)!=0){CacherSiPerime();return;}
                Thread.MemoryBarrier();
                vue.ReadArray(0,octets,0,octets.Length);
                Thread.MemoryBarrier();
                if(debut!=vue.ReadInt32(0) || debut!=BitConverter.ToInt32(octets,0)){CacherSiPerime();return;}
                if(carte==null)carte=new Carte1153();
                int flags=BitConverter.ToInt32(octets,16);
                if((flags&15)==0){Cacher();return;}
                if(fenetre==null){
                    fenetre=new Window{WindowStyle=WindowStyle.None,AllowsTransparency=true,Background=Brushes.Transparent,
                        ShowInTaskbar=false,ShowActivated=false,Focusable=false,IsHitTestVisible=false,
                        WindowStartupLocation=WindowStartupLocation.Manual,ResizeMode=ResizeMode.NoResize,
                        Width=Carte1153.Largeur,Height=Carte1153.Hauteur,Content=new Viewbox{Child=carte}};
                    hwnd=new WindowInteropHelper(fenetre).EnsureHandle();
                    // Fenêtre propre au launcher, jamais de modification du HWND du jeu.
                    const int modes=0x08000000|0x80|0x20; // NOACTIVATE, TOOLWINDOW, TRANSPARENT
                    ChangerStyle(hwnd,-20,Style(hwnd,-20)|modes);
                    if((Style(hwnd,-20)&modes)!=modes){Dispose();return;}
                }
                var echelle=VisualTreeHelper.GetDpi(fenetre);
                double sx=echelle.DpiScaleX, sy=echelle.DpiScaleY;
                double z=EchelleCarte(c.L,c.H,sx,sy,flags);
                bool grand=z>0,menu=(flags&16)!=0;
                carte.Reduit=!grand;
                int t=GetTickCount();
                if(!carte.Lire(octets,t)){Cacher();return;}
                dernier=t;
                if(!grand)z=Math.Min(1,Math.Min((c.L-16)/(carte.Width*sx),(c.H-16)/(carte.Height*sy)));
                if(z<=0){Cacher();return;}
                if(fenetre.Width!=carte.Width*z)fenetre.Width=carte.Width*z;
                if(fenetre.Height!=carte.Height*z)fenetre.Height=carte.Height*z;
                int marge=Math.Max(6,c.L/80);
                int x=coin.X+(menu?c.L-(int)Math.Ceiling(fenetre.Width*sx)-marge:marge);
                int y=coin.Y+Math.Max(0,menu?(c.H-(int)(fenetre.Height*sy))/2:c.H-(int)(fenetre.Height*sy)-c.H/5);
                if(!fenetre.IsVisible || xAvant!=x || yAvant!=y){
                    xAvant=x;yAvant=y;
                    if(!SetWindowPos(hwnd,new IntPtr(-1),x,y,0,0,0x0011)){Cacher();return;}
                    if(GetForegroundWindow()!=jeu){Cacher();return;}
                    if(!fenetre.IsVisible)fenetre.Show();
                }
                XY souris;
                if(GetCursorPos(out souris))carte.Pointer((souris.X-x)/(sx*z),(souris.Y-y)/(sy*z));
                if(minuterie.Interval.TotalMilliseconds!=15)minuterie.Interval=TimeSpan.FromMilliseconds(15);
            }catch(Exception){Dispose();}
        }
        int dernier;
        void CacherSiPerime(){if(unchecked((uint)(GetTickCount()-dernier))>900)Cacher();}
        void Liberer(){
            if(minuterie!=null){minuterie.Stop();minuterie.Tick-=Actualiser;minuterie=null;}
            if(fenetre!=null){fenetre.Content=null;fenetre.Close();fenetre=null;}
            if(carte!=null){carte.Vider();carte=null;}
            Array.Clear(octets,0,octets.Length);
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

    sealed class Carte1153 : FrameworkElement {
        internal const int Largeur=216,Hauteur=188,CarteL=308,CarteH=426;
        internal bool Reduit;
        static readonly Point Pivot=new Point(154,174);
        const double Rayon=113;
        static readonly Brush panneau=Teinte(0xf2141026),menthe=Teinte(0xff78efdb),rose=Teinte(0xffff91b7);
        static readonly Pen ancrage=new Pen(Teinte(0xaa9aa6c8),1);
        static readonly Point Centre=new Point(108,110);
        static SolidColorBrush Teinte(uint couleur){
            var b=new SolidColorBrush(Color.FromArgb((byte)(couleur>>24),(byte)(couleur>>16),(byte)(couleur>>8),(byte)couleur));b.Freeze();return b;
        }
        static readonly Brush fond=Teinte(0xce121528),encre=Teinte(0xff080b16),blanc=Teinte(0xfffafbff),
            pale=Teinte(0xddaab8d2),bulle=Teinte(0xf5121525);
        static readonly Brush[] couleurs={Teinte(0xffff729e),Teinte(0xff54f4e3),Teinte(0xffffc663),Teinte(0xffc7a6ff)};
        static readonly Pen trait=new Pen(Teinte(0x426e86ae),1),bord=new Pen(Teinte(0xb78da1c8),1),
            fin=new Pen(encre,1.3),anneau=new Pen(blanc,1.5);
        static readonly Geometry fleche=Geometry.Parse("M 0,-7 L 6,5.7 L 0,3.2 L -6,5.7 Z");
        static readonly Typeface police=new Typeface(new FontFamily("Segoe UI"),FontStyles.Normal,FontWeights.SemiBold,FontStretches.Normal);
        static readonly UTF8Encoding utf=new UTF8Encoding(false,true);
        readonly Point[] pos=new Point[4];
        readonly double[] angle=new double[4],metres=new double[4];
        readonly string[] noms=new string[4];
        readonly byte[] anciens=new byte[328];
        readonly Point[] ancre=new Point[4];
        readonly Vector[] entrees=new Vector[4];
        int masque,survol=-1,anciensSignaux,dernierTop;
        bool grande,anglais,vue,transition;
        internal int Impacts {get; private set;}
        double cap,portee;
        internal void Vider() {
            if(!vue)return;
            Impacts=0;masque=anciensSignaux=0;survol=-1;vue=transition=false;portee=0;
            Array.Clear(anciens,0,anciens.Length);
            Array.Clear(noms,0,4);Array.Clear(metres,0,4);
            Array.Clear(ancre,0,4);Array.Clear(pos,0,4);Array.Clear(entrees,0,4);
            Array.Clear(angle,0,4);cap=0;
            OublierTextes();InvalidateVisual();
        }
        public Carte1153(){Width=Largeur;Height=Hauteur;}
        static bool Valide(double f){return !double.IsNaN(f) && Math.Abs(f)<=200000;}
        static string Pseudo(byte[] b,int i,int p){
            int fin=i;
            while(fin<i+64 && b[fin]!=0)fin++;
            if(fin>i && fin<i+64)try{
                string s=utf.GetString(b,i,fin-i).Trim();
                if(s.Length!=0 && s.Length<=40){
                    foreach(char c in s)if(char.IsControl(c) || char.GetUnicodeCategory(c)==UnicodeCategory.Format)return "J"+(p+1);
                    return s;
                }
            }catch(DecoderFallbackException){}
            return "J"+(p+1);
        }
        // Le noyau a déjà interpolé les positions. Ce raccord très court
        // atténue les écarts de cadence du HUD, sans inventer des positions.
        static double Tour(double source,double cible,double fraction) {
            double ecart=Math.IEEERemainder(cible-source,360);
            return Math.IEEERemainder(Math.Abs(ecart)<.1?cible:source+ecart*fraction,360);
        }
        static bool Meme(byte[] a,byte[] b,int debut,int fin) {
            for(int i=debut;i<fin;i++)if(a[i]!=b[i])return false;
            return true;
        }
        static double Echelle(double distance,double avant) {
            if(avant>=10 && distance<=avant && (avant==10 || distance>avant*.37))return avant;
            double portee=10;
            while(portee<distance*1.08)portee*=2;
            return portee;
        }
        internal bool Lire(byte[] b,int maintenant) {
            if(b==null || b.Length!=328 || (BitConverter.ToInt32(b,0)&1)!=0 || BitConverter.ToInt32(b,4)!=1153) {
                Vider();return false;
            }
            int local=BitConverter.ToInt32(b,12),flags=BitConverter.ToInt32(b,16);
            uint retard=unchecked((uint)(maintenant-BitConverter.ToInt32(b,8)));
            double a=BitConverter.ToSingle(b,20);
            if(local<0 || local>=4 || retard>900u || !Valide(a)){Vider();return false;}
            int presents=flags&15&~(1<<local),perimes=0;
            bool maximiser=(flags&16)!=0 && !Reduit,en=(flags&32)!=0;
            double loin=0;
            for(int i=0;i<4;i++)if((presents&(1<<i))!=0) {
                int o=24+76*i;
                double x=BitConverter.ToSingle(b,o),y=BitConverter.ToSingle(b,o+4),orientation=BitConverter.ToSingle(b,o+8);
                long age=retard+64*((flags>>(14+4*i))&15);
                if(age>1000 || !Valide(x) || !Valide(y) || !Valide(orientation)){presents&=~(1<<i);continue;}
                if(age>=384)perimes|=1<<i;
                entrees[i]=new Vector(x,-y);
                metres[i]=entrees[i].Length;
                loin=Math.Max(loin,metres[i]);
            }
            if(presents==0){Vider();return false;}
            uint dt=unchecked((uint)(maintenant-dernierTop));
            bool reset=!vue || dt>180u || local!=BitConverter.ToInt32(anciens,12) || grande!=maximiser;
            dernierTop=maintenant;
            int impacts=retard<320u ? ((flags>>30)&3) : 0;
            if(!reset && !transition && impacts==Impacts && presents==masque && perimes==anciensSignaux && anglais==en && Meme(b,anciens,20,328))return true;
            if(reset || anglais!=en){survol=-1;OublierTextes();}
            if(grande!=maximiser){
                grande=maximiser;
                Width=grande?CarteL:Largeur;Height=grande?CarteH:Hauteur;
            }
            Impacts=impacts;anglais=en;vue=true;transition=false;
            double alpha=reset || dt==0 ? 1:1-Math.Exp(-dt/21d);
            cap=Tour(cap,-a,alpha);
            if(Math.Abs(Math.IEEERemainder(cap+a,360))>.10)transition=true;
            int ancien=reset?0:masque;
            masque=0;anciensSignaux=perimes;
            portee=grande?Echelle(loin,reset?0:portee):0;
            for(int i=0;i<4;i++) {
                int bit=1<<i,o=24+76*i;
                if((presents&bit)==0){
                    if(noms[i]!=null){noms[i]=null;OublierTextes();}
                    pos[i]=ancre[i]=new Point();entrees[i]=new Vector();metres[i]=angle[i]=0;continue;
                }
                bool meme=(ancien&bit)!=0 && Meme(b,anciens,o+12,o+76);
                if(!meme){
                    noms[i]=Pseudo(b,o+12,i);
                    if(survol==i)survol=-1;
                    OublierTextes();
                }
                double orientation=-BitConverter.ToSingle(b,o+8);
                angle[i]=Tour(angle[i],orientation,meme?alpha:1);
                if(Math.Abs(Math.IEEERemainder(angle[i]-orientation,360))>.10)transition=true;
                double d=metres[i];
                double phase=d<1.6?i*Math.PI/2:Math.Atan2(entrees[i].Y,entrees[i].X);
                // En vue compacte, comprimer sans figer tous les joueurs proches
                // sur le même anneau ni toutes les voitures lointaines sur le bord.
                double rayon=grande?Rayon*d/portee:22.5+38*d/(58+d);
                var centre=grande?Pivot:Centre;
                ancre[i]=grande?Pivot+entrees[i]*(Rayon/portee):Centre;
                Point cible;
                if(grande){
                    // Les ancrages restent métriques. Les pictogrammes trop proches
                    // sont reliés au point réel et demeurent tous accessibles.
                    cible=ancre[i];
                    if(!Libre(cible,centre)){
                        double meilleur=double.MaxValue;
                        for(int k=0;k<16;k++){
                            double rad=phase+k*Math.PI/8;
                            var p=ancre[i]+new Vector(25*Math.Cos(rad),25*Math.Sin(rad));
                            if((p-centre).LengthSquared>122*122 || !Libre(p,centre))continue;
                            double cout=(meme?(p-pos[i]).LengthSquared:0)+1-Math.Cos(rad-phase);
                            if(cout<meilleur){cible=p;meilleur=cout;}
                        }
                        if(meilleur==double.MaxValue)cible=Ecarter(centre,Math.Max(25,rayon),phase);
                    }
                } else cible=Ecarter(centre,rayon,phase);
                if(meme && alpha<1 && (cible-pos[i]).LengthSquared>.04) {
                    var p=pos[i]+(cible-pos[i])*alpha;
                    if(Libre(p,centre)){
                        cible=p;transition=true;
                    }
                }
                pos[i]=cible;masque|=bit;
            }
            Buffer.BlockCopy(b,0,anciens,0,b.Length);
            if(survol>=0 && (masque&(1<<survol))==0)survol=-1;
            InvalidateVisual();
            return true;
        }
        bool Libre(Point p,Point centre) {
            if((p-centre).LengthSquared<22*22)return false;
            for(int j=0;j<4;j++)if((masque&(1<<j))!=0 && (pos[j]-p).LengthSquared<22*22)return false;
            return true;
        }
        Point Ecarter(Point centre,double rayon,double phase) {
            for(int k=0;k<16;k++){
                double rad=phase+Math.PI/8*((k%2==0?1:-1)*((k+1)/2));
                var p=centre+new Vector(Math.Cos(rad)*rayon,Math.Sin(rad)*rayon);
                if(Libre(p,centre))return p;
            }
            return centre+new Vector(0,rayon);
        }
        internal string Pointer(double x,double y){
            int choisi=-1;double min=14*14;
            int rang=0;
            for(int i=0;i<4;i++)if((masque&(1<<i))!=0){
                double d=(pos[i]-new Point(x,y)).LengthSquared;
                if(d<min){choisi=i;min=d;}
                if(grande && x>=10 && x<CarteL-10 && y>=325+rang*31 && y<356+rang*31)choisi=i;
                ++rang;
            }
            if(survol!=choisi){survol=choisi;InvalidateVisual();}
            return choisi>=0?noms[choisi]:"";
        }
        // Cases fixes, jamais de dictionnaire croissant avec les distances,
        // les noms ou les mouvements. Libérées au départ d'un joueur.
        readonly FormattedText[] textes=new FormattedText[24];
        readonly string[] contenus=new string[24];
        readonly Brush[] encres=new Brush[24];
        double densite;
        void OublierTextes(){
            Array.Clear(textes,0,textes.Length);
            Array.Clear(contenus,0,contenus.Length);
            Array.Clear(encres,0,encres.Length);
        }
        FormattedText Texte(int caseTexte,string s,Brush teinte,double taille,double limite=0){
            if(textes[caseTexte]!=null && contenus[caseTexte]==s && encres[caseTexte]==teinte)return textes[caseTexte];
            var t=new FormattedText(s,CultureInfo.CurrentUICulture,FlowDirection.LeftToRight,police,taille,teinte,densite);
            if(limite>0){t.MaxTextWidth=limite;t.MaxLineCount=1;t.Trimming=TextTrimming.CharacterEllipsis;}
            contenus[caseTexte]=s;encres[caseTexte]=teinte;
            return textes[caseTexte]=t;
        }
        static void Pion(DrawingContext dc,Point p,double rotation,Brush couleur,bool vise){
            dc.DrawEllipse(encre,vise?anneau:fin,p,10.5,10.5);
            dc.PushTransform(new TranslateTransform(p.X,p.Y));
            dc.PushTransform(new RotateTransform(rotation));
            dc.DrawGeometry(couleur,null,fleche);
            dc.Pop();dc.Pop();
        }
        static string Distance(double m){return m>=1000?(m/1000).ToString("0.#")+" km":Math.Round(m)+" m";}
        // Les coups remplacent le titre de la grande carte pour laisser le nord visible.
        FormattedText TexteImpact() {
            string message=Impacts==3 ? (anglais?"TRADED HITS":"ÉCHANGE DE COUPS") :
                Impacts==1 ? (anglais?"HIT LANDED":"COUP PORTÉ") : (anglais?"HIT TAKEN":"COUP REÇU");
            var couleurImpact=Impacts==1?menthe:rose;
            return Texte(22,message,couleurImpact,12);
        }
        void FondCarte(DrawingContext dc) {
            dc.DrawRoundedRectangle(panneau,bord,new Rect(1,1,CarteL-2,CarteH-2),18,18);
            dc.DrawRoundedRectangle(rose,null,new Rect(16,18,4,13),2,2);
            if(Impacts==0)dc.DrawText(Texte(0,anglais?"GROUP":"GROUPE",blanc,14),new Point(29,14));
            else dc.DrawText(TexteImpact(),new Point(29,16));
            var echelle=Texte(1,(anglais?"RADIUS   ":"RAYON   ")+Distance(portee),menthe,12);
            dc.DrawText(echelle,new Point(CarteL-17-echelle.Width,16));
            dc.DrawLine(trait,new Point(15,43),new Point(CarteL-15,43));
            dc.DrawEllipse(fond,bord,Pivot,Rayon,Rayon);
            dc.DrawEllipse(null,trait,Pivot,Rayon/2,Rayon/2);
            dc.DrawEllipse(null,trait,Pivot,Rayon/4,Rayon/4);
            dc.DrawLine(trait,new Point(41,174),new Point(267,174));
            dc.DrawLine(trait,new Point(154,61),new Point(154,287));
            dc.DrawText(Texte(2,"N",rose,11),new Point(150,44));
            dc.DrawText(Texte(3,"S",pale,11),new Point(151,290));
            dc.DrawText(Texte(4,anglais?"W":"O",pale,11),new Point(20,166));
            dc.DrawText(Texte(5,"E",pale,11),new Point(278,166));
            dc.DrawLine(trait,new Point(15,316),new Point(CarteL-15,316));
            int rang=0;
            for(int i=0;i<4;i++)if((masque&(1<<i))!=0) {
                bool attend=(anciensSignaux&(1<<i))!=0;
                var couleur=attend?pale:couleurs[i];
                if((pos[i]-ancre[i]).LengthSquared>100){
                    dc.DrawLine(ancrage,ancre[i],pos[i]);dc.DrawEllipse(couleur,null,ancre[i],2.7,2.7);
                }
                int y=325+31*rang++;
                if(survol==i)dc.DrawRoundedRectangle(encre,null,new Rect(10,y,CarteL-20,31),9,9);
                dc.DrawEllipse(couleur,null,new Point(23,y+15),4,4);
                dc.DrawText(Texte(6+i,noms[i],attend?pale:blanc,13,157),new Point(37,y+5));
                var dist=Texte(10+i,attend?(anglais?"Waiting":"En attente"):Distance(metres[i]),couleur,13);
                dc.DrawText(dist,new Point(CarteL-20-dist.Width,y+5));
            }
        }
        protected override void OnRender(DrawingContext dc){
            if(masque==0)return;
            double dpi=VisualTreeHelper.GetDpi(this).PixelsPerDip;
            if(densite!=dpi){densite=dpi;OublierTextes();}
            if(grande)FondCarte(dc);
            else {
                dc.DrawEllipse(fond,bord,Centre,74,74);
                dc.DrawEllipse(null,trait,Centre,48,48);
                dc.DrawEllipse(null,trait,Centre,24,24);
                dc.DrawLine(trait,new Point(45,110),new Point(171,110));
                dc.DrawLine(trait,new Point(108,54),new Point(108,173));
                dc.DrawText(Texte(2,"N",pale,10),new Point(104,36));
            }
            Pion(dc,grande?Pivot:Centre,cap,blanc,false);
            for(int i=0;i<4;i++)if((masque&(1<<i))!=0)
                Pion(dc,pos[i],angle[i],(anciensSignaux&(1<<i))!=0?pale:couleurs[i],i==survol);
            // Le retour visuel ne transmet ni joueur ciblé ni données de santé.
            if(Impacts!=0 && !grande && survol<0){
                var titre=TexteImpact();
                double x=Centre.X-titre.Width/2, y=3;
                dc.DrawRoundedRectangle(bulle,null,new Rect(x-12,y,titre.Width+24,25),11,11);
                dc.DrawText(titre,new Point(x,y+4));
            }
            if(survol<0 || grande)return;
            bool attend=(anciensSignaux&(1<<survol))!=0;
            Brush couleur=attend?pale:couleurs[survol];
            var t=Texte(14+survol,noms[survol],blanc,13,113);
            var dist=Texte(18+survol,attend?(anglais?"Waiting":"En attente"):Distance(metres[survol]),couleur,12);
            double l=Math.Min(214,t.Width+dist.Width+33),x0=108-l/2;
            dc.DrawRoundedRectangle(bulle,new Pen(couleur,1),new Rect(x0,3,l,28),12,12);
            dc.DrawText(t,new Point(x0+11,8));
            dc.DrawText(dist,new Point(x0+l-11-dist.Width,8));
        }
    }
}
