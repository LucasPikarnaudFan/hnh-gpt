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
            bool nvidia=kit&&(limite==2||limite==4);
            if(fsr||nvidia)liste.Add("auto2");
            if(nvidia)for(int n=2;n<=limite;n++)liste.Add("dlss"+n);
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
            if(m=="off"||m=="default"||m=="")return "off";
            var g=(ini.Valeur("frame_generator")??"").ToLowerInvariant();
            if(m=="2x"&&(g=="default"||g==""))return "auto2";
            if(m=="2x"&&g=="fsr")return "fsr2";
            if((m=="2x"||m=="3x"||m=="4x")&&g=="dlss")return "dlss"+m[0];
            return "auto";
        }
        internal static string ModeProfil(){return Mode(Profil());}
        // "default" est une sélection du moteur à partir des capacités du
        // pilote. Le multiplicateur reste explicite (default le désactiverait).
        static void Automatique(IniVodka ini,bool kit,bool dlss,bool fsr) {
            if(!fsr&&!(kit&&dlss))return;
            string source=kit&&fsr?"default":kit?"dlss":"fsr";
            ini.Poser("upscaler",dlss&&fsr?"default":fsr?"fsr":"dlss");
            Gpt.SetGeneration(ini,source,"2x");
        }
        // Un choix explicite reste distinct du mode automatique.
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
            bool dlss=env["LARP_DLSS_PATH"]!=null,fsr=env["LARP_FSR_PATH"]!=null;
            bool kit=(limite==2||limite==4)&&(dlss||fsr)&&env["LARP_STREAMLINE_DIR"]==Gpt.StreamlinePath&&KitStreamline.CheckForLaunch();
            var disponibles=Choix(limite,kit,fsr);
            if(!disponibles.Contains(mode))
                throw new IOException("Générateur indisponible. Vérifie les composants ou garde le réglage de la partie.");
            string chemin=Path.Combine(OnlineXS.Donnees,Vodka.Titre,"settings.ini");
            if(!DetectionLocale.Local(chemin)||!File.Exists(chemin)||new FileInfo(chemin).Length>1048576)
                throw new IOException("Impossible de vérifier les réglages Online.");
            var ini=new IniVodka(chemin);
            if(!ini.Existe||ini.Erreur!="")throw new IOException("Impossible de lire les réglages Online.");
            string avant=ini.Texte();
            if(mode=="auto2")Automatique(ini,kit,dlss,fsr);
            else if(mode=="profil"){
                string profil=Mode(ini);
                if(profil=="off"){
                    // F10 peut proposer un générateur présent sans l'activer.
                    string precedent=ini.Valeur("frame_generator");
                    if(precedent=="dlss"&&!kit&&fsr)ini.Poser("frame_generator","fsr");
                    else if(precedent=="fsr"&&!fsr&&kit)ini.Poser("frame_generator","dlss");
                }else if(profil!="auto"&&disponibles.Contains("auto2")){
                    // Le profil a déjà été sauvegardé par SauverAvantPartie.
                    // R8 coupe totalement le FG si le multiplicateur dépasse le plafond.
                    if(!disponibles.Contains(profil))Automatique(ini,kit,dlss,fsr);
                    else {
                        var up=ini.Valeur("upscaler");
                        if((up=="dlss"&&!dlss)||(up=="fsr"&&!fsr))
                            ini.Poser("upscaler",dlss?"dlss":"fsr");
                    }
                }
            }else Regler(ini,mode,dlss,fsr);
            if(ini.Texte()!=avant)ini.Ecrire();
        }
    }

    sealed partial class VuePrincipale {
        string choixGenerationOnline="profil";
        FrameworkElement ReglageGenerationOnline(bool libre) {
            int limite=Gpt.MaxCard.Value;
            bool fsr=RuntimesXS.OptionVue(OnlineXS.Bin,"fsr"),dlss=RuntimesXS.OptionVue(OnlineXS.Bin,"dlss");
            bool verifie=limite>=2&&KitStreamline.Ready;
            bool kit=verifie&&(fsr||dlss);
            string profil=GenerationOnline.ModeProfil();
            var valeurs=GenerationOnline.Choix(limite,kit,fsr);
            if(!valeurs.Contains(choixGenerationOnline))choixGenerationOnline="profil";
            Func<string,string> nom=v=>v=="profil"?L("Profil","Profile"):v=="off"?L("Sans","Off"):
                v=="auto2"?"Auto ×2":v=="fsr2"?"FSR ×2":"DLSS-G ×"+v.Substring(4);
            var positions=valeurs.Select(v=>new Position("online-fg-"+v,nom(v),v==choixGenerationOnline,
                ()=>{if(!onlineOccupe&&!VerrouVersion){choixGenerationOnline=v;Rafraichir();}})).ToArray();
            string etat=profil=="auto"?L("Personnalisé","Custom"):nom(profil);
            var carte=Gpt.CarteGeneration.Value;
            string texte=(carte==null?L("Carte non détectée","GPU not detected"):carte.Nom)
                +L(" · Profil F10 · "," · F10 profile · ")+etat+". ";
            if(kit&&fsr)
                texte+=L("Auto ×2 privilégie DLSS-G et passe à FSR si le pilote le refuse.",
                         "Auto ×2 prefers DLSS-G and uses FSR if the driver does not support it.");
            else if(fsr)
                texte+=L("Auto ×2 utilise FSR. Ce mode fonctionne sans DLSS-G.",
                         "Auto ×2 uses FSR. This mode does not require DLSS-G.");
            else if(kit)
                texte+=L("Auto ×2 utilise DLSS-G. FSR reste à installer.",
                         "Auto ×2 uses DLSS-G. FSR still needs to be installed.");
            else texte+=L("Aucun module vérifié. Relance la préparation ci-dessous.",
                          "No verified module. Retry setup below.");
            if(limite>=2&&!verifie)
                texte+=L(" Le kit NVIDIA est absent ou incomplet."," The NVIDIA kit is missing or incomplete.");
            if(choixGenerationOnline=="profil"&&profil!="auto"&&!valeurs.Contains(profil)&&valeurs.Contains("auto2"))
                texte+=L(" Ce profil utilisera Auto ×2 au prochain lancement."," This profile will use Auto ×2 on the next launch.");
            if(valeurs.Contains("auto2"))texte+=L(" Le pilote confirme la disponibilité en jeu."," Availability is confirmed by the driver in game.");
            var section=Ui.Pile(Ui.Section(L("Génération d’images en ligne","Online frame generation")),
                Briques.Positions("online-framegen",L("Génération d’images","Frame generation"),libre,positions).Marge(0,5,0,6),
                Ui.Note(texte));
            if(!fsr||limite>=2&&(!kit||!dlss))
                section.Children.Add(Ui.Rangee(B("xs-fg-reparer",L("Préparer les autres modes","Prepare other modes"),()=>PreparationAuto(true),null,libre)).Marge(0,6,0,0));
            return section.Marge(0,6,0,2);
        }
    }
}
