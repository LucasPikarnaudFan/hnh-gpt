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
   var brush=new LinearGradientBrush(pink.Color,alert.Color,0);
   brush.Freeze();return brush;
  }
  static FrameworkElement Skyline42(){
   var sky=new Canvas{Width=600,Height=78,ClipToBounds=true,IsHitTestVisible=false};
   var dusk=new LinearGradientBrush(B("#342058").Color,B("#EF6385").Color,90);
   dusk.GradientStops.Add(new GradientStop(B("#994079").Color,.51));
   sky.Background=dusk;
   var night=B("#201739");
   Action<FrameworkElement,double,double> place=(el,x,y)=>{Canvas.SetLeft(el,x);Canvas.SetTop(el,y);sky.Children.Add(el);};
   Action<double,double,double,double,Brush> rect=(x,y,w,h,fill)=>place(new Rectangle{Width=w,Height=h,Fill=fill},x,y);
   var orb=new Ellipse{Width=82,Height=82,Fill=new LinearGradientBrush(B("#FFF4BB").Color,alert.Color,90)};
   place(orb,420,9);
   for(int i=0;i<5;i++)rect(419,42+i*6,85,1+i*.36,B("#CD5078"));
   var random=new Random(42);
   for(int i=0;i<50;i++){
    double x=random.Next(256,598),y=random.Next(4,44);
    if(x<420||x>502)rect(x,y,1.1,1.1,B("#B3FFE9EE"));
   }
   for(int i=0;i<2;i++){
    for(int x=210;x<602;){
     var w=random.Next(7,22);
     int h=random.Next(6,i==0?40:32);
     if(x>390&&x<503)h/=3;
     int y=66-h;
     Brush ink=i==0?B("#6C3461"):night;
     rect(x,y,w,h,ink);
     if(h>22)rect(x+3,y-4,w-6,5,ink);
     if(i==1)for(int r=y+4;r<65;r+=5)if(random.Next(4)==0)rect(x+2,r,w*.55,1,alert);
     x+=w+1;
    }
   }
   rect(0,66,600,12,night);
   for(int i=0;i<28;i++)rect(random.Next(326,541),random.Next(66,78),random.Next(2,27),1,B("#98F689AE"));
   for(int i=0;i<8;i++)rect(439+i%3*3,67+i*1.35,random.Next(12,37),.9,alert);
   string palm="M21,76 Q26,50 17,18 L20,17 Q30,43 27,76 Z M18,19 Q3,13 0,26 Q9,18 18,19 M18,19 Q4,2 -2,12 Q9,12 18,19 M18,19 Q5,0 13,0 Q17,7 18,19 M18,19 Q19,0 32,4 Q23,8 18,19 M18,19 Q39,2 42,20 Q34,12 18,19 M18,19 Q42,16 37,34 Q30,21 18,19 M18,19 Q12,20 9,38 Q6,20 18,19";
   place(new Path{Fill=night,Data=Geometry.Parse(palm)},536,2);
   place(new Path{Fill=night,Data=Geometry.Parse(palm),RenderTransform=new ScaleTransform(.64,.64)},575,26);
   var fade=new LinearGradientBrush(B("#FF191530").Color,B("#00191530").Color,0);
   fade.GradientStops.Add(new GradientStop(B("#F7191530").Color,.32));
   fade.GradientStops.Add(new GradientStop(B("#00191530").Color,.7));
   rect(0,0,600,78,fade);
   var logo=T("HNH  /  ONLINE",27,Sunset(),true);
   logo.FontFamily=new FontFamily("Segoe UI Black");logo.FontStyle=FontStyles.Italic;
   place(logo,17,7);place(T("DUO     •     Choisis la version de ton ami",14,white,true),18,46);
   if(Motion43.Enabled&&SystemParameters.ClientAreaAnimation){
    var rise=new TranslateTransform();orb.RenderTransform=rise;
    rise.BeginAnimation(TranslateTransform.YProperty,new DoubleAnimation(16,0,TimeSpan.FromMilliseconds(850)){EasingFunction=new QuadraticEase{EasingMode=EasingMode.EaseOut}});
   }
   return new Viewbox{Child=sky,Stretch=Stretch.Uniform,Margin=new Thickness(0,0,0,8)};
  }
  static UIElement KeyHint42(string key,string action,string desc,Brush tone){
   var row=new DockPanel{LastChildFill=true};
   var mark=T(key,15,tone,true);mark.Margin=new Thickness(0);mark.HorizontalAlignment=HorizontalAlignment.Center;mark.VerticalAlignment=VerticalAlignment.Center;
   var cap=new Border{BorderBrush=tone,BorderThickness=new Thickness(1),CornerRadius=new CornerRadius(6),Child=mark,Width=58,Height=30,VerticalAlignment=VerticalAlignment.Center,Margin=new Thickness(0,0,13,0)};
   DockPanel.SetDock(cap,Dock.Left);row.Children.Add(cap);
   var line=new StackPanel();var head=T(action,15,white,true);head.Margin=new Thickness(0,0,0,2);line.Children.Add(head);
   var help=T(desc,13,muted);help.Margin=new Thickness(0);line.Children.Add(help);
   row.Children.Add(line);
   return new Border{Child=row,Background=card,CornerRadius=new CornerRadius(8),Padding=new Thickness(11,7,10,7),Margin=new Thickness(0,0,0,6)};
  }
 }
}
