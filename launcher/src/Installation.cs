// HNH Launcher : comparer une installation à un manifeste, installer, mettre à jour,
// vérifier, réparer, et préparer une source d'installation à partir d'une installation.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;

namespace Hnh
{
    // Ce qui appartient à un PC et à lui seul : jamais écrasé par une mise à jour, jamais mis
    // dans une source, jamais signalé comme « en trop ».
    static class ParPc
    {
        static readonly Regex suffixeVersion = new Regex(@"\.hnh-\d{4}\.\d{2}\.\d{2}\.\d+$", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant);

        // « rel » : chemin relatif au dossier d'installation.
        public static bool Est(string rel)
        {
            string r = rel.Replace('\\', '/').TrimStart('/');
            string bas = r.ToLowerInvariant();
            int barre = bas.LastIndexOf('/');
            string nom = barre >= 0 ? bas.Substring(barre + 1) : bas;
            if (bas == "outil/lanceur-reglages.json") return true;
            // Les touches du clavier (page « Réglages du jeu ») : celles de chaque PC. Une mise à
            // jour ou une réparation ne remet pas celles d'un autre PC ; sans ce fichier, l'outil
            // prend ses touches d'origine.
            if (bas == "outil/touches.ini") return true;
            // Le profil de VODKA propre à ce PC (console, fils de rendu), écrit d'après son matériel (1.5.0).
            if (nom == "hnh-pc.ini") return true;
            if (bas == "journal" || bas.StartsWith("journal/", StringComparison.Ordinal)) return true;
            if (EstUnDossierParPc(bas)) return true;
            // Le jeu sous VODKA (12 déc. 2026) : dans chaque paquet, les touches et le chemin du jeu de
            // ce PC (data\, cache\ et logs\ sont dans EstUnDossierParPc). Chaque PC garde ses réglages.
            foreach (string pq in PaquetsVodka)
                if (bas.StartsWith(pq, StringComparison.Ordinal))
                {
                    string reste = bas.Substring(pq.Length);
                    if (reste == "vodka/bindings.ini" || reste == "game-dir.txt") return true;
                }
            if (bas.StartsWith("outil/", StringComparison.Ordinal) && bas.IndexOf('/', 6) < 0 && nom.StartsWith("hnh-aide-", StringComparison.Ordinal) && nom.EndsWith(".dll", StringComparison.Ordinal)) return true;
            if (barre < 0 && nom.EndsWith(".lnk", StringComparison.Ordinal)) return true;
            return EstUneSauvegarde(nom);
        }

        // Les paquets VODKA de l'installation (Vodka.cs) : notre build, et le nom proposé pour la publication.
        static readonly string[] PaquetsVodka = { "outil/hnh-vodka/", "outil/vodka/" };

        // Les dossiers qu'on ne parcourt même pas (code source, images enregistrées, journal ; maj-hnh :
        // l'état des mises à jour par le dépôt ; icones-jeu : les icônes tirées du jeu, faites sur chaque PC ;
        // gh : l'outil de publication de GitHub et sa connexion, sur le PC principal seulement ; dans un
        // paquet VODKA : la partie et les réglages de ce PC, le cache tiré du jeu, les journaux). Ni
        // partagés, ni publiés.
        public static bool EstUnDossierParPc(string relBas)
        {
            string b = relBas.Replace('\\', '/').TrimEnd('/').ToLowerInvariant() + "/";
            foreach (string pq in PaquetsVodka)
                if (b.StartsWith(pq + "data/", StringComparison.Ordinal) || b.StartsWith(pq + "cache/", StringComparison.Ordinal) || b.StartsWith(pq + "logs/", StringComparison.Ordinal)) return true;
            return b.StartsWith("outil/code-source/", StringComparison.Ordinal) || b.StartsWith("outil/code-source-original/", StringComparison.Ordinal)
                || b.StartsWith("images-enregistrees/", StringComparison.Ordinal) || b.StartsWith("journal/", StringComparison.Ordinal)
                || b.StartsWith(MajDepot.Dossier + "/", StringComparison.Ordinal)
                || b.StartsWith("outil/icones-jeu/", StringComparison.Ordinal) || b.StartsWith("outil/gh/", StringComparison.Ordinal);
        }

        // Les copies de secours : « .precedent », « .original », « .avant-… », « .HNH-2026.12.03.5 »,
        // et celles que le launcher fait lui-même (« .ancien », « .partiel », « .sauvegarde-… »).
        public static bool EstUneSauvegarde(string nom)
        {
            string n = nom.ToLowerInvariant();
            if (n.EndsWith(".precedent", StringComparison.Ordinal) || n.EndsWith(".original", StringComparison.Ordinal) || n.EndsWith(".ancien", StringComparison.Ordinal)
                || n.EndsWith(".partiel", StringComparison.Ordinal) || n.EndsWith(".nouveau", StringComparison.Ordinal) || n.EndsWith(".tmp-hnh", StringComparison.Ordinal)
                || n.EndsWith(".tmp", StringComparison.Ordinal) || n.EndsWith(".refuse", StringComparison.Ordinal)) return true;
            if (n.Contains(".avant-") || n.Contains(".sauvegarde-") || n.Contains(".ancien-")) return true;
            return suffixeVersion.IsMatch(n);
        }
    }

    enum EtatFichier { AJour, Manquant, Different, ADeterminer }
    enum Controle { Immediat, Rapide, Complet }

    sealed class Ligne
    {
        public FichierManifeste F;
        public string Local;
        public EtatFichier Etat;
        public string Detail = "";
    }

    sealed class Comparaison
    {
        public Manifeste M;
        public string Racine;
        public Controle Mode;
        public DateTime Quand = DateTime.Now;
        public double Secondes;
        public readonly List<Ligne> Lignes = new List<Ligne>();
        public List<string> NonListes = new List<string>();
        public readonly List<string> Ignores = new List<string>();   // listés mais propres à chaque PC : laissés
        public readonly List<string> Illisibles = new List<string>();

        public IEnumerable<Ligne> ACopier { get { return Lignes.Where(l => l.Etat == EtatFichier.Manquant || l.Etat == EtatFichier.Different); } }
        public int NombreACopier { get { return ACopier.Count(); } }
        public long OctetsACopier { get { return ACopier.Sum(l => l.F.Taille); } }
        public int NombreADeterminer { get { return Lignes.Count(l => l.Etat == EtatFichier.ADeterminer); } }
        public int NombreManquants { get { return Lignes.Count(l => l.Etat == EtatFichier.Manquant); } }
        public int NombreDifferents { get { return Lignes.Count(l => l.Etat == EtatFichier.Different); } }
        public int NombreAJour { get { return Lignes.Count(l => l.Etat == EtatFichier.AJour); } }
        public bool ToutBon { get { return NombreACopier == 0 && NombreADeterminer == 0; } }

        // La phrase dite à l'écran : à jour, ou combien de fichiers et quelle taille.
        public string Phrase()
        {
            int n = NombreACopier, d = NombreADeterminer;
            if (n == 0 && d == 0) return "À jour : les " + Texte.Nombre(Lignes.Count) + " fichiers sont ceux de la source.";
            var sb = new StringBuilder();
            if (n > 0) sb.Append(Texte.Pluriel(n, "fichier à mettre à jour", "fichiers à mettre à jour")).Append(" (").Append(Texte.Taille(OctetsACopier)).Append(")");
            if (d > 0) sb.Append(n > 0 ? ", " : "").Append(Texte.Pluriel(d, "fichier à contrôler", "fichiers à contrôler")).Append(" (même taille, date différente)");
            return sb.Append('.').ToString();
        }
    }

    sealed class BesoinPlace
    {
        public string Volume;
        public long ACopier;
        public long Marge;
        public long Libre;      // -1 : Windows ne le dit pas
        public string Pourquoi;
        public long Besoin { get { return ACopier + Marge; } }
        public bool Suffit { get { return Libre < 0 || Libre >= Besoin; } }
    }

    sealed class BilanCopie
    {
        public int Copies, Echecs, Repris, Recommences;
        public long Octets;
        public bool Annule;
        public double Secondes;
        public readonly List<string> Erreurs = new List<string>();
        public readonly List<Ligne> Faites = new List<Ligne>();
    }

    sealed class OptionsPreparation
    {
        public string Installation;
        public string Source;
        public string EtiquetteJeu;
        public bool RelireApres = true;   // relit dans la source ce qui vient d'y être copié
        public bool ToutRelire;           // relit aussi ce qui s'y trouvait déjà
    }

    sealed class BilanPreparation
    {
        public int Copies, Gardes, Relus;
        public long OctetsCopies;
        public bool Annule;
        public bool Reussi;
        public string Message = "";
        public double Secondes;
        public Manifeste Manifeste;
        public readonly List<string> Ajouts = new List<string>();      // mis dans la source sans venir du dossier d'installation
        public readonly List<string> NonRepris = new List<string>();   // laissés de côté (propres à ce PC)
        public readonly List<string> EnTrop = new List<string>();      // dans la source, plus dans le manifeste
        public readonly List<string> Erreurs = new List<string>();
    }

    static class Installation
    {
        public const long MargeInstallation = 3L * 1024 * 1024 * 1024;
        public const long MargeShaders = 4L * 1024 * 1024 * 1024;
        public const long MargeSource = 1L * 1024 * 1024 * 1024;

        // (Remplaçable pendant un essai : la place libre que Windows annonce pour un chemin.)
        public static Func<string, long> PlaceLibreEssai;

        static long PlaceLibre(string chemin)
        {
            return PlaceLibreEssai != null ? PlaceLibreEssai(chemin) : Chemins.PlaceLibre(chemin);
        }

        public static bool EstUneInstallation(string dossier)
        {
            if (string.IsNullOrEmpty(dossier)) return false;
            try
            {
                return File.Exists(Path.Combine(dossier, "outil", "victory.exe")) || File.Exists(Path.Combine(dossier, "outil", "lanceur.ps1"))
                    || Directory.Exists(Path.Combine(dossier, "jeu"))
                    || File.Exists(Path.Combine(dossier, "outil", "hnh-vodka", "VODKA", "vodka.exe")) || File.Exists(Path.Combine(dossier, "outil", "vodka", "VODKA", "vodka.exe"));
            }
            catch { return false; }
        }

        public static bool EstUneSource(string dossier)
        {
            if (string.IsNullOrEmpty(dossier)) return false;
            try
            {
                return File.Exists(Path.Combine(dossier, Manifeste.NomFichier)) || File.Exists(Path.Combine(dossier, Manifeste.NomFichier + ".precedent"))
                    || Directory.Exists(Path.Combine(dossier, "fichiers"));
            }
            catch { return false; }
        }

        // « HNH-2026.12.03.7 » : le texte avant la virgule de la première ligne de outil\version-hnh.txt.
        public static string VersionOutil(string racine)
        {
            try
            {
                string f = Path.Combine(racine, "outil", "version-hnh.txt");
                if (!File.Exists(f)) return "";
                using (var r = new StreamReader(f, Encoding.UTF8))
                {
                    string l = r.ReadLine() ?? "";
                    return l.Split(',')[0].Trim();
                }
            }
            catch { return ""; }
        }

        // Compare deux versions de l'outil « HNH-AAAA.MM.JJ.N ». null si l'une ne se lit pas.
        public static int? ComparerVersionsOutil(string a, string b)
        {
            long[] x = LireVersionOutil(a), y = LireVersionOutil(b);
            if (x == null || y == null) return null;
            for (int i = 0; i < 4; i++) if (x[i] != y[i]) return x[i].CompareTo(y[i]);
            return 0;
        }

        static long[] LireVersionOutil(string v)
        {
            Match m = Regex.Match(v ?? "", @"HNH-(\d+)\.(\d+)\.(\d+)\.(\d+)", RegexOptions.IgnoreCase);
            if (!m.Success) return null;
            return new[] { long.Parse(m.Groups[1].Value), long.Parse(m.Groups[2].Value), long.Parse(m.Groups[3].Value), long.Parse(m.Groups[4].Value) };
        }

        static bool DatesEgales(DateTime a, DateTime b)
        {
            if (a == DateTime.MinValue || b == DateTime.MinValue) return false;
            return Math.Abs((a - b).TotalSeconds) <= 2.0;
        }

        // Combien de fichiers lire à la fois sur le disque de ce chemin.
        public static int LecturesEnsemble(string chemin)
        {
            try
            {
                InfoDisque d = Disques.Pour(chemin);
                if (d.EstSsd) return 3;
                if (d.Genre == "inconnu" && d.Fixe) return 2;
                return 1;
            }
            catch { return 2; }
        }

        // Compare l'installation au manifeste.
        //  Immediat : tailles, dates et empreintes déjà connues, sans rien relire.
        //  Rapide   : pareil, puis lit les seuls fichiers dont la taille est bonne mais la date autre.
        //  Complet  : relit tous les fichiers et compare leur empreinte SHA-256.
        public static Comparaison Comparer(Manifeste m, string racine, Controle mode, CacheEmpreintes cache, Suivi suivi, CancellationToken arret, IEnumerable<FichierManifeste> seulement = null)
        {
            var sw = Stopwatch.StartNew();
            var c = new Comparaison { M = m, Racine = racine, Mode = mode };
            var aLire = new List<Ligne>();
            foreach (FichierManifeste f in (seulement ?? m.Fichiers))
            {
                arret.ThrowIfCancellationRequested();
                if (!f.VersDonnees && ParPc.Est(f.Chemin)) { c.Ignores.Add(f.Chemin); continue; }
                var l = new Ligne { F = f, Local = f.CheminLocal(racine) };
                c.Lignes.Add(l);
                FileInfo i;
                try { i = new FileInfo(l.Local); }
                catch (Exception e) { l.Etat = EtatFichier.Manquant; l.Detail = e.Message; continue; }
                if (!i.Exists) { l.Etat = EtatFichier.Manquant; l.Detail = "absent"; continue; }
                if (i.Length != f.Taille)
                {
                    l.Etat = EtatFichier.Different;
                    l.Detail = "taille " + Texte.Nombre(i.Length) + " au lieu de " + Texte.Nombre(f.Taille) + " octets";
                    continue;
                }
                if (mode == Controle.Complet) { l.Etat = EtatFichier.ADeterminer; aLire.Add(l); continue; }
                string connu = cache != null ? cache.Chercher(f.Cle, i.Length, i.LastWriteTimeUtc) : null;
                if (connu != null)
                {
                    if (connu == f.Sha256) l.Etat = EtatFichier.AJour;
                    else { l.Etat = EtatFichier.Different; l.Detail = "contenu différent (empreinte déjà connue)"; }
                }
                else if (DatesEgales(i.LastWriteTimeUtc, f.ModifieUtc)) l.Etat = EtatFichier.AJour;
                else
                {
                    l.Etat = EtatFichier.ADeterminer;
                    l.Detail = "même taille, date différente";
                    if (mode == Controle.Rapide) aLire.Add(l);
                }
            }
            if (aLire.Count > 0)
            {
                if (suivi != null) suivi.Commencer(mode == Controle.Complet ? "Lecture et contrôle de tous les fichiers" : "Contrôle des fichiers dont la date a changé", aLire.Sum(l => l.F.Taille), aLire.Count);
                // Les gros d'abord sur chaque fil : la durée annoncée est plus juste.
                var parVolume = aLire.GroupBy(l => Chemins.Volume(l.Local).ToLowerInvariant());
                foreach (var groupe in parVolume)
                {
                    var liste = groupe.ToList();
                    int ensemble = LecturesEnsemble(liste[0].Local);
                    Hachage.Plusieurs(liste, l => l.Local, ensemble, (l, sha, faute) =>
                    {
                        if (faute != null)
                        {
                            l.Etat = EtatFichier.Different;
                            l.Detail = "illisible : " + faute.Message;
                            lock (c.Illisibles) c.Illisibles.Add(l.F.Chemin);
                            Journal.Erreur("Lecture impossible : " + l.Local, faute);
                            return;
                        }
                        if (sha == l.F.Sha256)
                        {
                            l.Etat = EtatFichier.AJour;
                            l.Detail = "";
                            if (cache != null) { try { var i = new FileInfo(l.Local); cache.Noter(l.F.Cle, i.Length, i.LastWriteTimeUtc, sha); } catch { } }
                        }
                        else
                        {
                            l.Etat = EtatFichier.Different;
                            l.Detail = "contenu différent (empreinte " + sha.Substring(0, 12) + "… au lieu de " + l.F.Sha256.Substring(0, 12) + "…)";
                            if (cache != null) cache.Oublier(l.F.Cle);
                        }
                    }, suivi, arret);
                }
                if (cache != null) cache.Enregistrer();
            }
            if (seulement == null) c.NonListes = NonListes(m, racine);
            c.Secondes = sw.Elapsed.TotalSeconds;
            return c;
        }

        // Les fichiers de l'installation que le manifeste ne liste pas (hors fichiers propres au PC).
        // Ils sont seulement signalés : rien n'est jamais supprimé.
        public static List<string> NonListes(Manifeste m, string racine)
        {
            var connus = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            foreach (FichierManifeste f in m.Fichiers) if (!f.VersDonnees) connus.Add(f.Chemin);
            var trouves = new List<string>();
            try
            {
                foreach (string rel in Parcourir(racine, true))
                {
                    if (connus.Contains(rel)) continue;
                    if (ParPc.Est(rel)) continue;
                    if (string.Equals(rel, Appli.NomExe, StringComparison.OrdinalIgnoreCase)) continue;
                    trouves.Add(rel);
                }
            }
            catch (Exception e) { Journal.Erreur("Parcours de l'installation interrompu", e); }
            trouves.Sort(StringComparer.OrdinalIgnoreCase);
            return trouves;
        }

        // Les fichiers d'une installation qui font partie d'un paquet : jeu\**, outil\** et, à la
        // racine, Lanceur.cmd et LISEZ-MOI.md (« tous » : tous les fichiers de la racine). Chemins
        // relatifs avec des barres obliques.
        public static IEnumerable<string> Parcourir(string racine, bool tous)
        {
            if (!Directory.Exists(racine)) yield break;
            foreach (string f in Directory.GetFiles(racine))
            {
                string nom = Path.GetFileName(f);
                if (tous || string.Equals(nom, "Lanceur.cmd", StringComparison.OrdinalIgnoreCase) || string.Equals(nom, "LISEZ-MOI.md", StringComparison.OrdinalIgnoreCase)) yield return nom;
            }
            foreach (string haut in new[] { "outil", "jeu" })
            {
                string d = Path.Combine(racine, haut);
                if (!Directory.Exists(d)) continue;
                var pile = new Stack<string>();
                pile.Push(d);
                while (pile.Count > 0)
                {
                    string courant = pile.Pop();
                    string[] fichiers, dossiers;
                    try { fichiers = Directory.GetFiles(courant); dossiers = Directory.GetDirectories(courant); }
                    catch (Exception e) { Journal.Erreur("Dossier illisible : " + courant, e); continue; }
                    foreach (string f in fichiers) yield return f.Substring(racine.Length).TrimStart('\\').Replace('\\', '/');
                    foreach (string s in dossiers)
                    {
                        string rel = s.Substring(racine.Length).TrimStart('\\').Replace('\\', '/');
                        if (ParPc.EstUnDossierParPc(rel)) continue;
                        pile.Push(s);
                    }
                }
            }
        }

        // La place qu'il faut avant de commencer : ce qui reste à copier, 3 Go de marge sur le
        // disque de l'installation, 4 Go sur celui de %LOCALAPPDATA% pour les shaders.
        public static List<BesoinPlace> Place(Comparaison c)
        {
            string volInstall = Chemins.Volume(c.Racine);
            string volDonnees = Chemins.Volume(Chemins.LocalAppData);
            long versInstall = 0, versDonnees = 0;
            foreach (Ligne l in c.ACopier)
            {
                long reste = Math.Max(0, l.F.Taille - Copie.ReprisePossible(l.Local, l.F.Taille));
                if (l.F.VersDonnees) versDonnees += reste; else versInstall += reste;
            }
            var besoins = new List<BesoinPlace>();
            if (string.Equals(volInstall, volDonnees, StringComparison.OrdinalIgnoreCase))
            {
                besoins.Add(new BesoinPlace
                {
                    Volume = volInstall, ACopier = versInstall + versDonnees, Marge = MargeInstallation + MargeShaders, Libre = PlaceLibre(c.Racine),
                    Pourquoi = Texte.Taille(versInstall + versDonnees) + " à copier, 3 Go de marge, 4 Go pour les shaders"
                });
            }
            else
            {
                besoins.Add(new BesoinPlace { Volume = volInstall, ACopier = versInstall, Marge = MargeInstallation, Libre = PlaceLibre(c.Racine), Pourquoi = Texte.Taille(versInstall) + " à copier, 3 Go de marge" });
                besoins.Add(new BesoinPlace { Volume = volDonnees, ACopier = versDonnees, Marge = MargeShaders, Libre = PlaceLibre(Chemins.LocalAppData), Pourquoi = (versDonnees > 0 ? Texte.Taille(versDonnees) + " à copier, " : "") + "4 Go pour les shaders" });
            }
            return besoins;
        }

        // null si la place suffit ; sinon le message à montrer.
        public static string ManquePlace(List<BesoinPlace> besoins)
        {
            var sb = new StringBuilder();
            foreach (BesoinPlace b in besoins)
            {
                if (b.Suffit) continue;
                if (sb.Length > 0) sb.Append(' ');
                sb.Append("Il manque ").Append(Texte.Taille(b.Besoin - b.Libre)).Append(" sur ").Append(b.Volume).Append(" : il faut ")
                  .Append(Texte.Taille(b.Besoin)).Append(" (").Append(b.Pourquoi).Append(") et il reste ").Append(Texte.Taille(b.Libre)).Append('.');
            }
            if (sb.Length == 0) return null;
            return sb.Append(" Libère de la place ou choisis un autre dossier, puis recommence : rien n'a été copié.").ToString();
        }

        public static string TextePlace(List<BesoinPlace> besoins)
        {
            var sb = new StringBuilder();
            foreach (BesoinPlace b in besoins)
            {
                if (sb.Length > 0) sb.Append("  ");
                sb.Append(b.Volume).Append(" : il faut ").Append(Texte.Taille(b.Besoin)).Append(" (").Append(b.Pourquoi).Append("), libre : ")
                  .Append(b.Libre < 0 ? "inconnu" : Texte.Taille(b.Libre)).Append(b.Suffit ? " : ça tient." : " : ça ne tient pas.");
            }
            return sb.ToString();
        }

        // Le dossier proposé pour une première installation : C:\GTA6-PC si le disque de Windows
        // a la place, sinon le disque fixe qui a le plus de place libre.
        public static string DossierParDefaut(long aCopier)
        {
            string systeme = Path.GetPathRoot(Environment.SystemDirectory);
            long besoin = aCopier + MargeInstallation;
            if (string.Equals(Chemins.Volume(systeme), Chemins.Volume(Chemins.LocalAppData), StringComparison.OrdinalIgnoreCase)) besoin += MargeShaders;
            if (PlaceLibre(systeme) >= besoin) return Path.Combine(systeme, "GTA6-PC");
            string mieux = systeme;
            long plus = PlaceLibre(systeme);
            try
            {
                foreach (DriveInfo d in DriveInfo.GetDrives())
                {
                    if (d.DriveType != DriveType.Fixed || !d.IsReady) continue;
                    long libre = PlaceLibre(d.RootDirectory.FullName);
                    if (libre > plus) { plus = libre; mieux = d.RootDirectory.FullName; }
                }
            }
            catch { }
            return Path.Combine(mieux, "GTA6-PC");
        }

        // Copie depuis la source ce qui manque ou diffère. Ne supprime rien, ne touche à aucun
        // fichier propre au PC, laisse des fichiers « .partiel » qui se reprennent si on arrête.
        public static BilanCopie Appliquer(Comparaison c, ISourceFichiers source, Suivi suivi, CancellationToken arret)
        {
            var bilan = new BilanCopie();
            var sw = Stopwatch.StartNew();
            var aFaire = c.ACopier.OrderBy(l => l.F.Taille).ToList();
            long total = aFaire.Sum(l => l.F.Taille);
            if (suivi != null) suivi.Commencer("Copie des fichiers", total, aFaire.Count);
            Journal.Info("Copie : " + aFaire.Count + " fichier(s), " + Texte.Taille(total) + ", de " + source.Description + " vers " + c.Racine);
            int echecsDeSuite = 0;
            foreach (Ligne l in aFaire)
            {
                if (arret.IsCancellationRequested) { bilan.Annule = true; break; }
                if (!l.F.VersDonnees && ParPc.Est(l.F.Chemin)) continue;
                if (suivi != null) suivi.Courant = l.F.Chemin;
                FichierManifeste f = l.F;
                ResultatCopie r;
                try
                {
                    r = Copie.Copier(pos => source.Ouvrir(f.CheminDansSource, pos), l.Local, f.Taille, f.Sha256, f.ModifieUtc, suivi, arret);
                }
                catch (FileNotFoundException e) { r = new ResultatCopie { Erreur = "absent de la source : " + e.Message }; }
                catch (DirectoryNotFoundException e) { r = new ResultatCopie { Erreur = "absent de la source : " + e.Message }; }
                if (r.Annule) { bilan.Annule = true; Journal.Info("Copie arrêtée pendant " + f.Chemin + " (" + Texte.Taille(r.OctetsRepris + r.OctetsEcrits) + " gardés dans le fichier partiel)"); break; }
                if (r.Reussi)
                {
                    bilan.Copies++;
                    bilan.Octets += r.OctetsEcrits;
                    if (r.OctetsRepris > 0) bilan.Repris++;
                    if (r.Recommence) bilan.Recommences++;
                    bilan.Faites.Add(l);
                    echecsDeSuite = 0;
                    Journal.Info("Copié : " + f.Chemin + " (" + Texte.Taille(f.Taille) + " en " + r.Secondes.ToString("0.0", Texte.Fr) + " s"
                        + (r.OctetsRepris > 0 ? ", repris à " + Texte.Taille(r.OctetsRepris) : "") + (r.Recommence ? ", recopié une fois depuis le début" : "") + ")");
                }
                else
                {
                    bilan.Echecs++;
                    echecsDeSuite++;
                    bilan.Erreurs.Add(f.Chemin + " : " + r.Erreur);
                    Journal.Erreur("Copie impossible : " + f.Chemin + " : " + r.Erreur);
                    if (echecsDeSuite >= 3)
                    {
                        string raison;
                        if (!source.EstJoignable(out raison))
                        {
                            bilan.Erreurs.Add("La copie s'arrête (" + raison + ") ; elle reprendra où elle en était.");
                            break;
                        }
                    }
                }
                if (suivi != null) suivi.FichierFait();
            }
            bilan.Secondes = sw.Elapsed.TotalSeconds;
            Journal.Info("Copie terminée : " + bilan.Copies + " copié(s), " + bilan.Echecs + " en échec, " + Texte.Taille(bilan.Octets) + " écrits en " + Texte.Duree(bilan.Secondes) + (bilan.Annule ? " (arrêtée)" : ""));
            return bilan;
        }

        // ---------- Le résultat de la dernière vérification, gardé pour le rapport ----------

        public static string FichierDerniereVerification
        {
            get { return Path.Combine(Journal.Dossier ?? Chemins.DonneesAppli, "derniere-verification.txt"); }
        }

        public static string TexteVerification(Comparaison c, BilanCopie reparation)
        {
            var sb = new StringBuilder();
            sb.AppendLine("Vérification du " + c.Quand.ToString("dd/MM/yyyy HH:mm:ss", Texte.Fr) + " (" + (c.Mode == Controle.Complet ? "complète : toutes les empreintes SHA-256" : "rapide : tailles et dates") + ")");
            sb.AppendLine("Installation : " + c.Racine);
            sb.AppendLine("Manifeste : outil " + c.M.VersionOutil + ", jeu " + c.M.VersionJeu + ", du " + c.M.Date);
            sb.AppendLine("Fichiers listés : " + c.Lignes.Count + " ; bons : " + c.NombreAJour + " ; manquants : " + c.NombreManquants + " ; abîmés ou différents : " + c.NombreDifferents
                + " ; à contrôler : " + c.NombreADeterminer + " ; durée : " + Texte.Duree(c.Secondes));
            foreach (Ligne l in c.Lignes) if (l.Etat != EtatFichier.AJour) sb.AppendLine("  " + (l.Etat == EtatFichier.Manquant ? "MANQUANT  " : l.Etat == EtatFichier.Different ? "DIFFÉRENT " : "À CONTRÔLER ") + l.F.Chemin + (l.Detail.Length > 0 ? " (" + l.Detail + ")" : ""));
            if (c.NonListes.Count > 0)
            {
                sb.AppendLine("Fichiers présents que le manifeste ne liste pas (laissés en place) : " + c.NonListes.Count);
                foreach (string n in c.NonListes.Take(200)) sb.AppendLine("  NON LISTÉ " + n);
            }
            if (c.Ignores.Count > 0) sb.AppendLine("Listés mais propres à ce PC, jamais remplacés : " + string.Join(", ", c.Ignores));
            if (reparation != null)
            {
                sb.AppendLine("Réparation : " + reparation.Copies + " fichier(s) remis, " + reparation.Echecs + " en échec" + (reparation.Annule ? " (arrêtée)" : ""));
                foreach (string e in reparation.Erreurs) sb.AppendLine("  ÉCHEC " + e);
            }
            return sb.ToString();
        }

        public static void NoterVerification(Comparaison c, BilanCopie reparation)
        {
            try
            {
                string f = FichierDerniereVerification;
                Directory.CreateDirectory(Path.GetDirectoryName(f));
                File.WriteAllText(f, TexteVerification(c, reparation), new UTF8Encoding(true));
            }
            catch (Exception e) { Journal.Erreur("Résultat de la vérification non enregistré", e); }
        }

        // ---------- Préparer une source d'installation ----------

        // (Aussi la liste que partage ServeurPartage : la même que celle d'une source préparée.)
        public sealed class Entree
        {
            public string Rel;           // « outil/victory.exe »
            public string Origine;       // le fichier à copier, ou null si Contenu
            public byte[] Contenu;       // un fichier fourni par le launcher lui-même
            public long Taille;
            public DateTime ModifieUtc;
            public string Sha;
            public bool Copie;
            public string Partie { get { return Rel.StartsWith("jeu/", StringComparison.OrdinalIgnoreCase) ? "jeu" : "outil"; } }
        }

        public static byte[] Ressource(string nom)
        {
            using (Stream s = Assembly.GetExecutingAssembly().GetManifestResourceStream(nom))
            {
                if (s == null) return null;
                var m = new MemoryStream();
                s.CopyTo(m);
                return m.ToArray();
            }
        }

        // La version du pont (« # pont-version: N ») d'un texte de lanceur-app.ps1 ; 0 si absente.
        public static int VersionPont(string texte)
        {
            Match m = Regex.Match(texte ?? "", @"^#\s*pont-version:\s*(\d+)", RegexOptions.Multiline);
            return m.Success ? int.Parse(m.Groups[1].Value) : 0;
        }

        // La liste de ce qu'une source porte : les fichiers de l'installation (sans ce qui est
        // propre à chaque PC), et ce que le paquet porte en plus pour qu'aucun PC n'ait rien à
        // installer. Triée ; les empreintes ne sont pas calculées ici.
        public static List<Entree> Inventaire(string racine, BilanPreparation bilan, CancellationToken arret)
        {
            // 1. L'installation.
            var entrees = new List<Entree>();
            var vus = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            foreach (string rel in Parcourir(racine, false))
            {
                arret.ThrowIfCancellationRequested();
                if (ParPc.Est(rel)) { bilan.NonRepris.Add(rel); continue; }
                if (Manifeste.CheminSur(rel) == null) { bilan.NonRepris.Add(rel + " (nom refusé)"); continue; }
                var i = new FileInfo(Path.Combine(racine, rel.Replace('/', '\\')));
                entrees.Add(new Entree { Rel = rel, Origine = i.FullName, Taille = i.Length, ModifieUtc = i.LastWriteTimeUtc });
                vus.Add(rel);
            }
            // (Ce qui reste à la racine et dans le dossier, pour le compte rendu.)
            try
            {
                foreach (string f in Directory.GetFiles(racine)) { string n = Path.GetFileName(f); if (!vus.Contains(n) && !string.Equals(n, Appli.NomExe, StringComparison.OrdinalIgnoreCase)) bilan.NonRepris.Add(n); }
                foreach (string d in Directory.GetDirectories(racine)) { string n = Path.GetFileName(d); if (!string.Equals(n, "jeu", StringComparison.OrdinalIgnoreCase) && !string.Equals(n, "outil", StringComparison.OrdinalIgnoreCase)) bilan.NonRepris.Add(n + "\\"); }
                foreach (string d in new[] { "outil\\code-source", "outil\\code-source-original" }) if (Directory.Exists(Path.Combine(racine, d))) bilan.NonRepris.Add(d + "\\");
            }
            catch { }

            // 2. Ce que le paquet porte en plus, pour qu'aucun PC n'ait rien à installer.
            // Les deux fichiers du Visual C++ dont victory.exe a besoin, à côté de lui.
            foreach (string dll in new[] { "vcruntime140.dll", "vcruntime140_1.dll" })
            {
                string rel = "outil/" + dll;
                if (vus.Contains(rel)) continue;
                string sys = Path.Combine(Environment.SystemDirectory, dll);
                if (File.Exists(sys))
                {
                    var i = new FileInfo(sys);
                    entrees.Add(new Entree { Rel = rel, Origine = sys, Taille = i.Length, ModifieUtc = i.LastWriteTimeUtc });
                    vus.Add(rel);
                    bilan.Ajouts.Add(rel + " (pris dans " + Environment.SystemDirectory + ")");
                }
                else bilan.Erreurs.Add(dll + " est introuvable dans " + Environment.SystemDirectory + " : le paquet ne le portera pas.");
            }
            // Les fichiers DLSS de NVIDIA : l'outil les trouve aussi dans outil\nvidia-sdk.
            if (!Directory.Exists(Path.Combine(racine, "outil", "nvidia-sdk")))
            {
                string sdk = Path.Combine(Chemins.DonneesOutil, "nvidia-sdk");
                if (Directory.Exists(sdk))
                {
                    int n = 0;
                    foreach (string f in Directory.GetFiles(sdk, "*", SearchOption.AllDirectories))
                    {
                        string rel = "outil/nvidia-sdk/" + f.Substring(sdk.Length).TrimStart('\\').Replace('\\', '/');
                        if (Manifeste.CheminSur(rel) == null || vus.Contains(rel)) continue;
                        var i = new FileInfo(f);
                        entrees.Add(new Entree { Rel = rel, Origine = f, Taille = i.Length, ModifieUtc = i.LastWriteTimeUtc });
                        vus.Add(rel);
                        n++;
                    }
                    if (n > 0) bilan.Ajouts.Add("outil/nvidia-sdk (" + n + " fichiers pris dans " + sdk + ")");
                }
            }
            // Le pont de l'application, et la configuration requise si l'installation n'en a pas.
            byte[] pont = Ressource("lanceur-app.ps1");
            if (pont != null)
            {
                Entree existant = entrees.FirstOrDefault(e => string.Equals(e.Rel, "outil/lanceur-app.ps1", StringComparison.OrdinalIgnoreCase));
                int versionLa = existant != null ? VersionPont(File.ReadAllText(existant.Origine)) : -1;
                if (versionLa < VersionPont(Encoding.ASCII.GetString(pont)))
                {
                    if (existant != null) entrees.Remove(existant);
                    entrees.Add(new Entree { Rel = "outil/lanceur-app.ps1", Contenu = pont, Taille = pont.Length });
                    bilan.Ajouts.Add("outil/lanceur-app.ps1 (fourni par ce launcher" + (existant != null ? ", plus récent que celui de l'installation" : "") + ")");
                }
            }
            byte[] config = Ressource("configuration-requise.json");
            if (config != null && !vus.Contains("outil/configuration-requise.json"))
            {
                entrees.Add(new Entree { Rel = "outil/configuration-requise.json", Contenu = config, Taille = config.Length });
                bilan.Ajouts.Add("outil/configuration-requise.json (valeurs provisoires fournies par ce launcher)");
            }
            entrees.Sort((a, b) => string.Compare(a.Rel, b.Rel, StringComparison.OrdinalIgnoreCase));
            return entrees;
        }

        public static BilanPreparation PreparerSource(OptionsPreparation o, Suivi suivi, CancellationToken arret)
        {
            var bilan = new BilanPreparation();
            var sw = Stopwatch.StartNew();
            string racine = Chemins.Propre(o.Installation);
            string dossier = Chemins.Propre(o.Source);
            var source = new SourceDossier(dossier);
            Journal.Info("Préparation d'une source : de " + racine + " vers " + dossier);
            try
            {
                // (1.5.3, décision I, revue M2 : jamais une source préparée sur un autre PC, même par la ligne de commande.)
                if (!EntrePc.Permis && EntrePc.DUnAutrePc(dossier)) throw new InvalidOperationException("Ce dossier est sur un autre PC : la source n'y est pas préparée (ce launcher ne donne rien à un autre PC).");
                if (!EstUneInstallation(racine)) throw new InvalidOperationException("« " + racine + " » n'est pas une installation de HNH build (ni outil\\victory.exe, ni dossier jeu).");
                if (Chemins.Memes(racine, dossier) || (dossier + "\\").StartsWith(racine + "\\", StringComparison.OrdinalIgnoreCase))
                    throw new InvalidOperationException("La source ne peut pas être dans le dossier d'installation lui-même : choisis un autre dossier (clé USB, disque externe, dossier réseau).");
                if ((racine + "\\").StartsWith(dossier + "\\", StringComparison.OrdinalIgnoreCase))
                    throw new InvalidOperationException("Le dossier d'installation ne peut pas être dans la source : choisis un autre dossier.");
                Directory.CreateDirectory(source.DossierFichiers);

                // 1-2. Ce qui part dans la source.
                if (suivi != null) { suivi.Commencer("Inventaire de l'installation", 0, 0); }
                List<Entree> entrees = Inventaire(racine, bilan, arret);

                // 3. Ce que la source a déjà : son manifeste (mis de côté tant que la préparation
                // n'est pas finie, pour qu'il ne mente jamais) et la liste d'une préparation interrompue.
                var connus = new Dictionary<string, FichierManifeste>(StringComparer.OrdinalIgnoreCase);
                string precedent = source.CheminManifeste + ".precedent";
                string etiquettePrecedente = "";
                if (File.Exists(source.CheminManifeste))
                {
                    if (File.Exists(precedent)) File.Delete(precedent);
                    File.Move(source.CheminManifeste, precedent);
                }
                if (File.Exists(precedent))
                {
                    try
                    {
                        Manifeste ancien = Manifeste.Lire(File.ReadAllText(precedent, Encoding.UTF8));
                        etiquettePrecedente = ancien.VersionJeu;
                        foreach (FichierManifeste f in ancien.Fichiers) if (!f.VersDonnees) connus[f.Chemin] = f;
                    }
                    catch (Exception e) { Journal.Erreur("Ancien manifeste de la source illisible : tout sera relu", e); }
                }
                string enCours = Path.Combine(dossier, "hnh-source.en-cours.txt");
                if (File.Exists(enCours))
                {
                    foreach (string l in File.ReadAllLines(enCours, Encoding.UTF8))
                    {
                        string[] p = l.Split('|');
                        long t, d;
                        if (p.Length == 4 && long.TryParse(p[1], out t) && long.TryParse(p[2], out d) && Manifeste.ShaValide(p[3]))
                            connus[p[0]] = new FichierManifeste { Chemin = p[0], Taille = t, ModifieUtc = new DateTime(d, DateTimeKind.Utc), Sha256 = p[3] };
                    }
                }

                // 4. Ce qui est à copier, et la place qu'il faut.
                var aCopier = new List<Entree>();
                foreach (Entree e in entrees)
                {
                    if (e.Contenu != null) continue;
                    string dest = Path.Combine(source.DossierFichiers, e.Rel.Replace('/', '\\'));
                    FichierManifeste c;
                    var i = new FileInfo(dest);
                    if (i.Exists && i.Length == e.Taille && DatesEgales(i.LastWriteTimeUtc, e.ModifieUtc) && connus.TryGetValue(e.Rel, out c) && c.Taille == e.Taille && DatesEgales(c.ModifieUtc, e.ModifieUtc))
                    {
                        e.Sha = c.Sha256;
                        bilan.Gardes++;
                    }
                    else { e.Copie = true; aCopier.Add(e); }
                }
                long octetsACopier = aCopier.Sum(e => Math.Max(0, e.Taille - Copie.ReprisePossible(Path.Combine(source.DossierFichiers, e.Rel.Replace('/', '\\')), e.Taille)));
                long libre = PlaceLibre(dossier);
                if (libre >= 0 && libre < octetsACopier + MargeSource)
                    throw new InvalidOperationException("Il manque " + Texte.Taille(octetsACopier + MargeSource - libre) + " sur " + Chemins.Volume(dossier) + " : il faut " + Texte.Taille(octetsACopier + MargeSource)
                        + " (" + Texte.Taille(octetsACopier) + " à copier, 1 Go de marge) et il reste " + Texte.Taille(libre) + ". Rien n'a été copié.");
                try
                {
                    string format = new DriveInfo(Path.GetPathRoot(dossier)).DriveFormat;
                    Entree gros = aCopier.FirstOrDefault(e => e.Taille >= 4294967295L);
                    if (gros != null && string.Equals(format, "FAT32", StringComparison.OrdinalIgnoreCase))
                        throw new InvalidOperationException("Ce disque est formaté en FAT32 : il ne peut pas contenir un fichier de plus de 4 Go (" + gros.Rel + " : " + Texte.Taille(gros.Taille) + "). Reformate-le en exFAT ou en NTFS, puis recommence.");
                }
                catch (ArgumentException) { }
                catch (IOException) { }

                // 5. La copie, qui se reprend comme une installation.
                if (suivi != null) suivi.Commencer("Copie vers la source", aCopier.Sum(e => e.Taille), aCopier.Count);
                foreach (Entree e in aCopier.OrderBy(x => x.Taille))
                {
                    arret.ThrowIfCancellationRequested();
                    if (suivi != null) suivi.Courant = e.Rel;
                    string dest = Path.Combine(source.DossierFichiers, e.Rel.Replace('/', '\\'));
                    string origine = e.Origine;
                    ResultatCopie r = Copie.Copier(pos =>
                    {
                        var f = new FileStream(origine, FileMode.Open, FileAccess.Read, FileShare.Read, 4096, FileOptions.SequentialScan);
                        if (pos > 0) f.Seek(pos, SeekOrigin.Begin);
                        return f;
                    }, dest, e.Taille, null, e.ModifieUtc, suivi, arret);
                    if (r.Annule) throw new OperationCanceledException();
                    if (!r.Reussi) { bilan.Erreurs.Add(e.Rel + " : " + r.Erreur); Journal.Erreur("Copie vers la source impossible : " + e.Rel + " : " + r.Erreur); continue; }
                    // (Le fichier d'origine n'a pas dû changer pendant sa copie.)
                    var apres = new FileInfo(origine);
                    if (apres.Length != e.Taille || apres.LastWriteTimeUtc != e.ModifieUtc) { bilan.Erreurs.Add(e.Rel + " : le fichier a changé pendant sa copie ; relance la préparation."); continue; }
                    e.Sha = r.Sha256;
                    bilan.Copies++;
                    bilan.OctetsCopies += r.OctetsEcrits;
                    File.AppendAllText(enCours, e.Rel + "|" + e.Taille + "|" + e.ModifieUtc.Ticks + "|" + e.Sha + "\r\n", Encoding.UTF8);
                    Journal.Info("Vers la source : " + e.Rel + " (" + Texte.Taille(e.Taille) + " en " + r.Secondes.ToString("0.0", Texte.Fr) + " s" + (r.OctetsRepris > 0 ? ", repris à " + Texte.Taille(r.OctetsRepris) : "") + ")");
                    if (suivi != null) suivi.FichierFait();
                }
                // Les fichiers fournis par le launcher : écrits s'ils manquent ou diffèrent.
                foreach (Entree e in entrees)
                {
                    if (e.Contenu == null) continue;
                    string dest = Path.Combine(source.DossierFichiers, e.Rel.Replace('/', '\\'));
                    e.Sha = Hachage.Octets(e.Contenu);
                    bool pareil = false;
                    if (File.Exists(dest) && new FileInfo(dest).Length == e.Taille) pareil = Hachage.Fichier(dest, null, arret) == e.Sha;
                    if (!pareil)
                    {
                        Directory.CreateDirectory(Path.GetDirectoryName(dest));
                        File.WriteAllBytes(dest + ".tmp", e.Contenu);
                        Natif.Remplacer(dest + ".tmp", dest);
                        e.Copie = true;
                        bilan.Copies++;
                    }
                    e.ModifieUtc = new FileInfo(dest).LastWriteTimeUtc;
                }
                if (bilan.Erreurs.Count > 0 && entrees.Any(e => e.Sha == null))
                    throw new InvalidOperationException("Certains fichiers n'ont pas pu être copiés : le manifeste n'est pas écrit, la source reste « en préparation ». Corrige puis relance : ce qui est fait est gardé.");

                // 6. Relecture de la source : ce qui est sur la clé est bien ce qui a été lu ici.
                var aRelire = entrees.Where(e => e.Contenu == null && (o.ToutRelire || (o.RelireApres && e.Copie))).ToList();
                if (aRelire.Count > 0)
                {
                    if (suivi != null) suivi.Commencer("Relecture de la source", aRelire.Sum(e => e.Taille), aRelire.Count);
                    var fautes = new List<string>();
                    Hachage.Plusieurs(aRelire, e => Path.Combine(source.DossierFichiers, e.Rel.Replace('/', '\\')), LecturesEnsemble(dossier), (e, sha, faute) =>
                    {
                        if (faute != null) lock (fautes) fautes.Add(e.Rel + " : illisible dans la source (" + faute.Message + ")");
                        else if (sha != e.Sha) lock (fautes) fautes.Add(e.Rel + " : la copie dans la source n'est pas identique à l'original");
                    }, suivi, arret);
                    bilan.Relus = aRelire.Count;
                    if (fautes.Count > 0)
                    {
                        foreach (string f in fautes)
                        {
                            bilan.Erreurs.Add(f);
                            // (La copie fautive est retirée : la prochaine préparation la refera.)
                            string rel = f.Substring(0, f.IndexOf(" : ", StringComparison.Ordinal));
                            try { File.Delete(Path.Combine(source.DossierFichiers, rel.Replace('/', '\\'))); } catch { }
                        }
                        throw new InvalidOperationException("La relecture de la source a trouvé " + fautes.Count + " fichier(s) mal copié(s) (clé ou disque douteux ?). Ils ont été retirés ; relance la préparation.");
                    }
                }

                // 7. Le launcher lui-même, pour qu'un PC neuf démarre depuis la source.
                var m = new Manifeste();
                m.Date = DateTime.UtcNow.ToString("yyyy-MM-ddTHH:mm:ssZ");
                m.GenerePar = Appli.Nom + " " + Appli.VersionTexte;
                string monExe = Chemins.Exe;
                string exeSource = Path.Combine(dossier, Appli.NomExe);
                string maVersion = VersionExe(monExe);
                string versionSource = File.Exists(exeSource) ? VersionExe(exeSource) : "";
                if (!Chemins.Memes(monExe, exeSource))
                {
                    if (versionSource.Length > 0 && Appli.Comparer(versionSource, maVersion) > 0)
                        bilan.Ajouts.Add(Appli.NomExe + " : la source a déjà une version plus récente (" + versionSource + " contre " + maVersion + " ici), gardée");
                    else if (!File.Exists(exeSource) || Hachage.Fichier(exeSource, null, arret) != Hachage.Fichier(monExe, null, arret))
                    {
                        File.Copy(monExe, exeSource + ".tmp", true);
                        Natif.Remplacer(exeSource + ".tmp", exeSource);
                        Journal.Info("Launcher copié dans la source : version " + maVersion);
                    }
                }
                m.LauncherVersion = VersionExe(exeSource);
                m.LauncherTaille = new FileInfo(exeSource).Length;
                m.LauncherSha256 = Hachage.Fichier(exeSource, null, arret);

                // 8. Le manifeste, écrit en dernier, sous un nom provisoire puis renommé.
                m.VersionOutil = VersionOutil(racine);
                long tailleJeu = entrees.Where(e => e.Partie == "jeu").Sum(e => e.Taille);
                int nombreJeu = entrees.Count(e => e.Partie == "jeu");
                m.VersionJeu = !string.IsNullOrWhiteSpace(o.EtiquetteJeu) ? o.EtiquetteJeu.Trim()
                    : (etiquettePrecedente.Length > 0 && !etiquettePrecedente.Contains(" fichiers, ") ? etiquettePrecedente : nombreJeu + " fichiers, " + Texte.Taille(tailleJeu));
                foreach (Entree e in entrees)
                    m.Fichiers.Add(new FichierManifeste { Chemin = e.Rel, Taille = e.Taille, Sha256 = e.Sha, ModifieUtc = e.ModifieUtc, Racine = Manifeste.RacineInstallation, Partie = e.Partie });
                string texte = m.Ecrire();
                Manifeste.Lire(texte);   // (relu avant d'être posé : jamais un manifeste que le launcher refuserait)
                string tmp = source.CheminManifeste + ".tmp";
                using (var flux = new FileStream(tmp, FileMode.Create, FileAccess.Write, FileShare.None))
                {
                    byte[] oct = new UTF8Encoding(false).GetBytes(texte);
                    flux.Write(oct, 0, oct.Length);
                    flux.Flush(true);
                }
                Natif.Remplacer(tmp, source.CheminManifeste);
                try { File.Delete(precedent); } catch { }
                try { File.Delete(enCours); } catch { }
                bilan.Manifeste = m;

                // 9. Ce que la source garde et qui ne sert plus (signalé, jamais supprimé).
                var listes = new HashSet<string>(m.Fichiers.Select(f => f.Chemin), StringComparer.OrdinalIgnoreCase);
                foreach (string f in Directory.GetFiles(source.DossierFichiers, "*", SearchOption.AllDirectories))
                {
                    string rel = f.Substring(source.DossierFichiers.Length).TrimStart('\\').Replace('\\', '/');
                    if (!listes.Contains(rel)) bilan.EnTrop.Add(rel);
                }
                bilan.Reussi = true;
                bilan.Message = "Source prête : " + m.Fichiers.Count + " fichiers, " + Texte.Taille(m.TailleTotale) + " (outil " + m.VersionOutil + "). " + bilan.Copies + " copié(s), " + bilan.Gardes + " déjà à jour.";
            }
            catch (OperationCanceledException)
            {
                bilan.Annule = true;
                bilan.Message = "Préparation arrêtée. La source n'a pas de manifeste tant qu'elle n'est pas finie : relance « Préparer une source », la copie reprendra où elle en était.";
            }
            catch (InvalidOperationException e) { bilan.Message = e.Message; }
            catch (IOException e) { bilan.Message = "La préparation s'est arrêtée : " + e.Message; Journal.Erreur("Préparation de la source", e); }
            catch (UnauthorizedAccessException e) { bilan.Message = "La préparation s'est arrêtée : " + e.Message; Journal.Erreur("Préparation de la source", e); }
            bilan.Secondes = sw.Elapsed.TotalSeconds;
            Journal.Info("Préparation de la source : " + (bilan.Reussi ? "faite" : "non faite") + " en " + Texte.Duree(bilan.Secondes) + ". " + bilan.Message);
            foreach (string e in bilan.Erreurs) Journal.Erreur("Préparation de la source : " + e);
            return bilan;
        }

        // La version d'un exemplaire du launcher (« 1.0.0 »), lue sans le charger ; « » si elle ne se lit pas.
        public static string VersionExe(string exe)
        {
            try
            {
                Version v = AssemblyName.GetAssemblyName(exe).Version;
                return v.Major + "." + v.Minor + "." + Math.Max(0, v.Build);
            }
            catch { return ""; }
        }
    }
}
