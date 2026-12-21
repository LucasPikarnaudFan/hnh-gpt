using System;
using System.IO;
using System.Text;
using System.Linq;
using System.Diagnostics;
using System.Threading;
using System.Threading.Tasks;
using System.Text.RegularExpressions;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Threading;
using System.Windows.Interop;
using System.Windows.Media;

namespace Hnh {
    internal static class Hunter23 {
        internal static bool ProbesReady {
            get {
#if HNH_C23_VALIDATE_PROBES
                return true;
#else
                return false;
#endif
            }
        }
        internal const string Ticket="HNH_GPT_C23_SESSION";
        internal static readonly string Root=Path.Combine(Gpt.Root,"Performance-Hunter");
        internal static string Python {
            get {
                var local=Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
                foreach(var f in new[]{Path.Combine(local,@"Programs\Python\Python312\python.exe"),Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),@"Python312\python.exe")})
                    if(File.Exists(f))return f;
                throw new IOException("Python 3.12 x64 est nécessaire sur ce PC.");
            }
        }
        static void Plain(string p){
            if((File.GetAttributes(p)&FileAttributes.ReparsePoint)!=0)throw new IOException("Lien refusé dans le profil.");
        }
        internal static string Create(){
            Plain(Gpt.Root);Directory.CreateDirectory(Root);Plain(Root);
            var d=Path.Combine(Root,DateTime.Now.ToString("yyyyMMdd-HHmmss")+"-"+Guid.NewGuid().ToString("N").Substring(0,10));
            if(Directory.Exists(d))throw new IOException("Dossier déjà utilisé.");
            Directory.CreateDirectory(d);Plain(d);return d;
        }
        internal static void Copy(string from,string to){
            Plain(from);if(Directory.Exists(to))throw new IOException("Copie déjà présente.");
            Directory.CreateDirectory(to);Plain(to);
            foreach(string f in Directory.GetFiles(from)){Plain(f);var target=Path.Combine(to,Path.GetFileName(f));File.Copy(f,target);CourtPC43.CheckCopy(f,target);}
            foreach(string d in Directory.GetDirectories(from))Copy(d,Path.Combine(to,Path.GetFileName(d)));
        }
        internal static Process Tool(string d,string args){
            var pyz=Path.Combine(d,"hunter.pyz");
            using(var f=new FileStream(pyz,FileMode.CreateNew,FileAccess.Write,FileShare.None)){
                var bin=Gpt.Resource("hunter.pyz");f.Write(bin,0,bin.Length);
            }
            var info=new ProcessStartInfo(Python,"-I -B -X utf8 \""+pyz+"\" "+args){
                WorkingDirectory=d,UseShellExecute=false,CreateNoWindow=true};
            info.EnvironmentVariables.Remove(Ticket);
            info.EnvironmentVariables.Remove(R2Contrat.Variable);
            if(R2Contrat.Empreinte(pyz)!=C23Embarque.Collector)throw new IOException("Collecteur incompatible avec cette version du launcher.");
            var p=Process.Start(info);
            try{p.PriorityClass=ProcessPriorityClass.Idle;}catch(InvalidOperationException){}catch(System.ComponentModel.Win32Exception){}
            return p;
        }
        internal static ProcessStartInfo Prepare(PaquetVodka p,int mode,string d,string level,bool bench){
            Plain(p.Data);Plain(d);
            var data=bench?Path.Combine(d,"data"):Path.Combine(p.Dossier,"mesure-"+Path.GetFileName(d));
            var dest=Path.Combine(data,Vodka.Titre);
            if(Directory.Exists(data))throw new IOException("Profil déjà utilisé.");
            Directory.CreateDirectory(dest);
            foreach(string name in new[]{"saves","storage"}){
                string sub=Path.Combine(p.Data,name);
                if(Directory.Exists(sub))Copy(sub,Path.Combine(dest,name));
            }
            var ini=new IniVodka(p.Reglages);
            MoteurTest.V1943.PreparePicture(ini,mode);
            ini.Poser("frame_generation","off");
            var cfg=Path.Combine(dest,"settings.ini");
            File.WriteAllText(cfg,ini.Texte(),new UTF8Encoding(false));
            var check=new IniVodka(cfg);
            if(check.Valeur("frame_generation")!="off" || MoteurTest.V1943.PreparePicture(check,mode))throw new IOException("Copie des réglages invalide.");
            p.ReglagesC23=cfg;
            C21.Launchable(p,mode);
            var cmd=MoteurTest.V1943.Command(p,mode,bench?(Func<Diagnostic>)(()=>new Diagnostic()):Diagnostiquer.RessourcesJeu);
            var env=cmd.EnvironmentVariables;
            env.Remove(Ticket);env["LARP_DATA_DIR"]=data;
            if(bench){env["LARP_CACHE_DIR"]=Path.Combine(d,"cache");Directory.CreateDirectory(env["LARP_CACHE_DIR"]);}
            env["LARP_FRAME_GENERATION"]="off";
            foreach(var k in new[]{"HNH_GPT_1930_RC2_SPLIT","HNH_GPT_1911_PRESENT","LARP_HNH_C27_PREP","LARP_HNH_C27_THIN","HNH_GPT_197_STAGES","LARP_HNH_C21_GPU_GAPS","LARP_CARD_TIMES","LARP_GPU_TIMING"})env.Remove(k);
            if(level!="leger"){
                env["HNH_GPT_1911_PRESENT"]="1";
                env["LARP_HNH_C27_PREP"]=level=="profond"?"1":"16";
                env["LARP_CARD_TIMES"]=level=="profond"?"echantillon:60":"echantillon:240";
                env["LARP_HNH_C21_GPU_GAPS"]="1";env["LARP_HNH_SONDE_CHARGEMENTS"]="50";env["LARP_MEM_LOG"]="1";
            }
            foreach (var name in new[]{"HNH_C23_GPU_FAMILLES","LARP_HNH_C23_CHAIN","HNH_C23_GATE"})env.Remove(name);
            if(level=="court-b"){
                env["HNH_C23_GATE"]=Path.GetFileName(d);
                env["HNH_C23_GPU_FAMILLES"]="1";
                env["LARP_HNH_C23_CHAIN"]="1";
            }
            var masked=new System.Collections.Generic.List<string>();
            foreach(string k in new[]{"display_mode","hdr","frame_rate","upscaler","upscaler_mode","upscaler_sharpening","ray_reconstruction","frame_generation","frame_generator","reflex","vsync"}){
                string val=check.Valeur(k)??"";
                if(Regex.IsMatch(val,@"\A(?:off|on|borderless|fullscreen|windowed|dlss|fsr|xess|quality|dlaa|performance|balanced|auto|ultraperformance|[0-9.]{1,6})\z"))masked.Add(k+"="+val);
            }
            File.WriteAllText(Path.Combine(d,"demandes_image.txt"),string.Join(" ",masked),Encoding.ASCII);
            var policy=new[]{"LARP_HNH_DEUX_ETAGES","LARP_SUBMIT_AHEAD","LARP_LAZY_PIPELINES","LARP_HNH_C29_FLOW","LARP_SUBRENDER_WORKERS","LARP_THIN_THREADS","LARP_IN_WORLD_PIPELINE_WORKERS","LARP_HNH_C27_PREP","LARP_HNH_C21_GPU_GAPS"};
            File.WriteAllText(Path.Combine(d,"policy.txt"),string.Join(",",policy.Select(k=>env[k]??"NA")),Encoding.ASCII);
            if(!cmd.RedirectStandardOutput||!cmd.RedirectStandardError||cmd.UseShellExecute)throw new IOException("Journal non accessible.");
            CourtPC43.Set(cmd,p,d,level,bench);
            Commun43.ControlerSolo(cmd);
            return cmd;
        }
        internal static int Run(PaquetVodka p,int mode,string ticket){
            if(!Regex.IsMatch(ticket,@"\A\d{8}-\d{6}-[a-f0-9]{10}\z"))return 42;
            string d=Path.Combine(Root,ticket);
            Plain(Root);Plain(d);
            string startFile=Path.Combine(d,"demande.txt");
            try{
                Plain(startFile);
                var request=File.ReadAllText(startFile).Trim();
                R2Contrat.VerifierSelection(d,request,Environment.GetEnvironmentVariable(R2Contrat.Variable));
                if(!Regex.IsMatch(request,@"\A(?:(?:leger|complet|profond) (?:300|600|900|1800|3600) (?:0|11[2-9]|12[0-2])|court-[ab] 75 117) [XS] (dx12|vulkan)\z"))return 42;
                File.Move(startFile,Path.Combine(d,"traitement.txt"));
                var fields=request.Split(' ');
                if(fields[3]!=C1927.Platform || (fields[4]=="vulkan")!=MoteurTest.Vulkan1918(mode))return 42;
                if(CourtPC43.IsShort(fields[0])&&!ProbesReady)throw new IOException("Essai R2 indisponible.");
                var cmd=Prepare(p,mode,d,fields[0],false);
                try{
                    var values=new System.Collections.Generic.List<string>();
                    using(var search=new System.Management.ManagementObjectSearcher("SELECT Capacity, SMBIOSMemoryType, ConfiguredClockSpeed FROM Win32_PhysicalMemory")){
                        search.Options.Timeout=TimeSpan.FromSeconds(4);
                        using(var result=search.Get())foreach(System.Management.ManagementObject row in result)
                            foreach(string k in new[]{"Capacity","SMBIOSMemoryType","ConfiguredClockSpeed"})values.Add(Convert.ToString(row[k]));
                    }
                    File.WriteAllText(Path.Combine(d,"dimm.txt"),string.Join(",",values),Encoding.ASCII);
                }catch(System.Management.ManagementException){}catch(System.Runtime.InteropServices.COMException){}catch(UnauthorizedAccessException){}
                var expected=R2Contrat.Preparer(d,cmd,request);
                using(var tracker=Tool(d,"capture "+request)){
                    for(int i=0;i<600 && !File.Exists(Path.Combine(d,"ready"));i++){
                        if(tracker.HasExited)throw new IOException("Collecteur indisponible. Demandé « "+request+" », reçu « "+Read(Path.Combine(d,"recu-r2.txt"))+" ». Vérifie le profil.");
                        Thread.Sleep(50);
                    }
                    if(!File.Exists(Path.Combine(d,"ready")) || File.Exists(Path.Combine(d,"stop")) || tracker.HasExited)throw new IOException("Démarrage interrompu.");
                    R2Contrat.Confirmer(expected,Read(Path.Combine(d,"ready")));
                    if(LancementVodka.VodkaTourne())throw new IOException("Une partie est déjà active.");
                    using(var output=new FileStream(Path.Combine(d,"play.log"),FileMode.CreateNew,FileAccess.Write,FileShare.Read))
                    using(var err=new FileStream(Path.Combine(d,"play.log.err"),FileMode.CreateNew,FileAccess.Write,FileShare.Read,1,true))
                    using(var game=Process.Start(cmd)){
                        var a=game.StandardOutput.BaseStream.CopyToAsync(output);
                        var b=game.StandardError.BaseStream.CopyToAsync(err);
                        Gpt.Atomic(Path.Combine(d,"pid"),Encoding.ASCII.GetBytes(game.Id.ToString()));
                        game.WaitForExit();Task.WaitAll(a,b);output.Flush();err.Flush();
                        Gpt.Atomic(Path.Combine(d,"exit"),Encoding.ASCII.GetBytes(game.ExitCode.ToString()));
                        return game.ExitCode;
                    }
                }
            }catch(Exception e){
                File.WriteAllText(Path.Combine(d,"stop"),"");
                File.WriteAllText(Path.Combine(d,"erreur.txt"),e.Message);return 45;
            }
        }
        internal static string Read(string path){
            try{using(var f=new FileStream(path,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete))using(var r=new StreamReader(f))return r.ReadToEnd().Trim();}
            catch(IOException){return "";}catch(UnauthorizedAccessException){return "";}
        }
        [DllImport("user32.dll")] internal static extern IntPtr GetForegroundWindow();
        [DllImport("user32.dll")] internal static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
        [DllImport("user32.dll")] internal static extern int GetWindowLong(IntPtr h,int i);
        [DllImport("user32.dll")] internal static extern int SetWindowLong(IntPtr h,int i,int value);
        [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr w);
        [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr w,IntPtr dc);
        [DllImport("gdi32.dll")] static extern int GetDeviceCaps(IntPtr dc,int cap);
        internal static string Display(){
            IntPtr dc=GetDC(IntPtr.Zero);
            try{return string.Join(",",new[]{GetDeviceCaps(dc,118),GetDeviceCaps(dc,117),GetDeviceCaps(dc,116)});}
            finally{ReleaseDC(IntPtr.Zero,dc);}
        }
    }
}