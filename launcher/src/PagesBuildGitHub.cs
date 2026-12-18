// HNH Launcher 1.6.0 : la carte « HNH build » (plan 1.6.0, décision H et priorité H6 ; décision I ; tâche T5).
//  - 1.6.0 : le build (tout sauf le jeu, le launcher compris) se met à jour par GitHub seulement. La carte montre la
//    version en ligne et la version installée : en haut de « Installation et mises à jour » et de « Téléchargement »,
//    une ligne dans la carte « Le jeu » de l'accueil. « Mettre à jour le build », la barre (octets, vitesse, temps
//    restant), « Pause » puis « Reprendre », la mise en place, « À jour ». La recherche se fait à l'ouverture du
//    launcher (Demarrer), 5 s au plus, hors du fil de la fenêtre, sans rien bloquer ; GitHub injoignable ou limité :
//    un message doux, la version installée se lance. Interrupteur : MajParGitHub (false : les écrans de la 1.5.2).
//  - 1.6.1 (interrupteur BuildPourPcNeuf, coupé) : « Télécharger le build » sur un PC vierge, et la connexion par code
//    si GitHub en demande une (ConnexionGitHub.Disponible).
// Le moteur (TelechargementBuild, tâche T1 ; interface : journal\atelier\launcher-1.6.0-interface.md, version 2) fait
// tout hors du fil de la fenêtre : ces écrans ne lisent que son état (EtatBuild) et le Suivi. Le jeu ne se télécharge
// jamais ; ce PC ne donne rien à un autre PC (décision I).
// Crochets dans les autres fichiers : Pages.cs (accueil, « Installation et mises à jour »), PagesVodka.cs (accueil),
// PagesTelechargement.cs (« Téléchargement »), PagesUnClic.cs (« Nouvelle version »), Actions.cs (Demarrer).
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Threading;

namespace Hnh
{
    sealed partial class VuePrincipale
    {
        // Interrupteurs (plan 1.6.0, H et H6). Pas « readonly » : les aperçus dessinent aussi les écrans coupés.
        //  - MajParGitHub (1.6.0) : sur un PC où le build est installé, ses mises à jour (le launcher compris) viennent de
        //    GitHub seulement (carte « HNH build »). false : les écrans d'avant, à l'identique.
        //  - BuildPourPcNeuf (1.6.1) : « Télécharger le build » sur un PC vierge (le dossier choisi d'abord), et la
        //    connexion par code si GitHub en demande une. false en 1.6.0 : l'onglet « Téléchargement » d'un PC vierge
        //    reste celui de la 1.5.3 (décision I : le jeu depuis un disque, une archive ou un dossier de ce PC).
        internal static bool MajParGitHub = false;
        internal static bool BuildPourPcNeuf = true;      // (1.6.1) ouvert

        // La carte de mise à jour par GitHub, sur ce PC : le build y est, et ce n'est pas le PC principal (l'équipe y
        // installe les nouvelles versions).
        bool MajParGitHubIci { get { return MajParGitHub && E.InstallationPresente && E.Racine.Length > 0 && !PcDuBanc; } }

        // Le build est installé, pas le jeu (1.6.1 : « Télécharger le build » fait avant l'installation du jeu).
        internal bool BuildSansJeu { get { return E.InstallationPresente && E.Racine.Length > 0 && !File.Exists(Path.Combine(E.Racine, InstallJeu.DossierJeu, InstallJeu.NomConfig)); } }

        // ---------- 1.6.0 : la carte « HNH build » (plan 1.6.0, H6 ; interface v2 de T1, sections 2 à 6) ----------

        internal const string PhraseBuildInstalle = "Build installé. Il reste à installer le jeu : choisis ton fichier ou branche ton disque.";

        TelechargementBuild tb;                    // le moteur, pour le dossier RacineBuild (créé à la demande)
        EtatBuild buildEtat;                       // ce que la carte montre : le dernier état lu du moteur
        Suivi buildSuivi;                          // l'avancement de l'opération du build en cours
        bool buildEnCours;                         // une opération du build tourne (dans Travailler)
        bool buildVerifEnCours;                    // la recherche de la dernière version tourne (hors de Travailler)
        long buildFaits, buildTotal;               // la barre au moment d'une pause : elle y reste
        string buildVerifie = "";                  // le dossier déjà vérifié depuis l'ouverture du launcher
        string buildDossier = "";                  // (1.6.1) le dossier choisi sur un PC vierge
        DateTime buildVerifieA;
        CodeGitHub buildCode;                      // le code de la connexion en cours (état CodeAffiche)
        bool buildPageOuverte = true;              // OuvrirPageGitHub a ouvert la page (sinon, on dit laquelle ouvrir)
        bool? apercuConnexion;                     // (aperçus : la connexion par code, disponible ou non)
        DispatcherTimer minuteurBuild, minuteurNouvelEssai;
        bool refletBuildAbonne;
        // (La carte vit dans une zone redessinée seule, la page autour ne bouge pas : zoneBuild sur la page
        // zoneBuildPage (« Installation et mises à jour » ou « Téléchargement »), zoneMajAccueil sur l'accueil.)
        Border zoneBuild, zoneMajAccueil, refletBuild;
        int zoneBuildPage = -1;
        ProgressBar barreBuild;
        TextBlock texteBarreBuild, octetsBuild, prochainBuild;

        // Les dessins des boutons (dans un carré de 18, comme les états de Ui.Icone).
        static readonly Geometry IconeTelecharger = Ui.IconesPages[1];
        static readonly Geometry IconePause = Geometry.Parse("M6.6,4.4 L6.6,13.6 M11.4,4.4 L11.4,13.6");
        static readonly Geometry IconeReprendre = Geometry.Parse("M6.2,4 L13.6,9 L6.2,14 Z");
        static readonly Geometry IconeCocheBuild = Geometry.Parse("M4.7,9.5 L7.8,12.5 L13.5,6");
        static readonly Geometry IconeRecommencer = Geometry.Parse("M14.2,9 A5.2,5.2 0 1 1 12.7,5.3 M9.4,5.3 L12.7,5.3 L12.7,2");

        // Le dossier du build : celui de l'installation, sinon celui choisi dans cet onglet.
        string RacineBuild
        {
            get
            {
                if (E.InstallationPresente && E.Racine.Length > 0) return E.Racine;
                if (buildDossier.Length > 0) return buildDossier;
                return E.Racine;
            }
        }

        bool ConnexionParCode { get { return apercuConnexion ?? ConnexionGitHub.Disponible; } }

        // Le moteur du dossier RacineBuild ; null sans dossier (un PC vierge : on le choisit d'abord).
        TelechargementBuild Moteur()
        {
            string r = RacineBuild;
            if (r.Length == 0) return null;
            if (tb != null && (Chemins.Memes(tb.Racine, r) || buildEnCours)) return tb;
            if (tb != null) buildEtat = null;      // (un autre dossier : l'état d'avant ne vaut plus)
            // (Interface v2 : plus de PC qui partage pour le build. Les réglages : la mise à jour du launcher y est notée.)
            tb = new TelechargementBuild(new OptionsBuild { Racine = r, Reglages = E.Reglages, BuildPourPcNeuf = BuildPourPcNeuf });
            return tb;
        }

        // Crochet de « Téléchargement » : la carte en haut de l'onglet, sur un PC où le build est installé (en 1.6.1,
        // aussi sur un PC vierge) ; null sinon.
        internal FrameworkElement ZoneBuildTelechargement()
        {
            if (!MajParGitHub || !(E.InstallationPresente || BuildPourPcNeuf)) return null;
            Border z = ZoneBuild(PageTelechargementNo);
            VerifierBuildSiBesoin();
            return z;
        }

        // Crochet de « Installation et mises à jour » : la carte en premier, sur un PC où le build est installé (pas sur
        // le PC principal : sa carte « Version du launcher » le dit déjà) ; null sinon.
        internal FrameworkElement ZoneBuildInstallation()
        {
            if (!MajParGitHubIci) return null;
            Border z = ZoneBuild(1);
            VerifierBuildSiBesoin();
            return z;
        }

        // La zone de la carte sur une page (« Installation et mises à jour » ou « Téléchargement »).
        Border ZoneBuild(int page)
        {
            zoneBuild = new Border { Child = CarteBuild() };
            zoneBuildPage = page;
            return zoneBuild;
        }

        // La zone est sur la page montrée (dans la fenêtre ; sans fenêtre, les aperçus : d'après le numéro de page).
        bool ZoneVisible(Border z, int page)
        {
            if (z == null || Page != page || unClic != null || E.Assistant > 0) return false;
            return Fenetre == null || PresentationSource.FromVisual(z) != null;
        }

        bool ZoneBuildVisible { get { return ZoneVisible(zoneBuild, zoneBuildPage) || ZoneVisible(zoneMajAccueil, 0); } }

        FrameworkElement CarteBuild()
        {
            barreBuild = null;
            texteBarreBuild = octetsBuild = prochainBuild = null;
            refletBuild = null;
            if (PcDuBanc) return CarteBuildPcPrincipal();

            EtatBuild e = buildEtat;
            EtapeBuild etape = e != null ? e.Etape : EtapeBuild.Inconnu;
            // (Le code demandé, en attendant qu'il soit tapé : montré même si le moteur dit encore ConnexionRequise.)
            if (buildCode != null && buildEnCours && etape == EtapeBuild.ConnexionRequise) etape = EtapeBuild.CodeAffiche;
            bool libre = !E.Occupe;
            bool present = E.InstallationPresente && E.Racine.Length > 0;
            // (« couleur » : le dessin d'état devant la phrase ; anneau pâle : à faire, anneau plein : en cours.)
            string message = e != null ? e.Message : "", couleur = "Accent", bouton = null;
            Geometry icone = IconeTelecharger;
            Action clic = null;
            bool actif = false, appel = false, barre = false;
            var autres = new List<UIElement>();
            var notes = new List<FrameworkElement>();

            bool doux = false;                     // GitHub injoignable ou limité : la version installée se lance
            switch (etape)
            {
                case EtapeBuild.Verification:
                    bouton = present ? "Mettre à jour le build" : "Télécharger le build";
                    if (message.Length == 0) message = "Recherche de la dernière version…";
                    break;
                case EtapeBuild.RienInstalle:
                    // (Revue de la 1.6.0, B1) Aucune publication installée : le build sur un PC neuf, c'est la 1.6.1. Tant que
                    // BuildPourPcNeuf est coupé, aucun bouton : la phrase dit d'où viendra HNH build.
                    couleur = "Bord";
                    if (!BuildPourPcNeuf) { message = InstallUnClic.HnhBuildViendra; break; }
                    bouton = "Télécharger le build"; clic = () => Agir(() => ExecuterBuild()); actif = appel = libre;
                    break;
                case EtapeBuild.MiseAJourDisponible:
                    bouton = "Mettre à jour le build"; clic = () => Agir(() => ExecuterBuild()); actif = appel = libre;
                    if (e.RuntimesEnAttente > 0) autres.Add(Ui.Bouton("Vérifier les fichiers", () => Agir(() => VerifierFichiersBuild()), null, libre));
                    notes.Add(Ui.Note("Seul ce qui a changé se télécharge. Le jeu et les réglages de ce PC ne sont pas touchés, et « Jouer » reste possible en attendant."));
                    break;
                case EtapeBuild.AJour:
                case EtapeBuild.BuildInstalleJeuAbsent:
                    couleur = "Bon"; bouton = "À jour"; icone = IconeCocheBuild;
                    if (etape == EtapeBuild.BuildInstalleJeuAbsent) message = PhraseBuildInstalle;
                    autres.Add(Ui.Bouton("Vérifier les fichiers", () => Agir(() => VerifierFichiersBuild()), null, libre));
                    if (e.RetourPossible) autres.Add(Ui.Bouton("Revenir à la version précédente", () => Agir(() => RevenirBuild()), null, libre));
                    break;
                case EtapeBuild.LimiteGitHub when !buildEnCours:
                    // (À la recherche, pas pendant un téléchargement : un nouvel essai est prévu à l'heure dite.)
                    couleur = "Doux"; doux = true;
                    notes.Add(Ui.Note(present ? "En attendant, « Jouer » lance la version installée." : "Le launcher réessaie tout seul à l'heure dite, s'il est encore ouvert."));
                    break;
                case EtapeBuild.Telechargement:
                case EtapeBuild.PauseJeu:
                case EtapeBuild.ConnexionCoupee:
                case EtapeBuild.LimiteGitHub:
                    barre = true;
                    couleur = etape == EtapeBuild.Telechargement ? "Accent" : "Alerte";
                    bouton = "Pause"; icone = IconePause;
                    clic = () => Agir(async () => { await DemanderArret(); RedessinerBuild(false); });
                    actif = buildEnCours && E.Arret != null && !E.Arret.IsCancellationRequested;
                    if (!actif && buildEnCours) bouton = "Pause en cours…";
                    if (etape == EtapeBuild.Telechargement && message.Length == 0) message = buildSuivi != null && buildSuivi.Etape.Length > 0 ? buildSuivi.Etape + "…" : "Téléchargement du build…";
                    notes.Add(Ui.Note("Chaque fichier est contrôlé à son arrivée : un fichier abîmé est retéléchargé tout seul. Si la connexion coupe, le téléchargement reprend tout seul, au même endroit."));
                    break;
                case EtapeBuild.EnPause:
                    barre = true; couleur = "Alerte";
                    bouton = "Reprendre"; icone = IconeReprendre; clic = () => Agir(() => ExecuterBuild()); actif = appel = libre;
                    break;
                case EtapeBuild.Installation:
                    bouton = "Mise en place…"; icone = null;
                    notes.Add(Ui.Note("Chaque fichier prend sa place d'un seul geste. Si quelque chose s'arrête, tout revient comme avant."));
                    break;
                case EtapeBuild.ConnexionRequise:
                    couleur = "Alerte";
                    if (ConnexionParCode)
                    {
                        bouton = "Se connecter à GitHub (une seule fois)"; icone = null; clic = () => Agir(() => ConnecterBuild()); actif = appel = libre;
                        notes.Add(Ui.Note("GitHub ouvre sa page dans le navigateur : tu y tapes le code que le launcher affiche ici. Le launcher ne voit jamais ton mot de passe."));
                    }
                    else if (present) { couleur = "Doux"; doux = true; }
                    break;
                case EtapeBuild.CodeAffiche:
                    bouton = "Annuler"; icone = null; clic = () => Agir(() => DemanderArret()); actif = buildEnCours && E.Arret != null && !E.Arret.IsCancellationRequested;
                    autres.Add(Ui.Bouton("Rouvrir la page", () => RouvrirPageGitHub(), null, buildEnCours));
                    break;
                case EtapeBuild.LauncherAMettreAJour:
                    {
                        couleur = "Accent";
                        bool bloque = E.Occupe || Programmes.JeuEnCours();
                        bouton = "Redémarrer le launcher"; icone = IconeRecommencer; clic = () => Agir(() => RedemarrerLauncherBuild()); actif = appel = !bloque;
                        if (e.RuntimesEnAttente > 0) autres.Add(Ui.Bouton("Vérifier les fichiers", () => Agir(() => VerifierFichiersBuild()), null, libre));
                        notes.Add(Ui.Note(bloque ? "Le launcher redémarrera quand aucune copie ni partie ne sera en cours." : "Le launcher se ferme, le nouveau se met en place, puis s'ouvre tout seul. Le jeu n'est pas touché."));
                        break;
                    }
                case EtapeBuild.Injoignable:
                    // (H6 : un message doux ; la version installée se lance, le launcher réessaie à sa prochaine ouverture.)
                    couleur = "Doux"; doux = true;
                    autres.Add(Ui.Bouton("Réessayer", () => Agir(() => VerifierBuild(true)), null, libre && !buildVerifEnCours));
                    if (present) notes.Add(Ui.Note("« Jouer » lance la version installée. Le launcher cherche de nouveau à sa prochaine ouverture."));
                    break;
                case EtapeBuild.Echec:
                    couleur = "Mauvais"; bouton = "Réessayer"; icone = IconeRecommencer; clic = () => Agir(() => ExecuterBuild()); actif = libre;
                    break;
                default:
                    // (Inconnu : pas encore cherché, ou pas de dossier. Avec un build : la recherche se fait à l'ouverture du
                    // launcher ; « Rechercher » la refait. Sur un PC vierge (1.6.1), le bouton fait d'abord choisir le dossier.)
                    if (present)
                    {
                        couleur = "Doux";
                        if (message.Length == 0) message = "Le launcher cherche la dernière version sur GitHub à chaque ouverture.";
                        autres.Add(Ui.Bouton("Rechercher maintenant", () => Agir(() => VerifierBuild(true)), null, libre && !buildVerifEnCours));
                        break;
                    }
                    couleur = "Bord";
                    if (!BuildPourPcNeuf) { message = InstallUnClic.HnhBuildViendra; break; }
                    bouton = "Télécharger le build"; clic = () => Agir(() => ExecuterBuild()); actif = appel = libre;
                    if (message.Length == 0) message = "Tout sauf le jeu : le launcher, notre build et les réglages par défaut.";
                    if (RacineBuild.Length == 0) notes.Add(Ui.Note("Tu choisis d'abord le dossier d'installation : le build y va, puis le jeu à côté."));
                    break;
            }
            // (La recherche tourne : aucun bouton ne lance autre chose en même temps.)
            if (buildVerifEnCours) actif = appel = false;

            var c = Ui.Carte(TeteBuild(present ? "Le launcher et notre build, mis à jour depuis GitHub" : "Depuis la page GitHub du projet"));
            var pc = (StackPanel)c.Child;
            if (message.Length > 0) pc.Children.Add(Ui.Puce(couleur, message, 16));
            // (Sur un PC sans build : le dossier où il va, et de quoi en changer tant que rien n'est commencé.)
            if (!present && RacineBuild.Length > 0)
            {
                bool changer = !buildEnCours && (etape == EtapeBuild.Inconnu || etape == EtapeBuild.RienInstalle || etape == EtapeBuild.Echec || etape == EtapeBuild.Injoignable);
                pc.Children.Add(Ui.Rangee(
                    Ui.Txt("Dossier d'installation : " + RacineBuild, 14.5, "Doux").Marge(Ui.Retrait, 6, 14, 0),
                    changer ? Ui.Bouton("Changer de dossier", () => ChoisirDossierBuild(), null, libre) : null));
            }
            if (barre) pc.Children.Add(BlocBarreBuild(etape));
            if (etape == EtapeBuild.CodeAffiche) AjouterCodeGitHub(pc, e);
            if (bouton != null)
            {
                var rangee = Ui.RangeeCentree(GrandBoutonBuild(bouton, icone, clic, actif, appel));
                foreach (UIElement x in autres) { var f = x as FrameworkElement; if (f != null) f.VerticalAlignment = VerticalAlignment.Center; rangee.Children.Add(x); }
                pc.Children.Add(rangee.Marge(0, 10, 0, 6));
            }
            else if (autres.Count > 0) pc.Children.Add(Ui.Rangee(autres.ToArray()).Marge(0, 6, 0, 6));
            foreach (FrameworkElement n in notes) pc.Children.Add(n);
            // (Ce qu'est le build, tant qu'il n'est pas sur ce PC et que rien n'est commencé : aucun mot sans explication.)
            if (!present && (etape == EtapeBuild.Inconnu || etape == EtapeBuild.RienInstalle))
                pc.Children.Add(Ui.Note("Le build, c'est le launcher et tout ce qu'il faut pour lancer le jeu sur ce PC, réglages par défaut compris. Le jeu ne se télécharge jamais d'Internet : il vient d'un disque, d'une archive ou d'un dossier de ce PC."));
            // (H6 : la version en ligne et la version installée, côte à côte dès qu'elles sont connues. Les fichiers tirés
            // du jeu qui manquent : la phrase est déjà à la fin d'Etat.Message, interface v2.)
            if (e != null && (e.VersionPubliee.Length > 0 || e.VersionInstallee.Length > 0))
            {
                var versions = Ui.Pile().Marge(Ui.Retrait, 6, 0, 0);
                if (e.VersionPubliee.Length > 0) versions.Children.Add(Ui.Champ("En ligne (GitHub)", e.VersionPubliee));
                if (e.VersionInstallee.Length > 0) versions.Children.Add(Ui.Champ("Installée sur ce PC", e.VersionInstallee));
                pc.Children.Add(versions);
            }
            pc.Children.Add(PiedCodeSource());
            if (etape == EtapeBuild.AJour || etape == EtapeBuild.BuildInstalleJeuAbsent) c.BorderBrush = Ui.B("Bon");
            else if (etape == EtapeBuild.Echec) c.BorderBrush = Ui.B("Mauvais");
            else if ((appel || barre) && !doux) c.BorderBrush = Ui.B("Accent");
            // (Le détail technique d'un échec, à part : l'encadré « Technique », où le nom du dépôt peut paraître.)
            if (e != null && e.Detail.Length > 0 && (etape == EtapeBuild.Echec || etape == EtapeBuild.Injoignable || etape == EtapeBuild.ConnexionRequise))
                return Ui.Pile(c, CarteTechnique(new List<string> { "Téléchargement du build : " + e.Etape + (e.Erreur != ErreurBuild.Aucune ? " (" + e.Erreur + ")" : "") + " ; " + e.Detail }));
            return c;
        }

        // Sur le PC principal : l'équipe y installe les nouvelles versions ; rien à faire, pas de bouton.
        FrameworkElement CarteBuildPcPrincipal()
        {
            return Ui.Carte(
                TeteBuild("Le launcher et notre build, depuis la page GitHub du projet"),
                Ui.Txt("Sur ce PC, c'est l'équipe qui installe les nouvelles versions du build : rien à faire ici."),
                Ui.Note("Les autres PC prennent chaque nouvelle version sur GitHub, avec « Mettre à jour le build » : seul ce qui a changé se télécharge, et le jeu n'est jamais touché."),
                PiedCodeSource());
        }

        // Le titre de la carte : la flèche de téléchargement, « HNH build », et ce qu'il contient.
        static FrameworkElement TeteBuild(string sousTitre)
        {
            var dessin = new System.Windows.Shapes.Path
            {
                Data = IconeTelecharger, Width = 18, Height = 18, Stroke = Ui.B("Neon"), StrokeThickness = 1.7,
                StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round, StrokeLineJoin = PenLineJoin.Round,
                LayoutTransform = new ScaleTransform(1.6, 1.6), VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 14, 0)
            };
            var d = new DockPanel { LastChildFill = true, Margin = new Thickness(0, 0, 0, 10) };
            DockPanel.SetDock(dessin, Dock.Left);
            d.Children.Add(dessin);
            TextBlock titre = Ui.Etroit("HNH build", 23);
            d.Children.Add(Ui.Pile(titre, Ui.Txt(sousTitre, 14, "Doux")));
            return d;
        }

        // Le grand bouton de la carte : le dessin de l'action, puis ses mots, en Bahnschrift comme JOUER. La lueur de
        // JOUER (une piste de l'ambiance, qui se coupe avec elle) respire derrière lui quand il appelle à agir.
        FrameworkElement GrandBoutonBuild(string texte, Geometry icone, Action clic, bool actif, bool appel)
        {
            var contenu = new StackPanel { Orientation = Orientation.Horizontal };
            if (icone != null)
            {
                bool plein = icone == IconeReprendre;
                contenu.Children.Add(new System.Windows.Shapes.Path
                {
                    Data = icone, Width = 18, Height = 18, Stroke = Ui.B("Encre"), StrokeThickness = 2.1, Fill = plein ? Ui.B("Encre") : null,
                    StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round, StrokeLineJoin = PenLineJoin.Round,
                    LayoutTransform = new ScaleTransform(1.2, 1.2), VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 11, 0)
                });
            }
            contenu.Children.Add(new TextBlock { Text = texte, VerticalAlignment = VerticalAlignment.Center });
            Button b = Ui.Bouton(null, clic, "Principal", actif);
            b.Content = contenu;
            b.FontFamily = Ui.Titres;
            b.FontStretch = FontStretches.Condensed;
            b.FontWeight = FontWeights.Bold;
            b.FontSize = 22;
            b.MinHeight = 50;
            b.MinWidth = 190;
            b.Padding = new Thickness(22, 5, 26, 4);
            b.Margin = new Thickness(0);
            AutomationProperties.SetName(b, texte);
            var g = new Grid { Margin = new Thickness(0, 0, 16, 10), HorizontalAlignment = HorizontalAlignment.Left };
            if (appel && actif)
            {
                var ancien = haloJouer.Parent as Panel;
                if (ancien != null) ancien.Children.Remove(haloJouer);
                haloJouer.Visibility = Visibility.Visible;
                g.Children.Add(haloJouer);
            }
            g.Children.Add(b);
            return g;
        }

        // La barre : « 37 % · 12 Mo/s · environ 2 s », puis « 15 Mo sur 41 Mo · fichier 5 sur 12 · depuis GitHub ».
        FrameworkElement BlocBarreBuild(EtapeBuild etape)
        {
            barreBuild = new ProgressBar { Minimum = 0, Maximum = 1000, Height = 12, Margin = new Thickness(0, 6, 0, 7) };
            barreBuild.Style = (Style)Ui.Theme[typeof(ProgressBar)];
            barreBuild.ApplyTemplate();
            AutomationProperties.SetName(barreBuild, "Avancement du téléchargement du build");
            refletBuild = barreBuild.Template == null ? null : barreBuild.Template.FindName("reflet", barreBuild) as Border;
            if (refletBuild != null)
            {
                // (Le reflet de la barre du bas, sur la même piste de l'ambiance : il ne passe que pendant le téléchargement.)
                var reflet = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 0), RelativeTransform = glisseReflet };
                reflet.GradientStops.Add(new GradientStop(Color.FromArgb(0, 255, 255, 255), 0.35));
                reflet.GradientStops.Add(new GradientStop(Color.FromArgb(165, 255, 255, 255), 0.5));
                reflet.GradientStops.Add(new GradientStop(Color.FromArgb(0, 255, 255, 255), 0.65));
                refletBuild.Background = reflet;
                refletBuild.Opacity = Ambiance.EnMarche && etape == EtapeBuild.Telechargement ? 1 : 0;
                if (!refletBuildAbonne)
                {
                    refletBuildAbonne = true;
                    Ambiance.Change += () => { if (refletBuild != null) refletBuild.Opacity = Ambiance.EnMarche && buildEtat != null && buildEtat.Etape == EtapeBuild.Telechargement ? 1 : 0; };
                }
            }
            texteBarreBuild = Ui.Txt("", 17, "Texte", true);
            octetsBuild = Ui.Txt("", 14, "Doux");
            prochainBuild = Ui.Txt("", 14.5, "Alerte");
            MajBarreBuild();
            return Ui.Pile(texteBarreBuild, barreBuild, octetsBuild, prochainBuild).Marge(Ui.Retrait, 2, 0, 4);
        }

        // Le texte et la barre, d'après le Suivi (section 6 de l'interface) ; sans Suivi, la barre reste où elle était.
        void MajBarreBuild()
        {
            if (texteBarreBuild == null || barreBuild == null) return;
            EtatBuild e = buildEtat;
            Suivi s = buildSuivi;
            long faits = buildFaits, total = buildTotal;
            int fichiers = 0, fichiersFaits = 0;
            double debit = 0, reste = double.NaN;
            string etape = "";
            if (s != null)
            {
                etape = s.Etape;
                if (s.OctetsTotal > 0)
                {
                    faits = s.OctetsFaits; total = s.OctetsTotal; fichiers = s.FichiersTotal; fichiersFaits = s.FichiersFaits;
                    debit = s.Debit(); reste = s.SecondesRestantes();
                    buildFaits = faits; buildTotal = total;
                }
            }
            bool connu = total > 0;
            double part = connu ? Math.Min(1.0, faits / (double)total) : 0;
            var morceaux = new List<string>();
            if (connu)
            {
                morceaux.Add((int)(part * 100) + " %");
                string d = Texte.Debit(debit);
                if (d.Length > 0) morceaux.Add(d);
                string r = Texte.Duree(reste);
                if (r.Length > 0 && faits < total) morceaux.Add("environ " + r);
            }
            texteBarreBuild.Text = connu ? string.Join(" · ", morceaux) : (etape.Length > 0 ? etape + "…" : "Préparation…");
            barreBuild.Value = part * 1000;
            string source = e != null && e.Source.Length > 0 ? "depuis " + e.Source : "";
            octetsBuild.Text = connu ? Texte.Taille(faits) + " sur " + Texte.Taille(total) + (fichiers > 0 ? " · fichier " + Math.Min(fichiersFaits + 1, fichiers) + " sur " + fichiers : "") + (source.Length > 0 ? " · " + source : "") : "";
            octetsBuild.Visibility = octetsBuild.Text.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
            string prochain = "";
            if (e != null && e.Etape == EtapeBuild.ConnexionCoupee && e.ProchainEssai > DateTime.MinValue)
            {
                double sec = Math.Ceiling((e.ProchainEssai - DateTime.UtcNow).TotalSeconds);
                prochain = (sec >= 1 ? "Nouvel essai dans " + Texte.Duree(sec) : "Nouvel essai en cours") + (e.Tentative > 0 ? " (essai n° " + (e.Tentative + 1) + ")." : ".");
            }
            prochainBuild.Text = prochain;
            prochainBuild.Visibility = prochain.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
        }

        // État CodeAffiche : le code en grand (interface v1, section 4), et jusqu'à quand il vaut.
        void AjouterCodeGitHub(StackPanel pc, EtatBuild e)
        {
            CodeGitHub code = (e != null ? e.Code : null) ?? buildCode;
            if (code == null || code.CodeUtilisateur.Length == 0) return;
            pc.Children.Add(Ui.Txt("Le code à taper sur la page de GitHub :", 14, "Doux").Marge(Ui.Retrait, 4, 0, 0));
            TextBlock t = Ui.Etroit(code.CodeUtilisateur, 40, "Neon", true);
            t.Margin = new Thickness(Ui.Retrait, 2, 0, 6);
            pc.Children.Add(t);
            string apres = "Ensuite, GitHub demande d'autoriser l'application : accepte. Le launcher ne voit jamais ton mot de passe.";
            if (code.Expiration > DateTime.MinValue) apres = "Ce code vaut jusqu'à " + code.Expiration.ToLocalTime().ToString("HH'h'mm", Texte.Fr) + ". " + apres;
            if (!buildPageOuverte) apres = "Le navigateur ne s'est pas ouvert : ouvre la page github.com/login/device, puis tape ce code. " + apres;
            pc.Children.Add(Ui.Note(apres).Marge(Ui.Retrait, 0, 0, 8));
        }

        // Le pied de la carte : le code source (GPL), sur la page GitHub du projet ; l'adresse n'est jamais affichée.
        FrameworkElement PiedCodeSource()
        {
            Button b = Ui.Bouton("Code source (GPL)", () => OuvrirCodeSource(), null, true);
            b.Margin = new Thickness(0, 0, 14, 0);
            b.VerticalAlignment = VerticalAlignment.Center;
            TextBlock t = Ui.Txt("Notre build reprend du code libre, sous licence GPL : son code source est sur la page GitHub du projet.", 14, "Doux");
            t.VerticalAlignment = VerticalAlignment.Center;
            var d = new DockPanel { LastChildFill = true, Margin = new Thickness(0, 6, 0, 6) };
            DockPanel.SetDock(b, Dock.Left);
            d.Children.Add(b);
            d.Children.Add(t);
            var trait = new Border { Height = 1, Background = Ui.B("Filet"), Opacity = 0.55, Margin = new Thickness(0, 10, 0, 4) };
            return Ui.Pile(trait, d);
        }

        // ---------- Les actions de la carte (toutes dans Travailler : hors du fil de la fenêtre) ----------

        // Une opération du build : la carte suit son avancement (minuteur), le bandeau du bas se cache sur cet onglet
        // (la carte montre déjà la barre ; il revient sur les autres onglets).
        async Task<T> OperationBuild<T>(string nom, bool copie, Func<Suivi, CancellationToken, T> travail, string texteArret = "Arrêter")
        {
            buildEnCours = true;
            buildSuivi = null;
            DemarrerMinuteurBuild();
            try
            {
                Task<T> t = Travailler<T>(nom, copie, (s, a) => { buildSuivi = s; return travail(s, a); }, texteArret);
                BandeauBuild();
                return await t;
            }
            finally
            {
                buildEnCours = false;
                Suivi s = buildSuivi;
                if (s != null && s.OctetsTotal > 0) { buildFaits = s.OctetsFaits; buildTotal = s.OctetsTotal; }
                buildSuivi = null;
                if (minuteurBuild != null) minuteurBuild.Stop();
                if (tb != null) buildEtat = tb.Etat;
                if (ZoneBuildVisible) Rafraichir();
            }
        }

        void DemarrerMinuteurBuild()
        {
            if (minuteurBuild == null)
            {
                minuteurBuild = new DispatcherTimer(DispatcherPriority.Background) { Interval = TimeSpan.FromMilliseconds(400) };
                minuteurBuild.Tick += (s, a) => TicBuild();
            }
            minuteurBuild.Start();
        }

        // Chaque tic : l'état du moteur relu ; la carte redessinée seule quand l'état change (un champ en cours de saisie
        // plus bas garde sa place), sinon la barre seule.
        void TicBuild()
        {
            BandeauBuild();
            if (tb == null) return;
            EtatBuild avant = buildEtat, e = tb.Etat;
            buildEtat = e;
            if (!ZoneBuildVisible) return;
            if (avant == null || avant.Etape != e.Etape || avant.Erreur != e.Erreur || avant.Message != e.Message || (avant.Code == null) != (e.Code == null)) RedessinerBuild(true);
            else MajBarreBuild();
        }

        // (Le bandeau du bas se cache quand la carte, ou la ligne de l'accueil, montre déjà la barre.)
        void BandeauBuild()
        {
            if (!buildEnCours) return;
            activite.Visibility = ZoneBuildVisible ? Visibility.Collapsed : Visibility.Visible;
        }

        void RedessinerBuild(bool anime)
        {
            FrameworkElement c = null;
            if (ZoneVisible(zoneBuild, zoneBuildPage)) zoneBuild.Child = c = CarteBuild();
            else if (ZoneVisible(zoneMajAccueil, 0)) zoneMajAccueil.Child = c = ContenuMajAccueil();
            if (c != null && anime) Ambiance.Entree(c, 0, 6, 160);
        }

        // À l'ouverture d'une page qui montre la carte : la première fois pour ce dossier, puis toutes les 10 minutes au
        // plus. Jamais dans les aperçus ni les essais (pas de fenêtre), ni pendant une autre opération.
        void VerifierBuildSiBesoin()
        {
            if (Fenetre == null || E.Occupe || buildEnCours || buildVerifEnCours || unClic != null || E.Assistant > 0) return;
            string r = RacineBuild;
            bool aFaire = r.Length > 0 && (!Chemins.Memes(buildVerifie, r) || (apparition && (DateTime.UtcNow - buildVerifieA).TotalMinutes >= 10));
            if (aFaire) Dispatcher.BeginInvoke(DispatcherPriority.Background, new Action(VerifierBuildEnFond));
        }

        // Au démarrage du launcher (Demarrer, après le tour d'horizon) et à l'ouverture d'une page qui montre la carte :
        // la dernière version publiée sur GitHub (H6), 5 s au plus (le budget du moteur), hors du fil de la fenêtre et sans
        // rien bloquer : « Jouer » reste possible pendant ce temps. Rien n'est téléchargé. Pas pendant une partie : la
        // recherche se fera au retour sur la page.
        internal void VerifierBuildEnFond()
        {
            if (Programmes.JeuEnCours()) return;
            Agir(() => VerifierBuild(false));
        }

        // La recherche elle-même ; « manuel » : le bouton « Réessayer » ou « Rechercher maintenant » (le résultat est dit).
        async Task VerifierBuild(bool manuel)
        {
            if (!MajParGitHub || Fenetre == null || PcDuBanc || buildEnCours || buildVerifEnCours) return;
            if (!E.InstallationPresente && !BuildPourPcNeuf) return;
            TelechargementBuild m = Moteur();
            if (m == null) return;
            buildVerifEnCours = true;
            buildVerifie = m.Racine;
            buildVerifieA = DateTime.UtcNow;
            if (minuteurNouvelEssai != null) minuteurNouvelEssai.Stop();
            string installee = buildEtat != null ? buildEtat.VersionInstallee : "";
            buildEtat = new EtatBuild { Etape = EtapeBuild.Verification, Message = "Recherche de la dernière version…", VersionInstallee = installee };
            RedessinerBuild(false);
            EtatBuild r = null;
            try
            {
                using (var arret = new CancellationTokenSource(TimeSpan.FromSeconds(30)))
                    r = await Task.Run(() => m.Verifier(arret.Token));
            }
            catch (Exception x) { Journal.Erreur("Recherche de la dernière version du build", x); }
            finally { buildVerifEnCours = false; }
            if (tb != m || buildEnCours) return;
            // (Une erreur imprévue, ou la recherche coupée : la carte revient à « pas encore cherché », jamais bloquée.)
            if (r == null || r.Etape == EtapeBuild.Verification) r = new EtatBuild { Etape = EtapeBuild.Inconnu, VersionInstallee = installee };
            buildEtat = r;
            RedessinerBuild(true);
            NouvelEssaiPrevu(r);
            if (!manuel) return;
            if (r.Etape == EtapeBuild.AJour) Dire(r.Message, "Bon");
            else if (r.Etape == EtapeBuild.Injoignable || r.Etape == EtapeBuild.LimiteGitHub || r.Etape == EtapeBuild.Echec) Dire(r.Message, "Alerte");
        }

        // GitHub limite les demandes : la recherche se refait seule à l'heure qu'il donne (si le launcher est ouvert).
        void NouvelEssaiPrevu(EtatBuild r)
        {
            if (r.Etape != EtapeBuild.LimiteGitHub || r.ProchainEssai <= DateTime.MinValue) return;
            double s = Math.Max(5, Math.Min(3 * 3600, (r.ProchainEssai - DateTime.UtcNow).TotalSeconds + 2));
            if (minuteurNouvelEssai == null)
            {
                minuteurNouvelEssai = new DispatcherTimer(DispatcherPriority.Background);
                minuteurNouvelEssai.Tick += (o, a) => { minuteurNouvelEssai.Stop(); VerifierBuildEnFond(); };
            }
            minuteurNouvelEssai.Interval = TimeSpan.FromSeconds(s);
            minuteurNouvelEssai.Start();
        }

        // ---------- Accueil (1.6.0) : la ligne « Mises à jour » de la carte « Le jeu », d'après GitHub ----------

        // null : la ligne de la 1.5.2 (PhraseMaj), sans la carte de mise à jour par GitHub sur ce PC.
        internal FrameworkElement LigneMajAccueil()
        {
            if (!MajParGitHubIci) return null;
            zoneMajAccueil = new Border { Child = ContenuMajAccueil() };
            VerifierBuildSiBesoin();
            return zoneMajAccueil;
        }

        // Une ligne quand rien n'est à faire ; un bouton quand une version attend ; la barre pendant la mise à jour.
        FrameworkElement ContenuMajAccueil()
        {
            barreBuild = null;
            texteBarreBuild = octetsBuild = prochainBuild = null;
            refletBuild = null;
            EtatBuild e = buildEtat;
            EtapeBuild etape = e != null ? e.Etape : EtapeBuild.Inconnu;
            bool libre = !E.Occupe && !buildVerifEnCours;
            string installee = e != null ? e.VersionInstallee : "";
            switch (etape)
            {
                case EtapeBuild.Verification:
                    return Ui.Puce("Doux", "Mises à jour : recherche de la dernière version sur GitHub…");
                case EtapeBuild.AJour:
                case EtapeBuild.BuildInstalleJeuAbsent:
                    // (Interface v2 : un runtime de tiers qui manque se reprend par « Vérifier les fichiers » ; des fichiers
                    // tirés du jeu qui manquent viennent avec le jeu. La phrase est déjà à la fin d'Etat.Message.)
                    if (e.RuntimesEnAttente > 0)
                        return Ui.Pile(
                            Ui.Puce("Alerte", e.Message),
                            Ui.Rangee(Ui.Bouton("Vérifier les fichiers", () => Agir(() => VerifierFichiersBuild()), "Principal", libre)).Marge(Ui.Retrait, 2, 0, 6));
                    if (e.FichiersDuPartageEnAttente > 0) return Ui.Puce("Alerte", e.Message);
                    return Ui.Puce("Bon", "Mises à jour : build à jour" + (installee.Length > 0 ? " (" + installee + ")" : "") + ", d'après GitHub.");
                case EtapeBuild.MiseAJourDisponible:
                    return Ui.Pile(
                        Ui.Puce("Accent", "Nouvelle version sur GitHub : " + (e.VersionPubliee.Length > 0 ? e.VersionPubliee : "le build") + (e.OctetsAFaire > 0 ? " (" + Texte.Taille(e.OctetsAFaire) + ")" : "")
                            + (installee.Length > 0 ? ", à la place de la " + installee : "") + ". Le jeu et les réglages de ce PC ne sont pas touchés."),
                        Ui.Rangee(Ui.Bouton("Mettre à jour le build", () => Agir(() => ExecuterBuild()), "Principal", libre)).Marge(Ui.Retrait, 2, 0, 6));
                case EtapeBuild.LimiteGitHub when !buildEnCours:
                    return Ui.Puce("Doux", e.Message + " En attendant, « Jouer » lance la version installée.");
                case EtapeBuild.Telechargement:
                case EtapeBuild.EnPause:
                case EtapeBuild.PauseJeu:
                case EtapeBuild.ConnexionCoupee:
                case EtapeBuild.LimiteGitHub:
                case EtapeBuild.Installation:
                    {
                        string m = e.Message.Length > 0 ? e.Message : buildSuivi != null && buildSuivi.Etape.Length > 0 ? buildSuivi.Etape + "…" : "Mise à jour du build…";
                        var pile = Ui.Pile(Ui.Puce(etape == EtapeBuild.Telechargement || etape == EtapeBuild.Installation ? "Accent" : "Alerte", m));
                        if (etape == EtapeBuild.Installation) return pile;
                        pile.Children.Add(BlocBarreBuild(etape));
                        if (etape == EtapeBuild.EnPause)
                            pile.Children.Add(Ui.Rangee(Ui.Bouton("Reprendre", () => Agir(() => ExecuterBuild()), "Principal", libre)).Marge(Ui.Retrait, 0, 0, 6));
                        else
                        {
                            bool arreter = buildEnCours && E.Arret != null && !E.Arret.IsCancellationRequested;
                            pile.Children.Add(Ui.Rangee(Ui.Bouton(arreter || !buildEnCours ? "Pause" : "Pause en cours…", () => Agir(async () => { await DemanderArret(); RedessinerBuild(false); }), null, arreter)).Marge(Ui.Retrait, 0, 0, 6));
                        }
                        return pile;
                    }
                case EtapeBuild.LauncherAMettreAJour:
                    {
                        bool bloque = E.Occupe || Programmes.JeuEnCours();
                        return Ui.Pile(
                            Ui.Puce("Accent", e.Message),
                            Ui.Rangee(Ui.Bouton("Redémarrer le launcher", () => Agir(() => RedemarrerLauncherBuild()), "Principal", !bloque)).Marge(Ui.Retrait, 2, 0, 6),
                            bloque ? Ui.Note("Le launcher redémarrera quand aucune copie ni partie ne sera en cours.").Marge(Ui.Retrait, 0, 0, 6) : null);
                    }
                case EtapeBuild.Injoignable:
                    return Ui.Puce("Doux", e.Message + (e.Erreur == ErreurBuild.Injoignable || e.Erreur == ErreurBuild.Aucune ? " Nouvel essai à la prochaine ouverture du launcher." : ""));
                case EtapeBuild.Echec:
                    return Ui.Pile(
                        Ui.Puce("Mauvais", e.Message),
                        Ui.Rangee(Ui.Bouton("Réessayer", () => Agir(() => ExecuterBuild()), null, libre)).Marge(Ui.Retrait, 2, 0, 6));
                case EtapeBuild.Inconnu:
                    return Ui.Puce("Doux", "Mises à jour : le launcher les cherche sur GitHub à chaque ouverture.");
                default:
                    // (ConnexionRequise sans connexion par code, et le reste : la phrase du moteur, sans bouton.)
                    return Ui.Puce("Doux", e.Message.Length > 0 ? e.Message : "Mises à jour : le launcher les cherche sur GitHub à chaque ouverture.");
            }
        }

        // « Télécharger le build », « Mettre à jour le build », « Reprendre », « Réessayer » : la même méthode du moteur.
        // Sur un PC vierge, le dossier se choisit d'abord.
        async Task ExecuterBuild()
        {
            // (Revue de la 1.6.0, B1) Sans publication installée ici, « Télécharger le build » est la 1.6.1 : refusé tant que
            // BuildPourPcNeuf est coupé (le moteur le refuse aussi).
            if (!BuildPourPcNeuf && (!E.InstallationPresente || E.Racine.Length == 0 || MajDepot.Installee(E.Racine) == null))
            {
                Dire(InstallUnClic.HnhBuildViendra, "Alerte");
                return;
            }
            TelechargementBuild m = Moteur();
            if (m == null)
            {
                if (!ChoisirDossierBuild()) return;
                m = Moteur();
                if (m == null) return;
            }
            if (E.Occupe || buildVerifEnCours) return;
            EtapeBuild avant = buildEtat != null ? buildEtat.Etape : EtapeBuild.Inconnu;
            if (minuteurNouvelEssai != null) minuteurNouvelEssai.Stop();
            EtatBuild r = await OperationBuild(E.InstallationPresente ? "Mise à jour du build" : "Téléchargement du build", true, (s, a) => m.Executer(s, a), "Pause");
            if (r == null) return;
            buildEtat = r;
            switch (r.Etape)
            {
                case EtapeBuild.BuildInstalleJeuAbsent:
                case EtapeBuild.AJour:
                case EtapeBuild.LauncherAMettreAJour:
                    // (Le dossier du build devient l'installation de ce launcher, comme « Changer d'installation ».)
                    if (!Chemins.Memes(E.Racine, m.Racine) || !E.InstallationPresente) await ChangerInstallation(m.Racine);
                    else await TourDHorizon();
                    if (r.Etape == EtapeBuild.BuildInstalleJeuAbsent) Dire(PhraseBuildInstalle, "Bon");
                    else if (r.Etape == EtapeBuild.LauncherAMettreAJour) Dire(r.Message, "Accent");
                    else Dire(avant != EtapeBuild.RienInstalle && r.VersionInstallee.Length > 0 ? "Mise à jour faite : " + r.VersionInstallee + ". Le jeu n'est pas touché." : r.Message, "Bon");
                    break;
                case EtapeBuild.Echec:
                    Dire(r.Message, "Mauvais");
                    break;
            }
        }

        // (1.6.1) Un autre build que HNH build (« VODKA ») : téléchargé depuis GitHub dans sa propre racine, à côté de HNH build,
        // puis choisi dans « Version du jeu ». Le jeu, les sauvegardes et les réglages des autres builds ne sont pas touchés.
        async Task TelechargerAutreBuild(BuildDuJeu bj)
        {
            if (!MajParGitHubIci || E.Occupe || buildEnCours) return;
            string racine = bj.Racine(E.Racine);
            var m = new TelechargementBuild(new OptionsBuild { Racine = racine, RacineJeu = E.Racine, Build = bj.Cle, BuildPourPcNeuf = true });
            EtatBuild r = await OperationBuild("Téléchargement de « " + bj.Nom + " »", true, (s, a) => m.Executer(s, a), "Pause");
            if (r == null) return;
            if (r.VersionInstallee.Length > 0 && (r.Etape == EtapeBuild.AJour || r.Etape == EtapeBuild.BuildInstalleJeuAbsent))
            {
                string reglage = InstallUnClic.ReglerAutreBuild(E.Racine, racine);
                await TourDHorizon();
                Dire("« " + bj.Nom + " » " + r.VersionInstallee + " est sur ce PC (" + reglage + ") : choisis-le dans « Version du jeu ».", "Bon");
            }
            else Dire(r.Message, r.Etape == EtapeBuild.Echec ? "Mauvais" : "Alerte");
        }

        // Le dossier d'installation d'un PC vierge : le même choix que pour le jeu (6.7), le jeu ira à côté.
        bool ChoisirDossierBuild()
        {
            if (Fenetre == null) return false;
            string d = ChoixDossier.Demander(Fenetre, "Choisir le dossier d'installation (le build, puis le jeu à côté)", buildDossier);
            if (d == null) return false;
            d = InstallJeu.DossierInstallation(d);
            string conseil;
            string refus = InstallJeu.RefusDossier(d, 0, out conseil);
            if (refus != null) { Dire(refus + " " + conseil, "Alerte"); return false; }
            buildDossier = d;
            Rafraichir();
            return true;
        }

        async Task VerifierFichiersBuild()
        {
            TelechargementBuild m = Moteur();
            if (m == null || E.Occupe) return;
            EtatBuild r = await OperationBuild("Vérification des fichiers du build", true, (s, a) => m.VerifierFichiers(s, a));
            if (r == null) return;
            if (r.Etape == EtapeBuild.Echec) Dire(r.Message, "Mauvais");
            else if (r.Etape == EtapeBuild.AJour || r.Etape == EtapeBuild.BuildInstalleJeuAbsent || r.Etape == EtapeBuild.LauncherAMettreAJour)
                Dire("Vérification finie : chaque fichier du build est bon. Ce qui était abîmé ou manquant a été retéléchargé.", "Bon");
        }

        Task<bool> QuestionRetourBuild(EtatBuild e)
        {
            string avant = e != null && e.VersionPrecedente.Length > 0 ? "La version " + e.VersionPrecedente : "La version d'avant";
            return Demander("Revenir à la version précédente ?",
                avant + ", gardée sur ce PC, reprend sa place" + (e != null && e.VersionInstallee.Length > 0 ? " (à la place de la " + e.VersionInstallee + ")" : "") + ". Rien ne se télécharge ; le jeu et les réglages de ce PC ne sont pas touchés. « Mettre à jour le build » reprendra la dernière version quand tu voudras.",
                "Revenir en arrière");
        }

        async Task RevenirBuild()
        {
            TelechargementBuild m = Moteur();
            EtatBuild e = buildEtat;
            if (m == null || e == null || !e.RetourPossible || E.Occupe) return;
            if (!await QuestionRetourBuild(e)) return;
            EtatBuild r = await OperationBuild("Retour à la version précédente du build", true, (s, a) => m.RevenirEnArriere(a));
            if (r == null) return;
            buildEtat = r;
            if (r.Etape == EtapeBuild.Echec) { Dire(r.Message, "Mauvais"); return; }
            await TourDHorizon();
            Dire("Retour fait : la version " + r.VersionInstallee + " est de nouveau en place.", "Bon");
        }

        // La connexion par code (seulement si GitHub demande un compte) : le code, la page de GitHub, l'attente (15 min
        // au plus, « Annuler » possible), puis la vérification et le téléchargement.
        async Task ConnecterBuild()
        {
            TelechargementBuild m = Moteur();
            if (m == null || E.Occupe || !ConnexionGitHub.Disponible) return;
            CodeGitHub code = await OperationBuild("Connexion à GitHub : demande d'un code", false, (s, a) => m.DemanderCode(a));
            if (code == null)
            {
                if (tb != null && buildEtat != null && buildEtat.Message.Length > 0) Dire(buildEtat.Message, "Alerte");
                return;
            }
            buildCode = code;
            buildPageOuverte = m.OuvrirPageGitHub(code);
            EtatBuild r = await OperationBuild("Connexion à GitHub : en attente du code", false, (s, a) => m.AttendreConnexion(code, a), "Annuler");
            buildCode = null;
            buildPageOuverte = true;
            if (r == null) return;
            buildEtat = r;
            if (r.Etape == EtapeBuild.ConnexionRequise || r.Etape == EtapeBuild.Echec) { Dire(r.Message, "Alerte"); return; }
            Dire("Ce PC est connecté à GitHub : c'était la seule fois.", "Bon");
            await VerifierBuild(false);
            if (buildEtat != null && (buildEtat.Etape == EtapeBuild.RienInstalle || buildEtat.Etape == EtapeBuild.MiseAJourDisponible)) await ExecuterBuild();
        }

        void RouvrirPageGitHub()
        {
            CodeGitHub code = (buildEtat != null ? buildEtat.Code : null) ?? buildCode;
            if (tb == null || code == null) return;
            buildPageOuverte = tb.OuvrirPageGitHub(code);
            if (!buildPageOuverte) RedessinerBuild(false);
        }

        // « Redémarrer le launcher » : le moteur lance la mise en place du nouveau launcher, puis la fenêtre se ferme
        // tout de suite (comme MettreAJourLanceur) ; un refus ne change rien.
        async Task RedemarrerLauncherBuild()
        {
            TelechargementBuild m = Moteur();
            if (m == null || E.Occupe || Programmes.JeuEnCours()) return;
            string raison = await Travailler("Mise en place du nouveau launcher", true, (s, a) => m.MettreEnPlaceLauncher(ArgumentsRelance) ?? "");
            if (raison == null) return;
            if (raison.Length == 0)
            {
                if (Fenetre != null) Fenetre.Close();
                if (Application.Current != null) Application.Current.Shutdown();
                return;
            }
            Dire("Le nouveau launcher ne s'est pas mis en place, rien n'a changé : " + raison, "Mauvais");
        }

        // « Code source (GPL) » : la page des versions du projet sur GitHub (DepotGitHub.PageReleases, une adresse de
        // github.com seulement), ouverte dans le navigateur ; l'adresse n'est ni affichée ni écrite au journal.
        void OuvrirCodeSource()
        {
            if (Fenetre == null) return;
            string page = "";
            try { page = new DepotGitHub().PageReleases ?? ""; }
            catch (Exception x) { Journal.Erreur("Page du code source", x); }
            if (!page.StartsWith("https://github.com/", StringComparison.OrdinalIgnoreCase)) { Dire("La page du code source n'est pas connue de ce launcher.", "Alerte"); return; }
            try
            {
                Process.Start(new ProcessStartInfo(page) { UseShellExecute = true });
                Journal.Info("Page du code source ouverte (GitHub).");
            }
            catch (Exception x) { Journal.Erreur("Page du code source", x); Dire("Le navigateur ne s'est pas ouvert : " + x.Message, "Mauvais"); }
        }

        // ---------- Aperçus (ApercusBuild.cs : chaque état de la carte, dessiné hors écran) ----------

        // La carte « HNH build » dans un état donné, sans moteur ni réseau. « suivi » : une opération en cours ;
        // « faits »/« total » : la barre d'une pause ; « connexionPossible » : la connexion par code disponible ou non ;
        // « page » : 0 (l'accueil), 1 (« Installation et mises à jour ») ou l'onglet « Téléchargement » ;
        // « rechercheEnCours » : la recherche de la dernière version tourne (hors de Travailler).
        internal void ApercuBuild(EtatBuild etat, Suivi suivi = null, string dossierChoisi = null, long faits = 0, long total = 0, bool? connexionPossible = null, int page = PageTelechargementNo, bool rechercheEnCours = false)
        {
            FermerQuestion();
            Dire("", "Accent");
            CacherActivite();
            unClic = null;
            tb = null;
            buildDossier = dossierChoisi ?? "";
            buildEtat = etat;
            buildSuivi = suivi;
            buildEnCours = suivi != null;
            buildVerifEnCours = rechercheEnCours;
            buildCode = etat != null ? etat.Code : null;
            buildFaits = faits;
            buildTotal = total;
            apercuConnexion = connexionPossible;
            E.Arret = null;
            if (suivi != null)
            {
                MontrerActivite(suivi.Etape.Length > 0 ? suivi.Etape : "Téléchargement du build", suivi);
                E.Arret = new CancellationTokenSource();
            }
            Aller(page);
            BandeauBuild();
        }

        internal void ApercuQuestionRetour() { QuestionRetourBuild(buildEtat); }
    }
}
