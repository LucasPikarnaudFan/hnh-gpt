// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;

namespace Hnh {
    // La partie avec mods a son propre settings.ini. Un choix de la page « Image » y écrit la même ligne que dans celui de la partie normale, par
    // le même chemin : jeu fermé, écriture d’un coup, copie d’avant. Aucun des deux fichiers n’est jamais recopié sur l’autre.
    static class ImageAvecMods {
        internal static string Ini {get{return Path.Combine(Profils115.DonneesMods,Vodka.Titre,"settings.ini");}}
        // Le même paquet, avec les réglages de la partie avec mods. Rien tant qu’elle n’en a pas : sa première partie prendra ceux de la normale.
        internal static PaquetVodka De(PaquetVodka p){
            return MoteurTest.For(p)==MoteurTest.V1943R4&&ModsGpt.Present&&File.Exists(Ini)?new PaquetVodka{Dossier=p.Dossier,Cle=p.Cle,NotreBuild=true,ReglagesC23=Ini}:null;
        }
        internal static bool Est(PaquetVodka p){return p.ReglagesC23!=null;}
    }
    sealed partial class VuePrincipale {
        // Les réglages que la prochaine partie prendra : ce sont eux que la page montre.
        PaquetVodka PaquetImage {get{var p=PaquetChoisi;return ModsActifs?ImageAvecMods.De(p)??p:p;}}
        // Un geste de la page Image : sur les réglages montrés, puis sur ceux de l’autre partie. Refusé par les premiers, il ne touche à rien ;
        // refusé par les seconds, le joueur le lit.
        void DansLesDeux(PaquetVodka p,Action<PaquetVodka> geste,string message){
            string rate="";
            try{
                geste(p);
                var autre=ImageAvecMods.Est(p)?PaquetChoisi:ImageAvecMods.De(p);
                if(autre!=null)try{geste(autre);}
                catch(Exception ex){
                    Journal.Erreur("Réglages d’image de l’autre partie",ex);
                    rate=(ImageAvecMods.Est(p)?L(" Mais pas dans ta partie normale : "," But not in your normal game: "):L(" Mais pas dans la partie avec mods : "," But not in the game with mods: "))+ex.Message;
                }
            }catch(Exception ex){Rafraichir();Dire(ex.Message,"Alerte");return;}
            Rafraichir();Dire(message+rate,rate.Length==0?"Bon":"Alerte");
        }
        void ImageR4(PaquetVodka p,Action<PaquetVodka> geste,string message){
            if(!VerrouVersion&&selection==MoteurTest.V1943R4)DansLesDeux(p,geste,message);
        }
    }
}
