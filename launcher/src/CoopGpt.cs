using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Diagnostics;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Collections.Generic;

namespace Hnh {
    // The local mod is a separate host. Never copy loaders or settings into the solo engine.
    static partial class CoopGpt {
        internal const string Flag="--session-coop-locale";
        internal const string Package="4PlayersCoop-1.1.0";
        internal static string Root {get{return Path.Combine(Gpt.Root,Package);}}
        internal static string Profile(string root,bool small){return Path.Combine(root,small?"profile-s":"profile");}
        internal static string Host(string root){return Path.Combine(root,"bin","larp-coop.exe");}
        internal static bool Ready { get {return File.Exists(Host(Root)) && File.Exists(Path.Combine(Root,"runtime","shvi","plugins","story_probe.asi"));} }
        static void Plain(string p) {
            if((File.GetAttributes(p)&FileAttributes.ReparsePoint)!=0)
                throw new IOException("Un lien empêche d’isoler le dossier coop.");
        }
        static void Tree(string path) {
            Plain(path);
            foreach(var d in Directory.EnumerateDirectories(path))Tree(d);
            foreach(var p in Directory.EnumerateFiles(path))Plain(p);
        }
        static void Make(string path) {Directory.CreateDirectory(path);Plain(path);}
        internal static void Verify(string root,string game) {
            Plain(root);
            string title=Path.Combine(game,"game_scarlett_master.exe");
            using(var f=new BinaryReader(File.Open(title,FileMode.Open,FileAccess.Read,FileShare.Read))) {
                if(f.ReadUInt16()!=0x5a4d)throw new IOException("Exécutable de jeu non reconnu.");
                f.BaseStream.Position=60;
                int pe=f.ReadInt32();
                if(pe<64 || pe>f.BaseStream.Length-12)throw new IOException("En-tête de jeu incomplet.");
                f.BaseStream.Position=pe;
                if(f.ReadUInt32()!=0x4550 || f.ReadUInt16()!=0x8664)throw new IOException("Ce mod nécessite la version x64.");
                f.ReadUInt16();
                if(f.ReadUInt32()!=1794606036U)throw new IOException("4PlayersCoop 1.1.0 nécessite le jeu Xbox 1.0.2.1.");
            }
            VerifyFiles(root);
        }
        internal static void VerifyFiles(string root,CancellationToken arret=default(CancellationToken)) {
            Plain(root);
            Tree(Path.Combine(root,"bin"));Tree(Path.Combine(root,"runtime"));
            string manifest=Encoding.UTF8.GetString(Gpt.Resource("coop-110.sha256")).TrimStart('\uFEFF');
            var files=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            foreach(string l in manifest.Split(new[]{'\n','\r'},StringSplitOptions.RemoveEmptyEntries)) {
                var name=l.Substring(66);
                if(name=="runtime/shvi/coop.ini")continue; // Le joueur peut régler sa coop locale.
                var p=Path.Combine(root,name.Replace('/','\\'));
                if(!files.Add(p)||!File.Exists(p)||!String.Equals(Hachage.Fichier(p,null,arret),l.Substring(0,64),StringComparison.OrdinalIgnoreCase))
                    throw new IOException("Fichier coop absent ou modifié — "+name);
            }
            if(!files.Contains(Host(root)))throw new IOException("Moteur coop inconnu.");
            foreach(var dir in new[]{"bin","runtime"})
                foreach(var file in Directory.EnumerateFiles(Path.Combine(root,dir),"*",SearchOption.AllDirectories))
                    if(new[]{".dll",".asi",".exe"}.Contains(Path.GetExtension(file),StringComparer.OrdinalIgnoreCase)&&!files.Contains(file))
                        throw new IOException("Module supplémentaire dans la coop. Rétablis le paquet d’origine.");
        }
        static void CopyTree(string from,string to) {
            Plain(from);Make(to);
            foreach(var dir in Directory.EnumerateDirectories(from))CopyTree(dir,Path.Combine(to,Path.GetFileName(dir)));
            foreach(var p in Directory.EnumerateFiles(from)){
                Plain(p);
                string dest=Path.Combine(to,Path.GetFileName(p));
                File.Copy(p,dest,false);
                if(Hachage.Fichier(p,null,CancellationToken.None)!=Hachage.Fichier(dest,null,CancellationToken.None))
                    throw new IOException("La copie des sauvegardes coop a échoué.");
            }
        }
        internal static void Prepare(string root,string solo,bool small,bool seed) {
            Plain(root);
            var profile=Profile(root,small);
            Make(profile);
            string data=Path.Combine(profile,"data"),active=Path.Combine(data,Vodka.Titre);
            if(Directory.Exists(data))Tree(data);
            if(!Directory.Exists(active)) {
                Make(data);
                var tmp=Path.Combine(profile,"initial-"+Guid.NewGuid().ToString("N"));
                Make(tmp);
                if(seed){
                    Plain(solo);
                    if(!Directory.Exists(Path.Combine(solo,"saves")))throw new IOException("Aucune sauvegarde solo disponible.");
                    foreach(var part in new[]{"saves","storage"}) {
                        string path=Path.Combine(solo,part);
                        if(Directory.Exists(path))CopyTree(path,Path.Combine(tmp,part));
                    }
                }
                Directory.Move(tmp,active);
            }
            string backups=Path.Combine(profile,"sauvegardes");
            Make(backups);
            string id=DateTime.UtcNow.ToString("yyyyMMdd-HHmmss")+"-"+Guid.NewGuid().ToString("N").Substring(0,8);
            string staged=Path.Combine(backups,id+".partiel");
            CopyTree(data,staged);
            Directory.Move(staged,Path.Combine(backups,id));
            Make(Path.Combine(profile,"logs"));Tree(Path.Combine(profile,"logs"));
            Make(Path.Combine(profile,"cache"));
        }
        internal static ProcessStartInfo Command(string root,string game,bool small) {
            var profile=Profile(root,small);
            var bin=Path.Combine(root,"bin");
            string title=Path.Combine(game,"game_scarlett_master.exe");
            var cmd=new ProcessStartInfo(Host(root),"run \""+title+"\" --execute"+(small?" --console series-s":"")+" -- -skipToIIS"){
                WorkingDirectory=profile,UseShellExecute=false,CreateNoWindow=true,RedirectStandardError=true,RedirectStandardOutput=true
            };
            var env=cmd.EnvironmentVariables;
            foreach(var key in env.Keys.Cast<string>().Where(k=>k.StartsWith("LARP_",StringComparison.OrdinalIgnoreCase)||k.StartsWith("VICTORY_",StringComparison.OrdinalIgnoreCase)).ToList())env.Remove(key);
            env["LARP_GAME_DIR"]=game; env["LARP_CACHE_DIR"]=Path.Combine(profile,"cache");
            env["LARP_DATA_DIR"]=Path.Combine(profile,"data");env["LARP_FRAME_RATE"]="60";
            env["LARP_DLSS_PATH"]=Path.Combine(bin,"dlss");env["LARP_FSR_PATH"]=Path.Combine(bin,"fsr");
            env["LARP_SHADER_REPLACE"]=Path.Combine(bin,"shader-replace");
            env["LARP_DS_TRIGGERS"]="1";env["LARP_PROMPTS"]="auto";env["LARP_CONTROLS"]="auto";
            env["LARP_NO_MODS"]="1";env["VICTORY_SCRIPTHOOK"]="1";env["VICTORY_SCRIPTHOOK_DIR"]=Path.Combine(root,"runtime");
            return cmd;
        }
        internal static int Session(string[] args) {
            if(args.Length!=3 || (args[1]!="X"&&args[1]!="S") || (args[2]!="solo"&&args[2]!="neuf"))return 42;
            bool small=args[1]=="S";
            string solo=small?Gpt.ProfileS:Gpt.Root;
            var profile=Profile(Root,small);
            try{
                bool acquired;
                using(var guard=new Mutex(true,"HNH-GPT-session",out acquired)) {
                    if(!acquired || LancementVodka.VodkaTourne())return 41;
                    string game=File.ReadLines(Path.Combine(Gpt.Pack(solo),"game-dir.txt")).First().Trim();
                    Verify(Root,game);
                    Prepare(Root,Gpt.Data(solo),small,args[2]=="solo");
                    if(LancementVodka.VodkaTourne())return 41;
                    using(var output=File.Create(Path.Combine(profile,"logs","play.log")))
                    using(var err=File.Create(Path.Combine(profile,"logs","play.err")))
                    using(var p=Process.Start(Command(Root,game,small))) {
                        var a=p.StandardOutput.BaseStream.CopyToAsync(output);
                        var b=p.StandardError.BaseStream.CopyToAsync(err);
                        p.WaitForExit();Task.WaitAll(a,b);
                        return p.ExitCode;
                    }
                }
            }catch(Exception e){
                try{Journal.Erreur("Coop locale",e);}catch{}
                return 46;
            }
        }
    }

    sealed partial class VuePrincipale {
        bool coopDetails;
        FrameworkElement CarteCoopGpt(bool idle) {
            bool ready=CoopGpt.Ready,small=Gpt.ProfileRoot==Gpt.ProfileS;
            var toggle=Ui.Bouton(coopDetails?"Réduire   ⌃":"Coop locale   ›",()=>{coopDetails=!coopDetails;Rafraichir();});
            toggle.Margin=new Thickness(10,0,0,0);SurvolGpt(toggle,-2,false);
            var label=Ui.Pile(LabelGpt("4PLAYERSCOOP     /     2 À 4 JOUEURS",13,"Cyan"),
                Ui.Txt(ready?"Mode histoire à caméra commune   ·   Progression séparée":"Module local 1.1.0 requis",14,"Doux").Marge(0,3,0,0));
            var contents=Ui.Pile(Split(label,toggle));
            if(!ready)contents.Children.Add(Ui.Rangee(Ui.Bouton("Installer la coop",()=>Agir(InstallerCoop),"Principal",idle),
                Ui.Note("LarpCity 1.2.4 + 4PlayersCoop 1.1.0   ·   143 Mo")));

            if(coopDetails) {
                contents.Children.Add(LineGpt());
                if(!ready)contents.Children.Add(Ui.Rangee(Ui.Bouton("Utiliser une base LarpCity déjà installée",()=>Agir(BaseCoopLocale),null,idle)));
                contents.Children.Add(Ui.Note("Une caméra commune, un périphérique par joueur. En jeu, ouvre le menu avec F8 ou les deux sticks, puis choisis P2 → Create P2. Répète pour P3 et P4."));
                contents.Children.Add(Ui.Note("LarpCity 1.2.4   ·   "+Gpt.ProfileName+"   ·   Cache séparé. Le premier chargement peut prendre plusieurs minutes."));
                bool fresh=!Directory.Exists(Path.Combine(CoopGpt.Profile(CoopGpt.Root,small),"data",Vodka.Titre));
                bool copy=fresh && Directory.Exists(Path.Combine(Gpt.Data(Gpt.ProfileRoot),"saves"));
                if(fresh)contents.Children.Add(Ui.Note(copy?"Pour commencer, choisis une copie de ta progression solo ou une nouvelle partie. Ensuite la coop évolue indépendamment.":"Une nouvelle progression coop sera créée pour ce profil."));
                var play=Ui.Bouton(copy?"Copier le solo et jouer":fresh?"Nouvelle partie coop":"Continuer en coop",()=>Agir(()=>JouerCoopGpt(copy)),"Principal",idle&&ready);
                contents.Children.Add(Ui.Rangee(play,copy?Ui.Bouton("Partir de zéro",()=>Agir(()=>JouerCoopGpt(false)),null,idle&&ready):null,
                    Ui.Bouton("Commandes",()=>Agir(async()=>{await Demander("Commandes en coop","F8 ou clic sur les deux sticks pour ouvrir le menu. Choisis P1 → Device, puis P2 → Create P2 et P2 → Device. Clavier et souris comptent ensemble. Répète pour P3 et P4. Valide avec Entrée, A ou Croix. Reviens avec Retour arrière, B ou Rond. Ferme le menu pour jouer.","Compris","Fermer");}),null,ready)));
            }
            var card=Ui.Carte(contents);card.Padding=new Thickness(22,14,22,14);return card;
        }
        async Task JouerCoopGpt(bool copy) {
            if(E.Occupe||LancementVodka.VodkaTourne()){Dire("Une partie ou une opération est déjà en cours.","Alerte");return;}
            bool small=Gpt.ProfileRoot==Gpt.ProfileS;
            var p=PaquetActif;
            E.Occupe=true;
            try{
                Dire("Vérification de la coop et copie des sauvegardes…","Accent");
                Rafraichir();
                await Task.Run(()=>CoopGpt.Verify(CoopGpt.Root,p.DossierJeu));
                var cmd=new ProcessStartInfo(Chemins.Exe,CoopGpt.Flag+(small?" S ":" X ")+(copy?"solo":"neuf")) {WorkingDirectory=Gpt.Root,UseShellExecute=false};
                E.JeuLance=true;
                int code;
                using(var proc=Process.Start(cmd)){
                    Dire("Coop locale en cours. F8 ouvre le menu des joueurs.","Bon");
                    await Task.Run(()=>proc.WaitForExit());
                    code=proc.ExitCode;
                }
                if(code==0)Dire("Partie coop terminée. La progression solo reste séparée.","Bon");
                else Dire(code==41?"Une autre partie est déjà en cours.":"Lancement coop interrompu (code "+code+"). Consulte les journaux du profil coop.","Alerte");
            }finally{E.Occupe=false;E.JeuLance=false;Rafraichir();}
        }
    }
}
