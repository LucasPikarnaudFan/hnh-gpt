// SPDX-License-Identifier: GPL-3.0-or-later
//! La porte : la fiche, qui entre, qui n'entre pas, qui revient, qui est dehors pour de bon.
mod commun;
use commun::*;
use hnh_contrat::*;
use hnh_session::{Session, Sortie};

#[test]
fn la_fiche_se_voit_sans_entrer() {
    let mut m = Monde::seul();
    let ms = m.ms;
    assert!(m.s(0).recevoir(jid(1), Paquet::Fiche(None), ms).is_empty(), "personne n'est relie : rien n'est lu");
    m.s(0).relie(jid(1), ms);
    let l = m.s(0).recevoir(jid(1), Paquet::Fiche(None), ms);
    let [Sortie::Envoyer { vers, paquet: Paquet::Fiche(Some(f)) }] = &l[..] else { panic!("{l:?}") };
    assert_eq!((*vers, f.hote.as_str(), f.presents, f.places, f.exigences.mods.len()), (jid(1), "Joueur0", 1, 4, 1), "le mod que l'hote est seul a avoir ne se dit pas a la porte");
    assert_eq!((m.demandes(0), m.s(0).participants().len()), (0, 1));
    // Decision du chef : un membre de la campagne voit tout avant d'entrer.
    m.s(0).inscrire([jid(2)].into());
    m.s(0).relie(jid(2), ms);
    let l = m.s(0).recevoir(jid(2), Paquet::Fiche(None), ms);
    let [Sortie::Envoyer { paquet: Paquet::Fiche(Some(f)), .. }] = &l[..] else { panic!("{l:?}") };
    assert_eq!(f.exigences.mods.len(), 2);
}

#[test]
fn personne_n_entre_sans_role() {
    let mut m = Monde::seul();
    m.arriver(1, false);
    m.vider();
    let ms = m.ms;
    let l = m.s(0).repondre_a(jid(1), true, Role::Inconnu, ms);
    m.faire(0, l);
    m.vider();
    assert_eq!(m.s(0).participants().iter().find(|p| p.id == jid(1)).unwrap().role, Role::Invite);
}

#[test]
fn l_hote_dit_oui_ou_non_et_un_refus_tient_une_minute() {
    let mut m = Monde::seul();
    m.arriver(1, false);
    m.vider();
    assert_eq!((m.demandes(0), m.annonces(1, "entree.attente").len(), m.s(1).participants().len()), (1, 1, 0));
    let ms = m.ms;
    let l = m.s(0).repondre_a(jid(1), false, Role::Membre, ms);
    m.faire(0, l);
    m.vider();
    assert_eq!(m.annonces(1, "entree.refusee"), ["L'hôte n'a pas accepté."]);
    assert!(!m.relies(0, 1) && m.s(1).battre(ms).is_empty());
    m.arriver(1, false);
    m.vider();
    assert_eq!((m.demandes(0), m.annonces(1, "entree.refusee").len()), (1, 2), "refuse sans deranger l'hote");
    m.avancer(61_000);
    m.accepter = Some(Role::Invite);
    m.arriver(1, false);
    m.vider();
    assert_eq!((m.demandes(0), m.s(0).participants()[1].role), (2, Role::Invite));
    m.d_accord(&[0, 1]);
}

#[test]
fn un_oui_a_qui_ne_frappe_pas_ou_plus_ne_fait_rien() {
    let mut m = Monde::seul();
    let ms = m.ms;
    assert!(m.s(0).repondre_a(jid(1), true, Role::Membre, ms).is_empty());
    m.arriver(1, false);
    m.vider();
    m.couper(0, 1);
    assert!(m.s(0).repondre_a(jid(1), true, Role::Membre, ms).is_empty(), "il est parti avant la reponse");
    assert_eq!(m.s(0).participants().len(), 1);
}

#[test]
fn ce_qui_manque_ferme_la_porte_et_se_dit() {
    type Changer = fn(&mut Entree);
    let cas: [(Changer, &str); 5] = [
        (|e| e.protocole += 1, "protocole"),
        (|e| e.jeu = "0.9".into(), "jeu.version"),
        (|e| e.mods.clear(), "mods.differents"),
        (|e| e.mods[0].empreinte = Empreinte([0; 32]), "mods.differents"),
        (|e| e.mods[0].version = Version(1, 1, 0), "mods.differents"),
    ];
    for (changer, code) in cas {
        let mut m = Monde::seul();
        m.accepter = Some(Role::Membre);
        let mut e = entree(1);
        changer(&mut e);
        m.arriver_chez(1, 0, e, false);
        m.vider();
        assert_eq!((m.annonces(1, code).len(), m.demandes(0), m.s(0).participants().len()), (1, 0, 1), "{code}");
        assert!(!m.relies(0, 1));
    }
    let mut m = Monde::seul();
    m.accepter = Some(Role::Membre);
    let mut e = entree(1);
    e.mods.truncate(1);
    m.arriver_chez(1, 0, e, false);
    m.vider();
    m.d_accord(&[0, 1]);
}

#[test]
fn un_nom_faux_ou_sa_propre_partie_n_ouvrent_rien() {
    let faux = Entree { nom: "\u{202e}".into(), ..entree(1) };
    let (mut s, l) = Session::rejoindre(jid(1), faux, jid(0), registre(false, false), 0);
    assert!(matches!(&l[..], [Sortie::Annonce { code, .. }] if code == "nom.faux") && s.relie(jid(0), 0).is_empty());
    let (_, l) = Session::rejoindre(jid(1), entree(1), jid(1), registre(false, false), 0);
    assert!(matches!(&l[..], [Sortie::Annonce { code, .. }] if code == "hote.moi"));
    assert!(Session::heberger(jid(0), "", fiche(4), registre(false, false), 0).is_err());
    assert!(Session::heberger(jid(0), "A", fiche(0), registre(false, false), 0).is_err());
    let mut f = fiche(4);
    f.exigences.protocole = 1;
    assert!(Session::heberger(jid(0), "A", f, registre(false, false), 0).is_err());
}

#[test]
fn une_partie_pleine_le_reste() {
    let mut m = Monde::neuf(4);
    m.arriver(4, false);
    m.vider();
    assert_eq!((m.annonces(4, "partie.pleine").len(), m.s(0).participants().len()), (1, 4));
    m.couper(0, 2);
    m.arriver(4, false);
    m.vider();
    assert_eq!(m.annonces(4, "partie.pleine").len(), 2, "la place du 2 lui est gardee");
}

#[test]
fn un_joueur_coupe_retrouve_sa_place_quinze_secondes_puis_refrappe() {
    let mut m = Monde::neuf(3);
    let place = |m: &mut Monde, i: usize| m.s(0).participants().iter().find(|p| p.id == jid(i)).map(|p| (p.place, p.present));
    assert_eq!((place(&mut m, 1), place(&mut m, 2)), (Some((1, true)), Some((2, true))));
    m.isoler(1);
    m.prendre(0, 1);
    m.avancer(14_000);
    assert_eq!(place(&mut m, 1), Some((1, false)));
    assert_eq!(m.annonces(2, "joueur.coupe").len(), 1);
    m.tout_relier();
    m.avancer(1000);
    assert_eq!((place(&mut m, 1), m.demandes(0)), (Some((1, true)), 2), "sans redemander");
    m.d_accord(&[0, 1, 2]);
    m.isoler(1);
    m.avancer(16_000);
    assert_eq!(place(&mut m, 1), None);
    m.tout_relier();
    m.avancer(1000);
    assert_eq!((place(&mut m, 1), m.demandes(0)), (Some((1, true)), 3), "il a refrappe");
    m.d_accord(&[0, 1, 2]);
}

#[test]
fn exclu_pour_toute_la_session() {
    let mut m = Monde::neuf(3);
    let ms = m.ms;
    let l = m.s(1).exclure(jid(2), "", ms);
    assert!(matches!(&l[..], [Sortie::Annonce { code, .. }] if code == "exclure.non"));
    let l = m.s(0).exclure(jid(1), " il\ntriche ", ms);
    m.faire(0, l);
    m.vider();
    assert_eq!(m.annonces(1, "exclu"), ["L'hôte t'a exclu : il triche"]);
    assert_eq!((m.s(0).participants().len(), m.s(2).participants().len()), (2, 2));
    m.avancer(120_000);
    m.arriver(1, false);
    m.vider();
    assert_eq!((m.annonces(1, "exclu").len(), m.demandes(0)), (2, 2));
    let l = m.s(0).exclure(jid(3), "", ms);
    m.faire(0, l);
    m.arriver(3, false);
    m.vider();
    assert_eq!((m.annonces(3, "exclu").len(), m.demandes(0)), (1, 2), "exclu avant meme d'etre venu");
}

#[test]
fn partir_rend_sa_place_tout_de_suite() {
    let mut m = Monde::neuf(3);
    let ms = m.ms;
    let l = m.s(1).quitter(ms);
    m.faire(1, l);
    m.vider();
    assert_eq!((m.s(0).participants().len(), m.annonces(2, "joueur.parti").len()), (2, 1));
    assert!(m.s(1).quitter(ms).is_empty() && m.s(1).battre(ms).is_empty());
    let (_, l) = m.s(1).demander("objets", serde_json::json!({}), ms);
    assert!(matches!(&l[..], [Sortie::Reponse(Reponse::Refuse { refus, .. })] if refus.code == "session.finie"));
}

#[test]
fn trop_de_monde_ou_trop_de_messages_a_la_porte() {
    let mut m = Monde::seul();
    for i in 1..=9 { m.arriver_chez(i, 0, entree(i), false); }
    m.vider();
    assert_eq!((m.demandes(0), m.annonces(9, "porte.encombree").len()), (8, 1));
    m.avancer(121_000);
    assert_eq!(m.annonces(1, "entree.sans_reponse").len(), 1);
    let mut m = Monde::seul();
    let ms = m.ms;
    m.s(0).relie(jid(1), ms);
    let l: Vec<_> = (0..30).flat_map(|_| m.s(0).recevoir(jid(1), Paquet::Fiche(None), ms)).collect();
    assert_eq!(l.iter().filter(|x| matches!(x, Sortie::Envoyer { paquet: Paquet::Fiche(_), .. })).count(), 20);
    assert_eq!(l.iter().filter(|x| matches!(x, Sortie::Fermer { refus, .. } if refus.code == "messages.trop")).count(), 1);
}
