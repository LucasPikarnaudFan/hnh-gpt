// HNH Launcher : les touches sous VODKA (12 déc. 2026, tâche 16).
//
// Le fichier est le bindings.ini du paquet (VODKA\bindings.ini), celui que lit VODKA et qu'écrit son
// menu F10 (« Commandes ») : un seul fichier, synchronisé par construction. VODKA le relit toutes les
// 300 ms : une touche changée ici compte aussi pendant une partie. Les règles sont celles de VODKA
// 0.6.3 (crates\larp-hle\src\modules\gameinput\mnk.rs) :
//  - une ligne « Nom = touche, touche » ; # commence un commentaire ; [section] est ignorée ;
//  - une touche est lue par son CARACTÈRE dans la disposition active de Windows (son code VK), pas par
//    sa place : « W » est la touche qui écrit W (relevé journal\reperage-vodka-20261212\touches-vodka.md, T13) ;
//  - une valeur que VODKA ne comprend pas coupe tout le clavier et la souris : ce fichier n'écrit donc
//    que des noms de la liste de VODKA (fonction key) ; certaines actions n'ont qu'une touche ;
//  - une ligne changée remplace la première ligne de sa clé, les suivantes sont retirées, une clé
//    absente va à la fin (fonction upsert_ini_key) ; le reste du fichier reste tel quel.
// Les touches d'origine sont le texte de VODKA (DEFAULT_BINDINGS_INI), repris tel quel ; comme le
// lanceur de VODKA (bindings.rs, reset), « Touches d'origine » garde la ligne Enabled.
// (1.7.0) VODKA 0.7.1 a cinq lignes de plus dans ce texte (AutoPadLayout = 1, Horn = N, AircraftPitchForward = Shift,
// AircraftPitchBack = Ctrl, AircraftGear = G) et quatre actions de plus : le texte et la liste suivent la version de VODKA
// des paquets (Vodka.VersionDe). La 0.6.3 laisse de côté une clé qu'elle ne connaît pas (« ignoring unknown key ») : le
// fichier commun peut porter les lignes de la 0.7.1 sans gêner une 0.6.3.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;

namespace Hnh
{
    sealed class TouchesVodka
    {
        // Le texte d'origine de VODKA 0.6.3, à l'octet près (939 octets, fins de ligne LF) :
        // DEFAULT_BINDINGS_INI de crates\larp-hle\src\modules\gameinput\mnk.rs. VODKA, de skuza et
        // ses contributeurs, est sous GPL-3.0-or-later (fourche de larp) ; ses touches clavier et souris
        // viennent de Darner (TrustNo1 et ses contributeurs). Repris ici sous la même licence (règle 5).
        public const string TexteOrigine =
            "# Save to reload bindings while playing, or use F10 -> Controls.\n" +
            "# Restart to change Enabled, NativeAim, MenuMouse or prompt icons.\n" +
            "# Live hotkeys: F5 = on-foot mode, F6 = cursor lock, F8 = auto-center, [/] = AimSensitivity\n" +
            "Sensitivity = 0.135\n" +
            "NativeAim = 1\n" +
            "AimSensitivity = 0.0015\n" +
            "InvertY = 0\n" +
            "MenuMouse = 1\n" +
            "Prompts = auto\n" +
            "KeyboardDriving = 1\n" +
            "VehicleAutoCenter = auto\n" +
            "NativeActions = 1\n" +
            "WheelWeaponSwitch = 1\n" +
            "Headlights = H\n" +
            "QuickThrow = G\n" +
            "SwitchShoulder = X\n" +
            "Dive = Ctrl\n" +
            "VehicleAim = Mouse2\n" +
            "Handbrake = Space\n" +
            "AircraftYawLeft = Q\n" +
            "AircraftYawRight = E\n" +
            "Focus = CapsLock, Mouse4\n" +
            "RightStickMouse = Alt\n" +
            "MoveUp = W\n" +
            "MoveDown = S\n" +
            "MoveLeft = A\n" +
            "MoveRight = D\n" +
            "Sprint = none\n" +
            "SprintMode = tap\n" +
            "RT = Mouse1\n" +
            "LT = Mouse2\n" +
            "A = Shift, Enter\n" +
            "B = R, Backspace\n" +
            "X = Space, X\n" +
            "Y = F\n" +
            "LB = Tab\n" +
            "RB = Q, Mouse5\n" +
            "LS = Ctrl\n" +
            "RS = C, Mouse3\n" +
            "Menu = Esc\n" +
            "View = V\n" +
            "DpadUp = Up\n" +
            "DpadDown = Down\n" +
            "DpadLeft = Left\n" +
            "DpadRight = E, Right\n" +
            "LookUp = I\n" +
            "LookDown = K\n" +
            "LookLeft = J\n" +
            "LookRight = L\n";

        // (1.7.0) Le texte d'origine de VODKA 0.7.1, à l'octet près (fins de ligne LF) : DEFAULT_BINDINGS_INI du même
        // fichier mnk.rs, dans le code source de la 0.7.1 (même licence, mêmes auteurs).
        public const string TexteOrigine071 =
            "# Save to reload bindings while playing, or use F10 -> Controls.\n" +
            "# Restart to change Enabled, NativeAim, MenuMouse or prompt icons.\n" +
            "# Live hotkeys: F5 = on-foot mode, F6 = cursor lock, F8 = auto-center, [/] = AimSensitivity\n" +
            "Sensitivity = 0.135\n" +
            "NativeAim = 1\n" +
            "AimSensitivity = 0.0015\n" +
            "InvertY = 0\n" +
            "MenuMouse = 1\n" +
            "Prompts = auto\n" +
            "# Set to 0 when your on-foot bindings already match the game controller layout.\n" +
            "AutoPadLayout = 1\n" +
            "KeyboardDriving = 1\n" +
            "VehicleAutoCenter = auto\n" +
            "NativeActions = 1\n" +
            "WheelWeaponSwitch = 1\n" +
            "Headlights = H\n" +
            "QuickThrow = G\n" +
            "SwitchShoulder = X\n" +
            "Dive = Ctrl\n" +
            "VehicleAim = Mouse2\n" +
            "Horn = N\n" +
            "Handbrake = Space\n" +
            "AircraftYawLeft = Q\n" +
            "AircraftYawRight = E\n" +
            "AircraftPitchForward = Shift\n" +
            "AircraftPitchBack = Ctrl\n" +
            "AircraftGear = G\n" +
            "Focus = CapsLock, Mouse4\n" +
            "RightStickMouse = Alt\n" +
            "MoveUp = W\n" +
            "MoveDown = S\n" +
            "MoveLeft = A\n" +
            "MoveRight = D\n" +
            "Sprint = none\n" +
            "SprintMode = tap\n" +
            "RT = Mouse1\n" +
            "LT = Mouse2\n" +
            "A = Shift, Enter\n" +
            "B = R, Backspace\n" +
            "X = Space, X\n" +
            "Y = F\n" +
            "LB = Tab\n" +
            "RB = Q, Mouse5\n" +
            "LS = Ctrl\n" +
            "RS = C, Mouse3\n" +
            "Menu = Esc\n" +
            "View = V\n" +
            "DpadUp = Up\n" +
            "DpadDown = Down\n" +
            "DpadLeft = Left\n" +
            "DpadRight = E, Right\n" +
            "LookUp = I\n" +
            "LookDown = K\n" +
            "LookLeft = J\n" +
            "LookRight = L\n";

        // (1.7.0) Les touches d'origine de cette version de VODKA (« » ou plus ancienne que la 0.7 : celles de la 0.6.3).
        public static bool Version07(string versionVodka) { return !string.IsNullOrEmpty(versionVodka) && Appli.Comparer(versionVodka, "0.7.0") >= 0; }
        public static string TexteOrigineDe(string versionVodka) { return Version07(versionVodka) ? TexteOrigine071 : TexteOrigine; }

        public sealed class Action
        {
            public string Cle, Libelle, Role, Groupe;
            public string[] Alias = new string[0];
            public bool Unique;                                  // une seule touche (VODKA refuse une liste)
            public List<string> Jetons = new List<string>();     // ce que dit le fichier (ou l'origine)
            public List<string> Origine = new List<string>();
            public bool DuFichier;                               // le fichier a sa ligne
        }

        // Les actions, groupées comme dans le relevé des touches (T3 à T6) ; les noms et les alias sont
        // ceux de mnk.rs (CONTROLS, BUTTONS, AXES).
        // (1.7.1, pour les essais : aucune version écrite en dur dans ces textes.)
        internal static string[][] Catalogue { get { return Liste; } }

        static readonly string[][] Liste =
        {
            // { clé, libellé, rôle, groupe, unique (« 1 »), alias séparés par | }
            new[] { "MoveUp", "Avancer", "À pied : avancer. Au volant : accélérer.", "Se déplacer", "", "" },
            new[] { "MoveDown", "Reculer", "À pied : reculer. Au volant : freiner, marche arrière.", "Se déplacer", "", "" },
            new[] { "MoveLeft", "Aller à gauche", "À pied : pas de côté. Au volant : tourner.", "Se déplacer", "", "" },
            new[] { "MoveRight", "Aller à droite", "À pied : pas de côté. Au volant : tourner.", "Se déplacer", "", "" },
            new[] { "A", "Courir, valider", "Courir, nager plus vite ; valider dans les menus (bouton A).", "Se déplacer", "", "" },
            new[] { "Sprint", "Course automatique (en option)", "Une touche de course en plus (aucune d'origine : Maj fait courir).", "Se déplacer", "", "" },
            new[] { "X", "Sauter", "Sauter, escalader ; sauter d'un bateau (bouton X).", "Se déplacer", "", "" },
            new[] { "LS", "S'accroupir, klaxon", "À pied : s'accroupir. Au volant : klaxon (bouton LS).", "Se déplacer", "", "" },
            new[] { "Dive", "Plonger", "Sous l'eau, en nageant.", "Se déplacer", "1", "dive" },
            new[] { "RT", "Tirer", "Tirer ; gaz en avion (gâchette RT).", "Combat", "", "" },
            new[] { "LT", "Viser", "Viser ; ralentir en avion (gâchette LT).", "Combat", "", "" },
            new[] { "B", "Recharger, retour", "Recharger ; retour dans les menus (bouton B).", "Combat", "", "" },
            new[] { "LB", "Roue des armes", "Roue des armes, équipement (bouton LB).", "Combat", "", "" },
            new[] { "RB", "Se mettre à couvert", "À couvert ; tirer depuis une voiture (bouton RB).", "Combat", "", "" },
            new[] { "QuickThrow", "Lancer rapide, faire exploser", "En visant : lancer ; faire exploser les charges.", "Combat", "1", "quick_throw" },
            new[] { "SwitchShoulder", "Changer d'épaule", "En visant à pied.", "Combat", "1", "switch_shoulder" },
            new[] { "Y", "Monter, descendre d'un véhicule", "Entrer dans un véhicule, en sortir (bouton Y).", "Véhicules", "", "" },
            new[] { "Handbrake", "Frein à main", "En voiture (sur un bateau, Espace reste « sauter »).", "Véhicules", "1", "" },
            new[] { "Headlights", "Phares", "En voiture.", "Véhicules", "1", "headlights" },
            new[] { "VehicleAim", "Viser depuis un véhicule", "En voiture ou en bateau, sans freiner.", "Véhicules", "1", "vehicle_aim" },
            new[] { "AircraftYawLeft", "Palonnier gauche", "En avion.", "Véhicules", "1", "aircraft_yaw_left|YawLeft" },
            new[] { "AircraftYawRight", "Palonnier droit", "En avion.", "Véhicules", "1", "aircraft_yaw_right|YawRight" },
            // (1.7.0) Les actions de VODKA 0.7.1 (la 7e colonne : la première version de VODKA qui les connaît).
            new[] { "Horn", "Klaxon", "Au volant (Ctrl et Maj y servent à se pencher).", "Véhicules", "1", "", "0.7.0" },
            new[] { "AircraftPitchForward", "Piquer (nez vers le bas)", "En avion. Les deux directions liées : avancer et reculer servent aux gaz.", "Véhicules", "", "", "0.7.0" },
            new[] { "AircraftPitchBack", "Cabrer (nez vers le haut)", "En avion. Sans touche pour l'une des deux : avancer et reculer refont piquer et cabrer.", "Véhicules", "", "", "0.7.0" },
            new[] { "AircraftGear", "Train d'atterrissage", "En avion : sortir ou rentrer le train (passe avant le lancer rapide).", "Véhicules", "1", "aircraft_gear|LandingGear", "0.7.0" },
            new[] { "View", "Caméra, carte", "Changer de caméra ; la carte en avion (bouton Vue).", "Caméra et menus", "", "" },
            new[] { "RS", "Regarder derrière", "Regarder derrière soi (clic du stick droit).", "Caméra et menus", "", "" },
            new[] { "Focus", "Concentration", "Les deux sticks enfoncés à la fois.", "Caméra et menus", "", "" },
            new[] { "Menu", "Pause", "Le menu du jeu (bouton Menu).", "Caméra et menus", "", "" },
            new[] { "DpadUp", "Téléphone", "Croix haut.", "Caméra et menus", "", "" },
            new[] { "DpadDown", "Navigation rapide", "Croix bas.", "Caméra et menus", "", "" },
            new[] { "DpadLeft", "Menu du véhicule", "Croix gauche.", "Caméra et menus", "", "" },
            new[] { "DpadRight", "Interagir", "Croix droite : action du moment, menu du partenaire.", "Caméra et menus", "", "" },
            new[] { "RightStickMouse", "Souris = stick droit", "À maintenir : crochetage, démarrage sans clé, pêche.", "Mini-jeux", "1", "right_stick_mouse" },
            new[] { "LookUp", "Stick droit vers le haut", "Mini-jeux (crochetage, démarrage sans clé).", "Mini-jeux", "", "" },
            new[] { "LookDown", "Stick droit vers le bas", "Mini-jeux.", "Mini-jeux", "", "" },
            new[] { "LookLeft", "Stick droit vers la gauche", "Mini-jeux.", "Mini-jeux", "", "" },
            new[] { "LookRight", "Stick droit vers la droite", "Mini-jeux.", "Mini-jeux", "", "" },
        };

        public static readonly string[] Groupes = { "Se déplacer", "Combat", "Véhicules", "Caméra et menus", "Mini-jeux" };

        public readonly string Chemin;
        public readonly string VersionVodka;      // (1.7.0) celle des paquets qui lisent ce fichier (« » : la 0.6.3)
        public readonly string Origine;           // (1.7.0) le texte d'origine de cette version (TexteOrigineDe)
        public readonly List<Action> Actions = new List<Action>();
        readonly List<string> lignes = new List<string>();
        string fin = "\n";
        public bool Existe;
        public string Erreur = "";

        public TouchesVodka(string chemin) : this(chemin, "") { }

        public TouchesVodka(string chemin, string versionVodka)
        {
            Chemin = chemin;
            VersionVodka = versionVodka ?? "";
            Origine = TexteOrigineDe(VersionVodka);
            var origine = Lignes(Origine);
            foreach (string[] l in Liste)
            {
                if (l.Length > 6 && (VersionVodka.Length == 0 || Appli.Comparer(VersionVodka, l[6]) < 0)) continue;
                var a = new Action { Cle = l[0], Libelle = l[1], Role = l[2], Groupe = l[3], Unique = l[4] == "1", Alias = l[5].Length > 0 ? l[5].Split('|') : new string[0] };
                a.Origine = JetonsDe(Valeur(origine, a));
                Actions.Add(a);
            }
            string texte = Origine;
            Existe = File.Exists(chemin);
            if (Existe)
            {
                try { texte = File.ReadAllText(chemin, new UTF8Encoding(false)); }
                catch (Exception e) { Erreur = e.Message; }
            }
            // (Comme upsert_ini_key : la marque UTF-8 est ôtée ; CR LF si le fichier en a, sinon LF.)
            if (texte.StartsWith("\uFEFF", StringComparison.Ordinal)) texte = texte.Substring(1);
            fin = texte.Contains("\r\n") ? "\r\n" : "\n";
            lignes.AddRange(Lignes(texte));
            foreach (Action a in Actions)
            {
                string v = Valeur(lignes, a);
                a.DuFichier = v != null;
                // Une action que le fichier ne cite pas : VODKA lui laisse sa valeur à lui (rien pour un
                // bouton, sa touche d'origine pour une action à une touche, Verr. maj pour Focus).
                a.Jetons = v != null ? JetonsDe(v) : a.Unique ? new List<string>(a.Origine) : a.Cle == "Focus" ? new List<string> { "CapsLock" } : new List<string>();
            }
        }

        static List<string> Lignes(string texte)
        {
            string[] l = texte.Replace("\r\n", "\n").Split('\n');
            int n = l.Length;
            if (n > 0 && l[n - 1].Length == 0) n--;
            return l.Take(n).ToList();
        }

        static bool Vise(string gauche, Action a) { return Vise(gauche, a.Cle, a.Alias); }

        static bool Vise(string gauche, string cle, string[] alias)
        {
            string k = gauche.Trim();
            return string.Equals(k, cle, StringComparison.OrdinalIgnoreCase) || alias.Any(x => string.Equals(k, x, StringComparison.OrdinalIgnoreCase));
        }

        // Ce que le fichier dit d'une clé : les lignes d'un bouton s'ajoutent (parse_bindings, extend),
        // celle d'une action à une touche remplace la précédente. null : aucune ligne.
        static string Valeur(List<string> l, Action a) { return Valeur(l, a.Cle, a.Alias, !a.Unique); }

        static string Valeur(List<string> l, string cle, string[] alias, bool cumul)
        {
            string trouve = null;
            foreach (string brute in l)
            {
                string code = brute.Split('#')[0].Trim();
                int egal = code.IndexOf('=');
                if (code.Length == 0 || egal < 0 || !Vise(code.Substring(0, egal), cle, alias)) continue;
                string v = code.Substring(egal + 1).Trim();
                if (cumul && trouve != null && !EstVide(trouve)) trouve = EstVide(v) ? trouve : trouve + ", " + v;
                else trouve = v;
            }
            return trouve;
        }

        public string Reglage(string cle, params string[] alias) { return Valeur(lignes, cle, alias, false); }

        public static bool EstVide(string v)
        {
            string t = (v ?? "").Trim().ToLowerInvariant();
            return t == "" || t == "none" || t == "unbound" || t == "off";
        }

        static List<string> JetonsDe(string v)
        {
            if (EstVide(v)) return new List<string>();
            return v.Split(',').Select(j => j.Trim()).Where(j => j.Length > 0).ToList();
        }

        public Action De(string cle) { return Actions.First(a => string.Equals(a.Cle, cle, StringComparison.OrdinalIgnoreCase)); }

        // Comme upsert_ini_key : la première ligne de la clé est remplacée, les suivantes retirées, une
        // clé absente va à la fin.
        public void Poser(string cle, string[] alias, string valeur)
        {
            string nouvelle = cle + " = " + valeur;
            var sortie = new List<string>();
            bool remplace = false;
            foreach (string brute in lignes)
            {
                string code = brute.Split('#')[0].Trim();
                int egal = code.IndexOf('=');
                if (code.Length > 0 && egal >= 0 && Vise(code.Substring(0, egal), cle, alias))
                {
                    if (!remplace) { sortie.Add(nouvelle); remplace = true; }
                    continue;
                }
                sortie.Add(brute);
            }
            if (!remplace) sortie.Add(nouvelle);
            lignes.Clear();
            lignes.AddRange(sortie);
        }

        public void PoserAction(Action a)
        {
            if (a.Unique && a.Jetons.Count > 1) throw new InvalidOperationException("« " + a.Libelle + " » n'a qu'une touche");
            foreach (string j in a.Jetons) if (Code(j) < 0) throw new InvalidOperationException("« " + j + " » n'est pas un nom de touche de VODKA");
            Poser(a.Cle, a.Alias, a.Jetons.Count == 0 ? "none" : string.Join(", ", a.Jetons));
            a.DuFichier = true;
        }

        // Les touches d'origine de VODKA ; la ligne Enabled du fichier est gardée (comme bindings.rs, reset).
        public void RemettreOrigine()
        {
            string enabled = null;
            foreach (string brute in lignes)
            {
                string code = brute.Split('#')[0].Trim();
                int egal = code.IndexOf('=');
                if (code.Length > 0 && egal >= 0 && string.Equals(code.Substring(0, egal).Trim(), "Enabled", StringComparison.OrdinalIgnoreCase)) enabled = code.Substring(egal + 1).Trim();
            }
            lignes.Clear();
            lignes.AddRange(Lignes(Origine));
            if (enabled != null && Flag(enabled) == false) lignes.Insert(3, "Enabled = 0");
            fin = "\n";
            foreach (Action a in Actions) { a.Jetons = new List<string>(a.Origine); a.DuFichier = true; }
        }

        public static bool? Flag(string v)
        {
            switch ((v ?? "").Trim().ToLowerInvariant())
            {
                case "1": case "on": case "true": case "yes": return true;
                case "0": case "off": case "false": case "no": return false;
            }
            return null;
        }

        public string Texte() { return string.Join(fin, lignes) + fin; }

        public bool EstLOrigine() { return Texte() == Origine; }

        static readonly HashSet<string> sauves = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        // Comme save_atomic de VODKA (un fichier à côté, puis remplacement) ; la première écriture
        // d'une session garde une copie « bindings.ini.sauvegarde-date ».
        public void Ecrire()
        {
            Directory.CreateDirectory(Path.GetDirectoryName(Chemin));
            if (File.Exists(Chemin) && sauves.Add(Chemin))
                File.Copy(Chemin, Chemin + ".sauvegarde-" + DateTime.Now.ToString("yyyyMMdd-HHmmss", CultureInfo.InvariantCulture), false);
            string tmp = Chemin + ".partiel";
            File.WriteAllText(tmp, Texte(), new UTF8Encoding(false));
            if (File.Exists(Chemin)) GptUpdate.Swap(tmp, Chemin);
            else File.Move(tmp, Chemin);
            Existe = true;
        }

        // ---------- Les noms des touches (mnk.rs, key et vk_name) ----------

        // Le code VK qu'un mot du fichier désigne, comme key() de VODKA ; -1 : VODKA ne le comprend pas.
        public static int Code(string jeton)
        {
            string n = (jeton ?? "").Trim().ToUpperInvariant();
            if (n.Length == 1 && n[0] < 128 && char.IsLetterOrDigit(n[0])) return n[0];
            if (n.StartsWith("0X", StringComparison.Ordinal))
            {
                int v;
                return int.TryParse(n.Substring(2), NumberStyles.HexNumber, CultureInfo.InvariantCulture, out v) && v > 0 && v < 255 ? v : -1;
            }
            int c;
            return Noms.TryGetValue(n, out c) ? c : -1;
        }

        static readonly Dictionary<string, int> Noms = new Dictionary<string, int>(StringComparer.Ordinal)
        {
            { "MOUSE1", 1 }, { "LMB", 1 }, { "LEFTMOUSE", 1 }, { "MOUSE2", 2 }, { "RMB", 2 }, { "RIGHTMOUSE", 2 },
            { "MOUSE3", 4 }, { "MMB", 4 }, { "MOUSE4", 5 }, { "XBUTTON1", 5 }, { "MOUSE5", 6 }, { "XBUTTON2", 6 },
            { "WHEELUP", 0x0E }, { "WHEELDOWN", 0x0F }, { "BACKSPACE", 8 }, { "BACK", 8 }, { "TAB", 9 }, { "ENTER", 13 }, { "RETURN", 13 },
            { "SHIFT", 16 }, { "LSHIFT", 0xA0 }, { "LEFT_SHIFT", 0xA0 }, { "LEFTSHIFT", 0xA0 }, { "RSHIFT", 0xA1 }, { "RIGHT_SHIFT", 0xA1 }, { "RIGHTSHIFT", 0xA1 },
            { "CTRL", 17 }, { "CONTROL", 17 }, { "LCTRL", 0xA2 }, { "LCONTROL", 0xA2 }, { "LEFT_CTRL", 0xA2 }, { "LEFTCTRL", 0xA2 },
            { "RCTRL", 0xA3 }, { "RCONTROL", 0xA3 }, { "RIGHT_CTRL", 0xA3 }, { "RIGHTCTRL", 0xA3 },
            { "ALT", 18 }, { "MENU", 18 }, { "LALT", 0xA4 }, { "LMENU", 0xA4 }, { "LEFT_ALT", 0xA4 }, { "LEFTALT", 0xA4 },
            { "RALT", 0xA5 }, { "RMENU", 0xA5 }, { "RIGHT_ALT", 0xA5 }, { "RIGHTALT", 0xA5 },
            { "CAPSLOCK", 0x14 }, { "CAPS", 0x14 }, { "ESC", 27 }, { "ESCAPE", 27 }, { "SPACE", 32 }, { "SPACEBAR", 32 },
            { "PAGEUP", 0x21 }, { "PGUP", 0x21 }, { "PAGEDOWN", 0x22 }, { "PGDN", 0x22 }, { "END", 0x23 }, { "HOME", 0x24 },
            { "LEFT", 37 }, { "ARROW_LEFT", 37 }, { "UP", 38 }, { "ARROW_UP", 38 }, { "RIGHT", 39 }, { "ARROW_RIGHT", 39 }, { "DOWN", 40 }, { "ARROW_DOWN", 40 },
            { "INSERT", 0x2D }, { "INS", 0x2D }, { "DELETE", 0x2E }, { "DEL", 0x2E },
            { "NUM0", 0x60 }, { "NUMPAD0", 0x60 }, { "NUM1", 0x61 }, { "NUMPAD1", 0x61 }, { "NUM2", 0x62 }, { "NUMPAD2", 0x62 }, { "NUM3", 0x63 }, { "NUMPAD3", 0x63 },
            { "NUM4", 0x64 }, { "NUMPAD4", 0x64 }, { "NUM5", 0x65 }, { "NUMPAD5", 0x65 }, { "NUM6", 0x66 }, { "NUMPAD6", 0x66 }, { "NUM7", 0x67 }, { "NUMPAD7", 0x67 },
            { "NUM8", 0x68 }, { "NUMPAD8", 0x68 }, { "NUM9", 0x69 }, { "NUMPAD9", 0x69 },
            { "F1", 0x70 }, { "F2", 0x71 }, { "F3", 0x72 }, { "F4", 0x73 }, { "F5", 0x74 }, { "F6", 0x75 }, { "F7", 0x76 }, { "F8", 0x77 },
            { "F9", 0x78 }, { "F10", 0x79 }, { "F11", 0x7A }, { "F12", 0x7B },
            { "SEMICOLON", 0xBA }, { "EQUALS", 0xBB }, { "PLUS", 0xBB }, { "COMMA", 0xBC }, { "MINUS", 0xBD }, { "PERIOD", 0xBE }, { "DOT", 0xBE },
            { "SLASH", 0xBF }, { "GRAVE", 0xC0 }, { "TILDE", 0xC0 }, { "LBRACKET", 0xDB }, { "BACKSLASH", 0xDC }, { "RBRACKET", 0xDD }, { "QUOTE", 0xDE }, { "APOSTROPHE", 0xDE },
        };

        // Le mot que VODKA écrit pour un code VK (vk_name) : ce que le launcher met dans le fichier.
        public static string NomVodka(int vk)
        {
            if ((vk >= 'A' && vk <= 'Z') || (vk >= '0' && vk <= '9')) return ((char)vk).ToString();
            switch (vk)
            {
                case 1: return "Mouse1";
                case 2: return "Mouse2";
                case 4: return "Mouse3";
                case 5: return "Mouse4";
                case 6: return "Mouse5";
                case 0x0E: return "WheelUp";
                case 0x0F: return "WheelDown";
                case 8: return "Backspace";
                case 9: return "Tab";
                case 13: return "Enter";
                case 16: return "Shift";
                case 0xA0: return "LShift";
                case 0xA1: return "RShift";
                case 17: return "Ctrl";
                case 0xA2: return "LCtrl";
                case 0xA3: return "RCtrl";
                case 18: return "Alt";
                case 0xA4: return "LAlt";
                case 0xA5: return "RAlt";
                case 0x14: return "CapsLock";
                case 27: return "Esc";
                case 32: return "Space";
                case 0x21: return "PageUp";
                case 0x22: return "PageDown";
                case 0x23: return "End";
                case 0x24: return "Home";
                case 37: return "Left";
                case 38: return "Up";
                case 39: return "Right";
                case 40: return "Down";
                case 0x2D: return "Insert";
                case 0x2E: return "Delete";
                case 0xBA: return "Semicolon";
                case 0xBB: return "Equals";
                case 0xBC: return "Comma";
                case 0xBD: return "Minus";
                case 0xBE: return "Period";
                case 0xBF: return "Slash";
                case 0xC0: return "Grave";
                case 0xDB: return "LBracket";
                case 0xDC: return "Backslash";
                case 0xDD: return "RBracket";
                case 0xDE: return "Quote";
            }
            if (vk >= 0x60 && vk <= 0x69) return "Num" + (vk - 0x60);
            if (vk >= 0x70 && vk <= 0x7B) return "F" + (vk - 0x6F);
            return "0x" + vk.ToString("X2", CultureInfo.InvariantCulture);
        }

        // Les touches que VODKA garde pour lui (relevé T7) et celles de Windows : jamais posées ici.
        public static string Refus(int vk)
        {
            switch (vk)
            {
                case 0x74: return "en solo, F5 passe le clavier « à pied » au volant (touche de VODKA)";
                case 0x75: return "F6 libère la souris (touche de VODKA)";
                case 0x76: return "F7 donne la vue à la première personne (touche de VODKA)";
                case 0x77: return "F8 règle le recentrage de la caméra en voiture (touche de VODKA)";
                case 0x78: return "F9 affiche le compteur d'images (touche de VODKA)";
                case 0x79: return "F10 ouvre le menu de VODKA";
                case 0xDB: return "cette touche baisse la sensibilité de la souris en jeu (touche de VODKA)";
                case 0xDD: return "cette touche monte la sensibilité de la souris en jeu (touche de VODKA)";
                case 0x5B: case 0x5C: return "la touche Windows ne peut pas être prise";
                case 0x2C: return "Impr. écran ne peut pas être prise";
            }
            return null;
        }

        // Le mot du fichier pour une touche appuyée dans le launcher (code VK de Windows, dans la
        // disposition active, qui est celle que le jeu aura si l'utilisateur n'en change pas). null : refusée.
        public static string JetonDe(int vk, out string refus)
        {
            refus = Refus(vk);
            if (refus != null) return null;
            if (vk == 0xA0 || vk == 0xA1) vk = 16;       // Maj, Ctrl, Alt : les deux côtés, comme les touches d'origine
            else if (vk == 0xA2 || vk == 0xA3) vk = 17;
            else if (vk == 0xA4) vk = 18;
            if (vk < 8 && vk != 5 && vk != 6) { refus = "les clics gauche, droit et molette restent sur leurs actions ; ils reviennent avec « Touches d'origine »"; return null; }
            return NomVodka(vk);
        }
    }

    // La disposition du clavier dans Windows : lue, jamais supposée. VODKA lit les touches par leur
    // caractère dans la disposition active ; le launcher dit donc, pour chaque touche, ce que la
    // disposition active écrit, et ce que les autres dispositions installées écrivent à la même place
    // (ce que fait printed_letters de larp-amd, mnk.rs:477-490, jamais branché dans VODKA).
    static class ClavierWindows
    {
        [DllImport("user32.dll")] static extern IntPtr GetKeyboardLayout(uint fil);
        [DllImport("user32.dll")] static extern int GetKeyboardLayoutList(int nombre, [Out] IntPtr[] liste);
        [DllImport("user32.dll")] static extern uint MapVirtualKeyEx(uint code, uint sens, IntPtr disposition);

        const uint VkVersPlace = 0, PlaceVersVk = 1, VkVersCaractere = 2;

        public sealed class Disposition
        {
            public IntPtr Hkl;
            public string Code = "";     // « 0409040C » : disposition (US) et langue (français)
            public string Genre = "";    // AZERTY, QWERTY, QWERTZ ou « autre »
            public string Nom { get { return Genre == "autre" ? "disposition " + Code : Genre + (Code.Length > 0 ? " (" + Code + ")" : ""); } }
        }

        static Disposition Decrire(IntPtr h)
        {
            var d = new Disposition { Hkl = h, Code = ((long)h & 0xFFFFFFFFL).ToString("X8", CultureInfo.InvariantCulture), Genre = "autre" };
            try
            {
                // Les lettres que la disposition met aux places de Q, W et Y d'un clavier QWERTY.
                uint q = MapVirtualKeyEx(0x10, PlaceVersVk, h), w = MapVirtualKeyEx(0x11, PlaceVersVk, h), y = MapVirtualKeyEx(0x15, PlaceVersVk, h);
                if (q == 'A' && w == 'Z') d.Genre = "AZERTY";
                else if (q == 'Q' && w == 'W' && y == 'Z') d.Genre = "QWERTZ";
                else if (q == 'Q' && w == 'W') d.Genre = "QWERTY";
            }
            catch { }
            return d;
        }

        public static Disposition Active() { try { return Decrire(GetKeyboardLayout(0)); } catch { return new Disposition { Genre = "autre" }; } }

        public static List<Disposition> Installees()
        {
            var l = new List<Disposition>();
            try
            {
                int n = GetKeyboardLayoutList(0, null);
                if (n > 0)
                {
                    var t = new IntPtr[n];
                    n = GetKeyboardLayoutList(n, t);
                    for (int i = 0; i < n; i++) l.Add(Decrire(t[i]));
                }
            }
            catch { }
            return l;
        }

        // Le caractère qu'une disposition écrit pour un code VK (sans Maj) ; « » : aucun.
        static string Caractere(int vk, IntPtr h)
        {
            try
            {
                uint c = MapVirtualKeyEx((uint)vk, VkVersCaractere, h);
                c &= 0x7FFFFFFF;        // (le bit du haut : une touche morte, comme ^ en AZERTY)
                if (c >= 0x21 && c < 0xFFFF) return char.ToUpper((char)c, Texte.Fr).ToString();
            }
            catch { }
            return "";
        }

        public static string NomSouris(string jeton)
        {
            switch ((jeton ?? "").Trim().ToUpperInvariant())
            {
                case "MOUSE1": case "LMB": case "LEFTMOUSE": return "Clic gauche";
                case "MOUSE2": case "RMB": case "RIGHTMOUSE": return "Clic droit";
                case "MOUSE3": case "MMB": return "Clic molette";
                case "MOUSE4": case "XBUTTON1": return "Bouton de côté 1 (souris)";
                case "MOUSE5": case "XBUTTON2": return "Bouton de côté 2 (souris)";
                case "WHEELUP": return "Molette vers le haut";
                case "WHEELDOWN": return "Molette vers le bas";
            }
            return null;
        }

        // Le nom d'un mot du fichier, d'après la disposition active (et, pour une touche de caractère,
        // ce que les autres dispositions installées écrivent à la même place) :
        // « W » sous QWERTY avec AZERTY aussi installé : « W (Z sur un clavier AZERTY) ».
        public static string Nom(string jeton, Disposition active, List<Disposition> autres)
        {
            string s = NomSouris(jeton);
            if (s != null) return s;
            int vk = TouchesVodka.Code(jeton);
            if (vk < 0) return jeton + " (inconnue de VODKA)";
            string fixe = NomFixe(vk);
            if (fixe != null) return fixe;
            // (Un chiffre : la touche de la rangée des chiffres, à la même place en AZERTY et en QWERTY,
            // même si la disposition AZERTY y écrit « & » sans Maj.)
            if (vk >= '0' && vk <= '9') return ((char)vk).ToString();
            string ici = active != null ? Caractere(vk, active.Hkl) : "";
            string nom = ici.Length > 0 ? ici : "touche 0x" + vk.ToString("X2", CultureInfo.InvariantCulture);
            if (active == null || autres == null) return nom;
            uint place = 0;
            try { place = MapVirtualKeyEx((uint)vk, VkVersPlace, active.Hkl); } catch { }
            if (place == 0) return nom;
            var ailleurs = new List<string>();
            foreach (Disposition d in autres)
            {
                if (d.Hkl == active.Hkl || d.Genre == active.Genre) continue;
                uint vk2 = 0;
                try { vk2 = MapVirtualKeyEx(place, PlaceVersVk, d.Hkl); } catch { }
                string la = vk2 != 0 ? Caractere((int)vk2, d.Hkl) : "";
                if (la.Length > 0 && la != ici) ailleurs.Add(la + " sur un clavier " + (d.Genre == "autre" ? d.Code : d.Genre));
            }
            return ailleurs.Count == 0 ? nom : nom + " (" + string.Join(", ", ailleurs.Distinct()) + ")";
        }

        // Les touches sans caractère, nommées comme sur un clavier français.
        static string NomFixe(int vk)
        {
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
                case 0xA0: return "Maj gauche";
                case 0xA1: return "Maj droite";
                case 0xA2: return "Ctrl gauche";
                case 0xA3: return "Ctrl droite";
                case 0xA4: return "Alt gauche";
                case 0xA5: return "Alt Gr";
            }
            return null;
        }
    }
}
