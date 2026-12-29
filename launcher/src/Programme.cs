// HNH GPT, fork local de HNH Launcher 1.7.1 sous GPL-3.0.
using System;
using System.IO;
using System.Diagnostics;
using System.Threading;
using System.Windows;

namespace Hnh {
    static class Programme {
        [STAThread]
        static int Main(string[] args) {
            if (GptUpdate.RunHelper(args)) return 0;
            if(args.Length>0 && args[0]==CoopGpt.Flag) return CoopGpt.Session(args);
            if(args.Length>0 && args[0]==GptSession.Flag) return GptSession.Run(args);
            bool test = args.Length == 1 && args[0] == "--controle";
            bool commun = args.Length == 1 && args[0] == "--controle-commun";
            try {
                if(args.Length==1 && args[0]=="--controle-paquet"){Gpt.CheckEmbedded();MoteurDuo.VerifierRessource(VersionDuo.R3);MoteurDuo.VerifierRessource(VersionDuo.Pc43);MoteurDuo.VerifierRessource(VersionDuo.Commune);MoteurDuo.VerifierRessource(VersionDuo.Precedente);MoteurDuo.VerifierRessource(VersionDuo.Compatible);return 0;}
                if(!test && !GptUpdate.IsInstalled && args.Length==0)return GptUpdate.Setup();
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
                if (!Chemins.Memes(Chemins.Exe, Path.Combine(GptUpdate.Repertoire, Appli.NomExe)) &&
                    Gpt.RedirectInstalled()) return 0;
                bool first;
                using (var guard = new Mutex(true, "HNH-GPT-Launcher-fenetre", out first)) {
                    if (!first) {
                        foreach (var proc in Process.GetProcessesByName(Path.GetFileNameWithoutExtension(Chemins.Exe)))
                            if (proc.Id != Process.GetCurrentProcess().Id && proc.MainWindowHandle != IntPtr.Zero)
                                { Natif.SetForegroundWindow(proc.MainWindowHandle); break; }
                        return 0;
                    }
                    var app = new Application { ShutdownMode = ShutdownMode.OnMainWindowClose };
                    var f = new Fenetre();
                    if(args.Length==0)f.Vue.RestoreHome24();
                    if(args.Length==1 && args[0]=="--essai-193103" && !C21.Private)f.Vue.ShowRC3_193103();
                    if(args.Length==1 && args[0]=="--essai-1926" && !LancementVodka.VodkaTourne() && MoteurTest.V1926.Available && !C1926.Retired)f.Vue.OpenPrivateC26();
                    Horizon.Contexte(f.Vue.E, new Arguments(new string[0]));
                    app.DispatcherUnhandledException += (s,e) => {
                        Journal.Erreur("Fenêtre GPT", e.Exception);
                        e.Handled = true;
                        f.Vue.Dire("Erreur du launcher. " + e.Exception.Message, "Mauvais");
                    };
                    app.Run(f);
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
