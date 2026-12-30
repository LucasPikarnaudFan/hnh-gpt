using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Threading.Tasks;

namespace Hnh {
    // Le suivi reste vivant si la fenêtre du launcher est fermée pendant la partie.
    static class GptSession {
        internal const string Flag="--session-gpt";
        const string Allowed=@"\A(?:LARP_ALIAS_SHARE=1|LARP_TEX_BLOCK_MB=32|LARP_CARD_HEAP_MB=64|LARP_ARENA_KEEP=64|LARP_SUBRENDER_WORKERS=[1-9][0-9]?)\z";
        public static string Arguments(string root,IEnumerable<string> options) {
            var args=new List<string> { Flag, root==Gpt.ProfileS?"S":"X" };
            foreach(string x in options) {
                if(!Regex.IsMatch(x,Allowed)) throw new InvalidOperationException("Préréglage inconnu.");
                args.Add(x);
            }
            return string.Join(" ",args);
        }
        public static int Run(string[] args) {
            try {
                string ticket=Environment.GetEnvironmentVariable(Hunter23.Ticket);
                string selection=Environment.GetEnvironmentVariable(R2Contrat.Variable);
                if((ticket==null)!=(selection==null) || (ticket!=null && (!R2Contrat.Valide(selection) || args.Length!=3 || !args[2].StartsWith(MoteurTest.V1943.Id+"-",StringComparison.Ordinal))))return 42;
                bool acquired;
                using(var guard=new Mutex(true,"HNH-GPT-session",out acquired)) {
                    if(!acquired || LancementVodka.VodkaTourne()) return 41;
                    if(args.Length<2 || (args[1]!="X"&&args[1]!="S"))return 42;
                    var root=args[1]=="S"?Gpt.ProfileS:Gpt.Root;
                    if(!Gpt.Exists(root))return 43;
                    if(args.Length==3&&(args[2]==KitMods.Mode||args[2]==OnlinePartie.Mode)){
                        if(ticket!=null||args[1]!="X"||!C1927.Enter("X"))return 43;
                        return KitMods.Jouer(args[2]==OnlinePartie.Mode);
                    }
                    if(args.Skip(2).Any(x=>MoteurTest.All.Any(m=>x.StartsWith(m.Id+"-",StringComparison.Ordinal)))) {
                        if(!C1927.Enter(args[1]))return 43;
                        var test=MoteurTest.All.FirstOrDefault(m=>m.Parse(args)>=0);
                        if(test==null || (ticket!=null && test!=MoteurTest.V1943))return 42;
                        int mode=test.Parse(args);
                        if(mode<0)return 42;
                        if(!test.ProfileReady)return 43;
                        return test.Run(mode);
                    }
                    if(ticket!=null)return 42;
                    Gpt.Init();
                    if(Gpt.ProfileRoot!=root) return 43;
                    var p=Vodka.Lire("hnh-vodka",Gpt.Pack(root),"HNH GPT");
                    if(!p.Pret) return 43;
                    var sha=Hachage.Fichier(p.Exe,null,CancellationToken.None).ToUpperInvariant();
                    string previous=Path.Combine(p.Dossier,"gpt-moteur.txt");
                    if(!Gpt.BaseKnown(sha) && sha!=Gpt.OverlayHash() && (!File.Exists(previous)||File.ReadAllText(previous).Trim()!=sha))return 44;
                    var cmd=Command(p,args[1]=="S",args.Skip(2));
                    if(cmd.FileName==Gpt.LabExe && (Hachage.Fichier(cmd.FileName,null,CancellationToken.None).ToUpperInvariant()!=Gpt.LabHash || Hachage.Fichier(Gpt.CoreFile,null,CancellationToken.None).ToUpperInvariant()!=Gpt.CoreHash))return 44;
                    var backup=SauvegardesVodka.Garder(root,p,"avant-partie",DateTime.Now);
                    if(!backup.Reussie) {
                        Journal.Info("Copie interrompue. "+backup.Erreur);
                        return 45;
                    }
                    Journal.Info(SauvegardesVodka.Phrase(backup));
                    if(LancementVodka.VodkaTourne())return 41;
                    string id=Gpt.Trial;
                    Gpt.PrepareTrial(cmd,p,id);
                    return Execute(p,cmd,id);
                }
            } catch(DemarrageJeu.Incomplet e) {
                Console.WriteLine(DemarrageJeu.Prefixe+e.Message);
                return 49303;
            } catch(Exception e) {
                try { Journal.Erreur("Démarrage de la partie GPT",e); } catch {}
                return 46;
            }
        }
        internal static ProcessStartInfo Command(PaquetVodka p,bool seriesS,IEnumerable<string> options) {
            string title=Path.Combine(p.DossierJeu,"game_scarlett_master.exe");
            var cmd=new ProcessStartInfo(p.Exe,"run \""+title+"\" --execute --console "+(seriesS?"series-s":"series-x")+" -- -skipToIIS") {
                WorkingDirectory=p.Bin,UseShellExecute=false,CreateNoWindow=true,
                RedirectStandardOutput=true,RedirectStandardError=true
            };
            var env=cmd.EnvironmentVariables;
            foreach(string k in env.Keys.Cast<string>().Where(k=>k.StartsWith("LARP_",StringComparison.OrdinalIgnoreCase)).ToList())env.Remove(k);
            // Seules les constantes du modèle embarqué et signé sont lues. Aucun script exécuté.
            string template=Encoding.UTF8.GetString(Gpt.Resource("gpt-start.ps1"));
            foreach(Match m in Regex.Matches(template,@"(?m)^\$env:(LARP_[A-Z0-9_]+)\s*=\s*'([^'\r\n]*)'"))
                env[m.Groups[1].Value]=m.Groups[2].Value;
            env["NO_COLOR"]="1";
            env["LARP_GAME_DIR"]=p.DossierJeu;
            env["LARP_CACHE_DIR"]=Path.Combine(p.Dossier,"cache");
            env["LARP_DATA_DIR"]=Path.Combine(p.Dossier,"data");
            env["LARP_SHADER_REPLACE"]=Path.Combine(p.Bin,"shader-replace");
            foreach(string name in new[]{"dlss","fsr","xess"})
                env["LARP_"+name.ToUpperInvariant()+"_PATH"]=Path.Combine(p.Bin,name);
            var ini=new IniVodka(p.Reglages);
            if(!string.IsNullOrEmpty(ini.Erreur)) throw new IOException(ini.Erreur);
            if(!Gpt.ValidGeneration(p,ini))throw new IOException("Génération d’images incompatible.");
            Gpt.ConfigurePlay(cmd,p,ini);
            var size=ini.Valeur("resolution");
            if(Regex.IsMatch(size??"", @"^\d{3,5}x\d{3,5}$")) env["LARP_RESOLUTION"]=size;
            env["LARP_HNH_FPS_Y_PERCENT"]=Gpt.Y;
            foreach(string x in options) {
                if(!Regex.IsMatch(x,Allowed)) throw new InvalidOperationException("Option de lancement inconnue.");
                var pair=x.Split('=');env[pair[0]]=pair[1];
            }
            return cmd;
        }
        static void Archive(string logs) {
            Directory.CreateDirectory(logs);
            var hist=Path.Combine(logs,"historique",DateTime.Now.ToString("yyyyMMdd-HHmmss")+"-"+Guid.NewGuid().ToString("N").Substring(0,6));
            string series=Path.Combine(logs,"mesure");
            if(Directory.Exists(series)){
                Directory.CreateDirectory(hist);
                Directory.Move(series,Path.Combine(hist,"mesure"));
            }
            foreach(string name in new[]{"session.ini","bilan.ini","play.log","play.log.err","settings-depart.ini","erreur.txt","cadence.txt","latence-c35.csv","latence.csv","gels.csv","passages.json","stats191.json","resultat191.txt","images191.csv"}) {
                var old=Path.Combine(logs,name);
                if(!File.Exists(old))continue;
                Directory.CreateDirectory(hist);
                File.Move(old,Path.Combine(hist,name));
            }
        }
        internal static string Presentation1918(System.Collections.Generic.IEnumerable<string> lines){
            bool vk=false,dx=false,failed=false,retiring=false,image=false,buffer=false;
            foreach(string line in lines){
                if(line.Contains("hnh gpt1919 Vulkan handoff")){
                    if(line.Contains("image_mode=true"))image=true;
                    if(line.Contains("image_mode=false"))buffer=true;
                }
                if(line.Contains("hnh gpt1918 Vulkan presented cumulative"))vk=true;
                if(line.Contains("hnh gpt1918 Vulkan unavailable, fallback to DXGI"))failed=true;
                if(line.Contains("hnh gpt1918 Vulkan retirement incomplete"))retiring=true;
                if(line.Contains("swap chain: presenting to a window") && !line.Contains("Vulkan Win32 presentation"))dx=true;
            }
            if(retiring)return "incident";
            if(vk && dx)return "mixed";
            if(failed)return dx?"fallback":"failure";
            if(vk && image && buffer)return "vulkan-transition";
            if(vk && image)return "vulkan-image";
            if(vk && buffer)return "vulkan-buffer";
            return vk?"vulkan":dx?"dxgi":"unknown";
        }
        static string MiB(double bytes) { return (bytes/1048576).ToString("F3",CultureInfo.InvariantCulture); }
        static void Analyze(string logs,PaquetVodka p) {
            string py=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),@"Programs\Python\Launcher\py.exe");
            if(!File.Exists(py)) py=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows),"py.exe");
            if(!File.Exists(py))throw new IOException("Python est absent. Le journal reste disponible.");
            var analyzer=Path.Combine(p.Dossier,"analyser.py");
            Gpt.Atomic(analyzer,Gpt.Resource(MoteurTest.For(p)!=null?"analyser191.py":"analyser.py"));
            var spec=new ProcessStartInfo(py,"-3 -I -B -X utf8 \""+analyzer+"\" \""+logs+"\"") {
                UseShellExecute=false,CreateNoWindow=true,WorkingDirectory=logs
            };
            using(var proc=Process.Start(spec)) {
                proc.WaitForExit();
                if(proc.ExitCode!=0) throw new IOException("Analyse du journal impossible.");
            }
        }
        internal static int Execute(PaquetVodka p,ProcessStartInfo cmd,string id="off") {
            DemarrageJeu.Verifier(cmd);
            string site="";
            var delai=Stopwatch.StartNew();
            int resultat=DemarrageJeu.AvecReprise(relance=>{
                if(LancementVodka.VodkaTourne())return 41;
                if(relance)Console.WriteLine(DemarrageJeu.Prefixe+Langue.L("Relance automatique après un arrêt au chargement.","Retrying after a startup failure."));
                // La session détient son verrou. Archive() conserve les journaux
                // de la première tentative dans l'historique normal du profil.
                int pid;var depart=DateTime.UtcNow;
                int code=ExecuterUneFois(p,cmd,id,out pid);
                if(code==DemarrageJeu.Point)site=DemarrageJeu.Dernier(Path.Combine(p.Dossier,"logs"),cmd.EnvironmentVariables["LARP_DATA_DIR"],pid,depart);
                return code;
            },()=>id=="off"&&DemarrageJeu.Reprise(cmd,site,delai.Elapsed));
            if(resultat==DemarrageJeu.Point)Console.WriteLine(DemarrageJeu.Prefixe+DemarrageJeu.Message(site));
            return resultat;
        }
        static int ExecuterUneFois(PaquetVodka p,ProcessStartInfo cmd,string id,out int pid) {
            var logs=Path.Combine(p.Dossier,"logs");
            var log=Path.Combine(logs,"play.log");
            Directory.CreateDirectory(cmd.EnvironmentVariables["LARP_CACHE_DIR"]);
            Directory.CreateDirectory(cmd.EnvironmentVariables["LARP_DATA_DIR"]);
            Archive(logs);
            var ini=new IniVodka(p.Reglages);
            if(File.Exists(p.Reglages))File.Copy(p.Reglages,Path.Combine(logs,"settings-depart.ini"));
            string calcul=Gpt.OuvrirCalcul(p,cmd,id,ini);
            bool standardOnly=MoteurTest.IsModern(MoteurTest.For(p));
            bool premiere=MoteurTest.For(p)==MoteurTest.V1943R3&&PassifR3.AProduire(false);
            List<string> chargeR3=null;
            var start=DateTime.Now;
            long maxWs=0,maxPrivate=0;
            double sum=0;
            int samples=0,code;
            var counters=new List<string>();
            // Même cadence que le relevé RAM. Aucune écriture de séries pendant la partie.
            var gpuRows=new List<string>();
            var cpuRows=new List<string>{"heure;jeu_coeurs"};
            var ramRows=new List<string>{"heure;ws_mo;prive_mo"};
            var chrono=Stopwatch.StartNew();
            double cpu0=0,wall0=0;
            using(var output=new FileStream(log,FileMode.CreateNew,FileAccess.Write,FileShare.Read))
            using(var err=new FileStream(log+".err",FileMode.CreateNew,FileAccess.Write,FileShare.Read))
            using(var proc=Process.Start(cmd))
            using(var mesure=standardOnly?null:new SuiviGpt(proc.Id)) {
                pid=proc.Id;
                var stdout=proc.StandardOutput.BaseStream.CopyToAsync(output);
                var stderr=proc.StandardError.BaseStream.CopyToAsync(err);
                if(premiere)chargeR3=PassifR3.Collect(proc);
                else if(standardOnly)proc.WaitForExit();
                else while(!proc.WaitForExit(2000)) {
                    try {
                        mesure.Relever();
                        proc.Refresh();
                        long ws=proc.WorkingSet64;
                        if(ws>0){sum+=ws;samples++;maxWs=Math.Max(maxWs,ws);}
                        long committed=proc.PrivateMemorySize64;
                        maxPrivate=Math.Max(maxPrivate,committed);
                        string time=DateTimeOffset.Now.ToString("yyyy-MM-dd'T'HH:mm:ss.fffzzz",CultureInfo.InvariantCulture);
                        ramRows.Add(time+";"+MiB(ws)+";"+MiB(committed));
                        double cpu=proc.TotalProcessorTime.TotalSeconds,wall=chrono.Elapsed.TotalSeconds;
                        if(wall0>0&&wall>wall0&&cpu>=cpu0)
                            cpuRows.Add(time+";"+((cpu-cpu0)/(wall-wall0)).ToString("F3",CultureInfo.InvariantCulture));
                        cpu0=cpu;wall0=wall;
                    } catch(InvalidOperationException) {} catch(System.ComponentModel.Win32Exception) {}
                }
                code=proc.ExitCode;
                if(mesure!=null)mesure.Fin(counters,gpuRows);
                Task.WaitAll(stdout,stderr);
            }
            if(premiere)PassifR3.Finish(chargeR3,log,C1927.Platform,cmd.EnvironmentVariables["HNH_GPT_1918_VULKAN"]=="1",code);
            try {
                try {
                    if(calcul=="off"&&Gpt.RepliBar(p,cmd,id,code))counters.Add("bar_repli=1");
                }catch(IOException){counters.Add("bar_repli=0");}catch(UnauthorizedAccessException){counters.Add("bar_repli=0");}
                var rows=new List<string> {
                    "launcher="+Appli.VersionTexte,"calcul="+calcul,
                    "presentation_auto="+(cmd.EnvironmentVariables["LARP_HNH_SL_PRESENT"]??"0"),
                    "ram_urgence="+(cmd.EnvironmentVariables["LARP_HNH_RAM_URGENCE"]??"0"),
                    "priorite_lots="+(cmd.EnvironmentVariables["LARP_THIN_LARGEST_FIRST"]??"0"),
                    "machine="+Gpt.DescriptionMachine(cmd),
                    "rendu="+(cmd.EnvironmentVariables["LARP_SUBRENDER_WORKERS"]??"auto"),
                    "traduction="+(cmd.EnvironmentVariables["LARP_THIN_THREADS"]??"auto"),
                    "compilation_jeu="+(cmd.EnvironmentVariables["LARP_IN_WORLD_PIPELINE_WORKERS"]??"auto"),
                    "arene_mio="+(cmd.EnvironmentVariables["LARP_ARENA_KEEP"]??"256"),
                    "essai="+id,"code="+code,"date="+start.ToString("dd/MM/yyyy HH:mm",CultureInfo.InvariantCulture),
                    "image="+(ini.Image()!=null ? ini.Image().Taille+" / "+ini.Image().Nom : cmd.EnvironmentVariables["LARP_RESOLUTION"]+" / "+ini.Valeur("upscaler_mode")),
                    "fg="+Gpt.Fg(ini),"samples="+samples,
                    "sl_prepare="+(cmd.EnvironmentVariables["LARP_STREAMLINE_DIR"]!=null?"1":"0"),
                    "pressions_ms="+(cmd.EnvironmentVariables["LARP_HNH_TRIGGER_RAMP_MS"]??"0"),
                    "pipelines="+(cmd.EnvironmentVariables["LARP_LAZY_DRAWN_REPLAY"]=="1"?"selectif":cmd.EnvironmentVariables["LARP_WAIT_PIPELINES"]=="1"?"stable":cmd.EnvironmentVariables["LARP_PRELOAD_NO_DEPTH"]??"auto"),
                    "fps_y="+cmd.EnvironmentVariables["LARP_HNH_FPS_Y_PERCENT"]
                };
                var test=MoteurTest.For(p);
                if(test==MoteurTest.V1942||MoteurTest.Pc43(test)){
                    foreach(string k in new[]{"LARP_HNH_PC43","HNH_GPT_1942_MODE","HNH_GPT_1942_PLAN","LARP_HNH_C36_ORDERED","LARP_THIN_THREADS","LARP_IN_WORLD_PIPELINE_WORKERS","LARP_HNH_C34_DEMAND","LARP_PIPELINE_RECOVERY","LARP_HNH_DEUX_ETAGES","LARP_HNH_C35_CPU","LARP_HNH_C35_GPU","LARP_HNH_C35_PSO","LARP_HNH_C35_IO","LARP_HNH_C35_RANGES","LARP_HNH_C35_DRAW"})
                        rows.Add(k+"="+(cmd.EnvironmentVariables[k]??"NA"));
                }
                if(test!=null && test.Dual)rows.Add("console_demandee=series-"+C1927.Platform.ToLowerInvariant());
                if(test!=null)rows.AddRange(new[]{
                    "moteur"+test.Id+"="+test.EngineHash,
                    "profil"+test.Id+"="+cmd.EnvironmentVariables["HNH_GPT_PROFILE_"+test.Id],
                    "intervalles"+test.Id+"="+cmd.EnvironmentVariables["HNH_GPT_EXP_WINDOW"],
                    "direct"+test.Id+"="+(cmd.EnvironmentVariables["LARP_HNH_DIRECT_PRESENT"]??"0"),
                    "decale_demande="+(cmd.EnvironmentVariables["LARP_HNH_SL_PRESENT"]??"0"),
                    "fifo193="+(cmd.EnvironmentVariables["HNH_GPT_193_FIFO"]??"0"),
                    "host193="+(cmd.EnvironmentVariables["HNH_GPT_193_HOST"]??"0"),
                    "pipe193="+(cmd.EnvironmentVariables["HNH_GPT_193_PIPE"]??"0"),
                    "thin193="+(cmd.EnvironmentVariables["HNH_GPT_193_THIN"]??"0"),
                    "os10="+(cmd.EnvironmentVariables["LARP_HNH_OS10"]??"0")});
                if(test==MoteurTest.V1916 || (test!=null && test.SharedModes))foreach(string key in new[]{"HNH_GPT_CAMERA_MODE","HNH_GPT_CAMERA_RESUME","HNH_GPT_1916_RAW","HNH_GPT_INPUT_WAKE","HNH_GPT_1916_PACK","HNH_GPT_PACING_CAMERA","HNH_GPT_LATENCY_DUREES","LARP_HNH_FEED_REVEIL"})
                    rows.Add(key+"="+cmd.EnvironmentVariables[key]);
                if(MoteurTest.IsModern(test))rows.AddRange(C21.Log(ini,cmd));
                if(test==MoteurTest.V1925 || test?.SupportsSends==true)rows.Add("memoire"+test.Id+"="+cmd.EnvironmentVariables[C1925.Request]);
                if(test==MoteurTest.V1930)rows.Add("traduction1930="+cmd.EnvironmentVariables[C1930.External]);
                if(test==MoteurTest.V1931C){
                    rows.Add("traduction193103="+cmd.EnvironmentVariables[C1931C.External]);
                    rows.Add("architecture193103="+C1931C.Requested(cmd));
                    foreach(string k in C1931C.Flags)rows.Add(k+"="+cmd.EnvironmentVariables[k]);
                }
                if(test==MoteurTest.V1931B){
                    rows.Add("traduction193102="+cmd.EnvironmentVariables[C1931B.External]);
                    rows.Add("architecture193102="+C1931B.Requested(cmd));
                    foreach(string k in C1931B.Flags)rows.Add(k+"="+cmd.EnvironmentVariables[k]);
                }
                if(test==MoteurTest.V1931){
                    rows.Add("traduction1931="+cmd.EnvironmentVariables[C1931.External]);
                    rows.Add("profil1931="+(cmd.EnvironmentVariables[C1931.Flags[0]]=="1"?"complet":cmd.EnvironmentVariables[C1931.External]=="1"?"direct":"temoin"));
                    foreach(string k in C1931.Flags)rows.Add(k+"="+cmd.EnvironmentVariables[k]);
                }
                if(test?.SupportsSends==true)rows.Add("envoi"+test.Id+"="+cmd.EnvironmentVariables[test.Dual?C1926.Requested:C1926.Switch]);
                if(test!=null && test.Choices)rows.AddRange(new[]{
                    "essai"+test.Id+"="+cmd.EnvironmentVariables["HNH_GPT_1921_VARIANT"],
                    "reconstruction"+test.Id+"="+ini.Valeur("upscaler"),
                    "limite_demandee1924="+ini.Valeur("frame_rate"),
                    "reflex_demande1924="+ini.Valeur("reflex"),
                    "filtre_demande1924="+ini.Valeur("upscaler_sharpener"),
                    "sl_prepare_vulkan"+test.Id+"="+(cmd.EnvironmentVariables[C1923.VulkanSl]??"0"),
                    "fsr_prepare_vulkan"+test.Id+"="+(cmd.EnvironmentVariables["LARP_HNH_C22_VK_FSR"]??"0")});
                if(test==MoteurTest.V1922)rows.Add("essai1922="+cmd.EnvironmentVariables["HNH_GPT_1921_VARIANT"]);
                if(test==MoteurTest.V1921)rows.Add("essai1921="+cmd.EnvironmentVariables["HNH_GPT_1921_VARIANT"]);
                if(test==MoteurTest.V1919 || MoteurTest.IsModern(test))foreach(string key in new[]{"HNH_GPT_1919_IMAGE","HNH_GPT_1919_TIMINGS","HNH_GPT_1912_INLINE_MS"})
                    rows.Add(key+"="+cmd.EnvironmentVariables[key]);
                if((test!=null && test.SharedModes))foreach(string key in new[]{"HNH_GPT_1918_VULKAN","HNH_GPT_1917_DXIL"})
                    rows.Add(key+"="+cmd.EnvironmentVariables[key]);
                if((test!=null && test.SharedModes) && cmd.EnvironmentVariables["HNH_GPT_1917_TIMES"]=="1")
                    foreach(string key in new[]{"HNH_GPT_1917_TIMES","LARP_SUBRENDER_WORKERS","LARP_THIN_THREADS","LARP_IN_WORLD_PIPELINE_WORKERS","LARP_ARENA_KEEP","LARP_HNH_VRAM","LARP_HNH_MIPS"})
                        rows.Add(key+"="+(cmd.EnvironmentVariables[key]??"default"));
                if(test==MoteurTest.V195 || test==MoteurTest.V1916 || (test!=null && test.SharedModes))rows.AddRange(new[]{
                    "owners194="+(cmd.EnvironmentVariables["HNH_GPT_194_OWNERS"]??"0"),
                    "wide195="+(cmd.EnvironmentVariables["HNH_GPT_195_WIDE"]??"0"),
                    "cold195="+(cmd.EnvironmentVariables["HNH_GPT_195_COLD_UPLOAD"]??"0"),
                    "tri195="+(cmd.EnvironmentVariables["LARP_THIN_LARGEST_FIRST"]??"0")});
                if(id!="off")rows.Add("labo="+Gpt.LabHash+"-"+String.Join("-",new[]{"LARP_ALIAS_SHARE","LARP_TEX_BLOCK_MB","LARP_CARD_HEAP_MB","LARP_ARENA_KEEP","LARP_SUBRENDER_WORKERS","LARP_PRELOAD_NO_DEPTH","LARP_HNH_TRIGGER_RAMP_MS","LARP_WAIT_PIPELINES"}.Select(k=>cmd.EnvironmentVariables[k]??"0")));
                if(standardOnly)rows.Add("c21_collecte=journal_seul");
                rows.AddRange(counters);
                if(samples>0)rows.AddRange(new[]{"ws_mean="+MiB(sum/samples),"ws_max="+MiB(maxWs),"private_max="+MiB(maxPrivate)});
                File.WriteAllLines(Path.Combine(logs,"session.ini"),rows);
                using(var err=File.OpenRead(log+".err"))
                using(var output=new FileStream(log,FileMode.Append,FileAccess.Write,FileShare.Read)) {
                    output.WriteByte(10);err.CopyTo(output);
                }
                File.Delete(log+".err");
                try {
                    string series=Path.Combine(logs,"mesure");
                    Directory.CreateDirectory(series);
                    if(gpuRows.Count>1)File.WriteAllLines(Path.Combine(series,"carte.csv"),gpuRows);
                    if(cpuRows.Count>1)File.WriteAllLines(Path.Combine(series,"processeur.csv"),cpuRows);
                    if(ramRows.Count>1)File.WriteAllLines(Path.Combine(series,"memoire.csv"),ramRows);
                }catch(IOException){}catch(UnauthorizedAccessException){}
                if((test!=null && test.SharedModes)) {
                    try {
                        var api=Presentation1918(File.ReadLines(log));
                        if(test.Dual)File.AppendAllLines(Path.Combine(logs,"session.ini"),new[]{"console_observee="+ProfilConsole.Observe(log)});
                        if(test==MoteurTest.V1929 || test==MoteurTest.V1930 || test==MoteurTest.V1931 || test==MoteurTest.V1931B || test==MoteurTest.V1931C){
                            File.AppendAllLines(Path.Combine(logs,"session.ini"),Gestion29.Analyse(File.ReadLines(log),test.Id));
                            if(test==MoteurTest.V1930)File.AppendAllLines(Path.Combine(logs,"session.ini"),new[]{"traduction_vue1930="+C1930.Observed(File.ReadLines(log))});
                            if(test==MoteurTest.V1931B)File.AppendAllLines(Path.Combine(logs,"session.ini"),new[]{"traduction_vue193102="+C1931B.Observed(File.ReadLines(log)),"architecture_vue193102="+C1931B.Seen(File.ReadLines(log))});
                            if(test==MoteurTest.V1931C)File.AppendAllLines(Path.Combine(logs,"session.ini"),new[]{"traduction_vue193103="+C1931C.Observed(File.ReadLines(log)),"architecture_vue193103="+C1931C.Seen(File.ReadLines(log))});
                if(test==MoteurTest.V1931)File.AppendAllLines(Path.Combine(logs,"session.ini"),new[]{"traduction_vue1931="+C1931.Observed(File.ReadLines(log))});
                        }else if(test==MoteurTest.V1925 || test?.SupportsSends==true){
                            string seen=C1925.Observed(File.ReadLines(log));
                            File.AppendAllLines(Path.Combine(logs,"session.ini"),new[]{"memoire_vue"+test.Id+"="+seen});
                            if(test?.SupportsSends==true)File.AppendAllLines(Path.Combine(logs,"session.ini"),new[]{"envoi_vue"+test.Id+"="+(test.Dual?C1926.Observed27(File.ReadLines(log)):C1926.Observed(File.ReadLines(log)))});
                        }
                        if(test.Choices && cmd.EnvironmentVariables["LARP_HNH_C22_VK_FSR"]=="1"){
                            var fsr=api=="vulkan-image"?C1922.Evidence(File.ReadLines(log)):"sortie-non-confirmee";
                            var sl=cmd.EnvironmentVariables[C1923.VulkanSl]=="1"?C1923.Evidence(File.ReadLines(log),api):"indisponible";
                            File.AppendAllLines(Path.Combine(logs,"session.ini"),new[]{"fsr_vulkan"+test.Id+"="+fsr,"sl_vulkan"+test.Id+"="+sl});
                        }
                        if(test==MoteurTest.V1922 && cmd.EnvironmentVariables["LARP_HNH_C22_VK_FSR"]=="1")
                            File.AppendAllText(Path.Combine(logs,"session.ini"),"fsr_vulkan1922="+C1922.Evidence(File.ReadLines(log))+Environment.NewLine);
                        File.AppendAllText(Path.Combine(logs,"session.ini"),"presentation"+test.Id+"="+api+Environment.NewLine);
                    }catch(IOException){}catch(UnauthorizedAccessException){}
                }
                if(MoteurTest.IsModern(test) && code==0) {
                    try { C21.Record(p,new IniVodka(p.Reglages),cmd.EnvironmentVariables["HNH_GPT_1918_VULKAN"]=="1"); }
                    catch(IOException){rows.Add("c21_memoire=indisponible");}
                    catch(UnauthorizedAccessException){rows.Add("c21_memoire=indisponible");}
                }
                Analyze(logs,p);
                Gpt.FermerCalcul(p,calcul,code,Path.Combine(logs,"bilan.ini"));
            } catch(Exception e) {
                try{File.WriteAllText(Path.Combine(logs,"erreur.txt"),e.Message);}catch{}
            }
            return code;
        }
    }
}
