// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.IO.Compression;
using System.Text;
using System.Linq;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.Threading;
using System.Threading.Tasks;
using System.Text.RegularExpressions;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Input;
using static System.IO.Path;
namespace Hnh {
 internal static class PassifR3 {
    static string Root {get{return CommunR3.Racine;}}
    static string OldDuo {get{return VersionDuo.Pc43.Base;}}
    static string OldDuoHome {get{return VersionDuo.Pc43.Home;}}
    static string Sessions {get{return Combine(VersionDuo.R3.Base,"online",DuoFiles.Package,"sessions");}}
    static string Digest(string f){return DuoFiles.Hash(f).ToUpperInvariant();}
    static void Check(bool yes,string s){if(!yes)throw new InvalidDataException(s);}
    static void Plain(string p){for(string q=GetFullPath(p);q!=null;q=GetDirectoryName(q))Gpt.Plain(q);}
    static void CopyFile(string a,string b,bool hash){
        Gpt.Plain(a);File.Copy(a,b,false);Gpt.Plain(b);
        Check(new FileInfo(a).Length==new FileInfo(b).Length&&(!hash||Digest(a)==Digest(b)),"Copie non conforme. Le profil de référence reste intact.");
    }
    static void Clone(string a,string b,bool hash=true,bool bin=false){
        Gpt.Plain(a);Directory.CreateDirectory(b);Gpt.Plain(b);
        foreach(var f in Directory.EnumerateFileSystemEntries(a)){
            Gpt.Plain(f);string k=GetFileName(f);
            if(bin && k.EndsWith(".exe",StringComparison.OrdinalIgnoreCase))continue;
            if(Directory.Exists(f))Clone(f,Combine(b,k),hash,bin);
            else CopyFile(f,Combine(b,k),hash);
        }
    }
    static void AtomicDir(string dest,Action<string> fill){
        if(Directory.Exists(dest)){Plain(dest);return;}
        string parent=GetDirectoryName(dest);Gpt.MakeFolder(parent);
        string tmp=Combine(parent,"copie-"+Guid.NewGuid().ToString("N"));
        Gpt.MakeFolder(tmp);
        try{fill(tmp);Directory.Move(tmp,dest);}
        catch{
            // A failed copy stays private and can never be selected as a ready profile.
            throw new IOException("Copie interrompue. Vérifie l’espace libre dans "+parent+". La référence est intacte.");
        }
    }
    static void Seed(string src,string dest,bool hash=true){
        if(!Directory.Exists(src))return;
        Plain(src);AtomicDir(dest,d=>Clone(src,d,hash));
    }
    internal static void SeedDuo(){
        var v=VersionDuo.R3;
        var old=Combine(OldDuo,"online",DuoFiles.Package,"sessions");
        Seed(OldDuoHome,v.Home);
        if(Directory.Exists(old)){
            Plain(old);
            // Stocker uniquement les préférences et la reprise. Aucun échange de sauvegarde.
            AtomicDir(Sessions,tmp=>{
                foreach(string folder in Directory.EnumerateDirectories(old)){
                    string name=GetFileName(folder);
                    if(Regex.IsMatch(name,@"^campagne-[XS]$"))Clone(folder,Combine(tmp,name));
                    if(!Regex.IsMatch(name,@"^(hote|invite)-[a-zA-Z0-9_-]{6}$"))continue;
                    Gpt.Plain(folder);
                    string save=Combine(folder,"data","7952987A","saves");
                    if(!Directory.Exists(save))continue;
                    Plain(save);Clone(save,Combine(tmp,name,"data","7952987A","saves"));
                    foreach(string filename in new[]{"profil-pc.json","moteur-pret","bilan.json"}){
                        var file=Combine(folder,filename);if(File.Exists(file))CopyFile(file,Combine(tmp,name,filename),true);
                    }
                }
            });
        }
    }
    internal static void DuoCache(string serie){
        Check(serie=="S"||serie=="X","Série invalide.");
        string name="cache-"+serie;
        Seed(Combine(OldDuo,"online",DuoFiles.Package,"sessions",name),Combine(Sessions,name),true);
    }
    static string Mode(bool duo){return duo?"Duo":"Solo";}
    static string Ancien {get{return Combine(Root,"Premiere-partie");}}
    static string Report(bool duo){return Combine(Root,"Premiere-partie-"+Mode(duo));}

    // Les seules données lues ici proviennent du relais local ou du bilan embarqué.
    // Borner la profondeur avant d'appeler le lecteur JSON récursif du lanceur.
    static JsonObjet Objet(string path,long limit){
        Plain(path);
        if(new FileInfo(path).Length>limit)return null;
        try{
            var text=File.ReadAllText(path,new UTF8Encoding(false,true));
            int depth=0;
            foreach(char c in text){
                if((c=='{'||c=='[')&&++depth>32)return null;
                if((c=='}'||c==']')&&--depth<0)return null;
            }
            List<JsonMembre> keys;
            var obj=Json.LireAvecPlaces(text,out keys);
            return obj!=null&&keys.Count==obj.Count?obj:null;
        }catch(FormatException){return null;}
         catch(DecoderFallbackException){return null;}
    }
    static string Lire(string dir,string name,int limit){
        var path=Combine(dir,name);
        if(!File.Exists(path))return null;
        Plain(path);
        if(new FileInfo(path).Length>limit)return null;
        return File.ReadAllText(path,new UTF8Encoding(false,true));
    }
    static string ModeValide(string dir,bool publication){
        if(Lire(dir,"valide",5)!="R3-ok")return null;
        var text=Lire(dir,"bilan.txt",8192);
        var file=Combine(dir,"mesures.json");
        if(String.IsNullOrWhiteSpace(text)||!File.Exists(file))return null;
        var data=Objet(file,64L*1024*1024);
        var mode=Json.Champ(data,"mode") as string;
        if(mode!="Solo"&&mode!="Duo")return null;
        // Le titre seul, le profil courant et le nom du dossier ne prouvent aucun mode.
        var title=new StringReader(text).ReadLine();
        if((publication||title.StartsWith("PC43 R3",StringComparison.Ordinal)) &&
           !Regex.IsMatch(title,@"^PC43 R3\s*/\s*"+mode+@"\s*$"))return null;
        if(publication||data.Contient("analyse")||data.Contient("blocs")){
            var blocks=Json.Obj(data,"blocs");
            var zones=Json.Liste(data,"analyse");
            var play=zones==null?null:zones.FirstOrDefault(z=>Json.Txt(z,"zone")=="Jeu");
            if(blocks==null||blocks.Count==0||(Json.Entier(Json.Obj(play,"mesures"),"n")??0)<=0)return null;
            if(mode=="Duo"&&zones.Any(z=>Json.Obj(z,"paires")?.Count>0))return null;
        }
        return mode;
    }
    static string ModeAncien(){
        try{return ModeValide(Ancien,false);}
        catch(FormatException){return null;}
        catch(DecoderFallbackException){return null;}
    }
    internal static bool AProduire(bool duo){
        try{
            string dest=Report(duo);
            return !Directory.Exists(dest)&&!File.Exists(dest)&&ModeAncien()!=Mode(duo);
        }catch{return false;}
    }
    static string DateBilan(string dir){
        var file=Combine(dir,"bilan.txt");
        Plain(file);return File.GetLastWriteTime(file).ToString("dd/MM/yyyy à HH:mm");
    }
    static string Etat(bool duo,string ancien){
        string mode=Mode(duo),dir=ancien==mode?Ancien:Report(duo);
        if(!Directory.Exists(dir)&&!File.Exists(dir))return mode+"   ·   En attente d’une partie exploitable.";
        try{
            if(ancien==mode||ModeValide(dir,true)==mode)
                return mode+"   ·   "+DateBilan(dir)+Environment.NewLine+Lire(dir,"bilan.txt",8192).TrimEnd();
        }catch{}
        return mode+"   ·   Bilan indisponible. Emplacement conservé.";
    }
    internal static string Info {get{
        try{
            var ancien=ModeAncien();
            var lines=new List<string>{Etat(false,ancien),Etat(true,ancien)};
            if(ancien==null&&File.Exists(Combine(Ancien,"bilan.txt")))
                lines.Add("Ancien bilan non attribué   ·   "+DateBilan(Ancien));
            return String.Join(Environment.NewLine+Environment.NewLine,lines);
        }catch{return "Bilan indisponible.";}
    }}
    static string Temp(){
        Plain(Root);
        var path=Combine(Root,"lecture-"+Guid.NewGuid().ToString("N"));
        Gpt.MakeFolder(path);return path;
    }
    static void Nettoyer(string dir){
        if(dir==null)return;
        try{
            Plain(dir);
            foreach(string name in new[]{"bilan.pyz","signaux.txt","charge.csv","profil.txt","mesures.json","bilan.txt","valide"}){
                string f=Combine(dir,name);
                if(File.Exists(f)){Gpt.Plain(f);File.Delete(f);}
            }
            Directory.Delete(dir,false);
        }catch{}
    }
    internal static bool Publier(string temp,bool duo){
        // Ne publier que le trio complet. Le renommage sur le même volume refuse
        // un gagnant concurrent. Aucun dossier final, ancien ou incomplet, n'est déplacé.
        Plain(temp);
        if(!String.Equals(GetDirectoryName(temp),Root,StringComparison.OrdinalIgnoreCase)||
           !Regex.IsMatch(GetFileName(temp),@"\Alecture-[a-f0-9]{32}\z")||
           Directory.EnumerateFileSystemEntries(temp).Take(4).Count()!=3||
           ModeValide(temp,true)!=Mode(duo)||!AProduire(duo))return false;
        Directory.Move(temp,Report(duo));
        return true;
    }
    static bool Analyse(string dir,string temp,bool duo){
        if(!AProduire(duo))return false;
        var app=Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),@"Programs\Python\Launcher\py.exe");
        if(!File.Exists(app))app=Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows),"py.exe");
        if(!File.Exists(app))return false;
        Plain(app);Plain(dir);Plain(temp);
        var script=Combine(temp,"bilan.pyz");
        using(var file=new FileStream(script,FileMode.CreateNew,FileAccess.Write,FileShare.None))
        using(var s=typeof(PassifR3).Assembly.GetManifestResourceStream("bilan.pyz"))s.CopyTo(file);
        var ps=new ProcessStartInfo(app,"-3.12 -I -B -X utf8 \""+script+"\" \""+dir+"\" \""+temp+"\" "+(duo?"duo":"solo")){
            WorkingDirectory=temp,UseShellExecute=false,CreateNoWindow=true};
        using(var p=Process.Start(ps)){
            try{p.PriorityClass=ProcessPriorityClass.Idle;}catch(InvalidOperationException){}catch(System.ComponentModel.Win32Exception){}
            if(!p.WaitForExit(90000)){try{p.Kill();}catch{}return false;}
            if(p.ExitCode!=0)return false;
        }
        File.Delete(script);
        foreach(var name in new[]{"charge.csv","profil.txt","signaux.txt"})File.Delete(Combine(temp,name));
        return Publier(temp,duo);
    }
    static HashSet<string> previous;
    static IEnumerable<string> Played(){
       if(!Directory.Exists(Sessions))yield break;
       Plain(Sessions);
       foreach(var dir in Directory.EnumerateDirectories(Sessions)){
          if(!Regex.IsMatch(GetFileName(dir),@"^(hote|invite)-[A-Za-z0-9_-]{6}$"))continue;
          Gpt.Plain(dir);yield return dir;
       }
    }
    internal static void BeforeDuo(){
       try{previous=AProduire(true)?new HashSet<string>(Played(),StringComparer.OrdinalIgnoreCase):null;}catch{previous=null;}
    }
    internal static Task AfterDuo(bool ok){
       var prior=previous;previous=null;
       if(prior==null||!ok||!AProduire(true))return Task.CompletedTask;
       try{
           string dir=Played().Where(d=>!prior.Contains(d)).SingleOrDefault();
           if(dir==null)return Task.CompletedTask;
           Gpt.Plain(Combine(dir,"images.csv"));Gpt.Plain(Combine(dir,"pc.csv"));
           return Task.Run(()=>{
               string tmp=null;
               try{
                   var end=Objet(Combine(dir,"bilan.json"),1024*1024);
                   if(end==null||Json.Txt(end,"moteur")!="HNH-Commun-1943-PC43-R3"||
                      Json.Txt(end,"mode")!="partie"||Json.Txt(end,"resultat")!="terminé"||
                      !false.Equals(end["simulation"])||!true.Equals(end["lancementDemande"]))return;
                   tmp=Temp();if(Analyse(dir,tmp,true))tmp=null;
               }catch{}finally{Nettoyer(tmp);}
           });
       }catch{return Task.CompletedTask;}
    }
    [DllImport("user32.dll")]static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")]static extern uint GetWindowThreadProcessId(IntPtr w,out uint pid);
    internal static List<string> Collect(Process p){
                        var rows=new List<string>();
                        while(!p.WaitForExit(1000)){
                            try{
                                uint id;GetWindowThreadProcessId(GetForegroundWindow(),out id);
                                p.Refresh();
                                long us=(DateTime.UtcNow.Ticks-621355968000000000L)/10;
                                rows.Add(us+","+(id==p.Id?1:0)+","+p.WorkingSet64+","+p.PrivateMemorySize64);
                            }catch(InvalidOperationException){}catch(System.ComponentModel.Win32Exception){}
                        }
        return rows;
    }
    internal static void Finish(List<string> rows,string log,string serie,bool vk,int exit){
        if(exit!=0||rows==null||rows.Count==0||!AProduire(false))return;
        string temp=null;
        try{
            temp=Temp();
            bool quality=false,fg=false,changed=false;
            foreach(string line in File.ReadLines(log)){
                                if(line.StartsWith("settings ")&&line.Contains("options set:")){
                                    quality=new[]{"display_mode=borderless","hdr=off","upscaler=dlss","upscaler_mode=quality","frame_rate=60","reflex=on","texture_detail=full","upscaler_sharpening=0.35","ray_reconstruction=off","volumetrics_quality=medium","rt_directional_shadows=medium","rt_local_shadows=medium","rt_lod_light_shadows=off","rt_dynamic_shadows=off","motion_blur=off","depth_of_field=off"}.All(x=>line.Contains(x));
                                }
                                if(line.Contains("frame generation off at the start"))fg=true;
                                if(line.Contains("menu: ")||line.Contains("DLSS frame generation: on"))changed=true;
                            }
                            var tokens=new[]{"hnh pc frames=","hnh window frames=","hnh gpt191 intervals","times between presents over","draws/frame"};
                            using(var file=new StreamWriter(Combine(temp,"signaux.txt"),false,new UTF8Encoding(false))){
                foreach(string line in File.ReadLines(log+".err")){
                                    if(line.Length>25 && line.Length<65536 && line[4]=='-' && line.Contains("larp_gpu::host") && tokens.Any(t=>line.Contains(t)))file.WriteLine(line);
                                }
                            }
                        File.WriteAllLines(Combine(temp,"charge.csv"),rows);
                    File.WriteAllText(Combine(temp,"profil.txt"),serie+","+(vk?"1":"0")+","+(quality&&fg?"1":"0")+","+(changed?"1":"0")+","+exit);
                    if(Analyse(temp,temp,false))temp=null;
        }catch{}finally{Nettoyer(temp);}
    }
 }
}
