// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Threading;

namespace Hnh {
    // Une seule reprise à la création. Jamais de synchronisation entre les deux consoles.
    internal static class RepriseLocale {
        static readonly string[] Parties={"saves","storage"};

        static bool Correspond(string pack,string jeu,bool sansRepere){
            if(String.IsNullOrEmpty(pack)||!DetectionLocale.Local(pack))return false;
            string repere=Path.Combine(pack,"game-dir.txt");
            try{File.GetAttributes(repere);}
            catch(FileNotFoundException){return sansRepere;}
            catch(DirectoryNotFoundException){return false;}
            string lie=DetectionLocale.JeuLie(pack);
            return !String.IsNullOrEmpty(lie)&&Chemins.Memes(lie,jeu);
        }

        static bool Epingle(string dossier){
            string choix=Path.Combine(dossier,"commandes-1924.ini");
            if(!File.Exists(choix)||!DetectionLocale.Local(choix)||new FileInfo(choix).Length>256)return false;
            var config=Controls24.Parse(File.ReadAllText(choix));
            return config.Valid && config.Pin>=0;
        }

        static IEnumerable<string> Dossiers(string baseHnh,string jeu,string autre){
            // Le dossier des moteurs R3 est commun aux deux profils. Le marqueur fait foi.
            bool x=Chemins.Memes(autre,Gpt.Root);
            if((x||Chemins.Memes(autre,Gpt.ProfileS))&&Correspond(Gpt.Pack(autre),jeu,false)){
                string serie=x?"X":"S";
                var versions=new List<string>();
                if(x)versions.Add(CommunR4.Workspace);
                versions.Add(Path.Combine(CommunR3.Racine,"Solo-"+serie));
                versions.Add(Path.Combine(autre,"versions","1.9.43"));
                versions.Add(Path.Combine(autre,"versions","1.9.42"));
                var valides=new List<string>();
                foreach(string dossier in versions){
                    string repere=Path.Combine(dossier,"serie.txt");
                    if(!DetectionLocale.Local(repere)||!File.Exists(repere)||new FileInfo(repere).Length>8||
                       File.ReadAllText(repere).Trim()!=serie||File.Exists(Path.Combine(dossier,"repli-c21.txt")))continue;
                    valides.Add(dossier);
                }
                foreach(string version in valides.OrderByDescending(Epingle))
                    yield return Path.Combine(version,"data",Vodka.Titre);
                yield return Gpt.Data(autre);
            }

            // Une base HNH choisie peut ne pas avoir de repère. Ne jamais ignorer une association contraire.
            if(!Correspond(baseHnh,jeu,true))yield break;
            yield return Path.Combine(baseHnh,"data",Vodka.Titre);
            var pack=new DirectoryInfo(baseHnh);
            var outil=pack.Parent;
            if(outil==null||outil.Parent==null||!outil.Name.Equals("outil",StringComparison.OrdinalIgnoreCase)||
               !pack.Name.Equals("hnh-vodka",StringComparison.OrdinalIgnoreCase))yield break;
            string reference=Path.Combine(outil.Parent.FullName,"references-copie","vodka-0.6.3");
            if(Correspond(reference,jeu,true))yield return Path.Combine(reference,"data",Vodka.Titre);
        }

        internal static string Source(string baseHnh,string game,string autreProfil){
            string options=null;
            foreach(string titre in Dossiers(baseHnh,game,autreProfil)){
                if(!Directory.Exists(titre))continue;
                VerifierLocal(titre);
                if(Fichiers(titre,"saves",CancellationToken.None).Any())return titre;
                if(options==null&&Fichiers(titre,"storage",CancellationToken.None).Any())options=titre;
            }
            return options;
        }

        static void VerifierLocal(string chemin){
            if(!DetectionLocale.Local(chemin))throw new IOException(Langue.L(
                "Reprise suspendue. Un chemin de sauvegarde est inaccessible ou redirigé.",
                "Save transfer paused. A save path is inaccessible or redirected."));
        }

        static IEnumerable<string> Fichiers(string titre,string relatif,CancellationToken token){
            string dossier=Path.Combine(titre,relatif);
            try{File.GetAttributes(dossier);}
            catch(FileNotFoundException){yield break;}
            catch(DirectoryNotFoundException){yield break;}
            VerifierLocal(dossier);
            foreach(string entree in Directory.EnumerateFileSystemEntries(dossier)){
                token.ThrowIfCancellationRequested();
                VerifierLocal(entree);
                string nom=Path.Combine(relatif,Path.GetFileName(entree));
                if(Directory.Exists(entree)){
                    foreach(string enfant in Fichiers(titre,nom,token))yield return enfant;
                }else yield return nom;
            }
        }

        static void VerifierDestination(string destination){
            var titre=new DirectoryInfo(destination);
            var stage=titre.Parent==null?null:titre.Parent.Parent;
            Guid id;
            const string prefixe="preparation-";
            if(stage==null||stage.Parent==null||titre.Name!=Vodka.Titre||titre.Parent.Name!="data"||
               !stage.Name.StartsWith(prefixe,StringComparison.Ordinal)||
               !Guid.TryParseExact(stage.Name.Substring(prefixe.Length),"N",out id)||
               !(Chemins.Memes(stage.Parent.FullName,Path.Combine(Gpt.Root,"outil"))||
                 Chemins.Memes(stage.Parent.FullName,Path.Combine(Gpt.ProfileS,"outil")))||
               Parties.Any(n=>Directory.Exists(Path.Combine(destination,n))||File.Exists(Path.Combine(destination,n))))
                throw new IOException(Langue.L("La reprise exige un nouveau profil vide.","A new empty profile is required for save transfer."));
        }

        internal static void Copier(string source,string destination,CancellationToken token){
            if(source==null)return;
            token.ThrowIfCancellationRequested();
            VerifierLocal(source);
            VerifierDestination(destination);
            var empreintes=new Dictionary<string,string>(StringComparer.OrdinalIgnoreCase);
            foreach(string partie in Parties){
                foreach(string nom in Fichiers(source,partie,token)){
                    string original=Path.Combine(source,nom),copie=Path.Combine(destination,nom);
                    Gpt.MakeFolder(Path.GetDirectoryName(copie));
                    empreintes.Add(nom,Hachage.Fichier(original,null,token));
                    File.Copy(original,copie,false);
                }
            }
            if(empreintes.Count==0)throw Modifiee();
            // Relire aussi les originaux pour refuser une partie déplacée ou modifiée pendant la copie.
            foreach(string partie in Parties){
                foreach(string nom in Fichiers(source,partie,token)){
                    string attendu;
                    string copie=Path.Combine(destination,nom);
                    VerifierLocal(copie);
                    if(!empreintes.TryGetValue(nom,out attendu)||
                       Hachage.Fichier(Path.Combine(source,nom),null,token)!=attendu||
                       Hachage.Fichier(copie,null,token)!=attendu)throw Modifiee();
                    empreintes.Remove(nom);
                }
            }
            if(empreintes.Count!=0)throw Modifiee();
            token.ThrowIfCancellationRequested();
        }

        static IOException Modifiee(){
            return new IOException(Langue.L("La sauvegarde a changé pendant la copie. Réessaie hors partie.",
                "The save changed during transfer. Try again with the game closed."));
        }
    }
}
