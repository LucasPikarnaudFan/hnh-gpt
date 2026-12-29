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
    // Les six pages de jeu défilent. Les mises à jour, les paramètres, l’aide et la langue restent accessibles en bas.
    sealed partial class VuePrincipale {
        static string L(string fr,string en){return Langue.L(fr,en);}
        internal const int PageCommandesNo=12, PageParametresNo=13, PageAideNo=14;
        // Haut fixe aussi les raccourcis Alt+1 à Alt+7 dans Keys43.
        const int PageMisesAJourNo=1;
        static readonly int[] Haut={0,5,PageCommandesNo,11,2,8,PageMisesAJourNo}, Bas={PageParametresNo,PageAideNo};
        static readonly Dictionary<int,int> Parents=new Dictionary<int,int>{
            {4,PageParametresNo},{9,PageParametresNo},{10,PageParametresNo},
            {3,PageAideNo},{6,PageAideNo},{7,PageAideNo}};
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
                case 0:return L("Jouer","Play");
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
                default:return L("Aide","Help");
            }
        }
        static readonly Geometry[] Dessins=new[]{
            "M2.8,3.6 L15.2,3.6 L15.2,14.4 L2.8,14.4 Z M2.8,12 L6.6,8 L9.4,10.8 L11.4,9 L15.2,12.4 M11.6,6.6 L11.7,6.6",
            "M2.8,5.6 H6.6 C5.4,1.8 11.2,1.8 10,5.6 H13.2 V8.6 C17,7.4 17,13.2 13.2,12 V15.4 H2.8 Z",
            "M2.4,9 A6.6,6.6 0 1 0 15.6,9 A6.6,6.6 0 1 0 2.4,9 M7,7.2 C7,4.6 11,4.6 11,7 C11,8.6 9,8.6 9,10.2 M9,12.4 L9,12.5",
            "M3,3H7V7H3Z M11,3H15V7H11Z M3,11H7V15H3Z M11,11H15V15H11Z",
            "M6,5.6 A2.4,2.4 0 1 0 10.8,5.6 A2.4,2.4 0 1 0 6,5.6 M3,14.8 C3,10.4 13.8,10.4 13.8,14.8",
            "M4.4,5.8 A2.1,2.1 0 1 0 8.6,5.8 A2.1,2.1 0 1 0 4.4,5.8 M10.4,6.6 A1.8,1.8 0 1 0 14,6.6 A1.8,1.8 0 1 0 10.4,6.6 M2.4,14.4 C2.4,10.4 10.4,10.4 10.4,14.4 M11.4,10.9 C13.6,10.5 15.8,11.6 15.8,14.2",
            "M2.4,9 A6.6,6.6 0 1 0 15.6,9 A6.6,6.6 0 1 0 2.4,9 M2.4,9 L15.6,9 M9,2.4 C5.4,6 5.4,12 9,15.6 C12.6,12 12.6,6 9,2.4",
            "M9,2.4 L15.6,5.8 L9,9.2 L2.4,5.8 Z M2.4,9.2 L9,12.6 L15.6,9.2 M2.4,12.4 L9,15.8 L15.6,12.4",
            "M3,3 H12.4 L15,5.6 V15 H3 Z M6,3 V6.8 H11.4 V3 M5.6,15 V10.2 H12.4 V15",
            "M3,7.8 A4.8,4.8 0 1 0 12.6,7.8 A4.8,4.8 0 1 0 3,7.8 M11.4,11.4 L15.4,15.4",
            "M6,3.6 L14,9 L6,14.4 Z",
        }.Select(t=>{var g=Geometry.Parse(t);g.Freeze();return g;}).ToArray();
        internal const int DessinImage=0, DessinMods=1, DessinAide=2, DessinTuiles=3, DessinSeul=4, DessinGroupe=5, DessinMonde=6, DessinVersions=7, DessinSauvegarde=8, DessinLoupe=9, DessinJouer=10;
        static Geometry IconeDe(int page){
            switch(page){
                case 5:return Dessins[DessinImage];
                case 11:return Dessins[DessinMods];
                case 9:return Dessins[DessinTuiles];
                case 1:return Ui.IconesPages[1];
                case 2:return Ui.IconesPages[3];
                case 10:return Dessins[DessinLoupe];
                case 3:return Ui.IconesPages[2];
                case 4:return Dessins[DessinVersions];
                case 6:return Ui.IconesPages[6];
                case 7:return Ui.IconesPages[7];
                case 8:return Dessins[DessinSauvegarde];
                case PageCommandesNo:return Ui.IconesPages[5];
                case PageParametresNo:return Ui.IconesPages[4];
                case PageAideNo:return Dessins[DessinAide];
                default:return Ui.IconesPages[0];
            }
        }
        Border Colonne(){
            var nav=new DockPanel{LastChildFill=true};
            var tete=GptLogo().Marge(22,24,16,20);
            DockPanel.SetDock(tete,Dock.Top);nav.Children.Add(tete);
            var bas=new StackPanel{Margin=new Thickness(0,4,0,12)};
            DockPanel.SetDock(bas,Dock.Bottom);nav.Children.Add(bas);
            bas.Children.Add(LineGpt(.12).Marge(22,0,22,6));
            bas.Children.Add(Entree(PageMisesAJourNo));
            foreach(int i in Bas)bas.Children.Add(Entree(i));
            bas.Children.Add(ChoixLangue(false).Marge(22,12,12,2));
            var ancien=piedNav.Parent as Panel;
            if(ancien!=null)ancien.Children.Remove(piedNav);
            piedNav.FontSize=12.5;
            piedNav.Margin=new Thickness(24,6,12,0);bas.Children.Add(piedNav);
            var liste=new StackPanel();
            foreach(int i in Haut)if(i!=PageMisesAJourNo)liste.Children.Add(Entree(i));
            nav.Children.Add(new ScrollViewer{Content=liste,VerticalScrollBarVisibility=ScrollBarVisibility.Auto,HorizontalScrollBarVisibility=ScrollBarVisibility.Disabled,Focusable=false});
            // Une page sans entrée à elle partage celle de sa page mère.
            foreach(var kv in Parents)onglets[kv.Key]=onglets[kv.Value];
            return new Border{Background=Ui.B("Volet"),BorderBrush=Ui.B("FiletDebout"),BorderThickness=new Thickness(0,0,1,0),Child=nav};
        }
        RadioButton Entree(int page){
            var o=new RadioButton{Content=NomPage(page),Tag=IconeDe(page),Style=Ui.S("Onglet"),GroupName="pages",IsChecked=EntreeDe(Page)==page};
            // Au clavier, la case cochée change sans clic ; un clic sur « Paramètres » depuis une de ses pages ne la change pas.
            o.Checked+=(s,e)=>{if(!navMuette&&Page!=page)Aller(page);};
            o.Click+=(s,e)=>{if(Page!=page)Aller(page);};
            int n=Array.IndexOf(Haut,page)+1;
            if(n>0){
                o.ToolTip="Alt + "+n;
                AutomationProperties.SetAcceleratorKey(o,"Alt+"+n);
            }
            AutomationProperties.SetAutomationId(o,"page-"+page);
            onglets[page]=o;SurvolGpt(o,4);
            return o;
        }
        void Cocher(int page){
            navMuette=true;
            try{onglets[EntreeDe(page)].IsChecked=true;}finally{navMuette=false;}
        }
        // Au-dessus du titre d’une page de « Paramètres » ou d’« Aide ».
        FrameworkElement Retour(int page){
            int mere=Parents[page];
            var b=Ui.Bouton("‹   "+NomPage(mere),()=>Aller(mere));
            b.MinHeight=28;b.FontSize=13.5;b.Padding=new Thickness(12,3,14,4);b.Margin=new Thickness(0,8,0,-36);
            AutomationProperties.SetAutomationId(b,"retour");
            return b;
        }
        // « Retour » prend la place du petit trait qui est au-dessus des titres.
        static void SansTrait(UIElement page){
            var pile=page as Panel;
            var titre=pile==null||pile.Children.Count==0?null:pile.Children[0] as Grid;
            var bloc=titre==null||titre.Children.Count==0?null:titre.Children[0] as StackPanel;
            var trait=bloc==null||bloc.Children.Count==0?null:bloc.Children[0] as Border;
            if(trait!=null&&trait.Height==3)trait.Visibility=Visibility.Hidden;
        }
        // La fenêtre revient devant. En jeu, F10 ou F4 ont pu changer ce que ces pages montrent : elles se refont, mais seulement si un
        // de leurs fichiers a bougé. (Sinon, le premier clic fait en revenant tomberait sur un bouton tout juste remplacé.)
        static readonly int[] PagesRelues={0,2,3,5,8,11,PageCommandesNo};
        string marque="";
        string Marque(){
            if(!EnEssai)return (versionAttendue?"attend|"+(essaisVersion>AssezEssaye)+"|":"")+LancementVodka.VodkaTourne();
            var p=PaquetChoisi;
            var s=new System.Text.StringBuilder(DateTime.Today.Ticks+"|"+LancementVodka.VodkaTourne()+"|"+selection.Key+"|"+selection.Available);
            foreach(string f in new[]{p.Reglages,p.Reglages+".style",p.Reglages+".mes-reglages",p.Touches,Path.Combine(selection.Logs,"session.ini"),Path.Combine(selection.Logs,"bilan.ini"),
                Path.Combine(ModsGpt.Dossier,"choix.txt"),Path.Combine(ModsGpt.Dossier,"mode.txt"),Path.Combine(ModsGpt.Dossier,"apparence.txt"),ModsGpt.Moteur,ModsGpt.Menu}){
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
            if(EnEssai||versionAttendue?PagesRelues.Contains(Page)&&Marque()!=marque:Page==0)Rafraichir();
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
        // Une version à retrouver, ou une partie que ce launcher n’a pas lancée : la page se relit toute seule, seulement si la fenêtre est devant.
        DispatcherTimer guet;
        void Guetter(){
            bool utile=VersionOccupee||!E.JeuLance&&LancementVodka.VodkaTourne();
            if(guet==null){
                if(!utile)return;
                guet=new DispatcherTimer(DispatcherPriority.Background){Interval=TimeSpan.FromSeconds(4)};
                guet.Tick+=(s,e)=>{if((Fenetre==null||Fenetre.IsActive)&&(versionAttendue||Marque()!=marque))AuRetour();};
            }
            guet.IsEnabled=utile;
        }
        // Ces pages montrent la version choisie : tant qu’elle n’est pas retrouvée, elles le disent.
        static readonly int[] PagesVersion={2,3,5,8,9,10,11,PageCommandesNo};
        FrameworkElement PageVersionAttendue(){return Ui.Pile(Ui.Titre(NomPage(Page)),CarteVersionAttendue());}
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
            return e!=null&&InputManager.Current.MostRecentInputDevice is KeyboardDevice&&contenu.IsAncestorOf(e)?AutomationProperties.GetAutomationId(e):"";
        }
        void Reprendre(string id){
            if(id.Length==0)return;
            Dispatcher.BeginInvoke(DispatcherPriority.Input,new Action(()=>{
                var e=Retrouver(contenu,id);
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
            int i=Children.IndexOf(volet);
            Children.RemoveAt(i);Children.Insert(i,volet=Colonne());
            bandeau.Visibility=Visibility.Collapsed;
            fermerBandeau.Content=L("Fermer","Close");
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
