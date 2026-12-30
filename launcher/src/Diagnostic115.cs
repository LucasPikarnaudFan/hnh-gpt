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
        // Une ligne par état, uniquement les compteurs autorisés. Ni ligne de log ni chemin.
        internal static string Rapport(string foyer,string serie){
            var dir=Path.Combine(foyer,"parties");
            if(!DetectionLocale.Local(dir))return "";
            var partie=Directory.EnumerateDirectories(dir).Where(d=>Regex.IsMatch(Path.GetFileName(d),
                @"\A\d{8}-\d{6}-(?:[a-f0-9]{32}-)?mods\z")).OrderByDescending(x=>x,StringComparer.Ordinal)
                .FirstOrDefault(d=>DetectionLocale.Local(d)&&DetectionLocale.Local(Path.Combine(d,"play.log")));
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
            var log=Path.Combine(partie,"play.log");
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
            return "HNH Online · rapport 1.15.0 · Series "+(serie=="S"?"S":"X")+
                   "\nFin de partie · "+statut+"\nDLSS-G · "+fg+"\nCache · "+hits+" retrouvés, "+misses+" manquants";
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
                Briques.Interrupteur("carte-online",L("Repères sur la carte","Map markers"),
                L("Désactive-les pour isoler un plantage lors d’un déplacement. Ce choix vaut pour ce PC jusqu’à la fermeture du launcher.",
                    "Turn off to troubleshoot a crash while moving. This applies on this PC until you exit the launcher."),
                carteOnline115,!onlineOccupe&&!VerrouVersion,v=>{carteOnline115=v;Rafraichir();}),
                Ui.Rangee(lire,copier),info);
        }
    }
}
