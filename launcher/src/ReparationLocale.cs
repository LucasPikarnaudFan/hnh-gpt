// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using System.Threading;

namespace Hnh {
    // Appelé sous le mutex de session. Seuls des noms fixes et des éléments de
    // l'inventaire signé sont éligibles. Aucune énumération des données du joueur.
    internal static class ReparationLocale {
        static readonly StringComparer Egal=StringComparer.OrdinalIgnoreCase;

        // Un composant absent peut être créé. Un lien, même rompu, ou un dossier
        // à la place du fichier attendu ne doit jamais être traité comme absent.
        static bool Present(string pack,string nom,bool dossier=false){
            var parts=nom.Split('/','\\');
            var path=pack;
            for(int i=0;i<parts.Length;i++){
                string part=parts[i];
                if(part.Length==0||part=="."||part==".."||part.Contains(":"))throw new InvalidDataException(nom);
                path=Path.Combine(path,part);
                FileAttributes a;
                try{a=File.GetAttributes(path);}
                catch(FileNotFoundException){return false;}
                catch(DirectoryNotFoundException){return false;}
                if((a&FileAttributes.ReparsePoint)!=0||((a&FileAttributes.Directory)!=0)!=(dossier||i<parts.Length-1))
                    throw new IOException(Langue.L("Composant local redirigé ou invalide. ","Redirected or invalid local component. ")+nom);
            }
            return true;
        }

        static string Bibliotheque(string autre,string dossierBase,string nom,string sha,CancellationToken token){
            var dossiers=new[]{AssociationLocale.Bibliotheques,Path.Combine(Gpt.Pack(autre),"VODKA"),
                dossierBase==null?null:AssociationLocale.Bin(dossierBase)};
            foreach(string dir in dossiers){
                if(dir==null)continue;
                token.ThrowIfCancellationRequested();
                string path=Path.Combine(dir,nom);
                if(DetectionLocale.Local(path)&&File.Exists(path)&&Egal.Equals(AssociationLocale.Empreinte(path,token),sha))return path;
            }
            return null;
        }

        static void Reglages(string path,string bin,bool petite){
            if(petite){C1927.InitPicture(path,bin,true);return;}
            var cfg=new IniVodka(path);
            cfg.PoserImage(ImageVodka.De("1440"));
            cfg.Poser("frame_generation","off");
            cfg.Poser("reflex","on");
            cfg.Ecrire();
        }

        internal static bool Reparer(string profil,string jeu,bool explicite,CancellationToken token){
            return ReparerAvecBase(profil,jeu,explicite,token,null);
        }

        internal static bool ReparerAvecBase(string profil,string jeu,bool explicite,CancellationToken token,string dossierBase){
            token.ThrowIfCancellationRequested();
            if((profil!=Gpt.Root&&profil!=Gpt.ProfileS)||LancementVodka.VodkaTourne())return false;
            string pack=Gpt.Pack(profil),bin=Path.Combine(pack,"VODKA");
            if(!DetectionLocale.Local(pack)||!Directory.Exists(pack))return false;
            string actuel=DetectionLocale.JeuLie(pack);
            if(actuel!=null)jeu=actuel;
            if(!DetectionLocale.Local(jeu)||!DetectionLocale.Local(Path.Combine(jeu,DuoSetup.Bin))||
                !DuoSetup.Compatible(Path.Combine(jeu,DuoSetup.Bin)))return false;

            string autre=profil==Gpt.Root?Gpt.ProfileS:Gpt.Root;
            string id=Guid.NewGuid().ToString("N");
            string stage=Path.Combine(Path.GetDirectoryName(pack),"reparation-"+id);
            if(File.Exists(stage)||Directory.Exists(stage))return false;
            var pieces=new List<KeyValuePair<string,string>>();
            // Seules les pièces à réparer passent par la préparation. La valeur
            // est l'empreinte précédente, ou null en cas de création pure.
            Func<string,string,string> preparer=(nom,ancien)=>{
                token.ThrowIfCancellationRequested();
                string tmp=Path.Combine(stage,nom);
                Gpt.MakeFolder(Path.GetDirectoryName(tmp));
                pieces.Add(new KeyValuePair<string,string>(nom,ancien));
                return tmp;
            };
            const string marque="game-dir.txt",exe="VODKA/vodka.exe";
            string ini="data/"+Vodka.Titre+"/settings.ini";
            try{
                bool repere=Present(pack,marque);
                if(repere&&actuel==null&&new FileInfo(Path.Combine(pack,marque)).Length>4096)return false;
                bool logs=Present(pack,"logs",true),cache=Present(pack,"cache",true);
                bool moteur=Present(pack,exe);
                bool reglages=Present(pack,ini);
                foreach(var ligne in AssociationLocale.Inventaire){
                    token.ThrowIfCancellationRequested();
                    string nom=ligne.Substring(66),attendu=ligne.Substring(0,64),alt;
                    string rel="VODKA/"+nom;
                    string avant=Present(pack,rel)?AssociationLocale.Empreinte(Path.Combine(pack,rel),token):null;
                    bool variante=AssociationLocale.Variantes.TryGetValue(nom,out alt);
                    if(Egal.Equals(avant,attendu)||(variante&&Egal.Equals(avant,alt)))continue;
                    if(nom.StartsWith("shader-replace/",StringComparison.Ordinal)){
                        string tmp=preparer(rel,avant);
                        File.WriteAllBytes(tmp,Gpt.Resource("rendu."+nom.Replace('/','.')));
                        string hash=AssociationLocale.Empreinte(tmp,token);
                        if(!Egal.Equals(hash,attendu)&&(!variante||!Egal.Equals(hash,alt)))
                            throw new InvalidDataException("Rendu HNH non conforme.");
                    }else{
                        string source=Bibliotheque(autre,dossierBase,nom,attendu,token);
                        if(source==null)return false;
                        AssociationLocale.Copie(source,preparer(rel,avant),attendu,token);
                    }
                }
                // Ne jamais remplacer un moteur déjà installé, même personnalisé.
                if(!moteur)Gpt.MoteurIntegre(Path.GetDirectoryName(preparer(exe,null)));
                if(!Present(pack,"BUILD.txt")){
                    string sha=moteur?AssociationLocale.Empreinte(Path.Combine(pack,exe),token):PaquetPublic.Sha;
                    string version=Egal.Equals(sha,Gpt.Base076)?"0.7.6\r\ncommit 5168dd67":
                        Gpt.BaseKnown(sha)?"0.7.1\r\ncommit 0a0f39b2":"local";
                    File.WriteAllText(preparer("BUILD.txt",null),"HNH GPT "+PaquetPublic.Moteur+" / VODKA "+version+"\r\n",Encoding.ASCII);
                }
                if(!Present(pack,"VODKA/bindings.ini"))
                    File.WriteAllText(preparer("VODKA/bindings.ini",null),"# HNH GPT\r\nNativeAim = 1\r\nMenuMouse = 1\r\n",Encoding.ASCII);
                if(!Present(pack,"VODKA/launch-banc.ps1")){
                    string script=Encoding.UTF8.GetString(Gpt.Resource("gpt-start.ps1")).TrimStart('\uFEFF');
                    if(profil==Gpt.ProfileS)script=script.Replace("'series-x'","'series-s'");
                    File.WriteAllBytes(preparer("VODKA/launch-banc.ps1",null),Encoding.ASCII.GetBytes(script));
                }
                if(!Present(pack,"analyser.py"))File.WriteAllBytes(preparer("analyser.py",null),Gpt.Resource("analyser.py"));
                // Le repère n'est installé qu'après tous les outils. Une liaison
                // encore valable est conservée, y compris si le voisin a changé.
                if(actuel==null){
                    string ancien=repere?AssociationLocale.Empreinte(Path.Combine(pack,marque),token):null;
                    File.WriteAllText(preparer(marque,ancien),jeu,new UTF8Encoding(true));
                }

                token.ThrowIfCancellationRequested();
                if(LancementVodka.VodkaTourne()||!DetectionLocale.Local(pack))return false;
                if(!logs)Gpt.MakeFolder(Path.Combine(pack,"logs"));
                if(!cache)Gpt.MakeFolder(Path.Combine(pack,"cache"));
                foreach(var piece in pieces){
                    if(piece.Key==marque)continue;
                    Poser(pack,stage,piece,id,token);
                }
                if(!reglages){
                    string tmp=preparer(ini,null);
                    Reglages(tmp,bin,profil==Gpt.ProfileS);
                    Poser(pack,stage,pieces[pieces.Count-1],id,token);
                }
                if(actuel==null){
                    if(!DetectionLocale.Local(Path.Combine(jeu,DuoSetup.Bin))||!DuoSetup.Compatible(Path.Combine(jeu,DuoSetup.Bin)))return false;
                    Poser(pack,stage,pieces.Find(p=>p.Key==marque),id,token);
                }
                return Gpt.Exists(profil)&&DetectionLocale.JeuLie(pack)!=null;
            }finally{
                // Nettoyage limité aux fichiers de notre propre préparation.
                try{
                    if(DetectionLocale.Local(stage)){
                        foreach(var p in pieces){
                            string fichier=Path.Combine(stage,p.Key);
                            if(DetectionLocale.Local(fichier)&&File.Exists(fichier))File.Delete(fichier);
                        }
                        RetirerVide(stage);
                    }
                }catch(IOException){}catch(UnauthorizedAccessException){}
            }
        }

        static void Poser(string pack,string stage,KeyValuePair<string,string> piece,string id,CancellationToken token){
            token.ThrowIfCancellationRequested();
            string cible=Path.Combine(pack,piece.Key),tmp=Path.Combine(stage,piece.Key);
            if(!DetectionLocale.Local(pack)||!DetectionLocale.Local(tmp)||LancementVodka.VodkaTourne())
                throw new IOException("Réparation HNH interrompue.");
            bool existe=Present(pack,piece.Key);
            Gpt.MakeFolder(Path.GetDirectoryName(cible));
            if(piece.Value==null){File.Move(tmp,cible);return;}
            if(!existe||!Egal.Equals(piece.Value,AssociationLocale.Empreinte(cible,token)))throw new IOException("Composant HNH modifié.");
            string copie=cible+".avant-"+id;
            AssociationLocale.Copie(cible,copie,piece.Value,token);
            token.ThrowIfCancellationRequested();
            if(!DetectionLocale.Local(cible)||LancementVodka.VodkaTourne())throw new IOException("Réparation HNH interrompue.");
            GptUpdate.Swap(tmp,cible);
        }

        static void RetirerVide(string dossier){
            foreach(string sous in Directory.GetDirectories(dossier)){
                if(DetectionLocale.Local(sous))RetirerVide(sous);
            }
            Directory.Delete(dossier,false);
        }
    }
}
