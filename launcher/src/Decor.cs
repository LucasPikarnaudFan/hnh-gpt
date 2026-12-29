// SPDX-License-Identifier: GPL-3.0-or-later
// Le fond de la fenêtre : une nuit bleue et sa poussière d’étoiles, une fine ligne de lumière, et sur l’accueil le grand H de verre.
// Les images viennent du dossier images\ ; s’il en manque une, un dessin fait ici prend sa place. Ce qui bouge le fait très lentement,
// par Ambiance, et reste petit : Windows ne redessine que ce morceau, pas toute la fenêtre. Pendant une partie, il ne reste que la couleur
// du fond : plus une image en mémoire, plus rien à dessiner.
using System;
using System.Collections.Generic;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Shapes;

namespace Hnh
{
    sealed class Decor : Grid
    {
        // Une propriété qui va et vient : l’opacité d’un élément (« opacite ») ou son passage de gauche à droite (« passe »).
        internal sealed class Mouvement { public string Quoi; public FrameworkElement Cible; public double De, A, Secondes, Attente; }

        const double Ligne = 0.51;                  // où la ligne de lumière traverse le H, dans son image (elle y est déjà dessinée, courbée par le verre)
        const double EclatX = 0.515;                // et où elle y éclate
        readonly Image fond = new Image { Stretch = Stretch.UniformToFill, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
        readonly Rectangle halo = new Rectangle { HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top, Opacity = 0.82, Visibility = Visibility.Collapsed };
        readonly Grid lumiere = new Grid { VerticalAlignment = VerticalAlignment.Top, Height = 190, Visibility = Visibility.Collapsed };
        readonly Grid eclat = new Grid { Opacity = 0.8 };
        readonly Rectangle passage = new Rectangle { Width = 420, Height = 3, HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Center };
        readonly Canvas proches = new Canvas { Opacity = 0.25 }, lointaines = new Canvas();
        readonly Ellipse[] vives = { Vive(1.9), Vive(1.5), Vive(1.7) };             // trois étoiles qui scintillent, chacune pour soi
        static readonly Point[] Vives = { new Point(0.165, 0.12), new Point(0.565, 0.045), new Point(0.35, 0.955) };   // là où le ciel est libre, à toutes les tailles
        readonly Grid grand = new Grid { HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top };
        readonly Image logo = new Image { Stretch = Stretch.Uniform };
        readonly Viewbox secours = new Viewbox { Visibility = Visibility.Collapsed };
        readonly Path ombre = new Path { Data = Icones.Lettre, Stretch = Stretch.Uniform, StrokeThickness = 1.6, HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top, Visibility = Visibility.Collapsed };
        readonly List<Mouvement> mouvements = new List<Mouvement>();
        double ecran = 1;                           // points d’écran par point de la fenêtre
        bool accueil, dort;
        int cote, large;                            // la taille à laquelle les images ont été lues

        internal IEnumerable<Mouvement> Mouvements { get { return mouvements; } }

        public Decor()
        {
            IsHitTestVisible = false;
            ClipToBounds = true;
            Background = Ui.B("Fond");
            fond.SetValue(RenderOptions.BitmapScalingModeProperty, BitmapScalingMode.HighQuality);
            logo.SetValue(RenderOptions.BitmapScalingModeProperty, BitmapScalingMode.HighQuality);
            Children.Add(fond);
            // Une lueur bleue derrière le H, large et douce.
            halo.Fill = Rond(Color.FromArgb(205, 0, 104, 255), Color.FromArgb(158, 0, 92, 240), 0.34, Color.FromArgb(72, 0, 70, 205), 0.68, Color.FromArgb(0, 0, 40, 140));
            Children.Add(halo);
            Etoiles(lointaines, 20, 11, 0.5, 0.95);
            Etoiles(proches, 9, 29, 0.8, 1.3);
            Children.Add(lointaines);
            Children.Add(proches);
            foreach (Ellipse e in vives) Children.Add(e);
            // Sur les autres pages, il ne reste du H que son contour, très pâle, à droite, derrière le texte.
            ombre.Fill = Biais(Color.FromArgb(30, 120, 190, 255), Color.FromArgb(6, 90, 160, 255));
            ombre.Stroke = Biais(Color.FromArgb(84, 150, 210, 255), Color.FromArgb(22, 120, 180, 255));
            Children.Add(ombre);
            Lumiere();
            Children.Add(lumiere);
            grand.Children.Add(secours);
            grand.Children.Add(logo);
            // Là où la ligne traverse le verre, elle éclate : une étoile de lumière, très plate, dans un halo.
            eclat.Children.Add(new Ellipse { Fill = Rond(Color.FromArgb(120, 150, 225, 255), Color.FromArgb(58, 70, 170, 255), 0.36, Color.FromArgb(16, 40, 130, 255), 0.7, Color.FromArgb(0, 20, 90, 255)) });
            eclat.Children.Add(new Ellipse { Fill = Rond(Color.FromArgb(235, 255, 255, 255), Color.FromArgb(120, 170, 232, 255), 0.3, Color.FromArgb(28, 90, 190, 255), 0.7, Color.FromArgb(0, 60, 160, 255)) });
            eclat.Children.Add(new Ellipse { Fill = Rond(Color.FromArgb(250, 255, 255, 255), Color.FromArgb(150, 205, 242, 255), 0.35, Color.FromArgb(30, 120, 210, 255), 0.72, Color.FromArgb(0, 80, 180, 255)) });
            foreach (FrameworkElement x in eclat.Children) { x.HorizontalAlignment = HorizontalAlignment.Left; x.VerticalAlignment = VerticalAlignment.Top; }
            grand.Children.Add(eclat);
            passage.RenderTransform = new TranslateTransform();
            grand.Visibility = Visibility.Collapsed;
            Children.Add(grand);
            // (Le H, lui, ne bouge pas : la ligne le traverse au point près.)
            mouvements.Add(new Mouvement { Quoi = "opacite", Cible = eclat, De = 0.5, A = 1, Secondes = 5.5 });
            // (Ni la lueur ni le ciel entier : ils couvrent la fenêtre, et il faudrait tout redessiner à chaque image.)
            for (int i = 0; i < vives.Length; i++) mouvements.Add(new Mouvement { Quoi = "opacite", Cible = vives[i], De = 0.15, A = 0.95, Secondes = 3.9 + 1.3 * i });
            mouvements.Add(new Mouvement { Quoi = "passe", Cible = passage, De = -460, A = 2700, Secondes = 14, Attente = 5 });
            SizeChanged += (s, e) => Lire();
        }

        // La ligne : un trait vif et net, dans deux lueurs bleues qui s’éteignent vers le haut et vers le bas.
        void Lumiere()
        {
            lumiere.Children.Add(new Rectangle { Fill = Debout(Color.FromRgb(0, 96, 245), 0, 26, 120) });
            lumiere.Children.Add(new Rectangle { Height = 22, VerticalAlignment = VerticalAlignment.Center, Fill = Debout(Color.FromRgb(6, 140, 255), 0, 70, 225) });
            var trait = new LinearGradientBrush { StartPoint = new Point(0, 0.5), EndPoint = new Point(1, 0.5) };
            trait.GradientStops.Add(new GradientStop(Color.FromRgb(44, 158, 250), 0));
            trait.GradientStops.Add(new GradientStop(Color.FromRgb(140, 230, 255), 0.33));
            trait.GradientStops.Add(new GradientStop(Color.FromRgb(84, 200, 255), 0.6));
            trait.GradientStops.Add(new GradientStop(Color.FromRgb(36, 140, 235), 1));
            trait.Freeze();
            lumiere.Children.Add(new Rectangle { Height = 2, VerticalAlignment = VerticalAlignment.Center, Fill = trait });
            var eclair = new LinearGradientBrush { StartPoint = new Point(0, 0.5), EndPoint = new Point(1, 0.5) };
            eclair.GradientStops.Add(new GradientStop(Color.FromArgb(0, 215, 240, 255), 0));
            eclair.GradientStops.Add(new GradientStop(Color.FromArgb(235, 240, 250, 255), 0.5));
            eclair.GradientStops.Add(new GradientStop(Color.FromArgb(0, 215, 240, 255), 1));
            eclair.Freeze();
            passage.Fill = eclair;
            lumiere.Children.Add(passage);
        }

        // Transparent en haut et en bas, plein au milieu.
        static Brush Debout(Color c, byte bords, byte entre, byte milieu)
        {
            var b = new LinearGradientBrush { StartPoint = new Point(0.5, 0), EndPoint = new Point(0.5, 1) };
            b.GradientStops.Add(new GradientStop(Color.FromArgb(bords, c.R, c.G, c.B), 0));
            b.GradientStops.Add(new GradientStop(Color.FromArgb(entre, c.R, c.G, c.B), 0.3));
            b.GradientStops.Add(new GradientStop(Color.FromArgb(milieu, c.R, c.G, c.B), 0.5));
            b.GradientStops.Add(new GradientStop(Color.FromArgb(entre, c.R, c.G, c.B), 0.7));
            b.GradientStops.Add(new GradientStop(Color.FromArgb(bords, c.R, c.G, c.B), 1));
            b.Freeze();
            return b;
        }

        static Brush Biais(Color a, Color b)
        {
            var g = new LinearGradientBrush(a, b, new Point(0, 0), new Point(0.8, 1));
            g.Freeze();
            return g;
        }

        // Plein au centre, transparent au bord.
        static Brush Rond(Color centre, Color deux, double ou2, Color trois, double ou3, Color bord)
        {
            var b = new RadialGradientBrush();
            b.GradientStops.Add(new GradientStop(centre, 0));
            b.GradientStops.Add(new GradientStop(deux, ou2));
            b.GradientStops.Add(new GradientStop(trois, ou3));
            b.GradientStops.Add(new GradientStop(bord, 1));
            b.Freeze();
            return b;
        }

        static Ellipse Vive(double taille)
        {
            var c = new SolidColorBrush(Color.FromRgb(214, 234, 255));
            c.Freeze();
            return new Ellipse { Width = taille, Height = taille, Fill = c, HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top, Visibility = Visibility.Collapsed };
        }

        // Des points clairs, toujours aux mêmes endroits.
        static void Etoiles(Canvas ou, int combien, int graine, double petit, double gros)
        {
            var h = new Random(graine);
            var g = new GeometryGroup();
            for (int i = 0; i < combien; i++)
            {
                double r = petit + h.NextDouble() * (gros - petit);
                g.Children.Add(new EllipseGeometry(new Point(h.NextDouble() * 2560, h.NextDouble() * 1440), r / 2, r / 2));
            }
            g.Freeze();
            var c = new SolidColorBrush(Color.FromArgb(200, 190, 220, 255));
            c.Freeze();
            ou.Children.Add(new Path { Data = g, Fill = c });
        }

        // ---------- Le grand H ----------

        // Où il se tient, en points de la fenêtre. (Donné par le cadre, qui connaît la place de la carte.)
        internal void Place(Rect r, Size vue, bool montrer)
        {
            grand.Margin = new Thickness(r.X, r.Y, 0, 0);
            double cote = Math.Min(vue.Width * 0.5, vue.Height * 0.8);
            ombre.Margin = new Thickness(vue.Width - cote * 0.76, vue.Height - cote * 0.8, 0, 0);
            ombre.Width = ombre.Height = cote;
            grand.Width = r.Width;
            grand.Height = r.Height;
            lumiere.Margin = new Thickness(0, r.Y + r.Height * Ligne - lumiere.Height / 2, 0, 0);
            double l = r.Width * 2.05, h = r.Height * 1.22;
            halo.Margin = new Thickness(r.X + r.Width * 0.5 - l / 2, r.Y + r.Height * Ligne - h / 2, 0, 0);
            halo.Width = l;
            halo.Height = h;
            for (int i = 0; i < vives.Length; i++) vives[i].Margin = new Thickness(Math.Round(vue.Width * Vives[i].X), Math.Round(vue.Height * Vives[i].Y), 0, 0);
            Centrer(eclat.Children[0], r, 0.46, 0.3);
            Centrer(eclat.Children[1], r, 0.44, 0.013);
            Centrer(eclat.Children[2], r, 0.17, 0.085);
            accueil = montrer;
            Montrer();
            Lire();
        }

        internal FrameworkElement Grand { get { return grand; } }
        static void Centrer(UIElement quoi, Rect r, double l, double h)
        {
            var e = (FrameworkElement)quoi;
            e.Width = r.Width * l;
            e.Height = r.Width * h;
            e.Margin = new Thickness(r.Width * EclatX - e.Width / 2, r.Height * Ligne - e.Height / 2, 0, 0);
        }

        // Les images sont lues à peu près à la taille où elles se voient : nettes, sans prendre plus de mémoire qu’il n’en faut.
        static int Palier(double voulu, int max)
        {
            foreach (int p in new[] { 560, 800, 1120, 1600, 2560 }) if (p >= voulu && p <= max) return p;
            return max;
        }

        void Lire()
        {
            if (dort || ActualWidth < 1) return;
            int l = Palier(Math.Max(ActualWidth, ActualHeight * 1.6) * ecran, 2560);
            if (l > large)
            {
                large = l;
                BitmapSource b = Images.Lire("fond.jpg", l);
                fond.Source = b ?? (ImageSource)FondDeSecours();
            }
            if (!accueil || double.IsNaN(grand.Width)) return;
            int c = Palier(grand.Width * ecran, 1600);
            if (c <= cote) return;
            cote = c;
            logo.Source = (c <= 800 ? Images.Lire("logo-h-moitie.png") : null) ?? Images.Lire("logo-h.png", c);
            if (logo.Source == null && secours.Child == null) secours.Child = DessinDeSecours();
            secours.Visibility = logo.Source == null ? Visibility.Visible : Visibility.Collapsed;
        }

        static DrawingImage FondDeSecours()
        {
            var d = new DrawingGroup();
            var nuit = new RadialGradientBrush { Center = new Point(0.4, 0.55), GradientOrigin = new Point(0.4, 0.55), RadiusX = 0.62, RadiusY = 0.72 };
            nuit.GradientStops.Add(new GradientStop(Color.FromRgb(10, 52, 128), 0));
            nuit.GradientStops.Add(new GradientStop(Color.FromRgb(8, 32, 84), 0.42));
            nuit.GradientStops.Add(new GradientStop(Color.FromRgb(5, 11, 25), 1));
            d.Children.Add(new GeometryDrawing(nuit, null, new RectangleGeometry(new Rect(0, 0, 1600, 1000))));
            var i = new DrawingImage(d);
            i.Freeze();
            return i;
        }

        // Le H tracé, si son image manque.
        static UIElement DessinDeSecours()
        {
            var forme = Geometry.Parse("M250,90 H410 L352,420 H620 L678,90 H838 L700,910 H540 L598,560 H330 L272,910 H112 Z");
            var verre = new LinearGradientBrush { StartPoint = new Point(0.1, 0), EndPoint = new Point(0.7, 1) };
            verre.GradientStops.Add(new GradientStop(Color.FromRgb(214, 236, 255), 0));
            verre.GradientStops.Add(new GradientStop(Color.FromRgb(24, 96, 240), 0.3));
            verre.GradientStops.Add(new GradientStop(Color.FromRgb(8, 40, 150), 0.62));
            verre.GradientStops.Add(new GradientStop(Color.FromRgb(120, 200, 255), 1));
            return new Canvas
            {
                Width = 950, Height = 1000,
                Children = { new Path { Data = forme, Fill = verre, Stroke = new SolidColorBrush(Color.FromRgb(168, 226, 255)), StrokeThickness = 10, StrokeLineJoin = PenLineJoin.Round } }
            };
        }

        // ---------- La finesse de l’écran, l’arrêt, le sommeil ----------

        internal void Echelle(double points)
        {
            ecran = points <= 0 ? 1 : points;
            Lire();
        }

        void Montrer()
        {
            Func<bool, Visibility> si = oui => oui && !dort ? Visibility.Visible : Visibility.Collapsed;
            fond.Visibility = lointaines.Visibility = si(true);
            grand.Visibility = lumiere.Visibility = halo.Visibility = proches.Visibility = si(accueil);
            foreach (Ellipse e in vives) e.Visibility = grand.Visibility;
            ombre.Visibility = si(!accueil);
            // (Sous du texte, le ciel est plus calme.)
            fond.Opacity = accueil ? 1 : 0.76;      // assez sombre pour qu’une phrase posée dessus se lise partout
            lointaines.Opacity = accueil ? 1 : 0.5;
        }

        // Une partie tourne : plus une image, plus une étoile. À la fin, tout revient.
        internal void Dormir(bool oui)
        {
            if (dort == oui) return;
            dort = oui;
            Montrer();
            if (oui) { fond.Source = logo.Source = null; large = cote = 0; }
            else Lire();
        }

        internal bool Endormi { get { return dort; } }
    }
}
