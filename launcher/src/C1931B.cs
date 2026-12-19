// GPL-3.0. Local 1.9.31 RC2. The detailed clocks are reserved for the isolated bench.
using System;
using System.IO;
using System.Diagnostics;
using System.Linq;
using System.Windows;
using System.Collections.Generic;
namespace Hnh {
    internal static class C1931B {
        internal const string Build="1.9.31 RC2",Id="193102",Hash="A5671D76EC2FB399B8395E8B661E510452E74A069D82E14BBB4284692486DD72";
        internal const string External="HNH_GPT_1930_RC2_EXTERNAL";
        internal static string Workspace {get{return Path.Combine(Gpt.ProfileRoot,"versions",Build);}}
        internal static bool Retired {get{return File.Exists(Path.Combine(Workspace,"repli-c21.txt"));}}
        internal static bool Is(PaquetVodka p){return p!=null && MoteurTest.For(p)==MoteurTest.V1931B;}
        internal static void VerifyRoot(string root){
            if(!Chemins.Memes(root,Workspace))throw new IOException("Profil 1.9.31 incohérent.");
            var marker=Path.Combine(root,"serie.txt");
            foreach(string item in new[]{Gpt.Root,Gpt.ProfileRoot,Path.GetDirectoryName(root),root,marker})
                if((File.GetAttributes(item)&FileAttributes.ReparsePoint)!=0)throw new IOException("Lien inattendu.");
            if(File.ReadAllText(marker).Trim()!=C1927.Platform)throw new IOException("Autre console.");
        }
        internal static bool Ready {
            get {
                try{
                    if(!Gpt.Exists(Gpt.ProfileRoot)||!Directory.Exists(Workspace))return false;
                    VerifyRoot(Workspace);return !Retired;
                }catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
            }
        }
        internal static readonly string[] Flags={"LARP_HNH_C31_PSO","LARP_HNH_C31_FINISH","LARP_HNH_C31_RAM","LARP_HNH_C31_VRAM","HNH_GPT_1931_CONSTANTS","HNH_GPT_1931_PARALLEL_READ","LARP_HNH_C32_PC","LARP_HNH_C32_SCHED","LARP_HNH_C32_PIPE","LARP_HNH_C32_VRAM","LARP_HNH_C32_UPLOAD","LARP_HNH_C32_BIND","LARP_HNH_C32_LISTS","LARP_HNH_C32_IO"};
        internal static readonly string[] Translation={"temoin","direct","pc","repli"};
        static readonly string[] Matrix={"00000000000000","00000000000000","10110111110111","10110100000000"};
        static string Policy {get{return Path.Combine(Workspace,"envoi-193102.txt");}}
        static string Translate {get{return Path.Combine(Workspace,"traduction-193102.txt");}}
        internal static int Selection(){return C1925.ReadChoice(Policy,Retired,C1929.Ids);}
        internal static void Save(string v){C1925.StoreChoice(Policy,Retired,C1929.Ids,v);}
        internal static int Mode {get{return C1925.ReadChoice(Translate,Retired,Translation);}}
        internal static void SetDirect(string v){C1925.StoreChoice(Translate,Retired,Translation,v);}
        internal static void Clear(ProcessStartInfo cmd){
            var env=cmd.EnvironmentVariables;
            foreach(string k in env.Keys.Cast<string>().Where(k=>k.StartsWith("LARP_HNH_C32_",StringComparison.OrdinalIgnoreCase)).ToArray())env.Remove(k);
        }
        internal static void Apply(ProcessStartInfo cmd,string id,int mode){
            if(mode<0 || mode>=Translation.Length)throw new IOException("Essai RC2 inconnu.");
            Clear(cmd);
            C1931.Apply(cmd,id,mode>0?1:0);
            var env=cmd.EnvironmentVariables;
            int effective=mode>=2 && env["LARP_HNH_C29_FLOW"]!="1"?1:mode;
            string bits=Matrix[effective];
            for(int i=0;i<Flags.Length;i++)env[Flags[i]]=bits[i].ToString();
        }
        internal static string Requested(ProcessStartInfo cmd){
            var e=cmd.EnvironmentVariables;
            if(e[External]!="1")return "temoin";
            if(e["LARP_HNH_C32_PC"]=="1")return "pc";
            return e["LARP_HNH_C31_RAM"]=="1"?"repli":"direct";
        }
        internal static void Configure(ProcessStartInfo cmd){Apply(cmd,C1929.Ids[Selection()],Mode);}
        internal static string Seen(IEnumerable<string> lines){
            foreach(string line in lines){
                if(!line.Contains("hnh c32 pc sched="))continue;
                if(line.Contains("sched=true pipe=true vram=true upload=false bind=true"))return "PC confirmé";
                if(line.Contains("sched=false pipe=false vram=false upload=false bind=false"))return "PC inactif";
                return "combinaison différente";
            }
            return "état non confirmé";
        }
        internal static string Observed(IEnumerable<string> lines){
            bool enabled=false;long completed=0;
            const string tag="hnh c30 external cumulative inline=";
            foreach(var line in lines){
                if(line.Contains("hnh c30 external enabled=true"))enabled=true;
                int at=line.IndexOf(tag,StringComparison.Ordinal);
                long n;
                if(at>=0 && long.TryParse(line.Substring(at+tag.Length).Trim(),out n) && n>completed)completed=n;
            }
            return !enabled?"inconnu":completed>0?completed.ToString(System.Globalization.CultureInfo.InvariantCulture):"initialise";
        }
        internal static string Summary(string request,string actual){
            if(request=="0")return "Témoin";
            if(request!="1")return "Non renseignée";
            long n;
            if(long.TryParse(actual,out n)&&n>0)return "Direct · "+n.ToString("N0")+" fragments traités";
            return actual=="initialise"?"Direct · initialisé, activité non confirmée":"Direct demandé · non vérifié";
        }
    }
    sealed partial class VuePrincipale {
        internal void ShowRC2_193102(){
            if(C1927.Small || !MoteurTest.V1931B.Available || C1931B.Retired || LancementVodka.VodkaTourne())return;
            selection=MoteurTest.V1931B;
            profil191=C1927.Initial(selection);
        }
        internal static FrameworkElement Traduction31B(bool libre,Action<string,string> set){
            int mode=C1931B.Mode;
            bool allowed=libre && !C1931B.Retired, flow=C1929.Ids[C1931B.Selection()]=="pc-flow";
            var row=Ui.RangeeCentree(Ui.Txt("Profil RC2   ",14,"Cyan",true));
            for(int j=0;j<C1931B.Translation.Length;j++){
                int k=j;
                var title=new[]{"Témoin","Direct","PC","Repli"}[k];
                var desc=new[]{"File habituelle.","Traduction directe seule.","Réveils ciblés, préparation groupée et gestion mémoire.","Mêmes réglages mémoire, sans les nouveaux traitements."}[k];
                row.Children.Add(Button24("traduction-"+C1931B.Translation[k],title,mode==k,allowed,()=>set("traduction31B",C1931B.Translation[k]),desc));
            }
            return Ui.Pile(row,Ui.Note(mode==0?"File habituelle.":mode==1?"Traduction directe seule.":!flow?"Sélectionne les quatre gestionnaires dans Flux PC. En attendant, seul le mode Direct est actif.":mode==2?"Profil PC actif. Pour mesurer les FPS réels, coupe la génération d’images.":"Repli actif. Les réglages RAM et VRAM sont conservés."));
        }
    }
}
