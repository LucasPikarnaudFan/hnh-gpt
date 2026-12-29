// HNH Launcher : le dernier plantage. Lecture des journaux du jeu, de crashes.log et du
// dernier fichier de vidage (minidump), et explication en mots simples.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;

namespace Hnh
{
    sealed class ModuleVidage
    {
        public string Nom = "";
        public ulong Base;
        public uint Taille;
        public string Version = "";
        public string NomCourt { get { int i = Nom.LastIndexOfAny(new[] { '\\', '/' }); return i >= 0 ? Nom.Substring(i + 1) : Nom; } }
    }

    // Ce qu'on lit d'un minidump de Windows (format MDMP) : l'en-tête, l'exception, la liste des modules.
    sealed class Vidage
    {
        public string Fichier = "";
        public long TailleFichier;
        public bool Valide;
        public string Erreur;
        public DateTime Quand;
        public int Flux;
        public bool AUneException;
        public uint Code;
        public uint Drapeaux;
        public ulong Adresse;
        public uint Fil;
        public readonly List<ulong> Parametres = new List<ulong>();
        public readonly List<ModuleVidage> Modules = new List<ModuleVidage>();
        public ModuleVidage ModuleFautif;
        public ulong Decalage;
        public int Fils;
        public uint SystemeMajeur, SystemeMineur, SystemeBuild;
        public int Processeurs;
        public uint Processus;

        public string Programme { get { return Modules.Count > 0 ? Modules[0].NomCourt : ""; } }

        public static Vidage Lire(string fichier)
        {
            var v = new Vidage { Fichier = fichier };
            try
            {
                using (var f = new FileStream(fichier, FileMode.Open, FileAccess.Read, FileShare.ReadWrite))
                using (var b = new BinaryReader(f))
                {
                    v.TailleFichier = f.Length;
                    if (f.Length < 32) { v.Erreur = "fichier trop court"; return v; }
                    if (b.ReadUInt32() != 0x504D444D) { v.Erreur = "ce n'est pas un fichier de vidage de Windows (signature MDMP absente)"; return v; }
                    b.ReadUInt32();
                    uint nombre = b.ReadUInt32();
                    uint repertoire = b.ReadUInt32();
                    b.ReadUInt32();
                    uint date = b.ReadUInt32();
                    v.Quand = new DateTime(1970, 1, 1, 0, 0, 0, DateTimeKind.Utc).AddSeconds(date).ToLocalTime();
                    v.Flux = (int)nombre;
                    if (nombre > 4096 || repertoire + (long)nombre * 12 > f.Length) { v.Erreur = "répertoire des flux hors du fichier"; return v; }
                    var flux = new List<uint[]>();
                    f.Seek(repertoire, SeekOrigin.Begin);
                    for (int i = 0; i < nombre; i++) flux.Add(new[] { b.ReadUInt32(), b.ReadUInt32(), b.ReadUInt32() });
                    foreach (uint[] s in flux)
                    {
                        if (s[2] == 0 || s[2] + (long)s[1] > f.Length) continue;
                        f.Seek(s[2], SeekOrigin.Begin);
                        switch (s[0])
                        {
                            case 3: // ThreadListStream
                                if (s[1] >= 4) v.Fils = (int)b.ReadUInt32();
                                break;
                            case 4: // ModuleListStream : MINIDUMP_MODULE fait 108 octets
                                if (s[1] < 4) break;
                                uint n = b.ReadUInt32();
                                long debut = f.Position;
                                for (uint i = 0; i < n && i < 4096; i++)
                                {
                                    if (debut + (i + 1) * 108L > f.Length) break;
                                    f.Seek(debut + i * 108L, SeekOrigin.Begin);
                                    var m = new ModuleVidage();
                                    m.Base = b.ReadUInt64();
                                    m.Taille = b.ReadUInt32();
                                    b.ReadUInt32(); b.ReadUInt32();
                                    uint nom = b.ReadUInt32();
                                    uint signature = b.ReadUInt32();
                                    b.ReadUInt32();
                                    uint ms = b.ReadUInt32(), ls = b.ReadUInt32();
                                    if (signature == 0xFEEF04BD) m.Version = (ms >> 16) + "." + (ms & 0xFFFF) + "." + (ls >> 16) + "." + (ls & 0xFFFF);
                                    if (nom != 0 && nom + 4L <= f.Length)
                                    {
                                        f.Seek(nom, SeekOrigin.Begin);
                                        uint longueur = b.ReadUInt32();
                                        if (longueur <= 2048 && nom + 4L + longueur <= f.Length) m.Nom = Encoding.Unicode.GetString(b.ReadBytes((int)longueur));
                                    }
                                    v.Modules.Add(m);
                                }
                                break;
                            case 6: // ExceptionStream
                                if (s[1] < 8 + 152) break;
                                v.Fil = b.ReadUInt32();
                                b.ReadUInt32();
                                v.Code = b.ReadUInt32();
                                v.Drapeaux = b.ReadUInt32();
                                b.ReadUInt64();
                                v.Adresse = b.ReadUInt64();
                                uint parametres = b.ReadUInt32();
                                b.ReadUInt32();
                                for (int i = 0; i < 15; i++) { ulong p = b.ReadUInt64(); if (i < parametres) v.Parametres.Add(p); }
                                v.AUneException = true;
                                break;
                            case 7: // SystemInfoStream
                                if (s[1] < 24) break;
                                b.ReadUInt16(); b.ReadUInt16(); b.ReadUInt16();
                                v.Processeurs = b.ReadByte();
                                b.ReadByte();
                                v.SystemeMajeur = b.ReadUInt32();
                                v.SystemeMineur = b.ReadUInt32();
                                v.SystemeBuild = b.ReadUInt32();
                                break;
                            case 15: // MiscInfoStream
                                if (s[1] < 12) break;
                                b.ReadUInt32();
                                uint drapeaux = b.ReadUInt32();
                                uint pid = b.ReadUInt32();
                                if ((drapeaux & 1) != 0) v.Processus = pid;
                                break;
                        }
                    }
                    if (v.AUneException)
                        foreach (ModuleVidage m in v.Modules)
                            if (v.Adresse >= m.Base && v.Adresse < m.Base + m.Taille) { v.ModuleFautif = m; v.Decalage = v.Adresse - m.Base; break; }
                    v.Valide = true;
                }
            }
            catch (Exception e) { v.Erreur = e.Message; }
            return v;
        }

        public string Resume()
        {
            if (!Valide) return "Fichier de vidage illisible : " + Erreur;
            var sb = new StringBuilder();
            sb.Append("Vidage du ").Append(Quand.ToString("dd/MM/yyyy à HH:mm:ss", Texte.Fr)).Append(" (").Append(Texte.Taille(TailleFichier)).Append(", ").Append(Modules.Count).Append(" modules, ").Append(Fils).Append(" fils d'exécution)");
            if (Programme.Length > 0) sb.Append(", programme ").Append(Programme);
            if (AUneException)
            {
                sb.Append(". Arrêt : code 0x").Append(Code.ToString("X8")).Append(" à l'adresse 0x").Append(Adresse.ToString("X"));
                if (ModuleFautif != null) sb.Append(", dans ").Append(ModuleFautif.NomCourt).Append(" + 0x").Append(Decalage.ToString("X")).Append(ModuleFautif.Version.Length > 0 ? " (version " + ModuleFautif.Version + ")" : "");
                else sb.Append(", hors de tout module connu");
                if (Code == 0xC0000005 && Parametres.Count >= 2)
                    sb.Append(Parametres[0] == 0 ? " ; lecture" : Parametres[0] == 1 ? " ; écriture" : " ; exécution").Append(" à l'adresse 0x").Append(Parametres[1].ToString("X"));
            }
            else sb.Append(". Ce vidage ne contient pas d'exception (programme figé ou vidage demandé à la main).");
            return sb.Append('.').ToString();
        }
    }

    sealed class Explication
    {
        public string Titre;
        public string Texte;
        public string Probleme;   // la clé du problème connu qui s'y rapporte, ou null
        public string Indice;     // ce qui l'a fait reconnaître
        public string Moment = "";   // « Pendant la dernière partie (…) », « Lors d'une partie précédente, le … »
        public bool Ancien;          // le plantage est d'avant la dernière partie
        public string TitreDate { get { return (Moment.Length > 0 ? Moment + " : " : "") + Titre; } }
        public string Dit { get { return TitreDate + " " + Texte; } }
    }

    sealed class DernierPlantage
    {
        public string JournalJeu = "";
        public DateTime JournalDate;
        public long JournalTaille;
        public string PremiereLigne = "";
        public readonly List<string> CartePerdue = new List<string>();
        public readonly List<string> Paniques = new List<string>();
        public readonly List<string> Erreurs = new List<string>();
        public int NombreErreurs;
        public string FichierPlantages = "";
        public readonly List<string> Plantages = new List<string>();
        public Vidage Vidage;
        public readonly List<Explication> Explications = new List<Explication>();
        public readonly List<string> TexteLanceur = new List<string>();   // le résumé de lanceur.ps1, par le pont
        public DateTime? PartieDebut;           // quand la dernière partie a commencé (heure locale), si cela se lit
        public DateTime? PlantageAncienQuand;   // le dernier enregistrement de crashes.log, quand il est d'avant la dernière partie

        public bool Rien { get { return JournalJeu.Length == 0 && Plantages.Count == 0 && Vidage == null; } }
        public bool APlante { get { return Explications.Count > 0; } }
        // Vrai quand ce qui est expliqué ne vient pas de la dernière partie, mais d'une partie d'avant.
        public bool PlantageAncien { get { return Explications.Count > 0 && Explications.All(e => e.Ancien); } }

        public const string SansPlantage = "Aucun plantage reconnu dans le journal de la dernière partie.";
        public const string SansPlantageRecent = "Aucun plantage reconnu pendant la dernière partie. Le dernier plantage enregistré est plus ancien :";

        public string VersTexte()
        {
            var sb = new StringBuilder();
            sb.AppendLine("DERNIÈRE PARTIE ET DERNIER PLANTAGE");
            if (Rien) { sb.AppendLine("  Aucun journal de jeu, aucun fichier de vidage : rien à signaler."); return sb.ToString(); }
            if (Explications.Count == 0) sb.AppendLine("  " + SansPlantage);
            else if (PlantageAncien) sb.AppendLine("  " + SansPlantageRecent);
            foreach (Explication e in Explications)
            {
                sb.AppendLine("  * " + e.TitreDate);
                sb.AppendLine("    " + e.Texte);
                if (!string.IsNullOrEmpty(e.Indice)) sb.AppendLine("    (reconnu à : " + e.Indice + ")");
            }
            if (JournalJeu.Length > 0)
            {
                sb.AppendLine();
                sb.AppendLine("  Journal du jeu : " + JournalJeu + " (" + Texte.Taille(JournalTaille) + ", " + JournalDate.ToString("dd/MM/yyyy HH:mm", Texte.Fr) + ")");
                if (PremiereLigne.Length > 0) sb.AppendLine("    " + PremiereLigne);
                foreach (string l in CartePerdue) sb.AppendLine("    carte perdue : " + l);
                foreach (string l in Paniques) sb.AppendLine("    arrêt du programme : " + l);
                if (NombreErreurs > 0) sb.AppendLine("    " + NombreErreurs + " ligne(s) ERROR ; les dernières :");
                foreach (string l in Erreurs) sb.AppendLine("      " + l);
            }
            if (Plantages.Count > 0)
            {
                sb.AppendLine();
                sb.AppendLine("  " + FichierPlantages + " (derniers enregistrements) :");
                foreach (string l in Plantages) sb.AppendLine("    " + l);
            }
            if (Vidage != null)
            {
                sb.AppendLine();
                sb.AppendLine("  Fichier de vidage : " + Vidage.Fichier);
                sb.AppendLine("    " + Vidage.Resume());
            }
            if (TexteLanceur.Count > 0)
            {
                sb.AppendLine();
                sb.AppendLine("  Résumé de la dernière partie (lanceur.ps1) :");
                foreach (string l in TexteLanceur) sb.AppendLine("    " + l);
            }
            return sb.ToString();
        }
    }

    static class Plantages
    {
        // La table des explications : un motif (dans les journaux) ou un code (dans le vidage),
        // et ce qu'il veut dire en mots simples.
        sealed class Regle
        {
            public string Cle;
            public Regex Motif;
            public uint[] Codes;
            public string Titre, Texte, Probleme;
        }

        static readonly RegexOptions Sans = RegexOptions.IgnoreCase | RegexOptions.CultureInvariant;

        static readonly Regle[] Table =
        {
            new Regle { Cle = "carte-bloquee", Motif = new Regex(@"0x887A0006|DEVICE_HUNG|-2005270522", Sans), Codes = new uint[] { 0x887A0006 },
                Titre = "La carte graphique a cessé de répondre (code 0x887A0006).",
                Texte = "Windows a arrêté la carte graphique parce qu'une commande ne passait pas. Deux causes possibles : une commande mal formée envoyée par l'outil (un défaut de cette version de l'outil, pas de ce PC), ou un pilote qui a mis trop de temps (pilote ancien ou instable, overclocking ou undervolt, mémoire graphique pleine). Si cela revient au même endroit du jeu, c'est sans doute l'outil : coche « Mode diagnostic » dans « Version du jeu », rejoue jusqu'au plantage et crée un rapport. Sinon mets le pilote à jour, enlève tout overclocking, puis essaie le préréglage juste en dessous.",
                Probleme = "carte-perdue" },
            new Regle { Cle = "carte-retiree", Motif = new Regex(@"0x887A0005|DEVICE_REMOVED\b|-2005270523", Sans), Codes = new uint[] { 0x887A0005 },
                Titre = "Windows a retiré la carte graphique au programme (code 0x887A0005).",
                Texte = "La carte ou son pilote s'est arrêté pendant le jeu : pilote qui plante, mise à jour du pilote pendant la partie, carte qui surchauffe ou alimentation trop juste. Mets le pilote à jour ; si cela revient, coche « Mode diagnostic » dans « Version du jeu » : le journal dira quelle commande a fait tomber la carte.",
                Probleme = "carte-perdue" },
            new Regle { Cle = "carte-reinitialisee", Motif = new Regex(@"0x887A0007|DEVICE_RESET", Sans), Codes = new uint[] { 0x887A0007 },
                Titre = "La carte graphique a été réinitialisée par Windows (code 0x887A0007).",
                Texte = "Un autre programme ou le pilote a fait repartir la carte de zéro pendant la partie. Ferme les logiciels d'enregistrement et de surveillance (overlay), mets le pilote à jour.",
                Probleme = "carte-perdue" },
            // (Les phrases de l'outil sans code précis : après les trois règles qui en ont un.)
            new Regle { Cle = "carte-perdue", Motif = new Regex(@"device was lost|device removed|host GPU failure", Sans), Codes = new uint[0],
                Titre = "L'outil a perdu la carte graphique pendant la partie.",
                Texte = "L'outil a noté que la carte graphique ne lui répondait plus, ou qu'elle a refusé une de ses commandes. Si cela revient au même endroit du jeu, c'est sans doute un défaut de cette version de l'outil : coche « Mode diagnostic » dans « Version du jeu », rejoue jusqu'au plantage et crée un rapport. Sinon mets le pilote à jour et enlève tout overclocking.",
                Probleme = "carte-perdue" },
            new Regle { Cle = "pilote-interne", Motif = new Regex(@"0x887A0020|DRIVER_INTERNAL_ERROR", Sans), Codes = new uint[] { 0x887A0020 },
                Titre = "Le pilote graphique a signalé une erreur interne (code 0x887A0020).",
                Texte = "C'est le pilote lui-même qui s'est trompé. Installe le pilote le plus récent depuis la page officielle du fabricant de la carte.",
                Probleme = "pilote-ancien" },
            new Regle { Cle = "memoire", Motif = new Regex(@"out of memory|E_OUTOFMEMORY|0x8007000E|memory allocation of \d+ bytes failed|OUTOFMEMORY|commit limit", Sans), Codes = new uint[] { 0x8007000E, 0xC0000017, 0xC000012D },
                Titre = "La mémoire a manqué.",
                Texte = "Le jeu a demandé plus de mémoire (RAM ou mémoire graphique) qu'il n'en restait. Ferme le navigateur et les autres programmes avant de jouer, vérifie que le fichier d'échange de Windows est en taille automatique, ou prends le préréglage juste en dessous.",
                Probleme = "memoire" },
            new Regle { Cle = "fichier-absent", Motif = new Regex(@"os error 2\b|No such file|cannot find the (file|path)|introuvable|Le fichier sp.cifi. est introuvable", Sans), Codes = new uint[0],
                Titre = "Un fichier nécessaire est introuvable.",
                Texte = "L'outil a cherché un fichier du jeu ou de l'outil qui n'est pas là. « Vérifier et réparer » le retrouve et le remet depuis la source.",
                Probleme = "fichiers-abimes" },
            new Regle { Cle = "dll-absente", Motif = new Regex(@"0xC0000135|DLL.{0,40}(not found|introuvable)", Sans), Codes = new uint[] { 0xC0000135, 0xC0000139 },
                Titre = "Un fichier de Windows ou de l'outil (DLL) manque au démarrage.",
                Texte = "Le programme n'a pas pu démarrer parce qu'une DLL dont il a besoin est absente ou trop ancienne. Le bouton « Réparer » remet depuis la source celles qui accompagnent l'outil.",
                Probleme = "dll-manquante" },
            new Regle { Cle = "acces-memoire", Motif = null, Codes = new uint[] { 0xC0000005 },
                Titre = "Le programme a touché une zone de mémoire interdite (code 0xC0000005).",
                Texte = "C'est une faute du programme lui-même ou d'un fichier abîmé qu'il a lu. Lance d'abord « Vérifier et réparer » en mode complet ; si les fichiers sont bons, vide le cache de shaders ; si cela revient au même endroit, envoie un rapport.",
                Probleme = "plantage-lancement" },
            new Regle { Cle = "pile", Motif = new Regex(@"stack overflow|has overflowed its stack", Sans), Codes = new uint[] { 0xC00000FD },
                Titre = "Le programme a épuisé sa pile d'appels (code 0xC00000FD).",
                Texte = "Une boucle sans fin dans le programme : c'est un défaut de l'outil, pas de ce PC. Envoie un rapport ; en attendant, réinitialise les réglages et relance.",
                Probleme = "plantage-lancement" },
            new Regle { Cle = "arret-volontaire", Motif = new Regex(@"panicked at|fatal runtime error", Sans), Codes = new uint[] { 0xC0000409, 0xC0000602, 0x80000003 },
                Titre = "L'outil s'est arrêté de lui-même après une erreur interne.",
                Texte = "L'outil a rencontré une situation qu'il ne sait pas traiter et a préféré s'arrêter. La ligne « panicked at » du journal dit où. Si c'est arrivé au lancement : réinitialise les réglages, puis vide le cache de shaders ; sinon envoie un rapport.",
                Probleme = "plantage-lancement" },
            new Regle { Cle = "instruction", Motif = null, Codes = new uint[] { 0xC000001D },
                Titre = "Le processeur a refusé une instruction (code 0xC000001D).",
                Texte = "Le programme a utilisé une instruction que ce processeur ne connaît pas (AVX2, par exemple). Regarde la ligne « Processeur » du diagnostic.",
                Probleme = null },
            new Regle { Cle = "lecture-disque", Motif = null, Codes = new uint[] { 0xC0000006 },
                Titre = "Le disque n'a pas pu fournir une partie d'un fichier (code 0xC0000006).",
                Texte = "Windows n'a pas réussi à lire un morceau de fichier pendant le jeu : disque ou câble douteux, clé USB retirée, dossier réseau coupé. Lance « Vérifier et réparer » en mode complet et surveille l'état du disque.",
                Probleme = "fichiers-abimes" },
        };

        public static string NomCode(uint code)
        {
            switch (code)
            {
                case 0xC0000005: return "accès mémoire interdit";
                case 0xC00000FD: return "pile d'appels épuisée";
                case 0xC0000409: return "arrêt volontaire du programme";
                case 0xC000001D: return "instruction inconnue du processeur";
                case 0xC0000135: return "DLL introuvable";
                case 0xC0000006: return "lecture du disque impossible";
                case 0xE06D7363: return "exception C++ non traitée";
                case 0x80000003: return "point d'arrêt";
                case 0x887A0005: return "carte graphique retirée";
                case 0x887A0006: return "carte graphique bloquée";
                case 0x887A0007: return "carte graphique réinitialisée";
                default: return "";
            }
        }

        // Le journal de jeu le plus récent d'une installation, ou null.
        public static string DernierJournal(string racine)
        {
            try
            {
                string d = Path.Combine(racine, "journal", "logs");
                if (!Directory.Exists(d)) return null;
                return new DirectoryInfo(d).GetFiles("victory-nvidia-play-*.log").OrderByDescending(f => f.LastWriteTimeUtc).Select(f => f.FullName).FirstOrDefault();
            }
            catch { return null; }
        }

        public static List<string> DerniersJournaux(string racine, int combien)
        {
            try
            {
                string d = Path.Combine(racine, "journal", "logs");
                if (!Directory.Exists(d)) return new List<string>();
                return new DirectoryInfo(d).GetFiles("victory-nvidia-play-*.log").OrderByDescending(f => f.LastWriteTimeUtc).Take(combien).Select(f => f.FullName).ToList();
            }
            catch { return new List<string>(); }
        }

        // (Les programmes d'essai du code source de l'outil s'appellent « victory_xxx-<16 chiffres
        // hexadécimaux>.exe » : leurs fichiers de vidage ne sont pas ceux du jeu.)
        static readonly Regex vidageDEssai = new Regex(@"-[0-9a-f]{16}\.exe\.\d+\.dmp$", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant);

        // Le fichier de vidage le plus récent de l'outil, dans les trois endroits où il peut se trouver.
        public static string DernierVidage(string racine)
        {
            FileInfo mieux = null;
            var dossiers = new List<string>();
            if (!string.IsNullOrEmpty(racine)) dossiers.Add(Path.Combine(racine, "journal", "logs"));
            dossiers.Add(Path.Combine(Chemins.DonneesOutil, "logs"));
            dossiers.Add(Path.Combine(Chemins.LocalAppData, "CrashDumps"));
            foreach (string d in dossiers)
            {
                try
                {
                    if (!Directory.Exists(d)) continue;
                    foreach (FileInfo f in new DirectoryInfo(d).GetFiles("victory*.dmp"))
                        if (!vidageDEssai.IsMatch(f.Name) && (mieux == null || f.LastWriteTimeUtc > mieux.LastWriteTimeUtc)) mieux = f;
                }
                catch { }
            }
            return mieux == null ? null : mieux.FullName;
        }

        // (« crash tracing on (device-removed data) » est une ligne de démarrage ordinaire : elle ne compte pas.)
        static readonly Regex motifCarte = new Regex(@"device was lost|device removed|when the host device went|host GPU failure|DEVICE_REMOVED|DEVICE_HUNG|DEVICE_RESET|0x887A00(05|06|07|20)", Sans);
        static readonly Regex motifOrdinaire = new Regex(@"crash tracing on", Sans);
        static readonly Regex motifPanique = new Regex(@"panicked at|fatal runtime error|stack overflow|memory allocation of \d+ bytes failed", Sans);
        static readonly Regex motifErreur = new Regex(@"(^|\s)ERROR(\s|:)", RegexOptions.CultureInvariant);

        static string Court(string ligne)
        {
            string l = Regex.Replace(ligne, @"\x1B\[[0-9;]*[A-Za-z]", "").Trim();
            return l.Length > 420 ? l.Substring(0, 420) + " […]" : l;
        }

        public static DernierPlantage Analyser(string racine, string journalJeu = null, string vidage = null)
        {
            var p = new DernierPlantage();
            var indices = new StringBuilder();      // ce qui vient de la dernière partie
            var anciens = new StringBuilder();      // le dernier plantage enregistré, quand il est d'avant
            try
            {
                string j = journalJeu ?? (string.IsNullOrEmpty(racine) ? null : DernierJournal(racine));
                if (j != null && File.Exists(j)) LireJournal(p, j, indices);
            }
            catch (Exception e) { Journal.Erreur("Lecture du journal de jeu impossible", e); }
            try
            {
                if (!string.IsNullOrEmpty(racine)) LirePlantages(p, Path.Combine(racine, "journal", "logs", "crashes.log"), indices, anciens);
            }
            catch (Exception e) { Journal.Erreur("Lecture de crashes.log impossible", e); }
            try
            {
                string v = vidage ?? DernierVidage(racine);
                if (v != null && File.Exists(v)) p.Vidage = Vidage.Lire(v);
            }
            catch (Exception e) { Journal.Erreur("Lecture du fichier de vidage impossible", e); }

            // Le vidage ne compte que s'il est de la dernière partie (ou s'il n'y a pas de journal).
            bool vidageRecent = p.Vidage != null && p.Vidage.Valide && p.Vidage.AUneException
                && (p.JournalJeu.Length == 0 || !p.PartieDebut.HasValue || p.Vidage.Quand >= p.PartieDebut.Value.AddSeconds(-10));
            string moment = p.JournalJeu.Length > 0 ? "Pendant la dernière partie (" + p.JournalDate.ToString("dd/MM/yyyy", Texte.Fr) + ")" : "";
            Expliquer(p, indices.ToString(), vidageRecent, moment, false);
            if (p.Explications.Count == 0 && vidageRecent)
                p.Explications.Add(new Explication
                {
                    Titre = "Le programme s'est arrêté avec le code 0x" + p.Vidage.Code.ToString("X8") + (NomCode(p.Vidage.Code).Length > 0 ? " (" + NomCode(p.Vidage.Code) + ")" : "") + ".",
                    Texte = "Ce code n'est pas dans la liste des pannes connues. Crée un rapport : il contient le fichier de vidage, qui dit où le programme s'est arrêté.",
                    Probleme = "plantage-lancement", Indice = "fichier de vidage", Moment = moment
                });
            // Rien pendant la dernière partie : le dernier plantage enregistré, s'il a moins d'une semaine, est dit avec sa date.
            if (p.Explications.Count == 0 && anciens.Length > 0 && p.PlantageAncienQuand.HasValue && (DateTime.Now - p.PlantageAncienQuand.Value).TotalDays <= 7)
                Expliquer(p, anciens.ToString(), false, "Lors d'une partie précédente, le " + p.PlantageAncienQuand.Value.ToString("dd/MM/yyyy à HH:mm", Texte.Fr), true);
            Journal.Info("Dernier plantage : " + (p.Explications.Count == 0 ? "rien de reconnu" : string.Join(" | ", p.Explications.Select(e => e.Titre.TrimEnd('.'))))
                + (p.JournalJeu.Length > 0 ? " ; journal " + Path.GetFileName(p.JournalJeu) : "") + (p.Vidage != null ? " ; vidage " + Path.GetFileName(p.Vidage.Fichier) : ""));
            return p;
        }

        // Applique la table des explications à un texte (lignes de journal, enregistrement de
        // crashes.log) et, si « avecVidage », au code du fichier de vidage.
        static void Expliquer(DernierPlantage p, string texte, bool avecVidage, string moment, bool ancien)
        {
            foreach (Regle r in Table)
            {
                string indice = null;
                if (r.Motif != null && texte.Length > 0)
                {
                    Match m = r.Motif.Match(texte);
                    if (m.Success) indice = "« " + m.Value + " » dans " + (ancien ? "crashes.log" : "les journaux");
                }
                if (indice == null && avecVidage && Array.IndexOf(r.Codes, p.Vidage.Code) >= 0)
                    indice = "code 0x" + p.Vidage.Code.ToString("X8") + " dans le fichier de vidage" + (p.Vidage.ModuleFautif != null ? " (" + p.Vidage.ModuleFautif.NomCourt + ")" : "");
                if (indice == null) continue;
                // (Une seule explication pour une carte perdue : la plus précise, qui vient en premier dans la table.)
                if (r.Probleme == "carte-perdue" && p.Explications.Any(x => x.Probleme == "carte-perdue")) continue;
                p.Explications.Add(new Explication { Titre = r.Titre, Texte = r.Texte, Probleme = r.Probleme, Indice = indice, Moment = moment, Ancien = ancien });
            }
        }

        // Quand la partie de ce journal a commencé (heure locale). Le nom du fichier porte la date
        // et l'heure du lancement, en temps universel : « victory-nvidia-play-20261204-145130-21332.log ».
        static DateTime DebutPartie(FileInfo i)
        {
            DateTime fin = i.LastWriteTime;
            Match m = Regex.Match(i.Name, @"(\d{8})-(\d{6})-\d+\.log$");
            DateTime t;
            if (m.Success && DateTime.TryParseExact(m.Groups[1].Value + m.Groups[2].Value, "yyyyMMddHHmmss", CultureInfo.InvariantCulture, DateTimeStyles.None, out t))
            {
                DateTime local = DateTime.SpecifyKind(t, DateTimeKind.Utc).ToLocalTime();
                if (local <= fin.AddSeconds(5) && (fin - local).TotalHours < 48) return local;
                if (t <= fin.AddSeconds(5) && (fin - t).TotalHours < 48) return t;      // (au cas où le nom serait en heure locale)
            }
            if (i.CreationTime <= fin.AddSeconds(5) && (fin - i.CreationTime).TotalHours < 48) return i.CreationTime;
            return fin.AddHours(-6);
        }

        // Lit le journal d'une partie d'un bout à l'autre (les 64 premiers Mo et les 64 derniers
        // s'il est plus gros) : lignes de carte perdue, arrêts du programme, dernières lignes ERROR.
        static void LireJournal(DernierPlantage p, string fichier, StringBuilder indices)
        {
            var i = new FileInfo(fichier);
            p.JournalJeu = fichier;
            p.JournalDate = i.LastWriteTime;
            p.JournalTaille = i.Length;
            p.PartieDebut = DebutPartie(i);
            const long Part = 64L * 1024 * 1024;
            var dernieres = new Queue<string>();
            using (var f = new FileStream(fichier, FileMode.Open, FileAccess.Read, FileShare.ReadWrite, 1 << 16, FileOptions.SequentialScan))
            {
                var plages = new List<long[]>();
                if (f.Length <= 2 * Part) plages.Add(new[] { 0L, f.Length });
                else { plages.Add(new[] { 0L, Part }); plages.Add(new[] { f.Length - Part, f.Length }); }
                bool premiere = true;
                foreach (long[] plage in plages)
                {
                    f.Seek(plage[0], SeekOrigin.Begin);
                    var r = new StreamReader(f, Encoding.UTF8, true, 1 << 16, true);
                    long lus = 0;
                    string l;
                    while ((l = r.ReadLine()) != null)
                    {
                        lus += l.Length + 1;
                        if (premiere) { premiere = false; if (l.StartsWith("#", StringComparison.Ordinal)) p.PremiereLigne = Court(l); }
                        if (l.Length == 0) continue;
                        if (motifCarte.IsMatch(l) && !motifOrdinaire.IsMatch(l)) { if (p.CartePerdue.Count < 8) p.CartePerdue.Add(Court(l)); indices.AppendLine(l.Length > 2000 ? l.Substring(0, 2000) : l); }
                        else if (motifPanique.IsMatch(l)) { if (p.Paniques.Count < 6) p.Paniques.Add(Court(l)); indices.AppendLine(l.Length > 2000 ? l.Substring(0, 2000) : l); }
                        if (motifErreur.IsMatch(l))
                        {
                            p.NombreErreurs++;
                            dernieres.Enqueue(Court(l));
                            if (dernieres.Count > 8) dernieres.Dequeue();
                        }
                        if (lus > plage[1] - plage[0]) break;
                    }
                }
            }
            p.Erreurs.AddRange(dernieres);
            // (Les dernières lignes ERROR servent aussi à reconnaître la panne.)
            foreach (string e in p.Erreurs) indices.AppendLine(e);
        }

        // crashes.log : des enregistrements séparés par une ligne vide, « unix time N, process P » puis le message.
        static void LirePlantages(DernierPlantage p, string fichier, StringBuilder indices, StringBuilder anciens)
        {
            if (!File.Exists(fichier)) return;
            p.FichierPlantages = fichier;
            string texte;
            using (var f = new FileStream(fichier, FileMode.Open, FileAccess.Read, FileShare.ReadWrite))
            {
                long debut = Math.Max(0, f.Length - 256 * 1024);
                f.Seek(debut, SeekOrigin.Begin);
                texte = new StreamReader(f, Encoding.UTF8).ReadToEnd();
            }
            string[] blocs = Regex.Split(texte.Replace("\r\n", "\n"), @"\n\s*\n").Where(b => b.Trim().Length > 0).ToArray();
            var epoque = new DateTime(1970, 1, 1, 0, 0, 0, DateTimeKind.Utc);
            foreach (string bloc in blocs.Skip(Math.Max(0, blocs.Length - 3)))
            {
                string b = bloc.Trim();
                Match m = Regex.Match(b, @"unix time (\d+)");
                long t;
                string quand = m.Success && long.TryParse(m.Groups[1].Value, out t) ? epoque.AddSeconds(t).ToLocalTime().ToString("dd/MM/yyyy HH:mm:ss", Texte.Fr) + " : " : "";
                string message = Regex.Replace(b, @"^unix time \d+, process \d+\s*", "").Replace("\n", " ").Trim();
                p.Plantages.Add(Court(quand + message));
            }
            // Seul le dernier enregistrement sert à reconnaître la panne. S'il date d'avant le début
            // de la dernière partie, il est mis à part : la panne sera dite avec sa date.
            if (blocs.Length > 0)
            {
                string dernier = blocs[blocs.Length - 1];
                Match m = Regex.Match(dernier, @"unix time (\d+)");
                long t;
                DateTime? quand = null;
                if (m.Success && long.TryParse(m.Groups[1].Value, out t)) quand = epoque.AddSeconds(t).ToLocalTime();
                bool dePartie = !quand.HasValue || p.JournalJeu.Length == 0 || !p.PartieDebut.HasValue || quand.Value >= p.PartieDebut.Value.AddSeconds(-10);
                if (dePartie) indices.AppendLine(dernier);
                else { anciens.AppendLine(dernier); p.PlantageAncienQuand = quand; }
            }
        }
    }
}
