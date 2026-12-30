// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;

namespace Hnh {
    // Diagnostic local commun au solo et à R8. Ne pas déplacer de données ou de sauvegardes.
    internal static class DemarrageJeu {
        internal const int Point=unchecked((int)0x80000003);
        internal const string Prefixe="HNH-DEMARRAGE ";
        internal sealed class Incomplet:IOException {internal Incomplet(string message):base(message){}}
        static string L(string fr,string en){return Langue.L(fr,en);}
        // Tailles de référence Xbox Series 1.0.2.1. Une taille différente ne prouve
        // pas à elle seule une corruption, notamment pour une copie personnalisée.
        internal static readonly Dictionary<string,long> Archives=new Dictionary<string,long>{
            {"appdata0.rpf",8880},{@"data\ttdb\graphics\ttdb_graphics.ttpf",34411776},
            {"anim.rpf",4407626384},{"audio.rpf",28543454672},{"common.rpf",6642192},
            {"data.rpf",481544304},{"levels.rpf",76155065056},{"movies.rpf",8832481776},
            {"navmeshes.rpf",6707512496},{"packs.rpf",4798213264},{"script.rpf",4358960},
            {"shaders.rpf",411695600},{"textures.rpf",192585024}
        };
        static long Taille(string chemin){
            try{
                if(!DetectionLocale.Local(chemin)||!File.Exists(chemin))return -1;
                return new FileInfo(chemin).Length;
            }catch(IOException){return -1;}catch(UnauthorizedAccessException){return -1;}
        }
        internal static string Manquant(string jeu,bool strict=false){
            foreach(var ligne in Archives){
                var n=Taille(Path.Combine(jeu,ligne.Key));
                if(n<=0||(strict&&n!=ligne.Value))return ligne.Key;
            }
            return "";
        }
        static IEnumerable<string> Autres(){
            if(Chemins.DonneesDetournees)yield break;
            foreach(var lieu in DetectionLocale.Jeux(DetectionLocale.Racines(),CancellationToken.None))yield return lieu;
            foreach(var lieu in DetectionLocale.Approfondir(CancellationToken.None))yield return lieu;
        }
        internal static string Resoudre(string jeu,IEnumerable<string> autres,bool strict=false){
            string absent=Manquant(jeu,strict);
            if(absent=="")return jeu;
            var vus=new HashSet<string>(StringComparer.OrdinalIgnoreCase){jeu};
            string courant=Path.Combine(jeu,DuoSetup.Bin),empreinte=null;
            foreach(string autre in autres){
                if(String.IsNullOrEmpty(autre)||!vus.Add(autre)||!DetectionLocale.JeuValide(autre)||Manquant(autre,true)!="")continue;
                // Un exécutable découvert sur le disque doit être identique à celui qui a été associé.
                try{
                    var candidat=Path.Combine(autre,DuoSetup.Bin);
                    if(Taille(courant)<=0||Taille(courant)!=Taille(candidat))continue;
                    if(empreinte==null)empreinte=Hachage.Fichier(courant,null,CancellationToken.None);
                    if(empreinte==Hachage.Fichier(candidat,null,CancellationToken.None))return autre;
                }catch(IOException){}catch(UnauthorizedAccessException){}
            }
            if(strict)throw new Incomplet(L("Taille inhabituelle, vérifie ce fichier dans ta copie du jeu · ","Unexpected size, check this game file · ")+absent);
            throw new Incomplet(L("Fichier du jeu absent, vide ou inaccessible · ","Game file missing, empty or inaccessible · ")+absent+
                L(". Branche le disque contenant ta copie complète ou restaure ce fichier depuis ta copie, puis relance.",
                  ". Connect the drive with your complete game or restore this file from your copy and try again."));
        }
        // Une autre installation n'est utilisée que par ce processus. Les associations et le profil restent intacts.
        internal static string Verifier(string jeu){return Resoudre(jeu,Autres());}
        internal static bool Verifier(ProcessStartInfo cmd,bool strict=false){
            string jeu=cmd.EnvironmentVariables["LARP_GAME_DIR"];
            if(String.IsNullOrWhiteSpace(jeu))return false;
            string autre=Resoudre(jeu,Autres(),strict);
            if(autre==jeu)return false;
            string attendu="run \""+Path.Combine(jeu,DuoSetup.Bin)+"\" ";
            if(!cmd.Arguments.StartsWith(attendu,StringComparison.OrdinalIgnoreCase))throw new Incomplet(L("Vérifie le dossier du jeu.","Check the game folder."));
            cmd.Arguments="run \""+Path.Combine(autre,DuoSetup.Bin)+"\" "+cmd.Arguments.Substring(attendu.Length);
            cmd.EnvironmentVariables["LARP_GAME_DIR"]=autre;
            Console.WriteLine(Prefixe+L("Copie locale complète retrouvée.","Complete local game found."));
            return true;
        }

        // Les deux fichiers play.log sont recréés à chaque lancement. N'utiliser
        // que le dernier arrêt non traité, jamais une ancienne pile ou une exception récupérée.
        static readonly Regex Site=new Regex(@"(?im)^[ \t]*(?:larp: )?unhandled exception (0x[0-9a-f]{8}) at ([^\r\n]{1,250})");
        static readonly Regex Image=new Regex(@"\Alarp-image-[a-z0-9_-]+\.dll\+0x0*([0-9a-f]{1,8})(?![a-z0-9])",RegexOptions.IgnoreCase|RegexOptions.CultureInvariant);
        static string Fin(string file){
            try{
                if(!DetectionLocale.Local(file)||!File.Exists(file))return "";
                using(var f=new FileStream(file,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete)){
                    f.Position=Math.Max(0,f.Length-262144);
                    using(var r=new StreamReader(f,Encoding.UTF8))return r.ReadToEnd();
                }
            }catch(IOException){return "";}catch(UnauthorizedAccessException){return "";}
        }
        internal static string Offset(string extrait){
            var arrets=Site.Matches(extrait);
            if(arrets.Count==0)return "";
            var m=arrets[arrets.Count-1];
            if(!String.Equals(m.Groups[1].Value,"0x80000003",StringComparison.OrdinalIgnoreCase))return "";
            var module=Image.Match(m.Groups[2].Value);
            return module.Success?module.Groups[1].Value.ToLowerInvariant():"";
        }
        internal static string Lire(string logs){
            var erreurs=Fin(Path.Combine(logs,"play.log.err"));
            return Offset(Site.IsMatch(erreurs)?erreurs:Fin(Path.Combine(logs,"play.log")));
        }
        internal static string Dernier(string logs,string donnees,int pid,DateTime depart){
            string erreurs=Fin(Path.Combine(logs,"play.log.err"));
            if(Site.IsMatch(erreurs))return Offset(erreurs);
            string sortie=Fin(Path.Combine(logs,"play.log"));
            if(Site.IsMatch(sortie))return Offset(sortie);
            if(String.IsNullOrEmpty(donnees)||pid<=0)return "";
            var extrait=Fin(Path.Combine(donnees,Vodka.Titre,"crashes.log"));
            var entrees=Regex.Matches(extrait,@"(?m)^unix time ([0-9]{9,11}), process ([0-9]{1,10})\b");
            if(entrees.Count==0)return "";
            var m=entrees[entrees.Count-1];
            long instant;
            if(m.Groups[2].Value!=pid.ToString(System.Globalization.CultureInfo.InvariantCulture)
                ||!long.TryParse(m.Groups[1].Value,out instant)
                ||instant<new DateTimeOffset(depart.ToUniversalTime()).ToUnixTimeSeconds()
                ||instant>DateTimeOffset.UtcNow.ToUnixTimeSeconds()+1)return "";
            return Offset(extrait.Substring(m.Index));
        }
        internal static bool MemeOrdre(string fichier,string hash){
            try{
                return !String.IsNullOrEmpty(hash)&&Taille(fichier)>0&&Taille(fichier)<=262144
                    &&Hachage.Fichier(fichier,null,CancellationToken.None)==hash;
            }catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }
        internal static string Message(string site){
            string intro="0x80000003"+(site.Length==0?"":" +0x"+site)+" · ";
            switch(site){
                case "2237178":case "2237320":return intro+L("Vérifie appdata0.rpf à côté du jeu.","Check appdata0.rpf next to the game.");
                case "3e42541":return intro+L(@"Vérifie data\ttdb\graphics\ttdb_graphics.ttpf dans le jeu.",@"Check data\ttdb\graphics\ttdb_graphics.ttpf in the game folder.");
                case "1ce6e13":case "29defb1":return intro+L("Une archive du jeu semble endommagée. Vérifie ta copie locale.","A game archive may be damaged. Verify your local copy.");
                case "2215c35":case "23cf683":return intro+L("Délai de chargement dépassé. Le cache a été conservé.","Loading timed out. The cache was kept.");
                case "2219650":case "247af2d":return intro+L("Blocage possible du rendu. Vérifie les réglages d’image.","Possible rendering failure. Check picture settings.");
                default:return intro+L("Arrêt interne non identifié. Consulte le dernier diagnostic.","Unknown internal stop. See the latest diagnostics.");
            }
        }
        // Pas de récursion. La deuxième sortie est définitive, y compris si le code est identique.
        internal static int AvecReprise(Func<bool,int> lancer,Func<bool> possible){
            int code=lancer(false);
            return code==Point&&possible()?lancer(true):code;
        }
        internal static bool Reprise(ProcessStartInfo cmd,string site,TimeSpan duree){
            if(duree<TimeSpan.Zero||duree>TimeSpan.FromMinutes(3))return false;
            if(site=="2215c35"||site=="23cf683")return duree.TotalSeconds>=29;
            if(site=="2237178"||site=="2237320"||site=="3e42541"||site=="1ce6e13"||site=="29defb1")
                return Verifier(cmd,true);
            if(site!="2219650"&&site!="247af2d")return false;
            // Réglages temporaires de ce seul processus, sans réécriture du fichier utilisateur.
            var env=cmd.EnvironmentVariables;
            env["LARP_RESOLUTION"]="1920x1080";
            env["LARP_UPSCALER_SCALE"]="quality";
            env["LARP_FRAME_GENERATION"]="off";
            return true;
        }
    }
}
