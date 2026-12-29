// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Security;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;

namespace Hnh {
    // Lecture locale seulement. Les chemins découverts sont des candidats :
    // AssociationLocale contrôle encore les empreintes avant toute utilisation.
    internal static class DetectionLocale {
        static readonly StringComparer Egal=StringComparer.OrdinalIgnoreCase;
        static readonly Regex Lecteur=new Regex(@"\A[a-zA-Z]:[\\/]");
        const RegexOptions Options=RegexOptions.IgnoreCase|RegexOptions.CultureInvariant;
        static readonly Regex Installation=new Regex(
            @"(?:\A|[ ._()\[\]-])(?:GTA[ ._-]*(?:6|VI)|Grand[ ._-]*Theft[ ._-]*Auto[ ._-]*(?:6|VI)|RockstarGamesInc\.28872443D20A7|Xbox(?:[ ._-]*Games)?|(?:Xbox[ ._-]*)?Series[ ._-]*[SX]|HNH(?:Build|Launcher|GPT)?|VODKA|VIctory|LarpCity|Scarlett)(?:\z|[ ._()\[\]-])",Options);
        static readonly Regex Bibliotheque=new Regex(
            @"\A(?:[a-z]+[ ._-]+)?(?:Games?|Jeux?|SteamLibrary|steamapps|common|Rockstar Games|Epic Games|Steam|GOG Galaxy|Installations?|Installed|Content|Copie|outil|outils|references-copie|profils|Duo|Launcher)(?:\z|[ ._(-])",Options);
        static readonly Regex Archive=new Regex(
            @"(?:\A|[ ._(-])(?:avant|archives?|code|sources?|cible|backups?|old|anciens?|sauvegardes?|saves?|tests?|essais?|secours|retour|temp|tmp|journal|logs?|caches?|audit|banc|publier)(?:\z|[ ._)0-9-])",Options);
        static readonly HashSet<string> Exclure=new HashSet<string>(new[]{
            "Windows","Users","ProgramData","Program Files","Program Files (x86)","Program Files (Arm)",
            "Documents and Settings","AppData","Recovery","System Volume Information","System32","WindowsApps",
            "WpSystem","MSIXVC","OneDrive","node_modules","target","data","userdata","storage","assets",
            "textures","shader-replace","shaders","sessions","screenshots","captures","saves","preferences",
            "journal","cache","packages","resources","ressources","moteurs-gpt","D3D12"
        },Egal);

        static bool Inaccessible(Exception e){
            return e is IOException || e is UnauthorizedAccessException || e is SecurityException ||
                   e is ArgumentException || e is NotSupportedException || e is COMException;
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

        // Le Shell fournit uniquement le chemin brut. Ne jamais résoudre le lien,
        // ouvrir le programme, lire ses arguments ou exécuter un script.
        static void Raccourcis(string bureau,Action<string> ajouter){
            if(!Local(bureau))return;
            try{
                int vus=0,lus=0;
                foreach(var lien in new DirectoryInfo(bureau).EnumerateFiles("*.lnk")){
                    if(++vus>256 || lus>=16)break;
                    if(!Installation.IsMatch(lien.Name) || Archive.IsMatch(lien.Name))continue;
                    try{
                        if(!Local(lien.FullName) || lien.Length>65536)continue;
                        lus++;
                        string cible=Raccourci.Cible(lien.FullName);
                        if(!Local(cible))continue;
                        string nom=Path.GetFileName(cible);
                        if(Directory.Exists(cible)){ajouter(cible);continue;}
                        if(Egal.Equals(nom,"vodka.exe")){
                            var bin=Directory.GetParent(cible);
                            if(bin!=null)ajouter(Egal.Equals(bin.Name,"VODKA") && bin.Parent!=null?bin.Parent.FullName:bin.FullName);
                        }else if(Egal.Equals(nom,DuoSetup.Bin) || Installation.IsMatch(nom)){
                            ajouter(Path.GetDirectoryName(cible));
                        }
                    }catch(Exception e) when(Inaccessible(e)){}
                }
            }catch(Exception e) when(Inaccessible(e)){}
        }

        internal static List<string> Racines(){
            var result=new List<string>();
            Action<string> ajouter=path=>{
                if(!Local(path) || !Directory.Exists(path))return;
                string dir=Chemins.Propre(path);
                if(!result.Exists(d=>Egal.Equals(d,dir)))result.Add(dir);
            };
            Action<string> installation=dir=>{
                if(!Local(dir) || !Directory.Exists(dir))return;
                ajouter(Path.Combine(dir,"jeu"));
                ajouter(Path.Combine(dir,"outil","hnh-vodka"));
                ajouter(Path.Combine(dir,"outil","vodka"));
                ajouter(dir);
            };
            installation(AppDomain.CurrentDomain.BaseDirectory);
            try{
                var local=Environment.GetEnvironmentVariable("LOCALAPPDATA");
                if(!String.IsNullOrEmpty(local)){
                    string file=Path.Combine(local,"HNH-Launcher","reglages.json");
                    object contenu;
                    if(Local(file) && new FileInfo(file).Length<=65536 &&
                       Json.Essayer(File.ReadAllText(file,Encoding.UTF8),out contenu))
                        installation(Json.Txt(contenu,"installation",""));
                }
            }catch(Exception e) when(Inaccessible(e)){}
            foreach(var key in new[]{Environment.SpecialFolder.DesktopDirectory,Environment.SpecialFolder.CommonDesktopDirectory,
                    Environment.SpecialFolder.MyDocuments}){
                string dossier=Environment.GetFolderPath(key,Environment.SpecialFolderOption.DoNotVerify);
                if(String.IsNullOrEmpty(dossier))continue;
                ajouter(dossier);
                if(key==Environment.SpecialFolder.MyDocuments)ajouter(Path.Combine(dossier,@"Codex\HNH-GPT-local"));
                else Raccourcis(dossier,installation);
            }
            foreach(var disque in DriveInfo.GetDrives()){
                try{
                    if((disque.DriveType!=DriveType.Fixed && disque.DriveType!=DriveType.Removable) || !disque.IsReady)continue;
                    var root=disque.RootDirectory.FullName;
                    installation(Path.Combine(root,"GTA6-PC"));
                    foreach(string part in new[]{@"XboxGames",@"Jeux",@"Games",@"SteamLibrary\steamapps\common",@"Steam\steamapps\common"})
                        ajouter(Path.Combine(root,part));
                    ajouter(root);
                }catch(Exception e) when(Inaccessible(e)){}
            }
            foreach(var key in new[]{Environment.SpecialFolder.ProgramFiles,Environment.SpecialFolder.ProgramFilesX86}){
                string pf=Environment.GetFolderPath(key,Environment.SpecialFolderOption.DoNotVerify);
                if(String.IsNullOrEmpty(pf))continue;
                foreach(string part in new[]{@"Steam\steamapps\common","Rockstar Games","Epic Games","Xbox Games","HNH"})
                    ajouter(Path.Combine(pf,part));
            }
            string home=Environment.GetFolderPath(Environment.SpecialFolder.UserProfile,Environment.SpecialFolderOption.DoNotVerify);
            if(!String.IsNullOrEmpty(home)){
                foreach(string part in new[]{"Games","Jeux","Downloads","Documents","Desktop",@"Documents\My Games"})
                    ajouter(Path.Combine(home,part));
            }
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

        internal static bool JeuValide(string dossier){
            return Local(dossier) && Directory.Exists(dossier) && DuoSetup.Compatible(Path.Combine(dossier,DuoSetup.Bin));
        }

        internal static bool Ensemble(string dossier){
            if(String.IsNullOrEmpty(dossier))return false;
            foreach(string part in new[]{"data","pack"}){
                string chemin=Path.Combine(dossier,part);
                if(!Local(chemin) || !Directory.Exists(chemin))return false;
            }
            return true;
        }

        internal static bool Chevauche(string jeu,string dossier){
            string a=Chemins.Propre(jeu).TrimEnd('\\')+"\\";
            string b=Chemins.Propre(dossier).TrimEnd('\\')+"\\";
            return a.StartsWith(b,StringComparison.OrdinalIgnoreCase) || b.StartsWith(a,StringComparison.OrdinalIgnoreCase);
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

        // Dans un dossier de nom arbitraire, vérifier seulement les indices du jeu.
        // On ne descend dans les répertoires sans nom connu que dans une bibliothèque.
        static bool Indice(string dir){
            return File.Exists(Path.Combine(dir,DuoSetup.Bin)) || File.Exists(Path.Combine(dir,"game-dir.txt"))
                || File.Exists(Path.Combine(dir,"vodka.exe")) || Directory.Exists(Path.Combine(dir,"VODKA"))
                || File.Exists(Path.Combine(dir,"BUILD.txt")) || Directory.Exists(Path.Combine(dir,"Content"))
                || Directory.Exists(Path.Combine(dir,"jeu")) || Directory.Exists(Path.Combine(dir,"outil"))
                || Directory.Exists(Path.Combine(dir,"GTA6-PC")) || Directory.Exists(Path.Combine(dir,"XboxGames"))
                || Directory.Exists(Path.Combine(dir,"GTA6")) || Directory.Exists(Path.Combine(dir,"GTA 6"))
                || Directory.Exists(Path.Combine(dir,"Jeux")) || Directory.Exists(Path.Combine(dir,"Games"))
                || Directory.Exists(Path.Combine(dir,"Moteur-HNH")) || Directory.Exists(Path.Combine(dir,"hnh-vodka"));
        }

        sealed class Dossier {
            internal string Chemin;
            internal int Niveau,Libres;
        }

        internal static void Chercher(IEnumerable<string> racines,CancellationToken token,out List<string> jeux,out List<string> bases){
            token.ThrowIfCancellationRequested();
            jeux=new List<string>();
            bases=new List<string>();
            var vus=new HashSet<string>(Egal);
            var connus=new HashSet<string>(Egal);
            var priorite=new Queue<Dossier>();
            var autres=new Queue<Dossier>();
            var temps=Stopwatch.StartNew();
            Action<string,int,int> ajouter=(path,niveau,libre)=>{
                if(String.IsNullOrEmpty(path) || connus.Contains(path))return;
                // Les sous-dossiers proviennent uniquement d'un parent local vérifié
                // et leurs attributs sont contrôlés avant la mise en file.
                if(niveau==0){
                    if(!Local(path))return;
                    if(File.Exists(path))path=Path.GetDirectoryName(path);
                    if(!Directory.Exists(path))return;
                    path=Chemins.Propre(path);
                }
                string dir=path;
                if(!connus.Add(dir))return;
                var nom=Path.GetFileName(dir);
                bool cible=Installation.IsMatch(nom)||Bibliotheque.IsMatch(nom);
                // Deux niveaux personnalisés entre noms de jeu. Une bibliothèque
                // Steam ou Epic ne justifie pas de visiter chacun des autres jeux.
                bool ouvrir=(Installation.IsMatch(nom) && !nom.StartsWith("HNHBuild",StringComparison.OrdinalIgnoreCase)) || Egal.Equals(nom,"Games") || Egal.Equals(nom,"Jeux")
                    || Egal.Equals(nom,"Game") || Egal.Equals(nom,"Jeu") || Egal.Equals(nom,"outil");
                var item=new Dossier{Chemin=dir,Niveau=niveau,Libres=ouvrir?2:libre};
                (cible||niveau==0?priorite:autres).Enqueue(item);
            };
            foreach(string root in racines){
                token.ThrowIfCancellationRequested();
                if(connus.Count>=256 || temps.ElapsedMilliseconds>=2500)break;
                ajouter(root,0,0);
            }
            int inspections=0;
            while(priorite.Count+autres.Count>0){
                token.ThrowIfCancellationRequested();
                if(temps.ElapsedMilliseconds>=2500)break;
                var item=(priorite.Count>0?priorite:autres).Dequeue();
                string dir=item.Chemin;
                try{
                    if(File.Exists(Path.Combine(dir,"game-dir.txt"))){
                        string lien=JeuLie(dir);
                        if(lien!=null && vus.Add(lien))jeux.Add(lien);
                    }
                    if(File.Exists(Path.Combine(dir,DuoSetup.Bin))){
                        string direct=Jeu(dir);
                        if(direct!=null && vus.Add(direct))jeux.Add(direct);
                    }
                    string bin=Path.Combine(dir,"VODKA","vodka.exe"),exe=Path.Combine(dir,"vodka.exe");
                    bool moteur=(Directory.Exists(Path.Combine(dir,"VODKA")) && Local(bin) && File.Exists(bin))
                        || (File.Exists(exe) && Local(exe) && Directory.Exists(Path.Combine(dir,"D3D12"))
                            && Directory.Exists(Path.Combine(dir,"shader-replace")));
                    if(moteur)bases.Add(dir);
                    if(item.Niveau>=8 || connus.Count>=1024 || inspections>=8192)continue;
                    if(item.Niveau>0 && vus.Contains(dir))continue;
                    int lus=0;
                    foreach(var enfant in new DirectoryInfo(dir).EnumerateDirectories()){
                        token.ThrowIfCancellationRequested();
                        if(++lus>768 || ++inspections>8192 || connus.Count>=1024 || temps.ElapsedMilliseconds>=2500)break;
                        string nom=enfant.Name;
                        if(nom.StartsWith(".",StringComparison.Ordinal) || nom.StartsWith("$",StringComparison.Ordinal)
                            || Exclure.Contains(nom) || Archive.IsMatch(nom))continue;
                        if((enfant.Attributes&(FileAttributes.ReparsePoint|FileAttributes.Hidden|FileAttributes.System))!=0)continue;
                        if(Egal.Equals(nom,"VODKA") && File.Exists(Path.Combine(enfant.FullName,"vodka.exe")))continue;
                        bool cible=Installation.IsMatch(nom)||Bibliotheque.IsMatch(nom);
                        if(cible || (autres.Count<480 && (item.Libres>0 || (item.Niveau==0 && Indice(enfant.FullName)))))
                            ajouter(enfant.FullName,item.Niveau+1,Math.Max(0,item.Libres-1));
                    }
                }catch(Exception e) when(Inaccessible(e)){}
            }
            token.ThrowIfCancellationRequested();
        }

        // Dernier recours sur une machine sans repères HNH. Ne lire que le PE
        // recherché, sans enregistrer le nom des dossiers visités.
        internal static List<string> Approfondir(CancellationToken token){
            token.ThrowIfCancellationRequested();
            var temps=Stopwatch.StartNew();
            var lieux=new List<string>();
            foreach(var key in new[]{Environment.SpecialFolder.DesktopDirectory,Environment.SpecialFolder.MyDocuments}){
                token.ThrowIfCancellationRequested();
                lieux.Add(Environment.GetFolderPath(key,Environment.SpecialFolderOption.DoNotVerify));
            }
            string home=Environment.GetFolderPath(Environment.SpecialFolder.UserProfile,Environment.SpecialFolderOption.DoNotVerify);
            if(!String.IsNullOrEmpty(home))lieux.Add(Path.Combine(home,"Downloads"));
            try{
                // Le dossier de téléchargements peut lui aussi avoir été déplacé.
                using(var cle=Microsoft.Win32.Registry.CurrentUser.OpenSubKey(
                    @"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders")){
                    if(cle!=null)lieux.Add(cle.GetValue("{374DE290-123F-4565-9164-39C4925E467B}") as string);
                }
            }catch(Exception e) when(Inaccessible(e)){}
            foreach(var disque in DriveInfo.GetDrives()){
                token.ThrowIfCancellationRequested();
                if(temps.ElapsedMilliseconds>=8000)break;
                try{
                    if(disque.DriveType==DriveType.Fixed || disque.DriveType==DriveType.Removable)
                        lieux.Add(disque.RootDirectory.FullName);
                }catch(Exception e) when(Inaccessible(e)){}
            }
            return ParcourirJeux(lieux,temps,token);
        }

        static readonly HashSet<string> Proteges=new HashSet<string>(new[]{
            "Users","Utilisateurs","Documents and Settings","Profiles","User Profiles","AppData","Local Settings",
            "Windows","Windows.old","Program Files","Program Files (x86)","Program Files (Arm)","ProgramData",
            "WindowsApps","WpSystem","MSIXVC","System Volume Information","Recovery","System32","Boot","EFI",
            "OneDrive","node_modules","saves","sauvegardes","userdata","cache","caches","logs","journal"
        },Egal);

        static List<string> ParcourirJeux(IEnumerable<string> lieux,Stopwatch temps,CancellationToken token){
            const int maximum=32768,profondeur=12,largeur=512;
            var jeux=new List<string>();
            var vus=new HashSet<string>(Egal);
            var priorite=new Queue<Dossier>();
            var file=new Queue<Dossier>();
            foreach(var racine in lieux){
                token.ThrowIfCancellationRequested();
                if(temps.ElapsedMilliseconds>=8000)break;
                if(!Local(racine) || !Directory.Exists(racine))continue;
                string dir=Chemins.Propre(racine);
                if(vus.Add(dir))file.Enqueue(new Dossier{Chemin=dir});
            }
            while(priorite.Count+file.Count>0 && temps.ElapsedMilliseconds<8000){
                token.ThrowIfCancellationRequested();
                var item=(priorite.Count>0?priorite:file).Dequeue();
                try{
                    string dir=item.Chemin;
                    if(File.Exists(Path.Combine(dir,DuoSetup.Bin)) && Jeu(dir)!=null){
                        jeux.Add(dir);
                        continue;
                    }
                    if(item.Niveau>=profondeur || vus.Count>=maximum)continue;
                    int lus=0;
                    foreach(var enfant in new DirectoryInfo(dir).EnumerateDirectories()){
                        token.ThrowIfCancellationRequested();
                        if(++lus>largeur || vus.Count>=maximum || temps.ElapsedMilliseconds>=8000)break;
                        if((enfant.Attributes&(FileAttributes.System|FileAttributes.Hidden|FileAttributes.Offline|FileAttributes.ReparsePoint))!=0)continue;
                        string nom=enfant.Name;
                        if(nom.StartsWith(".",StringComparison.Ordinal) || nom.StartsWith("$",StringComparison.Ordinal)
                            || Proteges.Contains(nom) || !vus.Add(enfant.FullName))continue;
                        var suite=Installation.IsMatch(nom)||Bibliotheque.IsMatch(nom)?priorite:file;
                        suite.Enqueue(new Dossier{Chemin=enfant.FullName,Niveau=item.Niveau+1});
                    }
                }catch(Exception e) when(Inaccessible(e)){}
            }
            token.ThrowIfCancellationRequested();
            return jeux;
        }

        internal static List<string> Jeux(IEnumerable<string> racines,CancellationToken token){
            List<string> jeux,bases;
            Chercher(racines,token,out jeux,out bases);
            return jeux;
        }

        internal static List<string> Bases(IEnumerable<string> racines,CancellationToken token){
            List<string> jeux,bases;
            Chercher(racines,token,out jeux,out bases);
            return bases;
        }
    }
}
