using System;
using System.IO;
using System.Diagnostics;
using System.Globalization;
using System.Collections.Generic;
using System.Text.RegularExpressions;

namespace Hnh {
    static class C1922 {
        internal static string Workspace {get{return Path.Combine(Gpt.Root,"profils-gpt","1922");}}
        internal const string EngineHash="97908F30BAC36431ECFCAB175F88AD9C14F8B13AD5E1FFD2193B9D3E6310F975";
        internal static bool Retired {get{return File.Exists(Path.Combine(Workspace,"repli-c21.txt"));}}
        internal static bool Profile(PaquetVodka p){return p!=null && MoteurTest.For(p)==MoteurTest.V1922;}
        internal static bool Supports(PaquetVodka p,string generator,string level){
            return Profile(p) && Gpt.Fsr(p) && level=="2x" &&
                (generator=="fsr"||generator=="default"||String.IsNullOrEmpty(generator));
        }
        internal static void Configure(ProcessStartInfo cmd,bool next,int mode) {
            var env=cmd.EnvironmentVariables;
            env.Remove("LARP_HNH_C22_VK_FSR");
            if(!next||!MoteurTest.Vulkan1918(mode))return;
            if(env["HNH_GPT_1919_IMAGE"]!="1"||env["HNH_GPT_1918_VULKAN"]!="1"||
                env["HNH_GPT_C21_SCHEMA"]!="1"||env["HNH_GPT_C21_ROUTE"]!="vulkan-image"||
                env["LARP_HNH_DIRECT_PRESENT"]!="1"||env["LARP_HNH_SL_PRESENT"]!=null)
                throw new IOException("La voie de présentation Vulkan est incompatible.");
            env["LARP_HNH_C22_VK_FSR"]="1";
        }

        // A request, an initialized provider and an accepted pair are different observations.
        internal static string Evidence(IEnumerable<string> lines){
            bool failed=false,ready=false,accepted=false,requested=false,source=false;
            foreach(string l in lines){
                if(l.Contains("hnh c22 Vulkan shared FSR output")) {
                    ready=l.Contains("ready=true");
                    if(!ready)failed=true;
                }
                if(l.Contains("hnh gpt1918 Vulkan unavailable")||l.Contains("hnh gpt1918 Vulkan retirement incomplete"))failed=true;
                if(!l.Contains("hnh c22 FSR Vulkan WSI cumulative"))continue;
                requested=true;
                if(Regex.IsMatch(l,@"\brejected=[1-9]"))failed=true;
                if(Regex.IsMatch(l,@"\bsource_requests=[1-9]"))source=true;
                if(ready && Regex.IsMatch(l,@"\bpairs=[1-9]"))accepted=true;
            }
            if(failed)return accepted?"partiel":"repli";
            if(accepted)return "paires-confirmees";
            if(source||requested)return "non-confirme";
            return ready?"sortie-disponible":"aucune-preuve";
        }
    }
}
