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
            return null;
        }

        static string Empreinte(string fichier,CancellationToken token){
            return Hachage.Fichier(fichier,null,token).ToUpperInvariant();
        }
        static bool Compatible(string dossier,CancellationToken token){
            try{
                if(!DetectionLocale.Local(dossier))return false;
                string bin=Path.Combine(dossier,"VODKA"),exe=Path.Combine(bin,"vodka.exe");
                string core=Path.Combine(bin,"D3D12","D3D12Core.dll");
                return DetectionLocale.Local(exe) && DetectionLocale.Local(core)
                    && DetectionLocale.Local(Path.Combine(dossier,"BUILD.txt"))
                    && DetectionLocale.Local(Path.Combine(bin,"bindings.ini"))
                    && DetectionLocale.Local(Path.Combine(bin,"shader-replace"))
                    && Gpt.BaseKnown(Empreinte(exe,token)) && Empreinte(core,token)==Gpt.CoreHash;
            }catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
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
                foreach(var jeu in DetectionLocale.Jeux(recherche,token))Ajouter(r.Jeux,jeu);
                foreach(var b in DetectionLocale.Bases(recherche,token))if(Compatible(b,token))Ajouter(r.Bases,b);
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
                        if(baseChoisie==null){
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
            string bin=Path.Combine(pack,"VODKA"),vers=Path.Combine(stage,"VODKA");
            string exe=Path.Combine(bin,"vodka.exe");
            string sha=Empreinte(exe,token);
            if(!Gpt.BaseKnown(sha))throw new IOException("HNH 0.7.1 / 0.7.6");
            Copie(exe,Path.Combine(vers,"vodka.exe"),sha,token);
            Copie(Path.Combine(pack,"BUILD.txt"),Path.Combine(stage,"BUILD.txt"),null,token);
            Copie(Path.Combine(bin,"bindings.ini"),Path.Combine(vers,"bindings.ini"),null,token);
            var variantes=Encoding.ASCII.GetString(Gpt.Resource("duo-rc3-hnh.sha256"))
                .Split(new[]{'\n','\r'},StringSplitOptions.RemoveEmptyEntries)
                .ToDictionary(l=>l.Substring(66),l=>l.Substring(0,64),StringComparer.OrdinalIgnoreCase);
            foreach(string row in Encoding.ASCII.GetString(Gpt.Resource("duo-43r3.sha256"))
                .Split(new[]{'\n','\r'},StringSplitOptions.RemoveEmptyEntries)){
                string nom=row.Substring(66);
                if(!nom.StartsWith("D3D12/")&&!nom.StartsWith("dlss/")&&!nom.StartsWith("fsr/")&&!nom.StartsWith("shader-replace/"))continue;
                string source=Path.Combine(bin,nom),attendu=row.Substring(0,64);
                if(variantes.ContainsKey(nom)&&String.Equals(Empreinte(source,token),variantes[nom],StringComparison.OrdinalIgnoreCase))
                    attendu=variantes[nom];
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
