// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Automation;
using O = Hnh.Online;

namespace Hnh {
    // La session en ligne a son propre menu et une copie de la progression.
    // Les cases et les réglages du solo restent indépendants.
    static class OnlinePartie {
        const string Mot="HNH_ONLINE_ORDRE";
        internal const string Mode="kit-online";
        internal static string DossierMenu {get{return Path.Combine(ModsGpt.Dossier,"menu-en-ligne-1160");}}
        static string MenuEnLigne {get{return Path.Combine(DossierMenu,"shvi");}}
        static string L(string fr,string en){return Langue.L(fr,en);}

        static bool Connait(string fichier){return Encoding.ASCII.GetString(File.ReadAllBytes(fichier)).Contains(Mot);}
        // Seule la session publique X préparée par le launcher peut passer en ligne.
        internal static string Manque(){
            try{
                if(!CommunR4.Ready)return L("Prépare PC43 R4 sur Series X dans Paramètres → Version du jeu.","Prepare PC43 R4 on Series X in Settings → Game version.");
                if(!ModsGpt.Present)return L("HNH Online passe par le jeu avec les mods, et il n’est pas sur ce PC.","HNH Online uses the game with mods, and it is not on this PC.");
                if(!OnlineFichiers.Presents)return O.Absent;
                if(!Connait(ModsGpt.Menu))
                    return L("Le jeu avec les mods installé ici ne connaît pas encore HNH Online. Il faut sa prochaine version.","The game with mods installed here does not know HNH Online yet. Its next version is needed.");
                return null;
            }catch(IOException e){return e.Message;}catch(UnauthorizedAccessException e){return e.Message;}
        }
        internal static string OrdreValide(string valeur){
            if(String.IsNullOrWhiteSpace(valeur)||!Path.IsPathRooted(valeur))throw new IOException("Session HNH Online absente.");
            string plein=Path.GetFullPath(valeur);
            if(!plein.StartsWith(Path.GetFullPath(O.Racine)+"\\",StringComparison.OrdinalIgnoreCase)||
               !DetectionLocale.Local(plein)||!File.Exists(plein)||plein.IndexOf(':',2)>=0)
                throw new IOException("Session HNH Online invalide.");
            return plein;
        }
        // Par où passait la partie arrêtée. Sans le relais habituel, le launcher n'envoie aucune invitation lui-même.
        internal static bool ParRelais(string ordre){
            try{
                var o=O.Lire("{\"ok\":true,\"r\":"+File.ReadAllText(OrdreValide(ordre)).Trim()+"}",1<<20);
                return O.Mot(o.R,"chemin")=="relais"&&O.Mot(o.R,"relais")==OnlineRapide.Relais;
            }catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }
        internal static void Preparer(){
            foreach(var ligne in PaquetPublic.Mods){
                string chemin=ligne.Substring(66);
                if(!chemin.StartsWith("menu/shvi/",StringComparison.Ordinal))continue;
                string src=Path.Combine(KitMods.KitOnline,chemin);
                string dest=Path.Combine(DossierMenu,chemin.Substring(5));
                Gpt.Composant(dest,ligne.Substring(0,64),()=>File.OpenRead(src));
            }
            Gpt.Composant(Path.Combine(MenuEnLigne,"plugins","hnh_online.dll"),OnlineEmpreintes.Bibliotheque,
                ()=>File.OpenRead(OnlineFichiers.Bibliotheque));
        }
        // Cette partie finie s'est-elle jouee en ligne ? Sa progression, notee au depart dans env-depart.txt, le dit.
        internal static bool Est(string partie){
            try{
                var f=new FileInfo(Path.Combine(partie,"env-depart.txt"));
                return f.Exists&&f.Length<1<<16&&File.ReadLines(f.FullName).Any(l=>l.StartsWith("LARP_DATA_DIR=",StringComparison.Ordinal)&&(l.Trim().TrimEnd('\\').EndsWith(@"\data-en-ligne",StringComparison.OrdinalIgnoreCase)||l.Trim().TrimEnd('\\').EndsWith(@"\data-en-ligne-libre",StringComparison.OrdinalIgnoreCase)));
            }catch(ArgumentException){return false;}catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }
        internal static LancementVodka.Commande Commande(){
            string non=Manque();
            if(non!=null)throw new IOException(non);
            OrdreValide(O.Ordre);
            return new LancementVodka.Commande{
                Programme=Chemins.Exe,Arguments=GptSession.Flag+" X "+Mode,
                Dossier=ModsGpt.Dossier
            };
        }
    }
    sealed partial class VuePrincipale {
        // Avant d'ecrire un ordre : le jeu peut-il partir ? Sinon, une phrase, et rien d'autre.
        async Task<bool> JeuEnLignePret(){
            if(onlineOccupe||!DisponibleAuto||!O.Allume)return false;
            serieAttendue=OnlineXS.Serie;jeuAttendu=OnlineXS.Jeu;
            string non;
            bool refaire=false;
            onlineOccupe=true;
            try{
                Rafraichir();
                await SuspendreInvitations();
                if(VerrouVersion)non=L("Une partie ou une autre opération est déjà en cours.","A game or another task is already running.");
                else refaire=(non=await Task.Run(()=>OnlineXS.Manque()))!=null;
            }finally{onlineOccupe=false;}
            // Un fichier a changé depuis la préparation : elle est à refaire. Au Club, la zone d'état le dit déjà.
            if(refaire){pretAuto=false;bilanAuto=non;}
            if(non!=null){
                if(refaire&&Page==PageOnlineNo)Journal.Info("HNH Club : "+non);else DireSouci(L("Le jeu ne peut pas partir","The game cannot start"),Club1160.Bilan(non));
                Rafraichir();
            }
            return non==null;
        }
        // L'ordre ecrit par hnh-online : le jeu le recoit le temps de ce lancement, et rien qu'un fichier de notre dossier.
        async Task LancerEnLigne(string ordre,bool hote,bool viaRelais=true){
            if(!O.Allume||!DisponibleAuto||serieAttendue!=OnlineXS.Serie||jeuAttendu!=OnlineXS.Jeu){
                DireSouci(L("Rien n’a été lancé","Nothing was started"),L("Profil modifié. Recommence la demande.","Profile changed. Start again."));return;
            }
            if(onlineOccupe||VerrouVersion)return;
            try{
                string plein=OnlinePartie.OrdreValide(ordre);
                try{
                    await SuspendreInvitations();
                    if(annuleClub||VerrouVersion||!O.Allume||serieAttendue!=OnlineXS.Serie||jeuAttendu!=OnlineXS.Jeu)return;
                    CodeSession.Debut(hote);
                    relaisAmis115=viaRelais&&(hote||OnlineXS.Passation);
                    if(relaisAmis115) {
                        onlineOccupe=true;
                        try{await PreparerAmisF4();}
                        finally{onlineOccupe=false;}
                    }
                    if(ferme115||annuleClub||VerrouVersion||!O.Allume||serieAttendue!=OnlineXS.Serie||jeuAttendu!=OnlineXS.Jeu)return;
                    await JouerXS(plein);
                }
                finally{FermerInvitationsF4();CodeSession.Fin();}
            }catch(Exception e){DireSouci(L("Le jeu ne s’est pas lancé","The game did not start"),e.Message);}
            finally{Oublier();Rafraichir();}
        }
        // Une partie en ligne qui s'est mal finie. On y revient par ses pages : rien du solo ne s'allume.
        FrameworkElement CarteFinEnLigne(FinMods f,string vue){
            var carte=Ui.Carte(Ui.Section(L("Que s’est-il passé ?","What happened?")),Ui.Puce("Alerte",f.Phrase),
                Ui.Puce("Bon",L("Ta progression n’a rien : la partie en ligne a la sienne, à part.","Your progress is safe: the online game has its own, kept apart.")),
                f.Quoi==FinMods.Sorte.Carte||f.Quoi==FinMods.Sorte.Memoire?Ui.Note(f.Conseil).Marge(0,4,0,0):null,
                Ui.Rangee(O.Allume?B("fin-en-ligne",L("Revenir au HNH Club","Back to HNH Club"),()=>Aller(PageOnlineNo),"Principal"):null,
                    B("fin-compris",L("Compris","Got it"),()=>Compris(vue))).Marge(0,8,0,0));
            AutomationProperties.SetAutomationId(carte,"fin-mods");
            return carte;
        }
        async Task JouerEnLigne(){
            if(VerrouVersion)return;
            LancementVodka.Commande commande;
            E.Occupe=true;
            try{
                Rafraichir();
                commande=await Task.Run(()=>{
                    if(Vodka.CeQuiTourne().Count!=0)throw new IOException(L("Une autre partie ou opération est déjà en cours.","Another game or task is already running."));
                    return OnlinePartie.Commande();
                });
            }catch(Exception e){Dire("HNH Online   ·   "+e.Message,"Alerte");return;}
            finally{E.Occupe=false;Rafraichir();}
            if(VerrouVersion)return;
            var resume=new List<string>{"HNH Online   ·   "+L("Sur une copie à part de ta progression","On a separate copy of your progress")};
            string avant=ModsGpt.Derniere;
            var result=await Jeu("HNH Online",commande,ModsGpt.Paquet,"en-ligne");
            if(result!=null)Finir(result,resume);
            Rafraichir();
            if(result!=null&&!result.Detache)ApresMods(avant);
        }
    }
}
