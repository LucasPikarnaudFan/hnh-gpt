// HNH Launcher : tout ce qui bouge dans la fenêtre.
//
// L'ambiance (brume, palmes, étoiles, lumières de la ville, halo du bouton JOUER, reflet de la
// barre d'avancement) tient en un seul scénario, limité à 30 images par seconde. Elle ne
// tourne que si la fenêtre est au premier plan, que ni le jeu ni l'outil ne tournent et que
// Windows a ses animations activées. Dès qu'une de ces conditions manque, ses horloges sont
// retirées : plus rien n'est calculé ni redessiné, et chaque élément reste où il était. Elle
// reprend au même instant quand les conditions reviennent.
//
// Les animations d'un instant (changement de page, lignes du diagnostic, coche) suivent la
// même règle : hors de ces conditions, l'élément est simplement montré tel qu'il doit être.
// Rien ici ne travaille image par image : ce sont des horloges de WPF posées sur des
// opacités, des déplacements et des rotations.
using System;
using System.Collections.Generic;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Shapes;
using System.Windows.Threading;

namespace Hnh
{
    sealed class Ambiance
    {
        public const int ImagesParSeconde = 30;
        const double SecondesEntreDeuxRegards = 4;

        // Windows veut-il des animations, et ce PC peut-il les dessiner sans peine ? Non si
        // « Afficher les animations dans Windows » est désactivé, ni sans carte graphique.
        // (Remplaçable pendant un essai.)
        public static Func<bool> PermisesEssai;

        public static bool Permises
        {
            get
            {
                if (PermisesEssai != null) return PermisesEssai();
                try { return SystemParameters.ClientAreaAnimation && (RenderCapability.Tier >> 16) > 0; }
                catch { return false; }
            }
        }

        sealed class Piste
        {
            public DependencyObject Cible;
            public DependencyProperty Quoi;
        }

        readonly List<Piste> pistes = new List<Piste>();
        readonly Storyboard scenario = new Storyboard();
        readonly Dispatcher fil = Dispatcher.CurrentDispatcher;
        ClockGroup horloge;
        TimeSpan instant = TimeSpan.Zero;
        DispatcherTimer guet;
        bool regardEnCours;

        public Ambiance()
        {
            Timeline.SetDesiredFrameRate(scenario, ImagesParSeconde);
        }

        // Le jeu a-t-il été lancé d'ici (avant même que son programme n'apparaisse) ?
        public Func<bool> JeuLanceDIci;

        // L'ambiance vient de se mettre en marche ou de s'arrêter.
        public event Action Change;

        public bool FenetreActive { get; private set; }     // au premier plan, ni réduite ni cachée
        public bool JeuEnCours { get; private set; }        // le jeu ou l'outil tourne
        public bool EnMarche { get { return horloge != null; } }
        public bool RegardEnCours { get { return regardEnCours; } }
        public int Pistes { get { return pistes.Count; } }
        public int CadenceVoulue { get { return Timeline.GetDesiredFrameRate(scenario) ?? 0; } }

        // L'instant où en est l'ambiance (celui où elle reprendra, si elle est arrêtée).
        public TimeSpan Instant
        {
            get
            {
                if (horloge != null) { TimeSpan? t = horloge.CurrentTime; if (t.HasValue) return t.Value; }
                return instant;
            }
        }

        // L'état de l'horloge du scénario, demandé à WPF (« Stopped » : elle n'avance pas).
        public ClockState Etat { get { return horloge == null ? ClockState.Stopped : horloge.CurrentState; } }

        // Le nombre de propriétés qui portent en ce moment une horloge d'animation, demandé à WPF lui-même.
        public int Animees
        {
            get
            {
                int n = 0;
                foreach (Piste p in pistes) if (((IAnimatable)p.Cible).HasAnimatedProperties) n++;
                return n;
            }
        }

        // (Essais.) La valeur de chaque piste, telle qu'elle est en ce moment.
        public double[] Valeurs()
        {
            var v = new double[pistes.Count];
            for (int i = 0; i < v.Length; i++) v[i] = (double)pistes[i].Cible.GetValue(pistes[i].Quoi);
            return v;
        }

        // ---------- Le scénario d'ambiance ----------

        // Ajoute une piste : cette propriété ira et viendra entre deux valeurs, sans fin. Au
        // repos, elle a la valeur de départ.
        public void AllerRetour(DependencyObject cible, DependencyProperty quoi, double de, double a, double secondes)
        {
            Ajouter(cible, quoi, de, new DoubleAnimation(de, a, new Duration(TimeSpan.FromSeconds(secondes)))
            {
                AutoReverse = true, RepeatBehavior = RepeatBehavior.Forever, EasingFunction = new SineEase { EasingMode = EasingMode.EaseInOut }
            });
        }

        // Ajoute une piste : la propriété passe de « de » à « a » en « secondes », attend, puis recommence.
        public void Passage(DependencyObject cible, DependencyProperty quoi, double de, double a, double secondes, double attente)
        {
            var k = new DoubleAnimationUsingKeyFrames { Duration = new Duration(TimeSpan.FromSeconds(secondes + attente)), RepeatBehavior = RepeatBehavior.Forever };
            k.KeyFrames.Add(new DiscreteDoubleKeyFrame(de, KeyTime.FromTimeSpan(TimeSpan.Zero)));
            k.KeyFrames.Add(new EasingDoubleKeyFrame(a, KeyTime.FromTimeSpan(TimeSpan.FromSeconds(secondes)), new SineEase { EasingMode = EasingMode.EaseInOut }));
            Ajouter(cible, quoi, de, k);
        }

        void Ajouter(DependencyObject cible, DependencyProperty quoi, double repos, AnimationTimeline temps)
        {
            bool enMarche = horloge != null;
            if (enMarche) Arreter();
            cible.SetValue(quoi, repos);
            pistes.Add(new Piste { Cible = cible, Quoi = quoi });
            scenario.Children.Add(temps);
            if (enMarche) Demarrer();
        }

        // Met l'ambiance en marche ou l'arrête, selon les conditions du moment.
        public bool AnimationLocale = true;
        public void Evaluer()
        {
            bool voulue = AnimationLocale && FenetreActive && !JeuEnCours && pistes.Count > 0 && Permises;
            if (voulue && horloge == null) Demarrer();
            else if (!voulue && horloge != null) Arreter();
        }

        // Pose une horloge neuve sur chaque piste. « debut » négatif : le scénario commence
        // comme s'il tournait déjà depuis ce temps-là.
        void Poser(TimeSpan debut)
        {
            scenario.BeginTime = debut;
            horloge = (ClockGroup)scenario.CreateClock(true);
            for (int i = 0; i < pistes.Count; i++)
                ((IAnimatable)pistes[i].Cible).ApplyAnimationClock(pistes[i].Quoi, (AnimationClock)horloge.Children[i]);
        }

        // Retire les horloges : plus rien n'est calculé. « figer » : chaque élément reste où il est.
        void Retirer(bool figer)
        {
            object[] valeurs = null;
            if (figer)
            {
                valeurs = new object[pistes.Count];
                for (int i = 0; i < pistes.Count; i++) valeurs[i] = pistes[i].Cible.GetValue(pistes[i].Quoi);
            }
            ClockGroup h = horloge;
            horloge = null;
            try { h.Controller.Remove(); } catch { }
            for (int i = 0; i < pistes.Count; i++)
            {
                ((IAnimatable)pistes[i].Cible).ApplyAnimationClock(pistes[i].Quoi, null);
                if (figer) pistes[i].Cible.SetValue(pistes[i].Quoi, valeurs[i]);
            }
        }

        void Demarrer()
        {
            // (Reprise là où elle s'était arrêtée : rien ne saute.)
            Poser(TimeSpan.FromTicks(-instant.Ticks));
            if (Change != null) Change();
        }

        void Arreter()
        {
            TimeSpan? t = horloge.CurrentTime;
            if (t.HasValue) instant = t.Value;
            Retirer(true);
            if (Change != null) Change();
        }

        // (Aperçus et essais, hors écran : là, aucune horloge n'avance toute seule.) Place
        // l'ambiance à un instant donné ; sans effet si elle est arrêtée.
        public void AllerA(TimeSpan t)
        {
            instant = t;
            if (horloge == null) return;
            Retirer(false);
            Poser(TimeSpan.Zero);
            horloge.Controller.SeekAlignedToLastTick(t, TimeSeekOrigin.BeginTime);
        }

        // ---------- Les conditions ----------

        // La fenêtre vient de passer au premier plan, ou de le quitter (réduite, cachée, derrière une autre).
        public void Fenetre(bool active)
        {
            FenetreActive = active;
            if (!active)
            {
                if (guet != null) guet.Stop();
                Evaluer();
                return;
            }
            if (guet == null)
            {
                guet = new DispatcherTimer(DispatcherPriority.Background, fil) { Interval = TimeSpan.FromSeconds(SecondesEntreDeuxRegards) };
                guet.Tick += (s, e) => RegarderLeJeu();
            }
            guet.Start();
            // (D'abord savoir si le jeu tourne : l'ambiance ne démarre qu'après la réponse.)
            RegarderLeJeu();
        }

        // Le jeu (ou l'outil) vient d'être lancé d'ici, ou on vient de regarder s'il tourne.
        public void Jeu(bool enCours)
        {
            JeuEnCours = enCours || (JeuLanceDIci != null && JeuLanceDIci());
            Evaluer();
        }

        // Regarde, hors du fil de la fenêtre, si le jeu tourne. Tant que la fenêtre n'est pas au
        // premier plan, personne ne regarde : l'ambiance est de toute façon arrêtée.
        public void RegarderLeJeu()
        {
            if (regardEnCours) return;
            regardEnCours = true;
            Task.Run(() =>
            {
                bool oui = false;
                try { oui = Programmes.JeuEnCours(); } catch { }
                fil.BeginInvoke(new Action(() => { regardEnCours = false; Jeu(oui); }));
            });
        }

        // (Essais.) La même chose, tout de suite et sur ce fil.
        public void Constater(bool fenetreActive)
        {
            FenetreActive = fenetreActive;
            bool oui = false;
            try { oui = Programmes.JeuEnCours(); } catch { }
            Jeu(oui);
        }

        // ---------- Les animations d'un instant ----------

        // (Aperçus.) Les animations d'un instant sont alors jouées même sans fenêtre, et leurs
        // horloges sont gardées pour pouvoir les arrêter sur une image.
        public bool GarderTemoins { get; set; }

        sealed class Temoin
        {
            public DependencyObject Cible;
            public DependencyProperty Quoi;
            public AnimationClock Horloge;
        }

        readonly List<Temoin> temoins = new List<Temoin>();

        public int Temoins { get { return temoins.Count; } }

        public bool Ponctuelles { get { return AnimationLocale && (FenetreActive || GarderTemoins) && !JeuEnCours && Permises; } }

        void Jouer(DependencyObject cible, DependencyProperty quoi, AnimationTimeline temps)
        {
            temps.FillBehavior = FillBehavior.Stop;
            AnimationClock h = temps.CreateClock(true) as AnimationClock;
            ((IAnimatable)cible).ApplyAnimationClock(quoi, h);
            if (GarderTemoins) temoins.Add(new Temoin { Cible = cible, Quoi = quoi, Horloge = h });
        }

        // De « de » à « a » en « ms », après « retardMs » passées à « de » (la valeur est tenue
        // dès le premier instant : rien ne clignote avant le départ).
        static DoubleAnimationUsingKeyFrames Vers(double de, double a, double retardMs, double ms)
        {
            var k = new DoubleAnimationUsingKeyFrames { Duration = new Duration(TimeSpan.FromMilliseconds(retardMs + ms)) };
            k.KeyFrames.Add(new DiscreteDoubleKeyFrame(de, KeyTime.FromTimeSpan(TimeSpan.Zero)));
            if (retardMs > 0) k.KeyFrames.Add(new DiscreteDoubleKeyFrame(de, KeyTime.FromTimeSpan(TimeSpan.FromMilliseconds(retardMs))));
            k.KeyFrames.Add(new EasingDoubleKeyFrame(a, KeyTime.FromTimeSpan(TimeSpan.FromMilliseconds(retardMs + ms)), new CubicEase { EasingMode = EasingMode.EaseOut }));
            return k;
        }

        // Fait apparaître un élément : un fondu, et un léger glissement de (dx, dy) vers sa place.
        public void Entree(FrameworkElement e, double dx, double dy, double ms, double retardMs = 0)
        {
            if (e == null || !Ponctuelles) return;
            // (Vers l'opacité de l'élément au repos, même s'il est encore en train d'apparaître.)
            Jouer(e, UIElement.OpacityProperty, Vers(0, (double)e.GetAnimationBaseValue(UIElement.OpacityProperty), retardMs, ms));
            if (dx == 0 && dy == 0) return;
            var glisse = e.RenderTransform as TranslateTransform;
            if (glisse == null || glisse.IsFrozen)
            {
                // (Un élément qui a déjà une autre transformation apparaît sans glisser.)
                if (e.RenderTransform != null && e.RenderTransform != Transform.Identity) return;
                e.RenderTransform = glisse = new TranslateTransform();
            }
            if (dx != 0) Jouer(glisse, TranslateTransform.XProperty, Vers(dx, 0, retardMs, ms));
            if (dy != 0) Jouer(glisse, TranslateTransform.YProperty, Vers(dy, 0, retardMs, ms));
        }

        // Fait apparaître des lignes l'une après l'autre (les premières seulement : au-delà, ensemble).
        public void Cascade(IList<FrameworkElement> lignes, double pasMs = 28, double ms = 200)
        {
            if (lignes == null || !Ponctuelles) return;
            for (int i = 0; i < lignes.Count; i++) Entree(lignes[i], -10, 0, ms, Math.Min(i, 20) * pasMs);
        }

        // Trace un trait (une coche) comme à la main ; « longueur » est celle du trait.
        public void Tracer(Shape trait, double longueur, double ms = 380, double retardMs = 140)
        {
            if (trait == null || !Ponctuelles || trait.StrokeThickness <= 0) return;
            double pas = longueur / trait.StrokeThickness + 1.5;
            trait.StrokeDashArray = new DoubleCollection { pas, pas };
            Jouer(trait, Shape.StrokeDashOffsetProperty, Vers(pas, 0, retardMs, ms));
        }

        // (Aperçus.) Arrête sur une image les animations d'un instant en cours.
        public void TemoinsA(TimeSpan t)
        {
            foreach (Temoin k in temoins) { try { k.Horloge.Controller.SeekAlignedToLastTick(t, TimeSeekOrigin.BeginTime); } catch { } }
        }

        // (Aperçus.) Retire les animations d'un instant gardées : chaque élément reprend sa place.
        public void OublierTemoins()
        {
            foreach (Temoin k in temoins)
            {
                try { k.Horloge.Controller.Remove(); } catch { }
                ((IAnimatable)k.Cible).ApplyAnimationClock(k.Quoi, null);
            }
            temoins.Clear();
        }
    }
}
