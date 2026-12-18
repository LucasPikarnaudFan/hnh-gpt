// Harness .NET Framework. Les chemins fixes du programme sont remplacés dans le seul processus de test.
using System;
using System.IO;
using System.Reflection;
using System.Security.Cryptography;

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
            string lab=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,Guid.NewGuid().ToString("N"));
            string root=Path.Combine(lab,"profil"),installed=Path.Combine(root,"HNH GPT Launcher.exe");
            Environment.SetEnvironmentVariable("HNH_GPT_DONNEES",Path.Combine(lab,"preferences"));
            Isolate(g,"Root",root);Isolate(g,"ProfileS",Path.Combine(root,"Series-S"));Isolate(g,"ProfileRoot",root);
            Isolate(u,"Root",root);Isolate(u,"Installed",installed);Isolate(u,"Area",Path.Combine(root,".hnh-gpt-update"));
            var engine=(string)Call(g,"get_LabExe");
            Check(engine.StartsWith(root+"\\",StringComparison.Ordinal),"Moteur non isolé");
            bool net=Array.IndexOf(args,"--public")>=0;
            Check(net || File.Exists(file+".sig"),"Signature hors ligne manquante");
            Call(u,"InstallBundle");
            Check(version.Equals(Call(u,"Verified",installed,installed+".sig")),"Version ou signature incorrecte");
            Console.WriteLine("Installation signée "+version+" OK");
            Call(g,"Init");
            string expected=(string)g.GetField("LabHash",Flags).GetRawConstantValue();
            Check(Hash(engine)==expected,"Moteur absent");
            File.AppendAllText(engine,"test");
            Call(g,"Init");
            Check(Hash(engine)==expected,"Moteur non réparé");
            Console.WriteLine("Extraction et réparation du moteur OK. SHA-256 "+expected);
            if(args.Length>1 && args[1]!="--public"){
                string src=Path.GetFullPath(args[1]),game=Path.Combine(lab,"temoin");
                Directory.CreateDirectory(game);File.WriteAllBytes(Path.Combine(game,"game_scarlett_master.exe"),new byte[0]);
                Call(g,"CreateProfile",src,root,game);
                Call(g,"SelectProfile",root);
                Call(g,"Init");
                int rc=(int)Call(g,"Check");
                Check(rc==0,"Contrôle du profil "+rc);
                Check((bool)Call(g,"get_LabPresent"),"Moteur non détecté");
                Console.WriteLine("Profil, Direct3D et commande de lancement OK. Aucune partie lancée.");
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
