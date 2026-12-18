// HNH Launcher 1.6.0 : le bouton « Télécharger le build » (exigence 6.8 ; plan 1.6.0, A.2 et A.9).
// L'interface promise à la fenêtre (états, progression, erreurs, méthodes) : journal\atelier\launcher-1.6.0-interface.md.
//
// Décisions H et I du plan (13 déc. 2026, 02 h 40 et 02 h 55) : le build (tout sauf le jeu) ne vient que de GitHub
// (et les runtimes de tiers de leur source officielle) ; aucun PC ne donne rien à un autre, même en secours. Les
// fichiers tirés du jeu ne viennent jamais par une mise à jour : ils viennent avec le jeu (disque ou archive).
//
// Executer, dans l'ordre :
//  1. la dernière publication, sur GitHub : sans compte, puis avec la connexion de ce PC ; la signature
//     HNH-Publication est contrôlée avant tout (MajDepot.Verifier) ;
//  2. le plan : seulement ce qui manque ou a changé (SHA-256) ; les fichiers tirés du jeu (« source: partage ») n'en
//     font jamais partie : ils attendent l'installation du jeu (FichiersDuPartageEnAttente) ; un runtime officiel qui
//     manque sur un PC déjà installé non plus (plan H6 : pas un cas de mise à jour ; RuntimesEnAttente, et « Vérifier
//     les fichiers » le reprend à sa source officielle) ; un runtime que la publication ajoute ou change, si ;
//  3. les contenus, 4 à la fois : les nôtres depuis la release, les runtimes de tiers depuis leur source officielle
//     (SourcesOfficielles). Chacun reprend au même octet après une coupure (« .partiel »), est contrôlé (SHA-256,
//     puis Authenticode s'il le faut) et ne prend son nom (son empreinte) qu'ensuite ; un contenu abîmé est
//     retéléchargé seul, 3 fois au plus ;
//  4. la mise en place journalisée de MajDepot (2 versions gardées pour revenir en arrière), jamais pendant une partie ;
//  5. le launcher en dernier : posé tel quel s'il n'est pas celui qui tourne, sinon par hnh-maj.exe (MajLanceur).
// Pendant une partie, tout s'arrête (les morceaux reçus sont gardés) et reprend à la fin. Le jeu n'est jamais
// téléchargé ni touché ; les réglages de chaque PC ne sont jamais dans une publication (Classement, ParPc).
using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading;
using System.Threading.Tasks;

namespace Hnh
{
    enum EtapeBuild
    {
        Inconnu, Verification, RienInstalle, MiseAJourDisponible, AJour, Telechargement, EnPause, PauseJeu,
        ConnexionCoupee, LimiteGitHub, Installation, ConnexionRequise, CodeAffiche, BuildInstalleJeuAbsent,
        LauncherAMettreAJour, Injoignable, Echec
    }

    enum ErreurBuild
    {
        Aucune, Injoignable, Reseau, FichierAbime, SignatureRefusee, PlaceDisque, Disque, MiseEnPlace, Occupe,
        ConnexionRequise, JetonRefuse, PasInvite, SansPublication, ConnexionCode, Autre
    }

    // Ce que la fenêtre affiche (un instantané : chaque changement en fait un nouveau).
    sealed class EtatBuild
    {
        public EtapeBuild Etape = EtapeBuild.Inconnu;
        public ErreurBuild Erreur = ErreurBuild.Aucune;
        public string Message = "";
        public string Detail = "";
        public string VersionInstallee = "";
        public string VersionPubliee = "";
        public long OctetsAFaire;
        public int ContenusAFaire;
        public string Source = "";
        public bool JeuPresent;
        public int FichiersDuPartageEnAttente;
        public int FichiersDuPartageAbimes;     // (1.6.1) parmi eux, ceux qui sont là mais faux
        public int RuntimesEnAttente;              // runtimes officiels qui manquent sur ce PC (« Vérifier les fichiers » les reprend)
        public bool LauncherEnAttente;
        public string VersionLauncher = "";
        public bool RetourPossible;
        public string VersionPrecedente = "";
        public DateTime ProchainEssai = DateTime.MinValue;
        public int Tentative;
        public CodeGitHub Code;

        public EtatBuild Copie() { return (EtatBuild)MemberwiseClone(); }
        public override string ToString() { return Etape + (Erreur != ErreurBuild.Aucune ? " (" + Erreur + ")" : "") + " : " + Message; }
    }

    sealed class OptionsBuild
    {
        public string Racine;                      // le dossier d'installation
        public string Depot = DepotGitHub.DepotParDefaut;
        public AdressesGitHub Adresses;            // null : GitHub
        public int Paralleles = 4;
        public int BudgetVerificationMs = DepotGitHub.BudgetDemarrageMs;
        public int CoupureMaxMinutes = 15;
        public ReglagesAppli Reglages;             // (facultatif) pour noter la mise à jour du launcher, comme MajLanceur.Lancer
        public bool BuildPourPcNeuf;               // (1.6.1) le build sur un PC sans publication installée ; false : refusé (revue de la 1.6.0, B1)
        public string Build = "";                  // (1.6.1) « » : HNH build ; « vodka », « avant » : sa publication (Builds), dans sa racine
        public string RacineJeu;                   // (1.6.1) l'installation où est le jeu (null : Racine)

        // Essais seulement.
        public ISourceDepot Source;                // à la place du dépôt GitHub
        public Func<bool> JeuEnCours;              // à la place de MajDepot.JeuEnCours
        public double EchelleAttentes = 1.0;       // raccourcit les attentes (reprises, partie en cours)
        public int CoupureMaxSecondes;             // remplace CoupureMaxMinutes si > 0
        public Func<string> LireJeton;
        public Action OublierJeton;
        public Func<string, string> EnregistrerJeton;
    }

    // Un contenu (ou une archive officielle) à faire venir.
    sealed class ElementBuild
    {
        public RouteBuild Route;
        public string Sha;                         // son nom dans maj-hnh\telechargement
        public string Nom;                         // ce qu'on montre (le chemin dans l'installation)
        public long Taille;                        // -1 : inconnue (archive sans taille annoncée)
        public string Url;                         // source officielle
        public string Signataire;                  // Authenticode attendu (null : aucun)
        public List<FichierPublie> Entrees;        // archive officielle : les entrées à en sortir
        public int Abimes, Coupures;
        public long Comptes;                       // octets comptés dans le Suivi par cet appel (retirés s'il arrive abîmé)
        public volatile bool Fini;
        public string Derniere = "";
    }

    enum RouteBuild { Source, Officiel }

    // Une signature Authenticode refusée : jamais retentée (l'empreinte était bonne, c'est la publication qui est fausse).
    sealed class AuthenticodeRefuse : Exception
    {
        public AuthenticodeRefuse(string message) : base(message) { }
    }

    sealed class TelechargementBuild
    {
        public const int EssaisAbime = 3;
        static readonly int[] reprises = { 2, 4, 8, 16, 30 };

        readonly OptionsBuild o;
        readonly string racine;
        readonly object verrouEtat = new object();
        EtatBuild etat = new EtatBuild();
        int occupe;
        FichierPublie launcherAttendu;

        public event Action<EtatBuild> Change;

        public TelechargementBuild(OptionsBuild options)
        {
            if (options == null || string.IsNullOrWhiteSpace(options.Racine)) throw new ArgumentException("dossier d'installation absent");
            o = options;
            racine = Chemins.Propre(options.Racine);
        }

        public EtatBuild Etat { get { lock (verrouEtat) return etat.Copie(); } }
        public string Racine { get { return racine; } }
        public static bool ConnexionParCodeDisponible { get { return ConnexionGitHub.Disponible; } }

        // ---------- L'état ----------

        EtatBuild Publier(EtatBuild e)
        {
            EtatBuild copie;
            lock (verrouEtat) { etat = e.Copie(); copie = etat.Copie(); }
            Action<EtatBuild> c = Change;
            if (c != null) { try { c(copie); } catch (Exception x) { Journal.Erreur("Affichage de l'état du build", x); } }
            return copie;
        }

        EtatBuild Changer(EtapeBuild etape, string message, Action<EtatBuild> plus = null)
        {
            EtatBuild e;
            lock (verrouEtat) e = etat.Copie();
            e.Etape = etape;
            e.Erreur = ErreurBuild.Aucune;
            e.Message = message ?? "";
            e.Detail = "";
            e.ProchainEssai = DateTime.MinValue;
            if (plus != null) plus(e);
            return Publier(e);
        }

        EtatBuild Echec(ErreurBuild erreur, string message, string detail = "")
        {
            Journal.Alerte("Téléchargement du build : " + erreur + " ; " + message + (detail.Length > 0 ? " (" + detail + ")" : ""));
            EtatBuild e;
            lock (verrouEtat) e = etat.Copie();
            e.Etape = EtapeBuild.Echec;
            e.Erreur = erreur;
            e.Message = message;
            e.Detail = detail ?? "";
            e.ProchainEssai = DateTime.MinValue;
            return e;
        }

        bool JeuTourne()
        {
            try { return o.JeuEnCours != null ? o.JeuEnCours() : MajDepot.JeuEnCours(); }
            catch { return false; }
        }

        bool JeuPresent() { return File.Exists(Path.Combine(string.IsNullOrEmpty(o.RacineJeu) ? racine : Chemins.Propre(o.RacineJeu), InstallJeu.DossierJeu, InstallJeu.NomConfig)); }

        int Ms(double secondes) { return (int)Math.Max(1, Math.Min(int.MaxValue, secondes * 1000 * Math.Max(0.0001, o.EchelleAttentes))); }

        TimeSpan CoupureMax { get { return o.CoupureMaxSecondes > 0 ? TimeSpan.FromSeconds(o.CoupureMaxSecondes) : TimeSpan.FromMinutes(Math.Max(1, o.CoupureMaxMinutes)); } }

        // Ce qui ne dépend pas de la source : versions en place, jeu, retour arrière.
        EtatBuild Base(ResultatMaj r)
        {
            EtatBuild e;
            lock (verrouEtat) e = etat.Copie();
            e.Erreur = ErreurBuild.Aucune;
            e.Detail = "";
            e.Code = null;
            e.ProchainEssai = DateTime.MinValue;
            e.OctetsAFaire = 0;
            e.ContenusAFaire = 0;
            e.FichiersDuPartageEnAttente = 0;
            e.RuntimesEnAttente = 0;
            e.JeuPresent = JeuPresent();
            PublicationLocale inst = MajDepot.Installee(racine);
            e.VersionInstallee = inst != null ? inst.M.Version : (r != null ? r.VersionInstallee : "");
            if (r != null && r.VersionPubliee.Length > 0) e.VersionPubliee = r.VersionPubliee;
            string precedente;
            e.RetourPossible = RetourGarde(inst, out precedente);
            e.VersionPrecedente = precedente;
            e.LauncherEnAttente = launcherAttendu != null;
            return e;
        }

        bool RetourGarde(PublicationLocale inst, out string precedente)
        {
            precedente = "";
            if (inst == null) return false;
            try
            {
                string d = Path.Combine(MajDepot.DossierRetour(racine), inst.M.Version);
                string fj = Path.Combine(d, "application.json");
                if (!File.Exists(fj) || !File.Exists(Path.Combine(d, "avant.json"))) return false;
                JournalApplication j = JournalApplication.Lire(File.ReadAllText(fj, Encoding.UTF8));
                precedente = j.VersionAvant;
                return precedente.Length > 0;
            }
            catch (Exception x) when (x is IOException || x is FormatException || x is UnauthorizedAccessException) { return false; }
        }

        // ---------- La comparaison ----------

        sealed class Comparaison
        {
            public ResultatMaj R;
            public ISourceDepot Primaire;
            public DepotGitHub Gh;              // la source est GitHub (null : la source d'un essai)
        }

        // (Décision H : GitHub seulement ; sans réponse, la version installée reste, et le launcher réessaie au
        // démarrage suivant. Les fichiers tirés du jeu ne viennent jamais par ici : ils attendent l'installation du jeu.)
        Comparaison Comparer(bool budget, bool sansCache, CancellationToken arret)
        {
            var c = new Comparaison();
            if (o.Source != null) c.Primaire = o.Source;
            else
            {
                BuildDuJeu bj = Builds.De(o.Build);
                c.Gh = new DepotGitHub(o.Depot, o.Adresses, o.LireJeton, o.OublierJeton) { BudgetMs = budget ? o.BudgetVerificationMs : 0, NomManifeste = bj.Manifeste, NomSignatureBuild = bj.Signature };
                c.Primaire = c.Gh;
            }
            c.R = MajDepot.Verifier(racine, c.Primaire, false, arret, new OptionsPlan { SansCache = sansCache, EnAttente = EnAttente(sansCache) });
            return c;
        }

        // Ce qui ne vient pas par cette mise à jour : les fichiers tirés du jeu, toujours ; un runtime officiel qui manque
        // (ou qui est abîmé) sur un PC déjà installé, sauf pour « Vérifier les fichiers » (toutRelire). Un runtime que la
        // publication ajoute ou change vient de sa source officielle. (Appelé par Planifier, après la reprise d'une mise
        // en place coupée : le manifeste installé est lu à ce moment-là.)
        Func<FichierPublie, bool> EnAttente(bool toutRelire)
        {
            ManifestePublication avant = null;
            bool lu = false;
            return f =>
            {
                if (f.EstDuPartage) return true;
                if (!f.EstOfficiel || toutRelire) return false;
                if (!lu)
                {
                    lu = true;
                    PublicationLocale i = MajDepot.Installee(racine);
                    avant = i != null ? i.M : null;
                }
                FichierPublie a = avant != null ? avant.Chercher(f.Chemin) : null;
                return a != null && a.Sha256 == f.Sha256;
            };
        }

        // Ce qui reste à télécharger, compté comme le téléchargement le comptera (une archive officielle une seule fois).
        long Reste(Comparaison c, PlanMaj p, string tel, out int elements)
        {
            List<ElementBuild> l = Elements(c, p, p.ATelecharger, tel);
            elements = l.Count;
            long n = 0;
            foreach (ElementBuild e in l) n += Math.Max(0, TotalDe(e) - DejaRecu(tel, e, false));
            return n;
        }

        static string NomSource(Comparaison c) { return c.Gh != null ? "GitHub" : c.Primaire.Description; }

        // L'état après une comparaison (sans rien changer).
        EtatBuild Decrire(Comparaison c)
        {
            ResultatMaj r = c.R;
            EtatBuild e = Base(r);
            e.Source = NomSource(c);
            DiagnosticGitHub diag = c.Gh != null ? c.Gh.Diagnostic : DiagnosticGitHub.Inconnu;
            switch (r.Etat)
            {
                case EtatMaj.AJour:
                    Compter(e, r.Plan);
                    return Termine(e, "");
                case EtatMaj.Disponible:
                case EtatMaj.LauncherDAbord:
                    {
                        PlanMaj p = r.Plan;
                        string tel = MajDepot.DossierTelechargement(racine);
                        Compter(e, p);
                        List<EtapeMaj> changes = p.Etapes.Where(x => x.Action != ActionMaj.Garder).ToList();
                        bool memeVersion = e.VersionInstallee.Length > 0 && e.VersionInstallee == e.VersionPubliee;
                        // (Revue de la 1.6.0, M6) Un nouveau launcher dont la mise en place a déjà échoué sur ce PC (hnh-maj est revenu
                        // en arrière) n'est plus reproposé à chaque ouverture : le build est à jour, et la phrase le dit.
                        if (r.Etat == EtatMaj.Disponible && memeVersion && changes.Count == 0 && p.Launcher != null && MajLanceur.DejaEchouee(o.Reglages, p.Launcher.Sha256))
                        {
                            EtatBuild tEchec = Termine(e, "");
                            string raisonEchec = (o.Reglages.MajEchoueeRaison ?? "").Trim().TrimEnd('.');
                            tEchec.Message += " Le nouveau launcher de cette version n'a pas pu se mettre en place sur ce PC" + (raisonEchec.Length > 0 ? " (" + raisonEchec + ")" : "")
                                + " : ce launcher-ci reste en place, sans nouvel essai tout seul.";
                            return tEchec;
                        }
                        if (r.Etat == EtatMaj.Disponible && memeVersion && changes.Count == 0 && p.Launcher != null && File.Exists(Path.Combine(tel, p.Launcher.Sha256))
                            && Chemins.Memes(Path.Combine(racine, Appli.NomExe), Chemins.Exe))
                        {
                            launcherAttendu = p.Launcher;
                            return Termine(e, "");
                        }
                        int n;
                        e.OctetsAFaire = Reste(c, p, tel, out n);
                        e.ContenusAFaire = n;
                        if (e.VersionInstallee.Length == 0)
                        {
                            e.Etape = EtapeBuild.RienInstalle;
                            e.Message = !o.BuildPourPcNeuf ? InstallUnClic.HnhBuildViendra
                                : MajDepot.InstalleeIllisible(racine) ? TexteListeIllisible + " Environ " + Texte.Taille(e.OctetsAFaire) + "."
                                : "Tout sauf le jeu : le launcher, notre build et les réglages par défaut. Environ " + Texte.Taille(e.OctetsAFaire) + ".";
                        }
                        else
                        {
                            e.Etape = EtapeBuild.MiseAJourDisponible;
                            e.Message = memeVersion
                                ? "Des fichiers du build (" + e.VersionPubliee + ") manquent ou ont changé : « Mettre à jour le build » les remet (" + Texte.Taille(e.OctetsAFaire) + "). Le jeu n'est pas touché."
                                : "Version " + e.VersionPubliee + " disponible (" + Texte.Taille(e.OctetsAFaire) + "). Le jeu n'est pas touché.";
                        }
                        e.Detail = p.Resume() + (e.FichiersDuPartageEnAttente > 0 ? " ; " + e.FichiersDuPartageEnAttente + " fichier(s) tiré(s) du jeu : avec le jeu (disque ou archive), jamais par une mise à jour" : "")
                            + (e.RuntimesEnAttente > 0 ? " ; " + e.RuntimesEnAttente + " runtime(s) manquant(s) : « Vérifier les fichiers »" : "") + ". Source : " + e.Source + ".";
                        return e;
                    }
                case EtatMaj.Injoignable:
                    {
                        e.Detail = r.Message;
                        switch (diag)
                        {
                            case DiagnosticGitHub.ConnexionDemandee:
                                e.Etape = EtapeBuild.ConnexionRequise;
                                e.Erreur = ErreurBuild.ConnexionRequise;
                                e.Message = ConnexionGitHub.Disponible ? "GitHub demande une connexion pour lire le dépôt du build (une seule fois sur ce PC)."
                                    : "GitHub demande une connexion pour lire le dépôt du build, et ce launcher ne sait pas encore la faire : la version installée reste.";
                                return e;
                            case DiagnosticGitHub.JetonRefuse:
                                e.Etape = EtapeBuild.ConnexionRequise;
                                e.Erreur = ErreurBuild.JetonRefuse;
                                e.Message = "GitHub ne reconnaît plus la connexion de ce PC : reconnecte-toi une fois.";
                                return e;
                            case DiagnosticGitHub.PasInvite:
                                e.Etape = EtapeBuild.Injoignable;
                                e.Erreur = ErreurBuild.PasInvite;
                                e.Message = "Ce compte GitHub n'a pas accès au dépôt du build : il faut l'accord du propriétaire du dépôt.";
                                return e;
                            case DiagnosticGitHub.SansPublication:
                                e.Etape = EtapeBuild.Injoignable;
                                e.Erreur = ErreurBuild.SansPublication;
                                e.Message = "Aucune version du build n'est publiée sur GitHub pour l'instant.";
                                return e;
                            case DiagnosticGitHub.Limite:
                                e.Etape = EtapeBuild.LimiteGitHub;
                                e.ProchainEssai = c.Gh.Reprise;
                                e.Message = "GitHub limite les demandes : nouvel essai à " + c.Gh.Reprise.ToLocalTime().ToString("HH:mm", CultureInfo.InvariantCulture) + ".";
                                return e;
                            default:
                                e.Etape = EtapeBuild.Injoignable;
                                e.Erreur = ErreurBuild.Injoignable;
                                e.Message = TexteInjoignable;
                                return e;
                        }
                    }
                case EtatMaj.Refusee:
                    if (r.Code == MajDepot.CodePlusAncienne) return Termine(e, r.Message);
                    if (r.Code == MajDepot.CodeSignature || r.Code == MajDepot.CodeFormat)
                        return Detailler(e, ErreurBuild.SignatureRefusee, "La version publiée ne porte pas la bonne signature : rien n'est installé.", r.Message);
                    if (r.Code == MajDepot.CodeJeu) { e.Etape = EtapeBuild.PauseJeu; e.Message = "Partie en cours : le téléchargement est en pause, il reprendra tout seul à la fin de la partie."; return e; }
                    return Detailler(e, ErreurBuild.Autre, "La version publiée ne peut pas être installée par ce launcher.", r.Message);
                case EtatMaj.Annulee:
                    e.Etape = EtapeBuild.EnPause;
                    e.Message = "En pause : rien n'est perdu, le téléchargement reprendra où il en était.";
                    return e;
                default:
                    if (r.Code == MajDepot.CodeOccupe) return Detailler(e, ErreurBuild.Occupe, VerrouMaj.Occupe.Substring(0, 1).ToUpperInvariant() + VerrouMaj.Occupe.Substring(1), r.Message);
                    return Detailler(e, ErreurBuild.MiseEnPlace, "La mise en place s'est arrêtée : tout est revenu comme avant.", r.Message);
            }
        }

        static EtatBuild Detailler(EtatBuild e, ErreurBuild erreur, string message, string detail)
        {
            e.Etape = EtapeBuild.Echec;
            e.Erreur = erreur;
            e.Message = message;
            e.Detail = detail ?? "";
            return e;
        }

        // Le build est en place : « à jour », « jeu absent », ou « nouveau launcher prêt ».
        EtatBuild Termine(EtatBuild e, string detail)
        {
            e.LauncherEnAttente = launcherAttendu != null;
            e.Detail = detail ?? "";
            if (e.LauncherEnAttente)
            {
                string tel = MajDepot.DossierTelechargement(racine);
                e.VersionLauncher = Installation.VersionExe(Path.Combine(tel, launcherAttendu.Sha256)) ?? "";
                e.Etape = EtapeBuild.LauncherAMettreAJour;
                e.Message = "Build à jour. Le nouveau launcher" + (e.VersionLauncher.Length > 0 ? " (" + e.VersionLauncher + ")" : "") + " est prêt : il se met en place en redémarrant le launcher.";
            }
            else if (!e.JeuPresent)
            {
                e.Etape = EtapeBuild.BuildInstalleJeuAbsent;
                e.Message = "Build installé. Il reste à installer le jeu : choisis ton fichier ou branche ton disque";
            }
            else
            {
                e.Etape = EtapeBuild.AJour;
                e.Message = "Build à jour (" + (e.VersionInstallee.Length > 0 ? e.VersionInstallee : e.VersionPubliee) + ").";
            }
            if (e.FichiersDuPartageEnAttente > 0) e.Message += (e.Message.EndsWith(".", StringComparison.Ordinal) ? " " : ". ")
                + (e.FichiersDuPartageAbimes == 0 ? TexteFichiersDuJeu : e.FichiersDuPartageAbimes == e.FichiersDuPartageEnAttente ? TexteFichiersDuJeuAbimes : TexteFichiersDuJeuManquentOuAbimes);
            if (e.RuntimesEnAttente > 0) e.Message += (e.Message.EndsWith(".", StringComparison.Ordinal) ? " " : ". ") + (e.RuntimesEnAttente == 1 ? "Un runtime de tiers manque sur ce PC : « Vérifier les fichiers » le reprend à sa source officielle."
                : e.RuntimesEnAttente + " runtimes de tiers manquent sur ce PC : « Vérifier les fichiers » les reprend à leur source officielle.");
            return e;
        }

        // (1.6.0, remarque des essais de T6 : un seul texte, avec ou sans build installé ; les écrans affichent
        // Etat.Message.)
        public const string TexteInjoignable = "GitHub ne répond pas : rien ne change sur ce PC, et le launcher réessaie à sa prochaine ouverture.";

        // (Décision I : texte neutre, donné par le chef de projet ; le nombre est dans Detail et FichiersDuPartageEnAttente.)
        public const string TexteFichiersDuJeu = "Des fichiers tirés du jeu manquent : ils viennent avec le jeu (disque ou archive).";
        // (1.6.1, remarque de l'essai réel de la 1.6.0) Un fichier « partage » présent mais faux est dit « abîmé ».
        // (1.6.1, N1)
        public const string TexteListeIllisible = "La liste des fichiers du build sur ce PC est illisible : « Télécharger le build » la refait. Seuls les fichiers différents se téléchargent.";

        public const string TexteFichiersDuJeuAbimes = "Des fichiers tirés du jeu sont abîmés : ils viennent avec le jeu (disque ou archive).";
        public const string TexteFichiersDuJeuManquentOuAbimes = "Des fichiers tirés du jeu manquent ou sont abîmés : ils viennent avec le jeu (disque ou archive).";

        void Compter(EtatBuild e, PlanMaj p)
        {
            e.FichiersDuPartageEnAttente = p != null ? p.EnAttente.Count(f => f.EstDuPartage) : 0;
            e.FichiersDuPartageAbimes = 0;
            if (p != null)
                foreach (FichierPublie f in p.EnAttente.Where(x => x.EstDuPartage))
                    try { if (File.Exists(Path.Combine(o.Racine, f.Chemin.Replace('/', '\\')))) e.FichiersDuPartageAbimes++; } catch (ArgumentException) { } catch (NotSupportedException) { }
            e.RuntimesEnAttente = p != null ? p.EnAttente.Count(f => !f.EstDuPartage) : 0;
        }

        // ---------- Les méthodes de la fenêtre ----------

        // Au démarrage : 5 s au plus pour GitHub, rien ne change (sauf finir ou défaire une mise en place coupée).
        public EtatBuild Verifier(CancellationToken arret)
        {
            Changer(EtapeBuild.Verification, "Recherche de la dernière version…");
            try { return Publier(Decrire(Comparer(true, false, arret))); }
            catch (OperationCanceledException) { return Changer(EtapeBuild.Inconnu, ""); }
            catch (Exception x) when (x is IOException || x is UnauthorizedAccessException) { return Publier(Echec(ErreurBuild.Disque, "Lecture impossible dans le dossier d'installation.", x.Message)); }
        }

        // « Télécharger le build », « Mettre à jour le build », « Reprendre ».
        public EtatBuild Executer(Suivi suivi, CancellationToken arret) { return Seul(() => Faire(suivi, arret, false)); }

        // « Vérifier les fichiers » : chaque fichier relu (sans le cache des empreintes), ce qui est abîmé est remis.
        public EtatBuild VerifierFichiers(Suivi suivi, CancellationToken arret) { return Seul(() => Faire(suivi, arret, true)); }

        EtatBuild Seul(Func<EtatBuild> travail)
        {
            if (Interlocked.Exchange(ref occupe, 1) == 1)
            {
                EtatBuild e = Etat;
                e.Erreur = ErreurBuild.Occupe;
                e.Message = "Le téléchargement du build est déjà en cours.";
                return e;
            }
            try { return travail(); }
            finally { Interlocked.Exchange(ref occupe, 0); }
        }

        EtatBuild Faire(Suivi suivi, CancellationToken arret, bool toutRelire)
        {
            try
            {
                if (suivi == null) suivi = new Suivi();
                if (!AttendreFinDePartie(arret)) return EnPause();
                Changer(EtapeBuild.Verification, toutRelire ? "Contrôle de chaque fichier du build…" : "Recherche de la dernière version…");
                suivi.Commencer(toutRelire ? "Contrôle des fichiers" : "Recherche de la dernière version", 0, 0);
                Comparaison c = Comparer(false, toutRelire, arret);
                if (arret.IsCancellationRequested) return EnPause();
                if (c.R.Etat != EtatMaj.Disponible && c.R.Etat != EtatMaj.LauncherDAbord) return Publier(Decrire(c));
                // (Revue de la 1.6.0, B1) Aucune publication installée : le build sur un PC neuf, c'est la 1.6.1. Rien ne se
                // télécharge tant que BuildPourPcNeuf est coupé (l'état reste RienInstalle, avec la phrase HnhBuildViendra).
                if (!o.BuildPourPcNeuf && Base(c.R).VersionInstallee.Length == 0) return Publier(Decrire(c));
                PlanMaj p = c.R.Plan;
                bool launcherDAbord = c.R.Etat == EtatMaj.LauncherDAbord;
                List<FichierPublie> contenus = launcherDAbord ? new List<FichierPublie> { p.Launcher } : p.ATelecharger;

                // 1. Les contenus.
                EtatBuild fin = Transferer(c, p, contenus, suivi, arret);
                if (fin != null) return Publier(fin);

                // 2. Le launcher d'abord, si la publication le demande : il se remplace, puis la mise à jour reprendra.
                if (launcherDAbord)
                {
                    string refus = PlacerLauncher(p);
                    EtatBuild e = Base(c.R);
                    e.Source = NomSource(c);
                    if (launcherAttendu != null)
                    {
                        e.LauncherEnAttente = true;
                        e.VersionLauncher = Installation.VersionExe(Path.Combine(MajDepot.DossierTelechargement(racine), launcherAttendu.Sha256)) ?? "";
                        e.Etape = EtapeBuild.LauncherAMettreAJour;
                        e.Message = "La version " + p.Nouveau.Version + " demande d'abord le nouveau launcher" + (e.VersionLauncher.Length > 0 ? " (" + e.VersionLauncher + ")" : "") + " : il se met en place en redémarrant le launcher, puis la mise à jour reprendra.";
                        return Publier(e);
                    }
                    return Publier(Echec(ErreurBuild.Autre, "Le nouveau launcher est posé dans le dossier d'installation : ouvre-le pour finir la mise à jour.", refus ?? ""));
                }

                // 3. La mise en place, jamais pendant une partie.
                if (!AttendreFinDePartie(arret)) return EnPause();
                Changer(EtapeBuild.Installation, "Mise en place de la version " + p.Nouveau.Version + "… Le jeu n'est pas touché.");
                // (1.6.1, remarque de l'essai réel de la 1.6.0) Seul le nom de l'étape change : les octets téléchargés restent comptés.
                suivi.Etape = "Mise en place de " + p.Nouveau.Version;
                suivi.Courant = "";
                string erreur = MajDepot.Appliquer(p, racine, CancellationToken.None);
                if (erreur != null)
                {
                    if (erreur == VerrouMaj.Occupe) return Publier(Echec(ErreurBuild.Occupe, "Une autre mise à jour est en cours (un autre launcher ouvert ?) : rien n'a changé.", erreur));
                    if (erreur.StartsWith("le jeu tourne", StringComparison.Ordinal)) return Publier(Echec(ErreurBuild.MiseEnPlace, "Partie en cours : la mise en place attendra la fin de la partie.", erreur));
                    return Publier(Echec(ErreurBuild.MiseEnPlace, "La mise en place s'est arrêtée : tout est revenu comme avant.", erreur));
                }

                // 4. Les dossiers des fichiers qui attendent le jeu existent (VODKA s'arrête si shader-replace manque),
                // puis le launcher en dernier.
                CreerDossiersEnAttente(p);
                // 4 bis. (1.6.2, correctif) HNH build : les réglages de ce PC qu'il attend et qui ne sont jamais publiés,
                // game-dir.txt (s'il manque et que le jeu est là) et le profil de ce PC (s'il manque).
                if (Builds.De(o.Build) == Builds.Hnh) ReglerCePc();
                string note = PlacerLauncher(p);
                EtatBuild ok = Base(null);
                ok.Source = NomSource(c);
                ok.VersionPubliee = p.Nouveau.Version;
                Compter(ok, p);
                Journal.Info("Build " + p.Nouveau.Version + " en place depuis " + ok.Source + ".");
                return Publier(Termine(ok, (note ?? "") + " " + p.Resume()));
            }
            catch (OperationCanceledException) { return EnPause(); }
            catch (Exception x) when (x is IOException || x is UnauthorizedAccessException)
            {
                return Publier(Echec(ErreurBuild.Disque, "Écriture impossible dans le dossier d'installation : rien n'a changé.", x.Message));
            }
        }

        // (1.6.2, correctif) Après la mise en place de HNH build : InstallUnClic.ReglerApresBuild sur outil\vodka. Une erreur ici
        // ne défait jamais la mise en place : elle va au journal, et la page « Jouer » réparera game-dir.txt.
        void ReglerCePc()
        {
            try
            {
                string installation = string.IsNullOrEmpty(o.RacineJeu) ? racine : Chemins.Propre(o.RacineJeu);
                string phrase = InstallUnClic.ReglerApresBuild(installation, Path.Combine(racine, InstallUnClic.PaquetVodka));
                if (phrase != null) Journal.Info("Après la mise en place du build : " + phrase + ".");
            }
            catch (Exception x) { Journal.Erreur("Réglages de ce PC après la mise en place du build", x); }
        }

        void CreerDossiersEnAttente(PlanMaj p)
        {
            foreach (FichierPublie f in p.EnAttente)
            {
                try { Directory.CreateDirectory(Path.GetDirectoryName(Path.Combine(racine, f.Chemin.Replace('/', '\\')))); }
                catch (Exception x) when (x is IOException || x is UnauthorizedAccessException) { Journal.Alerte("Dossier de « " + f.Chemin + " » : " + x.Message); }
            }
        }

        EtatBuild EnPause()
        {
            return Changer(EtapeBuild.EnPause, "En pause : rien n'est perdu, le téléchargement reprendra où il en était.");
        }

        // false si l'attente a été arrêtée.
        bool AttendreFinDePartie(CancellationToken arret)
        {
            if (!JeuTourne()) return true;
            Changer(EtapeBuild.PauseJeu, "Partie en cours : le téléchargement est en pause, il reprendra tout seul à la fin de la partie.");
            Journal.Info("Téléchargement du build en pause : le jeu tourne.");
            while (JeuTourne())
                if (arret.WaitHandle.WaitOne(Ms(5))) return false;
            Journal.Info("Partie finie : le téléchargement du build reprend.");
            return true;
        }

        // « Revenir à la version précédente » : sans réseau, avec ce qui a été gardé sur ce PC.
        public EtatBuild RevenirEnArriere(CancellationToken arret)
        {
            if (JeuTourne()) return Publier(Echec(ErreurBuild.Autre, "Partie en cours : le retour à la version précédente attendra la fin de la partie."));
            string erreur = MajDepot.RetourArriere(racine);
            if (erreur != null)
                return Publier(Echec(erreur == VerrouMaj.Occupe ? ErreurBuild.Occupe : ErreurBuild.MiseEnPlace, "Le retour à la version précédente n'a pas pu se faire : rien n'a changé.", erreur));
            launcherAttendu = null;
            EtatBuild e = Base(null);
            return Publier(Termine(e, "retour arrière fait"));
        }

        // La connexion par code (seulement si le dépôt ne se lit pas sans compte).
        public CodeGitHub DemanderCode(CancellationToken arret)
        {
            string raison;
            CodeGitHub code = ConnexionGitHub.Demander(o.Adresses ?? AdressesGitHub.Reelles, arret, out raison);
            if (code == null)
            {
                string message = !ConnexionGitHub.Disponible ? "La connexion par code n'est pas encore prête dans ce launcher : la version installée reste."
                    : "La connexion à GitHub n'a pas pu commencer : " + raison + ".";
                Changer(EtapeBuild.ConnexionRequise, message, e => { e.Erreur = ErreurBuild.ConnexionCode; e.Detail = raison ?? ""; });
                return null;
            }
            Changer(EtapeBuild.CodeAffiche, "Tape ce code sur la page de GitHub qui vient de s'ouvrir.", e => e.Code = code);
            return code;
        }

        public bool OuvrirPageGitHub(CodeGitHub code) { return ConnexionGitHub.OuvrirPage(code); }

        // Attend que le code soit tapé ; si c'est fait, rend l'état d'une nouvelle vérification.
        public EtatBuild AttendreConnexion(CodeGitHub code, CancellationToken arret)
        {
            if (code == null) return Etat;
            ResultatConnexion r = ConnexionGitHub.Attendre(code, o.Adresses ?? AdressesGitHub.Reelles, arret, o.EnregistrerJeton);
            if (r.Fin == FinConnexion.Reussie) return Verifier(arret);
            string message = r.Fin == FinConnexion.Expiree ? "Le code a expiré sans être tapé : demande un nouveau code."
                : r.Fin == FinConnexion.Refusee ? "La connexion a été refusée sur la page de GitHub."
                : r.Fin == FinConnexion.Annulee ? "Connexion annulée."
                : "La connexion à GitHub n'a pas abouti : " + r.Message + ".";
            return Changer(EtapeBuild.ConnexionRequise, message, e => { e.Erreur = r.Fin == FinConnexion.Annulee ? ErreurBuild.ConnexionRequise : ErreurBuild.ConnexionCode; e.Detail = r.Message; });
        }

        // Le nouveau launcher, quand c'est celui qui tourne : null = hnh-maj.exe est lancé, la fenêtre doit se fermer.
        public string MettreEnPlaceLauncher(string argumentsRelance)
        {
            FichierPublie f = launcherAttendu;
            if (f == null) return "aucun nouveau launcher n'attend";
            string contenu = Path.Combine(MajDepot.DossierTelechargement(racine), f.Sha256);
            if (!File.Exists(contenu)) { launcherAttendu = null; return "le nouveau launcher n'est plus dans le dossier de téléchargement : relance « Mettre à jour le build »"; }
            if (JeuTourne()) return "partie en cours : le launcher se mettra à jour après la partie";
            if (!Chemins.Memes(Path.Combine(racine, Appli.NomExe), Chemins.Exe)) return "ce launcher n'est pas celui du dossier d'installation";
            return MajLanceur.LancerDepuisFichier(contenu, f.Sha256, f.Taille, o.Reglages, argumentsRelance, CancellationToken.None);
        }

        // Le launcher de la publication : posé d'un seul geste s'il n'est pas celui qui tourne ; sinon il attend
        // MettreEnPlaceLauncher. Rend une note (null : rien à dire).
        string PlacerLauncher(PlanMaj p)
        {
            launcherAttendu = null;
            if (p.Launcher == null) return null;
            string contenu = Path.Combine(MajDepot.DossierTelechargement(racine), p.Launcher.Sha256);
            if (!File.Exists(contenu)) return "nouveau launcher absent du dossier de téléchargement";
            string cible = Path.Combine(racine, Appli.NomExe);
            if (Chemins.Memes(cible, Chemins.Exe)) { launcherAttendu = p.Launcher; return null; }
            string tmp = cible + ".tmp-hnh";
            try
            {
                Directory.CreateDirectory(racine);
                File.Copy(contenu, tmp, true);
                using (var f = new FileStream(tmp, FileMode.Open, FileAccess.ReadWrite, FileShare.None)) f.Flush(true);
                if (Hachage.Fichier(tmp, null, CancellationToken.None) != p.Launcher.Sha256) throw new InvalidDataException("copie du launcher abîmée");
                Natif.Remplacer(tmp, cible);
                try { File.Delete(contenu); } catch { }
                Journal.Info("Launcher de l'installation posé : " + cible);
                return "launcher de l'installation mis à jour";
            }
            catch (Exception x) when (x is IOException || x is UnauthorizedAccessException || x is InvalidDataException)
            {
                try { if (File.Exists(tmp)) File.Delete(tmp); } catch { }
                Journal.Alerte("Launcher de l'installation non remplacé (" + x.Message + ") : il se mettra à jour à son prochain démarrage.");
                return "le launcher de l'installation est ouvert : il se mettra à jour à son prochain démarrage";
            }
        }

        // ---------- Le téléchargement ----------

        static string SignataireDe(PlanMaj p, string sha)
        {
            foreach (FichierPublie f in p.Nouveau.Fichiers) if (f.Sha256 == sha && !string.IsNullOrEmpty(f.Signataire)) return f.Signataire;
            return null;
        }

        List<ElementBuild> Elements(Comparaison c, PlanMaj p, IEnumerable<FichierPublie> contenus, string tel)
        {
            bool github = c.Gh != null;
            var l = new List<ElementBuild>();
            var archives = new Dictionary<string, ElementBuild>(StringComparer.Ordinal);
            var vus = new HashSet<string>(StringComparer.Ordinal);
            foreach (FichierPublie f in contenus)
            {
                // (Un fichier tiré du jeu ne se télécharge jamais : le plan le met en attente ; ceci n'est qu'un garde-fou.)
                if (f == null || f.EstDuPartage || !vus.Add(f.Sha256) || Pret(Path.Combine(tel, f.Sha256), f.Taille)) continue;
                RouteBuild route = github && f.EstOfficiel ? RouteBuild.Officiel : RouteBuild.Source;
                if (route == RouteBuild.Officiel && f.Dans != null)
                {
                    ElementBuild a;
                    if (!archives.TryGetValue(f.Sha256Archive, out a))
                    {
                        a = new ElementBuild { Route = RouteBuild.Officiel, Sha = f.Sha256Archive, Nom = f.Url.Substring(f.Url.LastIndexOf('/') + 1), Taille = f.TailleArchive > 0 ? f.TailleArchive : -1, Url = f.Url, Entrees = new List<FichierPublie>() };
                        archives[f.Sha256Archive] = a;
                        l.Add(a);
                    }
                    a.Entrees.Add(f);
                    continue;
                }
                l.Add(new ElementBuild { Route = route, Sha = f.Sha256, Nom = f.Chemin, Taille = f.Taille, Url = f.Url, Signataire = SignataireDe(p, f.Sha256) });
            }
            return l;
        }

        static bool Pret(string fichier, long taille)
        {
            var i = new FileInfo(fichier);
            return i.Exists && (taille < 0 || i.Length == taille);
        }

        static long TotalDe(ElementBuild e) { return e.Taille >= 0 ? e.Taille : e.Entrees.Sum(x => x.Taille); }

        // Ce qui est déjà là pour cet élément (un morceau d'une fois précédente, ou une archive déjà vérifiée).
        static long DejaRecu(string tel, ElementBuild e, bool nettoyer = true)
        {
            try
            {
                string final = Path.Combine(tel, e.Sha), partiel = final + Copie.Suffixe;
                if (e.Entrees != null && File.Exists(final)) return TotalDe(e);
                var i = new FileInfo(partiel);
                if (!i.Exists) return 0;
                if (e.Taille >= 0 && i.Length > e.Taille) { if (nettoyer) { try { File.Delete(partiel); } catch { } } return 0; }
                return Math.Min(i.Length, TotalDe(e));
            }
            catch (Exception x) when (x is IOException || x is UnauthorizedAccessException) { return 0; }
        }

        sealed class BilanTour
        {
            public long Octets;
            public bool JeuVu;
            public DateTime? Limite;
            public EtatBuild Fatal;
        }

        // Fait venir les contenus. Rend null si tout est là ; sinon l'état final (pause, coupure trop longue, échec).
        EtatBuild Transferer(Comparaison c, PlanMaj p, IEnumerable<FichierPublie> contenus, Suivi suivi, CancellationToken arret)
        {
            string tel = MajDepot.DossierTelechargement(racine);
            Directory.CreateDirectory(tel);
            List<ElementBuild> elements = Elements(c, p, contenus, tel);
            if (elements.Count == 0) return null;
            long total = elements.Sum(TotalDe), deja = elements.Sum(e => DejaRecu(tel, e));
            long libre = Chemins.PlaceLibre(tel);
            if (libre >= 0 && libre < total - deja + MajDepot.MargePlace)
                return Echec(ErreurBuild.PlaceDisque, "Pas assez de place sur le disque : " + Texte.Taille(total - deja) + " à télécharger, " + Texte.Taille(libre) + " de libre.");
            // (Le Suivi compte ce qui reste : les morceaux gardés d'une fois précédente ne sont pas recomptés.)
            suivi.Commencer("Téléchargement de " + p.Nouveau.Version, total - deja, elements.Count);
            string enCours = "Téléchargement de la version " + p.Nouveau.Version + " depuis " + NomSource(c) + ".";
            Changer(EtapeBuild.Telechargement, enCours, e => { e.VersionPubliee = p.Nouveau.Version; e.Source = NomSource(c); e.OctetsAFaire = total - deja; e.ContenusAFaire = elements.Count; });
            Journal.Info("Téléchargement du build " + p.Nouveau.Version + " : " + elements.Count + " élément(s), " + Texte.Taille(total) + (deja > 0 ? " (" + Texte.Taille(deja) + " déjà là)" : "") + ", depuis " + NomSource(c) + ".");
            int k = 0, tentatives = 0;
            DateTime? debutCoupure = null;
            while (true)
            {
                List<ElementBuild> restants = elements.Where(e => !e.Fini).ToList();
                if (restants.Count == 0) break;
                if (JeuTourne())
                {
                    if (!AttendreFinDePartie(arret)) return EnPause();
                    Changer(EtapeBuild.Telechargement, enCours, e => e.Tentative = tentatives);
                }
                BilanTour b = Tour(restants, c, p, tel, suivi, arret);
                if (arret.IsCancellationRequested) return EnPause();
                if (b.Fatal != null) return b.Fatal;
                if (b.JeuVu) continue;
                if (b.Limite != null)
                {
                    DateTime reprise = b.Limite.Value;
                    Changer(EtapeBuild.LimiteGitHub, "GitHub limite les demandes : nouvel essai à " + reprise.ToLocalTime().ToString("HH:mm", CultureInfo.InvariantCulture) + ".", e => e.ProchainEssai = reprise);
                    double s = Math.Max(1, Math.Min(3600, (reprise - DateTime.UtcNow).TotalSeconds));
                    if (arret.WaitHandle.WaitOne(Ms(s))) return EnPause();
                    Changer(EtapeBuild.Telechargement, enCours, e => e.Tentative = tentatives);
                    continue;
                }
                if (elements.All(e => e.Fini)) break;
                // Des coupures : si quelque chose est arrivé pendant ce tour, on repart tout de suite ; sinon on attend.
                if (b.Octets > 0) { debutCoupure = null; k = 0; continue; }
                if (debutCoupure == null) debutCoupure = DateTime.UtcNow;
                if (DateTime.UtcNow - debutCoupure.Value > CoupureMax)
                {
                    string derniere = elements.Where(e => !e.Fini).Select(e => e.Derniere).FirstOrDefault(x => x.Length > 0) ?? "";
                    return Echec(ErreurBuild.Reseau, "La connexion est coupée depuis " + Texte.Duree(CoupureMax.TotalSeconds) + " : le téléchargement s'arrête. Rien n'est perdu : il reprendra où il en était.", derniere);
                }
                int attente = reprises[Math.Min(k, reprises.Length - 1)];
                k++;
                tentatives++;
                DateTime prochain = DateTime.UtcNow.AddSeconds(attente * o.EchelleAttentes);
                Changer(EtapeBuild.ConnexionCoupee, "Connexion coupée : reprise automatique dès qu'elle revient. Rien n'est perdu.", e => { e.ProchainEssai = prochain; e.Tentative = tentatives; });
                if (arret.WaitHandle.WaitOne(Ms(attente))) return EnPause();
                Changer(EtapeBuild.Telechargement, enCours, e => e.Tentative = tentatives);
            }
            return null;
        }

        // Un tour : 4 fils prennent les éléments un par un ; le jeu qui démarre arrête le tour (morceaux gardés).
        BilanTour Tour(List<ElementBuild> restants, Comparaison c, PlanMaj p, string tel, Suivi suivi, CancellationToken arret)
        {
            var b = new BilanTour();
            var file = new ConcurrentQueue<ElementBuild>(restants);
            using (var tour = CancellationTokenSource.CreateLinkedTokenSource(arret))
            {
                int n = Math.Max(1, Math.Min(Math.Max(1, o.Paralleles), restants.Count));
                var fils = new Task[n];
                for (int i = 0; i < n; i++)
                    fils[i] = Task.Factory.StartNew(() => Ouvrier(file, c, p, tel, suivi, tour, b), CancellationToken.None, TaskCreationOptions.LongRunning, TaskScheduler.Default);
                while (!Task.WaitAll(fils, 500))
                    if (!tour.IsCancellationRequested && JeuTourne()) { b.JeuVu = true; tour.Cancel(); }
            }
            return b;
        }

        void Fatal(BilanTour b, EtatBuild e, CancellationTokenSource tour)
        {
            lock (b) { if (b.Fatal == null) b.Fatal = e; }
            tour.Cancel();
        }

        void Ouvrier(ConcurrentQueue<ElementBuild> file, Comparaison c, PlanMaj p, string tel, Suivi suivi, CancellationTokenSource tour, BilanTour b)
        {
            ElementBuild e;
            while (!tour.IsCancellationRequested && file.TryDequeue(out e))
            {
                try
                {
                    suivi.Courant = e.Nom;
                    Traiter(e, c, tel, suivi, tour.Token, b);
                    e.Fini = true;
                    suivi.FichierFait();
                }
                catch (OperationCanceledException) { }   // (pause, partie ou arrêt : le morceau reçu est gardé)
                catch (LimiteGitHub x)
                {
                    lock (b) { if (b.Limite == null || x.Reprise > b.Limite.Value) b.Limite = x.Reprise; }
                    e.Derniere = x.Message;
                    tour.Cancel();
                }
                catch (ReseauCoupe x) { e.Coupures++; e.Derniere = x.Message; Journal.Alerte("Téléchargement de « " + e.Nom + " » : " + x.Message + " (reprise prévue)."); }
                catch (InvalidDataException x)
                {
                    e.Abimes++;
                    e.Derniere = x.Message;
                    Journal.Alerte("« " + e.Nom + " » arrivé abîmé (" + e.Abimes + "/" + EssaisAbime + ") : " + x.Message);
                    if (e.Abimes >= EssaisAbime) Fatal(b, Echec(ErreurBuild.FichierAbime, "Un fichier arrive abîmé à chaque fois : réessaie plus tard.", e.Nom + " : " + x.Message), tour);
                    else file.Enqueue(e);
                }
                catch (AuthenticodeRefuse x) { Fatal(b, Echec(ErreurBuild.SignatureRefusee, "La version publiée ne porte pas la bonne signature : rien n'est installé.", x.Message), tour); }
                catch (Exception x) when (x is RefusHttp || x is SourceIndisponible) { SourceEnPanne(e, x, b, tour); }
                catch (Exception x) when (x is IOException || x is UnauthorizedAccessException)
                {
                    Fatal(b, Echec(ErreurBuild.Disque, "Écriture impossible dans le dossier d'installation : rien n'a changé.", e.Nom + " : " + x.Message), tour);
                }
                catch (Exception x)
                {
                    Journal.Erreur("Téléchargement de « " + e.Nom + " »", x);
                    Fatal(b, Echec(ErreurBuild.Autre, "Le téléchargement s'est arrêté sur une erreur inattendue : rien n'a changé.", e.Nom + " : " + x.Message), tour);
                }
            }
        }

        // La source ne donne pas cet élément. Aucun secours ailleurs (décisions H et I) : une source qui ne répond
        // pas comme prévu est une coupure (reprise) ; un refus (404, adresse refusée) arrête tout ; la connexion de ce PC
        // refusée en plein téléchargement aussi (elle est effacée : se reconnecter).
        void SourceEnPanne(ElementBuild e, Exception x, BilanTour b, CancellationTokenSource tour)
        {
            e.Derniere = x.Message;
            if (x is SourceIndisponible)
            {
                e.Coupures++;
                Journal.Alerte("Téléchargement de « " + e.Nom + " » : " + x.Message + " (reprise prévue).");
                return;
            }
            var r = x as RefusHttp;
            if (r != null && r.Statut == 401)
            {
                Fatal(b, Echec(ErreurBuild.JetonRefuse, "GitHub ne reconnaît plus la connexion de ce PC : reconnecte-toi une fois.", e.Nom + " : " + x.Message), tour);
                return;
            }
            // (1.7.0) Un fichier officiel de VODKA vient de la release de son auteur : la phrase le dit.
            Fatal(b, Echec(ErreurBuild.Autre, e.Route == RouteBuild.Officiel ? (SourcesOfficielles.EstVodka(e.Url) ? TexteReleaseVodka : "Un runtime ne se télécharge pas depuis sa source officielle : réessaie plus tard.")
                : "Un fichier du build ne se télécharge pas : réessaie plus tard.", e.Nom + " : " + x.Message), tour);
        }

        public const string TexteReleaseVodka = "Un fichier de VODKA ne se télécharge pas depuis la release officielle de VODKA : réessaie plus tard.";

        // Une erreur qui vient de la source (et pas de l'écriture sur ce PC).
        static bool DeLaSource(Exception x)
        {
            if (x is ReseauCoupe || x is LimiteGitHub || x is RefusHttp || x is SourceIndisponible || x is OperationCanceledException || x is InvalidDataException) return false;
            return x is IOException || x is DepotInjoignable || x is UnauthorizedAccessException || x is System.Net.WebException;
        }

        void Traiter(ElementBuild e, Comparaison c, string tel, Suivi suivi, CancellationToken jeton, BilanTour b)
        {
            if (e.Route == RouteBuild.Source)
            {
                TraiterContenu(e, pos => c.Primaire.Ouvrir(c.R.Plan.Publication, e.Sha, pos, jeton), tel, suivi, jeton, b);
                return;
            }
            string url = SourcesOfficielles.Adresse(e.Url);
            if (e.Entrees == null) { TraiterContenu(e, pos => SourcesOfficielles.Ouvrir(url, pos, jeton), tel, suivi, jeton, b); return; }

            // Une archive officielle (.nupkg) : vérifiée en entier, puis seulement les entrées attendues en sortent.
            string archive = Path.Combine(tel, e.Sha);
            if (!File.Exists(archive))
            {
                string partiel = archive + Copie.Suffixe;
                Recevoir(partiel, e.Taille >= 0 ? e.Taille : SourcesOfficielles.TailleArchiveMax, e.Taille >= 0, pos => SourcesOfficielles.Ouvrir(url, pos, jeton), suivi, e, jeton, b);
                if (Hachage.Fichier(partiel, null, jeton) != e.Sha)
                {
                    File.Delete(partiel);
                    Decompter(suivi, e);
                    throw new InvalidDataException("l'archive « " + e.Nom + " » n'a pas l'empreinte attendue");
                }
                Natif.Remplacer(partiel, archive);
            }
            foreach (FichierPublie f in e.Entrees)
            {
                string final = Path.Combine(tel, f.Sha256);
                if (Pret(final, f.Taille)) continue;
                string partiel = final + Copie.Suffixe;
                SourcesOfficielles.Extraire(archive, f.Dans, partiel, f.Taille, jeton);
                Controler(partiel, final, f.Sha256, f.Signataire, f.Chemin, jeton);
            }
        }

        void TraiterContenu(ElementBuild e, Func<long, Stream> ouvrir, string tel, Suivi suivi, CancellationToken jeton, BilanTour b)
        {
            string final = Path.Combine(tel, e.Sha), partiel = final + Copie.Suffixe;
            if (Pret(final, e.Taille)) return;
            Recevoir(partiel, e.Taille, true, ouvrir, suivi, e, jeton, b);
            try { Controler(partiel, final, e.Sha, e.Signataire, e.Nom, jeton); }
            catch (InvalidDataException) { Decompter(suivi, e); throw; }
        }

        // Un contenu abîmé : ce qu'il avait ajouté à la progression en est retiré (il sera retéléchargé).
        static void Decompter(Suivi suivi, ElementBuild e) { suivi.Ajouter(-Interlocked.Exchange(ref e.Comptes, 0)); }

        // Reçoit dans « partiel » à partir de ce qui y est déjà. « exacte » : la taille est connue (sinon c'est un
        // maximum). Une fin trop tôt est une coupure (on reprendra) ; plus long qu'annoncé : abîmé.
        static void Recevoir(string partiel, long taille, bool exacte, Func<long, Stream> ouvrir, Suivi suivi, ElementBuild e, CancellationToken jeton, BilanTour b)
        {
            long pos = File.Exists(partiel) ? new FileInfo(partiel).Length : 0;
            if (pos > taille) { File.Delete(partiel); pos = 0; }
            if (exacte && pos == taille) return;
            Stream source;
            try { source = ouvrir(pos); }
            catch (Exception x) when (DeLaSource(x)) { throw new SourceIndisponible(x.Message, x); }
            using (Stream s = source)
            using (var f = new FileStream(partiel, FileMode.OpenOrCreate, FileAccess.Write, FileShare.Read, 1 << 16))
            {
                if (f.Length != pos) f.SetLength(pos);
                f.Seek(pos, SeekOrigin.Begin);
                byte[] t = new byte[256 * 1024];
                while (true)
                {
                    int n;
                    try { n = s.Read(t, 0, t.Length); }
                    catch (Exception x) when (DeLaSource(x)) { throw new SourceIndisponible(x.Message, x); }
                    if (n <= 0) break;
                    jeton.ThrowIfCancellationRequested();
                    if (pos + n > taille)
                    {
                        f.Flush(true);
                        f.SetLength(0);
                        Decompter(suivi, e);
                        throw new InvalidDataException(exacte ? "plus long qu'annoncé (" + Texte.Nombre(taille) + " octets)" : "plus grand que " + Texte.Taille(taille));
                    }
                    f.Write(t, 0, n);
                    pos += n;
                    suivi.Ajouter(n);
                    Interlocked.Add(ref e.Comptes, n);
                    Interlocked.Add(ref b.Octets, n);
                }
                f.Flush(true);
            }
            if (exacte && pos < taille) throw new ReseauCoupe("connexion coupée à " + Texte.Nombre(pos) + " octets sur " + Texte.Nombre(taille));
        }

        // SHA-256, puis Authenticode s'il est attendu ; ensuite seulement, le contenu prend son nom (son empreinte).
        static void Controler(string partiel, string final, string sha, string signataire, string nom, CancellationToken jeton)
        {
            string lu = Hachage.Fichier(partiel, null, jeton);
            if (lu != sha)
            {
                File.Delete(partiel);
                throw new InvalidDataException("empreinte SHA-256 fausse (" + lu.Substring(0, 12) + "… au lieu de " + sha.Substring(0, 12) + "…)");
            }
            if (!string.IsNullOrEmpty(signataire))
            {
                string refus = Authenticode.Verifier(partiel, signataire);
                if (refus != null)
                {
                    File.Delete(partiel);
                    throw new AuthenticodeRefuse(nom + " : " + refus);
                }
            }
            Natif.Remplacer(partiel, final);
        }
    }
}
