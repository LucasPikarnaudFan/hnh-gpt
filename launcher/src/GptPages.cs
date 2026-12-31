using System;
using System.IO;
using System.Globalization;
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;

namespace Hnh {
    sealed partial class VuePrincipale {
        string majEtat="La recherche automatique se fait à l’ouverture du launcher.";
        string kitEtat="Vérification automatique des fichiers DLSS-G à l’ouverture.";
        bool recherche, demandeMaj, composantsEnCours;
        string composantsEtat="Moteur, Duo, Histoire de l’hôte, LarpCity 1.2.4, 4PlayersCoop 1.1.0 et Node.js.";
        GptUpdate.Attempt suiviMaj;
        ProgressBar barreMaj;
        TextBlock detailMaj;

        void AfficherAvancementMaj() {
            if(Page!=1 || barreMaj==null || suiviMaj==null)return;
            if(composantsEnCours && E.Suivi!=null){
                var travail=E.Suivi;
                var flux=travail.Reseau;
                int actifs=Volatile.Read(ref flux.Actifs);
                if(actifs>0){
                    long taille=Math.Max(1L,Interlocked.Read(ref flux.Total));
                    long fait=Interlocked.Read(ref flux.Recus);
                    barreMaj.Style=(Style)Ui.Theme[typeof(ProgressBar)];
                    barreMaj.IsIndeterminate=false;
                    barreMaj.Value=Math.Min(100.0,100.0*fait/taille);
                    detailMaj.Text=(actifs>1?L("Téléchargements simultanés","Parallel downloads")+" ×"+actifs:L("Téléchargement","Downloading"))+
                        "   ·   "+Math.Floor(barreMaj.Value)+" %   ·   "+Texte.Taille(fait)+" / "+Texte.Taille(taille);
                    return;
                }
                bool connu=travail.SansOctets?Interlocked.Read(ref travail.UnitesTotal)>0:travail.OctetsTotal>0;
                barreMaj.Style=connu?(Style)Ui.Theme[typeof(ProgressBar)]:null;
                barreMaj.IsIndeterminate=!connu;
                barreMaj.Value=travail.Part*100;
                detailMaj.Text=travail.Etape+(connu?"   ·   "+Math.Floor(travail.Part*100)+" %":"");
                return;
            }
            long total=Interlocked.Read(ref suiviMaj.Total), recu=Interlocked.Read(ref suiviMaj.Received);
            bool fini=suiviMaj.ReadyId!=null || suiviMaj.CurrentVersion;
            double part=fini?1.0:total>0?Math.Min(1.0,recu/(double)total):0;
            bool inconnu=!fini && total<=0;
            // Le thème personnalisé n'anime que les transferts de taille connue.
            barreMaj.Style=inconnu?null:(Style)Ui.Theme[typeof(ProgressBar)];
            barreMaj.IsIndeterminate=inconnu;
            barreMaj.Value=part*100;
            string volume=total>0?Texte.Taille(recu)+" sur "+Texte.Taille(total):recu>0?Texte.Taille(recu):"";
            detailMaj.Text=suiviMaj.Stage+(inconnu?"":"   ·   "+Math.Floor(part*100)+" %")+
                (volume.Length>0?"   ·   "+volume:"");
        }

        async Task<bool> VerifierKit() {
            suiviMaj=new GptUpdate.Attempt { Stage="Préparation de la génération d’images…" };
            var suivi=suiviMaj;
            string options="";
            if(!GptUpdate.GameActive){
                try{
                    options=await Task.Run(()=>RuntimesXS.PreparerOptions(OnlineXS.Bin,m=>suivi.Stage=m,false,false));
                }catch(Exception e){
                    Journal.Erreur("Préparation graphique Online",e);
                    options=L("Modules Online à vérifier.","Check Online modules.");
                }
            }
            bool pret=await VerifierNvidia();
            if(options.Length>0)kitEtat+=" "+options;
            return pret;
        }

        async Task<bool> VerifierNvidia() {
            suiviMaj.Stage="Contrôle des fichiers NVIDIA DLSS-G…";
            try {
                int max=await Task.Run(()=>Gpt.MaxCard.Value);
                if(max<2) {
                    kitEtat=L("Aucune RTX 40 ou 50 détectée. DLSS-G facultatif.","No RTX 40 or 50 detected. DLSS-G is optional.");
                    return true;
                }
                bool installed=await Task.Run(()=>KitStreamline.Install(suiviMaj));
                kitEtat=(installed?"Fichiers installés et vérifiés. ":"Fichiers vérifiés. ")+
                    (max==4?"DLSS-G ×2, ×3 et ×4 selon le pilote.":"DLSS-G ×2 sur RTX 40.");
                if(installed && !VerrouVersion && (Page==0 || Page==5))Rafraichir();
                return true;
            } catch(KitStreamline.InUse) {
                kitEtat="Installation de DLSS-G différée. Relance le launcher hors partie.";
            } catch(Exception e) {
                Journal.Erreur("Installation des fichiers NVIDIA DLSS-G",e);
                kitEtat="DLSS-G indisponible. Vérifie la connexion et le dossier modules/streamline-2.14.16, puis clique sur « Mettre à jour ».";
            }
            return false;
        }

        async Task<bool> CompleterMaj(){
            if(VerrouVersion){
                composantsEtat="Installation différée. Termine l’opération en cours et clique sur « Mettre à jour ».";
                return false;
            }
            composantsEnCours=true;
            composantsEtat="Installation des composants du launcher…";
            try{
                var message=await Travailler("Installation des composants HNH GPT",true,
                    (s,a)=>ComposantsGpt.Installer(s,a),"Annuler");
                if(message!=""){
                    annulation=message==null&&E.Arret!=null&&E.Arret.IsCancellationRequested;
                    composantsEtat=(message??"Installation interrompue.")+(annulation?"":L(" Nouvelle tentative automatique."," Retrying automatically."));
                    Dire(composantsEtat,"Alerte");return false;
                }
                composantsEtat="PC43 R4, PC43 R3, Mods, HNH Online, Histoire de l’hôte, LarpCity 1.2.4, 4PlayersCoop 1.1.0 et Node.js sont prêts.";
                Dire(composantsEtat,"Bon");return true;
            }finally{composantsEnCours=false;}
        }

        async Task MajGpt(bool manuel=false) {
            if(E.JeuLance || (manuel && VerrouVersion))return;
            if(manuel) {
                demandeMaj=true;
                Dire("");
                // Adopter la recherche automatique en cours sans lancer un deuxième transfert.
                if(recherche) { Rafraichir(); return; }
            }
            if(recherche)return;
            recherche=true;
            if(repriseAuto!=null)repriseAuto.Stop();
            verifie=annulation=false;
            suiviMaj=new GptUpdate.Attempt();
            var timer=new System.Windows.Threading.DispatcherTimer { Interval=TimeSpan.FromMilliseconds(100) };
            bool visible=Page==1;
            timer.Tick+=(s,e)=>{
                if(!visible&&departAuto&&suiviMaj!=null&&Interlocked.Read(ref suiviMaj.Received)>0&& !QuestionOuverte){
                    visible=true;Aller(1);
                }
                AfficherAvancementMaj();
            };
            try {
                if(Page==1)Rafraichir();
                timer.Start();
                majEtat=await Task.Run(()=>GptUpdate.CheckCore(GptUpdate.Repertoire,true,suiviMaj));
                Journal.Info(majEtat);
                if(suiviMaj.ReadyId==null) {
                    // L'ancien launcher relance la version signée sans argument. Ce même chemin
                    // couvre donc le premier démarrage après migration et la réparation manuelle.
                    bool current=suiviMaj.CurrentVersion;
                    bool reseau=suiviMaj.Reseau;
                    bool composantsOk=await CompleterMaj();
                    if(annulation)return;
                    bool profils=await ProfilsLocaux();
                    bool kitOk=await VerifierKit();
                    verifie=composantsOk&&profils&&kitOk&&!reseau;
                    if(!composantsOk){Dire(composantsEtat,"Alerte");return;}
                    if(!profils && !ProfilsPrets && !AssociationLocale.Pret(Gpt.ProfileRoot)){
                        string attente=detection!=null&&detection.Jeu==null
                            ?L("Jeu introuvable. Branche le disque du jeu, la recherche reprendra automatiquement.","Game not found. Connect the game drive and the launcher will scan again.")
                            :L("Préparation des profils incomplète. Nouvelle tentative automatique.","Profile setup is incomplete. The launcher will retry automatically.");
                        Dire(attente,"Alerte");
                    }
                    if(!demandeMaj)return;
                    if(current && kitOk) {
                        suiviMaj.CurrentVersion=true;
                        suiviMaj.Stage="Vérification terminée";
                        AfficherAvancementMaj();
                        await Task.Delay(500);
                    }
                    Dire(kitOk?majEtat+" "+composantsEtat:kitEtat,current && kitOk?"Bon":"Alerte");
                    return;
                }
                kitEtat="Le launcher installera la coop, les modules Duo et les fichiers graphiques au redémarrage.";
                if(!demandeMaj&&!departAuto)return;
                suiviMaj.Jouer=JouerAuDemarrage;
                suiviMaj.Stage=L("Mise à jour vérifiée. Redémarrage…","Update verified. Restarting…");
                if(Page!=1)Aller(1);
                AfficherAvancementMaj();
                await Task.Delay(800);
                if(Fenetre==null || !Fenetre.IsVisible || !Fenetre.IsEnabled || VerrouVersion ||
                   QuestionOuverte || (E.Partage!=null && E.Partage.EnvoieQuelqueChose) ||
                   !GptUpdate.RequestRestart(suiviMaj)) {
                    majEtat="Redémarrage différé. Réessaie hors partie, une fois les opérations terminées.";
                    Dire(majEtat,"Alerte");
                    return;
                }
                relancePrete=true;
                Fenetre.Close();
            } catch(Exception e) {
                majEtat="Impossible de terminer la mise à jour. Réessaie hors partie.";
                Journal.Erreur(majEtat,e);
                if(demandeMaj)Dire(majEtat,"Alerte");
            } finally {
                timer.Stop();
                recherche=demandeMaj=false;
                if(!relancePrete){
                    if(!departAuto&&!verifie)ReprendrePlusTard();
                    Rafraichir();
                }
            }
        }
        // Tous les accès utilisent le même transfert et la même progression.
        Button BoutonMajDirecte() {
            bool libre=!VerrouVersion&&!demandeMaj&&!GptUpdate.GameActive;
            var b=Ui.Bouton(demandeMaj?L("Mise à jour en cours…","Updating…"):L("Mettre à jour","Update"),()=>{
                if(VerrouVersion||demandeMaj||GptUpdate.GameActive)return;
                Aller(1);
                Agir(()=>MajGpt(true));
            },null,libre);
            b.ToolTip=libre?L("Installer ou réparer le launcher et ses composants","Install or repair the launcher and its components"):
                L("Attends la fin de la partie ou de l’opération en cours.","Wait for the game or operation to finish.");
            System.Windows.Automation.AutomationProperties.SetAutomationId(b,"maj-directe");
            return b;
        }

        FrameworkElement PageGptUpdate() {
            bool libre=!VerrouVersion;
            barreMaj=new ProgressBar { Minimum=0, Maximum=100, Height=12, Margin=new Thickness(0,6,0,9),
                Foreground=Ui.B("Neon"), Background=Ui.B("Creux") };
            System.Windows.Automation.AutomationProperties.SetName(barreMaj,"Progression de la mise à jour");
            detailMaj=Ui.Txt("",14.5,"Texte",true);
            if(recherche)AfficherAvancementMaj();
            return Ui.Pile(Ui.Titre("Mises à jour"),
                Ui.Carte(Ui.Section("HNH GPT Launcher   /   "+Appli.VersionTexte),
                recherche?Ui.Pile(detailMaj,barreMaj):Ui.Puce("Doux",majEtat),
                Ui.Note(!libre?"Attends la fin de la partie ou de l’opération en cours.":demandeMaj?
                    "Laisse cette fenêtre ouverte. Le launcher redémarrera si une nouvelle version est prête.":
                    L("Le launcher vérifie et répare les fichiers au démarrage. Il redémarre tout seul après une mise à jour. Le bouton permet de relancer la vérification.","The launcher checks and repairs files at startup and restarts after an update. Use the button to check again.")),
                Ui.Rangee(Ui.Bouton(demandeMaj?"Mise à jour en cours…":"Mettre à jour",()=>Agir(()=>MajGpt(true)),"Principal",libre&&!demandeMaj),
                Ui.Bouton(L("Dernière version sur GitHub","Latest release on GitHub"),()=>Ouvrir(Gpt.Repo+"/releases/latest")))),
                Ui.Carte(Ui.Section(L("Installation complète","Complete installation")),Ui.Note(composantsEtat),
                Ui.Note(L("Le launcher recherche le jeu et la base HNH sur ton PC et crée les profils manquants. Les anciennes sauvegardes sont conservées.","The launcher finds the game and HNH on your PC and creates missing profiles. Existing saves are kept."))),
                Ui.Carte(Ui.Section("HNH FG ×3 et ×4   /   RTX 40"),
                Ui.Note(L("Le moteur PC43 R3 est inclus dans la mise à jour. Sélectionne PC43 R3 en solo ou en coop, puis DirectX 12. Active la reconstruction DLSS ou FSR et coupe Frame Warp.","The update includes PC43 R3. Select PC43 R3 for solo or co-op, then DirectX 12. Turn on DLSS or FSR upscaling and turn off Frame Warp.")),
                Ui.Note(L("Désactive la génération d’images avant de choisir HNH FG · essai, puis ×3 ou ×4. Ce mode expérimental peut ajouter de la latence et des défauts visuels.","Turn off frame generation, then select experimental HNH FG and ×3 or ×4. This may add latency and visual artifacts."))),
                Ui.Carte(Ui.Section(L("Génération d’images   /   Solo, Duo et Online","Frame generation   /   Solo, Duo and Online")),Ui.Note(kitEtat),
                Ui.Note(L("Dans HNH Online, choisis Auto ×2 pour laisser le moteur choisir entre DLSS-G et FSR selon le pilote.","In HNH Online, select Auto ×2 to let the engine choose between DLSS-G and FSR based on driver support."))),
                Ui.Carte(Ui.Section("Retour à la version précédente"),
                Ui.Note("Le retour restaure la version précédente et son moteur associé. Tes parties et réglages restent en place."),
                Ui.Rangee(Ui.Bouton("Restaurer la version précédente",()=>{
                    if(GptUpdate.Rollback(GptUpdate.Repertoire)) { majEtat="Retour préparé. Ferme le launcher pour l’appliquer."; Rafraichir(); }
                    else Dire("Aucune version précédente vérifiée n’est disponible.","Alerte");
                },null,libre&&!recherche&&File.Exists(Path.Combine(GptUpdate.Repertoire,".hnh-gpt-update","precedent.txt"))))),
                Ui.Carte(Ui.Section(L("PC43 R4   /   Solo     ·     R3   /   Solo et Duo","PC43 R4   /   Solo     ·     R3   /   Solo and Duo")),Ui.Note(L("Sur Series X, sélectionne « Préparer PC43 R4 » pour créer ton profil solo en DirectX 12. Pour le Duo, choisis PC43 R3.","On Series X, choose “Set up PC43 R4” to create a DirectX 12 solo profile. For Duo, use PC43 R3.")),Ui.Note(Gpt.EngineStatus),
                Ui.Champ("Canal",L("Public   /   mises à jour GitHub signées","Public   /   signed GitHub updates")),Ui.Note("Aucun compte requis. Le launcher ne transmet ni sauvegarde, ni journal, ni fichier du jeu.")));
        }
        static FrameworkElement Compare(string label,string value) {
            var p=Ui.Pile(Ui.Txt(label,13,"Doux"),Ui.Etroit(value,26,"Neon",true));
            p.Margin=new Thickness(0,2,29,8);return p;
        }
        static string Val(Dictionary<string,string> b,string k,string fallback="—") { return b.ContainsKey(k)&&b[k].Length>0 ? b[k] : fallback; }
        string BilanPath {get {return EnEssai ? selection.Logs : Path.Combine(Gpt.Pack(Gpt.ProfileRoot),"logs");}}
        FrameworkElement CarteGptBilan() {
            var b=Gpt.Read(Path.Combine(BilanPath,"bilan.ini"));
            var m=Gpt.Read(Path.Combine(BilanPath,"session.ini"));
            bool recorded=Val(b,"fps","")!="" && Val(m,"code","")=="0";
            if(!recorded) return Ui.Carte(Ui.Section("Suivi de partie"),
                m.ContainsKey("bar_repli")?Ui.Puce("Alerte",Val(m,"bar_repli")=="1"?"Sortie en erreur. La copie directe en VRAM a été désactivée.":"Sortie en erreur. Impossible de désactiver la copie directe en VRAM."):null,
                Ui.Note(m.Count>0?"Le dernier lancement n’a pas donné de mesure complète. Les données précédentes restent dans l’historique.":"Les premiers résultats GPT apparaîtront ici après ta partie. Le calcul se fait sur ce PC une fois le jeu fermé."),
                Page==2 ? null : Ui.Rangee(Ui.Bouton("Performances",()=>Aller(2))));
            string bas=(Val(b,"bas_sorte")=="borne"?"≥ ":"")+Gpt.Metric(b,"bas");
            var fg=Val(m,"fg").Replace("FG off","Désactivée");
            bool requested=Val(b,"fg_f10","0")=="1"||fg.StartsWith("DLSS")||fg.StartsWith("FSR");
            string status=b.ContainsKey("ajoutees")&&b["ajoutees"]!="0"?Gpt.Metric(b,"ajoutees"," images supplémentaires relevées",1,0):
                requested&&Val(b,"dlss_dispo","")=="0"&&fg.IndexOf("FSR")<0?"DLSS-G était indisponible au démarrage de cette partie. Choisis DLSS-G avant de jouer ou active « Prête en jeu » pour F10.":
                requested&&b.ContainsKey("ajoutees")?"Génération demandée sans image supplémentaire confirmée.":requested?"Génération demandée, résultat non vérifié.":null;
            return Ui.Carte(Ui.Section((Val(m,"essai","off")=="off"?"Partie":Gpt.TrialTitle(Val(m,"essai","off")))+"   /   "+Val(m,"image").Replace("quality","Qualité").Replace("balanced","Équilibré")),
                Ui.Rangee(Compare("FPS réels",Gpt.Metric(b,"fps")),Compare("FPS affichés",Gpt.Metric(b,"fps_aff")),Compare("1 % bas",bas),Compare(Val(b,"origine_latence","")=="simulation"?"Simulation → GPU":Val(b,"origine_latence","")=="mixte"?"Latence mixte":"Latence",Gpt.Metric(b,"latence_ms"," ms")),Compare("Gels > 100 ms",Gpt.Metric(b,"gels100","",1,0))),
                b.ContainsKey("p95_ms")&&Val(b,"p95_ms","")!=""?Ui.Champ("P95 de la session",Gpt.Metric(b,"p95_ms"," ms")):null,
                Ui.Note(Val(m,"date")+"   ·   "+Gpt.Metric(b,"minutes"," min en jeu")+"   ·   "+Gpt.ProfileName+"   ·   Génération au départ · "+fg),
                m.ContainsKey("machine")?Ui.Note(Val(m,"machine")):null,
                Val(m,"sl_prepare","0")=="1"&&Val(b,"latence_ms","")==""?Ui.Note("Aucune latence exploitable avec Streamline. Le chemin direct est disponible via « Sur demande »."):null,
                status==null?null:Ui.Puce(b.ContainsKey("ajoutees")&&b["ajoutees"]!="0"?"Bon":"Alerte",status));
        }
        FrameworkElement ComparerPoste(Dictionary<string,string> b,string k,string titre,string unite,int echelle) {
            if(!b.ContainsKey("temoin_"+k)||!b.ContainsKey("essai_"+k))return null;
            return Ui.Champ(titre+"   ·   "+Gpt.Metric(b,"commun_"+k," s",1,0),
                Gpt.Metric(b,"temoin_"+k,unite,echelle,2)+"   →   "+Gpt.Metric(b,"essai_"+k,unite,echelle,2));
        }
        FrameworkElement PageGptPerf() {
            if(EnEssai){
                bool modern=selection.Modern || selection==MoteurTest.V1919;
                return Ui.Pile(Ui.Titre("Performances   /   "+selection.Build),modern?Comparaison24():null,
                    modern?Pipelines24():null,ResultatEssai(false),OptionsRetour191());
            }
            var page=Ui.Pile(Ui.Titre("Performances"),CarteGptBilan());
            var b=Gpt.Read(Path.Combine(BilanPath,"bilan.ini"));
            var m=Gpt.Read(Path.Combine(BilanPath,"session.ini"));
            string calcul=Val(m,"calcul","off");
            if(calcul!="off"||b.ContainsKey("gpu_mesures")) {
                string resultat=Val(b,"calcul_resultat","");
                string decision=resultat=="garde"?"Gain confirmé sur ces passages. Le suivi continue à la prochaine partie.":
                    resultat=="latence"?"Retour au profil habituel. La latence a augmenté sur les passages comparables.":
                    resultat=="lent"?"Retour au profil habituel. Le gain de cadence est insuffisant.":
                    resultat=="regularite"?"Retour au profil habituel. Le 1 % bas, les gels ou les omissions se sont dégradés.":
                    resultat=="inactif"?"Retour au profil habituel. Aucune activité de calcul distincte confirmée.":
                    "Retour au profil habituel. Pas assez de mesures comparables pour garder l’essai.";
                page.Children.Add(Ui.Carte(Ui.Section(calcul!="off"?"Calcul parallèle   /   "+Val(m,"rendu")+" fils":"Files de la carte graphique"),
                    calcul!="off"?Ui.Note(decision):null,
                    b.ContainsKey("hnh_differees")?Ui.Champ("Présentations décalées en jeu",Val(b,"hnh_differees")):null,
                    b.ContainsKey("hnh_entree_ms")?Ui.Champ("Lecture des commandes → fin de Present",Gpt.Metric(b,"hnh_entree_ms"," ms",1,2)):null,
                    b.ContainsKey("hnh_entree_ms")?Ui.Note("Durée côté processeur sur "+Val(b,"hnh_entrees")+" images corrélées. Le délai du clavier et celui de l’écran restent inconnus."):null,
                    b.ContainsKey("hnh_long_ms")?Ui.Champ("Plus long lot de traduction",Gpt.Metric(b,"hnh_long_ms"," ms",1,1)):null,
                    b.ContainsKey("hnh_ancien_ms")?Ui.Champ("Simulation → GPU à charge proche",Gpt.Metric(b,"hnh_ancien_ms"," ms",1,2)+" → "+Gpt.Metric(b,"hnh_actuel_ms"," ms",1,2)):null,
                    b.ContainsKey("hnh_ancien_ms")?Ui.Note("Comparaison hors génération avec la partie du "+Val(b,"hnh_date")+" sur "+Gpt.Metric(b,"hnh_commun_s"," s")+"."):null,
                    b.ContainsKey("gpu_mesures")?Ui.Champ("Relevés avec calcul séparé",Val(b,"gpu_actifs")+" sur "+Val(b,"gpu_mesures")):null,
                    b.ContainsKey("gpu_calcul_ms")?Ui.Champ("Temps sur la file de calcul",Gpt.Metric(b,"gpu_calcul_ms"," ms par image mesurée",1,2)):null,
                    b.ContainsKey("gpu_retard_ms")?Ui.Champ("Attente de commandes non envoyées",Gpt.Metric(b,"gpu_retard_ms"," ms sur ",1,2)+Val(b,"gpu_retard_n")+" relevés"):null,
                    Ui.Note("La sonde observe une image sur 600. Les files peuvent travailler en même temps. Leurs durées ne s’additionnent pas.")));
            }
            if(b.ContainsKey("sans_fps")||b.ContainsKey("avec_fps"))page.Children.Add(Ui.Carte(Ui.Section("Cadence par mode"),
                b.ContainsKey("sans_fps")?Ui.Champ("Sans génération après 1 min   ·   "+Gpt.Metric(b,"sans_s"," s",1,0),
                    Gpt.Metric(b,"sans_fps"," FPS réels")+"   ·   "+Gpt.Metric(b,"sans_bas"," au 1 % bas")):null,
                b.ContainsKey("sans_gels")?Ui.Champ("Gels de plus de 100 ms sur cette période",Val(b,"sans_gels")):null,
                b.ContainsKey("sans_attente_ms")?Ui.Champ("Attente de présentation sans génération",Gpt.Metric(b,"sans_attente_ms"," ms par image",1,2)):null,
                b.ContainsKey("avec_fps")?Ui.Champ("Génération active   ·   "+Gpt.Metric(b,"avec_s"," s",1,0),
                    Gpt.Metric(b,"avec_fps"," FPS réels")+"   ·   "+Gpt.Metric(b,"avec_aff"," affichés")):null,
                b.ContainsKey("transition_s")?Ui.Note("Les changements de mode et les intervalles partiels restent inclus dans le bilan global."):null,
                Val(m,"sl_prepare","0")=="1"&&b.ContainsKey("sans_attente_ms")&&Val(b,"ajoutees","0")=="0"?Ui.Note("Streamline était chargé. Pour privilégier les FPS réels, choisis « Sur demande » et coupe la génération avant de jouer."):null));
            if(b.ContainsKey("drained_s"))page.Children.Add(Ui.Carte(Ui.Section("Préparation du dernier lancement"),
                Ui.Rangee(Compare("File de pipelines",Gpt.Metric(b,"drained_s"," s")),Compare("Rendu prêt",Gpt.Metric(b,"ready_s"," s")),Compare("Attente du rendu",Gpt.Metric(b,"phase_ms"," ms",1,0))),
                Ui.Note("Depuis le démarrage des tâches graphiques. Le rendu peut attendre d’autres chargements après la fin des pipelines."),
                b.ContainsKey("depart_selected")?Ui.Champ("Variantes graphiques retenues au départ",Val(b,"depart_selected")+" sur "+Val(b,"depart_listed")):null,
                Ui.Champ("Pipelines",Gpt.Metric(b,"loaded_with_blob"," en cache",1,0)+"   /   "+Gpt.Metric(b,"made_without",Val(b,"made_without")=="1"?" créé":" créés",1,0)),
                b.ContainsKey("omissions")?Ui.Champ("Relevés avec dessins omis",Val(b,"omissions")):null,
                b.ContainsKey("promoted")?Ui.Champ("Textures réutilisées après prolongation",Val(b,"hit_promoted")+"   /   "+Val(b,"promoted")):null));
            if(b.ContainsKey("prep_moy"))page.Children.Add(Ui.Carte(Ui.Section("Processeur et mémoire en jeu"),
                Val(m,"traduction","auto")!="auto"?Ui.Champ("Fils demandés en jeu",Val(m,"rendu")+" rendu   ·   "+Val(m,"traduction")+" traduction   ·   "+Val(m,"compilation_jeu")+" compilation au maximum"):null,
                Ui.Champ("Préparation par image",Gpt.Metric(b,"prep_moy"," ms",1,2)),
                b.ContainsKey("coeurs_moy")?Ui.Champ("Charge moyenne du jeu",Gpt.Metric(b,"coeurs_moy"," processeurs logiques équivalents",1,2)):null,
                b.ContainsKey("fils_fond")?Ui.Champ("Processeurs logiques pour le travail de fond",Val(b,"fils_fond")):null,
                b.ContainsKey("cpu_moy")?Ui.Champ("Calcul cumulé sur tous les cœurs",Gpt.Metric(b,"cpu_moy"," ms par image",1,1)):null,
                b.ContainsKey("ws_moy")?Ui.Champ("RAM résidente",Gpt.Metric(b,"ws_moy"," Gio en moyenne",1024,2)):null,
                b.ContainsKey("prive_moy")?Ui.Champ("Mémoire privée engagée",Gpt.Metric(b,"prive_moy"," Gio en moyenne",1024,2)):null,
                b.ContainsKey("carte_moy")?Ui.Champ("VRAM dédiée",Gpt.Metric(b,"carte_moy"," Gio en moyenne",1024,2)):null,
                b.ContainsKey("partagee_moy")?Ui.Champ("Mémoire GPU partagée",Gpt.Metric(b,"partagee_moy"," Gio en moyenne",1024,2)):null,
                b.ContainsKey("vram_detail_pic")?Ui.Champ("VRAM au pic des relevés détaillés",Gpt.Metric(b,"vram_detail_pic"," Gio",1024,2)):null,
                b.ContainsKey("lanes_transfer_empty_mib")?Ui.Champ("Blocs de transfert vides",Gpt.Metric(b,"lanes_transfer_empty_mib"," Mio au pic observé",1,0)):null,
                b.ContainsKey("lanes_waits_transfert")?Ui.Champ("Attentes de l’allocateur de transfert",Val(b,"lanes_waits_transfert")+"   ·   "+Gpt.Metric(b,"lanes_us_transfert"," ms cumulées",1000,2)):null,
                b.ContainsKey("soft_mib_min")?Ui.Champ("Cible VRAM la plus basse",Gpt.Metric(b,"soft_mib_min"," Gio",1024,2)):null,
                b.ContainsKey("vram_releves")?Ui.Champ("Cache de textures réduit",Val(b,"serres")+" relevés sur "+Val(b,"vram_releves")):null,
                b.ContainsKey("compact_mio")?Ui.Champ("Textures déplacées",Gpt.Metric(b,"compact_mio"," Mio",1,0)):null,
                b.ContainsKey("zlib_pic")?Ui.Champ("Cache de décompression",Gpt.Metric(b,"zlib_pic"," Mio au pic",1,0)+"   ·   plafond minimal "+Gpt.Metric(b,"zlib_min"," Mio",1,0)):null,
                b.ContainsKey("bar_max")?Ui.Champ("Tampons à copie unique",Gpt.Metric(b,"bar_max"," Mio au pic",1,0)):null,
                b.ContainsKey("reveil_us")?Ui.Champ("Attente des écritures directes",Gpt.Metric(b,"reveil_us"," µs par image",1,2)):null,
                Ui.Note("Les moyennes excluent les menus. La mémoire privée engagée peut dépasser la RAM résidente. Le temps CPU cumulé additionne les cœurs qui travaillent en parallèle.")));
            var lab=CarteEssais();if(lab!=null)page.Children.Add(lab);
            bool normale=Val(m,"essai","off")=="off";
            if(b.ContainsKey("commun_s")) page.Children.Add(Ui.Carte(Ui.Section(normale?"Comparaison avec une partie précédente":"Comparaison avec le témoin"),
                Val(b,"calcul_x2","0")=="1"?Ui.Note("Rendu réel avec calcul parallèle et DLSS-G ×2 face au profil direct du "+Val(b,"date_avant")+". Images générées et transitions exclues du calcul. Les deux réglages ont changé."):
                Val(b,"calcul_sans","0")=="1"?Ui.Note("Comparaison avec le profil direct du "+Val(b,"date_avant")+". Seules les périodes complètes sans génération après la première minute comptent."):
                normale?Ui.Note(Val(b,"date_avant","Partie précédente")+"   ·   Même carte et mêmes réglages au départ. Première minute et génération exclues."):null,
                Ui.Rangee(Compare(normale?"Avant":"Témoin",Gpt.Metric(b,"temoin_fps"," FPS")),Compare(normale?"Maintenant":"Essai",Gpt.Metric(b,"essai_fps"," FPS")),Compare("Durée comparable",Gpt.Metric(b,"commun_s"," s"))),
                ComparerPoste(b,"presentation","Attente de présentation"," ms",1),
                ComparerPoste(b,"prep","Préparation"," ms",1),
                ComparerPoste(b,"cpu","Calcul CPU cumulé par image"," ms",1),
                ComparerPoste(b,"ws","RAM résidente"," Gio",1024),
                ComparerPoste(b,"prive","Mémoire engagée"," Gio",1024),
                b.ContainsKey("temoin_dediee")?ComparerPoste(b,"dediee","VRAM dédiée"," Gio",1024):ComparerPoste(b,"carte","VRAM dédiée"," Gio",1024),
                ComparerPoste(b,"partagee","Mémoire GPU partagée"," Gio",1024),
                Ui.Note("Blocs regroupés par nombre de dessins par image. Les scènes peuvent varier. Ce résultat seul ne valide pas un gain.")));
            if(b.ContainsKey("pire_gel_ms")&&File.Exists(Path.Combine(BilanPath,"gels.csv")))page.Children.Add(Ui.Carte(Ui.Section("Ralentissements"),
                Ui.Champ("Plus long gel",Gpt.Metric(b,"pire_gel_ms"," ms")),Ui.Note("Le détail par image inclut la préparation, les attentes et les copies. Les durées peuvent se recouper."),
                Ui.Rangee(Ui.Bouton("Voir les relevés",()=>Ouvrir(BilanPath)))));
            if(m.Count>0) page.Children.Add(Ui.Carte(Ui.Section("Mémoire de la dernière session GPT"),
                Ui.Champ("RAM résidente",Gpt.Metric(m,"ws_mean"," Gio",1024,2)+" en moyenne   /   pic "+Gpt.Metric(m,"ws_max"," Gio",1024,2)),
                Ui.Champ("Mémoire engagée",Gpt.Metric(m,"private_max"," Gio au pic",1024,2)),
                Ui.Champ("VRAM du bilan périodique",Gpt.Metric(b,"vram_mio"," Gio au pic",1024,2)),
                m.ContainsKey("gpu_samples")?Ui.Champ("GPU sous Windows",Gpt.Metric(m,"gpu_dedicated_max"," Gio dédiés",1024,2)+"   /   "+Gpt.Metric(m,"gpu_shared_max"," Gio partagés au pic",1024,2)):null,
                m.ContainsKey("ram_samples")?Ui.Champ("RAM disponible",Gpt.Metric(m,"ram_available_min"," Gio au minimum",1024,2)):null,
                Ui.Note("La RAM résidente est la mémoire physique occupée. La mémoire privée engagée peut aussi inclure des pages hors RAM. Les relevés couvrent le processus entier, chargement compris.")));
            var r=Gpt.Read(Path.Combine(Gpt.Root,"reference.ini"));
            if(r.Count>0) page.Children.Add(Ui.Carte(Ui.Section("Référence HNH   /   14 décembre 2026"),
                Ui.Note("Lot 2 avant la copie GPT    ·    Series X    ·    RTX 5080    ·    1440p DLSS Qualité    ·    22 min"),
                Ui.Rangee(Compare("FPS réels",Gpt.Metric(r,"fps","",1,2)),Compare("1 % bas",Gpt.Metric(r,"bas")),Compare("Latence",Gpt.Metric(r,"latence_ms"," ms")),Compare("Gels > 100 ms",Val(r,"gels100"))),
                Ui.Champ("RAM résidente","12,30 Gio en moyenne   /   14,25 Gio au pic"),
                Ui.Champ("Mémoire engagée","25,32 Gio au pic"),
                Ui.Champ("GPU sous Windows","8,84 Gio dédiés   /   2,04 Gio partagés au pic"),
                Ui.Note("Ces résultats viennent de la partie HNH d’origine. Aucune mesure Series S, RTX 5070 ou RTX 4070 n’est incluse.")));
            page.Children.Add(Ui.Carte(Ui.Section("Objectif de fluidité"),Ui.Note("Cible finale de 120 FPS réels sur les trois configurations, soit 8,33 ms par image. Premier palier de 60 FPS de moyenne, 55 au 1 % bas, sans gel de plus de 100 ms. Les images générées sont exclues."),
                Ui.Rangee(Ui.Bouton("Ouvrir les relevés",()=>Ouvrir(BilanPath),null,Directory.Exists(BilanPath)),Ui.Bouton("Réglages du jeu",()=>Aller(5),null,ModeVodka))));
            return page;
        }
        void Basculer(string root) {
            if(VerrouVersion)return;
            if(Gpt.ProfileRoot==Gpt.Root && root==Gpt.ProfileS){
                retourConsoleX=!versionAttendue; versionConsoleX=selection; modeConsoleX=profil191;
            }
            Gpt.SelectProfile(root);
            selection=null;profil191=0;panel24=0;overwrite24=null;versionAttendue=false;
            if(root==Gpt.Root && retourConsoleX){
                if(versionConsoleX!=null && versionConsoleX.Available && (!versionConsoleX.Choices || !C1926.Suspended(versionConsoleX))){
                    selection=versionConsoleX;profil191=modeConsoleX;
                }
            }else{
                RestoreHome24();
            }
            E.Racine=root;E.InstallationPresente=Installation.EstUneInstallation(root);
            E.Reglages.Installation=root;E.Reglages.Enregistrer();
            E.DernierePartie.Clear();
            Horizon.ChoisirJournal(E); Horizon.LireVodka(E);
            Aller(0);
        }
        async Task ReprendreHnh() {
            if(E.Occupe || LancementVodka.VodkaTourne() || Gpt.ProfileRoot!=Gpt.Root || PaquetCommun==null) return;
            var p=PaquetCommun;
            if(!await Demander("Reprendre la progression HNH ?", "La progression HNH actuelle remplacera celle de GPT. Une copie de sécurité de ta partie GPT sera conservée. Tes touches et tes réglages resteront inchangés.", "Importer la progression", "Annuler", true)) return;
            var status=await Travailler("Import de la partie HNH",false,(suivi,a)=>Gpt.ImportSave(p));
            if(status!=null)Dire(status,"Bon");
            Rafraichir();
        }
        FrameworkElement PageGptProfils() {
            if(EnEssai) {
                var copies191=Path.Combine(selection.Root,"avant-test");
                return Ui.Pile(Ui.Titre("Sauvegardes"),
                    Ui.Carte(Ui.Section(Gpt.ProfileName+"   /   "+selection.Build),
                        Ui.Note("Les profils de cette version partagent la même sauvegarde de test. Une copie est conservée avant chaque lancement."),
                        Ui.Rangee(Ui.Bouton("Voir les copies de test",()=>Ouvrir(copies191),null,Directory.Exists(copies191)))),
                    OptionsRetour191());
            }
            bool idle=!E.Occupe&&!LancementVodka.VodkaTourne();
            bool x=Gpt.Exists(Gpt.Root),s=Gpt.Exists(Gpt.ProfileS);
            var p=Ui.Pile(Ui.Titre("Sauvegardes"),
                Ui.Carte(Ui.Section("Profils de console"),Ui.Champ("Profil actif",ModeVodka ? Gpt.ProfileName : "Aucun"),

                Ui.Champ("Series X",x?"Installation locale associée":"Non configuré"),Ui.Champ("Series S",s?"Installation locale associée":"Aucune copie associée"),
                Ui.Rangee(ChoixConsole(false,idle),ChoixConsole(true,idle)),
                Ui.Note(L("Chaque console conserve ses propres sauvegardes, réglages et cache.","Each console keeps its own saves, settings and cache."))));
            if(Page==0) {
                if(Online.Allume)p.Children.Add(Ui.Carte(Ui.Section("HNH Club"),
                    Ui.Note(L("Joue avec tes amis. Un clic, et le jeu se lance tout seul.","Play with your friends. One click, and the game starts by itself.")),
                    Ui.Rangee(B("accueil-online",L("Ouvrir le HNH Club","Open HNH Club"),()=>Aller(PageOnlineNo),"Principal",idle))));
                p.Children.Add(MenusEnJeu(false));
            }
            if(!ProfilsPrets)p.Children.Add(CarteAssociation(idle));
            if(!ModeVodka) {
                p.Children.Add(Ui.Carte(Ui.Section("Coopération"),
                    Ui.Note(CoopGpt.Ready?"Coop installée. Dans Online, vérifie tes fichiers ou teste la connexion à deux.":"Teste la connexion dans Online sans jeu. Installer la coop télécharge LarpCity 1.2.4 et 4PlayersCoop 1.1.0 (143 Mo)."),
                    Ui.Rangee(BoutonOnline(idle),CoopGpt.Ready?null:Ui.Bouton("Installer la coop",()=>Agir(InstallerCoop),null,idle))));
            }
            if(ModeVodka) {
                var pc=PaquetCommun;
                var copies=SauvegardesVodka.Copies(E.Racine,pc);
                p.Children.Add(Ui.Carte(Ui.Section("Sauvegardes GPT"),PuceProfil(pc),Ui.Champ("Copies vérifiées",copies.Count.ToString()),
                    Ui.Champ("Dernière copie",copies.Count==0?"Avant ta prochaine partie":QuandCopie(copies[0])),
                    Ui.Rangee(Ui.Bouton("Créer une copie",()=>Agir(async ()=>{
                        var result=await Travailler("Copie protégée",false,(suivi,a)=>SauvegardesVodka.Garder(E.Racine,pc,"manuelle",DateTime.Now));
                        if(result!=null)Dire(result.Reussie?SauvegardesVodka.Phrase(result):result.Erreur,result.Reussie?"Bon":"Mauvais");Rafraichir();}),null,idle),
                        Ui.Bouton("Voir les copies",()=>Ouvrir(SauvegardesVodka.Racine(E.Racine,pc)),null,copies.Count>0),
                        Gpt.ProfileRoot==Gpt.Root && Directory.Exists(Gpt.HnhSaves) ? Ui.Bouton("Importer la progression HNH",()=>Agir(()=>ReprendreHnh()),null,idle) : null),
                    Ui.Note("Les changements de profil ne déplacent pas ta progression. Le launcher HNH d’origine reste disponible sur ton Bureau.")));
            }
            return p;
        }
    }
}
