// HNH Launcher 1.7.1 : une copie du launcher restée ailleurs (sur le Bureau, dans Téléchargements) ne montre plus un
// vieux launcher. Au démarrage avec fenêtre, si le launcher de l'installation (<installation>\HNH Launcher.exe) est plus
// récent que la copie qui démarre, elle le lance à sa place, avec les mêmes demandes (--jouer du raccourci « GTA 6 »,
// --installation...), puis se ferme. Aucun fichier n'est touché : ni la copie, ni le Bureau, ni l'installation.
// Jamais pour le launcher de l'installation lui-même, ni après une mise à jour (--maj-ok, --maj-echec), ni pendant un
// essai (données détournées), ni deux fois de suite (la variable HNH_LAUNCHER_DEPUIS_UNE_COPIE, posée pour le launcher
// lancé, dit d'où il vient).
using System;
using System.Diagnostics;
using System.IO;

namespace Hnh
{
    static class CopieLauncher
    {
        public const string Variable = "HNH_LAUNCHER_DEPUIS_UNE_COPIE";

        // Le launcher à lancer à la place de celui-ci (« exe », version « moi »), ou null. « versionDe » lit la version
        // d'un exemplaire sans le charger (Installation.VersionExe ; un essai en donne une autre, sans programme factice).
        public static string PlusRecent(string exe, string moi, string installation, Func<string, string> versionDe)
        {
            if (string.IsNullOrEmpty(exe) || string.IsNullOrEmpty(installation) || versionDe == null) return null;
            string cible;
            try { cible = Path.Combine(Chemins.Propre(installation), Appli.NomExe); }
            catch (Exception e) when (e is ArgumentException || e is NotSupportedException || e is PathTooLongException) { return null; }
            if (Chemins.Memes(cible, exe)) return null;
            // (Un launcher rangé dans une installation est celui de cette installation : il ne cherche pas ailleurs.)
            if (Installation.EstUneInstallation(Path.GetDirectoryName(exe))) return null;
            if (!File.Exists(cible)) return null;
            string v = versionDe(cible) ?? "";
            if (v.Length == 0 || Appli.Comparer(v, moi) <= 0) return null;
            return cible;
        }

        // Au démarrage avec fenêtre : true si le launcher de l'installation a été lancé à la place de celui-ci (qui se
        // ferme alors). Rien ne bloque : en cas de doute, celui-ci continue.
        public static bool Rediriger(Arguments a, string arguments)
        {
            try
            {
                if (a.A("maj-ok") || a.A("maj-echec") || a.A("donnees") || Chemins.DonneesDetournees) return false;
                if (!string.IsNullOrEmpty(Environment.GetEnvironmentVariable(Variable))) return false;
                string installation = a.Valeur("installation");
                if (installation.Length == 0) installation = ReglagesAppli.Charger().Installation ?? "";
                string cible = PlusRecent(Chemins.Exe, Appli.VersionTexte, installation, Installation.VersionExe);
                if (cible == null) return false;
                var psi = new ProcessStartInfo(cible, arguments ?? "") { UseShellExecute = false, WorkingDirectory = Path.GetDirectoryName(cible) };
                psi.EnvironmentVariables[Variable] = Chemins.Exe;
                Process.Start(psi);
                return true;
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException || e is System.ComponentModel.Win32Exception || e is InvalidOperationException || e is ArgumentException)
            {
                return false;
            }
        }
    }
}
