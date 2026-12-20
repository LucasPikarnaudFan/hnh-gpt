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
                var online=a.GetType("Hnh.DuoFiles",true);
                var versions=a.GetType("Hnh.VersionDuo",true);
                foreach(var field in new[]{"Actuelle","Precedente","Compatible"}){
                    var pack=versions.GetField(field,Flags).GetValue(null);
                    string rev=(string)versions.GetField("Revision",BindingFlags.NonPublic|BindingFlags.Instance).GetValue(pack);
                    string salon=Path.Combine(root,"Duo-"+rev,"online","Duo-C22-05");
                    if(field!="Actuelle")Call(a.GetType("Hnh.PaquetDuo",true),"Preparer",pack);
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
                File.AppendAllText(engine,"test");
                Call(g,"Init");
                Check(Hash(engine)==expected,"Moteur non réparé");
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
