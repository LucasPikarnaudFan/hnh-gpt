// GPL-3.0. Local 1.9.31 RC3. The detailed clocks are reserved for the isolated bench.
using System;
using System.IO;
using System.Diagnostics;
using System.Linq;
using System.Windows;
using System.Collections.Generic;
namespace Hnh {
    internal static class C1931C {
        internal const string Build=PaquetPublic.Moteur,Id="193103",Hash=PaquetPublic.Sha;
        internal const string External="HNH_GPT_1930_RC2_EXTERNAL";
        internal static string Workspace {get{return Path.Combine(Gpt.ProfileRoot,"versions",Build);}}
        internal static bool Retired {get{return File.Exists(Path.Combine(Workspace,"repli-c21.txt"));}}
        internal static bool Is(PaquetVodka p){return p!=null && MoteurTest.For(p)==MoteurTest.V1931C;}
        internal static void VerifyRoot(string root){
            if(!Chemins.Memes(root,Workspace))throw new IOException("Profil 1.9.31 incohérent.");
            var marker=Path.Combine(root,"serie.txt");
            foreach(string item in new[]{Gpt.Root,Gpt.ProfileRoot,Path.GetDirectoryName(root),root,marker})
                if((File.GetAttributes(item)&FileAttributes.ReparsePoint)!=0)throw new IOException("Lien inattendu.");
            if(File.ReadAllText(marker).Trim()!=C1927.Platform)throw new IOException("Autre console.");
        }
        internal static bool Ready {
            get {
                try{
                    if(!Gpt.Exists(Gpt.ProfileRoot)||!Directory.Exists(Workspace))return false;
                    VerifyRoot(Workspace);return !Retired;
                }catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
            }
        }
        internal static readonly string[] Flags={"LARP_HNH_C31_PSO","LARP_HNH_C31_FINISH","LARP_HNH_C31_RAM","LARP_HNH_C31_VRAM","HNH_GPT_1931_CONSTANTS","HNH_GPT_1931_PARALLEL_READ","LARP_HNH_C32_PC","LARP_HNH_C32_SCHED","LARP_HNH_C32_PIPE","LARP_HNH_C32_VRAM","LARP_HNH_C32_UPLOAD","LARP_HNH_C32_BIND","LARP_HNH_C32_LISTS","LARP_HNH_C32_IO","LARP_HNH_C33_PREP","LARP_HNH_C33_STREAM","LARP_HNH_C33_RAM","LARP_HNH_C33_EARLY_CAP"};
        internal static readonly string[] Translation={"temoin","direct","fluide","reference","rc2","prep","memoire","stream","ram","cap2","cap3","avance"};
        internal static readonly string[] Labels={"Standard","Direct","Fluidité","Réglages RC1","Réglages RC2","Préparation","Mémoire","Textures","RAM","2 envois max","3 envois max","PC avancé"};
        internal static readonly string[] Details={"Sans traduction directe ni traitements C31 à C33.","Traduction directe seule.","Préparation allégée, réglages de fermeture et constantes de la RC1, entretien mémoire adapté à la charge.","Les six options de la RC1 complète, sans les traitements C32 et C33. Le moteur reste la RC3.","Même sélection des traitements PC que la RC2, sans C33.","Mesure la préparation des envois sans les gestionnaires mémoire C33.","Gestion RAM et textures sur les réglages RC1.","Entretien des blocs de textures adapté au budget, sur les réglages RC1.","Réserves de transfert adaptées à la RAM disponible, sur les réglages RC1.","Fluidité avec une limite de deux envois anticipés par image. Essai expérimental.","Fluidité avec une limite de trois envois anticipés par image. Essai expérimental.","Traitements PC de la RC2 avec fermeture RC1 et gestionnaires C33."};
        static readonly string[] Matrix={"000000000000000000","000000000000000000","111111110000001110","111111000000000000","101101111101110000","111111110000001000","111111000000000110","111111000000000100","111111000000000010","111111110000001112","111111110000001113","111101111101111110"};
        static string Policy {get{return Path.Combine(Workspace,"envoi-193103.txt");}}
        static string Translate {get{return Path.Combine(Workspace,"traduction-193103.txt");}}
        internal static int Selection(){return C1925.ReadChoice(Policy,Retired,C1929.Ids);}
        internal static void Save(string v){C1925.StoreChoice(Policy,Retired,C1929.Ids,v);}
        internal static int Mode {get{return C1925.ReadChoice(Translate,Retired,Translation);}}
        internal static void SetDirect(string v){C1925.StoreChoice(Translate,Retired,Translation,v);}
        internal static void Clear(ProcessStartInfo cmd){
            var env=cmd.EnvironmentVariables;
            foreach(string k in env.Keys.Cast<string>().Where(k=>k.StartsWith("LARP_HNH_C33_",StringComparison.OrdinalIgnoreCase)).ToArray())env.Remove(k);
        }
        internal static void Apply(ProcessStartInfo cmd,string id,int mode){
            if(mode<0 || mode>=Translation.Length)throw new IOException("Essai RC3 inconnu.");
            Clear(cmd);
            C1931B.Clear(cmd);
            C1931.Apply(cmd,id,mode>0?1:0);
            var env=cmd.EnvironmentVariables;
            int effective=mode>=2 && env["LARP_HNH_C29_FLOW"]!="1"?1:mode;
            string bits=Matrix[effective];
            for(int i=0;i<Flags.Length;i++)env[Flags[i]]=bits[i].ToString();
            if(effective>=2){
                env.Remove("LARP_COMPACT_TEXTURES");env.Remove("LARP_HNH_COMPACT_9GIO");
            }
        }
        internal static string Requested(ProcessStartInfo cmd){
            var e=cmd.EnvironmentVariables;
            if(e[External]!="1")return "temoin";
            string bits=string.Concat(Flags.Select(k=>e[k]??"?"));
            for(int i=1;i<Matrix.Length;i++)if(bits==Matrix[i])return Translation[i];
            return "inconnu";
        }
        internal static void Configure(ProcessStartInfo cmd){Apply(cmd,C1929.Ids[Selection()],Mode);}
        internal static string Seen(IEnumerable<string> lines){
            bool prep=false, mem=false, enabled=false;
            foreach(string line in lines){
                if(line.Contains("hnh c33 prep=true"))prep=true;
                if(line.Contains("hnh c33 memory cumulative"))mem=true;
                if(line.Contains("hnh c32 pc sched=true"))enabled=true;
            }
            if(prep&&mem)return "Préparation et suivi mémoire observés";
            if(prep)return "Préparation observée";
            if(mem)return "Suivi mémoire observé";
            return enabled?"Planification active":"Pas de compteur C33";
        }
        internal static string Observed(IEnumerable<string> lines){
            bool enabled=false;long completed=0;
            const string tag="hnh c30 external cumulative inline=";
            foreach(var line in lines){
                if(line.Contains("hnh c30 external enabled=true"))enabled=true;
                int at=line.IndexOf(tag,StringComparison.Ordinal);
                long n;
                if(at>=0 && long.TryParse(line.Substring(at+tag.Length).Trim(),out n) && n>completed)completed=n;
            }
            return !enabled?"inconnu":completed>0?completed.ToString(System.Globalization.CultureInfo.InvariantCulture):"initialise";
        }
        internal static string Summary(string request,string actual){
            if(request=="0")return "Témoin";
            if(request!="1")return "Non renseignée";
            long n;
            if(long.TryParse(actual,out n)&&n>0)return "Direct · "+n.ToString("N0")+" fragments traités";
            return actual=="initialise"?"Direct · initialisé, activité non confirmée":"Direct demandé · non vérifié";
        }
    }
    sealed partial class VuePrincipale {
        internal void ShowRC3_193103(){
            if(C1927.Small || !MoteurTest.V1931C.Available || C1931C.Retired || LancementVodka.VodkaTourne())return;
            selection=MoteurTest.V1931C;
            profil191=C1927.Initial(selection);
        }
        internal static FrameworkElement Traduction31C(bool libre,Action<string,string> set){
            int mode=C1931C.Mode;
            bool allowed=libre && !C1931C.Retired, flow=C1929.Ids[C1931C.Selection()]=="pc-flow";
            var row=Ui.RangeeCentree(Ui.Txt("Profil RC3   ",14,"Cyan",true));
            var extras=Ui.RangeeCentree();
            foreach(int j in new[]{2,3,4,0,1,5,6,7,8,9,10,11}){
                int k=j;
                (k<=4?row:extras).Children.Add(Button24("traduction-"+C1931C.Translation[k],C1931C.Labels[k],mode==k,allowed,()=>set("traduction31C",C1931C.Translation[k]),C1931C.Details[k]));
            }
            var summary=mode>=2&&!flow?"Active les quatre gestionnaires dans Flux PC. En attendant, seul le mode Direct est appliqué.":C1931C.Details[mode];
            return Ui.Pile(row,Ui.Note(summary),Ui.Txt("Essais ciblés   ·   Une seule sélection à la fois",13,"Doux"),extras);
        }
    }
}
