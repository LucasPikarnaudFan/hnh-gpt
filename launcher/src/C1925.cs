using System;
using System.IO;
using System.Diagnostics;
using System.Linq;
using System.Collections.Generic;
using System.Text;
using System.Windows;

namespace Hnh {
    internal static class C1925 {
        internal static string Workspace {get{return Path.Combine(Gpt.Root,"profils-gpt","1925");}}
        internal const string EngineHash="E22D70B57B65C59EC5036773F98B109BD57A8FB01A54E88BAF394958741714B6";
        internal const string Ledger="LARP_HNH_C21_RESIDENCE",Uploads="LARP_HNH_C25_UPLOADS",Request="HNH_GPT_1925_MEMORY";
        internal static readonly string[] Ids={"off","fifo","local","both"};
        internal static readonly string[] Labels={"Référence","Textures","Écritures","Les deux"};
        internal static readonly string[] Details={
            "Suivi et allocations d’origine. Utilise cette référence pour une comparaison sur le même moteur.",
            "Évite de reparcourir les retraits de textures déjà ordonnés. Le parcours complet reprend si l’ordre change.",
            "Garde jusqu’à quatre descriptions d’écriture en mémoire locale, puis utilise le stockage habituel si nécessaire.",
            "Suivi ordonné des retraits et stockage local des petites listes d’écriture. Les copies et la qualité d’image sont conservées."};
        internal static bool Profile(PaquetVodka p){return p!=null && MoteurTest.For(p)==MoteurTest.V1925;}
        internal static bool Retired {get{return File.Exists(Path.Combine(Workspace,"repli-c21.txt"));}}
        internal static string FileName {get{return Path.Combine(Workspace,"memoire-1925.txt");}}
        internal static int Selection(bool next=false,bool dual=false,bool v29=false,bool v30=false,bool v31=false,bool v31b=false,bool v31c=false){return ReadChoice(v31c?Path.Combine(C1931C.Workspace,"memoire-193103.txt"):v31b?Path.Combine(C1931B.Workspace,"memoire-193102.txt"):v31?Path.Combine(C1931.Workspace,"memoire-1931.txt"):v30?Path.Combine(C1930.Workspace,"memoire-1930.txt"):v29?Path.Combine(C1929.Workspace,"memoire-1929.txt"):dual?Path.Combine(C1927.Workspace,"memoire-1927.txt"):next?C1926.Memory:FileName,v31c?C1931C.Retired:v31b?C1931B.Retired:v31?C1931.Retired:v30?C1930.Retired:v29?C1929.Retired:dual?C1927.Retired:next?C1926.Retired:Retired,Ids);}
        internal static int ReadChoice(string FileName,bool Retired,string[] Ids){
            try {
                var f=new FileInfo(FileName);
                if(Retired || !f.Exists || f.Length>16 || (f.Attributes&FileAttributes.ReparsePoint)!=0)return 0;
                return Math.Max(0,Array.IndexOf(Ids,File.ReadAllText(FileName).Trim()));
            }catch(IOException){return 0;}catch(UnauthorizedAccessException){return 0;}
        }
        // Under the existing single-session mutex, on a validated private profile.
        internal static void Save(string v,bool next=false,bool dual=false,bool v29=false,bool v30=false,bool v31=false,bool v31b=false,bool v31c=false){StoreChoice(v31c?Path.Combine(C1931C.Workspace,"memoire-193103.txt"):v31b?Path.Combine(C1931B.Workspace,"memoire-193102.txt"):v31?Path.Combine(C1931.Workspace,"memoire-1931.txt"):v30?Path.Combine(C1930.Workspace,"memoire-1930.txt"):v29?Path.Combine(C1929.Workspace,"memoire-1929.txt"):dual?Path.Combine(C1927.Workspace,"memoire-1927.txt"):next?C1926.Memory:FileName,v31c?C1931C.Retired:v31b?C1931B.Retired:v31?C1931.Retired:v30?C1930.Retired:v29?C1929.Retired:dual?C1927.Retired:next?C1926.Retired:Retired,Ids,v);}
        internal static void StoreChoice(string FileName,bool Retired,string[] Ids,string v){
            if(Retired || !Ids.Contains(v))throw new IOException("Essai mémoire indisponible.");
            if(File.Exists(FileName)&&(File.GetAttributes(FileName)&FileAttributes.ReparsePoint)!=0)
                throw new IOException("Fichier de choix mémoire lié.");
            Gpt.Atomic(FileName,Encoding.ASCII.GetBytes(v+"\n"));
            if(Ids[ReadChoice(FileName,Retired,Ids)]!=v)throw new IOException("Choix mémoire non confirmé.");
        }
        internal static void Configure(ProcessStartInfo cmd,bool current,bool next=false,bool dual=false,bool v29=false,bool v30=false,bool v31=false,bool v31b=false,bool v31c=false){
            var env=cmd.EnvironmentVariables;
            env.Remove(Ledger);env.Remove(Uploads);env.Remove(Request);
            if(!current)return;
            int id=Selection(next,dual,v29,v30,v31,v31b,v31c);
            env[Request]=Ids[id];
            env[Ledger]=(id&1)!=0?"fifo":"0";
            env[Uploads]=(id&2)!=0?"1":"0";
        }
        // Confirm only the initialized paths. Do not equate initialization to a measured win.
        internal static string Observed(IEnumerable<string> lines){
            bool a=false,b=false,c=false,d=false;
            foreach(string l in lines){
                if(l.EndsWith("hnh c25 texture ledger=fifo",StringComparison.Ordinal))a=true;
                if(l.EndsWith("hnh c25 texture ledger=reference",StringComparison.Ordinal))b=true;
                if(l.EndsWith("hnh c25 upload batch=local",StringComparison.Ordinal))c=true;
                if(l.EndsWith("hnh c25 upload batch=heap",StringComparison.Ordinal))d=true;
            }
            if(a==b || c==d)return "unknown";
            return Ids[(a?1:0)+(c?2:0)];
        }
        internal static string Label(string id){
            int i=Array.IndexOf(Ids,id);return i<0?"—":Labels[i];
        }
        internal static string Summary(string request,string actual){
            string a=Label(request),b=Label(actual);
            if(b=="—")return a+" · non vérifié";
            return a==b?b+" · initialisé":a+" · initialisé "+b;
        }
    }

    sealed partial class VuePrincipale {
        internal void OpenPrivateC25(){
            if(C1925.Retired||!MoteurTest.V1925.Available){OpenPrivateC23();return;}
            selection=MoteurTest.V1925;
            profil191=1;
        }
        FrameworkElement Memoire25(bool libre,Action<string,string> set) {
            bool next=selection==MoteurTest.V1926;
            var active=C1925.Selection(next,selection==MoteurTest.V1927,selection==MoteurTest.V1929,selection==MoteurTest.V1930,selection==MoteurTest.V1931,selection==MoteurTest.V1931B,selection==MoteurTest.V1931C);
            var row=Ui.RangeeCentree(Ui.Txt("Mémoire PC   ",14,"Cyan",true));
            for(int i=0;i<C1925.Ids.Length;i++){
                string id=C1925.Ids[i];
                row.Children.Add(Button24("memoire-"+id,C1925.Labels[i],i==active,libre && !C1926.Suspended(selection),
                    ()=>set("memoire25",id),C1925.Details[i]));
            }
            row.Margin=new Thickness(0,6,0,4);
            return Ui.Pile(row,Ui.Note(C1925.Details[active]));
        }
    }
}
