// C7. Le profil de lancement et le profil observé sont deux faits distincts.
// Aucun des deux ne suffit à identifier l'édition physique d'une installation.
using System;
using System.IO;
using System.Text;
using System.Text.RegularExpressions;

namespace Hnh
{
    static class ProfilConsole
    {
        // Forme littérale des scripts HNH. Une variante PowerShell dynamique reste
        // inconnue. Ni les commentaires ni la présence de hnh-pc.ini ne font foi.
        static readonly Regex Arguments = new Regex(
            @"^\s*\$args_\s*=\s*@\(\s*'run'\s*,\s*" +
            @"(?:""`""\$title`""""\s*,\s*'--execute'\s*,\s*)?" +
            @"'--console'\s*,\s*'(series-[xs])'\s*" +
            @"(?:,\s*'--'\s*,\s*'-skipToIIS'\s*)?\)\s*(?:#.*)?$",
            RegexOptions.CultureInvariant);

        public static string Prevu(string script)
        {
            if (string.IsNullOrEmpty(script)) return "";
            string profil = "";
            using (var lecteur = new StringReader(script))
            {
                string ligne;
                while ((ligne = lecteur.ReadLine()) != null)
                {
                    if (ligne.TrimStart().StartsWith("#", StringComparison.Ordinal)) continue;
                    if (ligne.Contains("<#") || ligne.Contains("@'") || ligne.Contains("@\"")) return "";
                    if (ligne.IndexOf("$args_", StringComparison.OrdinalIgnoreCase) < 0
                        && ligne.IndexOf("--console", StringComparison.OrdinalIgnoreCase) < 0) continue;
                    if (ligne.Contains("-ArgumentList $args_") && !ligne.Contains("--console")
                        && ligne.IndexOf("$args_", StringComparison.OrdinalIgnoreCase) ==
                           ligne.LastIndexOf("$args_", StringComparison.OrdinalIgnoreCase)) continue;
                    var m = Arguments.Match(ligne);
                    if (!m.Success || profil.Length != 0) return "";
                    profil = m.Groups[1].Value;
                }
            }
            return profil;
        }

        // apps/larp/src/run.rs écrit « console        Xbox Series X » ou « ... S »
        // juste après console::set. Limiter la lecture à l'en-tête, même en jeu.
        public static string Observe(string cheminPlayLog)
        {
            if (string.IsNullOrEmpty(cheminPlayLog)) return "";
            try
            {
                const int limite = 8192;
                var tampon = new char[limite + 1];
                int n;
                using (var f = new FileStream(cheminPlayLog, FileMode.Open, FileAccess.Read,
                    FileShare.ReadWrite | FileShare.Delete))
                using (var lecteur = new StreamReader(f, Encoding.UTF8))
                    n = lecteur.ReadBlock(tampon, 0, tampon.Length);
                string texte = new string(tampon, 0, n);
                if (n > limite)
                {
                    int fin = texte.LastIndexOf('\n');
                    if (fin < 0) return "";
                    texte = texte.Substring(0, fin);
                }
                return DepuisEntete(texte);
            }
            catch (Exception ex) when (ex is IOException || ex is UnauthorizedAccessException
                || ex is ArgumentException || ex is NotSupportedException) { return ""; }
        }

        static readonly Regex ConsoleLue = new Regex(@"^console[ \t]+Xbox Series ([XS])[ \t]*$",
            RegexOptions.CultureInvariant);

        public static string DepuisEntete(string texte)
        {
            if (string.IsNullOrEmpty(texte)) return "";
            string profil = "";
            using (var lecteur = new StringReader(texte))
            {
                for (int i = 0; i < 32; ++i)
                {
                    string ligne = lecteur.ReadLine();
                    if (ligne == null) break;
                    if (!ligne.StartsWith("console ", StringComparison.Ordinal)
                        && !ligne.StartsWith("console\t", StringComparison.Ordinal)) continue;
                    var m = ConsoleLue.Match(ligne);
                    if (!m.Success || profil.Length != 0) return "";
                    profil = m.Groups[1].Value == "X" ? "series-x" : "series-s";
                }
            }
            return profil;
        }

        public static string Nom(string profil)
        {
            return profil == "series-x" ? "Series X" : profil == "series-s" ? "Series S" : "inconnu";
        }
    }
}
