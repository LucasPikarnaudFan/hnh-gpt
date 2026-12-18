// HNH Launcher : les réglages du jeu sous VODKA (12 déc. 2026, tâche 16).
//
// Un seul fichier de réglages : data\7952987A\settings.ini du paquet. C'est celui que lit VODKA, et
// celui qu'écrit son menu F10 (crates\larp-hle\src\settings\file.rs) : le launcher et le menu en jeu
// disent donc toujours la même chose. Le launcher le relit à chaque affichage et n'y change que les
// lignes que l'utilisateur choisit ; tout le reste (commentaires, autres clés, fins de ligne) reste tel quel.
// L'image se règle comme le fait jouer.ps1 du banc : lignes « resolution » et « upscaler_mode »
// (launch-banc.ps1 tire LARP_RESOLUTION de la première ; VODKA ne lit la taille que là).
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;

namespace Hnh
{
    sealed class IniVodka
    {
        // Le settings.ini de départ quand le paquet n'en a pas encore (notre build, jamais lancé) :
        // celui du banc (references-copie\banc-larp131\depart\settings-vodka.ini, 12 déc. 2026,
        // 250 octets), à l'octet près. Rien n'y est plus bas que les réglages du PC principal.
        public const string TexteDepart =
            "[picture]\n" +
            "resolution = 2560x1440\n" +
            "display_mode = borderless\n" +
            "hdr = off\n" +
            "frame_rate = 60\n" +
            "upscaler = dlss\n" +
            "upscaler_mode = quality\n" +
            "upscaler_sharpening = off\n" +
            "frame_generator = dlss\n" +
            "frame_generation = off\n" +
            "reflex = on\n" +
            "texture_detail = full\n" +
            "first_person = off\n";

        public readonly string Chemin;
        readonly List<string> lignes = new List<string>();
        string fin = "\n";             // la fin de ligne du fichier (CR LF ou LF), gardée
        string marque = "";            // une marque UTF-8 au début, gardée telle quelle
        public bool Existe;
        public string Erreur = "";

        public IniVodka(string chemin)
        {
            Chemin = chemin;
            string texte = TexteDepart;
            Existe = File.Exists(chemin);
            if (Existe)
            {
                // (Lu octet par octet : une marque UTF-8 au début reste dans le texte, puis dans le fichier.)
                try { texte = new UTF8Encoding(false).GetString(File.ReadAllBytes(chemin)); }
                catch (Exception e) { Erreur = e.Message; texte = ""; }
            }
            if (texte.StartsWith("\uFEFF", StringComparison.Ordinal)) { marque = "\uFEFF"; texte = texte.Substring(1); }
            fin = texte.Contains("\r\n") ? "\r\n" : "\n";
            string[] l = texte.Replace("\r\n", "\n").Split('\n');
            int n = l.Length;
            if (n > 0 && l[n - 1].Length == 0) n--;     // (la dernière fin de ligne)
            for (int i = 0; i < n; i++) lignes.Add(l[i]);
        }

        // Une ligne « clé = valeur » (comme file.rs, entry) : la clé et la valeur sans commentaire.
        static bool Entree(string ligne, out string cle, out string valeur)
        {
            cle = valeur = null;
            string t = ligne.Trim();
            if (t.Length == 0 || t[0] == ';' || t[0] == '#' || t[0] == '[') return false;
            int egal = t.IndexOf('=');
            if (egal < 0) return false;
            cle = t.Substring(0, egal).Trim();
            string v = t.Substring(egal + 1);
            int c = v.IndexOfAny(new[] { ';', '#' });
            valeur = (c >= 0 ? v.Substring(0, c) : v).Trim();
            return true;
        }

        // La valeur d'une clé (sa dernière ligne, comme VODKA) ; null si le fichier ne l'a pas.
        public string Valeur(string cle)
        {
            string trouve = null;
            foreach (string l in lignes)
            {
                string k, v;
                if (Entree(l, out k, out v) && string.Equals(k, cle, StringComparison.OrdinalIgnoreCase)) trouve = v;
            }
            return trouve;
        }

        // « clé = valeur » à la place de chacune de ses lignes (comme Get-IniImage de jouer.ps1) ; une
        // clé absente va après la dernière ligne de sa section, une section absente à la fin (comme
        // file.rs, set). Rend vrai si le texte change.
        public bool Poser(string cle, string valeur, string section = "picture")
        {
            string nouvelle = cle + " = " + valeur;
            bool vue = false, change = false;
            for (int i = 0; i < lignes.Count; i++)
            {
                string k, v;
                if (Entree(lignes[i], out k, out v) && string.Equals(k, cle, StringComparison.OrdinalIgnoreCase))
                {
                    vue = true;
                    if (lignes[i] != nouvelle) { lignes[i] = nouvelle; change = true; }
                }
            }
            if (vue) return change;
            string entete = "[" + section + "]";
            int debut = lignes.FindIndex(l => l.Trim() == entete);
            if (debut < 0)
            {
                lignes.Add("");
                lignes.Add(entete);
                lignes.Add(nouvelle);
                return true;
            }
            int finSection = lignes.FindIndex(debut + 1, l => l.Trim().StartsWith("[", StringComparison.Ordinal));
            if (finSection < 0) finSection = lignes.Count;
            int apres = debut;
            for (int i = finSection - 1; i > debut; i--)
            {
                string k, v;
                if (Entree(lignes[i], out k, out v)) { apres = i; break; }
            }
            lignes.Insert(apres + 1, nouvelle);
            return true;
        }

        public string Texte() { return marque + string.Join(fin, lignes) + fin; }

        // ---------- L'image ----------

        public ImageVodka Image() { return ImageVodka.Lue(Valeur("resolution"), Valeur("upscaler"), Valeur("upscaler_mode")); }

        // Les lignes de l'image choisie : la taille (que launch-banc.ps1 passe en LARP_RESOLUTION),
        // le DLSS et son mode. Le reste (génération d'images, textures...) ne bouge pas.
        public bool PoserImage(ImageVodka i)
        {
            bool a = Poser("resolution", i.Taille);
            bool b = Poser("upscaler", "dlss");
            bool c = Poser("upscaler_mode", i.Mode);
            return a || b || c;
        }

        // Écrit le fichier (par un fichier à côté puis un remplacement : jamais à moitié écrit). La
        // première écriture d'une session garde une copie « settings.ini.sauvegarde-date ».
        static readonly HashSet<string> sauves = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        public void Ecrire()
        {
            Directory.CreateDirectory(Path.GetDirectoryName(Chemin));
            if (File.Exists(Chemin) && sauves.Add(Chemin))
                File.Copy(Chemin, Chemin + ".sauvegarde-" + DateTime.Now.ToString("yyyyMMdd-HHmmss", CultureInfo.InvariantCulture)+"-"+Guid.NewGuid().ToString("N"), false);
            string tmp = Chemin + "."+Guid.NewGuid().ToString("N")+".partiel";
            File.WriteAllText(tmp, Texte(), new UTF8Encoding(false));
            if (File.Exists(Chemin)) GptUpdate.Swap(tmp, Chemin);
            else File.Move(tmp, Chemin);
            Existe = true;
        }
    }

    // Un réglage de settings.ini montré dans le launcher : sa phrase (ce qu'il fait, son effet sur
    // les FPS et la qualité) et la valeur conseillée pour ce PC. Les clés et leurs valeurs sont
    // celles de VODKA (crates\larp-game\src\settings.rs, SETTINGS, page Picture).
    sealed class ReglageVodka
    {
        public string Cle, Nom, Phrase;
        public string[][] Choix;                         // { valeur du fichier, nom montré }
        public string[] Baisses = new string[0];         // les valeurs qui baissent la qualité de l'image
        public Func<Diagnostic, string> Conseil;         // la valeur conseillée pour ce PC
        public Func<Diagnostic, string> Pourquoi;        // pourquoi, en quelques mots

        public string NomDe(string valeur)
        {
            if (valeur == null) return "absent du fichier (valeur du jeu)";
            if (valeur == "default") return "valeur du jeu";
            string[] c = Choix.FirstOrDefault(x => string.Equals(x[0], valeur, StringComparison.OrdinalIgnoreCase));
            return c != null ? c[1] : valeur;
        }

        static string Fabricant(Diagnostic d) { return d != null && d.Choisie != null ? d.Choisie.Fabricant : ""; }
        static double Go(Diagnostic d) { return d != null && d.Choisie != null ? d.Choisie.MemoireDediee / (1024.0 * 1024 * 1024) : 0; }

        public static readonly ReglageVodka[] Liste =
        {
            new ReglageVodka
            {
                Cle = "display_mode", Nom = "Fenêtre",
                Phrase = "Sans bordure : le jeu prend tout l'écran et Alt+Tab est immédiat. Fenêtré : une fenêtre qu'on déplace. Alt+Entrée passe de l'un à l'autre en jeu. Effet sur les FPS : aucun attendu (estimation).",
                Choix = new[] { new[] { "borderless", "Sans bordure" }, new[] { "windowed", "Fenêtré" } },
                Conseil = d => "borderless", Pourquoi = d => "le plein écran sans bordure de VODKA",
            },
            new ReglageVodka
            {
                Cle = "frame_rate", Nom = "Plafond d'images par seconde",
                Phrase = "Le moteur standard propose un plafond de 20 à 60 FPS. Le mode 120 Hz du laboratoire se règle dans Performances. La fréquence atteinte dépend de la scène et du matériel.",
                Choix = new[] { new[] { "60", "60" }, new[] { "40", "40" }, new[] { "30", "30" }, new[] { "20", "20" } },
                Baisses = new[] { "40", "30", "20" },
                Conseil = d => "60", Pourquoi = d => "le plus haut permis",
            },
            new ReglageVodka
            {
                Cle = "frame_generation", Nom = "Génération d'images",
                Phrase = "La génération ajoute des images entre deux rendus et active Reflex. La latence peut augmenter.",
                Choix = new[] { new[] { "off", "Coupée" }, new[] { "2x", "FSR ×2" } },
                Conseil = d => "off", Pourquoi = d => "conseillée seulement à partir de 60 FPS réels",
            },
            new ReglageVodka
            {
                Cle = "reflex", Nom = "NVIDIA Reflex",
                Phrase = "Le pilote fait partir chaque image le plus tard possible : ce que tu fais s'affiche plus tôt (moins de latence). Boost garde en plus la carte à sa fréquence la plus haute (plus de chaleur). Effet sur les FPS : aucun ou très faible (estimation). Cartes NVIDIA seulement.",
                Choix = new[] { new[] { "off", "Coupé" }, new[] { "on", "Activé" }, new[] { "boost", "Activé + boost" } },
                Conseil = d => Fabricant(d) == "nvidia" || Fabricant(d) == "" ? "on" : "off",
                Pourquoi = d => Fabricant(d) == "nvidia" || Fabricant(d) == "" ? "moins de latence, sans perte d'image" : "carte non NVIDIA",
            },
            new ReglageVodka
            {
                Cle = "texture_detail", Nom = "Détail des textures",
                Phrase = "Complet : les textures que le jeu demande. Un ou deux niveaux plus bas : des textures plus grossières à toutes les distances ; d'après VODKA, chaque niveau enlève environ les trois quarts de la mémoire des textures proches. Seulement pour une carte dont la mémoire déborde.",
                Choix = new[] { new[] { "full", "Complet" }, new[] { "1 level down", "Un niveau plus bas" }, new[] { "2 levels down", "Deux niveaux plus bas" } },
                Baisses = new[] { "1 level down", "2 levels down" },
                Conseil = d => Go(d) > 0 && Go(d) < 7.5 ? "1 level down" : "full",
                Pourquoi = d => Go(d) > 0 ? "carte de " + Go(d).ToString("0", Texte.Fr) + " Go" : "mémoire de la carte inconnue",
            },
            new ReglageVodka
            {
                Cle = "upscaler_sharpening", Nom = "Netteté",
                Phrase = "Renforce la netteté de l'image agrandie (de « off » à 1). Coût sur les FPS : très faible (estimation). À monter seulement si l'image te semble floue.",
                Choix = new[] { new[] { "off", "Coupée" }, new[] { "0.2", "0,2" }, new[] { "0.4", "0,4" }, new[] { "0.6", "0,6" }, new[] { "0.8", "0,8" }, new[] { "1", "1" } },
                Conseil = d => "off", Pourquoi = d => "l'image telle que le DLSS la rend, sans netteté en plus",
            },
            new ReglageVodka
            {
                Cle = "hdr", Nom = "HDR10",
                Phrase = "Image HDR (plus de lumière et de couleurs) : il faut que le HDR de Windows soit activé pour l'écran, sinon le jeu reste en SDR. Effet sur les FPS : très faible (estimation). Prend effet au prochain lancement.",
                Choix = new[] { new[] { "off", "Coupé" }, new[] { "on", "Activé" } },
                Conseil = d => "off", Pourquoi = d => "à activer seulement sur un écran HDR",
            },
        };
    }
}
