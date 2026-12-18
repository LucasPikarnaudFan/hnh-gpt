// HNH Launcher : ce que font les boutons. Chaque action qui change quelque chose est d'abord
// confirmée dans la fenêtre, puis notée au journal.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Threading;

namespace Hnh
{
    sealed partial class VuePrincipale
    {
        public string MessageDemarrage;        // ce que la mise à jour du launcher a à dire
        public string ArgumentsRelance = "";   // repassés au launcher relancé après sa mise à jour
        public string ExeMateriel;             // (essai) un autre programme pour la commande « hardware »

        void Redessiner() { Dispatcher.BeginInvoke(DispatcherPriority.Background, new Action(Rafraichir)); }

        static KeyValuePair<string, object> Cle(string nom, object valeur) { return new KeyValuePair<string, object>(nom, valeur); }

        // ---------- Démarrage ----------

        public async Task Demarrer()
        {
            Journal.LigneAjoutee += l => JournalChange();
            Rafraichir();
            if (MessageDemarrage != null) Dire(MessageDemarrage, MessageDemarrage.Contains("échoué") || MessageDemarrage.Contains("pas abouti") ? "Mauvais" : "Bon");
            await TourDHorizon();
            IconeDeLaFenetre();
            // (Rien d'installé sur ce PC : l'onglet « Téléchargement », plan du 12 déc. Raccourci « GTA 6 » : la partie.)
            if (!E.InstallationPresente) Aller(PageTelechargementNo);
            else if (JouerAuDemarrage) await JouerParLeRaccourci();
            if (!E.JeuLance && !LancementVodka.VodkaTourne()) await MajGpt();
        }

        // (1.5.3, décision I : "partage_auto" est ignoré, même à true ; plus aucun port en écoute.)
        internal bool PartageAuDemarrage { get { return EntrePc.Permis && E.Reglages.PartageAuto && E.InstallationPresente && E.Partage == null; } }

        internal async Task PartagerAuDemarrage()
        {
            if (!E.Reglages.PartageAuto || E.Partage != null) return;
            if (!EntrePc.Permis) { Journal.Info("Partage au démarrage : ignoré (\"partage_auto\" vaut true, mais ce launcher ne partage plus rien depuis la 1.5.3)."); return; }
            if (PartageAuDemarrage)
            {
                if (Programmes.JeuEnCours()) Dire("Le jeu tourne : le partage des mises à jour n'a pas été lancé (il relit les fichiers de l'installation). Lance-le depuis « Installation et mises à jour » une fois le jeu fermé.", "Accent");
                else await Partager(true);
            }
        }

        public async Task TourDHorizon()
        {
            await Travailler("Tour d'horizon : fichiers, source, matériel", false, (s, a) => { Horizon.ToutLire(E, s, a, Redessiner, ExeMateriel); return true; });
            Rafraichir();
        }

        async Task DemanderArret()
        {
            if (E.Arret == null || E.Arret.IsCancellationRequested) return;
            if (E.JeuLance && !await Demander("Arrêter le jeu ?", "Le jeu sera fermé de force, comme avec le bouton « Arrêter » du lanceur : ce qui n'est pas sauvegardé dans la partie est perdu.", "Arrêter le jeu", "Laisser tourner", true)) return;
            if (E.Arret == null) return;
            E.Arret.Cancel();
            activiteArret.IsEnabled = false;
            activiteArret.Content = "Arrêt en cours…";
        }

        public void Ouvrir(string chemin)
        {
            if (string.IsNullOrEmpty(chemin)) return;
            try
            {
                if (!chemin.StartsWith("https://", StringComparison.OrdinalIgnoreCase)) Directory.CreateDirectory(chemin);
                Process.Start(new ProcessStartInfo(chemin) { UseShellExecute = true });
                Journal.Info("Ouvert à la demande : " + chemin);
            }
            catch (Exception e) { Dire("Impossible d'ouvrir " + chemin + " : " + e.Message, "Mauvais"); }
        }

        // Ce qui doit être fermé avant de toucher aux fichiers. Rend null si rien ne gêne.
        string Gene(bool outil)
        {
            if (Programmes.JeuEnCours()) return "Le jeu ou l'outil tourne : ferme-le d'abord.";
            if (outil && Programmes.AncienLanceurOuvert()) return "La fenêtre du lanceur d'origine (HNH build) est ouverte : ferme-la d'abord, elle se sert des fichiers de l'outil.";
            return null;
        }

        // ---------- Source et installation ----------

        async Task ChangerSource(string dossier)
        {
            if (!EntrePc.Permis && EntrePc.DUnAutrePc(dossier)) { Dire("Ce dossier est sur un autre PC. " + EntrePc.Phrase, "Alerte"); return; }
            E.DossierSource = Sources.Propre(dossier);
            E.Reglages.Source = E.DossierSource;
            E.Reglages.Enregistrer();
            await RechercherMaj(false);
        }

        async Task ChangerInstallation(string dossier)
        {
            string d = Chemins.Propre(dossier);
            if (d.Length == 0 || !Path.IsPathRooted(d)) { Dire("Indique un dossier complet, par exemple D:\\GTA6-PC.", "Alerte"); return; }
            // (Le partage sert l'installation d'avant : il s'arrête.)
            if (E.Partage != null && !Chemins.Memes(E.Partage.Racine, d)) { FinPartage(); Dire("Le partage des mises à jour est arrêté : il servait l'installation d'avant.", "Accent"); }
            E.Racine = d;
            E.InstallationPresente = Installation.EstUneInstallation(d);
            E.Reglages.Installation = d;
            E.Reglages.Enregistrer();
            E.Verification = null;
            E.Reparation = null;
            Horizon.ChoisirJournal(E);
            await TourDHorizon();
        }

        async Task ConnecterPartage()
        {
            var sd = E.Source as SourceDossier;
            if (sd == null || Fenetre == null) return;
            if (!EntrePc.Permis) { Dire(EntrePc.Phrase, "Alerte"); return; }   // (1.5.3, décision I, revue M3)
            // (C'est Windows qui montre sa boîte de connexion ; rien n'est lu ni gardé ici.)
            int code = sd.ConnecterPartage(new System.Windows.Interop.WindowInteropHelper(Fenetre).Handle);
            if (code != 0) Dire("Windows n'a pas pu se connecter au dossier réseau (code " + code + ").", "Alerte");
            await RechercherMaj(false);
        }

        async Task RechercherMaj(bool lire)
        {
            await Travailler("Recherche des mises à jour", false, (s, a) => { Horizon.LireSource(E, lire ? Controle.Rapide : Controle.Immediat, s, a); E.Reglages.Enregistrer(); return true; });
            Rafraichir();
        }

        async Task AppliquerMaj()
        {
            Comparaison c = E.Comp;
            if (c == null || c.NombreACopier == 0 || E.Source == null) return;
            bool outil = c.ACopier.Any(l => l.F.Partie == "outil");
            string gene = Gene(outil);
            if (gene != null) { Dire(gene, "Alerte"); return; }
            List<BesoinPlace> besoins = Installation.Place(c);
            string manque = Installation.ManquePlace(besoins);
            if (manque != null) { Dire(manque, "Mauvais"); return; }
            string v = Installation.VersionOutil(E.Racine);
            int? sens = Installation.ComparerVersionsOutil(c.M.VersionOutil, v);
            string texte = Texte.Pluriel(c.NombreACopier, "fichier", "fichiers") + " (" + Texte.Taille(c.OctetsACopier) + ") vont être copiés de « " + E.Source.Description + " » vers « " + E.Racine + " ». "
                + "Tes réglages, tes journaux et les fichiers que la source ne connaît pas ne sont pas touchés. " + Installation.TextePlace(besoins);
            if (sens.HasValue && sens.Value < 0)
            {
                if (!await Demander("Revenir à une version plus ancienne ?", "La source contient l'outil " + c.M.VersionOutil + ", plus ancien que celui installé ici (" + v + "). " + texte, "Revenir à la version de la source", "Annuler", true)) return;
            }
            else if (!await Demander("Mettre à jour ?", texte, "Mettre à jour")) return;
            BilanCopie b = await Travailler("Mise à jour depuis la source", true, (s, a) => Horizon.Installer(E, c, s, a));
            if (b == null) return;
            Dire(b.Annule ? "Mise à jour arrêtée : " + b.Copies + " fichier(s) copié(s). Elle reprendra où elle en était."
                : b.Echecs > 0 ? "Mise à jour incomplète : " + b.Copies + " fichier(s) copié(s), " + b.Echecs + " en échec. " + b.Erreurs[0]
                : "Mise à jour faite : " + Texte.Pluriel(b.Copies, "fichier copié", "fichiers copiés") + " (" + Texte.Taille(b.Octets) + " en " + Texte.Duree(b.Secondes) + ").", b.Annule || b.Echecs > 0 ? "Alerte" : "Bon");
            await TourDHorizon();
        }

        async Task PreparerSource()
        {
            string d = Chemins.Propre(E.DossierSourceAPreparer);
            if (d.Length == 0 || !Path.IsPathRooted(d)) { Dire("Indique le dossier où préparer la source (disque externe, clé USB, dossier réseau).", "Alerte"); return; }
            if (Programmes.JeuEnCours()) { Dire("Le jeu ou l'outil tourne : ferme-le d'abord, ses fichiers ne doivent pas changer pendant la copie.", "Alerte"); return; }
            if (!await Demander("Préparer une source d'installation ?", "L'installation de « " + E.Racine + " » va être copiée dans « " + d + " » (le jeu et l'outil ; pas tes réglages, ni tes journaux, ni les fichiers de secours). "
                + "Ce qui s'y trouve déjà et n'a pas changé n'est pas recopié. La copie peut être arrêtée et reprise.", "Préparer la source")) return;
            var o = new OptionsPreparation { Installation = E.Racine, Source = d, EtiquetteJeu = E.EtiquetteJeu, RelireApres = E.RelireSource };
            BilanPreparation b = await Travailler("Préparation de la source", true, (s, a) => Installation.PreparerSource(o, s, a));
            if (b == null) return;
            E.DerniereSource = b;
            E.Reglages.DerniereSourcePreparee = d;
            E.Reglages.Enregistrer();
            Dire(b.Message, b.Reussi ? "Bon" : "Alerte");
            Rafraichir();
        }

        async Task MettreAJourLanceur(bool demander)
        {
            if (E.Maj == null || !E.Maj.Disponible || E.Source == null || E.M == null) return;
            if (demander && !await Demander("Mettre à jour le launcher ?", "Version " + E.M.LauncherVersion + " à la place de la " + Appli.VersionTexte + ". Le launcher se ferme, le nouveau fichier est contrôlé, mis en place puis relancé. Si le nouveau ne démarre pas, l'ancien revient tout seul.", "Mettre à jour")) return;
            string raison = await Travailler("Mise à jour du launcher", true, (s, a) => MajLanceur.Lancer(E.Source, E.M, E.Reglages, ArgumentsRelance, s, a) ?? "");
            if (raison == null) return;
            if (raison.Length == 0)
            {
                // Le programme de mise à jour attend que le launcher se ferme.
                if (Fenetre != null) Fenetre.Close();
                if (Application.Current != null) Application.Current.Shutdown();
                return;
            }
            Dire("La mise à jour du launcher n'a pas été faite, rien n'a été remplacé : " + raison, "Mauvais");
        }

        // ---------- Les mises à jour d'un PC à l'autre, par le réseau de la maison ----------
        // (Le code n'est jamais écrit au journal : ni dans Dire, ni dans Demander, qui y vont.)

        // Le code du partage et son sel, gardés dans les réglages ; tirés au hasard la première fois.
        string CodeDuPartage(out byte[] sel)
        {
            string code = CodePartage.Normaliser(CodePartage.Lire(E.Reglages.PartageCode));
            sel = Protocole.Hex(E.Reglages.PartageSel, 32) ? Protocole.DeHex(E.Reglages.PartageSel) : null;
            if (code != null && sel != null) return code;
            return NouveauCodePartage(out sel);
        }

        string NouveauCodePartage(out byte[] sel)
        {
            string code = CodePartage.Nouveau();
            sel = Protocole.Octets(16);
            string protege = CodePartage.Proteger(code);
            if (protege.Length == 0) throw new InvalidOperationException("le code du partage n'a pas pu être gardé sur ce PC");
            E.Reglages.PartageCode = protege;
            E.Reglages.PartageSel = Texte.Hex(sel);
            E.Reglages.Enregistrer();
            Journal.Info("Nouveau code de partage tiré au hasard (gardé chiffré dans les réglages).");
            return code;
        }

        // Les VPN par lesquels ce PC partage aussi (réglage) : « Radmin VPN », ou aucun.
        string[] VpnsPermis() { return E.Reglages.PartageVpn.Length > 0 ? new[] { E.Reglages.PartageVpn } : new string[0]; }

        // « auto » : à l'ouverture du launcher.
        async Task Partager(bool auto = false)
        {
            if (!EntrePc.Permis) { Journal.Info("Partage : pas lancé (ce launcher ne partage plus rien depuis la 1.5.3)."); return; }
            if (E.Partage != null) return;
            if (!E.InstallationPresente) { Dire("Il n'y a pas d'installation à partager sur ce PC.", "Alerte"); return; }
            if (Programmes.JeuEnCours()) { Dire("Le jeu ou l'outil tourne : le partage se prépare quand il est fermé (il relit les fichiers de l'installation).", "Alerte"); return; }
            // (1.5.1, contrôle qualité du 12 déc. 2026, critère 4 : le launcher ne lit ni ne règle plus la sécurité
            // de Windows ; plus aucune question avant de partager.)
            byte[] sel;
            string code = CodeDuPartage(out sel);
            string racine = E.Racine;
            string[] vpns = VpnsPermis();
            ServeurPartage s = await Travailler("Préparation du partage", false, (suivi, arret) =>
            {
                var serveur = new ServeurPartage(racine, code, sel) { Vpns = vpns };
                try
                {
                    serveur.Construire(suivi, arret);
                    serveur.Demarrer();
                    return serveur;
                }
                catch
                {
                    serveur.Dispose();
                    throw;
                }
            });
            if (s == null) return;
            E.Partage = s;
            bool parVpn = s.Vpns.Length > 0 && Reseaux.A(Reseaux.Radmin);
            Dire("Partage en marche : tes autres PC peuvent prendre leurs mises à jour sur " + s.NomPc + (parVpn ? ", aussi par Radmin VPN (" + string.Join(", ", Reseaux.AdressesVpn(Reseaux.Radmin)) + ")" : "")
                + " (le code est affiché dans « Installation et mises à jour »). " + SiUnPcNeTrouvePas, "Bon");
            Rafraichir();
        }

        // Ce qu'il faut vérifier quand un autre PC ne trouve pas celui-ci (1.5.1, contrôle qualité du 12 déc. 2026,
        // critère 4 : à la place de l'état lu dans Windows et du bouton qui le réglait, retirés).
        internal const string SiUnPcNeTrouvePas = "Si un autre PC ne trouve pas celui-ci, vérifie : ce PC allumé, « HNH Launcher » ouvert avec le partage en marche ; à la maison, les deux PC sur le même réseau ; à distance, Radmin VPN connecté des deux côtés ; et le bon code.";

        // Partager aussi par Radmin VPN (oui ou non) : gardé, et appliqué tout de suite si le partage tourne.
        Task ChangerPartageVpn(bool oui)
        {
            E.Reglages.PartageVpn = oui ? Reseaux.Radmin : "";
            E.Reglages.Enregistrer();
            if (E.Partage != null) E.Partage.Vpns = VpnsPermis();
            Journal.Info(oui ? "Partage : permis aussi par Radmin VPN." : "Partage : réseau de la maison seulement (plus par Radmin VPN).");
            if (oui)
            {
                if (!Reseaux.A(Reseaux.Radmin)) Dire("Radmin VPN n'est pas en marche sur ce PC : lance-le et connecte-toi à ton réseau Radmin. Le partage y passera dès qu'il sera là.", "Alerte");
                else Dire("Partage permis aussi par Radmin VPN. " + SiUnPcNeTrouvePas, "Bon");
            }
            Rafraichir();
            return Task.FromResult(0);
        }

        async Task ArreterPartage()
        {
            ServeurPartage s = E.Partage;
            if (s == null) return;
            if (s.EnvoieQuelqueChose && !await Demander("Arrêter le partage ?", "Un autre PC est en train de copier des fichiers depuis celui-ci. S'il s'arrête maintenant, sa copie reprendra où elle en était quand le partage sera relancé.", "Arrêter le partage", "Continuer")) return;
            FinPartage();
            Dire("Partage arrêté : tes autres PC ne peuvent plus prendre de fichiers sur ce PC.", "Accent");
            Rafraichir();
        }

        async Task ChangerCodePartage()
        {
            if (!await Demander("Changer le code du partage ?", "Un nouveau code est tiré au hasard. Les PC qui se servaient de l'ancien devront taper le nouveau, une fois.", "Changer le code")) return;
            bool enMarche = E.Partage != null;
            FinPartage();
            byte[] sel;
            NouveauCodePartage(out sel);
            if (enMarche) await Partager();
            else Rafraichir();
        }

        // À la fermeture du launcher (et quand on arrête) : plus rien n'écoute.
        public void FinPartage()
        {
            ServeurPartage s = E.Partage;
            E.Partage = null;
            if (minuteurPartage != null) minuteurPartage.Stop();
            if (s != null) s.Dispose();
        }

        async Task ChercherPc()
        {
            if (!EntrePc.Permis) { Dire(EntrePc.Phrase, "Alerte"); return; }
            List<PcPartage> l = await Travailler("Recherche des PC qui partagent", false, (s, a) => Decouverte.Chercher(AdresseReseau.PortParDefaut, 1500));
            if (l == null) return;
            // (Ce PC lui-même, s'il partage, répond aussi : il n'est pas proposé.)
            E.PcTrouves = l.Where(x => !string.Equals(x.Nom, Environment.MachineName, StringComparison.OrdinalIgnoreCase)).ToList();
            Rafraichir();
        }

        void ChoisirPc(string adresse, string ip)
        {
            E.PcChoisi = adresse;
            E.PcChoisiIp = ip ?? "";
            E.CodeSaisi = "";
            Rafraichir();
            Dispatcher.BeginInvoke(DispatcherPriority.Input, new Action(() => { try { if (champCode != null) champCode.Focus(); } catch { } }));
        }

        Task ChoisirPcTape()
        {
            string a = AdresseReseau.DepuisSaisie(E.PcSaisi);
            if (a == null) Dire("Tape le nom du PC qui partage (par exemple PC-SALON), son adresse sur le réseau de la maison (par exemple 192.168.1.20) ou son adresse Radmin VPN (26.…).", "Alerte");
            else ChoisirPc(a, "");
            return Task.FromResult(0);
        }

        // Le code tapé est essayé avant d'être gardé : le PC répond-il, et connaît-il ce code ?
        async Task ConnecterReseau()
        {
            if (!EntrePc.Permis) { Dire(EntrePc.Phrase, "Alerte"); return; }
            string code = CodePartage.Normaliser(E.CodeSaisi);
            if (code == null) { Dire("Le code fait 10 caractères, lettres et chiffres (sans 0, 1, I ni O), tel qu'il est affiché sur l'autre PC.", "Alerte"); return; }
            string hote;
            int port;
            string adresse = E.PcChoisi;
            if (!AdresseReseau.Lire(adresse, out hote, out port)) return;
            var essai = new SourceReseau(hote, port, code, E.PcChoisiIp);
            string raison = null;
            bool ok = await Travailler("Connexion à " + hote, false, (s, a) => { essai.Suivi = s; return essai.EstJoignable(out raison) || essai.RepondMaisOccupe; });
            if (!ok)
            {
                if (raison != null) Dire(essai.DernierRefus == "CODE" ? "Ce code n'est pas celui que " + hote + " affiche : vérifie-le et tape-le à nouveau." : "Connexion à " + hote + " impossible : " + raison + ".", "Mauvais");
                return;
            }
            E.Reglages.CodeReseau = CodePartage.Proteger(code);
            E.Reglages.SourceReseauIp = essai.DerniereIp;
            E.CodeSaisi = "";
            E.PcChoisi = "";
            E.PcChoisiIp = "";
            E.PcTrouves = null;
            System.Net.IPAddress ipSource;
            string par = System.Net.IPAddress.TryParse(essai.DerniereIp, out ipSource) ? Reseaux.Joignable(ipSource) : null;
            Journal.Info("Source choisie : " + hote + (string.IsNullOrEmpty(par) ? " sur le réseau de la maison" : " par " + par) + " (" + essai.DerniereIp + ", port " + port + ")");
            await ChangerSource(adresse);
        }

        async Task OublierPcSource()
        {
            if (!await Demander("Ne plus prendre les mises à jour sur " + AdresseReseau.Nom(E.DossierSource) + " ?", "Ce PC n'aura plus de source : tu pourras en choisir une autre (un autre PC de la maison, ou un dossier). Rien n'est supprimé de l'installation.", "Oublier ce PC")) return;
            E.Reglages.CodeReseau = "";
            E.Reglages.SourceReseauIp = "";
            await ChangerSource("");
        }

        // ---------- Vérifier et réparer ----------

        async Task Verifier(bool complete)
        {
            if (E.M == null || !E.InstallationPresente) return;
            Comparaison c = await Travailler(complete ? "Vérification complète" : "Vérification rapide", false,
                (s, a) => Installation.Comparer(E.M, E.Racine, complete ? Controle.Complet : Controle.Immediat, E.Cache ?? (E.Cache = CacheEmpreintes.Charger(E.Racine)), s, a));
            if (c == null) return;
            E.Verification = c;
            E.Reparation = null;
            E.Comp = c;
            Installation.NoterVerification(c, null);
            Journal.Info(Installation.TexteVerification(c, null));
            Horizon.ChercherProblemes(E);
            Dire(c.ToutBon ? "Vérification terminée : tous les fichiers sont bons." : "Vérification terminée : " + Texte.Pluriel(c.NombreACopier, "fichier à réparer", "fichiers à réparer") + (c.NombreADeterminer > 0 ? ", " + c.NombreADeterminer + " à contrôler" : "") + ".", c.ToutBon ? "Bon" : "Alerte");
            Rafraichir();
        }

        async Task Reparer()
        {
            Comparaison c = E.Verification;
            if (c == null || c.NombreACopier == 0 || E.Source == null) return;
            string gene = Gene(c.ACopier.Any(l => l.F.Partie == "outil"));
            if (gene != null) { Dire(gene, "Alerte"); return; }
            string manque = Installation.ManquePlace(Installation.Place(c));
            if (manque != null) { Dire(manque, "Mauvais"); return; }
            if (!await Demander("Réparer ?", Texte.Pluriel(c.NombreACopier, "fichier", "fichiers") + " (" + Texte.Taille(c.OctetsACopier) + ") vont être recopiés depuis la source. Un fichier abîmé n'est remplacé qu'une fois la bonne copie arrivée en entier et contrôlée.", "Réparer")) return;
            BilanCopie b = await Travailler("Réparation", true, (s, a) => Horizon.Installer(E, c, s, a));
            if (b == null) return;
            E.Reparation = b;
            Installation.NoterVerification(c, b);
            Horizon.ChercherProblemes(E);
            Dire(b.Echecs == 0 && !b.Annule ? "Réparation faite : " + Texte.Pluriel(b.Copies, "fichier remis", "fichiers remis") + "." : "Réparation incomplète : " + b.Copies + " remis, " + b.Echecs + " en échec" + (b.Annule ? " (arrêtée)" : "") + ".", b.Echecs == 0 && !b.Annule ? "Bon" : "Alerte");
            Rafraichir();
        }

        // ---------- Diagnostic et corrections ----------

        async Task RefaireDiagnostic()
        {
            await Travailler("Diagnostic", false, (s, a) =>
            {
                s.Etape = "Diagnostic de ce PC";
                E.Reglages.MaterielAbsentPour = "";
                Horizon.FaireDiagnostic(E, ExeMateriel);
                s.Etape = "Lecture du journal de la dernière partie";
                Horizon.LirePlantage(E, true, a);
                Horizon.ChercherProblemes(E);
                return true;
            });
            Reparaitre();      // (les lignes du nouveau diagnostic arrivent en cascade)
        }

        async Task Corriger(Correction c)
        {
            switch (c.Cle)
            {
                case "page-pilote":
                    if (E.Diag != null && E.Diag.Choisie != null && E.Diag.Choisie.AdressePilote.Length > 0) Ouvrir(E.Diag.Choisie.AdressePilote);
                    return;
                case "verifier": Aller(2); return;
                case "lancement": Aller(4); return;
                case "rapport": Aller(6); return;
            }
            string gene = Gene(true);
            if (gene != null) { Dire(gene, "Alerte"); return; }
            string question = c.Question;
            if (c.Cle == "vider-cache") question += " Taille actuelle du cache : " + Texte.Taille(Problemes.TailleDossier(Problemes.DossierCache)) + ".";
            if (c.Cle == "anciens-caches") question += " À supprimer : " + string.Join(", ", Problemes.AnciensCaches().Select(Path.GetFileName)) + " (" + Texte.Taille(Problemes.TailleAnciensCaches()) + ").";
            if (!await Demander(c.Bouton.TrimEnd('…') + " ?", question, c.Bouton.TrimEnd('…'), "Annuler", c.Cle == "anciens-caches")) return;
            string resultat = null;
            switch (c.Cle)
            {
                case "reinitialiser-reglages":
                    resultat = Problemes.ReinitialiserReglages(E.Racine);
                    break;
                case "vider-cache":
                    resultat = await Travailler("Mise de côté du cache de shaders", false, (s, a) => Problemes.ViderCacheShaders());
                    if (resultat != null && resultat.StartsWith("Cache de shaders vidé", StringComparison.Ordinal)) { E.Reglages.CacheVideLe = DateTime.Now.ToString("dd/MM/yyyy à HH:mm", Texte.Fr); E.Reglages.Enregistrer(); }
                    break;
                case "anciens-caches":
                    resultat = await Travailler("Suppression des anciens caches", false, (s, a) => Problemes.SupprimerAnciensCaches());
                    break;
                case "reparer-dll":
                    if (E.M == null || E.Source == null || !E.SourceJoignable) { Dire("Il faut la source d'installation pour remettre ces fichiers : " + PhraseMaj(), "Alerte"); return; }
                    var noms = new HashSet<string>((E.Diag != null ? E.Diag.DllManquantes : new List<string>()).Select(n => "outil/" + n.ToLowerInvariant()));
                    List<FichierManifeste> voulus = E.M.Fichiers.Where(f => noms.Contains(f.Chemin.ToLowerInvariant())).ToList();
                    if (voulus.Count == 0) { Dire("La source ne contient pas ces fichiers : prépare-la de nouveau depuis un PC où le jeu fonctionne.", "Alerte"); return; }
                    BilanCopie b = await Travailler("Remise des fichiers manquants", true, (s, a) => Installation.Appliquer(Installation.Comparer(E.M, E.Racine, Controle.Complet, null, s, a, voulus), E.Source, s, a));
                    resultat = b == null ? null : b.Echecs == 0 ? Texte.Pluriel(b.Copies, "fichier remis", "fichiers remis") + " à côté de victory.exe." : "Échec : " + string.Join(" ; ", b.Erreurs);
                    break;
            }
            if (resultat == null) return;
            Dire(resultat, "Bon");
            await RefaireDiagnostic();
            await Travailler("Lecture de l'état du lanceur", false, (s, a) => { Horizon.LirePont(E); Horizon.ChoisirPrereglage(E); return true; });
            Rafraichir();
        }

        // ---------- Lancement ----------

        readonly SemaphoreSlim unSeulPont = new SemaphoreSlim(1, 1);

        // Enregistre un choix dans outil\lanceur-reglages.json, puis le fait prendre par le lanceur
        // (qui tient aussi à jour le fichier de réglages de l'outil).
        async Task Enregistrer(params KeyValuePair<string, object>[] valeurs)
        {
            if (Programmes.AncienLanceurOuvert())
            {
                Dire("La fenêtre du lanceur d'origine est ouverte : ferme-la avant de changer un réglage ici, sinon elle remettrait les siens.", "Alerte");
                await Task.Run(() => { Horizon.LirePont(E); Horizon.ChoisirPrereglage(E); });
                Rafraichir();
                return;
            }
            string racine = E.Racine;
            await unSeulPont.WaitAsync();
            try
            {
                string erreur = await Task.Run(() =>
                {
                    try
                    {
                        if (!Horizon.EcrireReglages(E, valeurs)) return null;
                        if (!File.Exists(Path.Combine(racine, "outil", "lanceur.ps1"))) return null;
                        ResultatPont r = Pont.Executer(racine, "appliquer", null, default(CancellationToken), null, 90000);
                        if (!r.Reussi) return r.Erreur ?? "le lanceur n'a pas pris le réglage";
                        Horizon.LirePont(E);
                        return null;
                    }
                    catch (Exception e) { Journal.Erreur("Réglage non enregistré", e); return e.Message; }
                });
                if (erreur != null) Dire("Le réglage n'a pas pu être enregistré : " + erreur, "Mauvais");
            }
            finally { unSeulPont.Release(); }
            Rafraichir();
        }

        async Task ChoisirPrereglage(string cle)
        {
            E.Prereglage = cle;
            E.PrereglageChoisi = true;
            E.Reglages.NoterPrereglage(E.Racine, cle, true);
            E.Reglages.Enregistrer();
            await Enregistrer(Cle("Prereglage", cle));
        }

        async Task ChangerOption(string nom, bool valeur)
        {
            if (nom == "PleinEcran") E.PleinEcran = valeur;
            else if (nom == "CompteurFps") E.CompteurFps = valeur;
            else E.DiagCarte = valeur;
            await Enregistrer(Cle(nom, valeur));
        }

        // Page « Réglages du jeu » : ces clés sont écrites dans outil\lanceur-reglages.json, puis
        // le lanceur les prend en les nommant (pont 3) et réécrit d'accord avec elles le fichier
        // de réglages de l'outil (celui du menu F1 du jeu, qu'il lit en premier). Même quand la
        // valeur du fichier ne change pas : le menu F1 a pu en écrire une autre depuis.
        async Task ChangerReglages(params KeyValuePair<string, object>[] valeurs)
        {
            if (valeurs.Length == 0) return;
            if (Programmes.JeuEnCours()) { Dire("Le jeu tourne : ce réglage se change quand il est fermé (ou en jeu, menu F1).", "Alerte"); Rafraichir(); return; }
            if (Programmes.AncienLanceurOuvert())
            {
                Dire("La fenêtre du lanceur d'origine est ouverte : ferme-la avant de changer un réglage ici, sinon elle remettrait les siens.", "Alerte");
                Rafraichir();
                return;
            }
            string racine = E.Racine;
            string cles = string.Join(",", valeurs.Select(v => v.Key));
            await unSeulPont.WaitAsync();
            try
            {
                string erreur = await Task.Run(() =>
                {
                    try
                    {
                        Horizon.EcrireReglages(E, valeurs);
                        if (!File.Exists(Path.Combine(racine, "outil", "lanceur.ps1"))) return null;
                        ResultatPont r = Pont.Executer(racine, "appliquer", null, default(CancellationToken), null, 90000, cles);
                        if (!r.Reussi) return r.Erreur ?? "le lanceur n'a pas pris le réglage";
                        Horizon.LirePont(E);
                        Horizon.ChoisirPrereglage(E);
                        return null;
                    }
                    catch (Exception e) { Journal.Erreur("Réglage non enregistré (" + cles + ")", e); return e.Message; }
                });
                if (erreur != null) Dire("Le réglage n'a pas pu être enregistré : " + erreur, "Mauvais");
            }
            finally { unSeulPont.Release(); }
            Rafraichir();
        }

        Task OuvrirAncienLanceur()
        {
            string cmd = Path.Combine(E.Racine, "Lanceur.cmd");
            if (!File.Exists(cmd)) { Dire("Introuvable : " + cmd, "Alerte"); return Task.FromResult(0); }
            try
            {
                var psi = new ProcessStartInfo(Environment.GetEnvironmentVariable("ComSpec") ?? "cmd.exe", "/d /c \"\"" + cmd + "\"\"") { UseShellExecute = false, CreateNoWindow = true, WorkingDirectory = E.Racine };
                using (Process.Start(psi)) { }
                Journal.Info("Fenêtre du lanceur d'origine ouverte à la demande : " + cmd);
            }
            catch (Exception e) { Dire("La fenêtre du lanceur n'a pas pu s'ouvrir : " + e.Message, "Mauvais"); }
            return Task.FromResult(0);
        }

        async Task PreparerShaders(bool assistant)
        {
            string gene = Gene(true);
            if (gene != null) { Dire(gene, "Alerte"); return; }
            ResultatPont r = await Travailler("Préparation des shaders", false, (s, a) =>
            {
                s.SansOctets = true;
                return Pont.Executer(E.Racine, "preparation", (type, v) =>
                {
                    var l = v as List<object>;
                    if (type == "avance" && l != null && l.Count == 2 && l[0] is long && l[1] is long) { Interlocked.Exchange(ref s.UnitesFaites, (long)l[0]); Interlocked.Exchange(ref s.UnitesTotal, (long)l[1]); }
                    else if (type == "ligne") { string t = Convert.ToString(v); s.Detail = t.Length > 90 ? t.Substring(0, 90) + "…" : t; }
                }, a);
            }, "Arrêter la préparation");
            if (r == null) return;
            bool bon = r.Reussi && r.CodeOutil == 0 && !r.Arrete;
            string message = bon ? "Shaders préparés en " + Texte.Duree(r.Secondes) + "."
                : r.Arrete ? "Préparation arrêtée. Elle pourra être relancée depuis « Lancement »."
                : "La préparation des shaders s'est arrêtée" + (r.Erreur != null ? " : " + r.Erreur : " (code " + r.CodeOutil + ").") + (r.Textes.Count > 0 ? " " + r.Textes[r.Textes.Count - 1] : "");
            if (bon) { E.Reglages.CacheVideLe = ""; E.Reglages.Enregistrer(); }
            Dire(message, bon ? "Bon" : "Alerte");
            await Travailler("Lecture de l'état du lanceur", false, (s, a) => { Horizon.LirePont(E); return true; });
            if (assistant) { E.AssistantResultat = message; if (bon) E.Assistant = 7; }
            Rafraichir();
        }

        async Task Jouer()
        {
            if (!E.InstallationPresente) { Aller(1); return; }
            // Sous VODKA, jouer, c'est « Continuer ma partie » : la seule voie, raccourci « GTA 6 »
            // (--jouer) compris (revue 37, point 3.1).
            if (ModeVodka) { await ContinuerPartie(); return; }
            string gene = Gene(false);
            if (gene != null) { Dire(gene, "Alerte"); return; }
            if (Programmes.AncienLanceurOuvert()) { Dire("La fenêtre du lanceur d'origine est ouverte : lance le jeu depuis elle, ou ferme-la.", "Alerte"); return; }
            if (E.Diag != null && E.Diag.Nombre(Gravite.Bloque) > 0
                && !await Demander("Lancer quand même ?", "Le diagnostic signale un point bloquant : " + E.Diag.De(Gravite.Bloque).First().Texte, "Lancer quand même", "Annuler", true)) return;
            if (E.Pont != null && E.Pont.Valide && (!E.Pont.PreparationFaite || E.Pont.PreparationPerimee.Length > 0 || E.Reglages.CacheVideLe.Length > 0))
            {
                if (await Demander("Préparer les shaders d'abord ?", "Les shaders ne sont pas préparés pour cette carte et ce pilote" + (E.Pont.PreparationPerimee.Length > 0 ? " (" + E.Pont.PreparationPerimee + ")" : "") + ". Sans préparation, le jeu saccade le temps de les fabriquer. La préparation prend plusieurs minutes.", "Préparer d'abord", "Lancer sans préparer"))
                {
                    await PreparerShaders(false);
                    if (E.Pont == null || !E.Pont.Valide || !E.Pont.PreparationFaite) return;
                }
            }
            if (E.Pont != null && E.Pont.Valide && E.Pont.RamLibreGo > 0 && E.Pont.RamLibreGo < E.Pont.RamMinGo
                && !await Demander("Peu de mémoire libre", "Il reste " + E.Pont.RamLibreGo.ToString("0.0", Texte.Fr) + " Go de mémoire libre et le jeu en demande " + E.Pont.RamMinGo + ". Ferme le navigateur et les autres programmes, ou lance quand même (le jeu risque de se figer).", "Lancer quand même", "Annuler")) return;
            // Les choix de cette page sont écrits tels qu'ils sont à l'écran ; le pont les fait prendre par le lanceur.
            var cles = new List<KeyValuePair<string, object>> { Cle("PleinEcran", E.PleinEcran), Cle("CompteurFps", E.CompteurFps), Cle("DiagCarte", E.DiagCarte) };
            if (E.PrereglageChoisi) cles.Insert(0, Cle("Prereglage", E.Prereglage));
            try { Horizon.EcrireReglages(E, cles.ToArray()); }
            catch (Exception e) { Dire("Les réglages n'ont pas pu être écrits : " + e.Message, "Mauvais"); return; }
            E.JeuLance = true;
            Ambiance.Jeu(true);        // plus rien ne bouge dans la fenêtre tant que le jeu tourne
            OterLeClavier();
            ResultatPont r;
            try
            {
                r = await Travailler("Lancement du jeu", false, (s, a) => Pont.Executer(E.Racine, "jouer", (type, v) =>
                {
                    string t = Convert.ToString(v);
                    if (type == "jeu")
                    {
                        s.Etape = t == "demarre" ? "Démarrage du jeu…" : t.StartsWith("fenetre", StringComparison.Ordinal) ? "Le jeu tourne" : "Le jeu est fermé : lecture de son journal…";
                        if (t.StartsWith("fenetre ", StringComparison.Ordinal)) LaisserPlaceAuJeu(t.Substring(8));
                        else if (t == "fini") Revenir();
                    }
                    else if (type == "ligne") s.Detail = t.Length > 90 ? t.Substring(0, 90) + "…" : t;
                }, a), "Arrêter le jeu");
            }
            finally { E.JeuLance = false; Ambiance.RegarderLeJeu(); Revenir(); }
            if (r == null) return;
            E.DernierePartie = new List<string>(r.Textes);
            if (r.Essai.Length > 0) E.DernierePartie.Insert(0, r.Essai);
            if (r.Commande.Length > 0) E.DernierePartie.Insert(0, r.Commande);
            if (r.Erreur != null) Dire("Le jeu n'a pas pu être lancé : " + r.Erreur, "Mauvais");
            else Dire("Partie terminée (code de sortie " + r.CodeOutil + "). Le résumé est dans « Lancement » ; les journaux ont été copiés dans journal\\logs.", r.CodeOutil == 0 ? "Bon" : "Alerte");
            await Travailler("Lecture du journal de la partie", false, (s, a) => { Horizon.LirePont(E); Horizon.LirePlantage(E, false, a); E.Plantage.TexteLanceur.AddRange(r.Textes); Horizon.ChercherProblemes(E); return true; });
            // Comme la fenêtre du lanceur d'origine : après une carte graphique perdue en route
            // (codes 0x887A0005 et 0x887A0006), le mode diagnostic est coché pour la partie suivante.
            if (r.Erreur == null && (r.CodeOutil == unchecked((int)0x887A0005) || r.CodeOutil == unchecked((int)0x887A0006)) && !E.DiagCarte)
            {
                await ChangerOption("DiagCarte", true);
                if (E.DiagCarte) Dire("La carte graphique a été perdue pendant la partie. Le « Mode diagnostic » vient d'être coché pour la prochaine : si cela recommence, le journal dira quelle commande l'a fait tomber. Il se décoche dans « Lancement ».", "Alerte");
            }
            Rafraichir();
        }

        // La fenêtre du jeu est là : le launcher lui passe le clavier et se range dans la barre des
        // tâches, comme le fait la fenêtre du lanceur d'origine. (Sans fenêtre, rien à faire.)
        WindowState? etatAvantJeu;

        void LaisserPlaceAuJeu(string pid)
        {
            Dispatcher.BeginInvoke(new Action(() =>
            {
                try
                {
                    if (Fenetre == null || !E.JeuLance) return;
                    IntPtr jeu = IntPtr.Zero;
                    int n;
                    if (int.TryParse(pid.Trim(), out n))
                    {
                        try { using (Process p = Process.GetProcessById(n)) jeu = p.MainWindowHandle; } catch { }
                    }
                    if (jeu != IntPtr.Zero) Natif.SetForegroundWindow(jeu);
                    if (Fenetre.WindowState != WindowState.Minimized)
                    {
                        etatAvantJeu = Fenetre.WindowState;
                        Fenetre.WindowState = WindowState.Minimized;
                    }
                    if (jeu != IntPtr.Zero) Natif.SetForegroundWindow(jeu);
                    Journal.Info("Fenêtre du jeu ouverte : le launcher se range et lui laisse le clavier.");
                }
                catch (Exception e) { Journal.Erreur("Le launcher n'a pas pu se ranger derrière le jeu", e); }
            }));
        }

        // Le jeu est fermé : le launcher revient, sans qu'une touche frappée à ce moment-là
        // puisse appuyer sur un de ses boutons.
        void Revenir()
        {
            Dispatcher.BeginInvoke(new Action(() =>
            {
                try
                {
                    if (Fenetre == null || etatAvantJeu == null) return;
                    WindowState avant = etatAvantJeu.Value;
                    etatAvantJeu = null;
                    OterLeClavier();
                    if (Fenetre.WindowState == WindowState.Minimized) Fenetre.WindowState = avant;
                }
                catch (Exception e) { Journal.Erreur("Le launcher n'a pas pu revenir à l'écran", e); }
            }));
        }

        // Plus aucun bouton n'a le clavier (Entrée ou Espace n'appuient alors sur rien).
        void OterLeClavier()
        {
            try
            {
                if (Fenetre != null) System.Windows.Input.FocusManager.SetFocusedElement(Fenetre, null);
                System.Windows.Input.Keyboard.ClearFocus();
            }
            catch { }
        }

        // ---------- Rapport ----------

        async Task CreerRapport()
        {
            string d = Chemins.Propre(E.DossierRapport);
            if (d.Length == 0 || !Path.IsPathRooted(d)) { Dire("Indique le dossier où ranger le rapport.", "Alerte"); return; }
            if (!await Demander("Créer le rapport ?", Rapport.Avertissement + " Il sera rangé dans « " + d + " ».", "Créer le rapport")) return;
            ResultatRapport r = await Travailler("Création du rapport", false, (s, a) =>
            {
                if (E.Diag == null) Horizon.FaireDiagnostic(E, ExeMateriel);
                if (E.Plantage == null) Horizon.LirePlantage(E, false, a);
                return Rapport.Creer(E.Racine, d, E.Diag, E.Plantage);
            });
            if (r == null) return;
            E.DernierRapport = r;
            Dire(r.Reussi ? "Rapport créé : " + r.Fichier : "Le rapport n'a pas pu être créé : " + r.Erreur, r.Reussi ? "Bon" : "Mauvais");
            Rafraichir();
        }

        // ---------- L'assistant de première installation ----------

        Task CommencerAssistant()
        {
            if (E.M == null) { Dire("Il faut d'abord une source d'installation : " + PhraseMaj(), "Alerte"); Aller(1); return Task.FromResult(0); }
            E.Assistant = 1;
            E.AssistantResultat = "";
            if (E.AssistantDossier.Length == 0) E.AssistantDossier = E.Racine.Length > 0 ? E.Racine : Installation.DossierParDefaut(E.M.TailleTotale);
            Page = 1;
            onglets[1].IsChecked = true;
            Montrer();
            return Task.FromResult(0);
        }

        void AllerEtape(int n)
        {
            E.Assistant = n;
            Reparaitre();
        }

        Task QuitterAssistant()
        {
            if (E.Occupe) return Task.FromResult(0);
            E.Assistant = 0;
            Aller(E.InstallationPresente ? 0 : 1);
            return Task.FromResult(0);
        }

        // Étape 3 : la place, avant de copier quoi que ce soit.
        async Task AssistantPlace()
        {
            string d = Chemins.Propre(E.AssistantDossier);
            if (d.Length < 3 || !Path.IsPathRooted(d) || d.StartsWith("\\\\", StringComparison.Ordinal)) { Dire("Indique un dossier sur un disque de ce PC, par exemple D:\\GTA6-PC.", "Alerte"); return; }
            var sd = E.Source as SourceDossier;
            if (sd != null && ((d + "\\").StartsWith(sd.Dossier + "\\", StringComparison.OrdinalIgnoreCase) || (sd.Dossier + "\\").StartsWith(d + "\\", StringComparison.OrdinalIgnoreCase)))
            { Dire("Le dossier d'installation ne peut pas être la source elle-même, ni la contenir, ni se trouver dedans.", "Alerte"); return; }
            E.AssistantDossier = d;
            E.Racine = d;
            E.InstallationPresente = Installation.EstUneInstallation(d);
            bool fait = await Travailler("Calcul de la place nécessaire", false, (s, a) =>
            {
                E.Cache = CacheEmpreintes.Charger(d);
                E.Comp = Installation.Comparer(E.M, d, Controle.Immediat, E.Cache, s, a);
                return true;
            });
            if (!fait || E.Comp == null) return;
            List<BesoinPlace> besoins = Installation.Place(E.Comp);
            string manque = Installation.ManquePlace(besoins);
            InfoDisque disque = Disques.Pour(d);
            E.AssistantPlaceSuffit = manque == null;
            E.AssistantPlace = (manque ?? Installation.TextePlace(besoins)) + " Disque : " + disque.Phrase + "."
                + (disque.EstDisqueDur ? " Attention : sur un disque dur, les chargements seront longs et les textures arriveront en retard ; un SSD est fortement conseillé." : "")
                + (E.Comp.NombreAJour > 0 ? " " + Texte.Nombre(E.Comp.NombreAJour) + " fichier(s) déjà en place ne seront pas recopiés." : "");
            Journal.Info("Place pour l'installation dans " + d + " : " + E.AssistantPlace);
            AllerEtape(3);
        }

        // Étapes 4 et 5 : la copie, puis la vérification.
        async Task AssistantCopie()
        {
            string gene = Gene(true);
            if (gene != null) { Dire(gene, "Alerte"); return; }
            if (E.Comp == null) { AllerEtape(2); return; }
            string manque = Installation.ManquePlace(Installation.Place(E.Comp));
            if (manque != null) { E.AssistantPlace = manque; E.AssistantPlaceSuffit = false; AllerEtape(3); return; }
            E.Assistant = 4;
            E.Reglages.Installation = E.Racine;
            E.Reglages.Source = E.DossierSource;
            E.Reglages.Enregistrer();
            Comparaison c = E.Comp;
            BilanCopie b = await Travailler("Copie des fichiers", true, (s, a) => Horizon.Installer(E, c, s, a));
            if (b == null) { E.AssistantResultat = "La copie ne s'est pas faite. Elle peut être relancée : ce qui est déjà copié est gardé."; Rafraichir(); return; }
            if (b.Annule || b.Echecs > 0)
            {
                E.AssistantResultat = (b.Annule ? "Copie arrêtée" : "Copie incomplète") + " : " + Texte.Pluriel(b.Copies, "fichier copié", "fichiers copiés") + (b.Echecs > 0 ? ", " + b.Echecs + " en échec (" + b.Erreurs[0] + ")" : "")
                    + ". « Reprendre la copie » continue où elle en était.";
                Rafraichir();
                return;
            }
            // Vérification : tout est là, rien ne manque à l'outil, le préréglage détecté est noté.
            await Travailler("Vérification", false, (s, a) =>
            {
                Horizon.ChoisirJournal(E);
                Horizon.FaireDiagnostic(E, ExeMateriel);
                if (ReglagesLanceur.Lire(E.Racine) == null && E.Diag != null && E.Diag.Prereglage.Length > 0)
                {
                    ReglagesLanceur.Ecrire(E.Racine, new[] { Cle("Prereglage", E.Diag.Prereglage) });
                    E.Reglages.NoterPrereglage(E.Racine, E.Diag.Prereglage, false);
                    E.Reglages.Enregistrer();
                }
                Horizon.LirePont(E);
                Horizon.ChoisirPrereglage(E);
                Horizon.ChercherProblemes(E);
                return true;
            });
            bool bon = E.Comp != null && E.Comp.ToutBon;
            E.AssistantResultat = bon
                ? "Les " + Texte.Nombre(E.Comp.Lignes.Count) + " fichiers sont en place ; chacun a été contrôlé pendant sa copie (" + Texte.Taille(b.Octets) + " en " + Texte.Duree(b.Secondes) + "). "
                    + (E.Diag != null ? "Prérequis : " + E.Diag.PrerequisTexte + "." : "")
                : "Il reste des fichiers à copier : " + (E.Comp != null ? E.Comp.Phrase() : "comparaison impossible");
            Installation.NoterVerification(E.Comp, b);
            E.Verification = E.Comp;
            AllerEtape(bon ? 5 : 4);
        }
    }
}
