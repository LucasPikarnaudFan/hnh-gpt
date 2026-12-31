// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Threading;

namespace Hnh {
    // La capsule d’icônes : l’accueil, l’image, les parties, les mods, les paramètres. Le rond « … » dessous a le reste : les commandes, les
    // sauvegardes, l’aide, la langue, la version. Les pages techniques gardent leur numéro ; on y va par « Paramètres » ou par « Aide », et
    // un bouton ramène d’où l’on vient.
    sealed partial class VuePrincipale {
        static string L(string fr,string en){return Langue.L(fr,en);}
        internal const int PageCommandesNo=12, PageParametresNo=13, PageAideNo=14, PagePlusieursNo=15, PageAvisNo=16;
        static readonly int[] Capsule={0,5,2,11,PageOnlineNo,1,PageParametresNo};
        static readonly int[] Haut={0,5,PageCommandesNo,11,2,8,1}, Bas={PageParametresNo,PageAideNo};
        static readonly Dictionary<int,int> Parents=new Dictionary<int,int>{
            {4,PageParametresNo},{9,PageParametresNo},{10,PageParametresNo},
            {3,PageAideNo},{6,PageAideNo},{7,PageAideNo},{PagePlusieursNo,0},{PageAvisNo,0},
            {PageCreerNo,PageOnlineNo},{PageRejoindreNo,PageOnlineNo},{PageReprendreNo,PageOnlineNo},{PagePersoNo,PageOnlineNo},{PageAmisNo,PageOnlineNo},{PageProfilsNo,PageOnlineNo},{PageReglagesClubNo,PageOnlineNo}};
        static int EntreeDe(int page){int p;return Parents.TryGetValue(page,out p)?p:page;}
        // Le nom de la version choisie, celui de ses boutons.
        string NomVersion {get{
            if(versionAttendue)return "PC43 R4";
            return !EnEssai?VersionOrdinaire:selection==MoteurTest.V1943R4?"PC43 R4":selection==MoteurTest.V1943R3?"PC43 R3":selection==MoteurTest.V1943?"PC43":selection.Build;
        }}
        Border volet;
        bool navMuette;

        static string NomPage(int page){
            switch(page){
                case 0:return L("Accueil","Home");
                case 1:return L("Mises à jour","Updates");
                case 2:return L("Mes parties","My sessions");
                case 3:return L("Diagnostic","Health check");
                case 4:return L("Version du jeu","Game version");
                case 5:return L("Image","Graphics");
                case 6:return L("Rapport","Report");
                case 7:return L("Journal","Launcher log");
                case 8:return L("Sauvegardes","Saves");
                case 9:return L("Options avancées","Advanced options");
                case 10:return "Performance Hunter";
                case 11:return "Mods";
                case PageCommandesNo:return L("Commandes","Controls");
                case PageParametresNo:return L("Paramètres","Settings");
                case PagePlusieursNo:return L("Plus de choix","More options");
                case PageAvisNo:return L("À savoir avant de jouer","Before you play");
                case PageOnlineNo:return "HNH Club";
                case PageCreerNo:return L("Créer","Create");
                case PageRejoindreNo:return L("Rejoindre","Join");
                case PageReprendreNo:return L("Reprendre une campagne","Resume a campaign");
                case PagePersoNo:return L("Mon pseudo","My nickname");
                case PageAmisNo:return L("Amis","Friends");
                case PageProfilsNo:return L("Mods et profils","Mods and profiles");
                case PageReglagesClubNo:return L("Plus de réglages","More settings");
                default:return L("Aide","Help");
            }
        }
        static readonly Geometry[] Dessins={Icones.Ecran,Icones.Mods,Icones.Aide,Icones.Tuiles,Icones.Personne,Icones.Groupe,Icones.Monde,Icones.Versions,Icones.Disquette,Icones.Loupe,Icones.Jouer};
        internal const int DessinImage=0, DessinMods=1, DessinAide=2, DessinTuiles=3, DessinSeul=4, DessinGroupe=5, DessinMonde=6, DessinVersions=7, DessinSauvegarde=8, DessinLoupe=9, DessinJouer=10;
        static Geometry IconeDe(int page){
            switch(page){
                case 0:return Icones.Maison;
                case 1:return Icones.Telecharger;
                case 2:return Icones.Jauge;
                case 3:return Icones.Bouclier;
                case 4:return Icones.Versions;
                case 5:return Icones.Ecran;
                case 6:return Icones.Feuille;
                case 7:return Icones.Lignes;
                case 8:return Icones.Disquette;
                case 9:return Icones.Curseurs;
                case 10:return Icones.Loupe;
                case 11:return Icones.Boite;
                case PageCommandesNo:return Icones.Manette;
                case PageParametresNo:return Icones.Engrenage;
                case PagePlusieursNo:return Icones.Tuiles;
                case PageAvisNo:return Icones.Attention;
                case PageOnlineNo:return Icones.Monde;
                case PageCreerNo:return Icones.Jouer;
                case PageRejoindreNo:return Icones.Droite;
                case PageReprendreNo:return Icones.Parties;
                case PagePersoNo:return Icones.Groupe;
                case PageAmisNo:return Icones.Groupe;
                case PageProfilsNo:return Icones.Mods;
                case PageReglagesClubNo:return Icones.Curseurs;
                default:return Icones.Aide;
            }
        }
        Button rond,solo;
        // La capsule, et le rond dessous. Trop peu de hauteur (une copie en cours, une petite fenêtre) : l’ensemble se réduit.
        Border Colonne(){
            var liste=new StackPanel{Margin=new Thickness(7,25,7,25)};
            foreach(int i in Capsule){
                if(i==PageParametresNo)liste.Children.Add(new Border{Height=1.4,Width=36,Background=Ui.B("Bord"),Margin=new Thickness(0,12,0,17)});
                var o=Entree(i);
                o.Margin=new Thickness(0,0,0,i==PageParametresNo?0:13);
                // Le HNH Club : montre seulement si le joueur ne l'a pas eteint.
                if(i==PageOnlineNo&&!Online.Allume)o.Visibility=Visibility.Collapsed;
                liste.Children.Add(o);
            }
            KeyboardNavigation.SetDirectionalNavigation(liste,KeyboardNavigationMode.Cycle);
            var capsule=new Grid{Width=68};
            capsule.Children.Add(new Plaque{Background=Ui.B("CapsuleFond"),BorderBrush=Ui.B("CapsuleBord"),Trait=1.4,IsHitTestVisible=false});
            capsule.Children.Add(liste);
            rond=new Button{Style=Ui.S("Rond"),Content=Icones.Voir(Icones.Points,25,Ui.B("Texte")),Margin=new Thickness(0,17,0,0)};
            rond.Nomme("menu-plus",L("Plus : commandes, sauvegardes, aide, langue","More: controls, saves, help, language"));
            rond.Click+=(s,e)=>MenuPlus();
            // Le retour au solo, en un clic, tant qu'une page du HNH Club est affichee.
            solo=new Button{Content="Solo",Width=68,Padding=new Thickness(0,4,0,5),Margin=new Thickness(0,12,0,0)};
            solo.Nomme("solo",L("Revenir au solo","Back to solo"));
            solo.Click+=(s,e)=>Aller(0);
            // Une page sans icône à elle partage celle de sa page mère ; celles du rond n’en ont pas.
            foreach(var kv in Parents)onglets[kv.Key]=onglets[kv.Value];
            Cocher(Page);
            var tout=new Viewbox{StretchDirection=StretchDirection.DownOnly,Stretch=Stretch.Uniform,VerticalAlignment=VerticalAlignment.Center,HorizontalAlignment=HorizontalAlignment.Left,
                Margin=new Thickness(24,20,0,14),Child=Ui.Pile(capsule,rond,solo)};
            var b=new Border{Child=tout,HorizontalAlignment=HorizontalAlignment.Left};
            Grid.SetRow(b,1);Grid.SetRowSpan(b,2);
            return b;
        }
        RadioButton Entree(int page){
            var o=new RadioButton{Content=Icones.Voir(IconeDe(page),page==0?29:27,Ui.B("Texte"),1.75),Style=Ui.S("Capsule"),GroupName="pages",IsChecked=EntreeDe(Page)==page};
            // Au clavier, la case cochée change sans clic ; un clic sur « Paramètres » depuis une de ses pages ne la change pas.
            o.Checked+=(s,e)=>{if(!navMuette&&Page!=page)Aller(page);};
            o.Click+=(s,e)=>{if(Page!=page)Aller(page);};
            int n=Array.IndexOf(Haut,page)+1;
            o.Nomme("page-"+page,NomPage(page),NomPage(page)+(n>0?"   ·   Alt + "+n:""));
            ToolTipService.SetPlacement(o,System.Windows.Controls.Primitives.PlacementMode.Right);
            if(n>0)AutomationProperties.SetAcceleratorKey(o,"Alt+"+n);
            onglets[page]=o;
            return o;
        }
        // Le menu du rond « … ».
        static readonly int[] DansLeRond={PageCommandesNo,8,PageAideNo};
        void MenuPlus(){
            if(question!=null||demandeMaj)return;
            bool ferme=E.Assistant>0||unClic!=null;
            Func<int,string,FrameworkElement> ligne=(page,id)=>LigneMenu(id,IconeDe(page),NomPage(page),null,()=>Aller(page),!ferme||page==PageAideNo,Page==page||EntreeDe(Page)==page);
            var langue=Briques.PositionsDe("langue",L("Langue du launcher","Launcher language"),true,42,14.5,true,
                new Position("langue-fr","Français",!Langue.Anglais,()=>{FermerMenu();ChangerLangue(false);}),new Position("langue-en","English",Langue.Anglais,()=>{FermerMenu();ChangerLangue(true);}));
            var pile=Ui.Pile(ligne(PageCommandesNo,"menu-commandes"),ligne(8,"menu-sauvegardes"),ligne(PageAideNo,"menu-aide"),
                Briques.Trait(9,13),langue,Briques.Trait(13,9),
                LigneMenu("menu-version",IconeDe(4),E.InstallationPresente?L("Version du jeu","Game version"):L("Le jeu n’est pas installé","The game is not installed"),E.InstallationPresente?NomVersion:null,()=>Aller(4),!ferme,Page==4));
            var carte=new Border{Width=292,Background=Ui.B("CarteDense"),BorderBrush=Ui.B("BordCarte"),BorderThickness=new Thickness(1),CornerRadius=new CornerRadius(28),Padding=new Thickness(16,14,16,14),
                HorizontalAlignment=HorizontalAlignment.Left,VerticalAlignment=VerticalAlignment.Top,Child=pile};
            // À droite du rond, le bas des deux à la même hauteur.
            Point p=rond.TranslatePoint(new Point(rond.ActualWidth,rond.ActualHeight),socle);
            carte.Measure(new Size(292,Double.PositiveInfinity));
            carte.Margin=new Thickness(p.X+14,Math.Max(HautBarre,Math.Min(p.Y,socle.ActualHeight-14)-carte.DesiredSize.Height),0,0);
            OuvrirMenu(carte,rond);
        }
        Button LigneMenu(string id,Geometry dessin,string nom,string valeur,Action clic,bool libre,bool ici=false){
            var b=Briques.Ligne(id,dessin,nom,valeur,()=>{FermerMenu();clic();},libre,15);
            b.Margin=new Thickness(10,0,6,0);b.MinHeight=44;
            if(ici)b.FontWeight=FontWeights.Bold;
            return b;
        }
        void Cocher(int page){
            navMuette=true;
            try{
                var o=onglets[EntreeDe(page)];
                foreach(int i in Capsule)onglets[i].IsChecked=onglets[i]==o;
                // Une page du rond : c’est lui qui s’éclaire.
                rond.Background=Ui.B(Array.IndexOf(DansLeRond,EntreeDe(page))>=0?"OngletChoisi":"CapsuleFond");
            }finally{navMuette=false;}
            solo.Visibility=EnLigne(page)?Visibility.Visible:Visibility.Collapsed;
        }
        void ActiverNavigation(){
            bool ferme=E.Assistant>0||unClic!=null;
            foreach(int i in Capsule)onglets[i].IsEnabled=!demandeMaj&&!ferme;
            rond.IsEnabled=!demandeMaj;solo.IsEnabled=!demandeMaj&&!ferme;
        }
        // Au-dessus du titre d’une page de « Paramètres », d’« Aide » ou de l’accueil.
        FrameworkElement Retour(int page){
            int mere=Parents[page];
            var d=new StackPanel{Orientation=Orientation.Horizontal};
            var f=Icones.Voir(Icones.Gauche,15,Ui.B("Texte"),2.4);f.Margin=new Thickness(0,1,8,0);
            d.Children.Add(f);d.Children.Add(Ui.Txt(NomPage(mere),14));
            var b=new Button{Content=d,MinHeight=34,Padding=new Thickness(12,3,17,5),Margin=new Thickness(0,6,0,4)};
            b.Click+=(s,e)=>Aller(mere);
            AutomationProperties.SetAutomationId(b,"retour");AutomationProperties.SetName(b,L("Retour : ","Back: ")+NomPage(mere));
            return b;
        }
        // La fenêtre revient devant. En jeu, F10 ou F4 ont pu changer ce que ces pages montrent : elles se refont, mais seulement si un
        // de leurs fichiers a bougé. (Sinon, le premier clic fait en revenant tomberait sur un bouton tout juste remplacé.)
        // (Et quand une partie commence ou finit : leurs boutons en dépendent.)
        static readonly int[] PagesRelues={0,2,3,4,5,8,9,11,PageCommandesNo,PagePlusieursNo,PageAvisNo};
        string marque="";
        string Marque(bool tourne){
            if(!EnEssai)return (versionAttendue?"attend|"+(essaisVersion>AssezEssaye)+"|":"")+tourne;
            var p=PaquetImage;
            var s=new System.Text.StringBuilder(DateTime.Today.Ticks+"|"+tourne+"|"+selection.Key+"|"+selection.Available);
            foreach(string f in new[]{p.Reglages,p.Reglages+".style",p.Reglages+".mes-reglages",p.Touches,Path.Combine(selection.Logs,"session.ini"),Path.Combine(selection.Logs,"bilan.ini"),
                Path.Combine(ModsGpt.Dossier,"choix.txt"),Path.Combine(ModsGpt.Dossier,"mode.txt"),Path.Combine(ModsGpt.Dossier,"apparence.txt"),Path.Combine(ModsGpt.Dossier,"vu.txt"),
                Path.Combine(ModsGpt.Derniere??ModsGpt.Dossier,"session.ini"),ModsGpt.Moteur,ModsGpt.Menu}){
                var i=new FileInfo(f);
                s.Append('|').Append(i.Exists?i.LastWriteTimeUtc.Ticks+":"+i.Length:"");
            }
            return s.ToString();
        }
        internal void AuRetour(){
            if(!E.Charge||E.Occupe||question!=null||captureCommande!=null)return;
            if(versionAttendue){
                RestoreHome24();
                if(!versionAttendue){Rafraichir();return;}
            }
            if(EnEssai||versionAttendue?PagesRelues.Contains(Page)&&ABouge:Page==0)Rafraichir();
            else Reverifier();
        }
        // Un fichier que la page montre a bougé, ou une partie a commencé ou fini, depuis qu’elle s’est dessinée.
        bool ABouge {get{return Marque(LancementVodka.VodkaTourne())!=marque;}}
        // Le grand bouton de l’accueil est éteint, et ce n’est ni une partie, ni une version qu’on attend : il manque quelque chose, ou la lecture n’est pas finie.
        bool eteint;
        bool Eteint {get{return eteint&&pageAccueil!=null;}}
        // Ce qui manquait est peut-être revenu : disque rebranché, place faite, composant installé. L’accueil ne se refait que si oui ; le joueur n’a
        // jamais à changer de page pour retrouver « Jouer ».
        void Reverifier(){
            if(!Eteint||!E.Charge||E.Occupe||question!=null||menu.Visibility==Visibility.Visible)return;
            if(!PaquetActif.Pret){
                Horizon.LireVodka(E);
                if(PaquetActif.Pret){Rafraichir();return;}
            }
            Accueil.Revoir(DemandeAccueil());
        }
        // PC43 R4 est sur ce PC, mais un de ses fichiers ne se laisse pas lire : le jeu finit de se fermer, ou une copie est en cours. Prendre
        // une autre version à sa place lancerait une vieille partie sans le dire : le launcher attend, et réessaie.
        static bool IllisibleR4 {get{
            if(C1927.Small||CommunR4.Retired||!Directory.Exists(CommunR4.Workspace))return false;
            if(!MoteurTest.V1943R4.Available)return true;
            // Son choix d’envoi, dans un petit fichier : illisible, il ferait passer la main à une autre version épinglée.
            string choix=Controls24.PathFor(CommunR4.Workspace);
            if(!File.Exists(choix))return false;
            try{using(File.OpenRead(choix))return false;}
            catch(IOException){return true;}catch(UnauthorizedAccessException){return true;}
        }}
        const int AssezEssaye=8;
        bool versionAttendue;
        int essaisVersion;
        // Pas encore retrouvée, ou déjà choisie mais un de ses fichiers est tenu en ce moment.
        bool VersionOccupee {get{return versionAttendue||EnEssai&&!selection.Available;}}
        // Une version à retrouver, une partie que ce launcher n’a pas lancée, ou un grand bouton éteint : la page se relit toute seule, seulement si la
        // fenêtre est devant. (« jeuVu » : la page dit qu’une partie tourne. Finie pendant que la page se dessinait, elle doit quand même se relire.)
        DispatcherTimer guet;
        void Guetter(){
            bool utile=VersionOccupee||Eteint||!E.JeuLance&&(jeuVu||LancementVodka.VodkaTourne());
            if(guet==null){
                if(!utile)return;
                guet=new DispatcherTimer(DispatcherPriority.Background){Interval=TimeSpan.FromSeconds(4)};
                guet.Tick+=(s,e)=>{
                    if(Fenetre!=null&&!Fenetre.IsActive)return;
                    if(versionAttendue||ABouge)AuRetour();else Reverifier();
                };
            }
            guet.IsEnabled=utile;
        }
        // Ces pages montrent la version choisie : tant qu’elle n’est pas retrouvée, elles le disent.
        static readonly int[] PagesVersion={2,3,5,8,9,10,11,PageCommandesNo};
        FrameworkElement PageVersionAttendue(){return Ui.Pile(Ui.Titre(NomPage(Page)),CarteVersionAttendue());}
        FrameworkElement SuiteVersionAttendue(){
            var encore=Ui.Bouton(L("Réessayer","Try again"),AuRetour);
            AutomationProperties.SetAutomationId(encore,"version-encore");
            return Ui.Pile(Ui.Txt(L("Un fichier de ta version du jeu est occupé : le jeu finit de se fermer, ou une copie est en cours. Le launcher réessaie tout seul. Ta partie n’a rien.",
                    "A file of your game version is busy: the game is still closing, or a copy is running. The launcher tries again by itself. Your save is fine."),15.5,"Doux"),
                essaisVersion>AssezEssaye?Ui.Txt(L("Ça dure ? Ferme le jeu s’il est encore ouvert, ou redémarre le PC.","Still waiting? Close the game if it is still open, or restart the PC."),15.5,"Doux").Marge(0,8,0,0):null,
                Ui.Rangee(encore,Ui.Bouton(L("Choisir une autre version","Pick another version"),()=>Aller(4))).Marge(0,16,0,0));
        }
        FrameworkElement CarteVersionAttendue(){
            var encore=Ui.Bouton(L("Réessayer","Try again"),AuRetour);
            AutomationProperties.SetAutomationId(encore,"version-encore");
            return Ui.Carte(Ui.Section(L("Ta version du jeu n’est pas encore prête","Your game version is not ready yet")),
                Ui.Puce("Alerte",L("Un de ses fichiers est occupé : le jeu finit de se fermer, ou une copie est en cours. Le launcher réessaie tout seul dans quelques secondes. Ta partie n’a rien.",
                    "One of its files is busy: the game is still closing, or a copy is running. The launcher tries again by itself in a few seconds. Your save is fine.")),
                essaisVersion>AssezEssaye?Ui.Note(L("Ça dure ? Ferme le jeu s’il est encore ouvert, ou redémarre le PC.","Still waiting? Close the game if it is still open, or restart the PC.")):null,
                Ui.Rangee(encore,Ui.Bouton(L("Choisir une autre version   ›","Pick another version   ›"),()=>Aller(4))));
        }
        // Au clavier, la page refaite garde la sélection sur le même bouton.
        string AuClavier(){
            var e=Keyboard.FocusedElement as FrameworkElement;
            return e!=null&&InputManager.Current.MostRecentInputDevice is KeyboardDevice&&Zone.IsAncestorOf(e)?AutomationProperties.GetAutomationId(e):"";
        }
        void Reprendre(string id){
            if(id.Length==0)return;
            Dispatcher.BeginInvoke(DispatcherPriority.Input,new Action(()=>{
                var e=Retrouver(Zone,id);
                if(e!=null&&question==null)e.Focus();
            }));
        }
        static FrameworkElement Retrouver(DependencyObject o,string id){
            var e=o as FrameworkElement;
            if(e!=null&&e.IsEnabled&&e.Focusable&&AutomationProperties.GetAutomationId(e)==id)return e;
            foreach(var x in LogicalTreeHelper.GetChildren(o).OfType<DependencyObject>()){
                var t=Retrouver(x,id);
                if(t!=null)return t;
            }
            return null;
        }
        FrameworkElement ChoixLangue(bool grand){
            Func<string,bool,Button> un=(nom,en)=>{
                var b=ChoixVersion(nom,Langue.Anglais==en,true,()=>ChangerLangue(en));
                if(!grand){b.MinHeight=28;b.FontSize=13;b.Padding=new Thickness(11,3,11,4);}
                AutomationProperties.SetAutomationId(b,(grand?"langue-page-":"langue-")+(en?"en":"fr"));
                return b;
            };
            return Ui.Rangee(un("Français",false),un("English",true));
        }
        void ChangerLangue(bool en){
            if(Langue.Anglais==en||question!=null)return;
            try{Langue.Choisir(en);}
            catch(Exception ex){Dire(ex.Message,"Alerte");return;}
            Relire();
        }
        // La colonne et la page, refaites dans la langue choisie.
        internal void Relire(){
            FermerMenu();
            int i=socle.Children.IndexOf(barre);
            socle.Children.RemoveAt(i);socle.Children.Insert(i,barre=BarreHaut());
            i=socle.Children.IndexOf(volet);
            socle.Children.RemoveAt(i);socle.Children.Insert(i,volet=Colonne());
            bandeau.Visibility=Visibility.Collapsed;
            fermerBandeau.Nomme("bandeau-fermer",L("Fermer","Close"));
            activiteArret.Content=L("Arrêter","Stop");
            // La page de Performance Hunter se garde d’une visite à l’autre : elle se refait, sauf pendant un relevé.
            if(!hunterBusy)hunterView=null;
            RedireDiagnostic();
            Rafraichir();
        }
        // Le diagnostic et ses conseils sont des phrases toutes faites : elles se refont dans la langue choisie, sans relire le PC.
        void RedireDiagnostic(){
            if(E.Diag==null||E.Occupe)return;
            try{
                Diagnostiquer.Redire(E.Diag);
                if(E.Plantage!=null&&E.Plantage.Explications.Count>0)Horizon.LirePlantage(E,false,System.Threading.CancellationToken.None);
                Horizon.ChercherProblemes(E);
            }catch(Exception ex){Journal.Erreur("Le diagnostic n’a pas pu être refait dans l’autre langue",ex);}
        }
    }
}
