// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Input;
using System.Windows.Media.Animation;
using System.Windows.Automation;
using System.Linq;

namespace Hnh {
    sealed partial class VuePrincipale {
        // This screen reflects the selected test profile, never the default RC3 settings.
        FrameworkElement Accueil43(bool enabled,bool playing) {
            var top=new Grid { MinHeight=286, Margin=new Thickness(-30,0,-30,0) };
            var wash=new LinearGradientBrush{StartPoint=new Point(0,.5),EndPoint=new Point(1,.5)};
            wash.GradientStops.Add(new GradientStop(Color.FromArgb(238,16,11,33),0));
            wash.GradientStops.Add(new GradientStop(Color.FromArgb(150,27,13,51),.31));
            wash.GradientStops.Add(new GradientStop(Color.FromArgb(0,40,16,56),.70));
            top.Background=wash;
            top.Children.Add(new Border{VerticalAlignment=VerticalAlignment.Bottom,Height=96,IsHitTestVisible=false,
                Background=new LinearGradientBrush(Color.FromArgb(0,14,12,30),Color.FromRgb(14,12,30),90)});
            top.Children.Add(Illustration43());
            var fg=new StackPanel{Margin=new Thickness(34,22,22,8)};
            bool free=E.Charge&&!playing&&!E.Occupe&&!E.JeuLance;
            var dot=new System.Windows.Shapes.Ellipse{Width=7,Height=7,Fill=Ui.B(enabled?"Bon":"Alerte"),Margin=new Thickness(1,1,8,0)};
            var tag=LabelGpt(playing?"EN JEU":enabled?"PRÊT À JOUER":E.Charge?"VÉRIFICATION":"CHARGEMENT",11.5,"Texte");
            var status=Ui.RangeeCentree(dot,tag);
            status.Margin=new Thickness(0,0,20,0);
            var choices=Ui.RangeeCentree(status,ChoixConsole(false,free),ChoixConsole(true,free));
            fg.Children.Add(choices);
            var heading=new StackPanel{HorizontalAlignment=HorizontalAlignment.Left,Margin=new Thickness(6,7,0,9),RenderTransform=new SkewTransform(-9,0)};
            var line1=Ui.Etroit("MODE",54,"Texte",true);line1.LineHeight=58;
            var line2=Ui.Etroit("HISTOIRE",67,"Neon",true);line2.LineHeight=76;line2.Margin=new Thickness(0,-15,0,0);
            heading.Children.Add(line1);heading.Children.Add(line2);fg.Children.Add(heading);
            bool fresh=free&&EnEssai&&selection.Dual&&ProfilSansPartie(selection.Root);
            string engine=EnEssai?selection.Build:VersionOrdinaire;
            string route=EnEssai&&MoteurTest.Vulkan1918(profil191)?"Vulkan hybride +":"DirectX 12";
            bool mods=EnEssai&&!playing&&ModsActifs;
            if(mods)fresh=false;
            var info=LabelGpt(mods?"Avec les mods   /   "+ModsGpt.Resume(ModsGpt.Lire(),2):fresh?"Nouvelle partie   /   Aucune sauvegarde sur ce profil":engine+"    /    "+Gpt.ProfileName+(EnEssai?"    /    "+route:""),13,fresh?"Alerte":"Texte");
            fg.Children.Add(info.Marge(0,0,0,12));
            string label=playing?"PARTIE EN COURS":mods?"JOUER AVEC LES MODS":fresh?"COMMENCER":EnEssai?"CONTINUER":Gpt.Trial!="off"?"LANCER L’ESSAI":"JOUER";
            var play=Ui.BoutonJouer(label,()=>Agir(()=>ContinuerPartie()),enabled&&!E.JeuLance,haloJouer);
            var duo=BoutonOnline(free);
            duo.IsEnabled=free;duo.Content="ONLINE   /   DUO   ↗";duo.MinHeight=52;duo.MinWidth=188;
            duo.FontSize=16;duo.FontWeight=FontWeights.SemiBold;duo.Margin=new Thickness(0,0,0,10);
            duo.Background=Ink("#EB142139");duo.Foreground=Ink("#87F7E5");duo.BorderBrush=Ink("#AD6AF0DE");
            AutomationProperties.SetAutomationId(duo,"online-43");
            SurvolGpt(play,-2,true);fg.Children.Add(Ui.Rangee(play,duo));
            top.Children.Add(fg);
            if(apparition){
                Ambiance.Entree(line1,-12,0,180);
                Ambiance.Entree(line2,-18,0,230,25);
                Ambiance.Entree(play,0,7,180,55);
                Ambiance.Entree(duo,0,7,185,90);
            }
            return top;
        }
        FrameworkElement Version43(bool free){
            var row=ChoixMoteur(free);
            row.Margin=new Thickness(0,6,0,10);
            return Ui.Pile(LabelGpt("VERSION SOLO",11.5,"Doux"),row);
        }
        FrameworkElement Rapide43(bool free){
            var chosen=selection;
            var p=new PaquetVodka{Dossier=chosen.Root,Cle=chosen.Key,NotreBuild=true};
            var ini=new IniVodka(p.Reglages);
            if(!String.IsNullOrEmpty(ini.Erreur))
                return Ui.Carte(Ui.Puce("Alerte","Lecture des réglages impossible."),Ui.Bouton("Vérifier le profil",()=>Aller(3)));
            bool vk=MoteurTest.Vulkan1918(profil191);
            bool r4=chosen==MoteurTest.V1943R4;
            bool gen=Gpt.Gen(ini);
            var active=gen?ini.Valeur("frame_generator"):"off";
            var level=ini.Valeur("frame_generation");
            var status=LabelGpt(gen?Gpt.Fg(ini):"Désactivée",14,gen?"Accent":"Cyan");
            var head=Ui.Section("Image et fluidité");
            var options=Ui.Bouton("Tous les réglages   ›",()=>Aller(5),null,free);
            options.Margin=new Thickness(0);
            var api=Ui.Rangee();
            Action<bool> choose=alt=>{
                if(VerrouVersion||selection!=chosen)return;
                profil191=MoteurTest.Mode1918(alt,profil191/2);overwrite24=null;Rafraichir();
            };
            api.Children.Add(Button24("api43-dx","DirectX 12",!vk,free,()=>choose(false)));
            if(!r4)api.Children.Add(Button24("api43-vk","Vulkan hybride +",vk,free,()=>choose(true),"Rendu DirectX 12 et présentation Vulkan"));
            var fg=Ui.Rangee();
            Action<string> apply=which=>{
                if(VerrouVersion||selection!=chosen)return;
                try{
                    C21.Save(p,which=="off"?"frame_generation":r4?"generation43":"qualite43",which,vk);
                    Rafraichir();
                    Dire(which=="off"?"Génération désactivée. F10 reste disponible.":r4?"Génération ×2 choisie pour la prochaine partie. Tes réglages d’image restent les mêmes.":"Profil Qualité ×2 appliqué. Vérifie le résultat dans F10.","Bon");
                }catch(Exception ex){Dire(ex.Message,"Alerte");}
            };
            fg.Children.Add(Button24("fg43-off","Sans génération",!gen,free,()=>apply("off")));
            foreach(var provider in new[]{"dlss","fsr"}){
                string id=provider;
                if(!Gpt.Possible(p,id,"2x"))continue;
                fg.Children.Add(Button24("fg43-"+id,(id=="dlss"?"DLSS-G":"FSR")+" ×2",active==id&&level=="2x",free,()=>apply(id),
                    r4?"Une image ajoutée entre deux images réelles. Tes réglages d’image restent les mêmes, Reflex est allumé.":"Qualité, netteté à 20 %, flou de mouvement coupé et Reflex si disponible."));
            }
            var value=ini.Valeur("upscaler")??"";
            string scale=ini.Valeur("upscaler_mode");
            string sizing=chosen.OutputSize(profil191).Replace("x"," × ")+"    /    "+
                (value=="default"||value.Length==0?"Auto":value.ToUpperInvariant())+
                (scale=="native"?(value=="dlss"?" · DLAA":" · Natif"):scale=="quality"?" Qualité":scale=="balanced"?" Équilibré":scale=="performance"?" Performance":"");
            var footer=Ui.Note(r4&&E.JeuLance?"Partie en cours : ces boutons se rallument quand tu quittes le jeu. Pendant la partie, la génération se change avec F10.":r4&&!gen?"FPS réels seulement. "+CommunR4.Generation:gen?"Les FPS générés sont séparés du rendu réel. Les modes ×3 et ×4 dépendent du GPU.":"Mesure des FPS réels. Tu peux changer de génération dans F10 si le pilote le permet.");
            var detail=Ui.Pile(LabelGpt("AFFICHAGE",11,"Doux"),LabelGpt(sizing,14,"Texte").Marge(0,4,0,9),api);
            var motion=Ui.Pile(LabelGpt("GÉNÉRATION D’IMAGES",11,"Doux"),status.Marge(0,4,0,9),fg);
            detail.Margin=new Thickness(0,0,26,8);motion.Margin=new Thickness(0,0,0,8);
            var row=Ui.Rangee(detail,motion);
            var clear=Ui.Rangee();
            if(MoteurTest.Pc43(chosen)){
                if(free)Clarte43.ProbeOnce();
                Func<bool,bool> matches=fast=>Enumerable.Range(0,4).Any(tier=>Clarte43.Profile(value=="dlss",tier,fast).All(x=>ini.Valeur(x.Key)==x.Value));
                bool tuned=matches(true),balanced=matches(false);
                foreach(string id in new[]{"quality","native","balance","gpu"}){
                    bool native=id=="native";
                    clear.Children.Add(Button24("clarte-"+id,id=="gpu"?"Priorité FPS":id=="balance"?"GPU adaptatif":native?"Netteté native":"Net et fluide",
                        !gen && (id=="gpu"?tuned:id=="balance"?balanced:!tuned && !balanced && scale==id && Clarte43.Image(native,value=="dlss").All(entry=>ini.Valeur(entry.Key)==entry.Value)),free,()=>{
                            if(VerrouVersion||selection!=chosen)return;
                            try{
                                C21.Save(p,"clarte43",id,vk);
                                Rafraichir();
                                Dire(id=="gpu"?"Priorité FPS · Ombres et reflets allégés.":id=="balance"?"GPU adaptatif · "+Clarte43.Label(Clarte43.Current(C1927.Platform,ini.Valeur("resolution")))+" · Qualité sans génération.":native?"Natif sélectionné. Surveille les FPS réels.":"Qualité sélectionnée, effets de flou coupés.","Bon");
                            }catch(Exception ex){Dire(ex.Message,"Alerte");}
                        },id=="gpu"?"Réglages GPU expérimentaux selon la mémoire de la carte. Ombres, miroirs, brouillard et reflets sur l’eau allégés.":id=="balance"?"Ajuste les effets au budget GPU et à la définition lors de la sélection. Textures et densité conservées. Réglages expérimentaux.":native?"Résolution native, sans génération. Charge GPU plus élevée.":"Qualité, sans génération ni effets de flou. Ombres allégées."));
                }
                clear.Margin=new Thickness(0,0,0,8);
            }
            var body=Ui.Carte(Split(head,options),LineGpt(),row,clear,footer);
            body.Padding=new Thickness(20,14,20,14);return body;
        }
        // Only the operation progress indicator needs a timer. The worker and
        // its cancellation token remain independent of visibility.
        bool awake43;
        internal void Focus43(bool active){
            awake43=active;
            if(!active || activite.Visibility!=Visibility.Visible || E.Suivi==null)minuteur.Stop();
            else {MajActivite();minuteur.Start();}
        }
        void Keys43(KeyEventArgs e){
            if(e.Handled||captureCommande!=null||question!=null||voile.Visibility==Visibility.Visible||
                Keyboard.Modifiers!=ModifierKeys.Alt||Keyboard.FocusedElement is TextBox||Keyboard.FocusedElement is ComboBox)return;
            var k=e.Key==Key.System?e.SystemKey:e.Key;
            int n=(int)k-(int)Key.D1,dest=n>=0&&n<Haut.Length?Haut[n]:-1;
            if(dest>=0){e.Handled=true;Aller(dest);}
        }
    }
}
