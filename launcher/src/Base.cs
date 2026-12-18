// HNH Launcher : les briques de base (chemins, textes, journal, appels à Windows).
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

namespace Hnh
{
    static class Appli
    {
        public const string Nom = "HNH GPT Launcher";
        public const string NomExe = "HNH GPT Launcher.exe";
        public static readonly Version Version = Assembly.GetExecutingAssembly().GetName().Version;

        // « 1.0.0 » : les trois premiers nombres de la version de l'assembly.
        public static string VersionTexte
        {
            get { return Version.Major + "." + Version.Minor + "." + Math.Max(0, Version.Build); }
        }

        // Compare deux versions écrites « 1.2.3 » ; ce qui ne se lit pas vaut 0.
        public static int Comparer(string a, string b)
        {
            return LireVersion(a).CompareTo(LireVersion(b));
        }

        public static Version LireVersion(string texte)
        {
            if (string.IsNullOrWhiteSpace(texte)) return new Version(0, 0, 0, 0);
            string[] parts = texte.Trim().Split('.');
            int[] n = new int[4];
            for (int i = 0; i < 4 && i < parts.Length; i++)
            {
                int v;
                if (int.TryParse(parts[i], NumberStyles.Integer, CultureInfo.InvariantCulture, out v) && v >= 0) n[i] = v;
            }
            return new Version(n[0], n[1], n[2], n[3]);
        }
    }

    static class Chemins
    {
        // Un essai peut envoyer ailleurs tout ce que l'application écrit pour elle-même
        // (réglages, journal, empreintes, pont extrait) : option --donnees, ou la variable
        // d'environnement HNH_GPT_DONNEES.
        public static string DonneesForcees;

        public static string LocalAppData
        {
            get
            {
                // (La variable d'environnement d'abord : c'est elle que lisent l'outil et lanceur.ps1.)
                string v = Environment.GetEnvironmentVariable("LOCALAPPDATA");
                if (!string.IsNullOrEmpty(v)) return v;
                return Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
            }
        }

        public static string DonneesOutil { get { return Path.Combine(LocalAppData, "victory"); } }

        public static bool DonneesDetournees
        {
            get { return DonneesForcees != null || !string.IsNullOrEmpty(Environment.GetEnvironmentVariable("HNH_GPT_DONNEES")); }
        }

        public static string DonneesAppli
        {
            get
            {
                if (DonneesForcees != null) return DonneesForcees;
                string e = Environment.GetEnvironmentVariable("HNH_GPT_DONNEES");
                if (!string.IsNullOrEmpty(e)) return e;
                return Path.Combine(Gpt.Root, "preferences");
            }
        }

        public static string Exe { get { return Assembly.GetExecutingAssembly().Location; } }
        public static string DossierExe { get { return Path.GetDirectoryName(Exe); } }

        // Un chemin sans barre finale (sauf « C:\ »), séparateurs de Windows.
        public static string Propre(string chemin)
        {
            if (string.IsNullOrWhiteSpace(chemin)) return "";
            string c = chemin.Trim().Trim('"').Replace('/', '\\');
            try { c = Path.GetFullPath(c); } catch { }
            if (c.Length > 3 && c.EndsWith("\\", StringComparison.Ordinal) && !c.EndsWith(":\\", StringComparison.Ordinal)) c = c.TrimEnd('\\');
            return c;
        }

        public static bool Memes(string a, string b)
        {
            return string.Equals(Propre(a), Propre(b), StringComparison.OrdinalIgnoreCase);
        }

        // Le volume qui porte ce chemin (« C:\ », « \\serveur\partage\ », un point de montage).
        public static string Volume(string chemin)
        {
            try
            {
                string plein = Path.GetFullPath(chemin);
                var sb = new StringBuilder(520);
                if (Natif.GetVolumePathName(plein, sb, sb.Capacity) && sb.Length > 0) return sb.ToString();
                return Path.GetPathRoot(plein);
            }
            catch { return ""; }
        }

        // La place libre pour l'utilisateur sur le volume de ce chemin, ou -1 si elle ne se lit pas.
        public static long PlaceLibre(string chemin)
        {
            try
            {
                string d = chemin;
                // (Le dossier peut ne pas exister encore : on remonte au premier parent qui existe.)
                while (!string.IsNullOrEmpty(d) && !Directory.Exists(d)) d = Path.GetDirectoryName(d);
                if (string.IsNullOrEmpty(d)) d = Path.GetPathRoot(Path.GetFullPath(chemin));
                ulong libre, total, totalLibre;
                if (Natif.GetDiskFreeSpaceEx(d, out libre, out total, out totalLibre)) return (long)Math.Min(libre, (ulong)long.MaxValue);
            }
            catch { }
            return -1;
        }
    }

    static class Texte
    {
        public static readonly CultureInfo Fr = CultureInfo.GetCultureInfo("fr-FR");
        public static readonly CultureInfo Inv = CultureInfo.InvariantCulture;

        // Une taille comme Windows l'affiche : 1 Go = 1024 Mo.
        public static string Taille(long octets)
        {
            if (octets < 0) return "?";
            if (octets < 1024) return octets + " octets";
            double v = octets / 1024.0;
            if (v < 1024) return v.ToString(v < 10 ? "0.0" : "0", Fr) + " Ko";
            v /= 1024.0;
            if (v < 1024) return v.ToString(v < 10 ? "0.0" : "0", Fr) + " Mo";
            v /= 1024.0;
            return v.ToString(v < 100 ? "0.0" : "0", Fr) + " Go";
        }

        public static string Go(long octets)
        {
            return (octets / 1073741824.0).ToString("0.0", Fr) + " Go";
        }

        public static string Debit(double octetsParSeconde)
        {
            if (octetsParSeconde <= 0 || double.IsNaN(octetsParSeconde) || double.IsInfinity(octetsParSeconde)) return "";
            double mo = octetsParSeconde / 1048576.0;
            if (mo >= 1000) return (mo / 1024.0).ToString("0.0", Fr) + " Go/s";
            if (mo >= 10) return mo.ToString("0", Fr) + " Mo/s";
            return mo.ToString("0.0", Fr) + " Mo/s";
        }

        public static string Duree(double secondes)
        {
            if (double.IsNaN(secondes) || double.IsInfinity(secondes) || secondes < 0) return "";
            long s = (long)Math.Round(secondes);
            if (s < 60) return s + " s";
            if (s < 3600) return (s / 60) + " min " + (s % 60).ToString("00") + " s";
            return (s / 3600) + " h " + ((s % 3600) / 60).ToString("00") + " min";
        }

        public static string Nombre(long n) { return n.ToString("N0", Fr); }

        public static string Pluriel(long n, string singulier, string pluriel)
        {
            return Nombre(n) + " " + (n > 1 ? pluriel : singulier);
        }

        public static string Hex(byte[] octets)
        {
            var sb = new StringBuilder(octets.Length * 2);
            foreach (byte b in octets) sb.Append(b.ToString("x2"));
            return sb.ToString();
        }

        public static string DateLocale(DateTime utc)
        {
            return utc.ToLocalTime().ToString("dd/MM/yyyy HH:mm", Fr);
        }

        // Une date écrite par les outils (« 2026-12-04T15:25:18Z », « 2026-12-02 17:26 ») dite comme
        // on la lit : « 04/12/2026 à 16:25 ». Une date en temps universel (finie par Z) est donnée
        // en heure de ce PC. Ce qui n'est pas une date reste tel quel.
        public static string DateLisible(string s)
        {
            if (string.IsNullOrWhiteSpace(s)) return "";
            string v = s.Trim();
            bool universel = v.EndsWith("Z", StringComparison.Ordinal);
            if (universel) v = v.Substring(0, v.Length - 1);
            v = v.Replace('T', ' ');
            DateTime t;
            string[] formats = { "yyyy-MM-dd HH:mm:ss.FFFFFFF", "yyyy-MM-dd HH:mm:ss", "yyyy-MM-dd HH:mm", "yyyy-MM-dd" };
            if (!DateTime.TryParseExact(v, formats, Inv, DateTimeStyles.None, out t)) return s;
            if (universel) t = DateTime.SpecifyKind(t, DateTimeKind.Utc).ToLocalTime();
            return v.Length <= 10 ? t.ToString("dd/MM/yyyy", Fr) : t.ToString("dd/MM/yyyy 'à' HH:mm", Fr);
        }

        // lanceur.ps1 écrit ses textes sans accents (il est en ASCII). À l'affichage, les mots
        // qui ne peuvent se lire que d'une façon retrouvent les leurs. Le nombre de lettres ne
        // change pas : les colonnes alignées le restent.
        static readonly Dictionary<string, string> accents = new Dictionary<string, string>(StringComparer.Ordinal)
        {
            { "scene", "scène" }, { "qualite", "qualité" }, { "modele", "modèle" }, { "generation", "génération" }, { "ecran", "écran" },
            { "liberees", "libérées" }, { "economie", "économie" }, { "memoire", "mémoire" }, { "controles", "contrôles" }, { "resume", "résumé" },
            { "duree", "durée" }, { "calculees", "calculées" }, { "reels", "réels" }, { "reel", "réel" }, { "mediane", "médiane" },
            { "affiches", "affichés" }, { "memes", "mêmes" }, { "desactivee", "désactivée" }, { "activee", "activée" }, { "reserves", "réservés" },
            { "occupee", "occupée" }, { "definition", "définition" }, { "coupee", "coupée" }, { "conseillee", "conseillée" },
            { "reglages", "réglages" }, { "reglage", "réglage" }, { "prepares", "préparés" }, { "preparation", "préparation" },
            { "equilibre", "équilibré" }, { "fenetre", "fenêtre" }, { "detail", "détail" }, { "details", "détails" }, { "resolution", "résolution" },
            { "deja", "déjà" }, { "apres", "après" }, { "tres", "très" }, { "elevee", "élevée" }, { "generees", "générées" }, { "video", "vidéo" },
            { "lancee", "lancée" }, { "limitee", "limitée" }, { "depassee", "dépassée" }, { "mesuree", "mesurée" }, { "debut", "début" },
            { "derniere", "dernière" }, { "dernieres", "dernières" }, { "premiere", "première" }, { "arret", "arrêt" }, { "systeme", "système" },
            { "probleme", "problème" }, { "problemes", "problèmes" }, { "numero", "numéro" }, { "periode", "période" }, { "donnees", "données" },
            { "fermee", "fermée" }, { "arretee", "arrêtée" }, { "terminee", "terminée" }, { "demarree", "démarrée" }, { "chargee", "chargée" },
            { "utilisee", "utilisée" }, { "detectee", "détectée" }, { "reussie", "réussie" }, { "echec", "échec" }, { "echouee", "échouée" },
            { "elevees", "élevées" }, { "mesurees", "mesurées" }, { "equilibree", "équilibrée" }, { "securite", "sécurité" }, { "priorite", "priorité" },
            { "fluidite", "fluidité" }, { "nettete", "netteté" }, { "etat", "état" }, { "etats", "états" }, { "ete", "été" }, { "etre", "être" },
            { "meme", "même" }, { "bientot", "bientôt" }, { "plutot", "plutôt" }, { "delai", "délai" }, { "pret", "prêt" }, { "prete", "prête" },
            { "prets", "prêts" }, { "necessaire", "nécessaire" }, { "necessaires", "nécessaires" }, { "superieur", "supérieur" }, { "inferieur", "inférieur" },
            { "frequence", "fréquence" }, { "ecart", "écart" }, { "echelle", "échelle" }, { "lumiere", "lumière" }, { "selection", "sélection" },
            { "reseau", "réseau" }, { "reponse", "réponse" }, { "resultat", "résultat" }, { "resultats", "résultats" }, { "verification", "vérification" },
            { "generale", "générale" }, { "general", "général" }, { "precedent", "précédent" }, { "precedente", "précédente" }, { "recent", "récent" },
            { "recente", "récente" }, { "interet", "intérêt" }, { "moitie", "moitié" }, { "entiere", "entière" },
            { "affichee", "affichée" }, { "affichees", "affichées" }, { "notee", "notée" }, { "etait", "était" }, { "etaient", "étaient" },
            { "ecrit", "écrit" }, { "ecrite", "écrite" }, { "ecrits", "écrits" }, { "ecrites", "écrites" }, { "gardee", "gardée" }, { "gardees", "gardées" },
            { "montree", "montrée" }, { "montrees", "montrées" }, { "piece", "pièce" }, { "pieces", "pièces" }, { "detachees", "détachées" },
            { "trouvee", "trouvée" }, { "liberee", "libérée" }, { "calculee", "calculée" }, { "etape", "étape" }, { "etapes", "étapes" },
            { "geometrie", "géométrie" }, { "expres", "exprès" }, { "depart", "départ" }, { "activees", "activées" }, { "desactivees", "désactivées" },
            { "repondu", "répondu" }
        };

        // Les mots qui se lisent de deux façons (« depasse », « trouve », « coute »...) ne sont
        // repris que dans les tournures de lanceur.ps1 où le sens est sûr.
        static readonly string[,] tournures =
        {
            { "jusqu'a ", "jusqu'à " }, { "Jusqu'a ", "Jusqu'à " }, { "A la fin", "À la fin" }, { " a la fin", " à la fin" }, { " a partir", " à partir" }, { " a jour", " à jour" },
            { "budget depasse", "budget dépassé" }, { ": depasse (", ": dépassé (" }, { "s'est arrete", "s'est arrêté" }, { "rien note", "rien noté" },
            { " a manque de", " a manqué de" }, { "jeu trouve.", "jeu trouvé." }, { "rapport trouve", "rapport trouvé" }, { " a 5 minutes", " à 5 minutes" },
            { " a dure moins", " a duré moins" }, { " en coute", " en coûte" }, { "non executes", "non exécutés" }, { " a plante", " a planté" },
            { "presque fige", "presque figé" }, { ", coupe (", ", coupé (" }, { "laisses de cote", "laissés de côté" }, { "laisse de cote", "laissé de côté" },
            { "encore fabrique", "encore fabriqué" }, { "impossible a ", "impossible à " }, { "n'a pas demarre", "n'a pas démarré" },
            { " a signale au", " a signalé au" }, { "Arrêt demande", "Arrêt demandé" }
        };

        public static string Accents(string s)
        {
            if (string.IsNullOrEmpty(s)) return s ?? "";
            var sb = new StringBuilder(s.Length);
            int i = 0;
            while (i < s.Length)
            {
                if (!char.IsLetter(s[i])) { sb.Append(s[i++]); continue; }
                int j = i;
                while (j < s.Length && char.IsLetter(s[j])) j++;
                string mot = s.Substring(i, j - i), mieux;
                if (accents.TryGetValue(mot.ToLowerInvariant(), out mieux))
                {
                    if (mot.Length > 1 && mot == mot.ToUpperInvariant()) mieux = mieux.ToUpper(Fr);
                    else if (char.IsUpper(mot[0])) mieux = char.ToUpper(mieux[0], Fr) + mieux.Substring(1);
                    sb.Append(mieux);
                }
                else sb.Append(mot);
                i = j;
            }
            for (int k = 0; k < tournures.GetLength(0); k++) sb.Replace(tournures[k, 0], tournures[k, 1]);
            return sb.ToString();
        }
    }

    // Le journal de tout ce que fait l'application : un fichier par jour, une ligne par fait.
    static class Journal
    {
        static readonly object verrou = new object();
        static string dossier;
        static readonly LinkedList<string> memoire = new LinkedList<string>();
        const int MemoireMax = 4000;
        public static event Action<string> LigneAjoutee;
        public static string Prefixe = "";

        public static string Dossier { get { lock (verrou) { return dossier; } } }

        public static string FichierDuJour
        {
            get
            {
                lock (verrou)
                {
                    if (dossier == null) return null;
                    return Path.Combine(dossier, "launcher-" + DateTime.Now.ToString("yyyyMMdd") + ".log");
                }
            }
        }

        // Choisit le dossier du journal. Ce qui a déjà été noté en mémoire y est versé.
        public static void Initialiser(string dossierJournal)
        {
            lock (verrou)
            {
                if (dossier != null && string.Equals(dossier, dossierJournal, StringComparison.OrdinalIgnoreCase)) return;
                string ancien = dossier;
                try
                {
                    Directory.CreateDirectory(dossierJournal);
                    dossier = dossierJournal;
                }
                catch
                {
                    return;
                }
                if (ancien == null && memoire.Count > 0)
                {
                    var sb = new StringBuilder();
                    foreach (string l in memoire) sb.AppendLine(l);
                    EcrireFichier(sb.ToString());
                }
            }
            if (dossier != null) Info("Journal : " + FichierDuJour);
        }

        public static void Info(string message) { Ecrire("INFO ", message); }
        public static void Alerte(string message) { Ecrire("ALERTE", message); }

        public static void Erreur(string message, Exception e = null)
        {
            Ecrire("ERREUR", e == null ? message : message + " : " + e.GetType().Name + " : " + e.Message + Environment.NewLine + e.ToString());
        }

        static void Ecrire(string niveau, string message)
        {
            string ligne = DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss.fff", CultureInfo.InvariantCulture) + " [" + niveau + "] " + Prefixe + message;
            Action<string> abonnes;
            lock (verrou)
            {
                memoire.AddLast(ligne);
                while (memoire.Count > MemoireMax) memoire.RemoveFirst();
                if (dossier != null) EcrireFichier(ligne + Environment.NewLine);
                abonnes = LigneAjoutee;
            }
            if (abonnes != null) { try { abonnes(ligne); } catch { } }
        }

        // (Appelé sous verrou.) Ouvert en partage : le programme de mise à jour écrit dans le même fichier.
        static void EcrireFichier(string texte)
        {
            string f = Path.Combine(dossier, "launcher-" + DateTime.Now.ToString("yyyyMMdd") + ".log");
            for (int essai = 0; essai < 4; essai++)
            {
                try
                {
                    bool neuf = !File.Exists(f);
                    using (var flux = new FileStream(f, FileMode.Append, FileAccess.Write, FileShare.ReadWrite))
                    {
                        byte[] o = Encoding.UTF8.GetBytes(texte);
                        if (neuf) { byte[] bom = Encoding.UTF8.GetPreamble(); flux.Write(bom, 0, bom.Length); }
                        flux.Write(o, 0, o.Length);
                    }
                    return;
                }
                catch (IOException) { Thread.Sleep(30); }
                catch { return; }
            }
        }

        public static string[] Dernieres(int combien)
        {
            lock (verrou)
            {
                var l = new List<string>(memoire);
                if (l.Count > combien) l.RemoveRange(0, l.Count - combien);
                return l.ToArray();
            }
        }
    }

    static class Natif
    {
        [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool GetDiskFreeSpaceEx(string lpDirectoryName, out ulong lpFreeBytesAvailable, out ulong lpTotalNumberOfBytes, out ulong lpTotalNumberOfFreeBytes);

        [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool GetVolumePathName(string lpszFileName, StringBuilder lpszVolumePathName, int cchBufferLength);

        [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool MoveFileEx(string lpExistingFileName, string lpNewFileName, int dwFlags);
        public const int MOVEFILE_REPLACE_EXISTING = 1;
        public const int MOVEFILE_WRITE_THROUGH = 8;

        [DllImport("kernel32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool IsProcessorFeaturePresent(int processorFeature);

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Auto)]
        public class MEMORYSTATUSEX
        {
            public uint dwLength = (uint)Marshal.SizeOf(typeof(MEMORYSTATUSEX));
            public uint dwMemoryLoad;
            public ulong ullTotalPhys;
            public ulong ullAvailPhys;
            public ulong ullTotalPageFile;
            public ulong ullAvailPageFile;
            public ulong ullTotalVirtual;
            public ulong ullAvailVirtual;
            public ulong ullAvailExtendedVirtual;
        }

        [DllImport("kernel32.dll", SetLastError = true)]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool GlobalMemoryStatusEx([In, Out] MEMORYSTATUSEX lpBuffer);

        [DllImport("kernel32.dll", SetLastError = true)]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool GetPhysicallyInstalledSystemMemory(out ulong totalMemoryInKilobytes);

        [DllImport("kernel32.dll", SetLastError = true)]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool GetLogicalProcessorInformationEx(int relationshipType, IntPtr buffer, ref uint returnedLength);

        [DllImport("kernel32.dll")]
        public static extern uint SetErrorMode(uint uMode);
        public const uint SEM_FAILCRITICALERRORS = 1, SEM_NOGPFAULTERRORBOX = 2, SEM_NOOPENFILEERRORBOX = 0x8000;

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
        public static extern uint GetDriveType(string lpRootPathName);

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        public struct NETRESOURCE
        {
            public int dwScope;
            public int dwType;
            public int dwDisplayType;
            public int dwUsage;
            public string lpLocalName;
            public string lpRemoteName;
            public string lpComment;
            public string lpProvider;
        }

        [DllImport("mpr.dll", CharSet = CharSet.Unicode)]
        public static extern int WNetAddConnection3(IntPtr hwndOwner, ref NETRESOURCE netResource, string password, string userName, int flags);
        public const int RESOURCETYPE_DISK = 1;
        public const int CONNECT_INTERACTIVE = 8;

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool SetForegroundWindow(IntPtr hWnd);

        // Remplace un fichier par un autre du même volume, d'un seul geste.
        public static void Remplacer(string source, string destination)
        {
            try
            {
                if (File.Exists(destination))
                {
                    FileAttributes a = File.GetAttributes(destination);
                    if ((a & FileAttributes.ReadOnly) != 0) File.SetAttributes(destination, a & ~FileAttributes.ReadOnly);
                }
            }
            catch { }
            if (!MoveFileEx(source, destination, MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH))
            {
                int code = Marshal.GetLastWin32Error();
                throw new IOException("Impossible de mettre en place « " + destination + " » : " + new System.ComponentModel.Win32Exception(code).Message + " (code " + code + ")");
            }
        }

        // Pas de boîte d'erreur de Windows pour ce programme ni pour ceux qu'il lance.
        public static void SansBoitesDErreur()
        {
            try { SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX); } catch { }
        }

        [DllImport("kernel32.dll")]
        static extern IntPtr GetCurrentProcess();

        [DllImport("kernel32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        static extern bool TerminateProcess(IntPtr hProcess, uint uExitCode);

        // Arrête ce programme tout de suite, sans passer par le rapport d'erreurs de Windows.
        public static void Arreter(int code)
        {
            try { TerminateProcess(GetCurrentProcess(), (uint)code); } catch { }
        }
    }

    // Les programmes en cours : le jeu, l'outil, la fenêtre de l'ancien lanceur.
    static class Programmes
    {
        // (Remplaçable pendant un essai.)
        public static Func<bool> JeuEnCoursEssai;

        public static bool JeuEnCours()
        {
            if (JeuEnCoursEssai != null) return JeuEnCoursEssai();
            // (Depuis le 12 déc. 2026, le jeu tourne aussi dans vodka.exe ; larp est son ancêtre.)
            foreach (string nom in new[] { "victory", "game_scarlett_master", "vodka", "larp" })
            {
                try
                {
                    Process[] p = Process.GetProcessesByName(nom);
                    bool oui = p.Length > 0;
                    foreach (Process x in p) x.Dispose();
                    if (oui) return true;
                }
                catch { }
            }
            return false;
        }

        // La fenêtre du lanceur PowerShell tient un verrou nommé tant qu'elle est ouverte.
        public static bool AncienLanceurOuvert()
        {
            try
            {
                Mutex m;
                if (Mutex.TryOpenExisting("HNH-build-lanceur", out m)) { m.Dispose(); return true; }
            }
            catch { }
            return false;
        }

        public sealed class Resultat
        {
            public int Code = -1;
            public string Sortie = "";
            public string Erreurs = "";
            public bool Lance;
            public bool DelaiDepasse;
            public string Probleme;
        }

        // Lance un programme sans fenêtre, attend sa fin (au plus delaiMs) et rend ce qu'il a écrit.
        public static Resultat Executer(string exe, string arguments, int delaiMs, IDictionary<string, string> environnement = null, string dossier = null)
        {
            var r = new Resultat();
            var psi = new ProcessStartInfo(exe, arguments);
            psi.UseShellExecute = false;
            psi.CreateNoWindow = true;
            psi.WindowStyle = ProcessWindowStyle.Hidden;
            psi.RedirectStandardOutput = true;
            psi.RedirectStandardError = true;
            psi.RedirectStandardInput = true;
            psi.StandardOutputEncoding = Encoding.UTF8;
            psi.StandardErrorEncoding = Encoding.UTF8;
            if (dossier != null) psi.WorkingDirectory = dossier;
            if (environnement != null) foreach (var kv in environnement) psi.EnvironmentVariables[kv.Key] = kv.Value;
            var sw = Stopwatch.StartNew();
            try
            {
                using (var p = new Process())
                {
                    p.StartInfo = psi;
                    var so = new StringBuilder();
                    var se = new StringBuilder();
                    p.OutputDataReceived += (s, e) => { if (e.Data != null) lock (so) so.AppendLine(e.Data); };
                    p.ErrorDataReceived += (s, e) => { if (e.Data != null) lock (se) se.AppendLine(e.Data); };
                    p.Start();
                    r.Lance = true;
                    try { p.StandardInput.Close(); } catch { }
                    p.BeginOutputReadLine();
                    p.BeginErrorReadLine();
                    if (!p.WaitForExit(delaiMs))
                    {
                        r.DelaiDepasse = true;
                        try { p.Kill(); } catch { }
                        p.WaitForExit(3000);
                    }
                    else
                    {
                        p.WaitForExit();
                        r.Code = p.ExitCode;
                    }
                    lock (so) r.Sortie = so.ToString();
                    lock (se) r.Erreurs = se.ToString();
                }
            }
            catch (Exception e)
            {
                r.Probleme = e.Message;
            }
            Journal.Info("Programme lancé : \"" + exe + "\" " + arguments + " -> " +
                (r.Probleme != null ? "impossible (" + r.Probleme + ")" : r.DelaiDepasse ? "arrêté après " + delaiMs + " ms sans réponse" : "code de sortie " + r.Code) +
                " en " + sw.ElapsedMilliseconds + " ms");
            return r;
        }
    }
}
