using System;
using System.IO;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;

namespace Hnh {
    static partial class Gpt {
        public static string SettingsFile {get{return Path.Combine(Pack(ProfileRoot),"compteur.txt");}}
        internal static bool ValidPosition(string v) {
            return System.Text.RegularExpressions.Regex.IsMatch(v??"",@"\A(?:[0-9]|[12][0-9]|3[0-5])\z");
        }
        public static string Y {
            get {
                string v=File.Exists(SettingsFile)?File.ReadAllText(SettingsFile).Trim():"";
                return ValidPosition(v)?v:"12";
            }
        }
        public static string Stage {get{return Path.Combine(Root,"lot2-gpt");}}
        public static string OverlayHash() {
            string sha=Path.Combine(Stage,"hud.sha256");
            if(!File.Exists(sha))return "";
            string val=File.ReadAllText(sha).Trim().ToUpperInvariant();
            return val.Length==64?val:"";
        }
        static string Digest(string f) {return Hachage.Fichier(f,null,CancellationToken.None).ToUpperInvariant();}
        // Le lot 2 reste intact en secours. Aucun accès en écriture au jeu ou à l'installation HNH.
        public static string OverlayWarning="";
        public static void SyncOverlay(string root) {
            OverlayWarning="";
            try { ApplyOverlay(root); }
            catch(Exception e) {
                OverlayWarning="Changement du compteur suspendu. "+e.Message;
                try { Journal.Erreur("Position du compteur",e); } catch {}
            }
        }
        static void ApplyOverlay(string root) {
            if(!Exists(root) || LancementVodka.VodkaTourne()) return;
            if(!DetectionLocale.Local(Path.Combine(Pack(root),"VODKA","vodka.exe")))return;
            string sha=OverlayHash(), baseDir=Pack(root);
            if(sha=="") return;
            string bin=Path.Combine(baseDir,"VODKA","vodka.exe");
            string previous=Path.Combine(Root,"retour","vodka-lot2.exe");
            string pending=Path.Combine(Stage,"vodka.exe");
            bool restore=File.Exists(Path.Combine(baseDir,"lot2-original"));
            string wanted=restore?Hash:sha;
            string current=Digest(bin);
            if(current==wanted || current==Base076 || current==PaquetPublic.Sha) return;
            string receipt=Path.Combine(baseDir,"gpt-moteur.txt");
            string oldSha=File.Exists(receipt)?File.ReadAllText(receipt).Trim():"";
            if(current!=Hash && current!=sha && current!=oldSha) throw new IOException("Base différente du lot 2. Bascule du moteur annulée.");
            Directory.CreateDirectory(Path.GetDirectoryName(previous));
            if(current==Hash && !File.Exists(previous)) File.Copy(bin,previous);
            if(!File.Exists(previous)||Digest(previous)!=Hash)throw new IOException("Le moteur de secours n’a pas pu être vérifié.");
            string temp=bin+"."+Guid.NewGuid().ToString("N")+".tmp";
            File.Copy(restore?previous:pending,temp);
            if(Digest(temp)!=wanted || LancementVodka.VodkaTourne()) throw new IOException("Bascule suspendue. La version installée est conservée.");
            try { GptUpdate.Swap(temp,bin); }
            finally { if(File.Exists(temp))File.Delete(temp); }
            Gpt.Atomic(receipt,System.Text.Encoding.ASCII.GetBytes(wanted));
        }
    }
    sealed partial class VuePrincipale {
        Task EnregistrerPosition(string value) {
            if(!LancementVodka.VodkaTourne() && Gpt.ValidPosition(value)) {
                Gpt.Atomic(Gpt.SettingsFile,System.Text.Encoding.ASCII.GetBytes(value));
                Dire("Position enregistrée pour le prochain lancement du moteur GPT.","Bon");
                Rafraichir();
            }
            return Task.FromResult(0);
        }
        FrameworkElement CurseurPosition(bool actif) {
            var slider=new Slider{Minimum=0,Maximum=35,TickFrequency=1,SmallChange=1,LargeChange=5,
                IsSnapToTickEnabled=true,IsEnabled=actif,Value=int.Parse(Gpt.Y),VerticalAlignment=VerticalAlignment.Center};
            var label=Ui.Txt("+"+Gpt.Y+" %",15,"Neon",true);
            label.MinWidth=61;
            var apply=Ui.Bouton("Appliquer",()=>Agir(()=>EnregistrerPosition(((int)slider.Value).ToString(System.Globalization.CultureInfo.InvariantCulture))),null,false);
            slider.ValueChanged+=(s,e)=>{label.Text="+"+(int)slider.Value+" %";apply.IsEnabled=actif&&(int)slider.Value!=int.Parse(Gpt.Y);};
            System.Windows.Automation.AutomationProperties.SetName(slider,"Position verticale du compteur en pourcentage");
            return Ui.Pile(Ui.Note("Position personnalisée de 0 à 35 %"),Split(slider,Ui.Rangee(label,apply))).Marge(0,4,0,9);
        }
        FrameworkElement CarteCompteur(bool idle) {
            string original=Path.Combine(Gpt.Pack(Gpt.ProfileRoot),"lot2-original");
            bool off=File.Exists(original), ready=Gpt.LabPresent || Gpt.OverlayHash()!="";
            var box=Ui.Carte(Ui.Section("Position du compteur FPS"),
                Ui.Note("F9 change l’affichage du compteur. Le décalage se règle en pourcentage de la hauteur de l’écran, sans modifier la taille du texte."),
                Choix("Marge sous le haut de l’écran","gpt-fps-y",Gpt.Y,3,idle&&!off,EnregistrerPosition,new[]{"0","Origine","En haut à gauche"},new[]{"12","Plus bas","Sous la barre de vie"},new[]{"20","Décalé","Un peu plus bas"}),
                CurseurPosition(idle&&!off),
                Ui.Note(Gpt.OverlayWarning.Length>0?Gpt.OverlayWarning:!ready?"Le moteur modifié n’est pas encore prêt. Le choix reste enregistré.":off?"Moteur du lot 2 d’origine. La position reste fixe.":"Le moteur GPT applique le décalage au prochain lancement."),
                ready?Ui.Rangee(Ui.Bouton(off?"Utiliser le moteur GPT":"Revenir au lot 2 d’origine",()=>{
                    if(LancementVodka.VodkaTourne())return;
                    Gpt.ChooseTrial("off");
                    if(off) File.Delete(original); else Gpt.Atomic(original,new byte[]{49});
                    Gpt.SyncOverlay(Gpt.ProfileRoot);
                    Rafraichir();
                },null,idle)):null);
            return box;
        }
    }
}