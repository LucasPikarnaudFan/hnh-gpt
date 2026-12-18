// HNH Launcher : le pack HNH-Setup (point 6.6 de la demande), pour les autres PC.
// Le pack est un dossier (et le même en .zip) :
//   HNH-Setup.exe     le launcher lui-même ; lancé depuis ce dossier, il ouvre « Installer le jeu »
//   LISEZMOI.html     le guide, en français simple
//   paquet\HNH-…\     une publication signée (hnh-publication.json, .sig, un fichier par contenu)
// Ce qui part : le launcher et notre build VODKA (outil\vodka), avec les textes de licence des runtimes
// de tiers et le runtime Visual C++ (fichiers redistribuables de Visual Studio, à côté de vodka.exe).
// Ce qui ne part jamais : le jeu, le dump, le cache, les réglages, touches et journaux de ce PC, les
// symboles de débogage (vodka.pdb), les scripts de VODKA qui téléchargent, le jeton GitHub. Le choix
// se fait par une liste de ce qui part (tout fichier inconnu reste ici), puis par Classement.Jamais,
// puis par le contrôle « nom et taille d'un fichier du jeu de ce PC ».
//   "HNH Launcher.exe" --preparer-setup <sortie> --vodka <outil\hnh-vodka> --version HNH-AAAA.MM.JJ.N --cle-windows
//       [--vodka-officiel <release officielle de VODKA extraite>] [--regle-33]
// (1.7.0, mission du 14 déc., paragraphe 7) Par défaut, la publication ne porte que nos fichiers : notre vodka.exe, notre
// launch-banc.ps1, BUILD.txt, SOURCES.txt, le texte de la GPL et les notices de licence qui accompagnent vodka.exe. Les
// fichiers officiels de VODKA (shader-replace, CHANGELOG.md, README.md, et pour « VODKA » son vodka.exe) viennent de la
// release de son auteur, les runtimes de leur source officielle ; le runtime Visual C++ n'est plus fourni (chaque PC prend
// celui de Microsoft : le launcher donne le lien officiel s'il manque). --regle-33 : comme la 1.6.1 (retour arrière).
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;

namespace Hnh
{
    sealed class OptionsSetup
    {
        public string Vodka = "";              // notre build : le dossier qui porte VODKA\vodka.exe et BUILD.txt (outil\hnh-vodka)
        public string Sortie = "";             // où ranger HNH-Setup\ et HNH-Setup.zip
        public string Version = "";            // HNH-AAAA.MM.JJ.N
        public string Precedente = "";
        public Func<byte[], byte[]> Signer;
        public string ExeLauncher;             // null : le launcher qui tourne
        public string RedistVc;                // null : celui de Visual Studio sur ce PC
        public string DossierJeu;              // le jeu de ce PC (contrôle des noms et tailles), facultatif
        public bool SansZip;
        // Un dossier VODKA qui a les textes de licence des runtimes de tiers (outil\hnh-vodka\VODKA) : pris pour
        // ceux de ce paquet qui n'en ont pas, quand leurs fichiers sont les mêmes (noms et tailles). Facultatif.
        public string Licences;
        // (1.7.0) true : la règle 33 de la 1.6.1 (fichiers officiels de VODKA et runtime Visual C++ dans la release) ;
        // false (défaut) : le paragraphe 7 de la mission du 14 déc. (Publication.Paragraphe7).
        public bool Regle33;
        // (1.7.0) La release officielle de VODKA, extraite (le dossier qui a son vodka.exe), lue seulement : « VODKA » s'en fait.
        public string VodkaOfficiel;
    }

    sealed class BilanSetup
    {
        public bool Reussi;
        public string Message = "";
        public string Dossier = "", Zip = "";
        public ManifestePublication M;
        public ManifestePublication MVodka;     // (1.6.1) le manifeste « VODKA » de la même publication, ou null
        public readonly List<string> Laisses = new List<string>();   // fichiers de notre build qui restent sur ce PC, avec la raison
        public readonly List<string> Refus = new List<string>();
        public long TailleZip;
        public double Secondes;
    }

    static class Setup
    {
        public const string NomExe = "HNH-Setup.exe";
        public const string NomLisezmoi = "LISEZMOI.html";
        public const string NomDossier = "HNH-Setup";
        public const string NomZip = "HNH-Setup.zip";

        // (1.6.0, plan H2 et décision I) Ce qui vient avec le jeu (disque ou archive), jamais de GitHub ni par une mise à
        // jour, et qu'aucun PC ne donne à un autre (« source: partage » dans le manifeste) : tout le dossier
        // shader-replace (tiré du jeu ; le classement de VODKA 0.6.3 met ses 163 fichiers en « partage », et dans le
        // doute un fichier y reste) et les 3 DLL du runtime Visual C++ posées à côté de vodka.exe (H2 : le runtime de
        // Windows d'abord, sinon le lien officiel de Microsoft). publier.ps1 refuse une publication où l'un d'eux change.
        // (1.6.1, règle 33) Ce sont les candidats : Publication.Annoter met en « depot » ceux qui sont identiques à la release
        // officielle de VODKA (VodkaOfficiel) et le runtime Visual C++ signé par Microsoft ; seul le reste demeure « partage ».
        public static List<string> CheminsDuPartage(IEnumerable<string> chemins, string racineVodka)
        {
            string sr = racineVodka + "shader-replace/";
            return chemins.Where(c => c.StartsWith(sr, StringComparison.OrdinalIgnoreCase)
                || InstallUnClic.RuntimeVodka.Any(n => string.Equals(c, racineVodka + n, StringComparison.OrdinalIgnoreCase))).ToList();
        }

        // Ce qui part du dossier VODKA de notre build. Tout le reste y reste.
        static readonly string[] fichiersVodka = { "vodka.exe", "launch-banc.ps1", "readme.md", "changelog.md", "license" };
        static readonly string[] dossiersVodka = { "shader-replace", "licenses", "d3d12", "dlss", "fsr", "xess", "streamline" };
        static readonly Dictionary<string, string> raisons = new Dictionary<string, string>(StringComparer.Ordinal)
        {
            { "vodka.pdb", "symboles de débogage : restent sur ce PC" },
            { "bindings.ini", "touches de ce PC" },
            { "scripts", "scripts de VODKA (get-runtimes.ps1 télécharge) : jamais distribués" },
            { "vodka-launcher.exe", "programme de VODKA : pas à nous" },
            { "vodka-setup.exe", "programme de VODKA : pas à nous" }
        };

        // (1.6.1) « VODKA » : le dossier VODKA tel que son auteur le publie (vodka.exe de la release officielle), avec les mêmes
        // runtimes et notices, dans sa propre racine (outil\vodka-officiel), en un second manifeste signé de la même publication
        // (hnh-publication-vodka.json) : ses contenus sont ceux de HNH build, rien de plus ne s'envoie. Si vodka.exe est notre
        // build (BUILD.txt), « VODKA » n'est pas dans cette publication (il faudra y mettre le vodka.exe officiel).
        // (1.7.0, paragraphe 7) Avec o.VodkaOfficiel : « VODKA » se fait de la release officielle extraite (chaque fichier y est
        // contrôlé contre VodkaOfficiel, à l'octet près), des runtimes de notre build, de notre launch-banc.ps1 sans le bloc
        // HNH-REGLAGES (celui du kit) et de son SOURCES.txt ; ses fichiers officiels viennent de la release de l'auteur.
        static ManifestePublication PreparerVodka(OptionsSetup o, Dictionary<string, string> fichiers, string racineVodka, string sortie, string prepa, BilanSetup b, CancellationToken arret)
        {
            if (!o.Regle33 && !string.IsNullOrEmpty(o.VodkaOfficiel)) return PreparerVodkaOfficiel(o, fichiers, racineVodka, sortie, prepa, b, arret);
            string prefixe = InstallUnClic.PaquetVodka.Replace('\\', '/') + "/", exeVodka;
            if (!fichiers.TryGetValue(racineVodka + "vodka.exe", out exeVodka) || !VodkaOfficiel.Contient(Hachage.Fichier(exeVodka, null, arret)))
            {
                b.Laisses.Add(Builds.Vodka.Manifeste + " : vodka.exe n'est pas celui de la release officielle de VODKA : « VODKA » n'est pas dans cette publication");
                return null;
            }
            var fv = new Dictionary<string, string>(StringComparer.Ordinal);
            foreach (KeyValuePair<string, string> kv in fichiers)
                if (kv.Key.StartsWith(prefixe, StringComparison.Ordinal)) fv[kv.Key.Substring(prefixe.Length)] = kv.Value;
            BilanPublication pv = Publication.Preparer(new OptionsPublication
            {
                Fichiers = fv, Sortie = sortie, Version = o.Version, Precedente = o.Precedente ?? "", Base = Vodka.NomVodka(VodkaOfficiel.Version) + " (tel que publié par son auteur)",
                Signer = o.Signer, DossierJeu = o.DossierJeu, CheminsDuPartage = CheminsDuPartage(fv.Keys, "VODKA/"),
                NomManifeste = Builds.Vodka.Manifeste, NomSignature = Builds.Vodka.Signature, Paragraphe7 = !o.Regle33
            }, arret);
            b.Refus.AddRange(pv.Refus);
            if (!pv.Reussi) throw new InvalidOperationException("publication « VODKA » refusée : " + pv.Message);
            return pv.M;
        }

        static ManifestePublication PreparerVodkaOfficiel(OptionsSetup o, Dictionary<string, string> fichiers, string racineVodka, string sortie, string prepa, BilanSetup b, CancellationToken arret)
        {
            string off = Chemins.Propre(o.VodkaOfficiel);
            var connus = new Dictionary<string, string>(StringComparer.Ordinal);
            foreach (FichierVodka f in VodkaOfficiel.Fichiers) connus[f.Chemin] = f.Sha256;
            string exe = Path.Combine(off, "vodka.exe"), shaExe;
            if (!File.Exists(exe) || !connus.TryGetValue("vodka.exe", out shaExe) || Hachage.Fichier(exe, null, arret) != shaExe)
                throw new InvalidOperationException("« " + off + " » n'a pas le vodka.exe de la release officielle de VODKA " + VodkaOfficiel.Version + " (" + VodkaOfficiel.Release + ")");
            var fv = new Dictionary<string, string>(StringComparer.Ordinal);
            foreach (string f in Directory.GetFiles(off, "*", SearchOption.AllDirectories).OrderBy(x => x, StringComparer.OrdinalIgnoreCase))
            {
                arret.ThrowIfCancellationRequested();
                string rel = f.Substring(off.Length + 1).Replace('\\', '/');
                string[] m = rel.ToLowerInvariant().Split('/');
                bool part = m.Length == 1 ? Array.IndexOf(fichiersVodka, m[0]) >= 0 : Array.IndexOf(dossiersVodka, m[0]) >= 0;
                if (!part) { b.Laisses.Add("release officielle de VODKA, " + rel + " : " + (raisons.ContainsKey(m[0]) ? raisons[m[0]] : "pas utile au jeu : pas dans « VODKA »")); continue; }
                string sha;
                if (!connus.TryGetValue(rel, out sha) || Hachage.Fichier(f, null, arret) != sha)
                    throw new InvalidOperationException("« " + rel + " » n'est pas le fichier de la release officielle de VODKA " + VodkaOfficiel.Version + " : « VODKA » n'est pas fait");
                fv["VODKA/" + rel] = f;
            }
            // Les runtimes (et leurs textes de licence) : ceux de HNH build, pris à leur source officielle.
            foreach (KeyValuePair<string, string> kv in fichiers)
            {
                if (!kv.Key.StartsWith(racineVodka, StringComparison.Ordinal)) continue;
                string rel = kv.Key.Substring(racineVodka.Length);
                string d = rel.Split('/')[0].ToLowerInvariant();
                if (rel.Contains("/") && Array.IndexOf(Classement.DossiersDeTiers, d) >= 0 && d != "shader-replace" && d != "licenses") fv["VODKA/" + rel] = kv.Value;
            }
            // launch-banc.ps1 : le nôtre sans son bloc HNH-REGLAGES (celui du kit du banc, qui lance VODKA tel quel).
            string lb;
            if (!fichiers.TryGetValue(racineVodka + "launch-banc.ps1", out lb)) throw new InvalidOperationException("launch-banc.ps1 absent de HNH build : « VODKA » n'est pas fait");
            string telQuel = Path.Combine(prepa, "launch-banc-tel-quel.ps1");
            File.WriteAllBytes(telQuel, Encoding.ASCII.GetBytes(SansBlocHnh(File.ReadAllText(lb, Encoding.ASCII))));
            fv["VODKA/launch-banc.ps1"] = telQuel;
            string sources = Path.Combine(prepa, "SOURCES-vodka.txt");
            File.WriteAllText(sources,
                Vodka.NomVodka(VodkaOfficiel.Version) + " (GPL-3.0-or-later), tel que publie par skuza\r\n\r\n"
                + "VODKA\\vodka.exe et ses fichiers sont ceux de la release officielle de VODKA " + VodkaOfficiel.Version + " (" + VodkaOfficiel.Release + ", SHA-256\r\n"
                + VodkaOfficiel.Sha256Release + "), pris par le launcher a leur source : " + VodkaOfficiel.Url + "\r\n"
                + "(empreintes SHA-256 dans le manifeste signe ; ils ne sont pas republies par HNH build), sauf VODKA\\launch-banc.ps1, ecrit\r\n"
                + "pour HNH. Leur code source est celui de la meme version, sur la page de VODKA (https://github.com/skuza-oss/vodka).\r\n"
                + "VODKA : projet de skuza, derive de larp et de VIctory, sous GPL-3.0 (VODKA\\LICENSE ; credits dans VODKA\\licenses).\r\n\r\n"
                + "Runtimes de tiers, chacun avec son texte de licence et pris a sa source officielle : DirectX 12 Agility SDK (VODKA\\D3D12),\r\n"
                + "NVIDIA DLSS (VODKA\\dlss), AMD FidelityFX (VODKA\\fsr). Le runtime Visual C++ de Microsoft n'est pas fourni : chaque PC\r\n"
                + "prend celui de Microsoft (le launcher donne le lien officiel s'il manque).\r\n\r\n"
                + "Usage strictement personnel. Aucun fichier du jeu n'est dans cette publication.\r\n", new UTF8Encoding(false));
            fv["SOURCES.txt"] = sources;
            BilanPublication pv = Publication.Preparer(new OptionsPublication
            {
                Fichiers = fv, Sortie = sortie, Version = o.Version, Precedente = o.Precedente ?? "", Base = Vodka.NomVodka(VodkaOfficiel.Version) + " (tel que publié par son auteur)",
                Signer = o.Signer, DossierJeu = o.DossierJeu, CheminsDuPartage = CheminsDuPartage(fv.Keys, "VODKA/"),
                NomManifeste = Builds.Vodka.Manifeste, NomSignature = Builds.Vodka.Signature, Paragraphe7 = true
            }, arret);
            b.Refus.AddRange(pv.Refus);
            if (!pv.Reussi) throw new InvalidOperationException("publication « VODKA » refusée : " + pv.Message);
            return pv.M;
        }

        // (1.7.0) Un launch-banc.ps1 sans son bloc « # HNH-REGLAGES debut … # HNH-REGLAGES fin » (lignes comprises) ; mêmes
        // fins de ligne. Sans bloc : le texte tel quel.
        public static string SansBlocHnh(string texte)
        {
            string fin = texte.Contains("\r\n") ? "\r\n" : "\n";
            var sortie = new List<string>();
            bool dans = false;
            foreach (string l in texte.Replace("\r\n", "\n").Split('\n'))
            {
                if (!dans && l.StartsWith("# HNH-REGLAGES debut", StringComparison.Ordinal)) { dans = true; continue; }
                if (dans) { if (l == "# HNH-REGLAGES fin") dans = false; continue; }
                sortie.Add(l);
            }
            return string.Join(fin, sortie);
        }

        // Le runtime Visual C++ redistribuable de Visual Studio (le plus récent), ou null.
        public static string TrouverRedistVc()
        {
            var candidats = new List<string>();
            foreach (Environment.SpecialFolder pf in new[] { Environment.SpecialFolder.ProgramFiles, Environment.SpecialFolder.ProgramFilesX86 })
            {
                string vs = Path.Combine(Environment.GetFolderPath(pf), "Microsoft Visual Studio");
                if (!Directory.Exists(vs)) continue;
                try
                {
                    foreach (string annee in Directory.GetDirectories(vs))
                        foreach (string edition in Directory.GetDirectories(annee))
                        {
                            string redist = Path.Combine(edition, "VC", "Redist", "MSVC");
                            if (!Directory.Exists(redist)) continue;
                            foreach (string v in Directory.GetDirectories(redist))
                            {
                                string x64 = Path.Combine(v, "x64");
                                if (!Directory.Exists(x64)) continue;
                                foreach (string crt in Directory.GetDirectories(x64, "Microsoft.VC14*.CRT"))
                                    if (InstallUnClic.RuntimeVodka.All(n => File.Exists(Path.Combine(crt, n)))) candidats.Add(crt);
                            }
                        }
                }
                catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { }
            }
            return candidats.OrderByDescending(c => VersionFichier(Path.Combine(c, "vcruntime140.dll"))).FirstOrDefault();
        }

        static Version VersionFichier(string f)
        {
            try
            {
                FileVersionInfo v = FileVersionInfo.GetVersionInfo(f);
                return new Version(v.FileMajorPart, v.FileMinorPart, v.FileBuildPart, v.FilePrivatePart);
            }
            catch { return new Version(0, 0); }
        }

        // La signature par la clé « HNH-Publication » rangée dans Windows : ouverte, jamais créée ici.
        public static Func<byte[], byte[]> SignerAvecCleWindows()
        {
            if (!CngKey.Exists(Signatures.NomCleWindows)) throw new InvalidOperationException("la clé de publication « " + Signatures.NomCleWindows + " » n'est pas dans Windows (elle n'est jamais créée ici)");
            return octets =>
            {
                using (CngKey k = CngKey.Open(Signatures.NomCleWindows))
                using (var e = new ECDsaCng(k)) return Signatures.Signer(octets, e);
            };
        }

        static string Lire(string f) { return File.Exists(f) ? File.ReadAllText(f, Encoding.UTF8) : ""; }

        // (1.7.0, paragraphe 7) SOURCES.txt de HNH build : ce qui vient de nous, ce qui vient de VODKA (sa release), des runtimes.
        static string SourcesParagraphe7(bool notreBuild, string nomVodka, string commit)
        {
            return (notreBuild
                    ? "HNH build sur " + nomVodka + " (GPL-3.0-or-later)\r\n\r\n"
                    + "VODKA\\vodka.exe est compile depuis notre branche de VODKA" + (commit.Length > 0 ? " (commit " + commit + ")" : "") + " : voir BUILD.txt. Son code source\r\n"
                    + "correspondant est l'archive du code source jointe a la release GitHub de cette version : nos changements (le patch et\r\n"
                    + "les fichiers modifies) et l'adresse exacte, chez son auteur, du code de VODKA sur lequel ils s'appliquent.\r\n"
                    + "VODKA\\launch-banc.ps1 est ecrit pour HNH (bloc HNH-REGLAGES : nos reglages, chacun derriere son interrupteur).\r\n"
                    : nomVodka + " (GPL-3.0-or-later), tel que publie par skuza\r\n\r\n"
                    + "VODKA\\vodka.exe et ses fichiers sont ceux de " + nomVodka + ", non modifies, sauf VODKA\\launch-banc.ps1, ecrit pour HNH.\r\n")
                + "Les autres fichiers de VODKA (VODKA\\shader-replace, VODKA\\CHANGELOG.md, VODKA\\README.md) sont ceux de la release officielle\r\n"
                + "de VODKA " + VodkaOfficiel.Version + " de skuza (" + VodkaOfficiel.Release + ", " + VodkaOfficiel.Url + ") : le launcher les prend a cette source,\r\n"
                + "ils ne sont pas republies par HNH build (empreintes SHA-256 dans le manifeste signe). VODKA\\LICENSE (texte de la GPL) et\r\n"
                + "VODKA\\licenses (notices D3D12MA et VI-Ultrawide) accompagnent vodka.exe. VODKA : projet de skuza, derive de larp et de\r\n"
                + "VIctory, sous GPL-3.0.\r\n\r\n"
                + "Runtimes de tiers, chacun avec son texte de licence et pris a sa source officielle : DirectX 12 Agility SDK (VODKA\\D3D12),\r\n"
                + "NVIDIA DLSS (VODKA\\dlss), AMD FidelityFX (VODKA\\fsr). Le runtime Visual C++ de Microsoft n'est pas fourni : chaque PC\r\n"
                + "prend celui de Microsoft (le launcher donne le lien officiel s'il manque).\r\n\r\n"
                + "Usage strictement personnel. Aucun fichier du jeu n'est dans ce pack. Le jeu ne vient jamais d'un site, d'un\r\n"
                + "serveur de stockage ni de GitHub, ni d'un autre PC : chacun l'installe lui-meme, depuis un disque, une archive ou\r\n"
                + "un dossier de son PC.\r\n";
        }

        static bool EstUneLicence(string nom) { string n = nom.ToLowerInvariant(); return n.Contains("licen") || n.Contains("notice"); }

        // (Le paquet de VODKA tel que publié n'a pas les textes de licence de D3D12, DLSS et FSR : ils viennent de
        // notre build, dossier par dossier, seulement si les fichiers de ce dossier y sont les mêmes.)
        static void AjouterLicences(string dossierVodka, string licences, string racineVodka, Dictionary<string, string> fichiers, BilanSetup b)
        {
            Func<string, List<string>> binaires = dossier => Directory.GetFiles(dossier).Where(f => !EstUneLicence(Path.GetFileName(f)))
                .Select(f => Path.GetFileName(f).ToLowerInvariant() + "|" + new FileInfo(f).Length).OrderBy(x => x, StringComparer.Ordinal).ToList();
            foreach (string sous in Directory.GetDirectories(dossierVodka))
            {
                string nom = Path.GetFileName(sous);
                if (Array.IndexOf(Classement.DossiersDeTiers, nom.ToLowerInvariant()) < 0 || Array.IndexOf(dossiersVodka, nom.ToLowerInvariant()) < 0) continue;
                if (Directory.GetFiles(sous).Any(f => EstUneLicence(Path.GetFileName(f)))) continue;
                string autre = Path.Combine(licences, nom);
                if (!Directory.Exists(autre)) continue;
                if (!binaires(sous).SequenceEqual(binaires(autre))) { b.Laisses.Add("VODKA/" + nom + "/ : texte de licence non repris (ses fichiers ne sont pas ceux de " + autre + ")"); continue; }
                foreach (string f in Directory.GetFiles(autre).Where(x => EstUneLicence(Path.GetFileName(x))))
                    fichiers[racineVodka + nom + "/" + Path.GetFileName(f)] = f;
            }
        }

        public static BilanSetup Preparer(OptionsSetup o, CancellationToken arret)
        {
            var b = new BilanSetup();
            var sw = Stopwatch.StartNew();
            string prepa = null;
            try
            {
                string vodka = Chemins.Propre(o.Vodka), sortie = Chemins.Propre(o.Sortie);
                string dossierVodka = Path.Combine(vodka, "VODKA");
                // Notre build (BUILD.txt, compilé par compiler-hnh-vodka.ps1), ou le paquet de VODKA tel que publié
                // (references-copie\vodka-0.6.3 : celui que joue « GTA 6 » sur le PC principal, décision D7 du 12 déc.).
                bool notreBuild = File.Exists(Path.Combine(vodka, "BUILD.txt"));
                foreach (string rel in new[] { @"VODKA\vodka.exe", @"VODKA\launch-banc.ps1", @"VODKA\D3D12\D3D12Core.dll", @"VODKA\LICENSE" })
                    if (!File.Exists(Path.Combine(vodka, rel))) throw new InvalidOperationException("le paquet de VODKA est incomplet : il manque « " + rel + " » dans " + vodka);
                if (!ManifestePublication.VersionLisible(o.Version)) throw new InvalidOperationException("version illisible : « " + o.Version + " » (attendu : HNH-AAAA.MM.JJ.N)");
                if (o.Signer == null) throw new InvalidOperationException("aucune clé pour signer");
                if (sortie.Length == 0 || (sortie + "\\").StartsWith(vodka + "\\", StringComparison.OrdinalIgnoreCase)) throw new InvalidOperationException("la sortie ne peut pas être dans notre build");
                string exe = Chemins.Propre(o.ExeLauncher ?? Chemins.Exe);
                // (1.7.0) La version de VODKA du paquet (CHANGELOG.md, ou BUILD.txt) : dans la base du manifeste et SOURCES.txt.
                string nomVodka = Vodka.NomVodka(Vodka.VersionDe(vodka));
                bool p7 = !o.Regle33;
                string redist = null;
                if (!p7)
                {
                    redist = o.RedistVc != null ? Chemins.Propre(o.RedistVc) : TrouverRedistVc();
                    if (redist == null || !InstallUnClic.RuntimeVodka.All(n => File.Exists(Path.Combine(redist, n))))
                        throw new InvalidOperationException("le runtime Visual C++ redistribuable (Visual Studio 2022, VC\\Redist\\MSVC\\…\\x64\\Microsoft.VC143.CRT) est introuvable sur ce PC : le pack ne serait pas complet");
                }

                // 1. Ce qui part, et d'où.
                var fichiers = new Dictionary<string, string>(StringComparer.Ordinal);
                fichiers[Appli.NomExe] = exe;
                string racineVodka = InstallUnClic.PaquetVodka.Replace('\\', '/') + "/VODKA/";
                foreach (string f in Directory.GetFiles(dossierVodka, "*", SearchOption.AllDirectories).OrderBy(x => x, StringComparer.OrdinalIgnoreCase))
                {
                    arret.ThrowIfCancellationRequested();
                    string rel = f.Substring(dossierVodka.Length + 1).Replace('\\', '/');
                    string[] m = rel.ToLowerInvariant().Split('/');
                    bool part = m.Length == 1 ? Array.IndexOf(fichiersVodka, m[0]) >= 0 : Array.IndexOf(dossiersVodka, m[0]) >= 0;
                    if (!part)
                    {
                        string raison;
                        if (!raisons.TryGetValue(m[0], out raison)) raison = "non reconnu : laissé sur ce PC (à ajouter à la liste s'il doit partir)";
                        b.Laisses.Add("VODKA/" + rel + " : " + raison);
                        continue;
                    }
                    fichiers[racineVodka + rel] = f;
                }
                if (notreBuild) fichiers[InstallUnClic.PaquetVodka.Replace('\\', '/') + "/BUILD.txt"] = Path.Combine(vodka, "BUILD.txt");
                if (!string.IsNullOrEmpty(o.Licences)) AjouterLicences(dossierVodka, Chemins.Propre(o.Licences), racineVodka, fichiers, b);
                if (!p7) foreach (string n in InstallUnClic.RuntimeVodka) fichiers[racineVodka + n] = Path.Combine(redist, n);
                foreach (string f in Directory.GetFiles(vodka))
                {
                    string n = Path.GetFileName(f);
                    if (!string.Equals(n, "BUILD.txt", StringComparison.OrdinalIgnoreCase)) b.Laisses.Add(n + " : " + (Classement.Jamais(n) ?? "propre à ce PC"));
                }
                foreach (string d in Directory.GetDirectories(vodka))
                    if (!string.Equals(Path.GetFileName(d), "VODKA", StringComparison.OrdinalIgnoreCase)) b.Laisses.Add(Path.GetFileName(d) + "\\ : " + (Classement.Jamais(Path.GetFileName(d) + "/x") ?? "propre à ce PC"));

                // 2. Les textes écrits pour le pack : la notice du runtime Visual C++ et où est le code source.
                prepa = Path.Combine(sortie, ".prepa-hnh-setup");
                if (Directory.Exists(prepa)) Directory.Delete(prepa, true);
                Directory.CreateDirectory(prepa);
                if (!p7)
                {
                Version vVc = VersionFichier(Path.Combine(redist, "vcruntime140.dll"));
                string notice = Path.Combine(prepa, "VCRUNTIME-NOTICE.txt");
                File.WriteAllText(notice,
                    "Runtime Microsoft Visual C++ 2015-2022 (x64), version " + vVc + " : " + string.Join(", ", InstallUnClic.RuntimeVodka) + ".\r\n"
                    + "(c) Microsoft Corporation. Fichiers redistribuables de Microsoft Visual Studio 2022 (liste REDIST, deploiement a cote du programme),\r\n"
                    + "copies tels quels depuis le dossier VC\\Redist de Visual Studio. Ils servent a vodka.exe et restent soumis aux termes\r\n"
                    + "de licence de Microsoft Visual Studio 2022 ; la GPL de VODKA ne s'y applique pas.\r\n"
                    + "Signataire Authenticode, pour information : " + string.Join(", ", InstallUnClic.RuntimeVodka.Select(n => n + " : " + (Authenticode.Signataire(Path.Combine(redist, n)) ?? "aucun"))) + ".\r\n",
                    new UTF8Encoding(false));
                fichiers[racineVodka + "licenses/VCRUNTIME-NOTICE.txt"] = notice;
                }
                string build = Lire(Path.Combine(vodka, "BUILD.txt"));
                Match commit = Regex.Match(build, @"commit\s+([0-9a-f]{7,40})", RegexOptions.IgnoreCase);
                string sources = Path.Combine(prepa, "SOURCES.txt");
                File.WriteAllText(sources, p7 ? SourcesParagraphe7(notreBuild, nomVodka, commit.Success ? commit.Groups[1].Value : "") :
                    (notreBuild
                        ? "HNH build sur VODKA (GPL-3.0-or-later)\r\n\r\n"
                        + "VODKA\\vodka.exe est compile depuis notre branche hnh-vodka" + (commit.Success ? " (commit " + commit.Groups[1].Value + ")" : "") + " : voir BUILD.txt.\r\n"
                        + "Le code source correspondant (notre branche et celle de VODKA, avec leur historique) est sur le PC qui a prepare ce pack\r\n"
                        + "(outil\\code-vodka). VODKA : projet de skuza, derive de larp et de VIctory, sous GPL-3.0 (VODKA\\LICENSE ;\r\n"
                        + "credits dans VODKA\\licenses).\r\n\r\n"
                        : nomVodka + " (GPL-3.0-or-later), tel que publie par skuza\r\n\r\n"
                        + "VODKA\\vodka.exe et ses fichiers sont ceux de " + nomVodka + ", non modifies (empreintes SHA-256 dans le\r\n"
                        + "manifeste signe), sauf VODKA\\launch-banc.ps1, ecrit pour HNH. Leur code source est celui du depot de VODKA\r\n"
                        + "(meme version), copie sur le PC qui a prepare ce pack (outil\\code-vodka). VODKA : projet de skuza, derive de larp et de\r\n"
                        + "VIctory, sous GPL-3.0 (VODKA\\LICENSE ; credits dans VODKA\\licenses).\r\n\r\n")
                    + "Runtimes de tiers, chacun avec son texte de licence : DirectX 12 Agility SDK (VODKA\\D3D12), NVIDIA DLSS (VODKA\\dlss),\r\n"
                    + "AMD FidelityFX (VODKA\\fsr), runtime Visual C++ (VODKA\\licenses\\VCRUNTIME-NOTICE.txt).\r\n\r\n"
                    + "Usage strictement personnel. Aucun fichier du jeu n'est dans ce pack. Le jeu ne vient jamais d'un site, d'un\r\n"
                    + "serveur de stockage ni de GitHub, ni d'un autre PC : chacun l'installe lui-meme, depuis un disque, une archive ou\r\n"
                    + "un dossier de son PC.\r\n", new UTF8Encoding(false));
                fichiers[InstallUnClic.PaquetVodka.Replace('\\', '/') + "/SOURCES.txt"] = sources;

                // 3. La publication signée, dans le pack.
                string dossier = Path.Combine(sortie, NomDossier);
                string paquet = Path.Combine(dossier, InstallUnClic.DossierPaquet);
                if (Directory.Exists(dossier))
                {
                    // (Un pack précédent de cette sortie : refait de zéro. Ce dossier est celui du pack, fait par cet outil.)
                    if (!File.Exists(Path.Combine(dossier, NomExe)) && Directory.EnumerateFileSystemEntries(dossier).Any())
                        throw new InvalidOperationException("« " + dossier + " » existe et n'est pas un pack HNH-Setup : il n'est pas touché");
                    Directory.Delete(dossier, true);
                }
                BilanPublication p = Publication.Preparer(new OptionsPublication
                {
                    Fichiers = fichiers, Sortie = Path.Combine(paquet, o.Version), Version = o.Version, Precedente = o.Precedente ?? "",
                    Base = notreBuild ? nomVodka + ", hnh-vodka" + (commit.Success ? " " + commit.Groups[1].Value : "") : nomVodka + " (tel que publié)", Signer = o.Signer, DossierJeu = o.DossierJeu,
                    CheminsDuPartage = CheminsDuPartage(fichiers.Keys, racineVodka), Paragraphe7 = p7
                }, arret);
                b.Refus.AddRange(p.Refus);
                if (!p.Reussi) throw new InvalidOperationException("publication refusée : " + p.Message);
                b.M = p.M;
                b.MVodka = PreparerVodka(o, fichiers, racineVodka, Path.Combine(paquet, o.Version), prepa, b, arret);

                // 4. Le programme d'installation (le launcher lui-même) et le guide.
                File.Copy(exe, Path.Combine(dossier, NomExe), true);
                byte[] lisezmoi = Installation.Ressource(NomLisezmoi);
                if (lisezmoi == null) throw new InvalidOperationException("le guide " + NomLisezmoi + " n'est pas rangé dans ce launcher (compiler.ps1)");
                File.WriteAllBytes(Path.Combine(dossier, NomLisezmoi), lisezmoi);

                // 5. Le contrôle du pack : rien qui ne doive jamais sortir de ce PC.
                var interdits = new List<string>();
                foreach (string f in Directory.GetFiles(dossier, "*", SearchOption.AllDirectories))
                {
                    string rel = f.Substring(dossier.Length + 1).Replace('\\', '/');
                    if (rel.StartsWith(InstallUnClic.DossierPaquet + "/", StringComparison.OrdinalIgnoreCase)) continue;   // (les contenus, nommés par empreinte : contrôlés par la publication)
                    string r = Classement.Jamais(rel);
                    if (r != null) interdits.Add(rel + " : " + r);
                }
                foreach (FichierPublie f in b.M.Fichiers)
                {
                    string r = Classement.Jamais(f.Chemin);
                    if (r != null) interdits.Add(f.Chemin + " : " + r);
                    if (f.Chemin.IndexOf("jeton", StringComparison.OrdinalIgnoreCase) >= 0 || f.Chemin.IndexOf("token", StringComparison.OrdinalIgnoreCase) >= 0) interdits.Add(f.Chemin + " : ressemble à un jeton");
                }
                if (interdits.Count > 0) { Directory.Delete(dossier, true); throw new InvalidOperationException("le pack contenait des fichiers interdits (" + string.Join(" ; ", interdits.Take(3)) + ") : il est retiré"); }
                b.Dossier = dossier;

                // 6. Le même en .zip (un seul fichier, l'asset de la release de hnh-build).
                if (!o.SansZip)
                {
                    string zip = Path.Combine(sortie, NomZip), tmp = zip + ".tmp-hnh";
                    if (File.Exists(tmp)) File.Delete(tmp);
                    ZipFile.CreateFromDirectory(dossier, tmp, CompressionLevel.Optimal, false);
                    Natif.Remplacer(tmp, zip);
                    b.Zip = zip;
                    b.TailleZip = new FileInfo(zip).Length;
                }
                b.Reussi = true;
                b.Message = "Pack " + o.Version + " prêt : " + dossier + (b.Zip.Length > 0 ? " et " + b.Zip + " (" + Texte.Taille(b.TailleZip) + ")" : "") + " ; " + b.M.Fichiers.Count + " fichiers, "
                    + Texte.Taille(b.M.TailleTotale) + " ; " + b.Laisses.Count + " élément(s) de notre build laissé(s) sur ce PC.";
            }
            catch (OperationCanceledException) { b.Message = "Préparation du pack arrêtée."; }
            catch (Exception e) when (e is InvalidOperationException || e is IOException || e is UnauthorizedAccessException || e is CryptographicException) { b.Message = "Pack non fait : " + e.Message; }
            finally
            {
                try { if (prepa != null && Directory.Exists(prepa)) Directory.Delete(prepa, true); } catch { }
            }
            b.Secondes = sw.Elapsed.TotalSeconds;
            Journal.Info("HNH-Setup : " + b.Message);
            foreach (string l in b.Laisses) Journal.Info("HNH-Setup, laissé sur ce PC : " + l);
            foreach (string r in b.Refus) Journal.Alerte("HNH-Setup, refusé : " + r);
            return b;
        }
    }
}
