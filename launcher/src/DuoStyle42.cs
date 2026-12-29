// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Shapes;
using System.Windows.Media.Animation;
namespace Hnh {
 internal sealed partial class DuoWindow {
  static Brush Sunset(){
   var brush=new LinearGradientBrush(Colors.White,B("#DDE5F1").Color,90);
   brush.Freeze();return brush;
  }
  static FrameworkElement Skyline42(){
   var tete=new DockPanel{LastChildFill=true,Margin=new Thickness(0,0,0,12),IsHitTestVisible=false};
   var image=Images.Lire("logo-h-petit.png");
   if(image!=null){
    var logo=new Image{Source=image,Width=46,Height=46,Margin=new Thickness(0,2,14,0),VerticalAlignment=VerticalAlignment.Center};
    RenderOptions.SetBitmapScalingMode(logo,BitmapScalingMode.HighQuality);
    DockPanel.SetDock(logo,Dock.Left);tete.Children.Add(logo);
   }
   var mots=new StackPanel();
   var nom=T(Langue.L("HNH à distance","HNH online"),26,white,true);nom.FontFamily=Ui.Titres;nom.FontWeight=FontWeights.Bold;nom.Margin=new Thickness(0);
   mots.Children.Add(nom);
   var dit=T(Langue.L("À deux, chacun sur son PC. Choisis la version de ton ami.","For two, each on their own PC. Pick your friend’s version."),14,muted);dit.Margin=new Thickness(0,2,0,0);
   mots.Children.Add(dit);tete.Children.Add(mots);
   return tete;
  }
  static UIElement KeyHint42(string key,string action,string desc,Brush tone){
   var row=new DockPanel{LastChildFill=true};
   var mark=T(key,15,tone,true);mark.Margin=new Thickness(0);mark.HorizontalAlignment=HorizontalAlignment.Center;mark.VerticalAlignment=VerticalAlignment.Center;
   var cap=new Border{BorderBrush=tone,BorderThickness=new Thickness(1),CornerRadius=new CornerRadius(9),Child=mark,Width=58,Height=30,VerticalAlignment=VerticalAlignment.Center,Margin=new Thickness(0,0,13,0)};
   DockPanel.SetDock(cap,Dock.Left);row.Children.Add(cap);
   var line=new StackPanel();var head=T(action,15,white,true);head.Margin=new Thickness(0,0,0,2);line.Children.Add(head);
   var help=T(desc,13,muted);help.Margin=new Thickness(0);line.Children.Add(help);
   row.Children.Add(line);
   return new Border{Child=row,Background=card,CornerRadius=new CornerRadius(16),Padding=new Thickness(14,10,14,10),Margin=new Thickness(0,0,0,6)};
  }
 }
}
