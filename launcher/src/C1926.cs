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
        internal static bool Profile(PaquetVodka p){return p!=null && MoteurTest.For(p)?.SupportsSends==true;}
        internal static bool Retired {get{return File.Exists(Path.Combine(Workspace,"repli-c21.txt"));}}
        internal static string Memory {get{return Path.Combine(Workspace,"memoire-1926.txt");}}
        internal static string Policy {get{return Path.Combine(Workspace,"envoi-1926.txt");}}
        internal static bool Suspended(MoteurTest m){
            return m==MoteurTest.V1927?C1927.Retired:m==MoteurTest.V1926?Retired:m==MoteurTest.V1925?C1925.Retired:C1923.Retired;
        }
        internal static int Selection(bool dual=false){return C1925.ReadChoice(dual?Path.Combine(C1927.Workspace,"envoi-1927.txt"):Policy,dual?C1927.Retired:Retired,Ids);}
        internal static void Save(string v,bool dual=false){C1925.StoreChoice(dual?Path.Combine(C1927.Workspace,"envoi-1927.txt"):Policy,dual?C1927.Retired:Retired,Ids,v);}
        internal static void Configure(ProcessStartInfo cmd,bool current,bool dual=false){
            var env=cmd.EnvironmentVariables;
            env.Remove(Switch);
            if(current)env[Switch]=Ids[Selection(dual)];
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
        internal static string Summary(string request,string actual){
            int i=Array.IndexOf(Ids,request),j=Array.IndexOf(Ids,actual);
            if(i<0)return "—";
            return Labels[i]+(i==j?" · initialisé":j<0?" · non vérifié":" · observé "+Labels[j]);
        }
    }

    sealed partial class VuePrincipale {
        internal void OpenPrivateC26(){
            if(C1926.Retired||!MoteurTest.V1926.Available){OpenPrivateC25();return;}
            selection=MoteurTest.V1926;
            profil191=1;
        }
        FrameworkElement Envois26(bool libre,Action<string,string> set) {
            var active=C1926.Selection(selection.Dual);
            var row=Ui.RangeeCentree(Ui.Txt("Envois GPU   ",14,"Cyan",true));
            for(int i=0;i<C1926.Ids.Length;i++){
                string id=C1926.Ids[i];
                row.Children.Add(Button24("envoi-"+id,C1926.Labels[i],i==active,libre && !C1926.Suspended(selection),
                    ()=>set("envoi26",id),C1926.Details[i]));
            }
            row.Margin=new Thickness(0,6,0,4);
            return Ui.Pile(row,Ui.Note(C1926.Details[active]));
        }
    }
}
