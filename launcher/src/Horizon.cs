// HNH Launcher : établir l'état (installation, source, matériel, lanceur, dernier plantage).
// Rien ici ne touche à la fenêtre : la fenêtre, les aperçus et le mode sans fenêtre s'en servent.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows;

namespace Hnh
{
    static class Horizon
    {
        // D'où tourne le launcher, quelle installation, quelle source, quel journal.
        public static void Contexte(Etat e, Arguments a)
        {
            e.Reglages = ReglagesAppli.Charger();
            e.DepuisLaSource = false;
            e.Racine = Gpt.ProfileRoot;
            e.InstallationPresente = Installation.EstUneInstallation(e.Racine);
            e.DossierSource = "";
            e.DossierSourceAPreparer = "";
            ChoisirJournal(e);
            bool change = false;
            if (e.InstallationPresente && !Chemins.Memes(e.Reglages.Installation, e.Racine)) { e.Reglages.Installation = e.Racine; change = true; }
            if (e.DossierSource.Length > 0 && !Sources.Memes(e.Reglages.Source, e.DossierSource)) { e.Reglages.Source = e.DossierSource; change = true; }
            if (change) e.Reglages.Enregistrer();
            LireVodka(e);
            Journal.Info(Appli.Nom + " " + Appli.VersionTexte + " (" + Chemins.Exe + ") ; installation : " + (e.Racine.Length > 0 ? e.Racine + (e.InstallationPresente ? "" : " (absente)") : "aucune")
                + " ; source : " + (e.DossierSource.Length > 0 ? e.DossierSource : "aucune") + (e.DepuisLaSource ? " (le launcher tourne depuis la source)" : "")
                + " ; base du jeu : " + (e.Vodka.ModeVodka ? e.Vodka.Actif.Nom + " (" + e.Vodka.Actif.Dossier + ")" : e.Vodka.Base == Vodka.Secours ? "secours (outil\\victory.exe)" : "aucune"));
        }

        // Les paquets VODKA de l'installation et la base choisie (des fichiers regardés, rien de lancé).
        public static void LireVodka(Etat e)
        {
            // (1.6.2, correctif) Avant d'afficher un paquet : game-dir.txt qui manque est écrit si le jeu est là.
            Vodka.ReparerDossiersJeu(e.Racine);
            e.Vodka = Vodka.Lire(e.Racine, e.Reglages.BaseJeu);
            // (1.7.1) La config de ce PC, d'après le diagnostic (la carte par DXGI, la RAM) ; « Revenir aux réglages d'origine »
            // coupe ses préréglages.
            if (e.Diag != null) e.Vodka.Config = ConfigPc.De(e.Diag);
            e.Vodka.PrereglagesCoupes = e.Reglages != null && !e.Reglages.ConfigAuto;
        }

        // Le journal va dans journal\launcher de l'installation ; sans installation (ou pendant
        // un essai), dans le dossier de données du launcher.
        public static void ChoisirJournal(Etat e)
        {
            string d = !Chemins.DonneesDetournees && e.InstallationPresente ? Path.Combine(e.Racine, "journal", "launcher") : Path.Combine(Chemins.DonneesAppli, "journal");
            Journal.Initialiser(d);
        }

        // La source répond-elle, que contient-elle, et qu'y a-t-il à mettre à jour ?
        public static void LireSource(Etat e, Controle mode, Suivi suivi, CancellationToken arret)
        {
            e.M = null;
            e.Comp = null;
            e.ManifesteErreur = "";
            e.SourceRaison = "";
            e.SourceJoignable = false;
            // (1.5.3, décision I : une source sur un autre PC, gardée d'avant, n'est plus lue ; les réglages ne changent pas.)
            if (!EntrePc.Permis && EntrePc.DUnAutrePc(e.DossierSource))
            {
                Journal.Info("Source « " + e.DossierSource + " » : sur un autre PC ; plus lue depuis la 1.5.3 (ce launcher ne prend plus rien sur un autre PC).");
                e.DossierSource = "";
            }
            e.Source = Sources.Ouvrir(e.DossierSource, e.Reglages);
            if (e.Source == null) { e.Maj = null; return; }
            var reseau = e.Source as SourceReseau;
            if (reseau != null) reseau.Suivi = suivi;
            string raison;
            e.SourceJoignable = e.Source.EstJoignable(out raison);
            e.SourceRaison = raison ?? "";
            // (Le jeu tourne sur le PC qui partage : il ne donne aucun fichier, mais sa dernière
            // liste dit déjà ce qui sera à mettre à jour.)
            if (e.SourceJoignable || (reseau != null && reseau.RepondMaisOccupe))
            {
                try
                {
                    string texte = e.Source.LireManifeste();
                    var dossier = e.Source as SourceDossier;
                    if (texte != null) e.M = Manifeste.Lire(texte);
                    else if (dossier != null && File.Exists(dossier.CheminManifeste + ".precedent")) e.ManifesteErreur = "sa préparation n'est pas terminée (relance « Préparer une source » sur le PC d'origine)";
                }
                catch (Exception x) { e.ManifesteErreur = x.Message; Journal.Erreur("Manifeste de la source illisible", x); }
            }
            if (e.M != null && e.Racine.Length > 0)
            {
                e.Cache = CacheEmpreintes.Charger(e.Racine);
                e.Comp = Installation.Comparer(e.M, e.Racine, mode, e.Cache, suivi, arret);
                Journal.Info("Comparaison avec la source : " + e.Comp.Phrase() + (e.Comp.NonListes.Count > 0 ? " " + e.Comp.NonListes.Count + " fichier(s) non listé(s), laissés." : ""));
            }
            e.Maj = e.M != null ? MajLanceur.Chercher(e.M, e.Source, e.Reglages) : null;
            e.Reglages.DernierControleSource = DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss");
        }

        public static void FaireDiagnostic(Etat e, string exeMateriel = null)
        {
            e.Diag = Diagnostiquer.Faire(e.Racine, exeMateriel, e.Reglages);
        }

        public static void LirePont(Etat e)
        {
            e.Pont = null;
            if (!e.InstallationPresente || !File.Exists(Path.Combine(e.Racine, "outil", "lanceur.ps1"))) return;
            e.Pont = Pont.Etat(e.Racine);
            if (e.Pont.Valide) { e.PleinEcran = e.Pont.PleinEcran; e.CompteurFps = e.Pont.CompteurFps; e.DiagCarte = e.Pont.DiagCarte; }
            else
            {
                JsonObjet j = ReglagesLanceur.Lire(e.Racine);
                e.PleinEcran = Json.Bool(j, "PleinEcran") ?? true;
                e.CompteurFps = Json.Bool(j, "CompteurFps") ?? true;
                e.DiagCarte = Json.Bool(j, "DiagCarte") ?? false;
            }
        }

        // Le préréglage montré : celui du fichier du lanceur, sinon celui que la personne avait
        // choisi, sinon celui que le matériel conseille (qui n'est alors qu'une proposition).
        public static void ChoisirPrereglage(Etat e)
        {
            string[] connus = ReglagesLanceur.Prereglages;
            string duFichier = e.Pont != null && e.Pont.Valide ? e.Pont.Prereglage : (Json.Txt(ReglagesLanceur.Lire(e.Racine), "Prereglage", "") ?? "");
            bool choisi = false;
            string note = "";
            if (e.Racine.Length > 0) note = e.Reglages.PrereglageNote(e.Racine, out choisi) ?? "";
            if (Array.IndexOf(connus, duFichier) >= 0) { e.Prereglage = duFichier; e.PrereglageChoisi = true; }
            else if (Array.IndexOf(connus, note) >= 0 && choisi) { e.Prereglage = note; e.PrereglageChoisi = true; }
            else { e.Prereglage = e.Diag != null && e.Diag.Prereglage.Length > 0 ? e.Diag.Prereglage : "series-s"; e.PrereglageChoisi = false; }
        }

        public static void LirePlantage(Etat e, bool avecPont, CancellationToken arret)
        {
            e.Plantage = Plantages.Analyser(e.Racine);
            if (avecPont && e.InstallationPresente && e.Plantage.JournalJeu.Length > 0 && File.Exists(Path.Combine(e.Racine, "outil", "lanceur.ps1")))
            {
                ResultatPont r = Pont.Executer(e.Racine, "resume", null, arret, e.Plantage.JournalJeu, 180000);
                e.Plantage.TexteLanceur.AddRange(r.Textes);
            }
        }

        public static void ChercherProblemes(Etat e)
        {
            e.Problemes = Problemes.Trouver(new ContexteProblemes { Racine = e.Racine, D = e.Diag, P = e.Plantage, C = e.Verification, SourceConnue = e.M != null });
            foreach (ProblemeConnu p in e.Problemes) Journal.Info("Problème connu reconnu : " + p.Titre + " | " + p.Texte);
        }

        // Le tour d'horizon complet ; « apres » est appelé après chaque partie (pour redessiner).
        public static void ToutLire(Etat e, Suivi suivi, CancellationToken arret, Action apres, string exeMateriel = null)
        {
            Action<string, Action> partie = (nom, travail) =>
            {
                if (arret.IsCancellationRequested) return;
                if (suivi != null) suivi.Etape = nom;
                try { travail(); }
                catch (OperationCanceledException) { throw; }
                catch (Exception x) { Journal.Erreur(nom, x); }
                if (apres != null) apres();
            };
            partie("Lecture de la source et comparaison des fichiers", () => LireSource(e, Controle.Immediat, null, arret));
            partie("Diagnostic de ce PC", () => FaireDiagnostic(e, exeMateriel));
            partie("Lecture de l'état du lanceur", () => { LirePont(e); ChoisirPrereglage(e); LireVodka(e); });
            partie("Lecture du journal de la dernière partie", () => LirePlantage(e, true, arret));
            partie("Recherche des problèmes connus", () => ChercherProblemes(e));
            e.Charge = true;
            e.Reglages.Enregistrer();
        }

        // Copie ce qui manque ou diffère, note les empreintes des fichiers posés, met le launcher
        // dans le dossier d'installation, puis refait la comparaison.
        public static BilanCopie Installer(Etat e, Comparaison c, Suivi suivi, CancellationToken arret)
        {
            BilanCopie b = Installation.Appliquer(c, e.Source, suivi, arret);
            if (e.Cache == null) e.Cache = CacheEmpreintes.Charger(e.Racine);
            foreach (Ligne l in b.Faites)
            {
                try { var i = new FileInfo(l.Local); e.Cache.Noter(l.F.Cle, i.Length, i.LastWriteTimeUtc, l.F.Sha256); l.Etat = EtatFichier.AJour; l.Detail = ""; } catch { }
            }
            e.Cache.Enregistrer();
            if (!b.Annule) { try { PoserLauncher(e, arret); } catch (Exception x) { Journal.Erreur("Le launcher n'a pas pu être copié dans l'installation", x); b.Erreurs.Add(Appli.NomExe + " : " + x.Message); } }
            e.InstallationPresente = Installation.EstUneInstallation(e.Racine);
            e.Comp = Installation.Comparer(e.M, e.Racine, Controle.Immediat, e.Cache, null, CancellationToken.None);
            return b;
        }

        // Le launcher de la source est copié à la racine de l'installation s'il n'y est pas, ou
        // s'il y est en version plus ancienne (et que ce n'est pas lui qui tourne).
        static void PoserLauncher(Etat e, CancellationToken arret)
        {
            if (e.M == null || !e.M.AUnLauncher || e.Source == null) return;
            string dest = Path.Combine(e.Racine, Appli.NomExe);
            if (Chemins.Memes(dest, Chemins.Exe)) return;
            if (File.Exists(dest))
            {
                string la = Installation.VersionExe(dest);
                if (la.Length > 0 && Appli.Comparer(e.M.LauncherVersion, la) <= 0) return;
                File.Copy(dest, dest + ".ancien", true);
            }
            ResultatCopie r = Copie.Copier(pos => e.Source.Ouvrir(e.M.LauncherFichier, pos), dest, e.M.LauncherTaille, e.M.LauncherSha256, DateTime.MinValue, null, arret);
            if (!r.Reussi && !r.Annule) throw new IOException(r.Erreur);
            if (r.Reussi) Journal.Info("Launcher " + e.M.LauncherVersion + " posé dans l'installation : " + dest);
        }

        // Écrit dans outil\lanceur-reglages.json celles de ces clés dont la valeur change.
        public static bool EcrireReglages(Etat e, params KeyValuePair<string, object>[] valeurs)
        {
            JsonObjet j = ReglagesLanceur.Lire(e.Racine);
            var aEcrire = new List<KeyValuePair<string, object>>();
            foreach (var kv in valeurs)
            {
                object la = j == null ? null : j[kv.Key];
                if (la != null && la.Equals(kv.Value)) continue;
                aEcrire.Add(kv);
            }
            if (aEcrire.Count == 0) return false;
            ReglagesLanceur.Ecrire(e.Racine, aEcrire);
            return true;
        }
    }

    // La boîte « choisir un dossier » de Windows (celle de l'Explorateur, qui sait aussi ouvrir
    // un dossier réseau et demander elle-même un mot de passe).
    static class ChoixDossier
    {
        [ComImport, Guid("DC1C5A9C-E88A-4dde-A5A1-60F82A20AEF7")]
        class FileOpenDialog { }

        [ComImport, Guid("42f85136-db7e-439c-85f1-e4075d135fc8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        interface IFileDialog
        {
            [PreserveSig] int Show(IntPtr parent);
            void SetFileTypes(uint cFileTypes, IntPtr rgFilterSpec);
            void SetFileTypeIndex(uint iFileType);
            void GetFileTypeIndex(out uint piFileType);
            void Advise(IntPtr pfde, out uint pdwCookie);
            void Unadvise(uint dwCookie);
            void SetOptions(uint fos);
            void GetOptions(out uint pfos);
            void SetDefaultFolder(IShellItem psi);
            void SetFolder(IShellItem psi);
            void GetFolder(out IShellItem ppsi);
            void GetCurrentSelection(out IShellItem ppsi);
            void SetFileName([MarshalAs(UnmanagedType.LPWStr)] string pszName);
            void GetFileName([MarshalAs(UnmanagedType.LPWStr)] out string pszName);
            void SetTitle([MarshalAs(UnmanagedType.LPWStr)] string pszTitle);
            void SetOkButtonLabel([MarshalAs(UnmanagedType.LPWStr)] string pszText);
            void SetFileNameLabel([MarshalAs(UnmanagedType.LPWStr)] string pszLabel);
            void GetResult(out IShellItem ppsi);
            void AddPlace(IShellItem psi, int fdap);
            void SetDefaultExtension([MarshalAs(UnmanagedType.LPWStr)] string pszDefaultExtension);
            void Close(int hr);
            void SetClientGuid(ref Guid guid);
            void ClearClientData();
            void SetFilter(IntPtr pFilter);
        }

        [ComImport, Guid("43826D1E-E718-42EE-BC55-A1E261C37BFE"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
        interface IShellItem
        {
            void BindToHandler(IntPtr pbc, ref Guid bhid, ref Guid riid, out IntPtr ppv);
            void GetParent(out IShellItem ppsi);
            void GetDisplayName(uint sigdnName, [MarshalAs(UnmanagedType.LPWStr)] out string ppszName);
            void GetAttributes(uint sfgaoMask, out uint psfgaoAttribs);
            void Compare(IShellItem psi, uint hint, out int piOrder);
        }

        [DllImport("shell32.dll", CharSet = CharSet.Unicode, PreserveSig = false)]
        static extern void SHCreateItemFromParsingName(string pszPath, IntPtr pbc, ref Guid riid, [MarshalAs(UnmanagedType.Interface)] out IShellItem ppv);

        // Rend le dossier choisi, ou null si la personne a fermé la boîte. Ne s'appelle que sur un clic.
        public static string Demander(Window fenetre, string titre, string depart)
        {
            if (fenetre == null) return null;
            try
            {
                var d = (IFileDialog)new FileOpenDialog();
                uint options;
                d.GetOptions(out options);
                d.SetOptions(options | 0x20 /* dossiers */ | 0x40 /* vrais dossiers */ | 0x8 /* sans changer le dossier courant */);
                d.SetTitle(titre);
                d.SetOkButtonLabel("Choisir ce dossier");
                try
                {
                    string ou = depart;
                    while (!string.IsNullOrEmpty(ou) && !Directory.Exists(ou)) ou = Path.GetDirectoryName(ou);
                    if (!string.IsNullOrEmpty(ou))
                    {
                        Guid iid = typeof(IShellItem).GUID;
                        IShellItem item;
                        SHCreateItemFromParsingName(ou, IntPtr.Zero, ref iid, out item);
                        d.SetFolder(item);
                    }
                }
                catch { }
                IntPtr parent = new System.Windows.Interop.WindowInteropHelper(fenetre).Handle;
                if (d.Show(parent) != 0) return null;
                IShellItem resultat;
                d.GetResult(out resultat);
                string chemin;
                resultat.GetDisplayName(0x80058000, out chemin);
                Journal.Info("Dossier choisi (« " + titre + " ») : " + chemin);
                return chemin;
            }
            catch (Exception e)
            {
                Journal.Erreur("La boîte de choix de dossier n'a pas pu s'ouvrir (le chemin peut être tapé à la main)", e);
                return null;
            }
        }
    }
}
