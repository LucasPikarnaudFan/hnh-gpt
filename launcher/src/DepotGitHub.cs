// HNH Launcher 1.6.0 : le dépôt GitHub comme source des publications (exigence 6.8 ; plan 1.6.0, A.2).
//
// Le launcher essaie d'abord sans compte : releases/latest/download/hnh-publication.json (ces adresses ne passent
// pas par l'API : elles ne comptent pas dans les 60 demandes par heure sans compte). La redirection de GitHub donne
// l'étiquette de la release ; le manifeste, sa signature et chaque contenu se prennent ensuite à
// releases/download/<étiquette>/<nom> : une release publiée pendant le téléchargement ne le casse pas.
// Si GitHub répond 404, le dépôt ne se lit pas sans compte : le jeton de ce PC (DPAPI, JetonGitHub) passe par l'API
// (releases/latest, puis releases/assets/<id> avec Accept: application/octet-stream).
// Contrôles : la signature HNH-Publication du manifeste avant tout, puis le SHA-256 de chaque contenu (MajDepot) :
// celui qui prendrait le compte GitHub ne pourrait pas publier un build.
//
// Les redirections sont suivies à la main : l'en-tête Authorization ne part qu'avec la première demande, et
// seulement vers l'API de GitHub ; jamais vers l'hôte d'une redirection (le stockage des fichiers). Seulement
// https, vers GitHub et NuGet, certificats validés par Windows (aucune dérogation). GitHub injoignable : la
// version installée reste telle quelle (Derniere s'arrête au bout de BudgetMs, 5 s au démarrage).
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Net;
using System.Reflection;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using Microsoft.Win32;

namespace Hnh
{
    // Où sont GitHub et son API. Un essai les remplace par un faux GitHub sur 127.0.0.1.
    sealed class AdressesGitHub
    {
        public string Web = "https://github.com";
        public string Api = "https://api.github.com";
        public static readonly AdressesGitHub Reelles = new AdressesGitHub();

        public Uri UriWeb { get { return new Uri(Web.TrimEnd('/') + "/"); } }
        public Uri UriApi { get { return new Uri(Api.TrimEnd('/') + "/"); } }
    }

    // Le réseau ne répond pas, ou la connexion a été coupée en route : on réessaiera, rien n'est perdu.
    sealed class ReseauCoupe : IOException
    {
        public ReseauCoupe(string message, Exception interne = null) : base(message, interne) { }
    }

    // Le serveur refuse (404, 401, 403 sans limite, adresse ou redirection refusée : Statut 0) : réessayer ne servirait à rien.
    sealed class RefusHttp : IOException
    {
        public readonly int Statut;
        public RefusHttp(int statut, string message, Exception interne = null) : base(message, interne) { Statut = statut; }
    }

    // La source ne donne pas ce contenu pour l'instant (une erreur de lecture de son côté) : on réessaiera.
    sealed class SourceIndisponible : IOException
    {
        public SourceIndisponible(string message, Exception interne = null) : base(message, interne) { }
    }

    // GitHub limite les demandes (403 ou 429, avec Retry-After ou X-RateLimit-Remaining: 0) : attendre jusqu'à
    // « Reprise », une fois, jamais en boucle.
    sealed class LimiteGitHub : IOException
    {
        public readonly DateTime Reprise;   // UTC
        public LimiteGitHub(string message, DateTime reprise) : base(message) { Reprise = reprise; }
    }

    // Une demande HTTP : ce qui part avec elle.
    sealed class DemandeHttp
    {
        public string Methode = "GET";
        public string Accept = "*/*";
        public string Jeton;            // le jeton GitHub (Bearer), seulement vers OrigineJeton, seulement au premier saut
        public Uri OrigineJeton;        // l'API de GitHub
        public bool Api;                // X-GitHub-Api-Version
        public long Position;           // Range: bytes=<Position>- (0 : tout)
        public long FinIncluse = -1;    // -1 : jusqu'à la fin
        public byte[] Corps;            // POST
        public string TypeCorps;
        public int DelaiMs = Http.DelaiMs;
    }

    // Une réponse HTTP : le statut, les en-têtes, et le corps à lire. La fermer ferme la connexion.
    sealed class ReponseHttp : IDisposable
    {
        public readonly int Statut;
        public readonly Uri Adresse;
        public readonly WebHeaderCollection Entetes;
        public readonly long Longueur;     // Content-Length (-1 : non dit)
        readonly HttpWebResponse rep;
        readonly CancellationToken arret;
        CancellationTokenRegistration abandon;
        Stream corps;

        internal ReponseHttp(HttpWebResponse r, Uri u, CancellationToken arret, CancellationTokenRegistration abandon)
        {
            rep = r;
            Adresse = u;
            this.arret = arret;
            this.abandon = abandon;
            Statut = (int)r.StatusCode;
            Entetes = r.Headers;
            Longueur = r.ContentLength;
        }

        public string Entete(string nom) { return Entetes == null ? null : Entetes[nom]; }

        // Le corps, en flux : une coupure devient ReseauCoupe, un arrêt demandé OperationCanceledException.
        public Stream Flux
        {
            get
            {
                if (corps == null) corps = new FluxHttp(rep.GetResponseStream(), arret);
                return corps;
            }
        }

        // Le corps entier, au plus « max » octets (au-delà : refusé sans tout lire).
        public byte[] Lire(long max, Action<long,long> progression = null)
        {
            if (Longueur > max) throw new InvalidDataException("réponse trop grande (" + Texte.Taille(Longueur) + ", au plus " + Texte.Taille(max) + ")");
            var m = new MemoryStream();
            byte[] t = new byte[81920];
            int n;
            progression?.Invoke(0, Longueur);
            while ((n = Flux.Read(t, 0, t.Length)) > 0)
            {
                if (m.Length + n > max) throw new InvalidDataException("réponse trop grande (plus de " + Texte.Taille(max) + ")");
                m.Write(t, 0, n);
                progression?.Invoke(m.Length, Longueur);
            }
            return m.ToArray();
        }

        public void Dispose()
        {
            try { if (corps != null) corps.Dispose(); } catch { }
            try { rep.Close(); } catch { }
            abandon.Dispose();
        }
    }

    // Le flux d'une réponse : ses erreurs dites comme le reste du launcher.
    sealed class FluxHttp : Stream
    {
        readonly Stream s;
        readonly CancellationToken arret;
        public FluxHttp(Stream s, CancellationToken arret) { this.s = s; this.arret = arret; }
        public override bool CanRead { get { return true; } }
        public override bool CanSeek { get { return false; } }
        public override bool CanWrite { get { return false; } }
        public override long Length { get { throw new NotSupportedException(); } }
        public override long Position { get { throw new NotSupportedException(); } set { throw new NotSupportedException(); } }
        public override void Flush() { }
        public override long Seek(long o, SeekOrigin g) { throw new NotSupportedException(); }
        public override void SetLength(long v) { throw new NotSupportedException(); }
        public override void Write(byte[] t, int d, int n) { throw new NotSupportedException(); }

        public override int Read(byte[] t, int debut, int n)
        {
            arret.ThrowIfCancellationRequested();
            try { return s.Read(t, debut, n); }
            catch (Exception e) when (e is IOException || e is WebException || e is ObjectDisposedException)
            {
                arret.ThrowIfCancellationRequested();
                throw new ReseauCoupe("connexion coupée pendant le téléchargement (" + e.Message + ")", e);
            }
        }

        protected override void Dispose(bool vraiment) { if (vraiment) { try { s.Dispose(); } catch { } } base.Dispose(vraiment); }
    }

    static class Http
    {
        public const int DelaiMs = 30000;
        public const int SautsMax = 5;

        // Hôtes des requêtes générales. La coop utilise en plus une URL fixe, sans redirection.
        static readonly string[] domaines = { "github.com", "githubusercontent.com", "nuget.org" };

        // Essais seulement : http://127.0.0.1 permis (le faux GitHub), et seulement dans un dossier d'essai.
        static volatile bool boucleLocale;
        public static bool BoucleLocale
        {
            get { return boucleLocale && Chemins.DonneesAppli.IndexOf("hnh-launcher-essai", StringComparison.OrdinalIgnoreCase) >= 0; }
            set { boucleLocale = value; }
        }

        static int prete;

        // Une fois par lancement : TLS 1.2 au moins (1.3 en plus là où Windows le connaît), jusqu'à 8 connexions par
        // hôte (2 par défaut pour une application de bureau : le parallèle ne servirait à rien), pas d'attente
        // « 100-continue ». Les certificats restent validés par Windows (aucun rappel de validation n'est posé).
        public static void Preparer()
        {
            if (Interlocked.Exchange(ref prete, 1) == 1) return;
            SecurityProtocolType p = SecurityProtocolType.Tls12;
            if (Tls13Connu()) p |= (SecurityProtocolType)12288;   // Tls13 (.NET Framework 4.8)
            try { ServicePointManager.SecurityProtocol = p; }
            catch (NotSupportedException) { ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls12; }
            if (ServicePointManager.DefaultConnectionLimit < 8) ServicePointManager.DefaultConnectionLimit = 8;
            ServicePointManager.Expect100Continue = false;
        }

        // TLS 1.3 : Windows 11 et Windows Server 2022 (build 20348 et plus).
        static bool Tls13Connu()
        {
            try
            {
                using (RegistryKey k = Registry.LocalMachine.OpenSubKey(@"SOFTWARE\Microsoft\Windows NT\CurrentVersion"))
                {
                    int build;
                    return k != null && int.TryParse(k.GetValue("CurrentBuildNumber") as string, out build) && build >= 20348;
                }
            }
            catch { return false; }
        }

        // null si cette adresse peut être demandée ; sinon la raison.
        public static string Refus(Uri u)
        {
            if (u == null || !u.IsAbsoluteUri) return "adresse illisible";
            if (u.UserInfo.Length > 0) return "adresse refusée (identifiants dans l'adresse)";
            if (u.Scheme == Uri.UriSchemeHttps)
            {
                if (!u.IsDefaultPort) return "adresse refusée (port " + u.Port + ")";
                string h = u.Host.ToLowerInvariant();
                foreach (string d in domaines) if (h == d || h.EndsWith("." + d, StringComparison.Ordinal)) return null;
                return "adresse hors de GitHub et de NuGet refusée (" + h + ")";
            }
            if (u.Scheme == Uri.UriSchemeHttp && u.IsLoopback && BoucleLocale) return null;
            return "connexion non chiffrée refusée (" + u.Scheme + "://" + u.Host + ")";
        }

        public static bool MemeOrigine(Uri a, Uri b)
        {
            return a != null && b != null && string.Equals(a.Scheme, b.Scheme, StringComparison.OrdinalIgnoreCase)
                && string.Equals(a.Host, b.Host, StringComparison.OrdinalIgnoreCase) && a.Port == b.Port;
        }

        public static bool EstRedirection(int s) { return s == 301 || s == 302 || s == 303 || s == 307 || s == 308; }

        // Une demande, sans suivre de redirection.
        public static ReponseHttp Demander(Uri u, DemandeHttp d, bool avecJeton, CancellationToken arret)
        {
            string refus = Refus(u);
            if (refus != null) throw new RefusHttp(0, refus);
            return Envoyer(u, d, avecJeton, arret);
        }

        // URL fixe pour la seule archive Windows 1.2.4. Aucun jeton ni suivi de redirection.
        internal static ReponseHttp LarpCity124(CancellationToken arret)
        {
            var url = new Uri("https://git.larpcity.xyz/larpcity/larp/releases/download/v1.2.4/larp-v1.2.4-windows-FULL.zip");
            return Envoyer(url, new DemandeHttp { Accept = "application/octet-stream", DelaiMs = 60000 }, false, arret);
        }

        internal static ReponseHttp NodePortable(CancellationToken arret)
        {
            var url = new Uri("https://nodejs.org/dist/v24.24.0/node-v24.24.0-win-x64.zip");
            return Envoyer(url, new DemandeHttp { Accept = "application/octet-stream", DelaiMs = 60000 }, false, arret);
        }

        static ReponseHttp Envoyer(Uri u, DemandeHttp d, bool avecJeton, CancellationToken arret)
        {
            Preparer();
            arret.ThrowIfCancellationRequested();
            var req = (HttpWebRequest)WebRequest.Create(u);
            req.Method = d.Methode;
            req.AllowAutoRedirect = false;
            req.AutomaticDecompression = DecompressionMethods.None;
            req.UserAgent = "HNH-Launcher/" + Appli.VersionTexte;
            req.Accept = d.Accept ?? "*/*";
            req.Timeout = d.DelaiMs;
            req.ReadWriteTimeout = d.DelaiMs;
            req.KeepAlive = true;
            if (u.IsLoopback) req.Proxy = null;    // (le faux GitHub des essais ; ailleurs, le proxy du système est gardé)
            if (d.Api) req.Headers["X-GitHub-Api-Version"] = "2022-11-28";
            if (avecJeton && d.Jeton != null) req.Headers[HttpRequestHeader.Authorization] = "Bearer " + d.Jeton;
            if (d.FinIncluse >= 0) req.AddRange(d.Position, d.FinIncluse);
            else if (d.Position > 0) req.AddRange(d.Position);
            CancellationTokenRegistration abandon = arret.Register(() => { try { req.Abort(); } catch { } });
            try
            {
                if (d.Corps != null)
                {
                    req.ContentType = d.TypeCorps ?? "application/octet-stream";
                    req.ContentLength = d.Corps.Length;
                    using (Stream s = req.GetRequestStream()) s.Write(d.Corps, 0, d.Corps.Length);
                }
                HttpWebResponse r;
                try { r = (HttpWebResponse)req.GetResponse(); }
                catch (WebException e) when (e.Status == WebExceptionStatus.ProtocolError && e.Response is HttpWebResponse) { r = (HttpWebResponse)e.Response; }
                return new ReponseHttp(r, u, arret, abandon);
            }
            catch (WebException e)
            {
                abandon.Dispose();
                arret.ThrowIfCancellationRequested();
                throw new ReseauCoupe(Phrase(e, u), e);
            }
            catch (IOException e)
            {
                abandon.Dispose();
                arret.ThrowIfCancellationRequested();
                throw new ReseauCoupe(u.Host + " : " + e.Message, e);
            }
            catch
            {
                abandon.Dispose();
                throw;
            }
        }

        static string Phrase(WebException e, Uri u)
        {
            string h = u.Host;
            switch (e.Status)
            {
                case WebExceptionStatus.NameResolutionFailure: return h + " introuvable (pas d'Internet sur ce PC ?)";
                case WebExceptionStatus.ConnectFailure: return "connexion à " + h + " impossible";
                case WebExceptionStatus.Timeout: return h + " ne répond pas (délai dépassé)";
                case WebExceptionStatus.TrustFailure: return "le certificat de " + h + " est refusé par Windows";
                case WebExceptionStatus.SecureChannelFailure: return "connexion sécurisée à " + h + " impossible";
                case WebExceptionStatus.ProxyNameResolutionFailure: return "le proxy de ce PC est introuvable";
                default: return h + " : " + e.Message;
            }
        }

        // Une demande qui suit les redirections à la main (5 au plus). Le jeton ne part qu'au premier saut, et
        // seulement si cette première adresse est l'API (OrigineJeton) : jamais vers l'hôte d'une redirection.
        public static ReponseHttp Suivre(Uri depart, DemandeHttp d, CancellationToken arret, Action<Uri> chaqueSaut = null)
        {
            Uri u = depart;
            for (int saut = 0; ; saut++)
            {
                bool jeton = saut == 0 && d.Jeton != null && MemeOrigine(u, d.OrigineJeton);
                if (chaqueSaut != null) chaqueSaut(u);
                ReponseHttp r = Demander(u, d, jeton, arret);
                if (!EstRedirection(r.Statut) || d.Methode != "GET") return r;
                Uri suite = Suite(r);
                r.Dispose();
                if (saut >= SautsMax) throw new RefusHttp(0, "trop de redirections (plus de " + SautsMax + ")");
                u = suite;
            }
        }

        // L'adresse d'une redirection (relative ou non).
        public static Uri Suite(ReponseHttp r)
        {
            string l = r.Entete("Location");
            Uri suite;
            if (string.IsNullOrEmpty(l) || !Uri.TryCreate(r.Adresse, l, out suite)) throw new RefusHttp(0, "redirection sans adresse lisible (" + r.Adresse.Host + ")");
            return suite;
        }

        // Une limite de GitHub dans cette réponse : quand reprendre (UTC) ; null sinon.
        public static DateTime? Limite(ReponseHttp r)
        {
            if (r.Statut != 403 && r.Statut != 429) return null;
            string apres = r.Entete("Retry-After"), reste = r.Entete("X-RateLimit-Remaining"), remise = r.Entete("X-RateLimit-Reset");
            DateTime maintenant = DateTime.UtcNow;
            int s;
            if (!string.IsNullOrEmpty(apres))
            {
                if (int.TryParse(apres.Trim(), NumberStyles.Integer, CultureInfo.InvariantCulture, out s)) return maintenant.AddSeconds(Math.Max(1, Math.Min(s, 3600)));
                DateTime t;
                if (DateTime.TryParse(apres, CultureInfo.InvariantCulture, DateTimeStyles.AdjustToUniversal | DateTimeStyles.AssumeUniversal, out t))
                    return t > maintenant.AddHours(1) ? maintenant.AddHours(1) : (t < maintenant ? maintenant.AddSeconds(1) : t);
            }
            if (reste != null && reste.Trim() == "0")
            {
                long epoch;
                if (remise != null && long.TryParse(remise.Trim(), NumberStyles.Integer, CultureInfo.InvariantCulture, out epoch))
                {
                    DateTime t = new DateTime(1970, 1, 1, 0, 0, 0, DateTimeKind.Utc).AddSeconds(epoch).AddSeconds(1);
                    return t > maintenant.AddHours(1) ? maintenant.AddHours(1) : (t < maintenant ? maintenant.AddSeconds(1) : t);
                }
                return maintenant.AddSeconds(60);
            }
            if (r.Statut == 429) return maintenant.AddSeconds(60);
            return null;
        }

        // Les erreurs communes : une limite (LimiteGitHub), une panne de GitHub (ReseauCoupe : on réessaiera), le reste
        // (RefusHttp : ce contenu ne viendra pas de là).
        public static Exception Erreur(ReponseHttp r, string quoi)
        {
            DateTime? limite = Limite(r);
            if (limite != null) return new LimiteGitHub("GitHub limite les demandes : nouvel essai après " + limite.Value.ToLocalTime().ToString("HH:mm:ss", CultureInfo.InvariantCulture), limite.Value);
            if (r.Statut >= 500) return new ReseauCoupe(r.Adresse.Host + " répond « erreur " + r.Statut + " » (" + quoi + ")");
            return new RefusHttp(r.Statut, quoi + " : réponse " + r.Statut + " de " + r.Adresse.Host);
        }

        // Un contenu lu à partir de « position » : 206 avec la bonne plage, ou 200 (le début est alors lu et jeté).
        public static Stream Contenu(ReponseHttp r, long position, string quoi)
        {
            try
            {
                if (r.Statut == 206)
                {
                    long debut = DebutPlage(r.Entete("Content-Range"));
                    if (debut != position) throw new InvalidDataException(quoi + " : le serveur reprend à l'octet " + debut + " au lieu de " + position);
                    return new FluxReponse(r);
                }
                if (r.Statut == 200)
                {
                    var f = new FluxReponse(r);
                    if (position > 0) Sauter(f, position);
                    return f;
                }
                if (r.Statut == 416) throw new InvalidDataException(quoi + " : reprise refusée par le serveur (plage hors du fichier)");
                throw Erreur(r, quoi);
            }
            catch
            {
                r.Dispose();
                throw;
            }
        }

        static void Sauter(Stream s, long n)
        {
            byte[] t = new byte[81920];
            while (n > 0)
            {
                int lu = s.Read(t, 0, (int)Math.Min(t.Length, n));
                if (lu <= 0) throw new ReseauCoupe("connexion coupée avant la reprise");
                n -= lu;
            }
        }

        // « bytes 100-999/1000 » : 100 ; -1 si illisible.
        public static long DebutPlage(string plage)
        {
            if (string.IsNullOrEmpty(plage)) return -1;
            Match m = Regex.Match(plage, @"^\s*bytes\s+(\d+)-(\d+)/(\d+|\*)\s*$", RegexOptions.CultureInvariant | RegexOptions.IgnoreCase);
            long d;
            return m.Success && long.TryParse(m.Groups[1].Value, NumberStyles.None, CultureInfo.InvariantCulture, out d) ? d : -1;
        }
    }

    // Le corps d'une réponse, qui ferme la réponse avec lui.
    sealed class FluxReponse : Stream
    {
        readonly ReponseHttp r;
        public FluxReponse(ReponseHttp r) { this.r = r; }
        public override bool CanRead { get { return true; } }
        public override bool CanSeek { get { return false; } }
        public override bool CanWrite { get { return false; } }
        public override long Length { get { throw new NotSupportedException(); } }
        public override long Position { get { throw new NotSupportedException(); } set { throw new NotSupportedException(); } }
        public override void Flush() { }
        public override long Seek(long o, SeekOrigin g) { throw new NotSupportedException(); }
        public override void SetLength(long v) { throw new NotSupportedException(); }
        public override void Write(byte[] t, int d, int n) { throw new NotSupportedException(); }
        public override int Read(byte[] t, int debut, int n) { return r.Flux.Read(t, debut, n); }
        protected override void Dispose(bool vraiment) { if (vraiment) r.Dispose(); base.Dispose(vraiment); }
    }

    // Ce que la dernière demande à GitHub a appris (pour l'écran et pour choisir la suite).
    enum DiagnosticGitHub
    {
        Inconnu,
        Public,            // lu sans compte
        AvecJeton,         // lu par l'API avec le jeton de ce PC
        ConnexionDemandee, // 404 sans compte et aucun jeton : la connexion par code (une fois)
        JetonRefuse,       // 401 : jeton révoqué ou périmé, effacé de ce PC
        PasInvite,         // 404 avec un jeton : ce compte GitHub n'a pas accès au dépôt
        SansPublication,   // le dépôt se lit, mais sa dernière release n'a pas de publication HNH build
        Limite,            // 403 ou 429 : GitHub limite les demandes
        Injoignable        // réseau coupé, délai dépassé, erreur 5xx
    }

    // Les publications du dépôt GitHub (une par release).
    sealed class DepotGitHub : ISourceDepot
    {
        public const string NomSignature = ManifestePublication.NomSignature;
        // (1.6.1) Le manifeste et la signature du build lu (Builds) : hnh-publication.json pour HNH build.
        public string NomManifeste = ManifestePublication.NomFichier, NomSignatureBuild = NomSignature;
        public const int BudgetDemarrageMs = 5000;
        const long ReponseApiMax = 8L * 1024 * 1024;

        static readonly Regex formeDepot = new Regex(@"^[A-Za-z0-9][A-Za-z0-9-]{0,38}/[A-Za-z0-9._-]{1,100}\z", RegexOptions.CultureInvariant);
        static readonly Regex formeEtiquette = new Regex(@"^[A-Za-z0-9][A-Za-z0-9._+-]{0,99}\z", RegexOptions.CultureInvariant);

        // Le dépôt du build (« <compte>/hnh-build ») : fixé à la compilation (compiler.ps1 -DepotGitHub, sinon la ligne
        // « depot : » de outil\gh\connexion-faite.txt), jamais écrit dans le code : le nom du compte n'est dans aucun
        // fichier suivi, et le dépôt peut changer de propriétaire sans changer le code. "" : ce launcher a été compilé
        // sans dépôt (il ne lit alors pas GitHub).
        public const string CleDepotCompile = "hnh-depot-github";
        public static readonly string DepotParDefaut = DepotCompile();

        static string DepotCompile()
        {
            try
            {
                foreach (object o in typeof(DepotGitHub).Assembly.GetCustomAttributes(typeof(AssemblyMetadataAttribute), false))
                {
                    var a = (AssemblyMetadataAttribute)o;
                    if (a.Key == CleDepotCompile && a.Value != null && formeDepot.IsMatch(a.Value)) return a.Value;
                }
            }
            catch (Exception e) { Journal.Alerte("Dépôt GitHub compilé illisible : " + e.Message); }
            return "";
        }

        readonly string depot;
        readonly AdressesGitHub adresses;
        readonly Func<string> lireJeton;
        readonly Action oublierJeton;
        readonly object verrou = new object();
        // (Par l'API seulement) étiquette -> nom de l'actif -> son identifiant ; étiquette -> identifiant de la release.
        readonly Dictionary<string, Dictionary<string, long>> actifs = new Dictionary<string, Dictionary<string, long>>(StringComparer.Ordinal);
        readonly Dictionary<string, long> releases = new Dictionary<string, long>(StringComparer.Ordinal);
        readonly HashSet<string> listesCompletes = new HashSet<string>(StringComparer.Ordinal);
        long octetsLus;
        int demandesApi, demandesWeb;

        // Le délai total de Derniere (0 : seulement le délai de chaque demande, 30 s). 5 s au démarrage.
        public int BudgetMs;
        public int DelaiMs = Http.DelaiMs;
        public DiagnosticGitHub Diagnostic { get; private set; }
        public string Raison { get; private set; }
        public DateTime Reprise { get; private set; }    // Limite : quand reprendre (UTC)

        public DepotGitHub(string depot = null, AdressesGitHub adresses = null, Func<string> lireJeton = null, Action oublierJeton = null)
        {
            this.depot = depot ?? DepotParDefaut;
            if (this.depot.Length > 0 && !formeDepot.IsMatch(this.depot)) throw new ArgumentException("dépôt GitHub illisible : « " + this.depot + " » (attendu : propriétaire/nom)");
            this.adresses = adresses ?? AdressesGitHub.Reelles;
            this.lireJeton = lireJeton ?? JetonGitHub.Lire;
            this.oublierJeton = oublierJeton ?? (() => JetonGitHub.Effacer());
            Raison = "";
        }

        public string Depot { get { return depot; } }
        public string Description { get { return "GitHub (" + depot + ")"; } }
        public long OctetsLus { get { return Interlocked.Read(ref octetsLus); } }
        public int DemandesApi { get { return demandesApi; } }
        public int DemandesWeb { get { return demandesWeb; } }

        // La page des releases, pour un lien « Code source (GPL) » ou le guide.
        public string PageReleases { get { return depot.Length == 0 ? "" : adresses.Web.TrimEnd('/') + "/" + depot + "/releases"; } }

        Uri Web(string suite) { return new Uri(adresses.UriWeb, depot + "/" + suite); }

        // (1.6.1, M1) La résolution DNS, remplaçable par un essai (un DNS muet : une tâche qui ne finit jamais).
        public static Func<string, System.Threading.Tasks.Task<IPAddress[]>> Resoudre = Dns.GetHostAddressesAsync;

        // Vrai si le nom se résout, ou échoue franchement, avant « ms » ; faux si le DNS ne répond pas à temps. Une adresse IP
        // et la boucle locale ne passent pas par le DNS. Un échec franc est laissé à la demande elle-même, qui dit pourquoi.
        static bool ParProxy(Uri u)
        {
            try { IWebProxy px = WebRequest.DefaultWebProxy; return px != null && !u.IsLoopback && !px.IsBypassed(u); }
            catch (Exception e) when (e is InvalidOperationException || e is NotSupportedException || e is System.Security.SecurityException) { return false; }
        }

        static bool NomResolu(string hote, int ms, CancellationToken arret)
        {
            IPAddress ip;
            if (string.IsNullOrEmpty(hote) || IPAddress.TryParse(hote, out ip) || string.Equals(hote, "localhost", StringComparison.OrdinalIgnoreCase)) return true;
            try { return Resoudre(hote).Wait(ms, arret); }
            catch (AggregateException) { return true; }
            catch (System.Net.Sockets.SocketException) { return true; }
            catch (ArgumentException) { return true; }
        }
        Uri Api(string suite) { return new Uri(adresses.UriApi, suite); }
        static string Esc(string segment) { return Uri.EscapeDataString(segment); }

        void Noter(DiagnosticGitHub d, string raison)
        {
            Diagnostic = d;
            Raison = raison ?? "";
            if (d == DiagnosticGitHub.Public || d == DiagnosticGitHub.AvecJeton) Journal.Info("GitHub (" + depot + ") : " + d + (raison != null && raison.Length > 0 ? " ; " + raison : ""));
            else Journal.Alerte("GitHub (" + depot + ") : " + d + " ; " + Raison);
        }

        DemandeHttp Simple(string accept = "*/*", long position = 0)
        {
            return new DemandeHttp { Accept = accept, Position = position, DelaiMs = DelaiMs };
        }

        DemandeHttp ParApi(string jeton, string accept, long position = 0)
        {
            return new DemandeHttp { Accept = accept, Jeton = jeton, OrigineJeton = adresses.UriApi, Api = true, Position = position, DelaiMs = DelaiMs };
        }

        // Compte les demandes à l'API et au site (les essais vérifient que le chemin sans compte n'utilise pas l'API).
        void Compter(Uri u)
        {
            if (Http.MemeOrigine(u, adresses.UriApi)) Interlocked.Increment(ref demandesApi);
            else if (Http.MemeOrigine(u, adresses.UriWeb)) Interlocked.Increment(ref demandesWeb);
        }

        // ---------- La dernière publication ----------

        public PublicationDistante Derniere(CancellationToken arret)
        {
            Diagnostic = DiagnosticGitHub.Inconnu;
            if (depot.Length == 0)
            {
                Noter(DiagnosticGitHub.Injoignable, "ce launcher a été compilé sans dépôt GitHub : il ne lit pas GitHub");
                throw new DepotInjoignable(Raison);
            }
            using (var budget = CancellationTokenSource.CreateLinkedTokenSource(arret))
            {
                if (BudgetMs > 0) budget.CancelAfter(BudgetMs);
                // (1.6.1, revue de la 1.6.0, M1) Un GetResponse synchrone ne s'arrête pas pendant la résolution DNS (15 s et plus
                // avec un DNS muet) : le nom de GitHub se résout d'abord, dans le même budget. Avec un proxy du système, c'est lui
                // qui résout le nom : pas de résolution ici.
                if (BudgetMs > 0 && !ParProxy(adresses.UriWeb) && !NomResolu(adresses.UriWeb.DnsSafeHost, BudgetMs, arret))
                {
                    Noter(DiagnosticGitHub.Injoignable, "le nom de GitHub ne se résout pas en " + (BudgetMs / 1000.0).ToString("0.#", Texte.Fr) + " s (DNS muet)");
                    throw new DepotInjoignable(Raison);
                }
                try { return DerniereSansCompte(budget.Token); }
                catch (OperationCanceledException) when (!arret.IsCancellationRequested)
                {
                    Noter(DiagnosticGitHub.Injoignable, "GitHub ne répond pas en " + (BudgetMs / 1000.0).ToString("0.#", Texte.Fr) + " s");
                    throw new DepotInjoignable(Raison);
                }
                catch (LimiteGitHub e)
                {
                    Reprise = e.Reprise;
                    Noter(DiagnosticGitHub.Limite, e.Message);
                    throw new DepotInjoignable(Raison, e);
                }
                catch (ReseauCoupe e)
                {
                    Noter(DiagnosticGitHub.Injoignable, e.Message);
                    throw new DepotInjoignable(Raison, e);
                }
                catch (InvalidDataException e)
                {
                    Noter(DiagnosticGitHub.Injoignable, e.Message);
                    throw new DepotInjoignable(Raison, e);
                }
                catch (RefusHttp e)
                {
                    Noter(DiagnosticGitHub.Injoignable, e.Message);
                    throw new DepotInjoignable(Raison, e);
                }
            }
        }

        PublicationDistante DerniereSansCompte(CancellationToken arret)
        {
            // 1. Sans compte. (Une seule demande, sans suivre : sa redirection donne l'étiquette de la release.)
            Uri derniere = Web("releases/latest/download/" + NomManifeste);
            string etiquette = null;
            byte[] manifeste = null;
            Compter(derniere);
            using (ReponseHttp r = Http.Demander(derniere, Simple(), false, arret))
            {
                if (Http.EstRedirection(r.Statut))
                {
                    Uri suite = Http.Suite(r);
                    etiquette = EtiquetteDe(suite, NomManifeste);
                    if (etiquette == null) manifeste = LireSansCompte(suite, ManifestePublication.TailleMax, arret, false);
                }
                else if (r.Statut == 200) manifeste = r.Lire(ManifestePublication.TailleMax);
                else if (r.Statut == 404) return DerniereAvecCompte(arret);
                else throw Http.Erreur(r, "dernière publication");
            }
            if (manifeste == null) manifeste = LireSansCompte(Web("releases/download/" + Esc(etiquette) + "/" + NomManifeste), ManifestePublication.TailleMax, arret, false);
            if (manifeste == null)
            {
                Noter(DiagnosticGitHub.SansPublication, "la release « " + etiquette + " » ne contient pas de publication HNH build");
                throw new DepotInjoignable(Raison);
            }
            if (etiquette == null) etiquette = EtiquetteDuManifeste(manifeste);
            byte[] signature = LireSansCompte(Web("releases/download/" + Esc(etiquette) + "/" + NomSignatureBuild), Signatures.TailleSignatureMax, arret, false);
            Noter(DiagnosticGitHub.Public, "release « " + etiquette + " »");
            return new PublicationDistante { Nom = etiquette, Manifeste = manifeste, Signature = signature };
        }

        // Un fichier de la release, sans compte. « exige » : un 404 est une erreur ; sinon null.
        byte[] LireSansCompte(Uri u, long max, CancellationToken arret, bool exige)
        {
            using (ReponseHttp r = Http.Suivre(u, Simple(), arret, Compter))
            {
                if (r.Statut == 200)
                {
                    byte[] o = r.Lire(max);
                    Interlocked.Add(ref octetsLus, o.Length);
                    return o;
                }
                if (r.Statut == 404 && !exige) return null;
                if (r.Statut == 404) throw new RefusHttp(404, "la release ne contient pas « " + Path.GetFileName(u.AbsolutePath) + " »");
                throw Http.Erreur(r, Path.GetFileName(u.AbsolutePath));
            }
        }

        // L'étiquette dans « <web>/<dépôt>/releases/download/<étiquette>/<nom> » ; null si l'adresse n'a pas cette forme.
        string EtiquetteDe(Uri u, string nom)
        {
            if (!Http.MemeOrigine(u, adresses.UriWeb)) return null;
            string prefixe = adresses.UriWeb.AbsolutePath + depot + "/releases/download/";
            string chemin = u.AbsolutePath;
            if (!chemin.StartsWith(prefixe, StringComparison.OrdinalIgnoreCase)) return null;
            string[] reste = chemin.Substring(prefixe.Length).Split('/');
            if (reste.Length != 2 || !string.Equals(Uri.UnescapeDataString(reste[1]), nom, StringComparison.Ordinal)) return null;
            string e = Uri.UnescapeDataString(reste[0]);
            return formeEtiquette.IsMatch(e) ? e : null;
        }

        // (Si GitHub ne redirige plus par l'étiquette.) Le champ « etiquette » du manifeste, sinon sa version.
        static string EtiquetteDuManifeste(byte[] manifeste)
        {
            object o;
            if (Json.Essayer(Encoding.UTF8.GetString(manifeste), out o))
            {
                string e = Json.Txt(o, "etiquette", null) ?? Json.Txt(o, "version", null);
                if (e != null && formeEtiquette.IsMatch(e)) return e;
            }
            throw new DepotInjoignable("étiquette de la release introuvable");
        }

        // 2. Le dépôt ne se lit pas sans compte : le jeton de ce PC, par l'API.
        PublicationDistante DerniereAvecCompte(CancellationToken arret)
        {
            string jeton = lireJeton();
            if (jeton == null)
            {
                // (1.6.0, remarque des essais de T6.) Un 404 sans compte : dépôt privé, ou dépôt lisible par tous mais sans
                // release qui porte une publication. L'API le dit sans compte : GET /repos/<dépôt> répond 200 pour un dépôt
                // public, 404 sinon. Une seule demande à l'API, dans ce cas seulement (la limite sans compte est de 60 par
                // heure) ; aucun jeton n'est envoyé.
                object infos;
                if (LireApi("repos/" + depot, null, out infos, arret) == 200)
                {
                    Noter(DiagnosticGitHub.SansPublication, "le dépôt " + depot + " n'a pas encore de release avec une publication HNH build");
                    throw new DepotInjoignable(Raison);
                }
                Noter(DiagnosticGitHub.ConnexionDemandee, "GitHub demande une connexion pour lire ce dépôt (une seule fois sur ce PC)");
                throw new DepotInjoignable(Raison);
            }
            object rel;
            int statut = LireApi("repos/" + depot + "/releases/latest", jeton, out rel, arret);
            if (statut == 404)
            {
                object d;
                int s2 = LireApi("repos/" + depot, jeton, out d, arret);
                if (s2 == 200) Noter(DiagnosticGitHub.SansPublication, "le dépôt " + depot + " n'a pas encore de release");
                else Noter(DiagnosticGitHub.PasInvite, "ce compte GitHub n'a pas accès au dépôt " + depot + " : il lui faut une invitation du propriétaire du dépôt");
                throw new DepotInjoignable(Raison);
            }
            string etiquette = Json.Txt(rel, "tag_name", "") ?? "";
            if (!formeEtiquette.IsMatch(etiquette)) throw new DepotInjoignable("étiquette de release illisible : « " + etiquette + " »");
            long idRelease = Json.Entier(rel, "id") ?? 0;
            Dictionary<string, long> table = LireActifs(Json.Liste(rel, "assets"));
            lock (verrou) { actifs[etiquette] = table; releases[etiquette] = idRelease; }
            long idM, idS;
            if (!table.TryGetValue(NomManifeste, out idM))
            {
                Noter(DiagnosticGitHub.SansPublication, "la release « " + etiquette + " » ne contient pas de publication HNH build");
                throw new DepotInjoignable(Raison);
            }
            byte[] manifeste = LireActif(idM, jeton, ManifestePublication.TailleMax, arret);
            byte[] signature = table.TryGetValue(NomSignatureBuild, out idS) ? LireActif(idS, jeton, Signatures.TailleSignatureMax, arret) : null;
            Noter(DiagnosticGitHub.AvecJeton, "release « " + etiquette + " », par l'API avec la connexion de ce PC");
            return new PublicationDistante { Nom = etiquette, Manifeste = manifeste, Signature = signature };
        }

        static Dictionary<string, long> LireActifs(List<object> liste)
        {
            var t = new Dictionary<string, long>(StringComparer.Ordinal);
            if (liste == null) return t;
            foreach (object a in liste)
            {
                string nom = Json.Txt(a, "name", null);
                long? id = Json.Entier(a, "id");
                if (nom != null && id != null && id.Value > 0 && !t.ContainsKey(nom)) t[nom] = id.Value;
            }
            return t;
        }

        // Une demande à l'API (JSON). Rend le statut (200 ou 404) ; lève pour le reste (401 : jeton effacé).
        int LireApi(string chemin, string jeton, out object json, CancellationToken arret)
        {
            json = null;
            Uri u = Api(chemin);
            Compter(u);
            using (ReponseHttp r = Http.Demander(u, ParApi(jeton, "application/vnd.github+json"), true, arret))
            {
                if (r.Statut == 200)
                {
                    string t = Encoding.UTF8.GetString(r.Lire(ReponseApiMax));
                    if (!Json.Essayer(t, out json)) throw new DepotInjoignable("réponse de l'API illisible");
                    return 200;
                }
                if (r.Statut == 401) throw JetonRefuse();
                if (r.Statut == 404) return 404;
                throw Http.Erreur(r, "API de GitHub");
            }
        }

        Exception JetonRefuse()
        {
            try { oublierJeton(); } catch { }
            Noter(DiagnosticGitHub.JetonRefuse, "GitHub ne reconnaît plus la connexion de ce PC (jeton révoqué ou périmé) : elle est effacée ; il faut se reconnecter une fois");
            return new DepotInjoignable(Raison);
        }

        byte[] LireActif(long id, string jeton, long max, CancellationToken arret)
        {
            using (ReponseHttp r = Http.Suivre(Api("repos/" + depot + "/releases/assets/" + id.ToString(CultureInfo.InvariantCulture)), ParApi(jeton, "application/octet-stream"), arret, Compter))
            {
                if (r.Statut == 200)
                {
                    byte[] o = r.Lire(max);
                    Interlocked.Add(ref octetsLus, o.Length);
                    return o;
                }
                if (r.Statut == 401) throw JetonRefuse();
                throw Http.Erreur(r, "fichier de la release");
            }
        }

        // ---------- Un contenu ----------

        // (Un refus de la connexion devient une IOException : Copie.Copier, l'ancien chemin, ne connaît qu'elle ;
        // Diagnostic dit alors JetonRefuse.)
        public Stream Ouvrir(PublicationDistante p, string sha256, long position, CancellationToken arret)
        {
            try { return OuvrirContenu(p, sha256, position, arret); }
            catch (DepotInjoignable e) { throw new RefusHttp(401, e.Message, e); }
        }

        Stream OuvrirContenu(PublicationDistante p, string sha256, long position, CancellationToken arret)
        {
            if (!Manifeste.ShaValide(sha256) || p == null || !formeEtiquette.IsMatch(p.Nom ?? "")) throw new ArgumentException("contenu ou release illisible");
            string nom = sha256.ToLowerInvariant();
            Dictionary<string, long> table;
            lock (verrou) actifs.TryGetValue(p.Nom, out table);
            if (table == null)
            {
                Uri u = Web("releases/download/" + Esc(p.Nom) + "/" + nom);
                ReponseHttp r = Http.Suivre(u, Simple("application/octet-stream", position), arret, Compter);
                if (r.Statut == 404) { r.Dispose(); throw new RefusHttp(404, "la release « " + p.Nom + " » n'a pas le contenu " + nom.Substring(0, 12) + "…"); }
                return Compte(Http.Contenu(r, position, "contenu " + nom.Substring(0, 12) + "…"));
            }
            string jeton = lireJeton();
            if (jeton == null) throw JetonRefuse();
            long id = Identifiant(p.Nom, nom, jeton, arret);
            ReponseHttp ra = Http.Suivre(Api("repos/" + depot + "/releases/assets/" + id.ToString(CultureInfo.InvariantCulture)), ParApi(jeton, "application/octet-stream", position), arret, Compter);
            if (ra.Statut == 401) { ra.Dispose(); throw JetonRefuse(); }
            if (ra.Statut == 404) { ra.Dispose(); throw new RefusHttp(404, "la release « " + p.Nom + " » n'a plus le contenu " + nom.Substring(0, 12) + "…"); }
            return Compte(Http.Contenu(ra, position, "contenu " + nom.Substring(0, 12) + "…"));
        }

        Stream Compte(Stream s) { return new FluxCompte(s, n => Interlocked.Add(ref octetsLus, n)); }

        // L'identifiant de l'actif « nom » ; la liste complète des actifs (pages de 100) n'est demandée que si la
        // release n'en donnait qu'une partie.
        long Identifiant(string etiquette, string nom, string jeton, CancellationToken arret)
        {
            long id;
            lock (verrou)
            {
                if (actifs[etiquette].TryGetValue(nom, out id)) return id;
                if (listesCompletes.Contains(etiquette)) throw new RefusHttp(404, "la release « " + etiquette + " » n'a pas le contenu " + nom.Substring(0, 12) + "…");
            }
            long idRelease;
            lock (verrou) releases.TryGetValue(etiquette, out idRelease);
            var tout = new Dictionary<string, long>(StringComparer.Ordinal);
            for (int page = 1; page <= 10 && idRelease > 0; page++)
            {
                object l;
                int s = LireApi("repos/" + depot + "/releases/" + idRelease.ToString(CultureInfo.InvariantCulture) + "/assets?per_page=100&page=" + page, jeton, out l, arret);
                var liste = l as List<object>;
                if (s != 200 || liste == null || liste.Count == 0) break;
                foreach (KeyValuePair<string, long> kv in LireActifs(liste)) if (!tout.ContainsKey(kv.Key)) tout[kv.Key] = kv.Value;
                if (liste.Count < 100) break;
            }
            lock (verrou)
            {
                foreach (KeyValuePair<string, long> kv in tout) actifs[etiquette][kv.Key] = kv.Value;
                listesCompletes.Add(etiquette);
                if (actifs[etiquette].TryGetValue(nom, out id)) return id;
            }
            throw new RefusHttp(404, "la release « " + etiquette + " » n'a pas le contenu " + nom.Substring(0, 12) + "…");
        }
    }
}
