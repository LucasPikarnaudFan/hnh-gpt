// SPDX-License-Identifier: GPL-3.0-or-later
// Le mode léger. Un PC à court de mémoire reçoit tout seul, en ligne, des réglages qui en prennent moins ; un PC au large ne reçoit rien.
// Il naît du portable d'un ami (carte de 8 Go) : 25 images par seconde, puis un arrêt dans le pilote de la carte au bout de cinq minutes.
// Le moteur note aussi, dans le dossier de la partie, ce qu'il faisait juste avant la fin. Le bilan le relit, avec son journal et ce que
// Windows a gardé des arrêts dans la carte. Rien ne quitte ce PC. HNH_LEGER=0 coupe le mode, HNH_TEMOIN=0 coupe ce fichier.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Diagnostics.Eventing.Reader;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Xml;
using Microsoft.Win32;

namespace Hnh {
    internal static class Leger1170 {
        const long Go=1L<<30;
        const int Jours=14;
        internal const string Fiche="leger.txt",Temoin="temoin-moteur.txt";
        const RegexOptions Sans=RegexOptions.CultureInvariant;
        static readonly CultureInfo Inv=CultureInfo.InvariantCulture,Fr=new CultureInfo("fr-FR",false);

        internal sealed class Pc {
            internal string Processeur="",Echange="";                    // Echange : le fichier d'échange de Windows, « automatique », « fixe » ou « aucun »
            internal int Rapides,Economes,Fils;                          // des cœurs, des cœurs, des fils
            internal long Vive,ViveLibre,Reserve,ReserveLibre,Carte;     // en octets ; la réserve de Windows : mémoire vive et fichier d'échange ensemble
            internal long Disque=-1;                                     // libre sur le disque du fichier d'échange
            internal bool Batterie;
        }
        // Un arrêt dans la carte, comme Windows l'a noté. Ni chemin, ni numéro de programme.
        internal sealed class Arret { internal DateTime Quand; internal string Module="",Version="",Decalage="",Code=""; }

        // Remplaçables : un essai donne son PC, ses arrêts, la fin de sa dernière bonne partie et ses réglages.
        internal static Func<Pc> Ici=Lire;
        internal static Func<List<Arret>> Arrets=LireArrets;
        internal static Func<DateTime> DerniereBonne=ChercherBonne;
        internal static Func<string,string> Reglage=Environment.GetEnvironmentVariable;

        // ---------- Le choix ----------

        // Pourquoi la mémoire est courte ici ; vide : elle ne l'est pas. La carte annonce toujours un peu moins que sa taille.
        internal static string Court(Pc p){
            if(p.Vive>0&&p.Vive<=20*Go)return "memoire";
            if(p.Carte>0&&p.Carte<9*Go)return "carte";
            if(p.ReserveLibre>0&&p.ReserveLibre<16*Go)return "reserve";
            return "";
        }
        // Les réglages en ligne tiennent seize fils du moteur sur les petits cœurs. Mesuré sur un processeur qui en a seize : six occupés.
        internal static bool PeuDePetitsCoeurs(Pc p){return p.Economes>0&&p.Economes<8;}

        // Au départ de chaque partie en ligne. Une erreur ici ne retient jamais la partie.
        internal static void Poser(ProcessStartInfo cmd,string partie){
            var env=cmd.EnvironmentVariables;
            if(Reglage("HNH_TEMOIN")!="0")env["LARP_HNH_TEMOIN"]=Path.Combine(partie,Temoin);
            try{
                var p=Ici();
                bool voulu=Reglage("HNH_LEGER")!="0",sans=false;
                string court=voulu?Court(p):"";
                if(court.Length>0){
                    // Ce que le solo choisit déjà avec « Auto » : caches et blocs de transfert plus petits, textures un peu sous le budget.
                    Gpt.Machine(cmd,"auto","auto",null,new Diagnostic{RamUtilisable=p.Vive,RamLibre=p.ViveLibre});
                    env["LARP_HNH_RAM_URGENCE"]="1";
                    env["LARP_HNH_TEXTURES_LOIN"]="1";
                    // Deux réglages du moteur 1.17 : relire au chargement ce qui est déjà prêt, et laisser 1,5 Go à Windows.
                    env["LARP_HNH_MEMOIRE_JUSTE"]="1";
                    env["LARP_HNH_RESERVE_WINDOWS"]="1536";
                    // Deux arrêts de suite dans la carte, sans une bonne partie entre les deux : la suivante se passe des images ajoutées.
                    DateTime bonne=DerniereBonne();
                    sans=Arrets().Count(a=>a.Quand>bonne)>=2;
                    if(sans)env["LARP_FRAME_GENERATION"]="off";
                }
                bool coeurs=voulu&&PeuDePetitsCoeurs(p);
                // Ce qui fait l'image retrouve les grands cœurs, comme dans le moteur d'origine. Le travail de fond du pilote garde les petits.
                if(coeurs)foreach(string k in new[]{"LARP_HNH_LISTES_ECONOMES","LARP_HNH_ENREG_ECONOMES","LARP_HNH_COEUR_RT"})env[k]="0";
                // Le menu peut s'en servir pour commencer au palier bas de la foule. Sans personne pour la lire, elle ne change rien.
                if(court.Length>0||coeurs)env["HNH_PC_LEGER"]="1";
                Noter(partie,p,court,coeurs,sans);
                if(court.Length>0||coeurs)Journal.Info("Mode léger : "+Pourquoi(court,coeurs,sans)+".");
            }catch(Exception e){Journal.Erreur("Mode léger",e);}
        }
        static string Pourquoi(string court,bool coeurs,bool sans){
            var l=new List<string>();
            if(court.Length>0)l.Add(court=="memoire"?"peu de mémoire vive":court=="carte"?"carte de moins de 9 Go":"peu de réserve libre dans Windows");
            if(coeurs)l.Add("peu de petits cœurs");
            if(sans)l.Add("deux arrêts de suite dans la carte, génération d’images coupée pour cette partie");
            return String.Join(", ",l);
        }
        static readonly Regex Nom=new Regex(@"\A[A-Za-z0-9 ()@.,+/_-]{1,80}\z",Sans);
        static void Noter(string partie,Pc p,string court,bool coeurs,bool sans){
            var l=new[]{"processeur="+(Nom.IsMatch(p.Processeur??"")?p.Processeur:""),"rapides="+p.Rapides,"economes="+p.Economes,"fils="+p.Fils,
                "vive="+p.Vive,"vivelibre="+p.ViveLibre,"reserve="+p.Reserve,"reservelibre="+p.ReserveLibre,"carte="+p.Carte,"echange="+p.Echange,"disque="+p.Disque,
                "batterie="+(p.Batterie?1:0),"court="+court,"coeurs="+(coeurs?1:0),"sansgeneration="+(sans?1:0)};
            Gpt.Atomic(Path.Combine(partie,Fiche),Encoding.ASCII.GetBytes(String.Join("\n",l)+"\n"));
        }

        // ---------- Ce PC ----------

        [StructLayout(LayoutKind.Sequential)]
        struct Courant { internal byte Secteur,Drapeaux,Charge,Economie; internal uint Reste,Plein; }
        [DllImport("kernel32.dll",SetLastError=true)]
        [return:MarshalAs(UnmanagedType.Bool)]
        static extern bool GetSystemPowerStatus(out Courant c);

        static Pc Lire(){
            var d=Diagnostiquer.RessourcesJeu();
            var p=new Pc{Processeur=d.CpuNom,Rapides=d.CoeursRapides,Economes=d.CoeursEconomes,Fils=d.Fils,Vive=d.RamUtilisable,ViveLibre=d.RamLibre,Carte=Images1161.Carte().Memoire};
            var m=new Natif.MEMORYSTATUSEX();
            if(Natif.GlobalMemoryStatusEx(m)){p.Reserve=(long)m.ullTotalPageFile;p.ReserveLibre=(long)m.ullAvailPageFile;}
            Courant c;
            p.Batterie=GetSystemPowerStatus(out c)&&c.Secteur==0;
            try{
                using(var k=Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management")){
                    var f=(k==null?null:k.GetValue("PagingFiles")) as string[];
                    if(f!=null)Echange(p,f.Where(x=>x.Trim().Length>0).ToArray());
                }
            }catch(Exception e)when(e is IOException||e is UnauthorizedAccessException||e is System.Security.SecurityException){}
            return p;
        }
        // « ?:\pagefile.sys » ou des tailles à zéro : Windows l'agrandit au besoin. Des tailles : il ne dépasse pas la seconde.
        internal static void Echange(Pc p,string[] fichiers){
            p.Echange=fichiers.Length==0?"aucun":fichiers.All(f=>f.StartsWith("?:",StringComparison.Ordinal)||f.TrimEnd().EndsWith(" 0 0",StringComparison.Ordinal)||f.IndexOf(' ')<0)?"automatique":"fixe";
            if(fichiers.Length==0)return;
            string lettre=fichiers[0].StartsWith("?:",StringComparison.Ordinal)?Path.GetPathRoot(Environment.SystemDirectory):fichiers[0].Substring(0,Math.Min(3,fichiers[0].Length));
            try{p.Disque=new DriveInfo(lettre).AvailableFreeSpace;}catch(Exception e)when(e is IOException||e is ArgumentException||e is UnauthorizedAccessException){}
        }
        // La fin de la dernière partie en ligne d'au moins dix minutes, finie sans arrêt.
        static DateTime ChercherBonne(){
            string racine=Path.Combine(OnlineXS.Foyer,"parties");
            if(!DetectionLocale.Local(racine)||!Directory.Exists(racine))return default(DateTime);
            foreach(string d in Directory.GetDirectories(racine,"20*-mods").OrderByDescending(x=>x,StringComparer.Ordinal).Take(200)){
                DateTime debut,fin;
                if(Bornes(d,out debut,out fin)&&fin-debut>=TimeSpan.FromMinutes(10)&&File.ReadAllText(Path.Combine(d,"sortie.txt")).Trim()=="0")return fin;
            }
            return default(DateTime);
        }
        // Le dossier porte l'heure du départ ; « sortie.txt » s'écrit à la fin.
        static bool Bornes(string dossier,out DateTime debut,out DateTime fin){
            string nom=Path.GetFileName(dossier),sortie=Path.Combine(dossier,"sortie.txt");
            fin=default(DateTime);
            if(!DateTime.TryParseExact(nom.Length<15?"":nom.Substring(0,15),"yyyyMMdd-HHmmss",Inv,DateTimeStyles.None,out debut)
                ||!DetectionLocale.Local(sortie)||!File.Exists(sortie)||new FileInfo(sortie).Length>64)return false;
            fin=File.GetLastWriteTime(sortie);
            return true;
        }

        // ---------- Les arrêts dans la carte, notés par Windows ----------

        static readonly HashSet<string> Carte=new HashSet<string>(StringComparer.OrdinalIgnoreCase){"nvwgf2umx.dll","nvldumdx.dll","nvgpucomp64.dll","atidxx64.dll",
            "amdxx64.dll","amdxc64.dll","igd12umd64.dll","d3d12core.dll","d3d12.dll","dxgi.dll","sl.interposer.dll","sl.common.dll","sl.dlss_g.dll","nvngx_dlss.dll","nvngx_dlssg.dll"};
        static readonly Regex Hexa=new Regex(@"\A(?:0x)?0*([0-9A-Fa-f]{1,16})\z",Sans),Numeros=new Regex(@"\A[0-9]{1,5}(?:\.[0-9]{1,6}){1,3}\z",Sans);
        internal static Arret LireArret(string xml,DateTime quand){
            if(String.IsNullOrEmpty(xml)||xml.Length>65536)return null;
            var doc=new XmlDocument{XmlResolver=null};
            using(var sr=new StringReader(xml))
            using(var lecteur=XmlReader.Create(sr,new XmlReaderSettings{DtdProcessing=DtdProcessing.Prohibit,XmlResolver=null}))doc.Load(lecteur);
            var v=new Dictionary<string,string>(StringComparer.Ordinal);
            foreach(XmlElement n in doc.GetElementsByTagName("Data"))v[n.GetAttribute("Name")]=n.InnerText;
            Func<string,string> lu=k=>{string s;return v.TryGetValue(k,out s)?s.Trim():"";};
            if(!lu("AppName").Equals("vodka.exe",StringComparison.OrdinalIgnoreCase)||!Carte.Contains(lu("ModuleName")))return null;
            Match code=Hexa.Match(lu("ExceptionCode")),ou=Hexa.Match(lu("FaultingOffset"));
            return new Arret{Quand=quand,Module=lu("ModuleName").ToLowerInvariant(),Version=Numeros.IsMatch(lu("ModuleVersion"))?lu("ModuleVersion"):"inconnue",
                Code=code.Success?code.Groups[1].Value.ToLowerInvariant():"",Decalage=ou.Success?ou.Groups[1].Value.ToLowerInvariant():""};
        }
        static List<Arret> LireArrets(){
            var l=new List<Arret>();
            try{
                var requete=new EventLogQuery("Application",PathType.LogName,"*[System[Provider[@Name='Application Error'] and EventID=1000 and TimeCreated[timediff(@SystemTime) <= "
                    +(Jours*86400000L).ToString(Inv)+"]] and EventData[Data[@Name='AppName']='vodka.exe']]"){ReverseDirection=true};
                using(var lecture=new EventLogReader(requete))
                    for(int i=0;i<64;i++)using(var e=lecture.ReadEvent(TimeSpan.FromMilliseconds(150))){
                        if(e==null)break;
                        var a=e.TimeCreated.HasValue?LireArret(e.ToXml(),e.TimeCreated.Value):null;
                        if(a!=null)l.Add(a);
                    }
            }catch(Exception){}     // un journal de Windows fermé ou abîmé : aucun arrêt connu, rien de plus
            return l;
        }
        // Les arrêts volontaires du pilote NVIDIA 621.47, lus dans sa DLL : ce qu'il annonce à Windows juste avant.
        static readonly Dictionary<string,string> Volontaires=new Dictionary<string,string>(StringComparer.Ordinal){
            {"fd8ab9","abandon du pilote après une erreur interne (raison 7)"},{"fbdbbd","pile écrasée (raison 2)"},{"fbdca5","contrôle de sécurité"},{"fbe500","contrôle de sécurité"},
            {"fd6d3c","paramètre invalide (raison 5)"},{"a55eb2","paramètre invalide (raison 5)"},{"ef1c5b","paramètre invalide (raison 5)"},
            {"fc3d68","retour de contexte refusé (raison 13)"},{"fc3da0","retour de contexte refusé (raison 13)"},{"fc3da8","retour de contexte refusé (raison 13)"}};
        static string Dire(Arret a){
            bool connu=a.Module=="nvwgf2umx.dll"&&a.Version=="32.0.16.2147"&&a.Code=="c0000409"&&Volontaires.ContainsKey(a.Decalage);
            string sens=connu?Volontaires[a.Decalage]:a.Code=="c0000409"?"arrêt volontaire, raison non connue pour cette version":a.Code=="c0000005"?"accès à une mémoire interdite":"";
            return a.Quand.ToString("dd/MM HH:mm:ss",Inv)+" · "+a.Module+" "+a.Version+" · code "+a.Code+", décalage "+a.Decalage+(sens.Length>0?" · "+sens:"");
        }

        // ---------- Le bilan ----------

        static readonly Regex Ligne=new Regex(@"\At=([0-9]{1,15}) image=([0-9]{1,12}) carte_mo=([0-9]{1,8}) budget_mo=([0-9]{1,8}) reserve_mo=([0-9]{1,9}) vive_mo=([0-9]{1,9}) pression=([0-9]{1,2}) programmes=([0-9]{1,9}) attendent=([0-9]{1,9}) fils=((?:[A-Z][A-Za-z]{2,24}:[0-9]{1,4},)*)[A-Za-z]{0,24}:?[0-9]{0,4} *\n?\z",Sans);
        sealed class Tour { internal long[] N; internal string Fils; }
        // Des places fixes, réécrites en rond : la plus grande heure est la dernière. Une place vide ou abîmée est passée. Trop d'étapes à la
        // fois : le moteur coupe la fin de la ligne, ses nombres restent bons.
        static List<Tour> Relire(string fichier){
            var l=new List<Tour>();
            if(!DetectionLocale.Local(fichier)||!File.Exists(fichier)||new FileInfo(fichier).Length>1048576)return l;
            var o=File.ReadAllBytes(fichier);
            for(int i=0;i+384<=o.Length;i+=384){
                var m=Ligne.Match(Encoding.ASCII.GetString(o,i,384));
                if(m.Success)l.Add(new Tour{N=Enumerable.Range(1,9).Select(k=>long.Parse(m.Groups[k].Value,Inv)).ToArray(),Fils=m.Groups[10].Value});
            }
            return l.GroupBy(t=>t.N[0]).Select(g=>g.First()).OrderBy(t=>t.N[0]).ToList();
        }
        static readonly Dictionary<string,string> Gestes=new Dictionary<string,string>(StringComparer.Ordinal){
            {"CardWait","attend la carte"},{"LineWait","attend la file d’envoi"},{"PipelineWait","attend un programme"},{"PipelineMake","fabrique un programme demandé"},
            {"TextureWait","attend une texture"},{"Making","crée un objet de la carte"},{"Sending","envoie à la carte"},{"StructureWait","attend le lancer de rayons"},{"PassWait","attend la passe des vues"},
            {"WideWait","attend les autres fils"},{"HeapLines","attend une écriture"},{"HeapCut","attend une écriture"},{"ListsWait","attend la traduction des listes"},
            {"SendsWait","attend les envois"},{"Presenting","présente l’image"},{"ReflexSleep","pause voulue avant l’image"},{"GuardsLock","attend un verrou des gardes"},
            {"JournalLock","attend un verrou du suivi"},{"ReadingWait","attend la mémoire du jeu"},{"ChangeWait","attend la mémoire du jeu"},{"Handler","note une écriture du jeu"}};
        static string Fils(string s){
            var l=s.Split(new[]{','},StringSplitOptions.RemoveEmptyEntries).Select(x=>{int i=x.IndexOf(':');string g;return (Gestes.TryGetValue(x.Substring(0,i),out g)?g:x.Substring(0,i))+" ("+x.Substring(i+1)+")";}).ToList();
            return l.Count==0?"rien de noté":String.Join(", ",l);
        }
        static string G(double octets){return (octets/Go).ToString("0.0",Fr)+" Go";}
        static string M(double mo){return mo.ToString("#,0",Fr).Replace('\u00a0',' ').Replace('\u202f',' ')+" Mo";}

        // Ce que le journal du moteur dit de la mémoire. Des nombres seulement : aucune ligne n'est recopiée.
        static readonly Regex Nombre=new Regex(@"(?<=^|[ (])([a-z][a-z_]{1,31})=(?:Some\()?([0-9]{1,12})(?=[ .)]|$)",Sans),Couple=new Regex(@" (?:headroom_mb|memoire_mb)=Some\(\(([0-9]{1,9}), ([0-9]{1,9})\)\)",Sans),
            SansCoeur=new Regex(@" prets sans coeur au plus ([0-9]{1,5}) ;",Sans),Relues=new Regex(@" pages relues du disque ([0-9]{1,9}),",Sans);
        static Dictionary<string,long> Nombres(string l){
            var d=new Dictionary<string,long>(StringComparer.Ordinal);
            foreach(Match m in Nombre.Matches(l))d[m.Groups[1].Value]=long.Parse(m.Groups[2].Value,Inv);
            return d;
        }
        static long V(Dictionary<string,long> d,string k){long n;return d!=null&&d.TryGetValue(k,out n)?n:0;}
        static void Moteur(StringBuilder b,string partie){
            string f=Path.Combine(partie,"play.log.err");
            if(!DetectionLocale.Local(f)||!File.Exists(f))return;
            Dictionary<string,long> fin=null,depart=null,chargement=null,basse=null,arrivee=null;
            long reserve=long.MaxValue,vive=long.MaxValue,carte=0,niveau=0,refus=0,pause=long.MaxValue;
            int releves=0,pauses=0,gels=0,sansCoeur=0,disque=0,arrivees=0,plafonds=0,echecs=0;
            DateTime heure=default(DateTime);
            using(var flux=new FileStream(f,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete)){
                flux.Position=Math.Max(0,flux.Length-256L*1048576);
                using(var sr=new StreamReader(flux,Encoding.UTF8,true,65536)){
                    string l;
                    while((l=sr.ReadLine())!=null){
                        if(l.Length<40||l.Length>16384)continue;
                        if(l.Contains("card memory summary")){
                            fin=Nombres(l);releves++;heure=RapportOnline1152.HeureDuJournal(l);
                            if(fin.ContainsKey("pc_commit_free_mb"))reserve=Math.Min(reserve,V(fin,"pc_commit_free_mb"));
                            if(fin.ContainsKey("pc_ram_free_mb"))vive=Math.Min(vive,V(fin,"pc_ram_free_mb"));
                            carte=Math.Max(carte,V(fin,"card_mb"));niveau=Math.Max(niveau,V(fin,"level"));refus=Math.Max(refus,V(fin,"refused")+V(fin,"no_room")+V(fin,"window_refused"));
                        }else if(l.Contains("host pipeline workers: started"))depart=depart??Nombres(l);
                        else if(l.Contains("low Windows memory headroom"))basse=basse??Nombres(l);
                        else if(l.Contains("it was held until every queued pipeline was made"))chargement=Nombres(l);
                        else if(l.Contains("graphics preload admission changed")){
                            var c=Couple.Match(l);
                            if(l.Contains("paused=true"))pauses++;
                            if(c.Success)pause=Math.Min(pause,Math.Min(long.Parse(c.Groups[1].Value,Inv),long.Parse(c.Groups[2].Value,Inv)));
                        }else if(l.Contains("gel (HNH, LARP_HNH_GELS)")){
                            gels++;
                            Match s=SansCoeur.Match(l),r=Relues.Match(l);
                            if(s.Success&&int.Parse(s.Groups[1].Value,Inv)>=4)sansCoeur++;
                            if(r.Success&&long.Parse(r.Groups[1].Value,Inv)>=2000)disque++;
                        }else if(l.Contains("(HNH, images) : l'image a attendu")){arrivees++;arrivee=arrivee??Nombres(l);}
                        else if(l.Contains("serve de Windows (HNH) :")&&l.Contains("agit=true"))plafonds++;
                        else if(l.Contains("host GPU failure"))echecs++;
                    }
                }
            }
            if(depart!=null)b.AppendLine("- Au lancement du moteur · mémoire vive libre "+M(V(depart,"avail_phys_mb"))+", "+V(depart,"workers")+" fils pour les programmes de l’image.");
            if(basse!=null)b.AppendLine("- Mémoire basse pendant la préparation des programmes · réserve de Windows "+M(V(basse,"avail_commit_mb"))+", mémoire vive "+M(V(basse,"avail_phys_mb"))+". Le moteur est descendu à "+V(basse,"workers")+" fil(s).");
            if(chargement!=null)b.AppendLine("- Chargement · "+V(chargement,"kept_preloaded")+" programmes de l’image gardés prêts, "+V(chargement,"preload_ram_skipped")+" laissés de côté faute de mémoire, en "
                +(V(chargement,"ms")/1000).ToString(Inv)+" s."+(pauses>0?" Préparation arrêtée "+pauses+" fois"+(pause==long.MaxValue?".":", au plus bas "+M(pause)+" libres."):""));
            if(arrivee!=null)b.AppendLine("- Première attente du monde · "+V(arrivee,"manquaient")+" programmes"+(arrivee.ContainsKey("prets")?", dont "+V(arrivee,"prets")+" prêts sur le disque":"")+", "+V(arrivee,"renforts")+" fils, "+M(V(arrivee,"ms")).Replace(" Mo"," ms")+". "+arrivees+" attente(s) en tout.");
            if(fin!=null)b.AppendLine("- Mémoire pendant la partie, "+releves+" relevés du moteur · réserve de Windows au plus bas "+(reserve==long.MaxValue?"inconnue":M(reserve))+", mémoire vive au plus bas "+(vive==long.MaxValue?"inconnue":M(vive))
                +", carte au plus "+M(carte)+" sur "+M(V(fin,"budget_mb"))+", pression au plus "+niveau+" sur 4, places refusées "+refus+".");
            if(fin!=null&&heure!=default(DateTime))b.AppendLine("- Dernier de ces relevés à "+heure.ToString("HH:mm:ss",Inv)+" · réserve de Windows "+M(V(fin,"pc_commit_free_mb"))+", mémoire vive "+M(V(fin,"pc_ram_free_mb"))+", carte "+M(V(fin,"card_mb"))
                +", mémoire réservée par le jeu "+M(V(fin,"committed_mb"))+".");
            if(plafonds>0)b.AppendLine("- Le moteur s’est retenu de remplir la carte "+plafonds+" fois, pour laisser de la réserve à Windows.");
            if(gels>0)b.AppendLine("- Gels de 100 ms ou plus notés par le moteur · "+gels+", dont "+sansCoeur+" où quatre fils ou plus attendaient un cœur, et "+disque+" avec beaucoup de mémoire relue du disque.");
            if(echecs>0)b.AppendLine("- Carte graphique perdue, signalée par le moteur · "+echecs+" fois.");
        }
        static Dictionary<string,string> Lue(string partie){
            var d=new Dictionary<string,string>(StringComparer.Ordinal);
            string f=Path.Combine(partie,Fiche);
            if(DetectionLocale.Local(f)&&File.Exists(f)&&new FileInfo(f).Length<=4096)
                foreach(string l in File.ReadAllLines(f)){int i=l.IndexOf('=');if(i>0)d[l.Substring(0,i)]=l.Substring(i+1);}
            return d;
        }
        // « depart » : l'heure de ce PC. « anomalie » : la partie s'est mal finie, le détail des derniers instants est utile.
        internal static void Bilan(StringBuilder b,string partie,DateTime depart,bool anomalie){
            var d=Lue(partie);
            Func<string,long> n=k=>{string s;long x;return d.TryGetValue(k,out s)&&long.TryParse(s,NumberStyles.AllowLeadingSign,Inv,out x)?x:0;};
            Func<string,string> t=k=>{string s;return d.TryGetValue(k,out s)?s:"";};
            b.AppendLine("\n## Ce PC et sa mémoire\n");
            if(d.Count>0){
                b.AppendLine("- Processeur · "+(Nom.IsMatch(t("processeur"))?t("processeur"):"inconnu")+" · "+n("rapides")+" cœurs rapides, "+n("economes")+" petits, "+n("fils")+" fils."+(n("batterie")==1?" Sur batterie au départ : un portable y est bien plus lent.":""));
                b.AppendLine("- Au départ · carte de "+G(n("carte"))+". Mémoire vive "+G(n("vive"))+", dont "+G(n("vivelibre"))+" libres. Réserve de Windows "+G(n("reserve"))+", dont "+G(n("reservelibre"))+" libres. Fichier d’échange "
                    +(t("echange").Length>0&&Nom.IsMatch(t("echange"))?t("echange"):"inconnu")+(n("disque")>0?", "+G(n("disque"))+" libres sur son disque":"")+".");
                string pourquoi=Pourquoi(t("court"),n("coeurs")==1,n("sansgeneration")==1);
                b.AppendLine("- Mode léger · "+(pourquoi.Length>0?"oui, "+pourquoi+".":"non, ce PC n’en a pas besoin."));
            }
            Moteur(b,partie);
            var tours=Relire(Path.Combine(partie,Temoin));
            if(tours.Count>0){
                var x=tours.Last();
                b.AppendLine("- Tout dernier relevé, dix fois par seconde · image "+x.N[1]+", carte "+M(x.N[2])+" sur "+M(x.N[3])+", réserve de Windows "+M(x.N[4])+", mémoire vive "+M(x.N[5])+", pression "+x.N[6]+" sur 4, "
                    +x.N[7]+" programme(s) en fabrication, "+x.N[8]+" en attente. Nos fils · "+Fils(x.Fils)+".");
                if(anomalie){
                    b.AppendLine("\n| Avant la fin | Image | Carte | Réserve de Windows | Mémoire vive | Pression | Programmes en cours + en attente | Nos fils |\n|---:|---:|---:|---:|---:|---:|---:|---|");
                    var choisis=tours.Where(y=>x.N[0]-y.N[0]<=1000).Concat(new long[]{3,5,10,20,30,45,60,90}.Select(s=>tours.OrderBy(y=>Math.Abs(x.N[0]-y.N[0]-s*1000)).First())).Distinct().OrderByDescending(y=>y.N[0]);
                    foreach(var y in choisis)b.AppendLine("| "+((x.N[0]-y.N[0])/1000.0).ToString("0.0",Fr)+" s | "+y.N[1]+" | "+M(y.N[2])+" | "+M(y.N[4])+" | "+M(y.N[5])+" | "+y.N[6]+" | "+y.N[7]+" + "+y.N[8]+" | "+Fils(y.Fils)+" |");
                    b.AppendLine();
                }
            }
            var arrets=Arrets();
            if(arrets.Count==0)return;
            b.AppendLine("- Arrêts dans la carte graphique notés par Windows depuis "+Jours+" jours · "+arrets.Count+".");
            foreach(var a in arrets.Take(5))b.AppendLine("  - "+Dire(a)+".");
            // Une partie arrêtée avant celle-ci, dont le journal est encore là : son bilan d'alors ne disait rien de la mémoire.
            var avant=Avant(partie,depart,arrets);
            if(avant==null)return;
            b.AppendLine("\n### La partie arrêtée du "+avant.Item2.ToString("dd/MM à HH:mm",Inv)+"\n");
            Moteur(b,avant.Item1);
        }
        static Tuple<string,DateTime> Avant(string partie,DateTime depart,List<Arret> arrets){
            string racine=Path.GetDirectoryName(partie);
            if(!DetectionLocale.Local(racine)||!Directory.Exists(racine))return null;
            var dossiers=Directory.GetDirectories(racine,"20*-mods").Where(d=>!Chemins.Memes(d,partie)).OrderByDescending(d=>d,StringComparer.Ordinal).Take(60).ToList();
            foreach(var a in arrets.Where(a=>a.Quand<depart).OrderByDescending(a=>a.Quand))
                foreach(string d in dossiers){
                    DateTime debut,fin;
                    if(Bornes(d,out debut,out fin)&&a.Quand>=debut&&a.Quand<=fin.AddMinutes(2)&&File.Exists(Path.Combine(d,"play.log.err")))return Tuple.Create(d,a.Quand);
                }
            return null;
        }
    }
}
