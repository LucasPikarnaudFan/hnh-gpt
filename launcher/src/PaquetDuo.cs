// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Reflection;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Security.Cryptography;

namespace Hnh {
    static class PaquetDuo {
        internal static string Preparer() {
            string parent=Path.Combine(Gpt.Root,"online"),target=Path.Combine(parent,DuoFiles.Package);
            Gpt.MakeFolder(parent);
            if(!Directory.Exists(target)) {
                if(LancementVodka.VodkaTourne())throw new IOException("Ferme la partie avant de préparer Online.");
                string stage=Path.Combine(parent,"duo-"+Guid.NewGuid().ToString("N"));
                Gpt.MakeFolder(stage);
                foreach(var name in DuoFiles.Inventory().Keys){
                    string output=Path.Combine(stage,name);
                    Gpt.MakeFolder(Path.GetDirectoryName(output));
                    using(var source=Assembly.GetExecutingAssembly().GetManifestResourceStream("duo."+name)){
                        if(source==null)throw new InvalidDataException("Ressource Duo absente. "+name);
                        using(var dest=new FileStream(output,FileMode.CreateNew,FileAccess.Write,FileShare.None))source.CopyTo(dest);
                    }
                }
                DuoFiles.Verify(stage,true);
                if(LancementVodka.VodkaTourne())throw new IOException("Partie en cours.");
                Directory.Move(stage,target);
            }
            // Ne jamais remplacer les fichiers d’un salon existant ou ses sessions.
            DuoFiles.Verify(target,true);
            return target;
        }
    }

    static partial class GptUpdate {
        internal static byte[] TelechargerCoop(){
            return LireGithub(new Uri("https://github.com/vyksav/4PlayersCoop/releases/download/v1.1.0/4PlayersCoop-v1.1.0-Windows-x64.zip"), 8591389);
        }
    }

    static partial class CoopGpt {
        const string ZipSha="D0DE64E46E6BF94604FB63B93D0CBFB317AFED0F3459C5CFBC023A9EB6982220";
        static void Libre(){
            if(LancementVodka.VodkaTourne())throw new IOException("Ferme le jeu avant de préparer la coop.");
            if(Directory.Exists(Root)||File.Exists(Root))throw new IOException("Un dossier coop existe déjà. Aucun fichier remplacé.");
        }
        static void CheckLocal(string path){
            for(string p=Path.GetFullPath(path);p!=null;p=Path.GetDirectoryName(p))Plain(p);
        }
        internal static void Installer(string bin,byte[] archive) {
            Libre();
            CheckLocal(bin);
            if(!Directory.Exists(bin))throw new IOException("Choisis un fichier du dossier bin de LarpCity 1.2.4.");
            using(var hash=SHA256.Create()){
                if(archive.Length!=8591389 || BitConverter.ToString(hash.ComputeHash(archive)).Replace("-","")!=ZipSha)
                    throw new InvalidDataException("Archive 4PlayersCoop 1.1.0 non conforme.");
            }
            bool own;
            using(var gate=new Mutex(true,"HNH-GPT-session",out own)){
                if(!own)throw new IOException("Une session est en cours.");
                try {
                    Libre();
                    Gpt.MakeFolder(Gpt.Root);
                    var stage=Path.Combine(Gpt.Root,"coop-"+Guid.NewGuid().ToString("N"));
                    Gpt.MakeFolder(stage);
                    try {
                        using(var z=new ZipArchive(new MemoryStream(archive,false),ZipArchiveMode.Read)){
                            // L’archive est épinglée. Seuls les composants répertoriés sont utilisés pour jouer.
                            var lines=Encoding.UTF8.GetString(Gpt.Resource("coop-110.sha256")).TrimStart('\uFEFF')
                                .Split(new[]{'\n','\r'},StringSplitOptions.RemoveEmptyEntries);
                            if(lines.Length!=261)throw new InvalidDataException("Inventaire coop incomplet.");
                            foreach(var line in lines){
                                var key=line.Substring(66);
                                string path=Path.Combine(stage,key);
                                Gpt.MakeFolder(Path.GetDirectoryName(path));
                                var entry=z.GetEntry(key);
                                if(entry!=null){
                                    using(var input=entry.Open())
                                    using(var output=new FileStream(path,FileMode.CreateNew,FileAccess.Write,FileShare.None))input.CopyTo(output);
                                }else{
                                    if(!key.StartsWith("bin/",StringComparison.Ordinal))throw new InvalidDataException("Fichier du mod absent.");
                                    string local=Path.Combine(bin,key.Substring(4));
                                    if(!File.Exists(local))throw new IOException("Composant LarpCity 1.2.4 manquant. "+key);
                                    CheckLocal(local);
                                    File.Copy(local,path,false);
                                }
                                if(!String.Equals(Hachage.Fichier(path,null,CancellationToken.None),line.Substring(0,64),StringComparison.OrdinalIgnoreCase))
                                    throw new InvalidDataException("Composant incompatible avec 4PlayersCoop 1.1.0. "+key);
                            }
                            foreach(var entry in z.Entries.Where(e=>e.FullName=="LICENSE"||e.FullName=="THIRD_PARTY_NOTICES.md"||e.FullName.StartsWith("licenses/",StringComparison.Ordinal))){
                                if(entry.Name=="" || entry.FullName.Contains("..") || entry.FullName.Contains("\\") || entry.FullName.Contains(":"))continue;
                                var path=Path.Combine(stage,entry.FullName);
                                Gpt.MakeFolder(Path.GetDirectoryName(path));
                                using(var input=entry.Open())
                                using(var output=new FileStream(path,FileMode.CreateNew,FileAccess.Write,FileShare.None))input.CopyTo(output);
                            }
                        }
                        VerifyFiles(stage);
                        Libre();
                        Directory.Move(stage,Root);
                    } finally {
                        if(Directory.Exists(stage)){
                            try {Tree(stage);Directory.Delete(stage,true);}
                            catch(IOException){}catch(UnauthorizedAccessException){}
                        }
                    }
                }finally{gate.ReleaseMutex();}
            }
        }
    }
    sealed partial class VuePrincipale {
        async Task InstallerCoop(){
            if(VerrouVersion || CoopGpt.Ready)return;
            if(!await Demander("Installer 4PlayersCoop 1.1.0 ?",
                "Choisis un fichier dans le dossier bin de ta base LarpCity 1.2.4. Le launcher téléchargera le mod officiel sur GitHub (8,6 Mo) et vérifiera les composants dans un dossier séparé. Aucune sauvegarde ne sera importée.",
                "Choisir le dossier bin","Annuler"))return;
            var dlg=new Microsoft.Win32.OpenFileDialog{
                Title="Ouvre le dossier bin de LarpCity 1.2.4, puis sélectionne l’exécutable ou msvcp140.dll",
                Filter="Composant du dossier bin|*.exe;msvcp140.dll",CheckFileExists=true};
            if(dlg.ShowDialog()!=true || VerrouVersion)return;
            string bin=Path.GetDirectoryName(dlg.FileName);
            bool ok=await Travailler("Téléchargement et vérification de 4PlayersCoop",false,(s,a)=>{
                CoopGpt.Installer(bin,GptUpdate.TelechargerCoop());return true;
            });
            if(ok){coopDetails=true;Dire("4PlayersCoop est prêt. Choisis Coop locale ou Online.","Bon");}
            Rafraichir();
        }
    }
}
