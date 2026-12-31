using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Diagnostics;
using System.Collections.Generic;
using System.Globalization;
using System.Security.Cryptography;

namespace Hnh {
    // Les profils sont explicitement nommés. Une ligne de commande ne fournit jamais un chemin.
    internal sealed class MoteurTest {
        internal readonly string Build, Id, EngineHash;
        internal readonly string[] Modes, Labels, Details;
        internal static readonly MoteurTest V191 = new MoteurTest("1.9.1","191",
            "3BD88B0E0AD815CC142F2DDE9B640BF538DF6BD0271F83DD9AD24081BE182817",
            new[]{"direct8","compute5","sondes8"},new[]{"A   Direct","B   Calcul parallèle","C   Mesures GPU"},
            new[]{"8 fils de rendu","5 fils de rendu","8 fils de rendu avec sondes GPU détaillées"});
        internal static readonly MoteurTest V193 = new MoteurTest("1.9.3","193",
            "D31BC4F355C002B298DF7BA2ADA856A645635AD0CFECBCD06112F7597DF1E5F3",
            new[]{"decale8","direct8","temoin8"},new[]{"A   Présentation décalée","B   Direct","C   Témoin"},
            new[]{"8 fils, une présentation en attente au maximum","8 fils, présentation directe","8 fils, direct sans les quatre optimisations"});
        internal static readonly MoteurTest V195 = new MoteurTest("1.9.5","195",
            "D3F3B2C91B375574C7064E1B6A7D316F40493E60D62CD80EA399E65830E6D61E",
            new[]{"direct8","decale8","priorite8","temoin8"},
            new[]{"A   Direct","B   Décalé","C   Direct + tri","D   Témoin"},
            new[]{"Préparation parallèle et présentation directe","Même préparation, présentation décalée",
                  "Direct, listes lourdes en priorité","Direct, sans les optimisations 1.9.4 et 1.9.5"});
        internal static readonly MoteurTest V1916 = new MoteurTest("1.9.16","1916",
            "32E34E06E2D9024B1C02E1A31892D318C0AC793284B7B5E56F0F3832E99D9FCD",
            new[]{"reactif","fluide","lots","temoin","mesure"},
            new[]{"A   Réactif","B   Fluide","C   Lots GPU","D   Témoin","E   Mesures"},
            new[]{"Souris directe et réveil réactif","Même visée native, reprise adoucie en mode stick",
                  "Comme A avec petites copies groupées sur GPU","Base de commande et réveil classiques",
                  "Comme A avec mesures des commandes"});
        internal static readonly MoteurTest V1918 = new MoteurTest("1.9.18","1918",
            "F6034D9299EB208471759541D90B8B5F6F3E64CB96190F6F56695E10E155658F",
            new[]{"dx12","vulkan","dx12-lots","vulkan-lots","dx12-1080","vulkan-1080","dx12-adaptatif","vulkan-adaptatif"},
            new[]{"A   DirectX 12","A   Vulkan hybride","C   DirectX 12 + lots GPU","C   Vulkan hybride + lots GPU",
                  "1080p écran   ·   DirectX 12","1080p écran   ·   Vulkan hybride",
                  "PC adaptatif   ·   DirectX 12","PC adaptatif   ·   Vulkan hybride"},
            new[]{"Présentation et rendu 3D DirectX 12","Présentation Vulkan, rendu 3D DirectX 12",
                  "Présentation et rendu 3D DirectX 12","Présentation Vulkan, rendu 3D DirectX 12",
                  "Présentation et rendu 3D DirectX 12","Présentation Vulkan, rendu 3D DirectX 12",
                  "Présentation et rendu 3D DirectX 12","Présentation Vulkan, rendu 3D DirectX 12"});
        internal static readonly MoteurTest V1919 = new MoteurTest("1.9.19","1919",
            "DD13898C2B9EE18B0F68644FED58CC66B28E3D8703A876F52EFF977B0D52FD91",
            new[]{"dx12","vulkan","dx12-lots","vulkan-lots","dx12-1080","vulkan-1080","dx12-adaptatif","vulkan-adaptatif"},
            new[]{"A   DirectX 12","A   Vulkan hybride +","C   DirectX 12 + lots GPU","C   Vulkan hybride +   ·   lots GPU",
                  "1080p écran   ·   DirectX 12","1080p écran   ·   Vulkan hybride +",
                  "PC adaptatif   ·   DirectX 12","PC adaptatif   ·   Vulkan hybride +"},
            new[]{"Présentation et rendu 3D DirectX 12","Texture partagée demandée, rendu 3D DirectX 12",
                  "Présentation et rendu 3D DirectX 12","Texture partagée demandée, rendu 3D DirectX 12",
                  "Présentation et rendu 3D DirectX 12","Texture partagée demandée, rendu 3D DirectX 12",
                  "Présentation et rendu 3D DirectX 12","Texture partagée demandée, rendu 3D DirectX 12"});
        // Nouveau profil uniquement. V1919 demeure le témoin signé.
        internal static readonly MoteurTest V1920=new MoteurTest("1.9.20","1920",C21.EngineHash,
            V1919.Modes,V1919.Labels,V1919.Details);
        internal static readonly MoteurTest V1921=new MoteurTest("1.9.21","1921",C1921.EngineHash,
            V1919.Modes,V1919.Labels,V1919.Details);
        internal static readonly MoteurTest V1922=new MoteurTest("1.9.22","1922",C1922.EngineHash,
            V1919.Modes,V1919.Labels,V1919.Details);
        internal static readonly MoteurTest V1923=new MoteurTest("1.9.23","1923",C1923.EngineHash,
            V1919.Modes,V1919.Labels,V1919.Details);
        internal static readonly MoteurTest V1925=new MoteurTest("1.9.25","1925",C1925.EngineHash,
            V1919.Modes,V1919.Labels,V1919.Details);
        internal static readonly MoteurTest V1926=new MoteurTest("1.9.26","1926",C1926.EngineHash,
            V1919.Modes,V1919.Labels,V1919.Details);
        internal static readonly MoteurTest V1927=new MoteurTest(C1927.Build,C1927.Id,C1927.Hash,V1919.Modes,V1919.Labels,V1919.Details);
        internal static readonly MoteurTest V1929=new MoteurTest(C1929.Build,C1929.Id,C1929.Hash,V1919.Modes,V1919.Labels,V1919.Details);
        internal static readonly MoteurTest V1930=new MoteurTest(C1930.Build,C1930.Id,C1930.Hash,V1919.Modes,V1919.Labels,V1919.Details);
        internal static readonly MoteurTest V1931=new MoteurTest(C1931.Build,C1931.Id,C1931.Hash,V1919.Modes,V1919.Labels,V1919.Details);
        internal static readonly MoteurTest V1931B=new MoteurTest(C1931B.Build,C1931B.Id,C1931B.Hash,V1919.Modes,V1919.Labels,V1919.Details);
        internal static readonly MoteurTest V1931C=new MoteurTest(C1931C.Build,C1931C.Id,C1931C.Hash,V1919.Modes,V1919.Labels,V1919.Details);
        internal static readonly MoteurTest V1942=new MoteurTest("1.9.42","1942",Commun42.Sha,V1919.Modes,V1919.Labels,V1919.Details);
        internal static readonly MoteurTest V1943=new MoteurTest("1.9.43","1943",Commun43.Sha,V1919.Modes,V1919.Labels,V1919.Details);
        internal static readonly MoteurTest V1943R3=new MoteurTest("1.9.43 R3","19431",CommunR3.Sha,V1919.Modes,V1919.Labels,V1919.Details);
        internal static readonly MoteurTest V1943R4=new MoteurTest("1.9.43 R4","19434",CommunR4.Sha,V1919.Modes,V1919.Labels,V1919.Details);
        internal static bool Pc43(MoteurTest m){return m==V1943||m==V1943R3||m==V1943R4;}
        internal bool Dual {get{return Pc43(this) || this==V1942 || this==V1927 || this==V1929 || this==V1930 || this==V1931 || this==V1931B || this==V1931C;}}
        internal bool ProfileReady {get{return this==V1943R4?CommunR4.Ready:this==V1943R3?CommunR3.Ready:this==V1943?Commun43.Ready:this==V1942?Commun42.Ready:this==V1931C?C1931C.Ready:this==V1931B?C1931B.Ready:this==V1931?C1931.Ready:this==V1930?C1930.Ready:this==V1929?C1929.Ready:this!=V1927||C1927.Ready;}}
        internal bool SupportsSends {get{return this==V1926 || Dual;}}
        internal bool AllowedPlatform {get{if(this==V1943R4)return !C1927.Small && Gpt.ProfileRoot==Gpt.Root;return Gpt.ProfileRoot==Gpt.Root || (C1927.Small && Dual);}}
        internal bool Choices {get{return this==V1923 || this==V1925 || SupportsSends;}}
        internal bool Modern {get{return this==V1920 || this==V1921 || this==V1922 || Choices;}}
        internal static bool IsModern(MoteurTest m){return m!=null && m.Modern;}
        internal static readonly MoteurTest[] All={V191,V193,V195,V1916,V1918,V1919,V1920,V1921,V1922,V1923,V1925,V1926,V1927,V1929,V1930,V1931,V1931B,V1931C,V1942,V1943,V1943R3,V1943R4};
        internal static bool AnyAvailable {get{return All.Any(m=>m.Available);}}
        internal static int Mode1918(bool vulkan,int profile){return 2*profile+(vulkan?1:0);}
        internal static bool Vulkan1918(int mode){return mode==1 || mode==3 || mode==5 || mode==7;}
        internal static bool Adaptive1918(int mode){return mode==6 || mode==7;}
        internal static bool Lots1918(int mode){return mode==2 || mode==3 || Adaptive1918(mode);}
        internal string OutputSize(int mode){return SharedModes && (mode==4 || mode==5 || Adaptive1918(mode))?"1920x1080":"2560x1440";}
        MoteurTest(string build,string id,string sha,string[] modes,string[] labels,string[] details) {
            Build=build;Id=id;EngineHash=sha;Modes=modes;Labels=labels;Details=details;
        }
        internal string Root {get{if(this==V1943R4)return CommunR4.Workspace;if(this==V1943R3)return CommunR3.Workspace;if(this==V1943)return Commun43.Workspace;if(this==V1942)return Commun42.Workspace;if(this==V1931C)return C1931C.Workspace;if(this==V1931B)return C1931B.Workspace;if(this==V1931)return C1931.Workspace;if(this==V1930)return C1930.Workspace;if(this==V1929)return C1929.Workspace;if(Dual)return C1927.Workspace;if(this==V1926)return C1926.Workspace;if(this==V1925)return C1925.Workspace;if(this==V1923)return C1923.Workspace;if(this==V1922)return C1922.Workspace;if(this==V1921)return C1921.Workspace;if(this==V1920)return C21.Workspace;return Path.Combine(Gpt.Root,"profils-gpt",Id);}}
        internal string Key {get{return "test"+Id;}}
        internal bool SharedModes {get{return this==V1918 || this==V1919 || Modern;}}
        internal bool NewEngine {get{return this==V193 || this==V195 || this==V1916 || SharedModes;}}
        internal bool Deferred(int mode){return this==V193 ? mode==0 : this==V195 && mode==1;}
        internal static MoteurTest For(PaquetVodka p) {
            return All.FirstOrDefault(x=>p.Cle==x.Key && Equal(p.Dossier,x.Root));
        }
        internal static string Original {get{return Gpt.Pack(Gpt.Root);}}
        static void Check(bool valid,string reason) {if(!valid)throw new IOException(reason);}
        static bool Equal(string a,string b){return String.Equals(Path.GetFullPath(a).TrimEnd('\\'),Path.GetFullPath(b).TrimEnd('\\'),StringComparison.OrdinalIgnoreCase);}
        static void Real(string path) {
            Check((File.GetAttributes(path)&FileAttributes.ReparsePoint)==0,"Lien inattendu dans le profil de test.");
        }
        // Préparation en mémoire. Aucun bouton de sélection n'écrit les réglages.
        internal bool PreparePicture(IniVodka ini,int mode) {
            Check(mode>=0 && mode<Modes.Length,"Profil inconnu.");
            Check(String.IsNullOrEmpty(ini.Erreur),"Réglages illisibles sur le profil de test.");
            foreach(var pair in new[]{"frame_generation=off","upscaler=dlss","upscaler_mode=quality","texture_detail=full","reflex=on","frame_rate=60"}) {
                var kv=pair.Split('=');
                if(Modern && (kv[0]=="frame_generation" || kv[0]=="upscaler_mode" || kv[0]=="reflex" || kv[0]=="upscaler" || kv[0]=="frame_rate"))continue;
                if(Dual && kv[0]=="texture_detail" && new[]{"full","1 level down","2 levels down"}.Contains(ini.Valeur(kv[0])))continue;
                Check(ini.Valeur(kv[0])==kv[1],"Le réglage "+kv[0]+" a changé sur la copie de test. Valeur attendue "+kv[1]+".");
            }
            if(Modern) C21.Validate(ini);
            string current=ini.Valeur("resolution");
            Check(current=="2560x1440" || (SharedModes && current=="1920x1080"),"Résolution inattendue sur la copie de test.");
            return current!=OutputSize(mode) && ini.Poser("resolution",OutputSize(mode));
        }
        internal PaquetVodka Inspect(int mode=0) {
            Check(AllowedPlatform,"Cette version ne prend pas en charge le profil actif.");
            if(this==V1943R4)CommunR4.Verifier(Root);else if(this==V1943R3)CommunR3.Verifier(Root);else if(this==V1943)Commun43.Verifier(Root);else if(this==V1942)Commun42.Verifier(Root);else if(this==V1931C)C1931C.VerifyRoot(Root);else if(this==V1931B)C1931B.VerifyRoot(Root);else if(this==V1931)C1931.VerifyRoot(Root);else if(this==V1930)C1930.VerifyRoot(Root);else if(this==V1929)C1929.VerifyRoot(Root);else if(Dual)C1927.VerifyRoot(Root);
            Check(!Equal(Root,Original) && !Equal(Root,Gpt.Root),"La copie de test doit rester séparée.");
            Real(Root);
            foreach(string extra in new[]{"logs","avant-test"}) {
                var d=Path.Combine(Root,extra);
                if(Directory.Exists(d))Real(d);
            }
            var p=new PaquetVodka {Dossier=Root,Nom="HNH GPT "+Build,Cle=Key,NotreBuild=true};
            string game=File.ReadAllText(Path.Combine(Dual?Gpt.Pack(Gpt.ProfileRoot):Original,"game-dir.txt")).Trim().TrimStart('\uFEFF');
            Check(Path.IsPathRooted(game)&&game.IndexOf('"')<0 && game.IndexOfAny(new[]{'\n','\r'})<0,"Dossier de jeu invalide.");
            p.DossierJeu=game;
            Check(File.Exists(Path.Combine(game,"game_scarlett_master.exe")),"Le dossier de jeu du profil solo est indisponible.");
            foreach(string item in new[]{"data","cache","VODKA","VODKA\\dlss","VODKA\\D3D12","VODKA\\shader-replace"}) Real(Path.Combine(Root,item));
            foreach(string f in new[]{p.Reglages,p.Exe,Path.Combine(p.Bin,"D3D12","D3D12Core.dll"),Path.Combine(p.Bin,"bindings.ini")})Real(f);
            if(!Modern || Gpt.KitC21) Real(Path.Combine(Gpt.StreamlinePath,"sl.interposer.dll"));
            if(Directory.Exists(p.Sauvegardes))Real(p.Sauvegardes);
            if(SupportsSends)Check(Hachage.Fichier(Path.Combine(p.Bin,"D3D12","D3D12Core.dll"),null,CancellationToken.None).ToUpperInvariant()==Gpt.CoreHash,"Composant Direct3D incompatible.");
            if(!SupportsSends)Check(Gpt.Cached(p),"Le cache de la copie de test n’est pas prêt.");
            Check(Hachage.Fichier(p.Exe,null,CancellationToken.None).ToUpperInvariant()==EngineHash,"Empreinte du moteur "+Build+" invalide.");
            PreparePicture(new IniVodka(p.Reglages),mode);
            return p;
        }
        internal ProcessStartInfo Command(PaquetVodka p,int mode,Func<Diagnostic> probe=null) {
            Check(For(p)==this && mode>=0 && mode<Modes.Length,"Profil inconnu.");
            Check(!SharedModes || Equal(p.Donnees,Root),"Les données de cette version doivent rester privées.");
            Check(AllowedPlatform,"Mauvaise console sélectionnée.");
            var cmd=GptSession.Command(p,Dual && C1927.Small,new string[0]);
            ApplyProfile(p,cmd,mode,probe);
            return cmd;
        }
        // La prévalidation reste sans sonde. Seule la session de jeu fournit la lecture CPU / RAM.
        static void ConfigurePc1918(ProcessStartInfo cmd,Func<Diagnostic> probe) {
            Diagnostic d=null;
            if(probe!=null){
                try {d=probe();}
                catch(Exception e) when (e is InvalidOperationException || e is System.ComponentModel.Win32Exception ||
                    e is UnauthorizedAccessException || e is System.Security.SecurityException || e is IOException) {}
            }
            if(d==null)d=new Diagnostic();
            var env=cmd.EnvironmentVariables;
            var ci=CultureInfo.InvariantCulture;
            int[] plan=Gpt.Repartition(d) ?? new[]{5,2,2};
            int pages=Gpt.Pages(d);
            bool known=d.RamUtilisable>0 && d.RamLibre>0 && d.RamLibre<=d.RamUtilisable;
            env["LARP_SUBRENDER_WORKERS"]=plan[0].ToString(ci);
            env["LARP_THIN_THREADS"]=plan[1].ToString(ci);
            env["LARP_IN_WORLD_PIPELINE_WORKERS"]=(known?plan[2]:2).ToString(ci);
            env["LARP_ARENA_KEEP"]=(known && pages>0?pages:64).ToString(ci);
            env["LARP_HNH_VRAM"]="auto";
            env.Remove("LARP_KEPT_MIPS_MB");
            env.Remove("LARP_HNH_MIPS");
            if(known && d.RamUtilisable>=(24L<<30) && d.RamLibre>=(6L<<30))
                env["LARP_HNH_MIPS"]="reserve";
        }
        // Ne modifie que l'environnement de ce processus enfant.
        internal void ApplyProfile(PaquetVodka p,ProcessStartInfo cmd,int mode,Func<Diagnostic> probe=null) {
            Check(For(p)==this && mode>=0 && mode<Modes.Length,"Profil inconnu.");
            var env=cmd.EnvironmentVariables;
            foreach(string k in env.Keys.Cast<string>().Where(k=>k.StartsWith("HNH_GPT_",StringComparison.OrdinalIgnoreCase)).ToList())env.Remove(k);
            Check(Equal(cmd.FileName,p.Exe)&&Equal(cmd.WorkingDirectory,p.Bin),"Moteur inattendu.");
            Check(Equal(env["LARP_DATA_DIR"],Path.Combine(Root,"data"))&&Equal(env["LARP_CACHE_DIR"],Path.Combine(Root,"cache")),"Isolation des données impossible.");
            env["LARP_MNK_BINDINGS"]=Path.Combine(p.Bin,"bindings.ini");
            env["LARP_STREAMLINE_DIR"]=Gpt.StreamlinePath;
            env["LARP_HNH_TRIGGER_RAMP_MS"]="40";
            if(Modern) C21.Player(cmd,mode);
            else env["LARP_FRAME_GENERATION"]="0";
            if(Dual)env["HNH_GPT_SERIE"]=C1927.Platform;
            env["LARP_IN_WORLD_PIPELINE_WORKERS"]="4";
            env["LARP_HNH_VRAM"]="auto";
            env["LARP_HNH_RAM_ZLIB"]="eco";
            env["LARP_ARENA_KEEP"]="128";
            env["LARP_HNH_UNE_COPIE_MB"]="512";
            env["LARP_THIN_THREADS"]="8";
            env["LARP_SUBRENDER_WORKERS"]=(!NewEngine && mode==1)?"5":"8";
            env["LARP_ASYNC_COMPUTE"]="1";
            env["LARP_THIN_LARGEST_FIRST"]="0";
            env["LARP_HNH_DIRECT_PRESENT"]="1";
            env.Remove("LARP_HNH_SL_PRESENT");
            foreach(string key in new[]{"LARP_HNH_RAM_TAS","LARP_HNH_FILES_RAM","LARP_HNH_RESERVE_RAM","LARP_HNH_RAM_URGENCE","LARP_HNH_UNE_COPIE","LARP_BG_ECORES","LARP_HNH_THIN_ACTIVE","LARP_HNH_FENETRE","LARP_HNH_PREP_INDEX","LARP_HNH_FLIGHT_INDEX","HNH_GPT_EXP_WATCH_REUSE","HNH_GPT_EXP_PLAN_REUSE","HNH_GPT_EXP_THIN_REFS","HNH_GPT_EXP_WINDOW"})env[key]="1";
            env["LARP_PRELOAD_NO_DEPTH"]="drawn";
            env["LARP_HNH_SONDE_CHARGEMENTS"]="50";
            if(NewEngine || mode!=2){
                env.Remove("LARP_CARD_TIMES");
                env.Remove("LARP_HNH_OS10");
            }
            env["HNH_GPT_PROFILE_"+Id]=Modes[mode];
            if(NewEngine) {
                foreach(string part in new[]{"FIFO","HOST","PIPE","THIN"})
                    env["HNH_GPT_193_"+part]=(this==V195 || this==V1916 || SharedModes || mode<2)?"1":"0";
                if(this==V195){
                    env["LARP_THIN_LARGEST_FIRST"]=mode==2?"1":"0";
                    foreach(string part in new[]{"194_OWNERS","195_WIDE","195_COLD_UPLOAD"})
                        env["HNH_GPT_"+part]=mode==3?"0":"1";
                }
                if(this==V1916 || SharedModes){
                    // La variante écran reprend les commandes de A.
                    int controls=SharedModes?(Lots1918(mode)?2:0):mode;
                    bool active=controls!=3;
                    foreach(string part in new[]{"194_OWNERS","195_WIDE","195_COLD_UPLOAD"})
                        env["HNH_GPT_"+part]="1";
                    env["LARP_HNH_FEED_REVEIL"]=active?"hybride":"mesure";
                    env["HNH_GPT_CAMERA_MODE"]=controls==1?"fluide":active?"direct":"0";
                    env["HNH_GPT_CAMERA_RESUME"]=controls==1?"1":"0";
                    env["HNH_GPT_1916_RAW"]=active?"1":"0";
                    env["HNH_GPT_INPUT_WAKE"]=active?"reactif":"0";
                    env["HNH_GPT_PACING_CAMERA"]=controls==4?"1":"0";
                    env["HNH_GPT_LATENCY_DUREES"]=controls==4?"1":"0";
                    env["HNH_GPT_1916_PACK"]=controls==2?"1":"0";
                    env["LARP_HEAP_SCATTER"]="0";
                    env["LARP_MOUSE_RAW_THREAD"]="1";
                }
                if(SharedModes){
                    env["HNH_GPT_1918_VULKAN"]=Vulkan1918(mode)?"1":"0";
                    if(this==V1919 || Modern){
                        env["HNH_GPT_1919_IMAGE"]=Vulkan1918(mode)?"1":"0";
                        env["HNH_GPT_1919_TIMINGS"]=Vulkan1918(mode) && Adaptive1918(mode)?"1":"0";
                        // Même seuil sur les deux profils adaptatifs pour distinguer travail et attente.
                        env["HNH_GPT_1912_INLINE_MS"]=Adaptive1918(mode)?"20":"0";
                    }
                    bool adaptive=Adaptive1918(mode);
                    env["HNH_GPT_1917_DXIL"]=adaptive?"1":"0";
                    if(adaptive){
                        env["HNH_GPT_1917_TIMES"]="1";
                        ConfigurePc1918(cmd,probe);
                    }
                    env["LARP_RESOLUTION"]=OutputSize(mode);
                }
                if(Deferred(mode)){
                    env.Remove("LARP_HNH_DIRECT_PRESENT");
                    env["LARP_HNH_SL_PRESENT"]="1";
                }
                Check(env["LARP_SUBMIT_AHEAD"]=="1" && env["LARP_HNH_DEUX_ETAGES"]=="1" &&
                    env["LARP_GPU_TIMING"]==null && env["LARP_HNH_GPT_CROISE"]==null,"Profil de présentation incompatible.");
            }
            Check(env["LARP_RESOLUTION"]==OutputSize(mode) && env["LARP_HITCH_MS"]=="20" && env["LARP_HNH_LATENCE"]=="1","Réglages embarqués incomplets.");
            // Le banc dispose de sa commande séparée. Aucun collecteur optionnel pendant le jeu privé.
            if(Modern) {
                foreach(string key in new[]{"LARP_HNH_SONDE_CHARGEMENTS","LARP_HNH_LATENCE","LARP_HNH_LATENCE_CSV",
                    "LARP_HITCH_MS","LARP_MEM_LOG","HNH_GPT_1917_TIMES","HNH_GPT_1919_TIMINGS"})env.Remove(key);
            }
            if(this==V1942 || Pc43(this)){
                C1921.Configure(cmd,false,mode);
                C1922.Configure(cmd,true,mode);
                C1923.Configure(cmd,p,mode);
                Controls24.Configure(cmd,Root);
                if(this==V1943R4)CommunR4.Configurer(cmd,p,mode);else if(this==V1943R3)CommunR3.Configurer(cmd,p,mode,probe!=null);else if(this==V1943)Commun43.Configurer(cmd,p,mode,probe!=null);else Commun42.Configurer(cmd,p,mode,probe!=null);
                return;
            }
            C1921.Configure(cmd,this==V1921 || this==V1922 || Choices,mode,this==V1922,this==V1923,this==V1925,this==V1926,this==V1927,this==V1929,this==V1930,this==V1931,this==V1931B,this==V1931C);
            C1922.Configure(cmd,this==V1922 || Choices,mode);
            C1923.Configure(cmd,p,mode);
            if(Choices)Controls24.Configure(cmd,Root);
            C1925.Configure(cmd,this==V1925 || SupportsSends,this==V1926,this==V1927,this==V1929,this==V1930,this==V1931,this==V1931B,this==V1931C);
            C1929.Clear(cmd);
            C1930.Clear(cmd);
            C1931.Clear(cmd);
            C1931B.Clear(cmd);
            C1931C.Clear(cmd);
            if(this==V1931C)C1931C.Configure(cmd);
            else if(this==V1931B)C1931B.Configure(cmd);
            else if(this==V1931)C1931.Configure(cmd);
            else if(this==V1930)C1930.Configure(cmd);
            else if(this==V1929)C1929.Configure(cmd,C1929.Ids[C1929.Selection()]);
            else C1926.Configure(cmd,SupportsSends,Dual);
        }
        static void Guard() {
            Check(!LancementVodka.VodkaTourne(),"Une autre partie est déjà en cours.");
            Check(!File.Exists(@"C:\GTA6-PC\journal\banc\BANC-EN-COURS")&&!Directory.Exists(@"C:\GTA6-PC\journal\banc\BANC-EN-COURS"),"Le banc de mesure est occupé.");
        }
        string Backup() {
            var dir=Path.Combine(Root,"avant-test",DateTime.Now.ToString("yyyyMMdd-HHmmss")+"-"+Guid.NewGuid().ToString("N").Substring(0,6));
            CopyTree(Path.Combine(Root,"data"),Path.Combine(dir,"data"));
            return dir;
        }
        internal static void CopyTree(string from,string to) {
            Real(from);
            Directory.CreateDirectory(to);
            foreach(string f in Directory.GetFiles(from)){
                Real(f);
                var dest=Path.Combine(to,Path.GetFileName(f));
                File.Copy(f,dest,false);
                Check(Hachage.Fichier(f,null,CancellationToken.None)==Hachage.Fichier(dest,null,CancellationToken.None),"Sauvegarde de test non vérifiée.");
            }
            foreach(string d in Directory.GetDirectories(from))CopyTree(d,Path.Combine(to,Path.GetFileName(d)));
        }
        internal bool Available {
            get {return EngineHash.Length==64 && AllowedPlatform && ProfileReady && File.Exists(Path.Combine(Root,"VODKA","vodka.exe")) && Directory.Exists(Path.Combine(Root,"data")) && Directory.Exists(Path.Combine(Root,"cache"));}
        }
        internal string Logs {get{return Path.Combine(Root,"logs");}}
        internal string SessionArguments(int mode) {
            Check(mode>=0 && mode<Modes.Length,"Profil inconnu.");
            Check(AllowedPlatform,"Console non prise en charge.");return GptSession.Flag+" "+C1927.Platform+" "+Id+"-"+Modes[mode];
        }
        internal LancementVodka.Commande Request(PaquetVodka p,int mode) {
            Check(Available && p.Cle==Key && Equal(p.Dossier,Root) && mode>=0 && mode<Modes.Length,"Profil de test indisponible.");
            return new LancementVodka.Commande {Programme=Chemins.Exe,Arguments=SessionArguments(mode),Dossier=p.Bin};
        }
        internal int Parse(string[] args) {
            if(args.Length!=3||args[0]!=GptSession.Flag||!AllowedPlatform||args[1]!=C1927.Platform)return -1;
            return Array.FindIndex(Modes,m=>args[2]==Id+"-"+m);
        }
        // Exécuté par le processus de session sous le même verrou que le solo.
        internal int Run(int mode) {
            if(!Available || mode<0 || mode>=Modes.Length)return 43;
            Guard();
            var p=Inspect(mode);
            var ticket=Environment.GetEnvironmentVariable(Hunter23.Ticket);
            if(this==V1943 && ticket!=null)return Hunter23.Run(p,mode,ticket);
            var cmd=Command(p,mode,Diagnostiquer.RessourcesJeu);
            if(Modern) C21.Launchable(p,mode);
            try{Backup();}catch(IOException){return 45;}catch(UnauthorizedAccessException){return 45;}
            Guard();
            if(SharedModes){
                // Sous le verrou de session et après la copie de sécurité. Conserver les autres choix F10.
                Real(p.Data);Real(p.Reglages);
                var ini=new IniVodka(p.Reglages);
                Check(ini.Existe,"Réglages du profil privé absents.");
                if(PreparePicture(ini,mode)){
                    Gpt.Atomic(p.Reglages,Encoding.UTF8.GetBytes(ini.Texte()));
                    var written=new IniVodka(p.Reglages);
                    Check(written.Existe && !PreparePicture(written,mode),"Résolution de sortie non vérifiée.");
                }
                if(this==V1943R4)Objectif60.AvantPartie(p.Reglages,false,Logs,false);
                Guard();
            }
            if(this==V1943R4){CommunR4.ControlerSolo(cmd);CommunR4.PreparerMesures(cmd);}else if(Pc43(this))Commun43.ControlerSolo(cmd);else if(this==V1942)Commun42.ControlerSolo(cmd);
            return GptSession.Execute(p,cmd,"off");
        }
    }
}
