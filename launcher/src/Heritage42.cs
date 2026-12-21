// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Linq;
using System.Diagnostics;
using System.Collections.Generic;
using System.Text;
using System.Windows;
using System.Windows.Media;
using System.Windows.Controls;
using System.Windows.Automation;
using System.Web.Script.Serialization;
namespace Hnh {
    static class Heritage42 {
        // This table is embedded in the signed launcher. Files contain indices, never names or paths.
        static readonly object[] groups = (object[])new JavaScriptSerializer().DeserializeObject(Table42.Json);
        static object[] Choices(int i){return (object[])((object[])groups[i])[1];}
        static string Encode(int[] v){return "m1-"+String.Join("-",v);}
        static int[] Decode(string raw,bool duo){
            var v=new int[groups.Length];
            if(String.IsNullOrEmpty(raw))return v;
            var parts=raw.Split('-');
            if(parts.Length!=v.Length+1)throw new IOException("Format du profil de modes inconnu.");
            for(int i=0;i<v.Length;i++){
                if(!int.TryParse(parts[i+1],out v[i])||v[i]<0||v[i]>=Choices(i).Length||((duo?i>10&&i<17:i==10||i==17)&&v[i]!=0))
                    throw new IOException("Mode indisponible sur ce profil.");
            }
            if(raw!=Encode(v))throw new IOException("Préférences de modes illisibles.");
            return v;
        }
        static string Read(string dir,bool duo){
            var f=Path.Combine(dir,"modes-42.txt");
            if(File.Exists(f)){
                Gpt.Plain(dir);Gpt.Plain(f);
                if(new FileInfo(f).Length>128)throw new IOException("Préférences de modes trop longues.");
                return Encode(Decode(File.ReadAllText(f),duo));
            }
            return Encode(new int[groups.Length]);
        }
        internal static string LireDuo(string serie,string home){return Read(DuoSetup.Profile(home,serie),true);}
        internal static void Appliquer(ProcessStartInfo cmd,PaquetVodka p){
            var env=cmd.EnvironmentVariables;
            var raw=Read(p.Dossier,false);
            var v=Decode(raw,false);
            bool vk=env["HNH_GPT_1918_VULKAN"]=="1",fg=Gpt.Gen(new IniVodka(p.Reglages));
            env["HNH_GPT_1942_MODES"]=raw;
            env["HNH_GPT_1942_ROAD"]=C1927.Small?"4":"8";
            for(int i=0;i<v.Length;i++){
                if(v[i]==0)continue;
                if(i==0&&(!vk||fg))continue;
                if(i==6&&(vk||fg||((v[i]==2||v[i]==3)&&env["LARP_STREAMLINE_DIR"]==null)))continue;
                if(i==9&&v[i]>2&&env["LARP_HNH_C29_FLOW"]!="1")throw new IOException("Choisis Les quatre dans Gestionnaires pour ce traitement.");
                var data=(Dictionary<string,object>)((object[])Choices(i)[v[i]])[1];
                foreach(var kv in data)if(kv.Value==null)env.Remove(kv.Key);else env[kv.Key]=(string)kv.Value;
            }
            if(env["LARP_HNH_C35_RANGES"]!="1")env["LARP_HNH_C36_ORDERED"]="0";
        }
        internal static void EditerDuo(string serie,string home){Edit(serie,DuoSetup.Profile(home,serie),true);}
        internal static void Solo(string root=null){Edit(C1927.Platform,root??Commun42.Workspace,false);}
        static void Edit(string serie,string dir,bool duo){
            try{
                if(LancementVodka.VodkaTourne())throw new IOException("Les modes se règlent avant de lancer une partie.");
                var initial=Read(dir,duo);
                var state=Decode(initial,duo);
                var frame=new Window{Title="HNH   /   Tous les modes",Width=Math.Min(840,SystemParameters.WorkArea.Width),Height=Math.Min(780,SystemParameters.WorkArea.Height),
                    MinWidth=540,MinHeight=400,WindowStartupLocation=WindowStartupLocation.CenterOwner,Background=ColorOf("#100E21"),FontFamily=new FontFamily("Segoe UI")};
                var owner=Application.Current.Windows.OfType<Window>().FirstOrDefault(w=>w.IsActive&&w!=frame);
                if(owner!=null)frame.Owner=owner;
                var shell=new DockPanel{Margin=new Thickness(24,18,24,18)};
                var title=new StackPanel();
                var footer=new StackPanel();
                var list=new StackPanel();
                var controls=new ComboBox[groups.Length];
                title.Children.Add(Note((duo?"ONLINE":"SOLO")+"   /   SERIES "+serie+"   ·   1.9.42","#5CE5DA",14));
                title.Children.Add(Note("Tous les modes","#FFF6FE",27));
                title.Children.Add(Note("Réglages avancés des versions précédentes. « Selon le profil » conserve les choix principaux. Seules les lignes modifiées prennent la priorité.","#CECAE9",14));
                title.Children.Add(Note("Pour la génération, choisis DX12 ou Vulkan hybride + dans les réglages principaux. Le tampon de la 1.9.18 est réservé à Vulkan sans génération. Les essais DX12 sont suspendus sous Vulkan et avec génération.","#FFD090",13));
                foreach(int i in new[]{18}.Concat(Enumerable.Range(0,18))){
                    if(duo?i>10&&i<17:i==10||i==17)continue;
                    string label=(string)((object[])groups[i])[0];
                    var line=new DockPanel{Margin=new Thickness(0,4,8,4)};
                    var b=controls[i]=new ComboBox{Width=293,FontSize=14,MinHeight=32,VerticalContentAlignment=VerticalAlignment.Center,Foreground=Brushes.Black,Padding=new Thickness(9,3,7,3)};
                    b.ItemsSource=Choices(i).Cast<object[]>().Select(r=>(string)r[0]).ToArray();
                    b.SelectedIndex=state[i];
                    AutomationProperties.SetName(b,label);
                    DockPanel.SetDock(b,Dock.Right);line.Children.Add(b);line.Children.Add(Note(label,"#F8F3FF",14));list.Children.Add(line);
                }
                var hint=Note("Les essais CPU et GPU peuvent dégrader les performances. Les profils de comparaison ne relancent pas les anciens moteurs.","#D3CCEA",13);
                footer.Children.Add(hint);
                var buttons=new WrapPanel();
                buttons.Children.Add(Click("Enregistrer",()=>{
                    for(int i=0;i<controls.Length;i++)state[i]=controls[i]==null?0:controls[i].SelectedIndex;
                    if(state[9]>2&&state[8]!=0&&state[8]!=22){
                        hint.Text="Cette traduction exige le gestionnaire Les quatre. Choisis-le ou reviens à la traduction directe.";controls[8].Focus();return;
                    }
                    if(state[6]>1&&state[6]<4&&!Gpt.KitC21){hint.Text="La présentation décalée exige le module Streamline. Utilise Direct.";return;}
                    frame.DialogResult=true;
                },true));
                buttons.Children.Add(Click("Tout réinitialiser",()=>{foreach(var c in controls)if(c!=null)c.SelectedIndex=0;}));
                buttons.Children.Add(Click("Annuler",()=>frame.DialogResult=false));
                footer.Children.Add(buttons);
                DockPanel.SetDock(title,Dock.Top);DockPanel.SetDock(footer,Dock.Bottom);
                shell.Children.Add(title);shell.Children.Add(footer);
                shell.Children.Add(new ScrollViewer{Content=list,VerticalScrollBarVisibility=ScrollBarVisibility.Auto});
                frame.Content=shell;
                if(frame.ShowDialog()!=true)return;
                var code=Encode(state);Decode(code,duo);
                if(LancementVodka.VodkaTourne()||Read(dir,duo)!=initial)throw new IOException("Le profil a changé. Rouvre les réglages.");
                Gpt.MakeFolder(dir);Gpt.Atomic(Path.Combine(dir,"modes-42.txt"),Encoding.ASCII.GetBytes(code));
                if(Read(dir,duo)!=code)throw new IOException("Vérification des modes impossible.");
            }catch(Exception e){MessageBox.Show(e.Message,"Tous les modes");}
        }
        static Brush ColorOf(string s){return (Brush)new BrushConverter().ConvertFromString(s);}
        static TextBlock Note(string s,string color,int size){return new TextBlock{Text=s,Foreground=ColorOf(color),TextWrapping=TextWrapping.Wrap,FontSize=size,VerticalAlignment=VerticalAlignment.Center,Margin=new Thickness(0,3,8,6)};}
        static Button Click(string text,Action handler,bool pink=false){
            var b=new Button{Content=text,Padding=new Thickness(16,6,16,6),Margin=new Thickness(0,4,9,0),FontSize=14,FontWeight=FontWeights.SemiBold,Background=ColorOf(pink?"#FF8EA8":"#2A2446"),Foreground=ColorOf(pink?"#151026":"#FEF6FF"),BorderThickness=new Thickness(0)};
            b.Click+=(s,e)=>handler();return b;
        }
    }
}
