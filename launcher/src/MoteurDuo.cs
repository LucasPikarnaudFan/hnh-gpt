// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Collections.Generic;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Security.Cryptography;

namespace Hnh {
    // Moteur Duo distinct du profil solo et de la coop locale. Les dépendances
    // du joueur restent sur sa machine. Deux jeux complets de shaders sont admis.
    internal static class MoteurDuo {
        const string Exe="vodka.exe", Shaders="shader-replace/";
        static Dictionary<string,string> Lire(string resource,int count) {
            var files=new Dictionary<string,string>(StringComparer.OrdinalIgnoreCase);
            foreach(string line in Encoding.ASCII.GetString(Gpt.Resource(resource)).Split(new[]{'\n','\r'},StringSplitOptions.RemoveEmptyEntries)){
                if(!Regex.IsMatch(line,@"\A[0-9a-f]{64}  [a-zA-Z0-9_.-]+(/[a-zA-Z0-9_.-]+)*\z")||line.Contains(".."))
                    throw new InvalidDataException("Inventaire Duo illisible.");
                files.Add(line.Substring(66),line.Substring(0,64));
            }
            if(files.Count!=count)throw new InvalidDataException("Inventaire du moteur Duo incomplet.");
            return files;
        }
        static GZipStream Ouvrir(VersionDuo version){
            return new GZipStream(Assembly.GetExecutingAssembly().GetManifestResourceStream(version.Prefix+".gz"),CompressionMode.Decompress);
        }
        internal static void VerifierRessource(VersionDuo version){
            using(var src=Ouvrir(version))
            using(var sha=SHA256.Create()){
                var hash=BitConverter.ToString(sha.ComputeHash(src)).Replace("-","").ToLowerInvariant();
                if(hash!=Lire(version.Prefix+".sha256",179)[Exe])throw new InvalidDataException("Moteur Duo non conforme.");
            }
        }
        static void Local(string file){
            for(string p=file;p!=null;p=Path.GetDirectoryName(p))Gpt.Plain(p);
        }
        static string Hash(string file){
            return Hachage.Fichier(file,null,CancellationToken.None).ToLowerInvariant();
        }
        // Ne pas mélanger deux versions du rendu, même si les noms correspondent.
        static bool Profil(string bin,Dictionary<string,string> list,Dictionary<string,string> alt){
            bool first=true,second=true;
            foreach(var pair in list){
                if(!pair.Key.StartsWith(Shaders,StringComparison.Ordinal))continue;
                string file=Path.Combine(bin,pair.Key);
                if(!File.Exists(file))return false;
                Local(file);
                string sha=Hash(file),other;
                first &= sha==pair.Value;
                second &= sha==(alt.TryGetValue(pair.Key,out other)?other:pair.Value);
                if(!first&&!second)return false;
            }
            return first||second;
        }
        static void Arbre(string dir,Action<string> file){
            Gpt.Plain(dir);
            foreach(string entry in Directory.EnumerateFileSystemEntries(dir)){
                Gpt.Plain(entry);
                if(Directory.Exists(entry))Arbre(entry,file);
                else file(entry);
            }
        }
        static void Verifier(string dir,Dictionary<string,string> list,Dictionary<string,string> alt){
            int count=0;
            Arbre(dir,f=>{
                string name=f.Substring(dir.Length+1).Replace('\\','/');
                if(!list.ContainsKey(name)||(!name.StartsWith(Shaders,StringComparison.Ordinal)&&Hash(f)!=list[name]))
                    throw new InvalidDataException("Composant Duo non conforme. "+name);
                count++;
            });
            if(count!=list.Count||!Profil(dir,list,alt))throw new InvalidDataException("Le moteur Duo est incomplet ou modifié.");
        }
        internal static void Preparer(string serie,VersionDuo version){
            if(LancementVodka.VodkaTourne())throw new InvalidDataException("Ferme la partie avant de préparer Duo.");
            string target=version.CoopBin;
            Gpt.MakeFolder(version.Base);
            var list=Lire(version.Prefix+".sha256",179);
            var alt=Lire("duo-rc3-hnh.sha256",4);
            if(Directory.Exists(target)){
                try{Verifier(target,list,alt);return;}
                catch(IOException){Gpt.Plain(target);}
                catch(InvalidDataException){Gpt.Plain(target);}
            }
            var roots=serie=="S"?new[]{Gpt.ProfileS,Gpt.Root}:new[]{Gpt.Root,Gpt.ProfileS};
            var bin=roots.Select(r=>Path.Combine(Gpt.Pack(r),"VODKA")).FirstOrDefault(b=>Profil(b,list,alt));
            if(bin==null)throw new InvalidDataException("Associe une base HNH compatible sur la page « Sauvegardes ». Les fichiers graphiques de ta base sont nécessaires au Duo.");
            if(!CoopGpt.Ready)throw new InvalidDataException(Langue.L("Clique sur « Installer la coop » sur la page « Plus de choix ».","Click “Install co-op” on the “More options” page."));
            string stage=Path.Combine(version.Base,"moteur-"+Guid.NewGuid().ToString("N"));
            Gpt.MakeFolder(stage);
            try{
                foreach(var name in list.Keys){
                    string output=Path.Combine(stage,name);
                    Gpt.MakeFolder(Path.GetDirectoryName(output));
                    if(name==Exe){
                        using(var source=Ouvrir(version))
                        using(var dest=new FileStream(output,FileMode.CreateNew,FileAccess.Write,FileShare.None))source.CopyTo(dest);
                        continue;
                    }
                    string from=name.StartsWith(Shaders,StringComparison.Ordinal)?bin:
                        name.StartsWith("runtime/",StringComparison.Ordinal)?CoopGpt.Root:Path.Combine(CoopGpt.Root,"bin");
                    string input=Path.Combine(from,name);
                    if(name=="runtime/shvi/coop.ini" && DetectionLocale.Local(CoopGpt.IniDuo))input=CoopGpt.IniDuo;
                    Local(input);
                    if(name=="runtime/shvi/coop.ini"&&Hash(input)!=list[name])
                        throw new InvalidDataException("Duo nécessite le coop.ini d’origine de 4PlayersCoop 1.1.0. Tes réglages locaux restent intacts.");
                    File.Copy(input,output,false);
                }
                Verifier(stage,list,alt);
                if(LancementVodka.VodkaTourne())throw new InvalidDataException("Une partie est en cours.");
                if(!Directory.Exists(target))Directory.Move(stage,target);
                else{
                    // Réparer uniquement les éléments de l’inventaire. Aucun dossier de session
                    // et aucune sauvegarde ne figurent dans cet inventaire.
                    foreach(var name in list.Keys){
                        string from=Path.Combine(stage,name);
                        Gpt.Composant(Path.Combine(target,name),Hash(from),()=>File.OpenRead(from));
                    }
                    Verifier(target,list,alt);
                }
            }finally{
                if(Directory.Exists(stage)){
                    try{Arbre(stage,f=>{});Directory.Delete(stage,true);}
                    catch(IOException){}catch(UnauthorizedAccessException){}
                }
            }
        }
    }
}
