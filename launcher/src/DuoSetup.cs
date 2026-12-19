// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Text;
using System.Linq;
namespace Hnh {
 internal sealed class DuoSetup {
  internal const string Mod="Moteur-HNH", Bin="game_scarlett_master.exe";
  internal static string Base{get{return Path.Combine(Gpt.Root,"Duo-05");}}
  internal static string CoopBin{get{return Path.Combine(Base,Mod);}}
  internal static string DefaultHome{get{return Path.Combine(Base,"profils");}}
  internal readonly string Home;
  internal DuoSetup(string home){Home=home;}
  internal string Root(string serie){Profile(Home,serie);return !File.Exists(Marker(Home,serie)) && Linked(Gpt.Root,serie) ? Gpt.Root : Home;}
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
