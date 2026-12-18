using System;
using System.IO;
using System.Diagnostics;
using System.Threading.Tasks;
using System.Windows;

namespace Hnh {
    static partial class Gpt {
        // Un choix par profil. L'installation locale peut activer Auto au premier lancement.
        internal static string Methode(PaquetVodka p,string key) {
            var path=DetailPath(p,key);
            if(!File.Exists(path)&&key=="ram"&&File.Exists(Path.Combine(p.Dossier,"gpt-direct-183")))return "bar";
            if(!File.Exists(path))return File.Exists(Path.Combine(Root,"adaptatif-182"))?"auto":"origine";
            var v=File.ReadAllText(path).Trim();
            if(v=="auto" || (key=="vram"&&v=="eco") || (key=="ram"&&v=="bar") || (key=="cpu"&&(v=="reveil"||v=="libre")))return v;
            return "origine";
        }
        // Une sortie en erreur suffit pour retirer la copie directe de la
        // prochaine partie normale. Ne jamais modifier les réglages d'un essai.
        internal static bool RepliBar(PaquetVodka p,ProcessStartInfo cmd,string id,int code) {
            if(code==0||id!="off"||cmd.FileName!=LabExe||cmd.EnvironmentVariables["LARP_HNH_UNE_COPIE"]!="1")return false;
            if(Methode(p,"ram")!="bar")return false;
            Atomic(DetailPath(p,"ram"),System.Text.Encoding.ASCII.GetBytes("auto"));
            return true;
        }

        internal static int Pages(Diagnostic d) {
            var total=d.RamUtilisable;
            if(total<=0)return 0;
            if(total<=(20L<<30)||d.RamLibre>0&&d.RamLibre<(6L<<30))return 64;
            if(total<=(40L<<30)||d.RamLibre>0&&d.RamLibre<(16L<<30))return 128;
            return 192;
        }

        internal static int[] Repartition(Diagnostic d) {
            if(d.Fils<=0||d.Coeurs<=0)return null;
            int fast=d.CoeursRapides>0?Math.Min(d.CoeursRapides,d.Coeurs):d.Coeurs;
            fast=Math.Min(fast,d.Fils);
            // The title supports five through eight. Translation keeps the engine's
            // half-logical ceiling and cannot outnumber the faster physical cores.
            int record=InstallUnClic.ProfilPc.Fils(d.Coeurs,fast);
            int translate=Math.Max(2,Math.Min(8,Math.Min(fast,d.Fils/2)));
            // This setting only retires startup workers after entering the world.
            // Rust applies the RAM, driver and startup ceilings independently.
            int pipelines=Math.Max(2,Math.Min(8,fast/2));
            if(d.RamUtilisable>0&&d.RamUtilisable<=(20L<<30)||d.RamLibre>0&&d.RamLibre<(6L<<30))
                pipelines=2;
            return new[]{record,translate,pipelines};
        }

        internal static void Machine(ProcessStartInfo cmd,string ram,string gpu,string cpu,Diagnostic d) {
            var v=cmd.EnvironmentVariables;
            if(gpu=="auto"||gpu=="eco")v["LARP_HNH_VRAM"]=gpu;
            if(ram=="auto"||ram=="bar") {
                v["LARP_HNH_RAM_ZLIB"]="eco";
                v["LARP_HNH_RAM_TAS"]="1";
                v["LARP_HNH_FILES_RAM"]="1";
                v["LARP_HNH_RESERVE_RAM"]="1";
                int pages=Pages(d);
                if(pages>0&&v["LARP_ARENA_KEEP"]==null)
                    v["LARP_ARENA_KEEP"]=pages.ToString(System.Globalization.CultureInfo.InvariantCulture);
                if(ram=="bar"){
                    v["LARP_HNH_UNE_COPIE"]="1";
                    v["LARP_HNH_UNE_COPIE_MB"]="512";
                }
            }
            if(cpu=="auto"||cpu=="libre") {
                if(cpu=="libre")v["LARP_CORES"]="free";
                else if(d.CoeursEconomes>=4&&d.CoeursRapides>=4)v["LARP_BG_ECORES"]="1";
                int[] plan=Repartition(d);
                if(plan!=null){
                    var ci=System.Globalization.CultureInfo.InvariantCulture;
                    v["LARP_SUBRENDER_WORKERS"]=plan[0].ToString(ci);
                    v["LARP_THIN_THREADS"]=plan[1].ToString(ci);
                    v["LARP_IN_WORLD_PIPELINE_WORKERS"]=plan[2].ToString(ci);
                    if(plan[1]>=4)v["LARP_HNH_THIN_ACTIVE"]="1";
                }
            }
            if(cpu=="reveil")v["LARP_HNH_FEED_REVEIL"]="1";
        }
        // Ce choix reste séparé des profils CPU/RAM. Il n'est consommé qu'au
        // lancement normal du moteur GPT, après la copie des sauvegardes.
        internal static string Calcul(PaquetVodka p) {
            var path=DetailPath(p,"calcul");
            if(!File.Exists(path))return "off";
            var v=File.ReadAllText(path).Trim();
            return v=="essai"||v=="suivi"?v:"off";
        }
        internal static string OuvrirCalcul(PaquetVodka p,ProcessStartInfo cmd,string id,IniVodka ini) {
            var v=cmd.EnvironmentVariables;
            bool doubleDlss=ini.Valeur("frame_generator")=="dlss" && ini.Valeur("frame_generation")=="2x" &&
                (ini.Valeur("reflex")=="on"||ini.Valeur("reflex")=="boost") && v["LARP_STREAMLINE_DIR"]==StreamlinePath;
            bool pret=ini.Valeur("frame_generator")=="dlss" && ini.Valeur("frame_generation")=="off" &&
                (ini.Valeur("reflex")=="on"||ini.Valeur("reflex")=="boost") && v["LARP_STREAMLINE_DIR"]==StreamlinePath;
            if(id!="off" || cmd.FileName!=LabExe || (!pret&&!doubleDlss&&(Gen(ini)||v["LARP_STREAMLINE_DIR"]!=null)) ||
                v["LARP_ONE_QUEUE"]=="1" || v["LARP_ASYNC_COMPUTE"]=="0")return "off";
            string mode=Calcul(p);
            if(mode=="off")return mode;
            // Une fermeture brutale, un plantage ou l'absence de bilan laissent le réglage ordinaire.
            Atomic(DetailPath(p,"calcul"),System.Text.Encoding.ASCII.GetBytes("off"));
            v["LARP_SUBRENDER_WORKERS"]="5";
            v["LARP_ASYNC_COMPUTE"]="1";
            // Garder le réglage de génération de l'utilisateur. Le moteur vérifie
            // la demande F10 et le générateur réellement actif à chaque image.
            if(pret||doubleDlss)v["LARP_HNH_SL_PRESENT"]="1";
            if(v["LARP_HNH_RAM_ZLIB"]=="eco")v["LARP_HNH_RAM_URGENCE"]="1";
            if(v["LARP_HNH_THIN_ACTIVE"]=="1"&&v["LARP_THIN_LARGEST_FIRST"]==null)
                v["LARP_THIN_LARGEST_FIRST"]="1";
            return mode;
        }
        internal static void FermerCalcul(PaquetVodka p,string mode,int code,string bilan) {
            if(mode=="off"||code!=0||!File.Exists(bilan))return;
            string decision;
            if(Read(bilan).TryGetValue("calcul_resultat",out decision)&&decision=="garde"&&Calcul(p)=="off")
                Atomic(DetailPath(p,"calcul"),System.Text.Encoding.ASCII.GetBytes("suivi"));
        }
        internal static void ActiveMachine(ProcessStartInfo cmd,PaquetVodka p) {
            if(cmd.FileName!=LabExe)return;
            Machine(cmd,Methode(p,"ram"),Methode(p,"vram"),Methode(p,"cpu"),Diagnostiquer.RessourcesJeu());
        }
        internal static string DescriptionMachine(ProcessStartInfo cmd) {
            var v=cmd.EnvironmentVariables;
            string gpu=v["LARP_HNH_VRAM"]=="eco"?"économe":v["LARP_HNH_VRAM"]=="auto"?"auto":"origine";
            string ram=v["LARP_HNH_UNE_COPIE"]=="1"?"BAR demandé":v["LARP_HNH_RAM_ZLIB"]=="eco"?"auto":"origine";
            string cpu=v["LARP_CORES"]=="free"?"libre":v["LARP_HNH_THIN_ACTIVE"]=="1"?"lot actif":v["LARP_THIN_THREADS"]!=null?"adaptatif":v["LARP_HNH_FEED_REVEIL"]=="1"?"réveil":"origine";
            return "VRAM "+gpu+"   ·   RAM "+ram+"   ·   CPU "+cpu;
        }
    }

    sealed partial class VuePrincipale {
        Task TouteLaMachine(PaquetVodka p,string mode) {
            if(!LancementVodka.VodkaTourne()) {
                foreach(var k in new[]{"vram","ram","cpu"})Gpt.SaveDetail(p,k,mode);
                Gpt.SaveDetail(p,"calcul","off");
                Dire(mode=="auto"?"Adaptation activée pour ce profil.":"Gestion d’origine rétablie pour ce profil.","Bon");
            }
            Rafraichir();
            return Task.FromResult(0);
        }
        FrameworkElement CarteAdaptation(PaquetVodka p,bool idle) {
            if(!Gpt.UseGpt(p))return null;
            var hw=ConfigIci();
            var device=hw!=null&&hw.MemoireCarte>0 ? hw.Carte+"   ·   "+Texte.Go(hw.MemoireCarte)+" de VRAM" : "Budget de la carte lu en jeu";
            if(hw!=null&&hw.Ram>0)device+="   ·   "+Texte.Go(hw.Ram)+" de RAM";
            var vram=Gpt.Methode(p,"vram");
            var ram=Gpt.Methode(p,"ram");
            var cpu=Gpt.Methode(p,"cpu");
            string calcul=Gpt.Calcul(p);
            string note=NoteVram(vram);
            var d=E.Diag??Diagnostiquer.RessourcesJeu();
            int[] repartition=Gpt.Repartition(d);
            string details=repartition==null?"La détection est incomplète. Le moteur conserve ses valeurs habituelles.":
                d.Coeurs+" cœurs physiques"+(d.CoeursEconomes>0?" dont "+d.CoeursRapides+" rapides":"")+"   ·   "+(calcul=="off"?repartition[0]:5)+" fils de rendu   ·   "+repartition[1]+" de traduction   ·   jusqu’à "+repartition[2]+" de compilation en jeu.";

            string zlib=ram=="origine"?"Le cache de décompression conserve sa taille habituelle.":
                ram=="bar"?"Les tampons compatibles passent par la fenêtre BAR, jusqu’à 512 Mio. Le moteur vérifie la prise en charge et le budget de la carte.":
                "Le moteur réduit les caches de décompression et les blocs de transfert selon la RAM disponible.";
            if(ram=="auto"&&Gpt.Pages(d)>0)zlib="Le moteur garde jusqu’à "+Gpt.Pages(d)+" Mio de pages libérées. Le cache de décompression s’ajuste à la RAM disponible.";
            return Ui.Carte(Ui.Section("Mémoire et processeur"),
                Ui.Note(device),
                Choix("Carte graphique","gpt-vram",vram,3,idle,v=>AjusterJeu(p,"vram",v),
                    new[]{"auto","Adaptatif","Cible de 10 Gio ou moins"},new[]{"eco","Économe","Cible de 9 Gio ou moins"},new[]{"origine","Origine","Budget du moteur"}),
                Ui.Note(note),
                Choix("Mémoire vive","gpt-ram",ram,3,idle,v=>AjusterJeu(p,"ram",v),
                    new[]{"auto","Adaptative","Caches réduits"},new[]{"bar","Adaptative + BAR","Copie unique en essai"},new[]{"origine","Origine","Caches habituels"}),
                Ui.Note(zlib),
                ram=="bar"?Ui.Note("En cas de sortie en erreur, le lanceur désactive la copie directe pour la prochaine partie."):null,
                ram=="origine"?null:Ui.Note("Cinq catégories d’allocation indépendantes. Les blocs de transfert vides gardés en réserve sont limités à 128 Mio. Windows peut encore compter les échanges CPU et GPU en mémoire partagée."),
                Choix("Processeur","gpt-cpu",cpu,4,idle,v=>AjusterJeu(p,"cpu",v),
                    new[]{"auto","Adaptatif","Selon les cœurs"},new[]{"libre","Tous les cœurs","Placement Windows"},new[]{"reveil","Réveil direct","À la dernière écriture"},new[]{"origine","Origine","Ordre habituel"}),
                Ui.Note(cpu=="auto"||cpu=="libre"?details:cpu=="reveil"?"Le fil d’envoi attend la dernière écriture sans tourner à vide. Ce mode reste expérimental.":"Le moteur conserve son fonctionnement habituel."),
                cpu=="libre"?Ui.Note("Le jeu peut utiliser tous les processeurs autorisés par Windows. Les tâches urgentes peuvent aussi passer sur des cœurs plus lents."):
                    cpu=="auto"&&d.CoeursEconomes>=4&&d.CoeursRapides>=4?Ui.Note("Les cœurs rapides gèrent le jeu. Les cœurs économes peuvent décompresser, compiler et libérer des blocs en arrière-plan."):null,
                Choix("Calcul graphique","gpt-calcul",calcul=="off"?"off":"essai",2,idle,v=>AjusterJeu(p,"calcul",v),
                    new[]{"off","Habituel","Selon le profil processeur"},new[]{"essai",calcul=="suivi"?"Parallèle · suivi":"Parallèle · essai","5 fils de rendu et deux files GPU"}),
                Ui.Note("Avec Reflex et F10 prêt, le jeu peut préparer la suite pendant la présentation. Le ×2 rétablit la présentation classique. Si le gain est insuffisant, le profil habituel revient au prochain lancement."),
                Ui.Note("Ces réglages locaux prennent effet à la prochaine partie. Le gain reste à mesurer. Les essais du laboratoire ont leurs propres réglages."),
                Ui.Rangee(Ui.Bouton("Tout en adaptatif",()=>TouteLaMachine(p,"auto"),null,idle),Ui.Bouton("Rétablir les trois réglages",()=>TouteLaMachine(p,"origine"),null,idle)));
        }
        static string NoteVram(string mode) {
            return mode=="origine"?"Le moteur conserve sa gestion habituelle de la mémoire vidéo.":
                "Le cache s’ajuste au budget donné par Windows. Les textures visibles gardent leur qualité. La consommation peut dépasser la cible si la scène l’exige.";
        }
    }
}