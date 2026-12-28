// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Diagnostics;
using System.Threading;
using System.Threading.Tasks;
using System.Collections.Generic;
using System.Windows;

namespace Hnh {
    // PC43 R4 est réservé au solo sur Series X en DirectX 12.
    static class CommunR4 {
        internal const string Sha=PaquetPublic.R4;
        internal const string Generation="Choisis la génération d’images ici ou avec F10 en jeu. Si DLSS-G était désactivé au démarrage, relance la partie pour l’activer.";
        internal static string Workspace {get{return Path.Combine(Gpt.Root,"PC43-R4","Solo-X");}}
        internal static bool Retired {get{return File.Exists(Path.Combine(Workspace,"repli-c21.txt"));}}
        static void Exiger(bool ok,string s){if(!ok)throw new IOException(s);}
        static void Local(string file){for(string p=Path.GetFullPath(file);p!=null;p=Path.GetDirectoryName(p))Gpt.Plain(p);}
        internal static void Verifier(string dir){
            Exiger(!Retired && !C1927.Small && Chemins.Memes(dir,Workspace),"Emplacement du profil 1.9.43 R4 invalide.");
            var marker=Path.Combine(dir,"serie.txt");Local(marker);
            Exiger(File.ReadAllText(marker).Trim()=="X","Le profil de jeu appartient à une autre console.");
        }
        internal static bool Ready {get{
            try{if(C1927.Small||!Gpt.Exists(Gpt.ProfileRoot)||!Directory.Exists(Workspace))return false;
                Verifier(Workspace);return true;}
            catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }}
        internal static bool Offered {get{return !C1927.Small && Gpt.ProfileRoot==Gpt.Root &&
            Gpt.Exists(Gpt.ProfileRoot) && Gpt.LabPresent && !Directory.Exists(Workspace) && !File.Exists(Workspace);}}
        internal static void Creer(string expected){
            bool created;
            using(var gate=new Mutex(true,"HNH-GPT-session",out created)){
                Exiger(created&&Offered&&!LancementVodka.VodkaTourne()&&C1927.Platform==expected&&C1927.Selected()==expected,
                       "Attends la fin de la partie puis vérifie la console.");
                var src=CommunR3.Ready?CommunR3.Workspace:Commun43.Ready?Commun43.Workspace:Commun42.Ready?Commun42.Workspace:Gpt.Pack(Gpt.ProfileRoot);
                string target=Workspace,dir=Path.GetDirectoryName(target);
                Gpt.MakeFolder(dir);Local(src);
                string stage=Path.Combine(dir,"preparation-r4-"+Guid.NewGuid().ToString("N"));
                Gpt.MakeFolder(stage);
                foreach(string part in new[]{"logs","cache","avant-test","VODKA"})Gpt.MakeFolder(Path.Combine(stage,part));
                string bin=Path.Combine(stage,"VODKA");
                Gpt.InstallProfileTools(Path.Combine(Gpt.Pack(Gpt.ProfileRoot),"VODKA"),bin,r4:true);
                string title=Path.Combine(stage,"data",Vodka.Titre);
                Gpt.MakeFolder(title);
                foreach(string part in new[]{"saves","storage"}){
                    var original=Path.Combine(src,"data",Vodka.Titre,part);
                    if(Directory.Exists(original)){Local(original);CommunR3.Copier(original,Path.Combine(title,part));}
                }
                C1927.InitPicture(Path.Combine(title,"settings.ini"),bin,C1927.Small);
                File.WriteAllText(Path.Combine(stage,"serie.txt"),expected,Encoding.ASCII);
                Exiger(Offered&&!LancementVodka.VodkaTourne()&&C1927.Platform==expected&&C1927.Selected()==expected&&Workspace==target,"Console modifiée.");
                Local(stage);Directory.Move(stage,target);
            }
        }
        static readonly string[] Un={"NO_COLOR","LARP_MINIDUMP","LARP_HNH_FLIP","LARP_HNH_PLAFOND","LARP_NO_TEARING",
            "HNH_GPT_C21_SCHEMA","LARP_MOUSE_RAW_THREAD","LARP_NO_MODS","LARP_OPT_RELEASE_HELD","LARP_OPT_VIEW_MIRROR",
            "LARP_HEAP_DIRECT","LARP_OBJECT_DIRECT","LARP_SUBMIT_AHEAD","LARP_HNH_ENVOI_COUPE","LARP_BG_ECORES","LARP_ASYNC_COMPUTE",
            "LARP_HNH_FENETRE","HNH_GPT_EXP_WINDOW","LARP_DEFER_LISTS","LARP_PIPELINE_RECOVERY","LARP_ASYNC_RESIDENT",
            "LARP_UPLOAD_ARENA_SHARED","LARP_UPLOAD_ARENA_AHEAD","LARP_UPLOAD_HEAP_RETAIN","LARP_HEAP_GROW_ONE",
            "LARP_HNH_DEUX_ETAGES","HNH_PC43_C23_LAZY","LARP_HNH_PILOTE_ECONOMES","LARP_HNH_LISTES_ECONOMES","LARP_HNH_COEUR_RT",
            "LARP_HNH_ENREG_ECONOMES","LARP_HNH_ENVOI_ENTIER","LARP_HNH_RENDU_HAUT","LARP_HNH_ANNONCES_PAR_BANDE","LARP_HNH_STRUCTURES_DERRIERE","LARP_HNH_OBJETS_RANGES","LARP_HNH_LECTURES_NUES","LARP_HNH_COULEUR_SAINE"};
        static readonly string[] Zero={"LARP_PERF_OVERLAY","LARP_ULTRAWIDE","HNH_GPT_PACING_CAMERA","HNH_GPT_LATENCY_DUREES",
            "HNH_GPT_1916_PACK","HNH_GPT_1918_VULKAN","HNH_GPT_1919_IMAGE","HNH_GPT_1912_INLINE_MS","HNH_GPT_1917_DXIL",
            "LARP_THIN_LARGEST_FIRST","LARP_HEAP_SCATTER","LARP_THIN_TRACE_MS","LARP_HNH_R3_REVEILS","LARP_HNH_C31_RAM",
            "LARP_HNH_C31_VRAM","LARP_GPU_DETILE","LARP_P11_SPLIT"};
        static readonly string[] Valeurs={"LARP_LOG=info","LARP_RT=hardware","LARP_PRELOAD_NO_DEPTH=drawn","LARP_SUBRENDER_WORKERS=8",
            "LARP_THIN_THREADS=8","LARP_IN_WORLD_PIPELINE_WORKERS=4","HNH_GPT_C21_ROUTE=dxgi","HNH_GPT_SERIE=X",
            "HNH_GPT_1942_MODE=solo","HNH_GPT_1942_ROAD=8"};
        // Les chemins du profil et les choix du joueur, posés avant par le launcher. Tout le reste vient des listes ci-dessus.
        static readonly string[] Gardes={"LARP_GAME_DIR","LARP_CACHE_DIR","LARP_DATA_DIR","LARP_SHADER_REPLACE","LARP_DLSS_PATH",
            "LARP_FSR_PATH","LARP_XESS_PATH","LARP_MNK_BINDINGS","LARP_RESOLUTION","LARP_HNH_FPS_Y_PERCENT","LARP_HNH_TRIGGER_RAMP_MS",
            "HNH_GPT_CAMERA_MODE","HNH_GPT_CAMERA_RESUME","HNH_GPT_1916_RAW","HNH_GPT_INPUT_WAKE"};
        // Le mode essais : le moteur allume et éteint à tour de rôle des réglages pas encore jugés, garde ceux qui font gagner
        // du temps, et note chaque image dans le profil. Éteint, rien de tout cela n’est demandé au moteur.
        const string AJuger="renforts";
        static string DossierEssais {get{return Path.Combine(Workspace,"essais");}}
        static string Repere {get{return Path.Combine(DossierEssais,"mode-essais.txt");}}
        internal static bool Essais {get{
            if(!File.Exists(Repere))return false;
            Local(Repere);
            return new FileInfo(Repere).Length<=8 && File.ReadAllText(Repere).Trim()=="1";
        }}
        internal static void ChoisirEssais(bool on){
            Verifier(Workspace);
            Directory.CreateDirectory(DossierEssais);Local(DossierEssais);
            if(File.Exists(Repere))Local(Repere);
            Gpt.Atomic(Repere,Encoding.ASCII.GetBytes(on?"1":"0"));
        }
        static void Mesurer(System.Collections.Specialized.StringDictionary env,PaquetVodka p){
            var ini=new IniVodka(p.Reglages);
            string images=Gpt.Gen(ini)?(ini.Valeur("frame_generator")??"auto")+"-"+(ini.Valeur("frame_generation")??"auto"):"reelles";
            string dir=Path.Combine(DossierEssais,DateTime.Now.ToString("yyyyMMdd-HHmmss")+"-"+Guid.NewGuid().ToString("N").Substring(0,4));
            env["LARP_HNH_ESSAIS"]=AJuger;
            env["LARP_HNH_ESSAIS_CSV"]=Path.Combine(dir,"essais.csv");
            // Ce qui est gagné avec un moteur et une génération d’images ne vaut que pour eux.
            env["LARP_HNH_ESSAIS_JUGE"]=Path.Combine(DossierEssais,"juge-"+Sha.Substring(0,8)+"-"+
                new string(images.Where(c=>Char.IsLetterOrDigit(c)||c=='-').ToArray())+".txt");
            env["LARP_HNH_LATENCE"]="1";env["LARP_HNH_LATENCE_CSV"]=Path.Combine(dir,"latence.csv");
            env["LARP_HNH_LONGUES"]=Path.Combine(dir,"longues.csv");
            env["LARP_HNH_CHEMIN"]=Path.Combine(dir,"chemin.csv");env["LARP_HNH_CHEMIN_FENETRE"]="1/300";
            env["LARP_LIGHTING_PROF"]="1";env["HNH_GPT_197_STAGES"]="8";env["LARP_CARD_TIMES"]="echantillon:300";
            env["LARP_HNH_SONDE_CHARGEMENTS"]="35";
        }
        // Le dossier des mesures n’existe que pour une partie qui part vraiment.
        internal static void PreparerMesures(ProcessStartInfo cmd){
            string csv=cmd.EnvironmentVariables["LARP_HNH_ESSAIS_CSV"];
            if(String.IsNullOrEmpty(csv))return;
            string dir=Path.GetDirectoryName(csv);
            Local(DossierEssais);Directory.CreateDirectory(dir);
            File.Copy(Path.Combine(Workspace,"data",Vodka.Titre,"settings.ini"),Path.Combine(dir,"settings-depart.ini"),false);
        }
        static readonly string[] Familles={"LARP_","HNH_","C22_","VICTORY_","VODKA_"};
        internal static void Configurer(ProcessStartInfo cmd,PaquetVodka p,int mode){
            Exiger(mode==0,"Cette version joue en DirectX 12 et en 1440p. Choisis DirectX 12.");
            var env=cmd.EnvironmentVariables;
            var gardes=new Dictionary<string,string>();
            foreach(string k in Gardes){
                Exiger(!String.IsNullOrEmpty(env[k]),"Réglage "+k+" absent.");
                gardes[k]=env[k];
            }
            // Absent si le module NVIDIA manque ou s’il a changé (C21.Player).
            string kit=env["LARP_STREAMLINE_DIR"];
            foreach(string k in env.Keys.Cast<string>().Where(k=>Familles.Any(f=>k.StartsWith(f,StringComparison.OrdinalIgnoreCase))).ToArray())env.Remove(k);
            foreach(string k in Un)env[k]="1";
            foreach(string k in Zero)env[k]="0";
            foreach(string v in Valeurs){int i=v.IndexOf('=');env[v.Substring(0,i)]=v.Substring(i+1);}
            foreach(var kv in gardes)env[kv.Key]=kv.Value;
            env["HNH_GPT_PROFILE_"+MoteurTest.V1943R4.Id]=MoteurTest.V1943R4.Modes[mode];
            // Le module NVIDIA reste sur le disque tant que DLSS-G n’est pas demandé au départ.
            if(!String.IsNullOrEmpty(kit)){env["LARP_STREAMLINE_DIR"]=kit;env["LARP_HNH_KIT_PARESSEUX"]="1";env["LARP_HNH_FG_MAX"]=Gpt.MaxGeneration(p,"dlss").ToString(System.Globalization.CultureInfo.InvariantCulture);}
            string warm=CommunR3.Historique43(Path.Combine(Workspace,"cache"))?"1":"0";
            env["LARP_LAZY_PIPELINES"]=warm;env["LARP_LAZY_DRAWN_REPLAY"]=warm;
            if(Essais)Mesurer(env,p);
            Exiger(Chemins.Memes(p.Dossier,Workspace) && Chemins.Memes(cmd.FileName,p.Exe)
                && Chemins.Memes(env["LARP_DATA_DIR"],Path.Combine(Workspace,"data"))
                && Chemins.Memes(env["LARP_CACHE_DIR"],Path.Combine(Workspace,"cache")),"Isolation solo impossible.");
        }
        static string Reponse(ProcessStartInfo cmd,string question){
            var c=new ProcessStartInfo(cmd.FileName,question){
                UseShellExecute=false,CreateNoWindow=true,WorkingDirectory=cmd.WorkingDirectory,
                RedirectStandardOutput=true,RedirectStandardError=true
            };
            c.EnvironmentVariables.Clear();
            foreach(string k in cmd.EnvironmentVariables.Keys)c.EnvironmentVariables[k]=cmd.EnvironmentVariables[k];
            using(var t=Process.Start(c)){
                if(!t.WaitForExit(8000)){try{t.Kill();}catch(InvalidOperationException){}throw new IOException("Délai du contrôle R4 dépassé.");}
                Exiger(t.ExitCode==0,"Le moteur R4 refuse ses réglages. Aucun lancement.");
                return t.StandardOutput.ReadToEnd().Trim();
            }
        }
        // Deux questions au moteur, sans ouvrir le jeu : les réglages légers sont en place, et le profil est bien le solo.
        internal static void ControlerSolo(ProcessStartInfo cmd){
            Exiger(Reponse(cmd,"--hnh-pc43-check")=="HNH PC43 policy 0","Les réglages légers du moteur R4 ne sont pas en place.");
            Exiger(Reponse(cmd,"--hnh-solo-check")=="HNH 1.9.42 SOLO X ready","Le moteur refuse ce profil solo. Aucun lancement.");
        }
        // Contrôle sans fenêtre et sans jeu. Écrit dans le profil les réglages que la partie recevra.
        internal static int Controler(){
            if(LancementVodka.VodkaTourne())return 60;
            var m=MoteurTest.V1943R4;
            if(!m.Available)return 61;
            var p=m.Inspect(0);
            C21.Launchable(p,0);
            var cmd=m.Command(p,0);
            ControlerSolo(cmd);
            var env=cmd.EnvironmentVariables;
            var rows=env.Keys.Cast<string>().Select(k=>k.ToUpperInvariant()).Where(k=>k=="NO_COLOR"||Familles.Any(f=>k.StartsWith(f,StringComparison.Ordinal)))
                .OrderBy(k=>k,StringComparer.Ordinal).Select(k=>k+"="+env[k]).ToList();
            rows.Insert(0,"# "+DateTime.Now.ToString("dd/MM/yyyy HH:mm:ss")+"   "+Path.GetFileName(cmd.FileName)+" "+cmd.Arguments);
            Gpt.Atomic(Path.Combine(Workspace,"reglages-r4.txt"),new UTF8Encoding(false).GetBytes(String.Join("\r\n",rows)+"\r\n"));
            return 0;
        }
    }
    // « Les plus beaux » : un clic pose ces valeurs dans les réglages de PC43 R4, l’autre clic remet celles d’avant. La copie
    // « settings.ini.mes-reglages » fait foi : tant qu’elle est là, le préréglage est allumé. Ce qui change ailleurs entre-temps
    // (F10, page des réglages) reste.
    static class PlusBeaux {
        static readonly string[] Image={"upscaler_mode=native","texture_detail=full","draw_scale=125%"};
        // Les rayons au niveau de la PS5 Pro, au-dessus pour les reflets et la lumière. « default » : la valeur du jeu.
        static readonly string[] Avances={
            "bvh_quality=ultra","rt_directional_shadows=high","rt_local_shadows=high","rt_lod_light_shadows=on",
            "rt_dynamic_shadows=on","shadow_alpha_shadow_quality=high","global_illumination_quality=ultra",
            "reflection_quality=ultra","lighting_quality=high","volumetrics_quality=default","volumetrics_lighting_quality=high",
            "mirror_quality=ultra","subsurface_scatter_quality=high","particle_quality=high","water_reflection_res_x=1024",
            "water_reflection_res_y=512","lens_flares_screen_res_div_exponent=1","pom_quality=high","shadow_grass_shadows=high",
            "grass_lod=1.5","tree_quality=high","imposter_quality=high","fur_display_quality=high","vehicle_hd_count=4",
            "weapon_max_texture_quality=ultra"};
        static string Garde(PaquetVodka p){return p.Reglages+".mes-reglages";}
        internal static bool Allume(PaquetVodka p){return File.Exists(Garde(p));}
        static string Cle(string v){return v.Substring(0,v.IndexOf('='));}
        static string Valeur(string v){return v.Substring(v.IndexOf('=')+1);}
        static IniVodka Lire(string file){
            Gpt.Plain(file);
            var ini=new IniVodka(file);
            if(!ini.Existe||ini.Erreur.Length>0)throw new IOException("Réglages illisibles.");
            return ini;
        }
        // Le texte sans les lignes de ces clés. Le reste ne bouge pas.
        static string Sans(string texte,string[] cles){
            string fin=texte.Contains("\r\n")?"\r\n":"\n";
            return String.Join(fin,texte.Split(new[]{fin},StringSplitOptions.None).Where(l=>{
                string t=l.Trim('\uFEFF',' ','\t');int i=t.IndexOf('=');
                return i<0||t[0]==';'||t[0]=='#'||t[0]=='['||!cles.Contains(t.Substring(0,i).Trim(),StringComparer.OrdinalIgnoreCase);
            }));
        }
        static void Appliquer(IniVodka ini){
            foreach(string v in Image)ini.Poser(Cle(v),Valeur(v));
            foreach(string v in Avances)ini.Poser(Cle(v),Valeur(v),"untested");
        }
        internal static void Choisir(PaquetVodka p,bool on){
            bool seul;
            using(var gate=new Mutex(true,"HNH-GPT-session",out seul)){
                if(!seul||LancementVodka.VodkaTourne())throw new IOException("Quitte la partie avant de changer les graphismes.");
                CommunR4.Verifier(p.Dossier);
                string garde=Garde(p);
                bool allume=Allume(p);
                if(!on&&!allume)return;
                var ini=Lire(p.Reglages);
                byte[] neuf;
                if(on){
                    Appliquer(ini);
                    neuf=Encoding.UTF8.GetBytes(ini.Texte());
                    // Déjà allumé : la copie de « mes réglages » reste celle du premier clic.
                    if(!allume)Gpt.Atomic(garde,File.ReadAllBytes(p.Reglages));
                }else{
                    var mes=Lire(garde);
                    string[] cles=Image.Concat(Avances).Select(Cle).ToArray();
                    // Un profil neuf peut ne pas contenir de section [untested].
                    // Comparer avec le résultat attendu tient compte des sections ajoutées.
                    var attendu=Lire(garde);
                    Appliquer(attendu);
                    if(Sans(ini.Texte(),cles)==Sans(attendu.Texte(),cles))neuf=File.ReadAllBytes(garde);
                    else{
                        Action<string[],string> remettre=(liste,section)=>{
                            foreach(string k in liste.Select(Cle))if(mes.Valeur(k)!=null)ini.Poser(k,mes.Valeur(k),section);
                        };
                        remettre(Image,"picture");remettre(Avances,"untested");
                        neuf=Encoding.UTF8.GetBytes(Sans(ini.Texte(),cles.Where(k=>mes.Valeur(k)==null).ToArray()));
                    }
                }
                Gpt.Atomic(p.Reglages,neuf);
                if(!File.ReadAllBytes(p.Reglages).SequenceEqual(neuf))throw new IOException("Réglages à vérifier.");
                if(!on)File.Delete(garde);
            }
        }
    }
    sealed partial class VuePrincipale {
        async Task PreparerR4(){
            if(VerrouVersion||!CommunR4.Offered)return;
            var expected=C1927.Platform;
            if(!await Demander("Préparer 1.9.43 R4 pour "+Gpt.ProfileName+" ?",
                "Ta progression sera copiée depuis le premier profil disponible dans cet ordre – R3, PC43, 1.9.42 ou ton profil habituel. R4 utilise ses propres sauvegardes, réglages et cache. Le premier lancement peut être plus lent.",
                "Préparer","Annuler"))return;
            bool ok=await Travailler("Copie du profil 1.9.43 R4 · "+Gpt.ProfileName,false,(suivi,a)=>{CommunR4.Creer(expected);return true;});
            if(ok && expected==C1927.Platform && MoteurTest.V1943R4.Available)ChoisirMoteur(MoteurTest.V1943R4);
            else Rafraichir();
        }
        FrameworkElement GraphismesR4(PaquetVodka p,bool libre){
            bool on=PlusBeaux.Allume(p);
            Action<bool> choisir=v=>{
                if(VerrouVersion||selection!=MoteurTest.V1943R4)return;
                try{PlusBeaux.Choisir(p,v);Rafraichir();Dire(v?"« Les plus beaux » pour la prochaine partie.":"Tes réglages sont revenus.","Bon");}
                catch(Exception ex){Dire(ex.Message,"Alerte");}
            };
            return Ui.Pile(
                Row24("Graphismes",Button24("beaux-off","Mes réglages",!on,libre,()=>choisir(false)),Button24("beaux-on","Les plus beaux",on,libre,()=>choisir(true))),
                Ui.Note(on?"Le préréglage haute qualité est actif. Si le jeu ralentit ou se ferme, sélectionne « Mes réglages » pour revenir à tes choix."
                    :"Active le DLAA, augmente la distance d’affichage et améliore les ombres et les reflets. Ces effets peuvent réduire la fluidité. « Mes réglages » restaure tes choix."));
        }
        FrameworkElement NoteR4(bool libre){
            bool on=CommunR4.Essais;
            Action<bool> choisir=v=>{
                if(VerrouVersion||selection!=MoteurTest.V1943R4)return;
                try{CommunR4.ChoisirEssais(v);Rafraichir();Dire(v?"Mode essais allumé pour la prochaine partie.":"Mode essais éteint.","Bon");}
                catch(Exception ex){Dire(ex.Message,"Alerte");}
            };
            return Ui.Pile(Ui.Section("PC43 R4   ·   Solo"),
                Ui.Note("Le moteur HNH le plus récent, en DirectX 12. Sauvegarde, réglages d’image et cache séparés des autres versions."),
                Ui.Note(CommunR4.Generation),
                Row24("Mode essais",Button24("essais-on","Allumé",on,libre,()=>choisir(true)),Button24("essais-off","Éteint",!on,libre,()=>choisir(false))),
                Ui.Note("Ce mode expérimental compare les performances de plusieurs réglages pendant la partie. Les mesures restent sur ton PC et peuvent prendre de la place. Désactive ce mode en cas de problème."));
        }
    }
}
