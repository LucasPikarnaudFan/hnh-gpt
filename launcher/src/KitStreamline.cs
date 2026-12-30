// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Threading;

namespace Hnh {
    static partial class GptUpdate {
        internal static bool GameActive {get{return Playing();}}
    }

    // Module commun au solo et au Duo. Aucun chemin ou nom de fichier fourni par le serveur.
    internal static class KitStreamline {
        internal sealed class InUse : IOException {}
        const string Url="https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip";
        // Blocs Deflate de bin/x64 dans le ZIP officiel, hors versions development et debug.
        // Les décalages sont relatifs au premier octet demandé. Voir tests/VerifierStreamline.py.
        const int Start=54977042, Length=6491583, End=Start+Length-1;
        const string RangeHash="d264927f9aadd3d116fd2ae49e52c5d14797dd143dca5b0893087112e38958c2";
        sealed class Plugin {
            internal readonly string Name,Hash;
            internal readonly int Offset,Packed,Size;
            internal Plugin(string name,int offset,int packed,int size,string hash) {
                Name=name;Offset=offset;Packed=packed;Size=size;Hash=hash;
            }
        }
        static readonly Plugin[] Files={
            new Plugin("nvngx_dlssg.dll",0,3740014,7506544,"8d59d49b36410dd6b62fef2503a5871d347415bd85d943fa0848563a95dd50c7"),
            new Plugin("sl.common.dll",3747738,390611,843904,"38eea3b4209afc455636ea372b5933d65fcc13becec6c84d101dcfc4d8648f75"),
            new Plugin("sl.dlss_g.dll",4682875,291415,637056,"3ed9538df724993bea8a050195a6a78b9c8c8a566d5b05ade477aab3c390e90f"),
            new Plugin("sl.interposer.dll",5169357,284521,652928,"b1d7395aebd7b9722841d64dcf7433680020b6a8e421f851c16d5ba0c2182edf"),
            new Plugin("sl.pcl.dll",6143273,167273,360064,"5698c38e722318681f215c9fe68e45b9bedd51378acc699d8eee26e961e57770"),
            new Plugin("sl.reflex.dll",6310597,180986,388736,"443577e869352436ff7ec8f4d9c90418d3e95368436ce219261e0f4f07a38122")
        };

        // L'interface consulte la capacité plusieurs fois par écran. Refaire le contrôle
        // complet à chaque mise à jour, et dès que l'inventaire change entre deux affichages.
        static volatile string verified;
        static bool Valid(string dir,bool force) {
            if(!Directory.Exists(dir))return false;
            Gpt.Plain(Gpt.Root);
            Gpt.Plain(Path.GetDirectoryName(dir));
            Gpt.Plain(dir);
            var contents=new DirectoryInfo(dir).GetFileSystemInfos();
            // Un lien ou un sous-dossier reste bloquant. Les fichiers ordinaires
            // inattendus restent intacts dans la copie .avant-... après réparation.
            if(contents.Any(item=>(item.Attributes&(FileAttributes.Directory|FileAttributes.ReparsePoint))!=0))
                throw new InvalidDataException("Lien ou sous-dossier inattendu dans Streamline.");
            if(contents.Any(item=>!Files.Any(p=>string.Equals(p.Name,item.Name,StringComparison.OrdinalIgnoreCase))))
                return false;
            if(contents.Length!=Files.Length)return false;
            var files=Files.Select(p=>new FileInfo(Path.Combine(dir,p.Name))).ToArray();
            for(int i=0;i<files.Length;i++)if(files[i].Length!=Files[i].Size)return false;
            string stamp=dir+"|"+string.Join("|",files.Select(f=>f.LastWriteTimeUtc.Ticks.ToString()));
            if(!force && verified==stamp)return true;
            if(dir==Gpt.StreamlinePath)verified=null;
            foreach(var p in Files)if(DuoFiles.Hash(Path.Combine(dir,p.Name))!=p.Hash)return false;
            if(dir==Gpt.StreamlinePath)verified=stamp;
            return true;
        }

        internal static bool Ready {
            get {try{return Valid(Gpt.StreamlinePath,false);}catch(Exception){return false;}}
        }
        internal static bool CheckForLaunch() {
            try{return Valid(Gpt.StreamlinePath,true);}catch(Exception){return false;}
        }

        static byte[] Download(GptUpdate.Attempt progress) {
            using(var limit=new CancellationTokenSource(TimeSpan.FromMinutes(2))){
                try {
                    return LireArchive(progress,new DemandeHttp{Position=Start,FinIncluse=End,DelaiMs=45000},limit);
                }catch(Exception e)when(!limit.IsCancellationRequested&&
                    (e is ReseauCoupe||e is System.Net.WebException||e is EndOfStreamException||e is InvalidDataException||e is PlageRefusee)){
                    // Certains réseaux refusent les requêtes partielles. Même URL,
                    // même contrôle du segment et des six empreintes avant installation.
                    progress.Stage="Nouvelle tentative de téléchargement NVIDIA…";
                    return LireArchive(progress,new DemandeHttp{DelaiMs=45000},limit);
                }
            }
        }
        sealed class PlageRefusee:IOException {}
        static byte[] LireArchive(GptUpdate.Attempt progress,DemandeHttp req,CancellationTokenSource limit) {
            using(var r=GptUpdate.OuvrirGithub(new Uri(Url),limit.Token,req)) {
                if(req.Position>0&&(r.Statut==400||r.Statut==416))throw new PlageRefusee();
                if(r.Statut==206) {
                    if(r.Entete("Content-Range")!="bytes "+Start+"-"+End+"/276016170")
                        throw new InvalidDataException("Plage Streamline incorrecte.");
                    var bloc=r.Lire(Length,(n,t)=>progress.Transferred(n,Length));
                    if(bloc.Length!=Length)throw new EndOfStreamException();
                    return bloc;
                }
                // Si le proxy ignore Range, ignorer le début du ZIP et fermer dès le dernier bloc.
                if(r.Statut!=200 || (r.Longueur>=0 && r.Longueur!=276016170))
                    throw new IOException("Archive NVIDIA indisponible.");
                var data=new byte[Length];
                for(int pos=0;pos<=End;) {
                    int skip=pos<Start?Start-pos:0;
                    int n=r.Flux.Read(data,skip>0?0:pos-Start,Math.Min(81920,skip>0?skip:End+1-pos));
                    if(n==0)throw new EndOfStreamException();
                    pos+=n;
                    progress.Transferred(pos,End+1);
                }
                return data;
            }
        }

        static void Extract(byte[] data,string stage) {
            if(data.Length!=Length || !RangeHash.Equals(Hachage.Octets(data),StringComparison.OrdinalIgnoreCase))
                throw new InvalidDataException("Téléchargement Streamline incomplet ou modifié.");
            Gpt.MakeFolder(stage);
            foreach(var p in Files) {
                using(var part=new MemoryStream(data,p.Offset,p.Packed,false))
                using(var input=new DeflateStream(part,CompressionMode.Decompress))
                using(var output=new FileStream(Path.Combine(stage,p.Name),FileMode.CreateNew,FileAccess.Write,FileShare.None))
                    input.CopyTo(output);
            }
            if(!Valid(stage,true))throw new InvalidDataException("Module Streamline non conforme.");
        }

        // L'ancien dossier reste utilisable pendant le transfert. Ne jamais effacer les
        // fichiers du joueur, y compris si le pilote, le réseau ou le disque est indisponible.
        internal static bool Install(GptUpdate.Attempt progress) {
            string target=Gpt.StreamlinePath;
            if(Valid(target,true))return false;
            if(GptUpdate.GameActive)throw new InUse();
            progress.Stage="Téléchargement de NVIDIA DLSS-G…";
            byte[] data=Download(progress);
            progress.Stage="Vérification des six fichiers DLSS-G…";
            string id=Guid.NewGuid().ToString("N"),stage=target+".tmp-"+id,backup=target+".avant-"+id;
            try {
                Extract(data,stage);
                if(Valid(target,true))return false;
                if(GptUpdate.GameActive)throw new InUse();
                bool previous=Directory.Exists(target);
                if(previous)Directory.Move(target,backup);
                try {Directory.Move(stage,target);}
                catch {
                    if(previous && !Directory.Exists(target))Directory.Move(backup,target);
                    throw;
                }
                verified=null;
                return true;
            } finally {
                if(Directory.Exists(stage)) {
                    Gpt.Plain(Path.GetDirectoryName(stage));
                    Gpt.Plain(stage);
                    foreach(var p in Files)File.Delete(Path.Combine(stage,p.Name));
                    Directory.Delete(stage);
                }
            }
        }
    }
}
