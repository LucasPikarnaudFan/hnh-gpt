// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;

namespace Hnh {
    // Les apparences permises en ligne : le numero que le jeu connait, et son nom. La liste vient de ce launcher, jamais d'un autre joueur ;
    // hnh-online et le jeu la lisent dans <racine>\social\catalogue.json. Les numeros viennent du menu F4 : ses personnages (trainer_data.inc),
    // ses curseurs de corps (hnh_corps.hpp), sa garde-robe (hnh_garde.hpp) ; les noms, des etiquettes du jeu (script_hashes.tsv). Un numero
    // sans etiquette n'est pas ici. A, B, C : plusieurs personnages ont la meme etiquette. 0 : celui par defaut.
    static class OnlineCatalogue {
        sealed class Choix {
            internal uint Code; internal string Fr,En;
        }
        static Choix C(uint code,string fr,string en){return new Choix{Code=code,Fr=fr,En=en};}
        static readonly Dictionary<string,Choix[]> Listes=new Dictionary<string,Choix[]>(StringComparer.Ordinal){
            {"modeles",new[]{
                C(0x072B3FF4,"Jason","Jason"),C(0xD058819F,"Lucia","Lucia"),C(0x89F3B0F2,"Chester","Chester"),C(0xBF1039AF,"Shanese","Shanese"),C(0xE71C90BB,"Vicki","Vicki"),
                C(0x262B0CC1,"Vendeur d’épicerie","Deli clerk"),C(0x30758620,"Employé de station-service","Gas station clerk"),C(0x7E6527FF,"Concierge","Concierge"),
                C(0x0DAA44C8,"Gardien de l’île privée","Private island guard"),C(0xD22B5422,"Videur du Vyb","Vyb bouncer"),
                C(0x275465E6,"Videur de club A","Club bouncer A"),C(0x187E483A,"Videur de club B","Club bouncer B"),C(0x3C9CB639,"Videur de club C","Club bouncer C"),
                C(0x032E1164,"Danseur ou danseuse A","Dancer A"),C(0x72516FA9,"Danseur ou danseuse B","Dancer B")}},
            {"morphologies",new[]{
                C(0x810AE21C,"Très mince","Very slim"),C(0x4F4DFE20,"Mince","Slim"),C(0xB452EB93,"Musclée","Muscular"),C(0xDBAE3055,"Très musclée","Very muscular"),
                C(0x656A50C6,"Ronde","Heavy"),C(0x5FA94A74,"Très ronde","Very heavy")}},
            {"coiffures",new[]{
                C(0x1D6DBB2B,"Cheveux rasés","Buzz cut"),C(0x451662A6,"Coupe en brosse","Crew cut"),C(0xE4618358,"Coupe César","Caesar cut"),C(0xE77F53FC,"Coiffure rideau A","Curtains haircut A"),
                C(0x684BD597,"Coiffure rideau B","Curtains haircut B"),C(0xE2E1E38B,"Cheveux mi-longs","Mid-length hair"),C(0x118AC349,"Coiffure banane","Quiff"),C(0xD126E5EE,"Pompadour","Pompadour"),
                C(0xD03F4354,"Coupe mulet","Mullet"),C(0x814E4530,"Crête","Mohawk"),C(0xF85F4B22,"Coupe afro","Afro"),C(0x119F64E5,"Coupe haute","High top"),C(0x7348FD6E,"Dreadlocks","Dreadlocks"),
                C(0xEE6F675B,"Carré","Bob"),C(0x10F8FBB0,"Carré mi-long","Mid-length bob"),C(0xB2DAA974,"Carré long","Long bob"),C(0x75E3010B,"Chignon","Bun"),C(0x6E3C12FE,"Demi-chignon","Half bun"),
                C(0xBDB85BA0,"Chignon haut","Top bun"),C(0xA1D959D6,"Queue-de-cheval","Ponytail"),C(0xC3434CE0,"Cheveux longs","Long hair")}},
            // Le menu n'a pas de liste fixe de tenues entieres : aucune ici, plutot qu'un numero au hasard.
            {"tenues",new Choix[0]},
            {"accessoires",new[]{C(0x5A5DABEC,"Collier de perles","Bead necklace")}},
        };
        internal static List<uint> Codes(string liste){return Listes[liste].Select(c=>c.Code).ToList();}
        // Nul : ce numero n'est pas dans la liste.
        internal static string Nom(string liste,uint code){
            var c=Listes[liste].FirstOrDefault(x=>x.Code==code);
            return c==null?null:Langue.L(c.Fr,c.En);
        }
        // « noms » : pour qui lit le fichier ; hnh-online et le jeu ne s'en servent pas.
        internal static string Json(){
            var o=new Dictionary<string,object>();
            foreach(var l in Listes)o[l.Key]=l.Value.Select(c=>c.Code).Concat(l.Key=="modeles"?new uint[]{0}:new uint[0]).OrderBy(c=>c).ToArray();
            o["repli"]=0;
            o["noms"]=Listes.Values.SelectMany(l=>l).ToDictionary(c=>c.Code.ToString(),c=>(object)c.Fr);
            return Online.Json(o);
        }

        static string pose;         // la racine ou la liste est deja en place
        // Au premier usage, puis quand un launcher plus recent en a une autre. Seulement dans un dossier qui porte deja la marque de HNH Online :
        // sans elle, hnh-online refuserait un dossier ou quelque chose est deja ecrit.
        internal static void Poser(string racine){
            if(pose==racine)return;
            try{
                if(!File.Exists(Path.Combine(racine,"HNH-ONLINE.marque")))return;
                string f=Path.Combine(racine,"social","catalogue.json");
                if(File.Exists(f))Gpt.Plain(f);
                Gpt.Atomic(f,new UTF8Encoding(false).GetBytes(Json()));
                pose=racine;
            }catch(IOException e){Journal.Erreur("HNH Online : la liste des apparences",e);}catch(UnauthorizedAccessException e){Journal.Erreur("HNH Online : la liste des apparences",e);}
        }
    }
}
