// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Automation;
using System.Collections.Generic;
using System.Text;
using System.Threading;
using System.Globalization;
namespace Hnh {
    // All values originate in the shared HNH graphics catalogue. The two
    // endpoints never exchange graphics settings. The wire code below goes
    // only to a child on this machine, and contains numeric indices alone.
    static class Visuel42 {
        const string Managed="resolution frame_rate upscaler frame_generation frame_generator frame_warp texture_detail desired_fps";
        internal static readonly OptionGpt[] Items=CatalogueGpt.All.Where(x=>!Managed.Split(' ').Contains(x.Key)).ToArray();
        static readonly string[] Names={"Mes réglages","PS5 Pro · Netteté","PS5 Pro · Netteté et ombres RT","Personnalisé"};
        internal static Dictionary<string,string> Pro(string serie,bool rt){
            var v=new Dictionary<string,string>{
                {"upscaler_mode","quality"},{"upscaler_sharpener","rcas"},{"upscaler_sharpening","0.5"},
                {"motion_blur","off"},{"vignette","off"},{"dark_edges","off"}
            };
            if(rt){
                v.Add("rt_directional_shadows",serie=="X"?"high":"medium");
                v.Add("rt_local_shadows",serie=="X"?"high":"medium");
                v.Add("rt_dynamic_shadows","on");
                v.Add("rt_lod_light_shadows",serie=="X"?"on":"off");
            }
            return v;
        }
        internal static string Encode(Dictionary<string,string> v){
            var result=new List<string>();
            for(int i=0;i<Items.Length;i++){
                string value;
                if(!v.TryGetValue(Items[i].Key,out value))continue;
                int j=Array.IndexOf(Items[i].Values,value);
                if(j<0)throw new IOException("Option graphique incorrecte.");
                result.Add(i.ToString(CultureInfo.InvariantCulture)+"."+j.ToString(CultureInfo.InvariantCulture));
            }
            if(result.Count!=v.Count)throw new IOException("Option graphique inconnue.");
            return "v1"+String.Concat(result.Select(x=>"-"+x));
        }
        static Dictionary<string,string> Decode(string raw){
            var v=new Dictionary<string,string>();
            if(String.IsNullOrEmpty(raw)||raw.Length>1024)throw new IOException("Profil graphique illisible.");
            foreach(var pair in raw.Split('-').Skip(1)){
                var a=pair.Split('.');
                int i,j;
                if(a.Length!=2||!int.TryParse(a[0],out i)||!int.TryParse(a[1],out j)||i<0||j<0||i>=Items.Length||j>=Items[i].Values.Length||v.ContainsKey(Items[i].Key))
                    throw new IOException("Profil graphique incorrect.");
                v.Add(Items[i].Key,Items[i].Values[j]);
            }
            if(Encode(v)!=raw)throw new IOException("Format graphique incompatible.");
            return v;
        }
        static string Config(string serie,string home){return Path.Combine(DuoSetup.Profile(home,serie),"graphismes-42.txt");}
        internal static string Valeur(string serie,string home){
            string file=Config(serie,home);
            if(!File.Exists(file))return "v1";
            try{
                Gpt.Plain(home);Gpt.Plain(Path.GetDirectoryName(file));Gpt.Plain(file);
                if(new FileInfo(file).Length<=1024)return Encode(Decode(File.ReadAllText(file)));
            }catch(IOException){}catch(UnauthorizedAccessException){}
            return "v1";
        }
        internal static ComboBox Choisir(string serie,string home){
            var c=new ComboBox{ItemsSource=Langue.Liste(Names),MinHeight=33,FontSize=15,VerticalContentAlignment=VerticalAlignment.Center,
                Margin=new Thickness(0,4,0,6),Foreground=Brushes.Black,Padding=new Thickness(9,4,8,4)};
            AutomationProperties.SetName(c,"Style graphique local");
            string code=Valeur(serie,home);
            c.Tag=Decode(code);
            c.SelectedIndex=code=="v1"?0:code==Encode(Pro(serie,false))?1:code==Encode(Pro(serie,true))?2:3;
            return c;
        }
        static Dictionary<string,string> Draft(ComboBox c,string serie){
            if(c.SelectedIndex==0)return new Dictionary<string,string>();
            if(c.SelectedIndex==1||c.SelectedIndex==2)return Pro(serie,c.SelectedIndex==2);
            return new Dictionary<string,string>((Dictionary<string,string>)c.Tag);
        }
        internal static void Enregistrer(ComboBox c,string serie,string home){
            string code=Encode(Draft(c,serie)),file=Config(serie,home);
            Gpt.MakeFolder(Path.GetDirectoryName(file));
            if(File.Exists(file))Gpt.Plain(file);
            Gpt.Atomic(file,Encoding.ASCII.GetBytes(code));
            if(Valeur(serie,home)!=code)throw new IOException("Graphismes non enregistrés.");
        }
        internal static void Editer(ComboBox c,string serie){
            var options=Draft(c,serie);
            if(Edit(Window.GetWindow(c),serie,options,true)){c.Tag=options;c.SelectedIndex=options.Count>0?3:0;}
        }
        static Brush Tone(string hex){return (Brush)new BrushConverter().ConvertFromString(hex);}
        static TextBlock Text(string text,string tone,double size=14){
            return new TextBlock{Text=text,Foreground=Tone(tone),FontSize=size,TextWrapping=TextWrapping.Wrap,VerticalAlignment=VerticalAlignment.Center,Margin=new Thickness(0,4,8,4)};
        }
        static Button Click(string title,Action cmd,bool bright=false){
            var button=new Button{Content=title,Margin=new Thickness(0,4,8,4)};
            if(bright)button.Style=Ui.S("Principal");
            button.Click+=(s,e)=>cmd();return button;
        }
        static bool Edit(Window owner,string serie,Dictionary<string,string> values,bool online){
            var win=new Window{Resources=Ui.Theme,Title="HNH   /   Graphismes",Width=Math.Min(870,SystemParameters.WorkArea.Width),Height=Math.Min(735,SystemParameters.WorkArea.Height),
                MinWidth=560,MinHeight=440,Background=new System.Windows.Media.LinearGradientBrush(System.Windows.Media.Color.FromRgb(13,31,66),System.Windows.Media.Color.FromRgb(5,11,25),75),FontFamily=Ui.Police,WindowStartupLocation=WindowStartupLocation.CenterOwner};
            if(owner!=null&&owner.IsVisible)win.Owner=owner;
            var shell=new DockPanel{Margin=new Thickness(24,16,24,16)};
            var head=new StackPanel();
            var row=new WrapPanel();
            var detail=Text("","#FFD48E",13);
            var menu=new WrapPanel{Margin=new Thickness(0,8,0,3)};
            var list=new StackPanel();
            var scroller=new ScrollViewer{Content=list,VerticalScrollBarVisibility=ScrollBarVisibility.Auto};
            string category="Image";
            var groups=Items.Select(x=>x.Group).Distinct().ToList();
            var tabs=new Dictionary<string,Button>();
            Action render=()=>{
                list.Children.Clear();scroller.ScrollToHome();
                foreach(var kv in tabs){bool ici=kv.Key==category;kv.Value.Style=ici?Ui.S("Principal"):(Style)Ui.Theme[typeof(Button)];AutomationProperties.SetName(kv.Value,Langue.Voir(kv.Key)+(ici?Langue.L(", sélectionné",", selected"):""));}
                foreach(var o in Items.Where(x=>x.Group==category)){
                    var line=new DockPanel{Margin=new Thickness(0,4,5,4)};
                    var combo=new ComboBox{Style=Ui.S("Liste"),Width=215};
                    combo.Items.Add(online?"Hériter du profil":"Par défaut");
                    foreach(var v in o.Values)combo.Items.Add(Langue.Voir(o.Label(v)));
                    string active;
                    combo.SelectedIndex=values.TryGetValue(o.Key,out active)?Array.IndexOf(o.Values,active)+1:0;
                    AutomationProperties.SetName(combo,o.Title);
                    combo.SelectionChanged+=(s,e)=>{
                        if(combo.SelectedIndex<1)values.Remove(o.Key);else values[o.Key]=o.Values[combo.SelectedIndex-1];
                    };
                    DockPanel.SetDock(combo,Dock.Right);line.Children.Add(combo);
                    line.Children.Add(Text(o.Title+(o.Experimental?"   •   expérimental":""),o.Experimental?"#FFD48E":"#F3F7FF"));
                    list.Children.Add(line);
                }
            };
            foreach(string k in groups){
                var tab=Click(k,()=>{category=k;render();});menu.Children.Add(tab);tabs.Add(k,tab);
            }
            Action<bool> preset=rt=>{
                foreach(var kv in Pro(serie,rt))values[kv.Key]=kv.Value;
                if(!rt)foreach(var o in Items.Where(x=>x.Key.StartsWith("rt_",StringComparison.Ordinal)))values.Remove(o.Key);
                category=rt?"Ombres":"Image";render();
                detail.Text="Qualité et netteté à 50 % si la reconstruction est active. "+(rt?"Ombres RT expérimentales, selon la carte et le jeu. FPS potentiellement plus bas.":"Ombres RT aux valeurs par défaut du jeu.");
            };
            var initial=new Dictionary<string,string>(values);
            row.Children.Add(Click("PS5 Pro · Netteté",()=>preset(false)));
            row.Children.Add(Click("PS5 Pro · Ombres RT",()=>preset(true)));
            row.Children.Add(Click("Réinitialiser",()=>{values.Clear();render();detail.Text=online?"Retour au profil PC.":"Valeurs du jeu au prochain enregistrement.";}));
            row.Children.Add(Click("Annuler les essais",()=>{values.Clear();foreach(var kv in initial)values.Add(kv.Key,kv.Value);render();detail.Text="Réglages initiaux rétablis."; }));
            head.Children.Add(Ui.Grand(Langue.L("Tous les effets de l’image","Every graphics effect"),28));
            head.Children.Add(Text((online?Langue.L("À deux","Online"):Langue.L("En solo","Solo"))+"   ·   Series "+serie+"   ·   "+Items.Length+Langue.L(" réglages"," settings"),"#B3C5E1",14));head.Children.Add(row.Marge(0,6,0,0));
            detail.Text="Styles HNH inspirés de la PS5 Pro. L’effet des options expérimentales dépend du jeu et du GPU.";
            head.Children.Add(detail);head.Children.Add(menu);
            var footer=new WrapPanel{Margin=new Thickness(0,9,0,0)};
            footer.Children.Add(Click(online?"Garder ces choix":"Enregistrer en solo",()=>win.DialogResult=true,true));
            var cancel=Click("Annuler",()=>win.DialogResult=false);cancel.IsCancel=true;footer.Children.Add(cancel);
            if(online)footer.Children.Add(Text("Puis clique sur Enregistrer dans Réglages PC.","#B3C5E1",13));
            DockPanel.SetDock(head,Dock.Top);DockPanel.SetDock(footer,Dock.Bottom);
            shell.Children.Add(head);shell.Children.Add(footer);shell.Children.Add(scroller);win.Content=shell;
            render();return win.ShowDialog()==true;
        }
        internal static void Appliquer(PaquetVodka p,Dictionary<string,string> before,Dictionary<string,string> after,byte[] old,bool undo){
            bool created;
            using(var gate=new Mutex(true,"HNH-GPT-session",out created)){
                if(!created||LancementVodka.VodkaTourne())throw new IOException("Ferme la partie avant d’enregistrer.");
                if(MoteurTest.Pc43(MoteurTest.For(p)))CommunR3.Verifier43(p.Dossier);else Commun42.Verifier(p.Dossier);
                string file=p.Reglages,backup=file+".avant-image42";
                Gpt.Plain(file);
                if(!File.ReadAllBytes(file).SequenceEqual(old))throw new IOException("Réglages modifiés entre-temps. Rouvre les réglages.");
                var ini=new IniVodka(file);
                if(ini.Erreur.Length>0)throw new IOException("Lecture du profil impossible.");
                Encode(after);
                if(!undo&&after.ContainsKey("ray_reconstruction")&&after["ray_reconstruction"]=="on" &&
                    (ini.Valeur("upscaler")!="dlss"||!File.Exists(Path.Combine(p.Bin,"dlss","nvngx_dlssd.dll"))))
                    throw new IOException("Sélectionne DLSS pour la reconstruction des rayons.");
                if(!undo&&Gpt.Gen(ini)&&ini.Valeur("frame_generator")=="dlss"&&after.ContainsKey("reflex")&&after["reflex"]=="off")
                    throw new IOException("Désactive la génération DLSS-G avant de couper Reflex.");
                if(undo){
                    Gpt.Plain(backup);Gpt.Plain(backup+".apres");
                    if(!File.ReadAllBytes(backup+".apres").SequenceEqual(old))throw new IOException("Les réglages ont changé depuis le dernier préréglage.");
                    Gpt.Atomic(file,File.ReadAllBytes(backup));return;
                }
                foreach(var o in Items){
                    string a,b;before.TryGetValue(o.Key,out a);after.TryGetValue(o.Key,out b);
                    if(a!=b)o.Set(ini,b??"default");
                }
                var bytes=Encoding.UTF8.GetBytes(ini.Texte());
                if(old.SequenceEqual(bytes))return;
                Gpt.Atomic(backup,old);
                try{
                    Gpt.Atomic(file,bytes);
                    if(!File.ReadAllBytes(file).SequenceEqual(bytes))throw new IOException("Réglages à vérifier.");
                    Gpt.Atomic(backup+".apres",bytes);
                }catch{Gpt.Atomic(file,old);throw;}
            }
        }
        // La même fenêtre en trois temps, pour la page Image, qui écrit les réglages de deux parties : demander une fois, puis changer ou annuler
        // dans chacune. « Demander » ne rend que ce que le joueur a changé ; une valeur vide remet celle du jeu. Rien : il a renoncé.
        static Dictionary<string,string> Lus(PaquetVodka p){
            var ini=new IniVodka(p.Reglages);
            if(ini.Erreur.Length>0||!ini.Existe)throw new IOException("Profil à vérifier.");
            return Items.Where(x=>x.Values.Contains(ini.Valeur(x.Key))).ToDictionary(x=>x.Key,x=>ini.Valeur(x.Key));
        }
        internal static Dictionary<string,string> Demander(Window owner,PaquetVodka p){
            var avant=Lus(p);var apres=new Dictionary<string,string>(avant);
            if(!Edit(owner,C1927.Platform,apres,false))return null;
            var choix=new Dictionary<string,string>();
            foreach(var o in Items){
                string a,b;avant.TryGetValue(o.Key,out a);apres.TryGetValue(o.Key,out b);
                if(a!=b)choix[o.Key]=b;
            }
            return choix;
        }
        internal static void Changer(PaquetVodka p,Dictionary<string,string> choix){
            var avant=Lus(p);var apres=new Dictionary<string,string>(avant);
            foreach(var c in choix)if(c.Value==null)apres.Remove(c.Key);else apres[c.Key]=c.Value;
            Appliquer(p,avant,apres,File.ReadAllBytes(p.Reglages),false);
        }
        internal static void Annuler(PaquetVodka p){var ici=Lus(p);Appliquer(p,ici,ici,File.ReadAllBytes(p.Reglages),true);}
        internal static void Solo(Window owner,PaquetVodka p,bool undo){
            var ini=new IniVodka(p.Reglages);
            if(ini.Erreur.Length>0||!ini.Existe)throw new IOException("Profil à vérifier.");
            byte[] old=File.ReadAllBytes(p.Reglages);
            var before=Items.Where(x=>x.Values.Contains(ini.Valeur(x.Key))).ToDictionary(x=>x.Key,x=>ini.Valeur(x.Key));
            var after=new Dictionary<string,string>(before);
            if(undo||Edit(owner,C1927.Platform,after,false))Appliquer(p,before,after,old,undo);
        }
    }
    sealed partial class VuePrincipale {
        FrameworkElement Image42(PaquetVodka p,bool libre){
            Action<bool> edit=undo=>{
                if(VerrouVersion||(selection!=MoteurTest.V1942 && !MoteurTest.Pc43(selection)))return;
                if(selection==MoteurTest.V1943R4){EffetsR4(p,undo);return;}
                try{Visuel42.Solo(Window.GetWindow(this),p,undo);Rafraichir();}
                catch(Exception ex){MessageBox.Show(ex.Message,"Graphismes 1.9.42");}
            };
            // « Tous les modes » règle les anciens moteurs : le R4 a sa liste fixe.
            return Ui.Pile(Ui.Rangee(selection==MoteurTest.V1943R4?null:Button24("modes42","Tous les modes",false,libre,()=>{Heritage42.Solo(p.Dossier);Rafraichir();}),Button24("graph42","Graphismes  ·  PS5 Pro et RT",false,libre,()=>edit(false)),
                Button24("graph42-annuler","Annuler le dernier réglage",false,libre&&File.Exists(p.Reglages+".avant-image42"),()=>edit(true))),
                Ui.Note("Le style PS5 Pro est facultatif. Les ombres RT expérimentales peuvent réduire les FPS. Pour mesurer les performances, garde les réglages de départ."));
        }
    }
}
