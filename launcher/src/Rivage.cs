using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Shapes;

namespace Hnh {
    sealed partial class Decor {
        static Path Forme(Canvas parent,string d,string color,double left=0,double top=0) {
            var geo=Geometry.Parse(d);geo.Freeze();
            var path=new Path { Data=geo,Fill=Uni(color) };
            Canvas.SetLeft(path,left); Canvas.SetTop(path,top);
            parent.Children.Add(path);return path;
        }
        static Rectangle Bloc(Canvas c,double x,double y,double w,double h,Brush ink) {
            var r=new Rectangle{Width=w,Height=h,Fill=ink};
            Canvas.SetLeft(r,x);Canvas.SetTop(r,y);c.Children.Add(r);return r;
        }
        // Un hôtel Art déco sur le quai. Toutes les lumières d'une façade partagent une horloge.
        void Quai(Canvas quai,Random rng) {
            Brush wall=Uni("#321346"),edge=Uni("#FF8E9E"),aqua=Uni("#8BF6F5");
            var face=Degrade(new Point(0,0),new Point(1,0),false,0.0,"#66205E",0.48,"#512059",0.51,"#351449",1.0,"#221034");
            Bloc(quai,0,-38,130,38,wall);
            for(int j=0;j<3;j++) {
                double x=12+j*32,h=new[]{69,97,76}[j];
                Bloc(quai,x-4,-h+8,40,h-8,face);
                Bloc(quai,x,-h,32,h,face);
                Bloc(quai,x+4,-h-4,24,5,wall);
                Bloc(quai,x+4,-h-4,23,1.3,edge);
                for(int i=0;i<3;i++)Bloc(quai,x+2,-h+2+3*i,28,1,i==0?aqua:edge);
                for(int k=0;k<4;k++)for(int l=0;l<(int)(h-14)/6;l++){
                    Bloc(quai,x+4+6.6*k,-h+14+6*l,4,2.1,Uni(rng.NextDouble()<0.48?"#E8FFA089":"#7C3A78"));
                }
                Bloc(quai,x,-h+10,1.5,h-10,aqua);
            }
            Bloc(quai,59,-128,1,29,wall);
            var beacon=Bloc(quai,58,-129,3,3,Uni("#FF5A80"));
            Bouge(beacon,"opacite",1,.15,.9);
            for(int j=0;j<4;j++) {
                Bloc(quai,-15,-24+6*j,139,6,wall);
                Bloc(quai,-15,-24+6*j,139,1.3,j==0?aqua:edge);
            }
            for(int k=0;k<30;k++){
                var reflection=Bloc(quai,rng.Next(-5,113),2+rng.Next(1,40),rng.Next(3,17),1,k%3==0?aqua:edge);
                reflection.Opacity=.32;
            }
        }
        void Littoral(double nav) {
            var bay=new Grid{Margin=new Thickness(nav,0,0,0),Height=Horizon+105,ClipToBounds=true,VerticalAlignment=VerticalAlignment.Top};
            var hotel=new Canvas{Width=0,Height=0,VerticalAlignment=VerticalAlignment.Top,HorizontalAlignment=HorizontalAlignment.Right,Margin=new Thickness(0,Horizon,164,0)};
            Quai(hotel,new Random(42));bay.Children.Add(hotel);
            var oiseaux=new Canvas {Width=0,Height=0,HorizontalAlignment=HorizontalAlignment.Center,VerticalAlignment=VerticalAlignment.Top,Margin=new Thickness(0,82,0,0),RenderTransform=new TranslateTransform()};
            for(int k=0;k<6;k++){
                var o=Forme(oiseaux,"M0,1 Q6,-2 10,4 Q15,-1 21,1 Q14,1 10,6 Q6,1 0,1Z","#4A184F",k*18,k<3?-k*9:4*k-23);
                o.RenderTransform=new ScaleTransform(.58+(k%3)*.18,.74);
            }
            bay.Children.Add(oiseaux);Bouge(oiseaux,"x",-36,15,12);
            var navire=new Canvas{Width=100,Height=30,VerticalAlignment=VerticalAlignment.Top,HorizontalAlignment=HorizontalAlignment.Left,Margin=new Thickness(0,Horizon+23,0,0),RenderTransform=new TranslateTransform()};
            Forme(navire,"M-102,23 L23,17 57,20 32,22 Z M-55,26 L4,22 26,23 Z","#BCFFF2CE");
            Forme(navire,"M7,11 L45,12 88,6 Q80,15 66,19 L13,19 Z M23,12 L35,3 53,3 65,11 Z","#211234");
            Forme(navire,"M34,5 L50,5 57,10 30,10Z M9,12 L48,12 81,8 75,11 12,15 Z","#FFB3A2");
            Forme(navire,"M16,16 L68,14 63,16 22,17Z M33,3 L52,3 51,4 31,4Z","#8CF8FB");
            Forme(navire,"M0,21 L67,21 53,23 24,23 Z M15,26 L49,25 38,27Z","#59351C46");
            bay.Children.Add(navire);Bouge(navire,"traversee",-148,1970,29);
            var avion=new Canvas{Width=55,Height=18,VerticalAlignment=VerticalAlignment.Top,HorizontalAlignment=HorizontalAlignment.Left,Margin=new Thickness(0,43,0,0),RenderTransform=new TranslateTransform()};
            Forme(avion,"M0,6 L-143,5 -260,8 -90,7 1,8Z","#61FFDBF5");
            Forme(avion,"M0,1 L4,1 11,6 23,6 13,-3 17,-3 32,6 42,6 Q54,9 41,10 L29,10 13,19 10,19 20,10 4,9 Z","#F9C4D1");
            bay.Children.Add(avion); Bouge(avion,"traversee",-115,2010,55);
            for(int j=0;j<3;j++){
                var ripples=new Canvas{Height=0,Width=0,HorizontalAlignment=HorizontalAlignment.Center,VerticalAlignment=VerticalAlignment.Top,Margin=new Thickness(0,Horizon+4,0,0),RenderTransform=new TranslateTransform()};
                var rnd=new Random(3113+j);
                for(int i=0;i<32;i++)Bloc(ripples,rnd.Next(-120,610),rnd.Next(0,63),rnd.Next(7,50),1,Uni(j==0?"#98FFCD87":"#78FFACDB"));
                bay.Children.Add(ripples);Bouge(ripples,"x",-10-j*3,11+j*5,2.2+j);Bouge(ripples,"opacite",.28,.88,1.3+j);
            }
            Children.Add(bay);
        }
    }
}