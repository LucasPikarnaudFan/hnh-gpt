// SPDX-License-Identifier: GPL-3.0-or-later
// Le cadre : le décor derrière tout, la barre du haut, la capsule d’icônes, la page (ou l’accueil), le message, l’avancement, et par-dessus
// les menus et les questions. Dessiné pour 1280 × 800 ; plus grande, la fenêtre grossit tout ensemble, jusqu’à 1,6 fois.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Documents;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Shapes;
using System.Windows.Threading;

namespace Hnh
{
    sealed partial class VuePrincipale
    {
        internal const double HautBarre = 56;
        readonly Grid socle = new Grid();                                       // tout ce qui grossit avec la fenêtre
        readonly ScaleTransform grossir = new ScaleTransform(1, 1);
        readonly Grid accueil = new Grid { Visibility = Visibility.Collapsed }; // la première page : elle remplit la fenêtre, sans défiler
        readonly Grid menu = new Grid { Visibility = Visibility.Collapsed, Background = Brushes.Transparent };
        FrameworkElement barre, pageAccueil;
        TextBlock nomHaut;

        internal double Grossissement { get { return grossir.ScaleX; } }

        public VuePrincipale()
        {
            Langue.Installer(); Langue.Lire();
            Resources = Ui.Theme;
            Background = Ui.B("Fond");
            TextElement.SetFontFamily(this, Ui.Police);
            TextElement.SetFontSize(this, 14);
            TextElement.SetForeground(this, Ui.B("Texte"));
            UseLayoutRounding = true;
            SnapsToDevicePixels = true;
            TextOptions.SetTextFormattingMode(this, TextFormattingMode.Ideal);
            LireAnimations();

            Children.Add(Decor);
            socle.LayoutTransform = grossir;
            socle.RowDefinitions.Add(new RowDefinition { Height = new GridLength(HautBarre) });
            socle.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });       // le message
            socle.RowDefinitions.Add(new RowDefinition());                                 // la page
            socle.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });       // l’avancement
            Children.Add(socle);

            // La page, puis l’accueil : l’un ou l’autre.
            Grid.SetRow(defilement, 2);
            contenu.Margin = new Thickness(0, 4, 0, 30);
            contenu.MaxWidth = 1040;
            defilement.Content = contenu;
            defilement.Padding = new Thickness(Ui.LargeurNav, 0, 24, 0);
            KeyboardNavigation.SetTabNavigation(defilement, KeyboardNavigationMode.Local);
            socle.Children.Add(defilement);
            Grid.SetRow(accueil, 2);
            socle.Children.Add(accueil);

            // Le message : au-dessus de la page ; sur l’accueil, en bas du grand H.
            var blocBandeau = new DockPanel { LastChildFill = true };
            fermerBandeau = new Button { Style = Ui.S("BoutonFenetre"), Content = Icones.Voir(Icones.Croix, 17, Ui.B("Texte"), 1.9), Width = 34, Height = 32, Margin = new Thickness(12, -4, -6, -4), VerticalAlignment = VerticalAlignment.Top };
            fermerBandeau.Click += (s, e) => bandeau.Visibility = Visibility.Collapsed;
            fermerBandeau.Nomme("bandeau-fermer", L("Fermer", "Close"));
            DockPanel.SetDock(fermerBandeau, Dock.Right);
            blocBandeau.Children.Add(fermerBandeau);
            DockPanel.SetDock(iconeBandeau, Dock.Left);
            blocBandeau.Children.Add(iconeBandeau);
            texteBandeau.VerticalAlignment = VerticalAlignment.Center;
            blocBandeau.Children.Add(texteBandeau);
            bandeau.Child = blocBandeau;
            bandeau.Padding = new Thickness(18, 12, 14, 12);
            bandeau.CornerRadius = new CornerRadius(20);
            socle.Children.Add(bandeau);

            // L’avancement d’une copie ou d’une lecture, en bas.
            activite.Background = Ui.B("Bande");
            activite.BorderBrush = Ui.B("Filet");
            activite.Padding = new Thickness(Ui.LargeurNav, 12, 36, 12);
            activiteArret = Ui.Bouton(L("Arrêter", "Stop"), () => Agir(() => DemanderArret()));
            activiteArret.Margin = new Thickness(18, 0, 0, 0);
            activiteArret.VerticalAlignment = VerticalAlignment.Center;
            var blocActivite = new DockPanel { LastChildFill = true };
            DockPanel.SetDock(activiteArret, Dock.Right);
            blocActivite.Children.Add(activiteArret);
            blocActivite.Children.Add(Ui.Pile(activiteTitre, activiteBarre, activiteDetail));
            activite.Child = blocActivite;
            Grid.SetRow(activite, 3);
            socle.Children.Add(activite);

            // La barre du haut et la colonne : Navigation.cs.
            socle.Children.Add(barre = BarreHaut());
            socle.Children.Add(volet = Colonne());

            // Par-dessus : le menu ouvert, puis les questions.
            Grid.SetRowSpan(menu, 4);
            menu.MouseLeftButtonDown += (s, e) => { if (ReferenceEquals(e.OriginalSource, menu)) FermerMenu(); };
            KeyboardNavigation.SetTabNavigation(menu, KeyboardNavigationMode.Cycle);
            socle.Children.Add(menu);
            Grid.SetRowSpan(voile, 4);
            voile.Background = Ui.B("Voile");
            KeyboardNavigation.SetTabNavigation(voile, KeyboardNavigationMode.Cycle);
            socle.Children.Add(voile);

            // Le reflet qui passe sur la barre d’avancement.
            var reflet = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 0), RelativeTransform = glisseReflet };
            reflet.GradientStops.Add(new GradientStop(Color.FromArgb(0, 255, 255, 255), 0.35));
            reflet.GradientStops.Add(new GradientStop(Color.FromArgb(165, 255, 255, 255), 0.5));
            reflet.GradientStops.Add(new GradientStop(Color.FromArgb(0, 255, 255, 255), 0.65));
            activiteBarre.Style = (Style)Ui.Theme[typeof(ProgressBar)];
            activiteBarre.ApplyTemplate();
            var placeReflet = activiteBarre.Template == null ? null : activiteBarre.Template.FindName("reflet", activiteBarre) as Border;
            if (placeReflet != null) { placeReflet.Background = reflet; placeReflet.Opacity = 0; }

            // Ce qui bouge, très lentement. Rien ne tourne tant que la fenêtre n’est pas devant, ni pendant que le jeu tourne.
            foreach (Decor.Mouvement m in Decor.Mouvements)
            {
                if (m.Quoi == "opacite") Ambiance.AllerRetour(m.Cible, UIElement.OpacityProperty, m.De, m.A, m.Secondes);
                else Ambiance.Passage(m.Cible.RenderTransform, TranslateTransform.XProperty, m.De, m.A, m.Secondes, m.Attente);
            }
            Ambiance.Passage(glisseReflet, TranslateTransform.XProperty, -0.65, 0.65, 1.5, 1.1);
            Ambiance.JeuLanceDIci = () => E.JeuLance;
            Ambiance.Change += () => { if (placeReflet != null) placeReflet.Opacity = Ambiance.EnMarche ? 1 : 0; };

            minuteur = new DispatcherTimer(DispatcherPriority.Background) { Interval = TimeSpan.FromMilliseconds(250) };
            minuteur.Tick += (s, e) => { MajActivite(); if (journalARafraichir && Page == PageJournalNo) { journalARafraichir = false; Rafraichir(); } };
            PreviewKeyDown += (s, e) =>
            {
                // (Une commande attend sa nouvelle touche.)
                if (captureCommande != null) { CaptureClavier(e); if (e.Handled) return; }
                if (menu.Visibility == Visibility.Visible && e.Key == Key.Escape) { e.Handled = true; FermerMenu(); return; }
                Keys43(e); if (e.Handled) return;
                if (voile.Visibility != Visibility.Visible || question == null) return;
                if (e.Key == Key.Escape) { e.Handled = true; Repondre(false); }
            };
            PreviewMouseDown += (s, e) => { if (captureCommande != null) CaptureSouris(e); };
            // Le nom de la carte graphique, la dernière partie, les commandes : lus à part, montrés dès qu’ils arrivent.
            Accueil.Change += () => { if (!DitAccueil) return; aRefaire = true; Refaire(); };
        }

        // Un menu ou une question est ouvert : la page ne se refait pas dessous. Elle le fait dès qu’il se ferme.
        bool aRefaire;
        void Refaire()
        {
            if (!aRefaire || question != null || menu.Visibility == Visibility.Visible) return;
            aRefaire = false;
            if (DitAccueil) Rafraichir();
        }
        // L’accueil, et « À savoir avant de jouer », qui dit les mêmes choses en entier.
        bool DitAccueil { get { return pageAccueil != null || Page == PageAvisNo; } }

        // La taille de la fenêtre décide de tout : l’échelle, les marges de la page, la place du grand H.
        protected override Size MeasureOverride(Size place)
        {
            if (!double.IsInfinity(place.Width) && !double.IsInfinity(place.Height) && place.Width > 0 && place.Height > 0)
            {
                double k = Math.Max(1, Math.Min(1.6, Math.Min(place.Width / 1280, place.Height / 800)));
                k = Math.Round(k * 40) / 40;
                if (Math.Abs(k - grossir.ScaleX) > 0.001) { grossir.ScaleX = k; grossir.ScaleY = k; }
                double l = place.Width / k, h = place.Height / k;
                double droite = Math.Max(24, Math.Min(Ui.LargeurNav - 12, l - Ui.LargeurNav - contenu.MaxWidth));
                if (Math.Abs(droite - defilement.Padding.Right) > 0.5) defilement.Padding = new Thickness(Ui.LargeurNav, 0, droite, 0);
                PlacerAccueil(l, h, k);
            }
            return base.MeasureOverride(place);
        }

        // La carte à droite, le grand H entre la capsule et elle.
        double largeurCarte = 508;
        void PlacerAccueil(double l, double h, double k)
        {
            double large = Math.Round(Math.Max(424, Math.Min(508, l * 0.397)));
            if (Math.Abs(large - largeurCarte) > 0.5)
            {
                largeurCarte = large;
                if (pageAccueil != null && carteAccueil != null) { carteAccueil.Width = large; carteAccueil.Oublier(); }
            }
            double gauche = 92, droite = l - largeurCarte - 30, libre = droite - gauche;
            // Le H remplit 91 % de son image : il lui reste un peu d’air du côté de la capsule comme du côté de la carte.
            double cote = Math.Min(h * 0.96, (libre - 54) / 0.914);
            double x = gauche + (libre - cote) / 2, y = (h - cote) / 2 + 8;
            Vitrer(l, h);
            Decor.Place(new Rect(x * k, y * k, cote * k, cote * k), new Size(l * k, h * k), pageAccueil != null);
            Thickness m = pageAccueil != null ? new Thickness(Ui.LargeurNav, 0, largeurCarte + 54, 22) : new Thickness(Ui.LargeurNav, 6, defilement.Padding.Right, 10);
            if (bandeau.Margin != m) bandeau.Margin = m;
        }

        // Derrière le verre de la carte : le morceau du fond qu’elle cache, flou. (Le fond remplit la fenêtre, centré, dans le rapport 1,6.)
        readonly ImageBrush fondCarte = new ImageBrush { Stretch = Stretch.Fill };
        void Vitrer(double l, double h)
        {
            if (fondCarte.ImageSource == null) fondCarte.ImageSource = Images.Floue("fond.jpg");
            double s = Math.Max(l / 1.6, h), haut = HautBarre + 8;
            var v = new Rect((l - largeurCarte - 30 - (l - 1.6 * s) / 2) / (1.6 * s), (haut - (h - s) / 2) / s, largeurCarte / (1.6 * s), Math.Max(0.1, (h - haut - 18) / s));
            if (fondCarte.Viewbox != v) fondCarte.Viewbox = v;
        }

        // Ce que la page demande au cadre : l’accueil remplit la fenêtre, les autres pages défilent.
        void Poser(FrameworkElement p)
        {
            bool seul = p != null && p == pageAccueil;
            if (!seul) pageAccueil = null;
            accueil.Children.Clear();
            if (seul) accueil.Children.Add(p);
            accueil.Visibility = seul ? Visibility.Visible : Visibility.Collapsed;
            defilement.Visibility = seul ? Visibility.Collapsed : Visibility.Visible;
            Grid.SetRow(bandeau, seul ? 2 : 1);
            // (Le menu ouvert et les questions, ajoutés après lui, passent devant le message.)
            bandeau.VerticalAlignment = seul ? VerticalAlignment.Bottom : VerticalAlignment.Top;
            // Une partie tourne : plus de décor, et la fenêtre se dessine sans la carte graphique.
            bool joue = E.JeuLance || jeuVu;
            Decor.Dormir(joue);
            // Sans attendre le prochain regard d’Ambiance (toutes les huit secondes).
            if (joue && !Ambiance.JeuEnCours) Ambiance.Jeu(true);
            else if (!joue && Ambiance.JeuEnCours) Ambiance.RegarderLeJeu();
            var f = Fenetre as Fenetre;
            if (f != null) f.Veiller(joue);
            InvalidateMeasure();
        }
        // Une partie tourne, lancée d’ici ou non : le décor s’éteint.
        bool jeuVu;

        // La partie de la fenêtre où la page se cherche (clavier).
        FrameworkElement Zone { get { return pageAccueil != null ? (FrameworkElement)accueil : contenu; } }

        // ---------- Un menu dans la fenêtre ----------

        UIElement avantMenu;
        void OuvrirMenu(FrameworkElement carte, UIElement retour)
        {
            avantMenu = retour;
            menu.Children.Clear();
            menu.Children.Add(carte);
            menu.Visibility = Visibility.Visible;
            Ambiance.Entree(carte, 0, 8, 150);
            Dispatcher.BeginInvoke(DispatcherPriority.Input, new Action(() => { if (menu.Visibility == Visibility.Visible) carte.MoveFocus(new TraversalRequest(FocusNavigationDirection.First)); }));
        }
        internal void FermerMenu()
        {
            if (menu.Visibility != Visibility.Visible) return;
            bool dedans = menu.IsKeyboardFocusWithin;
            menu.Visibility = Visibility.Collapsed;
            menu.Children.Clear();
            if (dedans && avantMenu != null) avantMenu.Focus();
            avantMenu = null;
            Refaire();
        }
    }
}
