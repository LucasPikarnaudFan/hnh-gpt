// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;

namespace Hnh {
    // Les copies de sécurité de la version choisie : avant chaque partie, « data » est recopié dans « avant-test\<date>-<marque> ».
    // La progression est le seul dossier « saves » : revenir à une copie ne touche ni aux réglages, ni aux touches.
    static class Copies {
        static string L(string fr,string en){return Langue.L(fr,en);}
        static readonly Regex Nom=new Regex(@"\A[0-9]{8}-[0-9]{6}-[0-9a-f]{6}\z",RegexOptions.CultureInvariant);
        internal static string Dossier(string racine){return Path.Combine(racine,"avant-test");}
        static string Voisin(string racine,string nom){return Path.Combine(racine,"data",Vodka.Titre,nom);}
        // Une copie est rangée comme la partie : la même adresse sert aux deux.
        internal static string Progression(string racine){return Voisin(racine,"saves");}
        // La dernière fois que le jeu a sauvegardé là ; rien sans aucune sauvegarde.
        internal static DateTime? Sauvegarde(string racine){
            DateTime? derniere=null;
            try{
                string saves=Progression(racine);
                if(Directory.Exists(saves))foreach(string f in Directory.EnumerateFiles(saves,"*",SearchOption.AllDirectories).Take(5000)){
                    var t=File.GetLastWriteTime(f);
                    if(derniere==null||t>derniere)derniere=t;
                }
            }catch(IOException){}catch(UnauthorizedAccessException){}
            return derniere;
        }
        // Le nom d’une copie commence par sa date : 20261228-151013…
        internal static DateTime Date(string copie){
            DateTime d;
            string n=Path.GetFileName(copie);
            return n.Length>=15&&DateTime.TryParseExact(n.Substring(0,15),"yyyyMMdd-HHmmss",CultureInfo.InvariantCulture,DateTimeStyles.None,out d)?d:Directory.GetLastWriteTime(copie);
        }
        // Les plus récentes d’abord. Une copie sans sauvegarde, ou coupée avant d’avoir fini « saves », n’y est pas : « storage » vient après.
        internal static List<string> Liste(string racine){
            try{
                string ici=Dossier(racine);
                if(!Directory.Exists(ici))return new List<string>();
                bool apres=Directory.Exists(Voisin(racine,"storage"));
                return Directory.EnumerateDirectories(ici).Where(d=>Nom.IsMatch(Path.GetFileName(d))&&Directory.Exists(Progression(d))&&(!apres||Directory.Exists(Voisin(d,"storage")))
                    &&Directory.EnumerateFiles(Progression(d),"*",SearchOption.AllDirectories).Any()).OrderByDescending(d=>Path.GetFileName(d),StringComparer.Ordinal).ToList();
            }catch(IOException){}catch(UnauthorizedAccessException){}
            return new List<string>();
        }
        // Un fichier tout neuf peut être tenu un instant par un autre programme : quelques essais, puis l’erreur.
        static void Deplacer(string de,string vers){
            for(int i=0;;i++){
                try{Directory.Move(de,vers);return;}
                catch(IOException){if(i==9)throw;}
                catch(UnauthorizedAccessException){if(i==9)throw;}
                Thread.Sleep(300);
            }
        }
        static bool Ranger(string de,string vers){
            try{if(Directory.Exists(de))Directory.Move(de,vers);return true;}
            catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }
        // Remet la progression de cette copie. Celle du moment est d’abord recopiée et contrôlée avec tout « data », puis son dossier est
        // rangé à côté : rien n’est effacé, et la partie d’avant devient une copie comme les autres. Rend le dossier où elle est.
        internal static string Revenir(string racine,string copie,CancellationToken arret=default(CancellationToken)){
            bool seul;
            using(new Mutex(true,"HNH-GPT-session",out seul)){
                if(!seul||LancementVodka.VodkaTourne())throw new IOException(L("Quitte la partie avant de revenir à une copie.","Quit the game before going back to a copy."));
                if(!Liste(racine).Contains(copie,StringComparer.OrdinalIgnoreCase))throw new IOException(L("Cette copie n’est plus là.","This copy is no longer there."));
                string ici=Progression(racine), marque=Guid.NewGuid().ToString("N").Substring(0,6), rien=L(" Rien n’a changé."," Nothing was changed.");
                string garde=Path.Combine(Dossier(racine),DateTime.Now.ToString("yyyyMMdd-HHmmss",CultureInfo.InvariantCulture)+"-"+marque);
                string arrive=ici+".arrive-"+marque, avant=Path.Combine(garde,"saves-remplacee"), inutile=Path.Combine(garde,"saves-pas-posee");
                try{MoteurTest.CopyTree(Path.Combine(racine,"data"),Path.Combine(garde,"data"));}
                catch(Exception e){
                    Ranger(garde,garde+"-incomplete");
                    throw new IOException(L("Ta partie du moment n’a pas pu être mise de côté.","Your current game could not be set aside.")+rien+" "+e.Message,e);
                }
                arret.ThrowIfCancellationRequested();
                try{MoteurTest.CopyTree(Progression(copie),arrive);}
                catch(Exception e){
                    Ranger(arrive,inutile);
                    throw new IOException(L("Cette copie n’a pas pu être relue.","This copy could not be read.")+rien+" "+e.Message,e);
                }
                if(arret.IsCancellationRequested){Ranger(arrive,inutile);arret.ThrowIfCancellationRequested();}
                bool avait=Directory.Exists(ici);
                try{if(avait)Deplacer(ici,avant);}
                catch(Exception e){
                    Ranger(arrive,inutile);
                    throw new IOException(L("Le dossier de la partie est ouvert dans un autre programme.","The save folder is open in another program.")+rien,e);
                }
                try{Deplacer(arrive,ici);}
                catch(Exception e){
                    bool remise=!avait;
                    if(avait)try{Deplacer(avant,ici);remise=true;}catch(IOException){}catch(UnauthorizedAccessException){}
                    if(remise){
                        Ranger(arrive,inutile);
                        throw new IOException(L("Le dossier de la copie est ouvert dans un autre programme.","The folder of the copy is open in another program.")+rien,e);
                    }
                    throw new IOException(L("Le changement s’est arrêté au milieu. Ta partie est entière dans ","The change stopped halfway. Your whole game is in ")+avant+".",e);
                }
                Journal.Info("Retour à la copie "+Path.GetFileName(copie)+" ; la partie d’avant est dans "+garde);
                return garde;
            }
        }
    }

    // Comment s’est finie la dernière partie, d’après les petits fichiers de la version choisie. Rien n’est lancé, rien n’est écrit.
    sealed class FinPartie {
        internal Partie Partie;
        internal string Erreur="", Releve="";       // 0xc0000005 ; hnh-crash-….dmp
        internal DateTime? Heure;                   // de cette erreur
        internal long TailleReleve;
        static string L(string fr,string en){return Langue.L(fr,en);}
        static readonly Regex Entete=new Regex(@"^unix time ([0-9]{9,11}), process ([0-9]+)",RegexOptions.Multiline|RegexOptions.CultureInvariant);
        static readonly Regex Erreurs=new Regex(@"unhandled exception (0x[0-9a-fA-F]{8})",RegexOptions.CultureInvariant);

        internal static FinPartie Lire(string racine){
            string logs=Path.Combine(racine,"logs"), data=Path.Combine(racine,"data",Vodka.Titre);
            var p=Partie.Lire(logs,false);
            if(p==null)return null;
            var f=new FinPartie{Partie=p};
            if(p.Normale)return f;
            try{
                // Une panne plus vieille ou plus jeune que cette partie ne parle pas d’elle.
                var fin=File.GetLastWriteTime(Path.Combine(logs,"session.ini")).AddMinutes(2);
                Func<DateTime,bool> pendant=t=>t>=p.Date&&t<=fin;
                string journal=Path.Combine(data,"crashes.log"), releves=Path.Combine(data,"minidumps");
                if(File.Exists(journal)){
                    bool coupe;
                    string t=RapportPartie.Lire(journal,0,1<<18,out coupe);
                    var m=Entete.Matches(t);
                    int i=m.Count-1;
                    while(i>0&&m[i-1].Groups[2].Value==m[i].Groups[2].Value)i--;
                    if(i>=0){
                        var heure=new DateTime(1970,1,1,0,0,0,DateTimeKind.Utc).AddSeconds(Int64.Parse(m[i].Groups[1].Value,CultureInfo.InvariantCulture)).ToLocalTime();
                        var e=Erreurs.Match(t,m[i].Index);
                        if(e.Success&&pendant(heure)){f.Heure=heure;f.Erreur=e.Groups[1].Value;}
                    }
                }
                if(Directory.Exists(releves)){
                    var v=new DirectoryInfo(releves).GetFiles("*.dmp").Where(x=>pendant(x.LastWriteTime)).OrderByDescending(x=>x.LastWriteTime).FirstOrDefault();
                    if(v!=null){f.Releve=v.Name;f.TailleReleve=v.Length;}
                }
            }catch(IOException){}catch(UnauthorizedAccessException){}
            return f;
        }
        uint Code {get{return unchecked((uint)Partie.Code);}}
        // La cause en mots simples, d’après le code que Windows a rendu au launcher.
        internal string Cause {get{
            uint c=Code;
            if(c==0x887A0005||c==0x887A0006||c==0x887A0007||c==0x887A0020)return L("La cause : la carte graphique a cessé de répondre.","The cause: the graphics card stopped responding.");
            if(c==0xC0000017||c==0xC000012D||c==0x8007000E)return L("La cause : le PC n’avait plus assez de mémoire.","The cause: the PC ran out of memory.");
            // 101 : le moteur s’est arrêté lui-même sur une erreur.
            if(c>=0xC0000000||c==0x80000003||c==101)return L("La cause : une erreur à l’intérieur du jeu.","The cause: an error inside the game.");
            return "";
        }}
        internal string Phrase {get{
            string tete=L("Ta dernière partie, ","Your last session, ")+Partie.Le+",";
            return Partie.Normale?tete+L(" s’est terminée normalement."," ended normally."):Cause.Length>0?tete+L(" s’est fermée toute seule. "," closed on its own. ")+Cause:
                tete+L(" ne s’est pas terminée normalement. Le jeu n’a pas dit pourquoi."," did not end normally. The game did not say why.");
        }}
        internal string Conseil {get{
            uint c=Code;
            if(c>=0x887A0000&&c<=0x887AFFFF)return L("Redémarre le PC, puis rejoue.","Restart the PC, then play again.");
            if(c==0xC0000017||c==0xC000012D||c==0x8007000E)return L("Ferme les autres programmes, puis rejoue.","Close the other programs, then play again.");
            return L("Rejoue pour voir si ça recommence.","Play again to see if it comes back.");
        }}
        // Pour la personne qui aide.
        internal List<string> Details {get{
            var l=new List<string>{L("Code de fin : ","Exit code: ")+(Partie.Code==0?L("absent","missing"):"0x"+Code.ToString("X8")+" ("+Partie.Code.ToString(CultureInfo.InvariantCulture)+")")};
            if(Erreur.Length>0)l.Add(L("Première erreur notée par le jeu : ","First error noted by the game: ")+Erreur+L(", à ",", at ")+Heure.Value.ToString("HH:mm:ss",CultureInfo.InvariantCulture));
            if(Releve.Length>0)l.Add(L("Relevé complet, gardé sur ce PC : ","Full record, kept on this PC: ")+Releve+" ("+Texte.Taille(TailleReleve)+")");
            return l;
        }}
    }

    // Le rapport de la version choisie : des textes à donner à la personne qui aide. Le nom de Windows et celui du PC en sont retirés ;
    // jamais de fichier du jeu, de sauvegarde ni de relevé de la mémoire.
    static class RapportPartie {
        const int Debut=2<<20, Fin=8<<20;
        static string L(string fr,string en){return Langue.L(fr,en);}
        internal static string Contenu {get{return L("Un rapport est un fichier zip à donner à la personne qui t’aide. Il dit comment s’est finie ta dernière partie, avec les journaux du jeu et du launcher, tes réglages et ce que le diagnostic sait de ce PC.",
            "A report is a zip file to give to the person helping you. It tells how your last session ended, with the game and launcher logs, your settings and what the health check knows about this PC.");}}
        internal static string Avertissement {get{return L("Ton nom Windows et celui de ce PC en sont retirés. Il n’y a dedans ni fichier du jeu, ni sauvegarde, ni copie de la mémoire. Rien n’est envoyé : le fichier reste sur ce PC, c’est toi qui décides à qui le donner.",
            "Your Windows name and this PC’s name are removed. It holds no game file, no save and no memory copy. Nothing is sent: the file stays on this PC, and you decide who gets it.");}}

        static readonly Regex Compte=new Regex(@"([\\/]Users[\\/]{1,2})[^\\/:*?""<>|\r\n]+",RegexOptions.IgnoreCase|RegexOptions.CultureInvariant);
        static readonly Regex Identifiant=new Regex(@"S-1-5-21-[0-9-]+",RegexOptions.CultureInvariant);
        internal static string Propre(string t,string compte,string pc){
            t=Identifiant.Replace(Compte.Replace(t,"$1joueur"),"S-1-5-21-…");
            foreach(var mot in new[]{new[]{compte,"joueur"},new[]{pc,"CE-PC"}})
                if(!String.IsNullOrEmpty(mot[0])&&mot[0].Length>=3)t=Regex.Replace(t,@"(?<![\p{L}\p{N}])"+Regex.Escape(mot[0])+@"(?![\p{L}\p{N}])",mot[1],RegexOptions.IgnoreCase|RegexOptions.CultureInvariant);
            return t;
        }
        static string Propre(string t){
            string dossier=Path.GetFileName(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile));
            t=Propre(t,Environment.UserName,Environment.MachineName);
            return String.Equals(dossier,Environment.UserName,StringComparison.OrdinalIgnoreCase)?t:Propre(t,dossier,"");
        }
        // Un texte, même en cours d’écriture. Trop long : son début et sa fin.
        internal static string Lire(string chemin,int debut,int fin,out bool coupe){
            using(var f=new FileStream(chemin,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete)){
                long taille=f.Length;
                coupe=taille>(long)debut+fin;
                if(!coupe)return Bloc(f,(int)taille);
                string t=debut>0?Bloc(f,debut)+"\r\n\r\n[…]\r\n\r\n":"";
                f.Seek(taille-fin,SeekOrigin.Begin);
                return t+Bloc(f,fin);
            }
        }
        static string Bloc(Stream f,int combien){
            var o=new byte[combien];
            int n=0,k;
            while(n<combien&&(k=f.Read(o,n,combien-n))>0)n+=k;
            return Encoding.UTF8.GetString(o,0,n).TrimStart('\uFEFF');
        }
        internal static ResultatRapport Creer(string racine,string version,string dossier,Diagnostic d){
            var r=new ResultatRapport();
            string tmp=null;
            try{
                Directory.CreateDirectory(dossier);
                r.Fichier=Path.Combine(dossier,"rapport-hnh-"+DateTime.Now.ToString("yyyyMMdd-HHmmss",CultureInfo.InvariantCulture)+".zip");
                tmp=r.Fichier+".tmp";
                var fin=FinPartie.Lire(racine);
                using(var flux=new FileStream(tmp,FileMode.Create,FileAccess.ReadWrite,FileShare.None))
                using(var zip=new ZipArchive(flux,ZipArchiveMode.Create)){
                    Action<string,string> mettre=(nom,texte)=>{
                        byte[] marque=Encoding.UTF8.GetPreamble(), o=Encoding.UTF8.GetBytes(Propre(texte));
                        using(var s=zip.CreateEntry(nom,CompressionLevel.Optimal).Open()){s.Write(marque,0,marque.Length);s.Write(o,0,o.Length);}
                        r.Contenu.Add(nom+" ("+Texte.Taille(o.Length)+")");
                    };
                    Action<string,string> fichier=(nom,chemin)=>{
                        try{
                            if(!File.Exists(chemin))return;
                            bool coupe;
                            string t=Lire(chemin,Debut,Fin,out coupe);
                            mettre(nom,t);
                            if(coupe)r.Notes.Add(nom+L(" est long : seuls son début et sa fin y sont."," is long: only its beginning and end are included."));
                        }
                        catch(IOException e){r.Notes.Add(nom+L(" n’a pas pu être lu : "," could not be read: ")+Propre(e.Message));}
                        catch(UnauthorizedAccessException e){r.Notes.Add(nom+L(" n’a pas pu être lu : "," could not be read: ")+Propre(e.Message));}
                    };
                    string logs=Path.Combine(racine,"logs"), data=Path.Combine(racine,"data",Vodka.Titre);
                    string dit=fin==null?L("Pas encore de partie avec cette version.","No session with this version yet."):String.Join("\r\n",new[]{fin.Phrase}.Concat(fin.Partie.Normale?new List<string>():fin.Details));
                    // Les mods se jouent à part, avec PC43 R4 : les journaux de leur dernière partie, et les cases cochées.
                    string mods=String.Equals(racine,CommunR4.Workspace,StringComparison.OrdinalIgnoreCase)?ModsGpt.Derniere:null;
                    if(mods!=null)dit+="\r\n"+L("Dernière partie avec les mods : ","Last session with mods: ")+new Partie{Date=Copies.Date(mods)}.Quand+".";
                    mettre("derniere-partie.txt",dit+"\r\n");
                    if(d!=null)mettre("diagnostic.txt",d.VersTexte());
                    foreach(string f in new[]{"session.ini","bilan.ini","cadence.txt","resultat191.txt","erreur.txt","play.log","play.log.err"})fichier("jeu/"+f,Path.Combine(logs,f));
                    fichier("jeu/crashes.log",Path.Combine(data,"crashes.log"));
                    foreach(string f in new[]{"settings.ini","settings.ini.mes-reglages","settings.ini.style"})fichier("reglages/"+f,Path.Combine(data,f));
                    fichier("reglages/reglages-r4.txt",Path.Combine(racine,"reglages-r4.txt"));
                    fichier("reglages/moteur.txt",Path.Combine(racine,"moteur.txt"));
                    if(mods!=null){
                        foreach(string f in new[]{"play.log","play.log.err","env-depart.txt"})fichier("mods/"+f,Path.Combine(mods,f));
                        fichier("mods/choix.txt",Path.Combine(ModsGpt.Dossier,"choix.txt"));
                    }
                    if(Journal.Dossier!=null&&Directory.Exists(Journal.Dossier))
                        foreach(var f in new DirectoryInfo(Journal.Dossier).GetFiles("launcher-*.log").OrderByDescending(x=>x.Name,StringComparer.Ordinal).Take(3))fichier("launcher/"+f.Name,f.FullName);
                    if(fin!=null&&fin.Releve.Length>0)r.Notes.Add(L("Le relevé complet reste sur ce PC, il contient de la mémoire du jeu : ","The full record stays on this PC, it holds some of the game’s memory: ")+fin.Releve+".");
                    var lisez=new List<string>{L("Rapport de HNH GPT Launcher ","Report from HNH GPT Launcher ")+Appli.VersionTexte+", "+DateTime.Now.ToString("dd/MM/yyyy HH:mm:ss",CultureInfo.InvariantCulture),
                        L("Version du jeu : ","Game version: ")+version,"",dit,"",Avertissement,""};
                    lisez.AddRange(r.Contenu.Select(x=>"  "+x));
                    if(r.Notes.Count>0){lisez.Add("");lisez.AddRange(r.Notes.Select(x=>"  "+x));}
                    mettre("LISEZ-MOI.txt",String.Join("\r\n",lisez)+"\r\n");
                }
                File.Move(tmp,r.Fichier);
                r.Taille=new FileInfo(r.Fichier).Length;
                r.Reussi=true;
                Journal.Info("Rapport créé : "+r.Fichier+" ("+Texte.Taille(r.Taille)+", "+r.Contenu.Count+" fichiers)");
            }catch(Exception e){
                r.Erreur=e.Message;
                Journal.Erreur("Rapport non créé",e);
                try{if(tmp!=null&&File.Exists(tmp))File.Delete(tmp);}catch(IOException){}catch(UnauthorizedAccessException){}
            }
            return r;
        }
    }

    sealed partial class VuePrincipale {
        // ---------- Sauvegardes ----------

        // Une ligne par copie : son moment, ce qu’il y a dedans, et le bouton.
        FrameworkElement LigneCopie(string copie,bool libre){
            var date=Copies.Sauvegarde(copie);
            var bouton=Ui.Bouton(L("Revenir à cette copie","Go back to this copy"),()=>Agir(()=>RevenirACopie(copie)),null,libre);
            bouton.Margin=new Thickness(14,0,0,0);
            AutomationProperties.SetAutomationId(bouton,"copie-"+Path.GetFileName(copie));
            var texte=Ui.Pile(Ui.Txt(L("Copie ","Copy ")+new Partie{Date=Copies.Date(copie)}.De,15,"Texte",true),
                date==null?null:Ui.Txt(L("Le jeu avait sauvegardé ","The game had last saved ")+new Partie{Date=date.Value}.Le+".",13.5,"Doux"));
            return Split(texte,bouton).Marge(0,7,0,7);
        }
        FrameworkElement CarteCopies(List<string> copies,bool libre){
            const int courte=4;
            bool toutes=deplies.Contains("copies");
            var c=Ui.Carte(Ui.Section(L("Revenir en arrière","Go back to an earlier copy")),
                Ui.Note(L("Une copie est faite juste avant chaque partie. Choisis le moment où revenir : ta progression actuelle est mise de côté, jamais effacée.",
                    "A copy is made right before every session. Pick the moment to go back to: your current progress is set aside, never deleted.")),
                E.JeuLance||LancementVodka.VodkaTourne()?Ui.Puce("Accent",L("Tu joues : ces boutons se rallument quand tu quittes le jeu.","You are playing: these buttons come back when you quit the game.")):null);
            var pile=(StackPanel)c.Child;
            var vues=toutes?copies:copies.Take(courte).ToList();
            for(int i=0;i<vues.Count;i++){
                if(i>0)pile.Children.Add(LineGpt(.10));
                pile.Children.Add(LigneCopie(vues[i],libre));
            }
            if(copies.Count>courte){
                var b=Ui.Bouton(toutes?L("Montrer moins","Show fewer"):L("Montrer toutes les copies","Show all copies")+" ("+copies.Count+")",()=>{if(!deplies.Remove("copies"))deplies.Add("copies");Rafraichir();});
                b.Margin=new Thickness(0,8,0,6);
                AutomationProperties.SetAutomationId(b,"copies-toutes");
                pile.Children.Add(b);
            }
            return c;
        }
        async Task RevenirACopie(string copie){
            if(VerrouVersion||!EnEssai)return;
            string racine=selection.Root, moment=new Partie{Date=Copies.Date(copie)}.De;
            if(!await Demander(L("Revenir à la copie ","Go back to the copy ")+moment+L(" ?","?"),
                L("Ton personnage, ton argent et tes missions redeviennent comme à ce moment-là. Ce que tu as fait depuis est mis de côté : ce sera la première copie de la liste, tu pourras y revenir. Les réglages du launcher ne changent pas ; ceux du menu du jeu (son, sous-titres) reviennent aussi.",
                    "Your character, money and missions go back to how they were then. What you did since is set aside: it will be the first copy in the list, and you can go back to it. The launcher’s settings stay the same; the ones in the game’s own menu (sound, subtitles) go back too."),
                L("Revenir à cette copie","Go back to this copy"),L("Annuler","Cancel")))return;
            if(VerrouVersion||!EnEssai||selection.Root!=racine)return;
            bool arrete=false;
            string garde=await Travailler(L("Retour à une copie de ta partie","Going back to a copy of your save"),false,(s,a)=>{
                try{return Copies.Revenir(racine,copie,a);}catch(OperationCanceledException){arrete=true;return null;}
            });
            if(arrete)Dire(L("Arrêté : ta partie n’a pas changé.","Stopped: your game has not changed."),"Alerte");
            if(garde!=null)Dire(L("C’est fait : ta partie reprendra à la copie ","Done: your game will pick up from the copy ")+moment+L(". Celle d’avant est la première de la liste.",". The previous one is first in the list."),"Bon");
        }

        // ---------- Diagnostic et rapport de la version choisie ----------

        // Les mods se jouent à part, et rien n’y note comment la partie s’est finie. Une phrase le dit quand la dernière partie avec eux est
        // plus récente que celle-ci ; sinon, rien.
        FrameworkElement AussiAvecMods(Partie ici,string suite){
            string mods=EnEssai&&selection==MoteurTest.V1943R4?ModsGpt.Derniere:null;
            if(mods==null||ici!=null&&Copies.Date(mods)<=ici.Date)return null;
            return Ui.Note(L("Tu as aussi joué avec les mods, ","You also played with mods, ")+new Partie{Date=Copies.Date(mods)}.Le+suite);
        }

        // Comment s’est finie la dernière partie, et quoi faire. Au-dessus du reste de la page « Diagnostic ».
        void MontrerFin(Panel page){
            var f=FinPartie.Lire(selection.Root);
            var c=Ui.Carte(Ui.Section(L("Ta dernière partie","Your last session")));
            var pile=(StackPanel)c.Child;
            page.Children.Add(c);
            if(f==null)pile.Children.Add(Ui.Note(L("Pas encore de partie avec cette version.","No session with this version yet.")));
            else pile.Children.Add(Ui.Puce(f.Partie.Normale?"Bon":"Alerte",f.Phrase));
            var aussi=AussiAvecMods(f==null?null:f.Partie,L(" : cette partie-là n’est pas jugée ici, mais ses journaux vont dans le rapport.",": that session is not judged here, but its logs go into the report."));
            if(aussi!=null)pile.Children.Add(aussi);
            if(f==null||f.Partie.Normale)return;
            bool loin=selection==MoteurTest.V1943R4&&Styles.Distance(PaquetChoisi)>100;
            pile.Children.Add(Ui.Note((loin?L("À faire d’abord : remets la distance d’affichage à 100\u00a0%, juste en dessous. ","First: put the draw distance back to 100%, just below. "):f.Conseil+" ")+
                L("Si ça recommence, crée un rapport pour la personne qui t’aide. Une copie de ta partie a été faite juste avant : elle est dans « Sauvegardes ».","If it happens again, create a report for the person helping you. A copy of your save was made right before: it is in “Saves”.")));
            pile.Children.Add(Ui.Rangee(Ui.Bouton(L("Voir les sauvegardes","See the saves"),()=>Aller(8))).Marge(0,2,0,0));
            if(loin)page.Children.Add(AlerteDistance(PaquetChoisi,E.Charge&&!VerrouVersion));
        }
        // Le pilote trop ancien est le seul conseil des anciennes pages qui vaille aussi ici. Les autres remèdes touchent l’ancien jeu.
        void ProblemesPartie(Panel page,Panel details,Diagnostic d){
            bool pilote=d.Constats.Any(x=>x.Cle=="pilote"&&(x.G==Gravite.Bloque||x.G==Gravite.Limite));
            foreach(var k in E.Problemes.Where(x=>pilote&&x.Cle=="pilote-ancien")){
                var boutons=Ui.Rangee();
                foreach(var c in k.Corrections.Where(x=>x.Cle=="page-pilote"))boutons.Children.Add(Ui.Bouton(c.Bouton,()=>Agir(()=>Corriger(c)),null,!E.Occupe));
                page.Children.Add(Ui.Carte(Ui.Section(k.Titre),Ui.Puce(Couleur(k.G),k.Texte),boutons));
            }
            var f=FinPartie.Lire(selection.Root);
            if(f!=null&&!f.Partie.Normale)details.Children.Add(Ui.Carte(Ui.Section(L("Dernière partie, en détail","Last session in detail")),MonoLigne(String.Join("\n",f.Details))));
        }
    }
}
