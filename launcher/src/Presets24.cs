using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;

namespace Hnh {
    // The launcher stores only the eight picture options. A missing option in a
    // slot is intentionally left alone when that slot is recalled.
    internal static class Presets24 {
        static readonly string[] Keys={"upscaler","upscaler_mode","upscaler_sharpening","upscaler_sharpener",
            "frame_generator","frame_generation","reflex","frame_rate"};
        static readonly UTF8Encoding Utf8=new UTF8Encoding(false,true);
        const string Absent="~"; // Allowed only in inverse edits.
        const string Invalid="Préréglage invalide ou incompatible.";
        static void Check(bool ok,string message=Invalid) {if(!ok)throw new IOException(message);}
        static string Hash(byte[] bytes) {
            using(var sha=SHA256.Create())return BitConverter.ToString(sha.ComputeHash(bytes)).Replace("-","");
        }
        static bool Choice(string key,string value) {
            if(value=="default")return Keys.Contains(key);
            switch(key){
                case "upscaler":return value=="dlss"||value=="fsr"||value=="off";
                case "upscaler_mode":return new[]{"native","quality","balanced","performance","ultra quality","ultra performance"}.Contains(value);
                case "upscaler_sharpening":
                    decimal v;
                    return value=="off" || (value.Length<=8 && decimal.TryParse(value,NumberStyles.AllowDecimalPoint,CultureInfo.InvariantCulture,out v)
                        && v>=0 && v<=1 && v*20==decimal.Truncate(v*20));
                case "upscaler_sharpener":return value=="rcas"||value=="cas";
                case "frame_generator":return C1923.Explicit(value);
                case "frame_generation":return new[]{"off","2x","3x","4x"}.Contains(value);
                case "reflex":return value=="off"||value=="on"||value=="boost";
                case "frame_rate":return new[]{"20","30","40","60"}.Contains(value);
                default:return false;
            }
        }
        static void Compatible(PaquetVodka p,IniVodka ini){
            C21.Validate(ini);
            foreach(var key in Keys){
                string value=ini.Valeur(key);
                if(value!=null)Check(Choice(key,value),"Valeur incompatible pour "+key+".");
            }
            string scale=ini.Valeur("upscaler");
            if(scale=="dlss"||scale=="fsr")Check(C1923.CanScale(p,scale),"Module de reconstruction indisponible.");
            if(ini.Valeur("ray_reconstruction")=="on")
                Check(scale=="dlss" && File.Exists(Path.Combine(p.Bin,"dlss","nvngx_dlssd.dll")),"Ray Reconstruction requiert DLSS.");
            Check(C21.Admissible(p,ini),"Combinaison incompatible. Vérifie le fournisseur, le multiplicateur, Reflex et la reconstruction.");
        }
        static void Regular(string path){
            Check((File.GetAttributes(path)&FileAttributes.ReparsePoint)==0,"Lien interdit dans le profil.");
        }
        static string Prefix(PaquetVodka p,bool vk){
            Check(C1923.Profile(p) && !p.DonneesAPart && !C1926.Suspended(MoteurTest.For(p)),"Profil privé indisponible.");
            Check(Path.GetFullPath(p.Donnees).TrimEnd('\\').Equals(MoteurTest.For(p).Root,StringComparison.OrdinalIgnoreCase));
            for(var d=new DirectoryInfo(p.Data);d!=null;d=d.Parent)Regular(d.FullName);
            Regular(p.Reglages);
            var gpu=C21.Adapter();
            Check(!String.IsNullOrEmpty(gpu) && Regex.IsMatch(gpu,@"\A[0-9A-F]{4,8}-[0-9A-F]{4,8}\z"),"Carte graphique non identifiée.");
            return Path.Combine(MoteurTest.For(p).Root,"image24-"+gpu+(vk?"-vk-":"-dxgi-"));
        }
        static string Slot(string prefix,string slot){
            Check(slot=="A"||slot=="B","Choisis A ou B.");
            return prefix+slot+".ini";
        }
        // Le rappel à annuler, un par fichier de réglages : la partie avec mods a le sien.
        static string Rappel(PaquetVodka p,string prefix){return prefix+(ImageAvecMods.Est(p)?"undo-mods.ini":"undo.ini");}
        static byte[] Read(string path,int limit=4096){
            Check(!Directory.Exists(path));
            if(!File.Exists(path))return null;
            Regular(path);
            Check(new FileInfo(path).Length<=limit);
            return File.ReadAllBytes(path);
        }
        static byte[] Settings(PaquetVodka p){
            var data=Read(p.Reglages,1024*1024);
            Check(data!=null && data.Length>0,"Réglages illisibles.");
            return data;
        }
        static IniVodka Current(PaquetVodka p){
            var ini=new IniVodka(p.Reglages);
            Check(ini.Existe && ini.Erreur.Length==0,"Réglages illisibles.");
            return ini;
        }
        // The filename binds the document to its adapter, presentation and slot.
        // Only a digest of the full INI is kept, never a copy of unlisted fields.
        static byte[] Pack(string path,Dictionary<string,string> values,string before="",string after=""){
            var body="image24="+Path.GetFileName(path)+"\n";
            if(before!="")body+="before="+before+"\nafter="+after+"\n";
            foreach(var key in Keys)if(values.ContainsKey(key))body+=key+"="+values[key]+"\n";
            return Utf8.GetBytes(body+"sha256="+Hash(Utf8.GetBytes(body))+"\n");
        }
        static Dictionary<string,string> Unpack(string path,byte[] bytes,bool undo=false){
            Check(bytes!=null,"Aucun réglage enregistré ici.");
            var lines=Utf8.GetString(bytes).Split('\n');
            Check(lines.Length>=4 && lines[0]=="image24="+Path.GetFileName(path) && lines.Last()=="");
            int end=lines.Length-2;
            Check(lines[end]=="sha256="+Hash(Utf8.GetBytes(String.Join("\n",lines.Take(end))+"\n")));
            var values=new Dictionary<string,string>();
            foreach(var line in lines.Skip(1).Take(end-1)){
                int split=line.IndexOf('=');
                Check(split>0);
                string key=line.Substring(0,split),value=line.Substring(split+1);
                Check(!values.ContainsKey(key));
                if(undo && (key=="before"||key=="after"))Check(Regex.IsMatch(value,@"\A[0-9A-F]{64}\z"));
                else Check(Keys.Contains(key) && (Choice(key,value)||(undo&&value==Absent)));
                values.Add(key,value);
            }
            Check(values.Keys.Any(k=>Keys.Contains(k)));
            if(undo)Check(values.ContainsKey("before") && values.ContainsKey("after"));
            return values;
        }
        // Replace only the value. Preserve comments, spacing, BOM and line endings.
        // Reject ambiguous keys instead of overwriting several sections.
        static byte[] Edit(byte[] original,Dictionary<string,string> changes){
            string text=Utf8.GetString(original);
            bool bom=text.StartsWith("\uFEFF",StringComparison.Ordinal);
            if(bom)text=text.Substring(1);
            var flags=RegexOptions.Multiline | RegexOptions.IgnoreCase | RegexOptions.CultureInvariant;
            foreach(var key in Keys){
                string value;
                if(!changes.TryGetValue(key,out value))continue;
                var hits=Regex.Matches(text,@"^([ \t]*"+key+@"[ \t]*=[ \t]*)([^#;\r\n]*?)([ \t]*(?:[#;][^\r\n]*)?)(\r?\n|\z)",flags);
                Check(hits.Count<=1,"Clé répétée dans les réglages. Aucun changement.");
                if(hits.Count==0){
                    var header=Regex.Match(text,@"^[ \t]*\[picture\][ \t]*(\r?\n)",flags);
                    Check(header.Success && value!=Absent);
                    text=text.Insert(header.Index+header.Length,key+" = "+value+header.Groups[1].Value);
                }else{
                    var line=hits[0];
                    var part=line.Groups[2];
                    if(value==Absent)text=text.Remove(line.Index,line.Length);
                    else text=text.Remove(part.Index,part.Length).Insert(part.Index,value);
                }
            }
            return Utf8.GetBytes((bom?"\uFEFF":"")+text);
        }
        static void Put(string path,byte[] data){
            if(File.Exists(path))Regular(path);
            if(data==null){File.Delete(path);return;}
            var tmp=path+"."+Guid.NewGuid().ToString("N")+".tmp";
            try{
                using(var f=new FileStream(tmp,FileMode.CreateNew,FileAccess.Write,FileShare.None)){
                    f.Write(data,0,data.Length);f.Flush(true);
                }
                GptUpdate.Swap(tmp,path);
            }finally{if(File.Exists(tmp))File.Delete(tmp);}
        }
        static void Locked(PaquetVodka p,bool vk,Action<string> action){
            bool own;
            using(var guard=new Mutex(true,"HNH-GPT-session",out own)){
                Check(own,"Une session est en cours.");
                try{
                    Check(!LancementVodka.VodkaTourne(),"Attends la fin de la partie.");
                    action(Prefix(p,vk));
                }catch(DecoderFallbackException){throw new IOException(Invalid);}
                catch(UnauthorizedAccessException e){throw new IOException("Accès aux préférences refusé.",e);}
                finally{guard.ReleaseMutex();}
            }
        }
        internal static void Record(PaquetVodka p,bool vk,string slot){
            Locked(p,vk,prefix=>{
                var path=Slot(prefix,slot);
                var original=Settings(p);
                var ini=Current(p);
                Compatible(p,ini);
                var values=Keys.Where(k=>ini.Valeur(k)!=null).ToDictionary(k=>k,k=>ini.Valeur(k));
                Check(values.Count>0,"Aucun réglage d’image à enregistrer.");
                Check(Edit(original,values).SequenceEqual(original));
                Check(Settings(p).SequenceEqual(original),"Réglages modifiés en parallèle.");
                Put(path,Pack(path,values));
            });
        }
        internal static void Restore(PaquetVodka p,bool vk,string slot){
            Locked(p,vk,prefix=>{
                var path=Slot(prefix,slot);
                var values=Unpack(path,Read(path));
                var original=Settings(p);
                var ini=Current(p);
                var inverse=new Dictionary<string,string>();
                foreach(var item in values){
                    string old=ini.Valeur(item.Key);
                    if(old==item.Value)continue;
                    Check(old==null||Choice(item.Key,old));
                    inverse.Add(item.Key,old??Absent);
                    ini.Poser(item.Key,item.Value);
                }
                Compatible(p,ini);
                if(inverse.Count==0)return;
                var edited=Edit(original,values);
                Check(Edit(edited,inverse).SequenceEqual(original),"Restauration non réversible.");
                var undo=Rappel(p,prefix);
                var previous=Read(undo);
                Check(Settings(p).SequenceEqual(original),"Réglages modifiés en parallèle.");
                // Commit the inverse first. If interrupted before the settings
                // swap, its after-hash prevents applying it to the old file.
                Put(undo,Pack(undo,inverse,Hash(original),Hash(edited)));
                try{Put(p.Reglages,edited);}
                catch{Put(undo,previous);throw;}
            });
        }
        static byte[] Revert(PaquetVodka p,string undo,byte[] current){
            var values=Unpack(undo,Read(undo),true);
            Check(Hash(current)==values["after"],"Les réglages ont changé depuis le rappel.");
            var original=Edit(current,values);
            Check(Hash(original)==values["before"]);
            return original;
        }
        internal static bool CanUndo(PaquetVodka p,bool vk){
            try{
                var path=Rappel(p,Prefix(p,vk));
                if(!File.Exists(path))return false;
                Revert(p,path,Settings(p));
                return true;
            }catch(Exception e) when(e is IOException || e is UnauthorizedAccessException || e is ArgumentException){return false;}
        }
        internal static void Undo(PaquetVodka p,bool vk){
            Locked(p,vk,prefix=>{
                var undo=Rappel(p,prefix);
                var current=Settings(p);
                var original=Revert(p,undo,current);
                Check(Settings(p).SequenceEqual(current),"Réglages modifiés en parallèle.");
                Put(p.Reglages,original);
                try{File.Delete(undo);}
                catch{Put(p.Reglages,current);throw;}
            });
        }
        internal static string Describe(PaquetVodka p,bool vk,string slot){
            try{
                var path=Slot(Prefix(p,vk),slot);
                var bytes=Read(path);
                if(bytes==null)return null;
                var values=Unpack(path,bytes);
                var parts=new List<string>();
                foreach(var key in Keys){
                    string v;
                    if(!values.TryGetValue(key,out v))continue;
                    if(v=="default"){parts.Add("Auto");continue;}
                    switch(key){
                        case "upscaler":parts.Add(v=="off"?"TAAU":v.ToUpperInvariant());break;
                        case "upscaler_mode":
                            parts.Add(v=="quality"?"Qualité":v=="balanced"?"Équilibré":v=="native"?"Natif":
                                v=="ultra performance"?"Ultra perf.":v=="ultra quality"?"Ultra qualité":"Performance");break;
                        case "upscaler_sharpening":parts.Add("Netteté "+(v=="off"?"0":(decimal.Parse(v,CultureInfo.InvariantCulture)*100).ToString("0",CultureInfo.InvariantCulture))+" %");break;
                        case "upscaler_sharpener":parts.Add(v.ToUpperInvariant());break;
                        case "frame_generator":parts.Add(v=="dlss"?"DLSS-G":v=="hnh"?"HNH FG":"FSR FG");break;
                        case "frame_generation":parts.Add(v=="off"?"FG coupée":"×"+v.TrimEnd('x'));break;
                        case "reflex":parts.Add("Reflex "+(v=="on"?"actif":v=="boost"?"Boost":"coupé"));break;
                        case "frame_rate":parts.Add(v+" FPS");break;
                    }
                }
                return String.Join(" · ",parts);
            }catch(Exception e) when(e is IOException || e is UnauthorizedAccessException || e is ArgumentException){return Invalid;}
        }
    }
}
