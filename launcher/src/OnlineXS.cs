// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
namespace Hnh {
    static class OnlineXS {
        // Le choix Online reste indépendant du profil solo et de la page Duo.
        internal static string Local {get{return Path.Combine(Chemins.DonneesDetournees?Gpt.Root:Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"HNH R8 PC");}}
        internal static string Serie {get{
            string f=Path.Combine(Local,"choix.txt");
            if(DetectionLocale.Local(f)&&File.Exists(f)&&new FileInfo(f).Length<=8){
                string s=File.ReadAllText(f).Trim();
                if(s=="X"||s=="S")return s;
            }
            return C1927.Platform;
        }}
        internal static string Foyer {get{return Path.Combine(Local,"Series-"+Serie);}}
        internal static string Base {get{return Path.Combine(Gpt.Root,"modules","r8-online",EmpreinteXS.Moteur.Substring(0,12));}}
        internal static string Bin {get{return Path.Combine(Base,"VODKA");}}
        internal static string Exe {get{return Path.Combine(Bin,"vodka.exe");}}
        internal static string Donnees {get{return Path.Combine(Foyer,"data-en-ligne");}}
        internal static string Cache {get{return Path.Combine(Foyer,"cache");}}
        static string Menu {get{return Path.Combine(Foyer,"menu-en-ligne");}}
        internal static string Ancien {get{return Gpt.Root;}}
        static string Anterieure {get{return Path.Combine(ModsGpt.Dossier,"data-en-ligne",Vodka.Titre);}}
        internal static bool RepriseOnline {get{return Serie=="X"&&Directory.Exists(Path.Combine(Anterieure,"saves"));}}
        internal static string SourceSolo {get{
            if(RepriseOnline)return Anterieure;
            string r4=Path.Combine(CommunR4.Workspace,"data",Vodka.Titre);
            return Serie=="X"&&Directory.Exists(Path.Combine(r4,"saves"))?r4:Gpt.Data(DuoSetup.Profile(Ancien,Serie));
        }}
        internal static string Jeu {
            get {
                var marqueurs=new[]{DuoSetup.Marker(Local,Serie),DuoSetup.Marker(Ancien,Serie)}.Concat(
                    new[]{"Duo-43","Duo-42","Duo-07","Duo-06","Duo-05"}.Select(n=>DuoSetup.Marker(Path.Combine(Ancien,n,"profils"),Serie)));
                foreach(string file in marqueurs) {
                    if(!DetectionLocale.Local(file)||!File.Exists(file))continue;
                    try{
                        if(new FileInfo(file).Length>4096)continue;
                        var path=File.ReadAllText(file).Trim();
                        if(DetectionLocale.JeuValide(path))
                            return Path.GetFullPath(path);
                    }catch(Exception e) when (e is IOException||e is ArgumentException||e is UnauthorizedAccessException||e is NotSupportedException){}
                }
                return "";
            }
        }
        internal static void Changer(string serie) {
            Exiger(serie=="S"||serie=="X","Profil inconnu.");
            Poser(Path.Combine(Local,"choix.txt"),Encoding.ASCII.GetBytes(serie));
        }
        [DllImport("kernel32.dll")] static extern bool IsProcessorFeaturePresent(uint n);
        static void Exiger(bool ok,string msg){if(!ok)throw new IOException(msg);}
        static void Simple(string f) {
            for(string p=Path.GetFullPath(f);p!=null;p=Path.GetDirectoryName(p))
                if(Directory.Exists(p)||File.Exists(p))Gpt.Plain(p);
        }
        static void Dossier(string f){Simple(f);Directory.CreateDirectory(f);Simple(f);}
        static void Poser(string f,byte[] content){Simple(f);Gpt.Atomic(f,content);}
        static void Verifier(string f,string hash,string dest=null) {
            Simple(f);
            using(var src=OnlineFichiers.Tenir(f,hash)) {
                Exiger(src!=null,"Fichier R8 inattendu. Clique sur Mettre à jour pour réparer les fichiers. ("+Path.GetFileName(f)+")");
                if(dest!=null)using(var ms=new MemoryStream()){src.CopyTo(ms);Poser(dest,ms.ToArray());}
            }
        }
        internal static void ControlerPaquet(bool copie) {
            Verifier(Exe,EmpreinteXS.Moteur);
            Verifier(OnlineFichiers.Programme,OnlineEmpreintes.Programme);
            var shvi=Path.Combine(Menu,"shvi");
            foreach(string ligne in PaquetPublic.Mods){
                string chemin=ligne.Substring(66);
                if(!chemin.StartsWith("menu/shvi/",StringComparison.Ordinal))continue;
                Verifier(Path.Combine(ModsGpt.Dossier,chemin),ligne.Substring(0,64),copie?Path.Combine(Menu,chemin.Substring(5)):null);
            }
            Verifier(OnlineFichiers.Bibliotheque,OnlineEmpreintes.Bibliotheque,copie?Path.Combine(shvi,"plugins","hnh_online.dll"):null);
            if(!copie)return;
            foreach(string f in Directory.EnumerateFileSystemEntries(Path.Combine(shvi,"plugins")))
                Exiger(new[]{"trainer.asi","hnh_online.dll"}.Contains(Path.GetFileName(f),StringComparer.OrdinalIgnoreCase),
                    "Le dossier des extensions Online contient un fichier supplémentaire. Déplace-le hors du profil avant de jouer.");
            Poser(Path.Combine(shvi,"trainer_autorun.txt"),new byte[0]);
            Poser(Path.Combine(shvi,"hnh_langue.txt"),Encoding.ASCII.GetBytes(Langue.L("fr","en")));
        }
        internal static string Manque() {
            try {
                if(InstallUnClic.ManqueVc(Bin)!=null)return "Installe Microsoft Visual C++ x64 puis rouvre le launcher.";
                if(!IsProcessorFeaturePresent(40))return "R8 PC demande un processeur x64 compatible AVX2.";
                if(Jeu=="")return "Choisis le jeu Xbox 1.0.2.1 pour la Series "+Serie+" avant de jouer.";
                if(!RuntimesXS.Pret(Bin))return "Clique sur « Préparer DirectX 12 » avant d’entrer.";
                ControlerPaquet(false);
                return null;
            } catch(Exception e){return e.Message;}
        }
        // Toute copie interrompue garde son nom temporaire. Pas de remplacement ni de mélange X/S.
        static void CopierArbre(string de,string vers,int profondeur,ref long reste) {
            Exiger(profondeur<12,"Dossier de sauvegarde trop profond.");
            Simple(de);Dossier(vers);
            foreach(string f in Directory.EnumerateFileSystemEntries(de)) {
                Simple(f);var dest=Path.Combine(vers,Path.GetFileName(f));
                if(Directory.Exists(f)){CopierArbre(f,dest,profondeur+1,ref reste);continue;}
                reste-=new FileInfo(f).Length;
                Exiger(reste>=0,"Taille des sauvegardes inhabituelle. La copie a été arrêtée.");
                File.Copy(f,dest,false);
                using(var a=File.OpenRead(f))using(var b=File.OpenRead(dest))using(var sha=System.Security.Cryptography.SHA256.Create())
                    Exiger(sha.ComputeHash(a).SequenceEqual(sha.ComputeHash(b)),"La progression a changé pendant sa copie.");
            }
        }
        internal static bool PeutReprendre {get{return !Directory.Exists(Donnees)&&Directory.Exists(Path.Combine(SourceSolo,"saves"));}}
        internal static void PreparerProfil(bool reprendre) {
            Dossier(Foyer);Dossier(Cache);Simple(Donnees);
            if(Directory.Exists(Donnees)) {
                var file=Path.Combine(Donnees,Vodka.Titre,"settings.ini");
                Simple(file);
                Exiger(File.Exists(file),"Le profil existe mais settings.ini manque. Aucune sauvegarde n’a été remplacée.");
                return;
            }
            string nouveau=Donnees+"-copie-"+Guid.NewGuid().ToString("N");
            var titre=Path.Combine(nouveau,Vodka.Titre);
            Dossier(titre);
            if(reprendre) {
                Exiger(PeutReprendre,"La progression solo choisie n’est plus disponible.");
                long quota=1024L*1024*1024;
                string original=SourceSolo;
                foreach(string nom in new[]{"saves","storage"}){
                    var src=Path.Combine(original,nom);
                    if(Directory.Exists(src))CopierArbre(src,Path.Combine(titre,nom),0,ref quota);
                }
            }
            C1927.InitPicture(Path.Combine(titre,"settings.ini"),Bin,(Serie=="S"));
            Exiger(File.Exists(Path.Combine(titre,"settings.ini")),"Impossible de créer les réglages.");
            Directory.Move(nouveau,Donnees);
        }

        internal static string Rendu {get{return Path.Combine(Bin,"shader-replace");}}
        internal static void InstallerRendu(){
            var assembly=typeof(OnlineXS).Assembly;
            using(var sr=new StreamReader(assembly.GetManifestResourceStream("r8.catalogue"))){
                string ligne;
                while((ligne=sr.ReadLine())!=null){
                    var nom=ligne.Substring(67);
                    Gpt.Composant(Path.Combine(Rendu,nom),ligne.Substring(0,64),()=>assembly.GetManifestResourceStream("r8.rendu."+nom));
                }
            }
        }
        internal static ProcessStartInfo Plan(string ordre,string jeu) {
            string titre=Path.Combine(jeu,DuoSetup.Bin);
            Exiger(DuoSetup.Compatible(titre),"Jeu incompatible ou introuvable.");
            var psi=new ProcessStartInfo(Exe,"run \""+titre+"\" --execute --console series-"+Serie.ToLowerInvariant()+" -- -skipToIIS"){
                WorkingDirectory=Bin,UseShellExecute=false,CreateNoWindow=true,RedirectStandardError=true,RedirectStandardOutput=true
            };
            var env=psi.EnvironmentVariables;
            foreach(string k in env.Keys.Cast<string>().ToArray())
                if(new[]{"HNH_","LARP_","SHVI_","C22_","VICTORY_","VODKA_","DXC_"}.Any(p=>k.StartsWith(p,StringComparison.OrdinalIgnoreCase)))env.Remove(k);
            using(var sr=new StreamReader(typeof(OnlineXS).Assembly.GetManifestResourceStream("r8.reglages"))) {
                string l;while((l=sr.ReadLine())!=null){int i=l.IndexOf('=');if(i>0)env[l.Substring(0,i)]=l.Substring(i+1);}
            }
            env["HNH_GPT_SERIE"]=Serie;
            env["LARP_GAME_DIR"]=jeu;
            if(Environment.GetEnvironmentVariable("HNH_ONLINE_LOCAL")=="1")env["HNH_ONLINE_LOCAL"]="1";
            string resolution=new IniVodka(Path.Combine(Donnees,Vodka.Titre,"settings.ini")).Valeur("resolution")??"";
            env["LARP_RESOLUTION"]=System.Text.RegularExpressions.Regex.IsMatch(resolution,@"^\d{3,5}x\d{3,5}$")?resolution:((Serie=="S")?"1920x1080":"2560x1440");
            env["LARP_DATA_DIR"]=Donnees;
            env["LARP_CACHE_DIR"]=Cache;
            env["LARP_HNH_MENU_MODS"]=Menu;
            env["SHVI_EXPERIMENTAL_VEHICLE"]="1";
            env["HNH_ONLINE_ORDRE"]=ordre;
            env["LARP_HNH_EN_LIGNE"]="1";
            env["LARP_MNK_BINDINGS"]=Path.Combine(Foyer,"bindings.ini");
            foreach(string k in new[]{"dlss","fsr"})if(RuntimesXS.OptionPrete(Bin,k))env["LARP_"+k.ToUpperInvariant()+"_PATH"]=Path.Combine(Bin,k);
            Dossier(Rendu);env["LARP_SHADER_REPLACE"]=Rendu;
            int n=Math.Max(2,Math.Min(8,Environment.ProcessorCount/2));
            env["LARP_SUBRENDER_WORKERS"]=env["LARP_THIN_THREADS"]=n.ToString();
            env["LARP_IN_WORLD_PIPELINE_WORKERS"]=Math.Min(4,n).ToString();
            var historique=new[]{"created-shaders.bin","created-pipelines.bin","drawn-pipelines.txt"}.All(f=>{
                var x=new FileInfo(Path.Combine(Cache,"pipelines",f));return x.Exists&&x.Length>=1024;
            });
            env["LARP_LAZY_PIPELINES"]=env["LARP_LAZY_DRAWN_REPLAY"]=historique?"1":"0";
            return psi;
        }
        static void Essai(ProcessStartInfo psi,string cmd,string attendu) {
            string ancien=psi.Arguments;
            try {
                psi.Arguments=cmd;
                using(var p=Process.Start(psi)){
                    var a=p.StandardOutput.ReadToEndAsync();var b=p.StandardError.ReadToEndAsync();
                    if(!p.WaitForExit(20000)){p.Kill();throw new IOException("Le moteur ne répond pas au contrôle.");}
                    Exiger(p.ExitCode==0&&a.Result.Trim()==attendu,"Le contrôle R8 a échoué ("+cmd+", "+p.ExitCode+"). "+b.Result.Trim().Substring(0,Math.Min(200,b.Result.Trim().Length)));
                }
            }finally{psi.Arguments=ancien;}
        }
        internal static void Essais(ProcessStartInfo psi) {
            Essai(psi,"--hnh-pc43-check","HNH PC43 policy 0");
            Essai(psi,"--hnh-solo-check","HNH 1.9.42 SOLO "+Serie+" ready");
        }
        internal static int Jouer(string ordre,bool reprendre,string serie,string jeu) {
            Exiger(serie==Serie&&jeu==Jeu&&jeu!="","Le profil a changé. Redemande la partie.");
            OnlinePartie.OrdreValide(ordre);
            Simple(ordre);
            Exiger(File.Exists(ordre)&&Path.GetFullPath(ordre).StartsWith(Path.GetFullPath(Online.Racine)+"\\",StringComparison.OrdinalIgnoreCase),"Ordre Online absent.");
            Dossier(Local);
            using(var session=new System.Threading.Mutex(false,"HNH-GPT-session")){
                bool pris;
                try{pris=session.WaitOne(0);}catch(System.Threading.AbandonedMutexException){pris=true;}
                Exiger(pris,"Une autre session est en cours.");
                try{
                    using(var verrou=File.Open(Path.Combine(Local,"jouer.verrou"),FileMode.OpenOrCreate,FileAccess.ReadWrite,FileShare.None)){
                        Exiger(!LancementVodka.VodkaTourne(),"Une partie est déjà ouverte.");
                        ControlerPaquet(true);
                        Exiger(RuntimesXS.Pret(Bin),"DirectX 12 manque ou a changé.");
                        PreparerProfil(reprendre);
                        InstallerRendu();
                        var psi=Plan(ordre,jeu);
                        using(var garde=OnlineFichiers.Tenir(Exe,EmpreinteXS.Moteur)){
                            Exiger(garde!=null,"Le moteur a changé.");
                            Essais(psi);
                            using(var log=new FileStream(Path.Combine(Foyer,"derniere-partie.log"),FileMode.Create,FileAccess.Write,FileShare.Read))
                            using(var err=new FileStream(Path.Combine(Foyer,"derniere-partie.err"),FileMode.Create,FileAccess.Write,FileShare.Read))
                            using(var p=Process.Start(psi)) {
                                var a=p.StandardOutput.BaseStream.CopyToAsync(log);var b=p.StandardError.BaseStream.CopyToAsync(err);
                                p.WaitForExit();Task.WaitAll(a,b);return p.ExitCode;
                            }
                        }
                    }
                }finally{session.ReleaseMutex();}
            }
        }
    }
}
