// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;

namespace Hnh {
    // Le HNH Club, sans fenêtre : ce qu'il lit sur ce PC, et les mots de sa zone d'état. (La page est dans VueClub.cs.)
    static class Club1160 {
        static string L(string fr,string en){return Langue.L(fr,en);}

        // ---------- Un code d'invitation ----------

        static readonly Regex Forme=new Regex(@"\AHNH1[0-9A-HJKMNP-TV-Z]{60,508}\z",RegexOptions.CultureInvariant);
        static readonly char[] Autour="\"'«»“”`*_.,;:()[]<>|".ToCharArray();
        // Un code entier, seul ou au milieu d'un message. Vide : il n'y en a pas, et rien d'autre du texte n'est gardé.
        internal static string Code(string texte){
            if(String.IsNullOrEmpty(texte)||texte.Length>4096)return "";
            foreach(string mot in new[]{texte}.Concat(texte.Split((char[])null,StringSplitOptions.RemoveEmptyEntries))){
                string net=OnlineRapide.Nettoyer(mot.Trim().Trim(Autour)).ToUpperInvariant();
                if(Forme.IsMatch(net))return net;
            }
            return "";
        }

        // L'identifiant d'un ami, seul ou au milieu d'un message. Deux différents dans le même texte : aucun, on ne devine pas.
        static readonly Regex FormeId=new Regex(@"(?<![0-9A-Za-z])[0-9a-f]{64}(?![0-9A-Za-z])",RegexOptions.CultureInvariant);
        internal static string Identifiant(string texte){
            if(String.IsNullOrEmpty(texte)||texte.Length>4096)return "";
            var vus=FormeId.Matches(texte.ToLowerInvariant()).Cast<Match>().Select(m=>m.Value).Distinct().Take(2).ToList();
            return vus.Count==1?vus[0]:"";
        }

        // ---------- Où en est la partie ----------

        // Etat : -1 rien encore, 0 fermé, 1 ouverture, 2 hôte, 3 connexion, 4 invité, 5 lien perdu.
        internal struct Salon {internal int Etat,Joueurs;}
        // Le menu du jeu écrit une ligne toutes les cinq secondes. Seul ce qui suit le départ compte : le journal garde la partie d'avant.
        internal sealed class Suivi {
            static readonly Regex Ligne=new Regex(@"^\[[0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3}\] .{0,180}?hnh_suivi t=[0-9]{1,10} hot=[01] nb=([0-4]) etat=([0-5]) ",RegexOptions.CultureInvariant);
            const int Queue=1<<16;
            readonly string fichier;
            readonly DateTime depart=DateTime.UtcNow;
            long debut;
            bool ouvert;
            internal Suivi(string fichier){
                this.fichier=fichier;
                try{var f=new FileInfo(fichier);debut=f.Exists?f.Length:0;}catch(IOException){}catch(UnauthorizedAccessException){}
            }
            internal double Secondes {get{return (DateTime.UtcNow-depart).TotalSeconds;}}
            internal Salon Lire(){
                var rien=new Salon{Etat=-1};
                try{
                    if(!File.Exists(fichier)||!DetectionLocale.Local(fichier))return rien;
                    using(var f=new FileStream(fichier,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete)){
                        if(f.Length<debut)debut=0;                  // (le jeu a recommencé son journal)
                        f.Position=Math.Max(debut,f.Length-Queue);
                        var b=new byte[(int)Math.Min(Queue,f.Length-f.Position)];
                        int n=0,k;
                        while(n<b.Length&&(k=f.Read(b,n,b.Length-n))>0)n+=k;
                        foreach(string l in Encoding.UTF8.GetString(b,0,n).Split('\n').Reverse()){
                            var m=l.Length>1024?Match.Empty:Ligne.Match(l);
                            if(!m.Success)continue;
                            var s=new Salon{Joueurs=m.Groups[1].Value[0]-'0',Etat=m.Groups[2].Value[0]-'0'};
                            if(s.Etat>=2)ouvert=true;
                            // Fermé, mais jamais ouvert : le jeu charge encore.
                            return s.Etat==0&&!ouvert?rien:s;
                        }
                    }
                }catch(IOException){}catch(UnauthorizedAccessException){}
                return rien;
            }
        }

        // ---------- Reprendre après un arrêt brutal ----------

        internal const int RepriseMax=1800;     // le service ne reprend plus une partie arrêtée depuis plus de trente minutes
        internal sealed class Reprise {
            internal bool Hote;
            internal double Secondes;           // depuis le dernier signe de vie de la partie
            internal string Titre {get{
                int n=(int)Math.Round(Secondes/60);
                return Secondes<60?L("Ta partie s’est arrêtée il y a moins d’une minute","Your session stopped less than a minute ago"):
                    L("Ta partie s’est arrêtée il y a "+n+" min","Your session stopped "+n+" min ago");
            }}
            // Leur jeu cherche l'hôte un quart d'heure, et le mien met deux ou trois minutes à charger.
            const double Cherchent=720;
            internal string Aide {get{return !Hote?L("Tu reprends ta place.","You get your place back."):Secondes<Cherchent?L("Tes amis encore en jeu te retrouvent tout seuls.","Friends still in the game find you again by themselves."):
                L("Tes amis doivent quitter leur jeu, puis cliquer sur « Rejoindre à nouveau ».","Your friends need to quit their game, then click “Join again”.");}}
        }
        // La réponse à « reprise », lue il y a « age » secondes. Rien : pas de partie à reprendre, ou un service qui ne connaît pas cette demande.
        internal static Reprise LireReprise(OnlineReponse r,double age=0){
            if(r==null||!r.Ok||!Online.Oui(r.R,"possible"))return null;
            string faire=Online.Mot(r.R,"faire");
            int s;
            if(faire!="creer"&&faire!="rejoindre"||!Int32.TryParse(Online.Mot(r.R,"il_y_a_s"),NumberStyles.None,CultureInfo.InvariantCulture,out s)||s+age>RepriseMax)return null;
            return new Reprise{Hote=faire=="creer",Secondes=s+Math.Max(0,age)};
        }

        // ---------- Les mots de la préparation ----------

        // Ses étapes nomment des fichiers, en français seulement : ici, une phrase simple. (Le détail va dans le journal du launcher.)
        internal static string Avancee(string brut){
            return (brut??"").StartsWith("Téléchargement",StringComparison.Ordinal)?L("Téléchargement en cours : laisse le launcher ouvert.","Downloading: keep the launcher open."):
                L("Tes fichiers se vérifient ; s’il en manque un, il se télécharge.","Checking your files; anything missing gets downloaded.");
        }
        const string Reseau="Un téléchargement n’a pas abouti. Vérifie ta connexion Internet, puis clique sur « Réessayer ».";
        // Pourquoi elle s'est arrêtée. (Gardé en français ; Bilan le dit dans la langue du launcher.)
        internal static string Cause(Exception e){
            for(var x=e;x!=null;x=x.InnerException)if(x is ReseauCoupe||x is System.Net.WebException)return Reseau;
            return e.Message;
        }
        // Les phrases de RuntimesXS.cs et d'OnlineXS.cs qui n'existent qu'en français.
        internal static readonly string[] Preparation={
            Reseau,"A download did not finish. Check your Internet connection, then click “Try again”.",
            "R8 PC demande un processeur x64 compatible AVX2.","The processor in this PC does not have AVX2, which the online game needs.",
            "DirectX 12 prêt.","DirectX 12 ready.",
            "Carte non détectée. Vérification du mode FSR.","Graphics card not detected. Checking FSR.",
            "DLSS prêt.","DLSS ready.",
            "DLSS indisponible.","DLSS unavailable.",
            "DLSS-G non proposé sur cette carte.","DLSS-G not offered on this graphics card.",
            "DLSS-G vérifié. Jusqu’à ×4 selon le pilote.","DLSS-G verified. Up to ×4 depending on the driver.",
            "DLSS-G vérifié. Jusqu’à ×2 selon le pilote.","DLSS-G verified. Up to ×2 depending on the driver.",
            "Préparation de DLSS-G différée. Réessaie hors partie.","DLSS-G setup postponed. Try again outside a game.",
            "DLSS-G indisponible. Réessaie la préparation du module NVIDIA.","DLSS-G unavailable. Try preparing the NVIDIA module again.",
            "FSR prêt.","FSR ready.",
            "FSR indisponible.","FSR unavailable.",
            "FSR de secours indisponible.","Backup FSR unavailable."};
        internal static string Bilan(string brut){
            string t=(brut??"").Trim();
            // (Cette phrase d'OnlineXS.cs nomme un bouton que le launcher n'a plus.)
            if(t.IndexOf("Préparer DirectX 12",StringComparison.Ordinal)>=0)
                return L("Un fichier de DirectX 12 manque ou a changé. Clique sur « Réessayer ».","A DirectX 12 file is missing or has changed. Click “Try again”.");
            if(!Langue.Anglais)return t;
            for(int i=0;i<Preparation.Length;i+=2)t=t.Replace(Preparation[i],Preparation[i+1]);
            t=Langue.F(t);
            return Langue.Francais(t)?"The online game files could not be checked. Click “Try again”. The reason is in the launcher log.":t;
        }

        // ---------- Les dernières soirées ----------

        internal sealed class Soiree {internal DateTime Date;internal double Minutes;internal int Joueurs;}
        static readonly Regex NomPartie=new Regex(@"\A[0-9]{8}-[0-9]{6}(?:-|\z)",RegexOptions.CultureInvariant);
        // Les plus récentes d'abord. Une partie dont le salon ne s'est jamais ouvert n'y est pas.
        internal static List<Soiree> Soirees(string foyer,int combien){
            var liste=new List<Soiree>();
            try{
                string racine=Path.Combine(foyer,"parties");
                if(!DetectionLocale.Local(racine))return liste;
                foreach(string d in Directory.EnumerateDirectories(racine).Where(x=>NomPartie.IsMatch(Path.GetFileName(x)))
                    .OrderByDescending(x=>Path.GetFileName(x),StringComparer.Ordinal).Take(80)){
                    var s=UneSoiree(d);
                    if(s!=null)liste.Add(s);
                    if(liste.Count>=combien)break;
                }
            }catch(IOException){}catch(UnauthorizedAccessException){}
            return liste;
        }
        // Dans suivi-online.csv, que le launcher écrit à la fin de chaque partie : rien que des nombres.
        static Soiree UneSoiree(string dossier){
            string f=Path.Combine(dossier,"suivi-online.csv");
            if(!DetectionLocale.Local(f)||new FileInfo(f).Length>16<<20)return null;
            long debut=-1,fin=-1;int joueurs=0;
            foreach(string l in File.ReadLines(f)){
                var c=l.Split(',');
                long t;int nb;
                if(c.Length<5||c[4]!="2"&&c[4]!="4"||!Int64.TryParse(c[1],NumberStyles.None,CultureInfo.InvariantCulture,out t)||
                    !Int32.TryParse(c[3],NumberStyles.None,CultureInfo.InvariantCulture,out nb)||nb<1||nb>4)continue;
                if(debut<0)debut=t;
                fin=t;joueurs=Math.Max(joueurs,nb);
            }
            if(joueurs==0)return null;
            double minutes=((fin-debut)&0xFFFFFFFFL)/60000.0;       // (l'horloge du jeu repart de zéro après 49 jours)
            return new Soiree{Date=Copies.Date(dossier),Minutes=minutes<=1440?minutes:0,Joueurs=joueurs};
        }

        // ---------- Le Club est-il relié ? ----------

        internal enum Lien {Inconnu,SansAccord,Connexion,Coupe,Cache,Relie,Ailleurs}
        internal static string DireLien(Lien l){
            switch(l){
                case Lien.SansAccord:return L("Connecte-toi pour voir qui est là.","Connect to see who is here.");
                case Lien.Connexion:return L("Connexion au HNH Club…","Connecting to HNH Club…");
                case Lien.Coupe:return L("Pas de réponse. Vérifie ta connexion Internet ; le HNH Club réessaie tout seul.","No answer. Check your Internet connection; HNH Club keeps trying by itself.");
                case Lien.Cache:return L("Tu apparais absent : tes amis ne te voient pas, et tu ne les vois pas.","You appear away: your friends do not see you, and you do not see them.");
                case Lien.Relie:return L("Connecté au HNH Club.","Connected to HNH Club.");
                case Lien.Ailleurs:return L("Le HNH Club est déjà ouvert dans un autre launcher. Ferme l’autre.","HNH Club is already open in another launcher. Close the other one.");
                default:return L("Disponible après la préparation.","Available after getting ready.");
            }
        }

        // ---------- La zone d'état : où on en est, et quoi faire ----------

        // Ce que la page sait. Aucun code et aucun identifiant : ces mots s'affichent.
        internal sealed class Situation {
            internal bool Allume=true,JeuTrouve=true,Pret,Prepare,Echec,ManqueVc,AutreJeu,Occupe;
            internal bool EnPartie,Hote,Code,Regler,Revenir,Reprise;
            internal int Phase=-1,Joueurs;
            internal int? Fin;                  // le code de sortie de la partie qui vient de finir
            internal double Secondes;           // depuis le départ du jeu
            internal string Detail="",Envie="",Demande="",Invitation="",TitreSouci="",Souci="",GesteSouci="";
            internal string Attend="";          // l'ami dont l'invitation n'a pas encore de réponse
            internal Lien Lien;                 // le Club est-il relié ?
            internal int Amis,Presents;
            internal string Ouverte="";         // l'ami chez qui l'on peut entrer
        }
        internal sealed class Etat {
            internal string Couleur,Titre,Phrase;
            internal int Etape;                 // 0 : rien en route ; 1 préparation, 2 lancement, 3 ouverture ou attente, 4 dans la partie
            internal string[] Gestes;
            internal string Marque {get{return String.Join("|",new[]{Couleur,Titre,Phrase,Etape.ToString()}.Concat(Gestes));}}
        }
        static Etat Dit(string couleur,string titre,string phrase,int etape,params string[] gestes){
            return new Etat{Couleur=couleur,Titre=titre,Phrase=phrase,Etape=etape,Gestes=gestes};
        }
        internal static string Joueurs(int n){return n+(n>1?L(" joueurs"," players"):L(" joueur"," player"));}
        internal const double Long=240;         // secondes sans nouvelles du jeu avant de dire quoi faire
        internal static Etat Decrire(Situation s){
            if(!s.Allume)return Dit("Doux",L("Le HNH Club est éteint","HNH Club is turned off"),L("Allume-le pour jouer avec tes amis.","Turn it on to play with your friends."),0,"allumer");
            if(s.EnPartie)return s.Hote?Hote(s):Invite(s);
            string vers=s.Invitation.Length>0?L("Tu rejoins ","Joining ")+s.Invitation+"…":"";
            // Un clic attend : la partie part toute seule dès que c'est possible, et il s'annule.
            bool suivra=s.Envie.Length>0||vers.Length>0;
            string apres=suivra?L(" Le jeu se lancera tout seul juste après."," The game will start by itself right after."):"";
            Func<string[],string[]> avec=g=>suivra?g.Concat(new[]{"annuler"}).ToArray():g;
            if(s.Demande.Length>0)return Dit("Accent",s.Demande,L("Le jeu se lancera tout seul juste après.","The game will start by itself right after."),1,"annuler");
            if(s.Prepare)return Dit("Accent",vers.Length>0?vers:L("Préparation…","Getting ready…"),(suivra?apres.Trim():L("Tu n’as rien à faire.","Nothing for you to do."))+" "+Langue.F(s.Detail),suivra?1:0,avec(new string[0]));
            if(s.AutreJeu&&vers.Length>0)return Dit("Accent",vers,L("Enregistre ta partie, puis quitte le jeu : tu rejoins ton ami aussitôt.","Save your game, then quit it: you join your friend right after."),1,"annuler");
            if(s.AutreJeu)return Dit("Alerte",L("Le jeu est déjà ouvert","The game is already running"),L("Ferme-le, puis reviens ici pour jouer avec tes amis.","Close it, then come back here to play with your friends."),0,avec(new string[0]));
            if(s.Occupe)return Dit("Accent",L("Le launcher travaille…","The launcher is busy…"),L("Les boutons reviennent dès que c’est fini.","The buttons come back as soon as it is done."),0);
            if(!s.JeuTrouve)return Dit("Alerte",L("Où est ton jeu ?","Where is your game?"),
                L("Choisis le dossier qui contient game_scarlett_master.exe. Une seule fois suffit.","Pick the folder that contains game_scarlett_master.exe. Once is enough.")+apres,0,avec(new[]{"dossier"}));
            if(s.ManqueVc)return Dit("Alerte",L("Il manque un composant Microsoft","A Microsoft component is missing"),
                L("Installe Microsoft Visual C++ x64, puis rouvre le launcher.","Install Microsoft Visual C++ x64, then reopen the launcher."),0,avec(new[]{"vc","reessayer"}));
            if(s.Echec)return Dit("Alerte",L("La préparation s’est arrêtée","Getting ready stopped"),Langue.F(s.Detail),0,avec(new[]{"reessayer","reglages"}));
            if(vers.Length>0)return Dit("Accent",vers,s.Regler?L("Règle ce que tu veux dans « Plus de réglages », puis clique sur « Rejoindre ».","Change what you want in “More settings”, then click “Join”."):
                L("Le jeu se lancera tout seul.","The game will start by itself."),1,s.Regler?new[]{"regle","annuler"}:new[]{"annuler"});
            if(s.Souci.Length>0)return Dit("Alerte",s.TitreSouci,s.Souci,0,s.GesteSouci.Length>0?new[]{s.GesteSouci}:new string[0]);
            // (Une partie à reprendre a déjà son grand bouton.)
            var suite=s.Revenir&&!s.Reprise?new[]{"revenir","oublier"}:new string[0];
            if(s.Fin!=null&&s.Fin!=0)return Dit("Alerte",L("Le jeu s’est fermé tout seul","The game closed by itself"),
                s.Reprise?L("Clique sur « Reprendre la partie » pour y retourner. Ta progression a une copie d’avant la partie.","Click “Resume the session” to go back. Your progress has a copy from before the session."):
                    L("Ta progression a une copie d’avant la partie. Relance ; si ça recommence, ouvre le bilan.","Your progress has a copy from before the session. Start again; if it happens again, open the report."),0,suite.Concat(new[]{"bilan"}).ToArray());
            if(s.Fin!=null)return Dit("Bon",L("Partie terminée","Session over"),L("Ta progression en ligne reste sur ce PC.","Your online progress stays on this PC."),0,suite);
            if(!s.Pret)return Dit("Accent",L("Vérification du PC…","Checking this PC…"),L("Tu n’as rien à faire.","Nothing for you to do."),0);
            if(s.Attend.Length>0)return Dit("Accent",s.Attend+L(" t’attend"," is waiting for you"),L("Clique sur « Rejoindre » pour entrer dans sa partie.","Click “Join” to enter their session."),0);
            if(s.Ouverte.Length>0)return Dit("Bon",s.Ouverte+L(" a une partie ouverte"," has an open session"),L("Clique sur « Rejoindre » à côté de son nom.","Click “Join” next to their name."),0,suite);
            if(s.Presents>0)return Dit("Bon",s.Presents==1?L("Un ami est connecté","One friend is online"):s.Presents+L(" amis sont connectés"," friends are online"),L("Clique sur « Inviter » : ta partie s’ouvre, et l’invitation part toute seule.","Click “Invite”: your session opens, and the invitation goes out by itself."),0,suite);
            if(s.Lien==Lien.Cache)return Dit("Doux",L("Tu apparais absent","You appear away"),L("Tes amis ne te voient pas, et aucune invitation n’arrive.","Your friends do not see you, and no invitation comes in."),0,suite.Concat(new[]{"visible"}).ToArray());
            if(s.Lien==Lien.Relie&&s.Amis>0)return Dit("Doux",L("Aucun ami connecté","No friend online"),L("Crée une partie : tes amis la verront dès qu’ils ouvriront leur launcher.","Create a session: your friends will see it as soon as they open their launcher."),0,suite);
            // (Pas relié : le launcher ne sait pas qui joue, il ne dit donc pas que personne ne joue.)
            return Dit("Doux",s.Lien==Lien.Inconnu||s.Lien==Lien.Relie?L("Personne ne joue en ce moment","Nobody is playing right now"):L("Prêt à jouer","Ready to play"),
                suite.Length>0?L("La partie de ton ami est peut-être encore ouverte.","Your friend’s session may still be open."):L("Crée une partie, ou rejoins un ami.","Create a session, or join a friend."),0,suite);
        }
        static string Patience(Situation s,string phrase){
            return s.Secondes<Long?phrase:L("C’est plus long que d’habitude. Regarde la fenêtre du jeu ; s’il est bloqué, ferme-le et recommence.","This is taking longer than usual. Look at the game window; if it is stuck, close it and start again.");
        }
        static Etat Hote(Situation s){
            if(s.Phase==5||s.Phase==0)return Dit("Alerte",L("Ta partie en ligne est fermée","Your online session is closed"),L("Quitte le jeu, puis crée une nouvelle partie ici.","Quit the game, then create a new session here."),0);
            if(s.Code)return Dit("Bon",L("Ta partie est ouverte","Your session is open")+(s.Joueurs>0?"   ·   "+Joueurs(s.Joueurs)+L(" sur 4"," of 4"):""),
                L("Invite un ami d’un clic, ou envoie-lui l’invitation en privé.","Invite a friend with one click, or send them the invitation privately."),4,"copier");
            if(s.Phase>=1)return Dit("Accent",L("Ouverture de la partie…","Opening the session…"),L("L’invitation arrive dans un instant.","The invitation will be ready in a moment."),3,"copier");
            return Dit("Accent",L("Le jeu se lance…","The game is starting…"),Patience(s,L("Laisse-le charger. L’invitation se prépare toute seule.","Let it load. The invitation gets ready by itself.")),2,"copier");
        }
        static Etat Invite(Situation s){
            if(s.Phase==5||s.Phase==0)return Dit("Alerte",L("Tu n’es plus dans la partie","You are no longer in the session"),L("Quitte le jeu : ici, un clic suffit pour rejoindre à nouveau.","Quit the game: here, one click is enough to join again."),0);
            if(s.Phase==4)return Dit("Bon",L("Tu es dans la partie","You are in the session")+(s.Joueurs>0?"   ·   "+Joueurs(s.Joueurs):""),L("En jeu, la touche F4 ouvre le menu en ligne.","In game, press F4 for the online menu."),4);
            if(s.Phase>=1)return Dit("Accent",L("En attente de l’hôte…","Waiting for the host…"),L("Rien ne bouge ? Demande à ton ami si sa partie est encore ouverte.","Nothing happening? Ask your friend if their session is still open."),3);
            return Dit("Accent",L("Le jeu se lance…","The game is starting…"),Patience(s,L("Laisse-le charger. Tu rejoindras ton ami tout seul.","Let it load. You will join your friend automatically.")),2);
        }
        internal static string[] Etapes(bool hote){
            return new[]{L("Préparation","Getting ready"),L("Lancement","Starting"),hote?L("Ouverture","Opening"):L("En attente de l’hôte","Waiting for the host"),L("Dans la partie","In the session")};
        }

        // L'arrêt au chargement, sans le code technique qui l'ouvre : il reste dans le bilan.
        internal static string Arret(string dit){
            int i=(dit??"").IndexOf(" · ",StringComparison.Ordinal);
            return i<0?dit??"":dit.Substring(i+3);
        }

        // ---------- Le monde partagé ----------

        // 0 : chacun ses passants ; 1 : les mêmes passants ; 2 : les mêmes passants et la même circulation.
        internal static string Monde(int niveau){
            return niveau>=2?L("Mêmes PNJ et même circulation pour tous : oui","Same people and same traffic for everyone: yes"):
                niveau==1?L("Mêmes PNJ pour tous : oui. Circulation : chacun la sienne.","Same people for everyone: yes. Traffic: each player has their own."):
                L("Mêmes PNJ et même circulation pour tous : non","Same people and same traffic for everyone: no");
        }
    }
}
