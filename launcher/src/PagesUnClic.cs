// HNH Launcher : l'écran de l'installation en un clic (point 6.7). L'entrée principale est l'onglet
// « Téléchargement » (PagesTelechargement.cs) ; la carte « Installer le jeu » (page « Installation et
// mises à jour », et l'accueil quand rien n'est installé) garde le disque et l'archive. Puis une page qui montre
// les 9 étapes, une phrase simple par étape, la barre d'avancement en bas, « Réessayer » en cas d'échec,
// et à la fin « Prêt à jouer » avec « Jouer », « Coop » et la façon de prendre une nouvelle version (1.5.1 : le
// jeton GitHub de chaque PC n'est plus demandé, rien ne s'en sert encore ; revue A du 12 déc. 2026, M2).
// Lancé depuis le pack HNH-Setup (un dossier « paquet » à côté de l'exe), le launcher ouvre cette carte.
// 1.6.0 (plan 1.6.0, H6 ; interrupteur MajParGitHub) : une nouvelle version arrive par GitHub, cherchée à chaque
// ouverture du launcher, installée par « Mettre à jour le build » ; les sept gestes à la main restent, mot pour mot.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Threading;

namespace Hnh
{
    sealed partial class VuePrincipale
    {
        sealed class EtatUnClic
        {
            public string Choisi = "";
            public string Code, Ip;                // « Depuis le PC qui partage » : le code tapé (en mémoire seulement) et son adresse
            public string Destination;             // le dossier choisi dans « Téléchargement » (null : choisi par l'assistant)
            public bool MalgreCarte;               // « Installer quand même » sans carte NVIDIA (gardé pour « Réessayer »)
            public readonly string[] Phrases = new string[InstallUnClic.NombreEtapes + 1];
            public int Etape;                      // l'étape en cours ou la dernière commencée
            public ResultatInstallation Resultat;  // null : en cours
        }

        EtatUnClic unClic;                         // non null : la page de l'installation en un clic est montrée
        PasswordBox champJeton;

        public static bool LanceDepuisLePack { get { return InstallUnClic.PaquetAcote() != null; } }

        static bool LanceDepuisLeZip
        {
            get
            {
                return !LanceDepuisLePack && string.Equals(Path.GetFileName(Chemins.Exe), Setup.NomExe, StringComparison.OrdinalIgnoreCase)
                    && Chemins.Exe.IndexOf(@"\Temp\", StringComparison.OrdinalIgnoreCase) >= 0;
            }
        }

        // Les cartes du haut de la page « Installation et mises à jour » : « Installer le jeu » (si rien
        // n'est installé, ou si une installation est commencée), puis « Nouvelle version du launcher » (sur un
        // autre PC) ou « Version du launcher » (sur le PC principal : P4, revue 68).
        List<FrameworkElement> CartesInstallation()
        {
            var l = new List<FrameworkElement>();
            if (!E.InstallationPresente || InstallUnClic.EnCours() != null) l.Add(CarteInstallerJeu());
            l.Add(DemanderJetonGitHub ? CarteJetonGitHub() : PcDuBanc ? CarteVersionEquipe() : CarteNouvelleVersion());
            return l;
        }

        // Interrupteur (revue A du 12 déc. 2026, M2 ; règle 25) : le jeton GitHub de chaque PC n'est plus demandé,
        // ni ici ni dans « Prêt à jouer », tant qu'aucun code ne s'en sert (les mises à jour par GitHub ne sont pas
        // encore faites : revue A, M1). JetonGitHub et ses essais restent pour ce jour-là : remettre à true.
        static readonly bool DemanderJetonGitHub = false;

        // P4 (revue 68) : le PC principal, reconnu comme pour la partie mesurée par son banc
        // (references-copie\banc-larp131\jouer.ps1 dans l'installation : EtatVodka.BancJouer). C'est le PC qui
        // partage le jeu, et l'équipe y installe les nouvelles versions : la marche à la main n'y est pas montrée.
        bool PcDuBanc { get { return E.Vodka != null && E.Vodka.BancJouer.Length > 0; } }
        internal const string PhraseVersionEquipe = "Sur ce PC, c'est l'équipe qui installe les nouvelles versions du launcher : rien à faire.";

        FrameworkElement CarteVersionEquipe()
        {
            return Ui.Carte(
                Ui.Section("Version du launcher"),
                Ui.Txt(PhraseVersionEquipe),
                Ui.Champ("Version de ce launcher", Appli.VersionTexte));
        }

        // Une nouvelle version (1.5.x, décision D13) : rien ne se met encore à jour tout seul sur un PC installé
        // (revue A, M1). La carte le dit, avec la marche à suivre (FORMAT.md, « Nouvelle version à la main ») :
        // l'exe remplacé dans le dossier d'installation retrouve tout seul l'installation (le dossier « jeu » à
        // côté de lui), les réglages (%LOCALAPPDATA%\HNH-Launcher) et la sauvegarde ; les raccourcis visent
        // <dossier>\HNH Launcher.exe (InstallUnClic.Raccourcis).
        internal const string PhraseNouvelleVersion = "Pour une nouvelle version, reprends HNH Launcher.exe sur la même page GitHub. La mise à jour automatique viendra plus tard.";
        // (1.6.0 : la mise à jour par le launcher lui-même, depuis GitHub ; les sept gestes restent pour le cas où.)
        internal const string PhraseNouvelleVersionBuild = "Les nouvelles versions arrivent par GitHub : le launcher les cherche à chaque ouverture, puis « Mettre à jour le build » les installe en un clic. Seul ce qui a changé se télécharge, le launcher compris ; le jeu et les réglages de ce PC ne sont pas touchés.";
        // (1.6.0, sur un PC où le build n'est pas encore installé : un nouveau launcher se prend à la main.)
        internal const string PhraseNouvelleVersionSansBuild = "Pour un nouveau launcher, reprends HNH.Launcher.exe sur la même page GitHub. Une fois HNH build installé, les nouvelles versions arrivent par GitHub, avec « Mettre à jour le build ».";
        // (P2, revue 68 : sept gestes qu'un enfant peut suivre, les mêmes mot pour mot dans LISEZMOI.html,
        // ressources\notes-release.md et outil\gh\README-depot.md ; essai-publier.ps1 le vérifie. F2 ne
        // sélectionne que le nom, extensions cachées ou non : « HNH Launcher » puis Entrée donne
        // HNH Launcher.exe, même depuis « HNH.Launcher (1).exe ». Le launcher ouvert, son exe ne se remplace pas,
        // et un second launcher ne fait que montrer la fenêtre du premier : d'où le geste 1.)
        internal static readonly string[] EtapesNouvelleVersion =
        {
            "Ferme le launcher et le jeu.",
            "Sur la page GitHub de HNH, clique sur « Releases » (colonne de droite). Dans la version du haut, sous « Assets », clique sur le fichier qui finit par .exe (pas « Source code ») : il arrive dans Téléchargements. Si le navigateur dit qu'il n'est pas couramment téléchargé, choisis « Conserver ».",
            "Fais un clic droit sur l'icône « HNH Launcher » du bureau, puis « Ouvrir l'emplacement du fichier » : c'est le dossier du launcher.",
            "Dans ce dossier, fais un clic droit sur l'ancien « HNH Launcher », puis « Supprimer » (la petite corbeille).",
            "Ouvre Téléchargements (dans le navigateur : « Afficher dans le dossier ») et fais glisser le fichier téléchargé dans le dossier du launcher.",
            "Clique une fois sur ce fichier, appuie sur F2 (sur certains portables : Fn + F2), tape HNH Launcher, puis Entrée, même s'il s'appelle « HNH.Launcher (1) ».",
            "Lance le launcher par l'icône « HNH Launcher » du bureau. Si Windows affiche « Windows a protégé votre ordinateur » : « Informations complémentaires », puis « Exécuter quand même », seulement pour ce fichier pris sur notre page GitHub. Même jeu, même sauvegarde, mêmes réglages : rien à réinstaller."
        };

        // Les gestes, numérotés, pour une carte.
        static IEnumerable<UIElement> NotesEtapes()
        {
            for (int i = 0; i < EtapesNouvelleVersion.Length; i++) yield return Ui.Note((i + 1) + ". " + EtapesNouvelleVersion[i]);
        }

        FrameworkElement CarteNouvelleVersion()
        {
            bool installe = E.InstallationPresente && E.Racine.Length > 0;
            var contenu = new List<UIElement> { Ui.Section("Nouvelle version du launcher") };
            // (1.6.0 : la carte « HNH build », en haut de cette page, fait la mise à jour ; les gestes à la main ensuite.)
            if (MajParGitHubIci)
            {
                contenu.Add(Ui.Txt(PhraseNouvelleVersionBuild));
                contenu.Add(Ui.Txt("Sans le launcher, à la main :", 14.5, "Doux").Marge(0, 8, 0, 6));
            }
            else contenu.Add(Ui.Txt(MajParGitHub ? PhraseNouvelleVersionSansBuild : PhraseNouvelleVersion));
            contenu.AddRange(NotesEtapes());
            contenu.Add(Ui.Champ("Version de ce launcher", Appli.VersionTexte));
            if (installe) contenu.Add(Ui.Rangee(Ui.Bouton("Ouvrir le dossier d'installation", () => Ouvrir(E.Racine), null, !E.Occupe)));
            return Ui.Carte(contenu.ToArray());
        }

        // La carte « Installer le jeu » : d'abord depuis le PC qui partage (réseau de la maison), sinon
        // depuis un disque branché sur ce PC.
        FrameworkElement CarteInstallerJeu()
        {
            JournalInstallation enCours = InstallUnClic.EnCours();
            bool entrePc = EntrePc.Permis;
            // (1.5.3 : une installation commencée depuis un autre PC ne reprend plus.)
            bool reprise = enCours != null && (entrePc || !EntrePc.DUnAutrePc(enCours.Source));
            var c = Ui.Carte(
                Ui.Section("Installer le jeu"),
                Ui.Txt(entrePc ? "Le plus simple : depuis le PC qui partage, à la maison ou à distance (Radmin VPN). Tout le reste se fait tout seul, en 9 étapes."
                    : LanceDepuisLePack ? "Depuis un disque, une archive ou un dossier de ce PC : le jeu, puis HNH build, pris dans le pack HNH-Setup. Tout se fait tout seul, en 9 étapes."
                    : "Depuis un disque, une archive ou un dossier de ce PC, en 9 étapes. " + InstallUnClic.HnhBuildViendra),
                Ui.Note(entrePc ? "Le jeu ne se télécharge jamais depuis Internet : il passe seulement d'un de nos PC à l'autre, par le réseau de la maison ou par Radmin VPN, chiffré et protégé par le code affiché sur le PC qui partage. Le jeu d'origine n'est jamais modifié ni supprimé."
                    : "Le jeu ne se télécharge jamais : il vient du dossier ou de l'archive que tu choisis, qui n'est jamais modifié ni supprimé. Une nouvelle version du launcher se prend sur la page GitHub du projet (dépôt « hnh-build », page « Releases »)."),
                LanceDepuisLeZip ? Ui.Puce("Mauvais", "HNH-Setup.exe a été lancé depuis l'intérieur du .zip : ferme cette fenêtre, extrais d'abord tout (clic droit sur HNH-Setup.zip, « Extraire tout… »), puis lance HNH-Setup.exe depuis le dossier extrait.") : null,
                enCours != null ? Ui.Puce("Alerte", "Une installation est commencée dans " + enCours.Destination + " : étape " + enCours.Etape + " sur " + InstallUnClic.NombreEtapes + " (" + InstallUnClic.Titres[Math.Max(1, Math.Min(InstallUnClic.NombreEtapes, enCours.Etape))] + ")"
                    + (enCours.Message.Length > 0 ? ". " + enCours.Message : ".")) : null,
                reprise ? Ui.Rangee(Ui.Bouton("Reprendre l'installation", () => Agir(() => InstallerLeJeu(enCours.Source)), "Principal", !E.Occupe)) : null,
                enCours != null && !reprise ? Ui.Note("Elle avait commencé depuis un autre PC : elle ne reprend plus. Choisis le dossier du jeu ou son archive sur ce PC.") : null);
            var pc = (StackPanel)c.Child;

            // 1. Depuis le PC qui partage : l'onglet « Téléchargement » (plan du 12 déc., 19h40 ; plus depuis la 1.5.3).
            if (entrePc)
            {
                pc.Children.Add(Ui.Section("Depuis le PC qui partage").Marge(0, 10, 0, 6));
                pc.Children.Add(Ui.Note("Le plus simple : onglet « Téléchargement ». Tu choisis le dossier, tu tapes le code affiché sur le PC qui partage, et le launcher fait tout seul."));
                pc.Children.Add(Ui.Rangee(Ui.Bouton("Ouvrir « Téléchargement »", () => Aller(PageTelechargementNo), enCours == null ? "Principal" : null, !E.Occupe)));
            }

            // 2. Depuis un disque branché sur ce PC.
            pc.Children.Add(Ui.Section(entrePc ? "Ou depuis un disque branché sur ce PC" : "Le dossier du jeu, ou son archive").Marge(0, 12, 0, 6));
            pc.Children.Add(Ui.Note("Le dossier du jeu (celui qui contient MicrosoftGame.Config), le disque externe lui-même, ou une archive .zip, .7z ou .rar."));
            pc.Children.Add(Ui.Rangee(
                Ui.Bouton("Choisir le dossier du jeu…", () => ChoisirDossierJeu(), null, !E.Occupe),
                Ui.Bouton("Choisir une archive…", () => ChoisirArchiveJeu(), null, !E.Occupe)));
            if (LanceDepuisLePack && !E.InstallationPresente) c.BorderBrush = Ui.B("Accent");
            return c;
        }

        // Le jeton GitHub de ce PC (lecture seule, dépôt « hnh-build » ; un par PC, révocable seul) : tapé par le propriétaire du dépôt.
        // Les clics pour créer le jeton de ce PC (compte GitHub du propriétaire du dépôt ; un jeton « fine-grained » ne voit que les dépôts de son propriétaire).
        const string ClicsJeton = "Les clics, sur github.com, connecté au compte du propriétaire du dépôt : photo en haut à droite, « Settings », « Developer settings », « Personal access tokens », « Fine-grained tokens », « Generate new token ». Nom : le nom de ce PC ; « Expiration » : la plus longue proposée ; « Repository access » : « Only select repositories », puis « hnh-build » ; « Permissions » : « Contents », « Read-only ». Puis « Generate token » : copie-le et colle-le ici. Si ce PC est perdu, il supprime ce jeton-là seulement.";

        FrameworkElement CarteJetonGitHub()
        {
            champJeton = new PasswordBox { MinWidth = 380, Margin = new Thickness(0, 0, 10, 0) };
            return Ui.Carte(
                Ui.Section("Mises à jour par GitHub : le jeton de ce PC"),
                Ui.Note(JetonGitHub.Present
                    ? "Un jeton est gardé sur ce PC, chiffré pour ce compte Windows : les mises à jour viennent du dépôt « hnh-build »."
                    : "Pas encore de jeton : le jeu marche, seules les mises à jour automatiques attendent. Le propriétaire du dépôt crée sur github.com un jeton en lecture seule pour le dépôt « hnh-build », un par PC, et le colle ici. Il est gardé chiffré (DPAPI), jamais en clair. " + ClicsJeton),
                Ui.Rangee(champJeton, Ui.Bouton("Garder ce jeton", () => GarderJeton(), "Principal", !E.Occupe),
                    JetonGitHub.Present ? Ui.Bouton("Oublier le jeton", () => { JetonGitHub.Effacer(); Dire("Jeton oublié sur ce PC (pense à le révoquer sur github.com).", "Accent"); Rafraichir(); }, null, !E.Occupe) : null));
        }

        void ChoisirDossierJeu()
        {
            string d = ChoixDossier.Demander(Fenetre, "Choisir le dossier du jeu (ou le disque externe)", unClic != null ? unClic.Choisi : "");
            if (d != null) Agir(() => InstallerLeJeu(d));
        }

        void ChoisirArchiveJeu()
        {
            if (Fenetre == null) return;
            var f = new Microsoft.Win32.OpenFileDialog
            {
                Title = "Choisir l'archive du jeu",
                Filter = "Archive du jeu (*.zip, *.7z, *.rar)|*.zip;*.7z;*.rar",
                CheckFileExists = true, Multiselect = false, DereferenceLinks = true
            };
            if (f.ShowDialog(Fenetre) == true) Agir(() => InstallerLeJeu(f.FileName));
        }

        async Task InstallerLeJeu(string choisi, string code = null, string ipConnue = null, string destination = null, bool malgreCarte = false)
        {
            if (string.IsNullOrEmpty(choisi)) return;
            if (!EntrePc.Permis && EntrePc.DUnAutrePc(choisi)) { Dire("Ce dossier est sur un autre PC. " + EntrePc.Phrase, "Alerte"); return; }
            // (Le code reste en mémoire, pour « Réessayer » ; le journal le garde chiffré pour une reprise.)
            if (code == null && unClic != null && Sources.Memes(unClic.Choisi, choisi)) { code = unClic.Code; ipConnue = unClic.Ip; if (destination == null) destination = unClic.Destination; malgreCarte = malgreCarte || unClic.MalgreCarte; }
            unClic = new EtatUnClic { Choisi = choisi, Code = code, Ip = ipConnue, Destination = destination, MalgreCarte = malgreCarte };
            Montrer();
            var o = new OptionsInstallation { Choisi = choisi, Code = code, IpConnue = ipConnue, Destination = destination, MalgreCarte = malgreCarte };
            ResultatInstallation r = await Travailler("Installation du jeu", true, (s, a) => InstallUnClic.Installer(o, (n, phrase) =>
            {
                Dispatcher.BeginInvoke(new Action(() =>
                {
                    if (unClic == null) return;
                    unClic.Etape = n;
                    unClic.Phrases[n] = phrase;
                    Rafraichir();
                }));
            }, s, a));
            if (unClic == null) return;
            if (r == null) r = new ResultatInstallation { Annule = true, Message = "Installation arrêtée : elle reprendra où elle en était." };
            unClic.Resultat = r;
            if (r.Reussi)
            {
                // L'installation faite devient celle de ce launcher.
                E.Racine = r.Destination;
                bool hnh = InstallUnClic.HnhBuildLa(r.Destination);
                Dire(hnh ? "Prêt à jouer !" : "Le jeu est installé, mais pas HNH build.", hnh ? "Bon" : "Alerte");
                await TourDHorizon();
                IconeDeLaFenetre();
            }
            else Dire(r.Message + (r.Conseil.Length > 0 ? " " + r.Conseil : ""), r.Annule ? "Alerte" : "Mauvais");
            Montrer();
        }

        // Le raccourci « GTA 6 » ouvre le launcher avec --jouer : la partie se lance comme par le bouton JOUER.
        internal bool JouerAuDemarrage;

        async Task JouerParLeRaccourci()
        {
            JouerAuDemarrage = false;
            if (!E.Charge || E.Occupe) return;      // (rien à lancer : la page d'accueil dit pourquoi)
            Journal.Info("Lancement depuis le raccourci de jeu HNH GPT.");
            await Jouer();
        }

        // La fenêtre prend l'icône « HNH » faite sur ce PC à partir du jeu, si elle existe ; sinon elle garde
        // celle du programme (la nôtre, sans rien du jeu).
        internal void IconeDeLaFenetre()
        {
            string f = IconesJeu.IconeLauncher(E.Racine);
            if (f == null || Fenetre == null) return;
            try
            {
                var d = new System.Windows.Media.Imaging.IconBitmapDecoder(new MemoryStream(File.ReadAllBytes(f)), System.Windows.Media.Imaging.BitmapCreateOptions.None, System.Windows.Media.Imaging.BitmapCacheOption.OnLoad);
                Fenetre.Icon = d.Frames[0];
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException || e is NotSupportedException || e is ArgumentException || e is FileFormatException || e is InvalidOperationException)
            {
                Journal.Erreur("Icône de la fenêtre (" + f + ")", e);
            }
        }

        // (Aperçus : l'installation refusée avant tout, faute de carte NVIDIA, sur un autre PC.)
        internal void ApercuCarteRefusee()
        {
            string conseil;
            var d = new Diagnostic();
            d.Choisie = new CarteGraphique { Nom = "AMD Radeon RX 6700 XT", Fabricant = "amd", Materielle = true, MemoireDediee = 12L << 30 };
            d.Cartes.Add(d.Choisie);
            string refus = InstallUnClic.RefusCarte(d, out conseil);
            unClic = new EtatUnClic { Choisi = "E:\\GTA VI", Destination = "D:\\Jeux\\GTA 6", Etape = 1 };
            unClic.Resultat = new ResultatInstallation { Etape = 1, Message = refus, Conseil = conseil, CarteRefusee = true };
            Montrer();
        }

        // (Aperçus : « Prêt à jouer » à la fin d'une installation en un clic réussie, depuis un dossier du jeu de ce PC.)
        internal void ApercuPretAJouer()
        {
            FermerQuestion();
            Dire("", "Accent");
            CacherActivite();
            unClic = new EtatUnClic { Choisi = Path.Combine(E.Racine, "copie-du-jeu"), Destination = E.Racine, Etape = InstallUnClic.NombreEtapes };
            for (int n = 1; n <= InstallUnClic.NombreEtapes; n++) unClic.Phrases[n] = "Fait.";
            unClic.Resultat = new ResultatInstallation { Reussi = true, Etape = InstallUnClic.NombreEtapes, Destination = E.Racine };
            Montrer();
        }

        void QuitterUnClic()
        {
            unClic = null;
            Aller(0);
        }

        FrameworkElement PageUnClic()
        {
            ResultatInstallation r = unClic.Resultat;
            // (Revue de la 1.5.3, B1 : installé sans HNH build, ni « Prêt à jouer » ni JOUER.)
            bool sansHnh = r != null && r.Reussi && !InstallUnClic.HnhBuildLa(r.Destination);
            var p = Ui.Pile(Ui.Titre(r != null && r.Reussi ? (sansHnh ? "Jeu installé, sans HNH build" : "Prêt à jouer") : "Installation du jeu", Ui.Pastille("Jeu choisi : " + unClic.Choisi)));
            for (int n = 1; n <= InstallUnClic.NombreEtapes; n++)
            {
                bool faite = r != null && r.Reussi || n < unClic.Etape;
                bool courante = n == unClic.Etape && !(r != null && r.Reussi);
                bool rate = courante && r != null && !r.Reussi;
                string couleur = rate ? (r.Annule ? "Alerte" : "Mauvais") : faite ? "Bon" : courante ? "Accent" : "Bord";
                if (sansHnh && (n == 4 || n == InstallUnClic.NombreEtapes)) couleur = "Alerte";
                var carte = Ui.Carte(Ui.Puce(couleur, n + ". " + (sansHnh && n == InstallUnClic.NombreEtapes ? "Jeu installé, sans HNH build" : InstallUnClic.Titres[n]), 16));
                var pc = (StackPanel)carte.Child;
                carte.Opacity = faite || courante ? 1 : 0.6;
                if (!string.IsNullOrEmpty(unClic.Phrases[n]) && (courante || faite)) pc.Children.Add(Ui.Txt(unClic.Phrases[n], 14.5, "Doux").Marge(Ui.Retrait, 0, 0, 6));
                if (courante) carte.BorderBrush = Ui.B(rate ? couleur : "Accent");
                else if (faite) carte.Padding = new Thickness(20, 12, 20, 4);
                if (rate)
                {
                    pc.Children.Add(Ui.Txt(r.Message, 14.5, couleur).Marge(Ui.Retrait, 4, 0, 4));
                    if (r.Conseil.Length > 0) pc.Children.Add(Ui.Txt(r.Conseil, 14.5).Marge(Ui.Retrait, 0, 0, 8));
                    // (1.7.0) Le runtime Visual C++ manque : son lien officiel, ouvert seulement sur ce clic (l'accord de la personne).
                    if (r.RuntimeVcManque) pc.Children.Add(Ui.Rangee(Ui.Bouton(InstallUnClic.BoutonVc, () => Ouvrir(InstallUnClic.LienVcRedist), "Principal", !E.Occupe)).Marge(Ui.Retrait, 0, 0, 8));
                    pc.Children.Add(Ui.Rangee(
                        r.CarteRefusee
                            ? Ui.Bouton("Installer quand même", () => Agir(() => InstallerLeJeu(unClic.Choisi, malgreCarte: true)), null, !E.Occupe)
                            : Ui.Bouton(r.Annule ? "Reprendre l'installation" : "Réessayer", () => Agir(() => InstallerLeJeu(unClic.Choisi)), "Principal", !E.Occupe),
                        Ui.Bouton("Revenir au choix du jeu", () => { bool reseau = AdresseReseau.Est(unClic.Choisi); unClic = null; Aller(reseau ? PageTelechargementNo : 1); }, null, !E.Occupe),
                        Ui.Bouton("Diagnostic", () => { unClic = null; Aller(3); }, null, !E.Occupe),
                        Ui.Bouton("Fermer", () => QuitterUnClic(), null, !E.Occupe)).Marge(Ui.Retrait, 0, 0, 0));
                }
                p.Children.Add(carte);
            }
            if (r != null && r.Reussi) p.Children.Add(CartePret());
            return p;
        }

        // « Prêt à jouer » : Jouer, Coop, et la façon de prendre une nouvelle version (le jeton GitHub de ce PC
        // seulement si l'interrupteur DemanderJetonGitHub le demande ; « Plus tard » possible).
        bool jetonPlusTard;

        FrameworkElement CartePret()
        {
            // (Revue de la 1.5.3, B1 : sans vodka.exe, ni « HNH build installé » ni JOUER.)
            bool hnh = unClic == null || unClic.Resultat == null || InstallUnClic.HnhBuildLa(unClic.Resultat.Destination);
            var c = !hnh ? Ui.Carte(
                Ui.Section("Le jeu est installé, pas HNH build"),
                Ui.Txt("Sans HNH build, le jeu ne se lance pas. " + InstallUnClic.HnhBuildViendra + " Le raccourci « HNH Launcher » est sur le bureau et dans le menu Démarrer."))
              : Ui.Carte(
                Ui.Section("Prêt à jouer"),
                Ui.Txt("Le jeu et HNH build sont installés. Le raccourci « HNH Launcher » est sur le bureau et dans le menu Démarrer."),
                Ui.RangeeCentree(
                    Ui.BoutonJouer("JOUER", () => { unClic = null; Aller(0); }, !E.Occupe, haloJouer),
                    Ui.Bouton("Coop locale", () => { unClic=null; coopDetails=true; Aller(0); }, null, !E.Occupe)).Marge(0, 12, 0, 12));
            var pn = (StackPanel)c.Child;
            // (Sans HNH build, pas de « Nouvelle version » : il n'y a encore rien à mettre à jour.)
            if (hnh && !PcDuBanc && MajParGitHub)
            {
                // (1.6.0 : une phrase suffit ; les gestes à la main restent dans « Installation et mises à jour ».)
                pn.Children.Add(Ui.Section("Nouvelle version"));
                pn.Children.Add(Ui.Txt(PhraseNouvelleVersionBuild));
            }
            else if (hnh && !PcDuBanc)
            {
                pn.Children.Add(Ui.Section("Nouvelle version du launcher"));
                pn.Children.Add(Ui.Txt(PhraseNouvelleVersion));
                foreach (UIElement x in NotesEtapes()) pn.Children.Add(x);
            }
            if (DemanderJetonGitHub && !JetonGitHub.Present && !jetonPlusTard)
            {
                champJeton = new PasswordBox { MinWidth = 380, Margin = new Thickness(0, 0, 10, 0) };
                var pc = (StackPanel)c.Child;
                pc.Children.Add(Ui.Section("Jeton GitHub de ce PC"));
                pc.Children.Add(Ui.Note("Pour les mises à jour automatiques : le propriétaire du dépôt crée sur github.com un jeton en lecture seule pour le dépôt « hnh-build » (un par PC), et le colle ici. Il est gardé chiffré sur ce PC (DPAPI), jamais en clair. « Plus tard » : le jeu marche, seules les mises à jour automatiques attendent (le jeton se colle aussi dans « Installation et mises à jour »)."));
                pc.Children.Add(Ui.Note(ClicsJeton));
                pc.Children.Add(Ui.Rangee(champJeton, Ui.Bouton("Garder ce jeton", () => GarderJeton(), "Principal", !E.Occupe), Ui.Bouton("Plus tard", () => { jetonPlusTard = true; Rafraichir(); }, null, !E.Occupe)));
            }
            return c;
        }

        void GarderJeton()
        {
            string jeton = champJeton != null ? champJeton.Password : "";
            if (champJeton != null) champJeton.Clear();
            string raison;
            if (JetonGitHub.Enregistrer(jeton, out raison)) { Dire("Jeton gardé, chiffré pour ce compte Windows : " + JetonGitHub.Masquer(jeton) + ".", "Bon"); Rafraichir(); }
            else Dire("Jeton non gardé : " + raison, "Mauvais");
        }
    }
}
