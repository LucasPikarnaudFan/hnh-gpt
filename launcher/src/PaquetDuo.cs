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
        internal static string Entretenir(VersionDuo version){
            string cible=Path.Combine(version.Base,"online",DuoFiles.Package);
            Gpt.RessourcesSalon(cible,DuoFiles.Inventory(version),nom=>version.Prefix+"."+nom);
            return Preparer(version);
        }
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

        static void Libre(bool reparer=false){
            if(LancementVodka.VodkaTourne())throw new IOException("Ferme le jeu avant de préparer la coop.");
            if(reparer){CheckLocal(Root);return;}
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
                if(File.Exists(local) && new FileInfo(local).Length==taille &&
                   DetectionLocale.Local(local) && String.Equals(Hachage.Fichier(local,null,arret),larp?BaseSha:ZipSha,StringComparison.OrdinalIgnoreCase)){
                    CheckLocal(local);
                    zip=new FileStream(local,FileMode.Open,FileAccess.Read,FileShare.Read);
                }else{
                    suivi.Commencer("Téléchargement de "+nom,taille,0);
                    var tmp=Path.Combine(Gpt.Root,"coop-"+Guid.NewGuid().ToString("N")+".tmp");
                    zip=new FileStream(tmp,FileMode.CreateNew,FileAccess.ReadWrite,FileShare.None,131072,FileOptions.DeleteOnClose);
                    suivi.Reseau.Debut(taille);
                    try{using(var limite=CancellationTokenSource.CreateLinkedTokenSource(arret)){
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
                                    suivi.Recu(n);
                                }
                            }
                        }catch(OperationCanceledException) when(!arret.IsCancellationRequested){
                            throw new IOException("Délai dépassé pendant le téléchargement de "+nom+".");
                        }
                    }
                    }finally{suivi.Reseau.Fin();}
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

        static string[] Inventaire(){
            var lignes=Encoding.UTF8.GetString(Gpt.Resource("coop-110.sha256")).TrimStart('\uFEFF')
                .Split(new[]{'\n','\r'},StringSplitOptions.RemoveEmptyEntries);
            if(lignes.Length!=261)throw new InvalidDataException("Inventaire coop incomplet.");
            return lignes;
        }
        // Les réglages de coop restent personnels. Duo a besoin de la version d’origine,
        // gardée séparément pour ne jamais écraser le fichier du joueur.
        internal static string IniDuo {get{return Path.Combine(Gpt.Root,"modules","duo-124","coop.ini");}}
        static void GarderIni(string source){
            string hash=Inventaire().Single(l=>l.Substring(66)=="runtime/shvi/coop.ini").Substring(0,64);
            Gpt.Composant(IniDuo,hash,()=>File.OpenRead(source));
        }
        internal static void Completer(Suivi suivi,CancellationToken arret){
            if(!Directory.Exists(Root)){Installer(null,suivi,arret);return;}
            Libre(true);
            var lignes=Inventaire();
            foreach(string nom in new[]{"bin","runtime"}){
                string d=Path.Combine(Root,nom);if(Directory.Exists(d))Tree(d);
            }
            // Le module coop peut être réparé seul si les fichiers de LarpCity sont intacts.
            bool reparer=false,baseValide=true;
            foreach(string ligne in lignes){
                arret.ThrowIfCancellationRequested();
                string nom=ligne.Substring(66),path=Path.Combine(Root,nom);
                if(File.Exists(path) && (nom=="runtime/shvi/coop.ini"||
                   String.Equals(Hachage.Fichier(path,null,arret),ligne.Substring(0,64),StringComparison.OrdinalIgnoreCase)))continue;
                reparer=true;
                if(nom.StartsWith("bin/",StringComparison.Ordinal)){baseValide=false;break;}
            }
            if(reparer){
                ExtrairePaquet(baseValide?Path.Combine(Root,"bin"):null,suivi,arret,true);
                return;
            }
            VerifyFiles(Root,arret);
            var original=Path.Combine(Root,"runtime","shvi","coop.ini");
            string voulu=lignes.Single(l=>l.Substring(66)=="runtime/shvi/coop.ini").Substring(0,64);
            if(String.Equals(Hachage.Fichier(original,null,arret),voulu,StringComparison.OrdinalIgnoreCase))
                GarderIni(original);
            else if(!DetectionLocale.Local(IniDuo)||!String.Equals(Hachage.Fichier(IniDuo,null,arret),voulu,StringComparison.OrdinalIgnoreCase)){
                using(var flux=Archive(false,suivi,arret))
                using(var zip=new ZipArchive(flux,ZipArchiveMode.Read))
                    Gpt.Composant(IniDuo,voulu,()=>zip.GetEntry("runtime/shvi/coop.ini").Open());
            }
        }
        internal static void Installer(string bin,Suivi suivi,CancellationToken arret) {
            ExtrairePaquet(bin,suivi,arret,false);
        }
        static void ExtrairePaquet(string bin,Suivi suivi,CancellationToken arret,bool reparer) {
            Libre(reparer);
            Gpt.MakeFolder(Gpt.Root);
            if(bin!=null)CheckLocal(bin);
            arret.ThrowIfCancellationRequested();
            FileStream module=null,baseJeu=null;
            try{
                if(bin==null){
                    var petit=Task.Run(()=>Archive(false,new Suivi(suivi),arret));
                    try{baseJeu=Archive(true,suivi,arret);}
                    finally{module=petit.GetAwaiter().GetResult();}
                }else module=Archive(false,suivi,arret);
            }catch{
                if(module!=null)module.Dispose();
                if(baseJeu!=null)baseJeu.Dispose();
                arret.ThrowIfCancellationRequested();throw;
            }
            using(var modStream=module)
            using(var baseStream=baseJeu)
            using(var mod=new ZipArchive(modStream,ZipArchiveMode.Read))
            using(var larp=baseStream==null?null:new ZipArchive(baseStream,ZipArchiveMode.Read)){
                Libre(reparer);
                var stage=Path.Combine(Gpt.Root,"coop-"+Guid.NewGuid().ToString("N"));
                Gpt.MakeFolder(stage);
                try {
                    // Les destinations proviennent du manifeste signé, jamais du contenu du ZIP.
                    var lines=Inventaire();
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
                    GarderIni(Path.Combine(stage,"runtime","shvi","coop.ini"));
                    bool own;
                    lock(ComposantsGpt.Pose)
                    using(var gate=new Mutex(true,"HNH-GPT-session",out own)){
                        if(!own)throw new IOException("Une session est en cours.");
                        try{
                            Libre(reparer);
                            arret.ThrowIfCancellationRequested();
                            if(!reparer)Directory.Move(stage,Root);
                            else{
                                foreach(var row in lines){
                                    string key=row.Substring(66);
                                    string dest=Path.Combine(Root,key);
                                    if(File.Exists(dest)&&key=="runtime/shvi/coop.ini")continue;
                                    arret.ThrowIfCancellationRequested();
                                    Gpt.Composant(dest,row.Substring(0,64),()=>File.OpenRead(Path.Combine(stage,key)));
                                }
                                VerifyFiles(Root,arret);
                            }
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


// Private story relay. The ordinary Duo folder, its checks and sessions stay in place.
namespace Hnh {
    internal static class HistoireR3 {
        internal const string Dossier="Histoire-R3-6968bdf69675";
        internal static string Preparer(string standard){
            var v=VersionDuo.R3;
            if(!Chemins.Memes(standard,Path.Combine(v.Base,"online",DuoFiles.Package)))throw new IOException();
            DuoFiles.Verify(standard,true,v);
            var expected=DuoFiles.Inventory(v);
            var replacements=new System.Collections.Generic.Dictionary<string,string>(StringComparer.OrdinalIgnoreCase){
                {"hote-local.cjs","eb279d51f0a7eaabb7b1c3125b494326b4b0689897a327dd5c9e7b1f9d9a095a"},
                {"liaison.cjs","10d3bbe7f6cf943c353be0478fcbf90e0d976990192fa5b4fed9e6d1455af278"},
                {"salon.cjs","838c6a121c4aa9b10577abaf4ad79e205e8636772a095c6daac7fd71e487d097"},
                {"snapshots.cjs","eb29ed8a4a300b99d0867627265c5aa2e78da35b4ea3013c300b5d2defa9997e"},
                {"transport/duo.cjs","62fe6736fa68b9cb043d0a061384fbf3da3550e7cc98385154a0314d687d38ab"}
            };
            foreach(var pair in replacements){
                if(!expected.ContainsKey(pair.Key))throw new IOException();
                expected[pair.Key]=pair.Value;
            }
            var parent=Path.GetDirectoryName(standard);
            var target=Path.Combine(parent,Dossier);
            Gpt.RessourcesSalon(target,expected,nom=>(replacements.ContainsKey(nom)?"histoire":v.Prefix)+"."+nom);
            if(!Directory.Exists(target)){
                if(LancementVodka.VodkaTourne())throw new IOException();
                var tmp=Path.Combine(parent,"r3-"+Guid.NewGuid().ToString("N"));
                Gpt.MakeFolder(tmp);
                foreach(var pair in expected){
                    var dst=Path.Combine(tmp,pair.Key);
                    Gpt.MakeFolder(Path.GetDirectoryName(dst));
                    string resource=(replacements.ContainsKey(pair.Key)?"histoire":v.Prefix)+"."+pair.Key;
                    using(var input=Assembly.GetExecutingAssembly().GetManifestResourceStream(resource)){
                        if(input==null)throw new IOException();
                        using(var output=new FileStream(dst,FileMode.CreateNew,FileAccess.Write,FileShare.None))input.CopyTo(output);
                    }
                }
                Verifier(tmp,expected);
                Directory.Move(tmp,target);
            }
            Verifier(target,expected);
            return target;
        }
        static void Verifier(string root,System.Collections.Generic.Dictionary<string,string> expected){
            int count=0;
            Action<string,string> visit=null;
            visit=(dir,prefix)=>{
                Gpt.Plain(dir);
                foreach(var f in Directory.EnumerateFileSystemEntries(dir)){
                    Gpt.Plain(f);
                    string k=prefix+Path.GetFileName(f);
                    if(Directory.Exists(f)){
                        if(!expected.Keys.Any(x=>x.StartsWith(k+"/",StringComparison.Ordinal)))throw new IOException();
                        visit(f,k+"/");
                    }else{
                        string digest;
                        if(!expected.TryGetValue(k,out digest)||DuoFiles.Hash(f)!=digest)throw new IOException();
                        count++;
                    }
                }
            };
            visit(root,"");if(count!=expected.Count)throw new IOException();
        }
    }
}
