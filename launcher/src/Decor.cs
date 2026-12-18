// HNH Launcher : le décor. Un coucher de soleil sur une côte, dessiné ici même avec des
// formes et des dégradés : aucune image n'est chargée, rien ne vient d'ailleurs.
//
// De bas en haut : la mer, une couche fixe (ciel, soleil, ville lointaine, reflets), puis
// ce qui bouge un peu (lumières de la ville, étoiles, brume, palmes). Seuls des
// déplacements, des rotations et des opacités sont animés, et par le scénario d'Ambiance :
// ce fichier ne lance rien lui-même, il donne la liste de ce qui peut bouger.
//
// Pendant que l'ambiance tourne, les couches sont gardées en images par la carte graphique
// (elle n'a alors qu'à les reposer, sans rien redessiner) ; dès qu'elle s'arrête, ces images
// sont rendues : le décor ne tient alors plus de mémoire de la carte graphique.
using System;
using System.Collections.Generic;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Shapes;

namespace Hnh
{
    sealed partial class Decor : Grid
    {
        public const double Horizon = 194;          // hauteur du ciel, en unités d'écran
        const double Large = 3400;                  // largeur dessinée de ce qui se répète (ville, étoiles)
        const double PartSoleil = 0.61;             // où se couche le soleil, dans la largeur du contenu

        // Une couche qui peut être gardée en image ; « Finesse » : 1 au point près, 0,5 pour ce qui est flou de nature.
        sealed class Couche
        {
            public UIElement Quoi;
            public BitmapCache Image;
            public double Finesse;
        }

        readonly List<Couche> gardes = new List<Couche>();
        readonly List<Mouvement> mouvements = new List<Mouvement>();
        bool enImages;

        // Une animation d'ambiance : l'élément, ce qui bouge, entre quelles valeurs, en combien de temps.
        public sealed class Mouvement
        {
            public UIElement Cible;
            public string Quoi;                     // "opacite", "angle", "x"
            public double De, A, Secondes;
        }

        public IList<Mouvement> Mouvements { get { return mouvements; } }

        // Le nombre de couches gardées en images en ce moment (0 quand l'ambiance est arrêtée).
        public int CouchesEnImages
        {
            get
            {
                int n = 0;
                foreach (Couche g in gardes) if (g.Quoi.CacheMode != null) n++;
                return n;
            }
        }

        public int Couches { get { return gardes.Count; } }

        static Color C(string hex) { return (Color)ColorConverter.ConvertFromString(hex); }

        static SolidColorBrush Uni(string hex)
        {
            var b = new SolidColorBrush(C(hex));
            b.Freeze();
            return b;
        }

        // Un dégradé droit ; les arrêts vont par paires (position, couleur).
        static LinearGradientBrush Degrade(Point de, Point a, bool absolu, params object[] arrets)
        {
            var b = new LinearGradientBrush { StartPoint = de, EndPoint = a };
            if (absolu) b.MappingMode = BrushMappingMode.Absolute;
            for (int i = 0; i + 1 < arrets.Length; i += 2) b.GradientStops.Add(new GradientStop(C((string)arrets[i + 1]), Convert.ToDouble(arrets[i])));
            b.Freeze();
            return b;
        }

        // Un halo rond : la couleur au centre, transparente au bord.
        static RadialGradientBrush Halo(params object[] arrets)
        {
            var b = new RadialGradientBrush { Center = new Point(0.5, 0.5), GradientOrigin = new Point(0.5, 0.5), RadiusX = 0.5, RadiusY = 0.5 };
            for (int i = 0; i + 1 < arrets.Length; i += 2) b.GradientStops.Add(new GradientStop(C((string)arrets[i + 1]), Convert.ToDouble(arrets[i])));
            b.Freeze();
            return b;
        }

        // Cette couche pourra être gardée en image. « net » : posée au pixel près (ce qui ne se déplace pas).
        T Garde<T>(T e, bool net, double finesse = 1) where T : UIElement
        {
            gardes.Add(new Couche { Quoi = e, Image = new BitmapCache { RenderAtScale = finesse, SnapsToDevicePixels = net }, Finesse = finesse });
            return e;
        }

        // Garde les couches en images (pendant que l'ambiance tourne) ou rend ces images.
        public void EnImages(bool oui)
        {
            if (enImages == oui) return;
            enImages = oui;
            foreach (Couche g in gardes) g.Quoi.CacheMode = oui ? g.Image : null;
        }

        // La finesse des couches gardées en images : 1 à 100 %, 1,5 à 150 %...
        public void Echelle(double echelle)
        {
            double e = Math.Max(1, Math.Min(3, echelle));
            foreach (Couche g in gardes)
            {
                double v = e * g.Finesse;
                if (Math.Abs(g.Image.RenderAtScale - v) > 0.01) g.Image.RenderAtScale = v;
            }
        }

        void Bouge(UIElement cible, string quoi, double de, double a, double secondes)
        {
            mouvements.Add(new Mouvement { Cible = cible, Quoi = quoi, De = de, A = a, Secondes = secondes });
        }

        public Decor(double largeurNav)
        {
            ClipToBounds = true;
            IsHitTestVisible = false;
            SnapsToDevicePixels = true;
            var alea = new Random(20261204);

            // Trois colonnes : celle des pages, puis la zone du contenu coupée là où se couche le soleil.
            Func<Grid> colonnes = () =>
            {
                var g = new Grid();
                g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(largeurNav) });
                g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(PartSoleil, GridUnitType.Star) });
                g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1 - PartSoleil, GridUnitType.Star) });
                return g;
            };
            // Pose un élément de largeur donnée, centré sur le soleil, son haut à « haut ».
            Action<Grid, FrameworkElement, double, double> auSoleil = (g, e, largeur, haut) =>
            {
                e.Width = largeur;
                e.HorizontalAlignment = HorizontalAlignment.Right;
                e.VerticalAlignment = VerticalAlignment.Top;
                e.Margin = new Thickness(0, haut, -largeur / 2, 0);
                Grid.SetColumn(e, 1);
                g.Children.Add(e);
            };

            // ---------- La mer ----------
            Children.Add(new Rectangle
            {
                Margin = new Thickness(0, Horizon, 0, 0),
                Fill = Degrade(new Point(0, 0), new Point(0, 560), true, 0.0, "#F9A070", 0.012, "#D9567C", 0.07, "#7C2A7E", 0.17, "#100C24", 0.5, "#100C24", 1.0, "#0E0A20")
            });

            // ---------- La couche fixe : le ciel et tout ce qui tient à l'horizon ----------
            var fixe = Garde(new Grid { Height = Horizon + 170, VerticalAlignment = VerticalAlignment.Top, ClipToBounds = true }, true);
            fixe.Children.Add(new Rectangle
            {
                Height = Horizon, VerticalAlignment = VerticalAlignment.Top,
                Fill = Degrade(new Point(0, 0), new Point(0, 1), false, 0.0, "#140A30", 0.26, "#34135F", 0.50, "#7E2283", 0.70, "#D8417F", 0.86, "#FF7B58", 1.0, "#FFC56E")
            });
            var solaire = colonnes();
            // La lueur du soleil, large et douce, puis son disque à demi couché.
            auSoleil(solaire, new Ellipse { Height = 300, Fill = Halo(0.0, "#D9FFF0B8", 0.22, "#99FFC27A", 0.5, "#40FF8A5C", 1.0, "#00FF6A6A") }, 760, Horizon - 150);
            var disque = new Ellipse { Height = 140, Fill = Degrade(new Point(0, 0), new Point(0, 1), false, 0.0, "#FFFBE2", 0.45, "#FFE29A", 1.0, "#FFB868") };
            disque.Clip = new RectangleGeometry(new Rect(0, 0, 140, 103));
            auSoleil(solaire, disque, 140, Horizon - 103);
            // Le reflet du soleil sur l'eau : des traits de plus en plus courts et pâles, qui
            // s'éteignent vite (plus bas, ils passeraient pour des traits de soulignement entre deux cartes).
            var reflet = new Canvas { Height = 150 };
            for (int i = 0; i < 12; i++)
            {
                double y = 3 + i * (4.2 + i * 0.42), l = Math.Max(10, 150 - i * 10.5 + alea.Next(-14, 15));
                var trait = new Rectangle { Width = l, Height = i < 4 ? 2 : 1.5, RadiusX = 1, RadiusY = 1, Fill = Uni(i < 3 ? "#FFE3A8" : "#FFB98A"), Opacity = 0.03 + 0.85 * Math.Pow(1 - i / 12.0, 1.6) };
                Canvas.SetLeft(trait, 110 - l / 2 + alea.Next(-9, 10));
                Canvas.SetTop(trait, y);
                reflet.Children.Add(trait);
            }
            auSoleil(solaire, reflet, 220, Horizon + 1);
            fixe.Children.Add(solaire);

            // De fines lignes claires sur l'eau, près de l'horizon.
            var rides = new Canvas { Width = Large, Height = 160, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, Horizon, 0, 0) };
            for (int i = 0; i < 150; i++)
            {
                double y = 4 + Math.Pow(alea.NextDouble(), 1.7) * 130;
                var ride = new Rectangle { Width = 30 + alea.Next(0, 170), Height = 1, Fill = Uni("#FFC3B0"), Opacity = 0.05 + 0.2 * (1 - y / 140) * alea.NextDouble() };
                Canvas.SetLeft(ride, alea.Next(0, (int)Large));
                Canvas.SetTop(ride, Math.Round(y));
                rides.Children.Add(ride);
            }
            fixe.Children.Add(rides);

            // La ville lointaine : deux rangs d'immeubles bas posés sur l'horizon, un groupe de tours devant le soleil.
            var loin = new StreamGeometry();
            var pres = new StreamGeometry();
            var lumieres = new[] { new GeometryGroup(), new GeometryGroup() };
            using (StreamGeometryContext g = loin.Open()) Ville(g, alea, 0, Large, 5, 20, 0.05, 44, null);
            using (StreamGeometryContext g = pres.Open()) Ville(g, alea, 0, Large, 3, 13, 0.02, 24, lumieres);
            loin.Freeze();
            pres.Freeze();
            var ville = new Canvas { Width = Large, Height = 0, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, Horizon, 0, 0) };
            ville.Children.Add(new Path { Data = loin, Fill = Uni("#6E2A85") });
            var tours = new StreamGeometry();
            var lumieresTours = new[] { new GeometryGroup(), new GeometryGroup() };
            using (StreamGeometryContext g = tours.Open()) Tours(g, alea, lumieresTours);
            tours.Freeze();
            var centre = new Canvas { Height = 0 };
            centre.Children.Add(new Path { Data = tours, Fill = Uni("#4A1C70") });
            var solaire2 = colonnes();
            auSoleil(solaire2, centre, 420, Horizon);
            fixe.Children.Add(ville);
            fixe.Children.Add(solaire2);
            var devant = new Canvas { Width = Large, Height = 0, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, Horizon, 0, 0) };
            devant.Children.Add(new Path { Data = pres, Fill = Uni("#2A1050") });
            fixe.Children.Add(devant);
            // Une brume chaude sur l'horizon, qui fond la ville dans le ciel.
            fixe.Children.Add(new Rectangle
            {
                Height = 46, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, Horizon - 30, 0, 0),
                Fill = Degrade(new Point(0, 0), new Point(0, 1), false, 0.0, "#00FFB27A", 0.62, "#59FFC890", 0.7, "#40FFB080", 1.0, "#00FF8A6A")
            });
            // Le côté des pages et des titres est assombri en douceur : le texte s'y lit sans effort,
            // et le regard va vers le soleil.
            fixe.Children.Add(new Rectangle
            {
                Height = Horizon + 70, VerticalAlignment = VerticalAlignment.Top,
                Fill = Degrade(new Point(0, 0), new Point(1, 0), false, 0.0, "#B30D0722", 0.22, "#A60D0722", 0.42, "#6B0D0722", 0.56, "#260D0722", 0.66, "#000D0722", 1.0, "#000D0722"),
                OpacityMask = Degrade(new Point(0, 0), new Point(0, 1), false, 0.0, "#FF000000", 0.70, "#FF000000", 1.0, "#00000000")
            });
            Children.Add(fixe);

            // ---------- Ce qui bouge ----------
            // Les lumières de la ville, en deux groupes qui scintillent chacun à son rythme.
            for (int k = 0; k < 2; k++)
            {
                lumieres[k].Freeze();
                lumieresTours[k].Freeze();
                var groupe = Garde(new Grid { Height = Horizon + 4, VerticalAlignment = VerticalAlignment.Top, ClipToBounds = true, Opacity = k == 0 ? 0.95 : 0.6 }, true);
                var c1 = new Canvas { Width = Large, Height = 0, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, Horizon, 0, 0) };
                c1.Children.Add(new Path { Data = lumieres[k], Fill = Uni("#FFE7B0") });
                groupe.Children.Add(c1);
                var c2 = new Canvas { Height = 0 };
                c2.Children.Add(new Path { Data = lumieresTours[k], Fill = Uni("#FFF1C8") });
                var s = colonnes();
                auSoleil(s, c2, 420, Horizon);
                groupe.Children.Add(s);
                Children.Add(groupe);
                Bouge(groupe, "opacite", k == 0 ? 0.95 : 0.6, k == 0 ? 0.5 : 1.0, k == 0 ? 2.9 : 3.7);
            }

            // Les étoiles, tout en haut du ciel, en trois groupes.
            for (int k = 0; k < 3; k++)
            {
                var gg = new GeometryGroup { FillRule = FillRule.Nonzero };
                for (int i = 0; i < 46; i++)
                {
                    double y = 5 + Math.Pow(alea.NextDouble(), 1.6) * (Horizon * 0.42), r = 0.55 + alea.NextDouble() * 0.75;
                    gg.Children.Add(new EllipseGeometry(new Point(alea.Next(0, (int)Large), y), r, r));
                }
                gg.Freeze();
                var ciel = Garde(new Grid { Height = Horizon * 0.5, VerticalAlignment = VerticalAlignment.Top, ClipToBounds = true, Opacity = 0.8 - k * 0.2 }, true);
                var c = new Canvas { Width = Large, Height = 0, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Top };
                c.Children.Add(new Path { Data = gg, Fill = Uni("#FFF4E6") });
                ciel.Children.Add(c);
                Children.Add(ciel);
                Bouge(ciel, "opacite", 0.8 - k * 0.2, 0.3 + k * 0.3, 3.3 + k * 1.2);
            }

            // La brume : deux nappes de longs nuages plats qui dérivent très lentement.
            for (int k = 0; k < 2; k++)
            {
                // (Des nuages flous de nature : leur image est gardée deux fois moins fine, quatre fois moins lourde.)
                var nappe = Garde(new Canvas { Width = Large, Height = Horizon, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Top, RenderTransform = new TranslateTransform(k == 0 ? -30 : 24, 0) }, false, 0.5);
                for (int i = 0; i < 9; i++)
                {
                    double l = 380 + alea.Next(0, 520), h = 16 + alea.Next(0, 22);
                    double y = k == 0 ? Horizon * 0.34 + alea.Next(0, (int)(Horizon * 0.30)) : Horizon * 0.60 + alea.Next(0, (int)(Horizon * 0.24));
                    var nuage = new Ellipse { Width = l, Height = h, Fill = k == 0 ? Halo(0.0, "#5CE6A8E8", 0.55, "#2EC78BE0", 1.0, "#00B070D0") : Halo(0.0, "#73FFD2B0", 0.5, "#38FFA68C", 1.0, "#00FF8A7A") };
                    Canvas.SetLeft(nuage, i * (Large / 9) + alea.Next(-90, 90));
                    Canvas.SetTop(nuage, y - h / 2);
                    nappe.Children.Add(nuage);
                }
                Children.Add(nappe);
                Bouge(nappe, "x", k == 0 ? -30 : 24, k == 0 ? 30 : -24, k == 0 ? 46 : 34);
            }

            Littoral(largeurNav);
            // Les palmiers, à droite : les troncs sont fixes, les palmes se balancent à peine.
            var palmiers = new Canvas { Width = 0, Height = 0, HorizontalAlignment = HorizontalAlignment.Right, VerticalAlignment = VerticalAlignment.Top };
            Palmier(palmiers, alea, -37, 91, 0.85, -18, 6.2);
            Palmier(palmiers, alea, -178, 157, 0.52, 14, 6.8);
            Children.Add(palmiers);
        }

        // Des immeubles bas en enfilade, de x0 à x1 ; l'horizon est à y = 0. Avec, pour les
        // plus hauts, quelques fenêtres éclairées réparties dans deux groupes.
        static void Ville(StreamGeometryContext g, Random alea, double x0, double x1, double hMin, double hMax, double partTours, double hTour, GeometryGroup[] lumieres)
        {
            double x = x0;
            // (Une fine bande de rivage, pour que l'horizon ne soit jamais nu.)
            Rect(g, x0, -2, x1 - x0, 3);
            while (x < x1)
            {
                if (alea.NextDouble() < 0.16) { x += 10 + alea.Next(0, 46); continue; }
                bool tour = alea.NextDouble() < partTours;
                double l = tour ? 7 + alea.Next(0, 8) : 9 + alea.Next(0, 26);
                double h = tour ? hTour * (0.6 + 0.4 * alea.NextDouble()) : hMin + alea.NextDouble() * (hMax - hMin);
                Rect(g, x, -h, l, h + 1);
                if (tour && alea.NextDouble() < 0.5) Rect(g, x + l / 2 - 0.5, -h - 7, 1, 7);     // une antenne
                if (lumieres != null && h > 8)
                    for (int i = alea.Next(0, 3); i > 0; i--)
                        lumieres[alea.Next(0, 2)].Children.Add(new RectangleGeometry(new Rect(Math.Round(x + 2 + alea.NextDouble() * (l - 5)), -Math.Round(2 + alea.NextDouble() * (h - 5)), 1.5, 1.5)));
                x += l + alea.Next(0, 3);
            }
        }

        // Le groupe de tours du centre-ville, sur 420 unités de large, le soleil derrière son milieu.
        static void Tours(StreamGeometryContext g, Random alea, GeometryGroup[] lumieres)
        {
            double x = 6;
            while (x < 410)
            {
                double milieu = 1 - Math.Abs(x - 210) / 210;                       // 1 au centre, 0 aux bords
                double l = 10 + alea.Next(0, 13);
                double h = 10 + milieu * (26 + alea.Next(0, 44)) + alea.Next(0, 9);
                if (Math.Abs(x + l / 2 - 210) < 40) h *= 0.55;                     // (le soleil se voit entre les tours)
                Rect(g, x, -h, l, h + 1);
                if (h > 48 && alea.NextDouble() < 0.6) { Rect(g, x + l * 0.25, -h - 5, l * 0.5, 5); Rect(g, x + l / 2 - 0.5, -h - 14, 1, 9); }
                for (int i = (int)(h / 9); i > 0; i--)
                    if (alea.NextDouble() < 0.55)
                        lumieres[alea.Next(0, 2)].Children.Add(new RectangleGeometry(new Rect(Math.Round(x + 2 + alea.NextDouble() * (l - 5)), -Math.Round(3 + alea.NextDouble() * (h - 6)), 1.5, 1.5)));
                x += l + alea.Next(1, 6);
            }
        }

        static void Rect(StreamGeometryContext g, double x, double y, double l, double h)
        {
            g.BeginFigure(new Point(x, y), true, true);
            g.LineTo(new Point(x + l, y), false, false);
            g.LineTo(new Point(x + l, y + h), false, false);
            g.LineTo(new Point(x, y + h), false, false);
        }

        // Un palmier : la cime à (x, y) dans le repère du coin haut droit, de taille « taille »,
        // penché de « penche » unités. Le tronc descend jusque sous la fenêtre.
        void Palmier(Canvas ou, Random alea, double x, double y, double taille, double penche, double secondes)
        {
            Brush noir = Uni("#0C0619");
            var cime = new Point(x, y);
            // Le tronc : une courbe qui s'élargit vers le bas.
            var tronc = new StreamGeometry();
            using (StreamGeometryContext g = tronc.Open())
            {
                var gauche = new List<Point>();
                var droite = new List<Point>();
                for (int i = 0; i <= 40; i++)
                {
                    double t = i / 40.0, yy = y + t * 2400;
                    double xx = x + penche * (1 - Math.Exp(-t * 9)) + penche * 1.4 * t;
                    double l = (2.6 + 3.2 * (1 - Math.Exp(-t * 6))) * taille;
                    gauche.Add(new Point(xx - l, yy));
                    droite.Add(new Point(xx + l, yy));
                }
                g.BeginFigure(gauche[0], true, true);
                for (int i = 1; i < gauche.Count; i++) g.LineTo(gauche[i], false, true);
                for (int i = droite.Count - 1; i >= 0; i--) g.LineTo(droite[i], false, true);
            }
            tronc.Freeze();
            // (Le tronc s'arrête à l'horizon, fondu dans sa brume : plus bas, il passerait en trait
            // sombre derrière les cartes de verre.)
            ou.Children.Add(new Path
            {
                Data = tronc, Fill = noir,
                Clip = new RectangleGeometry(new Rect(-4000, -200, 8000, Horizon + 6 + 200)),
                OpacityMask = Degrade(new Point(0, Horizon - 22), new Point(0, Horizon + 4), true, 0.0, "#FF000000", 1.0, "#00000000")
            });

            // Les palmes, en deux bouquets qui ne se balancent pas tout à fait ensemble.
            double[] angles = { -166, -142, -121, -103, -86, -68, -49, -28, -9, 187, 24, 152, 58, 118 };
            for (int k = 0; k < 2; k++)
            {
                var bouquet = new StreamGeometry { FillRule = FillRule.Nonzero };
                using (StreamGeometryContext g = bouquet.Open())
                {
                    for (int i = k; i < angles.Length; i += 2)
                    {
                        double a = angles[i] + alea.Next(-4, 5);
                        double rad = a * Math.PI / 180;
                        double couche = Math.Abs(Math.Cos(rad));                         // 1 : palme partie à l'horizontale
                        bool pend = Math.Sin(rad) > 0.2;                                 // palme du dessous, qui retombe le long du tronc
                        double longueur = (112 + 34 * couche + alea.Next(-9, 10)) * taille * (pend ? 0.74 : 1);
                        double chute = longueur * (pend ? 0.5 : 0.22 + 0.52 * couche);
                        Palme(g, cime, a, longueur, chute, alea);
                    }
                    if (k == 0)
                    {
                        // (Le cœur de la cime et deux noix.)
                        Rond(g, new Point(x, y + 1), 6 * taille);
                        Rond(g, new Point(x - 5 * taille, y + 8 * taille), 4 * taille);
                        Rond(g, new Point(x + 4.5 * taille, y + 9 * taille), 3.8 * taille);
                    }
                }
                bouquet.Freeze();
                double amplitude = k == 0 ? 1.2 : 0.9;
                var feuilles = Garde(new Path { Data = bouquet, Fill = noir, RenderTransform = new RotateTransform(-amplitude, x, y) }, false);
                ou.Children.Add(feuilles);
                // (« secondes » : l'aller et retour entier ; le second bouquet est un peu plus lent, entre 6 et 8 s.)
                Bouge(feuilles, "angle", -amplitude, amplitude, (secondes + k * 0.9) / 2);
            }
        }

        static void Rond(StreamGeometryContext g, Point c, double r)
        {
            g.BeginFigure(new Point(c.X - r, c.Y), true, true);
            g.ArcTo(new Point(c.X + r, c.Y), new Size(r, r), 0, false, SweepDirection.Clockwise, false, false);
            g.ArcTo(new Point(c.X - r, c.Y), new Size(r, r), 0, false, SweepDirection.Clockwise, false, false);
        }

        // Une palme : une nervure courbe partie de « p0 » dans la direction « angle » (degrés,
        // 0 vers la droite, -90 vers le haut), dont le bout retombe de « chute », et ses
        // folioles : longues et pendantes du côté du sol, courtes de l'autre.
        static void Palme(StreamGeometryContext g, Point p0, double angle, double longueur, double chute, Random alea)
        {
            double a = angle * Math.PI / 180;
            var d = new Vector(Math.Cos(a), Math.Sin(a));
            Point p1 = p0 + d * (longueur * 0.62);
            Point p2 = p0 + d * longueur + new Vector(0, chute);
            int n = Math.Max(9, (int)(longueur / 5.6));
            Func<double, Point> point = t => new Point((1 - t) * (1 - t) * p0.X + 2 * (1 - t) * t * p1.X + t * t * p2.X, (1 - t) * (1 - t) * p0.Y + 2 * (1 - t) * t * p1.Y + t * t * p2.Y);
            Func<double, Vector> tangente = t => { var v = new Vector(2 * (1 - t) * (p1.X - p0.X) + 2 * t * (p2.X - p1.X), 2 * (1 - t) * (p1.Y - p0.Y) + 2 * t * (p2.Y - p1.Y)); v.Normalize(); return v; };
            Func<double, double> profil = t => Math.Pow(Math.Sin(Math.PI * Math.Pow(0.05 + 0.95 * t, 0.8)), 0.7);
            double feuille = longueur * 0.36;
            var contour = new List<Point>();
            // Un côté à l'aller, l'autre au retour.
            for (int cote = 0; cote < 2; cote++)
            {
                for (int i = 0; i < n; i++)
                {
                    double ta = (cote == 0 ? i : n - i) / (double)n, tb = (cote == 0 ? i + 0.7 : n - i - 0.7) / (double)n, tm = (ta + tb) / 2;
                    Vector t = tangente(tm);
                    var normale = new Vector(-t.Y, t.X);
                    if (cote == 1) normale = -normale;
                    double aPlat = Math.Abs(t.X);                                   // 1 : la nervure est à l'horizontale ici
                    bool dessous = normale.Y > 0;
                    double part = dessous ? 0.6 + 0.4 * aPlat : 0.6 - 0.44 * aPlat;
                    double l = feuille * profil(tm) * part * (0.86 + 0.28 * alea.NextDouble());
                    Vector sens = normale * 0.5 + t * 0.5 + new Vector(0, dessous ? 0.25 + 0.65 * aPlat : 0.2);
                    sens.Normalize();
                    double epais = 1.7 * (1 - ta) + 0.35, epais2 = 1.7 * (1 - tb) + 0.35;
                    contour.Add(point(ta) + normale * epais);
                    contour.Add(point(tm) + sens * l);
                    contour.Add(point(tb) + normale * epais2);
                }
                contour.Add(cote == 0 ? p2 : p0);
            }
            g.BeginFigure(contour[0], true, true);
            for (int i = 1; i < contour.Count; i++) g.LineTo(contour[i], false, true);
        }
    }
}
