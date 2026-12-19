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
  internal const string Package="Duo-C22-03",Plugin="acteurs/C22Duo.compat.dll";
  internal static string Node{get{return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),"nodejs","node.exe");}}
  static void Plain(string p){
   if((File.GetAttributes(p)&FileAttributes.ReparsePoint)!=0)throw new IOException("Dossier ou fichier Online redirigé.");
  }
  static string Hash(string file){
   using(var fs=File.OpenRead(file))using(var sha=SHA256.Create())return BitConverter.ToString(sha.ComputeHash(fs)).Replace("-","").ToLowerInvariant();
  }
  internal static Dictionary<string,string> Inventory(){
   var files=new Dictionary<string,string>(StringComparer.OrdinalIgnoreCase);
   using(var stream=Assembly.GetExecutingAssembly().GetManifestResourceStream("online-c22.sha256"))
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
  internal static int Verify(string dir,bool game){
   Plain(Path.GetDirectoryName(dir));Plain(dir);
   var files=Inventory();int count=0;
   foreach(var kv in files){
    if(kv.Key==Plugin&&!game)continue;
    string file=dir;
    foreach(var part in kv.Key.Split('/')){
     file=Path.Combine(file,part);
     if(!File.Exists(file)&&!Directory.Exists(file))throw new InvalidDataException("Fichier Duo manquant • "+kv.Key+". Restaure le paquet C22-03.");
     Plain(file);
    }
    if(Hash(file)!=kv.Value)throw new InvalidDataException("Fichier Duo incompatible • "+kv.Key+". Restaure le paquet C22-03.");
    ++count;
   }
   Tree(dir,"",files);return count;
  }
  internal static string Check(string dir,bool game,string root,string serie="X"){
   try{
    if(!Directory.Exists(dir))return "Paquet Online C22-03 absent. Vérifie que le launcher et son dossier online se trouvent ensemble.";
    if(game&&!File.Exists(Path.Combine(dir,Plugin)))return "Le module de jeu Duo est absent. Le diagnostic reste disponible. Vérifie ton installation HNH Series X.";
    Verify(dir,game);
    string why=DuoWindow.Runtime(Node);if(why!=null)return why;
    if(game&&!Directory.Exists(Path.Combine(root,"4PlayersCoop-1.1.0")))return "À l’accueil, clique sur Installer la coop pour ajouter 4PlayersCoop. Le diagnostic reste disponible.";
    if(serie!="X"&&serie!="S")return "Choisis une console pour ce poste.";
    string profile=serie=="S"?Path.Combine(root,"Series-S"):root;
    if(game&&!File.Exists(Path.Combine(profile,"outil","hnh-vodka","game-dir.txt")))return "Associe ta Series "+serie+" dans HNH. Le diagnostic reste disponible.";
    return null;
   }catch(InvalidDataException ex){return ex.Message;}
    catch(UnauthorizedAccessException){return "Accès au dossier Online refusé. Vérifie les droits du dossier local.";}
    catch{return "Contrôle des fichiers impossible. Vérifie le dossier Online et extrais à nouveau le paquet complet.";}
  }
  internal static bool Import(string root,string dir){
   Verify(dir,false);
   var target=Path.Combine(dir,Plugin);
   if(File.Exists(target))return false;
   var expected=Inventory()[Plugin];
   foreach(var name in new[]{Package,"Duo-C22-01"}){
    string input=Path.Combine(root,"online",name,Plugin);
    if(!File.Exists(input))continue;
    Plain(root);Plain(Path.Combine(root,"online"));Plain(Path.Combine(root,"online",name));Plain(Path.GetDirectoryName(input));Plain(input);
    if(Hash(input)!=expected)continue;
    File.Copy(input,target,false);
    Verify(dir,true);return true;
   }
   return false;
  }
 }
}
