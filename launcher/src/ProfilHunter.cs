using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Globalization;
using System.Web.Script.Serialization;

namespace Hnh {
    internal sealed class ProfilHunter {
        // Point de substitution pour le banc. Aucun dossier de sauvegardes ni de cache.
        internal static string Racine = Hunter23.Root;
        internal readonly string Serie;
        internal readonly int Niveau, Duree, Touche, Api;
        internal readonly bool Hud;
        internal bool Court { get {return Niveau>=3;} }
        internal int Secondes {get{return Court?75:Durations[Duree];}}
        internal string Presentation {get{return Api==0?"dx12":"vulkan";}}
        internal string Commande {get{
            return string.Join(" ",Modes[Niveau],Secondes.ToString(CultureInfo.InvariantCulture),
                Keys[Touche].ToString(CultureInfo.InvariantCulture),Serie,Presentation);
        }}
        internal string Titre {get{
            if(Court)return Niveau==3?"A · Témoin 75 s":"B · Sondes 75 s";
            return new[]{"Léger","Complet adaptatif","Approfondi"}[Niveau]+" · "+(Secondes/60)+" min";
        }}
        static readonly string[] Modes={"leger","complet","profond","court-a","court-b"};
        static readonly int[] Durations={300,600,900,1800,3600}, Keys={117,118,119,120,0};
        internal ProfilHunter(string serie,int niveau,int duree,int touche,int api,bool hud){
            if((serie!="X"&&serie!="S") || niveau<0 || niveau>=Modes.Length || duree<0 || duree>=Durations.Length ||
                touche<0 || touche>=Keys.Length || api<0 || api>1 || (niveau==2&&duree!=0) ||
                (niveau>=3&&(duree!=0||touche!=0||!hud)))
                throw new IOException("Sélection incomplète. Choisis à nouveau ton profil de capture.");
            Serie=serie;Niveau=niveau;Duree=duree;Touche=touche;Api=api;Hud=hud;
        }
        internal static ProfilHunter Lire(string serie,string command,bool hud){
            if(!R2Contrat.Valide(command))return null;
            var parts=command.Split(' ');
            if(parts[3]!=serie)return null;
            try{
                int mode=Array.IndexOf(Modes,parts[0]);
                var v=new ProfilHunter(serie,mode,mode>=3?0:Array.IndexOf(Durations,int.Parse(parts[1],CultureInfo.InvariantCulture)),
                    Array.IndexOf(Keys,int.Parse(parts[2],CultureInfo.InvariantCulture)),parts[4]=="dx12"?0:1,hud);
                return v.Commande==command?v:null;
            }catch(IOException){return null;}
        }
        internal static string Nom(string serie){
            if(serie!="X"&&serie!="S")throw new IOException("Série inconnue.");
            return Path.Combine(Racine,"capture-r2-"+serie+".txt");
        }
        internal static ProfilHunter Charger(string serie,out ProfilHunter normal,out string message){
            normal=new ProfilHunter(serie,1,3,0,0,false);
            var first=new ProfilHunter(serie,3,0,0,0,true);
            var path=Nom(serie);
            message="";
            if(!File.Exists(path))return first;
            string[] p=Hunter23.Read(path).Split('|');
            if(p.Length==5&&p[0]=="PH1"&&(p[2]=="0"||p[2]=="1")&&(p[4]=="0"||p[4]=="1")){
                var current=Lire(serie,p[1],p[2]=="1");
                var standard=Lire(serie,p[3],p[4]=="1");
                if(current!=null&&standard!=null&&!standard.Court&&
                    (current.Court||(current.Commande==standard.Commande&&current.Hud==standard.Hud))){
                    normal=standard;return current;
                }
            }
            // Une ligne de commande seule reste lisible pour un ancien réglage explicite.
            if(p.Length==1){
                var legacy=Lire(serie,p[0],p[0].StartsWith("court-",StringComparison.Ordinal));
                if(legacy!=null){if(!legacy.Court)normal=legacy;return legacy;}
            }
            message="Ancien profil illisible. Confirme A ou choisis une autre capture avant de lancer.";
            return first;
        }
        internal void Garder(ProfilHunter normal){
            if(!Court)normal=this;
            if(normal==null||normal.Serie!=Serie||normal.Court)throw new IOException("Profil long invalide.");
            var text=string.Join("|","PH1",Commande,Hud?"1":"0",normal.Commande,normal.Hud?"1":"0");
            Gpt.Atomic(Nom(Serie),Encoding.ASCII.GetBytes(text));
            if(Hunter23.Read(Nom(Serie))!=text)throw new IOException("Sélection non conservée.");
        }
        internal bool AValide(string[] sessions){
            // Le dernier passage A demandé dans ce contexte doit être complet, sans repli sur un A antérieur.
            string a=new ProfilHunter(Serie,3,0,0,Api,true).Commande;
            string last=sessions.OrderByDescending(x=>x,StringComparer.Ordinal).FirstOrDefault(d=>
                Hunter23.Read(Path.Combine(d,"selection-r2.txt"))==a);
            if(last==null || !File.Exists(Path.Combine(last,"termine")) ||
               Hunter23.Read(Path.Combine(last,"traitement.txt"))!=a ||
               Hunter23.Read(Path.Combine(last,"resultat-r2.txt")).Split('\n')[0].Trim()!="A valide")return false;
            string ack=string.Join("|",a,R2Contrat.Version,"PC43-R2-1112","0",C23Embarque.Collector);
            if(Hunter23.Read(Path.Combine(last,"ready"))!=ack ||
               Hunter23.Read(Path.Combine(last,"moteur-r2.txt"))!=C23Embarque.Hash+" court-a "+Serie)return false;
            try{
                var json=Hunter23.Read(Path.Combine(last,@"audit\12_ANALYSE\diagnostic_court.json"));
                if(string.IsNullOrEmpty(json))return false;
                var diag=new JavaScriptSerializer().Deserialize<DiagnosticCourt>(json);
                return diag!=null&&diag.verdict!=null&&diag.verdict.valide&&diag.verdict.profil=="court-a"
                    &&diag.armed_us.HasValue&&diag.extra_total==0&&diag.trace_anomalies==0;
            }catch(ArgumentException){return false;}catch(InvalidOperationException){return false;}catch(OverflowException){return false;}
        }
        public class DiagnosticCourt {
            public Verdict verdict {get;set;}
            public long? armed_us {get;set;}
            public int? extra_total {get;set;}
            public int? trace_anomalies {get;set;}
        }
        public class Verdict {
            public string profil {get;set;}
            public bool valide {get;set;}
        }
    }
}