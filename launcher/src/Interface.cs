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
        public static readonly string[] NomsPages = { "Accueil", "Mises à jour", "Performances", "Diagnostic", "Lancement", "Image et commandes", "Rapport", "Journal", "Profils et sauvegardes", "Options avancées", "Performance Hunter" };
        const int PageJournalNo = 7;                // (la page « Journal », la dernière)

        public readonly Etat E = new Etat();
        public Window Fenetre;                      // null : aperçu sans fenêtre
        public int Page;
        public readonly Ambiance Ambiance = new Ambiance();      // tout ce qui bouge
        public readonly Decor Decor = new Decor(Ui.LargeurNav);   // le coucher de soleil, derrière tout
        readonly RadioButton[] onglets = new RadioButton[NomsPages.Length];
        readonly ScrollViewer defilement = new ScrollViewer { VerticalScrollBarVisibility = ScrollBarVisibility.Auto, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled, Focusable = false };
        readonly StackPanel contenu = new StackPanel { Margin = new Thickness(30, 0, 30, 24) };
        readonly Border bandeau = new Border { Visibility = Visibility.Collapsed, Padding = new Thickness(16, 10, 10, 10), Margin = new Thickness(30, 16, 30, 0), CornerRadius = new CornerRadius(12), BorderThickness = new Thickness(1) };
        readonly Border iconeBandeau = new Border { Margin = new Thickness(0, 0, 12, 0), VerticalAlignment = VerticalAlignment.Top };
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
        bool journalARafraichir;
        bool apparition;                            // la page se dessine parce qu'on vient d'y arriver

        public VuePrincipale()
        {
            Resources = Ui.Theme;
            Background = Ui.B("Fond");
            TextElement.SetFontFamily(this, Ui.Police);
            TextElement.SetFontSize(this, 14);
            TextElement.SetForeground(this, Ui.B("Texte"));
            UseLayoutRounding = true;
            SnapsToDevicePixels = true;
            TextOptions.SetTextFormattingMode(this, TextFormattingMode.Ideal);
            ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(Ui.LargeurNav) });
            ColumnDefinitions.Add(new ColumnDefinition());

            // Le décor, derrière tout.
            Grid.SetColumnSpan(Decor, 2);
            Children.Add(Decor);

            // La colonne des pages : un volet de verre sombre.
            var nav = new DockPanel { LastChildFill = true };
            FrameworkElement tete = GptLogo().Marge(22, 24, 16, 20);
            DockPanel.SetDock(tete, Dock.Top);
            nav.Children.Add(tete);
            var animControl=AnimationsBouton();DockPanel.SetDock(animControl,Dock.Bottom);nav.Children.Add(animControl);
            var keys=LabelGpt("ALT   +   1   2   3   4    /    Accès rapide",10.5,"Doux").Marge(20,5,10,1);
            DockPanel.SetDock(keys,Dock.Bottom);nav.Children.Add(keys);
            piedNav.Margin = new Thickness(22, 8, 12, 4);
            DockPanel.SetDock(piedNav, Dock.Bottom);
            nav.Children.Add(piedNav);
            var liste = new StackPanel();
            foreach(int i in new[]{0,5,2,10,8,9,4,3,6,7,1})
            {
                if(i==0||i==9||i==3)liste.Children.Add(LabelGpt(i==0?"JOUER":i==9?"PERSONNALISER":"SYSTÈME",10.5,"Accent").Marge(23,i==0?4:15,10,6));
                int n = i;
                var o = new RadioButton { Content = NomsPages[i], Tag = i==10?Ui.IconesPages[3]:i==9?System.Windows.Media.Geometry.Parse("M3,3H7V7H3Z M11,3H15V7H11Z M3,11H7V15H3Z M11,11H15V15H11Z"):Ui.IconesPages[i==2?3:i==3?2:i], Style = Ui.S("Onglet"), GroupName = "pages", IsChecked = i == 0 };
                o.Checked += (s, e) => { if (Page != n) { Page = n; Montrer(); } };
                onglets[i] = o;
                int key=Array.IndexOf(new[]{0,5,2,8},i)+1;
                if(key>0){
                    o.ToolTip=NomsPages[i]+"    Alt + "+key;
                    System.Windows.Automation.AutomationProperties.SetAcceleratorKey(o,"Alt+"+key);
                }
                SurvolGpt(o,4);liste.Children.Add(o);
            }
            nav.Children.Add(new ScrollViewer { Content = liste, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled });
            Children.Add(new Border { Background = Ui.B("Volet"), BorderBrush = Ui.B("FiletDebout"), BorderThickness = new Thickness(0, 0, 1, 0), Child = nav });

            // La colonne du contenu : bandeau de message, page, bandeau d'avancement.
            var droite = new DockPanel { LastChildFill = true };
            Grid.SetColumn(droite, 1);
            activite.Background = Ui.B("Bande");
            activite.BorderBrush = Ui.B("Filet");
            activiteArret = Ui.Bouton("Arrêter", () => Agir(() => DemanderArret()));
            activiteArret.Margin = new Thickness(18, 0, 0, 0);
            activiteArret.VerticalAlignment = VerticalAlignment.Center;
            var blocActivite = new DockPanel { LastChildFill = true };
            DockPanel.SetDock(activiteArret, Dock.Right);
            blocActivite.Children.Add(activiteArret);
            blocActivite.Children.Add(Ui.Pile(activiteTitre, activiteBarre, activiteDetail));
            activite.Child = blocActivite;
            DockPanel.SetDock(activite, Dock.Bottom);
            droite.Children.Add(activite);
            var blocBandeau = new DockPanel { LastChildFill = true };
            Button fermer = Ui.Bouton("Fermer", () => bandeau.Visibility = Visibility.Collapsed);
            fermer.Margin = new Thickness(14, 0, 0, 0);
            fermer.VerticalAlignment = VerticalAlignment.Top;
            DockPanel.SetDock(fermer, Dock.Right);
            blocBandeau.Children.Add(fermer);
            DockPanel.SetDock(iconeBandeau, Dock.Left);
            blocBandeau.Children.Add(iconeBandeau);
            texteBandeau.VerticalAlignment = VerticalAlignment.Center;
            blocBandeau.Children.Add(texteBandeau);
            bandeau.Child = blocBandeau;
            DockPanel.SetDock(bandeau, Dock.Top);
            droite.Children.Add(bandeau);
            defilement.Content = contenu;
            droite.Children.Add(defilement);
            Children.Add(droite);

            // Le voile des questions, par-dessus tout.
            Grid.SetColumnSpan(voile, 2);
            voile.Background = Ui.B("Voile");
            Children.Add(voile);

            // Le reflet qui passe sur la barre d'avancement.
            var reflet = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 0), RelativeTransform = glisseReflet };
            reflet.GradientStops.Add(new GradientStop(Color.FromArgb(0, 255, 255, 255), 0.35));
            reflet.GradientStops.Add(new GradientStop(Color.FromArgb(165, 255, 255, 255), 0.5));
            reflet.GradientStops.Add(new GradientStop(Color.FromArgb(0, 255, 255, 255), 0.65));
            activiteBarre.Style = (Style)Ui.Theme[typeof(ProgressBar)];
            activiteBarre.ApplyTemplate();
            var placeReflet = activiteBarre.Template == null ? null : activiteBarre.Template.FindName("reflet", activiteBarre) as Border;
            if (placeReflet != null) { placeReflet.Background = reflet; placeReflet.Opacity = 0; }

            // L'ambiance : ce qui bouge dans le décor, la lueur du bouton JOUER, le reflet de la
            // barre d'avancement. Rien ne tourne tant que la fenêtre n'a pas dit qu'elle est au
            // premier plan (voir Fenetre), ni pendant que le jeu tourne.
            foreach (Decor.Mouvement m in Decor.Mouvements)
            {
                if (m.Quoi == "opacite") Ambiance.AllerRetour(m.Cible, UIElement.OpacityProperty, m.De, m.A, m.Secondes);
                else if(m.Quoi=="traversee")Ambiance.Passage(m.Cible.RenderTransform,TranslateTransform.XProperty,m.De,m.A,m.Secondes,4.0);
                else if (m.Quoi == "angle") Ambiance.AllerRetour(m.Cible.RenderTransform, RotateTransform.AngleProperty, m.De, m.A, m.Secondes);
                else Ambiance.AllerRetour(m.Cible.RenderTransform, TranslateTransform.XProperty, m.De, m.A, m.Secondes);
            }
            Ambiance.AllerRetour(haloJouer, UIElement.OpacityProperty, 0.5, 0.95, 1.25);
            Ambiance.Passage(glisseReflet, TranslateTransform.XProperty, -0.65, 0.65, 1.5, 1.1);
            Ambiance.JeuLanceDIci = () => E.JeuLance;
            // (À l'arrêt : le décor rend ses images à la carte graphique, et le reflet de la barre
            // d'avancement, qui ne passe plus, est effacé plutôt que laissé en travers.)
            Ambiance.Change += () =>
            {
                Decor.EnImages(Ambiance.EnMarche);
                if (placeReflet != null) placeReflet.Opacity = Ambiance.EnMarche ? 1 : 0;
            };

            minuteur = new DispatcherTimer(DispatcherPriority.Background) { Interval = TimeSpan.FromMilliseconds(250) };
            minuteur.Tick += (s, e) => { MajActivite(); if (journalARafraichir && Page == PageJournalNo) { journalARafraichir = false; Rafraichir(); } };
            PreviewKeyDown += (s, e) =>
            {
                // (Page « Réglages du jeu » : une commande attend sa nouvelle touche.)
                if (captureCommande != null) { CaptureClavier(e); if (e.Handled) return; }
                Keys43(e);if(e.Handled)return;
                if (voile.Visibility != Visibility.Visible || question == null) return;
                if (e.Key == Key.Escape) { e.Handled = true; Repondre(false); }
            };
            PreviewMouseDown += (s, e) => { if (captureCommande != null) CaptureSouris(e); };
        }

        // ---------- Pages ----------

        public void Aller(int page)
        {
            Page = page;
            onglets[page].IsChecked = true;
            Montrer();
        }

        // On vient d'arriver sur une page (ou sur une étape de l'assistant) : elle se dessine,
        // remonte en haut et apparaît en fondu, en glissant de quelques points.
        void Montrer()
        {
            Reparaitre();
            defilement.ScrollToTop();
            Ambiance.Entree(contenu, 0, 10, 210);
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
            contenu.Children.Clear();
            bool assistant = E.Assistant > 0;
            for (int i = 0; i < onglets.Length; i++) onglets[i].IsEnabled = !demandeMaj && (!(assistant || unClic != null) || i == PageJournalNo);
            piedNav.Text = E.InstallationPresente ? "HNH GPT "+(EnEssai?selection.Build:PaquetPublic.Moteur)+"    /    " + Gpt.ProfileName + "\nSauvegardes locales" : "Installation GPT introuvable";
            FrameworkElement p;
            try
            {
                if (unClic != null && Page != PageJournalNo) p = PageUnClic();
                else if (assistant && Page != PageJournalNo) p = PageAssistant();
                else if (Page == PageTelechargementNo) p = PageGptProfils();
                else
                    switch (Page)
                    {
                        // (Sous VODKA, Accueil, Lancement et Réglages du jeu ont leurs pages : PagesVodka.cs.)
                        case 0: p = ModeVodka && E.InstallationPresente ? PageAccueilVodka() : PageGptProfils(); break;
                        case 1: p = PageGptUpdate(); break;
                        case 2: p = PageGptPerf(); break;
                        case 10: p = PageHunter(); break;
                        case 3: p = PageDiagnostic(); break;
                        case 4: p = ModeVodka && E.InstallationPresente ? PageLancementVodka() : PageGptProfils(); break;
                        case 5: p = EnEssai ? Page191(false) : ModeVodka && E.InstallationPresente ? PageReglagesVodka() : PageGptProfils(); break;
                        case 6: p = PageRapport(); break;
                        case 9: p = EnEssai ? Page191(false) : ModeVodka && E.InstallationPresente ? CataloguePage() : PageGptProfils(); break;
                        default: p = PageJournal(); break;
                    }
            }
            catch (Exception e)
            {
                Journal.Erreur("Affichage de la page « " + NomsPages[Page] + " »", e);
                p = Ui.Pile(Ui.Titre(NomsPages[Page]), Ui.Carte(Ui.Txt("Cette page n'a pas pu s'afficher : " + e.Message, 14.5, "Mauvais"), Ui.Note("Le détail est dans le journal.")));
            }
            contenu.Children.Add(p);
            if(apparition && p is StackPanel) {
                var parts=((StackPanel)p).Children.OfType<FrameworkElement>().Take(6).ToList();
                if(parts.Count>1)Ambiance.Cascade(parts,38,235);
            }
        }

        // ---------- Message en haut de page ----------

        public void Dire(string message, string couleur = "Accent")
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
            Journal.Info("Affiché : " + message);
        }

        // ---------- Question de confirmation, dans la fenêtre ----------

        public Task<bool> Demander(string titre, string texte, string oui, string non = "Annuler", bool danger = false)
        {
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
                Background = Ui.B("CarteDense"), BorderBrush = Ui.B(danger ? "Mauvais" : "BordCarte"), BorderThickness = new Thickness(1), CornerRadius = new CornerRadius(14),
                Padding = new Thickness(28, 24, 28, 14), MaxWidth = 640, Margin = new Thickness(40), HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center,
                Child = Ui.Pile(Ui.Etroit(titre, 25), t, Ui.Rangee(questionOui, questionNon))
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

    // La vraie fenêtre : elle ne fait que porter la vue, et lui dire quand elle est au premier plan.
    sealed class Fenetre : Window
    {
        public readonly VuePrincipale Vue = new VuePrincipale();
        bool fermetureAcceptee;

        [DllImport("dwmapi.dll")]
        static extern int DwmSetWindowAttribute(IntPtr fenetre, int attribut, ref int valeur, int taille);

        public Fenetre()
        {
            Title = Appli.Nom+" · HNH FG RTX 40 · Essai";
            Background = Ui.B("Fond");
            Content = Vue;
            Vue.Fenetre = this;
            MinWidth = 900;
            MinHeight = 560;
            Rect zone = SystemParameters.WorkArea;
            Width = Math.Max(MinWidth, Math.Min(1280, zone.Width - 40));
            Height = Math.Max(MinHeight, Math.Min(800, zone.Height - 40));
            WindowStartupLocation = WindowStartupLocation.CenterScreen;
            try { Icon = System.Windows.Media.Imaging.BitmapFrame.Create(new Uri(Chemins.Exe)); } catch { }
            try
            {
                using (var i = System.Drawing.Icon.ExtractAssociatedIcon(Chemins.Exe))
                    Icon = System.Windows.Interop.Imaging.CreateBitmapSourceFromHIcon(i.Handle, Int32Rect.Empty, System.Windows.Media.Imaging.BitmapSizeOptions.FromEmptyOptions());
            }
            catch { }
            Loaded += (s, e) => Vue.Agir(() => Vue.Demarrer());

            // L'ambiance ne tourne que si la fenêtre est au premier plan : ni derrière une autre,
            // ni réduite, ni cachée. Et elle suit le réglage « Afficher les animations » de Windows.
            Activated += (s, e) => { DireOuElleEst(); if(Vue.E.Charge && !Vue.E.Occupe && Vue.Page == 0) Vue.Rafraichir(); };
            Deactivated += (s, e) => DireOuElleEst();
            StateChanged += (s, e) => DireOuElleEst();
            IsVisibleChanged += (s, e) => DireOuElleEst();
            SystemParameters.StaticPropertyChanged += (s, e) => { if (e.PropertyName == "ClientAreaAnimation") Vue.Ambiance.Evaluer(); };
        }

        void DireOuElleEst()
        {
            bool front=IsActive && IsVisible && WindowState != WindowState.Minimized;
            Vue.Focus43(front); Vue.Ambiance.Fenetre(front);
        }

        // La barre de titre de Windows prend les couleurs du décor (Windows 11 ; ailleurs, rien ne change).
        protected override void OnSourceInitialized(EventArgs e)
        {
            base.OnSourceInitialized(e);
            try { Vue.Decor.Echelle(VisualTreeHelper.GetDpi(this).DpiScaleX); } catch { }
            try
            {
                IntPtr h = new System.Windows.Interop.WindowInteropHelper(this).Handle;
                int oui = 1, fond = 0x00260A11, texte = 0x00FBEEF3;      // 0x00BBGGRR : #110A26 et #F3EEFB
                DwmSetWindowAttribute(h, 20, ref oui, 4);                 // barre de titre sombre
                DwmSetWindowAttribute(h, 35, ref fond, 4);                // sa couleur
                DwmSetWindowAttribute(h, 36, ref texte, 4);               // celle de son texte
                DwmSetWindowAttribute(h, 34, ref fond, 4);                // le bord de la fenêtre
            }
            catch { }
        }

        protected override void OnDpiChanged(DpiScale ancien, DpiScale nouveau)
        {
            base.OnDpiChanged(ancien, nouveau);
            Vue.Decor.Echelle(nouveau.DpiScaleX);
        }

        // Fermer pendant une copie : on demande, et les fichiers en cours restent reprenables.
        protected override void OnClosing(CancelEventArgs e)
        {
            base.OnClosing(e);
            // (Un autre PC qui copie depuis celui-ci par le partage : on demande aussi.)
            bool envoi = Vue.E.Partage != null && Vue.E.Partage.EnvoieQuelqueChose;
            if (fermetureAcceptee || (!Vue.E.Occupe && !envoi)) return;
            e.Cancel = true;
            if (Vue.QuestionOuverte) return;
            Vue.Agir(async () =>
            {
                string texte = Vue.E.JeuLance
                    ? "Le jeu a été lancé par le launcher. Fermer le launcher ne ferme pas le jeu, mais le résumé de la partie ne sera pas affiché."
                    : Vue.E.CopieEnCours
                        ? "Une copie est en cours (" + Vue.E.NomOperation + "). Si tu fermes, elle s'arrête proprement : les fichiers déjà copiés sont gardés, et celui en cours reprendra où il en était la prochaine fois."
                        : Vue.E.Occupe
                            ? "Une opération est en cours (" + Vue.E.NomOperation + "). Si tu fermes, elle s'arrête."
                            : "Un autre PC est en train de copier des fichiers depuis celui-ci (partage des mises à jour). Si tu fermes, sa copie s'arrête ; elle reprendra où elle en était la prochaine fois que ce PC partagera.";
                if (!await Vue.Demander("Fermer le launcher ?", texte, "Fermer quand même", "Continuer", true)) return;
                if (Vue.E.Arret != null) Vue.E.Arret.Cancel();
                // (Le temps que la copie rende la main et vide son fichier partiel sur le disque.)
                for (int i = 0; i < 50 && Vue.E.Occupe && !Vue.E.JeuLance; i++) await Task.Delay(100);
                fermetureAcceptee = true;
                Close();
            });
        }
    }
}
