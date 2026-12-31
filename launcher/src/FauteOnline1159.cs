// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;

namespace Hnh {
    // Où le jeu est tombé, ou s'est bloqué : un module connu et une position dans ce module, les mêmes sur tous les PC.
    // Aucun nom de fil, registre, pointeur, chemin ni message n'est repris. Une position dit où chercher, pas qui est en cause.
    internal sealed class FauteOnline1159 {
        const RegexOptions Sans=RegexOptions.CultureInvariant;
        static readonly Regex Faute=new Regex(@"larp: (unhandled|first-chance) exception 0x([0-9a-fA-F]{8}) at ([A-Za-z0-9_.\-]{1,64})\+0x([0-9a-fA-F]{1,9})(?: \((read|write|execute) 0x([0-9a-fA-F]{1,16}))?",Sans);
        static readonly Regex Etage=new Regex(@"#([0-9]{1,2}) {1,3}([A-Za-z0-9_.\-]{1,64}?\.(?:dll|exe|asi))\+0x([0-9a-fA-F]{1,9})",Sans|RegexOptions.IgnoreCase);
        static readonly Regex Image=new Regex(@"^larp-image-([0-9a-f]{8})[0-9a-f]{8}\.dll$",Sans|RegexOptions.IgnoreCase);
        static readonly HashSet<string> Systeme=new HashSet<string>(StringComparer.OrdinalIgnoreCase){
            "ntdll.dll","kernel32.dll","kernelbase.dll","user32.dll","win32u.dll","ucrtbase.dll","vcruntime140.dll","vcruntime140_1.dll","msvcp140.dll"};
        // Pilotes, bibliothèques graphiques et surimpressions courantes : le nom seul aide à écarter une cause extérieure.
        static readonly HashSet<string> Connus=new HashSet<string>(StringComparer.OrdinalIgnoreCase){
            "nvwgf2umx.dll","nvldumdx.dll","atidxx64.dll","amdxx64.dll","amdxc64.dll","igd12umd64.dll","d3d12.dll","d3d12core.dll","dxgi.dll","vulkan-1.dll",
            "sl.interposer.dll","sl.common.dll","sl.dlss_g.dll","nvngx_dlss.dll","nvngx_dlssg.dll","dstorage.dll","dstoragecore.dll","xaudio2_9.dll",
            "rtsshooks64.dll","discordhook64.dll","gameoverlayrenderer64.dll","graphics-hook64.dll","medal-hook64.dll","owclient.dll"};
        static readonly HashSet<string> Carte=new HashSet<string>(StringComparer.OrdinalIgnoreCase){
            "nvwgf2umx.dll","nvldumdx.dll","nvgpucomp64.dll","atidxx64.dll","amdxx64.dll","amdxc64.dll","igd12umd64.dll","d3d12.dll","d3d12core.dll","dxgi.dll","vulkan-1.dll",
            "sl.interposer.dll","sl.common.dll","sl.dlss_g.dll","nvngx_dlss.dll","nvngx_dlssg.dll"};
        // Ce que le moteur écrit quand la carte ne répond plus, et les codes avec lesquels il s'arrête alors de lui-même : Windows n'en note rien.
        internal static readonly Regex CartePerdue=new Regex(@"DXGI_ERROR_DEVICE_(?:REMOVED|HUNG|RESET)|device removed|host GPU failure|0x887A000[567]\b",Sans|RegexOptions.IgnoreCase);
        static bool CodeDeCartePerdue(int code){
            uint c=unchecked((uint)code);
            return c>=0x887A0005&&c<=0x887A0007;
        }
        // Le jeu est-il tombé dans la carte graphique ou son pilote ? « categorie » vient de Windows (Incident1153) ; quand il se tait,
        // le code de fin et le journal du moteur disent le reste.
        internal static bool DansLaCarte(string partie,string categorie,int code){
            if(CodeDeCartePerdue(code))return true;
            if(categorie=="pilote graphique"||categorie=="interface graphique")return true;
            if(categorie=="menu Online"||categorie=="module réseau HNH")return false;
            foreach(string nom in new[]{"play.log.err","play.log"}){
                string f=System.IO.Path.Combine(partie,nom);
                if(!DetectionLocale.Local(f)||!System.IO.File.Exists(f))continue;
                bool? dedans=null;
                using(var flux=new System.IO.FileStream(f,System.IO.FileMode.Open,System.IO.FileAccess.Read,System.IO.FileShare.ReadWrite|System.IO.FileShare.Delete)){
                    flux.Position=Math.Max(0,flux.Length-4194304);
                    using(var sr=new System.IO.StreamReader(flux,Encoding.UTF8)){
                        string l;
                        while((l=sr.ReadLine())!=null){
                            if(l.Length>16384)continue;
                            if(CartePerdue.IsMatch(l)){dedans=true;continue;}
                            if(!l.Contains("larp: unhandled exception"))continue;
                            var m=Faute.Match(l);
                            // (La première faute compte : les suivantes sont celles des autres fils, emportés par elle.)
                            if(m.Success&&m.Groups[1].Value=="unhandled"&&dedans==null)dedans=Carte.Contains(m.Groups[3].Value);
                        }
                    }
                }
                if(dedans.HasValue)return dedans.Value;
            }
            return false;
        }
        enum Lecture { Rien, Pile, Fils }
        Lecture lecture;
        bool separee=true;
        int fautes;
        string code,ou,acces;
        readonly SortedDictionary<int,List<string>> pile=new SortedDictionary<int,List<string>>();
        // Le relevé de blocage : seuls les fils passés par le menu ou le réseau HNH sont gardés.
        readonly List<List<string>> menu=new List<List<string>>();
        List<string> fil;
        bool filDuMenu;
        int releves;
        DateTime heureReleve;

        static string Position(string module,string offset){
            string position="+0x"+offset.TrimStart('0').ToUpperInvariant().PadLeft(1,'0');
            var image=Image.Match(module);
            if(image.Success)return "jeu "+image.Groups[1].Value.ToLowerInvariant()+position;
            switch(module.ToLowerInvariant()){
                case "vodka.exe":return "moteur"+position;
                case "trainer.asi":return "menu Online"+position;
                case "hnh_online.dll":return "réseau HNH"+position;
                case "shvi_core.dll":return "ScriptHook"+position;
            }
            if(Systeme.Contains(module))return "Windows";
            return Connus.Contains(module)?module.ToLowerInvariant():"module non classé";
        }
        void Clore(){
            if(fil!=null&&filDuMenu&&menu.Count<2)menu.Add(fil);
            fil=null;filDuMenu=false;
        }
        // Une ligne datée sépare deux signaux. Plusieurs fils peuvent écrire le leur en même temps, parfois sur la même ligne.
        internal void Lire(string l,bool datee,string derniereDatee){
            if(datee){
                if(lecture==Lecture.Fils)Clore();
                lecture=Lecture.Rien;separee=true;
                return;
            }
            if(l.StartsWith("larp: stacks of ",StringComparison.Ordinal)){
                Clore();menu.Clear();
                releves++;heureReleve=RapportOnline1152.HeureDuJournal(derniereDatee);lecture=Lecture.Fils;
                return;
            }
            if(lecture==Lecture.Fils&&l.StartsWith("  thread ",StringComparison.Ordinal)){
                Clore();fil=new List<string>();
                return;
            }
            var faute=Faute.Match(l);
            if(lecture!=Lecture.Rien)foreach(Match e in Etage.Matches(l)){
                string module=e.Groups[2].Value,position=Position(module,e.Groups[3].Value);
                if(lecture==Lecture.Fils){
                    if(fil==null||fil.Count>=40)continue;
                    fil.Add(position);
                    filDuMenu|=module.Equals("trainer.asi",StringComparison.OrdinalIgnoreCase)||module.Equals("hnh_online.dll",StringComparison.OrdinalIgnoreCase);
                }else{
                    int n=int.Parse(e.Groups[1].Value,CultureInfo.InvariantCulture);
                    List<string> places;
                    if(n>24)continue;
                    if(!pile.TryGetValue(n,out places))pile[n]=places=new List<string>();
                    if(places.Count<2&&!places.Contains(position))places.Add(position);
                }
            }
            if(!faute.Success)return;
            if(lecture==Lecture.Fils)Clore();
            if(faute.Groups[1].Value=="first-chance"){lecture=Lecture.Rien;return;}
            lecture=Lecture.Pile;
            if(!separee){fautes++;return;}
            separee=false;fautes=1;pile.Clear();
            code=faute.Groups[2].Value.ToUpperInvariant();
            ou=Position(faute.Groups[3].Value,faute.Groups[4].Value);
            acces=null;
            if(!faute.Groups[5].Success)return;
            string sens=faute.Groups[5].Value=="read"?"lecture":faute.Groups[5].Value=="write"?"écriture":"exécution";
            ulong adresse;
            // Près de zéro, la valeur est la place d'un champ dans un objet absent. Plus loin, ce serait un pointeur : il n'est pas repris.
            acces=UInt64.TryParse(faute.Groups[6].Value,NumberStyles.HexNumber,CultureInfo.InvariantCulture,out adresse)&&adresse<0x10000
                ?sens+" dans un objet absent, champ 0x"+adresse.ToString("X",CultureInfo.InvariantCulture):sens+" à une adresse invalide";
        }
        // « jeu b99f876b+0x10, +0x20, moteur+0x30 » : le nom n'est répété que s'il change.
        static string Suite(IEnumerable<string> places){
            var s=new StringBuilder();
            string avant=null;
            foreach(string p in places){
                int i=p.IndexOf('+');
                string nom=i<0?p:p.Substring(0,i);
                if(i<0&&nom==avant)continue;
                if(s.Length>0)s.Append(", ");
                s.Append(nom==avant?p.Substring(i):p);
                avant=nom;
            }
            return s.ToString();
        }
        internal bool Vue{get{return ou!=null||releves>0;}}
        internal void Ecrire(StringBuilder b){
            if(lecture==Lecture.Fils)Clore();
            if(!Vue)return;
            if(ou!=null){
                b.AppendLine("- Position de la faute · "+ou+" · 0x"+code+(acces==null?"":" · "+acces)+(fautes>1?" · "+fautes+" fils au même moment":"")+".");
                var appels=pile.Where(e=>e.Key>0).SelectMany(e=>e.Value).ToList();
                if(appels.Count>0)b.AppendLine("- Appels en cours, du plus récent au plus ancien · "+Suite(appels)+".");
            }
            if(releves>0){
                b.AppendLine("- Blocage relevé par le moteur"+(heureReleve==default(DateTime)?"":" vers "+heureReleve.ToString("HH:mm:ss",CultureInfo.InvariantCulture))+(releves>1?" · "+releves+" relevés, le dernier est décrit":"")+".");
                foreach(var f in menu)b.AppendLine("- Où en était le menu Online · "+Suite(f)+".");
                if(menu.Count==0)b.AppendLine("- Le menu Online n’avait aucun appel en cours dans ce relevé.");
            }
            b.AppendLine("- Ces positions sont les mêmes sur tous les PC avec les mêmes fichiers. Elles disent où chercher, pas qui est en cause.");
        }
    }

    // Les lignes ajoutées au journal par le menu 1.15.9 : durées et comptes, sans joueur, modèle ni position.
    internal sealed class MenuOnline1159 {
        static readonly Regex Ligne=new Regex(@"^\[[0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3}\] .{0,80}?hnh_(?:voiture1159 conduite_ms=([0-9]{1,9}) pres_ms=([0-9]{1,9}) perdue_ms=([0-9]{1,9}) pire_dm=([0-9]{1,6}) renonce=([0-9]{1,9})"
            +@"|freins places=([0-3]),([0-3]),([0-3]),([0-3]) relais=([0-9]{1,3})|style1159 etat=partiel corps=(egal|different) refuses=([0-9a-f]{7}))\s*$",RegexOptions.CultureInvariant);
        static readonly string[] Familles={"visage","corpulence","cheveux","muscles","collier",null,"sourcils","lunettes",null,"haut","bas","chaussures","couleur des cheveux",
            "chapeau","montre","bracelet","bague","boucles d’oreilles","gants","écharpe","ceinture","chaussettes",null,"barbe","barbe"};
        long conduite,pres,perdue,renonce;
        int pire,voitures,freins,niveau,relais,tenues,autresCorps;
        uint refuses;
        double ralenti;
        DateTime depuis;
        internal static bool Reconnait(string l){return l.Contains("hnh_voiture1159 ")||l.Contains("hnh_freins ")||l.Contains("hnh_style1159 ");}
        static long N(Group g){return long.Parse(g.Value,CultureInfo.InvariantCulture);}
        internal bool Lire(string l,DateTime t){
            var m=Ligne.Match(l);
            if(!m.Success)return false;
            var g=m.Groups;
            if(g[1].Success){
                voitures++;conduite+=N(g[1]);pres+=N(g[2]);perdue+=N(g[3]);renonce+=N(g[5]);
                pire=Math.Max(pire,(int)N(g[4]));
            }else if(g[6].Success){
                freins++;
                int haut=0;
                for(int i=6;i<10;i++)haut=Math.Max(haut,(int)N(g[i]));
                if(depuis!=default(DateTime)&&t>depuis)ralenti+=(t-depuis).TotalSeconds;
                depuis=haut>0?t:default(DateTime);
                niveau=Math.Max(niveau,haut);relais=Math.Max(relais,(int)N(g[10]));
            }else{
                tenues++;
                if(g[11].Value=="different")autresCorps++;
                refuses|=uint.Parse(g[12].Value,NumberStyles.HexNumber,CultureInfo.InvariantCulture);
            }
            return true;
        }
        static string Manques(uint masque){
            return string.Join(", ",Enumerable.Range(0,28).Where(i=>(masque>>i&1)!=0)
                .Select(i=>i<Familles.Length&&Familles[i]!=null?Familles[i]:"autre pièce").Distinct());
        }
        internal void Ecrire(StringBuilder b,DateTime fin){
            if(voitures+freins+tenues==0)return;
            b.AppendLine("\n## Mesures ajoutées en 1.15.9\n");
            if(conduite>0){
                b.AppendLine("- Voitures conduites par les autres, vues d’ici · "+(conduite/1000)+" s suivies, "+(100*pres/conduite)+" % du temps à moins de 3 m de leur place. Pire écart "+(pire/10.0).ToString("0.0",CultureInfo.InvariantCulture)+" m.");
                b.AppendLine("- Vitesse donnée puis perdue dans le jeu · "+(100*perdue/conduite)+" % du temps. Un choc ou un mur l’explique aussi.");
            }
            if(renonce>0)b.AppendLine("- Voitures garées laissées au repos, faute de pouvoir rejoindre leur place · "+renonce+" fois.");
            if(freins>0){
                double total=ralenti+(depuis!=default(DateTime)&&fin>depuis?(fin-depuis).TotalSeconds:0);
                b.AppendLine(niveau==0?"- Envois réseau · jamais ralentis.":"- Envois réseau · ralentis pendant "+total.ToString("0",CultureInfo.InvariantCulture)+" s pour suivre la ligne, niveau le plus haut "+niveau+" sur 3.");
                b.AppendLine(relais==0?"- Relais Internet · n’a pas annoncé de limitation de ce PC.":"- Relais Internet · a limité le débit de ce PC "+(relais>=255?"au moins 255":relais.ToString(CultureInfo.InvariantCulture))+" fois.");
            }
            if(tenues>0)b.AppendLine("- Tenues montrées en partie · "+tenues+", dont "+autresCorps+" avec un corps différent."+(refuses==0?"":" Pièces que ce PC ne peut pas montrer · "+Manques(refuses)+"."));
        }
    }

    // Les lignes du menu 1.16, « hnh_monde cle=valeur… ». Leurs mesures peuvent encore changer de nom : chacune est montrée
    // telle quelle, pourvu qu'elle ait la forme d'un compte. Le reste de la ligne est écarté, sans être recopié.
    internal sealed class Mesures1160 {
        const RegexOptions Sans=RegexOptions.CultureInvariant;
        const int Maximum=200;
        // « monde », « pouvoirs », et tout sujet qui porte 1160 ou 1161 : une mesure ajoutée au menu se montre sans rien changer ici.
        const string Sujet="hnh_(monde|pouvoirs|[a-z]{2,20}(?=116[01] ))(?:116[01])?";
        static readonly Regex Ligne=new Regex(@"^\[[0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{3}\] .{0,80}?"+Sujet+" (.+)$",Sans);
        static readonly Regex Est=new Regex(Sujet+" ",Sans);
        static readonly Regex Jeton=new Regex(@"\A([a-z0-9_]{1,32})=([0-9,./-]{1,40})\z",Sans);
        // Un compte ou une durée ; des petits comptes par place, « 3,0,1 » ; une part, « 40/64 ». Une suite signée, décimale
        // ou grande a la forme d'une position, quatre nombres à points celle d'une adresse : rien de cela ne passe.
        static readonly Regex Nombre=new Regex(@"\A-?[0-9]{1,9}(?:\.[0-9]{1,6})?\z",Sans);
        static readonly Regex Petits=new Regex(@"\A[0-9]{1,3}(?:[,/][0-9]{1,3}){1,15}\z",Sans);
        static readonly Regex Part=new Regex(@"\A([0-9]{1,9})/([0-9]{1,9})\z",Sans);
        // Un seul nombre peut encore dire où est un joueur, ou qui il est : ces noms-là ne passent jamais.
        static readonly HashSet<string> Interdits=new HashSet<string>(StringComparer.Ordinal){"x","y","z","px","py","pz","pos","position","positions",
            "coord","coords","coordonnees","lieu","lat","lon","code","codes","pin","cle","jeton","id","ids","identite","ip","adresse","port","joueur","modele","pid","nom","pseudo"};
        internal static bool Reservee(string cle){return cle.Split('_').Any(Interdits.Contains);}
        static bool Permise(string cle,string valeur){
            if(Reservee(cle))return false;
            if(Nombre.IsMatch(valeur)||Petits.IsMatch(valeur))return true;
            var p=Part.Match(valeur);
            return p.Success&&int.Parse(p.Groups[1].Value,CultureInfo.InvariantCulture)<=int.Parse(p.Groups[2].Value,CultureInfo.InvariantCulture);
        }
        sealed class Mesure {internal string Derniere;internal double? Haut;internal int Releves;}
        readonly SortedDictionary<string,Dictionary<string,Mesure>> tout=new SortedDictionary<string,Dictionary<string,Mesure>>(StringComparer.Ordinal);
        int nombre,ecartes;
        internal static bool Reconnait(string l){return l.Contains("hnh_")&&Est.IsMatch(l);}
        // Faux si la ligne ne donne aucune mesure alors qu'elle devrait.
        internal bool Lire(string l){
            var m=Ligne.Match(l);
            if(!m.Success)return false;
            // Une phrase du menu, « voitures suspendues deux minutes » : ni une mesure, ni une incohérence.
            if(m.Groups[2].Value.IndexOf('=')<0)return true;
            string sujet=m.Groups[1].Value;
            bool garde=false;
            foreach(string mot in m.Groups[2].Value.Split(new[]{' '},StringSplitOptions.RemoveEmptyEntries)){
                var j=Jeton.Match(mot);
                string cle=j.Groups[1].Value,valeur=j.Groups[2].Value;
                if(!j.Success||!Permise(cle,valeur)){ecartes++;continue;}
                Dictionary<string,Mesure> mesures;
                Mesure v;
                if(!tout.TryGetValue(sujet,out mesures))tout[sujet]=mesures=new Dictionary<string,Mesure>(StringComparer.Ordinal);
                if(!mesures.TryGetValue(cle,out v)){
                    if(nombre>=Maximum){ecartes++;continue;}
                    nombre++;
                    mesures[cle]=v=new Mesure();
                }
                v.Derniere=valeur;v.Releves++;
                garde=true;
                if(!Nombre.IsMatch(valeur))continue;
                double n=double.Parse(valeur,CultureInfo.InvariantCulture);
                v.Haut=v.Haut.HasValue?Math.Max(v.Haut.Value,n):n;
            }
            return garde;
        }
        internal void Ecrire(StringBuilder b){
            if(nombre+ecartes==0)return;
            b.AppendLine("\n## Mesures 1.16\n");
            if(nombre>0){
                b.AppendLine("| Sujet | Mesure | Dernière valeur | Plus haute | Relevés |\n|---|---|---:|---:|---:|");
                foreach(var s in tout)foreach(var v in s.Value)
                    b.AppendLine("| "+s.Key+" | "+v.Key+" | "+v.Value.Derniere+" | "
                        +(v.Value.Haut.HasValue?v.Value.Haut.Value.ToString("0.######",CultureInfo.InvariantCulture):"—")+" | "+v.Value.Releves+" |");
                b.AppendLine("\nValeurs notées par le menu sur ce PC, sans interprétation.");
            }
            if(ecartes>0)b.AppendLine("- Mots écartés parce qu’ils ne sont pas de simples comptes · "+ecartes+".");
        }
    }
}
