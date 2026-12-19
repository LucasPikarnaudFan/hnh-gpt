using System;
using System.IO;
using System.Diagnostics;
using System.Linq;
using System.Text;
using System.Windows;
using System.Windows.Automation;
namespace Hnh {
    static class C1921 {
        internal static string Workspace {get{return Path.Combine(Gpt.Root,"profils-gpt","1921");}}
        internal const string EngineHash="57B517DC6E519033D6C4D668E51DA8BDAEC887AEAE2D1185D7992303DE4D0E4B";
        internal static bool Retired {get{return File.Exists(Path.Combine(Workspace,"repli-c21.txt"));}}
        internal static readonly string[] Ids={"off","present","listes","recyclage","dxgi","tri"};
        internal static readonly string[] Labels={"Témoin","Présentation","Listes CPU","Réemploi CPU","Filtre DX12","Tri CPU"};
        internal static readonly string[] Descriptions={
            "Présentation directe et préparation habituelle. Point de comparaison pour les autres essais.",
            "En zone dense, le fil d’envoi peut présenter une image en attente. Retour au direct si l’attente se reporte.",
            "Prépare les listes de commandes avec moins d’allocations. Présentation directe.",
            "Recherche d’abord la liste réutilisable à son dernier emplacement. Présentation directe.",
            "Réutilise le format et le programme de mise à l’échelle. Présentation directe, qualité identique.",
            "Commence la traduction par les plus longues listes en attente. L’ordre d’envoi au GPU est conservé."};
        internal static readonly string[] Keys={"LARP_HNH_C21_PACING","LARP_HNH_C21_LISTES","LARP_HNH_C21_RECYCLAGE","LARP_HNH_C21_DXGI_REUSE"};
        internal static string OptionPath(bool next,bool v23=false,bool v25=false,bool v26=false,bool v27=false,bool v29=false,bool v30=false,bool v31=false,bool v31b=false,bool v31c=false){return Path.Combine(v31c?C1931C.Workspace:v31b?C1931B.Workspace:v31?C1931.Workspace:v30?C1930.Workspace:v29?C1929.Workspace:v27?C1927.Workspace:v26?C1926.Workspace:v25?C1925.Workspace:v23?C1923.Workspace:next?C1922.Workspace:Workspace,"essai-1921.txt");}
        internal static bool Disabled(bool next,bool v23,bool v25=false,bool v26=false,bool v27=false,bool v29=false,bool v30=false,bool v31=false,bool v31b=false,bool v31c=false){return v31c?C1931C.Retired:v31b?C1931B.Retired:v31?C1931.Retired:v30?C1930.Retired:v29?C1929.Retired:v27?C1927.Retired:v26?C1926.Retired:v25?C1925.Retired:v23?C1923.Retired:next?C1922.Retired:Retired;}
        internal static int Selection(bool next=false,bool v23=false,bool v25=false,bool v26=false,bool v27=false,bool v29=false,bool v30=false,bool v31=false,bool v31b=false,bool v31c=false){
            string FileName=OptionPath(next,v23,v25,v26,v27,v29,v30,v31,v31b,v31c);
            try {
                if(!File.Exists(FileName))return 0;
                var file=new FileInfo(FileName);
                if(file.Length>32 || (file.Attributes&FileAttributes.ReparsePoint)!=0)return 0;
                return Math.Max(0,Array.IndexOf(Ids,File.ReadAllText(FileName).Trim()));
            }catch(IOException){return 0;}catch(UnauthorizedAccessException){return 0;}
        }
        internal static void Save(string v,bool next=false,bool v23=false,bool v25=false,bool v26=false,bool v27=false,bool v29=false,bool v30=false,bool v31=false,bool v31b=false,bool v31c=false){
            string FileName=OptionPath(next,v23,v25,v26,v27,v29,v30,v31,v31b,v31c);
            if(!Ids.Contains(v) || Disabled(next,v23,v25,v26,v27,v29,v30,v31,v31b,v31c))throw new IOException("Essai indisponible.");
            if(File.Exists(FileName)&&(File.GetAttributes(FileName)&FileAttributes.ReparsePoint)!=0)
                throw new IOException("Lien interdit.");
            Gpt.Atomic(FileName,Encoding.ASCII.GetBytes(v+"\n"));
            if(Ids[Selection(next,v23,v25,v26,v27,v29,v30,v31,v31b,v31c)]!=v)throw new IOException("Essai non enregistré.");
        }
        // Exactly one experimental axis. Leave other rendering profiles untouched.
        internal static void Configure(ProcessStartInfo cmd,bool candidate,int mode,bool next=false,bool v23=false,bool v25=false,bool v26=false,bool v27=false,bool v29=false,bool v30=false,bool v31=false,bool v31b=false,bool v31c=false){
            var env=cmd.EnvironmentVariables;
            foreach(string k in Keys)env.Remove(k);
            env.Remove("HNH_GPT_1921_VARIANT");
            if(!candidate)return;
            int index=mode==0 && !Disabled(next,v23,v25,v26,v27,v29,v30,v31,v31b,v31c) ? Selection(next,v23,v25,v26,v27,v29,v30,v31,v31b,v31c) : 0;
            if(index==1 && env["LARP_STREAMLINE_DIR"]==null)index=0;
            env["HNH_GPT_1921_VARIANT"]=Ids[index];
            if(index==0)return;
            if(Ids[index]=="tri"){env["LARP_THIN_LARGEST_FIRST"]="1";return;}
            env[Keys[index-1]]="1";
            if(index==1){
                env.Remove("LARP_HNH_DIRECT_PRESENT");
                env["LARP_HNH_SL_PRESENT"]="1";
            }
        }
    }
    sealed partial class VuePrincipale {
        FrameworkElement Essais1921(bool libre,Action<string,string> set) {
            var row=Ui.Rangee();
            bool next=selection==MoteurTest.V1922;
            bool v23=selection==MoteurTest.V1923,v25=selection==MoteurTest.V1925,v26=selection==MoteurTest.V1926,v27=selection==MoteurTest.V1927,v29=selection==MoteurTest.V1929,v30=selection==MoteurTest.V1930,v31=selection==MoteurTest.V1931,v31b=selection==MoteurTest.V1931B,v31c=selection==MoteurTest.V1931C;
            bool allowed=profil191==0 && !C1921.Disabled(next,v23,v25,v26,v27,v29,v30,v31,v31b,v31c);
            int active=allowed?C1921.Selection(next,v23,v25,v26,v27,v29,v30,v31,v31b,v31c):0;
            if(active==1&&!Gpt.KitC21)active=0;
            for(int i=0;i<C1921.Ids.Length;i++){
                string id=C1921.Ids[i];
                var b=ChoixVersion(C1921.Labels[i],active==i,libre && allowed && (i!=1||Gpt.KitC21),()=>set("essai1921",id));
                b.ToolTip=C1921.Descriptions[i];
                AutomationProperties.SetAutomationId(b,"c21-essai-"+id);
                row.Children.Add(b);
            }
            return Ui.Pile(Ui.Note("Essai de performances   ·   DirectX 12   /   A Réactif"),row,Ui.Note(
                allowed?C1921.Descriptions[active]:"Sélectionne DirectX 12 et A Réactif pour comparer les essais. Sur ce profil, seul le témoin est actif."));
        }
    }
}
