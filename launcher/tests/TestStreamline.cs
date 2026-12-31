// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Threading;
using System.Collections.Generic;
using System.Threading;
using System.Threading.Tasks;

// Lance uniquement la vue dans un dossier de test. Aucune DLL téléchargée n'est chargée.
class TestStreamline {
    const BindingFlags S=BindingFlags.Static|BindingFlags.NonPublic|BindingFlags.Public;
    const BindingFlags I=BindingFlags.Instance|BindingFlags.NonPublic|BindingFlags.Public;
    static void Check(bool ok,string msg){if(!ok)throw new Exception(msg);}
    static void Set(Type type,string field,object value){
        var f=type.GetField(field,S);
        f.SetValue(null,value);
        Check(f.GetValue(null).Equals(value),field);
    }
    static IEnumerable<Button> Buttons(DependencyObject obj){
        if(obj is Button)yield return (Button)obj;
        foreach(var c in LogicalTreeHelper.GetChildren(obj))if(c is DependencyObject)
            foreach(var b in Buttons((DependencyObject)c))yield return b;
    }
    static IEnumerable<RadioButton> Options(DependencyObject obj){
        if(obj is RadioButton)yield return (RadioButton)obj;
        foreach(var c in LogicalTreeHelper.GetChildren(obj))if(c is DependencyObject)
            foreach(var r in Options((DependencyObject)c))yield return r;
    }
    static void Pump(Func<bool> done){
        var frame=new DispatcherFrame();
        var timer=new DispatcherTimer {Interval=TimeSpan.FromMilliseconds(50)};
        var end=DateTime.UtcNow.AddMinutes(12);
        timer.Tick+=(o,e)=>{
            if(done() || DateTime.UtcNow>end){timer.Stop();frame.Continue=false;}
        };
        timer.Start();
        Dispatcher.PushFrame(frame);
        Check(done(),"Délai");
    }
    [STAThread] static int Main(string[] args){
        try {
            string root=Directory.CreateDirectory(Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"essai-"+Guid.NewGuid().ToString("N"))).FullName;
            string exe=Path.Combine(root,"HNH GPT Launcher.exe");
            File.Copy(args[0],exe);
            File.Copy(args[0]+".sig",exe+".sig");
            var a=Assembly.LoadFile(exe);
            var u=a.GetType("Hnh.GptUpdate",true);
            var g=a.GetType("Hnh.Gpt",true);
            var kit=a.GetType("Hnh.KitStreamline",true);
            var video=a.GetType("Hnh.DuoVideo42",true);
            var view=a.GetType("Hnh.VuePrincipale",true);
            Set(u,"Root",root);Set(u,"Installed",exe);Set(u,"Area",Path.Combine(root,".hnh-gpt-update"));
            Set(g,"Root",root);Set(g,"ProfileRoot",root);Set(g,"ProfileS",Path.Combine(root,"Series-S"));
            Environment.SetEnvironmentVariable("HNH_GPT_DONNEES",Path.Combine(root,"preferences"));
            string dir=(string)g.GetProperty("StreamlinePath",S).GetValue(null);
            Check(dir==Path.Combine(root,"modules","streamline-2.14.16"),"Isolation");
            Func<bool> ready=()=>(bool)kit.GetProperty("Ready",S).GetValue(null);
            Func<string[]> modes=()=>(string[])video.GetMethod("Available",S).Invoke(null,new object[]{"X",Path.Combine(root,"PC43-R3","Duo-43","profils")});
            Func<string,int> max=name=>(int)g.GetMethod("MaxDlss",S).Invoke(null,new object[]{name});
            Check(max("NVIDIA GeForce RTX 5080")==4 && max("GeForce RTX 4070 Ti")==2 && max("RTX 3080")==0,"Cartes");
            Check(max("NVIDIA GeForce RTX 4060")==2 && max("GeForce RTX 4060 Laptop GPU")==2 &&
                max("RTX4060Ti")==2 && max("RTX-4060")==2 && max("NVIDIA Quadro RTX 4000")==0 &&
                max("RTX 40600")==0 && max("GeForce RTX 5060 Laptop GPU")==4,"RTX 4060 et noms voisins");
            var carte=a.GetType("Hnh.Dxgi+Carte",true);
            Func<string,uint,long,object> gpu=(nom,vendeur,mo)=>{
                var d=Activator.CreateInstance(carte);
                carte.GetField("Nom",I).SetValue(d,nom);
                carte.GetField("Fabricant",I).SetValue(d,vendeur);
                carte.GetField("Memoire",I).SetValue(d,mo<<20);
                return d;
            };
            var portable=Array.CreateInstance(carte,2);
            var igpu=gpu("Intel Iris Xe",0x8086,128);
            var rtx=gpu("NVIDIA GeForce RTX 4060 Laptop GPU",0x10de,8192);
            portable.SetValue(igpu,0);portable.SetValue(rtx,1);
            Func<object> choisirGpu=()=>g.GetMethod("PourGeneration",S).Invoke(null,new object[]{portable});
            Check(choisirGpu()==rtx,"RTX 4060 derrière le GPU intégré");
            var discrete=gpu("AMD Radeon RX 7800 XT",0x1002,16384);
            portable.SetValue(discrete,0);
            Check(choisirGpu()==discrete,"Priorité entre cartes dédiées");
            Check(!(bool)u.GetProperty("GameActive",S).GetValue(null),"Essai réservé à une machine hors partie");
            var app=new Application();
            SynchronizationContext.SetSynchronizationContext(new DispatcherSynchronizationContext(Dispatcher.CurrentDispatcher));
            var grid=(Grid)Activator.CreateInstance(view);
            var state=view.GetField("E",I).GetValue(grid);
            var opt=Activator.CreateInstance(a.GetType("Hnh.Arguments"),new object[]{new string[0]});
            a.GetType("Hnh.Horizon").GetMethod("Contexte",S).Invoke(null,new object[]{state,opt});
            state.GetType().GetField("Charge",I).SetValue(state,true);
            view.GetMethod("Aller",I).Invoke(grid,new object[]{1});
            Action auto=()=>{
                var task=(Task)view.GetMethod("MajGpt",I).Invoke(grid,new object[]{false});
                Pump(()=>task.IsCompleted);task.GetAwaiter().GetResult();
                Console.WriteLine(view.GetField("kitEtat",I).GetValue(grid));
            };
            Action manual=()=>{
                var button=Buttons(grid).Single(b=>b.Visibility==Visibility.Visible && Convert.ToString(b.Content)=="Mettre à jour");
                Check(button.IsEnabled,"Bouton indisponible");
                button.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
                Pump(()=>!(bool)view.GetField("recherche",I).GetValue(grid));
                Console.WriteLine(view.GetField("kitEtat",I).GetValue(grid));
            };
            var node=a.GetType("Hnh.NodeDuo",true);
            Set(node,"Systeme",Path.Combine(root,"sans-node","node.exe"));
            var pack=a.GetType("Hnh.ComposantsGpt",true);
            var history=a.GetType("Hnh.HistoireR3",true);
            string visit=Path.Combine(root,"PC43-R3","Duo-43","online",(string)history.GetField("Dossier",S).GetRawConstantValue());
            string coop=Path.Combine(root,"4PlayersCoop-1.1.0");
            string mod=Path.Combine(coop,"runtime","shvi","plugins","story_probe.asi");
            string ini=Path.Combine(coop,"runtime","shvi","coop.ini");
            Func<string> info=()=>Convert.ToString(view.GetField("composantsEtat",I).GetValue(grid));
            Func<bool> complete=()=>!(bool)pack.GetProperty("Necessaire",S).GetValue(null);
            Check(!complete(),"Le profil de test doit être vierge.");
            Set(g,"MaxCard",new Lazy<int>(()=>0));
            var chrono=System.Diagnostics.Stopwatch.StartNew();
            auto();
            Console.WriteLine("Installation initiale des composants en "+chrono.Elapsed.TotalSeconds.ToString("F1")+" s");
            Console.WriteLine(info());
            Check(!Directory.Exists(dir),"Installation sur GPU non concerné");
            Check(complete() && File.Exists(mod) && File.Exists(Path.Combine(visit,"salon.cjs")),"Installation auto "+info());
            var kitMods=a.GetType("Hnh.KitMods",true);
            string trainer=Path.Combine(root,"Mods","menu","shvi","plugins","trainer.asi");
            Check((bool)kitMods.GetProperty("Pret",S).GetValue(null)&&File.Exists(trainer),"Installation du kit de mods");
            var avantMods=File.ReadAllBytes(trainer);
            var enLigne=a.GetType("Hnh.OnlineFichiers",true);
            var outil=(string)enLigne.GetProperty("Programme",S).GetValue(null);
            var module=(string)enLigne.GetProperty("Bibliotheque",S).GetValue(null);
            Check(outil.StartsWith(root+"\\")&&module.StartsWith(root+"\\")&&File.Exists(outil)&&File.Exists(module),"Installation HNH Online");
            var avantOutil=File.ReadAllBytes(outil);
            var avantModule=File.ReadAllBytes(module);
            var xs=a.GetType("Hnh.OnlineXS",true);
            Func<string,string> lireXS=nom=>(string)xs.GetProperty(nom,S).GetValue(null);
            var xsModules=a.GetType("Hnh.RuntimesXS",true);
            Func<string,bool> valide=type=>(bool)xsModules.GetMethod("OptionPrete",S).Invoke(null,new object[]{lireXS("Bin"),type});
            Check(valide("fsr"),"FSR vérifié dès la mise à jour sans DLSS-G");
            string fsrDll=Path.Combine(lireXS("Bin"),"fsr","amd_fidelityfx_framegeneration_dx12.dll");
            File.WriteAllText(fsrDll,"corrompu");
            Check(!valide("fsr"),"Fausse DLL FSR acceptée");
            var exeXS=lireXS("Exe");
            var shaderXS=lireXS("Rendu");
            var fichiersR8=Directory.GetFiles(shaderXS,"*",SearchOption.AllDirectories);
            Check(exeXS.StartsWith(root+"\\")&&File.Exists(exeXS)&&fichiersR8.Length==211,"Moteur R8 et rendu complet");
            var avantR8=File.ReadAllBytes(exeXS);
            var avantRendu=File.ReadAllBytes(fichiersR8[0]);
            var support=(string)g.GetProperty("SupportDuo",S).GetValue(null);
            Check(Directory.GetFiles(support).Length==3,"Bibliothèques du relais");
            var runtime=(string)node.GetProperty("Chemin",S).GetValue(null);
            Check(runtime.StartsWith(root+"\\",StringComparison.Ordinal) && (bool)node.GetMethod("Valide",S).Invoke(null,new object[]{runtime}),"Node local");
            Console.WriteLine("Profil vierge, salon PC43 R3, Histoire, Node portable et coop vérifiés.");
            File.AppendAllText(ini,"\r\n;profil-test\r\n");
            var texte=File.ReadAllText(ini);
            Set(g,"MaxCard",new Lazy<int>(()=>4));
            Check(!ready() && !modes().Contains("dlss-3x"),"Kit initial");
            auto();
            Check(ready() && Directory.GetFileSystemEntries(dir).Length==6,"Installation automatique");
            Check(valide("fsr")&&valide("dlss"),"Réparation FSR et reconstruction dès la mise à jour avec DLSS-G");
            Check(modes().Contains("dlss-3x") && modes().Contains("dlss-4x"),"Modes RTX 50");
            var progress=view.GetField("suiviMaj",I).GetValue(grid);
            Check((long)progress.GetType().GetField("Received",I).GetValue(progress)>=6491583,"Progression");
            string dll=Path.Combine(dir,"sl.common.dll");
            DateTime stamp=File.GetLastWriteTimeUtc(dll);
            // Simuler le PC de destination, sans aucune installation préalable de HNH.
            var local=Directory.CreateDirectory(Path.Combine(root,"XboxGames","Jeu")).FullName;
            string jeu=Path.Combine(local,"game_scarlett_master.exe");
            using(var writer=new BinaryWriter(File.Create(jeu))){
                writer.Write((ushort)0x5A4D);writer.Seek(60,SeekOrigin.Begin);
                writer.Write(64);writer.Write(0x4550);writer.Write((ushort)0x8664);
                writer.Write((ushort)0);writer.Write(1794606036U);
            }
            view.GetMethod("Aller",I).Invoke(grid,new object[]{0});
            var direct=Buttons(grid).Single(b=>System.Windows.Automation.AutomationProperties.GetAutomationId(b)=="maj-directe");
            Check(direct.Visibility==Visibility.Visible && direct.IsEnabled && Convert.ToString(direct.Content)=="Mettre à jour","Mise à jour dès l’accueil");
            Check(System.Windows.Shell.WindowChrome.GetIsHitTestVisibleInChrome(direct),"Clic dans la barre du haut");
            Action demarrer=()=>{
                state.GetType().GetField("Charge",I).SetValue(state,false);
                var depart=(Task)view.GetMethod("DemarrageAutomatique",I).Invoke(grid,new object[]{true});
                Pump(()=>depart.IsCompleted);depart.GetAwaiter().GetResult();
                Console.WriteLine(info());
            };
            demarrer();
            foreach(string home in new[]{root,Path.Combine(root,"Series-S")}){
                var profil=Path.Combine(home,"outil","hnh-vodka");
                Check(File.ReadAllText(Path.Combine(profil,"game-dir.txt")).Trim()==local,"Association automatique après mise à jour");
                Check(File.Exists(Path.Combine(profil,"VODKA","D3D12","D3D12Core.dll")),"Bibliothèque Direct3D");
            }
            Check(File.Exists(Path.Combine(root,"PC43-R3","Duo-43","Moteur-HNH","vodka.exe")),"Préparation du moteur R3");
            string solo=Path.Combine(root,"PC43-R4","Solo-X");
            Check(File.Exists(Path.Combine(solo,"VODKA","vodka.exe")),"Préparation automatique du solo R4");
            Check((bool)state.GetType().GetField("Charge",I).GetValue(state),"Diagnostic terminé");
            Check((bool)state.GetType().GetField("InstallationPresente",I).GetValue(state),"Profil actif");
            Check(Convert.ToInt32(view.GetField("Page",I).GetValue(grid))==0,"Accueil prêt à jouer");
            Check(File.ReadAllText(ini)==texte,"Réglage coop au démarrage");
            Console.WriteLine("Démarrage sans HNH, deux profils et moteurs Solo et Duo prêts sans clic.");
            var sauvegarde=Path.Combine(Directory.CreateDirectory(Path.Combine(solo,"data","7952987A","saves")).FullName,"temoin");
            File.WriteAllText(sauvegarde,"partie");
            string touches=Path.Combine(solo,"VODKA","bindings.ini");
            File.AppendAllText(touches,"\r\n;clavier-test\r\n");
            var clavier=File.ReadAllBytes(touches);
            var temoins=new[]{
                Directory.GetFiles(Path.Combine(solo,"VODKA","shader-replace")).First(),
                Path.Combine(root,"outil","hnh-vodka","VODKA","D3D12","D3D12Core.dll"),
                Path.Combine(root,"PC43-R3","Duo-43","Moteur-HNH","vodka.exe"),
                Path.Combine(visit,"salon.cjs")
            };
            var empreintes=temoins.Select(File.ReadAllBytes).ToArray();
            foreach(var temoin in temoins)File.Delete(temoin);
            var avantCoop=File.ReadAllBytes(mod);
            File.WriteAllText(trainer,"incomplet");
            File.WriteAllText(outil,"incorrect");
            File.WriteAllText(exeXS,"incomplet");
            File.Delete(fichiersR8[0]);
            File.Delete(module);
            File.WriteAllText(mod,"corrompu");
            Set(g,"MaxCard",new Lazy<int>(()=>2));
            demarrer();
            for(int i=0;i<temoins.Length;i++)
                Check(File.Exists(temoins[i])&&File.ReadAllBytes(temoins[i]).SequenceEqual(empreintes[i]),"Restauration de "+temoins[i]);
            Check(File.ReadAllText(sauvegarde)=="partie" && File.ReadAllBytes(touches).SequenceEqual(clavier),"Préservation du profil");
            Check(avantCoop.SequenceEqual(File.ReadAllBytes(mod)),"Réparation de la coop");
            Console.WriteLine("Réparation automatique au redémarrage, sauvegarde et commandes préservées.");
            File.Delete(mod);
            var mesure=Activator.CreateInstance(a.GetType("Hnh.Suivi",true));
            a.GetType("Hnh.CoopGpt",true).GetMethod("Completer",S).Invoke(null,new object[]{mesure,CancellationToken.None});
            var flux=mesure.GetType().GetField("Reseau",I).GetValue(mesure);
            long octets=(long)flux.GetType().GetField("Recus",I).GetValue(flux);
            Check(octets>0 && octets<16*1024*1024 && avantCoop.SequenceEqual(File.ReadAllBytes(mod)),"Réparation ciblée du mod sans télécharger LarpCity");
            Console.WriteLine("Réparation de la coop seule en "+octets+" octets.");
            view.GetMethod("Aller",I).Invoke(grid,new object[]{1});
            Check(avantOutil.SequenceEqual(File.ReadAllBytes(outil))&&avantModule.SequenceEqual(File.ReadAllBytes(module)),"Réparation HNH Online");
            Console.WriteLine("HNH Online installé et réparé sans lancement du jeu.");
            Check(avantR8.SequenceEqual(File.ReadAllBytes(exeXS))&&avantRendu.SequenceEqual(File.ReadAllBytes(fichiersR8[0])),"Réparation R8");
            Check(lireXS("Local").StartsWith(root+"\\"),"Isolation du profil R8");
            var kitOnline=a.GetType("Hnh.KitMods",true);
            var menuVersionne=(string)kitOnline.GetProperty("KitOnline",S).GetValue(null);
            var trainerOnline=Path.Combine(menuVersionne,"menu","shvi","plugins","trainer.asi");
            Check(menuVersionne.StartsWith(root+"\\")&&File.Exists(trainerOnline),"Menu Online installé au démarrage");
            var avantMenu=File.ReadAllBytes(trainerOnline);
            File.Delete(trainerOnline);
            Check(!(bool)kitOnline.GetProperty("PretOnline",S).GetValue(null),"Détection du menu manquant");
            kitOnline.GetMethod("InstallerOnline",S).Invoke(null,null);
            Check(avantMenu.SequenceEqual(File.ReadAllBytes(trainerOnline)),"Réparation du menu Online");
            var precedent=Directory.CreateDirectory(Path.Combine(root,"Mods","data-en-ligne","7952987A","saves")).FullName;
            File.WriteAllText(Path.Combine(precedent,"temoin"),"en ligne X");
            var soloS=Directory.CreateDirectory(Path.Combine(root,"Series-S","outil","hnh-vodka","data","7952987A","saves")).FullName;
            File.WriteAllText(Path.Combine(soloS,"temoin"),"solo S");
            var profilSolo=(string)g.GetField("ProfileRoot",S).GetValue(null);
            var outilsXS=a.GetType("Hnh.RuntimesXS",true);
            outilsXS.GetMethod("Preparer",S).Invoke(null,new object[]{lireXS("Bin"),new Action<string>(s=>{}),false});
            foreach(var serie in new[]{"X","S","X"}){
                xs.GetMethod("Changer",S).Invoke(null,new object[]{serie});
                Check(lireXS("Serie")==serie&&lireXS("Jeu")==local,"Association Online "+serie);
                Check(lireXS("Foyer").EndsWith("Series-"+serie),"Dossier séparé "+serie);
                Check(xs.GetMethod("Manque",S).Invoke(null,null)==null,"Préparation Online "+serie);
                xs.GetMethod("ControlerPaquet",S).Invoke(null,new object[]{true});
                xs.GetMethod("PreparerProfil",S).Invoke(null,new object[]{true});
                var fichier=Path.Combine(lireXS("Donnees"),"7952987A","saves","temoin");
                Check(File.ReadAllText(fichier)==(serie=="S"?"solo S":"en ligne X"),"Copie de progression "+serie);
                File.WriteAllText(fichier,"progression");
                xs.GetMethod("PreparerProfil",S).Invoke(null,new object[]{false});
                Check(File.ReadAllText(fichier)=="progression","Relance sans écrasement "+serie);
                File.WriteAllText(fichier,serie=="S"?"solo S":"en ligne X");
                var psi=(System.Diagnostics.ProcessStartInfo)xs.GetMethod("Plan",S).Invoke(null,new object[]{Path.Combine(root,"test.json"),local});
                Check(psi.EnvironmentVariables["HNH_GPT_SERIE"]==serie&&psi.EnvironmentVariables["LARP_DATA_DIR"]==lireXS("Donnees"),"Plan R8 "+serie);
                Check(psi.EnvironmentVariables["LARP_SHADER_REPLACE"]==shaderXS,"Rendu R8 "+serie);
                var passation=xs.GetProperty("Passation",S);
                Check((bool)passation.GetValue(null)&&psi.EnvironmentVariables["HNH_PASSATION"]=="1","Transmission du salon "+serie);
                // En 1.16, les flèches des joueurs sur la carte du jeu, même en mode stable.
                Check(psi.EnvironmentVariables["HNH_ONLINE_STABILITE"]=="1"&&psi.EnvironmentVariables["HNH_JOUEURS_CARTE"]=="2","Joueurs sur la carte du jeu "+serie);
                Check(psi.EnvironmentVariables["HNH_MONDE_PARTAGE"]=="2"&&psi.EnvironmentVariables["HNH_COMBAT_VISIBLE"]=="2"&&psi.EnvironmentVariables["HNH_JALON"]==null,"Prudence au maximum, aucun témoin hors partie "+serie);
                passation.SetValue(null,false);
                var refus=(System.Diagnostics.ProcessStartInfo)xs.GetMethod("Plan",S).Invoke(null,new object[]{Path.Combine(root,"test.json"),local});
                Check(!(bool)passation.GetValue(null)&&refus.EnvironmentVariables["HNH_PASSATION"]=="0","Refus de reprendre le salon "+serie);
                passation.SetValue(null,true);
                var tenues=xs.GetProperty("TenuesDistantes",S);
                Check((bool)tenues.GetValue(null)&&psi.EnvironmentVariables["HNH_STYLE_REPLIQUES"]=="1","Tenues visibles "+serie);
                tenues.SetValue(null,false);
                var simple=(System.Diagnostics.ProcessStartInfo)xs.GetMethod("Plan",S).Invoke(null,new object[]{Path.Combine(root,"test.json"),local});
                Check(!(bool)tenues.GetValue(null)&&simple.EnvironmentVariables["HNH_STYLE_REPLIQUES"]=="0"&&
                    simple.EnvironmentVariables["HNH_PASSATION"]=="1","Tenues désactivées sans modifier la relève "+serie);
                tenues.SetValue(null,true);
                var passants=xs.GetProperty("PassantsProches",S);
                Check(!(bool)passants.GetValue(null)&&psi.EnvironmentVariables["HNH_PASSANTS_PROCHES"]=="0","Comparaison facultative "+serie);
                passants.SetValue(null,true);
                var diagnostic=(System.Diagnostics.ProcessStartInfo)xs.GetMethod("Plan",S).Invoke(null,new object[]{Path.Combine(root,"test.json"),local});
                Check((bool)passants.GetValue(null)&&diagnostic.EnvironmentVariables["HNH_PASSANTS_PROCHES"]=="1"&&
                    diagnostic.EnvironmentVariables["HNH_STYLE_REPLIQUES"]=="1","Diagnostic indépendant des tenues "+serie);
                passants.SetValue(null,false);
                xs.GetMethod("Essais",S).Invoke(null,new object[]{psi});
            }
            foreach(var serie in new[]{"S","X"}){
                xs.GetMethod("Changer",S).Invoke(null,new object[]{serie});
                string independant=lireXS("Donnees"),initial=lireXS("OrigineOnline");
                Check(independant==lireXS("NouvelleOnline")&&independant!=initial,"Nouvelle progression "+serie);
                var fichierInitial=Path.Combine(Directory.CreateDirectory(Path.Combine(initial,"7952987A","saves")).FullName,"temoin");
                File.WriteAllText(fichierInitial,"historique "+serie);
                Check(lireXS("Donnees")==initial,"Priorité à la sauvegarde existante "+serie);
                xs.GetMethod("SelectionnerProgression",S).Invoke(null,new object[]{true});
                Check(lireXS("Donnees")==independant&&File.ReadAllText(Path.Combine(independant,"7952987A","saves","temoin"))==(serie=="S"?"solo S":"en ligne X"),"Retour à la progression indépendante "+serie);
                xs.GetMethod("SelectionnerProgression",S).Invoke(null,new object[]{false});
                Check(lireXS("Donnees")==initial&&File.ReadAllText(fichierInitial)=="historique "+serie,"Retour au premier emplacement "+serie);
            }
            Check(profilSolo==(string)g.GetField("ProfileRoot",S).GetValue(null)&&File.ReadAllText(Path.Combine(precedent,"temoin"))=="en ligne X"&&File.ReadAllText(Path.Combine(soloS,"temoin"))=="solo S","Originaux inchangés");
            Console.WriteLine("R8 X et S, ancien profil Online, rendu, réparation et précontrôles sans jeu OK.");
            var reglageOnline=a.GetType("Hnh.Online",true).GetProperty("Allume",S);
            Check((bool)reglageOnline.GetValue(null),"HNH Online proposé par défaut");
            reglageOnline.SetValue(null,true);
            Action<int> go=page=>view.GetMethod("Aller",I).Invoke(grid,new object[]{page});
            Func<string,bool> active=n=>(bool)view.GetField(n,I).GetValue(grid);
            Func<string,Button> buttonXS=id=>Buttons(grid).Single(b=>System.Windows.Automation.AutomationProperties.GetAutomationId(b)==id);
            go(17);
            var debut=DateTime.UtcNow;
            Pump(()=>DateTime.UtcNow>debut.AddSeconds(90)||(!active("autoOccupe")&&((string)view.GetField("faitPour",I).GetValue(grid))=="X"));
            Console.WriteLine(view.GetField("bilanAuto",I).GetValue(grid));
            Check(active("pretAuto"),"Préparation auto WPF");
            Func<string,RadioButton> fgOnline=id=>Options(grid).SingleOrDefault(r=>System.Windows.Automation.AutomationProperties.GetAutomationId(r)=="online-fg-"+id);
            Check(fgOnline("auto2").IsEnabled&&fgOnline("fsr2").IsEnabled&&fgOnline("dlss2").IsEnabled&&fgOnline("dlss4")==null,"RTX 4060 WPF");
            fgOnline("auto2").IsChecked=true;
            Check((string)view.GetField("choixGenerationOnline",I).GetValue(grid)=="auto2","Sélection Auto ×2");
            fgOnline("profil").IsChecked=true;
            Check(buttonXS("rapide-creer").IsEnabled&&!buttonXS("rapide-rejoindre").IsEnabled,"Création rapide et attente du code");
            Check(buttonXS("online-options").IsEnabled&&!active("optionsRapides"),"Options accessibles sur demande");
            Check(buttonXS("perso-direct").IsEnabled&&buttonXS("amis-direct").IsEnabled,"Pseudo et répertoire des amis");
            Check(!active("accord115")&&!buttonXS("bilan-online").IsEnabled,"Invitations désactivées et aucun rapport sur profil vierge");
            Check(buttonXS("ami-launcher").IsEnabled && buttonXS("ami-lien").IsEnabled,"Partage du launcher");
            go(18);
            Check((string)view.GetField("chemin",I).GetValue(grid)=="relais" && !active("accord")&&!buttonXS("creer").IsEnabled,"Relais avec accord requis");
            go(19);
            Check(!active("accord"),"Aucun accord automatique");
            reglageOnline.SetValue(null,false);
            Check(!(bool)reglageOnline.GetValue(null),"Désactivation Online conservée");
            go(1);
            Console.WriteLine("Interface R8 PC, partage et consentement au relais OK.");
            Check(avantMods.SequenceEqual(File.ReadAllBytes(trainer)),"Réparation du kit de mods");
            Check(complete() && File.Exists(mod) && File.ReadAllText(ini)==texte,"Réparation de la coop sans perte de réglages");
            Check(modes().Contains("dlss-2x") && !modes().Contains("dlss-3x"),"Modes RTX 40");
            foreach(var speed in new[]{"3x","4x"}){
                string key="hnh-"+speed;
                Check(modes().Contains(key),"HNH RTX 40 "+speed);
                Func<string,bool,string> effective=(route,up)=>(string)video.GetMethod("Effective",S)
                    .Invoke(null,new object[]{route+"-"+key,modes(),up});
                Check(effective("dxgi",true)=="dxgi-"+key,"DirectX 12");
                Check(effective("vkplus",true)=="vkplus-off-off" && effective("dxgi",false)=="dxgi-off-off","Sortie non compatible");
            }
            Check(stamp==File.GetLastWriteTimeUtc(dll),"Réinstallation inutile");
            var content=File.ReadAllBytes(dll);
            content[0]^=1;File.WriteAllBytes(dll,content);
            Check(!(bool)kit.GetMethod("CheckForLaunch",S).Invoke(null,null),"Altération acceptée");
            File.Delete(Path.Combine(dir,"sl.pcl.dll"));
            manual();
            Check(ready() && File.ReadAllBytes(dll)[0]!=content[0],"Réparation");
            string extra=Path.Combine(dir,"temoin.txt");
            File.WriteAllText(extra,"conserver");
            manual();
            Check(ready() && !File.Exists(extra) && Directory.GetFileSystemEntries(dir).Length==6,"Réparation du dossier NVIDIA");
            var avant=Directory.GetDirectories(Path.GetDirectoryName(dir),Path.GetFileName(dir)+".avant-*");
            Check(avant.Any(d=>File.Exists(Path.Combine(d,"temoin.txt"))&&File.ReadAllText(Path.Combine(d,"temoin.txt"))=="conserver"),"Fichier d’origine préservé");
            var blocage=Directory.CreateDirectory(Path.Combine(dir,"sous-dossier")).FullName;
            Check(!ready(),"Sous-dossier inattendu accepté");
            try{kit.GetMethod("Install",S).Invoke(null,new object[]{progress});throw new Exception("Dossier ambigu remplacé");}
            catch(TargetInvocationException ex){Check(ex.InnerException is InvalidDataException,"Refus attendu");}
            Check(Directory.Exists(blocage),"Sous-dossier supprimé");
            Console.WriteLine("RTX 4060, portable hybride, Auto ×2, réparation FSR et conservation NVIDIA OK.");
            Console.WriteLine("OK démarrage, bouton WPF, progression, cartes, intégrité, réparation et conservation.");
            return 0;
        }catch(Exception e){Console.WriteLine(e.GetBaseException());return 1;}
    }
}
