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
            return Profils115.Personnel?"X":C1927.Platform;
        }}
        internal static bool Personnel {get{return Profils115.PersonnelPour(Serie);}}
        internal static string Foyer {get{return Personnel?Profils115.RacineMods:Path.Combine(Local,"Series-"+Serie);}}
        internal static string BasePaquet {get{return Path.Combine(Gpt.Root,"modules","r8-online",EmpreinteXS.Moteur.Substring(0,12));}}
        internal static string ExePaquet {get{return Path.Combine(BasePaquet,"VODKA","vodka.exe");}}
        // Les profils conservent leurs données. Le moteur Online et son interface
        // restent versionnés séparément du moteur de jeu solo.
        internal static string Base {get{return BasePaquet;}}
        static string HashMoteur {get{return EmpreinteXS.Moteur;}}
        internal static string Bin {get{return Path.Combine(Base,"VODKA");}}
        internal static string Exe {get{return Path.Combine(Bin,"vodka.exe");}}
        internal static string OrigineOnline {get{return Path.Combine(Personnel?Profils115.RacineR4:Foyer,"data-en-ligne");}}
        internal static string NouvelleOnline {get{return Path.Combine(Personnel?Profils115.RacineR4:Foyer,"data-en-ligne-libre");}}
        static string ChoixTenues {get{return Path.Combine(Local,"tenues-distantes.txt");}}
        internal static bool TenuesDistantes {
            get {
                var f=ChoixTenues;
                try {
                    if(!File.Exists(f))return true;
                    Simple(f);
                    return new FileInfo(f).Length==1&&File.ReadAllText(f)=="1";
                }catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
            }
            set {Dossier(Local);Poser(ChoixTenues,Encoding.ASCII.GetBytes(value?"1":"0"));}
        }
        static string ChoixPassants {get{return Path.Combine(Local,"comparaison-passants.txt");}}
        internal static bool PassantsProches {
            get {
                var f=ChoixPassants;
                try {
                    if(!File.Exists(f))return false;
                    Simple(f);
                    return new FileInfo(f).Length==1&&File.ReadAllText(f)=="1";
                }catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
            }
            set {Dossier(Local);Poser(ChoixPassants,Encoding.ASCII.GetBytes(value?"1":"0"));}
        }
        static string ChoixPassation {get{return Path.Combine(Local,"passation-online.txt");}}
        internal static bool Passation {
            get {
                var f=ChoixPassation;
                try {
                    if(!File.Exists(f))return true;
                    Simple(f);
                    return new FileInfo(f).Length==1&&File.ReadAllText(f)=="1";
                }catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
            }
            set {Dossier(Local);Poser(ChoixPassation,Encoding.ASCII.GetBytes(value?"1":"0"));}
        }
        static string ChoixProgression {get{return Path.Combine(Local,"profil-online-"+Serie+".txt");}}
        internal static bool Libre {
            get {
                var f=ChoixProgression;
                if(!File.Exists(f))return !Directory.Exists(OrigineOnline);
                Simple(f);
                if(new FileInfo(f).Length>12)throw new IOException("Sélection Online invalide.");
                string valeur=File.ReadAllText(f).Trim();
                if(valeur!="libre"&&valeur!="initial")throw new IOException("Sélection Online inconnue.");
                return valeur=="libre";
            }
        }
        internal static string Donnees {get{return Libre?NouvelleOnline:OrigineOnline;}}
        internal static void SelectionnerProgression(bool libre){
            Dossier(Local);
            var verrou=Path.Combine(Local,"jouer.verrou");Simple(verrou);
            using(File.Open(verrou,FileMode.OpenOrCreate,FileAccess.ReadWrite,FileShare.None)){
                if(LancementVodka.VodkaTourne())throw new IOException("Ferme la partie avant de changer de sauvegarde.");
                if(!libre&&!Directory.Exists(OrigineOnline))throw new IOException("Progression initiale absente.");
                Poser(ChoixProgression,Encoding.ASCII.GetBytes(libre?"libre":"initial"));
            }
        }
        internal static string Cache {get{return Personnel?Profils115.CacheMods:Path.Combine(Foyer,"cache");}}
        internal static string Menu {get{return Path.Combine(Foyer,"menu-en-ligne-1170");}}
        internal static string Ancien {get{return Gpt.Root;}}
        static string Anterieure {get{return Path.Combine(KitMods.Racine,"data-en-ligne",Vodka.Titre);}}
        static bool Sauvegarde(string titre){var p=Path.Combine(titre,"saves");return DetectionLocale.Local(p)&&Directory.Exists(p);}
        internal static bool RepriseOnline {get{return Serie=="X"&&Sauvegarde(Anterieure);}}
        internal static string SourceSolo {get{
            if(RepriseOnline)return Anterieure;
            string s=Serie;
            return Profils115.Solos(s).Select(d=>Path.Combine(d,Vodka.Titre)).FirstOrDefault(Sauvegarde)
                ??Gpt.Data(DuoSetup.Profile(Ancien,s));
        }}
        internal static string Jeu {
            get {
                string s=Serie;
                string explicite=DuoSetup.Marker(Local,s);
                var marqueurs=new[]{explicite,DuoSetup.Marker(Ancien,s)}.Concat(
                    new[]{"Duo-43","Duo-42","Duo-07","Duo-06","Duo-05"}.Select(n=>DuoSetup.Marker(Path.Combine(Ancien,n,"profils"),s)));
                foreach(string file in marqueurs) {
                    if(!File.Exists(file))continue;
                    if(!DetectionLocale.Local(file)){if(file==explicite)return "";continue;}
                    try{
                        if(new FileInfo(file).Length>4096){if(file==explicite)return "";continue;}
                        var path=File.ReadAllText(file).Trim();
                        if(DetectionLocale.JeuValide(path))
                            return Path.GetFullPath(path);
                    }catch(Exception e) when (e is IOException||e is ArgumentException||e is UnauthorizedAccessException||e is NotSupportedException){}
                    if(file==explicite)return "";
                }
                return "";
            }
        }
        internal static void Changer(string serie) {
            Exiger(serie=="S"||serie=="X","Profil inconnu.");
            Dossier(Local);
            string f=Path.Combine(Local,"jouer.verrou");Simple(f);
            using(File.Open(f,FileMode.OpenOrCreate,FileAccess.ReadWrite,FileShare.None))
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
            Verifier(Exe,HashMoteur);
            Verifier(OnlineFichiers.Programme,OnlineEmpreintes.Programme);
            var shvi=Path.Combine(Menu,"shvi");
            foreach(string ligne in PaquetPublic.Mods){
                string chemin=ligne.Substring(66);
                if(!chemin.StartsWith("menu/shvi/",StringComparison.Ordinal))continue;
                Verifier(Path.Combine(KitMods.KitOnline,chemin),ligne.Substring(0,64),copie?Path.Combine(Menu,chemin.Substring(5)):null);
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
        // Toute copie se fait sous un nom temporaire. Pas de remplacement ni de mélange X/S.
        static void CopierArbre(string de,string vers,int profondeur,ref long reste) {
            Exiger(profondeur<12,"Dossier de sauvegarde trop profond.");
            Simple(de);Dossier(vers);
            foreach(string f in Directory.EnumerateFileSystemEntries(de)) {
                if(profondeur==1&&Path.GetFileName(f)=="minidumps")continue;     // les vidages du moteur ne sont pas la progression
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
        // La toute première fois en ligne : sans copie, la partie commence au prologue, loin des autres. Une « nouvelle partie séparée », elle, est voulue neuve.
        internal static bool RepriseDOffice {get{return PeutReprendre&&!Directory.Exists(OrigineOnline);}}
        // Disque plein, fichier tenu : une copie coupée s'enlève, sinon chaque nouvel essai remplit encore le disque.
        static void Enlever(string coupee){
            try{if(Directory.Exists(coupee))Directory.Delete(coupee,true);}catch(IOException){}catch(UnauthorizedAccessException){}
        }
        internal static void PreparerProfil(bool reprendre) {
            Dossier(Foyer);Dossier(Cache);Simple(Donnees);
            if(Directory.Exists(Donnees)) {
                var file=Path.Combine(Donnees,Vodka.Titre,"settings.ini");
                Simple(file);
                Exiger(File.Exists(file),"Le profil existe mais settings.ini manque. Aucune sauvegarde n’a été remplacée.");
                return;
            }
            string nouveau=Donnees+"-copie-"+Guid.NewGuid().ToString("N");
            try{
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
                var configuration=Path.Combine(titre,"settings.ini");
                var avant=Path.Combine(OrigineOnline,Vodka.Titre,"settings.ini");
                if(Libre&&DetectionLocale.Local(avant)&&File.Exists(avant)&&new FileInfo(avant).Length<=1048576)
                    File.Copy(avant,configuration,false);
                else C1927.InitPicture(configuration,Bin,(Serie=="S"));
                Exiger(File.Exists(Path.Combine(titre,"settings.ini")),"Impossible de créer les réglages.");
                Directory.Move(nouveau,Donnees);
            }catch{Enlever(nouveau);throw;}
        }

        static string RenduPaquet {get{return Path.Combine(BasePaquet,"VODKA","shader-replace");}}
        internal static string Rendu {get{
            string existant=Path.Combine(Profils115.RacineR4,"VODKA","shader-replace");
            return Personnel&&DetectionLocale.Local(existant)?existant:RenduPaquet;
        }}
        internal static void InstallerRendu(){if(!Personnel||Rendu==RenduPaquet)InstallerRenduPaquet();}
        internal static void InstallerRenduPaquet(){
            var assembly=typeof(OnlineXS).Assembly;
            using(var sr=new StreamReader(assembly.GetManifestResourceStream("r8.catalogue"))){
                string ligne;
                while((ligne=sr.ReadLine())!=null){
                    var nom=ligne.Substring(67);
                    Gpt.Composant(Path.Combine(RenduPaquet,nom),ligne.Substring(0,64),()=>assembly.GetManifestResourceStream("r8.rendu."+nom));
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
            env["HNH_ONLINE_RACINE"]=Online.Racine;     // le HNH Club dans le jeu : la bibliothèque y retrouve les amis, même hors d'une partie
            env["HNH_ONLINE_STABILITE"]="1";
            env["HNH_PASSATION"]=Passation?"1":"0";
            env["HNH_PASSANTS_PROCHES"]=PassantsProches?"1":"0";
            env["HNH_STYLE_REPLIQUES"]=TenuesDistantes?"1":"0";
            Prudence1160.Poser(env,null);
            Profils115.Code(env);
            Designer1151.Configurer(env);
            env["LARP_HNH_EN_LIGNE"]="1";
            env["LARP_MNK_BINDINGS"]=Path.Combine(Personnel?Path.Combine(Profils115.RacineMods,"VODKA"):Foyer,"bindings.ini");
            if(Personnel){
                Profils115.ReglagesX(env,null);
                ChoixCommandes.Poser(env,ModsGpt.Paquet);
            }
            RuntimesXS.GenerationOnline(env);
            if(env["LARP_STREAMLINE_DIR"]==null&&File.Exists(Path.Combine(Bin,"streamline","sl.interposer.dll")))
                throw new IOException("Module Streamline non vérifié près du moteur R8. Déplace ce dossier avant de lancer la partie.");
            foreach(string k in new[]{"dlss","fsr"})if(RuntimesXS.OptionPrete(Bin,k))env["LARP_"+k.ToUpperInvariant()+"_PATH"]=Path.Combine(Bin,k);
            Dossier(Rendu);env["LARP_SHADER_REPLACE"]=Rendu;
            int n=Math.Max(2,Math.Min(8,Environment.ProcessorCount/2));
            env["LARP_SUBRENDER_WORKERS"]=env["LARP_THIN_THREADS"]=n.ToString();
            env["LARP_IN_WORLD_PIPELINE_WORKERS"]=Math.Min(4,n).ToString();
            // Un arrêt brutal laisse son vidage (environ 5 Mo, cinq gardés) à côté des données en ligne. Il ne quitte jamais ce PC et n’entre dans aucun bilan.
            env["LARP_MINIDUMP"]="1";
            Images1161.Poser(env);
            // Le moteur compte ce qui se voit à l'image (« hnh_image1170 »), pour le bilan. Et il garde le débruiteur quand la caméra saute : sans lui, l'image qui suit
            // est pleine de grain. Relu deux fois, jamais vu en jeu : « 0 » remet comme avant, sans refaire le moteur.
            env["LARP_HNH_ARTEFACTS"]="1";
            env["LARP_HNH_COUPURE"]="1";
            return psi;
        }
        internal static string SauverAvantPartie(string serie) {
            Exiger(serie==Serie,"Le profil Online a changé.");
            string source=Donnees;
            string racine=Path.Combine(Foyer,"parties");
            Dossier(racine);
            string id=DateTime.Now.ToString("yyyyMMdd-HHmmss",System.Globalization.CultureInfo.InvariantCulture);
            string dossier=Path.Combine(racine,id+"-mods");
            if(Directory.Exists(dossier))dossier=Path.Combine(racine,id+"-"+Guid.NewGuid().ToString("N")+"-mods");
            string provisoire=Path.Combine(racine,"copie-"+Guid.NewGuid().ToString("N"));
            long quota=1024L*1024*1024;
            try{
                CopierArbre(source,Path.Combine(provisoire,"avant"),0,ref quota);
                Exiger(serie==Serie&&source==Donnees,"La progression Online a changé.");
                Poser(Path.Combine(provisoire,"env-depart.txt"),Encoding.UTF8.GetBytes("LARP_DATA_DIR="+source+"\r\nHNH_GPT_SERIE="+serie+"\r\n"));
                Directory.Move(provisoire,dossier);
            }catch{Enlever(provisoire);throw;}
            return dossier;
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
        // Ce que chaque départ écrit dans son propre dossier, relance comprise.
        static void Destiner(ProcessStartInfo psi,string partie) {
            var env=psi.EnvironmentVariables;
            if(Personnel)Profils115.ReglagesX(env,partie);
            // Les ouvriers ajoutés au calcul du jeu tournaient dans les deux parties arrêtées au relevé des contacts (31 décembre). Ils ne
            // rapportent que 0,12 ms par image : coupés en ligne, laissés au solo.
            env["LARP_HNH_RENFORTS"]="0";
            env["LARP_HNH_LATENCE"]="1";
            env["LARP_HNH_LATENCE_CSV"]=Path.Combine(partie,"latence.csv");
            Leger1170.Poser(psi,partie);        // un PC à court de mémoire reçoit des réglages qui en prennent moins
            Prudence1160.Poser(env,partie);
        }
        internal static string DernierArret="";
        internal static int Jouer(string ordre,bool reprendre,string serie,string jeu,string generation="profil",bool reperes=true) {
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
                        Exiger(serie==Serie&&jeu==Jeu,"Le profil Online a changé. Redemande la partie.");
                        Exiger(!LancementVodka.VodkaTourne(),"Une partie est déjà ouverte.");
                        DernierArret="";
                        string complet=DemarrageJeu.Verifier(jeu);
                        ControlerPaquet(true);
                        Exiger(RuntimesXS.Pret(Bin),"DirectX 12 manque ou a changé.");
                        PreparerProfil(reprendre);
                        InstallerRendu();
                        var psi=Plan(ordre,complet);
                        using(var garde=OnlineFichiers.Tenir(Exe,HashMoteur)){
                            Exiger(garde!=null,"Le moteur a changé.");
                            Essais(psi);
                            Exiger(serie==Serie&&jeu==Jeu,"Le profil Online a changé.");
                            string partie=SauverAvantPartie(serie);
                            Designer1151.Preparer(psi.EnvironmentVariables);
                            GenerationOnline.Appliquer(generation,serie,psi.EnvironmentVariables);
                            Destiner(psi,partie);
                            var suivi=Path.Combine(Menu,"shvi","shvi.log");
                            var foyer=Foyer;
                            Exiger(serie==Serie&&jeu==Jeu&&!LancementVodka.VodkaTourne(),"La partie ne peut plus démarrer.");
                            OnlinePartie.OrdreValide(ordre);
                            Exiger(new FileInfo(ordre).Length<=262144,"Invitation trop volumineuse.");
                            string empreinte=Hachage.Fichier(ordre,null,System.Threading.CancellationToken.None);
                            var delai=Stopwatch.StartNew();
                            return DemarrageJeu.AvecReprise(relance=>{
                                if(relance){
                                    // Un ordre est à usage unique. Ne jamais le restaurer, le dupliquer
                                    // ou en générer un autre en arrière-plan.
                                    Exiger(serie==Serie&&jeu==Jeu&&!LancementVodka.VodkaTourne(),"La partie ne peut plus redémarrer.");
                                    Exiger(DemarrageJeu.MemeOrdre(ordre,empreinte),"Invitation consommée. Demande une nouvelle invitation.");
                                    partie=SauverAvantPartie(serie);
                                    Destiner(psi,partie);
                                    Exiger(serie==Serie&&jeu==Jeu&&!LancementVodka.VodkaTourne(),"La partie ne peut plus redémarrer.");
                                    Exiger(DemarrageJeu.MemeOrdre(ordre,empreinte),"Invitation consommée. Demande une nouvelle invitation.");
                                }
                                return ObserverAvecRadar(psi,partie,foyer,serie,suivi,reperes);
                            },()=>DemarrageJeu.MemeOrdre(ordre,empreinte)&&DemarrageJeu.Reprise(psi,SiteArret,delai.Elapsed));
                        }
                    }
                }finally{session.ReleaseMutex();}
            }
        }

        // Fermer les deux flux avant de rouvrir les traces. File.ReadLines ne
        // partage pas les accès en écriture, même après un Flush sous Windows.
        static string SiteArret="";
        internal static int Observer(ProcessStartInfo psi,string partie,string foyer,string serie,string suivi){
            return ObserverAvecRadar(psi,partie,foyer,serie,suivi,false);
        }
        // Même si le fichier de sortie cesse d'être inscriptible, vider le tube
        // du processus. Sinon le moteur peut rester bloqué avant sa sortie et le
        // bilan ne serait jamais produit. Deux tampons fixes, aucun journal en RAM.
        internal static async Task<bool> DrainerJournal(Stream entree,Stream destination){
            var tampon=new byte[81920];
            bool complet=true;
            try{
                for(;;){
                    int n=await entree.ReadAsync(tampon,0,tampon.Length).ConfigureAwait(false);
                    if(n==0)return complet;
                    if(!complet)continue;
                    try{await destination.WriteAsync(tampon,0,n).ConfigureAwait(false);}
                    catch(Exception e)when(e is IOException||e is UnauthorizedAccessException||e is ObjectDisposedException){complet=false;}
                }
            }catch(Exception e)when(e is IOException||e is UnauthorizedAccessException||e is ObjectDisposedException){return false;}
        }
        static int ObserverAvecRadar(ProcessStartInfo psi,string partie,string foyer,string serie,string suivi,bool reperes){
            var depart=DateTime.UtcNow;
            int code=0,numero=0;
            DateTime fin=default(DateTime);
            bool incomplet=false;
            try{
                using(var log=new FileStream(Path.Combine(partie,"play.log"),FileMode.CreateNew,FileAccess.Write,FileShare.Read))
                using(var err=new FileStream(Path.Combine(partie,"play.log.err"),FileMode.CreateNew,FileAccess.Write,FileShare.Read))
                using(var radar=Etiquettes1160.Preparer(psi)) // les pseudos au-dessus des têtes ; « reperes » ne valait que pour l'ancienne carte du menu F4
                using(var p=Process.Start(psi)){
                    numero=p.Id;
                    if(radar!=null)radar.Attacher(numero);
                    var a=DrainerJournal(p.StandardOutput.BaseStream,log);
                    var b=DrainerJournal(p.StandardError.BaseStream,err);
                    p.WaitForExit();
                    code=p.ExitCode;
                    fin=DateTime.UtcNow;
                    Task.WaitAll(a,b);
                    incomplet=!a.Result||!b.Result;
                }
            }catch(IOException)when(fin!=default(DateTime)){incomplet=true;}
            SiteArret=code==DemarrageJeu.Point?DemarrageJeu.Dernier(partie,psi.EnvironmentVariables["LARP_DATA_DIR"],numero,depart):"";
            DernierArret=code==DemarrageJeu.Point?DemarrageJeu.Message(SiteArret):"";
            try{
                Poser(Path.Combine(partie,"sortie.txt"),Encoding.ASCII.GetBytes(code.ToString(System.Globalization.CultureInfo.InvariantCulture)));
            }catch(Exception e)when(e is IOException||e is UnauthorizedAccessException){incomplet=true;}
            // Avant le bilan : il dit aussi ce qui a été baissé pour la prochaine partie.
            string categorie=Incident1153.Relever(depart,numero,code);
            Prudence1160.Fin(partie,suivi,depart,fin,code,categorie);
            RapportOnline1152.TerminerAvecSortie(partie,foyer,serie,suivi,depart,categorie,code,fin,incomplet);
            Diagnostic115.CompterVoitures(suivi,partie,depart);
            return code;
        }
    }
}
