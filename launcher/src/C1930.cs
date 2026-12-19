// GPL-3.0. Local 1.9.30 RC2. The detailed clocks are reserved for the isolated bench.
using System;
using System.IO;
using System.Diagnostics;
using System.Linq;
using System.Windows;
using System.Collections.Generic;
namespace Hnh {
    internal static class C1930 {
        internal const string Build="1.9.30",Id="1930",Hash="00A21C15A1AE4FD87745FCC901CF7E7839CD293D34D7E4C5539998A16F2EA9EA";
        internal const string External="HNH_GPT_1930_RC2_EXTERNAL";
        internal static string Workspace {get{return Path.Combine(Gpt.ProfileRoot,"versions",Build);}}
        internal static bool Retired {get{return File.Exists(Path.Combine(Workspace,"repli-c21.txt"));}}
        internal static bool Is(PaquetVodka p){return p!=null && MoteurTest.For(p)==MoteurTest.V1930;}
        internal static void VerifyRoot(string root){
            if(!Chemins.Memes(root,Workspace))throw new IOException("Profil 1.9.30 incohérent.");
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
        static readonly string[] Translation={"temoin","direct"};
        static string Policy {get{return Path.Combine(Workspace,"envoi-1930.txt");}}
        static string Translate {get{return Path.Combine(Workspace,"traduction-1930.txt");}}
        internal static int Selection(){return C1925.ReadChoice(Policy,Retired,C1929.Ids);}
        internal static void Save(string v){C1925.StoreChoice(Policy,Retired,C1929.Ids,v);}
        internal static bool Direct {get{return C1925.ReadChoice(Translate,Retired,Translation)==1;}}
        internal static void SetDirect(string v){C1925.StoreChoice(Translate,Retired,Translation,v);}
        internal static void Clear(ProcessStartInfo cmd){
            var env=cmd.EnvironmentVariables;
            foreach(string k in env.Keys.Cast<string>().Where(k=>k.StartsWith("HNH_GPT_1930_",StringComparison.OrdinalIgnoreCase)).ToArray())env.Remove(k);
        }
        internal static void Apply(ProcessStartInfo cmd,bool direct){
            Clear(cmd);
            var env=cmd.EnvironmentVariables;
            env["LARP_DEFER_LISTS"]="1";
            env["LARP_THIN_TRACE_MS"]="0";
            if(!C1927.Small && Environment.ProcessorCount>=16)env["LARP_THIN_THREADS"]="8";
            env[External]=direct?"1":"0";
        }
        internal static void Configure(ProcessStartInfo cmd){
            C1929.Configure(cmd,C1929.Ids[Selection()]);
            Apply(cmd,Direct);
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
        internal void ShowRC2_1930(){
            if(C1927.Small || !MoteurTest.V1930.Available || C1930.Retired || LancementVodka.VodkaTourne())return;
            selection=MoteurTest.V1930;
            profil191=C1927.Initial(selection);
        }
        internal static FrameworkElement Traduction30(bool libre,Action<string,string> set){
            bool direct=C1930.Direct, allowed=libre && !C1930.Retired;
            var row=Ui.RangeeCentree(Ui.Txt("Traduction RC2   ",14,"Cyan",true));
            row.Children.Add(Button24("traduction-temoin","Témoin",!direct,allowed,()=>set("traduction30","temoin"),"Confie les fragments à la file habituelle."));
            row.Children.Add(Button24("traduction-direct","Direct",direct,allowed,()=>set("traduction30","direct"),"Traite certains fragments immédiatement sur le fil qui attend leur résultat."));
            return Ui.Pile(row,Ui.Note(direct?"Le fil qui attend peut traiter le dernier fragment. Effet à mesurer en jeu.":"File de traduction habituelle. Garde les mêmes réglages pour comparer."));
        }
    }
}
