using System;
using System.IO;
using System.Globalization;
using System.Linq;
using System.Collections.Generic;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Shapes;
using Path=System.IO.Path;

namespace Hnh {
    sealed partial class VuePrincipale {
        [System.Runtime.InteropServices.DllImport("user32.dll")]
        static extern int GetSystemMetrics(int index);
        FrameworkElement EcranGpt(IniVodka ini,bool idle) {
            var current=ini.Image();
            if(GetSystemMetrics(0)!=1920||GetSystemMetrics(1)!=1080||current==null||
                (current.Cle!="1440" && current.Cle!="1080q"))return null;
            bool hd=current.Cle=="1080q";
            var change=Ui.Bouton(hd?"Revenir au 1440p":"Passer en 1080p",()=>Agir(()=>ChoisirImageVodka(hd?"1440":"1080q")),null,idle);
            change.Margin=new Thickness(10,0,0,0);
            var card=Ui.Carte(Split(Ui.Pile(LabelGpt(hd?"Sortie adaptée à l’écran":"Écran Full HD   /   Sortie 1440p",14,"Cyan"),
                Ui.Txt(hd?"DLSS Qualité en 1080p. Le 1440p peut affiner les détails.":"Le 1080p en DLSS Qualité peut alléger le GPU avec une image plus douce.",13.5,"Doux").Marge(0,3,0,0)),change));
            card.Padding=new Thickness(22,13,22,13);return card;
        }
        static SolidColorBrush Ink(string hex) {
            var c=new SolidColorBrush((Color)ColorConverter.ConvertFromString(hex)); c.Freeze(); return c;
        }
        static TextBlock LabelGpt(string text,double size=11.5,string color="Doux") {
            var t=Ui.Txt(text,size,color,true);
            t.FontFamily=new FontFamily("Segoe UI Semibold, Segoe UI");t.FontWeight=FontWeights.Normal;
            return t;
        }
        static Grid Split(FrameworkElement left,FrameworkElement right) {
            var g=new Grid(); g.ColumnDefinitions.Add(new ColumnDefinition());g.ColumnDefinitions.Add(new ColumnDefinition{Width=GridLength.Auto});
            left.VerticalAlignment=VerticalAlignment.Center; right.VerticalAlignment=VerticalAlignment.Center;
            g.Children.Add(left); Grid.SetColumn(right,1); g.Children.Add(right);return g;
        }
        static FrameworkElement GptLogo() {
            var block=new StackPanel {Orientation=Orientation.Horizontal};
            var icon=new Canvas{Width=45,Height=44,Margin=new Thickness(0,0,11,0)};
            icon.Children.Add(new Ellipse{Width=42,Height=42,Fill=new LinearGradientBrush(Color.FromRgb(255,209,111),Color.FromRgb(255,57,156),90)});
            foreach(double y in new[]{24,29,34,39}){var stripe=new Rectangle{Width=44,Height=(y-19)*.14,Fill=Ink("#100D24")};Canvas.SetTop(stripe,y);icon.Children.Add(stripe);}
            icon.Children.Add(new System.Windows.Shapes.Path{Data=Geometry.Parse("M7,40 Q16,24 26,15 Q21,17 15,21 Q16,14 25,14 Q19,10 12,13 Q18,6 27,13 Q25,5 19,4 Q26,2 29,12 Q32,5 39,6 Q33,8 31,13 Q39,10 44,18 Q38,14 31,15 Q38,17 35,25 Q32,17 29,16 Q16,28 13,42Z"),Fill=Ink("#100D24")});
            block.Children.Add(icon);
            var mark=Ui.Etroit("HNH GPT",30,"Texte",true); mark.FontStyle=FontStyles.Italic;
            block.Children.Add(Ui.Pile(mark,LabelGpt("LAUNCHER    /    "+Appli.VersionTexte,10.5,"Accent").Marge(2,-3,0,0)));
            return block;
        }
        Button effetBouton;
        FrameworkElement AnimationsBouton() {
            var path=Path.Combine(Gpt.Root,"animations.txt");
            try {Ambiance.AnimationLocale=!File.Exists(path)||File.ReadAllText(path).Trim()!="0";}catch{}
            Motion43.Enabled=Ambiance.AnimationLocale;
            effetBouton=Ui.Bouton("",()=>{
                bool next=!Ambiance.AnimationLocale;
                Gpt.Atomic(path,System.Text.Encoding.ASCII.GetBytes(next?"1":"0"));
                Motion43.Enabled=next;Ambiance.AnimationLocale=next;Ambiance.Evaluer();LibelleEffet();
            });
            effetBouton.HorizontalAlignment=HorizontalAlignment.Stretch;
            effetBouton.Margin=new Thickness(15,8,15,12);effetBouton.Padding=new Thickness(10,6,10,7);
            effetBouton.ToolTip="Les animations s’arrêtent quand la fenêtre passe en arrière-plan ou quand tu joues.";
            LibelleEffet(); return effetBouton;
        }
        void LibelleEffet() {effetBouton.Content=Ambiance.AnimationLocale?"Ⅱ    Réduire les animations":"▷    Activer les animations";}
        void SurvolGpt(FrameworkElement e,double amplitude,bool vertical=false) {
            var tr=new TranslateTransform();e.RenderTransform=tr;
            Action<double> go=to=>{
                var dp=vertical?TranslateTransform.YProperty:TranslateTransform.XProperty;
                if(!Ambiance.Ponctuelles){tr.BeginAnimation(dp,null);tr.SetValue(dp,0.0);return;}
                var anim=new DoubleAnimation(to,TimeSpan.FromMilliseconds(165)){EasingFunction=new QuadraticEase{EasingMode=EasingMode.EaseOut}};
                Timeline.SetDesiredFrameRate(anim,30);tr.BeginAnimation(dp,anim);
            };
            e.MouseEnter+=(s,a)=>go(amplitude);e.MouseLeave+=(s,a)=>go(0);
            e.GotKeyboardFocus+=(s,a)=>go(amplitude);e.LostKeyboardFocus+=(s,a)=>go(0);
        }
        FrameworkElement HeroGpt(bool enabled,bool playing) {
            bool versions=EnEssai || CommunR4.Offered || CommunR3.Offered || Commun43.Offered || Commun42.Offered || ProfilRC3.Offered || MoteurTest.AnyAvailable;
            var g=new Grid{MinHeight=versions?336:288,Margin=new Thickness(-30,0,-30,0)};
            var mask=new LinearGradientBrush{StartPoint=new Point(0,.5),EndPoint=new Point(1,.5)};
            mask.GradientStops.Add(new GradientStop(Color.FromArgb(229,15,9,36),0));
            mask.GradientStops.Add(new GradientStop(Color.FromArgb(154,18,8,44),.23));
            mask.GradientStops.Add(new GradientStop(Color.FromArgb(0,32,12,56),.59));
            g.Background=mask;
            g.Children.Add(new Border{Background=new LinearGradientBrush(Color.FromArgb(0,15,11,35),Color.FromRgb(15,11,35),90),Height=72,VerticalAlignment=VerticalAlignment.Bottom,IsHitTestVisible=false});
            var group=new StackPanel{Margin=new Thickness(35,28,12,0),HorizontalAlignment=HorizontalAlignment.Left};
            var tag=new StackPanel{Orientation=Orientation.Horizontal};
            tag.Children.Add(new Ellipse {Width=7,Height=7,Fill=Ui.B(enabled?"Bon":"Alerte"),Margin=new Thickness(1,1,9,0)});
            tag.Children.Add(LabelGpt((playing?"PARTIE EN COURS":enabled?"PRÊT À JOUER":E.Charge?"VÉRIFICATION":"CHARGEMENT")+"      /      "+Gpt.ProfileName.ToUpperInvariant(),11.5,"Texte"));
            bool libre=!playing && !E.Occupe && !E.JeuLance && E.Charge;
            if(C21.Private)group.Children.Add(tag);
            else {
                tag.Margin=new Thickness(0,0,18,0);tag.VerticalAlignment=VerticalAlignment.Center;
                group.Children.Add(Ui.RangeeCentree(tag,ChoixConsole(false,libre),ChoixConsole(true,libre),BoutonOnline(libre)));
            }
            var heading=new StackPanel{HorizontalAlignment=HorizontalAlignment.Left,Margin=new Thickness(8,10,0,17),RenderTransform=new SkewTransform(-10,0)};
            var one=Ui.Etroit("RETOUR",61,"Texte",true);
            var two=Ui.Etroit("EN VILLE",61,"Neon",true);two.Margin=new Thickness(0,-16,0,0);
            one.LineHeight=two.LineHeight=68;
            one.Foreground=Ink("#FFFAF1");
            heading.Children.Add(one);heading.Children.Add(two);
            group.Children.Add(heading);
            if(versions)group.Children.Add(ChoixMoteur(libre));
            if(EnEssai && (MoteurTest.Pc43(selection) || selection==MoteurTest.V1942)){
                string choice=selection==MoteurTest.V1943R4?"r4":selection==MoteurTest.V1943R3?CommunR3.Plan:selection==MoteurTest.V1943?Commun43.Plan:Commun42.Plan;
                group.Children.Add(LabelGpt("SOLO   /   "+(choice=="r4"?"Réglages légers":choice=="auto"?"Adaptatif":choice=="latency"?"Latence":"Fixe 1.9.41")+
                    "    ·    "+(MoteurTest.Vulkan1918(profil191)?"Vulkan hybride +":"DirectX 12")+"    ·    "+Gpt.ProfileName,13,"Cyan").Marge(0,0,0,8));
            }
            if(EnEssai&&selection==MoteurTest.V1943R3){
                var resume=LabelGpt(RepriseR3.Texte(C1927.Platform,"solo"),13,"Texte");resume.TextWrapping=TextWrapping.Wrap;
                var save=LabelGpt(RepriseR3.Destination(C1927.Platform,false),12,"Doux");save.TextWrapping=TextWrapping.Wrap;
                group.Children.Add(resume);group.Children.Add(save.Marge(0,2,0,10));
            }else if(libre && EnEssai && selection.Dual && ProfilSansPartie(selection.Root))
                group.Children.Add(LabelGpt("NOUVELLE PARTIE   /   Aucune sauvegarde sur ce profil "+Gpt.ProfileName,13,"Alerte").Marge(0,0,0,9));
            var cta=Ui.BoutonJouer(playing?"PARTIE EN COURS":EnEssai?LibellePartie():Gpt.Trial!="off"?"LANCER L’ESSAI":C1927.Small?"JOUER  •  SERIES S":"CONTINUER MA PARTIE",()=>Agir(()=>ContinuerPartie()),enabled,haloJouer);
            SurvolGpt(cta,-3,true);group.Children.Add(cta);
            if(apparition){Ambiance.Entree(one,-18,0,270);Ambiance.Entree(two,-25,0,330,38);Ambiance.Entree(cta,0,10,300,75);}
            g.Children.Add(group);
            return g;
        }
        static FrameworkElement MetricGpt(string name,string value,string color="Texte",int size=25) {
            var label=LabelGpt(name,12);
            var number=Ui.Etroit(value,size,color,true);number.Margin=new Thickness(0,4,0,0);
            return Ui.Pile(label,number);
        }
        static FrameworkElement LineGpt(double alpha=.17) {
            return new Border{Height=1,Opacity=alpha,Background=Ui.B("Doux"),Margin=new Thickness(0,10,0,11)};
        }
        static Grid GraphGpt(string path) {
            var panel=new Grid{Height=63,ClipToBounds=true,Margin=new Thickness(0,9,0,3)};
            if(!File.Exists(path)||new FileInfo(path).Length>128000)return null;
            var rows=new List<double>();
            foreach(string l in File.ReadLines(path).Take(1200)) {
                double d;
                if(double.TryParse(l,NumberStyles.Float,CultureInfo.InvariantCulture,out d)&&d>=0&&d<=1000)rows.Add(d);
            }
            if(rows.Count<2)return null;
            var max=Math.Max(60,rows.Max());var min=Math.Max(0,rows.Min()-4);
            var area=new StreamGeometry();var line=new StreamGeometry();
            using(var bg=area.Open())using(var fg=line.Open()){
                bg.BeginFigure(new Point(0,60),true,true);
                for(int i=0;i<rows.Count;i++){
                    var p=new Point(800.0*i/(rows.Count-1),3+50*(max-rows[i])/Math.Max(1,max-min));
                    if(i==0)fg.BeginFigure(p,false,false);else fg.LineTo(p,true,false);
                    bg.LineTo(p,true,false);
                }
                bg.LineTo(new Point(800,60),false,false);
            }
            area.Freeze();line.Freeze();
            var plot=new Canvas{Width=800,Height=63};
            for(int i=0;i<3;i++){var guide=new Rectangle{Width=800,Height=.8,Fill=Ink("#27AFA6CE")};Canvas.SetTop(guide,3+24*i);plot.Children.Add(guide);}
            var fill=new LinearGradientBrush(Color.FromArgb(85,250,101,171),Color.FromArgb(0,223,85,157),90);
            plot.Children.Add(new System.Windows.Shapes.Path{Data=area,Fill=fill});
            plot.Children.Add(new System.Windows.Shapes.Path{Data=line,Stroke=Ui.B("Neon"),StrokeThickness=2,StrokeLineJoin=PenLineJoin.Round});
            panel.Children.Add(new Viewbox{Child=plot,Stretch=Stretch.Fill});
            System.Windows.Automation.AutomationProperties.SetName(panel,"Cadence de la partie, entre "+rows.Min().ToString("F1",Texte.Fr)+" et "+rows.Max().ToString("F1",Texte.Fr)+" FPS par intervalle.");
            var cursor=new Border{Width=1,Background=Ui.B("Cyan"),HorizontalAlignment=HorizontalAlignment.Left,Visibility=Visibility.Hidden,IsHitTestVisible=false};
            var tip=new Border{Background=Ink("#FF100D24"),CornerRadius=new CornerRadius(5),Padding=new Thickness(8,3,8,4),Visibility=Visibility.Hidden,HorizontalAlignment=HorizontalAlignment.Left,VerticalAlignment=VerticalAlignment.Top,IsHitTestVisible=false};
            var readout=LabelGpt("",12,"Texte");tip.Child=readout;panel.Children.Add(cursor);panel.Children.Add(tip);
            panel.Background=Brushes.Transparent;panel.ToolTip=null;
            panel.MouseMove+=(sender,args)=>{
                double w=Math.Max(1,panel.ActualWidth),x=Math.Max(0,Math.Min(w,args.GetPosition(panel).X));
                int index=(int)Math.Round((rows.Count-1)*x/w);
                cursor.Visibility=tip.Visibility=Visibility.Visible;
                cursor.Margin=new Thickness(x,0,0,0);
                tip.Margin=new Thickness(x>w-125?Math.Max(0,x-105):x+8,2,0,0);
                readout.Text=rows[index].ToString("F1",Texte.Fr)+" FPS";
            };
            panel.MouseLeave+=(s,e)=>cursor.Visibility=tip.Visibility=Visibility.Hidden;
            return panel;
        }
        FrameworkElement StatistiquesGpt() {
            if(EnEssai)return ResultatEssai(true);
            var b=Gpt.Read(Path.Combine(BilanPath,"bilan.ini"));var m=Gpt.Read(Path.Combine(BilanPath,"session.ini"));
            if(!b.ContainsKey("fps")||Val(m,"code","")!="0")return CarteGptBilan();
            string bas=(Val(b,"bas_sorte")=="borne"?"≥ ":"")+Gpt.Metric(b,"bas");
            var open=Ui.Bouton("Voir les performances   ›",()=>Aller(2));open.Margin=new Thickness(0);
            string mode=Val(m,"essai","off");
            var title=Split(Ui.Pile(Ui.Section(mode=="off"?"Dernière partie":"Essai    /    "+Gpt.TrialTitle(mode)).Marge(0,0,0,0),LabelGpt(Val(m,"date")+"    /    "+Gpt.Metric(b,"minutes"," min en jeu"),12)),open);
            var values=new UniformGrid{Rows=1,Columns=4,Margin=new Thickness(0,11,0,0)};
            values.Children.Add(MetricGpt("FPS réels",Gpt.Metric(b,"fps"),"Neon",32));
            values.Children.Add(MetricGpt("1 % bas",bas,"Texte",32));
            values.Children.Add(MetricGpt(Val(b,"origine_latence","")=="simulation"?"Simulation → GPU":Val(b,"origine_latence","")=="mixte"?"Latence mixte":"Latence",Gpt.Metric(b,"latence_ms"," ms"),"Texte",32));
            values.Children.Add(MetricGpt("Gels > 100 ms",Gpt.Metric(b,"gels100","",1,0),"Texte",32));
            var plot=GraphGpt(Path.Combine(BilanPath,"cadence.txt"));
            if(apparition && plot!=null)Ambiance.Entree(plot,0,9,340,130);
            return Ui.Carte(title,values,plot);
        }
        FrameworkElement PanneauGpt(IniVodka ini,PaquetVodka p) {
            bool usine=File.Exists(Path.Combine(p.Dossier,"lot2-original"));
            string position=usine||(!Gpt.LabPresent && Gpt.OverlayHash()=="")||Gpt.Y=="0"?"Origine":"+"+Gpt.Y+" %";
            var settings=Ui.Bouton("Réglages   ›",()=>Aller(5));settings.Margin=new Thickness(12,0,0,0);
            var grid=new UniformGrid{Columns=3,Rows=1};
            var current=ini.Image();
            var engine=ini.Valeur("upscaler")??"default";
            var mode=CatalogueGpt.All.First(o=>o.Key=="upscaler_mode").Label(ini.Valeur("upscaler_mode"));
            var image=current!=null?current.Nom:engine=="off"?"TAAU du jeu":engine=="default"?"Par défaut":
                engine.ToUpperInvariant()+" "+(mode=="Natif / DLAA"?"Natif":mode);
            image=image.Replace("1080p · ","");
            if(ini.Valeur("upscaler")=="dlss" && !image.ToUpperInvariant().Contains("DL"))image="DLSS "+image;
            grid.Children.Add(MetricGpt("Image  /  "+(ini.Valeur("resolution")??"Auto").Replace("x"," × "),image,"Texte",20));
            bool direct=!Gpt.Gen(ini)&&Gpt.Detail(p,"f10")=="direct";
            string fg=!Gpt.Gen(ini)&&Gpt.MaxGeneration(p,"dlss")>=2?
                (direct?"DLSS-G avant de jouer":"DLSS-G prêt dans F10"):"Génération";
            grid.Children.Add(MetricGpt(fg,Gpt.Fg(ini),"Texte",20));
            grid.Children.Add(MetricGpt("Compteur FPS",position,"Cyan",20));
            bool calcul=Gpt.Calcul(p)!="off" && Gpt.UseGpt(p) && Gpt.Trial=="off";
            bool doubleDlss=ini.Valeur("frame_generator")=="dlss"&&ini.Valeur("frame_generation")=="2x";
            bool pret=!direct&&!Gpt.Gen(ini)&&ini.Valeur("frame_generator")=="dlss"&&
                (ini.Valeur("reflex")=="on"||ini.Valeur("reflex")=="boost")&&Gpt.MaxGeneration(p,"dlss")>=2;
            var card=Ui.Carte(Split(grid,settings),calcul?Ui.Note(doubleDlss?"Prochaine partie   ·   Calcul parallèle, DLSS-G ×2 et Reflex. La génération reste réglable dans F10.":pret?"Prochaine partie   ·   Calcul parallèle et présentation décalée. Active le ×2 dans F10 à tout moment.":direct?"Prochaine partie   ·   Calcul parallèle avec retour automatique au profil habituel si le gain est insuffisant.":"Calcul parallèle en attente. Choisis DLSS-G ×2 ou coupe la génération en mode Sur demande."):null);card.Padding=new Thickness(22,16,22,16);
            return card;
        }
    }
}
