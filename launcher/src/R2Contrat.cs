using System;
using System.IO;
using System.Diagnostics;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Security.Cryptography;

namespace Hnh {
    internal static class R2Contrat {
        internal const string Variable="HNH_GPT_C23_CHOIX";
        internal const string Version="1.11.3";
        internal static bool Valide(string s){
            return s!=null && Regex.IsMatch(s,@"\A(?:(?:leger|complet|profond) (?:300|600|900|1800|3600) (?:0|11[2-9]|12[0-2])|court-[ab] 75 117) [XS] (?:dx12|vulkan)\z");
        }
        static void Ecrire(string d,string file,string s){
            using(var f=new FileStream(Path.Combine(d,file),FileMode.CreateNew,FileAccess.Write,FileShare.None)){
                var buf=Encoding.ASCII.GetBytes(s);f.Write(buf,0,buf.Length);
            }
        }
        internal static void Comparer(string prevu,string recu,string etape){
            if(!Valide(prevu)||prevu!=recu)
                throw new IOException("Profil refusé ("+etape+"). Demandé « "+(Valide(prevu)?prevu:"absent ou invalide")+" », reçu « "+(Valide(recu)?recu:"absent ou invalide")+" ». Rétablis le choix dans Performance Hunter.");
        }
        internal static void Enregistrer(string d,string arg,ProcessStartInfo cmd){
            Comparer(arg,arg,"sélection");
            if(cmd.EnvironmentVariables[Hunter23.Ticket]!=Path.GetFileName(d))throw new IOException("Session différente de la sélection.");
            cmd.EnvironmentVariables[Variable]=arg;
            Ecrire(d,"selection-r2.txt",arg);Ecrire(d,"demande.txt",arg);
        }
        internal static void VerifierSelection(string d,string request,string initial){
            Comparer(initial,Hunter23.Read(Path.Combine(d,"selection-r2.txt")),"sélection mémorisée");
            Comparer(initial,request,"commande enfant");
        }
        internal static string Empreinte(string p){
            using(var f=File.OpenRead(p))
            using(var h=SHA256.Create())return BitConverter.ToString(h.ComputeHash(f)).Replace("-","");
        }
        internal static void ComparerAB(string d,string request){
            var tokens=request.Split(' ');
            if(tokens[0]!="court-b")return;
            var p=ProfilHunter.Lire(tokens[3],request,true);
            var dirs=Directory.GetDirectories(ProfilHunter.Racine);
            if(p==null || !p.AValide(dirs))throw new IOException("Le dernier A de cette série et de cette API est incomplet ou absent.");
            string attendu="court-a 75 117 "+tokens[3]+" "+tokens[4];
            var premier=dirs.OrderByDescending(x=>x,StringComparer.Ordinal).First(x=>Hunter23.Read(Path.Combine(x,"selection-r2.txt"))==attendu);
            foreach(string k in new[]{"demandes_image.txt","screen.txt","policy.txt"}){
                string old=Hunter23.Read(Path.Combine(premier,k)),current=Hunter23.Read(Path.Combine(d,k));
                if(old.Length==0 || current!=old)
                    throw new IOException("Comparaison interrompue. Les réglages d’image, l’écran ou le profil matériel diffèrent du témoin A. Rétablis le même contexte ou reprends A.");
            }
        }
        internal static string Preparer(string d,ProcessStartInfo cmd,string request){
            ComparerAB(d,request);
            string[] a=request.Split(' ');bool court=CourtPC43.IsShort(a[0]),b=a[0]=="court-b";
            var env=cmd.EnvironmentVariables;
            env.Remove(Variable);
            if(env["LARP_FRAME_GENERATION"]!="off" || env["HNH_GPT_SERIE"]!=a[3] ||
               env["HNH_C23_GPU_FAMILLES"]!=(b?"1":null) || env["LARP_HNH_C23_CHAIN"]!=(b?"1":null) ||
               env["HNH_C23_GATE"]!=(b?Path.GetFileName(d):null))throw new IOException("Profil "+request+" refusé. Série, génération ou activation des sondes différente.");
            var moteur=court?"PC43-R2-1112":"PC43";
            if(court && (Empreinte(cmd.FileName)!=C23Embarque.Hash ||
                Hunter23.Read(Path.Combine(d,"moteur-r2.txt"))!=C23Embarque.Hash+" "+a[0]+" "+a[3]))throw new IOException("Moteur R2 différent du moteur demandé.");
            var receipt=String.Join("|",new[]{request,Version,moteur,b?"1":"0",C23Embarque.Collector});
            Ecrire(d,"attente-r2.txt",receipt);
            return receipt;
        }
        internal static void Confirmer(string expected,string actual){
            if(expected==actual && expected!=null)return;
            var a=(expected??"").Split('|');var b=(actual??"").Split('|');
            Comparer(a[0],b[0],"confirmation du collecteur");
            string probes=b.Length>3 && (b[3]=="0"||b[3]=="1")?b[3]:"inconnu";
            throw new IOException("Capture "+a[0]+" refusée. Sonde attendue "+a[3]+", reçue "+probes+". Contrôle du collecteur ou du moteur non conforme.");
        }
    }
}