// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Reflection;
using System.Text;
using System.Threading;
using System.Threading.Tasks;

namespace Hnh {
    static class PaquetDuo {
        internal static string Preparer(VersionDuo version) {
            if(version==VersionDuo.R3)CommunR3.Scanner();else if(version==VersionDuo.Pc43)Commun43.Scanner();else if(version==VersionDuo.Commune)Commun42.Scanner();
            string parent=Path.Combine(version.Base,"online"),target=Path.Combine(parent,DuoFiles.Package);
            Gpt.MakeFolder(parent);
            if(!Directory.Exists(target)) {
                if(LancementVodka.VodkaTourne())throw new IOException("Ferme la partie avant de préparer Online.");
                string stage=Path.Combine(parent,"duo-"+Guid.NewGuid().ToString("N"));
                Gpt.MakeFolder(stage);
                foreach(var name in DuoFiles.Inventory(version).Keys){
                    string output=Path.Combine(stage,name);
                    Gpt.MakeFolder(Path.GetDirectoryName(output));
                    using(var source=Assembly.GetExecutingAssembly().GetManifestResourceStream(version.Prefix+"."+name)){
                        if(source==null)throw new InvalidDataException("Ressource Duo absente. "+name);
                        using(var dest=new FileStream(output,FileMode.CreateNew,FileAccess.Write,FileShare.None))source.CopyTo(dest);
                    }
                }
                DuoFiles.Verify(stage,true,version);
                if(LancementVodka.VodkaTourne())throw new IOException("Partie en cours.");
                Directory.Move(stage,target);
            }
            // Ne jamais remplacer les fichiers d’un salon existant ou ses sessions.
            DuoFiles.Verify(target,true,version);
            return target;
        }
    }

    static partial class CoopGpt {
        const string ZipSha="D0DE64E46E6BF94604FB63B93D0CBFB317AFED0F3459C5CFBC023A9EB6982220";
        const string BaseSha="FEDAD17E1312DBD43CED5534C3F766C4B52FD7ABC42A477ED6FF1CB60E022F67";
        const long TailleBase=133985603, TailleMod=8591389;
        const string BaseZip="larp-v1.2.4-windows-FULL.zip";
        const string ModZip="4PlayersCoop-v1.1.0-Windows-x64.zip";

        static void Libre(){
            if(LancementVodka.VodkaTourne())throw new IOException("Ferme le jeu avant de préparer la coop.");
            if(Directory.Exists(Root)||File.Exists(Root))throw new IOException("Un dossier coop existe déjà. Aucun fichier remplacé.");
        }
        static void CheckLocal(string path){
            for(string p=Path.GetFullPath(path);p!=null;p=Path.GetDirectoryName(p))Plain(p);
        }

        // Conserve la même poignée du contrôle SHA-256 à la fin de la lecture du ZIP.
        static FileStream Archive(bool larp,Suivi suivi,CancellationToken arret){
            string nom=larp?"LarpCity 1.2.4":"4PlayersCoop 1.1.0";
            string local=Path.Combine(Gpt.Root,larp?BaseZip:ModZip);
            long taille=larp?TailleBase:TailleMod;
            FileStream zip=null;
            try {
                arret.ThrowIfCancellationRequested();
                if(File.Exists(local)){
                    CheckLocal(local);
                    zip=new FileStream(local,FileMode.Open,FileAccess.Read,FileShare.Read);
                }else{
                    suivi.Commencer("Téléchargement de "+nom,taille,0);
                    var tmp=Path.Combine(Gpt.Root,"coop-"+Guid.NewGuid().ToString("N")+".tmp");
                    zip=new FileStream(tmp,FileMode.CreateNew,FileAccess.ReadWrite,FileShare.None,131072,FileOptions.DeleteOnClose);
                    using(var limite=CancellationTokenSource.CreateLinkedTokenSource(arret)){
                        limite.CancelAfter(TimeSpan.FromMinutes(15));
                        try{
                            using(var r=larp?Http.LarpCity124(limite.Token):GptUpdate.OuvrirGithub(
                                new Uri("https://github.com/vyksav/4PlayersCoop/releases/download/v1.1.0/"+ModZip),limite.Token)){
                                if(r.Statut!=200)throw new IOException(nom+" indisponible (HTTP "+r.Statut+"). Réessaie plus tard.");
                                if(r.Longueur>=0 && r.Longueur!=taille)throw new InvalidDataException("Taille du ZIP incorrecte pour "+nom+".");
                                byte[] tampon=new byte[131072];
                                int n;
                                while((n=r.Flux.Read(tampon,0,tampon.Length))>0){
                                    if(zip.Position+n>taille)throw new InvalidDataException("Archive trop grande pour "+nom+".");
                                    zip.Write(tampon,0,n);
                                    suivi.Ajouter(n);
                                }
                            }
                        }catch(OperationCanceledException) when(!arret.IsCancellationRequested){
                            throw new IOException("Délai dépassé pendant le téléchargement de "+nom+".");
                        }
                    }
                }
                suivi.Commencer("Vérification de "+nom,taille,0);
                zip.Position=0;
                if(zip.Length!=taille || !String.Equals(Hachage.Flux(zip,taille,suivi,arret),larp?BaseSha:ZipSha,StringComparison.OrdinalIgnoreCase))
                    throw new InvalidDataException("Archive non conforme. Vérifie le fichier "+Path.GetFileName(local)+".");
                zip.Position=0;
                return zip;
            }catch{if(zip!=null)zip.Dispose();throw;}
        }

        static void Extraire(ZipArchiveEntry entry,string path,CancellationToken arret){
            if(entry==null)throw new InvalidDataException("Composant manquant. "+Path.GetFileName(path));
            Gpt.MakeFolder(Path.GetDirectoryName(path));
            using(var input=entry.Open())
            using(var output=new FileStream(path,FileMode.CreateNew,FileAccess.Write,FileShare.None)){
                var tampon=new byte[81920];
                int n;
                while((n=input.Read(tampon,0,tampon.Length))>0){
                    arret.ThrowIfCancellationRequested();
                    output.Write(tampon,0,n);
                }
            }
        }

        internal static void Installer(string bin,Suivi suivi,CancellationToken arret) {
            Libre();
            Gpt.MakeFolder(Gpt.Root);
            if(bin!=null)CheckLocal(bin);
            arret.ThrowIfCancellationRequested();
            using(var modStream=Archive(false,suivi,arret))
            using(var baseStream=bin==null?Archive(true,suivi,arret):null)
            using(var mod=new ZipArchive(modStream,ZipArchiveMode.Read))
            using(var larp=baseStream==null?null:new ZipArchive(baseStream,ZipArchiveMode.Read)){
                Libre();
                var stage=Path.Combine(Gpt.Root,"coop-"+Guid.NewGuid().ToString("N"));
                Gpt.MakeFolder(stage);
                try {
                    // Les destinations proviennent du manifeste signé, jamais du contenu du ZIP.
                    var lines=Encoding.UTF8.GetString(Gpt.Resource("coop-110.sha256")).TrimStart('\uFEFF')
                        .Split(new[]{'\n','\r'},StringSplitOptions.RemoveEmptyEntries);
                    if(lines.Length!=261)throw new InvalidDataException("Inventaire coop incomplet.");
                    suivi.Commencer("Installation de LarpCity et de la coop",0,lines.Length);
                    suivi.SansOctets=true;
                    Interlocked.Exchange(ref suivi.UnitesTotal,lines.Length);
                    int baseCount=0;
                    foreach(var line in lines){
                        arret.ThrowIfCancellationRequested();
                        string key=line.Substring(66);
                        suivi.Courant=key;
                        string path=Path.Combine(stage,key);
                        var entry=mod.GetEntry(key);
                        if(entry!=null)Extraire(entry,path,arret);
                        else{
                            if(!key.StartsWith("bin/",StringComparison.Ordinal))throw new InvalidDataException("Fichier du mod absent.");
                            ++baseCount;
                            if(larp!=null)Extraire(larp.GetEntry("Larp/"+key),path,arret);
                            else{
                                string local=Path.Combine(bin,key.Substring(4));
                                if(!File.Exists(local))throw new IOException("Composant LarpCity 1.2.4 manquant. "+key);
                                CheckLocal(local);
                                Gpt.MakeFolder(Path.GetDirectoryName(path));
                                File.Copy(local,path,false);
                            }
                        }
                        if(!String.Equals(Hachage.Fichier(path,null,arret),line.Substring(0,64),StringComparison.OrdinalIgnoreCase))
                            throw new InvalidDataException("Composant incompatible avec 4PlayersCoop 1.1.0. "+key);
                        suivi.FichierFait();
                        Interlocked.Increment(ref suivi.UnitesFaites);
                    }
                    if(baseCount!=254)throw new InvalidDataException("Inventaire LarpCity incorrect.");
                    suivi.Commencer("Contrôle des fichiers de la coop",0,0);
                    foreach(var entry in mod.Entries.Where(e=>e.FullName=="LICENSE"||e.FullName=="THIRD_PARTY_NOTICES.md"||e.FullName.StartsWith("licenses/",StringComparison.Ordinal))){
                        arret.ThrowIfCancellationRequested();
                        if(entry.Name=="" || entry.FullName.Contains("..") || entry.FullName.Contains("\\") || entry.FullName.Contains(":"))continue;
                        Extraire(entry,Path.Combine(stage,entry.FullName),arret);
                    }
                    if(larp!=null)foreach(string nom in new[]{"LICENSE.txt","README.txt","BUILD.txt"}){
                        Extraire(larp.GetEntry("Larp/"+nom),Path.Combine(stage,"licenses","larp124-"+nom),arret);
                    }
                    VerifyFiles(stage,arret);
                    bool own;
                    using(var gate=new Mutex(true,"HNH-GPT-session",out own)){
                        if(!own)throw new IOException("Une session est en cours.");
                        try{
                            Libre();
                            arret.ThrowIfCancellationRequested();
                            Directory.Move(stage,Root);
                        }finally{gate.ReleaseMutex();}
                    }
                }finally{
                    if(Directory.Exists(stage)){
                        try {Tree(stage);Directory.Delete(stage,true);}
                        catch(IOException){}catch(UnauthorizedAccessException){}
                    }
                }
            }
        }
    }

    sealed partial class VuePrincipale {
        Task InstallerCoop(){return PreparerCoop(null);}
        async Task BaseCoopLocale(){
            if(VerrouVersion || CoopGpt.Ready)return;
            var dlg=new Microsoft.Win32.OpenFileDialog{
                Title="Sélectionne un exécutable ou msvcp140.dll dans le dossier bin de LarpCity 1.2.4",
                Filter="Composant du dossier bin|*.exe;msvcp140.dll",CheckFileExists=true};
            if(dlg.ShowDialog()==true)await PreparerCoop(Path.GetDirectoryName(dlg.FileName));
        }
        async Task PreparerCoop(string bin){
            if(VerrouVersion || CoopGpt.Ready)return;
            bool ok=await Travailler("Installation de la coop",true,(s,a)=>{
                CoopGpt.Installer(bin,s,a);return true;
            },"Annuler");
            if(ok){coopDetails=true;Dire("LarpCity 1.2.4 et 4PlayersCoop 1.1.0 sont prêts.","Bon");}
            Rafraichir();
        }
    }
}
