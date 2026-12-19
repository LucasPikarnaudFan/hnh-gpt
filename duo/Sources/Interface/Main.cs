// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Windows;
using System.Reflection;
[assembly: AssemblyVersion("1.9.35.0")]
[assembly: System.Runtime.Versioning.TargetFramework(".NETFramework,Version=v4.8")]
namespace Hnh {
 static class Program {
  [STAThread] static int Main(string[] args){
   var root=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile),"Documents","Codex","HNH-GPT-local");
   var other=Environment.GetEnvironmentVariable("HNH_DUO_INSTALL");
   if(!String.IsNullOrWhiteSpace(other)&&System.Text.RegularExpressions.Regex.IsMatch(other,@"\A[A-Za-z]:[\\/]")&&Directory.Exists(other))
    root=Path.GetFullPath(other);
   var dir=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"online",DuoFiles.Package);
   if(args.Length==1&&args[0]=="--controle")return DuoFiles.Check(dir,false,root)==null?0:1;
   var app=new Application{ShutdownMode=ShutdownMode.OnMainWindowClose};
   return app.Run(new DuoWindow(dir,DuoFiles.Node,root,(game,serie)=>DuoFiles.Check(dir,game,root,serie),true));
  }
 }
}
