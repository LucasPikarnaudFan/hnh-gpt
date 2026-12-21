// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Collections.Generic;

namespace Hnh {
 // A local, per-Series request for the next game. No networking or overrides
 // of the driver's in-game capability checks. F10 remains available.
 internal sealed class DuoVideo42 {
  internal const string Default="dxgi-off-off";
  internal static readonly string[] Routes={"DirectX 12","Vulkan hybride +"};
  static readonly string[] Keys={"off-off","dlss-2x","dlss-3x","dlss-4x","fsr-2x","hnh-3x","hnh-4x"};
  static readonly string[] Names={"Désactivée","DLSS-G ×2","DLSS-G ×3","DLSS-G ×4","FSR ×2","HNH FG ×3 · essai","HNH FG ×4 · essai"};
  static string FileName(string serie,string home){
   return Path.Combine(DuoSetup.Profile(home,serie),"video-42.txt");
  }
  static bool Fsr(string bin){
   string dir=Path.Combine(bin,"fsr");
   return File.Exists(Path.Combine(dir,"amd_fidelityfx_framegeneration_dx12.dll"))&&
          File.Exists(Path.Combine(dir,"amd_fidelityfx_loader_dx12.dll"));
  }
  internal static string[] Options(int maxDlss,bool fsr){
   var modes=new List<string>{Keys[0]};
   for(int i=2;i<=4&&i<=maxDlss;i++)modes.Add(Keys[i-1]);
   if(fsr)modes.Add(Keys[4]);
   return modes.ToArray();
  }
  static string[] Available(string serie,string home){
   // DLSS-G uses the same shared kit and adapter as the solo launcher.
   // FSR is copied from the local coop package on first preparation.
   var pack=new PaquetVodka{Dossier=Gpt.Pack(serie=="S"?Gpt.ProfileS:Gpt.Root)};
   var installed=Path.Combine(Path.GetDirectoryName(home),DuoSetup.Mod);
   var bin=Directory.Exists(installed)?installed:Path.Combine(CoopGpt.Root,"bin");
   var modes=Options(Gpt.MaxGeneration(pack,"dlss"),Fsr(bin));
   bool supportsHnh=Chemins.Memes(home,VersionDuo.R3.Home)||Chemins.Memes(home,VersionDuo.Commune.Home);
   return supportsHnh&&Gpt.MaxCard.Value>=2?modes.Concat(Keys.Skip(5)).ToArray():modes;
  }
  static string Read(string serie,string home){
   try{
    string file=FileName(serie,home);
    if(!File.Exists(file))return Default;
    Gpt.Plain(home);Gpt.Plain(Path.GetDirectoryName(file));Gpt.Plain(file);
    if(new FileInfo(file).Length<=32)return Encoding.ASCII.GetString(File.ReadAllBytes(file));
   }catch(IOException){}catch(UnauthorizedAccessException){}
   return "";
  }
  internal static string Effective(string request,string[] modes,bool reconstruction){
   int sep=(request??"").IndexOf('-');
   if(sep<0)return Default;
   string route=request.Substring(0,sep),mode=request.Substring(sep+1);
   if((route!="dxgi"&&route!="vkplus")||!Keys.Contains(mode))return Default;
   if(route!="dxgi"&&mode.StartsWith("hnh-",StringComparison.Ordinal))return route+"-off-off";
   return route+"-"+(reconstruction&&modes.Contains(mode)?mode:Keys[0]);
  }
  internal readonly string Value,Summary;
  internal readonly int RouteIndex,GenerationIndex;
  internal readonly string[] Labels;
  internal readonly bool Fallback;
  readonly string serie,home;
  readonly string[] options;
  internal DuoVideo42(string series,string path,string pc){
   serie=series;home=path;
   string request=Read(serie,home);
   options=Available(serie,home);
   Value=Effective(request,options,DuoSetup.ValidPc(serie,pc)&&pc.Split('-')[3]!="4");
   Fallback=request!=Value;
   RouteIndex=Value.StartsWith("vkplus-",StringComparison.Ordinal)?1:0;
   GenerationIndex=Array.IndexOf(options,Value.Substring(Value.IndexOf('-')+1));
   Labels=options.Select(x=>Names[Array.IndexOf(Keys,x)]).ToArray();
   Summary=Routes[RouteIndex]+"   ·   "+(GenerationIndex==0?"Sans génération":Labels[GenerationIndex])+
           (Fallback?"   ·   Choix enregistré indisponible":"");
  }
  internal void Enregistrer(int route,int generation,string pc){
   if(route<0||route>1||generation<0||generation>=options.Length||!DuoSetup.ValidPc(serie,pc))
    throw new InvalidDataException("Choix vidéo incorrect.");
   string value=(route==0?"dxgi-":"vkplus-")+options[generation];
   if(Effective(value,Available(serie,home),pc.Split('-')[3]!="4")!=value)
    throw new InvalidDataException("Génération indisponible. Rouvre les réglages PC.");
   string file=FileName(serie,home);
   Gpt.MakeFolder(Path.GetDirectoryName(file));
   Gpt.Plain(home);Gpt.Plain(Path.GetDirectoryName(file));
   if(File.Exists(file)){
    Gpt.Plain(file);
    if(new FileInfo(file).Length>4096)throw new IOException("Fichier vidéo inattendu.");
   }
   Gpt.Atomic(file,Encoding.ASCII.GetBytes(value));
   if(Read(serie,home)!=value)throw new IOException("Vérification vidéo impossible.");
  }
 }
}
