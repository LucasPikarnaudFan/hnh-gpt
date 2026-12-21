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
// SPDX-License-Identifier: GPL-3.0-or-later
// Hors du protocole réseau. Seule l'action Rejoindre une partie R3 peut amorcer ce profil.
namespace Hnh {
    using System;
    using System.IO;
    using System.Linq;
    using System.Text;
    using System.Text.RegularExpressions;
    using System.Collections.Generic;
    using System.Threading;
    using System.Runtime.InteropServices;
    using static System.IO.Path;

    internal static class InviteLocalR3 {
        static void Exiger(bool ok){
            if(!ok)throw new InvalidDataException("Reprise invité non vérifiable. Le profil local reste intact.");
        }
        static void Local(string file){
            for(string p=GetFullPath(file);p!=null;p=GetDirectoryName(p))Gpt.Plain(p);
        }
        static string Sauves(string parent){return Combine(parent,"data",Vodka.Titre,"saves");}
        static bool Serie(string dir,string serie){
            if(!Directory.Exists(dir))return false;
            Local(dir);
            var f=Combine(dir,"serie.txt");if(!File.Exists(f)||File.Exists(Combine(dir,"repli-c21.txt")))return false;
            Gpt.Plain(f);return new FileInfo(f).Length<=8 && File.ReadAllText(f).Trim()==serie;
        }
        static string RacineDuo(VersionDuo version){return Combine(version.Base,"online",DuoFiles.Package,"sessions");}
        static bool Deja(string root,string serie){
            if(!Directory.Exists(root))return false;
            Local(root);
            string campaign=Combine(root,"campagne-"+serie);
            if(Directory.Exists(campaign)){
                Gpt.Plain(campaign);
                if(File.Exists(Combine(campaign,"invite.json"))||Directory.Exists(Combine(campaign,"invite.json")))return true;
            }
            // Un point orphelin doit rester prioritaire tant que sa série est incertaine.
            foreach(string d in Directory.EnumerateDirectories(root,"invite-*")){
                if(!Regex.IsMatch(GetFileName(d),@"\Ainvite-[a-zA-Z0-9_-]{6}\z"))continue;
                Local(d);
                var story=Sauves(d);
                if(!Directory.Exists(story))continue;
                Local(story);
                if(RepriseR3.DateMission(story)==DateTime.MinValue)continue;
                var profile=Combine(d,"profil-pc.json");
                if(File.Exists(profile)){
                    Gpt.Plain(profile);
                    if(new FileInfo(profile).Length<=65536){
                        var info=Json.Lire(File.ReadAllText(profile));
                        if(Json.Txt(info,"serie")== (serie=="X"?"S":"X"))continue;
                    }
                }
                return true;
            }
            return false;
        }
        [StructLayout(LayoutKind.Sequential)]
        struct Stat {
            internal uint attributes,ct1,ct2,at1,at2,wt1,wt2,volume,high,low,links,idx1,idx2;
        }
        [DllImport("kernel32.dll",SetLastError=true)]
        static extern bool GetFileInformationByHandle(Microsoft.Win32.SafeHandles.SafeFileHandle h,out Stat info);
        static void Copier(string from,string to){
            Gpt.Plain(from);
            using(var src=new FileStream(from,FileMode.Open,FileAccess.Read,FileShare.Read,65536,FileOptions.SequentialScan)){
                Stat st;Exiger(GetFileInformationByHandle(src.SafeFileHandle,out st)&&st.links==1);
                using(var dst=new FileStream(to,FileMode.CreateNew,FileAccess.Write,FileShare.None,65536))src.CopyTo(dst);
                Exiger(new FileInfo(to).Length==src.Length && DuoFiles.Hash(from)==DuoFiles.Hash(to));
                File.SetLastWriteTimeUtc(to,File.GetLastWriteTimeUtc(from));
            }
        }
        static SortedDictionary<string,string> Recenser(string root){
            var map=new SortedDictionary<string,string>(StringComparer.Ordinal);
            int nodes=0;long bytes=0;
            Action<string,int> walk=null;
            walk=(dir,depth)=>{
                Gpt.Plain(dir);
                foreach(var f in Directory.EnumerateFileSystemEntries(dir)){
                    Gpt.Plain(f);
                    string name=GetFileName(f);
                    Exiger(++nodes<=3072 && depth<6 && Regex.IsMatch(name,@"\A[a-zA-Z0-9._~-]{1,128}\z")
                        && !name.EndsWith(".") && !Regex.IsMatch(name,@"^(aux|con|prn|nul|lpt\d|com\d)(\.|$)",RegexOptions.IgnoreCase));
                    if(Directory.Exists(f)){
                        if(!name.EndsWith(".new",StringComparison.OrdinalIgnoreCase))walk(f,depth+1);
                        continue;
                    }
                    var fi=new FileInfo(f);
                    Exiger(Regex.IsMatch(name,@"\A(?:[0-9]+|manifest|blobs)\z")&&map.Count<2048&&
                        fi.Length<=32L*1024*1024 && (bytes+=fi.Length)<=180L*1024*1024);
                    map.Add(f.Substring(root.Length+1),DuoFiles.Hash(f));
                }
            };
            Local(root);walk(root,0);return map;
        }
        static string Id(){return Guid.NewGuid().ToString("N");}
        static bool Amorcer(string[] roots,string serie,string solo){
            var source=Sauves(solo);
            if(roots.Any(x=>Deja(x,serie))||!Directory.Exists(source))return false;
            Local(source);
            var when=RepriseR3.DateMission(source);if(when==DateTime.MinValue)return false;
            var files=Recenser(source);
            var root=roots[0];Gpt.MakeFolder(root);
            string folder="invite-"+Id().Substring(0,6),stage=Combine(root,"amorce-"+Id()),save=Sauves(stage);
            string dir=Combine(root,"campagne-"+serie);
            Gpt.MakeFolder(dir);Gpt.MakeFolder(save);
            foreach(string rel in files.Keys){
                string target=Combine(save,rel);Gpt.MakeFolder(GetDirectoryName(target));
                Copier(Combine(source,rel),target);
            }
            Exiger(files.Count>0 && RepriseR3.DateMission(save)==when && files.SequenceEqual(Recenser(save))
                && files.SequenceEqual(Recenser(source)) && Serie(solo,serie));
            // Aucun faux bilan, moteur-pret ou signal de lancement. Le relais lit son index local habituel.
            var pending=Combine(dir,"amorce-"+Id()+".tmp");
            using(var f=new FileStream(pending,FileMode.CreateNew,FileAccess.Write,FileShare.None)){
                var body=Encoding.UTF8.GetBytes("{\"version\":1,\"dir\":\""+folder+"\",\"native\":true,\"story\":true}\n");
                f.Write(body,0,body.Length);f.Flush(true);
            }
            if(roots.Any(x=>Deja(x,serie)))return false;
            Directory.Move(stage,Combine(root,folder));
            File.Move(pending,Combine(dir,"invite.json"));
            return true;
        }
        static bool Chaud(string root){return Directory.Exists(root)&&CommunR3.Historique43(root);}
        static bool Cache(string source,string target){
            if(!Chaud(source))return false;
            Local(source);
            if(Directory.Exists(target)){
                Local(target);if(Directory.EnumerateFileSystemEntries(target).Any())return false;
            }
            var parent=GetDirectoryName(target);Gpt.MakeFolder(parent);
            var tmp=Combine(parent,"chauffe-"+Id());Gpt.MakeFolder(Combine(tmp,"pipelines"));
            foreach(string name in new[]{"created-shaders.bin","created-pipelines.bin","drawn-pipelines.txt","quad-pipelines.txt"}){
                string file=Combine(source,"pipelines",name);
                if(File.Exists(file))Copier(file,Combine(tmp,"pipelines",name));
            }
            Exiger(Chaud(tmp));
            var shaders=Combine(source,"shaders");
            if(Directory.Exists(shaders)){
                Local(shaders);
                foreach(string bucket in Directory.EnumerateDirectories(shaders)){
                    string name=GetFileName(bucket);if(!Regex.IsMatch(name,@"\A[0-9a-f]{2}\z"))continue;
                    Gpt.Plain(bucket);var dest=Combine(tmp,"shaders",name);Gpt.MakeFolder(dest);
                    foreach(var f in Directory.EnumerateFiles(bucket)){
                        var leaf=GetFileName(f);
                        if(Regex.IsMatch(leaf,@"\A[0-9a-f]{62}\z"))Copier(f,Combine(dest,leaf));
                    }
                }
            }
            if(!Directory.Exists(target))Directory.Move(tmp,target);
            else{
                Local(target);if(Directory.EnumerateFileSystemEntries(target).Any())return false;
                // L’index pipelines est le dernier dossier publié. Aucune entrée existante remplacée.
                if(Directory.Exists(Combine(tmp,"shaders")))Directory.Move(Combine(tmp,"shaders"),Combine(target,"shaders"));
                Directory.Move(Combine(tmp,"pipelines"),Combine(target,"pipelines"));
                Directory.Delete(tmp,false);
            }
            return true;
        }
        internal static string Appliquer(string serie,string[] solos,string[] roots){
            Exiger(serie=="S"||serie=="X");
            var sources=solos.Where(x=>Serie(x,serie)).ToArray();
            if(sources.Length==0)return null;
            bool seed=false,cache=false;
            foreach(string solo in sources){
                if(Amorcer(roots,serie,solo)){seed=true;break;}
            }
            string dest=Combine(roots[0],"cache-"+serie);
            try{
                if(Directory.Exists(dest))Local(dest);
                if(!Directory.Exists(dest)||!Directory.EnumerateFileSystemEntries(dest).Any()){
                    var previous=Combine(roots[1],"cache-"+serie);
                    if(!Chaud(previous)){
                        foreach(string solo in sources){
                            if(Cache(Combine(solo,"cache"),dest)){cache=true;break;}
                        }
                    }
                }
            }catch(IOException){return (seed?"Reprise invité préparée. ":"")+"Cache Solo non repris. Le moteur vérifiera ses propres pipelines.";}
            catch(UnauthorizedAccessException){return (seed?"Reprise invité préparée. ":"")+"Cache Solo inaccessible. Le moteur vérifiera ses propres pipelines.";}
            return (seed?"Point local copié vers Duo invité "+serie+". ":"")+(cache?"Cache Solo repris. Les pipelines manquants restent à compiler.":"");
        }
        static string[] Candidats(string serie){
            Exiger(serie=="S"||serie=="X");
            var list=new List<string>{Combine(CommunR3.Racine,"Solo-"+serie)};
            string root=serie=="S"?Gpt.ProfileS:Gpt.Root;
            list.Add(Combine(root,"versions","1.9.43"));
            return list.ToArray();
        }
        internal static string Source(string serie){
            try{
                var all=Candidats(serie);
                foreach(var f in all){
                    if(!Serie(f,serie))continue;
                    var save=Sauves(f);if(!Directory.Exists(save))continue;
                    Local(save);var date=RepriseR3.DateMission(save);
                    if(date!=DateTime.MinValue)return "Solo "+serie+(f==all[0]?" · PC43 R3":" · PC43")+"   ·   "+date.ToString("dd/MM/yyyy à HH:mm");
                }
                return "Solo "+serie+"   ·   Aucun point de scénario compatible confirmé.";
            }catch{return "Lecture du profil Solo "+serie+" à vérifier.";}
        }
        internal static string Preparer(string serie){
            Exiger(serie=="S"||serie=="X");
            bool own;
            using(var gate=new Mutex(true,"HNH-GPT-R3-Guest-Seed",out own)){
                Exiger(own&&!LancementVodka.VodkaTourne());
                var solos=Candidats(serie);
                var roots=new[]{VersionDuo.R3,VersionDuo.Pc43,VersionDuo.Commune,VersionDuo.Precedente,VersionDuo.Compatible}
                    .Select(RacineDuo).ToArray();
                return Appliquer(serie,solos,roots);
            }
        }
    }
}
