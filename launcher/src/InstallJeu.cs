// HNH Launcher : l'installation en un clic, la partie « jeu » (étapes 1 à 3 du point 6.7).
//
// Les règles du projet, mot pour mot :
//   « Le jeu ne se télécharge jamais depuis Internet. »
//   « Le fichier d'origine choisi n'est jamais modifié ni supprimé. »
// Et la règle 22 de CLAUDE.md : le jeu ne passe jamais par le réseau (chacun l'installe lui-même
// sur chaque PC). D'où :
//  - aucune adresse Internet, aucun dossier du réseau (\\PC\partage, lecteur réseau), aucun
//    fichier qui n'est pas vraiment sur ce PC (OneDrive : le lire le ferait venir d'Internet) ;
//  - l'original n'est ouvert qu'en lecture (FileShare.Read : personne ne l'écrit pendant la copie),
//    jamais renommé, jamais déplacé, jamais effacé ; il est relu avant et après (taille, date) ;
//  - un dossier « jeu » qui n'a pas été copié par cet assistant n'est jamais touché.
// La copie : fichier par fichier pour un dossier ou un disque externe (Copie.Copier : fichier
// « .partiel », empreinte SHA-256 calculée pendant la lecture, reprise au dernier multiple de
// 64 Mo vidé sur le disque) ; pour une archive .zip, .7z ou .rar, tar.exe de Windows (bsdtar,
// libarchive), dans <installation>\.hnh-extraction, une entrée finie n'étant notée qu'une fois
// sa ligne « x nom » terminée et le fichier vidé sur le disque. Après une coupure, ce qui n'est
// pas noté est refait, le reste est gardé.
// Aucune liste d'empreintes du jeu n'est rangée dans le launcher (décision du 12 déc. 2026) :
// l'empreinte SHA-256 compare seulement la copie à l'original (dossier : calculée en lisant
// l'original, puis relue sur le disque d'arrivée ; archive : tar contrôle le CRC de chaque entrée,
// puis l'empreinte de ce qui est extrait est notée pour les contrôles suivants).
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Xml;

namespace Hnh
{
    enum GenreSource { Dossier, DisqueExterne, Archive, Reseau }

    // Une raison que l'utilisateur comprend, et ce qu'il peut faire.
    sealed class InstallRefusee : Exception
    {
        public readonly string Conseil;
        public InstallRefusee(string message, string conseil = "") : base(message) { Conseil = conseil ?? ""; }
    }

    sealed class FichierJeu
    {
        public string Chemin;        // relatif à la racine du jeu, barres obliques
        public long Taille;
        public string Sha256 = "";   // « » : pas encore calculée
        public DateTime ModifieUtc;  // dossier : la date de l'original
        public bool Relu;            // relu sur le disque d'installation et trouvé conforme
        public string Cle { get { return Chemin.ToLowerInvariant(); } }
    }

    sealed class SourceJeu
    {
        public string Choisi = "";       // ce que l'utilisateur a choisi
        public GenreSource Genre;
        public string Racine = "";       // dossier : la racine du jeu ; archive : le fichier
        public string Prefixe = "";      // archive : le dossier du jeu dans l'archive (« » ou « GTA6/ »)
        public string Version = "";      // lue dans MicrosoftGame.Config
        public string Executable = "";   // idem
        public InfoDisque Disque = new InfoDisque();
        public SourceReseau Reseau;      // réseau : le partage du launcher d'un autre PC (jamais écrit dans le journal)
        public long TailleArchive;
        public DateTime DateArchive;
        public string Remarque = "";     // dite à l'écran (plusieurs jeux trouvés, fichiers en plus...)
        public readonly List<FichierJeu> Fichiers = new List<FichierJeu>();

        public long Taille { get { long t = 0; foreach (FichierJeu f in Fichiers) t += f.Taille; return t; } }
        public bool EstArchive { get { return Genre == GenreSource.Archive; } }
        public bool EstReseau { get { return Genre == GenreSource.Reseau; } }
        public bool EstFichiers { get { return !EstArchive && !EstReseau; } }   // un dossier de ce PC ou d'un disque branché

        public string GenreTexte { get { return Genre == GenreSource.Archive ? "archive" : Genre == GenreSource.DisqueExterne ? "disque-externe" : Genre == GenreSource.Reseau ? "reseau" : "dossier"; } }

        // Ce qui ne change pas d'un essai à l'autre pour le même jeu, même si le disque change de lettre.
        public string Identite
        {
            get { return (EstArchive ? "archive" : EstReseau ? "reseau" : "dossier") + "|" + Version + "|" + Fichiers.Count + "|" + Taille + (EstArchive ? "|" + TailleArchive : ""); }
        }

        public string Phrase
        {
            get
            {
                string quoi = Genre == GenreSource.Archive ? "l'archive " + Racine : Genre == GenreSource.DisqueExterne ? "le disque externe (" + Racine + ")"
                    : Genre == GenreSource.Reseau ? "le PC " + AdresseReseau.Nom(Racine) + " (réseau de la maison)" : "le dossier " + Racine;
                return quoi + " : jeu " + Version + ", " + Texte.Pluriel(Fichiers.Count, "fichier", "fichiers") + ", " + Texte.Taille(Taille);
            }
        }
    }

    // tar.exe de Windows (bsdtar 3.8.9, libarchive 3.8.9 sur ce PC le 12 déc. 2026 : .zip, .7z, .rar).
    // Il est lancé sans fenêtre ; ses noms de fichiers arrivent dans la page de code ANSI de Windows.
    static class Tar
    {
        // (Remplaçable pendant un essai.)
        public static string ExeEssai;

        public static string Exe { get { return ExeEssai ?? Path.Combine(Environment.SystemDirectory, "tar.exe"); } }

        public sealed class Entree
        {
            public string Nom;       // tel que tar le donne (barres obliques)
            public long Taille;
            public bool Dossier;
            public bool Lien;
        }

        public sealed class Resultat
        {
            public int Code = -1;
            public string Erreurs = "";
            public bool Annule;
        }

        // Un argument pour la ligne de commande (règles du C de Microsoft, que suit tar.exe).
        public static string Arg(string s)
        {
            if (s.Length > 0 && s.IndexOfAny(new[] { ' ', '\t', '"' }) < 0) return s;
            var sb = new StringBuilder("\"");
            int barres = 0;
            foreach (char c in s)
            {
                if (c == '\\') { barres++; continue; }
                if (c == '"') { sb.Append('\\', barres * 2 + 1).Append('"'); barres = 0; continue; }
                sb.Append('\\', barres).Append(c);
                barres = 0;
            }
            sb.Append('\\', barres * 2).Append('"');
            return sb.ToString();
        }

        // Vrai si ce texte passe tel quel par la page de code de Windows (ce que lit tar.exe).
        public static bool PasseEnAnsi(string s)
        {
            try
            {
                Encoding e = Encoding.GetEncoding(Encoding.Default.CodePage, EncoderFallback.ExceptionFallback, DecoderFallback.ExceptionFallback);
                return e.GetString(e.GetBytes(s)) == s;
            }
            catch { return false; }
        }

        static Process Demarrer(string arguments)
        {
            var psi = new ProcessStartInfo(Exe, arguments)
            {
                UseShellExecute = false, CreateNoWindow = true, WindowStyle = ProcessWindowStyle.Hidden,
                RedirectStandardOutput = true, RedirectStandardError = true, RedirectStandardInput = true
            };
            Process p = Process.Start(psi);
            try { p.StandardInput.Close(); } catch { }
            return p;
        }

        static void Arreter(Process p)
        {
            try { if (!p.HasExited) p.Kill(); } catch { }
            try { p.WaitForExit(10000); } catch { }
        }

        static readonly Regex ligneListe = new Regex(
            @"^(?<mode>[-dlbcpsh?])[-rwxsStTlL?]{9}\S*\s+\d+\s+\S+\s+\S+\s+(?<taille>\d+)\s+\S+\s+\d{1,2}\s+(?:\d{1,2}:\d{2}|\d{4})\s(?<nom>.+)$",
            RegexOptions.CultureInvariant);

        // Ce que dit tar quand il refuse, traduit pour l'utilisateur.
        public static InstallRefusee Refus(string archive, string erreurs)
        {
            string e = (erreurs ?? "").Trim();
            string bas = e.ToLowerInvariant();
            string nom = Path.GetFileName(archive);
            if (bas.Contains("encrypt") || bas.Contains("passphrase") || bas.Contains("password"))
                return new InstallRefusee("L'archive « " + nom + " » est protégée par un mot de passe : le launcher ne sait pas l'ouvrir.",
                    "Extrais-la d'abord avec le programme qui l'a créée, puis choisis le dossier extrait.");
            if (bas.Contains("multi-volume") || bas.Contains("multivolume") || bas.Contains("multi volume"))
                return new InstallRefusee("L'archive « " + nom + " » est en plusieurs morceaux : le launcher ne sait pas les recoller.",
                    "Extrais-la d'abord avec le programme qui l'a créée, puis choisis le dossier extrait.");
            if (bas.Contains("unrecognized archive format") || bas.Contains("not a") || bas.Contains("truncated") || bas.Contains("damaged") || bas.Contains("crc"))
                return new InstallRefusee("L'archive « " + nom + " » est abîmée ou n'est pas une archive .zip, .7z ou .rar lisible (" + PremiereLigne(e) + ").",
                    "Recopie l'archive depuis l'original, puis réessaie.");
            return new InstallRefusee("tar.exe de Windows n'a pas pu lire l'archive « " + nom + " » (" + PremiereLigne(e) + ").", "Recopie l'archive depuis l'original, ou extrais-la d'abord et choisis le dossier.");
        }

        static string PremiereLigne(string s)
        {
            string l = (s ?? "").Split('\n').Select(x => x.Trim()).FirstOrDefault(x => x.Length > 0) ?? "";
            if (l.StartsWith("tar.exe:", StringComparison.OrdinalIgnoreCase)) l = l.Substring(8).Trim();
            return l.Length > 160 ? l.Substring(0, 160) + "…" : l;
        }

        // tar -tvf : toutes les entrées de l'archive (noms, tailles).
        public static List<Entree> Lister(string archive, CancellationToken arret)
        {
            if (!File.Exists(Exe)) throw new InstallRefusee("Windows n'a pas tar.exe sur ce PC (" + Exe + ") : le launcher ne peut pas ouvrir d'archive.",
                "Extrais l'archive d'abord (clic droit, « Extraire tout… » pour un .zip), puis choisis le dossier extrait.");
            var l = new List<Entree>();
            using (Process p = Demarrer("-tvf " + Arg(archive)))
            using (arret.Register(() => Arreter(p)))
            {
                var erreurs = p.StandardError.BaseStream;
                var tacheErreurs = System.Threading.Tasks.Task.Run(() => { var m = new MemoryStream(); erreurs.CopyTo(m); return Encoding.Default.GetString(m.ToArray()); });
                using (var r = new StreamReader(p.StandardOutput.BaseStream, Encoding.Default))
                {
                    string ligne;
                    while ((ligne = r.ReadLine()) != null)
                    {
                        Match m = ligneListe.Match(ligne);
                        if (!m.Success) continue;
                        string nom = m.Groups["nom"].Value;
                        char mode = m.Groups["mode"].Value[0];
                        var e = new Entree { Nom = nom, Taille = long.Parse(m.Groups["taille"].Value), Dossier = mode == 'd' || nom.EndsWith("/", StringComparison.Ordinal), Lien = mode == 'l' || mode == 'h' };
                        if (e.Lien) { int fleche = nom.IndexOf(" -> ", StringComparison.Ordinal); if (fleche < 0) fleche = nom.IndexOf(" link to ", StringComparison.Ordinal); if (fleche > 0) e.Nom = nom.Substring(0, fleche); }
                        l.Add(e);
                    }
                }
                p.WaitForExit();
                string err = tacheErreurs.Result;
                arret.ThrowIfCancellationRequested();
                if (p.ExitCode != 0 || l.Count == 0) throw Refus(archive, err.Length > 0 ? err : "aucune entrée");
            }
            return l;
        }

        // tar -xOf archive entrée : le contenu d'un petit fichier de l'archive (au plus « max » octets).
        public static byte[] LireEntree(string archive, string entree, int max, CancellationToken arret)
        {
            using (Process p = Demarrer("-xOf " + Arg(archive) + " " + Arg(entree)))
            using (arret.Register(() => Arreter(p)))
            {
                var tacheErreurs = System.Threading.Tasks.Task.Run(() => { var m = new MemoryStream(); p.StandardError.BaseStream.CopyTo(m); return Encoding.Default.GetString(m.ToArray()); });
                var sortie = new MemoryStream();
                byte[] t = new byte[65536];
                int n;
                while ((n = p.StandardOutput.BaseStream.Read(t, 0, t.Length)) > 0)
                {
                    sortie.Write(t, 0, n);
                    if (sortie.Length > max) { Arreter(p); throw new InstallRefusee("« " + entree + " » est trop grand dans l'archive (plus de " + Texte.Taille(max) + ") : ce n'est pas le fichier attendu."); }
                }
                p.WaitForExit();
                string err = tacheErreurs.Result;
                arret.ThrowIfCancellationRequested();
                if (p.ExitCode != 0) throw Refus(archive, err);
                return sortie.ToArray();
            }
        }

        // tar -xvkf archive -C dossier [motif] : -k garde ce qui est déjà là (ce qui est fini) ; -v dit
        // « x nom » avant d'écrire une entrée et ne finit la ligne qu'une fois l'entrée écrite et
        // fermée. Seules les lignes finies sont rendues à « fini » ; « x nom: erreur » va à « echec ».
        public static Resultat Extraire(string archive, string dossier, string motif, Action<string> enCours, Action<string, string> fini, CancellationToken arret)
        {
            var r = new Resultat();
            string args = "-xvkf " + Arg(archive) + " -C " + Arg(dossier) + (string.IsNullOrEmpty(motif) ? "" : " " + Arg(motif));
            using (Process p = Demarrer(args))
            using (arret.Register(() => Arreter(p)))
            {
                var tacheSortie = System.Threading.Tasks.Task.Run(() => { var m = new MemoryStream(); p.StandardOutput.BaseStream.CopyTo(m); return m.Length; });
                var erreurs = new StringBuilder();
                var octets = new List<byte>();
                Stream s = p.StandardError.BaseStream;
                byte[] t = new byte[4096];
                int n;
                while ((n = s.Read(t, 0, t.Length)) > 0)
                {
                    for (int i = 0; i < n; i++)
                    {
                        if (t[i] != (byte)'\n') { octets.Add(t[i]); continue; }
                        string ligne = Encoding.Default.GetString(octets.ToArray()).TrimEnd('\r');
                        octets.Clear();
                        Ligne(ligne, fini, erreurs);
                    }
                    // (Le début d'une ligne sans sa fin : l'entrée en cours d'écriture.)
                    if (enCours != null && octets.Count > 2 && octets[0] == (byte)'x' && octets[1] == (byte)' ')
                        enCours(Encoding.Default.GetString(octets.ToArray(), 2, octets.Count - 2));
                }
                p.WaitForExit();
                try { tacheSortie.Wait(5000); } catch { }
                r.Annule = arret.IsCancellationRequested;
                // (Un reste sans fin de ligne : l'entrée qui s'écrivait quand tar s'est arrêté ; elle n'est pas finie.)
                if (octets.Count > 0 && !(octets[0] == (byte)'x' && octets.Count > 1 && octets[1] == (byte)' ')) erreurs.AppendLine(Encoding.Default.GetString(octets.ToArray()));
                r.Code = r.Annule ? -1 : p.ExitCode;
                r.Erreurs = erreurs.ToString();
            }
            return r;
        }

        // « x nom » : l'entrée est écrite. « x nom: message » : tar a quelque chose à dire sur elle (un nom de
        // fichier de Windows n'a jamais « : ») ; c'est à l'appelant de juger, d'après le fichier sur le disque.
        static void Ligne(string ligne, Action<string, string> fini, StringBuilder erreurs)
        {
            if (ligne.StartsWith("x ", StringComparison.Ordinal))
            {
                string reste = ligne.Substring(2);
                int deux = reste.IndexOf(": ", StringComparison.Ordinal);
                string nom = deux > 0 ? reste.Substring(0, deux) : reste;
                string message = deux > 0 ? reste.Substring(deux + 2) : "";
                if (message.Length > 0) erreurs.AppendLine(reste);
                if (!nom.EndsWith("/", StringComparison.Ordinal)) fini(nom, message);
                return;
            }
            if (ligne.Trim().Length > 0) erreurs.AppendLine(ligne);
        }
    }

    sealed class Lecteur
    {
        public string Racine;        // « D:\ »
        public long Libre;
        public string Format = "";   // NTFS, exFAT, FAT32...
        public InfoDisque Disque = new InfoDisque();
        public bool Amovible;        // clé USB, carte SD
    }

    sealed class ChoixDestination
    {
        public string Dossier = "";
        public Lecteur Lecteur;
        public long Besoin;
        public string Phrase = "";
    }

    static class InstallJeu
    {
        public const string NomConfig = "MicrosoftGame.Config";
        public const string Extraction = ".hnh-extraction";
        public const string DossierJeu = "jeu";
        // Les versions du jeu que notre VODKA connaît (MicrosoftGame.Config, Identity Version).
        public static readonly string[] VersionsPrises = { "1.0.2.1" };
        public const long MargeInstallation = 3L * 1024 * 1024 * 1024;
        // Le cache de VODKA (code traduit, pipelines, shaders) : 5 638 889 981 octets mesurés le
        // 12 déc. 2026 (outil\hnh-vodka\cache, après une partie en 2560x1440) ; 8 Go : estimation
        // pour les trois images.
        public const long MargeCache = 8L * 1024 * 1024 * 1024;
        const int ProfondeurMax = 3, DossiersMax = 4000;

        // (Remplaçables pendant un essai.)
        public static Func<List<Lecteur>> LecteursEssai;
        public static Func<string, long> PlaceLibreEssai;
        public static Action<string, long> PointDeControle;   // (fichier, octets) pendant l'extraction

        static long PlaceLibre(string chemin) { return PlaceLibreEssai != null ? PlaceLibreEssai(chemin) : Chemins.PlaceLibre(chemin); }

        // ---------- Le chemin choisi ----------

        const uint DRIVE_UNKNOWN = 0, DRIVE_NO_ROOT_DIR = 1, DRIVE_REMOTE = 4;
        const int RecallOnOpen = 0x40000, RecallOnDataAccess = 0x400000, Offline = 0x1000;

        // null si on peut lire le jeu là ; sinon la raison (rien n'est ouvert pour le savoir).
        public static string RefusChemin(string chemin)
        {
            if (string.IsNullOrWhiteSpace(chemin)) return "Aucun fichier ni dossier n'est choisi.";
            string c = chemin.Trim().Trim('"');
            string bas = c.ToLowerInvariant();
            if (bas.Contains("://") || bas.StartsWith("http:", StringComparison.Ordinal) || bas.StartsWith("https:", StringComparison.Ordinal)
                || bas.StartsWith("ftp:", StringComparison.Ordinal) || bas.StartsWith("www.", StringComparison.Ordinal))
                return "« " + c + " » est une adresse Internet : le jeu ne se télécharge jamais depuis Internet.";
            if (c.StartsWith("\\\\", StringComparison.Ordinal) || c.StartsWith("//", StringComparison.Ordinal))
            {
                bool local = c.Length >= 6 && (c.StartsWith("\\\\?\\", StringComparison.Ordinal)) && char.IsLetter(c[4]) && c[5] == ':';
                if (!local) return "« " + c + " » est un dossier partagé du réseau : " + (EntrePc.Permis ? "le jeu ne passe que par le launcher (« Depuis le PC qui partage »), jamais par un dossier partagé." : "le jeu ne vient jamais d'un autre PC.");
                c = c.Substring(4);
            }
            if (c.Length < 3 || !char.IsLetter(c[0]) || c[1] != ':' || (c[2] != '\\' && c[2] != '/')) return "« " + c + " » n'est pas un chemin complet sur un disque de ce PC (par exemple E:\\GTA6).";
            uint type;
            try { type = Natif.GetDriveType(c.Substring(0, 3)); } catch { type = DRIVE_UNKNOWN; }
            if (type == DRIVE_REMOTE) return "Le lecteur " + c.Substring(0, 2) + " est un lecteur du réseau : " + (EntrePc.Permis ? "le jeu ne passe que par le launcher (« Depuis le PC qui partage »), jamais par un lecteur du réseau." : "le jeu ne vient jamais d'un autre PC.");
            if (type == DRIVE_NO_ROOT_DIR) return "Le lecteur " + c.Substring(0, 2) + " n'existe pas sur ce PC (disque débranché ?).";
            return null;
        }

        public static string ConseilReseau { get { return EntrePc.Permis ? "Choisis « Depuis le PC qui partage », ou un disque branché sur ce PC." : "Choisis un disque branché sur ce PC, une archive ou un dossier de ce PC."; } }
        public const string ConseilMaison = "Vérifie : le PC qui partage est allumé ; « HNH Launcher » y est ouvert, avec le partage en marche ; à la maison, ce PC est sur la même box ; à distance, Radmin VPN est connecté des deux côtés, au même réseau Radmin (et, sur le PC qui partage, « Partager aussi avec mes PC hors de la maison, par Radmin VPN » coché) ; le code est le bon. Puis clique « Réessayer » : ce qui est copié est gardé.";

        // Un fichier qui n'est pas vraiment sur ce PC (OneDrive et ses semblables) : le lire le ferait
        // venir d'Internet.
        static bool PasSurCePc(FileSystemInfo i)
        {
            int a = (int)i.Attributes;
            return (a & (RecallOnOpen | RecallOnDataAccess | Offline)) != 0;
        }

        public const string ConseilPasSurCePc = "Choisis une copie qui est vraiment sur ce PC ou sur un disque branché.";

        static bool EstArchive(string nom)
        {
            return nom.EndsWith(".zip", StringComparison.Ordinal) || nom.EndsWith(".7z", StringComparison.Ordinal) || nom.EndsWith(".rar", StringComparison.Ordinal);
        }

        // Un morceau d'archive en plusieurs volumes (jeu.7z.001, jeu.zip.001, jeu.part1.rar, jeu.r00, jeu.z01).
        public static bool EstMorceau(string chemin)
        {
            string nom = Path.GetFileName(chemin).ToLowerInvariant();
            if (Regex.IsMatch(nom, @"\.(7z|zip|rar)\.\d{3}$") || Regex.IsMatch(nom, @"\.part\d+\.rar$") || Regex.IsMatch(nom, @"\.(r|z)\d{2}$")) return true;
            if (nom.EndsWith(".rar", StringComparison.Ordinal) || nom.EndsWith(".zip", StringComparison.Ordinal))
            {
                string sans = Path.Combine(Path.GetDirectoryName(chemin) ?? "", Path.GetFileNameWithoutExtension(chemin));
                try { if (File.Exists(sans + (nom.EndsWith(".rar", StringComparison.Ordinal) ? ".r00" : ".z01"))) return true; } catch { }
            }
            return false;
        }

        // ---------- Étape 1 : est-ce le jeu, dans la bonne version ? Rien n'est écrit. ----------

        public static SourceJeu Examiner(string choisi, CancellationToken arret) { return Examiner(choisi, null, null, null, arret); }

        // « choisi » : un dossier, un fichier, ou « hnh://PC:port », le partage du launcher d'un autre PC (avec son code).
        public static SourceJeu Examiner(string choisi, string code, string ipConnue, Suivi suivi, CancellationToken arret)
        {
            if (AdresseReseau.Est(choisi)) return ExaminerReseau(choisi, code, ipConnue, suivi, arret);
            string refus = RefusChemin(choisi);
            if (refus != null) throw new InstallRefusee(refus, refus.Contains("Internet") || refus.Contains("réseau") ? ConseilReseau : "Choisis le dossier du jeu, ou son archive .zip, .7z ou .rar.");
            string p = Chemins.Propre(choisi);
            if (Directory.Exists(p)) return ExaminerDossier(p, p, arret);
            if (File.Exists(p))
            {
                string nom = Path.GetFileName(p).ToLowerInvariant();
                if (nom == NomConfig.ToLowerInvariant() || nom == "game_scarlett_master.exe") return ExaminerDossier(Path.GetDirectoryName(p), p, arret);
                if (EstMorceau(p)) throw new InstallRefusee("« " + Path.GetFileName(p) + " » est un morceau d'une archive en plusieurs parties : le launcher ne sait pas les recoller.",
                    "Extrais-la d'abord avec le programme qui l'a créée, puis choisis le dossier extrait.");
                if (EstArchive(nom)) return ExaminerArchive(p, arret);
                throw new InstallRefusee("« " + Path.GetFileName(p) + " » n'est ni le dossier du jeu, ni une archive .zip, .7z ou .rar.", "Choisis le dossier du jeu (celui qui contient MicrosoftGame.Config), ou son archive.");
            }
            throw new InstallRefusee("« " + p + " » est introuvable.", "Vérifie que le disque est bien branché, puis choisis à nouveau le jeu.");
        }

        // La version et le programme du jeu, lus dans MicrosoftGame.Config (XML, sans DTD).
        public static void LireConfig(byte[] octets, out string version, out string executable)
        {
            version = "";
            executable = "";
            var reglages = new XmlReaderSettings { DtdProcessing = DtdProcessing.Prohibit, XmlResolver = null, IgnoreComments = true };
            try
            {
                using (XmlReader x = XmlReader.Create(new MemoryStream(octets), reglages))
                {
                    while (x.Read())
                    {
                        if (x.NodeType != XmlNodeType.Element) continue;
                        if (x.LocalName == "Identity" && version.Length == 0) version = x.GetAttribute("Version") ?? "";
                        else if (x.LocalName == "Executable" && executable.Length == 0) executable = x.GetAttribute("Name") ?? "";
                    }
                }
            }
            catch (XmlException e) { throw new InstallRefusee("MicrosoftGame.Config est illisible (" + e.Message + ") : ce n'est pas le fichier du jeu, ou il est abîmé.", "Recopie le jeu depuis l'original."); }
        }

        static void ControlerVersion(SourceJeu s)
        {
            if (s.Version.Length == 0) throw new InstallRefusee("MicrosoftGame.Config ne dit pas la version du jeu : ce n'est pas le bon fichier.", "Choisis le dossier du jeu tel qu'il a été copié.");
            if (!VersionsPrises.Contains(s.Version))
                throw new InstallRefusee("Ce jeu est la version " + s.Version + " : HNH build ne marche qu'avec la version " + string.Join(" ou ", VersionsPrises) + ".",
                    "Il faut le jeu en version " + VersionsPrises[0] + ".");
            if (s.Executable.Length == 0 || Manifeste.CheminSur(s.Executable) == null) throw new InstallRefusee("MicrosoftGame.Config ne nomme pas le programme du jeu.", "Recopie le jeu depuis l'original.");
            if (!s.Fichiers.Any(f => string.Equals(f.Chemin, s.Executable.Replace('\\', '/'), StringComparison.OrdinalIgnoreCase)))
                throw new InstallRefusee("Le jeu est incomplet : il manque son programme (« " + s.Executable + " »).", "Recopie le jeu depuis l'original, en entier.");
        }

        static bool AIgnorer(DirectoryInfo d)
        {
            if ((d.Attributes & FileAttributes.ReparsePoint) != 0) return true;   // (jonctions : jamais suivies)
            string n = d.Name.ToLowerInvariant();
            return n == "$recycle.bin" || n == "system volume information" || n == ExtractionBas || n == "windows";
        }
        static readonly string ExtractionBas = Extraction.ToLowerInvariant();

        static SourceJeu ExaminerDossier(string dossier, string choisi, CancellationToken arret)
        {
            // La racine du jeu : là où est MicrosoftGame.Config, dans le dossier choisi ou au plus 3 niveaux plus bas.
            var trouves = new List<string>();
            var file = new Queue<KeyValuePair<string, int>>();
            file.Enqueue(new KeyValuePair<string, int>(dossier, 0));
            int vus = 0;
            while (file.Count > 0)
            {
                arret.ThrowIfCancellationRequested();
                var kv = file.Dequeue();
                if (++vus > DossiersMax) break;
                try
                {
                    if (File.Exists(Path.Combine(kv.Key, NomConfig))) { trouves.Add(kv.Key); continue; }
                    if (kv.Value >= ProfondeurMax) continue;
                    foreach (DirectoryInfo d in new DirectoryInfo(kv.Key).EnumerateDirectories().OrderBy(x => x.Name, StringComparer.OrdinalIgnoreCase))
                        if (!AIgnorer(d)) file.Enqueue(new KeyValuePair<string, int>(d.FullName, kv.Value + 1));
                }
                catch (UnauthorizedAccessException) { }
                catch (IOException) { }
            }
            if (trouves.Count == 0)
                throw new InstallRefusee("Le jeu n'est pas dans « " + dossier + " » : MicrosoftGame.Config n'y est pas" + (vus > DossiersMax ? " (dossier trop grand pour tout regarder)" : ", même 3 dossiers plus bas") + ".",
                    "Choisis le dossier du jeu (celui qui contient MicrosoftGame.Config et game_scarlett_master.exe), ou son archive.");
            SourceJeu meilleur = null;
            foreach (string racine in trouves)
            {
                var s = new SourceJeu { Choisi = choisi, Racine = Chemins.Propre(racine) };
                try
                {
                    LireConfig(File.ReadAllBytes(Path.Combine(racine, NomConfig)), out s.Version, out s.Executable);
                    if (!VersionsPrises.Contains(s.Version)) continue;
                    meilleur = s;
                    break;
                }
                catch (IOException) { }
                catch (UnauthorizedAccessException) { }
            }
            if (meilleur == null)
            {
                var s = new SourceJeu { Choisi = choisi, Racine = Chemins.Propre(trouves[0]) };
                try { LireConfig(File.ReadAllBytes(Path.Combine(trouves[0], NomConfig)), out s.Version, out s.Executable); }
                catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { throw new InstallRefusee("MicrosoftGame.Config ne se lit pas (" + e.Message + ").", "Vérifie le disque, puis réessaie."); }
                // (Version absente ou non prise : refusée ici. Prise : la première lecture avait échoué, celle-ci a marché.)
                if (!VersionsPrises.Contains(s.Version)) ControlerVersion(s);
                meilleur = s;
            }
            if (trouves.Count > 1) meilleur.Remarque = "Plusieurs jeux trouvés : celui de « " + meilleur.Racine + " » est pris.";

            // Les fichiers, leurs tailles et leurs dates ; aucun qui ne soit pas vraiment sur ce PC.
            var pile = new Stack<DirectoryInfo>();
            pile.Push(new DirectoryInfo(meilleur.Racine));
            while (pile.Count > 0)
            {
                arret.ThrowIfCancellationRequested();
                DirectoryInfo d = pile.Pop();
                FileInfo[] fichiers;
                DirectoryInfo[] dossiers;
                try { fichiers = d.GetFiles(); dossiers = d.GetDirectories(); }
                catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { throw new InstallRefusee("Le dossier « " + d.FullName + " » ne se lit pas (" + e.Message + ").", "Vérifie que le disque est bien branché, puis réessaie."); }
                foreach (FileInfo f in fichiers)
                {
                    if (PasSurCePc(f)) throw new InstallRefusee("« " + f.FullName + " » n'est pas vraiment sur ce PC (OneDrive ou un service semblable) : le lire le ferait venir d'Internet, et le jeu ne se télécharge jamais depuis Internet.", ConseilPasSurCePc);
                    string rel = f.FullName.Substring(meilleur.Racine.TrimEnd('\\').Length).TrimStart('\\').Replace('\\', '/');
                    if (Manifeste.CheminSur(rel) == null) throw new InstallRefusee("Un nom de fichier du jeu est refusé : « " + rel + " ».", "Recopie le jeu depuis l'original.");
                    meilleur.Fichiers.Add(new FichierJeu { Chemin = rel, Taille = f.Length, ModifieUtc = f.LastWriteTimeUtc });
                }
                foreach (DirectoryInfo s in dossiers) if (!AIgnorer(s)) pile.Push(s);
            }
            meilleur.Fichiers.Sort((a, b) => string.Compare(a.Chemin, b.Chemin, StringComparison.OrdinalIgnoreCase));
            meilleur.Disque = Disques.Pour(meilleur.Racine);
            uint type = 0;
            try { type = Natif.GetDriveType(Path.GetPathRoot(meilleur.Racine)); } catch { }
            meilleur.Genre = meilleur.Disque.Bus == "USB" || type == 2 ? GenreSource.DisqueExterne : GenreSource.Dossier;
            ControlerVersion(meilleur);
            return meilleur;
        }

        // Le jeu partagé par le launcher d'un autre PC (règle 22 : réseau de la maison seulement, avec le code).
        // La liste donne chaque fichier avec sa taille et son empreinte ; MicrosoftGame.Config est lu par
        // le réseau et contrôlé par son empreinte. Rien n'est écrit.
        static SourceJeu ExaminerReseau(string adresse, string code, string ipConnue, Suivi suivi, CancellationToken arret)
        {
            if (!EntrePc.Permis) throw new InstallRefusee("Le jeu ne vient plus d'un autre PC.", EntrePc.Phrase);
            string hote;
            int port;
            if (!AdresseReseau.Lire(adresse, out hote, out port)) throw new InstallRefusee("« " + adresse + " » n'est pas l'adresse d'un PC de la maison.", ConseilMaison);
            if (CodePartage.Normaliser(code) == null)
                throw new InstallRefusee("Il manque le code affiché sur " + hote + " (10 caractères).", "Sur le PC qui partage : launcher, page « Installation et mises à jour », carte du partage : le code y est affiché. Tape-le ici.");
            arret.ThrowIfCancellationRequested();
            var src = new SourceReseau(hote, port, code, ipConnue ?? "");
            string raison;
            while (!src.EstJoignable(out raison))
            {
                if (src.DernierRefus == "CODE") throw new InstallRefusee("Ce code n'est pas celui que " + hote + " affiche.", "Regarde le code sur le PC qui partage (page « Installation et mises à jour » de son launcher) et tape-le à nouveau.");
                // (Une partie en cours sur le PC qui partage : on attend la fin de la partie, puis on continue seul.)
                if (src.RepondMaisOccupe) { AttendreLaFinDeLaPartie(src, hote, suivi, arret); continue; }
                // (Il sert déjà 8 connexions : on attend son tour.)
                if (src.DernierRefus == "OCCUPE" && AttendreLeRetour(src, hote, suivi, arret)) continue;
                throw new InstallRefusee(hote + " ne répond pas" + (string.IsNullOrEmpty(raison) ? "." : " (" + raison + ")."), ConseilMaison);
            }
            arret.ThrowIfCancellationRequested();
            if (!src.JeuParIci)
                throw new InstallRefusee(hote + " répond, mais ni par le réseau de la maison ni par Radmin VPN (" + src.DerniereIp + ") : le jeu ne passe que par ces deux chemins, jamais par un autre VPN ni Internet.",
                    "À la maison : branche ce PC sur la même box que le PC qui partage. À distance : connecte ce PC au réseau Radmin VPN du PC qui partage. Puis clique « Réessayer ».");
            Manifeste m;
            try { m = Manifeste.Lire(src.LireManifeste()); }
            catch (IOException e) { throw new InstallRefusee("La liste du jeu de " + hote + " n'a pas pu être lue (" + e.Message + ").", ConseilMaison); }
            catch (FormatException e) { throw new InstallRefusee("La liste envoyée par " + hote + " est illisible (" + e.Message + ").", "Mets à jour le launcher du PC qui partage, puis réessaie."); }
            var s = new SourceJeu { Choisi = AdresseReseau.Ecrire(hote, port), Racine = AdresseReseau.Ecrire(hote, port), Genre = GenreSource.Reseau, Reseau = src };
            string prefixe = DossierJeu + "/";
            foreach (FichierManifeste f in m.Fichiers)
            {
                if (f.Partie != "jeu" || f.VersDonnees || !f.Chemin.StartsWith(prefixe, StringComparison.OrdinalIgnoreCase)) continue;
                string rel = Manifeste.CheminSur(f.Chemin.Substring(prefixe.Length));
                if (rel == null) throw new InstallRefusee("La liste de " + hote + " contient un nom refusé (« " + f.Chemin + " ») : rien n'est installé.", "Mets à jour le launcher du PC qui partage, puis réessaie.");
                s.Fichiers.Add(new FichierJeu { Chemin = rel, Taille = f.Taille, Sha256 = f.Sha256.ToLowerInvariant(), ModifieUtc = f.ModifieUtc });
            }
            if (s.Fichiers.Count == 0)
                throw new InstallRefusee(hote + " ne partage pas le jeu avec ce PC.", "Le PC qui partage doit avoir le launcher 1.5.0 (ou plus récent) et le jeu ; à distance, « Partager aussi avec mes PC hors de la maison, par Radmin VPN » doit y être coché.");
            FichierJeu config = s.Fichiers.FirstOrDefault(f => string.Equals(f.Chemin, NomConfig, StringComparison.OrdinalIgnoreCase));
            if (config == null || config.Taille > 1024 * 1024)
                throw new InstallRefusee(hote + " partage un dossier « jeu » sans MicrosoftGame.Config lisible : ce n'est pas le jeu.", "Sur le PC qui partage, vérifie le jeu (page « Vérifier » de son launcher).");
            byte[] octets = new byte[config.Taille];
            try
            {
                using (Stream flux = src.Ouvrir(CheminPartage(config), 0))
                {
                    int lus = 0, n;
                    while (lus < octets.Length && (n = flux.Read(octets, lus, octets.Length - lus)) > 0) lus += n;
                    if (lus != octets.Length) throw new IOException("MicrosoftGame.Config incomplet");
                }
            }
            catch (IOException e) { throw new InstallRefusee("MicrosoftGame.Config n'a pas pu être lu sur " + hote + " (" + e.Message + ").", ConseilMaison); }
            if (!string.Equals(Hachage.Octets(octets), config.Sha256, StringComparison.OrdinalIgnoreCase))
                throw new InstallRefusee("MicrosoftGame.Config est arrivé différent de l'original de " + hote + ".", "Clique « Réessayer ». Si ça recommence, lance le diagnostic.");
            LireConfig(octets, out s.Version, out s.Executable);
            s.Fichiers.Sort((a, b) => string.Compare(a.Chemin, b.Chemin, StringComparison.OrdinalIgnoreCase));
            ControlerVersion(s);
            return s;
        }

        // Le chemin d'un fichier du jeu dans le partage (comme dans une source préparée).
        static string CheminPartage(FichierJeu f) { return Path.Combine("fichiers", DossierJeu, f.Chemin.Replace('/', '\\')); }

        static SourceJeu ExaminerArchive(string archive, CancellationToken arret)
        {
            var i = new FileInfo(archive);
            if (PasSurCePc(i)) throw new InstallRefusee("« " + archive + " » n'est pas vraiment sur ce PC (OneDrive ou un service semblable) : le lire le ferait venir d'Internet, et le jeu ne se télécharge jamais depuis Internet.", ConseilPasSurCePc);
            if (!Tar.PasseEnAnsi(archive)) throw new InstallRefusee("Le nom ou le dossier de l'archive a des caractères que tar.exe de Windows ne sait pas lire.", "Range l'archive dans un dossier au nom simple (par exemple E:\\GTA6\\jeu.zip), puis choisis-la.");
            var s = new SourceJeu { Choisi = archive, Racine = Chemins.Propre(archive), Genre = GenreSource.Archive, TailleArchive = i.Length, DateArchive = i.LastWriteTimeUtc };
            List<Tar.Entree> entrees = Tar.Lister(archive, arret);
            // Le MicrosoftGame.Config le moins profond (au plus 3 dossiers).
            Tar.Entree config = entrees.Where(e => !e.Dossier && !e.Lien && (e.Nom == NomConfig || e.Nom.EndsWith("/" + NomConfig, StringComparison.Ordinal)) && e.Nom.Count(c => c == '/') <= ProfondeurMax)
                .OrderBy(e => e.Nom.Count(c => c == '/')).ThenBy(e => e.Nom, StringComparer.Ordinal).FirstOrDefault();
            if (config == null) throw new InstallRefusee("Le jeu n'est pas dans l'archive « " + Path.GetFileName(archive) + " » : MicrosoftGame.Config n'y est pas.", "Choisis l'archive qui contient le jeu, ou le dossier du jeu.");
            if (config.Nom.IndexOfAny(new[] { '*', '?', '[', '\\' }) >= 0) throw new InstallRefusee("Le dossier du jeu dans l'archive a un nom que tar.exe ne sait pas viser (« " + config.Nom + " »).", "Extrais l'archive d'abord, puis choisis le dossier extrait.");
            s.Prefixe = config.Nom.Substring(0, config.Nom.Length - NomConfig.Length);
            if (config.Taille > 1024 * 1024) throw new InstallRefusee("MicrosoftGame.Config est trop grand dans l'archive : ce n'est pas le fichier du jeu.", "Choisis l'archive du jeu.");
            LireConfig(Tar.LireEntree(archive, config.Nom, 1024 * 1024, arret), out s.Version, out s.Executable);
            var vus = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            foreach (Tar.Entree e in entrees)
            {
                if (e.Dossier || e.Lien || !e.Nom.StartsWith(s.Prefixe, StringComparison.Ordinal)) continue;
                string rel = Manifeste.CheminSur(e.Nom.Substring(s.Prefixe.Length));
                if (rel == null) throw new InstallRefusee("L'archive contient un nom refusé (« " + e.Nom + " ») : elle n'est pas installée.", "Choisis une autre copie du jeu.");
                if (!vus.Add(rel)) continue;   // (une entrée en double : la dernière gagne chez tar, même taille attendue)
                s.Fichiers.Add(new FichierJeu { Chemin = rel, Taille = e.Taille });
            }
            s.Fichiers.Sort((a, b) => string.Compare(a.Chemin, b.Chemin, StringComparison.OrdinalIgnoreCase));
            s.Disque = Disques.Pour(archive);
            int autres = entrees.Count(e => !e.Dossier && !e.Nom.StartsWith(s.Prefixe, StringComparison.Ordinal));
            if (autres > 0) s.Remarque = Texte.Pluriel(autres, "fichier de l'archive n'est pas dans le dossier du jeu : il est laissé de côté.", "fichiers de l'archive ne sont pas dans le dossier du jeu : ils sont laissés de côté.");
            ControlerVersion(s);
            return s;
        }

        // ---------- Étape 2 : le disque et le dossier d'installation ----------

        public static List<Lecteur> Lecteurs()
        {
            if (LecteursEssai != null) return LecteursEssai();
            var l = new List<Lecteur>();
            foreach (DriveInfo d in DriveInfo.GetDrives())
            {
                try
                {
                    if (!d.IsReady || (d.DriveType != DriveType.Fixed && d.DriveType != DriveType.Removable)) continue;
                    l.Add(new Lecteur { Racine = d.RootDirectory.FullName, Libre = PlaceLibre(d.RootDirectory.FullName), Format = d.DriveFormat ?? "", Disque = Disques.Pour(d.RootDirectory.FullName), Amovible = d.DriveType == DriveType.Removable });
                }
                catch { }
            }
            return l;
        }

        public static long Besoin(SourceJeu s, long dejaLa, long couche)
        {
            return Math.Max(0, s.Taille - dejaLa) + couche + MargeInstallation + MargeCache;
        }

        // Un dossier « jeu » que cet assistant n'a pas fait (le jeu du PC principal, par exemple) : jamais touché.
        public static bool JeuEtranger(string installation)
        {
            string j = Path.Combine(installation, DossierJeu);
            if (!Directory.Exists(j)) return false;
            return !File.Exists(Path.Combine(installation, JournalInstallation.NomFichier));
        }

        // Le meilleur disque : un SSD de ce PC (pas un disque USB ni une clé), qui a la place, et le plus
        // libre ; sinon un disque fixe qui a la place. Le dossier : <disque>\GTA6-PC (ou -2, -3... si ce nom
        // est pris par autre chose qu'une installation de cet assistant).
        public static ChoixDestination ChoisirDestination(SourceJeu s, long couche)
        {
            long besoin = Besoin(s, 0, couche);
            string lecteurSource = s.EstReseau ? "" : (Path.GetPathRoot(s.Racine) ?? "").ToUpperInvariant();
            var possibles = Lecteurs().Where(l => !l.Amovible && l.Disque.Bus != "USB" && l.Disque.Bus != "réseau" && !string.Equals(l.Format, "FAT32", StringComparison.OrdinalIgnoreCase) && !string.Equals(l.Format, "FAT", StringComparison.OrdinalIgnoreCase))
                .Where(l => !(s.Genre == GenreSource.DisqueExterne && string.Equals(l.Racine, lecteurSource, StringComparison.OrdinalIgnoreCase))).ToList();
            Lecteur choisi = possibles.Where(l => l.Disque.EstSsd && l.Libre >= besoin).OrderByDescending(l => l.Libre).FirstOrDefault()
                ?? possibles.Where(l => !l.Disque.EstDisqueDur && l.Libre >= besoin).OrderByDescending(l => l.Libre).FirstOrDefault()
                ?? possibles.Where(l => l.Libre >= besoin).OrderByDescending(l => l.Libre).FirstOrDefault();
            if (choisi == null)
            {
                Lecteur plus = possibles.OrderByDescending(l => l.Libre).FirstOrDefault();
                if (plus == null) throw new InstallRefusee("Ce PC n'a aucun disque fixe où installer le jeu.", "Branche un disque interne (SSD de préférence), puis réessaie.");
                throw new InstallRefusee("Il n'y a pas assez de place : il faut " + Texte.Taille(besoin) + " (le jeu " + Texte.Taille(s.Taille) + ", HNH build, 3 Go de marge et 8 Go pour les shaders de VODKA) ; le disque le plus libre, " + plus.Racine + ", n'a que " + Texte.Taille(plus.Libre) + ".",
                    "Libère " + Texte.Taille(besoin - plus.Libre) + " sur " + plus.Racine + " (ou sur un autre disque), puis clique « Réessayer ».");
            }
            var c = new ChoixDestination { Lecteur = choisi, Besoin = besoin };
            for (int n = 1; n < 100; n++)
            {
                string d = Path.Combine(choisi.Racine, n == 1 ? "GTA6-PC" : "GTA6-PC-" + n);
                if (!Directory.Exists(d) || !Directory.EnumerateFileSystemEntries(d).Any()) { c.Dossier = d; break; }
                // (Un dossier déjà fait par cet assistant, avec ce même jeu : on y reprend. Sinon, il n'est pas touché.)
                JournalInstallation j = null;
                try { j = JournalInstallation.Lire(d); } catch (InstallRefusee) { }
                if (j != null && j.Identite == s.Identite) { c.Dossier = d; break; }
            }
            if (c.Dossier.Length == 0) throw new InstallRefusee("Aucun nom de dossier libre sur " + choisi.Racine + ".", "Choisis toi-même un dossier d'installation.");
            c.Phrase = c.Dossier + " (" + choisi.Disque.Phrase + ", " + Texte.Taille(choisi.Libre) + " libres ; il faut " + Texte.Taille(besoin) + ")"
                + (choisi.Disque.EstDisqueDur ? ". Attention : c'est un disque dur ; un SSD est fortement conseillé (chargements, textures)." : "");
            return c;
        }

        // ---------- Le dossier choisi dans l'onglet « Téléchargement » (et --destination) ----------

        // La taille du jeu 1.0.2.1 (lue sur le PC principal le 12 déc. 2026 : 109 fichiers, 213 625 Mio),
        // pour dire la place avant de joindre son PC ; l'étape 2 recompte avec la vraie liste.
        public const long TailleJeuReference = 224001114630L;
        public static Func<string, string> FormatEssai;   // (essais : le système de fichiers d'une racine)

        public static long BesoinReference(long couche) { return TailleJeuReference + couche + MargeInstallation + MargeCache; }

        // Une racine de disque choisie : le jeu va dans <disque>\GTA6-PC (jamais à la racine).
        public static string DossierInstallation(string choisi)
        {
            string d = Chemins.Propre(choisi ?? "");
            if (d.Length == 0) return d;
            string racine = Path.GetPathRoot(d) ?? "";
            return racine.Length > 0 && Chemins.Memes(d, racine) ? Path.Combine(racine, "GTA6-PC") : d;
        }

        // Pourquoi ce dossier ne convient pas (null : il convient). Lu seulement : rien n'est créé.
        public static string RefusDossier(string dossier, long besoin, out string conseil)
        {
            conseil = "Choisis un dossier sur un disque NTFS de ce PC, hors de Windows, des Programmes et de OneDrive (par exemple D:\\GTA6-PC).";
            string d = Chemins.Propre(dossier ?? "");
            if (d.Length == 0) return "Aucun dossier choisi.";
            if (RefusChemin(d) != null) return "« " + d + " » n'est pas un dossier d'un disque de ce PC.";
            string racine = Path.GetPathRoot(d) ?? "";
            string format;
            try { format = FormatEssai != null ? FormatEssai(racine) : new DriveInfo(racine).DriveFormat; } catch { format = ""; }
            if (!string.Equals(format, "NTFS", StringComparison.OrdinalIgnoreCase))
                return "Le disque " + racine.TrimEnd('\\') + " est en " + (format.Length > 0 ? format : "un format illisible") + " : le jeu demande un disque NTFS (fichiers de plus de 4 Go, droits de Windows).";
            foreach (Environment.SpecialFolder sf in new[] { Environment.SpecialFolder.Windows, Environment.SpecialFolder.ProgramFiles, Environment.SpecialFolder.ProgramFilesX86,
                Environment.SpecialFolder.CommonApplicationData, Environment.SpecialFolder.ApplicationData, Environment.SpecialFolder.LocalApplicationData })
            {
                string s = "";
                try { s = Environment.GetFolderPath(sf); } catch { }
                if (s.Length > 0 && InstallUnClic.Dans(d, s)) return "« " + d + " » est dans un dossier de Windows ou des programmes (" + s + ") : le jeu n'y va pas.";
            }
            foreach (string v in new[] { "OneDrive", "OneDriveConsumer", "OneDriveCommercial" })
            {
                string s = Environment.GetEnvironmentVariable(v) ?? "";
                if (s.Length > 0 && InstallUnClic.Dans(d, s)) return "« " + d + " » est dans OneDrive : 210 Go partiraient sur Internet. Le jeu n'y va jamais.";
            }
            if (d.Split('\\').Any(x => x.Equals("OneDrive", StringComparison.OrdinalIgnoreCase) || x.StartsWith("OneDrive - ", StringComparison.OrdinalIgnoreCase)))
                return "« " + d + " » est dans OneDrive : 210 Go partiraient sur Internet. Le jeu n'y va jamais.";
            long libre = PlaceLibre(Directory.Exists(d) ? d : racine);
            if (libre >= 0 && libre < besoin)
            {
                conseil = "Libère " + Texte.Taille(besoin - libre) + " sur " + racine.TrimEnd('\\') + ", ou choisis un autre disque.";
                return "Il n'y a pas assez de place sur " + racine.TrimEnd('\\') + " : il faut " + Texte.Taille(besoin) + " (le jeu " + Texte.Taille(TailleJeuReference) + ", HNH build, 3 Go de marge et 8 Go pour les shaders), il reste " + Texte.Taille(libre) + ".";
            }
            return null;
        }

        // La place, pour une destination donnée (reprise, ou choisie par l'utilisateur).
        public static string ManquePlace(SourceJeu s, string destination, long dejaLa, long couche)
        {
            long besoin = Besoin(s, dejaLa, couche);
            long libre = PlaceLibre(destination);
            if (libre < 0 || libre >= besoin) return null;
            return "Il manque " + Texte.Taille(besoin - libre) + " sur " + Chemins.Volume(destination) + " : il faut " + Texte.Taille(besoin) + " et il reste " + Texte.Taille(libre) + ". Rien n'a été copié de plus.";
        }

        // ---------- Étape 3 : copier ou extraire, avec les empreintes, et reprendre ----------

        public sealed class Bilan
        {
            public long OctetsEcrits, OctetsRepris, OctetsDejaLa;
            public int Copies, DejaLa, Relus;
            public bool Annule;
            public string Message = "";
        }

        // Depuis un dossier ou un disque : chaque fichier par Copie.Copier, noté fini dans le journal avec son
        // empreinte ; puis chaque fichier copié est relu sur le disque d'arrivée et comparé à son empreinte.
        public static Bilan CopierDossier(SourceJeu s, JournalInstallation j, Action noter, Suivi suivi, CancellationToken arret)
        {
            var b = new Bilan();
            string jeu = Path.Combine(j.Destination, DossierJeu);
            Directory.CreateDirectory(jeu);
            var aFaire = new List<FichierJeu>();
            foreach (FichierJeu f in s.Fichiers)
            {
                FichierJeu fait;
                string loc = Path.Combine(jeu, f.Chemin.Replace('/', '\\'));
                if (j.Faits.TryGetValue(f.Cle, out fait) && fait.Taille == f.Taille && fait.Sha256.Length == 64 && File.Exists(loc) && new FileInfo(loc).Length == f.Taille) { b.DejaLa++; b.OctetsDejaLa += f.Taille; continue; }
                aFaire.Add(f);
            }
            long total = aFaire.Sum(f => f.Taille);
            if (suivi != null) suivi.Commencer("Copie du jeu", total, aFaire.Count);
            int echecsDeSuite = 0;
            foreach (FichierJeu f in aFaire.OrderBy(x => x.Taille))
            {
                if (arret.IsCancellationRequested) { b.Annule = true; break; }
                string origine = Path.Combine(s.Racine, f.Chemin.Replace('/', '\\'));
                string loc = Path.Combine(jeu, f.Chemin.Replace('/', '\\'));
                if (suivi != null) suivi.Courant = f.Chemin;
                FileInfo avant;
                try { avant = new FileInfo(origine); if (!avant.Exists) throw new FileNotFoundException(origine); }
                catch (Exception e) when (e is IOException || e is UnauthorizedAccessException)
                {
                    string raison;
                    throw new InstallRefusee(Joignable(s.Racine, out raison) ? "« " + f.Chemin + " » a disparu de la source (" + e.Message + ")." : "La source ne répond plus (" + raison + ") : la copie s'arrête.",
                        "Rebranche le disque, puis clique « Réessayer » : la copie reprendra où elle en était.");
                }
                if (avant.Length != f.Taille || avant.LastWriteTimeUtc != f.ModifieUtc) throw new InstallRefusee("« " + f.Chemin + " » a changé dans la source depuis qu'elle a été examinée.", "Choisis à nouveau le jeu, puis réessaie.");
                string o = origine;
                ResultatCopie r = Copie.Copier(pos =>
                {
                    var flux = new FileStream(o, FileMode.Open, FileAccess.Read, FileShare.Read, 4096, FileOptions.SequentialScan);
                    if (pos > 0) flux.Seek(pos, SeekOrigin.Begin);
                    return flux;
                }, loc, f.Taille, null, f.ModifieUtc, suivi, arret);
                b.OctetsEcrits += r.OctetsEcrits;
                b.OctetsRepris += r.OctetsRepris;
                if (r.Annule) { b.Annule = true; break; }
                if (!r.Reussi)
                {
                    string raison;
                    if (++echecsDeSuite >= 2 || !Joignable(s.Racine, out raison))
                    {
                        bool la = Joignable(s.Racine, out raison);
                        throw new InstallRefusee(la ? "La copie de « " + f.Chemin + " » a échoué (" + r.Erreur + ")." : "La source ne répond plus (" + raison + ") : la copie s'arrête.",
                            la ? (r.Erreur ?? "").IndexOf("espace", StringComparison.OrdinalIgnoreCase) >= 0 || (r.Erreur ?? "").IndexOf("space", StringComparison.OrdinalIgnoreCase) >= 0
                                ? "Libère de la place sur le disque d'installation, puis clique « Réessayer »." : "Clique « Réessayer » : ce qui est copié est gardé. Si ça recommence, le disque source est peut-être abîmé."
                            : "Rebranche le disque, puis clique « Réessayer » : la copie reprendra où elle en était.");
                    }
                    continue;
                }
                echecsDeSuite = 0;
                // (L'original ne doit pas avoir changé pendant sa lecture.)
                var apres = new FileInfo(origine);
                if (apres.Length != f.Taille || apres.LastWriteTimeUtc != f.ModifieUtc) throw new InstallRefusee("« " + f.Chemin + " » a changé dans la source pendant sa copie.", "Ferme ce qui écrit dans le dossier du jeu, puis clique « Réessayer ».");
                j.Noter(new FichierJeu { Chemin = f.Chemin, Taille = f.Taille, Sha256 = r.Sha256, ModifieUtc = f.ModifieUtc }, false);
                noter();
                b.Copies++;
                if (suivi != null) suivi.FichierFait();
            }
            if (b.Annule) { b.Message = "Copie arrêtée : elle reprendra où elle en était."; return b; }
            Relire(j, s.Fichiers, b, noter, suivi, arret);
            return b;
        }

        // Depuis le PC qui partage, par le partage du launcher : chaque fichier comparé à l'empreinte de la liste
        // pendant la copie (Copie.Copier, une seconde copie s'il le faut), repris où il en était après une
        // coupure, puis relu sur le disque d'arrivée.
        public static Bilan CopierReseau(SourceJeu s, JournalInstallation j, Action noter, Suivi suivi, CancellationToken arret)
        {
            var b = new Bilan();
            string jeu = Path.Combine(j.Destination, DossierJeu);
            Directory.CreateDirectory(jeu);
            var aFaire = new List<FichierJeu>();
            foreach (FichierJeu f in s.Fichiers)
            {
                FichierJeu fait;
                string loc = Path.Combine(jeu, f.Chemin.Replace('/', '\\'));
                if (j.Faits.TryGetValue(f.Cle, out fait) && fait.Taille == f.Taille && string.Equals(fait.Sha256, f.Sha256, StringComparison.OrdinalIgnoreCase) && File.Exists(loc) && new FileInfo(loc).Length == f.Taille)
                { b.DejaLa++; b.OctetsDejaLa += f.Taille; continue; }
                aFaire.Add(f);
            }
            string hote = AdresseReseau.Nom(s.Racine);
            if (suivi != null) suivi.Commencer("Copie du jeu depuis " + hote, aFaire.Sum(f => f.Taille), aFaire.Count);
            foreach (FichierJeu f in aFaire.OrderBy(x => x.Taille))
            {
                if (arret.IsCancellationRequested) { b.Annule = true; break; }
                string loc = Path.Combine(jeu, f.Chemin.Replace('/', '\\'));
                string chemin = CheminPartage(f);
                if (suivi != null) suivi.Courant = f.Chemin;
                j.Oublier(f.Cle);   // (noté avec une autre empreinte : le jeu a changé sur le PC qui partage, il est repris)
                ResultatCopie r = null;
                long faitsAvant = suivi != null ? suivi.OctetsFaits : 0;
                for (int coupures = 0; ; )
                {
                    r = Copie.Copier(pos => s.Reseau.Ouvrir(chemin, pos), loc, f.Taille, f.Sha256, f.ModifieUtc, suivi, arret);
                    b.OctetsEcrits += r.OctetsEcrits;
                    if (r.Reussi || r.Annule || arret.IsCancellationRequested) break;
                    // (La tentative suivante recompte ce qui est repris du fichier partiel : la barre revient où elle était.)
                    if (suivi != null) suivi.Ajouter(faitsAvant - suivi.OctetsFaits);
                    string e = r.Erreur ?? "";
                    // Une partie sur le PC qui partage : rien n'est envoyé ; on attend la fin de la partie, puis la copie reprend seule.
                    if (e.Contains("le jeu tourne")) { AttendreLaFinDeLaPartie(s.Reseau, hote, suivi, arret); continue; }
                    // Une coupure (Wi-Fi, Radmin VPN, PC en veille, ou il sert déjà d'autres PC) : on attend son retour,
                    // puis la copie reprend où elle en était. Toute autre erreur s'arrête là (« Réessayer »).
                    if (Coupure(e) && ++coupures <= CoupuresMax && AttendreLeRetour(s.Reseau, hote, suivi, arret)) continue;
                    break;
                }
                b.OctetsRepris += r.OctetsRepris;
                if (r.Annule || (!r.Reussi && arret.IsCancellationRequested)) { b.Annule = true; break; }
                if (!r.Reussi) throw RefusReseau(s, f, r.Erreur);
                j.Noter(new FichierJeu { Chemin = f.Chemin, Taille = f.Taille, Sha256 = r.Sha256, ModifieUtc = f.ModifieUtc }, false);
                noter();
                b.Copies++;
                if (suivi != null) suivi.FichierFait();
            }
            if (b.Annule) { b.Message = "Copie arrêtée : elle reprendra où elle en était."; return b; }
            Relire(j, s.Fichiers, b, noter, suivi, arret);
            return b;
        }

        // ---------- Les attentes d'une copie par le réseau (à distance, elle peut durer une nuit) ----------

        public static int AttenteSecondes = 20;          // entre deux questions au PC qui partage (essais : 1)
        public static int RetourMaxSecondes = 15 * 60;   // une coupure plus longue arrête la copie (« Réessayer » la reprend)
        public const int CoupuresMax = 200;
        public static int Attentes;                      // (compte, pour les essais et le journal)

        // Les erreurs d'une coupure du réseau (les textes de SourceReseau, Partage.cs) : on attend et on reprend.
        static bool Coupure(string e)
        {
            return e.Contains("liaison avec") || e.Contains("ne répond pas") || e.Contains("sert déjà d'autres PC") || e.Contains("lecture de la source interrompue");
        }

        // Rien n'est envoyé pendant que le jeu tourne sur le PC qui partage : on attend la fin de la partie, sans limite
        // (« Arrêter » reste possible), puis tout reprend seul.
        static void AttendreLaFinDeLaPartie(SourceReseau src, string hote, Suivi suivi, CancellationToken arret)
        {
            Interlocked.Increment(ref Attentes);
            string avant = suivi != null ? suivi.Etape : null;
            Journal.Info("Installation : le jeu tourne sur " + hote + " ; la copie attend la fin de la partie");
            try
            {
                while (true)
                {
                    if (suivi != null) suivi.Etape = "Le jeu tourne sur " + hote + " : rien n'est envoyé pendant une partie. La copie reprendra seule quand la partie sera finie sur ce PC-là.";
                    if (arret.WaitHandle.WaitOne(TimeSpan.FromSeconds(AttenteSecondes))) arret.ThrowIfCancellationRequested();
                    string raison;
                    if (src.EstJoignable(out raison) || !src.RepondMaisOccupe) break;
                }
            }
            finally { if (suivi != null && avant != null) suivi.Etape = avant; }
            Journal.Info("Installation : plus de partie en cours sur " + hote + " ; la copie reprend");
        }

        // Après une erreur venue du PC qui partage (copie du jeu ou de HNH build) : une partie sur ce PC, on attend qu'elle
        // finisse ; une coupure, on attend son retour. Faux si ce n'est ni l'un ni l'autre, ou si le retour tarde trop.
        internal static bool AttendreSiReseau(SourceReseau src, string erreur, Suivi suivi, CancellationToken arret)
        {
            if (src == null || string.IsNullOrEmpty(erreur)) return false;
            if (erreur.Contains("le jeu tourne sur")) { AttendreLaFinDeLaPartie(src, src.Hote, suivi, arret); return true; }
            return Coupure(erreur) && AttendreLeRetour(src, src.Hote, suivi, arret);
        }

        // Une coupure : on attend que le PC qui partage réponde à nouveau (au plus RetourMaxSecondes).
        static bool AttendreLeRetour(SourceReseau src, string hote, Suivi suivi, CancellationToken arret)
        {
            Interlocked.Increment(ref Attentes);
            var sw = Stopwatch.StartNew();
            string avant = suivi != null ? suivi.Etape : null;
            Journal.Alerte("Installation : " + hote + " ne répond plus ; la copie attend son retour");
            try
            {
                while (sw.Elapsed.TotalSeconds < RetourMaxSecondes)
                {
                    if (suivi != null) suivi.Etape = hote + " ne répond plus : la copie attend son retour, puis reprendra où elle en était.";
                    if (arret.WaitHandle.WaitOne(TimeSpan.FromSeconds(AttenteSecondes))) arret.ThrowIfCancellationRequested();
                    string raison;
                    if (src.EstJoignable(out raison) || src.RepondMaisOccupe) return true;
                }
                return false;
            }
            finally { if (suivi != null && avant != null) suivi.Etape = avant; }
        }

        static InstallRefusee RefusReseau(SourceJeu s, FichierJeu f, string erreur)
        {
            string e = erreur ?? "";
            string hote = AdresseReseau.Nom(s.Racine);
            if (e.Contains("le jeu tourne")) return new InstallRefusee("Le jeu tourne sur " + hote + " : rien n'est envoyé pendant une partie.", "Attends la fin de la partie sur le PC qui partage, puis clique « Réessayer » : la copie reprendra où elle en était.");
            if (e.Contains("a changé")) return new InstallRefusee("« " + f.Chemin + " » a changé sur " + hote + " depuis le début de l'installation.", "Clique « Réessayer » : la liste du jeu sera relue, et seul ce qui a changé sera repris.");
            if (e.Contains("empreinte")) return new InstallRefusee("« " + f.Chemin + " » est arrivé différent de l'original de " + hote + ", deux fois de suite.", "Clique « Réessayer ». Si ça recommence, lance le diagnostic (disque ou réseau abîmé).");
            if (e.IndexOf("espace", StringComparison.OrdinalIgnoreCase) >= 0 || e.IndexOf("space", StringComparison.OrdinalIgnoreCase) >= 0)
                return new InstallRefusee("Le disque d'installation est plein.", "Libère de la place, puis clique « Réessayer » : ce qui est copié est gardé.");
            return new InstallRefusee("La copie depuis " + hote + " s'est arrêtée (" + e + ").", ConseilMaison);
        }

        static bool Joignable(string racine, out string raison)
        {
            raison = null;
            try
            {
                if (Directory.Exists(racine) || File.Exists(racine)) return true;
                raison = "« " + racine + " » est introuvable (disque débranché ?)";
            }
            catch (Exception e) { raison = e.Message; }
            return false;
        }

        // Relit dans l'installation chaque fichier pas encore relu, et le compare à l'empreinte notée pendant
        // sa copie. Un fichier faux (écrit de travers sur le disque d'arrivée) est retiré du journal et effacé :
        // c'est une copie faite par cet assistant, jamais l'original ; « Réessayer » le refait.
        static void Relire(JournalInstallation j, List<FichierJeu> fichiers, Bilan b, Action noter, Suivi suivi, CancellationToken arret)
        {
            string jeu = Path.Combine(j.Destination, DossierJeu);
            var aRelire = fichiers.Where(f => { FichierJeu fait; return j.Faits.TryGetValue(f.Cle, out fait) && !fait.Relu; }).Select(f => j.Faits[f.Cle]).ToList();
            if (aRelire.Count == 0) return;
            if (suivi != null) suivi.Commencer("Contrôle de la copie (empreintes SHA-256)", aRelire.Sum(f => f.Taille), aRelire.Count);
            var fautes = new List<string>();
            var verrou = new object();
            Hachage.Plusieurs(aRelire, f => Path.Combine(jeu, f.Chemin.Replace('/', '\\')), Installation.LecturesEnsemble(jeu), (f, sha, faute) =>
            {
                lock (verrou)
                {
                    if (faute == null && sha == f.Sha256) { f.Relu = true; b.Relus++; return; }
                    fautes.Add(f.Chemin + (faute != null ? " (illisible : " + faute.Message + ")" : " (empreinte différente)"));
                    j.Oublier(f.Cle);
                    try { File.Delete(Path.Combine(jeu, f.Chemin.Replace('/', '\\'))); } catch { }
                }
            }, suivi, arret);
            noter();
            if (fautes.Count > 0)
                throw new InstallRefusee("Le contrôle de la copie a trouvé " + Texte.Pluriel(fautes.Count, "fichier mal écrit", "fichiers mal écrits") + " sur le disque d'installation : " + string.Join(", ", fautes.Take(3)) + ".",
                    "Clique « Réessayer » : seuls ces fichiers seront recopiés. Si ça recommence, le disque d'installation est peut-être abîmé (le diagnostic le dit).");
        }

        // Depuis une archive : tar.exe extrait dans <installation>\.hnh-extraction ; chaque entrée finie est
        // vidée sur le disque puis notée ; à la fin, les empreintes de ce qui a été extrait, puis le dossier du
        // jeu prend sa place (<installation>\jeu, d'un seul geste : même disque).
        public static Bilan ExtraireArchive(SourceJeu s, JournalInstallation j, Action noter, Suivi suivi, CancellationToken arret)
        {
            var b = new Bilan();
            string jeu = Path.Combine(j.Destination, DossierJeu);
            string extraction = Path.Combine(j.Destination, Extraction);
            if (j.Deplace)
            {
                // (Déjà extrait et mis en place : il ne reste que les empreintes, s'il en manque.)
                foreach (FichierJeu f in s.Fichiers)
                {
                    FichierJeu fait;
                    string loc = Path.Combine(jeu, f.Chemin.Replace('/', '\\'));
                    if (!j.Faits.TryGetValue(f.Cle, out fait) || !File.Exists(loc) || new FileInfo(loc).Length != f.Taille)
                        throw new InstallRefusee("Le jeu extrait dans « " + jeu + " » n'est plus complet (" + f.Chemin + ").", "Choisis un autre dossier d'installation : celui-ci n'est pas touché.");
                    b.DejaLa++;
                    b.OctetsDejaLa += f.Taille;
                }
                Empreintes(j, s.Fichiers, jeu, b, noter, suivi, arret);
                return b;
            }
            string racineJeu = s.Prefixe.Length == 0 ? extraction : Path.Combine(extraction, s.Prefixe.TrimEnd('/').Replace('/', '\\'));
            var attendus = s.Fichiers.ToDictionary(f => f.Cle, StringComparer.Ordinal);
            Directory.CreateDirectory(extraction);
            // 1. Ce qui n'est pas noté fini est une entrée coupée (ou pas encore vidée sur le disque) : retirée.
            //    (Ce dossier est celui de l'extraction, fait par cet assistant : rien d'autre n'y est.)
            int retires = 0;
            foreach (string f in Directory.EnumerateFiles(extraction, "*", SearchOption.AllDirectories).ToList())
            {
                string rel = f.Length > racineJeu.Length && f.StartsWith(racineJeu + "\\", StringComparison.OrdinalIgnoreCase) ? f.Substring(racineJeu.Length + 1).Replace('\\', '/') : null;
                FichierJeu fait;
                if (rel != null && j.Faits.TryGetValue(rel.ToLowerInvariant(), out fait) && new FileInfo(f).Length == fait.Taille) { b.DejaLa++; b.OctetsDejaLa += fait.Taille; continue; }
                try { File.Delete(f); retires++; } catch (Exception e) { throw new InstallRefusee("« " + f + " » ne s'efface pas (" + e.Message + ") : l'extraction ne peut pas reprendre.", "Ferme ce qui l'utilise, puis clique « Réessayer »."); }
            }
            if (retires > 0) Journal.Info("Extraction : " + retires + " entrée(s) non finie(s) retirée(s) de " + extraction + " avant la reprise");
            long reste = s.Fichiers.Where(f => !j.Faits.ContainsKey(f.Cle)).Sum(f => f.Taille);
            if (suivi != null) suivi.Commencer("Extraction du jeu (tar.exe de Windows)", reste, s.Fichiers.Count(f => !j.Faits.ContainsKey(f.Cle)));

            // 2. tar.exe : seulement le dossier du jeu, si son nom passe tel quel.
            string motif = s.Prefixe.Length > 0 && Tar.PasseEnAnsi(s.Prefixe) ? s.Prefixe.TrimEnd('/') : null;
            var echecs = new List<string>();
            long finis = 0;
            string courant = null;
            long courantVu = 0;
            var verrou = new object();
            Action<string> enCours = nom =>
            {
                lock (verrou)
                {
                    if (courant != nom) { courant = nom; courantVu = 0; }
                    if (suivi != null) suivi.Courant = nom;
                }
            };
            Action<string, string> fini = (nom, message) =>
            {
                if (!nom.StartsWith(s.Prefixe, StringComparison.Ordinal)) return;
                string rel = Manifeste.CheminSur(nom.Substring(s.Prefixe.Length));
                FichierJeu attendu;
                if (rel == null || !attendus.TryGetValue(rel.ToLowerInvariant(), out attendu) || j.Faits.ContainsKey(attendu.Cle)) return;
                string loc = Path.Combine(racineJeu, rel.Replace('/', '\\'));
                var i = new FileInfo(loc);
                // (Le juge : le fichier sur le disque. Un avertissement de tar sur une entrée bien écrite est noté au journal.)
                if (!i.Exists || i.Length != attendu.Taille)
                {
                    lock (verrou) echecs.Add(rel + " : " + (message.Length > 0 ? message : i.Exists ? Texte.Nombre(i.Length) + " octets au lieu de " + Texte.Nombre(attendu.Taille) : "absent après extraction"));
                    return;
                }
                if (message.Length > 0) Journal.Alerte("Extraction de " + rel + " : tar dit « " + message + " » ; le fichier est là, à la bonne taille");
                // Vidé sur le disque avant d'être noté : après une coupure de courant, ce qui est noté est vraiment là.
                using (var flux = new FileStream(loc, FileMode.Open, FileAccess.Write, FileShare.ReadWrite | FileShare.Delete)) flux.Flush(true);
                lock (verrou)
                {
                    j.Noter(new FichierJeu { Chemin = attendu.Chemin, Taille = attendu.Taille }, false);
                    noter();
                    finis += attendu.Taille;
                    long deja = courant == nom ? courantVu : 0;
                    if (suivi != null) { suivi.Ajouter(attendu.Taille - deja); suivi.FichierFait(); }
                    courant = null;
                    courantVu = 0;
                }
                Action<string, long> point = PointDeControle;
                if (point != null) point(loc, attendu.Taille);
            };
            // (L'avancement de l'entrée en cours : la taille du fichier qui s'écrit, lue deux fois par seconde.)
            using (var minuterie = new Timer(_ =>
            {
                try
                {
                    string c;
                    lock (verrou) c = courant;
                    if (c == null || !c.StartsWith(s.Prefixe, StringComparison.Ordinal)) return;
                    string rel = Manifeste.CheminSur(c.Substring(s.Prefixe.Length));
                    if (rel == null) return;
                    string loc = Path.Combine(racineJeu, rel.Replace('/', '\\'));
                    var i = new FileInfo(loc);
                    if (!i.Exists) return;
                    lock (verrou)
                    {
                        if (courant != c) return;
                        long n = i.Length;
                        if (suivi != null && n > courantVu) suivi.Ajouter(n - courantVu);
                        courantVu = Math.Max(courantVu, n);
                    }
                    Action<string, long> point = PointDeControle;
                    if (point != null) point(loc, i.Length);
                }
                catch { }
            }, null, 500, 500))
            {
                var avant = new FileInfo(s.Racine);
                if (avant.Length != s.TailleArchive || avant.LastWriteTimeUtc != s.DateArchive) throw new InstallRefusee("L'archive a changé depuis qu'elle a été examinée.", "Choisis à nouveau le jeu, puis réessaie.");
                Tar.Resultat r = Tar.Extraire(s.Racine, extraction, motif, enCours, fini, arret);
                var apres = new FileInfo(s.Racine);
                b.OctetsEcrits = finis;
                if (r.Annule || arret.IsCancellationRequested) { b.Annule = true; b.Message = "Extraction arrêtée : elle reprendra où elle en était."; return b; }
                if (apres.Length != s.TailleArchive || apres.LastWriteTimeUtc != s.DateArchive) throw new InstallRefusee("L'archive a changé pendant l'extraction.", "Ferme ce qui écrit dans l'archive, puis clique « Réessayer ».");
                if (r.Code != 0 || echecs.Count > 0)
                {
                    string err = (string.Join("\n", echecs) + "\n" + r.Erreurs).Trim();
                    string bas = err.ToLowerInvariant();
                    if (bas.Contains("space") || bas.Contains("espace") || bas.Contains("disk full"))
                        throw new InstallRefusee("Le disque d'installation est plein : l'extraction s'est arrêtée.", "Libère de la place, puis clique « Réessayer » : ce qui est extrait est gardé.");
                    if (!File.Exists(s.Racine)) throw new InstallRefusee("L'archive ne répond plus (disque débranché ?) : l'extraction s'est arrêtée.", "Rebranche le disque, puis clique « Réessayer » : ce qui est extrait est gardé.");
                    InstallRefusee t = Tar.Refus(s.Racine, err);
                    throw new InstallRefusee(t.Message + (echecs.Count > 0 ? " (" + Texte.Pluriel(echecs.Count, "entrée en erreur", "entrées en erreur") + " : " + echecs[0] + ")" : ""), t.Conseil);
                }
            }
            // 3. Tout est-il là, à la bonne taille ?
            var manquent = s.Fichiers.Where(f => !j.Faits.ContainsKey(f.Cle)).Select(f => f.Chemin).ToList();
            if (manquent.Count > 0)
                throw new InstallRefusee("Après l'extraction, " + Texte.Pluriel(manquent.Count, "fichier du jeu manque", "fichiers du jeu manquent") + " (" + string.Join(", ", manquent.Take(3)) + ").",
                    "Clique « Réessayer ». Si ça recommence, extrais l'archive avec le programme qui l'a créée et choisis le dossier.");
            // 4. Les empreintes, lues sur le disque, puis le jeu prend sa place.
            Empreintes(j, s.Fichiers, racineJeu, b, noter, suivi, arret);
            if (b.Annule) return b;
            if (Directory.Exists(jeu)) throw new InstallRefusee("Un dossier « jeu » est apparu dans " + j.Destination + " pendant l'extraction : il n'est pas touché.", "Choisis un autre dossier d'installation.");
            Directory.Move(racineJeu, jeu);
            j.Deplace = true;
            noter();
            // (Les dossiers parents vides du préfixe ; ce qui reste de l'archive hors du jeu est laissé et signalé.)
            try
            {
                foreach (string d in Directory.GetDirectories(extraction, "*", SearchOption.AllDirectories).OrderByDescending(x => x.Length))
                    if (!Directory.EnumerateFileSystemEntries(d).Any()) Directory.Delete(d);
                if (!Directory.EnumerateFileSystemEntries(extraction).Any()) Directory.Delete(extraction);
                else b.Message = "Des fichiers de l'archive qui ne sont pas le jeu sont restés dans « " + extraction + " » : ce dossier peut être supprimé.";
            }
            catch { }
            return b;
        }

        static void Empreintes(JournalInstallation j, List<FichierJeu> fichiers, string racineJeu, Bilan b, Action noter, Suivi suivi, CancellationToken arret)
        {
            var sans = fichiers.Select(f => j.Faits[f.Cle]).Where(f => f.Sha256.Length != 64).ToList();
            if (sans.Count == 0) return;
            if (suivi != null) suivi.Commencer("Empreintes SHA-256 du jeu extrait", sans.Sum(f => f.Taille), sans.Count);
            var fautes = new List<string>();
            var verrou = new object();
            try
            {
                Hachage.Plusieurs(sans, f => Path.Combine(racineJeu, f.Chemin.Replace('/', '\\')), Installation.LecturesEnsemble(racineJeu), (f, sha, faute) =>
                {
                    lock (verrou)
                    {
                        if (faute != null) { fautes.Add(f.Chemin + " : " + faute.Message); return; }
                        f.Sha256 = sha;
                        f.Relu = true;
                        b.Relus++;
                        noter();
                    }
                }, suivi, arret);
            }
            catch (OperationCanceledException) { b.Annule = true; b.Message = "Calcul des empreintes arrêté : il reprendra où il en était."; return; }
            if (fautes.Count > 0) throw new InstallRefusee("Des fichiers extraits ne se lisent pas : " + string.Join(", ", fautes.Take(3)) + ".", "Clique « Réessayer ». Si ça recommence, le disque d'installation est peut-être abîmé.");
        }
    }
}
