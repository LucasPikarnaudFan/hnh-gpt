// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using O = Hnh.Online;
using Dico = System.Collections.Generic.Dictionary<string, object>;

namespace Hnh {
    // Ces commandes partent exclusivement du clic sur l'un des deux boutons du relais.
    // Les options avancées ne changent jamais la destination d'un clic rapide.
    static class OnlineRapide {
        internal const string Relais="https://euc1-1.relay.n0.iroh.link/";
        static string L(string fr,string en){return Langue.L(fr,en);}
        static void Exiger(bool ok,string fr,string en){
            if(!ok)throw new IOException(L(fr,en));
        }
        static Dico ViaRelais(){
            return new Dico{{"chemin","relais"},{"relais",Relais},{"accord",true}};
        }
        internal static string Nettoyer(string texte){
            return new string((texte??"").Where(c=>!Char.IsWhiteSpace(c)&&c!='-').ToArray());
        }
        internal static string Nom(string nom){
            nom=(nom??"").Trim();
            if(nom.Length==0)nom=L("Joueur","Player");
            string s=L("Partie de ","Session of ")+nom;
            // Le contrat compte les scalaires Unicode, pas les unités UTF-16.
            int i=0;
            for(int n=0;i<s.Length&&n<24;n++)i+=Char.IsSurrogatePair(s,i)?2:1;
            return s.Substring(0,i).TrimEnd();
        }
        static string Texte(object o,string cle){return (O.Valeur(o,cle) as string??"").Trim();}
        internal static bool Compatible(object valeur){
            // La liste d'affichage du launcher est tronquée. Ici, vérifier chaque ligne.
            var lignes=valeur as IList;
            return lignes!=null&&lignes.Cast<object>().All(l=>Object.Equals(O.Valeur(l,"bloque"),false));
        }
        static string Actif(object valeur){
            var liste=valeur as IList;
            if(liste!=null){
                var actifs=liste.Cast<object>().Where(p=>O.Oui(p,"actif")).Take(2).ToList();
                if(actifs.Count==1)return Texte(actifs[0],"nom");
            }
            return "";
        }

        // L'outil vérifie ses propres règles et active le profil seulement à l'ordre final.
        // On ne télécharge aucun mod et on n'accepte jamais un profil incomplet.
        internal static async Task<string> Preparer(bool hote,string code,Func<string,Dico,Task<object>> demander){
            code=Nettoyer(code);
            Exiger(hote||(code.Length>4&&code.Length<=512&&code.StartsWith("HNH1",StringComparison.OrdinalIgnoreCase)),
                "Colle le code HNH complet envoyé par ton ami.","Paste the full HNH code from your friend.");
            string profil=Actif(await demander("profils",null));
            Exiger(profil.Length>0,"Choisis un profil dans Plus d’options.","Choose a profile in More options.");
            var args=ViaRelais();
            if(hote){
                var moi=await demander("moi",null);
                Exiger(moi is Dico,"Impossible de lire ton personnage.","Your character could not be read.");
                args["nom"]=Nom(Texte(moi,"nom"));
                args["genre"]="code";
                args["places"]=4;
                args["regles"]=new Dico{{"combat","cooperation"},{"passif_permis",true}};
            }else{
                var voir=ViaRelais();
                voir["code"]=code;
                var fiche=await demander("fiche",voir);
                int ici, places;
                bool valide=Int32.TryParse(O.Mot(fiche,"presents"),NumberStyles.None,CultureInfo.InvariantCulture,out ici);
                valide&=Int32.TryParse(O.Mot(fiche,"places"),NumberStyles.None,CultureInfo.InvariantCulture,out places);
                var exigences=O.Valeur(fiche,"exigences") as Dico;
                Exiger(valide&&ici>=1&&ici<=places&&places>=2&&places<=4&&exigences!=null&&
                    O.Valeur(exigences,"mods") is IList&&Texte(exigences,"jeu").Length!=0&&Texte(exigences,"hnh").Length!=0,
                    "La fiche de cette partie est incomplète.","Incomplete session details.");
                Exiger(ici<places,"La partie est pleine.","The session is full.");
                var prep=await demander("exigences-preparer",new Dico{{"exigences",exigences},{"profil",profil}});
                profil=Texte(prep,"profil");
                Exiger(profil.Length>0&&Compatible(O.Valeur(prep,"a_faire")),
                    "Le profil n’est pas prêt. Consulte Plus d’options → Rejoindre pour voir les éléments manquants.",
                    "The profile is not ready. Open More options → Join to see what’s missing.");
                var controle=await demander("exigences-comparer",new Dico{{"exigences",exigences},{"profil",profil}});
                Exiger(Compatible(controle),"Le profil préparé ne correspond pas à la partie. Vérifie-le dans Plus d’options.",
                    "The prepared profile does not match the session. Check it in More options.");
                args["exigences"]=exigences;
                args["code"]=code;
            }
            args["profil"]=profil;
            return Texte(await demander(hote?"ordre-creer":"ordre-rejoindre",args),"ordre");
        }
    }

    sealed partial class VuePrincipale {
        bool optionsRapides;
        string entreeRapide="", etapeRapide="";
        Button ActionRapide(bool hote,bool libre){
            string titre=hote?L("Créer une partie","Create a session"):L("Rejoindre","Join");
            string accordClic=L("J’accepte le relais. Il voit mon adresse IP. Les autres joueurs ne la voient pas.",
                                "I agree to use the relay. It sees my IP address. Other players cannot see it.");
            var b=Briques.Tuile(hote?"rapide-creer":"rapide-rejoindre",hote?Icones.Jouer:Icones.Droite,
                titre,accordClic,()=>PartirRapide(hote),libre);
            b.MinHeight=112;
            b.VerticalContentAlignment=VerticalAlignment.Center;
            b.ToolTip=OnlineRapide.Relais;
            AutomationProperties.SetName(b,titre+" · "+accordClic);
            return b;
        }
        static FrameworkElement AvisModsOnline(){
            return Ui.Note(L("Seul l’hôte autorisé peut utiliser ses mods personnels. Tout le monde peut personnaliser son apparence en jeu.",
                             "Only the authorized host can use personal mods. All players can customize their appearance in game."));
        }
        FrameworkElement AccueilRapide(){
            var p=PageEnLigne("HNH Online","R8 PC    /    Series "+OnlineXS.Serie+"    /    "+Appli.VersionTexte);
            if(CodeSession.Hote)p.Children.Add(CarteCodeSession());
            if(E.JeuLance){
                if(CodeSession.Hote)p.Children.Add(AmisAInviter());
                p.Children.Add(CartePartageOnline());
                return p;
            }
            var profil=ProfilAuto(false);
            if(!DisponibleAuto)p.Children.Add(profil);
            else p.Children.Add(Ui.Carte(ReglageGenerationOnline(!VerrouVersion&&!onlineOccupe)));
            if(acceptee115!=null){
                var actions=Ui.Rangee();
                if(reglerInvitation115)
                    actions.Children.Add(B("rejoindre-apres-reglages",L("Rejoindre avec mes réglages","Join with my settings"),()=>{
                        if(acceptee115!=null&&DisponibleAuto&&!onlineOccupe&&!VerrouVersion){
                            reglerInvitation115=false;
                            TourSocial();
                        }
                    },"Principal",DisponibleAuto&&!onlineOccupe&&!VerrouVersion));
                actions.Children.Add(B("annuler-invitation",L("Annuler","Cancel"),()=>{acceptee115=null;entreeRapide="";Rafraichir();}));
                p.Children.Add(Ui.Carte(Ui.Section(L("Invitation acceptée","Invitation accepted")),
                    Ui.Note(reglerInvitation115?L("Vérifie ton mode d’image avant de rejoindre.","Check your graphics settings before joining."):
                        L("Après la préparation de ton profil, le launcher rejoindra la partie.","The launcher will join once your profile is ready.")),actions));
            }
            bool libre=acceptee115==null&&DisponibleAuto&&!onlineOccupe&&O.Outil.Present&&O.Allume&&!VerrouVersion;
            var entrer=ActionRapide(false,libre&&entreeRapide.Trim().Length>0);
            string label=L("Code de ton ami","Your friend’s code");
            var champ=Champ("rapide-code",label,entreeRapide,2048,v=>{
                entreeRapide=v;
                entrer.IsEnabled=libre&&v.Trim().Length>0;
            });
            champ.IsEnabled=acceptee115==null&&!onlineOccupe;
            champ.KeyDown+=(s,e)=>{if(e.Key==Key.Enter&&entrer.IsEnabled){e.Handled=true;PartirRapide(false);}};
            var passation=new CheckBox{IsChecked=OnlineXS.Passation,IsEnabled=!onlineOccupe,
                Content=Ui.Txt(L("Transmettre ou reprendre le salon au départ de l’hôte","Hand over or take over when the host leaves"))};
            AutomationProperties.SetAutomationId(passation,"online-passation");
            passation.Click+=(sender,args)=>{
                try{OnlineXS.Passation=passation.IsChecked==true;}
                catch(Exception){passation.IsChecked=OnlineXS.Passation;
                    MessageBox.Show(L("Impossible d’enregistrer ce choix.","Could not save this choice."));}
            };
            p.Children.Add(passation.Marge(0,5,0,3));
            var tenues=new CheckBox{IsChecked=OnlineXS.TenuesDistantes,IsEnabled=!onlineOccupe,
                Content=Ui.Txt(L("Afficher les tenues des autres joueurs","Show other players’ outfits"))};
            AutomationProperties.SetAutomationId(tenues,"online-tenues");
            tenues.Click+=(sender,args)=>{
                try{OnlineXS.TenuesDistantes=tenues.IsChecked==true;}
                catch(Exception){tenues.IsChecked=OnlineXS.TenuesDistantes;
                    MessageBox.Show(L("Impossible d’enregistrer ce choix.","Could not save this choice."));}
            };
            p.Children.Add(tenues.Marge(0,1,0,5));
            var passants=new CheckBox{IsChecked=OnlineXS.PassantsProches,IsEnabled=!onlineOccupe,
                Content=Ui.Txt(L("Comparer les passants proches avec l’hôte  ·  Diagnostic à activer des deux côtés","Compare nearby pedestrians with the host  ·  Enable on both PCs for diagnostics"))};
            AutomationProperties.SetAutomationId(passants,"online-passants");
            passants.Click+=(sender,args)=>{
                try{OnlineXS.PassantsProches=passants.IsChecked==true;}
                catch(Exception){passants.IsChecked=OnlineXS.PassantsProches;
                    MessageBox.Show(L("Impossible d’enregistrer ce choix.","Could not save this choice."));}
            };
            p.Children.Add(passants.Marge(0,1,0,5));
            p.Children.Add(Ui.Note(L("Hôte, choisis F4 → Quitter et laisse le jeu ouvert quelques secondes. Le nouveau code apparaît chez ton ami.",
                                   "Host, choose F4 → Leave and keep the game open for a few seconds. Your friend receives the new code.")));
            p.Children.Add(AvisModsOnline());
            p.Children.Add(Briques.Grille(318,2,
                Ui.Carte(Ui.Section(L("Chez toi   ·   4 places","Host   ·   4 players")),
                    Ui.Note(L("Le code donne accès à ton salon tant que tu héberges. Garde-le privé.",
                              "Reuse your code while you host. Share privately.")).Marge(0,0,0,10),
                    ActionRapide(true,libre)),
                Ui.Carte(Ui.Section(label),Ui.Saisie(champ),entrer)));
            if(dernierSalon1156!=""&&acceptee115==null)
                p.Children.Add(Ui.Rangee(B("online-revenir",L("Rejoindre à nouveau","Rejoin session"),RevenirSalon1156,"Principal",libre),
                    B("online-oublier",L("Oublier le code","Forget code"),()=>{OublierSalon1156();entreeRapide="";Rafraichir();},null,!onlineOccupe)).Marge(0,0,0,7));
            if(etapeRapide.Length>0)p.Children.Add(Ui.Puce("Doux",etapeRapide).Marge(0,0,0,10));
            p.Children.Add(Ui.Note(ProgressionEnLigne));
            p.Children.Add(Ui.Rangee(B("perso-direct",L("Mon pseudo","My nickname"),()=>Aller(PagePersoNo),null,!onlineOccupe),
                B("amis-direct",L("Mes amis","My friends"),()=>Aller(PageAmisNo),null,!onlineOccupe),
                B("bilan-online",L("Bilan de partie","Session report"),RapportOnline1152.Ouvrir,null,RapportOnline1152.Dernier!=null),
                B("incident-online",L("Dernier incident","Last incident"),RapportOnline1152.OuvrirIncident,null,RapportOnline1152.DernierIncident!=null)).Marge(0,6,0,4));
            p.Children.Add(Ui.Note(L("G pour monter. Portière bloquée ? À pied, près de la voiture arrêtée, Maj + G demande une place passager sans animation. À bord, Maj + G change de siège et G reprend le volant libre. F4 pour les pseudos. Les voitures proches peuvent se traverser.","G to enter. If the door sticks, stand beside the stopped car and press Shift + G to request a passenger seat without animation. Inside, Shift + G changes seats and G takes a free wheel. F4 for names. Nearby player vehicles may pass through each other.")));
            p.Children.Add(AccordsInvitations());
            p.Children.Add(Ui.Rangee(B("online-options",optionsRapides?L("Masquer les options","Hide options"):L("Plus d’options","More options"),
                ()=>{optionsRapides=!optionsRapides;Rafraichir();},null,!onlineOccupe),
                B("retour-solo",L("Revenir au solo","Back to solo"),()=>Aller(0),null,!onlineOccupe)).Marge(0,2,0,12));
            if(optionsRapides){
                p.Children.Add(DiagnosticOnline());
                OptionsEnLigne(p);
                p.Children.Add(B("online-actualiser",L("Actualiser","Refresh"),()=>{Oublier();Rafraichir();},null,!onlineOccupe).Marge(0,0,0,12));
            }
            if(DisponibleAuto)p.Children.Add(profil);
            p.Children.Add(CartePartageOnline());
            return p;
        }

        async void PartirRapide(bool hote){
            if(Page!=PageOnlineNo||onlineOccupe||!DisponibleAuto||!O.Allume||VerrouVersion||!O.Outil.Present)return;
            string demande=entreeRapide;
            try{
                if(!await JeuEnLignePret())return;
                var outil=O.Outil;
                int tour=onlineTour;
                Action garder=()=>{
                    if(Page!=PageOnlineNo||tour!=onlineTour||!O.Allume||!DisponibleAuto||VerrouVersion||
                       (!hote&&demande!=entreeRapide)||serieAttendue!=OnlineXS.Serie||jeuAttendu!=OnlineXS.Jeu)
                        throw new OperationCanceledException();
                };
                string ordre;
                onlineOccupe=true;
                try{
                    ordre=await OnlineRapide.Preparer(hote,demande,async (cmd,args)=>{
                        garder();
                        etapeRapide=cmd=="fiche"?L("Connexion à l’hôte…","Contacting the host…"):
                            cmd.StartsWith("ordre-",StringComparison.Ordinal)?L("Ouverture de la partie…","Opening the session…"):
                            L("Vérification du profil…","Checking your profile…");
                        Rafraichir();
                        var r=outil.Immediat?outil.Appeler(cmd,args):await Task.Run(()=>outil.Appeler(cmd,args));
                        garder();
                        if(r==null||!r.Ok)throw new IOException(r!=null&&r.Texte.Length>0?r.Texte:
                            L("HNH Online ne répond pas.","HNH Online did not respond."));
                        return r.R;
                    });
                    garder();
                }finally{
                    onlineOccupe=false;
                    etapeRapide="";
                    Oublier();
                }
                if(!hote){
                    if(dernierSalon1156!=demande){dernierSalon1156=demande;amiSalon1156="";}
                    entreeRapide="";
                }else OublierSalon1156();
                await LancerEnLigne(ordre,hote);
            }catch(OperationCanceledException){Dire(L("Demande annulée. Reviens sur HNH Online pour recommencer.","Request cancelled. Return to HNH Online to start again."),"Alerte");}
            catch(Exception e){Dire("HNH Online   ·   "+e.Message,"Alerte");}
            finally{Rafraichir();}
        }
    }
}
