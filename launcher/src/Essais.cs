using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;

namespace Hnh {
    static partial class Gpt {
        // Une seule variante à la fois, uniquement sur le PC équipé du moteur d'essai.
        internal const string LabHash=PaquetPublic.Sha;
        internal static string LabExe {get{return Path.Combine(EngineDir,"vodka.exe");}}
        internal static string TrialPath {get{return Path.Combine(Pack(ProfileRoot),"essai-suivant.txt");}}
        internal static bool LabPresent {
            get{return LabHash.Length==64 && File.Exists(LabExe) && File.Exists(Path.Combine(Path.GetDirectoryName(LabExe),"D3D12","D3D12Core.dll"));}
        }
        internal static string TrialTitle(string id) {
            switch(id) {
                case "canaux":return "Accès mémoire indépendants";
                case "reserve":return "Réserve de transfert";
                case "file":return "File de chargement";
                case "libre":return "Placement libre";
                case "actif":return "Processeur, lot attendu";
                case "reveil":return "Processeur, réveil direct";
                case "mem":return "Cache de décompression";
                case "tas":return "Tampons de transfert";
                case "carte":return "VRAM adaptative";
                case "temoin":return "Témoin du laboratoire";
                case "mips":return "Réemploi des textures";
                case "avant":return "Pipelines à la demande";
                case "sonde":return "Mesure des copies";
                case "cpu":return "Traduction CPU";
                case "bar":return "Mémoire partagée";
                case "vram":return "Textures en VRAM";
                case "reflex":return "Reflex adaptatif";
                case "annonce":return "Annonce 120 Hz, plafond à 60";
                case "hz":return "Cadence 120 Hz";
                default:return "Moteur standard";
            }
        }
        internal static string Trial {
            get {
                if(!File.Exists(TrialPath)||!LabPresent||File.Exists(Path.Combine(Pack(ProfileRoot),"lot2-original")))return "off";
                string id=File.ReadAllText(TrialPath).Trim();
                return TrialTitle(id)==TrialTitle("off")?"off":id;
            }
        }
        internal static void ChooseTrial(string id) {Atomic(TrialPath,Encoding.ASCII.GetBytes(id));}
        internal static string BlockedTrial(string id,IniVodka ini) {
            if(id=="off")return "";
            if(!LabPresent)return "Le moteur d’essai n’est pas installé sur ce PC.";
            if(File.Exists(Path.Combine(Pack(ProfileRoot),"lot2-original")))return "Réactive le moteur GPT dans les réglages du compteur.";
            if(File.Exists(Path.Combine(Path.GetDirectoryName(LabExe),"streamline","sl.interposer.dll")))return "Retire les modules supplémentaires à côté du moteur pour cet essai.";
            if(Gen(ini))return "Désactive la génération d’images pour mesurer la cadence réelle.";
            if((id=="hz"||id=="annonce") && ProfileRoot!=Root)return "L’essai 120 Hz reste réservé à la Series X. La cadence sur S reste à vérifier.";
            if(id=="avant"&&Detail(new PaquetVodka{Dossier=Pack(ProfileRoot)},"preparation")=="stable")return "Choisis Rapide, Ciblé ou Classique pour isoler cet essai.";
            if(id=="avant"&&!HistoriqueUtilisable(new PaquetVodka{Dossier=Pack(ProfileRoot)}))return "Prépare le cache avec une partie complète avant cet essai.";
            if(id=="reflex" && ini.Valeur("reflex")!="on")return "Choisis Reflex activé, sans Boost, pour tester le plafond adaptatif.";
            return "";
        }
        internal static void TrialVariables(ProcessStartInfo cmd,string id,string logs) {
            var v=cmd.EnvironmentVariables;
            if(id=="off")return;
            // Le témoin et les essais utilisent le même chemin de présentation natif.
            v.Remove("LARP_STREAMLINE_DIR");
            // Le témoin doit rester indépendant du réglage Ciblé.
            if(v["LARP_LAZY_DRAWN_REPLAY"]=="1"){
                v.Remove("LARP_LAZY_DRAWN_REPLAY");
                v["LARP_LAZY_PIPELINES"]="0";
            }
            v["LARP_FRAME_GENERATION"]="0";
            v["LARP_HNH_MIPS"]=id=="mips"?"reemploi":"mesure";
            v["LARP_HNH_LATENCE_CSV"]=Path.Combine(logs,"latence.csv");
            v["LARP_THIN_TRACE_MS"]="20";
            v["LARP_HNH_RAM_ZLIB"]=id=="mem"?"eco":"mesure";
            v["LARP_HNH_FEED_REVEIL"]=id=="reveil"?"1":"mesure";
            switch(id) {
                case "temoin":case "mem":case "reveil":break;
                case "canaux":v["LARP_HNH_FILES_RAM"]="1";break;
                case "reserve":v["LARP_HNH_RESERVE_RAM"]="1";break;
                case "file":v["LARP_HNH_FILE_CHARGEMENT"]="1";break;
                case "libre":v["LARP_CORES"]="free";break;
                case "actif":v["LARP_HNH_THIN_ACTIVE"]="1";break;
                case "tas":v["LARP_HNH_RAM_TAS"]="1";break;
                case "carte":v["LARP_HNH_VRAM"]="auto";break;
                case "mips":break;
                case "avant":
                    v.Remove("LARP_WAIT_PIPELINES");
                    v["LARP_LAZY_PIPELINES"]="1";
                    v["LARP_LAZY_DRAWN_REPLAY"]="1";
                    break;
                case "sonde":v["LARP_HNH_SONDE_COHERENCE"]="1";break;
                case "cpu":v["LARP_THIN_LARGEST_FIRST"]="1";break;
                case "bar":v["LARP_HNH_UNE_COPIE"]="1";break;
                case "vram":v["LARP_HNH_COMPACT_9GIO"]="1";break;
                case "reflex":v["LARP_HNH_PLAFOND_ADAPTATIF"]="1";break;
                case "annonce":v["LARP_HNH_MODES_AU_DELA_60"]="annonce";break;
                case "hz":
                    v["LARP_HNH_MODES_AU_DELA_60"]="1";
                    v["LARP_FRAME_RATE"]="120";
                    break;
                default:throw new InvalidOperationException("Essai inconnu.");
            }
        }
        internal static void PrepareTrial(ProcessStartInfo cmd,PaquetVodka p,string id) {
            if(id=="off"){ActiveMachine(cmd,p);return;}
            if(BlockedTrial(id,new IniVodka(p.Reglages))!="" || !UseGpt(p) || (id=="avant"&&!HistoriqueUtilisable(p)))
                throw new IOException("Essai indisponible. Le moteur normal reste installé.");
            cmd.FileName=LabExe;
            cmd.WorkingDirectory=Path.GetDirectoryName(LabExe);
            TrialVariables(cmd,id,Path.Combine(p.Dossier,"logs"));
            // Un essai ne peut pas écraser la progression normale, même en cas de problème de cadence.
            string data=Path.Combine(Pack(ProfileRoot),"sessions-essai",DateTime.Now.ToString("yyyyMMdd-HHmmss")+"-"+Guid.NewGuid().ToString("N").Substring(0,6),"data");
            CloneTools(Path.Combine(p.Dossier,"data"),data);
            var bindings=Path.Combine(Path.GetDirectoryName(data),"bindings.ini");
            if(File.Exists(p.Touches))Atomic(bindings,File.ReadAllBytes(p.Touches));
            cmd.EnvironmentVariables["LARP_MNK_BINDINGS"]=bindings;
            cmd.EnvironmentVariables["LARP_DATA_DIR"]=data;
            if(LancementVodka.VodkaTourne())throw new IOException("Une partie est déjà lancée.");
            ChooseTrial("off");
        }
    }

    sealed partial class VuePrincipale {
        FrameworkElement CarteEssais() {
            if(!ModeVodka||PaquetCommun==null)return null;
            var ini=new IniVodka(PaquetCommun.Reglages);
            var id=Gpt.Trial;
            bool available=Gpt.LabPresent&&!E.Occupe&&!LancementVodka.VodkaTourne();
            var card=Ui.Carte(Ui.Section("Laboratoire de performances"),
                Ui.Note("Une seule modification pour la prochaine partie. Le laboratoire joue sur une copie de ta progression. Les avancées de cet essai resteront séparées. La partie suivante reprendra sur le moteur standard."),
                Gpt.LabPresent?null:Ui.Puce("Alerte","Le moteur de test est absent de cette installation."),
                Choix("Prochain lancement","gpt-lab",id,3,available,async key=>{
                    var reason=Gpt.BlockedTrial(key,ini);
                    if(!String.IsNullOrEmpty(reason)){Dire(reason,"Alerte");Rafraichir();return;}
                    if(key!="off"&&!await Demander("Essai sur une copie",Gpt.TrialTitle(key)+". La progression de cet essai ne remplacera pas ta partie. Les performances et la stabilité restent à vérifier."+(key=="hz"?" Cette option peut affecter le rythme de la simulation.":key=="avant"?" Le calcul à la demande peut provoquer des pauses dans une nouvelle zone.":""),"Préparer l’essai","Annuler",false)){Rafraichir();return;}
                    if(!LancementVodka.VodkaTourne())Gpt.ChooseTrial(key);
                    Rafraichir();
                }, new[]{"off","Standard","Partie habituelle"},new[]{"temoin","Témoin","Aucune optimisation d’essai"},
                   new[]{"carte","VRAM adaptative","Budget de la carte"},
                   new[]{"canaux","Accès indépendants","Cinq catégories mémoire"},new[]{"reserve","Réserve RAM","Transferts limités"},
                   new[]{"file","File de chargement","Attente côté GPU"},new[]{"libre","Tous les cœurs","Placement par Windows"},
                   new[]{"mem","Décompression","Cache selon la RAM"},new[]{"tas","Transferts","Blocs de 64 Mio"},
                   new[]{"actif","Lot attendu","Priorité des commandes"},new[]{"reveil","Réveil direct","Dernière écriture"},
                   new[]{"cpu","Traduction CPU","Grandes listes en premier"},new[]{"bar","Mémoire partagée","Moins de copies en RAM"},
                   new[]{"vram","Textures","Compactage dès 9 Gio"},new[]{"reflex","Reflex adaptatif","Plafond variable"},
                   new[]{"annonce","Annonce 120 Hz","60 FPS au maximum"},new[]{"hz","Cadence 120 Hz","Series X et écran ≥ 120 Hz"},
                   new[]{"sonde","Mesure des copies","Diagnostic mémoire"},
                   new[]{"mips","Réemploi des textures","Même budget mémoire"},new[]{"avant","Pipelines à la demande","Cache existant requis"}),
                Ui.Note("Comparaison automatique avec le témoin dès 60 s de charge similaire, à réglages de départ identiques. La cadence demandée ne garantit aucun niveau de FPS."));
            return card;
        }
    }
}