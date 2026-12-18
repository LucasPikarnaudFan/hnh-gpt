using System.Globalization;
using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using System.Collections.Generic;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;

namespace Hnh {
    sealed class OptionGpt {
        public readonly string Group,Title,Key;
        public readonly bool Experimental;
        public readonly string[] Values;
        public OptionGpt(string group,string title,string key,string values,bool experimental) {
            Group=group;Title=title;Key=key;Experimental=experimental;Values=values.Split('|');
        }
        public string Label(string value) {
            if(String.IsNullOrEmpty(value)||value=="default")return "Par défaut";
            if(Key=="resolution")return value.Replace("x"," × ");
            if(Key=="first_person_fov")return value+"°";
            if(Key=="frame_generation"&&value!="off")return "×"+value.TrimEnd('x');
            if(Key=="frame_rate")return value+" FPS";
            if(Key=="upscaler"&&value=="off")return "TAAU du jeu";
            switch(value) {
                case "dlss":case "fsr":case "rcas":case "cas": return value.ToUpperInvariant();
                case "xess":return "XeSS";
                case "borderless":return "Sans bordure";
                case "windowed":return "Fenêtré";
                case "boost":return "Activé + Boost";
                case "on":return "Activé";
                case "off":return "Désactivé";
                case "full":return "Complet";
                case "1 level down":return "−1 niveau";
                case "2 levels down":return "−2 niveaux";
                case "low":return "Faible";
                case "medium":return "Moyen";
                case "high":return "Élevé";
                case "ultra":return "Ultra";
                case "native":return "Natif / DLAA";
                case "ultra quality":return "Ultra qualité";
                case "quality":return "Qualité";
                case "balanced":return "Équilibré";
                case "performance":return "Performance";
                case "ultra performance":return "Performance max";
                default:return value.Replace('.',',');
            }
        }
        public string Disabled(string v,IniVodka ini,PaquetVodka p) {
            if(!Values.Contains(v)&&v!="default")return "Valeur inconnue.";
            if(Key=="resolution"&&Gpt.ProfileRoot==Gpt.ProfileS&&v!="default"){
                string[] size=v.Split('x');
                if(int.Parse(size[0])>2560||int.Parse(size[1])>1440)return "Au-delà de 1440p sur Series S.";
            }
            if(Key=="frame_generation"&&v!="default"&&v!="off"){
                if(ini.Valeur("upscaler")=="off")return "Choisis d’abord la mise à l’échelle DLSS ou FSR.";
                if(!Gpt.Possible(p,Gpt.Generator(ini),v))return "Change de moteur de génération ou vérifie les modules et la carte.";
            }
            if(Key=="frame_generator"){
                if(v!="default"&&Gpt.MaxGeneration(p,v)==0)return "Module "+Label(v)+" absent ou carte incompatible.";
                if(Gpt.Gen(ini)&&!Gpt.Possible(p,v,ini.Valeur("frame_generation")))return "Coupe la génération avant de changer de moteur.";
            }
            if(Key=="upscaler"&&v=="off"&&Gpt.Gen(ini))return "Coupe la génération avant de choisir TAAU.";
            if(Key=="reflex"&&v!="on"&&v!="boost"&&Gpt.Gen(ini))return "La génération nécessite Reflex.";
            if(Key=="upscaler"){
                if(v=="xess"&&!File.Exists(Path.Combine(p.Bin,"xess","libxess.dll")))return "Module XeSS absent.";
                if(v=="dlss"&&!File.Exists(Path.Combine(p.Bin,"dlss","nvngx_dlss.dll")))return "Module DLSS absent.";
                if(v=="fsr"&&!File.Exists(Path.Combine(p.Bin,"fsr","amd_fidelityfx_upscaler_dx12.dll")))return "Module FSR absent.";
            }
            if(Key=="ray_reconstruction"&&v=="on"&&(ini.Valeur("upscaler")!="dlss"||!File.Exists(Path.Combine(p.Bin,"dlss","nvngx_dlssd.dll"))))
                return "Choisis DLSS avec son module de reconstruction.";
            if(Key=="frame_warp"&&v=="on"&&!new[]{"dlss","streamline"}.Any(k=>File.Exists(Path.Combine(p.Bin,k,"nvngx_latewarp.dll"))))
                return "Module Reflex 2 absent.";
            return "";
        }
        public void Set(IniVodka ini,string value) {
            if(value!="default"&&!Values.Contains(value))throw new ArgumentOutOfRangeException("value");
            if(Key=="frame_generation"){Gpt.SetGeneration(ini,Gpt.Generator(ini),value);return;}
            if(Key=="upscaler"&&value!="dlss"&&ini.Valeur("ray_reconstruction")=="on")ini.Poser("ray_reconstruction","off");
            ini.Poser(Key,value,Experimental?"untested":"picture");
        }
    }
    sealed partial class VuePrincipale {
        string catalogueGroupe="Écran", catalogueOuvert="", catalogueFiltre="";
        static string HistoriqueImage(PaquetVodka p) {return Path.Combine(p.Dossier,"avant-reglage.ini");}
        static bool AnnulationPossible(PaquetVodka p) {
            var undo=HistoriqueImage(p);
            return File.Exists(undo)&&File.Exists(undo+".apres")&&File.Exists(p.Reglages)
                &&File.ReadAllBytes(p.Reglages).SequenceEqual(File.ReadAllBytes(undo+".apres"));
        }
        void ModifierOption(OptionGpt item,string value) {
            var p=PaquetCommun;
            if(p==null||E.Occupe||LancementVodka.VodkaTourne())return;
            try {
                var ini=new IniVodka(p.Reglages);
                if(ini.Erreur.Length>0)throw new IOException(ini.Erreur);
                string refus=item.Disabled(value,ini,p);
                if(refus!=""){Dire(refus,"Alerte");return;}
                var backup=ini.Existe?File.ReadAllBytes(p.Reglages):Encoding.UTF8.GetBytes(ini.Texte());
                item.Set(ini,value);
                if(LancementVodka.VodkaTourne())return;
                Gpt.Atomic(HistoriqueImage(p),backup);
                ini.Ecrire();
                Gpt.Atomic(HistoriqueImage(p)+".apres",File.ReadAllBytes(p.Reglages));
                if(item.Key=="resolution"||item.Key=="upscaler"||item.Key=="upscaler_mode"){
                    var cfg=ConfigIci();
                    if(!E.Vodka.PcDuBanc&&cfg!=null&&cfg.Image!=null){E.Reglages.ConfigImagePosee=cfg.Marque;E.Reglages.Enregistrer();}
                }
                Journal.Info("Réglage GPT "+item.Key+" = "+value);
                catalogueOuvert="";
                Rafraichir();
            } catch(Exception e){Dire("Écriture impossible. "+e.Message,"Mauvais");}
        }
        static string ConseilOption(string key) {
            switch(key) {
                case "frame_generator":return "FSR ×2 ou DLSS ×2 à ×4 selon la carte, le pilote et les modules installés.";
                case "frame_generation":return "DLSS et FSR activent Reflex. La génération n’entre pas dans les FPS réels. Les multiplicateurs ×5 et ×6 sont absents de cette version.";
                case "frame_rate":return "Le moteur standard propose 20 à 60 FPS. L’essai 120 Hz se trouve dans Performances, si le moteur d’essai compatible est disponible.";
                case "upscaler":return "TAAU laisse la mise à l’échelle au jeu. Passer de DLSS à un autre mode désactive la reconstruction des rayons.";
                case "upscaler_mode":return "Natif active DLAA avec DLSS. Le résultat dépend de la résolution et du moteur de mise à l’échelle.";
                case "hdr":return "HDR10 dépend du mode HDR actif sur l’écran dans Windows.";
                case "first_person":return "La vue à la première personne dépend de la version du jeu. Raccourci F7.";
                case "panel_scale":return "F9 change l’affichage. La hauteur du panneau se règle dans Réglages du jeu.";
                case "ray_reconstruction":return "Nécessite DLSS. Le rendu neuronal DLSS 5 reste indisponible sur ce build.";
                default:return "";
            }
        }
        FrameworkElement RangeeOption(OptionGpt item,IniVodka ini,PaquetVodka p,bool idle,Action refresh) {
            var value=ini.Valeur(item.Key)??"default";
            var row=new StackPanel();
            bool expanded=catalogueOuvert==item.Key;
            var open=Ui.Bouton(item.Label(value)+(expanded?"     −":"     +"),()=>{
                catalogueOuvert=expanded?"":item.Key;refresh();
            });
            open.Margin=new Thickness(10,0,0,0);open.MinWidth=176;
            var desc=Ui.Pile(LabelGpt(item.Title,14.5,"Texte"),Ui.Txt(item.Group+(item.Experimental?"   ·   Non vérifié":"")+"   /   "+item.Key,12,"Doux"));
            row.Children.Add(Split(desc,open).Marge(0,6,0,6));
            if(expanded){
                var tip=ConseilOption(item.Key);
                if(tip!="")row.Children.Add(Ui.Txt(tip,13.5,"Cyan").Marge(0,5,0,8));
                var options=new WrapPanel();
                var unavailable=new HashSet<string>();
                foreach(string v in new[]{"default"}.Concat(item.Values)){
                    var block=item.Disabled(v,ini,p);
                    bool on=v==value;
                    var button=Ui.Bouton(item.Label(v),()=>ModifierOption(item,v),on?"Principal":null,idle&&block=="");
                    button.Margin=new Thickness(0,0,7,7);
                    button.Padding=new Thickness(12,6,12,6);
                    if(block!=""){button.ToolTip=block;ToolTipService.SetShowOnDisabled(button,true);unavailable.Add(block);}
                    options.Children.Add(button);
                }
                row.Children.Add(options.Marge(0,6,0,0));
                if(unavailable.Count>0)row.Children.Add(Ui.Txt(String.Join(" ",unavailable),13,"Alerte").Marge(0,4,0,6));
                if(Ambiance.Ponctuelles)Ambiance.Entree(options,0,5,165);
            }
            return row;
        }
        FrameworkElement CataloguePage() {
            var p=PaquetCommun;
            if(p==null)return PageGptProfils();
            var ini=new IniVodka(p.Reglages);
            bool idle=!E.Occupe&&!LancementVodka.VodkaTourne()&&ini.Erreur.Length==0;
            var all=CatalogueGpt.All;
            var page=Ui.Pile(Ui.Titre("Tous les choix"));
            var groups=new WrapPanel();
            var results=new StackPanel();
            var label=Ui.Section("");
            var search=new TextBox{Text=catalogueFiltre,MinWidth=170,VerticalContentAlignment=VerticalAlignment.Center,ToolTip="Cherche par nom ou clé du fichier de réglages."};
            var clear=Ui.Bouton("Effacer",()=>search.Clear());clear.Margin=new Thickness(8,0,0,0);
            var reset=Ui.Bouton("Annuler le dernier réglage",()=>{
                if(!LancementVodka.VodkaTourne()&&AnnulationPossible(p)) {
                    Gpt.Atomic(p.Reglages,File.ReadAllBytes(HistoriqueImage(p)));
                    File.Delete(HistoriqueImage(p));File.Delete(HistoriqueImage(p)+".apres");catalogueOuvert="";Rafraichir();
                }
            },null,idle&&AnnulationPossible(p));
            reset.Margin=new Thickness(10,0,0,0);
            Action render=null;
            render=()=>{
                results.Children.Clear();
                string term=search.Text.Trim();
                var matched=all.Where(o=>term.Length==0?o.Group==catalogueGroupe:
                    CultureInfo.CurrentCulture.CompareInfo.IndexOf(o.Title+" "+o.Key+" "+o.Group+" "+string.Join(" ",o.Values.Select(v=>o.Label(v))),term,CompareOptions.IgnoreCase|CompareOptions.IgnoreNonSpace)>=0).ToArray();
                label.Text=(term==""?catalogueGroupe:"Recherche")+"   /   "+matched.Length+" résultat"+(matched.Length==1?"":"s");
                if(matched.Length==0)results.Children.Add(Ui.Note("Aucun réglage trouvé. Essaie « texture », « ombre » ou « FPS »."));
                foreach(var item in matched){
                    if(results.Children.Count>0)results.Children.Add(LineGpt(.11).Marge(0,3,0,3));
                    results.Children.Add(RangeeOption(item,ini,p,idle,render));
                }
            };
            foreach(string group in all.Select(x=>x.Group).Distinct()){
                var pick=Ui.Bouton(group,()=>{catalogueGroupe=group;catalogueOuvert="";catalogueFiltre="";Rafraichir();},
                    group==catalogueGroupe&&catalogueFiltre==""?"Principal":null);
                pick.Margin=new Thickness(0,0,7,7);pick.Padding=new Thickness(12,6,12,6);groups.Children.Add(pick);
            }
            search.TextChanged+=(s,e)=>{catalogueOuvert="";catalogueFiltre=search.Text;render();};
            page.Children.Add(Ui.Carte(Split(Ui.Section(all.Length+" paramètres du moteur").Marge(0,0,0,0),reset),
                Ui.Note(idle?"Modifications enregistrées pour le prochain lancement. Les options « Non vérifié » peuvent rester sans effet ou rendre l’image instable.":"Consultation uniquement pendant une partie ou si les réglages sont indisponibles.").Marge(0,6,0,10),
                LabelGpt("Rechercher",13,"Texte").Marge(0,0,0,5),
                Split(search,clear).Marge(0,0,0,11),groups));
            page.Children.Add(Ui.Carte(label,results));render();return page;
        }
    }
}