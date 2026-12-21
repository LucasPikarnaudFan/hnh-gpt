// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;

namespace Hnh {
    sealed partial class VuePrincipale {
        // Original vector artwork in logical pixels. One immutable drawing per
        // process. No image download, shader effect, texture animation or timer.
        static readonly Lazy<DrawingImage> Voiture43=new Lazy<DrawingImage>(Dessiner43);
        static DrawingImage Dessiner43(){
            var art=new DrawingGroup();
            var ink=Ink("#110D25");
            Func<string,string,double,Brush> mix=(a,b,t)=>new LinearGradientBrush(
                (Color)ColorConverter.ConvertFromString(a),(Color)ColorConverter.ConvertFromString(b),t);
            using(var g=art.Open()){
                Action<Brush,string> shape=(c,d)=>g.DrawGeometry(c,null,Geometry.Parse(d));
                Action<string,double,string> edge=(c,z,d)=>g.DrawGeometry(null,new Pen(Ink(c),z),Geometry.Parse(d));
                g.DrawRectangle(Brushes.Transparent,null,new Rect(0,0,410,124));
                g.DrawEllipse(Ink("#73100920"),null,new Point(218,105),188,10);
                g.DrawEllipse(Ink("#70EE447F"),null,new Point(211,106),133,2);
                // Low two-door silhouette with a glass roof and a reflected horizon.
                shape(ink,"M23,81 L30,65 50,57 117,45 158,18 184,13 252,14 301,39 365,41 387,49 393,81 372,92 327,99 281,100 102,99 42,95 23,89 Z");
                shape(mix("#FFDC9B","#EC4276",85),"M29,73 L34,65 55,57 120,46 Q146,21 175,16 Q198,12 250,16 L303,41 369,42 389,53 364,71 282,81 128,85 56,80Z");
                shape(mix("#FD527A","#662661",94),"M34,72 L127,63 281,57 339,46 348,59 381,64 374,82 302,89 127,94 47,89Z");
                shape(mix("#642B62","#211334",75),"M119,48 Q153,19 178,19 L244,19 290,41 263,46 171,48 Z");
                shape(Ink("#331F49"),"M121,47 Q151,22 177,20 L164,45Z");
                shape(Ink("#17142A"),"M176,45 L187,20 233,20 250,42Z");
                shape(mix("#F97779","#774585",74),"M191,21 226,21 246,40 209,34 178,40Z");
                shape(Ink("#21112F"),"M245,20 282,40 261,40Z");
                edge("#FFE2AF",2,"M39,64 Q81,51 121,49 L191,47 279,44 336,41");
                edge("#FF9F88",1.3,"M40,70 L122,63 232,57 275,55 323,47");
                shape(Ink("#4B1D48"),"M133,74 Q223,71 286,53 L262,73 254,84 134,88Z");
                shape(Ink("#241330"),"M45,84 125,89 286,84 362,76 378,83 334,94 115,98 49,92Z");
                shape(Ink("#AF3169"),"M153,49 155,43 166,41 173,48 162,50Z");
                edge("#461638",1.4,"M162,51 157,58 160,82 230,81 248,68 254,46 M231,52 241,51");
                edge("#FF6E94",1.3,"M139,93 280,88 M344,91 377,83");
                shape(Ink("#221229"),"M298,41 312,33 382,31 385,35 350,38 352,44 341,44 337,38 307,41Z");
                shape(Ink("#FF2A72"),"M349,50 388,49 389,58 357,60Z");
                edge("#FFE5B8",2,"M352,54 382,53 M40,66 66,61 57,69 33,72");
                shape(Ink("#FFF2BE"),"M39,66 62,62 55,67 33,71Z");
                edge("#FFF8CE",1.1,"M3,73 L61,69 M25,77 56,74");
                edge("#FF4A79",1.2,"M364,55 408,53");
                foreach(double x in new[]{96.0,310.0}){
                    var at=new Point(x,85);
                    g.DrawEllipse(ink,new Pen(Ink("#F67D85"),1.8),new Point(x,83),30,29);
                    g.DrawEllipse(Ink("#0D0E20"),new Pen(Ink("#603258"),1.4),at,25,25);
                    g.DrawEllipse(mix("#FAA390","#482445",90),null,at,19.5,19.5);
                    g.DrawEllipse(Ink("#241635"),null,at,17.4,17.4);
                    for(int i=0;i<10;i++){
                        double a=i*Math.PI/5;
                        g.DrawLine(new Pen(Ink("#A36080"),1.8),
                            new Point(x+4*Math.Cos(a),85+4*Math.Sin(a)),
                            new Point(x+16.8*Math.Cos(a+.21),85+16.8*Math.Sin(a+.21)));
                    }
                    g.DrawEllipse(Ink("#24152E"),new Pen(Ink("#FFD798"),1),at,4,4);
                }
            }
            art.Freeze();var image=new DrawingImage(art);image.Freeze();return image;
        }
        FrameworkElement Illustration43(){
            var car=new Image{Source=Voiture43.Value,Stretch=Stretch.Uniform,MaxWidth=405,
                MaxHeight=124,HorizontalAlignment=HorizontalAlignment.Right,
                VerticalAlignment=VerticalAlignment.Bottom,Margin=new Thickness(455,0,12,12),IsHitTestVisible=false};
            if(apparition)Ambiance.Entree(car,26,0,380,35);
            return car;
        }
    }
}
