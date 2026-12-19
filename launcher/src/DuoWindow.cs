// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Diagnostics;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Markup;
using System.Windows.Threading;
using System.Net.NetworkInformation;
using System.Net.Sockets;
using System.Collections.Generic;
using System.Web.Script.Serialization;

namespace Hnh {
 internal sealed partial class DuoWindow:Window {
  readonly string dir,node;
  readonly Func<bool,string,string> check;
  readonly StackPanel body=new StackPanel();
  readonly TextBlock notice=new TextBlock{TextWrapping=TextWrapping.Wrap,FontSize=14,LineHeight=21};
  readonly JavaScriptSerializer json=new JavaScriptSerializer{MaxJsonLength=8192,RecursionLimit=6};
  static readonly SolidColorBrush pink=B("#FF89B9"),cyan=B("#58E9E1"),white=B("#F6F5FF"),muted=B("#C3C7DA"),card=B("#202237"),alert=B("#FFD190");
  readonly ControlTemplate style=(ControlTemplate)XamlReader.Parse(@"<ControlTemplate xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' TargetType='Button'>
   <Border x:Name='edge' Background='{TemplateBinding Background}' Padding='{TemplateBinding Padding}' CornerRadius='10' BorderThickness='2' BorderBrush='Transparent'>
   <ContentPresenter HorizontalAlignment='Center' VerticalAlignment='Center'/></Border>
   <ControlTemplate.Triggers>
    <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='edge' Property='BorderBrush' Value='#99FFFFFF'/></Trigger>
    <Trigger Property='IsKeyboardFocused' Value='True'><Setter TargetName='edge' Property='BorderBrush' Value='White'/></Trigger>
    <Trigger Property='IsPressed' Value='True'><Setter TargetName='edge' Property='Opacity' Value='0.7'/></Trigger>
   </ControlTemplate.Triggers></ControlTemplate>");
  static SolidColorBrush B(string s){var b=new SolidColorBrush((Color)ColorConverter.ConvertFromString(s));b.Freeze();return b;}
  static TextBlock T(string s,double size,Brush ink,bool bold=false){return new TextBlock{Text=s,FontSize=size,Foreground=ink,FontWeight=bold?FontWeights.SemiBold:FontWeights.Normal,TextWrapping=TextWrapping.Wrap,Margin=new Thickness(0,0,0,8)};}
  Button Btn(string name,Action f,Brush color=null){
   var b=new Button{Content=name,FontSize=15,FontWeight=FontWeights.SemiBold,Background=color??card,Foreground=color==null?white:B("#111324"),Template=style,
    MinHeight=46,Padding=new Thickness(12,6,12,6),Margin=new Thickness(0,4,0,5),Cursor=System.Windows.Input.Cursors.Hand};
   b.Click+=(s,e)=>{try{f();}catch{Status("Impossible de terminer cette étape. Reviens à l’accueil du Duo pour réessayer.",alert);}};
   return b;
  }
  static Grid Row(params Button[] items){
   var g=new Grid{Margin=new Thickness(-4,0,-4,4)};
   for(int i=0;i<items.Length;i++){var b=items[i];g.ColumnDefinitions.Add(new ColumnDefinition());b.Margin=new Thickness(4,4,4,4);Grid.SetColumn(b,i);g.Children.Add(b);}
   return g;
  }
  void Add(params UIElement[] all){foreach(var item in all)body.Children.Add(item);}
  void Status(string text,Brush color=null){notice.Text=text??"";notice.Foreground=color??cyan;notice.Visibility=String.IsNullOrEmpty(text)?Visibility.Collapsed:Visibility.Visible;}
  void Reset(){
   body.Children.Clear();Status(null);
   if(SystemParameters.ClientAreaAnimation)body.BeginAnimation(OpacityProperty,new DoubleAnimation(.55,1,TimeSpan.FromMilliseconds(150)));
  }
  internal DuoWindow(string moduleDir,string nodePath,string baseDir,Func<bool,string,string> validate,bool guest=false,bool small=false){
   setup=new DuoSetup(baseDir);
   serie=small?"S":"X";dir=moduleDir;node=nodePath;check=validate;
   Title="HNH Duo  ·  C22-05  ·  RC3   ·   Series X + S";Width=Math.Min(670,SystemParameters.WorkArea.Width);Height=Math.Min(738,SystemParameters.WorkArea.Height);
   MinWidth=Math.Min(515,Width);MinHeight=Math.Min(420,Height);WindowStartupLocation=WindowStartupLocation.CenterScreen;UseLayoutRounding=true;
   FontFamily=new FontFamily("Segoe UI");Background=new LinearGradientBrush(B("#101424").Color,B("#22162D").Color,45);
   var panel=new StackPanel{Margin=new Thickness(30,26,30,22)};
   var badge=T("H N H     /     O N L I N E                                      RC3    •    DUO 05",13,cyan,true);
   var bar=new Border{Height=3,Background=new LinearGradientBrush(pink.Color,cyan.Color,0),Margin=new Thickness(0,2,0,16)};
   panel.Children.Add(badge);panel.Children.Add(bar);
   panel.Children.Add(body);notice.Margin=new Thickness(0,9,0,8);panel.Children.Add(notice);
   panel.Children.Add(new Border{Height=1,Background=B("#46425C"),Margin=new Thickness(0,14,0,12)});
   panel.Children.Add(T("Essai HNH à deux en jeu libre. La conduite et les indicateurs de combat sont expérimentaux. Histoire, dégâts et sauvegardes restent locaux.",13,muted));
   Content=new ScrollViewer{Content=panel,VerticalScrollBarVisibility=ScrollBarVisibility.Auto,HorizontalScrollBarVisibility=ScrollBarVisibility.Disabled};
   Closed+=(s,e)=>closed=true;
   Closing+=(s,e)=>{if(active){e.Cancel=true;if(inGame){Status("Ferme la partie normalement avant de fermer le salon.",alert);}else{closeAfter=true;Cancel();}}};
   tab=guest?1:0;if(NeedSetup())SetupPage();else Home(tab);
  }
  sealed class Route{
   internal string ip,name;internal int order;
   public override string ToString(){return name;}
  }
  static List<Route> Routes(){
   var list=new List<Route>();
   try{
    foreach(var a in NetworkInterface.GetAllNetworkInterfaces()){
     if(a.OperationalStatus!=OperationalStatus.Up||a.NetworkInterfaceType==NetworkInterfaceType.Loopback)continue;
     try{
      var props=a.GetIPProperties();
      foreach(var addr in props.UnicastAddresses.Where(x=>x.Address.AddressFamily==AddressFamily.InterNetwork)){
       var b=addr.Address.GetAddressBytes();
       if(!(b[0]==10||b[0]==192&&b[1]==168||b[0]==172&&b[1]>=16&&b[1]<=31||b[0]==100&&b[1]>=64&&b[1]<=127))continue;
       list.Add(new Route{ip=addr.Address.ToString(),name=a.Name+"   ·   "+addr.Address,order=props.GatewayAddresses.Any(g=>g.Address.AddressFamily==AddressFamily.InterNetwork)?0:1});
      }
     }catch(NetworkInformationException){}
    }
   }catch(NetworkInformationException){}
   return list.OrderBy(x=>x.order).ToList();
  }
  int tab; string selected,serie;
  bool byInternet=true,previewInternet;
  void SwitchTransport(bool value){byInternet=value;Home(0);}
  void ToggleSerie(){serie=serie=="X"?"S":"X";if(NeedSetup())SetupPage();else Home(tab);}
  const string Privacy="Internet utilise les relais de test iroh (n0). Le service voit ton adresse IP et le trafic chiffré. Une liaison directe peut révéler ton IP à ton ami.";

  void Home(int n){
   if(active)return;
   tab=n;invitation=guestCode=preview=null;Reset();
   var heading=new DockPanel{LastChildFill=true};
   var toggle=Btn("Series "+serie+"   ⇄",ToggleSerie);
   toggle.ToolTip="Changer de console sur ce PC uniquement";
   toggle.FontSize=14;toggle.MinHeight=37;toggle.Padding=new Thickness(12,2,12,2);
   DockPanel.SetDock(toggle,Dock.Right);heading.Children.Add(toggle);heading.Children.Add(T("Jouer à deux",30,white,true));
   Add(heading,
    Row(Btn("Héberger",()=>Home(0),n==0?cyan:null),Btn("Rejoindre",()=>Home(1),n==1?cyan:null),Btn("Tester seul",()=>Home(2),n==2?cyan:null)));
   if(n==0){
    Add(Row(Btn("Internet",()=>SwitchTransport(true),byInternet?pink:null),Btn("Réseau local ou VPN",()=>SwitchTransport(false),byInternet?null:pink)));
    var routes=byInternet?new List<Route>():Routes();var list=new ComboBox{ItemsSource=routes,FontSize=14,Padding=new Thickness(9,6,9,6),Margin=new Thickness(2,8,2,3)};
    list.SelectedIndex=routes.Count==0?-1:Math.Max(0,routes.FindIndex(x=>x.ip==selected));
    list.SelectionChanged+=(s,e)=>{selected=(list.SelectedItem as Route)?.ip;};
    Action<string> host=mode=>{
      if(byInternet){Start("hote",mode,null,null);return;}
      var r=list.SelectedItem as Route;
      if(r==null){Status("Aucun réseau privé disponible. Connecte ton PC au réseau de ton ami, puis clique sur Héberger.",alert);return;}
      selected=r.ip;Start("hote",mode,r.ip,null);
    };
    Add(T(byInternet?"Deux réseaux différents":"Même réseau privé",20,white,true),
        T("Copie l’invitation et envoie-la en privé. Comparez les six chiffres avant de lancer une partie.",15,muted),
        Btn(byInternet?"Créer l’invitation Internet":"Créer l’invitation locale",()=>host("partie"),pink),
        Btn("Tester la connexion à deux sans le jeu",()=>host("diagnostic")));
    if(byInternet)Add(T(Privacy,13,muted));
    else{
     Add(new Expander{Header="Réseau de l’hôte   ·   "+(routes.Count==0?"non détecté":"sélection automatique"),Content=list,Foreground=muted,FontSize=14,Margin=new Thickness(0,8,0,0)});
     if(routes.Count==0)Status("Aucun réseau privé détecté. Vérifie ta connexion locale ou ton VPN privé.",alert);
    }
   }else if(n==1){
    var input=new PasswordBox{FontSize=17,MaxLength=1810,Padding=new Thickness(12,10,12,10),Background=card,Foreground=white,CaretBrush=cyan,BorderBrush=B("#666787"),Margin=new Thickness(1,3,1,10)};
    System.Windows.Automation.AutomationProperties.SetName(input,"Invitation privée");
    Action read=()=>{string code=input.Password.Trim();if(code.Length<10||code.Length>1800||!System.Text.RegularExpressions.Regex.IsMatch(code,@"\AHNH[56]\.[A-Za-z0-9._-]+\z")){Status("Utilisez tous les deux le salon Duo C22-05 et copiez le code entier.",alert);return;}input.Clear();Start("apercu","",null,code);};
    Add(T("Tu as reçu une invitation ?",21,white,true),T("Colle le code de ton ami. Tu verras le type de session avant de te connecter.",15,muted),input,
     Btn("Coller l’invitation",()=>{try{var s=Clipboard.GetText().Trim();input.Password=s.Length<=1800?s:"";read();}catch{Status("Presse-papiers occupé. Colle le code avec Ctrl + V dans le champ.",alert);}},pink),
     Btn("Vérifier le code saisi",read));
    input.KeyDown+=(s,e)=>{if(e.Key==System.Windows.Input.Key.Enter){e.Handled=true;read();}};
   }else{
    Add(T("Contrôler ce PC",21,white,true),T("Vérifie les fichiers sans lancer le jeu, ou lance un essai à pied avec un partenaire simulé. Ta partie solo reste séparée.",15,muted),
     Btn("Vérifier les fichiers",()=>Start("controle","",null,null),cyan),Btn("Lancer le jeu avec un partenaire simulé",()=>Start("temoin","temoin",null,null)));
   }
   Add(Row(Btn("Dossier du jeu",()=>SetupPage()),Btn("Commandes du Duo",Help)));
   string why=check(!NeedSetup(),serie);
   if(!String.IsNullOrEmpty(why))Status(why,alert);
  }
  void Help(){
   Reset();
   Add(T("Commandes du Duo",28,white,true),
       T("VOITURE    /    EN JEU LIBRE",14,cyan,true),
       T("Choisissez le même modèle de voiture, vide et garé au même endroit dans les deux jeux. L’hôte monte au volant et attend.",15,muted),
       T("L’invité s’approche à pied, appuie sur Fin puis monte côté passager avant. Attendez la confirmation des deux places avant de rouler doucement. Arrêtez-vous avant de sortir.",15,white),
       T("DÉFI    /    ALLER-RETOUR",14,cyan,true),
       T("À moins de 10 m, l’hôte lance le défi avec Page précédente (PgUp). L’invité confirme avec PgUp au départ, à 80 m puis au retour. Page suivante (PgDn) interrompt le défi.",15,white),
       T("COMBAT    /    INDICATEURS",14,cyan,true),
       T("À pied, surveillez la santé et l’activité de l’autre joueur. Chacun garde ses ennemis et ses dégâts locaux.",15,muted),
       Btn("Retour au salon",()=>Home(tab),pink));
  }
  Process proc;
  bool active,inGame,closeAfter,cancelling,ok,finished;
  string invitation,guestCode,preview,finalText,role,modeName;
  void ShowProgress(string title,params Button[] actions){
   Reset();Add(T(title,26,white,true),T(modeName=="diagnostic"?"DIAGNOSTIC    /    SANS LE JEU":modeName=="partie"?"PARTIE    /    PROFIL SÉPARÉ":modeName=="temoin"?"PARTENAIRE SIMULÉ":"CONTRÔLE LOCAL",13,cyan,true));
   foreach(var b in actions)Add(b);
   if(!inGame&&!cancelling)Add(Btn("Annuler",Cancel));
  }
  void Cancel(){if(!active||inGame||cancelling)return;cancelling=true;ShowProgress("Fermeture du salon…");Send(new{action="annuler"});}
  void Send(object command){
   try{if(proc!=null){proc.StandardInput.WriteLine(json.Serialize(command));proc.StandardInput.Flush();}}
   catch{try{proc.StandardInput.Close();}catch{}Status("Le relais ne répond plus. Fin de la session en cours.",alert);}
  }
  void Copy(){
   if(invitation==null)return;
   try{Clipboard.SetText(invitation);Status("Invitation copiée. Envoie-la uniquement à ton ami en privé. Elle expire sous deux minutes.");}
   catch{Status("Le presse-papiers est occupé. Réessaie de copier l’invitation.",alert);}
  }
  void Event(string line){
   if(!active)return;
   try{
    if(line.Length>4096)throw new IOException();
    var d=json.Deserialize<Dictionary<string,object>>(line);
    Func<string,string> get=key=>d.ContainsKey(key)?d[key] as string:null;
    string name=get("event"),text=get("text");
    if(cancelling&&name!="fin"&&name!="jeu")return;
    switch(name){
     case "apercu":preview=get("mode");previewInternet=d.ContainsKey("internet")&&true.Equals(d["internet"]);break;
     case "invitation":
      invitation=get("code");ShowProgress("Invitation prête",Btn("Copier l’invitation",Copy,pink));break;
     case "status":Status(text);break;
     case "confirmation":
      invitation=null;ShowProgress("Vos numéros sont identiques ?",Btn("Oui, accepter mon ami",()=>{
       ShowProgress("Connexion…"); Send(new{action="accepter"});},pink));Status(text,white);break;
     case "connected":invitation=guestCode=null;ShowProgress("Vous êtes connectés");break;
     case "jeu":inGame=true;closeAfter=false;ShowProgress("Partie en cours");Status("Laisse ce salon ouvert. PgUp pour le défi, Fin pour choisir la voiture côté invité. Quitte le jeu normalement pour terminer.");break;
     case "erreur":Status(text,alert);break;
     case "fin":finished=true;finalText=text;ok=d.ContainsKey("ok")&&true.Equals(d["ok"]);break;
    }
   }catch{Cancel();}
  }
  void End(int exit){
   active=false;inGame=false;invitation=null;cancelling=false;
   if(proc!=null){proc.Dispose();proc=null;}
   if(closeAfter){Close();return;}
   if(role=="apercu"&&exit==0&&(preview=="diagnostic"||preview=="partie")){
    Reset();bool diag=preview=="diagnostic";
    Add(T(diag?"Test de connexion":"Partie à deux",28,white,true),
     T(previewInternet?"INTERNET    •    SERIES "+serie:"RÉSEAU PRIVÉ    •    SERIES "+serie,14,cyan,true),
     T(previewInternet?Privacy:"Connexion au réseau privé de ton ami.",14,muted),
     T(diag?"Tu vas échanger des mouvements simulés pendant huit secondes. Le jeu reste fermé.":"Le jeu démarrera sur un profil neuf une fois le numéro confirmé par ton ami.",16,muted),
     Btn(diag?"Rejoindre le test":"Rejoindre et lancer le jeu",()=>Start("invite",preview,null,guestCode),pink),
     Btn("Retour",()=>Home(1)));
    return;
   }
   guestCode=null;Reset();bool success=exit==0&&finished&&ok;
   Add(T(success?"Terminé":"Salon fermé",27,white,true),
    T(finished?finalText:"Le relais s’est arrêté avant le résultat. Vérifie le dossier Duo et réessaie.",16,success?cyan:alert),
    Btn("Retour au Duo",()=>Home(tab),cyan));
  }
  bool preparing,closed;
  void Start(string action,string mode,string host,string code){
   if(active||preparing||closed)return;
   bool game=action=="controle"||mode=="partie"||mode=="temoin";
   var issue=check(game,serie);
   if(!String.IsNullOrEmpty(issue)){SetupPage(issue,true);return;}
   if(game){PrepareGame(action,mode,host,code);return;}
   StartRelay(action,mode,host,code,false);
  }
  async void PrepareGame(string action,string mode,string host,string code){
   string selectedSerie=serie;
   preparing=true;body.IsEnabled=false;
   Status("Préparation et vérification du moteur HNH Duo…");
   try{
    await Task.Run(()=>MoteurDuo.Preparer(selectedSerie));
    if(closed)return;
    var issue=check(true,selectedSerie);
    if(issue!=null){Status(issue,alert);return;}
    StartRelay(action,mode,host,code,true);
   }catch(InvalidDataException e){Status(e.Message,alert);}
    catch{Status("Préparation du Duo impossible. Vérifie l’espace libre, les droits et les fichiers de la coop.",alert);}
   finally{preparing=false;body.IsEnabled=true;}
  }
  void StartRelay(string action,string mode,string host,string code,bool game){
   object ephemeral=null,partner=null;
   if(action=="hote"||action=="invite"||action=="temoin"){
    try{ephemeral=DuoIdentity.Create(action=="invite");if(action=="temoin")partner=DuoIdentity.Create(true);}
    catch{Status("Windows ne peut pas créer la session privée. Vérifie .NET Framework 4.8.",alert);return;}
   }
   var p=new ProcessStartInfo(node,"salon.cjs"){WorkingDirectory=dir,UseShellExecute=false,CreateNoWindow=true,WindowStyle=ProcessWindowStyle.Hidden,
    RedirectStandardInput=true,RedirectStandardOutput=true,RedirectStandardError=true,StandardOutputEncoding=Encoding.UTF8,StandardErrorEncoding=Encoding.UTF8};
   foreach(var k in p.EnvironmentVariables.Keys.Cast<string>().Where(k=>new[]{"LARP_","VICTORY_","HNH_","C22_","NODE_","OPENSSL_","SSLKEYLOGFILE"}.Any(pre=>k.StartsWith(pre,StringComparison.OrdinalIgnoreCase))).ToArray())
    p.EnvironmentVariables.Remove(k);
   p.EnvironmentVariables["HNH_DUO_INSTALL"]=setup.Root(serie);
   p.EnvironmentVariables["PATH"]=Environment.SystemDirectory+";"+Environment.GetFolderPath(Environment.SpecialFolder.Windows)+(game?";"+DuoSetup.CoopBin:"");
   try{
    proc=Process.Start(p);
   }catch{Status("Impossible de démarrer le relais local. Vérifie que le dossier Duo est complet et accessible.",alert);return;}
   active=true;finished=ok=inGame=cancelling=closeAfter=false;finalText=preview=invitation=null;guestCode=action=="apercu"?code:null;
   role=action;modeName=mode;ShowProgress(action=="apercu"?"Lecture de l’invitation…":action=="controle"?"Contrôle en cours…":"Préparation du salon…");
   var child=proc;
   Task.Run(async ()=>{
    int rc=-1;
    try{
     var drain=child.StandardError.BaseStream.CopyToAsync(Stream.Null);
     string line;
     while((line=await child.StandardOutput.ReadLineAsync().ConfigureAwait(false))!=null){
      string message=line;Dispatcher.Invoke(()=>Event(message));
     }
     await drain.ConfigureAwait(false);child.WaitForExit();rc=child.ExitCode;
    }catch{try{child.StandardInput.Close();}catch{}}
    Dispatcher.Invoke(()=>End(rc));
   });
   bool internet=(action=="hote"&&host==null&&byInternet)||(action=="invite"&&previewInternet);
   if(internet)Send(new{action,mode,code,serie,internet,ephemeral,partner});
   else Send(new{action,mode,host,code,serie,internet,ephemeral,partner});
  }
  internal static string Runtime(string node){
   if(!File.Exists(node))return "Node.js 24 x64 est absent. Installe-le dans Program Files pour utiliser le Duo.";
   try{if(FileVersionInfo.GetVersionInfo(node).FileMajorPart<24)return "Node.js 24 x64 ou plus récent est nécessaire.";}catch{return "Version de Node.js illisible.";}
   return null;
  }
 }
}
