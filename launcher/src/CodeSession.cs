// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Text;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Threading;
using System.Windows.Automation;
using System.Windows.Media;
using System.Text.RegularExpressions;

namespace Hnh {
    internal static class CodeSession {
        internal static string Fichier { get; private set; } = "";
        static bool ouvertIci;
        internal static bool Hote { get { return Fichier.Length!=0 && ouvertIci; } }
        internal static bool PrendreSuite(){
            if(Hote||Fichier.Length==0||Lire().Length==0)return false;
            ouvertIci=true;
            return true;
        }
        internal static void Debut(bool hote){
            Fin();
            ouvertIci=hote; // Un invité peut devenir hôte sans redémarrage.
            try{
                var racine=Chemins.DonneesDetournees?Gpt.Root:Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
                string dossier=Path.Combine(racine,"HNH Online codes");
                Directory.CreateDirectory(dossier);
                if((File.GetAttributes(dossier)&FileAttributes.ReparsePoint)!=0)return;
                Fichier=Path.Combine(dossier,Guid.NewGuid().ToString("N")+".txt");
            }catch(IOException){}catch(UnauthorizedAccessException){}
        }
        internal static string Lire(){
            string p=Fichier;
            if(p.Length==0)return "";
            try{
                var f=new FileInfo(p);
                if(!f.Exists||f.Length<64||f.Length>2048||(f.Attributes&FileAttributes.ReparsePoint)!=0||
                   (f.Directory.Attributes&FileAttributes.ReparsePoint)!=0)return "";
                using(var fs=new FileStream(p,FileMode.Open,FileAccess.Read,FileShare.Read|FileShare.Delete)){
                    var b=new byte[2049];int n=fs.Read(b,0,b.Length);
                    if(n!=f.Length||n>2048)return "";
                    var code=Encoding.ASCII.GetString(b,0,n);
                    return Regex.IsMatch(code,@"\AHNH1[0-9A-HJKMNP-TV-Z]+\z")?code:"";
                }
            }catch(IOException){return "";}catch(UnauthorizedAccessException){return "";}
        }
        internal static void Fin(){
            string p=Fichier;Fichier="";ouvertIci=false;
            if(p.Length==0)return;
            try{
                if((File.GetAttributes(Path.GetDirectoryName(p))&FileAttributes.ReparsePoint)==0)
                    foreach(var fichier in new[]{p,p+".inviter",p+".amis"})
                        try{File.Delete(fichier);}catch(IOException){}catch(UnauthorizedAccessException){}
            }catch(IOException){}catch(UnauthorizedAccessException){}
        }
    }

    sealed partial class VuePrincipale {
        FrameworkElement CarteCodeSession(){
            var label=Ui.Txt("",14,"Doux");
            var champ=new TextBox{IsReadOnly=true,MinWidth=130,MinHeight=36,VerticalContentAlignment=VerticalAlignment.Center,
                TextWrapping=TextWrapping.NoWrap,HorizontalScrollBarVisibility=ScrollBarVisibility.Hidden};
            AutomationProperties.SetAutomationId(champ,"invitation-active");
            AutomationProperties.SetName(champ,L("Code privé de la partie","Private session code"));
            var copier=B("copier-invitation",L("Copier","Copy"),()=>{
                string actuel=CodeSession.Lire();
                if(actuel==""||actuel!=champ.Text){champ.Text="";return;}
                try{Clipboard.SetText(actuel);Dire(L("Code copié. Envoie-le en privé.","Code copied. Send it privately."),"Bon");}
                catch(System.Runtime.InteropServices.ExternalException){champ.SelectAll();champ.Focus();}
            },"Principal",false);
            var carte=Ui.Carte(Ui.Section(L("Code de la partie","Session code")),label.Marge(0,0,0,6),Ui.Saisie(champ,copier));
            var timer=new DispatcherTimer(DispatcherPriority.Background){Interval=TimeSpan.FromMilliseconds(850)};
            Action maj=()=>{
                string code=CodeSession.Lire();
                if(champ.Text!=code)champ.Text=code;
                copier.IsEnabled=code!="";
                label.Text=code!=""?L("Code privé réutilisable tant que tu héberges. Une exclusion le renouvelle.","Private code reusable while you host. Removing a player renews it."):
                    L("En attente de l’ouverture du salon dans le jeu…","Waiting for the in-game session…");
                if(!CodeSession.Hote)timer.Stop();
            };
            timer.Tick+=(o,e)=>maj();
            carte.IsVisibleChanged+=(o,e)=>{if(carte.IsVisible&&CodeSession.Hote){timer.Start();maj();}else timer.Stop();};
            carte.Unloaded+=(o,e)=>{timer.Stop();champ.Clear();};
            return carte;
        }

        static FrameworkElement MenusEnJeu(bool compact){
            var titre=Ui.Txt(L("MENUS EN JEU","IN-GAME MENUS"),11.5,"Doux",true);
            Func<string,string,FrameworkElement> ligne=(touche,texte)=>{
                var t=Ui.Txt(touche,13.5,"Bon",true);t.Width=44;
                var texteMenu=Ui.Txt(texte,compact?12:13,"Texte");
                var bande=new DockPanel();bande.Children.Add(t);bande.Children.Add(texteMenu);
                return bande;
            };
            var f4=ligne("F4",L("Ouvre le menu Online ou celui du solo avec mods.","Open Online or the modded solo menu."));
            var f10=ligne("F10",L("Règle l’image et le compteur de FPS.","Adjust the picture and FPS counter."));
            var contenu=Ui.Pile(titre.Marge(0,0,0,compact?0:3),f4,f10);
            var carte=new Border{Child=contenu,Background=new SolidColorBrush(Color.FromArgb(78,2,15,45)),
                CornerRadius=new CornerRadius(12),Padding=new Thickness(12,compact?4:8,10,compact?5:9),Margin=new Thickness(0,6,0,0)};
            AutomationProperties.SetAutomationId(carte,"menus-jeu");
            return carte;
        }
    }
}
