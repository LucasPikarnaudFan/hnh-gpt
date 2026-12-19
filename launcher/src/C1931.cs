// GPL-3.0. Local 1.9.31 RC1. The detailed clocks are reserved for the isolated bench.
using System;
using System.IO;
using System.Diagnostics;
using System.Linq;
using System.Windows;
using System.Collections.Generic;
namespace Hnh {
    internal static class C1931 {
        internal const string Build="1.9.31",Id="1931",Hash="484DD341BED9B8C56E902793247A80C7B2C8B25F4CCF37429E761ED42214FACA";
        internal const string External="HNH_GPT_1930_RC2_EXTERNAL";
        internal static string Workspace {get{return Path.Combine(Gpt.ProfileRoot,"versions",Build);}}
        internal static bool Retired {get{return File.Exists(Path.Combine(Workspace,"repli-c21.txt"));}}
        internal static bool Is(PaquetVodka p){return p!=null && MoteurTest.For(p)==MoteurTest.V1931;}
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
        internal static readonly string[] Flags={"LARP_HNH_C31_PSO","LARP_HNH_C31_FINISH","LARP_HNH_C31_RAM","LARP_HNH_C31_VRAM","HNH_GPT_1931_CONSTANTS","HNH_GPT_1931_PARALLEL_READ"};
        internal static readonly string[] Translation={"temoin","direct","complet"};
        static string Policy {get{return Path.Combine(Workspace,"envoi-1931.txt");}}
        static string Translate {get{return Path.Combine(Workspace,"traduction-1931.txt");}}
        internal static int Selection(){return C1925.ReadChoice(Policy,Retired,C1929.Ids);}
        internal static void Save(string v){C1925.StoreChoice(Policy,Retired,C1929.Ids,v);}
        internal static int Mode {get{return C1925.ReadChoice(Translate,Retired,Translation);}}
        internal static bool Direct {get{return Mode>0;}}
        internal static void SetDirect(string v){C1925.StoreChoice(Translate,Retired,Translation,v);}
        internal static void Clear(ProcessStartInfo cmd){
            var env=cmd.EnvironmentVariables;
            foreach(string k in env.Keys.Cast<string>().Where(k=>k.StartsWith("HNH_GPT_1931_",StringComparison.OrdinalIgnoreCase) || k.StartsWith("LARP_HNH_C31_",StringComparison.OrdinalIgnoreCase)).ToArray())env.Remove(k);
        }
        internal static void Apply(ProcessStartInfo cmd,string id,int mode){
            if(mode<0 || mode>=Translation.Length)throw new IOException("Essai RC1 inconnu.");
            Clear(cmd);
            C1929.Configure(cmd,id);
            C1930.Apply(cmd,mode>0);
            var env=cmd.EnvironmentVariables;
            env.Remove("HNH_GPT_196_HINT");
            bool active=mode==2 && env["LARP_HNH_C29_FLOW"]=="1";
            foreach(string key in Flags)env[key]=active?"1":"0";
        }
        internal static void Configure(ProcessStartInfo cmd){
            Apply(cmd,C1929.Ids[Selection()],Mode);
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
        internal void ShowRC1_1931(){
            if(C1927.Small || !MoteurTest.V1931.Available || C1931.Retired || LancementVodka.VodkaTourne())return;
            selection=MoteurTest.V1931;
            profil191=C1927.Initial(selection);
        }
        internal static FrameworkElement Traduction31(bool libre,Action<string,string> set){
            int mode=C1931.Mode;
            bool allowed=libre && !C1931.Retired, flow=C1929.Ids[C1931.Selection()]=="pc-flow";
            var row=Ui.RangeeCentree(Ui.Txt("Profil RC1   ",14,"Cyan",true));
            row.Children.Add(Button24("traduction-temoin","Témoin",mode==0,allowed,()=>set("traduction31","temoin"),"File habituelle sans les six optimisations RC1."));
            row.Children.Add(Button24("traduction-direct","Direct",mode==1,allowed,()=>set("traduction31","direct"),"Traduction directe de la RC2, sans les six optimisations RC1."));
            row.Children.Add(Button24("traduction-complet","Complet",mode==2,allowed,()=>set("traduction31","complet"),"Traduction directe et six optimisations RC1 avec les quatre gestionnaires."));
            return Ui.Pile(row,Ui.Note(mode==0?"File de traduction habituelle.":mode==1?"Traduction directe seule.":flow?"Traduction directe et six optimisations RC1. Gains à mesurer en jeu.":"Sélectionne les quatre gestionnaires dans Flux PC pour activer les six optimisations. Traduction directe seule pour le moment."));
        }
    }
}
