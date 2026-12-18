// HNH Launcher : sa propre mise à jour. Le nouvel exécutable est copié à côté de l'ancien,
// son empreinte SHA-256 est contrôlée, puis un petit programme à part (hnh-maj.exe, porté par
// le launcher et posé dans le dossier temporaire) fait l'échange une fois le launcher fermé,
// lance le nouveau, attend qu'il confirme, et remet l'ancien s'il ne confirme pas.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Security.Cryptography;
using System.Text;
using System.Threading;

namespace Hnh
{
    sealed class MajProposee
    {
        public bool Disponible;
        public bool DejaEchouee;      // cette version a déjà été essayée et refusée : pas de nouvel essai tout seul
        public string Version = "";
        public string Sha = "";
        public long Taille;
        public string Phrase = "";
    }

    static class MajLanceur
    {
        public const string NomMaj = "hnh-maj.exe";
        public const string PrefixeDossier = "HNH-Launcher-maj-";
        public const string EnCours = "en cours";

        // (Revue de la 1.6.0, M6) La mise en place de ce launcher (son SHA-256) a déjà échoué sur ce PC, et hnh-maj est revenu
        // en arrière : la carte « HNH build » ne la repropose pas toute seule.
        public static bool DejaEchouee(ReglagesAppli r, string sha256)
        {
            return r != null && !string.IsNullOrEmpty(sha256) && string.Equals(r.MajEchoueeSha, sha256, StringComparison.OrdinalIgnoreCase)
                && !string.IsNullOrEmpty(r.MajEchoueeRaison) && r.MajEchoueeRaison != EnCours;
        }

        // Y a-t-il dans la source un launcher plus récent que celui-ci ? (Seulement quand le
        // launcher tourne depuis une installation : celui de la source ne se remplace pas lui-même.)
        public static MajProposee Chercher(Manifeste m, ISourceFichiers source, ReglagesAppli r)
        {
            var p = new MajProposee();
            // (1.5.3, décision I : jamais de launcher pris sur un autre PC ; EntrePc.)
            if (!EntrePc.Permis && EntrePc.DUnAutrePc(source)) { p.Phrase = "Le launcher ne se met plus à jour depuis un autre PC : une nouvelle version se prend sur la page GitHub du projet."; return p; }
            if (m == null || !m.AUnLauncher) { p.Phrase = "La source ne contient pas de launcher."; return p; }
            p.Version = m.LauncherVersion;
            p.Sha = m.LauncherSha256;
            p.Taille = m.LauncherTaille;
            var dossier = source as SourceDossier;
            if (dossier != null && Chemins.Memes(Chemins.DossierExe, dossier.Dossier)) { p.Phrase = "Ce launcher est celui de la source (version " + Appli.VersionTexte + ")."; return p; }
            int c = Appli.Comparer(m.LauncherVersion, Appli.VersionTexte);
            if (c <= 0) { p.Phrase = "Launcher à jour (version " + Appli.VersionTexte + (c < 0 ? " ; la source a la " + m.LauncherVersion + ", plus ancienne" : "") + ")."; return p; }
            p.Disponible = true;
            if (r != null && r.MajEchoueeSha == m.LauncherSha256 && r.MajEchoueeRaison != EnCours && r.MajEchoueeRaison.Length > 0)
            {
                p.DejaEchouee = true;
                p.Phrase = "La version " + m.LauncherVersion + " du launcher est dans la source, mais sa mise en place a déjà échoué (" + r.MajEchoueeRaison + "). Elle ne sera pas retentée toute seule.";
            }
            else p.Phrase = "Une version plus récente du launcher est dans la source : " + m.LauncherVersion + " (ici : " + Appli.VersionTexte + ").";
            return p;
        }

        static string Jeton()
        {
            byte[] o = new byte[16];
            using (var g = new RNGCryptoServiceProvider()) g.GetBytes(o);
            return Texte.Hex(o);
        }

        public static bool JetonValide(string j)
        {
            if (j == null || j.Length != 32) return false;
            foreach (char c in j) if (!((c >= '0' && c <= '9') || (c >= 'a' && c <= 'f'))) return false;
            return true;
        }

        // Prépare la mise à jour et lance le programme qui fera l'échange. Rend null quand il est
        // lancé (le launcher doit alors se fermer tout de suite) ; sinon la raison du refus.
        public static string Lancer(ISourceFichiers source, Manifeste m, ReglagesAppli r, string argumentsRelance, Suivi suivi, CancellationToken arret)
        {
            // (1.5.3, décision I : jamais de launcher pris sur un autre PC ; EntrePc.)
            if (!EntrePc.Permis && EntrePc.DUnAutrePc(source)) return "le launcher ne se met plus à jour depuis un autre PC : une nouvelle version se prend sur la page GitHub du projet";
            string exe = Chemins.Exe;
            string nouveau = exe + ".nouveau";
            try
            {
                Journal.Info("Mise à jour du launcher : " + Appli.VersionTexte + " -> " + m.LauncherVersion + " depuis " + source.Description);
                if (suivi != null) suivi.Commencer("Copie du nouveau launcher", m.LauncherTaille, 1);
                ResultatCopie c = Copie.Copier(pos => source.Ouvrir(m.LauncherFichier, pos), nouveau, m.LauncherTaille, m.LauncherSha256, DateTime.MinValue, suivi, arret);
                if (c.Annule) return "copie arrêtée";
                if (!c.Reussi) return Refus(nouveau, "le nouveau launcher n'a pas pu être copié ou n'a pas l'empreinte annoncée par la source : " + c.Erreur);
                // (Relu une fois posé : c'est ce fichier-là, sur ce disque, qui sera mis en place.)
                string sha = Hachage.Fichier(nouveau, null, arret);
                if (!string.Equals(sha, m.LauncherSha256, StringComparison.OrdinalIgnoreCase))
                    return Refus(nouveau, "l'empreinte SHA-256 du fichier copié (" + sha.Substring(0, 12) + "…) n'est pas celle de la source (" + m.LauncherSha256.Substring(0, 12) + "…)");
                string version = Installation.VersionExe(nouveau);
                if (version != m.LauncherVersion)
                    return Refus(nouveau, "le fichier de la source n'est pas le launcher annoncé (version lue : « " + version + " », annoncée : " + m.LauncherVersion + ")");
                return Demarrer(exe, nouveau, version, m.LauncherSha256, r, argumentsRelance);
            }
            catch (Exception e)
            {
                Journal.Erreur("Mise à jour du launcher impossible", e);
                return Refus(nouveau, e.Message);
            }
        }

        // (1.6.0) La même chose depuis un fichier déjà téléchargé et contrôlé (maj-hnh\telechargement\<empreinte>, par
        // TelechargementBuild) : copié à côté de l'exe, son empreinte et sa version relues, jamais plus ancien que
        // celui-ci. null quand hnh-maj.exe est lancé (le launcher doit se fermer tout de suite) ; sinon la raison.
        public static string LancerDepuisFichier(string fichier, string sha256, long taille, ReglagesAppli r, string argumentsRelance, CancellationToken arret)
        {
            string exe = Chemins.Exe;
            string nouveau = exe + ".nouveau";
            try
            {
                var i = new FileInfo(fichier);
                if (!i.Exists || i.Length != taille) return "le nouveau launcher téléchargé manque ou n'a pas la taille attendue";
                Journal.Info("Mise à jour du launcher depuis le build téléchargé : " + Appli.VersionTexte + " -> " + Installation.VersionExe(fichier));
                string tmp = nouveau + ".tmp-hnh";
                File.Copy(fichier, tmp, true);
                using (var f = new FileStream(tmp, FileMode.Open, FileAccess.ReadWrite, FileShare.None)) f.Flush(true);
                Natif.Remplacer(tmp, nouveau);
                string sha = Hachage.Fichier(nouveau, null, arret);
                if (!string.Equals(sha, sha256, StringComparison.OrdinalIgnoreCase))
                    return Refus(nouveau, "l'empreinte SHA-256 du fichier copié (" + sha.Substring(0, 12) + "…) n'est pas celle de la publication (" + sha256.Substring(0, 12) + "…)");
                string version = Installation.VersionExe(nouveau);
                if (version.Length == 0) return Refus(nouveau, "le fichier téléchargé n'est pas un launcher lisible");
                if (Appli.Comparer(version, Appli.VersionTexte) < 0) return Refus(nouveau, "le launcher publié (" + version + ") est plus ancien que celui-ci (" + Appli.VersionTexte + ")");
                return Demarrer(exe, nouveau, version, sha256.ToLowerInvariant(), r, argumentsRelance);
            }
            catch (Exception e)
            {
                Journal.Erreur("Mise à jour du launcher impossible", e);
                return Refus(nouveau, e.Message);
            }
        }

        // Pose hnh-maj.exe dans un dossier temporaire à lui et le lance : il fera l'échange une fois ce launcher fermé.
        static string Demarrer(string exe, string nouveau, string version, string sha256, ReglagesAppli r, string argumentsRelance)
        {
            try
            {
                byte[] maj = Installation.Ressource(NomMaj);
                if (maj == null) return Refus(nouveau, "ce launcher ne porte pas son programme de mise à jour");
                string jeton = Jeton();
                string dossier = Path.Combine(Path.GetTempPath(), PrefixeDossier + jeton);
                Directory.CreateDirectory(dossier);
                string exeMaj = Path.Combine(dossier, NomMaj);
                File.WriteAllBytes(exeMaj, maj);
                if (r != null)
                {
                    r.MajEchoueeVersion = version;
                    r.MajEchoueeSha = sha256;
                    r.MajEchoueeRaison = EnCours;
                    r.Enregistrer();
                }
                var a = new StringBuilder();
                a.Append("--pid ").Append(Process.GetCurrentProcess().Id);
                a.Append(" --exe \"").Append(exe).Append('"');
                a.Append(" --nouveau \"").Append(nouveau).Append('"');
                a.Append(" --sha256 ").Append(sha256);
                a.Append(" --jeton ").Append(jeton);
                a.Append(" --dossier \"").Append(dossier).Append('"');
                a.Append(" --journal \"").Append(Journal.Dossier ?? Chemins.DonneesAppli).Append('"');
                if (!string.IsNullOrEmpty(argumentsRelance)) a.Append(" --relance ").Append(Convert.ToBase64String(Encoding.UTF8.GetBytes(argumentsRelance)));
                var psi = new ProcessStartInfo(exeMaj, a.ToString());
                psi.UseShellExecute = false;
                psi.CreateNoWindow = true;
                psi.WindowStyle = ProcessWindowStyle.Hidden;
                psi.WorkingDirectory = dossier;
                using (Process p = Process.Start(psi))
                    Journal.Info("Programme de mise à jour lancé (processus " + (p == null ? "?" : p.Id.ToString()) + ", jeton " + jeton + ") : le launcher se ferme pour lui laisser la place.");
                return null;
            }
            catch (Exception e)
            {
                Journal.Erreur("Mise à jour du launcher impossible", e);
                return Refus(nouveau, e.Message);
            }
        }

        static string Refus(string nouveau, string raison)
        {
            // (Le fichier refusé est le nôtre, posé à l'instant : il est retiré.)
            foreach (string f in new[] { nouveau, nouveau + Copie.Suffixe }) { try { if (File.Exists(f)) File.Delete(f); } catch { } }
            Journal.Alerte("Mise à jour du launcher refusée, rien n'a été remplacé : " + raison);
            return raison;
        }

        // À chaque démarrage : confirmer une mise à jour réussie, ou dire qu'elle a échoué.
        // Rend le message à montrer (null : rien à dire).
        public static string AuDemarrage(Arguments a, ReglagesAppli r)
        {
            string message = null;
            if (a.A("maj-ok"))
            {
                string jeton = a.Valeur("maj-ok"), dossier = a.Valeur("maj-dossier");
#if ESSAI_DEFECTUEUX
                // (Version d'essai fabriquée exprès : elle ne confirme jamais.)
                Journal.Alerte("ESSAI : cette version défectueuse ne confirme pas sa mise à jour (jeton " + jeton + ").");
                Thread.Sleep(Timeout.Infinite);
#else
                bool bon = JetonValide(jeton) && !string.IsNullOrEmpty(dossier) && Directory.Exists(dossier)
                    && Path.GetFileName(dossier.TrimEnd('\\')).Equals(PrefixeDossier + jeton, StringComparison.OrdinalIgnoreCase);
                if (bon)
                {
                    try
                    {
                        File.WriteAllText(Path.Combine(dossier, jeton + ".confirme"), Appli.VersionTexte);
                        Journal.Info("Mise à jour du launcher confirmée : version " + Appli.VersionTexte + " en place (jeton " + jeton + ").");
                        message = "Le launcher a été mis à jour : version " + Appli.VersionTexte + ".";
                    }
                    catch (Exception e) { Journal.Erreur("Confirmation de la mise à jour impossible", e); }
                }
                else Journal.Alerte("Confirmation de mise à jour demandée avec un jeton ou un dossier inattendu : ignorée.");
                r.MajEchoueeVersion = r.MajEchoueeSha = r.MajEchoueeRaison = "";
                r.Enregistrer();
#endif
            }
            else if (a.A("maj-echec"))
            {
                string raison;
                try { raison = Encoding.UTF8.GetString(Convert.FromBase64String(a.Valeur("maj-echec"))); } catch { raison = a.Valeur("maj-echec"); }
                if (string.IsNullOrWhiteSpace(raison)) raison = "raison inconnue";
                r.MajEchoueeRaison = raison;
                r.Enregistrer();
                message = "La mise à jour du launcher" + (r.MajEchoueeVersion.Length > 0 ? " vers la version " + r.MajEchoueeVersion : "") + " a échoué : " + raison + " C'est l'ancienne version (" + Appli.VersionTexte + ") qui est en place ; tout fonctionne comme avant.";
                Journal.Alerte(message);
            }
            else if (r.MajEchoueeRaison == EnCours)
            {
                if (r.MajEchoueeVersion == Appli.VersionTexte) { r.MajEchoueeVersion = r.MajEchoueeSha = r.MajEchoueeRaison = ""; r.Enregistrer(); }
                else
                {
                    r.MajEchoueeRaison = "le programme de mise à jour n'est pas allé au bout.";
                    r.Enregistrer();
                    message = "La mise à jour du launcher vers la version " + r.MajEchoueeVersion + " n'a pas abouti. Cette version (" + Appli.VersionTexte + ") reste en place.";
                    Journal.Alerte(message);
                }
            }
            Menage();
            return message;
        }

        // Retire ce que d'anciennes mises à jour ont laissé dans le dossier temporaire (les
        // dossiers du launcher, vieux de plus de deux jours) et un « .nouveau » resté à côté de l'exe.
        static void Menage()
        {
            try
            {
                foreach (string d in Directory.GetDirectories(Path.GetTempPath(), PrefixeDossier + "*"))
                {
                    if (!JetonValide(Path.GetFileName(d).Substring(PrefixeDossier.Length))) continue;
                    if ((DateTime.UtcNow - Directory.GetLastWriteTimeUtc(d)).TotalDays < 2) continue;
                    try { Directory.Delete(d, true); } catch { }
                }
            }
            catch { }
        }
    }

    // Les options de la ligne de commande : « --nom valeur » ou « --nom ».
    sealed class Arguments
    {
        readonly Dictionary<string, string> table = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        public readonly string[] Bruts;

        public Arguments(string[] args)
        {
            Bruts = args ?? new string[0];
            for (int i = 0; i < Bruts.Length; i++)
            {
                string a = Bruts[i];
                if (!a.StartsWith("--", StringComparison.Ordinal)) continue;
                string valeur = "";
                if (i + 1 < Bruts.Length && !Bruts[i + 1].StartsWith("--", StringComparison.Ordinal)) valeur = Bruts[++i];
                table[a.Substring(2)] = valeur;
            }
        }

        public bool A(string nom) { return table.ContainsKey(nom); }
        public string Valeur(string nom, string defaut = "") { string v; return table.TryGetValue(nom, out v) ? v : defaut; }
    }
}
