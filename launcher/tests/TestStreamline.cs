// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Threading;
using System.Collections.Generic;
using System.Threading;
using System.Threading.Tasks;

// Lance uniquement la vue dans un dossier de test. Aucune DLL téléchargée n'est chargée.
class TestStreamline {
    const BindingFlags S=BindingFlags.Static|BindingFlags.NonPublic|BindingFlags.Public;
    const BindingFlags I=BindingFlags.Instance|BindingFlags.NonPublic|BindingFlags.Public;
    static void Check(bool ok,string msg){if(!ok)throw new Exception(msg);}
    static void Set(Type type,string field,object value){
        var f=type.GetField(field,S);
        f.SetValue(null,value);
        Check(f.GetValue(null).Equals(value),field);
    }
    static IEnumerable<Button> Buttons(DependencyObject obj){
        if(obj is Button)yield return (Button)obj;
        foreach(var c in LogicalTreeHelper.GetChildren(obj))if(c is DependencyObject)
            foreach(var b in Buttons((DependencyObject)c))yield return b;
    }
    static void Pump(Func<bool> done){
        var frame=new DispatcherFrame();
        var timer=new DispatcherTimer {Interval=TimeSpan.FromMilliseconds(50)};
        var end=DateTime.UtcNow.AddMinutes(3);
        timer.Tick+=(o,e)=>{
            if(done() || DateTime.UtcNow>end){timer.Stop();frame.Continue=false;}
        };
        timer.Start();
        Dispatcher.PushFrame(frame);
        Check(done(),"Délai");
    }
    [STAThread] static int Main(string[] args){
        try {
            string root=Directory.CreateDirectory(Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"essai-"+Guid.NewGuid().ToString("N"))).FullName;
            string exe=Path.Combine(root,"HNH GPT Launcher.exe");
            File.Copy(args[0],exe);
            File.Copy(args[0]+".sig",exe+".sig");
            var a=Assembly.LoadFile(exe);
            var u=a.GetType("Hnh.GptUpdate",true);
            var g=a.GetType("Hnh.Gpt",true);
            var kit=a.GetType("Hnh.KitStreamline",true);
            var video=a.GetType("Hnh.DuoVideo42",true);
            var view=a.GetType("Hnh.VuePrincipale",true);
            Set(u,"Root",root);Set(u,"Installed",exe);Set(u,"Area",Path.Combine(root,".hnh-gpt-update"));
            Set(g,"Root",root);Set(g,"ProfileRoot",root);Set(g,"ProfileS",Path.Combine(root,"Series-S"));
            Environment.SetEnvironmentVariable("HNH_GPT_DONNEES",Path.Combine(root,"preferences"));
            string dir=(string)g.GetProperty("StreamlinePath",S).GetValue(null);
            Check(dir==Path.Combine(root,"modules","streamline-2.14.16"),"Isolation");
            Func<bool> ready=()=>(bool)kit.GetProperty("Ready",S).GetValue(null);
            Func<string[]> modes=()=>(string[])video.GetMethod("Available",S).Invoke(null,new object[]{"X",Path.Combine(root,"PC43-R3","Duo-43","profils")});
            Func<string,int> max=name=>(int)g.GetMethod("MaxDlss",S).Invoke(null,new object[]{name});
            Check(max("NVIDIA GeForce RTX 5080")==4 && max("GeForce RTX 4070 Ti")==2 && max("RTX 3080")==0,"Cartes");
            Check(!(bool)u.GetProperty("GameActive",S).GetValue(null),"Essai réservé à une machine hors partie");
            var app=new Application();
            SynchronizationContext.SetSynchronizationContext(new DispatcherSynchronizationContext(Dispatcher.CurrentDispatcher));
            var grid=(Grid)Activator.CreateInstance(view);
            var state=view.GetField("E",I).GetValue(grid);
            var opt=Activator.CreateInstance(a.GetType("Hnh.Arguments"),new object[]{new string[0]});
            a.GetType("Hnh.Horizon").GetMethod("Contexte",S).Invoke(null,new object[]{state,opt});
            state.GetType().GetField("Charge",I).SetValue(state,true);
            view.GetMethod("Aller",I).Invoke(grid,new object[]{1});
            Action auto=()=>{
                var task=(Task)view.GetMethod("MajGpt",I).Invoke(grid,new object[]{false});
                Pump(()=>task.IsCompleted);task.GetAwaiter().GetResult();
                Console.WriteLine(view.GetField("kitEtat",I).GetValue(grid));
            };
            Action manual=()=>{
                var button=Buttons(grid).Single(b=>Convert.ToString(b.Content)=="Mettre à jour");
                Check(button.IsEnabled,"Bouton indisponible");
                button.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
                Pump(()=>!(bool)view.GetField("recherche",I).GetValue(grid));
                Console.WriteLine(view.GetField("kitEtat",I).GetValue(grid));
            };
            Set(g,"MaxCard",new Lazy<int>(()=>0));
            auto();
            Check(!Directory.Exists(dir),"Installation sur GPU non concerné");
            Set(g,"MaxCard",new Lazy<int>(()=>4));
            Check(!ready() && !modes().Contains("dlss-3x"),"Kit initial");
            auto();
            Check(ready() && Directory.GetFileSystemEntries(dir).Length==6,"Installation automatique");
            Check(modes().Contains("dlss-3x") && modes().Contains("dlss-4x"),"Modes RTX 50");
            var progress=view.GetField("suiviMaj",I).GetValue(grid);
            Check((long)progress.GetType().GetField("Received",I).GetValue(progress)>=6491583,"Progression");
            string dll=Path.Combine(dir,"sl.common.dll");
            DateTime stamp=File.GetLastWriteTimeUtc(dll);
            Set(g,"MaxCard",new Lazy<int>(()=>2));
            manual();
            Check(modes().Contains("dlss-2x") && !modes().Contains("dlss-3x"),"Modes RTX 40");
            foreach(var speed in new[]{"3x","4x"}){
                string key="hnh-"+speed;
                Check(modes().Contains(key),"HNH RTX 40 "+speed);
                Func<string,bool,string> effective=(route,up)=>(string)video.GetMethod("Effective",S)
                    .Invoke(null,new object[]{route+"-"+key,modes(),up});
                Check(effective("dxgi",true)=="dxgi-"+key,"DirectX 12");
                Check(effective("vkplus",true)=="vkplus-off-off" && effective("dxgi",false)=="dxgi-off-off","Sortie non compatible");
            }
            Check(stamp==File.GetLastWriteTimeUtc(dll),"Réinstallation inutile");
            var content=File.ReadAllBytes(dll);
            content[0]^=1;File.WriteAllBytes(dll,content);
            Check(!(bool)kit.GetMethod("CheckForLaunch",S).Invoke(null,null),"Altération acceptée");
            File.Delete(Path.Combine(dir,"sl.pcl.dll"));
            manual();
            Check(ready() && File.ReadAllBytes(dll)[0]!=content[0],"Réparation");
            string extra=Path.Combine(dir,"temoin.txt");
            File.WriteAllText(extra,"conserver");
            manual();
            Check(!ready() && File.ReadAllText(extra)=="conserver","Fichier inconnu");
            Console.WriteLine("OK démarrage, bouton WPF, progression, cartes, intégrité, réparation et conservation.");
            return 0;
        }catch(Exception e){Console.WriteLine(e.GetBaseException());return 1;}
    }
}
