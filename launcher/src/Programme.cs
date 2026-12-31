// HNH GPT, fork local de HNH Launcher 1.7.1 sous GPL-3.0.
using System;
using System.IO;
using System.Linq;
using System.Diagnostics;
using System.Threading;
using System.Windows;

namespace Hnh {
    static class Programme {
        // Un deuxième double-clic sur le raccourci de jeu rejoint la fenêtre existante.
        const string SignalJeu=@"Local\HNH-GPT-demande-jeu";
        static void TransmettreJeu(){
            try {
                EventWaitHandle signal;
                if(EventWaitHandle.TryOpenExisting(SignalJeu,out signal))using(signal)signal.Set();
            } catch(UnauthorizedAccessException){} catch(WaitHandleCannotBeOpenedException){}
        }
        // Un seul launcher à la fois. Montrer l'autre sans un mot ferait croire que c'est celui qu'on vient d'ouvrir. Même version, ou illisible : rien à dire.
        internal static string AutreVersion(string autre){
            Version v;
            if(!Version.TryParse(autre??"",out v)||v.Build<0||Appli.Comparer(v.ToString(3),Appli.VersionTexte)==0)return "";
            return Langue.L("Un autre launcher HNH est déjà ouvert : la version "+v.ToString(3)+". Ferme-le, puis ouvre celui-ci ("+Appli.VersionTexte+") à nouveau.",
                "Another HNH launcher is already open: version "+v.ToString(3)+". Close it, then open this one ("+Appli.VersionTexte+") again.");
        }
        static string VersionDe(Process p){
            try{return FileVersionInfo.GetVersionInfo(p.MainModule.FileName).FileVersion;}
            catch(Exception e)when(e is System.ComponentModel.Win32Exception||e is InvalidOperationException||e is IOException){return "";}
        }
        static void Afficher(Application app,Fenetre f){
            EventWaitHandle signal=null;
            RegisteredWaitHandle ecoute=null;
            try {
                if(GptUpdate.IsInstalled&&!Chemins.DonneesDetournees){
                    try{
                        bool nouveau;
                        signal=new EventWaitHandle(false,EventResetMode.AutoReset,SignalJeu,out nouveau);
                        if(nouveau)ecoute=ThreadPool.RegisterWaitForSingleObject(signal,(s,t)=>{
                            if(!f.Dispatcher.HasShutdownStarted)f.Dispatcher.BeginInvoke(new Action(f.Vue.DemandeJeu));
                        },null,Timeout.Infinite,false);
                    }catch(Exception e){Journal.Erreur("Raccourci de jeu",e);}
                }
                app.Run(f);
            }finally{
                if(ecoute!=null)ecoute.Unregister(null);
                if(signal!=null)signal.Dispose();
            }
        }
        [STAThread]
        static int Main(string[] args) {
            if (GptUpdate.RunHelper(args)) return 0;
            if(args.Length>0 && args[0]==CoopGpt.Flag) return CoopGpt.Session(args);
            if(args.Length>0 && args[0]==GptSession.Flag) return GptSession.Run(args);
            bool test = args.Length == 1 && args[0] == "--controle";
            bool commun = args.Length == 1 && args[0] == "--controle-commun";
            try {
                if(args.Length==1 && args[0]=="--controle-paquet"){Gpt.CheckEmbedded();MoteurDuo.VerifierRessource(VersionDuo.R3);MoteurDuo.VerifierRessource(VersionDuo.Pc43);MoteurDuo.VerifierRessource(VersionDuo.Commune);MoteurDuo.VerifierRessource(VersionDuo.Precedente);MoteurDuo.VerifierRessource(VersionDuo.Compatible);return 0;}
                bool jouer=args.Length==1 && args[0]==GptUpdate.Direct;
                #if !ESSAI_LOCAL
                if(!test && !GptUpdate.IsInstalled && (args.Length==0||jouer))return GptUpdate.Setup(jouer);
                #else
                // Le banc local fonctionne sur place. Il ne propose aucune installation distante.
                if(!GptUpdate.IsInstalled&&!test&&(args.Length==0||jouer))Gpt.CheckEmbedded();
                #endif
                if(args.Length==1 && args[0]=="--controle-r3")return C1927.Enter(C1927.Selected())?CommunR3.VerifierInstallation():65;
                if(args.Length==1 && args[0]=="--controle-r4")return C1927.Enter(C1927.Selected())?CommunR4.Controler():65;
                Gpt.Init();
                if (test) return Gpt.Check();

                if (commun) return Commun43.VerifierInstallation();
                if (args.Length==1 && args[0]=="--verifier-version") {
                    var status=GptUpdate.Check(GptUpdate.Repertoire,false);
                    File.WriteAllText(Path.Combine(Gpt.Root,"version-verifiee.txt"),status);
                    return status.Contains("est à jour")?0:20;
                }
                #if !ESSAI_LOCAL
                if (!Chemins.Memes(Chemins.Exe, Path.Combine(GptUpdate.Repertoire, Appli.NomExe)) &&
                    Gpt.RedirectInstalled()) return 0;
                #endif
                bool first;
                using (var guard = new Mutex(true, "HNH-GPT-Launcher-fenetre", out first)) {
                    if (!first) {
                        if(jouer && GptUpdate.IsInstalled && !Chemins.DonneesDetournees)TransmettreJeu();
                        // (Le fichier reçu d'un ami a pu changer de nom en route : l'autre garde le nom habituel.)
                        foreach (var proc in new[]{Chemins.Exe,Appli.NomExe}.SelectMany(n => Process.GetProcessesByName(Path.GetFileNameWithoutExtension(n))))
                            if (proc.Id != Process.GetCurrentProcess().Id && proc.MainWindowHandle != IntPtr.Zero)
                            {
                                string dit=AutreVersion(VersionDe(proc));
                                if(dit.Length>0)MessageBox.Show(dit,Appli.Nom,MessageBoxButton.OK,MessageBoxImage.Information);
                                Natif.Devant(proc.MainWindowHandle); break;
                            }
                        return 0;
                    }
                    var app = new Application { ShutdownMode = ShutdownMode.OnMainWindowClose };
                    var f = new Fenetre();
                    if(args.Length==0||jouer){
                        f.ContentRendered+=(s,e)=>f.Vue.DemarrerSocial();
                        f.Closed+=(s,e)=>f.Vue.ArreterSocial();
                    }
                    if(args.Length==0||jouer){
                        if(GptUpdate.IsInstalled)GptUpdate.Raccourcis();
                        f.Vue.JouerAuDemarrage=jouer;
                        f.Vue.RestoreHome24();
                    }
                    if(args.Length==1 && args[0]=="--essai-193103" && !C21.Private)f.Vue.ShowRC3_193103();
                    if(args.Length==1 && args[0]=="--essai-1926" && !LancementVodka.VodkaTourne() && MoteurTest.V1926.Available && !C1926.Retired)f.Vue.OpenPrivateC26();
                    Horizon.Contexte(f.Vue.E, new Arguments(new string[0]));
                    app.DispatcherUnhandledException += (s,e) => {
                        Journal.Erreur("Fenêtre GPT", e.Exception);
                        e.Handled = true;
                        f.Vue.Dire("Erreur du launcher. " + e.Exception.Message, "Mauvais");
                    };
                    Afficher(app,f);
                    f.Vue.E.Reglages.Enregistrer();
                    Journal.Info("Arrêt de HNH GPT.");
                }
                return 0;
            }
            catch(Exception e) {
                try { Journal.Erreur("Démarrage GPT",e); } catch { }
                if (!test && !commun && !(args.Length==1 && args[0]=="--controle-r3") && !(args.Length==1 && args[0]=="--controle-r4") && !(args.Length==1 && args[0]=="--controle-paquet")) MessageBox.Show(e.Message, Appli.Nom, MessageBoxButton.OK, MessageBoxImage.Error);
                return 1;
            }
        }
    }
}
