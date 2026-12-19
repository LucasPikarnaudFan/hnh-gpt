// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Threading;
using System.Text.RegularExpressions;
using System.Diagnostics;
using System.Threading;

namespace Hnh {
 static class DuoTest {
  static BindingFlags flags=BindingFlags.Instance|BindingFlags.NonPublic;
  static object Val(Window w,string k){return w.GetType().GetField(k,flags).GetValue(w);}
  static void Run(Window w,string k,params object[] p){w.GetType().GetMethod(k,flags).Invoke(w,p);}
  static bool Active(Window w){return (bool)Val(w,"active");}
  static string Note(Window w){return ((TextBlock)Val(w,"notice")).Text??"";}
  static void Assert(bool b,string tag){if(!b)throw new IOException(tag);}
  static void Until(Func<bool> ok,string tag,int seconds=15){
   var sw=Stopwatch.StartNew();
   do{
    var frame=new DispatcherFrame();
    Dispatcher.CurrentDispatcher.BeginInvoke(DispatcherPriority.Background,new Action(()=>frame.Continue=false));
    Dispatcher.PushFrame(frame);
    if(ok())return;
    Thread.Sleep(20);
   }while(sw.Elapsed.TotalSeconds<seconds);
   throw new IOException("délai "+tag);
  }
  static Button Find(Window w,string label){
   var b=((StackPanel)Val(w,"body")).Children.OfType<Button>().FirstOrDefault(c=>c.Content.ToString()==label);
   return b;
  }
  static void Click(Window w,string label){
   var b=Find(w,label);
   Assert(b!=null&&b.IsEnabled,"bouton "+label);
   b.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
  }
  // Exécuté par Test-CoopAuto dans le dossier neuf créé pour le clic.
  internal static void Test(Assembly asm,string lab,string bin){
   var g=asm.GetType("Hnh.Gpt",true);
   var view=asm.GetType("Hnh.VuePrincipale",true);
   var stat=BindingFlags.Static|BindingFlags.NonPublic|BindingFlags.Public;
   Assert((string)g.GetField("Root",stat).GetValue(null)==lab,"test hors profil personnel");
   string kit=Path.Combine(lab,"Duo-05");
   string dir=Path.Combine(kit,"online","Duo-C22-05");
   string engine=Path.Combine(kit,"Moteur-HNH");
   Func<Window> open=()=>(Window)view.GetMethod("FenetreDuo",stat).Invoke(null,new object[]{dir});
   var host=open();
   var other=open();
   string title=Directory.CreateDirectory(Path.Combine(lab,"temoin")).FullName;
   try{
    Run(other,"SelectDirectory",title);
    Assert(Note(other).Contains("1.0.2.1"),"refus du dossier vide");
    Run(other,"ToggleSerie");
    Assert((string)Val(other,"serie")=="S","choix S");
    Click(other,"Accéder au salon sans configurer le jeu");
    Run(other,"Home",1);
    // En-tête synthétique uniquement. Aucun fichier du jeu et aucun lancement.
    using(var file=new BinaryWriter(File.Create(Path.Combine(title,"game_scarlett_master.exe")))){
     file.Write((ushort)0x5a4d);file.BaseStream.Position=60;file.Write(64);
     file.Write(0x4550);file.Write((ushort)0x8664);file.Write((ushort)0);file.Write(1794606036U);
    }
    Run(host,"SelectDirectory",title);
    Assert(Note(host).Contains("mémorisé"),"association X");
    string folder=Directory.CreateDirectory(Path.Combine(lab,"outil","hnh-vodka","VODKA","shader-replace")).FullName;
    using(var reader=new StreamReader(asm.GetManifestResourceStream("duo-rc3.sha256"))){
     string row;
     while((row=reader.ReadLine())!=null){
      string name=row.Substring(66);
      if(!name.StartsWith("shader-replace/",StringComparison.Ordinal))continue;
      string item=Path.Combine(bin,name);
      for(string path=item;path!=null;path=Path.GetDirectoryName(path))
       if((File.GetAttributes(path)&FileAttributes.ReparsePoint)!=0)throw new IOException("Lien refusé");
      var to=Path.Combine(folder,name.Substring("shader-replace/".Length));
      Directory.CreateDirectory(Path.GetDirectoryName(to));
      File.Copy(item,to);
     }
    }
    Assert(!Directory.Exists(engine),"moteur présent avant la préparation");
    Run(host,"Home",2);
    string shader=Directory.GetFiles(folder,"*.dxil").First();
    byte[] valid=File.ReadAllBytes(shader);
    try{
     File.AppendAllText(shader,"test");
     Click(host,"Vérifier les fichiers");
     Until(()=>!Active(host)&&!(bool)Val(host,"preparing"),"contrôle des shaders");
     Assert(!Directory.Exists(engine)&&Note(host).Contains("base HNH compatible"),"shader non conforme accepté");
    }finally{File.WriteAllBytes(shader,valid);}
    Click(host,"Vérifier les fichiers");
    Until(()=>!Active(host)&&!(bool)Val(host,"preparing"),"contrôle",45);
    Assert((bool)Val(host,"ok")&&Directory.GetFiles(engine,"*",SearchOption.AllDirectories).Length==179,"179 composants Duo "+Note(host));
    Assert(!File.Exists(Path.Combine(kit,"profils","Series-S","outil","hnh-vodka","game-dir.txt")),"série S indépendante");
    Run(other,"SelectDirectory",title);
    Assert(Note(other).Contains("mémorisé"),"association S");
    Run(other,"Home",2);Click(other,"Vérifier les fichiers");
    Until(()=>!Active(other)&&!(bool)Val(other,"preparing"),"contrôle S",45);
    Assert((bool)Val(other,"ok"),"réutilisation du moteur sur S "+Note(other));
    Run(other,"Home",1);
    Console.WriteLine("OK dossier invalide, choix X/S, vérification WPF des 179 fichiers sur chaque console.");
    Run(host,"Home",0);
    Run(host,"Help");
    Click(host,"Retour au salon");
    Assert(Find(host,"Créer l’invitation Internet").IsEnabled&&Find(other,"Coller l’invitation").IsEnabled,"navigation");
    Run(other,"Start","apercu","",null,"HNH5.invalid");
    Until(()=>!Active(other),"refus");
    Assert(!(bool)Val(other,"ok")&&Val(other,"preview")==null,"invalide");
    Run(host,"Start","hote","diagnostic","127.0.0.1",null);
    Until(()=>Val(host,"invitation")!=null,"invitation");
    Assert(Find(host,"Copier l’invitation").IsEnabled,"copier");
    Run(other,"Start","apercu","",null,Val(host,"invitation"));
    Until(()=>!Active(other),"aperçu");
    Assert((string)Val(other,"preview")=="diagnostic","mode");
    Assert((bool)Val(other,"previewInternet")==false,"transport");
    Click(other,"Rejoindre le test");
    Until(()=>Find(host,"Oui, accepter mon ami")!=null&&Regex.IsMatch(Note(other),@"\b\d{6}\b"),"PIN");
    var same=Regex.Match(Note(host),@"\b\d{6}\b").Value;
    Assert(same.Length==6&&Note(other).Contains(same),"numéro commun");
    Console.WriteLine("OK hôte, aperçu sans connexion, invité, refus invalide, numéro commun");
    Click(host,"Oui, accepter mon ami");
    Until(()=>!Active(host)&&!Active(other),"diagnostic",30);
    Assert((bool)Val(host,"ok")&&(bool)Val(other,"ok"),"fin diagnostic");
    Run(host,"Start","hote","diagnostic","127.0.0.1",null);
    Until(()=>Val(host,"invitation")!=null,"2e invitation");
    Click(host,"Annuler");Until(()=>!Active(host),"annulation");
    Assert(!(bool)Val(host,"ok"),"annulation confirmée");
    Console.WriteLine("OK échange bidirectionnel, fin, annulation et libération. Aucun lancement du jeu.");
    var moteur=asm.GetType("Hnh.MoteurDuo",true);
    string mod=Path.Combine(engine,"runtime","shvi","coop.ini");
    byte[] original=File.ReadAllBytes(mod);File.AppendAllText(mod,"test");
    bool refused=false;
    try{moteur.GetMethod("Preparer",stat).Invoke(null,new object[]{"S"});}
    catch(TargetInvocationException ex) when(ex.InnerException is InvalidDataException){refused=true;}
    finally{File.WriteAllBytes(mod,original);}
    Assert(refused,"coop altérée acceptée");
    moteur.GetMethod("Preparer",stat).Invoke(null,new object[]{"S"});
    Console.WriteLine("OK vérification du moteur existant et refus après altération.");
   }finally{
    foreach(var window in new[]{host,other})if(Active(window))Run(window,"Cancel");
    Until(()=>!Active(host)&&!Active(other),"fermeture",6);
    host.Close();other.Close();
   }
  }
 }
}
