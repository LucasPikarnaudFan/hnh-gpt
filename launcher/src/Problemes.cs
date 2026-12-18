// HNH Launcher : la base des problèmes connus et leurs corrections. Une table : ce qui fait
// reconnaître le problème, ce qu'on en dit, les corrections proposées. Aucune correction ne
// supprime quoi que ce soit, sauf « Supprimer les anciens caches », demandée à part.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;

namespace Hnh
{
    sealed class ContexteProblemes
    {
        public string Racine = "";
        public Diagnostic D;
        public DernierPlantage P;
        public Comparaison C;          // la dernière vérification, si elle a été faite
        public bool SourceConnue;
    }

    sealed class Correction
    {
        public string Cle;        // ce que la fenêtre doit faire
        public string Bouton;
        public string Question;   // ce qui est demandé avant d'agir ; null : rien n'est changé (simple lien)
    }

    sealed class ProblemeConnu
    {
        public string Cle, Titre, Texte;
        public Gravite G;
        public readonly List<Correction> Corrections = new List<Correction>();
    }

    static class Problemes
    {
        sealed class Regle
        {
            public string Cle;
            public Gravite G;
            public string Titre;
            // Rend ce qu'on dit du problème quand il est là, null quand il n'y est pas.
            public Func<ContexteProblemes, string> Voir;
            public string[] Corrections;
        }

        static readonly Dictionary<string, Correction> LesCorrections = new[]
        {
            new Correction { Cle = "reparer-dll", Bouton = "Remettre les fichiers manquants", Question = "Les fichiers manquants vont être recopiés depuis la source, à côté de victory.exe. Rien d'autre n'est modifié." },
            new Correction { Cle = "page-pilote", Bouton = "Ouvrir la page du fabricant", Question = null },
            new Correction { Cle = "verifier", Bouton = "Aller à « Vérifier et réparer »", Question = null },
            new Correction { Cle = "reinitialiser-reglages", Bouton = "Réinitialiser les réglages", Question = "Les deux fichiers de réglages (outil\\lanceur-reglages.json et victory-settings.txt) vont être renommés en « .sauvegarde-date » : rien n'est supprimé, et le lanceur repartira de ses réglages d'origine. Pour revenir en arrière, il suffira de leur rendre leur nom." },
            new Correction { Cle = "vider-cache", Bouton = "Vider le cache de shaders", Question = "Le dossier du cache de shaders va être renommé en « cache.ancien-date » : rien n'est supprimé. L'outil en refera un neuf ; la préparation des shaders sera à refaire (plusieurs minutes)." },
            new Correction { Cle = "anciens-caches", Bouton = "Supprimer les anciens caches…", Question = "Les anciens caches de shaders mis de côté (dossiers « cache.ancien-… ») vont être SUPPRIMÉS pour de bon. C'est la seule action du launcher qui efface des fichiers ; le cache en service n'est pas touché." },
            new Correction { Cle = "lancement", Bouton = "Aller à « Lancement »", Question = null },
            new Correction { Cle = "rapport", Bouton = "Créer un rapport", Question = null },
        }.ToDictionary(c => c.Cle);

        static Constat ConstatDe(ContexteProblemes c, params string[] cles)
        {
            if (c.D == null) return null;
            return c.D.Constats.FirstOrDefault(x => Array.IndexOf(cles, x.Cle) >= 0 && (x.G == Gravite.Bloque || x.G == Gravite.Limite));
        }

        static Explication Explique(ContexteProblemes c, string probleme)
        {
            return c.P == null ? null : c.P.Explications.FirstOrDefault(e => e.Probleme == probleme);
        }

        static readonly Regle[] Table =
        {
            new Regle { Cle = "dll-manquante", G = Gravite.Bloque, Titre = "Un fichier nécessaire à l'outil manque (DLL)",
                Voir = c => c.D != null && c.D.DllManquantes.Count > 0
                    ? "victory.exe a besoin de " + string.Join(", ", c.D.DllManquantes) + ", qui ne se trouve ni à côté de lui ni dans Windows. Il n'y a rien à installer : ces fichiers sont dans la source et se remettent d'un clic."
                    : Explique(c, "dll-manquante") != null ? Explique(c, "dll-manquante").Dit : null,
                Corrections = new[] { "reparer-dll" } },
            new Regle { Cle = "pilote-ancien", G = Gravite.Limite, Titre = "Pilote graphique trop ancien",
                Voir = c =>
                {
                    Constat k = ConstatDe(c,"pilote");
                    if (k != null) return k.Texte + " Le launcher ne télécharge rien : la page s'ouvre dans ton navigateur, et c'est toi qui installes le pilote.";
                    Explication e = Explique(c, "pilote-ancien");
                    return e == null ? null : e.Dit;
                },
                Corrections = new[] { "page-pilote" } },
            new Regle { Cle = "fichiers-abimes", G = Gravite.Bloque, Titre = "Fichiers manquants ou abîmés",
                Voir = c =>
                {
                    if (c.C != null && c.C.NombreACopier > 0)
                        return "La dernière vérification a trouvé " + Texte.Pluriel(c.C.NombreManquants, "fichier manquant", "fichiers manquants") + " et " + Texte.Pluriel(c.C.NombreDifferents, "fichier abîmé ou différent", "fichiers abîmés ou différents")
                            + " (" + Texte.Taille(c.C.OctetsACopier) + " à recopier depuis la source).";
                    Explication e = Explique(c, "fichiers-abimes");
                    return e == null ? null : e.Dit;
                },
                Corrections = new[] { "verifier" } },
            new Regle { Cle = "carte-perdue", G = Gravite.Limite, Titre = "La carte graphique a lâché en cours de jeu",
                Voir = c => { Explication e = Explique(c, "carte-perdue"); return e == null ? null : e.Dit; },
                Corrections = new[] { "page-pilote", "lancement" } },
            new Regle { Cle = "plantage-lancement", G = Gravite.Limite, Titre = "Le jeu ou l'outil s'est arrêté tout seul",
                Voir = c =>
                {
                    Explication e = Explique(c, "plantage-lancement");
                    return e == null ? null : e.Dit + " Dans l'ordre : réinitialiser les réglages, puis vider le cache de shaders, puis vérifier les fichiers.";
                },
                Corrections = new[] { "reinitialiser-reglages", "vider-cache", "verifier", "rapport" } },
            new Regle { Cle = "memoire", G = Gravite.Limite, Titre = "Pas assez de mémoire",
                Voir = c =>
                {
                    Explication e = Explique(c, "memoire");
                    if (e != null) return e.Dit;
                    Constat k = ConstatDe(c,"ram");
                    return k == null ? null : k.Texte;
                },
                Corrections = new[] { "lancement" } },
            new Regle { Cle = "place", G = Gravite.Bloque, Titre = "Pas assez de place sur le disque",
                Voir = c =>
                {
                    Constat k = ConstatDe(c,"place", "place-cache");
                    if (k == null) return null;
                    long anciens = TailleAnciensCaches();
                    return k.Texte + (anciens > 0 ? " Les anciens caches de shaders mis de côté occupent " + Texte.Taille(anciens) + " : ils peuvent être supprimés." : "");
                },
                Corrections = new[] { "anciens-caches" } },
            new Regle { Cle = "disque-dur", G = Gravite.Limite, Titre = "Le jeu est sur un disque dur",
                Voir = c => c.D != null && c.D.Disque.EstDisqueDur ? "Le jeu est installé sur un disque dur" + (c.D.Disque.Modele.Length > 0 ? " (" + c.D.Disque.Modele + ")" : "")
                    + " : chargements longs, textures en retard, saccades en roulant vite. Le remède est de l'installer sur un SSD (« Installation et mises à jour », en choisissant un autre dossier)." : null,
                Corrections = new string[0] },
        };

        public static List<ProblemeConnu> Trouver(ContexteProblemes c)
        {
            var l = new List<ProblemeConnu>();
            foreach (Regle r in Table)
            {
                string texte;
                try { texte = r.Voir(c); } catch (Exception e) { Journal.Erreur("Problème connu « " + r.Cle + " » non évalué", e); continue; }
                if (texte == null) continue;
                var p = new ProblemeConnu { Cle = r.Cle, Titre = r.Titre, Texte = texte, G = r.G };
                if (r.Cle == "place")
                {
                    // (Quand la place est seulement juste, ce n'est pas un blocage.)
                    Constat k = ConstatDe(c, "place", "place-cache");
                    if (k != null && k.G == Gravite.Limite) { p.G = Gravite.Limite; p.Titre = "Peu de place sur le disque"; }
                }
                foreach (string cle in r.Corrections)
                {
                    if (cle == "anciens-caches" && AnciensCaches().Count == 0) continue;
                    if (cle == "page-pilote" && (c.D == null || c.D.Choisie == null || c.D.Choisie.AdressePilote.Length == 0)) continue;
                    if ((cle == "reparer-dll" || cle == "verifier") && string.IsNullOrEmpty(c.Racine)) continue;
                    Correction modele = LesCorrections[cle];
                    string bouton = modele.Bouton;
                    if (cle == "page-pilote") bouton = "Ouvrir la page de " + c.D.Choisie.NomFabricant + " (" + c.D.Choisie.PagePilote + ")";
                    p.Corrections.Add(new Correction { Cle = cle, Bouton = bouton, Question = modele.Question });
                }
                l.Add(p);
            }
            return l;
        }

        // Toutes les corrections qui changent quelque chose, proposées aussi hors de tout problème
        // reconnu (« Le jeu plante au lancement » ne laisse pas toujours de trace).
        public static List<Correction> ToujoursProposees()
        {
            var l = new List<Correction> { LesCorrections["reinitialiser-reglages"], LesCorrections["vider-cache"] };
            if (AnciensCaches().Count > 0) l.Add(LesCorrections["anciens-caches"]);
            return l;
        }

        static string Horodatage() { return DateTime.Now.ToString("yyyyMMdd-HHmmss"); }

        // « Réinitialiser les réglages » : les deux fichiers sont RENOMMÉS, jamais supprimés.
        public static string ReinitialiserReglages(string racine)
        {
            var faits = new List<string>();
            string suffixe = ".sauvegarde-" + Horodatage();
            foreach (string f in new[] { ReglagesLanceur.Chemin(racine), Path.Combine(Chemins.DonneesOutil, "victory-settings.txt") })
            {
                if (!File.Exists(f)) continue;
                string vers = f + suffixe;
                File.Move(f, vers);
                faits.Add(vers);
                Journal.Info("Réglages mis de côté : " + f + " -> " + vers);
            }
            if (faits.Count == 0) return "Aucun fichier de réglages n'existait : il n'y avait rien à réinitialiser.";
            return "Réglages réinitialisés. Les anciens sont gardés sous : " + string.Join(" et ", faits.Select(Path.GetFileName)) + ". Au prochain lancement, le lanceur repart de ses réglages d'origine.";
        }

        public static string DossierCache { get { return Path.Combine(Chemins.DonneesOutil, "cache"); } }

        public static long TailleDossier(string dossier)
        {
            long t = 0;
            try
            {
                if (!Directory.Exists(dossier)) return 0;
                foreach (string f in Directory.EnumerateFiles(dossier, "*", SearchOption.AllDirectories)) { try { t += new FileInfo(f).Length; } catch { } }
            }
            catch { }
            return t;
        }

        // « Vider le cache de shaders » : le dossier est RENOMMÉ en cache.ancien-<date>.
        public static string ViderCacheShaders()
        {
            string cache = DossierCache;
            if (!Directory.Exists(cache)) return "Il n'y a pas de cache de shaders (" + cache + ") : rien à vider.";
            if (Programmes.JeuEnCours()) return "Le jeu ou l'outil tourne : ferme-le d'abord, le cache est en service.";
            long taille = TailleDossier(cache);
            string vers = cache + ".ancien-" + Horodatage();
            Directory.Move(cache, vers);
            Journal.Info("Cache de shaders mis de côté : " + cache + " -> " + vers + " (" + Texte.Taille(taille) + ")");
            return "Cache de shaders vidé : les " + Texte.Taille(taille) + " d'avant sont gardés dans « " + Path.GetFileName(vers) + " ». La préparation des shaders est à refaire (page « Lancement »).";
        }

        public static List<string> AnciensCaches()
        {
            try
            {
                if (!Directory.Exists(Chemins.DonneesOutil)) return new List<string>();
                return Directory.GetDirectories(Chemins.DonneesOutil, "cache.ancien-*").OrderBy(d => d, StringComparer.OrdinalIgnoreCase).ToList();
            }
            catch { return new List<string>(); }
        }

        public static long TailleAnciensCaches() { return AnciensCaches().Sum(d => TailleDossier(d)); }

        // La seule suppression que fait le launcher, demandée par un bouton à part et confirmée.
        public static string SupprimerAnciensCaches()
        {
            var l = AnciensCaches();
            if (l.Count == 0) return "Aucun ancien cache à supprimer.";
            long total = 0;
            int faits = 0;
            var fautes = new StringBuilder();
            foreach (string d in l)
            {
                // (Seulement des dossiers « cache.ancien-… » posés directement dans le dossier de l'outil.)
                if (!Chemins.Memes(Path.GetDirectoryName(d), Chemins.DonneesOutil) || !Path.GetFileName(d).StartsWith("cache.ancien-", StringComparison.OrdinalIgnoreCase)) continue;
                long t = TailleDossier(d);
                try { Directory.Delete(d, true); total += t; faits++; Journal.Info("Ancien cache supprimé : " + d + " (" + Texte.Taille(t) + ")"); }
                catch (Exception e) { fautes.Append(' ').Append(Path.GetFileName(d)).Append(" : ").Append(e.Message); Journal.Erreur("Suppression impossible : " + d, e); }
            }
            return Texte.Pluriel(faits, "ancien cache supprimé", "anciens caches supprimés") + " : " + Texte.Taille(total) + " libérés." + (fautes.Length > 0 ? " Non supprimés :" + fautes : "");
        }
    }
}
