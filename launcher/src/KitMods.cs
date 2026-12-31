// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Reflection;
using System.Text;
using System.Diagnostics;
using System.Threading;
using System.Threading.Tasks;
using System.Security.Cryptography;

namespace Hnh {
    static partial class Gpt {
        internal static void PoserMod(string chemin,string hash,Func<Stream> contenu){
            InstallVerified(chemin,hash,contenu);
        }
    }

    // Le kit signé s'installe sans profil. Seule la demande explicite du joueur
    // crée les données de partie et active le menu, dans la session solo X.
    static class KitMods {
        internal const string Mode="kit-mods";
        // Ne jamais déployer le kit du paquet dans le dossier du joueur.
        internal static string Racine {get{return Path.Combine(Gpt.Root,"Mods");}}
        // Contenu Online versionné. L'ancien kit solo et son retour restent intacts.
        internal static string KitOnline {get{return Path.Combine(Gpt.Root,"modules","menu-1170");}}
        internal static void InstallerOnline(){
            for(int i=0;i<PaquetPublic.Mods.Length;i++){
                string l=PaquetPublic.Mods[i],chemin=l.Substring(66);
                if(chemin.StartsWith("menu/shvi/",StringComparison.Ordinal))
                    Gpt.PoserMod(Path.Combine(KitOnline,chemin),l.Substring(0,64),()=>Ouvrir(i));
            }
        }
        internal static bool PretOnline {get{return PaquetPublic.Mods.Where(l=>l.Substring(66).StartsWith("menu/shvi/",StringComparison.Ordinal))
            .All(l=>File.Exists(Path.Combine(KitOnline,l.Substring(66))));}}
        static string Chemin(string ligne){return Path.Combine(Racine,ligne.Substring(66).Replace('/','\\'));}
        static Stream Ouvrir(int i){
            var s=Assembly.GetExecutingAssembly().GetManifestResourceStream("mods."+i);
            if(s==null)throw new InvalidDataException("Le kit de mods est incomplet.");
            return new GZipStream(s,CompressionMode.Decompress);
        }
        internal static bool Pret {get{return PaquetPublic.Mods.All(l=>File.Exists(Chemin(l)));}}
        internal static void Verifier(){
            using(var h=SHA256.Create())for(int i=0;i<PaquetPublic.Mods.Length;i++){
                using(var s=Ouvrir(i))
                    if(BitConverter.ToString(h.ComputeHash(s)).Replace("-","")!=PaquetPublic.Mods[i].Substring(0,64))
                        throw new InvalidDataException("Composant du kit de mods invalide.");
            }
        }
        internal static void Installer(){
            for(int i=0;i<PaquetPublic.Mods.Length;i++){
                string l=PaquetPublic.Mods[i];
                Gpt.PoserMod(Chemin(l),l.Substring(0,64),()=>Ouvrir(i));
            }
        }
        static void Ecrire(string fichier,byte[] contenu){
            Gpt.MakeFolder(Path.GetDirectoryName(fichier));
            if(File.Exists(fichier))Gpt.Plain(fichier);
            Gpt.Atomic(fichier,contenu);
        }
        static void VerifierArbre(string dir){
            Gpt.Plain(dir);
            foreach(string f in Directory.EnumerateFiles(dir))Gpt.Plain(f);
            foreach(string d in Directory.EnumerateDirectories(dir))VerifierArbre(d);
        }
        static void Progression(PaquetVodka p,string data,bool reprendre){
            string titre=Path.Combine(data,Vodka.Titre);
            bool existant=Directory.Exists(data);
            if(existant)VerifierArbre(data);
            if(!existant||reprendre){
                string source=Path.Combine(p.Dossier,"data",Vodka.Titre);
                Gpt.Plain(source);
                string id=DateTime.UtcNow.ToString("yyyyMMdd-HHmmss")+"-"+Guid.NewGuid().ToString("N");
                string parent=Path.GetDirectoryName(data);
                string prep=Path.Combine(parent,"preparation-"+id),avant=data+"-avant-"+id;
                string cible=Path.Combine(prep,Vodka.Titre);
                Gpt.MakeFolder(cible);
                foreach(string nom in new[]{"saves","storage"})
                    CommunR3.Copier(Path.Combine(source,nom),Path.Combine(cible,nom));
                Gpt.Plain(p.Reglages);
                File.Copy(p.Reglages,Path.Combine(cible,"settings.ini"));
                if(existant)Directory.Move(data,avant);
                try{Directory.Move(prep,data);}
                catch{if(existant&&!Directory.Exists(data))Directory.Move(avant,data);throw;}
                if(reprendre)ModsGpt.Choisir("recopier",false);
            }
            // Les réglages propres au mode Mods restent en place entre les parties.
            string ini=Path.Combine(titre,"settings.ini");
            if(!File.Exists(ini))Ecrire(ini,File.ReadAllBytes(p.Reglages));
        }
        internal static ProcessStartInfo Preparer(){return PreparerPartie(false);}
        internal static ProcessStartInfo PreparerPartie(bool enLigne){
            if(!CommunR4.Ready||C1927.Small||LancementVodka.VodkaTourne())
                throw new IOException("Le profil solo PC43 R4 doit être disponible.");
            if(enLigne)InstallerOnline();else Installer();
            var d=enLigne?null:ModsGpt.Lire();
            string ordre=null;
            if(enLigne){
                if(!Online.Allume)throw new IOException("HNH Online désactivé.");
                ordre=OnlinePartie.OrdreValide(Environment.GetEnvironmentVariable("HNH_ONLINE_ORDRE"));
                OnlineFichiers.Installer();
                OnlinePartie.Preparer();
            }else if(!ModsGpt.Actifs(d)||!ModsGpt.MenuCharge(d))throw new IOException("Menu désactivé.");
            var moteur=MoteurTest.V1943R4;
            var p=moteur.Inspect(0);
            var cmd=moteur.Command(p,0);
            CommunR4.ConfigurerSolo(cmd,p,0,false);
            string bin=Path.GetDirectoryName(ModsGpt.Moteur), menu=enLigne?OnlinePartie.DossierMenu:Path.Combine(ModsGpt.Dossier,"menu"), shvi=Path.Combine(menu,"shvi");
            string data=enLigne?OnlineXS.Donnees:Profils115.DonneesMods;
            string cache=enLigne&&!Profils115.Personnel?Path.Combine(Racine,"cache-en-ligne"):Profils115.CacheMods;
            Gpt.MakeFolder(cache);
            VerifierArbre(shvi);
            var plugins=Path.Combine(shvi,"plugins");
            foreach(string f in Directory.GetFiles(plugins,"*",SearchOption.AllDirectories)){
                if(Chemins.Memes(f,Path.Combine(plugins,"trainer.asi")))continue;
                if(enLigne&&Chemins.Memes(f,Path.Combine(plugins,"hnh_online.dll")))continue;
                if(enLigne||String.Equals(Path.GetExtension(f),".asi",StringComparison.OrdinalIgnoreCase))
                    throw new IOException("Extension additionnelle dans le dossier du kit.");
            }
            Gpt.PoserMod(Path.Combine(bin,"D3D12","D3D12Core.dll"),Gpt.CoreHash,
                ()=>File.OpenRead(Path.Combine(p.Bin,"D3D12","D3D12Core.dll")));
            var env=cmd.EnvironmentVariables;
            foreach(string k in env.Keys.Cast<string>().Where(k=>k.StartsWith("SHVI_",StringComparison.OrdinalIgnoreCase)).ToArray())env.Remove(k);
            string touches=Path.Combine(bin,"bindings.ini");
            if(!Profils115.Personnel||!File.Exists(touches))Ecrire(touches,File.ReadAllBytes(Path.Combine(p.Bin,"bindings.ini")));
            else Gpt.Plain(touches);
            cmd.FileName=ModsGpt.Moteur;
            cmd.WorkingDirectory=bin;
            env["LARP_MNK_BINDINGS"]=touches;
            env["LARP_DATA_DIR"]=data;
            env["LARP_CACHE_DIR"]=cache;
            env["LARP_HNH_MENU_MODS"]=menu;
            env["SHVI_EXPERIMENTAL_VEHICLE"]="1";
            string warm=CommunR3.Historique43(cache)?"1":"0";
            env["LARP_LAZY_PIPELINES"]=warm;
            env["LARP_LAZY_DRAWN_REPLAY"]=warm;
            var lignes=new StringBuilder();
            env.Remove("HNH_ONLINE_ORDRE");
            env.Remove("HNH_ONLINE_RACINE");
            env.Remove("LARP_HNH_EN_LIGNE");
            if(enLigne){
                env["HNH_ONLINE_ORDRE"]=ordre;
                env["HNH_ONLINE_RACINE"]=Online.Racine;     // comme OnlineXS.Plan
                env["HNH_ONLINE_STABILITE"]="1";
                env["HNH_PASSATION"]=OnlineXS.Passation?"1":"0";
                env["HNH_PASSANTS_PROCHES"]=OnlineXS.PassantsProches?"1":"0";
                env["HNH_STYLE_REPLIQUES"]=OnlineXS.TenuesDistantes?"1":"0";
                Prudence1160.Poser(env,null);
                env["LARP_HNH_EN_LIGNE"]="1";
                Profils115.Code(env);
            }else{
                var options=ModsGpt.Debut.Where(o=>d[o[1]]).ToList();
                if(options.Any(o=>o[4]=="essai"))lignes.AppendLine("4 settings.experimental on");
                foreach(var o in options)lignes.AppendLine("5 "+o[1]+" on");
                if(d["james"])lignes.AppendLine("5 look.james on");
            }
            Langue.Lire();
            Ecrire(Path.Combine(shvi,"hnh_langue.txt"),Encoding.ASCII.GetBytes(Langue.Anglais?"en":"fr"));
            Ecrire(Path.Combine(shvi,"trainer_autorun.txt"),Encoding.ASCII.GetBytes(lignes.ToString()));
            Progression(p,data,!enLigne&&d["recopier"]);
            if(!enLigne)Objectif60.AvantPartie(Path.Combine(data,Vodka.Titre,"settings.ini"),true,null,d["recopier"]);
            if(Profils115.Personnel){
                if(!String.Equals(Hachage.Fichier(ModsGpt.Moteur,null,CancellationToken.None),Profils115.EmpreinteMods,StringComparison.OrdinalIgnoreCase))
                    throw new IOException("Le moteur personnel a changé. Relance le launcher.");
                Profils115.ReglagesX(env,null);
                Profils115.Historiques(env,"X",cache);
                string rendu=Path.Combine(Profils115.RacineR4,"VODKA","shader-replace");
                if(DetectionLocale.Local(rendu))env["LARP_SHADER_REPLACE"]=rendu;
                ChoixCommandes.Poser(env,ModsGpt.Paquet);
            }
            if(enLigne)RuntimesXS.GenerationOnline(env);
            return cmd;
        }
        internal static int Jouer(bool enLigne){
            var cmd=PreparerPartie(enLigne);
            DemarrageJeu.Verifier(cmd);
            CommunR4.ControlerSolo(cmd);
            string site="";
            var delai=Stopwatch.StartNew();
            int resultat=DemarrageJeu.AvecReprise(relance=>{
                if(LancementVodka.VodkaTourne())return 41;
                var depart=DateTime.UtcNow;
                return LancerAvecMods(cmd,enLigne,relance,(dossier,pid)=>{
                    site=DemarrageJeu.Dernier(dossier,cmd.EnvironmentVariables["LARP_DATA_DIR"],pid,depart);
                });
            },()=>!enLigne&&DemarrageJeu.Reprise(cmd,site,delai.Elapsed));
            if(resultat==DemarrageJeu.Point)Console.WriteLine(DemarrageJeu.Prefixe+DemarrageJeu.Message(site));
            return resultat;
        }
        static int LancerAvecMods(ProcessStartInfo cmd,bool enLigne,bool relance,Action<string,int> arret){
            string partie=Path.Combine(ModsGpt.Dossier,"parties",DateTime.Now.ToString("yyyyMMdd-HHmmss")+(relance?"-"+Guid.NewGuid().ToString("N"):"")+"-mods");
            if(Directory.Exists(partie))return 41;
            Gpt.MakeFolder(partie);
            CommunR3.Copier(cmd.EnvironmentVariables["LARP_DATA_DIR"],Path.Combine(partie,"avant"));
            if(Profils115.Personnel)Profils115.ReglagesX(cmd.EnvironmentVariables,partie);
            if(enLigne)cmd.EnvironmentVariables["LARP_HNH_RENFORTS"]="0"; // comme OnlineXS.Destiner : le relevé des contacts du jeu
            if(!enLigne)Objectif60.Mesurer(cmd.EnvironmentVariables,partie);
            if(LancementVodka.VodkaTourne())return 41;
            if(enLigne)Prudence1160.Poser(cmd.EnvironmentVariables,partie);
            if(enLigne)Ecrire(Path.Combine(partie,"env-depart.txt"),Encoding.UTF8.GetBytes("LARP_DATA_DIR="+cmd.EnvironmentVariables["LARP_DATA_DIR"]));
            string log=Path.Combine(partie,"play.log");
            var debut=DateTime.UtcNow;
            using(var o=new FileStream(log,FileMode.CreateNew,FileAccess.Write,FileShare.Read))
            using(var e=new FileStream(log+".err",FileMode.CreateNew,FileAccess.Write,FileShare.Read))
            using(var proc=Process.Start(cmd)){
                Task a=proc.StandardOutput.BaseStream.CopyToAsync(o),b=proc.StandardError.BaseStream.CopyToAsync(e);
                proc.WaitForExit();Task.WaitAll(a,b);
                try{Ecrire(Path.Combine(partie,"sortie.txt"),Encoding.ASCII.GetBytes(proc.ExitCode.ToString(System.Globalization.CultureInfo.InvariantCulture)));}
                catch(IOException){}catch(UnauthorizedAccessException){}
                if(enLigne)Prudence1160.Fin(partie,Path.Combine(OnlinePartie.DossierMenu,"shvi","shvi.log"),debut,DateTime.UtcNow,proc.ExitCode,Incident1153.Relever(debut,proc.Id,proc.ExitCode));
                if(proc.ExitCode==DemarrageJeu.Point)arret(partie,proc.Id);
                return proc.ExitCode;
            }
        }
    }
}
