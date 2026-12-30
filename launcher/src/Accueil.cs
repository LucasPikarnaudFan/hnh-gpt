// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Collections.Specialized;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Windows.Threading;
using Microsoft.Win32;

namespace Hnh {
    // Ce que la première page dit de vrai : la dernière partie, si on peut jouer, la carte graphique, le choix des commandes. Rien n’est dessiné
    // ici. Le disque se lit sur un fil à part : la fenêtre attend cette lecture un instant (« Attente »), puis prend ce qui est déjà là.
    static class Accueil {
        internal const int Attente=25;      // en ms. (Windows compte l’attente par pas de 16 : 41 au plus.)
        // Une valeur est arrivée après coup. Dit sur le fil de la fenêtre qui l’avait demandée.
        internal static event Action Change;
        static readonly object verrou=new object();
        static Faits faits,donnee;          // la dernière lecture finie ; ce que la page affichée a reçu
        static string cle="";
        static ManualResetEventSlim enCours;
        static bool passe,dit;

        internal static void Dire(){var c=Change;if(c!=null)c();}
        // La prochaine demande repart de rien.
        internal static void Oublier(){lock(verrou)cle="";}
        // Rien : la toute première lecture n’est pas finie. « Change » dira quand elle l’est.
        // Une page qui se refait relit une fois, après ce qui l’a fait refaire : jamais une valeur d’avant. En attendant, elle garde l’ancienne.
        internal static Faits Prendre(Demande d){
            var fil=Dispatcher.CurrentDispatcher;
            ManualResetEventSlim fini;
            lock(verrou){
                // Une autre version du jeu : ce qui est lu ne vaut plus rien.
                if(d.Cle!=cle){cle=d.Cle;faits=donnee=null;passe=false;}
                // La même page le demande deux fois : elle a deux fois la même réponse, même si la lecture vient de finir entre les deux. Sinon, le haut
                // de la page resterait sur « Un instant… », bouton éteint, le bas aurait la réponse, et plus rien ne referait la page.
                if(passe)return donnee;
                // C’est « Change » qui la refait. Ou une partie tourne : une seule lecture, le launcher ne travaille pas.
                if(faits!=null&&(dit||d.Joue))return donnee=faits;
                passe=true;
                fil.BeginInvoke(DispatcherPriority.Send,new Action(()=>{lock(verrou)passe=false;}));
                fini=Partir(d,fil);
            }
            using(fil.DisableProcessing())fini.Wait(Attente);
            lock(verrou)return donnee=faits;
        }
        // La page affichée a son bouton éteint par ce qu’elle a lu (disque plein, jeu introuvable) : on regarde encore, sans rien attendre. « Change » ne
        // vient que si la réponse n’est plus la même.
        internal static void Revoir(Demande d){
            lock(verrou)if(!passe&&d.Cle==cle&&(enCours==null||enCours.IsSet))Partir(d,Dispatcher.CurrentDispatcher);
        }
        static ManualResetEventSlim Partir(Demande d,Dispatcher fil){
            var moi=enCours=new ManualResetEventSlim();
            ThreadPool.QueueUserWorkItem(rien=>Lire(d,moi,fil));
            return moi;
        }
        static void Lire(Demande d,ManualResetEventSlim moi,Dispatcher fil){
            Faits f;
            try{f=Faits.Lire(d);}
            catch(Exception e){Journal.Erreur("Lecture de la première page",e);f=new Faits{Inconnu=true};}
            // Une autre lecture est partie depuis : celle-ci ne compte plus.
            lock(verrou)if(enCours==moi)faits=f;
            moi.Set();
            // Si la fenêtre l’a eue à temps, il n’y a plus rien à dire.
            fil.BeginInvoke(DispatcherPriority.Background,new Action(()=>{
                lock(verrou)if(faits!=f||donnee!=null&&f.Marque==donnee.Marque)return;
                dit=true;
                try{Dire();}finally{dit=false;}
            }));
        }
    }

    // Ce que la fenêtre demande de regarder.
    sealed class Demande {
        internal string Racine="",Logs="",FichierJeu="";    // la version choisie, ses journaux, et game-dir.txt
        internal bool R4,Mods,Joue;
        internal string Cle {get{return String.Join("|",Racine,Logs,FichierJeu,R4,Mods,Joue);}}
    }

    // Ce qui a été lu.
    sealed class Faits {
        internal bool Inconnu;              // la lecture a échoué : rien n’est affirmé
        internal Partie Session;            // la dernière partie finie, avec ou sans les mods ; rien : aucune
        internal bool ACompter;             // … et ses FPS ne sont pas encore comptés dans son journal
        internal string Jeu="";             // le dossier du jeu
        internal bool JeuLa=true, DisqueLa=true;
        internal List<string> Manques=new List<string>();
        internal Place Place=new Place();
        const string Exe="game_scarlett_master.exe";
        // Sous 1 Go, la copie de sécurité et les journaux d’une partie ne tiennent plus (ESTIMÉ : une partie avec mods a écrit 210 Mo).
        internal bool DisquePlein {get{return Place.Disque>=0&&Place.Disque<1;}}
        // Deux lectures de même marque montrent la même page.
        internal string Marque {get{
            return String.Join("|",Inconnu,Session==null?"":Session.Dossier+"*"+Session.Date.Ticks+"*"+Session.Fps.ToString(CultureInfo.InvariantCulture)+"*"+Session.Code,ACompter,Jeu,JeuLa,DisqueLa,
                String.Join("*",Manques),DisquePlein,Place.DisqueJuste,Place.MemoireJuste,Place.Gourmand);
        }}
        internal static Faits Lire(Demande d){
            var f=new Faits{Place=Place.Lire(d.Racine)};
            f.LireSession(d);f.LireJeu(d);
            if(d.R4)f.LireFichiers(d);
            return f;
        }
        void LireSession(Demande d){
            // Une partie normale range d’abord les journaux de la précédente dans « historique » : c’est là qu’elle est tant que le jeu tourne.
            Session=Partie.Lire(d.Logs,false)??Partie.Historique(d.Logs,3).FirstOrDefault();
            if(!d.R4)return;
            foreach(string m in ModsGpt.Parties(3)){
                if(Session!=null&&Copies.Date(m)<=Session.Date)return;
                bool comptee=FinMods.Comptee(m);
                if(d.Joue&&!comptee)continue;       // celle qui tourne n’est pas finie
                var p=comptee?Partie.Lire(m,true):null;
                ACompter=p==null;
                Session=p??new Partie{Dossier=m,Mods=true,EnLigne=OnlinePartie.Est(m),Normale=true,Date=Copies.Date(m)};
                return;
            }
        }
        static string Ecrit(string fichier){return !File.Exists(fichier)||new FileInfo(fichier).Length>2048?"":File.ReadAllText(fichier).Trim().Trim('\uFEFF').Trim();}
        static bool La(string dossier){return dossier.Length>0&&File.Exists(Path.Combine(dossier,Exe));}
        void LireJeu(Demande d){
            try{
                if(d.FichierJeu.Length==0)return;
                Jeu=Ecrit(d.FichierJeu);
                JeuLa=La(Jeu);
                DisqueLa=JeuLa||Jeu.Length<3||Jeu[1]!=':'||Directory.Exists(Jeu.Substring(0,2)+"\\");
            // Un chemin qui n’en est pas un ; ou un fichier tenu un instant par un autre programme, et là rien n’est affirmé.
            }catch(ArgumentException){JeuLa=false;}catch(IOException){}catch(UnauthorizedAccessException){}
        }
        // Ce que la partie vérifie avant de partir (MoteurTest.Inspect), ou le kit de mods. Un fichier tenu par un autre programme est là.
        void LireFichiers(Demande d){
            var l=!d.Mods?new[]{@"VODKA\vodka.exe",@"VODKA\D3D12\D3D12Core.dll",@"VODKA\bindings.ini",@"VODKA\dlss",@"VODKA\shader-replace","cache",@"data\"+Vodka.Titre+@"\settings.ini"}.Select(x=>Path.Combine(d.Racine,x)):
                new[]{ModsGpt.Moteur,ModsGpt.Menu};
            Manques=l.Where(x=>!File.Exists(x)&&!Directory.Exists(x)).Select(Path.GetFileName).ToList();
        }
        // Le jeu a changé de place : le joueur montre où il est.
        internal static void Montrer(string fichier,string exe){
            if(!String.Equals(Path.GetFileName(exe),Exe,StringComparison.OrdinalIgnoreCase)||!File.Exists(exe))
                throw new IOException(Langue.L("Ce n’est pas le fichier du jeu : cherche ","This is not the game file: look for ")+Exe+".");
            if(File.Exists(fichier))Gpt.Plain(fichier);
            Gpt.Atomic(fichier,new UTF8Encoding(true).GetPreamble().Concat(new UTF8Encoding(false).GetBytes(Path.GetDirectoryName(Path.GetFullPath(exe)))).ToArray());
        }
    }

    // La dernière partie, en trois petits textes. Les FPS sont ceux que le jeu calcule ; ceux que la carte ajoute sont dits à part.
    static class DerniereSession {
        static string L(string fr,string en){return Langue.L(fr,en);}
        internal static string Aucune {get{return L("Pas encore de session","No session yet");}}
        // Le dossier de la partie avec mods dont le launcher compte les images en ce moment. Rien : aucune.
        internal static string EnCompte;
        static bool Compte(Partie p){return p.Fps<=0&&p.Dossier!=null&&p.Dossier==EnCompte;}
        // « 28,9 FPS » ; « — » si la partie n’en a donné aucun, « … » s’ils arrivent.
        internal static string Fps(Partie p){return p==null?"":p.Fps>0?p.Fps.ToString("0.0",Langue.Culture)+" FPS":Compte(p)?"…":"—";}
        // « Aujourd’hui à 02:09, 30 min, avec les mods »
        internal static string Detail(Partie p){
            if(p==null)return Aucune;
            string q=p.Quand;
            return q.Substring(0,1).ToUpper(Langue.Culture)+q.Substring(1)+(p.Minutes>0?", "+p.Duree:"")+(p.Mods?p.Avec:L(", partie normale",", normal game"));
        }
        internal static string Bulle(Partie p){
            if(p==null)return L("Joue une première fois : le résumé apparaîtra ici.","Play once and the summary will show up here.");
            if(Compte(p))return L("Le launcher compte ses images. Encore quelques secondes.","The launcher is counting its frames. A few more seconds.");
            var l=new List<string>();
            if(p.Fps>0)l.Add(L("En moyenne, le jeu a calculé ","On average, the game rendered ")+p.Fps.ToString("0.0",Langue.Culture)+L(" images par seconde."," frames per second."));
            else l.Add(L("Cette partie n’a donné aucune mesure d’images.","This session gave no frame measurement."));
            if(p.Affiches>p.Fps+1)l.Add(L("Avec les images ajoutées par la carte, l’écran en montrait ","With the frames added by the card, the screen showed ")+p.Affiches.ToString("0",Langue.Culture)+".");
            if(p.Bas>0)l.Add(L("Dans les pires moments : ","At the worst moments: ")+p.Bas.ToString("0.0",Langue.Culture)+".");
            if(!p.Normale)l.Add(L("Le jeu s’est fermé tout seul.","The game closed on its own."));
            return String.Join(" ",l);
        }
    }

    // Peut-on jouer ? Sinon pourquoi, en une phrase, et le bouton qui règle le problème quand il y en a un.
    sealed class EtatJouer {
        internal string Cle="",Titre="",Phrase="",Bouton="",Couleur="Bon";
        internal bool Pret;                 // le grand bouton peut lancer la partie
        internal Action Regler;             // ce que fait « Bouton »
        static string L(string fr,string en){return Langue.L(fr,en);}
        static string Go(double x){return x.ToString(x<10?"0.0":"0",Langue.Culture)+L("\u00a0Go","\u00a0GB");}
        internal sealed class Moment {
            internal bool Charge=true,Joue,Attend,Occupe,Bloque,ManqueVc;
            internal IEnumerable<string> Manques=new string[0];     // ceux du paquet du jeu (Vodka.Lire)
            internal string Pilote="";                              // « » : assez récent
        }
        static EtatJouer Non(string cle,string couleur,string titre,string phrase,string bouton=""){return new EtatJouer{Cle=cle,Couleur=couleur,Titre=titre,Phrase=phrase,Bouton=bouton};}
        static EtatJouer Oui(string cle,string phrase,string bouton){return new EtatJouer{Pret=true,Cle=cle,Couleur=cle=="pret"?"Bon":cle=="diagnostic"?"Mauvais":"Alerte",Titre=L("Prêt à jouer","Ready to play"),Phrase=phrase,Bouton=bouton};}
        internal static EtatJouer De(Faits f,Moment m){
            string encore=L("Vérifier encore","Check again"), voir=L("Voir ce qui ne va pas","See what is wrong");
            if(m.Joue)return Non("partie","Bon",L("Partie en cours","Game running"),L("Bon jeu ! Le launcher se met en veille pendant ta partie.","Have fun! The launcher sleeps while you play."));
            if(!m.Charge||f==null)return Non("chargement","Alerte",L("Un instant…","One moment…"),L("Le launcher regarde si tout est là.","The launcher is checking that everything is there."));
            if(m.Occupe)return Non("occupe","Alerte",L("Un instant…","One moment…"),L("Le launcher finit ce qu’il fait. Le bouton revient tout seul.","The launcher is finishing a task. The button comes back by itself."));
            if(!f.Inconnu){
                if(!f.JeuLa&&f.Jeu.Length==0)return Non("absent","Mauvais",L("Jeu introuvable","Game not found"),L("Le launcher ne sait pas où est le jeu sur ce PC.","The launcher does not know where the game is on this PC."),L("Montrer où est le jeu","Show where the game is"));
                if(!f.JeuLa)return Non("absent","Mauvais",L("Jeu introuvable","Game not found"),!f.DisqueLa?L("Le disque "+f.Jeu.Substring(0,2)+" n’est plus là. Rebranche-le, ou montre où est le jeu.","Drive "+f.Jeu.Substring(0,2)+" is gone. Plug it back in, or show where the game is."):
                    L("Le jeu n’est plus dans "+f.Jeu+".","The game is no longer in "+f.Jeu+"."),L("Montrer où est le jeu","Show where the game is"));
                if(m.ManqueVc)return Non("composant","Mauvais",L("Il manque un composant","A component is missing"),L("Le jeu a besoin de Visual C++, un composant gratuit de Microsoft.","The game needs Visual C++, a free Microsoft component."),L("Le télécharger chez Microsoft","Get it from Microsoft"));
                var l=f.Manques.Concat(m.Manques.Select(x=>x.IndexOf(' ')<0?Path.GetFileName(x.TrimEnd('\\')):x)).Distinct(StringComparer.OrdinalIgnoreCase).ToList();
                if(l.Count>0)return Non("fichier","Mauvais",l.Count==1?L("Il manque un fichier","A file is missing"):L("Il manque "+l.Count+" fichiers",l.Count+" files are missing"),
                    L("Le jeu ne peut pas partir sans : ","The game cannot start without: ")+String.Join(", ",l.Take(3))+(l.Count>3?"…":"."),voir);
            }
            if(m.Attend)return Non("attente","Alerte",L("Encore quelques secondes","A few more seconds"),L("Un fichier du jeu est occupé : une partie finit de se fermer, ou une copie est en cours.","A game file is busy: a game is still closing, or a copy is running."),L("Réessayer","Try again"));
            var p=f.Place;
            string disque=L("le disque ","drive ")+p.Lecteur.TrimEnd(':');
            if(f.DisquePlein)return Non("disque","Mauvais",L("Disque plein","Drive full"),L("Il reste ","Only ")+Go(p.Disque)+L(" sur "," left on ")+disque+L(" : le jeu n’a plus la place d’écrire ses copies de sécurité.",": the game has no room left for its safety copies."),L("Faire de la place","Free up space"));
            // On peut jouer. Le plus gênant d’abord.
            if(m.Bloque)return Oui("diagnostic",L("Le diagnostic a trouvé quelque chose qui peut gêner le jeu.","The health check found something that may get in the way."),voir);
            if(m.Pilote.Length>0)return Oui("pilote",m.Pilote,L("Mettre à jour le pilote","Update the driver"));
            if(p.MemoireJuste)return Oui("memoire",L("Il reste ","Only ")+Go(p.Libre)+L(" de mémoire sur "," of memory left out of ")+Go(p.Total)+L(" : le jeu risque de saccader.",": the game may stutter.")+
                (p.Gourmand.Length>0?L(" Ferme "+p.Gourmand+" avant de jouer : il en prend "," Close "+p.Gourmand+" before playing: it uses ")+Go(p.Prend)+".":L(" Ferme ce qui ne te sert pas."," Close what you do not need.")),encore);
            if(p.DisqueJuste)return Oui("place",L("Il reste ","Only ")+Go(p.Disque)+L(" sur "," left on ")+disque+L(". Fais un peu de place : le jeu y garde ses copies de sécurité.",". Make some room: the game keeps its safety copies there."),L("Faire de la place","Free up space"));
            return Oui("pret","","");
        }
    }

    // La carte graphique du jeu, d’après ce que Windows a noté de ses cartes en démarrant. Rien de la carte n’est ouvert : en créer un objet
    // écrirait un profil au nom du launcher dans le pilote NVIDIA.
    static class CarteVideo {
        internal sealed class Carte {
            internal string Nom="",Fabricant="",Pilote="";      // « GeForce RTX 5080 », « nvidia », « 621.47 »
            internal DateTime? Date;
            internal long Memoire;
            internal bool Integree;                             // celle du processeur : le jeu prend l’autre quand il y en a une
            // Un avis, pas un refus : le jeu peut partir. Chez NVIDIA, 572.16 est le minimum conseillé par le launcher d’origine de VODKA (moins d’arrêts
            // de la carte, DLSS 4). Ailleurs, personne ne donne de minimum : au-delà d’un an, comme le diagnostic, « ancien ».
            internal string TropVieux(DateTime jour){
                Version v;
                if(Fabricant=="nvidia")return Version.TryParse(Pilote,out v)&&v<Mini?L("Le pilote de ta carte est trop vieux : tu as la version ","Your graphics driver is too old: you have version ")+Pilote+L(". À partir de la ",". From ")+Mini+L(", le jeu plante moins."," on, the game crashes less."):"";
                return Fabricant.Length>0&&Date!=null&&Date.Value.AddMonths(12)<jour?L("Le pilote de ta carte a plus d’un an. Un récent évite des pannes.","Your graphics driver is over a year old. A recent one avoids crashes."):"";
            }
            internal string Adresse {get{return new CarteGraphique{Fabricant=Fabricant}.AdressePilote;}}
        }
        static readonly Version Mini=new Version(572,16);
        const RegexOptions Sans=RegexOptions.IgnoreCase|RegexOptions.CultureInvariant;
        static string L(string fr,string en){return Langue.L(fr,en);}
        static readonly List<Action> suites=new List<Action>();
        static int etape;                   // 0 : jamais lue, 1 : en cours, 2 : lue
        static volatile Carte lue;
        internal static Carte Lue {get{return lue;}}
        internal static string Nom {get{var c=lue;return c==null?"":c.Nom;}}
        // Une seule fois. « fini » revient sur le fil qui l’a demandé ; plus rien ne revient une fois la carte connue.
        internal static void Lire(Action fini){
            var fil=Dispatcher.CurrentDispatcher;
            lock(suites){
                if(etape==2)return;
                if(fini!=null)suites.Add(()=>fil.BeginInvoke(fini));
                if(etape==1)return;
                etape=1;
            }
            ThreadPool.QueueUserWorkItem(rien=>{
                Carte c=null;
                try{c=DuJeu(Cartes());}catch(Exception e){Journal.Erreur("Nom de la carte graphique",e);}
                List<Action> l;
                lock(suites){lue=c??new Carte();etape=2;l=suites.ToList();suites.Clear();}
                foreach(var s in l)s();
            });
        }
        // Les essais donnent leur propre registre et leurs propres écrans.
        internal static Func<string,IDictionary<string,object>> Registre=LireCle;
        internal static Func<IEnumerable<string>> Ecrans=LireEcrans;
        static IDictionary<string,object> LireCle(string chemin){
            using(var m=RegistryKey.OpenBaseKey(RegistryHive.LocalMachine,RegistryView.Registry64))
            using(var c=m.OpenSubKey(chemin))return c==null?null:c.GetValueNames().ToDictionary(n=>n,n=>c.GetValue(n),StringComparer.OrdinalIgnoreCase);
        }
        static string Texte(IDictionary<string,object> v,string nom){
            object o;
            if(!v.TryGetValue(nom,out o))return "";
            var octets=o as byte[];
            return (octets!=null?Encoding.Unicode.GetString(octets):o as string??"").Trim('\0',' ');
        }
        static long Octets(IDictionary<string,object> v){
            foreach(string nom in new[]{"HardwareInformation.qwMemorySize","HardwareInformation.MemorySize"}){
                object o;
                if(!v.TryGetValue(nom,out o))continue;
                var b=o as byte[];
                long n=o is long?(long)o:o is int?(long)(uint)(int)o:b!=null&&b.Length>=8?BitConverter.ToInt64(b,0):b!=null&&b.Length>=4?BitConverter.ToUInt32(b,0):0;
                if(n>0)return n;
            }
            return 0;
        }
        // Les cartes présentes à ce démarrage. (La liste des pilotes installés garde aussi les cartes parties : elle n’est pas lue.)
        internal static List<Carte> Cartes(){
            var l=new List<Carte>();
            var la=Registre(@"HARDWARE\DEVICEMAP\VIDEO");
            var vues=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            if(la!=null)foreach(var e in la.OrderBy(x=>x.Key,StringComparer.OrdinalIgnoreCase)){
                var m=Regex.Match(e.Value as string??"",@"\A\\Registry\\Machine\\(System\\CurrentControlSet\\Control\\Video\\\{[0-9a-f-]{36}\})\\[0-9]{4}\z",Sans);
                if(!m.Success||!vues.Add(m.Groups[1].Value))continue;
                var v=Registre(m.Groups[1].Value+@"\0000");
                if(v==null)continue;
                string brut=Texte(v,"DriverDesc");
                if(brut.Length==0)brut=Texte(v,"HardwareInformation.AdapterString");
                if(brut.Length==0||Fausse.IsMatch(brut))continue;
                var c=Nommer(brut,Texte(v,"ProviderName")+" "+Texte(v,"MatchingDeviceId"));
                c.Memoire=Octets(v);c.Pilote=PiloteDe(c.Fabricant,Texte(v,"DriverVersion"));
                DateTime d;
                if(DateTime.TryParseExact(Texte(v,"DriverDate"),"M-d-yyyy",CultureInfo.InvariantCulture,DateTimeStyles.None,out d))c.Date=d;
                l.Add(c);
            }
            if(l.Count==0)l.AddRange(Ecrans().Where(n=>!Fausse.IsMatch(n)).Distinct(StringComparer.OrdinalIgnoreCase).Select(n=>Nommer(n,"")));
            return l;
        }
        // Comme le moteur : jamais celle du processeur s’il y en a une autre, puis celle qui a le plus de mémoire à elle.
        internal static Carte DuJeu(IEnumerable<Carte> l){return l.OrderBy(c=>c.Integree).ThenByDescending(c=>c.Memoire).FirstOrDefault();}
        static readonly Regex Fausse=new Regex(@"\A\s*\z|\b(virtual|remote|mirror|indirect|parsec|citrix|vmware|hyper-v|displaylink)\b|microsoft basic|basic (display|render)",Sans);
        // Radeon Graphics, Radeon 780M, Vega 8 Graphics ; chez Intel, tout sauf les Arc à lettre et trois chiffres (A770, B580).
        static readonly Regex Processeur=new Regex(@"radeon( hd)?( r[2-7])? graphics\z|radeon [0-9]{3}m\b|vega [0-9]+( graphics)?\z",Sans), ArcCarte=new Regex(@"\barc( pro)? [ab][0-9]{2,3}",Sans);
        internal static Carte Nommer(string brut,string indice){
            string s=Regex.Replace(Regex.Replace(brut,@"\((r|tm|c)\)|[®™©]"," ",Sans),@"\s+"," ").Trim(), tout=s+" "+indice;
            var c=new Carte{Fabricant=Regex.IsMatch(tout,@"nvidia|geforce|quadro|ven_10de",Sans)?"nvidia":Regex.IsMatch(tout,@"\b(amd|ati)\b|radeon|advanced micro|ven_1002",Sans)?"amd":Regex.IsMatch(tout,@"intel|ven_8086",Sans)?"intel":""};
            c.Integree=c.Fabricant=="amd"?Processeur.IsMatch(s):c.Fabricant=="intel"&&!ArcCarte.IsMatch(s);
            // GeForce, RTX et Radeon disent déjà la marque. « Laptop GPU » : il reste « Laptop ».
            c.Nom=Regex.Replace(Regex.Replace(s,@"\A(nvidia|amd|ati) (?=\S)","",Sans),@" gpu( \([0-9]+ ?gb\))?\z","",Sans);
            return c;
        }
        // Windows écrit 32.0.16.2147, NVIDIA écrit 621.47 : les cinq derniers chiffres.
        static string PiloteDe(string fabricant,string windows){
            string n=windows.Replace(".","");
            return fabricant!="nvidia"||n.Length<5?windows:n.Substring(n.Length-5,3)+"."+n.Substring(n.Length-2);
        }
        [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)]
        struct Ecran {
            internal int Taille;
            [MarshalAs(UnmanagedType.ByValTStr,SizeConst=32)] internal string Nom;
            [MarshalAs(UnmanagedType.ByValTStr,SizeConst=128)] internal string Carte;
            internal int Etat;
            [MarshalAs(UnmanagedType.ByValTStr,SizeConst=128)] internal string Id;
            [MarshalAs(UnmanagedType.ByValTStr,SizeConst=128)] internal string Chemin;
        }
        [DllImport("user32.dll",CharSet=CharSet.Unicode,EntryPoint="EnumDisplayDevicesW")]
        static extern bool EnumDisplayDevices(IntPtr rien,int numero,ref Ecran e,int options);
        // Le secours : le nom que Windows donne à chaque sortie d’écran, l’écran principal d’abord.
        static IEnumerable<string> LireEcrans(){
            var l=new List<Ecran>();
            for(int i=0;i<64;i++){
                var e=new Ecran{Taille=Marshal.SizeOf(typeof(Ecran))};
                if(!EnumDisplayDevices(IntPtr.Zero,i,ref e,0))break;
                if((e.Etat&1)!=0)l.Add(e);
            }
            return l.OrderByDescending(e=>(e.Etat&4)!=0).Select(e=>e.Carte??"").ToList();
        }
    }

    // Auto, clavier et souris, ou manette : un réglage du moteur, qui le lit à son départ. Un moteur qui ne le connaît pas n’a pas de choix à montrer.
    static class ChoixCommandes {
        internal const string Auto="auto", Clavier="clavier", Manette="manette", Reglage="LARP_HNH_COMMANDES";
        static readonly string[] Mots={Auto,Clavier,Manette};
        static string L(string fr,string en){return Langue.L(fr,en);}
        static string Fichier {get{return Path.Combine(Chemins.DonneesAppli,"commandes.txt");}}
        // Le moteur, sa taille et sa date, et sa réponse ; rien : elle se cherche en ce moment.
        static readonly Dictionary<string,Tuple<string,bool?>> vus=new Dictionary<string,Tuple<string,bool?>>(StringComparer.OrdinalIgnoreCase);
        static string Marque(string moteur){var f=new FileInfo(moteur);return f.Exists?f.Length+"|"+f.LastWriteTimeUtc.Ticks:"";}
        // La réponse tout de suite, quitte à lire tout le moteur : quand une partie part, jamais pour la fenêtre. Un moteur illisible : non.
        internal static bool Connait(string moteur){
            try{
                string marque=Marque(moteur);
                Tuple<string,bool?> v;
                lock(vus)if(vus.TryGetValue(moteur,out v)&&v.Item1==marque&&v.Item2!=null)return v.Item2.Value;
                bool oui=marque.Length>0&&Rendu.Dedans(moteur,Reglage);
                lock(vus)vus[moteur]=Tuple.Create(marque,(bool?)oui);
                return oui;
            }catch(Exception e){Journal.Erreur("Le moteur connaît-il le choix des commandes ?",e);}
            lock(vus)vus.Remove(moteur);
            return false;
        }
        // Le moteur de la prochaine partie : celui des mods s’ils sont allumés. Les vieilles versions du jeu ne lisent pas ce choix.
        static string MoteurDe(PaquetVodka p){
            if(p==null)return null;
            if(Chemins.Memes(p.Dossier,ModsGpt.Dossier))return ModsGpt.Moteur;
            if(!Chemins.Memes(p.Dossier,CommunR4.Workspace))return null;
            try{if(ModsGpt.Actifs(ModsGpt.Lire()))return ModsGpt.Moteur;}catch(IOException){}catch(UnauthorizedAccessException){}
            return p.Exe;
        }
        // Faux : la ligne ne se montre pas. La première fois, le moteur (100 Mo) se lit sur un fil à part ; s’il connaît le choix, « Accueil.Change » le dit.
        internal static bool Possible(PaquetVodka p){
            string moteur=MoteurDe(p);
            if(moteur==null)return false;
            try{
                string marque=Marque(moteur);
                lock(vus){
                    Tuple<string,bool?> v;
                    if(vus.TryGetValue(moteur,out v)&&v.Item1==marque)return v.Item2==true;
                    vus[moteur]=Tuple.Create(marque,(bool?)null);
                }
            }catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
            var fil=Dispatcher.CurrentDispatcher;
            ThreadPool.QueueUserWorkItem(rien=>{if(Connait(moteur))fil.BeginInvoke(new Action(Accueil.Dire));});
            return false;
        }
        static string Choix {get{
            try{
                var f=new FileInfo(Fichier);
                string m=f.Exists&&f.Length<32?File.ReadAllText(f.FullName).Trim():"";
                return Mots.Contains(m)?m:Auto;
            }catch(IOException){return Auto;}catch(UnauthorizedAccessException){return Auto;}
        }}
        internal static string Lire(PaquetVodka p){return Possible(p)?Choix:Auto;}
        internal static void Choisir(PaquetVodka p,string choix){
            if(!Mots.Contains(choix)||!Possible(p))throw new IOException(L("Cette version du jeu ne connaît pas ce choix.","This version of the game does not know this choice."));
            if(LancementVodka.VodkaTourne())throw new IOException(L("Quitte la partie d’abord : le jeu lit ce choix quand il démarre.","Quit the game first: it reads this choice when it starts."));
            if(choix==Choix)return;
            try{
                if(File.Exists(Fichier))Gpt.Plain(Fichier);
                Gpt.Atomic(Fichier,Encoding.ASCII.GetBytes(choix));
            }catch(UnauthorizedAccessException e){throw new IOException(L("Windows refuse de retenir ce choix.","Windows will not let this choice be saved."),e);}
        }
        // Ce que fait chaque mot dans le moteur (hnh_commandes.rs).
        internal static string Phrase(string choix){
            return choix==Clavier?L("Le jeu ignore les manettes. Ses icônes sont celles du clavier.","The game ignores controllers. Its icons are the keyboard ones."):
                choix==Manette?L("Dès que tu touches la manette, le jeu n’écoute plus qu’elle. Si elle s’éteint, le clavier reprend.","Once you touch the controller, the game listens to nothing else. If it turns off, the keyboard is back."):
                L("Clavier, souris et manette marchent ensemble. Les icônes suivent ce que tu touches.","Keyboard, mouse and controller all work together. The icons follow what you touch.");
        }
        // La partie normale : appelé par CommunR4.Configurer. « Auto » n’ajoute rien.
        internal static void Poser(StringDictionary env,PaquetVodka p){
            string c=Choix;
            if(c!=Auto&&Connait(p.Exe))env[Reglage]=c;
        }
    }

    sealed partial class VuePrincipale {
        // (« Accueil.Change » refait la page : Cadre.cs.)
        Demande DemandeAccueil(){
            bool r4=EnEssai&&selection==MoteurTest.V1943R4;
            var p=PaquetChoisi;
            return new Demande{Racine=p==null?"":p.Dossier,Logs=EnEssai?selection.Logs:BilanPath,FichierJeu=FichierJeu,R4=r4,Mods=r4&&ModsActifs,Joue=E.JeuLance||jeuVu};
        }
        // Là où cette version lit le dossier du jeu (MoteurTest.Inspect).
        string FichierJeu {get{return Path.Combine(Gpt.Pack(EnEssai&&!selection.Dual?Gpt.Root:Gpt.ProfileRoot),"game-dir.txt");}}
        // La plus récente partie finie, avec ou sans les mods. Rien : aucune, ou pas encore lue (la page se refait dès qu’elle l’est).
        Partie DernierePartie(){
            var f=Accueil.Prendre(DemandeAccueil());
            if(f==null)return null;
            // Ses images se comptent une fois pour toutes dans son journal ; la page se refait à la fin du compte. Un journal illisible : rien de plus.
            if(f.ACompter)RelireMods();
            DerniereSession.EnCompte=f.ACompter&&relecture?f.Session.Dossier:null;
            return f.Session;
        }
        // Un choix qui ne ferait rien ne se montre pas.
        bool CommandesAuChoix {get{return ChoixCommandes.Possible(PaquetChoisi);}}
        EtatJouer EtatPartie(){
            var d=DemandeAccueil();
            var f=Accueil.Prendre(d);
            var p=PaquetActif;
            var e=EtatJouer.De(f,new EtatJouer.Moment{Charge=E.Charge,Joue=d.Joue,Attend=VersionOccupee,Occupe=E.Occupe,Pilote=PiloteTropVieux,Bloque=E.Diag!=null&&E.Diag.Nombre(Gravite.Bloque)>0,
                ManqueVc=p!=null&&p.ManqueVc,Manques=p==null?new List<string>():p.Manques});
            switch(e.Cle){
                case "absent":e.Regler=MontrerJeu;break;
                case "composant":e.Regler=()=>Ouvrir(InstallUnClic.LienVcRedist);break;
                case "fichier":case "diagnostic":e.Regler=()=>Aller(3);break;
                case "attente":e.Regler=AuRetour;break;
                case "disque":case "place":e.Regler=OuvrirStockage;break;
                case "memoire":e.Regler=()=>Rafraichir();break;
                case "pilote":e.Regler=()=>Ouvrir(CarteVideo.Lue.Adresse);break;
            }
            return e;
        }
        // Rien tant que la carte n’est pas lue (CarteVideo.Lire, demandé par la page).
        static string PiloteTropVieux {get{var c=CarteVideo.Lue;return c==null?"":c.TropVieux(DateTime.Today);}}
        // La page « Stockage » de Windows, à son clic.
        void OuvrirStockage(){
            try{Process.Start(new ProcessStartInfo("ms-settings:storagesense"){UseShellExecute=true});}
            catch(Exception e){Dire(L("Windows n’ouvre pas sa page « Stockage » : ","Windows will not open its “Storage” page: ")+e.Message,"Alerte");}
        }
        void MontrerJeu(){
            if(VerrouVersion)return;
            var d=new Microsoft.Win32.OpenFileDialog{Title=L("Dans le dossier du jeu, choisis game_scarlett_master.exe","In the game folder, pick game_scarlett_master.exe"),Filter=L("Le jeu","The game")+"|game_scarlett_master.exe",CheckFileExists=true};
            if(d.ShowDialog()!=true)return;
            try{Faits.Montrer(FichierJeu,d.FileName);}
            catch(Exception e){Dire(e.Message,"Alerte");return;}
            Horizon.LireVodka(E);Rafraichir();
            Dire(L("Le launcher a retrouvé le jeu.","The launcher found the game again."),"Bon");
        }
    }
}
