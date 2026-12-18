// HNH Launcher : l'onglet « Téléchargement » (plan du 12 déc. 2026 vers 19h40 : « ils choisissent
// le dossier ou ils veulent mettre le jeu et ca installe tout tout seul »).
//  - Sur un PC sans le jeu : « Choisir le dossier » (NTFS, la place, ni Windows, ni les programmes, ni
//    OneDrive), le code affiché sur le PC qui partage, puis « Installer ». Le launcher cherche seul le PC qui partage sur
//    les cartes privées (la maison, puis Radmin VPN, 26.0.0.0/8) ; sinon, on tape son adresse. Le reste
//    est l'installation en un clic (InstallUnClic) : copie du jeu par le partage chiffré, HNH build,
//    réglages, raccourcis, « Prêt à jouer ».
//  - Sur le PC qui a le jeu (le PC qui partage) : « Ce PC partage le jeu », avec le code. Le partage
//    marche tant que le launcher est ouvert (il se relance à chaque ouverture), jamais pendant une partie.
//  - Depuis la 1.5.3 (décision I, EntrePc) : seulement « Installer le jeu » (dossier, disque ou archive de ce PC)
//    ou « Le jeu est installé sur ce PC » ; le partage et l'installation depuis un autre PC dorment ici.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;

namespace Hnh
{
    sealed partial class VuePrincipale
    {
        // (Le dernier onglet : les numéros des autres pages ne changent pas.)
        internal const int PageTelechargementNo = 8;

        string telDossier = "", telCode = "", telAdresse = "";
        bool telAdresseVisible;                    // la recherche n'a trouvé personne : on tape l'adresse
        List<PcPartage> telPcs;                    // plusieurs PC ont répondu : on choisit celui dont on a le code

        bool CePcALeJeu
        {
            get { return E.InstallationPresente && E.Racine.Length > 0 && File.Exists(Path.Combine(E.Racine, InstallJeu.DossierJeu, InstallJeu.NomConfig)); }
        }

        FrameworkElement PageTelechargement()
        {
            var p = Ui.Pile(Ui.Titre("Téléchargement"));
            // (1.6.0, H6 : la carte « HNH build » en haut, la mise à jour par GitHub ; PagesBuildGitHub.cs.)
            FrameworkElement build = ZoneBuildTelechargement();
            if (build != null) p.Children.Add(build);
            // (1.5.3, décision I : ni partage ni autre PC ; le jeu depuis ce PC, le launcher par la page GitHub.)
            if (!EntrePc.Permis)
            {
                // (Revue de la 1.5.3, B1 : le jeu installé sans HNH build, et ce launcher lancé depuis le pack : on peut
                // refaire l'installation avec le pack, qui apporte HNH build.)
                p.Children.Add(CePcALeJeu && !(LanceDepuisLePack && !InstallUnClic.HnhBuildLa(E.Racine)) ? CarteJeuSurCePc() : CarteInstallerJeu());
                return p;
            }
            if (CePcALeJeu)
            {
                p.Children.Add(CartePartageJeu());
                return p;
            }
            JournalInstallation enCours = InstallUnClic.EnCours();
            if (enCours != null)
                p.Children.Add(Ui.Carte(
                    Ui.Section("Une installation est commencée"),
                    Ui.Puce("Alerte", "Dans " + enCours.Destination + " : étape " + enCours.Etape + " sur " + InstallUnClic.NombreEtapes + (enCours.Message.Length > 0 ? ". " + enCours.Message : ".")),
                    Ui.Rangee(Ui.Bouton("Reprendre l'installation", () => Agir(() => InstallerLeJeu(enCours.Source)), "Principal", !E.Occupe))));
            p.Children.Add(CarteTelechargement());
            return p;
        }

        FrameworkElement CarteTelechargement()
        {
            long besoin = InstallJeu.BesoinReference(InstallUnClic.CoucheParDefaut);
            var c = Ui.Carte(
                Ui.Section("Installer le jeu sur ce PC"),
                Ui.Txt("Choisis le dossier où mettre le jeu, tape le code affiché sur le PC qui partage, puis « Installer ». Le launcher trouve le PC qui partage, copie le jeu, installe HNH build, règle ce PC et crée les raccourcis du bureau."),
                Ui.Note("Le jeu vient du PC qui partage, à la maison ou par Radmin VPN, chiffré et protégé par le code : il ne se télécharge jamais depuis Internet. Le jeu de ce PC-là n'est que lu."));
            var pc = (StackPanel)c.Child;

            // 1. Le dossier.
            pc.Children.Add(Ui.Section("1. Le dossier du jeu").Marge(0, 10, 0, 6));
            pc.Children.Add(Ui.Rangee(
                Ui.Txt(telDossier.Length > 0 ? telDossier : "Aucun dossier choisi (il faut environ " + Texte.Taille(besoin) + ").", 14.5, telDossier.Length > 0 ? "Texte" : "Doux").Marge(0, 6, 14, 0),
                Ui.Bouton("Choisir le dossier", () => ChoisirDossierTelechargement(), telDossier.Length == 0 ? "Principal" : null, !E.Occupe)));
            bool dossierBon = false;
            if (telDossier.Length > 0)
            {
                string conseil;
                long dejaLa = 0;
                try { JournalInstallation j = JournalInstallation.Lire(telDossier); if (j != null) dejaLa = j.OctetsFaits; } catch (InstallRefusee) { }
                string refus = InstallJeu.RefusDossier(telDossier, Math.Max(0, besoin - dejaLa), out conseil);
                dossierBon = refus == null;
                if (refus != null)
                {
                    pc.Children.Add(Ui.Puce("Mauvais", refus));
                    pc.Children.Add(Ui.Txt(conseil, 14.5).Marge(Ui.Retrait, 0, 0, 4));
                }
                else
                {
                    string racine = Path.GetPathRoot(telDossier) ?? "";
                    InfoDisque disque = Disques.Pour(racine);
                    pc.Children.Add(Ui.Puce(disque.EstDisqueDur ? "Alerte" : "Bon", disque.Phrase + ", " + Texte.Taille(Chemins.PlaceLibre(Directory.Exists(telDossier) ? telDossier : racine)) + " libres ; il faut environ " + Texte.Taille(Math.Max(0, besoin - dejaLa)) + "."
                        + (disque.EstDisqueDur ? " C'est un disque dur : un SSD est fortement conseillé (chargements, textures)." : "")));
                }
            }

            // 2. Le code.
            pc.Children.Add(Ui.Section("2. Le code affiché sur le PC qui partage").Marge(0, 12, 0, 6));
            var champCode = new TextBox { Text = telCode, MaxLength = 16, CharacterCasing = CharacterCasing.Upper, FontSize = 20, MinWidth = 260 };
            champCode.TextChanged += (s, e) => telCode = champCode.Text;
            pc.Children.Add(Ui.Rangee(champCode));
            pc.Children.Add(Ui.Note("Il s'affiche dans le launcher du PC qui partage, onglet « Téléchargement » : « Ce PC partage le jeu »."));

            // (La recherche n'a trouvé personne, ou on préfère taper l'adresse : Radmin VPN 26.x, ou la maison.)
            if (telAdresseVisible || telAdresse.Length > 0)
            {
                var champAdresse = new TextBox { Text = telAdresse, MaxLength = 120, MinWidth = 260 };
                champAdresse.TextChanged += (s, e) => telAdresse = champAdresse.Text;
                pc.Children.Add(Ui.Champ("L'adresse du PC qui partage (Radmin VPN : 26.…, à la maison : 192.168.…)", "").Marge(0, 10, 0, 4));
                pc.Children.Add(Ui.Rangee(champAdresse));
            }
            if (telPcs != null && telPcs.Count > 1)
            {
                pc.Children.Add(Ui.Txt("Plusieurs PC partagent : choisis celui dont tu as le code.", 14.5).Marge(0, 10, 0, 4));
                foreach (PcPartage x in telPcs)
                {
                    PcPartage ce = x;
                    pc.Children.Add(Ui.Rangee(Ui.Puce("Bon", x.Texte).Marge(0, 6, 14, 0), Ui.Bouton("Installer depuis ce PC", () => Agir(() => InstallerDepuis(ce.Adresse, ce.Ip)), null, !E.Occupe && dossierBon)));
                }
            }

            // 3. Installer.
            pc.Children.Add(Ui.Rangee(Ui.Bouton("Installer", () => Agir(() => InstallerTelechargement()), "Principal", !E.Occupe && dossierBon)).Marge(0, 14, 0, 6));
            pc.Children.Add(Ui.Note("Pas sur le même réseau ? 1. Installe Radmin VPN depuis son site officiel, radmin-vpn.com. 2. Dans Radmin VPN, « Réseau », « Rejoindre un réseau », avec le nom et le mot de passe qu'on te donne. 3. Reviens ici, puis « Installer »."));
            pc.Children.Add(Ui.Note("Ce launcher vient de la page GitHub du projet (dépôt « hnh-build », page « Releases ») ; le jeu n'y est jamais."));
            pc.Children.Add(Ui.Rangee(Ui.Bouton("Autre source : un disque ou une archive", () => Aller(1), null, !E.Occupe)).Marge(0, 6, 0, 0));
            return c;
        }

        void ChoisirDossierTelechargement()
        {
            string d = ChoixDossier.Demander(Fenetre, "Choisir le dossier où mettre le jeu", telDossier);
            if (d == null) return;
            telDossier = InstallJeu.DossierInstallation(d);
            Rafraichir();
        }

        // « Installer » : le PC qui partage, cherché sur les cartes privées (maison, Radmin VPN), ou l'adresse tapée.
        async Task InstallerTelechargement()
        {
            if (!PretAInstaller()) return;
            if (telAdresse.Trim().Length > 0)
            {
                string a = AdresseReseau.DepuisSaisie(telAdresse);
                if (a == null) { Dire("Cette adresse n'est pas lisible : tape l'adresse Radmin VPN du PC qui partage (26.…) ou son adresse à la maison (192.168.…).", "Alerte"); return; }
                await InstallerDepuis(a, "");
                return;
            }
            List<PcPartage> l = await Travailler("Recherche du PC qui partage (maison et Radmin VPN)", false, (s, a) => Decouverte.Chercher(AdresseReseau.PortParDefaut, 1500));
            if (l == null) return;
            // (Le jeu ne passe que par la maison ou Radmin VPN ; ce PC lui-même n'est pas proposé.)
            List<PcPartage> pcs = l.Where(x => (x.Par.Length == 0 || x.Par == Reseaux.Radmin) && !string.Equals(x.Nom, Environment.MachineName, StringComparison.OrdinalIgnoreCase)).ToList();
            if (pcs.Count == 0)
            {
                telAdresseVisible = true;
                Rafraichir();
                Dire("Le PC qui partage n'a pas répondu. Sur ce PC-là : launcher ouvert, onglet « Téléchargement », « Ce PC partage le jeu ». À distance : ce PC connecté à son réseau Radmin VPN, ou tape son adresse Radmin (26.…), puis « Installer ».", "Alerte");
                return;
            }
            if (pcs.Count > 1) { telPcs = pcs; Rafraichir(); return; }
            await InstallerDepuis(pcs[0].Adresse, pcs[0].Ip);
        }

        bool PretAInstaller()
        {
            string conseil;
            string refus = telDossier.Length == 0 ? "Choisis d'abord le dossier où mettre le jeu." : InstallJeu.RefusDossier(telDossier, 0, out conseil);
            if (refus != null) { Dire(refus, "Alerte"); return false; }
            if (CodePartage.Normaliser(telCode) == null) { Dire("Tape le code affiché sur le PC qui partage : 10 caractères, lettres et chiffres (sans 0, 1, I ni O).", "Alerte"); return false; }
            return true;
        }

        Task InstallerDepuis(string adresse, string ip)
        {
            if (!PretAInstaller()) return Task.FromResult(0);
            string code = CodePartage.Normaliser(telCode);
            telCode = "";
            telPcs = null;
            return InstallerLeJeu(adresse, code, ip, telDossier);
        }

        // (1.5.3) Le jeu est déjà sur ce PC : rien à télécharger.
        FrameworkElement CarteJeuSurCePc()
        {
            return Ui.Carte(
                Ui.Section("Le jeu est installé sur ce PC"),
                Ui.Champ("Dossier", E.Racine),
                Ui.Txt("Rien à télécharger : le jeu est là. Ce launcher ne donne rien à un autre PC et ne prend rien sur un autre PC."),
                Ui.Note((MajParGitHubIci ? "Les nouvelles versions arrivent par la carte « HNH build » ci-dessus, depuis la page GitHub du projet (dépôt « hnh-build », page « Releases ») ; le jeu n'y est jamais." : "Une nouvelle version du launcher se prend sur la page GitHub du projet (dépôt « hnh-build », page « Releases ») ; le jeu n'y est jamais.") + " Sur un autre PC, le jeu s'installe depuis un disque, une archive ou un dossier de cet autre PC."));
        }

        // Sur le PC qui a le jeu : « Ce PC partage le jeu », avec le code (le partage de 1.4.0).
        FrameworkElement CartePartageJeu()
        {
            ServeurPartage s = E.Partage;
            bool joue = Programmes.JeuEnCours();
            if (s == null)
                return Ui.Carte(
                    Ui.Section("Partager le jeu avec les autres PC"),
                    Ui.Txt("Ce PC a le jeu. Pour l'installer sur un autre PC, lance le partage : il affiche le code à taper là-bas."),
                    Ui.Note("Il marche tant que ce launcher est ouvert (il se relance à chaque ouverture), jamais pendant une partie. Le jeu ne vient jamais d'un site, d'un serveur de stockage ni de GitHub : il vient du PC qui partage, chiffré, avec le code. À la maison, il passe par le réseau de la maison ; ailleurs, par Radmin VPN, à travers la connexion Internet des deux PC (cela peut prendre des heures ; évite une connexion limitée en données)."),
                    joue ? Ui.Puce("Alerte", "Le jeu tourne : le partage se lance quand il est fermé.") : null,
                    Ui.Rangee(Ui.Bouton("Partager le jeu", () => Agir(async () => { E.Reglages.PartageAuto = true; E.Reglages.Enregistrer(); await Partager(); }), "Principal", !E.Occupe && !joue)));
            List<string> radmin = Reseaux.AdressesVpn(Reseaux.Radmin).ToList();
            bool parRadmin = s.Vpns.Contains(Reseaux.Radmin) && radmin.Count > 0;
            TextBlock code = Ui.Etroit(CodePartage.Afficher(s.Code), 40, "Neon", true);
            code.Margin = new Thickness(0, 2, 0, 10);
            return Ui.Carte(
                Ui.Section("Ce PC partage le jeu"),
                Ui.Txt("Le code à taper sur l'autre PC (onglet « Téléchargement ») :", 14, "Doux"),
                code,
                joue ? Ui.Puce("Alerte", "Le jeu tourne : rien n'est envoyé pendant la partie. Les copies attendent, puis reprennent seules.") : null,
                Ui.Note("Le partage marche tant que ce launcher est ouvert, jamais pendant une partie."
                    + (parRadmin ? " Aussi par Radmin VPN : " + string.Join(", ", radmin) + "." : " À distance : coche « Partager aussi avec mes PC hors de la maison, par Radmin VPN » (page « Installation et mises à jour »).")),
                Ui.Rangee(Ui.Bouton("Réglages du partage", () => Aller(1), null, !E.Occupe)));
        }
    }
}
