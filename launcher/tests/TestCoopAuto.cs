using System;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Threading;
using System.Collections.Generic;
using System.Threading;
using System.Windows.Media;
class CheckWpf {
    static IEnumerable<Button> Buttons(DependencyObject obj){
        if(obj is Button)yield return (Button)obj;
        foreach(var c in LogicalTreeHelper.GetChildren(obj))if(c is DependencyObject)
            foreach(var b in Buttons((DependencyObject)c))yield return b;
    }
    static IEnumerable<string> Texts(DependencyObject obj){
        if(obj is TextBlock) yield return ((TextBlock)obj).Text;
        foreach(var c in LogicalTreeHelper.GetChildren(obj))if(c is DependencyObject)
            foreach(var t in Texts((DependencyObject)c))yield return t;
    }
    static BindingFlags flags=BindingFlags.Static|BindingFlags.NonPublic|BindingFlags.Public;
    static BindingFlags inst=BindingFlags.Instance|BindingFlags.NonPublic|BindingFlags.Public;
    static void Set(Type t,string name,object value){
        var field=t.GetField(name,flags);field.SetValue(null,value);
        if(!field.GetValue(null).Equals(value)) throw new Exception(name);
    }
    [STAThread] static int Main(string[] args) {
        try {
            var lab=Directory.CreateDirectory(Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"click-"+Guid.NewGuid().ToString("N"))).FullName;
            var exe=Path.Combine(lab,"HNH GPT Launcher.exe");
            var area=Path.Combine(lab,".hnh-gpt-update");
            File.Copy(args[0],exe);if(File.Exists(args[0]+".sig"))File.Copy(args[0]+".sig",exe+".sig");
            var impl=Assembly.LoadFile(exe);
            var u=impl.GetType("Hnh.GptUpdate",true);
            var g=impl.GetType("Hnh.Gpt",true);
            Set(u,"Root",lab);Set(u,"Installed",exe);Set(u,"Area",area);
            Set(g,"Root",lab);Set(g,"ProfileRoot",lab);Set(g,"ProfileS",Path.Combine(lab,"Series-S"));
            Environment.SetEnvironmentVariable("HNH_GPT_DONNEES",Path.Combine(lab,"preferences"));
            var coop=impl.GetType("Hnh.CoopGpt",true);
            if((string)coop.GetProperty("Root",flags).GetValue(null)!=Path.Combine(lab,"4PlayersCoop-1.1.0"))throw new Exception("Test non isolé");
            var app=new Application();
            SynchronizationContext.SetSynchronizationContext(new DispatcherSynchronizationContext(Dispatcher.CurrentDispatcher));
            g.GetMethod("Init",flags).Invoke(null,null);
            var view=impl.GetType("Hnh.VuePrincipale",true);
            var grid=(Grid)Activator.CreateInstance(view);
            var e=view.GetField("E",inst).GetValue(grid);
            var a=Activator.CreateInstance(impl.GetType("Hnh.Arguments"),new object[]{new string[0]});
            impl.GetType("Hnh.Horizon").GetMethod("Contexte",flags).Invoke(null,new object[]{e,a});
            e.GetType().GetField("Charge",inst).SetValue(e,true);
            view.GetMethod("Rafraichir",inst).Invoke(grid,null);
            var active=Buttons(grid).Select(b=>Convert.ToString(b.Content)).ToList();
            if(!active.Any(t=>t.Contains("ONLINE"))||!active.Contains("Installer la coop"))throw new Exception("Écran vierge incorrect "+string.Join("|",active));
            Console.WriteLine("Première ouverture sans jeu associé. Boutons Online et Installer la coop présents.");
            string installed=Path.Combine(lab,"4PlayersCoop-1.1.0");
            var btn=Buttons(grid).Single(b=>Convert.ToString(b.Content)=="Installer la coop");
            if(!btn.IsEnabled)throw new Exception("Bouton inactif");
            btn.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
            var frame=new DispatcherFrame();
            var timer=new DispatcherTimer(){Interval=TimeSpan.FromMilliseconds(35)};
            DateTime end=DateTime.UtcNow.AddMinutes(16);
            string last="";
            bool cancelled=false;
            timer.Tick+=(o,ev)=>{
                var entry=e.GetType().GetField("Suivi",inst).GetValue(e);
                if(entry!=null){
                    string step=(string)entry.GetType().GetProperty("Etape",inst).GetValue(entry);
                    if(step!=last){last=step;Console.WriteLine(step);}
                    if(args.Length>1 && step.StartsWith(args[1]) && !cancelled){
                        ((CancellationTokenSource)e.GetType().GetField("Arret",inst).GetValue(e)).Cancel();
                        cancelled=true;
                    }
                }
                if(!(bool)e.GetType().GetField("Occupe",inst).GetValue(e) || DateTime.UtcNow>end){timer.Stop();frame.Continue=false;}
            };
            timer.Start(); Dispatcher.PushFrame(frame);
            if(Directory.GetFileSystemEntries(lab,"coop-*").Length!=0) throw new Exception("Fichiers temporaires restants");
            if(args.Length>1){
                if(!cancelled || Directory.Exists(installed))throw new Exception("Annulation incorrecte");
                Console.WriteLine("Annulation confirmée, installation absente et aucun résidu.");
                return 0;
            }
            if(!(bool)coop.GetProperty("Ready",flags).GetValue(null)){
                Console.WriteLine(lab);
                throw new Exception("Installation incomplète. "+string.Join(" | ",Texts(grid).Where(t=>t.Contains("coop")||t.Contains("Larp")||t.Contains("ZIP"))));
            }
            if(Buttons(grid).Any(b=>Convert.ToString(b.Content)=="Installer la coop"))throw new Exception("Bouton encore visible");
            var lines=new List<string>();
            foreach(var part in new[]{"bin","runtime","SHA256SUMS.txt","PROVENANCE.json"}){
                string f=Path.Combine(installed,part);
                foreach(var file in Directory.Exists(f)?Directory.GetFiles(f,"*",SearchOption.AllDirectories):new[]{f}){
                    var name=file.Substring(installed.Length+1).Replace('\\','/').ToLowerInvariant();
                    using(var input=File.OpenRead(file))using(var sha=System.Security.Cryptography.SHA256.Create())
                        lines.Add(BitConverter.ToString(sha.ComputeHash(input)).Replace("-","").ToLowerInvariant()+"  "+name);
                }
            }
            lines.Sort(StringComparer.Ordinal);
            using(var sha=System.Security.Cryptography.SHA256.Create()){
                var hash=BitConverter.ToString(sha.ComputeHash(System.Text.Encoding.UTF8.GetBytes(string.Join("\n",lines)))).Replace("-","").ToLowerInvariant();
                if(lines.Count!=261||hash!="96d132236e4d5d77effb1db913e2e8325a12ff8cc54df5a51583dc836cd0fe66")throw new Exception("Archive de la coop locale non conforme");
            }
            if(Directory.GetFiles(installed,"*",SearchOption.AllDirectories).Any(f=>f.EndsWith(".bat")||f.EndsWith(".cmd")||f.EndsWith(".ps1")||Path.GetFileName(f)=="larp.exe"))
                throw new Exception("Fichier superflu");
            Console.WriteLine("Clic validé. 261 fichiers de la coop locale vérifiés, sans scripts ni lanceur annexe.");
            Console.WriteLine(lab);
            string bin=Environment.GetEnvironmentVariable("HNH_TEST_DUO_BIN");
            if(!string.IsNullOrEmpty(bin))Hnh.DuoTest.Test(impl,lab,bin);
            return 0;
        }catch(Exception e){Console.WriteLine(e.GetBaseException());return 4;}
    }
}