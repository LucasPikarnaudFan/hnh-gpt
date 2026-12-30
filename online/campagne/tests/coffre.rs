// SPDX-License-Identifier: GPL-3.0-or-later
//! Le coffre : deux PC, de vrais dossiers, et ce qui arrive quand tout va mal. (Les ecritures coupees sont essayees dans `src/coffre.rs`.)
mod aide;
use aide::*;
use hnh_campagne::{Coffre, Compte};
use hnh_contrat::*;
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};

const JOUR: u64 = 86_400;

fn fichiers(d: &Path) -> Vec<PathBuf> {
    let mut l: Vec<_> = fs::read_dir(d).unwrap().map(|e| e.unwrap().path()).collect();
    l.sort();
    l
}

#[test]
fn le_lendemain_l_ami_reprend_sans_le_premier_hote_et_rien_n_est_paye_deux_fois() {
    let mut s = soir();
    let mut p = heberger(&s.a, s.id, 1, 100);
    mission(&mut p, "le-pont", 1000);
    let fin = garder(&s.a, s.id, &p, "mission réussie", 200);
    let ami = |c: &Coffre| c.copies(s.id).unwrap().remove(0);
    assert_eq!((ami(&s.a).nom.as_str(), ami(&s.a).a_jour, ami(&s.a).point.unwrap().motif.as_str()), ("J2", false, "un nouveau membre"), "transmission en attente");
    envoyer(&s.a, &s.b, 1, 2, fin.id);
    assert!(ami(&s.a).a_jour);
    // Le PC de J1 est eteint, son dossier n'existe meme plus pour J2.
    let (la, eteint) = (s.t.path().join("a"), s.t.path().join("eteint"));
    s.a = Coffre::ouvrir(&s.t.path().join("rien"), j(1)).unwrap();
    fs::rename(&la, &eteint).unwrap();
    let l = s.b.lister().unwrap();
    assert_eq!((l.len(), l[0].nom.as_str(), l[0].point.as_str(), l[0].enregistree, &l[0].membres), (1, "Vice à deux", "mission réussie", 200, &vec!["J1".to_owned(), "J2".into()]));
    let mut q = heberger(&s.b, s.id, 2, JOUR);
    mission(&mut q, "le-pont", 1000);
    assert_eq!((q.argent(1), q.argent(2)), (500, 500), "deja payee hier");
    mission(&mut q, "la-plage", 400);
    let suite = garder(&s.b, s.id, &q, "mission réussie", JOUR + 60);
    // J1 revient : sa vieille copie ne reprend pas la main, il recoit la suite.
    fs::rename(&eteint, &la).unwrap();
    s.a = Coffre::ouvrir(&la, j(1)).unwrap();
    envoyer(&s.b, &s.a, 2, 1, suite.id);
    // Il n'avait pas passe la main : sa derniere soiree reste la sienne tant qu'il n'a pas choisi.
    assert_eq!((s.a.courant(s.id).unwrap().id, s.a.branches(s.id).unwrap().len()), (fin.id, 2));
    assert_eq!(s.a.choisir_branche(s.id, suite.id, j(1)).unwrap().id, suite.id);
    assert_eq!(s.a.courant(s.id).unwrap().id, suite.id);
    assert_eq!((s.a.branches(s.id).unwrap().len(), campagne(&s.a, &suite).membres[&j(1)].affaires.argent), (1, 700));
    // L'etat revient exactement pareil, nombres a virgule compris.
    assert_eq!(s.a.lire(s.id, suite.id).unwrap().etat, q.r.instantane());
}

#[test]
fn l_hote_tombe_un_ami_prend_la_suite_et_l_ancien_hote_n_ecrase_rien() {
    let s = soir();
    let mut a = heberger(&s.a, s.id, 1, 100);
    let mut b = Partie::suivre(2, &a.r.instantane(), &[]);
    let suivre = |b: &mut Partie, f: Vec<Fait>| for f in f { b.r.recevoir(f).unwrap(); };
    let f = a.effets("mission", json!([recompense("mission/a/1", 100, &[(1, 100)])])).unwrap();
    suivre(&mut b, f);
    // J1 enregistre, puis sa connexion tombe avant que la copie parte.
    let dernier = garder(&s.a, s.id, &a, "mission réussie", 200);
    b.r.ouvrir_epoque(b.r.epoque() + 1).unwrap();
    assert_eq!(code(s.b.enregistrer(s.id, "trop tôt", &b.r.instantane(), &exigences(&[]), 201)), "campagne.droit", "l'etat dit encore que J1 heberge");
    assert_eq!(b.battre().len(), 1, "J2 prend la suite, une fois");
    assert!(b.battre().is_empty() && a.battre().is_empty());
    mission(&mut b, "b", 50);
    let suite = garder(&s.b, s.id, &b, "mission réussie", 300);
    // J1 revient : la suite comprend son dernier point, meme s'il n'avait jamais ete copie.
    envoyer(&s.b, &s.a, 2, 1, suite.id);
    assert!(suite.contient(&dernier));
    assert_eq!((s.a.courant(s.id).unwrap().id, s.a.branches(s.id).unwrap().len()), (dernier.id, 2), "tombe n'est pas passer la main : il choisit");
    s.a.choisir_branche(s.id, suite.id, j(1)).unwrap();
    assert_eq!((s.a.courant(s.id).unwrap().id, s.a.branches(s.id).unwrap().len()), (suite.id, 1));

    // Une autre fois, J1 a joue seul un peu plus loin que ce que les autres ont vu : les deux suites restent.
    let mut b = heberger(&s.b, s.id, 2, 400);
    let mut a = Partie::suivre(1, &b.r.instantane(), &[]);
    b.effets("mission", json!([recompense("mission/seul/1", 10, &[])])).unwrap();
    let seul = garder(&s.b, s.id, &b, "vu par J2 seulement", 401);
    a.r.ouvrir_epoque(a.r.epoque() + 1).unwrap();
    a.battre();
    mission(&mut a, "c", 50);
    let c = garder(&s.a, s.id, &a, "mission réussie", 500);
    envoyer(&s.a, &s.b, 1, 2, c.id);
    assert_eq!((s.b.courant(s.id).unwrap().id, s.b.branches(s.id).unwrap().len()), (seul.id, 2), "rien n'est remplace en silence");
}

#[test]
fn deux_suites_restent_entieres_et_le_joueur_choisit() {
    let s = soir();
    let depart = s.b.courant(s.id).unwrap();
    let (mut a, mut b) = (heberger(&s.a, s.id, 1, 100), heberger(&s.b, s.id, 2, 110));
    mission(&mut a, "le-phare", 100);
    a.effets("mission", json!([{"k": "unique", "cle": "u", "objet": "cle-du-phare"}])).unwrap();
    mission(&mut b, "la-plage", 60);
    let (pa, pb) = (garder(&s.a, s.id, &a, "côté J1", 200), garder(&s.b, s.id, &b, "côté J2", 300));
    envoyer(&s.b, &s.a, 2, 1, pb.id);
    let l = s.a.branches(s.id).unwrap();
    let autre = l.iter().find(|b| !b.courante).unwrap();
    assert_eq!((l.len(), s.a.courant(s.id).unwrap().id, autre.pointe.id, autre.ecartee), (2, pa.id, pb.id, false));
    assert_eq!((autre.pointe.par, autre.pointe.secs, autre.commun.as_ref().unwrap().id), (j(2), 300, depart.id));
    let e = autre.ecart.clone().unwrap();
    assert_eq!((e.missions_en_plus, e.missions_en_moins, e.objets_en_plus, e.objets_en_moins, e.argent, e.argent_ici),
        (vec!["la-plage".to_owned()], vec!["le-phare".to_owned()], vec![], vec!["cle-du-phare".to_owned()], 60, 100));
    // Tant que personne n'a choisi, chacun continue la sienne.
    let copie_de_pa = s.a.copie(s.id, pa.id).unwrap();
    assert_eq!(code(s.a.choisir_branche(s.id, depart.id, j(1))), "branche.absente");
    assert_eq!(code(s.a.choisir_branche(s.id, pb.id, j(9))), "campagne.droit");
    s.a.choisir_branche(s.id, pb.id, j(1)).unwrap();
    assert_eq!(s.a.copie(s.id, pa.id).unwrap(), copie_de_pa, "l'autre est intacte");
    let l = s.a.branches(s.id).unwrap();
    assert!(l.iter().all(|b| b.courante != b.ecartee && b.courante == (b.pointe.id == pb.id)), "rien a redemander");
    // La suite se joue sur la branche choisie, sans rien prendre a l'autre ; et on peut changer d'avis.
    let mut a = heberger(&s.a, s.id, 1, 400);
    mission(&mut a, "le-port", 10);
    let pc = garder(&s.a, s.id, &a, "suite", 500);
    assert!(pc.contient(&pb) && !pc.contient(&pa));
    assert_eq!(campagne(&s.a, &pc).commun.missions.keys().collect::<Vec<_>>(), ["la-plage", "le-port"]);
    s.a.choisir_branche(s.id, pa.id, j(1)).unwrap();
    assert_eq!((s.a.courant(s.id).unwrap().id, s.a.branches(s.id).unwrap().len()), (pa.id, 2));
}

#[test]
fn restaurer_cree_un_point_neuf_n_efface_rien_et_demande_le_droit() {
    let s = soir();
    let mut a = heberger(&s.a, s.id, 1, 100);
    a.entrer(3, "gestionnaire");
    mission(&mut a, "le-pont", 100);
    let vieux = garder(&s.a, s.id, &a, "mission réussie", 200);
    mission(&mut a, "la-plage", 100);
    a.campagne_dit(1, json!({"k": "retirer", "joueur": j(3)})).unwrap();
    a.campagne_dit(1, json!({"k": "inviter", "joueur": j(4), "nom": "J4", "role": "membre"})).unwrap();
    let dernier = garder(&s.a, s.id, &a, "suite", 300);
    let avant = s.a.points(s.id).unwrap();
    for (qui, quoi) in [(2, "un simple membre"), (3, "un gestionnaire retire depuis"), (4, "un invite"), (9, "un inconnu")] {
        assert_eq!(code(s.a.restaurer(s.id, vieux.id, j(qui), 400)), "campagne.droit", "{quoi}");
    }
    assert_eq!(code(s.a.restaurer(s.id, Empreinte::de(b"rien"), j(1), 400)), "point.absent");
    assert_eq!(s.a.points(s.id).unwrap(), avant, "un refus n'ecrit rien");
    let neuf = s.a.restaurer(s.id, vieux.id, j(1), 400).unwrap();
    let apres = s.a.points(s.id).unwrap();
    assert!(avant.iter().all(|p| apres.contains(p)) && apres.len() == avant.len() + 1);
    assert_eq!((neuf.restaure, neuf.parent, neuf.motif.as_str(), neuf.id), (Some(vieux.id), Some(dernier.id), "Restauré : mission réussie", s.a.courant(s.id).unwrap().id));
    // La progression d'alors, les droits d'aujourd'hui.
    let c = campagne(&s.a, &neuf);
    assert_eq!((c.commun.missions.len(), c.role(&j(3)), c.invitations.len(), c.membres[&j(1)].affaires.argent), (1, Role::Inconnu, 0, 50));
    assert!(neuf.seq > dernier.seq && neuf.epoque >= dernier.epoque, "un ancien hote ne se fait plus entendre");
    // Chez l'ami, c'est la suite, pas une branche ; et la mission oubliee se rejoue et se repaie une fois.
    assert!(!s.a.copies(s.id).unwrap()[0].a_jour);
    envoyer(&s.a, &s.b, 1, 2, neuf.id);
    assert_eq!((s.b.courant(s.id).unwrap().id, s.b.branches(s.id).unwrap().len()), (neuf.id, 1));
    let mut b = heberger(&s.b, s.id, 2, 500);
    for _ in 0..2 { mission(&mut b, "la-plage", 100); }
    assert_eq!((b.argent(1), b.argent(2)), (100, 100));
}

#[test]
fn une_copie_hostile_est_refusee_et_ne_change_rien() {
    let s = soir();
    let mut a = heberger(&s.a, s.id, 1, 100);
    mission(&mut a, "le-pont", 100);
    let bon = garder(&s.a, s.id, &a, "mission réussie", 200);
    let o = s.a.copie(s.id, bon.id).unwrap();
    let avant = (s.b.points(s.id).unwrap(), s.b.courant(s.id).unwrap());
    let mut faux = o.clone();
    for i in 0..o.len() {
        faux[i] ^= 1;
        assert!(s.b.recevoir_copie(&faux, j(1)).is_err(), "l'octet {i} change");
        faux[i] = o[i];
        if i % 7 == 0 { assert!(s.b.recevoir_copie(&o[..i], j(1)).is_err(), "coupee a {i}"); }
    }
    let texte = String::from_utf8(o.clone()).unwrap();
    let recent = texte.replacen("point 1 ", "point 2 ", 1);
    assert_eq!(code(s.b.recevoir_copie(recent.as_bytes(), j(1))), "point.recent");
    assert_eq!(code(s.b.recevoir_copie(&[&o[..], b" "].concat(), j(1))), "point.abime");
    assert_eq!(code(s.b.recevoir_copie(&vec![b'\n'; 9 << 20], j(1))), "point.gros");
    assert_eq!(code(s.b.recevoir_copie(&o, j(9))), "copie.expediteur");
    assert_eq!(code(s.b.recevoir_copie(&o, j(2))), "oui", "sa propre copie qui revient");
    // Une campagne que J2 n'a jamais acceptee.
    let autre = s.a.creer("Autre", "J1", &exigences(&[]), 5).unwrap();
    assert_eq!(code(s.b.recevoir_copie(&s.a.copie(autre.campagne, autre.id).unwrap(), j(1))), "campagne.absente");
    s.b.attendre(autre.campagne, j(3)).unwrap();
    assert_eq!(code(s.b.recevoir_copie(&s.a.copie(autre.campagne, autre.id).unwrap(), j(1))), "copie.expediteur", "attendue de quelqu'un d'autre");
    s.b.attendre(autre.campagne, j(1)).unwrap();
    assert_eq!(code(s.b.recevoir_copie(&s.a.copie(autre.campagne, autre.id).unwrap(), j(1))), "copie.membre");
    assert_eq!((avant.0.len() + 1, avant.1.id == bon.id), (s.b.points(s.id).unwrap().len(), false));
    assert_eq!(code(s.a.confirmer_copie(s.id, bon.id, j(9))), "copie.expediteur");
    assert_eq!(code(s.a.confirmer_copie(s.id, Empreinte::de(b"x"), j(2))), "point.absent");
    // Une vieille nouvelle qui arrive tard n'en efface pas une plus recente.
    s.a.confirmer_copie(s.id, bon.id, j(2)).unwrap();
    s.a.confirmer_copie(s.id, avant.1.id, j(2)).unwrap();
    assert!(s.a.copies(s.id).unwrap()[0].a_jour);
}

#[test]
fn un_dossier_qui_n_est_pas_a_nous_n_est_jamais_touche() {
    let t = tempfile::tempdir().unwrap();
    // Un dossier de sauvegardes solo, donne par erreur.
    let solo = t.path().join("solo");
    fs::create_dir(&solo).unwrap();
    fs::write(solo.join("SGTA0001"), b"solo").unwrap();
    assert_eq!(code(Coffre::ouvrir(&solo, j(1))), "coffre.marque");
    assert_eq!((fichiers(&solo).len(), fs::read(solo.join("SGTA0001")).unwrap()), (1, b"solo".to_vec()));
    assert_eq!(code(Coffre::ouvrir(&solo.join("SGTA0001"), j(1))), "coffre.marque");
    assert!(Coffre::ouvrir(&t.path().join("pas").join("la"), j(1)).is_err(), "on ne cree qu'un dossier, pas un chemin");
    // Le notre, ou quelqu'un pose autre chose : on lit encore, on n'ecrit plus.
    let c = Coffre::ouvrir(&t.path().join("c"), j(1)).unwrap();
    let p = c.creer("Vice", "J1", &exigences(&[]), 1).unwrap();
    let etat = c.reprendre(p.campagne, &exigences(&[]), false, 2).unwrap().etat;
    fs::write(t.path().join("c").join("SGTA0002"), b"solo").unwrap();
    assert_eq!(code(c.reprendre(p.campagne, &exigences(&[]), false, 3)), "coffre.melange");
    assert_eq!(code(c.enregistrer(p.campagne, "x", &etat, &exigences(&[]), 3)), "coffre.melange");
    assert_eq!(code(c.creer("Autre", "J1", &exigences(&[]), 3)), "coffre.melange");
    assert_eq!(code(c.ranger(p.campagne)), "coffre.melange");
    assert_eq!(c.lister().unwrap().len(), 1);
    fs::remove_file(t.path().join("c").join("SGTA0002")).unwrap();
    assert_eq!(code(c.enregistrer(p.campagne, "x", &etat, &exigences(&[]), 5)), "oui");
    // Sans la marque, plus rien.
    fs::remove_file(t.path().join("c").join("HNH-CAMPAGNES.txt")).unwrap();
    assert_eq!(code(c.enregistrer(p.campagne, "x", &etat, &exigences(&[]), 7)), "coffre.marque");
    assert_eq!(code(Coffre::ouvrir(&t.path().join("c"), j(1))), "coffre.marque");
}

#[test]
fn un_point_abime_se_voit_et_celui_d_avant_se_choisit() {
    let s = soir();
    let mut a = heberger(&s.a, s.id, 1, 100);
    let debut = s.a.courant(s.id).unwrap();
    mission(&mut a, "le-pont", 100);
    let fin = garder(&s.a, s.id, &a, "mission réussie", 200);
    envoyer(&s.a, &s.b, 1, 2, fin.id);
    let f = s.t.path().join("a").join(s.id.to_string()).join(format!("{}.point", fin.id));
    let bon = fs::read(&f).unwrap();
    let copie = s.b.copie(s.id, fin.id).unwrap();
    // Dans le contenu : l'en-tete est bon, la lecture refuse. Dans l'en-tete : le point ne compte plus.
    for (i, dit) in [(bon.len() - 5, "point.abime"), (200, "point.absent")] {
        let mut o = bon.clone();
        o[i] ^= 1;
        fs::write(&f, &o).unwrap();
        assert_eq!(code(s.a.lire(s.id, fin.id)), dit);
        assert_eq!(code(s.a.copie(s.id, fin.id)), dit, "jamais envoye a un ami");
        assert_eq!(code(s.a.reprendre(s.id, &exigences(&[]), false, 300)), "point.abime", "jamais un plus vieux sans le dire");
        if i == 200 {
            assert_eq!((s.a.lister().unwrap().len(), s.a.a_reparer().unwrap()[0].1.code.as_str()), (0, "point.abime"));
            assert_eq!(code(s.a.ranger(s.id)), "point.abime");
            s.a.choisir_branche(s.id, debut.id, j(1)).unwrap();
            assert_eq!(s.a.courant(s.id).unwrap().id, debut.id);
        }
        // L'ami a une copie : elle remet tout en place. Si le joueur en avait choisi un autre, c'est encore a lui de dire.
        s.a.recevoir_copie(&copie, j(2)).unwrap();
        if i == 200 {
            assert_eq!(s.a.courant(s.id).unwrap().id, debut.id);
            s.a.choisir_branche(s.id, fin.id, j(1)).unwrap();
        }
        assert_eq!((s.a.courant(s.id).unwrap().id, fs::read(&f).unwrap() == bon), (fin.id, true));
    }
}

#[test]
fn le_menage_garde_ce_qu_il_promet() {
    let s = soir();
    let copie = s.a.copies(s.id).unwrap()[0].point.clone().unwrap();
    let mut promis = vec![copie.id];
    for jour in 1..=3 {
        let mut a = heberger(&s.a, s.id, 1, jour * JOUR);
        promis.push(s.a.courant(s.id).unwrap().id);
        for n in 0..20 {
            if n == 5 { mission(&mut a, &format!("jour-{jour}"), 10); }
            a.effets("mission", json!([{"k": "progres", "nom": "pas", "valeur": n}])).unwrap();
            let p = garder(&s.a, s.id, &a, "point", jour * JOUR + 2 * n + 2);
            if n == 5 || n == 19 || jour == 3 && n >= 10 { promis.push(p.id); }
        }
    }
    let avant = s.a.points(s.id).unwrap();
    let courant = s.a.courant(s.id).unwrap();
    let otes = s.a.ranger(s.id).unwrap();
    let apres = s.a.points(s.id).unwrap();
    assert!(promis.iter().all(|p| apres.iter().any(|q| q.id == *p)));
    assert!(otes.len() > 40 && otes.len() + apres.len() == avant.len(), "{} otes sur {}", otes.len(), avant.len());
    assert_eq!((s.a.courant(s.id).unwrap(), s.a.branches(s.id).unwrap().len()), (courant, 1));
    assert!(s.a.ranger(s.id).unwrap().is_empty(), "previsible : une deuxieme fois ne change rien");
    assert!(apres.iter().all(|p| s.a.lire(s.id, p.id).is_ok()));
}

#[test]
fn le_mod_absent_se_dit_avant_et_tout_revient_avec_lui() {
    let t = tempfile::tempdir().unwrap();
    let c = Coffre::ouvrir(&t.path().join("c"), j(1)).unwrap();
    let id = c.creer("Vice", "J1", &exigences(&["convoi"]), 1).unwrap().campagne;
    let r = c.reprendre(id, &exigences(&["convoi"]), false, 2).unwrap();
    let mut p = Partie::ouvrir(1, &r.etat, &["mod:convoi"]);
    p.effets("mod:convoi", json!([{"k": "unique", "cle": "b", "objet": "mod:convoi:badge", "pour": j(1)}])).unwrap();
    let complet = p.r.instantane();
    let avec = c.enregistrer(id, "avec le mod", &complet, &exigences(&["convoi"]), 3).unwrap();
    // Le profil n'a plus le mod : refus clair, l'original reste ; puis, si le joueur accepte, une suite sans lui.
    assert_eq!(code(c.reprendre(id, &exigences(&[]), false, 4)), "campagne.mods");
    let r = c.reprendre(id, &exigences(&[]), true, 5).unwrap();
    assert_eq!((r.manquent.clone(), r.etat.modules.contains_key("mod:convoi")), (vec!["mod:convoi".to_owned()], false));
    let mut p = Partie::ouvrir(1, &r.etat, &[]);
    assert!(p.r.module("campagne").unwrap().montrer().iter().all(|l| l["k"] != "unique"));
    mission(&mut p, "le-pont", 10);
    garder(&c, id, &p, "sans le mod", 6);
    assert_eq!(c.lire(id, avec.id).unwrap().etat, complet);
    // Le mod revient : son etat et son objet aussi, en un seul exemplaire.
    let r = c.reprendre(id, &exigences(&["convoi"]), false, 7).unwrap();
    assert!(r.manquent.is_empty());
    let p = Partie::ouvrir(1, &r.etat, &["mod:convoi"]);
    let k = p.campagne();
    assert_eq!((r.etat.modules["mod:convoi"].clone(), k.mods_absents.len()), (complet.modules["mod:convoi"].clone(), 0));
    assert_eq!((k.commun.uniques.len(), k.commun.uniques["mod:convoi:badge"], k.commun.missions.len()), (1, Compte::Joueur(j(1)), 1));
}

#[test]
fn le_launcher_change_un_role_hors_du_jeu_et_un_vieil_etat_ne_s_enregistre_pas() {
    let s = soir();
    let vieux = heberger(&s.a, s.id, 1, 100);
    let role = |c: &Coffre, qui: u8, r: &str| c.modifier(s.id, &json!({"k": "role", "joueur": j(qui), "role": r}), 200);
    assert_eq!(code(role(&s.b, 1, "membre")), "campagne.droit");
    let p = role(&s.a, 2, "gestionnaire").unwrap();
    assert_eq!((p.motif.as_str(), p.membres[&j(2)].role, s.a.courant(s.id).unwrap().id), ("Membres modifiés", Role::Gestionnaire, p.id));
    envoyer(&s.a, &s.b, 1, 2, p.id);
    // Le jeu reste ouvert sur l'etat d'avant : ce n'est pas une suite, il ne remplace rien.
    assert_eq!(code(s.a.enregistrer(s.id, "x", &vieux.r.instantane(), &exigences(&[]), 300)), "campagne.vieux");
    let suite = heberger(&s.a, s.id, 1, 400);
    let un = garder(&s.a, s.id, &suite, "x", 401);
    assert_eq!(garder(&s.a, s.id, &suite, "y", 404).id, un.id, "rien de neuf : le meme point");
    let ailleurs = s.a.creer("Autre", "J1", &exigences(&[]), 5).unwrap().campagne;
    assert_eq!(code(s.a.enregistrer(ailleurs, "x", &suite.r.instantane(), &exigences(&[]), 9)), "campagne.autre");
}

/// Une soiree chez J2, puis sa copie arrive chez J1.
fn soiree_chez_j2(s: &Soir, secs: u64) -> hnh_campagne::Point {
    let mut b = heberger(&s.b, s.id, 2, secs);
    mission(&mut b, &format!("m-{secs}"), 10);
    envoyer(&s.b, &s.a, 2, 1, garder(&s.b, s.id, &b, "mission réussie", secs + 10).id)
}

/// Chez J1 : le point courant, et le nombre de suites.
fn chez_j1(s: &Soir) -> (Empreinte, usize) {
    (s.a.courant(s.id).unwrap().id, s.a.branches(s.id).unwrap().len())
}

#[test]
fn la_main_passee_la_suite_d_un_ami_remplace_la_mienne_jusqu_a_ce_que_j_ecrive() {
    let s = soir();
    s.a.confier(s.id).unwrap();
    for secs in [100, 200] {
        let p = soiree_chez_j2(&s, secs);
        assert_eq!(chez_j1(&s), (p.id, 1));
    }
    // J1 heberge de nouveau : la main est revenue chez lui.
    let mut a = heberger(&s.a, s.id, 1, 300);
    mission(&mut a, "la-mienne", 10);
    let mien = garder(&s.a, s.id, &a, "mission réussie", 310);
    s.b.confier(s.id).unwrap();
    envoyer(&s.a, &s.b, 1, 2, mien.id);
    assert!(soiree_chez_j2(&s, 400).contient(&mien));
    assert_eq!(chez_j1(&s), (mien.id, 2));
}

#[test]
fn sans_passer_la_main_la_suite_d_un_ami_attend_mon_choix() {
    let s = soir();
    let mien = s.a.courant(s.id).unwrap();
    let sienne = soiree_chez_j2(&s, 100);
    assert!(sienne.contient(&mien));
    assert_eq!(chez_j1(&s), (mien.id, 2), "rien n'est remplace en silence");
    let l = s.a.branches(s.id).unwrap();
    let autre = l.iter().find(|b| !b.courante).unwrap();
    assert_eq!((autre.pointe.id, autre.ecartee, autre.a_part.as_deref()), (sienne.id, false, Some("continuée sans que tu aies passé la main")));
    // Je garde la mienne : l'autre reste a cote, et rien n'est redemande.
    s.a.choisir_branche(s.id, mien.id, j(1)).unwrap();
    assert!(s.a.branches(s.id).unwrap().iter().all(|b| b.courante != b.ecartee));
    assert_eq!(chez_j1(&s), (mien.id, 2));
    // Je change d'avis : c'est son point, tel quel, et ses suites arrivent ensuite toutes seules.
    assert_eq!(s.a.choisir_branche(s.id, sienne.id, j(1)).unwrap().id, sienne.id);
    assert_eq!(chez_j1(&s), (sienne.id, 1));
    let p = soiree_chez_j2(&s, 200);
    assert_eq!(chez_j1(&s), (p.id, 1));
}

#[test]
fn la_suite_choisie_garde_les_roles_que_son_hote_pouvait_changer() {
    let s = soir();
    let p = s.a.modifier(s.id, &json!({"k": "role", "joueur": j(2), "role": "gestionnaire"}), 50).unwrap();
    envoyer(&s.a, &s.b, 1, 2, p.id);
    let mut b = heberger(&s.b, s.id, 2, 100);
    b.entrer(3, "membre");
    let suite = envoyer(&s.b, &s.a, 2, 1, garder(&s.b, s.id, &b, "un de plus", 110).id);
    assert_eq!(chez_j1(&s), (p.id, 2));
    assert_eq!(s.a.choisir_branche(s.id, suite.id, j(1)).unwrap().id, suite.id);
    assert_eq!(campagne(&s.a, &suite).role(&j(3)), Role::Membre);
}
