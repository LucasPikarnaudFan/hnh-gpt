// SPDX-License-Identifier: GPL-3.0-or-later
// L'image d'un joueur qui arrive. Tant que la carte n'a pas fabriqué le programme d'un objet, le jeu le saute, mais garde sa profondeur
// et son ombre : l'objet est noir. Un ami au cache neuf a vu les personnages, le sol et les vitres noirs. Trois choses l'évitent :
// 1. la liste des programmes qu'une partie en ligne dessine est dans le launcher (« images.connus » : des empreintes et des états, rien du
//    jeu ni d'un joueur). Le moteur les prépare à son écran de chargement, avec ou sans l'étape 2 ;
// 2. avant la première partie qui suit une mise à jour, le moteur les fabrique hors du jeu (« hnh-preparer »), avec une barre d'avancement ;
// 3. ce qui manque encore à l'arrivée quelque part est attendu par le moteur au lieu d'être montré noir (LARP_HNH_ATTENDRE_MONDE).
using System;
using System.Collections.Generic;
using System.Collections.Specialized;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Threading.Tasks;

namespace Hnh {
    internal static class Images1161 {
        static readonly CultureInfo Inv=CultureInfo.InvariantCulture;
        static readonly string[] Listes={"created-pipelines.bin","drawn-pipelines.txt","quad-pipelines.txt"};
        const int ListeMax=16*1024*1024, JournalMax=4*1024*1024;
        const long PlaceMini=4L<<30;                    // les programmes prêts prennent environ 1 Go ; le jeu, lui, a besoin du reste
        // Sans une ligne pendant ce temps, le moteur est bloqué : on l'arrête, et le jeu fera le reste à son chargement.
        static readonly TimeSpan Patience=TimeSpan.FromMinutes(5);

        // Remplaçables : un essai a sa liste, son programme et son verrou. Une compilation d'essai sans ressources n'a pas de liste.
        internal static Func<byte[]> Liste=()=>{
            using(var s=typeof(Images1161).Assembly.GetManifestResourceStream("images.connus")){
                if(s==null)return null;
                using(var m=new MemoryStream()){s.CopyTo(m);return m.ToArray();}
            }
        };
        internal static Func<string,ProcessStartInfo> Commander=Commande;
        internal static string Session="HNH-GPT-session";
        static string Empreinte(byte[] b){
            using(var sha=SHA256.Create())return BitConverter.ToString(sha.ComputeHash(b)).Replace("-","").ToLowerInvariant();
        }
        // Un dossier « de cache » rien que pour la liste. Le moteur la lit dans « pipelines » et ne l'écrit jamais.
        internal static string Racine {get{return Path.Combine(OnlineXS.Local,"images");}}
        internal static string Pipelines {get{return Path.Combine(Racine,"pipelines");}}
        static string Temoin {get{return Path.Combine(Racine,"pretes-"+OnlineXS.Serie+".txt");}}

        // Le dossier à donner au moteur, la liste posée. Rien si elle n'a pas pu l'être : la partie part alors comme avant.
        internal static string Connus(){
            try{
                byte[] zip=Liste();
                if(zip==null||Racine.IndexOf(';')>=0)return null;
                string fiche=Path.Combine(Pipelines,"liste.txt"),empreinte=Empreinte(zip);
                using(var z=new ZipArchive(new MemoryStream(zip),ZipArchiveMode.Read)){
                    var entrees=Listes.Select(n=>z.GetEntry(n)).ToArray();
                    if(entrees.Any(e=>e==null||e.Length>ListeMax))throw new InvalidDataException("Liste des images inattendue.");
                    Gpt.MakeFolder(Pipelines);
                    if(Lu(fiche)==empreinte&&entrees.All(e=>{var f=new FileInfo(Path.Combine(Pipelines,e.Name));return f.Exists&&f.Length==e.Length;}))return Racine;
                    if(File.Exists(fiche))File.Delete(fiche);
                    foreach(var e in entrees)using(var s=e.Open())using(var m=new MemoryStream()){
                        s.CopyTo(m);
                        Gpt.Atomic(Path.Combine(Pipelines,e.Name),m.ToArray());
                    }
                    Gpt.Atomic(fiche,Encoding.ASCII.GetBytes(empreinte));
                }
                return Racine;
            }catch(Exception e)when(e is IOException||e is UnauthorizedAccessException||e is InvalidDataException){
                Journal.Erreur("Liste des images",e);
                return null;
            }
        }
        static string Lu(string f){return DetectionLocale.Local(f)&&File.Exists(f)&&new FileInfo(f).Length<=4096?File.ReadAllText(f):"";}
        // Deux réglages de la partie en ligne, posés à la fin de « OnlineXS.Plan ».
        internal static void Poser(StringDictionary env){
            env["LARP_HNH_ATTENDRE_MONDE"]="1";
            Profils115.Historiques(env,OnlineXS.Serie,OnlineXS.Cache,Connus());
        }

        // ---------- Avant la partie ----------

        internal static CarteVideo.Carte Carte(){
            try{return CarteVideo.DuJeu(CarteVideo.Cartes())??new CarteVideo.Carte();}
            catch(Exception e){Journal.Erreur("Carte graphique",e);return new CarteVideo.Carte();}
        }
        // Un autre moteur, une autre liste, une autre carte, un autre pilote : à refaire. Le disque garde ce qui vaut encore, c'est alors court.
        static string Cle(){
            byte[] zip=Liste();
            if(zip==null)return "";
            var c=Carte();
            return Empreinte(Encoding.UTF8.GetBytes(String.Join("\n",EmpreinteXS.Moteur,Empreinte(zip),c.Nom,c.Pilote,OnlineXS.Cache)));
        }
        static readonly HashSet<string> essayees=new HashSet<string>(StringComparer.Ordinal);     // une seule fois par ouverture du launcher
        internal static bool AFaire(){
            string cle=Cle();
            if(cle.Length==0||!File.Exists(OnlineXS.Exe))return false;
            lock(essayees)if(essayees.Contains(cle))return false;
            // (Un cache vidé emporte les programmes : le témoin ne vaut plus rien.)
            if(Lu(Temoin).StartsWith(cle+"\n",StringComparison.Ordinal)&&Directory.Exists(Path.Combine(OnlineXS.Cache,"pipelines","blobs")))return false;
            Gpt.MakeFolder(Racine);
            if(new DriveInfo(Path.GetPathRoot(Path.GetFullPath(Racine))).AvailableFreeSpace>=PlaceMini)return true;
            Journal.Info("Préparation des images : moins de 4 Go libres, le jeu les fera à son chargement.");
            lock(essayees)essayees.Add(cle);
            return false;
        }
        // La dernière préparation finie, pour le bilan. Vide : jamais finie sur ce profil.
        internal static string Derniere(){
            string[] l=Lu(Temoin).Split('\n');
            return l.Length>=2&&l[1].Length<=120?l[1]:"";
        }

        static readonly Regex Avancee=new Regex(@"\APROGRESS ([0-9]{1,7})/([0-9]{1,7})\z",RegexOptions.CultureInvariant),
            Finale=new Regex(@"\AHNH-PREPARER fin prets=([0-9]{1,7}) refuses=([0-9]{1,7}) introuvables=([0-9]{1,7}) ",RegexOptions.CultureInvariant);
        // Vrai quand tout est prêt. Coupée, elle lève OperationCanceledException ; ratée, une IOException. Dans les deux cas ce qui est fait est gardé.
        internal static bool Preparer(string jeu,Suivi s,CancellationToken arret,Action<int> avance=null){
            string cle=Cle();
            lock(essayees)essayees.Add(cle);
            using(var session=new Mutex(false,Session)){
                bool pris;
                try{pris=session.WaitOne(0);}catch(AbandonedMutexException){pris=true;}
                if(!pris||LancementVodka.VodkaTourne()){if(pris)session.ReleaseMutex();throw new IOException("Une autre partie est ouverte.");}
                try{
                    OnlineXS.InstallerRendu();              // les mêmes shaders remplacés que la partie
                    Match fin=null;
                    int code=Suivre(Commander(jeu),s,arret,Patience,l=>{var m=Finale.Match(l);if(m.Success)fin=m;},avance);
                    if(code!=0||fin==null)throw new IOException("La préparation s’est arrêtée (code "+code.ToString(Inv)+").");
                    Gpt.Atomic(Temoin,Encoding.UTF8.GetBytes(cle+"\n"+DateTime.Now.ToString("dd/MM/yyyy HH:mm",Inv)+" · "+fin.Groups[1].Value+" prêts, "
                        +fin.Groups[2].Value+" refusés par la carte, "+fin.Groups[3].Value+" introuvables"));
                    return true;
                }finally{session.ReleaseMutex();}
            }
        }
        // Les réglages exacts de la partie, sauf ce qui n'est qu'à elle. Ses données restent à part : rien de la progression n'est lu ni créé.
        internal static ProcessStartInfo Commande(string jeu){
            var psi=OnlineXS.Plan("",jeu);
            var env=psi.EnvironmentVariables;
            foreach(string k in new[]{"HNH_ONLINE_ORDRE","HNH_CODE_FICHIER"})env.Remove(k);
            string donnees=Path.Combine(Racine,"donnees"),ini=Path.Combine(donnees,Vodka.Titre,"settings.ini"),
                duJoueur=Path.Combine(OnlineXS.Donnees,Vodka.Titre,"settings.ini");
            Gpt.MakeFolder(Path.GetDirectoryName(ini));
            // Une copie des réglages d'image : quelques effets de l'écran changent la traduction des shaders.
            if(DetectionLocale.Local(duJoueur)&&File.Exists(duJoueur)&&new FileInfo(duJoueur).Length<=1048576)Gpt.Atomic(ini,File.ReadAllBytes(duJoueur));
            else if(File.Exists(ini))File.Delete(ini);
            env["LARP_DATA_DIR"]=donnees;
            var fichiers=new[]{"shaders.rpf",DuoSetup.Bin}.Select(n=>Path.Combine(jeu,n)).Where(File.Exists).Select(f=>"\""+f+"\"");
            psi.Arguments="hnh-preparer "+String.Join(" ",fichiers)+" --garder \""+Pipelines+"\"";
            psi.StandardOutputEncoding=psi.StandardErrorEncoding=Encoding.UTF8;
            return psi;
        }
        static int numero;
        // Ce moteur-là n'est pas une partie : ceux qui guettent le jeu ne le comptent pas.
        internal static bool EstLaPreparation(int id){return id!=0&&id==Volatile.Read(ref numero);}

        // Suit le programme jusqu'à sa fin. Son journal va dans « preparation.log », le dernier seulement.
        internal static int Suivre(ProcessStartInfo psi,Suivi s,CancellationToken arret,TimeSpan patience,Action<string> ligne,Action<int> avance){
            s.SansOctets=true;
            s.Detail=Langue.L("Une seule fois après une mise à jour","Only once after an update");
            arret.ThrowIfCancellationRequested();
            Gpt.MakeFolder(Racine);
            using(var journal=new StreamWriter(new FileStream(Path.Combine(Racine,"preparation.log"),FileMode.Create,FileAccess.Write,FileShare.Read),new UTF8Encoding(false)))
            using(var p=new Process{StartInfo=psi}){
                long ecrit=0,signe=Stopwatch.GetTimestamp();
                bool commence=false;
                int dit=-1;
                Action<string> noter=l=>{lock(journal){if(ecrit>JournalMax)return;ecrit+=l.Length+2;journal.WriteLine(l);}};
                p.OutputDataReceived+=(o,e)=>{
                    if(e.Data==null)return;
                    Interlocked.Exchange(ref signe,Stopwatch.GetTimestamp());
                    var m=Avancee.Match(e.Data);
                    if(!m.Success){noter(e.Data);if(ligne!=null)ligne(e.Data);return;}
                    long faits=long.Parse(m.Groups[1].Value,Inv),total=long.Parse(m.Groups[2].Value,Inv);
                    if(faits>total)return;
                    // Le temps restant se compte depuis le premier programme, pas depuis la lecture des fichiers du jeu.
                    if(!commence){string d=s.Detail,etape=s.Etape;commence=true;s.Commencer(etape,0,0);s.Detail=d;s.SansOctets=true;}
                    Interlocked.Exchange(ref s.UnitesTotal,total);
                    Interlocked.Exchange(ref s.UnitesFaites,faits);
                    int part=total==0?100:(int)(faits*100/total);
                    if(part!=dit){dit=part;if(avance!=null)avance(part);}
                };
                p.ErrorDataReceived+=(o,e)=>{if(e.Data!=null)noter(e.Data);};
                p.Start();
                Volatile.Write(ref numero,p.Id);
                try{
                    try{p.PriorityClass=ProcessPriorityClass.BelowNormal;}catch(InvalidOperationException){}catch(System.ComponentModel.Win32Exception){}
                    p.BeginOutputReadLine();p.BeginErrorReadLine();
                    while(!p.WaitForExit(200)){
                        bool bloque=(Stopwatch.GetTimestamp()-Interlocked.Read(ref signe))/(double)Stopwatch.Frequency>patience.TotalSeconds;
                        if(!bloque&&!arret.IsCancellationRequested)continue;
                        try{p.Kill();}catch(InvalidOperationException){}catch(System.ComponentModel.Win32Exception){}
                        p.WaitForExit(10000);
                        arret.ThrowIfCancellationRequested();
                        throw new IOException("La préparation ne répond plus.");
                    }
                    p.WaitForExit();                        // les deux flux, jusqu'à leur dernière ligne
                    return p.ExitCode;
                }finally{Volatile.Write(ref numero,0);}
            }
        }
    }

    // Trois lignes du bilan de partie : la carte, les programmes de l'image, les shaders remplacés. Rien d'autre n'est repris du journal.
    internal sealed class ReleveImages1161 {
        static readonly CultureInfo Inv=CultureInfo.InvariantCulture;
        static readonly Regex Adaptateur=new Regex(@"host device: selected hardware adapter name=""([\w ().+/-]{1,64})"" vendor=0x[0-9a-f]{1,8} device=0x[0-9a-f]{1,8} vram_mib=([0-9]{1,9})\b",RegexOptions.CultureInvariant),
            Compte=new Regex(@"images \(HNH\) : moment=(depart|jeu) connus=([0-9]{1,9}) relus=([0-9]{1,9}) fabriques=([0-9]{1,9}) manques=([0-9]{1,9}) attentes=([0-9]{1,9}) attentes_ms=([0-9]{1,12}) restent=([0-9]{1,9})\s*\z",RegexOptions.CultureInvariant),
            Dossier=new Regex(@"shader replacements: folder read folder=.{1,400}? usable=([0-9]{1,6}) .{0,160}?refused=([0-9]{1,6})\s*\z",RegexOptions.CultureInvariant),
            Groupe=new Regex(@"shader_replace::hnh_(attentes|soleil): .{1,600}? prises=([0-9]{1,4})(?: deja=([0-9]{1,4}))? sur=([0-9]{1,4})\s*\z",RegexOptions.CultureInvariant);
        string carte="",memoire="",remplaces="",lampes="",soleil="";
        long[] depart,jeu;
        internal void Lire(string l){
            Match m;
            if(l.Contains("images (HNH) : ")){
                if(!(m=Compte.Match(l)).Success)return;
                var v=Enumerable.Range(2,7).Select(i=>long.Parse(m.Groups[i].Value,Inv)).ToArray();
                if(m.Groups[1].Value=="depart"){if(depart==null)depart=v;}
                jeu=v;
            }else if(l.Contains("selected hardware adapter")){
                if((m=Adaptateur.Match(l)).Success){carte=m.Groups[1].Value.Trim();memoire=m.Groups[2].Value;}
            }else if(l.Contains("shader replacements: folder read")){
                if((m=Dossier.Match(l)).Success)remplaces=m.Groups[1].Value+" lus, "+m.Groups[2].Value+" refusés";
            }else if(l.Contains("shader_replace::hnh_")){
                if(!(m=Groupe.Match(l)).Success)return;
                // (« deja » : le dossier livré les a déjà rangés à leur place, c'est le cas normal d'un ami.)
                int la=Int32.Parse(m.Groups[2].Value,Inv)+(m.Groups[3].Success?Int32.Parse(m.Groups[3].Value,Inv):0),sur=Int32.Parse(m.Groups[4].Value,Inv);
                string dit=la+" sur "+sur+(la<sur?", absents "+(sur-la):"");
                if(m.Groups[1].Value=="soleil")soleil=dit;else lampes=dit;
            }
        }
        internal void Ecrire(StringBuilder b,CarteVideo.Carte ici,string derniere){
            // Le pilote vient de Windows : seulement si c'est bien la carte que le moteur a prise.
            bool meme=ici!=null&&ici.Pilote.Length>0&&ici.Nom.Length>0&&carte.IndexOf(ici.Nom,StringComparison.OrdinalIgnoreCase)>=0;
            b.AppendLine("- Carte · "+(carte.Length==0?"non renseignée":carte+" · "+memoire+" Mio")+" · pilote "+(meme?ici.Pilote:"non renseigné")+".");
            if(depart==null&&jeu==null)b.AppendLine("- Programmes de l’image · non renseignés, partie fermée avant la fin du chargement ou moteur antérieur à la 1.16.1.");
            else{
                string s="- Programmes de l’image";
                if(depart!=null)s+=" · au départ "+depart[0]+" connus, "+depart[1]+" relus, "+depart[2]+" fabriqués, "+depart[6]+" manquants";
                // (Le moteur compte depuis son démarrage : ce qui était déjà fait au départ n'est pas du temps de jeu.)
                s+=" · en jeu "+(jeu[1]-(depart==null?0:depart[1]))+" relus, "+(jeu[2]-(depart==null?0:depart[2]))+" fabriqués, "+jeu[3]+" manqués, "+jeu[4]+" attentes ("+(jeu[5]/1000.0).ToString("0.0",CultureInfo.GetCultureInfo("fr-FR"))+" s), "+jeu[6]+" manquants au dernier relevé";
                b.AppendLine(s+".");
            }
            b.AppendLine("- Préparation avant la partie · "+(derniere.Length>0?derniere:"jamais finie sur ce profil, faite au chargement")+".");
            b.AppendLine("- Shaders remplacés · "+(remplaces.Length>0?remplaces:"aucun dossier lu")+" · ombres des lampes "+(lampes.Length>0?lampes:"absentes")
                +" · ombres du soleil "+(soleil.Length>0?soleil:"absentes")+".");
        }
    }

    sealed partial class VuePrincipale {
        // Toute seule, avant la première partie en ligne qui suit une mise à jour. Un clic sur « Rejoindre » pendant ce temps est gardé
        // (« autoOccupe »), et la partie part juste après. Passée ou ratée, personne n'a rien à faire : le jeu finit à son écran de chargement.
        async Task ImagesAuto(){
            string jeu=OnlineXS.Jeu,serie=OnlineXS.Serie;
            if(jeu==""||VerrouVersion||onlineOccupe||autoOccupe)return;
            autoOccupe=onlineOccupe=true;
            string nom=L("Préparation des images","Getting the picture ready");
            try{
                if(!await Task.Run(()=>Images1161.AFaire()))return;
                etapePrepa=nom;
                IProgress<int> avancement=new Progress<int>(n=>{
                    if(!autoOccupe)return;
                    etapePrepa=nom+"   ·   "+n+" %";
                    if(Page==PageOnlineNo)ActualiserClub();
                });
                bool fini=await Travailler(nom,false,(s,a)=>{
                    try{return Images1161.Preparer(jeu,s,a,avancement.Report);}
                    catch(OperationCanceledException){}
                    catch(Exception e){Journal.Erreur("Préparation des images",e);}
                    return false;
                },L("Passer","Skip"));
                if(serie!=OnlineXS.Serie)return;
                if(fini)Dire(L("Les images sont prêtes.","The picture is ready."),"Bon");
                else Dire(L("Le jeu finira de préparer les images à son écran de chargement.","The game will finish getting the picture ready on its loading screen."),"Accent");
            }catch(Exception e){Journal.Erreur("Préparation des images",e);}
            finally{autoOccupe=onlineOccupe=false;Rafraichir();}
        }
    }
}
