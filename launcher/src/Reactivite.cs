using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Diagnostics;
using System.Threading.Tasks;
using System.Windows;

namespace Hnh {
    static partial class Gpt {
        static string DetailPath(PaquetVodka p,string key) {return Path.Combine(p.Dossier,"gpt-"+key+".txt");}
        internal static string Detail(PaquetVodka p,string key) {
            var path=DetailPath(p,key);
            var value=File.Exists(path)?File.ReadAllText(path).Trim():"";
            switch(key) {
                case "pression":return new[]{"0","40","120","400"}.Contains(value)?value:"120";
                case "preparation":return value=="auto"||value=="stable"||value=="selectif"?value:"drawn";
                case "f10":return value=="ready"?"ready":"direct";
                default:throw new ArgumentException("Réglage inconnu.");
            }
        }
        internal static void SaveDetail(PaquetVodka p,string key,string v) {
            if(!LancementVodka.VodkaTourne()) Atomic(DetailPath(p,key),Encoding.ASCII.GetBytes(v));
        }
        internal static bool Cached(PaquetVodka p) {
            string dir=Path.Combine(p.Dossier,"cache","pipelines");
            try {
                return Directory.Exists(Path.Combine(dir,"blobs")) &&
                    new[]{"created-shaders.bin","created-pipelines.bin","drawn-pipelines.txt"}.All(k=>{
                        var f=new FileInfo(Path.Combine(dir,k));return f.Exists&&f.Length>0;
                    });
            } catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }
        // Un cache déjà rempli peut avoir un historique vide ou tronqué.
        internal static bool HistoriqueUtilisable(PaquetVodka p) {
            if(!Cached(p))return false;
            var path=Path.Combine(p.Dossier,"cache","pipelines","drawn-pipelines.txt");
            try {
                using(var file=new StreamReader(path)) {
                    var buffer=new char[4097];
                    int n=file.ReadBlock(buffer,0,buffer.Length);
                    var records=new string(buffer,0,n).Split('\n');
                    return records.Take(n==buffer.Length?records.Length-1:records.Length).Any(raw=>{
                        var key=raw.Trim();
                        return key.Length==32 && key.All(Uri.IsHexDigit);
                    });
                }
            }catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }
        internal static void Pipelines(ProcessStartInfo cmd,PaquetVodka p,string mode) {
            var env=cmd.EnvironmentVariables;
            if(mode=="stable")env["LARP_WAIT_PIPELINES"]="1";
            if(mode=="drawn" && Cached(p))env["LARP_PRELOAD_NO_DEPTH"]="drawn";
            if(mode=="selectif" && HistoriqueUtilisable(p)){
                env["LARP_PRELOAD_NO_DEPTH"]="drawn";
                env["LARP_LAZY_PIPELINES"]="1";
                env["LARP_LAZY_DRAWN_REPLAY"]="1";
            }
        }
        internal static bool UseGpt(PaquetVodka p) {
            return LabPresent && !File.Exists(Path.Combine(p.Dossier,"lot2-original")) &&
                (Chemins.Memes(p.Dossier,Pack(Root)) || Chemins.Memes(p.Dossier,Pack(ProfileS)));
        }
        internal static string SelectedEngine(PaquetVodka p) {return UseGpt(p)?LabExe:p.Exe;}
        internal static void ConfigurePlay(ProcessStartInfo cmd,PaquetVodka p,IniVodka ini) {
            var env=cmd.EnvironmentVariables;
            bool prepared=Detail(p,"f10")=="ready" && !Gen(ini) && ini.Valeur("upscaler")!="off"
                && MaxGeneration(p,"dlss")>=2;
            if((prepared || (Gen(ini)&&ini.Valeur("frame_generator")=="dlss")) && KitStreamline.CheckForLaunch())
                env["LARP_STREAMLINE_DIR"]=StreamlinePath;
            Pipelines(cmd,p,Detail(p,"preparation"));
            if(env["LARP_STREAMLINE_DIR"]==null && File.Exists(Path.Combine(Path.GetDirectoryName(SelectedEngine(p)),"streamline","sl.interposer.dll")))
                throw new IOException("Des modules Streamline supplémentaires sont présents près du moteur. Mode direct indisponible.");
            if(UseGpt(p)){
                cmd.FileName=LabExe;
                cmd.WorkingDirectory=Path.GetDirectoryName(LabExe);
                env["LARP_MNK_BINDINGS"]=p.Touches;
                env["LARP_HNH_TRIGGER_RAMP_MS"]=Detail(p,"pression");
            }
        }
    }

    sealed partial class VuePrincipale {
        Task AjusterJeu(PaquetVodka p,string key,string value) {
            if(!LancementVodka.VodkaTourne()) {
                Gpt.SaveDetail(p,key,value);
                Dire("Réglage enregistré pour la prochaine partie.","Bon");
            }
            Rafraichir();
            return Task.FromResult(0);
        }
        FrameworkElement CarteReactivite(PaquetVodka p,bool idle) {
            bool kit=Gpt.MaxGeneration(p,"dlss")>=2;
            bool installed=Gpt.UseGpt(p);
            return Ui.Carte(Ui.Section("Commandes et démarrage"),
                Choix("Gâchettes au clavier et à la souris","gpt-pression",installed?Gpt.Detail(p,"pression"):"0",4,idle&&installed,
                      v=>AjusterJeu(p,"pression",v),new[]{"0","Origine","1 250 ms"},new[]{"400","Souple","400 ms"},
                      new[]{"120","Rapide","120 ms"},new[]{"40","Très vif","40 ms"}),
                Ui.Note(installed?"Temps de pression complète dans les activités à deux gâchettes, dont la muscu. Les touches de précision, la conduite et la manette gardent leur fonctionnement habituel.":"Ce réglage nécessite le moteur GPT."),
                Choix("Préparation des pipelines","gpt-prep",Gpt.Detail(p,"preparation"),4,idle,v=>AjusterJeu(p,"preparation",v),
                      new[]{"drawn","Rapide","Ombres déjà utilisées"},new[]{"selectif","Ciblé","Historique de rendu"},new[]{"auto","Classique","Plus de variantes"},new[]{"stable","Stabilité","Attendre le décor"}),
                Ui.Note(Gpt.HistoriqueUtilisable(p)?"Ciblé limite le travail au démarrage aux effets déjà affichés et aux calculs requis. Un nouvel effet peut provoquer une pause. Rapide conserve la liste complète et limite les ombres préchargées.":"Sans historique valide, Ciblé revient au chargement classique. Le cache existant reste intact."),
                Ui.Note("Le mode Stabilité attend la géométrie et les ombres quand le moteur le permet. Il peut éviter une apparition tardive du décor au prix d’une pause."),
                kit?Choix("Génération DLSS dans F10","gpt-f10",Gpt.Detail(p,"f10"),2,idle,v=>AjusterJeu(p,"f10",v),
                      new[]{"direct","Sur demande","Choisir DLSS-G avant de jouer"},new[]{"ready","Prête en jeu","Activation possible depuis F10"}):null,
                kit?Ui.Note("« Sur demande » conserve la présentation déportée quand la génération est coupée. « Prête en jeu » active Streamline dès le lancement pour F10 et peut réduire les FPS réels."):null);
        }
    }
}
