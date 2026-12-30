// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;

namespace Hnh {
    sealed partial class VuePrincipale {
        bool reprendreXS=false;

        string serieAttendue,jeuAttendu;
        void ChangerXS(string serie) {
            if(VerrouVersion||onlineOccupe||serie==OnlineXS.Serie)return;
            try {
                OnlineXS.Changer(serie);choixGenerationOnline="profil";faitPour="";pretAuto=false;
                reprendreXS=false;fiche=null;accord=false;Oublier();Rafraichir();
            }catch(Exception e){Dire(e.Message,"Alerte");}
        }
        async Task JouerXS(string ordre) {
            if(VerrouVersion||onlineOccupe)return;
            E.JeuLance=true;onlineOccupe=true;Ambiance.Jeu(true);
            try {
                bool copie=reprendreXS&&OnlineXS.PeutReprendre;
                string serie=serieAttendue,jeu=jeuAttendu;
                Dire("R8 PC    ·    Series "+serie+"    ·    Démarrage de la partie en ligne…","Bon");
                Rafraichir();
                string gen=choixGenerationOnline;bool reperes=carteOnline115;
                var result=await Task.Run(()=>OnlineXS.Jouer(ordre,copie,serie,jeu,gen,reperes));
                choixGenerationOnline="profil";
                if(result==DemarrageJeu.Point)Dire(OnlineXS.DernierArret,"Alerte");
                else if(result!=0)Dire("Fin du jeu avec le code "+result+". Journaux dans "+Path.Combine(OnlineXS.Foyer,"parties"),"Alerte");
                else Dire("Partie terminée. Ta progression Online reste sur ce PC.","Bon");
            } catch(Exception e){Dire(e.Message,"Alerte");}
            finally {onlineOccupe=false;E.JeuLance=false;Ambiance.RegarderLeJeu();Oublier();Rafraichir();}
        }
    }
}
