// HNH Launcher : le manifeste d'une source d'installation (hnh-source.json) et l'accès à une source.
// Le format est décrit dans FORMAT.md.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Text;

namespace Hnh
{
    sealed class FichierManifeste
    {
        public string Chemin;        // relatif, barres obliques : « outil/victory.exe »
        public long Taille;
        public string Sha256;        // 64 chiffres hexadécimaux, minuscules
        public DateTime ModifieUtc;  // date du fichier d'origine (DateTime.MinValue : inconnue)
        public string Racine;        // « installation » (défaut) ou « donnees » (%LOCALAPPDATA%\victory)
        public string Partie;        // « outil » ou « jeu »

        public bool VersDonnees { get { return Racine == Manifeste.RacineDonnees; } }

        // Où le fichier est rangé dans la source, sous « fichiers\ ».
        public string CheminDansSource
        {
            get { return Path.Combine("fichiers", (VersDonnees ? "@donnees\\" : "") + Chemin.Replace('/', '\\')); }
        }

        // Où le fichier va sur ce PC.
        public string CheminLocal(string racineInstallation)
        {
            string racine = VersDonnees ? Chemins.DonneesOutil : racineInstallation;
            return Path.Combine(racine, Chemin.Replace('/', '\\'));
        }

        public string Cle { get { return (VersDonnees ? "@donnees/" : "") + Chemin.ToLowerInvariant(); } }
    }

    sealed class Manifeste
    {
        public const int FormatConnu = 1;
        public const string NomFichier = "hnh-source.json";
        public const string RacineInstallation = "installation";
        public const string RacineDonnees = "donnees";

        public int Format = FormatConnu;
        public string Date = "";
        public string GenerePar = "";
        public string LauncherVersion = "";
        public string LauncherFichier = Appli.NomExe;
        public long LauncherTaille;
        public string LauncherSha256 = "";
        public string VersionOutil = "";
        public string VersionJeu = "";
        public readonly List<FichierManifeste> Fichiers = new List<FichierManifeste>();

        public bool AUnLauncher { get { return !string.IsNullOrEmpty(LauncherVersion) && !string.IsNullOrEmpty(LauncherSha256); } }

        public long TailleTotale
        {
            get { long t = 0; foreach (var f in Fichiers) t += f.Taille; return t; }
        }

        // Le jeu ne passe que par le partage chiffré du launcher, à la maison ou par Radmin VPN (règle 22,
        // 12 déc. 2026 vers 19h35) : la liste d'un dossier du réseau (\\PC\partage, lecteur réseau) est
        // lue sans sa partie « jeu », comme celle d'un partage joint par un autre chemin (Partage.cs).
        public const string JeuParLeReseau = "le jeu ne passe que par le launcher, avec le code (« Installer le jeu », « Depuis le PC qui partage » : réseau de la maison ou Radmin VPN) : jamais par un dossier partagé, un autre VPN, Internet ni GitHub";

        public static string SansLeJeu(string texte)
        {
            if (texte == null) return null;
            Manifeste m = Lire(texte);
            int avant = m.Fichiers.Count;
            m.Fichiers.RemoveAll(f => f.Partie == "jeu");
            if (m.Fichiers.Count == avant && m.VersionJeu.Length == 0) return texte;
            m.VersionJeu = "";
            return m.Ecrire();
        }

        // Un chemin de la source (sous « fichiers\ ») qui est un fichier du jeu.
        public static bool EstDuJeu(string cheminDansSource)
        {
            string c = (cheminDansSource ?? "").Replace('/', '\\').TrimStart('\\').ToLowerInvariant();
            while (c.StartsWith(".\\", StringComparison.Ordinal)) c = c.Substring(2);
            return c.StartsWith("fichiers\\jeu\\", StringComparison.Ordinal) || c == "fichiers\\jeu";
        }

        // Un chemin relatif sûr : pas de lecteur, pas de « .. », pas de nom réservé. Rend null sinon.
        public static string CheminSur(string chemin)
        {
            if (string.IsNullOrWhiteSpace(chemin)) return null;
            string c = chemin.Trim().Replace('\\', '/');
            while (c.StartsWith("./", StringComparison.Ordinal)) c = c.Substring(2);
            if (c.StartsWith("/", StringComparison.Ordinal) || c.Contains(":") || c.Contains("//")) return null;
            if (c.Length > 240) return null;
            foreach (string morceau in c.Split('/'))
            {
                if (morceau.Length == 0 || morceau == "." || morceau == "..") return null;
                if (morceau.IndexOfAny(Path.GetInvalidFileNameChars()) >= 0) return null;
                if (morceau.EndsWith(" ", StringComparison.Ordinal) || morceau.EndsWith(".", StringComparison.Ordinal)) return null;
                string nu = morceau.Split('.')[0].ToUpperInvariant();
                if (nu == "CON" || nu == "PRN" || nu == "AUX" || nu == "NUL" || (nu.Length == 4 && (nu.StartsWith("COM") || nu.StartsWith("LPT")) && char.IsDigit(nu[3]))) return null;
            }
            return c;
        }

        public static bool ShaValide(string s)
        {
            if (s == null || s.Length != 64) return false;
            foreach (char c in s) if (!((c >= '0' && c <= '9') || (c >= 'a' && c <= 'f') || (c >= 'A' && c <= 'F'))) return false;
            return true;
        }

        public static string DateIso(DateTime utc)
        {
            return utc.ToString("yyyy-MM-ddTHH:mm:ss.fffffffZ", CultureInfo.InvariantCulture);
        }

        static DateTime LireDate(string s)
        {
            DateTime d;
            if (!string.IsNullOrEmpty(s) && DateTime.TryParse(s, CultureInfo.InvariantCulture, DateTimeStyles.AdjustToUniversal | DateTimeStyles.AssumeUniversal, out d)) return d;
            return DateTime.MinValue;
        }

        // Lit un manifeste. Une entrée douteuse (chemin dangereux, empreinte illisible) fait refuser
        // tout le manifeste : on n'installe pas à partir d'une liste à moitié comprise.
        public static Manifeste Lire(string texte)
        {
            object o = Json.Lire(texte);
            if (!(o is JsonObjet)) throw new FormatException("le manifeste n'est pas un objet JSON");
            var m = new Manifeste();
            m.Format = (int)(Json.Entier(o, "format") ?? 0);
            if (m.Format < 1) throw new FormatException("le manifeste ne dit pas son format");
            if (m.Format > FormatConnu) throw new FormatException("ce manifeste est d'un format plus récent (" + m.Format + ") que ce launcher (" + FormatConnu + ") : mets d'abord le launcher à jour");
            m.Date = Json.Txt(o, "date", "");
            m.GenerePar = Json.Txt(o, "genere_par", "");
            JsonObjet l = Json.Obj(o, "launcher");
            if (l != null)
            {
                m.LauncherVersion = Json.Txt(l, "version", "");
                m.LauncherFichier = Json.Txt(l, "fichier", Appli.NomExe);
                m.LauncherTaille = Json.Entier(l, "taille") ?? 0;
                m.LauncherSha256 = (Json.Txt(l, "sha256", "") ?? "").ToLowerInvariant();
                if (m.LauncherSha256.Length > 0 && !ShaValide(m.LauncherSha256)) throw new FormatException("empreinte du launcher illisible");
                if (CheminSur(m.LauncherFichier) == null || m.LauncherFichier.Contains("/") || m.LauncherFichier.Contains("\\")) throw new FormatException("nom du launcher refusé : " + m.LauncherFichier);
            }
            var vus = new HashSet<string>(StringComparer.Ordinal);
            foreach (string partie in new[] { "outil", "jeu" })
            {
                JsonObjet p = Json.Obj(o, partie);
                if (p == null) continue;
                string v = Json.Txt(p, "version", "");
                if (partie == "outil") m.VersionOutil = v; else m.VersionJeu = v;
                List<object> fichiers = Json.Liste(p, "fichiers");
                if (fichiers == null) continue;
                foreach (object e in fichiers)
                {
                    var f = new FichierManifeste();
                    f.Partie = partie;
                    string brut = Json.Txt(e, "chemin", null);
                    f.Chemin = CheminSur(brut);
                    if (f.Chemin == null) throw new FormatException("chemin refusé dans le manifeste : « " + brut + " »");
                    long? taille = Json.Entier(e, "taille");
                    if (taille == null || taille < 0) throw new FormatException("taille absente pour « " + f.Chemin + " »");
                    f.Taille = taille.Value;
                    f.Sha256 = (Json.Txt(e, "sha256", "") ?? "").ToLowerInvariant();
                    if (!ShaValide(f.Sha256)) throw new FormatException("empreinte SHA-256 illisible pour « " + f.Chemin + " »");
                    f.ModifieUtc = LireDate(Json.Txt(e, "modifie", ""));
                    string racine = Json.Txt(e, "racine", RacineInstallation);
                    if (racine != RacineInstallation && racine != RacineDonnees) throw new FormatException("racine inconnue « " + racine + " » pour « " + f.Chemin + " »");
                    f.Racine = racine;
                    if (!vus.Add(f.Cle)) throw new FormatException("fichier listé deux fois : « " + f.Chemin + " »");
                    m.Fichiers.Add(f);
                }
            }
            return m;
        }

        public string Ecrire()
        {
            var o = new JsonObjet();
            o["format"] = (long)Format;
            o["date"] = Date;
            o["genere_par"] = GenerePar;
            if (AUnLauncher)
                o["launcher"] = new JsonObjet().Avec("version", LauncherVersion).Avec("fichier", LauncherFichier).Avec("taille", LauncherTaille).Avec("sha256", LauncherSha256);
            foreach (string partie in new[] { "outil", "jeu" })
            {
                var liste = new List<object>();
                long total = 0;
                foreach (FichierManifeste f in Fichiers)
                {
                    if (f.Partie != partie) continue;
                    var e = new JsonObjet().Avec("chemin", f.Chemin).Avec("taille", f.Taille).Avec("sha256", f.Sha256);
                    if (f.ModifieUtc != DateTime.MinValue) e["modifie"] = DateIso(f.ModifieUtc);
                    if (f.VersDonnees) e["racine"] = RacineDonnees;
                    liste.Add(e);
                    total += f.Taille;
                }
                o[partie] = new JsonObjet().Avec("version", partie == "outil" ? VersionOutil : VersionJeu).Avec("nombre", (long)liste.Count).Avec("taille_totale", total).Avec("fichiers", liste);
            }
            return Json.Ecrire(o);
        }
    }

    // L'accès à une source d'installation : un dossier (disque local, clé USB, partage réseau ;
    // SourceDossier) ou un autre PC de la maison qui partage ses mises à jour (SourceReseau,
    // dans Partage.cs). Toute erreur de lecture est une IOException.
    interface ISourceFichiers
    {
        // Ce qu'on dit de la source à l'écran.
        string Description { get; }
        // Vrai si la source répond ; sinon « raison » dit pourquoi, en clair.
        bool EstJoignable(out string raison);
        // Le texte du manifeste, ou null s'il n'y en a pas.
        string LireManifeste();
        // Ouvre un fichier de la source (chemin relatif à sa racine) à partir de cette position.
        Stream Ouvrir(string cheminRelatif, long position);
        // Sa taille, ou -1 s'il n'existe pas.
        long Taille(string cheminRelatif);
    }

    sealed class SourceDossier : ISourceFichiers
    {
        public readonly string Dossier;

        public SourceDossier(string dossier) { Dossier = Chemins.Propre(dossier); }

        public string Description { get { return Dossier; } }

        public string CheminManifeste { get { return Path.Combine(Dossier, Manifeste.NomFichier); } }
        public string DossierFichiers { get { return Path.Combine(Dossier, "fichiers"); } }

        public bool EstUnPartage { get { return Dossier.StartsWith("\\\\", StringComparison.Ordinal); } }

        // \\PC\partage, ou un lecteur réseau (Z: relié à un autre PC) : le jeu n'y est jamais pris.
        public bool SurLeReseau
        {
            get
            {
                if (EstUnPartage) return true;
                try { return Dossier.Length >= 3 && Natif.GetDriveType(Dossier.Substring(0, 3)) == 4; } catch { return false; }
            }
        }

        public bool EstJoignable(out string raison)
        {
            raison = null;
            if (string.IsNullOrEmpty(Dossier)) { raison = "aucun dossier de source n'est choisi"; return false; }
            try
            {
                if (Directory.Exists(Dossier))
                {
                    // (Un dossier qui existe mais qu'on n'a pas le droit de lire lève ici.)
                    using (var e = Directory.EnumerateFileSystemEntries(Dossier).GetEnumerator()) { e.MoveNext(); }
                    return true;
                }
                raison = EstUnPartage
                    ? "le dossier réseau ne répond pas (PC éteint, autre réseau, ou accès à autoriser)"
                    : "le dossier n'existe pas (clé USB ou disque non branché ?)";
            }
            catch (UnauthorizedAccessException) { raison = "accès refusé : Windows demande un nom et un mot de passe pour ce dossier"; }
            catch (Exception e) { raison = e.Message; }
            return false;
        }

        public string LireManifeste()
        {
            string f = CheminManifeste;
            if (!File.Exists(f)) return null;
            string texte = File.ReadAllText(f, Encoding.UTF8);
            return SurLeReseau ? Manifeste.SansLeJeu(texte) : texte;
        }

        public Stream Ouvrir(string cheminRelatif, long position)
        {
            if (SurLeReseau && Manifeste.EstDuJeu(cheminRelatif)) throw new IOException(Manifeste.JeuParLeReseau);
            var f = new FileStream(Path.Combine(Dossier, cheminRelatif), FileMode.Open, FileAccess.Read, FileShare.Read, 4096, FileOptions.SequentialScan);
            if (position > 0) f.Seek(position, SeekOrigin.Begin);
            return f;
        }

        public long Taille(string cheminRelatif)
        {
            try
            {
                var i = new FileInfo(Path.Combine(Dossier, cheminRelatif));
                return i.Exists ? i.Length : -1;
            }
            catch { return -1; }
        }

        // Demande à Windows de se connecter au partage : c'est lui qui montre sa propre boîte
        // (nom, mot de passe, « mémoriser ») ; l'application ne voit ni ne garde aucun mot de passe.
        public int ConnecterPartage(IntPtr fenetre)
        {
            string[] parts = Dossier.TrimStart('\\').Split('\\');
            if (parts.Length < 2) return -1;
            var nr = new Natif.NETRESOURCE();
            nr.dwType = Natif.RESOURCETYPE_DISK;
            nr.lpRemoteName = "\\\\" + parts[0] + "\\" + parts[1];
            int code = Natif.WNetAddConnection3(fenetre, ref nr, null, null, Natif.CONNECT_INTERACTIVE);
            Journal.Info("Connexion au partage " + nr.lpRemoteName + " demandée à Windows : code " + code);
            return code;
        }
    }
}
