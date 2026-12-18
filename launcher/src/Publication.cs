// HNH Launcher : les mises à jour par le dépôt GitHub, partie « publication » (sans réseau).
//  - Classement : ce qui ne va jamais dans une publication (le jeu, ce qui en est tiré, ce qui est
//    propre à un PC, les programmes de larp ou de VODKA qu'on ne lance ni ne distribue) ;
//  - ManifestePublication : hnh-publication.json, la liste d'une publication (version, fichiers,
//    tailles, SHA-256 ; 1.6.0 : d'où vient chaque contenu, champ facultatif « source », que 1.5.x ignore) ;
//  - Signatures : la signature ECDSA P-256 de ce manifeste, et les clés de confiance du launcher ;
//  - Publication.Preparer : range un paquet (notre build) en publication dans un dossier : le
//    manifeste, sa signature, et un fichier par contenu, nommé par son empreinte. C'est ce que
//    publier.ps1 enverra dans une release, chaque fois avec l'accord du propriétaire du dépôt.
// Le format est décrit dans FORMAT.md (« Publication par le dépôt GitHub »).
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;

namespace Hnh
{
    // Ce qui ne part jamais dans une publication, avec la raison dite en clair. Le contrôle est fait
    // deux fois : par la préparation (rien n'est écrit si un seul fichier est refusé) et par chaque
    // launcher qui lit une publication (un manifeste qui en nomme un est refusé en entier).
    static class Classement
    {
        // Des dossiers (n'importe où dans le chemin), en minuscules.
        static readonly Dictionary<string, string> dossiers = new Dictionary<string, string>(StringComparer.Ordinal)
        {
            { "cache", "cache tiré des fichiers du jeu (code traduit, shaders, DirectStorage)" },
            { "journal", "journal de ce PC" }, { "logs", "journaux de ce PC" }, { "parties", "parties mesurées de ce PC" },
            { "sauvegardes", "sauvegardes du jeu" }, { "saves", "sauvegardes du jeu" }, { "savegames", "sauvegardes du jeu" },
            { "images-enregistrees", "captures de ce PC" }, { "code-source", "code source de travail" }, { "code-source-original", "code source de travail" },
            { "maj-hnh", "dossier des mises à jour de ce PC" },
            { ".hnh-extraction", "extraction du jeu en cours sur ce PC" }
        };

        // Des noms de fichiers, en minuscules.
        static readonly Dictionary<string, string> noms = new Dictionary<string, string>(StringComparer.Ordinal)
        {
            { "game-dir.txt", "réglage de ce PC (le dossier du jeu)" },
            { "hnh-pc.ini", "réglage de ce PC (console et fils de rendu de VODKA, d'après son matériel)" },
            { "bindings.ini", "touches de ce PC" }, { "touches.ini", "touches de ce PC" },
            { "lanceur-reglages.json", "réglages de ce PC" }, { "reglages.json", "réglages de ce PC" },
            { "victory-settings.txt", "réglages de ce PC" }, { "materiel-hnh.json", "relevé du matériel de ce PC" },
            { JetonGitHub.NomFichier, "jeton GitHub de ce PC" },
            { "installation-hnh.json", "journal d'installation de ce PC (liste du jeu copié)" },
            { "installation-en-cours.json", "installation en cours sur ce PC" },
            { "microsoftgame.config", "fichier du jeu" }, { "appxmanifest.xml", "fichier du jeu" },
            { "game_scarlett_master.exe", "fichier du jeu" }, { "catalog000.bin", "fichier du jeu" },
            { "vodka-launcher.exe", "programme de VODKA : pas à nous, inutile ici, jamais lancé par l'équipe" },
            { "vodka-setup.exe", "programme de VODKA : pas à nous, inutile ici, jamais lancé par l'équipe" },
            { "get-runtimes.ps1", "script de larp ou de VODKA qui télécharge : jamais distribué ni lancé" },
            { "launch.ps1", "script de larp ou de VODKA : jamais distribué ni lancé" },
            { "configure.ps1", "script de larp ou de VODKA : jamais distribué ni lancé" },
            { "update-from-old-folder.ps1", "script de larp ou de VODKA : jamais distribué ni lancé" }
        };

        // Des extensions, en minuscules.
        static readonly Dictionary<string, string> extensions = new Dictionary<string, string>(StringComparer.Ordinal)
        {
            { ".rpf", "archive du jeu" }, { ".ttpf", "fichier du jeu" }, { ".xvd", "paquet Xbox du jeu" }, { ".xvc", "paquet Xbox du jeu" },
            { ".pri", "fichier du paquet Xbox du jeu" }, { ".alignmentchunk", "fichier du paquet Xbox du jeu" },
            { ".cdxil", "shader de la console, tiré du jeu" },
            { ".log", "journal de ce PC" }, { ".dmp", "fichier de vidage de ce PC" }, { ".sav", "sauvegarde" }
        };

        // Les dossiers des fichiers de tiers (runtimes) : ils partent avec le texte de leur licence.
        public static readonly string[] DossiersDeTiers = { "d3d12", "dlss", "fsr", "streamline", "xess", "dstorage", "sdl3", "prerequis" };

        // null si ce chemin peut aller dans une publication ; sinon la raison.
        public static string Jamais(string chemin)
        {
            string c = Manifeste.CheminSur(chemin);
            if (c == null) return "chemin refusé (absolu, « .. », nom réservé ou caractère interdit)";
            string[] morceaux = c.ToLowerInvariant().Split('/');
            if (morceaux[0] == "jeu") return "fichier du jeu : le jeu ne sort jamais de ce PC";
            string r;
            for (int i = 0; i < morceaux.Length - 1; i++) if (dossiers.TryGetValue(morceaux[i], out r)) return "dossier « " + morceaux[i] + " » : " + r;
            string nom = morceaux[morceaux.Length - 1];
            if (noms.TryGetValue(nom, out r)) return r;
            // (1.5.1 : tout fichier dont le nom parle de Defender, comme le « 2b-Optional-Defender-Exclusion » de
            // larp et VODKA, plutôt que ce seul nom : le launcher ne touche jamais à la sécurité de Windows.)
            if (nom.IndexOf("defender", StringComparison.Ordinal) >= 0) return "script qui touche à Defender : jamais";
            if (nom.StartsWith("larp-image-", StringComparison.Ordinal)) return "code du jeu traduit (cache de larp ou de VODKA) : tiré du jeu";
            if (nom.StartsWith("layout_", StringComparison.Ordinal) && nom.EndsWith(".xml", StringComparison.Ordinal)) return "fichier du paquet Xbox du jeu";
            int point = nom.LastIndexOf('.');
            if (point >= 0 && extensions.TryGetValue(nom.Substring(point), out r)) return r;
            if (ParPc.EstUneSauvegarde(nom)) return "copie de secours ou fichier de passage";
            return null;
        }

        // « redistribuable » : un fichier de tiers (dossier d'un runtime) ou un texte de licence ;
        // « a-nous » : le reste (notre build, nos outils, le launcher).
        public static string ClasseParDefaut(string chemin)
        {
            string bas = chemin.ToLowerInvariant();
            string[] m = bas.Split('/');
            for (int i = 0; i < m.Length - 1; i++) if (Array.IndexOf(DossiersDeTiers, m[i]) >= 0 || m[i] == "licenses" || m[i] == "licences") return ManifestePublication.ClasseRedistribuable;
            string nom = m[m.Length - 1];
            if (nom.StartsWith("license", StringComparison.Ordinal) || nom.StartsWith("licence", StringComparison.Ordinal) || nom.Contains("notice")) return ManifestePublication.ClasseRedistribuable;
            if (EstRuntimeVc(nom)) return ManifestePublication.ClasseRedistribuable;
            return ManifestePublication.ClasseANous;
        }

        // Les DLL du runtime Visual C++ 2015-2022 (liste REDIST de Visual Studio, déploiement à côté du
        // programme) : redistribuables, avec leur notice.
        public static readonly string[] RuntimeVc = { "msvcp140.dll", "msvcp140_1.dll", "msvcp140_2.dll", "msvcp140_atomic_wait.dll", "msvcp140_codecvt_ids.dll", "vcruntime140.dll", "vcruntime140_1.dll", "concrt140.dll", "vccorlib140.dll" };

        public static bool EstRuntimeVc(string nom)
        {
            return Array.IndexOf(RuntimeVc, (nom ?? "").ToLowerInvariant()) >= 0;
        }

        // Les dossiers de tiers qui portent une DLL ou un programme sans aucun texte de licence à côté.
        public static List<string> LicencesManquantes(IEnumerable<string> chemins)
        {
            var parDossier = new Dictionary<string, bool[]>(StringComparer.OrdinalIgnoreCase);   // [0] : un binaire ; [1] : une licence
            foreach (string c in chemins)
            {
                int barre = c.LastIndexOf('/');
                if (barre < 0) continue;
                string dossier = c.Substring(0, barre);
                string dernier = dossier.Substring(dossier.LastIndexOf('/') + 1).ToLowerInvariant();
                if (Array.IndexOf(DossiersDeTiers, dernier) < 0) continue;
                bool[] e;
                if (!parDossier.TryGetValue(dossier, out e)) parDossier[dossier] = e = new bool[2];
                string nom = c.Substring(barre + 1).ToLowerInvariant();
                if (nom.EndsWith(".dll", StringComparison.Ordinal) || nom.EndsWith(".exe", StringComparison.Ordinal)) e[0] = true;
                if (nom.Contains("licen") || nom.Contains("notice")) e[1] = true;
            }
            return parDossier.Where(kv => kv.Value[0] && !kv.Value[1]).Select(kv => kv.Key).OrderBy(x => x, StringComparer.OrdinalIgnoreCase).ToList();
        }
    }

    sealed class FichierPublie
    {
        public string Chemin;        // relatif au dossier d'installation, barres obliques
        public long Taille;
        public string Sha256;        // minuscules ; c'est aussi le nom du fichier dans la publication
        public string Classe;        // « a-nous » ou « redistribuable »
        // (1.6.0, facultatifs) D'où vient le contenu : « depot » (la release, ou le PC qui partage ; c'est le défaut),
        // « officiel » (un runtime de tiers à sa source officielle : Url, et pour une archive Dans, Sha256Archive,
        // TailleArchive) ou « partage » (tiré du jeu : seulement du PC qui partage, jamais de GitHub) ; et le
        // signataire Authenticode attendu (runtimes de tiers).
        public string Source = SourcesOfficielles.Depot;
        public string Url, Dans, Sha256Archive, Signataire;
        public long TailleArchive;
        // (1.7.0, paragraphe 7) Un fichier officiel de VODKA, pris à la release de son auteur (Source « officiel », Url
        // de vodka-win64.zip, Dans, Sha256Archive, TailleArchive). Écrit sans « source » et avec les champs « vodka_url »,
        // « vodka_dans », « vodka_sha256_archive », « vodka_taille_archive », que les launchers 1.6.x ne connaissent pas
        // et laissent de côté : ils lisent encore le manifeste, voient « launcher_minimum » et prennent d'abord le
        // nouveau launcher (une origine inconnue leur ferait refuser toute la publication, sans mise à jour possible).
        public bool DeLaReleaseVodka;

        public string Cle { get { return Chemin.ToLowerInvariant(); } }
        public bool EstLauncher { get { return string.Equals(Chemin, Appli.NomExe, StringComparison.OrdinalIgnoreCase); } }
        public bool EstOfficiel { get { return Source == SourcesOfficielles.Officiel; } }
        public bool EstDuPartage { get { return Source == SourcesOfficielles.Partage; } }

        // La provenance, pour comparer deux entrées du même contenu.
        public string Provenance { get { return Source + "|" + Url + "|" + Dans + "|" + Sha256Archive + "|" + TailleArchive + "|" + Signataire; } }
    }

    sealed class ManifestePublication
    {
        public const int FormatConnu = 1;
        public const string NomFichier = "hnh-publication.json";
        public const string NomSignature = "hnh-publication.sig";
        public const string ProduitAttendu = "HNH build";
        public const long TailleMax = 4L * 1024 * 1024;
        public const long TailleFichierMax = 16L * 1024 * 1024 * 1024;
        public const string ClasseANous = "a-nous";
        public const string ClasseRedistribuable = "redistribuable";

        public int Format = FormatConnu;
        public string Produit = ProduitAttendu;
        public string Version = "";          // « HNH-2026.12.12.1 »
        public string Date = "";
        public string Base = "";             // « VODKA 0.7.1, hnh-vodka 81e185e2 » (la version de VODKA : celle du paquet publié)
        public string Precedente = "";
        public string LauncherMinimum = "";  // le launcher le plus ancien qui sait l'installer
        public string LauncherVersion = "";  // (1.6.0, facultatif) la version du launcher de la publication
        public readonly List<FichierPublie> Fichiers = new List<FichierPublie>();

        public long TailleTotale { get { long t = 0; foreach (var f in Fichiers) t += f.Taille; return t; } }

        public FichierPublie Chercher(string chemin)
        {
            foreach (var f in Fichiers) if (string.Equals(f.Chemin, chemin, StringComparison.OrdinalIgnoreCase)) return f;
            return null;
        }

        static readonly Regex formeVersion = new Regex(@"^HNH-\d{4}\.\d{2}\.\d{2}\.\d{1,4}\z", RegexOptions.CultureInvariant);
        static readonly Regex formeVersionLauncher = new Regex(@"^\d{1,4}\.\d{1,4}\.\d{1,6}\z", RegexOptions.CultureInvariant);

        // (1.6.0) Les contenus d'une release GitHub : les nôtres seulement (« depot »), un par empreinte ; jamais les
        // runtimes officiels (pris à leur source) ni les fichiers tirés du jeu (seulement du PC qui partage).
        public List<FichierPublie> ContenusPourGitHub()
        {
            var vus = new HashSet<string>(StringComparer.Ordinal);
            return Fichiers.Where(f => f.Source == SourcesOfficielles.Depot && vus.Add(f.Sha256)).ToList();
        }

        // Un champ texte facultatif : absent (null) ou une chaîne, rien d'autre.
        static string Chaine(object e, string cle, string chemin)
        {
            object v = Json.Champ(e, cle);
            if (v == null) return null;
            if (!(v is string)) throw new FormatException("champ « " + cle + " » illisible pour « " + chemin + " »");
            return (string)v;
        }

        // « HNH-2026.12.12.1 », et rien d'autre (ni espace, ni texte autour).
        public static bool VersionLisible(string v) { return v != null && formeVersion.IsMatch(v); }

        // Lit un manifeste. Une entrée douteuse fait refuser tout le manifeste (FormatException).
        public static ManifestePublication Lire(string texte)
        {
            object o = Json.Lire(texte);
            if (!(o is JsonObjet)) throw new FormatException("le manifeste n'est pas un objet JSON");
            var m = new ManifestePublication();
            m.Format = (int)(Json.Entier(o, "format") ?? 0);
            if (m.Format < 1) throw new FormatException("le manifeste ne dit pas son format");
            if (m.Format > FormatConnu) throw new FormatException("publication d'un format plus récent (" + m.Format + ") que ce launcher (" + FormatConnu + ") : il faut d'abord un launcher plus récent");
            m.Produit = Json.Txt(o, "produit", "");
            if (m.Produit != ProduitAttendu) throw new FormatException("ce n'est pas une publication de " + ProduitAttendu + " (« " + m.Produit + " »)");
            m.Version = Json.Txt(o, "version", "");
            if (!VersionLisible(m.Version)) throw new FormatException("version illisible : « " + m.Version + " » (attendu : HNH-AAAA.MM.JJ.N)");
            m.Date = Json.Txt(o, "date", "");
            m.Base = Json.Txt(o, "base", "");
            m.Precedente = Json.Txt(o, "precedente", "");
            m.LauncherMinimum = Json.Txt(o, "launcher_minimum", "");
            m.LauncherVersion = Json.Txt(o, "launcher_version", "") ?? "";
            if (m.LauncherVersion.Length > 0 && !formeVersionLauncher.IsMatch(m.LauncherVersion)) throw new FormatException("version du launcher illisible : « " + m.LauncherVersion + " »");
            List<object> fichiers = Json.Liste(o, "fichiers");
            if (fichiers == null || fichiers.Count == 0) throw new FormatException("le manifeste ne liste aucun fichier");
            var vus = new HashSet<string>(StringComparer.Ordinal);
            var provenances = new Dictionary<string, string>(StringComparer.Ordinal);
            foreach (object e in fichiers)
            {
                var f = new FichierPublie();
                string brut = Json.Txt(e, "chemin", null);
                f.Chemin = Manifeste.CheminSur(brut);
                if (f.Chemin == null) throw new FormatException("chemin refusé dans le manifeste : « " + brut + " »");
                string jamais = Classement.Jamais(f.Chemin);
                if (jamais != null) throw new FormatException("« " + f.Chemin + " » ne peut pas être dans une publication : " + jamais);
                if (ParPc.Est(f.Chemin)) throw new FormatException("« " + f.Chemin + " » est propre à chaque PC : jamais dans une publication");
                object taille = Json.Champ(e, "taille");
                if (!(taille is long) || (long)taille < 0 || (long)taille > TailleFichierMax) throw new FormatException("taille absente ou impossible pour « " + f.Chemin + " »");
                f.Taille = (long)taille;
                f.Sha256 = Json.Txt(e, "sha256", "") ?? "";
                if (!Manifeste.ShaValide(f.Sha256) || f.Sha256 != f.Sha256.ToLowerInvariant()) throw new FormatException("empreinte SHA-256 illisible pour « " + f.Chemin + " »");
                f.Classe = Json.Txt(e, "classe", "");
                if (f.Classe != ClasseANous && f.Classe != ClasseRedistribuable) throw new FormatException("classe inconnue « " + f.Classe + " » pour « " + f.Chemin + " »");
                if (!vus.Add(f.Cle)) throw new FormatException("fichier listé deux fois : « " + f.Chemin + " »");
                LireSource(e, f);
                string autre;
                if (provenances.TryGetValue(f.Sha256, out autre) && autre != f.Provenance) throw new FormatException("un même contenu a deux provenances différentes (« " + f.Chemin + " »)");
                provenances[f.Sha256] = f.Provenance;
                m.Fichiers.Add(f);
            }
            return m;
        }

        // (1.6.0) Les champs facultatifs de provenance d'une entrée, contrôlés : une source officielle seulement vers
        // les origines connues (SourcesOfficielles), un signataire seulement parmi ceux connus, le launcher seulement
        // du dépôt.
        static void LireSource(object e, FichierPublie f)
        {
            string source = Chaine(e, "source", f.Chemin);
            if (source != null && !SourcesOfficielles.SourceConnue(source)) throw new FormatException("source inconnue « " + source + " » pour « " + f.Chemin + " »");
            f.Source = source ?? SourcesOfficielles.Depot;
            string url = Chaine(e, "url", f.Chemin), dans = Chaine(e, "dans", f.Chemin), archive = Chaine(e, "sha256_archive", f.Chemin), signataire = Chaine(e, "signataire", f.Chemin);
            object tailleArchive = Json.Champ(e, "taille_archive");
            if (f.Source == SourcesOfficielles.Officiel)
            {
                string refus = SourcesOfficielles.Refus(f.Chemin, url, dans, archive, signataire);
                if (refus != null) throw new FormatException("« " + f.Chemin + " » : " + refus);
                f.Url = url;
                f.Dans = dans;
                f.Sha256Archive = archive;
                if (tailleArchive != null)
                {
                    if (dans == null || !(tailleArchive is long) || (long)tailleArchive <= 0 || (long)tailleArchive > SourcesOfficielles.TailleArchiveMax) throw new FormatException("taille d'archive impossible pour « " + f.Chemin + " »");
                    f.TailleArchive = (long)tailleArchive;
                }
            }
            else if (url != null || dans != null || archive != null || tailleArchive != null)
                throw new FormatException("« " + f.Chemin + " » : « url », « dans » et « sha256_archive » ne vont qu'avec une source officielle");
            if (signataire != null && Array.IndexOf(SourcesOfficielles.Signataires, signataire) < 0) throw new FormatException("signataire inconnu « " + signataire + " » pour « " + f.Chemin + " »");
            f.Signataire = signataire;
            // (1.7.0, paragraphe 7) Un fichier officiel de VODKA : sa release, écrite pour que les launchers 1.6.x lisent encore.
            string vUrl = Chaine(e, "vodka_url", f.Chemin), vDans = Chaine(e, "vodka_dans", f.Chemin), vArchive = Chaine(e, "vodka_sha256_archive", f.Chemin);
            object vTaille = Json.Champ(e, "vodka_taille_archive");
            if (vUrl != null || vDans != null || vArchive != null || vTaille != null)
            {
                if (source != null || signataire != null) throw new FormatException("« " + f.Chemin + " » : les champs « vodka_… » vont sans « source » ni « signataire »");
                if (!SourcesOfficielles.EstVodka(vUrl)) throw new FormatException("« " + f.Chemin + " » : adresse hors des releases officielles de VODKA");
                string refus = SourcesOfficielles.Refus(f.Chemin, vUrl, vDans, vArchive, null);
                if (refus != null) throw new FormatException("« " + f.Chemin + " » : " + refus);
                if (!(vTaille is long) || (long)vTaille <= 0 || (long)vTaille > SourcesOfficielles.TailleArchiveMax) throw new FormatException("taille d'archive impossible pour « " + f.Chemin + " »");
                f.Source = SourcesOfficielles.Officiel;
                f.Url = vUrl;
                f.Dans = vDans;
                f.Sha256Archive = vArchive;
                f.TailleArchive = (long)vTaille;
                f.DeLaReleaseVodka = true;
            }
            if (f.EstLauncher && f.Source != SourcesOfficielles.Depot) throw new FormatException("le launcher ne vient que de notre dépôt");
        }

        public string Ecrire()
        {
            var liste = new List<object>();
            foreach (FichierPublie f in Fichiers)
            {
                var e = new JsonObjet().Avec("chemin", f.Chemin).Avec("taille", f.Taille).Avec("sha256", f.Sha256).Avec("classe", f.Classe);
                // (1.6.0 : seulement quand ce n'est pas le défaut ; un manifeste sans runtime officiel ni fichier tiré du
                // jeu reste écrit comme avant.)
                if (f.DeLaReleaseVodka)
                {
                    // (1.7.0) Voir FichierPublie.DeLaReleaseVodka : sans « source », lisible par les launchers 1.6.x.
                    e.Avec("vodka_url", f.Url).Avec("vodka_dans", f.Dans).Avec("vodka_sha256_archive", f.Sha256Archive).Avec("vodka_taille_archive", f.TailleArchive);
                    liste.Add(e);
                    continue;
                }
                if (f.Source != SourcesOfficielles.Depot) e.Avec("source", f.Source);
                if (f.Url != null) e.Avec("url", f.Url);
                if (f.Dans != null) e.Avec("dans", f.Dans);
                if (f.Sha256Archive != null) e.Avec("sha256_archive", f.Sha256Archive);
                if (f.TailleArchive > 0) e.Avec("taille_archive", f.TailleArchive);
                if (f.Signataire != null) e.Avec("signataire", f.Signataire);
                liste.Add(e);
            }
            var o = new JsonObjet()
                .Avec("format", (long)Format).Avec("produit", Produit).Avec("version", Version).Avec("date", Date).Avec("base", Base)
                .Avec("precedente", Precedente).Avec("launcher_minimum", LauncherMinimum);
            if (LauncherVersion.Length > 0) o.Avec("launcher_version", LauncherVersion);
            o.Avec("nombre", (long)Fichiers.Count).Avec("taille_totale", TailleTotale).Avec("fichiers", liste);
            return Json.Ecrire(o);
        }
    }

    sealed class CleConfiance
    {
        public string Nom;
        public string Id;          // 16 chiffres hexadécimaux : le début du SHA-256 de la clé publique
        public byte[] Public;      // BCRYPT_ECCPUBLIC_BLOB de 72 octets : « ECS1 », 32, X, Y
    }

    // La signature d'une publication : ECDSA sur la courbe P-256, empreinte SHA-256, sur les octets
    // exacts de hnh-publication.json. La clé privée ne quitte jamais le PC principal (magasin de clés
    // de Windows, compte de l'utilisateur, non exportable) ; chaque launcher porte les clés publiques de
    // confiance (ressource cles-publication.txt, écrite à la compilation). Sans clé : pas de mise à
    // jour par GitHub (tout le reste du launcher marche).
    static class Signatures
    {
        public const string Algorithme = "ECDSA-P256-SHA256";
        public const string RessourceCles = "cles-publication.txt";
        public const string NomCleWindows = "HNH-Publication";
        public const int TailleSignatureMax = 4096;

        // (Remplaçable pendant un essai seulement.)
        public static List<CleConfiance> ClesEssai;

        public static string Id(byte[] blobPublic) { return Hachage.Octets(blobPublic).Substring(0, 16); }

        public static bool BlobValide(byte[] b)
        {
            return b != null && b.Length == 72 && b[0] == (byte)'E' && b[1] == (byte)'C' && b[2] == (byte)'S' && b[3] == (byte)'1' && BitConverter.ToInt32(b, 4) == 32;
        }

        // Une ligne « <nom> <clé publique en base64> » par clé ; « # » : commentaire.
        public static List<CleConfiance> LireCles(string texte)
        {
            var l = new List<CleConfiance>();
            foreach (string ligne in (texte ?? "").Split('\n'))
            {
                string t = ligne.Trim();
                if (t.Length == 0 || t.StartsWith("#", StringComparison.Ordinal)) continue;
                string[] p = t.Split(new[] { ' ', '\t' }, StringSplitOptions.RemoveEmptyEntries);
                byte[] b;
                try { b = Convert.FromBase64String(p[p.Length - 1]); } catch (FormatException) { continue; }
                if (!BlobValide(b)) continue;
                l.Add(new CleConfiance { Nom = p.Length > 1 ? p[0] : Id(b), Id = Id(b), Public = b });
            }
            return l;
        }

        public static string EcrireCle(string nom, byte[] blobPublic) { return nom + " " + Convert.ToBase64String(blobPublic); }

        public static List<CleConfiance> ClesDeConfiance()
        {
            if (ClesEssai != null) return ClesEssai;
            byte[] r = Installation.Ressource(RessourceCles);
            return r == null ? new List<CleConfiance>() : LireCles(Encoding.ASCII.GetString(r));
        }

        // Le fichier de signature (JSON) de ces octets, avec cette clé.
        public static byte[] Signer(byte[] donnees, ECDsaCng cle)
        {
            cle.HashAlgorithm = CngAlgorithm.Sha256;
            byte[] s = cle.SignData(donnees);
            byte[] pub = cle.Key.Export(CngKeyBlobFormat.EccPublicBlob);
            var o = new JsonObjet().Avec("format", 1L).Avec("algorithme", Algorithme).Avec("cle", Id(pub)).Avec("signature", Convert.ToBase64String(s));
            return new UTF8Encoding(false).GetBytes(Json.Ecrire(o));
        }

        // null si la signature est bonne et vient d'une clé de confiance ; sinon la raison.
        public static string Verifier(byte[] donnees, byte[] fichierSignature, IList<CleConfiance> cles)
        {
            if (cles == null || cles.Count == 0) return "ce launcher n'a aucune clé de publication : il ne peut rien vérifier";
            if (donnees == null) return "manifeste absent";
            if (fichierSignature == null || fichierSignature.Length == 0 || fichierSignature.Length > TailleSignatureMax) return "signature absente ou trop grande";
            object o;
            if (!Json.Essayer(Encoding.UTF8.GetString(fichierSignature), out o) || !(o is JsonObjet)) return "signature illisible";
            if ((Json.Entier(o, "format") ?? 0) != 1) return "signature d'un format inconnu";
            if (Json.Txt(o, "algorithme", "") != Algorithme) return "algorithme de signature inconnu (« " + Json.Txt(o, "algorithme", "") + " »)";
            string id = Json.Txt(o, "cle", "") ?? "";
            CleConfiance c = cles.FirstOrDefault(k => k.Id == id);
            if (c == null) return "signée par une clé que ce launcher ne connaît pas (" + id + ")";
            byte[] s;
            try { s = Convert.FromBase64String(Json.Txt(o, "signature", "") ?? ""); }
            catch (FormatException) { return "signature illisible"; }
            if (s.Length != 64) return "signature de longueur inattendue (" + s.Length + " octets)";
            try
            {
                using (CngKey k = CngKey.Import(c.Public, CngKeyBlobFormat.EccPublicBlob))
                using (var e = new ECDsaCng(k))
                {
                    e.HashAlgorithm = CngAlgorithm.Sha256;
                    return e.VerifyData(donnees, s) ? null : "la signature ne correspond pas au manifeste (modifié, abîmé ou d'une autre origine)";
                }
            }
            catch (CryptographicException e) { return "signature impossible à contrôler : " + e.Message; }
        }
    }

    sealed class OptionsPublication
    {
        public string Paquet;                  // notre build, rangé comme dans le dossier d'installation
        public string Sortie;                  // le dossier de la publication : ce qui partira dans la release
        public string Version = "";
        public string Precedente = "";
        public string Base = "";
        public string LauncherMinimum = "";
        public Func<byte[], byte[]> Signer;    // octets du manifeste -> fichier de signature
        public string DossierJeu;              // (facultatif) le jeu de ce PC : un fichier du paquet qui a le nom et la taille d'un de ses fichiers est refusé
        // (Au lieu de Paquet) la liste des fichiers : chemin dans l'installation -> fichier sur ce PC.
        // Sert au pack HNH-Setup, qui prend ses fichiers à plusieurs endroits sans les recopier d'abord.
        public Dictionary<string, string> Fichiers;
        // (1.6.0) Les fichiers tirés du jeu (chemins dans l'installation) : « source: partage », jamais sur GitHub.
        public ICollection<string> CheminsDuPartage;
        // (1.6.1) Le manifeste d'un autre build que HNH build (Builds) : hnh-publication-<build>.json et .sig, dans la même sortie.
        public string NomManifeste, NomSignature;
        // (1.6.0) Ne pas marquer les runtimes connus « source: officiel » (ils viendraient tous de la release).
        public bool SansSourcesOfficielles;
        // (1.7.0, mission du 14 déc., paragraphe 7) La release ne porte que nos fichiers : un fichier officiel de VODKA vient
        // de la release de son auteur (sauf le texte de la GPL et les notices de licence qui accompagnent vodka.exe) ; le
        // runtime Visual C++ n'est jamais publié (chaque PC prend celui de Microsoft). false : la règle 33 de la 1.6.1.
        public bool Paragraphe7;
    }

    sealed class BilanPublication
    {
        public bool Reussi;
        public string Message = "";
        public ManifestePublication M;
        public readonly List<string> Refus = new List<string>();
        public int Nouveaux;           // fichiers écrits dans la sortie par cette préparation
        public long OctetsNouveaux;
        public double Secondes;
    }

    static class Publication
    {
        public static IEnumerable<string> Parcourir(string racine)
        {
            racine = Chemins.Propre(racine);
            foreach (string f in Directory.GetFiles(racine, "*", SearchOption.AllDirectories))
                yield return f.Substring(racine.Length).TrimStart('\\').Replace('\\', '/');
        }

        // Range le paquet en publication. Rien n'est écrit si un seul fichier est refusé ; le
        // manifeste et sa signature sont écrits en dernier.
        public static BilanPublication Preparer(OptionsPublication o, CancellationToken arret)
        {
            var b = new BilanPublication();
            var sw = System.Diagnostics.Stopwatch.StartNew();
            try
            {
                bool parListe = o.Fichiers != null;
                string paquet = parListe ? "" : Chemins.Propre(o.Paquet), sortie = Chemins.Propre(o.Sortie);
                var origines = new Dictionary<string, string>(StringComparer.Ordinal);
                if (parListe)
                {
                    foreach (KeyValuePair<string, string> kv in o.Fichiers)
                    {
                        string c = Manifeste.CheminSur(kv.Key);
                        if (c == null) { b.Refus.Add(kv.Key + " : chemin refusé (absolu, « .. », nom réservé ou caractère interdit)"); continue; }
                        if (origines.Keys.Any(x => string.Equals(x, c, StringComparison.OrdinalIgnoreCase))) { b.Refus.Add(c + " : en double"); continue; }
                        if (!File.Exists(kv.Value)) { b.Refus.Add(c + " : introuvable sur ce PC (" + kv.Value + ")"); continue; }
                        if (Chemins.Memes(Path.GetDirectoryName(Chemins.Propre(kv.Value)), sortie)) { b.Refus.Add(c + " : déjà dans la sortie"); continue; }
                        origines[c] = Chemins.Propre(kv.Value);
                    }
                    if (b.Refus.Count > 0) throw new InvalidOperationException(b.Refus.Count + " fichier(s) refusé(s) : rien n'a été écrit");
                }
                else if (!Directory.Exists(paquet)) throw new InvalidOperationException("le paquet « " + paquet + " » n'existe pas");
                if (!ManifestePublication.VersionLisible(o.Version)) throw new InvalidOperationException("version illisible : « " + o.Version + " » (attendu : HNH-AAAA.MM.JJ.N)");
                if (o.Signer == null) throw new InvalidOperationException("aucune clé pour signer");
                if (!parListe && (Chemins.Memes(paquet, sortie) || (sortie + "\\").StartsWith(paquet + "\\", StringComparison.OrdinalIgnoreCase)))
                    throw new InvalidOperationException("la publication ne peut pas être rangée dans le paquet lui-même");
                Func<string, string> origineDe = c => parListe ? origines[c] : Path.Combine(paquet, c.Replace('/', '\\'));

                // 1. Ce qui part, et ce qui est refusé.
                var jeu = new Dictionary<string, HashSet<long>>(StringComparer.OrdinalIgnoreCase);
                if (!string.IsNullOrEmpty(o.DossierJeu) && Directory.Exists(o.DossierJeu))
                    foreach (string f in Directory.GetFiles(o.DossierJeu, "*", SearchOption.AllDirectories))
                    {
                        HashSet<long> t;
                        string n = Path.GetFileName(f);
                        if (!jeu.TryGetValue(n, out t)) jeu[n] = t = new HashSet<long>();
                        t.Add(new FileInfo(f).Length);
                    }
                var chemins = (parListe ? origines.Keys.ToList() : Parcourir(paquet)).OrderBy(c => c, StringComparer.OrdinalIgnoreCase).ToList();
                if (chemins.Count == 0) throw new InvalidOperationException("le paquet est vide");
                foreach (string c in chemins)
                {
                    string r = Classement.Jamais(c);
                    if (r == null && ParPc.Est(c)) r = "propre à chaque PC";
                    if (r != null) { b.Refus.Add(c + " : " + r); continue; }
                    HashSet<long> tailles;
                    if (jeu.TryGetValue(Path.GetFileName(c), out tailles) && tailles.Contains(new FileInfo(origineDe(c)).Length))
                        b.Refus.Add(c + " : a le nom et la taille d'un fichier du jeu de ce PC");
                }
                foreach (string d in Classement.LicencesManquantes(chemins)) b.Refus.Add(d + "/ : fichiers de tiers sans le texte de leur licence (le joindre avant de publier)");
                if (b.Refus.Count > 0) throw new InvalidOperationException(b.Refus.Count + " fichier(s) ou dossier(s) refusé(s) : rien n'a été écrit");

                // 2. Les fichiers, rangés par empreinte (un même contenu n'est rangé qu'une fois).
                Directory.CreateDirectory(sortie);
                var m = new ManifestePublication
                {
                    Version = o.Version, Precedente = o.Precedente ?? "", Base = o.Base ?? "", LauncherMinimum = o.LauncherMinimum ?? "",
                    Date = DateTime.UtcNow.ToString("yyyy-MM-ddTHH:mm:ssZ", CultureInfo.InvariantCulture)
                };
                foreach (string c in chemins)
                {
                    arret.ThrowIfCancellationRequested();
                    string origine = origineDe(c);
                    var i = new FileInfo(origine);
                    string sha = Hachage.Fichier(origine, null, arret);
                    string dest = Path.Combine(sortie, sha);
                    if (!(File.Exists(dest) && new FileInfo(dest).Length == i.Length && Hachage.Fichier(dest, null, arret) == sha))
                    {
                        string o2 = origine;
                        ResultatCopie r = Copie.Copier(pos => { var f = new FileStream(o2, FileMode.Open, FileAccess.Read, FileShare.Read, 4096, FileOptions.SequentialScan); if (pos > 0) f.Seek(pos, SeekOrigin.Begin); return f; },
                            dest, i.Length, sha, DateTime.MinValue, null, arret);
                        if (r.Annule) throw new OperationCanceledException();
                        if (!r.Reussi) throw new IOException(c + " : " + r.Erreur);
                        b.Nouveaux++;
                        b.OctetsNouveaux += i.Length;
                    }
                    var fp = new FichierPublie { Chemin = c, Taille = i.Length, Sha256 = sha, Classe = Classement.ClasseParDefaut(c) };
                    Annoter(fp, origine, o, b);
                    if (fp.EstLauncher) m.LauncherVersion = Installation.VersionExe(origine);
                    m.Fichiers.Add(fp);
                }
                // (1.6.1, règle 33) Le runtime Visual C++ part sur GitHub avec sa notice de licence de Microsoft.
                if (m.Fichiers.Any(f => f.Source == SourcesOfficielles.Depot && Classement.EstRuntimeVc(Path.GetFileName(f.Chemin)))
                    && !m.Fichiers.Any(f => string.Equals(Path.GetFileName(f.Chemin), NoticeVc, StringComparison.OrdinalIgnoreCase)))
                    b.Refus.Add("runtime Visual C++ sans sa notice de licence de Microsoft (licenses/" + NoticeVc + ") : il ne part pas sur GitHub.");
                // (1.7.0) Un fichier pris à la release de VODKA ne s'installe qu'avec un launcher 1.7.0 ou plus récent : un launcher
                // 1.6.x lit encore ce manifeste (FichierPublie.DeLaReleaseVodka), voit « launcher_minimum » et prend d'abord le nouveau.
                if (m.Fichiers.Any(f => f.DeLaReleaseVodka) && (m.LauncherMinimum.Length == 0 || Appli.Comparer(m.LauncherMinimum, LauncherMinimumVodka) < 0))
                    m.LauncherMinimum = LauncherMinimumVodka;
                // (1.7.0, paragraphe 7) Le garde-fou : aucun fichier officiel de VODKA (hors licences) ni runtime Visual C++ « depot ».
                if (o.Paragraphe7)
                    foreach (FichierPublie f in m.Fichiers)
                        if (f.Source == SourcesOfficielles.Depot && !f.EstLauncher && ((VodkaOfficiel.Contient(f.Sha256) && !VodkaOfficiel.LicenceAdmise(f.Sha256)) || Classement.EstRuntimeVc(Path.GetFileName(f.Chemin))))
                            b.Refus.Add(f.Chemin + " : fichier officiel de VODKA ou runtime Visual C++ : il ne part jamais dans notre release (paragraphe 7)");
                if (b.Refus.Count > 0) throw new InvalidOperationException(b.Refus.Count + " fichier(s) refusé(s) : aucun manifeste n'est écrit");

                // 3. Le manifeste (relu avant d'être posé), puis sa signature.
                string texte = m.Ecrire();
                ManifestePublication.Lire(texte);
                byte[] octets = new UTF8Encoding(false).GetBytes(texte);
                byte[] signature = o.Signer(octets);
                EcrireAtomique(Path.Combine(sortie, string.IsNullOrEmpty(o.NomManifeste) ? ManifestePublication.NomFichier : o.NomManifeste), octets);
                EcrireAtomique(Path.Combine(sortie, string.IsNullOrEmpty(o.NomSignature) ? ManifestePublication.NomSignature : o.NomSignature), signature);
                b.M = m;
                b.Reussi = true;
                b.Message = "Publication " + m.Version + " prête dans " + sortie + " : " + m.Fichiers.Count + " fichiers, " + Texte.Taille(m.TailleTotale)
                    + " (" + m.Fichiers.Select(f => f.Sha256).Distinct().Count() + " contenus distincts ; " + b.Nouveaux + " écrit(s) par cette préparation, " + Texte.Taille(b.OctetsNouveaux) + ").";
            }
            catch (OperationCanceledException) { b.Message = "Préparation arrêtée : aucun manifeste n'est écrit."; }
            catch (InvalidOperationException e) { b.Message = e.Message; }
            catch (IOException e) { b.Message = "La préparation s'est arrêtée : " + e.Message; }
            catch (UnauthorizedAccessException e) { b.Message = "La préparation s'est arrêtée : " + e.Message; }
            b.Secondes = sw.Elapsed.TotalSeconds;
            Journal.Info("Préparation d'une publication : " + (b.Reussi ? "faite" : "non faite") + ". " + b.Message);
            foreach (string r in b.Refus) Journal.Alerte("Publication, refusé : " + r);
            return b;
        }

        // (1.6.0) D'où viendra ce contenu : un runtime connu (par son empreinte) à sa source officielle, un fichier tiré
        // du jeu avec le jeu (disque ou archive ; décision I : aucun PC ne le donne), le reste de la release. Un runtime officiel ou du Visual C++ doit porter
        // la signature Authenticode attendue, contrôlée ici sur le fichier de ce PC.
        // (1.6.1, règle 33) Tout ce que VODKA publie lui-même part sur GitHub : un fichier identique octet pour octet à un fichier
        // de la release officielle de VODKA (VodkaOfficiel) est « depot », même s'il est rangé parmi ceux du partage (les 163
        // shader-replace) ; les 3 DLL du runtime Visual C++ aussi, telles quelles, avec leur notice de licence de Microsoft
        // (VCRUNTIME-NOTICE.txt, contrôlée par Preparer). Un shader tiré du jeu qui n'est pas dans cette
        // release (fait sur ce PC, ou modifié) reste « partage », ou est refusé s'il partirait sur GitHub (règle 22).
        // (1.7.0, paragraphe 7) Avec o.Paragraphe7 : un fichier identique à un fichier de la release officielle de VODKA vient de
        // cette release (« officiel », écrit pour les launchers 1.6.x : DeLaReleaseVodka), sauf le texte de la GPL et les notices
        // de licence (LicenceAdmise), qui accompagnent notre vodka.exe ; le runtime Visual C++ est refusé.
        static void Annoter(FichierPublie f, string origine, OptionsPublication o, BilanPublication b)
        {
            FichierOfficiel off = o.SansSourcesOfficielles ? null : SourcesOfficielles.ParSha(f.Sha256);
            bool deVodka = VodkaOfficiel.Contient(f.Sha256);
            bool vc = Classement.EstRuntimeVc(Path.GetFileName(f.Chemin)), vcAdmis = false;
            if (o.Paragraphe7 && !f.EstLauncher)
            {
                if (vc) { b.Refus.Add(f.Chemin + " : runtime Visual C++ : il ne part jamais dans notre release (paragraphe 7) ; chaque PC prend celui de Microsoft"); return; }
                if (off == null && deVodka && !VodkaOfficiel.LicenceAdmise(f.Sha256))
                {
                    FichierVodka fv = VodkaOfficiel.Canonique(f.Sha256);
                    f.Source = SourcesOfficielles.Officiel;
                    f.Url = VodkaOfficiel.Url;
                    f.Dans = fv.Chemin;
                    f.Sha256Archive = VodkaOfficiel.Sha256Release;
                    f.TailleArchive = VodkaOfficiel.TailleRelease;
                    f.Signataire = null;
                    f.DeLaReleaseVodka = true;
                    return;
                }
            }
            bool partage = !deVodka && !vc && o.CheminsDuPartage != null
                && o.CheminsDuPartage.Any(x => string.Equals(Manifeste.CheminSur(x), f.Chemin, StringComparison.OrdinalIgnoreCase));
            if (off != null && !f.EstLauncher)
            {
                f.Source = SourcesOfficielles.Officiel;
                f.Url = off.Url;
                f.Dans = off.Dans;
                f.Sha256Archive = off.Sha256Archive;
                f.TailleArchive = off.TailleArchive;
                f.Signataire = off.Signataire;
            }
            else if (partage && !f.EstLauncher) f.Source = SourcesOfficielles.Partage;
            else if (vc)
            {
                // (1.6.1, consigne du joueur du 13 déc.) Les 3 DLL du runtime Visual C++ partent telles quelles, sans condition sur
                // leur signataire (écrit dans leur notice, pour information). Aucun « signataire » dans le manifeste : ce champ ne
                // sert qu'aux fichiers « officiel », et un launcher 1.6.0 refuserait un nom qu'il ne connaît pas.
                vcAdmis = true;
            }
            if (f.Signataire != null && f.Source == SourcesOfficielles.Officiel)
            {
                string refus = Authenticode.Verifier(origine, f.Signataire);
                if (refus != null) b.Refus.Add(f.Chemin + " : " + refus);
            }
            // (Revue de la 1.6.0, M2 : le dépôt est public) Un programme ou une bibliothèque qui n'est pas à nous ne part jamais
            // sur GitHub sans bruit : hors du launcher et de vodka.exe, un .dll, .exe ou .sys « depot » (empreinte absente de
            // SourcesOfficielles.Connus, ou Visual C++ hors de la racine de VODKA) est refusé, et aucun manifeste n'est écrit.
            // (1.6.1, règle 33) Admis aussi : un fichier de la release officielle de VODKA, et le runtime Visual C++ signé par Microsoft.
            if (f.Source == SourcesOfficielles.Depot && !f.EstLauncher && ProgrammesDeTiers.Any(ext => f.Chemin.EndsWith(ext, StringComparison.OrdinalIgnoreCase))
                && !string.Equals(Path.GetFileName(f.Chemin), "vodka.exe", StringComparison.OrdinalIgnoreCase)
                && !deVodka && !vcAdmis)
                b.Refus.Add(f.Chemin + " : programme ou bibliothèque d'un tiers, d'empreinte inconnue : il partirait sur GitHub (dépôt public). Ajoute son empreinte et sa source officielle à SourcesOfficielles.Connus, ou retire-le du paquet.");
            // (1.6.1, règle 22) Un shader tiré du jeu ne part sur GitHub que s'il est celui de la release officielle de VODKA.
            if (f.Source == SourcesOfficielles.Depot && !f.EstLauncher && !deVodka && VodkaOfficiel.EstShaderDuJeu(f.Chemin))
                b.Refus.Add(f.Chemin + " : shader tiré du jeu qui n'est identique à aucun fichier de la release officielle de VODKA " + VodkaOfficiel.Version
                    + " (" + VodkaOfficiel.Release + ") : il ne part jamais sur GitHub (règle 22). Range-le parmi ceux du partage, ou retire-le du paquet.");
        }

        static readonly string[] ProgrammesDeTiers = { ".dll", ".exe", ".sys" };
        // (1.7.0) Le premier launcher qui sait prendre un fichier à la release officielle de VODKA.
        public const string LauncherReleaseVodka = "1.7.0";
        // ESSAIS SEULEMENT : le launcher d'essai (compilé en 1.1.0 par essais.ps1, avec le code de cette version) pose ses
        // packs d'essai avec sa propre version comme minimum, sinon il ne pourrait pas les installer lui-même. Jamais posé
        // hors des essais ; null : LauncherReleaseVodka.
        public static string LauncherReleaseVodkaEssai;
        public static string LauncherMinimumVodka { get { return LauncherReleaseVodkaEssai ?? LauncherReleaseVodka; } }
        public const string NoticeVc = "VCRUNTIME-NOTICE.txt";

        // Écrit un fichier sous un nom provisoire, vidé sur le disque, puis le met en place d'un seul geste.
        public static void EcrireAtomique(string fichier, byte[] octets)
        {
            Directory.CreateDirectory(Path.GetDirectoryName(fichier));
            string tmp = fichier + ".tmp-hnh";
            using (var f = new FileStream(tmp, FileMode.Create, FileAccess.Write, FileShare.None))
            {
                f.Write(octets, 0, octets.Length);
                f.Flush(true);
            }
            Natif.Remplacer(tmp, fichier);
        }
    }
}
