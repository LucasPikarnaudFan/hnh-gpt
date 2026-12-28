using System;
using System.IO;
using System.Diagnostics;
using System.Linq;
using System.Collections.Generic;
using System.Text;
using System.Windows;

namespace Hnh {
    internal static class C1926 {
        internal static string Workspace {get{return Path.Combine(Gpt.Root,"profils-gpt","1926");}}
        internal const string EngineHash="553D77CCEF632FA9DB167C5DF7130B06B144C5BB77056F687C61F28EA082C637";
        internal const string Switch="LARP_HNH_C26_SUBMIT";
        internal static readonly string[] Ids={"off","cpu","auto"};
        internal static readonly string[] Labels={"Standard","CPU","Adaptatif"};
        internal static readonly string[] Details={
            "Préparation et envois habituels. Les choix de mémoire restent indépendants.",
            "Réduit les allocations et les calculs répétés pendant la préparation des listes.",
            "Allège la préparation. Si la file prend du retard, regroupe les deux derniers envois sur trois."};
        internal static readonly string[] Ids27=Ids.Concat(new[]{"reprise","reveil","borne"}).ToArray();
        internal static readonly string[] Labels27=Labels.Concat(new[]{"CPU · Traduction","CPU · Réveils","Adaptatif borné"}).ToArray();
        internal static readonly string[] Details27=Details.Concat(new[]{
            "CPU seul. Évite de reparcourir une file de traduction vidée quand aucune tâche du lot ne peut y revenir.",
            "CPU seul. Évite certaines notifications sans fil en attente. Conserve les contrôles de fin de travail.",
            "Adaptatif. Refuse le regroupement si des accès restent à vérifier ou si le délai atteint 2,5 ms."}).ToArray();
        internal const string Requested="HNH_GPT_1927_EXPERIMENT";
        internal static readonly string[] Flags27={"LARP_HNH_C27_DRAIN","LARP_HNH_C27_THIN_DRAIN","LARP_HNH_C27_BOUND","LARP_HNH_C27_PARTS","LARP_HNH_C27_CPU_MASK","LARP_HNH_C27_PREP","LARP_HNH_C27_PSO_WAIT","LARP_HNH_C27_THIN","LARP_HNH_C27_GROUP_LOG","LARP_HNH_C27_OWNER_FILTER","LARP_HNH_C27_VK_TIMING"};
        internal static bool Profile(PaquetVodka p){return p!=null && MoteurTest.For(p)?.SupportsSends==true;}
        internal static bool Retired {get{return File.Exists(Path.Combine(Workspace,"repli-c21.txt"));}}
        internal static string Memory {get{return Path.Combine(Workspace,"memoire-1926.txt");}}
        internal static string Policy {get{return Path.Combine(Workspace,"envoi-1926.txt");}}
        internal static bool Suspended(MoteurTest m){
            return m==MoteurTest.V1943R4?CommunR4.Retired:m==MoteurTest.V1943R3?CommunR3.Retired:m==MoteurTest.V1943?Commun43.Retired:m==MoteurTest.V1942?Commun42.Retired:m==MoteurTest.V1931C?C1931C.Retired:m==MoteurTest.V1931B?C1931B.Retired:m==MoteurTest.V1931?C1931.Retired:m==MoteurTest.V1930?C1930.Retired:m==MoteurTest.V1929?C1929.Retired:m==MoteurTest.V1927?C1927.Retired:m==MoteurTest.V1926?Retired:m==MoteurTest.V1925?C1925.Retired:C1923.Retired;
        }
        internal static int Selection(bool dual=false){return C1925.ReadChoice(dual?Path.Combine(C1927.Workspace,"envoi-1927.txt"):Policy,dual?C1927.Retired:Retired,dual?Ids27:Ids);}
        internal static void Save(string v,bool dual=false){C1925.StoreChoice(dual?Path.Combine(C1927.Workspace,"envoi-1927.txt"):Policy,dual?C1927.Retired:Retired,dual?Ids27:Ids,v);}
        internal static void Configure(ProcessStartInfo cmd,bool current,bool dual=false){
            SetProfile(cmd,current,dual,current?(dual?Ids27:Ids)[Selection(dual)]:"off");
        }
        internal static void SetProfile(ProcessStartInfo cmd,bool current,bool dual,string name){
            var env=cmd.EnvironmentVariables;
            env.Remove(Switch);env.Remove(Requested);
            foreach(string k in Flags27)env.Remove(k);
            if(!current)return;
            if(!(dual?Ids27:Ids).Contains(name)) name="off";
            if(dual)env[Requested]=name;
            env[Switch]=name=="borne"?"auto":name=="reprise"||name=="reveil"?"cpu":name;
            if(name=="reprise")env["LARP_HNH_C27_THIN_DRAIN"]="1";
            if(name=="reveil")env["LARP_HNH_C27_DRAIN"]="filtre";
            if(name=="borne")env["LARP_HNH_C27_BOUND"]="1";
        }
        internal static string Observed(IEnumerable<string> lines){
            string result=null;
            foreach(string l in lines){
                const string prefix="hnh c26 submission policy=";
                int at=l.IndexOf(prefix,StringComparison.Ordinal);
                if(at<0)continue;
                string val=l.Substring(at+prefix.Length);
                if(!Ids.Contains(val)||(result!=null && val!=result))return "unknown";
                result=val;
            }
            return result??"unknown";
        }
        internal static string Observed27(IEnumerable<string> lines){
            string actual=null,policy=null;
            foreach(string l in lines){
                const string exp="hnh c27 applied=",core="hnh c26 submission policy=";
                int a=l.IndexOf(exp,StringComparison.Ordinal),b=l.IndexOf(core,StringComparison.Ordinal);
                if(a>=0){
                    string seen=l.Substring(a+exp.Length).Trim();
                    if(!Ids27.Contains(seen)||actual!=null&&actual!=seen)return "unknown";
                    actual=seen;
                }
                if(b>=0){
                    string seen=l.Substring(b+core.Length).Trim();
                    if(!Ids.Contains(seen)||policy!=null&&policy!=seen)return "unknown";
                    policy=seen;
                }
            }
            if(actual==null||policy==null)return "unknown";
            string expected=actual=="borne"?"auto":actual=="reprise"||actual=="reveil"?"cpu":actual;
            return expected==policy?actual:"unknown";
        }
        internal static string Summary(string request,string actual){
            int i=Array.IndexOf(C1929.Ids,request),j=Array.IndexOf(C1929.Ids,actual);
            if(i<0)return "—";
            return C1929.Labels[i]+(i==j?" · initialisé":j<0?" · non vérifié":" · observé "+C1929.Labels[j]);
        }
    }

    sealed partial class VuePrincipale {
        internal void OpenPrivateC26(){
            if(C1926.Retired||!MoteurTest.V1926.Available){OpenPrivateC25();return;}
            selection=MoteurTest.V1926;
            profil191=1;
        }
        FrameworkElement Envois26(bool libre,Action<string,string> set) {
            bool v29=selection==MoteurTest.V1929;
            var active=selection==MoteurTest.V1931C?C1931C.Selection():selection==MoteurTest.V1931B?C1931B.Selection():selection==MoteurTest.V1931?C1931.Selection():selection==MoteurTest.V1930?C1930.Selection():v29?C1929.Selection():C1926.Selection(selection.Dual);
            return EnvoisPanel(selection,active,libre,set);
        }
        internal static FrameworkElement EnvoisPanel(MoteurTest selection,int active,bool libre,Action<string,string> set) {
            bool v29=selection==MoteurTest.V1929;
            var row=Ui.RangeeCentree(Ui.Txt("Envois GPU   ",14,"Cyan",true));
            for(int i=0;i<C1926.Ids.Length;i++){
                string id=C1926.Ids[i];
                row.Children.Add(Button24("envoi-"+id,C1926.Labels[i],i==active,libre && !C1926.Suspended(selection),
                    ()=>set("envoi26",id),C1926.Details[i]));
            }
            row.Margin=new Thickness(0,6,0,4);
            if(!selection.Dual)return Ui.Pile(row,Ui.Note(C1926.Details[active]));
            var options=Ui.RangeeCentree(Ui.Txt("Essais   ",14,"Cyan",true));
            for(int i=3;i<C1926.Ids27.Length;i++){
                string id=C1926.Ids27[i];
                options.Children.Add(Button24("envoi-"+id,C1926.Labels27[i],i==active,libre && !C1926.Suspended(selection),
                    ()=>set("envoi26",id),C1926.Details27[i]));
            }
            options.Margin=new Thickness(0,0,0,4);
            if(!v29 && selection!=MoteurTest.V1930 && selection!=MoteurTest.V1931 && selection!=MoteurTest.V1931B && selection!=MoteurTest.V1931C)return Ui.Pile(row,options,Ui.Note(C1926.Details27[active]));
            var pc=Ui.RangeeCentree(Ui.Txt("PC  "+selection.Build+"   ",14,"Cyan",true));
            var gestion=Ui.RangeeCentree(Ui.Txt("Gestion   ",14,"Cyan",true));
            var flux=Ui.RangeeCentree(Ui.Txt("Flux PC   ",14,"Cyan",true));
            for(int i=C1926.Ids27.Length;i<C1929.Ids.Length;i++){
                string id=C1929.Ids[i];
                (i<C1926.Ids27.Length+6?pc:i<C1926.Ids27.Length+11?gestion:flux).Children.Add(Button24("envoi-"+id,C1929.Labels[i],i==active,libre && !C1926.Suspended(selection),
                    ()=>set("envoi26",id),C1929.Tips[i]));
            }
            return Ui.Pile(row,options,pc,gestion,flux,Ui.Note((active>=C1926.Ids27.Length?"CPU seul + un essai. ":"")+C1929.Tips[active]));
        }
    }
}
