// HNH Launcher : la fenêtre. Une vue principale (le décor derrière, les pages à gauche, le
// contenu à droite, bandeau d'avancement en bas, question de confirmation par-dessus) qui se
// dessine aussi sans fenêtre, pour les aperçus.
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Documents;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Shapes;
using System.Windows.Threading;

namespace Hnh
{
    // Tout ce que la fenêtre sait à un instant donné.
    sealed class Etat
    {
        public ReglagesAppli Reglages = new ReglagesAppli();
        public string Racine = "";                 // le dossier d'installation ; « » : aucun
        public bool InstallationPresente;
        public bool DepuisLaSource;                // le launcher tourne depuis une source
        public string DossierSource = "";            // un dossier, ou « hnh://PC:port » (un PC de la maison)
        public ISourceFichiers Source;
        public bool SourceJoignable;
        public string SourceRaison = "";
        public Manifeste M;
        public string ManifesteErreur = "";
        public Comparaison Comp;                   // installation comparée à la source
        public CacheEmpreintes Cache;
        public MajProposee Maj;
        public Diagnostic Diag;
        public DernierPlantage Plantage;
        public List<ProblemeConnu> Problemes = new List<ProblemeConnu>();
        public EtatPont Pont;
        public Comparaison Verification;
        public BilanCopie Reparation;
        public ResultatRapport DernierRapport;
        public BilanPreparation DerniereSource;
        public string Prereglage = "";
        public bool PrereglageChoisi;
        public bool PleinEcran = true, CompteurFps = true, DiagCarte;
        public List<string> DernierePartie = new List<string>();
        public bool Occupe;
        public bool CopieEnCours;
        public bool JeuLance;
        public string NomOperation = "";
        public Suivi Suivi;
        public CancellationTokenSource Arret;
        public int Assistant;                      // 0 : pas d'assistant ; 1 à 7 : l'étape
        public string AssistantDossier = "";
        public string AssistantPlace = "";
        public bool AssistantPlaceSuffit;
        public string AssistantResultat = "";
        public string DossierSourceAPreparer = "";
        public string EtiquetteJeu = "";
        public bool RelireSource = true;
        public string DossierRapport = "";
        public bool Charge;                        // le premier tour d'horizon est fini
        // Le partage des mises à jour avec les autres PC de la maison.
        public ServeurPartage Partage;             // non null : ce PC partage
        public string PartageErreur = "";
        public List<PcPartage> PcTrouves;          // null : pas encore cherché
        public string PcChoisi = "", PcChoisiIp = "", PcSaisi = "";
        public string CodeSaisi = "";
        // Le jeu sous VODKA (Vodka.cs) : les paquets de l'installation et la base choisie.
        public EtatVodka Vodka = new EtatVodka();
    }

    sealed partial class VuePrincipale : Grid
    {
        // (Pour le journal, et pour le nombre de pages. Ce que la fenetre montre vient de NomPage.)
        public static readonly string[] NomsPages = { "Jouer", "Mises à jour", "Mes parties", "Diagnostic", "Version du jeu", "Image", "Rapport", "Journal", "Sauvegardes", "Options avancées", "Performance Hunter", "Mods", "Commandes", "Paramètres", "Aide", "Plus de choix", "À savoir", "HNH Club", "Créer", "Rejoindre", "Reprendre", "Personnage", "Amis", "Mods et profils", "Réglages du Club" };
        const int PageJournalNo = 7;                // (la page « Journal », la dernière)

        public readonly Etat E = new Etat();
        public Window Fenetre;                      // null : aperçu sans fenêtre
        public int Page;
        public readonly Ambiance Ambiance = new Ambiance();      // tout ce qui bouge
        public readonly Decor Decor = new Decor();   // la nuit et ses étoiles, derrière tout
        readonly RadioButton[] onglets = new RadioButton[NomsPages.Length];
        readonly ScrollViewer defilement = new ScrollViewer { VerticalScrollBarVisibility = ScrollBarVisibility.Auto, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled, Focusable = false };
        readonly StackPanel contenu = new StackPanel { Margin = new Thickness(30, 0, 30, 24) };
        readonly Border bandeau = new Border { Visibility = Visibility.Collapsed, Padding = new Thickness(16, 10, 10, 10), Margin = new Thickness(30, 16, 30, 0), CornerRadius = new CornerRadius(12), BorderThickness = new Thickness(1) };
        readonly Border iconeBandeau = new Border { Margin = new Thickness(0, 0, 12, 0), VerticalAlignment = VerticalAlignment.Center };
        readonly TextBlock texteBandeau = Ui.Txt("", 14.5);
        readonly Border activite = new Border { Visibility = Visibility.Collapsed, Padding = new Thickness(30, 12, 30, 12), BorderThickness = new Thickness(0, 1, 0, 0) };
        readonly TextBlock activiteTitre = Ui.Txt("", 14.5, "Texte", true);
        readonly TextBlock activiteDetail = Ui.Txt("", 14, "Doux");
        readonly ProgressBar activiteBarre = new ProgressBar { Minimum = 0, Maximum = 1000, Margin = new Thickness(0, 8, 0, 6) };
        readonly Button activiteArret;
        readonly Grid voile = new Grid { Visibility = Visibility.Collapsed };
        readonly TextBlock piedNav = Ui.Txt("", 13, "Doux");
        readonly Grid haloJouer = Ui.HaloJouer();
        readonly TranslateTransform glisseReflet = new TranslateTransform(-0.65, 0);
        readonly DispatcherTimer minuteur;
        TaskCompletionSource<bool> question;
        Button questionOui, questionNon;
        readonly Button fermerBandeau;
        bool journalARafraichir;
        bool apparition;                            // la page se dessine parce qu'on vient d'y arriver

        // (Le constructeur est dans Cadre.cs.)

        // ---------- Pages ----------

        public void Aller(int page)
        {
            Page = page;
            FermerMenu();
            Cocher(page);
            Montrer();
        }

        // On vient d'arriver sur une page (ou sur une étape de l'assistant) : elle se dessine,
        // remonte en haut et apparaît en fondu, en glissant de quelques points.
        void Montrer()
        {
            Reparaitre();
            defilement.ScrollToTop();
            if (pageAccueil == null) Ambiance.Entree(contenu, 0, 10, 210);
        }

        // Redessine la page comme si on venait d'y arriver : ses animations d'un instant sont
        // rejouées (les lignes du diagnostic en cascade, la coche d'une étape finie).
        void Reparaitre()
        {
            apparition = true;
            try { Rafraichir(); }
            finally { apparition = false; }
        }

        // Redessine la page affichée d'après l'état. (Pas de liaisons : l'état change peu souvent.)
        public void Rafraichir()
        {
            string choisi = AuClavier();
            contenu.Children.Clear();
            bool assistant = E.Assistant > 0;
            ActiverNavigation();
            jeuVu = LancementVodka.VodkaTourne();
            ActualiserBoutonMaj();
            pageAccueil = null;
            piedNav.Text = E.InstallationPresente ? L("Version du jeu : ", "Game version: ") + NomVersion : L("Le jeu n’est pas installé.", "The game is not installed.");
            FrameworkElement p;
            try
            {
                if (unClic != null && Page != PageJournalNo) p = PageUnClic();
                else if (assistant && Page != PageJournalNo) p = PageAssistant();
                else if (versionAttendue && Array.IndexOf(PagesVersion, Page) >= 0) p = PageVersionAttendue();
                else if (Page == PageTelechargementNo) p = PageSauvegardes();
                else
                    switch (Page)
                    {
                        // (Sous VODKA, Accueil, Lancement et Réglages du jeu ont leurs pages : PagesVodka.cs.)
                        case 0: p = ModeVodka && E.InstallationPresente ? PageJouer() : PageGptProfils(); break;
                        case 1: p = PageGptUpdate(); break;
                        case 2: p = PageParties(); break;
                        case 10: p = PageHunter(); break;
                        case 11: p = PageMods(); break;
                        case 3: p = PageDiagnostic(); break;
                        case 4: p = PageVersions(); break;
                        case 5: p = EnEssai && selection == MoteurTest.V1943R4 ? PageImage() : EnEssai ? PageImageAutre(Page191(false)) : ModeVodka && E.InstallationPresente ? PageImageAutre(PageReglagesVodka()) : PageGptProfils(); break;
                        case 6: p = PageRapport(); break;
                        case 9: p = EnEssai ? Page191(false) : ModeVodka && E.InstallationPresente ? CataloguePage() : PageGptProfils(); break;
                        case PageCommandesNo: p = PageCommandes(); break;
                        case PageParametresNo: p = PageParametres(); break;
                        case PageAideNo: p = PageAide(); break;
                        case PageOnlineNo: case PageCreerNo: case PageRejoindreNo: case PageReprendreNo: case PagePersoNo: case PageAmisNo: case PageProfilsNo: case PageReglagesClubNo: p = PageOnline(); break;
                        case PagePlusieursNo: p = PagePlusieurs(); break;
                        case PageAvisNo: p = PageAvis(); break;
                        default: p = PageJournal(); break;
                    }
            }
            catch (Exception e)
            {
                Journal.Erreur("Affichage de la page « " + NomsPages[Page] + " »", e);
                p = Ui.Pile(Ui.Titre(NomPage(Page)), Ui.Carte(Ui.Txt(L("Cette page n’a pas pu s’afficher : ", "This page could not be shown: ") + e.Message, 14.5, "Mauvais"), Ui.Note(L("Le détail est dans le journal.", "The details are in the launcher log."))));
            }
            if (Parents.ContainsKey(Page) && unClic == null && !assistant) contenu.Children.Add(Retour(Page));
            if (p != pageAccueil) contenu.Children.Add(p);
            Poser(p);
            if(apparition && p is StackPanel && p != pageAccueil) {
                var parts=((StackPanel)p).Children.OfType<FrameworkElement>().Take(6).ToList();
                if(parts.Count>1)Ambiance.Cascade(parts,38,235);
            }
            marque = Marque(jeuVu);
            Reprendre(choisi);
            Guetter();
        }

        // ---------- Message en haut de page ----------

        public void Dire(string message, string couleur = "Accent", string journal = null)
        {
            if (string.IsNullOrEmpty(message)) { bandeau.Visibility = Visibility.Collapsed; return; }
            texteBandeau.Text = message;
            // (L'état se lit à la couleur du bord, et au dessin : coche, triangle, croix, anneau.)
            FrameworkElement icone = Ui.Icone(couleur, 22);
            iconeBandeau.Child = icone;
            bandeau.BorderBrush = Ui.B(couleur);
            bandeau.Background = Ui.B("CarteDense");
            bandeau.Visibility = Visibility.Visible;
            Ambiance.Entree(bandeau, 0, -8, 200);
            if (couleur == "Bon") Ambiance.Tracer(icone.Tag as Shape, Ui.LongueurCoche);
            Journal.Info("Affiché : " + (journal ?? message));
        }

        // ---------- Question de confirmation, dans la fenêtre ----------

        public Task<bool> Demander(string titre, string texte, string oui, string non = "Annuler", bool danger = false)
        {
            FermerMenu();
            if (question != null) Repondre(false);
            question = new TaskCompletionSource<bool>();
            questionOui = Ui.Bouton(oui, () => Repondre(true), danger ? "Danger" : "Principal");
            questionNon = Ui.Bouton(non, () => Repondre(false));
            questionOui.IsDefault = true;
            questionNon.IsCancel = true;
            TextBlock t = Ui.Txt(texte, 15);
            t.Margin = new Thickness(0, 8, 0, 20);
            var carte = new Border
            {
                Background = Ui.B("CarteDense"), BorderBrush = Ui.B(danger ? "Mauvais" : "BordCarte"), BorderThickness = new Thickness(1), CornerRadius = new CornerRadius(34),
                Padding = new Thickness(36, 30, 36, 24), MaxWidth = 620, Margin = new Thickness(40), HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center,
                Child = Ui.Pile(Ui.Grand(titre, 25), t, Ui.Rangee(questionOui, questionNon))
            };
            voile.Children.Clear();
            voile.Children.Add(carte);
            voile.Visibility = Visibility.Visible;
            Ambiance.Entree(carte, 0, 10, 180);
            Journal.Info("Question : " + titre + " | " + texte);
            Dispatcher.BeginInvoke(DispatcherPriority.Input, new Action(() => { try { questionNon.Focus(); } catch { } }));
            return question.Task;
        }

        void Repondre(bool oui)
        {
            TaskCompletionSource<bool> q = question;
            question = null;
            voile.Visibility = Visibility.Collapsed;
            voile.Children.Clear();
            Journal.Info("Réponse : " + (oui ? "oui" : "non"));
            if (q != null) q.TrySetResult(oui);
            if (aRefaire) Dispatcher.BeginInvoke(DispatcherPriority.Background, new Action(Refaire));
        }

        public bool QuestionOuverte { get { return question != null; } }

        public void FermerQuestion() { if (question != null) Repondre(false); }

        // ---------- Opérations longues ----------

        // Lance un travail hors du fil de la fenêtre, avec son avancement et son bouton « Arrêter ».
        public async Task<T> Travailler<T>(string nom, bool copie, Func<Suivi, CancellationToken, T> travail, string texteArret = "Arrêter")
        {
            if (E.Occupe)
            {
                Dire("Une opération est déjà en cours : " + E.NomOperation + ". Attends sa fin ou arrête-la.", "Alerte");
                return default(T);
            }
            E.Occupe = true;
            E.NomOperation = nom;
            E.CopieEnCours = copie;
            E.Suivi = new Suivi();
            E.Suivi.Commencer(nom, 0, 0);
            E.Arret = new CancellationTokenSource();
            activiteArret.Content = texteArret;
            activiteArret.IsEnabled = true;
            activite.Visibility = Visibility.Visible;
            MajActivite();
            if(awake43)minuteur.Start();
            Rafraichir();
            Journal.Info("Début : " + nom);
            try
            {
                Suivi s = E.Suivi;
                CancellationToken jeton = E.Arret.Token;
                return await Task.Run(() => travail(s, jeton));
            }
            catch (OperationCanceledException)
            {
                Dire("Arrêté : " + nom + ". Ce qui est fait est gardé.", "Alerte");
                return default(T);
            }
            catch (Exception e)
            {
                Journal.Erreur(nom, e);
                Dire(nom + " : " + e.Message, "Mauvais");
                return default(T);
            }
            finally
            {
                Journal.Info("Fin : " + nom);
                minuteur.Stop();
                E.Occupe = false;
                E.CopieEnCours = false;
                activite.Visibility = Visibility.Collapsed;
                Rafraichir();
            }
        }

        // Met à jour le bandeau d'avancement d'après le suivi : étape, part faite, débit, temps restant.
        public void MajActivite()
        {
            Suivi s = E.Suivi;
            if (s == null) return;
            activiteTitre.Text = s.Etape.Length > 0 ? s.Etape : E.NomOperation;
            double part = s.Part;
            bool connu = s.SansOctets ? Interlocked.Read(ref s.UnitesTotal) > 0 : s.OctetsTotal > 0;
            activiteBarre.IsIndeterminate = false;
            activiteBarre.Value = connu ? part * 1000 : 0;
            var d = new List<string>();
            if (s.SansOctets)
            {
                long total = Interlocked.Read(ref s.UnitesTotal), faits = Interlocked.Read(ref s.UnitesFaites);
                if (total > 0)
                {
                    d.Add(Texte.Nombre(faits) + " sur " + Texte.Nombre(total) + " (" + (part * 100).ToString("0", Texte.Fr) + " %)");
                    if (faits > 0 && s.Secondes > 3) d.Add("reste environ " + Texte.Duree(s.Secondes * (total - faits) / faits));
                }
                else d.Add("en cours depuis " + Texte.Duree(s.Secondes));
            }
            else if (s.OctetsTotal > 0)
            {
                d.Add(Texte.Taille(s.OctetsFaits) + " sur " + Texte.Taille(s.OctetsTotal) + " (" + (part * 100).ToString("0", Texte.Fr) + " %)");
                if (s.FichiersTotal > 0) d.Add("fichier " + Math.Min(s.FichiersFaits + 1, s.FichiersTotal) + " sur " + s.FichiersTotal);
                string debit = Texte.Debit(s.Debit());
                if (debit.Length > 0) d.Add(debit);
                string reste = Texte.Duree(s.SecondesRestantes());
                if (reste.Length > 0 && s.OctetsFaits < s.OctetsTotal) d.Add("reste environ " + reste);
            }
            else d.Add("en cours depuis " + Texte.Duree(s.Secondes));
            string courant = s.Courant;
            if (courant.Length > 0) d.Add(courant.Length > 70 ? "…" + courant.Substring(courant.Length - 68) : courant);
            if (s.Detail.Length > 0) d.Add(s.Detail);
            activiteDetail.Text = string.Join("   ·   ", d);
        }

        // (Pour les aperçus : montre le bandeau d'avancement sans rien lancer.)
        public void MontrerActivite(string nom, Suivi s)
        {
            E.Occupe = true;
            E.NomOperation = nom;
            E.Suivi = s;
            activite.Visibility = Visibility.Visible;
            MajActivite();
        }

        public void CacherActivite() { E.Occupe = false; E.Suivi = null; activite.Visibility = Visibility.Collapsed; }

        public void JournalChange() { journalARafraichir = true; if (!minuteur.IsEnabled && Page == PageJournalNo) Dispatcher.BeginInvoke(new Action(() => { if (journalARafraichir && Page == PageJournalNo) { journalARafraichir = false; Rafraichir(); } })); }

        // Lance une action de bouton : rien de ce qu'elle lève ne ferme la fenêtre.
        public async void Agir(Func<Task> action)
        {
            try { await action(); }
            catch (Exception e)
            {
                Journal.Erreur("Action interrompue", e);
                Dire("Cette action n'a pas pu se faire : " + e.Message, "Mauvais");
            }
        }
    }

    // (La fenêtre est dans Fenetre130.cs.)
}
