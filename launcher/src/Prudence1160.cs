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
        internal const int Combat=1,Pantins=2,Vehicules=4,Monde=5,Pouvoirs=6,Carte=7,Noms=8,Pause=11;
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
    // part avec un cran de moins pour ce morceau, et lui seul. Rien en solo, rien ne quitte ce PC.
    internal static class Prudence1160 {
        const string Releve="prudence.txt";
        const int Recent=3000; // ms de jeu : au-delà, le dernier geste n'explique plus l'arrêt
        static readonly TimeSpan Longue=TimeSpan.FromMinutes(20);
        static readonly CultureInfo Inv=CultureInfo.InvariantCulture;
        static readonly string[] Cles={"monde","combat","carte","voitures","pause"};
        static readonly string[] Noms={"monde partagé","combat visible","joueurs sur la carte","voitures à plusieurs","Échap sans pause"};
        static readonly string[] Variables={"HNH_MONDE_PARTAGE","HNH_COMBAT_VISIBLE","HNH_JOUEURS_CARTE","HNH_VOITURES_1160","HNH_PAUSE_EN_LIGNE"};
        static readonly int[] Pleins={2,2,2,1,2};
        static readonly object Verrou=new object();

        sealed class Etat {
            internal readonly int[] Niveaux=(int[])Pleins.Clone(),Bonnes=new int[Pleins.Length];
            internal readonly bool[] Remontes=new bool[Pleins.Length];
            internal DateTime Arret; // le dernier arrêt qui a fait baisser un réglage, heure de ce PC
            internal int Arrets;
            internal bool Plein {get{return Niveaux.SequenceEqual(Pleins);}}
        }
        static string Fichier {get{return Path.Combine(OnlineXS.Local,"prudence-online.txt");}}
        // Une nouvelle version du menu repart au maximum : la faute a pu y être corrigée.
        static string Menu {get{
            var l=PaquetPublic.Mods.FirstOrDefault(m=>m.EndsWith("/trainer.asi",StringComparison.OrdinalIgnoreCase));
            return l==null?"":l.Substring(0,64).ToUpperInvariant();
        }}
        static readonly Regex Forme=new Regex(@"\Amenu=([0-9A-F]{0,64})\nmonde=([0-2]) ([01]) ([01])\ncombat=([0-2]) ([01]) ([01])\ncarte=([0-2]) ([01]) ([01])\nvoitures=([01]) ([01]) ([01])\npause=([0-2]) ([01]) ([01])\narret=([0-9T:-]{0,19}) ([0-9]{1,4})\n\z",RegexOptions.CultureInvariant);
        // Un fichier absent, abîmé ou d'un autre menu vaut « tout au maximum ». Rien n'est écrit tant que rien ne change.
        static Etat Lire(){
            var e=new Etat();
            try{
                string f=Fichier;
                if(!DetectionLocale.Local(f)||!File.Exists(f)||new FileInfo(f).Length>1024)return e;
                var g=Forme.Match(File.ReadAllText(f)).Groups;
                if(!g[0].Success||g[1].Value!=Menu)return e;
                for(int i=0;i<Pleins.Length;i++){
                    e.Niveaux[i]=int.Parse(g[2+3*i].Value,Inv);
                    e.Bonnes[i]=int.Parse(g[3+3*i].Value,Inv);
                    e.Remontes[i]=g[4+3*i].Value=="1";
                }
                int suite=2+3*Pleins.Length;
                if(DateTime.TryParseExact(g[suite].Value,"s",Inv,DateTimeStyles.None,out e.Arret))e.Arrets=int.Parse(g[suite+1].Value,Inv);
            }catch(IOException){}catch(UnauthorizedAccessException){}
            return e;
        }
        static void Garder(Etat e){
            var b=new StringBuilder("menu="+Menu+"\n");
            for(int i=0;i<Pleins.Length;i++)b.Append(Cles[i]+"="+e.Niveaux[i]+" "+e.Bonnes[i]+" "+(e.Remontes[i]?1:0)+"\n");
            Ecrire(Fichier,b.Append("arret="+(e.Arrets==0?"":e.Arret.ToString("s",Inv))+" "+e.Arrets+"\n").ToString());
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
                Array.Clear(e.Bonnes,0,e.Bonnes.Length);
                e.Arrets=0;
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
                case 4:return niveau==1?Langue.L("la roue des armes ralentit de nouveau ta partie, et certains écrans du jeu la mettent en pause","the weapon wheel slows your game again, and some game screens pause it")
                    :Langue.L("la roue des armes ralentit de nouveau ta partie, et le menu Échap la met en pause","the weapon wheel slows your game again, and the Esc menu pauses it");
                default:return niveau==1?Langue.L("les pseudos ne sont plus écrits sur la carte du jeu","player names are no longer written on the game map")
                    :Langue.L("les joueurs ne sont plus montrés sur la carte du jeu","players are no longer shown on the game map");
            }
        }
        // Vide quand tout est au maximum.
        internal static string Message {get{
            var e=Lire();
            var coupes=Enumerable.Range(0,Pleins.Length).Where(i=>e.Niveaux[i]<Pleins[i]).Select(i=>Coupe(i,e.Niveaux[i])).ToList();
            if(coupes.Count==0)return "";
            string quoi=coupes.Last();
            if(coupes.Count>1)quoi=String.Join(", ",coupes.Take(coupes.Count-1))+Langue.L(" et "," and ")+quoi;
            DateTime t=e.Arret;
            bool jour=t.Date!=DateTime.Today; // la date ne sert que si ce n'était pas aujourd'hui
            string fr=t.Hour+" h "+t.Minute.ToString("00",Inv),en=t.ToString("HH:mm",Inv);
            if(jour){
                fr=(t.Day==1?"1er":t.Day.ToString(Inv))+t.ToString(" MMMM",CultureInfo.GetCultureInfo("fr-FR"))+" à "+fr;
                en=t.ToString("d MMMM",Inv)+" at "+en;
            }
            string debut=e.Arrets==0?Langue.L("Après un arrêt du jeu","After the game stopped")
                :e.Arrets==1?Langue.L("Après l’arrêt du jeu "+(jour?"du ":"de ")+fr,"After the game stopped "+(jour?"on ":"at ")+en)
                :Langue.L("Après plusieurs arrêts du jeu, le dernier "+(jour?"le ":"à ")+fr,"After several game stops, the last one "+(jour?"on ":"at ")+en);
            return debut+", "+quoi+".";
        }}

        // ---- Au départ. Le seul endroit qui donne ces variables au jeu, pour l'hôte comme pour l'invité, jamais en solo.
        // Sans dossier de partie, il n'y a pas encore de témoin : les contrôles du moteur n'en écrivent pas.
        internal static void Poser(StringDictionary env,string partie){
            var e=Lire();
            for(int i=0;i<Pleins.Length;i++)env[Variables[i]]=e.Niveaux[i].ToString(Inv);
            env.Remove("HNH_JALON");
            if(partie==null)return;
            env["HNH_JALON"]=Path.Combine(partie,Temoin1160.Nom);
            try{Ecrire(Path.Combine(partie,Releve),String.Concat(Variables.Select(v=>v+"="+env[v]+"\n")));}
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
        static int Reglage(int morceau){
            return morceau==Temoin1160.Monde?0:morceau==Temoin1160.Combat||morceau==Temoin1160.Pantins?1:
                morceau==Temoin1160.Carte||morceau==Temoin1160.Noms?2:morceau==Temoin1160.Vehicules?3:morceau==Temoin1160.Pause?4:-1;
        }
        // Le morceau à qui attribuer l'arrêt, 0 si rien ne permet de conclure.
        static int Morceau(Temoin1160 t,int code,int salon,double silence){
            // Salon fermé (0), pas encore ouvert (1 et 3), liaison perdue (5), ou joueur pas encore dans le monde.
            if(salon!=-1&&salon!=2&&salon!=4||!t.DansLeMonde)return 0;
            // Code 1, le gestionnaire des tâches : ce n'est un crash que si le jeu était figé dans un morceau du menu.
            if(code==1)return silence>8?t.Morceau:0;
            if(t.Morceau!=0)return t.Morceau;
            // L'horloge du témoin s'arrête avec le menu : après un long silence, son dernier geste n'est plus récent. 15 s et non
            // 5 : Windows met parfois quelques secondes à refermer un jeu tombé.
            return silence<15&&t.Gestes.Count>0&&t.Gestes[0].Avant<Recent?t.Gestes[0].Morceau:0;
        }
        // Console fermée, ou Windows qui se ferme : ce n'est pas le jeu qui est tombé.
        static bool Ferme(int code){return code==unchecked((int)0xC000013A)||code==0x40010004;}
        // Une décision par partie, avant le bilan. Une erreur ici ne doit jamais gêner la fin d'une partie.
        internal static void Fin(string partie,string journal,DateTime depart,DateTime fin,int code){
            try{
                if(Ferme(code)||code==0&&fin-depart<=Longue)return;
                var t=Temoin1160.Lire(Path.Combine(partie,Temoin1160.Nom));
                if(code!=0&&t==null)return;
                bool ouvert;
                double silence;
                int salon=Salon(journal,depart,fin,out ouvert,out silence);
                lock(Verrou){
                    var e=Lire();
                    if(code==0){if(ouvert||t!=null&&t.DansLeMonde)Remonter(e,partie);}
                    else Baisser(e,partie,Morceau(t,code,salon,silence),fin);
                }
            }catch(Exception){}
        }
        static void Baisser(Etat e,string partie,int morceau,DateTime fin){
            if(morceau==0)return;
            int i=Reglage(morceau),utilise=0;
            if(i>=0){
                // Le niveau que cette partie a reçu, même si le joueur a tout rétabli pendant qu'elle tournait.
                var recus=Utilises(partie);
                utilise=recus!=null&&recus[i].HasValue?recus[i].Value:e.Niveaux[i];
            }
            bool change=e.Bonnes.Any(n=>n!=0);
            Array.Clear(e.Bonnes,0,e.Bonnes.Length);
            // Un réglage déjà à zéro ne descend plus, et aucun autre ne paie à sa place.
            if(utilise>0){
                e.Niveaux[i]=Math.Min(e.Niveaux[i],utilise-1);
                e.Arret=fin.ToLocalTime();
                e.Arrets=Math.Min(9999,e.Arrets+1);
                change=true;
            }
            if(change)Garder(e);
            if(utilise>0)Noter(partie,"baisse="+Cles[i]+" "+e.Niveaux[i]);
        }
        static void Remonter(Etat e,string partie){
            string notes="";
            bool change=false;
            for(int i=0;i<Pleins.Length;i++){
                // Une seule fois par réglage et par version du menu : après une rechute, seul le joueur rétablit.
                if(e.Niveaux[i]>=Pleins[i]||e.Remontes[i])continue;
                change=true;
                if(++e.Bonnes[i]<2)continue;
                e.Niveaux[i]++;
                e.Bonnes[i]=0;
                e.Remontes[i]=true;
                notes+="remonte="+Cles[i]+" "+e.Niveaux[i]+"\n";
            }
            if(!change)return;
            if(e.Plein)e.Arrets=0;
            Garder(e);
            if(notes.Length>0)Noter(partie,notes.TrimEnd('\n'));
        }

        // ---- Dans le dossier de la partie : les niveaux reçus, puis ce qui a été décidé. Le bilan n'a rien d'autre à demander.
        static readonly Regex Ligne=new Regex(@"^(HNH_[A-Z0-9_]{1,32}|baisse|remonte)=(?:([a-z]{1,8}) )?([0-2])\r?$",RegexOptions.CultureInvariant|RegexOptions.Multiline);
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
        // Pour le bilan. Une partie d'avant la 1.16 n'a ni niveaux ni témoin : rien ne s'ajoute.
        internal static void Bilan(StringBuilder b,string partie,bool anormale){
            var niveaux=Utilises(partie);
            var t=Temoin1160.Lire(Path.Combine(partie,Temoin1160.Nom));
            if(niveaux==null&&t==null)return;
            b.AppendLine("\n## Menu Online en fin de partie\n");
            if(niveaux!=null)b.AppendLine("- Réglages reçus par cette partie · "+String.Join(", ",Enumerable.Range(0,Pleins.Length)
                .Select(i=>Noms[i]+" "+(niveaux[i].HasValue?niveaux[i].ToString():"inconnu")+" sur "+Pleins[i]))+".");
            foreach(Match m in Notes(partie)){
                int i=Array.IndexOf(Cles,m.Groups[2].Value);
                if(i<0)continue;
                b.AppendLine(m.Groups[1].Value=="baisse"
                    ?"- Prochaine partie · "+Noms[i]+" baissé à "+m.Groups[3].Value+". Ce morceau travaillait à l’arrêt ou venait d’agir."
                    :"- Prochaine partie · "+Noms[i]+" remonté à "+m.Groups[3].Value+", après deux parties de plus de 20 minutes sans arrêt.");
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
