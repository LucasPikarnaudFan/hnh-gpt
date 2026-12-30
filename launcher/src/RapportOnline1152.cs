// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Globalization;
using System.Text;
using System.Text.RegularExpressions;

namespace Hnh {
    // Une session à la fois, après la fermeture du moteur et avant la libération du mutex.
    // Les messages des autres joueurs, chemins et identifiants ne sont jamais reproduits.
    internal sealed class RapportOnline1152 {
        static readonly CultureInfo Inv=CultureInfo.InvariantCulture;
        static readonly Regex Suivi=new Regex(@"^\[([0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3})\] .{0,180}?hnh_suivi t=([0-9]{1,10}) hot=([01]) nb=([0-4]) etat=([0-5]) mods=([01]) crea=([0-3]) rep=([0-3]) frais=([0-3]) auto=([0-9]{1,3}) assis=([0-4]) ping=([0-9]{1,5}) conflits=([0-9]{1,10}) doublons=([0-9]{1,10}) corrections=([0-9]{1,10})\s*$");
        static readonly Regex Caches=new Regex(@"startup cache reuse.{0,80}shader_hits=([0-9]{1,9}) shader_misses=([0-9]{1,9})");
        static readonly Regex Gen=new Regex(@"DLSS frame generation: (?:on,.{1,110}\(([234])x\)|off)");
        static readonly Regex Intervalles=new Regex(@" (dt_ms|title_drain_ms|title_present_ms|pso_wait_ms|gpu_wait_ms|draws)=([0-9]{1,9}(?:\.[0-9]{1,6})?)(?= |$)");
        static readonly string[] Etats={"fermé","ouverture","hôte","connexion","invité","lien perdu"};
        static readonly string[] Creations={"absent","disponible","édition","aperçu ou choix appliqué"};
        static readonly UTF8Encoding Utf=new UTF8Encoding(true);
        readonly StringBuilder numerique=new StringBuilder("heure_locale,t_ms,hote,joueurs,etat,mods,createur,repliques,frais,vehicules,assis,ping_max_ms,conflits,doublons,corrections\r\n");
        readonly List<KeyValuePair<DateTime,string>> faits=new List<KeyValuePair<DateTime,string>>();
        readonly List<int> pings=new List<int>();
        readonly List<string> limites=new List<string>();
        int lignes,pertes,instables,absents,anomalies,trous,ignores,pics,gels,erreurs,retards;
        long[] precedent;
        long conflits,doublons,corrections;
        double pire;
        DateTime instant,dernier,depart;
        string cache="non renseigné",fg="non renseignée",detail="";
        void Ajouter(DateTime t,string message){
            if(faits.Count<240)faits.Add(new KeyValuePair<DateTime,string>(t,message));
            else ignores++;
        }
        static void Ecrire(string dossier,string nom,string valeur){
            if(!DetectionLocale.Local(dossier)||!Directory.Exists(dossier))return;
            string dest=Path.Combine(dossier,nom);
            if(Directory.Exists(dest)||(File.Exists(dest)&&(!DetectionLocale.Local(dest)||new FileInfo(dest).Length>16*1024*1024)))return;
            Gpt.Atomic(dest,Utf.GetPreamble().Concat(Utf.GetBytes(valeur)).ToArray());
        }
        static bool Lisible(string f){return DetectionLocale.Local(f)&&File.Exists(f);}
        static readonly Regex Module=new Regex(@"^\[([0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3})\] .{0,96}?(pantins|vehicules|carte|reperes|combat) : ");
        int incidents;
        void Signal(string l){
            var m=Module.Match(l);
            TimeSpan heure;
            if(!m.Success||!TimeSpan.TryParseExact(m.Groups[1].Value,@"hh\:mm\:ss\.fff",Inv,out heure))return;
            DateTime t=(lignes==0?depart:dernier).Date.Add(heure);
            if(t<(lignes==0?depart:dernier).AddHours(-12))t=t.AddDays(1);
            if(t<depart.AddSeconds(-1)||t>DateTime.Now.AddMinutes(1))return;
            string section=m.Groups[2].Value;
            string signal=null;
            if(l.Contains("manque a ce jeu"))signal="Fonction indisponible pour le module "+section+".";
            else if(section=="pantins"){
                if(l.Contains("ne se charge pas"))signal="Échec du chargement d’un personnage distant.";
                else if(l.Contains("en vingt secondes"))signal="Personnage toujours absent après 20 s. Nouvelle demande.";
                else if(l.Contains("il prend le mien"))signal="Personnage non reconnu. Apparence de remplacement utilisée.";
            }else if(section=="vehicules"){
                if(l.Contains("en vingt secondes"))signal="Véhicule toujours absent après 20 s. Nouvelle demande.";
                else if(l.Contains("pas une voiture"))signal="Modèle de véhicule incompatible. Véhicule remplacé ou absent.";
            }else if(section=="combat" && l.Contains("je garde le mien"))signal="Météo de l’hôte inconnue sur ce PC.";
            if(signal!=null){incidents++;if(incidents<=48)Ajouter(t,signal);}
        }
        void Reseau(string f) {
            if(!Lisible(f)||File.GetLastWriteTimeUtc(f)<depart.ToUniversalTime())return;
            if(new FileInfo(f).Length>64L*1024*1024){limites.Add("Journal réseau hors limite de 64 Mio.");return;}
            foreach(string l in File.ReadLines(f)){
                if(l.Length>1024)continue;
                if(!l.Contains("hnh_suivi t=")){if(l.Contains(" : "))Signal(l);continue;}
                Match m=Suivi.Match(l);TimeSpan h;
                if(!m.Success||!TimeSpan.TryParseExact(m.Groups[1].Value,@"hh\:mm\:ss\.fff",Inv,out h)){anomalies++;continue;}
                if(lignes>=80000){limites.Add("Suivi limité aux 80 000 premiers relevés.");break;}
                DateTime t=(lignes==0?depart:dernier).Date.Add(h);
                if(t<(lignes==0?depart:dernier).AddHours(-12))t=t.AddDays(1);
                if(t<depart.AddSeconds(-1)||t>DateTime.Now.AddMinutes(1)){anomalies++;continue;}
                var v=new long[14];
                for(int i=0;i<14;i++)v[i]=long.Parse(m.Groups[i+2].Value,Inv);
                if(v[10]>60000){anomalies++;continue;}
                numerique.Append(m.Groups[1].Value).Append(',').AppendLine(string.Join(",",v.Select(x=>x.ToString(Inv))));
                bool debut=precedent==null||v[0]<precedent[0]||precedent[3]==0;
                long[] a=debut?new long[14]:precedent;
                bool actif=v[3]==2||v[3]==4;
                if(!debut&&(t-dernier).TotalSeconds>12){trous++;Ajouter(t,"Interruption du suivi de "+(int)(t-dernier).TotalSeconds+" s. Chargement ou suspension possible.");}
                if(debut||v[3]!=a[3]||v[1]!=a[1]||v[2]!=a[2]||v[4]!=a[4]||v[5]!=a[5])
                    Ajouter(t,"Salon "+Etats[v[3]]+" · "+v[2]+" présent(s) · mods "+(v[4]==1?"autorisés":"bloqués")+" · créateur "+Creations[v[5]]+".");
                if(v[3]==5&&a[3]!=5)pertes++;
                if(v[4]==1&&v[1]!=1){anomalies++;Ajouter(t,"À vérifier immédiatement, privilèges signalés hors hôte.");}
                if(actif&&v[2]>1){
                    bool alerte=v[7]<v[2]-1,manque=v[6]<v[2]-1;
                    if(alerte)instables++;
                    if(manque)absents++;
                    if(v[10]>0)pings.Add((int)v[10]);
                    if(v[10]>=120)retards++;
                    if((alerte&&a[7]>=a[2]-1)||(manque&&a[6]>=a[2]-1)||(v[10]>=120&&a[10]<120))
                        Ajouter(t,"À vérifier · "+v[6]+" réplique(s), "+v[7]+" état(s) frais pour "+(v[2]-1)+" distant(s) · délai "+(v[10]==0?"inconnu":v[10]+" ms")+".");
                }
                long c=Math.Max(0,v[11]-a[11]),d=Math.Max(0,v[12]-a[12]),r=Math.Max(0,v[13]-a[13]);
                conflits+=c;doublons+=d;corrections+=r;
                if(c+d+r>0)Ajouter(t,"Véhicules · +"+c+" conflits, +"+d+" doublons, +"+r+" corrections depuis le relevé précédent.");
                precedent=v;dernier=t;lignes++;
            }
        }
        static string F(double n){return n.ToString("0.###",Inv);}
        void Moteur(string f){
            if(!Lisible(f))return;
            if(new FileInfo(f).Length>256L*1024*1024){limites.Add("Journal moteur hors limite de 256 Mio.");return;}
            foreach(string l in File.ReadLines(f)){
                if(l.Length>16384)continue;
                if(l.Contains("startup cache reuse")){
                    var m=Caches.Match(l);if(m.Success)cache=m.Groups[1].Value+" shaders réutilisés, "+m.Groups[2].Value+" manquants";
                }
                if(l.Contains("DLSS frame generation: ")){
                    var m=Gen.Match(l);if(m.Success)fg=m.Groups[1].Success?"×"+m.Groups[1].Value:"arrêtée";
                }
                bool ralenti=l.Contains("hitch: frame interval exceeded threshold");
                bool gpu=l.Contains("DXGI_ERROR_DEVICE_REMOVED")||l.Contains("DXGI_ERROR_DEVICE_HUNG")||l.Contains("DXGI_ERROR_DEVICE_RESET");
                bool mem=l.Contains("E_OUTOFMEMORY")||l.Contains("out of memory");
                bool panic=l.Contains("panicked at")||l.Contains("EXCEPTION_ACCESS_VIOLATION")||l.Contains("Unhandled exception");
                if(!ralenti&&!gpu&&!mem&&!panic)continue;
                int fin=l.IndexOf("Z ",StringComparison.Ordinal); DateTime t;
                if(fin<19||fin>30||!DateTime.TryParse(l.Substring(0,fin+1),Inv,DateTimeStyles.RoundtripKind,out t))t=depart;
                else t=t.ToLocalTime();
                if(gpu||mem||panic){erreurs++;if(erreurs<=12)Ajouter(t,gpu?"Erreur de périphérique graphique.":mem?"Signal de mémoire insuffisante.":"Arrêt interne signalé par le moteur.");}
                if(!ralenti)continue;
                var valeurs=new Dictionary<string,double>();
                foreach(Match m in Intervalles.Matches(l))valeurs[m.Groups[1].Value]=double.Parse(m.Groups[2].Value,Inv);
                double dt;if(!valeurs.TryGetValue("dt_ms",out dt))continue;
                pics++;if(dt>=100)gels++;
                if(dt>=100||dt>pire){
                    string info=F(dt)+" ms";
                    foreach(string cle in new[]{"draws","title_drain_ms","title_present_ms","gpu_wait_ms","pso_wait_ms"})
                        if(valeurs.ContainsKey(cle))info+=" · "+cle+" "+F(valeurs[cle]);
                    if(dt>pire){pire=dt;detail=info;instant=t;}
                    if(dt>=100&&gels<=32)Ajouter(t,"Intervalle moteur "+info+".");
                }
            }
        }
        static string Stamp(DateTime t){return t.ToString("HH:mm:ss.fff",Inv);}
        static string Fin(string dossier){
            int n;
            foreach(string nom in new[]{"sortie.txt","session.ini"}){
                string f=Path.Combine(dossier,nom);
                if(!Lisible(f)||new FileInfo(f).Length>2048)continue;
                string val=File.ReadAllText(f).Trim();
                if(nom=="session.ini")val=Regex.Match(val,@"(?m)^code=(-?[0-9]{1,10})\r?$").Groups[1].Value;
                if(Int32.TryParse(val,out n))return n==0?"code 0":"code non nul 0x"+unchecked((uint)n).ToString("X8");
            }
            return "code inconnu";
        }
        void Construire(string partie,string foyer,string serie,string journal,DateTime utc){
            if(!DetectionLocale.Local(partie)||!Directory.Exists(partie))return;
            depart=utc.ToLocalTime();
            try{Reseau(journal);}catch(Exception){limites.Add("Lecture du suivi interrompue.");}
            foreach(var nom in new[]{"play.log","play.log.err"})
                try{Moteur(Path.Combine(partie,nom));}catch(Exception){limites.Add("Lecture moteur interrompue.");}
            var b=new StringBuilder("# HNH Online 1.15.2 · bilan de partie\n\n");
            b.AppendLine("Series "+(serie=="S"?"S":"X")+" · "+depart.ToString("dd/MM/yyyy HH:mm:ss",Inv)+" · heure locale · "+Fin(partie)+".");
            b.AppendLine("\n## Moteur\n");
            b.AppendLine("- Cache au démarrage · "+cache+".");
            b.AppendLine("- Génération DLSS annoncée · "+fg+". Aucune preuve du nombre d’images effectivement affichées.");
            b.AppendLine("- Alertes moteur · "+pics+" au total, dont "+gels+" à 100 ms ou plus. Chargements et menus inclus. Signaux graves reconnus · "+erreurs+".");
            if(detail.Length>0)b.AppendLine("- Plus long intervalle signalé à "+Stamp(instant)+" · "+detail+".");
            b.AppendLine("- draws compte les dessins. Les autres champs sont des temps en ms qui peuvent se chevaucher. Ne pas additionner ces alertes aux intervalles de simulation.");
            b.AppendLine("\n## Salon et véhicules\n");
            if(lignes==0)b.AppendLine("Suivi absent ou antérieur au démarrage. Impossible de conclure sur la liaison.");
            else{
                b.AppendLine("- "+lignes+" relevé(s) sur ce PC, toutes les 5 s et aux transitions. Interruptions de plus de 12 s · "+trous+". Relevés de perte de liaison · "+pertes+".");
                b.AppendLine("- Réplique manquante sur "+absents+" relevé(s), état distant ancien sur "+instables+". Une apparition en cours ou une transition peut l’expliquer.");
                pings.Sort();
                b.AppendLine(pings.Count==0?"- Délai réseau indisponible.":"- Délai maximal des pairs par relevé · médiane "+pings[(pings.Count-1)/2]+" ms, P95 "+pings[(int)Math.Ceiling(pings.Count*.95)-1]+" ms, maximum "+pings.Last()+" ms. "+retards+" relevé(s) ≥ 120 ms sur "+pings.Count+" renseignés.");
                b.AppendLine("- Véhicules · "+conflits+" conflits, "+doublons+" doublons, "+corrections+" corrections comptées. Le dernier intervalle peut manquer sur arrêt brutal.");
                b.AppendLine("- Dans suivi-online.csv, etat vaut 0 fermé, 1 ouverture, 2 hôte, 3 connexion, 4 invité ou 5 lien perdu. createur vaut 0 absent, 1 disponible, 2 édition ou 3 aperçu. Un ping nul est inconnu.");
                try{Ecrire(partie,"suivi-online.csv",numerique.ToString());}catch(Exception){limites.Add("Impossible de conserver le CSV du suivi.");}
            }
            if(incidents>0)b.AppendLine("- Alertes des modules · "+incidents+". Les 48 premières sont horodatées.");
            if(anomalies>0)b.AppendLine("- Incohérences à vérifier dans les relevés · "+anomalies+".");
            b.AppendLine("\n## Événements à rapprocher de la partie\n");
            foreach(var ev in faits.OrderBy(x=>x.Key))b.AppendLine("- "+Stamp(ev.Key)+" · "+ev.Value);
            if(faits.Count==0)b.AppendLine("Aucun événement reconnu.");
            if(ignores>0)limites.Add(ignores+" événements au-delà de la limite de la chronologie.");
            b.AppendLine("\nLes heures sont celles de ce PC. Chronologie limitée aux 32 premiers intervalles ≥ 100 ms, 12 signaux graves et 240 événements. Les coïncidences ne prouvent pas la cause. Les observations du PC distant ne sont pas collectées.\n");
            foreach(var s in limites)b.AppendLine("- "+s);
            try{b.AppendLine(CadenceOnline1152.Analyser(partie));}catch(Exception){b.AppendLine("Cadence non exploitable.");}
            string rapport=b.ToString();
            Ecrire(partie,"BILAN-ONLINE.md",rapport);
            Ecrire(foyer,"dernier-bilan-online.md",rapport);
        }
        internal static void Terminer(string partie,string foyer,string serie,string journal,DateTime utc){
            try{new RapportOnline1152().Construire(partie,foyer,serie,journal,utc);}
            catch(Exception){try{Ecrire(partie,"bilan-incomplet.txt","Le compte rendu est incomplet. Vérifier les journaux locaux et l’espace disponible.");}catch(Exception){}}
        }
        internal static string Dernier {
            get {
                var f=Path.Combine(OnlineXS.Foyer,"dernier-bilan-online.md");
                return Lisible(f)&&new FileInfo(f).Length<16*1024*1024?f:null;
            }
        }
        internal static void Ouvrir(){
            try{
                var f=Dernier;
                if(f==null)return;
                Process.Start(new ProcessStartInfo(Path.Combine(Environment.SystemDirectory,"notepad.exe"),"\""+f+"\""){UseShellExecute=false});
            }catch(Exception){System.Windows.MessageBox.Show("Le bilan reste disponible dans le dossier local des parties Online.");}
        }
    }
}
