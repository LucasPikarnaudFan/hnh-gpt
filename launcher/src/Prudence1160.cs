// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Collections.Specialized;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;

namespace Hnh {
    // Le témoin que le menu Online tient pendant la partie (hnh_online_jalon.hpp) : 64 octets d'en-tête, puis 64 gestes
    // de 32 octets. Absent, coupé ou d'une autre forme, il ne dit rien : Lire rend null.
    internal sealed class Temoin1160 {
        internal const string Nom="jalon.bin";
        internal const int Taille=2112,Places=64;
        internal const int Combat=1,Pantins=2,Tenues=3,Vehicules=4,Monde=5,Pouvoirs=6,Carte=7,Noms=8,Page=9,Pause=11;
        internal static readonly string[] Morceaux={"aucun","combat","pantins","tenues","véhicules","monde","pouvoirs","carte","noms","page","menu","pause"};
        internal sealed class Geste {
            internal int Morceau;
            internal int? Avant; // millisecondes de jeu jusqu'au dernier passage du menu ; null si l'horloge du jeu est repartie entre-temps
            internal string Quoi;
        }
        internal int Morceau; // celui qui travaillait à l'arrêt ; 0 : le jeu avait repris la main
        internal readonly List<Geste> Gestes=new List<Geste>(); // le plus récent d'abord
        // Ceux-là ne tournent qu'avec le personnage du joueur dans le monde. La carte part de la page : c'est son premier
        // geste, un repère, qui le prouve. Un témoin plein a pu les pousser dehors : il n'a pas pu se remplir avant.
        static bool Dedans(int m){return m>=Combat&&m<=Pouvoirs||m==Noms;}
        internal bool DansLeMonde {get{return Dedans(Morceau)||Gestes.Count==Places||Gestes.Any(g=>Dedans(g.Morceau)||g.Morceau==Carte);}}

        static readonly Regex Mot=new Regex(@"\A[A-Za-z0-9_ .,:;=+/()'-]{1,23}\z",RegexOptions.CultureInvariant);
        static readonly Regex Douteux=new Regex("[0-9]{5}|[0-9][.,:][0-9]",RegexOptions.CultureInvariant);
        static uint N(byte[] o,int p){return BitConverter.ToUInt32(o,p);}
        // Le menu n'écrit que des mots fixes. Un long numéro, une adresse ou une position n'y a pas sa place : rien n'en est repris.
        static string Texte(byte[] o,int p){
            int n=0;
            while(n<24&&o[p+n]!=0)n++;
            string s=Encoding.ASCII.GetString(o,p,n);
            return Mot.IsMatch(s)&&!Douteux.IsMatch(s)?s:"non reconnu";
        }
        internal static Temoin1160 Lire(string fichier){
            try{
                if(!DetectionLocale.Local(fichier)||!File.Exists(fichier)||new FileInfo(fichier).Length!=Taille)return null;
                var o=File.ReadAllBytes(fichier);
                if(o.Length!=Taille||Encoding.ASCII.GetString(o,0,8)!="HNHJAL16"||N(o,8)!=Taille||N(o,12)!=Places)return null;
                uint suivant=N(o,16),morceau=N(o,20),fin=N(o,24);
                if(morceau>=Morceaux.Length)return null;
                var t=new Temoin1160{Morceau=(int)morceau};
                for(uint i=0;i<Math.Min(suivant,(uint)Places);i++){
                    int p=64+32*(int)((suivant-1-i)%Places),m=BitConverter.ToUInt16(o,p+4);
                    if(m==0||m>=Morceaux.Length)return null;
                    int ecart=unchecked((int)(fin-N(o,p)));
                    t.Gestes.Add(new Geste{Morceau=m,Avant=ecart<-3000?(int?)null:Math.Max(0,ecart),Quoi=Texte(o,p+8)});
                }
                return t;
            }catch(IOException){return null;}catch(UnauthorizedAccessException){return null;}
        }
    }

    // Prudence automatique : quand le jeu s'arrête net pendant qu'un morceau du menu Online travaillait, la partie suivante
    // part avec un cran de moins pour ce morceau, et lui seul. Une partie sans arrêt, et tout revient : un joueur qui en montre
    // moins que les autres ne le reste pas. Un arrêt dans la carte graphique, sans travail du menu, ne baisse rien.
    // Rien en solo, rien ne quitte ce PC.
    internal static class Prudence1160 {
        const string Releve="prudence.txt";
        const int Recent=3000; // ms de jeu : au-delà, le dernier geste n'explique plus l'arrêt
        const int Repete=1200; // un geste refait à chaque image n'est noté qu'une fois par seconde : il vaut pour toute cette seconde
        const int Image=20;    // noté pendant l'image de l'arrêt : c'est lui, exactement
        static readonly CultureInfo Inv=CultureInfo.InvariantCulture;
        // Les cinq premiers coupent un morceau entier, et le jeu les reçoit toujours. Les suivants (1.17) ne coupent qu'une nouveauté : le jeu
        // ne les reçoit que baissés, et une nouveauté que le menu laisse éteinte n'est donc jamais rallumée d'ici.
        const int Gros=5,Pose=5,Roues=6,Place=7,Pas=8,Tenues=9,Foule=10,Sieges=11,Don=12,Assis=13,Hote=14,Perso=15,Mains=16;
        static readonly string[] Cles={"monde","combat","carte","voitures","pause","pose","roues","place","pas","tenues","foule","sieges","don","assis","hote","perso","releve"};
        static readonly string[] Noms={"monde partagé","combat visible","joueurs sur la carte","voitures à plusieurs","Échap sans pause","voitures des amis posées à leur place","roues des voitures des amis",
            "amis à pied remis à leur place","amis à pied ramenés en douceur","corps et visage des amis","même foule pour tous","changement de voiture direct","voiture de la rue donnée telle quelle",
            "tenue des amis assis en voiture","effets gardés par l’hôte","page « Mon personnage »","changement d’hôte sans coupure"};
        static readonly string[] Variables={"HNH_MONDE_PARTAGE","HNH_COMBAT_VISIBLE","HNH_JOUEURS_CARTE","HNH_VOITURES_1160","HNH_PAUSE_EN_LIGNE","HNH_COPIE_POSEE","HNH_ROUES",
            "HNH_CORPS_POSE","HNH_CORPS_GLISSE","HNH_APPARENCE_1170","HNH_POPULATION","HNH_SIEGES_1170","HNH_RUE_VOL","HNH_APPARENCE_ASSIS","HNH_HOTE1170","HNH_PERSONNAGE","HNH_RELEVE_GRACE"};
        static readonly int[] Pleins={2,2,2,1,2,1,1,1,2,1,1,1,1,1,1,1,1};
        // Le geste du menu, le réglage qui le coupe, et le niveau où il n'existe plus. Le plus risqué d'abord. (Les mots sont ceux du menu, à la lettre.)
        sealed class Coupure {
            internal readonly int Morceau,Reglage,Niveau;
            internal readonly string Quoi;
            internal Coupure(int morceau,string quoi,int reglage,int niveau){Morceau=morceau;Quoi=quoi;Reglage=reglage;Niveau=niveau;}
            internal bool Est(Temoin1160.Geste g){return g.Morceau==Morceau&&g.Quoi==Quoi;}
        }
        static readonly Coupure[] Coupures={
            new Coupure(Temoin1160.Vehicules,"poser une copie",Pose,0),new Coupure(Temoin1160.Vehicules,"sortie forcee",Sieges,0),new Coupure(Temoin1160.Vehicules,"changer de voiture",Sieges,0),new Coupure(Temoin1160.Vehicules,"braquer les roues",Roues,0),
            new Coupure(Temoin1160.Pantins,"remettre a sa place",Place,0),new Coupure(Temoin1160.Pantins,"petits pas",Pas,1),new Coupure(Temoin1160.Pantins,"ramener corps",Pas,0),
            new Coupure(Temoin1160.Tenues,"tenue poser assis",Assis,0),
            new Coupure(Temoin1160.Monde,"donner une voiture",Don,0),new Coupure(Temoin1160.Monde,"fermer la source",Foule,0),new Coupure(Temoin1160.Monde,"fermer les garages",Foule,0),new Coupure(Temoin1160.Monde,"rendre les garages",Foule,0),
            new Coupure(Temoin1160.Monde,"fermer la route",Foule,0),new Coupure(Temoin1160.Monde,"rendre la route",Foule,0),
            new Coupure(Temoin1160.Pouvoirs,"effet allume",Hote,0),new Coupure(Temoin1160.Pouvoirs,"effet eteint",Hote,0),
            new Coupure(Temoin1160.Page,"perso",Perso,0),new Coupure(Temoin1160.Page,"changer d'hote",Mains,0)};
        static readonly object Verrou=new object();

        sealed class Etat {
            internal readonly int[] Niveaux=(int[])Pleins.Clone();
            internal DateTime Arret; // l'arrêt qui a fait baisser un réglage, heure de ce PC
            internal bool Plein {get{return Niveaux.SequenceEqual(Pleins);}}
        }
        static string Fichier {get{return Path.Combine(OnlineXS.Local,"prudence-online.txt");}}
        // Une nouvelle version du menu repart au maximum : la faute a pu y être corrigée.
        static string Menu {get{
            var l=PaquetPublic.Mods.FirstOrDefault(m=>m.EndsWith("/trainer.asi",StringComparison.OrdinalIgnoreCase));
            return l==null?"":l.Substring(0,64).ToUpperInvariant();
        }}
        static readonly Regex Forme=new Regex(@"\Amenu=([0-9A-F]{0,64})\n(?:([a-z]{1,8})=([0-2])\n){1,32}arret=([0-9T:-]{0,19})\n\z",RegexOptions.CultureInvariant);
        // Un fichier absent, abîmé ou d'un autre menu vaut « tout au maximum ». Rien n'est écrit tant que rien ne change.
        static Etat Lire(){
            var e=new Etat();
            try{
                string f=Fichier;
                if(!DetectionLocale.Local(f)||!File.Exists(f)||new FileInfo(f).Length>1024)return e;
                var g=Forme.Match(File.ReadAllText(f)).Groups;
                if(!g[0].Success||g[1].Value!=Menu)return e;
                for(int k=0;k<g[2].Captures.Count;k++){
                    int i=Array.IndexOf(Cles,g[2].Captures[k].Value),n=g[3].Captures[k].Value[0]-'0';
                    if(i<0||n>Pleins[i])return new Etat();
                    e.Niveaux[i]=n;
                }
                DateTime.TryParseExact(g[4].Value,"s",Inv,DateTimeStyles.None,out e.Arret);
            }catch(IOException){}catch(UnauthorizedAccessException){}
            return e;
        }
        static void Garder(Etat e){
            var b=new StringBuilder("menu="+Menu+"\n");
            for(int i=0;i<Pleins.Length;i++)if(i<Gros||e.Niveaux[i]<Pleins[i])b.Append(Cles[i]+"="+e.Niveaux[i]+"\n");
            Ecrire(Fichier,b.Append("arret="+(e.Plein?"":e.Arret.ToString("s",Inv))+"\n").ToString());
        }
        static void Ecrire(string fichier,string texte){
            Gpt.MakeFolder(Path.GetDirectoryName(fichier));
            if(File.Exists(fichier))Gpt.Plain(fichier);
            Gpt.Atomic(fichier,Encoding.ASCII.GetBytes(texte));
        }

        // ---- Pour les pages du launcher.
        internal static int Monde {get{return Lire().Niveaux[0];}}
        internal static int Combat {get{return Lire().Niveaux[1];}}
        internal static int Carte {get{return Lire().Niveaux[2];}}
        internal static int Voitures {get{return Lire().Niveaux[3];}}
        internal static int Pause {get{return Lire().Niveaux[4];}}
        // Le bouton du joueur : tout revient au maximum, tout de suite. Une écriture refusée remonte jusqu'au bouton, qui le dit.
        internal static void Retablir(){
            lock(Verrou){
                var e=Lire();
                if(e.Plein)return;
                Pleins.CopyTo(e.Niveaux,0);
                Garder(e);
            }
        }
        static string Coupe(int reglage,int niveau){
            switch(reglage){
                case 0:return niveau==1?Langue.L("la circulation partagée est coupée","shared traffic is off")
                    :Langue.L("les passants et la circulation partagés sont coupés","shared pedestrians and traffic are off");
                case 1:return niveau==1?Langue.L("les tirs des autres joueurs ne sont plus montrés","other players’ shots are no longer shown")
                    :Langue.L("les coups et les tirs des autres joueurs ne sont plus montrés","other players’ punches and shots are no longer shown");
                case 3:return Langue.L("la conduite à plusieurs passe en mode simple","riding together uses the simple mode");
                case Pose:return Langue.L("les voitures des autres joueurs sont suivies de moins près","other players’ cars are followed less closely");
                case Roues:return Langue.L("les roues des voitures des autres joueurs ne tournent plus","the wheels of other players’ cars no longer turn");
                case Place:return Langue.L("les joueurs à pied ne sont plus remis à leur place d’un coup","players on foot are no longer put back in place at once");
                case Pas:return niveau==1?Langue.L("les joueurs à pied sont suivis un peu moins près","players on foot are followed a little less closely")
                    :Langue.L("les joueurs à pied sont suivis de moins près","players on foot are followed less closely");
                case Tenues:return Langue.L("les autres joueurs gardent un corps et un visage simples","other players keep a simple body and face");
                case Assis:return Langue.L("les joueurs assis dans une voiture ne changent de tenue qu’en descendant","players sitting in a car only change outfit once they get out");
                case Foule:return Langue.L("les passants et les voitures de ton jeu s’ajoutent à ceux de tous","your own pedestrians and cars are added to everyone’s");
                case Sieges:return Langue.L("les autres joueurs descendent d’une voiture avant de monter dans une autre","other players get out of one car before getting into another");
                case Hote:return Langue.L("un effet donné par l’hôte n’est plus remis tout seul","an effect given by the host is no longer put back by itself");
                case Perso:return Langue.L("la page « Mon personnage » est coupée dans F4","the “My character” page in F4 is off");
                case Mains:return Langue.L("quand l’hôte change, les autres joueurs disparaissent un instant","when the host changes, other players disappear for a moment");
                case Don:return Langue.L("une voiture prise dans la rue peut se voir en double un instant","a car taken from the street may show twice for a moment");
                case 4:return niveau==1?Langue.L("la roue des armes ralentit de nouveau ta partie, et certains écrans du jeu la mettent en pause","the weapon wheel slows your game again, and some game screens pause it")
                    :Langue.L("la roue des armes ralentit de nouveau ta partie, et le menu Échap la met en pause","the weapon wheel slows your game again, and the Esc menu pauses it");
                default:return niveau==1?Langue.L("les pseudos ne sont plus écrits sur la carte du jeu","player names are no longer written on the game map")
                    :Langue.L("les joueurs ne sont plus montrés sur la carte du jeu","players are no longer shown on the game map");
            }
        }
        // Vide quand tout est au maximum.
        internal static string Message {get{
            var e=Lire();
            var coupes=Baisses(e.Niveaux).Select(i=>Coupe(i,e.Niveaux[i])).ToList();
            if(coupes.Count==0)return "";
            DateTime t=e.Arret;
            bool jour=t.Date!=DateTime.Today; // la date ne sert que si ce n'était pas aujourd'hui
            string fr=t.Hour+" h "+t.Minute.ToString("00",Inv),en=t.ToString("HH:mm",Inv);
            if(jour){
                fr=(t.Day==1?"1er":t.Day.ToString(Inv))+t.ToString(" MMMM",CultureInfo.GetCultureInfo("fr-FR"))+" à "+fr;
                en=t.ToString("d MMMM",Inv)+" at "+en;
            }
            string debut=t==default(DateTime)?Langue.L("Après un arrêt du jeu","After the game stopped")
                :Langue.L("Après l’arrêt du jeu "+(jour?"du ":"de ")+fr,"After the game stopped "+(jour?"on ":"at ")+en);
            return debut+", "+String.Join(Langue.L(" et "," and "),coupes)+Langue.L(". Tout revient après une partie sans arrêt.",". Everything comes back after one session without a stop.");
        }}
        static IEnumerable<int> Baisses(int[] niveaux){return Enumerable.Range(0,Pleins.Length).Where(i=>niveaux[i]<Pleins[i]);}

        // ---- Au départ. Le seul endroit qui donne ces variables au jeu, pour l'hôte comme pour l'invité, jamais en solo.
        // Sans dossier de partie, il n'y a pas encore de témoin : les contrôles du moteur n'en écrivent pas.
        internal static void Poser(StringDictionary env,string partie){
            var e=Lire();
            var donnes=Enumerable.Range(0,Pleins.Length).Where(i=>i<Gros||e.Niveaux[i]<Pleins[i]).ToList();
            foreach(int i in donnes)env[Variables[i]]=e.Niveaux[i].ToString(Inv);
            env.Remove("HNH_JALON");
            if(partie==null)return;
            env["HNH_JALON"]=Path.Combine(partie,Temoin1160.Nom);
            try{Ecrire(Path.Combine(partie,Releve),String.Concat(donnes.Select(i=>Variables[i]+"="+e.Niveaux[i]+"\n")));}
            catch(IOException){}catch(UnauthorizedAccessException){}
        }

        // ---- À la fin.
        static readonly Regex Suivi=new Regex(@"^\[([0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3})\] .{0,180}?hnh_suivi t=[0-9]{1,10} hot=[01] nb=[0-9]{1,2} etat=([0-5]) ",RegexOptions.CultureInvariant);
        // Le dernier état du salon noté par le menu, -1 s'il n'en a pas parlé ; s'il a été ouvert au moins une fois ; et les
        // secondes de silence avant la fin. Le menu note cet état toutes les 5 s : plus long, c'est un chargement ou un jeu figé.
        static int Salon(string journal,DateTime depart,DateTime fin,out bool ouvert,out double silence){
            int etat=-1;
            ouvert=false;
            silence=0;
            try{
                if(!DetectionLocale.Local(journal)||!File.Exists(journal)||File.GetLastWriteTimeUtc(journal)<depart)return etat;
                using(var f=new FileStream(journal,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete)){
                    f.Position=Math.Max(0,f.Length-1048576);
                    using(var sr=new StreamReader(f,Encoding.UTF8)){
                        DateTime debut=depart.ToLocalTime().AddSeconds(-1),arret=fin.ToLocalTime().AddMinutes(1);
                        string l;
                        while((l=sr.ReadLine())!=null){
                            TimeSpan h;
                            var m=l.Length>1024?Match.Empty:Suivi.Match(l);
                            if(!m.Success||!TimeSpan.TryParseExact(m.Groups[1].Value,@"hh\:mm\:ss\.fff",Inv,out h))continue;
                            var t=arret.Date.Add(h);
                            if(t>arret)t=t.AddDays(-1);
                            if(t<debut)continue;
                            etat=m.Groups[2].Value[0]-'0';
                            ouvert|=etat==2||etat==4;
                            silence=(fin.ToLocalTime()-t).TotalSeconds;
                        }
                    }
                }
            }catch(IOException){}catch(UnauthorizedAccessException){}
            return etat;
        }
        // Le geste exact d'abord ; sinon un geste refait à chaque image ; sinon le morceau entier. « bas » : jusqu'où ce réglage descend.
        // (La rue pose ses copies avec l'outil des voitures : ce geste-là est noté « véhicules » pendant que « monde » travaille.)
        static int Reglage(Temoin1160 t,int morceau,out int bas){
            bas=int.MaxValue;
            if(t!=null&&morceau!=0){
                var siens=t.Gestes.Where(g=>(g.Morceau==morceau||morceau==Temoin1160.Monde&&Coupures[0].Est(g))&&g.Avant.HasValue&&g.Avant.Value<Recent).ToList(); // le plus récent d'abord
                if(siens.Count>0){
                    var c=Coupures.FirstOrDefault(x=>x.Est(siens[0]));
                    if(c==null&&siens[0].Avant.Value>Image)c=Coupures.FirstOrDefault(x=>siens.Any(g=>x.Est(g)&&g.Avant.Value<=Repete));
                    if(c!=null){bas=c.Niveau;return c.Reglage;}
                }
            }
            return morceau==Temoin1160.Tenues?Tenues:morceau==Temoin1160.Monde?0:morceau==Temoin1160.Combat||morceau==Temoin1160.Pantins?1:
                morceau==Temoin1160.Carte||morceau==Temoin1160.Noms?2:morceau==Temoin1160.Vehicules?3:morceau==Temoin1160.Pause?4:-1;
        }
        // Le morceau à qui attribuer l'arrêt, 0 si rien ne permet de conclure.
        static int Morceau(Temoin1160 t,int code,int salon,double silence,bool carte){
            // Salon fermé (0), pas encore ouvert (1 et 3), liaison perdue (5), ou joueur pas encore dans le monde.
            if(salon!=-1&&salon!=2&&salon!=4||!t.DansLeMonde)return 0;
            // Code 1, le gestionnaire des tâches : ce n'est un crash que si le jeu était figé dans un morceau du menu.
            if(code==1)return silence>8?t.Morceau:0;
            if(t.Morceau!=0)return t.Morceau;
            // Dans la carte graphique, un geste récent ne prouve rien : avec un monde partagé, il y en a toujours un.
            if(carte)return 0;
            // L'horloge du témoin s'arrête avec le menu : après un long silence, son dernier geste n'est plus récent. 15 s et non
            // 5 : Windows met parfois quelques secondes à refermer un jeu tombé.
            return silence<15&&t.Gestes.Count>0&&t.Gestes[0].Avant<Recent?t.Gestes[0].Morceau:0;
        }
        // Console fermée, ou Windows qui se ferme : ce n'est pas le jeu qui est tombé.
        static bool Ferme(int code){return code==unchecked((int)0xC000013A)||code==0x40010004;}
        // Une décision par partie, avant le bilan. Une erreur ici ne doit jamais gêner la fin d'une partie.
        // « categorie » : le module que Windows a noté pour cet arrêt, null s'il n'en dit rien.
        internal static void Fin(string partie,string journal,DateTime depart,DateTime fin,int code,string categorie){
            try{
                if(Ferme(code))return;
                var t=Temoin1160.Lire(Path.Combine(partie,Temoin1160.Nom));
                bool carte=code!=0&&FauteOnline1159.DansLaCarte(partie,categorie,code);
                if(code!=0&&t==null){Noter(partie,"arret="+(carte?"carte":"autre")+" 0");return;}
                bool ouvert;
                double silence;
                int salon=Salon(journal,depart,fin,out ouvert,out silence);
                lock(Verrou){
                    var e=Lire();
                    if(code==0){if(ouvert||t!=null&&t.DansLeMonde)Remonter(e,partie);}
                    else Baisser(e,partie,t,Morceau(t,code,salon,silence,carte),carte,fin);
                }
            }catch(Exception){}
        }
        static void Baisser(Etat e,string partie,Temoin1160 t,int morceau,bool carte,DateTime fin){
            int bas,i=Reglage(t,morceau,out bas),utilise=0;
            if(i>=0){
                // Le niveau que cette partie a reçu, même si le joueur a tout rétabli pendant qu'elle tournait.
                var recus=Utilises(partie);
                utilise=recus!=null&&recus[i].HasValue?recus[i].Value:e.Niveaux[i];
            }
            // Un réglage déjà à zéro ne descend plus, et aucun autre ne paie à sa place.
            if(utilise==0){Noter(partie,"arret="+(morceau!=0?"menu":carte?"carte":"autre")+" 0");return;}
            // Celui que cet arrêt accuse. Un autre, baissé avant, le reste jusqu'à une partie sans arrêt : le rendre ici rallumerait ce qui a
            // déjà arrêté le jeu, et deux causes s'arrêteraient à tour de rôle, partie après partie.
            e.Niveaux[i]=Math.Min(e.Niveaux[i],Math.Min(utilise-1,bas));
            e.Arret=fin.ToLocalTime();
            Garder(e);
            Noter(partie,"baisse="+Cles[i]+" "+e.Niveaux[i]);
        }
        static void Remonter(Etat e,string partie){
            string notes=String.Join("\n",Baisses(e.Niveaux).Select(i=>"remonte="+Cles[i]+" "+Pleins[i]));
            if(notes.Length==0)return;
            Pleins.CopyTo(e.Niveaux,0);
            Garder(e);
            Noter(partie,notes);
        }

        // ---- Dans le dossier de la partie : les niveaux reçus, puis ce qui a été décidé. Le bilan n'a rien d'autre à demander.
        static readonly Regex Ligne=new Regex(@"^(HNH_[A-Z0-9_]{1,32}|baisse|remonte|arret)=(?:([a-z]{1,8}) )?([0-2])\r?$",RegexOptions.CultureInvariant|RegexOptions.Multiline);
        static MatchCollection Notes(string partie){
            try{
                string f=Path.Combine(partie,Releve);
                if(DetectionLocale.Local(f)&&File.Exists(f)&&new FileInfo(f).Length<=1024)return Ligne.Matches(File.ReadAllText(f));
            }catch(IOException){}catch(UnauthorizedAccessException){}
            return Ligne.Matches("");
        }
        static void Noter(string partie,string ligne){
            string f=Path.Combine(partie,Releve);
            Ecrire(f,(File.Exists(f)?File.ReadAllText(f):"")+ligne+"\n");
        }
        static int?[] Utilises(string partie){
            var n=new int?[Pleins.Length];
            foreach(Match m in Notes(partie)){
                int i=Array.IndexOf(Variables,m.Groups[1].Value);
                if(i>=0)n[i]=m.Groups[3].Value[0]-'0';
            }
            return n.Any(v=>v.HasValue)?n:null;
        }
        // En tête du bilan : ce que cette partie a reçu en moins, puis ce qui a été décidé pour la prochaine.
        internal static void Phrases(StringBuilder b,string partie){
            var recus=Utilises(partie);
            if(recus!=null){
                var bas=Baisses(recus.Select((n,i)=>n.HasValue?n.Value:Pleins[i]).ToArray()).Select(i=>Noms[i]).ToList();
                if(bas.Count>0)b.AppendLine("- Réglage baissé pendant cette partie, à cause d’un arrêt d’avant · "+String.Join(", ",bas)+". Ce PC a pu montrer moins de choses que les autres.");
            }
            foreach(Match m in Notes(partie)){
                string quoi=m.Groups[2].Value;
                int i=Array.IndexOf(Cles,quoi);
                switch(m.Groups[1].Value){
                    case "baisse":if(i>=0)b.AppendLine("- Arrêt du jeu · le menu Online travaillait ou venait d’agir ("+Noms[i]+"). Ce réglage est baissé pour la prochaine partie. Il revient tout seul après une partie sans arrêt.");break;
                    case "remonte":if(i>=0)b.AppendLine("- Partie sans arrêt · "+Noms[i]+" revient au complet pour la prochaine.");break;
                    case "arret":b.AppendLine("- Arrêt du jeu · "+(quoi=="carte"?"dans la carte graphique ou son pilote, sans travail du menu Online":quoi=="menu"?"pendant un travail du menu Online qui n’a pas de réglage à baisser":"sans lien visible avec le menu Online")+". Aucun réglage n’est baissé.");break;
                }
            }
        }
        // Pour le bilan. Une partie d'avant la 1.16 n'a ni niveaux ni témoin : rien ne s'ajoute.
        internal static void Bilan(StringBuilder b,string partie,bool anormale){
            var niveaux=Utilises(partie);
            var t=Temoin1160.Lire(Path.Combine(partie,Temoin1160.Nom));
            if(niveaux==null&&t==null)return;
            b.AppendLine("\n## Menu Online en fin de partie\n");
            if(niveaux!=null)b.AppendLine("- Réglages reçus par cette partie · "+String.Join(", ",Enumerable.Range(0,Pleins.Length).Where(i=>i<Gros||niveaux[i].HasValue)
                .Select(i=>Noms[i]+" "+(niveaux[i].HasValue?niveaux[i].ToString():"inconnu")+" sur "+Pleins[i]))+".");
            foreach(Match m in Notes(partie)){
                int i=Array.IndexOf(Cles,m.Groups[2].Value);
                if(i<0||m.Groups[1].Value=="arret")continue;      // (« arret=carte » dit où le jeu est tombé, ce n'est pas un réglage)
                b.AppendLine(m.Groups[1].Value=="baisse"
                    ?"- Prochaine partie · "+Noms[i]+" baissé à "+m.Groups[3].Value+". Ce morceau travaillait à l’arrêt ou venait d’agir."
                    :"- Prochaine partie · "+Noms[i]+" remonté à "+m.Groups[3].Value+", après une partie sans arrêt.");
            }
            if(t==null){b.AppendLine("- Témoin du menu absent ou illisible. Aucune conclusion n’en est tirée.");return;}
            if(anormale)b.AppendLine(t.Morceau==0?"- À l’arrêt, aucun morceau du menu ne travaillait. Le jeu avait repris la main."
                :"- Morceau du menu au travail à l’arrêt · "+Temoin1160.Morceaux[t.Morceau]+".");
            if(t.Gestes.Count==0){b.AppendLine("- Aucun geste noté par le menu.");return;}
            b.AppendLine("\n| Avant la fin | Morceau | Geste |\n|---:|---|---|");
            foreach(var g in t.Gestes.Take(anormale?32:8))
                b.AppendLine("| "+(g.Avant.HasValue?g.Avant.Value.ToString(Inv)+" ms":"inconnu")+" | "+Temoin1160.Morceaux[g.Morceau]+" | "+g.Quoi+" |");
            b.AppendLine("\nTemps de jeu compté jusqu’au dernier passage du menu, geste le plus récent en premier. Un geste dit où chercher, pas qui est en cause.");
        }
    }
}
