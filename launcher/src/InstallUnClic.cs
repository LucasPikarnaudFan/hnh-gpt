// HNH Launcher : l'installation en un clic (point 6.7 de la demande). On choisit le jeu (un
// dossier, une archive .zip, .7z ou .rar, ou un disque externe) ; tout le reste se fait sans autre
// question, en 9 étapes :
//   1. vérifier le jeu (version, programme du jeu, fichiers lisibles) ;   2. choisir le disque (un SSD
//   de ce PC qui a la place) ;   3. copier ou extraire, avec les empreintes SHA-256 et la reprise ;
//   4. le launcher et HNH build (depuis le pack HNH-Setup, publication signée) ;   5. les prérequis
//   (contrôlés, jamais téléchargés) ;   6. les réglages de ce PC (le dossier du jeu pour VODKA) ;
//   7. les shaders (préparés à la première partie, jamais lancés ici) ;   8. les raccourcis ;
//   9. « Prêt à jouer ».
// Chaque étape peut être refaite sans dommage. Le journal <installation>\installation-hnh.json dit où
// on en est ; %LOCALAPPDATA%\HNH-Launcher\installation-en-cours.json dit au launcher qu'une
// installation est à reprendre. Le jeu ne se télécharge jamais depuis Internet, et le fichier
// d'origine choisi n'est jamais modifié ni supprimé (règles du projet, voir InstallJeu.cs).
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
using System.Text;
using System.Threading;
using Microsoft.Win32;

namespace Hnh
{
    // <installation>\installation-hnh.json : ce que cet assistant a fait dans ce dossier. Sa présence dit
    // aussi que le dossier « jeu » d'à côté est une copie faite par lui (et non le jeu de quelqu'un).
    sealed class JournalInstallation
    {
        public const string NomFichier = "installation-hnh.json";
        public const int FormatConnu = 1;

        public string Destination = "";
        public string Etat = "en-cours";       // « en-cours », « arrete », « echec », « fini »
        public int Etape = 1;                  // la dernière étape commencée (1 à 9)
        public readonly string[] Etapes = new string[InstallUnClic.NombreEtapes + 1];   // [1..9] : « », « fait », « echec »
        public string Source = "", Genre = "", Identite = "", Version = "", Prefixe = "";
        public bool Adopte, Deplace;
        public string Debut = "", MisAJour = "", Fin = "";
        public string Message = "", Conseil = "";
        public string CodeProtege = "";        // réseau : le code du partage, chiffré pour ce compte Windows (DPAPI), pour reprendre ; effacé à la fin
        public readonly Dictionary<string, FichierJeu> Faits = new Dictionary<string, FichierJeu>(StringComparer.Ordinal);
        readonly object verrou = new object();
        DateTime derniere = DateTime.MinValue;

        public string Chemin { get { return Path.Combine(Destination, NomFichier); } }
        public long OctetsFaits { get { lock (verrou) return Faits.Values.Sum(f => f.Taille); } }

        public void Noter(FichierJeu f, bool ecrire)
        {
            lock (verrou) Faits[f.Cle] = f;
            if (ecrire) Enregistrer(true);
        }

        public void Oublier(string cle) { lock (verrou) Faits.Remove(cle); }

        public void Fait(int n) { Etapes[n] = "fait"; }

        static string Maintenant() { return DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss", CultureInfo.InvariantCulture); }

        // Écrit le journal d'un seul geste (fichier provisoire vidé sur le disque, puis mis en place) ;
        // au plus une fois par seconde, sauf si « force ».
        public void Enregistrer(bool force)
        {
            lock (verrou)
            {
                if (!force && (DateTime.UtcNow - derniere).TotalSeconds < 1) return;
                MisAJour = Maintenant();
                var o = new JsonObjet();
                o["format"] = (long)FormatConnu;
                o["produit"] = "HNH build";
                o["etat"] = Etat;
                o["etape"] = (long)Etape;
                var etapes = new JsonObjet();
                for (int i = 1; i <= InstallUnClic.NombreEtapes; i++) etapes[i.ToString(CultureInfo.InvariantCulture)] = Etapes[i] ?? "";
                o["etapes"] = etapes;
                o["source"] = new JsonObjet().Avec("chemin", Source).Avec("genre", Genre).Avec("identite", Identite).Avec("version", Version).Avec("prefixe", Prefixe).Avec("code_protege", CodeProtege);
                o["adopte"] = Adopte;
                o["deplace"] = Deplace;
                o["debut"] = Debut;
                o["mis_a_jour"] = MisAJour;
                o["fin"] = Fin;
                o["message"] = Message;
                o["conseil"] = Conseil;
                var liste = new List<object>();
                foreach (FichierJeu f in Faits.Values.OrderBy(x => x.Chemin, StringComparer.OrdinalIgnoreCase))
                {
                    var e = new JsonObjet().Avec("chemin", f.Chemin).Avec("taille", f.Taille).Avec("sha256", f.Sha256 ?? "").Avec("relu", f.Relu);
                    if (f.ModifieUtc != DateTime.MinValue) e["modifie"] = f.ModifieUtc.ToString("yyyy-MM-ddTHH:mm:ss.fffffffZ", CultureInfo.InvariantCulture);
                    liste.Add(e);
                }
                o["fichiers"] = liste;
                Publication.EcrireAtomique(Chemin, new UTF8Encoding(false).GetBytes(Json.Ecrire(o)));
                derniere = DateTime.UtcNow;
            }
        }

        // null si ce dossier n'a pas de journal ; lève InstallRefusee s'il est illisible.
        public static JournalInstallation Lire(string destination)
        {
            string d = Chemins.Propre(destination);
            string f = Path.Combine(d, NomFichier);
            if (!File.Exists(f)) return null;
            try
            {
                object o = Json.Lire(File.ReadAllText(f, Encoding.UTF8));
                if ((Json.Entier(o, "format") ?? 0) != FormatConnu) throw new FormatException("format inconnu");
                var j = new JournalInstallation { Destination = d };
                j.Etat = Json.Txt(o, "etat", "en-cours");
                j.Etape = (int)(Json.Entier(o, "etape") ?? 1);
                JsonObjet etapes = Json.Obj(o, "etapes");
                for (int i = 1; i <= InstallUnClic.NombreEtapes; i++) j.Etapes[i] = etapes != null ? Json.Txt(etapes, i.ToString(CultureInfo.InvariantCulture), "") : "";
                JsonObjet s = Json.Obj(o, "source");
                j.Source = Json.Txt(s, "chemin", "");
                j.Genre = Json.Txt(s, "genre", "");
                j.Identite = Json.Txt(s, "identite", "");
                j.Version = Json.Txt(s, "version", "");
                j.Prefixe = Json.Txt(s, "prefixe", "");
                j.CodeProtege = Json.Txt(s, "code_protege", "") ?? "";
                j.Adopte = Json.Bool(o, "adopte") ?? false;
                j.Deplace = Json.Bool(o, "deplace") ?? false;
                j.Debut = Json.Txt(o, "debut", "");
                j.MisAJour = Json.Txt(o, "mis_a_jour", "");
                j.Fin = Json.Txt(o, "fin", "");
                j.Message = Json.Txt(o, "message", "");
                j.Conseil = Json.Txt(o, "conseil", "");
                List<object> l = Json.Liste(o, "fichiers") ?? new List<object>();
                foreach (object e in l)
                {
                    string c = Manifeste.CheminSur(Json.Txt(e, "chemin", null));
                    long? t = Json.Entier(e, "taille");
                    if (c == null || t == null || t < 0) throw new FormatException("fichier illisible dans la liste");
                    var fj = new FichierJeu { Chemin = c, Taille = t.Value, Sha256 = (Json.Txt(e, "sha256", "") ?? "").ToLowerInvariant(), Relu = Json.Bool(e, "relu") ?? false };
                    if (fj.Sha256.Length > 0 && !Manifeste.ShaValide(fj.Sha256)) throw new FormatException("empreinte illisible pour " + c);
                    DateTime m;
                    if (DateTime.TryParse(Json.Txt(e, "modifie", ""), CultureInfo.InvariantCulture, DateTimeStyles.AdjustToUniversal | DateTimeStyles.AssumeUniversal, out m)) fj.ModifieUtc = m;
                    j.Faits[fj.Cle] = fj;
                }
                return j;
            }
            catch (Exception e) when (e is FormatException || e is IOException || e is InvalidCastException || e is OverflowException)
            {
                throw new InstallRefusee("Le journal d'installation « " + f + " » est illisible (" + e.Message + ") : ce dossier n'est pas touché.", "Choisis un autre dossier d'installation.");
            }
        }
    }

    sealed class OptionsInstallation
    {
        public string Choisi = "";             // le dossier, l'archive ou le disque que la personne a choisi
        public string Destination = "";        // « » : le meilleur disque de ce PC (étape 2)
        public string Paquet;                  // le dossier des publications du pack (…\paquet) ; null : à côté du launcher s'il y est
        public string Bureau, MenuDemarrer;    // null : ceux de Windows (jamais pendant un essai)
        public string Code;                    // « hnh://… » : le code affiché sur le PC qui partage (null : celui gardé pour la reprise)
        public string IpConnue;                // « hnh://… » : sa dernière adresse connue, si on l'a
        public bool MalgreCarte;               // « Installer quand même » : sans carte NVIDIA
    }

    sealed class ResultatInstallation
    {
        public bool Reussi, Annule;
        public bool CarteRefusee;              // refusée avant tout : pas de carte NVIDIA (« Installer quand même » possible)
        public int Etape;                      // la dernière étape commencée
        public string Message = "", Conseil = "";
        public string Destination = "";
        public SourceJeu Source;
        public InstallJeu.Bilan Copie;
        public JournalInstallation Journal;
        public readonly List<string> Lignes = new List<string>();      // une phrase simple par étape
        public readonly List<string> Prerequis = new List<string>();
        public readonly List<string> Raccourcis = new List<string>();
        public double Secondes;
        public bool RuntimeVcManque;           // (1.7.0) le runtime Visual C++ de Microsoft manque : le bouton de son lien officiel
    }

    static class InstallUnClic
    {
        public const int NombreEtapes = 9;
        public static readonly string[] Titres = { "", "Vérifier le jeu", "Choisir le disque", "Copier le jeu", "Installer HNH build", "Vérifier les prérequis", "Régler ce PC", "Shaders", "Raccourcis", "Prêt à jouer" };
        public const string NomPointeur = "installation-en-cours.json";
        public const string Verrou = @"Local\HNH-Launcher-installation";
        public const string DossierPaquet = "paquet";
        public static readonly string PaquetVodka = Path.Combine("outil", "vodka");

        // (Revue de la 1.5.3, B1.) HNH build est-il en place dans cette installation (outil\vodka\VODKA\vodka.exe) ?
        public static bool HnhBuildLa(string dest)
        {
            try { return !string.IsNullOrEmpty(dest) && File.Exists(Path.Combine(dest, PaquetVodka, "VODKA", "vodka.exe")); }
            catch { return false; }
        }

        // (1.6.1) HNH build depuis GitHub, dans l'installation en un clic. GitHub injoignable ou une erreur : le jeu reste
        // installé, et la phrase dit où reprendre (onglet « Télécharger le build », le téléchargement reprend où il en était).
        static string HnhBuildDepuisGitHub(string dest, Suivi suivi, CancellationToken arret)
        {
            EtatBuild e = new TelechargementBuild(new OptionsBuild { Racine = dest, BuildPourPcNeuf = true }).Executer(suivi, arret);
            arret.ThrowIfCancellationRequested();
            if (e.Erreur == ErreurBuild.Aucune && e.VersionInstallee.Length > 0
                && (e.Etape == EtapeBuild.AJour || e.Etape == EtapeBuild.BuildInstalleJeuAbsent || e.Etape == EtapeBuild.LauncherAMettreAJour))
                return "HNH build " + e.VersionInstallee + " installé depuis GitHub";
            return "HNH build n'est pas encore là (" + e.Message.TrimEnd('.') + ") : il reprendra où il en était par l'onglet « Télécharger le build »";
        }

        // D'où vient HNH build quand il manque. 1.6.0 : rien d'un autre PC ; les mises à jour viennent de GitHub, mais le build
        // sur un PC neuf seulement avec la 1.6.1 (interrupteur BuildPourPcNeuf, coupé).
        // (Revue de la 1.6.0, M5 : plus aucun pack n'est fait depuis la décision I.)
        public const string HnhBuildViendra = "Sur un PC neuf, ce launcher installe le jeu, puis HNH build depuis la page GitHub du projet, tout seul (un pack HNH-Setup déjà sur ce PC marche aussi).";
        // La taille de HNH build quand le pack n'est pas là pour la dire : estimation (la publication du
        // 12 déc. 2026 fait environ 240 Mo).
        public const long CoucheParDefaut = 512L * 1024 * 1024;

        // (Branché à la fusion avec la branche VODKA du launcher : les réglages de départ de VODKA, le
        // settings.ini du préréglage de ce PC. Rend une phrase pour l'écran, ou null.)
        public static Func<string, string> ReglagesDeDepart;

        public static string Pointeur { get { return Path.Combine(Chemins.DonneesAppli, NomPointeur); } }

        // L'installation commencée sur ce PC et pas finie, s'il y en a une.
        public static JournalInstallation EnCours()
        {
            try
            {
                if (!File.Exists(Pointeur)) return null;
                string d = Json.Txt(Json.Lire(File.ReadAllText(Pointeur, Encoding.UTF8)), "destination", "");
                if (string.IsNullOrEmpty(d)) return null;
                JournalInstallation j = JournalInstallation.Lire(d);
                return j != null && j.Etat != "fini" ? j : null;
            }
            catch { return null; }
        }

        static void EcrirePointeur(JournalInstallation j)
        {
            try
            {
                var o = new JsonObjet().Avec("format", 1L).Avec("destination", j.Destination).Avec("source", j.Source).Avec("etape", (long)j.Etape).Avec("etat", j.Etat).Avec("date", j.MisAJour);
                Publication.EcrireAtomique(Pointeur, new UTF8Encoding(false).GetBytes(Json.Ecrire(o)));
            }
            catch (Exception e) { Journal.Erreur("Installation : pointeur non écrit", e); }
        }

        static void EffacerPointeur()
        {
            try { if (File.Exists(Pointeur)) File.Delete(Pointeur); } catch (Exception e) { Journal.Erreur("Installation : pointeur non effacé", e); }
        }

        // Le pack HNH-Setup : le dossier « paquet » à côté du launcher, s'il porte au moins une publication.
        public static string PaquetAcote()
        {
            return PaquetValide(Path.Combine(Chemins.DossierExe, DossierPaquet));
        }

        public static string PaquetValide(string dossier)
        {
            try
            {
                // (1.5.3, décision I, revue M2 : jamais un pack sur un autre PC, même avec l'exe lancé depuis un partage.)
                if (!EntrePc.Permis && !string.IsNullOrEmpty(dossier) && EntrePc.DUnAutrePc(dossier)) return null;
                if (string.IsNullOrEmpty(dossier) || !Directory.Exists(dossier)) return null;
                foreach (string d in Directory.GetDirectories(dossier))
                    if (ManifestePublication.VersionLisible(Path.GetFileName(d)) && File.Exists(Path.Combine(d, ManifestePublication.NomFichier))) return Chemins.Propre(dossier);
            }
            catch { }
            return null;
        }

        // La taille de HNH build dans le pack (la dernière publication), ou l'estimation.
        static long Couche(string paquet)
        {
            try
            {
                if (paquet == null) return CoucheParDefaut;
                PublicationDistante p = new DepotDossier(paquet).Derniere(CancellationToken.None);
                return ManifestePublication.Lire(Encoding.UTF8.GetString(p.Manifeste)).TailleTotale;
            }
            catch { return CoucheParDefaut; }
        }

        // ---------- Le tout ----------

        public static ResultatInstallation Installer(OptionsInstallation o, Action<int, string> etape, Suivi suivi, CancellationToken arret)
        {
            var r = new ResultatInstallation();
            var sw = Stopwatch.StartNew();
            using (var m = new Mutex(false, Verrou))
            {
                bool pris;
                try { pris = m.WaitOne(0); } catch (AbandonedMutexException) { pris = true; }
                if (!pris)
                {
                    r.Message = "Une installation est déjà en cours dans une autre fenêtre du launcher.";
                    r.Conseil = "Attends qu'elle finisse (ou ferme l'autre fenêtre), puis réessaie.";
                    r.Secondes = sw.Elapsed.TotalSeconds;
                    return r;
                }
                try { Faire(o, r, etape, suivi, arret); }
                finally { try { m.ReleaseMutex(); } catch { } }
            }
            r.Secondes = sw.Elapsed.TotalSeconds;
            Journal.Info("Installation : " + (r.Reussi ? "finie" : r.Annule ? "arrêtée" : "échec") + " à l'étape " + r.Etape + " en " + r.Secondes.ToString("0.0", Texte.Inv) + " s. " + r.Message);
            return r;
        }

        static void Faire(OptionsInstallation o, ResultatInstallation r, Action<int, string> etape, Suivi suivi, CancellationToken arret)
        {
            JournalInstallation j = null;
            Action<int, string> dire = (n, phrase) =>
            {
                r.Etape = n;
                r.Lignes.Add(n + ". " + Titres[n] + " : " + phrase);
                Journal.Info("Installation, étape " + n + " (" + Titres[n] + ") : " + phrase);
                if (etape != null) etape(n, phrase);
            };
            Action<int> commencer = n =>
            {
                r.Etape = n;
                if (j == null) return;
                j.Etape = n;
                if (j.Etapes[n] == "echec") j.Etapes[n] = "";
                j.Etat = "en-cours";
                j.Enregistrer(true);
                EcrirePointeur(j);
            };
            Action<int> finir = n =>
            {
                if (j == null) return;
                j.Fait(n);
                j.Enregistrer(true);
            };
            try
            {
                // ---------- 1. Le jeu ----------
                commencer(1);
                // (1.5.3, décision I, revue M2 : un pack indiqué sur un autre PC n'est pas pris, même par la ligne de commande.)
                if (o.Paquet != null && !EntrePc.Permis && EntrePc.DUnAutrePc(o.Paquet)) throw new InstallRefusee("Ce dossier est sur un autre PC : le pack HNH-Setup n'y est pas pris.", EntrePc.Phrase);
                if (MajDepot.JeuEnCours()) throw new InstallRefusee("Le jeu tourne : l'installation attendra qu'il soit fermé.", "Ferme le jeu, puis clique « Réessayer ».");
                // La carte graphique, avant de copier quoi que ce soit (pas pour une reprise : c'est déjà passé).
                JournalInstallation repriseCarte = EnCours();
                if (!o.MalgreCarte && !(repriseCarte != null && Sources.Memes(repriseCarte.Source, o.Choisi)))
                {
                    string conseilCarte;
                    string refusCarte = RefusCarte(Materiel(Diagnostiquer.Cartes), out conseilCarte);
                    if (refusCarte != null) { r.CarteRefusee = true; throw new InstallRefusee(refusCarte, conseilCarte); }
                }
                bool parReseau = AdresseReseau.Est(o.Choisi);
                string code = o.Code;
                if (parReseau && string.IsNullOrEmpty(code))
                {
                    // (Une reprise : le code gardé, chiffré, dans le journal de l'installation commencée.)
                    JournalInstallation ec = EnCours();
                    if (ec != null && Sources.Memes(ec.Source, o.Choisi) && ec.CodeProtege.Length > 0) code = CodePartage.Lire(ec.CodeProtege);
                }
                dire(1, parReseau ? "je demande la liste du jeu à " + AdresseReseau.Nom(o.Choisi) + "…" : "je regarde le jeu choisi (" + o.Choisi + ")…");
                SourceJeu s = InstallJeu.Examiner(o.Choisi, code, o.IpConnue, suivi, arret);
                r.Source = s;
                dire(1, "c'est bien le jeu " + s.Version + " : " + Texte.Pluriel(s.Fichiers.Count, "fichier", "fichiers") + ", " + Texte.Taille(s.Taille) + " (" + s.GenreTexte + ")." + (s.Remarque.Length > 0 ? " " + s.Remarque : ""));

                // ---------- 2. Le disque et le dossier ----------
                commencer(2);
                string paquet = o.Paquet != null ? PaquetValide(o.Paquet) : PaquetAcote();
                if (o.Paquet != null && paquet == null) throw new InstallRefusee("Le pack HNH-Setup est incomplet : « " + o.Paquet + " » n'a aucune publication.", "Recopie le dossier HNH-Setup en entier (avec son dossier « paquet »), puis relance HNH-Setup.exe.");
                long couche = Couche(paquet);
                bool adopte;
                string dest = Destination(o, s, couche, out adopte);
                r.Destination = dest;
                // (Le journal d'une autre installation n'est jamais réécrit : il n'est pris qu'une fois reconnu.)
                JournalInstallation existant = JournalInstallation.Lire(dest);
                if (existant != null && existant.Identite.Length > 0 && existant.Identite != s.Identite && !adopte)
                    throw new InstallRefusee("Une autre installation du jeu est commencée dans « " + dest + " » (jeu " + existant.Version + ", " + existant.Genre + ") : elle n'est pas touchée.",
                        "Choisis le même jeu qu'au début pour la reprendre, ou un autre dossier d'installation.");
                if (!adopte && existant == null && InstallJeu.JeuEtranger(dest))
                    throw new InstallRefusee("« " + Path.Combine(dest, InstallJeu.DossierJeu) + " » existe déjà et n'a pas été copié par cet assistant : il n'est jamais touché.", "Choisis un autre dossier d'installation.");
                j = existant;
                long dejaLa = j != null ? j.OctetsFaits : 0;
                string manque = adopte ? null : InstallJeu.ManquePlace(s, Directory.Exists(dest) ? dest : (Path.GetPathRoot(dest) ?? dest), dejaLa, couche);
                if (manque != null) throw new InstallRefusee(manque, "Libère de la place sur " + Chemins.Volume(dest) + " (ou choisis un autre disque), puis clique « Réessayer ».");
                Directory.CreateDirectory(dest);
                bool reprise = j != null;
                if (j == null) j = new JournalInstallation { Destination = dest, Debut = DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss", CultureInfo.InvariantCulture) };
                r.Journal = j;
                j.Source = s.Choisi;
                j.Genre = s.GenreTexte;
                j.Identite = s.Identite;
                j.Version = s.Version;
                j.Prefixe = s.Prefixe;
                j.CodeProtege = s.EstReseau ? CodePartage.Proteger(CodePartage.Normaliser(code)) : "";
                j.Adopte = adopte;
                j.Message = "";
                j.Conseil = "";
                j.Fait(1);   // (l'étape 1 s'est faite avant que le journal existe)
                commencer(2);
                InfoDisque disque = Disques.Pour(dest);
                dire(2, adopte ? "le jeu est déjà rangé dans « " + dest + " » : il y reste, rien n'est recopié."
                    : (reprise ? "je reprends l'installation commencée dans " : "j'installe dans ") + dest + " (" + disque.Phrase + ", " + Texte.Taille(Chemins.PlaceLibre(dest)) + " libres)."
                    + (disque.EstDisqueDur ? " Attention : c'est un disque dur ; un SSD est fortement conseillé." : ""));
                finir(2);

                // ---------- 3. Copier ou extraire ----------
                commencer(3);
                Action noter = () => j.Enregistrer(false);
                if (adopte)
                {
                    foreach (FichierJeu f in s.Fichiers)
                    {
                        FichierJeu fait;
                        if (!j.Faits.TryGetValue(f.Cle, out fait) || fait.Taille != f.Taille) j.Noter(new FichierJeu { Chemin = f.Chemin, Taille = f.Taille, ModifieUtc = f.ModifieUtc }, false);
                    }
                    foreach (string cle in j.Faits.Keys.ToList()) if (!s.Fichiers.Any(f => f.Cle == cle)) j.Oublier(cle);
                    r.Copie = new InstallJeu.Bilan { DejaLa = s.Fichiers.Count, OctetsDejaLa = s.Taille };
                    dire(3, "rien à copier : le jeu est déjà à sa place (il n'est ni modifié ni déplacé).");
                }
                else
                {
                    dire(3, s.EstReseau ? "je copie le jeu depuis " + AdresseReseau.Nom(s.Racine) + " ; laisse son launcher ouvert. Chaque fichier est contrôlé, la copie attend pendant une partie sur le PC qui partage et reprend seule après une coupure ; le jeu de ce PC-là n'est que lu."
                        : s.EstArchive ? "j'extrais le jeu de l'archive (tar.exe de Windows) ; ne débranche pas le disque." : "je copie le jeu ; ne débranche pas le disque. L'original n'est que lu.");
                    InstallJeu.Bilan b = s.EstReseau ? InstallJeu.CopierReseau(s, j, noter, suivi, arret) : s.EstArchive ? InstallJeu.ExtraireArchive(s, j, noter, suivi, arret) : InstallJeu.CopierDossier(s, j, noter, suivi, arret);
                    r.Copie = b;
                    j.Enregistrer(true);
                    if (b.Annule) throw new OperationCanceledException();
                    dire(3, "le jeu est copié et contrôlé (empreintes SHA-256) : " + Texte.Taille(b.OctetsEcrits) + " écrits"
                        + (b.OctetsRepris > 0 ? ", " + Texte.Taille(b.OctetsRepris) + " repris d'avant la coupure" : "")
                        + (b.DejaLa > 0 ? ", " + Texte.Pluriel(b.DejaLa, "fichier déjà là", "fichiers déjà là") : "") + "." + (b.Message.Length > 0 ? " " + b.Message : ""));
                }
                finir(3);

                // ---------- 4. Le launcher et HNH build ----------
                commencer(4);
                dire(4, InstallerHnh(o, dest, paquet, s.EstReseau ? s.Reseau : null, suivi, arret));
                finir(4);

                // ---------- 5. Les prérequis ----------
                commencer(5);
                List<string> manques;
                bool vcManque;
                r.Prerequis.AddRange(Prerequis(dest, out manques, out vcManque));
                r.RuntimeVcManque = vcManque;
                if (manques.Count > 0) throw new InstallRefusee("Il manque " + string.Join(" ; ", manques) + ".", vcManque ? ConseilVc : "Suis ce qui est dit, puis clique « Réessayer ».");
                dire(5, "tout est là (" + string.Join(" ; ", r.Prerequis) + ").");
                finir(5);

                // ---------- 6. Les réglages de ce PC ----------
                commencer(6);
                dire(6, Regler(dest));
                finir(6);

                // ---------- 7. Les shaders ----------
                commencer(7);
                dire(7, "ils se préparent une seule fois, à la première partie : elle démarre plus lentement (24 minutes sur le PC principal, plus sur un PC moins puissant), les suivantes non. Rien n'est lancé maintenant.");
                finir(7);

                // ---------- 8. Les raccourcis ----------
                commencer(8);
                r.Raccourcis.AddRange(Raccourcis(o, dest));
                dire(8, string.Join(" ; ", r.Raccourcis) + ".");
                finir(8);

                // ---------- 9. Prêt ----------
                commencer(9);
                j.Etat = "fini";
                j.CodeProtege = "";
                j.Fin = DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss", CultureInfo.InvariantCulture);
                j.Fait(9);
                j.Enregistrer(true);
                EffacerPointeur();
                r.Reussi = true;
                r.Message = HnhBuildLa(dest) ? "Prêt à jouer ! Le jeu et HNH build sont installés dans " + dest + "."
                    : "Le jeu est installé dans " + dest + ", mais pas HNH build : sans lui, le jeu ne se lance pas. " + HnhBuildViendra;
                dire(9, r.Message);
            }
            catch (InstallRefusee e) { Echouer(r, j, e.Message, e.Conseil); }
            catch (OperationCanceledException)
            {
                r.Annule = true;
                r.Message = "Installation arrêtée à l'étape " + r.Etape + " (" + Titres[r.Etape] + ") : elle reprendra où elle en était.";
                r.Conseil = "Clique « Reprendre l'installation » quand tu veux (le même jeu, le même disque).";
                if (j != null) { j.Etat = "arrete"; j.Message = r.Message; j.Conseil = r.Conseil; Sauver(j); }
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException || e is System.Net.Sockets.SocketException)
            {
                Journal.Erreur("Installation, étape " + r.Etape, e);
                Echouer(r, j, "L'étape « " + Titres[r.Etape] + " » s'est arrêtée : " + e.Message, "Clique « Réessayer » : ce qui est fait est gardé. Si ça recommence, ouvre le diagnostic.");
            }
        }

        static void Echouer(ResultatInstallation r, JournalInstallation j, string message, string conseil)
        {
            r.Message = message;
            r.Conseil = conseil ?? "";
            if (j == null) return;
            j.Etat = "echec";
            j.Etapes[r.Etape] = "echec";
            j.Message = message;
            j.Conseil = r.Conseil;
            Sauver(j);
        }

        static void Sauver(JournalInstallation j)
        {
            try { if (Directory.Exists(j.Destination)) { j.Enregistrer(true); EcrirePointeur(j); } }
            catch (Exception e) { Journal.Erreur("Installation : journal non écrit", e); }
        }

        // ---------- 2. Où installer ----------

        static string Destination(OptionsInstallation o, SourceJeu s, long couche, out bool adopte)
        {
            adopte = false;
            string dest = InstallJeu.DossierInstallation(o.Destination);
            if (dest.Length > 0)
            {
                string conseil;
                // (La place se compte plus bas, avec la vraie liste du jeu.)
                string refus = InstallJeu.RefusDossier(dest, 0, out conseil);
                if (refus != null) throw new InstallRefusee(refus, conseil);
                if (s.EstFichiers && Chemins.Memes(Path.Combine(dest, InstallJeu.DossierJeu), s.Racine)) adopte = true;
            }
            else
            {
                // Le dossier « jeu » d'une installation (de cet assistant, de HNH build ou rangée comme sur le
                // PC principal, X:\GTA6-PC\jeu) sur un disque de ce PC : le jeu reste où il est.
                string parent = s.EstFichiers ? Path.GetDirectoryName(s.Racine) : null;
                if (s.Genre == GenreSource.Dossier && parent != null && string.Equals(Path.GetFileName(s.Racine), InstallJeu.DossierJeu, StringComparison.OrdinalIgnoreCase)
                    && !Chemins.Memes(parent, Path.GetPathRoot(parent))
                    && (File.Exists(Path.Combine(parent, JournalInstallation.NomFichier)) || File.Exists(Path.Combine(parent, Appli.NomExe)) || Installation.EstUneInstallation(parent)
                        || Path.GetFileName(parent).StartsWith("GTA6-PC", StringComparison.OrdinalIgnoreCase)))
                {
                    dest = Chemins.Propre(parent);
                    adopte = true;
                }
                else
                {
                    JournalInstallation enCours = EnCours();
                    if (enCours != null && enCours.Identite == s.Identite && Directory.Exists(enCours.Destination)) dest = enCours.Destination;
                    else dest = InstallJeu.ChoisirDestination(s, couche).Dossier;
                }
            }
            if (!adopte)
            {
                string racine = s.EstFichiers ? s.Racine : null;
                if (racine != null && (Dans(dest, racine) || Dans(racine, dest)))
                    throw new InstallRefusee("Le dossier d'installation (« " + dest + " ») et le jeu choisi (« " + racine + " ») sont l'un dans l'autre.", "Choisis un autre dossier d'installation, à côté du jeu et non dedans.");
                if (s.EstArchive && Dans(s.Racine, dest)) throw new InstallRefusee("L'archive choisie est dans le dossier d'installation (« " + dest + " »).", "Range l'archive ailleurs (sur le disque externe, par exemple), ou choisis un autre dossier d'installation.");
            }
            return dest;
        }

        // Vrai si « a » est « b » ou est dedans.
        public static bool Dans(string a, string b)
        {
            string x = Chemins.Propre(a).TrimEnd('\\') + "\\", y = Chemins.Propre(b).TrimEnd('\\') + "\\";
            return x.StartsWith(y, StringComparison.OrdinalIgnoreCase);
        }

        // ---------- 4. Le launcher et HNH build ----------

        static string InstallerHnh(OptionsInstallation o, string dest, string paquet, SourceReseau reseau, Suivi suivi, CancellationToken arret)
        {
            var phrases = new List<string>();
            // a. Le launcher (celui qui tourne : HNH-Setup.exe du pack, ou HNH Launcher.exe), sauf s'il y en a déjà un plus récent.
            string exe = Chemins.Exe;
            string cible = Path.Combine(dest, Appli.NomExe);
            if (Chemins.Memes(exe, cible)) phrases.Add("le launcher est déjà celui de cette installation");
            else
            {
                bool pareil = File.Exists(cible) && new FileInfo(cible).Length == new FileInfo(exe).Length && Hachage.Fichier(cible, null, arret) == Hachage.Fichier(exe, null, arret);
                string vIci = File.Exists(cible) ? Installation.VersionExe(cible) : "", vMoi = Installation.VersionExe(exe);
                if (pareil) phrases.Add("le launcher " + vMoi + " est déjà en place");
                else if (vIci.Length > 0 && Appli.Comparer(vIci, vMoi) > 0) phrases.Add("un launcher plus récent (" + vIci + ") est déjà en place : il est gardé");
                else
                {
                    string tmp = cible + ".tmp-hnh";
                    File.Copy(exe, tmp, true);
                    Natif.Remplacer(tmp, cible);
                    phrases.Add("launcher " + vMoi + " mis en place");
                }
            }
            // b. HNH build : la publication signée, prise sur le PC qui partage quand le jeu en vient (le même partage, aucun
            // jeton GitHub), sinon dans un pack à côté du launcher. La signature et chaque empreinte sont contrôlées.
            string vodka = Path.Combine(dest, PaquetVodka, "VODKA", "vodka.exe");
            ResultatMaj m = null;
            string depuis = "";
            // (1.5.3, décision I : jamais rien d'un autre PC ; ExaminerReseau refuse déjà avant d'en arriver là.)
            if (reseau != null && !EntrePc.Permis) throw new InstallRefusee("HNH build ne vient plus d'un autre PC.", EntrePc.Phrase);
            if (reseau != null)
            {
                for (int coupures = 0; ; coupures++)
                {
                    m = MajDepot.MettreAJour(dest, new DepotPartage(reseau), false, suivi, arret);
                    if (m.Etat == EtatMaj.Installee || m.Etat == EtatMaj.AJour || m.Etat == EtatMaj.Annulee || m.Etat == EtatMaj.Refusee) break;
                    if (m.Message.Contains(DepotPartage.PasDePublication)) break;
                    // (Une partie sur le PC qui partage, ou une coupure : on attend, puis le téléchargement reprend où il en était.)
                    if (coupures < InstallJeu.CoupuresMax && InstallJeu.AttendreSiReseau(reseau, m.Message, suivi, arret)) continue;
                    break;
                }
                depuis = "depuis le PC qui partage";
                if (m.Message.Contains(DepotPartage.PasDePublication) && paquet != null) m = null;   // (le pack, en secours)
                else if (m.Message.Contains(DepotPartage.PasDePublication))
                    throw new InstallRefusee("Le PC qui partage n'a pas encore HNH build à partager (aucune publication signée sur ce PC-là).",
                        "Préviens la personne du PC qui partage : sur ce PC-là, il faut HNH build prêt à partager (launcher ouvert, onglet « Téléchargement »). Puis clique « Réessayer » ici : le jeu déjà copié est gardé.");
            }
            if (m == null)
            {
                // (1.6.1, consigne du joueur du 13 déc.) Sur un PC neuf, HNH build est choisi et vient de GitHub tout seul, juste
                // après le jeu, sans clic de plus : ses contenus « depot » de la release, les runtimes de tiers de leur source officielle.
                if (paquet == null && !File.Exists(vodka) && !EntrePc.Permis && VuePrincipale.MajParGitHub && VuePrincipale.BuildPourPcNeuf)
                {
                    phrases.Add(HnhBuildDepuisGitHub(dest, suivi, arret));
                    return string.Join(" ; ", phrases) + ".";
                }
                if (paquet == null)
                {
                    phrases.Add(File.Exists(vodka) ? "HNH build est déjà là (pas de pack HNH-Setup à côté du launcher)"
                        : EntrePc.Permis ? "pas de pack HNH-Setup à côté du launcher : HNH build viendra par la mise à jour"
                        : "HNH build n'est pas installé. " + HnhBuildViendra.TrimEnd('.'));
                    return string.Join(" ; ", phrases) + ".";
                }
                m = MajDepot.MettreAJour(dest, new DepotDossier(paquet), false, suivi, arret);
                depuis = "depuis le pack";
            }
            switch (m.Etat)
            {
                case EtatMaj.Installee: phrases.Add("HNH build " + m.VersionPubliee + " mis en place " + depuis + " (signature contrôlée, " + Texte.Taille(m.OctetsTelecharges) + " copiés)"); break;
                case EtatMaj.AJour: phrases.Add("HNH build " + m.VersionPubliee + " est déjà en place et conforme"); break;
                case EtatMaj.Annulee: throw new OperationCanceledException();
                default:
                    if (depuis == "depuis le PC qui partage")
                        throw new InstallRefusee("HNH build ne s'est pas installé depuis le PC qui partage : " + m.Message,
                            "Clique « Réessayer » : le jeu déjà copié est gardé. Si ça recommence, préviens la personne du PC qui partage : la publication rangée sur ce PC-là est sans doute abîmée.");
                    // (m2, revue A : seul HNH Launcher.exe est publié sur GitHub, aucun HNH-Setup.zip ; le pack vient du PC principal.)
                    throw new InstallRefusee("HNH build ne s'est pas installé : " + m.Message,
                        "Clique « Réessayer ». Si ça recommence, le pack HNH-Setup posé à côté du launcher est sans doute abîmé : reprends-le" + (EntrePc.Permis ? ", ou installe plutôt depuis le PC qui partage (onglet « Téléchargement »)." : "."));
            }
            if (!File.Exists(vodka)) throw new InstallRefusee("La publication de HNH build (" + depuis + ") ne contient pas VODKA (outil\\vodka\\VODKA\\vodka.exe).",
                depuis == "depuis le PC qui partage"
                    ? "Clique « Réessayer ». Si ça recommence, préviens la personne du PC qui partage : HNH build rangé sur ce PC-là est incomplet."
                    : "Le pack HNH-Setup posé à côté du launcher est incomplet : reprends-le" + (EntrePc.Permis ? ", ou installe plutôt depuis le PC qui partage (onglet « Téléchargement »)." : "."));
            return string.Join(" ; ", phrases) + ".";
        }

        // ---------- 5. Les prérequis (lus, jamais téléchargés ni installés par un agent) ----------

        // Les DLL du runtime Visual C++ que vodka.exe importe (dumpbin /dependents, 12 déc. 2026).
        public static readonly string[] RuntimeVodka = { "msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll" };
        public static Func<int> ReleaseNetEssai;
        public static Func<Version> RuntimeVcEssai;

        // (m2, revue A : HNH build apporte ces fichiers, depuis le PC qui partage ou depuis un pack ; aucun HNH-Setup.zip
        // n'est publié.)
        internal static string ApporteParHnh { get { return "HNH build l'apporte normalement à côté de vodka.exe ; clique « Réessayer » et, si ça recommence, " + (EntrePc.Permis ? "préviens la personne du PC qui partage : HNH build rangé sur ce PC-là est incomplet" : "crée un rapport (onglet « Rapport ») et envoie-le à la personne qui s'occupe de HNH build : HNH build installé ici est sans doute incomplet"); } }

        // (1.7.0, paragraphe 7) Le runtime Visual C++ n'est plus publié par HNH build : celui de Windows, installé depuis le lien
        // officiel de Microsoft (programme d'installation vc_redist.x64.exe de Microsoft, versions 2015 à 2026 ; vérifié le
        // 14 déc. 2026 : aka.ms/vc14 mène à download.visualstudio.microsoft.com). Le launcher n'ouvre ce lien que sur un clic de
        // la personne de ce PC, dans son navigateur ; il ne télécharge ni n'installe rien lui-même. Un PC qui a déjà les trois
        // DLL à côté de notre vodka.exe (publications 1.6.x) les garde : une mise à jour ne les retire pas (MajDepot.GardeSurCePc) ;
        // à côté du vodka.exe officiel de VODKA, compilé avec un Visual C++ plus récent, elles partent (MajDepot.GarderVc).
        public const string LienVcRedist = "https://aka.ms/vc14/vc_redist.x64.exe";
        public const string BoutonVc = "Télécharger le runtime Visual C++ chez Microsoft";
        internal const string ConseilVc = "Le runtime Visual C++ de Microsoft manque sur ce PC. Avec ton accord, le bouton « " + BoutonVc + " » ouvre son lien officiel dans ton navigateur (vc_redist.x64.exe, de Microsoft) : lance-le, installe, puis clique « Réessayer ».";
        static readonly Version VcPlancher = new Version(14, 44);

        // La version du runtime Visual C++ qu'il faut à ce vodka.exe : celle de son éditeur de liens (en-tête PE), au moins 14.44.
        public static Version VcMinimum(string exe)
        {
            try
            {
                using (var f = new FileStream(exe, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
                {
                    var b = new byte[1024];
                    int n = f.Read(b, 0, b.Length);
                    if (n < 0x40) return VcPlancher;
                    int pe = BitConverter.ToInt32(b, 0x3C);
                    if (pe <= 0 || pe + 28 > n || b[pe] != 'P' || b[pe + 1] != 'E') return VcPlancher;
                    var v = new Version(b[pe + 26], b[pe + 27]);
                    return v.Major == 14 && v > VcPlancher ? v : VcPlancher;
                }
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { return VcPlancher; }
        }

        // (1.7.0) Ce qui manque à ce vodka.exe pour démarrer côté Visual C++ : null s'il a ce qu'il lui faut (les trois DLL à côté
        // de lui, ou le runtime de Windows assez récent) ; sinon la phrase (sans conseil).
        public static string ManqueVc(string dossierVodka)
        {
            if (RuntimeVodka.All(n => File.Exists(Path.Combine(dossierVodka, n)))) return null;
            Version min = VcMinimum(Path.Combine(dossierVodka, "vodka.exe"));
            Version vc = RuntimeVcEssai != null ? RuntimeVcEssai() : RuntimeVcWindows();
            if (vc != null && vc >= min) return null;
            return "le runtime Visual C++ de Microsoft, x64, version " + min.Major + "." + min.Minor + " ou plus récente (" + (vc != null ? "ce PC a la " + vc + ", trop ancienne" : "absent de ce PC") + ")";
        }

        public static List<string> Prerequis(string dest, out List<string> manques)
        {
            bool vc;
            return Prerequis(dest, out manques, out vc);
        }

        public static List<string> Prerequis(string dest, out List<string> manques, out bool vcManque)
        {
            vcManque = false;
            var bons = new List<string>();
            manques = new List<string>();
            // Windows 10 ou 11, 64 bits.
            if (!Environment.Is64BitOperatingSystem) manques.Add("Windows 64 bits (ce PC a Windows 32 bits : HNH build ne peut pas y tourner)");
            int build = 0;
            try { using (RegistryKey k = Registry.LocalMachine.OpenSubKey(@"SOFTWARE\Microsoft\Windows NT\CurrentVersion")) int.TryParse(k != null ? k.GetValue("CurrentBuildNumber") as string : null, out build); } catch { }
            if (build > 0 && build < 10240) manques.Add("Windows 10 ou 11 (ce PC a une version plus ancienne)");
            else bons.Add("Windows " + (build >= 22000 ? "11" : "10") + " 64 bits" + (build > 0 ? " (build " + build + ")" : ""));
            // .NET Framework 4.8 (le launcher lui-même).
            int release = ReleaseNetEssai != null ? ReleaseNetEssai() : 0;
            if (ReleaseNetEssai == null)
                try { using (RegistryKey k = Registry.LocalMachine.OpenSubKey(@"SOFTWARE\Microsoft\NET Framework Setup\NDP\v4\Full")) { object v = k != null ? k.GetValue("Release") : null; if (v is int) release = (int)v; } } catch { }
            if (release >= 528040) bons.Add(".NET Framework 4.8");
            else manques.Add(".NET Framework 4.8 (Windows Update l'installe : « Rechercher des mises à jour »)");
            // VODKA : le runtime Visual C++ (à côté de vodka.exe dans le pack, sinon celui de Windows) et le D3D12 Agility SDK.
            string dossierVodka = Path.Combine(dest, PaquetVodka, "VODKA");
            if (!File.Exists(Path.Combine(dossierVodka, "vodka.exe"))) bons.Add("HNH build pas encore là : ses prérequis seront contrôlés à sa mise en place");
            else
            {
                bool aCote = RuntimeVodka.All(n => File.Exists(Path.Combine(dossierVodka, n)));
                Version vc = RuntimeVcEssai != null ? RuntimeVcEssai() : RuntimeVcWindows();
                string manqueVc = ManqueVc(dossierVodka);
                if (aCote) bons.Add("runtime Visual C++ à côté de VODKA");
                else if (manqueVc == null) bons.Add("runtime Visual C++ " + vc + " de Windows");
                else { manques.Add(manqueVc); vcManque = true; }
                if (File.Exists(Path.Combine(dossierVodka, "D3D12", "D3D12Core.dll"))) bons.Add("DirectX 12 Agility SDK");
                else manques.Add("DirectX 12 Agility SDK (outil\\vodka\\VODKA\\D3D12\\D3D12Core.dll) : " + ApporteParHnh);
                bons.Add("DirectStorage inutile (vodka.exe ne l'utilise pas)");
            }
            return bons;
        }

        internal static Version RuntimeVcWindows()
        {
            try
            {
                using (RegistryKey k = RegistryKey.OpenBaseKey(RegistryHive.LocalMachine, RegistryView.Registry64).OpenSubKey(@"SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64"))
                {
                    if (k == null || !(k.GetValue("Installed") is int) || (int)k.GetValue("Installed") != 1) return null;
                    return new Version((int)k.GetValue("Major"), (int)k.GetValue("Minor"), (int)k.GetValue("Bld"));
                }
            }
            catch { return null; }
        }

        // ---------- 6. Les réglages de ce PC ----------

        static string Regler(string dest)
        {
            var phrases = new List<string>();
            string jeu = Path.Combine(dest, InstallJeu.DossierJeu);
            string paquet = Path.Combine(dest, PaquetVodka);
            if (Directory.Exists(Path.Combine(paquet, "VODKA")))
            {
                // game-dir.txt : le dossier du jeu, pour VODKA (une ligne ; UTF-8 sans marque, comme le lit le launcher).
                string f = Path.Combine(paquet, "game-dir.txt");
                string avant = File.Exists(f) ? File.ReadAllText(f, Encoding.UTF8).Trim().Trim('\uFEFF') : null;
                if (!string.Equals(avant, jeu, StringComparison.OrdinalIgnoreCase))
                {
                    Publication.EcrireAtomique(f, new UTF8Encoding(false).GetBytes(jeu + "\r\n"));
                    phrases.Add("VODKA sait où est le jeu (" + jeu + ")");
                }
                else phrases.Add("VODKA savait déjà où est le jeu");
                // hnh-pc.ini : la console vue par le jeu et les fils de rendu de CE PC, d'après son matériel (revue 37, 3.6).
                Diagnostic materiel = null;
                try { phrases.Add(ProfilPc.Ecrire(paquet, () => materiel = Materiel(() => Diagnostiquer.Faire(dest)))); }
                catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { phrases.Add("profil de ce PC non écrit (" + e.Message + ") : VODKA prendra celui du PC principal"); }
                Func<string, string> depart = ReglagesDeDepart;
                if (depart != null) { string p = depart(paquet); if (!string.IsNullOrEmpty(p)) phrases.Add(p); }
                // (1.5.1, revue B, 2.4 : le crochet n'est branché nulle part. Le premier settings.ini d'un PC est celui
                // que « Continuer ma partie » écrit s'il n'y en a pas : celui du banc, le même pour tous les PC.)
                // (1.7.1) Avec l'image de la config de ce PC (ConfigPc.PoserImage, au premier lancement).
                else
                {
                    ImageVodka im = materiel != null ? ConfigPc.De(materiel).Image : null;
                    phrases.Add(im != null ? "réglages du jeu : ceux de départ au premier lancement, avec l'image conseillée pour ce PC (" + im.Nom + "), à changer dans « Réglages du jeu »"
                        : "réglages du jeu : ceux de départ, les mêmes sur tous nos PC (2K DLSS Qualité), au premier lancement, à changer dans « Réglages du jeu »");
                }
            }
            // Ce launcher : cette installation est la sienne (chaque PC garde ses propres réglages).
            ReglagesAppli rg = ReglagesAppli.Charger();
            if (!Chemins.Memes(rg.Installation, dest)) { rg.Installation = dest; rg.Enregistrer(); }
            phrases.Add("le launcher retient cette installation");
            return string.Join(" ; ", phrases) + ".";
        }

        // (1.6.1) Un autre build VODKA téléchargé à côté de HNH build (« VODKA », outil\vodka-officiel) : le dossier du jeu et le
        // profil de ce PC, comme pour HNH build. Rien d'autre : ni la partie, ni les touches, ni les réglages des autres builds.
        public static string ReglerAutreBuild(string dest, string paquet)
        {
            var phrases = new List<string>();
            string jeu = Path.Combine(dest, InstallJeu.DossierJeu);
            Publication.EcrireAtomique(Path.Combine(paquet, "game-dir.txt"), new UTF8Encoding(false).GetBytes(jeu + "\r\n"));
            phrases.Add("il sait où est le jeu");
            try { phrases.Add(ProfilPc.Ecrire(paquet, () => Materiel(() => Diagnostiquer.Faire(dest)))); }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { phrases.Add("profil de ce PC non écrit (" + e.Message + ")"); }
            return string.Join(" ; ", phrases);
        }

        // (1.6.2, correctif) game-dir.txt : une ligne qui dit où est le jeu, propre à chaque PC, jamais publiée (ParPc,
        // Publication). Seuls Regler (étape 6) et ReglerAutreBuild l'écrivaient : HNH build arrivé de GitHub après le jeu
        // (onglet « Télécharger le build », installation arrêtée avant l'étape 6, PC installé avant la 1.6.1) restait sans
        // lui, et le jeu ne se lançait pas (« Il manque : game-dir.txt. »). La seule réparation : s'il manque dans ce paquet,
        // et seulement si le jeu est là (<installation>\jeu\game_scarlett_master.exe), il est écrit comme Regler l'écrit
        // (le dossier du jeu, CRLF, UTF-8 sans marque). Un game-dir.txt qui existe n'est jamais remplacé ; sans le jeu, rien
        // n'est écrit (« Il manque » reste). null : rien d'écrit ; sinon la phrase.
        public const string NomDossierJeu = "game-dir.txt";
        public const string ExeDuJeu = "game_scarlett_master.exe";

        public static string ReparerDossierJeu(string installation, string paquet)
        {
            if (string.IsNullOrEmpty(installation) || string.IsNullOrEmpty(paquet)) return null;
            try
            {
                string f = Path.Combine(paquet, NomDossierJeu);
                if (!Directory.Exists(paquet) || File.Exists(f) || Directory.Exists(f)) return null;
                string jeu = Path.Combine(installation, InstallJeu.DossierJeu);
                if (!File.Exists(Path.Combine(jeu, ExeDuJeu))) return null;
                Publication.EcrireAtomique(f, new UTF8Encoding(false).GetBytes(jeu + "\r\n"));
                Journal.Info("game-dir.txt manquait dans « " + paquet + " » : écrit, le jeu est dans « " + jeu + " ».");
                return "il sait où est le jeu (" + jeu + ")";
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException || e is ArgumentException || e is NotSupportedException)
            {
                Journal.Alerte("game-dir.txt manque dans « " + paquet + " » et n'a pas pu être écrit : " + e.Message);
                return null;
            }
        }

        // (1.6.2, correctif) Juste après chaque installation réussie de HNH build depuis GitHub, quel que soit le chemin
        // (TelechargementBuild : onglet « Télécharger le build », installation en un clic, « Mettre à jour le build ») :
        // game-dir.txt s'il manque (ReparerDossierJeu), et le profil de ce PC (hnh-pc.ini) s'il manque, comme
        // ReglerAutreBuild. Rien sans le dossier VODKA du paquet. null : rien d'écrit ; sinon les phrases.
        internal static string ReglerApresBuild(string installation, string paquet)
        {
            if (string.IsNullOrEmpty(installation) || string.IsNullOrEmpty(paquet) || !Directory.Exists(Path.Combine(paquet, "VODKA"))) return null;
            var phrases = new List<string>();
            string jeu = ReparerDossierJeu(installation, paquet);
            if (jeu != null) phrases.Add(jeu);
            if (!File.Exists(Path.Combine(paquet, ProfilPc.NomFichier)))
            {
                try { phrases.Add(ProfilPc.Ecrire(paquet, () => Materiel(() => Diagnostiquer.Faire(installation)))); }
                catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { phrases.Add("profil de ce PC non écrit (" + e.Message + ")"); }
            }
            return phrases.Count > 0 ? string.Join(" ; ", phrases) : null;
        }

        // ---------- Le matériel de ce PC ----------

        // (Un essai le remplace par celui d'un autre PC : jamais celui du PC qui fait l'essai.)
        internal static Func<Diagnostic> MaterielEssai;

        static Diagnostic Materiel(Func<Diagnostic> lire)
        {
            Func<Diagnostic> essai = MaterielEssai;
            return essai != null ? essai() : lire();
        }

        // VODKA n'est réglé et essayé que sur les cartes NVIDIA. Sources (outil\code-vodka, VODKA 0.6.3) : son
        // lanceur, launcher\src-tauri\src\pcsetup.rs, check_gpu (NVIDIA : bon ; AMD : « tuned and tested on
        // NVIDIA only; AMD cards often crash in the shader compiler » ; autre : « tuned and tested on NVIDIA
        // only »). Le jeu lui-même exige en plus Direct3D 12 niveau 12_0 (crates\larp-gpu\src\host.rs, 1787),
        // les barrières améliorées (host.rs, enhanced_barriers) et les shaders 6.6
        // (crates\larp-shader\src\emit\host.rs, 120) : VODKA le dit lui-même au lancement ; ici, le fabricant.
        // null : une carte NVIDIA.
        internal static string RefusCarte(Diagnostic d, out string conseil)
        {
            conseil = "";
            CarteGraphique c = d.Choisie ?? d.Cartes.FirstOrDefault(x => x.Materielle) ?? d.Cartes.FirstOrDefault();
            if (c != null && c.Fabricant == "nvidia") return null;
            if (d.Cartes.Any(x => x.Fabricant == "nvidia")) return null;   // (une NVIDIA à côté d'une autre carte)
            string nom = c != null && c.Nom.Length > 0 ? c.Nom : "";
            conseil = (c != null && c.Fabricant == "amd" ? "Sur les cartes AMD, VODKA plante souvent quand il traduit les shaders du jeu : c'est ce que dit son propre lanceur. " : "")
                + "Rien n'a été copié. Pour essayer quand même, clique « Installer quand même » : la copie prendra environ 220 Go.";
            return (nom.Length > 0 ? "Ce PC n'a pas de carte graphique NVIDIA (sa carte : " + nom + ")." : "Le launcher n'a pas trouvé de carte graphique NVIDIA sur ce PC.")
                + " VODKA, la version du jeu de HNH build, n'est réglée et essayée que sur les cartes NVIDIA : sans elle, le jeu risque de ne pas marcher, et les 220 Go copiés pour rien.";
        }

        // ---------- 6 bis. Le profil de ce PC pour VODKA (hnh-pc.ini) ----------

        // À côté de game-dir.txt. Lu par le launcher (les fils de rendu, passés au jeu par -Reglages) ; lu par
        // VODKA\launch-banc.ps1 quand celui-ci sera remplacé (la console : celui d'aujourd'hui donne toujours
        // « series-x » ; revue B, 2.4). Écrit ici d'après le matériel ; jamais partagé ni publié. Sans ce fichier (le
        // PC principal, où rien ne l'écrit) : Series X et 8 fils, son profil verrouillé.
        internal static class ProfilPc
        {
            public const string NomFichier = "hnh-pc.ini";
            // Les règles de leur lanceur (outil\code-vodka, VODKA 0.6.3) : console « series-x » ou « series-s »
            // seulement (launcher\src-tauri\src\config.rs, 286), Series S conseillée sous 11 Go de carte graphique
            // (pcsetup.rs, recommended_preset ; carte inconnue : series-s, leur défaut, config.rs, 78) ; de 5 à 8
            // fils de rendu, 8 par défaut (config.rs, 90 et 337).
            public const long VramSeriesX = 11L << 30;

            public static string Console(long vram) { return vram >= VramSeriesX ? "series-x" : "series-s"; }

            // Un fil de rendu par cœur rapide (ou par cœur), de 5 à 8.
            public static int Fils(int coeurs, int rapides)
            {
                int n = rapides > 0 ? rapides : coeurs > 0 ? coeurs : Environment.ProcessorCount / 2;
                return Math.Max(5, Math.Min(8, n));
            }

            // Le profil écrit (hnh-pc.ini du paquet) : les fils de rendu (« 5 » à « 8 »), ou null sans fichier
            // ni ligne valable ; « console » : series-x, series-s, ou null. Mêmes règles que la nouvelle
            // VODKA\launch-banc.ps1 (une ligne mal écrite est laissée : la valeur par défaut reste).
            public static string Lire(string paquet, out string console)
            {
                console = null;
                string fils = null;
                try
                {
                    string f = Path.Combine(paquet, NomFichier);
                    if (!File.Exists(f)) return null;
                    foreach (string l in File.ReadAllLines(f, Encoding.ASCII))
                    {
                        var m = System.Text.RegularExpressions.Regex.Match(l, @"^\s*console\s*=\s*(series-x|series-s)\s*$", System.Text.RegularExpressions.RegexOptions.IgnoreCase | System.Text.RegularExpressions.RegexOptions.CultureInvariant);
                        if (m.Success) { console = m.Groups[1].Value.ToLowerInvariant(); continue; }
                        m = System.Text.RegularExpressions.Regex.Match(l, @"^\s*subrender_workers\s*=\s*([5-8])\s*$", System.Text.RegularExpressions.RegexOptions.IgnoreCase | System.Text.RegularExpressions.RegexOptions.CultureInvariant);
                        if (m.Success) fils = m.Groups[1].Value;
                    }
                }
                catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { console = null; return null; }
                return fils;
            }

            public static string Ecrire(string paquet, Func<Diagnostic> lire)
            {
                Diagnostic d = lire();
                long vram = d.Choisie != null ? d.Choisie.MemoireDediee : 0;
                string console = Console(vram);
                int fils = Fils(d.Coeurs, d.CoeursRapides);
                // (1.7.1) La config de ce PC (ConfigPc : la carte par DXGI, la RAM ; configs.md, paragraphe 4).
                ConfigPc cfg = ConfigPc.De(d);
                string materiel = d.Coeurs + " coeurs (" + d.CoeursRapides + " rapides), " + (d.RamInstallee >> 30) + " Go de memoire, carte graphique " + (vram >> 30) + " Go";
                string texte = "# HNH build : reglages de VODKA propres a ce PC, ecrits par le launcher d'apres son materiel.\r\n"
                    + "# Jamais partages ni publies. subrender_workers : passe au jeu par le launcher (-Reglages).\r\n"
                    + "# console : pour plus tard (seul un launch-banc.ps1 qui lit ce fichier la donne au jeu ; sinon series-x).\r\n"
                    + "# Materiel lu : " + materiel + ".\r\n"
                    + "console=" + console + "\r\n"
                    + "subrender_workers=" + fils.ToString(CultureInfo.InvariantCulture) + "\r\n"
                    + LignesConfig(cfg);
                Publication.EcrireAtomique(Path.Combine(paquet, NomFichier), Encoding.ASCII.GetBytes(texte));
                // (1.5.1, revue B, 2.4) Ce que l'écran annonce : la console que le jeu recevra vraiment, lue dans
                // launch-banc.ps1 comme la page Lancement (PaquetVodka.Console) ; les fils, eux, passent toujours.
                string recue = new PaquetVodka { Dossier = paquet }.Console();
                string selon = ", d'après son matériel (" + (d.RamInstallee >> 30) + " Go de mémoire, carte de " + (vram >> 30) + " Go, " + d.Coeurs + " cœurs)"
                    + (cfg.Connue ? " ; config " + cfg.NomNiveau + " (" + cfg.Image.Nom + (cfg.NomsPrereglages().Count > 0 ? ", préréglages " + string.Join(" et ", cfg.NomsPrereglages()) : "") + ")" : "");
                if (recue == console) return "ce PC jouera avec le profil " + NomConsole(console) + " et " + fils + " fils de rendu" + selon;
                if (recue.Length == 0) return "profil " + NomConsole(console) + " et " + fils + " fils de rendu notés pour ce PC" + selon;
                return "profil " + NomConsole(console) + " noté pour ce PC, pour plus tard : le jeu reçoit encore la " + NomConsole(recue) + " ; " + fils + " fils de rendu" + selon;
            }

            // (1.7.1) Les lignes de la config (configs.md, paragraphe 4) : prereglage= (grosse, moyenne, basse, sous-basse,
            // inconnue), image= (la clé de son image, vide sans image), mode_ram= (16go ou normal). Lues par personne d'autre
            // que le launcher pour l'instant ; ProfilPc.Lire les laisse.
            public static string LignesConfig(ConfigPc c)
            {
                return "# prereglage, image, mode_ram : la config de ce PC (GROSSE, MOYENNE, BASSE), son image et le mode 16 Go.\r\n"
                    + "prereglage=" + c.Niveau + "\r\n" + "image=" + c.CleImage + "\r\n" + "mode_ram=" + c.ModeRam + "\r\n";
            }

            static readonly System.Text.RegularExpressions.Regex LigneConfig = new System.Text.RegularExpressions.Regex(@"^\s*(prereglage|image|mode_ram)\s*=", System.Text.RegularExpressions.RegexOptions.IgnoreCase | System.Text.RegularExpressions.RegexOptions.CultureInvariant);

            // (1.7.1) Au lancement, sans banc : les lignes de la config de hnh-pc.ini tenues à jour (un PC installé avant la
            // 1.7.1 les reçoit ; une carte changée change la config). Seulement si le fichier existe (jamais sur le PC
            // principal, où rien ne l'écrit) ; le reste du fichier ne change pas. true : écrit.
            public static bool NoterConfig(string paquet, ConfigPc c)
            {
                if (c == null || string.IsNullOrEmpty(paquet)) return false;
                try
                {
                    string f = Path.Combine(paquet, NomFichier);
                    if (!File.Exists(f)) return false;
                    string avant = File.ReadAllText(f, Encoding.ASCII);
                    var garde = avant.Replace("\r\n", "\n").Split('\n').Where(l => l.Length > 0 && !LigneConfig.IsMatch(l) && !l.StartsWith("# prereglage, image, mode_ram", StringComparison.Ordinal));
                    string apres = string.Join("\r\n", garde) + "\r\n" + LignesConfig(c);
                    if (apres == avant) return false;
                    Publication.EcrireAtomique(f, Encoding.ASCII.GetBytes(apres));
                    Journal.Info(NomFichier + " : config de ce PC notée (" + c.Niveau + ", image « " + c.CleImage + " », mode_ram " + c.ModeRam + ") dans « " + paquet + " ».");
                    return true;
                }
                catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { Journal.Alerte(NomFichier + " : config de ce PC non notée : " + e.Message); return false; }
            }

            public static string NomConsole(string console)
            {
                return console == "series-x" ? "Series X" : console == "series-s" ? "Series S" : "console « " + console + " »";
            }
        }

        // ---------- 8. Les raccourcis ----------

        public const string NomRaccourci = "HNH Launcher.lnk";

        // « GTA 6 » ouvre le launcher, qui lance la partie (--jouer) ; « HNH Launcher » ouvre le launcher.
        // Leurs icônes sont faites sur ce PC à partir du jeu (IconesJeu) ; sans elles, celle du launcher.
        public const string NomRaccourciJeu = "GTA 6.lnk";
        public const string ArgumentJouer = "--jouer";

        internal static List<string> Raccourcis(OptionsInstallation o, string dest)
        {
            var l = new List<string>();
            string exe = Path.Combine(dest, Appli.NomExe);
            bool faites;
            l.Add(IconesJeu.Fabriquer(dest, out faites));
            string icoJeu = IconesJeu.Chemin(dest, IconesJeu.Jeu), icoHnh = IconesJeu.Chemin(dest, IconesJeu.Launcher);
            var liste = new[]
            {
                Tuple.Create(NomRaccourciJeu, "GTA 6", ArgumentJouer, File.Exists(icoJeu) ? icoJeu : null, "GTA 6 avec HNH build : ouvre le launcher et lance la partie"),
                Tuple.Create(NomRaccourci, "HNH Launcher", (string)null, File.Exists(icoHnh) ? icoHnh : null, "HNH build : installer, régler et lancer le jeu")
            };
            // (Pendant un essai, seulement dans les dossiers donnés : jamais le vrai bureau ni le vrai menu Démarrer.)
            bool essai = Chemins.DonneesDetournees;
            string bureau = o.Bureau ?? (essai ? null : Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory));
            string menu = o.MenuDemarrer ?? (essai ? null : Environment.GetFolderPath(Environment.SpecialFolder.Programs));
            foreach (var cible in new[] { Tuple.Create("bureau", bureau), Tuple.Create("menu Démarrer", menu) })
            {
                string ou = cible.Item1 == "bureau" ? "sur le bureau" : "dans le menu Démarrer";
                if (string.IsNullOrEmpty(cible.Item2)) { l.Add("pas de raccourci " + ou + " (essai)"); continue; }
                foreach (var r in liste)
                {
                    string lnk = Path.Combine(cible.Item2, r.Item1);
                    try
                    {
                        if (File.Exists(lnk))
                        {
                            // (Un raccourci qui mène à un autre programme qui existe est gardé ; un raccourci mort, vers un
                            // launcher qui n'est plus là, est refait.)
                            string vers = Raccourci.Cible(lnk);
                            if (!Chemins.Memes(vers, exe) && !string.IsNullOrEmpty(vers) && File.Exists(vers)) { l.Add("le raccourci « " + r.Item2 + " » " + ou + " mène ailleurs (" + vers + ") : il est gardé tel quel"); continue; }
                        }
                        Directory.CreateDirectory(cible.Item2);
                        Raccourci.Creer(lnk, exe, dest, r.Item5, r.Item3, r.Item4);
                        l.Add("raccourci « " + r.Item2 + " » " + ou);
                    }
                    catch (Exception e) when (e is IOException || e is UnauthorizedAccessException || e is COMException)
                    {
                        Journal.Erreur("Raccourci " + lnk, e);
                        l.Add("raccourci « " + r.Item2 + " » " + ou + " non créé (" + e.Message + ")");
                    }
                }
            }
            return l;
        }
    }

    // Un raccourci de Windows (.lnk), par l'objet ShellLink de Windows (aucun programme lancé).
    static class Raccourci
    {
        [ComImport, Guid("00021401-0000-0000-C000-000000000046")]
        class ShellLink { }

        [ComImport, InterfaceType(ComInterfaceType.InterfaceIsIUnknown), Guid("000214F9-0000-0000-C000-000000000046")]
        interface IShellLinkW
        {
            void GetPath([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszFile, int cch, IntPtr pfd, uint fFlags);
            void GetIDList(out IntPtr ppidl);
            void SetIDList(IntPtr pidl);
            void GetDescription([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszName, int cch);
            void SetDescription([MarshalAs(UnmanagedType.LPWStr)] string pszName);
            void GetWorkingDirectory([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszDir, int cch);
            void SetWorkingDirectory([MarshalAs(UnmanagedType.LPWStr)] string pszDir);
            void GetArguments([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszArgs, int cch);
            void SetArguments([MarshalAs(UnmanagedType.LPWStr)] string pszArgs);
            void GetHotkey(out short pwHotkey);
            void SetHotkey(short wHotkey);
            void GetShowCmd(out int piShowCmd);
            void SetShowCmd(int iShowCmd);
            void GetIconLocation([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszIconPath, int cch, out int piIcon);
            void SetIconLocation([MarshalAs(UnmanagedType.LPWStr)] string pszIconPath, int iIcon);
            void SetRelativePath([MarshalAs(UnmanagedType.LPWStr)] string pszPathRel, int dwReserved);
            void Resolve(IntPtr hwnd, int fFlags);
            void SetPath([MarshalAs(UnmanagedType.LPWStr)] string pszFile);
        }

        public static void Creer(string lnk, string cible, string dossier, string description, string arguments = null, string icone = null)
        {
            object o = new ShellLink();
            try
            {
                var l = (IShellLinkW)o;
                l.SetPath(cible);
                l.SetWorkingDirectory(dossier);
                l.SetDescription(description);
                if (!string.IsNullOrEmpty(arguments)) l.SetArguments(arguments);
                l.SetIconLocation(string.IsNullOrEmpty(icone) ? cible : icone, 0);
                string tmp = lnk + ".tmp-hnh.lnk";
                ((IPersistFile)o).Save(tmp, true);
                Natif.Remplacer(tmp, lnk);
            }
            finally { Marshal.FinalReleaseComObject(o); }
        }

        // Le programme vers lequel mène un raccourci (sans le résoudre : rien n'est cherché ni lancé).
        public static string Cible(string lnk)
        {
            object o = new ShellLink();
            try
            {
                ((IPersistFile)o).Load(lnk, 0);
                var sb = new StringBuilder(1024);
                ((IShellLinkW)o).GetPath(sb, sb.Capacity, IntPtr.Zero, 0x4 /* SLGP_RAWPATH */);
                return sb.ToString();
            }
            finally { Marshal.FinalReleaseComObject(o); }
        }

        // Les arguments et l'icône d'un raccourci (lus seulement).
        public static void Details(string lnk, out string arguments, out string icone)
        {
            object o = new ShellLink();
            try
            {
                ((IPersistFile)o).Load(lnk, 0);
                var sb = new StringBuilder(1024);
                ((IShellLinkW)o).GetArguments(sb, sb.Capacity);
                arguments = sb.ToString();
                sb = new StringBuilder(1024);
                int n;
                ((IShellLinkW)o).GetIconLocation(sb, sb.Capacity, out n);
                icone = sb.ToString();
            }
            finally { Marshal.FinalReleaseComObject(o); }
        }
    }
}
