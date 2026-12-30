// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;

namespace Hnh {
    internal static class Diagnostic115 {
        // Le journal SHVI est recréé à chaque démarrage. Garder uniquement les trois sommes
        // pour cette partie, sans pseudo, position, code ou autre contenu du journal.
        internal static void CompterVoitures(string journal,string partie,DateTime depart){
            try {
                if(!DetectionLocale.Local(journal))return;
                var fi=new FileInfo(journal);
                if(!fi.Exists||fi.LastWriteTimeUtc<depart||fi.Length>64L*1024*1024)return;
                long conflits=0,doublons=0,corrections=0;int releves=0;
                var motif=new Regex(@"vehicules : conflits=([0-9]{1,10}) doublons=([0-9]{1,10}) corrections=([0-9]{1,10})\s*$");
                foreach(var ligne in File.ReadLines(journal)){
                    if(ligne.Length>2400||!ligne.Contains("vehicules : conflits="))continue;
                    var m=motif.Match(ligne);
                    if(!m.Success)continue;
                    releves++;conflits+=Int64.Parse(m.Groups[1].Value);doublons+=Int64.Parse(m.Groups[2].Value);corrections+=Int64.Parse(m.Groups[3].Value);
                }
                if(releves==0)return;
                using(var fs=new FileStream(Path.Combine(partie,"vehicules.txt"),FileMode.CreateNew,FileAccess.Write,FileShare.None))
                using(var sw=new StreamWriter(fs,Encoding.ASCII))sw.Write(conflits+" "+doublons+" "+corrections);
            }catch(IOException){}catch(UnauthorizedAccessException){}catch(ArgumentException){}
        }
        // Aucune image interpolée. Ne jamais franchir un trou de capture.
        static string Cadence(string partie) {
            var csv=Path.Combine(partie,"latence.csv");
            if(!DetectionLocale.Local(csv)||!File.Exists(csv)||new FileInfo(csv).Length>256L*1024*1024)return "";
            try {
                using(var fs=File.Open(csv,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete))
                using(var sr=new StreamReader(fs)) {
                    var entete=(sr.ReadLine()??"").Split(',');
                    int image=Array.IndexOf(entete,"frame"),temps=Array.IndexOf(entete,"sim_start_us"),carte=Array.IndexOf(entete,"card_us");
                    if(image<0||temps<0)return "";
                    long dernier=-1,horloge=0;double total=0,gpu=0;
                    int compte=0,lentes=0,trous=0,mesures=0;
                    string ligne;
                    while((ligne=sr.ReadLine())!=null) {
                        if(ligne.Length>1024)break;
                        var champs=ligne.Split(',');
                        long frame,us,duree;
                        if(champs.Length!=entete.Length||!Int64.TryParse(champs[image],out frame)||frame<0||
                            !Int64.TryParse(champs[temps],out us)||us<=0)continue;
                        if(carte>=0&&Int64.TryParse(champs[carte],out duree)&&duree>0){gpu+=duree;mesures++;}
                        if(dernier>=0){
                            if(frame==dernier+1&&us>horloge){
                                long delta=us-horloge;total+=delta;compte++;
                                if(delta>=100000)lentes++;
                            }else trous++;
                        }
                        dernier=frame;horloge=us;
                    }
                    if(compte<30)return "";
                    return "\nSimulation · "+(1e6*compte/total).ToString("0.0")+" FPS sur "+compte+" intervalles consécutifs"+
                        "\nIntervalles ≥ 100 ms · "+lentes+"    /    ruptures de mesure · "+trous+
                        (mesures==0?"":"\nTemps GPU moyen · "+(gpu/mesures/1000).ToString("0.00")+" ms");
                }
            }catch(IOException){return "";}catch(UnauthorizedAccessException){return "";}
        }
        // Une ligne par état, uniquement les compteurs autorisés. Ni ligne de log ni chemin.
        internal static string Rapport(string foyer,string serie){
            var dir=Path.Combine(foyer,"parties");
            if(!DetectionLocale.Local(dir))return "";
            var partie=Directory.EnumerateDirectories(dir).Where(d=>Regex.IsMatch(Path.GetFileName(d),
                @"\A\d{8}-\d{6}-(?:[a-f0-9]{32}-)?mods\z")).OrderByDescending(x=>x,StringComparer.Ordinal)
                .FirstOrDefault(d=>DetectionLocale.Local(d)&&DetectionLocale.Local(Path.Combine(d,"play.log"))&&
                    DetectionLocale.Local(Path.Combine(d,"env-depart.txt"))&&OnlinePartie.Est(d));
            if(partie==null)return "";
            string statut="inconnue",fg="non confirmé",misses="NA",hits="NA";
            var sortie=Path.Combine(partie,"sortie.txt");
            int rc;
            if(DetectionLocale.Local(sortie)&&new FileInfo(sortie).Length<24&&Int32.TryParse(File.ReadAllText(sortie),out rc))
                statut=rc==0?"normale":"0x"+unchecked((uint)rc).ToString("X8");
            var ancien=Path.Combine(partie,"session.ini");
            if(statut=="inconnue"&&DetectionLocale.Local(ancien)&&new FileInfo(ancien).Length<2048){
                var code=Regex.Match(File.ReadAllText(ancien),@"(?m)^code=(-?[0-9]{1,10})\r?$");
                if(code.Success&&Int32.TryParse(code.Groups[1].Value,out rc))
                    statut=rc==0?"normale":"0x"+unchecked((uint)rc).ToString("X8");
            }
            foreach(string log in new[]{Path.Combine(partie,"play.log"),Path.Combine(partie,"play.log.err")}){
                if(!DetectionLocale.Local(log)||!File.Exists(log))continue;
                using(var flux=File.Open(log,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete)){
                    if(flux.Length>0) {
                        var bloc=new byte[(int)Math.Min(flux.Length,4*1024*1024)];
                        for(int i=0;i<2;i++){
                            if(i==1){if(flux.Length<=bloc.Length)break;flux.Position=flux.Length-bloc.Length;}
                            string morceau=Encoding.UTF8.GetString(bloc,0,flux.Read(bloc,0,bloc.Length));
                            foreach(Match m in Regex.Matches(morceau,@"DLSS frame generation: (?:on,[^\r\n]{1,110}\(([234])x\)|off)"))
                                fg=m.Groups[1].Success?"×"+m.Groups[1].Value+" demandé au moteur":"arrêtée";
                            var cache=Regex.Match(morceau,@"startup cache reuse[^\r\n]{0,80}shader_hits=(\d{1,9}) shader_misses=(\d{1,9})");
                            if(cache.Success){hits=cache.Groups[1].Value;misses=cache.Groups[2].Value;}
                        }
                    }
                }
            }
            string autos="";
            var veh=Path.Combine(partie,"vehicules.txt");
            if(DetectionLocale.Local(veh)&&File.Exists(veh)&&new FileInfo(veh).Length<72){
                var bilan=Regex.Match(File.ReadAllText(veh),@"\A([0-9]{1,18}) ([0-9]{1,18}) ([0-9]{1,18})\z");
                if(bilan.Success)autos="\nVoitures · "+bilan.Groups[1].Value+" conflits, "+bilan.Groups[2].Value+" doublons évités, "+bilan.Groups[3].Value+" corrections";
            }
            return (OnlinePartie.Est(partie)?"HNH Online":"HNH Mods")+ " · rapport "+Appli.VersionTexte+" · Series "+(serie=="S"?"S":"X")+
                   "\nFin de partie · "+statut+(statut=="0x80000003"?"\n"+DemarrageJeu.Message(DemarrageJeu.Lire(partie)):"")+"\nDLSS-G · "+fg+"\nCache · "+hits+" retrouvés, "+misses+" manquants"+Cadence(partie)+autos;
        }
    }

    sealed partial class VuePrincipale {
        bool carteOnline115=true;
        FrameworkElement DiagnosticOnline(){
            var info=Ui.Txt("",14,"Doux");
            var copier=B("rapport-online",L("Copier le diagnostic","Copy diagnostics"),()=>{
                try {Clipboard.SetText(info.Text);Dire(L("Résumé copié.","Summary copied."),"Bon");}
                catch(System.Runtime.InteropServices.ExternalException){Dire(L("Presse-papiers indisponible.","Clipboard unavailable."),"Alerte");}
            },null,false);
            var lire=B("lire-online",L("Voir le dernier diagnostic","Show latest diagnostics"),async ()=>{
                string serie=OnlineXS.Serie, foyer=OnlineXS.Foyer;
                try{
                    string bilan=await Task.Run(()=>Diagnostic115.Rapport(foyer,serie));
                    if(serie!=OnlineXS.Serie)return;
                    copier.IsEnabled=bilan.Length!=0;
                    info.Text=copier.IsEnabled?bilan:L("Aucun journal pour ce profil.","No log for this profile.");
                }catch(Exception){copier.IsEnabled=false;info.Text=L("Journal indisponible.","Log unavailable.");}
            });
            return Ui.Carte(Ui.Section(L("Suivi des joueurs","Player tracking")),
                Briques.Interrupteur("carte-online",L("Carte F4 et mini-carte HNH","F4 map and HNH radar"),
                    L("F4 agrandit la carte du groupe si la place suffit. Nord en haut. Survole une flèche pour lire le pseudo et la distance. Les flèches pâles attendent une position récente. Utilise le mode fenêtré ou sans bordures.",
                      "F4 expands the group map when space allows. North is up. Hover to see name and distance. Faded arrows are waiting for fresh positions. Use windowed or borderless mode."),
                    carteOnline115,!onlineOccupe&&!VerrouVersion,v=>{carteOnline115=v;Rafraichir();}),
                Ui.Note(L("Les marqueurs d’objectif HNH et les tirs visuels distants sont suspendus. Les dégâts restent actifs.",
                    "HNH objective markers and remote tracer effects are paused. Damage remains active.")),
                Ui.Rangee(lire,copier),info);
        }
    }
}
