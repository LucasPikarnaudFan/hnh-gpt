// SPDX-License-Identifier: GPL-3.0-or-later
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using O = Hnh.Online;
using Dico = System.Collections.Generic.Dictionary<string, object>;

namespace Hnh {
    // « Mon pseudo », « Amis », « Mods et profils » de HNH Online.
    sealed partial class VuePrincipale {
        // ---------- Identité sociale ----------

        string monNom;
        string identitePseudo;
        FrameworkElement PagePersonnage(){
            var p=PageEnLigne(L("Mon pseudo","My name"),L("Le nom que voient tes amis en ligne.","The name your friends see online."));
            if(!O.Outil.Present)return p;
            var moi=Lu("moi");if(!Arrivee(p,moi))return p;
            string id=O.Mot(moi.R,"id"),actuel=O.Mot(moi.R,"nom");
            Designer1151.Activer(id);
            if(String.IsNullOrEmpty(id)){p.Children.Add(Ui.Puce("Alerte",L("Profil indisponible.","Profile unavailable.")));return p;}
            if(identitePseudo!=id||monNom==null){identitePseudo=id;monNom=actuel;}
            bool libre=!onlineOccupe&&!E.JeuLance;
            Func<string,bool> valide=n=>libre&&!String.IsNullOrWhiteSpace(n)&&n.Trim()!=actuel;
            var sauver=B("moi-nommer",L("Enregistrer","Save"),()=>EnregistrerPseudo(id,actuel),"Principal",valide(monNom));
            var nom=Champ("moi-nom",L("Pseudo","Name"),monNom,NomMax,v=>{monNom=v;sauver.IsEnabled=valide(v);});
            nom.IsEnabled=libre;
            nom.KeyDown+=(s,e)=>{if(e.Key==System.Windows.Input.Key.Enter&&sauver.IsEnabled){e.Handled=true;EnregistrerPseudo(id,actuel);}};
            p.Children.Add(Ui.Carte(Nomme(L("Pseudo","Name"),nom,sauver),
                Ui.Note(L("Tu personnalises ton personnage directement en jeu.","Customise your character in the game.")).Marge(0,10,0,0)));
            p.Children.Add(Ui.Carte(Nomme(L("Identifiant à partager avec un ami","ID to share with a friend"),Identifiant(id),Copie("mon-id-copier",id))));
            return p;
        }
        static TextBox Identifiant(string id){
            var t=Champ("mon-id",L("Ton identifiant","Your ID"),id,200,null);
            t.IsReadOnly=true;
            return t;
        }
        Button Copie(string id,string texte){
            return B(id,L("Copier","Copy"),()=>{
                try{Clipboard.SetText(texte);Dire(L("Copié.","Copied."),"Bon");}
                catch(System.Runtime.InteropServices.ExternalException){Dire(L("Windows n’a pas voulu copier. Réessaie.","Windows did not copy it. Try again."),"Alerte");}
            },null,texte.Length>0);
        }

        // ---------- Amis ----------

        string amiId="", amiNom="";

        FrameworkElement PageAmis(){
            var p=PageEnLigne(L("Amis","Friends"),L("La liste reste sur ce PC. Une personne bloquée ne peut plus entrer chez toi.","The list stays on this PC. A blocked person can no longer join you."));
            if(!O.Outil.Present)return p;
            p.Children.Add(Ui.Carte(Ui.Section(L("Ajouter","Add")),
                Nomme(L("Son identifiant","Their ID"),Champ("ami-id",L("Identifiant de l’ami","Friend ID"),amiId,200,v=>amiId=v)),
                Nomme(L("Le nom que tu lui donnes","The name you give them"),Champ("ami-nom",L("Nom de l’ami","Friend name"),amiNom,NomMax,v=>amiNom=v)),
                Ui.Rangee(B("ami-ajouter",L("Ajouter","Add"),()=>{
                    string i=amiId.Trim(),n=amiNom.Trim();if(i.Length==0||n.Length==0){Dire(L("Il faut l’identifiant et un nom.","An ID and a name are needed."),"Alerte");return;}
                    amiId=amiNom="";AjouterAmi(i,n);
                },"Principal",!onlineOccupe),B("bloquer-id",L("Bloquer cet identifiant","Block this ID"),()=>{
                    string i=amiId.Trim();if(i.Length==0)return;
                    amiId=amiNom="";Puis("bloquer",new Dico{{"id",i}},L("Bloqué.","Blocked."));
                },"Danger",!onlineOccupe)),
                Ui.Note(accord115?L("Il doit t’ajouter aussi : ensuite, un clic suffit pour vous inviter.","They need to add you too: after that, one click is enough to invite each other."):
                    L("Il doit t’ajouter aussi : ensuite, un clic suffit pour vous inviter. En ajoutant un ami, j’accepte de recevoir les invitations de mes amis par le relais, qui voit mon adresse IP. Mes amis ne la voient pas.",
                      "They need to add you too: after that, one click is enough to invite each other. By adding a friend, I agree to receive my friends’ invitations through the relay, which sees my IP address. My friends do not see it.")).Marge(0,10,0,0)));
            var r=Lu("amis");
            if(!Arrivee(p,r))return p;
            var tous=r.R is Dico?O.Liste(r.R,"amis"):O.Liste(r.R);
            var bloques=O.Liste(r.R,"bloques").Concat(tous.Where(x=>O.Oui(x,"bloque"))).ToList();
            var amis=tous.Where(x=>!O.Oui(x,"bloque")).ToList();
            var liste=Ui.Carte(Ui.Section(L("Tes amis","Your friends")));
            var pile=(Panel)liste.Child;
            if(amis.Count==0)pile.Children.Add(Ui.Note(L("Personne pour l’instant.","Nobody yet.")));
            foreach(var a in amis){
                // (Le repere vient de son identifiant : il distingue deux joueurs du meme nom.)
                string id=Id(a),nom=O.Mot(a,"nom");
                pile.Children.Add(Briques.LigneReglage(nom.Length>0?nom:id,Repere(a),Ui.Rangee(
                    B("retirer-"+id,L("Retirer","Remove"),()=>Puis("ami-retirer",new Dico{{"id",id}}),null,!onlineOccupe),
                    B("bloquer-"+id,L("Bloquer","Block"),()=>Puis("bloquer",new Dico{{"id",id}},L("Bloqué.","Blocked.")),"Danger",!onlineOccupe))).Marge(0,4,0,4));
            }
            p.Children.Add(liste);
            if(bloques.Count>0){
                var carte=Ui.Carte(Ui.Section(L("Bloqués","Blocked")));
                foreach(var b in bloques){
                    string id=Id(b),nom=OnlineRefus.Phrase(O.Mot(b,"nom"));
                    ((Panel)carte.Child).Children.Add(Briques.LigneReglage(nom.Length>0?nom:id,Repere(b),
                        B("debloquer-"+id,L("Débloquer","Unblock"),()=>Puis("debloquer",new Dico{{"id",id}}),null,!onlineOccupe)).Marge(0,4,0,4));
                }
                p.Children.Add(carte);
            }
            return p;
        }

        // Ajouter un ami, c'est aussi accepter les invitations : c'est écrit sous le bouton. L'interrupteur du Club les coupe quand on veut.
        async void AjouterAmi(string id,string nom){
            var r=await Faire("ami-ajouter",new Dico{{"id",id},{"nom",nom}});
            if(r==null||!r.Ok)return;
            try{if(!accord115)AutoriserInvitations();}catch(Exception){}
            Rafraichir();
            Dire(L("Ami ajouté.","Friend added."),"Bon");
        }

        static string Repere(object joueur){var r=O.Mot(joueur,"repere");return r.Length==0?null:L("Repère : ","Tag: ")+r;}

        // ---------- Mods et profils ----------

        string profilVu="", profilNeuf="", profilTexte="", profilExporte="", profilAutre="";
        bool verifier;

        FrameworkElement PageProfils(){
            var p=PageEnLigne(L("Mods et profils","Mods and profiles"),L("Les mods de HNH Online, à part de ceux du solo.","HNH Online mods, separate from the solo ones."));
            if(!O.Outil.Present)return p;
            var r=Lu("profils");
            if(!Arrivee(p,r))return p;
            var profils=O.Liste(r.R);
            if(profils.All(x=>O.Mot(x,"nom")!=profilVu)){profilVu=Actif(profils);verifier=false;profilExporte="";profilAutre="";}
            var vu=profils.FirstOrDefault(x=>O.Mot(x,"nom")==profilVu);
            bool sans=vu!=null&&O.Oui(vu,"sans_mods"), libre=!onlineOccupe;
            var choix=Ui.Carte(Ui.Section(L("Profils","Profiles")),ChoixProfil("profil-vu",profilVu,n=>{profilVu=n;verifier=false;profilExporte="";profilAutre="";Rafraichir();}));
            var pile=(Panel)choix.Child;
            if(vu!=null){
                foreach(var x in O.Liste(vu,"problemes"))Probleme(pile,x);
                bool aRefaire_=O.Oui(vu,"actif")&&O.Valeur(vu,"a_jour")!=null&&!O.Oui(vu,"a_jour");
                if(aRefaire_)pile.Children.Add(Ui.Puce("Alerte",L("Changé depuis son activation : active-le de nouveau.","Changed since it was activated: activate it again.")).Marge(0,6,0,0));
                pile.Children.Add(Ui.Rangee(
                    B("profil-activer",O.Oui(vu,"actif")&&!aRefaire_?L("Activé","Active"):L("Activer","Activate"),()=>Puis("profil-activer",new Dico{{"nom",profilVu}},L("Profil activé.","Profile activated.")),"Principal",libre&&(!O.Oui(vu,"actif")||aRefaire_)),
                    B("profil-precedent",L("Revenir au profil précédent","Back to previous profile"),()=>{profilVu="";Puis("profil-precedent",null,L("Profil précédent remis.","Previous profile restored."));},null,libre),
                    B("mod-verifier",L("Vérifier","Check"),()=>{verifier=true;Oublier();Rafraichir();},null,libre),
                    B("profil-exporter",L("Exporter","Export"),async()=>{
                        var reponse=await Faire("profil-exporter",new Dico{{"nom",profilVu}});
                        if(reponse!=null&&reponse.Ok){var t=O.Valeur(reponse.R,"texte") as string;profilExporte=t==null?"":t.Length>200000?"":t;Rafraichir();}
                    },null,libre),
                    B("profil-supprimer",L("Supprimer","Delete"),async()=>{
                        var nom=profilVu;
                        if(!await Demander(L("Supprimer ce profil ?","Delete this profile?"),nom+"\n\n"+L("Les mods restent dans la bibliothèque.","The mods stay in the library."),
                            L("Supprimer","Delete"),L("Annuler","Cancel"),true))return;
                        Puis("profil-supprimer",new Dico{{"nom",nom}},L("Profil supprimé.","Profile deleted."));
                    },"Danger",libre&&!sans)).Marge(0,10,0,0));
                if(profilExporte.Length>0){
                    var t=Champ("profil-export",L("Profil exporté","Exported profile"),profilExporte,0,null);
                    t.IsReadOnly=true;t.TextWrapping=TextWrapping.Wrap;t.MaxHeight=110;t.VerticalScrollBarVisibility=ScrollBarVisibility.Auto;
                    pile.Children.Add(Ui.Note(L("Copie ce texte et donne-le à ton ami. Il ne contient aucun fichier de mod.","Copy this text and give it to your friend. It contains no mod file.")).Marge(0,8,0,4));
                    pile.Children.Add(t);
                    pile.Children.Add(Ui.Rangee(Copie("profil-export-copier",profilExporte)).Marge(0,8,0,0));
                }
                pile.Children.Add(Nomme(L("Nouveau nom","New name"),Champ("profil-nom",L("Nom du profil","Profile name"),profilNeuf,40,v=>profilNeuf=v),
                    B("profil-creer",L("Créer","Create"),()=>NommerProfil("profil-creer",new Dico(),"nom"),null,libre),
                    B("profil-dupliquer",L("Dupliquer","Duplicate"),()=>NommerProfil("profil-creer",new Dico{{"depuis",profilVu}},"nom"),null,libre),
                    B("profil-renommer",L("Renommer","Rename"),()=>NommerProfil("profil-renommer",new Dico{{"nom",profilVu}},"neuf"),null,libre&&!sans)).Marge(0,8,0,0));
            }
            p.Children.Add(choix);
            if(verifier&&vu!=null){
                var v=Lu("mod-verifier",new Dico{{"profil",profilVu}});
                var carte=Ui.Carte(Ui.Section(L("Vérification","Check")));
                var lieu=(Panel)carte.Child;
                if(Arrivee(lieu,v)){
                    var constats=O.Liste(v.R);
                    if(constats.Count==0)lieu.Children.Add(Ui.Puce("Bon",L("Aucun conflit, rien ne manque.","No conflict, nothing missing.")));
                    foreach(var x in constats)Probleme(lieu,x);
                }
                p.Children.Add(carte);
            }
            if(vu!=null)p.Children.Add(CarteModsProfil(vu,sans,libre));
            p.Children.Add(CarteImporter(libre));
            if(vu!=null&&profils.Count>1)p.Children.Add(CarteComparer(profils));
            return p;
        }
        static void Probleme(Panel ou,object x){
            var solo=O.Mot(x,"gravite")=="solo_seulement";
            ou.Children.Add(Ui.Puce(solo?"Alerte":"Mauvais",OnlineRefus.Phrase(O.Mot(x,"texte"))+(solo?L("  (en solo seulement)","  (solo only)"):"")).Marge(0,6,0,0));
            if(O.Mot(x,"quoi_faire").Length>0)ou.Children.Add(Ui.Note(OnlineRefus.Phrase(O.Mot(x,"quoi_faire"))).Marge(28,-4,0,6));
        }
        // Allumer un mod. Un programme (.asi) peut tout faire : il faut un oui, et il ne va pas en ligne.
        async void Allumer(string id,string nom,bool programme,string empreinte,bool actif){
            var d=new Dico{{"profil",profilVu},{"id",id},{"actif",actif}};
            if(empreinte.Length>0)d["empreinte"]=empreinte;
            if(actif&&programme){
                if(!await Demander(L("Allumer un programme ?","Turn on a program?"),nom+"\n\n"+L("C’est un programme : il peut tout faire sur ce PC. N’allume que ce que tu connais. En solo seulement.","This is a program: it can do anything on this PC. Only turn on what you know. Solo only."),
                    L("Allumer","Turn on"),L("Annuler","Cancel"),true)){Rafraichir();return;}
                d["confirme"]=true;
            }
            Puis("mod-regler",d);
        }
        void NommerProfil(string commande,Dico args,string cle){
            var n=profilNeuf.Trim();
            if(n.Length==0){Dire(L("Écris d’abord un nom.","Type a name first."),"Alerte");return;}
            args[cle]=n;profilNeuf="";profilVu="";
            Puis(commande,args);
        }
        FrameworkElement CarteModsProfil(object vu,bool sans,bool libre){
            var carte=Ui.Carte(Ui.Section(L("Mods de ce profil","Mods in this profile")));
            var pile=(Panel)carte.Child;
            if(sans){pile.Children.Add(Ui.Note(L("Ce profil reste sans mods.","This profile stays without mods.")));return carte;}
            var mods=O.Liste(vu,"mods");
            for(int i=0;i<mods.Count;i++){
                var m=mods[i];int rang=i;
                string id=O.Mot(m,"id"),role=O.Mot(m,"role");
                var allume=new CheckBox{IsChecked=O.Oui(m,"actif"),IsEnabled=libre,
                    Content=Ui.Pile(Ui.Txt(O.Mot(m,"nom")+"  "+O.Mot(m,"version")),Ui.Note(Portee(role)+(O.Mot(m,"genre")=="greffon"?L("  ·  programme, en solo seulement","  ·  program, solo only"):"")))};
                AutomationProperties.SetAutomationId(allume,"mod-"+id);
                string nomMod=O.Mot(m,"nom");bool programme=O.Mot(m,"genre")=="greffon";
                allume.Click+=(s,e)=>Allumer(id,nomMod,programme,"",allume.IsChecked==true);
                var haut=B("monter-"+id,L("Plus tôt","Earlier"),()=>Puis("mod-regler",new Dico{{"profil",profilVu},{"id",id},{"rang",rang-1}}),null,libre&&i>0);
                var bas=B("descendre-"+id,L("Plus tard","Later"),()=>Puis("mod-regler",new Dico{{"profil",profilVu},{"id",id},{"rang",rang+1}}),null,libre&&i<mods.Count-1);
                var ligne=new DeuxParts();
                ligne.Children.Add(allume);ligne.Children.Add(Ui.Rangee(haut,bas));
                pile.Children.Add(ligne.Marge(0,8,0,4));
            }
            var tous=Lu("mods");
            if(!Arrivee(pile,tous))return carte;
            var autres=O.Liste(tous.R).Where(x=>mods.All(m=>O.Mot(m,"id")!=O.Mot(x,"id"))).ToList();
            if(mods.Count==0&&autres.Count==0)pile.Children.Add(Ui.Note(L("Aucun mod. Importe une archive ci-dessous.","No mod. Import an archive below.")));
            foreach(var x in autres){
                string id=O.Mot(x,"id");
                string nomMod=O.Mot(x,"nom"),version=O.Mot(x,"version"),empreinte=O.Mot(x,"empreinte");
                bool programme=O.Mot(x,"genre")=="greffon", horsLigne=O.Valeur(x,"en_ligne")!=null&&!O.Oui(x,"en_ligne");
                string poids=Poids(O.Valeur(x,"octets")),detail=Portee(O.Mot(x,"role"))+(poids.Length>0?"  ·  "+poids:"")+(horsLigne?L("  ·  en solo seulement","  ·  solo only"):"")+
                    (O.Mot(x,"description").Length>0?"\n"+O.Court(O.Mot(x,"description"),200):"")+(O.Mot(x,"provenance").Length>0?"\n"+L("Source : ","Source: ")+O.Court(O.Mot(x,"provenance"),200):"");
                pile.Children.Add(Briques.LigneReglage(nomMod+"  "+version,detail,
                    B("ajouter-"+id+"-"+version,L("Ajouter","Add"),()=>Allumer(id,nomMod,programme,empreinte,true),null,libre)).Marge(0,6,0,0));
            }
            return carte;
        }
        static string Poids(object octets){
            long o;
            if(!Int64.TryParse(Convert.ToString(octets,System.Globalization.CultureInfo.InvariantCulture),out o)||o<0)return "";
            return o<1<<20?Math.Max(1,o>>10)+L(" Ko"," KB"):(o>>20)+L(" Mo"," MB");
        }
        static string Portee(string role){
            switch(role){
                case "personnel":return L("Chez toi seulement","Only for you");
                case "apparence":return L("Apparence : les autres la voient s’ils l’ont","Look: others see it if they have it");
                case "commun":return L("Obligatoire : le même chez tous","Required: the same for everyone");
                case "hote":return L("Appliqué à toute la partie","Applied to the whole session");
                case "":return L("Plus dans la bibliothèque","No longer in the library");
                default:return role;
            }
        }
        FrameworkElement CarteImporter(bool libre){
            return Ui.Carte(Ui.Section(L("Importer","Import")),
                Ui.Note(L("Choisis l’archive (.zip) d’un mod. Elle est contrôlée, puis rangée ; rien n’en est lancé.","Choose a mod archive (.zip). It is checked, then stored; nothing in it is run.")),
                Ui.Rangee(B("mod-importer",L("Importer un mod…","Import a mod…"),ImporterMod,"Principal",libre),
                    B("mod-sceller",L("Sceller mon mod (auteurs)…","Seal my mod (authors)…"),Sceller,null,libre)),
                Nomme(L("Profil reçu d’un ami","Profile from a friend"),Champ("profil-texte",L("Texte du profil","Profile text"),profilTexte,200000,v=>profilTexte=v),
                    B("profil-importer",L("Importer le profil","Import the profile"),()=>{
                        var t=profilTexte.Trim();if(t.Length==0)return;
                        profilTexte="";Puis("profil-importer",new Dico{{"texte",t}},L("Profil importé.","Profile imported."));
                    },null,libre)).Marge(0,12,0,0));
        }
        // Pour qui fabrique un mod : HNH Online note dans son mod.json le poids et l'empreinte de chaque fichier.
        async void Sceller(){
            var boite=new Microsoft.Win32.OpenFileDialog{Title=L("Choisis le mod.json de ton mod","Choose your mod’s mod.json"),Filter="mod.json|mod.json",CheckFileExists=true};
            if(boite.ShowDialog()!=true)return;
            var r=await Faire("mod-sceller",new Dico{{"dossier",Path.GetDirectoryName(boite.FileName)}});
            if(r!=null&&r.Ok)Dire(L("Mod scellé.","Mod sealed."),"Bon");
        }
        async void ImporterMod(){
            if(onlineOccupe)return;
            var boite=new Microsoft.Win32.OpenFileDialog{Title=L("Choisis l’archive d’un mod","Choose a mod archive"),Filter="Mod (*.zip)|*.zip",CheckFileExists=true};
            if(boite.ShowDialog()!=true)return;
            string archive=boite.FileName,parent=O.Imports,dossier=null;
            onlineOccupe=true;
            try{
                Rafraichir();
                dossier=await Task.Run(()=>OnlineImport.Deballer(archive,parent));
            }catch(Exception e){
                if(!(e is IOException||e is InvalidDataException||e is UnauthorizedAccessException||e is NotSupportedException))throw;
                Dire(e is InvalidDataException?e.Message:L("L’archive n’a pas pu être ouverte.","The archive could not be opened."),"Alerte");
            }finally{onlineOccupe=false;}
            if(dossier==null){Rafraichir();return;}
            try{
                var reponse=await Faire("mod-importer",new Dico{{"dossier",dossier}});
                if(reponse!=null&&reponse.Ok)Dire(L("Mod importé. Ajoute-le à un profil.","Mod imported. Add it to a profile."),"Bon");
            }finally{OnlineImport.Retirer(dossier,parent);}
        }
        FrameworkElement CarteComparer(List<object> profils){
            var autres=profils.Select(x=>O.Mot(x,"nom")).Where(n=>n!=profilVu).ToList();
            var carte=Ui.Carte(Ui.Section(L("Comparer avec","Compare with")),Briques.Grille(200,4,autres.Select(n=>(UIElement)Briques.Carte("comparer-"+n,"comparer",OnlineRefus.Phrase(n),null,n==profilAutre,true,()=>{profilAutre=n;Rafraichir();})).ToArray()));
            var pile=(Panel)carte.Child;
            if(autres.Contains(profilAutre)){
                var r=Lu("profil-comparer",new Dico{{"a",profilVu},{"b",profilAutre}});
                if(Arrivee(pile,r)){
                    var lignes=O.Liste(r.R);
                    if(lignes.All(x=>O.Mot(x,"statut")=="pret"))pile.Children.Add(Ui.Puce("Bon",L("Les deux profils se valent pour une partie.","Both profiles match for a session.")).Marge(0,10,0,0));
                    foreach(var l in lignes.Where(x=>O.Mot(x,"statut")!="pret"))pile.Children.Add(Ligne(l).Marge(0,8,0,0));
                }
            }
            return carte;
        }
    }
}
