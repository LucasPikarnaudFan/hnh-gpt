// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Collections.Generic;
using System.Collections.Specialized;
using System.Windows;
using System.Windows.Controls;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;

namespace Hnh {
    internal static class GenerationOnline {
        internal static string[] Choix(int limite,bool kit,bool fsr) {
            var liste=new List<string>{"profil","off"};
            if(kit&&(limite==2||limite==4))for(int n=2;n<=limite;n++)liste.Add("dlss"+n);
            if(fsr)liste.Add("fsr2");
            return liste.ToArray();
        }
        static IniVodka Profil() {
            try {
                string p=Path.Combine(OnlineXS.Donnees,Vodka.Titre,"settings.ini");
                if(!File.Exists(p)||!DetectionLocale.Local(p)||new FileInfo(p).Length>1048576)return null;
                var ini=new IniVodka(p);
                return ini.Existe&&ini.Erreur==""?ini:null;
            }catch(IOException){return null;}catch(UnauthorizedAccessException){return null;}
        }
        internal static bool ProfilFsr() {
            var ini=Profil();
            return ini!=null&&(ini.Valeur("upscaler")=="fsr"||Mode(ini)=="fsr2");
        }
        internal static string Mode(IniVodka ini) {
            if(ini==null)return "off";
            var m=(ini.Valeur("frame_generation")??"off").ToLowerInvariant();
            if(m=="off")return "off";
            var g=(ini.Valeur("frame_generator")??"").ToLowerInvariant();
            if(m=="2x"&&g=="fsr")return "fsr2";
            if((m=="2x"||m=="3x"||m=="4x")&&g=="dlss")return "dlss"+m[0];
            return "auto";
        }
        internal static string ModeProfil(){return Mode(Profil());}
        // Ne pas substituer le générateur. La reconstruction est indépendante du
        // générateur et reste inchangée quand ce PC dispose du module sélectionné.
        internal static void Regler(IniVodka ini,string mode,bool dlss,bool fsr) {
            if(mode=="off"){Gpt.SetGeneration(ini,"","off");return;}
            if(mode!="fsr2"&&mode!="dlss2"&&mode!="dlss3"&&mode!="dlss4")
                throw new IOException("Générateur inconnu.");
            if(!dlss&&!fsr)throw new IOException("Vérifie les composants DLSS et FSR avant de jouer.");
            var moteur=mode=="fsr2"?"fsr":"dlss";
            var up=(ini.Valeur("upscaler")??"").ToLowerInvariant();
            if(!((up=="dlss"&&dlss)||(up=="fsr"&&fsr)))
                ini.Poser("upscaler",moteur=="dlss"&&dlss?"dlss":fsr?"fsr":"dlss");
            Gpt.SetGeneration(ini,moteur,mode.Substring(mode.Length-1)+"x");
        }
        // L'appelant détient le verrou de la partie et a déjà sauvegardé ce profil.
        internal static void Appliquer(string mode,string serie,StringDictionary env) {
            if(serie!=OnlineXS.Serie)throw new IOException("Le profil Online a changé.");
            int limite;
            int.TryParse(env["LARP_HNH_FG_MAX"],out limite);
            bool kit=env["LARP_STREAMLINE_DIR"]==Gpt.StreamlinePath&&KitStreamline.CheckForLaunch();
            if(!Choix(limite,kit,env["LARP_FSR_PATH"]!=null).Contains(mode))
                throw new IOException("Générateur indisponible. Vérifie les composants ou garde le réglage de la partie.");
            string chemin=Path.Combine(OnlineXS.Donnees,Vodka.Titre,"settings.ini");
            if(!DetectionLocale.Local(chemin)||!File.Exists(chemin)||new FileInfo(chemin).Length>1048576)
                throw new IOException("Impossible de vérifier les réglages Online.");
            var ini=new IniVodka(chemin);
            if(!ini.Existe||ini.Erreur!="")throw new IOException("Impossible de lire les réglages Online.");
            string avant=ini.Texte();
            bool dlss=env["LARP_DLSS_PATH"]!=null,fsr=env["LARP_FSR_PATH"]!=null;
            if(mode=="profil"){
                // Les anciens profils RTX 20/30 pouvaient pointer F10 vers DLSS-G
                // alors que seule la reconstruction DLSS était installée. Corriger
                // le fournisseur inutilisable, sans jamais allumer la génération.
                if(Mode(ini)!="off")return;
                string precedent=ini.Valeur("frame_generator");
                if(precedent=="dlss"&&(!kit||limite<2)&&fsr)ini.Poser("frame_generator","fsr");
                else if(precedent=="fsr"&&!fsr&&kit&&limite>=2&&dlss)ini.Poser("frame_generator","dlss");
            }else Regler(ini,mode,dlss,fsr);
            if(ini.Texte()!=avant)ini.Ecrire();
        }
    }

    sealed partial class VuePrincipale {
        string choixGenerationOnline="profil";
        FrameworkElement ReglageGenerationOnline(bool libre) {
            int limite=Gpt.MaxCard.Value;
            bool fsr=RuntimesXS.OptionVue(OnlineXS.Bin,"fsr"),dlss=RuntimesXS.OptionVue(OnlineXS.Bin,"dlss");
            bool kit=KitStreamline.Ready&&(fsr||dlss);
            string profil=GenerationOnline.ModeProfil();
            var valeurs=GenerationOnline.Choix(limite,kit,fsr);
            if(!valeurs.Contains(choixGenerationOnline))choixGenerationOnline="profil";
            Func<string,string> nom=v=>v=="profil"?L("Profil","Profile"):v=="off"?L("Sans","Off"):
                v=="fsr2"?"FSR ×2":"DLSS ×"+v.Substring(4);
            var positions=valeurs.Select(v=>new Position("online-fg-"+v,nom(v),v==choixGenerationOnline,
                ()=>{if(!onlineOccupe&&!VerrouVersion){choixGenerationOnline=v;Rafraichir();}})).ToArray();
            string etat=profil=="auto"?L("Automatique","Automatic"):nom(profil);
            string texte=L("Profil F10 sur ce PC · ","F10 profile on this PC · ")+etat+L(". Le pilote confirme le multiplicateur en jeu.",". The driver confirms the multiplier in game.");
            if(limite<2&&fsr)texte+=L(" Utilise FSR ×2 sur cette carte."," Use FSR ×2 on this GPU.");
            if(!fsr&&limite<2)texte+=L(" Le module FSR manque."," FSR is missing.");
            if(limite>=2&&!kit)texte+=L(" DLSS-G ou la reconstruction manque."," DLSS-G or upscaling is missing.");
            if(choixGenerationOnline=="profil"&&profil!="auto"&&!valeurs.Contains(profil))
                texte+=L(" Ce mode est indisponible ici. Choisis un autre mode."," This mode is unavailable here. Pick another mode.");
            var section=Ui.Pile(Ui.Section(L("Génération d’images en ligne","Online frame generation")),
                Briques.Positions("online-framegen",L("Génération d’images","Frame generation"),libre,positions).Marge(0,5,0,6),
                Ui.Note(texte));
            if(!fsr||limite>=2&&!kit)
                section.Children.Add(Ui.Rangee(B("xs-fg-reparer",L("Préparer les autres modes","Prepare other modes"),()=>PreparationAuto(true),null,libre)).Marge(0,6,0,0));
            return section.Marge(0,6,0,2);
        }
    }
}
