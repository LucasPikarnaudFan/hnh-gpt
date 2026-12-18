using System;
using System.Globalization;
using System.IO;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;

namespace Hnh {
    // Un instantané d'un seul lancement. Les compteurs de cache des étapes
    // "startup" et "render phases" sont cumulatifs et ne s'additionnent pas.
    internal sealed class PreparationPipelines24 {
        internal const int Limite = 2 * 1024 * 1024;
        internal readonly string Version;
        internal readonly DateTime DebutUtc;
        internal DateTime? FileUtc, RenduUtc;
        internal int? Taches, Evitees, Manifeste, AvecCache, SansCache, AttenteMs, Refus, Endommages;
        bool cacheDemarrage;
        static readonly string[] Dates = {"yyyy-MM-dd'T'HH:mm:ss.FFFFFFF'Z'", "yyyy-MM-dd'T'HH:mm:ss'Z'"};
        static readonly CultureInfo Fr = CultureInfo.GetCultureInfo("fr-FR");
        const string Debut = "larp_gpu::pipeline::make: host pipeline workers: started";
        const string FileVide = "larp_gpu::pipeline::make: pipelines: startup queue drained, switching to steady workers";
        const string Rendu = "larp_gpu::pipeline::make: pipelines: the title's render phases are built, it was held until every queued pipeline was made";
        const string Cache = "larp_gpu::pipeline::blobs: pipelines: startup cache reuse checkpoint=\"startup\"";

        PreparationPipelines24(string version, DateTime debut) { Version=version; DebutUtc=debut; }
        internal static string Nombre(int? n) { return n.HasValue ? n.Value.ToString("N0", Fr) : "—"; }
        internal static string Duree(double? secondes) {
            if (!secondes.HasValue) return "—";
            if (secondes.Value<1) return (secondes.Value*1000).ToString("N0",Fr)+" ms";
            return secondes.Value.ToString("N2",Fr)+" s";
        }
        internal double? Secondes(DateTime? fin) {
            return fin.HasValue ? (double?)(fin.Value-DebutUtc).TotalSeconds : null;
        }
        internal bool TotalVerifie {
            get {
                return Taches.HasValue && Evitees.HasValue && AvecCache.HasValue && SansCache.HasValue &&
                    (long)Evitees.Value+AvecCache.Value+SansCache.Value==Taches.Value;
            }
        }
        internal string Synthese() {
            if(!FileUtc.HasValue) return "Le journal ne confirme pas la fin de la préparation.";
            if(!SansCache.HasValue || !AvecCache.HasValue)
                return "La file est terminée. Le journal ne détaille pas la réutilisation du cache au démarrage.";
            if(SansCache==0 && AvecCache>0)
                return "Toutes les créations de pipelines relevées au démarrage ont utilisé le cache.";
            if(SansCache>0)
                return Nombre(SansCache)+(SansCache==1 ? " pipeline a été créé sans cache." : " pipelines ont été créés sans cache.");
            return "Aucune création de pipeline enregistrée à cette étape.";
        }

        static int? Compteur(string ligne, string nom) {
            string cle=" "+nom+"=";
            int pos=ligne.IndexOf(cle,StringComparison.Ordinal);
            if(pos<0 || ligne.IndexOf(cle,pos+cle.Length,StringComparison.Ordinal)>=0) return null;
            int debut=pos+cle.Length, fin=ligne.IndexOf(' ',debut);
            if(fin<0) fin=ligne.Length;
            int n;
            if(fin<=debut || fin-debut>10 || !int.TryParse(ligne.Substring(debut,fin-debut),
                NumberStyles.None,CultureInfo.InvariantCulture,out n)) return null;
            return n;
        }
        static bool Marque(string texte,string debut) {
            return texte.StartsWith(debut,StringComparison.Ordinal) &&
                (texte.Length==debut.Length || texte[debut.Length]==' ');
        }
        static void Ligne(ref PreparationPipelines24 etat,string version,string ligne) {
            int espace=ligne.IndexOf(' ');
            if(espace<20 || espace>28) return;
            DateTime date;
            if(!DateTime.TryParseExact(ligne.Substring(0,espace),Dates,CultureInfo.InvariantCulture,
                DateTimeStyles.AssumeUniversal|DateTimeStyles.AdjustToUniversal,out date)) return;
            string msg=ligne.Substring(espace).Trim();
            if(!msg.StartsWith("INFO ",StringComparison.Ordinal)) return;
            msg=msg.Substring(5).TrimStart();
            if(Marque(msg,Debut)) { etat=new PreparationPipelines24(version,date); return; }
            if(etat==null || date<etat.DebutUtc) return;
            if(Marque(msg,Cache) && !etat.cacheDemarrage && !etat.FileUtc.HasValue) {
                etat.cacheDemarrage=true;
                etat.AvecCache=Compteur(msg,"loaded_with_blob");
                etat.SansCache=Compteur(msg,"made_without");
                etat.Refus=Compteur(msg,"refused");
                etat.Endommages=Compteur(msg,"damaged");
            } else if(Marque(msg,FileVide) && !etat.FileUtc.HasValue) {
                etat.FileUtc=date;
                etat.Taches=Compteur(msg,"made");
                etat.Evitees=Compteur(msg,"skipped_with_blob");
                etat.Manifeste=Compteur(msg,"manifest_skipped");
                if(etat.Manifeste>etat.Evitees || !etat.Evitees.HasValue) etat.Manifeste=null;
            } else if(Marque(msg,Rendu) && !etat.RenduUtc.HasValue) {
                etat.RenduUtc=date;
                etat.AttenteMs=Compteur(msg,"ms");
            }
        }

        // Flux borné, sans ReadToEnd ni ReadLine non borné. Seules les lignes
        // complètes font foi si le jeu ajoute encore des octets à play.log.
        internal static PreparationPipelines24 Lire(Stream source,string version,CancellationToken annulation) {
            var bloc=new byte[32768];
            var ligne=new byte[4096];
            PreparationPipelines24 etat=null;
            int taille=0,reste=Limite;
            while(reste>0) {
                annulation.ThrowIfCancellationRequested();
                int lu=source.Read(bloc,0,Math.Min(reste,bloc.Length));
                if(lu==0) break;
                reste-=lu;
                for(int i=0;i<lu;i++) {
                    if(bloc[i]!=10) {
                        if(taille<ligne.Length) ligne[taille]=bloc[i];
                        taille++;
                        continue;
                    }
                    if(taille>20 && taille<=ligne.Length && ligne[0]>='0' && ligne[0]<='9') {
                        string texte=Encoding.UTF8.GetString(ligne,0,taille);
                        if(texte.IndexOf("larp_gpu::pipeline::",StringComparison.Ordinal)>=0) {
                            Ligne(ref etat,version,texte);
                            if(etat!=null && etat.FileUtc.HasValue && etat.RenduUtc.HasValue) return etat;
                        }
                    }
                    taille=0;
                }
            }
            return etat;
        }
        static PreparationPipelines24 Profil(MoteurTest moteur,CancellationToken annulation) {
            try {
                string chemin=Path.Combine(moteur.Logs,"play.log");
                foreach(var nom in new[]{moteur.Root,moteur.Logs,chemin})
                    if((File.GetAttributes(nom)&FileAttributes.ReparsePoint)!=0) return null;
                using(var f=new FileStream(chemin,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete,32768,FileOptions.SequentialScan))
                    return Lire(f,moteur.Build,annulation);
            } catch(IOException) { return null; }
              catch(UnauthorizedAccessException) { return null; }
              catch(System.Security.SecurityException) { return null; }
        }
        internal static PreparationPipelines24 Choisir(MoteurTest actif,Func<MoteurTest,PreparationPipelines24> lire) {
            var resultat=actif==null?null:lire(actif);
            if(resultat!=null) return resultat;
            foreach(var m in new[]{MoteurTest.V1926,MoteurTest.V1925,MoteurTest.V1923,MoteurTest.V1922,MoteurTest.V1921,MoteurTest.V1920,MoteurTest.V1919}) {
                if(m==actif) continue;
                var autre=lire(m);
                if(autre!=null && (resultat==null || autre.DebutUtc>resultat.DebutUtc)) resultat=autre;
            }
            return resultat;
        }
        internal static PreparationPipelines24 Dernier(MoteurTest actif,CancellationToken annulation) {
            return Choisir(actif,m=>{annulation.ThrowIfCancellationRequested();return Profil(m,annulation);});
        }
    }

    sealed partial class VuePrincipale {
        FrameworkElement Pipelines24() {
            var actif=selection;
            var corps=Ui.Pile(Ui.Note("Lecture du dernier démarrage…"));
            var carte=Ui.Carte(Ui.Section("Préparation des pipelines"),corps);
            AutomationProperties.SetAutomationId(carte,"performances-pipelines24");
            CancellationTokenSource lecture=null;
            carte.Unloaded+=(s,e)=>{if(lecture!=null) lecture.Cancel();};
            carte.Loaded+=async (s,e)=>{
                if(lecture!=null) lecture.Cancel();
                var courant=lecture=new CancellationTokenSource();
                try {
                    var r=await Task.Run(()=>PreparationPipelines24.Dernier(actif,courant.Token),courant.Token);
                    if(courant.IsCancellationRequested || !carte.IsLoaded) return;
                    corps.Children.Clear();
                    if(r==null) {
                        corps.Children.Add(Ui.Note("Aucun démarrage de pipelines relevé. Cette carte se remplit à partir du journal de la partie."));
                        return;
                    }
                    string source="HNH "+r.Version+"   ·   "+r.DebutUtc.ToLocalTime().ToString("dd/MM/yyyy 'à' HH:mm",CultureInfo.InvariantCulture);
                    if(actif!=null && actif.Build!=r.Version)
                        source+="   ·   Dernier relevé disponible. Aucun démarrage mesuré pour la "+actif.Build+".";
                    corps.Children.Add(Ui.Note(source));
                    corps.Children.Add(Ui.Rangee(
                        Compare("File terminée",PreparationPipelines24.Duree(r.Secondes(r.FileUtc))),
                        Compare("Rendu prêt",PreparationPipelines24.Duree(r.Secondes(r.RenduUtc))),
                        Compare("Attente du rendu",PreparationPipelines24.Duree(r.AttenteMs/1000.0))));
                    corps.Children.Add(Ui.Note("Temps depuis le démarrage des tâches graphiques. L’attente du rendu est déjà comprise dans le délai de préparation du rendu."));
                    if(r.Taches.HasValue || r.AvecCache.HasValue || r.SansCache.HasValue)
                        corps.Children.Add(Ui.Rangee(
                            Compare("Tâches terminées",PreparationPipelines24.Nombre(r.Taches)),
                            Compare("Créations évitées",PreparationPipelines24.Nombre(r.Evitees)),
                            Compare("Créés avec cache",PreparationPipelines24.Nombre(r.AvecCache)),
                            Compare("Créés sans cache",PreparationPipelines24.Nombre(r.SansCache))));
                    corps.Children.Add(Ui.Puce(r.TotalVerifie && r.SansCache==0?"Bon":"Doux",r.Synthese()));
                    if(r.Manifeste.HasValue && r.Evitees>0)
                        corps.Children.Add(Ui.Note(r.Manifeste==0
                            ?"Aucune création évitée grâce à la liste de démarrage. Le moteur a vérifié les entrées du cache individuellement."
                            :PreparationPipelines24.Nombre(r.Manifeste)+" des créations évitées proviennent de la liste de démarrage."));
                    if(r.Refus>0 || r.Endommages>0)
                        corps.Children.Add(Ui.Puce("Alerte","Entrées de cache refusées   "+PreparationPipelines24.Nombre(r.Refus)+
                            "   ·   Endommagées   "+PreparationPipelines24.Nombre(r.Endommages)));
                    if(!r.TotalVerifie && r.Taches.HasValue && r.AvecCache.HasValue && r.SansCache.HasValue && r.Evitees.HasValue)
                        corps.Children.Add(Ui.Note("Les compteurs ne se recoupent pas exactement. Ces valeurs sont présentées séparément."));
                    corps.Children.Add(Ui.Note("Une tâche peut se limiter à vérifier le cache. Le journal ne compte pas les recompilations internes du pilote."));
                } catch(OperationCanceledException) { }
                  catch(Exception) {
                    if(!courant.IsCancellationRequested && carte.IsLoaded) {
                        corps.Children.Clear();
                        corps.Children.Add(Ui.Note("Relevé de préparation momentanément indisponible."));
                    }
                } finally {
                    if(lecture==courant) lecture=null;
                    courant.Dispose();
                }
            };
            return carte;
        }
    }
}
