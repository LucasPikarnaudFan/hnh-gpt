// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Text;
using System.Linq;
namespace Hnh {
 // La version du salon identifie son répertoire et son inventaire.
 // Deux versions de moteur peuvent partager le protocole d’invitation.
 internal sealed class VersionDuo {
  internal static readonly VersionDuo Commune=new VersionDuo("42","1.9.42","07");
  internal static readonly VersionDuo Pc43=new VersionDuo("43","1.9.43","07");
  internal static readonly VersionDuo R3=new VersionDuo("43r3","1.9.43 R3","07");
  internal static readonly VersionDuo Actuelle=Pc43;
  internal bool Recent {get{return this==Commune||this==Pc43||this==R3;}}
  internal static readonly VersionDuo Precedente=new VersionDuo("07","1.9.40","07");
  internal static readonly VersionDuo Compatible=new VersionDuo("06","1.9.39.1","06");
  internal readonly string Revision,Numero,Protocole,Code;
  VersionDuo(string revision,string numero,string protocole){
   Revision=revision;Numero=numero;Protocole=protocole;
   Code=protocole=="07"?@"\AHNH(?:9|10)\.[A-Za-z0-9._-]+\z":@"\AHNH[78]\.[A-Za-z0-9._-]+\z";
  }
  // Keep the entire kit together. The engine requires a cache under its own
  // sessions folder. Never resolve a launcher or cache path from a network peer.
  internal string Base{get{
   if(Revision=="43r3")return Path.Combine(CommunR3.Racine,"Duo-43");
   return Path.Combine(Gpt.Root,"Duo-"+Revision);
  }}
  internal string CoopBin{get{return Path.Combine(Base,DuoSetup.Mod);}}
  internal string Home{get{return Path.Combine(Base,"profils");}}
  internal string Prefix{get{return "duo-"+Revision;}}
  internal string Inventory{get{return "online-"+Revision+".sha256";}}
 }
 internal sealed partial class DuoSetup {
  internal const string Mod="Moteur-HNH", Bin="game_scarlett_master.exe";
  internal readonly string Home;
  internal DuoSetup(string home){Home=home;}
  internal string Root(string serie){
   if(File.Exists(Marker(Home,serie)))return Home;
   // La 42 peut relire l’association du jeu. Les préférences PC et les sessions
   // restent dans son propre répertoire, sans écriture sur les profils précédents.
   if(String.Equals(Home,VersionDuo.R3.Home,StringComparison.OrdinalIgnoreCase))return new DuoSetup(VersionDuo.Pc43.Home).Root(serie);
   if(String.Equals(Home,VersionDuo.Pc43.Home,StringComparison.OrdinalIgnoreCase)){
    if(Linked(VersionDuo.Commune.Home,serie))return VersionDuo.Commune.Home;
    if(Linked(VersionDuo.Precedente.Home,serie))return VersionDuo.Precedente.Home;
    if(Linked(VersionDuo.Compatible.Home,serie))return VersionDuo.Compatible.Home;
   }
   if(String.Equals(Home,VersionDuo.Commune.Home,StringComparison.OrdinalIgnoreCase)){
    if(Linked(VersionDuo.Precedente.Home,serie))return VersionDuo.Precedente.Home;
    if(Linked(VersionDuo.Compatible.Home,serie))return VersionDuo.Compatible.Home;
   }
   var previous=Path.Combine(Gpt.Root,"Duo-05","profils");
   if(Linked(previous,serie))return previous;
   return Linked(Gpt.Root,serie)?Gpt.Root:Home;
  }
  static void Plain(string p){
   if((File.GetAttributes(p)&FileAttributes.ReparsePoint)!=0)throw new IOException("Dossier ou fichier redirigé.");
  }
  static void Make(string path){
   var info=new DirectoryInfo(path);
   if(!info.Exists&&info.Parent!=null)Make(info.Parent.FullName);
   if(!info.Exists)Directory.CreateDirectory(path);
   Plain(path);
  }
  internal static string Profile(string path,string serie){
   if(serie=="S")return Path.Combine(path,"Series-S");
   if(serie!="X")throw new InvalidDataException("Profil inconnu.");
   return path;
  }
  internal static string Marker(string path,string serie){return Path.Combine(Profile(path,serie),"outil","hnh-vodka","game-dir.txt");}
  internal static bool Compatible(string file) {
   try {
    if(!Path.GetFileName(file).Equals(Bin,StringComparison.OrdinalIgnoreCase)||!File.Exists(file)||
       !System.Text.RegularExpressions.Regex.IsMatch(file,@"\A[a-zA-Z]:[\\/]"))return false;
    Plain(file);Plain(Path.GetDirectoryName(file));
    using(var reader=new BinaryReader(File.Open(file,FileMode.Open,FileAccess.Read,FileShare.Read))){
     if(reader.ReadUInt16()!=0x5A4D)return false;
     reader.BaseStream.Position=60;int pe=reader.ReadInt32();
     if(pe<64||pe>reader.BaseStream.Length-12)return false;
     reader.BaseStream.Position=pe;
     if(reader.ReadUInt32()!=0x4550||reader.ReadUInt16()!=0x8664)return false;
     reader.ReadUInt16();return reader.ReadUInt32()==1794606036U;
    }
   }catch{return false;}
  }
  internal static bool Linked(string root,string serie){
   try{var name=Marker(root,serie);Plain(name);return Compatible(Path.Combine(File.ReadLines(name).First().Trim(),Bin));}catch{return false;}
  }
  internal void Associate(string directory,string serie){
   if(!Directory.Exists(directory))throw new InvalidDataException("Sélectionne le dossier du jeu.");
   string file=Path.Combine(Path.GetFullPath(directory),Bin);
   if(!Compatible(file))throw new InvalidDataException("Choisis le dossier contenant "+Bin+" de ta version Xbox Series 1.0.2.1.");
   string target=Marker(Home,serie);
   Make(Path.GetDirectoryName(target));string tmp=target+"."+Guid.NewGuid().ToString("N")+".tmp";
   try{
    File.WriteAllText(tmp,Path.GetDirectoryName(file)+Environment.NewLine,new UTF8Encoding(false));
    if(File.Exists(target)){Plain(target);File.Replace(tmp,target,null);}
    else File.Move(tmp,target);
   }finally{if(File.Exists(tmp))File.Delete(tmp);}
  }
 }
}
