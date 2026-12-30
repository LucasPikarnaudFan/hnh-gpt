// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Linq;

namespace Hnh {
    // Deballer l'archive d'un mod, choisie par le joueur. Tout est controle AVANT la premiere ecriture ; rien n'est jamais lance d'ici.
    static class OnlineImport {
        internal const int MaxEntrees=2000, MaxNom=200;
        internal const long MaxArchive=1L<<30, MaxTotal=1L<<30, MaxFichier=512L<<20;

        static readonly string[] Reserves={"CON","PRN","AUX","NUL","COM0","COM1","COM2","COM3","COM4","COM5","COM6","COM7","COM8","COM9",
            "LPT0","LPT1","LPT2","LPT3","LPT4","LPT5","LPT6","LPT7","LPT8","LPT9","CONIN$","CONOUT$"};

        // Le chemin d'une entree, en morceaux surs ; nul si le nom est refuse (« .. », lettre de disque, flux « : », nom reserve…).
        internal static string[] Morceaux(string nom){
            if(String.IsNullOrEmpty(nom)||nom.Length>MaxNom)return null;
            var m=nom.Replace('\\','/').Split('/').ToList();
            if(m.Count>1&&m[m.Count-1]=="")m.RemoveAt(m.Count-1);        // un dossier finit par « / »
            foreach(string x in m){
                if(x.Length==0||x=="."||x==".."||x.EndsWith(".")||x.EndsWith(" ")||x.StartsWith(" "))return null;
                if(x.Any(c=>c<32||"<>:\"|?*".IndexOf(c)>=0))return null;
                if(Reserves.Contains(x.Split('.')[0].TrimEnd().ToUpperInvariant()))return null;
            }
            return m.Count>16?null:m.ToArray();
        }
        // Un lien (Unix) ou un point de reprise (Windows) range dans les attributs.
        internal static bool Lien(int attributs){return ((attributs>>16)&0xF000)==0xA000||(attributs&0x400)!=0;}

        static InvalidDataException Refus(string fr,string en){return new InvalidDataException(Langue.L(fr,en));}

        // Rend le dossier du mod (celui qui contient mod.json), dans un dossier neuf sous « parent ».
        internal static string Deballer(string archive,string parent){
            if(new FileInfo(archive).Length>MaxArchive)throw Refus("Archive trop grosse (1 Go au plus).","Archive too large (1 GB at most).");
            using(var zip=ZipFile.OpenRead(archive)){
                // (.NET lit les noms ici, et s'arrete sur un caractere impossible : un refus, pas une panne.)
                try{var lues=zip.Entries;}catch(ArgumentException){throw Refus("Archive refusée : un nom de fichier n’est pas permis.","Archive refused: a file name is not allowed.");}
                if(zip.Entries.Count>MaxEntrees)throw Refus("Archive refusée : trop de fichiers.","Archive refused: too many files.");
                long total=0;
                var vus=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
                var fichiers=new List<KeyValuePair<ZipArchiveEntry,string[]>>();
                var manifestes=new List<string[]>();
                foreach(var e in zip.Entries){
                    var m=Morceaux(e.FullName);
                    if(m==null)throw Refus("Archive refusée : un nom de fichier n’est pas permis.","Archive refused: a file name is not allowed.");
                    if(Lien(e.ExternalAttributes))throw Refus("Archive refusée : elle contient un lien.","Archive refused: it contains a link.");
                    if(e.FullName.EndsWith("/")||e.FullName.EndsWith("\\"))continue;
                    if(!vus.Add(String.Join("\\",m)))throw Refus("Archive refusée : un fichier s’y trouve deux fois.","Archive refused: a file appears twice.");
                    if(e.Length>MaxFichier||(total+=e.Length)>MaxTotal)throw Refus("Archive refusée : trop grosse une fois ouverte.","Archive refused: too large once opened.");
                    fichiers.Add(new KeyValuePair<ZipArchiveEntry,string[]>(e,m));
                    if(m.Length<=2&&String.Equals(m[m.Length-1],"mod.json",StringComparison.OrdinalIgnoreCase))manifestes.Add(m);
                }
                if(manifestes.Count!=1)throw Refus("Ce n’est pas un mod HNH : il faut un seul fichier mod.json, à la racine ou dans un dossier.",
                    "This is not an HNH mod: it needs exactly one mod.json file, at the root or in one folder.");
                string neuf=Path.Combine(parent,Guid.NewGuid().ToString("N"));
                Directory.CreateDirectory(neuf);
                try{
                    var tampon=new byte[1<<16];
                    foreach(var f in fichiers){
                        string cible=Path.Combine(neuf,Path.Combine(f.Value));
                        Directory.CreateDirectory(Path.GetDirectoryName(cible));
                        using(var de=f.Key.Open())using(var vers=new FileStream(cible,FileMode.CreateNew)){
                            long ecrit=0;int n;
                            while((n=de.Read(tampon,0,tampon.Length))>0){
                                // (La taille annoncee peut mentir : on ne la depasse pas.)
                                if((ecrit+=n)>f.Key.Length)throw Refus("Archive abîmée.","Damaged archive.");
                                vers.Write(tampon,0,n);
                            }
                            if(ecrit!=f.Key.Length)throw Refus("Archive abîmée.","Damaged archive.");
                        }
                    }
                }catch{Retirer(neuf,parent);throw;}
                return manifestes[0].Length==2?Path.Combine(neuf,manifestes[0][0]):neuf;
            }
        }
        // Ne retire que le dossier neuf fait ci-dessus (ou son sous-dossier), jamais « parent » lui-meme.
        internal static void Retirer(string dossier,string parent){
            var d=new DirectoryInfo(dossier);
            while(d.Parent!=null&&!String.Equals(d.Parent.FullName.TrimEnd('\\'),Path.GetFullPath(parent).TrimEnd('\\'),StringComparison.OrdinalIgnoreCase))d=d.Parent;
            Guid g;
            if(d.Parent==null||!Guid.TryParseExact(d.Name,"N",out g))return;
            try{Directory.Delete(d.FullName,true);}catch(IOException){}catch(UnauthorizedAccessException){}
        }
    }
}
