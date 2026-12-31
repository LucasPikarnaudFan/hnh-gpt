// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Linq;
using System.Collections.Generic;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Threading;
using System.Threading.Tasks;
using O=Hnh.Online;
using Chemin=System.IO.Path;

namespace Hnh {
    sealed partial class VuePrincipale {
        readonly DispatcherTimer social115=new DispatcherTimer(DispatcherPriority.Background){Interval=TimeSpan.FromMilliseconds(850)};
        EcouteAmis ecoute115;
        Task fermeture115=Task.CompletedTask;
        string FichierChoixAmis {get{return Chemin.Combine(Gpt.Root,"accepter-invitations-relais-v1.txt");}}
        bool relaisAmis115,actif115,accord115,pret115,occupe115,ferme115;
        DateTime reprendre115=DateTime.MinValue;
        Invitation1151 proposee115,acceptee115;
        // Réutilisation volontaire, en mémoire seulement. Le serveur valide
        // encore la fiche, le code, la capacité et les exclusions à chaque ouverture.
        string dernierSalon1156="",amiSalon1156="";
        void OublierSalon1156(){dernierSalon1156="";amiSalon1156="";}
        async void RevenirSalon1156(){
            if(onlineOccupe||E.JeuLance||VerrouVersion||!DisponibleAuto||dernierSalon1156==""||verifie115)return;
            string code=dernierSalon1156,ami=amiSalon1156;
            verifie115=true;
            try{
                if(ami!=""){
                    var amis=await Task.Run(()=>Invitation1151.Amis());
                    if(!accord115||!amis.ContainsKey(ami)){
                        OublierSalon1156();Rafraichir();
                        Dire(L("Cette invitation n’est plus disponible.","This invitation is no longer available."),"Alerte");
                        return;
                    }
                }
                if(ferme115||Page!=PageOnlineNo||E.JeuLance||onlineOccupe||VerrouVersion||!DisponibleAuto||
                   code!=dernierSalon1156||ami!=amiSalon1156||acceptee115!=null)return;
                entreeRapide=code;
                PartirRapide(false);
            }catch(Exception){Dire(L("Impossible de vérifier le salon.","Unable to check the session."),"Alerte");}
            finally{verifie115=false;}
        }
        bool reglerInvitation115;
        readonly Queue<Invitation1151> attente115=new Queue<Invitation1151>();
        bool verifie115;
        void AttendreInvitation(Invitation1151 inv){
            if(inv==null||ferme115||!accord115||E.JeuLance||inv.Limite<=DateTime.UtcNow)return;
            if((proposee115!=null&&proposee115.Id==inv.Id&&proposee115.Code==inv.Code)||
                attente115.Any(i=>i.Id==inv.Id&&i.Code==inv.Code))return;
            while(attente115.Count>=64)attente115.Dequeue();
            attente115.Enqueue(inv);
        }
        // Restée sans réponse, une invitation s'en va ; celui qui revient devant son écran doit savoir qu'on l'a invité. (Sans le nom : le bandeau s'écrit dans le journal.)
        void DireExpirees(DateTime maintenant){
            bool expiree=false;
            while(attente115.Count!=0&&attente115.Peek().Limite<=maintenant){attente115.Dequeue();expiree=true;}
            if(proposee115!=null&&proposee115.Limite<=maintenant){FermerBulle();expiree=true;}
            if(expiree)Dire(L("Un ami t’a invité, mais l’invitation a expiré. Demande-lui de t’inviter à nouveau.","A friend invited you, but the invitation has expired. Ask them to invite you again."),"Accent");
        }
        void AfficherInvitationSuivante(DateTime maintenant){
            if(verifie115||proposee115!=null||acceptee115!=null||onlineOccupe||E.Occupe||
                OuverturePersoEnCours||question!=null||VerrouVersion||!O.Allume)return;
            while(attente115.Count!=0&&attente115.Peek().Limite<=maintenant)attente115.Dequeue();
            if(attente115.Count!=0)NotifierAmi(attente115.Dequeue());
        }
        Window bulle115;
        TextBlock etat115;
        Dictionary<string,string> amis115=new Dictionary<string,string>(StringComparer.OrdinalIgnoreCase);
        DateTime prochainEnvoi115=DateTime.MinValue;
        string dernierEnvoi115="";
        internal void DemarrerSocial(){
            if(actif115||Chemins.DonneesDetournees||ferme115)return;
            actif115=true;
            try{
                accord115=O.Allume&&DetectionLocale.Local(FichierChoixAmis)&&new FileInfo(FichierChoixAmis).Length<=12&&
                    File.ReadAllText(FichierChoixAmis)=="relais-v1";
            }catch(IOException){}catch(UnauthorizedAccessException){}
            social115.Tick+=(s,e)=>TourSocial();
            social115.Start();
            PseudoAuDemarrage();
        }
        internal void ArreterSocial(){
            ferme115=true;social115.Stop();FermerBulle();
            FermerInvitationsF4();
            CodeSession.Fin();
            _=SuspendreInvitations();
        }
        void CouperInvitations(){
            OublierSalon1156();accord115=false;acceptee115=null;attente115.Clear();FermerBulle();
            _=SuspendreInvitations();
            if(File.Exists(FichierChoixAmis)&&DetectionLocale.Local(FichierChoixAmis))
                Gpt.Atomic(FichierChoixAmis,new byte[0]);
        }
        // Dire oui aux invitations de ses amis : l'interrupteur, ou l'ajout d'un ami (la phrase est sous son bouton).
        void AutoriserInvitations(){
            if(!O.Allume)return;
            if(File.Exists(FichierChoixAmis))Gpt.Plain(FichierChoixAmis);
            Gpt.Atomic(FichierChoixAmis,System.Text.Encoding.ASCII.GetBytes("relais-v1"));
            accord115=true;reprendre115=DateTime.MinValue;
        }
        FrameworkElement AccordsInvitations(){
            etat115=Ui.Txt("",13,"Doux");ActualiserEtatAmis();
            return Ui.Carte(Briques.Interrupteur("invitations-autoriser",
                L("Recevoir les invitations de mes amis","Receive friend invitations"),
                L("Uniquement entre amis ajoutés des deux côtés, launcher ouvert. J’accepte que le relais voie mon adresse IP. Mes amis ne la voient pas.",
                  "Mutual friends only, while the launcher is open. I agree to share my IP with the relay. Friends cannot see it."),
                accord115,O.Allume&&!E.JeuLance&&!onlineOccupe,v=>{
                    try{
                        if(!v)CouperInvitations();
                        else AutoriserInvitations();
                    }catch(Exception){Dire(L("Impossible de mémoriser le choix.","Unable to save this setting."),"Alerte");}
                    Rafraichir();
                }),etat115.Marge(0,4,0,0));
        }
        void ActualiserEtatAmis(){
            if(etat115==null)return;
            string texte=!accord115?L("Désactivé. Les codes privés restent disponibles.","Off. Private codes still work."):
                pret115?L("À l’écoute des invitations.","Ready for invitations."):
                ecoute115!=null?L("Connexion au relais…","Connecting to relay…"):
                DateTime.UtcNow<reprendre115?L("En pause. Nouvelle tentative automatique.","Paused. Retrying automatically."):
                L("Disponible hors partie.","Available outside a game.");
            if(etat115.Text!=texte)etat115.Text=texte;
        }
        Task SuspendreInvitations(){
            var ancienne=ecoute115;
            ecoute115=null;pret115=false;ActualiserEtatAmis();
            if(ancienne!=null)fermeture115=ancienne.Fermer();
            return fermeture115;
        }
        void TourSocial(){
            if(ferme115||!actif115)return;
            try{
                var maintenant=DateTime.UtcNow;
                if(!E.JeuLance)DireExpirees(maintenant);else if(proposee115!=null)FermerBulle();
                if(E.JeuLance&&CodeSession.PrendreSuite()){
                    OublierSalon1156();
                    if(Page==PageOnlineNo&&!OuverturePersoEnCours)Rafraichir();
                }
                if(CodeSession.Hote&&E.JeuLance&&!occupe115&&maintenant>=prochainEnvoi115){
                    var demande=Invitation1151.DemandeF4(CodeSession.Fichier);
                    if(demande=="ami"){MontrerLauncher();Aller(PageOnlineNo);}
                    else if(demande!="")InviterF4(demande);
                    // L'ami choisi avant l'ouverture de la partie : une seule fois, dès que l'invitation existe.
                    else if(inviterApres!=""&&CodeSession.Lire()!=""){var ami=inviterApres;inviterApres="";InviterF4(ami);}
                }
                if(!accord115||!O.Allume||E.JeuLance||CodeSession.Hote) {
                    attente115.Clear();acceptee115=null;
                    if(ecoute115!=null)_=SuspendreInvitations();
                    return;
                }
                if(verifie115||onlineOccupe||E.Occupe||autoOccupe||OuverturePersoEnCours||question!=null)return;
                AfficherInvitationSuivante(maintenant);
                if(acceptee115!=null&&enRoute.Count!=0)return;
                if(acceptee115!=null){
                    if(Page!=PageOnlineNo&&!(reglerInvitation115&&Page==PageReglagesClubNo)){acceptee115=null;return;}
                    if(!reglerInvitation115&&DisponibleAuto&&!VerrouVersion&&O.Outil.Present&&OnlineXS.Jeu!=""){
                        var inv=acceptee115;acceptee115=null;
                        dernierSalon1156=inv.Code;amiSalon1156=inv.Id;
                        entreeRapide=inv.Code;
                        PartirRapide(false);
                    }
                    return;
                }
                if(ecoute115!=null&&ecoute115.Travail.IsCompleted){
                    var ignore=ecoute115.Travail.Exception;
                    ecoute115=null;pret115=false;
                    reprendre115=maintenant.AddSeconds(12);ActualiserEtatAmis();
                }
                if(ecoute115==null&&fermeture115.IsCompleted&&maintenant>=reprendre115&&O.Outil.Present&&!VerrouVersion){
                    EcouteAmis nouvelle=null;
                    nouvelle=new EcouteAmis(r=>Dispatcher.BeginInvoke(new Action(()=>{
                        if(ferme115||ecoute115!=nouvelle||!accord115||E.JeuLance)return;
                        if(O.Mot(r,"etat")=="pret"){pret115=true;ActualiserEtatAmis();return;}
                        var entree=Invitation1151.Decoder(r);
                        AttendreInvitation(entree);
                    })));
                    ecoute115=nouvelle;ActualiserEtatAmis();
                }
            }catch(Exception){reprendre115=DateTime.UtcNow.AddSeconds(12);}
        }
        void MontrerLauncher(){
            if(Fenetre==null)return;
            if(Fenetre.WindowState==WindowState.Minimized)Fenetre.WindowState=WindowState.Normal;
            Fenetre.Show();Fenetre.Activate();
        }
        void FermerBulle(){
            var w=bulle115;bulle115=null;proposee115=null;
            if(w!=null)w.Close();
        }
        // La bulle ouverte, ou une de celles qui attendent : le HNH Club les montre toutes.
        void RetirerInvitation(Invitation1151 inv){
            if(inv==proposee115){FermerBulle();return;}
            var reste=attente115.Where(i=>i!=inv).ToList();
            attente115.Clear();
            foreach(var i in reste)attente115.Enqueue(i);
        }
        async void AccepterAmi(Invitation1151 invit,bool regler=false){
            // (Acceptée à temps pendant la préparation : elle vaut encore juste après, même si la préparation a duré.)
            bool gardee=invit!=null&&invit==voulue115;
            voulue115=null;
            if(invit==null||!gardee&&invit!=proposee115&&!attente115.Contains(invit))return;
            RetirerInvitation(invit);
            if(!accord115||!O.Allume||E.JeuLance||ferme115||!gardee&&invit.Limite<=DateTime.UtcNow)return;
            if(autoOccupe){
                MontrerLauncher();
                if(regler){AttendreInvitation(invit);Aller(PageReglagesClubNo);return;}
                if(Page!=PageOnlineNo)Aller(PageOnlineNo);
                // (Le dernier clic compte : il remplace celui qui attendait.)
                envieClub=inviterApres=entreeRapide="";
                Vouloir("rejoindre",invit);
                return;
            }
            if(VerrouVersion)return;
            verifie115=true;
            try{
                await SuspendreInvitations();
                if(ferme115||!accord115||!O.Allume||E.JeuLance||VerrouVersion)return;
                var amis=await Task.Run(()=>Invitation1151.Amis());
                if(ferme115||!accord115||!O.Allume||E.JeuLance||VerrouVersion)return;
                if(!amis.ContainsKey(invit.Id)||!gardee&&invit.Limite<=DateTime.UtcNow){
                    Dire(L("Invitation expirée ou ami indisponible.","Invitation expired or friend unavailable."),"Alerte");return;
                }
                MontrerLauncher();
                OublierSouci();
                reglerInvitation115=regler;acceptee115=invit;entreeRapide="";
                Aller(regler?PageReglagesClubNo:PageOnlineNo);
            }catch(Exception){Dire(L("Impossible de vérifier l’amitié.","Unable to verify this friend."),"Alerte");}
            finally{verifie115=false;}
        }
        void NotifierAmi(Invitation1151 inv){
            if(ferme115||!accord115||question!=null||E.JeuLance||onlineOccupe||OuverturePersoEnCours)return;
            proposee115=inv;
            bulle115=ConstruireInvitation(inv);
            bulle115.Show();
        }
        Window ConstruireInvitation(Invitation1151 inv){
            var w=new Window{Width=386,SizeToContent=SizeToContent.Height,Title="HNH Club",
                WindowStartupLocation=WindowStartupLocation.Manual,ShowActivated=false,ShowInTaskbar=false,
                WindowStyle=WindowStyle.None,ResizeMode=ResizeMode.NoResize,Topmost=true,Background=Ui.B("CarteDense")};
            var refuser=B("invitation-non",L("Refuser","Decline"),FermerBulle);
            refuser.Style=(Style)Ui.Theme[typeof(Button)];
            var regler=B("invitation-reglages",L("Régler avant de rejoindre","Adjust settings before joining"),()=>AccepterAmi(inv,true));
            regler.Style=(Style)Ui.Theme[typeof(Button)];
            var accepter=B("invitation-oui",L("Rejoindre","Join"),()=>AccepterAmi(inv),"Principal");
            var texte=Ui.Txt(inv.Nom+L(" t’invite à jouer"," invited you to play"),22,"Texte",true);
            texte.MaxHeight=76;texte.TextWrapping=TextWrapping.Wrap;
            w.Content=new Border{Background=Ui.B("CarteDense"),BorderBrush=Ui.B("BordCarte"),BorderThickness=new Thickness(1),Padding=new Thickness(21,17,21,17),
                Child=Ui.Pile(Ui.Txt("HNH CLUB    /    SERIES "+OnlineXS.Serie,12,"Bon",true),texte.Marge(0,6,0,8),
                Ui.Note(L("Le relais voit ton adresse IP. Tes amis ne la voient pas. Rejoindre utilise tes réglages Online.",
                    "The relay sees your IP. Friends cannot see it. Join using your Online settings.")),
                Ui.Rangee(accepter,refuser).Marge(0,13,0,0),
                Ui.Rangee(regler).Marge(0,5,0,0))};
            Rect r=SystemParameters.WorkArea;w.Left=r.Right-w.Width-18;w.Top=r.Bottom-270;
            w.ContentRendered+=(s,e)=>{w.Top=Math.Max(r.Top,r.Bottom-w.ActualHeight-18);};
            w.KeyDown+=(s,e)=>{if(e.Key==Key.Escape)FermerBulle();};
            w.Closed+=(s,e)=>{if(bulle115==w){bulle115=null;proposee115=null;}};
            return w;
        }
        async Task PreparerAmisF4(){
            try{amis115=await Task.Run(()=>Invitation1151.Amis());}
            catch(Exception){amis115.Clear();}
            if(CodeSession.Fichier.Length==0||ferme115)return;
            try{Invitation1151.PoserAmis(CodeSession.Fichier,amis115);}catch(IOException){}catch(UnauthorizedAccessException){}
        }
        void FermerInvitationsF4(){
            relaisAmis115=false;amis115.Clear();dernierEnvoi115="";prochainEnvoi115=DateTime.MinValue;
        }
        async void InviterF4(string id){
            if(!relaisAmis115||!CodeSession.Hote||!E.JeuLance||occupe115)return;
            if(DateTime.UtcNow<prochainEnvoi115){
                Dire(L("Attends un instant puis réessaie.","Wait a moment and try again."),"Alerte");
                return;
            }
            var session=CodeSession.Fichier;
            string invitation=CodeSession.Lire();
            if(invitation==""||!amis115.ContainsKey(id))return;
            occupe115=true;prochainEnvoi115=DateTime.UtcNow.AddSeconds(2);
            try{
                bool ok=await Task.Run(()=>{
                    if(!Invitation1151.Amis().ContainsKey(id)||session!=CodeSession.Fichier||CodeSession.Lire()!=invitation)return false;
                    var demande=Invitation1151.Relais();demande["id"]=id;demande["code"]=invitation;
                    var retour=O.Outil.Appeler("invitation-envoyer",demande);
                    return retour.Ok&&O.Mot(retour.R,"etat")=="remise";
                });
                if(ferme115||session!=CodeSession.Fichier)return;
                dernierEnvoi115=ok?L("Invitation remise au launcher de ton ami.","Invitation delivered to your friend's launcher."):
                    L("Ton ami n’a pas reçu l’invitation. Clique sur « Copier l’invitation » et envoie-la-lui en privé.",
                      "Your friend did not get the invitation. Click “Copy the invitation” and send it to them privately.");
                Dire(dernierEnvoi115,ok?"Bon":"Alerte");
            }catch(Exception){dernierEnvoi115=L("Invitation indisponible.","Invite unavailable.");}
            finally{occupe115=false;if(!ferme115&&Page==PageOnlineNo)Rafraichir();}
        }
    }
}