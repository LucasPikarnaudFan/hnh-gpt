// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Text;

namespace Hnh {
    // Lecture après la partie. Les libellés, chemins et autres données des journaux
    // n'entrent jamais dans le rapport. Le temps de simulation est indépendant du FG.
    internal static class CadenceOnline1152 {
        const long OctetsMax=128L*1024*1024, MinuteUs=60000000, JourUs=1440*MinuteUs;
        const int LignesMax=1000000, TailleLigne=1024, Minimum=30;
        const string Titre="## Cadence locale\n\n";
        static readonly CultureInfo Fr=new CultureInfo("fr-FR",false);
        static readonly DateTime Epoch=new DateTime(1970,1,1,0,0,0,DateTimeKind.Utc);
        static string Nombre(double valeur,int decimales=2) { return valeur.ToString("F"+decimales,Fr); }
        static string Ms(long us) { return us<0 ? "NA" : Nombre(us/1000.0,3); }
        static string Moyenne(double total,int n) { return n==0 ? "NA" : Nombre(total/n/1000.0,3); }
        static string Fps(double total,int n) { return n<Minimum || total<=0 ? "NA" : Nombre(1000000.0*n/total); }
        static string Duree(long us) {
            var t=TimeSpan.FromTicks(us*10);
            return String.Format(Fr,"{0:00}:{1:00}:{2:00},{3:000}",(long)t.TotalHours,t.Minutes,t.Seconds,t.Milliseconds);
        }
        static string Heure(long us) { return Epoch.AddTicks(us*10).ToLocalTime().ToString("HH:mm:ss,fff",Fr); }

        // Pas de ReadLine non borné, même si une trace altérée tient sur une seule ligne.
        // Un fichier modifié pendant la lecture n'est pas analysé partiellement.
        static IEnumerable<string> Lignes(StreamReader lecteur) {
            var bloc=new char[8192];
            var ligne=new StringBuilder(160);
            int n;
            while((n=lecteur.Read(bloc,0,bloc.Length))>0) {
                for(int i=0;i<n;++i) {
                    char c=bloc[i];
                    if(c=='\n') {
                        yield return ligne.ToString().TrimEnd('\r');
                        ligne.Clear();
                    } else {
                        if(ligne.Length>=TailleLigne)throw new InvalidDataException();
                        ligne.Append(c);
                    }
                }
            }
            if(ligne.Length>0)yield return ligne.ToString().TrimEnd('\r');
        }
        static long Entier(string[] champs,int k) {
            long v;
            return k>=0 && Int64.TryParse(champs[k],NumberStyles.None,CultureInfo.InvariantCulture,out v) ? v : -1;
        }
        static int Colonne(string[] h,string nom) {
            int k=Array.IndexOf(h,nom);
            if(k>=0 && Array.LastIndexOf(h,nom)!=k)throw new InvalidDataException();
            return k;
        }

        sealed class Serie {
            internal readonly List<long> Valeurs=new List<long>();
            internal double Total;
            internal int N { get {return Valeurs.Count;} }
            internal void Ajouter(long us) { if(us>=0){Valeurs.Add(us);Total+=us;} }
            string Quantile(int p) { return N==0?"NA":Ms(Valeurs[(p*N+99)/100-1]); }
            internal void Ligne(StringBuilder s,string nom) {
                Valeurs.Sort();
                s.Append("| ").Append(nom).Append(" | ").Append(N).Append(" | ").Append(Moyenne(Total,N))
                 .Append(" | ").Append(Quantile(50)).Append(" | ").Append(Quantile(95)).Append(" | ")
                 .Append(Quantile(99)).Append(" | ").Append(N==0?"NA":Ms(Valeurs[N-1])).AppendLine(" |");
            }
            // Appeler après Ligne, qui a trié la série sans arrondir les mesures.
            internal string Bas(int diviseur) {
                if(N<diviseur)return "NA";
                int n=(N+diviseur-1)/diviseur;
                double total=0;
                for(int k=N-n;k<N;++k)total+=Valeurs[k];
                return Nombre(1000000.0*n/total);
            }
        }
        struct Image {
            internal long Numero,Debut,Pc,Gpu,Occupe,Present;
        }
        struct Incident {
            internal Image Depart;
            internal long DureeUs;
        }
        sealed class Minute {
            internal int N,Lentes,Ruptures,Npc,Ngpu,Npresent;
            internal double Total,Pc,Gpu,Present;
            internal void Ajouter(Image i) {
                if(i.Pc>=0){Pc+=i.Pc;Npc++;}
                if(i.Gpu>=0){Gpu+=i.Gpu;Ngpu++;}
                if(i.Present>=0){Present+=i.Present;Npresent++;}
            }
        }

        sealed class Analyse {
            readonly Serie deltas=new Serie(),pc=new Serie(),gpu=new Serie(),occupe=new Serie(),present=new Serie();
            readonly SortedDictionary<int,Minute> minutes=new SortedDictionary<int,Minute>();
            readonly List<Incident> pires=new List<Incident>(6),lacunes=new List<Incident>(4);
            Image avant;
            long debut=-1,dernier,manquants;
            int mesures,ruptures,rejetees,lentes,retours,plusDe50;
            bool discontinu,locale=true;
            Minute Bloc(long us) {
                if(us<debut || us-debut>JourUs)throw new InvalidDataException();
                int numero=(int)((us-debut)/MinuteUs);
                Minute m;
                if(!minutes.TryGetValue(numero,out m))minutes.Add(numero,m=new Minute());
                return m;
            }
            internal void Refuser() { rejetees++;discontinu=true; }
            void Classer(List<Incident> liste,int maximum,long duree) {
                if(duree<=0 || (liste.Count==maximum && duree<=liste[maximum-1].DureeUs))return;
                int rang=0;
                while(rang<liste.Count && liste[rang].DureeUs>=duree)rang++;
                liste.Insert(rang,new Incident{Depart=avant,DureeUs=duree});
                if(liste.Count>maximum)liste.RemoveAt(maximum);
            }
            internal void Ajouter(Image i,long wall) {
                if(debut<0)debut=i.Debut;
                // Un timestamp relatif ou une horloge non concordante n'est jamais
                // présenté comme une heure F4. wall_ms est l'écriture par lots.
                if(i.Debut<946684800000000L || i.Debut>4102444800000000L ||
                   wall<0 || Math.Abs(wall-i.Debut/1000)>120000)locale=false;
                Bloc(i.Debut).Ajouter(i);
                pc.Ajouter(i.Pc);gpu.Ajouter(i.Gpu);occupe.Ajouter(i.Occupe);present.Ajouter(i.Present);
                if(mesures>0) {
                    long d=i.Debut-avant.Debut;
                    var m=Bloc(avant.Debut);
                    if(discontinu || i.Numero!=avant.Numero+1 || d<=0) {
                        ruptures++;m.Ruptures++;
                        Classer(lacunes,3,d);
                        if(d<=0 || i.Numero<=avant.Numero)retours++;
                        if(i.Numero>avant.Numero+1)manquants+=i.Numero-avant.Numero-1;
                    } else {
                        deltas.Ajouter(d);
                        m.N++;m.Total+=d;
                        if(d>=50000)plusDe50++;
                        if(d>=100000){lentes++;m.Lentes++;}
                        Classer(pires,5,d);
                    }
                }
                mesures++;discontinu=false;avant=i;dernier=Math.Max(dernier,i.Debut);
            }
            void TableauIncidents(StringBuilder s,List<Incident> incidents,string libelle) {
                s.Append("| Début depuis le premier relevé | ").Append(locale?"Heure locale | ":"")
                 .Append(libelle).AppendLine(" (ms) | PC (ms) | GPU (ms) | Présentation (ms) |")
                 .Append("|---|").Append(locale?"---|":"").AppendLine("---:|---:|---:|---:|");
                foreach(var incident in incidents) {
                    var i=incident.Depart;
                    s.Append("| T+").Append(Duree(i.Debut-debut)).Append(" | ");
                    if(locale)s.Append(Heure(i.Debut)).Append(" | ");
                    s.Append(Ms(incident.DureeUs)).Append(" | ").Append(Ms(i.Pc)).Append(" | ")
                     .Append(Ms(i.Gpu)).Append(" | ").Append(Ms(i.Present)).AppendLine(" |");
                }
            }
            internal double Fps {get{return deltas.N<Minimum||deltas.Total<=0?0:1000000.0*deltas.N/deltas.Total;}}
            // Le centième le plus lent. Se demande après Rapport, qui a trié la série.
            internal double Lents {get{
                int n=(deltas.N+99)/100;
                double total=0;
                for(int k=deltas.N-n;k<deltas.N;++k)total+=deltas.Valeurs[k];
                return deltas.N<100||total<=0?0:1000000.0*n/total;
            }}
            internal string Rapport() {
                var s=new StringBuilder(Titre);
                s.Append(mesures).Append(" relevés valides, ").Append(deltas.N).Append(" intervalles consécutifs, ")
                 .Append(ruptures).Append(" ruptures de mesure, ").Append(manquants).Append(manquants==1?" numéro d’image manquant et ":" numéros d’image manquants et ")
                 .Append(rejetees).AppendLine(rejetees==1?" ligne écartée.":" lignes écartées.");
                if(retours>0)s.Append(retours).AppendLine(" retours ou doublons de compteur ou d’horloge. Les plages peuvent se recouvrir.");
                if(deltas.N<Minimum)return s.AppendLine("Données insuffisantes pour une cadence fiable. Il faut au moins 30 intervalles mesurables.").ToString();
                var table=new StringBuilder();
                table.AppendLine("| Durées en ms | n | Moyenne | Médiane (p50) | p95 | p99 | Maximum |")
                     .AppendLine("|---|---:|---:|---:|---:|---:|---:|");
                deltas.Ligne(table,"Entre simulations");
                pc.Ligne(table,"PC");
                gpu.Ligne(table,"GPU");
                occupe.Ligne(table,"GPU occupé");
                present.Ligne(table,"Présentation");
                s.AppendLine().Append("**").Append(Fps(deltas.Total,deltas.N)).Append(" FPS de simulation** · 1 % bas ")
                 .Append(deltas.Bas(100)).Append(" FPS · 0,1 % bas ").Append(deltas.Bas(1000)).AppendLine(" FPS.")
                 .Append("Durée cumulée des intervalles retenus ").Append(Nombre(deltas.Total/1e6,3)).Append(" s. ")
                 .Append(plusDe50).Append(" intervalles ≥ 50 ms, dont ").Append(lentes).AppendLine(" ≥ 100 ms.")
                 .AppendLine().Append(table).AppendLine();
                s.Append("T+00:00:00,000 correspond au premier début de simulation valide");
                if(locale)s.Append(", à ").Append(Heure(debut)).Append(" en heure locale");
                s.Append(". Dernier repère à T+").Append(Duree(dernier-debut)).AppendLine(".");
                if(!locale)s.AppendLine("Heure locale non confirmée. Seuls les temps écoulés sont indiqués.");
                s.AppendLine().AppendLine("### Intervalles les plus longs").AppendLine();
                TableauIncidents(s,pires,"Intervalle");
                if(lacunes.Count>0) {
                    s.AppendLine().AppendLine("### Plus longues lacunes de capture").AppendLine()
                     .AppendLine("Le délai entre ces deux relevés peut couvrir plusieurs images. Il est exclu des FPS et du nombre de gels.").AppendLine();
                    TableauIncidents(s,lacunes,"Délai");
                }
                s.AppendLine().AppendLine("Les durées associées sont celles de l’image de départ. La coïncidence avec un événement F4 ne prouve pas sa responsabilité.")
                 .AppendLine().AppendLine("### Évolution par minute").AppendLine()
                 .AppendLine("| Début T+ | Intervalles | FPS | ≥ 100 ms | Ruptures | PC (ms) | GPU (ms) | Présentation (ms) |")
                 .AppendLine("|---|---:|---:|---:|---:|---:|---:|---:|");
                foreach(var ligne in minutes) {
                    var m=ligne.Value;
                    s.Append("| ").Append(Duree(ligne.Key*MinuteUs).Substring(0,5)).Append(" | ").Append(m.N)
                     .Append(" | ").Append(Fps(m.Total,m.N)).Append(" | ").Append(m.Lentes).Append(" | ").Append(m.Ruptures)
                     .Append(" | ").Append(Moyenne(m.Pc,m.Npc)).Append(" | ").Append(Moyenne(m.Gpu,m.Ngpu))
                     .Append(" | ").Append(Moyenne(m.Present,m.Npresent)).AppendLine(" |");
                }
                s.AppendLine().AppendLine("### Méthode").AppendLine()
                 .AppendLine("- Les FPS divisent le nombre d’intervalles par leur durée totale entre deux débuts de simulation successifs. Les images générées sont exclues. Aucune scène ni valeur extrême valide n’est retirée.")
                 .AppendLine("- Un saut de numéro, une ligne invalide ou un temps non croissant coupe la série. Ces ruptures ne sont pas comptées comme des gels. Chaque intervalle est rattaché à sa minute de départ. Seules les minutes échantillonnées figurent dans le tableau.")
                 .AppendLine("- Les bas utilisent l’inverse de la durée moyenne des 1 % et 0,1 % d’intervalles les plus longs, avec effectif arrondi au supérieur. Les percentiles prennent le rang supérieur. NA indique une mesure absente ou moins de 30, 100 ou 1 000 intervalles pour les FPS, le 1 % ou le 0,1 %.")
                 .AppendLine("- Les moyennes PC, GPU et présentation utilisent tous les relevés valides de chaque sonde. Ces durées peuvent se chevaucher. La durée PC ne mesure ni le délai souris-écran ni la latence réseau.");
                return s.ToString();
            }
        }

        internal static string Analyser(string partie) {
            double fps,lents;
            return Mesurer(partie,out fps,out lents);
        }
        // « fps » et « lents » : zéro quand rien de fiable n'a été mesuré.
        internal static string Mesurer(string partie,out double fps,out double lents) {
            fps=lents=0;
            const string absent=Titre+"Aucune trace locale de simulation accessible pour cette partie.\n";
            const string limite=Titre+"Trace de simulation inexploitable ou hors limites de lecture (128 Mio, un million de lignes, 1 024 caractères par ligne et 24 h). Aucun résultat partiel publié.\n";
            try {
                if(!DetectionLocale.Local(partie))return absent;
                var chemin=Path.Combine(partie,"latence.csv");
                if(!DetectionLocale.Local(chemin) || !File.Exists(chemin))return absent;
                var analyse=new Analyse();
                using(var fs=new FileStream(chemin,FileMode.Open,FileAccess.Read,FileShare.Read,65536,FileOptions.SequentialScan))
                using(var sr=new StreamReader(fs,new UTF8Encoding(false,true),true,8192)) {
                    if(fs.Length>OctetsMax)return limite;
                    using(var lignes=Lignes(sr).GetEnumerator()) {
                        if(!lignes.MoveNext())return Titre+"Trace vide, aucune cadence mesurable.\n";
                        string[] h=lignes.Current.Split(',');
                        int image=Colonne(h,"frame"),temps=Colonne(h,"sim_start_us"),wall=Colonne(h,"wall_ms"),
                            pc=Colonne(h,"pc_us"),gpu=Colonne(h,"card_us"),occupe=Colonne(h,"card_busy_us"),present=Colonne(h,"present_us");
                        if(image<0 || temps<0)return Titre+"Colonnes de numéro d’image ou de début de simulation absentes.\n";
                        int n=0;
                        while(lignes.MoveNext()) {
                            if(++n>LignesMax)return limite;
                            var champs=lignes.Current.Split(',');
                            if(champs.Length!=h.Length){analyse.Refuser();continue;}
                            var i=new Image{Numero=Entier(champs,image),Debut=Entier(champs,temps),
                                Pc=Entier(champs,pc),Gpu=Entier(champs,gpu),Occupe=Entier(champs,occupe),Present=Entier(champs,present)};
                            if(i.Numero<0 || i.Numero>UInt32.MaxValue || i.Debut<=0){analyse.Refuser();continue;}
                            analyse.Ajouter(i,Entier(champs,wall));
                        }
                    }
                }
                string rapport=analyse.Rapport();
                fps=analyse.Fps;lents=analyse.Lents;
                return rapport;
            } catch(InvalidDataException) { return limite; }
              catch(Exception e) when(e is IOException || e is UnauthorizedAccessException || e is ArgumentException ||
                                      e is System.Security.SecurityException || e is NotSupportedException) { return absent; }
        }
    }
}
