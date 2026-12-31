// SPDX-License-Identifier: GPL-3.0-or-later
// La vraie fenêtre : sans bord Windows, coins arrondis, une barre du haut dessinée par la vue. Elle se déplace, s’agrandit d’un double-clic,
// se redimensionne et s’accroche aux bords de l’écran comme toutes les autres : c’est toujours Windows qui s’en charge.
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Shell;

namespace Hnh
{
    sealed class Fenetre : Window
    {
        public readonly VuePrincipale Vue = new VuePrincipale();
        readonly WindowChrome bord = new WindowChrome { CaptionHeight = VuePrincipale.HautBarre, ResizeBorderThickness = new Thickness(6), GlassFrameThickness = new Thickness(0, 0, 0, 1), CornerRadius = new CornerRadius(0), UseAeroCaptionButtons = false };
        bool fermetureAcceptee, enVeille;

        [DllImport("dwmapi.dll")]
        static extern int DwmSetWindowAttribute(IntPtr fenetre, int attribut, ref int valeur, int taille);
        [DllImport("user32.dll")]
        static extern IntPtr MonitorFromWindow(IntPtr fenetre, int quoi);
        [DllImport("user32.dll")]
        static extern bool GetMonitorInfo(IntPtr ecran, ref Ecran e);
        [DllImport("user32.dll")]
        static extern bool GetWindowRect(IntPtr fenetre, out Cadre r);
        [StructLayout(LayoutKind.Sequential)]
        struct Cadre { public int G, H, D, B; }
        [StructLayout(LayoutKind.Sequential)]
        struct Ecran { public int Taille; public Cadre Tout, Place; public int Drapeaux; }

        public Fenetre()
        {
            Title = Appli.Nom;
            Background = Ui.B("Fond");
            WindowStyle = WindowStyle.SingleBorderWindow;
            WindowChrome.SetWindowChrome(this, bord);
            Content = Vue;
            Vue.Fenetre = this;
            MinWidth = 900;
            MinHeight = 560;
            Rect zone = SystemParameters.WorkArea;
            Width = Math.Max(MinWidth, Math.Min(1280, zone.Width - 40));
            Height = Math.Max(MinHeight, Math.Min(800, zone.Height - 40));
            WindowStartupLocation = WindowStartupLocation.CenterScreen;
            try
            {
                using (var i = System.Drawing.Icon.ExtractAssociatedIcon(Chemins.Exe))
                    Icon = Imaging.CreateBitmapSourceFromHIcon(i.Handle, Int32Rect.Empty, System.Windows.Media.Imaging.BitmapSizeOptions.FromEmptyOptions());
            }
            catch { }
            Loaded += (s, e) => Vue.Agir(() => Vue.Demarrer());

            // Le décor ne bouge que si la fenêtre est devant : ni derrière une autre, ni réduite, ni cachée. Et il suit le réglage
            // « Effets d’animation » de Windows.
            Activated += (s, e) => { DireOuElleEst(); Vue.AuRetour(); };
            Deactivated += (s, e) => DireOuElleEst();
            StateChanged += (s, e) => { DireOuElleEst(); Ajuster(); };
            LocationChanged += (s, e) => { if (WindowState == WindowState.Maximized) Ajuster(); };
            SizeChanged += (s, e) => Ajuster();
            IsVisibleChanged += (s, e) => DireOuElleEst();
            SystemParameters.StaticPropertyChanged += (s, e) => { if (e.PropertyName == "ClientAreaAnimation") Vue.Ambiance.Evaluer(); };
        }

        void DireOuElleEst()
        {
            bool front = IsActive && IsVisible && WindowState != WindowState.Minimized;
            Vue.Focus43(front); Vue.Ambiance.Fenetre(front);
        }

        // Agrandie, une fenêtre de Windows déborde un peu de l’écran : ce qui dépasse est rendu à la vue en marge. Et la barre du haut, qui
        // se prend à la souris, grandit avec le reste.
        void Ajuster()
        {
            var m = new Thickness();
            IntPtr h = new WindowInteropHelper(this).Handle;
            if (WindowState == WindowState.Maximized && h != IntPtr.Zero)
            {
                var e = new Ecran { Taille = Marshal.SizeOf(typeof(Ecran)) };
                Cadre r;
                if (GetMonitorInfo(MonitorFromWindow(h, 2), ref e) && GetWindowRect(h, out r))
                {
                    double d = VisualTreeHelper.GetDpi(this).DpiScaleX;
                    m = new Thickness(Math.Max(0, e.Place.G - r.G) / d, Math.Max(0, e.Place.H - r.H) / d, Math.Max(0, r.D - e.Place.D) / d, Math.Max(0, r.B - e.Place.B) / d);
                }
            }
            if (Vue.Margin != m) Vue.Margin = m;
            double haut = VuePrincipale.HautBarre * Vue.Grossissement + m.Top;
            if (Math.Abs(bord.CaptionHeight - haut) > 0.5) bord.CaptionHeight = haut;
            Vue.AgrandieOuNon(WindowState == WindowState.Maximized);
        }

        protected override void OnSourceInitialized(EventArgs e)
        {
            base.OnSourceInitialized(e);
            try { Vue.Decor.Echelle(VisualTreeHelper.GetDpi(this).DpiScaleX); } catch { }
            try
            {
                IntPtr h = new WindowInteropHelper(this).Handle;
                int oui = 1, rond = 2, fond = 0x00190B05, texte = 0x00FFF7F3, filet = 0x005C3A22;     // 0x00BBGGRR
                DwmSetWindowAttribute(h, 20, ref oui, 4);                 // Windows la sait sombre
                DwmSetWindowAttribute(h, 33, ref rond, 4);                // les coins arrondis de Windows 11
                DwmSetWindowAttribute(h, 35, ref fond, 4);
                DwmSetWindowAttribute(h, 36, ref texte, 4);
                DwmSetWindowAttribute(h, 34, ref filet, 4);               // le filet autour
            }
            catch { }
            // (Après celui de WindowChrome : celui-ci passe donc avant lui.)
            HwndSource.FromHwnd(new WindowInteropHelper(this).Handle).AddHook(Messages);
        }

        // Le bouton « agrandir » est à nous, mais Windows doit le reconnaître : c’est lui qui montre alors ses dispositions de fenêtres.
        const int Agrandir = 9;
        IntPtr Messages(IntPtr h, int message, IntPtr w, IntPtr l, ref bool fait)
        {
            switch (message)
            {
                case 0x84:                                      // où est la souris ?
                    if (!Vue.SurAgrandir(new Point((short)(l.ToInt64() & 0xFFFF), (short)((l.ToInt64() >> 16) & 0xFFFF)))) { Vue.SurvolAgrandir(false); return IntPtr.Zero; }
                    fait = true;
                    return new IntPtr(Agrandir);
                case 0xA0:                                      // elle passe sur le bord ou sur ce bouton
                    Vue.SurvolAgrandir(w.ToInt64() == Agrandir);
                    return IntPtr.Zero;
                case 0x2A2:                                     // elle est partie
                    Vue.SurvolAgrandir(false);
                    return IntPtr.Zero;
                case 0xA1:                                      // enfoncé : sans le vieux dessin de Windows
                    fait = w.ToInt64() == Agrandir;
                    return IntPtr.Zero;
                case 0xA2:                                      // relâché
                    if (w.ToInt64() != Agrandir) return IntPtr.Zero;
                    fait = true;
                    Basculer();
                    return IntPtr.Zero;
            }
            return IntPtr.Zero;
        }

        internal void Basculer()
        {
            if (WindowState == WindowState.Maximized) SystemCommands.RestoreWindow(this); else SystemCommands.MaximizeWindow(this);
        }

        // Pendant une partie, la fenêtre se dessine sans la carte graphique : elle ne lui prend rien.
        internal void Veiller(bool oui)
        {
            if (enVeille == oui) return;
            var s = PresentationSource.FromVisual(this) as HwndSource;
            if (s == null || s.CompositionTarget == null) return;
            enVeille = oui;
            try { s.CompositionTarget.RenderMode = oui ? RenderMode.SoftwareOnly : RenderMode.Default; } catch (InvalidOperationException) { }
        }

        protected override void OnDpiChanged(DpiScale ancien, DpiScale nouveau)
        {
            base.OnDpiChanged(ancien, nouveau);
            Vue.Decor.Echelle(nouveau.DpiScaleX);
        }

        // Fermer pendant une copie : on demande, et les fichiers en cours restent reprenables.
        protected override void OnClosing(CancelEventArgs e)
        {
            base.OnClosing(e);
            // (Un autre PC qui copie depuis celui-ci par le partage : on demande aussi.)
            bool envoi = Vue.E.Partage != null && Vue.E.Partage.EnvoieQuelqueChose;
            if (fermetureAcceptee || (!Vue.E.Occupe && !Vue.E.JeuLance && !envoi)) return;
            e.Cancel = true;
            if (Vue.QuestionOuverte) return;
            Vue.Agir(async () =>
            {
                string texte = Vue.E.JeuLance && CodeSession.Fichier.Length > 0
                    ? Langue.L("Le jeu reste ouvert, mais tu ne verras plus les pseudos de tes amis et tu ne pourras plus les inviter.", "The game stays open, but you will no longer see your friends’ names or be able to invite them.")
                    : Vue.E.JeuLance
                    ? Langue.L("Le jeu a été lancé par le launcher. Fermer le launcher ne ferme pas le jeu, mais le résumé de la partie ne sera pas affiché.", "The game was started by the launcher. Closing the launcher does not close the game, but you will not see the summary of your session.")
                    : Vue.E.CopieEnCours
                        ? Langue.L("Une copie est en cours. Si tu fermes, elle s’arrête proprement : les fichiers déjà copiés sont gardés, et celui en cours reprendra où il en était la prochaine fois.", "A copy is running. If you close, it stops cleanly: the files already copied are kept, and the current one picks up where it was next time.")
                        : Vue.E.Occupe
                            ? Langue.L("Une opération est en cours. Si tu fermes, elle s’arrête.", "Something is still running. If you close, it stops.")
                            : Langue.L("Un autre PC copie des fichiers depuis celui-ci. Si tu fermes, sa copie s’arrête ; elle reprendra où elle en était la prochaine fois.", "Another PC is copying files from this one. If you close, its copy stops; it picks up where it was next time.");
                if (!await Vue.Demander(Langue.L("Fermer le launcher ?", "Close the launcher?"), texte, Langue.L("Fermer quand même", "Close anyway"), Langue.L("Continuer", "Keep it open"), true)) return;
                if (Vue.E.Arret != null) Vue.E.Arret.Cancel();
                // (Le temps que la copie rende la main et vide son fichier partiel sur le disque.)
                for (int i = 0; i < 50 && Vue.E.Occupe && !Vue.E.JeuLance; i++) await Task.Delay(100);
                fermetureAcceptee = true;
                Close();
            });
        }
    }

    // La barre du haut : le petit H, le nom, la version, et les trois boutons de la fenêtre.
    sealed partial class VuePrincipale
    {
        Button agrandir, majAccueil;
        void ActualiserBoutonMaj(){
            if(majAccueil==null)return;
            majAccueil.Visibility=Page==1?Visibility.Collapsed:Visibility.Visible;
            majAccueil.IsEnabled=!VerrouVersion&&!demandeMaj&&!jeuVu&&!QuestionOuverte;
            majAccueil.Content=demandeMaj?L("Mise à jour en cours…","Updating…"):L("Mettre à jour","Update");
            majAccueil.ToolTip=L("Vérifier et réparer le launcher et ses composants","Check and repair the launcher and its components");
        }
        FrameworkElement BarreHaut()
        {
            var g = new Grid { Background = Brushes.Transparent, Height = HautBarre, VerticalAlignment = VerticalAlignment.Top };
            var nom = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(31, 14, 0, 0), HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Center };
            nom.Children.Add(PetitH(27));
            nomHaut = Ui.Grand("HNH GPT", 20.5);
            nomHaut.TextWrapping = TextWrapping.NoWrap;
            nomHaut.Margin = new Thickness(10, 0, 0, 0);
            nom.Children.Add(nomHaut);
            TextBlock version = Ui.Txt(Appli.VersionTexte, 14.5, "Doux");
            version.TextWrapping = TextWrapping.NoWrap;
            version.Margin = new Thickness(8, 3, 0, 0);
            version.VerticalAlignment = VerticalAlignment.Center;
            nom.Children.Add(version);
            majAccueil=BoutonMajDirecte();
            majAccueil.Margin=new Thickness(22,-4,0,0);
            majAccueil.Padding=new Thickness(15,4,15,4);
            majAccueil.MinHeight=32;
            majAccueil.Height=36;
            majAccueil.FontSize=14;
            WindowChrome.SetIsHitTestVisibleInChrome(majAccueil,true);
            nom.Children.Add(majAccueil);
            ActualiserBoutonMaj();
            g.Children.Add(nom);

            var boutons = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Right, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 2, 11, 0) };
            boutons.Children.Add(BoutonFenetre("fenetre-reduire", Icones.Reduire, L("Réduire", "Minimize"), () => { if (Fenetre != null) SystemCommands.MinimizeWindow(Fenetre); }));
            boutons.Children.Add(agrandir = BoutonFenetre("fenetre-agrandir", Icones.Agrandir, L("Agrandir", "Maximize"), () => { var f = Fenetre as Fenetre; if (f != null) f.Basculer(); }));
            boutons.Children.Add(BoutonFenetre("fenetre-fermer", Icones.Croix, L("Fermer", "Close"), () => { if (Fenetre != null) Fenetre.Close(); }));
            g.Children.Add(boutons);
            if (Fenetre != null) AgrandieOuNon(Fenetre.WindowState == WindowState.Maximized);
            // Le menu de la fenêtre, comme sur une barre de titre ordinaire.
            g.MouseRightButtonUp += (s, e) => { if (Fenetre != null) SystemCommands.ShowSystemMenu(Fenetre, Fenetre.PointToScreen(e.GetPosition(Fenetre))); };
            return g;
        }

        Button BoutonFenetre(string id, Geometry dessin, string nom, Action clic)
        {
            var b = new Button { Style = Ui.S("BoutonFenetre"), Content = Icones.Voir(dessin, 25, Ui.B("Texte"), 2.1), Margin = new Thickness(13, 0, 0, 0) };
            b.Click += (s, e) => clic();
            WindowChrome.SetIsHitTestVisibleInChrome(b, true);
            return b.Nomme(id, nom);
        }

        static FrameworkElement PetitH(double cote)
        {
            var b = new LinearGradientBrush(Colors.White, Color.FromRgb(158, 208, 255), new Point(0.2, 0), new Point(0.8, 1));
            b.Freeze();
            FrameworkElement h = Icones.Voir(Icones.Lettre, cote, b);
            h.VerticalAlignment = VerticalAlignment.Center;
            return h;
        }

        internal void AgrandieOuNon(bool oui)
        {
            if (agrandir == null || (agrandir.Uid == "1") == oui && agrandir.Uid.Length > 0) return;
            agrandir.Uid = oui ? "1" : "0";
            agrandir.Content = Icones.Voir(oui ? Icones.Restaurer : Icones.Agrandir, 25, Ui.B("Texte"), 2.1);
            agrandir.Nomme("fenetre-agrandir", oui ? L("Remettre à sa taille", "Restore") : L("Agrandir", "Maximize"));
            // (Windows montre sa propre aide, ses dispositions, sur ce bouton.)
            agrandir.ToolTip = null;
        }
        // Le point est donné en points de l’écran.
        internal bool SurAgrandir(Point ecran)
        {
            if (agrandir == null || !agrandir.IsVisible || voile.Visibility == Visibility.Visible) return false;
            try { return new Rect(0, 0, agrandir.ActualWidth, agrandir.ActualHeight).Contains(agrandir.PointFromScreen(ecran)); }
            catch (InvalidOperationException) { return false; }
        }
        internal void SurvolAgrandir(bool oui)
        {
            if (agrandir != null) agrandir.Tag = oui ? "dessus" : null;
        }
    }
}
