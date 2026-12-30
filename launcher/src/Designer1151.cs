// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Specialized;
using System.IO;
using System.Text;

namespace Hnh {
    // Seul le menu en jeu lit et enregistre le personnage. Le launcher transmet
    // un emplacement privé et stable, hors du jeu et des sauvegardes.
    internal static class Designer1151 {
        static volatile string courant="";
        internal static void Activer(string id){
            courant=String.IsNullOrWhiteSpace(id)?"":Hachage.Octets(Encoding.UTF8.GetBytes(id));
        }
        static string Dossier {
            get {
                var racine=Chemins.DonneesDetournees?Gpt.Root:Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
                return Path.Combine(racine,"HNH Online codes");
            }
        }
        // Le pseudo et les préférences graphiques peuvent changer. Le profil
        // social, la console et le dossier de progression séparent les choix.
        internal static void Configurer(StringDictionary env){
            env.Remove("HNH_LOOK_FICHIER");
            env.Remove("HNH_CREATEUR_FICHIER");
            string identite=courant,serie=env["HNH_GPT_SERIE"],donnees=env["LARP_DATA_DIR"];
            if(identite.Length==0||(serie!="X"&&serie!="S")||String.IsNullOrWhiteSpace(donnees)||!Path.IsPathRooted(donnees))return;
            string progression=Path.GetFullPath(donnees).TrimEnd('\\','/').ToUpperInvariant();
            string cle=identite+"\n"+serie+"\n"+progression;
            string nom=Hachage.Octets(Encoding.UTF8.GetBytes(cle)).Substring(0,32).ToLowerInvariant();
            env["HNH_CREATEUR_FICHIER"]=Path.Combine(Dossier,nom+".perso");
        }
        // Uniquement au lancement réel, après la copie de sécurité. Ni Plan
        // ni les contrôles du moteur n'initialisent de dossier social.
        internal static void Preparer(StringDictionary env){
            var reponse=Online.Outil.Appeler("moi",null);
            string id=reponse.Ok?Online.Mot(reponse.R,"id"):"";
            Activer(id);
            Configurer(env);
            var f=env["HNH_CREATEUR_FICHIER"];
            if(String.IsNullOrWhiteSpace(f))throw new IOException("Impossible de vérifier le profil Online. Rouvre HNH Online.");
            Gpt.MakeFolder(Dossier);
            if(!DetectionLocale.Local(Dossier)||Directory.Exists(f)||(File.Exists(f)&&!DetectionLocale.Local(f)))
                throw new IOException("Dossier du personnage Online invalide.");
        }
    }
}
