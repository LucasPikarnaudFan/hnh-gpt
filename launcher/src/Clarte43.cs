// SPDX-License-Identifier: GPL-3.0-or-later
using System.Collections.Generic;
using System;
using System.Threading;
namespace Hnh {
    internal static class Clarte43 {
        static readonly Lazy<long> Card = new Lazy<long>(()=>{
            try{var gpu=Dxgi.Lire();return gpu==null?0:gpu.Memoire;}catch(SystemException){return 0;}
        });
        internal static long Dedicated {get{return Card.Value;}}
        // The helper reports adapter capacity and OS budget, never game usage.
        // One independent reading on opening PC43. No timer or in-game polling.
        static long probeBudget;
        static int started;
        internal static void RecordProbe(int capacityMiB,int budgetMiB){
            long card=Dedicated>>20;
            if(card>0 && budgetMiB>0 && capacityMiB>=budgetMiB &&
                Math.Abs(card-capacityMiB)<=Math.Max(128,card/32))
                Interlocked.Exchange(ref probeBudget,(long)budgetMiB<<20);
        }
        internal static void ProbeOnce(){
            if(Interlocked.Exchange(ref started,1)!=0)return;
            System.Threading.Tasks.Task.Run(()=>{try{DuoSetup.HardwareSummary();}catch(SystemException){}});
        }
        internal static long Budget {get{return Interlocked.Read(ref probeBudget);}}
        // Capacity is only a headroom indicator. No brand-specific performance claims.
        // Use the effective output, including the 1080p override on X.
        internal static int Tier(long bytes,long budget,string serie,string output){
            if(bytes<=0||bytes>(1L<<40))return 0;
            long usable=budget>0?Math.Min(bytes,budget):bytes;
            var wh=(output??"").Trim().ToLowerInvariant().Split('x');
            int width=0,height=0;
            long pixels=wh.Length==2&&int.TryParse(wh[0],out width)&&int.TryParse(wh[1],out height)&&
                width>=640&&width<=16384&&height>=480&&height<=16384?
                (long)width*height:serie=="S"?1920L*1080:2560L*1440;
            int tier=usable<=(6L<<30)?0:usable<=(9L<<30)?1:usable<=(13L<<30)?2:3;
            if(pixels>2560L*1440)tier--;
            if(pixels>3840L*2160)tier--;
            if(pixels>1920L*1080&&tier==1)tier=0;
            return Math.Max(0,tier);
        }
        internal static string Label(int tier){
            return new[]{"Budget réduit","Modéré","Équilibré","Détaillé"}[Math.Min(3,Math.Max(0,tier))];
        }
        internal static int Current(string serie,string output){
            return Tier(Dedicated,Budget,serie,output);
        }
        internal static Dictionary<string,string> Profile(bool dlss,int tier,bool speed){
            var v=Image(false,dlss);
            int t=Math.Max(0,Math.Min(3,tier));
            string shadows=speed||t==0?"low":"medium";
            string light=speed&&t<2||t==0?"low":"medium";
            string secondary=speed||t<2?"low":"medium";
            foreach(var key in new[]{"directional_shadow_quality","local_shadow_quality",
                "rt_directional_shadows","rt_local_shadows"})v[key]=shadows;
            foreach(var key in new[]{"volumetrics_quality","volumetrics_lighting_quality",
                "water_lighting_quality"})v[key]=light;
            foreach(var key in new[]{"shadow_grass_shadows","mirror_quality","shadow_alpha_shadow_quality",
                "water_tessellation_quality"})v[key]=secondary;
            v["shadow_soft_shadows"]=t==0&&speed?"low":"medium";
            v["volumetrics_raymarch_resolution_unclamped"]="off";
            v["directional_screen_space_shadow_quality"]=t==0&&speed?"0":"1";
            v["ssro_sample_count"]=speed||t<2?"2":"4";
            v["shadow_long_shadows"]="off";
            v["shadow_particle_shadows"]=speed||t<3?"off":"on";
            int reflect=speed?0:t<2?0:t==2?1:2;
            v["water_reflection_res_x"]=new[]{"256","512","1024"}[reflect];
            v["water_reflection_res_y"]=new[]{"128","256","512"}[reflect];
            v["water_reflection_ssr"]=speed||t<3?"off":"on";
            v["particle_quality"]=speed&&t<2?"low":"medium";
            return v;
        }
        internal static Dictionary<string,string> Image(bool native,bool dlss){
            var v=new Dictionary<string,string>{
                {"upscaler_mode",native?"native":"quality"},{"upscaler_sharpening",native?"0.25":"0.35"},
                {"motion_blur","off"},{"depth_of_field","off"},{"heat_haze","off"},
                {"vignette","off"},{"aim_vignette","off"},{"dark_edges","off"},
                {"ray_reconstruction","off"},
                {"volumetrics_quality","medium"},{"rt_directional_shadows","medium"},
                {"rt_local_shadows","medium"},{"rt_lod_light_shadows","off"},{"rt_dynamic_shadows","off"}
            };
            if(dlss){v["upscaler_sharpener"]="rcas";v["reflex"]="on";}
            return v;
        }
    }
}
