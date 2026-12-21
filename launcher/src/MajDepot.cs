// HNH Launcher : les mises à jour par le dépôt GitHub, partie « installation » (sans réseau).
//
// Au démarrage, le launcher demande la dernière publication à sa source (le dépôt GitHub,
// plus tard ; un dossier rangé pareil pendant les essais), vérifie la signature du manifeste avec
// les clés qu'il porte, compare chaque fichier à ce qui est en place, ne télécharge que les
// contenus qui manquent (avec reprise), vérifie leurs empreintes, puis les pose d'un seul
// mouvement par fichier, en gardant ce qu'il remplace pour savoir revenir en arrière.
// Si la source ne répond pas, rien ne bouge : la version installée est lancée telle quelle.
//
// Interrupteur : rien ici n'est appelé par la fenêtre ni par le démarrage tant que la mise à jour
// par GitHub n'est pas branchée (clé de publication compilée dans le launcher, dépôt et jeton
// choisis par l'utilisateur, réglage « maj_github »). Le launcher actuel marche exactement comme avant.
//
// Dans le dossier d'installation (sur le même disque, pour des déplacements d'un seul geste) :
//   maj-hnh\installee\         le manifeste signé de la version en place
//   maj-hnh\telechargement\    les contenus téléchargés, nommés par leur empreinte (et « .partiel »)
//   maj-hnh\application.json   le journal d'une mise en place en cours (absent le reste du temps)
//   maj-hnh\retour\<version>\  ce qu'a remplacé la mise en place de <version> : de quoi revenir en arrière
//   maj-hnh\mis-de-cote\       ce qu'une réparation ou un retour arrière a trouvé d'inattendu (jamais effacé)
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading;

namespace Hnh
{
    sealed class DepotInjoignable : Exception
    {
        public DepotInjoignable(string message, Exception interne = null) : base(message, interne) { }
    }

    // (Essais seulement : une coupure de courant simulée, que la mise en place ne rattrape pas.)
    sealed class CoupureSimulee : Exception
    {
        public CoupureSimulee() : base("coupure simulée") { }
    }

    sealed class PublicationDistante
    {
        public string Nom = "";          // l'étiquette de la release, ou le nom du dossier
        public byte[] Manifeste;
        public byte[] Signature;
    }

    // D'où viennent les publications.
    interface ISourceDepot
    {
        string Description { get; }
        // La dernière publication. DepotInjoignable (ou une autre erreur) si la source ne répond pas.
        PublicationDistante Derniere(CancellationToken arret);
        // Le contenu d'empreinte « sha256 » de cette publication, lu à partir de « position » (reprise).
        Stream Ouvrir(PublicationDistante p, string sha256, long position, CancellationToken arret);
    }

    // Un dossier rangé comme les releases : un sous-dossier par publication, nommé par sa version,
    // avec hnh-publication.json, hnh-publication.sig et un fichier par contenu, nommé par son empreinte.
    sealed class DepotDossier : ISourceDepot
    {
        readonly string racine;
        long octetsLus;

        public DepotDossier(string racine) { this.racine = Chemins.Propre(racine); }

        public string Description { get { return "le dossier des publications (" + racine + ")"; } }
        public long OctetsLus { get { return Interlocked.Read(ref octetsLus); } }

        public PublicationDistante Derniere(CancellationToken arret)
        {
            if (!Directory.Exists(racine)) throw new DepotInjoignable("dossier introuvable");
            string meilleur = null;
            foreach (string d in Directory.GetDirectories(racine))
            {
                string nom = Path.GetFileName(d);
                if (!ManifestePublication.VersionLisible(nom) || !File.Exists(Path.Combine(d, ManifestePublication.NomFichier))) continue;
                if (meilleur == null || Installation.ComparerVersionsOutil(nom, meilleur) > 0) meilleur = nom;
            }
            if (meilleur == null) throw new DepotInjoignable("aucune publication dans ce dossier");
            string p = Path.Combine(racine, meilleur);
            return new PublicationDistante
            {
                Nom = meilleur,
                Manifeste = LireBorne(Path.Combine(p, ManifestePublication.NomFichier), ManifestePublication.TailleMax),
                Signature = LireBorne(Path.Combine(p, ManifestePublication.NomSignature), Signatures.TailleSignatureMax)
            };
        }

        static byte[] LireBorne(string f, long max)
        {
            var i = new FileInfo(f);
            if (!i.Exists) return null;
            if (i.Length > max) throw new InvalidDataException(Path.GetFileName(f) + " est trop grand (" + Texte.Taille(i.Length) + ")");
            return File.ReadAllBytes(f);
        }

        public Stream Ouvrir(PublicationDistante p, string sha256, long position, CancellationToken arret)
        {
            if (!Manifeste.ShaValide(sha256) || !ManifestePublication.VersionLisible(p.Nom)) throw new ArgumentException("contenu ou publication illisible");
            var s = new FileStream(Path.Combine(racine, p.Nom, sha256.ToLowerInvariant()), FileMode.Open, FileAccess.Read, FileShare.Read, 4096, FileOptions.SequentialScan);
            if (position > 0) s.Seek(position, SeekOrigin.Begin);
            return new FluxCompte(s, n => Interlocked.Add(ref octetsLus, n));
        }
    }

    // Les publications prises sur le PC qui partage, par le partage du launcher (1.5.0 ; maison ou Radmin VPN, chiffré,
    // avec le code) : les autres PC n'ont besoin d'aucun jeton GitHub. Comme pour GitHub, MajDepot contrôle la
    // signature HNH-Publication et chaque empreinte : le PC qui partage ne fait que porter.
    sealed class DepotPartage : ISourceDepot
    {
        public const string PasDePublication = "n'a pas de publication de HNH build à partager";
        readonly SourceReseau src;

        public DepotPartage(SourceReseau src) { this.src = src; }

        public string Description { get { return "le PC qui partage (" + src.Hote + ")"; } }

        public PublicationDistante Derniere(CancellationToken arret)
        {
            arret.ThrowIfCancellationRequested();
            try { return src.Publication(); }
            catch (IOException e) { throw new DepotInjoignable(e.Message, e); }
        }

        public Stream Ouvrir(PublicationDistante p, string sha256, long position, CancellationToken arret)
        {
            arret.ThrowIfCancellationRequested();
            return src.Contenu(p.Nom, sha256, position);
        }
    }

    // Un flux en lecture qui compte ce qui passe.
    sealed class FluxCompte : Stream
    {
        readonly Stream s;
        readonly Action<long> compter;
        public FluxCompte(Stream s, Action<long> compter) { this.s = s; this.compter = compter; }
        public override bool CanRead { get { return true; } }
        public override bool CanSeek { get { return false; } }
        public override bool CanWrite { get { return false; } }
        public override long Length { get { throw new NotSupportedException(); } }
        public override long Position { get { throw new NotSupportedException(); } set { throw new NotSupportedException(); } }
        public override void Flush() { }
        public override int Read(byte[] t, int debut, int n) { int lu = s.Read(t, debut, n); if (lu > 0) compter(lu); return lu; }
        public override long Seek(long o, SeekOrigin g) { throw new NotSupportedException(); }
        public override void SetLength(long v) { throw new NotSupportedException(); }
        public override void Write(byte[] t, int debut, int n) { throw new NotSupportedException(); }
        protected override void Dispose(bool vraiment) { if (vraiment) s.Dispose(); base.Dispose(vraiment); }
    }

    // Une seule mise à jour à la fois par dossier d'installation (deux launchers ouverts sur le même dossier ne
    // déplacent jamais des fichiers en même temps). Le même fil peut le reprendre ; une coupure le libère d'elle-même.
    // (1.6.0, remarque des essais de T6 : le nom porte une empreinte du dossier ; un seul nom pour toute la session
    // Windows faisait attendre l'un sur l'autre deux dossiers sans rapport, des essais ou le vrai launcher.)
    sealed class VerrouMaj : IDisposable
    {
        public const string Occupe = "une autre mise à jour est en cours (un autre launcher ouvert ?) : rien n'a changé.";
        Mutex m;
        VerrouMaj(Mutex m) { this.m = m; }

        public static string Nom(string racine)
        {
            return @"Local\HNH-Launcher-maj-depot-" + Hachage.Octets(Encoding.UTF8.GetBytes(Chemins.Propre(racine ?? "").ToLowerInvariant())).Substring(0, 16);
        }

#if HNH_ESSAIS_160
        // (Le programme d'essai de T6 seulement, jamais dans le launcher publié : l'ancien nom commun, que plus aucun
        // code du launcher ne prend depuis la 1.6.0. EssaisGitHub.cs l'attendait avant chaque partie ; il est donc
        // toujours libre. À retirer quand EssaisGitHub.cs n'en aura plus besoin.)
        public static VerrouMaj Prendre()
        {
            var m = new Mutex(false, @"Local\HNH-Launcher-maj-depot");
            bool pris;
            try { pris = m.WaitOne(0); }
            catch (AbandonedMutexException) { pris = true; }
            if (!pris) { m.Dispose(); return null; }
            return new VerrouMaj(m);
        }
#endif

        public static VerrouMaj Prendre(string racine)
        {
            var m = new Mutex(false, Nom(racine));
            bool pris;
            try { pris = m.WaitOne(0); }
            catch (AbandonedMutexException) { pris = true; }
            if (!pris) { m.Dispose(); return null; }
            return new VerrouMaj(m);
        }

        public void Dispose()
        {
            if (m == null) return;
            try { m.ReleaseMutex(); } catch (ApplicationException) { }
            m.Dispose();
            m = null;
        }
    }

    enum ActionMaj { Garder, Ajouter, Remplacer, Retirer }

    sealed class EtapeMaj
    {
        public ActionMaj Action;
        public string Chemin;
        public FichierPublie Nouveau;     // null pour « Retirer »
        public FichierPublie Ancien;      // l'entrée de la version en place, si elle est connue
    }

    // (1.6.0) Comment comparer : sans le cache des empreintes (« Vérifier les fichiers » relit tout), et quels fichiers
    // attendent (les fichiers tirés du jeu quand le PC qui partage n'est pas là) : ni téléchargés ni posés, et la
    // version en place reste « à jour » sans eux.
    sealed class OptionsPlan
    {
        public bool SansCache;
        public Func<FichierPublie, bool> EnAttente;
    }

    sealed class PlanMaj
    {
        public ManifestePublication Nouveau, Installe;
        public PublicationDistante Publication;
        public readonly List<EtapeMaj> Etapes = new List<EtapeMaj>();
        public readonly List<FichierPublie> ATelecharger = new List<FichierPublie>();    // un par contenu distinct
        public readonly List<FichierPublie> EnAttente = new List<FichierPublie>();       // (1.6.0) à faire venir plus tard (OptionsPlan)
        public long OctetsATelecharger;     // ce qui reste à faire venir (les reprises déduites)
        public long OctetsDejaLa;           // contenus déjà dans le dossier de téléchargement
        public FichierPublie Launcher;      // le launcher de la publication, s'il diffère de celui en place
        public bool LauncherDAbord;         // la publication demande un launcher plus récent que celui-ci

        public int Nombre(ActionMaj a) { return Etapes.Count(e => e.Action == a); }
        public bool RienAFaire { get { return Launcher == null && Etapes.All(e => e.Action == ActionMaj.Garder); } }

        public string Resume()
        {
            return Nouveau.Version + " : " + Nombre(ActionMaj.Garder) + " fichier(s) gardé(s), " + Nombre(ActionMaj.Remplacer) + " remplacé(s), "
                + Nombre(ActionMaj.Ajouter) + " ajouté(s), " + Nombre(ActionMaj.Retirer) + " retiré(s)" + (Launcher != null ? ", nouveau launcher" : "")
                + " ; à télécharger : " + Texte.Taille(OctetsATelecharger) + (OctetsDejaLa > 0 ? " (" + Texte.Taille(OctetsDejaLa) + " déjà là)" : "") + ".";
        }
    }

    enum EtatMaj { AJour, Disponible, Installee, Injoignable, Refusee, Echec, Annulee, LauncherDAbord }

    sealed class ResultatMaj
    {
        public EtatMaj Etat;
        public string Message = "";
        public string VersionInstallee = "";   // avant cet appel
        public string VersionPubliee = "";
        public PlanMaj Plan;
        public long OctetsTelecharges, OctetsRepris;
        public double Secondes;
        public string Code = "";               // (1.6.0) la cause d'un refus ou d'un échec : MajDepot.Code*
    }

    sealed class BilanTelechargement
    {
        public bool Reussi, Annule;
        public string Message = "";
        public long OctetsEcrits, OctetsRepris;
    }

    sealed class PublicationLocale
    {
        public ManifestePublication M;
        public byte[] Manifeste, Signature;
    }

    // Le journal d'une mise en place : écrit avant de toucher au moindre fichier, il dit comment
    // la finir ou la défaire après une coupure. État « en-cours », puis « fini » ; « retour »
    // pendant un retour arrière.
    sealed class JournalApplication
    {
        public string Etat = "en-cours";
        public string VersionAvant = "", VersionApres = "";
        public string Sauvegardes = "";       // relatif à maj-hnh : « retour/<version> » ou « mis-de-cote/<moment> »
        public bool Reparation;
        public long Numero;                   // ordre des mises en place (pour ne garder que les plus récentes)
        public string Date = "";
        public string LauncherEnAttente = ""; // l'empreinte du nouveau launcher, gardé pour sa propre mise à jour
        public readonly List<EtapeJournal> Etapes = new List<EtapeJournal>();

        public string Ecrire()
        {
            var l = new List<object>();
            foreach (EtapeJournal e in Etapes) l.Add(new JsonObjet().Avec("action", e.Action).Avec("chemin", e.Chemin).Avec("sha256", e.Sha256).Avec("taille", e.Taille));
            return Json.Ecrire(new JsonObjet().Avec("format", 1L).Avec("etat", Etat).Avec("version_avant", VersionAvant).Avec("version_apres", VersionApres)
                .Avec("sauvegardes", Sauvegardes).Avec("reparation", Reparation).Avec("numero", Numero).Avec("date", Date).Avec("launcher_en_attente", LauncherEnAttente).Avec("etapes", l));
        }

        public static JournalApplication Lire(string texte)
        {
            object o = Json.Lire(texte);
            var j = new JournalApplication
            {
                Etat = Json.Txt(o, "etat", "") ?? "", VersionAvant = Json.Txt(o, "version_avant", "") ?? "", VersionApres = Json.Txt(o, "version_apres", "") ?? "",
                Sauvegardes = Json.Txt(o, "sauvegardes", "") ?? "", Reparation = Json.Bool(o, "reparation") ?? false, Numero = Json.Entier(o, "numero") ?? 0,
                Date = Json.Txt(o, "date", "") ?? "", LauncherEnAttente = Json.Txt(o, "launcher_en_attente", "") ?? ""
            };
            if ((Json.Entier(o, "format") ?? 0) != 1 || (j.Etat != "en-cours" && j.Etat != "fini" && j.Etat != "retour")) throw new FormatException("journal de mise à jour d'un format inconnu");
            string s = j.Sauvegardes;
            if (Manifeste.CheminSur(s) == null || !(s.StartsWith("retour/", StringComparison.Ordinal) || s.StartsWith("mis-de-cote/", StringComparison.Ordinal))) throw new FormatException("journal de mise à jour : dossier des sauvegardes refusé");
            foreach (object e in Json.Liste(o, "etapes") ?? new List<object>())
            {
                var x = new EtapeJournal { Action = Json.Txt(e, "action", ""), Chemin = Manifeste.CheminSur(Json.Txt(e, "chemin", "")), Sha256 = Json.Txt(e, "sha256", "") ?? "", Taille = Json.Entier(e, "taille") ?? 0 };
                if (x.Chemin == null || Classement.Jamais(x.Chemin) != null || (x.Action != "ajouter" && x.Action != "remplacer" && x.Action != "retirer")) throw new FormatException("journal de mise à jour : étape refusée");
                if (x.Action != "retirer" && !Manifeste.ShaValide(x.Sha256)) throw new FormatException("journal de mise à jour : empreinte illisible");
                j.Etapes.Add(x);
            }
            return j;
        }
    }

    sealed class EtapeJournal
    {
        public string Action;      // « ajouter », « remplacer », « retirer »
        public string Chemin;
        public string Sha256 = ""; // le contenu posé (ajouter, remplacer)
        public long Taille;
    }

    static class MajDepot
    {
        public const string Dossier = "maj-hnh";
        public const int RetoursGardes = 2;
        public const long MargePlace = 256L * 1024 * 1024;

        // (1.6.0) Les causes d'un refus ou d'un échec (ResultatMaj.Code), pour la fenêtre (TelechargementBuild).
        public const string CodeReprise = "reprise", CodeOccupe = "occupe", CodeSignature = "signature", CodeFormat = "format",
            CodePlusAncienne = "plus-ancienne", CodeLauncherMinimum = "launcher-minimum", CodeComparaison = "comparaison", CodeJeu = "jeu";

        // Essais : appelé avant chaque étape de la mise en place, avec son rang.
        public static Action<int> PointDeControle;

        public static string DossierMaj(string racine) { return Path.Combine(Chemins.Propre(racine), Dossier); }
        static string DossierInstallee(string racine) { return Path.Combine(DossierMaj(racine), "installee"); }
        public static string DossierTelechargement(string racine) { return Path.Combine(DossierMaj(racine), "telechargement"); }
        public static string DossierRetour(string racine) { return Path.Combine(DossierMaj(racine), "retour"); }
        static string FichierJournal(string racine) { return Path.Combine(DossierMaj(racine), "application.json"); }
        static string Local(string racine, string chemin) { return Path.Combine(Chemins.Propre(racine), chemin.Replace('/', '\\')); }
        static string Cle(string chemin) { return chemin.ToLowerInvariant(); }
        static string Maintenant() { return DateTime.UtcNow.ToString("yyyy-MM-ddTHH:mm:ss.fffffffZ", CultureInfo.InvariantCulture); }

        // Le jeu (l'outil, VODKA) : on ne touche à rien tant qu'il tourne.
        public static bool JeuEnCours()
        {
            if (Programmes.JeuEnCoursEssai != null) return Programmes.JeuEnCoursEssai();
            if (Programmes.JeuEnCours()) return true;
            try
            {
                Process[] p = Process.GetProcessesByName("vodka").Concat(Process.GetProcessesByName(Gpt.R2Name)).ToArray();
                bool oui = p.Length > 0;
                foreach (Process x in p) x.Dispose();
                return oui;
            }
            catch { return false; }
        }

        // ---------- La version en place ----------

        // (1.6.1, revue de la 1.6.0, N1) La liste des fichiers en place est là, mais illisible : Installee rend null, et
        // « Télécharger le build » la refait (chaque fichier comparé par son empreinte, seuls les différents téléchargés).
        public static bool InstalleeIllisible(string racine)
        {
            return File.Exists(Path.Combine(DossierInstallee(racine), ManifestePublication.NomFichier)) && Installee(racine) == null;
        }

        public static PublicationLocale Installee(string racine)
        {
            string d = DossierInstallee(racine);
            string f = Path.Combine(d, ManifestePublication.NomFichier), s = Path.Combine(d, ManifestePublication.NomSignature);
            if (!File.Exists(f)) return null;
            try
            {
                byte[] m = File.ReadAllBytes(f);
                return new PublicationLocale { M = ManifestePublication.Lire(Encoding.UTF8.GetString(m)), Manifeste = m, Signature = File.Exists(s) ? File.ReadAllBytes(s) : null };
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException || e is FormatException)
            {
                Journal.Alerte("Manifeste de la version en place illisible (" + f + ") : " + e.Message + " ; chaque fichier sera comparé par son empreinte.");
                return null;
            }
        }

        // ---------- Le plan ----------

        // L'empreinte du fichier en place ; null s'il manque ; « taille:<n> » s'il n'a pas la taille attendue (pas besoin de le relire).
        static string ShaLocal(string fichier, string cle, long tailleAttendue, CacheEmpreintes cache, CancellationToken arret)
        {
            var i = new FileInfo(fichier);
            if (!i.Exists) return null;
            if (i.Length != tailleAttendue) return "taille:" + i.Length;
            string connu = cache != null ? cache.Chercher(cle, i.Length, i.LastWriteTimeUtc) : null;
            if (connu != null) return connu;
            string sha = Hachage.Fichier(fichier, null, arret);
            if (cache != null) cache.Noter(cle, i.Length, i.LastWriteTimeUtc, sha);
            return sha;
        }

        static bool ContenuPret(string dossierTel, FichierPublie f)
        {
            var i = new FileInfo(Path.Combine(dossierTel, f.Sha256));
            return i.Exists && i.Length == f.Taille;
        }

        // Le launcher de la publication remplace-t-il celui en place (qui est différent) ? Oui s'il manque, ou si la
        // publication ne dit pas sa version ; non (1.6.0) s'il est plus ancien que celui en place.
        static bool LauncherUtile(string enPlace, string shaEnPlace, string versionPubliee)
        {
            if (shaEnPlace == null || string.IsNullOrEmpty(versionPubliee)) return true;
            string v = Installation.VersionExe(enPlace);
            return string.IsNullOrEmpty(v) || Appli.Comparer(versionPubliee, v) >= 0;
        }

        public static PlanMaj Planifier(string racine, ManifestePublication nouveau, ManifestePublication installe, PublicationDistante publication, CacheEmpreintes cache, CancellationToken arret, OptionsPlan options = null)
        {
            Func<FichierPublie, bool> enAttente = options != null ? options.EnAttente : null;
            racine = Chemins.Propre(racine);
            var p = new PlanMaj { Nouveau = nouveau, Installe = installe, Publication = publication };
            string tel = DossierTelechargement(racine);
            var prevus = new HashSet<string>(StringComparer.Ordinal);
            Action<FichierPublie> aFaireVenir = f =>
            {
                if (!prevus.Add(f.Sha256)) return;
                if (ContenuPret(tel, f)) { p.OctetsDejaLa += f.Taille; return; }
                p.ATelecharger.Add(f);
                p.OctetsATelecharger += f.Taille - Copie.ReprisePossible(Path.Combine(tel, f.Sha256), f.Taille);
            };
            foreach (FichierPublie f in nouveau.Fichiers)
            {
                arret.ThrowIfCancellationRequested();
                string sha = ShaLocal(Local(racine, f.Chemin), Cle(f.Chemin), f.Taille, cache, arret);
                if (f.EstLauncher)
                {
                    // (Le launcher se remplace par son propre programme de mise à jour, qui sait revenir en arrière.)
                    if (sha != f.Sha256 && LauncherUtile(Local(racine, f.Chemin), sha, nouveau.LauncherVersion)) { p.Launcher = f; aFaireVenir(f); }
                    continue;
                }
                if (sha != f.Sha256 && enAttente != null && enAttente(f)) { p.EnAttente.Add(f); continue; }
                var e = new EtapeMaj { Chemin = f.Chemin, Nouveau = f, Ancien = installe != null ? installe.Chercher(f.Chemin) : null };
                if (sha == f.Sha256) e.Action = ActionMaj.Garder;
                else { e.Action = sha == null ? ActionMaj.Ajouter : ActionMaj.Remplacer; aFaireVenir(f); }
                p.Etapes.Add(e);
            }
            if (installe != null)
            {
                bool garderVc = GarderVc(nouveau);
                foreach (FichierPublie a in installe.Fichiers)
                    if (!a.EstLauncher && nouveau.Chercher(a.Chemin) == null && File.Exists(Local(racine, a.Chemin)) && !(garderVc && GardeSurCePc(a.Chemin)))
                        p.Etapes.Add(new EtapeMaj { Action = ActionMaj.Retirer, Chemin = a.Chemin, Ancien = a });
            }
            if (!string.IsNullOrEmpty(nouveau.LauncherMinimum) && Appli.Comparer(Appli.VersionTexte, nouveau.LauncherMinimum) < 0) p.LauncherDAbord = true;
            if (cache != null) cache.Enregistrer();
            return p;
        }

        // (1.7.0, paragraphe 7) Ce qu'une publication sans eux ne retire pas d'un PC : les trois DLL du runtime Visual C++ et leur
        // notice, posées à côté de vodka.exe par les publications 1.6.x. vodka.exe s'en sert si Windows n'a pas le runtime ; la
        // 1.7.0 ne les publie plus (chaque PC prend celui de Microsoft), mais un PC qui les a les garde.
        // Seulement à côté de NOTRE vodka.exe (compilé avec le même Visual C++ que ces DLL, 14.44). Le vodka.exe de la release de
        // VODKA est compilé par son auteur avec son propre Visual C++ (14.51 pour la 0.7.1) : Microsoft demande un runtime au
        // moins aussi récent que l'outil qui a compilé le programme, et des DLL posées à côté passent avant celles de Windows. Pour
        // lui, elles partent donc avec la mise à jour (la version d'avant les garde, pour le retour arrière) ; le runtime de
        // Windows prend le relais, et s'il est trop ancien, le launcher le dit (InstallUnClic.ManqueVc) avec le lien de Microsoft.
        public static bool GarderVc(ManifestePublication nouveau)
        {
            return !nouveau.Fichiers.Any(f => f.DeLaReleaseVodka && string.Equals(Path.GetFileName(f.Chemin), "vodka.exe", StringComparison.OrdinalIgnoreCase));
        }

        public static bool GardeSurCePc(string chemin)
        {
            string n = Path.GetFileName(chemin ?? "");
            return Classement.EstRuntimeVc(n) || string.Equals(n, Publication.NoticeVc, StringComparison.OrdinalIgnoreCase);
        }

        // ---------- Vérifier, télécharger, poser ----------

        static ResultatMaj Fin(ResultatMaj r, EtatMaj etat, string message, Stopwatch sw)
        {
            r.Etat = etat;
            r.Message = message;
            r.Secondes = sw.Elapsed.TotalSeconds;
            if (etat == EtatMaj.Echec || etat == EtatMaj.Refusee) Journal.Alerte("Mise à jour par le dépôt : " + etat + " : " + message);
            else Journal.Info("Mise à jour par le dépôt : " + etat + " : " + message);
            return r;
        }

        // Ce que la source propose, comparé à ce qui est en place. Ne change rien (sauf finir ou défaire
        // une mise en place laissée en plan par une coupure).
        public static ResultatMaj Verifier(string racine, ISourceDepot source, bool retourExplicite, CancellationToken arret, OptionsPlan options = null)
        {
            var sw = Stopwatch.StartNew();
            racine = Chemins.Propre(racine);
            var r = new ResultatMaj();
            string reste = Reprendre(racine);
            PublicationLocale installee = Installee(racine);
            r.VersionInstallee = installee != null ? installee.M.Version : "";
            string enPlace = installee != null ? "la version installée (" + installee.M.Version + ") est lancée telle quelle" : "ce qui est installé est lancé tel quel";
            if (reste != null)
            {
                r.Code = reste == VerrouMaj.Occupe ? CodeOccupe : CodeReprise;
                return Fin(r, EtatMaj.Echec, "une mise à jour interrompue reste à défaire : " + reste, sw);
            }

            PublicationDistante p;
            try { p = source.Derniere(arret); }
            catch (OperationCanceledException) { return Fin(r, EtatMaj.Annulee, "recherche arrêtée : " + enPlace + ".", sw); }
            catch (Exception e) { return Fin(r, EtatMaj.Injoignable, source.Description + " ne répond pas (" + e.Message + ") : " + enPlace + ".", sw); }
            if (p == null || p.Manifeste == null) return Fin(r, EtatMaj.Injoignable, source.Description + " ne donne aucun manifeste : " + enPlace + ".", sw);

            string refus = Signatures.Verifier(p.Manifeste, p.Signature, Signatures.ClesDeConfiance());
            if (refus != null) { r.Code = CodeSignature; return Fin(r, EtatMaj.Refusee, "publication « " + p.Nom + " » refusée : " + refus + ". Rien n'est téléchargé ; " + enPlace + ".", sw); }
            ManifestePublication m;
            try { m = ManifestePublication.Lire(Encoding.UTF8.GetString(p.Manifeste)); }
            catch (FormatException e) { r.Code = CodeFormat; return Fin(r, EtatMaj.Refusee, "publication « " + p.Nom + " » refusée : " + e.Message + ". Rien n'est téléchargé ; " + enPlace + ".", sw); }
            r.VersionPubliee = m.Version;
            if (installee != null && (Installation.ComparerVersionsOutil(m.Version, installee.M.Version) ?? 0) < 0 && !retourExplicite)
            {
                r.Code = CodePlusAncienne;
                return Fin(r, EtatMaj.Refusee, "la publication " + m.Version + " est plus ancienne que la version installée (" + installee.M.Version + ") : elle ne s'installe que sur demande expresse.", sw);
            }

            CacheEmpreintes cache = options != null && options.SansCache ? null : CacheEmpreintes.Charger(racine);
            try { r.Plan = Planifier(racine, m, installee != null ? installee.M : null, p, cache, arret, options); }
            catch (OperationCanceledException) { return Fin(r, EtatMaj.Annulee, "comparaison arrêtée.", sw); }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { r.Code = CodeComparaison; return Fin(r, EtatMaj.Echec, "comparaison impossible : " + e.Message, sw); }
            if (r.Plan.LauncherDAbord && r.Plan.Launcher == null)
            {
                r.Code = CodeLauncherMinimum;
                return Fin(r, EtatMaj.Refusee, "la publication " + m.Version + " demande le launcher " + m.LauncherMinimum + " ou plus récent, et n'en apporte pas : elle est refusée.", sw);
            }
            if (r.Plan.LauncherDAbord)
                return Fin(r, EtatMaj.LauncherDAbord, "la publication " + m.Version + " demande d'abord le nouveau launcher (" + m.LauncherMinimum + " ou plus) : il se met en place, puis la mise à jour reprend.", sw);
            if (r.Plan.RienAFaire && installee != null && installee.M.Version == m.Version)
                return Fin(r, EtatMaj.AJour, "à jour : " + m.Version + ".", sw);
            return Fin(r, EtatMaj.Disponible, r.Plan.Resume(), sw);
        }

        // Fait venir les contenus qui manquent dans maj-hnh\telechargement : chacun reprend où il en
        // était, et n'y prend son nom (son empreinte) qu'une fois vérifié.
        public static BilanTelechargement Telecharger(PlanMaj p, ISourceDepot source, string racine, Suivi suivi, CancellationToken arret)
        {
            using (VerrouMaj v = VerrouMaj.Prendre(racine))
            {
                if (v == null) return new BilanTelechargement { Message = VerrouMaj.Occupe };
                return TelechargerSousVerrou(p, source, racine, suivi, arret);
            }
        }

        static BilanTelechargement TelechargerSousVerrou(PlanMaj p, ISourceDepot source, string racine, Suivi suivi, CancellationToken arret)
        {
            var b = new BilanTelechargement();
            string tel = DossierTelechargement(racine);
            Directory.CreateDirectory(tel);
            long libre = Chemins.PlaceLibre(tel);
            if (libre >= 0 && libre < p.OctetsATelecharger + MargePlace)
            {
                b.Message = "pas assez de place sur le disque : " + Texte.Taille(p.OctetsATelecharger) + " à télécharger, " + Texte.Taille(libre) + " de libre.";
                return b;
            }
            if (suivi != null) suivi.Commencer("Téléchargement de " + p.Nouveau.Version, p.OctetsATelecharger, p.ATelecharger.Count);
            foreach (FichierPublie f in p.ATelecharger)
            {
                if (ContenuPret(tel, f)) continue;
                FichierPublie g = f;
                if (suivi != null) suivi.Courant = f.Chemin;
                ResultatCopie r = Copie.Copier(pos => source.Ouvrir(p.Publication, g.Sha256, pos, arret), Path.Combine(tel, f.Sha256), f.Taille, f.Sha256, DateTime.MinValue, suivi, arret);
                b.OctetsEcrits += r.OctetsEcrits;
                b.OctetsRepris += r.OctetsRepris;
                if (r.Annule) { b.Annule = true; b.Message = "téléchargement arrêté ; il reprendra où il en était."; return b; }
                if (!r.Reussi) { b.Message = f.Chemin + " : " + r.Erreur; return b; }
            }
            b.Reussi = true;
            b.Message = "contenus prêts (" + Texte.Taille(b.OctetsEcrits) + " téléchargés" + (b.OctetsRepris > 0 ? ", " + Texte.Taille(b.OctetsRepris) + " repris" : "") + ").";
            return b;
        }

        // Le tout : vérifier, télécharger, poser. Si la source ne répond pas, rien ne bouge.
        public static ResultatMaj MettreAJour(string racine, ISourceDepot source, bool retourExplicite, Suivi suivi, CancellationToken arret)
        {
            var sw = Stopwatch.StartNew();
            if (JeuEnCours()) return Fin(new ResultatMaj { Code = CodeJeu }, EtatMaj.Refusee, "le jeu tourne : la mise à jour attendra qu'il soit fermé.", sw);
            ResultatMaj r = Verifier(racine, source, retourExplicite, arret);
            if (r.Etat != EtatMaj.Disponible) return r;
            BilanTelechargement t = Telecharger(r.Plan, source, racine, suivi, arret);
            r.OctetsTelecharges = t.OctetsEcrits;
            r.OctetsRepris = t.OctetsRepris;
            if (!t.Reussi) return Fin(r, t.Annule ? EtatMaj.Annulee : EtatMaj.Echec, t.Message + " Rien n'a changé dans l'installation.", sw);
            string erreur = Appliquer(r.Plan, racine, arret);
            if (erreur != null) return Fin(r, EtatMaj.Echec, erreur, sw);
            return Fin(r, EtatMaj.Installee, r.Plan.Nouveau.Version + " est en place (" + r.Plan.Resume() + ")" + (r.Plan.Launcher != null ? " Le nouveau launcher attend sa propre mise à jour." : ""), sw);
        }

        // Pose la nouvelle version. null si c'est fait ; sinon la raison, et l'installation est comme avant.
        public static string Appliquer(PlanMaj p, string racine, CancellationToken arret)
        {
            using (VerrouMaj v = VerrouMaj.Prendre(racine))
            {
                if (v == null) return VerrouMaj.Occupe;
                return AppliquerSousVerrou(p, racine, arret);
            }
        }

        static string AppliquerSousVerrou(PlanMaj p, string racine, CancellationToken arret)
        {
            racine = Chemins.Propre(racine);
            if (JeuEnCours()) return "le jeu tourne : la mise à jour attendra qu'il soit fermé.";
            if (p.LauncherDAbord) return "le nouveau launcher doit d'abord se mettre en place.";
            string reste = ReprendreSousVerrou(racine);
            if (reste != null) return "une mise à jour interrompue reste à défaire : " + reste;
            string tel = DossierTelechargement(racine);

            // 1. Chaque contenu, revérifié juste avant d'être posé.
            var etapes = p.Etapes.Where(e => e.Action != ActionMaj.Garder).ToList();
            var derniere = new Dictionary<string, int>(StringComparer.Ordinal);
            for (int i = 0; i < etapes.Count; i++) if (etapes[i].Nouveau != null) derniere[etapes[i].Nouveau.Sha256] = i;
            foreach (EtapeMaj e in etapes)
            {
                if (e.Nouveau == null || derniere[e.Nouveau.Sha256] != etapes.IndexOf(e)) continue;
                string f = Path.Combine(tel, e.Nouveau.Sha256);
                bool bon = false;
                try { bon = File.Exists(f) && new FileInfo(f).Length == e.Nouveau.Taille && Hachage.Fichier(f, null, arret) == e.Nouveau.Sha256; }
                catch (OperationCanceledException) { return "mise en place arrêtée avant de commencer : rien n'a changé."; }
                catch (Exception x) when (x is IOException || x is UnauthorizedAccessException) { }
                if (!bon)
                {
                    try { if (File.Exists(f)) File.Delete(f); } catch { }
                    return "le contenu de « " + e.Chemin + " » manque ou est abîmé dans le dossier de téléchargement : rien n'a changé ; il sera téléchargé de nouveau.";
                }
            }

            // 2. Le journal et les manifestes, avant de toucher au moindre fichier.
            bool reparation = p.Installe != null && p.Installe.Version == p.Nouveau.Version;
            var j = new JournalApplication
            {
                VersionAvant = p.Installe != null ? p.Installe.Version : "", VersionApres = p.Nouveau.Version, Reparation = reparation,
                Sauvegardes = reparation ? "mis-de-cote/" + DateTime.Now.ToString("yyyyMMdd-HHmmss-fff", CultureInfo.InvariantCulture) + "-reparation" : "retour/" + p.Nouveau.Version,
                Numero = ProchainNumero(racine), Date = Maintenant(), LauncherEnAttente = p.Launcher != null ? p.Launcher.Sha256 : ""
            };
            string sauvegardes = Path.Combine(DossierMaj(racine), j.Sauvegardes.Replace('/', '\\'));
            try
            {
                if (Directory.Exists(sauvegardes)) Directory.Delete(sauvegardes, true);   // (un ancien point de retour vers cette même version)
                Directory.CreateDirectory(sauvegardes);
                if (!reparation)
                {
                    PublicationLocale avant = Installee(racine);
                    if (avant != null)
                    {
                        Publication.EcrireAtomique(Path.Combine(sauvegardes, "avant.json"), avant.Manifeste);
                        if (avant.Signature != null) Publication.EcrireAtomique(Path.Combine(sauvegardes, "avant.sig"), avant.Signature);
                    }
                    Publication.EcrireAtomique(Path.Combine(sauvegardes, "apres.json"), p.Publication.Manifeste);
                    Publication.EcrireAtomique(Path.Combine(sauvegardes, "apres.sig"), p.Publication.Signature ?? new byte[0]);
                }
                foreach (EtapeMaj e in etapes)
                {
                    string action = e.Action == ActionMaj.Retirer ? "retirer" : (File.Exists(Local(racine, e.Chemin)) ? "remplacer" : "ajouter");
                    j.Etapes.Add(new EtapeJournal { Action = action, Chemin = e.Chemin, Sha256 = e.Nouveau != null ? e.Nouveau.Sha256 : "", Taille = e.Nouveau != null ? e.Nouveau.Taille : 0 });
                }
                EcrireJournal(racine, j);
            }
            catch (Exception x) when (x is IOException || x is UnauthorizedAccessException)
            {
                try { if (Directory.Exists(sauvegardes)) Directory.Delete(sauvegardes, true); } catch { }
                return "impossible de préparer la mise en place (" + x.Message + ") : rien n'a changé.";
            }

            // 3. Les fichiers, un déplacement d'un seul geste chacun.
            try
            {
                for (int i = 0; i < j.Etapes.Count; i++)
                {
                    arret.ThrowIfCancellationRequested();
                    Action<int> point = PointDeControle;
                    if (point != null) point(i);
                    EtapeJournal e = j.Etapes[i];
                    string cible = Local(racine, e.Chemin);
                    if (e.Action != "ajouter" && File.Exists(cible)) Deplacer(cible, Path.Combine(sauvegardes, "fichiers", e.Chemin.Replace('/', '\\')));
                    if (e.Action != "retirer") Poser(Path.Combine(tel, e.Sha256), cible, derniere[e.Sha256] == i);
                }
                j.Etat = "fini";
                EcrireJournal(racine, j);
            }
            catch (Exception x) when (!(x is CoupureSimulee))
            {
                Journal.Erreur("Mise en place de " + j.VersionApres + " arrêtée : retour à ce qu'il y avait avant", x);
                string defait = Defaire(racine, j);
                if (defait == null) { try { File.Delete(FichierJournal(racine)); } catch { } }
                return "la mise en place s'est arrêtée (" + x.Message + ") ; " + (defait == null ? "tout est revenu comme avant." : "ATTENTION, retour incomplet : " + defait);
            }
            Finir(racine, j);
            return null;
        }

        static void Deplacer(string de, string vers)
        {
            Directory.CreateDirectory(Path.GetDirectoryName(vers));
            Natif.Remplacer(de, vers);
        }

        // Le dernier fichier qui prend un contenu le prend par déplacement ; les autres, par copie.
        static void Poser(string contenu, string cible, bool dernier)
        {
            Directory.CreateDirectory(Path.GetDirectoryName(cible));
            if (dernier) { Natif.Remplacer(contenu, cible); return; }
            string tmp = cible + ".tmp-hnh";
            File.Copy(contenu, tmp, true);
            using (var f = new FileStream(tmp, FileMode.Open, FileAccess.ReadWrite, FileShare.None)) f.Flush(true);
            Natif.Remplacer(tmp, cible);
        }

        static void EcrireJournal(string racine, JournalApplication j)
        {
            Publication.EcrireAtomique(FichierJournal(racine), new UTF8Encoding(false).GetBytes(j.Ecrire()));
        }

        static long ProchainNumero(string racine)
        {
            long n = 0;
            foreach (KeyValuePair<string, JournalApplication> r in Retours(racine)) n = Math.Max(n, r.Value.Numero);
            return n + 1;
        }

        // Les points de retour gardés, du plus récent au plus ancien.
        public static List<KeyValuePair<string, JournalApplication>> Retours(string racine)
        {
            var l = new List<KeyValuePair<string, JournalApplication>>();
            string d = DossierRetour(racine);
            if (!Directory.Exists(d)) return l;
            foreach (string r in Directory.GetDirectories(d))
            {
                string f = Path.Combine(r, "application.json");
                try { if (File.Exists(f)) l.Add(new KeyValuePair<string, JournalApplication>(r, JournalApplication.Lire(File.ReadAllText(f, Encoding.UTF8)))); }
                catch (Exception e) when (e is IOException || e is FormatException || e is UnauthorizedAccessException) { }
            }
            return l.OrderByDescending(x => x.Value.Numero).ToList();
        }

        // La fin d'une mise en place : la version en place est notée, le journal rangé avec ses
        // sauvegardes (il sert au retour arrière), les téléchargements vidés, les vieux retours retirés.
        static void Finir(string racine, JournalApplication j)
        {
            string sauvegardes = Path.Combine(DossierMaj(racine), j.Sauvegardes.Replace('/', '\\'));
            if (!j.Reparation)
            {
                string apres = Path.Combine(sauvegardes, "apres.json");
                if (File.Exists(apres))
                {
                    Publication.EcrireAtomique(Path.Combine(DossierInstallee(racine), ManifestePublication.NomFichier), File.ReadAllBytes(apres));
                    Publication.EcrireAtomique(Path.Combine(DossierInstallee(racine), ManifestePublication.NomSignature), File.ReadAllBytes(Path.Combine(sauvegardes, "apres.sig")));
                }
            }
            try
            {
                CacheEmpreintes cache = CacheEmpreintes.Charger(racine);
                foreach (EtapeJournal e in j.Etapes)
                {
                    if (e.Action == "retirer") { cache.Oublier(Cle(e.Chemin)); continue; }
                    var i = new FileInfo(Local(racine, e.Chemin));
                    if (i.Exists) cache.Noter(Cle(e.Chemin), i.Length, i.LastWriteTimeUtc, e.Sha256);
                }
                cache.Enregistrer();
            }
            catch (Exception e) { Journal.Erreur("Empreintes de la mise à jour non notées", e); }
            string journal = FichierJournal(racine);
            if (j.Reparation) File.Delete(journal);
            else Natif.Remplacer(journal, Path.Combine(sauvegardes, "application.json"));
            ViderTelechargements(racine, j.LauncherEnAttente);
            Elaguer(racine);
            Journal.Info("Mise à jour : " + j.VersionApres + (j.Reparation ? " réparée" : " en place") + " (" + j.Etapes.Count + " fichier(s) changé(s)).");
        }

        static void ViderTelechargements(string racine, string garder)
        {
            string tel = DossierTelechargement(racine);
            if (!Directory.Exists(tel)) return;
            foreach (string f in Directory.GetFiles(tel))
            {
                if (!string.IsNullOrEmpty(garder) && Path.GetFileName(f).Equals(garder, StringComparison.OrdinalIgnoreCase)) continue;
                try { File.Delete(f); } catch (Exception e) { Journal.Alerte("Téléchargement non retiré (" + f + ") : " + e.Message); }
            }
        }

        static void Elaguer(string racine)
        {
            foreach (KeyValuePair<string, JournalApplication> r in Retours(racine).Skip(RetoursGardes))
            {
                try { Directory.Delete(r.Key, true); Journal.Info("Ancien point de retour retiré : " + Path.GetFileName(r.Key)); }
                catch (Exception e) { Journal.Alerte("Ancien point de retour non retiré (" + r.Key + ") : " + e.Message); }
            }
        }

        // Défait les étapes d'un journal, de la dernière à la première. Sert après une coupure, après
        // une erreur pendant la mise en place, et pour le retour arrière. Chaque étape se défait sans
        // dommage même si elle n'avait pas été faite (ou à moitié). null si tout est revenu.
        static string Defaire(string racine, JournalApplication j)
        {
            string tel = DossierTelechargement(racine);
            string sauvegardes = Path.Combine(DossierMaj(racine), j.Sauvegardes.Replace('/', '\\'));
            string deCote = null;
            var problemes = new List<string>();
            for (int i = j.Etapes.Count - 1; i >= 0; i--)
            {
                EtapeJournal e = j.Etapes[i];
                string cible = Local(racine, e.Chemin);
                string copie = Path.Combine(sauvegardes, "fichiers", e.Chemin.Replace('/', '\\'));
                try
                {
                    if (File.Exists(cible + ".tmp-hnh")) File.Delete(cible + ".tmp-hnh");   // (une copie à moitié faite, par nous)
                    bool sauvegarde = File.Exists(copie);
                    if (File.Exists(cible) && (e.Action == "ajouter" || sauvegarde))
                    {
                        // Le fichier posé par la mise à jour retourne dans les téléchargements (une
                        // nouvelle tentative n'aura rien à refaire venir) ; un fichier inattendu (venu
                        // d'ailleurs, ou là où un fichier avait été retiré) est mis de côté, jamais effacé.
                        var info = new FileInfo(cible);
                        bool notre = e.Action != "retirer" && info.Length == e.Taille && Hachage.Fichier(cible, null, CancellationToken.None) == e.Sha256;
                        if (notre)
                        {
                            Directory.CreateDirectory(tel);
                            string cache = Path.Combine(tel, e.Sha256);
                            if (File.Exists(cache)) File.Delete(cible); else Natif.Remplacer(cible, cache);
                        }
                        else
                        {
                            if (deCote == null) deCote = Path.Combine(DossierMaj(racine), "mis-de-cote", DateTime.Now.ToString("yyyyMMdd-HHmmss-fff", CultureInfo.InvariantCulture) + "-retour");
                            Deplacer(cible, Path.Combine(deCote, e.Chemin.Replace('/', '\\')));
                        }
                    }
                    if (sauvegarde) Deplacer(copie, cible);
                }
                catch (Exception x) when (x is IOException || x is UnauthorizedAccessException) { problemes.Add(e.Chemin + " : " + x.Message); }
            }
            if (problemes.Count > 0)
            {
                foreach (string pb in problemes) Journal.Erreur("Retour arrière incomplet : " + pb);
                return problemes.Count + " fichier(s) non remis : " + string.Join(" ; ", problemes.Take(3));
            }
            try { if (Directory.Exists(sauvegardes)) Directory.Delete(sauvegardes, true); }
            catch (Exception x) { Journal.Alerte("Dossier des sauvegardes non retiré (" + sauvegardes + ") : " + x.Message); }
            return null;
        }

        // Au démarrage (et avant toute mise à jour) : une mise en place coupée est défaite, une mise
        // en place finie est rangée, un retour arrière coupé est mené au bout. null si tout est en ordre.
        public static string Reprendre(string racine)
        {
            using (VerrouMaj v = VerrouMaj.Prendre(racine))
            {
                if (v == null) return VerrouMaj.Occupe;
                return ReprendreSousVerrou(racine);
            }
        }

        static string ReprendreSousVerrou(string racine)
        {
            racine = Chemins.Propre(racine);
            string f = FichierJournal(racine);
            if (!File.Exists(f)) return null;
            if (JeuEnCours()) return "le jeu tourne : la mise à jour interrompue sera défaite quand il sera fermé.";
            JournalApplication j;
            try { j = JournalApplication.Lire(File.ReadAllText(f, Encoding.UTF8)); }
            catch (Exception e) when (e is IOException || e is FormatException || e is UnauthorizedAccessException) { return "journal de mise à jour illisible (" + f + ") : " + e.Message; }
            try
            {
                if (j.Etat == "fini") { Finir(racine, j); return null; }
                if (j.Etat == "retour") return MenerRetour(racine, j);
                Journal.Alerte("Mise en place de " + j.VersionApres + " coupée en route : retour à ce qu'il y avait avant.");
                string defait = Defaire(racine, j);
                if (defait != null) return defait;
                File.Delete(f);
                Journal.Info("Mise en place coupée défaite : " + (j.VersionAvant.Length > 0 ? j.VersionAvant : "l'installation d'avant") + " est de nouveau en place.");
                return null;
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { return e.Message; }
        }

        // Revient à la version d'avant la dernière mise à jour, avec ce qui a été gardé (sans réseau).
        // null si c'est fait ; sinon la raison (et rien n'a changé).
        public static string RetourArriere(string racine)
        {
            using (VerrouMaj v = VerrouMaj.Prendre(racine))
            {
                if (v == null) return VerrouMaj.Occupe;
                return RetourArriereSousVerrou(racine);
            }
        }

        static string RetourArriereSousVerrou(string racine)
        {
            racine = Chemins.Propre(racine);
            if (JeuEnCours()) return "le jeu tourne : le retour arrière attendra qu'il soit fermé.";
            string reste = ReprendreSousVerrou(racine);
            if (reste != null) return "une mise à jour interrompue reste à défaire : " + reste;
            PublicationLocale installee = Installee(racine);
            if (installee == null) return "aucune version installée par le dépôt : rien à défaire.";
            string retour = Path.Combine(DossierRetour(racine), installee.M.Version);
            string fj = Path.Combine(retour, "application.json");
            if (!File.Exists(fj) || !File.Exists(Path.Combine(retour, "avant.json"))) return "aucune version précédente n'est gardée sur ce PC (il en garde " + RetoursGardes + ").";
            JournalApplication j;
            try { j = JournalApplication.Lire(File.ReadAllText(fj, Encoding.UTF8)); }
            catch (Exception e) when (e is IOException || e is FormatException || e is UnauthorizedAccessException) { return "point de retour illisible : " + e.Message; }
            j.Etat = "retour";
            try { EcrireJournal(racine, j); }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { return "impossible de commencer le retour arrière : " + e.Message; }
            string r = MenerRetour(racine, j);
            if (r == null) Journal.Info("Retour arrière : " + j.VersionApres + " défaite, " + j.VersionAvant + " de nouveau en place.");
            return r;
        }

        static string MenerRetour(string racine, JournalApplication j)
        {
            string sauvegardes = Path.Combine(DossierMaj(racine), j.Sauvegardes.Replace('/', '\\'));
            string avant = Path.Combine(sauvegardes, "avant.json");
            if (File.Exists(avant))
            {
                Publication.EcrireAtomique(Path.Combine(DossierInstallee(racine), ManifestePublication.NomFichier), File.ReadAllBytes(avant));
                string sig = Path.Combine(sauvegardes, "avant.sig");
                if (File.Exists(sig)) Publication.EcrireAtomique(Path.Combine(DossierInstallee(racine), ManifestePublication.NomSignature), File.ReadAllBytes(sig));
            }
            string defait = Defaire(racine, j);
            if (defait != null) return defait;
            File.Delete(FichierJournal(racine));
            return null;
        }
    }
}
