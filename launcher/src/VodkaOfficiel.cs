// HNH Launcher (1.6.1, règle 33) : les fichiers de VODKA tels que son auteur les publie.
// Tout ce que VODKA publie lui-même part sur GitHub : un fichier identique octet pour octet (même SHA-256) à un fichier de
// la release officielle vodka-win64.zip (liste dans VodkaOfficiel.Liste.cs, écrite par vodka-officiel.py) est « depot ».
// Un shader tiré du jeu qui n'en fait pas partie (fait sur ce PC, ou modifié) ne part jamais (règle 22).
// (1.7.0, mission du 14 déc., paragraphe 7) Plus aucun fichier officiel de VODKA dans nos releases : un tel fichier vient de
// la release officielle elle-même (VodkaOfficiel.Url, son SHA-256 et celui de chaque fichier dans le manifeste signé), sauf
// le texte de la GPL et les notices de licence qui doivent accompagner un vodka.exe sous GPL (LicenceAdmise).
using System;
using System.Collections.Generic;
using System.Linq;

namespace Hnh
{
    sealed class FichierVodka
    {
        public readonly string Chemin;
        public readonly long Taille;
        public readonly string Sha256;
        public FichierVodka(string chemin, long taille, string sha256) { Chemin = chemin; Taille = taille; Sha256 = sha256; }
    }

    static partial class VodkaOfficiel
    {
        static HashSet<string> empreintes;

        // Vrai si ce contenu est celui d'un fichier de la release officielle de VODKA.
        public static bool Contient(string sha256)
        {
            if (string.IsNullOrEmpty(sha256)) return false;
            if (empreintes == null) empreintes = new HashSet<string>(Fichiers.Select(f => f.Sha256), StringComparer.OrdinalIgnoreCase);
            return empreintes.Contains(sha256);
        }

        // (1.7.0) Le fichier de la release officielle qui a ce contenu : toujours le même pour un même contenu (le premier
        // par son chemin), pour qu'un contenu n'ait qu'une provenance dans un manifeste. null s'il n'en fait pas partie.
        public static FichierVodka Canonique(string sha256)
        {
            if (string.IsNullOrEmpty(sha256)) return null;
            return Fichiers.Where(f => string.Equals(f.Sha256, sha256, StringComparison.OrdinalIgnoreCase))
                .OrderBy(f => f.Chemin, StringComparer.Ordinal).FirstOrDefault();
        }

        // (1.7.0, paragraphe 7) Les seuls fichiers officiels de VODKA admis dans nos releases : le texte de la GPL (LICENSE) et
        // les notices de licence qui accompagnent un vodka.exe sous GPL (licenses/ : D3D12MA, VI-Ultrawide).
        public static bool LicenceAdmise(string sha256)
        {
            FichierVodka f = Canonique(sha256);
            return f != null && (f.Chemin == "LICENSE" || f.Chemin.StartsWith("licenses/", StringComparison.Ordinal));
        }

        // Un shader du jeu ou tiré du jeu : un .dxil, tout fichier d'un dossier shader-replace, shaders/replace ou shaders/disabled.
        public static bool EstShaderDuJeu(string chemin)
        {
            string c = (chemin ?? "").Replace('\\', '/').ToLowerInvariant();
            string[] p = c.Split('/');
            for (int k = 0; k + 1 < p.Length; k++)
                if (p[k] == "shader-replace" || (p[k] == "shaders" && (p[k + 1] == "replace" || p[k + 1] == "disabled"))) return true;
            return c.EndsWith(".dxil", StringComparison.Ordinal);
        }
    }
}
