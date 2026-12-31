// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Collections.Specialized;
using System.IO;
using System.Linq;
using System.Threading;

namespace Hnh {
    // Les historiques restent locaux. Chaque profil garde sa propre progression.
    internal static class Profils115 {
        internal static string DonneesMods {get{return Path.Combine(KitMods.Racine,"data");}}
        internal static string CacheMods {get{return Path.Combine(KitMods.Racine,"cache");}}
        internal static IEnumerable<string> Solos(string serie) {
            if(serie!="X"&&serie!="S")throw new IOException("Profil Online inconnu.");
            if(serie=="X") {
                yield return Path.Combine(CommunR4.Workspace,"data");
            }
            yield return Path.Combine(CommunR3.Racine,"Solo-"+serie,"data");
            yield return Path.Combine(Gpt.Pack(DuoSetup.Profile(Gpt.Root,serie)),"data");
        }
        static IEnumerable<string> Candidats(string serie) {
            if(serie=="X") {
                yield return Path.Combine(CommunR4.Workspace,"cache");
                yield return CacheMods;
                yield return Path.Combine(KitMods.Racine,"cache-en-ligne");
            }
            yield return Path.Combine(CommunR3.Racine,"Solo-"+serie,"cache");
            string profil=DuoSetup.Profile(Gpt.Root,serie);
            yield return Path.Combine(Gpt.Pack(profil),"cache");
            yield return Path.Combine(profil,"versions","1.9.43","cache");
        }
        internal static bool Historique(string dossier) {
            // Le lecteur Rust accepte quatre dossiers distincts, séparés par des points-virgules.
            if(String.IsNullOrEmpty(dossier)||dossier.IndexOf(';')>=0||!DetectionLocale.Local(dossier))return false;
            var p=Path.Combine(dossier,"pipelines");
            foreach(string nom in new[]{"created-shaders.bin","created-pipelines.bin","drawn-pipelines.txt","quad-pipelines.txt"}){
                var f=Path.Combine(p,nom);
                if(nom=="quad-pipelines.txt"&&!File.Exists(f))continue;
                if(!DetectionLocale.Local(f))return false;
            }
            return CommunR3.Historique43(dossier);
        }
        // « livre » : la liste du launcher (Images1161), toujours la première. Un cache neuf connaît ainsi les programmes d'une partie en ligne.
        internal static void Historiques(StringDictionary env,string serie,string cache,string livre=null) {
            string[] lus=(livre==null?new string[0]:new[]{livre}).Concat(Candidats(serie).Distinct(StringComparer.OrdinalIgnoreCase)
                .Where(p=>!Chemins.Memes(p,cache)&&Historique(p))).Take(4).ToArray();
            env.Remove("LARP_HNH_DESSINS_CONNUS");
            if(lus.Length>0)env["LARP_HNH_DESSINS_CONNUS"]=String.Join(";",lus);
            string pret=lus.Length>0||Historique(cache)?"1":"0";
            env["LARP_LAZY_PIPELINES"]=env["LARP_LAZY_DRAWN_REPLAY"]=pret;
        }
        internal static void Code(StringDictionary env) {
            env.Remove("HNH_CODE_FICHIER");
            string f=Hnh.CodeSession.Fichier;
            if(!String.IsNullOrWhiteSpace(f))env["HNH_CODE_FICHIER"]=f;
        }
    }
}
