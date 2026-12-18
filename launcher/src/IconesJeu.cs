// HNH Launcher : les icônes des raccourcis, fabriquées SUR CE PC à partir du fichier du jeu
// xbs_logo_480.png (demande du 12 déc. 2026 vers 19h40 : « met bien l icone gta 6 et le launcher
// un icone gta 6 sauf qu il y a marquer hnh rien de plus » ; même logique que outil\faire-icones.ps1) :
//   gta6.ico          l'icône du jeu lui-même (raccourci « GTA 6 ») ;
//   hnh-launcher.ico  la même, avec « HNH » écrit dessus, rien de plus (raccourci et fenêtre du launcher).
// Elles restent sur ce PC, dans outil\icones-jeu (propre au PC : ni partagée, ni publiée, ni dans un pack),
// parce qu'elles viennent du jeu (règle 22). Le fichier du jeu est lu en mémoire, jamais modifié.
// L'icône intégrée à HNH Launcher.exe reste la nôtre, sans rien du jeu (ressources\hnh-launcher-neutre.ico).
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;

namespace Hnh
{
    static class IconesJeu
    {
        public const string Logo = "xbs_logo_480.png";
        public const string Dossier = @"outil\icones-jeu";
        public const string Jeu = "gta6.ico";
        public const string Launcher = "hnh-launcher.ico";
        static readonly int[] Tailles = { 256, 128, 64, 48, 32, 24, 16 };
        const int Maitre = 512;

        public static string Chemin(string installation, string nom) { return Path.Combine(installation, Dossier, nom); }

        // L'icône de ce launcher (fenêtre) : celle avec « HNH », si elle a été faite sur ce PC.
        public static string IconeLauncher(string installation)
        {
            if (string.IsNullOrEmpty(installation)) return null;
            string f = Chemin(installation, Launcher);
            return File.Exists(f) ? f : null;
        }

        // (Essais : un logo d'essai à la place de celui du jeu installé.)
        public static string LogoEssai;

        // Fabrique les deux icônes dans <installation>\outil\icones-jeu, depuis <installation>\jeu\xbs_logo_480.png.
        // Renvoie une phrase ; « ok » dit si les deux fichiers sont faits.
        public static string Fabriquer(string installation, out bool ok)
        {
            string logo = LogoEssai ?? Path.Combine(installation, InstallJeu.DossierJeu, Logo);
            return Fabriquer(logo, Path.Combine(installation, Dossier), out ok);
        }

        public static string Fabriquer(string logo, string sortie, out bool ok)
        {
            ok = false;
            if (!File.Exists(logo)) return "pas d'icône du jeu (" + Logo + " absent) : les raccourcis prennent celle du launcher";
            try
            {
                Directory.CreateDirectory(sortie);
                byte[] octets = File.ReadAllBytes(logo);
                using (var flux = new MemoryStream(octets))
                using (Image source = Image.FromStream(flux))
                {
                    using (Bitmap jeu = Toile(Maitre))
                    {
                        using (Graphics g = Dessin(jeu)) g.DrawImage(source, 0, 0, Maitre, Maitre);
                        EcrireIco(jeu, Path.Combine(sortie, Jeu));
                    }
                    using (Bitmap lanceur = Toile(Maitre))
                    {
                        using (Graphics g = Dessin(lanceur))
                        {
                            g.DrawImage(source, 0, 0, Maitre, Maitre);
                            TexteHnh(g, Maitre, Maitre * 0.80, Maitre * 0.5);
                        }
                        EcrireIco(lanceur, Path.Combine(sortie, Launcher));
                    }
                }
                ok = true;
                return "icônes « GTA 6 » et « HNH » faites sur ce PC à partir du jeu";
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException || e is ArgumentException || e is OutOfMemoryException || e is ExternalException)
            {
                Journal.Erreur("Icônes des raccourcis", e);
                return "icônes non faites (" + e.Message + ") : les raccourcis prennent celle du launcher";
            }
        }

        static Bitmap Toile(int s) { return new Bitmap(s, s, PixelFormat.Format32bppArgb); }

        static Graphics Dessin(Bitmap b)
        {
            Graphics g = Graphics.FromImage(b);
            g.InterpolationMode = InterpolationMode.HighQualityBicubic;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.PixelOffsetMode = PixelOffsetMode.HighQuality;
            g.CompositingQuality = CompositingQuality.HighQuality;
            return g;
        }

        static FontFamily PoliceDesIcones()
        {
            foreach (string nom in new[] { "Arial Black", "Segoe UI Black", "Impact", "Arial" })
            {
                try { return new FontFamily(nom); } catch (ArgumentException) { }
            }
            return FontFamily.GenericSansSerif;
        }

        // « HNH » en chemin vectoriel, mis à la largeur voulue et centré : ombre, contour blanc, dégradé rose vers orange.
        static void TexteHnh(Graphics g, int s, double largeur, double centreY)
        {
            using (var chemin = new GraphicsPath())
            using (FontFamily f = PoliceDesIcones())
            {
                chemin.AddString("HNH", f, (int)FontStyle.Regular, 100f, new PointF(0, 0), StringFormat.GenericTypographic);
                RectangleF r = chemin.GetBounds();
                double k = largeur / r.Width;
                using (var m = new Matrix())
                {
                    m.Translate((float)((s - r.Width * k) / 2 - r.X * k), (float)(centreY - r.Height * k / 2 - r.Y * k));
                    m.Scale((float)k, (float)k);
                    chemin.Transform(m);
                }
                using (var ombre = (GraphicsPath)chemin.Clone())
                using (var decale = new Matrix())
                using (var noir = new SolidBrush(Color.FromArgb(170, 0, 0, 0)))
                {
                    decale.Translate((float)(s * 0.012), (float)(s * 0.018));
                    ombre.Transform(decale);
                    g.FillPath(noir, ombre);
                }
                using (var stylo = new Pen(Color.White, (float)(s * 0.04)) { LineJoin = LineJoin.Round })
                    g.DrawPath(stylo, chemin);
                using (var pinceau = new LinearGradientBrush(chemin.GetBounds(), Color.FromArgb(255, 255, 70, 160), Color.FromArgb(255, 255, 175, 60), 90f))
                    g.FillPath(pinceau, chemin);
            }
        }

        // Un ICO à plusieurs tailles, chaque image en PNG (Windows Vista et suivants). Écrit à côté, puis remplacé.
        static void EcrireIco(Bitmap maitre, string destination)
        {
            var images = new List<byte[]>();
            foreach (int s in Tailles)
                using (Bitmap b = Toile(s))
                {
                    using (Graphics g = Dessin(b)) g.DrawImage(maitre, 0, 0, s, s);
                    using (var ms = new MemoryStream()) { b.Save(ms, ImageFormat.Png); images.Add(ms.ToArray()); }
                }
            string tmp = destination + ".tmp-hnh";
            using (var fs = new FileStream(tmp, FileMode.Create, FileAccess.Write))
            using (var w = new BinaryWriter(fs))
            {
                w.Write((ushort)0); w.Write((ushort)1); w.Write((ushort)Tailles.Length);
                int pos = 6 + 16 * Tailles.Length;
                for (int i = 0; i < Tailles.Length; i++)
                {
                    byte cote = (byte)(Tailles[i] < 256 ? Tailles[i] : 0);
                    w.Write(cote); w.Write(cote); w.Write((byte)0); w.Write((byte)0);
                    w.Write((ushort)1); w.Write((ushort)32); w.Write((uint)images[i].Length); w.Write((uint)pos);
                    pos += images[i].Length;
                }
                foreach (byte[] o in images) w.Write(o);
            }
            Natif.Remplacer(tmp, destination);
        }
    }
}
