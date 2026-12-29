// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.Security;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;

namespace Hnh {
    // Lecture locale seulement. Ne parcourt ni les autres jeux ni le contenu des sauvegardes.
    internal static class DetectionLocale {
        static readonly StringComparer Egal=StringComparer.OrdinalIgnoreCase;
        static readonly Regex Lecteur=new Regex(@"\A[a-zA-Z]:[\\/]");
        static readonly Regex DossierConnu=new Regex(
            @"\A(?:GTA[ ._-]*(?:6|VI)|Grand[ ._-]*Theft[ ._-]*Auto[ ._-]*(?:6|VI)|RockstarGamesInc\.28872443D20A7|(?:Xbox[ ._-]*)?Series[ ._-]*[SX]|HNH(?:[ ._-]+(?:Vodka|Launcher|GPT|Build|PC))?|XboxGames|Games|Jeux|Jeu|Game|Content|Installation|Copie|SteamLibrary|steamapps|common|outil|VODKA|references-copie|vodka-0\.6\.3)(?:\z|[ ._(-])",
            RegexOptions.IgnoreCase|RegexOptions.CultureInvariant);
        static readonly Regex Archive=new Regex(
            @"(?:\A|[ ._(-])(?:avant|backup|old|ancien|sauvegarde|test|essai|secours|retour|temp|tmp|journal)(?:\z|[ ._)0-9-])",
            RegexOptions.IgnoreCase|RegexOptions.CultureInvariant);

        static bool Inaccessible(Exception e){
            return e is IOException || e is UnauthorizedAccessException || e is SecurityException ||
                   e is ArgumentException || e is NotSupportedException;
        }

        // Contrôler chaque parent AVANT son enfant pour ne pas suivre une jonction,
        // y compris si un ancien game-dir.txt pointe vers un lecteur réseau mappé.
        internal static bool Local(string path){
            if(String.IsNullOrWhiteSpace(path) || !Lecteur.IsMatch(path) || path.IndexOf(':',2)>=0)return false;
            try{
                string prefix=path.Substring(0,3).Replace('/','\\');
                var lecteur=new DriveInfo(prefix);
                if(lecteur.DriveType!=DriveType.Fixed && lecteur.DriveType!=DriveType.Removable)return false;
                if(!lecteur.IsReady || (File.GetAttributes(prefix)&FileAttributes.ReparsePoint)!=0)return false;
                foreach(string part in path.Substring(3).Split(new[]{'\\','/'},StringSplitOptions.RemoveEmptyEntries)){
                    if(part.EndsWith(".",StringComparison.Ordinal) || part.EndsWith(" ",StringComparison.Ordinal))return false;
                    prefix=Path.Combine(prefix,part);
                    if(!Directory.Exists(prefix) && !File.Exists(prefix))return false;
                    if((File.GetAttributes(prefix)&FileAttributes.ReparsePoint)!=0)return false;
                }
                return true;
            }catch(Exception e) when(Inaccessible(e)){return false;}
        }

        internal static List<string> Racines(){
            var result=new List<string>();
            Action<string> ajouter=path=>{
                if(!Local(path) || !Directory.Exists(path))return;
                string dir=Chemins.Propre(path);
                if(!result.Exists(d=>Egal.Equals(d,dir)))result.Add(dir);
            };
            foreach(var disque in DriveInfo.GetDrives()){
                try{
                    if(disque.DriveType!=DriveType.Fixed || !disque.IsReady)continue;
                    var root=disque.RootDirectory.FullName;
                    foreach(string part in new[]{@"GTA6-PC",@"XboxGames",@"Jeux",@"Games",@"SteamLibrary\steamapps\common",@"Steam\steamapps\common"})
                        ajouter(Path.Combine(root,part));
                    ajouter(root);
                }catch(Exception e) when(Inaccessible(e)){}
            }
            foreach(var key in new[]{Environment.SpecialFolder.ProgramFiles,Environment.SpecialFolder.ProgramFilesX86}){
                string pf=Environment.GetFolderPath(key);
                if(String.IsNullOrEmpty(pf))continue;
                foreach(string part in new[]{@"Steam\steamapps\common","Rockstar Games","Epic Games","Xbox Games","HNH"})
                    ajouter(Path.Combine(pf,part));
            }
            string home=Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
            if(!String.IsNullOrEmpty(home)){
                foreach(string part in new[]{"Games","Jeux","Downloads","Documents","Desktop"})
                    ajouter(Path.Combine(home,part));
            }
            ajouter(AppDomain.CurrentDomain.BaseDirectory);
            return result;
        }

        static string Jeu(string dossier){
            if(!Local(dossier))return null;
            dossier=Chemins.Propre(dossier);
            if(File.Exists(dossier)){
                if(!Egal.Equals(Path.GetFileName(dossier),DuoSetup.Bin))return null;
                dossier=Path.GetDirectoryName(dossier);
            }
            string exe=Path.Combine(dossier,DuoSetup.Bin);
            return File.Exists(exe) && DuoSetup.Compatible(exe)?dossier:null;
        }

        internal static string JeuLie(string pack){
            if(!Local(pack))return null;
            try{
                string marque=Path.Combine(pack,"game-dir.txt");
                if(!File.Exists(marque) || !Local(marque))return null;
                using(var f=new FileStream(marque,FileMode.Open,FileAccess.Read,FileShare.Read)){
                    if(f.Length<3 || f.Length>4096)return null;
                    using(var r=new StreamReader(f,new UTF8Encoding(false,true),true)){
                        string chemin=r.ReadToEnd().Trim().Trim('"');
                        if(chemin.IndexOfAny(new[]{'\0','\r','\n','"'})>=0)return null;
                        return Jeu(chemin);
                    }
                }
            }catch(Exception e) when(Inaccessible(e)){return null;}
        }

        // Recherche bornée en largeur puis en profondeur, uniquement dans les noms
        // d'installation connus. Une racine renseignée directement reste prioritaire.
        static List<string> Dossiers(IEnumerable<string> racines,CancellationToken token){
            token.ThrowIfCancellationRequested();
            var connus=new HashSet<string>(Egal);
            var liste=new List<string>();
            Action<string> ajouter=path=>{
                if(!Local(path))return;
                if(File.Exists(path))path=Path.GetDirectoryName(path);
                if(!Directory.Exists(path))return;
                string dir=Chemins.Propre(path);
                if(connus.Add(dir))liste.Add(dir);
            };
            foreach(string root in racines){
                token.ThrowIfCancellationRequested();
                ajouter(root);
            }
            int debut=0;
            for(int niveau=0;niveau<5 && debut<liste.Count;niveau++){
                int fin=liste.Count;
                for(int i=debut;i<fin;i++){
                    token.ThrowIfCancellationRequested();
                    try{
                        int lus=0;
                        foreach(var chemin in Directory.EnumerateDirectories(liste[i])){
                            token.ThrowIfCancellationRequested();
                            if(++lus>512 || liste.Count>=512)break;
                            string nom=Path.GetFileName(chemin);
                            if(DossierConnu.IsMatch(nom) && !Archive.IsMatch(nom))ajouter(chemin);
                        }
                    }catch(Exception e) when(Inaccessible(e)){}
                }
                debut=fin;
            }
            return liste;
        }

        internal static List<string> Jeux(IEnumerable<string> racines,CancellationToken token){
            var jeux=new List<string>();
            var vus=new HashSet<string>(Egal);
            foreach(string dir in Dossiers(racines,token)){
                token.ThrowIfCancellationRequested();
                try{
                    string lien=JeuLie(dir);
                    if(lien!=null && vus.Add(lien))jeux.Add(lien);
                    string direct=Jeu(dir);
                    if(direct!=null && vus.Add(direct))jeux.Add(direct);
                }catch(Exception e) when(Inaccessible(e)){}
            }
            return jeux;
        }

        internal static List<string> Bases(IEnumerable<string> racines,CancellationToken token){
            var bases=new List<string>();
            foreach(string dir in Dossiers(racines,token)){
                token.ThrowIfCancellationRequested();
                try{
                    string build=Path.Combine(dir,"BUILD.txt"), exe=Path.Combine(dir,"VODKA","vodka.exe");
                    if(File.Exists(build) && Local(build) && Local(exe) && File.Exists(exe))bases.Add(dir);
                }catch(Exception e) when(Inaccessible(e)){}
            }
            return bases;
        }
    }
}

