using System;
using System.IO;
using System.Threading;
using System.Threading.Tasks;
using System.Text;

namespace Hnh {
    static partial class Gpt {
        // Le profil avancé appartient au joueur. Les ressources locales ne passent pas par GitHub.
        static void AdvancedEngine(string bin) {
            InstallVerified(Path.Combine(bin,"vodka.exe"),LabHash,()=>File.OpenRead(LabExe));
            InstallVerified(Path.Combine(bin,"D3D12","D3D12Core.dll"),CoreHash,()=>File.OpenRead(CoreFile));
        }
        static void RefreshAdvancedEngine() {
            AdvancedEngine(Path.Combine(C1926.Workspace,"VODKA"));
        }
        internal static void CreateAdvancedProfile(){
            bool own;
            using(var guard=new Mutex(true,"HNH-GPT-session",out own)){
                if(!own)throw new IOException("Une partie est en cours.");
                try {
                    if(ProfileRoot!=Root || !LabPresent || !Exists(Root) || LancementVodka.VodkaTourne())
                        throw new IOException("Sélectionne ton profil Series X et ferme le jeu.");
                    string dest=C1926.Workspace;
                    if(Directory.Exists(dest))throw new IOException("Le dossier du profil avancé existe déjà. Aucun fichier remplacé.");
                    string from=Pack(Root),local=Path.Combine(from,"VODKA");
                    Plain(from);Plain(local);
                    string parent=Path.GetDirectoryName(dest);
                    MakeFolder(parent);
                    string staging=Path.Combine(parent,"preparation-"+Guid.NewGuid().ToString("N"));
                    string bin=Path.Combine(staging,"VODKA");
                    MakeFolder(bin);
                    AdvancedEngine(bin);
                    foreach(var name in new[]{"dlss","fsr","shader-replace"}) {
                        string path=Path.Combine(local,name),copy=Path.Combine(bin,name);
                        if(Directory.Exists(path))CloneTools(path,copy);
                        else if(name=="shader-replace")throw new IOException("Composants HNH introuvables.");
                        else Directory.CreateDirectory(copy);
                    }
                    var bindings=Path.Combine(local,"bindings.ini");
                    Plain(bindings);
                    File.Copy(bindings,Path.Combine(bin,"bindings.ini"));
                    var data=Path.Combine(staging,"data",Vodka.Titre);
                    Directory.CreateDirectory(data);
                    var settings=new IniVodka(Path.Combine(data,"settings.ini"));
                    if(!File.Exists(Path.Combine(bin,"dlss","nvngx_dlss.dll"))) {
                        bool fsr=File.Exists(Path.Combine(bin,"fsr","amd_fidelityfx_upscaler_dx12.dll"));
                        settings.Poser("upscaler",fsr?"fsr":"off");
                        settings.Poser("frame_generator","fsr");
                    }
                    settings.Ecrire();
                    var origin=Path.Combine(Data(Root),"saves");
                    if(Directory.Exists(origin)){
                        Plain(Path.Combine(from,"data"));Plain(Data(Root));
                        CloneTools(origin,Path.Combine(data,"saves"));
                    }
                    foreach(var d in new[]{"cache","logs","avant-test"})Directory.CreateDirectory(Path.Combine(staging,d));
                    Atomic(Path.Combine(staging,"envoi-1926.txt"),Encoding.ASCII.GetBytes("auto\n"));
                    Atomic(Path.Combine(staging,"memoire-1926.txt"),Encoding.ASCII.GetBytes("both\n"));
                    if(LancementVodka.VodkaTourne())throw new IOException("Création suspendue pendant la partie.");
                    Directory.Move(staging,dest);
                } finally {guard.ReleaseMutex();}
            }
        }
    }

    sealed partial class VuePrincipale {
        async Task CreerProfilAvance(){
            if(VerrouVersion || Gpt.ProfileRoot!=Gpt.Root)return;
            if(!await Demander("Créer le profil avancé 1.9.26 ?",
                "Le launcher copie ta progression Series X dans un profil local séparé. Les nouveaux réglages et le cache restent indépendants. Les envois GPU démarrent en mode Adaptatif.",
                "Créer le profil","Annuler"))return;
            bool ok=await Travailler("Création du profil avancé",false,(s,a)=>{Gpt.CreateAdvancedProfile();return true;});
            if(ok)ChoisirMoteur(MoteurTest.V1926);
        }
    }
}
