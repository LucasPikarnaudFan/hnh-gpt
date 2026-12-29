using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;

namespace Hnh {
    // Snapshot of one completed run. No executable, game files, raw logs or live settings.
    internal sealed class Bilan24 {
        internal readonly MoteurTest Version;
        internal string Etat, Date, Image, Profil, SortieVoulue, Sortie, Demande, Observation;
        internal string Fps, Bas, Bas01, P95, Duree, Dense, BasDense, Gels, Omissions;
        internal string Envoi, Memoire, FilePrete, Pret, Vram, Ram, Prep, Attente, Plafond, Reflex, Camera, Gachette;
        internal double? Cadence, SecondesDenses;
        internal string Deplacements, Retraits, Refus, Activite;
        internal string Direct29, Differe29, Temps29, Echantillons29;
        internal readonly string[] Flux=new string[Gestion29.Lanes.Length];
        internal DateTime Horodatage;
        internal bool Valide {get{return Etat==null;}}
        const string Vide="—";
        Bilan24(MoteurTest version,string etat=null){Version=version;Etat=etat;}

        static string PetitFichier(string dir,string name) {
            var f=new FileInfo(Path.Combine(dir,name));
            if(!f.Exists || f.Length>65536 || (f.Attributes&FileAttributes.ReparsePoint)!=0)return "";
            using(var input=new FileStream(f.FullName,FileMode.Open,FileAccess.Read,FileShare.Read))
            using(var reader=new StreamReader(input)){
                if(input.Length>65536)return "";
                return reader.ReadToEnd();
            }
        }
        internal static Bilan24 Precedente(MoteurTest version) {
            try{
                string hist=Path.Combine(version.Logs,"historique");
                foreach(string parent in new[]{version.Root,version.Logs,hist})
                    if(!Directory.Exists(parent)||(File.GetAttributes(parent)&FileAttributes.ReparsePoint)!=0)return null;
                var derniers=Directory.EnumerateDirectories(hist).Select(p=>Path.GetFileName(p))
                    .Where(n=>System.Text.RegularExpressions.Regex.IsMatch(n,@"\A[0-9]{8}-[0-9]{6}-[a-fA-F0-9]{6}\z"))
                    .OrderByDescending(n=>n,StringComparer.Ordinal).Take(5);
                foreach(string n in derniers){
                    var b=Lire(version,Path.Combine(hist,n));
                    if(b.Valide)return b;
                }
            } catch(IOException){} catch(UnauthorizedAccessException){} catch(System.Security.SecurityException){}
            return null;
        }
        internal static Bilan24 Lire(MoteurTest version,string archive=null) {
            try {
                string dir=archive??version.Logs;
                if(!Directory.Exists(dir))return new Bilan24(version,"Aucune partie enregistrée");
                if(((File.GetAttributes(dir)|File.GetAttributes(version.Root))&FileAttributes.ReparsePoint)!=0)
                    return new Bilan24(version,"Profil non vérifiable");
                var session=PetitFichier(dir,"session.ini");
                var bilan=Analyser(version,session,PetitFichier(dir,"bilan.ini"),
                    PetitFichier(dir,"stats191.json"),PetitFichier(dir,"settings-depart.ini"));
                // Archive() moves all four files between runs.
                return session==PetitFichier(dir,"session.ini")?bilan:new Bilan24(version,"Partie en cours de mise à jour");
            } catch(IOException){} catch(UnauthorizedAccessException){} catch(System.Security.SecurityException){}
            return new Bilan24(version,"Relevés inaccessibles");
        }
        static Dictionary<string,string> Ini(string text) {
            var result=new Dictionary<string,string>(StringComparer.Ordinal);
            foreach(string l in (text??"").TrimStart('\uFEFF').Split('\n')){
                int i=l.IndexOf('=');
                if(i>0)result[l.Substring(0,i).Trim()]=l.Substring(i+1).Trim();
            }
            return result;
        }
        static string V(Dictionary<string,string> d,string key) {
            string v; return d.TryGetValue(key,out v) && v.Length<=96?v:"";
        }
        static double? Nombre(string value) {
            double n;
            return double.TryParse(value,NumberStyles.Float,CultureInfo.InvariantCulture,out n)
                && n>=0 && n<=9007199254740991d?(double?)n:null;
        }
        static double? Positif(double? n){return n>0 && n<=9007199254740991d?n:null;}
        static double? Compte(double? n){return n>=0 && n<=9007199254740991d && Math.Truncate(n.Value)==n?n:null;}
        static string F(double? n,string unit="",string format="F2") {
            return n.HasValue?n.Value.ToString(format,Texte.Fr)+unit:Vide;
        }
        static string Api(string k){
            switch(k){
                case "dxgi":return "DirectX 12";
                case "vulkan-image":return "Vulkan · image partagée";
                case "vulkan-buffer":return "Vulkan · tampon";
                case "vulkan":return "Vulkan";
                case "vulkan-transition":return "Vulkan · transfert modifié";
                case "mixed":return "Vulkan et DirectX 12";
                case "fallback":return "Repli DirectX 12";
                case "incident":case "failure":return "Incident de présentation";
                default:return "Non confirmée";
            }
        }
        static string Preuve(string nom,string etat) {
            switch(etat){
                case "images-rapportees":if(nom=="DLSS-G")return "DLSS-G · images signalées";break;
                case "paires-confirmees":if(nom=="FSR")return "FSR · paires confirmées";break;
                case "partiel":return nom+" · activité avec incidents";
                case "indisponible":return nom+" indisponible";
                case "repli":return nom+" · repli";
                case "module-pret":case "sortie-disponible":return nom+" prêt, activité non confirmée";
            }
            return nom+" non confirmé";
        }
        static string Generation(MoteurTest t,Dictionary<string,string> m,string sortie,double? extras,bool divergent) {
            var preuves=new List<string>();
            if(sortie=="vulkan-image"){
                if(t.Choices)preuves.Add(Preuve("DLSS-G",V(m,"sl_vulkan"+t.Id)));
                if(t==MoteurTest.V1922 || t.Choices)preuves.Add(Preuve("FSR",V(m,"fsr_vulkan"+t.Id)));
            }
            if(divergent)preuves.Add("Compteurs incohérents");
            else if(extras>0)preuves.Add(F(extras," images en plus","N0")+(preuves.Count==0?" · fournisseur inconnu":""));
            else if(preuves.Count==0)preuves.Add(extras==0?"Aucune image ajoutée relevée":"Non vérifiée");
            return string.Join("\n",preuves);
        }
        static string Demandee(Dictionary<string,string> m,Dictionary<string,string> b) {
            string mult=V(m,"c21_fg_demandee"),source=V(m,"c21_fournisseur_demande");
            string label=mult=="off"?"Désactivée":
                mult=="2x"||mult=="3x"||mult=="4x"?
                (source=="dlss"?"DLSS-G":source=="fsr"?"FSR":"Fournisseur inconnu")+" ×"+mult[0]:
                mult=="default"?"Auto":V(m,"fg");
            return (label==""?Vide:label)+(V(b,"fg_f10")=="1"?" · demande F10":"");
        }

        // 'monde' and bilan.ini both cover blocks with >= 1,000 draws/frame.
        // Never substitute the integral/stable windows for a missing metric.
        static bool Coherent(JsonObjet j) {
            double? count=Compte(Json.Reel(j,"images")),seconds=Positif(Json.Reel(j,"secondes")),
                fps=Positif(Json.Reel(j,"fps"));
            return count>0 && seconds.HasValue && fps.HasValue &&
                Math.Abs(count.Value/seconds.Value-fps.Value)<=0.01;
        }
        internal static Bilan24 Analyser(MoteurTest t,string session,string bilan,string json,string settings) {
            var m=Ini(session);
            if(m.Count==0)return new Bilan24(t,"Aucune partie enregistrée");
            if(t.Dual && (V(m,"console_observee")!=V(m,"console_demandee") || V(m,"console_observee")!="series-"+C1927.Platform.ToLowerInvariant()))return new Bilan24(t,"Profil console non confirmé");
            if(V(m,"code")!="0")return new Bilan24(t,"Partie incomplète");
            if(!string.Equals(V(m,"moteur"+t.Id),t.EngineHash,StringComparison.OrdinalIgnoreCase))
                return new Bilan24(t,"Version du relevé non vérifiée");
            var b=Ini(bilan);var cfg=Ini(settings);
            if(V(b,"hnh_invalide")=="1")return new Bilan24(t,"Durées non vérifiées");
            if(V(b,"hnh_mixte")=="1")return new Bilan24(t,"Génération modifiée · voir le rapport");
            if((Nombre(V(b,"hnh_segments"))??0)>1)return new Bilan24(t,"Affichage modifié · voir le rapport");
            object root;
            var monde=Json.Essayer(json??"",out root)?Json.Obj(root,"monde"):null;
            var dense=Json.Obj(root,"dense");
            double? fps=Positif(Nombre(V(b,"fps"))),minutes=Positif(Nombre(V(b,"minutes")));
            if(!Coherent(monde))monde=null;
            if(monde!=null) {
                double f=Json.Reel(monde,"fps").Value,d=Json.Reel(monde,"secondes").Value/60;
                if((fps.HasValue && Math.Abs(f-fps.Value)>0.01)||(minutes.HasValue && Math.Abs(d-minutes.Value)>0.01))
                    return new Bilan24(t,"Bilans discordants");
                fps=f;minutes=d;
            }
            if(!fps.HasValue)return new Bilan24(t,"Aucune cadence exploitable");
            if(monde==null || !Coherent(dense) || Json.Reel(dense,"secondes")>Json.Reel(monde,"secondes")
                || Json.Reel(dense,"images")>Json.Reel(monde,"images"))dense=null;

            var r=new Bilan24(t);
            r.Memoire=(t==MoteurTest.V1925||t.SupportsSends)?C1925.Summary(V(m,"memoire"+t.Id),V(m,"memoire_vue"+t.Id)):Vide;
            r.Envoi=t.SupportsSends?C1926.Summary(V(m,"envoi"+t.Id),V(m,"envoi_vue"+t.Id)):Vide;
            if(t==MoteurTest.V1929 || t==MoteurTest.V1930 || t==MoteurTest.V1931 || t==MoteurTest.V1931B || t==MoteurTest.V1931C){
                Func<string,double?> count=k=>Compte(Nombre(V(m,"pc29_"+k)));
                Func<string,string> label=k=>F(count(k),"","N0");
                var f=count("io_frames");
                var total=count("io_announced");
                var pairs=count("io_samples");
                var q=count("io_copy10");
                var e=count("io_flight10");
                if(f>0 && pairs>0 && pairs<=total && pairs<=f && q.HasValue && e.HasValue && count("io_direct").HasValue && count("io_ns").HasValue){
                    r.Direct29=F(count("io_direct")/f," / image","N0");
                    r.Differe29=F((q+e)/(10*f)," / image","N1");
                    r.Temps29=F(count("io_ns")/f/1000000," ms / image","F3");
                    r.Echantillons29=label("io_samples")+" sur "+label("io_announced");
                }
                if(count("card_moved").HasValue && count("card_moved_mb").HasValue){
                    r.Deplacements=label("card_moved")+" · "+label("card_moved_mb")+" Mio";
                    r.Retraits=label("card_dropped");
                    r.Refus=label("card_no_room");
                }
                var pc=V(m,"envoi_vue"+t.Id);
                for(int i=0;i<Gestion29.Lanes.Length;i++){
                    string key=Gestion29.Lanes[i];
                    if(pc!="pc-flow" && pc!="pc-"+key)continue;
                    var seen=count("route_"+key+"_seen");
                    var avoided=count("route_"+key+"_avoided");
                    r.Flux[i]=seen>0 && avoided<=seen ? F(avoided,"","N0")+" sur "+F(seen,"","N0")+" · "+F(100*avoided/seen," %","F1"):"Aucun relevé exploitable";
                }
                if(pc=="pc-stream" && count("stream_scans")>0 &&
                   count("stream_busy")+count("stream_calm")<=count("stream_scans")){
                    r.Activite=F(count("stream_busy")+count("stream_calm"),"","N0")+" passages limités sur "+
                       label("stream_scans")+" · "+label("stream_busy")+" en forte charge";
                }else if(pc=="pc-index" && count("index_small").HasValue && count("index_edge").HasValue){
                    r.Activite=label("index_small")+" lots de 1 à 8 · "+label("index_edge")+" de 4 097 à 5 461";
                }else if(pc=="pc-stream" || pc=="pc-index"){
                    r.Activite="Aucun relevé exploitable";
                }
            }
            var api=V(m,"presentation"+t.Id);
            var profile=V(m,"profil"+t.Id);
            int mode=Array.IndexOf(t.Modes,profile),variant=Array.IndexOf(C1921.Ids,V(m,"essai"+t.Id));
            var selected=V(m,"c21_presentation_demandee");
            r.SortieVoulue=selected=="dxgi"?"DirectX 12":selected=="vulkan-image"?"Vulkan hybride +":
                mode<0?Vide:MoteurTest.Vulkan1918(mode)?"Vulkan hybride +":"DirectX 12";
            r.Sortie=Api(api);
            r.Profil=(mode<0?Vide:MoteurTest.Adaptive1918(mode)?"Adaptatif":MoteurTest.Lots1918(mode)?"Lots GPU":"Réactif")
                +(variant>=0?" · "+C1921.Labels[variant]:"");
            var scaler=V(m,"reconstruction"+t.Id);
            if(scaler=="")scaler=V(cfg,"upscaler");
            r.Image=(V(m,"image")==""?Vide:V(m,"image").Replace("x","×"))+
                (scaler=="fsr"?" · FSR":scaler=="dlss"?" · DLSS":"");
            r.Date=V(m,"date")==""?Vide:V(m,"date");
            DateTime.TryParseExact(r.Date,"dd/MM/yyyy HH:mm",CultureInfo.InvariantCulture,DateTimeStyles.None,out r.Horodatage);
            r.Cadence=fps;
            r.SecondesDenses=Json.Reel(dense,"secondes");
            r.FilePrete=F(Nombre(V(b,"drained_s"))," s");
            r.Pret=F(Nombre(V(b,"ready_s"))," s");
            r.Attente=F(Nombre(V(b,"presentation_moy"))," ms");
            r.Prep=F(Nombre(V(b,"prep_moy"))," ms");
            r.Vram=F(Positif(Nombre(V(b,"vram_mio")))/1024.0," Gio");
            r.Ram=F(Positif(Nombre(V(m,"ws_max")))/1024.0," Gio");
            r.Plafond=F(Positif(Nombre(V(cfg,"frame_rate")))," FPS","F0");
            var reflex=V(cfg,"reflex");
            r.Reflex=reflex=="boost"?"Boost":reflex=="on"?"Activé":reflex=="off"?"Désactivé":Vide;
            var cam=V(m,"HNH_GPT_CAMERA_MODE");
            r.Camera=cam=="direct"?"Directe":cam=="fluide"?"Fluide":Vide;
            var ramp=V(m,"pressions_ms");
            r.Gachette=ramp=="0"?"Origine":F(Positif(Nombre(ramp))," ms","F0");
            r.Demande=Demandee(m,b);
            var extra=Compte(Json.Reel(monde,"generes"));var ajout=Compte(Nombre(V(b,"ajoutees")));
            r.Observation=Generation(t,m,api,extra??ajout,extra.HasValue && ajout.HasValue && extra!=ajout);
            r.Fps=F(fps);
            var low=Positif(Json.Reel(monde,"bas1"));
            r.Bas=low.HasValue?F(low):V(b,"bas_sorte")=="borne" && Positif(Nombre(V(b,"bas"))).HasValue?
                "≥ "+F(Nombre(V(b,"bas"))):V(b,"bas_sorte")=="exact"?F(Positif(Nombre(V(b,"bas")))):Vide;
            r.Bas01=F(Positif(Json.Reel(monde,"bas01")));
            r.P95=F(Positif(Json.Reel(monde,"p95.0_ms"))," ms");
            r.Duree=F(minutes," min","F1");
            r.Dense=dense==null?Vide:F(Json.Reel(dense,"fps"))+" · "+F(Json.Reel(dense,"secondes")," s","F1");
            r.BasDense=F(Positif(Json.Reel(dense,"bas1")));
            r.Gels=F(Compte(Json.Reel(monde,"gels100"))??Compte(Nombre(V(b,"gels100"))),"","N0");
            r.Omissions=F(Compte(Json.Reel(monde,"omissions"))??Compte(Nombre(V(b,"omissions_monde"))),"","N0");
            return r;
        }

        internal static string Limites(Bilan24 a,Bilan24 b) {
            if(!a.Valide || !b.Valide)return "Deux parties terminées et vérifiées sont nécessaires pour comparer les versions.";
            var d=new List<string>();
            if(a.Sortie!=b.Sortie || a.SortieVoulue!=b.SortieVoulue)d.Add("présentation");
            if(a.Image!=b.Image)d.Add("image de départ");
            if(a.Profil!=b.Profil)d.Add("profil");
            if(a.Memoire!=b.Memoire)d.Add("gestion mémoire");
            if(a.Envoi!=b.Envoi)d.Add("envois GPU");
            if(a.Plafond!=b.Plafond || a.Reflex!=b.Reflex)d.Add("limite ou Reflex");
            if(a.Demande!=b.Demande || a.Observation!=b.Observation)d.Add("génération");
            if(a.Duree!=b.Duree)d.Add("durée");
            return (d.Count>0?"Conditions différentes · "+string.Join(", ",d)+". ":"")+
                (!a.SecondesDenses.HasValue||!b.SecondesDenses.HasValue?"Mesure dense absente sur au moins un relevé. ":a.SecondesDenses<30||b.SecondesDenses<30?"Moins de 30 s de charge dense sur au moins un relevé. ":"")+
                "Les parcours ne sont pas appariés. L’écart de cadence ne permet pas d’isoler l’effet d’un réglage ou de la version.";
        }
        internal string Ecart(int cible){
            if(!Cadence.HasValue)return Vide;
            return (Cadence.Value-cible).ToString("+0.00;-0.00;0.00",Texte.Fr);
        }
    }

    sealed partial class VuePrincipale {
        static FrameworkElement Tableau24(Bilan24 a,Bilan24 b) {
            var grid=new Grid {Margin=new Thickness(0,6,0,10)};
            foreach(double part in new[]{.89,1d,1d})
                grid.ColumnDefinitions.Add(new ColumnDefinition{Width=new GridLength(part,GridUnitType.Star)});
            Action<string,string,string,bool> ligne=(label,left,right,important)=>{
                int row=grid.RowDefinitions.Count;
                grid.RowDefinitions.Add(new RowDefinition{Height=GridLength.Auto});
                string[] cells={label,left??"—",right??"—"};
                for(int i=0;i<3;i++){
                    var t=important && i>0?Ui.Etroit(cells[i],row==0?21:26,"Neon",true)
                        :Ui.Txt(cells[i],14,i==0?"Doux":"Texte",important);
                    t.Margin=new Thickness(0,3,i==2?0:12,3);
                    t.VerticalAlignment=VerticalAlignment.Center;
                    if(i>0)AutomationProperties.SetName(t,(i==1?a:b).Version.Build+", "+Langue.Voir(label)+", "+Langue.Voir(cells[i]));
                    Grid.SetColumn(t,i);Grid.SetRow(t,row);grid.Children.Add(t);
                }
            };
            ligne("Moteur","A   ·   "+a.Version.Build,"B   ·   "+b.Version.Build,true);
            ligne("Début de partie",a.Etat??a.Date,b.Etat??b.Date,false);
            if(a.Valide || b.Valide){
                ligne("FPS réels",a.Fps,b.Fps,true);
                ligne("Écart à 60 / à 55 FPS",a.Ecart(60)+" / "+a.Ecart(55),b.Ecart(60)+" / "+b.Ecart(55),false);
                ligne("1 % bas",a.Bas,b.Bas,false);
                ligne("0,1 % bas",a.Bas01,b.Bas01,false);
                ligne("P95 par image",a.P95,b.P95,false);
                ligne("Durée en jeu",a.Duree,b.Duree,false);
                ligne("Gels ≥ 100 ms",a.Gels,b.Gels,false);
                ligne("Commandes omises",a.Omissions,b.Omissions,false);
                ligne("FPS en charge dense",a.Dense,b.Dense,false);
                ligne("1 % bas en charge dense",a.BasDense,b.BasDense,false);
                ligne("Préparation moyenne",a.Prep,b.Prep,false);
                ligne("Attente de présentation",a.Attente,b.Attente,false);
                ligne("Pic de VRAM relevé",a.Vram,b.Vram,false);
                ligne("Pic de RAM résidente",a.Ram,b.Ram,false);
                if(a.Version==MoteurTest.V1929 || b.Version==MoteurTest.V1929 || a.Version==MoteurTest.V1930 || b.Version==MoteurTest.V1930 || a.Version==MoteurTest.V1931 || b.Version==MoteurTest.V1931 || a.Version==MoteurTest.V1931B || b.Version==MoteurTest.V1931B || a.Version==MoteurTest.V1931C || b.Version==MoteurTest.V1931C){
                    ligne("Textures déplacées¹",a.Deplacements,b.Deplacements,false);
                    ligne("Retraits du cache¹",a.Retraits,b.Retraits,false);
                    ligne("Déplacements refusés¹",a.Refus,b.Refus,false);
                    if(a.Echantillons29!=null || b.Echantillons29!=null){
                        ligne("Relevés appariés²",a.Echantillons29,b.Echantillons29,false);
                        ligne("Plages directes²",a.Direct29,b.Direct29,false);
                        ligne("Plages différées²",a.Differe29,b.Differe29,false);
                        ligne("Attente des écritures²",a.Temps29,b.Temps29,false);
                    }
                    var labels=new[]{"Marquages GPU évités¹","Références CPU évitées¹","Réveils évités à la lecture¹","Recopies de commandes évitées¹"};
                    for(int i=0;i<labels.Length;i++)if(a.Flux[i]!=null || b.Flux[i]!=null)
                        ligne(labels[i],a.Flux[i],b.Flux[i],false);
                    if(a.Activite!=null || b.Activite!=null)
                        ligne("Activité de l’essai¹",a.Activite,b.Activite,false);
                }
                ligne("File de pipelines terminée",a.FilePrete,b.FilePrete,false);
                ligne("Rendu prêt",a.Pret,b.Pret,false);
                ligne("Image au départ",a.Image,b.Image,false);
                ligne("Limite au départ",a.Plafond,b.Plafond,false);
                ligne("Reflex demandé",a.Reflex,b.Reflex,false);
                ligne("Caméra demandée",a.Camera,b.Camera,false);
                ligne("Gâchettes virtuelles",a.Gachette,b.Gachette,false);
                ligne("Profil",a.Profil,b.Profil,false);
                if(a.Version.SupportsSends || b.Version.SupportsSends)ligne("Envois GPU",a.Envoi,b.Envoi,false);
                if(a.Version.SupportsSends || b.Version.SupportsSends || a.Version==MoteurTest.V1925 || b.Version==MoteurTest.V1925)ligne("Mémoire PC",a.Memoire,b.Memoire,false);
                ligne("Sortie demandée",a.SortieVoulue,b.SortieVoulue,false);
                ligne("Sortie observée",a.Sortie,b.Sortie,false);
                ligne("Génération au départ",a.Demande,b.Demande,false);
                ligne("Génération observée",a.Observation,b.Observation,false);
            }
            return Ui.Pile(grid,Ui.Puce("Doux",Bilan24.Limites(a,b)),a.Valide||b.Valide?
                Ui.Note("Le rendu 3D reste en DirectX 12. Les FPS réels excluent les images générées. La charge dense désigne les passages à partir de 8 000 appels de dessin par image, après les 30 premières secondes. Un tiret indique une valeur indisponible."+
                    ((a.Version==MoteurTest.V1929 || b.Version==MoteurTest.V1929 || a.Version==MoteurTest.V1930 || b.Version==MoteurTest.V1930 || a.Version==MoteurTest.V1931 || b.Version==MoteurTest.V1931 || a.Version==MoteurTest.V1931B || b.Version==MoteurTest.V1931B || a.Version==MoteurTest.V1931C || b.Version==MoteurTest.V1931C)?" ¹ Cumul au dernier relevé depuis le lancement, chargements compris. Les déplacements concernent le rangement en VRAM. Les flux comptent des opérations de gestion. Les pourcentages ne mesurent aucun gain de FPS. ² Moyennes des relevés appariés sur la session entière, chargements compris. Les plages sont arrondies. Les attentes peuvent se recouvrir.":"")):null);
        }
        // Only the visible performance page reads snapshots. The local selectors
        // change neither the engine used for the next launch nor any settings.
        FrameworkElement Comparaison24() {
            var contenu=Ui.Pile(Ui.Note("Lecture des derniers bilans…"));
            var card=Ui.Carte(Ui.Section("Quelles parties ?"),
                Ui.Note("Choisis une version du jeu pour chaque colonne. « Précédente » montre sa partie d’avant. Ça ne change pas la version pour jouer."),contenu);
            bool lu=false;
            card.Loaded+=async (sender,args)=>{
                if(lu)return;
                lu=true;
                if(E.JeuLance){
                    contenu.Children.Clear();
                    contenu.Children.Add(Ui.Note("Les bilans seront disponibles à la fermeture du jeu."));
                    return;
                }
                var titres=new[]{MoteurTest.V1919,MoteurTest.V1920,MoteurTest.V1921,MoteurTest.V1922,MoteurTest.V1923,MoteurTest.V1925,MoteurTest.V1926,MoteurTest.V1927,MoteurTest.V1929,MoteurTest.V1930,MoteurTest.V1931,MoteurTest.V1931B,MoteurTest.V1931C,MoteurTest.V1942,MoteurTest.V1943,MoteurTest.V1943R3,MoteurTest.V1943R4}.Where(t=>t.AllowedPlatform).ToArray();
                int droite=Array.IndexOf(titres,selection);
                if(droite<0)droite=titres.Length-1;
                Bilan24[] donnees,precedentes;
                try {
                    var result=await Task.Run(()=>new[]{
                        titres.Select(t=>Bilan24.Lire(t)).ToArray(),titres.Select(Bilan24.Precedente).ToArray()});
                    donnees=result[0];precedentes=result[1];
                }
                catch(Exception e){
                    Journal.Erreur("Lecture des bilans de performances impossible.",e);
                    contenu.Children.Clear();
                    contenu.Children.Add(Ui.Note("Les derniers bilans sont indisponibles."));
                    return;
                }
                var disponibles=Enumerable.Range(0,titres.Length).Where(i=>donnees[i].Valide)
                    .OrderByDescending(i=>donnees[i].Horodatage).ToList();
                if(!donnees[droite].Valide && disponibles.Count>0)droite=disponibles[0];
                int gauche=disponibles.Where(i=>i!=droite).DefaultIfEmpty(titres.Length==1?0:droite==0?1:droite-1).First();
                var colonnes=new[]{gauche,droite};
                var ancien=new[]{false,false};
                if(precedentes[droite]!=null && donnees[droite].Valide){
                    colonnes[0]=droite;ancien[0]=true;
                }
                Func<int,Bilan24> partie=i=>ancien[i]?precedentes[colonnes[i]]:donnees[colonnes[i]];
                Action afficher=null;
                afficher=()=>{
                    contenu.Children.Clear();
                    for(int i=0;i<2;i++){
                        int ici=i,autre=1-i;
                        bool choixA=i==0;
                        string nom=choixA?"A":"B";
                        var badge=Ui.Etroit(nom,19,"Accent",true);
                        badge.Margin=new Thickness(0,0,14,4);
                        badge.VerticalAlignment=VerticalAlignment.Center;
                        var liste=Ui.Rangee(badge);
                        for(int k=0;k<titres.Length;k++){
                            int index=k;
                            bool actif=colonnes[i]==index;
                            bool possible=index!=colonnes[autre] || precedentes[index]!=null;
                            var bouton=ChoixVersion(titres[index].Build,actif,possible||actif,()=>{
                                if(actif)return;
                                if(!possible)return;
                                colonnes[ici]=index;
                                ancien[ici]=index==colonnes[autre]?!ancien[autre]:!donnees[index].Valide&&precedentes[index]!=null;
                                afficher();
                            });
                            bouton.Margin=new Thickness(0,0,6,5);
                            bouton.Padding=new Thickness(11,4,11,4);
                            bouton.ToolTip=!possible?"Un seul relevé, déjà sélectionné.":donnees[index].Etat??("Partie du "+donnees[index].Date);
                            ToolTipService.SetShowOnDisabled(bouton,true);
                            AutomationProperties.SetName(bouton,"Colonne "+nom+", version "+titres[index].Build+(actif?", sélectionnée":""));
                            liste.Children.Add(bouton);
                        }
                        var prev=precedentes[colonnes[ici]];
                        var bascule=ChoixVersion("Précédente",ancien[ici],prev!=null,()=>{
                            if(prev==null)return;
                            ancien[ici]=!ancien[ici];
                            if(colonnes[ici]==colonnes[autre])ancien[autre]=!ancien[ici];
                            afficher();
                        });
                        bascule.Margin=new Thickness(10,0,0,5);
                        bascule.ToolTip=prev==null?"Aucun bilan valide parmi les cinq dernières archives.":ancien[i]?"Revenir au dernier relevé.":"Partie du "+prev.Date;
                        ToolTipService.SetShowOnDisabled(bascule,true);
                        AutomationProperties.SetAutomationId(bascule,"c24-archive-"+nom);
                        liste.Children.Add(bascule);
                        contenu.Children.Add(liste);
                    }
                    contenu.Children.Add(Tableau24(partie(0),partie(1)));
                };
                afficher();
            };
            return card;
        }
    }
}
