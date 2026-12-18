// HNH Launcher 1.6.0 : la connexion à GitHub par code (« device flow » d'une application GitHub ; plan 1.6.0, A.3, P4).
//
// Ne sert que si le dépôt ne se lit plus sans compte (GitHub répond 404). Le launcher demande un code à GitHub,
// l'affiche en grand et ouvre la page https://github.com/login/device ; on y tape le code, une seule fois par PC.
// GitHub donne alors un jeton d'utilisateur de l'application (ghu_), lecture seule, limité à ce que l'application
// peut lire : il est rangé chiffré par DPAPI (JetonGitHub), jamais écrit en clair, jamais noté dans le journal.
// Le launcher ne porte que l'identifiant public de l'application (Client ID), aucun secret : sans Client ID (tant que
// le propriétaire n'a pas créé l'application), la connexion par code n'est pas proposée et la version installée reste
// (décision H : aucun repli sur le PC qui partage). Le jeton de rafraîchissement éventuel est ignoré (« Expire user
// authorization tokens » reste décoché).
using System;
using System.Diagnostics;
using System.Globalization;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;

namespace Hnh
{
    // Le code à taper sur GitHub.
    sealed class CodeGitHub
    {
        public string CodeUtilisateur = "";   // « WDJB-MJHT » : à afficher en grand
        public string Adresse = "";           // https://github.com/login/device (contrôlée)
        public DateTime Expiration;           // UTC (15 min après la demande)
        public int IntervalleS = 5;
        internal string CodeAppareil = "";    // jamais affiché ni noté
    }

    enum FinConnexion { Reussie, Expiree, Refusee, Annulee, Indisponible, Erreur }

    sealed class ResultatConnexion
    {
        public FinConnexion Fin;
        public string Message = "";
    }

    static class ConnexionGitHub
    {
        // L'identifiant public de l'application GitHub du launcher. Vide tant que le propriétaire du dépôt ne l'a pas
        // créée (elle ne sert que si le dépôt redevient privé) : la connexion par code n'est alors pas proposée.
        public const string ClientIdApplication = "";
        public const string PageDevice = "https://github.com/login/device";

        // (Essais seulement : un Client ID pour le faux GitHub, et des attentes raccourcies.)
        public static string ClientIdEssai;
        public static double EchelleAttenteEssai = 1.0;
        static TimeSpan Attente(int secondes) { return TimeSpan.FromMilliseconds(secondes * 1000.0 * (Http.BoucleLocale ? Math.Max(0.001, EchelleAttenteEssai) : 1.0)); }
        public static string ClientId { get { return ClientIdEssai != null && Http.BoucleLocale ? ClientIdEssai : ClientIdApplication; } }
        public static bool Disponible { get { return ClientId.Length > 0; } }

        static readonly Regex formeCode = new Regex(@"^[A-Z0-9]{4}-[A-Z0-9]{4}\z", RegexOptions.CultureInvariant);
        static readonly Regex formeClientId = new Regex(@"^[A-Za-z0-9.]{8,40}\z", RegexOptions.CultureInvariant);

        static byte[] Formulaire(params string[] champs)
        {
            var s = new StringBuilder();
            for (int i = 0; i + 1 < champs.Length; i += 2)
            {
                if (s.Length > 0) s.Append('&');
                s.Append(Uri.EscapeDataString(champs[i])).Append('=').Append(Uri.EscapeDataString(champs[i + 1]));
            }
            return Encoding.ASCII.GetBytes(s.ToString());
        }

        static object Poster(AdressesGitHub a, string chemin, byte[] corps, CancellationToken arret, out int statut)
        {
            var d = new DemandeHttp { Methode = "POST", Accept = "application/json", Corps = corps, TypeCorps = "application/x-www-form-urlencoded", DelaiMs = 15000 };
            using (ReponseHttp r = Http.Demander(new Uri(a.UriWeb, chemin), d, false, arret))
            {
                statut = r.Statut;
                if (Http.Limite(r) != null || r.Statut >= 500) throw Http.Erreur(r, "connexion à GitHub");
                object o;
                string t = Encoding.UTF8.GetString(r.Lire(64 * 1024));
                return Json.Essayer(t, out o) ? o : null;
            }
        }

        // Demande un code à GitHub. null (avec la raison) si la connexion par code n'est pas possible.
        public static CodeGitHub Demander(AdressesGitHub a, CancellationToken arret, out string raison)
        {
            raison = null;
            string id = ClientId;
            if (id.Length == 0) { raison = "la connexion par code n'est pas encore installée dans ce launcher : la version installée reste"; return null; }
            if (!formeClientId.IsMatch(id)) { raison = "identifiant de l'application GitHub illisible"; return null; }
            a = a ?? AdressesGitHub.Reelles;
            int statut;
            object o;
            try { o = Poster(a, "login/device/code", Formulaire("client_id", id), arret, out statut); }
            catch (Exception e) when (e is System.IO.IOException) { raison = "GitHub ne répond pas (" + e.Message + ")"; return null; }
            string erreur = Json.Txt(o, "error", null);
            if (statut != 200 || o == null || erreur != null)
            {
                raison = erreur == "device_flow_disabled" ? "la connexion par code n'est pas activée dans l'application GitHub du launcher (réglage du propriétaire du dépôt)"
                    : "GitHub refuse la demande de code (" + (erreur ?? ("réponse " + statut)) + ")";
                return null;
            }
            var c = new CodeGitHub
            {
                CodeUtilisateur = Json.Txt(o, "user_code", "") ?? "",
                Adresse = Json.Txt(o, "verification_uri", "") ?? "",
                CodeAppareil = Json.Txt(o, "device_code", "") ?? "",
                IntervalleS = (int)Math.Max(5, Math.Min(60, Json.Entier(o, "interval") ?? 5))
            };
            long duree = Math.Max(60, Math.Min(1800, Json.Entier(o, "expires_in") ?? 900));
            c.Expiration = DateTime.UtcNow.AddSeconds(duree);
            if (!formeCode.IsMatch(c.CodeUtilisateur) || c.CodeAppareil.Length < 8 || c.CodeAppareil.Length > 200) { raison = "réponse de GitHub illisible (code)"; return null; }
            if (!AdresseAttendue(a, c.Adresse)) { raison = "GitHub donne une page de connexion inattendue : refusée"; return null; }
            Journal.Info("Connexion à GitHub par code demandée (code valable jusqu'à " + c.Expiration.ToLocalTime().ToString("HH:mm", CultureInfo.InvariantCulture) + ").");
            return c;
        }

        // La page où taper le code : https://github.com/login/device (ou celle du faux GitHub des essais), rien d'autre.
        static bool AdresseAttendue(AdressesGitHub a, string adresse)
        {
            Uri u;
            if (!Uri.TryCreate(adresse, UriKind.Absolute, out u)) return false;
            if (adresse == PageDevice) return true;
            return Http.BoucleLocale && Http.MemeOrigine(u, a.UriWeb) && u.AbsolutePath == "/login/device";
        }

        // Attend que le code soit tapé sur GitHub (au plus jusqu'à son expiration), puis range le jeton (DPAPI).
        // « enregistrer » : où ranger le jeton (JetonGitHub.Enregistrer, remplacé pendant les essais).
        public static ResultatConnexion Attendre(CodeGitHub c, AdressesGitHub a, CancellationToken arret, Func<string, string> enregistrer = null)
        {
            a = a ?? AdressesGitHub.Reelles;
            enregistrer = enregistrer ?? (j => { string r; return JetonGitHub.Enregistrer(j, out r) ? null : r; });
            int intervalle = c.IntervalleS;
            while (true)
            {
                if (DateTime.UtcNow >= c.Expiration) return Fin(FinConnexion.Expiree, "le code a expiré sans être tapé : demande un nouveau code");
                if (arret.WaitHandle.WaitOne(Attente(intervalle))) return Fin(FinConnexion.Annulee, "connexion arrêtée");
                int statut;
                object o;
                try { o = Poster(a, "login/oauth/access_token", Formulaire("client_id", ClientId, "device_code", c.CodeAppareil, "grant_type", "urn:ietf:params:oauth:grant-type:device_code"), arret, out statut); }
                catch (OperationCanceledException) { return Fin(FinConnexion.Annulee, "connexion arrêtée"); }
                catch (LimiteGitHub e) { intervalle = Math.Min(60, intervalle + 5); Journal.Alerte("Connexion par code : " + e.Message); continue; }
                catch (System.IO.IOException) { continue; }   // (réseau coupé un instant : on redemande au tour suivant)
                string erreur = Json.Txt(o, "error", null);
                if (erreur == "authorization_pending") continue;
                if (erreur == "slow_down")
                {
                    long? n = Json.Entier(o, "interval");
                    intervalle = (int)Math.Max(intervalle + 5, Math.Min(60, n ?? 0));
                    continue;
                }
                if (erreur == "expired_token") return Fin(FinConnexion.Expiree, "le code a expiré sans être tapé : demande un nouveau code");
                if (erreur == "access_denied") return Fin(FinConnexion.Refusee, "la connexion a été refusée sur la page de GitHub");
                if (erreur != null) return Fin(FinConnexion.Erreur, "GitHub refuse la connexion (" + erreur + ")");
                string jeton = Json.Txt(o, "access_token", null);
                if (statut != 200 || jeton == null) return Fin(FinConnexion.Erreur, "réponse de GitHub illisible (réponse " + statut + ")");
                if (!jeton.StartsWith(JetonGitHub.PrefixeApplication, StringComparison.Ordinal)) return Fin(FinConnexion.Erreur, "GitHub n'a pas donné un jeton d'utilisateur de l'application : refusé");
                string refus = enregistrer(jeton);
                if (refus != null) return Fin(FinConnexion.Erreur, "jeton non rangé : " + refus);
                return Fin(FinConnexion.Reussie, "connecté : ce PC lit le dépôt avec ce compte GitHub (une seule fois ; jeton chiffré pour ce compte Windows)");
            }
        }

        static ResultatConnexion Fin(FinConnexion f, string message)
        {
            if (f == FinConnexion.Reussie) Journal.Info("Connexion à GitHub par code : " + message);
            else Journal.Alerte("Connexion à GitHub par code : " + f + " ; " + message);
            return new ResultatConnexion { Fin = f, Message = message };
        }

        // Ouvre la page où taper le code dans le navigateur (seulement depuis la fenêtre, jamais pendant un essai).
        public static bool OuvrirPage(CodeGitHub c)
        {
            if (c == null || c.Adresse != PageDevice) return false;
            try
            {
                using (Process.Start(new ProcessStartInfo(PageDevice) { UseShellExecute = true })) { }
                return true;
            }
            catch (Exception e) { Journal.Alerte("Page de connexion de GitHub non ouverte : " + e.Message); return false; }
        }
    }
}
