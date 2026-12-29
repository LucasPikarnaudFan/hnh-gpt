using System;
using System.Collections.Generic;
using System.Globalization;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;

namespace Hnh {
    static partial class Gpt {
        public static readonly string Root = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile),"Documents","Codex","HNH-GPT-local");
        public static readonly string ProfileS = Path.Combine(Root,"Series-S");
        public static string ProfileRoot = Root;
        public static string ProfileName { get { return ProfileRoot == ProfileS ? "Series S" : "Series X"; } }
        public const string Repo = "https://github.com/PikarnaudTheGoat/hnh-gpt";
        public const string Hash = "D842AC49AC3C66FBADB65E31C7A78F615A7154797A9CA26C4168C760D69E8AE8";
        public static string Pack(string root) { return Path.Combine(root,"outil","hnh-vodka"); }
        public static string Data(string root) { return Path.Combine(Pack(root),"data",Vodka.Titre); }
        public static bool Gen(IniVodka i) {
            var v = i.Valeur("frame_generation");
            return !string.IsNullOrEmpty(v) && v != "off" && v != "default";
        }
        public static bool Fsr(PaquetVodka p) {
            return p != null && File.Exists(Path.Combine(p.Bin,"fsr","amd_fidelityfx_framegeneration_dx12.dll")) && File.Exists(Path.Combine(p.Bin,"fsr","amd_fidelityfx_loader_dx12.dll"));
        }
        public static string Fg(IniVodka i) { return Gen(i) ? ((i.Valeur("frame_generator") ?? "?").ToUpperInvariant()+" "+i.Valeur("frame_generation")) : "Désactivée"; }
        public static bool Exists(string root) { return File.Exists(Path.Combine(Pack(root),"VODKA","vodka.exe")) && File.Exists(Path.Combine(Pack(root),"game-dir.txt")); }

        public static void Atomic(string dest,byte[] content) {
            Directory.CreateDirectory(Path.GetDirectoryName(dest));
            if (File.Exists(dest) && File.ReadAllBytes(dest).SequenceEqual(content)) return;
            var tmp = dest+"."+Guid.NewGuid().ToString("N")+".tmp";
            using(var f=new FileStream(tmp,FileMode.CreateNew,FileAccess.Write)){f.Write(content,0,content.Length);f.Flush(true);}
            if(File.Exists(dest)) GptUpdate.Swap(tmp,dest); else File.Move(tmp,dest);
        }
        public static byte[] Resource(string name) {
            using(var src=Assembly.GetExecutingAssembly().GetManifestResourceStream(name))
            using(var mem=new MemoryStream()) { src.CopyTo(mem); return mem.ToArray(); }
        }
        public static bool RedirectInstalled(bool jouer=false) {
            string exe = Path.Combine(GptUpdate.Repertoire,Appli.NomExe);
            if (!File.Exists(exe) || !File.Exists(exe+".sig")) return false;
            using(var rsa = new RSACryptoServiceProvider()) {
                rsa.PersistKeyInCsp=false;
                rsa.FromXmlString(Encoding.UTF8.GetString(Resource("gpt-public.xml")));
                if (!rsa.VerifyData(File.ReadAllBytes(exe),"SHA256",File.ReadAllBytes(exe+".sig"))) return false;
            }
            Process.Start(new ProcessStartInfo(exe,jouer?GptUpdate.Direct:"") { WorkingDirectory=GptUpdate.Repertoire,UseShellExecute=false });
            return true;
        }
        static void Prepare(string root) {
            if(!Exists(root)) return;
            string bin=Path.Combine(Pack(root),"VODKA");
            if(!DetectionLocale.Local(bin)||!DetectionLocale.Local(Path.Combine(bin,"vodka.exe")))return;
            foreach(string nom in new[]{Path.Combine(bin,"launch-banc.ps1"),Path.Combine(Pack(root),"analyser.py")})
                if(File.Exists(nom))Plain(nom);
            string script=Encoding.UTF8.GetString(Resource("gpt-start.ps1")).TrimStart('\uFEFF');
            if(root==ProfileS) script=script.Replace("'series-x'","'series-s'");
            Atomic(Path.Combine(bin,"launch-banc.ps1"),Encoding.ASCII.GetBytes(script));
            Atomic(Path.Combine(Pack(root),"analyser.py"),Resource("analyser.py"));
        }
        public static void Init() {
            var pref=Path.Combine(Root,"profil.txt");
            ProfileRoot=(Exists(ProfileS) && (!Exists(Root) || (File.Exists(pref) && File.ReadAllText(pref).Trim()=="S"))) ? ProfileS : Root;
            if(!LancementVodka.VodkaTourne()) {
                Prepare(ProfileRoot); SyncOverlay(ProfileRoot);
                try { PaquetDuo.Preparer(VersionDuo.Actuelle); }
                catch(Exception e) { Journal.Erreur("Installation du salon Duo",e); }
                try { PaquetDuo.Preparer(VersionDuo.R3); }
                catch(Exception e) { Journal.Erreur("Installation du salon PC43 R3",e); }
                try { PrepareEngine(ProfileRoot); }
                catch(Exception e) { EngineStatus="Moteur GPT indisponible. "+e.Message; Journal.Erreur("Installation du moteur",e); }
            }
        }
        public static void SelectProfile(string root) {
            if(LancementVodka.VodkaTourne()) throw new IOException("Le jeu est déjà ouvert.");
            if(!Exists(root) || (root!=Root && root!=ProfileS)) throw new IOException("Profil non installé.");
            Prepare(root);
            SyncOverlay(root);
            PrepareEngine(root);
            Atomic(Path.Combine(Root,"profil.txt"),Encoding.ASCII.GetBytes(root==ProfileS?"S":"X"));
            ProfileRoot=root;
        }
        // Installation séparée. Exclut tout le jeu, ses fichiers et les sauvegardes des autres profils.
        static void CloneTools(string from,string to) {
            if((File.GetAttributes(from)&FileAttributes.ReparsePoint)!=0) throw new IOException("Lien refusé.");
            Directory.CreateDirectory(to);
            foreach(string file in Directory.GetFiles(from)) {
                if((File.GetAttributes(file)&FileAttributes.ReparsePoint)!=0) throw new IOException("Lien refusé.");
                Plain(file); if(Path.GetExtension(file).ToLowerInvariant()==".pdb") continue;
                File.Copy(file,Path.Combine(to,Path.GetFileName(file)),false);
            }
            foreach(string sub in Directory.GetDirectories(from)) CloneTools(sub,Path.Combine(to,Path.GetFileName(sub)));
        }
        public static readonly string HnhSaves = Path.Combine(@"C:\GTA6-PC\references-copie\vodka-0.6.3\data",Vodka.Titre,"saves");
        public static string ImportSave(PaquetVodka p) {
            if(!Chemins.Memes(p.Data,Data(Root)) || ProfileRoot!=Root || LancementVodka.VodkaTourne())
                throw new IOException("Import indisponible pendant une partie ou hors du profil X.");
            string id=Guid.NewGuid().ToString("N");
            string stage=Path.Combine(Root,"journal","imports",id), original=stage+"-avant";
            CloneTools(HnhSaves,stage);
            var files=Directory.GetFiles(stage,"*",SearchOption.AllDirectories);
            if(files.Length==0 || files.Length!=Directory.GetFiles(HnhSaves,"*",SearchOption.AllDirectories).Length)
                throw new IOException("Partie source vide ou incomplète.");
            foreach(var file in files) {
                var src=Path.Combine(HnhSaves,file.Substring(stage.Length).TrimStart('\\'));
                if(Hachage.Fichier(src,null,CancellationToken.None)!=Hachage.Fichier(file,null,CancellationToken.None))
                    throw new IOException("La partie HNH a changé pendant la copie.");
            }
            var backup=SauvegardesVodka.Garder(Root,p,"avant-import",DateTime.Now);
            if(!backup.Reussie || LancementVodka.VodkaTourne())throw new IOException("Import suspendu. Ta partie GPT reste intacte.");
            bool existed=Directory.Exists(p.Sauvegardes);
            if(existed)Directory.Move(p.Sauvegardes,original);
            try {Directory.Move(stage,p.Sauvegardes);}
            catch {if(existed&&!Directory.Exists(p.Sauvegardes))Directory.Move(original,p.Sauvegardes);throw;}
            return "Progression HNH importée dans GPT. "+files.Length+" fichiers vérifiés.";
        }
        public static void CreateProfile(string from,string root,string game) {
            if (root!=Root && root!=ProfileS) throw new IOException("Destination inconnue.");
            if(!File.Exists(Path.Combine(game,"game_scarlett_master.exe")) || game.StartsWith(@"\\") || !new DriveInfo(Path.GetPathRoot(game)).IsReady || new DriveInfo(Path.GetPathRoot(game)).DriveType==DriveType.Network) throw new IOException("Choisis un dossier de jeu local.");
            if (LancementVodka.VodkaTourne()) throw new IOException("Ferme le jeu avant de créer le profil.");
            if(!File.Exists(Path.Combine(from,"VODKA","vodka.exe")) || !File.Exists(Path.Combine(from,"BUILD.txt")))
                throw new IOException("Installation HNH requise. Sélectionne le fichier vodka.exe de ton dossier HNH.");
            if(Digest(Path.Combine(from,"VODKA","D3D12","D3D12Core.dll"))!=CoreHash)throw new IOException("Composant Direct3D incompatible.");
            string hash=Hachage.Fichier(Path.Combine(from,"VODKA","vodka.exe"),null,CancellationToken.None);
            if(!BaseKnown(hash) && !(from==Pack(Root) && OverlayHash()==hash.ToUpperInvariant())) throw new IOException("Utilise le lot 2 HNH 0.7.1 ou la version HNH 0.7.6 prise en charge.");
            string temp=Path.Combine(root,"outil","preparation-"+Guid.NewGuid().ToString("N"));
            if(Directory.Exists(Pack(root))) throw new IOException("Le profil existe déjà.");
            CloneTools(Path.Combine(from,"VODKA"),Path.Combine(temp,"VODKA"));
            File.Copy(Path.Combine(from,"BUILD.txt"),Path.Combine(temp,"BUILD.txt"));
            TerminerProfil(root,game,temp,null,CancellationToken.None);
        }
        internal static void CreerLie(string from,string root,string game,string partie,CancellationToken token){
            if((root!=Root && root!=ProfileS)||Directory.Exists(Pack(root))||File.Exists(Pack(root)))
                throw new IOException(Langue.L("Profil déjà présent.","Profile already present."));
            string parent=Path.Combine(root,"outil");
            MakeFolder(parent);
            string temp=Path.Combine(parent,"preparation-"+Guid.NewGuid().ToString("N"));
            MakeFolder(temp);
            try{
                AssociationLocale.Outils(from,temp,token);
                TerminerProfil(root,game,temp,partie,token);
            }finally{
                // Seule la préparation inachevée de cet appel peut être supprimée.
                // Après le renommage, elle n'existe plus à cet emplacement.
                try{
                    if(Directory.Exists(temp) && DetectionLocale.Local(temp) && !Directory.EnumerateFileSystemEntries(temp).Any(p=>(File.GetAttributes(p)&FileAttributes.ReparsePoint)!=0))
                        Directory.Delete(temp,true);
                }catch(IOException){}catch(UnauthorizedAccessException){}
            }
        }
        static void TerminerProfil(string root,string game,string temp,string partie,CancellationToken token){
            File.WriteAllText(Path.Combine(temp,"game-dir.txt"),game,new UTF8Encoding(true));
            string ini=Path.Combine(temp,"data",Vodka.Titre,"settings.ini");
            if(root==ProfileS) C1927.InitPicture(ini,Path.Combine(temp,"VODKA"),true);
            else {
                var cfg=new IniVodka(ini);
                cfg.PoserImage(ImageVodka.De("1440"));
                cfg.Poser("frame_generation","off");cfg.Poser("reflex","on");cfg.Ecrire();
            }
            Directory.CreateDirectory(Path.Combine(temp,"logs"));
            Directory.CreateDirectory(Path.Combine(temp,"cache"));
            RepriseLocale.Copier(partie,Path.GetDirectoryName(ini),token);
            token.ThrowIfCancellationRequested();
            if(LancementVodka.VodkaTourne()||!File.Exists(Path.Combine(game,DuoSetup.Bin)))
                throw new IOException(Langue.L("Association interrompue. Réessaie hors partie.","Linking interrupted. Try again outside a game."));
            Directory.Move(temp,Pack(root));
            Prepare(root);
        }
        public static Dictionary<string,string> Read(string path) {
            var values=new Dictionary<string,string>();
            if(File.Exists(path)) foreach(string line in File.ReadAllLines(path)) {
                int i=line.IndexOf('='); if(i>0) values[line.Substring(0,i)]=line.Substring(i+1).Trim();
            }
            return values;
        }
        public static string Metric(Dictionary<string,string> b,string key,string suffix="",double div=1,int dec=1) {
            double v;
            if(!b.ContainsKey(key)||!double.TryParse(b[key],NumberStyles.Float,CultureInfo.InvariantCulture,out v) || double.IsNaN(v)||double.IsInfinity(v)|| v<0) return "—";
            return (v/div).ToString("F"+dec,Texte.Fr)+suffix;
        }
        public static int Check() {
            var e=new Etat();
            Horizon.Contexte(e,new Arguments(new string[0]));
            var p=e.Vodka.Actif;
            if (p==null||!p.Pret||p.Dossier!=Pack(ProfileRoot)||p.Commit.Length<8||!((p.Commit.StartsWith("0a0f39b2")&&p.VersionVodka=="0.7.1")||(p.Commit.StartsWith("5168dd67")&&p.VersionVodka=="0.7.6"))) return 11;
            string hash=Hachage.Fichier(p.Exe,null,CancellationToken.None).ToUpperInvariant();
            if(!BaseKnown(hash) && hash!=OverlayHash())return 12;
            if(p.Console()!=(ProfileRoot==Root?"series-x":"series-s")) return 13;
            if(e.Vodka.BancJouer!=""||e.DossierSource!=""||!Chemins.Memes(p.Data,Data(ProfileRoot)))return 14;
            var ini=new IniVodka(p.Reglages);
            if(ini.Erreur.Length>0||!File.Exists(p.Touches))return 15;
            var cmd=LancementVodka.Partie(e.Vodka,p,ini.Image(),ini.Valeur("resolution"),false);
            if(cmd.Programme!=Chemins.Exe || !cmd.Arguments.StartsWith(GptSession.Flag+" ") || cmd.Arguments.Contains(@"C:\GTA6-PC" + Path.DirectorySeparatorChar))return 16;
            var spec=GptSession.Command(p,ProfileRoot==ProfileS,cmd.Arguments.Split(' ').Skip(2));
            ActiveMachine(spec,p);
            if(spec.FileName==LabExe) {
                var env=spec.EnvironmentVariables;
                if((Methode(p,"vram")!="origine")!=(env["LARP_HNH_VRAM"]!=null))return 22;
                if((Methode(p,"ram")!="origine")!=(env["LARP_HNH_RAM_ZLIB"]=="eco"))return 23;
                if((Methode(p,"ram")!="origine")!=(env["LARP_HNH_FILES_RAM"]=="1"&&env["LARP_HNH_RESERVE_RAM"]=="1"))return 25;
                if((Methode(p,"ram")=="bar")!=(env["LARP_HNH_UNE_COPIE"]=="1"))return 26;
                if(env["LARP_PIPELINE_WORKERS"]!=null || env["LARP_HNH_THIN_ACTIVE"]=="1"&&Methode(p,"cpu")!="auto"&&Methode(p,"cpu")!="libre")return 24;
            }
            if(spec.FileName!=SelectedEngine(p) || spec.EnvironmentVariables["LARP_HNH_FPS_Y_PERCENT"]!=Y ||
               spec.EnvironmentVariables["LARP_HNH_LATENCE"]!="1" || spec.EnvironmentVariables["LARP_DATA_DIR"]!=Path.Combine(p.Dossier,"data")) return 19;
            if(!LabPresent || Digest(LabExe)!=LabHash || Digest(CoreFile)!=CoreHash)return 21;
            int n=0;
            foreach(var mode in ImageVodka.Toutes) {
                var t=new IniVodka(p.Reglages);t.PoserImage(mode);
                if(t.Image()!=mode)return 17;
                if(mode.Taille=="2560x1440")n++;
            }
            if(n!=5 || ImageVodka.Toutes.Count(x=>x.Taille=="1920x1080")!=5)return 18;
            return 0;
        }
    }
}
