using System;
using System.IO;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Automation;
using System.Collections.Generic;

namespace Hnh {
    sealed partial class VuePrincipale {
        // Sélection locale à cette fenêtre. Au prochain démarrage on retrouve la partie habituelle.
        MoteurTest selection;
        int profil191;
        internal bool EnEssai {get{return selection!=null && selection.AllowedPlatform;}}
        internal MoteurTest Selection {get{return selection;}}
        internal int Profil191 {get{return profil191;}}
        bool VerrouVersion {get{return E.Occupe || E.JeuLance || LancementVodka.VodkaTourne();}}
        string VersionOrdinaire {get{return PaquetActif!=null && Gpt.UseGpt(PaquetActif)?PaquetPublic.Moteur:"Origine";}}
        void ChoisirMoteur(MoteurTest test) {
            if(VerrouVersion || (test!=null && !test.Available))return;
            versionAttendue=false;
            if(selection!=test){panel24=0;overwrite24=null;E.DernierePartie.Clear();profil191=C1927.Initial(test);}
            selection=test;
            if(Page==0||Page==4||Page==11)Rafraichir();else Aller(0);
        }
        static Button ChoixVersion(string label,bool active,bool libre,Action click) {
            var b=Ui.Bouton(label,click,active?"Principal":null,libre);
            b.Margin=new Thickness(0,0,7,0);b.Padding=new Thickness(14,5,14,6);
            b.FontSize=14;b.MinHeight=32;
            AutomationProperties.SetName(b,Langue.Voir(label)+(active?L(", sélectionné",", selected"):""));

            return b;
        }
        bool autresVersions;
        FrameworkElement ChoixMoteur(bool libre) {
            var stable=ChoixVersion(VersionOrdinaire+L("  ·  Ancienne","  ·  Legacy"),!EnEssai&&!versionAttendue,libre,()=>ChoisirMoteur(null));
            stable.ToolTip="L’ancienne version du jeu, avec sa propre partie et ses propres réglages.";
            var row=Ui.Rangee(stable);
            var anciens=Ui.Rangee();
            if(MoteurTest.V1943.Available){
                var pc43=ChoixVersion("1.9.43  ·  PC43",selection==MoteurTest.V1943,libre,()=>ChoisirMoteur(MoteurTest.V1943));
                pc43.ToolTip="Profil PC43 indépendant. Fichiers, chargement, envoi GPU et mémoire.";
                AutomationProperties.SetAutomationId(pc43,"solo-1943");
                anciens.Children.Insert(0,pc43);
            }else if(Commun43.Offered){
                var create43=ChoixVersion("Préparer PC43",false,libre,()=>Agir(Preparer43));
                AutomationProperties.SetAutomationId(create43,"preparer-1943");
                anciens.Children.Insert(0,create43);
            }
            if(MoteurTest.V1942.Available){
                var pc=ChoixVersion("1.9.42   ·   PC",selection==MoteurTest.V1942,libre,()=>ChoisirMoteur(MoteurTest.V1942));
                pc.ToolTip="Même moteur qu’Online. Progression solo indépendante du salon.";
                AutomationProperties.SetAutomationId(pc,"solo-1942");
                anciens.Children.Insert(anciens.Children.Count,pc);
            }else if(Commun42.Offered){
                var pc=ChoixVersion("Préparer 1.9.42  ·  "+Gpt.ProfileName,false,libre,()=>Agir(Preparer42));
                pc.ToolTip="Reprendre les sauvegardes et les caches du profil habituel de cette console.";
                anciens.Children.Insert(anciens.Children.Count,pc);
            }
            if(ProfilRC3.Offered){
                var rc3=ChoixVersion("Préparer "+C1931C.Build+" · "+Gpt.ProfileName,false,libre,()=>Agir(()=>PreparerRC3()));
                rc3.ToolTip="Nouvelle partie avec progression et cache séparés sur "+Gpt.ProfileName+".";
                anciens.Children.Add(rc3);
            }
            if(MoteurTest.V1943R3.Available){
                var r3=ChoixVersion("PC43 R3",selection==MoteurTest.V1943R3,libre,()=>ChoisirMoteur(MoteurTest.V1943R3));
                r3.ToolTip="1.9.43 R3  ·  Même moteur qu’en Duo. Sauvegardes et caches séparés de PC43.";
                AutomationProperties.SetAutomationId(r3,"solo-1943r3");
                row.Children.Insert(0,r3);
            }else if(CommunR3.Offered){
                var next=ChoixVersion("Préparer PC43 R3",false,libre,()=>Agir(PreparerR3));
                AutomationProperties.SetAutomationId(next,"preparer-1943r3");
                row.Children.Insert(0,next);
            }
            if(MoteurTest.V1943R4.Available){
                var r4=ChoixVersion("PC43 R4  ·  Solo",selection==MoteurTest.V1943R4,libre,()=>ChoisirMoteur(MoteurTest.V1943R4));
                r4.ToolTip="1.9.43 R4  ·  Solo Series X en DirectX 12. Sauvegarde et cache séparés.";
                AutomationProperties.SetAutomationId(r4,"solo-1943r4");
                row.Children.Insert(0,r4);
            }else if(CommunR4.Offered){
                var r4=ChoixVersion(L("Préparer PC43 R4","Set up PC43 R4"),false,libre,()=>Agir(PreparerR4));
                r4.ToolTip="Solo Series X en DirectX 12. Copie ta progression dans un profil séparé.";
                AutomationProperties.SetAutomationId(r4,"preparer-1943r4");
                row.Children.Insert(0,r4);
            }
            foreach(var test in MoteurTest.All) {
                if(MoteurTest.Pc43(test) || test==MoteurTest.V1942 || (!test.Available && selection!=test))continue;
                var button=ChoixVersion(test.Build+(test.SupportsSends?"  ·  Avancé":test.SharedModes?"  ·  Privé":test==MoteurTest.V1916?"  ·  Test":""),selection==test,libre && test.Available,()=>ChoisirMoteur(test));
                button.ToolTip="Progression indépendante, DLSS Qualité 1440p et génération désactivée";
                if(test.SharedModes)button.ToolTip="DirectX 12 par défaut. Présentation Vulkan disponible avec rendu 3D DirectX 12.";
                if(test==MoteurTest.V1922)button.ToolTip="Vulkan hybride + par défaut. FSR ×2 sur image partagée. DLSS-G disponible en DirectX 12.";
                if(test.Dual)button.ToolTip=Gpt.ProfileName+" · Données séparées. "+(C1927.Small?"PC adaptatif en 1080p, textures allégées.":"Profil A Réactif.");
                if(test==MoteurTest.V1926)button.ToolTip="Envois GPU adaptatifs, mémoire PC et comparaison avec le témoin.";
                if(test==MoteurTest.V1925)button.ToolTip="Essais mémoire indépendants. Présentation Vulkan hybride + ou DirectX 12. Génération au choix.";
                if(test==MoteurTest.V1923)button.ToolTip="Vulkan hybride + par défaut. Génération au choix selon la carte. DLSS-G sur Vulkan est expérimental.";
                anciens.Children.Add(button);
            }
            foreach(FrameworkElement b in row.Children)b.Margin=new Thickness(0,0,7,7);
            foreach(FrameworkElement b in anciens.Children)b.Margin=new Thickness(0,0,7,7);
            row.Margin=new Thickness(0,0,0,6);
            if(anciens.Children.Count==0)return row;
            bool actif=EnEssai && selection!=MoteurTest.V1943R3 && selection!=MoteurTest.V1943R4;
            string titre=actif?"Version "+selection.Build:L("Autres versions","Other versions");
            var plus=ChoixVersion(titre+(autresVersions?"  −":"  +"),actif,libre,()=>{
                autresVersions=!autresVersions;
                Rafraichir();
            });
            plus.ToolTip=autresVersions?L("Masquer les anciens profils","Hide older profiles"):L("Afficher PC43, 1.9.42 et les anciens profils","Show PC43, 1.9.42 and older profiles");
            AutomationProperties.SetAutomationId(plus,"solo-autres");
            plus.Margin=new Thickness(0,0,7,7);
            row.Children.Add(plus);
            if(!autresVersions)return row;
            anciens.Margin=new Thickness(0,0,0,13);
            return Ui.Pile(row,anciens);
        }
        internal static WrapPanel Choix1918(int mode,bool libre,Action<int> choisir,bool direct=false) {
            bool vk=MoteurTest.Vulkan1918(mode);
            int profile=mode/2;
            var dx=ChoixVersion("DirectX 12",!vk,libre,()=>choisir(MoteurTest.Mode1918(false,profile)));
            var hybride=ChoixVersion(direct?"Vulkan hybride +":"Vulkan hybride",vk,libre,()=>choisir(MoteurTest.Mode1918(true,profile)));
            var a=ChoixVersion("A   Réactif",profile==0,libre,()=>choisir(MoteurTest.Mode1918(vk,0)));
            var c=ChoixVersion("C   Lots GPU",profile==1,libre,()=>choisir(MoteurTest.Mode1918(vk,1)));
            var screen=ChoixVersion("1080p écran",profile==2,libre,()=>choisir(MoteurTest.Mode1918(vk,2)));
            var pc=ChoixVersion("PC adaptatif",profile==3,libre,()=>choisir(MoteurTest.Mode1918(vk,3)));
            dx.ToolTip="Rendu 3D et présentation DirectX 12";
            hybride.ToolTip=direct?"DirectX 12 écrit dans une texture partagée avec Vulkan. Repli automatique sur tampon puis DirectX 12.":"Présentation Vulkan et rendu 3D DirectX 12";
            a.ToolTip=MoteurTest.V1916.Details[0]+"   ·   2560 × 1440";
            c.ToolTip=MoteurTest.V1916.Details[2]+"   ·   2560 × 1440";
            screen.ToolTip="Profil A en 1920 × 1080";
            pc.ToolTip="1920 × 1080, lots GPU et chargements DXIL partagés. Fils et mémoire ajustés au lancement.";
            a.Margin=new Thickness(19,0,7,0);
            return Ui.Rangee(Ui.Rangee(dx,hybride),Ui.Rangee(a,c,screen,pc));
        }
        FrameworkElement Profils191(bool libre) {
            var group=selection==MoteurTest.V1943R4 ? Ui.Rangee() : (selection!=null && selection.SharedModes)
                ? Choix1918(profil191,libre,mode=>{
                    if(!VerrouVersion && (selection!=null && selection.SharedModes)){overwrite24=null;profil191=mode;Rafraichir();}
                },selection==MoteurTest.V1919 || MoteurTest.IsModern(selection)) : Ui.Rangee();
            if(!(selection!=null && selection.SharedModes))for(int i=0;i<selection.Labels.Length;i++) {
                int mode=i;
                var b=ChoixVersion(selection.Labels[i],mode==profil191,libre,()=>{
                    if(!VerrouVersion){overwrite24=null;profil191=mode;Rafraichir();}
                });
                b.ToolTip=selection.Details[i];
                group.Children.Add(b);
            }
            group.Margin=new Thickness(0,9,0,7);
            string resolution=selection.OutputSize(profil191)=="1920x1080"?"1080p":"1440p";
            var card=Ui.Carte(Ui.Note(Gpt.ProfileName+L("   ·   sauvegarde à part","   ·   its own separate save")+(selection==MoteurTest.V1916?L("   ·   F10, puis « Picture » : la netteté","   ·   F10, then “Picture”: the sharpness"):"")),
                group,MoteurTest.IsModern(selection)?ReglagesC21(libre):Ui.Txt(selection.Details[profil191]+"   ·   DLSS Qualité "+resolution+"   ·   Reflex   ·   Génération désactivée",14,"Doux"));
            card.Padding=new Thickness(26,20,26,20);
            return card;
        }
        FrameworkElement OptionsRetour191() {
            return Ui.Carte(Ui.Section("L’ancienne version du jeu"),
                Ui.Note(selection.Dual?"Elle a sa propre partie et ses propres réglages. Rien ne se mélange.":"La "+selection.Build+" utilise une copie de ta progression. Les réglages, le cache et le bilan de la partie habituelle restent séparés."),
                Ui.Rangee(Ui.Bouton("Passer à la "+VersionOrdinaire,()=>ChoisirMoteur(null),null,!VerrouVersion)));
        }
        FrameworkElement Page191(bool jeu) {
            bool libre=E.Charge && !VerrouVersion;
            return Ui.Pile(jeu?null:Ui.Titre(Page==9?L("Options avancées","Advanced options"):L("Image","Graphics"),Ui.Pastille(L("Tous les réglages techniques de la version ","Every technical setting of version ")+selection.Build+".")),Profils191(libre),
                jeu?Ui.BoutonJouer(LibelleJeu(),()=>Agir(()=>ContinuerPartie()),libre,haloJouer):null,OptionsRetour191());
        }
        FrameworkElement ResultatEssai(bool compact) {
            string file=Path.Combine(selection.Logs,"resultat191.txt");
            var meta=Gpt.Read(Path.Combine(selection.Logs,"session.ini"));
            var b=Gpt.Read(Path.Combine(selection.Logs,"bilan.ini"));
            int mode=Array.IndexOf(selection.Modes,Val(meta,"profil"+selection.Id,""));
            bool success=Val(meta,"code","")=="0";
            string status=E.JeuLance?"Enregistrement en cours. Le bilan sera disponible à la fermeture du jeu.":
                !success && meta.ContainsKey("code")?"Partie interrompue. Les relevés précédents restent dans l’historique.":
                success?"Le bilan détaillé reste à vérifier.":"Le premier bilan apparaîtra ici après ta partie.";
            if(!E.JeuLance && success && File.Exists(file) && new FileInfo(file).Length<=2048)
                status=File.ReadAllText(file).Trim();
            var card=Ui.Carte(Ui.Section("Dernier essai   /   "+selection.Build+(mode<0?"":"    ·    "+selection.Labels[mode])),
                Ui.Txt(status,15,"Texte"),success?Ui.Note(Val(meta,"date")+"   ·   "+Gpt.Metric(b,"minutes"," min en jeu")):null);
            var content=(StackPanel)card.Child;
            if((selection!=null && selection.SharedModes) && success){
                string actual=Val(meta,"presentation"+selection.Id,"");
                string report=actual=="vulkan-image"?"Vulkan confirmé avec texture partagée. Rendu 3D DirectX 12.":
                    actual=="vulkan-buffer"?"Vulkan confirmé via le tampon de secours. Rendu 3D DirectX 12.":
                    actual=="vulkan-transition"?"Vulkan avec changement de transfert. Comparaison à écarter.":
                    actual=="vulkan"?"Présentation Vulkan confirmée. Rendu 3D DirectX 12.":
                    actual=="dxgi"?"Chaîne de présentation DirectX 12 initialisée.":
                    actual=="mixed"?"Présentation Vulkan puis retour à DirectX 12 en cours de partie.":
                    actual=="fallback"?"Vulkan indisponible. Retour à DirectX 12.":
                    actual=="failure"||actual=="incident"?"Incident de présentation. Relance le jeu en DirectX 12.":
                    "Les relevés ne permettent pas de confirmer la présentation.";
                content.Children.Add(Ui.Note(report));
                if(selection==MoteurTest.V1942||MoteurTest.Pc43(selection)){
                    var pc=Val(meta,"HNH_GPT_1942_PLAN","");
                    if(selection==MoteurTest.V1943R4)content.Children.Add(Ui.Note("Moteur HNH   ·   Réglages légers"));
                    else if(pc!="")content.Children.Add(Ui.Note("Moteur commun   ·   "+(pc=="auto"?"Adaptatif":pc=="latency"?"Latence":"Fixe")+
                        "   ·   Fils demandés   "+Val(meta,"LARP_THIN_THREADS","—")+" pour la traduction, "+Val(meta,"LARP_IN_WORLD_PIPELINE_WORKERS","—")+" pour les pipelines en jeu."));
                }
                if(selection.SupportsSends){
                    if(selection==MoteurTest.V1930)content.Children.Add(Ui.Note("Traduction RC2   ·   "+C1930.Summary(Val(meta,"traduction1930",""),Val(meta,"traduction_vue1930",""))));
                    if(selection==MoteurTest.V1931B)content.Children.Add(Ui.Note("Profil RC2   ·   "+Val(meta,"architecture193102","inconnu")+"   ·   "+Val(meta,"architecture_vue193102","à vérifier")+"   ·   "+C1931B.Summary(Val(meta,"traduction193102",""),Val(meta,"traduction_vue193102",""))));
                    if(selection==MoteurTest.V1931C)content.Children.Add(Ui.Note("Profil RC3   ·   "+Val(meta,"architecture193103","inconnu")+"   ·   "+Val(meta,"architecture_vue193103","à vérifier")+"   ·   "+C1931C.Summary(Val(meta,"traduction193103",""),Val(meta,"traduction_vue193103",""))));
                    if(selection==MoteurTest.V1931)content.Children.Add(Ui.Note("Profil RC1   ·   "+Val(meta,"profil1931","inconnu")+"   ·   "+C1931.Summary(Val(meta,"traduction1931",""),Val(meta,"traduction_vue1931",""))));
                    if(selection.Dual)content.Children.Add(Ui.Note("Console demandée   ·   "+Val(meta,"console_demandee","—")+"    /    Observée   ·   "+Val(meta,"console_observee","—")));
                    if(selection!=MoteurTest.V1943R4)content.Children.Add(Ui.Note("Envois GPU   ·   "+C1926.Summary(Val(meta,"envoi"+selection.Id,""),Val(meta,"envoi_vue"+selection.Id,""))));
                    if(selection!=MoteurTest.V1943R4)content.Children.Add(Ui.Note("Mémoire PC   ·   "+C1925.Summary(Val(meta,"memoire"+selection.Id,""),Val(meta,"memoire_vue"+selection.Id,""))));
                }
                if(selection==MoteurTest.V1925)
                    content.Children.Add(Ui.Note("Mémoire PC   ·   "+C1925.Summary(Val(meta,"memoire1925",""),Val(meta,"memoire_vue1925",""))));
                if(selection.Choices && MoteurTest.Vulkan1918(mode))
                    content.Children.Add(Ui.Note(C1923.Summary(Val(meta,"sl_vulkan"+selection.Id,""),Val(meta,"fsr_vulkan"+selection.Id,""))));
            }else if(selection.NewEngine && success){
                string count=Val(b,"hnh_differees","");
                string message=count==""?"Présentation non vérifiée.":count=="0"?
                    (selection.Deferred(mode)?"Présentation décalée demandée mais non observée.":"Présentation directe observée."):
                    "Présentations décalées en jeu   ·   "+count;
                content.Children.Add(Ui.Note(message));
            }
            if(!compact && success) {
                if(b.ContainsKey("latence_ms"))content.Children.Add(Ui.Champ(Val(b,"origine_latence","")=="simulation"?"Simulation → GPU":"Latence",Gpt.Metric(b,"latence_ms"," ms",1,2)));
                if(meta.ContainsKey("ws_mean"))content.Children.Add(Ui.Champ("RAM résidente moyenne",Gpt.Metric(meta,"ws_mean"," Gio",1024,2)));
                if(b.ContainsKey("vram_mio"))content.Children.Add(Ui.Champ("VRAM",Gpt.Metric(b,"vram_mio"," Gio",1024,2)));
            }
            if(compact)content.Children.Add(Ui.Rangee(Ui.Bouton("Voir les performances   ›",()=>Aller(2))));
            else content.Children.Add(Ui.Rangee(Ui.Bouton("Ouvrir les relevés",()=>Ouvrir(selection.Logs),null,Directory.Exists(selection.Logs))));
            return card;
        }
        async Task Jouer191() {
            if(ModsActifs){await JouerMods();return;}
            if(VerrouVersion || !EnEssai || !selection.Available){Dire("La version sélectionnée est indisponible ou occupée.","Alerte");return;}
            int mode=profil191;
            var requested=selection;
            PaquetVodka p;
            E.Occupe=true;
            try {
                Rafraichir();
                p=await Task.Run(()=>{
                    if(Vodka.CeQuiTourne().Count!=0)throw new IOException("Une autre partie ou opération est déjà en cours.");
                    var pack=requested.Inspect(mode);
                    if(MoteurTest.IsModern(requested))C21.Launchable(pack,mode);
                    requested.Command(pack,mode);
                    return pack;
                });
            }catch(Exception e){Dire(requested.Build+"   ·   "+e.Message,"Alerte");return;}
            finally{E.Occupe=false;Rafraichir();}
            if(!EnEssai || requested!=selection || VerrouVersion || profil191!=mode)return;
            if(E.Diag!=null && E.Diag.Nombre(Gravite.Bloque)>0 &&
                !await Demander("Lancer quand même ?","Le diagnostic signale un point bloquant. Vérifie le diagnostic avant de jouer.","Lancer quand même","Annuler",true))return;
            if(!EnEssai || requested!=selection || VerrouVersion || profil191!=mode)return;
            var result=await Jeu("Essai "+selection.Build+"   ·   "+selection.Labels[mode],selection.Request(p,mode),p,"essai"+requested.Id);
            if(result!=null)Finir(result,new List<string>{requested.Build+"   ·   "+selection.Labels[mode]+"   ·   Sauvegarde séparée"});
            Rafraichir();
        }
    }
}
