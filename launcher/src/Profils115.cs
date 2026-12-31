// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Collections.Specialized;
using System.IO;
using System.Linq;
using System.Threading;

namespace Hnh {
    // Deux anciens moteurs locaux, différents des fichiers redistribuables.
    // Aucun chemin lu dans un fichier de l'utilisateur ne choisit un exécutable.
    internal static class Profils115 {
        internal const string RacineMods = @"D:\HNH-essais\MODS";
        internal const string RacineR4 = @"D:\HNH-moteur\essai\R4";
        internal const string SoloX = @"D:\HNH-essais\GPT-R4\Parties\Solo-X";
        internal const string EmpreinteR4 = "D02EDE07A3D036775E2B99F029787684D843510D0D1380FE28E7FA029D7549C9";
        internal const string EmpreinteMods = "4407933A605917903B86A631A69E2311591E533B2E6E63C89607D109EB878FA9";
        static bool Moteur(string dossier,string hash) {
            string exe=Path.Combine(dossier,"VODKA","vodka.exe");
            return DetectionLocale.Local(exe) && String.Equals(Hachage.Fichier(exe,null,CancellationToken.None),
                hash,StringComparison.OrdinalIgnoreCase);
        }
        static bool Reconnaitre(bool solo) {
            if(Chemins.DonneesDetournees)return false;
            try {
                if(solo) {
                    string serie=Path.Combine(SoloX,"serie.txt");
                    return DetectionLocale.Local(serie) && new FileInfo(serie).Length<=8 && File.ReadAllText(serie).Trim()=="X"
                        && DetectionLocale.Local(Path.Combine(SoloX,"data",Vodka.Titre,"settings.ini"))
                        && Moteur(SoloX,EmpreinteR4);
                }
                return DetectionLocale.Local(Path.Combine(RacineR4,"cache-promues"))
                    && DetectionLocale.Local(Path.Combine(RacineR4,"data-mods",Vodka.Titre,"settings.ini"))
                    && DetectionLocale.Local(Path.Combine(RacineMods,"menu","shvi","shvi_core.dll"))
                    && Moteur(RacineMods,EmpreinteMods);
            } catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }
        // Détection unique. Aucun changement de racine en cours de partie.
        static Profils115() {} // Attendre que le launcher ait choisi son dossier de données.
        internal static readonly bool Personnel=Reconnaitre(false);
        internal static readonly bool SoloPersonnel=Reconnaitre(true);
        internal static bool PersonnelPour(string serie){return serie=="X"&&Personnel;}
        internal static string DonneesMods {get{return Personnel?Path.Combine(RacineR4,"data-mods"):Path.Combine(KitMods.Racine,"data");}}
        internal static string CacheMods {get{return Personnel?Path.Combine(RacineR4,"cache-promues"):Path.Combine(KitMods.Racine,"cache");}}

        internal static IEnumerable<string> Solos(string serie) {
            if(serie!="X"&&serie!="S")throw new IOException("Profil Online inconnu.");
            if(serie=="X") {
                if(Personnel)yield return Path.Combine(RacineR4,"data-mods");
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
            if(PersonnelPour(serie))yield return Path.Combine(OnlineXS.Local,"Series-X","cache");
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
        // Les réglages que la partie en ligne pose d’elle-même. Le solo, lui, part des seuls noms de la R4.
        static HashSet<string> NomsEnLigne() {
            var noms=new HashSet<string>(StringComparer.Ordinal);
            using(var s=typeof(Profils115).Assembly.GetManifestResourceStream("r8.reglages")){
                if(s==null)return noms;
                using(var r=new StreamReader(s)){string l;while((l=r.ReadLine())!=null){int i=l.IndexOf('=');if(i>0)noms.Add(l.Substring(0,i));}}
            }
            return noms;
        }
        internal static void ReglagesX(StringDictionary env,string partie) {
            // Seuls les réglages de ce moteur, jamais les variables de session, les
            // points de chargement des bibliothèques, la console ou les sauvegardes.
            const string chemin=@"D:\HNH-mods\reglages-moteur.txt";
            if(!Personnel||!DetectionLocale.Local(chemin)||new FileInfo(chemin).Length>65536)return;
            var lignes=File.ReadAllLines(chemin).Select(l=>l.Trim()).Where(l=>l.Length>0&&l[0]!='#').ToArray();
            if(lignes.Length==0||!String.Equals(lignes[0],"moteur="+EmpreinteMods,StringComparison.OrdinalIgnoreCase))return;
            // Sans ces noms, 46 réglages de vitesse et d’image du moteur se perdaient en solo.
            var solo=env.ContainsKey("LARP_HNH_EN_LIGNE")?new HashSet<string>():NomsEnLigne();
            foreach(string ligne in lignes.Skip(1)){
                int i=ligne.IndexOf('=');
                if(i<=0)continue;
                string k=ligne.Substring(0,i),val=ligne.Substring(i+1);
                if(k=="LARP_HNH_LATENCE_CSV"||k=="LARP_HNH_MENU_RELEVE"){
                    if(partie!=null)env[k]=Path.Combine(partie,k=="LARP_HNH_LATENCE_CSV"?"latence.csv":"menus");
                    continue;
                }
                if(!(env.ContainsKey(k)||solo.Contains(k)||k=="LARP_HNH_TRIGGER_RAMP_MS"||k=="LARP_HNH_GACHETTES_VITESSE"||
                    k=="LARP_HNH_LOTS_TEXTURES"||k=="LARP_CARD_TIMES"||k=="LARP_D3D12_DRED"||k=="LARP_HITCH_MS"))continue;
                if(!(k.StartsWith("LARP_HNH_",StringComparison.Ordinal)||k=="LARP_CARD_TIMES"||k=="LARP_HITCH_MS"||
                    k=="LARP_D3D12_DRED"||k=="LARP_STRIPED_SWEEP"||k=="LARP_RAIN_FIX"))continue;
                if(k=="LARP_HNH_DESSINS_CONNUS"||k=="LARP_HNH_MENU_MODS"||k=="LARP_HNH_EN_LIGNE"||
                    k=="LARP_HNH_FG_MAX"||k=="LARP_HNH_KIT_PARESSEUX")continue;
                if(val.Length==0)env.Remove(k);
                else if(System.Text.RegularExpressions.Regex.IsMatch(val,@"\A[a-zA-Z0-9.,_:-]{1,80}\z"))env[k]=val;
            }
        }
    }
}
