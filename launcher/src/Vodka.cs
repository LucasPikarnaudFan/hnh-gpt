// HNH Launcher : la disposition VODKA (12 déc. 2026, tâche 16 de TABLEAU-EQUIPE.md).
//
// Depuis le 12 déc. 2026, le jeu se lance par VODKA 0.6.3 (skuza, GPL-3.0-or-later, fourche de
// larp). Un « paquet » VODKA est un dossier :
//   VODKA\vodka.exe, VODKA\D3D12\D3D12Core.dll, VODKA\shader-replace\   le programme et ce qu'il lui faut
//   VODKA\launch-banc.ps1       notre lanceur : les variables LARP_ du banc, LARP_RESOLUTION tirée de la
//                               ligne « resolution » de settings.ini, la console Series X
//   VODKA\bindings.ini          les touches (VODKA les relit toutes les 300 ms ; son menu F10 les écrit aussi)
//   game-dir.txt                le dossier du jeu (game_scarlett_master.exe)
//   data\7952987A\settings.ini  les réglages du jeu (le menu F10 les écrit aussi) ; saves\ : la partie
//   cache\pipelines\blobs\warm-manifest-v1.bin   la liste des pipelines (une seule par paquet : celle de la
//                               dernière taille d'image lancée)
//   logs\play.log               le journal de la dernière partie (refait à chaque lancement)
//   BUILD.txt                   (notre build) le commit et la date de compilation
// Les paquets connus, dans le dossier d'installation, dans l'ordre du choix par défaut : sur le PC
// principal, references-copie\vodka-0.6.3 (la copie de référence, celle que joue « GTA 6 ») ; sur
// les autres PC, outil\vodka (le paquet installé) ; puis outil\hnh-vodka (notre build). L'ancienne
// base (outil\victory.exe, HNH-2026.12.05.2) reste le secours : l'interrupteur « base du jeu »
// (reglages.json, clé base_jeu) y ramène.
// Décision D1 du chef de projet (12 déc. 2026, revue 37, points 2.1, 3.3 et 4.3) : une seule partie
// du joueur et un seul fichier de touches pour toutes les builds VODKA. Le paquet « commun » est le
// premier de cette liste (celui que joue « GTA 6 ») : sa partie (data\), ses réglages et ses touches
// sont ceux que montrent et changent les pages du launcher, quel que soit le paquet choisi. Le banc
// (jouer.ps1, tâche 47) les passe aux autres builds par LARP_DATA_DIR et LARP_MNK_BINDINGS ; sans
// banc, le launcher le fait lui-même (LancementVodka.cs).
// (1.7.0, passage à VODKA 0.7.1, 14 déc. 2026)
//  - la version de VODKA d'un paquet n'est plus écrite en dur : c'est le premier titre « ## x.y.z » de son
//    VODKA\CHANGELOG.md (Vodka.VersionDe ; sinon BUILD.txt ou BASE-VODKA.txt) ;
//  - sur le PC principal, le programme de « vodka » est le dossier que lance jouer.ps1 (sa ligne « 'vodka' { $racine = … »,
//    outil\vodka071-tel-quel après installer-vodka071.ps1), et sa partie, ses réglages et ses touches restent dans
//    references-copie\vodka-0.6.3 (D1 : le dossier commun) : PaquetVodka.Dossier est le programme, DossierDonnees la partie ;
//  - VODKA 0.7 garde jusqu'à 8 listes de pipelines, warm-manifest-v2-<identité>.bin (au lieu de warm-manifest-v1.bin).
// Rien ici ne lance vodka.exe : le lancement passe par jouer.ps1 ou launch-banc.ps1
// (LancementVodka.cs), sur un clic de l'utilisateur seulement, jamais pendant un essai.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Management;
using System.Text;
using System.Text.RegularExpressions;

namespace Hnh
{
    // Les images au choix du joueur (règle du 3 déc. ; règles 23 et 27 ; jouer.ps1 du banc, 12 déc.,
    // touches 1 à 4) : mêmes tailles, mêmes modes du DLSS, mêmes clés que le banc (1080, 1440, 4k,
    // 1440n ; 1440 par défaut). 1440n, le 2K natif (DLAA), est l'image du but (règle 27).
    // (1.7.1) Une cinquième, 1440e, le 2K DLSS Équilibré : l'image de la config BASSE (configs.md, paragraphe 4 ;
    // upscaler_mode = balanced, 0,58 dans crates\larp-game\src\settings.rs de VODKA). Le banc ne la connaît pas (jouer.ps1
    // refuse un mot qu'il ne connaît pas) : elle n'est proposée que sur les autres PC, et le banc reçoit alors le
    // 2K DLSS Qualité (PourLeBanc).
    sealed class ImageVodka
    {
        public readonly string Cle, Taille, Mode, Nom, Scene, Phrase;
        public readonly int Largeur, Hauteur;
        public readonly bool Banc;      // jouer.ps1 la connaît (son -Image)

        ImageVodka(string cle, string taille, string mode, string nom, string scene, string phrase, bool banc = true)
        {
            Cle = cle; Taille = taille; Mode = mode; Nom = nom; Scene = scene; Phrase = phrase; Banc = banc;
            string[] t = taille.Split('x');
            Largeur = int.Parse(t[0], CultureInfo.InvariantCulture);
            Hauteur = int.Parse(t[1], CultureInfo.InvariantCulture);
        }

        public const string CleEquilibre = "1440e";

        public static readonly ImageVodka[] Toutes =
        {
            new ImageVodka("1440n", "2560x1440", "native", "Haute qualité · DLAA", "2560 × 1440", "Le jeu calcule chaque pixel en 1440p natif. Le DLAA lisse les contours."),
            new ImageVodka("1440", "2560x1440", "quality", "Qualité", "≈ 1712 × 960", "DLSS Qualité est le mode utilisé pour la dernière partie HNH de référence."),
            new ImageVodka(CleEquilibre, "2560x1440", "balanced", "Équilibré", "≈ 1488 × 832", "Le DLSS réduit la résolution de calcul pour alléger le travail de la carte.", false),
            new ImageVodka("1440p-perf", "2560x1440", "performance", "Performance", "1280 × 720", "Le jeu calcule la scène en 720p avant de reconstruire une image en 1440p.", false),
            new ImageVodka("1440p-max", "2560x1440", "ultra performance", "Performance max", "≈ 848 × 480", "Le mode Ultra Performance privilégie la vitesse. Les petits détails peuvent perdre en netteté.", false),
            new ImageVodka("1080", "1920x1080", "native", "1080p · DLAA", "1920 × 1080", "Image native en 1080p avec lissage des contours."),
            new ImageVodka("1080q", "1920x1080", "quality", "1080p · Qualité", "≈ 1280 × 720", "DLSS Qualité pour un écran Full HD. La charge GPU peut baisser avec une image plus douce.", false),
            new ImageVodka("1080e", "1920x1080", "balanced", "1080p · Équilibré", "≈ 1120 × 624", "Réduit la charge GPU au prix de détails plus fins.", false),
            new ImageVodka("1080perf", "1920x1080", "performance", "1080p · Performance", "≈ 960 × 540", "La scène est reconstruite à partir d’une définition plus basse.", false),
            new ImageVodka("1080max", "1920x1080", "ultra performance", "1080p · Performance max", "≈ 640 × 360", "Rendu interne très réduit. La netteté des mouvements et des petits détails peut en souffrir.", false),
            new ImageVodka("4k", "3840x2160", "performance", "4K · Performance", "1920 × 1080", "Le DLSS agrandit la scène 1080p pour un écran 4K."),
        };

        // Les quatre que connaît le banc (jouer.ps1 -Image), dans son ordre.
        public static readonly ImageVodka[] DuBanc = Toutes.Where(i => i.Banc).ToArray();

        // L'image que reçoit le banc : celle-ci s'il la connaît, sinon celle par défaut (comme une image hors liste).
        public static ImageVodka PourLeBanc(ImageVodka i) { return i != null && i.Banc ? i : De(ParDefaut); }

        public const string ParDefaut = "1440";      // jouer.ps1 : la mesure du but commence par le 2K DLSS Qualité

        // Comme jouer.ps1 : 1080 / 1440 / 4k / 1440n, et leurs autres noms (2k, 1440p, 2560x1440, 1080p,
        // 2160, 2160p, natif, dlaa...). (« 2560x1440 » seul est le 2K DLSS Qualité, comme au banc.)
        public static ImageVodka De(string cle)
        {
            string c = (cle ?? "").Trim().ToLowerInvariant();
            if (c == "2k" || c == "1440p" || c == "2560x1440") c = "1440";
            else if (c == "1080p" || c == "1920x1080") c = "1080";
            else if (c == "2160" || c == "2160p" || c == "3840x2160") c = "4k";
            else if (c == "natif" || c == "2k-natif" || c == "2knatif" || c == "1440-natif" || c == "dlaa" || c == "2k-dlaa") c = "1440n";
            else if (c == "equilibre" || c == "2k-equilibre" || c == "1440-equilibre" || c == "balanced" || c == "2k-balanced") c = CleEquilibre;
            return Toutes.FirstOrDefault(i => i.Cle == c);
        }

        // L'image que disent les lignes resolution, upscaler et upscaler_mode d'un settings.ini
        // (null : aucune des quatre, ou un autre réglage). La taille et le mode ensemble : le 2K DLSS
        // Qualité et le 2K natif ont la même taille.
        public static ImageVodka Lue(string resolution, string upscaler, string mode)
        {
            if (!string.Equals((upscaler ?? "").Trim(), "dlss", StringComparison.OrdinalIgnoreCase)) return null;
            return Toutes.FirstOrDefault(x => string.Equals(x.Taille, (resolution ?? "").Trim(), StringComparison.OrdinalIgnoreCase)
                && string.Equals(x.Mode, (mode ?? "").Trim(), StringComparison.OrdinalIgnoreCase));
        }

        // La mémoire de la carte graphique de ce PC, en Go (celle que dit l'outil s'il répond, sinon celle
        // de Windows ; 0 : inconnue). Comme le diagnostic (Diagnostic.cs, la carte graphique).
        public static double MemoireCarteGo(Diagnostic d)
        {
            if (d == null) return 0;
            if (d.Outil != null && d.Outil.Disponible && d.Outil.CarteMemoireMo.HasValue && d.Outil.CarteMemoireMo.Value > 0) return d.Outil.CarteMemoireMo.Value / 1024.0;
            return d.Choisie != null && d.Choisie.MemoireDediee > 0 ? d.Choisie.MemoireDediee / 1073741824.0 : 0;
        }

        // Le conseil d'image pour CE PC (point 6.3 de la demande ; revue 55, point 2.6), d'après sa carte
        // graphique : sous 11 Go (le seuil de la Series X du lanceur de VODKA, InstallUnClic.ProfilPc), les
        // deux images les plus légères pour la carte ; à partir de 11 Go, les quatre. L'image reste le
        // choix de chacun, à chaque partie.
        public static string Conseil(Diagnostic d)
        {
            // (1.7.1) La config de ce PC d'abord (ConfigPc : la carte par DXGI, la RAM) ; sans config connue, la mémoire
            // de la carte, comme avant.
            ConfigPc c = d != null ? ConfigPc.De(d) : null;
            if (c != null && c.Connue) return "Conseillé pour ce PC (config " + c.NomNiveau + ") : " + c.Image.Nom + ". C'est ton choix à chaque partie.";
            double go = MemoireCarteGo(d);
            if (go <= 0) return "Conseillé pour ce PC : 2K DLSS Qualité pour commencer (la mémoire de sa carte graphique n'est pas encore connue). C'est ton choix à chaque partie.";
            string carte = "carte de " + go.ToString("0", Texte.Fr) + " Go";
            if (go * 1073741824.0 < InstallUnClic.ProfilPc.VramSeriesX)
                return "Conseillé pour ce PC (" + carte + ") : 2K DLSS Qualité ou 1080p DLAA, les plus légères pour sa carte ; la 4K et le 2K natif lui demandent plus de mémoire (estimation). C'est ton choix à chaque partie.";
            return "Conseillé pour ce PC (" + carte + ") : toutes les images ; les plus légères sont les 2K DLSS (Équilibré, puis Qualité). C'est ton choix à chaque partie.";
        }
    }

    // Un paquet VODKA trouvé (ou cherché) dans le dossier d'installation.
    sealed class PaquetVodka
    {
        public string Cle = "";          // hnh-vodka, vodka (la copie de référence), vodka-publie
        public string Nom = "";          // ce qu'on montre
        public string Dossier = "";
        public string DossierJeu = "";   // lu dans game-dir.txt
        public string Version = "";      // BUILD.txt ligne 2 (notre build), sinon le nom
        public string VersionVodka = ""; // (1.7.0) « 0.7.1 » : Vodka.VersionDe (CHANGELOG.md de VODKA) ; « » : inconnue
        // (1.7.0) La partie, les réglages et les touches (data\, VODKA\bindings.ini) : « » pour le dossier du paquet lui-même.
        // Sur le PC principal, « vodka » lance le programme que dit jouer.ps1 et garde sa partie dans le dossier commun (D1).
        public string DossierDonnees = "";
        public string Commit = "", Compile = "";
        public readonly List<string> Manques = new List<string>();
        public bool NotreBuild;
        public bool Reference;           // la copie de référence du banc (PC principal)
        public bool ManqueVc;            // (1.7.0) le runtime Visual C++ de Microsoft manque (InstallUnClic.ManqueVc)

        public bool Pret { get { return Manques.Count == 0; } }
        public string Bin { get { return Path.Combine(Dossier, "VODKA"); } }
        public string Exe { get { return Path.Combine(Bin, "vodka.exe"); } }
        public string Lanceur { get { return Path.Combine(Bin, "launch-banc.ps1"); } }
        public string FichierDossierJeu { get { return Path.Combine(Dossier, "game-dir.txt"); } }
        public string Donnees { get { return DossierDonnees.Length > 0 ? DossierDonnees : Dossier; } }
        public bool DonneesAPart { get { return DossierDonnees.Length > 0 && !Vodka.Memes(DossierDonnees, Dossier); } }
        public string Data { get { return Path.Combine(Donnees, "data", Vodka.Titre); } }
        public string Reglages { get { return Path.Combine(Data, "settings.ini"); } }
        public string Sauvegardes { get { return Path.Combine(Data, "saves"); } }
        // Les options du jeu (storage\settings\settings.xml, cloudcache, cloudpers...), gardées avec la partie
        // (revue 55, point 2.1 ; décision D10 pour la copie du banc).
        public string Options { get { return Path.Combine(Data, "storage"); } }
        // La liste des pipelines du jeu. (1.7.0) VODKA 0.7 en garde jusqu'à 8, warm-manifest-v2-<identité>.bin à côté des
        // blobs (crates\larp-gpu\src\pipeline\manifest.rs, KEEP_MANIFESTS) : la plus récente ; sinon celle de la 0.6.3,
        // warm-manifest-v1.bin (une seule : celle de la dernière taille d'image lancée).
        public string Blobs { get { return Path.Combine(Dossier, "cache", "pipelines", "blobs"); } }
        public bool ManifestesV2 { get { return VersionVodka.Length > 0 && Appli.Comparer(VersionVodka, "0.7.0") >= 0; } }
        public string Manifeste
        {
            get
            {
                try
                {
                    if (Directory.Exists(Blobs))
                    {
                        FileInfo v2 = new DirectoryInfo(Blobs).GetFiles(Vodka.PrefixeManifesteV2 + "*.bin").OrderByDescending(f => f.LastWriteTimeUtc).FirstOrDefault();
                        if (v2 != null) return v2.FullName;
                    }
                }
                catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { }
                return Path.Combine(Blobs, "warm-manifest-v1.bin");
            }
        }
        public string JournalJeu { get { return Path.Combine(Dossier, "logs", "play.log"); } }

        // Le fichier des touches que VODKA prend pour ce paquet quand on ne lui en donne pas un autre (mnk.rs,
        // resolve_bindings_path) : à côté de vodka.exe s'il existe, sinon data\larp\bindings.ini (LARP_DATA_DIR)
        // s'il existe, sinon à côté de vodka.exe (VODKA l'y crée, avec ses touches d'origine, au premier
        // lancement). Pour une autre build que le paquet commun, celui du paquet commun lui est donné par
        // LARP_MNK_BINDINGS : par jouer.ps1 sur le PC du banc, par LancementVodka.Partie ailleurs (D1).
        public string Touches
        {
            get
            {
                // (1.7.0) Ceux du dossier de la partie (D1) : celui du paquet, sauf « vodka » sur le PC principal.
                string pres = Path.Combine(Donnees, "VODKA", "bindings.ini");
                if (File.Exists(pres)) return pres;
                string data = Path.Combine(Donnees, "data", "larp", "bindings.ini");
                return File.Exists(data) ? data : pres;
            }
        }

        // Profil configuré par le script. La recommandation du PC est indépendante.
        public string Console()
        {
            try
            {
                if (!File.Exists(Lanceur)) return "";
                return ProfilConsole.Prevu(File.ReadAllText(Lanceur));
            }
            catch { return ""; }
        }

        // (1.7.1, chantier P4) Le launch-banc.ps1 de ce paquet pose LARP_HNH_PLACEMENT = '1' (ligne active, pas en
        // commentaire) : la couche compte elle-même ses fils d'enregistrement d'après le processeur, et le launcher ne lui
        // passe plus ceux de hnh-pc.ini (LancementVodka.Partie). « journal » ou « 0 » : rien ne change.
        static readonly Regex LignePlacement = new Regex(@"^\s*\$env:LARP_HNH_PLACEMENT\s*=\s*['""]1['""]\s*(#.*)?$", RegexOptions.CultureInvariant | RegexOptions.Multiline);
        public bool PlacementHnh()
        {
            try { return File.Exists(Lanceur) && LignePlacement.IsMatch(File.ReadAllText(Lanceur)); }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { return false; }
        }

        // La taille d'image de la dernière partie, lue dans logs\play.log (ligne « ui layout ... output
        // 2560x1440 » de VODKA) ; « » : pas encore joué, ou pas trouvée.
        public string DerniereTaille()
        {
            try
            {
                if (!File.Exists(JournalJeu)) return "";
                using (var f = new FileStream(JournalJeu, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
                using (var r = new StreamReader(f, Encoding.UTF8))
                {
                    for (int i = 0; i < 400; i++)
                    {
                        string l = r.ReadLine();
                        if (l == null) break;
                        Match m = Regex.Match(l, @"^ui layout\s+output (\d{3,5}x\d{3,5})", RegexOptions.CultureInvariant);
                        if (m.Success) return m.Groups[1].Value;
                    }
                }
            }
            catch { }
            return "";
        }
    }

    // Tout ce que le launcher sait des paquets VODKA de cette installation.
    sealed class EtatVodka
    {
        public readonly List<PaquetVodka> Paquets = new List<PaquetVodka>();   // trouvés (prêts ou non)
        public bool Secours;             // outil\victory.exe (HNH-2026.12.05.2) est là
        public string VersionSecours = "";
        public string Base = "";         // la clé du paquet choisi, ou « secours »
        public PaquetVodka Actif;        // null : le secours (ou rien)
        // D1 : le paquet dont la partie, les réglages et les touches servent à toutes les builds VODKA
        // (le premier connu : celui que joue « GTA 6 ») ; null s'il n'y a aucun paquet.
        public PaquetVodka Commun;
        public string Repli = "";        // « » ; sinon pourquoi le paquet choisi n'est pas celui qui se lance
        public string BancJouer = "";    // references-copie\banc-larp131\jouer.ps1 (PC principal), sinon « »
        // jouer.ps1 joue « depart » (le bateau) dans son propre dossier de données (revue 37, point 4.1) :
        // sans ça, « Partie de mesure (bateau) » rangerait la partie du joueur, et n'est pas proposée.
        public bool DepartSur;
        public string Erreur = "";
        // (1.7.1) La config de ce PC (ConfigPc ; null : pas encore lue) et « Revenir aux réglages d'origine » (ses
        // préréglages coupés, ReglagesAppli.ConfigAuto).
        public ConfigPc Config;
        public bool PrereglagesCoupes;

        public bool ModeVodka { get { return Actif != null; } }

        // (1.7.1) Le PC du banc (le PC principal) : rien de la config n'y est appliqué ni écrit ; il reste en GROSSE, avec
        // le profil verrouillé de ses parties mesurées.
        public bool PcDuBanc { get { return BancJouer.Length > 0; } }

        // (1.7.1) Les préréglages de ce PC passés au jeu pour ce paquet (K4, paragraphes 2 et 3) : HNH build seulement
        // (« VODKA » reste tel que son auteur le publie), jamais sur le PC du banc, et rien après « réglages d'origine ».
        public List<string> Prereglages(PaquetVodka p)
        {
            if (Config == null || PrereglagesCoupes || PcDuBanc || p == null || Vodka.BuildDe(p) != Builds.Hnh) return new List<string>();
            return new List<string>(Config.Variables);
        }
        public PaquetVodka De(string cle) { return Paquets.FirstOrDefault(p => p.Cle == cle); }

        // La partie de ce paquet passe par le banc (jouer.ps1 -Paquet -Image) : elle est mesurée (règle
        // 25). Seulement sur le PC du banc, et pour les paquets qu'il connaît.
        public bool PartieMesuree(PaquetVodka p)
        {
            return p != null && BancJouer.Length > 0 && Vodka.PaquetsDuBanc.Contains(p.Cle);
        }
    }

    static class Vodka
    {
        public const string Titre = "7952987A";
        public const string Secours = "secours";

        // Les paquets que jouer.ps1 connaît (son paramètre -Paquet) parmi ceux du launcher.
        public static readonly string[] PaquetsDuBanc = { "vodka", "hnh-vodka" };

        // Ce qui, dans jouer.ps1, dit que « depart » joue dans son propre dossier (nom proposé par la
        // revue 37, point 4.1 : <paquet>\data-depart).
        public const string MarqueDepartSur = "data-depart";

        // Les paquets cherchés, dans cet ordre : le premier prêt est celui par défaut, et le premier
        // trouvé est le paquet commun (D1). Sur le PC principal : la copie de référence, que joue
        // « GTA 6 » et où est sa partie ; sur les autres PC : outil\vodka, le paquet installé.
        // (Revue 55, point 2.5 : le paquet installé par le launcher sur un autre PC est VODKA tel qu'il
        // est livré, sans BUILD.txt, ou notre build, avec son BUILD.txt : le nom et la version le disent.)
        // (1.7.0) La version de VODKA n'est plus écrite ici : elle est lue dans chaque paquet (VersionDe).
        public const string NomPublie = "VODKA (installé par le launcher)";
        public const string NomPublieNotreBuild = "HNH build (installé par le launcher)";
        public const string PrefixeManifesteV2 = "warm-manifest-v2-";
        public static string NomVodka(string version) { return string.IsNullOrEmpty(version) ? "VODKA" : "VODKA " + version; }
        public static string VersionLivree(string version) { return NomVodka(version) + " (skuza), tel qu'il est livré"; }

        static readonly string[][] Connus =
        {
            new[] { "vodka", @"references-copie\vodka-0.6.3", "VODKA d'origine (raccourci GTA 6)" },
            new[] { "vodka-publie", @"outil\vodka", NomPublie },
            new[] { "hnh-vodka", @"outil\hnh-vodka", "HNH GPT · Lot 2" },
            // (1.6.1) « VODKA » téléchargé depuis GitHub à côté de HNH build (Builds.Vodka) : jamais le paquet commun (D1) ni
            // celui par défaut quand HNH build est là, puisqu'il vient après lui.
            new[] { "vodka-officiel", @"outil\vodka-officiel", "VODKA" },
        };

        // (1.6.1) Le build (des trois qu'on choisit) que ce paquet fait tourner.
        public static BuildDuJeu BuildDe(PaquetVodka p)
        {
            return p != null && (p.Cle == "vodka" || p.Cle == "vodka-officiel") ? Builds.Vodka : Builds.Hnh;
        }

        // (1.7.0) La version de VODKA d'un paquet : le premier titre « ## x.y.z » de VODKA\CHANGELOG.md (celui de la version
        // livrée : « ## 0.7.1 - Particle fix, … ») ; sinon « VODKA x.y.z » sur la première ligne de BUILD.txt (notre build) ou
        // de BASE-VODKA.txt ; « » si rien ne le dit.
        static readonly Regex TitreVersion = new Regex(@"^##\s+v?(\d+\.\d+\.\d+)\b", RegexOptions.CultureInvariant);
        static readonly Regex VodkaVersion = new Regex(@"VODKA\s+v?(\d+\.\d+\.\d+)\b", RegexOptions.CultureInvariant);
        public static string VersionDe(string dossier)
        {
            try
            {
                string ch = Path.Combine(dossier, "VODKA", "CHANGELOG.md");
                if (File.Exists(ch))
                    using (var f = new FileStream(ch, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
                    using (var r = new StreamReader(f, Encoding.UTF8))
                        for (int i = 0; i < 400; i++)
                        {
                            string l = r.ReadLine();
                            if (l == null) break;
                            Match m = TitreVersion.Match(l);
                            if (m.Success) return m.Groups[1].Value;
                        }
                foreach (string n in new[] { "BUILD.txt", "BASE-VODKA.txt" })
                {
                    string b = Path.Combine(dossier, n);
                    if (!File.Exists(b)) continue;
                    Match m = VodkaVersion.Match(File.ReadLines(b).FirstOrDefault() ?? "");
                    if (m.Success) return m.Groups[1].Value;
                }
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { }
            return "";
        }

        public static bool Memes(string a, string b)
        {
            try { return string.Equals(Path.GetFullPath(a).TrimEnd('\\'), Path.GetFullPath(b).TrimEnd('\\'), StringComparison.OrdinalIgnoreCase); }
            catch { return string.Equals(a, b, StringComparison.OrdinalIgnoreCase); }
        }

        // (1.7.0) Le dossier que jouer.ps1 lance pour « vodka » (sa ligne « 'vodka' { $racine = … ») : un chemin entre
        // apostrophes, ou « Join-Path $copie '<nom>' » (le dossier references-copie). null : ligne absente ou illisible.
        static readonly Regex LigneVodkaDuBanc = new Regex(@"^\s*'vodka'\s*\{\s*\$racine\s*=\s*(?:'(?<chemin>[^']+)'|Join-Path\s+\$copie\s+'(?<nom>[^'\\/]+)')\s*;", RegexOptions.CultureInvariant | RegexOptions.Multiline);
        public static string ProgrammeDuBanc(string texteJouer, string racine)
        {
            if (string.IsNullOrEmpty(texteJouer)) return null;
            Match m = LigneVodkaDuBanc.Match(texteJouer);
            if (!m.Success) return null;
            if (m.Groups["chemin"].Success) { string c = m.Groups["chemin"].Value; return Path.IsPathRooted(c) ? c : null; }
            return Path.Combine(racine, "references-copie", m.Groups["nom"].Value);
        }

        public static PaquetVodka Lire(string cle, string dossier, string nom)
        {
            var p = new PaquetVodka { Cle = cle, Dossier = dossier, Nom = nom, Reference = cle == "vodka", NotreBuild = cle == "hnh-vodka" };
            foreach (string rel in new[] { @"VODKA\vodka.exe", @"VODKA\launch-banc.ps1", @"VODKA\D3D12\D3D12Core.dll", "game-dir.txt" })
                if (!File.Exists(Path.Combine(dossier, rel))) p.Manques.Add(rel);
            if (!Directory.Exists(Path.Combine(dossier, "VODKA", "shader-replace"))) p.Manques.Add(@"VODKA\shader-replace\");
            // (1.7.0) Sans le runtime Visual C++ (ni à côté de vodka.exe, ni dans Windows), vodka.exe ne démarre pas : Windows
            // afficherait une boîte d'erreur. Le paquet n'est pas prêt, et sa page donne le lien officiel de Microsoft.
            if (File.Exists(Path.Combine(dossier, "VODKA", "vodka.exe")))
            {
                string vc = InstallUnClic.ManqueVc(Path.Combine(dossier, "VODKA"));
                if (vc != null) { p.Manques.Add(vc); p.ManqueVc = true; }
            }
            try
            {
                if (File.Exists(p.FichierDossierJeu))
                {
                    p.DossierJeu = (File.ReadAllLines(p.FichierDossierJeu).FirstOrDefault() ?? "").Trim().TrimStart('\uFEFF');
                    if (p.DossierJeu.Length == 0 || !File.Exists(Path.Combine(p.DossierJeu, "game_scarlett_master.exe")))
                        p.Manques.Add("le jeu (game_scarlett_master.exe) dans « " + p.DossierJeu + " », le dossier que dit game-dir.txt");
                }
            }
            catch (Exception e) { p.Manques.Add("game-dir.txt illisible : " + e.Message); }
            // BUILD.txt (notre build) : « commit 5ebc7a0b ; identifiant ... ; compile le 2026-12-12 16:31 ».
            // (1.7.1, correctif) Toutes les lignes après la première, la première trouvée de chaque : le BUILD.txt du build
            // installé sur le PC principal a son commit en ligne 2 et sa date en ligne 3 ; celui d'une publication, les deux
            // en ligne 2.
            try
            {
                string build = Path.Combine(dossier, "BUILD.txt");
                if (File.Exists(build))
                {
                    string[] l = File.ReadAllLines(build);
                    for (int i = 1; i < l.Length && i < 40; i++)
                    {
                        Match m;
                        if (p.Commit.Length == 0 && (m = Regex.Match(l[i], @"\bcommit\s+([0-9a-f]{6,40})\b", RegexOptions.IgnoreCase)).Success) p.Commit = m.Groups[1].Value;
                        if (p.Compile.Length == 0 && (m = Regex.Match(l[i], @"compile le\s+(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2})", RegexOptions.IgnoreCase)).Success) p.Compile = m.Groups[1].Value;
                    }
                }
            }
            catch { }
            // Le paquet installé sur un autre PC : notre build seulement s'il a son BUILD.txt.
            p.VersionVodka = VersionDe(dossier);
            string vv = NomVodka(p.VersionVodka);
            if (cle == "vodka" && nom == "VODKA d'origine (raccourci GTA 6)") p.Nom = vv + " d'origine (raccourci GTA 6)";
            if (cle == "vodka-publie" && p.Commit.Length > 0) { p.NotreBuild = true; p.Nom = NomPublieNotreBuild; }
            else if (cle == "vodka-publie" && nom == NomPublie) p.Nom = vv + " (installé par le launcher)";
            p.Version = p.Reference ? (p.Commit.Length > 0 ? vv + " (skuza), tel quel, compilé depuis son code (commit " + p.Commit + ")" : VersionLivree(p.VersionVodka))
                : p.Commit.Length > 0 ? "HNH GPT sur " + vv + ", commit " + p.Commit.Substring(0, Math.Min(8, p.Commit.Length)) + (p.Compile.Length > 0 ? ", compilé le " + DateLisible(p.Compile) : "")
                : cle == "vodka-publie" || cle == "vodka-officiel" ? VersionLivree(p.VersionVodka)
                : "HNH build sur " + vv + " (BUILD.txt absent)";
            return p;
        }

        internal static string DateLisible(string iso)
        {
            DateTime d;
            if (DateTime.TryParseExact(iso, "yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture, DateTimeStyles.None, out d))
                return d.ToString("d MMM yyyy 'à' H'h'mm", Texte.Fr);
            return iso;
        }

        // Les paquets de l'installation, le secours, le banc, et la base choisie (« » : la première prête).
        public static EtatVodka Lire(string racine, string baseChoisie)
        {
            var e = new EtatVodka();
            if (string.IsNullOrEmpty(racine)) return e;
            try
            {
                string jouer = Path.Combine(racine, "references-copie", "banc-larp131", "jouer.ps1"), texteJouer = null;
                if (File.Exists(jouer))
                {
                    e.BancJouer = jouer;
                    try { texteJouer = File.ReadAllText(jouer); e.DepartSur = texteJouer.IndexOf(MarqueDepartSur, StringComparison.OrdinalIgnoreCase) >= 0; } catch { e.DepartSur = false; }
                }
                foreach (string[] c in Connus)
                {
                    string d = Path.Combine(racine, c[1]);
                    if (!EstUnPaquet(d)) continue;
                    // (1.7.0) « vodka » sur le PC principal : le programme que lance jouer.ps1, la partie dans le dossier commun.
                    string prog = c[0] == "vodka" ? ProgrammeDuBanc(texteJouer, racine) : null;
                    if (prog != null && !Memes(prog, d) && EstUnPaquet(prog))
                    {
                        PaquetVodka pv = Lire(c[0], prog, c[2]);
                        pv.DossierDonnees = d;
                        e.Paquets.Add(pv);
                    }
                    else e.Paquets.Add(Lire(c[0], d, c[2]));
                }
                string victory = Path.Combine(racine, "outil", "victory.exe");
                e.Secours = File.Exists(victory);
                if (e.Secours) e.VersionSecours = Installation.VersionOutil(racine);
            }
            catch (Exception x) { e.Erreur = x.Message; Journal.Erreur("Lecture des paquets VODKA", x); }
            Choisir(e, baseChoisie);
            return e;
        }

        // Un dossier est un paquet VODKA de l'installation s'il a VODKA\vodka.exe ou VODKA\launch-banc.ps1.
        static bool EstUnPaquet(string d)
        {
            return File.Exists(Path.Combine(d, "VODKA", "vodka.exe")) || File.Exists(Path.Combine(d, "VODKA", "launch-banc.ps1"));
        }

        // (1.6.2, correctif) Avant d'afficher ou de lancer un paquet (Horizon.LireVodka, « Continuer ma partie ») : dans chaque
        // paquet de l'installation, game-dir.txt qui manque est écrit si le jeu est là (InstallUnClic.ReparerDossierJeu). Le PC
        // resté bloqué sur « Il manque : game-dir.txt. » se répare ainsi tout seul dès que son launcher est à jour. Rend le
        // nombre de fichiers écrits.
        public static int ReparerDossiersJeu(string racine)
        {
            int n = 0;
            if (string.IsNullOrEmpty(racine)) return 0;
            foreach (string[] c in Connus)
            {
                try
                {
                    string d = Path.Combine(racine, c[1]);
                    if (EstUnPaquet(d) && InstallUnClic.ReparerDossierJeu(racine, d) != null) n++;
                }
                catch (Exception x) { Journal.Erreur("Réparation de game-dir.txt", x); }
            }
            return n;
        }

        // Le paquet commun (D1) : le premier trouvé, dans l'ordre de Connus (là est la partie du joueur,
        // même si son programme manquait un moment).
        public static PaquetVodka Commun(EtatVodka e) { return e.Paquets.FirstOrDefault(); }

        // La base : celle choisie si elle est là et prête ; sinon le premier paquet prêt ; sinon le
        // secours (revue 37, point 3.5 : jamais un paquet incomplet quand le secours est là) ; sinon le
        // paquet incomplet (sa page dit ce qui manque). Le choix gardé dans reglages.json ne change
        // pas : il revient dès que son paquet est complet.
        public static void Choisir(EtatVodka e, string baseChoisie)
        {
            string b = baseChoisie ?? "";
            e.Commun = Commun(e);
            e.Repli = "";
            if (b == Secours && e.Secours) { e.Base = Secours; e.Actif = null; return; }
            PaquetVodka voulu = b.Length > 0 && b != Secours ? e.De(b) : null;
            PaquetVodka p = voulu != null && voulu.Pret ? voulu : e.Paquets.FirstOrDefault(x => x.Pret);
            if (p == null && e.Secours)
            {
                e.Base = Secours;
                e.Actif = null;
                PaquetVodka manque = voulu ?? e.Paquets.FirstOrDefault();
                if (manque != null) e.Repli = "« " + manque.Nom + " » n'est pas complet (il manque " + string.Join(", ", manque.Manques) + ") : le jeu se lance avec le secours, l'ancienne base.";
                return;
            }
            if (p == null) p = voulu ?? e.Paquets.FirstOrDefault();
            if (p == null) { e.Base = ""; e.Actif = null; return; }
            if (voulu != null && voulu != p) e.Repli = "« " + voulu.Nom + " » n'est pas complet (il manque " + string.Join(", ", voulu.Manques) + ") : le jeu se lance avec « " + p.Nom + " ».";
            e.Base = p.Cle;
            e.Actif = p;
        }

        // Ce qui tourne déjà et empêche de lancer : le jeu (VODKA, larp, l'ancien outil, le jeu lui-même) ou
        // le banc. Revue 55, point 2.2 :
        //  - le jeu par son nom exact : vodka-launcher.exe, VODKA-Setup.exe ou un essai cargo des équipes
        //    (larp_loader-8cd9890776caf881.exe, larp_<crate>-<empreinte>.exe) ne sont pas le jeu ;
        //  - le banc par la ligne de commande de powershell.exe et de cmd.exe seulement (un éditeur qui a
        //    jouer.ps1 ouvert n'est pas le banc), et jamais une simulation ([-/]simuler), comme jouer.ps1
        //    (Get-SerieEnCours et Get-Refus).
        public static Func<List<string>> CeQuiTourneEssai;

        static readonly Regex NomDuJeu = new Regex(@"^(vodka|victory|larp|game_scarlett_master)\.exe$", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant);
        static readonly Regex LigneDuBanc = new Regex(@"(^|[\\/""'\s])(jouer\.ps1|lancer-suivant\.(ps1|cmd)|preparer-banc\.ps1|lancer-tout\.cmd|LANCER-LE-BANC\.cmd)", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant);
        static readonly Regex Simulation = new Regex(@"[-/]simuler", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant);

        // Ce qu'un programme en cours (son nom, sa ligne de commande) empêche, ou null. (Aussi pour l'essai.)
        public static string Gene(string nom, string ligne, string pid)
        {
            nom = (nom ?? "").Trim();
            ligne = ligne ?? "";
            if (NomDuJeu.IsMatch(nom)) return "le jeu tourne déjà (" + nom + ", n° " + pid + ")";
            bool interprete = nom.Equals("powershell.exe", StringComparison.OrdinalIgnoreCase) || nom.Equals("cmd.exe", StringComparison.OrdinalIgnoreCase);
            if (interprete && LigneDuBanc.IsMatch(ligne) && !Simulation.IsMatch(ligne)) return "le banc ou une partie mesurée tourne (" + nom + ", n° " + pid + ")";
            return null;
        }

        public static List<string> CeQuiTourne()
        {
            if (CeQuiTourneEssai != null) return CeQuiTourneEssai();
            var l = new List<string>();
            try
            {
                using (var s = new ManagementObjectSearcher("SELECT ProcessId, Name, CommandLine FROM Win32_Process"))
                using (ManagementObjectCollection r = s.Get())
                {
                    foreach (ManagementBaseObject o in r)
                    {
                        using (o)
                        {
                            string gene = Gene(Convert.ToString(o["Name"]), Convert.ToString(o["CommandLine"]), Convert.ToString(o["ProcessId"], CultureInfo.InvariantCulture));
                            if (gene != null) l.Add(gene);
                        }
                    }
                }
            }
            catch (Exception x) { Journal.Erreur("Liste des programmes en cours", x); }
            return l;
        }
    }
}
