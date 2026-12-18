using System;
using System.IO;
using System.Threading;
using System.Text;
using System.Threading.Tasks;
using System.Linq;
using System.Diagnostics;
namespace Hnh {
    // Une version peut être choisie indépendamment du profil console.
    internal static class C1927 {
        internal const string Build=PaquetPublic.Moteur, Id="1927";
        internal const string Hash=PaquetPublic.Sha;
        internal static bool Small { get {return Gpt.ProfileRoot==Gpt.ProfileS;} }
        internal static string Platform {get{return Small?"S":"X";}}
        internal static string Workspace {get{return Path.Combine(Gpt.ProfileRoot,"versions",Build);}}
        internal static string Binary {get{return Gpt.LabExe;}}
        internal static bool CanPrepare {get{return Gpt.Exists(Gpt.ProfileRoot) && Gpt.LabPresent && !Directory.Exists(Workspace);}}
        internal static bool Retired {get{return File.Exists(Path.Combine(Workspace,"repli-c21.txt"));}}
        internal static bool Is(PaquetVodka p){return p!=null && MoteurTest.For(p)==MoteurTest.V1927;}
        internal static int Initial(MoteurTest engine){
            if(engine==V && Small)return 6;
            return engine==MoteurTest.V1922 || (engine!=null&&engine.Choices)?1:0;
        }
        static MoteurTest V {get{return MoteurTest.V1927;}}
        static void Require(bool ok,string reason){if(!ok)throw new IOException(reason);}
        static void Real(string file){
            Require((File.GetAttributes(file)&FileAttributes.ReparsePoint)==0,"Lien inattendu dans le profil ou le moteur.");
        }
        static void Verify(string file){
            Real(file);
            Require(String.Equals(Hachage.Fichier(file,null,CancellationToken.None),Hash,StringComparison.OrdinalIgnoreCase),"Empreinte du moteur "+Build+" invalide.");
        }
        internal static void VerifyRoot(string root){
            Require(Chemins.Memes(root,Workspace),"Cette version appartient à un autre profil.");
            Real(Gpt.Root);Real(Gpt.ProfileRoot);Real(Path.GetDirectoryName(root));Real(root);
            string marker=Path.Combine(root,"serie.txt");Real(marker);
            Require(File.ReadAllText(marker).Trim()==Platform,"Profil de console incohérent.");
        }
        internal static bool Ready {
            get {
                try {if(!Gpt.Exists(Gpt.ProfileRoot)||!Directory.Exists(Workspace))return false;
                    VerifyRoot(Workspace);return !Retired;
                }catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
            }
        }
        internal static void Picture(string path,bool small,bool rtx,bool fsr) {
            var cfg=new IniVodka(path);
            cfg.PoserImage(ImageVodka.De(small?"1080q":"1440"));
            cfg.Poser("upscaler",rtx?"dlss":fsr?"fsr":"off");
            cfg.Poser("frame_generation","off");
            cfg.Poser("frame_generator",rtx?"dlss":"fsr");
            cfg.Poser("frame_rate","60");
            cfg.Poser("reflex",rtx?"on":"off");
            cfg.Poser("texture_detail",small?"1 level down":"full");
            cfg.Ecrire();
        }
        internal static void InitPicture(string path,string bin,bool small) {
            bool rtx=false;
            try {var dx=Dxgi.Lire();rtx=dx!=null && dx.Fabricant==0x10de && (dx.Nom??"").IndexOf("RTX",StringComparison.OrdinalIgnoreCase)>=0;}
            catch(Exception e) when (e is InvalidOperationException || e is System.Runtime.InteropServices.COMException || e is IOException){}
            rtx=rtx && File.Exists(Path.Combine(bin,"dlss","nvngx_dlss.dll"));
            bool fsr=new[]{"amd_fidelityfx_upscaler_dx12.dll","amd_fidelityfx_loader_dx12.dll"}.All(n=>File.Exists(Path.Combine(bin,"fsr",n)));
            Picture(path,small,rtx,fsr);
        }
        internal static string Selected() {
            var file=Path.Combine(Gpt.Root,"profil.txt");
            if(!File.Exists(file))return "X";
            string text=File.ReadAllText(file).Trim();
            return text=="S"||text=="X"?text:"";
        }
        internal static bool Enter(string platform){
            if((platform!="X"&&platform!="S") || platform!=Selected())return false;
            var target=platform=="S"?Gpt.ProfileS:Gpt.Root;
            if(!Gpt.Exists(target))return false;
            Gpt.ProfileRoot=target;return true;
        }
        internal static void InstallLocal(string expected) {
            bool acquired;
            using(var gate=new Mutex(true,"HNH-GPT-session",out acquired)){
                Require(acquired && !LancementVodka.VodkaTourne(),"Une session est en cours.");
                Require(expected==Platform && expected==Selected() && CanPrepare,"Sélection de profil modifiée ou version déjà présente.");
                var packaged=Binary;
                Gpt.MakeFolder(Gpt.EngineDir);Verify(packaged);
                string target=Workspace,versions=Path.GetDirectoryName(target);
                Real(Gpt.Root);Real(Gpt.ProfileRoot);
                Directory.CreateDirectory(versions);Real(versions);
                string source=Path.Combine(Gpt.Pack(Gpt.ProfileRoot),"VODKA");
                Real(Path.GetDirectoryName(Gpt.Pack(Gpt.ProfileRoot)));Real(Gpt.Pack(Gpt.ProfileRoot));Real(source);
                string temp=Path.Combine(versions,"preparation-"+Guid.NewGuid().ToString("N"));
                Directory.CreateDirectory(temp);Real(temp);
                string bin=Path.Combine(temp,"VODKA");
                Directory.CreateDirectory(bin);
                Gpt.InstallProfileTools(source,bin);
                Verify(Path.Combine(bin,"vodka.exe"));
                foreach(string name in new[]{"cache","logs","avant-test","data"})Directory.CreateDirectory(Path.Combine(temp,name));
                InitPicture(Path.Combine(temp,"data",Vodka.Titre,"settings.ini"),bin,Small);
                File.WriteAllText(Path.Combine(temp,"serie.txt"),expected,Encoding.ASCII);
                File.WriteAllText(Path.Combine(temp,"memoire-1927.txt"),"both",Encoding.ASCII);
                File.WriteAllText(Path.Combine(temp,"envoi-1927.txt"),"off",Encoding.ASCII);
                File.WriteAllText(Path.Combine(temp,"essai-1921.txt"),"off",Encoding.ASCII);
                Require(expected==Selected() && expected==Platform && !LancementVodka.VodkaTourne(),"Contexte de jeu modifié.");
                Directory.Move(temp,target);
            }
        }
    }
    sealed partial class VuePrincipale {
        async Task Preparer1927(){
            if(VerrouVersion||!C1927.CanPrepare)return;
            var expected=C1927.Platform;
            if(!await Demander("Préparer "+C1927.Build+" pour "+Gpt.ProfileName+" ?",
                "Ce profil démarre avec des sauvegardes et un cache vides. Tes parties restent accessibles dans leur profil actuel.",
                "Préparer","Annuler"))return;
            bool ok=await Travailler("Préparation du profil "+Gpt.ProfileName,false,(suivi,a)=>{C1927.InstallLocal(expected);return true;});
            if(ok && expected==C1927.Platform && MoteurTest.V1927.Available)ChoisirMoteur(MoteurTest.V1927);
            else Rafraichir();
        }
    }
}
