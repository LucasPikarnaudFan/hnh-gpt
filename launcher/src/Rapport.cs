// HNH Launcher : « Créer un rapport ». Un fichier zip avec le diagnostic, les journaux, les
// réglages et le dernier fichier de vidage. Aucun fichier du jeu, aucune sauvegarde, aucun cache.
using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Text;

namespace Hnh
{
    sealed class ResultatRapport
    {
        public bool Reussi;
        public string Fichier = "";
        public long Taille;
        public string Erreur;
        public readonly List<string> Contenu = new List<string>();   // « nom (taille) »
        public readonly List<string> Notes = new List<string>();     // ce qui a été coupé ou laissé de côté
    }

    static class Rapport
    {
        public const long Gros = 20L * 1024 * 1024;        // au-delà, un journal est coupé
        public const long Debut = 2L * 1024 * 1024;
        public const long Fin = 8L * 1024 * 1024;
        public const long VidageMax = 64L * 1024 * 1024;

        // Ce que le rapport contient, dit avant de le créer.
        public const string Avertissement = "Le rapport contient le nom de ce PC, ton nom d'utilisateur Windows (il figure dans les chemins des fichiers) et la liste du matériel. Il ne contient aucun fichier du jeu, aucune sauvegarde et aucun cache de shaders. Rien n'est envoyé : le fichier zip reste sur ce PC, c'est toi qui décides à qui le donner.";

        public static string DossierParDefaut(string racine)
        {
            return string.IsNullOrEmpty(racine) ? Path.Combine(Chemins.DonneesAppli, "rapports") : Path.Combine(racine, "journal", "rapports");
        }

        public static ResultatRapport Creer(string racine, string dossier, Diagnostic d, DernierPlantage p)
        {
            var r = new ResultatRapport();
            try
            {
                Directory.CreateDirectory(dossier);
                r.Fichier = Path.Combine(dossier, "rapport-hnh-" + DateTime.Now.ToString("yyyyMMdd-HHmmss") + ".zip");
                string tmp = r.Fichier + ".tmp";
                using (var flux = new FileStream(tmp, FileMode.Create, FileAccess.ReadWrite, FileShare.None))
                using (var zip = new ZipArchive(flux, ZipArchiveMode.Create))
                {
                    if (d != null)
                    {
                        Texte(zip, r, "diagnostic.txt", d.VersTexte());
                        Texte(zip, r, "diagnostic.json", Json.Ecrire(d.VersJson()));
                    }
                    if (p != null) Texte(zip, r, "dernier-plantage.txt", p.VersTexte());

                    // Le journal du launcher : celui du jour et les deux d'avant.
                    string dj = Journal.Dossier;
                    if (dj != null && Directory.Exists(dj))
                        foreach (FileInfo f in new DirectoryInfo(dj).GetFiles("launcher-*.log").OrderByDescending(x => x.Name).Take(3))
                            Fichier(zip, r, "launcher/" + f.Name, f.FullName);
                    string verification = Installation.FichierDerniereVerification;
                    if (File.Exists(verification)) Fichier(zip, r, "derniere-verification.txt", verification);
                    else r.Notes.Add("Pas de résultat de vérification : aucune vérification n'a encore été faite avec le launcher.");

                    if (!string.IsNullOrEmpty(racine))
                    {
                        // (Des journaux, pas des fichiers du jeu : le dossier du zip le dit dans son nom.)
                        foreach (string j in Plantages.DerniersJournaux(racine, 3)) Fichier(zip, r, "journaux-du-jeu/" + Path.GetFileName(j), j);
                        Fichier(zip, r, "journaux-du-jeu/crashes.log", Path.Combine(racine, "journal", "logs", "crashes.log"));
                        Fichier(zip, r, "reglages/lanceur-reglages.json", ReglagesLanceur.Chemin(racine));
                        Fichier(zip, r, "reglages/version-hnh.txt", Path.Combine(racine, "outil", "version-hnh.txt"));
                    }
                    Fichier(zip, r, "reglages/victory-settings.txt", Path.Combine(Chemins.DonneesOutil, "victory-settings.txt"));

                    string vidage = Plantages.DernierVidage(racine);
                    if (vidage != null)
                    {
                        long t = new FileInfo(vidage).Length;
                        if (t < VidageMax) Fichier(zip, r, "plantage/" + Path.GetFileName(vidage), vidage);
                        else r.Notes.Add("Le dernier fichier de vidage (" + Path.GetFileName(vidage) + ", " + Hnh.Texte.Taille(t) + ") dépasse 64 Mo : il n'est pas dans le rapport. Il se trouve dans " + Path.GetDirectoryName(vidage) + ".");
                    }
                    else r.Notes.Add("Aucun fichier de vidage (victory*.dmp) n'a été trouvé.");

                    var lisez = new StringBuilder();
                    lisez.AppendLine("Rapport de HNH Launcher " + Appli.VersionTexte + ", créé le " + DateTime.Now.ToString("dd/MM/yyyy à HH:mm:ss", Hnh.Texte.Fr));
                    lisez.AppendLine("PC : " + Environment.MachineName + " ; installation : " + (string.IsNullOrEmpty(racine) ? "aucune" : racine));
                    lisez.AppendLine();
                    lisez.AppendLine(Avertissement);
                    lisez.AppendLine();
                    lisez.AppendLine("Contenu :");
                    foreach (string c in r.Contenu) lisez.AppendLine("  " + c);
                    if (r.Notes.Count > 0)
                    {
                        lisez.AppendLine();
                        lisez.AppendLine("À savoir :");
                        foreach (string n in r.Notes) lisez.AppendLine("  " + n);
                    }
                    Texte(zip, r, "LISEZ-MOI.txt", lisez.ToString());
                }
                Natif.Remplacer(tmp, r.Fichier);
                r.Taille = new FileInfo(r.Fichier).Length;
                r.Reussi = true;
                Journal.Info("Rapport créé : " + r.Fichier + " (" + Hnh.Texte.Taille(r.Taille) + ", " + r.Contenu.Count + " fichiers)");
            }
            catch (Exception e)
            {
                r.Erreur = e.Message;
                Journal.Erreur("Rapport non créé", e);
                try { if (File.Exists(r.Fichier + ".tmp")) File.Delete(r.Fichier + ".tmp"); } catch { }
            }
            return r;
        }

        static void Texte(ZipArchive zip, ResultatRapport r, string nom, string contenu)
        {
            ZipArchiveEntry e = zip.CreateEntry(nom, CompressionLevel.Optimal);
            byte[] o = new UTF8Encoding(true).GetPreamble().Concat(Encoding.UTF8.GetBytes(contenu)).ToArray();
            using (Stream s = e.Open()) s.Write(o, 0, o.Length);
            r.Contenu.Add(nom + " (" + Hnh.Texte.Taille(o.Length) + ")");
        }

        // Ajoute un fichier, lu en partage (il peut être en cours d'écriture). Un fichier de plus
        // de 20 Mo est coupé : ses 2 premiers Mo, une ligne qui le dit, ses 8 derniers Mo.
        static void Fichier(ZipArchive zip, ResultatRapport r, string nom, string chemin)
        {
            try
            {
                if (!File.Exists(chemin)) return;
                using (var f = new FileStream(chemin, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
                {
                    long taille = f.Length;
                    bool estVidage = nom.StartsWith("plantage/", StringComparison.Ordinal);
                    ZipArchiveEntry e = zip.CreateEntry(nom, CompressionLevel.Optimal);
                    try { e.LastWriteTime = File.GetLastWriteTime(chemin); } catch { }
                    using (Stream s = e.Open())
                    {
                        if (taille <= Gros || estVidage) Copier(f, s, taille);
                        else
                        {
                            Copier(f, s, Debut);
                            byte[] coupe = Encoding.UTF8.GetBytes("\r\n\r\n[... HNH Launcher : fichier de " + Hnh.Texte.Taille(taille) + " coupé ici ; " + Hnh.Texte.Taille(taille - Debut - Fin) + " retirés ; suivent les 8 derniers Mo ...]\r\n\r\n");
                            s.Write(coupe, 0, coupe.Length);
                            f.Seek(taille - Fin, SeekOrigin.Begin);
                            Copier(f, s, Fin);
                            r.Notes.Add(nom + " faisait " + Hnh.Texte.Taille(taille) + " : seuls ses 2 premiers Mo et ses 8 derniers Mo sont dans le rapport.");
                        }
                    }
                    r.Contenu.Add(nom + " (" + Hnh.Texte.Taille(taille) + (taille > Gros && !estVidage ? ", coupé" : "") + ")");
                }
            }
            catch (Exception e)
            {
                r.Notes.Add(nom + " n'a pas pu être lu : " + e.Message);
            }
        }

        static void Copier(Stream de, Stream vers, long combien)
        {
            byte[] t = new byte[1 << 16];
            long reste = combien;
            while (reste > 0)
            {
                int n = de.Read(t, 0, (int)Math.Min(t.Length, reste));
                if (n <= 0) break;
                vers.Write(t, 0, n);
                reste -= n;
            }
        }
    }
}
