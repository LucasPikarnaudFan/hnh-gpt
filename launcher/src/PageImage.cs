// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;

namespace Hnh {
    // « Image » et « Commandes » pour PC43 R4 : une idée par carte, des positions nommées simplement, et sous chaque réglage ce que fait celle
    // qui est choisie. Les mots techniques attendent dans « Plus de réglages » et dans « Options avancées », où rien n’a changé.
    // Les nombres viennent des parties relevées fin décembre 2026 en 2K sur une carte haut de gamme. « Estimé » : calculé d’après elles.
    sealed partial class VuePrincipale {
        // Un réglage de la version choisie, écrit pour la prochaine partie.
        void Regler(PaquetVodka p,string cle,string valeur,string message){
            if(VerrouVersion||selection!=MoteurTest.For(p))return;
            overwrite24=null;
            bool vk=MoteurTest.Vulkan1918(profil191);
            // (La caméra, les gâchettes et le favori n’ont qu’un fichier, le même pour les deux parties.)
            bool commun=cle=="camera24"||cle=="ramp24"||cle=="pin24";
            DansLesDeux(p,q=>{if(q==p||!commun)C21.Save(q,cle,valeur,vk);},message);
        }
        static string PourLaProchaine {get{return L("C’est réglé pour la prochaine partie.","Set for your next session.");}}
        void GesteR4(Action geste,string message){
            if(VerrouVersion||selection!=MoteurTest.V1943R4)return;
            try{geste();}
            catch(Exception ex){Rafraichir();Dire(ex.Message,"Alerte");return;}
            Rafraichir();Dire(message,"Bon");
        }
        // Une position d’un réglage. « bulle » : ce qu’elle fait, sous la souris.
        static Position Pos24(string id,string nom,bool choisie,bool libre,Action clic,string bulle=null){
            return new Position("c24-"+id,nom,choisie,clic){Libre=libre,Bulle=bulle};
        }
        // Un réglage : son nom, ce que fait la position choisie, et ses positions.
        static FrameworkElement Choix24(string id,string titre,string effet,params Position[] p){
            return Briques.LigneReglage(titre,effet,Briques.Positions("c24-"+id,titre,true,p));
        }
        static string EnCeMoment(string valeur){return L(" En ce moment : "," Right now: ")+valeur+".";}
        FrameworkElement AlerteDistance(PaquetVodka p,bool libre){
            int distance=Styles.Distance(p);
            if(distance<=100)return null;
            return Ui.Carte(Ui.Puce("Alerte",L("La distance d’affichage est à ","Draw distance is set to ")+distance+
                    L("\u00a0%. Au-dessus de 100\u00a0%, le jeu peut se fermer tout seul au bout d’un moment.","%. Above 100%, the game may close on its own after a while.")),
                Ui.Rangee(Button24("distance",L("Remettre à 100\u00a0%","Back to 100%"),false,libre,
                    ()=>ImageR4(p,Styles.DistanceNormale,L("Distance d’affichage à 100\u00a0% pour la prochaine partie.","Draw distance back to 100% for your next session.")))).Marge(Ui.Retrait,4,0,0));
        }
        // Quatre styles. « Mes réglages » revient toujours à ce que le joueur avait choisi lui-même. Un clic sur le style déjà choisi le
        // repose si une de ses valeurs n’est plus là.
        FrameworkElement ChoixStyle(PaquetVodka p,bool libre,bool detail){
            var ini=new IniVodka(p.Reglages);
            string actuel=Styles.Actuel(p);
            Func<string,string,string,string,string,RadioButton> un=(nom,id,titre,aide,message)=>{
                var r=Briques.Carte("c24-"+id,"style",titre,aide,actuel==nom,libre,()=>ImageR4(p,q=>{Objectif60.Choisir(q,Objectif60.Eteint);Styles.Choisir(q,nom);},message),()=>!Styles.EnPlace(new IniVodka(p.Reglages),nom));
                // (Choisie, la carte est plus claire : sa phrase passe en blanc pour rester facile à lire.)
                var dit=r.Content as Panel;
                if(actuel==nom&&dit!=null)foreach(var t in dit.Children.OfType<TextBlock>())t.Foreground=Ui.B("Texte");
                return r;
            };
            var grille=Briques.Grille(detail?330:212,detail?2:4,
                un(Styles.Mien,"beaux-off",L("Mes réglages","My settings"),L("Ceux que tu as choisis toi-même.","The ones you picked yourself."),L("Tes réglages sont revenus.","Your own settings are back.")),
                un(Styles.Rapide,"style-fps",L("Le plus rapide","Fastest"),L("Ombres et reflets allégés, plus de FPS.","Lighter shadows and reflections, more FPS.")+
                    (detail?L(" Environ 10 de plus que « Le plus beau » (estimé)."," About 10 more than “Best looking” (estimated)."):""),L("« Le plus rapide » pour la prochaine partie.","“Fastest” for your next session.")),
                un(Styles.Net,"style-net",L("Net et fluide","Sharp and smooth"),L("Image nette, sans effets de flou.","A crisp picture without blur effects."),L("« Net et fluide » pour la prochaine partie.","“Sharp and smooth” for your next session.")),
                un(Styles.Beaux,"beaux-on",L("Le plus beau","Best looking"),L("Le plus beau que cette carte tient.","The best this card can hold.")+
                    (detail?L(" Environ 10 FPS de moins que « Le plus rapide » (estimé)."," About 10 FPS less than “Fastest” (estimated)."):""),L("« Le plus beau » pour la prochaine partie.","“Best looking” for your next session.")));
            // Le style laissé par une version d’avant : le launcher propose une fois, le joueur décide.
            if(detail&&Styles.Ancien(p,ini))return Ui.Pile(grille.Marge(0,0,0,14),
                Ui.Puce("Accent",L("Une version plus légère de ce style existe : plus fluide (3 à 5 ms de moins par image, estimé), mais la lumière dans les coins et les ombres des lampes sont un peu moins fines. Ta distance d’affichage ne change pas.",
                    "A lighter version of this style exists: smoother (3 to 5 ms less per frame, estimated), but light in corners and lamp shadows are a little less fine. Your draw distance does not change.")),
                Ui.Rangee(Button24("style-neuf",L("Mettre à jour le style","Update the style"),false,libre,()=>ImageR4(p,q=>{Objectif60.Choisir(q,Objectif60.Eteint);Styles.Choisir(q,Styles.Beaux);},L("« Le plus beau » est à jour pour la prochaine partie.","“Best looking” is up to date for your next session."))),
                    Button24("style-garder",L("Garder comme avant","Keep it as before"),false,libre,()=>GesteR4(()=>Styles.Garder(p),L("Le style reste comme avant.","The style stays as before.")))).Marge(Ui.Retrait,4,0,2));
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
            string non=L("Cette carte ou ces réglages ne le permettent pas.","This graphics card or these settings do not allow it.");
            Func<string,string> effet=v=>v=="2x"?L("Presque 2 fois plus d’images à l’écran. Le jeu en calcule environ 2 de moins par seconde (estimé).","Almost twice as many frames on screen. The game draws about 2 fewer per second (estimated)."):
                v=="3x"?L("Presque 3 fois plus d’images à l’écran. Le jeu en calcule environ 2 de moins par seconde (estimé).","Almost 3 times as many frames on screen. The game draws about 2 fewer per second (estimated)."):
                v=="4x"?L("Presque 4 fois plus d’images à l’écran. Le jeu en calcule environ 3 de moins par seconde (estimé).","Almost 4 times as many frames on screen. The game draws about 3 fewer per second (estimated)."):
                L("La carte peut en ajouter entre celles du jeu : c’est plus fluide à l’œil, les commandes ne vont pas plus vite.","The graphics card can add some between the real ones: it looks smoother, the controls do not get faster.");
            var positions=new List<Position>{Pos24("images-off",L("Éteintes","Off"),!on,libre,()=>Regler(p,"frame_generation","off",L("Images ajoutées éteintes.","Extra frames off.")),L("Seulement les images du jeu.","Only the game’s own frames."))};
            for(int i=2;i<=Math.Max(max,4)&&i<=4;i++){
                string fois=i+"x";
                positions.Add(Pos24("images-"+fois,"×"+i,niveau==fois,libre&&i<=max,()=>{
                    // Le premier choix nomme aussi le moteur (DLSS ou FSR) et allume Reflex.
                    if(!connu)Regler(p,"generation43",moteur,PourLaProchaine);
                    Regler(p,"frame_generation",fois,L("Images ajoutées ×","Extra frames ×")+fois.TrimEnd('x')+L(" pour la prochaine partie."," for your next session."));
                },i<=max?effet(fois):non));
            }
            var tout=Choix24("images",L("Images ajoutées","Extra frames"),max<2&&!on?non:effet(niveau),positions.ToArray());
            if(!detail)return tout;
            Func<string,string,string,Position> par=(id,nom,bulle)=>Pos24("images-"+id,nom,connu&&moteur==id,libre&&C21.Capacity(p,id)>=2,
                ()=>Regler(p,"frame_generator",id,L("Images ajoutées par ","Extra frames by ")+nom+"."),bulle);
            string dlss=L("DLSS : pour les cartes NVIDIA récentes.","DLSS: for recent NVIDIA cards."), fsr=L("FSR : pour toutes les cartes.","FSR: for any card.");
            return Lignes24(tout,Choix24("images-par",L("Ajoutées par","Added by"),dlss+" "+fsr,par("dlss","DLSS",dlss),par("fsr","FSR",fsr)));
        }
        // Des réglages l’un sous l’autre, séparés par un trait fin.
        static FrameworkElement Lignes24(params FrameworkElement[] lignes){
            var p=Ui.Pile();
            foreach(var l in lignes.Where(l=>l!=null)){
                if(p.Children.Count>0)p.Children.Add(Briques.Trait(12,12));
                p.Children.Add(l);
            }
            return p;
        }

        FrameworkElement PageImage(){
            var p=PaquetImage;
            // Avec les mods, la page montre leurs réglages ; un choix vaut pour les deux parties.
            string pour=ImageAvecMods.Est(p)?L("Pour ta prochaine partie, avec les mods. Chaque choix vaut aussi sans les mods.","For your next session, with mods. Each choice also applies without mods."):
                ImageAvecMods.De(p)!=null?L("Pour ta prochaine partie. Chaque choix vaut aussi avec les mods.","For your next session. Each choice also applies with mods."):L("Pour ta prochaine partie.","For your next session.");
            var page=Ui.Pile(Ui.Titre(L("Image","Graphics"),Ui.Pastille(pour+L(" En jeu, F10 change les mêmes réglages."," In game, F10 changes the same settings."))));
            var ini=new IniVodka(p.Reglages);
            bool libre=E.Charge&&!VerrouVersion;
            if(!ini.Existe||ini.Erreur.Length>0){
                page.Children.Add(Ui.Carte(Ui.Puce("Alerte",L("Les réglages d’image sont illisibles.","The graphics settings cannot be read.")),Ui.Bouton(L("Voir ce qui ne va pas","See what is wrong"),()=>Aller(3)).Marge(Ui.Retrait,4,0,0)));
                return page;
            }
            if(E.JeuLance||LancementVodka.VodkaTourne())page.Children.Add(Ui.Carte(Ui.Puce("Accent",L("Tu joues : ces boutons se rallument quand tu quittes le jeu.","You are playing: these buttons come back when you quit the game."))));
            var loin=AlerteDistance(p,libre);
            if(loin!=null)page.Children.Add(loin);
            if(MoteurTest.V1943R4==selection)page.Children.Add(CarteObjectif60(p,libre));
            page.Children.Add(Ui.Carte(Ui.Section(L("Style","Style")),ChoixStyle(p,libre,true)));

            bool dlss=ini.Valeur("upscaler")=="dlss", agrandit=dlss||ini.Valeur("upscaler")=="fsr";
            string mode=ini.Valeur("upscaler_mode");
            Func<string,string,Position> taille=(v,nom)=>Pos24("taille-"+v.Replace(' ','-'),nom,agrandit&&mode==v,libre&&agrandit,()=>Regler(p,"upscaler_mode",v,PourLaProchaine),EffetTaille(v));
            page.Children.Add(Ui.Carte(Ui.Section(L("Netteté","Sharpness")),Lignes24(
                Choix24("taille",L("Finesse de l’image","Picture detail")+(dlss?"   ·   DLSS":agrandit?"   ·   FSR":""),
                    agrandit?EffetTaille(mode)??L("À gauche, la plus nette. À droite, la plus rapide.","On the left, the sharpest. On the right, the fastest."):
                        L("L’image est calculée à la taille de l’écran, sans aide. Pour changer sa finesse, choisis DLSS ou FSR dans « Plus de réglages ».","The picture is drawn at the size of the screen, without help. To change its detail, pick DLSS or FSR under “More settings”."),
                    taille("native",L("Entière","Full")),taille("ultra quality",L("Ultra qualité","Ultra quality")),taille("quality",L("Qualité","Quality")),
                    taille("balanced",L("Équilibrée","Balanced")),taille("performance","Performance"),taille("ultra performance","Ultra performance")),
                ChoixNettete(p,ini,libre))));

            bool genDlss=Gpt.Gen(ini)&&ini.Valeur("frame_generator")=="dlss";
            var carte=C21.Adapter();
            bool nvidia=carte==null||carte.StartsWith("10DE-",StringComparison.OrdinalIgnoreCase);
            string reflex=ini.Valeur("reflex"), limite=ini.Valeur("frame_rate");
            Func<string,string,bool,Position> vite=(v,nom,permis)=>Pos24("reflex-"+v,nom,reflex==v,libre&&nvidia&&permis,()=>Regler(p,"reflex",v,PourLaProchaine),EffetReflex(v));
            page.Children.Add(Ui.Carte(Ui.Section(L("Fluidité","Smoothness")),Lignes24(
                ChoixImages(p,ini,libre,true),
                Choix24("frame_rate",L("Limite de FPS","FPS limit"),(EffetLimite(limite)??L("60 pour le plus fluide.","60 for the smoothest."))+L(" Les images ajoutées ne comptent pas dedans."," Extra frames do not count."),
                    Controls24.Caps.Select(v=>Pos24("frame_rate-"+v,v,limite==v,libre,()=>Regler(p,"frame_rate",v,PourLaProchaine),EffetLimite(v))).ToArray()),
                Choix24("reflex",L("Réactivité des commandes","Response to your controls"),!nvidia?L("Demande une carte NVIDIA.","Needs an NVIDIA card."):
                    (EffetReflex(reflex)??L("NVIDIA Reflex réduit le délai entre ton geste et l’écran.","NVIDIA Reflex cuts the delay between your move and the screen."))+(genDlss?L(" Les images ajoutées par DLSS le demandent."," Extra frames by DLSS need it."):""),
                    vite("off",L("Normale","Normal"),!genDlss),vite("on",L("Rapide","Fast"),true),vite("boost",L("Maximum","Maximum"),true)))));

            page.Children.Add(CarteAmbiance(p,ini,libre));
            page.Children.Add(Repli("image-plus",L("Plus de réglages","More settings"),L("Ombres, reflets, détails, DLSS ou FSR, réglages à garder en mémoire.","Shadows, reflections, details, DLSS or FSR, settings to keep for later."),()=>PlusImage(p,ini,libre,dlss)));
            return page;
        }
        static string EffetTaille(string v){
            switch(v){
                case "native":return L("La plus nette. Environ 5 images par seconde de moins qu’« Ultra qualité » (estimé).","The sharpest. About 5 frames per second fewer than “Ultra quality” (estimated).");
                case "ultra quality":return L("Presque aussi nette qu’« Entière ». 1 ou 2 images par seconde de moins que « Qualité » (estimé).","Almost as sharp as “Full”. 1 or 2 frames per second fewer than “Quality” (estimated).");
                case "quality":return L("Le bon équilibre entre la netteté et la vitesse.","The right balance between sharpness and speed.");
                case "balanced":return L("Un peu plus floue, un peu plus rapide. Utile sur une petite carte graphique.","A little blurrier, a little faster. Useful on a small graphics card.");
                case "performance":return L("Plus floue et plus rapide, pour une petite carte graphique.","Blurrier and faster, for a small graphics card.");
                case "ultra performance":return L("La plus rapide et la plus floue : en dernier recours.","The fastest and the blurriest: a last resort.");
                default:return null;
            }
        }
        static string EffetLimite(string v){
            return v=="60"?L("Le jeu va aussi vite qu’il peut, jusqu’à 60.","The game runs as fast as it can, up to 60."):v=="40"?L("Un peu moins fluide, mais la carte chauffe moins.","A little less smooth, but the card runs cooler."):
                v=="30"?L("Régulier et calme pour la carte, moins fluide.","Steady and easy on the card, less smooth."):v=="20"?L("Pour une petite carte graphique : le jeu paraît lent.","For a small graphics card: the game feels slow."):null;
        }
        static string EffetReflex(string v){
            return v=="off"?L("Sans l’aide de NVIDIA Reflex.","Without the help of NVIDIA Reflex."):v=="on"?L("NVIDIA Reflex réduit le délai entre ton geste et l’écran.","NVIDIA Reflex cuts the delay between your move and the screen."):
                v=="boost"?L("Le délai le plus court. La carte chauffe un peu plus.","The shortest delay. The card runs a little hotter."):null;
        }
        // Ce que la carte « Ambiance » dit au-dessus de ses boutons ; rien quand ils valent pour toutes les parties.
        string PourQuiAmbiance(){
            bool ici=Rendu.Connu, mods=Rendu.ConnuMods;
            if(ModsActifs)return ici&&!mods?L("La partie avec mods n’a pas encore ces réglages. Ils valent pour ta partie normale.","The game with mods does not have these settings yet. They apply to your normal game."):
                mods&&!ici?L("Pour la partie avec mods. Ta partie normale n’a pas encore ces réglages.","For the game with mods. Your normal game does not have these settings yet."):
                ici?null:PasEncore;
            return ici?null:mods?L("Ta partie normale n’a pas encore ces réglages. Avec les mods, ils marchent déjà : allume les mods à l’accueil pour les choisir.","Your normal game does not have these settings yet. They already work with mods: turn mods on from the home page to pick them."):PasEncore;
        }
        static string PasEncore {get{return L("Pas encore avec cette version du jeu. Ces boutons s’allumeront tout seuls avec la prochaine.","Not with this game version yet. These buttons will light up on their own with the next one.");}}
        // Les couleurs de l’image et le temps qu’il fait dans le jeu.
        FrameworkElement CarteAmbiance(PaquetVodka p,IniVodka ini,bool libre){
            bool connu=Rendu.Connu||ModsActifs&&Rendu.ConnuMods;
            string pour=PourQuiAmbiance();
            Func<string,string[],string,string,string[],string[],FrameworkElement> choix=(cle,valeurs,id,titre,noms,effets)=>{
                int ici=Array.IndexOf(valeurs,Rendu.Valeur(ini,cle,valeurs));
                return Choix24(id,titre,effets[Math.Max(0,ici)],valeurs.Select((v,i)=>Pos24(id+"-"+v.Replace(' ','-'),noms[i],i==ici,libre&&connu,()=>ImageR4(p,q=>Styles.Regler(q,cle,v),PourLaProchaine),effets[i])).ToArray());
            };
            bool cent=connu&&Rendu.EnPourCent(ModsActifs);
            // Une valeur posée par F10 ou F4 peut ne pas avoir de position ici : la phrase la dit.
            Func<string,string[],string,string,Func<string,string>,string,FrameworkElement> part=(cle,valeurs,id,titre,effet,aide)=>{
                string ici=Rendu.PourCent(ini,cle);
                Func<string,string> dit=v=>Langue.Pourcent(Int32.Parse(v.TrimEnd('%')));
                return Choix24(id,titre,valeurs.Contains(ici)?effet(ici):aide+EnCeMoment(dit(ici)),
                    valeurs.Select(v=>Pos24(id+"-"+v.TrimEnd('%'),dit(v),ici==v,libre,()=>ImageR4(p,q=>Styles.Regler(q,cle,v),PourLaProchaine),effet(v))).ToArray());
            };
            string sans=L(" Le jeu reste aussi fluide (estimé)."," The game stays as smooth (estimated).");
            return Ui.Carte(Ui.Section(L("Ambiance","Atmosphere")),
                pour==null?null:Ui.Puce(connu?"Accent":"Doux",pour).Marge(0,0,0,14),
                Lignes24(
                    choix("hnh_colors",Rendu.Couleurs,"couleurs",L("Couleurs","Colors"),new[]{L("D’origine","Original"),L("Naturelles","Natural"),L("Vives","Vivid"),L("Cinéma","Cinema")},
                        new[]{L("Les couleurs du jeu, sans retouche.","The game’s own colors, untouched."),L("Au plus près de la réalité.","As close to real life as possible.")+sans,
                            L("Plus de soleil.","More sunshine.")+sans,L("Plus de contraste, comme dans un film.","More contrast, like in a film.")+sans}),
                    cent?part("hnh_weather",Rendu.Rythme,"meteo",L("Changements de temps","Weather changes"),EffetTemps,L("100\u00a0% : comme le jeu. 200\u00a0% : le temps change deux fois plus souvent.","100%: like the game. 200%: the weather changes twice as often.")):null,
                    cent?part("hnh_rain",Rendu.Pluie,"pluie",L("Pluie et orages","Rain and storms"),EffetPluie,L("100\u00a0% : comme le jeu. 200\u00a0% : deux fois plus de pluie et d’orages.","100%: like the game. 200%: twice as much rain and storms.")):null,
                    cent?null:choix("hnh_weather",Rendu.Meteo,"meteo",L("Météo","Weather"),new[]{L("D’origine","Original"),L("Change souvent","Changes often"),L("Change très souvent","Changes very often")},
                        new[]{L("Soleil, nuages, pluie, orage : au rythme du jeu.","Sun, clouds, rain, storms: at the pace of the game."),L("Le temps change plus souvent que dans le jeu.","The weather changes more often than in the game."),
                            L("Le temps change sans arrêt : soleil, nuages, pluie, orage.","The weather keeps changing: sun, clouds, rain, storms.")})));
        }
        // « 3 fois », « une fois et demie », « 10 fois ».
        static string Fois(string cent){
            int n=Int32.Parse(cent.TrimEnd('%'));
            return n==150?L("une fois et demie","one and a half times"):(n/100.0).ToString("0.#",Langue.Culture)+L(" fois"," times");
        }
        static string EffetTemps(string v){return v=="100%"?L("Comme dans le jeu.","Like in the game."):L("Le temps change ","The weather changes ")+Fois(v)+L(" plus souvent que dans le jeu."," as often as in the game.");}
        static string EffetPluie(string v){
            return v=="100%"?L("Comme dans le jeu.","Like in the game."):v=="50%"?L("Deux fois moins de pluie et d’orages que dans le jeu.","Half as much rain and storms as in the game."):
                Fois(v)+L(" plus de pluie et d’orages que dans le jeu."," as much rain and storms as in the game.");
        }
        FrameworkElement ChoixNettete(PaquetVodka p,IniVodka ini,bool libre){
            int n=C21.ReadSharp(ini);
            var valeurs=new[]{0,20,40,60,80,100};
            Func<int,string> effet=v=>v==0?L("L’image telle que le jeu la donne.","The picture as the game draws it."):v<60?L("Des contours un peu plus nets. Le jeu reste aussi fluide (estimé).","Slightly crisper edges. The game stays as smooth (estimated)."):
                v<100?L("Des contours bien marqués. Le jeu reste aussi fluide (estimé).","Strong edges. The game stays as smooth (estimated)."):L("Au plus fort : l’image peut paraître granuleuse.","At its strongest: the picture may look grainy.");
            return Choix24("nettete",L("Netteté ajoutée","Added sharpness"),effet(n)+(valeurs.Contains(n)?"":EnCeMoment(Langue.Pourcent(n))),
                valeurs.Select(v=>Pos24("nettete-"+v,v==0?L("Aucune","None"):Langue.Pourcent(v),n==v,libre,()=>Regler(p,"upscaler_sharpening",C21.Sharp(v),PourLaProchaine),effet(v))).ToArray());
        }
        FrameworkElement PlusImage(PaquetVodka p,IniVodka ini,bool libre,bool dlss){
            string sorte=ini.Valeur("upscaler"), filtre=ini.Valeur("upscaler_sharpener");
            string parDlss=L("DLSS est le plus net sur les cartes NVIDIA.","DLSS is the sharpest on NVIDIA cards."), parFsr=L("FSR marche partout.","FSR works on any card.");
            Func<string,string,string,Position> par=(v,nom,bulle)=>Pos24("upscaler-"+v,nom,sorte==v,libre&&C1923.CanScale(p,v),()=>Regler(p,"upscaler",v,PourLaProchaine),bulle);
            string rcas=L("RCAS limite les halos.","RCAS avoids halos."), cas=L("CAS accentue les contrastes.","CAS boosts contrast.");
            Func<string,bool,string,Position> net=(v,choisi,bulle)=>Pos24("upscaler_sharpener-"+v,v.ToUpperInvariant(),choisi,libre&&dlss,()=>Regler(p,"upscaler_sharpener",v,PourLaProchaine),bulle);
            return Ui.Pile(
                Ui.Carte(Ui.Section(L("Chaque effet séparément","Each effect on its own")),
                    Ui.Note(L("Ombres, reflets, éclairage, herbe, distance : plus de cent réglages dans une fenêtre à part.","Shadows, reflections, lighting, grass, distance: more than a hundred settings in their own window.")),
                    Ui.Rangee(Button24("graph42",L("Ouvrir la liste des effets","Open the list of effects"),false,libre,()=>EffetsR4(p,false)),
                        Button24("graph42-annuler",L("Annuler le dernier changement","Undo the last change"),false,libre&&File.Exists(p.Reglages+".avant-image42"),()=>EffetsR4(p,true))).Marge(0,4,0,4)),
                Ui.Carte(Ui.Section(L("Agrandissement de l’image","Picture upscaling")),Lignes24(
                    Choix24("upscaler",L("Méthode","Method"),parDlss+" "+parFsr,par("dlss","DLSS",parDlss),par("fsr","FSR",parFsr)),
                    Choix24("upscaler_sharpener",L("Filtre de netteté","Sharpening filter"),rcas+" "+cas+L(" Avec DLSS seulement."," With DLSS only."),
                        net("rcas",filtre=="rcas"||String.IsNullOrEmpty(filtre),rcas),net("cas",filtre=="cas",cas)))),
                Ui.Carte(Ui.Section(L("Réglages gardés en mémoire","Saved settings")),
                    Slots24(p,libre,MoteurTest.Vulkan1918(profil191),Controls24.Read(p.Dossier),(k,v)=>Regler(p,k,v,PourLaProchaine))),
                Ui.Carte(NoteR4(libre)),
                TuilePage(9,L("Tous les réglages techniques, sans exception.","Every technical setting, without exception.")).Marge(0,0,0,16));
        }

        void EffetsR4(PaquetVodka p,bool annuler){
            if(VerrouVersion||selection!=MoteurTest.V1943R4)return;
            // La fenêtre s’ouvre une fois, sur les réglages montrés ; ce que le joueur y change, et rien d’autre, va dans les deux parties.
            Dictionary<string,string> choix=null;
            if(!annuler){
                try{choix=Visuel42.Demander(Window.GetWindow(this),p);}
                catch(Exception ex){Dire(ex.Message,"Alerte");return;}
                if(choix==null||choix.Count==0)return;
            }
            DansLesDeux(p,q=>{
                if(choix!=null)Visuel42.Changer(q,choix);
                else if(q==p||File.Exists(q.Reglages+".avant-image42"))Visuel42.Annuler(q);
            },annuler?L("Le dernier changement est annulé.","The last change is undone."):PourLaProchaine);
        }

        // ---------- Commandes ----------

        // Les touches de la version choisie.
        PaquetVodka PaquetTouches {get{return EnEssai?PaquetChoisi:PaquetCommun;}}

        FrameworkElement PageCommandes(){
            var avec=ModeVodka&&E.InstallationPresente?CarteAvecQuoi(PaquetTouches):null;
            var page=Ui.Pile(Ui.Titre(L("Commandes","Controls"),Ui.Pastille(avec!=null?L("Avec quoi tu joues, la souris et les touches.","What you play with, the mouse and the keys."):
                L("Clavier, souris et manette marchent ensemble : passe de l’un à l’autre quand tu veux.","Keyboard, mouse and controller work together: switch whenever you like."))));
            if(!ModeVodka||!E.InstallationPresente){page.Children.Add(Ui.Carte(Ui.Note(L("Le jeu n’est pas encore installé.","The game is not installed yet."))));return page;}
            if(avec!=null)page.Children.Add(avec);
            page.Children.Add(CarteSouris(PaquetTouches));
            page.Children.Add(Ui.Carte(Ui.Section(L("Touches utiles en jeu","Useful keys in game")).Marge(0,0,0,14),Briques.Grille(360,2,
                Briques.LigneTouche("F10",L("Le menu des réglages : image, commandes, manette.","The settings menu: graphics, controls, controller.")),
                Briques.LigneTouche("F4",L("Le menu des mods (parties avec mods).","The mod menu (sessions with mods).")),
                Briques.LigneTouche("F7",L("Vue à la première personne.","First-person view.")),
                Briques.LigneTouche("F8",L("Caméra en voiture ; en coop, le menu des joueurs.","Car camera; in co-op, the players menu.")),
                Briques.LigneTouche("F9",L("Montrer ou cacher le compteur de FPS.","Show or hide the FPS counter.")),
                Briques.LigneTouche("F6",L("Libérer la souris.","Free the mouse cursor."))).Marge(0,0,0,8)));
            if(captureCommande!=null)deplies.Add("touches");
            page.Children.Add(Repli("touches",L("Changer les touches","Change the keys"),L("Toutes les actions du jeu et leur touche.","Every action in the game and its key."),()=>Ui.Pile(ChoixPad(PaquetTouches),CarteTouchesVodka(PaquetTouches))));
            return page;
        }
        // Le même choix qu’à l’accueil, là où on le cherche aussi. Rien si le moteur de la prochaine partie ne le connaît pas.
        FrameworkElement CarteAvecQuoi(PaquetVodka p){
            if(!EnEssai||!CommandesAuChoix)return null;
            string c=ChoixCommandes.Lire(p);
            bool libre=E.Charge&&!VerrouVersion;
            Func<string,string,Position> un=(cle,nom)=>Pos24("avec-"+cle,nom,c==cle,libre,()=>{
                try{ChoixCommandes.Choisir(p,cle);}catch(IOException e){Dire(e.Message,"Alerte");}catch(UnauthorizedAccessException e){Dire(e.Message,"Alerte");}
                Rafraichir();
            },ChoixCommandes.Phrase(cle));
            return Ui.Carte(Choix24("avec",L("Avec quoi tu joues","What you play with"),ChoixCommandes.Phrase(c),
                un(ChoixCommandes.Auto,"Auto"),un(ChoixCommandes.Clavier,L("Clavier et souris","Keyboard and mouse")),un(ChoixCommandes.Manette,L("Manette","Controller"))));
        }
        // La souris et le clavier. La caméra et les gâchettes n’existent que pour les versions qui les règlent.
        FrameworkElement CarteSouris(PaquetVodka p){
            var plus=LignesCamera();
            var t=new TouchesVodka(p.Touches,VersionTouchesVodka);
            if(t.Erreur.Length>0)return plus.Length==0?CarteSourisVodka(p):Ui.Pile(CarteSourisVodka(p),Ui.Carte(Ui.Section(L("Souris et clavier","Mouse and keyboard")),Lignes24(plus)));
            bool libre=!E.Occupe, inverse=TouchesVodka.Flag(t.Reglage("InvertY"))==true;
            string sens=t.Reglage("AimSensitivity","MouseSensitivity");
            if(String.IsNullOrEmpty(sens))sens="0.0015";
            var valeurs=new[]{"0.0005","0.0008","0.0011","0.0015","0.002","0.0027","0.0036","0.005"};
            var active=ClavierWindows.Active();var installees=ClavierWindows.Installees();
            string monte=L("Pousser la souris fait monter la vue.","Pushing the mouse makes the view go up."), baisse=L("Pousser la souris fait baisser la vue.","Pushing the mouse makes the view go down.");
            Func<string,string,bool,string,Position> axe=(v,nom,choisi,bulle)=>Pos24("vertical-"+v,nom,choisi,libre,()=>Agir(()=>ChangerSourisVodka("InvertY",new string[0],v)),bulle);
            return Ui.Carte(Ui.Section(plus.Length==0?L("Souris","Mouse"):L("Souris et clavier","Mouse and keyboard")),Lignes24(new[]{
                Choix24("visee",L("Vitesse de la visée","Aiming speed"),L("×1 est la vitesse normale.","×1 is the normal speed.")+(valeurs.Contains(sens)?"":EnCeMoment(Multiple(sens)))+
                    L(" En jeu, les touches « "," In game, the “")+ClavierWindows.Nom("LBracket",active,installees)+L(" » et « ","” and “")+ClavierWindows.Nom("RBracket",active,installees)+L(" » la baissent et la montent.","” keys lower and raise it."),
                    valeurs.Select(v=>Pos24("visee-"+v,Multiple(v),sens==v,libre,()=>Agir(()=>ChangerSourisVodka("AimSensitivity",new[]{"MouseSensitivity"},v)))).ToArray()),
                Choix24("vertical",L("Haut et bas","Up and down"),inverse?baisse:monte,axe("0",L("Normal","Normal"),!inverse,monte),axe("1",L("Inversé","Inverted"),inverse,baisse))
            }.Concat(plus).ToArray()));
        }
        FrameworkElement[] LignesCamera(){
            if(!EnEssai||!selection.Choices)return new FrameworkElement[0];
            var p=PaquetChoisi;
            var pref=Controls24.Read(p.Dossier);
            bool libre=E.Charge&&!VerrouVersion;
            var aides=new Dictionary<string,string>{{"profile",L("Celle de la version du jeu.","The one of this game version.")},{"direct",L("Répond tout de suite à la souris.","Answers the mouse right away.")},{"fluide",L("Adoucit les mouvements de la souris.","Softens the mouse movements.")}};
            Func<string,string,Position> cam=(v,nom)=>Pos24("camera-"+v,nom,pref.Camera==v,libre,()=>Regler(p,"camera24",v,PourLaProchaine),aides[v]);
            var noms=new Dictionary<string,string>{{"40",L("Très rapide","Very fast")},{"80",L("Rapide","Fast")},{"120",L("Moyenne","Medium")},{"200",L("Lente","Slow")},{"0",L("D’origine","Original")}};
            return new[]{
                Choix24("camera",L("Caméra à la souris","Mouse camera"),pref.Camera!=null&&aides.ContainsKey(pref.Camera)?aides[pref.Camera]:null,cam("profile",L("Normale","Normal")),cam("direct",L("Directe","Direct")),cam("fluide",L("Douce","Soft"))),
                Choix24("rampe",L("Vitesse des gâchettes au clavier","Trigger speed on the keyboard"),L("Plus c’est rapide, plus le jeu répond vite aux touches, par exemple en musculation.","The faster, the quicker the game answers your keys, for instance in the gym."),
                    Controls24.Ramp.Select(v=>Pos24("rampe-"+v,noms.ContainsKey(v)?noms[v]:v+" ms",pref.Ramp==v,libre,()=>Regler(p,"ramp24",v,PourLaProchaine),v=="0"?L("Comme dans le jeu.","Like in the game."):v+" ms")).ToArray())
            };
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
