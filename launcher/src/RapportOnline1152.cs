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
        readonly ReleveGeneration1155 generation=new ReleveGeneration1155();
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
        string cache="non renseigné",detail="";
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
        static readonly Regex Route=new Regex(@"^\[([0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3})\] .{0,80}?hnh_route (?:contact_proche=1|contacts=([0-9]{1,9}) rattrapages=([0-9]{1,9}) retraits=([0-9]{1,9}) refus=([0-9]{1,9}) poses=([0-9]{1,9}))\s*$");
        long protections,ajustements,rendus,refusEtat,poses;
        DateTime dernierContact;
        int contactsVus,rapportsRoute;
        void SuiviRoute(string ligne) {
            Match m=Route.Match(ligne);
            TimeSpan heure;
            if(!m.Success || !TimeSpan.TryParseExact(m.Groups[1].Value,@"hh\:mm\:ss\.fff",Inv,out heure))return;
            DateTime t=(lignes==0?depart:dernier).Date.Add(heure);
            if(t<(lignes==0?depart:dernier).AddHours(-12))t=t.AddDays(1);
            if(t<depart.AddSeconds(-1)||t>DateTime.Now.AddMinutes(1))return;
            if(!m.Groups[2].Success){
                dernierContact=t;
                if(++contactsVus<=24)Ajouter(t,"Proximité de deux véhicules de joueurs. Demande de protection du contact.");
                return;
            }
            rapportsRoute++;
            protections+=long.Parse(m.Groups[2].Value,Inv);
            ajustements+=long.Parse(m.Groups[3].Value,Inv);
            rendus+=long.Parse(m.Groups[4].Value,Inv);
            refusEtat+=long.Parse(m.Groups[5].Value,Inv);
            poses+=long.Parse(m.Groups[6].Value,Inv);
        }
        int incidents,defauts,mesuresTirs;
        long salves;
        static readonly Regex AlerteTechnique=new Regex(@"^\[([0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3})\] .{0,96}?(?:invoker: native 0x[0-9A-Fa-f]{1,16} faulted: code ([0-9A-Fa-f]{8})\b|hnh_combat (tirs_locaux|impacts|mesures|envois|demandes|retours|effets_ignores)=([0-9]{1,10})\s*$)");
        // Désignations locales fixes. Aucun nom de joueur, modèle, numéro
        // d'arme, adresse mémoire ou autre extrait du journal n'est recopié.
        static readonly string[] Etapes={"impacts","mesures","envois","demandes","retours","effets_ignores"};
        static readonly string[] Libelles={
            "Impact local détecté sur une réplique",
            "Fin de la mesure de cet impact",
            "Dégâts remis à la couche réseau locale",
            "Demande de dégâts reçus sur ce PC",
            "Retour de l’appel de santé local",
            "Effet de tir distant ignoré"};
        readonly DateTime[] horodatages=new DateTime[Etapes.Length];
        readonly uint[] compteurs=new uint[Etapes.Length];
        DateTime dernierDefaut;
        void EtatCombat(StringBuilder b,bool acces){
            if(acces) b.AppendLine("- Le code 0xC0000005 indique une violation d’accès mémoire. Le bilan ne permet pas d’identifier la fonction qui a arrêté le jeu.");
            if(defauts>0)b.AppendLine("- Erreurs interceptées sur ce PC · "+defauts+". Dernière à "+Stamp(dernierDefaut)+". Une erreur interceptée peut être indépendante de la fermeture.");
            if(mesuresTirs>0)b.AppendLine("- Dernier signal de tir local à "+Stamp(dernierTir)+" · compteur "+salves+". Échantillonné au plus une fois par seconde, ce signal ne compte pas les balles.");
            if(!horodatages.Any(t=>t!=default(DateTime))){
                if(acces && mesuresTirs==0)b.AppendLine("- Aucune trace de tir ou d’impact exploitable. Impossible de dater un éventuel tir sur ce PC.");
                return;
            }
            b.AppendLine("\n### Derniers signaux de combat sur ce PC\n");
            for(int i=0;i<Etapes.Length;i++)if(horodatages[i]!=default(DateTime))
                b.AppendLine("- "+Stamp(horodatages[i])+" · "+Libelles[i]+" · compteur "+compteurs[i].ToString(Inv)+".");
            for(int i=0;i<=3;i+=3)if(horodatages[i]!=default(DateTime) &&
                (horodatages[i+1]<horodatages[i] || compteurs[i+1]!=compteurs[i]))
                b.AppendLine(i==0?"- Fin de mesure de l’impact non observée.":"- Retour de l’appel de santé non observé.");
            b.AppendLine("- Un relevé par seconde au maximum pour chaque compteur. Un arrêt brutal peut interrompre le journal. Un retour d’appel ne confirme pas la santé finale ni la réception sur l’autre PC.");
        }
        void TraiterAlerte(string texte) {
            Match m=AlerteTechnique.Match(texte);
            TimeSpan heure;
            if(!m.Success||!TimeSpan.TryParseExact(m.Groups[1].Value,@"hh\:mm\:ss\.fff",Inv,out heure))return;
            DateTime t=(lignes==0?depart:dernier).Date.Add(heure);
            if(t<(lignes==0?depart:dernier).AddHours(-12))t=t.AddDays(1);
            if(t<depart.AddSeconds(-1)||t>DateTime.Now.AddMinutes(1))return;
            if(m.Groups[2].Success){
                defauts++;
                dernierDefaut=t;
                if(defauts<=24)Ajouter(t, String.Equals(m.Groups[2].Value,"C0000005",StringComparison.OrdinalIgnoreCase)
                    ?"Erreur d’accès mémoire interceptée par le module.":"Appel du jeu en erreur, intercepté par le module.");
            }else{
                uint n;
                if(!UInt32.TryParse(m.Groups[4].Value,NumberStyles.None,Inv,out n) || n==0)return;
                int index=Array.IndexOf(Etapes,m.Groups[3].Value);
                if(index>=0){
                    horodatages[index]=t;
                    compteurs[index]=n;
                    return;
                }
                mesuresTirs++;
                salves=n;
                dernierTir=t;
                if(mesuresTirs<=12)Ajouter(t,"Tir local relevé. Projectile distant désactivé.");
            }
        }
        DateTime dernierTir,dernierePerte;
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
                if(l.Contains("hnh_route ")){SuiviRoute(l);continue;}
                if(l.Contains("invoker: native ")||l.Contains("hnh_combat ")){TraiterAlerte(l);continue;}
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
                if(debut)dernierePerte=default(DateTime);
                if(v[2]<a[2]&&dernierePerte!=default(DateTime)){
                    if((t-dernierePerte).TotalSeconds>0)Ajouter(t,"Départ "+F((t-dernierePerte).TotalSeconds)+" s après le premier relevé sans position fraîche. Cause inconnue.");
                    dernierePerte=default(DateTime);
                }
                if(v[7]>=v[2]-1)dernierePerte=default(DateTime);
                if(v[4]==1&&v[1]!=1){anomalies++;Ajouter(t,"À vérifier immédiatement, privilèges signalés hors hôte.");}
                if(actif&&v[2]>1){
                    bool alerte=v[7]<v[2]-1,manque=v[6]<v[2]-1;
                    if(alerte)instables++;
                    if(!alerte&&a[2]>1&&a[7]<a[2]-1)Ajouter(t,"Réception des positions rétablie.");
                    if(alerte&&a[2]>1&&a[7]>=a[2]-1)dernierePerte=t;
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
                if(l.Contains("frame generation")||l.StartsWith("settings ",StringComparison.Ordinal)
                    ||l.Contains("Streamline: stepped DLSS-G"))generation.Lire(l);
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
            var b=new StringBuilder("# HNH Online "+Appli.VersionTexte+" · bilan de partie\n\n");
            string fin=Fin(partie);
            b.AppendLine("Series "+(serie=="S"?"S":"X")+" · "+depart.ToString("dd/MM/yyyy HH:mm:ss",Inv)+" · heure locale · "+fin+".");
            b.AppendLine("\n## Moteur\n");
            if(categorieWindows!=null)b.AppendLine("- Windows · module au moment de la faute · "+categorieWindows+". Ce point de chute ne prouve pas la cause.");
            b.AppendLine("- Cache au démarrage · "+cache+".");
            generation.Ecrire(b);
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
            if(rapportsRoute>0){
                b.AppendLine("- Conduite · "+protections+" rapprochements protégés, "+rendus+" véhicules rendus au moteur avec précaution, "+refusEtat+" états invalides écartés.");
                b.AppendLine("- Suivi · "+poses+" poses proposées au réseau par le conducteur et "+ajustements+" corrections progressives de plus de 3 m, comptées par image et par voiture. Les recalages directs figurent dans les corrections de véhicules. Les dix dernières secondes peuvent manquer.");
            }
            if(contactsVus>0)b.AppendLine("- Dernière protection de proximité demandée à "+Stamp(dernierContact)+". Une proximité ne prouve ni un choc ni la cause d’une coupure.");
            EtatCombat(b,fin=="code non nul 0xC0000005");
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
        string categorieWindows;
        internal static void Terminer(string partie,string foyer,string serie,string journal,DateTime utc){
            TerminerSession(partie,foyer,serie,journal,utc,null);
        }
        internal static void TerminerSession(string partie,string foyer,string serie,string journal,DateTime utc,string categorie){
            try{new RapportOnline1152{categorieWindows=categorie}.Construire(partie,foyer,serie,journal,utc);}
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
