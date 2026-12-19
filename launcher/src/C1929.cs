using System;
using System.IO;
using System.Linq;
using System.Diagnostics;
using System.Collections.Generic;
namespace Hnh {
    sealed partial class VuePrincipale {
        internal void ShowRC3(){
            if(C1927.Small || !MoteurTest.V1929.Available || C1929.Retired || LancementVodka.VodkaTourne())return;
            selection=MoteurTest.V1929;
            profil191=C1927.Initial(selection);
        }
    }
    internal static class C1929 {
        internal const string Build="1.9.29",Id="1929",Hash="80EB2666896A3B552EE8229003A32D7E7471E62C92E81A31468DD2970AACDF0E";
        internal static string Workspace {get{return Path.Combine(Gpt.ProfileRoot,"versions",Build);}}
        internal static bool Retired {get{return File.Exists(Path.Combine(Workspace,"repli-c21.txt"));}}
        internal static bool Is(PaquetVodka p){return p!=null && MoteurTest.For(p)==MoteurTest.V1929;}
        internal static void VerifyRoot(string root){
            if(!Chemins.Memes(root,Workspace))throw new IOException("Profil 1.9.29 incohérent.");
            var marker=Path.Combine(root,"serie.txt");
            foreach(string item in new[]{Gpt.Root,Gpt.ProfileRoot,Path.GetDirectoryName(root),root,marker})
                if((File.GetAttributes(item)&FileAttributes.ReparsePoint)!=0)throw new IOException("Lien inattendu.");
            if(File.ReadAllText(marker).Trim()!=C1927.Platform)throw new IOException("Autre console.");
        }
        internal static bool Ready {
            get {
                try{
                    if(!Gpt.Exists(Gpt.ProfileRoot)||!Directory.Exists(Workspace))return false;
                    VerifyRoot(Workspace);return !Retired;
                }catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
            }
        }
        internal static readonly string[] Names={"PSO","THIN","MEMORY","FEED","IO","PREP","QUEUE","PIPE","CACHE","INDEX","STREAM","UPLOAD","RETURN","STORAGE","DISPATCH","FLOW"};
        internal static readonly string[] Flags=Names.Select(k=>"LARP_HNH_C29_"+k).ToArray();
        internal static readonly string[] Keys=Names.Select(k=>"pc-"+k.ToLowerInvariant()).ToArray();
        internal static readonly string[] Ids=C1926.Ids27.Concat(Keys).ToArray();
        internal static readonly string[] Labels=C1926.Labels27.Concat(new[]{"Pipelines","Traduction PC","Mémoire PC","Écritures GPU","Décompression","Préparation","File CPU","File de pipelines","Cache zlib","Index mémoire","Textures PC","Envois GPU","Retours CPU","Stockage","Lots textures","Les quatre"}).ToArray();
        internal static readonly string[] Tips=C1926.Details27.Concat(new[]{
            "Anticipe certains pipelines déjà connus quand la mémoire et les travailleurs le permettent.",
            "Évite de remettre en priorité des traductions terminées depuis la fermeture de la liste.",
            "Évite des recherches inutiles et limite les réserves libres si la pression sur la RAM persiste.",
            "Évite de marquer deux fois une zone déjà prête pour la même soumission. Les octets sont toujours écrits.",
            "Réutilise certains tampons libérés de même taille, si la mémoire le permet.",
            "Simplifie le contrôle des plages après envoi. Les vérifications de dépendances sont conservées.",
            "Évite de parcourir une longue file à la recherche de tâches déjà parties.",
            "Réduit les prises de verrou pour un même pipeline après confirmation de sa première demande.",
            "Réduit les recherches répétées lors du remplacement de blocs décompressés.",
            "Réutilise les tampons de préparation et évite la table de recherche pour les petits lots.",
            "Adapte le rangement des textures à la charge des transferts et au budget VRAM. Les niveaux de détail restent inchangés.",
            "Évite de marquer deux fois la même zone mémoire avant l’envoi au GPU. Chaque écriture reste exécutée.",
            "Prépare les retours des textures vers le CPU uniquement pour les destinations suivies.",
            "Réveille les producteurs en attente de place et préserve la publication des résultats dans l’ordre.",
            "Transmet directement les groupes de commandes de textures sans liste intermédiaire.",
            "Essai combiné des quatre gestionnaires de flux. Vérifie leur activité dans le comparatif après la partie."

        }).ToArray();
        static string PathPolicy {get{return Path.Combine(Workspace,"envoi-1929.txt");}}
        internal static int Selection(){return C1925.ReadChoice(PathPolicy,Retired,Ids);}
        internal static void Save(string v){C1925.StoreChoice(PathPolicy,Retired,Ids,v);}
        internal static void Clear(ProcessStartInfo cmd){
            foreach(var k in Flags)cmd.EnvironmentVariables.Remove(k);
        }
        internal static void Configure(ProcessStartInfo cmd,string id){
            Clear(cmd);
            if(!Ids.Contains(id))throw new IOException("Essai 1.9.29 inconnu.");
            int i=Array.IndexOf(Keys,id);
            C1926.SetProfile(cmd,true,true,i<0?id:"cpu");
            if(i<0)return;
            var env=cmd.EnvironmentVariables;
            env[Flags[i]]="1";
            env[C1926.Requested]=id;
        }
        internal static readonly string[] Evidence={
            "hnh c29 pso warm","hnh c29 thin applied=true","hnh c29 memory=1",
            "hnh c29 feed enabled=true","hnh c29 io=1","hnh c29 prep enabled=true",
            "hnh c29 queue enabled=true","hnh c29 pipe enabled=true","hnh c29 cache enabled=true",
            "hnh c29 index enabled=true","hnh c29 stream enabled=true",
            "hnh c29 route enabled=upload","hnh c29 route enabled=return","hnh c29 route enabled=storage",
            "hnh c29 route enabled=dispatch","hnh c29 route enabled=flow"
        };
        internal static string Observed(IEnumerable<string> lines){
            var active=new HashSet<int>();
            var core=new List<string>();
            foreach(var line in lines){
                if(line.Contains("hnh c26 submission policy=")||line.Contains("hnh c27 applied=")) core.Add(line);
                if(!line.Contains("hnh c29 "))continue;
                for(int i=0;i<Evidence.Length;i++)if(Evidence[i].StartsWith("hnh c29 route ",StringComparison.Ordinal)
                    ?line.TrimEnd().EndsWith(Evidence[i],StringComparison.Ordinal):line.Contains(Evidence[i]))active.Add(i);
                if(line.Contains("hnh c29 route enabled=") && !Evidence.Any(v=>v.StartsWith("hnh c29 route ",StringComparison.Ordinal)&&line.TrimEnd().EndsWith(v,StringComparison.Ordinal)))return "unknown";
            }
            string actual=C1926.Observed27(core);
            if(active.Count==0)return actual;
            return actual=="cpu" && active.Count==1?Keys[active.First()]:"unknown";
        }
    }
}
