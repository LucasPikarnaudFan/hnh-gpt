// HNH Launcher : l'appel de lanceur-app.ps1 (le pont vers lanceur.ps1), sans fenêtre.
// Le pont écrit des lignes « @@type valeur-JSON » ; tout le reste de sa sortie est du bruit, noté au journal.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Text;
using System.Threading;

namespace Hnh
{
    // Ce que répond « -Operation etat ».
    sealed class EtatPont
    {
        public bool Valide;
        public string Erreur = "";
        public JsonObjet Brut;
        public string Version = "", Pilote = "", Carte = "", Profil = "", TexteReglages = "", Prereglage = "", Commande = "";
        public string PreparationDate = "", PreparationPilote = "", PreparationPerimee = "";
        public bool OutilPresent, OutilMaison, JeuPresent, EnCours, PreparationFaite, PrereglageConnu;
        public bool PleinEcran = true, CompteurFps = true, DiagCarte;
        public double RamLibreGo;
        public int RamMinGo = 24;
        // (Pont 3, page « Réglages du jeu ».) Les choix tels que le lanceur les prendra (menu F1
        // du jeu compris), et ce que l'outil en fera vraiment.
        public int VersionPont;
        public string Image = "1440", Dlss = "auto", Modele = "default", Reflex = "off", Controles = "souris", Sensibilite = "";
        public int FrameGen, Fps = 1000, Hertz;
        public bool TraceurMemoire, SansDlss;
        public double DernieresIps;
        public string DlssEffectif = "", ImageEffective = "", Touches = "";
    }

    sealed class ResultatPont
    {
        public bool Lance;
        public bool Fini;            // la ligne « @@fin » a été reçue
        public int Code = -1;        // 0 : fait
        public int CodeOutil;        // le code de sortie de victory.exe (préparation, jeu)
        public string Erreur;
        public bool Arrete;
        public string Commande = "";
        public string Essai = "";
        public JsonObjet Resume;
        public readonly List<string> Textes = new List<string>();
        public readonly List<string> Bruit = new List<string>();
        public double Secondes;
        public bool Reussi { get { return Fini && Code == 0 && Erreur == null; } }
    }

    static class Pont
    {
        public const string NomScript = "lanceur-app.ps1";

        public static string PowerShell
        {
            get { return Path.Combine(Environment.SystemDirectory, "WindowsPowerShell", "v1.0", "powershell.exe"); }
        }

        // Le script à lancer : celui de outil\ s'il est au moins aussi récent que celui que porte
        // le launcher ; sinon celui du launcher, posé dans son propre dossier de données (rien
        // n'est écrit dans outil\).
        public static string Script(string racine)
        {
            byte[] porte = Installation.Ressource(NomScript);
            int versionPortee = porte == null ? 0 : Installation.VersionPont(Encoding.ASCII.GetString(porte));
            string installe = Path.Combine(racine, "outil", NomScript);
            try
            {
                if (File.Exists(installe) && Installation.VersionPont(File.ReadAllText(installe)) >= versionPortee) return installe;
            }
            catch { }
            if (porte == null) return File.Exists(installe) ? installe : null;
            string dossier = Path.Combine(Chemins.DonneesAppli, "pont");
            string extrait = Path.Combine(dossier, NomScript);
            try
            {
                Directory.CreateDirectory(dossier);
                bool pareil = File.Exists(extrait) && new FileInfo(extrait).Length == porte.Length && Hachage.Fichier(extrait, null, CancellationToken.None) == Hachage.Octets(porte);
                if (!pareil) File.WriteAllBytes(extrait, porte);
                return extrait;
            }
            catch (Exception e) { Journal.Erreur("Le pont n'a pas pu être posé dans " + dossier, e); return null; }
        }

        static string Guillemets(string s) { return "\"" + s.TrimEnd('\\') + "\""; }

        // Lance une opération du pont et attend sa fin. « surMessage » reçoit chaque ligne
        // « @@type valeur » au fil de l'eau (type, valeur lue du JSON), sur un fil de travail.
        // « cles » (pont 3, opération « appliquer ») : les clés de lanceur-reglages.json que
        // l'application vient d'écrire et que le lanceur doit prendre telles quelles.
        public static ResultatPont Executer(string racine, string operation, Action<string, object> surMessage = null, CancellationToken arret = default(CancellationToken), string journalJeu = null, int delaiMs = 0, string cles = null)
        {
            var r = new ResultatPont();
            var sw = Stopwatch.StartNew();
            string script = Script(racine);
            if (script == null) { r.Erreur = "le pont (lanceur-app.ps1) est introuvable"; return r; }
            if (!File.Exists(Path.Combine(racine, "outil", "lanceur.ps1"))) { r.Erreur = "outil\\lanceur.ps1 est introuvable dans " + racine; return r; }
            if (!File.Exists(PowerShell)) { r.Erreur = "PowerShell est introuvable (" + PowerShell + ")"; return r; }
            string fichierArret = null;
            bool longue = operation == "preparation" || operation == "jouer";
            var a = new StringBuilder("-NoProfile -NonInteractive -ExecutionPolicy Bypass -File ");
            a.Append(Guillemets(script)).Append(" -Operation ").Append(operation).Append(" -DossierOutil ").Append(Guillemets(Path.Combine(racine, "outil")));
            if (!string.IsNullOrEmpty(journalJeu)) a.Append(" -JournalJeu ").Append(Guillemets(journalJeu));
            if (!string.IsNullOrEmpty(cles)) a.Append(" -Cles ").Append(Guillemets(cles));
            if (longue)
            {
                string d = Path.Combine(Chemins.DonneesAppli, "pont");
                Directory.CreateDirectory(d);
                fichierArret = Path.Combine(d, "arret-" + Process.GetCurrentProcess().Id + "-" + DateTime.Now.Ticks + ".txt");
                a.Append(" -FichierArret ").Append(Guillemets(fichierArret));
            }
            var psi = new ProcessStartInfo(PowerShell, a.ToString());
            psi.UseShellExecute = false;
            psi.CreateNoWindow = true;
            psi.WindowStyle = ProcessWindowStyle.Hidden;
            psi.RedirectStandardOutput = true;
            psi.RedirectStandardError = true;
            psi.RedirectStandardInput = true;
            psi.StandardOutputEncoding = Encoding.UTF8;
            psi.StandardErrorEncoding = Encoding.UTF8;
            psi.WorkingDirectory = racine;
            Journal.Info("Pont : " + operation + " (" + script + ")");
            try
            {
                using (var p = new Process())
                {
                    p.StartInfo = psi;
                    var verrou = new object();
                    p.OutputDataReceived += (s, e) =>
                    {
                        if (e.Data == null) return;
                        lock (verrou) Recevoir(r, e.Data, surMessage);
                    };
                    p.ErrorDataReceived += (s, e) => { if (!string.IsNullOrWhiteSpace(e.Data)) lock (verrou) { if (r.Bruit.Count < 200) r.Bruit.Add(e.Data); } };
                    p.Start();
                    r.Lance = true;
                    try { p.StandardInput.Close(); } catch { }
                    p.BeginOutputReadLine();
                    p.BeginErrorReadLine();
                    long arretDemande = -1;
                    while (!p.WaitForExit(200))
                    {
                        if (arret.IsCancellationRequested && arretDemande < 0)
                        {
                            arretDemande = sw.ElapsedMilliseconds;
                            r.Arrete = true;
                            if (fichierArret != null) { try { File.WriteAllText(fichierArret, "arret"); } catch { } }
                            else { try { p.Kill(); } catch { } }
                        }
                        // (Le pont ferme lui-même l'outil quand il voit le fichier ; s'il ne finit pas, il est arrêté.)
                        if (arretDemande >= 0 && sw.ElapsedMilliseconds - arretDemande > 30000) { try { p.Kill(); } catch { } }
                        if (delaiMs > 0 && sw.ElapsedMilliseconds > delaiMs)
                        {
                            try { p.Kill(); } catch { }
                            r.Erreur = "le pont n'a pas répondu en " + (delaiMs / 1000) + " secondes";
                        }
                    }
                    p.WaitForExit();
                    if (!r.Fini && r.Erreur == null && !r.Arrete) r.Erreur = "le pont s'est arrêté sans finir (code " + p.ExitCode + ")" + (r.Bruit.Count > 0 ? " : " + r.Bruit[r.Bruit.Count - 1] : "");
                }
            }
            catch (Exception e) { r.Erreur = "PowerShell n'a pas pu être lancé : " + e.Message; }
            finally
            {
                if (fichierArret != null) { try { File.Delete(fichierArret); } catch { } }
            }
            r.Secondes = sw.Elapsed.TotalSeconds;
            foreach (string b in r.Bruit) Journal.Info("Pont (hors protocole) : " + b);
            Journal.Info("Pont : " + operation + " -> " + (r.Erreur != null ? "erreur : " + r.Erreur : "code " + r.Code + (longue ? ", code de l'outil " + r.CodeOutil : "")) + (r.Arrete ? " (arrêt demandé)" : "") + " en " + r.Secondes.ToString("0.0", Texte.Fr) + " s");
            return r;
        }

        static void Recevoir(ResultatPont r, string ligne, Action<string, object> surMessage)
        {
            if (!ligne.StartsWith("@@", StringComparison.Ordinal))
            {
                if (ligne.Trim().Length > 0 && r.Bruit.Count < 200) r.Bruit.Add(ligne);
                return;
            }
            int espace = ligne.IndexOf(' ');
            string type = espace < 0 ? ligne.Substring(2) : ligne.Substring(2, espace - 2);
            object valeur = null;
            if (espace > 0 && !Json.Essayer(ligne.Substring(espace + 1), out valeur)) valeur = ligne.Substring(espace + 1);
            switch (type)
            {
                case "fin": r.Fini = true; r.Code = valeur is long ? (int)(long)valeur : 1; break;
                case "code": r.CodeOutil = valeur is long ? (int)(long)valeur : 0; break;
                case "erreur": r.Erreur = Convert.ToString(valeur); break;
                case "texte": r.Textes.Add(Texte.Accents(Convert.ToString(valeur))); break;
                case "outil": r.Textes.Add(Convert.ToString(valeur)); break;     // une ligne de l'outil lui-même : telle quelle
                case "commande": r.Commande = Convert.ToString(valeur); break;
                case "essai": r.Essai = Texte.Accents(Convert.ToString(valeur)); break;
                case "resume": r.Resume = valeur as JsonObjet; break;
            }
            if (surMessage != null) { try { surMessage(type, valeur); } catch (Exception e) { Journal.Erreur("Message du pont non traité (" + type + ")", e); } }
        }

        public static EtatPont Etat(string racine)
        {
            var e = new EtatPont();
            JsonObjet o = null;
            ResultatPont r = Executer(racine, "etat", (type, v) => { if (type == "etat") o = v as JsonObjet; }, default(CancellationToken), null, 90000);
            if (o == null) { e.Erreur = r.Erreur ?? "le pont n'a pas donné d'état"; return e; }
            e.Valide = true;
            e.Brut = o;
            e.Version = Json.Txt(o, "Version", "");
            e.Pilote = Json.Txt(o, "Pilote", "");
            e.Carte = Json.Txt(o, "Carte", "");
            e.Profil = Json.Txt(o, "Profil", "");
            e.TexteReglages = Texte.Accents(Json.Txt(o, "TexteReglages", ""));
            e.Prereglage = Json.Txt(o, "Prereglage", "");
            e.Commande = Json.Txt(o, "Commande", "");
            e.PreparationDate = Json.Txt(o, "PreparationDate", "");
            e.PreparationPilote = Json.Txt(o, "PreparationPilote", "");
            e.PreparationPerimee = Texte.Accents(Json.Txt(o, "PreparationPerimee", ""));
            e.OutilPresent = Json.Bool(o, "OutilPresent") ?? false;
            e.OutilMaison = Json.Bool(o, "OutilMaison") ?? false;
            e.JeuPresent = Json.Bool(o, "JeuPresent") ?? false;
            e.EnCours = Json.Bool(o, "EnCours") ?? false;
            e.PreparationFaite = Json.Bool(o, "PreparationFaite") ?? false;
            e.PrereglageConnu = Json.Bool(o, "PrereglageConnu") ?? false;
            e.RamLibreGo = Json.Reel(o, "RamLibreGo") ?? 0;
            e.RamMinGo = (int)(Json.Entier(o, "RamMinGo") ?? 24);
            JsonObjet reglages = Json.Obj(o, "Reglages");
            e.PleinEcran = Json.Bool(reglages, "PleinEcran") ?? true;
            e.CompteurFps = Json.Bool(reglages, "CompteurFps") ?? true;
            e.DiagCarte = Json.Bool(reglages, "DiagCarte") ?? false;
            e.VersionPont = (int)(Json.Entier(o, "Pont") ?? 0);
            e.Image = Json.Txt(reglages, "Image", "1440");
            e.Dlss = Json.Txt(reglages, "Dlss", "auto");
            e.Modele = Json.Txt(reglages, "Modele", "default");
            e.Reflex = Json.Txt(reglages, "Reflex", "off");
            e.Controles = Json.Txt(reglages, "Controles", "souris");
            e.Sensibilite = Json.Txt(reglages, "Sensibilite", "");
            e.FrameGen = (int)(Json.Entier(reglages, "FrameGen") ?? 0);
            e.Fps = (int)(Json.Entier(reglages, "Fps") ?? 1000);
            e.TraceurMemoire = Json.Bool(reglages, "TraceurMemoire") ?? false;
            e.DernieresIps = Json.Reel(reglages, "DernieresIps") ?? 0;
            e.SansDlss = Json.Bool(o, "SansDlss") ?? false;
            e.DlssEffectif = Json.Txt(o, "DlssEffectif", "");
            e.ImageEffective = Json.Txt(o, "ImageEffective", "");
            e.Touches = Json.Txt(o, "Touches", "");
            e.Hertz = (int)(Json.Entier(o, "Hertz") ?? 0);
            return e;
        }
    }
}
