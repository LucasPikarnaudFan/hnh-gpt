// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Linq;
using System.Diagnostics;
using System.Windows;

namespace Hnh {
    static class CommunR3 {
        internal const string Sha=PaquetPublic.R3;
        internal const string ScanHash=PaquetPublic.Sonde;
        internal static string Outil {get{return Path.Combine(VersionDuo.R3.Base,"Outils","HNH-Config.exe");}}
        internal static string Repere {get{return Path.Combine(Gpt.ProfileRoot,"versions","volume-1943-X.txt");}}
        internal static string Racine {get{return Path.Combine(Gpt.Root,"PC43-R3");}}
        internal static string Workspace {get{return Path.Combine(Racine,"Solo-"+C1927.Platform);}}
        internal static string Options {get{return Path.Combine(Racine,"options.txt");}}
        internal static string Flags {get{
            if(!File.Exists(Options))return "11";
            Local(Options);
            Exiger(new FileInfo(Options).Length<=8,"Options R3 invalides.");
            string s=File.ReadAllText(Options).Trim();
            Exiger(s.Length==2 && s.All(c=>c=='0'||c=='1'),"Options R3 invalides.");
            return s;
        }}
        internal static void Modifier(int i){
            var bits=Flags.ToCharArray();bits[i]=bits[i]=='0'?'1':'0';
            if(File.Exists(Options))Local(Options);Gpt.Atomic(Options,Encoding.ASCII.GetBytes(bits));
        }
        internal static bool Retired {get{return File.Exists(Path.Combine(Workspace,"repli-c21.txt"));}}
        static void Exiger(bool ok,string s){if(!ok)throw new IOException(s);}
        static void Local(string file){for(string p=Path.GetFullPath(file);p!=null;p=Path.GetDirectoryName(p))Gpt.Plain(p);}
        internal static void Verifier43(string dir){
            if(Chemins.Memes(dir,Workspace))Verifier(dir);else Commun43.Verifier(dir);
        }
        internal static void Verifier(string dir){
            Exiger(!Retired && Chemins.Memes(dir,Workspace),"Emplacement du profil 1.9.43 R3 invalide.");
            var marker=Path.Combine(dir,"serie.txt");Local(marker);
            Exiger(File.ReadAllText(marker).Trim()==C1927.Platform,"Le profil de jeu appartient à une autre console.");
        }
        internal static bool Ready {get{
            try{if(!Gpt.Exists(Gpt.ProfileRoot)||!Directory.Exists(Workspace))return false;
                Verifier(Workspace);return true;}
            catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }}
        internal static bool Offered {get{return Gpt.Exists(Gpt.ProfileRoot) && Gpt.LabPresent &&
            !Directory.Exists(Workspace) && !File.Exists(Workspace);}}
        internal static void Scanner(){
            if(!LancementVodka.VodkaTourne())Gpt.InstallerSonde42(Outil);
        }
        // Local diagnostic, no title is opened. Both actions use the very same
        // engine resource, with separate runtime directories and profile roots.
        internal static int VerifierInstallation(){
            if(LancementVodka.VodkaTourne())return 60;
            CheckSoloProfile();
            var v=VersionDuo.R3;
            string online=PaquetDuo.Preparer(v);
            if(DuoFiles.Verify(online,true,v)!=21)return 61;
            if(!CoopGpt.Ready)return 62;
            MoteurDuo.Preparer(C1927.Platform,v);
            if(!String.Equals(Sha,Hachage.Fichier(Path.Combine(v.CoopBin,"vodka.exe"),null,CancellationToken.None),StringComparison.OrdinalIgnoreCase))return 63;
            if(!String.Equals(ScanHash,Hachage.Fichier(Outil,null,CancellationToken.None),StringComparison.OrdinalIgnoreCase))return 64;
            return 0;
        }
        static void CheckSoloProfile(){
            var m=MoteurTest.V1943R3;
            int mode=C1927.Initial(m);
            Exiger(m.Available && m.ProfileReady,"Profil manquant");
            var p=m.Inspect(mode);
            C21.Launchable(p,mode);
            var cmd=m.Command(p,mode,()=>new Diagnostic());
            Exiger(cmd.EnvironmentVariables["LARP_FRAME_GENERATION"]==null &&
                cmd.EnvironmentVariables["LARP_FRAME_GENERATOR"]==null,"F10 verrouillé");
            ControlerSolo(cmd);
        }
        internal static void Extraire(string bin){
            string exe=Path.Combine(bin,"vodka.exe");
            using(var src=Assembly.GetExecutingAssembly().GetManifestResourceStream("duo-43r3.gz"))
            using(var gz=new GZipStream(src,CompressionMode.Decompress))
            using(var output=new FileStream(exe,FileMode.CreateNew,FileAccess.Write,FileShare.None))gz.CopyTo(output);
            Exiger(Hachage.Fichier(exe,null,CancellationToken.None).ToUpperInvariant()==Sha,"Moteur 1.9.43 R3 non conforme.");
        }
        internal static string Preference {get{return Path.Combine(Workspace,"plan-1943.txt");}}
        internal static readonly string[] Modes={"auto","latency","fixed"};
        internal static string Plan {get{
            if(!File.Exists(Preference))return "auto";
            Local(Preference);
            string p=File.ReadAllText(Preference).Trim();
            return Modes.Contains(p)?p:"auto";
        }}
        internal static bool Historique43(string folder){
            try{
                string path=Path.Combine(folder,"pipelines");
                foreach(string file in new[]{"created-shaders.bin","created-pipelines.bin","drawn-pipelines.txt"}){
                    string name=Path.Combine(path,file);
                    Local(name);
                    long bytes=new FileInfo(name).Length;
                    if(bytes<1024 || file.EndsWith(".txt") && bytes>4194304)return false;
                }
                var ids=new System.Collections.Generic.HashSet<string>(StringComparer.Ordinal);
                foreach(string line in File.ReadLines(Path.Combine(path,"drawn-pipelines.txt"))){
                    if(line.Length!=32||line.Any(c=>!(c>='0'&&c<='9'||c>='a'&&c<='f')))return false;
                    ids.Add(line);
                }
                return ids.Count>=256;
            }catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }
        internal static void Configurer(ProcessStartInfo cmd,PaquetVodka p,int mode,bool launch){
            var env=cmd.EnvironmentVariables;
            foreach(string k in env.Keys.Cast<string>().Where(k=>new[]{"C22_","VICTORY_","HNH_DUO_"}
                .Any(prefix=>k.StartsWith(prefix,StringComparison.OrdinalIgnoreCase))).ToArray())env.Remove(k);
            foreach(var k in env.Keys.Cast<string>().Where(k=>k.StartsWith("HNH_C23",StringComparison.OrdinalIgnoreCase)||k.StartsWith("LARP_HNH_C23",StringComparison.OrdinalIgnoreCase)).ToArray())env.Remove(k);
            env.Remove(Hunter23.Ticket);env.Remove("LARP_GPU_TIMING");
            var bits=Flags;
            env["HNH_PC43_C23_LAZY"]=bits.Substring(0,1);env["LARP_HNH_R3_REVEILS"]=bits.Substring(1,1);
            env["LARP_NO_MODS"]="1";
            env["LARP_RT"]="hardware";
            env["HNH_GPT_1942_MODE"]="solo";
            env["HNH_GPT_SERIE"]=C1927.Platform;
            env["LARP_HNH_PC43"]="all";
            env["HNH_GPT_1942_PLAN"]=Plan;
            env["LARP_HNH_C36_ORDERED"]=env["HNH_GPT_1942_PLAN"]=="fixed"?"0":"1";
            // Keep the frame counters but skip the legacy per-draw timestamp queries.
            // Do not impose a frame generator, output resolution or texture downscale.
            foreach(var k in new[]{"LARP_CARD_TIMES","LARP_HNH_OS10","LARP_FRAME_GENERATION","LARP_FRAME_GENERATOR","LARP_TEXTURE_DETAIL"})
                env.Remove(k);
            PlanCommun.Appliquer(cmd,C1927.Small,env["HNH_GPT_1942_PLAN"],launch?Outil:null);
            if(MoteurTest.Vulkan1918(mode))env["LARP_HNH_DEUX_ETAGES"]="1";
            bool warm=Plan!="fixed" && Historique43(Path.Combine(Workspace,"cache"));
            env["LARP_LAZY_PIPELINES"]=warm?"1":"0";
            env["LARP_LAZY_DRAWN_REPLAY"]=warm?"1":"0";
            Heritage42.Appliquer(cmd,p);
            Exiger(Chemins.Memes(p.Dossier,Workspace) && Chemins.Memes(cmd.FileName,p.Exe)
                && Chemins.Memes(env["LARP_DATA_DIR"],Path.Combine(Workspace,"data"))
                && Chemins.Memes(env["LARP_CACHE_DIR"],Path.Combine(Workspace,"cache")),"Isolation solo impossible.");
        }
        internal static void ControlerSolo(ProcessStartInfo cmd){
            var control=new ProcessStartInfo(cmd.FileName,"--hnh-pc43-check"){
                UseShellExecute=false,CreateNoWindow=true,WorkingDirectory=cmd.WorkingDirectory,
                RedirectStandardOutput=true,RedirectStandardError=true
            };
            control.EnvironmentVariables.Clear();
            foreach(string k in cmd.EnvironmentVariables.Keys)control.EnvironmentVariables[k]=cmd.EnvironmentVariables[k];
            using(var t=Process.Start(control)){
                if(!t.WaitForExit(8000)){try{t.Kill();}catch(InvalidOperationException){}throw new IOException("Délai du contrôle PC43 dépassé.");}
                Exiger(t.ExitCode==0 && t.StandardOutput.ReadToEnd().Trim()=="HNH PC43 policy 15","Les quatre composants PC43 ne sont pas actifs.");
            }
            var start=new ProcessStartInfo(cmd.FileName,"--hnh-solo-check"){
                UseShellExecute=false,CreateNoWindow=true,WorkingDirectory=cmd.WorkingDirectory,
                RedirectStandardOutput=true,RedirectStandardError=true
            };
            start.EnvironmentVariables.Clear();
            foreach(string k in cmd.EnvironmentVariables.Keys)start.EnvironmentVariables[k]=cmd.EnvironmentVariables[k];
            using(var test=Process.Start(start)){
                if(!test.WaitForExit(8000)){try{test.Kill();}catch(InvalidOperationException){}throw new IOException("Délai du contrôle solo dépassé.");}
                Exiger(test.ExitCode==0 && test.StandardOutput.ReadToEnd().Trim()=="HNH 1.9.42 SOLO "+C1927.Platform+" ready",
                    "Le moteur refuse ce profil solo. Aucun lancement.");
            }
        }
        // Copy only the player's chosen profile, never merge two histories.
        static void Copier(string source,string target){
            if(!Directory.Exists(source))return;
            Gpt.Plain(source);Gpt.MakeFolder(target);
            foreach(string path in Directory.EnumerateFiles(source)){
                Gpt.Plain(path);string dest=Path.Combine(target,Path.GetFileName(path));
                File.Copy(path,dest,false);
                Exiger(Hachage.Fichier(path,null,CancellationToken.None)==Hachage.Fichier(dest,null,CancellationToken.None),
                       "Copie du profil non conforme.");
            }
            foreach(string sub in Directory.EnumerateDirectories(source))Copier(sub,Path.Combine(target,Path.GetFileName(sub)));
        }
        internal static void Creer(string expected){
            bool created;
            using(var gate=new Mutex(true,"HNH-GPT-session",out created)){
                Exiger(created&&Offered&&!LancementVodka.VodkaTourne()&&C1927.Platform==expected&&C1927.Selected()==expected,
                       "Attends la fin de la partie puis vérifie la console.");
                var src=Commun43.Ready?Commun43.Workspace:Commun42.Ready?Commun42.Workspace:Gpt.Pack(Gpt.ProfileRoot);
                string target=Workspace,dir=Path.GetDirectoryName(target);
                Gpt.MakeFolder(dir);Local(src);
                string stage=Path.Combine(dir,"preparation-1943-"+Guid.NewGuid().ToString("N"));
                Gpt.MakeFolder(stage);
                foreach(string part in new[]{"logs","cache","avant-test","VODKA"})Gpt.MakeFolder(Path.Combine(stage,part));
                string bin=Path.Combine(stage,"VODKA");
                Gpt.InstallProfileTools(Path.Combine(src,"VODKA"),bin,true,true,true);
                string title=Path.Combine(stage,"data",Vodka.Titre);
                Gpt.MakeFolder(title);
                foreach(string part in new[]{"saves","storage"}){
                    var original=Path.Combine(src,"data",Vodka.Titre,part);
                    if(Directory.Exists(original)){Local(original);Copier(original,Path.Combine(title,part));}
                }
                foreach(string part in new[]{"pipelines","shaders"}){
                    string original=Path.Combine(src,"cache",part);
                    if(Directory.Exists(original)){Local(original);Copier(original,Path.Combine(stage,"cache",part));}
                }
                C1927.InitPicture(Path.Combine(title,"settings.ini"),bin,C1927.Small);
                File.WriteAllText(Path.Combine(stage,"serie.txt"),expected,Encoding.ASCII);
                Exiger(Offered&&!LancementVodka.VodkaTourne()&&C1927.Platform==expected&&C1927.Selected()==expected&&Workspace==target,"Console modifiée.");
                Local(stage);Directory.Move(stage,target);
            }
        }
    }
    sealed partial class VuePrincipale {
        FrameworkElement ChoixPlanR3(bool libre){
            string value=CommunR3.Plan;
            var line=Ui.Rangee();
            string[] names={"Adaptatif","Latence","Fixe 1.9.41"};
            for(int i=0;i<names.Length;i++){
                string mode=CommunR3.Modes[i];
                line.Children.Add(Button24("planR3-"+mode,names[i],mode==value,libre,()=>{
                    if(VerrouVersion || selection!=MoteurTest.V1943R3)return;
                    CommunR3.Verifier(selection.Root);
                    Gpt.Atomic(CommunR3.Preference,Encoding.ASCII.GetBytes(mode));Rafraichir();
                }));
            }
            var options=Ui.Rangee();string flags=CommunR3.Flags;
            for(int j=0;j<2;j++){
                int bit=j;bool on=flags[j]=='1';
                options.Children.Add(Button24("r3-option-"+j,(j==0?"Sondes à la demande":"Réveils groupés")+(on?"  ·  Oui":"  ·  Non"),on,libre,()=>{
                    if(VerrouVersion||selection!=MoteurTest.V1943R3)return;
                    CommunR3.Modifier(bit);Rafraichir();
                }));
            }
            return Ui.Pile(Ui.Section("PC43 R3   ·   Solo et Duo"),options,Ui.Note(PassifR3.Info),line,Ui.Note(value=="latency"?
                "Moins de compilations en arrière-plan. Un effet nouveau peut être prêt plus tard.":
                value=="fixed"?"Répartition de référence de la 1.9.41, à qualité identique.":
                "Ajuste les tâches CPU et les transferts selon la RAM et la mémoire vidéo disponibles au lancement."));
        }
        async Task PreparerR3(){
            if(VerrouVersion||!CommunR3.Offered)return;
            var expected=C1927.Platform;
            if(!await Demander("Préparer 1.9.43 R3 pour "+Gpt.ProfileName+" ?",
                "Copie vérifiée de ta progression et du cache de PC43, de la 1.9.42 ou du profil habituel de cette console. Prévois plusieurs Go libres. La génération démarre désactivée.",
                "Préparer","Annuler"))return;
            bool ok=await Travailler("Copie du profil 1.9.43 R3 · "+Gpt.ProfileName,false,(suivi,a)=>{CommunR3.Creer(expected);return true;});
            if(ok && expected==C1927.Platform && MoteurTest.V1943R3.Available)ChoisirMoteur(MoteurTest.V1943R3);
            else Rafraichir();
        }
    }
}
