// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using System.Collections.Generic;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;

namespace Hnh {
    // La partie avec mods : mode histoire, hors ligne, dans son propre profil et sur une copie de la progression. Les cases de la
    // page « Mods » vont dans choix.txt ; KitMods les lit, prépare ce profil et lance le jeu. L’interrupteur de la page
    // « Jouer » va dans mode.txt : éteint, ou sans rien de coché, le grand bouton lance la partie normale.
    static class ModsGpt {
        internal static string Dossier {get{return Profils115.Personnel?Profils115.RacineMods:KitMods.Racine;}}
        static string Fichier {get{return Path.Combine(Dossier,"choix.txt");}}
        static string Repere {get{return Path.Combine(Dossier,"mode.txt");}}
        internal static string Moteur {get{return Path.Combine(Dossier,"VODKA","vodka.exe");}}
        internal static bool Present {get{
            return !C1927.Small && KitMods.Pret;
        }}
        // Ce que le menu posé sait faire : ses identifiants sont écrits dans trainer.asi (1 Mo). Lu une fois, puis seulement s’il change.
        internal static string Menu {get{return Path.Combine(Dossier,"menu","shvi","plugins","trainer.asi");}}
        static readonly object verrouMenu=new object();
        static string luMenu;
        static bool menuJames,menuOutils,menuVisage,menuGilet;
        static HashSet<string> menuNeuves=new HashSet<string>(StringComparer.Ordinal);
        static bool Connait(Func<bool> quoi){
            lock(verrouMenu)try{
                var f=new FileInfo(Menu);
                string marque=f.Exists?f.Length+"|"+f.LastWriteTimeUtc.Ticks:"";
                if(marque!=luMenu){
                    string t=f.Exists?Encoding.ASCII.GetString(File.ReadAllBytes(f.FullName)):"";
                    menuJames=t.Contains("look.james");menuOutils=t.Contains("tool.cloner");menuVisage=t.Contains("james.keepface");menuGilet=t.Contains("Gilet toujours plein");
                    menuNeuves=new HashSet<string>(Neuves.Where(t.Contains),StringComparer.Ordinal);luMenu=marque;
                }
                return quoi();
            }catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }
        static readonly string[] Neuves={"money.nolimit","arme.gta"};
        static bool Allumable(string id){return !Neuves.Contains(id)||Connait(()=>menuNeuves.Contains(id));}
        // La tenue de James Lee vient de la garde-robe du jeu : c’est le menu qui la met. Avec un menu plus ancien, il reste la liste des
        // textures de Jason à recolorer, si elle est écrite.
        internal static bool JamesParMenu {get{return Connait(()=>menuJames);}}
        // Les menus plus récents lui donnent aussi un autre visage.
        internal static bool JamesVisage {get{return Connait(()=>menuJames&&menuVisage);}}
        internal static bool JamesPret {get{return JamesParMenu||File.Exists(Path.Combine(Dossier,"apparence.txt"));}}
        // Le menu en fenêtre, avec la souris et la page « Argent et objets ».
        internal static bool MenuEnFenetre {get{return Connait(()=>menuOutils);}}
        internal static bool Joue {get{
            string parties=Path.Combine(Dossier,"parties");
            return Directory.Exists(parties) && Directory.EnumerateDirectories(parties).Any();
        }}
        // Le dossier des journaux de la dernière partie avec mods, « 20261228-213741-mods ». Rien s’il n’y en a pas.
        internal static string Derniere {get{return Parties(1).FirstOrDefault();}}
        // Les plus récentes d’abord.
        internal static List<string> Parties(int combien){
            string parties=Path.Combine(Dossier,"parties");
            try{
                if(Present&&Directory.Exists(parties))return Directory.EnumerateDirectories(parties)
                    .Where(d=>System.Text.RegularExpressions.Regex.IsMatch(Path.GetFileName(d),@"\A[0-9]{8}-[0-9]{6}-(mods|sans-menu)\z")).OrderByDescending(d=>Path.GetFileName(d),StringComparer.Ordinal).Where(FinMods.Jouee).Take(combien).ToList();
            }catch(IOException){}catch(UnauthorizedAccessException){}
            return new List<string>();
        }
        // La progression de la partie avec mods : la copie où le jeu sauvegarde. Lue seulement, pour en dire l’heure.
        internal static string Progression {get{return Path.Combine(Profils115.DonneesMods,Vodka.Titre,"saves");}}
        static string L(string fr,string en){return Langue.L(fr,en);}
        internal static string Outils {get{return L("Le cloneur de clés et les autres outils sont dans « Argent et objets ».","The key cloner and the other tools are under “Money and items”.");}}
        // Groupe, identifiant du menu, nom, explication, « essai » si l’auteur du menu ne l’a pas vérifié. Les noms sont ceux du menu F4.
        internal static string[][] Debut {get{
            string perso=L("Joueur","Player"), police=L("Police et passants","Police and people"), armes=L("Armes et véhicules","Weapons and vehicles");
            return new[]{
                new[]{perso,"player.god",L("God mode (invincible)","God mode (invincible)"),L("Rien ne te blesse.","Nothing hurts you."),""},
                // Cette ligne a changé de sens avec les menus plus récents : elle ne garde plus que le gilet, et le dit.
                !Connait(()=>menuGilet)?new[]{perso,"player.keepvitals",L("Toutes les jauges pleines","All meters full"),L("Santé, gilet et le reste.","Health, body armor and the rest."),""}:
                    new[]{perso,"player.keepvitals",L("Gilet toujours plein","Body armour always full"),L("Il faut en porter un.","You need to be wearing one."),""},
                new[]{perso,"player.noragdoll",L("Ne jamais tomber","Never fall over"),L("Les chocs ne te mettent plus à terre.","Hits no longer knock you down."),""},
                new[]{perso,"player.stamina",L("Endurance infinie","Infinite stamina"),L("Courir et nager sans se fatiguer.","Run and swim nonstop."),"essai"},
                new[]{perso,"player.breath",L("Respirer sous l’eau","Breathe underwater"),L("Plus de noyade.","No more drowning."),"essai"},
                new[]{perso,"player.abilityfull",L("Capacité toujours prête","Ability always ready"),L("Ta capacité spéciale reste chargée.","Your special ability stays charged."),"essai"},
                new[]{perso,"money.nolimit",L("Portefeuille sans limite","No wallet limit"),L("Un million entre d’un coup. Garde-le : sans lui, ton argent revient à 20\u202f000\u00a0$.","A million goes in at once. Keep it on: without it, your money goes back to $20,000."),""},
                new[]{police,"player.neverwanted",L("Jamais recherché","Never wanted"),L("Les étoiles disparaissent.","The stars go away."),""},
                new[]{police,"player.policeignore",L("La police m’ignore","Police ignore me"),L("Elle ne réagit plus à ce que tu fais.","They no longer react to what you do."),""},
                new[]{police,"player.ignored",L("Tout le monde m’ignore","Everyone ignores me"),L("Personne ne t’attaque.","Nobody attacks you."),""},
                new[]{police,"world.nocops",L("Pas de patrouilles","No patrols"),L("Moins de police dans les rues.","Fewer police in the streets."),""},
                new[]{armes,"arme.gta",L("Inventaire à la GTA","GTA-style inventory"),L("Toutes tes armes, rangées par case. Une seule se voit sur toi. Pour le couper : le menu F4.","All your weapons, sorted by slot. Only one shows on you. To turn it off: the F4 menu."),""},
                new[]{armes,"weapon.autorefill",L("Munitions infinies","Infinite ammo"),L("L’arme que tu tiens reste pleine.","The weapon you hold stays full."),"essai"},
                new[]{armes,"weapon.infclip",L("Sans recharger","No reload"),L("Ton chargeur ne se vide jamais.","Your clip never runs out."),""},
                new[]{armes,"weapon.keepdrop",L("Garder mes armes en mourant","Keep my weapons when I die"),L("Elles ne tombent plus par terre.","They no longer drop."),"essai"},
                new[]{armes,"veh.god",L("Véhicule indestructible","Indestructible vehicle"),L("Celui que tu conduis.","The one you are driving."),""},
                new[]{armes,"veh.autorepair",L("Réparation automatique","Automatic repair"),L("Dès que ton véhicule est abîmé.","As soon as your vehicle is damaged."),""},
                new[]{armes,"veh.seatbelt",L("Ceinture (jamais éjecté)","Seat belt (never thrown out)"),L("Tu ne tombes plus de moto non plus.","You no longer fall off bikes either."),""},
            }.Where(o=>Allumable(o[1])).ToArray();
        }}
        static IEnumerable<string> Cles {get{return new[]{"menu","james","recopier"}.Concat(Debut.Select(o=>o[1]));}}
        // Sans fichier : rien de coché, sauf « repartir de ma vraie partie » pour la toute première partie avec mods.
        internal static Dictionary<string,bool> Lire(){
            var d=Cles.ToDictionary(k=>k,k=>false,StringComparer.Ordinal);
            if(!File.Exists(Fichier)){d["recopier"]=!Joue;return d;}
            Gpt.Plain(Fichier);
            if(new FileInfo(Fichier).Length>4096)throw new IOException(L("La liste des mods est illisible.","The list of mods cannot be read."));
            foreach(string l in File.ReadAllLines(Fichier)){
                int i=l.IndexOf('=');
                if(i>0 && d.ContainsKey(l.Substring(0,i)))d[l.Substring(0,i)]=l.Substring(i+1)=="1";
            }
            return d;
        }
        static void Permis(){
            if(LancementVodka.VodkaTourne())throw new IOException(L("Quitte la partie avant de changer les mods.","Quit the game before changing the mods."));
            if(!Present)throw new IOException(L("Les mods ne sont pas sur ce PC.","The mods are not on this PC."));
        }
        static void Ecrire(Dictionary<string,bool> d){
            Permis();
            if(File.Exists(Fichier))Gpt.Plain(Fichier);
            Gpt.Atomic(Fichier,Encoding.ASCII.GetBytes(String.Concat(Cles.Select(k=>k+"="+(d[k]?"1":"0")+"\r\n"))));
        }
        // Allumé tant que rien ne dit le contraire : au moins une case cochée suffit alors pour jouer avec les mods.
        internal static bool Allume {get{
            if(!File.Exists(Repere))return true;
            Gpt.Plain(Repere);
            return new FileInfo(Repere).Length>8||File.ReadAllText(Repere).Trim()!="0";
        }}
        static void Retenir(bool oui){
            if(File.Exists(Repere))Gpt.Plain(Repere);else if(oui)return;
            Gpt.Atomic(Repere,Encoding.ASCII.GetBytes(oui?"1":"0"));
        }
        // Rien de coché : allumer les mods coche le menu, qui contient tout le reste.
        internal static void Allumer(bool oui){
            Permis();
            var d=Lire();
            if(oui&&!Coches(d)){d["menu"]=true;Ecrire(d);}
            Retenir(oui);
        }
        internal static void Choisir(string cle,bool oui){
            var d=Lire();d[cle]=oui;Ecrire(d);
            if(oui&&cle!="recopier")Retenir(true);
        }
        internal static void ToutDecocher(){var d=Lire();foreach(string k in Cles)d[k]=false;Ecrire(d);}
        // Au moins un mod : le menu, ou l’apparence quand elle est prête.
        static bool Coches(Dictionary<string,bool> d){return d["menu"] || d["james"]&&JamesPret;}
        // James Lee a besoin du menu : il se charge avec lui, case cochée ou non, et les options cochées s’allument donc aussi.
        internal static bool MenuCharge(Dictionary<string,bool> d){return d["menu"] || d["james"]&&JamesParMenu;}
        internal static bool Actifs(Dictionary<string,bool> d){return Present && Coches(d) && Allume;}
        internal static string Resume(Dictionary<string,bool> d,int montres=4){
            var l=new List<string>();
            if(d["menu"])l.Add(L("menu F4","F4 menu"));
            if(d["james"]&&JamesPret)l.Add("James Lee");
            if(MenuCharge(d))l.AddRange(Debut.Where(o=>d[o[1]]).Select(o=>Char.IsUpper(o[2][1])?o[2]:o[2].Substring(0,1).ToLower(Texte.Fr)+o[2].Substring(1)));
            return String.Join(", ",l.Take(montres))+(l.Count>montres?L(" et "," and ")+(l.Count-montres)+L(" de plus"," more"):"");
        }
        internal static PaquetVodka Paquet {get{return new PaquetVodka{Dossier=Dossier,Cle="mods",Nom=L("Partie avec mods","Game with mods")};}}
        internal static LancementVodka.Commande Commande(){
            if(!Present || !Actifs(Lire()))throw new IOException(L("Aucun mod n’est coché.","No mod is ticked."));
            return new LancementVodka.Commande{
                Programme=Chemins.Exe,Arguments=GptSession.Flag+" X "+KitMods.Mode,
                Dossier=Dossier
            };
        }
    }
    sealed partial class VuePrincipale {
        // La prochaine partie se fera-t-elle avec les mods ? Seulement avec PC43 R4 ; une lecture ratée compte pour non.
        bool ModsActifs {get{
            if(!EnEssai || selection!=MoteurTest.V1943R4)return false;
            try{return ModsGpt.Actifs(ModsGpt.Lire());}catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }}
        string LibelleJeu(){return ModsActifs?L("JOUER AVEC LES MODS","PLAY WITH MODS"):LibellePartie();}
        CheckBox CaseMod(string cle,string titre,string aide,bool coche,bool libre){
            var texte=Ui.Txt(titre,15,"Texte",true);
            var c=new CheckBox{IsChecked=coche,IsEnabled=libre,Content=aide.Length>0?Ui.Pile(texte,Ui.Txt(aide,13.5,"Doux")):(UIElement)texte};
            AutomationProperties.SetAutomationId(c,"mods-"+cle);
            AutomationProperties.SetName(c,titre);
            c.Click+=(s,e)=>ChangerMods(()=>ModsGpt.Choisir(cle,c.IsChecked==true));
            return c;
        }
        void ChangerMods(Action quoi){
            try{if(!VerrouVersion)quoi();}
            catch(Exception ex){Rafraichir();Dire(ex.Message,"Alerte");return;}
            Rafraichir();
        }
        FrameworkElement PageMods(){
            var page=Ui.Pile(Ui.Titre("Mods",Ui.Pastille(L("En solo et hors ligne, sur une copie de ta partie. Ta vraie partie ne bouge pas.","Solo and offline, on a copy of your save. Your real game never changes."))));
            if(!ModsGpt.Present){
                page.Children.Add(Ui.Carte(Ui.Puce("Alerte",C1927.Small?L("Les mods se jouent avec le profil Series X. Il se choisit dans « Paramètres », « Version du jeu ».","Mods run with the Series X profile. Pick it in “Settings”, “Game version”."):
                    L("Les mods ne sont pas sur ce PC.","The mods are not on this PC."))));
                return page;
            }
            var d=ModsGpt.Lire();
            bool libre=E.Charge&&!VerrouVersion, menu=d["menu"], charge=ModsGpt.MenuCharge(d), james=ModsGpt.JamesPret, actifs=ModsGpt.Actifs(d), bonne=EnEssai&&selection==MoteurTest.V1943R4;
            var etat=Ui.Carte(Briques.Interrupteur("mods-mode",L("Jouer avec les mods","Play with mods"),
                actifs?L("Allumés : ","On: ")+ModsGpt.Resume(d)+"."+(charge&&!menu?L(" Le menu F4 se charge aussi : c’est lui qui met la tenue."," The F4 menu loads too: it puts the outfit on."):""):L("Éteints : le grand bouton lance ta partie normale.","Off: the big button starts your normal game."),actifs,libre,v=>ChangerMods(()=>ModsGpt.Allumer(v))));
            var corps=(StackPanel)etat.Child;
            if(E.JeuLance||LancementVodka.VodkaTourne())corps.Children.Add(Ui.Puce("Alerte",L("Tu joues : les cases se rallument quand tu quittes le jeu.","You are playing: the boxes come back when you quit the game.")));
            if(actifs && !bonne){
                corps.Children.Add(Ui.Puce("Alerte",L("Les mods se jouent avec la version PC43 R4, une autre est choisie.","Mods run with the PC43 R4 version; another one is selected.")));
                corps.Children.Add(Ui.Rangee(Ui.Bouton(L("Prendre PC43 R4","Use PC43 R4"),()=>{ChoisirMoteur(MoteurTest.V1943R4);Rafraichir();},null,libre&&MoteurTest.V1943R4.Available)).Marge(Ui.Retrait,2,0,4));
            }
            var tout=Ui.Bouton(L("Tout décocher","Untick everything"),()=>ChangerMods(ModsGpt.ToutDecocher),null,libre&&d.Values.Any(v=>v));
            AutomationProperties.SetAutomationId(tout,"mods-rien");tout.Margin=new Thickness(0);
            // Avec les mods allumés et une autre version choisie, c’est la partie normale de cette version qui partirait : le bouton reste éteint.
            var jouer=Ui.Bouton(actifs?L("Jouer avec les mods","Play with mods"):L("Jouer","Play"),()=>Agir(()=>ContinuerPartie()),"Jouer",libre&&EnEssai&&(bonne||!actifs));
            jouer.FontSize=19;jouer.MinHeight=54;jouer.Margin=new Thickness(0,0,14,0);
            AutomationProperties.SetAutomationId(jouer,"mods-jouer");
            corps.Children.Add(Briques.Trait(14,16));
            corps.Children.Add(Ui.RangeeCentree(jouer,tout).Marge(0,0,0,8));
            page.Children.Add(etat);

            var groupes=new List<UIElement>();
            foreach(var g in ModsGpt.Debut.GroupBy(o=>o[0])){
                var pile=Ui.Pile(Briques.Etiquette(g.Key).Marge(0,0,0,13));
                foreach(var o in g)pile.Children.Add(CaseMod(o[1],o[2],(o[3]+(o[4]=="essai"?L(" À\u00a0l’essai."," Experimental."):"")).Trim(),d[o[1]],libre&&charge));
                groupes.Add(new Border{Background=Ui.B("Creux"),CornerRadius=new CornerRadius(18),Padding=new Thickness(18,16,16,7),Child=pile});
            }
            page.Children.Add(Ui.Carte(Ui.Section(L("Menu de mods","Mod menu")),
                CaseMod("menu",L("Menu de mods, touche F4","Mod menu, F4 key"),L("Argent, armes, corps, vêtements, voitures, météo, téléportation : tout se choisit pendant la partie. Une fois dans la ville, appuie sur F4.",
                    "Money, weapons, body, clothes, cars, weather, teleport: everything is picked while you play. Once in the city, press F4.")+(ModsGpt.MenuEnFenetre?" "+ModsGpt.Outils:""),menu,libre),
                Ui.Note(menu?L("Allumé dès le début de la partie. Tu peux tout changer en jeu avec F4.","On from the start of the game. You can change everything in game with F4."):
                    charge?L("Décoché, mais chargé quand même pour James Lee : ce qui est coché ici s’allume aussi.","Unticked, but loaded anyway for James Lee: what is ticked here turns on too."):
                    L("Coche le menu pour choisir ce qui s’allume dès le début de la partie.","Tick the menu to choose what is on from the start of the game.")).Marge(0,6,0,14),
                Briques.Grille(290,3,groupes.ToArray()).Marge(0,0,0,8)));
            page.Children.Add(Ui.Carte(Ui.Section(L("Apparence","Looks")),
                CaseMod("james",L("James Lee à la place de Jason","James Lee instead of Jason"),
                    ModsGpt.JamesVisage?L("Cheveux roses, visage jeune, sans barbe, sweat clair, pantalon rose. Pour changer de visage : menu F4, page « Apparence ».","Pink hair, a young face, no beard, light sweatshirt, pink trousers. To pick another face: F4 menu, “Looks” page."):
                    ModsGpt.JamesParMenu?L("Cheveux roses, sans barbe, sweat clair, pantalon rose. Le visage reste celui de Jason.","Pink hair, no beard, light sweatshirt, pink trousers. Jason keeps his own face."):
                    james?L("Les couleurs de ses habits et de ses cheveux. Le visage et la carrure restent ceux de Jason pour l’instant.","The colors of his clothes and hair. The face and build stay Jason’s for now."):
                    L("Arrive avec le prochain menu de mods.","Comes with the next mod menu."),d["james"]&&james,libre&&james)));
            page.Children.Add(Ui.Carte(Ui.Section(L("Ta partie avec mods","Your game with mods")),
                CaseMod("recopier",L("Repartir de ma vraie partie","Start again from my real game"),L("Au prochain lancement avec les mods, ta vraie partie est recopiée ici, une seule fois. L’ancienne copie est gardée.","At the next launch with mods, your real game is copied here, once. The old copy is kept."),d["recopier"],libre),
                Briques.Trait(2,12),
                Ui.Note(ImageMods()),
                Ui.Note(L("Ces mods sont tout neufs : si le jeu se ferme tout seul, décoche la dernière chose que tu as cochée et rejoue.","These mods are brand new: if the game closes on its own, untick the last thing you ticked and play again."))));
            return page;
        }
        // L’image de la partie avec mods : la page « Image » écrit ses choix dans les deux parties ; restent les réglages qu’un seul moteur connaît.
        // Les touches : recopiées de la partie normale à chaque lancement, sauf si ce dossier de mods a déjà les siennes (KitMods.PreparerPartie).
        static string ImageMods(){
            bool aPart=Profils115.Personnel&&File.Exists(Path.Combine(Path.GetDirectoryName(ModsGpt.Moteur),"bindings.ini"));
            string suit=aPart?L("Chaque choix de la page « Image » vaut aussi ici. Les touches, elles, sont à part.","Each choice on the “Graphics” page also applies here. The keys are separate."):
                L("Chaque choix de la page « Image » vaut aussi ici, et les touches suivent celles de ta partie normale.","Each choice on the “Graphics” page also applies here, and the keys follow your normal game.");
            return Rendu.Connu==Rendu.ConnuMods?suit:suit+(Rendu.ConnuMods?L(" Les couleurs et la météo marchent déjà ici."," Colors and weather already work here."):
                L(" Seules les couleurs et la météo ne marchent pas encore ici."," Only colors and weather do not work here yet."));
        }
        async Task JouerMods(){
            if(VerrouVersion || !ModsActifs){Dire(L("Les mods ne peuvent pas être lancés maintenant.","The mods cannot be started right now."),"Alerte");return;}
            LancementVodka.Commande commande;
            E.Occupe=true;
            try{
                Rafraichir();
                commande=await Task.Run(()=>{
                    if(Vodka.CeQuiTourne().Count!=0)throw new IOException(L("Une autre partie ou opération est déjà en cours.","Another game or task is already running."));
                    return ModsGpt.Commande();
                });
            }catch(Exception e){Dire("Mods   ·   "+e.Message,"Alerte");return;}
            finally{E.Occupe=false;Rafraichir();}
            if(VerrouVersion || !ModsActifs)return;
            var resume=new List<string>{L("Partie avec mods","Game with mods")+"   ·   "+ModsGpt.Resume(ModsGpt.Lire())+"   ·   "+L("Copie de ta partie","Copy of your save")};
            string avant=ModsGpt.Derniere;
            var result=await Jeu("Partie avec mods",commande,ModsGpt.Paquet,"partie");
            if(result!=null)Finir(result,resume);
            Rafraichir();
            if(result!=null&&!result.Detache)ApresMods(avant);
        }
    }
}
