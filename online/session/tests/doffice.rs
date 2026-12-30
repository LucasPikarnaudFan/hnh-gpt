// SPDX-License-Identifier: GPL-3.0-or-later
//! Aux reglages d'office : l'hote reste l'hote tant qu'il ne passe pas la main. Un invite n'est relie qu'a son hote, comme en vrai.
mod commun;
use commun::*;
use hnh_contrat::*;

/// L'hote disparait : personne ne le remplace, chacun garde le dernier etat recu et sait ce qui ne compte pas.
#[test]
fn un_hote_mort_n_est_remplace_par_personne() {
    let mut m = Monde::en_etoile(4, Role::Membre);
    m.prendre(1, 1);
    m.avancer(1000);
    m.tuer(0);
    let ids = [m.prendre(2, 5), m.prendre(2, 6)];
    m.avancer(600_000);
    assert!(m.hotes().is_empty(), "{}", m.decrire());
    for i in 1..4 {
        assert_eq!((m.annonces(i, "hote.perdu").len(), m.annonces(i, "hote.absent").len(), m.enregistre(i, "Hôte perdu")), (1, 1, 1), "{i}");
        assert!(m.objets(i).contains(&1) && m.s(i).participants().len() == 4, "{i} garde le dernier etat");
    }
    assert!(m.annonces(2, "hote.absent")[0].contains("Tes 2 dernières demandes"));
    assert!(ids.iter().all(|id| m.reponses(2, *id).is_empty()));
}

/// L'hote etait seulement coupe : il a continue sans attendre, et on le retrouve tout seul. Qui a continue de son cote garde sa version.
#[test]
fn un_hote_coupe_retrouve_ses_invites() {
    let mut m = Monde::en_etoile(3, Role::Membre);
    m.prendre(1, 1);
    m.avancer(1000);
    m.isoler(0);
    let (attend, id) = (m.prendre(1, 2), m.prendre(0, 3));
    m.avancer(20_000);
    assert!(m.acceptee(0, id) && !m.dit(0, "pause"), "l'hote n'attend personne");
    m.a_part = true;
    m.ceder(2, Some(2));
    assert!(m.dit(2, "releve.a_part") && m.enregistre(2, "Reprise à part") == 1);
    m.prendre(2, 4);
    m.tout_relier();
    m.avancer(10_000);
    assert_eq!(m.hotes(), [0, 2], "{}", m.decrire());
    assert!(m.acceptee(1, attend), "sa demande attendait");
    m.d_accord(&[0, 1]);
    assert_eq!((m.objets(0).len(), m.objets(2).len()), (3, 2));
}

/// L'hote passe la main : tout suit, rien ne se perd, et seule cette suite-la prolonge sa partie.
#[test]
fn l_hote_passe_la_main() {
    for n in 2..=4 {
        let mut m = Monde::en_etoile(n, Role::Membre);
        m.prendre(n - 1, 1);
        m.avancer(1000);
        m.ceder(0, Some(1));
        let id = m.prendre(n - 1, 2);
        m.avancer(500);
        m.tout_relier();
        m.avancer(5000);
        let tous: Vec<_> = (0..n).collect();
        assert_eq!(m.hotes(), [1], "{}", m.decrire());
        m.d_accord(&tous);
        assert!(m.acceptee(n - 1, id) && m.objets(1).len() == 2);
        assert_eq!((m.enregistre(0, "Passage de relais"), m.enregistre(1, "Changement d'hôte")), (1, 1));
        for i in 0..n { assert!(!m.dit(i, "releve.perte") && !m.dit(i, "hote.absent"), "{i}"); }
        m.quitter(0);
        m.avancer(3000);
        m.d_accord(&tous[1..]);
    }
}

/// Un invite etait coupe pendant que la main passait : son ancien hote lui dit chez qui aller.
#[test]
fn un_invite_coupe_pendant_le_passage_retrouve_la_partie() {
    let mut m = Monde::en_etoile(3, Role::Membre);
    m.isoler(2);
    m.avancer(1000);
    m.ceder(0, Some(1));
    m.avancer(3000);
    assert_eq!(m.hotes(), [1], "{}", m.decrire());
    for _ in 0..3 {
        m.tout_relier();
        m.avancer(3000);
    }
    m.d_accord(&[0, 1, 2]);
}

/// Celui qui vient de recevoir la main disparait. L'ancien hote ne la reprend pas tout seul, mais il a tout garde et peut continuer a part.
#[test]
fn le_successeur_disparait_aussitot() {
    let mut m = Monde::en_etoile(3, Role::Membre);
    m.prendre(2, 1);
    m.avancer(1000);
    m.ceder(0, Some(1));
    m.avancer(200);
    m.tuer(1);
    m.tout_relier();
    m.avancer(60_000);
    assert!(m.hotes().is_empty(), "{}", m.decrire());
    m.a_part = true;
    m.ceder(0, Some(0));
    assert!(m.hotes() == [0] && m.objets(0).contains(&1) && m.enregistre(0, "Reprise à part") == 1, "{}", m.decrire());
}

/// Sans campagne, un simple invite peut aussi continuer de son cote : il y est chez lui.
#[test]
fn un_simple_invite_continue_a_part() {
    let mut m = Monde::en_etoile(2, Role::Invite);
    m.tuer(0);
    m.avancer(20_000);
    assert_eq!(m.enregistre(1, "Hôte perdu"), 0, "pas de copie chez un simple invite");
    m.a_part = true;
    m.ceder(1, Some(1));
    assert!(m.hotes() == [1] && m.s(1).participants()[0].role == Role::Proprietaire, "{}", m.decrire());
}

/// L'option se choisit avant le premier invite : l'allumer en route ne change rien.
#[test]
fn la_releve_automatique_ne_s_allume_pas_en_route() {
    let mut m = Monde::en_etoile(3, Role::Membre);
    for i in 0..3 { m.s(i).releve_automatique(true); }
    m.avancer(2000);
    m.tuer(0);
    m.avancer(60_000);
    assert!(m.hotes().is_empty(), "{}", m.decrire());
}

/// Une liaison reste bouchee deux minutes, puis tout arrive d'un coup : l'invite n'est pas mis dehors pour y avoir trop repondu.
#[test]
fn une_liaison_bouchee_rend_tout_d_un_coup() {
    let mut m = Monde::en_etoile(2, Role::Membre);
    m.bouches.insert((0, 1));
    let ids: Vec<_> = (1..=20).map(|n| m.prendre(1, n)).collect();
    m.avancer(120_000);
    m.bouches.clear();
    m.avancer(5000);
    assert!(!m.dit(1, "messages.trop") && ids.iter().all(|id| m.acceptee(1, *id)), "{}", m.decrire());
    m.d_accord(&[0, 1]);
}
