// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Threading;

namespace Hnh {
    sealed partial class VuePrincipale {
        bool departAuto, relancePrete, nouvelUtilisateur, verifie, annulation;
        int tentatives;
        DispatcherTimer repriseAuto;
        internal async void DemandeJeu(){
            if(Fenetre==null||!Fenetre.IsVisible||!Fenetre.IsEnabled||QuestionOuverte||relancePrete||
                E.JeuLance||GptUpdate.GameActive||JouerAuDemarrage)return;
            if(departAuto){
                JouerAuDemarrage=true;
                return;
            }
            if(VerrouVersion||recherche||rechercheConsole||E.Occupe)return;
            JouerAuDemarrage=true;
            await DemarrageAutomatique(false);
        }
        // Windows peut signaler plusieurs fois le même branchement. Le minuteur
        // existant regroupe ces messages et conserve les contrôles hors partie.
        IntPtr ArriveeDisque(IntPtr fenetre,int message,IntPtr evenement,IntPtr donnees,ref bool traite){
            const int WM_DEVICECHANGE=0x0219, DBT_DEVICEARRIVAL=0x8000;
            if(message==WM_DEVICECHANGE && evenement.ToInt64()==DBT_DEVICEARRIVAL &&
               repriseAuto!=null && repriseAuto.IsEnabled && !annulation && !relancePrete &&
               detection!=null && detection.Jeu==null){
                repriseAuto.Stop();
                repriseAuto.Interval=TimeSpan.FromSeconds(2);
                repriseAuto.Start();
            }
            return IntPtr.Zero;
        }
        void ReprendrePlusTard(){
            if(Fenetre==null || !Fenetre.IsVisible || relancePrete || annulation)return;
            if(repriseAuto==null){
                repriseAuto=new DispatcherTimer();
                repriseAuto.Tick+=async (s,e)=>{
                    if(!Fenetre.IsVisible){repriseAuto.Stop();return;}
                    if(VerrouVersion||recherche||QuestionOuverte||rechercheConsole||GptUpdate.GameActive||departAuto)return;
                    repriseAuto.Stop();
                    await DemarrageAutomatique(false);
                };
                var source=PresentationSource.FromVisual(Fenetre) as HwndSource;
                if(source!=null)source.AddHook(ArriveeDisque);
                Fenetre.Closed+=(s,e)=>{
                    repriseAuto.Stop();
                    if(source!=null&&!source.IsDisposed)source.RemoveHook(ArriveeDisque);
                };
            }
            repriseAuto.Interval=TimeSpan.FromSeconds(tentatives==0?25:tentatives==1?75:240);
            tentatives++;
            repriseAuto.Start();
        }
        async Task DemarrageAutomatique(bool ouverture){
            if(departAuto||relancePrete||recherche)return;
            departAuto=true;
            try{
                if(ouverture){
                    nouvelUtilisateur=!Gpt.Exists(Gpt.Root)&&!Gpt.Exists(Gpt.ProfileS)
                        &&!Directory.Exists(CommunR4.Workspace)&&!Directory.Exists(CommunR3.Workspace)
                        &&!Directory.Exists(Path.Combine(Gpt.Root,"versions"));
                }
                if(VerrouVersion||GptUpdate.GameActive){
                    if(ouverture && !E.Occupe)await TourDHorizon();
                    ReprendrePlusTard();
                    return;
                }
                if(ouverture&&(JouerAuDemarrage||ComposantsGpt.Necessaire||!Gpt.Exists(Gpt.ProfileRoot)))Aller(1);
                await MajGpt();
                if(relancePrete||annulation || (Fenetre!=null&&!Fenetre.IsVisible))return;
                if(!E.Occupe)await TourDHorizon();
                IconeDeLaFenetre();
                bool jouable=AssociationLocale.Pret(Gpt.ProfileRoot)&&E.InstallationPresente&&ModeVodka&&PaquetActif!=null&&PaquetActif.Pret;
                PageDuDepart(ouverture,jouable);
                if(!jouable || !verifie)ReprendrePlusTard();
                else tentatives=0;
                if(jouable&&JouerAuDemarrage&&!VerrouVersion&&!GptUpdate.GameActive){
                    if(E.Diag!=null&&E.Diag.Nombre(Gravite.Bloque)>0){
                        JouerAuDemarrage=false;
                        Dire(E.Diag.De(Gravite.Bloque).First().Texte,"Alerte");
                        return;
                    }
                    await JouerParLeRaccourci();
                }
            }catch(Exception e){
                Journal.Erreur("Préparation automatique",e);
                Dire(L("Préparation interrompue. Nouvelle tentative automatique.","Setup paused. Retrying automatically."),"Alerte");
                ReprendrePlusTard();
            }finally{departAuto=false;}
        }

        // Tout est vérifié : l'accueil, ou l'association. Le joueur déjà parti ailleurs (au HNH Club, par exemple) y reste.
        void PageDuDepart(bool ouverture,bool jouable){
            if(Page==1||Page==4||ouverture&&Page==0)Aller(jouable?0:4);
        }

        async Task<bool> ProfilsLocaux(){
            if(VerrouVersion||GptUpdate.GameActive)return false;
            await AssocierLocalement();
            if(detection==null || detection.Occupe || !AssociationLocale.Pret(Gpt.ProfileRoot))return false;
            bool premier=nouvelUtilisateur;
            bool pret=await Travailler(L("Vérification du profil de jeu","Checking the game profile"),false,(s,a)=>{
                Gpt.JeuLocal(premier,a);
                return true;
            });
            if(!pret)return false;
            nouvelUtilisateur=false;
            E.Racine=Gpt.ProfileRoot;
            E.InstallationPresente=Installation.EstUneInstallation(E.Racine);
            Horizon.LireVodka(E);
            if(premier||selection==null)RestoreHome24();
            if(CoopGpt.Ready){
                pret=await Travailler(L("Vérification du moteur Duo","Checking the Duo engine"),false,(s,a)=>{
                    if(GptUpdate.GameActive)return false;
                    MoteurDuo.Preparer(C1927.Platform,VersionDuo.R3);
                    return true;
                });
            }
            return pret&&ProfilsPrets;
        }
    }
}
