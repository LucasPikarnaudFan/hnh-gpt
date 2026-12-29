// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;

namespace Hnh {
    internal sealed class AssociationLocale {
        internal readonly List<string> Jeux=new List<string>(), Bases=new List<string>();
        internal string Jeu, Base;
        internal int Crees, Repris;
        internal bool Incomplet, Occupe;
        internal static bool Pret(string profil){
            return Gpt.Exists(profil) && DetectionLocale.JeuLie(Gpt.Pack(profil))!=null;
        }
        internal static bool Complet {get{return Pret(Gpt.Root)&&Pret(Gpt.ProfileS);}}

        static void Ajouter(List<string> liste,string chemin){
            if(!String.IsNullOrEmpty(chemin)&&!liste.Contains(chemin,StringComparer.OrdinalIgnoreCase))liste.Add(chemin);
        }
        static readonly string[] Series={"X","S"};
        static string Racine(string serie){return serie=="S"?Gpt.ProfileS:Gpt.Root;}
        static string Autre(string profil){return profil==Gpt.Root?Gpt.ProfileS:Gpt.Root;}
        static string DejaLie(string serie){
            string jeu=DetectionLocale.JeuLie(Gpt.Pack(Racine(serie)));
            if(jeu!=null)return jeu;
            foreach(var v in new[]{VersionDuo.R3,VersionDuo.Pc43,VersionDuo.Commune,VersionDuo.Precedente,VersionDuo.Compatible}){
                jeu=DetectionLocale.JeuLie(Gpt.Pack(DuoSetup.Profile(v.Home,serie)));
                if(jeu!=null)return jeu;
            }
            jeu=DetectionLocale.JeuLie(Gpt.Pack(DuoSetup.Profile(Path.Combine(Gpt.Root,"Duo-05","profils"),serie)));
            return jeu;
        }

        static string Empreinte(string fichier,CancellationToken token){
            return Hachage.Fichier(fichier,null,token).ToUpperInvariant();
        }
        static string Bibliotheques {get{return Path.Combine(CoopGpt.Root,"bin");}}
        static bool Disponible(CancellationToken token){
            try{
                foreach(var ligne in Inventaire){
                    string nom=ligne.Substring(66);
                    if(nom.StartsWith("shader-replace/"))continue;
                    string f=Path.Combine(Bibliotheques,nom);
                    if(!DetectionLocale.Local(f)||!String.Equals(Empreinte(f,token),ligne.Substring(0,64),StringComparison.OrdinalIgnoreCase))return false;
                }
                return true;
            }catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }
        internal static void Rendu(string destination,CancellationToken token){
            var liste=Encoding.ASCII.GetString(Gpt.Resource("rendu.sha256"))
                .Split(new[]{'\n','\r'},StringSplitOptions.RemoveEmptyEntries);
            if(liste.Length!=166)throw new IOException("Rendu incomplet.");
            foreach(var ligne in liste){
                token.ThrowIfCancellationRequested();
                string nom=ligne.Substring(66);
                byte[] octets=Gpt.Resource("rendu."+nom.Replace('/','.'));
                using(var hash=System.Security.Cryptography.SHA256.Create()){
                    if(!String.Equals(BitConverter.ToString(hash.ComputeHash(octets)).Replace("-",""),ligne.Substring(0,64),StringComparison.OrdinalIgnoreCase))
                        throw new IOException("Rendu intégré non conforme.");
                }
                if(destination!=null){
                    var fichier=Path.Combine(destination,nom);
                    Gpt.MakeFolder(Path.GetDirectoryName(fichier));
                    using(var f=new FileStream(fichier,FileMode.CreateNew,FileAccess.Write,FileShare.None))
                        f.Write(octets,0,octets.Length);
                }
            }
        }
        static void BaseIncluse(string stage,CancellationToken token){
            string vers=Path.Combine(stage,"VODKA");
            Gpt.MoteurIntegre(vers);
            Rendu(vers,token);
            foreach(string ligne in Inventaire){
                string nom=ligne.Substring(66);
                if(nom.StartsWith("shader-replace/"))continue;
                Copie(Path.Combine(Bibliotheques,nom),Path.Combine(vers,nom),ligne.Substring(0,64),token);
            }
            File.WriteAllText(Path.Combine(stage,"BUILD.txt"),"HNH GPT "+PaquetPublic.Moteur+" / VODKA 0.7.1\r\ncommit 0a0f39b2\r\n",Encoding.ASCII);
            File.WriteAllText(Path.Combine(vers,"bindings.ini"),"# HNH GPT\r\nNativeAim = 1\r\nMenuMouse = 1\r\n",Encoding.ASCII);
        }
        static string Bin(string dossier){
            string bin=Path.Combine(dossier,"VODKA");
            return File.Exists(Path.Combine(bin,"vodka.exe"))?bin:dossier;
        }
        // On réutilise seulement un exécutable de référence. Sur une ancienne installation
        // modifiée, le secours est vérifié indépendamment de la configuration locale.
        static string Original(string dossier,CancellationToken token){
            string exe=Path.Combine(Bin(dossier),"vodka.exe");
            if(!DetectionLocale.Local(exe))return null;
            string sha=Empreinte(exe,token);
            if(Gpt.BaseKnown(sha))return exe;
            if(Series.Any(k=>Chemins.Memes(dossier,Gpt.Pack(Racine(k)))) && sha==Gpt.OverlayHash()){
                string original=Path.Combine(Gpt.Root,"retour","vodka-lot2.exe");
                if(DetectionLocale.Local(original)&&Empreinte(original,token)==Gpt.Hash)return original;
            }
            return null;
        }
        static readonly string[] Inventaire=Encoding.ASCII.GetString(Gpt.Resource("duo-43r3.sha256"))
            .Split(new[]{'\n','\r'},StringSplitOptions.RemoveEmptyEntries).Where(row=>{
                string nom=row.Substring(66);
                return nom.StartsWith("D3D12/")||nom.StartsWith("dlss/")||nom.StartsWith("fsr/")||nom.StartsWith("shader-replace/");
            }).ToArray();
        static readonly Dictionary<string,string> Variantes=Encoding.ASCII.GetString(Gpt.Resource("duo-rc3-hnh.sha256"))
            .Split(new[]{'\n','\r'},StringSplitOptions.RemoveEmptyEntries)
            .ToDictionary(l=>l.Substring(66),l=>l.Substring(0,64),StringComparer.OrdinalIgnoreCase);
        static bool Compatible(string dossier,CancellationToken token){
            try{
                if(!DetectionLocale.Local(dossier))return false;
                string bin=Bin(dossier);
                if(!DetectionLocale.Local(Path.Combine(bin,"vodka.exe")))return false;
                // Un ancien kit Duo ou une installation sans BUILD.txt peuvent fournir
                // le rendu. Le moteur intégré signé remplace tout exécutable non reconnu.
                foreach(var row in Inventaire){
                    token.ThrowIfCancellationRequested();
                    string nom=row.Substring(66),fichier=Path.Combine(bin,nom);
                    if(!DetectionLocale.Local(fichier)||!File.Exists(fichier))return false;
                    string sha=Empreinte(fichier,token),alt;
                    if(!String.Equals(sha,row.Substring(0,64),StringComparison.OrdinalIgnoreCase)&&
                        (!Variantes.TryGetValue(nom,out alt)||!String.Equals(alt,sha,StringComparison.OrdinalIgnoreCase)))return false;
                }
                return true;
            }catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }
        static bool Ensemble(string jeu){
            return Directory.Exists(Path.Combine(jeu,"data"))&&Directory.Exists(Path.Combine(jeu,"pack"));
        }
        static string Choix(List<string> candidats,string demande){
            if(String.IsNullOrWhiteSpace(demande))return candidats.Count==1?candidats[0]:null;
            return candidats.FirstOrDefault(c=>Chemins.Memes(c,demande));
        }
        // Un seul dossier du jeu en lecture, deux espaces d'écriture. Les repères explicites
        // existants restent prioritaires, y compris si chaque console a sa propre installation.
        internal static AssociationLocale Appliquer(string[] racines,string choixJeu,string choixBase,CancellationToken token){
            var r=new AssociationLocale();
            token.ThrowIfCancellationRequested();
            if(Complet)return r;
            if(GptUpdate.GameActive){r.Occupe=true;return r;}
            var lies=Series.ToDictionary(k=>k,k=>DejaLie(k));
            if(racines==null){
                string ancien=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"HNH-Duo","RC3-Duo-06");
                foreach(var k in Series)if(lies[k]==null)lies[k]=DetectionLocale.JeuLie(Gpt.Pack(DuoSetup.Profile(ancien,k)));
            }
            var deja=new List<string>();
            foreach(string k in Series)Ajouter(deja,lies[k]);
            foreach(string jeu in deja)Ajouter(r.Jeux,jeu);
            var recherche=(racines??new string[0]).ToList();
            foreach(string k in Series)Ajouter(recherche,Gpt.Pack(Racine(k)));
            if(!String.IsNullOrWhiteSpace(choixBase))Ajouter(recherche,choixBase);
            if(!String.IsNullOrWhiteSpace(choixJeu))Ajouter(recherche,choixJeu);
            // Si le premier profil est complet, le second peut réutiliser sa base vérifiée.
            if(choixBase==null && choixJeu==null && deja.Count==1){
                foreach(string k in Series){
                    string pack=Gpt.Pack(Racine(k));
                    if(lies[k]!=null && Compatible(pack,token)){Ajouter(r.Bases,pack);break;}
                }
            }
            if(r.Bases.Count==0){
                if(racines==null)recherche.AddRange(DetectionLocale.Racines());
                foreach(var v in new[]{VersionDuo.R3,VersionDuo.Pc43,VersionDuo.Commune,VersionDuo.Precedente,VersionDuo.Compatible})
                    Ajouter(recherche,v.CoopBin);
                DetectionLocale.Chercher(recherche,token,out var jeuxTrouves,out var basesTrouvees);
                foreach(var jeu in jeuxTrouves)Ajouter(r.Jeux,jeu);
                if(racines==null && r.Jeux.Count==0 && choixJeu==null)
                    foreach(var jeu in DetectionLocale.Approfondir(token))Ajouter(r.Jeux,jeu);
                foreach(var b in basesTrouvees.Distinct(StringComparer.OrdinalIgnoreCase)){
                    if(Compatible(b,token))Ajouter(r.Bases,b);
                }
                if(choixJeu==null && deja.Count==0 && r.Jeux.Count>1){
                    var complets=r.Jeux.Where(Ensemble).ToList();
                    if(complets.Count>0)r.Jeux.RemoveAll(d=>!complets.Contains(d));
                    var indiques=r.Bases.Select(DetectionLocale.JeuLie).Where(d=>d!=null&&r.Jeux.Contains(d,StringComparer.OrdinalIgnoreCase))
                        .Distinct(StringComparer.OrdinalIgnoreCase).ToList();
                    if(indiques.Count==1)choixJeu=indiques[0];
                }
            }
            r.Jeu=choixJeu==null && deja.Count==1?deja[0]:Choix(r.Jeux,choixJeu);
            if(choixJeu!=null&&r.Jeu==null)return r;
            if(r.Jeu==null && deja.Count!=2)return r;
            r.Base=Choix(r.Bases,choixBase);
            if(r.Base==null && choixBase==null && r.Jeu!=null){
                var associees=r.Bases.Where(b=>Chemins.Memes(DetectionLocale.JeuLie(b),r.Jeu)).ToList();
                if(associees.Count==1)r.Base=associees[0];
            }
            if(choixBase!=null && r.Base==null)return r;
            if(r.Base==null && r.Bases.Count>1){
                // Éviter de demander au joueur de choisir entre des copies équivalentes du moteur Duo.
                var outils=r.Bases.Where(b=>!Chemins.Memes(Bin(b),b)).ToArray();
                if(outils.Length==1)r.Base=outils[0];
                else if(outils.Length==0)r.Base=r.Bases[0];
                else{
                    var preferes=outils.Where(b=>Chemins.Memes(b,Gpt.Pack(Gpt.Root))||Chemins.Memes(b,Gpt.Pack(Gpt.ProfileS))).ToList();
                    if(preferes.Count==1)r.Base=preferes[0];
                }
            }
            token.ThrowIfCancellationRequested();
            if(GptUpdate.GameActive){r.Occupe=true;return r;}
            bool libre;
            using(var gate=new Mutex(true,"HNH-GPT-session",out libre)){
                if(!libre){r.Occupe=true;return r;}
                try{
                    foreach(string serie in Series){
                        token.ThrowIfCancellationRequested();
                        if(LancementVodka.VodkaTourne()){r.Occupe=true;break;}
                        var profil=Racine(serie);
                        if(Pret(profil))continue;
                        var jeu=choixJeu!=null?r.Jeu:lies[serie]??r.Jeu;
                        if(jeu==null||!DuoSetup.Compatible(Path.Combine(jeu,DuoSetup.Bin)))continue;
                        string pack=Gpt.Pack(profil);
                        if(Directory.Exists(pack)||File.Exists(pack)){
                            // Ne jamais remplacer une installation ni corriger à l'aveugle
                            // un chemin qui pourrait désigner un disque débranché.
                            if(!r.Relier(pack,jeu,choixJeu!=null,token))r.Incomplet=true;
                            continue;
                        }
                        string baseChoisie=r.Base;
                        if(baseChoisie==null && choixBase==null){
                            var c=r.Bases.Where(b=>Chemins.Memes(DetectionLocale.JeuLie(b),jeu)).ToArray();
                            if(c.Length==1)baseChoisie=c[0];
                        }
                        if(baseChoisie==null && (r.Bases.Count!=0 || !Disponible(token))){
                            // Le salon fonctionne aussi avec le seul jeu local et sa propre base.
                            var salon=new DuoSetup(VersionDuo.R3.Home);
                            if(r.Bases.Count==0 && !File.Exists(DuoSetup.Marker(salon.Home,serie))
                               && !DuoSetup.Linked(salon.Root(serie),serie))salon.Associate(jeu,serie);
                            continue;
                        }
                        string autre=Autre(profil);
                        string partie=RepriseLocale.Source(baseChoisie,jeu,Gpt.Exists(autre)?autre:null);
                        Gpt.CreerLie(baseChoisie,profil,jeu,partie,token);
                        r.Crees++;
                        if(partie!=null)r.Repris++;
                    }
                }finally{gate.ReleaseMutex();}
            }
            return r;
        }

        bool Relier(string pack,string jeu,bool explicite,CancellationToken token){
            if(!Compatible(pack,token)||!DetectionLocale.Local(Path.Combine(pack,"data",Vodka.Titre,"settings.ini")))return false;
            string marker=Path.Combine(pack,"game-dir.txt");
            if(File.Exists(marker)){
                if(!explicite||!DetectionLocale.Local(marker)||new FileInfo(marker).Length>4096)return false;
                File.Copy(marker,marker+".avant-"+Guid.NewGuid().ToString("N"),false);
            }
            if(LancementVodka.VodkaTourne())return false;
            Gpt.Atomic(marker,Encoding.UTF8.GetBytes(jeu));
            Crees++;
            return true;
        }

        // La découverte ne doit pas introduire d'exécutables ou de scripts trouvés
        // à côté d'une base. Seules les pièces attendues entrent dans le nouveau profil.
        static void Copie(string source,string cible,string hash,CancellationToken token){
            token.ThrowIfCancellationRequested();
            if(!DetectionLocale.Local(source)||!File.Exists(source))throw new IOException(Langue.L(
                "Fichier HNH inaccessible. Vérifie ton installation.","HNH file unavailable. Check your installation."));
            Gpt.MakeFolder(Path.GetDirectoryName(cible));
            File.Copy(source,cible,false);
            if(hash!=null && !String.Equals(Empreinte(cible,token),hash,StringComparison.OrdinalIgnoreCase))
                throw new IOException(Langue.L("Composant HNH non reconnu. ","Unknown HNH component. ")+Path.GetFileName(cible));
        }

        internal static void Outils(string pack,string stage,CancellationToken token){
            if(pack==null){BaseIncluse(stage,token);return;}
            string bin=Bin(pack),vers=Path.Combine(stage,"VODKA");
            string exe=Original(pack,token);
            if(exe!=null){
                string sha=Empreinte(exe,token);
                if(!Gpt.BaseKnown(sha))throw new IOException("Base HNH modifiée.");
                Copie(exe,Path.Combine(vers,"vodka.exe"),sha,token);
            }else Gpt.MoteurIntegre(vers);
            string build=Path.Combine(pack,"BUILD.txt"),b=Path.Combine(bin,"bindings.ini");
            if(exe!=null && File.Exists(build)&&new FileInfo(build).Length<=65536)
                Copie(build,Path.Combine(stage,"BUILD.txt"),null,token);
            else File.WriteAllText(Path.Combine(stage,"BUILD.txt"),"HNH GPT "+Appli.VersionTexte+"\r\n",Encoding.ASCII);
            if(File.Exists(b)&&new FileInfo(b).Length<=1048576)
                Copie(b,Path.Combine(vers,"bindings.ini"),null,token);
            else File.WriteAllText(Path.Combine(vers,"bindings.ini"),"# HNH GPT\r\nNativeAim = 1\r\nMenuMouse = 1\r\n",Encoding.ASCII);
            foreach(string row in Inventaire){
                string nom=row.Substring(66),source=Path.Combine(bin,nom),attendu=row.Substring(0,64);
                if(Variantes.ContainsKey(nom)&&String.Equals(Empreinte(source,token),Variantes[nom],StringComparison.OrdinalIgnoreCase))
                    attendu=Variantes[nom];
                Copie(source,Path.Combine(vers,nom),attendu,token);
            }
            foreach(string row in PaquetPublic.ProgrammesR4){
                string nom=row.Substring(66);
                if(nom.EndsWith(".dxil"))continue;
                string source=Path.Combine(bin,"shader-replace",nom);
                if(File.Exists(source))Copie(source,Path.Combine(vers,"shader-replace",nom),row.Substring(0,64),token);
            }
        }
    }
}
