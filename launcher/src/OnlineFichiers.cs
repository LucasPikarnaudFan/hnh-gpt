// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Security.Cryptography;

namespace Hnh {
    // Les deux fichiers de HNH Online, dans le dossier du module : le programme qui prepare, la bibliotheque que le jeu charge. Un fichier dont
    // l'empreinte n'est pas celle ecrite dans ce launcher n'est ni lance, ni donne au jeu.
    static class OnlineFichiers {
        internal static string DossierEssai;          // les essais seulement ; nul dans le launcher
        static string Dossier {get{return DossierEssai??Path.Combine(Gpt.Root,"modules","hnh-online",OnlineEmpreintes.Programme.Substring(0,12));}}
        internal static string Programme {get{return Path.Combine(Dossier,"hnh-online.exe");}}
        internal static string Bibliotheque {get{return Path.Combine(Dossier,"hnh_online.dll");}}
        static Stream Ouvrir(string nom){
            var flux=typeof(OnlineFichiers).Assembly.GetManifestResourceStream("online."+nom+".gz");
            if(flux==null)throw new InvalidDataException("Ressource HNH Online absente.");
            return new System.IO.Compression.GZipStream(flux,System.IO.Compression.CompressionMode.Decompress);
        }
        internal static void VerifierPaquet(){
            foreach(var nom in new[]{"hnh-online.exe","hnh_online.dll","r8"})
                using(var h=SHA256.Create())
                using(var fichier=Ouvrir(nom)){
                    string attendu=nom=="r8"?EmpreinteXS.Moteur:nom.EndsWith(".exe")?OnlineEmpreintes.Programme:OnlineEmpreintes.Bibliotheque;
                    if(BitConverter.ToString(h.ComputeHash(fichier)).Replace("-","")!=attendu)
                        throw new InvalidDataException("HNH Online incompatible.");
                }
        }
        internal static void Installer(){
            Gpt.Composant(OnlineXS.ExePaquet,EmpreinteXS.Moteur,()=>Ouvrir("r8"));
            OnlineXS.InstallerRenduPaquet();
            Gpt.Composant(Programme,OnlineEmpreintes.Programme,()=>Ouvrir("hnh-online.exe"));
            Gpt.Composant(Bibliotheque,OnlineEmpreintes.Bibliotheque,()=>Ouvrir("hnh_online.dll"));
        }
        internal static bool Presents {get{
            return OnlineEmpreintes.Programme.Length==64&&OnlineEmpreintes.Bibliotheque.Length==64&&File.Exists(Programme)&&File.Exists(Bibliotheque)&&File.Exists(OnlineXS.ExePaquet);
        }}
        internal const string ChangeFr="Un fichier de HNH Online n’est pas celui de ce launcher : rien n’est lancé. Remets le launcher.",
            ChangeEn="An HNH Online file is not the one from this launcher: nothing is started. Reinstall the launcher.";

        // Le fichier, ouvert et relu, si c'est bien le notre ; nul sinon. Tant qu'il est ouvert, personne ne peut le changer.
        internal static FileStream Tenir(string fichier,string empreinte){
            if(!DetectionLocale.Local(fichier))throw new IOException("Fichier HNH Online non local.");
            var f=new FileStream(fichier,FileMode.Open,FileAccess.Read,FileShare.Read);
            bool bon=false;
            try{
                using(var sha=new SHA256Cng())bon=String.Equals(BitConverter.ToString(sha.ComputeHash(f)).Replace("-",""),empreinte,StringComparison.OrdinalIgnoreCase);
                f.Position=0;
                return bon?f:null;
            }finally{if(!bon)f.Dispose();}
        }
    }
}
