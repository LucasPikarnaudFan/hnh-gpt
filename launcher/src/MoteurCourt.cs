// HNH C23 R2 · binaire exclusivement pour les deux captures courtes
using System;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Security.Cryptography;
using System.Threading;
using System.Diagnostics;
using System.Text;
namespace Hnh {
    static partial class Gpt {
        internal const string R2Name="vodka-hnh-c23r2";
        static Stream SourceR2(){
            var s=Assembly.GetExecutingAssembly().GetManifestResourceStream("c23r2.gz");
            if(s==null)throw new IOException("Moteur C23 R2 absent du paquet.");
            return new GZipStream(s,CompressionMode.Decompress);
        }
        internal static void CheckR2(){
            using(var src=SourceR2())
            using(var h=SHA256.Create()){
                if(BitConverter.ToString(h.ComputeHash(src)).Replace("-","")!=C23Embarque.Hash)
                    throw new InvalidDataException("Moteur de test R2 non conforme.");
            }
            using(var s=Assembly.GetExecutingAssembly().GetManifestResourceStream("hunter.pyz"))
            using(var h=SHA256.Create()){
                if(s==null||BitConverter.ToString(h.ComputeHash(s)).Replace("-","")!=C23Embarque.Collector)
                    throw new InvalidDataException("Collecteur de test R2 non conforme.");
            }
        }
        internal static string MaterializeR2(string bin) {
            var dir=Path.GetFullPath(bin);
            var file=Path.Combine(dir,R2Name+".exe");
            if(File.Exists(file)){
                Plain(file);
                if(Digest(file)!=C23Embarque.Hash)
                    throw new IOException("Le moteur court présent est différent. Aucun fichier remplacé.");
            }
            InstallVerified(file,C23Embarque.Hash,SourceR2);
            return file;
        }
    }
    static class CourtPC43 {
        internal static bool IsShort(string level){return level=="court-a"||level=="court-b";}
        internal static void Set(ProcessStartInfo cmd,PaquetVodka p,string session,string level,bool bench){
            if(!IsShort(level))return;
            if(!Hunter23.ProbesReady||!Chemins.Memes(cmd.FileName,p.Exe)||!Chemins.Memes(cmd.WorkingDirectory,p.Bin))
                throw new IOException("Préparation du moteur R2 refusée.");
            var env=cmd.EnvironmentVariables;
            if(!bench){
                if(!Chemins.Memes(p.Dossier,Commun43.Workspace)||
                    !Chemins.Memes(env["LARP_CACHE_DIR"],Path.Combine(p.Dossier,"cache"))||
                    !Chemins.Memes(env["LARP_DATA_DIR"],Path.Combine(p.Dossier,"mesure-"+Path.GetFileName(session))))
                    throw new IOException("Isolation des profils ou du cache indisponible.");
            }
            if(env["LARP_FRAME_GENERATION"]!="off" || env["LARP_CARD_TIMES"]!="echantillon:240" ||
                env["LARP_HNH_C27_PREP"]!="16" || env["LARP_HNH_C21_GPU_GAPS"]!="1" ||
                env["LARP_NO_MODS"]!="1" || env["HNH_GPT_1942_MODE"]!="solo" ||
                env["HNH_GPT_SERIE"]!=C1927.Platform)
                throw new IOException("Sélection du test court incohérente.");
            bool on=level=="court-b";
            if(env["HNH_C23_GATE"]!=(on?Path.GetFileName(session):null)||
               env["HNH_C23_GPU_FAMILLES"]!=(on?"1":null)||env["LARP_HNH_C23_CHAIN"]!=(on?"1":null))
                throw new IOException("Incohérence de la sonde R2.");
            cmd.FileName=Gpt.MaterializeR2(bench?Path.Combine(session,"R2"):p.Bin);
            File.WriteAllText(Path.Combine(session,"moteur-r2.txt"),C23Embarque.Hash+" "+level+" "+C1927.Platform,Encoding.ASCII);
        }
        internal static void CheckCopy(string source,string target){
            if(new FileInfo(source).Length!=new FileInfo(target).Length||
                Hachage.Fichier(source,null,CancellationToken.None)!=Hachage.Fichier(target,null,CancellationToken.None))
                throw new IOException("Copie de progression non conforme. Lancement annulé.");
        }
    }
}