using System;
using System.IO;
using System.Linq;
using System.Diagnostics;
using System.Collections.Generic;
using System.Globalization;
using System.Text;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Automation;
using System.Windows.Media;

namespace Hnh {
    // This profile belongs to the test engine. Only named, bounded options are
    // stored here. The renderer never receives a file path or a command line from it.
    static class Controls24 {
        internal static string PathFor(string root){
            if(root!=C1923.Workspace && root!=C1925.Workspace && root!=C1926.Workspace && root!=C1927.Workspace && root!=C1929.Workspace && root!=C1930.Workspace && root!=C1931.Workspace && root!=C1931B.Workspace && root!=C1931C.Workspace && root!=Commun42.Workspace && root!=Commun43.Workspace && root!=CommunR3.Workspace && root!=CommunR4.Workspace)throw new IOException("Profil de commandes invalide.");
            return Path.Combine(root,"commandes-1924.ini");
        }
        internal static readonly string[] Camera={"profile","direct","fluide"};
        internal static readonly string[] Ramp={"40","80","120","200","0"};
        internal static readonly string[] Caps={"20","30","40","60"};
        internal static readonly string[] Reflex={"off","on","boost"};
        internal static readonly string[] Filter={"rcas","cas"};
        internal sealed class Config {
            internal string Camera="profile", Ramp="40";
            internal int Pin=-1;
            internal bool Valid=true;
            internal string Text(){return "schema=1\ncamera="+Camera+"\nramp="+Ramp+"\npin="+Pin.ToString(CultureInfo.InvariantCulture)+"\n";}
        }
        static bool Mode(int n){return n>=-1 && n<MoteurTest.V1923.Modes.Length;}
        internal static Config Parse(string text){
            var invalid=new Config{Valid=false};
            if(string.IsNullOrEmpty(text)||text.Length>256)return invalid;
            var parts=text.Replace("\r\n","\n").TrimEnd('\n').Split('\n');
            if(parts.Length!=4||parts[0]!="schema=1"||!parts[1].StartsWith("camera=",StringComparison.Ordinal)||
               !parts[2].StartsWith("ramp=",StringComparison.Ordinal)||!parts[3].StartsWith("pin=",StringComparison.Ordinal))return invalid;
            int mode;
            if(!int.TryParse(parts[3].Substring(4),NumberStyles.AllowLeadingSign,CultureInfo.InvariantCulture,out mode)||!Mode(mode))return invalid;
            var c=new Config{Camera=parts[1].Substring(7),Ramp=parts[2].Substring(5),Pin=mode};
            return Camera.Contains(c.Camera)&&Ramp.Contains(c.Ramp)?c:invalid;
        }
        internal static Config Read(string root){
            string FileName=PathFor(root);
            try {
                var f=new FileInfo(FileName);
                if(!f.Exists)return new Config();
                if(f.Length>256||(f.Attributes&FileAttributes.ReparsePoint)!=0)return new Config{Valid=false};
                return Parse(File.ReadAllText(FileName));
            }catch(IOException){return new Config{Valid=false};}
            catch(UnauthorizedAccessException){return new Config{Valid=false};}
        }
        // C21.Save owns the interprocess session lock and has checked the private profile.
        internal static void Save(string key,string value,string root) {
            string FileName=PathFor(root);
            if(key=="pin24" && value!="-1"){
                foreach(var other in new[]{MoteurTest.V1943R4,MoteurTest.V1943R3,MoteurTest.V1943,MoteurTest.V1942,MoteurTest.V1931C,MoteurTest.V1931B,MoteurTest.V1931,MoteurTest.V1930,MoteurTest.V1929,MoteurTest.V1927,MoteurTest.V1926,MoteurTest.V1925,MoteurTest.V1923})
                if(other.Root!=root && other.Available && !C1926.Suspended(other) && Read(other.Root).Pin>=0)
                    throw new IOException("Désépingle d’abord la "+other.Build+" dans Profils A/B.");
            }
            var c=Read(root);
            if(key=="camera24"&&Camera.Contains(value))c.Camera=value;
            else if(key=="ramp24"&&Ramp.Contains(value))c.Ramp=value;
            else if(key=="pin24" && int.TryParse(value,NumberStyles.AllowLeadingSign,CultureInfo.InvariantCulture,out var m)&&Mode(m))c.Pin=m;
            else throw new IOException("Commande indisponible.");
            if(File.Exists(FileName)&&(File.GetAttributes(FileName)&FileAttributes.ReparsePoint)!=0)
                throw new IOException("Fichier de commandes non modifiable.");
            Gpt.Atomic(FileName,Encoding.ASCII.GetBytes(c.Text()));
            var check=Read(root);
            if(!check.Valid||check.Text()!=c.Text())throw new IOException("Enregistrement des commandes non confirmé.");
        }
        internal static void Configure(ProcessStartInfo cmd,string root) {
            var env=cmd.EnvironmentVariables;
            env.Remove("LARP_FRAME_RATE");
            env.Remove("LARP_REFLEX");
            var c=Read(root);
            if(!c.Valid)return;
            env["LARP_HNH_TRIGGER_RAMP_MS"]=c.Ramp;
            if(c.Camera=="profile")return;
            env["HNH_GPT_CAMERA_MODE"]=c.Camera;
            env["HNH_GPT_CAMERA_RESUME"]=c.Camera=="fluide"?"1":"0";
            env["HNH_GPT_1916_RAW"]="1";
            env["HNH_GPT_INPUT_WAKE"]="reactif";
        }
    }

    sealed partial class VuePrincipale {
        int panel24;
        string overwrite24;
        internal void RestoreHome24(){
            versionAttendue=false;
            if(!Gpt.Exists(Gpt.ProfileRoot))return;
            if(IllisibleR4){versionAttendue=true;essaisVersion++;return;}
            essaisVersion=0;
            foreach(var engine in new[]{MoteurTest.V1943R4,MoteurTest.V1943R3,MoteurTest.V1943,MoteurTest.V1942,MoteurTest.V1931C,MoteurTest.V1931B,MoteurTest.V1931,MoteurTest.V1930,MoteurTest.V1929,MoteurTest.V1927,MoteurTest.V1926,MoteurTest.V1925,MoteurTest.V1923}){
                if(!engine.Available || C1926.Suspended(engine))continue;
                var pref=Controls24.Read(engine.Root);
                if(!pref.Valid || pref.Pin<0){
                    continue;
                }
                selection=engine;profil191=pref.Pin;return;
            }
            if(MoteurTest.V1943R4.Available && !CommunR4.Retired){selection=MoteurTest.V1943R4;profil191=0;return;}
            if(MoteurTest.V1943R3.Available && !CommunR3.Retired){selection=MoteurTest.V1943R3;profil191=C1927.Initial(selection);return;}
            if(MoteurTest.V1943.Available && !Commun43.Retired){
                selection=MoteurTest.V1943; profil191=C1927.Initial(selection); return;
            }
            if(MoteurTest.V1942.Available){
                selection=MoteurTest.V1942;
                profil191=C1927.Initial(selection);
            }
        }
        static Button Button24(string id,string label,bool active,bool enabled,Action action,string hint=null){
            var b=ChoixVersion(label,active,enabled,action);
            AutomationProperties.SetAutomationId(b,"c24-"+id);
            if(!String.IsNullOrEmpty(hint)){b.ToolTip=hint;ToolTipService.SetShowOnDisabled(b,true);}
            return b;
        }
        static FrameworkElement Row24(string label,params UIElement[] controls) {
            var title=Ui.Txt(label,14,"Doux");
            title.Width=155;
            var row=Ui.RangeeCentree(new UIElement[]{title}.Concat(controls).ToArray());
            row.Margin=new Thickness(0,5,0,3);
            return row;
        }
        FrameworkElement Tabs24(FrameworkElement image,PaquetVodka p,IniVodka ini,bool libre,bool vk,Action<string,string> set) {
            var prefs=Controls24.Read(p.Dossier);
            var row=Ui.Rangee();
            var titles=new[]{"Image","Fluidité","Commandes","Profils A/B"};
            for(int i=0;i<titles.Length;i++){
                int tab=i;
                var b=Button24("onglet-"+tab,titles[tab],tab==panel24,true,()=>{
                    if(selection!=MoteurTest.For(p))return;
                    panel24=tab;overwrite24=null;Rafraichir();
                });
                b.Margin=new Thickness(0,0,7,3);
                row.Children.Add(b);
            }
            var perf=Button24("performance","Comparer les parties   ›",false,!E.Occupe,()=>Aller(2));
            perf.Foreground=Ui.B("Accent");
            row.Children.Add(perf);
            row.Margin=new Thickness(0,12,0,3);
            FrameworkElement content=image;
            if(panel24==1)content=Fluidite24(ini,libre,set);
            if(panel24==2)content=Commandes24(prefs,libre,set);
            if(panel24==3)content=Slots24(p,libre,vk,prefs,set);
            return Ui.Pile(row,content);
        }
        FrameworkElement Fluidite24(IniVodka ini,bool libre,Action<string,string> set) {
            bool fg=Gpt.Gen(ini)&&ini.Valeur("frame_generator")=="dlss";
            bool dlss=ini.Valeur("upscaler")=="dlss";
            var card=C21.Adapter();
            bool nvidia=card==null||card.StartsWith("10DE-",StringComparison.OrdinalIgnoreCase);
            Func<string,string,string,bool,string,Button> choice=(k,v,t,enabled,tooltip)=>{
                bool selected=ini.Valeur(k)==v || (k=="upscaler_sharpener"&&v=="rcas"&&string.IsNullOrEmpty(ini.Valeur(k)));
                return Button24(k+"-"+v,t,selected,libre&&enabled,()=>set(k,v),tooltip);
            };
            var cap=Controls24.Caps.Select(x=>choice("frame_rate",x,x+" FPS",true,"Limite des images réelles demandée au moteur.")).ToArray();
            string why=!nvidia?"Reflex nécessite une carte NVIDIA.":fg?"DLSS-G requiert Reflex. Désactive d’abord la génération.":"Désactiver Reflex.";
            string what=dlss?"RCAS limite les halos. CAS accentue le contraste local.":"FSR utilise son propre filtre. Les boutons RCAS et CAS concernent DLSS.";
            var hint=Ui.Note(what+(dlss&&C21.ReadSharp(ini)==0?" Règle la netteté au-dessus de 0 % dans Image pour voir le filtre.":""));
            hint.Margin=new Thickness(0,6,0,0);
            return Ui.Pile(Row24("Limite du jeu",cap),
                Row24("NVIDIA Reflex",
                    choice("reflex","off","Désactivé",!fg&&nvidia,why),
                    choice("reflex","on","Activé",nvidia,"Essaie de réduire le délai entre la commande et le rendu."),
                    choice("reflex","boost","Boost",nvidia,"Peut augmenter la consommation de la carte.")),
                Row24("Filtre DLSS",choice("upscaler_sharpener","rcas","RCAS",dlss,what),choice("upscaler_sharpener","cas","CAS",dlss,what)),
                hint,Ui.Note((fg||!nvidia?why+" ":"")+"La limite concerne le rendu. Les images générées sont comptées séparément."));
        }
        FrameworkElement Commandes24(Controls24.Config pref,bool libre,Action<string,string> set){
            var names=new[]{"Du profil","Directe","Fluide"};
            var cams=Controls24.Camera.Select((v,i)=>Button24("camera-"+v,names[i],pref.Camera==v,libre,()=>set("camera24",v))).ToArray();
            var triggers=Controls24.Ramp.Select(v=>Button24("rampe-"+v,v=="0"?"Origine":v+" ms",v==pref.Ramp,libre,()=>set("ramp24",v))).ToArray();
            return Ui.Pile(!pref.Valid?Ui.Note("Fichier de commandes illisible. Le mode du profil sera utilisé."):null,
                Row24("Caméra à la souris",cams),
                Ui.Note("Directe privilégie la réponse immédiate. Fluide adoucit la reprise du mouvement. La sensibilité reste inchangée."),
                Row24("Gâchettes virtuelles",triggers),
                Ui.Note("Durée pour enfoncer ou relâcher complètement les gâchettes au clavier ou à la souris, notamment en musculation. La manette et la conduite gardent leurs propres réglages."));
        }
        FrameworkElement Slots24(PaquetVodka p,bool libre,bool vk,Controls24.Config pref,Action<string,string> set){
            int mode=profil191;
            bool pinned=pref.Pin==mode;
            bool adapter=C21.Adapter()!=null;
            Func<bool> enabled=()=>!VerrouVersion&&selection==MoteurTest.For(p)&&profil191==mode;
            Action<Action,string> run=(action,message)=>{
                if(!enabled())return;
                overwrite24=null;
                try {action();Dire(message,"Bon");}
                catch(Exception e){Dire(e.Message,"Alerte");}
                Rafraichir();
            };
            Func<string,FrameworkElement> slot=id=>{
                string desc=null,error=null;
                try{if(adapter)desc=Presets24.Describe(p,vk,id);}catch(Exception e){error=e.Message;}
                string key=mode+"-"+id;
                bool confirm=overwrite24==key;
                var a=Button24("memoriser-"+id,confirm?"Confirmer":"Enregistrer",confirm,libre&&adapter,()=>{
                    if(!enabled())return;
                    if(!confirm&&(desc!=null||error!=null)){overwrite24=key;Rafraichir();return;}
                    run(()=>Presets24.Record(p,vk,id),"Profil "+id+" enregistré.");
                });
                var b=Button24("rappeler-"+id,confirm?"Annuler":"Appliquer",false,libre&&(confirm||desc!=null),()=>{
                    if(confirm){overwrite24=null;Rafraichir();return;}
                    if(!enabled())return;
                    overwrite24=null;
                    DansLesDeux(p,q=>Presets24.Restore(q,vk,id),"Profil "+id+" appliqué. Tu peux annuler le rappel.");
                });
                var badge=Ui.Txt(id,18,"Accent",true);badge.Width=32;
                var summary=Ui.Txt(confirm?"Remplacer le profil "+id+" par les réglages actuels ?":error??desc??"Emplacement libre",13.5,"Doux");
                var grid=new Grid{Margin=new Thickness(0,7,0,4)};
                grid.ColumnDefinitions.Add(new ColumnDefinition{Width=GridLength.Auto});
                grid.ColumnDefinitions.Add(new ColumnDefinition{Width=new GridLength(1,GridUnitType.Star)});
                grid.ColumnDefinitions.Add(new ColumnDefinition{Width=GridLength.Auto});
                var buttons=Ui.Rangee(a,b);Pour(buttons,L("Case ","Slot ")+id);
                badge.VerticalAlignment=summary.VerticalAlignment=VerticalAlignment.Center;
                summary.Margin=new Thickness(0,0,12,0);
                Grid.SetColumn(summary,1);Grid.SetColumn(buttons,2);
                grid.Children.Add(badge);grid.Children.Add(summary);grid.Children.Add(buttons);
                return grid;
            };
            bool undo=false;
            try{undo=adapter&&Presets24.CanUndo(p,vk);}catch(IOException){}catch(UnauthorizedAccessException){}
            var restore=Button24("annuler","Annuler le rappel",false,libre&&undo,
                ()=>{
                    if(!enabled())return;
                    overwrite24=null;
                    // (L’autre partie n’a rien à annuler si le rappel n’y avait rien changé.)
                    DansLesDeux(p,q=>{if(q==p||Presets24.CanUndo(q,vk))Presets24.Undo(q,vk);},"Réglages précédents restaurés.");
                },"Disponible immédiatement après un rappel, avant de changer les réglages.");
            var pin=Button24("epingle",pinned?"Désépingler":pref.Pin>=0?"Remplacer le favori":"Épingler au démarrage",pinned,libre,
                ()=>set("pin24",pinned?"-1":mode.ToString(CultureInfo.InvariantCulture)),"Retrouver ce moteur, ce mode de présentation et ce profil PC à l’ouverture du launcher.");
            var commands=Ui.Rangee(restore,pin);commands.Margin=new Thickness(0,8,0,4);
            var title=Ui.Txt(adapter?"Réglages d’image et de fluidité   ·   "+(vk?"Vulkan hybride +":"DirectX 12")+"   ·   carte actuelle":"Carte graphique non détectée. Les profils sont indisponibles.",14,"Doux");
            title.Margin=new Thickness(0,6,0,0);
            return Ui.Pile(title,slot("A"),slot("B"),commands,Ui.Note("Les profils A/B laissent la caméra, les commandes et la progression inchangées."));
        }
    }
}
