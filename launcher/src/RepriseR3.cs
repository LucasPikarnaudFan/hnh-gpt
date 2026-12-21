// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Text;
using System.Text.RegularExpressions;
using System.Linq;
using System.Web.Script.Serialization;
using System.Collections.Generic;
namespace Hnh {
    internal static class RepriseR3 {
        static void Exiger(bool ok){if(!ok)throw new IOException("Métadonnées indisponibles.");}
        static void Plain(string p){for(string d=Path.GetFullPath(p);d!=null;d=Path.GetDirectoryName(d))Gpt.Plain(d);}
        static bool Complet(string version,string name){
            string file=Path.Combine(version,"manifest");
            if(!File.Exists(file))return false;
            Gpt.Plain(file);
            var length=new FileInfo(file).Length;
            if(length<12||length>65536)return false;
            int fields=0;
            using(var f=new BinaryReader(File.OpenRead(file))){
                while(f.BaseStream.Position<length){
                    if(length-f.BaseStream.Position<4||fields>=2050)return false;
                    uint n=f.ReadUInt32();
                    if(n>length-f.BaseStream.Position)return false;
                    if(fields++==0){if(Encoding.UTF8.GetString(f.ReadBytes((int)n))!=name)return false;}
                    else f.BaseStream.Position+=n;
                }
            }
            int count=fields-2;if(count<1)return false;
            string marker=Path.Combine(version,"blobs");
            if(File.Exists(marker)){
                Gpt.Plain(marker);
                if(new FileInfo(marker).Length!=4||BitConverter.ToUInt32(File.ReadAllBytes(marker),0)!=count)return false;
            }
            for(int i=0;i<count;i++){
                string part=Path.Combine(version,i.ToString());if(!File.Exists(part))return false;Gpt.Plain(part);
                if(!File.Exists(part)||new FileInfo(part).Length<1)return false;
            }
            return true;
        }
        static IEnumerable<string> Conteneurs(string root,int depth){
            if(depth>4)yield break;
            foreach(var sub in Directory.EnumerateDirectories(root)){
                Gpt.Plain(sub);
                var name=Path.GetFileName(sub);
                if(name.EndsWith(".new",StringComparison.OrdinalIgnoreCase))continue;
                if(Regex.IsMatch(name,@"\ASARC\d{4}~[a-f0-9]{16}\z",RegexOptions.IgnoreCase))yield return sub;
                else foreach(var child in Conteneurs(sub,depth+1))yield return child;
            }
        }
        internal static DateTime DateMission(string saves){
            DateTime last=DateTime.MinValue;
            if(!Directory.Exists(saves))return last;Plain(saves);
            foreach(string d in Conteneurs(saves,0).Take(256)){
                Gpt.Plain(d);
                string name=Path.GetFileName(d);
                if(!Regex.IsMatch(name,@"\ASARC\d{4}~[a-f0-9]{16}\z",RegexOptions.IgnoreCase))continue;
                foreach(string version in Directory.EnumerateDirectories(d)){
                    Gpt.Plain(version);
                    if(!Regex.IsMatch(Path.GetFileName(version),@"\Av[1-9]\d{0,19}\z"))continue;
                    if(!Complet(version,name.Split('~')[0]))continue;
                    var date=File.GetLastWriteTime(Path.Combine(version,"manifest"));if(date>last)last=date;
                }
            }
            return last;
        }
        internal static string Texte(string serie,string role){
            try{
                Exiger(serie=="S"||serie=="X");Exiger(role=="solo"||role=="hote"||role=="invite");
                string root=CommunR3.Racine;
                string dir=Path.Combine(root,"Solo-"+serie);
                string nom="Solo "+serie;
                if(role!="solo"){
                    nom="Duo "+serie+(role=="hote"?" · Hôte":" · Invité");
                    var sessions=Path.Combine(VersionDuo.R3.Base,"online",DuoFiles.Package,"sessions");
                    var file=Path.Combine(sessions,"campagne-"+serie,role+".json");

                    if(!File.Exists(file))return nom+"   ·   Aucune reprise indexée. Vérification du profil local au départ.";
                    Plain(file);Exiger(new FileInfo(file).Length<=300000);
                    var index=new JavaScriptSerializer{MaxJsonLength=300000,RecursionLimit=6}.Deserialize<Dictionary<string,object>>(File.ReadAllText(file));
                    Exiger(index!=null&&index.ContainsKey("dir")&&index.ContainsKey("version")&&Convert.ToInt32(index["version"])==1);
                    string name=index["dir"] as string;
                    Exiger(name!=null&&Regex.IsMatch(name,@"\A"+role+@"-[A-Za-z0-9_-]{6}\z"));
                    dir=Path.Combine(sessions,name);
                }
                var date=DateMission(Path.Combine(dir,"data",Vodka.Titre,"saves"));
                string stamp=date==DateTime.MinValue?"Aucun point de scénario confirmé":"Dernier point local le "+date.ToString("dd/MM/yyyy à HH:mm");
                return nom+"   ·   "+stamp;
            }catch{return "Reprise locale à vérifier avant de jouer · Series "+serie;}
        }
        internal static string Destination(string serie,bool duo){
            return "Nouvelles missions dans R3 "+(duo?"Duo ":"Solo ")+serie+" uniquement. Le retour à la 1.11.3 ne fusionne aucune progression.";
        }
    }
}