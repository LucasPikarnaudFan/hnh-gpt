using System;
using System.IO;
using System.Diagnostics;
using System.Collections.Generic;
using System.Globalization;
using System.Text.RegularExpressions;

namespace Hnh {
    static class C1923 {
        internal static string Workspace {get{return Path.Combine(Gpt.Root,"profils-gpt","1923");}}
        internal const string EngineHash="B0ACC55DAB161B945577FA16BE4A28A2346423E589BE5A0BF5CDFF5D6CB95237";
        internal const string VulkanSl="LARP_HNH_C23_VK_SL";
        internal const string ExplicitProvider="Ancien profil Auto. Désactive la génération, choisis DLSS-G ou FSR puis le multiplicateur.";
        internal static bool Retired {get{return File.Exists(Path.Combine(Workspace,"repli-c21.txt"));}}
        internal static bool Profile(PaquetVodka p){return p!=null && MoteurTest.For(p)?.Choices==true;}
        internal static bool Explicit(string g){return g=="dlss" || g=="fsr" || g=="hnh";}
        internal static bool CanScale(PaquetVodka p,string scaler) {
            if(!Profile(p))return false;
            if(scaler=="dlss")return File.Exists(Path.Combine(p.Bin,"dlss","nvngx_dlss.dll"));
            return scaler=="fsr" && File.Exists(Path.Combine(p.Bin,"fsr","amd_fidelityfx_upscaler_dx12.dll"))
                && File.Exists(Path.Combine(p.Bin,"fsr","amd_fidelityfx_loader_dx12.dll"));
        }
        internal static bool Supports(PaquetVodka p,string g,string level) {
            return Profile(p) && Explicit(g) && Gpt.Possible(p,g,level);
        }
        internal static void Configure(ProcessStartInfo cmd,PaquetVodka p,int mode) {
            var env=cmd.EnvironmentVariables;
            env.Remove(VulkanSl);
            if(!Profile(p) || !MoteurTest.Vulkan1918(mode))return;
            // C1922.Configure has already checked the shared-image route.
            if(env["LARP_HNH_C22_VK_FSR"]!="1")throw new IOException("Image Vulkan non configurée.");
            // Prepare both supported providers before F10, without enabling either.
            if(Gpt.KitC21 && C21.Capacity(p,"dlss")>=2 && env["LARP_STREAMLINE_DIR"]==Gpt.StreamlinePath)
                env[VulkanSl]="1";
        }
        internal static string Requested(IniVodka ini) {
            var g=ini.Valeur("frame_generator");
            if(!Gpt.Gen(ini))return "Désactivée";
            if(!Explicit(g))return "Fournisseur à choisir";
            return (g=="dlss"?"DLSS-G":g=="hnh"?"HNH FG":"FSR")+" ×"+ini.Valeur("frame_generation").TrimEnd('x');
        }
        static bool Counter(string line,string key,out ulong value) {
            var match=Regex.Match(line,@"\b"+key+@"=(\d+)(?=\s|,|$)");
            return ulong.TryParse(match.Groups[1].Value,NumberStyles.None,CultureInfo.InvariantCulture,out value);
        }
        // Only positive SDK evidence on a confirmed shared image is conclusive here.
        // A cumulative counter cannot establish the fraction of frames displayed.
        internal static string Evidence(IEnumerable<string> lines,string output) {
            bool ready=false,observed=false,incident=false;
            ulong previous=0;
            foreach(var l in lines) {
                if(l.Contains("hnh c23 Vulkan Streamline ready"))ready=true;
                if(!l.Contains("hnh c23 DLSS-G Vulkan WSI evidence"))continue;
                ulong extra,rejected;
                if(!ready || !Counter(l,"extra_confirmed",out extra) || !Counter(l,"rejected",out rejected)){
                    incident=true;continue;
                }
                if(extra<previous || rejected!=0)incident=true;
                if(extra>previous)observed=true;
                previous=extra;
            }
            if(output!="vulkan-image")return "sortie-non-confirmee";
            if(incident)return observed?"partiel":"non-confirme";
            if(observed)return "images-rapportees";
            return ready?"module-pret":"non-confirme";
        }
        internal static string Summary(string sl,string fsr) {
            var dlss=sl=="images-rapportees"?"DLSS-G a signalé des images supplémentaires.":
                sl=="partiel"?"DLSS-G a signalé des images avec des incidents.":"";
            var amd=fsr=="paires-confirmees"?"FSR a présenté des paires d’images.":
                fsr=="partiel"?"FSR a présenté des paires avec des incidents.":"";
            return dlss.Length+amd.Length==0?"Aucune génération confirmée sur image Vulkan partagée.":
                (dlss+" "+amd).Trim()+" Multiplicateur effectif à vérifier.";
        }
    }
}
