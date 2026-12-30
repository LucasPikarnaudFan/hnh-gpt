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
        // L'appelant détient le verrou de la partie et a déjà sauvegardé ce profil.
        internal static void Appliquer(string mode,string serie,StringDictionary env) {
            if(mode=="profil")return;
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
            if(mode=="off")Gpt.SetGeneration(ini,"","off");
            else {
                string moteur=mode.StartsWith("dlss",StringComparison.Ordinal)?"dlss":"fsr";
                if(ini.Valeur("upscaler")=="off") {
                    if(env[moteur=="dlss"?"LARP_DLSS_PATH":"LARP_FSR_PATH"]==null)
                        throw new IOException("Active la reconstruction DLSS ou FSR dans F10 avant la génération.");
                    ini.Poser("upscaler",moteur);
                }
                Gpt.SetGeneration(ini,moteur,mode.Substring(mode.Length-1)+"x");
            }
            if(ini.Texte()!=avant)ini.Ecrire();
        }
    }

    sealed partial class VuePrincipale {
        string choixGenerationOnline="profil";
        FrameworkElement ReglageGenerationOnline(bool libre) {
            int limite=Gpt.MaxCard.Value;
            bool kit=KitStreamline.Ready;
            var valeurs=GenerationOnline.Choix(limite,kit,RuntimesXS.OptionPrete(OnlineXS.Bin,"fsr"));
            if(!valeurs.Contains(choixGenerationOnline))choixGenerationOnline="profil";
            Func<string,string> nom=v=>v=="profil"?L("Profil","Profile"):v=="off"?L("Sans","Off"):
                v=="fsr2"?"FSR ×2":"DLSS ×"+v.Substring(4);
            var positions=valeurs.Select(v=>new Position("online-fg-"+v,nom(v),v==choixGenerationOnline,
                ()=>{if(!onlineOccupe&&!VerrouVersion){choixGenerationOnline=v;Rafraichir();}})).ToArray();
            string texte=L("Profil garde ton choix F10. Choisir un multiplicateur active aussi Reflex et la reconstruction si elle était coupée. Le pilote confirme les modes disponibles.",
                "Profile keeps your F10 setting. Choosing a multiplier also enables Reflex and upscaling if off. The driver confirms available modes.");
            if(limite>=2&&!kit)texte=L("DLSS-G manque. Clique sur « Vérifier DLSS, DLSS-G et FSR ».",
                "DLSS-G missing. Select “Check DLSS, DLSS-G and FSR”.");
            else if(limite==2)texte=L("DLSS-G jusqu’à ×2 sur cette carte. Tu peux aussi changer dans F10.",
                "DLSS-G up to ×2 on this GPU. You can also change it in F10.");
            else if(limite<2)texte=L("Aucune carte compatible DLSS-G détectée sur ce PC.","No DLSS-G compatible GPU detected on this PC.");
            return Ui.Pile(Ui.Section(L("Génération d’images en ligne","Online frame generation")),
                Briques.Positions("online-framegen",L("Génération d’images","Frame generation"),libre,positions).Marge(0,5,0,6),
                Ui.Note(texte)).Marge(0,12,0,2);
        }
    }
}
