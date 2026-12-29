// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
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
  string dir;
  string node {get{return DuoFiles.Node;}}
  VersionDuo version;
  readonly Border choice=new Border();
  string Check(bool play,string console){return DuoFiles.Check(dir,play,setup.Root(console),console,version);}
  void SelectVersion(VersionDuo next){
   if(active||preparing||next==version)return;
   string path;
   try{path=PaquetDuo.Preparer(next);if(next==VersionDuo.R3)PassifR3.SeedDuo();}
   catch(Exception e){if(version==null)throw;Status(e.Message,alert);return;}
   histoireHote=false;dir=path;version=next;setup=new DuoSetup(next.Home);
   Title="HNH Duo  ·  "+next.Numero+"  ·  Series X + S";
   ForgetInvitations();
   choice.Child=Row(
    Btn("PC43 R3",()=>SelectVersion(VersionDuo.R3),next==VersionDuo.R3?cyan:null),
    Btn("PC43",()=>SelectVersion(VersionDuo.Pc43),next==VersionDuo.Pc43?cyan:null),
    Btn("1.9.42",()=>SelectVersion(VersionDuo.Commune),next==VersionDuo.Commune?cyan:null),
    Btn("1.9.40",()=>SelectVersion(VersionDuo.Precedente),next==VersionDuo.Precedente?cyan:null),
    Btn("1.9.39.1",()=>SelectVersion(VersionDuo.Compatible),next==VersionDuo.Compatible?cyan:null));
   foreach(Button b in ((Grid)choice.Child).Children){b.Padding=new Thickness(4,4,4,4);b.FontSize=13;}
   if(NeedSetup())SetupPage();else Home(tab);
  }
  readonly StackPanel body=new StackPanel();
  readonly Border noticeSlot=new Border();
  readonly TextBlock notice=new TextBlock{TextWrapping=TextWrapping.Wrap,FontSize=14,LineHeight=21};
  readonly JavaScriptSerializer json=new JavaScriptSerializer{MaxJsonLength=8192,RecursionLimit=6};
  static readonly SolidColorBrush pink=B("#F4F8FF"),cyan=B("#8FC4FF"),white=B("#F3F7FF"),muted=B("#B3C5E1"),card=B("#172C54"),alert=B("#FFD48E");
  readonly ControlTemplate style=(ControlTemplate)XamlReader.Parse(@"<ControlTemplate xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' TargetType='Button'>
   <Border x:Name='edge' Background='{TemplateBinding Background}' Padding='{TemplateBinding Padding}' CornerRadius='23' BorderThickness='2' BorderBrush='Transparent'>
   <ContentPresenter HorizontalAlignment='Center' VerticalAlignment='Center'/></Border>
   <ControlTemplate.Triggers>
    <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='edge' Property='BorderBrush' Value='#99FFFFFF'/></Trigger>
    <Trigger Property='IsKeyboardFocused' Value='True'><Setter TargetName='edge' Property='BorderBrush' Value='White'/></Trigger>
    <Trigger Property='IsPressed' Value='True'><Setter TargetName='edge' Property='Opacity' Value='0.7'/></Trigger>
   </ControlTemplate.Triggers></ControlTemplate>");
  static SolidColorBrush B(string s){var b=new SolidColorBrush((Color)ColorConverter.ConvertFromString(s));b.Freeze();return b;}
  static TextBlock T(string s,double size,Brush ink,bool bold=false){return new TextBlock{Text=s,FontSize=size,Foreground=ink,FontWeight=bold?FontWeights.SemiBold:FontWeights.Normal,TextWrapping=TextWrapping.Wrap,Margin=new Thickness(0,0,0,8)};}
  Button Btn(string name,Action f,Brush color=null){
   var b=new Button{Content=name,FontSize=15,FontWeight=FontWeights.SemiBold,Background=color==null?card:Sunset(),Foreground=color==null?white:B("#1B2A44"),Template=style,
    MinHeight=46,Padding=new Thickness(12,6,12,6),Margin=new Thickness(0,4,0,5),Cursor=System.Windows.Input.Cursors.Hand};
   var trans=new TranslateTransform();b.RenderTransform=trans;
   Action<double> over=y=>{
    if(!IsActive||inGame||!SystemParameters.ClientAreaAnimation||!Motion43.Enabled){
        trans.BeginAnimation(TranslateTransform.YProperty,null);trans.Y=0;return;}
    var a=new System.Windows.Media.Animation.DoubleAnimation(y,TimeSpan.FromMilliseconds(125)){
        EasingFunction=new System.Windows.Media.Animation.QuadraticEase{EasingMode=System.Windows.Media.Animation.EasingMode.EaseOut}};
    System.Windows.Media.Animation.Timeline.SetDesiredFrameRate(a,30);
    trans.BeginAnimation(TranslateTransform.YProperty,a);
   };
   b.MouseEnter+=(s,e)=>over(-2);b.MouseLeave+=(s,e)=>over(0);
   b.GotKeyboardFocus+=(s,e)=>over(-2);b.LostKeyboardFocus+=(s,e)=>over(0);
   b.Click+=(s,e)=>{try{f();}catch{Status("Impossible de terminer cette étape. Reviens à l’accueil du Duo pour réessayer.",alert);}};
   return b;
  }
  static Grid Row(params Button[] items){
   var g=new Grid{Margin=new Thickness(-4,0,-4,4)};
   for(int i=0;i<items.Length;i++){var b=items[i];g.ColumnDefinitions.Add(new ColumnDefinition());b.Margin=new Thickness(4,4,4,4);Grid.SetColumn(b,i);g.Children.Add(b);}
   return g;
  }
  void Add(params UIElement[] all){foreach(var item in all)body.Children.Add(item);}
  void Status(string text,Brush color=null){
   notice.FontSize=14;notice.LineHeight=21;notice.TextAlignment=TextAlignment.Left;
   notice.Text=(text??"").Replace("Commandes → fin GPU","Délai des commandes, jusqu’à la carte graphique");notice.Foreground=color??cyan;
   notice.Visibility=String.IsNullOrEmpty(text)?Visibility.Collapsed:Visibility.Visible;
   string pose=notice.Text;
   if(notice.IsLoaded&&notice.Visibility==Visibility.Visible&&(color==alert||preparing&&!active))
    Dispatcher.BeginInvoke(DispatcherPriority.Loaded,new Action(()=>{
     if(!closed&&notice.Text==pose)notice.BringIntoView();
    }));
  }
  void Reset(){
   StopCountdown();
   body.Children.Clear();Status(null);
   if(noticeSlot.Child==null)noticeSlot.Child=notice;
   var scroll=Content as ScrollViewer;if(scroll!=null)scroll.ScrollToTop();
   if(SystemParameters.ClientAreaAnimation)body.BeginAnimation(OpacityProperty,new DoubleAnimation(.55,1,TimeSpan.FromMilliseconds(150)));
  }
  internal DuoWindow(bool small){
   serie=small?"S":"X";
   Width=Math.Min(768,SystemParameters.WorkArea.Width);Height=Math.Min(894,SystemParameters.WorkArea.Height);
   MinWidth=Math.Min(565,Width);MinHeight=Math.Min(420,Height);WindowStartupLocation=WindowStartupLocation.CenterScreen;UseLayoutRounding=true;
   FontFamily=Ui.Police;Background=new LinearGradientBrush(B("#0D1F42").Color,B("#050B19").Color,75);
   var formes=new ResourceDictionary();
   foreach(var sorte in new[]{typeof(TextBox),typeof(CheckBox),typeof(System.Windows.Controls.Primitives.ScrollBar)})if(Ui.Theme.Contains(sorte))formes[sorte]=Ui.Theme[sorte];
   Resources=formes;
   var panel=new StackPanel{Margin=new Thickness(26,18,26,18)};
   var badge=Skyline42();
   var bar=new Border{Height=1,Background=B("#6687B4F0"),Margin=new Thickness(0,8,0,16)};
   panel.Children.Add(badge);panel.Children.Add(choice);panel.Children.Add(bar);
   panel.Children.Add(body);notice.Margin=new Thickness(0,9,0,8);noticeSlot.Child=notice;panel.Children.Add(noticeSlot);
   panel.Children.Add(new Border{Height=1,Background=B("#6687B4F0"),Margin=new Thickness(0,14,0,12)});
   panel.Children.Add(T("Version expérimentale. Les contrats et duels Duo nécessitent deux clients de la même version. Histoire de l’hôte partage le point de départ. La circulation et les scripts de mission restent propres à chaque PC.",13,muted));
   Content=new ScrollViewer{Content=panel,VerticalScrollBarVisibility=ScrollBarVisibility.Auto,HorizontalScrollBarVisibility=ScrollBarVisibility.Disabled};
   Closed+=(s,e)=>{closed=true;ForgetInvitations();};
   Closing+=(s,e)=>{
    if(!active&&!preparing)return;
    e.Cancel=true;
    if(opening){Status("Windows démarre la partie. Garde le salon ouvert pendant cette étape.",alert);return;}
    if(inGame){Status("Quitte la partie normalement avant de fermer le salon.",alert);return;}
    closeAfter=true;
    if(preparing&&!active)Status("Fermeture à la fin de la vérification. Le jeu restera fermé.");
    else Cancel();
   };
   tab=small?1:0;SelectVersion(VersionDuo.R3);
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
  bool reprendreSoloInvite=true;
  string repriseInviteInfo;
  bool histoireHote;
  void SwitchTransport(bool value){byInternet=value;Home(0);}
  void ToggleSerie(){histoireHote=false;serie=serie=="X"?"S":"X";if(NeedSetup())SetupPage();else Home(tab);}
  const string Privacy="Internet utilise les relais de test iroh (n0). Le service voit ton adresse IP et le trafic chiffré. Une liaison directe peut révéler ton IP à ton ami.";

  void Home(int n){
   if(active||preparing)return;
   if(n!=tab)histoireHote=false;
   tab=n;ForgetInvitations();Reset();
   var heading=new DockPanel{LastChildFill=true};
   var toggle=Btn("Series "+serie+"   ⇄",ToggleSerie);
   toggle.ToolTip="Changer de console sur ce PC uniquement";
   toggle.FontSize=14;toggle.MinHeight=37;toggle.Padding=new Thickness(12,2,12,2);
   DockPanel.SetDock(toggle,Dock.Right);heading.Children.Add(toggle);heading.Children.Add(T("Jouer à deux",30,white,true));
   Add(heading,
    Row(Btn("Héberger",()=>Home(0),n==0?cyan:null),Btn("Rejoindre",()=>Home(1),n==1?cyan:null),Btn("Tester seul",()=>Home(2),n==2?cyan:null)));
   if(version!=null&&version.Recent){
    if(version==VersionDuo.R3 && n!=2){
     Add(T(RepriseR3.Texte(serie,n==0?"hote":"invite"),14,cyan,true),
         T(RepriseR3.Destination(serie,true),13,muted));
     var partager=new CheckBox{Content=n==0?"Histoire de l’hôte   ·   Partager mon point Duo":"Histoire de l’hôte   ·   Suivre mon ami",
        IsChecked=histoireHote,Foreground=cyan,FontSize=16,FontWeight=FontWeights.SemiBold,Margin=new Thickness(0,6,0,6)};
     var details=T(n==0?"Avec ton accord après vérification du numéro, ton ami reçoit une copie du point automatique. Réserve ce mode à une personne de confiance.":"Une copie du point de ton ami sera chargée dans une visite séparée. Il faut déjà un point automatique compatible sur ce PC. Tes réglages et tes sauvegardes personnelles restent sur ce PC.",14,white);
     Add(partager,T("Les deux joueurs doivent cocher cette option. Le point de départ est commun. Les missions ne sont pas synchronisées en continu.",13,muted),details);
     details.Visibility=histoireHote?Visibility.Visible:Visibility.Collapsed;
     var local=new StackPanel{Visibility=histoireHote?Visibility.Collapsed:Visibility.Visible};
     partager.Checked+=(s,e)=>{histoireHote=true;local.Visibility=Visibility.Collapsed;details.Visibility=Visibility.Visible;};
     partager.Unchecked+=(s,e)=>{histoireHote=false;local.Visibility=Visibility.Visible;details.Visibility=Visibility.Collapsed;};
     if(n==1){
      var option=new CheckBox{Content="Reprendre une copie de mon Solo "+serie+" comme invité",
         IsChecked=reprendreSoloInvite,Foreground=white,FontSize=15,FontWeight=FontWeights.SemiBold,
         Margin=new Thickness(0,4,0,6),VerticalContentAlignment=VerticalAlignment.Center};
      option.Checked+=(s,e)=>reprendreSoloInvite=true;
      option.Unchecked+=(s,e)=>reprendreSoloInvite=false;
      local.Children.Add(option);local.Children.Add(T(InviteLocalR3.Source(serie),14,cyan,true));local.Children.Add(
          T("Si tu as déjà une histoire Duo invité, elle reste prioritaire. Sinon, le Duo peut reprendre le Solo compatible de cette série et son cache sur ce PC. Aucune sauvegarde envoyée ou fusionnée.",13,muted));Add(local);
     }
    }
    Add(Row(Btn("Réglages PC",PcPage),Btn("Résultats",ResultPage)),T(PcInfo(),14,white,true));
    if(n!=2){
     var nick=DuoNom42.LirePseudo(serie,setup.Home);
     Add(T(nick.Length==0?"Aucun pseudo partagé. Choisis ton nom dans Réglages PC.":
       "Pseudo partagé en partie avec ton partenaire compatible   ·   "+nick,14,muted));
    }
   }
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
    Add(T(byInternet?"Inviter un ami sur Internet":"Inviter sur le même réseau privé",20,white,true),
        T("Crée l’invitation et envoie-la en privé. Dès que ton ami rejoint, comparez les six chiffres. Tu pourras alors lancer la partie sur les deux PC.",15,muted),
        Btn(byInternet?"Créer l’invitation Internet":"Créer l’invitation locale",()=>host("partie"),pink),
        Btn("Tester la connexion à deux sans le jeu",()=>host("diagnostic")));
    if(byInternet)Add(T(Privacy,13,muted));
    else{
     Add(new Expander{Header="Réseau de l’hôte   ·   "+(routes.Count==0?"non détecté":"sélection automatique"),Content=list,Foreground=muted,FontSize=14,Margin=new Thickness(0,8,0,0)});
     if(routes.Count==0)Status("Aucun réseau privé détecté. Vérifie ta connexion locale ou ton VPN privé.",alert);
    }
   }else if(n==1){
    var input=new PasswordBox{FontSize=17,MaxLength=1810,Padding=new Thickness(12,10,12,10),Background=card,Foreground=white,CaretBrush=cyan,BorderBrush=B("#6687B4F0"),Margin=new Thickness(1,3,1,10)};
    input.Template=(ControlTemplate)System.Windows.Markup.XamlReader.Parse("<ControlTemplate xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' TargetType='PasswordBox'><Border Background='{TemplateBinding Background}' BorderBrush='{TemplateBinding BorderBrush}' BorderThickness='1.2' CornerRadius='14'><ScrollViewer x:Name='PART_ContentHost' Margin='{TemplateBinding Padding}'/></Border></ControlTemplate>");
    System.Windows.Automation.AutomationProperties.SetName(input,"Invitation privée");
    Action read=()=>{
     string code=Invitation43.Expand(input.Password.Trim());
     if(!ValidInvitation(code)){
      var other=version.Protocole=="07"?VersionDuo.Compatible:VersionDuo.Commune;
      string versions=other==VersionDuo.Compatible?"la 1.9.39.1":"la 1.9.42 ou la 1.9.40";
      Status(code.Length==6&&Regex.IsMatch(code,@"\A[0-9]{6}\z")?
       "Ces six chiffres servent à vérifier la connexion. Demande à ton ami de cliquer sur « Copier l’invitation ».":
       code.Length>=10&&code.Length<=1800&&Regex.IsMatch(code,other.Code)?
       "Ce code correspond à "+versions+". Choisis la version de ton ami en haut puis recolle le code.":
       version==VersionDuo.Precedente&&Regex.IsMatch(code,@"\AHNH(?:9|10)\.c\.")?
       "Demande à ton ami de cliquer sur « Copier pour la 1.9.40 » ou choisissez tous les deux la 1.9.42.":
       "Utilisez tous les deux Duo "+version.Numero+" et copiez le code entier.",alert);
      return;
     }
     input.Clear();Start("apercu","",null,code);
    };
    Add(T("Rejoindre un ami",21,white,true),T("Copie le code complet reçu en privé. Vérifie le salon avant de rejoindre. L’hôte lancera le jeu après confirmation du numéro.",15,muted),input,
     Btn("Coller l’invitation",()=>{
      string s;
      try{s=Clipboard.GetText().Trim();}catch{Status("Presse-papiers occupé. Colle le code avec Ctrl + V dans le champ.",alert);return;}
      if(s.Length<1||s.Length>1800){Status("Copie uniquement le code d’invitation reçu de ton ami.",alert);return;}
      input.Password=s;read();
     },pink),
     Btn("Vérifier le code saisi",read));
    input.KeyDown+=(s,e)=>{if(e.Key==System.Windows.Input.Key.Enter){e.Handled=true;read();}};
   }else{
    Add(T("Contrôler ce PC",21,white,true),T("Vérifie les fichiers sans lancer le jeu, ou lance un essai à pied avec un partenaire simulé. La progression Duo reste séparée de ta partie solo.",15,muted),
     Btn("Vérifier les fichiers",()=>Start("controle","",null,null),cyan),Btn("Lancer le jeu avec un partenaire simulé",()=>Start("temoin","temoin",null,null)));
   }
   Add(T("F10  ·  Picture  ·  Génération selon le mode et le pilote sur chaque PC",14,cyan));
   Add(Row(Btn("Dossier du jeu",()=>SetupPage()),Btn("Commandes du Duo",Help)));
   string why=Check(!NeedSetup(),serie);
   if(!String.IsNullOrEmpty(why))Status(why,alert);
  }
  void AidePartage42(){
   Add(T("COMMANDES EN JEU   /   "+version.Numero,14,cyan,true),
       KeyHint42("Inser","Confirmer le jeu libre","À deux, hors mission. Active les dégâts partagés et l’heure de l’hôte. Appuie à nouveau pour annuler.",cyan),
       KeyHint42("F2","Contrat de récupération   ·   100 pts chacun","L’hôte choisit le lieu. Confirmez avec PgUp, fouillez ensemble puis éloignez-vous de 80 m. PgDn annule.",alert),
       KeyHint42("F3","Duel de précision   ·   4 PV","Après Inser, l’hôte propose et l’invité accepte sous 15 s. Restez à pied entre 3 et 40 m. F3 arrête la manche.",pink),
       KeyHint42("PgUp","Défi aller-retour   ·   80 m","L’hôte propose, l’invité confirme les étapes. PgDn annule. Fin sélectionne une voiture.",cyan),
       T("Les points et les PV du duel sont propres au Duo. Les contrats suivent l’hôte. En visite, seul l’hôte poursuit la campagne de référence. F10 ouvre les réglages.",13,muted));
  }
  void Help(){
   Reset();
   Add(T("Commandes du Duo",28,white,true),
       T("SE RETROUVER",14,cyan,true),T(Meeting,15,white));
   if(version!=null&&version.Recent)AidePartage42();
   Add(T("F10    /    GÉNÉRATION D’IMAGES",14,cyan,true),
       T("Dans Picture, choisis Frame generator puis Frame generation. Commence en ×2. Laisse la reconstruction active et Reflex sur On pour DLSS-G. Chaque PC a ses propres réglages.",15,muted),
       T("VOITURE    /    EN JEU LIBRE",14,cyan,true),
       T("Choisissez le même modèle de voiture, vide et garé au même endroit dans les deux jeux. L’hôte monte au volant et attend.",15,muted),
       T("L’invité s’approche à pied, appuie sur Fin puis monte côté passager avant. Attendez la confirmation des deux places avant de rouler doucement. Arrêtez-vous avant de sortir.",15,white),
       T("DÉFI    /    ALLER-RETOUR",14,cyan,true),
       T("À moins de 10 m, l’hôte lance le défi avec Page précédente (PgUp). L’invité confirme avec PgUp au départ, à 80 m puis au retour. Page suivante (PgDn) interrompt le défi.",15,white),
       T("SCÉNARIO    /    REPÈRES MANUELS",14,cyan,true),
       T(version==VersionDuo.Compatible?"Début sur X puis S pour confirmer le même objectif. Inser pour signaler un désaccord. Les scripts et la progression restent locaux.":"L’hôte place un point puis appuie sur Début. L’invité confirme avec Début. À l’arrivée, confirmez tous les deux. Inser signale un désaccord. Les scripts restent locaux. Seul le mode Histoire transfère le point de départ.",15,white),
       T("CIBLE    /    EN JEU LIBRE UNIQUEMENT",14,cyan,true),
       T("Hors mission et à pied, chacun confirme avec Inser. Visez le même adversaire isolé et appuyez sur Suppr, hôte puis invité.",15,muted),
       T(version==VersionDuo.Compatible?"Au signal Tir duo, tirez une fois chacun.":"Au signal Tir duo, un seul tire et l’autre maintient sa visée.",15,white),
       Btn("Retour au salon",()=>Home(tab),pink));
  }
  Process proc;
  const string Meeting="Rejoignez le même endroit à pied en jeu libre. Pour vous voir, restez à 60 m maximum à l’horizontale et à 8 m maximum de dénivelé.";
  string friendName;
  TextBlock presence;
  bool active,opening,inGame,closeAfter,cancelling,ok,finished;
  string invitation,guestCode,preview,finalText,role,modeName;
  void ShowProgress(string title,params Button[] actions){
   SessionHeading(title);
   if(role=="invite"&&modeName=="partie"&&!cancelling&&!String.IsNullOrWhiteSpace(repriseInviteInfo))
    Add(T(repriseInviteInfo,14,cyan,true));
   foreach(var b in actions)Add(b);
   if(!opening&&!inGame&&!cancelling)Add(Btn("Annuler",Cancel));
  }
  void Cancel(){
   if(!active||opening||inGame||cancelling)return;
   cancelling=true;ForgetInvitations();
   ShowProgress("Fermeture du salon…");Send(new{action="annuler"});
  }
  void Send(object command){
   try{if(proc!=null){proc.StandardInput.WriteLine(json.Serialize(command));proc.StandardInput.Flush();}}
   catch{try{proc.StandardInput.Close();}catch{}Status("Le relais ne répond plus. Fin de la session en cours.",alert);}
  }
  void Event(string line){
   if(!active)return;
   try{
    if(line.Length>4096)throw new IOException();
    var d=json.Deserialize<Dictionary<string,object>>(line);
    Func<string,string> get=key=>d.ContainsKey(key)?d[key] as string:null;
    string name=get("event"),text=MessageText(get("text"));
    if(cancelling&&name!="fin"&&name!="lancement"&&name!="jeu")return;
    switch(name){
     case "apercu":
      if(role!="apercu")break;
      preview=get("mode");previewInternet=d.ContainsKey("internet")&&true.Equals(d["internet"]);Deadline(d);break;
     case "invitation":
      if(role!="hote"||!ValidInvitation(get("code"))){
       relayError="Impossible de générer l’invitation. Ferme le salon et réessaie.";Cancel();break;
      }
      invitation=get("code");
      legacyInvitation=version!=null&&version.Recent&&ValidInvitation(get("ancien"))&&get("ancien")!=invitation?get("ancien"):null;
      Deadline(d);InvitationPage();break;
     case "status":
      if(role=="invite"&&!opening&&!inGame&&text!=null&&text.IndexOf("numéro",StringComparison.OrdinalIgnoreCase)>=0&&Pin(text)!=null)
       ConfirmPage(Pin(text),false);
      else if(!pendingConfirmation&&text!=null)Status(text);
      break;
     case "confirmation":
      if(role!="hote"||invitation==null)break;
      invitation=legacyInvitation=null;ConfirmPage(Pin(text),true);break;
     case "connected":
      ForgetInvitations();
      if(opening||inGame){Status("Ton ami est de nouveau connecté.");break;}
      ShowProgress(modeName=="diagnostic"?"Test de connexion en cours":"Préparation de la partie");
      if(modeName=="partie")Add(T("Connexion établie. Le jeu démarrera automatiquement après les vérifications sur ce PC.",15,white));
      break;
     case "lancement":
      ForgetInvitations();opening=true;closeAfter=cancelling=false;
      ShowProgress("Démarrage du jeu");
      Add(T("Windows prépare la fenêtre du jeu. Laisse le salon ouvert.",16,white));break;
     case "jeu":
      ForgetInvitations();inGame=true;opening=closeAfter=cancelling=false;
      ShowProgress("Partie en cours");
      if(version!=null&&version.Recent){
       presence=T("En attente des positions des deux joueurs…",15,cyan);
       Add(T(Meeting,14,muted),presence);
       if(!String.IsNullOrEmpty(friendName))Add(T("Nom de secours   ·   "+friendName,13,muted));
       if(modeName=="partie")AidePartage42();
       else Add(T("Partenaire simulé. Cet essai vérifie l’affichage et les déplacements à pied.",14,muted));
      }
      if(modeName=="partie"&&(version==null||!version.Recent))Add(T("Défi 80 m à deux  ·  L’hôte propose avec PgUp. L’invité confirme avec PgUp. PgDn annule. Fin sélectionne la voiture.",15,muted));
      Add(T("Laisse le salon ouvert. Quitte le jeu normalement pour terminer la session.",16,white));break;
     case "presence":
      if(inGame&&presence!=null&&text!=null)presence.Text=text;
      break;
     case "erreur":relayError=text;Status(text,alert);break;
     case "fin":finished=true;finalText=text;ok=d.ContainsKey("ok")&&true.Equals(d["ok"]);break;
    }
   }catch{Cancel();}
  }
  void End(int exit){
   if(version==VersionDuo.R3&&modeName=="partie")PassifR3.AfterDuo(!cancelling&&exit==0&&finished&&ok&&relayError==null);
   repriseInviteInfo=null;
   if(modeName=="partie")histoireHote=false;
   bool cancelled=cancelling;
   active=opening=inGame=cancelling=false;
   friendName=null;presence=null;
   choice.IsEnabled=body.IsEnabled=true;invitation=legacyInvitation=null;
   if(proc!=null){proc.Dispose();proc=null;}
   if(closeAfter){Close();return;}
   if(!cancelled&&relayError==null&&role=="apercu"&&exit==0&&guestCode!=null&&(preview=="diagnostic"||preview=="partie")){
    GuestPreview();
    return;
   }
   ForgetInvitations();Reset();bool success=!cancelled&&relayError==null&&exit==0&&finished&&ok;
   string result=relayError??finalText??(cancelled?"Salon annulé.":"Le relais s’est arrêté avant le résultat. Vérifie les fichiers du Duo et réessaie.");
   Add(T(success?"Terminé":role=="apercu"?"Invitation indisponible":"Salon fermé",27,white,true),
       T(result,16,success?cyan:alert));
   if(success&&modeName=="diagnostic"){
    Add(T("Pour jouer, l’hôte doit créer une nouvelle invitation de partie.",15,white));
   }
   Add(Btn("Retour au Duo",()=>Home(tab),cyan));
   if(!success&&!cancelled&&role!="controle")Add(Btn("Vérifier ce PC",()=>Home(2)));
  }
  bool preparing,closed;
  void Start(string action,string mode,string host,string code){
   if(active||preparing||closed)return;
   bool game=action=="controle"||mode=="partie"||mode=="temoin";
   var issue=Check(game,serie);
   if(!String.IsNullOrEmpty(issue)){SetupPage(issue,true);return;}
   if(game){PrepareGame(action,mode,host,code);return;}
   StartRelay(action,mode,host,code,false);
  }
  async void PrepareGame(string action,string mode,string host,string code){
   string selectedSerie=serie;
   bool reprendre=version==VersionDuo.R3&&action=="invite"&&mode=="partie"&&reprendreSoloInvite&&!histoireHote;
   preparing=true;choice.IsEnabled=body.IsEnabled=false;
   Status("Préparation et vérification du moteur HNH Duo…");
   try{
    repriseInviteInfo=await Task.Run(()=>{
     MoteurDuo.Preparer(selectedSerie,version);
     string info=reprendre?InviteLocalR3.Preparer(selectedSerie):null;
     if(version==VersionDuo.R3)PassifR3.DuoCache(selectedSerie);
     return info;
    });
    if(closed||closeAfter)return;
    var issue=Check(true,selectedSerie);
    if(issue!=null){Status(issue,alert);return;}
    StartRelay(action,mode,host,code,true);
   }catch(InvalidDataException e){Status(e.Message,alert);}
    catch{Status("Préparation du Duo impossible. Vérifie l’espace libre, les droits et les fichiers de la coop.",alert);}
   finally{
    preparing=false;body.IsEnabled=true;choice.IsEnabled=!active;
    if(closeAfter&&!closed&&!active)Close();
   }
  }
  // Au premier contact, garder le radar à l’écran et éviter le repère natif de carte.
  internal static void RadarDuo118(ProcessStartInfo relay,bool game){
   if(game)relay.EnvironmentVariables["HNH_GPT_1942_MAP"]="0";
  }
  void StartRelay(string action,string mode,string host,string code,bool game){
   object ephemeral=null,partner=null;
   if(action=="hote"||action=="invite"||action=="temoin"){
    try{ephemeral=DuoIdentity.Create(action=="invite");if(action=="temoin")partner=DuoIdentity.Create(true);}
    catch{Status("Windows ne peut pas créer la session privée. Vérifie .NET Framework 4.8.",alert);return;}
   }
   bool histoire=game&&version==VersionDuo.R3&&mode=="partie"&&histoireHote&&(action=="hote"||action=="invite");
   string relay=dir;
   if(histoire){
    try{relay=HistoireR3.Preparer(dir);}
    catch{Status("Le module Histoire n’a pas passé la vérification. La partie reste fermée.",alert);return;}
   }
   string executable=node;
   string erreurNode=Runtime(executable);
   if(erreurNode!=null){Status(erreurNode,alert);return;}
   var p=new ProcessStartInfo(executable,"salon.cjs"){WorkingDirectory=relay,UseShellExecute=false,CreateNoWindow=true,WindowStyle=ProcessWindowStyle.Hidden,
    RedirectStandardInput=true,RedirectStandardOutput=true,RedirectStandardError=true,StandardOutputEncoding=Encoding.UTF8,StandardErrorEncoding=Encoding.UTF8};
   foreach(var k in p.EnvironmentVariables.Keys.Cast<string>().Where(k=>new[]{"LARP_","VICTORY_","HNH_","C22_","NODE_","OPENSSL_","SSLKEYLOGFILE"}.Any(pre=>k.StartsWith(pre,StringComparison.OrdinalIgnoreCase))).ToArray())
    p.EnvironmentVariables.Remove(k);
   p.EnvironmentVariables["HNH_DUO_INSTALL"]=setup.Root(serie);
   p.EnvironmentVariables["HNH_DUO_KIT_BASE"]=Gpt.Root;
   p.EnvironmentVariables.Remove("HNH_DUO_R3_OPTS");
   if(version==VersionDuo.R3){
    p.EnvironmentVariables["HNH_DUO_R3_OPTS"]=CommunR3.Flags;
    if(game&&mode=="partie")PassifR3.BeforeDuo();
   }
   if(version!=null&&version.Recent){
    var machine=setup.Selection(serie);
    p.EnvironmentVariables["HNH_DUO_POLICY"]=machine[0];
    p.EnvironmentVariables["HNH_DUO_SCHED"]=machine[1];
    p.EnvironmentVariables["HNH_DUO_VISUEL"]=Visuel42.Valeur(serie,setup.Home);
    p.EnvironmentVariables["HNH_DUO_VIDEO"]=new DuoVideo42(serie,setup.Home,machine[0]).Value;
    if(mode=="partie"||mode=="temoin")
     p.EnvironmentVariables["HNH_DUO_ALIAS"]=DuoNom42.Valeur(serie,setup.Home,action);
    if(game&&mode=="partie"&&(action=="hote"||action=="invite"))
     p.EnvironmentVariables["HNH_DUO_NICK"]=DuoNom42.LirePseudo(serie,setup.Home);
    try{p.EnvironmentVariables["HNH_DUO_MODES"]=Heritage42.LireDuo(serie,setup.Home);}
    catch{Status("Profil de modes invalide. Vérifie le dossier du profil et les droits locaux.",alert);return;}
   }
   p.EnvironmentVariables["PATH"]=Environment.SystemDirectory+";"+Environment.GetFolderPath(Environment.SpecialFolder.Windows)+(game?";"+version.CoopBin:"");
   try{Gpt.SupportRelais(p);}catch(IOException){Status("Bibliothèques du salon absentes ou invalides. Clique sur « Mettre à jour » hors partie.",alert);return;}
   catch(UnauthorizedAccessException){Status("Accès aux bibliothèques du salon refusé.",alert);return;}
   try{
    RadarDuo118(p,game);
    proc=Process.Start(p);
   }catch{Status("Impossible de démarrer le relais local. Vérifie que le dossier Duo est complet et accessible.",alert);return;}
   active=true;choice.IsEnabled=false;finished=ok=opening=inGame=cancelling=closeAfter=pendingConfirmation=false;
   friendName=p.EnvironmentVariables["HNH_DUO_ALIAS"];
   finalText=relayError=preview=legacyInvitation=invitation=null;guestCode=action=="apercu"?code:null;
   if(action!="invite")expires=0;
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
   if(internet)Send(new{action,mode,code,serie,internet,ephemeral,partner,histoire});
   else Send(new{action,mode,host,code,serie,internet,ephemeral,partner,histoire});
  }
  internal static string Runtime(string node){
   if(!NodeDuo.Valide(node))return "Node.js x64 indisponible. Ferme le salon, puis clique sur « Mettre à jour » dans le launcher.";
   return null;
  }
 }
}
