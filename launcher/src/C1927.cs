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
        internal const string Build="1.9.27", Id="1927";
        internal const string Hash="08C77C7330D858D05339A65DFDF1AC70480AEA0F179E0D2B5992D93813C68C94";
        internal static bool Small { get {return Gpt.ProfileRoot==Gpt.ProfileS;} }
        internal static string Platform {get{return Small?"S":"X";}}
        internal static string Workspace {get{return Path.Combine(Gpt.ProfileRoot,"versions",Build);}}
        internal static bool Retired {get{return File.Exists(Path.Combine(Workspace,"repli-c21.txt"));}}
        internal static bool Is(PaquetVodka p){return p!=null && MoteurTest.For(p)==MoteurTest.V1927;}
        internal static int Initial(MoteurTest engine){
            if(engine!=null && engine.Dual && Small)return 6;
            if(MoteurTest.Pc43(engine))return Small?4:0;
            if(engine==MoteurTest.V1942)return 0;
            return engine==MoteurTest.V1922 || (engine!=null&&engine.Choices)?1:0;
        }
        static void Require(bool ok,string reason){if(!ok)throw new IOException(reason);}
        static void Real(string file){
            Require((File.GetAttributes(file)&FileAttributes.ReparsePoint)==0,"Lien inattendu dans le profil ou le moteur.");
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
            try {var dx=Gpt.CarteGeneration.Value;rtx=dx!=null && dx.Fabricant==0x10de && (dx.Nom??"").IndexOf("RTX",StringComparison.OrdinalIgnoreCase)>=0;}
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
    }
}
