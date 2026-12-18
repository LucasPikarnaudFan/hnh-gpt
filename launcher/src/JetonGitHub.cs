// HNH Launcher : le jeton GitHub de ce PC.
// Deux formes seulement : un jeton « fine-grained » (github_pat_ : ce seul dépôt, « Contents : Read-only », créé sur
// GitHub et tapé dans le launcher), ou (1.6.0) le jeton d'utilisateur de l'application GitHub du launcher (ghu_),
// donné par la connexion par code (ConnexionGitHub), qui ne sert que si le dépôt ne se lit pas sans compte.
// Il est gardé chiffré pour ce compte Windows (DPAPI) dans
// %LOCALAPPDATA%\HNH-Launcher\jeton-github.dat : illisible depuis un autre compte ou un autre PC,
// jamais écrit en clair, jamais noté dans le journal (seulement sa forme masquée), jamais mis dans
// un rapport, une source ou une publication.
using System;
using System.IO;
using System.Security.Cryptography;
using System.Text;

namespace Hnh
{
    static class JetonGitHub
    {
        public const string NomFichier = "jeton-github.dat";
        public const string Prefixe = "github_pat_";
        public const string PrefixeApplication = "ghu_";   // (1.6.0) jeton d'utilisateur d'une application GitHub
        static readonly byte[] Entropie = Encoding.ASCII.GetBytes("HNH-Launcher/github/1");

        public static string Fichier { get { return Path.Combine(Chemins.DonneesAppli, NomFichier); } }
        public static bool Present { get { return File.Exists(Fichier); } }

        // null si le texte a la forme d'un jeton « fine-grained » ou d'un jeton d'utilisateur de l'application du
        // launcher (ghu_) ; sinon la raison (sans répéter le jeton). Les jetons « classiques » (ghp_), OAuth (gho_) et
        // d'installation (ghs_) sont refusés : ils ouvrent plus que ce dépôt, ou ne viennent pas de la connexion par code.
        public static string Forme(string jeton)
        {
            if (string.IsNullOrWhiteSpace(jeton)) return "aucun jeton";
            string j = jeton.Trim();
            if (j.StartsWith("ghp_", StringComparison.Ordinal) || j.StartsWith("gho_", StringComparison.Ordinal) || j.StartsWith("ghs_", StringComparison.Ordinal))
                return "c'est un jeton « classique » : il ouvre tous les dépôts du compte. Il faut un jeton « fine-grained » limité à ce dépôt, en lecture seule (il commence par " + Prefixe + ")";
            if (!j.StartsWith(Prefixe, StringComparison.Ordinal) && !j.StartsWith(PrefixeApplication, StringComparison.Ordinal)) return "ce n'est pas un jeton GitHub « fine-grained » (il commence par " + Prefixe + ")";
            if (j.Length < 40) return "trop court pour un jeton GitHub (une partie manque ?)";
            if (j.Length > 255) return "trop long pour un jeton GitHub";
            foreach (char c in j)
                if (!((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '_'))
                    return "caractère inattendu (un jeton GitHub n'a que des lettres sans accent, des chiffres et « _ »)";
            return null;
        }

        // Ce qu'on peut montrer ou noter : le début fixe et les quatre derniers caractères.
        public static string Masquer(string jeton)
        {
            if (string.IsNullOrEmpty(jeton)) return "";
            string j = jeton.Trim();
            string debut = j.StartsWith(Prefixe, StringComparison.Ordinal) ? Prefixe : (j.StartsWith(PrefixeApplication, StringComparison.Ordinal) ? PrefixeApplication : "");
            return debut + "…" + (j.Length > 24 ? j.Substring(j.Length - 4) : "");
        }

        public static bool Enregistrer(string jeton, out string raison)
        {
            raison = Forme(jeton);
            if (raison != null) return false;
            byte[] clair = Encoding.UTF8.GetBytes(jeton.Trim());
            try
            {
                byte[] chiffre = ProtectedData.Protect(clair, Entropie, DataProtectionScope.CurrentUser);
                Publication.EcrireAtomique(Fichier, chiffre);
                Journal.Info("Jeton GitHub enregistré, chiffré pour ce compte Windows : " + Masquer(jeton));
                return true;
            }
            catch (CryptographicException e) { raison = "Windows a refusé de le chiffrer : " + e.Message; return false; }
            catch (IOException e) { raison = "impossible de l'écrire : " + e.Message; return false; }
            catch (UnauthorizedAccessException e) { raison = "impossible de l'écrire : " + e.Message; return false; }
            finally { Array.Clear(clair, 0, clair.Length); }
        }

        // Le jeton en clair, pour l'en-tête d'une requête ; null s'il n'y en a pas ou s'il ne se lit
        // pas ici (autre compte Windows, autre PC, fichier abîmé).
        public static string Lire()
        {
            try
            {
                if (!File.Exists(Fichier)) return null;
                byte[] clair = ProtectedData.Unprotect(File.ReadAllBytes(Fichier), Entropie, DataProtectionScope.CurrentUser);
                try
                {
                    string j = Encoding.UTF8.GetString(clair);
                    return Forme(j) == null ? j : null;
                }
                finally { Array.Clear(clair, 0, clair.Length); }
            }
            catch (CryptographicException) { Journal.Alerte("Jeton GitHub illisible sur ce compte Windows : il faut le taper de nouveau."); return null; }
            catch (IOException) { return null; }
            catch (UnauthorizedAccessException) { return null; }
        }

        public static bool Effacer()
        {
            try
            {
                if (File.Exists(Fichier)) File.Delete(Fichier);
                Journal.Info("Jeton GitHub effacé de ce PC.");
                return true;
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException)
            {
                Journal.Erreur("Jeton GitHub non effacé", e);
                return false;
            }
        }
    }
}
