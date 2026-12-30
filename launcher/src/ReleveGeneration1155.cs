// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;

namespace Hnh {
    // Extraction par valeurs bornées. Ne jamais exporter de fragment de chemin,
    // message du fournisseur, identifiant utilisateur ou ligne de configuration.
    internal sealed class ReleveGeneration1155 {
        static readonly Regex Depart=new Regex(@"(?:^|, | )frame_generation=(off|[234]x)(?:,|$)");
        static readonly Regex Choix=new Regex(@"(?:^|, | )frame_generator=(fsr|dlss|xess)(?:,|$)");
        static readonly Regex Mode=new Regex(@"(DLSS|FSR) frame generation: on,.{1,110}\(([234])x\)");
        static readonly Regex Actif=new Regex(@"DLSS frame generation: running status=0x([a-fA-F0-9]{1,8}) presented_each=([0-6])(?: |$)");
        static readonly Regex Refus=new Regex(@"\bslIsFeatureSupported result ([0-9]{1,3})(?: |$)");
        static readonly Regex Disponible=new Regex(@"frame generation by (DLSS|FSR) available:.{1,90}\(([234])x\)");
        readonly int[] vus=new int[7];
        int pauses,retours,relances,autres;
        uint erreurs;
        string souhaite="non renseigné",annonce="non renseignée",dlss="inconnu",fsr="inconnu",cause="";
        internal void Lire(string l) {
            if(l.StartsWith("settings ",StringComparison.Ordinal)){
                const string marque=" options set: ";
                int i=l.IndexOf(marque,StringComparison.Ordinal);
                if(i<0)return;
                string champs=l.Substring(i+marque.Length);
                var m=Depart.Match(champs);
                if(!m.Success)return;
                var g=Choix.Match(champs);
                souhaite=m.Groups[1].Value=="off"?"arrêt":(g.Success?g.Groups[1].Value.ToUpperInvariant():"Auto")+" ×"+m.Groups[1].Value[0];
                return;
            }
            if(l.Contains("frame generation by ")){
                var d=Disponible.Match(l);
                if(d.Success) {
                    var plafond="jusqu'à ×"+d.Groups[2].Value;
                    if(d.Groups[1].Value=="FSR")fsr=plafond;else dlss=plafond;
                }
                if(l.Contains("frame generation by FSR not there:"))fsr="indisponible";
                if(l.Contains("frame generation by DLSS not there:")){
                    dlss="indisponible";
                    switch(Refus.Match(l).Groups[1].Value){
                        case "2": cause="Le pilote NVIDIA est signalé incompatible.";break;
                        case "3": cause="La version de Windows est signalée incompatible.";break;
                        case "4": cause="La planification GPU à accélération matérielle est signalée inactive.";break;
                        case "6": case "7": cause="Le GPU utilisé est signalé incompatible.";break;
                        default: cause="Vérifie les composants DLSS-G dans le launcher.";break;
                    }
                }
            }
            if(l.Contains("frame generation: on,")){
                var m=Mode.Match(l);
                if(m.Success)annonce=m.Groups[1].Value+" ×"+m.Groups[2].Value;
            }
            if(l.Contains("frame generation: off;")||l.Contains("frame generation off at the start"))annonce="arrêtée";
            if(l.Contains("frame generation is off for the rest of the run:"))annonce="interrompue par le moteur";
            if(l.Contains("Streamline: stepped DLSS-G"))cause="Le pilote a réduit le multiplicateur demandé.";
            if(l.Contains("DLSS frame generation: paused for frame"))pauses++;
            if(l.Contains("DLSS frame generation: window focus regained"))retours++;
            if(l.Contains("DLSS frame generation: showed one frame per present"))relances++;
            if(l.Contains("DLSS frame generation: running ")){
                var m=Actif.Match(l);
                if(!m.Success){autres++;return;}
                uint statut=Convert.ToUInt32(m.Groups[1].Value,16);
                erreurs|=statut;
                if(statut==0)vus[m.Groups[2].Value[0]-'0']++;
                else autres++;
            }
        }
        internal void Ecrire(StringBuilder b){
            b.AppendLine("- Génération au démarrage · réglage lu "+souhaite+". Dernière annonce du moteur · "+annonce+".");
            b.AppendLine("- Détection par le moteur au départ · DLSS-G "+dlss+", FSR "+fsr+".");
            if(cause!="")b.AppendLine("- "+cause);
            int total=vus.Sum();
            if(total>0){
                string lecture=String.Join(", ",Enumerable.Range(0,vus.Length).Where(i=>vus[i]!=0)
                    .Select(i=>vus[i]+" à "+(i==0?"zéro présentation":"×"+i)));
                b.AppendLine("- Streamline · "+total+" relevés valides de presented_each · "+lecture+". Un relevé environ toutes les dix secondes, menus et reprises inclus.");
                if(vus.Skip(2).Sum()==0)b.AppendLine("- Aucune présentation supplémentaire observée sur ces relevés. Vérifie le premier plan du jeu et teste FSR ×2 s'il est proposé.");
            }else b.AppendLine("- Aucun relevé Streamline exploitable.");
            if(pauses+retours+relances!=0)b.AppendLine("- DLSS-G · pauses signalées "+pauses+", retours au premier plan "+retours+", tentatives de reprise après blocage "+relances+".");
            if(autres!=0)b.AppendLine("- "+autres+" relevés exclus, état non reconnu ou erreur Streamline. Masque cumulé 0x"+erreurs.ToString("X")+".");
            if((erreurs&1)!=0)b.AppendLine("- Résolution de sortie signalée trop faible pour DLSS-G.");
            if((erreurs&2)!=0)b.AppendLine("- Reflex non détecté par Streamline.");
            if((erreurs&4)!=0)b.AppendLine("- Format HDR signalé incompatible.");
            b.AppendLine("- Ces relevés ponctuels du pilote ne mesurent ni les FPS réels ni les images vues sur l'écran. Les annonces FSR ne prouvent pas la présentation.");
        }
    }
}
