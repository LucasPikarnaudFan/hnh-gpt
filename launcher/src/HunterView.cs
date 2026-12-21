using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Diagnostics;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using System.Threading.Tasks;
using System.Collections.Generic;
using System.Text.RegularExpressions;

namespace Hnh {
    sealed partial class VuePrincipale {
        FrameworkElement hunterView;
        string hunterDir;
        Process hunterProc;
        DispatcherTimer hunterTimer;
        Window hunterHud;
        TextBlock hudLine;
        bool hunterBusy;
        string hunterSeries;
        static ComboBox Pick23(string[] items,int selected,double width){
            var combo = new ComboBox{ItemsSource=items,SelectedIndex=selected,Width=width,MinHeight=33,VerticalContentAlignment=VerticalAlignment.Center,Margin=new Thickness(0,4,12,10)};
            combo.Template=(ControlTemplate)System.Windows.Markup.XamlReader.Parse(@"<ControlTemplate xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' TargetType='ComboBox'>
             <Grid><Border x:Name='surface' Background='#241B40' BorderBrush='#5B487C' CornerRadius='8' BorderThickness='1'/>
             <ToggleButton IsChecked='{Binding IsDropDownOpen,RelativeSource={RelativeSource TemplatedParent},Mode=TwoWay}' Focusable='False' ClickMode='Press'>
               <ToggleButton.Template><ControlTemplate TargetType='ToggleButton'><Border Background='Transparent'><TextBlock Foreground='#FFAB88' HorizontalAlignment='Right' VerticalAlignment='Center' Margin='0,0,10,0' Text='⌄'/></Border></ControlTemplate></ToggleButton.Template>
             </ToggleButton><TextBlock Foreground='#FFF7FC' FontSize='13' VerticalAlignment='Center' Margin='11,0,25,0' TextTrimming='CharacterEllipsis' IsHitTestVisible='False' Text='{TemplateBinding Text}'/>
             <Popup Name='PART_Popup' Placement='Bottom' IsOpen='{TemplateBinding IsDropDownOpen}' AllowsTransparency='True' Focusable='False'>
             <Border MinWidth='{Binding ActualWidth, RelativeSource={RelativeSource TemplatedParent}}' MaxHeight='280' Background='#FAF7FF' TextElement.Foreground='#18162A' Padding='4' CornerRadius='7'><ScrollViewer><ItemsPresenter/></ScrollViewer></Border></Popup>
             </Grid><ControlTemplate.Triggers><Trigger Property='IsMouseOver' Value='True'><Setter TargetName='surface' Property='BorderBrush' Value='#FF788C'/></Trigger><Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='.54'/></Trigger></ControlTemplate.Triggers></ControlTemplate>");
            combo.Foreground=Brushes.Black;return combo;
        }
        static StackPanel Choice23(string label,ComboBox box){return Ui.Pile(Ui.Txt(label,12.5,"Doux",true),box);}
        void Show23(bool use,string value){
            uint id,pid;
            if(hunterDir==null||!uint.TryParse(Hunter23.Read(Path.Combine(hunterDir,"pid")),out pid))use=false;
            else{Hunter23.GetWindowThreadProcessId(Hunter23.GetForegroundWindow(),out id);use=use&&id==pid;}
            if(!use){if(hunterHud!=null)hunterHud.Hide();return;}
            if(hunterHud==null){
                hudLine=new TextBlock{Foreground=Brushes.White,FontSize=12,FontWeight=FontWeights.SemiBold,Margin=new Thickness(13,6,13,6)};
                var w=hunterHud=new Window{WindowStyle=WindowStyle.None,ResizeMode=ResizeMode.NoResize,Topmost=true,ShowInTaskbar=false,ShowActivated=false,
                    AllowsTransparency=true,Background=Brushes.Transparent,IsHitTestVisible=false,Focusable=false,SizeToContent=SizeToContent.WidthAndHeight,
                    Content=new Border{Child=hudLine,CornerRadius=new CornerRadius(10),Background=new SolidColorBrush(Color.FromArgb(179,24,17,46)),
                        BorderBrush=new SolidColorBrush(Color.FromArgb(165,252,131,166)),BorderThickness=new Thickness(1)}};
                w.SourceInitialized+=(s,e)=>{var h=new WindowInteropHelper(w).Handle;
                    Hunter23.SetWindowLong(h,-20,Hunter23.GetWindowLong(h,-20)|0x20|0x8000000|0x80);
                    HwndSource.FromHwnd(h).CompositionTarget.RenderMode=RenderMode.SoftwareOnly;};
                if(Fenetre!=null)Fenetre.Closed+=(s,e)=>w.Close();
            }
            hudLine.Text="◉   HNH   /   "+value.Split('\n')[0];
            if(!hunterHud.IsVisible)hunterHud.Show();
            hunterHud.Left=Math.Max(0,SystemParameters.WorkArea.Right-hunterHud.ActualWidth-20);
            hunterHud.Top=SystemParameters.WorkArea.Bottom-hunterHud.ActualHeight-20;
        }
        internal FrameworkElement PageHunter(){
            if(hunterView!=null && (hunterSeries==C1927.Platform||hunterBusy))return hunterView;
            if(hunterTimer!=null)hunterTimer.Stop();
            hunterSeries=C1927.Platform;

            var series=hunterSeries;
            string[] fullDurations={"5 min","10 min","15 min","30 min","60 min"};
            var duration=Pick23(fullDurations,3,118);
            var level=Pick23(new[]{"Léger","Complet adaptatif","Approfondi · 5 min","A · Témoin 75 s","B · Sondes 75 s"},3,198);
            var api=Pick23(new[]{"DirectX 12","Vulkan hybride +"},0,175);
            var keys=Pick23(new[]{"F6","F7","F8","F9","Aucune"},0,104);
            var hud=new CheckBox{Content="Afficher le suivi en bas à droite",Foreground=Ui.B("Texte"),VerticalAlignment=VerticalAlignment.Center,Margin=new Thickness(3,8,15,12)};
            var note=Ui.Note("");var eta=Ui.Txt("",15,"Accent",true);var state=Ui.Note("");
            var intent=Ui.Txt("",15,"Accent",true);
            var info=Ui.Txt("",14.5);var comparison=Ui.Txt("",14.5);
            var begin=Ui.Bouton("Démarrer la partie",null,"Principal");
            var stop=Ui.Bouton("Arrêter et analyser",null,null,false);
            var verify=Ui.Bouton("Vérifier les capteurs",null);
            var repair=Ui.Bouton("Rétablir le choix",null);repair.Visibility=Visibility.Collapsed;
            var restore=Ui.Bouton("Revenir au profil normal",null);
            var quickA=Ui.Bouton("A   ·   Témoin 75 s",null);
            var quickB=Ui.Bouton("B   ·   Sondes 75 s",null);
            var guide=Ui.Bouton("Préparer A puis B",null);
            ProfilHunter standard;
            string warning;
            var chosen=ProfilHunter.Charger(series,out standard,out warning);
            ProfilHunter active=null,correction=chosen;
            bool updating=false,unconfirmed=warning!="";
            Func<string[]> history=()=>Directory.Exists(ProfilHunter.Racine)?Directory.GetDirectories(ProfilHunter.Racine):new string[0];
            Func<ProfilHunter> read=()=>new ProfilHunter(series,level.SelectedIndex,duration.SelectedIndex,keys.SelectedIndex,api.SelectedIndex,hud.IsChecked==true);
            Action control=()=>{
                graphEnable23(!hunterBusy,quickA,quickB,guide,restore,level,api,verify,repair);
                duration.IsEnabled=!hunterBusy&&chosen.Niveau<2;
                keys.IsEnabled=hud.IsEnabled=!hunterBusy&&!chosen.Court;
                begin.IsEnabled=!hunterBusy&&!unconfirmed;
                restore.Visibility=chosen.Court?Visibility.Visible:Visibility.Collapsed;
                quickA.Opacity=chosen.Niveau==4?.72:1;
                quickB.Opacity=chosen.Niveau==3?.72:1;
            };
            Action updateGuide=()=>{
                bool ok=chosen.AValide(history());
                guide.Content=ok?"A validé · préparer B":"Préparer A puis B";
                guide.ToolTip=ok?"Même série et même API. Reprends le trajet du dernier témoin A.":"Démarre le témoin A. Le passage B se débloque après vérification.";
            };
            Action<ProfilHunter,bool> apply=(p,save)=>{
                if(hunterBusy)return;
                updating=true;
                try{
                    level.SelectedIndex=p.Niveau;
                    if(p.Court){if(duration.Items.Count!=1)duration.ItemsSource=new[]{"75 s · F6"};}
                    else if(duration.Items.Count!=fullDurations.Length)duration.ItemsSource=fullDurations;
                    duration.SelectedIndex=p.Duree;api.SelectedIndex=p.Api;keys.SelectedIndex=p.Touche;hud.IsChecked=p.Hud;
                    chosen=p;correction=p;
                    if(!chosen.Court)standard=chosen;
                    if(save){
                        chosen.Garder(standard);unconfirmed=false;repair.Visibility=Visibility.Collapsed;
                        eta.Text="";state.Text="";
                    }
                    begin.Content="Démarrer  ·  "+chosen.Titre;
                    intent.Text="Sélection   /   "+chosen.Titre+"    •    Series "+series+"    •    "+(chosen.Api==0?"DirectX 12":"Vulkan hybride +");
                    if(chosen.Court){
                        var isB=chosen.Niveau==4;
                        note.Text=(isB?"B active les sondes au départ. Attends « Sonde B · prête · 75 s ».":"A garde les sondes supplémentaires coupées. Attends « Témoin A · prêt · 75 s ».")+
                          "\nEn circulation dense, appuie sur F6 au même repère. Seul le jeu au premier plan compte. Garde le même trajet, la même caméra et les mêmes réglages.";
                    }else note.Text="Mode long · démarrage automatique en jeu. "+(chosen.Niveau==0?"Sans chronométrage GPU interne.":chosen.Niveau==1?"GPU échantillonné toutes les 240 images.":"GPU échantillonné toutes les 60 images.");
                    updateGuide();
                }catch(Exception ex){
                    unconfirmed=true;repair.Visibility=Visibility.Visible;eta.Text="Vérifie la sélection. "+ex.Message;
                }finally{updating=false;control();}
            };
            Action<int> choose=i=>{
                if(updating||hunterBusy||i<0)return;
                var p=i>=3?new ProfilHunter(series,i,0,0,chosen.Api,true):
                    new ProfilHunter(series,i,i==2?0:standard.Duree,standard.Touche,standard.Api,standard.Hud);
                apply(p,true);
            };
            Action change=()=>{
                if(updating||hunterBusy||duration.SelectedIndex<0||keys.SelectedIndex<0||api.SelectedIndex<0)return;
                try{apply(read(),true);}
                catch(IOException ex){unconfirmed=true;eta.Text=ex.Message;repair.Visibility=Visibility.Visible;control();}
            };
            level.SelectionChanged+=(s,e)=>choose(level.SelectedIndex);
            duration.SelectionChanged+=(s,e)=>change();keys.SelectionChanged+=(s,e)=>change();
            api.SelectionChanged+=(s,e)=>change();hud.Checked+=(s,e)=>change();hud.Unchecked+=(s,e)=>change();
            quickA.Click+=(s,e)=>choose(3);quickB.Click+=(s,e)=>choose(4);
            restore.Click+=(s,e)=>apply(standard,true);
            guide.Click+=(s,e)=>choose(chosen.AValide(history())?4:3);
            repair.Click+=(s,e)=>apply(correction,true);
            apply(chosen,false);
            if(warning!=""){eta.Text=warning;repair.Content="Confirmer le témoin A";repair.Visibility=Visibility.Visible;}

            var a=Pick23(new string[0],-1,245);var b=Pick23(new string[0],-1,245);
            var report=Ui.Bouton("Rapport complet",null);var graphs=Ui.Bouton("Graphiques",null);
            var archive=Ui.Bouton("ZIP pour ChatGPT",null);var folder=Ui.Bouton("Dossier d’audit",null);
            string[] sessions={};
            Action<string> open=path=>{try{Process.Start(new ProcessStartInfo(path){UseShellExecute=true});}catch{info.Text="Fichier introuvable. Ouvre le dossier de l’audit.";}}; 
            Func<string,string> get=rel=>Path.Combine(sessions[a.SelectedIndex],rel);
            Action select=()=>{
                bool ok=a.SelectedIndex>=0 && a.SelectedIndex<sessions.Length;
                graphEnable23(ok,report,graphs,archive,folder);
                info.Text=ok?(File.Exists(get(@"audit\12_ANALYSE\diagnostic_court.json"))?"":"Archive antérieure • Couverture du diagnostic R2 non mesurée.\n")+Hunter23.Read(get("resume.txt")):"Aucun audit enregistré. Les rapports restent sur cet ordinateur.";
            };
            Action list=()=>{
                sessions=history()
                    .Where(x=>File.Exists(Path.Combine(x,"termine")) && File.Exists(Path.Combine(x,"resume.txt"))).OrderByDescending(x=>x).ToArray();
                var names=sessions.Select(x=>Hunter23.Read(Path.Combine(x,"titre.txt"))).ToArray();
                a.ItemsSource=names;b.ItemsSource=names;
                a.SelectedIndex=names.Length>0?0:-1;b.SelectedIndex=names.Length>1?1:-1;select();
            };
            a.SelectionChanged+=(s,e)=>{select();comparison.Text="";};
            b.SelectionChanged+=(s,e)=>comparison.Text="";
            report.Click+=(s,e)=>open(get(@"audit\12_ANALYSE\RAPPORT.html"));
            graphs.Click+=(s,e)=>open(get(@"audit\13_GRAPHIQUES\DASHBOARD.html"));
            folder.Click+=(s,e)=>open(get("audit"));
            archive.Click+=(s,e)=>{var z=Directory.GetFiles(sessions[a.SelectedIndex],"HNH-C23-*.zip").FirstOrDefault();
                if(z!=null)Process.Start("explorer.exe","/select,\""+z+"\"");else info.Text="Archive non disponible.";};

            Func<bool,Task<bool>> preflight=async launch=>{
                if(hunterBusy)return false;
                var p=chosen;
                var arg=p.Commande;
                correction=p;
                hunterBusy=true;control();
                try{
                    if(unconfirmed)throw new IOException("Confirme la sélection avant le lancement.");
                    R2Contrat.Comparer(arg,read().Commande,"interface");
                    if(launch&&p.Court&&!Hunter23.ProbesReady)throw new IOException("Moteur R2 indisponible. Aucun lancement.");
                    if(launch&&p.Niveau==4&&!p.AValide(history())){
                        correction=new ProfilHunter(series,3,0,0,p.Api,true);
                        throw new IOException("B demande un témoin A validé sur la même série et avec la même présentation.");
                    }
                    if(LancementVodka.VodkaTourne())throw new IOException("Une partie est déjà en cours.");
                    // Le profil immuable est capturé avant le passage asynchrone.
                    var mode=C1927.Initial(MoteurTest.V1943)+p.Api;
                    string child=MoteurTest.V1943.SessionArguments(mode);
                    eta.Text="Contrôle local   •   "+p.Titre;
                    var d=Hunter23.Create();
                    var ok=await Task.Run(()=>{using(var proc=Hunter23.Tool(d,"probe "+p.Serie+" "+p.Presentation))return proc.WaitForExit(30000)&&proc.ExitCode==0;});
                    state.Text=Hunter23.Read(Path.Combine(d,"probe.txt"));
                    string alert=Hunter23.Read(Path.Combine(d,"alerte-budget.txt"));
                    if(alert!=""&&!state.Text.Contains(alert))state.Text+="\n"+alert;
                    if(!ok)throw new IOException("Collecte indisponible. Vérifie Python 3.12 et les capteurs.");
                    if(launch){
                        if(!MoteurTest.V1943.ProfileReady||!MoteurTest.V1943.Available||series!=C1927.Platform)
                            throw new IOException("Prépare la PC43 pour la Series "+series+" depuis l’accueil.");
                        R2Contrat.Comparer(arg,read().Commande,"après contrôle");
                        if(p.Niveau==4&&!p.AValide(history()))throw new IOException("Témoin A incomplet ou modifié.");
                        if(LancementVodka.VodkaTourne()||child!=MoteurTest.V1943.SessionArguments(mode))
                            throw new IOException("La session a changé. Vérifie la sélection.");
                        long need=(long)Math.Max(1,Math.Ceiling(p.Secondes/60.0*(p.Niveau==0?.045:.08)))<<30;
                        if(p.Niveau==4)need=Math.Max(need,3L<<30);
                        if(new DriveInfo(Path.GetPathRoot(d)).AvailableFreeSpace<need)throw new IOException("Espace disque insuffisant pour cette durée.");
                        var session=Hunter23.Create();
                        File.WriteAllText(Path.Combine(session,"screen.txt"),Hunter23.Display(),Encoding.ASCII);
                        var cmd=new ProcessStartInfo(Chemins.Exe,child){UseShellExecute=false,CreateNoWindow=true,WorkingDirectory=Gpt.Root};
                        cmd.EnvironmentVariables[Hunter23.Ticket]=Path.GetFileName(session);
                        R2Contrat.Enregistrer(session,arg,cmd);
                        hunterProc=Process.Start(cmd);hunterDir=session;active=p;
                        eta.Text="Demandé « "+arg+" ». En attente de la confirmation du collecteur.";
                        repair.Visibility=Visibility.Collapsed;stop.IsEnabled=true;hunterTimer.Start();return true;
                    }
                    eta.Text="Capteurs vérifiés. Le moteur et les sondes seront contrôlés au lancement.";
                }catch(Exception e){
                    eta.Text=e.Message;
                    repair.Content=correction==p?"Rétablir le choix":"Préparer le témoin A";
                    repair.Visibility=Visibility.Visible;
                }
                hunterBusy=false;control();return false;
            };
            begin.Click+=async(s,e)=>{await preflight(true);};verify.Click+=async(s,e)=>{await preflight(false);};
            stop.Click+=(s,e)=>{try{File.WriteAllText(Path.Combine(hunterDir,"stop"),"");stop.IsEnabled=false;eta.Text="Arrêt de la collecte. La partie reste ouverte.";}catch(Exception ex){eta.Text=ex.Message;}};
            hunterTimer=new DispatcherTimer{Interval=TimeSpan.FromSeconds(1)};
            hunterTimer.Tick+=(s,e)=>{
                string d=hunterDir;if(d==null)return;
                string msg=Hunter23.Read(Path.Combine(d,"etat.txt")),bad=Hunter23.Read(Path.Combine(d,"erreur.txt"));
                bool done=File.Exists(Path.Combine(d,"termine"));
                string actual=Hunter23.Read(Path.Combine(d,"ready"));
                if(active!=null && actual!=""){
                    var parts=actual.Split('|');
                    if(parts.Length==5 && R2Contrat.Valide(parts[0]) && parts[0]==active.Commande && parts[1]==R2Contrat.Version &&
                        parts[2]==(active.Court?"PC43-R2-1112":"PC43") && parts[3]==(active.Niveau==4?"1":"0") && parts[4]==C23Embarque.Collector)
                        intent.Text="Confirmé   /   "+active.Titre+"    •    Series "+active.Serie+"    •    "+active.Presentation+"    •    "+parts[2]+"    •    Collecteur "+parts[1];
                    else intent.Text="Demandé « "+active.Commande+" », reçu « "+(R2Contrat.Valide(parts[0])?parts[0]:"non conforme")+" ».";
                }
                if(!done && bad==""&&hunterProc!=null && hunterProc.HasExited&&!File.Exists(Path.Combine(d,"exit")))bad="Démarrage refusé par le contrôle PC43 ("+hunterProc.ExitCode+").";
                if(!done && bad==""){
                    if(msg!="")eta.Text=msg;
                    Show23(active!=null&&active.Hud&&msg!=""&&!msg.StartsWith("Collecte terminée"),msg);return;
                }
                Show23(false,"");hunterTimer.Stop();hunterBusy=false;stop.IsEnabled=false;
                control();
                string result=Hunter23.Read(Path.Combine(d,"resultat-r2.txt"));
                if(bad!=""){
                    eta.Text=bad;repair.Visibility=Visibility.Visible;repair.Content="Rétablir le choix";
                    correction=active??chosen;
                }else if(active!=null&&active.Court){
                    string expected=active.Niveau==3?"A valide":"B valide";
                    bool valid=result.Split('\n')[0].Trim()==expected;
                    eta.Text=!valid?(result==""?"Capture R2 incomplète. Les données restent disponibles.":result):
                        expected+(active.Niveau==3?" · Quitte le jeu puis choisis « A validé · préparer B ».":" · Consulte le rapport et vérifie la comparaison.");
                    if(!valid){repair.Visibility=Visibility.Visible;repair.Content="Préparer le même passage";correction=active;}
                }else eta.Text="Collecte terminée. Les données sont consultables dans Mes audits.";
                if(done){list();updateGuide();Dire("Performance Hunter   •   Rapport local disponible.");}
                active=null;
                if(hunterProc!=null)hunterProc.Dispose();hunterProc=null;
            };
            list();
            if(Directory.Exists(ProfilHunter.Racine)){
                string running=history().Where(x=>File.Exists(Path.Combine(x,"collector"))&&!File.Exists(Path.Combine(x,"termine"))&&!File.Exists(Path.Combine(x,"erreur.txt"))).OrderByDescending(x=>x).FirstOrDefault();
                int num;
                if(running!=null&&int.TryParse(Hunter23.Read(Path.Combine(running,"collector")),out num)){
                    try{using(var h=Process.GetProcessById(num)){
                        if(!h.HasExited&&h.ProcessName=="python" && Math.Abs((h.StartTime-File.GetCreationTime(Path.Combine(running,"collector"))).TotalSeconds)<90){
                            string cmd=Hunter23.Read(Path.Combine(running,"traitement.txt"));
                            if(R2Contrat.Valide(cmd)){
                                active=ProfilHunter.Lire(cmd.Split(' ')[3],cmd,cmd.StartsWith("court-")||chosen.Hud);
                                if(active!=null)intent.Text="Capture en cours   /   "+active.Titre+"    •    Series "+active.Serie+"    •    "+active.Presentation;
                            }
                            hunterBusy=true;hunterDir=running;control();
                            stop.IsEnabled=true;hunterTimer.Start();
                        }
                    }}catch(ArgumentException){}catch(InvalidOperationException){}
                }
            }

            var compare=Ui.Bouton("Comparer",()=>{
                if(a.SelectedIndex<0||b.SelectedIndex<0||a.SelectedIndex==b.SelectedIndex){comparison.Text="Sélectionne deux relevés distincts.";return;}
                string lhs=sessions[a.SelectedIndex],rhs=sessions[b.SelectedIndex];
                string lx=Hunter23.Read(Path.Combine(lhs,"traitement.txt")),rx=Hunter23.Read(Path.Combine(rhs,"traitement.txt"));
                if(lx.StartsWith("court-")||rx.StartsWith("court-")){
                    if(!R2Contrat.Valide(lx)||!R2Contrat.Valide(rx)||!R2Pair23(lhs,rhs,lx,rx)){
                        comparison.Text="Comparaison R2 impossible. Sélectionne un A et un B valides sur la même série avec la même API.";return;
                    }
                    if(lx.StartsWith("court-b")){var tmp=lhs;lhs=rhs;rhs=tmp;}
                }
                var left=Hunter23.Read(Path.Combine(lhs,"comparaison.txt")).Split('\n');var right=Hunter23.Read(Path.Combine(rhs,"comparaison.txt")).Split('\n');
                comparison.Text="A  /  "+string.Join("    ·    ",left)+"\nB  /  "+string.Join("    ·    ",right)+"\nVérifie la charge, le cache et le profil. Le coût des sondes est distinct du gain moteur.";
            });
            hunterView=Ui.Pile(Ui.Titre("HNH Performance Hunter",Ui.Txt("01   •   Configure ta capture     /     02   •   Joue     /     03   •   Explore le rapport",14,"Texte",true)),
              Ui.Carte(Ui.Txt("Diagnostic PC43 R2    •    SERIES "+series+"    /    SOLO    •    SANS GÉNÉRATION",15,"Accent",true),
                Ui.Note("Le chronomètre avance en jeu au premier plan. La partie continue après l’analyse. Progression sur une copie privée, sans retour automatique vers ta sauvegarde."),
                Ui.Rangee(guide,quickA,quickB,restore),intent,
                Ui.Rangee(Choice23("CAPTURE",level),Choice23("JEU EFFECTIF",duration),Choice23("PRÉSENTATION",api),Choice23("REPÈRE",keys)),
                note,Ui.Rangee(hud),Ui.Rangee(begin,stop,verify,repair),eta,state,
                Ui.Note("Touche seule   Saccade    /    Ctrl   Flou    /    Maj   Point noir    /    Alt   Texture manquante\nCtrl + Maj   Scintillement    /    Ctrl + Alt   Caméra    /    Maj + Alt   Commande    /    Les trois   Autre")),
              Ui.Carte(Ui.Txt("MES AUDITS    /    LOCAL",15,"Accent",true),Ui.RangeeCentree(a,b,compare),comparison,info,Ui.Rangee(report,graphs,archive,folder)));
            return hunterView;
        }
        static bool R2Pair23(string x,string y,string a,string b){
            if(a.StartsWith("court-b"))return b.StartsWith("court-a")&&R2Pair23(y,x,b,a);
            return a.StartsWith("court-a") && a.Replace("court-a","court-b")==b &&
                Hunter23.Read(Path.Combine(x,"resultat-r2.txt")).Split('\n')[0].Trim()=="A valide" &&
                Hunter23.Read(Path.Combine(y,"resultat-r2.txt")).Split('\n')[0].Trim()=="B valide";
        }
        static void graphEnable23(bool on,params Control[] widgets){foreach(var ctl in widgets)ctl.IsEnabled=on;}
    }
}
