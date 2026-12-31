// Harness .NET Framework. Les chemins fixes du programme sont remplacés dans le seul processus de test.
using System;
using System.IO;
using System.Reflection;
using System.Security.Cryptography;
using System.Diagnostics;

class TestPaquet {
    const BindingFlags Flags = BindingFlags.Static|BindingFlags.NonPublic|BindingFlags.Public;
    static object Call(Type t,string name,params object[] args) {
        return t.GetMethod(name,Flags).Invoke(null,args);
    }
    static void Isolate(Type t,string name,string path) {
        var f=t.GetField(name,Flags);f.SetValue(null,path);
        if((string)f.GetValue(null)!=path) throw new Exception("Échec d’isolation "+name);
    }
    static string Hash(string path) {
        using(var sha=SHA256.Create())using(var f=File.OpenRead(path))return BitConverter.ToString(sha.ComputeHash(f)).Replace("-","");
    }
    static void Check(bool ok,string s) {if(!ok)throw new Exception(s);}
    // Test de sélection sans carte, moteur démarré ni modification d'un profil existant.
    static void CheckHnhModes(Assembly a,Type g,string lab) {
        var gpu=g.GetField("MaxCard",Flags);
        var previous=gpu.GetValue(null);
        string mock=(string)g.GetField("Root",Flags).GetValue(null);
        Isolate(g,"ProfileRoot",mock);
        try {
            var video=a.GetType("Hnh.DuoVideo42",true);
            var c21=a.GetType("Hnh.C21",true);
            var type=a.GetType("Hnh.PaquetVodka",true);
            var pack=Activator.CreateInstance(type);
            type.GetField("Cle").SetValue(pack,"test19431");
            string dir=(string)Call(a.GetType("Hnh.CommunR3",true),"get_Workspace");
            Check(dir.StartsWith(mock+"\\",StringComparison.Ordinal),"Profil de test");
            type.GetField("Dossier").SetValue(pack,dir);
            var path=(string)type.GetProperty("Reglages").GetValue(pack);
            Directory.CreateDirectory(Path.GetDirectoryName(path));
            File.WriteAllText(Path.Combine(dir,"serie.txt"),"X");
            gpu.SetValue(null,new Lazy<int>(()=>2));
            var modes=(string[])Call(video,"Available","X",Path.Combine(mock,"PC43-R3","Duo-43","profils"));
            var oldModes=(string[])Call(video,"Available","X",Path.Combine(mock,"Duo-43","profils"));
            Check(Array.IndexOf(oldModes,"hnh-3x")<0 && Array.IndexOf(oldModes,"hnh-4x")<0,"Profil PC43 classique");
            var legacyModes=(string[])Call(video,"Available","X",Path.Combine(mock,"Duo-42","profils"));
            Check(Array.IndexOf(legacyModes,"hnh-3x")<0 && Array.IndexOf(legacyModes,"hnh-4x")<0,"Profil 1.9.42 préservé");
            Check((int)Call(c21,"Capacity",pack,"hnh")==4 && (int)Call(c21,"Capacity",pack,"dlss")<=2,"Plafonds");
            foreach(var speed in new[]{"3x","4x"}){
                string key="hnh-"+speed;
                File.WriteAllText(path,"[picture]\nframe_generator=hnh\nframe_generation="+speed+"\nupscaler=dlss\nframe_warp=off\n");
                if(!(bool)Call(a.GetType("Hnh.GptUpdate",true),"Playing")){
                    Call(c21,"Save",pack,"frame_generation","off",false);
                    Call(c21,"Save",pack,"frame_generator","hnh",false);
                    Call(c21,"Save",pack,"frame_generation",speed,false);
                    Check(File.ReadAllText(path).Replace(" ","").Contains("frame_generation="+speed),"Sauvegarde du réglage R3");
                }
                Call(c21,"Launchable",pack,0);
                bool refused=false;
                try{Call(c21,"Launchable",pack,1);}catch(TargetInvocationException ex) when(ex.InnerException is IOException){refused=true;}
                Check(refused,"Solo Vulkan");
                Check((string)Call(video,"Effective","dxgi-"+key,modes,true)=="dxgi-"+key,"Duo DXGI");
                Check((string)Call(video,"Effective","vkplus-"+key,modes,true)=="vkplus-off-off","Duo Vulkan");
                Check((string)Call(video,"Effective","dxgi-"+key,modes,false)=="dxgi-off-off","Duo reconstruction");
            }
            gpu.SetValue(null,new Lazy<int>(()=>0));
            Check((int)Call(c21,"Capacity",pack,"hnh")==0,"Carte non ciblée");
            Console.WriteLine("Solo et Duo, RTX 40 simulée, profils HNH FG ×3 et ×4 en DirectX 12 OK.");
        } finally {
            gpu.SetValue(null,previous);
            Isolate(g,"ProfileRoot",(string)g.GetField("Root",Flags).GetValue(null));
        }
    }
    static void CheckRadar(Assembly a){
        var window=a.GetType("Hnh.DuoWindow",true);
        const string key="HNH_GPT_1942_MAP";
        string before=Environment.GetEnvironmentVariable(key);
        foreach(string value in new string[]{null,"0","1","invalid"})
        foreach(bool game in new[]{false,true}){
            var relay=new ProcessStartInfo { UseShellExecute=false };
            if(value==null)relay.EnvironmentVariables.Remove(key);
            else relay.EnvironmentVariables[key]=value;
            relay.EnvironmentVariables["HNH_DUO_ALIAS"]="TEST";
            Call(window,"RadarDuo118",relay,game);
            Check(relay.EnvironmentVariables[key]==(game?"0":value),"Repère natif Duo");
            Check(relay.EnvironmentVariables["HNH_DUO_ALIAS"]=="TEST","Pseudo du partenaire");
            Check(Environment.GetEnvironmentVariable(key)==before,"Environnement global");
        }
        Console.WriteLine("Duo avec et sans jeu, réglage du repère isolé, 8 cas OK.");
    }
    [STAThread] static int Main(string[] args) {
        try {
            string file=Path.GetFullPath(args[0]);
            var a=Assembly.LoadFile(file);
            var g=a.GetType("Hnh.Gpt",true);
            var u=a.GetType("Hnh.GptUpdate",true);
            var version=a.GetName().Version;
            string lab=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"lab");
            Check(!Directory.Exists(lab),"Dossier de test occupé");
            string root=Path.Combine(lab,"profil"),installed=Path.Combine(root,"HNH GPT Launcher.exe");
            Environment.SetEnvironmentVariable("HNH_GPT_DONNEES",Path.Combine(lab,"preferences"));
            Isolate(g,"Root",root);Isolate(g,"ProfileS",Path.Combine(root,"Series-S"));Isolate(g,"ProfileRoot",root);
            Isolate(u,"Root",root);Isolate(u,"Installed",installed);Isolate(u,"Area",Path.Combine(root,".hnh-gpt-update"));
            CheckHnhModes(a,g,lab);
            // Le profil factice RTX 40 ne doit pas masquer la création réelle sur Series X.
            var mockR3=(string)Call(a.GetType("Hnh.CommunR3",true),"get_Workspace");
            Check(mockR3==Path.Combine(root,"PC43-R3","Solo-X"),"Profil de simulation R3");
            Directory.Move(mockR3,Path.Combine(lab,"simulation-rtx40"));
            CheckRadar(a);
            Call(g,"CheckR2");
            var engine=(string)Call(g,"get_LabExe");
            Check(engine.StartsWith(root+"\\",StringComparison.Ordinal),"Moteur non isolé");
            bool net=Array.IndexOf(args,"--public")>=0;
            Check(net || File.Exists(file+".sig"),"Signature hors ligne manquante");
            if((bool)Call(u,"Playing")){
                // Le programme signé doit refuser toute installation pendant une partie.
                Check(args.Length==1 || args[1]=="--public","Ferme le jeu pour tester une base HNH.");
                bool blocked=false;
                try {Call(u,"InstallBundle");}
                catch(TargetInvocationException ex) when (ex.InnerException is IOException && ex.InnerException.Message=="Ferme la partie avant l’installation.") {blocked=true;}
                Check(blocked && !File.Exists(installed),"Protection de la partie indisponible");
                if(!net)Check(version.Equals(Call(u,"Verified",file,file+".sig")),"Signature locale incorrecte");
                Call(g,"CheckEmbedded");
                Console.WriteLine("Jeu actif. Blocage de l’installation et contrôle du moteur intégré OK.");
            } else {
                Call(u,"InstallBundle");
                Check(version.Equals(Call(u,"Verified",installed,installed+".sig")),"Version ou signature incorrecte");
                Console.WriteLine("Installation signée "+version+" OK");
                Call(g,"Init");
                string expected=(string)g.GetField("LabHash",Flags).GetRawConstantValue();
                Check(Hash(engine)==expected,"Moteur absent");
                var installedR4=(string)Call(g,"get_R4Exe");
                var r4Hash=(string)a.GetType("Hnh.CommunR4",true).GetProperty("Sha",Flags).GetValue(null,null);
                Check(installedR4.StartsWith(root+"\\",StringComparison.Ordinal) && Hash(installedR4)==r4Hash,"Installation automatique R4");
                var programs=(string[])a.GetType("Hnh.PaquetPublic",true).GetField("ProgrammesR4",Flags).GetValue(null);
                Check(programs.Length==20,"Inventaire R4");
                string graphics=Path.Combine(Path.GetDirectoryName(installedR4),"shader-replace");
                foreach(var line in programs)Check(Hash(Path.Combine(graphics,line.Substring(66)))==line.Substring(0,64),"Programme R4");
                File.WriteAllText(Path.Combine(graphics,programs[0].Substring(66)),"test");
                Call(g,"InstallR4");
                Check(Hash(Path.Combine(graphics,programs[0].Substring(66)))==programs[0].Substring(0,64),"Réparation R4");
                Console.WriteLine("PC43 R4 installé, 20 fichiers graphiques vérifiés et réparation OK");
                var installedR3=(string)Call(g,"get_R3Exe");
                var r3Hash=(string)a.GetType("Hnh.CommunR3",true).GetField("Sha",Flags).GetRawConstantValue();
                Check(installedR3.StartsWith(root+"\\",StringComparison.Ordinal) && Hash(installedR3)==r3Hash,"Installation automatique R3");
                var testBin=Directory.CreateDirectory(Path.Combine(lab,"extraction")).FullName;
                Call(a.GetType("Hnh.CommunR3",true),"Extraire",testBin);
                Check(Hash(Path.Combine(testBin,"vodka.exe"))==r3Hash,"Profil R3");
                Console.WriteLine("Installation automatique du moteur PC43 R3 avec HNH FG OK.");
                var online=a.GetType("Hnh.DuoFiles",true);
                var versions=a.GetType("Hnh.VersionDuo",true);
                foreach(var field in new[]{"Actuelle","R3","Commune","Precedente","Compatible"}){
                    var pack=versions.GetField(field,Flags).GetValue(null);
                    string rev=(string)versions.GetField("Revision",BindingFlags.NonPublic|BindingFlags.Instance).GetValue(pack);
                    string salon=Path.Combine((string)versions.GetProperty("Base",BindingFlags.NonPublic|BindingFlags.Instance).GetValue(pack),"online","Duo-C22-05");
                    if(field!="Actuelle" && field!="R3")Call(a.GetType("Hnh.PaquetDuo",true),"Preparer",pack);
                    Check((int)Call(online,"Verify",salon,true,pack)==21,"Inventaire Duo");
                    string plugin=Path.Combine(salon,"acteurs","C22Duo.compat.dll");
                    var intact=File.ReadAllBytes(plugin);
                    File.AppendAllText(plugin,"test");
                    bool rejected=false;
                    try {Call(online,"Verify",salon,true,pack);}
                    catch(TargetInvocationException ex) when (ex.InnerException is InvalidDataException){rejected=true;}
                    Check(rejected,"Module Duo modifié accepté");
                    File.WriteAllBytes(plugin,intact);
                    Call(a.GetType("Hnh.MoteurDuo",true),"VerifierRessource",pack);
                    Console.WriteLine("Duo C22-"+rev+", moteur vérifié, 21 modules extraits et altération refusée.");
                }
                File.AppendAllText(installedR3,"test");
                File.AppendAllText(engine,"test");
                Call(g,"Init");
                Check(Hash(engine)==expected && Hash(installedR3)==r3Hash,"Moteur non réparé");
                Console.WriteLine("Extraction et réparation du moteur OK. SHA-256 "+expected);
                if(args.Length>1 && args[1]!="--public"){
                    string src=Path.GetFullPath(args[1]),game=Path.Combine(lab,"temoin");
                    var dual=a.GetType("Hnh.C1927",true);
                    var sends=a.GetType("Hnh.C1931C",true);
                    var prepare=a.GetType("Hnh.ProfilRC3",true);
                    var model=a.GetType("Hnh.MoteurTest",true);
                    var profile=model.GetField("V1931C",Flags).GetValue(null);
                    var previous=model.GetField("V1926",Flags).GetValue(null);
                    const BindingFlags Instance=BindingFlags.Instance|BindingFlags.NonPublic|BindingFlags.Public;
                    var inspect=model.GetMethod("Inspect",Instance);
                    var command=model.GetMethod("Command",Instance);
                    var session=model.GetMethod("SessionArguments",Instance);
                    var parse=model.GetMethod("Parse",Instance);
                    string lastFolder=null;
                    foreach(string serie in new[]{"S","X"}){
                        bool small=serie=="S";
                        string dest=small?Path.Combine(root,"Series-S"):root;
                        string local=game+serie;
                        Directory.CreateDirectory(local);
                        File.WriteAllBytes(Path.Combine(local,"game_scarlett_master.exe"),new byte[0]);
                        Call(g,"CreateProfile",src,dest,local);
                        Call(g,"SelectProfile",dest);
                        Call(g,"Init");
                        int rc=(int)Call(g,"Check");
                        Check(rc==0,"Contrôle du profil "+serie+" code "+rc);
                        Check((bool)Call(g,"get_LabPresent"),"Moteur non détecté");
                        Check(!(bool)Call(dual,"Enter",small?"X":"S"),"Console inversée acceptée");
                        Check((bool)Call(dual,"Enter",serie),"Entrée dans le profil");
                        Check((int)Call(dual,"Initial",profile)==(small?6:1),"Mode initial");
                        Check((bool)model.GetProperty("AllowedPlatform",Instance).GetValue(previous)==!small,"Historique Series X");
                        var folder=(string)Call(sends,"get_Workspace");
                        Check(folder.StartsWith(dest+"\\",StringComparison.Ordinal) && folder!=lastFolder,"Profil non isolé");
                        var ordinary=(string)Call(g,"Data",dest);
                        string witness=Path.Combine(ordinary,"saves","test.txt");
                        Directory.CreateDirectory(Path.GetDirectoryName(witness));
                        File.WriteAllText(witness,"original");
                        Check((bool)Call(prepare,"get_Offered"),"Préparation indisponible");
                        Call(prepare,"Prepare",serie);
                        Check(!(bool)Call(prepare,"get_Offered") && (bool)Call(sends,"get_Ready"),"Profil non préparé");
                        string data=Path.Combine(folder,"data",Path.GetFileName(ordinary));
                        Check(!File.Exists(Path.Combine(data,"saves","test.txt")),"Sauvegarde importée");
                        Check(File.ReadAllText(Path.Combine(folder,"envoi-193103.txt"))=="pc-flow" && (int)Call(sends,"get_Mode")==2,"Fluidité attendue");
                        foreach(string policy in new[]{"pc-flow","auto","cpu","off"}) {
                            Call(sends,"Save",policy);
                            for(int i=0;i<8;i++){
                                var pack=inspect.Invoke(profile,new object[]{i});
                                Call(a.GetType("Hnh.C21",true),"Launchable",pack,i);
                                var spec=(ProcessStartInfo)command.Invoke(profile,new object[]{pack,i,null});
                                var env=spec.EnvironmentVariables;
                                Check(env["LARP_HNH_C26_SUBMIT"]==(policy=="pc-flow"?"cpu":policy),"Mode d’envoi");
                                if(policy=="pc-flow")Check(env["LARP_HNH_C29_FLOW"]=="1" && env["LARP_HNH_C33_PREP"]=="1","Réglages Fluidité");
                                Check(env["HNH_GPT_1925_MEMORY"]=="both","Mode mémoire");
                                Check(env["HNH_GPT_1918_VULKAN"]==(i%2==1?"1":"0"),"Présentation");
                                Check(env["HNH_GPT_SERIE"]==serie && spec.Arguments.Contains("--console series-"+serie.ToLowerInvariant()+" -- "),"Console");
                                Check(env["LARP_DATA_DIR"]==Path.Combine(folder,"data") && env["LARP_CACHE_DIR"]==Path.Combine(folder,"cache"),"Données");
                                Check(env["LARP_GAME_DIR"]==local,"Dossier de jeu");
                                Check(spec.FileName==Path.Combine(folder,"VODKA","vodka.exe"),"Exécutable du profil");
                                var cmd=((string)session.Invoke(profile,new object[]{i})).Split(' ');
                                Check((int)parse.Invoke(profile,new object[]{cmd})==i,"Session");
                                cmd[1]=small?"X":"S";
                                Check((int)parse.Invoke(profile,new object[]{cmd})<0,"Inversion de console");
                            }
                        }
                        Check(File.ReadAllText(witness)=="original","Profil ordinaire modifié");
                        string marker=Path.Combine(folder,"serie.txt");
                        File.WriteAllText(marker,small?"X":"S");
                        Check(!(bool)Call(sends,"get_Ready"),"Marqueur inversé accepté");
                        File.WriteAllText(marker,serie);
                        var common=a.GetType("Hnh.Commun42",true);
                        var commonRoot=(string)Call(common,"get_Workspace");
                        Check(commonRoot==Path.Combine(dest,"versions","1.9.42"),"Dossier solo 1.9.42");
                        Check((bool)Call(common,"get_Offered"),"Création du profil 1.9.42 indisponible");
                        Call(common,"Creer",serie);
                        Check((bool)Call(common,"get_Ready") && !(bool)Call(common,"get_Offered"),"Profil 1.9.42 incomplet");
                        string copied=Path.Combine(commonRoot,"data",Path.GetFileName(ordinary),"saves","test.txt");
                        Check(File.ReadAllText(copied)=="original","Reprise 1.9.42");
                        File.WriteAllText(copied,"copie");
                        Check(File.ReadAllText(witness)=="original","Sauvegardes liées");
                        var soloEngine=Path.Combine(commonRoot,"VODKA","vodka.exe");
                        Check(Hash(soloEngine)==(string)common.GetField("Sha",Flags).GetRawConstantValue(),"Moteur 1.9.42");
                        Call(common,"CheckSoloProfile");
                        var r3=a.GetType("Hnh.CommunR3",true);
                        Call(r3,"Creer",serie);
                        Call(r3,"CheckSoloProfile");
                        var r4=a.GetType("Hnh.CommunR4",true);
                        Check((bool)Call(r4,"get_Offered")==!small,"Sélection de la console R4");
                        if(!small){
                            Call(r4,"Creer",serie);
                            Check((bool)Call(r4,"get_Ready") && !(bool)Call(r4,"get_Offered"),"Création du profil R4");
                            string solo=(string)Call(r4,"get_Workspace");
                            Check(solo==Path.Combine(root,"PC43-R4","Solo-X"),"Dossier R4");
                            var save4=Path.Combine(solo,"data",Path.GetFileName(ordinary),"saves","test.txt");
                            Check(File.ReadAllText(save4)=="copie","Progression R4");
                            File.WriteAllText(save4,"nouvelle partie");
                            Check(File.ReadAllText(copied)=="copie" && File.ReadAllText(witness)=="original","Indépendance de la partie R4");
                            var v4=model.GetField("V1943R4",Flags).GetValue(null);
                            var profile4=inspect.Invoke(v4,new object[]{0});
                            foreach(var line in programs)Check(Hash(Path.Combine(solo,"VODKA","shader-replace",line.Substring(66)))==line.Substring(0,64),"Profil graphique R4");
                            Check(!(bool)Call(r4,"get_Essais"),"Mesures actives par défaut");
                            Call(r4,"ChoisirEssais",true);
                            Check((bool)Call(r4,"get_Essais"),"Activation des essais R4");
                            Call(r4,"ChoisirEssais",false);
                            Check((int)Call(r4,"Controler")==0,"Contrôle R4 DirectX 12");
                            var preset=a.GetType("Hnh.Styles",true);
                            string settings=Path.Combine(solo,"data",Path.GetFileName(ordinary),"settings.ini");
                            string initial=Hash(settings);
                            foreach(string style in new[]{"beaux","net","fps"}){
                                Call(preset,"Choisir",profile4,style);
                                Check((string)Call(preset,"Actuel",profile4)==style && Hash(settings)!=initial,"Style R4 "+style);
                                Call(preset,"Choisir",profile4,style);
                                Call(preset,"Choisir",profile4,"mien");
                                Check((string)Call(preset,"Actuel",profile4)=="mien" && Hash(settings)==initial,"Retour aux réglages initiaux");
                            }
                            Console.WriteLine("PC43 R4, profil indépendant, précontrôle DX12, mode essais et restauration exacte des réglages OK.");
                        }
                        var vR3=model.GetField("V1943R3",Flags).GetValue(null);
                        int dx=(int)Call(dual,"Initial",vR3);
                        var pR3=inspect.Invoke(vR3,new object[]{dx});
                        var c21=a.GetType("Hnh.C21",true);
                        var gpu=g.GetField("MaxCard",Flags);
                        var savedGpu=gpu.GetValue(null);
                        try {
                            gpu.SetValue(null,new Lazy<int>(()=>2));
                            Check((int)Call(c21,"Capacity",pR3,"hnh")==4,"HNH FG sur RTX 40");
                            Check((int)Call(c21,"Capacity",pR3,"dlss")<=2,"Plafond DLSS-G RTX 40");
                            Call(c21,"Save",pR3,"frame_generation","off",false);
                            Call(c21,"Save",pR3,"frame_generator","hnh",false);
                            foreach(string speed in new[]{"3x","4x"}){
                                Call(c21,"Save",pR3,"frame_generation",speed,false);
                                Call(c21,"Launchable",pR3,dx);
                                var path=(string)pR3.GetType().GetProperty("Reglages",Instance).GetValue(pR3);
                                string text=File.ReadAllText(path).Replace(" ","");
                                Check(text.Contains("frame_generator=hnh")&&text.Contains("frame_generation="+speed),"Configuration HNH "+speed);
                                bool refused=false;
                                try{Call(c21,"Launchable",pR3,dx+1);}
                                catch(TargetInvocationException ex) when(ex.InnerException is IOException){refused=true;}
                                Check(refused,"HNH FG accepté sur Vulkan");
                            }
                            Call(c21,"Save",pR3,"frame_generation","off",false);
                            Console.WriteLine("RTX 40 simulée, HNH ×3/×4 DX12 et refus Vulkan OK.");
                        } finally {gpu.SetValue(null,savedGpu);}
                        Console.WriteLine("Solo 1.9.42 "+serie+" vérifié, reprise isolée et précontrôle moteur OK.");
                        lastFolder=folder;
                        Console.WriteLine("Series "+serie+" isolée, Direct3D, 4 modes GPU et 8 profils de lancement OK. Aucune partie lancée.");
                    }
                }
            }
            if(net) {
                string tag=(string)Call(u,"LatestTag");
                Check(tag=="v"+version.ToString(3),"Version publique inattendue "+tag);
                var dir=Directory.CreateDirectory(Path.Combine(lab,"public")).FullName;
                Call(u,"Download",dir,tag,false);
                var remote=Path.Combine(dir,"HNH-GPT-Launcher.exe");
                Check(version.Equals(Call(u,"Verified",remote,remote+".sig")) && Hash(file)==Hash(remote),"Version publique différente");
                Console.WriteLine("GitHub sans authentification, version, signature et empreinte "+tag+" OK");
            }
            return 0;
        }catch(Exception e){Console.Error.WriteLine(e.GetBaseException());return 1;}
    }
}
