using System;
using System.IO;
using System.Collections.Generic;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using System.Windows;

namespace Hnh {
    static partial class Gpt {
        internal static string StreamlinePath {get{return Path.Combine(Root,"modules","streamline-2.14.16");}}
        internal static bool KitC21 {get{return KitStreamline.Ready;}}
        internal static int MaxDlss(string card) {
            // RTX 4060, RTX4060Ti et RTX 4060 Laptop GPU. Ne pas confondre
            // les Quadro RTX 4000/5000 avec les GeForce 40 et 50.
            var m=Regex.Match(card??"", @"\bRTX[\s-]*([45])0[5-9]\d(?=$|[\W_]|Ti\b|Super\b|Laptop\b)", RegexOptions.IgnoreCase|RegexOptions.CultureInvariant);
            return !m.Success?0:m.Groups[1].Value=="5"?4:2;
        }
        internal static Dxgi.Carte PourGeneration(Dxgi.Carte[] cartes) {
            if(cartes==null||cartes.Length==0)return null;
            // Une puce intégrée peut piloter l’écran du portable, tandis que
            // le moteur utilise une carte dédiée. Respecter l’ordre entre GPU dédiés.
            foreach(var c in cartes)
                if(c.Memoire>=2L*1024*1024*1024 || (c.Fabricant==0x10de&&MaxDlss(c.Nom)>0))return c;
            return cartes[0];
        }
        internal static readonly Lazy<Dxgi.Carte> CarteGeneration=new Lazy<Dxgi.Carte>(()=>{
            try{return PourGeneration(Dxgi.Cartes());}catch(Exception){return null;}
        });
        internal static readonly Lazy<int> MaxCard=new Lazy<int>(()=> {
            var dx=CarteGeneration.Value;
            return dx==null||dx.Fabricant!=0x10de?0:MaxDlss(dx.Nom);
        });
        // Le plafond réellement disponible est vérifié ensuite par le moteur auprès du pilote.
        internal static int MaxGeneration(PaquetVodka p,string generator) {
            if(p==null)return 0;
            if(generator=="hnh")return MoteurTest.For(p)==MoteurTest.V1943R3 && MaxCard.Value>=2?4:0;
            if(generator=="fsr")return Fsr(p)?2:0;
            if(generator=="dlss" && KitC21)return MaxCard.Value;
            return 0;
        }
        internal static bool Possible(PaquetVodka p,string generator,string mul) {
            int m=mul=="2x"?2:mul=="3x"?3:mul=="4x"?4:0;
            return m!=0 && m<=MaxGeneration(p,generator);
        }
        internal static string Generator(IniVodka ini) {
            string g=ini.Valeur("frame_generator");
            return string.IsNullOrEmpty(g)||g=="default"?"fsr":g;
        }
        internal static bool ValidGeneration(PaquetVodka p,IniVodka ini) {
            if(!Gen(ini))return true;
            if(p!=null && MoteurTest.IsModern(MoteurTest.For(p)))return C21.Admissible(p,ini);
            return (ini.Valeur("reflex")=="on"||ini.Valeur("reflex")=="boost")
                && ini.Valeur("upscaler")!="off"
                && Possible(p,ini.Valeur("frame_generator"),ini.Valeur("frame_generation"));
        }
        internal static void SetGeneration(IniVodka ini,string generator,string mul) {
            if(mul!="off"&&mul!="default"){
                ini.Poser("frame_generator",generator);
                if(ini.Valeur("reflex")!="boost")ini.Poser("reflex","on");
            }
            ini.Poser("frame_generation",mul);
        }
    }
    sealed partial class VuePrincipale {
        FrameworkElement ChoixGeneration(IniVodka ini,PaquetVodka p,bool actif) {
            var list=new List<string[]>{new[]{"off","Désactivée","Rendu seul"}};
            int dlss=Gpt.MaxGeneration(p,"dlss");
            for(int i=2;i<=dlss;i++)list.Add(new[]{"dlss"+i+"x","DLSS ×"+i,(i-1)+(i==2?" image ajoutée":" images ajoutées")});
            if(Gpt.Possible(p,"fsr","2x"))list.Add(new[]{"fsr2x","FSR ×2","1 image ajoutée"});
            string selected=Gpt.Gen(ini)?ini.Valeur("frame_generator")+ini.Valeur("frame_generation"):"off";
            string note=dlss==2?"Sur RTX 40, vise d’abord 50 à 60 FPS réels avec DLSS Équilibré ou Performance. ":"Vise d’abord 60 FPS réels. ";
            if(list.Count==1)note="Aucun module compatible détecté. ";
            else note+="Reflex reste actif. La latence peut augmenter. Le pilote détermine le multiplicateur disponible en jeu.";
            return Ui.Pile(Choix("Génération d’images"+(dlss==2?" ×2":""),"rv-fg",selected,Math.Min(3,list.Count),actif,k=>ReglerGeneration(p,k),list.ToArray()),
                Ui.Note(note),Gpt.Gen(ini)?Ui.Puce("Alerte","Les images ajoutées sont comptées séparément des FPS réels."):null);
        }
        Task ReglerGeneration(PaquetVodka p,string k) {
            if(p==null||ReglagesDuBanc||LancementVodka.VodkaTourne())return Task.FromResult(0);
            try {
                var ini=new IniVodka(p.Reglages);
                if(ini.Erreur.Length>0)throw new IOException(ini.Erreur);
                var backup=ini.Existe?File.ReadAllBytes(p.Reglages):Encoding.UTF8.GetBytes(ini.Texte());
                if(k=="off")Gpt.SetGeneration(ini,"","off");
                else Gpt.SetGeneration(ini,k.Substring(0,k.Length-2),k.Substring(k.Length-2));
                if(!Gpt.ValidGeneration(p,ini))throw new IOException("Vérifie le module et active la mise à l’échelle DLSS ou FSR.");
                if(LancementVodka.VodkaTourne())return Task.FromResult(0);
                Gpt.Atomic(HistoriqueImage(p),backup);
                ini.Ecrire();
                Gpt.Atomic(HistoriqueImage(p)+".apres",File.ReadAllBytes(p.Reglages));
                Dire("Génération au prochain lancement · "+Gpt.Fg(ini),"Bon");
            } catch(Exception e){Dire("Génération inchangée. "+e.Message,"Alerte");}
            Rafraichir();
            return Task.FromResult(0);
        }
    }
}
