// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Text.RegularExpressions;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Threading;

namespace Hnh {
 internal sealed partial class DuoWindow {
  string legacyInvitation,relayError;
  bool pendingConfirmation;
  long expires;
  DispatcherTimer countdown;

  bool ValidInvitation(string code){
   return code!=null&&code.Length>=10&&code.Length<=1800&&Regex.IsMatch(code,version.Code)&&
     (version!=null&&version.Recent||!Regex.IsMatch(code,@"\AHNH(?:9|10)\.c\."));
  }
  static string MessageText(string text){
   // The child only supplies public status messages. Tickets are clipboard-only.
   if(String.IsNullOrWhiteSpace(text)||text.Length>2048||
      Regex.IsMatch(text,@"D43[IL][0-6]|HNH(?:[7-9]|10)\.|[A-Za-z0-9+/_=-]{60,}|PRIVATE KEY"))return null;
   return text;
  }
  void ForgetInvitations(){
   StopCountdown();
   invitation=legacyInvitation=guestCode=preview=null;
   pendingConfirmation=previewInternet=false;expires=0;
  }
  void StopCountdown(){
   if(countdown!=null){countdown.Stop();countdown=null;}
  }
  void Deadline(Dictionary<string,object> data){
   object field;
   expires=data.TryGetValue("expires",out field)&&field is long?(long)field:0;
  }
  void ShowCountdown(params Button[] limited){
   // Older relays send no deadline. The relay always makes the final decision.
   if(expires<=0)return;
   var label=T("",14,cyan,true);Add(label);
   var clock=new DispatcherTimer{Interval=TimeSpan.FromSeconds(1)};
   Action update=()=>{
    long ms=expires-DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    if(ms<=0){
     label.Text="Invitation expirée. L’hôte doit recréer le salon.";label.Foreground=alert;
     foreach(var b in limited)b.IsEnabled=false;
     clock.Stop();return;
    }
    long sec=(ms-1)/1000+1;
    label.Text="Temps pour confirmer    "+(sec/60)+" min "+(sec%60).ToString("00")+" s";
    label.Foreground=sec<=20?alert:cyan;
   };
   StopCountdown();countdown=clock;clock.Tick+=(s,e)=>update();clock.Start();update();
  }
  void CopyTicket(bool legacy,bool classic=false){
   string code=legacy?legacyInvitation:invitation;
   if(!active||cancelling||!ValidInvitation(code))return;
   if(expires>0&&expires<=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()){
    Status("Invitation expirée. Recrée le salon.",alert);return;
   }
   try{
    if(!legacy&&!classic&&(version==VersionDuo.Pc43||version==VersionDuo.R3)){
     string brief=Invitation43.Short(code);
     if(brief.Length<code.Length&&Invitation43.Expand(brief)==code){
      Clipboard.SetText(brief,TextDataFormat.UnicodeText);
      Status("Code court copié · "+brief.Length+" caractères. Envoie-le en privé à ton ami sur PC43.");return;
     }
    }
    Clipboard.SetText(code);
    Status(legacy?"Invitation pour la 1.9.40 copiée. Envoie-la en privé.":"Invitation copiée. Envoie-la en privé puis attends que ton ami rejoigne le salon.");
   }catch{Status("Le presse-papiers est occupé. Réessaie de copier l’invitation.",alert);}
  }
  void InvitationPage(){
   bool diag=modeName=="diagnostic";
   SessionHeading("En attente de ton ami");
   Add(T("1    Copie l’invitation et envoie-la en privé.",17,white,true),
       T("2    Ton ami choisit Rejoindre puis Coller l’invitation.",16,white),
       T(diag?"3    Comparez les six chiffres pour tester la connexion sans lancer le jeu.":
        "3    Le bouton de lancement apparaîtra ici quand ton ami aura rejoint. Comparez alors vos six chiffres.",16,white));
   bool pc43=(version==VersionDuo.Pc43||version==VersionDuo.R3);
   var copy=Btn(pc43?"Copier le code court":"Copier l’invitation",()=>CopyTicket(false),pink);
   if(pc43){
    var compat=Btn("Copier le code classique",()=>CopyTicket(false,true));
    ShowCountdown(copy,compat);Add(copy,compat,T("Le code court se colle sur PC43. Si la messagerie le modifie, envoie le code classique.",13,muted));
   }else
   if(legacyInvitation!=null){
    var old=Btn("Copier pour la 1.9.40",()=>CopyTicket(true));old.FontSize=13;old.MinHeight=35;
    ShowCountdown(copy,old);Add(copy,old);
   }else{ShowCountdown(copy);Add(copy);}
   Add(Btn("Annuler",Cancel));
  }
  void GuestPreview(){
   if(active||preparing||closed||guestCode==null)return;
   bool diag=preview=="diagnostic";
   Reset();
   Add(T(diag?"Test de connexion":"Rejoindre la partie",27,white,true),
       T((previewInternet?"Internet":"Réseau privé")+"   ·   Series "+serie+"   ·   Duo "+version.Numero,14,cyan,true),
       T(previewInternet?Privacy:"Connexion au réseau privé de ton ami.",14,muted),
       T(diag?"Vous testerez la connexion pendant huit secondes. Pour jouer ensuite, demande une invitation de partie.":
        "En rejoignant, tu acceptes le lancement sur ce PC. Comparez les six chiffres de vive voix. L’hôte déclenchera le démarrage des deux jeux.",16,white));
   if(!diag&&version!=null&&version.Recent){
    Add(T(PcInfo(),14,cyan,true),Btn("Réglages PC",()=>EditPc(true)));
   }
   if(!diag&&version==VersionDuo.R3)Add(T(histoireHote?
     "Histoire de l’hôte   ·   Tu acceptes de charger une copie de son point Duo dans une visite séparée. Rejoins uniquement une personne de confiance.":
     "Progression locale   ·   Pour jouer sur son point, reviens en arrière et coche Histoire de l’hôte.",15,cyan,true));
   var join=Btn(diag?"Rejoindre le test":"Rejoindre et lancer le jeu",()=>Start("invite",preview,null,guestCode),pink);
   ShowCountdown(join);
   Add(join,Btn("Retour",()=>Home(1)));
  }
  void SessionHeading(string title){
   Reset();
   string mode=modeName=="diagnostic"?"Test sans le jeu":modeName=="partie"?"Partie sur profil séparé":
               modeName=="temoin"?"Partenaire simulé":"Contrôle local";
   string side=role=="hote"?"Hôte   ·   ":role=="invite"?"Invité   ·   ":"";
   Add(T(title,26,white,true),T(side+"Series "+serie+"   ·   "+mode,14,cyan,true));
  }
  static string Pin(string text){
   var m=Regex.Match(text??"", @"\b[0-9]{6}\b");
   return m.Success?m.Value:null;
  }
  void ConfirmPage(string pin,bool host){
   if(pin==null){relayError="Le numéro de vérification est absent. Recréez le salon.";Cancel();return;}
   bool diag=modeName=="diagnostic";
   SessionHeading(host?"Ton ami a rejoint":"En attente de l’hôte");
   noticeSlot.Child=null;
   Add(T("Comparez les six chiffres de vive voix. En cas de différence, annulez le salon.",16,white),notice);
   if(!diag&&histoireHote&&version==VersionDuo.R3)Add(T(host?
    "En confirmant, tu envoies à cet invité une copie de ton point de scénario Duo. Il pourra la conserver.":
    "Après confirmation, tu recevras le point de ton ami dans une visite séparée.",15,alert,true));
   if(host){
    pendingConfirmation=true;
    Add(T(diag?"Tu vas démarrer le test de connexion.":"Après ton accord, chaque PC vérifiera son profil et lancera le jeu.",15,muted));
    var accept=Btn(diag?"Oui, accepter mon ami":"Numéros identiques · Lancer à deux",()=>{
     if(!active||!pendingConfirmation||cancelling||inGame)return;
     pendingConfirmation=false;
     ShowProgress("Connexion à ton ami…");Send(new{action="accepter"});
    },pink);
    ShowCountdown(accept);Add(accept);
   }else{
    Add(T(diag?"L’hôte doit confirmer le numéro pour démarrer le test.":
       "L’hôte doit confirmer le numéro pour lancer la partie. Garde cette fenêtre ouverte.",15,muted));
    ShowCountdown();
   }
   Add(Btn("Annuler",Cancel));
   Status(pin,white);
   notice.FontSize=32;notice.LineHeight=43;notice.TextAlignment=TextAlignment.Center;
  }
 }
}
