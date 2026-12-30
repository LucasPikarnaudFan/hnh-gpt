// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Diagnostics;
using System.Collections.Generic;

namespace Hnh {
    // Réutiliser Node x64 du système. La copie de secours reste privée au launcher.
    internal static class NodeDuo {
        internal static readonly string Systeme=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),"nodejs","node.exe");
        const string Nom="node-v24.24.0-win-x64";
        const string ArchiveSha="97cde0e6f2bfc44422cdb37ea507ca06f257b8bd70852ee532d44684e46561fc";
        const string ExeSha="48d1892809ac34d21aed7b21b3fbf6d6a4273b34a6637215e02f2d8fcefcb38e";
        const string LicenceSha="64baf6633cdbe45fcb8c0cabcb9c278b325b1ff1f828b51481d4e4e2b4c8c7c6";
        const long Taille=37858374;
        static string Dossier {get{return Path.Combine(Gpt.Root,"modules",Nom);}}
        internal static string Local {get{return Path.Combine(Dossier,"node.exe");}}
        internal static string Chemin {get{return ValideSysteme()?Systeme:Local;}}
        static bool ValideSysteme(){
            try {
                if(!File.Exists(Systeme)||FileVersionInfo.GetVersionInfo(Systeme).FileMajorPart<24)return false;
                using(var f=new BinaryReader(File.OpenRead(Systeme))){
                    f.BaseStream.Position=60;int offset=f.ReadInt32();
                    if(offset<64||offset>f.BaseStream.Length-6)return false;
                    f.BaseStream.Position=offset;
                    return f.ReadUInt32()==0x4550 && f.ReadUInt16()==0x8664;
                }
            }catch{return false;}
        }
        static void VerifierDossier(string path){
            for(var p=path;p!=null;p=Path.GetDirectoryName(p))Gpt.Plain(p);
            foreach(string item in Directory.EnumerateFileSystemEntries(path)){
                Gpt.Plain(item);
                if(!File.Exists(item)||(Path.GetFileName(item)!="node.exe" && Path.GetFileName(item)!="LICENSE"))
                    throw new InvalidDataException("Fichier inattendu dans le dossier Node.js du launcher. Dossier conservé.");
            }
        }
        internal static bool Valide(string path){
            try{
                if(Chemins.Memes(path,Systeme))return ValideSysteme();
                if(!Chemins.Memes(path,Local)||!File.Exists(Local))return false;
                VerifierDossier(Dossier);
                return DuoFiles.Hash(Local)==ExeSha && DuoFiles.Hash(Path.Combine(Dossier,"LICENSE"))==LicenceSha;
            }catch{return false;}
        }
        internal static void Installer(Suivi suivi,CancellationToken token){
            suivi.Commencer("Vérification de Node.js pour le salon Duo",0,0);
            if(Valide(Chemin))return;
            if(Directory.Exists(Dossier))VerifierDossier(Dossier);
            string parent=Path.GetDirectoryName(Dossier);
            Gpt.MakeFolder(parent);
            string tmp=Path.Combine(parent,"node-"+Guid.NewGuid().ToString("N"));
            Gpt.MakeFolder(tmp);
            try {
                using(var zip=new FileStream(Path.Combine(tmp,"node.zip"),FileMode.CreateNew,FileAccess.ReadWrite,FileShare.None,131072,FileOptions.DeleteOnClose)){
                    suivi.Commencer("Téléchargement de Node.js 24 pour le salon Duo",Taille,0);
                    suivi.Reseau.Debut(Taille);
                    try{using(var limite=CancellationTokenSource.CreateLinkedTokenSource(token)){
                        limite.CancelAfter(TimeSpan.FromMinutes(8));
                        using(var r=Http.NodePortable(limite.Token)){
                            if(r.Statut!=200 || (r.Longueur>=0 && r.Longueur!=Taille))throw new IOException("Archive Node.js indisponible.");
                            var buf=new byte[131072];int n;
                            while((n=r.Flux.Read(buf,0,buf.Length))>0){
                                limite.Token.ThrowIfCancellationRequested();
                                if(zip.Position+n>Taille)throw new IOException("Taille de Node.js incorrecte.");
                                zip.Write(buf,0,n);suivi.Recu(n);
                            }
                        }
                    }
                    }finally{suivi.Reseau.Fin();}
                    zip.Position=0;suivi.Commencer("Vérification de Node.js",Taille,0);
                    if(zip.Length!=Taille||!String.Equals(Hachage.Flux(zip,Taille,suivi,token),ArchiveSha,StringComparison.OrdinalIgnoreCase))
                        throw new InvalidDataException("Archive Node.js non conforme.");
                    zip.Position=0;
                    using(var package=new ZipArchive(zip,ZipArchiveMode.Read,true)){
                        foreach(string key in new[]{"node.exe","LICENSE"}){
                            token.ThrowIfCancellationRequested();
                            var entry=package.GetEntry(Nom+"/"+key);
                            if(entry==null||entry.Length!=(key=="node.exe"?91081032:160555))throw new InvalidDataException("Composant Node.js absent.");
                            string dest=Path.Combine(tmp,key);
                            entry.ExtractToFile(dest,false);
                            if(DuoFiles.Hash(dest)!=(key=="node.exe"?ExeSha:LicenceSha))throw new InvalidDataException("Empreinte Node.js invalide.");
                        }
                    }
                }
                token.ThrowIfCancellationRequested();
                lock(ComposantsGpt.Pose){
                    token.ThrowIfCancellationRequested();
                    if(GptUpdate.GameActive)throw new IOException("Ferme la partie puis relance la mise à jour.");
                    if(Directory.Exists(Dossier)){
                        VerifierDossier(Dossier);
                        foreach(var name in new[]{"LICENSE","node.exe"})GptUpdate.Swap(Path.Combine(tmp,name),Path.Combine(Dossier,name));
                    }else Directory.Move(tmp,Dossier);
                }
                if(!Valide(Local))throw new IOException("Installation de Node.js incomplète.");
            }finally{
                if(Directory.Exists(tmp)){
                    Gpt.Plain(tmp);
                    foreach(var key in new[]{"node.exe","LICENSE"}){
                        var p=Path.Combine(tmp,key);if(File.Exists(p)){Gpt.Plain(p);File.Delete(p);}
                    }
                    Directory.Delete(tmp,false);
                }
            }
        }
    }

    static partial class Gpt {
        // Les trois bibliothèques nécessaires aux relais sont déjà dans la base
        // LarpCity vérifiée. Le chemin ne s'applique qu'au processus du salon.
        static readonly string[] LibsDuo={"msvcp140.dll","vcruntime140.dll","vcruntime140_1.dll"};
        internal static string SupportDuo {get{return Path.Combine(Root,"modules","duo-vc-124-x64");}}
        internal static void InstallerSupportDuo(){
            var inventaire=Encoding.ASCII.GetString(Resource("duo-43r3.sha256")).Split(new[]{'\n','\r'},StringSplitOptions.RemoveEmptyEntries);
            MakeFolder(SupportDuo);
            if(Directory.GetFileSystemEntries(SupportDuo).Any(f=>!LibsDuo.Contains(Path.GetFileName(f),StringComparer.OrdinalIgnoreCase)))
                throw new InvalidDataException("Le dossier des bibliothèques Duo contient des ajouts. Dossier conservé.");
            foreach(var name in LibsDuo){
                string hash=inventaire.Single(l=>l.EndsWith("  "+name,StringComparison.Ordinal)).Substring(0,64).ToUpperInvariant();
                string from=Path.Combine(CoopGpt.Root,"bin",name);
                InstallVerified(Path.Combine(SupportDuo,name),hash,()=>{
                    for(string p=from;p!=null;p=Path.GetDirectoryName(p))Plain(p);
                    return File.OpenRead(from);
                });
            }
        }
        internal static void SupportRelais(ProcessStartInfo cmd){
            if(LibsDuo.All(f=>File.Exists(Path.Combine(Environment.SystemDirectory,f))))return;
            InstallerSupportDuo();
            if(SupportDuo.Contains(";"))throw new IOException("Chemin de bibliothèque incompatible.");
            cmd.EnvironmentVariables["PATH"]=SupportDuo+";"+cmd.EnvironmentVariables["PATH"];
        }
    }

    internal static class ComposantsGpt {
        internal static readonly object Pose=new object();
        internal static string Etat {get{return Path.Combine(Gpt.Root,"modules","paquet-"+Appli.VersionTexte+".ok");}}
        internal static bool Necessaire {
            get{return !File.Exists(Etat)||!KitMods.Pret||!KitMods.PretOnline||!OnlineFichiers.Presents||!CoopGpt.Ready||!File.Exists(DuoFiles.Node)||!File.Exists(Gpt.R3Exe)||!File.Exists(Gpt.R4Exe)
                ||!File.Exists(Path.Combine(VersionDuo.R3.Base,"online",HistoireR3.Dossier,"salon.cjs"));}
        }
        internal static string Installer(Suivi suivi,CancellationToken token) {
            var erreurs=new List<string>();
            Action<string,Action> etape=(nom,faire)=>{
                token.ThrowIfCancellationRequested();
                if(GptUpdate.GameActive)throw new IOException("Installation suspendue pendant la partie.");
                suivi.Commencer(nom,0,0);
                try{faire();}
                catch(OperationCanceledException) when(token.IsCancellationRequested){throw;}
                catch(Exception e){
                    Journal.Erreur(nom,e);
                    erreurs.Add(nom+" · "+e.Message);
                }
            };
            etape("Moteur solo PC43 R4 et graphismes",()=>Gpt.InstallR4());
            etape(Langue.L("Kit de mods hors ligne","Offline mod kit"),KitMods.Installer);
            etape("Menu HNH Online",KitMods.InstallerOnline);
            etape("HNH Online",OnlineFichiers.Installer);
            etape("Moteur PC43 R3 et HNH FG",()=>Gpt.InstallR3());
            etape("Salon Duo et Histoire de l’hôte",()=>HistoireR3.Preparer(PaquetDuo.Entretenir(VersionDuo.R3)));
            // Node et les deux archives coop sont indépendants. Le remplacement des fichiers reste séquentiel.
            var node=Task.Run(()=>NodeDuo.Installer(new Suivi(suivi),token));
            try {
                etape("LarpCity 1.2.4 et 4PlayersCoop 1.1.0",()=>CoopGpt.Completer(suivi,token));
                if(CoopGpt.Ready)etape("Bibliothèques du salon Duo",()=>Gpt.InstallerSupportDuo());
            }finally{
                if(!node.IsCompleted)suivi.Commencer("Node.js pour le Duo",0,0);
                try{node.GetAwaiter().GetResult();}
                catch(OperationCanceledException) when(token.IsCancellationRequested){throw;}
                catch(Exception e){Journal.Erreur("Node.js",e);erreurs.Add("Node.js · "+e.Message);}
            }
            token.ThrowIfCancellationRequested();
            if(erreurs.Count!=0)return String.Join(Environment.NewLine,erreurs);
            Gpt.MakeFolder(Path.GetDirectoryName(Etat));
            if(File.Exists(Etat))Gpt.Plain(Etat);
            else Gpt.Atomic(Etat,Encoding.ASCII.GetBytes("OK\n"));
            return "";
        }
    }
}
