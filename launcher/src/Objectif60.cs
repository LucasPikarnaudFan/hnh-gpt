// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Collections.Specialized;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media;

namespace Hnh {
    // « Objectif 60 » : de partie en partie, le launcher cherche les réglages les plus beaux qui tiennent 60 vraies images par seconde en solo.
    // Il lit la cadence de la dernière partie et change UNE chose au plus, jamais pendant le jeu : un réglage changé en jeu peut laisser la
    // carte lente jusqu’à la relance (mesuré le 29 déc. 2026). Il n’écrit que des lignes de settings.ini que F10 a déjà, et garde la valeur
    // d’avant de chacune. Une ligne que le joueur change lui-même lui revient : elle n’est plus touchée tant qu’il ne rechoisit pas un mode.
    static class Objectif60 {
        internal const string Eteint="",Auto="auto",Fluide="fluide",Beau="beau";
        static readonly CultureInfo Inv=CultureInfo.InvariantCulture;
        static string L(string fr,string en){return Langue.L(fr,en);}

        // ---------- Les crans ----------

        internal sealed class Cran {
            internal string Id,Fr,En;
            internal bool Jeu;          // allège le calcul du jeu ; sinon, la carte
            internal bool Revient;      // peut revenir seul quand il y a de la place
            internal string[][] Pose;   // clé, valeur
        }
        static Cran Un(string id,bool jeu,bool revient,string fr,string en,params string[] pose){
            return new Cran{Id=id,Jeu=jeu,Revient=revient,Fr=fr,En=en,Pose=pose.Select(p=>p.Split('=')).ToArray()};
        }
        // Du moins visible au plus visible. Temps de carte par image sur une RTX 5080 en 2K, parties du banc du 30 déc. 2026 : lumière indirecte
        // ultra, 4 ms ; reconstruction de rayons, 2,4 ms ; 1,6 ms par million de points calculés. Brume, herbe et ombres fines : aucun gain
        // au-dessus du bruit, elles n’ont donc pas de cran. Images ajoutées, passants et voitures : jamais mesurés seuls, déduits.
        // La limite de FPS ne compte que les vraies images : le moteur la donne à l’horloge du jeu, et une partie à 60 en ×4 montrait plus de
        // 150 images. « Auto » et « Beau » gardent des images ajoutées, en ×2 : l’écran reste fluide. « 60 vraies images » les coupe ; « fluidité
        // régulière », qui ne sert qu’à elles et coûte environ 4 % des vraies, part alors avec elles.
        internal static readonly Cran[] Crans={
            Un("limite",false,false,"limite de FPS à 60","FPS limit at 60","frame_rate=60"),
            Un("images",false,false,"images ajoutées coupées","extra frames off","frame_generation=off","hnh_smoothness=max fps"),
            Un("images-2x",false,false,"images ajoutées en ×2","extra frames at ×2","frame_generation=2x"),
            Un("lumiere",false,false,"lumière indirecte haute au lieu d’ultra","indirect light on high instead of ultra","global_illumination_quality=high"),
            Un("dlss-qualite",false,true,"finesse de l’image sur Qualité","picture detail on Quality","upscaler_mode=quality"),
            Un("rayons",false,true,"reconstruction de rayons coupée","ray reconstruction off","ray_reconstruction=off"),
            Un("dlss-equilibre",false,true,"finesse de l’image sur Équilibrée","picture detail on Balanced","upscaler_mode=balanced"),
            Un("dlss-performance",false,true,"finesse de l’image sur Performance","picture detail on Performance","upscaler_mode=performance"),
            Un("ville-75",true,true,"un quart de passants et de voitures en moins","a quarter fewer people and cars","crowd_density=75%","traffic_density=75%"),
            Un("ville-50",true,true,"moitié moins de passants et de voitures","half as many people and cars","crowd_density=50%","traffic_density=50%")
        };
        // Les bornes de chaque mode : ce qui n’y est pas ne sera jamais baissé.
        static readonly Dictionary<string,string[]> Modes=new Dictionary<string,string[]>(StringComparer.Ordinal){
            {Beau,new[]{"limite","images-2x","lumiere","dlss-qualite"}},
            {Auto,new[]{"limite","images-2x","lumiere","dlss-qualite","rayons","dlss-equilibre","ville-75"}},
            {Fluide,Crans.Select(c=>c.Id).Where(id=>id!="images-2x").ToArray()}
        };
        internal static Cran De(string id){return Crans.FirstOrDefault(c=>c.Id==id);}
        static readonly string[] Cles=Crans.SelectMany(c=>c.Pose.Select(p=>p[0])).Distinct().ToArray();
        static string Section(string cle){return cle=="global_illumination_quality"?"untested":"picture";}
        static readonly string[] Ville={"150%","125%","100%","85%","75%","65%","50%","40%","25%","10%","0%"};
        // Les valeurs de chaque ligne, de la plus loin à la plus près de 60, puis ce que vaut une ligne absente. Un cran ne revient jamais en
        // arrière sur une ligne, et ne touche pas à une valeur qu’il ne connaît pas.
        static readonly Dictionary<string,string[]> Ordre=new Dictionary<string,string[]>(StringComparer.Ordinal){
            {"frame_rate",new[]{"20","30","40","60"}},{"frame_generation",new[]{"4x","3x","2x","off"}},{"hnh_smoothness",new[]{"regular","max fps"}},
            {"global_illumination_quality",new[]{"ultra","high","medium","low"}},{"ray_reconstruction",new[]{"on","off"}},
            {"upscaler_mode",new[]{"native","ultra quality","quality","balanced","performance","ultra performance"}},
            {"crowd_density",Ville},{"traffic_density",Ville}
        };
        static readonly Dictionary<string,string> Absente=new Dictionary<string,string>(StringComparer.Ordinal){
            {"frame_rate","30"},{"frame_generation","off"},{"hnh_smoothness","max fps"},{"global_illumination_quality","medium"},{"ray_reconstruction","off"},
            {"upscaler_mode","performance"},{"crowd_density","100%"},{"traffic_density","100%"}
        };
        static bool PlusLeger(string cle,string de,string vers){
            int a=Array.IndexOf(Ordre[cle],de??Absente[cle]),b=Array.IndexOf(Ordre[cle],vers);
            return a>=0&&b>a;
        }

        // ---------- Ce qui est retenu d’une partie à l’autre ----------

        internal sealed class Etat {
            internal string Mode=Eteint,Depuis="",Partie="",Essai="",Geste="",Quoi="",Qui="";
            internal bool Depart;       // les réglages de départ sont posés
            internal int Bonnes;        // parties de suite où 60 a tenu
            internal double Fps,Bas,Ecran;
            internal readonly List<string> Poses=new List<string>();
            internal readonly HashSet<string> Rendus=new HashSet<string>(StringComparer.Ordinal);     // crans déjà rendus une fois : jamais deux
            internal readonly HashSet<string> Siens=new HashSet<string>(StringComparer.Ordinal);      // lignes changées par le joueur
            internal readonly Dictionary<string,string> Avant=new Dictionary<string,string>(StringComparer.Ordinal);   // rien : la ligne n’y était pas
            internal readonly Dictionary<string,string> Ecrit=new Dictionary<string,string>(StringComparer.Ordinal);
            internal readonly Dictionary<string,string> Passe=new Dictionary<string,string>(StringComparer.Ordinal);   // le temps d’une écriture : ce que ces lignes disaient juste avant

            // Un état illisible vaut « éteint » : dans le doute, le launcher ne touche à rien.
            internal static Etat Lire(string f){
                var e=new Etat();
                if(!File.Exists(f))return e;
                Gpt.Plain(f);
                if(new FileInfo(f).Length>8192)return e;
                foreach(string l in File.ReadAllLines(f,Encoding.UTF8)){
                    int i=l.IndexOf('=');
                    if(i<=0)continue;
                    string k=l.Substring(0,i),v=l.Substring(i+1);
                    double n;
                    if(k=="mode")e.Mode=v;else if(k=="depart")e.Depart=v=="1";else if(k=="depuis")e.Depuis=v;else if(k=="partie")e.Partie=v;
                    else if(k=="essai")e.Essai=v;else if(k=="geste")e.Geste=v;else if(k=="quoi")e.Quoi=v;else if(k=="qui")e.Qui=v;
                    else if(k=="bonnes")Int32.TryParse(v,NumberStyles.None,Inv,out e.Bonnes);
                    else if((k=="fps"||k=="bas"||k=="ecran")&&Double.TryParse(v,NumberStyles.Float,Inv,out n)&&n>0&&n<1000){if(k=="fps")e.Fps=n;else if(k=="bas")e.Bas=n;else e.Ecran=n;}
                    else if(k=="poses"||k=="rendus")foreach(string id in v.Split(',').Where(x=>De(x)!=null)){if(k=="rendus")e.Rendus.Add(id);else if(!e.Poses.Contains(id))e.Poses.Add(id);}
                    else if(k=="siens")foreach(string c in v.Split(',').Where(Cles.Contains))e.Siens.Add(c);
                    else if(k=="avant"||k=="ecrit"||k=="passe"){
                        int j=v.IndexOf('=');
                        string c=j<0?v:v.Substring(0,j);
                        if(Cles.Contains(c))(k=="avant"?e.Avant:k=="ecrit"?e.Ecrit:e.Passe)[c]=j<0?null:v.Substring(j+1);
                    }
                }
                if(e.Mode!=Eteint&&!Modes.ContainsKey(e.Mode)||e.Depart&&Cles.Any(c=>!e.Avant.ContainsKey(c)))return new Etat();
                if(De(e.Essai)==null)e.Essai="";
                return e;
            }
            internal byte[] Octets(){
                var l=new List<string>{"mode="+Mode,"depart="+(Depart?"1":"0"),"depuis="+Depuis,"partie="+Partie,"essai="+Essai,"bonnes="+Bonnes.ToString(Inv),
                    "geste="+Geste,"quoi="+Quoi,"qui="+Qui,"fps="+Fps.ToString("0.##",Inv),"bas="+Bas.ToString("0.##",Inv),"ecran="+Ecran.ToString("0.##",Inv),
                    "poses="+String.Join(",",Poses),"rendus="+String.Join(",",Rendus),"siens="+String.Join(",",Siens)};
                l.AddRange(Avant.Select(x=>"avant="+x.Key+(x.Value==null?"":"="+x.Value)));
                l.AddRange(Ecrit.Select(x=>"ecrit="+x.Key+"="+x.Value));
                l.AddRange(Passe.Select(x=>"passe="+x.Key+(x.Value==null?"":"="+x.Value)));
                return new UTF8Encoding(false).GetBytes(String.Join("\r\n",l)+"\r\n");
            }
            internal bool Dire(string geste,string quoi){Geste=geste;Quoi=quoi;return quoi.Length>0;}
        }

        // ---------- Lire une partie ----------

        internal sealed class Mesure {
            internal double Fps,Bas,Minutes,Carte,Calcul;   // « Bas » : 1 % bas. « Carte », « Calcul » : ms, médianes. 0 : pas connu
            internal double Ecran;                          // avec les images ajoutées ; 0 : pas connu
            internal string Qui="",QuiLent="";              // ce qui tient les images trop longues, puis les plus longues : « carte », « jeu »
        }
        struct Image {internal int Duree,Calcul,Carte;}
        const int Coupure=250000;       // µs : plus long, c’est un chargement ou une pause
        const int Trop=17200;           // µs : plus long, 60 n’est pas tenu
        // Le jeu tient l’image quand son tour suivant part aussitôt ; la carte, quand elle travaille presque tout du long (règle des parties du
        // 27 au 29 déc. 2026). Le reste (attentes, envoi) ne désigne personne.
        static string Tient(ICollection<Image> l){
            int jeu=l.Count(i=>i.Duree-i.Calcul<500),carte=l.Count(i=>i.Duree-i.Calcul>=500&&i.Carte>=.85*i.Duree);
            return l.Count==0||Math.Max(jeu,carte)*5<l.Count?"":jeu>=carte?"jeu":"carte";
        }
        static double Mediane(IEnumerable<int> v){var t=v.OrderBy(x=>x).ToArray();return t.Length==0?0:t[t.Length/2]/1000.0;}
        // latence.csv, une ligne par vraie image : même calcul que CadenceOnline1152, sans les menus ni les chargements.
        internal static Mesure DeLatence(TextReader r){
            string tete=r.ReadLine();
            if(tete==null)return null;
            var noms=tete.Trim('\uFEFF').Split(',');
            int im=Array.IndexOf(noms,"frame"),de=Array.IndexOf(noms,"sim_start_us"),ca=Array.IndexOf(noms,"simulation_us"),oc=Array.IndexOf(noms,"card_busy_us");
            if(im<0||de<0||ca<0||oc<0)return null;
            var l=new List<Image>();
            string s;
            long avant=-2,debut=0;
            int calcul=0,carte=0;
            while((s=r.ReadLine())!=null&&l.Count<1000000){
                long n,t;int c1,c2;
                var c=s.Length>512?new string[0]:s.Split(',');
                if(c.Length!=noms.Length||!Int64.TryParse(c[im],NumberStyles.None,Inv,out n)||!Int64.TryParse(c[de],NumberStyles.None,Inv,out t)||
                    !Int32.TryParse(c[ca],NumberStyles.None,Inv,out c1)||!Int32.TryParse(c[oc],NumberStyles.None,Inv,out c2)){avant=-2;continue;}
                long d=t-debut;
                if(n==avant+1&&d>0&&d<Coupure)l.Add(new Image{Duree=(int)d,Calcul=calcul,Carte=carte});
                avant=n;debut=t;calcul=c1;carte=c2;
            }
            if(l.Count<100)return null;
            // Un menu ou une carte plein écran demande trois à dix fois moins à la carte graphique que la ville, et tourne à 60 : il fausserait
            // la moyenne (partie du 30 déc. à 21 h 20 : 27 % des images).
            var occupee=l.Select(i=>i.Carte).OrderBy(x=>x).ToArray();
            double seuil=.35*occupee[occupee.Length*3/4],ville=occupee[occupee.Length*97/100];
            // Après une heure de pause, le menu fait plus des trois quarts des images : la ville se voit alors dans les plus chargées.
            if(.35*ville>=2.5*seuil)seuil=.35*ville;
            l=l.Where(i=>i.Carte>=seuil).ToList();
            var lentes=l.OrderByDescending(i=>i.Duree).Take((l.Count+99)/100).ToList();
            double total=l.Sum(i=>(double)i.Duree);
            return new Mesure{Fps=l.Count*1e6/total,Bas=lentes.Count*1e6/lentes.Sum(i=>(double)i.Duree),Minutes=total/6e7,
                Carte=Mediane(l.Select(i=>i.Carte)),Calcul=Mediane(l.Select(i=>i.Calcul)),
                Qui=Tient(l.Where(i=>i.Duree>Trop).ToList()),QuiLent=Tient(lentes)};
        }
        // Sans relevé par image : le journal, une valeur toutes les cinq secondes. Le 1 % bas et la limite n’y sont pas.
        internal static Mesure DeJournal(TextReader r){
            var v=Releve.DeJournal(r,null);
            return v==null||v.Fps.Length==0?null:new Mesure{Fps=v.Moyenne,Minutes=v.Fps.Length/12.0};
        }
        // Combien d’images l’écran montre pour une vraie : Streamline le dit au moteur, qui le note toutes les dix secondes. Le plus souvent vu vers
        // la fin du journal, car un menu n’en montre qu’une. 0 : rien de noté (images ajoutées par FSR, ou pas d’images ajoutées).
        static readonly System.Text.RegularExpressions.Regex Montree=new System.Text.RegularExpressions.Regex(@"DLSS frame generation: running status=0x0 presented_each=([1-6])\b");
        internal static int Montrees(string journal){
            bool coupe;
            if(!File.Exists(journal)||!DetectionLocale.Local(journal))return 0;
            return Montree.Matches(RapportPartie.Lire(journal,0,16<<20,out coupe)).Cast<System.Text.RegularExpressions.Match>()
                .GroupBy(x=>x.Groups[1].Value[0]-'0').OrderByDescending(g=>g.Count()).Select(g=>g.Key).FirstOrDefault();
        }
        static T Ouvrir<T>(string f,long plafond,Func<TextReader,T> lire) where T:class{
            if(!File.Exists(f)||new FileInfo(f).Length>plafond||!DetectionLocale.Local(f))return null;
            using(var flux=new FileStream(f,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete,65536,FileOptions.SequentialScan))
            using(var r=new StreamReader(flux,Encoding.UTF8))return lire(r);
        }

        // Une partie finie, telle que ce fichier en a besoin.
        internal sealed class Seance {
            internal string Nom;            // « 20261230-141159 » : son heure de départ
            internal string Reglages;       // la copie de settings.ini prise au départ
            internal Func<Mesure> Lire;
        }
        internal static Seance AvecMods(string dossier){
            return new Seance{Nom=Path.GetFileName(dossier).Substring(0,15),Reglages=Path.Combine(dossier,"avant",Vodka.Titre,"settings.ini"),
                Lire=()=>{
                    string journal=FinMods.CheminJournal(dossier);
                    var m=Ouvrir(Path.Combine(dossier,"latence.csv"),128L<<20,DeLatence)??Ouvrir(journal,256L<<20,DeJournal);
                    if(m!=null)m.Ecran=m.Fps*Montrees(journal);
                    return m;
                }};
        }
        internal static Seance SansMods(Partie p){
            // L’heure y est écrite sans les secondes : compter la fin de sa minute, sinon la partie semblerait partie avant son propre réglage.
            return p==null?null:new Seance{Nom=p.Date.ToString("yyyyMMdd-HHmm",Inv)+"59",Reglages=Path.Combine(p.Dossier,"settings-depart.ini"),
                Lire=()=>{
                    if(p.Fps>0)return new Mesure{Fps=p.Fps,Bas=p.Bas,Minutes=p.Minutes,Ecran=p.Affiches};
                    // Le bilan demande Python, que peu de PC ont : le journal, lui, est toujours là.
                    string journal=FinMods.CheminJournal(p.Dossier);
                    var m=Ouvrir(journal,256L<<20,DeJournal);
                    if(m!=null)m.Ecran=m.Fps*Montrees(journal);
                    return m;
                }};
        }

        // ---------- Décider ----------

        // En dessous de l’un, 60 n’est pas tenu ; il faut les deux autres pour dire qu’il l’est. Entre les deux, rien ne bouge. Le 1 % bas
        // des vraies parties vaut 0,6 à 0,8 fois leur moyenne : en demander plus viderait la ville pour des à-coups qui n’en viennent pas.
        internal const double TenuFps=58;
        const double RateFps=56,Ecart=6;
        static double RateBas(string mode){return mode==Fluide?42:36;}
        const int Assez=3;              // bonnes parties de suite avant de rendre un cran
        const double PlaceMs=12;        // la carte, ou le jeu, finit une image de 16,6 ms en moins que ça
        const double MinutesMin=4;

        // Un cran posé plus tard sur la même ligne le recouvre : le rendre seul ne changerait rien.
        static bool Cache(Etat e,string id){return e.Poses.Skip(e.Poses.IndexOf(id)+1).Any(x=>De(x).Pose[0][0]==De(id).Pose[0][0]);}
        // Une partie lue, un geste au plus. Vrai s’il faut changer les réglages. Chaque cran se pose, se rend une seule fois, puis se repose
        // pour de bon s’il le faut : la suite des changements a donc toujours une fin.
        internal static bool Juger(Etat e,Mesure m,Func<Cran,bool> possible){
            double bas=RateBas(e.Mode);
            bool lent=m.Fps<RateFps,rate=lent||m.Bas>0&&m.Bas<bas,tenu=m.Fps>=TenuFps&&(m.Bas<=0||m.Bas>=bas+Ecart);
            e.Fps=m.Fps;e.Bas=m.Bas;e.Ecran=m.Ecran;e.Qui=!rate?"":lent?m.Qui:m.QuiLent;
            Func<Cran,bool> aLaise=c=>{double ms=c.Jeu?m.Calcul:m.Carte;return ms>0&&ms<=PlaceMs;};
            if(rate){
                e.Bonnes=0;
                string essai=e.Essai;e.Essai="";
                if(essai.Length>0&&possible(De(essai))){e.Poses.Add(essai);return e.Dire("repris",essai);}
                var l=Modes[e.Mode].Select(De).Where(c=>!e.Poses.Contains(c.Id)&&possible(c)).ToList();
                // « 60 vraies images » : les images ajoutées d’abord, quoi qu’il arrive. Ensuite, comme partout, ce qui allège la vraie limite ;
                // baisser l’autre ne ferait rien gagner. Personne de désigné : ce qui finit déjà à l’aise n’y est pour rien (limite posée ailleurs, écran).
                var x=l.FirstOrDefault(c=>c.Id=="images")??l.FirstOrDefault(c=>e.Qui.Length==0?!aLaise(c):c.Jeu==(e.Qui=="jeu"));
                if(x==null)return e.Dire("plancher","");
                e.Poses.Add(x.Id);
                return e.Dire("baisse",x.Id);
            }
            if(!tenu){e.Bonnes=0;return e.Dire("attente","");}
            if(++e.Bonnes<Assez)return e.Dire("tenu","");
            e.Essai="";
            var y=Enumerable.Reverse(e.Poses).Select(De).FirstOrDefault(c=>c.Revient&&!Cache(e,c.Id)&&!e.Rendus.Contains(c.Id)&&aLaise(c));
            if(y==null)return e.Dire("tenu","");
            e.Poses.Remove(y.Id);e.Rendus.Add(y.Id);e.Essai=y.Id;e.Bonnes=0;
            return e.Dire("monte",y.Id);
        }

        // ---------- Les réglages ----------

        static string Lu(IniVodka ini,string cle){
            string v=ini.Valeur(cle);
            return String.IsNullOrEmpty(v)||v.Equals("default",StringComparison.OrdinalIgnoreCase)?null:v;
        }
        // Ce que le fichier doit dire : les lignes du joueur, allégées par les crans posés.
        static Dictionary<string,string> Voulu(Etat e){
            var v=new Dictionary<string,string>(e.Avant,StringComparer.Ordinal);
            foreach(string id in e.Poses)foreach(var l in De(id).Pose)if(PlusLeger(l[0],v[l[0]],l[1]))v[l[0]]=l[1];
            return v;
        }
        static bool Agrandit(IniVodka ini){string u=ini.Valeur("upscaler");return u=="dlss"||u=="fsr"||u=="xess";}
        // Le joueur a repris une ligne de ce cran : il est à lui en entier. La fluidité ne compte pas, elle ne fait que suivre les images ajoutées.
        static bool Repris(Etat e,Cran c){return c.Pose.Any(l=>l[0]!="hnh_smoothness"&&e.Siens.Contains(l[0]));}
        internal static bool Possible(Etat e,IniVodka ini,Cran c){
            var v=Voulu(e);
            return !Repris(e,c)&&c.Pose.Any(l=>!e.Siens.Contains(l[0])&&PlusLeger(l[0],v[l[0]],l[1])&&(l[0]!="upscaler_mode"||Agrandit(ini)));
        }
        // Le travail de la carte par image, sans rien promettre : 13,1 ms fixes, le reste des parties du banc du 30 déc. 2026 (RTX 5080, ville de
        // jour). Il retrouve leurs trois réglages à moins d’une milliseconde. Sert au départ seulement ; ensuite, seules les parties comptent.
        // Images ajoutées : environ 1 ms en ×2 et 3 ms en ×4, déduits de l’écart entre les parties et le banc, jamais mesurés seuls.
        static double MsAjoutees(string v){return v=="2x"?1:v=="3x"?2:v=="4x"?3:0;}
        internal static double Estime(Etat e,IniVodka ini,int indice){
            var v=Voulu(e);
            var t=System.Text.RegularExpressions.Regex.Match(ini.Valeur("resolution")??"",@"\A(\d{3,5})x(\d{3,5})\z");
            double points=t.Success?Double.Parse(t.Groups[1].Value,Inv)*Double.Parse(t.Groups[2].Value,Inv)/1e6:3.69;
            double[] parts={1,.77,.667,.58,.5,.333};
            int i=Array.IndexOf(Ordre["upscaler_mode"],v["upscaler_mode"]??"performance");
            double part=Agrandit(ini)&&i>=0?parts[i]:1;
            return (13.1+1.6*points*part*part+(v["ray_reconstruction"]=="on"?2.4:0)+(v["global_illumination_quality"]=="ultra"?4:0)+
                MsAjoutees(v["frame_generation"]))*100/Math.Max(10,indice);
        }
        // Une image à 60 par seconde dure 16,7 ms. Le départ vise cela, pas mieux : descendre plus bas pour une milliseconde seulement estimée
        // rendrait l’image floue pour rien (en 2K sur une RTX 5080, « Équilibrée » ne rend que 0,6 ms de plus que « Qualité »).
        const double DepartMs=16.9;
        // Les réglages de départ : les crans qui ne reviennent pas, presque invisibles, puis juste assez pour que la carte ait une chance.
        // « Fluide » commence au moins par la liste mesurée au banc. Passants et voitures ne partent jamais sans une partie qui le demande.
        // « source » : l’état du jeu sans mods, quand ses réglages viennent d’être recopiés ici ; nos valeurs y passeraient pour celles du joueur.
        internal static void Commencer(Etat e,IniVodka ini,int indice,Etat source=null){
            e.Depart=true;e.Avant.Clear();e.Ecrit.Clear();e.Poses.Clear();
            foreach(string k in Cles){
                string v=Lu(ini,k),x;
                e.Avant[k]=source!=null&&source.Ecrit.TryGetValue(k,out x)&&x==v?source.Avant[k]:v;
            }
            foreach(var c in Modes[e.Mode].Select(De).Where(c=>!c.Jeu)){
                bool toujours=!c.Revient||e.Mode==Fluide&&(c.Id=="dlss-qualite"||c.Id=="rayons");
                if(Possible(e,ini,c)&&(toujours||Estime(e,ini,indice)>DepartMs))e.Poses.Add(c.Id);
            }
            e.Dire("depart","");
        }
        // Une ligne qui n’a plus la valeur laissée est un choix du joueur (F10, page Image). Elle est à lui, et le reste de son cran est rendu.
        // Sauf si l’écriture a été coupée en route : la ligne dit encore ce qu’elle disait juste avant, elle est à nous et reste à écrire.
        internal static bool Rendre(Etat e,IniVodka ini){
            bool coupe=false;
            foreach(string k in Cles.Where(k=>!e.Siens.Contains(k))){
                string v,la=Lu(ini,k);
                if(la==(e.Ecrit.TryGetValue(k,out v)?v:e.Avant[k]))continue;
                if(e.Passe.TryGetValue(k,out v)&&v==la){coupe=true;continue;}
                e.Siens.Add(k);e.Ecrit.Remove(k);
            }
            e.Passe.Clear();
            return e.Poses.RemoveAll(id=>Repris(e,De(id)))>0||coupe;
        }
        static string Sans(string texte,ICollection<string> cles){
            return cles.Count==0?texte:String.Join("\n",texte.Split('\n').Where(l=>{int i=l.IndexOf('=');return i<0||!cles.Contains(l.Substring(0,i).Trim('\uFEFF',' ','\t'));}));
        }
        // L’état d’abord, avec ce que les lignes disaient, les réglages ensuite, puis l’état sans cela : coupé n’importe où, rien n’est perdu.
        internal static void Poser(string fichier,string etat,Etat e,IniVodka ini,string depuis){
            var v=Voulu(e);
            var oter=new List<string>();
            foreach(string k in Cles.Where(k=>!e.Siens.Contains(k))){
                string la=Lu(ini,k);
                if(v[k]!=la){e.Passe[k]=la;if(v[k]==null)oter.Add(k);else ini.Poser(k,v[k],Section(k));}
                if(v[k]==e.Avant[k])e.Ecrit.Remove(k);else e.Ecrit[k]=v[k];
            }
            byte[] ancien=File.Exists(etat)?File.ReadAllBytes(etat):null,neuf=new UTF8Encoding(false).GetBytes(Sans(ini.Texte(),oter));
            e.Depuis=depuis;
            Gpt.Atomic(etat,e.Octets());
            if(e.Passe.Count==0)return;     // aucune ligne à changer : le fichier reste tel quel
            try{
                Gpt.Atomic(fichier,neuf);
                if(!File.ReadAllBytes(fichier).SequenceEqual(neuf))throw new IOException(L("Les réglages d’image n’ont pas été gardés.","The graphics settings were not kept."));
            }catch{
                if(ancien!=null)Gpt.Atomic(etat,ancien);else File.Delete(etat);
                throw;
            }
            e.Passe.Clear();
            try{Gpt.Atomic(etat,e.Octets());}catch(IOException){}catch(UnauthorizedAccessException){}   // les réglages sont écrits : la prochaine lecture s’en contente
        }

        // ---------- Les deux moments : le clic, et le départ d’une partie ----------

        static string Maintenant {get{return DateTime.Now.ToString("yyyyMMdd-HHmmss",Inv);}}
        static int Indice(){
            try{var c=Dxgi.Lire();return c==null?60:ConfigPc.IndiceDe(c.Nom)??60;}
            catch(COMException){return 60;}
        }
        static string EtatDe(bool mods){return Path.Combine(Chemins.DonneesAppli,mods?"objectif60-mods.txt":"objectif60-solo.txt");}
        static IOException Illisibles(){return new IOException(L("Les réglages d’image sont illisibles.","The graphics settings cannot be read."));}
        static IniVodka Ouvert(string fichier){
            Gpt.Plain(fichier);
            var ini=new IniVodka(fichier);
            if(!ini.Existe||ini.Erreur.Length>0)throw Illisibles();
            return ini;
        }
        // Un nouveau mode repart toujours des réglages du joueur, pas de ceux du mode d’avant.
        internal static void Changer(string fichier,string etat,string mode,Func<int> indice,string depuis){
            var e=Etat.Lire(etat);
            if(File.Exists(fichier)&&e.Depart){
                var ini=Ouvert(fichier);
                Rendre(e,ini);e.Poses.Clear();
                Poser(fichier,etat,e,ini,depuis);
            }
            e=new Etat{Mode=mode};
            if(mode==Eteint){if(File.Exists(etat))File.Delete(etat);return;}
            if(!File.Exists(fichier)){Gpt.Atomic(etat,e.Octets());return;}      // la première partie avec mods posera le départ
            Partir(fichier,etat,e,indice,depuis);
        }
        static void Partir(string fichier,string etat,Etat e,Func<int> indice,string depuis,Etat source=null){
            var ini=Ouvert(fichier);
            byte[] tel=File.ReadAllBytes(fichier);
            // Le moteur ne lit que l’UTF-8 : réécrire un autre texte abîmerait ce que le joueur y a mis.
            try{if(new UTF8Encoding(false,true).GetString(tel).IndexOf('\0')>=0)throw Illisibles();}catch(DecoderFallbackException){throw Illisibles();}
            // Une copie du fichier entier, à côté de l’état : de quoi tout remettre à la main.
            Gpt.Atomic(Path.ChangeExtension(etat,".avant.ini"),tel);
            Commencer(e,ini,indice(),source);
            Poser(fichier,etat,e,ini,depuis);
        }
        internal static void Suivre(string fichier,string etat,Seance s,bool remplace,Func<int> indice,string depuis,Etat source=null){
            var e=Etat.Lire(etat);
            if(e.Mode==Eteint||!File.Exists(fichier))return;
            // « Repartir de ma vraie partie » a remis d’autres réglages : tout recommence, avec eux.
            if(!e.Depart||remplace){Partir(fichier,etat,new Etat{Mode=e.Mode,Partie=e.Partie},indice,depuis,source);return;}
            var ini=Ouvert(fichier);
            bool change=Rendre(e,ini);
            // L’horloge a pu reculer : une date du futur ferait ignorer toutes les parties jusque-là.
            if(String.CompareOrdinal(e.Depuis,depuis)>0)e.Depuis="";
            if(String.CompareOrdinal(e.Partie,depuis)>0)e.Partie="";
            if(s!=null&&String.CompareOrdinal(s.Nom,e.Partie)>0&&String.CompareOrdinal(s.Nom,e.Depuis)>=0&&String.CompareOrdinal(s.Nom,depuis)<=0){
                e.Partie=s.Nom;
                Mesure m=null;
                string limite=Lu(ini,"frame_rate");
                if(limite!=null&&limite!="60")e.Dire("plafond","");
                // Changer un réglage en jeu mélange deux cadences, et peut laisser la carte lente : cette partie ne dit rien. Le moteur ne
                // réécrit ce fichier que pour un choix fait dans F10.
                else if(File.Exists(s.Reglages)&&!File.ReadAllBytes(s.Reglages).SequenceEqual(File.ReadAllBytes(fichier)))e.Dire("melange","");
                else if((m=s.Lire())==null||m.Minutes<MinutesMin)e.Dire("courte","");
                else change|=Juger(e,m,c=>Possible(e,ini,c));
                Journal.Info(String.Format(Inv,"Objectif 60 ({0}) : partie {1}, {2} {3} ; {4:0.0} vraies images/s, 1 % bas {5:0.0}, limite {6}",
                    e.Mode,s.Nom,e.Geste,e.Quoi,m==null?0:m.Fps,m==null?0:m.Bas,e.Qui.Length==0?"?":e.Qui));
            }
            if(change)Poser(fichier,etat,e,ini,depuis);else Gpt.Atomic(etat,e.Octets());
        }
        // Appelé par le processus de la partie, sous le verrou de session, le jeu fermé. Rien ici n’empêche une partie de démarrer.
        internal static void AvantPartie(string fichier,bool mods,string logs,bool remplace){
            try{
                if(Etat.Lire(EtatDe(mods)).Mode==Eteint)return;
                Seance s;
                if(mods){string d=ModsGpt.Parties(12).FirstOrDefault(x=>!OnlinePartie.Est(x)&&String.CompareOrdinal(Path.GetFileName(x),Maintenant)<0);s=d==null?null:AvecMods(d);}
                else s=SansMods(Partie.Lire(logs,false)??Partie.Historique(logs,1).FirstOrDefault());
                Suivre(fichier,EtatDe(mods),s,remplace,Indice,Maintenant,mods?Etat.Lire(EtatDe(false)):null);
            }catch(Exception x){Journal.Erreur("Objectif 60",x);}
        }
        // Le relevé d’une ligne par vraie image, comme en ligne : sans lui, ni 1 % bas ni limite.
        internal static void Mesurer(StringDictionary env,string partie){
            env["LARP_HNH_LATENCE"]="1";
            env["LARP_HNH_LATENCE_CSV"]=Path.Combine(partie,"latence.csv");
            // Ce relevé réveille aussi « Tenir la cadence » de F10, éteint d’office. S’il est allumé, qu’il ne touche pas à la distance
            // d’affichage : chaque pas coûte environ six images de 52 à 75 ms (mesuré le 28 déc. 2026). Restent les passants et les voitures.
            env["LARP_HNH_REGULATEUR_BORNES"]="foule:50-100,trafic:50-100,dessin:100-100";
        }
        internal static void Choisir(PaquetVodka p,string mode){
            bool seul;
            using(var gate=new Mutex(true,"HNH-GPT-session",out seul)){
                if(!seul||LancementVodka.VodkaTourne())throw new IOException(L("Quitte la partie avant de changer l’image.","Quit the game before changing the graphics."));
                // (« p » peut être le paquet avec les réglages des mods : le fichier de la partie normale se nomme donc ici.)
                Changer(Path.Combine(p.Data,"settings.ini"),EtatDe(false),mode,Indice,Maintenant);
                // Même sans le jeu avec mods : sa première partie recopiera ces réglages-ci, déjà allégés, et devra pouvoir les rendre.
                Changer(ImageAvecMods.Ini,EtatDe(true),mode,Indice,Maintenant);
                if(mode!=Eteint)Repondre("oui");
            }
        }

        // L’accueil propose « Auto » une fois. Une réponse, ou un mode choisi sur la page Image, et la question ne revient plus.
        static string Reponse {get{return Path.Combine(Chemins.DonneesAppli,"objectif60-propose.txt");}}
        internal static void Repondre(string quoi){Gpt.Atomic(Reponse,Encoding.ASCII.GetBytes(quoi));}
        internal static bool AProposer {get{
            try{return !File.Exists(Reponse)&&Etat.Lire(EtatDe(true)).Mode==Eteint&&Etat.Lire(EtatDe(false)).Mode==Eteint;}
            catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }}

        // ---------- Ce que le joueur lit ----------

        // La partie la plus récente des deux, avec ou sans les mods. Celle qui n’a pas encore ses réglages de départ n’a rien à dire.
        internal static Etat Vu {get{
            try{var a=Etat.Lire(EtatDe(true));var b=Etat.Lire(EtatDe(false));return a.Mode==Eteint||!a.Depart&&b.Depart||String.CompareOrdinal(b.Partie,a.Partie)>0?b:a;}
            catch(IOException){return new Etat();}catch(UnauthorizedAccessException){return new Etat();}
        }}
        internal static string But(string mode){
            return mode==Auto?L("Entre deux parties, le launcher règle l’image pour approcher 60 vraies images par seconde. Les images ajoutées restent, en ×2 au plus : l’écran reste fluide.","Between sessions, the launcher tunes the picture to get close to 60 real frames per second. The extra frames stay, at ×2 at most, so the screen stays smooth."):
                mode==Fluide?L("Les vraies images d’abord : les images ajoutées sont coupées, l’image baisse autant qu’il faut, et la ville se vide un peu si c’est elle qui ralentit.","Real frames first: the extra frames are off, the picture drops as far as needed, and the city gets a little emptier if it is the one slowing things down."):
                mode==Beau?L("L’image d’abord : seuls baissent les images ajoutées, en ×2 au plus, et ce qui se voit le moins.","Looks first: only the extra frames, at ×2 at most, and the least visible settings are lowered."):
                L("Éteint : tes réglages d’image restent tels quels.","Off: your graphics settings stay as they are.");
        }
        // Ce qui est baissé en ce moment.
        static string EnPlace(Etat e){return String.Join(", ",e.Poses.Where(id=>!Cache(e,id)).Select(De).Select(c=>L(c.Fr,c.En)));}
        internal static string Phrase(Etat e){
            var t=new List<string>{But(e.Mode)};
            if(e.Mode==Eteint)return t[0];
            var c=De(e.Quoi);
            string quoi=c==null?"":L(c.Fr,c.En), g=e.Geste;
            bool lue=e.Fps>0&&(g=="baisse"||g=="repris"||g=="monte"||g=="tenu"||g=="attente"||g=="plancher");
            // Les deux chiffres quand la carte ajoute des images : celui de l’écran est calculé, d’où « environ ».
            if(lue)t.Add(L("Dernière partie lue : ","Last session read: ")+e.Fps.ToString("0",Langue.Culture)+L(" vraies images par seconde en moyenne"," real frames per second on average")+
                (e.Ecran>1.5*e.Fps?L(", environ ",", about ")+e.Ecran.ToString("0",Langue.Culture)+L(" à l’écran"," on screen"):"")+
                (e.Bas>0?L(" ; dans les pires moments, ","; at the worst moments, ")+e.Bas.ToString("0",Langue.Culture)+L(" vraies"," real ones"):"")+".");
            if(lue&&e.Qui=="carte")t.Add(L("La carte graphique était la limite.","The graphics card was the limit."));
            if(lue&&e.Qui=="jeu")t.Add(L("Le calcul du jeu était la limite, pas l’image.","The game’s own work was the limit, not the picture."));
            t.Add(g=="baisse"?L("Changé pour la suivante : ","Changed for the next one: ")+quoi+".":
                g=="repris"?L("La qualité rendue ne tenait pas, c’est remis pour de bon : ","The quality given back did not hold, so this is back for good: ")+quoi+".":
                g=="monte"?L("Il restait de la place : un peu de qualité est revenu.","There was room to spare: some quality is back."):
                g=="tenu"?L("La moyenne est à 60 vraies images, ou presque : rien ne change.","The average is at 60 real frames, or nearly: nothing changes."):
                g=="attente"?L("C’est tout près de 60 vraies images, rien ne change.","It is very close to 60 real frames, nothing changes."):
                g=="plafond"?L("Ta limite de FPS est sous 60 : ce mode ne peut rien faire tant qu’elle y reste.","Your FPS limit is below 60: this mode can do nothing while it stays there."):
                g=="plancher"?L("Ce mode n’a plus rien à baisser qui aiderait.","This mode has nothing left to lower that would help."):
                g=="courte"?L("La dernière partie était trop courte pour être lue.","The last session was too short to read."):
                g=="melange"?L("Des réglages ont changé depuis le début de la dernière partie : elle ne compte pas.","Settings changed since the last session started: it does not count."):
                L("La prochaine partie sera la première lue.","Your next session will be the first one read."));
            if(e.Poses.Count>0&&g!="baisse"&&g!="repris")t.Add(L("En place : ","In place: ")+EnPlace(e)+".");
            if(g=="depart"&&e.Poses.Contains("images"))t.Add(L("Le compteur du jeu montrera moins d’images qu’avant : seules les vraies restent.","The in-game counter will show fewer frames than before: only the real ones remain."));
            if(g=="depart"&&e.Poses.Contains("images-2x"))t.Add(L("Le compteur du jeu montrera moins d’images qu’avant : la carte n’en ajoute plus qu’une entre deux vraies.","The in-game counter will show fewer frames than before: the card now adds only one between two real ones."));
            if(e.Siens.Count>0)t.Add(L("Ce que tu as changé toi-même n’est pas touché.","What you changed yourself is left alone."));
            return String.Join(" ",t);
        }
    }

    sealed partial class VuePrincipale {
        // Page Image, au-dessus de « Style ».
        FrameworkElement CarteObjectif60(PaquetVodka p,bool libre){
            var e=Objectif60.Vu;
            Func<string,string,string,Position> un=(id,nom,message)=>Pos24("objectif-"+(id.Length==0?"non":id),nom,e.Mode==id,libre,()=>GesteR4(()=>Objectif60.Choisir(p,id),message),Objectif60.But(id));
            return Ui.Carte(Ui.Section(L("Objectif 60","Target 60")),Lignes24(
                Choix24("objectif60",L("Vraies images par seconde","Real frames per second"),Objectif60.Phrase(e),
                    un(Objectif60.Eteint,L("Éteint","Off"),L("Tes réglages sont revenus.","Your own settings are back.")),
                    un(Objectif60.Auto,L("Auto (conseillé)","Auto (advised)"),PourLaProchaine),
                    un(Objectif60.Beau,L("Beau","Looks"),PourLaProchaine),
                    un(Objectif60.Fluide,L("60 vraies images","60 real frames"),PourLaProchaine))));
        }
        // L’accueil, sous le titre, une seule fois : « Auto » dormait dans la page Image. Un avis passe devant ; un PC qui tient déjà 60 vraies
        // images en solo n’est pas dérangé. Rien ne change sans le clic.
        FrameworkElement Bande60(Partie derniere,int niveau,bool libre){
            if(!EnEssai||selection!=MoteurTest.V1943R4||derniere!=null&&!derniere.EnLigne&&derniere.Fps>=Objectif60.TenuFps||!Objectif60.AProposer)return null;
            var p=PaquetChoisi;
            var pile=new StackPanel();
            var d=new DockPanel{LastChildFill=true};
            var i=Ui.Icone("Accent",20);i.VerticalAlignment=VerticalAlignment.Top;i.Margin=new Thickness(0,1,11,0);
            DockPanel.SetDock(i,Dock.Left);d.Children.Add(i);
            string prix=L("« Auto » baisse un peu l’image quand il le faut.","“Auto” lowers the picture a little when needed.");
            string aide=prix+L(" Tes réglages reviennent en un clic dans « Image »."," Your settings come back in one click under “Graphics”.");
            var dit=Ui.Pile(Ui.Txt(L("Plus de vraies images par seconde en solo ?","More real frames per second in solo?"),14.5,"Texte",true));
            // (Ce qu’il accepte se lit à toutes les tailles ; sur une petite fenêtre, le reste passe sous la souris.)
            dit.Children.Add(Ui.Txt(niveau<2?aide:prix,13,"Doux").Marge(0,niveau<2?2:0,0,0));
            d.Children.Add(dit);pile.Children.Add(d);
            var oui=Button24("objectif60-oui",L("Oui, mode Auto","Yes, Auto mode"),false,libre,()=>GesteR4(()=>Objectif60.Choisir(p,Objectif60.Auto),L("Mode Auto pour la prochaine partie. Il se change dans « Image ».","Auto mode for your next session. You can change it under “Graphics”.")),aide);
            var non=Button24("objectif60-garder",L("Garder mes réglages","Keep my settings"),false,libre,()=>GesteR4(()=>Objectif60.Repondre("non"),L("Rien ne change. « Auto » reste dans « Image ».","Nothing changes. “Auto” stays under “Graphics”.")));
            var suite=Ui.Rangee(oui,non);
            foreach(var b in new[]{oui,non}){b.MinHeight=31;b.FontSize=13.5;b.Padding=new Thickness(13,2,13,4);b.Margin=new Thickness(0,0,8,0);}
            pile.Children.Add(suite.Marge(niveau<2?31:0,8,0,0));
            var bande=new Border{Background=new SolidColorBrush(Color.FromArgb(30,143,203,255)),BorderBrush=new SolidColorBrush(Color.FromArgb(110,143,203,255)),BorderThickness=new Thickness(1),
                CornerRadius=new CornerRadius(20),Padding=new Thickness(14,10,12,10),Child=pile};
            AutomationProperties.SetAutomationId(bande,"objectif60-propose");
            return bande;
        }
    }
}
