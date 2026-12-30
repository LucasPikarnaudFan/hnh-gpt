// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using O = Hnh.Online;
using Dico = System.Collections.Generic.Dictionary<string, object>;

namespace Hnh {
    // HNH Online : l'entree, « Creer », « Rejoindre », « Reprendre une campagne ». (Personnage, amis, mods : OnlineMods.cs.)
    // Rien ne part sur le reseau sans un clic : « Voir la partie », « Ouvrir la partie », « Entrer ». (Le lancement du jeu : OnlinePartie.cs.)
    sealed partial class VuePrincipale {
        internal const int PageOnlineNo=17, PageCreerNo=18, PageRejoindreNo=19, PageReprendreNo=20, PagePersoNo=21, PageAmisNo=22, PageProfilsNo=23;
        static bool EnLigne(int page){return page>=PageOnlineNo&&page<=PageProfilsNo;}

        // ---------- Les reponses gardees, et les demandes ----------

        readonly Dictionary<string,OnlineReponse> lus=new Dictionary<string,OnlineReponse>(StringComparer.Ordinal);
        readonly HashSet<string> enRoute=new HashSet<string>(StringComparer.Ordinal);
        bool onlineOccupe;
        int onlineTour;         // une reponse demandee avant un changement est perdue : elle serait vieille

        void Oublier(){lus.Clear();enRoute.Clear();onlineTour++;}

        // Une lecture sur ce PC : faite une fois, a l'affichage de la page. Nul tant qu'elle n'est pas arrivee.
        OnlineReponse Lu(string commande,Dico args=null){
            string cle=commande+(args==null?"":O.Json(args));
            OnlineReponse r;
            if(lus.TryGetValue(cle,out r))return r;
            var outil=O.Outil;
            if(outil.Immediat)return lus[cle]=outil.Appeler(commande,args);
            if(enRoute.Add(cle))Charger(cle,commande,args);
            return null;
        }
        async void Charger(string cle,string commande,Dico args){
            var outil=O.Outil;int tour=onlineTour;
            var r=await Task.Run(()=>outil.Appeler(commande,args));
            if(tour!=onlineTour)return;
            enRoute.Remove(cle);lus[cle]=r;
            if(EnLigne(Page)&&question==null)Rafraichir();
        }
        // Une demande du joueur. Un refus est dit ; nul : une autre demande est en cours.
        async Task<OnlineReponse> Faire(string commande,Dico args=null){
            if(onlineOccupe)return null;
            var outil=O.Outil;
            onlineOccupe=true;
            OnlineReponse r;
            try{
                if(outil.Immediat)r=outil.Appeler(commande,args);
                else{Rafraichir();r=await Task.Run(()=>outil.Appeler(commande,args));}
            }finally{onlineOccupe=false;}
            Oublier();
            if(!r.Ok)Dire(r.Texte.Length>0?r.Texte:L("HNH Online a refusé.","HNH Online refused."),"Alerte");
            Rafraichir();
            return r;
        }
        async void Puis(string commande,Dico args=null,string bon=null){
            var r=await Faire(commande,args);
            if(r!=null&&r.Ok&&bon!=null)Dire(bon,"Bon");
        }

        // ---------- Les memes gestes partout ----------

        static Button B(string id,string texte,Action clic,string style=null,bool libre=true){
            var b=Ui.Bouton(texte,clic,style,libre);
            AutomationProperties.SetAutomationId(b,id);
            return b;
        }
        static TextBox Champ(string id,string nom,string valeur,int max,Action<string> change){
            var t=new TextBox{Text=valeur??"",MaxLength=max,MinWidth=180,MinHeight=36};
            AutomationProperties.SetAutomationId(t,id);AutomationProperties.SetName(t,nom);
            t.CaretIndex=t.Text.Length;          // la page refaite garde le curseur a la fin
            if(change!=null)t.TextChanged+=(s,e)=>change(t.Text);
            return t;
        }
        const int NomMax=24;        // la regle des noms de HNH Online : 1 a 24 caracteres
        static FrameworkElement Nomme(string nom,TextBox champ,params Button[] boutons){
            var titre=Ui.Txt(nom,14,"Doux");
            // Un nom : ce qui est ecrit, sur ce qui tient.
            if(champ.MaxLength>0&&champ.MaxLength<=40){
                Action compte=()=>titre.Text=nom+"   ·   "+champ.Text.Length+" / "+champ.MaxLength;
                compte();champ.TextChanged+=(s,e)=>compte();
            }
            return Ui.Pile(titre.Marge(0,0,0,4),Ui.Saisie(champ,boutons));
        }
        // Un choix a positions entre des valeurs : « valeur|texte ».
        static FrameworkElement Parmi(string id,string nom,string choisie,Action<string> choisir,params string[] positions){
            return Briques.Positions(id,nom,true,positions.Select(p=>{
                var x=p.Split('|');
                return new Position(id+"-"+x[0],x[1],x[0]==choisie,()=>choisir(x[0]));
            }).ToArray());
        }
        // Le haut d'une page : son titre, et ce qui l'empeche de marcher.
        StackPanel PageEnLigne(string titre,string phrase){
            var p=Ui.Pile(Ui.Titre(titre,Ui.Pastille(phrase)));
            if(Page==PageOnlineNo||Page==PageCreerNo||Page==PageRejoindreNo) {
                p.Children.Add(ProfilAuto());
                if(Page==PageOnlineNo||Page==PageCreerNo)p.Children.Add(CartePartageOnline());
                p.Children.Add(Ui.Carte(Ui.Section("HNH Online 2    /    Series "+OnlineXS.Serie+"    ·    R8 PC"),
                    Ui.Note(L("Relais est présélectionné pour jouer à distance. Confirmez chacun votre accord. En jeu, l’hôte utilise F4 → En ligne pour copier le code puis accepter son ami.",
                    "Different networks? Both choose Relay and the same address. Start here. In the game the host uses F4 → Online to copy the code and accept a friend."))));
            }
            if(!O.Outil.Present)p.Children.Add(Ui.Carte(Ui.Puce("Alerte",O.Absent),
                Ui.Note(L("Ces pages marcheront quand il sera là. Le jeu solo ne change pas.","These pages will work once it is there. The solo game does not change."))));
            else if(onlineOccupe)p.Children.Add(Ui.Carte(Ui.Puce("Doux",L("Un instant…","One moment…"))));
            return p;
        }
        // La reponse est la et bonne ? Sinon la page dit pourquoi.
        static bool Arrivee(Panel page,OnlineReponse r){
            if(r==null){page.Children.Add(Ui.Carte(Ui.Puce("Doux",L("Lecture…","Reading…"))));return false;}
            if(!r.Ok){page.Children.Add(Ui.Carte(Ui.Puce("Alerte",r.Texte.Length>0?r.Texte:L("HNH Online a refusé.","HNH Online refused."))));return false;}
            return true;
        }
        static string Date(object secondes){
            long s;
            if(!Int64.TryParse(Convert.ToString(secondes,CultureInfo.InvariantCulture),out s)||s<=0||s>4102444800L)return "";
            return new DateTime(1970,1,1,0,0,0,DateTimeKind.Utc).AddSeconds(s).ToLocalTime().ToString("d MMMM, HH:mm",Langue.Culture);
        }
        // Les profils de ce PC, et celui qui est actif.
        List<object> LesProfils(){var r=Lu("profils");return r!=null&&r.Ok?O.Liste(r.R):new List<object>();}
        static string Actif(List<object> profils){
            var p=profils.FirstOrDefault(x=>O.Oui(x,"actif"))??profils.FirstOrDefault();
            return p==null?"":O.Mot(p,"nom");
        }
        FrameworkElement ChoixProfil(string id,string choisi,Action<string> choisir){
            var profils=LesProfils();
            if(profils.Count==0)return Ui.Note(O.Outil.Present?L("Lecture des profils…","Reading profiles…"):L("Aucun profil.","No profile."));
            return Briques.Grille(220,3,profils.Select(p=>{
                string n=O.Mot(p,"nom");
                return (UIElement)Briques.Carte(id+"-"+n,id,OnlineRefus.Phrase(n),O.Oui(p,"sans_mods")?L("La partie telle quelle","The game as it is"):Combien(O.Liste(p,"mods").Count(m=>O.Oui(m,"actif"))),
                    n==choisi,true,()=>choisir(n));
            }).ToArray());
        }
        static string Combien(int mods){return mods==0?L("Aucun mod allumé","No mod turned on"):mods==1?L("1 mod allumé","1 mod on"):mods+L(" mods allumés"," mods on");}

        // ---------- Le chemin de la liaison ----------

        string chemin="relais", relais="https://euc1-1.relay.n0.iroh.link/";
        bool accord;
        static string PhraseChemin(string c){
            switch(c){
                case "maison":return L("Réseau de la maison : les PC de chez toi voient l’adresse locale de ton PC.","Home network: PCs in your home see your PC’s local address.");
                case "direct":return L("Internet, en direct : les autres joueurs voient ton adresse Internet.","Direct Internet: other players see your Internet address.");
                case "relais":return L("Par un relais : les autres joueurs ne voient pas ton adresse, le relais la voit.","Through a relay: other players do not see your address, the relay does.");
                default:return L("Seulement ce PC : rien ne sort, personne d’autre ne peut entrer.","This PC only: nothing leaves it, nobody else can join.");
            }
        }
        bool CheminPret {get{return chemin=="ce_pc"||accord&&(chemin!="relais"||relais.Trim().Length>0);}}
        FrameworkElement CarteChemin(Action change){
            var c=Ui.Carte(Ui.Section(L("Chemin de la liaison","Connection path")),
                Parmi("chemin",L("Chemin de la liaison","Connection path"),chemin,v=>{chemin=v;accord=false;fiche=null;ficheRefusee=null;Rafraichir();},
                    "ce_pc|"+L("Ce PC","This PC"),"maison|"+L("Maison","Home"),"direct|"+L("Direct","Direct"),"relais|"+L("Relais","Relay")),
                Ui.Puce(chemin=="ce_pc"?"Bon":"Alerte",PhraseChemin(chemin)).Marge(0,10,0,0));
            var pile=(Panel)c.Child;
            CheckBox ouiRelais=null;
            if(chemin=="relais")pile.Children.Add(Nomme(L("Adresse du relais","Relay address"),Champ("relais",L("Adresse du relais","Relay address"),relais,200,v=>{relais=v;accord=false;fiche=null;ficheRefusee=null;if(ouiRelais!=null)ouiRelais.IsChecked=false;change();})).Marge(0,4,0,0));
            if(chemin!="ce_pc"){
                var oui=new CheckBox{Content=Ui.Txt(L("J’ai compris et je suis d’accord","I understand and I agree")),IsChecked=accord};
                AutomationProperties.SetAutomationId(oui,"accord");
                ouiRelais=oui;oui.Click+=(s,e)=>{accord=oui.IsChecked==true;if(fiche!=null){fiche=null;Rafraichir();}else change();};
                pile.Children.Add(oui.Marge(0,10,0,0));
            }
            return c;
        }
        Dico AvecChemin(Dico d){
            d["chemin"]=chemin;d["accord"]=chemin!="ce_pc"&&accord;
            if(chemin=="relais")d["relais"]=relais.Trim();
            return d;
        }

        // ---------- L'entree ----------

        FrameworkElement PageOnline(){
            switch(Page){
                case PageCreerNo:return PageCreer();
                case PageRejoindreNo:return PageRejoindre();
                case PageReprendreNo:return PageReprendre();
                case PagePersoNo:return PagePersonnage();
                case PageAmisNo:return PageAmis();
                case PageProfilsNo:return PageProfils();
            }
            var p=PageEnLigne("HNH Online",L("Essai. À plusieurs, chacun sur son PC. Ta partie solo ne change jamais.","Trial. Together, each on their own PC. Your solo game never changes."));
            p.Children.Add(Ui.Rangee(B("retour-solo",L("Revenir au solo","Back to solo"),()=>Aller(0),"Principal"),
                B("online-actualiser",L("Actualiser","Refresh"),()=>{Oublier();Rafraichir();})).Marge(0,0,0,16));
            p.Children.Add(Briques.Grille(280,3,
                TuileOnline(PageCreerNo,L("Ouvrir une partie et inviter.","Open a session and invite.")),
                TuileOnline(PageRejoindreNo,L("Coller le code reçu d’un ami.","Paste the code a friend gave you.")),
                TuileOnline(PageReprendreNo,L("Tes campagnes, leurs points et leurs copies.","Your campaigns, their checkpoints and copies.")),
                TuileOnline(PagePersoNo,L("Ton nom et ton apparence.","Your name and look.")),
                TuileOnline(PageAmisNo,L("Ajouter, retirer, bloquer.","Add, remove, block.")),
                TuileOnline(PageProfilsNo,L("Choisir, vérifier et partager tes mods.","Choose, check and share your mods.")),
                TuileOnline(PageParametresNo,L("Les réglages du launcher.","The launcher settings."))).Marge(0,0,0,16));
            return p;
        }
        Button TuileOnline(int n,string aide){
            var b=Briques.Tuile("aller-"+n,IconeDe(n),NomPage(n),aide,()=>Aller(n));
            b.Background=Ui.B("Carte");
            return b;
        }

        // ---------- Creer ----------

        string nomPartie="Session privée", genre="invitation", combat="cooperation", campagneChoisie="", profilPartie="";
        int places=2;
        bool passif=true;

        FrameworkElement PageCreer(){
            var p=PageEnLigne(L("Créer une partie","Create a session"),L("Ton PC héberge : c’est lui qui fait foi.","Your PC hosts: it has the final say."));
            var profils=LesProfils();
            if(profils.All(x=>O.Mot(x,"nom")!=profilPartie))profilPartie=Actif(profils);
            Button creer=null;
            Func<bool> pret=()=>DisponibleAuto&&O.Outil.Present&&!onlineOccupe&&nomPartie.Trim().Length>0&&profilPartie.Length>0&&CheminPret;
            Action change=()=>{if(creer!=null)creer.IsEnabled=pret();};
            p.Children.Add(Ui.Carte(Ui.Section(L("La partie","The session")),
                Nomme(L("Nom de la partie","Session name"),Champ("partie-nom",L("Nom de la partie","Session name"),nomPartie,NomMax,v=>{nomPartie=v;change();})),
                Briques.LigneReglage(L("Places","Seats"),L("Toi compris.","Including you."),Parmi("places",L("Places","Seats"),places.ToString(),v=>{places=Int32.Parse(v);Rafraichir();},"2|2","3|3","4|4"))));
            // Le genre : ce qu'il change vraiment est ecrit sous chacun.
            Func<string,string,string,bool,UIElement> entree=(g,nom,effet,libre)=>Briques.Carte("genre-"+g,"genre",nom,effet,genre==g,libre,()=>{genre=g;Rafraichir();});
            p.Children.Add(Ui.Carte(Ui.Section(L("Qui peut la voir","Who can see it")),Briques.Grille(240,2,
                entree("invitation",L("Invitation","Invite"),L("Il faut le code, puis ton oui.","The code is needed, then your yes."),true),
                entree("amis",L("Amis","Friends"),L("Seuls tes amis peuvent demander à entrer.","Only your friends can ask to join."),true),
                entree("code","Code",L("Le code suffit : la personne entre comme invité.","The code is enough: the person joins as a guest."),true),
                entree("publique",L("Publique","Public"),L("Il faut un annuaire en ligne, pas encore disponible.","Needs an online directory, not available yet."),false))));
            // (Les mots du menu F4 : la, comme ici, c'est oui ou non.)
            p.Children.Add(Ui.Carte(Ui.Section(L("Combats entre joueurs","Fights between players")),
                Briques.Interrupteur("blesser",L("Les joueurs peuvent se blesser","Players can hurt each other"),L("C’est l’hôte qui le choisit, pour toute la partie. En jeu : touche F4.","The host chooses this for the whole game. In game: press F4."),
                    combat!="cooperation",true,v=>combat=v?"tir_allie":"cooperation"),
                Briques.Trait(11,11),
                Briques.Interrupteur("passif",L("Mode passif permis","Passive mode allowed"),L("Un joueur peut choisir que personne ne le blesse. Il ne blesse alors personne.","A player can choose that nobody hurts them. They then hurt nobody."),passif,true,v=>passif=v)));
            var r=Lu("campagnes");
            // (Une campagne a reparer ne reprend pas telle quelle : elle attend dans « Reprendre ».)
            var campagnes=r!=null&&r.Ok?O.Liste(r.R).Where(x=>O.Objet(x,"a_reparer").Count==0).ToList():new List<object>();
            if(campagnes.All(x=>O.Mot(x,"id")!=campagneChoisie))campagneChoisie="";
            var choix=new List<UIElement>{Briques.Carte("campagne-aucune","campagne",L("Sans campagne","No campaign"),L("Une partie libre.","A free session."),campagneChoisie=="",true,()=>{campagneChoisie="";Rafraichir();})};
            foreach(var x in campagnes){
                string id=O.Mot(x,"id");
                choix.Add(Briques.Carte("campagne-"+id,"campagne",O.Mot(x,"nom"),OnlineRefus.Motif(O.Mot(x,"point")),campagneChoisie==id,true,()=>{campagneChoisie=id;Rafraichir();}));
            }
            p.Children.Add(Ui.Carte(Ui.Section(L("Campagne","Campaign")),Briques.Grille(220,3,choix.ToArray()),r!=null&&!r.Ok?Ui.Puce("Alerte",r.Texte).Marge(0,8,0,0):null));
            p.Children.Add(Ui.Carte(Ui.Section(L("Profil de mods","Mod profile")),Ui.Note(L("Il sera activé quand la partie se lance.","It is activated when the session starts.")),ChoixProfil("profil-partie",profilPartie,n=>{profilPartie=n;Rafraichir();})));
            p.Children.Add(CarteChemin(change));
            // (L'ordre active lui-meme le profil choisi, et remet celui d'avant s'il refuse.)
            creer=B("creer",L("Ouvrir la partie","Open the session"),async()=>{
                if(!pret()||!await JeuEnLignePret()||!pret())return;
                var args=AvecChemin(new Dico{{"nom",nomPartie.Trim()},{"genre",genre},{"places",places},{"regles",new Dico{{"combat",combat},{"passif_permis",passif}}},{"profil",profilPartie}});
                if(campagneChoisie.Length>0)args["campagne"]=campagneChoisie;
                var reponse=await Faire("ordre-creer",args);
                if(reponse!=null&&reponse.Ok)await LancerEnLigne(O.Mot(reponse.R,"ordre"));
            },"Principal",pret());
            p.Children.Add(Ui.Rangee(creer).Marge(0,0,0,6));
            p.Children.Add(Ui.Note(ProgressionEnLigne).Marge(4,0,4,8));
            return p;
        }
        static string ProgressionEnLigne {get{return L("Progression Online séparée sur ce PC. Une invitation ne transfère pas la sauvegarde de l’hôte.","Online saves stay on this PC. Invitations do not transfer the host’s save.");}}

        // ---------- Rejoindre ----------

        string code="", profilEntree="";
        object fiche;                                   // la FicheSession recue, ou nul
        List<object> aFaire=new List<object>();
        OnlineReponse ficheRefusee;

        static string Statut(string s){
            switch(s){
                case "pret":return L("Prêt","Ready");
                case "manquant":return L("Il te manque","Missing");
                case "autre_version":return L("Autre version","Other version");
                case "autre_contenu":return L("Contenu différent","Different content");
                case "dependance":return L("Il manque un autre mod","Another mod is needed");
                case "ordre":return L("Ordre différent","Different order");
                case "reglage":return L("Réglage différent","Different setting");
                case "interdit":return L("Interdit dans cette partie","Not allowed in this session");
                case "repli":return L("Remplacé par l’apparence d’origine","Original look used instead");
                default:return L("À vérifier","To check");
            }
        }
        static bool LignePrete(object l){return !O.Oui(l,"bloque");}       // c'est HNH Online qui dit si une ligne empeche d'entrer
        static FrameworkElement Ligne(object l){
            string nom=OnlineRefus.Phrase(O.Mot(l,"nom")), ici=OnlineRefus.Phrase(O.Mot(l,"ici")), la=OnlineRefus.Phrase(O.Mot(l,"la")), faire=OnlineRefus.Phrase(O.Mot(l,"quoi_faire"));
            var bas=new List<string>();
            if(ici.Length>0)bas.Add(L("Chez toi : ","Yours: ")+ici);
            if(la.Length>0)bas.Add(L("En face : ","Theirs: ")+la);
            if(faire.Length>0)bas.Add(faire);
            return Ui.Pile(Ui.Puce(O.Mot(l,"statut")=="pret"?"Bon":O.Mot(l,"statut")=="interdit"?"Mauvais":"Alerte",(nom.Length>0?nom:O.Mot(l,"id"))+"   ·   "+Statut(O.Mot(l,"statut"))),
                bas.Count>0?Ui.Note(String.Join("   ·   ",bas)).Marge(28,-4,0,6):null);
        }
        static string Combats(object regles){
            return (O.Mot(regles,"combat")=="cooperation"?L("les joueurs ne peuvent pas se blesser","players cannot hurt each other"):L("les joueurs peuvent se blesser","players can hurt each other"))+
                (O.Oui(regles,"passif_permis")?L(", mode passif permis",", passive mode allowed"):"");
        }

        FrameworkElement PageRejoindre(){
            var p=PageEnLigne(L("Rejoindre","Join"),L("Colle le code reçu. Ton hôte sera contacté quand tu cliqueras sur Voir la partie.","Paste the code you got. The host is contacted when you click Show the session."));
            Button voir=null;
            Func<bool> pretVoir=()=>DisponibleAuto&&O.Outil.Present&&!onlineOccupe&&code.Trim().Length>0&&CheminPret;
            Action change=()=>{if(voir!=null)voir.IsEnabled=pretVoir();};
            voir=B("voir-partie",L("Voir la partie","Show the session"),async()=>{
                fiche=null;aFaire.Clear();ficheRefusee=null;
                string demande=code,cheminAvant=chemin,relaisAvant=relais;
                var reponse=await Faire("fiche",AvecChemin(new Dico{{"code",demande.Trim()}}));
                // (Le code a change pendant la demande : cette fiche n'est plus la bonne.)
                if(reponse==null||demande!=code||cheminAvant!=chemin||relaisAvant!=relais||!CheminPret)return;
                if(reponse.Ok)fiche=reponse.R;else ficheRefusee=reponse;
                Rafraichir();
            },null,pretVoir());
            p.Children.Add(CarteChemin(change));
            p.Children.Add(Ui.Carte(Ui.Section(L("Code de la partie","Session code")),
                Ui.Saisie(Champ("code",L("Code de la partie","Session code"),code,600,v=>{
                    bool avait=fiche!=null;code=v;fiche=null;
                    // (Un autre code : la fiche montree n'est plus la bonne.)
                    if(avait){Rafraichir();return;}
                    change();
                }),voir)));
            if(fiche==null){
                if(ficheRefusee!=null)p.Children.Add(Ui.Carte(Ui.Puce("Alerte",ficheRefusee.Texte)));
                return p;
            }
            var profils=LesProfils();
            if(profils.All(x=>O.Mot(x,"nom")!=profilEntree))profilEntree=Actif(profils);
            var campagne=O.Objet(fiche,"campagne");
            int presents,max;
            Int32.TryParse(O.Mot(fiche,"presents"),out presents);Int32.TryParse(O.Mot(fiche,"places"),out max);
            p.Children.Add(Ui.Carte(Ui.Section(O.Mot(fiche,"nom")),
                Ui.Txt(L("Hôte : ","Host: ")+O.Mot(fiche,"hote")),
                Ui.Txt(L("Places : ","Seats: ")+presents+" / "+max),
                Ui.Txt(L("Entrée : ","Entry: ")+(O.Mot(fiche,"genre")=="code"?L("le code suffit","the code is enough"):O.Mot(fiche,"genre")=="amis"?L("il faut être son ami, puis son oui","you must be their friend, then their yes"):L("il faut le oui de l’hôte","the host must say yes"))),
                Ui.Txt(L("Règles : ","Rules: ")+Combats(O.Objet(fiche,"regles"))),
                Ui.Txt(L("Campagne : ","Campaign: ")+(campagne.Count==0?L("aucune","none"):O.Mot(campagne,"nom")+(O.Mot(campagne,"point").Length>0?" · "+OnlineRefus.Motif(O.Mot(campagne,"point")):"")))));
            var exigences=O.Valeur(fiche,"exigences");
            var comparaison=profilEntree.Length==0?null:Lu("exigences-comparer",new Dico{{"exigences",exigences},{"profil",profilEntree}});
            var lignes=comparaison!=null&&comparaison.Ok?O.Liste(comparaison.R):new List<object>();
            bool modsPrets=comparaison!=null&&comparaison.Ok&&lignes.All(LignePrete), place=presents<max;
            var mods=Ui.Carte(Ui.Section(L("Tes mods et ceux de la partie","Your mods and the session’s")),ChoixProfil("profil-entree",profilEntree,n=>{profilEntree=n;aFaire.Clear();Rafraichir();}));
            var pile=(Panel)mods.Child;
            if(Arrivee(pile,comparaison)){
                if(lignes.Count==0)pile.Children.Add(Ui.Puce("Bon",L("Cette partie ne demande aucun mod.","This session needs no mods.")).Marge(0,10,0,0));
                foreach(var l in lignes)pile.Children.Add(Ligne(l).Marge(0,8,0,0));
            }
            if(aFaire.Count>0){
                pile.Children.Add(Ui.Note(L("Ce qui reste à faire :","What is left to do:")).Marge(0,10,0,0));
                foreach(var l in aFaire)pile.Children.Add(Ligne(l).Marge(0,4,0,0));
            }
            if(!modsPrets)pile.Children.Add(Ui.Rangee(B("preparer",L("Préparer mon profil","Prepare my profile"),async()=>{
                var reponse=await Faire("exigences-preparer",new Dico{{"exigences",exigences},{"profil",profilEntree}});
                if(reponse==null||!reponse.Ok)return;
                var neuf=O.Mot(reponse.R,"profil");
                if(neuf.Length>0)profilEntree=neuf;
                aFaire=O.Liste(reponse.R,"a_faire");
                Rafraichir();
            },null,!onlineOccupe&&comparaison!=null&&comparaison.Ok)).Marge(0,8,0,0));
            p.Children.Add(mods);
            if(!place)p.Children.Add(Ui.Carte(Ui.Puce("Mauvais",L("La partie est pleine.","The session is full."))));
            // (La liste de l'hote part avec la demande : elle est relue contre les fichiers de ce PC au moment d'entrer.)
            p.Children.Add(Ui.Rangee(B("rejoindre",L("Entrer","Join"),async()=>{
                if(fiche==null||!CheminPret||!await JeuEnLignePret()||fiche==null||!CheminPret)return;
                var reponse=await Faire("ordre-rejoindre",AvecChemin(new Dico{{"code",code.Trim()},{"profil",profilEntree},{"exigences",exigences}}));
                if(reponse!=null&&reponse.Ok)await LancerEnLigne(O.Mot(reponse.R,"ordre"));
            },"Principal",DisponibleAuto&&modsPrets&&place&&CheminPret&&!onlineOccupe)).Marge(0,0,0,6));
            p.Children.Add(Ui.Note(ProgressionEnLigne).Marge(4,0,4,8));
            return p;
        }

        // ---------- Reprendre une campagne ----------

        string campagneNeuve="", campagneOuverte="", membresOuverts="";

        static string Roles(string r){
            return r=="proprietaire"?L("Tu en es le propriétaire","You own it"):r=="gestionnaire"?L("Tu la gères","You manage it"):
                r=="membre"?L("Tu en es membre","You are a member"):r=="invite"?L("Tu étais invité","You were a guest"):r.Length==0?L("Tu n’en es pas membre","You are not a member"):r;
        }
        static string Id(object x){return x as string??O.Mot(x,"id");}

        static string NomRole(string r){
            return r=="proprietaire"?L("Propriétaire","Owner"):r=="gestionnaire"?L("Gérant","Manager"):r=="membre"?L("Membre","Member"):r=="invite"?L("Invité","Guest"):L("Inconnu","Unknown");
        }
        // Les membres d'une campagne. Changer un role ou exclure : seulement pour qui gere, jamais soi ni le proprietaire ; toujours confirme.
        void Membres(Panel pile,string id,string monRole){
            pile.Children.Add(Briques.Trait(16,14));
            pile.Children.Add(Ui.Txt(L("Les membres","The members"),16,"Texte",true));
            var r=Lu("campagne-membres",new Dico{{"id",id}});
            if(!Arrivee(pile,r))return;
            bool gere=monRole=="proprietaire"||monRole=="gestionnaire";
            foreach(var m in O.Liste(r.R)){
                string joueur=Id(m), nom=O.Mot(m,"nom"), role=O.Mot(m,"role"), repere=O.Mot(m,"repere");
                bool moi=O.Oui(m,"moi");
                string titre=nom+(repere.Length>0?"  ·  "+repere:"")+(moi?L("  (toi)","  (you)"):"");
                pile.Children.Add(Ui.Txt(titre,15.5,"Texte").Marge(0,12,0,0));
                if(!gere||moi||role=="proprietaire"){pile.Children.Add(Ui.Note(NomRole(role)));continue;}
                Action<string> changer=async neuf=>{
                    if(neuf==role)return;
                    if(!await Demander(L("Changer son rôle ?","Change their role?"),nom+" : "+NomRole(role)+" → "+NomRole(neuf),L("Changer","Change"),L("Annuler","Cancel"))){Rafraichir();return;}
                    Puis("campagne-role",new Dico{{"id",id},{"joueur",joueur},{"role",neuf}},L("Rôle changé.","Role changed."));
                };
                pile.Children.Add(Ui.Rangee(
                    Parmi("role-"+joueur,L("Rôle","Role"),role,changer,"gestionnaire|"+NomRole("gestionnaire"),"membre|"+NomRole("membre"),"invite|"+NomRole("invite")),
                    B("exclure-"+joueur,L("Exclure","Remove"),async()=>{
                        if(!await Demander(L("Exclure de la campagne ?","Remove from the campaign?"),nom+"\n\n"+L("Ce joueur n’en fera plus partie.","This player will no longer be part of it."),
                            L("Exclure","Remove"),L("Annuler","Cancel"),true))return;
                        Puis("campagne-exclure",new Dico{{"id",id},{"joueur",joueur}},L("Joueur exclu.","Player removed."));
                    },"Danger",!onlineOccupe).Marge(10,0,0,0)).Marge(0,6,0,0));
            }
        }

        FrameworkElement PageReprendre(){
            var p=PageEnLigne(L("Reprendre une campagne","Resume a campaign"),L("Les campagnes à plusieurs sont à part : jamais ta partie solo.","Shared campaigns are separate: never your solo game."));
            Button creer=null;
            creer=B("campagne-creer",L("Créer","Create"),()=>{var n=campagneNeuve.Trim();campagneNeuve="";Puis("campagne-creer",new Dico{{"nom",n}},L("Campagne créée.","Campaign created."));},
                null,O.Outil.Present&&!onlineOccupe&&campagneNeuve.Trim().Length>0);
            p.Children.Add(Ui.Carte(Nomme(L("Nouvelle campagne","New campaign"),Champ("campagne-nom",L("Nom de la campagne","Campaign name"),campagneNeuve,NomMax,v=>{campagneNeuve=v;creer.IsEnabled=O.Outil.Present&&v.Trim().Length>0;}),creer)));
            if(!O.Outil.Present)return p;
            var r=Lu("campagnes");
            if(!Arrivee(p,r))return p;
            var campagnes=O.Liste(r.R);
            if(campagnes.Count==0)p.Children.Add(Ui.Carte(Ui.Puce("Doux",L("Aucune campagne pour l’instant.","No campaign yet."))));
            foreach(var c in campagnes){
                string id=O.Mot(c,"id");
                var membres=String.Join(", ",O.Liste(c,"membres").Select(x=>x as string??O.Mot(x,"nom")));
                // Un point abime : le programme dit pourquoi, et rien n'est efface. Un point d'avant ou une autre suite la ramene.
                var souci=O.Objet(c,"a_reparer");
                bool abimee=souci.Count>0;
                var carte=abimee?Ui.Carte(Ui.Section(OnlineRefus.Phrase(O.Mot(c,"nom"))),
                    Ui.Puce("Alerte",OnlineRefus.Texte(O.Mot(souci,"code"),O.Mot(souci,"texte"))),
                    Ui.Note(L("Elle ne reprend pas telle quelle. Rien n’est effacé : reviens à un point d’avant.","It cannot resume as it is. Nothing is deleted: go back to an earlier checkpoint.")).Marge(0,6,0,0)):
                    Ui.Carte(Ui.Section(O.Mot(c,"nom")),
                    Ui.Txt(Roles(O.Mot(c,"role"))),
                    membres.Length>0?Ui.Txt(L("Avec : ","With: ")+O.Court(membres,300)):null,
                    Ui.Txt(L("Dernier point : ","Last checkpoint: ")+OnlineRefus.Motif(O.Mot(c,"point"))+"   "+Date(O.Valeur(c,"enregistree"))));
                var pile=(Panel)carte.Child;
                foreach(var copie in O.Liste(c,"copies"))
                    pile.Children.Add(Ui.Puce(O.Oui(copie,"a_jour")?"Bon":"Alerte",L("Copie chez ","Copy held by ")+O.Mot(copie,"nom")+(O.Oui(copie,"a_jour")?L(" : à jour",": up to date"):L(" : en retard",": behind"))).Marge(0,6,0,0));
                var branches=O.Liste(c,"branches");
                if(branches.Count>1||abimee&&branches.Count>0){
                    pile.Children.Add(Ui.Note(abimee?L("Ou choisis une suite à continuer :","Or pick a continuation:"):L("Plusieurs suites existent. Choisis celle que tu continues : les autres sont gardées.","Several continuations exist. Pick the one to continue: the others are kept.")).Marge(0,8,0,4));
                    foreach(var b in branches){
                        // Gardee a part : elle change des roles sans en avoir le droit. La raison se lit avant de choisir.
                        string bid=Id(b), par=O.Mot(b,"par"), nom=O.Mot(b,"nom"), raison=O.Mot(b,"a_part"), fin=" (gardée à part : "+raison+")";
                        if(raison.Length>0&&nom.EndsWith(fin,StringComparison.Ordinal))nom=nom.Substring(0,nom.Length-fin.Length);
                        bool courante=O.Oui(b,"courante");
                        string quoi=OnlineRefus.Motif(nom)+"   "+Date(O.Valeur(b,"enregistree"))+(par.Length>0?L("   par ","   by ")+par:"");
                        pile.Children.Add(Briques.LigneReglage(quoi,raison.Length>0?L("Gardée à part : ","Kept apart: ")+OnlineRefus.Raisons(raison)+".":null,B("branche-"+bid,courante?L("En cours","Current"):L("Continuer celle-ci","Continue this one"),
                            ()=>Puis("campagne-branche",new Dico{{"id",id},{"branche",bid}},L("Suite choisie.","Branch chosen.")),null,!onlineOccupe&&!courante)).Marge(0,4,0,4));
                    }
                }
                pile.Children.Add(Ui.Rangee(abimee?null:
                    B("heberger-"+id,L("Héberger","Host"),()=>{campagneChoisie=id;Aller(PageCreerNo);},"Principal"),
                    B("points-"+id,campagneOuverte==id?L("Cacher les points","Hide checkpoints"):L("Voir les points","Show checkpoints"),()=>{campagneOuverte=campagneOuverte==id?"":id;Rafraichir();}),
                    abimee?null:B("membres-"+id,membresOuverts==id?L("Cacher les membres","Hide members"):L("Membres","Members"),()=>{membresOuverts=membresOuverts==id?"":id;Rafraichir();})).Marge(0,10,0,0));
                if(membresOuverts==id&&!abimee)Membres(pile,id,O.Mot(c,"role"));
                if(campagneOuverte==id){
                    pile.Children.Add(Briques.Trait(16,14));
                    pile.Children.Add(Ui.Txt(L("Les points de reprise","The checkpoints"),16,"Texte",true));
                    var points=Lu("campagne-points",new Dico{{"id",id}});
                    if(Arrivee(pile,points))foreach(var x in O.Liste(points.R)){
                        string pid=Id(x), quoi=(O.Mot(x,"motif").Length>0?OnlineRefus.Motif(O.Mot(x,"motif")):pid)+"   "+Date(O.Valeur(x,"enregistree")??O.Valeur(x,"secs"));
                        pile.Children.Add(Briques.LigneReglage(quoi,null,B("point-"+pid,L("Revenir ici","Go back here"),async()=>{
                            if(!await Demander(L("Revenir à ce point ?","Go back to this checkpoint?"),
                                quoi+"\n\n"+L("La campagne reprendra d’ici. Ta partie solo ne change pas.","The campaign will resume from here. Your solo game does not change."),
                                L("Revenir ici","Go back here"),L("Annuler","Cancel")))return;
                            Puis("campagne-restaurer",new Dico{{"id",id},{"point",pid}},L("Campagne revenue à ce point.","Campaign restored to this checkpoint."));
                        },null,!onlineOccupe)).Marge(0,8,0,0));
                    }
                }
                p.Children.Add(carte);
            }
            return p;
        }
    }
}
