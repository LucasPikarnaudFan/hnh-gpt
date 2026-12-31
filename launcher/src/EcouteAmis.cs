// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Diagnostics;
using System.Collections.Generic;
using System.Text.RegularExpressions;
using System.Threading;
using System.Threading.Tasks;
using O=Hnh.Online;
using Dico=System.Collections.Generic.Dictionary<string,object>;

namespace Hnh {
    internal sealed class Invitation1151 {
        internal readonly string Id,Nom,Code;
        internal readonly DateTime Limite;
        internal Invitation1151(string id,string nom,string code,double secondes=90){
            Id=id;Nom=nom;Code=code;Limite=DateTime.UtcNow.AddSeconds(secondes);
        }
        internal static bool Identifiant(string id){
            return id!=null&&Regex.IsMatch(id,@"\A[0-9a-fA-F]{64}\z");
        }
        internal static string Lisible(string nom){
            return new string((nom??"").Where(c=>!Char.IsControl(c)&&
                Char.GetUnicodeCategory(c)!=System.Globalization.UnicodeCategory.Format).Take(48).ToArray()).Trim();
        }
        internal static Invitation1151 Decoder(object r){
            if(O.Mot(r,"etat")!="invitation")return null;
            string id=O.Mot(r,"id"),nom=Lisible(O.Mot(r,"nom")),code=O.Valeur(r,"code") as string;
            if(!Identifiant(id)||nom==""||code==null||!Regex.IsMatch(code,@"\AHNH1[0-9A-HJKMNP-TV-Z]{60,508}\z"))return null;
            return new Invitation1151(id,nom,code);
        }
        internal static Dico Relais(){
            return new Dico{{"chemin","relais"},{"relais",OnlineRapide.Relais},{"accord",true}};
        }
        internal static Dictionary<string,string> Carnet(object r){
            var liste=new Dictionary<string,string>(StringComparer.OrdinalIgnoreCase);
            var bloques=new HashSet<string>((O.Valeur(r,"bloques") as System.Collections.IEnumerable??new object[0]).Cast<object>().Take(1024).Select(a=>O.Mot(a,"id")),StringComparer.OrdinalIgnoreCase);
            foreach(var ami in O.Liste(r,"amis")){
                string id=O.Mot(ami,"id"),nom=Lisible(O.Mot(ami,"nom"));
                if(Identifiant(id)&&nom!=""&&!bloques.Contains(id)&&!O.Oui(ami,"bloque")&&liste.Count<256)liste[id]=nom;
            }
            return liste;
        }
        internal static Dictionary<string,string> Amis(){
            var amis=O.Outil.Appeler("amis",null);
            return Carnet(amis.Ok?amis.R:null);
        }
        internal static string DemandeF4(string chemin){
            if(String.IsNullOrEmpty(chemin))return "";
            string f=chemin+".inviter";
            if(!File.Exists(f))return "";
            try{
                if(!DetectionLocale.Local(f)||new FileInfo(f).Length>70)return "";
                string valeur=File.ReadAllText(f,Encoding.UTF8).Trim();
                File.Delete(f);
                return valeur=="ami"||Identifiant(valeur)?valeur:"";
            }catch(IOException){return "";}catch(UnauthorizedAccessException){return "";}
        }
        // F4 utilise | comme séparateur et refuse les caractères de formatage.
        // Seule l'étiquette visible change, jamais l'identifiant ni le carnet.
        internal static string NomF4(string nom){
            var s=Lisible(nom);var b=new StringBuilder();int n=0;
            for(int i=0;i<s.Length&&n<36;i++){
                if(Char.IsSurrogate(s,i)&&!Char.IsSurrogatePair(s,i))continue;
                int c=Char.ConvertToUtf32(s,i);
                if(c>65535)i++;
                if(c>=0xE0000||c>=0xFE00&&c<=0xFE0F||c>=0x2028&&c<=0x202E||
                    c>=0x2060&&c<=0x206F||c>=0x200B&&c<=0x200F)continue;
                b.Append(c=='|'?"·":Char.ConvertFromUtf32(c));n++;
            }
            return b.ToString().Trim().Length==0?"HNH":b.ToString().Trim();
        }
        internal static void PoserAmis(string chemin,Dictionary<string,string> amis){
            if(String.IsNullOrEmpty(chemin)||!DetectionLocale.Local(Path.GetDirectoryName(chemin)))return;
            string contenu=String.Join("\n",amis.Where(x=>Identifiant(x.Key)).Take(64).Select(x=>x.Key+"\t"+NomF4(x.Value)));
            Gpt.Atomic(chemin+".amis",new UTF8Encoding(false).GetBytes(contenu));
        }
    }

    // Le launcher n'écoute que sur accord et cède le point d'accès au jeu avant la connexion.
    internal sealed class EcouteAmis {
        readonly CancellationTokenSource fin=new CancellationTokenSource();
        internal readonly Task Travail;
        internal EcouteAmis(Action<object> message,Dico reglage=null){
            Travail=Task.Run(()=>Recevoir(message,reglage??Invitation1151.Relais()));
        }
        async Task Recevoir(Action<object> message,Dico reglage) {
            var psi=new ProcessStartInfo(OnlineFichiers.Programme,"--dossier \""+O.Racine+"\" invitations-ecouter"){
                CreateNoWindow=true,UseShellExecute=false,RedirectStandardInput=true,RedirectStandardOutput=true,
                RedirectStandardError=true,StandardOutputEncoding=new UTF8Encoding(false)
            };
            using(var tenu=OnlineFichiers.Tenir(OnlineFichiers.Programme,OnlineEmpreintes.Programme)){
                if(tenu==null||fin.IsCancellationRequested)return;
                using(var p=new Process{StartInfo=psi}){
                    if(!p.Start())return;
                    p.ErrorDataReceived+=(s,e)=>{};p.BeginErrorReadLine();
                    var arret=new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
                    using(fin.Token.Register(()=>{arret.TrySetResult(true);try{p.StandardInput.Close();}catch(Exception){}})){
                        try{
                            var b=new UTF8Encoding(false).GetBytes(O.Json(reglage)+"\n");
                            p.StandardInput.BaseStream.Write(b,0,b.Length);
                            p.StandardInput.BaseStream.Flush();
                            while(!fin.IsCancellationRequested){
                                var lecture=p.StandardOutput.ReadLineAsync();
                                if(await Task.WhenAny(lecture,arret.Task).ConfigureAwait(false)!=lecture)break;
                                string ligne=await lecture.ConfigureAwait(false);
                                if(ligne==null||fin.IsCancellationRequested)break;
                                var r=O.Lire(ligne,8192);
                                if(!r.Ok||O.Mot(r.R,"etat")=="arret")break;
                                message(r.R);
                            }
                        } finally{
                            try{p.StandardInput.Close();}catch(Exception){}
                            if(!p.WaitForExit(4500)){
                                try{p.Kill();p.WaitForExit(1500);}catch(InvalidOperationException){}
                            }
                        }
                    }
                }
            }
        }
        internal async Task Fermer(){
            fin.Cancel();
            // Une lecture de ligne peut encore attendre l'arrêt du relais.
            try{await Travail.ConfigureAwait(false);}catch(Exception){}
        }
    }
}