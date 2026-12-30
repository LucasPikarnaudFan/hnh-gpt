using System;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Threading;
using System.Text;
using System.Security.Cryptography;

namespace Hnh {
    static partial class Gpt {
        internal const string Base076 = "D376C651BDFCD94EBFBAF88AAA74E6BFAB4D647C64CFFA63F4DB48ED0C791CF0";
        internal const string CoreHash = "70A6D47D335B4A15180544C01A35B84474522A369DC582D85FE057313A3AEAA0";
        internal static string EngineDir {get{return Path.Combine(Root,"moteurs-gpt",PaquetPublic.Sha.Substring(0,16),"VODKA");}}
        internal static string CoreFile {get{return Path.Combine(EngineDir,"D3D12","D3D12Core.dll");}}
        internal static string EngineStatus = "";
        internal static bool BaseKnown(string sha) {
            return String.Equals(sha,PaquetPublic.Sha,StringComparison.OrdinalIgnoreCase) || String.Equals(sha,Hash,StringComparison.OrdinalIgnoreCase) || String.Equals(sha,Base076,StringComparison.OrdinalIgnoreCase);
        }
        internal static void Plain(string file) {
            if ((File.GetAttributes(file) & FileAttributes.ReparsePoint)!=0) throw new IOException("Lien refusé dans le dossier du moteur.");
        }
        internal static void MakeFolder(string dir) {
            var parent = Directory.GetParent(dir);
            if(parent!=null) MakeFolder(parent.FullName);
            if(!Directory.Exists(dir)) Directory.CreateDirectory(dir);
            Plain(dir);
        }
        internal static void CheckEmbedded() {
            CheckR2();
            KitMods.Verifier();
            OnlineFichiers.VerifierPaquet();
            AssociationLocale.Rendu(null,CancellationToken.None);
            var app=Assembly.GetExecutingAssembly();
            using(var src=app.GetManifestResourceStream("solo-r4.gz"))
            using(var gz=new GZipStream(src,CompressionMode.Decompress))
            using(var h=SHA256.Create()){
                if(BitConverter.ToString(h.ComputeHash(gz)).Replace("-","")!=PaquetPublic.R4)
                    throw new InvalidDataException("Moteur R4 intégré non conforme.");
                foreach(var row in PaquetPublic.ProgrammesR4){
                    using(var shader=app.GetManifestResourceStream("r4."+row.Substring(66))){
                        if(shader==null||BitConverter.ToString(h.ComputeHash(shader)).Replace("-","")!=row.Substring(0,64))
                            throw new InvalidDataException("Programme graphique R4 non conforme.");
                    }
                }
            }
            using(var src=Assembly.GetExecutingAssembly().GetManifestResourceStream("moteur.gz"))
            using(var gz=new GZipStream(src,CompressionMode.Decompress))
            using(var h=SHA256.Create()){
                if(BitConverter.ToString(h.ComputeHash(gz)).Replace("-","")!=LabHash)throw new InvalidDataException("Moteur intégré non conforme.");
            }
        }
        internal static void MoteurIntegre(string bin){
            InstallVerified(Path.Combine(bin,"vodka.exe"),PaquetPublic.Sha,()=>new GZipStream(
                Assembly.GetExecutingAssembly().GetManifestResourceStream("moteur.gz"),CompressionMode.Decompress));
        }
        static void InstallVerified(string file, string sha, Func<Stream> source) {
            MakeFolder(Path.GetDirectoryName(file));
            if(File.Exists(file)) {
                Plain(file);
                if(Digest(file)==sha) return;
            }
            string temp=Path.Combine(Path.GetDirectoryName(file),Guid.NewGuid().ToString("N")+".tmp");
            try {
                using(var input=source())
                using(var output=new FileStream(temp,FileMode.CreateNew,FileAccess.Write,FileShare.None)){
                    input.CopyTo(output);output.Flush(true);
                }
                if(Digest(temp)!=sha)throw new InvalidDataException("Empreinte invalide pour "+Path.GetFileName(file)+".");
                if(LancementVodka.VodkaTourne())throw new IOException("Ferme la partie puis relance HNH GPT.");
                GptUpdate.Swap(temp,file);
            } finally {if(File.Exists(temp)) File.Delete(temp);}
        }
        // Même moteur signé pour le solo et le salon R3. Le chemin dépend de
        // l'empreinte pour conserver les profils utilisés avant une mise à jour.
        internal static string R3Exe {get{return Path.Combine(Root,"moteurs-gpt",PaquetPublic.R3.Substring(0,16),"VODKA","vodka.exe");}}
        internal static void InstallR3() {
            InstallVerified(R3Exe,PaquetPublic.R3,()=>new GZipStream(Assembly.GetExecutingAssembly()
                .GetManifestResourceStream("duo-43r3.gz"),CompressionMode.Decompress));
        }
        internal static string R4Exe {get{return Path.Combine(Root,"moteurs-gpt",PaquetPublic.R4.Substring(0,16),"VODKA","vodka.exe");}}
        internal static void InstallR4() {
            InstallVerified(R4Exe,PaquetPublic.R4,()=>new GZipStream(Assembly.GetExecutingAssembly()
                .GetManifestResourceStream("solo-r4.gz"),CompressionMode.Decompress));
            InstallR4Shaders(Path.GetDirectoryName(R4Exe));
        }
        static void InstallR4Shaders(string bin) {
            foreach(var row in PaquetPublic.ProgrammesR4){
                var name=row.Substring(66);
                InstallVerified(Path.Combine(bin,"shader-replace",name),row.Substring(0,64),
                    ()=>Assembly.GetExecutingAssembly().GetManifestResourceStream("r4."+name));
            }
        }
        internal static void PrepareEngine(string profile) {
            if(LancementVodka.VodkaTourne()) {EngineStatus="Moteur en cours d’utilisation.";return;}
            InstallVerified(LabExe,LabHash,()=>new GZipStream(Assembly.GetExecutingAssembly()
                .GetManifestResourceStream("moteur.gz"),CompressionMode.Decompress));
            InstallR3();
            InstallR4();
            if(!Exists(profile)) {EngineStatus="Moteur installé. Détection du jeu dans « Paramètres » → « Version du jeu ».";return;}
            // Seul le composant Direct3D déjà présent chez le joueur est recopié à côté du moteur.
            string local=Path.Combine(Pack(profile),"VODKA","D3D12","D3D12Core.dll");
            InstallVerified(CoreFile,CoreHash,()=>{Plain(local);return File.OpenRead(local);});
            EngineStatus=File.Exists(Path.Combine(Pack(profile),"lot2-original"))?
                "Moteur GPT installé. Le profil utilise le moteur d’origine.":"Moteur GPT installé et vérifié.";
        }
    }

    static partial class GptUpdate {
        // Téléchargement anonyme. Chaque redirection passe aussi par le contrôle HTTPS de Http.
        static byte[] PublicAsset(string path, int max, Action<long,long> progress=null) {
            return LireGithub(new Uri(Gpt.Repo+"/releases/"+path),max,progress);
        }
        internal static ReponseHttp OuvrirGithub(Uri start,CancellationToken arret,DemandeHttp demande=null) {
            return Http.Suivre(start,demande??new DemandeHttp(),arret,u=>{
                if(u.Scheme!=Uri.UriSchemeHttps || !u.IsDefaultPort || !string.IsNullOrEmpty(u.UserInfo) ||
                   !(u.Host=="github.com" || u.Host.EndsWith(".githubusercontent.com",StringComparison.OrdinalIgnoreCase)))
                    throw new InvalidDataException("Adresse de téléchargement refusée.");
            });
        }
        static byte[] LireGithub(Uri start,int max,Action<long,long> progress) {
            using(var timer=new CancellationTokenSource(TimeSpan.FromSeconds(max<1024?25:180)))
            using(var r=OuvrirGithub(start,timer.Token)){
                if(r.Statut!=200)throw new IOException("GitHub indisponible ("+r.Statut+").");
                var data=r.Lire(max,progress);
                if(data.Length==0 || (r.Longueur>=0 && data.Length!=r.Longueur))throw new InvalidDataException();
                return data;
            }
        }
        static string LatestTag() {
            return Encoding.ASCII.GetString(PublicAsset("latest/download/version.txt",64)).TrimEnd('\r','\n');
        }
        static void Download(string dir, string tag, bool signatureOnly) {
            DownloadPackage(dir,tag,signatureOnly,null);
        }
        static void DownloadPackage(string dir,string tag,bool signatureOnly,Attempt attempt) {
            if(ParseTag(tag)==null)throw new InvalidDataException();
            string path="download/"+tag+"/"+Asset;
            var sig=PublicAsset(path+".sig",512);
            if(sig.Length!=384)throw new InvalidDataException();
            Create(Path.Combine(dir,Asset+".sig"),sig);
            if(!signatureOnly) {
                if(attempt!=null)attempt.Stage="Téléchargement de "+tag;
                var data=PublicAsset(path,256*1024*1024,attempt==null?null:new Action<long,long>(attempt.Transferred));
                Create(Path.Combine(dir,Asset),data);
            }
        }
        static void Create(string file,byte[] bytes) {
            using(var f=new FileStream(file,FileMode.CreateNew,FileAccess.Write,FileShare.None)) {
                f.Write(bytes,0,bytes.Length);f.Flush(true);
            }
        }
    }
}
