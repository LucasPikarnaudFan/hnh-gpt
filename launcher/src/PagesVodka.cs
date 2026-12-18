// HNH Launcher : les pages sous VODKA (12 déc. 2026, tâche 16). Quand la base du jeu est un paquet
// VODKA (Vodka.cs), les pages Accueil, Lancement et Réglages du jeu montrent celles-ci ; avec le
// secours (l'ancienne base), elles restent celles d'avant. L'interrupteur « Version du jeu » est en
// haut de la page Lancement, dans les deux cas.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;

namespace Hnh
{
    sealed partial class VuePrincipale
    {
        bool ModeVodka { get { return E.Vodka != null && E.Vodka.ModeVodka; } }
        PaquetVodka PaquetActif { get { return E.Vodka != null ? E.Vodka.Actif : null; } }
        // D1 : la partie, les réglages et les touches du joueur, les mêmes pour toutes les builds VODKA.
        PaquetVodka PaquetCommun { get { return E.Vodka == null ? null : E.Vodka.Commun ?? E.Vodka.Actif; } }
        // Sur le PC du banc, chaque partie repart des réglages de départ du banc (profil Series X
        // verrouillé, pour que chaque partie se mesure pareil) : seule l'image se choisit.
        bool ReglagesDuBanc { get { return E.Vodka != null && E.Vodka.PartieMesuree(PaquetActif); } }
        bool BoutonBateau(PaquetVodka p) { return E.Vodka.PartieMesuree(p) && E.Vodka.DepartSur; }

        // ---------- L'interrupteur : la version du jeu ----------

        FrameworkElement CarteBase(bool actif)
        {
            EtatVodka ev = E.Vodka;
            var choix = new List<string[]>();
            // (1.6.1, consigne du joueur du 13 déc.) Trois noms, une ligne chacun : « HNH build », « VODKA », « Build d'avant ».
            foreach (PaquetVodka p in ev.Paquets)
            {
                BuildDuJeu bj = Vodka.BuildDe(p);
                bool deux = ev.Paquets.Count(x => Vodka.BuildDe(x) == bj) > 1;
                // (1.7.1) La version de VODKA lue dans ce paquet (Builds.LigneDe), jamais écrite en dur.
                choix.Add(new[] { p.Cle, bj.Nom + (deux ? " (" + p.Nom + ")" : ""), p.Pret ? Builds.LigneDe(p) : "incomplet : il manque " + string.Join(", ", p.Manques) });
            }
            if (ev.Secours)
                choix.Add(new[] { Vodka.Secours, Builds.Avant.Nom, Builds.Avant.Ligne.TrimEnd('.') + " (" + (ev.VersionSecours.Length > 0 ? ev.VersionSecours + ", " : "") + "outil\\victory.exe)." });
            var carte = Ui.Carte(Ui.Section("Version du jeu"));
            var c = (StackPanel)carte.Child;
            if (ev.Repli.Length > 0) c.Children.Add(Ui.Puce("Alerte", ev.Repli));
            c.Children.Add(Choix("Le jeu se lance avec", "basejeu", ev.Base, Math.Max(1, Math.Min(3, choix.Count)), actif, v => ChoisirBase(v), choix.ToArray()));
            c.Children.Add(Ui.Note(NoteBase(ev)));
            // (1.6.1) « VODKA » pas encore sur ce PC : un clic le télécharge depuis GitHub, à côté de HNH build ; une fois là, le
            // même bouton le met à jour. Jamais sur le PC du banc (MajParGitHubIci).
            if (MajParGitHubIci)
            {
                bool la = ev.Paquets.Any(x => x.Cle == "vodka-officiel");
                c.Children.Add(Ui.Note(la ? "« VODKA » est sur ce PC, à côté de HNH build. Ses mises à jour viennent de GitHub par ce bouton."
                    : "« VODKA » n'est pas encore sur ce PC : un clic le télécharge depuis GitHub, à côté de HNH build. Le jeu, les sauvegardes et les réglages des autres builds ne sont pas touchés."));
                c.Children.Add(Ui.RangeeCentree(Ui.Bouton(la ? "Mettre à jour « VODKA »" : "Télécharger « VODKA »", () => Agir(() => TelechargerAutreBuild(Builds.Vodka)), null, actif && !buildEnCours)));
            }
            return carte;
        }

        // (Revue 55, point 2.6 : sur un autre PC, ni secours, ni autre version, ni notre build.)
        internal static string NoteBase(EtatVodka ev)
        {
            var l = new List<string>();
            // (1.7.0) La version de VODKA lue dans chaque paquet (Vodka.VersionDe), plus écrite ici.
            PaquetVodka nb = ev.Paquets.FirstOrDefault(x => x.NotreBuild), pa = ev.Actif ?? ev.Paquets.FirstOrDefault();
            if (nb != null) l.Add("HNH GPT utilise " + Vodka.NomVodka(nb.VersionVodka) + " avec les réglages du lot 2.");
            else l.Add("Le jeu tourne avec " + Vodka.NomVodka(pa != null ? pa.VersionVodka : "") + ", de skuza : la base choisie le 12 déc.");
            if (ev.Paquets.Count > 1)
            {
                string commun = ev.Commun != null ? "« " + ev.Commun.Nom + " »" : "la première version";
                l.Add("Une seule partie, un seul jeu de touches et de réglages pour toutes les versions VODKA : ceux de " + commun + ", que les pages du launcher changent quelle que soit la version choisie ici.");
            }
            if (ev.Secours) l.Add("Le secours est l'ancienne version" + (ev.VersionSecours.Length > 0 ? " (" + ev.VersionSecours + ")" : "") + " : elle reste installée avec ses propres réglages, et ce choix y ramène d'un clic.");
            return string.Join(" ", l);
        }

        Task ChoisirBase(string cle)
        {
            E.Reglages.BaseJeu = cle;
            E.Reglages.Enregistrer();
            Vodka.Choisir(E.Vodka, cle);
            Journal.Info("Base du jeu choisie : " + cle);
            Dire(E.Vodka.ModeVodka ? "Le jeu se lancera avec « " + E.Vodka.Actif.Nom + " »." : "Le jeu se lancera avec le secours, l'ancienne base" + (E.Vodka.VersionSecours.Length > 0 ? " (" + E.Vodka.VersionSecours + ")" : "") + ".", "Bon");
            Rafraichir();
            return Task.FromResult(0);
        }

        // ---------- Accueil ----------

        FrameworkElement PageAccueilVodka()
        {
            PaquetVodka p = PaquetActif;
            var ini=new IniVodka(PaquetCommun.Reglages);
            bool playing=LancementVodka.VodkaTourne();
            bool pret=p.Pret && !E.Occupe && E.Charge && !playing;
            var page=Ui.Pile(HeroGpt(pret,playing));
            if(EnEssai)page.Children.Add(Profils191(pret));
            page.Children.Add(CarteCoopGpt(pret));
            if(!p.Pret)page.Children.Add(Ui.Carte(Ui.Puce("Mauvais","Installation incomplète. "+string.Join(", ",p.Manques)),
                p.ManqueVc?Ui.Bouton(InstallUnClic.BoutonVc,()=>Ouvrir(InstallUnClic.LienVcRedist)):null));
            if(E.Vodka.Repli.Length>0)page.Children.Add(Ui.Carte(Ui.Puce("Alerte",E.Vodka.Repli)));
            if(Gpt.OverlayWarning.Length>0)page.Children.Add(Ui.Carte(Ui.Puce("Alerte",Gpt.OverlayWarning)));
            if(!EnEssai && BoutonBateau(p))page.Children.Add(Ui.Bouton("Partie de mesure (bateau)",()=>Agir(()=>PartieMesure()),null,pret));
            if(!EnEssai && Gpt.Trial!="off")page.Children.Add(Ui.Carte(Ui.Puce("Alerte","Essai sur une copie de ta partie    /    "+Gpt.TrialTitle(Gpt.Trial)),
                Ui.Bouton("Revenir à ma partie",()=>{Gpt.ChooseTrial("off");Rafraichir();},null,!playing&&!E.Occupe)));
            if(!EnEssai)page.Children.Add(PanneauGpt(ini,p));
            page.Children.Add(StatistiquesGpt());
            var display=EnEssai?null:EcranGpt(ini,pret);if(display!=null)page.Children.Add(display);
            if(E.Diag!=null && (E.Diag.Nombre(Gravite.Bloque)>0 || E.Diag.Nombre(Gravite.Limite)>0))page.Children.Add(CarteResumeDiagnostic());
            page.Children.Add(Split(Ui.Puce("Bon","Copie de sécurité avant chaque partie",13),Ui.Bouton("Diagnostic   ›",()=>Aller(3))).Marge(2,0,2,0));
            if (E.DernierePartie.Count > 0) page.Children.Add(CarteDernierePartie());
            if (E.Maj != null && !MajParGitHubIci)
                page.Children.Add(Ui.Carte(
                    Ui.Section("Le launcher"),
                    Ui.Puce(E.Maj.Disponible ? "Alerte" : "Bon", E.Maj.Phrase),
                    E.Maj.Disponible ? Ui.Bouton("Mettre à jour le launcher", () => Agir(() => MettreAJourLanceur(true)), null, !E.Occupe) : null));
            return page;
        }

        static string NomImageVodka(IniVodka ini)
        {
            ImageVodka im = ini.Image();
            if (im != null) return im.Nom + " (" + im.Taille.Replace("x", " × ") + ")";
            string r = ini.Valeur("resolution") ?? "", u = ini.Valeur("upscaler") ?? "", m = ini.Valeur("upscaler_mode") ?? "";
            return "autre réglage : " + (r.Length > 0 ? r : "taille absente") + ", mise à l'échelle « " + (u.Length > 0 ? u : "?") + " », mode « " + (m.Length > 0 ? m : "?") + " »";
        }

        // ---------- Lancement ----------

        FrameworkElement PageLancementVodka()
        {
            PaquetVodka p = PaquetActif, pc = PaquetCommun;
            if(EnEssai)return Ui.Pile(Ui.Titre("Lancement"),Page191(true));
            var page = Ui.Pile(Ui.Titre("Lancement"));
            bool tourne = LancementVodka.VodkaTourne();
            page.Children.Add(CarteBase(!E.Occupe && !tourne));
            page.Children.Add(CarteImageVodka(pc, !E.Occupe && !tourne, tourne));

            var lancer = Ui.Carte(Ui.Section("Lancer"));
            var pl = (StackPanel)lancer.Child;
            if (!p.Pret) pl.Children.Add(Ui.Puce("Mauvais", "« " + p.Nom + " » n'est pas complet : il manque " + string.Join(", ", p.Manques) + "."));
            else pl.Children.Add(Ui.Puce("Bon", p.Version + ". Le jeu : " + p.DossierJeu + "."));
            pl.Children.Add(PuceProfil(p));
            FrameworkElement puceConfig = PuceConfigLancement(p);
            if (puceConfig != null) pl.Children.Add(puceConfig);
            if (tourne) pl.Children.Add(Ui.Puce("Alerte", "Le jeu tourne déjà (vodka.exe)."));
            List<string> copies = SauvegardesVodka.Copies(E.Racine, pc);
            bool partie = Directory.Exists(pc.Sauvegardes) && Directory.EnumerateFiles(pc.Sauvegardes, "*", SearchOption.AllDirectories).Any();
            bool plusieurs = E.Vodka.Paquets.Count > 1;
            pl.Children.Add(Ui.Puce(partie ? "Bon" : "Doux", partie
                ? "Ta partie est gardée sur ce PC" + (plusieurs ? ", la même pour toutes les versions VODKA" : "") + ". Copies protégées faites avant de jouer : " + (copies.Count == 0 ? "aucune pour l'instant" : copies.Count + ", la dernière " + QuandCopie(copies[0])) + "."
                : E.Vodka.PartieMesuree(p) ? "Pas encore de partie ici : le banc reprendra ta dernière partie gardée, ou partira du bateau." : "Pas encore de partie : le jeu en commencera une nouvelle."));
            bool mesuree = E.Vodka.PartieMesuree(p);
            // (Revue 55, point 2.6 : « la préparation des effets graphiques » plutôt que « la liste des pipelines ».)
            pl.Children.Add(Ui.Puce("Doux", mesuree
                ? "Sur ce PC, le banc garde la préparation des effets graphiques de chaque image : la première partie à une image jamais jouée avec cette version démarre plus lentement, une fois ; ensuite, changer d'image ne coûte plus rien."
                : "Après un changement d'image, la partie suivante démarre plus lentement, une fois : le jeu prépare de nouveau ses effets graphiques pour cette taille d'image."));
            bool pret = p.Pret && !E.Occupe && E.Charge && !tourne;
            pl.Children.Add(Ui.RangeeCentree(
                Ui.BoutonJouer("CONTINUER MA PARTIE", () => Agir(() => ContinuerPartie()), pret, haloJouer),
                BoutonBateau(p) ? Ui.Bouton("Partie de mesure (bateau)", () => Agir(() => PartieMesure()), null, pret) : null).Marge(0, 14, 0, 4));
            string comment = mesuree
                ? "« Continuer ma partie » lance le banc pour « " + p.Nom + " » et l'image choisie : ta partie reprend là où tu l'as laissée, et elle est mesurée (mémoire, carte, processeur) jusqu'à ce que tu quittes le jeu."
                : "« Continuer ma partie » lance le jeu avec l'image choisie : ta partie reprend là où tu l'as laissée." + (E.Vodka.BancJouer.Length > 0 ? " Le banc de ce PC ne connaît pas cette version : la partie n'est pas mesurée." : "");
            if (BoutonBateau(p)) comment += " « Partie de mesure (bateau) » lance le banc à partir de la partie du bateau, dans son propre dossier : ta partie n'est pas touchée.";
            else if (mesuree) comment += " La « Partie de mesure (bateau) » reviendra quand le banc jouera le bateau dans son propre dossier, sans toucher à ta partie.";
            pl.Children.Add(Ui.Note(comment));
            page.Children.Add(lancer);
            if (E.DernierePartie.Count > 0) page.Children.Add(CarteDernierePartie());
            page.Children.Add(CarteTechniqueLancement(p, pc, mesuree));
            return page;
        }

        // Le résumé de la dernière partie lancée d'ici : ce qu'ont écrit le launcher et le lancement (chemins,
        // lignes des scripts), un détail technique (revue 55, point 2.6) ; le bandeau, lui, le dit simplement.
        FrameworkElement CarteDernierePartie()
        {
            Border carte = Ui.Carte(Ui.Section("Dernière partie lancée d'ici (détail technique)"), MonoLigne(string.Join("\n", E.DernierePartie)));
            carte.Tag = "technique";
            return carte;
        }

        // « 20261212-213000-avant-partie » : « le 12 déc. 2026 à 21h30 ».
        static string QuandCopie(string dossier)
        {
            string n = Path.GetFileName(dossier) ?? "";
            DateTime d;
            if (n.Length >= 15 && DateTime.TryParseExact(n.Substring(0, 15), "yyyyMMdd-HHmmss", CultureInfo.InvariantCulture, DateTimeStyles.None, out d))
                return "le " + d.ToString("d MMM yyyy 'à' H'h'mm", Texte.Fr);
            return "(" + n + ")";
        }

        // L'encadré « Technique » de la page Lancement (revue 55, point 2.6 : les chemins, les commandes et les
        // mots de l'équipe y restent, hors des phrases lues sur les autres PC). « Tag » : technique (les aperçus
        // ne cherchent pas les mots techniques dedans).
        FrameworkElement CarteTechniqueLancement(PaquetVodka p, PaquetVodka pc, bool mesuree)
        {
            var l = new List<string>();
            try { l.Add("Commande de « Continuer ma partie » : " + LancementVodka.Partie(E.Vodka, p, new IniVodka(pc.Reglages).Image(), ImageAuLancement(new IniVodka(pc.Reglages)), false).Texte); }
            catch (Exception x) { l.Add("Commande de « Continuer ma partie » : impossible (" + x.Message + ")"); }
            string console = p.Console(), consolePc;
            string filsPc = InstallUnClic.ProfilPc.Lire(p.Dossier, out consolePc);
            l.Add("Lanceur : " + p.Lanceur + " ; profil configuré : " + (console.Length > 0 ? console : "inconnue") + (filsPc != null || consolePc != null ? " ; " + InstallUnClic.ProfilPc.NomFichier + " : console " + (consolePc ?? "absente") + ", " + (filsPc ?? "?") + " fils de rendu (" + (p.PlacementHnh() ? "pas passés : ce paquet pose LARP_HNH_PLACEMENT = '1', le jeu compte ses fils d'après le processeur" : "les fils passent par -Reglages") + " ; la valeur console du fichier est une recommandation)" : ""));
            l.Add("Partie : " + pc.Sauvegardes + " ; options du jeu : " + pc.Options + " ; copies protégées : " + SauvegardesVodka.Racine(E.Racine, pc));
            l.Add("Réglages : " + pc.Reglages + " (lignes resolution, upscaler et upscaler_mode) ; touches : " + pc.Touches);
            string dernier = Path.GetFileName(p.Manifeste);
            l.Add("Effets graphiques préparés (pipelines) : " + (mesuree && !p.ManifestesV2 ? "un manifeste par image, gardé par le banc (jouer.ps1)"
                : p.ManifestesV2 ? "VODKA " + p.VersionVodka + " en garde jusqu'à 8, " + Vodka.PrefixeManifesteV2 + "<identité>.bin dans " + p.Blobs
                    + (dernier.StartsWith(Vodka.PrefixeManifesteV2, StringComparison.Ordinal) ? " (le plus récent : " + dernier + ")" : " (aucun encore : le premier se fait à la première partie)")
                : p.Manifeste + " (un seul : celui de la dernière taille d'image lancée)"));
            if (E.Vodka.BancJouer.Length > 0) l.Add("Banc : " + E.Vodka.BancJouer);
            l.Add(LigneTechniqueConfig());
            return CarteTechnique(l);
        }

        FrameworkElement CarteTechnique(List<string> lignes)
        {
            Border carte = Ui.Carte(Ui.Section("Technique"), MonoLigne(string.Join("\n", lignes)));
            carte.Tag = "technique";
            return carte;
        }

        // C7. Afficher séparément le profil prévu, celui du journal et le conseil matériel.
        FrameworkElement PuceProfil(PaquetVodka p)
        {
            string console = p.Console();
            string conseil = E.Diag != null ? E.Diag.Prereglage : "";
            string materiel = "";
            double carte = ImageVodka.MemoireCarteGo(E.Diag);
            if (carte > 0) materiel = " (carte de " + carte.ToString("0", Texte.Fr) + " Go" + (E.Diag.RamInstallee > 0 ? ", " + (E.Diag.RamInstallee / 1073741824.0).ToString("0", Texte.Fr) + " Go de RAM" : "") + ")";
            string observe = ProfilConsole.Observe(p.JournalJeu);
            string texte = "Profil de lancement " + ProfilConsole.Nom(console) + ".";
            if (observe.Length > 0) texte += " Le dernier lancement indique " + ProfilConsole.Nom(observe) + ".";
            if (!string.IsNullOrEmpty(conseil) && conseil != console)
                texte += " Pour ce PC" + materiel + ", le réglage conseillé est « " + Diagnostic.NomPrereglage(conseil) + " ».";
            bool alerte = console.Length == 0 || (observe.Length > 0 && observe != console)
                || (!string.IsNullOrEmpty(conseil) && conseil != console);
            return Ui.Puce(alerte ? "Alerte" : "Bon", texte);
        }

        // ---------- L'image (Lancement et Réglages du jeu) ----------

        // « p » : le paquet commun (D1), dont le settings.ini sert à toutes les builds VODKA.
        FrameworkElement CarteImageVodka(PaquetVodka p, bool actif, bool tourne)
        {
            var ini = new IniVodka(p.Reglages);
            ImageVodka im = ini.Image();
            // (1.7.1) Sur le PC du banc, les quatre images que connaît le banc ; ailleurs, les cinq (avec le 2K DLSS Équilibré),
            // et celle de la config de ce PC est marquée.
            ImageVodka[] offertes = ReglagesDuBanc ? ImageVodka.DuBanc : ImageVodka.Toutes;
            ConfigPc cfg = ConfigIci();
            ImageVodka conseillee = cfg != null && !E.Vodka.PcDuBanc ? cfg.Image : null;
            var carte = Ui.Carte(Ui.Section("Image"));
            var c = (StackPanel)carte.Child;
            if (ini.Erreur.Length > 0) c.Children.Add(Ui.Puce("Mauvais", "Le fichier des réglages du jeu n'a pas pu être lu : " + ini.Erreur));
            if (!ini.Existe) c.Children.Add(Ui.Puce("Doux", "Pas encore de réglages du jeu sur ce PC : ils seront faits au premier choix, ou au premier lancement, avec ceux de départ (" + ImageDeDepart().Nom + ", génération d'images coupée, textures complètes)."));
            else if (im == null || !offertes.Contains(im)) c.Children.Add(Ui.Puce("Alerte", "En service : " + NomImageVodka(ini) + " (pas une des images proposées ici)" + (ReglagesDuBanc ? " ; au lancement, le banc mettra le 2K DLSS Qualité." : ".")));
            if (tourne) c.Children.Add(Ui.Puce("Alerte", "Le jeu tourne : l'image se change jeu fermé (la taille ne compte qu'au lancement)."));
            var choix = offertes.Select(i => new[] { i.Cle, i.Nom, i.Taille.Replace("x", " × ") + ", scène calculée " + i.Scene + (i == conseillee ? " ; conseillée pour ce PC" : "") }).ToArray();
            c.Children.Add(Choix("Taille de l'image et DLSS", "imagevodka", im != null && offertes.Contains(im) ? im.Cle : "", 2, actif, v => ChoisirImageVodka(v), choix));
            if (im != null) c.Children.Add(Ui.Note(im.Phrase));
            c.Children.Add(Ui.Note("Les cinq premiers modes conservent une sortie en 2560 × 1440. Les dimensions internes sont indicatives."));
            c.Children.Add(Ui.Note("Le choix compte au prochain lancement ; le menu F10 du jeu lit et écrit les mêmes réglages." + (ReglagesDuBanc ? " Au lancement, le banc reçoit cette image et l'écrit lui-même." : "")));
            return carte;
        }

        Task ChoisirImageVodka(string cle)
        {
            PaquetVodka p = PaquetCommun;
            ImageVodka i = ImageVodka.De(cle);
            if (p == null || i == null) return Task.FromResult(0);
            if (LancementVodka.VodkaTourne()) { Dire("Le jeu tourne : l'image se change jeu fermé.", "Alerte"); return Task.FromResult(0); }
            try
            {
                var ini = new IniVodka(p.Reglages);
                if (ini.Erreur.Length > 0) throw new IOException(ini.Erreur);
                if (ini.PoserImage(i) || !ini.Existe) ini.Ecrire();
                // (1.7.1) Le choix du joueur passe avant l'image de la config : elle ne sera plus posée par-dessus.
                ConfigPc cfg = ConfigIci();
                if (!E.Vodka.PcDuBanc && cfg != null && cfg.Image != null && E.Reglages.ConfigImagePosee != cfg.Marque) { E.Reglages.ConfigImagePosee = cfg.Marque; E.Reglages.Enregistrer(); }
                Journal.Info("Image VODKA : " + i.Nom + " (" + i.Taille + ", " + i.Mode + ") dans " + p.Reglages);
                Dire("Image : " + i.Nom + ". Elle compte au prochain lancement.", "Bon");
            }
            catch (Exception e) { Journal.Erreur("Image VODKA non écrite", e); Dire("L'image n'a pas pu être écrite : " + e.Message, "Mauvais"); }
            Rafraichir();
            return Task.FromResult(0);
        }

        // ---------- Réglages du jeu ----------

        FrameworkElement PageReglagesVodka()
        {
            PaquetVodka p = PaquetCommun;
            var page = Ui.Pile(Ui.Titre("Réglages du jeu"));
            bool tourne = LancementVodka.VodkaTourne();

            page.Children.Add(Ui.Carte(Split(Ui.Pile(Ui.Section("Préréglages rapides"),Ui.Note("Pour choisir chaque réglage séparément, ouvre le catalogue.")),Ui.Bouton("Tous les choix   ›",()=>Aller(9)))));
            var adaptation=CarteAdaptation(p,!E.Occupe && !tourne);
            if(adaptation!=null)page.Children.Add(adaptation);
            page.Children.Add(CarteReactivite(p, !E.Occupe && !tourne));
            page.Children.Add(CarteImageVodka(p, !E.Occupe && !tourne, tourne));
            page.Children.Add(CarteCompteur(!E.Occupe && !tourne));
            page.Children.Add(CarteFluiditeVodka(p, !E.Occupe && !tourne && !ReglagesDuBanc, tourne));
            page.Children.Add(CarteConfigPc(!E.Occupe && !tourne, tourne));
            page.Children.Add(CarteSourisVodka(p));
            page.Children.Add(CarteTouchesVodka(p));
            page.Children.Add(CarteMenuEnJeu());
            var t = new List<string> { "Réglages du jeu : " + p.Reglages + " (l'image : lignes resolution, upscaler et upscaler_mode)", "Touches et souris : " + p.Touches };
            if (ReglagesDuBanc) t.Add("Au lancement, le banc reçoit l'image (-Image) et remet ses réglages de départ (depart\\settings-vodka.ini) ; les touches ne sont pas remises.");
            t.Add(LigneTechniqueConfig());
            page.Children.Add(CarteTechnique(t));
            return page;
        }

        // La phrase du haut de « Réglages du jeu » (revue 55, remarque 3.5 : sur le PC du banc, ce qui est
        // changé par F10 ne vaut que pour la partie en cours, sauf l'image et les touches).
        string PhraseReglages(PaquetVodka p)
        {
            string tete = E.Vodka.Paquets.Count > 1 ? "Version lancée : " + PaquetActif.Nom + ". Un seul fichier de réglages et un seul de touches pour toutes les versions VODKA (ceux de « " + p.Nom + " »). " : "";
            string f10 = ReglagesDuBanc
                ? "Ce que tu changes ici, le menu F10 du jeu le montre. Dans le menu F10, les touches changées restent ; les réglages de l'image ne valent que pour la partie en cours : le banc remet les siens à chaque partie, avec l'image choisie au lancement."
                : "Ce que tu changes ici, le menu F10 du jeu le montre, et l'inverse.";
            return tete + f10 + " Chaque PC garde ses propres réglages.";
        }

        // ---------- (1.7.1) Ce PC : sa config, ses préréglages, le retour aux réglages d'origine ----------

        // La config de ce PC (ConfigPc ; null : pas encore lue).
        ConfigPc ConfigIci()
        {
            if (E.Vodka == null) return null;
            if (E.Vodka.Config == null && E.Diag != null) E.Vodka.Config = ConfigPc.De(E.Diag);
            return E.Vodka.Config;
        }

        // Au lancement : la config lue au démarrage, sinon maintenant (la carte par DXGI et la RAM seulement).
        ConfigPc ConfigPourLancer()
        {
            if (E.Vodka == null) return null;
            if (E.Vodka.Config == null)
            {
                try { E.Vodka.Config = ConfigPc.De(E.Diag ?? Diagnostiquer.Materiel()); }
                catch (Exception x) { Journal.Erreur("Config de ce PC non lue", x); }
            }
            E.Vodka.PrereglagesCoupes = !E.Reglages.ConfigAuto;
            return E.Vodka.Config;
        }

        // L'image du settings.ini que fait le premier lancement sans banc : celle de la config de ce PC, sinon celle de départ.
        ImageVodka ImageDeDepart()
        {
            ConfigPc c = ConfigIci();
            return E.Vodka != null && !E.Vodka.PcDuBanc && E.Reglages.ConfigAuto && c != null && c.Image != null ? c.Image : ImageVodka.De(ImageVodka.ParDefaut);
        }

        static string CleDeMarque(string marque)
        {
            int i = (marque ?? "").IndexOf(':');
            return i >= 0 ? marque.Substring(i + 1) : "";
        }

        FrameworkElement CarteConfigPc(bool actif, bool tourne)
        {
            ConfigPc cfg = ConfigIci();
            var carte = Ui.Carte(Ui.Section("Ce PC"));
            var c = (StackPanel)carte.Child;
            if (cfg == null) { c.Children.Add(Ui.Puce("Doux", "Le matériel de ce PC n'est pas encore lu : sa config s'affiche à la fin du tour d'horizon.")); return carte; }
            c.Children.Add(Ui.Puce(cfg.Connue ? "Bon" : "Alerte", "Config de ce PC : " + cfg.Phrase()));
            c.Children.Add(Ui.Note("Matériel lu : " + cfg.Materiel() + (cfg.Processeur.Length > 0 ? " ; processeur " + cfg.Processeur + " (montré, pas compté)" : "") + "."));
            if (E.Vodka.PcDuBanc)
            {
                c.Children.Add(Ui.Puce("Doux", "Sur ce PC, celui du banc, rien de la config n'est appliqué : chaque partie garde les réglages du banc (profil verrouillé), pour que chaque mesure se compare à la précédente. L'image se choisit plus bas."));
                return carte;
            }
            bool coupes = !E.Reglages.ConfigAuto;
            List<string> noms = cfg.NomsPrereglages();
            if (coupes)
                c.Children.Add(Ui.Puce("Alerte", "Réglages d'origine : HNH build se lance sans les préréglages de ce PC" + (cfg.Image != null ? ", et le launcher ne pose plus l'image de la config" : "") + "."));
            else if (noms.Count > 0)
            {
                var quoi = new List<string>();
                if (cfg.Carte12Go) quoi.Add("« carte 12 Go » : plus de place libre dans la mémoire de la carte, comme VODKA le fait lui-même sur les plus petites cartes");
                if (cfg.Pc16Go) quoi.Add("« PC 16 Go » : un peu plus de RAM libre pendant la partie");
                c.Children.Add(Ui.Puce("Bon", "Préréglages passés à HNH build : " + string.Join(" ; ", quoi) + "."));
            }
            else c.Children.Add(Ui.Puce("Doux", cfg.Connue ? "Aucun préréglage : ce PC n'en a pas besoin." : "Aucun préréglage : la config de ce PC n'est pas connue."));
            if (cfg.Image != null && !coupes)
                c.Children.Add(Ui.Note("L'image de la config (" + cfg.Image.Nom + ") est posée une seule fois par le launcher ; ensuite, l'image reste ton choix, à chaque partie. « VODKA » se lance toujours tel que son auteur le publie, sans préréglage."));
            if (coupes)
                c.Children.Add(Ui.RangeeCentree(Ui.Bouton("Remettre les réglages conseillés", () => Agir(() => RemettreReglagesConseilles()), null, actif)));
            else if (noms.Count > 0 || cfg.Image != null)
                c.Children.Add(Ui.RangeeCentree(Ui.Bouton("Revenir aux réglages d'origine", () => Agir(() => RevenirReglagesOrigine()), null, actif)));
            if (tourne) c.Children.Add(Ui.Puce("Alerte", "Le jeu tourne : ces réglages se changent jeu fermé."));
            return carte;
        }

        // Une ligne dans la carte « Lancer » des autres PC (rien sur le PC du banc).
        FrameworkElement PuceConfigLancement(PaquetVodka p)
        {
            ConfigPc cfg = ConfigIci();
            if (cfg == null || E.Vodka.PcDuBanc) return null;
            List<string> pre = E.Vodka.Prereglages(p);
            string t = "Config de ce PC : " + cfg.NomNiveau + (cfg.Image != null ? " (" + cfg.Image.Nom + ")" : "");
            if (pre.Count > 0) t += " ; préréglages passés au jeu : " + string.Join(" et ", cfg.NomsPrereglages());
            else if (!E.Reglages.ConfigAuto) t += " ; réglages d'origine, sans préréglage";
            else if (Vodka.BuildDe(p) == Builds.Vodka && cfg.Variables.Count > 0) t += " ; « VODKA » se lance sans préréglage, tel que son auteur le publie";
            return Ui.Puce("Doux", t + ". Le détail est dans « Réglages du jeu ».");
        }

        string LigneTechniqueConfig()
        {
            ConfigPc cfg = ConfigIci();
            if (cfg == null) return "Config de ce PC : pas encore lue (ConfigPc : DXGI et GlobalMemoryStatusEx).";
            string t = "Config de ce PC (ConfigPc ; configs.md paragraphe 4, K4.md paragraphes 2 et 3) : " + cfg.Niveau + ", image " + (cfg.CleImage.Length > 0 ? cfg.CleImage : "aucune") + ", mode_ram " + cfg.ModeRam
                + " ; carte « " + cfg.Carte + " », " + cfg.MemoireCarte.ToString(CultureInfo.InvariantCulture) + " octets (" + (cfg.OrigineMemoire.Length > 0 ? cfg.OrigineMemoire : "inconnue") + "), indice " + (cfg.Indice.HasValue ? cfg.Indice.Value.ToString(CultureInfo.InvariantCulture) : "inconnu")
                + " ; RAM " + cfg.Ram.ToString(CultureInfo.InvariantCulture) + " octets (ullTotalPhys) ; variables : " + (cfg.Variables.Count > 0 ? string.Join(", ", cfg.Variables) : "aucune");
            if (E.Vodka.PcDuBanc) return t + " ; PC du banc : rien n'est appliqué ni écrit (pas de " + InstallUnClic.ProfilPc.NomFichier + ")";
            return t + " ; passées à HNH build : " + (E.Reglages.ConfigAuto ? "oui" : "non (réglages d'origine)") + " ; image de la config posée : " + (E.Reglages.ConfigImagePosee.Length > 0 ? E.Reglages.ConfigImagePosee : "pas encore");
        }

        // « Revenir aux réglages d'origine » : plus de préréglage passé au jeu, et l'image d'avant remise si le launcher avait
        // posé celle de la config et qu'elle n'a pas changé depuis (sinon, l'image choisie depuis reste).
        Task RevenirReglagesOrigine()
        {
            if (E.Vodka == null || E.Vodka.PcDuBanc) return Task.FromResult(0);
            if (LancementVodka.VodkaTourne()) { Dire("Le jeu tourne : ces réglages se changent jeu fermé.", "Alerte"); return Task.FromResult(0); }
            var dit = new List<string> { "HNH build se lance sans les préréglages de ce PC" };
            try
            {
                ImageVodka posee = ImageVodka.De(CleDeMarque(E.Reglages.ConfigImagePosee));
                PaquetVodka pc = PaquetCommun;
                if (posee != null && pc != null)
                {
                    var ini = new IniVodka(pc.Reglages);
                    if (ini.Erreur.Length > 0) throw new IOException(ini.Erreur);
                    if (ini.Existe && ini.Image() == posee)
                    {
                        ConfigPc.RemettreLignes(ini, E.Reglages.ImageAvantConfig);
                        ini.Ecrire();
                        dit.Add("image remise comme avant : " + NomImageVodka(ini));
                    }
                    else if (ini.Existe) dit.Add("l'image reste celle que tu as choisie : " + NomImageVodka(ini));
                }
            }
            catch (Exception x) when (x is IOException || x is UnauthorizedAccessException) { Journal.Erreur("Image d'avant non remise", x); dit.Add("l'image d'avant n'a pas pu être remise (" + x.Message + ")"); }
            E.Reglages.ConfigAuto = false;
            E.Reglages.ImageAvantConfig = "";
            E.Reglages.Enregistrer();
            E.Vodka.PrereglagesCoupes = true;
            Journal.Info("Config de ce PC : réglages d'origine (" + string.Join(" ; ", dit) + ").");
            Dire("Réglages d'origine : " + string.Join(" ; ", dit) + ".", "Bon");
            Rafraichir();
            return Task.FromResult(0);
        }

        // « Remettre les réglages conseillés » : les préréglages de nouveau, et l'image de la config posée maintenant.
        Task RemettreReglagesConseilles()
        {
            if (E.Vodka == null || E.Vodka.PcDuBanc) return Task.FromResult(0);
            if (LancementVodka.VodkaTourne()) { Dire("Le jeu tourne : ces réglages se changent jeu fermé.", "Alerte"); return Task.FromResult(0); }
            ConfigPc cfg = ConfigPourLancer();
            E.Reglages.ConfigAuto = true;
            E.Vodka.PrereglagesCoupes = false;
            var dit = new List<string>();
            if (cfg != null && cfg.NomsPrereglages().Count > 0) dit.Add("préréglages " + string.Join(" et ", cfg.NomsPrereglages()) + " passés à HNH build");
            try
            {
                PaquetVodka pc = PaquetCommun;
                if (cfg != null && cfg.Image != null && pc != null)
                {
                    var ini = new IniVodka(pc.Reglages);
                    if (ini.Erreur.Length > 0) throw new IOException(ini.Erreur);
                    E.Reglages.ConfigImagePosee = "";
                    dit.Add(ConfigPc.PoserImage(ini, cfg, E.Reglages, false) != null ? "image " + cfg.Image.Nom : "l'image était déjà " + cfg.Image.Nom);
                }
            }
            catch (Exception x) when (x is IOException || x is UnauthorizedAccessException) { Journal.Erreur("Image de la config non posée", x); dit.Add("l'image n'a pas pu être posée (" + x.Message + ")"); }
            E.Reglages.Enregistrer();
            Journal.Info("Config de ce PC : réglages conseillés (" + string.Join(" ; ", dit) + ").");
            Dire("Réglages conseillés pour ce PC" + (cfg != null ? " (" + cfg.NomNiveau + ")" : "") + " : " + (dit.Count > 0 ? string.Join(" ; ", dit) : "rien à changer") + ".", "Bon");
            Rafraichir();
            return Task.FromResult(0);
        }

        FrameworkElement CarteFluiditeVodka(PaquetVodka p, bool actif, bool tourne)
        {
            var ini = new IniVodka(p.Reglages);
            var carte = Ui.Carte(Ui.Section("Fluidité et réglages de l'image"));
            var c = (StackPanel)carte.Child;
            if (ReglagesDuBanc) c.Children.Add(Ui.Puce("Doux", "Le banc rétablit les mêmes réglages au début de chaque partie. Tu peux choisir l'image plus haut. Les réglages du menu F10 restent actifs pour la partie en cours."));
            else if (tourne) c.Children.Add(Ui.Puce("Alerte", "Le jeu tourne : ces réglages se changent jeu fermé, ou en jeu par le menu F10."));
            foreach (ReglageVodka r in ReglageVodka.Liste)
            {
                if (r.Cle == "frame_generation") { c.Children.Add(ChoixGeneration(ini,p,actif)); continue; }
                ReglageVodka ici = r;
                string valeur = ini.Valeur(r.Cle);
                string conseil = r.Conseil(E.Diag);
                var choix = r.Choix.Select(x => new[] { x[0], x[1], x[0] == conseil ? "conseillé ici" : r.Baisses.Contains(x[0]) ? "baisse la qualité" : "" }).ToArray();
                c.Children.Add(Choix(r.Nom + " (en service : " + r.NomDe(valeur) + ")", "rv-" + r.Cle, valeur ?? "", Math.Min(4, r.Choix.Length), actif, v => ChangerReglageVodka(ici, v), choix));
                c.Children.Add(Ui.Note(r.Phrase + " Conseillé sur ce PC : " + r.NomDe(conseil) + " (" + r.Pourquoi(E.Diag) + ")."));
                if (valeur != null && r.Baisses.Contains(valeur)) c.Children.Add(Ui.Puce("Alerte", r.Nom + " : la valeur en service baisse la qualité de l'image."));
            }
            return carte;
        }

        Task ChangerReglageVodka(ReglageVodka r, string valeur)
        {
            PaquetVodka p = PaquetCommun;
            if (p == null) return Task.FromResult(0);
            if (ReglagesDuBanc) { Dire("Sur ce PC, le banc remet ses réglages de départ à chaque partie : seule l'image se choisit.", "Alerte"); return Task.FromResult(0); }
            if (LancementVodka.VodkaTourne()) { Dire("Le jeu tourne : ce réglage se change jeu fermé, ou en jeu par le menu F10.", "Alerte"); return Task.FromResult(0); }
            try
            {
                var ini = new IniVodka(p.Reglages);
                if (ini.Erreur.Length > 0) throw new IOException(ini.Erreur);
                bool change = ini.Poser(r.Cle, valeur);
                if (r.Cle == "reflex" && valeur == "off" && Gpt.Gen(ini)) { Dire("Coupe la génération avant de désactiver Reflex.", "Alerte"); return Task.FromResult(0); }
                if (change || !ini.Existe) ini.Ecrire();
                Journal.Info("Réglage VODKA : " + r.Cle + " = " + valeur + " dans " + p.Reglages);
                Dire(r.Nom + " : " + r.NomDe(valeur) + ". Compte au prochain lancement.", r.Baisses.Contains(valeur) ? "Alerte" : "Bon");
            }
            catch (Exception e) { Journal.Erreur("Réglage VODKA non écrit", e); Dire("Le réglage n'a pas pu être écrit : " + e.Message, "Mauvais"); }
            Rafraichir();
            return Task.FromResult(0);
        }

        // ---------- La souris (bindings.ini : AimSensitivity, InvertY ; VODKA les relit en jeu) ----------

        // (1.7.0) Le fichier des touches est commun à toutes les builds VODKA (D1) : ses touches d'origine et ses actions sont
        // celles de la version de VODKA la plus récente des paquets (la 0.6.3 laisse de côté les lignes de la 0.7.1).
        string VersionTouchesVodka
        {
            get
            {
                return E.Vodka.Paquets.Select(x => x.VersionVodka).Where(v => v.Length > 0)
                    .OrderByDescending(v => v, Comparer<string>.Create(Appli.Comparer)).FirstOrDefault() ?? "";
            }
        }

        FrameworkElement CarteSourisVodka(PaquetVodka p)
        {
            var t = new TouchesVodka(p.Touches, VersionTouchesVodka);
            var carte = Ui.Carte(Ui.Section("Souris"));
            var c = (StackPanel)carte.Child;
            if (t.Erreur.Length > 0) { c.Children.Add(Ui.Puce("Mauvais", "Le fichier des touches n'a pas pu être lu : " + t.Erreur)); return carte; }
            string sens = t.Reglage("AimSensitivity", "MouseSensitivity") ?? "";
            var valeurs = new[] { "0.0005", "0.0008", "0.0011", "0.0015", "0.002", "0.0027", "0.0036", "0.005" };
            bool autre = !valeurs.Contains(sens);
            var choix = valeurs.Select(v => new[] { v, Multiple(v), v == "0.0015" ? "normale" : "" }).ToArray();
            c.Children.Add(Choix("Sensibilité de la visée" + (autre ? " (en service : " + (sens.Length > 0 ? Multiple(sens) : "normale") + ")" : ""), "sensvodka", sens, 4, !E.Occupe, v => ChangerSourisVodka("AimSensitivity", new[] { "MouseSensitivity" }, v), choix));
            string inv = TouchesVodka.Flag(t.Reglage("InvertY")) == true ? "1" : "0";
            c.Children.Add(Choix("Axe vertical", "invvodka", inv, 2, !E.Occupe, v => ChangerSourisVodka("InvertY", new string[0], v), new[] { "0", "Normal", "" }, new[] { "1", "Inversé", "la souris vers le haut fait baisser la vue" }));
            // (1.7.0) VODKA 0.7.1 : AutoPadLayout (1 d'origine ; mnk.rs, set_auto_pad_layout).
            if (TouchesVodka.Version07(t.VersionVodka))
            {
                string pad = TouchesVodka.Flag(t.Reglage("AutoPadLayout", "auto_pad_layout")) == false ? "0" : "1";
                c.Children.Add(Choix("Touches à pied et disposition de la manette du jeu", "padvodka", pad, 2, !E.Occupe, v => ChangerSourisVodka("AutoPadLayout", new[] { "auto_pad_layout" }, v),
                    new[] { "1", "Adaptées par VODKA", "d'origine" }, new[] { "0", "Telles quelles", "si tes touches suivent déjà la disposition de la manette du jeu" }));
            }
            ClavierWindows.Disposition active = ClavierWindows.Active();
            List<ClavierWindows.Disposition> installees = ClavierWindows.Installees();
            c.Children.Add(Ui.Note("Compte tout de suite, même en pleine partie (VODKA relit le fichier). En jeu, les touches « " + ClavierWindows.Nom("LBracket", active, installees) + " » et « " + ClavierWindows.Nom("RBracket", active, installees) + " » baissent et montent la sensibilité."));
            return carte;
        }

        Task ChangerSourisVodka(string cle, string[] alias, string valeur)
        {
            PaquetVodka p = PaquetCommun;
            if (p == null) return Task.FromResult(0);
            try
            {
                var t = new TouchesVodka(p.Touches, VersionTouchesVodka);
                if (t.Erreur.Length > 0) throw new IOException(t.Erreur);
                t.Poser(cle, alias, valeur);
                t.Ecrire();
                Journal.Info("Souris VODKA : " + cle + " = " + valeur + " dans " + t.Chemin);
                Dire(cle == "InvertY" ? (valeur == "1" ? "Axe vertical inversé." : "Axe vertical normal.")
                    : cle == "AutoPadLayout" ? (valeur == "1" ? "Touches à pied : adaptées par VODKA." : "Touches à pied : telles quelles.")
                    : "Sensibilité de la visée : " + Multiple(valeur) + ".", "Bon");
            }
            catch (Exception e) { Journal.Erreur("Souris VODKA non écrite", e); Dire("Le réglage n'a pas pu être écrit : " + e.Message, "Mauvais"); }
            Rafraichir();
            return Task.FromResult(0);
        }

        // ---------- Les touches ----------

        FrameworkElement CarteTouchesVodka(PaquetVodka p)
        {
            var t = new TouchesVodka(p.Touches, VersionTouchesVodka);
            var carte = Ui.Carte(Ui.Section("Touches du clavier et de la souris"));
            var c = (StackPanel)carte.Child;
            if (t.Erreur.Length > 0) { c.Children.Add(Ui.Puce("Mauvais", "Le fichier des touches n'a pas pu être lu : " + t.Erreur)); return carte; }
            ClavierWindows.Disposition active = ClavierWindows.Active();
            List<ClavierWindows.Disposition> installees = ClavierWindows.Installees();
            var autres = installees.Where(d => d.Genre != active.Genre).ToList();
            c.Children.Add(Ui.Puce("Doux", "Disposition du clavier active dans Windows : " + active.Nom + (autres.Count > 0 ? " ; aussi installée : " + string.Join(", ", autres.Select(d => d.Nom)) : "") + ". VODKA lit chaque touche par le caractère qu'elle écrit dans la disposition active : les noms ci-dessous sont ceux de cette disposition, et, entre parenthèses, la lettre à la même place dans l'autre."));
            if (active.Genre == "AZERTY" && t.De("MoveUp").Jetons.Contains("W") && t.De("MoveLeft").Jetons.Contains("A"))
                c.Children.Add(Ui.Puce("Alerte", "Avec la disposition AZERTY active, les touches W A S D sont éparpillées (W en bas à gauche, A en haut à gauche). Avec la disposition QWERTY (Windows + Espace pour changer), ce sont les touches gravées Z Q S D d'un clavier AZERTY. Ou change les touches ici."));
            if (!t.Existe) c.Children.Add(Ui.Puce("Doux", "Pas encore de fichier de touches sur ce PC : le jeu le fera au premier lancement, avec ses touches d'origine (celles-ci). Tu peux déjà les changer ici."));
            c.Children.Add(Ui.Note("Clique « Changer », puis appuie sur la touche voulue (ou un bouton de côté de la souris). Échap annule. Les clics gauche, droit et molette restent sur leurs actions. Une touche peut servir à plusieurs actions (VODKA le fait d'origine : Espace saute à pied et freine en voiture)."));
            if (messageTouches.Length > 0) c.Children.Add(Ui.Puce(couleurTouches, messageTouches));
            foreach (string g in TouchesVodka.Groupes)
            {
                c.Children.Add(Ui.Txt(g, 15.5, "Texte", true).Marge(0, 10, 0, 6));
                foreach (TouchesVodka.Action a in t.Actions.Where(x => x.Groupe == g))
                {
                    TouchesVodka.Action ici = a;
                    bool attend = captureCommande == a.Cle;
                    var ligne = new Grid { Margin = new Thickness(0, 0, 0, 6) };
                    ligne.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(250) });
                    ligne.ColumnDefinitions.Add(new ColumnDefinition());
                    ligne.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
                    var nom = Ui.Pile(Ui.Txt(a.Libelle, 14.5, "Texte", true), Ui.Txt(a.Role, 12.5, "Doux"));
                    nom.Margin = new Thickness(0, 0, 12, 0);
                    ligne.Children.Add(nom);
                    string touches = a.Jetons.Count == 0 ? "aucune touche" : string.Join("  ·  ", a.Jetons.Select(j => ClavierWindows.Nom(j, active, installees)));
                    bool origine = a.Jetons.Count == a.Origine.Count && a.Jetons.Zip(a.Origine, (x, y) => string.Equals(x, y, StringComparison.OrdinalIgnoreCase)).All(x => x);
                    TextBlock tt = Ui.Txt(attend ? (captureEnPlus ? "Appuie sur la touche à ajouter…  (Échap : annuler)" : "Appuie sur la nouvelle touche…  (Échap : annuler)") : touches + (origine ? "" : "   (changée)"), 14.5, attend ? "Accent" : a.Jetons.Count == 0 && a.Cle != "Sprint" ? "Alerte" : "Texte", attend);
                    tt.VerticalAlignment = VerticalAlignment.Center;
                    tt.TextWrapping = TextWrapping.Wrap;
                    Grid.SetColumn(tt, 1);
                    ligne.Children.Add(tt);
                    var boutons = attend
                        ? Ui.Rangee(Ui.Bouton("Annuler", () => { captureCommande = null; Rafraichir(); }))
                        : Ui.Rangee(Ui.Bouton("Changer", () => { captureCommande = ici.Cle; captureEnPlus = false; messageTouches = ""; Rafraichir(); }, null, !E.Occupe),
                                    ici.Unique ? null : Ui.Bouton("+ Ajouter", () => { captureCommande = ici.Cle; captureEnPlus = true; messageTouches = ""; Rafraichir(); }, null, !E.Occupe && ici.Jetons.Count < 4).Marge(8, 0, 0, 0));
                    boutons.VerticalAlignment = VerticalAlignment.Center;
                    Grid.SetColumn(boutons, 2);
                    ligne.Children.Add(boutons);
                    c.Children.Add(ligne);
                }
            }
            c.Children.Add(Ui.Rangee(Ui.Bouton("Touches d'origine…", () => Agir(() => TouchesOrigineVodka()), null, !E.Occupe)).Marge(0, 8, 0, 4));
            c.Children.Add(Ui.Note("Gardées par VODKA : F5 (clavier « à pied » au volant), F6 (souris libre), F7 (première personne), F8 (caméra en voiture), F9 (compteur), F10 (menu), « " + ClavierWindows.Nom("LBracket", active, installees) + " » et « " + ClavierWindows.Nom("RBracket", active, installees) + " » (sensibilité), Alt + Entrée (fenêtre). Dans les réglages de la manette du jeu, le schéma doit être « Classique ». Un changement compte tout de suite, même en pleine partie."));
            return carte;
        }

        async Task TouchesOrigineVodka()
        {
            PaquetVodka p = PaquetCommun;
            if (p == null) return;
            if (!await QuestionTouchesOrigine()) return;
            try
            {
                var t = new TouchesVodka(p.Touches, VersionTouchesVodka);
                if (t.Erreur.Length > 0) throw new IOException(t.Erreur);
                t.RemettreOrigine();
                t.Ecrire();
                Journal.Info("Touches d'origine de VODKA remises dans " + t.Chemin);
                messageTouches = "Touches d'origine de VODKA remises."; couleurTouches = "Bon";
            }
            catch (Exception e) { Journal.Erreur("Touches d'origine (VODKA)", e); messageTouches = "Les touches n'ont pas pu être écrites : " + e.Message; couleurTouches = "Mauvais"; }
            Rafraichir();
        }

        // Une touche appuyée (ou un bouton de côté de la souris, « jeton ») pour l'action qui attend.
        void PoserToucheVodka(int vk, string jeton)
        {
            string cle = captureCommande;
            bool enPlus = captureEnPlus;
            PaquetVodka p = PaquetCommun;
            try
            {
                var t = new TouchesVodka(p.Touches, VersionTouchesVodka);
                if (t.Erreur.Length > 0) throw new IOException(t.Erreur);
                TouchesVodka.Action a = t.De(cle);
                string refus = null;
                if (jeton == null) jeton = TouchesVodka.JetonDe(vk, out refus);
                ClavierWindows.Disposition active = ClavierWindows.Active();
                List<ClavierWindows.Disposition> installees = ClavierWindows.Installees();
                if (jeton == null)
                {
                    messageTouches = "Cette touche ne peut pas être prise : " + refus + ". Appuie sur une autre touche, ou Échap.";
                    couleurTouches = "Alerte";
                    Rafraichir();
                    return;
                }
                // « Changer » : les clics gauche, droit et molette déjà là restent (ils ne se capturent pas).
                if (!enPlus || a.Unique) a.Jetons.RemoveAll(j => a.Unique || !(TouchesVodka.Code(j) >= 1 && TouchesVodka.Code(j) <= 4));
                if (!a.Jetons.Any(j => TouchesVodka.Code(j) == TouchesVodka.Code(jeton))) a.Jetons.Add(jeton);
                if (a.Unique && a.Jetons.Count > 1) a.Jetons.RemoveRange(0, a.Jetons.Count - 1);
                t.PoserAction(a);
                t.Ecrire();
                captureCommande = null;
                var aussi = t.Actions.Where(x => x != a && x.Jetons.Any(j => TouchesVodka.Code(j) == TouchesVodka.Code(jeton))).Select(x => x.Libelle).ToList();
                messageTouches = "« " + a.Libelle + " » : " + string.Join("  ·  ", a.Jetons.Select(j => ClavierWindows.Nom(j, active, installees))) + "."
                    + (aussi.Count > 0 ? " Cette touche sert aussi à : " + string.Join(", ", aussi) + " (à vérifier si c'est dans la même situation)." : "")
                    + (LancementVodka.VodkaTourne() ? " Compte tout de suite dans la partie en cours." : "");
                couleurTouches = aussi.Count > 0 ? "Alerte" : "Bon";
                Journal.Info("Touche VODKA : " + a.Cle + " = " + string.Join(", ", a.Jetons) + " dans " + t.Chemin);
            }
            catch (Exception e)
            {
                Journal.Erreur("Touche VODKA non enregistrée (" + cle + ")", e);
                captureCommande = null;
                messageTouches = "La touche n'a pas pu être enregistrée : " + e.Message;
                couleurTouches = "Mauvais";
            }
            Rafraichir();
        }

        // ---------- Le menu en jeu (tranche 3 : sa place, et celle du menu coop) ----------

        FrameworkElement CarteMenuEnJeu()
        {
            return Ui.Carte(
                Ui.Section("Menu en jeu"),
                Ui.Puce("Bon", "F10 ouvre le menu de VODKA par-dessus le jeu : image, réglages et touches (« Commandes »), changés sans quitter la partie. Il lit et écrit les mêmes fichiers que cette page."),
                Ui.Puce("Doux", "En coop locale, F8 ou les deux sticks ouvrent le menu des joueurs. Une seule caméra pour deux à quatre personnes."),
                Ui.Rangee(Ui.Bouton("Coop locale",()=>{coopDetails=true;Aller(0);})));
        }

        // ---------- Jouer ----------

        // La taille que launch-banc.ps1 donnera au jeu (LARP_RESOLUTION, tirée de la ligne resolution).
        static string ImageAuLancement(IniVodka ini)
        {
            ImageVodka im = ini.Image();
            return im != null ? im.Taille : (ini.Valeur("resolution") ?? "").Trim();
        }

        // « Continuer ma partie » : la seule voie pour jouer sous VODKA (le bouton, et le raccourci
        // « GTA 6 » par --jouer). Sur le PC du banc et pour un paquet qu'il connaît : jouer.ps1 -Paquet
        // -Image, la partie est mesurée ; ailleurs : launch-banc.ps1 du paquet, en direct, sans mesure
        // (LancementVodka.Partie). La partie, l'image et les touches sont celles du paquet commun (D1).
        async Task ContinuerPartie()
        {
            if(EnEssai){await Jouer191();return;}
            PaquetVodka p = PaquetActif, c = PaquetCommun;
            if (p == null || c == null) return;
            // (1.6.2, correctif) Avant de lancer : game-dir.txt qui manque est écrit si le jeu est là, puis les paquets sont relus.
            if (!p.Pret && Vodka.ReparerDossiersJeu(E.Racine) > 0)
            {
                Horizon.LireVodka(E);
                Rafraichir();
                p = PaquetActif;
                c = PaquetCommun;
                if (p == null || c == null) return;
            }
            if (!p.Pret) { Dire("« " + p.Nom + " » n'est pas complet : il manque " + string.Join(", ", p.Manques) + ".", "Mauvais"); return; }
            List<string> gene = await Task.Run(() => Vodka.CeQuiTourne());
            // (Si la liste de Windows ne répond pas, au moins vodka.exe par son nom.)
            if (gene.Count == 0 && LancementVodka.VodkaTourne()) gene.Add("le jeu tourne déjà (vodka.exe)");
            if (gene.Count > 0) { Dire("Le jeu ne peut pas être lancé maintenant : " + string.Join(" ; ", gene) + ".", "Alerte"); return; }
            Gpt.Init();
            string motif=Gpt.BlockedTrial(Gpt.Trial,new IniVodka(p.Reglages));
            if(motif!=""){Dire(motif,"Alerte");return;}
            if (E.Diag != null && E.Diag.Nombre(Gravite.Bloque) > 0
                && !await Demander("Lancer quand même ?", "Le diagnostic signale un point bloquant : " + E.Diag.De(Gravite.Bloque).First().Texte, "Lancer quand même", "Annuler", true)) return;
            var ini = new IniVodka(c.Reglages);
            if (ini.Erreur.Length > 0) { Dire("Les réglages du jeu n'ont pas pu être lus : " + ini.Erreur, "Mauvais"); return; }
            if (!Gpt.ValidGeneration(p,ini)) { Dire("Choisis un mode de génération compatible avec Reflex et la mise à l’échelle active, ou désactive la génération.", "Alerte"); return; }
            bool mesuree = E.Vodka.PartieMesuree(p);
            // (Sans banc et jamais lancé : le settings.ini commun part de celui du banc, en 2K DLSS Qualité.
            // Avec le banc, c'est jouer.ps1 qui l'écrit, avec l'image qu'il reçoit.)
            // (1.7.1) Sans banc : la config de ce PC ; son image posée une seule fois (ConfigPc.PoserImage : jamais sur le PC
            // du banc, ni après « Revenir aux réglages d'origine ») ; hnh-pc.ini tenu à jour (s'il existe : jamais sur le PC
            // principal). settings.ini qui manque encore : l'image de départ, comme avant.
            ConfigPc cfg = null;
            string imagePosee = null;
            if (!mesuree)
            {
                cfg = ConfigPourLancer();
                try
                {
                    imagePosee = ConfigPc.PoserImage(ini, cfg, E.Reglages, E.Vodka.PcDuBanc);
                    E.Reglages.Enregistrer();
                }
                catch (Exception x) when (x is IOException || x is UnauthorizedAccessException) { Journal.Erreur("Image de la config de ce PC non posée", x); }
                if (!ini.Existe) { ini.PoserImage(ImageVodka.De(ImageVodka.ParDefaut)); ini.Ecrire(); }
                if (!E.Vodka.PcDuBanc && cfg != null) InstallUnClic.ProfilPc.NoterConfig(p.Dossier, cfg);
            }
            ImageVodka im = ini.Image();
            LancementVodka.Commande commande;
            try { commande = LancementVodka.Partie(E.Vodka, p, im, ImageAuLancement(ini), false); }
            catch (InvalidOperationException x) { Dire("Le jeu ne peut pas être lancé : " + x.Message + ".", "Mauvais"); return; }
            var resume = new List<string> { "« Continuer ma partie » : " + p.Nom + ", " + PhraseImagePartie(ini, mesuree, E.Vodka.BancJouer.Length > 0) };
            if (imagePosee != null) resume.Add(char.ToUpperInvariant(imagePosee[0]) + imagePosee.Substring(1) + ".");
            List<string> prereglages = E.Vodka.Prereglages(p);
            // (Les noms des préréglages seulement : les variables sont dans l'encadré « Technique » et dans le journal.)
            if (prereglages.Count > 0 && cfg != null)
            {
                resume.Add("Préréglages de ce PC passés au jeu : " + string.Join(" et ", cfg.NomsPrereglages()) + ".");
                Journal.Info("Préréglages de ce PC passés au jeu (config " + cfg.Niveau + ") : " + string.Join(", ", prereglages) + ".");
            }

            // Le processus de session protège la progression immédiatement avant le lancement.
            resume.Add("Copie automatique des sauvegardes avant chaque démarrage du moteur.");
            LancementVodka.Resultat r = await Jeu("Partie : " + p.Nom, commande, p, "partie");
            if (r == null) return;
            Finir(r, resume);
            Rafraichir();
        }

        // Ce que dit le résumé de l'image d'une partie : celle que reçoit le banc (-Image), ou celle de
        // settings.ini telle quelle (sans banc). « banc » : le banc est sur ce PC (le PC principal).
        static string PhraseImagePartie(IniVodka ini, bool mesuree, bool banc)
        {
            if (!mesuree) return "image " + NomImageVodka(ini) + (banc ? " ; sans mesure (le banc de ce PC ne connaît pas cette version)" : "");
            ImageVodka im = ini.Image(), recue = ImageVodka.PourLeBanc(im);
            return "image " + recue.Nom + (im != recue ? " (settings.ini disait : " + NomImageVodka(ini) + ")" : "") + " ; partie mesurée par le banc";
        }

        async Task PartieMesure()
        {
            PaquetVodka p = PaquetActif, c = PaquetCommun;
            if (p == null || c == null || !BoutonBateau(p)) return;
            if (!p.Pret) { Dire("« " + p.Nom + " » n'est pas complet : il manque " + string.Join(", ", p.Manques) + ".", "Mauvais"); return; }
            List<string> gene = await Task.Run(() => Vodka.CeQuiTourne());
            if (gene.Count == 0 && LancementVodka.VodkaTourne()) gene.Add("le jeu tourne déjà (vodka.exe)");
            if (gene.Count > 0) { Dire("La partie de mesure ne peut pas commencer maintenant : " + string.Join(" ; ", gene) + ".", "Alerte"); return; }
            ImageVodka im = ImageMesure();
            if (!await QuestionMesure()) return;
            var resume = new List<string> { "« Partie de mesure (bateau) » : " + p.Nom + ", image " + im.Nom };
            SauvegardesVodka.Copie copie = await Travailler("Copie protégée de ta partie", false, (s, a) => SauvegardesVodka.Garder(E.Racine, c, "avant-mesure", DateTime.Now));
            if (copie == null) return;
            if (!copie.Reussie) { Dire("La copie protégée de ta partie n'a pas pu se faire (" + copie.Erreur + ") : la partie de mesure n'est pas lancée, pour ne rien risquer.", "Mauvais"); return; }
            resume.Add(SauvegardesVodka.Phrase(copie));
            LancementVodka.Resultat r = await Jeu("Partie de mesure : " + p.Nom, LancementVodka.Mesure(E.Vodka, p, im, false), p, "mesure");
            if (r == null) return;
            Finir(r, resume);
            Rafraichir();
        }

        ImageVodka ImageMesure() { return ImageVodka.PourLeBanc(new IniVodka(PaquetCommun.Reglages).Image()); }

        // (Aussi pour les aperçus : les questions telles qu'elles s'affichent.) Le texte vaut avec la
        // correction 4.1 du banc : le bouton n'est proposé qu'avec elle (BoutonBateau).
        internal Task<bool> QuestionMesure()
        {
            PaquetVodka p = PaquetActif;
            ImageVodka im = ImageMesure();
            return Demander("Partie de mesure (bateau) ?",
                "Le banc joue la partie du bateau (le début du banc) avec « " + p.Nom + " » et l'image choisie (" + im.Nom + "), dans son propre dossier, avec ses réglages de départ, et la mesure (mémoire, carte, processeur) jusqu'à ce que tu quittes le jeu. Ta partie à toi n'est pas touchée (le launcher en fait d'abord une copie protégée) : « Continuer ma partie » la reprendra ensuite là où tu l'as laissée.",
                "Lancer la partie de mesure");
        }

        internal Task<bool> QuestionTouchesOrigine()
        {
            return Demander("Remettre les touches d'origine ?", "Toutes les touches reprennent celles d'origine de VODKA (W A S D pour se déplacer, F pour les véhicules, Espace pour sauter...), et la sensibilité de la souris redevient normale. Une copie de tes touches actuelles est gardée à côté du fichier.", "Remettre les touches d'origine");
        }

        // Lance, laisse le clavier au jeu quand sa fenêtre est là, revient à la fin.
        async Task<LancementVodka.Resultat> Jeu(string nom, LancementVodka.Commande commande, PaquetVodka p, string quoi)
        {
            string sortie = LancementVodka.FichierSortie(p, quoi, DateTime.Now);
            E.JeuLance = true;
            Ambiance.Jeu(true);        // plus rien ne bouge dans la fenêtre tant que le jeu tourne
            OterLeClavier();
            try
            {
                return await Travailler(nom, false, (s, a) =>
                {
                    s.Etape = "Démarrage du jeu…";
                    return LancementVodka.Lancer(commande, Gpt.SelectedEngine(p), sortie,
                        l => s.Detail = l.Length > 90 ? l.Substring(0, 90) + "…" : l,
                        pid => { s.Etape = "Le jeu tourne"; LaisserPlaceAuJeu(pid.ToString(CultureInfo.InvariantCulture)); }, a);
                }, "Ne plus attendre le jeu");
            }
            finally { E.JeuLance = false; Ambiance.RegarderLeJeu(); Revenir(); }
        }

        // La fin d'un lancement (revue 55, point 2.3 : « Le jeu n'a pas démarré : <l'erreur> » quand sa fenêtre
        // n'a jamais été vue, sans le bloc technique de PowerShell). (Aussi pour les aperçus.)
        internal void Finir(LancementVodka.Resultat r, List<string> resume)
        {
            LancementVodka.Bilan b = LancementVodka.Finir(r);
            resume.AddRange(b.Lignes);
            E.DernierePartie = resume;
            Dire(b.Message, b.Couleur);
            Rafraichir();
        }
    }
}
