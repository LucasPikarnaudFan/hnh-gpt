// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Text;
using System.Text.RegularExpressions;

namespace Hnh {
 // Distinct per-console names. Only the local player's opt-in nickname can
 // travel to the other PC. The friend label is always a local fallback.
 internal static class DuoNom42 {
  internal const string Label="Nom de ton ami sur ce PC";
  internal const string PseudoLabel="Mon pseudo en ligne";
  internal static bool Valide(string name){
   return name!=null&&(name.Length==0||Regex.IsMatch(name,@"\A[A-Za-z0-9_-]{1,16}\z"));
  }
  static string Fichier(string serie,string home,bool online){
   return Path.Combine(DuoSetup.Profile(home,serie),online?"mon-pseudo-42.txt":"nom-ami-42.txt");
  }
  internal static string Lire(string serie,string home){return LireNom(serie,home,false);}
  internal static string LirePseudo(string serie,string home){return LireNom(serie,home,true);}
  static string LireNom(string serie,string home,bool online){
   try{
    string file=Fichier(serie,home,online);
    if(!File.Exists(file))return "";
    Gpt.Plain(home);Gpt.Plain(Path.GetDirectoryName(file));Gpt.Plain(file);
    using(var input=File.OpenRead(file)){
     if(input.Length>16)return "";
     var bytes=new byte[(int)input.Length];
     if(input.Read(bytes,0,bytes.Length)!=bytes.Length)return "";
     var value=Encoding.ASCII.GetString(bytes);
     return Valide(value)?value:"";
    }
   }catch(IOException){return "";}catch(UnauthorizedAccessException){return "";}
  }
  internal static string Valeur(string serie,string home,string role){
   var name=Lire(serie,home);
   return name.Length>0?name:role=="invite"?"Joueur1":"Joueur2";
  }
  internal static void Enregistrer(string serie,string home,string name){
   Ecrire(serie,home,name,false);
  }
  internal static void EnregistrerPseudo(string serie,string home,string name){
   Ecrire(serie,home,name,true);
  }
  static void Ecrire(string serie,string home,string name,bool online){
   if(!Valide(name))throw new InvalidDataException("Nom local invalide.");
   string file=Fichier(serie,home,online);
   if(name==""&&!File.Exists(file))return;
   Gpt.MakeFolder(Path.GetDirectoryName(file));
   if(File.Exists(file)){
    Gpt.Plain(file);
    if(new FileInfo(file).Length>4096)throw new IOException("Fichier de nom inattendu.");
   }
   Gpt.Atomic(file,Encoding.ASCII.GetBytes(name));
   if(LireNom(serie,home,online)!=name)throw new IOException("Nom local non enregistré.");
  }
 }
}
