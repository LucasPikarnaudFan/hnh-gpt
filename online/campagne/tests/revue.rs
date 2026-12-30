// SPDX-License-Identifier: GPL-3.0-or-later
//! Ce que la relecture du 30 decembre 2026 a trouve, rejoue pour de bon : un ami deja membre au programme modifie, des compteurs pousses au bout,
//! le launcher et le jeu ouverts ensemble, une invitation qui survit a son auteur.
mod aide;
use aide::*;
use hnh_campagne::{Coffre, Point};
use hnh_contrat::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;

/// Une soiree chez J2, simple membre, dont le programme ecrit ce qu'il veut dans l'etat. Sa copie est arrivee chez J1.
fn soiree_chez_j2(s: &Soir, change: impl Fn(&mut Value)) -> Point {
    let mut b = heberger(&s.b, s.id, 2, 100);
    mission(&mut b, "le-pont", 1000);
    let mut etat = b.r.instantane();
    change(&mut etat.modules.get_mut("campagne").unwrap().etat);
    let p = s.b.enregistrer(s.id, "mission réussie", &etat, &exigences(&[]), 200).unwrap();
    // Meme la main passee : seuls ses roles la mettent a part.
    s.a.confier(s.id).unwrap();
    envoyer(&s.b, &s.a, 2, 1, p.id)
}

fn donner(etat: &mut Value, qui: u8, role: &str) {
    etat["membres"][j(qui).to_string()]["role"] = json!(role);
}

/// J2 se nomme proprietaire, et J1 simple membre.
fn voler(etat: &mut Value) {
    donner(etat, 2, "proprietaire");
    donner(etat, 1, "membre");
}

/// Un autre fichier de point, avec des empreintes justes.
fn refaire(o: &[u8], change: impl Fn(&mut Point, &mut Value)) -> Vec<u8> {
    let l: Vec<&str> = std::str::from_utf8(o).unwrap().splitn(3, '\n').collect();
    let (mut p, mut c): (Point, Value) = (serde_json::from_str(l[1]).unwrap(), serde_json::from_str(l[2]).unwrap());
    change(&mut p, &mut c);
    let c = c.to_string();
    (p.contenu, p.octets) = (Empreinte::de(c.as_bytes()), c.len() as u64);
    let p = serde_json::to_string(&p).unwrap();
    format!("hnh-campagne-point 1 {}\n{p}\n{c}", Empreinte::de(p.as_bytes())).into_bytes()
}

// G1

#[test]
fn un_simple_membre_ne_prend_pas_la_campagne_a_son_proprietaire() {
    let s = soir();
    let sur = s.a.courant(s.id).unwrap();
    let faux = soiree_chez_j2(&s, voler);
    assert!(faux.contient(&sur), "sa lignee dit pourtant : c'est la suite");
    assert_eq!(s.a.courant(s.id).unwrap().id, sur.id, "jamais prise toute seule");
    // Meme sans le repere d'ici.
    fs::remove_file(s.t.path().join("a").join(s.id.to_string()).join("ici.json")).unwrap();
    assert_eq!(s.a.courant(s.id).unwrap().id, sur.id);
    // Les deux suites se montrent, et la vraie est celle qu'on joue.
    let l: BTreeMap<_, _> = s.a.branches(s.id).unwrap().into_iter().map(|b| (b.pointe.id, b.courante)).collect();
    assert_eq!(l, BTreeMap::from([(sur.id, true), (faux.id, false)]));
    // J1 est toujours chez lui : exclure, restaurer, heberger.
    assert_eq!(code(s.a.modifier(s.id, &json!({"k": "retirer", "joueur": j(2)}), 300)), "oui");
    assert_eq!(code(s.a.restaurer(s.id, sur.id, j(1), 400)), "oui");
    let c = heberger(&s.a, s.id, 1, 500).campagne();
    assert_eq!((c.role(&j(1)), c.role(&j(2))), (Role::Proprietaire, Role::Inconnu));
}

#[test]
fn continuer_la_soiree_d_un_membre_garde_les_roles_d_ici() {
    let s = soir();
    let sur = s.a.courant(s.id).unwrap();
    let faux = soiree_chez_j2(&s, voler);
    let p = s.a.choisir_branche(s.id, faux.id, j(1)).unwrap();
    let c = campagne(&s.a, &p);
    assert_eq!((c.role(&j(1)), c.role(&j(2)), c.commun.missions.len()), (Role::Proprietaire, Role::Membre, 1), "sa progression, nos roles");
    assert!(p.contient(&sur) && p.contient(&faux));
    assert_eq!((s.a.courant(s.id).unwrap().id, s.a.branches(s.id).unwrap().len()), (p.id, 1), "rien a redemander");
}

#[test]
fn une_invitation_glissee_dans_une_copie_ne_donne_aucun_role() {
    let s = soir();
    let sur = s.a.courant(s.id).unwrap();
    // Au nom de J1, pour un compte a lui.
    soiree_chez_j2(&s, |c| c["invitations"][j(6).to_string()] = json!({"nom": "J6", "role": "proprietaire", "par": j(1)}));
    assert_eq!(s.a.courant(s.id).unwrap().id, sur.id);
}

#[test]
fn prendre_la_suite_d_un_membre_ne_fait_pas_entrer_ses_roles() {
    let s = soir();
    let sur = s.a.courant(s.id).unwrap();
    // J1 joue chez J2, dont le programme ment ; puis J2 s'en va et le PC de J1 prend la suite.
    let mut etat = heberger(&s.b, s.id, 2, 100).r.instantane();
    voler(&mut etat.modules.get_mut("campagne").unwrap().etat);
    let mut a = Partie::ouvrir(1, &etat, &[]);
    assert_eq!(a.battre().len(), 1);
    mission(&mut a, "le-pont", 1000);
    garder(&s.a, s.id, &a, "la suite", 200);
    mission(&mut a, "la-plage", 10);
    let fin = garder(&s.a, s.id, &a, "la fin", 300);
    assert_eq!(s.a.courant(s.id).unwrap().id, sur.id);
    // Rien n'est perdu : la soiree attend, et se reprend avec les roles d'ici.
    let c = campagne(&s.a, &s.a.choisir_branche(s.id, fin.id, j(1)).unwrap());
    assert_eq!((c.role(&j(1)), c.role(&j(2)), c.commun.missions.len()), (Role::Proprietaire, Role::Membre, 2));
}

#[test]
fn ce_que_l_hote_a_le_droit_de_changer_passe_tout_seul() {
    let Soir { t: _t, a, b, id } = soir();
    // J1, proprietaire, invite J3 puis nomme J2 gerant ; J2 heberge ensuite et fait entrer J4. Personne n'a rien a choisir.
    let mut p = heberger(&a, id, 1, 100);
    p.entrer(3, "invite");
    p.campagne_dit(1, json!({"k": "role", "joueur": j(2), "role": "gestionnaire"})).unwrap();
    envoyer(&a, &b, 1, 2, garder(&a, id, &p, "les roles", 200).id);
    a.confier(id).unwrap();
    let mut p = heberger(&b, id, 2, 300);
    p.entrer(4, "membre");
    let fin = envoyer(&b, &a, 2, 1, garder(&b, id, &p, "un de plus", 400).id);
    assert_eq!((a.courant(id).unwrap().id, a.branches(id).unwrap().len()), (fin.id, 1));
    assert_eq!([2, 3, 4].map(|n| campagne(&a, &fin).role(&j(n))), [Role::Gestionnaire, Role::Invite, Role::Membre]);
    // Un gerant ne fait pas un proprietaire.
    let mut etat = heberger(&b, id, 2, 500).r.instantane();
    donner(&mut etat.modules.get_mut("campagne").unwrap().etat, 2, "proprietaire");
    let faux = b.enregistrer(id, "faux", &Instantane { seq: etat.seq + 1, ..etat }, &exigences(&[]), 600).unwrap();
    envoyer(&b, &a, 2, 1, faux.id);
    assert_eq!(a.courant(id).unwrap().id, fin.id);
}

#[test]
fn un_invite_joue_mais_n_enregistre_ne_restaure_ni_n_invite() {
    let Soir { t, a, id, .. } = soir();
    let mut p = heberger(&a, id, 1, 100);
    p.entrer(3, "invite");
    // Il touche sa part, meme sans etre membre a part entiere.
    p.effets("mission", json!([recompense("mission/le-pont/1", 1000, &[(1, 50), (3, 50)])])).unwrap();
    assert_eq!(p.argent(3), 500);
    assert_eq!(code(p.campagne_dit(3, json!({"k": "inviter", "joueur": j(4), "nom": "J4", "role": "membre"}))), "campagne.droit");
    let point = garder(&a, id, &p, "la soirée", 200);
    assert!(!a.copies(id).unwrap().iter().any(|c| c.joueur == j(3)), "aucune copie ne part chez lui");
    let c = Coffre::ouvrir(&t.path().join("c"), j(3)).unwrap();
    c.attendre(id, j(1)).unwrap();
    assert_eq!(code(c.recevoir_copie(&a.copie(id, point.id).unwrap(), j(1))), "copie.membre");
    assert_eq!(code(a.restaurer(id, point.id, j(3), 300)), "campagne.droit");
}

// G2

#[test]
fn un_point_dit_enregistre_se_relit_toujours() {
    const BOUT: u64 = (1 << 53) - 1;
    type Faute = fn(&mut Point, &mut Value);
    let fautes: [(&str, Faute); 4] = [
        ("un rang", |p, _| p.rang = BOUT),
        ("un numero de fait", |p, c| {
            (p.seq, c["etat"]["seq"]) = (BOUT, json!(BOUT));
            p.lignee.insert(p.fil, BOUT);
        }),
        ("une epoque", |p, c| (p.epoque, c["etat"]["epoque"]) = (BOUT, json!(BOUT))),
        ("une lignee sans fin", |p, c| {
            for n in 0..2300_u32 {
                let mut fil = Id([9; 16]);
                fil.0[..4].copy_from_slice(&n.to_be_bytes());
                p.lignee.insert(fil, 1);
                c["etat"]["modules"]["campagne"]["etat"]["hotes"]["avant"][fil.to_string()] = json!(1);
            }
        }),
    ];
    for (quoi, faute) in fautes {
        let s = soir();
        let mut b = heberger(&s.b, s.id, 2, 100);
        mission(&mut b, "le-pont", 1000);
        let p = garder(&s.b, s.id, &b, "mission réussie", 200);
        s.a.confier(s.id).unwrap();
        // Refusee ou gardee, peu importe ici.
        let _ = s.a.recevoir_copie(&refaire(&s.b.copie(s.id, p.id).unwrap(), faute), j(2));
        let r = s.a.reprendre(s.id, &exigences(&[]), false, 300).unwrap_or_else(|r| panic!("{quoi} : plus d'hebergement ({})", r.code));
        let mut a = Partie::ouvrir(1, &r.etat, &[]);
        mission(&mut a, "la-plage", 10);
        let fin = garder(&s.a, s.id, &a, "mission réussie", 400);
        assert_eq!(code(s.a.lire(s.id, fin.id)), "oui", "{quoi} : dit enregistre, mais illisible");
        assert_eq!(s.a.courant(s.id).unwrap().id, fin.id, "{quoi}");
        assert_eq!(code(s.a.restaurer(s.id, fin.id, j(1), 500)), "oui", "{quoi}");
    }
}

#[test]
fn un_motif_piege_dans_une_copie_est_refuse() {
    let s = soir();
    let o = s.b.copie(s.id, s.b.courant(s.id).unwrap().id).unwrap();
    for motif in ["deux\nlignes".to_owned(), "a\u{202e}b".into(), "long ".repeat(60), " ".into(), String::new()] {
        let piege = refaire(&o, |p, _| p.motif = motif.clone());
        assert_eq!(code(s.a.recevoir_copie(&piege, j(2))), "point.abime", "{motif:?}");
    }
}

// P1

#[test]
fn un_repere_illisible_ne_fait_pas_oublier_la_branche_choisie() {
    let s = soir();
    // Deux soirees separees : celle que J1 joue, et celle de J2, a cote.
    let mut p = heberger(&s.a, s.id, 1, 100);
    let la = soiree_chez_j2(&s, |_| ());
    let Soir { t, a, b: _b, id } = s;
    let repere = t.path().join("a").join(id.to_string()).join("ici.json");
    let abime = b"{\"courante\": ";
    // En pleine partie, la suite est celle qu'on joue.
    fs::write(&repere, abime).unwrap();
    mission(&mut p, "la-plage", 10);
    let ici = garder(&a, id, &p, "la mienne", 210);
    assert_eq!(a.courant(id).unwrap().id, ici.id);
    // Hors du jeu, rien ne se decide tout seul, et rien ne s'ecrit par-dessus.
    drop(a);
    fs::write(&repere, abime).unwrap();
    let c = Coffre::ouvrir(&t.path().join("a"), j(1)).unwrap();
    assert_eq!(code(c.courant(id)), "campagne.repere");
    assert_eq!(code(c.reprendre(id, &exigences(&[]), false, 300)), "campagne.repere");
    assert_eq!(c.a_reparer().unwrap().len(), 1, "elle se montre, avec la raison");
    assert_eq!(fs::read(&repere).unwrap(), abime);
    assert_eq!(c.choisir_branche(id, la.id, j(1)).unwrap().id, la.id);
    assert_eq!((c.courant(id).unwrap().id, c.a_reparer().unwrap().len()), (la.id, 0));
}

// M2

#[test]
fn pendant_la_partie_le_launcher_ne_change_pas_la_campagne() {
    let Soir { t, a, b, id } = soir();
    let depart = a.courant(id).unwrap();
    let mut p = heberger(&a, id, 1, 100);
    let launcher = Coffre::ouvrir(&t.path().join("a"), j(1)).unwrap();
    let exclure = |c: &Coffre| code(c.modifier(id, &json!({"k": "retirer", "joueur": j(2)}), 150));
    assert_eq!(exclure(&launcher), "campagne.en_cours");
    assert_eq!(code(launcher.restaurer(id, depart.id, j(1), 150)), "campagne.en_cours");
    assert_eq!(code(launcher.choisir_branche(id, launcher.courant(id).unwrap().id, j(1))), "campagne.en_cours");
    assert_eq!((launcher.lister().unwrap().len(), launcher.points(id).unwrap().len()), (1, 4), "lire marche toujours");
    mission(&mut p, "le-pont", 100);
    let fin = garder(&a, id, &p, "mission réussie", 200);
    // Chez l'ami qui recoit les copies de la soiree, pareil.
    envoyer(&a, &b, 1, 2, fin.id);
    let chez_lui = Coffre::ouvrir(&t.path().join("b"), j(2)).unwrap();
    assert_eq!(code(chez_lui.choisir_branche(id, fin.id, j(2))), "campagne.en_cours");
    // La partie finie, le launcher reprend la main, et rien ne se croise.
    drop(a);
    assert_eq!(exclure(&launcher), "oui");
    let l = launcher.branches(id).unwrap();
    assert_eq!((l.len(), l[0].pointe.contient(&fin)), (1, true));
}

// M4

#[test]
fn une_invitation_ne_survit_pas_a_celui_qui_l_a_faite() {
    let inviter = |p: &mut Partie, role: &str| p.campagne_dit(2, json!({"k": "inviter", "joueur": j(3), "nom": "J3", "role": role})).unwrap();
    let accepter = |p: &mut Partie| code(p.campagne_dit(3, json!({"k": "accepter"})));
    let exclu: Value = json!({"k": "retirer", "joueur": j(2)});
    let baisse: Value = json!({"k": "role", "joueur": j(2), "role": "membre"});
    for (quoi, dit) in [("exclu", &exclu), ("simple membre", &baisse)] {
        let mut p = Partie::ouvrir(1, &neuve(), &[]);
        p.entrer(2, "gestionnaire");
        inviter(&mut p, "gestionnaire");
        p.campagne_dit(1, dit.clone()).unwrap();
        assert_eq!(accepter(&mut p), "campagne.invitation", "J2 {quoi} depuis");
        assert_eq!(p.campagne().role(&j(3)), Role::Inconnu);
    }
    // Un etat d'avant cette regle, ou d'un ami : l'invitation y est encore, elle ne vaut rien.
    let mut e = neuve();
    e.modules.get_mut("campagne").unwrap().etat["invitations"][j(3).to_string()] = json!({"nom": "J3", "role": "gestionnaire", "par": j(2)});
    assert_eq!(accepter(&mut Partie::ouvrir(1, &e, &[])), "campagne.invitation");
    // Ce qu'il peut encore donner reste, et une invitation en attente se montre.
    let mut p = Partie::ouvrir(1, &neuve(), &[]);
    p.entrer(2, "gestionnaire");
    let mut f = inviter(&mut p, "membre").remove(0).quoi;
    // `montrer` dit la meme ligne, sans demander un point.
    f.as_object_mut().unwrap().remove("enregistrer");
    p.campagne_dit(1, baisse).unwrap();
    assert!(p.r.module("campagne").unwrap().montrer().contains(&f), "{f}");
    assert_eq!((accepter(&mut p).as_str(), p.campagne().role(&j(3))), ("oui", Role::Membre));
}

// M3 de la relecture de la liaison

/// Ce que font la session et le jeu de l'hote de chaque lot de faits : si l'un d'eux demande un point, il s'enregistre. Rend les points en plus.
fn comme_l_hote(s: &Soir, p: &Partie, faits: &[Fait], secs: u64, avant: usize) -> usize {
    if let Some(motif) = faits.iter().filter_map(Fait::enregistrer).next_back() {
        garder(&s.a, s.id, p, motif, secs);
    }
    s.a.points(s.id).unwrap().len() - avant
}

#[test]
fn un_membre_qui_redonne_son_nom_sans_fin_ne_fait_rien_ecrire() {
    let s = soir();
    let mut p = heberger(&s.a, s.id, 1, 1000);
    let avant = s.a.points(s.id).unwrap().len();
    // Son programme est modifie : trente demandes par seconde, la cadence permise. Le meme nom, puis un autre a chaque fois.
    for n in 0..600 {
        let nom = if n < 300 || n % 2 == 0 { "J2" } else { "Joueur" };
        let faits = p.campagne_dit(2, json!({"k": "se_nommer", "nom": nom})).unwrap();
        assert_eq!(comme_l_hote(&s, &p, &faits, 1000 + n / 30, avant), 0, "a la {n}e demande");
    }
    assert_eq!(p.campagne().membres[&j(2)].nom, "Joueur", "il a bien change de nom");
}

#[test]
fn des_demandes_sans_fin_font_un_point_toutes_les_trente_secondes_et_rien_ne_se_perd() {
    let s = soir();
    let mut p = heberger(&s.a, s.id, 1, 1000);
    p.entrer(3, "gestionnaire");
    p.entrer(4, "membre");
    let avant = s.a.points(s.id).unwrap().len();
    // Un gerant au programme modifie change un role dix fois par seconde pendant cinq minutes.
    for n in 0..3000u64 {
        let role = if n % 2 == 0 { "invite" } else { "membre" };
        let faits = p.campagne_dit(3, json!({"k": "role", "joueur": j(4), "role": role})).unwrap();
        let neufs = comme_l_hote(&s, &p, &faits, 1000 + n / 10, avant) as u64;
        assert!(neufs <= n / 300 + 1, "{neufs} points en {} s", n / 10);
    }
    let mut heures: Vec<u64> = s.a.points(s.id).unwrap().iter().map(|p| p.secs).filter(|h| *h >= 1000).collect();
    heures.sort();
    assert!(heures.len() >= 9 && heures.windows(2).all(|h| h[1] - h[0] >= 30), "{heures:?}");
    p.campagne_dit(3, json!({"k": "role", "joueur": j(4), "role": "invite"})).unwrap();
    let fin = garder(&s.a, s.id, &p, "Fin de partie", 1300);
    assert_eq!((fin.motif.as_str(), campagne(&s.a, &fin)), ("Fin de partie", p.campagne()));
}

#[test]
fn une_recompense_s_ecrit_tout_de_suite_mais_pas_plus_d_une_fois_toutes_les_deux_secondes() {
    let s = soir();
    let mut p = heberger(&s.a, s.id, 1, 1000);
    let avant = s.a.points(s.id).unwrap().len();
    // Une par demi-seconde pendant une minute : la premiere tout de suite, les autres se fondent.
    for n in 0..120u64 {
        mission(&mut p, &format!("colis-{n}"), 10);
        let point = garder(&s.a, s.id, &p, "mission réussie", 1001 + n / 2);
        let paye = campagne(&s.a, &point).commun.missions.len() as u64;
        assert!(n > 0 || paye == 1, "la premiere n'attend pas");
        assert!(paye + 4 > n, "jamais plus de deux secondes de retard : {paye} sur {n}");
        let neufs = (s.a.points(s.id).unwrap().len() - avant) as u64;
        assert!(neufs <= n / 4 + 1, "{neufs} points en {} s", n / 2);
    }
}

#[test]
fn une_campagne_ne_garde_pas_plus_de_cent_points() {
    let s = soir();
    let mut p = heberger(&s.a, s.id, 1, 1000);
    let debut = s.a.courant(s.id).unwrap();
    let mut dernier = debut.clone();
    for n in 0..110u64 {
        p.effets("mission", json!([{"k": "progres", "nom": "pas", "valeur": n}])).unwrap();
        dernier = garder(&s.a, s.id, &p, "point de reprise", 1001 + 2 * n);
    }
    let l = s.a.points(s.id).unwrap();
    assert_eq!((l.len(), l[0].id), (100, dernier.id));
    assert!(l.iter().any(|p| p.id == debut.id), "le premier de la soirée reste");
    assert!(l.iter().all(|p| s.a.lire(s.id, p.id).is_ok()));
}

#[test]
fn passer_la_main_juste_apres_un_changement_ne_met_rien_a_part_chez_l_ancien_hote() {
    let s = soir();
    let mut p = heberger(&s.a, s.id, 1, 1000);
    // J1 fait entrer J3, invite J4, et son point attend encore quand J2 prend la suite de la partie en cours.
    p.entrer(3, "membre");
    let dit = p.campagne_dit(1, json!({"k": "inviter", "joueur": j(4), "nom": "J4", "role": "membre"})).unwrap();
    garder(&s.a, s.id, &p, dit.iter().find_map(|f| f.enregistrer()).expect("une invitation demande un point"), 1010);
    s.a.confier(s.id).unwrap();
    let mut q = Partie::ouvrir(2, &p.r.instantane(), &[]);
    q.battre();
    let suite = garder(&s.b, s.id, &q, "Changement d'hôte", 1020);
    let recu = s.a.recevoir_copie(&s.b.copie(s.id, suite.id).unwrap(), j(2)).unwrap();
    assert_eq!((s.a.courant(s.id).unwrap().id, s.a.branches(s.id).unwrap().len()), (recu.id, 1));
    let c = campagne(&s.a, &recu);
    assert_eq!((c.role(&j(3)), c.invitations.len()), (Role::Membre, 1));
}
