// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using O = Hnh.Online;
using Dico = System.Collections.Generic.Dictionary<string, object>;

namespace Hnh {
    // Un refus du service, avec son code : la zone d'état du Club sait alors quel bouton montrer.
    sealed class RefusClub : IOException {
        internal readonly string Code;
        internal RefusClub(OnlineReponse r):base(r!=null&&r.Texte.Length>0?r.Texte:Langue.L("HNH Online ne répond pas.","HNH Online did not respond.")){Code=r==null?"":r.Code;}
        internal RefusClub(string code,string phrase):base(phrase){Code=code;}
    }
    // Tous la même version : le numéro du launcher, puis la marque de ce que le jeu charge en ligne (moteur, réseau, menu). Deux fichiers
    // qui portent le même numéro sans être les mêmes ne jouent pas ensemble non plus. « 1.17.0-3fa2b1c4 » ; rien d'autre ne part.
    static class Edition1170 {
        static string L(string fr,string en){return Langue.L(fr,en);}
        static string moi;
        internal static string Moi {get{return moi??(moi=Appli.VersionTexte+"-"+Marque(EmpreinteXS.Moteur+OnlineEmpreintes.Bibliotheque+
            PaquetPublic.Mods.Where(m=>m.EndsWith("/trainer.asi",StringComparison.OrdinalIgnoreCase)).Select(m=>m.Substring(0,64)).FirstOrDefault()));}}
        static string Marque(string empreintes){
            using(var sha=System.Security.Cryptography.SHA256.Create())
                return BitConverter.ToString(sha.ComputeHash(System.Text.Encoding.ASCII.GetBytes(empreintes.ToUpperInvariant())),0,4).Replace("-","").ToLowerInvariant();
        }
        static Version Numero(string edition){
            Version v;
            string t=(edition??"").Split('-')[0];
            return Version.TryParse(t,out v)&&v.Build>=0?new Version(v.Major,v.Minor,v.Build):null;
        }
        // Ce que répond l'autre PC, avant même sa fiche. Il sait souvent qui est en retard ; un HNH d'avant la 1.17 se reconnaît à sa phrase.
        internal static RefusClub Refuser(string recu){
            recu=recu??"";
            if(recu.Contains("HNH de l'hôte est plus ancien")||recu.Contains("n'a pas la même version de HNH Online que toi"))return Comparer("2.0.0");
            if(recu.Contains("Ton HNH est plus ancien"))return new RefusClub("version",L("Ton HNH est plus ancien que celui de ton ami. Mets ton launcher à jour, puis rejoins-le.","Your HNH is older than your friend’s. Update your launcher, then join them."));
            return Comparer("");
        }
        // Le refus, ou null quand les deux vont ensemble. Il dit qui doit mettre à jour : le bouton n'est pas le même.
        internal static RefusClub Comparer(string autre,string ici=null){
            ici=ici??Moi;
            autre=(autre??"").Trim();
            if(String.Equals(autre,ici,StringComparison.OrdinalIgnoreCase))return null;
            Version a=Numero(autre),m=Numero(ici);
            // (Jusqu'à la 1.16.1, tous les launchers annonçaient « 2.0.0 », le numéro de leur service.)
            bool avant=autre=="2.0.0";
            if(a==null||m==null)return new RefusClub("version",L("Vos deux HNH n’ont pas la même version. Mettez vos deux launchers à jour, puis réessayez.","You two have different HNH versions. Update both launchers, then try again."));
            if(!avant&&a>m)return new RefusClub("version",L("Ton HNH est en version "+m+", celui de ton ami en "+a+". Mets ton launcher à jour, puis rejoins-le.","Your HNH is version "+m+", your friend’s is "+a+". Update your launcher, then join them."));
            if(avant||a<m)return new RefusClub("version.ami",L("Ton HNH est en version "+m+", celui de ton ami est plus ancien"+(avant?"":" ("+a+")")+". Demande-lui de mettre son launcher à jour, puis réessaie.","Your HNH is version "+m+", your friend’s is older"+(avant?"":" ("+a+")")+". Ask them to update their launcher, then try again."));
            return new RefusClub("version.ami",L("Vous avez tous les deux HNH "+m+", mais pas les mêmes fichiers. Prenez le même launcher, puis réessayez.","You both have HNH "+m+", but not the same files. Use the same launcher, then try again."));
        }
    }
    // Ces commandes partent exclusivement du clic sur l'un des deux boutons du relais.
    // Les options avancées ne changent jamais la destination d'un clic rapide.
    static class OnlineRapide {
        internal const string Relais="https://euc1-1.relay.n0.iroh.link/";
        static string L(string fr,string en){return Langue.L(fr,en);}
        static void Exiger(bool ok,string fr,string en){
            if(!ok)throw new IOException(L(fr,en));
        }
        static Dico ViaRelais(){
            return new Dico{{"chemin","relais"},{"relais",Relais},{"accord",true}};
        }
        internal static string Nettoyer(string texte){
            return new string((texte??"").Where(c=>!Char.IsWhiteSpace(c)&&c!='-').ToArray());
        }
        internal static string Nom(string nom){
            nom=(nom??"").Trim();
            if(nom.Length==0)nom=L("Joueur","Player");
            string s=L("Partie de ","Session of ")+nom;
            // Le contrat compte les scalaires Unicode, pas les unités UTF-16.
            int i=0;
            for(int n=0;i<s.Length&&n<24;n++)i+=Char.IsSurrogatePair(s,i)?2:1;
            return s.Substring(0,i).TrimEnd();
        }
        static string Texte(object o,string cle){return (O.Valeur(o,cle) as string??"").Trim();}
        internal static bool Compatible(object valeur){
            // La liste d'affichage du launcher est tronquée. Ici, vérifier chaque ligne.
            var lignes=valeur as IList;
            return lignes!=null&&lignes.Cast<object>().All(l=>Object.Equals(O.Valeur(l,"bloque"),false));
        }
        static string Actif(object valeur){
            var liste=valeur as IList;
            if(liste!=null){
                var actifs=liste.Cast<object>().Where(p=>O.Oui(p,"actif")).Take(2).ToList();
                if(actifs.Count==1)return Texte(actifs[0],"nom");
            }
            return "";
        }

        static string SansMods(object valeur){
            var liste=valeur as IList;
            var p=liste==null?null:liste.Cast<object>().FirstOrDefault(x=>O.Oui(x,"sans_mods"));
            return p==null?"":Texte(p,"nom");
        }

        // L'outil vérifie ses propres règles et active le profil seulement à l'ordre final.
        // On ne télécharge aucun mod et on n'accepte jamais un profil incomplet.
        // « dire » : ce que le joueur doit savoir sans rien avoir à faire.
        internal static async Task<string> Preparer(bool hote,string code,Func<string,Dico,Task<object>> demander,Action<string> dire=null){
            code=Nettoyer(code);
            Exiger(hote||(code.Length>4&&code.Length<=512&&code.StartsWith("HNH1",StringComparison.OrdinalIgnoreCase)),
                "Colle le code HNH complet envoyé par ton ami.","Paste the full HNH code from your friend.");
            var profils=await demander("profils",null);
            string profil=Actif(profils);
            Exiger(profil.Length>0,"Choisis un profil dans Plus de réglages.","Choose a profile in More settings.");
            var args=ViaRelais();
            if(hote){
                var moi=await demander("moi",null);
                Exiger(moi is Dico,"Impossible de lire ton personnage.","Your character could not be read.");
                args["nom"]=Nom(Texte(moi,"nom"));
                args["genre"]="code";
                args["places"]=4;
                args["regles"]=new Dico{{"combat","tir_allie"},{"passif_permis",true}};
            }else{
                var voir=ViaRelais();
                voir["code"]=code;
                var fiche=await demander("fiche",voir);
                int ici, places;
                bool valide=Int32.TryParse(O.Mot(fiche,"presents"),NumberStyles.None,CultureInfo.InvariantCulture,out ici);
                valide&=Int32.TryParse(O.Mot(fiche,"places"),NumberStyles.None,CultureInfo.InvariantCulture,out places);
                var exigences=O.Valeur(fiche,"exigences") as Dico;
                Exiger(valide&&ici>=1&&ici<=places&&places>=2&&places<=4&&exigences!=null&&
                    O.Valeur(exigences,"mods") is IList&&Texte(exigences,"jeu").Length!=0&&Texte(exigences,"hnh").Length!=0,
                    "La fiche de cette partie est incomplète.","Incomplete session details.");
                // Avant tout le reste : deux versions différentes ne jouent pas ensemble, et le jeu n'a pas encore démarré.
                var refus=Edition1170.Comparer(Texte(exigences,"hnh"));
                if(refus!=null)throw refus;
                Exiger(ici<places,"La partie est pleine.","The session is full.");
                var prep=await demander("exigences-preparer",new Dico{{"exigences",exigences},{"profil",profil}});
                profil=Texte(prep,"profil");
                Exiger(profil.Length>0&&Compatible(O.Valeur(prep,"a_faire")),
                    "Le profil n’est pas prêt. Ouvre Plus de réglages → Rejoindre pour voir ce qui manque.",
                    "The profile is not ready. Open More settings → Join to see what’s missing.");
                var controle=await demander("exigences-comparer",new Dico{{"exigences",exigences},{"profil",profil}});
                Exiger(Compatible(controle),"Le profil préparé ne correspond pas à la partie. Vérifie-le dans Plus de réglages.",
                    "The prepared profile does not match the session. Check it in More settings.");
                args["exigences"]=exigences;
                args["code"]=code;
            }
            args["profil"]=profil;
            if(!hote)return Texte(await demander("ordre-rejoindre",args),"ordre");
            string simple=SansMods(profils);
            try{return Texte(await demander("ordre-creer",args),"ordre");}
            catch(RefusClub r) when(r.Code=="mods.coupes"&&simple.Length>0&&simple!=profil){args["profil"]=simple;}
            // Le service a refusé ce profil : la partie se crée avec celui qui n'a aucun mod, sans rien demander au joueur. Le sien ne change pas.
            if(dire!=null)dire(L("Tes mods sont coupés pendant cette partie en ligne.","Your mods are off during this online session."));
            return Texte(await demander("ordre-creer",args),"ordre");
        }
        // La partie arrêtée net. Le service a gardé son rôle, son code et son profil : rien à lui redire.
        internal static async Task<string> Reprendre(Func<string,Dico,Task<object>> demander){
            return Texte(await demander("ordre-reprendre",null),"ordre");
        }
    }

    sealed partial class VuePrincipale {
        string entreeRapide="", etapeRapide="";

        // « reprise » : la partie arrêtée net, sinon une neuve (hôte) ou celle du code (invité).
        async void PartirRapide(bool hote,bool reprise=false){
            if(Page!=PageOnlineNo||onlineOccupe||!DisponibleAuto||!O.Allume||VerrouVersion||!O.Outil.Present){OublierInvite();Rafraichir();return;}
            string demande=entreeRapide;
            bool garde=false;
            OublierSouci();annuleClub=false;hoteDemande=hote;
            try{
                etapeRapide=L("Vérification du jeu…","Checking the game…");
                if(!await JeuEnLignePret()){garde=!pretAuto&&!annuleClub&&Page==PageOnlineNo;return;}
                await PseudoPourJouer();
                if(annuleClub)return;
                var outil=O.Outil;
                int tour=onlineTour;
                Action garder=()=>{
                    if(annuleClub||Page!=PageOnlineNo||tour!=onlineTour||!O.Allume||!DisponibleAuto||VerrouVersion||
                       (!hote&&demande!=entreeRapide)||serieAttendue!=OnlineXS.Serie||jeuAttendu!=OnlineXS.Jeu)
                        throw new OperationCanceledException();
                };
                Func<string,Dico,Task<object>> demander=async (cmd,args)=>{
                    garder();
                    etapeRapide=reprise?L("Retour dans la partie…","Going back to the session…"):cmd=="fiche"?L("Connexion à l’hôte…","Contacting the host…"):
                        !cmd.StartsWith("ordre-",StringComparison.Ordinal)?L("Vérification du profil…","Checking your profile…"):
                        hote?L("Ouverture de la partie…","Opening the session…"):L("Ton ami a répondu…","Your friend answered…");
                    Rafraichir();
                    var r=outil.Immediat?outil.Appeler(cmd,args):await Task.Run(()=>outil.Appeler(cmd,args));
                    garder();
                    if(r==null||!r.Ok)throw r!=null&&(r.Code=="version"||r.Code=="protocole")?Edition1170.Refuser(r.Recu):new RefusClub(r);
                    return r.R;
                };
                string ordre;
                onlineOccupe=true;
                try{
                    ordre=reprise?await OnlineRapide.Reprendre(demander):await OnlineRapide.Preparer(hote,demande,demander,m=>Dire(m));
                    garder();
                }finally{
                    onlineOccupe=false;
                    etapeRapide="";
                    Oublier();
                }
                if(hote)OublierSalon1156();
                else{
                    if(!reprise&&dernierSalon1156!=demande){dernierSalon1156=demande;amiSalon1156="";}
                    entreeRapide="";champClub=false;
                }
                etapeRapide=L("Lancement du jeu…","Starting the game…");
                await LancerEnLigne(ordre,hote,!reprise||OnlinePartie.ParRelais(ordre));
            }catch(OperationCanceledException){
                // (Le joueur a cliqué sur « Annuler » : il le sait déjà.)
                if(!annuleClub)Dire(L("Demande annulée. Reviens dans le HNH Club pour recommencer.","Request cancelled. Go back to HNH Club to start again."),"Alerte");
            }catch(Exception e){
                DireRefus(hote,reprise,demande,e);
            }finally{
                etapeRapide="";annuleClub=false;
                // La préparation est à refaire : le clic reste gardé. Elle repart toute seule une fois ; ensuite, c'est « Réessayer ».
                if(garde)envieClub=reprise?"reprendre":hote?"creer":"rejoindre";else OublierInvite();
                Rafraichir();
                if(garde&&!refaitClub){refaitClub=true;PreparationAuto(false);}
            }
        }
        // Ce qu'un refus laisse à l'écran : la phrase, le bouton qui va avec, et le code quand c'est lui qu'il faut corriger.
        void DireRefus(bool hote,bool reprise,string demande,Exception e){
            var refus=e as RefusClub;
            bool version=refus!=null&&(refus.Code=="version"||refus.Code=="version.ami"||refus.Code=="protocole");
            // (Un code collé se montre pour être corrigé ; celui d'une invitation d'ami, non, ni celui d'une partie d'une autre version : il est bon.)
            if(!hote&&!reprise&&!version){codeRefuse=demande;if(demande!=dernierSalon1156||amiSalon1156.Length==0)champClub=true;}
            DireSouci(reprise?L("Impossible de reprendre la partie","The session could not be resumed"):hote?L("La partie ne s’est pas créée","The session was not created"):L("Impossible de rejoindre la partie","Could not join the session"),e.Message,
                version&&refus.Code!="version.ami"?"maj":refus!=null&&refus.Code=="nom.absent"?"pseudo":reprise?"":hote?"creer":"rejoindre");
        }
    }
}
