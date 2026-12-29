using System;
using System.IO;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;

namespace Hnh {
    sealed partial class VuePrincipale {
        bool retourConsoleX;
        MoteurTest versionConsoleX;
        int modeConsoleX;
        string LibellePartie(){
            return "JOUER  •  "+(selection.Dual?Gpt.ProfileName.ToUpperInvariant()+"  •  ":"")+selection.Build+(selection==MoteurTest.V1927?" B3":selection==MoteurTest.V1929?" RC3":selection==MoteurTest.V1930?" RC2":selection==MoteurTest.V1931?" RC1":"");
        }
        // Un profil sans aucun fichier de partie est neuf. Une erreur de lecture
        // ne permet pas de déduire que la progression est absente.
        internal static bool ProfilSansPartie(string version){
            try{
                var root=Path.Combine(version,"data",Vodka.Titre);
                if(!Directory.Exists(root))return false;
                string path=Path.Combine(root,"saves");
                if(!Directory.EnumerateDirectories(root,"saves").Any())return true;
                return DossierSansPartie(path,0);
            }catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }
        static bool DossierSansPartie(string path,int level){
            if(level>12 || (File.GetAttributes(path)&FileAttributes.ReparsePoint)!=0)return false;
            if(Directory.EnumerateFiles(path).Any())return false;
            return Directory.EnumerateDirectories(path).All(sub=>DossierSansPartie(sub,level+1));
        }
        Button ChoixConsole(bool small,bool libre){
            string root=small?Gpt.ProfileS:Gpt.Root;
            bool exists=Gpt.Exists(root), selected=exists && Gpt.ProfileRoot==root;
            string name=small?"Series S":"Series X";
            string caption=selected?name+"  ✓":exists?name:L("Associer ","Link ")+name;
            string help=selected?"Profil actif. Utilise le bouton Jouer.":
                (exists?"Choisir "+name+". ":"Sélectionne ta copie locale "+name+". ")+
                (small?"Profil indépendant, 1080p adaptatif par défaut, textures allégées.":"Retrouve tes versions et tes sauvegardes Series X.");
            var button=Button24(small?"console-s":"console-x",caption,selected,libre && !selected,
                ()=>Agir(()=>OuvrirConsole(root)),help);
            button.Margin=new Thickness(0,0,8,2);
            return button;
        }
        async Task OuvrirConsole(string root){
            if(VerrouVersion || (root!=Gpt.Root && root!=Gpt.ProfileS))return;
            if(Gpt.ProfileRoot==root && Gpt.Exists(root))return;
            Mutex active;
            if(Mutex.TryOpenExisting("HNH-GPT-session",out active)){
                active.Dispose(); Dire("Attends la fin de la partie pour changer de console.","Alerte");return;
            }
            if(Gpt.Exists(root))Basculer(root);
            else await AssocierLocalement(root,true);
            if(Gpt.ProfileRoot!=root || !Gpt.Exists(root) || VerrouVersion)return;

        }
    }
}
