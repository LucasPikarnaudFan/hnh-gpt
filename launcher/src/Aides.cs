// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Windows;
using System.Windows.Automation;

namespace Hnh {
    // Avant de jouer : la mémoire et la place qui restent. Rien n’est fermé, rien n’est effacé : le launcher le dit, le joueur choisit.
    sealed class Place {
        internal double Libre,Total;            // mémoire, en Go
        internal string Gourmand=""; internal double Prend;
        internal double Disque=-1; internal string Lecteur="";
        internal static Func<Place> Essai;      // les essais donnent leurs propres nombres
        const double Go=1024d*1024*1024;
        // Moins d’un quart de la mémoire, ou moins de 15 Go sur le disque du jeu.
        internal bool MemoireJuste {get{return Total>0&&Libre<Total/4;}}
        internal bool DisqueJuste {get{return Disque>=0&&Disque<15;}}
        // Windows et le launcher lui-même : les nommer n’aiderait pas.
        static readonly HashSet<string> Systeme=new HashSet<string>(StringComparer.OrdinalIgnoreCase){"Idle","System","Registry","Memory Compression","svchost","explorer","dwm","csrss","lsass","services",
            "MsMpEng","SearchIndexer","SearchHost","vmmem","vmmemWSL","Secure System","HNH GPT Launcher"};
        static readonly Dictionary<string,string> Noms=new Dictionary<string,string>(StringComparer.OrdinalIgnoreCase){{"msedge","Edge"},{"msedgewebview2","Edge"},{"firefox","Firefox"},{"opera","Opera"},{"brave","Brave"},{"chrome","Chrome"},{"steamwebhelper","Steam"}};
        internal static Place Lire(string dossier){
            if(Essai!=null)return Essai();
            var p=new Place();
            var m=new Natif.MEMORYSTATUSEX();
            if(Natif.GlobalMemoryStatusEx(m)){p.Libre=m.ullAvailPhys/Go;p.Total=m.ullTotalPhys/Go;}
            try{
                var d=new DriveInfo(Path.GetPathRoot(dossier));
                p.Disque=d.AvailableFreeSpace/Go;p.Lecteur=d.Name.TrimEnd('\\');
            }catch(IOException){}catch(UnauthorizedAccessException){}catch(ArgumentException){}
            if(p.MemoireJuste)p.Chercher();
            return p;
        }
        // Le programme qui prend le plus de mémoire, toutes ses fenêtres ensemble.
        void Chercher(){
            var somme=new Dictionary<string,double>(StringComparer.OrdinalIgnoreCase);
            foreach(var p in Process.GetProcesses())using(p)try{
                string nom=p.ProcessName;
                if(Systeme.Contains(nom))continue;
                string vu;if(!Noms.TryGetValue(nom,out vu))vu=nom;
                double deja;somme.TryGetValue(vu,out deja);
                somme[vu]=deja+p.WorkingSet64/Go;
            }catch(InvalidOperationException){}catch(System.ComponentModel.Win32Exception){}
            var g=somme.OrderByDescending(x=>x.Value).FirstOrDefault();
            if(g.Key!=null&&g.Value>=1){Gourmand=g.Key;Prend=g.Value;}
        }
    }
    // Là où Windows, la barre de jeu Xbox et l’application NVIDIA rangent les captures. Le dossier qui a servi en dernier.
    static class Captures {
        internal static string Dossier {get{
            string images=Environment.GetFolderPath(Environment.SpecialFolder.MyPictures), videos=Environment.GetFolderPath(Environment.SpecialFolder.MyVideos);
            return Dernier(new[]{Path.Combine(images,"Screenshots"),Path.Combine(videos,"Captures"),Path.Combine(videos,"NVIDIA")});
        }}
        internal static string Dernier(IEnumerable<string> dossiers){
            try{return dossiers.Where(Directory.Exists).OrderByDescending(d=>Directory.GetLastWriteTimeUtc(d)).FirstOrDefault();}
            catch(IOException){return null;}catch(UnauthorizedAccessException){return null;}
        }
    }
    sealed partial class VuePrincipale {
        // Seulement quand il manque quelque chose : sinon, la page ne dit rien.
        // (Le disque plein se dit déjà plus haut : il ne reste alors que la mémoire à dire.)
        Avis AvisPlace(bool libre,bool disqueDit=false){
            if(!libre)return null;
            var p=Place.Lire(PaquetChoisi.Dossier);
            if(!p.MemoireJuste&&(!p.DisqueJuste||disqueDit))return null;
            Func<double,string> go=x=>x.ToString(x<10?"0.0":"0",Langue.Culture)+L("\u00a0Go","\u00a0GB");
            return new Avis{Id="place",Boutons=()=>new[]{BoutonFin("place-encore",L("Vérifier encore","Check again"),()=>Rafraichir(),true,null)},Entier=()=>CartePlace(p),Texte=p.MemoireJuste?
                L("Mémoire juste : ","Low memory: ")+go(p.Libre)+L(" libres sur "," free out of ")+go(p.Total)+"."+(p.Gourmand.Length>0?" "+p.Gourmand+L(" en prend "," uses ")+go(p.Prend)+".":L(" Le jeu risque de saccader."," The game may stutter.")):
                L("Il reste ","Only ")+go(p.Disque)+L(" sur le disque "," left on drive ")+p.Lecteur.TrimEnd(':')+L(" : fais un peu de place.",": make some room.")};
        }
        FrameworkElement CartePlace(Place p){
            Func<double,string> go=x=>x.ToString(x<10?"0.0":"0",Langue.Culture)+L("\u00a0Go","\u00a0GB");
            var pile=Ui.Pile();
            if(p.MemoireJuste)pile.Children.Add(Ui.Puce("Alerte",L("Il reste ","Only ")+go(p.Libre)+L(" de mémoire libre sur "," of memory free out of ")+go(p.Total)+L(" : le jeu risque de saccader.",": the game may stutter.")+
                (p.Gourmand.Length>0?L(" Ferme ce qui ne te sert pas avant de jouer : "," Close what you do not need before playing: ")+p.Gourmand+L(" en prend "," uses ")+go(p.Prend)+".":L(" Ferme ce qui ne te sert pas avant de jouer."," Close what you do not need before playing."))));
            if(p.DisqueJuste)pile.Children.Add(Ui.Puce("Alerte",L("Il reste ","Only ")+go(p.Disque)+L(" sur le disque "," left on drive ")+p.Lecteur.TrimEnd(':')+L(". Fais un peu de place : le jeu y garde ses copies de sécurité et ses journaux.",". Make some room: the game keeps its safety copies and logs there.")));
            var encore=Ui.Bouton(L("Vérifier encore","Check again"),()=>Rafraichir());
            AutomationProperties.SetAutomationId(encore,"place-encore");
            pile.Children.Add(Ui.Rangee(encore).Marge(0,6,0,0));
            var c=Ui.Carte(Ui.Section(L("Avant de jouer","Before you play")),pile);
            AutomationProperties.SetAutomationId(c,"place");
            return c;
        }
        // Rien si aucun de ces dossiers n’existe.
        FrameworkElement LigneCaptures(){
            string d=Captures.Dossier;
            if(d==null)return null;
            var b=Ui.Bouton(L("Ouvrir mes captures","Open my screenshots"),()=>Ouvrir(d));
            AutomationProperties.SetAutomationId(b,"captures");
            return Ui.Carte(Ui.Section(L("Tes captures","Your screenshots")),
                Ui.Note(L("Windows + Impr écran prend une image du jeu. Le bouton ouvre le dossier où elles se rangent.","Windows + Print Screen takes a picture of the game. The button opens the folder they go to.")),Ui.Rangee(b));
        }
    }
}
