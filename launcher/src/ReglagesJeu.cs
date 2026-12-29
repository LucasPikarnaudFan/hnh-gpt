// HNH Launcher : la page « Réglages du jeu » (5 déc. 2026). L'image et la fluidité (définition,
// DLSS, génération d'images, faible latence, limite d'images), la souris (contrôles,
// sensibilité) et les touches du clavier (outil\touches.ini) : tout ce qui se règle avant de
// lancer le jeu, sans ouvrir la fenêtre du lanceur d'origine. Les choix d'image et de souris
// passent par le pont (lanceur-app.ps1 -Operation appliquer -Cles ..., pont 3) ; les touches
// sont écrites directement dans touches.ini, que le lanceur passe à l'outil
// (VICTORY_MNK_BINDINGS).
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;

namespace Hnh
{
    // outil\touches.ini : une ligne par commande, « Nom = touche, touche ». Les noms et les
    // touches sont ceux que lit l'outil (victory-hle, modules\mnk.rs, fonctions key et parse) :
    //  - une lettre ou un chiffre : la touche de ce nom ; MAIS les lettres Q W E R Y I A S D F H
    //    J K L Z X C désignent une PLACE sur le clavier, celle de la lettre sur un clavier QWERTY
    //    (gameinput.rs, LETTER_POSITIONS) : « W » est la touche Z d'un clavier AZERTY ;
    //  - 0xNN : le code de touche de Windows (0xA0 : Maj gauche) ;
    //  - Mouse1 à Mouse5, Space, Enter, Esc, Tab, Backspace, Left, Up, Right, Down, Shift, Ctrl, Alt.
    // Une ligne que l'outil ne comprend pas coupe tout le clavier et la souris : ce fichier n'écrit
    // donc que des noms et des touches de cette liste. Les lignes qu'il ne connaît pas (la
    // sensibilité « Sensitivity = ... », une note) sont gardées telles quelles, à leur place.
    sealed class FichierTouches
    {
        public sealed class Commande
        {
            public string Nom, Libelle, Role;
            public bool Axe;
            public string Fixe = "";                 // le bouton de souris qui reste sur elle (Mouse1, Mouse2, Mouse3)
            public List<string> Jetons = new List<string>();
        }

        // Les commandes, dans l'ordre du fichier d'origine ; leur rôle est celui de la disposition
        // de GTA V (lanceur-fenetre.ps1, $Boutons), le plus probable dans le jeu.
        static readonly string[][] Liste =
        {
            new[] { "MoveUp", "Avancer", "Se déplacer vers l'avant", "axe", "" },
            new[] { "MoveDown", "Reculer", "Se déplacer vers l'arrière", "axe", "" },
            new[] { "MoveLeft", "Aller à gauche", "Se déplacer vers la gauche", "axe", "" },
            new[] { "MoveRight", "Aller à droite", "Se déplacer vers la droite", "axe", "" },
            new[] { "RT", "Tirer", "Tirer à pied (clic gauche) ; accélérer au volant", "axe", "Mouse1" },
            new[] { "LT", "Viser", "Viser à pied (clic droit) ; freiner au volant", "axe", "Mouse2" },
            new[] { "Y", "Véhicule, interagir", "Monter dans un véhicule, en descendre, le voler ; interagir", "", "" },
            new[] { "DpadRight", "Parler, action", "Parler, répondre, action du moment", "", "" },
            new[] { "A", "Courir, valider", "Courir ; valider dans les menus", "", "" },
            new[] { "X", "Sauter", "Sauter, escalader", "", "" },
            new[] { "B", "Recharger, retour", "Recharger, coup de poing ; retour dans les menus", "", "" },
            new[] { "RB", "Couverture, frein à main", "Se mettre à couvert ; frein à main au volant", "", "" },
            new[] { "LB", "Roue des armes, radio", "Roue des armes (maintenir) ; radio au volant", "", "" },
            new[] { "LS", "S'accroupir, klaxon", "S'accroupir, se faire discret ; klaxon", "", "" },
            new[] { "RS", "Regarder derrière", "Regarder derrière soi (clic molette)", "", "Mouse3" },
            new[] { "DpadUp", "Téléphone", "Sortir le téléphone", "", "" },
            new[] { "DpadDown", "Infos à l'écran", "Changer d'information à l'écran", "", "" },
            new[] { "DpadLeft", "Radio, phares", "Radio précédente, phares", "", "" },
            new[] { "View", "Caméra", "Changer de caméra", "", "" },
            new[] { "Menu", "Pause", "Pause, menu du jeu", "", "" },
        };

        // Les touches d'origine (celles du lanceur d'origine, disposition de GTA V).
        static readonly Dictionary<string, string[]> Origine = new Dictionary<string, string[]>(StringComparer.OrdinalIgnoreCase)
        {
            { "MoveUp", new[] { "W" } }, { "MoveDown", new[] { "S" } }, { "MoveLeft", new[] { "A" } }, { "MoveRight", new[] { "D" } },
            { "RT", new[] { "Mouse1" } }, { "LT", new[] { "Mouse2" } },
            { "Y", new[] { "F" } }, { "DpadRight", new[] { "E", "Right" } }, { "A", new[] { "0xA0", "Enter" } }, { "X", new[] { "Space" } },
            { "B", new[] { "R", "Backspace" } }, { "RB", new[] { "Q" } }, { "LB", new[] { "Tab" } }, { "LS", new[] { "0xA2" } },
            { "RS", new[] { "Mouse3", "C" } }, { "DpadUp", new[] { "Up" } }, { "DpadDown", new[] { "Down" } }, { "DpadLeft", new[] { "Left" } },
            { "View", new[] { "V" } }, { "Menu", new[] { "Esc" } },
        };

        // Les lettres qui désignent une place (QWERTY) et le code de cette place (scan code).
        public static readonly Dictionary<char, uint> Places = new Dictionary<char, uint>
        {
            { 'Q', 0x10 }, { 'W', 0x11 }, { 'E', 0x12 }, { 'R', 0x13 }, { 'Y', 0x15 }, { 'I', 0x17 },
            { 'A', 0x1E }, { 'S', 0x1F }, { 'D', 0x20 }, { 'F', 0x21 }, { 'H', 0x23 }, { 'J', 0x24 }, { 'K', 0x25 }, { 'L', 0x26 },
            { 'Z', 0x2C }, { 'X', 0x2D }, { 'C', 0x2E },
        };

        // Les touches que l'outil garde pour lui (menu F1, F2, panneau F3, F7 et F8, capture F9,
        // sensibilité [ et ], qui sont « ) » et « ^ » sur un clavier AZERTY) et celles de Windows.
        public static readonly Dictionary<int, string> Reservees = new Dictionary<int, string>
        {
            { 0x70, "F1 ouvre le menu de l'outil" }, { 0x71, "F2 est une touche de l'outil" }, { 0x72, "F3 affiche le panneau de l'outil" },
            { 0x76, "F7 est une touche de l'outil" }, { 0x77, "F8 est une touche de l'outil (caméra du véhicule)" }, { 0x78, "F9 lance ou arrête une capture" },
            { 0xDB, "cette touche baisse la sensibilité de la souris en jeu" }, { 0xDD, "cette touche monte la sensibilité de la souris en jeu" },
            { 0x5B, "la touche Windows ne peut pas être prise" }, { 0x5C, "la touche Windows ne peut pas être prise" }, { 0x2C, "Impr. écran ne peut pas être prise" },
        };

        public readonly string Chemin;
        public readonly List<Commande> Commandes = new List<Commande>();
        readonly List<object> lignes = new List<object>();     // string (gardée telle quelle) ou Commande
        public bool Existe;
        public string Erreur = "";

        public FichierTouches(string chemin)
        {
            Chemin = chemin;
            var parNom = new Dictionary<string, Commande>(StringComparer.OrdinalIgnoreCase);
            foreach (string[] l in Liste)
            {
                var c = new Commande { Nom = l[0], Libelle = l[1], Role = l[2], Axe = l[3] == "axe", Fixe = l[4] };
                Commandes.Add(c);
                parNom[c.Nom] = c;
            }
            Existe = File.Exists(chemin);
            if (Existe)
            {
                try
                {
                    foreach (string brute in File.ReadAllLines(chemin, Encoding.ASCII))
                    {
                        string ligne = brute.TrimEnd();
                        int egal = ligne.IndexOf('=');
                        Commande c;
                        if (egal > 0 && parNom.TryGetValue(ligne.Substring(0, egal).Trim(), out c) && !lignes.Contains(c))
                        {
                            c.Jetons = ligne.Substring(egal + 1).Split(',').Select(j => j.Trim()).Where(j => j.Length > 0).ToList();
                            lignes.Add(c);
                        }
                        else if (ligne.Length > 0) lignes.Add(ligne);
                    }
                }
                catch (Exception e) { Erreur = e.Message; }
            }
            // Une commande absente du fichier prend ses touches d'origine (comme l'outil, qui
            // garde sa table pour ce que le fichier ne dit pas) et sera écrite à la fin.
            foreach (Commande c in Commandes)
                if (!lignes.Contains(c)) { c.Jetons = Origine[c.Nom].ToList(); lignes.Add(c); }
        }

        public Commande De(string nom) { return Commandes.First(c => string.Equals(c.Nom, nom, StringComparison.OrdinalIgnoreCase)); }

        public void RemettreOrigine()
        {
            foreach (Commande c in Commandes) c.Jetons = Origine[c.Nom].ToList();
        }

        // Le texte du fichier : ASCII, fins de ligne Windows, sans BOM (comme l'écrit le lanceur d'origine).
        public string Texte()
        {
            var sb = new StringBuilder();
            foreach (object l in lignes)
            {
                var c = l as Commande;
                sb.Append(c == null ? (string)l : c.Nom + " = " + string.Join(", ", c.Jetons)).Append("\r\n");
            }
            return sb.ToString();
        }

        // Écrit le fichier (par un fichier à côté puis un remplacement : jamais à moitié écrit).
        // La première écriture d'une session garde une copie « touches.ini.sauvegarde-date ».
        static readonly HashSet<string> sauves = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        public void Ecrire()
        {
            byte[] octets = Encoding.ASCII.GetBytes(Texte());
            if (File.Exists(Chemin) && sauves.Add(Chemin))
                File.Copy(Chemin, Chemin + ".sauvegarde-" + DateTime.Now.ToString("yyyyMMdd-HHmmss", CultureInfo.InvariantCulture), false);
            string tmp = Chemin + ".partiel";
            File.WriteAllBytes(tmp, octets);
            if (File.Exists(Chemin)) GptUpdate.Swap(tmp, Chemin);
            else File.Move(tmp, Chemin);
            Existe = true;
        }

        // ---------- Les touches : ce que dit le fichier, ce qu'on voit sur le clavier ----------

        [DllImport("user32.dll")] static extern uint MapVirtualKeyEx(uint code, uint sens, IntPtr disposition);
        [DllImport("user32.dll")] static extern IntPtr GetKeyboardLayout(uint fil);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetKeyNameText(int lParam, StringBuilder nom, int taille);

        static IntPtr Disposition() { return GetKeyboardLayout(0); }

        // La disposition réglée dans Windows, d'après les lettres qu'elle met aux places de Q, W et Y
        // d'un clavier QWERTY (codes de position 0x10, 0x11, 0x15). Le 5 déc. 2026, ce PC : français
        // avec la disposition américaine (0409040C), donc « QWERTY ».
        public static string DispositionWindows()
        {
            try
            {
                IntPtr d = Disposition();
                uint q = MapVirtualKeyEx(0x10, 1, d), w = MapVirtualKeyEx(0x11, 1, d), y = MapVirtualKeyEx(0x15, 1, d);
                if (q == 'A' && w == 'Z') return "AZERTY";
                if (q == 'Q' && w == 'W' && y == 'Z') return "QWERTZ";
                if (q == 'Q' && w == 'W') return "QWERTY";
            }
            catch { }
            return "autre";
        }

        // Les deux touches de sensibilité de l'outil (codes 0xDB et 0xDD de Windows, lus par
        // lifecycle.rs) : leur place dépend de la disposition réglée dans Windows.
        public static string TouchesSensibilite(bool places)
        {
            switch (DispositionWindows())
            {
                case "AZERTY": return places ? "« ) » (à droite du 0) et « ^ » (à droite du P)" : "« ) » et « ^ »";
                case "QWERTY": return places ? "« [ » et « ] » (à droite du P)" : "« [ » et « ] »";
            }
            return "« " + NomDeCode(0xDB) + " » et « " + NomDeCode(0xDD) + " »";
        }

        // Le code de touche de Windows qu'un mot du fichier désigne (comme mnk.rs, key) ; -1 : aucun.
        public static int CodeDe(string jeton)
        {
            string t = (jeton ?? "").Trim();
            if (t.Length == 1 && char.IsLetterOrDigit(t[0]) && t[0] < 128) return char.ToUpperInvariant(t[0]);
            if (t.StartsWith("0x", StringComparison.OrdinalIgnoreCase))
            {
                int v;
                return int.TryParse(t.Substring(2), NumberStyles.HexNumber, CultureInfo.InvariantCulture, out v) && v > 0 && v < 256 ? v : -1;
            }
            switch (t.ToUpperInvariant())
            {
                case "MOUSE1": return 1;
                case "MOUSE2": return 2;
                case "MOUSE3": return 4;
                case "MOUSE4": return 5;
                case "MOUSE5": return 6;
                case "WHEELUP": return 0x0E;
                case "WHEELDOWN": return 0x0F;
                case "BACKSPACE": return 8;
                case "TAB": return 9;
                case "ENTER": return 13;
                case "SHIFT": return 16;
                case "CTRL": return 17;
                case "ALT": return 18;
                case "ESC": return 27;
                case "SPACE": return 32;
                case "LEFT": return 37;
                case "UP": return 38;
                case "RIGHT": return 39;
                case "DOWN": return 40;
            }
            return -1;
        }

        public static bool EstSouris(string jeton) { int v = CodeDe(jeton); return v >= 1 && v <= 6 && v != 3; }

        // Le nom à montrer pour un mot du fichier, d'après le clavier de ce PC (AZERTY : « W » du
        // fichier est la touche Z).
        public static string Nom(string jeton)
        {
            string t = (jeton ?? "").Trim();
            switch (t.ToUpperInvariant())
            {
                case "MOUSE1": return "Clic gauche";
                case "MOUSE2": return "Clic droit";
                case "MOUSE3": return "Clic molette";
                case "MOUSE4": return "Souris bouton 4";
                case "MOUSE5": return "Souris bouton 5";
                case "WHEELUP": return "Molette haut";
                case "WHEELDOWN": return "Molette bas";
            }
            int vk = CodeDe(t);
            if (vk < 0) return t;
            if (t.Length == 1 && Places.ContainsKey(char.ToUpperInvariant(t[0])))
            {
                try
                {
                    uint ici = MapVirtualKeyEx(Places[char.ToUpperInvariant(t[0])], 1, Disposition());
                    if (ici != 0) return NomDeCode((int)ici);
                }
                catch { }
            }
            return NomDeCode(vk);
        }

        public static string NomDeCode(int vk)
        {
            if ((vk >= 'A' && vk <= 'Z') || (vk >= '0' && vk <= '9')) return ((char)vk).ToString();
            if (vk >= 0x70 && vk <= 0x87) return "F" + (vk - 0x6F);
            if (vk >= 0x60 && vk <= 0x69) return "Pavé " + (vk - 0x60);
            switch (vk)
            {
                case 0x08: return "Retour arrière";
                case 0x09: return "Tab";
                case 0x0D: return "Entrée";
                case 0x10: return "Maj";
                case 0x11: return "Ctrl";
                case 0x12: return "Alt";
                case 0x14: return "Verr. maj";
                case 0x1B: return "Échap";
                case 0x20: return "Espace";
                case 0x21: return "Page préc.";
                case 0x22: return "Page suiv.";
                case 0x23: return "Fin";
                case 0x24: return "Début";
                case 0x25: return "←";
                case 0x26: return "↑";
                case 0x27: return "→";
                case 0x28: return "↓";
                case 0x2D: return "Inser";
                case 0x2E: return "Suppr";
                case 0x6A: return "Pavé *";
                case 0x6B: return "Pavé +";
                case 0x6D: return "Pavé -";
                case 0x6E: return "Pavé .";
                case 0x6F: return "Pavé /";
                case 0xA0: return "Maj gauche";
                case 0xA1: return "Maj droite";
                case 0xA2: return "Ctrl gauche";
                case 0xA3: return "Ctrl droite";
                case 0xA4: return "Alt";
                case 0xA5: return "Alt Gr";
            }
            try
            {
                uint sc = MapVirtualKeyEx((uint)vk, 0, Disposition());
                if (sc != 0)
                {
                    var sb = new StringBuilder(64);
                    if (GetKeyNameText((int)(sc << 16), sb, sb.Capacity) > 0) return sb.ToString().ToUpper(CultureInfo.CurrentCulture);
                }
            }
            catch { }
            return "touche 0x" + vk.ToString("X2", CultureInfo.InvariantCulture);
        }

        // Le mot du fichier pour une touche appuyée sur ce PC (code de Windows « vk ») ; null et
        // « refus » si elle ne peut pas être prise.
        public static string JetonDe(int vk, out string refus)
        {
            refus = null;
            string r;
            if (Reservees.TryGetValue(vk, out r)) { refus = r; return null; }
            if (vk < 8 || vk == 0x10 || vk == 0x11 || vk == 0x12) { refus = "cette touche ne peut pas être prise ; appuie sur la touche de gauche ou de droite"; return null; }
            uint sc = 0;
            try { sc = MapVirtualKeyEx((uint)vk, 0, Disposition()); } catch { }
            // Une touche d'une place de lettre : la lettre QWERTY de cette place.
            foreach (KeyValuePair<char, uint> p in Places) if (sc != 0 && p.Value == sc) return p.Key.ToString();
            if (vk >= 'A' && vk <= 'Z')
            {
                if (Places.ContainsKey((char)vk)) { refus = "cette lettre est à une place inhabituelle sur ce clavier : l'outil la chercherait ailleurs"; return null; }
                return ((char)vk).ToString();
            }
            if (vk >= '0' && vk <= '9') return ((char)vk).ToString();
            switch (vk)
            {
                case 0x08: return "Backspace";
                case 0x09: return "Tab";
                case 0x0D: return "Enter";
                case 0x1B: return "Esc";
                case 0x20: return "Space";
                case 0x25: return "Left";
                case 0x26: return "Up";
                case 0x27: return "Right";
                case 0x28: return "Down";
            }
            return "0x" + vk.ToString("X2", CultureInfo.InvariantCulture);
        }

        // Deux mots désignent-ils la même touche ? (« Space » et « 0x20 », « w » et « W »...)
        public static bool Meme(string a, string b)
        {
            int ca = CodeDe(a), cb = CodeDe(b);
            return ca > 0 && ca == cb;
        }

        // Met « jeton » sur la commande (à la place de ses touches, ou en plus) ; l'enlève des
        // autres commandes qui l'avaient. Rend ce qui a changé ailleurs, pour le dire.
        public List<string> Poser(Commande c, string jeton, bool enPlus)
        {
            var dits = new List<string>();
            foreach (Commande autre in Commandes)
            {
                if (autre == c) continue;
                int avant = autre.Jetons.Count;
                autre.Jetons.RemoveAll(j => Meme(j, jeton) && !string.Equals(j, autre.Fixe, StringComparison.OrdinalIgnoreCase));
                if (autre.Jetons.Count != avant)
                    dits.Add("« " + Nom(jeton) + " » était sur « " + Langue.F(autre.Libelle) + " » : retirée de là" + (autre.Jetons.Count == 0 ? " (« " + Langue.F(autre.Libelle) + " » n'a plus de touche)" : "") + ".");
            }
            if (!enPlus) c.Jetons.RemoveAll(j => !string.Equals(j, c.Fixe, StringComparison.OrdinalIgnoreCase));
            if (!c.Jetons.Any(j => Meme(j, jeton))) c.Jetons.Add(jeton);
            return dits;
        }

        public string Touches(Commande c)
        {
            return c.Jetons.Count == 0 ? "aucune touche" : string.Join("  ·  ", c.Jetons.Select(Nom));
        }
    }

    sealed partial class VuePrincipale
    {
        // La commande dont on attend la nouvelle touche (null : aucune) ; « captureEnPlus » : la
        // touche s'ajoute à celles qu'elle a.
        string captureCommande;
        bool captureEnPlus;
        string messageTouches = "", couleurTouches = "Doux";
        TextBox champSensibilite;

        static readonly double SensNormale = 0.0015;

        // ---------- La page ----------

        FrameworkElement PageReglagesJeu()
        {
            var p = Ui.Pile(Ui.Titre("Réglages du jeu"));
            if (!E.InstallationPresente)
            {
                p.Children.Add(Ui.Carte(Ui.Txt("HNH build n'est pas encore installé sur ce PC."), Ui.Bouton("Aller à « Installation et mises à jour »", () => Aller(1)).Marge(0, 10, 0, 8)));
                return p;
            }
            EtatPont pont = E.Pont;
            bool lu = pont != null && pont.Valide;
            bool pont3 = lu && pont.VersionPont >= 3;
            bool jeu = lu && pont.EnCours;
            bool actif = !E.Occupe && pont3 && !jeu;
            if (!lu) p.Children.Add(Ui.Carte(Ui.Puce("Alerte", "Les réglages du lanceur n'ont pas pu être lus" + (pont != null && pont.Erreur.Length > 0 ? " : " + pont.Erreur : "."))));
            else if (!pont3) p.Children.Add(Ui.Carte(Ui.Puce("Alerte", "Le lanceur installé est trop ancien pour changer l'image et la souris ici : fais « Mettre à jour » (page Installation et mises à jour), ou passe par « Réglages avancés et banc d'essai » (page Lancement). Les touches, elles, se changent ici.")));
            else if (jeu) p.Children.Add(Ui.Carte(Ui.Puce("Alerte", "Le jeu tourne : l'image et la souris se changent jeu fermé (ou en jeu, menu F1). Les touches peuvent être changées maintenant : elles comptent au prochain lancement.")));

            if (pont3) { p.Children.Add(CarteImage(pont, actif)); p.Children.Add(CarteSouris(pont, actif)); }
            p.Children.Add(CarteTouches(pont));
            if (pont3) p.Children.Add(CarteDiagnostics(pont, actif));
            return p;
        }

        // Les deux diagnostics qu'on coche après un problème, et qui coûtent pendant qu'on joue.
        FrameworkElement CarteDiagnostics(EtatPont pont, bool actif)
        {
            var carte = Ui.Carte(Ui.Section("Diagnostics"));
            var c = (StackPanel)carte.Child;
            var diag = new CheckBox { Content = Ui.Pile(Ui.Txt("Mode diagnostic de la carte graphique"), Ui.Txt("Après un plantage de la carte : le journal dira dans quelle liste de commandes elle s'est arrêtée, et le chasseur de saccades note les images lentes. " + CoutDiagCarte, 13.5, "Doux")), IsChecked = E.DiagCarte, IsEnabled = !E.Occupe && !(pont.Valide && pont.EnCours) };
            diag.Click += (s, e) => Agir(() => ChangerOption("DiagCarte", diag.IsChecked == true));
            var traceur = new CheckBox { Content = Ui.Pile(Ui.Txt("Traceur de mémoire"), Ui.Txt("Écrit à la fin de chaque partie un rapport de tout ce qui occupe la mémoire (journal\\memoire). " + CoutTraceur, 13.5, "Doux")), IsChecked = pont.TraceurMemoire, IsEnabled = actif };
            traceur.Click += (s, e) => Agir(() => ChangerReglages(Kv("TraceurMemoire", traceur.IsChecked == true)));
            c.Children.Add(diag);
            c.Children.Add(traceur);
            if (pont.TraceurMemoire) c.Children.Add(Ui.Puce("Alerte", "Le traceur de mémoire est coché : utile pour comprendre un problème de mémoire, à décocher pour jouer."));
            return carte;
        }

        // Ce que les diagnostics coûtent, mesuré au banc le 5 déc. 2026 (passages A1, A2, C et D
        // de journal\rapport-reanalyse-20261205.md : même version, mêmes réglages sinon).
        const string CoutDiagCarte = "Mesuré le 5 déc. 2026 : le relevé de la carte ne coûte rien de visible (32,2 FPS réels avec, 32,3 sans) ; le coût du chasseur de saccades n'est pas mesuré.";
        const string CoutTraceur = "Mesuré le 5 déc. 2026 : 3,2 % de FPS réels en moins et un 1 % low de 4,8 au lieu de 5,7.";

        // Une rangée de choix (boutons ronds du thème) ; « choisir » reçoit la valeur cliquée.
        FrameworkElement Choix(string titre, string groupe, string actuel, int colonnes, bool actif, Func<string, Task> choisir, params string[][] choix)
        {
            var grille = new UniformGrid { Columns = colonnes, Margin = new Thickness(0, 0, -10, 0) };
            foreach (string[] c in choix)
            {
                string v = c[0];
                UIElement contenu = c.Length > 2 && c[2].Length > 0
                    ? (UIElement)Ui.Pile(Ui.Txt(c[1], 14.5, "Texte", true), Ui.Txt(c[2], 13, v == actuel ? "Texte" : "Doux"))
                    : Ui.Txt(c[1], 14.5, "Texte", true);
                var r = new RadioButton { Style = Ui.S("Choix"), GroupName = groupe, IsChecked = v == actuel, IsEnabled = actif, Content = contenu };
                System.Windows.Automation.AutomationProperties.SetName(r, Langue.Voir(c[1]));
                System.Windows.Automation.AutomationProperties.SetHelpText(r, Langue.Voir(titre) + (c.Length > 2 && c[2].Length > 0 ? ". " + Langue.Voir(c[2]) : ""));
                r.Click += (s, e) => { if (v != actuel) Agir(() => choisir(v)); };
                grille.Children.Add(r);
            }
            return Ui.Pile(Ui.Txt(titre, 15.5, "Texte", true).Marge(0, 8, 0, 6), grille);
        }

        static KeyValuePair<string, object> Kv(string cle, object valeur) { return new KeyValuePair<string, object>(cle, valeur); }

        static string NomDlss(string d)
        {
            switch (d)
            {
                case "dlaa": return "DLAA";
                case "quality": return "Qualité";
                case "balanced": return "Équilibré";
                case "performance": return "Performance";
                case "ultraperformance": return "Ultra performance";
                case "off": return "Sans DLSS";
                default: return "Auto";
            }
        }

        static string NomImage(string i) { return i == "1080" ? "1080p" : i == "4k" ? "4K" : "2K (1440p)"; }

        // La taille de l'image que le jeu calcule avant le DLSS, pour une définition et un mode.
        static string Scene(string image, string dlss)
        {
            int l = image == "1080" ? 1920 : image == "4k" ? 3840 : 2560, h = image == "1080" ? 1080 : image == "4k" ? 2160 : 1440;
            double f = dlss == "quality" ? 2.0 / 3 : dlss == "balanced" ? 0.58 : dlss == "performance" ? 0.5 : dlss == "ultraperformance" ? 1.0 / 3 : 1.0;
            return Math.Round(l * f).ToString(CultureInfo.InvariantCulture) + "×" + Math.Round(h * f).ToString(CultureInfo.InvariantCulture);
        }

        static string Conseille(string image) { return image == "1080" ? "dlaa" : image == "4k" ? "performance" : "quality"; }

        FrameworkElement CarteImage(EtatPont pont, bool actif)
        {
            string image = pont.Image, dlss = pont.Dlss;
            string effectif = pont.DlssEffectif.Length > 0 ? pont.DlssEffectif : dlss == "auto" ? Conseille(image) : dlss;
            var carte = Ui.Carte(Ui.Section("Image et fluidité"));
            var c = (StackPanel)carte.Child;
            c.Children.Add(Ui.Puce("Accent", "En service : " + NomImage(image) + ", DLSS " + NomDlss(dlss) + (dlss == "auto" ? " (ici : " + NomDlss(effectif) + ")" : "")
                + ", génération d'images " + (pont.FrameGen >= 2 ? "×" + pont.FrameGen : "coupée") + ", Reflex " + (pont.Reflex == "boost" ? "activé + boost" : pont.Reflex == "on" ? "activé" : "coupé")
                + ", limite " + (pont.Fps >= 1000 ? "aucune" : pont.Fps + " images/s") + "."));
            if (pont.DernieresIps > 0)
                c.Children.Add(Ui.Puce(pont.DernieresIps >= 60 ? "Bon" : "Alerte", "Dernière mesure sur ce PC : " + pont.DernieresIps.ToString("0.0", Texte.Fr) + " FPS réels (images vraiment calculées par le jeu)."));

            c.Children.Add(Choix("Définition", "image", image, 3, actif, v => ChangerReglages(Kv("Image", v)),
                new[] { "1080", "1080p", "1920×1080" }, new[] { "1440", "2K", "2560×1440" }, new[] { "4k", "4K", "3840×2160" }));

            string cons = Conseille(image);
            Func<string, string, string[]> d = (v, n) => new[] { v, n + (v == cons ? " (conseillé)" : ""), v == "off" ? "image calculée en " + Scene(image, "dlaa") + ", sans DLSS" : "image calculée en " + Scene(image, v) };
            c.Children.Add(Choix("DLSS (NVIDIA)", "dlss", dlss, 4, actif && !pont.SansDlss, v => ChangerReglages(Kv("Dlss", v)),
                new[] { "auto", "Auto", "selon la définition : " + NomDlss(cons) }, d("dlaa", "DLAA"), d("quality", "Qualité"), d("balanced", "Équilibré"),
                d("performance", "Performance"), d("ultraperformance", "Ultra performance"), d("off", "Sans DLSS")));
            if (pont.SansDlss) c.Children.Add(Ui.Puce("Alerte", "Le DLSS n'est pas disponible sur ce PC (carte ou fichiers absents)."));
            c.Children.Add(Ui.Note("DLAA : le DLSS lisse l'image à pleine définition (la plus belle, la plus lente). Qualité, Équilibré, Performance : le jeu calcule une image plus petite que le DLSS agrandit (plus fluide, un peu moins net)."));

            c.Children.Add(Choix("Génération d'images (DLSS Frame Generation)", "framegen", pont.FrameGen.ToString(CultureInfo.InvariantCulture), 4, actif && !pont.SansDlss, v => ChangerReglages(Kv("FrameGen", (long)int.Parse(v, CultureInfo.InvariantCulture))),
                new[] { "0", "Coupée", "par défaut" }, new[] { "2", "×2", "1 image inventée sur 2" }, new[] { "3", "×3", "carte RTX 50" }, new[] { "4", "×4", "carte RTX 50" }));
            c.Children.Add(Ui.Note("Elle invente des images entre celles du jeu : les FPS affichés montent, pas les FPS réels, et la réaction aux commandes suit les FPS réels. NVIDIA la conseille à partir de 60 FPS réels. Le compteur montre toujours les deux."));
            if (pont.FrameGen >= 2 && pont.DernieresIps > 0 && pont.DernieresIps < 60)
                c.Children.Add(Ui.Puce("Alerte", "Avec " + pont.DernieresIps.ToString("0", Texte.Fr) + " FPS réels, la génération d'images rendra le jeu moins réactif (plus de latence)."));

            c.Children.Add(Choix("Faible latence (NVIDIA Reflex)", "reflex", pont.Reflex, 3, actif, v => ChangerReglages(Kv("Reflex", v)),
                new[] { "off", "Coupé", "" }, new[] { "on", "Activé", "moins de latence" }, new[] { "boost", "Activé + boost", "carte gardée à fond" }));
            if (pont.FrameGen >= 2) c.Children.Add(Ui.Note("Avec la génération d'images, Reflex est toujours actif."));

            c.Children.Add(Choix("Limite d'images par seconde", "fps", pont.Fps.ToString(CultureInfo.InvariantCulture), 5, actif, v => ChangerReglages(Kv("Fps", (long)int.Parse(v, CultureInfo.InvariantCulture))),
                new[] { "1000", "Aucune", "" }, new[] { "120", "120", "" }, new[] { "80", "80", "" }, new[] { "60", "60", "" }, new[] { "30", "30", "" }));
            if (pont.Hertz > 0) c.Children.Add(Ui.Note("Ton écran : " + pont.Hertz + " Hz."));

            c.Children.Add(Choix("Modèle du DLSS (avancé)", "modele", pont.Modele, 6, actif && !pont.SansDlss, v => ChangerReglages(Kv("Modele", v)),
                new[] { "default", "Normal", "" }, new[] { "auto", "Auto", "" }, new[] { "k", "K", "" }, new[] { "l", "L", "" }, new[] { "m", "M", "" }, new[] { "j", "J", "" }));
            c.Children.Add(Ui.Note("Le préréglage graphique (Series X et les autres) se choisit sur la page Lancement. Ces choix sont écrits dans les réglages du lanceur et dans ceux du menu F1 du jeu : les deux disent la même chose."));
            return carte;
        }

        static string Multiple(string sens)
        {
            double v;
            if (string.IsNullOrEmpty(sens) || !double.TryParse(sens, NumberStyles.Float, CultureInfo.InvariantCulture, out v)) v = SensNormale;
            return "×" + (v / SensNormale).ToString("0.##", Texte.Fr);
        }

        FrameworkElement CarteSouris(EtatPont pont, bool actif)
        {
            var carte = Ui.Carte(Ui.Section("Souris"));
            var c = (StackPanel)carte.Child;
            c.Children.Add(Choix("Contrôles", "controles", pont.Controles, 2, actif, v => ChangerReglages(Kv("Controles", v)),
                new[] { "souris", "Clavier et souris", "touches ci-dessous" }, new[] { "manette", "Manette", "clavier et souris coupés" }));
            string sens = pont.Sensibilite ?? "";
            var valeurs = new[] { "0.0005", "0.0008", "0.0011", "", "0.002", "0.0027", "0.0036", "0.005" };
            var choix = valeurs.Select(v => new[] { v, Multiple(v), v.Length == 0 ? "normale" : "" }).ToArray();
            bool autre = !valeurs.Contains(sens);
            c.Children.Add(Choix("Sensibilité de la souris" + (autre ? " (en service : " + Multiple(sens) + ")" : ""), "sensibilite", sens, 4, actif && pont.Controles == "souris", v => ChangerReglages(Kv("Sensibilite", v)), choix));
            double valeur;
            if (string.IsNullOrEmpty(sens) || !double.TryParse(sens, NumberStyles.Float, CultureInfo.InvariantCulture, out valeur)) valeur = SensNormale;
            champSensibilite = new TextBox { Text = valeur.ToString("0.#######", CultureInfo.InvariantCulture), IsEnabled = actif && pont.Controles == "souris", Width = 140 };
            TextBox champ = champSensibilite;
            Button appliquer = Ui.Bouton("Appliquer cette valeur", () => Agir(() => SensibiliteSaisie(champ.Text)), null, actif && pont.Controles == "souris");
            c.Children.Add(Ui.Rangee(Ui.Txt("Valeur exacte (normale 0.0015, de 0.00005 à 0.05) :", 14, "Doux").Marge(0, 6, 10, 8), champ.Marge(0, 0, 10, 8), appliquer.Marge(0, 0, 0, 8)));
            c.Children.Add(Ui.Note("En jeu, les touches " + FichierTouches.TouchesSensibilite(true) + " baissent et montent la sensibilité sans revenir ici."));
            return carte;
        }

        Task SensibiliteSaisie(string texte)
        {
            double v;
            string t = (texte ?? "").Trim().Replace(',', '.');
            if (!double.TryParse(t, NumberStyles.Float, CultureInfo.InvariantCulture, out v) || v < 0.00005 || v > 0.05)
            {
                Dire("« " + texte + " » n'est pas une sensibilité permise : un nombre de 0.00005 à 0.05 (normale : 0.0015).", "Alerte");
                return Task.FromResult(0);
            }
            string s = Math.Abs(v - SensNormale) < 0.00000005 ? "" : v.ToString("0.#######", CultureInfo.InvariantCulture);
            return ChangerReglages(Kv("Sensibilite", s));
        }

        string CheminTouches(EtatPont pont)
        {
            return pont != null && pont.Valide && pont.Touches.Length > 0 ? pont.Touches : Path.Combine(E.Racine, "outil", "touches.ini");
        }

        FrameworkElement CarteTouches(EtatPont pont)
        {
            var carte = Ui.Carte(Ui.Section("Touches du clavier"));
            var c = (StackPanel)carte.Child;
            var f = new FichierTouches(CheminTouches(pont));
            if (f.Erreur.Length > 0) { c.Children.Add(Ui.Puce("Mauvais", "touches.ini n'a pas pu être lu : " + f.Erreur)); return carte; }
            if (pont != null && pont.Valide && pont.Controles == "manette") c.Children.Add(Ui.Puce("Alerte", "Les contrôles sont sur « Manette » : ces touches ne comptent qu'en « Clavier et souris »."));
            c.Children.Add(Ui.Note("Clique « Changer », puis appuie sur la touche voulue (ou un bouton de côté de la souris). Échap annule. Une touche déjà prise ailleurs y est retirée. Les noms sont ceux de la disposition de clavier réglée dans Windows (ici : " + FichierTouches.DispositionWindows() + ") : c'est la place de la touche qui compte, pas la lettre imprimée dessus."));
            if (messageTouches.Length > 0) c.Children.Add(Ui.Puce(couleurTouches, messageTouches));
            foreach (FichierTouches.Commande cmd in f.Commandes)
            {
                FichierTouches.Commande ici = cmd;
                bool attend = captureCommande == cmd.Nom;
                var ligne = new Grid { Margin = new Thickness(0, 0, 0, 6) };
                ligne.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(250) });
                ligne.ColumnDefinitions.Add(new ColumnDefinition());
                ligne.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
                var nom = Ui.Pile(Ui.Txt(cmd.Libelle, 14.5, "Texte", true), Ui.Txt(cmd.Role, 13, "Doux"));
                nom.Margin = new Thickness(0, 0, 12, 0);
                ligne.Children.Add(nom);
                TextBlock touches = Ui.Txt(attend ? (captureEnPlus ? "Appuie sur la touche à ajouter…  (Échap : annuler)" : "Appuie sur la nouvelle touche…  (Échap : annuler)") : f.Touches(cmd), 14.5, attend ? "Accent" : cmd.Jetons.Count == 0 ? "Alerte" : "Texte", attend);
                touches.VerticalAlignment = VerticalAlignment.Center;
                touches.TextWrapping = TextWrapping.Wrap;
                Grid.SetColumn(touches, 1);
                ligne.Children.Add(touches);
                int libres = cmd.Jetons.Count(j => !string.Equals(j, cmd.Fixe, StringComparison.OrdinalIgnoreCase));
                var boutons = attend
                    ? Ui.Rangee(Ui.Bouton("Annuler", () => { captureCommande = null; Rafraichir(); }))
                    : Ui.Rangee(Ui.Bouton("Changer", () => { captureCommande = ici.Nom; captureEnPlus = false; messageTouches = ""; Rafraichir(); }, null, !E.Occupe),
                                Ui.Bouton("+ Ajouter", () => { captureCommande = ici.Nom; captureEnPlus = true; messageTouches = ""; Rafraichir(); }, null, !E.Occupe && libres < 2).Marge(8, 0, 0, 0));
                Pour(boutons, Langue.Voir(cmd.Libelle));
                boutons.VerticalAlignment = VerticalAlignment.Center;
                Grid.SetColumn(boutons, 2);
                ligne.Children.Add(boutons);
                c.Children.Add(ligne);
            }
            c.Children.Add(Ui.Rangee(Ui.Bouton("Touches d'origine…", () => Agir(() => TouchesOrigine()), null, !E.Occupe)).Marge(0, 8, 0, 4));
            c.Children.Add(Ui.Note("Le clic gauche reste sur « Tirer », le clic droit sur « Viser », le clic molette sur « Regarder derrière ». Les touches F1, F2, F3, F7, F8, F9, " + FichierTouches.TouchesSensibilite(false) + " sont gardées par l'outil. Fichier : " + f.Chemin));
            return carte;
        }

        async Task TouchesOrigine()
        {
            if (!await Demander("Remettre les touches d'origine ?", "Toutes les touches reprennent celles d'origine (disposition de GTA V : ZQSD pour se déplacer sur un clavier AZERTY, F pour les véhicules, Espace pour sauter...). Une copie de tes touches actuelles est gardée à côté du fichier.", "Remettre les touches d'origine")) return;
            try
            {
                var f = new FichierTouches(CheminTouches(E.Pont));
                f.RemettreOrigine();
                f.Ecrire();
                messageTouches = "Touches d'origine remises."; couleurTouches = "Bon";
            }
            catch (Exception e) { Journal.Erreur("Touches d'origine", e); messageTouches = "Les touches n'ont pas pu être écrites : " + e.Message; couleurTouches = "Mauvais"; }
            Rafraichir();
        }

        // Une touche appuyée pendant qu'une commande attend la sienne.
        void CaptureClavier(KeyEventArgs e)
        {
            if (captureCommande == null || QuestionOuverte) return;
            if (Page != 5 && Page != PageCommandesNo) { captureCommande = null; return; }
            e.Handled = true;
            Key k = e.Key == Key.System ? e.SystemKey : e.Key == Key.ImeProcessed ? e.ImeProcessedKey : e.Key;
            if (k == Key.Escape) { captureCommande = null; Rafraichir(); return; }
            if (k == Key.None || k == Key.DeadCharProcessed) return;
            PoserTouche(KeyInterop.VirtualKeyFromKey(k), null);
        }

        // Un bouton de côté de la souris (les trois autres restent à leur place ; un clic sur
        // « Annuler » ou ailleurs dans la fenêtre fait ce qu'il fait d'habitude).
        void CaptureSouris(MouseButtonEventArgs e)
        {
            if (captureCommande == null || QuestionOuverte) return;
            if (Page != 5 && Page != PageCommandesNo) { captureCommande = null; return; }
            if (e.ChangedButton != MouseButton.XButton1 && e.ChangedButton != MouseButton.XButton2) return;
            e.Handled = true;
            PoserTouche(0, e.ChangedButton == MouseButton.XButton1 ? "Mouse4" : "Mouse5");
        }

        void PoserTouche(int vk, string jeton)
        {
            // (Sous VODKA, les touches vont dans son bindings.ini : PagesVodka.cs.)
            if (ModeVodka) { PoserToucheVodka(vk, jeton); return; }
            string nomCommande = captureCommande;
            bool enPlus = captureEnPlus;
            try
            {
                var f = new FichierTouches(CheminTouches(E.Pont));
                FichierTouches.Commande cmd = f.De(nomCommande);
                string refus = null;
                if (jeton == null) jeton = FichierTouches.JetonDe(vk, out refus);
                else if (cmd.Axe) refus = "les boutons de côté de la souris ne vont que sur les commandes à bouton (pas sur « Avancer », « Tirer », « Viser »...)";
                if (jeton == null || refus != null)
                {
                    messageTouches = "« " + (jeton != null ? FichierTouches.Nom(jeton) : FichierTouches.NomDeCode(vk)) + " » ne peut pas être prise : " + refus + ". Appuie sur une autre touche, ou Échap.";
                    couleurTouches = "Alerte";
                    Rafraichir();
                    return;
                }
                List<string> dits = f.Poser(cmd, jeton, enPlus);
                f.Ecrire();
                captureCommande = null;
                messageTouches = "« " + Langue.F(cmd.Libelle) + " » : " + f.Touches(cmd) + "." + (dits.Count > 0 ? " " + string.Join(" ", dits) : "")
                    + ((jeton == "J" || jeton == "L") ? " (Le banc d'essai ne tournera plus la caméra tout seul : il se sert de J et L.)" : "")
                    + (E.Pont != null && E.Pont.Valide && E.Pont.EnCours ? " Compte au prochain lancement du jeu." : "");
                couleurTouches = dits.Any(t => t.Contains(Langue.F("n'a plus de touche"))) ? "Alerte" : "Bon";
                Journal.Info("Touche : " + cmd.Nom + " = " + string.Join(", ", cmd.Jetons));
            }
            catch (Exception e)
            {
                Journal.Erreur("Touche non enregistrée (" + nomCommande + ")", e);
                captureCommande = null;
                messageTouches = "La touche n'a pas pu être enregistrée : " + e.Message;
                couleurTouches = "Mauvais";
            }
            Rafraichir();
        }
    }
}
