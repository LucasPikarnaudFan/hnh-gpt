// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Reflection;
using System.Text;
using System.Linq;
using System.Collections.Generic;
using System.Security.Cryptography;
using System.Text.RegularExpressions;

namespace Hnh {
 internal static class DuoFiles {
  internal const string Package="Duo-C22-05",Plugin="acteurs/C22Duo.compat.dll";
  internal static string Node{get{return NodeDuo.Chemin;}}
  static void Plain(string p){
   if((File.GetAttributes(p)&FileAttributes.ReparsePoint)!=0)throw new IOException("Dossier ou fichier Online redirigé.");
  }
  internal static string Hash(string file){
   using(var fs=File.OpenRead(file))using(var sha=SHA256.Create())return BitConverter.ToString(sha.ComputeHash(fs)).Replace("-","").ToLowerInvariant();
  }
  internal static Dictionary<string,string> Inventory(VersionDuo version){
   var files=new Dictionary<string,string>(StringComparer.OrdinalIgnoreCase);
   using(var stream=Assembly.GetExecutingAssembly().GetManifestResourceStream(version.Inventory))
   using(var input=new StreamReader(stream,Encoding.UTF8)){
    string line;
    while((line=input.ReadLine())!=null){
     if(!Regex.IsMatch(line,@"\A[0-9a-f]{64}  [A-Za-z0-9_.-]+(/[A-Za-z0-9_.-]+)*\z")||line.Contains(".."))throw new IOException("Inventaire illisible.");
     files.Add(line.Substring(66),line.Substring(0,64));
    }
   }
   if(files.Count!=21||!files.ContainsKey("salon.cjs")||!files.ContainsKey(Plugin)||!files.ContainsKey("SessionDuo.exe")||!files.ContainsKey("transport/internet.cjs")||!files.ContainsKey("transport/hnh-reseau.exe"))throw new IOException("Inventaire incomplet.");
   return files;
  }
  static void Tree(string dir,string prefix,Dictionary<string,string> files){
   foreach(var sub in Directory.EnumerateDirectories(dir)){
    Plain(sub);string name=Path.GetFileName(sub);
    if(prefix==""&&name=="sessions")continue;
    if(!files.Keys.Any(k=>k.StartsWith(prefix+name+"/",StringComparison.OrdinalIgnoreCase)))throw new IOException("Dossier Online non prévu.");
    Tree(sub,prefix+name+"/",files);
   }
   foreach(var p in Directory.EnumerateFiles(dir)){
    Plain(p);if(!files.ContainsKey(prefix+Path.GetFileName(p)))throw new IOException("Fichier Online non prévu.");
   }
  }
  internal static int Verify(string dir,bool game,VersionDuo version){
   Plain(Path.GetDirectoryName(dir));Plain(dir);
   var files=Inventory(version);int count=0;
   foreach(var kv in files){
    if(kv.Key==Plugin&&!game)continue;
    string file=dir;
    foreach(var part in kv.Key.Split('/')){
     file=Path.Combine(file,part);
     if(!File.Exists(file)&&!Directory.Exists(file))throw new InvalidDataException("Fichier Duo manquant • "+kv.Key+". Vérifie Duo "+version.Numero+".");
     Plain(file);
    }
    if(Hash(file)!=kv.Value)throw new InvalidDataException("Fichier Duo incompatible • "+kv.Key+". Vérifie Duo "+version.Numero+".");
    ++count;
   }
   Tree(dir,"",files);return count;
  }
  internal static string Check(string dir,bool game,string root,string serie,VersionDuo version){
   try{
    if(!Directory.Exists(dir))return "Paquet Online "+version.Numero+" absent. Rouvre le launcher hors partie.";
    if(game&&!File.Exists(Path.Combine(dir,Plugin)))return "Le module de jeu Duo est absent. Le diagnostic reste disponible. Vérifie ton installation HNH GPT.";
    Verify(dir,game,version);
    string why=DuoWindow.Runtime(Node);if(why!=null)return why;
    if(game&&!CoopGpt.Ready)return Langue.L("Clique sur « Installer la coop » sur la page « Plus de choix ». Le diagnostic reste disponible.","Click “Install co-op” on the “More options” page. The health check is still available.");
    if(serie!="X"&&serie!="S")return "Choisis une console pour ce poste.";
    if(game&&!DuoSetup.Linked(root,serie))return "Associe ta Series "+serie+" via « Dossier du jeu ».";
    return null;
   }catch(InvalidDataException ex){return ex.Message;}
    catch(UnauthorizedAccessException){return "Accès au dossier Online refusé. Vérifie les droits du dossier local.";}
    catch{return "Contrôle des fichiers impossible. Vérifie les droits du dossier Duo.";}
  }
 }
}
