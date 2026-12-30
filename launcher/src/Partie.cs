// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;

namespace Hnh {
    // Une partie finie, relue dans ses deux petits fichiers.
    sealed class Partie {
        internal bool EnLigne;
        internal DateTime Date;
        internal double Fps,Affiches,Bas,Minutes;
        internal int Gels;      // avec les mods : les images de plus d’un dixième de seconde, une fois dans la ville
        internal long Code;     // celui que Windows a rendu à la fin : 0, tout va bien
        internal bool Normale,Mods;
        internal string Dossier;
        static double Nombre(Dictionary<string,string> d,string cle){
            string v;double n;
            return d.TryGetValue(cle,out v)&&Double.TryParse(v,System.Globalization.NumberStyles.Float,System.Globalization.CultureInfo.InvariantCulture,out n)&&n>0&&n<100000?n:0;
        }
        // Rien si aucune partie n’est écrite là.
        internal static Partie Lire(string dossier,bool mods){
            try{
                string s=Path.Combine(dossier,"session.ini");
                if(!File.Exists(s))return null;
                var m=Gpt.Read(s);var b=Gpt.Read(Path.Combine(dossier,"bilan.ini"));
                string date,code;
                var p=new Partie{Dossier=dossier,Mods=mods,EnLigne=mods&&OnlinePartie.Est(dossier),Fps=Nombre(b,"fps"),Affiches=Nombre(b,"fps_aff"),Bas=Nombre(b,"bas"),Minutes=Nombre(b,"minutes"),Gels=mods?(int)Nombre(b,"gels100"):0};
                // « ? » : une partie avec mods dont personne n’a noté la fin. Le launcher n’en dit pas de mal.
                p.Normale=m.TryGetValue("code",out code)&&(code=="0"||mods&&code=="?");
                Int64.TryParse(code,System.Globalization.NumberStyles.Integer,System.Globalization.CultureInfo.InvariantCulture,out p.Code);
                if(!m.TryGetValue("date",out date)||!DateTime.TryParseExact(date.Trim(),new[]{"dd/MM/yyyy HH:mm","dd/MM/yyyy HH:mm:ss"},System.Globalization.CultureInfo.InvariantCulture,System.Globalization.DateTimeStyles.None,out p.Date))
                    p.Date=File.GetLastWriteTime(s);
                return p;
            }catch(IOException){return null;}catch(UnauthorizedAccessException){return null;}
        }
        // Les plus récentes d’abord.
        internal static List<Partie> Historique(string logs,int combien){
            var l=new List<Partie>();
            string h=Path.Combine(logs,"historique");
            try{
                if(!Directory.Exists(h))return l;
                foreach(string d in Directory.EnumerateDirectories(h).OrderByDescending(x=>Path.GetFileName(x),StringComparer.Ordinal).Take(combien)){
                    var p=Lire(d,false);
                    if(p!=null)l.Add(p);
                }
            }catch(IOException){}catch(UnauthorizedAccessException){}
            return l;
        }
        internal string Duree {get{
            if(Minutes<=0)return "—";
            int n=(int)Math.Round(Minutes);
            return n<1?Langue.L("moins d’une min","under a min"):n<60?n+" min":n/60+" h "+(n%60).ToString("00");
        }}
        // « 30 min de jeu, 29 FPS en moyenne, 23 dans les pires moments, 8 gels. »
        internal string Ligne {get{
            var l=new List<string>{Duree+Langue.L(" de jeu"," played")};
            if(Fps>0)l.Add(Fps.ToString("0",Langue.Culture)+Langue.L(" FPS en moyenne"," FPS on average"));
            if(Bas>0)l.Add(Bas.ToString("0",Langue.Culture)+Langue.L(" dans les pires moments"," at the worst moments"));
            if(Fps>0)l.Add(Gels==0?Langue.L("aucun gel","no freeze"):Gels+(Gels>1?Langue.L(" gels"," freezes"):Langue.L(" gel"," freeze")));
            return String.Join(", ",l)+".";
        }}
        int Jours {get{return (DateTime.Today-Date.Date).Days;}}
        // « aujourd’hui à 15:10 », « hier à 15:10 », « 28 décembre à 15:10 ».
        internal string Quand {get{
            string heure=Date.ToString("HH:mm",Langue.Culture);
            return Jours==0?Langue.L("aujourd’hui à ","today at ")+heure:Jours==1?Langue.L("hier à ","yesterday at ")+heure:
                Date.ToString(Langue.L("d MMMM 'à' HH:mm","d MMMM 'at' HH:mm"),Langue.Culture);
        }}
        bool Proche {get{return Jours==0||Jours==1;}}
        // Dans une phrase : « le 28 décembre à 15:10 », puis « du 28 décembre à 15:10 » ou « d’hier à 15:10 ».
        internal string Le {get{return (Proche?"":Langue.L("le ","on "))+Quand;}}
        internal string De {get{return Langue.L(Proche?"d’":"du ","from ")+Quand;}}
        // « d’hier à 15:10 », « d’hier » ; « du 28 décembre à 15:10 », « du 28 décembre », « du 28 déc. » : de la plus longue à la plus courte.
        internal string[] DeAuChoix {get{
            string de=Langue.L(Proche?"d’":"du ",Proche?"":"on ");
            return new[]{de+Quand}.Concat(Proche?new[]{Jours==0?Langue.L("aujourd’hui","today"):Langue.L("hier","yesterday")}.Select(j=>de+j):
                new[]{"d MMMM","d MMM"}.Select(f=>de+Date.ToString(f,Langue.Culture))).ToArray();
        }}
        internal string Verdict {get{
            double f=Math.Round(Fps);       // le même chiffre que celui qui se montre
            return f<=0?"":f>=55?Langue.L("très fluide","very smooth"):f>=40?Langue.L("fluide","smooth"):f>=30?Langue.L("correct","fair"):Langue.L("lent","slow");
        }}
        // « , avec les mods », « , avec les mods (rapide, 2K natif) » ; en deux mots dans une liste.
        internal string Avec {get{return !Mods?"":EnLigne?Langue.L(", en ligne",", online"):Langue.L(", avec les mods",", with mods");}}
        internal string Court {get{return !Mods?"":EnLigne?Langue.L("en ligne","online"):"mods";}}
        internal string Phrase {get{
            string q=Le;q=q.Substring(0,1).ToUpper(Langue.Culture)+q.Substring(1)+Avec;
            return q+(!Normale?Langue.L(" : le jeu s’est fermé tout seul.",": the game closed on its own."):
                Verdict.Length>0?Langue.L(" : jeu ",": ")+Verdict+".":".");
        }}
    }
}
