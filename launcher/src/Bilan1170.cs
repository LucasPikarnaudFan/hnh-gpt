// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;

namespace Hnh {
    // Les lignes du menu 1.17, « hnh_voitures1170 ecart_cm=35 pire_cm=120 » : une par sujet, toutes les dix secondes au plus, et chaque
    // nombre vaut pour ces dix secondes. Le bilan en garde le plus petit, la moyenne et le plus grand, et en tire ses phrases du début.
    // Une clé qui pourrait dire où est un joueur, ou qui il est, est jetée sans être recopiée.
    internal sealed class Bilan1170 {
        const RegexOptions Sans=RegexOptions.CultureInvariant;
        const int Maximum=300;
        static readonly CultureInfo Inv=CultureInfo.InvariantCulture,Fr=new CultureInfo("fr-FR",false);
        static readonly Regex Ligne=new Regex(@"(?:^|[ \]])hnh_([a-z]{2,20})1170 (.+)$",Sans);
        static readonly Regex Jeton=new Regex(@"\A([a-z0-9_]{1,32})=(-?[0-9]{1,9}(?:\.[0-9]{1,6})?)\z",Sans);
        sealed class Serie {
            internal double Min=double.MaxValue,Max=double.MinValue,Somme,Derniere;
            internal int N;
            internal double Moyenne {get{return Somme/N;}}
        }
        readonly SortedDictionary<string,SortedDictionary<string,Serie>> tout=new SortedDictionary<string,SortedDictionary<string,Serie>>(StringComparer.Ordinal);
        readonly SortedSet<int> refusSiege=new SortedSet<int>();
        int nombre,ecartes;

        internal static bool Reconnait(string l){return l.Contains("1170 ")&&l.Contains("hnh_")&&Ligne.IsMatch(l);}
        // Faux si la ligne ne donne aucun nombre alors qu'elle devrait.
        internal bool Lire(string l){
            var m=Ligne.Match(l);
            if(!m.Success)return false;
            if(m.Groups[2].Value.IndexOf('=')<0)return true;     // une phrase du menu, pas une mesure
            string sujet=m.Groups[1].Value;
            bool garde=false;
            var nombres=new List<KeyValuePair<string,double>>();
            foreach(string mot in m.Groups[2].Value.Split(new[]{' '},StringSplitOptions.RemoveEmptyEntries)){
                var j=Jeton.Match(mot);
                string cle=j.Groups[1].Value;
                if(!j.Success||Mesures1160.Reservee(cle)){ecartes++;continue;}
                nombres.Add(new KeyValuePair<string,double>(cle,double.Parse(j.Groups[2].Value,Inv)));
            }
            // Personne en vue pendant ces dix secondes : l'écart écrit est un zéro d'absence, pas une mesure. Il embellirait la moyenne.
            bool absent=nombres.Any(x=>x.Key=="copies")?nombres.Any(x=>x.Key=="copies"&&x.Value<=0):
                nombres.Any(x=>x.Key=="ecart_cm"&&x.Value==0)&&nombres.Any(x=>x.Key=="pire_cm"&&x.Value==0);
            foreach(var x in nombres){
                string cle=x.Key;
                if(absent&&(cle=="ecart_cm"||cle=="pire_cm"||cle.StartsWith("hauteur",StringComparison.Ordinal))){garde=true;continue;}
                // Un numéro n'a ni moyenne ni plus grand : il est dit en mots.
                if(cle=="raison"&&sujet.StartsWith("siege",StringComparison.Ordinal)){if(x.Value>0)refusSiege.Add((int)x.Value);garde=true;continue;}
                SortedDictionary<string,Serie> mesures;
                Serie s;
                if(!tout.TryGetValue(sujet,out mesures))tout[sujet]=mesures=new SortedDictionary<string,Serie>(StringComparer.Ordinal);
                if(!mesures.TryGetValue(cle,out s)){
                    if(nombre>=Maximum){ecartes++;continue;}
                    nombre++;
                    mesures[cle]=s=new Serie();
                }
                double n=x.Value;
                s.Min=Math.Min(s.Min,n);s.Max=Math.Max(s.Max,n);s.Somme+=n;s.Derniere=n;s.N++;
                garde=true;
            }
            return garde;
        }
        Serie S(string sujet,string cle){
            SortedDictionary<string,Serie> mesures;
            Serie s;
            return tout.TryGetValue(sujet,out mesures)&&mesures.TryGetValue(cle,out s)?s:null;
        }
        double Total(string sujet,string cle){var s=S(sujet,cle);return s==null?0:s.Somme;}
        // La hauteur moyenne quand la ligne la donne ; sinon la moyenne des pires, plus sévère.
        Serie Hauteur(string sujet){return S(sujet,"hauteur_moy_cm")??S(sujet,"hauteur_moyenne_cm")??S(sujet,"hauteur_cm");}

        // ---------- Les phrases du début ----------

        static string Loin(double cm){return cm<100?cm.ToString("0",Inv)+" cm":(cm/100).ToString("0.0",Fr)+" m";}
        static string Temps(double ms){return ms<1000?ms.ToString("0",Inv)+" ms":(ms/1000).ToString("0.0",Fr)+" s";}
        // Jamais « 100 % » tant qu'il en manque un.
        static string Part(double n,double total){return Math.Floor(100*Math.Max(0,Math.Min(1,n/total))+1e-9).ToString("0",Inv)+" %";}

        // La même rue pour tous : ce que montre ce PC, comparé à ce que dit celui qui tient la rue.
        string Monde(){
            double attendus=0,montres=0,trop=0,doubles=0;
            bool vu=false;
            foreach(string d in new[]{"population","circulation"}){
                if(S(d,"attendus")==null||S(d,"montres")==null)continue;
                vu=true;
                attendus+=Total(d,"attendus");montres+=Total(d,"montres");trop+=Total(d,"trop");doubles+=Total(d,"doubles");
            }
            if(!vu)return null;
            if(attendus<=0)return "aucune rue commune pendant cette partie";
            double part=montres/attendus,plus=trop/attendus;
            return (part>=.9&&plus<=.1?"oui":part>=.7&&plus<=.3?"presque":"non")
                +". Ce PC montrait "+Part(montres,attendus)+" des passants et des voitures de la rue commune"
                +(trop>0?", et "+(plus<.01?"moins de 1 %":"environ "+Math.Round(100*plus).ToString("0",Inv)+" %")+" en trop, que les autres ne voyaient pas":"")
                +(doubles>0?". Des doubles ont été vus":"");
        }
        string Voitures(){
            var dits=new List<string>();
            int etat=0;
            foreach(var d in new[]{new[]{"voitures","Celles des amis"},new[]{"circulation","Celles de la rue"}}){
                Serie moyen=S(d[0],"ecart_cm"),pire=S(d[0],"pire_cm"),haut=S(d[0],"hauteur_cm"),manque=S(d[0],"manquantes"),copies=S(d[0],"copies");
                if(moyen==null&&pire==null||copies!=null&&copies.Max<=0)continue;
                double e=(moyen??pire).Moyenne,h=haut==null?0:Hauteur(d[0]).Moyenne;
                etat=Math.Max(etat,e>300||h>100?2:e>100||h>50||manque!=null&&manque.Moyenne>=.5?1:0);
                dits.Add(d[1]+" : "+(moyen==null?"":"écart moyen "+Loin(e)+", ")+(pire==null?"":"pire "+Loin(pire.Max))
                    +(haut==null?"":", hauteur "+Loin(haut.Max)+" au pire")+(manque!=null&&manque.Max>0?", jusqu’à "+manque.Max.ToString("0",Inv)+" manquante(s)":""));
            }
            return dits.Count==0?null:new[]{"oui","presque","non"}[etat]+". "+String.Join(". ",dits);
        }
        static readonly string[] Raisons={"regle","règle de la partie","passif","mode passif","loin","trop loin","vieux","arrivés trop tard","mort","joueur déjà à terre","repit","juste après un retour en jeu",
            "vite","trop de coups à la fois","double","déjà comptés","voiture","en voiture","porte","en montant ou en descendant","mission","en mission","pied","joueur pas debout","protege","joueur protégé",
            "absent","ami pas là","forme","coup mal reçu","autres","autres raisons"};
        // « donnes », « envoyes », « groupes » : mes coups sur un ami, et ceux qui sont partis vers son PC. « recus », « comptes » : ceux des amis sur moi,
        // et ceux qui m'ont touché. Ce que mes coups lui ont fait se lit chez lui : ce PC-ci ne le dit pas à sa place.
        string Coups(){
            Serie regle=S("combat","regle");
            if(regle==null&&S("combat","donnes")==null&&S("combat","recus")==null)return null;
            string dit=regle==null?"":regle.Max<=0?"La règle de cette partie : on ne se blesse pas":regle.Min>0?"La règle de cette partie : on peut se blesser":"La règle a changé pendant la partie";
            double d=Total("combat","donnes"),partis=Math.Max(0,Math.Min(d,Total("combat","envoyes")+Total("combat","groupes"))),r=Total("combat","recus"),c=Total("combat","comptes");
            if(regle!=null&&regle.Max<=0)return "non. "+dit+(d>0?". "+d.ToString("0",Inv)+" coup(s) donné(s) pour rien":"");
            if(d<=0&&r<=0)return "aucun coup entre joueurs"+(dit.Length>0?". "+dit:"");
            double part=Math.Min(d>0?partis/d:1,r>0?c/r:1);
            string phrase=(part<.5?"non":part<.9?"en partie":r>0?"oui":"les tiens sont partis")
                +(d>0?". Les tiens : "+d.ToString("0",Inv)+" donné(s), "+partis.ToString("0",Inv)+" envoyé(s)"+(r>0?"":" ; le bilan de ton ami dit s’ils ont compté"):"")
                +(r>0?". Ceux des amis : "+r.ToString("0",Inv)+" reçu(s), "+c.ToString("0",Inv)+" compté(s)":"");
            SortedDictionary<string,Serie> mesures;
            if(tout.TryGetValue("combat",out mesures)){
                var refus=mesures.Where(x=>x.Key.StartsWith("refus_",StringComparison.Ordinal)&&x.Value.Somme>0).OrderByDescending(x=>x.Value.Somme).Take(3)
                    .Select(x=>Raison(x.Key.Substring(6))+" "+x.Value.Somme.ToString("0",Inv)).ToList();
                if(refus.Count>0)phrase+=". Pourquoi refusés : "+String.Join(", ",refus);
            }
            return phrase+(dit.Length>0?". "+dit:"");
        }
        static string Raison(string cle){
            int i=Array.IndexOf(Raisons,cle);
            return i>=0&&i%2==0?Raisons[i+1]:cle.Replace('_',' ');
        }
        string Tenues(){
            Serie amis=S("apparence","amis"),completes=S("apparence","completes"),morceaux=S("apparence","morceaux"),attente=S("apparence","attente_ms"),partielles=S("apparence","partielles");
            if(amis==null||completes==null)return null;
            if(amis.Somme<=0)return "aucun ami à habiller";
            double part=completes.Somme/amis.Somme;
            return (part>=.9?"oui":part>=.6?"presque":"non")+". Les amis avaient leur tenue entière "+Part(completes.Somme,amis.Somme)+" du temps"
                +(morceaux!=null&&morceaux.Max>0?", jusqu’à "+morceaux.Max.ToString("0",Inv)+" morceau(x) manquant(s)":"")+(attente!=null&&attente.Max>=1000?", attente la plus longue "+Temps(attente.Max):"")
                +(partielles!=null&&partielles.Max>0?". Ce jeu n’avait pas toutes les pièces d’un ami : il portait la plus proche":"");
        }
        static readonly Dictionary<int,string> RaisonsSiege=new Dictionary<int,string>{{1,"l’hôte ne connaissait pas encore la voiture"},{2,"pas de siège à cet endroit"},{3,"place prise"},
            {4,"place prise par un personnage du jeu"},{5,"voiture détruite"},{6,"pas la même voiture chez l’hôte"},{10,"pas de réponse"},{11,"refus de l’hôte"},{12,"trop loin de la voiture"},
            {13,"le jeu n’a pas laissé monter"},{14,"plus de place"},{15,"demande pas partie"}};
        void Sieges(StringBuilder b){
            string d=S("siege","attente_ms")!=null?"siege":"sieges";
            var attente=S(d,"attente_ms");
            double voiture=Total(d,"sans_voiture_ms"),personnage=Total(d,"sans_corps_ms"),faux=Total(d,"faux_ms"),refus=Total(d,"refus");
            if(attente!=null&&attente.Max>=1000)b.AppendLine("- Sièges · un ami a mis jusqu’à "+Temps(attente.Max)+" à s’asseoir, vu de ce PC."
                +(voiture>Math.Max(personnage,faux)?" La voiture tardait à apparaître, pas le siège.":personnage>Math.Max(voiture,faux)?" Le personnage tardait à apparaître, pas le siège.":""));
            var mots=refusSiege.Where(RaisonsSiege.ContainsKey).Select(r=>RaisonsSiege[r]).ToList();
            if(refus>0)b.AppendLine("- Sièges · "+refus.ToString("0",Inv)+" demande(s) refusée(s)"+(mots.Count>0?" : "+String.Join(", ",mots):"")+".");
        }
        // Cinq phrases, toujours les mêmes et dans le même ordre. « joueurs » : le plus grand nombre vu dans la partie ; 0 : inconnu.
        internal void Phrases(StringBuilder b,int joueurs,double fps,double bas){
            string vide=joueurs==1?"personne d’autre dans la partie":"pas mesuré pendant cette partie";
            b.AppendLine("- Même monde pour tous · "+(Monde()??vide)+".");
            b.AppendLine("- Voitures à leur place · "+(Voitures()??vide)+".");
            b.AppendLine("- Coups comptés · "+(Coups()??vide)+".");
            b.AppendLine("- Tenues complètes · "+(Tenues()??vide)+".");
            b.AppendLine("- Images par seconde · "+(fps<=0?"pas mesuré pendant cette partie":fps.ToString("0",Inv)+" en moyenne"
                +(bas>0?", "+bas.ToString("0",Inv)+" dans les moments les plus lourds":"")+", sans les images ajoutées par la carte graphique")+".");
            // Ce qui suit ne se dit que si cela s'est vu.
            Sieges(b);
            double mains=Total("releve","releves");
            if(mains>0)b.AppendLine("- Changement d’hôte · "+mains.ToString("0",Inv)+" pendant la partie. Elle a continué, après "+Temps(S("releve","duree_ms")==null?0:S("releve","duree_ms").Max)+" au plus.");
            string pied=S("ami","ecart_cm")!=null?"ami":"corps";
            Serie corps=S(pied,"ecart_cm"),haut=S(pied,"hauteur_cm");
            if(corps!=null&&corps.Moyenne>100||haut!=null&&Hauteur(pied).Moyenne>50)
                b.AppendLine("- Amis à pied · pas toujours à leur place"+(corps==null?"":", écart moyen "+Loin(corps.Moyenne))+(haut==null?"":", hauteur "+Loin(haut.Max)+" au pire")+".");
            double silence=0,rythme=double.MaxValue;
            SortedDictionary<string,Serie> liaison;
            if(tout.TryGetValue("serveur",out liaison))foreach(var x in liaison){
                if(x.Key.Contains("auto"))continue;
                if(x.Key.StartsWith("pire_silence_",StringComparison.Ordinal))silence=Math.Max(silence,x.Value.Max);
                else if(x.Key.StartsWith("cadence_",StringComparison.Ordinal)&&x.Value.Moyenne>=1)rythme=Math.Min(rythme,x.Value.Moyenne);
            }
            if(silence>=2000)b.AppendLine("- Connexion · un ami est resté jusqu’à "+Temps(silence)+" sans donner de nouvelles.");
            if(rythme<18)b.AppendLine("- Connexion · un ami n’envoyait que "+rythme.ToString("0",Inv)+" positions par seconde en moyenne : ses gestes se voient moins bien.");
            var frein=S("serveur","frein");
            if(frein!=null&&frein.Moyenne>=.25)b.AppendLine("- Connexion · la ligne ne suivait pas toujours : les envois de ce PC ont été ralentis.");
            // Compté par le moteur. Quelques-uns par partie sont normaux : une pause, un chargement.
            double grain=Total("image","sans_debruiteur"),sautes=Total("image","sautes");
            if(grain>=20||sautes>=10)b.AppendLine("- Image · "+(grain>=20?grain.ToString("0",Inv)+" images avec du grain un instant, sans débruiteur":"")+(grain>=20&&sautes>=10?" ; ":"")
                +(sautes>=10?"un objet a manqué un instant "+sautes.ToString("0",Inv)+" fois":"")+".");
            var budget=S("serveur","budget");
            if(budget!=null&&budget.Min<2)b.AppendLine("- Foule commune · réduite pendant cette partie, pour que chacun voie la même : elle suit le PC le plus modeste.");
        }

        // ---------- Toutes les mesures ----------

        static string N(double n){return n.ToString("0.##",Inv);}
        internal void Ecrire(StringBuilder b){
            if(nombre+ecartes==0)return;
            b.AppendLine("\n## Mesures 1.17\n");
            if(nombre>0){
                b.AppendLine("| Sujet | Mesure | Plus petit | Moyenne | Plus grand | Relevés |\n|---|---|---:|---:|---:|---:|");
                foreach(var s in tout)foreach(var v in s.Value)
                    b.AppendLine("| "+s.Key+" | "+v.Key+" | "+N(v.Value.Min)+" | "+N(v.Value.Moyenne)+" | "+N(v.Value.Max)+" | "+v.Value.N+" |");
                b.AppendLine("\nUn relevé toutes les dix secondes au plus, vu de ce PC. Chaque nombre vaut pour les dix secondes d’avant.");
            }
            if(ecartes>0)b.AppendLine("- Mots écartés parce qu’ils ne sont pas de simples nombres · "+ecartes+".");
        }
    }
}
