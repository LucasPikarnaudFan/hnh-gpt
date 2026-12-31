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
        readonly StringBuilder numerique=new StringBuilder("heure_locale,t_ms,hote,joueurs,etat,menu,createur,repliques,frais,vehicules,assis,ping_max_ms,conflits,doublons,corrections\r\n");
        readonly List<KeyValuePair<DateTime,string>> faits=new List<KeyValuePair<DateTime,string>>();
        readonly List<int> pings=new List<int>();
        readonly List<string> limites=new List<string>();
        int lignes,pertes,instables,absents,anomalies,trous,ignores,pics,gels,erreurs,retards;
        long[] precedent;
        long conflits,doublons,corrections;
        double pire;
        DateTime instant,dernier,depart;
        string cache="non renseigné",detail="";
        // Les gels qui précèdent un arrêt en disent plus que ceux du chargement : les derniers sont gardés aussi.
        readonly Queue<KeyValuePair<DateTime,string>> derniersGels=new Queue<KeyValuePair<DateTime,string>>();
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
        static readonly Regex Module=new Regex(@"^\[([0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3})\] .{0,96}?(pantins|vehicules|carte|reperes|noms|combat) : ");
        static readonly Regex Route=new Regex(@"^\[([0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3})\] .{0,80}?hnh_route (?:contact_proche=1|contacts=([0-9]{1,9})(?: rattrapages=([0-9]{1,9}))? retraits=([0-9]{1,9}) refus=([0-9]{1,9}) poses=([0-9]{1,9}))\s*$");
        long protections,ajustements,rendus,refusEtat,poses;
        DateTime dernierContact;
        int contactsVus,rapportsRoute;
        void SuiviRoute(string ligne) {
            Match m=Route.Match(ligne);
            TimeSpan heure;
            if(!m.Success || !TimeSpan.TryParseExact(m.Groups[1].Value,@"hh\:mm\:ss\.fff",Inv,out heure))return;
            DateTime t=(lignes==0?depart:dernier).Date.Add(heure);
            if(t<(lignes==0?depart:dernier).AddHours(-12))t=t.AddDays(1);
            if(!DansLaPartie(t))return;
            if(!m.Groups[2].Success){
                dernierContact=t;
                if(++contactsVus<=24)Ajouter(t,"Proximité de deux véhicules de joueurs. Demande de protection du contact.");
                return;
            }
            rapportsRoute++;
            protections+=long.Parse(m.Groups[2].Value,Inv);
            // (Le menu 1.17 pose les copies à leur place : il n'a plus de rattrapage à compter, et le bilan n'en dit rien.)
            ajustementsVus|=m.Groups[3].Success;
            long n=m.Groups[3].Success?long.Parse(m.Groups[3].Value,Inv):0;
            if(n!=0){dernierRattrapage=t;derniereCorrection=n;}
            ajustements+=n;
            rendus+=long.Parse(m.Groups[4].Value,Inv);
            refusEtat+=long.Parse(m.Groups[5].Value,Inv);
            poses+=long.Parse(m.Groups[6].Value,Inv);
        }
        // Les événements d'ouverture peuvent occuper toute la chronologie. Ces
        // petits historiques de fin restent disponibles même sur une partie longue.
        readonly Queue<string> dernierSalon=new Queue<string>(), dernieresSorties=new Queue<string>();
        static void Retenir(Queue<string> file,string ligne,int maximum){
            if(file.Count==maximum)file.Dequeue();
            file.Enqueue(ligne);
        }
        DateTime finObservee,dernierSignal,dernierRattrapage;
        string finSignal;
        int? codeObserve;
        bool fluxIncomplet;
        int baisses,changements;
        long derniereCorrection;
        string dernierRole;
        bool DansLaPartie(DateTime t){
            return t>=depart.AddSeconds(-1)&&t<=(finObservee==default(DateTime)?DateTime.Now.AddMinutes(1):finObservee.AddSeconds(1));
        }
        void ObserverSalon(DateTime t,long[] v,long[] a,bool debut){
            bool actif=v[3]==2||v[3]==4,avant=a[3]==2||a[3]==4;
            if(actif)dernierRole=Etats[v[3]];
            string etat=Etats[v[3]]+" · "+v[2]+" présent(s)";
            if(actif)etat+=" · "+v[7]+"/"+Math.Max(0,v[2]-1)+" état(s) frais, "+v[6]+" réplique(s), "+v[8]+" véhicule(s), "
                +v[9]+" assis · délai "+(v[10]==0?"inconnu":v[10]+" ms");
            Retenir(dernierSalon,Stamp(t)+" · "+etat,6);
            if(debut||!avant)return;
            if(actif&&v[3]!=a[3]){
                changements++;
                Retenir(dernieresSorties,Stamp(t)+" · rôle local "+Etats[a[3]]+" → "+Etats[v[3]]+".",6);
            }
            if(actif&&v[2]<a[2]){
                baisses++;
                string fraicheur=a[7]>=a[2]-1?"états distants encore frais":"au moins un état distant ancien";
                Retenir(dernieresSorties,Stamp(t)+" · effectif "+a[2]+" → "+v[2]+" · "+fraicheur+" au relevé précédent, "
                    +F((t-dernier).TotalSeconds)+" s plus tôt"+(dernierePerte==default(DateTime)?"":" · première anomalie de fraîcheur "+Stamp(dernierePerte))+".",6);
            }else if(v[3]==5){
                Retenir(dernieresSorties,Stamp(t)+" · perte de liaison signalée sur ce PC.",6);
            }
        }
        static readonly Regex Etape=new Regex(@"^\[([0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3})\] .{0,80}?hnh_veh(1156b|1157) etape=(depart|reprise|encombre|demande|creee|siege|retour)\s*$");
        static readonly Regex Siege=new Regex(@"^\[([0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3})\] .{0,80}?hnh_siege1157 etape=(demande|accord|refus|entree|place|confirme|attente|bloque|sortie)\s*$");
        static readonly Regex Physique=new Regex(@"^\[([0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3})\] .{0,80}?hnh_physique1157 verticale=([0-9]{1,9}) rotation=([0-9]{1,9}) frein=([0-9]{1,9}) recopie=([0-9]{1,9})\s*$");
        static readonly string[] ActionsSiege={"demande","accord","refus","entree","place","confirme","attente","bloque","sortie"};
        static readonly string[] LibellesSiege={"place demandée","place accordée par l’hôte","place refusée par l’hôte","animation d’entrée engagée","placement direct demandé","occupant confirmé à la relecture","position ou véhicule en attente","accès au siège bloqué","siège libéré"};
        readonly Queue<string> traceSiege=new Queue<string>();
        readonly long[] physique=new long[4];
        string versionVeh;
        int intervallesPhysique;
        int rattrapees;                       // fautes du pilote graphique que le moteur a laissées passer sans fermer le jeu
        int contactsVides;                    // contacts entre deux corps vidés pendant que le jeu les relevait : le moteur l'écrit à la 1re, 2e, 4e, 8e fois
        static readonly Regex Fois=new Regex(@"\bfois=([0-9]{1,9})\b",RegexOptions.CultureInvariant);
        string exceptionSansHeure;
        DateTime avantException,apresException;
        static readonly string[] ActionsVeh={"depart","reprise","encombre","demande","creee","siege","retour"};
        static readonly string[] LibellesVeh={"démarrage","véhicule local réutilisé","apparition reportée, place occupée","demande de création","réplique disponible","placement demandé","retour de la commande de placement"};
        readonly System.Collections.Generic.Queue<string> traceVeh=new System.Collections.Generic.Queue<string>();
        static readonly Regex Conduite=new Regex(@"^\[([0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3})\] .{0,80}?hnh_conduite blocages=([0-9]{1,9})(?: degagements=([0-9]{1,9}))? attentes=([0-9]{1,9}) poses_agees=([0-9]{1,9})\s*$");
        static readonly Regex Passants=new Regex(@"^\[([0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3})\] .{0,80}?hnh_passants demandes=([0-9]{1,10}) lots=([0-9]{1,10}) emis=([0-9]{1,10}) recus=([0-9]{1,10}) lies=([0-9]{1,10}) ambigus=([0-9]{1,10}) rejetes=([0-9]{1,10}) max_cm=([0-9]{1,10}) indispo=([0-9]{1,10})\s*$");
        static readonly Regex Liaisons=new Regex(@"^\[([0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3})\] .{0,80}?hnh_liaisons pairs=([0-3]) mesures=([0-3]) extrapoles=([0-3]) figes=([0-3]) age_max_ms=([0-9]{1,10}) sans_ping=([0-3])\s*$");
        static readonly string[] EtatsVisibilite={"masque","transparent","retabli","ecart","reprise","bloque","verifie"};
        static readonly string[] LibellesVisibilite={"réplique masquée","réplique transparente","rétablissement demandé","écart de position","recréation demandée après écart prolongé","blocage signalé","état de la réplique vérifié"};
        static readonly Regex Visibilite=new Regex(@"^\[([0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3})\] .{0,80}?hnh_visible etat=("+string.Join("|",EtatsVisibilite)+@")\s*$");
        readonly int[] visibilite=new int[EtatsVisibilite.Length];
        string finVisibilite;
        readonly long[] passants=new long[9],liaisons=new long[6];
        int rapportsPassants,rapportsLiaisons;
        void ReleverReseau(Match m,bool rue){
            var total=rue?passants:liaisons;
            var v=new long[total.Length];
            for(int i=0;i<v.Length;i++){
                uint n;
                if(!UInt32.TryParse(m.Groups[i+2].Value,NumberStyles.None,Inv,out n))return;
                v[i]=n;
            }
            if(rue){
                // Un candidat reçu compte au plus une fois. Le rayon d'association est de 2,5 m.
                if(v[4]+v[5]>v[3] || v[7]>250 || (v[4]==0&&v[7]!=0))return;
                rapportsPassants++;
            }else{
                // Les positions figées sont déjà comprises dans celles au-delà du tampon.
                if(v[0]==0 || v[1]>v[0] || v[2]>v[1] || v[3]>v[2] || v[4]>0xffffff || v[5]>v[0] || (v[1]==0&&v[4]!=0))return;
                rapportsLiaisons++;
            }
            int maximum=rue?7:4;
            for(int i=0;i<v.Length;i++)total[i]=i==maximum?Math.Max(total[i],v[i]):total[i]+v[i];
        }
        static readonly Regex Style=new Regex(@"^\[([0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3})\] .{0,80}?hnh_style (envoi=1|confirme=1|activation=[01] lecture=[01]|recu=1|preparation=1|annule=1|pose=[01] incomplet=[01]|identique=1|chargement=1|diagnostic=(?:absent|different|instable|partiel)|retenue=(local|stabilisation|vehicule|mission|etat|modele|corps|catalogue))\s*$");
        static readonly string[] Retenues={"local","stabilisation","vehicule","mission","etat","modele","corps","catalogue"};
        static readonly string[] Causes={"joueur local","stabilisation","véhicule","mission","état","modèle","corps","catalogue"};
        readonly long[] conduite=new long[4];
        bool ajustementsVus,degagementsVus;
        int envoisStyle,confirmesStyle,recusStyle,attentesStyle,posesStyle,echecsStyle,annulationsStyle,preparationsStyle;
        int identiquesStyle,chargementsStyle,absentsStyle,differentsStyle,instablesStyle,partielsStyle,reportsCorps;
        bool vuStyle;
        string activation,finStyle,finConduite,dernierMotif;
        readonly FauteOnline1159 faute=new FauteOnline1159();
        readonly MenuOnline1159 ajouts=new MenuOnline1159();
        readonly Mesures1160 mesures=new Mesures1160();
        readonly Bilan1170 mesures1170=new Bilan1170();
        int joueursMax;                       // le plus de joueurs vus ensemble, moi compris ; 0 : la partie ne s'est pas ouverte
        int appuisF5;                         // F5 : « commandes à pied, même au volant », une touche du moteur à côté de F4
        bool aPiedF5;
        DateTime premierF5,dernierF5;
        // La touche change les commandes sans rien écrire à l'écran. Le joueur croit que ses touches ont changé toutes seules.
        void ToucheF5(string l){
            appuisF5++;
            aPiedF5=l.Contains("active=true");
            DateTime t=HeureDuJournal(l);
            if(t==default(DateTime))return;
            if(premierF5==default(DateTime))premierF5=t;
            dernierF5=t;
            if(appuisF5<=12)Ajouter(t,aPiedF5?"F5 a changé les touches · au volant, celles de la marche.":"F5 a rendu les touches de la conduite.");
        }
        string PhraseF5(){
            string heure=premierF5==default(DateTime)?"":(appuisF5>1?", la première à ":" à ")+premierF5.ToString("HH:mm:ss",Inv);
            return "- F5 a changé tes touches "+appuisF5+" fois"+heure+". Au volant, elles deviennent celles de la marche"
                +(aPiedF5?", et elles l’étaient encore à la fin.":dernierF5==default(DateTime)?".":" ; elles sont revenues à "+dernierF5.ToString("HH:mm:ss",Inv)+".");
        }
        readonly ReleveImages1161 images=new ReleveImages1161();
        // L'heure d'une ligne du menu, si elle est bien de cette partie.
        bool Dater(string l,out DateTime t){
            TimeSpan h;
            DateTime reference=lignes==0?depart:dernier;
            t=default(DateTime);
            if(l.Length<14||l[0]!='['||!TimeSpan.TryParseExact(l.Substring(1,12),@"hh\:mm\:ss\.fff",Inv,out h))return false;
            t=reference.Date.Add(h);
            if(t<reference.AddHours(-12))t=t.AddDays(1);
            return DansLaPartie(t);
        }
        void Contexte(string l,Regex format){
            Match m=format.Match(l);
            TimeSpan h;
            if(!m.Success||!TimeSpan.TryParseExact(m.Groups[1].Value,@"hh\:mm\:ss\.fff",Inv,out h))return;
            DateTime reference=lignes==0?depart:dernier;
            DateTime t=reference.Date.Add(h);
            if(t<reference.AddHours(-12))t=t.AddDays(1);
            if(!DansLaPartie(t))return;
            if(format==Passants||format==Liaisons){
                ReleverReseau(m,format==Passants);
                return;
            }
            if(format==Visibilite){
                int i=Array.IndexOf(EtatsVisibilite,m.Groups[2].Value);
                if(i<0)return;
                visibilite[i]++;
                finVisibilite=Stamp(t)+" · "+LibellesVisibilite[i];
                return;
            }
            if(format==Etape){
                int a=Array.IndexOf(ActionsVeh,m.Groups[3].Value);
                if(a<0)return;
                versionVeh=m.Groups[2].Value=="1157"?"1.15.7":"1.15.6 B";
                Retenir(traceVeh,Stamp(t)+" · "+LibellesVeh[a],8);
                return;
            }
            if(format==Siege){
                int a=Array.IndexOf(ActionsSiege,m.Groups[2].Value);
                if(a>=0)Retenir(traceSiege,Stamp(t)+" · "+LibellesSiege[a],12);
                return;
            }
            if(format==Physique){
                for(int i=0;i<4;i++)physique[i]+=long.Parse(m.Groups[i+2].Value,Inv);
                intervallesPhysique++;
                return;
            }
            if(format==Conduite){
                bool actif=false;
                for(int i=0;i<4;i++){
                    long n=m.Groups[i+2].Success?long.Parse(m.Groups[i+2].Value,Inv):0;
                    degagementsVus|=i==1&&m.Groups[3].Success;
                    conduite[i]+=n;
                    actif|=n!=0;
                }
                if(actif||finConduite==null)finConduite=Stamp(t);
                return;
            }
            vuStyle=true;
            var nature=m.Groups[2].Value;
            string libelle;
            if(nature=="envoi=1"){envoisStyle++;return;}
            if(nature=="confirme=1"){confirmesStyle++;return;}
            if(nature=="recu=1"){recusStyle++;libelle="réception";}
            else if(nature=="preparation=1"){preparationsStyle++;libelle="préparation de l’application";}
            else if(nature=="identique=1"){identiquesStyle++;libelle="tenue déjà identique";}
            else if(nature=="chargement=1"){chargementsStyle++;libelle="chargement des pièces lancé";}
            else if(nature=="diagnostic=absent"){absentsStyle++;libelle="corps non lu";}
            else if(nature=="diagnostic=different"){differentsStyle++;libelle="corps différent, aucune pièce à charger";}
            else if(nature=="diagnostic=instable"){instablesStyle++;libelle="lecture instable";}
            else if(nature=="diagnostic=partiel"){partielsStyle++;libelle="corps différent, sélection partielle";}
            else if(nature=="annule=1"){annulationsStyle++;libelle="annulation";}
            else if(nature.StartsWith("activation=",StringComparison.Ordinal)){
                activation=(nature.StartsWith("activation=1",StringComparison.Ordinal)?"active":"inactive")
                    +" · lecture "+(nature.EndsWith("=1",StringComparison.Ordinal)?"active":"inactive");
                return;
            }else if(nature.StartsWith("pose=",StringComparison.Ordinal)){
                if(nature=="pose=1 incomplet=0"){posesStyle++;libelle="application complète";}
                else{echecsStyle++;libelle="application incomplète ou refusée";}
            }else{
                int index=Array.IndexOf(Retenues,m.Groups[3].Value);
                if(index<0)return;
                attentesStyle++;
                if(nature=="retenue=corps")reportsCorps++;
                dernierMotif=Causes[index];
                libelle="report lié à "+dernierMotif;
            }
            finStyle=Stamp(t)+" · "+libelle;
        }
        void ContexteFinal(StringBuilder b,bool sortieAnormale){
            if(finObservee!=default(DateTime)){
                b.AppendLine("- Fin du processus observée à "+Stamp(finObservee)+" sur ce PC.");
                if(lignes>0&&finObservee>=dernier)b.AppendLine("- Dernier relevé Online "+F((finObservee-dernier).TotalSeconds)+" s avant la fin. Un intervalle vide peut correspondre à un chargement ou à la fermeture.");
            }
            if(fluxIncomplet)b.AppendLine("- Écriture incomplète des journaux moteur. Des signaux peuvent manquer.");
            if(sortieAnormale&&dernierRole==null)b.AppendLine("- Aucun rôle actif observé avant cette sortie. Un arrêt précoce ou un suivi absent reste possible.");
            if(dernierRole!=null)b.AppendLine("- Dernier rôle actif sur ce PC · "+dernierRole+".");
            if(dernierSignal!=default(DateTime))b.AppendLine("- Dernier signal grave horodaté du moteur à "+Stamp(dernierSignal)+" · "+finSignal+".");
            if(exceptionSansHeure!=null){
                b.AppendLine("- "+exceptionSansHeure+" · événement sans heure propre. Les répétitions entre deux horodatages sont regroupées.");
                if(avantException!=default(DateTime)&&apresException>=avantException)
                    b.AppendLine("- Lignes qui encadrent ce signal dans le journal · "+Stamp(avantException)+" à "+Stamp(apresException)+". Ce repère ne mesure pas l’instant exact de la faute.");
            }
            if(rattrapees>0)b.AppendLine("- Faute du pilote graphique rattrapée par le moteur · "+rattrapees+" fois. Un objet a pu manquer à l’image jusqu’à la fin de la partie.");
            if(contactsVides>0)b.AppendLine("- Arrêt évité par le moteur pendant le calcul des chocs · au moins "+contactsVides+" fois. Le jeu a continué.");
            faute.Ecrire(b);
            if(traceVeh.Count>0){
                b.AppendLine("\n## Module véhicules "+versionVeh+" détecté\n");
                foreach(var e in traceVeh)b.AppendLine("- "+e+".");
                b.AppendLine("- Les huit derniers jalons disponibles sont affichés. Les répétitions peuvent être regroupées. Le retour de la commande ne garantit pas la fin de l’animation.");
            }
            if(traceSiege.Count>0){
                b.AppendLine("\n## Accès aux sièges\n");
                foreach(var e in traceSiege)b.AppendLine("- "+e+".");
                b.AppendLine("- Douze derniers signaux au maximum, répétitions limitées. Seule la relecture confirme la présence au siège à cet instant sur ce PC.");
            }
            if(intervallesPhysique>0)
                b.AppendLine("- Physique des véhicules sur "+intervallesPhysique+" intervalle(s) · verticale "+physique[0]+", rotation "+physique[1]+", frein "+physique[2]+", recopie "+physique[3]+". Compteurs cumulés, sans mesure des distances.");
            if(dernierSalon.Count>0){
                b.AppendLine("\n## Fin du suivi Online\n");
                foreach(var s in dernierSalon)b.AppendLine("- "+s+".");
                if(baisses>0||changements>0||pertes>0){
                    b.AppendLine("- Baisses d’effectif en ligne · "+baisses+". Changements directs de rôle · "+changements+". Une baisse ne permet pas de distinguer départ volontaire, panne réseau et plantage distant.");
                    foreach(var s in dernieresSorties)b.AppendLine("- "+s);
                }
            }
            if(dernierRattrapage!=default(DateTime))
                b.AppendLine("- Dernier intervalle avec rattrapage terminé à "+Stamp(dernierRattrapage)+" · "+derniereCorrection+" corrections progressives cumulées sur les véhicules.");
            if(finConduite!=null)
                b.AppendLine("- Protections de conduite · blocages "+conduite[0]+(degagementsVus?", dégagements "+conduite[1]:"")+", attentes "+conduite[2]+", positions anciennes "+conduite[3]+". Dernier signal retenu à "+finConduite+". Compteurs par intervalle.");
            if(rapportsLiaisons>0){
                b.AppendLine("- Liaisons · "+rapportsLiaisons+" relevé(s) toutes les 5 s et aux transitions. Observations de joueurs distants "+liaisons[0]+", dont "+liaisons[5]+" sans ping exploitable. Un joueur peut compter à chaque relevé.");
                b.AppendLine("- Positions avec âge connu "+liaisons[1]+", au-delà du tampon d’interpolation "+liaisons[2]+", dont "+liaisons[3]+(liaisons[3]==1?" figée":" figées")+". Âge maximal du dernier état réseau sur l’horloge commune · "+(liaisons[1]==0?"non mesuré":liaisons[4]+" ms")+".");
            }
            if(rapportsPassants>0){
                b.AppendLine("- Passants · "+rapportsPassants+" intervalle(s) d’environ 10 s. Demandes "+passants[0]+", lots "+passants[1]+", observations émises "+passants[2]+", reçues "+passants[3]+", rejets "+passants[6]+", lectures indisponibles "+passants[8]+".");
                b.AppendLine("- Correspondances possibles "+passants[4]+", cas ambigus "+passants[5]+". Écart maximal des correspondances · "+(passants[4]==0?"non mesuré":passants[7]+" cm")+". Les comparaisons portent sur le modèle et la proximité. Elles ne prouvent ni l’identité ni la synchronisation des passants.");
            }
            if(finVisibilite!=null){
                b.AppendLine("- Visibilité des répliques · masquages "+visibilite[0]+", transparences "+visibilite[1]+", écarts de position "+visibilite[3]+", blocages "+visibilite[5]+". Ces signaux peuvent concerner plusieurs fois la même réplique.");
                b.AppendLine("- Rétablissements demandés "+visibilite[2]+", recréations demandées après écart prolongé "+visibilite[4]+". Une demande ne confirme pas son effet.");
                b.AppendLine("- Contrôles de visibilité réussis "+visibilite[6]+". Le contrôle vérifie que la réplique est proche de la position attendue, marquée visible et non transparente. Il ne garantit pas sa présence à l’écran.");
                b.AppendLine("- Dernier signal de visibilité · "+finVisibilite+".");
            }
            if(vuStyle){
                b.AppendLine("- Apparences · "+(activation==null?"activation non renseignée":activation)+". Envois "+envoisStyle+", réceptions "+recusStyle+", préparations "+preparationsStyle+", applications complètes "+posesStyle+", incomplètes ou refusées "+echecsStyle+", annulations "+annulationsStyle+".");
                if(confirmesStyle>0||envoisStyle>0)
                    b.AppendLine("- Ma tenue · "+confirmesStyle+" confirmation(s) de correspondance reçue(s) des autres PC. Même joueur possible plusieurs fois. Sans retour, le rendu distant est inconnu.");
                if(identiquesStyle>0||chargementsStyle>0||absentsStyle>0||differentsStyle>0||instablesStyle>0||partielsStyle>0){
                    b.AppendLine("- Tenues déjà identiques · "+identiquesStyle+". Chargements lancés · "+chargementsStyle+". Un chargement peut rester sans confirmation.");
                    b.AppendLine("- Vérifications des répliques · corps non lu "+absentsStyle+", corps différent sans pièce à charger "+differentsStyle+", lecture instable "+instablesStyle+", sélection partielle "+partielsStyle+". Ces compteurs portent sur les vérifications, une même réplique peut être vérifiée plusieurs fois.");
                }
                if(reportsCorps>0)b.AppendLine("- Reports liés au corps · "+reportsCorps+". Un diagnostic et un report peuvent concerner la même tentative.");
                if(attentesStyle>0)b.AppendLine("- Reports d’apparence signalés · "+attentesStyle+". Dernier motif · "+dernierMotif+". Les répétitions sont temporisées.");
                if(finStyle!=null)b.AppendLine("- Dernier signal d’apparence distante · "+finStyle+". Les réceptions peuvent inclure des rafraîchissements périodiques.");
            }
            if(sortieAnormale)b.AppendLine("- Un code de sortie non nul ne prouve pas à lui seul un plantage. Les dernières opérations indiquent le contexte, sans identifier la cause.");
            ajouts.Ecrire(b,dernier);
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
            if(!DansLaPartie(t))return;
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
                if(mesuresTirs<=12)Ajouter(t,"Tir local relevé.");
            }
        }
        DateTime dernierTir,dernierePerte;
        void Signal(string l){
            var m=Module.Match(l);
            TimeSpan heure;
            if(!m.Success||!TimeSpan.TryParseExact(m.Groups[1].Value,@"hh\:mm\:ss\.fff",Inv,out heure))return;
            DateTime t=(lignes==0?depart:dernier).Date.Add(heure);
            if(t<(lignes==0?depart:dernier).AddHours(-12))t=t.AddDays(1);
            if(!DansLaPartie(t))return;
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
        IEnumerable<string> LireFin(string fichier,int mio,string nature){
            using(var flux=new FileStream(fichier,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete)){
                bool tronque=flux.Length>mio*1024L*1024;
                if(tronque){
                    limites.Add("Journal "+nature+" supérieur à "+mio+" Mio. Lecture des 16 derniers Mio uniquement. Les totaux sont partiels.");
                    flux.Seek(-16L*1024*1024,SeekOrigin.End);
                }
                using(var sr=new StreamReader(flux,Encoding.UTF8,true,65536)){
                    if(tronque)sr.ReadLine();
                    string ligne;
                    while((ligne=sr.ReadLine())!=null)yield return ligne;
                }
            }
        }
        void Reseau(string f) {
            if(!Lisible(f)||File.GetLastWriteTimeUtc(f)<depart.ToUniversalTime())return;
            foreach(string l in LireFin(f,64,"réseau")){
                if(l.Length>1024)continue;
                if(Bilan1170.Reconnait(l)){DateTime quand;if(Dater(l,out quand)&&!mesures1170.Lire(l))anomalies++;continue;}
                if(MenuOnline1159.Reconnait(l)){DateTime quand;if(Dater(l,out quand)&&!ajouts.Lire(l,quand))anomalies++;continue;}
                if(Mesures1160.Reconnait(l)){DateTime quand;if(Dater(l,out quand)&&!mesures.Lire(l))anomalies++;continue;}
                if(l.Contains("hnh_veh1157 ")||l.Contains("hnh_veh1156b ")){Contexte(l,Etape);continue;}
                if(l.Contains("hnh_siege1157 ")){Contexte(l,Siege);continue;}
                if(l.Contains("hnh_physique1157 ")){Contexte(l,Physique);continue;}
                if(l.Contains("hnh_conduite ")){Contexte(l,Conduite);continue;}
                if(l.Contains("hnh_passants ")){Contexte(l,Passants);continue;}
                if(l.Contains("hnh_liaisons ")){Contexte(l,Liaisons);continue;}
                if(l.Contains("hnh_visible ")){Contexte(l,Visibilite);continue;}
                if(l.Contains("hnh_style ")){Contexte(l,Style);continue;}
                if(l.Contains("hnh_route ")){SuiviRoute(l);continue;}
                if(l.Contains("invoker: native ")||l.Contains("hnh_combat ")){TraiterAlerte(l);continue;}
                if(!l.Contains("hnh_suivi t=")){if(l.Contains(" : "))Signal(l);continue;}
                Match m=Suivi.Match(l);TimeSpan h;
                if(!m.Success||!TimeSpan.TryParseExact(m.Groups[1].Value,@"hh\:mm\:ss\.fff",Inv,out h)){anomalies++;continue;}
                if(lignes>=80000){limites.Add("Suivi limité aux 80 000 premiers relevés.");break;}
                DateTime t=(lignes==0?depart:dernier).Date.Add(h);
                if(t<(lignes==0?depart:dernier).AddHours(-12))t=t.AddDays(1);
                if(!DansLaPartie(t)){anomalies++;continue;}
                var v=new long[14];
                for(int i=0;i<14;i++)v[i]=long.Parse(m.Groups[i+2].Value,Inv);
                if(v[10]>60000){anomalies++;continue;}
                numerique.Append(m.Groups[1].Value).Append(',').AppendLine(string.Join(",",v.Select(x=>x.ToString(Inv))));
                bool debut=precedent==null||v[0]<precedent[0]||precedent[3]==0;
                long[] a=debut?new long[14]:precedent;
                bool actif=v[3]==2||v[3]==4;
                if(actif)joueursMax=Math.Max(joueursMax,(int)v[2]);
                if(!debut&&(t-dernier).TotalSeconds>12){trous++;Ajouter(t,"Interruption du suivi de "+(int)(t-dernier).TotalSeconds+" s. Chargement ou suspension possible.");}
                if(debut||v[3]!=a[3]||v[1]!=a[1]||v[2]!=a[2]||v[5]!=a[5])
                    Ajouter(t,"Salon "+Etats[v[3]]+" · "+v[2]+" présent(s) · créateur "+Creations[v[5]]+".");
                if(v[3]==5&&a[3]!=5)pertes++;
                ObserverSalon(t,v,a,debut);
                if(debut)dernierePerte=default(DateTime);
                if(v[2]<a[2]&&dernierePerte!=default(DateTime)){
                    if((t-dernierePerte).TotalSeconds>0)Ajouter(t,"Départ "+F((t-dernierePerte).TotalSeconds)+" s après le premier relevé sans position fraîche. Cause inconnue.");
                    dernierePerte=default(DateTime);
                }
                if(v[7]>=v[2]-1)dernierePerte=default(DateTime);
                if(v[4]==1&&v[1]!=1){anomalies++;Ajouter(t,"À vérifier immédiatement, l’état du menu ne correspond pas au rôle de ce PC.");}
                if(actif&&v[2]>1){
                    bool alerte=v[7]<v[2]-1,manque=v[6]<v[2]-1;
                    if(alerte)instables++;
                    if(!alerte&&v[2]==a[2]&&a[2]>1&&a[7]<a[2]-1)Ajouter(t,"Réception des positions rétablie.");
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
        internal static DateTime HeureDuJournal(string ligne){
            if(ligne==null)return default(DateTime);
            int fin=ligne.IndexOf("Z ",StringComparison.Ordinal);
            DateTime heure;
            return fin>=19&&fin<=30&&DateTime.TryParse(ligne.Substring(0,fin+1),Inv,DateTimeStyles.RoundtripKind,out heure)
                ?heure.ToLocalTime():default(DateTime);
        }
        void Moteur(string f){
            if(!Lisible(f))return;
            string derniereLigne=null;
            bool encadrer=false;
            foreach(string l in LireFin(f,256,"moteur")){
                if(l.Length>16384)continue;
                // Les exceptions du moteur ne portent pas toujours d'heure, et
                // plusieurs fils écrivent parfois le même signal en même temps.
                bool datee=l.Length>=21&&l[4]=='-'&&l[10]=='T'&&l.IndexOf("Z ",0,Math.Min(32,l.Length),StringComparison.Ordinal)>=19;
                faute.Lire(l,datee,derniereLigne);
                if(datee){
                    derniereLigne=l;
                    if(encadrer){apresException=HeureDuJournal(l);encadrer=false;}
                }
                if(Bilan1170.Reconnait(l)){mesures1170.Lire(l);continue;}     // ce que le moteur compte lui-même (« hnh_image1170 »)
                if(l.Contains("(LARP_HNH_LIEN_GARDE), il n'est plus"))rattrapees++;
                if(l.Contains("(LARP_HNH_CONTACT_GARDE), le jeu continue")){
                    var compte=Fois.Match(l);
                    contactsVides=Math.Max(contactsVides+1,compte.Success?int.Parse(compte.Groups[1].Value,CultureInfo.InvariantCulture):0);
                }
                if(l.Contains("force on-foot mode toggled (F5)"))ToucheF5(l);
                images.Lire(l);
                if(l.Contains("startup cache reuse")){
                    var m=Caches.Match(l);if(m.Success)cache=m.Groups[1].Value+" shaders réutilisés, "+m.Groups[2].Value+" manquants";
                }
                if(l.Contains("frame generation")||l.StartsWith("settings ",StringComparison.Ordinal)
                    ||l.Contains("Streamline: stepped DLSS-G"))generation.Lire(l);
                bool ralenti=l.Contains("hitch: frame interval exceeded threshold");
                bool gpu=FauteOnline1159.CartePerdue.IsMatch(l);
                bool mem=l.Contains("E_OUTOFMEMORY")||l.Contains("out of memory");
                bool nonGeree=l.IndexOf("unhandled exception",StringComparison.OrdinalIgnoreCase)>=0;
                bool panic=l.Contains("panicked at")||l.Contains("EXCEPTION_ACCESS_VIOLATION")||nonGeree;
                if(nonGeree&&!datee){
                    if(!encadrer){
                        erreurs++;
                        avantException=HeureDuJournal(derniereLigne);
                        apresException=default(DateTime);
                        exceptionSansHeure=l.IndexOf("unhandled exception 0xc0000005",StringComparison.OrdinalIgnoreCase)>=0
                            ?"Exception non gérée · violation d’accès mémoire":"Exception non gérée";
                        encadrer=true;
                    }
                    continue;
                }
                if(!ralenti&&!gpu&&!mem&&!panic)continue;
                DateTime t=HeureDuJournal(l);
                if(t==default(DateTime))t=HeureDuJournal(derniereLigne);
                if(t==default(DateTime))t=depart;
                // Le moteur redit la perte de la carte dans son rapport, sans heure : une seule fois ici.
                if(gpu&&!datee&&t==dernierSignal)continue;
                if(gpu||mem||panic){
                    erreurs++;
                    string libelle=gpu?"Erreur de périphérique graphique":mem?"Signal de mémoire insuffisante":"Arrêt interne signalé par le moteur";
                    if(t>=dernierSignal){dernierSignal=t;finSignal=libelle;}
                    if(erreurs<=12)Ajouter(t,libelle+".");
                }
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
                    else if(dt>=100){
                        if(derniersGels.Count==16)derniersGels.Dequeue();
                        derniersGels.Enqueue(new KeyValuePair<DateTime,string>(t,"Intervalle moteur "+info+"."));
                    }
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
            faits.AddRange(derniersGels);
            var b=new StringBuilder("# HNH Online "+Appli.VersionTexte+" · bilan de partie\n\nÉdition du bilan 1.17.0\n\n");
            string fin=codeObserve.HasValue?(codeObserve.Value==0?"code 0":"code non nul 0x"+unchecked((uint)codeObserve.Value).ToString("X8")):Fin(partie);
            bool anomalie=fin.StartsWith("code non nul",StringComparison.Ordinal);
            b.AppendLine("Series "+(serie=="S"?"S":"X")+" · "+depart.ToString("dd/MM/yyyy HH:mm:ss",Inv)+" · heure locale · "+fin+".");
            // La cadence se mesure ici : sa phrase est au début, ses tableaux à la fin.
            double fps=0,lents=0;
            string cadence="Cadence non exploitable.";
            try{cadence=CadenceOnline1152.Mesurer(partie,out fps,out lents);}catch(Exception){fps=lents=0;}
            b.AppendLine("\n## En bref\n");
            mesures1170.Phrases(b,joueursMax,fps,lents);
            if(appuisF5>0)b.AppendLine(PhraseF5());
            try{Prudence1160.Phrases(b,partie);}catch(Exception){limites.Add("Lecture des réglages de la partie interrompue.");}
            b.AppendLine("\n## Moteur\n");
            ContexteFinal(b,anomalie);
            if(categorieWindows!=null&&new[]{"processus du moteur","menu Online","module réseau HNH","pilote graphique",
                "interface graphique","bibliothèque système","module non classé"}.Contains(categorieWindows))b.AppendLine("- Windows · module au moment de la faute · "+categorieWindows+". Ce point de chute ne prouve pas la cause.");
            b.AppendLine("- Cache au démarrage · "+cache+".");
            images.Ecrire(b,Images1161.Carte(),Images1161.Derniere());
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
                if(doublons>0)b.AppendLine("- Un doublon indique une réutilisation ou une apparition empêchée. Une même voiture peut être comptée plusieurs fois.");
                b.AppendLine("- Véhicules · "+conflits+" conflits, "+doublons+" doublons, "+corrections+" corrections comptées. Le dernier intervalle peut manquer sur arrêt brutal.");
                b.AppendLine("- Dans suivi-online.csv, etat vaut 0 fermé, 1 ouverture, 2 hôte, 3 connexion, 4 invité ou 5 lien perdu. createur vaut 0 absent, 1 disponible, 2 édition ou 3 aperçu. Un ping nul est inconnu.");
                try{Ecrire(partie,"suivi-online.csv",numerique.ToString());}catch(Exception){limites.Add("Impossible de conserver le CSV du suivi.");}
            }
            if(rapportsRoute>0){
                b.AppendLine("- Conduite · "+protections+" rapprochements protégés, "+rendus+" véhicules rendus au moteur avec précaution, "+refusEtat+" états invalides écartés.");
                b.AppendLine("- Suivi · "+poses+" poses proposées au réseau par le conducteur"+(ajustementsVus?" et "+ajustements+" corrections progressives de plus de 3 m, comptées par image et par voiture. Les recalages directs figurent dans les corrections de véhicules":"")+". Les dix dernières secondes peuvent manquer.");
            }
            if(contactsVus>0)b.AppendLine("- Dernière protection de proximité demandée à "+Stamp(dernierContact)+". Une proximité ne prouve ni un choc ni la cause d’une coupure.");
            EtatCombat(b,fin=="code non nul 0xC0000005");
            if(incidents>0)b.AppendLine("- Alertes des modules · "+incidents+". Les 48 premières sont horodatées.");
            if(anomalies>0)b.AppendLine("- Incohérences à vérifier dans les relevés · "+anomalies+".");
            try{Leger1170.Bilan(b,partie,depart,anomalie);}catch(Exception){limites.Add("Lecture du témoin du moteur interrompue.");}
            try{Prudence1160.Bilan(b,partie,anomalie);}catch(Exception){limites.Add("Lecture du témoin du menu interrompue.");}
            mesures.Ecrire(b);
            b.AppendLine("\n## Événements à rapprocher de la partie\n");
            foreach(var ev in faits.OrderBy(x=>x.Key))b.AppendLine("- "+Stamp(ev.Key)+" · "+ev.Value);
            if(faits.Count==0)b.AppendLine("Aucun événement reconnu.");
            if(ignores>0)limites.Add(ignores+" événements au-delà de la limite de la chronologie.");
            b.AppendLine("\nLes heures sont celles de ce PC. Chronologie limitée aux 32 premiers et aux 16 derniers intervalles ≥ 100 ms, 12 signaux graves et 240 événements. Les coïncidences ne prouvent pas la cause. Les observations du PC distant ne sont pas collectées.\n");
            foreach(var s in limites)b.AppendLine("- "+s);
            b.AppendLine(cadence);
            mesures1170.Ecrire(b);
            string rapport=b.ToString();
            // Deux sorties indépendantes. Une partie normale ne remplace jamais
            // le dernier bilan dont le code de sortie était non nul sur ce profil.
            if(anomalie)try{Ecrire(foyer,"dernier-incident-online.md",rapport);}catch(IOException){}catch(UnauthorizedAccessException){}
            try{Ecrire(partie,"BILAN-ONLINE.md",rapport);}
            finally{Ecrire(foyer,"dernier-bilan-online.md",rapport);}
        }
        string categorieWindows;
        internal static void Terminer(string partie,string foyer,string serie,string journal,DateTime utc){
            TerminerSession(partie,foyer,serie,journal,utc,null);
        }
        internal static void TerminerSession(string partie,string foyer,string serie,string journal,DateTime utc,string categorie){
            TerminerAvecSortie(partie,foyer,serie,journal,utc,categorie,null,default(DateTime),false);
        }
        internal static void TerminerAvecSortie(string partie,string foyer,string serie,string journal,DateTime utc,string categorie,int? code,DateTime finUtc,bool incomplet){
            try{
                new RapportOnline1152{categorieWindows=categorie,codeObserve=code,fluxIncomplet=incomplet,
                    finObservee=finUtc==default(DateTime)?finUtc:finUtc.ToLocalTime()}.Construire(partie,foyer,serie,journal,utc);
            }
            catch(Exception){try{Ecrire(partie,"bilan-incomplet.txt","Le compte rendu est incomplet. Vérifier les journaux locaux et l’espace disponible.");}catch(Exception){}}
        }
        internal static string Dernier {
            get {
                var f=Path.Combine(OnlineXS.Foyer,"dernier-bilan-online.md");
                return Lisible(f)&&new FileInfo(f).Length<16*1024*1024?f:null;
            }
        }
        internal static string DernierIncident {
            get {
                var f=Path.Combine(OnlineXS.Foyer,"dernier-incident-online.md");
                return Lisible(f)&&new FileInfo(f).Length<16*1024*1024?f:null;
            }
        }
        internal static void Ouvrir(){OuvrirBilan(false);}
        internal static void OuvrirIncident(){OuvrirBilan(true);}
        static void OuvrirBilan(bool incident){
            try{
                var f=incident?DernierIncident:Dernier;
                if(f==null)return;
                Process.Start(new ProcessStartInfo(Path.Combine(Environment.SystemDirectory,"notepad.exe"),"\""+f+"\""){UseShellExecute=false});
            }catch(Exception){System.Windows.MessageBox.Show("Le bilan reste disponible dans le dossier local des parties Online.");}
        }
    }
}
