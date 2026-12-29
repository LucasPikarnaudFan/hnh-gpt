// HNH Launcher : le contenu des pages et de l'assistant de première installation (la page
// « Réglages du jeu » est dans ReglagesJeu.cs).
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Threading;

namespace Hnh
{
    sealed partial class VuePrincipale
    {
        static string Couleur(Gravite g) { return g == Gravite.Bloque ? "Mauvais" : g == Gravite.Limite ? "Alerte" : g == Gravite.Bon ? "Bon" : "Doux"; }

        string PhraseMaj()
        {
            if (E.DossierSource.Length == 0) return "Aucune source d'installation n'est choisie.";
            // (Le PC qui partage répond mais n'envoie rien pour l'instant, le jeu y tourne : sa
            // dernière liste dit déjà ce qui sera à prendre.)
            if (!E.SourceJoignable && E.M != null && E.Comp != null) return E.Comp.Phrase() + " Pour l'instant, " + E.SourceRaison + ".";
            if (!E.SourceJoignable) return "La source n'est pas joignable : " + E.SourceRaison + ".";
            if (E.M == null) return E.ManifesteErreur.Length > 0 ? "La source est illisible : " + E.ManifesteErreur : "Ce dossier n'est pas une source d'installation (pas de fichier hnh-source.json).";
            if (E.Comp == null) return "Comparaison avec la source pas encore faite.";
            return E.Comp.Phrase();
        }

        string CouleurMaj()
        {
            if (E.M == null || E.Comp == null) return "Doux";
            return E.Comp.ToutBon ? "Bon" : "Alerte";
        }

        TextBox champSource, champInstallation, champPreparer, champEtiquette, champRapport, champAssistant;

        // ---------- Accueil ----------

        FrameworkElement PageAccueil()
        {
            var p = Ui.Pile(Ui.Titre("Accueil", E.Charge ? null : Ui.Pastille("Tour d'horizon en cours : fichiers, source, matériel…")));
            if (!E.InstallationPresente)
            {
                p.Children.Add(CarteInstallerJeu());
                p.Children.Add(Ui.Carte(
                    Ui.Section("HNH build n'est pas encore installé sur ce PC"),
                    Ui.Txt(E.DepuisLaSource && E.M != null
                        ? "Ce launcher a été lancé depuis une source d'installation (" + E.DossierSource + "). L'installation se fait en quelques étapes : contrôle du PC, choix du dossier, copie, vérification, préparation des shaders."
                        : EntrePc.Permis ? "Pour installer, il faut une source d'installation : un autre de tes PC où HNH build est installé et qui partage ses mises à jour sur le réseau de la maison, ou un dossier partagé sur ton réseau, préparé depuis un tel PC."
                        : "Pour installer : le jeu depuis un disque, une archive ou un dossier de ce PC (carte « Installer le jeu » ci-dessus)."),
                    Ui.Rangee(
                        E.M != null ? Ui.Bouton("Installer sur ce PC…", () => Agir(() => CommencerAssistant()), "Principal", !E.Occupe) : null,
                        Ui.Bouton("Choisir une source…", () => Aller(1))).Marge(0, 12, 0, 0)));
                if (E.Diag != null) p.Children.Add(CarteResumeDiagnostic());
                return p;
            }
            // Le jeu.
            string version = E.Pont != null && E.Pont.Valide && E.Pont.Version.Length > 0 ? E.Pont.Version : Installation.VersionOutil(E.Racine);
            var jeu = Ui.Carte(
                Ui.Section("Le jeu"),
                Ui.Champ("Dossier", E.Racine),
                Ui.Champ("Outil", version.Length > 0 ? version : "version inconnue"),
                LigneMajAccueil() ?? Ui.Puce(CouleurMaj(), "Mises à jour : " + PhraseMaj()),
                E.Partage != null ? Ui.Puce("Bon", "Ce PC partage ses mises à jour avec tes autres PC (le code est dans « Installation et mises à jour »).") : null);
            var boutons = Ui.RangeeCentree(
                Ui.BoutonJouer("JOUER", () => Agir(() => Jouer()), !E.Occupe && E.Charge, haloJouer),
                !MajParGitHubIci && E.Comp != null && E.Comp.NombreACopier > 0 ? Ui.Bouton("Mettre à jour (" + Texte.Taille(E.Comp.OctetsACopier) + ")", () => Agir(() => AppliquerMaj()), null, !E.Occupe) : null,
                Ui.Bouton("Réglages de lancement", () => Aller(4)));
            ((StackPanel)jeu.Child).Children.Add(boutons.Marge(0, 14, 0, 4));
            // (Le secours choisi alors que notre build VODKA est là : le dire, et où revenir.)
            if (E.Vodka.Paquets.Count > 0)
                ((StackPanel)jeu.Child).Children.Add(Ui.Puce("Alerte", E.Vodka.Repli.Length > 0 ? E.Vodka.Repli : "Le jeu se lance avec le secours, l'ancienne base. Notre build sur VODKA se choisit dans « Version du jeu »."));
            if (E.Pont != null && E.Pont.Valide)
                ((StackPanel)jeu.Child).Children.Add(Ui.Note("Préréglage : " + Diagnostic.NomPrereglage(E.Prereglage) + ". " + E.Pont.TexteReglages));
            p.Children.Add(jeu);
            if (E.Diag != null) p.Children.Add(CarteResumeDiagnostic());
            if (E.Plantage != null && E.Plantage.APlante)
                p.Children.Add(Ui.Carte(
                    Ui.Section(E.Plantage.PlantageAncien ? "Dernier plantage" : "Dernière partie"),
                    Ui.Puce("Alerte", E.Plantage.Explications[0].TitreDate),
                    Ui.Bouton("Voir l'explication et les corrections", () => Aller(3))));
            // (1.6.0, H6 : le launcher arrive avec le build, par GitHub ; plus par la source. PagesBuildGitHub.cs.)
            if (E.Maj != null && !MajParGitHubIci)
                p.Children.Add(Ui.Carte(
                    Ui.Section("Le launcher"),
                    Ui.Puce(E.Maj.Disponible ? "Alerte" : "Bon", E.Maj.Phrase),
                    E.Maj.Disponible ? Ui.Bouton("Mettre à jour le launcher", () => Agir(() => MettreAJourLanceur(true)), null, !E.Occupe) : null));
            return p;
        }

        FrameworkElement CarteResumeDiagnostic()
        {
            Diagnostic d = E.Diag;
            int bloque = d.Nombre(Gravite.Bloque), limite = d.Nombre(Gravite.Limite);
            var c = Ui.Carte(Ui.Section("Ce PC"));
            var pile = (StackPanel)c.Child;
            if (bloque == 0 && limite == 0) pile.Children.Add(Ui.Puce("Bon", "Rien ne bloque et rien ne limite les performances."));
            foreach (Constat k in d.De(Gravite.Bloque)) pile.Children.Add(Ui.Puce("Mauvais", k.Texte));
            if (limite > 0) pile.Children.Add(Ui.Puce("Alerte", Texte.Pluriel(limite, "point limite", "points limitent") + " les performances (détail dans « Diagnostic »)."));
            pile.Children.Add(Ui.Note("Préréglage conseillé : " + Diagnostic.NomPrereglage(d.Prereglage) + "."));
            pile.Children.Add(Ui.Bouton("Voir le diagnostic", () => Aller(3)));
            return c;
        }

        // ---------- Installation et mises à jour ----------

        FrameworkElement PageInstallation()
        {
            var p = Ui.Pile(Ui.Titre("Installation et mises à jour"));
            // (1.6.0, H6 : la carte de mise à jour par GitHub en premier ; PagesBuildGitHub.cs.)
            FrameworkElement build = ZoneBuildInstallation();
            if (build != null) p.Children.Add(build);
            foreach (FrameworkElement x in CartesInstallation()) p.Children.Add(x);

            bool reseau = AdresseReseau.Est(E.DossierSource);
            champSource = new TextBox { Text = reseau ? "" : E.DossierSource };
            var source = Ui.Carte(
                Ui.Section("Source d'installation"),
                Ui.Note(EntrePc.Permis ? "La source, c'est là où ce PC prend ses fichiers : un autre de tes PC qui partage ses mises à jour sur le réseau de la maison (carte suivante), ou un dossier partagé sur ton réseau (\\\\pc\\partage\\dossier). Le launcher ne télécharge rien sur Internet."
                    : "La source, c'est un dossier de ce PC (un disque, une clé) qui contient une source d'installation (fichier hnh-source.json). Ce launcher ne prend rien sur un autre PC."),
                reseau ? Ui.Champ("Source actuelle", AdresseReseau.Nom(E.DossierSource) + " (un PC du réseau de la maison)") : null,
                Ui.Saisie(champSource,
                    Ui.Bouton("Parcourir…", () => { string d = ChoixDossier.Demander(Fenetre, "Choisir le dossier de la source d'installation", champSource.Text); if (d != null) { champSource.Text = d; Agir(() => ChangerSource(d)); } }, null, !E.Occupe),
                    Ui.Bouton("Utiliser ce dossier", () => Agir(() => ChangerSource(champSource.Text)), null, !E.Occupe)));
            var ps = (StackPanel)source.Child;
            var sd = E.Source as SourceDossier;
            if (E.DossierSource.Length == 0) ps.Children.Add(Ui.Puce("Doux", "Aucune source n'est choisie."));
            else if (!E.SourceJoignable)
            {
                ps.Children.Add(Ui.Puce(E.M != null ? "Alerte" : "Mauvais", (E.M != null ? "La source répond mais n'envoie rien pour l'instant : " : "Source non joignable : ") + E.SourceRaison + "."));
                if (sd != null && sd.EstUnPartage)
                {
                    ps.Children.Add(Ui.Note("Si le dossier réseau demande un nom et un mot de passe, c'est Windows qui les demande dans sa propre fenêtre : le launcher ne les voit pas et ne les garde pas."));
                    ps.Children.Add(Ui.Bouton("Se connecter au dossier réseau…", () => Agir(() => ConnecterPartage()), null, !E.Occupe));
                }
                if (reseau) ps.Children.Add(Ui.Bouton("Réessayer", () => Agir(() => RechercherMaj(false)), null, !E.Occupe));
            }
            else if (E.M == null) ps.Children.Add(Ui.Puce("Alerte", E.ManifesteErreur.Length > 0 ? "Source illisible : " + E.ManifesteErreur : "Ce dossier ne contient pas de source d'installation (fichier hnh-source.json absent)."));
            if (E.M != null)
                ps.Children.Add(Ui.Puce(E.SourceJoignable ? "Bon" : "Doux", (E.SourceJoignable ? "Source prête : outil " : "Dernière liste connue : outil ") + (E.M.VersionOutil.Length > 0 ? E.M.VersionOutil : "(version inconnue)") + ", jeu « " + E.M.VersionJeu + " », "
                    + Texte.Nombre(E.M.Fichiers.Count) + " fichiers, " + Texte.Taille(E.M.TailleTotale) + (E.M.AUnLauncher ? ", launcher " + E.M.LauncherVersion : "") + (reseau ? ". Liste faite le " : ". Préparée le ") + Texte.DateLisible(E.M.Date) + "."));
            p.Children.Add(source);
            if (EntrePc.Permis) p.Children.Add(CarteAutrePc(reseau));

            champInstallation = new TextBox { Text = E.Racine };
            var inst = Ui.Carte(
                Ui.Section("Installation sur ce PC"),
                Ui.Saisie(champInstallation,
                    Ui.Bouton("Parcourir…", () => { string d = ChoixDossier.Demander(Fenetre, "Choisir le dossier d'installation de HNH build", champInstallation.Text); if (d != null) { champInstallation.Text = d; Agir(() => ChangerInstallation(d)); } }, null, !E.Occupe),
                    Ui.Bouton("Utiliser ce dossier", () => Agir(() => ChangerInstallation(champInstallation.Text)), null, !E.Occupe)));
            var pi = (StackPanel)inst.Child;
            if (E.Racine.Length == 0) pi.Children.Add(Ui.Puce("Doux", "Aucun dossier d'installation n'est choisi."));
            else
            {
                string v = Installation.VersionOutil(E.Racine);
                pi.Children.Add(Ui.Puce(E.InstallationPresente ? "Bon" : "Doux", E.InstallationPresente ? "HNH build est installé ici" + (v.Length > 0 ? " (outil " + v + ")." : ".") : "Rien n'est encore installé dans ce dossier."));
                bool parGitHub = MajParGitHubIci;
                if (parGitHub) pi.Children.Add(Ui.Note("Ses mises à jour viennent de GitHub : carte « HNH build », en haut de cette page."));
                else pi.Children.Add(Ui.Puce(CouleurMaj(), PhraseMaj()));
                if (!parGitHub && E.M != null && E.Comp != null)
                {
                    int? sens = Installation.ComparerVersionsOutil(E.M.VersionOutil, v);
                    bool retour = E.InstallationPresente && sens.HasValue && sens.Value < 0 && E.Comp.NombreACopier > 0;
                    if (retour) pi.Children.Add(Ui.Puce("Alerte", "Attention : la source contient un outil plus ancien (" + E.M.VersionOutil + ") que celui installé ici (" + v + "). Mettre à jour reviendrait à l'ancienne version."));
                    if (E.Comp.NombreACopier > 0)
                    {
                        List<BesoinPlace> besoins = Installation.Place(E.Comp);
                        string manque = Installation.ManquePlace(besoins);
                        pi.Children.Add(Ui.Puce(manque == null ? "Bon" : "Mauvais", manque ?? "Place : " + Installation.TextePlace(besoins)));
                    }
                    if (E.Comp.NonListes.Count > 0) pi.Children.Add(Ui.Note(Texte.Pluriel(E.Comp.NonListes.Count, "fichier présent ici n'est pas dans la source", "fichiers présents ici ne sont pas dans la source") + " : ils sont laissés tels quels (liste dans « Vérifier et réparer »)."));
                    pi.Children.Add(Ui.Rangee(
                        Ui.Bouton("Rechercher les mises à jour", () => Agir(() => RechercherMaj(true)), null, !E.Occupe),
                        E.Comp.NombreACopier > 0
                            ? Ui.Bouton((E.InstallationPresente ? (retour ? "Revenir à la version de la source…" : "Mettre à jour") : "Installer") + " (" + Texte.Pluriel(E.Comp.NombreACopier, "fichier", "fichiers") + ", " + Texte.Taille(E.Comp.OctetsACopier) + ")",
                                () => Agir(() => E.InstallationPresente ? AppliquerMaj() : CommencerAssistant()), "Principal", !E.Occupe)
                            : null).Marge(0, 6, 0, 0));
                }
                else if (!parGitHub && E.M != null) pi.Children.Add(Ui.Bouton("Rechercher les mises à jour", () => Agir(() => RechercherMaj(true)), null, !E.Occupe));
            }
            p.Children.Add(inst);

            if (E.Maj != null && !MajParGitHubIci)
                p.Children.Add(Ui.Carte(
                    Ui.Section("Le launcher"),
                    Ui.Champ("Version", Appli.VersionTexte + " (" + Chemins.Exe + ")"),
                    Ui.Puce(E.Maj.Disponible ? "Alerte" : "Bon", E.Maj.Phrase),
                    E.Maj.Disponible ? Ui.Bouton(E.Maj.DejaEchouee ? "Réessayer la mise à jour du launcher" : "Mettre à jour le launcher", () => Agir(() => MettreAJourLanceur(true)), null, !E.Occupe) : null,
                    Ui.Note("Le nouveau fichier est contrôlé (empreinte SHA-256) avant d'être mis en place ; l'ancien est gardé à côté et revient tout seul si le nouveau ne démarre pas.")));

            if (EntrePc.Permis && E.InstallationPresente) p.Children.Add(CartePartage());

            if (E.InstallationPresente && ProposerPreparerSource)
            {
                champPreparer = new TextBox { Text = E.DossierSourceAPreparer };
                champPreparer.TextChanged += (s, e) => E.DossierSourceAPreparer = champPreparer.Text;
                champEtiquette = new TextBox { Text = E.EtiquetteJeu, MaxLength = 80 };
                champEtiquette.TextChanged += (s, e) => E.EtiquetteJeu = champEtiquette.Text;
                var relire = new CheckBox { Content = "Relire la source après la copie (plus sûr : détecte une clé ou un disque douteux ; plus long)", IsChecked = E.RelireSource };
                relire.Click += (s, e) => E.RelireSource = relire.IsChecked == true;
                var prep = Ui.Carte(
                    Ui.Section("Préparer une source d'installation"),
                    Ui.Note("Pour installer HNH build sur un autre de tes PC : cette installation est copiée dans un dossier (disque externe, clé USB, dossier réseau), avec la liste de ses fichiers et leurs empreintes. Tes réglages, tes journaux et les fichiers de secours n'y vont pas. Une copie déjà faite n'est pas refaite : seul ce qui a changé est copié."),
                    Ui.Saisie(champPreparer, Ui.Bouton("Parcourir…", () => { string d = ChoixDossier.Demander(Fenetre, "Choisir le dossier où préparer la source", champPreparer.Text); if (d != null) champPreparer.Text = d; }, null, !E.Occupe)),
                    Ui.Champ("Nom donné au jeu", ""),
                    champEtiquette.Marge(0, 0, 0, 10),
                    Ui.Note("Facultatif : un nom pour cette copie du jeu (par exemple « version du 3 décembre »). Il sert seulement à l'affichage."),
                    relire,
                    Ui.Bouton("Préparer une source d'installation…", () => Agir(() => PreparerSource()), null, !E.Occupe));
                if (E.DerniereSource != null)
                {
                    var pp = (StackPanel)prep.Child;
                    pp.Children.Add(Ui.Puce(E.DerniereSource.Reussi ? "Bon" : "Alerte", E.DerniereSource.Message));
                    foreach (string a in E.DerniereSource.Ajouts) pp.Children.Add(Ui.Note("Ajouté au paquet : " + a));
                    foreach (string a in E.DerniereSource.Erreurs.Take(8)) pp.Children.Add(Ui.Puce("Mauvais", a));
                    if (E.DerniereSource.EnTrop.Count > 0) pp.Children.Add(Ui.Note(Texte.Pluriel(E.DerniereSource.EnTrop.Count, "fichier de la source ne sert plus", "fichiers de la source ne servent plus") + " (laissés en place) : " + string.Join(", ", E.DerniereSource.EnTrop.Take(6)) + (E.DerniereSource.EnTrop.Count > 6 ? "…" : "")));
                }
                p.Children.Add(prep);
            }
            return p;
        }

        // Interrupteur (1.5.1, contrôle qualité du 12 déc. 2026, R1 ; règle 22 : plus de clé USB, le jeu ne va que
        // sur nos PC) : la carte « Préparer une source d'installation » (une copie de l'installation, jeu compris,
        // vers un disque, une clé ou un dossier réseau) n'est plus proposée. Installation.PreparerSource et
        // --preparer-source restent (essais). Remettre à true pour la revoir.
        static readonly bool ProposerPreparerSource = false;

        // ---------- Les mises à jour d'un PC à l'autre, par le réseau de la maison ----------

        TextBox champPc, champCode;
        TextBlock textePartage;
        DispatcherTimer minuteurPartage;

        // Prendre ses mises à jour sur un autre PC de la maison, qui les partage.
        FrameworkElement CarteAutrePc(bool reseau)
        {
            var c = Ui.Carte(
                Ui.Section("Prendre les mises à jour sur un autre de mes PC"),
                Ui.Note("Si un autre de tes PC a HNH build à jour et partage ses mises à jour (son launcher ouvert, « Partager les mises à jour » en marche), ce PC prend ses fichiers directement chez lui : par le réseau de la maison, ou par Radmin VPN s'il est ailleurs (les deux PC connectés au même réseau Radmin, et le partage par Radmin VPN coché sur l'autre PC). Ni dossier partagé, ni disque externe. Seul un PC qui a le code peut les prendre."));
            var pc = (StackPanel)c.Child;
            pc.Children.Add(Ui.Rangee(
                Ui.Bouton("Chercher les PC qui partagent", () => Agir(() => ChercherPc()), E.PcTrouves == null && !reseau ? "Principal" : null, !E.Occupe),
                reseau ? Ui.Bouton("Ne plus prendre les mises à jour sur " + AdresseReseau.Nom(E.DossierSource), () => Agir(() => OublierPcSource()), null, !E.Occupe) : null));
            if (E.PcTrouves != null)
            {
                if (E.PcTrouves.Count == 0)
                    pc.Children.Add(Ui.Puce("Alerte", "Aucun PC n'a répondu. Sur l'autre PC, ouvre le launcher et lance « Partager les mises à jour » (page « Installation et mises à jour »), puis cherche à nouveau. Si rien ne répond toujours, tape son nom ou son adresse ci-dessous."
                        + (Reseaux.A(Reseaux.Radmin) ? " Par Radmin VPN : les deux PC doivent être connectés au même réseau Radmin, et « Partager aussi … par Radmin VPN » coché sur l'autre PC ; tape alors son adresse Radmin (26.…)." : "")));
                foreach (PcPartage x in E.PcTrouves)
                {
                    PcPartage ce = x;
                    bool actuel = reseau && Sources.Memes(ce.Adresse, E.DossierSource);
                    pc.Children.Add(Ui.Rangee(Ui.Puce("Bon", x.Texte + (actuel ? " : c'est la source actuelle" : "")).Marge(0, 6, 14, 0), Ui.Bouton(actuel ? "Retaper son code" : "Choisir", () => ChoisirPc(ce.Adresse, ce.Ip), null, !E.Occupe)));
                }
            }
            champPc = new TextBox { Text = E.PcSaisi, MaxLength = 120 };
            champPc.TextChanged += (s, e) => E.PcSaisi = champPc.Text;
            pc.Children.Add(Ui.Champ("Ou son nom, ou son adresse", "").Marge(0, 8, 0, 4));
            pc.Children.Add(Ui.Saisie(champPc, Ui.Bouton("Choisir ce PC", () => Agir(() => ChoisirPcTape()), null, !E.Occupe)));
            pc.Children.Add(Ui.Note("Son nom (par exemple PC-SALON) ou son adresse sur le réseau de la maison (par exemple 192.168.1.20) ; pour un PC ailleurs, son adresse Radmin VPN (26.…). L'autre PC les affiche sous son code."));
            if (E.PcChoisi.Length > 0)
            {
                string nom = AdresseReseau.Nom(E.PcChoisi);
                champCode = new TextBox { Text = E.CodeSaisi, MaxLength = 16, CharacterCasing = CharacterCasing.Upper, FontSize = 20 };
                champCode.TextChanged += (s, e) => E.CodeSaisi = champCode.Text;
                pc.Children.Add(Ui.Section("Code affiché sur " + nom).Marge(0, 10, 0, 6));
                pc.Children.Add(Ui.Saisie(champCode, Ui.Bouton("Se connecter", () => Agir(() => ConnecterReseau()), "Principal", !E.Occupe)));
                pc.Children.Add(Ui.Note("Sur " + nom + " : page « Installation et mises à jour » de son launcher, carte « Partager les mises à jour avec mes autres PC ». Le code est gardé sur ce PC, chiffré pour ton compte Windows."));
            }
            return c;
        }

        // Partager les mises à jour de ce PC avec les autres PC de la maison.
        FrameworkElement CartePartage()
        {
            ServeurPartage s = E.Partage;
            var c = Ui.Carte(Ui.Section("Partager les mises à jour avec mes autres PC"));
            var pc = (StackPanel)c.Child;
            bool vpn = E.Reglages.PartageVpn.Length > 0;
            bool radmin = Reseaux.A(Reseaux.Radmin);
            List<string> ipsRadmin = radmin ? Reseaux.AdressesVpn(Reseaux.Radmin) : new List<string>();
            if (s == null)
            {
                pc.Children.Add(Ui.Note("Tes autres PC prennent leurs mises à jour sur celui-ci, tant que ce launcher est ouvert et que le partage est en marche : par le réseau de la maison (rien ne passe par Internet), et, si tu le permets ci-dessous, par Radmin VPN pour un PC qui est ailleurs. Seul un PC qui a le code peut prendre des fichiers, et seulement ceux de l'installation : ni tes réglages, ni tes journaux, ni tes sauvegardes. Tout ce qui passe est chiffré. Pendant que tu joues, rien n'est envoyé."));
                pc.Children.Add(Ui.Bouton("Partager les mises à jour", () => Agir(() => Partager()), "Principal", !E.Occupe));
                pc.Children.Add(Ui.Note("La première fois, ce PC lit toute l'installation pour noter l'empreinte de chaque fichier (quelques minutes) ; les fois suivantes, seulement ce qui a changé."));
            }
            else
            {
                List<string> ips = Protocole.AdressesIci();
                OffrePartage o = s.Offre;
                bool parRadmin = s.Vpns.Contains(Reseaux.Radmin) && ipsRadmin.Count > 0;
                pc.Children.Add(Ui.Puce("Bon", "Partage en marche : " + s.NomPc + (ips.Count > 0 ? " (" + string.Join(", ", ips) + ")" : "") + ", port " + s.Port + "."
                    + (parRadmin ? " Aussi par Radmin VPN : " + string.Join(", ", ipsRadmin) + "." : "")
                    + (o != null ? " " + Texte.Nombre(o.M.Fichiers.Count) + " fichiers, " + Texte.Taille(o.M.TailleTotale) + ", outil " + o.M.VersionOutil + (o.M.AUnLauncher ? ", launcher " + o.M.LauncherVersion : "") + "." : "")));
                pc.Children.Add(Ui.Txt("Le code à taper sur l'autre PC :", 14, "Doux"));
                TextBlock code = Ui.Etroit(CodePartage.Afficher(s.Code), 40, "Neon", true);
                code.Margin = new Thickness(0, 2, 0, 10);
                pc.Children.Add(code);
                textePartage = Ui.Txt(s.EtatTexte(), 14, "Doux");
                textePartage.Margin = new Thickness(0, 0, 0, 8);
                pc.Children.Add(textePartage);
                DemarrerMinuteurPartage();
                pc.Children.Add(Ui.Rangee(
                    Ui.Bouton("Arrêter le partage", () => Agir(() => ArreterPartage())),
                    Ui.Bouton("Changer le code…", () => Agir(() => ChangerCodePartage()), null, !E.Occupe)));
                pc.Children.Add(Ui.Note("Sur l'autre PC : launcher, page « Installation et mises à jour », « Chercher les PC qui partagent », choisis " + s.NomPc + " et tape ce code. S'il n'a pas encore le launcher : il le télécharge sur la page GitHub de HNH (« Releases »), puis, dans son onglet « Téléchargement », tape ce code. À la maison, la page http://" + s.NomPc + ":" + s.Port + "/"
                    + (ips.Count > 0 ? " (ou http://" + ips[0] + ":" + s.Port + "/)" : "") + " de son navigateur le lui rappelle, sans donner aucun fichier ; le jeu et l'outil ne passent que par le launcher, avec le code."
                    + (parRadmin ? " Un PC ailleurs, par Radmin VPN : « Chercher les PC qui partagent », ou tape " + ipsRadmin[0] + ", puis ce code (par Radmin VPN, rien sans le code : ni page, ni fichier, ni le nom de ce PC)." : "")));
            }
            // Radmin VPN : proposé si ce PC l'a (ou si c'est déjà permis).
            if (radmin || vpn)
            {
                var parVpn = new CheckBox { Content = "Partager aussi avec mes PC hors de la maison, par Radmin VPN", IsChecked = vpn, Margin = new Thickness(0, 10, 0, 2) };
                parVpn.Click += (o, e) => { bool oui = parVpn.IsChecked == true; Agir(() => ChangerPartageVpn(oui)); };
                pc.Children.Add(parVpn);
                if (!radmin) pc.Children.Add(Ui.Puce("Alerte", "Radmin VPN n'est pas en marche sur ce PC : lance-le et connecte-toi à ton réseau Radmin. Le partage y passera dès qu'il sera là."));
                else pc.Children.Add(Ui.Note("Adresse Radmin VPN de ce PC : " + string.Join(", ", ipsRadmin) + ". Le PC d'ailleurs doit avoir Radmin VPN, connecté au même réseau Radmin que celui-ci. Seuls les PC de ce réseau Radmin sont servis, et rien sans le code ; "
                    + ServeurPartage.EchecsVpnMax + " codes faux en 24 heures par Radmin VPN, et plus rien n'y passe jusqu'au prochain partage (la maison n'est pas touchée)."));
            }
            var auto = new CheckBox { Content = "Partager dès que le launcher s'ouvre", IsChecked = E.Reglages.PartageAuto, Margin = new Thickness(0, 6, 0, 0) };
            auto.Click += (o, e) => { E.Reglages.PartageAuto = auto.IsChecked == true; E.Reglages.Enregistrer(); };
            pc.Children.Add(auto);
            return c;
        }

        // Ce que le partage fait, redit chaque seconde sous le code.
        void DemarrerMinuteurPartage()
        {
            if (minuteurPartage == null)
            {
                minuteurPartage = new DispatcherTimer(DispatcherPriority.Background) { Interval = TimeSpan.FromSeconds(1) };
                minuteurPartage.Tick += (o, e) =>
                {
                    ServeurPartage s = E.Partage;
                    if (s == null) { minuteurPartage.Stop(); return; }
                    if (Page == 1 && E.Assistant == 0 && textePartage != null) textePartage.Text = s.EtatTexte();
                };
            }
            if (!minuteurPartage.IsEnabled) minuteurPartage.Start();
        }

        // ---------- Vérifier et réparer ----------

        FrameworkElement PageVerifier()
        {
            var p = Ui.Pile(Ui.Titre("Vérifier et réparer"));
            if (!E.InstallationPresente || E.M == null)
            {
                p.Children.Add(Ui.Carte(Ui.Txt(!E.InstallationPresente ? "Il n'y a pas encore d'installation à vérifier." : "Pour vérifier, il faut la source d'installation : c'est elle qui dit quels fichiers doivent être là, et c'est d'elle que viennent les fichiers réparés. " + PhraseMaj()),
                    Ui.Bouton("Choisir une source…", () => Aller(1)).Marge(0, 10, 0, 8)));
                return p;
            }
            long taille = E.M.TailleTotale;
            InfoDisque disque = E.Diag != null ? E.Diag.Disque : new InfoDisque();
            double debit = disque.Nvme ? 1500e6 : disque.EstSsd ? 450e6 : 130e6;
            p.Children.Add(Ui.Carte(
                Ui.Txt("La vérification compare chaque fichier installé à la liste de la source (" + Texte.Nombre(E.M.Fichiers.Count) + " fichiers, " + Texte.Taille(taille) + "). La réparation recopie depuis la source ce qui manque ou ce qui est abîmé. Rien n'est jamais supprimé, et tes réglages ne sont pas touchés."),
                Ui.Rangee(
                    Ui.Bouton("Vérification rapide", () => Agir(() => Verifier(false)), null, !E.Occupe),
                    Ui.Bouton("Vérification complète", () => Agir(() => Verifier(true)), null, !E.Occupe)).Marge(0, 12, 0, 0),
                Ui.Note("Rapide : tailles et dates, quelques secondes ; ne voit pas un fichier abîmé qui a gardé sa taille. Complète : relit tout et compare les empreintes SHA-256, environ " + Texte.Duree(Math.Max(5, taille / debit)) + " sur ce disque.")));
            Comparaison c = E.Verification;
            if (c != null)
            {
                var carte = Ui.Carte(Ui.Section("Résultat de la " + (c.Mode == Controle.Complet ? "vérification complète" : "vérification rapide") + " du " + c.Quand.ToString("dd/MM/yyyy à HH:mm", Texte.Fr)));
                var pc = (StackPanel)carte.Child;
                if (c.ToutBon) pc.Children.Add(Ui.Puce("Bon", "Les " + Texte.Nombre(c.Lignes.Count) + " fichiers sont bons (" + Texte.Duree(c.Secondes) + ")."));
                else
                {
                    pc.Children.Add(Ui.Puce("Mauvais", Texte.Pluriel(c.NombreManquants, "fichier manquant", "fichiers manquants") + ", " + Texte.Pluriel(c.NombreDifferents, "fichier abîmé ou différent", "fichiers abîmés ou différents")
                        + (c.NombreADeterminer > 0 ? ", " + Texte.Pluriel(c.NombreADeterminer, "fichier à contrôler", "fichiers à contrôler") + " (lance la vérification complète)" : "") + " ; " + Texte.Nombre(c.NombreAJour) + " bons."));
                    foreach (Ligne l in c.Lignes.Where(x => x.Etat != EtatFichier.AJour).Take(40))
                        pc.Children.Add(Ui.Note((l.Etat == EtatFichier.Manquant ? "Manquant : " : l.Etat == EtatFichier.Different ? "Abîmé ou différent : " : "À contrôler : ") + l.F.Chemin + (l.Detail.Length > 0 && l.Etat != EtatFichier.Manquant ? " (" + l.Detail + ")" : "")));
                    int reste = c.Lignes.Count(x => x.Etat != EtatFichier.AJour) - 40;
                    if (reste > 0) pc.Children.Add(Ui.Note("… et " + reste + " autres (liste complète dans le journal)."));
                    if (c.NombreACopier > 0)
                        pc.Children.Add(Ui.Bouton("Réparer " + Texte.Pluriel(c.NombreACopier, "fichier", "fichiers") + " (" + Texte.Taille(c.OctetsACopier) + ")", () => Agir(() => Reparer()), "Principal", !E.Occupe && E.SourceJoignable));
                    if (!E.SourceJoignable) pc.Children.Add(Ui.Note("La source n'est pas joignable : branche-la pour réparer."));
                }
                if (E.Reparation != null)
                    pc.Children.Add(Ui.Puce(E.Reparation.Echecs == 0 && !E.Reparation.Annule ? "Bon" : "Alerte", "Réparation : " + Texte.Pluriel(E.Reparation.Copies, "fichier remis", "fichiers remis") + (E.Reparation.Echecs > 0 ? ", " + E.Reparation.Echecs + " en échec" : "") + (E.Reparation.Annule ? " (arrêtée : elle reprendra où elle en était)" : "") + "."));
                if (c.NonListes.Count > 0)
                {
                    pc.Children.Add(Ui.Txt(Texte.Pluriel(c.NonListes.Count, "fichier présent n'est pas dans la liste de la source", "fichiers présents ne sont pas dans la liste de la source") + ". Ils sont seulement signalés, jamais supprimés :", 14.5, "Texte", true).Marge(0, 8, 0, 6));
                    pc.Children.Add(Ui.Note(string.Join("\n", c.NonListes.Take(20)) + (c.NonListes.Count > 20 ? "\n… et " + (c.NonListes.Count - 20) + " autres" : "")));
                }
                p.Children.Add(carte);
            }
            else p.Children.Add(Ui.Carte(Ui.Note(File.Exists(Installation.FichierDerniereVerification)
                ? "Dernière vérification enregistrée : " + File.GetLastWriteTime(Installation.FichierDerniereVerification).ToString("dd/MM/yyyy à HH:mm", Texte.Fr) + " (résultat dans " + Installation.FichierDerniereVerification + ")."
                : "Aucune vérification n'a encore été faite avec le launcher.")));
            return p;
        }

        // ---------- Diagnostic ----------

        FrameworkElement PageDiagnostic()
        {
            Diagnostic d = E.Diag;
            if (d == null)
            {
                return Ui.Pile(Ui.Titre("Diagnostic"), Ui.Carte(Ui.Note("Diagnostic en cours…")));
            }
            var p = Ui.Pile(Ui.Titre("Diagnostic", Ui.Rangee(
                Ui.Bouton("Refaire le diagnostic", () => Agir(() => RefaireDiagnostic()), null, !E.Occupe),
                Ui.Bouton("Créer un rapport…", () => Aller(6))).Marge(0, 12, 0, 0)));
            if (EnEssai) MontrerFin(p);
            // Chaque groupe a son dessin (croix, triangle, coche, anneau), ses mots et sa couleur.
            var lignes = new List<FrameworkElement>();
            var fin = Ui.Pile();
            Action<string, Gravite, string, string> groupe = (titre, g, couleur, siVide) =>
            {
                List<Constat> constats = d.De(g).ToList();
                if (constats.Count == 0 && siVide == null) return;
                // (Un groupe « bloque » ou « limite » qui n'a rien à dire est une bonne nouvelle :
                // il prend la coche et le liseré verts, ses mots restent les mêmes.)
                string teinte = constats.Count == 0 ? "Bon" : couleur;
                FrameworkElement tete = Ui.TitreEtat(teinte, titre);
                var c = Ui.Carte(tete);
                var pc = (StackPanel)c.Child;
                lignes.Add(tete);
                foreach (Constat k in constats) { FrameworkElement l = Ui.Puce(couleur, k.Texte); pc.Children.Add(l); lignes.Add(l); }
                if (constats.Count == 0) pc.Children.Add(Ui.Note(siVide));
                (g == Gravite.NonVerifie ? fin : p).Children.Add(Ui.AvecBarre(c, teinte));
                // (La coche d'un groupe vert se trace quand on arrive sur la page.)
                if (apparition && teinte == "Bon") Ambiance.Tracer(((FrameworkElement)tete.Tag).Tag as System.Windows.Shapes.Shape, Ui.LongueurCoche, 420, 260);
            };
            groupe("Ce qui bloque", Gravite.Bloque, "Mauvais", "Aucun blocage détecté pour HNH GPT.");
            groupe("Ce qui limite les performances", Gravite.Limite, "Alerte", "Rien de notable.");
            groupe("Ce qui est bon", Gravite.Bon, "Bon", "");
            groupe("Ce qui n'a pas pu être vérifié", Gravite.NonVerifie, "Doux", null);
            // (En arrivant sur la page, ces lignes apparaissent l'une après l'autre.)
            if (apparition) Ambiance.Cascade(lignes);
            fin.Children.Add(Ui.Carte(
                Ui.Section("Préréglage conseillé"),
                Ui.Txt(Diagnostic.NomPrereglage(d.Prereglage) + " : " + d.PrereglagePourquoi),
                Ui.Note("Seuils utilisés : " + d.OrigineSeuils + ". Ceux marqués « provisoire » n'ont pas encore été confirmés par une mesure.").Marge(0, 8, 0, 8)));
            var releve = Ui.Carte(Ui.Section("Dernière partie, en détail"));
            var pf = (StackPanel)releve.Child;

            // (Les remèdes et les journaux de l'ancien jeu ne disent rien de la version choisie : elle a les siens.)
            if (EnEssai) ProblemesPartie(p, fin, d);
            else
            {
            // Problèmes connus.
            var pb = Ui.Carte(Ui.Section("Problèmes connus et corrections"));
            var pp = (StackPanel)pb.Child;
            if (E.Problemes.Count == 0) pp.Children.Add(Ui.Puce("Bon", "Aucun problème connu n'a été reconnu sur ce PC."));
            foreach (ProblemeConnu k in E.Problemes)
            {
                pp.Children.Add(Ui.Puce(Couleur(k.G), k.Titre, 15.5));
                pp.Children.Add(Ui.Txt(k.Texte).Marge(Ui.Retrait, 0, 0, 8));
                var b = Ui.Rangee();
                foreach (Correction c in k.Corrections) { Correction cc = c; b.Children.Add(Ui.Bouton(c.Bouton, () => Agir(() => Corriger(cc)), c.Cle == "anciens-caches" ? "Danger" : null, !E.Occupe)); }
                if (b.Children.Count > 0) pp.Children.Add(b.Marge(Ui.Retrait, 0, 0, 6));
            }
            pp.Children.Add(Ui.Txt("Si le jeu plante au lancement", 15.5, "Texte", true).Marge(0, 10, 0, 6));
            pp.Children.Add(Ui.Note("Deux remèdes qui ne suppriment rien : les réglages et le cache sont seulement renommés, et se retrouvent si besoin."));
            var toujours = Ui.Rangee();
            foreach (Correction c in Hnh.Problemes.ToujoursProposees()) { Correction cc = c; toujours.Children.Add(Ui.Bouton(c.Bouton, () => Agir(() => Corriger(cc)), c.Cle == "anciens-caches" ? "Danger" : null, !E.Occupe)); }
            pp.Children.Add(toujours);
            p.Children.Add(pb);

            // Dernier plantage.
            DernierPlantage x = E.Plantage;
            var pl = Ui.Carte(Ui.Section("Dernière partie et dernier plantage"));
            var px = (StackPanel)pl.Child;
            if (x == null || x.Rien) px.Children.Add(Ui.Note("Aucun plantage à signaler."));
            else
            {
                if (x.Explications.Count == 0) px.Children.Add(Ui.Puce("Bon", DernierPlantage.SansPlantage));
                else if (x.PlantageAncien) px.Children.Add(Ui.Puce("Bon", DernierPlantage.SansPlantageRecent));
                foreach (Explication e in x.Explications)
                {
                    px.Children.Add(Ui.Puce("Alerte", e.TitreDate, 15.5));
                    px.Children.Add(Ui.Txt(e.Texte).Marge(Ui.Retrait, 0, 0, 4));
                    pf.Children.Add(Ui.Note(e.TitreDate + " Reconnu à : " + e.Indice + "."));
                }
                if (x.JournalJeu.Length > 0) pf.Children.Add(Ui.Note("Journal lu : " + Path.GetFileName(x.JournalJeu) + " (" + Texte.Taille(x.JournalTaille) + ", " + x.JournalDate.ToString("dd/MM/yyyy HH:mm", Texte.Fr) + "), " + x.NombreErreurs + " ligne(s) d'erreur."));
                foreach (string l in x.CartePerdue.Take(3)) pf.Children.Add(MonoLigne(l));
                foreach (string l in x.Paniques.Take(3)) pf.Children.Add(MonoLigne(l));
                if (x.Vidage != null) pf.Children.Add(Ui.Note("Fichier de vidage : " + Path.GetFileName(x.Vidage.Fichier) + ". " + x.Vidage.Resume()));
                if (x.Plantages.Count > 0) pf.Children.Add(Ui.Note("crashes.log, dernier enregistrement : " + x.Plantages[x.Plantages.Count - 1]));
                if (x.TexteLanceur.Count > 0)
                {
                    pf.Children.Add(Ui.Txt("Résumé de la dernière partie (le même que celui du lanceur)", 14.5, "Texte", true).Marge(0, 8, 0, 6));
                    pf.Children.Add(MonoLigne(string.Join("\n", x.TexteLanceur)));
                }
            }
            p.Children.Add(pl);
            }

            // Détail.
            if (pf.Children.Count > 1) fin.Children.Add(releve);
            fin.Children.Add(Ui.Carte(Ui.Section("Détail du matériel"), MonoLigne(d.VersTexte().Substring(Math.Max(0, d.VersTexte().IndexOf("DÉTAIL", StringComparison.Ordinal))))));
            p.Children.Add(Repli("details-diagnostic", L("Détails techniques", "Technical details"), L("Préréglage conseillé, dernière partie, matériel de ce PC.", "Recommended preset, last session, this PC’s hardware."), () => fin));
            return p;
        }

        static FrameworkElement MonoLigne(string texte)
        {
            var t = new TextBlock { Text = texte, FontFamily = Ui.Mono, FontSize = 13, Foreground = Ui.B("Doux"), TextWrapping = TextWrapping.Wrap, Margin = new Thickness(0, 0, 0, 8) };
            return t;
        }

        // ---------- Lancement ----------

        // Le profil du lanceur (« x », « s ») dit en clair.
        static string NomProfil(string profil)
        {
            switch ((profil ?? "").Trim().ToLowerInvariant())
            {
                case "x": case "series-x": return "Series X";
                case "s": case "series-s": return "Series S";
                default: return profil;
            }
        }

        static readonly string[] TextesPrereglages =
        {
            "Le jeu tel que sur Xbox Series X : la qualité maximale. Pour une carte de 16 Go de mémoire dédiée et 32 Go de RAM.",
            "Le profil Series X, image 1080p calculée en 960 × 540 par DLSS Performance. Pour une carte NVIDIA RTX de 12 Go et 32 Go de RAM.",
            "Le jeu tel que sur Xbox Series S : textures plus légères, scène en 1280 × 720, image 1080p. Pour une carte de 6 Go ou plus et 16 Go de RAM.",
            "Le profil Series S au plus léger : scène en 960 × 540 avec DLSS, 30 FPS au plus. Quand rien d'autre ne passe."
        };

        FrameworkElement PageLancement()
        {
            var p = Ui.Pile(Ui.Titre("Lancement"));
            if (!E.InstallationPresente)
            {
                p.Children.Add(Ui.Carte(Ui.Txt("HNH build n'est pas encore installé sur ce PC."), Ui.Bouton("Aller à « Installation et mises à jour »", () => Aller(1)).Marge(0, 10, 0, 8)));
                return p;
            }
            // (Le secours, l'ancienne base : l'interrupteur ramène à VODKA d'un clic.)
            if (E.Vodka.Paquets.Count > 0) p.Children.Add(CarteBase(!E.Occupe && !Programmes.JeuEnCours()));
            string conseille = E.Diag != null ? E.Diag.Prereglage : "";
            var grille = new System.Windows.Controls.Primitives.UniformGrid { Columns = 2 };
            for (int i = 0; i < ReglagesLanceur.Prereglages.Length; i++)
            {
                string cle = ReglagesLanceur.Prereglages[i];
                var r = new RadioButton
                {
                    Style = Ui.S("Choix"), GroupName = "prereglage", IsChecked = E.Prereglage == cle, IsEnabled = !E.Occupe,
                    Content = Ui.Pile(Ui.Txt(Diagnostic.NomPrereglage(cle) + (cle == conseille ? "  (conseillé pour ce PC)" : ""), 15.5, cle == conseille ? "Accent" : "Texte", true), Ui.Txt(TextesPrereglages[i], 14, "Doux"))
                };
                r.Click += (s, e) => Agir(() => ChoisirPrereglage(cle));
                grille.Children.Add(r);
            }
            var pre = Ui.Carte(Ui.Section("Préréglage graphique"), grille);
            var ppre = (StackPanel)pre.Child;
            if (!E.PrereglageChoisi) ppre.Children.Add(Ui.Note("Ce préréglage a été détecté d'après le matériel ; il n'est enregistré que si tu en choisis un."));
            bool connu = E.Pont != null && E.Pont.Valide ? E.Pont.PrereglageConnu : ReglagesLanceur.LanceurConnaitPrereglage(E.Racine);
            if (!connu)
                ppre.Children.Add(Ui.Puce("Alerte", "Le lanceur installé ne lit pas encore ce choix : il est enregistré, et une prochaine version de l'outil en tiendra compte. Aujourd'hui, le jeu se lance avec le profil du lanceur"
                    + (E.Pont != null && E.Pont.Valide && E.Pont.Profil.Length > 0 ? " (« " + NomProfil(E.Pont.Profil) + " »)." : ".")));
            p.Children.Add(pre);

            var fenetre = new CheckBox { Content = Ui.Pile(Ui.Txt("Fenêtré"), Ui.Txt("Le jeu s'ouvre dans une fenêtre au lieu du plein écran.", 13.5, "Doux")), IsChecked = !E.PleinEcran, IsEnabled = !E.Occupe };
            fenetre.Click += (s, e) => Agir(() => ChangerOption("PleinEcran", fenetre.IsChecked != true));
            var fps = new CheckBox { Content = Ui.Pile(Ui.Txt("Compteur FPS"), Ui.Txt("Affiche les images par seconde dans un coin de l'écran.", 13.5, "Doux")), IsChecked = E.CompteurFps, IsEnabled = !E.Occupe };
            fps.Click += (s, e) => Agir(() => ChangerOption("CompteurFps", fps.IsChecked == true));
            var diag = new CheckBox { Content = Ui.Pile(Ui.Txt("Mode diagnostic"), Ui.Txt("À cocher après un plantage de la carte graphique : le journal dira quelle commande l'a fait tomber. Un peu plus lent.", 13.5, "Doux")), IsChecked = E.DiagCarte, IsEnabled = !E.Occupe };
            diag.Click += (s, e) => Agir(() => ChangerOption("DiagCarte", diag.IsChecked == true));
            p.Children.Add(Ui.Carte(Ui.Section("Options"), fenetre, fps, diag));

            FrameworkElement jouer = Ui.BoutonJouer("JOUER", () => Agir(() => Jouer()), !E.Occupe && E.Charge, haloJouer);
            var lancer = Ui.Carte(Ui.Section("Lancer"));
            var pl = (StackPanel)lancer.Child;
            if (E.Pont != null && E.Pont.Valide)
            {
                pl.Children.Add(Ui.Puce(E.Pont.PreparationFaite && E.Pont.PreparationPerimee.Length == 0 ? "Bon" : "Alerte",
                    E.Pont.PreparationFaite
                        ? "Shaders préparés" + (E.Pont.PreparationDate.Length > 0 ? " le " + Texte.DateLisible(E.Pont.PreparationDate) : "") + (E.Pont.PreparationPerimee.Length > 0 ? ", mais à refaire : " + E.Pont.PreparationPerimee : ".")
                        : "Shaders pas encore préparés : le premier lancement saccadera. La préparation prend plusieurs minutes."));
                pl.Children.Add(Ui.Puce(E.Pont.RamLibreGo >= E.Pont.RamMinGo ? "Bon" : "Alerte", "Mémoire libre : " + E.Pont.RamLibreGo.ToString("0.0", Texte.Fr) + " Go (le jeu en demande " + E.Pont.RamMinGo + ")."));
                if (E.Pont.EnCours) pl.Children.Add(Ui.Puce("Alerte", "Le jeu ou l'outil tourne déjà."));
            }
            else if (E.Pont != null) pl.Children.Add(Ui.Puce("Alerte", "L'état du lanceur n'a pas pu être lu : " + E.Pont.Erreur));
            if (E.Reglages.CacheVideLe.Length > 0) pl.Children.Add(Ui.Puce("Alerte", "Le cache de shaders a été vidé le " + E.Reglages.CacheVideLe + " : la préparation est à refaire."));
            pl.Children.Add(Ui.RangeeCentree(jouer,
                Ui.Bouton("Préparer les shaders", () => Agir(() => PreparerShaders(false)), null, !E.Occupe && E.Charge),
                Ui.Bouton("Réglages avancés et banc d'essai", () => Agir(() => OuvrirAncienLanceur()), null, !E.Occupe)).Marge(0, 14, 0, 4));
            if (E.Pont != null && E.Pont.Valide && E.Pont.Commande.Length > 0) pl.Children.Add(MonoLigne("Commande : " + E.Pont.Commande));
            pl.Children.Add(Ui.Note("« Réglages avancés et banc d'essai » ouvre la fenêtre du lanceur d'origine (DLSS, génération d'images, textures, banc de mesure)."));
            p.Children.Add(lancer);
            if (E.DernierePartie.Count > 0) p.Children.Add(Ui.Carte(Ui.Section("Dernière partie lancée d'ici"), MonoLigne(string.Join("\n", E.DernierePartie))));
            return p;
        }

        // ---------- Rapport ----------

        FrameworkElement PageRapport()
        {
            var p = Ui.Pile(Ui.Titre("Rapport"));
            if (E.DossierRapport.Length == 0) E.DossierRapport = Rapport.DossierParDefaut(E.Racine);
            champRapport = new TextBox { Text = E.DossierRapport };
            System.Windows.Automation.AutomationProperties.SetName(champRapport, L("Dossier du rapport", "Report folder"));
            champRapport.TextChanged += (s, e) => E.DossierRapport = champRapport.Text;
            p.Children.Add(Ui.Carte(
                Ui.Txt(EnEssai ? RapportPartie.Contenu : "Un rapport est un fichier zip à donner à la personne qui t'aide : diagnostic du PC, journal du launcher, trois derniers journaux du jeu, dernier relevé de plantage, réglages, résultat de la dernière vérification."),
                Ui.Puce(EnEssai ? "Accent" : "Alerte", EnEssai ? RapportPartie.Avertissement : Rapport.Avertissement).Marge(0, 12, 0, 10),
                Ui.Champ("Dossier du rapport", ""),
                ChampDAbord(champRapport, Ui.Saisie(champRapport, Ui.Bouton("Parcourir…", () => { string d = ChoixDossier.Demander(Fenetre, "Choisir le dossier où ranger le rapport", champRapport.Text); if (d != null) champRapport.Text = d; }, null, !E.Occupe))),
                Ui.Bouton("Créer un rapport", () => Agir(() => CreerRapport()), "Principal", !E.Occupe)));
            ResultatRapport r = E.DernierRapport;
            if (r != null)
            {
                var c = Ui.Carte(Ui.Section(r.Reussi ? "Rapport créé" : "Le rapport n'a pas pu être créé"));
                var pc = (StackPanel)c.Child;
                if (r.Reussi)
                {
                    pc.Children.Add(Ui.Puce("Bon", r.Fichier + " (" + Texte.Taille(r.Taille) + ")"));
                    pc.Children.Add(Ui.Bouton("Ouvrir le dossier", () => Ouvrir(Path.GetDirectoryName(r.Fichier))));
                    pc.Children.Add(Ui.Txt("Contenu", 14.5, "Texte", true).Marge(0, 4, 0, 6));
                    pc.Children.Add(Ui.Note(string.Join("\n", r.Contenu)));
                    foreach (string n in r.Notes) pc.Children.Add(Ui.Note("À savoir : " + n));
                }
                else pc.Children.Add(Ui.Puce("Mauvais", r.Erreur));
                p.Children.Add(c);
            }
            return p;
        }

        // ---------- Journal ----------

        FrameworkElement PageJournal()
        {
            string f = Journal.FichierDuJour;
            var p = Ui.Pile(Ui.Titre("Journal",
                Ui.Pastille("Tout ce que fait le launcher est noté ici, et dans le fichier " + (f ?? "(pas encore de fichier)") + "."),
                Ui.Rangee(
                    Ui.Bouton("Ouvrir le dossier du journal", () => Ouvrir(Journal.Dossier), null, Journal.Dossier != null),
                    Ui.Bouton("Actualiser", () => Rafraichir())).Marge(0, 4, 0, 0)));
            string[] lignes = Journal.Dernieres(300);
            var t = new TextBox
            {
                Text = string.Join("\r\n", lignes), IsReadOnly = true, FontFamily = Ui.Mono, FontSize = 13, TextWrapping = TextWrapping.Wrap, AcceptsReturn = true,
                VerticalScrollBarVisibility = ScrollBarVisibility.Disabled, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled, Background = Ui.B("Carte"), BorderBrush = Ui.B("BordCarte"), Padding = new Thickness(14, 12, 14, 12)
            };
            System.Windows.Automation.AutomationProperties.SetName(t, L("Journal du launcher", "Launcher log"));
            p.Children.Add(t);
            return p;
        }

        // ---------- L'assistant de première installation ----------

        static readonly string[] EtapesAssistant =
        {
            "Contrôle de ce PC|Le launcher regarde si ce PC peut faire tourner HNH build.",
            "Dossier d'installation|Où ranger le jeu et l'outil : il faut un disque rapide (SSD) avec assez de place.",
            "Place sur le disque|Avant de copier quoi que ce soit, le launcher vérifie que tout tiendra.",
            "Copie des fichiers|Les fichiers sont copiés depuis la source ; chaque fichier est contrôlé (empreinte SHA-256) avant d'être accepté. Tu peux arrêter : la copie reprendra où elle en était.",
            "Vérification|Le launcher s'assure que tout est là, et que rien ne manque à l'outil pour démarrer.",
            "Préparation des shaders|L'outil prépare les effets graphiques pour ta carte : plusieurs minutes, une seule fois, pour éviter les saccades.",
            "Terminé|Le jeu est prêt."
        };

        FrameworkElement PageAssistant()
        {
            var p = Ui.Pile(Ui.Titre("Installation de HNH build", Ui.Pastille("Depuis la source : " + E.DossierSource)));
            for (int i = 0; i < EtapesAssistant.Length; i++)
            {
                int n = i + 1;
                string[] t = EtapesAssistant[i].Split('|');
                bool courante = n == E.Assistant, faite = n < E.Assistant;
                // (Étape faite : une coche ; en cours : un anneau plein ; à venir : un anneau pâle.)
                FrameworkElement tete = Ui.Puce(faite ? "Bon" : courante ? "Accent" : "Bord", n + ". " + t[0], 16);
                var carte = Ui.Carte(tete);
                var pc = (StackPanel)carte.Child;
                carte.Opacity = courante || faite ? 1 : 0.6;
                if (courante) { carte.BorderBrush = Ui.B("Accent"); pc.Children.Add(Ui.Txt(t[1], 14.5, "Doux").Marge(Ui.Retrait, 0, 0, 10)); ContenuEtape(n, pc); }
                else if (faite) carte.Padding = new Thickness(20, 12, 20, 4);
                if (apparition)
                {
                    // (En arrivant sur une étape : elle apparaît en fondu, et la coche de celle qui vient de finir se trace.)
                    if (courante) Ambiance.Entree(carte, 0, 8, 200);
                    else if (n == E.Assistant - 1) Ambiance.Tracer(((FrameworkElement)((DockPanel)tete).Children[0]).Tag as System.Windows.Shapes.Shape, Ui.LongueurCoche);
                }
                p.Children.Add(carte);
            }
            return p;
        }

        void ContenuEtape(int n, StackPanel pc)
        {
            var corps = new StackPanel { Margin = new Thickness(Ui.Retrait, 0, 0, 0) };
            pc.Children.Add(corps);
            Button annuler = Ui.Bouton("Annuler l'installation", () => Agir(() => QuitterAssistant()), null, !E.Occupe);
            switch (n)
            {
                case 1:
                    if (E.Diag == null) { corps.Children.Add(Ui.Note("Contrôle en cours…")); break; }
                    foreach (Constat k in E.Diag.De(Gravite.Bloque)) corps.Children.Add(Ui.Puce("Mauvais", k.Texte));
                    foreach (Constat k in E.Diag.De(Gravite.Limite)) corps.Children.Add(Ui.Puce("Alerte", k.Texte));
                    if (E.Diag.Nombre(Gravite.Bloque) == 0) corps.Children.Add(Ui.Puce("Bon", E.Diag.Nombre(Gravite.Limite) == 0 ? "Ce PC a tout ce qu'il faut." : "Rien ne bloque : l'installation peut continuer."));
                    else corps.Children.Add(Ui.Note("Tu peux installer quand même, mais le jeu ne démarrera pas tant que ces points ne sont pas réglés."));
                    corps.Children.Add(Ui.Rangee(Ui.Bouton("Continuer", () => AllerEtape(2), "Principal"), annuler).Marge(0, 8, 0, 0));
                    break;
                case 2:
                    champAssistant = new TextBox { Text = E.AssistantDossier };
                    champAssistant.TextChanged += (s, e) => E.AssistantDossier = champAssistant.Text;
                    corps.Children.Add(Ui.Saisie(champAssistant, Ui.Bouton("Parcourir…", () => { string d = ChoixDossier.Demander(Fenetre, "Choisir le dossier d'installation de HNH build", champAssistant.Text); if (d != null) champAssistant.Text = d; })));
                    corps.Children.Add(Ui.Note("Proposé : le disque de Windows s'il a la place, sinon le disque fixe le plus libre. À copier : " + (E.M != null ? Texte.Taille(E.M.TailleTotale) : "?") + "."));
                    corps.Children.Add(Ui.Rangee(Ui.Bouton("Continuer", () => Agir(() => AssistantPlace()), "Principal", !E.Occupe), Ui.Bouton("Retour", () => AllerEtape(1)), annuler));
                    break;
                case 3:
                    corps.Children.Add(Ui.Champ("Dossier", E.AssistantDossier));
                    corps.Children.Add(Ui.Puce(E.AssistantPlaceSuffit ? "Bon" : "Mauvais", E.AssistantPlace));
                    corps.Children.Add(Ui.Rangee(
                        Ui.Bouton("Copier les fichiers", () => Agir(() => AssistantCopie()), "Principal", E.AssistantPlaceSuffit && !E.Occupe),
                        Ui.Bouton("Choisir un autre dossier", () => AllerEtape(2), null, !E.Occupe), annuler).Marge(0, 8, 0, 0));
                    break;
                case 4:
                    corps.Children.Add(Ui.Note(E.Occupe ? "Copie en cours : l'avancement est en bas de la fenêtre." : E.AssistantResultat));
                    if (!E.Occupe) corps.Children.Add(Ui.Rangee(Ui.Bouton("Reprendre la copie", () => Agir(() => AssistantCopie()), "Principal"), annuler));
                    break;
                case 5:
                    corps.Children.Add(Ui.Puce(E.Comp != null && E.Comp.ToutBon ? "Bon" : "Alerte", E.AssistantResultat));
                    if (!E.Occupe) corps.Children.Add(Ui.Rangee(Ui.Bouton("Continuer", () => AllerEtape(6), "Principal")).Marge(0, 8, 0, 0));
                    break;
                case 6:
                    if (E.AssistantResultat.Length > 0) corps.Children.Add(Ui.Note(E.AssistantResultat));
                    corps.Children.Add(Ui.Rangee(
                        Ui.Bouton("Préparer les shaders maintenant", () => Agir(() => PreparerShaders(true)), "Principal", !E.Occupe),
                        Ui.Bouton("Plus tard", () => AllerEtape(7), null, !E.Occupe)));
                    corps.Children.Add(Ui.Note("« Plus tard » : la préparation se fera depuis la page « Version du jeu »."));
                    break;
                default:
                    corps.Children.Add(Ui.Puce("Bon", "HNH build est installé dans " + E.Racine + "."));
                    corps.Children.Add(Ui.Note("Préréglage retenu d'après le matériel : " + Diagnostic.NomPrereglage(E.Prereglage) + " (il se change dans « Version du jeu »). La prochaine fois, lance « " + Appli.NomExe + " » depuis ce dossier."));
                    corps.Children.Add(Ui.Rangee(Ui.Bouton("Terminer", () => Agir(() => QuitterAssistant()), "Principal")));
                    break;
            }
        }
    }
}
