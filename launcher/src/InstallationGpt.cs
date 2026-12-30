using System;
using System.IO;
using System.Reflection;
using System.Diagnostics;
using System.Threading;
using System.Windows;

namespace Hnh {
    static partial class GptUpdate {
        internal static bool IsInstalled {get{return Same(Self.Location,Installed);}}
        internal static void InstallBundle() {
            if(IsInstalled)throw new IOException("Le launcher est déjà installé.");
            if(Playing())throw new IOException("Ferme la partie avant l’installation.");
            Gpt.MakeFolder(Area);
            string id=NewJob(), dir=Job(id);
            string copy=Path.Combine(dir,Asset);
            Regular(Self.Location);
            File.Copy(Self.Location,copy);
            if(File.Exists(Self.Location+".sig")) {
                Regular(Self.Location+".sig");
                File.Copy(Self.Location+".sig",copy+".sig");
            } else {
                for(int tentative=0;;tentative++){
                    try { Download(dir,Tag(Current),true); break; }
                    catch(Exception ex) when(tentative<2 && !File.Exists(copy+".sig") &&
                        (ex is IOException || ex is System.Net.WebException || ex is OperationCanceledException)){
                        Thread.Sleep(tentative==0?1500:4500);
                    }
                }
            }
            if(Verified(copy,copy+".sig")!=Current || !SameBytes(copy,Self.Location))throw new InvalidDataException("Signature invalide.");
            Gpt.CheckEmbedded();
            using(Gate()) {
                if(Playing() || Read(Marker)!="") throw new IOException("Une partie ou une mise à jour est en cours.");
                bool old=File.Exists(Installed);
                string before=Path.Combine(dir,Before);
                if(old) {
                    var v=Verified(Installed,Installed+".sig");
                    if(v>=Current)return;
                    File.Copy(Installed,before);
                    File.Copy(Installed+".sig",before+".sig");
                    if(Verified(before,before+".sig")!=v)throw new InvalidDataException();
                } else if(File.Exists(Installed+".sig"))throw new IOException("Signature isolée dans le dossier d’installation.");
                string last=Read(Last);
                if(old)Write(Last,id);
                bool sig=false;
                try {
                    Swap(copy+".sig",Installed+".sig");sig=true;
                    if(Playing())throw new IOException("Partie en cours.");
                    Swap(copy,Installed);
                } catch {
                    if(sig){
                        if(old)File.Copy(before+".sig",Installed+".sig",true);
                        else File.Delete(Installed+".sig");
                    }
                    if(old)Write(Last,last);
                    throw;
                }
            }
        }
        static void Raccourci(string nom,string arguments) {
            try {
                string bureau=Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory);
                if(String.IsNullOrEmpty(bureau)||!Directory.Exists(bureau))return;
                string lien=Path.Combine(bureau,nom+".lnk");
                if(File.Exists(lien))return;
                object shell=Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell"));
                object shortcut=shell.GetType().InvokeMember("CreateShortcut",BindingFlags.InvokeMethod,null,shell,new object[]{lien});
                var type=shortcut.GetType();
                type.InvokeMember("TargetPath",BindingFlags.SetProperty,null,shortcut,new object[]{Installed});
                type.InvokeMember("Arguments",BindingFlags.SetProperty,null,shortcut,new object[]{arguments});
                type.InvokeMember("WorkingDirectory",BindingFlags.SetProperty,null,shortcut,new object[]{Root});
                type.InvokeMember("Save",BindingFlags.InvokeMethod,null,shortcut,null);
            } catch(Exception e) {Journal.Erreur("Raccourci du launcher",e);}
        }
        internal static void Raccourcis(){
            if(Chemins.DonneesDetournees||!IsInstalled)return;
            Raccourci(Same(Root,Gpt.Root)?"HNH GPT Launcher":"HNH GPT Launcher (GitHub)","");
            // Le seul raccourci du bureau ouvre les choix de partie.
        }
        internal static int Setup(bool jouer) {
            // Le double-clic installe la version signée dans le profil Windows, sans élévation.
            // Les anciens raccourcis explicites --jouer restent compatibles.
            if(File.Exists(Installed) && File.Exists(Installed+".sig") && Verified(Installed,Installed+".sig")>=Current) {
                if(Gpt.RedirectInstalled(jouer))return 0;
            }
            Langue.Lire();
            var pile=new System.Windows.Controls.StackPanel {Margin=new Thickness(25)};
            var violet=System.Windows.Media.Color.FromRgb(32,26,54);
            var barre=new System.Windows.Controls.ProgressBar {IsIndeterminate=true,Height=6,Margin=new Thickness(0,18,0,12),
                Foreground=new System.Windows.Media.SolidColorBrush(System.Windows.Media.Color.FromRgb(75,231,218))};
            var texte=new System.Windows.Controls.TextBlock {FontSize=14,Foreground=System.Windows.Media.Brushes.White,
                Text=Langue.L("Vérification et installation du launcher…","Verifying and installing the launcher…")};
            pile.Children.Add(new System.Windows.Controls.TextBlock{FontSize=22,FontWeight=FontWeights.Bold,
                Foreground=System.Windows.Media.Brushes.White,Text="HNH GPT    "+Current.ToString(3)});
            pile.Children.Add(barre);
            pile.Children.Add(texte);
            var fenetre=new Window{Title="HNH GPT",Width=480,SizeToContent=SizeToContent.Height,Content=pile,
                Background=new System.Windows.Media.SolidColorBrush(violet),ResizeMode=ResizeMode.NoResize,WindowStartupLocation=WindowStartupLocation.CenterScreen};
            Exception erreur=null;
            bool fini=false,commence=false;
            fenetre.ContentRendered+=async (s,e)=>{
                if(commence)return;
                commence=true;
                try{
                    await System.Threading.Tasks.Task.Run((Action)InstallBundle);
                    fini=true;
                }catch(Exception ex){erreur=ex;}
                if(fenetre.IsVisible)fenetre.Close();
            };
            fenetre.ShowDialog();
            if(erreur!=null)throw erreur;
            if(fini&&!Gpt.RedirectInstalled(jouer))throw new IOException("Installation terminée. Ouvre "+Installed+".");
            return 0;
        }
    }
}
