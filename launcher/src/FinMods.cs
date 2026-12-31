// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Threading;

namespace Hnh {
    // La fin d’une partie avec mods, relue dans ce que le jeu et son script écrivent déjà. Deux lectures : la fin du journal, tout de suite,
    // dit si elle s’est mal terminée ; le journal entier (jusqu’à 80 Mo) est compté une seule fois, hors du fil de la fenêtre, et le compte
    // va à côté de lui dans session.ini et bilan.ini, comme pour les parties normales.
    sealed class FinMods {
        internal enum Sorte {Normale,Carte,Memoire,Jeu,Inconnue}
        internal string Dossier;
        internal Sorte Quoi;
        internal DateTime Heure;
        internal long? Code;        // celui que le script a noté ; rien s’il a été coupé
        static string L(string fr,string en){return Langue.L(fr,en);}
        const int Queue=1<<18;
        const long Plafond=256L<<20;
        const RegexOptions Sans=RegexOptions.IgnoreCase|RegexOptions.CultureInvariant;
        static readonly Regex PanneCarte=new Regex(@"0x887A00(05|06|07|20)|device removed|host GPU failure|minidump written for a device",Sans);
        static readonly Regex PanneMemoire=new Regex(@"memory allocation of \d+ bytes failed|out of memory|0x8007000E",Sans);
        static readonly Regex PanneJeu=new Regex(@"panicked at|unhandled exception 0x|minidump written for a",Sans);
        // Ces mots ne comptent que sur une ligne d’erreur : le reste du journal parle aussi de mémoire et de carte.
        static readonly Regex Ligne=new Regex(@"^(\S+Z\s+ERROR |larp: |HNH build: |thread '|memory allocation of )",RegexOptions.CultureInvariant);
        const string FinPropre="title: ending";

        internal static string CheminJournal(string dossier){
            string erreurs=Path.Combine(dossier,"play.log.err");
            var f=new FileInfo(erreurs);
            return f.Exists&&f.Length>0?erreurs:Path.Combine(dossier,"play.log");
        }
        // Un dossier sans journal n’est pas une partie : le script l’a préparé, puis le jeu n’a pas démarré.
        internal static bool Jouee(string dossier){
            var f=new FileInfo(CheminJournal(dossier));
            return f.Exists&&f.Length>0;
        }
        // « 2026-12-29T01:39:33.296992Z … » : l’heure d’ici, ou rien.
        internal static DateTime? Date(string ligne){
            DateTime d;
            return ligne!=null&&ligne.Length>19&&ligne[4]=='-'&&ligne[10]=='T'&&DateTime.TryParseExact(ligne.Substring(0,19),"yyyy-MM-dd'T'HH:mm:ss",CultureInfo.InvariantCulture,
                DateTimeStyles.AssumeUniversal|DateTimeStyles.AdjustToUniversal,out d)?d.ToLocalTime():(DateTime?)null;
        }
        // Le script écrit « fin, code N ; journaux dans <dossier> » dans ce que le launcher garde de chaque lancement.
        internal static long? CodeDe(string dossier){
            try{
                string code=Path.Combine(dossier,"sortie.txt");
                long valeur;
                if(File.Exists(code)&&DetectionLocale.Local(code)&&new FileInfo(code).Length<=16&&
                    Int64.TryParse(File.ReadAllText(code),NumberStyles.Integer,CultureInfo.InvariantCulture,out valeur))return valeur;
                string la=Path.Combine(Chemins.DonneesAppli,"parties"), nom=Path.GetFileName(dossier);
                if(!Directory.Exists(la))return null;
                var debut=Copies.Date(dossier);
                foreach(string f in Directory.EnumerateFiles(la,"*-partie-mods.txt").OrderByDescending(x=>Path.GetFileName(x),StringComparer.Ordinal).Take(60)){
                    var d=Copies.Date(f);
                    if(d>debut||d<debut.AddMinutes(-15)||new FileInfo(f).Length>1<<20)continue;
                    var m=Regex.Match(File.ReadAllText(f,Encoding.UTF8),@"^fin, code (-?\d{1,11}) ; journaux dans [^\r\n]*\\"+Regex.Escape(nom)+@"\s*$",RegexOptions.Multiline|RegexOptions.CultureInvariant);
                    if(m.Success)return Int64.Parse(m.Groups[1].Value,CultureInfo.InvariantCulture);
                }
            }catch(IOException){}catch(UnauthorizedAccessException){}
            return null;
        }
        static Sorte DeCode(long code){
            uint c=unchecked((uint)code);
            return c==0?Sorte.Normale:c==0x887A0005||c==0x887A0006||c==0x887A0007||c==0x887A0020?Sorte.Carte:c==0xC0000017||c==0xC000012D||c==0x8007000E?Sorte.Memoire:
                c>=0xC0000000&&c!=0xC000013A||c==0x80000003||c==101?Sorte.Jeu:Sorte.Inconnue;
        }
        // Ce que dit la fin du journal. Une fin propre écrite après une erreur l’emporte. Rien si rien n’est dit.
        internal static Sorte? DeTexte(string fin,out DateTime? heure){
            Sorte? quoi=null;heure=null;
            DateTime? la=null;
            foreach(string brute in fin.Split('\n')){
                string l=brute.TrimEnd('\r');
                la=Date(l)??la;
                if(l.IndexOf(FinPropre,StringComparison.Ordinal)>=0){quoi=Sorte.Normale;heure=la;continue;}
                if(!Ligne.IsMatch(l))continue;
                var s=PanneCarte.IsMatch(l)?Sorte.Carte:PanneMemoire.IsMatch(l)?Sorte.Memoire:PanneJeu.IsMatch(l)?Sorte.Jeu:(Sorte?)null;
                // La première cause d’une même chute est la bonne : la suite n’en est que la conséquence.
                if(s!=null&&(quoi==null||quoi==Sorte.Normale)){quoi=s;heure=la;}
            }
            if(heure==null)heure=la;
            return quoi;
        }
        // Relue par la fenêtre et par le fil qui compte : la marque et la réponse se posent ensemble, d’un coup.
        static Tuple<string,FinMods> garde=Tuple.Create("",(FinMods)null);
        // Rien si la fin n’est écrite nulle part (PC éteint d’un coup, par exemple) : le launcher n’invente pas de panne.
        internal static FinMods Lire(string dossier){
            if(dossier==null)return null;
            try{
                string f=CheminJournal(dossier);
                var i=new FileInfo(f);
                string marque=dossier+"|"+(i.Exists?i.Length+"|"+i.LastWriteTimeUtc.Ticks:"");
                var g=garde;
                if(marque==g.Item1)return g.Item2;
                bool coupe;
                DateTime? heure=null;
                var dit=i.Exists?DeTexte(RapportPartie.Lire(f,0,Queue,out coupe),out heure):null;
                var code=CodeDe(dossier);
                FinMods r=null;
                if(code!=null||dit!=null){
                    var s=code!=null?DeCode(code.Value):dit.Value;
                    // Un code qui ne dit pas pourquoi : le journal le sait peut-être.
                    if(code!=null&&code!=0&&(s==Sorte.Jeu||s==Sorte.Inconnue)&&dit!=null&&dit!=Sorte.Normale)s=dit.Value;
                    r=new FinMods{Dossier=dossier,Quoi=s,Code=code,Heure=heure??(i.Exists?i.LastWriteTime:Copies.Date(dossier))};
                }
                garde=Tuple.Create(marque,r);
                return r;
            }catch(IOException){return null;}catch(UnauthorizedAccessException){return null;}
        }
        // « à 2 h 39 », ou « hier à 2 h 39 », « le 28 décembre à 2 h 39 ».
        internal static string A(DateTime t){
            string h=Langue.L("à "+t.Hour+" h "+t.Minute.ToString("00"),"at "+t.ToString("H:mm",CultureInfo.InvariantCulture));
            int j=(DateTime.Today-t.Date).Days;
            return j<=0?h:j==1?Langue.L("hier "+h,"yesterday "+h):Langue.L("le "+t.ToString("d MMMM",Langue.Culture)+" "+h,"on "+t.ToString("d MMMM",Langue.Culture)+" "+h);
        }
        internal string Phrase {get{
            string a=A(Heure);
            return Quoi==Sorte.Carte?L("La carte graphique a cessé de répondre "+a+".","The graphics card stopped responding "+a+"."):
                Quoi==Sorte.Memoire?L("Le PC n’avait plus assez de mémoire "+a+".","The PC ran out of memory "+a+"."):
                Quoi==Sorte.Jeu?L("Le jeu a rencontré une erreur "+a+" et s’est fermé.","The game hit an error "+a+" and closed."):
                Quoi==Sorte.Inconnue?L("Le jeu s’est arrêté d’un coup "+a+", sans dire pourquoi.","The game stopped suddenly "+a+", without saying why."):"";
        }}
        internal string Conseil {get{
            return Quoi==Sorte.Carte?L("Si ça recommence, redémarre le PC avant de rejouer.","If it happens again, restart the PC before playing."):
                Quoi==Sorte.Memoire?L("Ferme les autres programmes avant de rejouer.","Close the other programs before playing again."):
                L("Si ça recommence, décoche la dernière chose que tu as cochée dans « Mods ».","If it happens again, untick the last thing you ticked in “Mods”.");
        }}

        // ---------- Le compte de toute la partie ----------

        internal sealed class Compte {
            internal double Fps,Bas,Minutes;
            internal int Gels,Tranches;
        }
        static bool Nombre(string l,int de,int a,out double n){n=0;return a>de&&Double.TryParse(l.Substring(de,a-de),NumberStyles.Float,CultureInfo.InvariantCulture,out n);}
        static bool Apres(string l,string mot,out double n){
            n=0;
            int i=l.IndexOf(mot,StringComparison.Ordinal);
            if(i<0)return false;
            int de=i+mot.Length,a=l.IndexOf(' ',de);
            return Nombre(l,de,a<0?l.Length:a,out n);
        }
        // Le jeu écrit ses FPS toutes les cinq secondes, et une ligne par image très lente. Moins de 1000 dessins : un menu ou un chargement.
        internal static Compte Compter(TextReader r){
            var fps=new List<double>();
            string premier=null,dernier=null,l;
            int gels=0;
            while((l=r.ReadLine())!=null){
                if(l.Length<40||l[4]!='-'||l[10]!='T')continue;
                if(premier==null)premier=l;
                dernier=l;
                double n,dessins;
                int i=l.IndexOf(" fps, ",StringComparison.Ordinal);
                if(i>0){
                    int de=l.LastIndexOf(' ',i-1)+1,d=l.IndexOf(" draws/frame",i,StringComparison.Ordinal);
                    if(d>0&&Nombre(l,de,i,out n)&&Nombre(l,l.LastIndexOf(' ',d-1)+1,d,out dessins)&&dessins>=1000&&n>0)fps.Add(n);
                }else if(l.IndexOf("hitch: frame interval",StringComparison.Ordinal)>0&&Apres(l," dt_ms=",out n)&&n>=100&&Apres(l," draws=",out dessins)&&dessins>=1000)gels++;
            }
            var c=new Compte{Gels=gels,Tranches=fps.Count};
            var a=Date(premier);var z=Date(dernier);
            if(a!=null&&z!=null&&z>a)c.Minutes=(z.Value-a.Value).TotalMinutes;
            if(fps.Count>0){
                c.Fps=fps.Average();
                // Les pires moments : la moyenne des cinq pour cent de tranches les plus lentes.
                c.Bas=fps.OrderBy(x=>x).Take(Math.Max(1,fps.Count/20)).Average();
            }
            return c;
        }
        internal static bool Comptee(string dossier){return File.Exists(Path.Combine(dossier,"session.ini"));}
        // Jamais dans le fil de la fenêtre. Une seule fois par partie ; un journal absent ou illisible : rien n’est écrit.
        internal static void Noter(string dossier){
            if(Comptee(dossier))return;
            try{
                // Le moteur écrit son journal dans play.log.err depuis le 30 déc. 2026 ; play.log ne garde que quelques lignes, sans aucune cadence.
                string f=CheminJournal(dossier);
                if(!File.Exists(f))return;
                Compte c;
                using(var s=new FileStream(f,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete,1<<20,FileOptions.SequentialScan)){
                    if(s.Length>Plafond)s.Seek(s.Length-Plafond,SeekOrigin.Begin);
                    using(var r=new StreamReader(s,Encoding.ASCII,false,1<<16))c=Compter(r);
                }
                var fin=Lire(dossier);
                Func<double,string> n=x=>x>0?x.ToString("0.00",CultureInfo.InvariantCulture):"";
                // « ? » : personne n’a noté comment elle s’est finie.
                string code=fin==null?"?":fin.Code!=null?fin.Code.Value.ToString(CultureInfo.InvariantCulture):fin.Quoi==Sorte.Normale?"0":"1";
                Gpt.Atomic(Path.Combine(dossier,"bilan.ini"),Encoding.ASCII.GetBytes("fps="+n(c.Fps)+"\r\nbas="+n(c.Bas)+"\r\nminutes="+n(c.Minutes)+"\r\ngels100="+c.Gels.ToString(CultureInfo.InvariantCulture)+"\r\n"));
                Gpt.Atomic(Path.Combine(dossier,"session.ini"),Encoding.ASCII.GetBytes("date="+Copies.Date(dossier).ToString("dd/MM/yyyy HH:mm:ss",CultureInfo.InvariantCulture)+"\r\ncode="+code+"\r\n"));
            }catch(IOException e){Hnh.Journal.Erreur("Résumé d’une partie avec mods",e);}catch(UnauthorizedAccessException e){Hnh.Journal.Erreur("Résumé d’une partie avec mods",e);}
        }
        // La dernière que le joueur a déjà vue : sa carte ne revient pas.
        static string Vues {get{return Path.Combine(ModsGpt.Dossier,"vu.txt");}}
        internal static bool Vue(string dossier){
            try{return File.Exists(Vues)&&new FileInfo(Vues).Length<200&&File.ReadAllText(Vues).Trim()==Path.GetFileName(dossier);}catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }
        internal static void Voir(string dossier){Gpt.Atomic(Vues,Encoding.ASCII.GetBytes(Path.GetFileName(dossier)));}
    }
    sealed partial class VuePrincipale {
        bool relecture;
        // Une seule fois chacune : un journal qui ne se lit pas ne doit pas refaire la page sans fin.
        readonly HashSet<string> tentees=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        readonly List<Action> apresCompte=new List<Action>();
        // Compte les parties avec mods qui ne le sont pas encore, une fois le jeu fermé, puis refait la page si elle les montre.
        void RelireMods(Action apres=null){
            if(E.JeuLance||LancementVodka.VodkaTourne())return;
            if(relecture){if(apres!=null)apresCompte.Add(apres);return;}
            var a=ModsGpt.Parties(12).Where(d=>!FinMods.Comptee(d)&&!tentees.Contains(d)).ToList();
            if(a.Count==0){if(apres!=null)apres();return;}
            relecture=true;tentees.UnionWith(a);
            if(apres!=null)apresCompte.Add(apres);
            var fil=Dispatcher.CurrentDispatcher;
            var t=new Thread(()=>{
                try{foreach(string d in a)FinMods.Noter(d);}
                finally{fil.BeginInvoke(new Action(()=>{
                    relecture=false;
                    var suites=apresCompte.ToList();apresCompte.Clear();
                    foreach(var s in suites)s();
                    if((Page==0||Page==2)&&question==null&&E.Charge)Rafraichir();
                }));}
            }){IsBackground=true,Priority=ThreadPriority.BelowNormal,Name="journaux des mods"};
            t.Start();
        }
        // La dernière partie avec mods, si c’est elle la plus récente.
        string DerniereAvecMods(Partie ici){
            string mods=EnEssai&&selection==MoteurTest.V1943R4?ModsGpt.Derniere:null;
            return mods==null||ici!=null&&Copies.Date(mods)<=ici.Date?null:mods;
        }
        // Elle s’est mal finie : ce qui s’est passé, que rien n’est perdu, et comment repartir. Une fin normale ne montre rien.
        Avis AvisFinMods(bool libre){
            FinMods f;string d;
            if(CarteFinMods(libre,out f,out d)==null)return null;
            string vue=d;
            return new Avis{Id="fin-mods",Entier=()=>{FinMods g;string h;return CarteFinMods(libre,out g,out h)??new System.Windows.Controls.Grid();},Texte=f.Phrase+L(" Ta progression n’a rien."," Your progress is safe."),
                Boutons=()=>{
                    var l=new List<System.Windows.Controls.Button>();
                    l.Add(BoutonFin("fin-compris",L("Compris","Got it"),()=>Compris(vue),true,null));
                    return l.ToArray();
                }};
        }
        System.Windows.Controls.Button BoutonFin(string id,string nom,Action clic,bool libre,string bulle){
            var b=Ui.Bouton(nom,clic,null,libre);
            AutomationProperties.SetAutomationId(b,id);b.ToolTip=bulle;
            return b;
        }
        void Compris(string d){
            try{FinMods.Voir(d);}catch(IOException e){Dire(e.Message,"Alerte");}
            if(Page==PageAvisNo)Aller(0);else Rafraichir();
        }
        FrameworkElement CarteFinMods(bool libre,out FinMods f,out string d){
            f=null;d=null;
            if(!EnEssai||E.JeuLance||LancementVodka.VodkaTourne())return null;
            d=DerniereAvecMods(Partie.Lire(selection.Logs,false));
            if(d==null||FinMods.Vue(d))return null;
            f=FinMods.Lire(d);
            if(f==null||f.Quoi==FinMods.Sorte.Normale)return null;
            string vue=d;
            if(OnlinePartie.Est(d))return CarteFinEnLigne(f,vue);
            var sauvee=Copies.DerniereDans(ModsGpt.Progression);
            var rejouer=Ui.Bouton(L("Rejouer","Play again"),()=>Agir(()=>RejouerMods()),"Principal",libre);
            AutomationProperties.SetAutomationId(rejouer,"fin-rejouer");
            var vu=Ui.Bouton(L("Compris","Got it"),()=>Compris(vue));
            AutomationProperties.SetAutomationId(vu,"fin-compris");
            var carte=Ui.Carte(Ui.Section(L("Que s’est-il passé ?","What happened?")),
                Ui.Puce("Alerte",f.Phrase),
                Ui.Puce("Bon",L("Ta progression n’a rien : les mods jouent sur une copie, ta vraie partie n’a pas bougé.","Your progress is safe: mods play on a copy, your real game has not changed.")+
                    (sauvee==null?"":L(" Avec les mods, tu reprends à la sauvegarde "," With mods, you pick up from the save ")+new Partie{Date=sauvee.Value}.De+".")),
                Ui.Rangee(rejouer,vu).Marge(0,6,0,4),Ui.Note(f.Conseil).Marge(0,4,0,0));
            AutomationProperties.SetAutomationId(carte,"fin-mods");
            return carte;
        }
        async Task RejouerMods(){
            if(VerrouVersion)return;
            try{
                if(!ModsActifs)ModsGpt.Allumer(true);
            }catch(Exception e){Rafraichir();Dire(e.Message,"Alerte");return;}
            Rafraichir();
            await JouerMods();
        }
        // À la fin d’une partie avec mods : une panne montre sa carte ; sinon le résumé, en une ligne, dès qu’il est compté.
        void ApresMods(string avant){
            string d=ModsGpt.Derniere;
            if(d==null||d==avant)return;
            var f=FinMods.Lire(d);
            if(f!=null&&f.Quoi!=FinMods.Sorte.Normale){Dire("");if(Page!=0)Aller(0);return;}
            RelireMods(()=>{
                var p=Partie.Lire(d,true);
                if(p!=null&&p.Minutes>0)Dire(L("Partie finie : ","Session over: ")+p.Ligne,"Bon");
            });
        }
    }
}
