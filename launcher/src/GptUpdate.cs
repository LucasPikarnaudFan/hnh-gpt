// HNH GPT Launcher | .NET Framework 4.8. Aucune commande ne reçoit de chemin cible.
using System;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;

namespace Hnh
{
    static partial class GptUpdate
    {
        const string Asset = "HNH-GPT-Launcher.exe";
        const string App = "HNH GPT Launcher.exe";
        const string Switch = "--hnh-gpt-update-helper";
        const string Work = ".hnh-gpt-update";
        const string Before = "avant.exe";
        const string Marker = "attente.txt";
        const string Restart = "relance.txt";
        internal const string Direct="--jouer";
        const string RepriseJeu="jouer-apres-maj.txt";
        const string Last = "precedent.txt";
        const string Skip = "ignore.txt";
        static readonly Version Minimum = new Version(1, 7, 2, 0);
        // Une édition privée peut déjà occuper le nom historique. Elle reste intacte.
        // Seuls le programme public et son assistant changent alors de répertoire.
        static string InstallationPublique(string profil) {
            var normal=Path.Combine(profil,App);
            var publicDir=Path.Combine(profil,"Launcher-public");
            var p=Path.Combine(publicDir,App);
            var self=typeof(GptUpdate).Assembly.Location;
            if(Same(self,p)||self.StartsWith(Path.Combine(publicDir,Work)+Path.DirectorySeparatorChar,StringComparison.OrdinalIgnoreCase))
                return publicDir;
            if(Same(self,normal))return profil;
            if(File.Exists(normal)&&!File.Exists(normal+".sig"))return publicDir;
            if(!File.Exists(normal)&&File.Exists(p)&&File.Exists(p+".sig"))return publicDir;
            return profil;
        }
        internal static string Repertoire {get{return Root;}}
        static readonly string Root = InstallationPublique(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile),
            "Documents", "Codex", "HNH-GPT-local"));
        static readonly string Installed = Path.Combine(Root, App);
        static readonly string Area = Path.Combine(Root, Work);
        static readonly Assembly Self = typeof(GptUpdate).Assembly;
        static Version Current { get { return Self.GetName().Version; } }
        static bool rollbackRequested;
        static string scheduled;
        static Process scheduledHelper;

        // Le fil HTTP compte les octets. L'interface lit ces compteurs à son rythme.
        internal sealed class Attempt
        {
            internal volatile string Stage = "Recherche sur GitHub…";
            internal long Received, Total = -1;
            internal bool CurrentVersion, Jouer, Reseau;
            internal string ReadyId;
            internal void Transferred(long bytes, long length)
            {
                Interlocked.Exchange(ref Total, length);
                Interlocked.Exchange(ref Received, bytes);
            }
        }

        static bool Same(string a, string b)
        {
            return !string.IsNullOrWhiteSpace(a) && string.Equals(Path.GetFullPath(a).TrimEnd('\\'),
                Path.GetFullPath(b).TrimEnd('\\'), StringComparison.OrdinalIgnoreCase);
        }

        static void Regular(string path)
        {
            if ((File.GetAttributes(path) & FileAttributes.ReparsePoint) != 0)
                throw new IOException("Lien refusé.");
        }

        static void CheckFolders()
        {
            for (var dir = new DirectoryInfo(Root); dir != null; dir = dir.Parent) Regular(dir.FullName);
            Regular(Installed);
            Directory.CreateDirectory(Area);
            Regular(Area);
        }

        static bool Launcher(string root)
        {
            return !string.IsNullOrEmpty(root) && Path.IsPathRooted(root) && Same(root, Root)
                && Same(Self.Location, Installed) && Current >= Minimum && Current.Revision == 0;
        }

        static string Tag(Version v) { return "v" + v.ToString(3); }

        internal static Version ParseTag(string s)
        {
            Version v;
            if (s == null || !Regex.IsMatch(s, @"\Av[0-9]{1,5}\.[0-9]{1,5}\.[0-9]{1,5}\z")
                || !Version.TryParse(s.Substring(1) + ".0", out v) || Tag(v) != s
                || v < Minimum || v.Major > 65534 || v.Minor > 65534 || v.Build > 65534) return null;
            return v;
        }

        static bool ValidId(string id) { return id != null && Regex.IsMatch(id, @"\A[a-f0-9]{32}\z"); }
        static string Id() { return Guid.NewGuid().ToString("N"); }
        static string Job(string id)
        {
            if (!ValidId(id)) throw new InvalidDataException();
            string path = Path.Combine(Area, id);
            Regular(path);
            return path;
        }

        static string Read(string name)
        {
            string path = Path.Combine(Area, name);
            if (!File.Exists(path)) return "";
            Regular(path);
            if (new FileInfo(path).Length > 128) throw new InvalidDataException();
            return File.ReadAllText(path, Encoding.ASCII);
        }

        // Même volume. Renommer atomiquement sans demander de modifier les ACL.
        [DllImport("kernel32.dll", EntryPoint = "MoveFileExW", CharSet = CharSet.Unicode,
            ExactSpelling = true, SetLastError = true)]
        static extern bool MoveFileEx(string from, string to, int flags);

        internal static void Swap(string source, string destination)
        {
            Regular(source);
            if (File.Exists(destination)) Regular(destination);
            if (MoveFileEx(source, destination, 0x1 | 0x8)) return;
            int code = Marshal.GetLastWin32Error();
            Journal.Info("Renommage impossible (" + code.ToString(CultureInfo.InvariantCulture) + ") : " + destination);
            if (source.EndsWith(".tmp", StringComparison.Ordinal)) try { File.Delete(source); } catch (IOException) { } catch (UnauthorizedAccessException) { }
            bool programme = destination.EndsWith(".exe", StringComparison.OrdinalIgnoreCase) || destination.EndsWith(".dll", StringComparison.OrdinalIgnoreCase);
            throw new IOException(programme ? Langue.L("Un fichier de cette version n’a pas pu être remplacé. Ferme le jeu et réessaie.", "A file of this version could not be replaced. Close the game and try again.")
                : Langue.L("Le réglage n’a pas pu être enregistré. Ferme le jeu et réessaie.", "The setting could not be saved. Close the game and try again."));
        }

        static void Write(string name, string value)
        {
            string tmp = Path.Combine(Area, Id() + ".tmp");
            using (var f = new FileStream(tmp, FileMode.CreateNew, FileAccess.Write, FileShare.None))
            {
                byte[] bytes = Encoding.ASCII.GetBytes(value);
                f.Write(bytes, 0, bytes.Length);
                f.Flush(true);
            }
            Swap(tmp, Path.Combine(Area, name));
        }

        static FileStream Gate()
        {
            return new FileStream(Path.Combine(Area, "verrou"), FileMode.OpenOrCreate, FileAccess.ReadWrite, FileShare.None);
        }

        static string PublicKey()
        {
            using (var s = Self.GetManifestResourceStream("gpt-public.xml"))
            {
                if (s == null) throw new InvalidDataException();
                using (var r = new StreamReader(s, Encoding.UTF8)) return r.ReadToEnd();
            }
        }

        internal static Version Verified(string exe, string sig)
        {
            Regular(exe);
            Regular(sig);
            using (var f = new FileStream(exe, FileMode.Open, FileAccess.Read, FileShare.Read))
            using (var rsa = new RSACryptoServiceProvider())
            {
                rsa.PersistKeyInCsp = false;
                rsa.FromXmlString(PublicKey());
                if (rsa.KeySize < 2048 || new FileInfo(sig).Length != rsa.KeySize / 8 ||
                    f.Length < 1024 || f.Length > 256L * 1024 * 1024 ||
                    !rsa.VerifyData(f, File.ReadAllBytes(sig), HashAlgorithmName.SHA256, RSASignaturePadding.Pkcs1))
                    throw new InvalidDataException();
                Version v = AssemblyName.GetAssemblyName(exe).Version;
                if (v == null || v < Minimum || v.Revision != 0) throw new InvalidDataException();
                return v;
            }
        }

        static bool Playing()
        {
            Mutex session;
            if(Mutex.TryOpenExisting("HNH-GPT-session",out session)) {session.Dispose();return true;}
            foreach (string name in new[] { "vodka", Gpt.R2Name, "larp", "larp-coop", "victory", "game_scarlett_master", "SessionDuo" })
            {
                Process[] ps = Process.GetProcessesByName(name);
                foreach (var p in ps) p.Dispose();
                if (ps.Length != 0) return true;
            }
            return File.Exists(@"C:\GTA6-PC\journal\banc\BANC-EN-COURS");
        }

        static string NewJob()
        {
            string id = Id();
            Directory.CreateDirectory(Path.Combine(Area, id));
            Job(id);
            return id;
        }

        static void SaveRunning(string dir, bool online)
        {
            string before = Path.Combine(dir, Before);
            File.Copy(Installed, before);
            if (File.Exists(Installed + ".sig"))
            {
                Regular(Installed + ".sig");
                File.Copy(Installed + ".sig", before + ".sig");
            }
            else if (online)
            {
                string sig = Path.Combine(dir, "signature");
                Directory.CreateDirectory(sig);
                Regular(sig);
                Download(sig,Tag(Current),true);
                File.Copy(Path.Combine(sig, Asset + ".sig"), before + ".sig");
            }
            if (Verified(before, before + ".sig") != Current) throw new InvalidDataException();
        }

        // Le même exécutable signé sert de copie de secours et d'assistant.
        // Il n'accepte qu'un PID, un identifiant local aléatoire et un tag strict.
        static bool Schedule(string id, Version version, bool rollback)
        {
            string dir = Job(id);
            string helper = Path.Combine(dir, Before);
            string next = Path.Combine(dir, Asset);
            if (Verified(next, next + ".sig") != version) throw new InvalidDataException();
            using (Gate())
            {
                if (!rollback && (rollbackRequested || Read(Skip) == Tag(version))) return false;
                if (rollback && Playing()) return false;
                using (File.OpenRead(helper))
                {
                    if (!SameBytes(helper, Installed) || Verified(helper, helper + ".sig") != Current)
                        throw new InvalidDataException();
                    Write(Marker, id);
                    string args = Switch + " " + Process.GetCurrentProcess().Id.ToString(CultureInfo.InvariantCulture)
                        + " " + id + " " + Tag(version) + " " + (rollback ? "retour" : "maj");
                    var process = Process.Start(new ProcessStartInfo(helper, args)
                        { UseShellExecute = false, CreateNoWindow = true, WorkingDirectory = dir });
                    if (process == null) throw new IOException();
                    scheduledHelper?.Dispose();
                    scheduledHelper = process;
                    scheduled=id;
                    if (rollback) rollbackRequested = true;
                }
                return true;
            }
        }

        public static string Check(string root, bool install)
        {
            return CheckCore(root,install,new Attempt());
        }

        internal static string CheckCore(string root, bool install, Attempt attempt)
        {
            try
            {
                if (!Launcher(root)) return "Mise à jour inactive hors du dossier HNH GPT.";
                CheckFolders();
                string tag = LatestTag();
                Version next = ParseTag(tag);
                if (next == null) return "Version GitHub non reconnue. Installation inchangée.";
                attempt.CurrentVersion = next <= Current;
                if (next < Current) return "Le launcher local " + Tag(Current) + " est à jour. La version stable sur GitHub est " + tag + ".";
                if (next == Current) return "HNH GPT Launcher " + Tag(Current) + " est à jour.";
                if (Read(Skip) == tag) return "Version " + tag + " ignorée après ton retour en arrière.";
                if (!install) return "Mise à jour disponible " + tag + ".";
                string pending=Read(Marker);
                if(ValidId(pending) && scheduled==pending && scheduledHelper!=null && !scheduledHelper.HasExited) {
                    attempt.Stage="Vérification de la mise à jour téléchargée…";
                    string staged=Path.Combine(Job(pending),Asset);
                    if(File.Exists(staged) && Verified(staged,staged+".sig")==next && !rollbackRequested && scheduled==pending) {
                        attempt.ReadyId=pending;
                        return "Mise à jour " + tag + " déjà prête. Clique sur « Mettre à jour » pour redémarrer.";
                    }
                }
                string id = NewJob(), dir = Job(id);
                attempt.Stage="Récupération de la signature de "+tag+"…";
                DownloadPackage(dir,tag,false,attempt);
                attempt.Stage="Vérification de la signature et préparation du retour…";
                SaveRunning(dir, true);
                if (!Schedule(id, next, false)) return "Mise à jour suspendue.";
                attempt.ReadyId=id;
                return "Mise à jour " + tag + " vérifiée. Installation à la fermeture. Clique sur « Mettre à jour » pour redémarrer maintenant.";
            }
            catch (Exception ex) when (ex is InvalidDataException || ex is CryptographicException || ex is BadImageFormatException)
            { return "Signature ou version non valide. Installation inchangée."; }
            catch (FileNotFoundException) { return "Fichier de mise à jour absent. Installation inchangée."; }
            catch { attempt.Reseau=true;return "Mise à jour indisponible. Vérifie ta connexion à GitHub. Tu peux continuer hors ligne."; }
        }

        // La fenêtre demande la relance seulement après vérification, hors partie.
        internal static bool RequestRestart(Attempt attempt)
        {
            if (!ValidId(attempt.ReadyId) || rollbackRequested || Playing()) return false;
            using (Gate())
            {
                if (scheduled != attempt.ReadyId || Read(Marker) != scheduled ||
                    scheduledHelper == null || scheduledHelper.HasExited || Playing()) return false;
                Write(RepriseJeu,attempt.Jouer?scheduled:"");
                Write(Restart, scheduled);
                return true;
            }
        }

        public static bool Rollback(string root)
        {
            try
            {
                if (!Launcher(root) || Playing()) return false;
                CheckFolders();
                string previous = Path.Combine(Job(Read(Last)), Before);
                Version target = Verified(previous, previous + ".sig");
                if (target >= Current) return false;
                string id = NewJob(), dir = Job(id);
                File.Copy(previous, Path.Combine(dir, Asset));
                File.Copy(previous + ".sig", Path.Combine(dir, Asset + ".sig"));
                SaveRunning(dir, false);
                return Schedule(id, target, true);
            }
            catch { return false; }
        }

        static bool SameBytes(string a, string b)
        {
            using (var hash = SHA256.Create())
            using (var f = File.OpenRead(a))
            using (var g = File.OpenRead(b))
                return Convert.ToBase64String(hash.ComputeHash(f)) == Convert.ToBase64String(hash.ComputeHash(g));
        }

        // Relance uniquement la version signée du dossier fixe après le remplacement.
        public static bool RunHelper(string[] args)
        {
            if (args == null || args.Length == 0 || args[0] != Switch) return false;
            try
            {
                int pid;
                if (args.Length != 5 || !int.TryParse(args[1], NumberStyles.None, CultureInfo.InvariantCulture, out pid) ||
                    pid <= 0 || !ValidId(args[2]) || (args[4] != "maj" && args[4] != "retour")) return true;
                string id = args[2];
                Version target = ParseTag(args[3]);
                bool rollback = args[4] == "retour";
                if (target == null || (rollback ? target >= Current : target <= Current)) return true;
                string helper = Path.Combine(Area, id, Before);
                if (!Same(Self.Location, helper)) return true;
                CheckFolders();
                string dir = Job(id);
                if (Read(Marker) != id || !SameBytes(helper, Installed)) return true;
                try
                {
                    using (var parent = Process.GetProcessById(pid))
                    {
                        if (!Same(parent.MainModule.FileName, Installed)) return true;
                        parent.WaitForExit();
                    }
                }
                catch (ArgumentException) { } // La fermeture a précédé le démarrage de l'assistant.
                catch (InvalidOperationException) { }
                bool deferred = false;
                for (int i = 0; i < 720 && Playing(); ++i)
                {
                    deferred = true;
                    if (Read(Marker) != id) return true;
                    Thread.Sleep(5000);
                }
                CheckFolders();
                using (Gate())
                {
                    string incoming = Path.Combine(Job(id), Asset);
                    if (Read(Marker) != id || Playing() || !SameBytes(helper, Installed)
                        || Verified(helper, helper + ".sig") != Current
                        || Verified(incoming, incoming + ".sig") != target) return true;
                    if (rollback)
                    {
                        if (!SameBytes(incoming, Path.Combine(Job(Read(Last)), Before))) return true;
                    }
                    else if (Read(Skip) == Tag(target)) return true;
                    if (Playing()) return true;
                    string state = rollback ? Skip : Last;
                    string old = Read(state);
                    Write(state, rollback ? Tag(Current) : id);
                    bool signatureChanged = false;
                    try
                    {
                        Swap(incoming + ".sig", Installed + ".sig");
                        signatureChanged = true;
                        if (Playing()) throw new IOException();
                        Swap(incoming, Installed);
                    }
                    catch
                    {
                        Write(state, old);
                        if (signatureChanged)
                        {
                            string oldSig = Path.Combine(dir, "restore.sig");
                            File.Copy(helper + ".sig", oldSig);
                            Swap(oldSig, Installed + ".sig");
                        }
                        throw;
                    }
                    Write(Marker, "");
                    if (!rollback && !deferred && Read(Restart) == id)
                    {
                        bool jouer=Read(RepriseJeu)==id;
                        Write(RepriseJeu,"");
                        Write(Restart, "");
                        using (File.OpenRead(Installed))
                        {
                            if (Verified(Installed, Installed + ".sig") == target && !Playing())
                                using (Process.Start(new ProcessStartInfo(Installed,jouer?Direct:"")
                                    { WorkingDirectory = Root, UseShellExecute = false })) { }
                        }
                    }
                }
            }
            catch { /* Aucun lancement de substitution en cas d'échec. */ }
            return true;
        }
    }
}
