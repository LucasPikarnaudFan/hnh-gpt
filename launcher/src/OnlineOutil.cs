// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Text;
using System.Web.Script.Serialization;

namespace Hnh {
    // La reponse de hnh-online.exe : « ok » et « r », ou un refus avec sa phrase.
    sealed class OnlineReponse {
        internal bool Ok;
        internal object R;
        internal string Code="";
        string fr="",en;            // en : nul pour un refus de hnh-online, que son code traduit
        // (Relu a chaque affichage : la langue a pu changer depuis.)
        internal string Texte {get{return en==null?OnlineRefus.Texte(Code,fr):Langue.L(fr,en);}}
        internal string Recu {get{return fr;}}      // tel que hnh-online l'a écrit
        internal static OnlineReponse Refus(string code,string fr,string en=null){return new OnlineReponse{Code=code,fr=fr,en=en};}
    }

    // La seule porte vers HNH Online. Le vrai : un programme du module signé. Les essais et les images : un faux en memoire.
    interface IOnline {
        bool Present{get;}
        bool Immediat{get;}                 // vrai pour le faux : pas de fil a part
        OnlineReponse Appeler(string commande,Dictionary<string,object> args);
    }

    // hnh-online.exe --dossier <racine> <commande> : un objet JSON en entree, une ligne JSON en sortie. Rien n'est lance si son empreinte n'est
    // pas celle ecrite dans ce launcher.
    sealed class OnlineProgramme : IOnline {
        const int Secondes=30, MaxReponse=4<<20;
        public bool Present {get{return OnlineFichiers.Presents;}}
        public bool Immediat {get{return false;}}
        public OnlineReponse Appeler(string commande,Dictionary<string,object> args){
            if(!Present)return OnlineReponse.Refus("absent",Online.AbsentFr,Online.AbsentEn);
            // (La commande et le dossier viennent du launcher, jamais d'un autre PC ; les valeurs du joueur passent par l'entree.)
            var depart=new ProcessStartInfo(OnlineFichiers.Programme,"--dossier \""+Online.Racine+"\" "+commande){
                UseShellExecute=false,CreateNoWindow=true,RedirectStandardInput=true,RedirectStandardOutput=true,StandardOutputEncoding=new UTF8Encoding(false)};
            depart.EnvironmentVariables["HNH_EDITION"]=Edition1170.Moi;      // la version que l'autre PC compare à la sienne
            try{
                // Relu, puis tenu ouvert jusqu'a la reponse : personne ne le change entre son controle et son depart.
                using(var tenu=OnlineFichiers.Tenir(OnlineFichiers.Programme,OnlineEmpreintes.Programme)){
                    if(tenu==null)return OnlineReponse.Refus("empreinte",OnlineFichiers.ChangeFr,OnlineFichiers.ChangeEn);
                    OnlineCatalogue.Poser(Online.Racine);
                    var r=Demander(depart,args);
                    OnlineCatalogue.Poser(Online.Racine);      // (le tout premier appel vient de creer le dossier)
                    return r;
                }
            }catch(Exception e){
                Journal.Erreur("HNH Online : "+commande,e);
                return OnlineReponse.Refus("depart","HNH Online n’a pas pu être lancé.","HNH Online could not be started.");
            }
        }
        static OnlineReponse Demander(ProcessStartInfo depart,Dictionary<string,object> args){
            using(var p=Process.Start(depart)){
                var entree=new UTF8Encoding(false).GetBytes(Online.Json(args??new Dictionary<string,object>())+"\n");
                p.StandardInput.BaseStream.Write(entree,0,entree.Length);
                p.StandardInput.Close();
                var ligne=p.StandardOutput.ReadLineAsync();
                if(!ligne.Wait(Secondes*1000)){
                    try{p.Kill();}catch(InvalidOperationException){}
                    return OnlineReponse.Refus("muet","HNH Online ne répond pas. Réessaie.","HNH Online is not answering. Try again.");
                }
                return Online.Lire(ligne.Result,MaxReponse);
            }
        }
    }

    static class Online {
        internal static IOnline Outil=new OnlineProgramme();
        // L'ordre donne au jeu, le temps d'un lancement. Nul : le jeu est le solo de toujours.
        internal static string Ordre;
        // Le seul reglage de dossier : a cote des autres donnees de HNH, jamais dans un dossier du jeu ni du solo.
        internal static string RacineEssai;
        internal static string Racine {get{return RacineEssai??Path.Combine(Chemins.DonneesDetournees?Gpt.Root:Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"HNH Online");}}
        internal static string Imports {get{return Racine+" imports";}}
        static string Reglage {get{return Path.Combine(Gpt.Root,"online.txt");}}
        internal const string AbsentFr="HNH Online n’est pas encore installé sur ce PC.", AbsentEn="HNH Online is not installed on this PC yet.";
        internal static string Absent {get{return Langue.L(AbsentFr,AbsentEn);}}

        // Onglet visible par défaut. Le réglage explicite 0 reste prioritaire.
        internal static bool Allume {
            get{
                try{return !File.Exists(Reglage)||File.ReadAllText(Reglage).Trim()=="1";}
                catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
            }
            set{Gpt.Atomic(Reglage,Encoding.ASCII.GetBytes(value?"1":"0"));}
        }

        internal static string Json(object o){return new JavaScriptSerializer{MaxJsonLength=8<<20,RecursionLimit=32}.Serialize(o);}
        // Une reponse illisible ou trop grosse est un refus, jamais une panne.
        internal static OnlineReponse Lire(string ligne,int max){
            var mauvais=OnlineReponse.Refus("illisible","La réponse de HNH Online est illisible.","The answer from HNH Online cannot be read.");
            if(String.IsNullOrEmpty(ligne)||ligne.Length>max)return mauvais;
            try{
                var o=new JavaScriptSerializer{MaxJsonLength=max,RecursionLimit=32}.DeserializeObject(ligne) as Dictionary<string,object>;
                if(o==null)return mauvais;
                if(Oui(o,"ok"))return new OnlineReponse{Ok=true,R=o.ContainsKey("r")?o["r"]:null};
                var refus=Objet(o,"refus");
                return OnlineReponse.Refus(Mot(refus,"code"),Court(Mot(refus,"texte"),300));
            }catch(Exception e){if(e is ArgumentException||e is InvalidOperationException)return mauvais;throw;}
        }

        // Lire une reponse sans jamais supposer sa forme.
        internal static Dictionary<string,object> Objet(object o){return o as Dictionary<string,object>??new Dictionary<string,object>();}
        internal static Dictionary<string,object> Objet(object o,string cle){return Objet(Valeur(o,cle));}
        internal static object Valeur(object o,string cle){var d=o as Dictionary<string,object>;object v;return d!=null&&d.TryGetValue(cle,out v)?v:null;}
        internal static string Mot(object o,string cle){var v=Valeur(o,cle);return v==null||v is IDictionary||v is Array?"":Court(Convert.ToString(v,System.Globalization.CultureInfo.InvariantCulture),400);}
        internal static bool Oui(object o,string cle){var v=Valeur(o,cle);return v is bool&&(bool)v;}
        internal static List<object> Liste(object o){
            var l=o as IEnumerable;
            return l==null||o is string||o is IDictionary?new List<object>():l.Cast<object>().Take(500).ToList();
        }
        internal static List<object> Liste(object o,string cle){return Liste(Valeur(o,cle));}
        internal static string Court(string s,int n){
            s=new string((s??"").Where(c=>!Char.IsControl(c)||c=='\n').ToArray());
            return s.Length>n?s.Substring(0,n)+"…":s;
        }
    }
}
