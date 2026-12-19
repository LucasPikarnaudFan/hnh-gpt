// SPDX-License-Identifier: GPL-3.0-or-later
// Un dossier par version et par console. Le profil habituel reste intact.
using System;
using System.IO;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
namespace Hnh {
    internal static class ProfilRC3 {
        static void Check(bool state,string message){if(!state)throw new IOException(message);}
        static void Local(string item){
            for(string p=Path.GetFullPath(item); !String.IsNullOrEmpty(p);p=Path.GetDirectoryName(p))
                Check((File.GetAttributes(p)&FileAttributes.ReparsePoint)==0,"Lien dans le chemin du profil ou du moteur.");
        }
        static string Engine {get{return Gpt.LabExe;}}
        static string Target {get{return C1931C.Workspace;}}
        internal static bool Offered {
            get {
                return Gpt.Exists(Gpt.ProfileRoot) && Gpt.LabPresent
                       && !Directory.Exists(Target) && !File.Exists(Target);
            }
        }
        static void CheckContext(string expected){
            Check(Offered && C1927.Selected()==expected && C1927.Platform==expected &&
                C1931C.Workspace==Target && !LancementVodka.VodkaTourne(),"Vérifie le profil sélectionné et ferme la partie.");
        }
        static void Verify(string file){
            Local(file);
            Check(String.Equals(Hachage.Fichier(file,null,CancellationToken.None),C1931C.Hash,
                StringComparison.OrdinalIgnoreCase),"Empreinte du moteur RC3 incorrecte.");
        }
        internal static void Prepare(string expected){
            bool created;
            using(var gate=new Mutex(true,"HNH-GPT-session",out created)){
                Check(created,"Une session est en cours.");
                CheckContext(expected);
                string engine=Engine;
                Verify(engine);
                string pack=Gpt.Pack(Gpt.ProfileRoot),source=Path.Combine(pack,"VODKA");
                Local(source);
                Local(Path.Combine(pack,"game-dir.txt"));
                Local(Path.Combine(source,"bindings.ini"));
                Local(Path.Combine(source,"D3D12","D3D12Core.dll"));
                Local(Path.Combine(source,"shader-replace"));
                string versions=Path.GetDirectoryName(Target);
                Directory.CreateDirectory(versions);Local(versions);
                string stage=Path.Combine(versions,"preparation-"+Guid.NewGuid().ToString("N"));
                Directory.CreateDirectory(stage);Local(stage);
                string bin=Path.Combine(stage,"VODKA");
                Directory.CreateDirectory(bin);Local(bin);
                Gpt.InstallProfileTools(source,bin);
                Verify(Path.Combine(bin,"vodka.exe"));
                foreach(string dir in new[]{"data","cache","logs","avant-test"})Directory.CreateDirectory(Path.Combine(stage,dir));
                string ini=Path.Combine(stage,"data",Vodka.Titre,"settings.ini");
                C1927.InitPicture(ini,bin,C1927.Small);
                Local(ini);
                foreach(string setting in new[]{"serie.txt="+expected,"envoi-193103.txt=pc-flow","memoire-193103.txt=both",
                                                 "essai-1921.txt=off","traduction-193103.txt=fluide"}){
                    var parts=setting.Split('=');
                    File.WriteAllText(Path.Combine(stage,parts[0]),parts[1],Encoding.ASCII);
                }
                Local(versions);Local(stage);
                CheckContext(expected);
                Directory.Move(stage,Target);
            }
        }
    }
    sealed partial class VuePrincipale {
        async Task PreparerRC3(){
            if(VerrouVersion||!ProfilRC3.Offered)return;
            string expected=C1927.Platform;
            if(!await Demander("Préparer "+C1931C.Build+" pour "+Gpt.ProfileName+" ?",
                "Ce profil démarre avec des sauvegardes et un cache vides. Tes parties restent accessibles dans leur profil actuel.",
                "Préparer","Annuler"))return;
            bool ok=await Travailler("Préparation RC3 · "+Gpt.ProfileName,false,(suivi,a)=>{ProfilRC3.Prepare(expected);return true;});
            if(ok && expected==C1927.Platform && MoteurTest.V1931C.Available)ChoisirMoteur(MoteurTest.V1931C);
            else Rafraichir();
        }
    }
}
