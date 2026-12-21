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
            } else throw new IOException("Extrais le ZIP HNH FG en entier pour conserver le fichier .sig à côté du launcher.");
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
        static void Shortcut() {
            try {
                string link=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory),"HNH FG RTX 40 - Essai 1.11.5.lnk");
                if(File.Exists(link))return;
                object shell=Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell"));
                object shortcut=shell.GetType().InvokeMember("CreateShortcut",BindingFlags.InvokeMethod,null,shell,new object[]{link});
                var type=shortcut.GetType();
                type.InvokeMember("TargetPath",BindingFlags.SetProperty,null,shortcut,new object[]{Installed});
                type.InvokeMember("WorkingDirectory",BindingFlags.SetProperty,null,shortcut,new object[]{Root});
                type.InvokeMember("Save",BindingFlags.InvokeMethod,null,shortcut,null);
            } catch { /* L'installation reste accessible dans le dossier utilisateur. */ }
        }
        internal static int Setup() {
            if(File.Exists(Installed) && File.Exists(Installed+".sig") && Verified(Installed,Installed+".sig")>=Current) {
                if(Gpt.RedirectInstalled()) return 0;
            }
            if(MessageBox.Show("Installer HNH FG expérimental "+Current.ToString(3)+" et son moteur dans\n"+Root+
                " ?\n\nFerme toute autre fenêtre HNH GPT avant de continuer. Tes sauvegardes et réglages restent en place.",
                "HNH GPT",MessageBoxButton.YesNo,MessageBoxImage.Question)!=MessageBoxResult.Yes) return 0;
            InstallBundle();
            Shortcut();
            if(!Gpt.RedirectInstalled()) throw new IOException("Installation terminée. Ouvre "+Installed+".");
            return 0;
        }
    }
}
