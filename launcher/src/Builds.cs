// HNH Launcher (1.6.1, consigne du joueur du 13 déc.) : les trois builds qu'on choisit sur chaque PC.
//  - « HNH build » : notre build basé sur VODKA (la publication hnh-publication.json), choisi et téléchargé tout seul sur un
//    PC neuf ; il est installé à la racine de l'installation (outil\vodka), comme depuis la 1.6.0 ;
//  - « VODKA » : VODKA officiel (VodkaOfficiel.Version : 0.7.1 depuis la 1.7.0), tel que son auteur le publie (hnh-publication-vodka.json),
//    dans outil\vodka-officiel ; (1.7.0) ses fichiers viennent de la release de son auteur, jamais de la nôtre ;
//  - « Build d'avant » : notre ancienne base, HNH-2026.12.05.2, d'avant VODKA (hnh-publication-avant.json), dans
//    outil\build-avant ; sur le PC principal, c'est le secours (outil\victory.exe).
// Chaque build a sa propre publication signée dans la même release (les contenus, nommés par leur empreinte, sont communs),
// et sa propre racine : son manifeste installé, son retour arrière et ses téléchargements ne touchent pas les autres. Le
// choix ne touche jamais aux sauvegardes, ni au jeu, ni aux réglages des autres builds.
using System;
using System.IO;
using System.Linq;

namespace Hnh
{
    sealed class BuildDuJeu
    {
        public string Cle = "";          // « » : HNH build ; « vodka » ; « avant »
        public string Nom = "";
        public string Ligne = "";        // l'explication, en une ligne
        public string Dossier = "";      // sous l'installation (« » : l'installation elle-même)
        public string Manifeste { get { return Cle.Length == 0 ? ManifestePublication.NomFichier : "hnh-publication-" + Cle + ".json"; } }
        public string Signature { get { return Cle.Length == 0 ? ManifestePublication.NomSignature : "hnh-publication-" + Cle + ".sig"; } }
        public string Racine(string installation) { return Dossier.Length == 0 ? installation : Path.Combine(installation, Dossier); }
    }

    static class Builds
    {
        // (1.7.1) Aucune version écrite ici : celle qu'on montre est lue dans le paquet installé (LigneDe).
        public static readonly BuildDuJeu Hnh = new BuildDuJeu { Cle = "", Nom = "HNH GPT", Ligne = "Copie indépendante du lot 2 de VODKA. C'est celui choisi par défaut.", Dossier = "" };
        public static readonly BuildDuJeu Vodka = new BuildDuJeu { Cle = "vodka", Nom = "VODKA", Ligne = "VODKA officiel, tel que son auteur le publie.", Dossier = @"outil\vodka-officiel" };
        public static readonly BuildDuJeu Avant = new BuildDuJeu { Cle = "avant", Nom = "Build d'avant", Ligne = "Notre ancienne base, d'avant VODKA.", Dossier = @"outil\build-avant" };
        public static readonly BuildDuJeu[] Tous = { Hnh, Vodka, Avant };

        public static BuildDuJeu De(string cle) { return Tous.FirstOrDefault(b => b.Cle == (cle ?? "")) ?? Hnh; }

        // (1.7.1) La ligne d'un paquet installé, avec la version de VODKA lue dans ce paquet (VODKA\CHANGELOG.md, sinon
        // BUILD.txt : Vodka.VersionDe), jamais écrite en dur : « Notre build basé sur VODKA 0.7.1. … », « VODKA 0.7.1
        // officiel, tel que son auteur le publie. » Sans version lue, aucune n'est dite.
        public static string LigneDe(PaquetVodka p)
        {
            if (p == null) return Hnh.Ligne;
            string vv = global::Hnh.Vodka.NomVodka(p.VersionVodka);
            if (global::Hnh.Vodka.BuildDe(p) == Vodka)
                return p.Commit.Length > 0 ? vv + " (skuza), compilé tel quel depuis son code (commit " + Court(p.Commit) + ")." : vv + " officiel, tel que son auteur le publie.";
            string l = "Notre build basé sur " + vv + ". C'est celui choisi par défaut.";
            if (p.Commit.Length > 0) l += " Commit " + Court(p.Commit) + (p.Compile.Length > 0 ? ", compilé le " + global::Hnh.Vodka.DateLisible(p.Compile) : "") + ".";
            return l;
        }

        static string Court(string commit) { return commit.Length > 8 ? commit.Substring(0, 8) : commit; }
    }
}
