// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;

namespace Hnh {
    // « Image » et « Commandes » pour PC43 R4 : des choix nommés simplement, chacun avec une phrase. Les mots techniques attendent dans
    // « Plus de réglages » et dans « Options avancées », où rien n’a changé.
    sealed partial class VuePrincipale {
        // Un réglage de la version choisie, écrit pour la prochaine partie.
        void Regler(PaquetVodka p,string cle,string valeur,string message){
            if(VerrouVersion||selection!=MoteurTest.For(p))return;
            overwrite24=null;
            try{C21.Save(p,cle,valeur,MoteurTest.Vulkan1918(profil191));}
            catch(Exception ex){Rafraichir();Dire(ex.Message,"Alerte");return;}
            Rafraichir();Dire(message,"Bon");
        }
        static string PourLaProchaine {get{return L("C’est réglé pour la prochaine partie.","Set for your next session.");}}
        void GesteR4(Action geste,string message){
            if(VerrouVersion||selection!=MoteurTest.V1943R4)return;
            try{geste();}
            catch(Exception ex){Rafraichir();Dire(ex.Message,"Alerte");return;}
            Rafraichir();Dire(message,"Bon");
        }
        FrameworkElement AlerteDistance(PaquetVodka p,bool libre){
            int distance=Styles.Distance(p);
            if(distance<=100)return null;
            return Ui.Carte(Ui.Puce("Alerte",L("La distance d’affichage est à ","Draw distance is set to ")+distance+
                    L("\u00a0%. Au-dessus de 100\u00a0%, le jeu peut se fermer tout seul au bout d’un moment.","%. Above 100%, the game may close on its own after a while.")),
                Ui.Rangee(Button24("distance",L("Remettre à 100\u00a0%","Back to 100%"),false,libre,
                    ()=>GesteR4(()=>Styles.DistanceNormale(p),L("Distance d’affichage à 100\u00a0% pour la prochaine partie.","Draw distance back to 100% for your next session.")))));
        }
        // Quatre styles. « Mes réglages » revient toujours à ce que le joueur avait choisi lui-même. Un clic sur le style déjà choisi le
        // repose si une de ses valeurs n’est plus là.
        FrameworkElement ChoixStyle(PaquetVodka p,bool libre,bool detail){
            var ini=new IniVodka(p.Reglages);
            string actuel=Styles.Actuel(p);
            Func<string,string,string,string,string,RadioButton> un=(nom,id,titre,aide,message)=>
                Briques.Carte("c24-"+id,"style",titre,aide,actuel==nom,libre,()=>GesteR4(()=>Styles.Choisir(p,nom),message),()=>!Styles.EnPlace(new IniVodka(p.Reglages),nom));
            var grille=Briques.Grille(212,4,
                un(Styles.Mien,"beaux-off",L("Mes réglages","My settings"),L("Ceux que tu as choisis toi-même.","The ones you picked yourself."),L("Tes réglages sont revenus.","Your own settings are back.")),
                un(Styles.Rapide,"style-fps",L("Le plus rapide","Fastest"),L("Ombres et reflets allégés, plus de FPS.","Lighter shadows and reflections, more FPS."),L("« Le plus rapide » pour la prochaine partie.","“Fastest” for your next session.")),
                un(Styles.Net,"style-net",L("Net et fluide","Sharp and smooth"),L("Image nette, sans effets de flou.","A crisp picture without blur effects."),L("« Net et fluide » pour la prochaine partie.","“Sharp and smooth” for your next session.")),
                un(Styles.Beaux,"beaux-on",L("Le plus beau","Best looking"),L("Le plus beau que cette carte tient.","The best this card can hold."),L("« Le plus beau » pour la prochaine partie.","“Best looking” for your next session.")));
            // Le style laissé par une version d’avant : le launcher propose une fois, le joueur décide.
            if(detail&&Styles.Ancien(p,ini))return Ui.Pile(grille.Marge(0,0,0,12),
                Ui.Puce("Accent",L("Une version plus légère de ce style existe : plus fluide (3 à 5 ms de moins par image, estimé), mais la lumière dans les coins et les ombres des lampes sont un peu moins fines. Ta distance d’affichage ne change pas.",
                    "A lighter version of this style exists: smoother (3 to 5 ms less per frame, estimated), but light in corners and lamp shadows are a little less fine. Your draw distance does not change.")),
                Ui.Rangee(Button24("style-neuf",L("Mettre à jour le style","Update the style"),false,libre,()=>GesteR4(()=>Styles.Choisir(p,Styles.Beaux),L("« Le plus beau » est à jour pour la prochaine partie.","“Best looking” is up to date for your next session."))),
                    Button24("style-garder",L("Garder comme avant","Keep it as before"),false,libre,()=>GesteR4(()=>Styles.Garder(p),L("Le style reste comme avant.","The style stays as before.")))).Marge(0,4,0,2));
            bool agrandi=ini.Valeur("upscaler")=="dlss"||ini.Valeur("upscaler")=="fsr";
            string note=!detail?null:!Styles.EnPlace(ini,actuel)?
                    L("Des réglages de ce style ont changé depuis : un clic dessus les remet.","Some settings of this style have changed since: click it to restore them."):
                actuel==Styles.Beaux?
                    (agrandi?L("L’image est calculée un peu plus petite que l’écran, puis agrandie. Trop lent ? En jeu : F10, puis « quality ». ","The picture is drawn a little smaller than the screen, then enlarged. Too slow? In game: F10, then “quality”. "):"")+
                    L("La première partie peut saccader.","The first session may stutter."):
                actuel==Styles.Mien?L("Choisis un style pour essayer : tes réglages sont gardés et reviennent en un clic.","Pick a style to try it: your settings are kept and come back in one click."):
                    L("Tes réglages sont gardés : « Mes réglages » les remet en un clic.","Your settings are kept: “My settings” brings them back in one click.");
            return Ui.Pile(grille.Marge(0,0,0,detail?12:14),note==null?null:Ui.Note(note));
        }
        // Les images que la carte ajoute entre celles du jeu.
        FrameworkElement ChoixImages(PaquetVodka p,IniVodka ini,bool libre,bool detail){
            bool on=Gpt.Gen(ini);
            string moteur=ini.Valeur("frame_generator"), niveau=on?ini.Valeur("frame_generation"):"off";
            bool connu=C1923.Explicit(moteur);
            if(!connu)moteur=C21.Capacity(p,"dlss")>=2?"dlss":"fsr";
            int max=ini.Valeur("upscaler")=="off"||ini.Valeur("frame_warp")=="on"?0:C21.Capacity(p,moteur);
            var boutons=new List<UIElement>{Button24("images-off",L("Éteintes","Off"),!on,libre,()=>Regler(p,"frame_generation","off",L("Images ajoutées éteintes.","Extra frames off.")))};
            for(int i=2;i<=Math.Max(max,4)&&i<=4;i++){
                string fois=i+"x";
                boutons.Add(Button24("images-"+fois,"×"+i,niveau==fois,libre&&i<=max,()=>{
                    // Le premier choix nomme aussi le moteur (DLSS ou FSR) et allume Reflex.
                    if(!connu)Regler(p,"generation43",moteur,PourLaProchaine);
                    Regler(p,"frame_generation",fois,L("Images ajoutées ×","Extra frames ×")+fois.TrimEnd('x')+L(" pour la prochaine partie."," for your next session."));
                }));
            }
            string aide=max<2&&!on?L("Cette carte ou ces réglages ne le permettent pas.","This graphics card or these settings do not allow it."):
                L("La carte ajoute des images entre celles du jeu : c’est plus fluide à l’œil, les commandes ne vont pas plus vite.","The graphics card adds frames between the real ones: it looks smoother, the controls do not get faster.");
            var tout=Briques.Reglage(L("Images ajoutées","Extra frames"),detail||max<2?aide:L("La carte ajoute des images entre celles du jeu : c’est plus fluide à l’œil.","The graphics card adds frames between the real ones: it looks smoother."),boutons.ToArray());
            if(!detail)return tout.Marge(0,0,0,2);
            Func<string,string,Button> par=(id,nom)=>Button24("images-"+id,nom,connu&&moteur==id,libre&&C21.Capacity(p,id)>=2,
                ()=>Regler(p,"frame_generator",id,L("Images ajoutées par ","Extra frames by ")+nom+"."));
            return Ui.Pile(tout,Briques.Reglage(L("Ajoutées par","Added by"),L("DLSS pour les cartes NVIDIA récentes, FSR pour toutes les cartes.","DLSS for recent NVIDIA cards, FSR for any card."),par("dlss","DLSS"),par("fsr","FSR")));
        }

        FrameworkElement PageImage(){
            var page=Ui.Pile(Ui.Titre(L("Image","Graphics"),Ui.Pastille(L("Pour ta prochaine partie. En jeu, F10 change les mêmes réglages.","For your next session. In game, F10 changes the same settings."))));
            var p=PaquetChoisi;
            var ini=new IniVodka(p.Reglages);
            bool libre=E.Charge&&!VerrouVersion;
            if(!ini.Existe||ini.Erreur.Length>0){
                page.Children.Add(Ui.Carte(Ui.Puce("Alerte",L("Les réglages d’image sont illisibles.","The graphics settings cannot be read.")),Ui.Bouton(L("Voir ce qui ne va pas","See what is wrong"),()=>Aller(3))));
                return page;
            }
            if(E.JeuLance||LancementVodka.VodkaTourne())page.Children.Add(Ui.Carte(Ui.Puce("Accent",L("Tu joues : ces boutons se rallument quand tu quittes le jeu.","You are playing: these buttons come back when you quit the game."))));
            var loin=AlerteDistance(p,libre);
            if(loin!=null)page.Children.Add(loin);
            page.Children.Add(Ui.Carte(Ui.Section(L("Style","Style")),ChoixStyle(p,libre,true)));
            page.Children.Add(CarteAmbiance(p,ini,libre));

            bool dlss=ini.Valeur("upscaler")=="dlss", agrandit=dlss||ini.Valeur("upscaler")=="fsr";
            string mode=ini.Valeur("upscaler_mode");
            Func<string,string,Button> taille=(v,nom)=>Button24("taille-"+v.Replace(' ','-'),nom,agrandit&&mode==v,libre&&agrandit,()=>Regler(p,"upscaler_mode",v,PourLaProchaine));
            page.Children.Add(Ui.Carte(Ui.Section(L("Netteté","Sharpness")),
                Briques.Reglage(L("Finesse de l’image","Picture detail")+(dlss?"   ·   DLSS":agrandit?"   ·   FSR":""),L("À gauche, la plus nette. À droite, la plus rapide.","On the left, the sharpest. On the right, the fastest."),
                    taille("native",L("Entière","Full")),taille("ultra quality",L("Ultra qualité","Ultra quality")),taille("quality",L("Qualité","Quality")),
                    taille("balanced",L("Équilibrée","Balanced")),taille("performance","Performance"),taille("ultra performance","Ultra performance")),
                ChoixNettete(p,ini,libre)));

            bool genDlss=Gpt.Gen(ini)&&ini.Valeur("frame_generator")=="dlss";
            var carte=C21.Adapter();
            bool nvidia=carte==null||carte.StartsWith("10DE-",StringComparison.OrdinalIgnoreCase);
            string reflex=ini.Valeur("reflex"), limite=ini.Valeur("frame_rate");
            Func<string,string,bool,Button> vite=(v,nom,permis)=>Button24("reflex-"+v,nom,reflex==v,libre&&nvidia&&permis,()=>Regler(p,"reflex",v,PourLaProchaine));
            page.Children.Add(Ui.Carte(Ui.Section(L("Fluidité","Smoothness")),
                ChoixImages(p,ini,libre,true),
                Briques.Reglage(L("Limite de FPS","FPS limit"),L("60 pour le plus fluide. Les images ajoutées ne comptent pas dedans.","60 for the smoothest. Extra frames do not count."),
                    Controls24.Caps.Select(v=>(UIElement)Button24("frame_rate-"+v,v,limite==v,libre,()=>Regler(p,"frame_rate",v,PourLaProchaine))).ToArray()),
                Briques.Reglage(L("Réactivité des commandes","Response to your controls"),!nvidia?L("Demande une carte NVIDIA.","Needs an NVIDIA card."):
                    L("NVIDIA Reflex réduit le délai entre ton geste et l’écran.","NVIDIA Reflex cuts the delay between your move and the screen.")+(genDlss?L(" Les images ajoutées par DLSS le demandent."," Extra frames by DLSS need it."):""),
                    vite("off",L("Normale","Normal"),!genDlss),vite("on",L("Rapide","Fast"),true),vite("boost",L("Maximum","Maximum"),true))));

            page.Children.Add(Repli("image-plus",L("Plus de réglages","More settings"),L("Ombres, reflets, détails, DLSS ou FSR, réglages à garder en mémoire.","Shadows, reflections, details, DLSS or FSR, settings to keep for later."),()=>PlusImage(p,ini,libre,dlss)));
            return page;
        }
        // Ce que la carte « Ambiance » dit au-dessus de ses boutons ; rien quand ils valent pour toutes les parties.
        string PourQuiAmbiance(){
            bool ici=Rendu.Connu, mods=Rendu.ConnuMods;
            if(ModsActifs)return ici&&!mods?L("La partie avec mods n’a pas encore ces réglages. Ils valent pour ta partie normale.","The game with mods does not have these settings yet. They apply to your normal game."):
                mods&&!ici?L("Pour la partie avec mods. Ta partie normale n’a pas encore ces réglages.","For the game with mods. Your normal game does not have these settings yet."):
                ici?null:PasEncore;
            return ici?null:mods?L("Ta partie normale n’a pas encore ces réglages. Avec les mods, ils marchent déjà : allume les mods sur la page « Jouer » pour les choisir.","Your normal game does not have these settings yet. They already work with mods: turn mods on from the “Play” page to pick them."):PasEncore;
        }
        static string PasEncore {get{return L("Pas encore avec cette version du jeu. Ces boutons s’allumeront tout seuls avec la prochaine.","Not with this game version yet. These buttons will light up on their own with the next one.");}}
        // Les couleurs de l’image et le temps qu’il fait dans le jeu.
        FrameworkElement CarteAmbiance(PaquetVodka p,IniVodka ini,bool libre){
            bool connu=Rendu.Connu||ModsActifs&&Rendu.ConnuMods;
            string pour=PourQuiAmbiance();
            Func<string,string[],string,string[],UIElement[]> choix=(cle,valeurs,id,noms)=>{
                string ici=Rendu.Valeur(ini,cle,valeurs);
                return valeurs.Select((v,i)=>(UIElement)Button24(id+"-"+v.Replace(' ','-'),noms[i],ici==v,libre&&connu,
                    ()=>GesteR4(()=>Styles.Regler(p,cle,v),PourLaProchaine))).ToArray();
            };
            return Ui.Carte(Ui.Section(L("Ambiance","Atmosphere")),
                pour==null?null:Ui.Puce(connu?"Accent":"Doux",pour).Marge(0,0,0,12),
                Briques.Reglage(L("Couleurs","Colors"),L("Naturelles : au plus près de la réalité. Vives : plus de soleil. Cinéma : plus de contraste, comme dans un film.","Natural: as close to real life as possible. Vivid: more sunshine. Cinema: more contrast, like in a film."),
                    choix("hnh_colors",Rendu.Couleurs,"couleurs",new[]{L("D’origine","Original"),L("Naturelles","Natural"),L("Vives","Vivid"),L("Cinéma","Cinema")})),
                Briques.Reglage(L("Météo","Weather"),L("Soleil, nuages, pluie, orage : à quel rythme le temps change dans le jeu.","Sun, clouds, rain, storms: how often the weather changes in the game."),
                    choix("hnh_weather",Rendu.Meteo,"meteo",new[]{L("D’origine","Original"),L("Change souvent","Changes often"),L("Change très souvent","Changes very often")})));
        }
        FrameworkElement ChoixNettete(PaquetVodka p,IniVodka ini,bool libre){
            int n=C21.ReadSharp(ini);
            var valeurs=new[]{0,20,40,60,80,100};
            string aide=L("Souligne les contours. Trop fort, l’image paraît granuleuse.","Brings out the edges. Too much makes the picture grainy.");
            if(!valeurs.Contains(n))aide+=L(" En ce moment : "," Right now: ")+Langue.Pourcent(n)+".";
            return Briques.Reglage(L("Netteté ajoutée","Added sharpness"),aide,
                valeurs.Select(v=>(UIElement)Button24("nettete-"+v,v==0?L("Aucune","None"):Langue.Pourcent(v),n==v,libre,()=>Regler(p,"upscaler_sharpening",C21.Sharp(v),PourLaProchaine))).ToArray());
        }
        FrameworkElement PlusImage(PaquetVodka p,IniVodka ini,bool libre,bool dlss){
            Func<string,string,Button> par=(v,nom)=>Button24("upscaler-"+v,nom,ini.Valeur("upscaler")==v,libre&&C1923.CanScale(p,v),()=>Regler(p,"upscaler",v,PourLaProchaine));
            string filtre=ini.Valeur("upscaler_sharpener");
            Func<string,bool,Button> net=(v,choisi)=>Button24("upscaler_sharpener-"+v,v.ToUpperInvariant(),choisi,libre&&dlss,()=>Regler(p,"upscaler_sharpener",v,PourLaProchaine));
            var avances=Ui.Bouton(L("Toutes les options avancées   ›","All advanced options   ›"),()=>Aller(9));
            return Ui.Pile(
                Ui.Carte(Ui.Section(L("Chaque effet séparément","Each effect on its own")),
                    Ui.Note(L("Ombres, reflets, éclairage, herbe, distance : plus de cent réglages dans une fenêtre à part.","Shadows, reflections, lighting, grass, distance: more than a hundred settings in their own window.")),
                    Ui.Rangee(Button24("graph42",L("Ouvrir la liste des effets","Open the list of effects"),false,libre,()=>EffetsR4(p,false)),
                        Button24("graph42-annuler",L("Annuler le dernier changement","Undo the last change"),false,libre&&File.Exists(p.Reglages+".avant-image42"),()=>EffetsR4(p,true))).Marge(0,2,0,6)),
                Ui.Carte(Ui.Section(L("Agrandissement de l’image","Picture upscaling")),
                    Briques.Reglage(L("Méthode","Method"),L("DLSS est le plus net sur les cartes NVIDIA. FSR marche partout.","DLSS is the sharpest on NVIDIA cards. FSR works on any card."),par("dlss","DLSS"),par("fsr","FSR")),
                    Briques.Reglage(L("Filtre de netteté","Sharpening filter"),L("RCAS limite les halos, CAS accentue les contrastes. Avec DLSS seulement.","RCAS avoids halos, CAS boosts contrast. With DLSS only."),
                        net("rcas",filtre=="rcas"||String.IsNullOrEmpty(filtre)),net("cas",filtre=="cas"))),
                Ui.Carte(Ui.Section(L("Réglages gardés en mémoire","Saved settings")),
                    Slots24(p,libre,MoteurTest.Vulkan1918(profil191),Controls24.Read(p.Dossier),(k,v)=>Regler(p,k,v,PourLaProchaine))),
                Ui.Carte(NoteR4(libre)),
                Ui.Rangee(avances));
        }

        void EffetsR4(PaquetVodka p,bool annuler){
            if(VerrouVersion||selection!=MoteurTest.V1943R4)return;
            try{Visuel42.Solo(Window.GetWindow(this),p,annuler);Rafraichir();}
            catch(Exception ex){Dire(ex.Message,"Alerte");}
        }

        // ---------- Commandes ----------

        // Les touches de la version choisie.
        PaquetVodka PaquetTouches {get{return EnEssai?PaquetChoisi:PaquetCommun;}}

        FrameworkElement PageCommandes(){
            var page=Ui.Pile(Ui.Titre(L("Commandes","Controls"),Ui.Pastille(L("Clavier, souris et manette marchent ensemble : passe de l’un à l’autre quand tu veux.","Keyboard, mouse and controller work together: switch whenever you like."))));
            if(!ModeVodka||!E.InstallationPresente){page.Children.Add(Ui.Carte(Ui.Note(L("Le jeu n’est pas encore installé.","The game is not installed yet."))));return page;}
            page.Children.Add(Ui.Carte(Ui.Section(L("Touches utiles en jeu","Useful keys in game")),Briques.Grille(360,2,
                Briques.LigneTouche("F10",L("Le menu des réglages : image, commandes, manette.","The settings menu: graphics, controls, controller.")),
                Briques.LigneTouche("F4",L("Le menu des mods (parties avec mods).","The mod menu (sessions with mods).")),
                Briques.LigneTouche("F7",L("Vue à la première personne.","First-person view.")),
                Briques.LigneTouche("F8",L("Caméra en voiture ; en coop, le menu des joueurs.","Car camera; in co-op, the players menu.")),
                Briques.LigneTouche("F9",L("Montrer ou cacher le compteur de FPS.","Show or hide the FPS counter.")),
                Briques.LigneTouche("F6",L("Libérer la souris.","Free the mouse cursor.")))));
            if(EnEssai&&selection.Choices){
                var p=PaquetChoisi;
                var pref=Controls24.Read(p.Dossier);
                bool libre=E.Charge&&!VerrouVersion;
                Func<string,string,string,RadioButton> cam=(v,nom,aide)=>Briques.Carte("c24-camera-"+v,"camera",nom,aide,pref.Camera==v,libre,()=>Regler(p,"camera24",v,PourLaProchaine));
                var noms=new Dictionary<string,string>{{"40",L("Très rapide","Very fast")},{"80",L("Rapide","Fast")},{"120",L("Moyenne","Medium")},{"200",L("Lente","Slow")},{"0",L("D’origine","Original")}};
                page.Children.Add(Ui.Carte(Ui.Section(L("Caméra à la souris","Mouse camera")),
                    Briques.Grille(212,3,
                        cam("profile",L("Normale","Normal"),L("Celle de la version du jeu.","The one of this game version.")),
                        cam("direct",L("Directe","Direct"),L("Répond tout de suite.","Answers right away.")),
                        cam("fluide",L("Douce","Soft"),L("Adoucit les mouvements.","Softens the movement."))).Marge(0,0,0,14),
                    Briques.Reglage(L("Vitesse des gâchettes au clavier","Trigger speed on the keyboard"),
                        L("Plus c’est rapide, plus le jeu répond vite aux touches, par exemple en musculation.","The faster, the quicker the game answers your keys, for instance in the gym."),
                        Controls24.Ramp.Select(v=>(UIElement)Button24("rampe-"+v,noms.ContainsKey(v)?noms[v]:v+" ms",pref.Ramp==v,libre,()=>Regler(p,"ramp24",v,PourLaProchaine))).ToArray())));
            }
            page.Children.Add(CarteSouris(PaquetTouches));
            if(captureCommande!=null)deplies.Add("touches");
            page.Children.Add(Repli("touches",L("Changer les touches","Change the keys"),L("Toutes les actions du jeu et leur touche.","Every action in the game and its key."),()=>Ui.Pile(ChoixPad(PaquetTouches),CarteTouchesVodka(PaquetTouches))));
            return page;
        }
        // La souris : les réglages de l’ancienne carte, en petits boutons.
        FrameworkElement CarteSouris(PaquetVodka p){
            var t=new TouchesVodka(p.Touches,VersionTouchesVodka);
            if(t.Erreur.Length>0)return CarteSourisVodka(p);
            bool libre=!E.Occupe, inverse=TouchesVodka.Flag(t.Reglage("InvertY"))==true;
            string sens=t.Reglage("AimSensitivity","MouseSensitivity");
            if(String.IsNullOrEmpty(sens))sens="0.0015";
            var valeurs=new[]{"0.0005","0.0008","0.0011","0.0015","0.002","0.0027","0.0036","0.005"};
            var active=ClavierWindows.Active();var installees=ClavierWindows.Installees();
            Func<string,string,bool,Button> axe=(v,nom,choisi)=>Button24("vertical-"+v,nom,choisi,libre,()=>Agir(()=>ChangerSourisVodka("InvertY",new string[0],v)));
            return Ui.Carte(Ui.Section(L("Souris","Mouse")),
                Briques.Reglage(L("Vitesse de la visée","Aiming speed"),L("×1 est la vitesse normale.","×1 is the normal speed.")+(valeurs.Contains(sens)?"":L(" En ce moment : "," Right now: ")+Multiple(sens)+".")+
                    L(" En jeu, les touches « "," In game, the “")+ClavierWindows.Nom("LBracket",active,installees)+L(" » et « ","” and “")+ClavierWindows.Nom("RBracket",active,installees)+L(" » la baissent et la montent.","” keys lower and raise it."),
                    valeurs.Select(v=>(UIElement)Button24("visee-"+v,Multiple(v),sens==v,libre,()=>Agir(()=>ChangerSourisVodka("AimSensitivity",new[]{"MouseSensitivity"},v)))).ToArray()),
                Briques.Reglage(L("Haut et bas","Up and down"),L("Inversé : pousser la souris fait baisser la vue.","Inverted: pushing the mouse makes the view go down."),
                    axe("0",L("Normal","Normal"),!inverse),axe("1",L("Inversé","Inverted"),inverse)));
        }
        // Depuis VODKA 0.7.1 : les touches à pied suivent, ou non, la disposition de la manette choisie dans le jeu.
        FrameworkElement ChoixPad(PaquetVodka p){
            var t=new TouchesVodka(p.Touches,VersionTouchesVodka);
            if(t.Erreur.Length>0||!TouchesVodka.Version07(t.VersionVodka))return null;
            string pad=TouchesVodka.Flag(t.Reglage("AutoPadLayout","auto_pad_layout"))==false?"0":"1";
            return Ui.Carte(Choix(L("Si tu changes la disposition de la manette dans le jeu","If you change the controller layout in the game"),"padvodka",pad,2,!E.Occupe,
                v=>ChangerSourisVodka("AutoPadLayout",new[]{"auto_pad_layout"},v),
                new[]{"1",L("Les touches s’adaptent","The keys adapt"),L("Rien à faire. Réglage d’origine.","Nothing to do. Default setting.")},new[]{"0",L("Les touches ne changent pas","The keys stay the same"),L("Si tu les as déjà réglées pour cette disposition.","If you already set them for that layout.")}));
        }
    }
}
