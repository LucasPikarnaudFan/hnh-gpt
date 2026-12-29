// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Windows.Markup;
using System.Collections.Generic;
using System.Web.Script.Serialization;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;

namespace Hnh {
 internal sealed partial class DuoSetup {
  const string PcName="pc-c36.ini";
   // The hardware helper is local, version-pinned and has no network code.
   // Return no detail on a failed check. The engine can still choose its own budgets.
   internal static string HardwareSummary(VersionDuo selected=null){
    try{
     var root=(selected==VersionDuo.R3?selected:VersionDuo.Actuelle).Base;
     var d=Path.Combine(root,"Outils");
     var file=Path.Combine(d,"HNH-Config.exe");
     Plain(root);Plain(d);Plain(file);
     if(Directory.GetFiles(d).Any(n=>Path.GetExtension(n).Equals(".dll",StringComparison.OrdinalIgnoreCase)))return null;
     if(new FileInfo(file).Length>1024*1024||DuoFiles.Hash(file)!="72433a6b2dcf80448d0bfc53dfd3621977b9dbd8c8ab8e7f3bf50df5c1d74e57")return null;
     var info=new System.Diagnostics.ProcessStartInfo(file,"--scan"){
      WorkingDirectory=d,UseShellExecute=false,CreateNoWindow=true,RedirectStandardOutput=true,
      WindowStyle=System.Diagnostics.ProcessWindowStyle.Hidden};
     info.EnvironmentVariables["PATH"]=Environment.SystemDirectory;
     using(var proc=System.Diagnostics.Process.Start(info)){
      if(proc==null||!proc.WaitForExit(2500)||proc.ExitCode!=0)return null;
      var line=proc.StandardOutput.ReadToEnd().Trim();
      if(!Regex.IsMatch(line,@"\A36(?:-[0-9]{1,8}){8}\z"))return null;
      var a=Array.ConvertAll(line.Split('-'),int.Parse); Clarte43.RecordProbe(a[6],a[7]);
      string cpu=a[2]==0?"CPU auto":a[2]+" cœurs"+(a[3]>0&&a[3]<a[2]?" dont "+a[3]+" rapides":"");
      return cpu+"    ·    "+Math.Round(a[4]/1024.0)+" Gio RAM    ·    "+(a[6]>0?Math.Round(a[6]/1024.0)+" Gio VRAM":"GPU auto");
     }
    }catch(SystemException){return null;}
   }
  internal static bool ValidPc(string series,string code){
   return (series=="X"||series=="S") && code!=null && Regex.IsMatch(code,@"\A"+series+@"-[01]{6}-[01]-[0-4]-[0-6]-[0-6]-(20|30|40|60)\z");
  }
  internal string[] Selection(string series){
   var control=new[]{series+"-000000-0-0-0-0-60","fixed"};
   try{
    string dir=Profile(Home,series),p=Path.Combine(dir,PcName);
    bool old=!File.Exists(p);
    if(old){
     p=Path.Combine(dir,"pc-c35.ini");
     if(!File.Exists(p))return new[]{series+"-111111-0-0-0-0-60","auto"};
    }
    Plain(Home);Plain(dir);Plain(p);
    if(new FileInfo(p).Length>64)return control;
    var parts=File.ReadAllText(p,Encoding.ASCII).Split('|');
    if(old&&parts.Length==1&&ValidPc(series,parts[0]))return new[]{parts[0],"fixed"};
    if(!old&&parts.Length==2&&ValidPc(series,parts[0])&&new[]{"auto","latency","fixed"}.Contains(parts[1]))return parts;
   }catch(IOException){}catch(UnauthorizedAccessException){}
   return control;
  }
  internal string ReadPc(string series){return Selection(series)[0];}
  internal void WritePc(string series,string code,string schedule="fixed"){
   if(!ValidPc(series,code)||!new[]{"auto","latency","fixed"}.Contains(schedule))throw new InvalidDataException("Profil PC incorrect.");
   code+="|"+schedule;
   string dir=Profile(Home,series);
   Make(Home);if(dir!=Home)Make(dir);
   string target=Path.Combine(dir,PcName),tmp=target+"."+Guid.NewGuid().ToString("N")+".tmp";
   using(var stream=new FileStream(tmp,FileMode.CreateNew,FileAccess.Write,FileShare.None)){
    var data=Encoding.ASCII.GetBytes(code);stream.Write(data,0,data.Length);stream.Flush(true);
   }
   try{
    if(File.Exists(target)){Plain(target);File.Replace(tmp,target,null);}
    else File.Move(tmp,target);
   }finally{if(File.Exists(tmp))File.Delete(tmp);}
  }
 }
 internal sealed partial class DuoWindow {
  static readonly string[] PcModules={"Envoi CPU","Transferts GPU","Lectures SSD","Pipelines","Plages mémoire","Sommets"};
  static readonly string[] PcNotes={
   "Sépare les compteurs du fil d’envoi pour réduire la contention.",
   "Adapte le premier bloc aux petites demandes et réutilise les fins de bloc disponibles.",
   "Réutilise les lecteurs ouverts avec huit emplacements exclusifs par fichier.",
   "Regroupe le préchargement historique par lots de huit, avec priorité aux demandes actives.",
   "Écarte les blocs sans intersection et repasse en lecture simple si les plages se recouvrent trop.",
   "Parcourt les entrées actives du masque des sommets en conservant l’ordre des opérations."
  };
  static readonly string[] Scalers={"Auto","DLSS","FSR","XeSS","Désactivée"};
  static readonly string[] Modes={"Auto","Qualité","Équilibré","Performance","Natif / DLAA","Ultra qualité","Ultra performance"};
  static readonly string[] Edges={"Auto","Aucune","20 %","35 %","50 %","65 %","80 %"};
  static readonly string[] Caps={"60","40","30","20"};
  static string EngineMode(string mask){return mask=="111111"?"PC optimisé":mask=="000000"?"Témoin":"Personnalisé";}
  static readonly string[] Profiles={"auto","latency","fixed"};
  static readonly string[] Labels={"Adaptatif","Latence","Fixe 1.9.41"};
  static string Name36(string mask,string mode){
   int i=Array.IndexOf(Profiles,mode);
   return mask=="111111"&&i>=0?Labels[i]:EngineMode(mask);
  }
  System.Threading.Tasks.Task<string> capabilities;
  void ShowHardware(TextBlock label){
   if(capabilities==null)capabilities=System.Threading.Tasks.Task.Run(()=>DuoSetup.HardwareSummary(version));
   var ui=Dispatcher;
   capabilities.ContinueWith(task=>{
    if(ui.HasShutdownStarted||ui.HasShutdownFinished)return;
    string result=task.Status==System.Threading.Tasks.TaskStatus.RanToCompletion?task.Result:null;
    ui.BeginInvoke(new Action(()=>{
     if(body.Children.Contains(label))label.Text=result??"Détection partielle    ·    Repli sur les réglages du moteur";
    }));
   },System.Threading.Tasks.TaskScheduler.Default);
  }
  string PcInfo(){
   var selected=setup.Selection(serie);var p=selected[0].Split('-');
   var video=new DuoVideo42(serie,setup.Home,selected[0]);
   return Name36(p[1],selected[1])+"   ·   "+p[6]+" FPS réels max   ·   "+video.Summary+(p[2]=="1"?"   ·   Sonde active":"");
  }
  internal static void StyleChoix42(ComboBox box){
   if(!SystemParameters.HighContrast){
    box.Foreground=white;box.Background=card;box.BorderThickness=new Thickness(0);
    box.Template=(ControlTemplate)XamlReader.Parse(@"<ControlTemplate xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' TargetType='ComboBox'>
     <Grid>
      <ToggleButton Focusable='False' ClickMode='Press' IsChecked='{Binding IsDropDownOpen,Mode=TwoWay,RelativeSource={RelativeSource TemplatedParent}}'>
       <ToggleButton.Template>
        <ControlTemplate TargetType='ToggleButton'>
         <Border x:Name='surface' Background='#172C54' CornerRadius='17' BorderBrush='#6687B4F0' BorderThickness='1'>
          <TextBlock Text='⌄' FontSize='17' Foreground='#8FC4FF' HorizontalAlignment='Right' VerticalAlignment='Center' Margin='0,0,10,5'/>
         </Border>
         <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='surface' Property='BorderBrush' Value='#8FC4FF'/></Trigger>
         </ControlTemplate.Triggers>
        </ControlTemplate>
       </ToggleButton.Template>
      </ToggleButton>
      <ContentPresenter Margin='11,4,30,4' Content='{TemplateBinding SelectionBoxItem}' IsHitTestVisible='False' VerticalAlignment='Center'/>
      <Popup Name='PART_Popup' Placement='Bottom' IsOpen='{TemplateBinding IsDropDownOpen}' AllowsTransparency='True' Focusable='False'>
       <Border Background='#0F2246' BorderThickness='1' BorderBrush='#6687B4F0' CornerRadius='14' Padding='4' MinWidth='{Binding ActualWidth, RelativeSource={RelativeSource TemplatedParent}}'>
        <ScrollViewer MaxHeight='270' CanContentScroll='True'><ItemsPresenter/></ScrollViewer>
       </Border>
      </Popup>
     </Grid>
     <ControlTemplate.Triggers>
       <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.5'/></Trigger>
       <Trigger Property='IsKeyboardFocusWithin' Value='True'><Setter Property='Foreground' Value='#8FC4FF'/></Trigger>
     </ControlTemplate.Triggers>
    </ControlTemplate>");
    var style=new Style(typeof(ComboBoxItem));
    style.Setters.Add(new Setter(Control.PaddingProperty,new Thickness(9,6,9,6)));
    style.Setters.Add(new Setter(Control.ForegroundProperty,white));
    style.Setters.Add(new Setter(Control.TemplateProperty,(ControlTemplate)XamlReader.Parse(@"<ControlTemplate xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' TargetType='ComboBoxItem'>
     <Border Name='edge' Background='Transparent' Padding='{TemplateBinding Padding}' CornerRadius='5'>
      <ContentPresenter/>
     </Border>
     <ControlTemplate.Triggers>
      <Trigger Property='IsSelected' Value='True'><Setter TargetName='edge' Property='Background' Value='#2E5C9E'/></Trigger>
      <Trigger Property='IsHighlighted' Value='True'><Setter TargetName='edge' Property='Background' Value='#33548A'/></Trigger>
     </ControlTemplate.Triggers>
    </ControlTemplate>")));
    box.ItemContainerStyle=style;
   }
  }
  ComboBox Choice(string title,string[] labels,int index,Grid grid,int col){
   var box=new ComboBox{ItemsSource=Langue.Liste(labels),SelectedIndex=index,FontSize=14,Padding=new Thickness(9,6,9,6),MinHeight=34,MaxDropDownHeight=295};
   StyleChoix42(box);
   System.Windows.Automation.AutomationProperties.SetName(box,title);
   var panel=new StackPanel{Margin=new Thickness(0,0,col==0?10:0,10)};
   var label=T(title,13,muted,true);label.Margin=new Thickness(0,0,0,4);
   panel.Children.Add(label);panel.Children.Add(box);
   grid.ColumnDefinitions.Add(new ColumnDefinition());Grid.SetColumn(panel,col);grid.Children.Add(panel);
   return box;
  }
  sealed class PcResult {
   public string code,role,when;
   public Dictionary<string,object> pc;
  }
  static object Part(Dictionary<string,object> map,string key){
   object v;return map!=null&&map.TryGetValue(key,out v)?v:null;
  }
  static string NumberOf(Dictionary<string,object> map,string key,string ending="",string fmt="0.0"){
   object value=Part(map,key);
   if(value==null||!(value is decimal||value is int||value is long||value is double))return "—";
   var n=Convert.ToDouble(value);
   return n>=0&&n<=1e9?n.ToString(fmt,System.Globalization.CultureInfo.GetCultureInfo("fr-FR"))+ending:"—";
  }
  static Dictionary<string,object> ReadMap(string path,int bound){
   var f=new FileInfo(path);
   if(!f.Exists||f.Length>bound||(f.Attributes&FileAttributes.ReparsePoint)!=0)return null;
   var parser=new JavaScriptSerializer{MaxJsonLength=bound,RecursionLimit=10};
   return parser.Deserialize<Dictionary<string,object>>(File.ReadAllText(path,Encoding.UTF8));
  }
  List<PcResult> LastSessions(){
   var list=new List<PcResult>();
   var history=new DirectoryInfo(Path.Combine(dir,"sessions"));
   if(!history.Exists||(history.Attributes&FileAttributes.ReparsePoint)!=0)return list;
   foreach(var f in history.EnumerateDirectories().Where(x=>Regex.IsMatch(x.Name,@"\A(hote|invite)-[a-zA-Z0-9]{6}\z")&&(x.Attributes&FileAttributes.ReparsePoint)==0).OrderByDescending(x=>x.CreationTimeUtc).Take(100)){
    if(list.Count>=10)break;
    try{
     var profile=ReadMap(Path.Combine(f.FullName,"profil-pc.json"),16384);
     string code=Part(profile,"code") as string;
     if(!DuoSetup.ValidPc(serie,code)||(Part(profile,"version") as string)!=version.Numero)continue;
     var report=ReadMap(Path.Combine(f.FullName,"bilan.json"),131072);
     var pc=Part(report,"pc") as Dictionary<string,object>;
     if(!true.Equals(Part(report,"lancementDemande"))||!1.Equals(Part(pc,"schema"))||Part(pc,"toutes")==null)continue;
     list.Add(new PcResult{pc=pc,code=code,when=f.CreationTime.ToString("dd/MM  HH:mm"),
       role=(Part(report,"mode") as string)=="temoin"?"Simulé":f.Name.StartsWith("hote-")?"Hôte":"Invité"});
    }catch(IOException){}catch(UnauthorizedAccessException){}catch(InvalidOperationException){}catch(ArgumentException){}
   }
   return list;
  }
  void ResultPage(){if(version!=null&&version.Recent&&!active&&!preparing)ShowResults(LastSessions(),0);}
  void ShowResults(List<PcResult> list,int view){
   Reset();
   Add(T("Mes résultats    /    Series "+serie,26,white,true));
   if(list.Count==0){
    Add(T("Aucune partie mesurée dans cette version.",18,cyan,true),
        T("Après une partie, retrouve ici les FPS réels, la mémoire et les ralentissements. Les tests de connexion seuls sont ignorés.",15,muted));
   }else{
    var keys=new[]{"jeu","dense_sans_extra","tres_dense","toutes"};
    Add(Row(Btn("En jeu",()=>ShowResults(list,0),view==0?cyan:null),Btn("Dense",()=>ShowResults(list,1),view==1?cyan:null),
        Btn("Très dense",()=>ShowResults(list,2),view==2?cyan:null),Btn("Tout",()=>ShowResults(list,3),view==3?cyan:null)));
    Add(T(new[]{"Au moins 1 000 dessins par image.","Au moins 8 000 dessins par image et aucune image supplémentaire comptée.",
      "Au moins 9 000 dessins par image, tous modes confondus.","Tous les passages, y compris les menus et les chargements."}[view]+" Une forte charge ne garantit pas la même scène.",13,muted));
    foreach(var item in list){
     var p=item.code.Split('-');
     var row=Part(item.pc,keys[view]) as Dictionary<string,object>;
     var container=new StackPanel();
     var edge=new Border{Child=container,CornerRadius=new CornerRadius(16),Padding=new Thickness(16,14,16,6),Margin=new Thickness(0,0,0,12),Background=card};
     container.Children.Add(T(item.when+"    ·    "+item.role+"    ·    "+Name36(p[1],Part(item.pc,"mode_pc") as string)+"    ·    "+p[6]+" max",14,white,true));
     var asked=(Part(item.pc,"video") as string??"").Split('-');
     if(asked.Length==3&&new[]{"dxgi","vkplus"}.Contains(asked[0])&&new[]{"fsr","dlss","off"}.Contains(asked[1])&&new[]{"off","2x","3x","4x"}.Contains(asked[2]))
      container.Children.Add(T("Demande au départ    ·    "+(asked[0]=="vkplus"?"Vulkan hybride":"DX12")+"    ·    "+
       (asked[1]=="off"?"Sans génération":(asked[1]=="dlss"?"DLSS-G":"FSR")+" ×"+asked[2][0]),13,muted));
     if(true.Equals(Part(item.pc,"partiel")))container.Children.Add(T("Trace partielle, certaines fenêtres sont absentes ou invalides.",13,alert));
     var comp=Part(item.pc,"comparaison") as Dictionary<string,object>;
     if(view==1&&comp!=null){
      var opt=Part(comp,"pc") as Dictionary<string,object>;
      var reference=Part(comp,"temoin") as Dictionary<string,object>;
      var tag=Part(comp,"profil") as string;
      string selectedLabel=tag=="latency"?"Latence":tag=="auto"?"Adaptatif":"PC";
      string refLabel=tag=="auto"||tag=="latency"?"Fixe":"Témoin";
      container.Children.Add(T(NumberOf(comp,"paires"," paires","0")+"    ·    "+selectedLabel+" "+NumberOf(opt,"fps"," FPS")+"    /    "+refLabel+" "+NumberOf(reference,"fps"," FPS"),14,pink,true));
     }
     var names=p[1]=="000000"?"Témoin":String.Join(", ",PcModules.Where((_,i)=>p[1][i]=='1'));
     var settings=Scalers[int.Parse(p[3])]+(p[3]=="4"?"":" / "+Modes[int.Parse(p[4])])+" au départ    ·    "+names;
     if((Part(item.pc,"visuel") as string??"v1")!="v1")settings=Scalers[int.Parse(p[3])]+" / graphismes modifiés   ·   "+names;
     var subtitle=T(settings,12,muted);subtitle.ToolTip=settings;container.Children.Add(subtitle);
     if(row==null)container.Children.Add(T("Aucun intervalle dans cette sélection.",15,muted));
     else{
      container.Children.Add(T(NumberOf(row,"fps_reels"," FPS réels")+"    ·    1 % bas   "+NumberOf(row,"bas_1_pct"," FPS")+"    ·    "+NumberOf(row,"duree_s"," s"),18,cyan,true));
      container.Children.Add(T("P95   "+NumberOf(row,"p95_ms"," ms")+"    ·    Intervalles ≥ 250 ms   "+NumberOf(row,"gels_250_ms","","0")+
        "    ·    Images ajoutées   "+NumberOf(row,"images_supplementaires","","0"),13,white));
      container.Children.Add(T("Images en 16,67 ms ou moins   "+NumberOf(row,"budget_60_pct"," %")+
        "    ·    Dessins omis   "+NumberOf(row,"compteur_dropped","","0"),13,white));
      if(!"0".Equals(NumberOf(row,"images_supplementaires","","0"))||!"0".Equals(NumberOf(row,"compteur_dropped","","0")))
           container.Children.Add(T("Images ajoutées ou dessins omis. Les fenêtres concernées sont exclues des comparaisons.",13,alert));
      container.Children.Add(T("RAM résidente   "+NumberOf(Part(row,"ram_residente_mio") as Dictionary<string,object>,"moy"," Mio","0")+
        "    ·    VRAM locale   "+NumberOf(Part(row,"vram_locale_mio") as Dictionary<string,object>,"moy"," Mio","0"),13,muted));
      if(p[2]=="1")container.Children.Add(T("Délai des commandes jusqu’à la carte graphique, médiane de la partie   "+
        NumberOf(Part(item.pc,"lecture_fin_gpu") as Dictionary<string,object>,"p50_ms"," ms"),13,muted));
     }
     Add(edge);
    }
    Add(T("Les tirets signalent une mesure indisponible. Les moyennes mémoire portent sur les relevés récents disponibles. Les FPS excluent les images générées.",13,muted));
   }
   Add(Btn("Retour au salon",()=>Home(tab),pink));
  }
  void PcPage(){EditPc(false);}
  void EditPc(bool joining){
   if((version==null||!version.Recent)||active||preparing)return;
   if(joining&&(guestCode==null||preview!="partie"))return;
   Reset();
   string chosen=serie;
   Action back=()=>{if(joining)GuestPreview();else Home(tab);};
   var initial=setup.Selection(chosen);var p=initial[0].Split('-');
   int selected=Array.IndexOf(Profiles,initial[1]);
   var modes=new Button[3];
   var info=T("",13,muted);
   var hardware=T("Détection du matériel…",14,cyan,true);
   var state=p[1].Select(x=>x=='1').ToArray();
   var title=T("",15,cyan,true);
   var buttons=new Button[6];
   var defaults=Btn("PC optimisé",()=>{});
   var reference=Btn("Témoin",()=>{});
   Action redraw=()=>{
    var mask=String.Concat(state.Select(v=>v?"1":"0"));
    title.Text=Name36(mask,Profiles[selected])+"    ·    "+state.Count(v=>v)+" sur 6";
    for(int j=0;j<3;j++){
     bool on=mask=="111111"&&j==selected;
     modes[j].Background=on?Sunset():card;modes[j].Foreground=on?B("#1B2A44"):white;
    }
    info.Text=mask!="111111"?"Répartition fixe. Choisir un profil ci-dessus réactive les six optimisations.":
      selected==0?"Ajuste les tâches de fond aux cœurs disponibles et à la mémoire libre.":
      selected==1?"Limite la compilation de fond sur les gros CPU. Certains chargements peuvent durer plus longtemps.":
      "Reprend les réglages de la 1.9.41. La qualité d’image reste identique entre profils.";
    for(int i=0;i<6;i++){
     buttons[i].Content=(state[i]?"✓  ":"+  ")+Langue.F(PcModules[i]);
     buttons[i].Foreground=state[i]?cyan:muted;
     buttons[i].Background=state[i]?B("#24487F"):card;
     System.Windows.Automation.AutomationProperties.SetName(buttons[i],Langue.F(PcModules[i])+(state[i]?" activé":" désactivé"));
    }
    defaults.Background=mask=="111111"?Sunset():card;defaults.Foreground=mask=="111111"?B("#1B2A44"):white;
    reference.Background=mask=="000000"?Sunset():card;reference.Foreground=mask=="000000"?B("#1B2A44"):white;
   };
   for(int i=0;i<3;i++){
    int j=i;
    modes[i]=Btn(Labels[i],()=>{selected=j;for(int z=0;z<6;z++)state[z]=true;redraw();});
    modes[i].MinHeight=38;modes[i].FontSize=14;
   }
   defaults.MinHeight=reference.MinHeight=34;defaults.FontSize=reference.FontSize=13;
   defaults.Click+=(s,e)=>{for(int i=0;i<6;i++)state[i]=true;redraw();};
   reference.Click+=(s,e)=>{for(int i=0;i<6;i++)state[i]=false;redraw();};
   for(int i=0;i<6;i++){
    int j=i;
    var b=Btn("",()=>{state[j]=!state[j];redraw();});
    b.FontSize=13;b.MinHeight=36;b.Padding=new Thickness(4,4,4,4);b.ToolTip=PcNotes[i];buttons[i]=b;
   }
   redraw();
   Add(T("Réglages PC    /    Series "+chosen,26,white,true),
       T("Duo "+version.Numero+"   •   Profil local",14,muted,true));
   if(joining)ShowCountdown();
   const string invalidName="Utilise 1 à 16 lettres sans accent, chiffres, tirets (-) ou tirets bas (_).";
   Func<string,string,string,TextBox> nameField=(caption,initialText,note)=>{
    var field=new TextBox{MaxLength=16,Text=initialText,FontSize=15,
       Background=card,Foreground=white,CaretBrush=cyan,BorderBrush=muted,Padding=new Thickness(10,6,10,6),
       Margin=new Thickness(0,0,0,5),IsUndoEnabled=false};
    System.Windows.Automation.AutomationProperties.SetName(field,caption);
    System.Windows.Automation.AutomationProperties.SetHelpText(field,note);
    var hint=T(note,13,muted);
    field.TextChanged+=(sender,args)=>{
     bool valid=DuoNom42.Valide(field.Text);
     hint.Text=valid?note:invalidName;hint.Foreground=valid?muted:alert;
     field.BorderBrush=valid?muted:alert;
    };
    Add(T(caption,15,white,true),field,hint);
    return field;
   };
   var online=nameField(DuoNom42.PseudoLabel,DuoNom42.LirePseudo(chosen,setup.Home),
       "Ton partenaire compatible reçoit ce pseudo en partie. Laisse vide pour ne rien envoyer. 16 caractères maximum, sans accents ni espaces.");
   var friend=nameField(DuoNom42.Label,DuoNom42.Lire(chosen,setup.Home),
       "Ce nom reste sur ton PC et sert si ton ami ne partage pas de pseudo. Par défaut, le radar affiche Joueur1 ou Joueur2.");
   var video=new DuoVideo42(chosen,setup.Home,initial[0]);
   var videoGrid=new Grid();
   var route=Choice("Présentation principale",DuoVideo42.Routes,video.RouteIndex,videoGrid,0);
   var generation=Choice("Génération d’images",video.Labels,video.GenerationIndex,videoGrid,1);
   var videoNote=T("",13,muted);
   var grid1=new Grid();var grid2=new Grid();
   var up=Choice("Reconstruction",Scalers,int.Parse(p[3]),grid1,0);
   var mode=Choice("Qualité",Modes,int.Parse(p[4]),grid1,1);
   var edge=Choice("Netteté",Edges,int.Parse(p[5]),grid2,0);
   var cap=Choice("Plafond de FPS réels",Caps,Array.IndexOf(Caps,p[6]),grid2,1);
   Action refresh=()=>{
    bool reconstruction=up.SelectedIndex!=4;
    edge.IsEnabled=mode.IsEnabled=reconstruction;
    if(!reconstruction&&generation.SelectedIndex!=0)generation.SelectedIndex=0;
    generation.IsEnabled=reconstruction&&video.Labels.Length>1;
    bool dlss=(generation.SelectedItem as string??"").StartsWith("DLSS-G",StringComparison.Ordinal);
    bool hnh=(generation.SelectedItem as string??"").StartsWith("HNH FG",StringComparison.Ordinal);
    if(hnh&&route.SelectedIndex!=0){generation.SelectedIndex=0;videoNote.Text="HNH FG demande DirectX 12. Choisis DirectX 12 avant de sélectionner ×3 ou ×4.";return;}
    string help=!reconstruction?"Active la reconstruction pour générer des images.":
     !generation.IsEnabled?"Aucun générateur compatible détecté. Vérifie la carte et les modules installés.":
     hnh?"HNH FG expérimental · Deux ou trois images intermédiaires. Des défauts visuels et de la latence sont possibles.":
     dlss?"DLSS-G active Reflex. Garde la fenêtre de jeu au premier plan.":
     generation.SelectedIndex>0?"FSR ×2 ajoute une image par image réelle. La reconstruction reste indépendante.":
     "Le jeu démarrera sans génération. Tu peux modifier ce choix dans F10.";
    videoNote.Text=(route.SelectedIndex==1?"Vulkan hybride + présente les images rendues en DirectX 12. ":"")+help;
   };
   up.SelectionChanged+=(sender,args)=>refresh();
   route.SelectionChanged+=(sender,args)=>refresh();
   generation.SelectionChanged+=(sender,args)=>refresh();refresh();
   var latency=new CheckBox{Content="Mesurer la latence avec NVIDIA Reflex",IsChecked=p[2]=="1",Foreground=white,
      FontSize=15,Margin=new Thickness(0,5,0,7),VerticalContentAlignment=VerticalAlignment.Center};
   var graph=Visuel42.Choisir(chosen,setup.Home);StyleChoix42(graph);
   System.Windows.Automation.AutomationProperties.SetName(graph,"Préréglage graphique");
   Add(hardware,videoGrid,videoNote);
   if((version==VersionDuo.Pc43||version==VersionDuo.R3)){
    var off43=Btn("Sans génération",()=>{generation.SelectedIndex=0;refresh();});
    Action<string> net43=style=>{
     bool native=style=="native";
     if(up.SelectedIndex==0||up.SelectedIndex==4)up.SelectedIndex=Gpt.MaxCard.Value>=2?1:2;
     if(native&&chosen=="S"&&up.SelectedIndex!=1){Status("Sur Series S, le natif nécessite DLSS. Utilise Net et fluide avec les autres cartes.",alert);return;}
     mode.SelectedIndex=native?4:1;edge.SelectedIndex=native?0:3;generation.SelectedIndex=0;
     int tier=Clarte43.Current(chosen,null);
     bool tuned=style=="gpu"||style=="balance";
     graph.Tag=tuned?Clarte43.Profile(up.SelectedIndex==1,tier,style=="gpu"):Clarte43.Image(native,up.SelectedIndex==1);graph.SelectedIndex=3;refresh();
     if(tuned){Status((style=="gpu"?"Priorité FPS":"GPU adaptatif")+" · "+Clarte43.Label(tier)+" · Qualité sans génération. Enregistre pour appliquer.");return;}
     Status((native?"Natif · Charge GPU plus élevée. ":"Net et fluide · Qualité. ")+"Flous coupés, génération désactivée. Enregistre pour appliquer.");
    };
    var still43=Btn("Net et fluide",()=>net43("quality"));
    var native43=Btn("Netteté native",()=>net43("native"));
    var gpu43=Btn("Priorité FPS",()=>net43("gpu"));
    var smart43=Btn("GPU adaptatif",()=>net43("balance"));
    var clean43=Btn("Qualité ×2",()=>{
     int n=Array.FindIndex(video.Labels,t=>t.StartsWith("DLSS-G ×2",StringComparison.Ordinal));
     if(n<1)n=Array.FindIndex(video.Labels,t=>t.StartsWith("FSR ×2",StringComparison.Ordinal));
     if(n<1){Status("Aucun module ×2 compatible détecté.",alert);return;}
     if(up.SelectedIndex==4||up.SelectedIndex==0)up.SelectedIndex=video.Labels[n].StartsWith("DLSS")?1:2;
     mode.SelectedIndex=1;edge.SelectedIndex=2;
     var clean=new Dictionary<string,string>{{"motion_blur","off"},{"upscaler_mode","quality"},{"upscaler_sharpening","0.2"}};
     if(up.SelectedIndex==1)clean["upscaler_sharpener"]="rcas";
     graph.Tag=clean;graph.SelectedIndex=3;
     generation.SelectedIndex=n;refresh();
     Status("Profil Qualité ×2 sélectionné. Enregistre pour remplacer le préréglage graphique du Duo.");
    },cyan);
    clean43.IsEnabled=video.Labels.Length>1;
    Add(Row(still43,native43),Row(smart43,gpu43),Row(off43,clean43),T("GPU adaptatif ajuste les effets à ta carte et à la définition de sortie. Priorité FPS réduit aussi les ombres et les reflets. Profils expérimentaux sans génération.",13,muted));
   }
   if(video.Fallback)Add(T("Le réglage vidéo mémorisé est invalide ou indisponible. La génération reste coupée sur ce PC.",13,alert));
   ShowHardware(hardware);
   Add(grid1,grid2,Btn("Tous les modes",()=>Heritage42.EditerDuo(chosen,setup.Home)),
       T("Préréglage graphique",15,white,true),graph,
       Btn("Détails graphiques",()=>Visuel42.Editer(graph,chosen)),
       T("Un préréglage actif remplace la qualité et la netteté choisies ci-dessus. Le rendu au lancement dépend du pilote. Les ombres par ray tracing sont expérimentales.",13,muted),
       latency,T("Mesure jusqu’à la fin du calcul GPU si le pilote le permet. F10 reste disponible en jeu selon le mode et le pilote.",13,muted),
       T("Performances",16,white,true),Row(modes),info,Row(defaults,reference),title,
       Row(buttons[0],buttons[1],buttons[2]),Row(buttons[3],buttons[4],buttons[5]),
       Row(Btn("Annuler",back),Btn("Enregistrer",()=>{
        if((version==null||!version.Recent)||serie!=chosen||active||preparing)return;
        if(!DuoNom42.Valide(online.Text)){online.Focus();online.BringIntoView();return;}
        if(!DuoNom42.Valide(friend.Text)){friend.Focus();friend.BringIntoView();return;}
        if(new[]{up,mode,edge,cap,graph,route,generation}.Any(box=>box.SelectedIndex<0)){Status("Complète chaque réglage avant d’enregistrer.",alert);return;}
        string code=chosen+"-"+String.Concat(state.Select(v=>v?"1":"0"))+"-"+(latency.IsChecked==true?"1":"0")+"-"+up.SelectedIndex+"-"+mode.SelectedIndex+"-"+edge.SelectedIndex+"-"+Caps[cap.SelectedIndex];
        setup.WritePc(chosen,code,Profiles[selected]);
        try{video.Enregistrer(route.SelectedIndex,generation.SelectedIndex,code);}
        catch{Status("Profil PC enregistré. La présentation ou la génération n’a pas pu être enregistrée. Vérifie les modules et l’accès au dossier.",alert);return;}
        try{Visuel42.Enregistrer(graph,chosen,setup.Home);}
        catch{Status("Profil PC et vidéo enregistrés. Échec de l’enregistrement graphique. Vérifie le préréglage et l’accès au dossier.",alert);return;}
        try{DuoNom42.EnregistrerPseudo(chosen,setup.Home,online.Text);}
        catch{Status("Réglages enregistrés. Impossible de modifier ton pseudo en ligne. Vérifie le profil avant de rejoindre.",alert);return;}
        try{DuoNom42.Enregistrer(chosen,setup.Home,friend.Text);}
        catch{Status("Réglages enregistrés. Impossible de mémoriser le nom de ton ami dans ce profil.",alert);return;}
        back();Status("Réglages enregistrés pour la Series "+chosen+".");
       },pink)));
  }
 }
}
