// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Threading;
using O = Hnh.Online;

namespace Hnh {
    // Le HNH Club : ma carte, deux grands boutons, une seule zone d'état, mes amis, les dernières soirées.
    // La préparation est dans VueAuto.cs, la demande dans OnlineRapide.cs, les invitations dans Invitations1151.cs ; les mots de la zone
    // d'état, dans Club1160.cs.
    sealed partial class VuePrincipale {
        internal const int PageReglagesClubNo=24;
        // Remplaçables : un essai ne touche jamais au vrai presse-papiers.
        internal Func<string> LirePresse=()=>Clipboard.ContainsText()?Clipboard.GetText():"";
        internal Action<string> EcrirePresse=t=>Clipboard.SetText(t);

        string envieClub="";                    // « creer », « rejoindre » ou « reprendre » : le clic du joueur, gardé le temps de la préparation
        bool hoteDemande,annuleClub,champClub;  // la demande en route est celle d'un hôte ; le joueur l'a annulée ; le champ du code est ouvert
        bool refaitClub;                        // la préparation a déjà été refaite toute seule pour ce clic
        Invitation1151 voulue115;               // l'invitation acceptée pendant la préparation : elle se rejoint juste après
        string codeRefuse="",codeCopie="";      // le code qui vient d'échouer ne repart pas tout seul ; le mien ne se rejoint pas
        string titreSouci="",souciClub="",gesteSouci="",etapePrepa="";
        string inviterApres="";                 // l'ami choisi avant l'ouverture de la partie : son invitation part dès qu'elle est ouverte
        int? finClub;                           // le code de sortie de la dernière partie, tant que rien d'autre n'est demandé
        bool jeuTrouve=true,manqueVc,autreJeu;
        Club1160.Suivi suiviClub;
        Club1160.Salon salonClub=new Club1160.Salon{Etat=-1};
        bool lectureClub;

        // ---------- Où on en est ----------

        bool EnPartieClub {get{return E.JeuLance&&(suiviClub!=null||CodeSession.Fichier.Length>0);}}
        // (Pour l'affichage. Le jeu ouvert à part est relu au clic.)
        bool CalmeClub {get{return O.Allume&&!onlineOccupe&&!E.Occupe&&!E.JeuLance&&!autreJeu;}}
        bool LibreClub {get{return CalmeClub&&acceptee115==null;}}
        // Ce clic se garde aussi pendant la préparation : la partie part toute seule juste après.
        bool ClicClub {get{return LibreClub||autoOccupe&&envieClub.Length==0&&acceptee115==null;}}
        Club1160.Situation SituationClub(){
            var s=new Club1160.Situation{Allume=O.Allume,EnPartie=EnPartieClub};
            if(s.EnPartie){
                s.Hote=CodeSession.Hote;s.Code=s.Hote&&CodeSession.Lire().Length>0;
                s.Phase=salonClub.Etat;s.Joueurs=salonClub.Joueurs;s.Secondes=suiviClub==null?0:suiviClub.Secondes;
                return s;
            }
            s.JeuTrouve=jeuTrouve;s.ManqueVc=manqueVc;s.AutreJeu=autreJeu||E.JeuLance;
            s.Pret=DisponibleAuto;s.Prepare=autoOccupe;s.Echec=!s.Pret&&!autoOccupe&&faitPour==OnlineXS.Serie;
            s.Detail=autoOccupe?etapePrepa:Club1160.Bilan(bilanAuto);
            s.Occupe=(E.Occupe||onlineOccupe)&&!autoOccupe;
            s.Envie=envieClub;s.Demande=etapeRapide;
            var invitation=acceptee115??(envieClub=="rejoindre"?voulue115:null);
            s.Invitation=invitation==null?"":invitation.Nom;s.Regler=reglerInvitation115;
            s.Attend=InvitationsClub().Select(i=>i.Nom).FirstOrDefault()??"";
            s.TitreSouci=titreSouci;s.Souci=souciClub;s.GesteSouci=gesteSouci;
            s.Fin=finClub;s.Revenir=dernierSalon1156.Length>0;s.Reprise=LaReprise()!=null;
            return s;
        }
        void OublierSouci(){titreSouci=souciClub=gesteSouci="";finClub=null;}
        // Un refus. Au Club, la zone d'état le dit ; ailleurs, le bandeau.
        void DireSouci(string titre,string message,string geste=""){
            if(Page!=PageOnlineNo){Dire("HNH Club   ·   "+message,"Alerte");return;}
            titreSouci=titre;souciClub=message;gesteSouci=geste;finClub=null;
            Journal.Info("HNH Club : "+titre+". "+message);
        }
        // Ce que fait la préparation. Au Club, dans la zone d'état.
        void DirePreparation(string brut,string dit,string couleur="Accent"){
            etapePrepa=dit;
            Journal.Info("HNH Club : "+brut);
            if(Page==PageOnlineNo)ActualiserClub();else Dire(dit,couleur);
        }

        // ---------- Les gestes ----------

        // Tout de suite si tout est prêt, sinon dès que la préparation est finie. Sans dossier de jeu, la zone d'état le demande et le clic reste gardé.
        void Vouloir(string envie,Invitation1151 invitation=null){
            OublierSouci();
            if(!ClicClub||!autoOccupe&&VerrouVersion){inviterApres="";Rafraichir();return;}
            envieClub=envie;voulue115=invitation;refaitClub=false;
            hoteDemande=envie=="creer"||envie=="reprendre"&&repriseHote;
            // (Le champ du code, s'il est à l'écran, s'éteint avec les boutons.)
            if(autoOccupe){if(Retrouver(Zone,"rapide-code")!=null)Rafraichir();else ActualiserClub();}
            else if(DisponibleAuto)SuiteClub();
            else{PreparationAuto(false);ActualiserClub();}
        }
        void SuiteClub(){
            string e=envieClub;
            // (La préparation a échoué : le clic attend « Réessayer ».)
            if(e.Length==0||!DisponibleAuto)return;
            envieClub="";
            var invitation=voulue115;
            if(Page!=PageOnlineNo){
                inviterApres="";voulue115=null;
                // (Le jeu ne part pas dans le dos du joueur, mais son clic ne se perd pas sans un mot.)
                Dire(L("Tout est prêt. Reviens dans le HNH Club et clique à nouveau.","Everything is ready. Go back to HNH Club and click again."),"Bon");
                return;
            }
            if(invitation!=null){AccepterAmi(invitation);return;}
            PartirRapide(hoteDemande,e=="reprendre");
        }
        void RejoindreClub(){
            var invitation=InvitationsClub().FirstOrDefault();
            if(invitation!=null){AccepterAmi(invitation);return;}
            // Le presse-papiers n'est lu qu'à ce clic. Un texte qui n'est pas une invitation n'est ni montré ni gardé.
            string presse="";
            try{presse=Club1160.Code(LirePresse());}catch(ExternalException){}
            if(presse.Length>0&&presse!=codeCopie&&presse!=codeRefuse)entreeRapide=presse;
            string code=Club1160.Code(entreeRapide);
            if(code.Length>0&&code!=codeRefuse){entreeRapide=code;Vouloir("rejoindre");return;}
            champClub=true;
            Rafraichir();
            Viser("rapide-code");
        }
        // L'identifiant que son ami vient de lui envoyer, s'il est déjà copié, remplit le champ : il ne reste que le nom. Lu à ce clic seulement, jamais le sien.
        void AjouterUnAmi(){
            string id="";
            try{id=Club1160.Identifiant(LirePresse());}catch(ExternalException){}
            var moi=id.Length>0?Lu("moi"):null;
            if(id.Length>0&&(moi==null||!String.Equals(O.Mot(moi.R,"id"),id,StringComparison.OrdinalIgnoreCase)))amiId=id;
            Aller(PageAmisNo);
        }
        void EntrerCode(){
            string code=Club1160.Code(entreeRapide);
            if(code.Length>0)entreeRapide=code;
            if(entreeRapide.Trim().Length==0)return;
            codeRefuse="";
            Vouloir("rejoindre");
        }
        void AnnulerClub(){
            OublierSouci();
            envieClub=inviterApres=entreeRapide="";acceptee115=voulue115=null;reglerInvitation115=false;
            // (La demande en route s'arrête à son prochain pas : « garder », dans PartirRapide.)
            if(etapeRapide.Length>0){annuleClub=true;etapeRapide=L("Annulation…","Cancelling…");Oublier();}
            Rafraichir();
        }
        void RejoindreRegle(){
            if(acceptee115==null||onlineOccupe||VerrouVersion)return;
            reglerInvitation115=false;
            Aller(PageOnlineNo);
            TourSocial();
        }
        void CopierInvitation(){
            string code=CodeSession.Lire();
            if(code.Length==0){ActualiserClub();return;}
            try{EcrirePresse(code);codeCopie=code;Dire(L("Invitation copiée. Envoie-la en privé à ton ami.","Invitation copied. Send it to your friend privately."),"Bon");}
            catch(ExternalException){Dire(L("Windows n’a pas voulu copier. Réessaie.","Windows did not copy it. Try again."),"Alerte");}
        }
        // Le clic du joueur reste la seule cause de l'envoi. Sans partie ouverte, elle se crée d'abord.
        void InviterClub(string id){
            if(CodeSession.Hote&&E.JeuLance&&CodeSession.Lire().Length>0){InviterF4(id);return;}
            inviterApres=id;
            if(EnPartieClub)ActualiserClub();else Vouloir("creer");
        }
        void Viser(string id){
            Dispatcher.BeginInvoke(DispatcherPriority.Input,new Action(()=>{var e=Retrouver(Zone,id);if(e!=null&&question==null)e.Focus();}));
        }

        // ---------- La page ----------

        // Les morceaux qui bougent se refont seuls : le champ du code garde ce qui s'y écrit.
        readonly List<Action> zonesClub=new List<Action>();
        string marqueClub="";
        DispatcherTimer minuteurClub;
        Border ZoneClub(Func<FrameworkElement> faire){
            var b=new Border();
            Action refaire=()=>b.Child=faire();
            zonesClub.Add(refaire);refaire();
            return b;
        }
        string MarqueClub(){
            var r=LaReprise();
            return String.Join("|",Club1160.Decrire(SituationClub()).Marque,r==null?"":r.Titre,String.Join(",",InvitationsClub().Select(i=>i.Id+i.Limite.Ticks)),
                inviterApres,dernierEnvoi115,occupe115,relaisAmis115,ClicClub);
        }
        void ActualiserClub(){
            if(Page!=PageOnlineNo||zonesClub.Count==0)return;
            // (Le jeu ouvert à part vient de se fermer : tout se relit, et les boutons reviennent.)
            if(autreJeu&&!E.JeuLance&&!GptUpdate.GameActive){Rafraichir();return;}
            string m=MarqueClub();
            if(m==marqueClub)return;
            marqueClub=m;
            string choisi=AuClavier();
            foreach(var refaire in zonesClub)refaire();
            Reprendre(choisi);
        }
        async void TourClub(){
            if(Page!=PageOnlineNo){minuteurClub.Stop();return;}
            if(lectureClub||!IsVisible||Fenetre!=null&&Fenetre.WindowState==WindowState.Minimized)return;
            if(E.JeuLance&&suiviClub!=null){
                var suivi=suiviClub;
                lectureClub=true;
                try{
                    var lu=await Task.Run(()=>suivi.Lire());
                    if(suivi==suiviClub)salonClub=lu;
                }finally{lectureClub=false;}
            }
            ActualiserClub();
        }
        FrameworkElement PageClub(){
            // On arrive : un clic gardé d'avant ne part plus (sauf si tout est déjà en route), et la partie à reprendre se relit.
            if(apparition){
                if(!autoOccupe&&!EnPartieClub&&etapeRapide.Length==0)envieClub=inviterApres="";
                if(!enRoute.Contains("reprise"))lus.Remove("reprise");
            }
            jeuTrouve=OnlineXS.Jeu.Length>0;
            manqueVc=!DisponibleAuto&&!autoOccupe&&faitPour==OnlineXS.Serie&&InstallUnClic.ManqueVc(OnlineXS.Bin)!=null;
            // (Sans préparation possible, un autre jeu HNH est ouvert : la zone d'état doit le dire.)
            autreJeu=jeuVu||!E.JeuLance&&!autoOccupe&&!DisponibleAuto&&GptUpdate.GameActive;
            zonesClub.Clear();
            var p=Ui.Pile(Ui.Titre(NomPage(PageOnlineNo),Ui.Pastille(L("Joue avec tes amis. Un clic, et le jeu se lance tout seul.","Play with your friends. One click, and the game starts by itself."))));
            p.Children.Add(ZoneClub(CarteReprise));
            p.Children.Add(ZoneClub(CartesInvitations));
            p.Children.Add(CarteMembre());
            if(!EnPartieClub){
                p.Children.Add(ZoneClub(GrandsChoix));
                if(champClub)p.Children.Add(CarteCode());
            }
            p.Children.Add(ZoneClub(CarteEtat));
            string prudence=Prudence1160.Message??"";
            if(prudence.Length>0)p.Children.Add(CarteMonde(Prudence1160.Monde,prudence,Prudence1160.Retablir));
            p.Children.Add(Briques.Grille(420,2,ZoneClub(CarteAmis),CarteSoirees()));
            p.Children.Add(AccordsInvitations());
            if(prudence.Length==0)p.Children.Add(CarteMonde(Prudence1160.Monde,"",null));
            var reglages=Briques.Tuile("club-reglages",Icones.Curseurs,NomPage(PageReglagesClubNo),L("L’image, ta sauvegarde en ligne, les campagnes, le bilan et l’aide.","Graphics, your online save, campaigns, the report and help."),()=>Aller(PageReglagesClubNo));
            reglages.Background=Ui.B("Carte");
            p.Children.Add(reglages.Marge(0,0,0,16));
            marqueClub=MarqueClub();
            if(minuteurClub==null){
                minuteurClub=new DispatcherTimer(DispatcherPriority.Background){Interval=TimeSpan.FromSeconds(2)};
                minuteurClub.Tick+=(s,e)=>TourClub();
            }
            minuteurClub.Start();
            ProgrammerAuto();
            return p;
        }

        // Un rond, avec la première lettre du nom.
        static FrameworkElement RondNom(string nom,double cote){
            var g=new Grid{Width=cote,Height=cote,VerticalAlignment=VerticalAlignment.Center};
            g.Children.Add(new Plaque{Background=Ui.B("CapsuleFond"),BorderBrush=Ui.B("CapsuleBord"),Trait=1.4});
            nom=(nom??"").Trim();
            FrameworkElement dedans;
            if(nom.Length==0)dedans=Icones.Voir(Icones.Personne,Math.Round(cote*.5),Ui.B("Texte"));
            else dedans=Ui.Grand(StringInfo.GetNextTextElement(nom).ToUpper(Langue.Culture),Math.Round(cote*.42)).Marge(0,0,0,Math.Round(cote*.04));
            dedans.HorizontalAlignment=HorizontalAlignment.Center;dedans.VerticalAlignment=VerticalAlignment.Center;
            g.Children.Add(dedans);
            return g;
        }
        // Un dessin, un nom, une phrase dessous, et à droite ce qu'on peut faire.
        static FrameworkElement LigneClub(FrameworkElement dessin,double espace,string nom,double lettres,string dessous,params FrameworkElement[] droite){
            var gauche=new DockPanel{LastChildFill=true};
            dessin.Margin=new Thickness(0,0,espace,0);dessin.VerticalAlignment=VerticalAlignment.Center;
            DockPanel.SetDock(dessin,Dock.Left);gauche.Children.Add(dessin);
            var titre=lettres>18?Ui.Grand(nom,lettres,"Texte",false):Ui.Txt(nom,lettres,"Texte",true);
            titre.TextTrimming=TextTrimming.CharacterEllipsis;
            var mots=Ui.Pile(titre,String.IsNullOrEmpty(dessous)?null:Ui.Txt(dessous,lettres>18?14:13.5,"Doux").Marge(0,lettres>18?3:0,0,0));mots.VerticalAlignment=VerticalAlignment.Center;
            gauche.Children.Add(mots);
            var d=new DockPanel{LastChildFill=true};
            var pile=new StackPanel{Orientation=Orientation.Horizontal,VerticalAlignment=VerticalAlignment.Center};
            foreach(var b in droite.Where(b=>b!=null)){b.Margin=new Thickness(10,0,0,0);b.VerticalAlignment=VerticalAlignment.Center;pile.Children.Add(b);}
            DockPanel.SetDock(pile,Dock.Right);d.Children.Add(pile);
            d.Children.Add(gauche);
            return d;
        }
        // Ma carte de membre. (Le personnage se crée en jeu : le launcher n'en a pas d'image.)
        FrameworkElement CarteMembre(){
            var moi=O.Outil.Present?Lu("moi"):null;
            bool lu=moi!=null&&moi.Ok;
            string nom=lu?O.Mot(moi.R,"nom"):"",repere=lu?Repere(moi.R):null;
            // (Le repère reste lisible en entier : c'est lui qu'un ami compare.)
            string dessous=!O.Outil.Present?L("Ta carte arrive après la préparation.","Your card comes after getting ready."):moi==null?L("Lecture…","Reading…"):!lu?moi.Texte:
                (nom.Length==0?L("Choisis le nom que tes amis verront.","Choose the name your friends will see."):L("Membre du HNH Club","HNH Club member"))+(repere==null?"":"   ·   "+repere);
            var pseudo=B("perso-direct",nom.Length>0||!lu?L("Mon pseudo","My name"):L("Choisir mon pseudo","Choose my name"),()=>Aller(PagePersoNo),lu&&nom.Length==0?"Principal":null,lu);
            var copier=Copie("mon-id-copier",lu?O.Mot(moi.R,"id"):"");
            copier.Content=L("Copier mon identifiant","Copy my ID");
            copier.ToolTip=L("Donne-le à un ami : il pourra t’ajouter.","Give it to a friend: they can add you.");
            var carte=Ui.Carte(LigneClub(RondNom(nom,54),17,nom.Length>0?nom:L("Sans pseudo","No name yet"),22,dessous,pseudo,copier));
            carte.Padding=new Thickness(20,13,22,13);
            AutomationProperties.SetAutomationId(carte,"club-membre");
            return carte;
        }

        // ---------- Reprendre après un arrêt brutal ----------

        // La réponse du service à « reprise ». Une page de démonstration pose la sienne ici, sans service.
        internal Func<OnlineReponse> RepriseFournie;
        OnlineReponse repriseLue;
        DateTime repriseRecue;
        bool repriseHote;
        // Rien : pas de partie à reprendre, ou un service qui ne connaît pas encore cette demande.
        Club1160.Reprise LaReprise(){
            if(E.JeuLance||!O.Allume||RepriseFournie==null&&!O.Outil.Present)return null;
            var r=RepriseFournie!=null?RepriseFournie():Lu("reprise");
            if(r!=repriseLue){repriseLue=r;repriseRecue=DateTime.UtcNow;}
            return Club1160.LireReprise(r,(DateTime.UtcNow-repriseRecue).TotalSeconds);
        }
        FrameworkElement CarteReprise(){
            var r=LaReprise();
            // (Déjà en route : la zone d'état prend la suite.)
            if(r==null||envieClub.Length>0||etapeRapide.Length>0||acceptee115!=null)return null;
            var oui=GrandBlanc("club-reprendre",L("Reprendre la partie","Resume the session"),()=>{repriseHote=r.Hote;Vouloir("reprendre");},ClicClub);
            var non=Ui.Bouton(L("Non merci","No thanks"),()=>Puis("reprise-oublier"),"Lien",!onlineOccupe);
            AutomationProperties.SetAutomationId(non,"club-reprise-non");
            var carte=Ui.Carte(LigneClub(Ui.Icone("Accent",30),18,r.Titre,22,r.Aide,non,oui));
            carte.Padding=new Thickness(24,17,22,17);
            AutomationProperties.SetAutomationId(carte,"club-reprise");
            return Ui.AvecBarre(carte,"Accent");
        }
        static Button GrandBlanc(string id,string texte,Action clic,bool libre){
            var b=Ui.Bouton(texte,clic,"Jouer",libre);
            b.FontSize=19;b.MinWidth=0;b.MinHeight=52;b.Padding=new Thickness(24,4,28,6);
            AutomationProperties.SetAutomationId(b,id);
            return b;
        }

        // ---------- Créer, rejoindre ----------

        static string AccordRelais {get{return L("En cliquant, j’accepte le relais : il voit mon adresse IP. Les autres joueurs ne la voient pas.",
            "By clicking, I agree to use the relay: it sees my IP address. Other players cannot see it.");}}
        Button GrandChoix(string id,Geometry dessin,string titre,string phrase,Action clic){
            var rond=new Grid{Width=58,Height=58,Margin=new Thickness(0,0,20,0),VerticalAlignment=VerticalAlignment.Center};
            rond.Children.Add(new Plaque{Background=Ui.B("Blanc")});
            var i=Icones.Voir(dessin,28,Ui.B("Encre"),2.1);i.HorizontalAlignment=HorizontalAlignment.Center;i.VerticalAlignment=VerticalAlignment.Center;
            rond.Children.Add(i);
            var d=new DockPanel{LastChildFill=true};
            DockPanel.SetDock(rond,Dock.Left);d.Children.Add(rond);
            var mots=Ui.Pile(Ui.Grand(titre,24,"Texte",false),Ui.Txt(phrase,14.5).Marge(0,4,0,0));mots.VerticalAlignment=VerticalAlignment.Center;
            d.Children.Add(mots);
            var b=new Button{Style=Ui.S("Tuile"),Content=d,IsEnabled=ClicClub,Tag=FlecheTuile,Background=VerreGrand,BorderBrush=BordGrand,
                Padding=new Thickness(24,20,20,22),MinHeight=118,VerticalContentAlignment=VerticalAlignment.Center};
            b.Click+=(s,e)=>clic();
            AutomationProperties.SetAutomationId(b,id);AutomationProperties.SetName(b,titre+" · "+AccordRelais);
            return b;
        }
        static readonly Geometry FlecheTuile=Geometry.Parse("M0,0 L5,5 L0,10");
        FrameworkElement GrandsChoix(){
            var note=Ui.Txt(AccordRelais,13,"Doux");note.ToolTip=OnlineRapide.Relais;
            var attend=InvitationsClub().FirstOrDefault();
            return Ui.Pile(Briques.Grille(420,2,
                GrandChoix("rapide-creer",Icones.Jouer,L("Créer une partie","Create a session"),L("Chez toi, jusqu’à 4 joueurs.","At your place, up to 4 players."),()=>Vouloir("creer")),
                GrandChoix("rapide-rejoindre",Icones.Groupe,L("Rejoindre un ami","Join a friend"),attend!=null?attend.Nom+L(" t’attend."," is waiting for you."):
                    L("Copie son invitation, puis clique ici.","Copy their invitation, then click here."),RejoindreClub)),
                note.Marge(4,8,4,14));
        }
        FrameworkElement CarteCode(){
            bool libre=ClicClub;
            string nom=L("L’invitation de ton ami","Your friend’s invitation");
            var entrer=B("club-entrer",L("Rejoindre","Join"),EntrerCode,"Principal",libre&&entreeRapide.Trim().Length>0);
            var champ=Champ("rapide-code",nom,entreeRapide,2048,v=>{entreeRapide=v;entrer.IsEnabled=libre&&v.Trim().Length>0;});
            champ.IsEnabled=libre;
            champ.KeyDown+=(s,e)=>{if(e.Key==Key.Enter&&entrer.IsEnabled){e.Handled=true;EntrerCode();}};
            return Ui.Carte(Ui.Section(nom),Ui.Saisie(champ,entrer),
                Ui.Note(L("Ton ami clique sur « Copier l’invitation » et te l’envoie. Colle-la ici. S’il t’invite depuis sa liste d’amis, tu n’as rien à coller.",
                    "Your friend clicks “Copy the invitation” and sends it to you. Paste it here. If they invite you from their friends list, there is nothing to paste.")));
        }

        // ---------- La zone d'état ----------

        FrameworkElement CarteEtat(){
            var s=SituationClub();var e=Club1160.Decrire(s);
            var titre=new DockPanel{LastChildFill=true};
            var icone=Ui.Icone(e.Couleur,24);icone.Margin=new Thickness(0,0,12,0);icone.VerticalAlignment=VerticalAlignment.Center;
            DockPanel.SetDock(icone,Dock.Left);titre.Children.Add(icone);
            var mots=Ui.Grand(e.Titre,20,"Texte",false);mots.VerticalAlignment=VerticalAlignment.Center;titre.Children.Add(mots);
            var phrase=Ui.Txt(e.Phrase,14.5,"Doux");
            // (Un lecteur d'écran dit le changement sans qu'on aille le chercher.)
            AutomationProperties.SetAutomationId(phrase,"club-phrase");AutomationProperties.SetLiveSetting(phrase,AutomationLiveSetting.Polite);
            var pile=Ui.Pile(titre,phrase.Marge(36,4,0,0));
            if(e.Etape>0)pile.Children.Add(EtapesClub(e.Etape,s.EnPartie?s.Hote:s.Invitation.Length==0&&hoteDemande).Marge(36,14,0,0));
            if(e.Gestes.Length>0){
                var rangee=Ui.Rangee(e.Gestes.Select(GesteClub).ToArray());
                foreach(var b in rangee.Children.OfType<Button>())b.Margin=new Thickness(0,0,10,0);
                pile.Children.Add(rangee.Marge(36,14,0,4));
            }
            var carte=Ui.Carte(pile);
            carte.Padding=new Thickness(24,18,24,18);
            AutomationProperties.SetAutomationId(carte,"club-etat");
            return e.Couleur=="Doux"?carte:Ui.AvecBarre(carte,e.Couleur);
        }
        // Le chemin, de gauche à droite : fait, en cours, à venir.
        static FrameworkElement EtapesClub(int ici,bool hote){
            var noms=Club1160.Etapes(hote);
            var r=Ui.RangeeCentree();
            for(int i=1;i<=noms.Length;i++){
                bool fait=i<ici||i==ici&&ici==noms.Length;
                var d=new StackPanel{Orientation=Orientation.Horizontal,Margin=new Thickness(0,0,0,4)};
                var icone=Ui.Icone(fait?"Bon":i==ici?"Accent":"Doux",18);icone.Margin=new Thickness(0,0,8,0);icone.VerticalAlignment=VerticalAlignment.Center;
                d.Children.Add(icone);
                var t=Ui.Txt(noms[i-1],13.5,i==ici?"Texte":"Doux",i==ici);t.TextWrapping=TextWrapping.NoWrap;d.Children.Add(t);
                if(i<noms.Length)d.Children.Add(new Border{Width=26,Height=1.4,Background=Ui.B("Bord"),Margin=new Thickness(12,1,12,0),VerticalAlignment=VerticalAlignment.Center});
                r.Children.Add(d);
            }
            return r;
        }
        Button GesteClub(string geste){
            bool libre=LibreClub;
            // (« dossier », « reessayer » : aussi quand une invitation acceptée n'attend plus que cela.)
            switch(geste){
                case "allumer":return B("club-allumer",L("Allumer","Turn on"),()=>ChoisirOnline(true),"Principal");
                case "dossier":return B("xs-jeu",L("Choisir mon dossier de jeu","Choose my game folder"),DossierJeuAuto,"Principal",CalmeClub);
                case "vc":return B("xs-vc",L("Télécharger chez Microsoft","Download from Microsoft"),OuvrirVc,"Principal");
                case "reessayer":return B("xs-reessayer",L("Réessayer","Try again"),()=>PreparationAuto(false),"Principal",CalmeClub);
                case "reglages":return B("club-voir-reglages",NomPage(PageReglagesClubNo),()=>Aller(PageReglagesClubNo));
                case "copier":return B("copier-invitation",L("Copier l’invitation","Copy the invitation"),CopierInvitation,"Principal",CodeSession.Lire().Length>0);
                case "annuler":return B("annuler-invitation",L("Annuler","Cancel"),AnnulerClub);
                case "regle":return B("rejoindre-apres-reglages",L("Rejoindre","Join"),RejoindreRegle,"Principal",CalmeClub);
                case "revenir":return B("online-revenir",L("Rejoindre à nouveau","Join again"),RevenirSalon1156,"Principal",libre&&DisponibleAuto);
                case "oublier":return B("online-oublier",L("Oublier","Forget"),()=>{OublierSalon1156();entreeRapide="";Rafraichir();},null,libre);
                case "bilan":return B("bilan-fin",L("Voir le bilan","See the report"),RapportOnline1152.Ouvrir,null,RapportOnline1152.Dernier!=null);
                case "pseudo":return B("club-pseudo",L("Choisir mon pseudo","Choose my name"),()=>Aller(PagePersoNo),"Principal");
                case "maj":return B("club-maj",NomPage(1),()=>Aller(1),"Principal");
                case "rejoindre":return B("club-encore",L("Réessayer","Try again"),EntrerCode,"Principal",libre&&entreeRapide.Trim().Length>0);
                default:return B("club-encore",L("Réessayer","Try again"),()=>Vouloir("creer"),"Principal",libre);
            }
        }
        void OuvrirVc(){
            try{System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(InstallUnClic.LienVcRedist){UseShellExecute=true});}
            catch(Exception e){Dire(e.Message,"Alerte");}
        }

        // ---------- Les invitations et les amis ----------

        List<Invitation1151> InvitationsClub(){
            var t=DateTime.UtcNow;
            return E.JeuLance?new List<Invitation1151>():new[]{proposee115}.Concat(attente115).Where(i=>i!=null&&i.Limite>t).ToList();
        }
        FrameworkElement CartesInvitations(){
            var p=Ui.Pile();
            foreach(var x in InvitationsClub()){
                var inv=x;
                var oui=GrandBlanc("club-invitation-oui",L("Rejoindre","Join"),()=>AccepterAmi(inv),ClicClub);
                AutomationProperties.SetName(oui,L("Rejoindre ","Join ")+inv.Nom+" · "+AccordRelais);
                var non=Ui.Bouton(L("Refuser","Decline"),()=>{RetirerInvitation(inv);ActualiserClub();},"Lien");
                AutomationProperties.SetAutomationId(non,"club-invitation-non");
                var carte=Ui.Carte(LigneClub(RondNom(inv.Nom,54),17,inv.Nom+L(" t’invite à jouer"," invited you to play"),22,AccordRelais,non,oui));
                carte.Padding=new Thickness(20,15,22,15);
                AutomationProperties.SetAutomationId(carte,"club-invitation");
                p.Children.Add(Ui.AvecBarre(carte,"Bon"));
            }
            return p;
        }
        const int AmisVus=6,SoireesVues=5;
        // Une carte à liste : son titre, et peut-être un bouton à droite. Les deux cartes côte à côte commencent à la même hauteur.
        static Border CarteListe(string id,string titre,Button bouton,out Panel pile){
            var d=new DockPanel{LastChildFill=true,MinHeight=38};
            if(bouton!=null){bouton.Margin=new Thickness(12,0,0,0);bouton.VerticalAlignment=VerticalAlignment.Center;DockPanel.SetDock(bouton,Dock.Right);d.Children.Add(bouton);}
            var t=Ui.Section(titre);t.Margin=new Thickness(0);t.VerticalAlignment=VerticalAlignment.Center;d.Children.Add(t);
            var carte=Ui.Carte(d);
            carte.Padding=new Thickness(26,16,24,17);
            d.Margin=new Thickness(0,0,0,12);
            AutomationProperties.SetAutomationId(carte,id);
            pile=(Panel)carte.Child;
            return carte;
        }
        FrameworkElement CarteAmis(){
            Panel pile;
            var carte=CarteListe("club-amis",L("Mes amis","My friends"),B("amis-direct",L("Ajouter un ami","Add a friend"),AjouterUnAmi),out pile);
            var r=O.Outil.Present?Lu("amis"):null;
            if(r==null){pile.Children.Add(Ui.Note(O.Outil.Present?L("Lecture…","Reading…"):L("Ta liste arrive après la préparation.","Your list comes after getting ready.")));return carte;}
            if(!Arrivee(pile,r))return carte;
            var amis=Invitation1151.Carnet(r.R);
            if(amis.Count==0){
                pile.Children.Add(Ui.Note(L("Personne pour l’instant. Échangez vos identifiants, puis ajoutez-vous tous les deux : ensuite, un clic suffit pour inviter.",
                    "Nobody yet. Swap your IDs and add each other: after that, one click is enough to invite.")));
                return carte;
            }
            var reperes=O.Liste(r.R,"amis").GroupBy(a=>O.Mot(a,"id"),StringComparer.OrdinalIgnoreCase).ToDictionary(g=>g.Key,g=>Repere(g.First()),StringComparer.OrdinalIgnoreCase);
            bool hote=CodeSession.Hote&&E.JeuLance,ouverte=hote&&CodeSession.Lire().Length>0,revenir=!EnPartieClub&&dernierSalon1156.Length>0;
            // Hors partie, « Inviter » crée la partie d'abord. Un invité n'invite personne ; sans le relais habituel, seule l'invitation copiée sert.
            bool peut=hote?relaisAmis115&&!occupe115:ClicClub;
            var invitations=InvitationsClub();
            int n=0;
            foreach(var ami in amis.OrderBy(a=>invitations.Any(i=>i.Id==a.Key)?0:revenir&&a.Key==amiSalon1156?1:2)){
                string id=ami.Key,repere;
                if(!hote&&n==AmisVus)break;
                if(n++>0)pile.Children.Add(Briques.Trait(9,9));
                reperes.TryGetValue(id,out repere);
                var invitation=invitations.FirstOrDefault(i=>i.Id==id);
                bool choisi=inviterApres==id;
                Button rejoindre=invitation!=null?B("club-rejoindre",L("Rejoindre","Join"),()=>AccepterAmi(invitation),"Principal",ClicClub):
                    revenir&&id==amiSalon1156?B("club-rejoindre",L("Rejoindre","Join"),RevenirSalon1156,null,LibreClub&&DisponibleAuto):null;
                Button inviter=EnPartieClub&&!hote||invitation!=null?null:choisi?B("club-ne-pas-inviter",L("Annuler","Cancel"),()=>{if(EnPartieClub){inviterApres="";ActualiserClub();}else AnnulerClub();}):
                    B("envoyer-invitation",L("Inviter","Invite"),()=>InviterClub(id),ouverte?"Principal":null,peut);
                foreach(var b in new[]{rejoindre,inviter})if(b!=null)AutomationProperties.SetName(b,b.Content+" "+ami.Value);
                if(inviter!=null&&!hote&&!choisi)inviter.ToolTip=L("Ta partie se crée, puis l’invitation part.","Your session is created, then the invitation is sent.");
                pile.Children.Add(LigneClub(RondNom(ami.Value,38),12,ami.Value,15.5,choisi?L("L’invitation part dès que ta partie est ouverte.","The invitation leaves as soon as your session is open."):repere,rejoindre,inviter));
            }
            if(!hote&&amis.Count>AmisVus)pile.Children.Add(Ui.Bouton(L("Voir mes ","See my ")+amis.Count+L(" amis"," friends"),()=>Aller(PageAmisNo),"Lien").Marge(-8,8,0,0));
            string mot=!hote?"":!relaisAmis115?L("Pour cette partie, envoie l’invitation toi-même : clique sur « Copier l’invitation ».","For this session, send the invitation yourself: click “Copy the invitation”."):dernierEnvoi115;
            if(mot.Length>0)pile.Children.Add(Ui.Note(mot).Marge(0,12,0,0));
            return carte;
        }

        // ---------- Les dernières soirées, le monde partagé ----------

        List<Club1160.Soiree> soireesClub;
        string soireesDe,soireesEnRoute;
        List<Club1160.Soiree> LesSoirees(){
            string foyer=OnlineXS.Foyer;
            if(soireesClub!=null&&soireesDe==foyer)return soireesClub;
            if(O.Outil.Immediat){soireesDe=foyer;return soireesClub=Club1160.Soirees(foyer,SoireesVues);}
            if(soireesEnRoute!=foyer)ChargerSoirees(foyer);
            return null;
        }
        async void ChargerSoirees(string foyer){
            soireesEnRoute=foyer;
            var lues=await Task.Run(()=>Club1160.Soirees(foyer,SoireesVues));
            if(soireesEnRoute!=foyer)return;
            soireesEnRoute=null;soireesClub=lues;soireesDe=foyer;
            if(Page==PageOnlineNo&&question==null)Rafraichir();
        }
        FrameworkElement CarteSoirees(){
            Panel pile;
            var carte=CarteListe("club-soirees",L("Dernières soirées","Last sessions"),null,out pile);
            var soirees=LesSoirees();
            if(soirees==null||soirees.Count==0)pile.Children.Add(Ui.Note(soirees==null?L("Lecture…","Reading…"):L("Tes parties en ligne s’afficheront ici.","Your online sessions will show up here.")));
            else for(int i=0;i<soirees.Count;i++){
                var s=soirees[i];var partie=new Partie{Date=s.Date,Minutes=s.Minutes};
                string quand=partie.Quand;
                if(i>0)pile.Children.Add(Briques.Trait(9,9));
                pile.Children.Add(Split(Ui.Txt(quand.Substring(0,1).ToUpper(Langue.Culture)+quand.Substring(1),14.5,"Texte",true),
                    Ui.Txt((s.Minutes>=1?partie.Duree+"   ·   ":"")+Club1160.Joueurs(s.Joueurs),14,"Doux")));
            }
            return carte;
        }
        // Une ligne. « message » : ce que le launcher a baissé après un arrêt du jeu, et de quoi le remettre.
        FrameworkElement CarteMonde(int niveau,string message,Action remettre){
            var ligne=Ui.Puce(niveau>=2?"Bon":"Doux",Club1160.Monde(niveau),15);
            var carte=message.Length==0?Ui.Carte(ligne.Marge(0,0,0,2)):Ui.Carte(Ui.Puce("Alerte",message,15),ligne,
                Ui.Rangee(B("prudence-retablir",L("Remettre comme avant","Put it back as before"),()=>{
                    try{remettre();}catch(Exception e){Dire(e.Message,"Alerte");}
                    Rafraichir();
                },null,!E.JeuLance&&!onlineOccupe)).Marge(28,6,0,0));
            carte.Padding=new Thickness(24,16,24,14);
            AutomationProperties.SetAutomationId(carte,"club-monde");
            return carte;
        }

        // ---------- Plus de réglages ----------

        FrameworkElement PageReglagesClub(){
            var p=PageEnLigne(NomPage(PageReglagesClubNo),L("Rien n’est obligatoire ici. Le HNH Club marche sans y toucher.","Nothing here is required. HNH Club works without changing any of it."));
            if(acceptee115!=null)
                p.Children.Add(Ui.AvecBarre(Ui.Carte(Ui.Section(L("Invitation de ","Invitation from ")+acceptee115.Nom),
                    Ui.Note(L("Règle ce que tu veux, puis rejoins la partie.","Change what you want, then join the session.")),
                    Ui.Rangee(GesteClub("regle"),GesteClub("annuler")).Marge(0,6,0,0)),"Bon"));
            p.Children.Add(ProfilAuto(false));
            if(DisponibleAuto)p.Children.Add(Ui.Carte(ReglageGenerationOnline(!VerrouVersion&&!onlineOccupe)));
            var pendant=Briques.Groupe(L("Pendant la partie","During the session"),
                ReglageClub("online-passation",L("Garder la partie quand l’hôte s’en va","Keep the session when the host leaves"),
                    L("L’hôte choisit F4 → Quitter et laisse le jeu ouvert quelques secondes : un ami reprend la partie.","The host picks F4 → Leave and keeps the game open for a few seconds: a friend takes over."),OnlineXS.Passation,v=>OnlineXS.Passation=v),
                ReglageClub("online-tenues",L("Voir les tenues des autres joueurs","See other players’ outfits"),null,OnlineXS.TenuesDistantes,v=>OnlineXS.TenuesDistantes=v),
                ReglageClub("online-passants",L("Comparer les passants proches","Compare nearby pedestrians"),L("Pour un diagnostic, à allumer sur les deux PC.","For diagnostics, turn it on on both PCs."),OnlineXS.PassantsProches,v=>OnlineXS.PassantsProches=v));
            ((FrameworkElement)((Panel)pendant.Child).Children[0]).Margin=new Thickness(0,0,0,14);
            p.Children.Add(pendant);
            OptionsEnLigne(p);
            p.Children.Add(DiagnosticOnline());
            p.Children.Add(Ui.Carte(Ui.Section(L("Les touches en jeu","Keys in game")),
                Briques.LigneTouche("F4",L("Le menu en ligne : amis, pseudos, quitter la partie.","The online menu: friends, names, leaving the session.")).Marge(0,2,0,9),
                Briques.LigneTouche("G",L("Monter en voiture, ou prendre le volant s’il est libre.","Get in a car, or take the wheel if it is free.")).Marge(0,0,0,9),
                Briques.LigneTouche(L("Maj + G","Shift + G"),L("À pied, près d’une voiture arrêtée : monter en passager si la portière coince. À bord : changer de siège.",
                    "On foot, next to a stopped car: get in as a passenger if the door sticks. Inside: change seats.")).Marge(0,0,0,6)));
            p.Children.Add(CartePartageOnline());
            p.Children.Add(Ui.Note(ProgressionEnLigne).Marge(4,0,4,10));
            p.Children.Add(B("online-actualiser",L("Actualiser","Refresh"),()=>{Oublier();Rafraichir();},null,!onlineOccupe).Marge(0,0,0,12));
            return p;
        }
        FrameworkElement ReglageClub(string id,string titre,string aide,bool allume,Action<bool> choisir){
            return Briques.Interrupteur(id,titre,aide,allume,!onlineOccupe,v=>{
                try{choisir(v);}
                catch(Exception){Dire(L("Impossible d’enregistrer ce choix.","Could not save this choice."),"Alerte");}
                Rafraichir();
            });
        }
    }
}
