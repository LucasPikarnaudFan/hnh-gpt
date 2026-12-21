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
    static partial class Gpt {
        internal static void InstallerSonde42(string path) {
            InstallVerified(path,Commun42.ScanHash,()=>Assembly.GetExecutingAssembly().GetManifestResourceStream("pc36.exe"));
        }
    }
    static class Commun42 {
        internal const string Sha=PaquetPublic.Commun;
        internal const string ScanHash=PaquetPublic.Sonde;
        internal static string Outil {get{return Path.Combine(VersionDuo.Commune.Base,"Outils","HNH-Config.exe");}}
        internal static string Repere {get{return Path.Combine(Gpt.ProfileRoot,"versions","volume-1942-X.txt");}}
        internal static string Workspace {get{
            return Path.Combine(Gpt.ProfileRoot,"versions","1.9.42");
        }}
        internal static bool Retired {get{return File.Exists(Path.Combine(Workspace,"repli-c21.txt"));}}
        static void Exiger(bool ok,string s){if(!ok)throw new IOException(s);}
        static void Local(string file){for(string p=Path.GetFullPath(file);p!=null;p=Path.GetDirectoryName(p))Gpt.Plain(p);}
        internal static void Verifier(string dir){
            Exiger(!Retired && Chemins.Memes(dir,Workspace),"Emplacement du profil 1.9.42 invalide.");
            var marker=Path.Combine(dir,"serie.txt");Local(marker);
            Exiger(File.ReadAllText(marker).Trim()==C1927.Platform,"Le profil de jeu appartient à une autre console.");
        }
        internal static bool Ready {get{
            try{if(!Gpt.Exists(Gpt.ProfileRoot)||!Directory.Exists(Workspace))return false;
                Verifier(Workspace);return true;}
            catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }}
        internal static bool Offered {get{return Gpt.Exists(Gpt.ProfileRoot) && Gpt.LabPresent &&
            (C1927.Small || !File.Exists(Repere)) && !Directory.Exists(Workspace) && !File.Exists(Workspace);}}
        internal static void Scanner(){
            if(!LancementVodka.VodkaTourne())Gpt.InstallerSonde42(Outil);
        }
        // Local diagnostic, no title is opened. Both actions use the very same
        // engine resource, with separate runtime directories and profile roots.
        internal static int VerifierInstallation(){
            if(LancementVodka.VodkaTourne())return 60;
            CheckSoloProfile();
            var v=VersionDuo.Commune;
            string online=PaquetDuo.Preparer(v);
            if(DuoFiles.Verify(online,true,v)!=21)return 61;
            if(!CoopGpt.Ready)return 62;
            MoteurDuo.Preparer(C1927.Platform,v);
            if(!String.Equals(Sha,Hachage.Fichier(Path.Combine(v.CoopBin,"vodka.exe"),null,CancellationToken.None),StringComparison.OrdinalIgnoreCase))return 63;
            if(!String.Equals(ScanHash,Hachage.Fichier(Outil,null,CancellationToken.None),StringComparison.OrdinalIgnoreCase))return 64;
            return 0;
        }
        static void CheckSoloProfile(){
            var m=MoteurTest.V1942;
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
            using(var src=Assembly.GetExecutingAssembly().GetManifestResourceStream("duo-42.gz"))
            using(var gz=new GZipStream(src,CompressionMode.Decompress))
            using(var output=new FileStream(exe,FileMode.CreateNew,FileAccess.Write,FileShare.None))gz.CopyTo(output);
            Exiger(Hachage.Fichier(exe,null,CancellationToken.None).ToUpperInvariant()==Sha,"Moteur 1.9.42 non conforme.");
        }
        internal static string Preference {get{return Path.Combine(Workspace,"plan-1942.txt");}}
        internal static readonly string[] Modes={"auto","latency","fixed"};
        internal static string Plan {get{
            if(!File.Exists(Preference))return "auto";
            Local(Preference);
            string p=File.ReadAllText(Preference).Trim();
            return Modes.Contains(p)?p:"auto";
        }}
        internal static void Configurer(ProcessStartInfo cmd,PaquetVodka p,int mode,bool launch){
            var env=cmd.EnvironmentVariables;
            foreach(string k in env.Keys.Cast<string>().Where(k=>new[]{"C22_","VICTORY_","HNH_DUO_"}
                .Any(prefix=>k.StartsWith(prefix,StringComparison.OrdinalIgnoreCase))).ToArray())env.Remove(k);
            env["LARP_NO_MODS"]="1";
            env["LARP_RT"]="hardware";
            env["HNH_GPT_1942_MODE"]="solo";
            env["HNH_GPT_SERIE"]=C1927.Platform;
            env["HNH_GPT_1942_PLAN"]=Plan;
            env["LARP_HNH_C36_ORDERED"]=env["HNH_GPT_1942_PLAN"]=="fixed"?"0":"1";
            // Keep the frame counters but skip the legacy per-draw timestamp queries.
            // Do not impose a frame generator, output resolution or texture downscale.
            foreach(var k in new[]{"LARP_CARD_TIMES","LARP_HNH_OS10","LARP_FRAME_GENERATION","LARP_FRAME_GENERATOR","LARP_TEXTURE_DETAIL"})
                env.Remove(k);
            PlanCommun.Appliquer(cmd,C1927.Small,env["HNH_GPT_1942_PLAN"],launch?Outil:null);
            if(MoteurTest.Vulkan1918(mode))env["LARP_HNH_DEUX_ETAGES"]="1";
            Heritage42.Appliquer(cmd,p);
            Exiger(Chemins.Memes(p.Dossier,Workspace) && Chemins.Memes(cmd.FileName,p.Exe)
                && Chemins.Memes(env["LARP_DATA_DIR"],Path.Combine(Workspace,"data"))
                && Chemins.Memes(env["LARP_CACHE_DIR"],Path.Combine(Workspace,"cache")),"Isolation solo impossible.");
        }
        internal static void ControlerSolo(ProcessStartInfo cmd){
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
                var src=Gpt.Pack(Gpt.ProfileRoot);
                string target=Workspace,dir=Path.GetDirectoryName(target);
                Gpt.MakeFolder(dir);Local(src);
                string stage=Path.Combine(dir,"preparation-1942-"+Guid.NewGuid().ToString("N"));
                Gpt.MakeFolder(stage);
                foreach(string part in new[]{"logs","cache","avant-test","VODKA"})Gpt.MakeFolder(Path.Combine(stage,part));
                string bin=Path.Combine(stage,"VODKA");
                Gpt.InstallProfileTools(Path.Combine(src,"VODKA"),bin,true);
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
        FrameworkElement ChoixPlan42(bool libre){
            string value=Commun42.Plan;
            var line=Ui.Rangee();
            string[] names={"Adaptatif","Latence","Fixe 1.9.41"};
            for(int i=0;i<names.Length;i++){
                string mode=Commun42.Modes[i];
                line.Children.Add(Button24("plan42-"+mode,names[i],mode==value,libre,()=>{
                    if(VerrouVersion || selection!=MoteurTest.V1942)return;
                    Commun42.Verifier(selection.Root);
                    Gpt.Atomic(Commun42.Preference,Encoding.ASCII.GetBytes(mode));Rafraichir();
                }));
            }
            return Ui.Pile(Ui.Section("Moteur PC 1.9.42"),line,Ui.Note(value=="latency"?
                "Moins de compilations en arrière-plan. Un effet nouveau peut être prêt plus tard.":
                value=="fixed"?"Répartition de référence de la 1.9.41, à qualité identique.":
                "Ajuste les tâches CPU et les transferts selon la RAM et la mémoire vidéo disponibles au lancement."));
        }
        async Task Preparer42(){
            if(VerrouVersion||!Commun42.Offered)return;
            var expected=C1927.Platform;
            if(!await Demander("Préparer 1.9.42 pour "+Gpt.ProfileName+" ?",
                "Copie vérifiée de la progression et du cache du profil habituel de cette console. Prévois plusieurs Go libres. La génération démarre désactivée.",
                "Préparer","Annuler"))return;
            bool ok=await Travailler("Copie du profil 1.9.42 · "+Gpt.ProfileName,false,(suivi,a)=>{Commun42.Creer(expected);return true;});
            if(ok && expected==C1927.Platform && MoteurTest.V1942.Available)ChoisirMoteur(MoteurTest.V1942);
            else Rafraichir();
        }
    }
}
