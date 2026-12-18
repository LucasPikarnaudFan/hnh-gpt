// HNH Launcher : l'interrupteur de la décision I (13 déc. 2026 vers 02 h 55 : ce PC ne donne rien à un autre PC,
// tout passe par GitHub ou par Internet). Depuis la 1.5.3, le launcher ne partage plus rien et ne prend plus rien sur
// un autre PC : aucun partage (aucun port en écoute, même avec "partage_auto": true dans les réglages), aucune recherche
// des PC, aucune installation ni mise à jour depuis un autre PC (réseau de la maison, Radmin VPN, dossier réseau). Il
// reste le jeu depuis un disque, une archive ou un dossier de ce PC, et la page GitHub du projet pour une nouvelle
// version du launcher. Le code du partage reste, dormant (Partage.cs, InstallJeu.ExaminerReseau, DepotPartage) : le
// launcher ne l'appelle plus ; seuls ses essais le font tourner, en boucle locale (PermisEssai).
// Retour arrière : PermisNormal = true, puis recompiler.
using System;
using System.IO;

namespace Hnh
{
    static class EntrePc
    {
        const bool PermisNormal = false;

        // (Essais seulement : les essais du partage dormant, en boucle locale, dans leur propre processus.)
        internal static bool PermisEssai;

        public static bool Permis { get { return PermisNormal || PermisEssai; } }

        public const string Phrase = "Ce launcher ne prend plus rien sur un autre PC : le jeu s'installe depuis un disque, une archive ou un dossier de ce PC, et une nouvelle version du launcher se prend sur la page GitHub du projet (dépôt « hnh-build », page « Releases »).";

        // Une source ouverte sur un autre PC : le partage d'un autre PC, ou un dossier sur le réseau.
        public static bool DUnAutrePc(ISourceFichiers source)
        {
            if (source == null) return false;
            if (source is SourceReseau) return true;
            var d = source as SourceDossier;
            return d != null && d.SurLeReseau;
        }

        // Une adresse d'un autre PC (« hnh://… »), un dossier partagé (\\PC\…) ou un lecteur réseau.
        public static bool DUnAutrePc(string adresse)
        {
            if (string.IsNullOrWhiteSpace(adresse)) return false;
            if (AdresseReseau.Est(adresse)) return true;
            try { return new SourceDossier(adresse.Trim()).SurLeReseau; }
            catch (Exception e) when (e is ArgumentException || e is IOException || e is NotSupportedException) { return false; }
        }
    }
}
