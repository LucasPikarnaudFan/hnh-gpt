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
using Dico=System.Collections.Generic.Dictionary<string,object>;

namespace Hnh {
    // Le HNH Club, côté launcher : la ligne ouverte avec son service (ServiceClub.cs), les invitations, et le départ quand on dit oui.
    sealed partial class VuePrincipale {
        readonly DispatcherTimer social115=new DispatcherTimer(DispatcherPriority.Background){Interval=TimeSpan.FromMilliseconds(850)};
        string FichierChoixAmis {get{return Chemin.Combine(Gpt.Root,"accepter-invitations-relais-v1.txt");}}
        bool relaisAmis115,actif115,accord115,ferme115;

        // ---------- La ligne du Club ----------

        // Remplaçable : un essai a sa ligne à lui, sans programme ni réseau.
        internal Func<Action<OnlineReponse>,Dico,ILigneClub> OuvrirClub=(recu,accord)=>new ProgrammeClub(recu,accord);
        ILigneClub ligneClub;
        Task clubFini=Task.CompletedTask;
        DateTime reprendre115=DateTime.MinValue,lienDepuis=DateTime.MinValue;
        EtatClub leClub;                // ce que le Club a dit en dernier ; nul : rien encore
        int versionClub;                // change à chaque état reçu : la page se refait
        string refusClub="";
        bool jeuDit;
        // Un clic. Faux : le Club n'est pas ouvert.
        bool AuClub(string geste,string id=null,object oui=null){
            if(ligneClub==null||ligneClub.Finie)return false;
            var d=new Dico{{"k",geste}};
            if(id!=null)d["id"]=id;
            if(oui!=null)d["oui"]=oui;
            ligneClub.Dire(d);
            return true;
        }
        void DirePasRelie(){Dire(L("Le HNH Club n’est pas encore relié. Réessaie dans un instant.","HNH Club is not connected yet. Try again in a moment."),"Alerte");}
        Task FermerLeClub(){
            var l=ligneClub;
            ligneClub=null;leClub=null;versClub=null;refusClub="";versionClub++;
            ActualiserEtatAmis();
            if(l!=null)clubFini=l.Fermer();
            return clubFini;
        }
        // Ouvert dès l'accord du joueur, et jusqu'à la fermeture du launcher : aussi pendant ses parties, le jeu y lit ses amis.
        void TenirLeClub(DateTime t){
            if(!accord115||!O.Allume){if(ligneClub!=null)_=FermerLeClub();return;}
            if(ligneClub!=null&&ligneClub.Finie){
                string refus=refusClub;
                _=FermerLeClub();refusClub=refus;reprendre115=t.AddSeconds(12);
                ActualiserEtatAmis();ActualiserClub();
            }
            bool joue=E.JeuLance||jeuVu;
            if(ligneClub!=null){
                if(joue!=jeuDit){jeuDit=joue;AuClub("jeu",null,joue);}
                return;
            }
            if(!clubFini.IsCompleted||t<reprendre115||!O.Outil.Present)return;
            ILigneClub neuve=null;
            neuve=OuvrirClub(r=>Dispatcher.BeginInvoke(new Action(()=>{if(!ferme115&&neuve!=null&&ligneClub==neuve)RecevoirClub(r);})),ProgrammeClub.Accord(joue));
            ligneClub=neuve;jeuDit=joue;lienDepuis=t;
            ActualiserEtatAmis();
        }
        void RecevoirClub(OnlineReponse r){
            if(!r.Ok){refusClub=r.Code;Journal.Info("HNH Club : "+r.Code);ActualiserEtatAmis();return;}
            switch(O.Mot(r.R,"etat")){
                case "phrase":versClub=null;DireClub(L(O.Mot(r.R,"fr"),O.Mot(r.R,"en")),O.Mot(r.R,"code"));ActualiserClub();break;
                case "partir":PartirDuClub(O.Valeur(r.R,"quoi"));break;
                case "club":
                    var avant=leClub;
                    leClub=EtatClub.Lire(r.R);versionClub++;refusClub="";
                    if(avant==null||avant.EnLigne!=leClub.EnLigne)lienDepuis=DateTime.UtcNow;
                    NouvellesClub(avant);
                    DirePresence();
                    ActualiserEtatAmis();
                    if(Page==PageParametresNo&&avant!=null&&avant.Visible!=leClub.Visible)Rafraichir();else ActualiserClub();
                    break;
            }
        }
        // Une phrase du Club nomme souvent un ami : le journal n'en garde que le genre.
        void DireClub(string phrase,string code,string couleur="Alerte"){
            if(phrase.Length>0)Dire(phrase,couleur,"HNH Club, "+code);
        }
        // Avant la 1.16.1, dire oui aux invitations ne montrait pas si l'on est là. Celui qui l'avait fait l'apprend une fois, avec de quoi se cacher.
        string PresenceDite {get{return Chemin.Combine(Gpt.Root,"presence-dite-v1.txt");}}
        void DirePresence(){
            if(leClub.Amis.Count==0||!ClubSu||E.JeuLance||jeuVu||File.Exists(PresenceDite))return;
            Gpt.Atomic(PresenceDite,new byte[0]);
            Dire(L("Nouveau : tes amis voient si tu es là et si tu joues. Pour te cacher, choisis « Apparaître absent » en bas du HNH Club.",
                "New: your friends see if you are here and playing. To hide, choose “Appear away” at the bottom of HNH Club."),"Accent");
        }
        void NouvellesClub(EtatClub avant){
            // Restée sans réponse, ou tombée, une invitation s'en va : celui qui revient devant son écran doit savoir qu'on l'a invité.
            if(avant!=null)foreach(var i in leClub.Invitations.Where(i=>i.Recue&&(i.Etat=="expiree"||i.Etat=="echec")&&avant.Recues.Any(x=>x.Id==i.Id)))DireClub(i.Phrase,i.Etat,"Accent");
            if(Page!=PageOnlineNo&&Page!=PageAmisNo&&!E.JeuLance&&leClub.Demandes.Any(d=>avant==null||avant.Demandes.All(x=>x.Id!=d.Id)))
                Dire(L("Quelqu’un veut devenir ton ami. Ouvre le HNH Club pour répondre.","Someone wants to be your friend. Open HNH Club to answer."),"Accent");
            bullesVues.RemoveWhere(id=>leClub.Recues.All(i=>i.Id!=id));
            if(bulle115!=null&&leClub.Recues.All(i=>i.Id!=bulleDe))FermerBulle();
        }
        Club1160.Lien LienDuClub {get{
            if(!accord115)return O.Allume&&O.Outil.Present?Club1160.Lien.SansAccord:Club1160.Lien.Inconnu;
            if(refusClub=="club.deja")return Club1160.Lien.Ailleurs;
            if(leClub!=null&&!leClub.Visible)return Club1160.Lien.Cache;
            if(leClub!=null&&leClub.EnLigne)return Club1160.Lien.Relie;
            return refusClub.Length>0||(DateTime.UtcNow-lienDepuis).TotalSeconds>15&&ligneClub!=null?Club1160.Lien.Coupe:Club1160.Lien.Connexion;
        }}

        // ---------- Le salon quitté, à rejoindre de nouveau ----------

        // Réutilisation volontaire, en mémoire seulement. Le serveur valide
        // encore la fiche, le code, la capacité et les exclusions à chaque ouverture.
        string dernierSalon1156="",amiSalon1156="";
        bool verifie115;
        void OublierSalon1156(){dernierSalon1156="";amiSalon1156="";}
        async void RevenirSalon1156(){
            if(onlineOccupe||E.JeuLance||VerrouVersion||!DisponibleAuto||dernierSalon1156==""||verifie115)return;
            // Sa partie est ouverte et le Club le voit : il donne le code du moment, celui d'avant a pu changer.
            var la=amiSalon1156==""||leClub==null?null:leClub.Ami(amiSalon1156);
            if(la!=null&&la.Rejoindre){VersUnAmi("rejoindre",la);return;}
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

        // ---------- Du launcher ouvert au launcher fermé ----------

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
            _=FermerLeClub();
        }
        void CouperInvitations(){
            OublierSalon1156();accord115=false;acceptee115=null;reglerInvitation115=quitterAvant=false;FermerBulle();
            _=FermerLeClub();
            if(File.Exists(FichierChoixAmis)&&DetectionLocale.Local(FichierChoixAmis))
                Gpt.Atomic(FichierChoixAmis,new byte[0]);
        }
        // Dire oui au Club : l'interrupteur, le bouton de la liste d'amis, ou l'ajout d'un ami (la phrase est à côté du bouton).
        void AutoriserInvitations(){
            if(!O.Allume)return;
            if(File.Exists(FichierChoixAmis))Gpt.Plain(FichierChoixAmis);
            Gpt.Atomic(FichierChoixAmis,System.Text.Encoding.ASCII.GetBytes("relais-v1"));
            Gpt.Atomic(PresenceDite,new byte[0]);           // (c'est écrit à côté du bouton)
            accord115=true;reprendre115=DateTime.MinValue;lienDepuis=DateTime.UtcNow;
        }
        void ChoisirClub(bool oui){
            try{if(oui)AutoriserInvitations();else CouperInvitations();}
            catch(Exception){Dire(L("Impossible de mémoriser le choix.","Unable to save this setting."),"Alerte");}
            TourSocial();
            Rafraichir();
        }
        TextBlock etat115;
        internal static string AccordClub {get{return Langue.L("Mes amis ajoutés des deux côtés voient si je suis là et si je joue, et peuvent m’inviter. J’accepte que le relais voie mon adresse IP. Mes amis ne la voient pas.",
            "Friends who added me back see if I am here and playing, and can invite me. I agree to share my IP with the relay. Friends cannot see it.");}}
        FrameworkElement AccordsInvitations(){
            etat115=Ui.Txt("",13,"Doux");ActualiserEtatAmis();
            return Ui.Carte(Briques.Interrupteur("invitations-autoriser",L("Voir mes amis et recevoir leurs invitations","See my friends and get their invitations"),AccordClub,
                    accord115,O.Allume&&!E.JeuLance&&!onlineOccupe,ChoisirClub),
                accord115?Briques.Interrupteur("club-absent",L("Apparaître absent","Appear away"),
                    L("Personne ne voit que je suis là. Je ne vois plus mes amis, et aucune invitation n’arrive.","Nobody sees that I am here. I stop seeing my friends, and no invitation comes in."),
                    leClub!=null&&!leClub.Visible,leClub!=null,Apparaitre).Marge(0,12,0,0):null,
                etat115.Marge(0,6,0,0));
        }
        void Apparaitre(bool absent){
            if(!AuClub("visible",null,!absent)){DirePasRelie();Rafraichir();}
        }
        void ActualiserEtatAmis(){
            if(etat115==null)return;
            string texte=!accord115?L("Désactivé. Les codes privés restent disponibles.","Off. Private codes still work."):Club1160.DireLien(LienDuClub);
            if(etat115.Text!=texte)etat115.Text=texte;
        }
        void TourSocial(){
            if(ferme115||!actif115)return;
            try{
                var maintenant=DateTime.UtcNow;
                if(E.JeuLance&&CodeSession.PrendreSuite()){
                    OublierSalon1156();
                    if(Page==PageOnlineNo&&!OuverturePersoEnCours)Rafraichir();
                }
                if(CodeSession.Hote&&E.JeuLance){
                    // (Un ami choisi dans l'ancienne liste du menu F4 : le Club s'en charge.)
                    var demande=Invitation1151.DemandeF4(CodeSession.Fichier);
                    if(demande=="ami"){MontrerLauncher();Aller(PageOnlineNo);}
                    else if(demande!="")AuClub("inviter",demande);
                    // L'ami choisi avant l'ouverture de la partie : le jeu vient de l'inviter lui-même.
                    if(inviterApres!=""&&CodeSession.Lire()!=""){inviterApres="";ActualiserClub();}
                }
                TenirLeClub(maintenant);
                if(versClub!=null&&versClubLimite<=maintenant){
                    versClub=null;
                    Dire(L("Ton ami n’a pas répondu. Réessaie dans un instant.","Your friend did not answer. Try again in a moment."),"Alerte");
                    ActualiserClub();
                }
                if(verifie115||onlineOccupe||E.Occupe||autoOccupe||OuverturePersoEnCours||question!=null)return;
                AfficherInvitationSuivante();
                SuivreInvitation(maintenant);
            }catch(Exception){reprendre115=DateTime.UtcNow.AddSeconds(12);}
        }

        // ---------- Rejoindre un ami ----------

        // L'ami à qui l'on vient de dire oui, le temps que le Club rende de quoi entrer ; puis l'invitation acceptée, le temps que le jeu parte.
        JoueurClub versClub;
        DateTime versClubLimite;
        Invitation1151 acceptee115;
        bool reglerInvitation115,quitterAvant;
        const double GardeClub=900;             // secondes : le temps de finir une préparation, ou de quitter son jeu
        void AccepterAmi(JoueurClub de,bool regler=false){
            FermerBulle();
            if(de!=null)VersUnAmi("accepter",de,regler);
        }
        void VersUnAmi(string geste,JoueurClub ami,bool regler=false){
            if(!accord115||!O.Allume||ferme115)return;
            // Dans une partie en ligne, le jeu ouvert fait la suite : il change de partie tout seul.
            bool ici=!EnPartieClub;
            if(ici){
                // (Le dernier clic compte : il remplace celui qui attendait.)
                OublierInvite();OublierSouci();
                envieClub=entreeRapide="";acceptee115=null;quitterAvant=false;
            }
            if(!AuClub(geste,ami.Id)){DirePasRelie();return;}
            if(!ici)return;
            versClub=ami;versClubLimite=DateTime.UtcNow.AddSeconds(15);reglerInvitation115=regler;
            MontrerLauncher();
            int page=regler?PageReglagesClubNo:PageOnlineNo;
            if(Page!=page)Aller(page);else Rafraichir();
        }
        // Le Club dit de partir : chez un ami, avec de quoi entrer ; ou ouvrir ma partie, pour l'ami que je viens d'inviter.
        void PartirDuClub(object quoi){
            string id=O.Mot(quoi,"id"),nom=Invitation1151.Lisible(O.Mot(quoi,"nom"));
            if(!Invitation1151.Identifiant(id)||ferme115)return;
            if(O.Mot(quoi,"k")=="creer"){
                MontrerLauncher();
                if(Page!=PageOnlineNo)Aller(PageOnlineNo);
                bool peut=ClicClub&&(autoOccupe||!VerrouVersion);
                inviterApres=id;
                Vouloir("creer");
                if(!peut)Dire(L("Ta partie ne peut pas s’ouvrir maintenant. ","Your session cannot open now. ")+(E.JeuLance||jeuVu?
                    L("Quitte ton jeu, puis invite ton ami de nouveau.","Quit your game, then invite your friend again."):
                    L("Attends un instant, puis invite ton ami de nouveau.","Wait a moment, then invite your friend again.")),"Alerte");
                return;
            }
            string code=Club1160.Code(O.Valeur(quoi,"code") as string);
            if(O.Mot(quoi,"k")!="rejoindre"||code.Length==0)return;
            // (Annulé entre-temps : la réponse arrive pour rien.)
            if(versClub==null||versClub.Id!=id)return;
            versClub=null;
            acceptee115=new Invitation1151(id,nom,code,GardeClub);
            Rafraichir();
        }
        // Elle attend que tout soit prêt : un jeu à quitter, une préparation à finir, un dossier à choisir.
        void SuivreInvitation(DateTime maintenant){
            var inv=acceptee115;
            if(inv==null||enRoute.Count!=0)return;
            if(inv.Limite<=maintenant){
                acceptee115=null;reglerInvitation115=quitterAvant=false;
                Dire(L("Cette invitation a expiré. Demande à ton ami de t’inviter de nouveau.","This invitation has expired. Ask your friend to invite you again."),"Alerte");
                Rafraichir();
                return;
            }
            if(jeuVu&&!LancementVodka.VodkaTourne())Rafraichir();
            if(E.JeuLance||jeuVu){quitterAvant=true;return;}
            if(reglerInvitation115&&EnLigne(Page))return;
            if(Page!=PageOnlineNo){
                // Il vient de quitter son jeu pour cela : on l'y emmène. Sinon, le jeu ne part pas dans son dos, et le launcher le dit.
                if(quitterAvant)Aller(PageOnlineNo);
                else{
                    acceptee115=null;reglerInvitation115=false;
                    Dire(L("Le jeu n’est pas parti : tu as changé de page. Reviens dans le HNH Club et clique à nouveau sur « Rejoindre ».","The game did not start: you left the page. Go back to HNH Club and click “Join” again."),"Accent");
                    return;
                }
            }
            if(!DisponibleAuto||VerrouVersion||!O.Outil.Present||OnlineXS.Jeu=="")return;
            acceptee115=null;reglerInvitation115=quitterAvant=false;
            dernierSalon1156=inv.Code;amiSalon1156=inv.Id;
            entreeRapide=inv.Code;
            PartirRapide(false);
        }
        void MontrerLauncher(){
            if(Fenetre==null)return;
            if(Fenetre.WindowState==WindowState.Minimized)Fenetre.WindowState=WindowState.Normal;
            Fenetre.Show();Fenetre.Activate();
        }

        // ---------- La bulle ----------

        Window bulle115;
        string bulleDe="";
        readonly HashSet<string> bullesVues=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        const double BulleEnJeu=15;             // secondes devant un jeu ; l'invitation, elle, reste dans le HNH Club
        void FermerBulle(){
            var w=bulle115;bulle115=null;bulleDe="";
            if(w!=null)w.Close();
        }
        void AfficherInvitationSuivante(){
            // (Une partie en ligne montre ses invitations elle-même, dans son menu.)
            if(bulle115!=null||leClub==null||versClub!=null||acceptee115!=null||!O.Allume||EnPartieClub||leClub.JeuTient||leClub.JeuPresent)return;
            var inv=leClub.Recues.FirstOrDefault(i=>!bullesVues.Contains(i.Id));
            if(inv==null)return;
            bullesVues.Add(inv.Id);
            bulle115=ConstruireInvitation(inv);bulleDe=inv.Id;
            bulle115.Show();
            if(!E.JeuLance&&!jeuVu)return;
            var w=bulle115;
            var fin=new DispatcherTimer(DispatcherPriority.Background){Interval=TimeSpan.FromSeconds(BulleEnJeu)};
            fin.Tick+=(s,e)=>{fin.Stop();if(bulle115==w)FermerBulle();};
            fin.Start();
        }
        Window ConstruireInvitation(InvitationClub inv){
            var w=new Window{Width=386,SizeToContent=SizeToContent.Height,Title="HNH Club",
                WindowStartupLocation=WindowStartupLocation.Manual,ShowActivated=false,ShowInTaskbar=false,
                WindowStyle=WindowStyle.None,ResizeMode=ResizeMode.NoResize,Topmost=true,Background=Ui.B("CarteDense")};
            var refuser=B("invitation-non",L("Refuser","Decline"),()=>{AuClub("refuser",inv.Id);FermerBulle();});
            refuser.Style=(Style)Ui.Theme[typeof(Button)];
            var regler=B("invitation-reglages",L("Régler avant de rejoindre","Adjust settings before joining"),()=>AccepterAmi(inv,true));
            regler.Style=(Style)Ui.Theme[typeof(Button)];
            var accepter=B("invitation-oui",L("Rejoindre","Join"),()=>AccepterAmi(inv),"Principal");
            var texte=Ui.Txt(inv.NomVu+L(" t’invite à jouer"," invited you to play"),22,"Texte",true);
            texte.MaxHeight=76;texte.TextWrapping=TextWrapping.Wrap;
            bool joue=E.JeuLance||jeuVu;
            w.Content=new Border{Background=Ui.B("CarteDense"),BorderBrush=Ui.B("BordCarte"),BorderThickness=new Thickness(1),Padding=new Thickness(21,17,21,17),
                Child=Ui.Pile(Ui.Txt("HNH CLUB    /    SERIES "+OnlineXS.Serie,12,"Bon",true),texte.Marge(0,6,0,8),
                Ui.Note((joue?L("Enregistre et quitte ton jeu : tu le rejoins aussitôt. ","Save and quit your game: you join right after. "):"")+
                    L("Le relais voit ton adresse IP. Tes amis ne la voient pas. Rejoindre utilise tes réglages Online.",
                    "The relay sees your IP. Friends cannot see it. Join using your Online settings.")),
                Ui.Rangee(accepter,refuser).Marge(0,13,0,0),
                joue?null:Ui.Rangee(regler).Marge(0,5,0,0))};
            Rect r=SystemParameters.WorkArea;w.Left=r.Right-w.Width-18;w.Top=r.Bottom-270;
            w.ContentRendered+=(s,e)=>{w.Top=Math.Max(r.Top,r.Bottom-w.ActualHeight-18);};
            w.KeyDown+=(s,e)=>{if(e.Key==Key.Escape)FermerBulle();};
            w.Closed+=(s,e)=>{if(bulle115==w){bulle115=null;bulleDe="";}};
            return w;
        }

        // ---------- L'ancienne liste du menu F4 ----------

        async Task PreparerAmisF4(){
            Dictionary<string,string> amis=null;
            try{amis=await Task.Run(()=>Invitation1151.Amis());}catch(Exception){}
            if(amis==null||CodeSession.Fichier.Length==0||ferme115)return;
            try{Invitation1151.PoserAmis(CodeSession.Fichier,amis);}catch(IOException){}catch(UnauthorizedAccessException){}
        }
        void FermerInvitationsF4(){relaisAmis115=false;}
    }
}
