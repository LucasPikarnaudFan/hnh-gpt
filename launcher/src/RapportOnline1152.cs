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
            if(!DansLaPartie(t))return;
            if(!m.Groups[2].Success){
                dernierContact=t;
                if(++contactsVus<=24)Ajouter(t,"Proximité de deux véhicules de joueurs. Demande de protection du contact.");
                return;
            }
            rapportsRoute++;
            protections+=long.Parse(m.Groups[2].Value,Inv);
            long n=long.Parse(m.Groups[3].Value,Inv);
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
        static readonly Regex Etape=new Regex(@"^\[([0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3})\] .{0,80}?hnh_veh1156b etape=(depart|reprise|encombre|demande|creee|siege|retour)\s*$");
        static readonly string[] ActionsVeh={"depart","reprise","encombre","demande","creee","siege","retour"};
        static readonly string[] LibellesVeh={"démarrage","véhicule local réutilisé","apparition reportée, place occupée","demande de création","réplique disponible","placement demandé","retour de la commande de placement"};
        readonly System.Collections.Generic.Queue<string> traceVeh=new System.Collections.Generic.Queue<string>();
        static readonly Regex Conduite=new Regex(@"^\[([0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3})\] .{0,80}?hnh_conduite blocages=([0-9]{1,9}) degagements=([0-9]{1,9}) attentes=([0-9]{1,9}) poses_agees=([0-9]{1,9})\s*$");
        static readonly Regex Style=new Regex(@"^\[([0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3})\] .{0,80}?hnh_style (envoi=1|activation=[01] lecture=[01]|recu=1|preparation=1|annule=1|pose=[01] incomplet=[01]|retenue=(local|stabilisation|vehicule|mission|etat|modele|corps|catalogue))\s*$");
        static readonly string[] Retenues={"local","stabilisation","vehicule","mission","etat","modele","corps","catalogue"};
        static readonly string[] Causes={"joueur local","stabilisation","véhicule","mission","état","modèle","corps","catalogue"};
        readonly long[] conduite=new long[4];
        int envoisStyle,recusStyle,attentesStyle,posesStyle,echecsStyle,annulationsStyle,preparationsStyle;
        bool vuStyle;
        string activation,finStyle,finConduite,dernierMotif;
        void Contexte(string l,bool vehicule,bool etape=false){
            Match m=(etape?Etape:vehicule?Conduite:Style).Match(l);
            TimeSpan h;
            if(!m.Success||!TimeSpan.TryParseExact(m.Groups[1].Value,@"hh\:mm\:ss\.fff",Inv,out h))return;
            DateTime reference=lignes==0?depart:dernier;
            DateTime t=reference.Date.Add(h);
            if(t<reference.AddHours(-12))t=t.AddDays(1);
            if(!DansLaPartie(t))return;
            if(etape){
                int a=Array.IndexOf(ActionsVeh,m.Groups[2].Value);
                if(a<0)return;
                if(traceVeh.Count>=8)traceVeh.Dequeue();
                traceVeh.Enqueue(Stamp(t)+" · "+LibellesVeh[a]);
                return;
            }
            if(vehicule){
                bool actif=false;
                for(int i=0;i<4;i++){
                    long n=long.Parse(m.Groups[i+2].Value,Inv);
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
            if(nature=="recu=1"){recusStyle++;libelle="réception";}
            else if(nature=="preparation=1"){preparationsStyle++;libelle="préparation de l’application";}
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
            if(dernierSignal!=default(DateTime))b.AppendLine("- Dernier signal grave du moteur à "+Stamp(dernierSignal)+" · "+finSignal+".");
            if(traceVeh.Count>0){
                b.AppendLine("\n## Module véhicules 1.15.6 B détecté\n");
                foreach(var e in traceVeh)b.AppendLine("- "+e+".");
                b.AppendLine("- Les huit derniers jalons disponibles sont affichés. Les répétitions peuvent être regroupées. Le retour de la commande ne garantit pas la fin de l’animation.");
            }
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
                b.AppendLine("- Protections de conduite · blocages "+conduite[0]+", dégagements "+conduite[1]+", attentes "+conduite[2]+", positions anciennes "+conduite[3]+". Dernier signal retenu à "+finConduite+". Compteurs par intervalle.");
            if(vuStyle){
                b.AppendLine("- Apparences · "+(activation==null?"activation non renseignée":activation)+". Envois "+envoisStyle+", réceptions "+recusStyle+", préparations "+preparationsStyle+", applications complètes "+posesStyle+", incomplètes ou refusées "+echecsStyle+", annulations "+annulationsStyle+".");
                if(attentesStyle>0)b.AppendLine("- Reports d’apparence signalés · "+attentesStyle+". Dernier motif · "+dernierMotif+". Les répétitions sont temporisées.");
                if(finStyle!=null)b.AppendLine("- Dernier signal d’apparence distante · "+finStyle+". Les réceptions peuvent inclure des rafraîchissements périodiques.");
            }
            if(sortieAnormale)b.AppendLine("- Un code de sortie non nul ne prouve pas à lui seul un plantage. Les dernières opérations indiquent le contexte, sans identifier la cause.");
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
                if(l.Contains("hnh_veh1156b ")){Contexte(l,true,true);continue;}
                if(l.Contains("hnh_conduite ")){Contexte(l,true);continue;}
                if(l.Contains("hnh_style ")){Contexte(l,false);continue;}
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
                if(!debut&&(t-dernier).TotalSeconds>12){trous++;Ajouter(t,"Interruption du suivi de "+(int)(t-dernier).TotalSeconds+" s. Chargement ou suspension possible.");}
                if(debut||v[3]!=a[3]||v[1]!=a[1]||v[2]!=a[2]||v[4]!=a[4]||v[5]!=a[5])
                    Ajouter(t,"Salon "+Etats[v[3]]+" · "+v[2]+" présent(s) · mods "+(v[4]==1?"autorisés":"bloqués")+" · créateur "+Creations[v[5]]+".");
                if(v[3]==5&&a[3]!=5)pertes++;
                ObserverSalon(t,v,a,debut);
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
        void Moteur(string f){
            if(!Lisible(f))return;
            foreach(string l in LireFin(f,256,"moteur")){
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
            var b=new StringBuilder("# HNH Online "+Appli.VersionTexte+" · bilan de partie\n");
            string fin=codeObserve.HasValue?(codeObserve.Value==0?"code 0":"code non nul 0x"+unchecked((uint)codeObserve.Value).ToString("X8")):Fin(partie);
            bool anomalie=fin.StartsWith("code non nul",StringComparison.Ordinal);
            b.AppendLine("Series "+(serie=="S"?"S":"X")+" · "+depart.ToString("dd/MM/yyyy HH:mm:ss",Inv)+" · heure locale · "+fin+".");
            b.AppendLine("\n## Moteur\n");
            ContexteFinal(b,anomalie);
            if(categorieWindows!=null&&new[]{"processus du moteur","menu Online","module réseau HNH","pilote graphique",
                "interface graphique","bibliothèque système","module non classé"}.Contains(categorieWindows))b.AppendLine("- Windows · module au moment de la faute · "+categorieWindows+". Ce point de chute ne prouve pas la cause.");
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
                if(doublons>0)b.AppendLine("- Un doublon indique une réutilisation ou une apparition empêchée. Une même voiture peut être comptée plusieurs fois.");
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
