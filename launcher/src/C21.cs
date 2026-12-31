using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Globalization;
using System.Diagnostics;
using System.Threading;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Automation;
namespace Hnh {
    static partial class C21 {
        internal static bool Private;
        internal static bool Retired {get{return File.Exists(Path.Combine(Workspace,"repli-c21.txt"));}}
        // A hardware family key, never a serial number. DXGI selection is provisional.
        internal static string Adapter(){
            try {
                var card=Dxgi.Lire();
                if(card!=null)return card.Fabricant.ToString("X4")+"-"+card.Modele.ToString("X4");
            }catch(System.Runtime.InteropServices.COMException){}
            return null;
        }
        internal static string Memory(PaquetVodka p,bool vk){
            string gpu=Adapter();
            return gpu==null?null:Path.Combine(p.Dossier,"c21-"+gpu+(vk?"-vk":"-dxgi")+".ini");
        }
        internal static void Record(PaquetVodka p,IniVodka ini,bool vk){
            var file=Memory(p,vk);
            if(file==null || !GenKnown(ini))return;
            string g=ini.Valeur("frame_generator"),m=ini.Valeur("frame_generation");
            if(vk&&C1922.Supports(p,g,m))g="fsr";
            if(m!="off"&&!Gpt.Possible(p,g,m))return;
            if(C1923.Profile(p) && File.Exists(file) && (File.GetAttributes(file)&FileAttributes.ReparsePoint)!=0)
                throw new IOException("Lien interdit dans les préférences.");
            Gpt.Atomic(file,Encoding.ASCII.GetBytes("schema=1\nframe_generator="+g+"\nframe_generation="+m+"\n"));
        }
        static bool GenKnown(IniVodka i){
            var g=i.Valeur("frame_generator");
            return C1923.Explicit(g)&&new[]{"2x","3x","4x","off"}.Contains(i.Valeur("frame_generation"));
        }
        // Version 1 of the settings.ini contract. No changes to the ordinary package.
        internal static string Workspace {get{return Path.Combine(Gpt.Root,"profils-gpt","1920");}}
        internal const string EngineHash="7897FF6DE73B6D479836DBBBA04D0023217F28AA4BC8C626D26293A240321A48";
        static readonly string[] scales={"native","quality","balanced","performance","ultra performance","ultra quality","default"};
        static readonly string[] counts={"off","2x","3x","4x","default"};
        internal static void Validate(IniVodka ini){
            if(!counts.Contains(ini.Valeur("frame_generation")??"off"))throw new IOException("Multiplicateur inconnu. Choisis Désactivé pour réinitialiser.");
            if(!scales.Contains(ini.Valeur("upscaler_mode")??"default"))throw new IOException("Mode de reconstruction inconnu.");
        }
        internal static void Player(ProcessStartInfo cmd,int mode){
            var env=cmd.EnvironmentVariables;
            foreach(var k in new[]{"LARP_FRAME_GENERATOR","LARP_FRAME_GENERATION","LARP_SHARPENING","LARP_SHARPENER","LARP_UPSCALER_SCALE","LARP_HNH_FG_PARALLELE","LARP_HNH_FG_SL_DEUX_ETAGES","LARP_HNH_ETAGE3","LARP_HNH_KIT_PARESSEUX"})env.Remove(k);
            if(!KitStreamline.CheckForLaunch())env.Remove("LARP_STREAMLINE_DIR");
            env["HNH_GPT_C21_SCHEMA"]="1";
            env["HNH_GPT_C21_ROUTE"]=MoteurTest.Vulkan1918(mode)?"vulkan-image":"dxgi";
        }
        internal static int Limit(string which,bool fsr,bool kit,int nominal){
            if(which=="fsr")return fsr?2:0;
            if(which=="dlss")return kit?Math.Min(4,Math.Max(0,nominal)):0;
            return 0;
        }
        internal static int Capacity(PaquetVodka p,string which){
            if(which=="hnh")return Gpt.MaxGeneration(p,which);
            return Limit(which,Gpt.Fsr(p),Gpt.KitC21,Gpt.MaxGeneration(p,"dlss"));
        }
        internal static bool Admissible(PaquetVodka p,IniVodka ini){
            if(!Gpt.Gen(ini))return true;
            var g=ini.Valeur("frame_generator");
            var mul=ini.Valeur("frame_generation");
            if(C1923.Profile(p) && (!C1923.Supports(p,g,mul) || ini.Valeur("frame_warp")=="on"))return false;
            if(C1922.Supports(p,g,mul))g="fsr";
            var reflex=ini.Valeur("reflex");
            return (g=="fsr"||g=="hnh"||reflex=="on"||reflex=="boost") && ini.Valeur("upscaler")!="off"
                && Gpt.Possible(p,g,mul);
        }
        internal static void Launchable(PaquetVodka p,int mode) {
            if(MoteurTest.Pc43(MoteurTest.For(p))){CommunR3.Verifier43(p.Dossier);}else if(MoteurTest.For(p)==MoteurTest.V1942){Commun42.Verifier(p.Dossier);}else if(C1931C.Is(p)){if(C1931C.Retired)throw new IOException("Essai 1.9.31 RC3 suspendu.");}else if(C1931B.Is(p)){if(C1931B.Retired)throw new IOException("Essai 1.9.31 RC2 suspendu.");}else if(C1931.Is(p)){if(C1931.Retired)throw new IOException("Essai 1.9.31 suspendu.");}else if(C1930.Is(p)){if(C1930.Retired)throw new IOException("Essai 1.9.30 suspendu.");}else if(C1929.Is(p)){if(C1929.Retired)throw new IOException("Essai 1.9.29 suspendu.");}else if(C1927.Is(p)){
                if(C1927.Retired)throw new IOException("Version suspendue pour ce profil.");
            }else if(C1926.Profile(p)){
                if(C1926.Retired)throw new IOException("Essai suspendu. Sélectionne la 1.9.25.");
            }else if(C1925.Profile(p)){
                if(C1925.Retired)throw new IOException("Essai suspendu. Sélectionne la 1.9.23.");
            }else if(C1923.Profile(p)){
                if(C1923.Retired)throw new IOException("Essai suspendu. Sélectionne la 1.9.22.");
            }else if(C1922.Profile(p)){
                if(C1922.Retired)throw new IOException("Essai suspendu. Sélectionne la 1.9.21.");
            }else if(MoteurTest.For(p)==MoteurTest.V1921){
                if(C1921.Retired)throw new IOException("Essai suspendu. Sélectionne la 1.9.20.");
            }else if(Retired)throw new IOException("Essai suspendu. Sélectionne la 1.9.19.");
            var ini=new IniVodka(p.Reglages);
            if(!string.IsNullOrEmpty(ini.Erreur)||!ini.Existe)throw new IOException("Profil de jeu indisponible.");
            Validate(ini);
            if(C1923.Profile(p) && Gpt.Gen(ini)){
                if(ini.Valeur("frame_generator")=="hnh" && (MoteurTest.Vulkan1918(mode)||!Admissible(p,ini)))
                    throw new IOException("Pour HNH FG, sélectionne DirectX 12, active la reconstruction et désactive Frame Warp.");
                if(!C1923.Explicit(ini.Valeur("frame_generator")))throw new IOException(C1923.ExplicitProvider);
                if(ini.Valeur("frame_warp")=="on")throw new IOException("Désactive Frame Warp dans F10 avant d’utiliser la génération.");
            }
            if(Gpt.Gen(ini)&&MoteurTest.Vulkan1918(mode)&&C1922.Profile(p)&&!C1922.Supports(p,ini.Valeur("frame_generator"),ini.Valeur("frame_generation")))
                throw new IOException("En Vulkan hybride +, sélectionne FSR ×2 ou Désactivé. DLSS-G demande DirectX 12.");
            if(Gpt.Gen(ini)&&MoteurTest.Vulkan1918(mode)&&!C1922.Profile(p)&&!C1923.Profile(p))
                throw new IOException("Vulkan hybride + et la génération utilisent la même présentation. Choisis DirectX 12 ou Désactivé.");
            if(!Admissible(p,ini)) throw new IOException("Préférence conservée. Vérifie le fournisseur, le multiplicateur, Reflex et la reconstruction ou choisis Désactivé.");
        }
        internal static string[] Log(IniVodka ini,ProcessStartInfo cmd){
            return new[]{"c21_schema=1","c21_origine=profil","c21_rendu=d3d12","c21_presentation_demandee="+cmd.EnvironmentVariables["HNH_GPT_C21_ROUTE"],
                "c21_fg_demandee="+ini.Valeur("frame_generation"),"c21_fournisseur_demande="+ini.Valeur("frame_generator"),
                "c21_echelle="+ini.Valeur("upscaler_mode"),"c21_nettete="+ini.Valeur("upscaler_sharpening")};
        }
        internal static string Sharp(int v){
            if(v<0||v>100||v%5!=0)throw new ArgumentOutOfRangeException();
            return v==0?"off":(v/100.0).ToString("0.##",CultureInfo.InvariantCulture);
        }
        internal static int ReadSharp(IniVodka i){
            double v;
            return double.TryParse(i.Valeur("upscaler_sharpening"),NumberStyles.AllowDecimalPoint,CultureInfo.InvariantCulture,out v)&&v>=0&&v<=1 ? (int)Math.Round(v*20)*5:0;
        }
        // Never set environment overrides here. One atomic write, protected by the same mutex as Run().
        internal static void Save(PaquetVodka p,string key,string v,bool vk=false) {
            bool own;
            using(var guard=new Mutex(true,"HNH-GPT-session",out own)){
                if(!own)throw new IOException("Une partie est en cours.");
                try{
                    if(LancementVodka.VodkaTourne())throw new IOException("Attends la fin de la partie.");
                    if(!MoteurTest.IsModern(MoteurTest.For(p)))throw new IOException("Profil privé requis.");
                    foreach(var name in new[]{Path.GetDirectoryName(p.Dossier),p.Dossier,p.Donnees,Path.GetDirectoryName(p.Data),p.Data,p.Reglages})
                        if((File.GetAttributes(name)&FileAttributes.ReparsePoint)!=0)throw new IOException("Lien interdit.");
                    if(p.DonneesAPart)throw new IOException("Données non isolées.");
                    var ini=new IniVodka(p.Reglages);
                    if(!ini.Existe||!string.IsNullOrEmpty(ini.Erreur))throw new IOException("Profil illisible.");
                    bool v23=C1923.Profile(p);
                    bool combo=vk && C1922.Profile(p);
                    if(v23 && C1926.Suspended(MoteurTest.For(p)))throw new IOException("Essai suspendu.");
                    if(MoteurTest.Pc43(MoteurTest.For(p))||MoteurTest.For(p)==MoteurTest.V1942){
                        if(MoteurTest.Pc43(MoteurTest.For(p)))CommunR3.Verifier43(p.Dossier);else Commun42.Verifier(p.Dossier);
                        if(key.StartsWith("traduction",StringComparison.Ordinal) || key=="envoi26" || key=="memoire25" || key=="essai1921")
                            throw new IOException("Réglage réservé aux anciennes versions.");
                    }
                    if(key=="traduction31C"){
                        if(!C1931C.Is(p))throw new IOException("Réglage réservé à la 1.9.31 RC3.");
                        C1931C.VerifyRoot(p.Dossier);
                        C1931C.SetDirect(v);
                        return;
                    }
                    if(key=="traduction31B"){
                        if(!C1931B.Is(p))throw new IOException("Réglage réservé à la 1.9.31 RC2.");
                        C1931B.VerifyRoot(p.Dossier);
                        C1931B.SetDirect(v);
                        return;
                    }
                    if(key=="traduction31"){
                        if(!C1931.Is(p))throw new IOException("Réglage réservé à la 1.9.31 RC1.");
                        C1931.VerifyRoot(p.Dossier);
                        C1931.SetDirect(v);
                        return;
                    }
                    if(key=="traduction30"){
                        if(!C1930.Is(p))throw new IOException("Réglage réservé à la 1.9.30 RC2.");
                        C1930.VerifyRoot(p.Dossier);
                        C1930.SetDirect(v);
                        return;
                    }
                    if(key=="envoi26"){
                        if(!C1926.Profile(p))throw new IOException("Version 1.9.26 ou plus récente requise.");
                        if(C1931C.Is(p))C1931C.Save(v);else if(C1931B.Is(p))C1931B.Save(v);else if(C1931.Is(p))C1931.Save(v);else if(C1930.Is(p))C1930.Save(v);else if(C1929.Is(p))C1929.Save(v);else C1926.Save(v,C1927.Is(p));
                        return;
                    }
                    if(key=="memoire25"){
                        if(!C1925.Profile(p)&&!C1926.Profile(p))throw new IOException("Version 1.9.25 ou plus récente requise.");
                        C1925.Save(v,C1926.Profile(p),C1927.Is(p),C1929.Is(p),C1930.Is(p),C1931.Is(p),C1931B.Is(p),C1931C.Is(p));
                        return;
                    }
                    if(key=="camera24"||key=="ramp24"||key=="pin24"){
                        if(!v23)throw new IOException("Commandes réservées aux moteurs récents.");
                        Controls24.Save(key,v,p.Dossier);
                        return;
                    }
                    if(combo && key=="frame_generation" && v!="off") {
                        if(!C1922.Supports(p,"fsr",v))throw new IOException("FSR ×2 indisponible.");
                        ini.Poser("frame_generator","fsr");
                    }
                    if(combo&&key=="frame_generator"&&v!="fsr")throw new IOException("DLSS-G nécessite DirectX 12.");
                    if(vk && !combo && !v23 && key=="frame_generation" && v!="off")throw new IOException("Sélectionne DirectX 12 avant la génération.");
                    if(key=="memoire"){
                        string file=Memory(p,vk);
                        if(file==null||!File.Exists(file))throw new IOException("Aucune préférence pour cet adaptateur.");
                        if(v23 && ((File.GetAttributes(file)&FileAttributes.ReparsePoint)!=0 || new FileInfo(file).Length>1024))
                            throw new IOException("Préférence invalide.");
                        var rem=new IniVodka(file);
                        if(!GenKnown(rem)||rem.Valeur("schema")!="1")throw new IOException("Préférence invalide.");
                        key="frame_generation";v=rem.Valeur(key);
                        if(vk&&!v23&&v!="off"&&!(combo && C1922.Supports(p,rem.Valeur("frame_generator"),v)))throw new IOException("La génération demande DirectX 12.");
                        ini.Poser("frame_generator",rem.Valeur("frame_generator"));
                    }
                    if(key=="essai1921"){
                        if((MoteurTest.For(p)!=MoteurTest.V1921 && !C1922.Profile(p) && !v23) || vk)throw new IOException("Essai réservé à DirectX 12.");
                        C1921.Save(v,C1922.Profile(p),v23,C1925.Profile(p),C1926.Profile(p),C1927.Is(p),C1929.Is(p),C1930.Is(p),C1931.Is(p),C1931B.Is(p),C1931C.Is(p));
                        return;
                    }
                    if(key=="clarte43"){
                        if(!MoteurTest.Pc43(MoteurTest.For(p)) || (v!="native"&&v!="quality"&&v!="gpu"&&v!="balance"))throw new IOException("Profil PC43 requis.");
                        string up=ini.Valeur("upscaler");
                        if(!C1923.CanScale(p,up)||up=="off"||up=="default")
                            up=Gpt.MaxCard.Value>=2 && C1923.CanScale(p,"dlss")?"dlss":"fsr";
                        if(!C1923.CanScale(p,up))throw new IOException("Reconstruction compatible introuvable.");
                        if(C1927.Small && v=="native" && up!="dlss")throw new IOException("Le natif sur Series S nécessite DLSS.");
                        int tier43=Clarte43.Current(C1927.Platform,ini.Valeur("resolution"));
                        var clearer=v=="gpu"||v=="balance"?Clarte43.Profile(up=="dlss",tier43,v=="gpu"):Clarte43.Image(v=="native",up=="dlss");
                        Visuel42.Encode(clearer);
                        ini.Poser("upscaler",up);
                        var optional=Clarte43.Profile(up=="dlss",tier43,true);
                        foreach(var item in Visuel42.Items){
                            if(clearer.ContainsKey(item.Key))item.Set(ini,clearer[item.Key]);
                            else if(optional.ContainsKey(item.Key))item.Set(ini,"default");
                        }
                        key="frame_generation";v="off";
                    }
                    // PC43 R4 : la génération seule, les réglages d’image du joueur restent les mêmes.
                    if(key=="generation43"){
                        if(MoteurTest.For(p)!=MoteurTest.V1943R4 || !C1923.Supports(p,v,"2x"))
                            throw new IOException("Génération ×2 indisponible sur ce profil.");
                        ini.Poser("frame_generator",v);
                        key="frame_generation";v="2x";
                    }
                    if(key=="qualite43"){
                        if(!MoteurTest.Pc43(MoteurTest.For(p)) || !C1923.Supports(p,v,"2x"))
                            throw new IOException("Génération ×2 indisponible sur ce profil.");
                        // Keep the installed reconstruction provider when it is supported.
                        // Preserve the selected presentation route and explicit boost.
                        string up=ini.Valeur("upscaler");
                        if(!C1923.CanScale(p,up))up=C1923.CanScale(p,"dlss")&&Gpt.MaxCard.Value>=2?"dlss":"fsr";
                        if(!C1923.CanScale(p,up))throw new IOException("Reconstruction compatible introuvable.");
                        if(ini.Valeur("ray_reconstruction")=="on"&&up!="dlss")
                            throw new IOException("Sélectionne DLSS pour la reconstruction des rayons.");
                        ini.Poser("upscaler",up);ini.Poser("upscaler_mode","quality");
                        ini.Poser("upscaler_sharpening","0.2");ini.Poser("motion_blur","off");
                        if(up=="dlss")ini.Poser("upscaler_sharpener","rcas");
                        ini.Poser("frame_generator",v);
                        key="frame_generation";v="2x";
                    }
                    switch(key){
                        case "frame_generation":
                            if(vk && v!="off" && ini.Valeur("frame_generator")=="hnh")throw new IOException("HNH FG demande DirectX 12.");
                            if(v23 && v!="off" && !C1923.Explicit(ini.Valeur("frame_generator")))throw new IOException(C1923.ExplicitProvider);
                            if(v23 && v!="off" && ini.Valeur("frame_warp")=="on")throw new IOException("Désactive Frame Warp dans F10 avant la génération.");
                            if(v!="off"&&(!counts.Contains(v)||!Gpt.Possible(p,ini.Valeur("frame_generator"),v)))throw new IOException("Mode indisponible pour ce fournisseur.");
                            Gpt.SetGeneration(ini,ini.Valeur("frame_generator"),v);
                            if(!Admissible(p,ini))throw new IOException("Active la reconstruction avant la génération.");
                            break;
                        case "frame_generator":
                            if(vk && v=="hnh")throw new IOException("HNH FG demande DirectX 12.");
                            if(Capacity(p,v)<2)throw new IOException("Fournisseur absent ou non détecté. Vérifie les capacités dans F10.");
                            if(v23 && Gpt.Gen(ini) && !C1923.Explicit(ini.Valeur("frame_generator")))throw new IOException(C1923.ExplicitProvider);
                            if(Gpt.Gen(ini)&&!Gpt.Possible(p,v,ini.Valeur("frame_generation")))throw new IOException("Choisis d’abord Désactivé ou ×2.");
                            if(Gpt.Gen(ini))Gpt.SetGeneration(ini,v,ini.Valeur("frame_generation"));
                            else ini.Poser(key,v);
                            if(v23 && !Admissible(p,ini))throw new IOException("Désactive la génération avant de changer de fournisseur.");
                            break;
                        case "upscaler":
                            if(!v23 || !C1923.CanScale(p,v))throw new IOException("Module de reconstruction indisponible.");
                            if(v!="dlss" && ini.Valeur("ray_reconstruction")=="on")
                                throw new IOException("Désactive Ray Reconstruction dans F10 avant de choisir FSR.");
                            ini.Poser(key,v);
                            break;
                        case "upscaler_mode":
                            if(!scales.Contains(v)||v=="default"||(ini.Valeur("upscaler")!="dlss" && !(v23 && ini.Valeur("upscaler")=="fsr")))
                                throw new IOException("Sélectionne une reconstruction compatible.");
                            ini.Poser(key,v);break;
                        case "frame_rate":
                            if(!v23||!Controls24.Caps.Contains(v))throw new IOException("Limite indisponible.");
                            ini.Poser(key,v);break;
                        case "reflex":
                            if(!v23||!Controls24.Reflex.Contains(v))throw new IOException("Mode Reflex indisponible.");
                            if(v=="off"&&Gpt.Gen(ini)&&ini.Valeur("frame_generator")=="dlss")
                                throw new IOException("Désactive DLSS-G avant de couper Reflex.");
                            ini.Poser(key,v);break;
                        case "upscaler_sharpener":
                            if(!v23||!Controls24.Filter.Contains(v)||ini.Valeur("upscaler")!="dlss")
                                throw new IOException("Sélectionne la reconstruction DLSS avant de changer de filtre.");
                            ini.Poser(key,v);break;
                        case "upscaler_sharpening":
                            if(!Enumerable.Range(0,21).Any(x=>Sharp(5*x)==v))throw new IOException("Netteté invalide.");
                            ini.Poser(key,v);break;
                        default:throw new IOException("Clé indisponible.");
                    }
                    var previous=File.ReadAllBytes(p.Reglages);
                    Gpt.Atomic(p.Reglages+".avant-c21",previous);
                    try {
                        // The versioned profile already has an exact backup above.
                        if(v23)Gpt.Atomic(p.Reglages,Encoding.UTF8.GetBytes(ini.Texte()));
                        else ini.Ecrire();
                        var saved=new IniVodka(p.Reglages);
                        if(saved.Valeur(key)!=v||saved.Erreur.Length>0 || (v23 && saved.Texte()!=ini.Texte()))
                            throw new IOException("Nouvelle valeur non vérifiée.");
                        if(key=="frame_generation"||key=="frame_generator")Record(p,saved,vk);
                    } catch {Gpt.Atomic(p.Reglages,previous);throw;}
                }finally{guard.ReleaseMutex();}
            }
        }
    }
    sealed partial class VuePrincipale {
        internal void OpenPrivateC23(){
            if(C1923.Retired||!MoteurTest.V1923.Available){OpenPrivateC22(true);return;}
            selection=MoteurTest.V1923;
            profil191=1;
        }
        internal void OpenPrivateC22(bool vk){
            if(C1922.Retired||!MoteurTest.V1922.Available){OpenPrivateC21();return;}
            selection=MoteurTest.V1922;
            profil191=vk?1:0;
        }
        internal void OpenPrivateC21(){
            selection=C1921.Retired?(C21.Retired?MoteurTest.V1919:MoteurTest.V1920):MoteurTest.V1921;
            profil191=0;
        }
        FrameworkElement ReglagesC21(bool libre) {
            var chosen=selection;
            // (PC43 R4 : les réglages de la prochaine partie, avec ou sans les mods, comme sur la page Image.)
            var p=chosen==MoteurTest.V1943R4?PaquetImage:new PaquetVodka{Dossier=chosen.Root,Cle=chosen.Key,NotreBuild=true};
            var ini=new IniVodka(p.Reglages);
            if(!ini.Existe||!String.IsNullOrEmpty(ini.Erreur))return Ui.Note("Copie du profil indisponible.");
            bool vk=MoteurTest.Vulkan1918(profil191);
            string g=ini.Valeur("frame_generator"), m=ini.Valeur("frame_generation")??"off";
            bool v23=chosen.Choices;
            bool oldAuto=v23 && !C1923.Explicit(g);
            bool hybridFsr=vk&&chosen==MoteurTest.V1922;
            int max=hybridFsr?C21.Capacity(p,"fsr"):C21.Capacity(p,g);
            if(vk && g=="hnh")max=0;
            Action<string,string> set=(k,v)=>{
                if(VerrouVersion||selection!=chosen||vk!=MoteurTest.Vulkan1918(profil191))return;
                overwrite24=null;
                string bon=k=="pin24"?(v=="-1"?"Favori retiré.":"Favori mémorisé pour la prochaine ouverture."):"Préférence enregistrée pour la prochaine partie.";
                if(chosen==MoteurTest.V1943R4){Regler(p,k,v,bon);return;}
                try{C21.Save(p,k,v,vk);Dire(bon,"Bon");}
                catch(Exception ex){Dire(ex.Message,"Alerte");}
                Rafraichir();
            };
            Func<string,string,string,bool,Button> button=(k,v,title,allowed)=>{
                bool selected=ini.Valeur(k)==v || (v23 && k=="frame_generation" && v=="off" && !Gpt.Gen(ini));
                var btn=ChoixVersion(title,selected,libre && allowed,()=>set(k,v));
                AutomationProperties.SetAutomationId(btn,"c21-"+k+"-"+v);
                if(v23 && (k=="frame_generator" || k=="upscaler")) {
                    string family=k=="frame_generator"?"Génération d’images":"Reconstruction";
                    AutomationProperties.SetName(btn,family+" · "+title);
                    btn.ToolTip=k=="frame_generator"
                        ? "Choisir "+title+" pour générer des images. Le mode de reconstruction reste inchangé."
                        : "Reconstruire l’image avec "+title+". La génération d’images reste inchangée.";
                    if(v=="fsr")btn.Margin=new Thickness(btn.Margin.Left,btn.Margin.Top,24,btn.Margin.Bottom);
                }
                return btn;
            };
            string msg=hybridFsr?(max<2?"Module FSR indisponible.":"FSR ×2 sur image Vulkan partagée. DLSS Qualité reste possible. Si la sortie échoue, seules les images réelles sont affichées."):vk?"Vulkan hybride + utilise la présentation. Pour générer des images, sélectionne DirectX 12.":
                max==0?"Fournisseur non détecté. Vérifie les modules ou choisis l’autre fournisseur.":
                "Modes proposés sous réserve de vérification par le moteur. F10 en jeu pour changer la demande.";
            if(v23){
                if(oldAuto)msg=Gpt.Gen(ini)?C1923.ExplicitProvider:"Choisis un fournisseur pour afficher les multiplicateurs disponibles.";
                else if(ini.Valeur("frame_warp")=="on")msg="Désactive Frame Warp dans F10 avant d’utiliser la génération.";
                else if(ini.Valeur("upscaler")=="off")msg="Active la reconstruction pour générer des images.";
                else if(g=="hnh"&&vk)msg="HNH FG demande DirectX 12. Sélectionne cette présentation ou désactive la génération.";
                else if(max<2)msg="Fournisseur indisponible sur cette carte ou module absent. La sélection est conservée.";
                else if(g=="hnh")msg="HNH FG expérimental · Images interpolées par le moteur. Des défauts visuels et de la latence sont possibles.";
                else if(!Gpt.Gen(ini))msg="Choisis le générateur puis le multiplicateur. Tu peux aussi les modifier en jeu dans F10.";
                else if(vk && g=="dlss")msg="DLSS-G sous Vulkan   ·   Mode expérimental. Garde la fenêtre au premier plan pour générer des images.";
                else if(vk)msg="FSR ×2 sous Vulkan   ·   Pour changer de générateur dans F10, désactive d’abord la génération.";
                else msg="DirectX 12   ·   La limite du pilote sera vérifiée en jeu. F10 pour modifier la demande.";
            }
            bool changeProvider=!oldAuto || !Gpt.Gen(ini);
            var providers=Ui.Rangee(button("frame_generator","dlss","DLSS-G",changeProvider&&!hybridFsr&&C21.Capacity(p,"dlss")>=2),
                button("frame_generator","fsr","FSR",changeProvider&&Gpt.Fsr(p)));
            if(chosen==MoteurTest.V1943R3 && C21.Capacity(p,"hnh")>=2)
                providers.Children.Add(button("frame_generator","hnh","HNH FG · essai",changeProvider&&!vk));
            var modes=Ui.Rangee(button("frame_generation","off","Désactivé",true));
            if(hybridFsr){
                var fsr2=ChoixVersion("FSR ×2",g!="dlss" && m=="2x",libre && max>=2,()=>set("frame_generation","2x"));
                AutomationProperties.SetAutomationId(fsr2,"c21-frame_generation-2x");
                modes.Children.Add(fsr2);
            } else for(int i=2;i<=max;i++)
                modes.Children.Add(button("frame_generation",i+"x","×"+i,
                    v23 ? ini.Valeur("frame_warp")!="on" && ini.Valeur("upscaler")!="off" : !vk));
            var file=C21.Memory(p,vk);
            if(file!=null&&File.Exists(file) && (!v23 || ((File.GetAttributes(file)&FileAttributes.ReparsePoint)==0 && new FileInfo(file).Length<=1024))){
                var previous=new IniVodka(file);
                if(previous.Valeur("schema")=="1" && (previous.Valeur("frame_generator")!=g || previous.Valeur("frame_generation")!=m))
                    modes.Children.Add(ChoixVersion("Rappeler   "+(v23?(vk?"Vulkan   ":"DX12   ")+C1923.Requested(previous):Gpt.Fg(previous)),false,libre,()=>set("memoire","")));
            }
            var image=Ui.Rangee();
            bool fsrScale=v23 && ini.Valeur("upscaler")=="fsr";
            if(v23){
                image.Children.Add(button("upscaler","dlss","DLSS",C1923.CanScale(p,"dlss")));
                image.Children.Add(button("upscaler","fsr","FSR",C1923.CanScale(p,"fsr")));
            }
            foreach(var opt in new[]{"native","quality","balanced","performance","ultra performance","ultra quality"}.Zip(
                new[]{fsrScale?"Natif":"DLAA","Qualité","Équilibré","Performance","Ultra perf.","Ultra qualité"},(x,y)=>new[]{x,y}))
                image.Children.Add(button("upscaler_mode",opt[0],opt[1],fsrScale || ini.Valeur("upscaler")=="dlss"));
            int value=C21.ReadSharp(ini);
            var sharp=new Slider{Minimum=0,Maximum=100,Value=value,TickFrequency=5,IsSnapToTickEnabled=true,SmallChange=5,LargeChange=10,Width=220,IsEnabled=libre,VerticalAlignment=VerticalAlignment.Center};
            AutomationProperties.SetName(sharp,"Netteté de 0 à 100");
            var readout=Ui.Txt("Netteté   "+Langue.Pourcent(value),14,"Texte");
            readout.MinWidth=115;readout.VerticalAlignment=VerticalAlignment.Center;
            sharp.ValueChanged+=(s,e)=>readout.Text="Netteté   "+Langue.Pourcent((int)Math.Round(sharp.Value));
            sharp.Margin=new Thickness(0,0,16,0);
            var apply=ChoixVersion("Appliquer",false,libre,()=>set("upscaler_sharpening",C21.Sharp((int)Math.Round(sharp.Value/5)*5)));
            var reset=ChoixVersion("Réinitialiser",false,libre,()=>set("upscaler_sharpening","off"));
            string scaler=ini.Valeur("upscaler")??"";
            var resolution=Ui.Note("Reconstruction   ·   "+(v23?scaler.ToUpperInvariant():scaler)+"   ·   "+selection.OutputSize(profil191)+" demandés");
            var fgLabel=Ui.Note("Génération d’images   ·   "+(v23?C1923.Requested(ini):Gpt.Fg(ini))+
                (v23?(Gpt.Gen(ini)?"   ·   à la prochaine partie":""):"   ·   demande enregistrée"));
            if(v23){resolution.Margin=new Thickness(0,8,0,4);fgLabel.Margin=new Thickness(0,10,0,4);}
            FrameworkElement settings=Ui.Pile(resolution,image,fgLabel,Ui.Rangee(providers,modes),Ui.Note(msg),Ui.Rangee(readout,sharp,apply,reset).Marge(0,4,0,6));
            if(v23)settings=Tabs24(settings,p,ini,libre,vk,set);
            if(chosen==MoteurTest.V1943R4)return Ui.Pile(NoteR4(libre),GraphismesR4(p,libre),Image42(p,libre),settings);
            if(chosen==MoteurTest.V1943R3)return Ui.Pile(ChoixPlanR3(libre),Image42(p,libre),settings);
            if(chosen==MoteurTest.V1943)return Ui.Pile(ChoixPlan43(libre),Image42(p,libre),settings);
            if(chosen==MoteurTest.V1942)return Ui.Pile(ChoixPlan42(libre),Image42(p,libre),settings);
            if(chosen!=null && chosen.SupportsSends)settings=Ui.Pile(Envois26(libre,set),Memoire25(libre,set),settings);
            else if(chosen==MoteurTest.V1925)settings=Ui.Pile(Memoire25(libre,set),settings);
            if(chosen==MoteurTest.V1930)settings=Ui.Pile(Traduction30(libre,set),settings);
            if(chosen==MoteurTest.V1931)settings=Ui.Pile(Traduction31(libre,set),settings);
            if(chosen==MoteurTest.V1931B)settings=Ui.Pile(Traduction31B(libre,set),settings);
            if(chosen==MoteurTest.V1931C)settings=Ui.Pile(Traduction31C(libre,set),settings);
            if(chosen==MoteurTest.V1921 || ((chosen==MoteurTest.V1922 || v23) && !vk))return Ui.Pile(Essais1921(libre,set),settings);
            return settings;
        }
    }
}
