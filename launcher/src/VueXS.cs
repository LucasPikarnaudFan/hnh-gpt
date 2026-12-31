// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;

namespace Hnh {
    sealed partial class VuePrincipale {
        bool? choixReprise;  // rien de choisi : ce que dit OnlineXS.RepriseDOffice
        bool Reprise {get{return choixReprise??OnlineXS.RepriseDOffice;}}

        string serieAttendue,jeuAttendu;
        void ChangerXS(string serie) {
            if(VerrouVersion||onlineOccupe||serie==OnlineXS.Serie)return;
            try {
                OnlineXS.Changer(serie);choixGenerationOnline="profil";faitPour="";pretAuto=false;
                choixReprise=null;fiche=null;accord=false;Oublier();Rafraichir();
            }catch(Exception e){Dire(e.Message,"Alerte");}
        }
        async Task JouerXS(string ordre) {
            if(VerrouVersion||onlineOccupe)return;
            E.JeuLance=true;onlineOccupe=true;Ambiance.Jeu(true);
            suiviClub=new Club1160.Suivi(Path.Combine(OnlineXS.Menu,"shvi","shvi.log"));salonClub=new Club1160.Salon{Etat=-1};
            try {
                bool copie=Reprise&&OnlineXS.PeutReprendre;
                string serie=serieAttendue,jeu=jeuAttendu;
                DirePartie("R8 PC    ·    Series "+serie+"    ·    Démarrage de la partie en ligne…","Bon");
                Rafraichir();
                string gen=choixGenerationOnline;
                // (« false » : plus de carte HNH par-dessus le jeu. Les joueurs sont sur la carte du jeu.)
                var result=await Task.Run(()=>OnlineXS.Jouer(ordre,copie,serie,jeu,gen,false));
                choixGenerationOnline="profil";finClub=result;
                // Arrêté au chargement, même après la relance automatique : la phrase dit quoi vérifier. (Son code technique reste dans le bilan.)
                string arret=result==DemarrageJeu.Point?Club1160.Arret(OnlineXS.DernierArret):"";
                if(arret.Length>0)DireSouci(L("Le jeu ne s’est pas lancé","The game did not start"),arret,"bilan");
                else if(result!=0){
                    Journal.Info("Fin du jeu avec le code "+result+". Journaux dans "+Path.Combine(OnlineXS.Foyer,"parties"));
                    DirePartie(L("Le jeu s’est fermé tout seul. Ouvre le HNH Club pour y retourner.","The game closed by itself. Open HNH Club to go back."),"Alerte");
                }
                else DirePartie("Partie terminée. Ta progression Online reste sur ce PC.","Bon");
            } catch(Exception e){DireSouci(L("Le jeu ne s’est pas lancé","The game did not start"),e.Message);}
            finally {suiviClub=null;soireesClub=null;onlineOccupe=false;E.JeuLance=false;Ambiance.RegarderLeJeu();Oublier();Rafraichir();}
        }
        // Au HNH Club, la zone d'état le dit déjà ; ailleurs, le bandeau.
        void DirePartie(string message,string couleur){
            if(Page==PageOnlineNo)Journal.Info("HNH Club : "+message);else Dire(message,couleur);
        }
    }
}
