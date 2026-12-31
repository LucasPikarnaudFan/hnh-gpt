// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.Linq;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using O=Hnh.Online;
using Dico=System.Collections.Generic.Dictionary<string,object>;

namespace Hnh {
    // Le HNH Club de ce launcher, ouvert aussi longtemps que lui : un clic par ligne dans un sens, un état par ligne dans l'autre.
    interface ILigneClub {
        bool Finie{get;}
        void Dire(Dico clic);
        Task Fermer();
    }
    // « hnh-online.exe club ». Son entrée se ferme (même si le launcher s'arrête net) : il dit au revoir aux amis, puis finit tout seul.
    sealed class ProgrammeClub : ILigneClub {
        const int Adieux=4500;
        readonly CancellationTokenSource fin=new CancellationTokenSource();
        readonly BlockingCollection<string> clics=new BlockingCollection<string>(256);
        readonly Task travail;
        internal ProgrammeClub(Action<OnlineReponse> recu,Dico accord){
            clics.Add(O.Json(accord));
            travail=Task.Run(()=>Vivre(recu));
        }
        // La première ligne : le relais accepté par le joueur, et si son jeu est ouvert.
        internal static Dico Accord(bool jeu){var d=Invitation1151.Relais();d["jeu"]=jeu;return d;}
        public bool Finie {get{return travail.IsCompleted;}}
        public void Dire(Dico clic){
            if(!fin.IsCancellationRequested)clics.TryAdd(O.Json(clic));
        }
        async Task Vivre(Action<OnlineReponse> recu){
            var psi=new ProcessStartInfo(OnlineFichiers.Programme,"--dossier \""+O.Racine+"\" club"){
                CreateNoWindow=true,UseShellExecute=false,RedirectStandardInput=true,RedirectStandardOutput=true,
                RedirectStandardError=true,StandardOutputEncoding=new UTF8Encoding(false)
            };
            using(var tenu=OnlineFichiers.Tenir(OnlineFichiers.Programme,OnlineEmpreintes.Programme)){
                if(tenu==null||fin.IsCancellationRequested)return;
                using(var p=new Process{StartInfo=psi}){
                    if(!p.Start())return;
                    // (Il attend presque toujours ; le jeu passe avant lui.)
                    try{p.PriorityClass=ProcessPriorityClass.BelowNormal;}catch(InvalidOperationException){}catch(System.ComponentModel.Win32Exception){}
                    p.ErrorDataReceived+=(s,e)=>{};p.BeginErrorReadLine();
                    var ecrit=Task.Factory.StartNew(()=>Ecrire(p),CancellationToken.None,TaskCreationOptions.LongRunning,TaskScheduler.Default);
                    var limite=Apres(Adieux);
                    try{
                        while(true){
                            var lecture=p.StandardOutput.ReadLineAsync();
                            // (Une fois l'entrée fermée, ses derniers mots se lisent sans être dits, et pas plus longtemps que ses adieux.)
                            if(await Task.WhenAny(lecture,limite).ConfigureAwait(false)!=lecture)break;
                            string ligne=await lecture.ConfigureAwait(false);
                            if(ligne==null)break;
                            if(fin.IsCancellationRequested)continue;
                            var r=O.Lire(ligne,1<<20);
                            recu(r);
                            if(!r.Ok)break;
                        }
                    }finally{
                        fin.Cancel();
                        await ecrit.ConfigureAwait(false);
                        if(!p.WaitForExit(Adieux)){
                            try{p.Kill();p.WaitForExit(1500);}catch(InvalidOperationException){}catch(System.ComponentModel.Win32Exception){}
                        }
                    }
                }
            }
        }
        // Finit « ms » après la fermeture, jamais avant.
        async Task Apres(int ms){
            var ferme=new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
            using(fin.Token.Register(()=>ferme.TrySetResult(true)))await ferme.Task.ConfigureAwait(false);
            await Task.Delay(ms).ConfigureAwait(false);
        }
        void Ecrire(Process p){
            try{
                var s=p.StandardInput.BaseStream;
                foreach(string l in clics.GetConsumingEnumerable(fin.Token)){
                    var b=new UTF8Encoding(false).GetBytes(l+"\n");
                    s.Write(b,0,b.Length);s.Flush();
                }
            }catch(OperationCanceledException){}catch(System.IO.IOException){}catch(ObjectDisposedException){}
            try{p.StandardInput.Close();}catch(System.IO.IOException){}catch(ObjectDisposedException){}
        }
        public async Task Fermer(){
            fin.Cancel();
            try{await travail.ConfigureAwait(false);}catch(Exception){}
        }
    }

    // ---------- Ce que le Club dit ----------

    class JoueurClub {
        internal string Id="",Repere="",Nom="";
        // Tant que son vrai nom n'est pas arrivé, son repère en tient lieu.
        internal string NomVu {get{return Nom.Length==0||Nom.StartsWith("Joueur ",StringComparison.Ordinal)&&String.Equals(Nom.Substring(7),Repere,StringComparison.OrdinalIgnoreCase)?Langue.L("Joueur ","Player ")+Repere.ToUpperInvariant():Nom;}}
        internal static T Lire<T>(object o) where T:JoueurClub,new(){
            string id=O.Mot(o,"id");
            return Invitation1151.Identifiant(id)?new T{Id=id,Repere=Invitation1151.Lisible(O.Mot(o,"repere")),Nom=Invitation1151.Lisible(O.Mot(o,"nom"))}:null;
        }
    }
    sealed class AmiClub : JoueurClub {
        internal string Etat="absent",Partie="aucune";      // absent, launcher, en_jeu, dans_la_partie ; aucune, ouverte, pleine
        internal int Joueurs;
        internal long Depuis;                               // secondes depuis 1970 ; 0 : jamais vu
        internal bool Rejoindre,Attente,AutreVersion,PlusAncien;     // PlusAncien : c'est à lui de mettre à jour, sinon à moi
        internal bool Present {get{return Etat!="absent";}}
        internal bool AvecMoi {get{return Etat=="dans_la_partie";}}
        // Bleu dans son launcher, vert en jeu, vide absent : comme dans le menu F4.
        internal string Couleur {get{return Etat=="absent"?"":Etat=="launcher"?"Accent":"Bon";}}
        internal string Phrase(DateTime utc){
            if(Attente)return Langue.L("Demande envoyée. Il doit t’ajouter aussi.","Request sent. They need to add you too.");
            string duree=Duree(Depuis,utc);
            if(Etat=="absent")return duree.Length==0?Langue.L("Absent","Away"):Langue.L("Vu il y a "+duree,"Seen "+duree+" ago");
            if(AvecMoi)return Langue.L("Dans ta partie","In your session");
            string mot=Etat=="launcher"?Langue.L("Connecté","Online"):Partie=="ouverte"?Langue.L("Partie ouverte","Open session"):Partie=="pleine"?Langue.L("Partie pleine","Full session"):Langue.L("En jeu","Playing");
            if(Etat!="launcher"&&Partie!="aucune"&&Joueurs>0)mot+=" · "+Club1160.Joueurs(Joueurs);
            // Toujours dit, avec ce qu'il faut faire : sans cela, « Inviter » manque à côté de son nom et rien n'explique pourquoi.
            if(AutreVersion)return mot+" · "+(PlusAncien?Langue.L("son HNH est plus ancien : demande-lui de le mettre à jour","their HNH is older: ask them to update it"):
                Langue.L("ton HNH est plus ancien : mets-le à jour","your HNH is older: update it"));
            return duree.Length==0?mot:mot+(mot.Contains("·")?" · ":" ")+Langue.L("depuis ","for ")+duree;
        }
        internal static string Duree(long depuis,DateTime utc){
            if(depuis<=0)return "";
            double s=(utc-new DateTime(1970,1,1,0,0,0,DateTimeKind.Utc)).TotalSeconds-depuis;
            if(s<60)return "";
            int n=(int)(s<3600?s/60:s<86400?s/3600:s/86400);
            return s<3600?n+" min":s<86400?n+" h":n+Langue.L(n>1?" jours":" jour",n>1?" days":" day");
        }
    }
    sealed class InvitationClub : JoueurClub {
        internal bool Recue;
        internal string Etat="",Fr="",En="";                // attend, acceptee, refusee, expiree, echec
        internal bool Attend {get{return Etat=="attend";}}
        internal string Phrase {get{return Langue.L(Fr,En);}}
    }
    sealed class EtatClub {
        internal JoueurClub Moi;
        internal bool Visible,EnLigne,Hote,JeuTient,JeuPresent;
        internal readonly List<AmiClub> Amis=new List<AmiClub>();
        internal readonly List<JoueurClub> Demandes=new List<JoueurClub>(),Rencontres=new List<JoueurClub>();
        internal readonly List<InvitationClub> Invitations=new List<InvitationClub>();
        internal AmiClub Ami(string id){return Amis.FirstOrDefault(a=>String.Equals(a.Id,id,StringComparison.OrdinalIgnoreCase));}
        internal InvitationClub Envoyee(string id){return Invitations.FirstOrDefault(i=>!i.Recue&&String.Equals(i.Id,id,StringComparison.OrdinalIgnoreCase));}
        internal IEnumerable<InvitationClub> Recues {get{return Invitations.Where(i=>i.Recue&&i.Attend);}}
        internal static EtatClub Lire(object r){
            var e=new EtatClub{Visible=O.Oui(r,"visible"),EnLigne=O.Oui(r,"en_ligne"),Hote=O.Oui(r,"hote"),JeuTient=O.Oui(r,"jeu_tient"),JeuPresent=O.Oui(r,"jeu_present"),
                Moi=JoueurClub.Lire<JoueurClub>(O.Valeur(r,"moi"))};
            foreach(var o in O.Liste(r,"amis")){
                var a=JoueurClub.Lire<AmiClub>(o);
                if(a==null)continue;
                string etat=O.Mot(o,"etat"),partie=O.Mot(o,"partie");
                a.Etat=etat=="launcher"||etat=="en_jeu"||etat=="dans_la_partie"?etat:"absent";
                a.Partie=partie=="ouverte"||partie=="pleine"?partie:"aucune";
                Int32.TryParse(O.Mot(o,"joueurs"),NumberStyles.None,CultureInfo.InvariantCulture,out a.Joueurs);
                Int64.TryParse(O.Mot(o,"depuis"),NumberStyles.None,CultureInfo.InvariantCulture,out a.Depuis);
                a.Rejoindre=O.Oui(o,"rejoindre");a.Attente=O.Oui(o,"attente");a.AutreVersion=O.Oui(o,"autre_version");a.PlusAncien=O.Oui(o,"plus_ancien");
                e.Amis.Add(a);
            }
            e.Demandes.AddRange(O.Liste(r,"demandes").Select(JoueurClub.Lire<JoueurClub>).Where(j=>j!=null));
            e.Rencontres.AddRange(O.Liste(r,"rencontres").Select(JoueurClub.Lire<JoueurClub>).Where(j=>j!=null));
            foreach(var o in O.Liste(r,"invitations")){
                var i=JoueurClub.Lire<InvitationClub>(o);
                if(i==null)continue;
                i.Recue=O.Mot(o,"sens")=="recue";i.Etat=O.Mot(o,"etat");i.Fr=O.Mot(o,"fr");i.En=O.Mot(o,"en");
                e.Invitations.Add(i);
            }
            return e;
        }
    }
}
