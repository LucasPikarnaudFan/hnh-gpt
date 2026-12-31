// HNH Launcher : jouer sous VODKA (12 déc. 2026, tâche 16 ; refait le 12 déc. au soir, tâche 49,
// d'après la revue 37, points 3.1, 3.2 et 3.3, et la décision D1 du chef de projet).
//
//  « Continuer ma partie » : la partie du joueur continue, là où il l'a laissée. C'est la seule voie,
//    raccourci « GTA 6 » (--jouer) compris. Avant le lancement : une copie datée et vérifiée
//    (SHA-256) de la partie commune (D1 : celle du paquet commun, Vodka.cs), de ses options (storage\,
//    revue 55, point 2.1) et de son settings.ini, dans journal\sauvegardes-vodka\<paquet commun>\<date>\.
//    Puis :
//    - sur le PC du banc (references-copie\banc-larp131\jouer.ps1 existe) et pour un paquet qu'il
//      connaît : jouer.ps1 -Paquet <paquet> -Image <image>. La partie est mesurée (règle 25) ; la
//      partie, les réglages de départ et le manifeste des pipelines suivent la seule règle du banc
//      (le launcher n'a plus sa propre copie de cette règle : revue 37, point 3.1) ;
//    - ailleurs (un autre PC, sans banc) : VODKA\launch-banc.ps1 du paquet, en direct, sans
//      mesure. Si le paquet choisi n'est pas le paquet commun, la partie, les touches et la taille
//      d'image du paquet commun lui sont passées (-Reglages LARP_DATA_DIR, LARP_MNK_BINDINGS,
//      LARP_RESOLUTION ; launch-banc.ps1 les pose après les siennes).
//  « Partie de mesure (bateau) » : le banc, jouer.ps1 -Paquet <paquet> -Image <image> -Partie depart
//    (PC principal seulement). Proposée seulement quand jouer.ps1 joue « depart » dans son propre
//    dossier de données (revue 37, point 4.1 : sinon la partie du joueur serait rangée).
// Règle 15 : les sauvegardes ne sont touchées que par la copie et la remise du banc. Le launcher copie
// (il ne remet rien lui-même) ; la remise est celle de jouer.ps1.
// Rien ici ne lance quoi que ce soit pendant un essai : l'essai ne fait que construire les commandes
// (et jouer.ps1 n'y est lancé qu'avec -Simuler, qui ne fait que dire).
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;

namespace Hnh
{
    // Les copies protégées des sauvegardes, faites avant chaque partie lancée d'ici : une copie datée
    // des dossiers saves (la partie) et storage (les options du jeu) du paquet et de son settings.ini,
    // relue fichier par fichier (SHA-256) contre l'original. Rien n'est jamais effacé ni remis par le
    // launcher.
    static class SauvegardesVodka
    {
        public sealed class Copie
        {
            public string Dossier = "";
            public int Fichiers;                 // en tout
            public int FichiersPartie;           // saves\
            public int FichiersOptions;          // storage\ (revue 55, point 2.1)
            public bool AvecReglages;            // settings.ini
            public long Octets;
            public bool Reussie;
            public bool Rien;            // pas encore de partie dans ce paquet (saves\ vide ou absent)
            public string Erreur = "";
        }

        // Ce que dit le résumé d'une partie de la copie faite juste avant (revue 55, point 2.1).
        public static string Phrase(Copie c)
        {
            if (c.Fichiers == 0) return "copie protégée : pas encore de partie, d'options ni de réglages, rien à copier";
            var quoi = new List<string>();
            quoi.Add(c.Rien ? "pas encore de partie" : Texte.Pluriel(c.FichiersPartie, "fichier", "fichiers") + " de la partie");
            if (c.FichiersOptions > 0) quoi.Add(Texte.Pluriel(c.FichiersOptions, "fichier", "fichiers") + " des options du jeu");
            if (c.AvecReglages) quoi.Add("settings.ini");
            string liste = quoi.Count == 1 ? quoi[0] : string.Join(", ", quoi.Take(quoi.Count - 1)) + " et " + quoi[quoi.Count - 1];
            return "copie protégée : " + liste + ", relus, dans " + c.Dossier;
        }

        public static string Racine(string installation, PaquetVodka p) { return Path.Combine(installation, "journal", "sauvegardes-vodka", p.Cle); }

        // Les copies déjà faites, la plus récente d'abord.
        public static List<string> Copies(string installation, PaquetVodka p)
        {
            try
            {
                string r = Racine(installation, p);
                if (!Directory.Exists(r)) return new List<string>();
                return Directory.GetDirectories(r).Where(d => File.Exists(Path.Combine(d, "empreintes.txt"))).OrderByDescending(d => Path.GetFileName(d), StringComparer.Ordinal).ToList();
            }
            catch { return new List<string>(); }
        }

        static string Sha(string f) { return Hachage.Fichier(f, null, CancellationToken.None); }

        // Les fichiers d'un dossier du paquet, chacun avec son chemin dans la copie (« vers\... »).
        static List<KeyValuePair<string, string>> Liste(string dossier, string vers)
        {
            var l = new List<KeyValuePair<string, string>>();
            if (Directory.Exists(dossier))
                foreach (string f in Directory.EnumerateFiles(dossier, "*", SearchOption.AllDirectories).OrderBy(x => x, StringComparer.Ordinal))
                    l.Add(new KeyValuePair<string, string>(f, Path.Combine(vers, f.Substring(dossier.Length).TrimStart('\\'))));
            return l;
        }

        // La copie : saves\ (la partie), storage\ (les options du jeu : settings\settings.xml, cloudcache,
        // cloudpers... ; revue 55, point 2.1 : sur un autre PC, sans banc, cette copie est la seule) et
        // settings.ini (les réglages du jeu, que le banc remplace par les siens au début d'une partie de
        // mesure), relus après copie. Rien n'est jamais effacé.
        public static Copie Garder(string installation, PaquetVodka p, string pourquoi, DateTime quand)
        {
            var c = new Copie();
            try
            {
                var fichiers = Liste(p.Sauvegardes, "saves");     // (original, chemin dans la copie)
                c.FichiersPartie = fichiers.Count;
                c.Rien = fichiers.Count == 0;
                var options = Liste(p.Options, "storage");
                c.FichiersOptions = options.Count;
                fichiers.AddRange(options);
                c.AvecReglages = File.Exists(p.Reglages);
                if (c.AvecReglages) fichiers.Add(new KeyValuePair<string, string>(p.Reglages, "settings.ini"));
                if (fichiers.Count == 0) { c.Reussie = true; return c; }
                string nom = quand.ToString("yyyyMMdd-HHmmss", CultureInfo.InvariantCulture) + "-" + pourquoi;
                c.Dossier = Path.Combine(Racine(installation, p), nom);
                for (int i = 2; Directory.Exists(c.Dossier); i++) c.Dossier = Path.Combine(Racine(installation, p), nom + "-" + i);
                var lignes = new List<string>
                {
                    "# Copie protégée faite par " + Appli.Nom + " " + Appli.VersionTexte + " le " + quand.ToString("yyyy-MM-dd HH:mm:ss", CultureInfo.InvariantCulture) + " (" + pourquoi + ").",
                    "# Depuis : " + p.Data,
                    "# Une ligne par fichier : chemin dans cette copie | octets | SHA-256 (relu sur la copie).",
                };
                foreach (var f in fichiers)
                {
                    string vers = Path.Combine(c.Dossier, f.Value);
                    Directory.CreateDirectory(Path.GetDirectoryName(vers));
                    string avant = Sha(f.Key);
                    File.Copy(f.Key, vers, false);
                    string apres = Sha(vers);
                    long taille = new FileInfo(vers).Length;
                    if (avant != apres || taille != new FileInfo(f.Key).Length) throw new IOException("la copie de « " + f.Value + " » ne relit pas comme l'original");
                    lignes.Add(f.Value + " | " + taille + " | " + apres);
                    c.Fichiers++;
                    c.Octets += taille;
                }
                File.WriteAllLines(Path.Combine(c.Dossier, "empreintes.txt"), lignes, new UTF8Encoding(true));
                c.Reussie = true;
                Journal.Info("Copie protégée (" + pourquoi + ") : " + c.Fichiers + " fichiers (partie " + c.FichiersPartie + ", options " + c.FichiersOptions + ", settings.ini " + (c.AvecReglages ? "oui" : "non") + "), " + c.Octets + " octets, dans " + c.Dossier);
            }
            catch (Exception e) { c.Erreur = e.Message; Journal.Erreur("Copie protégée des sauvegardes", e); }
            return c;
        }

        // Relit une copie contre ses empreintes (essais, et page « Lancement »).
        public static bool Relire(string dossier, out string detail)
        {
            detail = "";
            try
            {
                string[] l = File.ReadAllLines(Path.Combine(dossier, "empreintes.txt"));
                int n = 0;
                foreach (string ligne in l)
                {
                    if (ligne.StartsWith("#", StringComparison.Ordinal) || ligne.Trim().Length == 0) continue;
                    string[] t = ligne.Split('|').Select(x => x.Trim()).ToArray();
                    string f = Path.Combine(dossier, t[0]);
                    if (!File.Exists(f) || new FileInfo(f).Length != long.Parse(t[1], CultureInfo.InvariantCulture) || Sha(f) != t[2]) { detail = "différent : " + t[0]; return false; }
                    n++;
                }
                detail = n + " fichier(s) relus";
                return true;
            }
            catch (Exception e) { detail = e.Message; return false; }
        }
    }

    static class LancementVodka
    {
        public sealed class Commande
        {
            public string Programme = "", Arguments = "", Dossier = "";
            public string Texte { get { return "\"" + Programme + "\" " + Arguments; } }
        }

        static string PowerShell()
        {
            string s = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.System), "WindowsPowerShell", "v1.0", "powershell.exe");
            return File.Exists(s) ? s : "powershell.exe";
        }

        // Un chemin qui passe par « cmd /c » ne doit pas contenir de % : cmd y développerait %NOM% (revue 37,
        // point 3.7 ; revue 55, remarque 3.1). Le cas est très rare (un dossier d'installation avec un %) :
        // il est refusé, comme pour -Reglages.
        static void SansPourcent(string chemin, string quoi)
        {
            if ((chemin ?? "").IndexOf('%') >= 0) throw new InvalidOperationException(quoi + " contient un % (" + chemin + ") : il ne peut pas être passé au jeu ; un dossier sans % règle ça");
        }

        // jouer.ps1 du banc, pour ce paquet et cette image (« plus » : d'autres mots, comme -Partie depart).
        static Commande Banc(EtatVodka e, PaquetVodka p, ImageVodka i, string plus, bool simuler)
        {
            if (!e.PartieMesuree(p)) throw new InvalidOperationException(e.BancJouer.Length == 0 ? "le banc n'est pas sur ce PC" : "le banc ne connaît que " + string.Join(" et ", Vodka.PaquetsDuBanc));
            SansPourcent(e.BancJouer, "le chemin du banc");
            return new Commande
            {
                Programme = PowerShell(),
                // (1.7.1) Le banc ne reçoit que les images qu'il connaît (le 2K DLSS Équilibré lui donne le 2K DLSS Qualité).
                Arguments = "-NoProfile -File \"" + e.BancJouer + "\" -Paquet " + p.Cle + " -Image " + ImageVodka.PourLeBanc(i).Cle + plus + (simuler ? " -Simuler" : ""),
                Dossier = Path.GetDirectoryName(e.BancJouer),
            };
        }

        static bool Memes(string a, string b)
        {
            try { return string.Equals(Path.GetFullPath(a).TrimEnd('\\'), Path.GetFullPath(b).TrimEnd('\\'), StringComparison.OrdinalIgnoreCase); }
            catch { return string.Equals(a, b, StringComparison.OrdinalIgnoreCase); }
        }

        // « Continuer ma partie » (voir l'en-tête). « image » : celle du settings.ini commun (null : une
        // autre) ; « taille » : sa ligne resolution telle quelle (pour LARP_RESOLUTION, sans banc).
        // « simuler » ne vaut que pour jouer.ps1 (son -Simuler, qui ne fait que dire).
        public static Commande Partie(EtatVodka e, PaquetVodka p, ImageVodka image, string taille, bool simuler)
        {
            if(!Memes(p.Dossier,Gpt.Pack(Gpt.ProfileRoot)))
                throw new InvalidOperationException("Profil GPT incorrect");
            var r=new List<string>();
            string consolePc;
            string filsPc=InstallUnClic.ProfilPc.Lire(p.Dossier,out consolePc);
            if(filsPc!=null && !p.PlacementHnh())r.Add("LARP_SUBRENDER_WORKERS="+filsPc);
            r.AddRange(e.Prereglages(p));
            return new Commande {Programme=Chemins.Exe,Arguments=GptSession.Arguments(Gpt.ProfileRoot,r),Dossier=p.Bin};
        }

        // « Partie de mesure (bateau) » : le banc (jouer.ps1), pour ce paquet et cette image, à partir du
        // bateau (-Partie depart).
        public static Commande Mesure(EtatVodka e, PaquetVodka p, ImageVodka i, bool simuler)
        {
            return Banc(e, p, i, " -Partie depart", simuler);
        }

        public sealed class Resultat
        {
            public int Code = -1;
            public bool Lance, Detache;
            // La fenêtre du jeu a été vue pendant le lancement (revue 55, point 2.3 : sans elle, et avec un
            // code autre que 0, le jeu n'a pas démarré : refus du banc, fichier qui manque...).
            public bool JeuVu;
            public string Erreur, Sortie = "";
            public DateTime Debut, Fin;
            public readonly List<string> Lignes = new List<string>();
        }

        // Ce que le launcher dit à la fin d'un lancement : le message du bandeau, sa couleur, et les lignes
        // du résumé (« Dernière partie lancée d'ici »).
        public sealed class Bilan
        {
            public string Message = "", Couleur = "Accent";
            public bool PasDemarre;
            public readonly List<string> Lignes = new List<string>();
        }

        // Le message d'une erreur de PowerShell dans ce qu'a écrit le lancement (« throw » de jouer.ps1 ou de
        // launch-banc.ps1, ou Write-Error), sans le bloc technique qui le suit (« Au caractère… », « + … »,
        // « CategoryInfo… ») ; « debut » : la ligne où commence l'erreur (-1 : pas d'erreur reconnue).
        // PowerShell coupe un long message à la largeur de sa console (119 caractères pour les 120 colonnes de
        // Windows) : entre deux mots, le morceau garde l'espace à sa fin ; au milieu d'un mot plus long que la
        // ligne (un long chemin sans espace), il prend toute la largeur, sans espace (revue 64, point 2.1). Les
        // morceaux sont donc recollés tels quels. Un Write-Error commence par « <script>.ps1 : », qui est ôté.
        public static string MessageErreur(IList<string> lignes, out int debut)
        {
            debut = -1;
            if (lignes == null) return "";
            int info = -1;
            for (int i = 0; i < lignes.Count; i++)
                if (Regex.IsMatch(lignes[i] ?? "", @"^\s*\+\s*CategoryInfo\s*:")) { info = i; break; }
            if (info < 0) return "";
            int position = -1;
            for (int i = info - 1; i >= 0; i--)
                if (Regex.IsMatch(lignes[i] ?? "", @"^(Au caract|At\s|Au niveau)", RegexOptions.IgnoreCase)) { position = i; break; }
            if (position <= 0) return "";
            int fin = position - 1;
            while (fin >= 0 && (lignes[fin] ?? "").Trim().Length == 0) fin--;
            if (fin < 0) return "";
            int largeur;
            string id = SansBlancs(Identifiant(lignes, info, out largeur));
            int d = -1;
            // Le « throw » d'un texte (tous ceux de jouer.ps1 et de launch-banc.ps1) : FullyQualifiedErrorId redit
            // le message ; ses lignes sont celles qui le redonnent, aux espaces près. Une ligne écrite avant, même
            // de toute la largeur, ne s'y colle pas.
            if (id.Length > 0)
            {
                string queue = "";
                for (int i = fin; i >= 0; i--)
                {
                    if ((lignes[i] ?? "").Trim().Length == 0) break;
                    queue = SansBlancs(lignes[i]) + queue;
                    if (queue.Length > id.Length || !id.EndsWith(queue, StringComparison.Ordinal)) break;
                    if (queue.Length == id.Length) { d = i; break; }
                }
            }
            // Sinon (une autre erreur) : les morceaux coupés par la console, finis par une espace (entre deux mots)
            // ou de toute la largeur de la ligne (au milieu d'un mot).
            if (d < 0)
            {
                if (largeur == 0) largeur = LargeurPosition(lignes, position, info);
                d = fin;
                while (d > 0)
                {
                    string l = lignes[d - 1] ?? "";
                    if (l.Trim().Length == 0 || (!l.EndsWith(" ", StringComparison.Ordinal) && l.Length != largeur)) break;
                    d--;
                }
            }
            debut = d;
            var m = new StringBuilder();
            for (int i = d; i <= fin; i++) m.Append(lignes[i] ?? "");
            return Regex.Replace(m.ToString().Trim(), @"^[A-Za-z]:\\[^:]*\.ps1\s+:\s+", "");
        }

        static string SansBlancs(string s) { return Regex.Replace(s ?? "", @"\s+", ""); }

        // Le texte de « FullyQualifiedErrorId » et de ses lignes de suite (pour le « throw » d'un texte, c'est le
        // message) ; « largeur » : la longueur de sa première ligne quand PowerShell l'a coupée (0 sinon).
        static string Identifiant(IList<string> lignes, int info, out int largeur)
        {
            largeur = 0;
            for (int i = info + 1; i < lignes.Count; i++)
            {
                Match m = Regex.Match(lignes[i] ?? "", @"^\s*\+\s*FullyQualifiedErrorId\s*:\s?(.*)$");
                if (!m.Success) continue;
                var t = new StringBuilder(m.Groups[1].Value);
                // (Revue 64 bis, 6.1 : selon l'alignement, une ligne de suite commence par 1 à 4 espaces : toute ligne
                // indentée en est, jusqu'à la ligne vide.)
                for (int j = i + 1; j < lignes.Count && Regex.IsMatch(lignes[j] ?? "", @"^\s+\S"); j++)
                {
                    if (j == i + 1) largeur = (lignes[i] ?? "").Length;
                    t.Append(lignes[j]);
                }
                return t.ToString();
            }
            return "";
        }

        // La largeur de la console d'après la ligne « Au caractère … », quand PowerShell l'a coupée au milieu du
        // chemin du script ; sinon 119 (la console de 120 colonnes de Windows).
        static int LargeurPosition(IList<string> lignes, int position, int info)
        {
            string p = lignes[position] ?? "", suite = position + 1 < info ? lignes[position + 1] ?? "" : "";
            if (suite.Trim().Length > 0 && !suite.TrimStart().StartsWith("+", StringComparison.Ordinal) && !p.EndsWith(" ", StringComparison.Ordinal)) return p.Length;
            return 119;
        }

        // Au-delà, un lancement est une partie jouée même si la fenêtre du jeu n'a pas été vue (un refus du banc ou
        // de launch-banc.ps1 vient en quelques secondes) : jamais « n'a pas démarré » après une longue partie.
        public static readonly TimeSpan DureePartie = TimeSpan.FromMinutes(3);

        // La fin d'un lancement, dite simplement (revue 55, point 2.3).
        public static Bilan Finir(Resultat r)
        {
            var b = new Bilan();
            List<string> sortie;
            lock (r.Lignes) sortie = r.Lignes.ToList();
            bool joue = r.JeuVu || r.Fin - r.Debut >= DureePartie;
            if (r.Erreur != null)
            {
                b.Lignes.Add("lancement impossible : " + r.Erreur);
                b.Message = "Le jeu n'a pas pu être lancé : " + r.Erreur;
                b.Couleur = "Mauvais";
            }
            else if (r.Detache)
            {
                b.Lignes.Add("le launcher n'attend plus le jeu (il continue de tourner)");
                b.Message = "Le launcher n'attend plus le jeu ; le jeu, lui, continue.";
                b.Couleur = "Alerte";
            }
            else if (!joue && r.Code != 0)
            {
                // Le jeu n'a pas démarré : le message de l'erreur seulement, sans son bloc technique ; avant
                // lui, ce que le lancement a écrit (au plus 8 lignes).
                int debut;
                string m = MessageErreur(sortie, out debut);
                var avant = (debut >= 0 ? sortie.Take(debut) : sortie).Where(l => l.Trim().Length > 0).ToList();
                if (m.Length == 0 && debut < 0 && avant.Count > 0 && !EstDuBloc(avant[avant.Count - 1])) { m = avant[avant.Count - 1].Trim(); avant.RemoveAt(avant.Count - 1); }
                avant = avant.Where(l => !EstDuBloc(l)).ToList();
                b.PasDemarre = true;
                b.Lignes.Add("le jeu n'a pas démarré (code " + r.Code + ", après " + Texte.Duree((r.Fin - r.Debut).TotalSeconds) + ")" + (m.Length > 0 ? " : " + m : ""));
                b.Lignes.AddRange(avant.Skip(Math.Max(0, avant.Count - 8)));
                b.Message = m.Length > 0 ? "Le jeu n'a pas démarré : " + m + (m.EndsWith(".", StringComparison.Ordinal) ? "" : ".") : "Le jeu n'a pas démarré (code de sortie " + r.Code + "). Le résumé est dans « Mes parties ».";
                b.Couleur = "Alerte";
            }
            else
            {
                b.Lignes.Add("fini, code " + r.Code + ", après " + Texte.Duree((r.Fin - r.Debut).TotalSeconds) + (r.JeuVu ? "" : " (la fenêtre du jeu n'a pas été vue)"));
                var lues = sortie.Where(l => l.Trim().Length > 0).ToList();
                b.Lignes.AddRange(lues.Skip(Math.Max(0, lues.Count - 8)));
                // (Une partie jouée qui finit sur une erreur : son message, sans le bloc technique.)
                int debut;
                string m = r.Code != 0 ? MessageErreur(sortie, out debut) : "";
                b.Message = !joue ? "Le jeu s'est arrêté sans ouvrir sa fenêtre (code de sortie " + r.Code + "). Le résumé est dans « Mes parties »."
                    : "Partie terminée (code de sortie " + r.Code + ")" + (m.Length > 0 ? " : " + m + (m.EndsWith(".", StringComparison.Ordinal) ? "" : ".") : ".") + " Le résumé est dans « Mes parties ».";
                b.Couleur = r.Code == 0 && joue ? "Bon" : "Alerte";
            }
            if(r.Code==49303||r.Code==DemarrageJeu.Point){
                string info=sortie.LastOrDefault(l=>l!=null&&l.StartsWith(DemarrageJeu.Prefixe,StringComparison.Ordinal)&&l.Length<420);
                b.Message=info!=null?info.Substring(DemarrageJeu.Prefixe.Length):
                    r.Code==49303?Langue.L("Jeu incomplet. Vérifie le dossier du jeu.","Incomplete game. Check your game folder."):DemarrageJeu.Message("");
                b.Couleur="Alerte";
                b.Lignes.Add(b.Message);
            }
            if (r.Sortie.Length > 0) b.Lignes.Add("tout ce qu'a écrit le lancement : " + r.Sortie);
            return b;
        }

        // Une ligne du bloc technique d'une erreur de PowerShell.
        static bool EstDuBloc(string l)
        {
            return Regex.IsMatch(l ?? "", @"^\s*\+|^(Au caract|At\s|Au niveau)", RegexOptions.IgnoreCase);
        }

        // Le fichier où va ce qu'écrit une partie lancée d'ici (données du launcher, parties\).
        public static string FichierSortie(PaquetVodka p, string quoi, DateTime quand)
        {
            return Path.Combine(Chemins.DonneesAppli, "parties", quand.ToString("yyyyMMdd-HHmmss", CultureInfo.InvariantCulture) + "-" + quoi + "-" + p.Cle + ".txt");
        }

        // Lance une commande sans fenêtre de console et attend sa fin. Ce qu'elle écrit va dans un
        // fichier (par cmd.exe, et non par un tuyau vers le launcher : si le launcher se ferme ou
        // n'attend plus, le jeu et le banc continuent et finissent leur travail, comme sans lui) ; le
        // launcher le relit chaque seconde. « jeu » est appelé une fois, avec son numéro, quand la
        // fenêtre de vodka.exe de ce paquet est là (le launcher lui laisse alors le clavier). « arret » :
        // le launcher n'attend plus ; le jeu, lui, continue (le launcher ne ferme jamais le jeu).
        public static Resultat Lancer(Commande c, string exeJeu, string fichierSortie, Action<string> ligne, Action<int> jeu, CancellationToken arret)
        {
            var r = new Resultat { Debut = DateTime.Now, Sortie = fichierSortie };
            Process p = null;
            long lu = 0;
            var morceau = new List<byte>();
            // (Les lignes entières seulement : une fin de ligne coupe toujours entre deux caractères.)
            Action lire = () =>
            {
                try
                {
                    if (!File.Exists(fichierSortie)) return;
                    byte[] neuf;
                    using (var f = new FileStream(fichierSortie, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
                    {
                        if (f.Length <= lu) return;
                        f.Seek(lu, SeekOrigin.Begin);
                        neuf = new byte[f.Length - lu];
                        int n = 0;
                        while (n < neuf.Length) { int k = f.Read(neuf, n, neuf.Length - n); if (k <= 0) break; n += k; }
                        if (n < neuf.Length) Array.Resize(ref neuf, n);
                        lu += n;
                    }
                    foreach (byte b in neuf)
                    {
                        if (b != (byte)'\n') { morceau.Add(b); continue; }
                        string l = Oem.GetString(morceau.ToArray()).TrimEnd('\r');
                        morceau.Clear();
                        lock (r.Lignes) r.Lignes.Add(l);
                        if (ligne != null && l.Trim().Length > 0) ligne(l);
                    }
                }
                catch { }
            };
            try
            {
                SansPourcent(c.Texte, "la commande");
                SansPourcent(fichierSortie, "le fichier de sortie");
                Directory.CreateDirectory(Path.GetDirectoryName(fichierSortie));
                string cmd = Path.Combine(Environment.SystemDirectory, "cmd.exe");
                var psi = new ProcessStartInfo(cmd, "/d /s /c \"" + c.Texte + " > \"" + fichierSortie + "\" 2>&1\"")
                {
                    UseShellExecute = false, CreateNoWindow = true, WindowStyle = ProcessWindowStyle.Hidden, WorkingDirectory = c.Dossier,
                };
                bool natif=c.Programme==Chemins.Exe && c.Arguments.StartsWith(GptSession.Flag+" ",StringComparison.Ordinal);
                if(natif) psi=new ProcessStartInfo(c.Programme,c.Arguments) {UseShellExecute=false,CreateNoWindow=true,WorkingDirectory=c.Dossier};
                foreach (string k in psi.EnvironmentVariables.Keys.Cast<string>().Where(k => k.StartsWith("LARP_", StringComparison.OrdinalIgnoreCase)).ToList()) psi.EnvironmentVariables.Remove(k);
                psi.EnvironmentVariables.Remove("HNH_ONLINE_ORDRE");
                psi.EnvironmentVariables.Remove("HNH_ONLINE_RACINE");
                if (natif && c.Arguments==GptSession.Flag+" X "+OnlinePartie.Mode) psi.EnvironmentVariables["HNH_ONLINE_ORDRE"]=OnlinePartie.OrdreValide(Online.Ordre);
                Journal.Info("Lancement : " + c.Texte + " (sortie dans " + fichierSortie + ")");
                p = Process.Start(psi);
                r.Lance = true;
                while (!p.WaitForExit(1000))
                {
                    lire();
                    if (arret.IsCancellationRequested) { r.Detache = true; break; }
                    if (!r.JeuVu)
                    {
                        int pid = FenetreDuJeu(exeJeu);
                        if (pid > 0) { r.JeuVu = true; if (jeu != null) jeu(pid); }
                    }
                }
                if (!r.Detache)
                {
                    p.WaitForExit();
                    r.Code = p.ExitCode;
                    if(natif && !r.JeuVu) {
                        switch(p.ExitCode) {
                            case 41:r.Erreur="Une partie est déjà ouverte."; break;
                            case 42:case 43:r.Erreur="Le profil demandé est indisponible."; break;
                            case 44:r.Erreur="La vérification du moteur a échoué."; break;
                            case 45:r.Erreur="Copie protégée impossible. Ta partie a été conservée."; break;
                            case 46:r.Erreur="Erreur au démarrage. Consulte le journal du launcher."; break;
                        }
                    }
                    lire();
                    if (morceau.Count > 0) { lock (r.Lignes) r.Lignes.Add(Oem.GetString(morceau.ToArray()).TrimEnd('\r')); morceau.Clear(); }
                }
            }
            catch (Exception e) { r.Erreur = e.Message; Journal.Erreur("Lancement de " + c.Texte, e); }
            finally { if (p != null) p.Dispose(); }
            r.Fin = DateTime.Now;
            Journal.Info("Fin du lancement : " + (r.Erreur != null ? "impossible (" + r.Erreur + ")" : r.Detache ? "le launcher n'attend plus" : "code " + r.Code) + " après " + Texte.Duree((r.Fin - r.Debut).TotalSeconds));
            return r;
        }

        // Ce qu'écrit PowerShell dans un fichier : la page de code OEM de Windows (850 en français).
        static readonly Encoding Oem = OemOuUtf8();
        static Encoding OemOuUtf8()
        {
            try { return Encoding.GetEncoding(CultureInfo.CurrentCulture.TextInfo.OEMCodePage); } catch { return new UTF8Encoding(false); }
        }

        // Le numéro du vodka.exe de ce chemin quand sa fenêtre est là ; 0 sinon.
        public static int FenetreDuJeu(string exe)
        {
            foreach (Process x in Process.GetProcessesByName("vodka").Concat(Process.GetProcessesByName(Gpt.R2Name)))
            {
                using (x)
                {
                    try
                    {
                        if (x.MainWindowHandle == IntPtr.Zero) continue;
                        string chemin = x.MainModule != null ? x.MainModule.FileName : "";
                        if (string.IsNullOrEmpty(exe) || string.Equals(Path.GetFullPath(chemin), Path.GetFullPath(exe), StringComparison.OrdinalIgnoreCase)) return x.Id;
                    }
                    catch { }
                }
            }
            return 0;
        }

        public static bool VodkaTourne()
        {
            foreach(string name in new[]{"vodka",Gpt.R2Name,"larp-coop","larp"}) {
                Process[] l = Process.GetProcessesByName(name);
                bool partie=false;
                foreach (Process x in l){partie|=!Images1161.EstLaPreparation(x.Id);x.Dispose();}
                if(partie)return true;
            }
            return false;
        }
    }
}
