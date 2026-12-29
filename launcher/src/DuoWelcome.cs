// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;

namespace Hnh {
 internal sealed partial class DuoWindow {
  DuoSetup setup;
  bool NeedSetup(){return !DuoSetup.Linked(setup.Root(serie),serie);}
  void SelectDirectory(string folder){
   if(active||string.IsNullOrEmpty(folder))return;
   try{
    setup.Associate(folder,serie);
    var autre=serie=="X"?"S":"X";
    if(!DuoSetup.Linked(setup.Root(autre),autre) && !File.Exists(DuoSetup.Marker(setup.Home,autre)))
     setup.Associate(folder,autre);
    Home(tab);
    if(String.IsNullOrEmpty(notice.Text))Status("Dossier Series "+serie+" mémorisé sur ce PC.");
   }catch(InvalidDataException e){Status(e.Message,alert);}
    catch{Status("Impossible de lire ce dossier ou de mémoriser le chemin. Choisis un dossier local accessible.",alert);}
  }
  void SetupPage(string issue=null,bool failed=false){
   if(active)return;
   Reset();
   Action<string> select=s=>{serie=s;tab=s=="S"?1:0;if(NeedSetup())SetupPage();else Home(tab);};
   var browse=Btn("Choisir mon dossier Series "+serie,()=>SelectDirectory(PickFolder()),pink);
   browse.MinHeight=56;
   var drop=new Border{AllowDrop=true,Padding=new Thickness(18,16,18,8),CornerRadius=new CornerRadius(14),Background=card,Margin=new Thickness(0,8,0,10)};
   var inner=new StackPanel();
   inner.Children.Add(T("Dossier du jeu",19,white,true));
   inner.Children.Add(T("Sélectionne le dossier qui contient game_scarlett_master.exe ou dépose-le ici.",15,muted));
   inner.Children.Add(browse);drop.Child=inner;
   drop.DragOver+=(s,e)=>{e.Effects=e.Data.GetDataPresent(DataFormats.FileDrop)?DragDropEffects.Copy:DragDropEffects.None;e.Handled=true;};
   drop.Drop+=(s,e)=>{
    e.Handled=true;
    try{
     var paths=e.Data.GetData(DataFormats.FileDrop) as string[];
     if(paths!=null&&paths.Length==1)SelectDirectory(paths[0]);
     else Status("Dépose un seul dossier.",alert);
    }catch{Status("Clique sur le bouton pour choisir ton dossier.",alert);}
   };
   Add(T("HNH Duo",32,white,true),
    T("Version "+version.Numero+"  •  Sélectionne ta copie du jeu.",16,muted),
    Row(Btn("Series S   ·   Rejoindre",()=>select("S"),serie=="S"?cyan:null),Btn("Series X   ·   Héberger",()=>select("X"),serie=="X"?cyan:null)),
    drop,T("1.0.2.1  •  Le choix de console est local. Tu pourras changer de rôle dans le salon.",13,muted));
   Add(Btn(NeedSetup()?"Accéder au salon sans configurer le jeu":"Retour au salon",()=>Home(tab)));
   if(failed)Status(issue,alert);
  }
  [ComImport,Guid("D57C7288-D4AD-4768-BE02-9D969532D960"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IFileOpenDialog{
   [PreserveSig]int Show(IntPtr owner);
   void SetFileTypes(uint count,IntPtr filters);void SetFileTypeIndex(uint i);void GetFileTypeIndex(out uint i);
   void Advise(IntPtr sink,out uint cookie);void Unadvise(uint cookie);
   void SetOptions(uint flags);void GetOptions(out uint flags);
   void SetDefaultFolder(IntPtr p);void SetFolder(IntPtr p);void GetFolder(out IntPtr p);void GetCurrentSelection(out IntPtr p);
   void SetFileName([MarshalAs(UnmanagedType.LPWStr)]string s);void GetFileName(out IntPtr p);
   void SetTitle([MarshalAs(UnmanagedType.LPWStr)]string s);
   void SetOkButtonLabel([MarshalAs(UnmanagedType.LPWStr)]string s);
   void SetFileNameLabel([MarshalAs(UnmanagedType.LPWStr)]string s);
   void GetResult([MarshalAs(UnmanagedType.Interface)]out IShellItem item);
  }
  [ComImport,Guid("43826D1E-E718-42EE-BC55-A1E261C37BFE"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IShellItem{
   void BindToHandler(IntPtr context,ref Guid handler,ref Guid iid,out IntPtr target);
   void GetParent(out IntPtr parent);void GetDisplayName(uint sigdn,out IntPtr name);
  }
  string PickFolder(){
   var dialog=(IFileOpenDialog)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("DC1C5A9C-E88A-4DDE-A5A1-60F82A20AEF7")));
   IShellItem item=null;IntPtr path=IntPtr.Zero;
   try{
    uint options;dialog.GetOptions(out options);dialog.SetOptions(options|0x20|0x40|0x800|0x02000000);
    dialog.SetTitle("Choisis le dossier de ton jeu Series "+serie);dialog.SetOkButtonLabel("Utiliser ce dossier");
    int status=dialog.Show(new WindowInteropHelper(this).Handle);
    if(status==unchecked((int)0x800704C7))return null;
    Marshal.ThrowExceptionForHR(status);
    dialog.GetResult(out item);item.GetDisplayName(0x80058000,out path);
    return Marshal.PtrToStringUni(path);
   }finally{
    if(path!=IntPtr.Zero)Marshal.FreeCoTaskMem(path);
    if(item!=null)Marshal.ReleaseComObject(item);
    Marshal.ReleaseComObject(dialog);
   }
  }
 }
}
