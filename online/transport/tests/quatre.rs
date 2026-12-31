// SPDX-License-Identifier: GPL-3.0-or-later
//! Un hote et trois invites sur 127.0.0.1, dans un seul programme.

use hnh_online::api::*;
use hnh_online::code;
use hnh_online::reseau::{Partie, Reglages};
use hnh_online::statut::Statut;
use std::sync::Arc;
use std::time::{Duration, Instant};

const LOCAL: Reglages = Reglages { local: true, perte: 0, retard_ms: 0, silence_ms: 0 };

fn attendre(quoi: &str, secondes: u64, mut f: impl FnMut() -> bool) -> Duration {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(secondes), "attendu en vain : {quoi}");
        std::thread::sleep(Duration::from_millis(2));
    }
    t.elapsed()
}

fn heberger(r: Reglages) -> (Arc<Partie>, String) {
    let h = Partie::heberger(r).unwrap();
    attendre("le code", 5, || !h.code().is_empty());
    let c = h.code();
    (h, c)
}

fn a_quatre(r: Reglages) -> (Vec<Arc<Partie>>, String) {
    let (h, c) = heberger(r);
    let mut p = vec![h];
    for i in 1..4 {
        let g = Partie::rejoindre(&c, r).unwrap();
        attendre("une place", 8, || g.phase() == DEDANS && g.place() != 0);
        assert_eq!(g.place(), i);
        p.push(g);
    }
    attendre("les quatre presents partout", 5, || p.iter().all(|x| x.presents() == 15));
    (p, c)
}

fn etat(place: u32, t: u32) -> HnhEtat {
    HnhEtat { temps_ms: t, drapeaux: 1, pos: [place as f32 * 100.0 + t as f32, 2.0, 3.0], vitesse: [1.0, 0.0, 0.0], sante: 1000, siege: -1, ..Default::default() }
}

/// Tous posent leur position 30 fois par seconde ; chacun doit voir les trois autres avancer.
fn se_voir_bouger(p: &[Arc<Partie>], secondes: f32) {
    let debut = Instant::now();
    let mut vus = [[(0.0f32, 0u32); 4]; 4];
    let mut t = 0;
    while debut.elapsed().as_secs_f32() < secondes {
        t += 33;
        for (i, x) in p.iter().enumerate() {
            x.poser_etat(&etat(i as u32, t)).unwrap();
        }
        std::thread::sleep(Duration::from_millis(33));
        for (i, x) in p.iter().enumerate() {
            for q in (0..4).filter(|q| *q != i) {
                if let Some(e) = x.lire_etat(q as u32)
                    && e.pos[0] > vus[i][q].0
                {
                    vus[i][q] = (e.pos[0], vus[i][q].1 + 1);
                }
            }
        }
    }
    println!("avancees vues : {:?}", vus.map(|l| l.map(|v| v.1)));
    for i in 0..4 {
        for q in (0..4).filter(|q| *q != i) {
            assert!(vus[i][q].1 >= 10, "{i} ne voit pas assez bouger {q} : {}", vus[i][q].1);
        }
    }
}

fn numeros(x: &Partie, sorte: u32) -> Vec<(u32, u32)> {
    std::iter::from_fn(|| x.evenement()).filter(|e| e.sorte == sorte).map(|e| (e.de, e.numero)).collect()
}

fn message(numero: u32) -> HnhEvenement {
    HnhEvenement { sorte: 10, vers: TOUS, numero, ..Default::default() }
}

#[test]
fn quatre_joueurs_se_voient_et_les_evenements_arrivent_une_fois() {
    let (p, code) = a_quatre(LOCAL);
    println!("code ({} caracteres) : {}...", code.len(), &code[..12]);
    se_voir_bouger(&p, 2.0);
    for x in &p {
        while x.evenement().is_some() {}
    }
    for n in 0..50 {
        p[2].poser_evenement(&message(n)).unwrap();
    }
    let voulu: Vec<_> = (0..50).map(|n| (2, n)).collect();
    std::thread::sleep(Duration::from_millis(700));
    for i in [0, 1, 3] {
        assert_eq!(numeros(&p[i], 10), voulu, "chez {i}");
    }
    assert!(numeros(&p[2], 10).is_empty());
    println!("ping vu par l'hote : {} {} {} ms", p[0].ping_ms(1), p[0].ping_ms(2), p[0].ping_ms(3));

    // Un cinquieme : la partie est pleine.
    let trop = Partie::rejoindre(&code, LOCAL).unwrap();
    attendre("le refus d'un cinquieme", 5, || trop.phase() == PERDU);
    assert_eq!(trop.statut(), Statut::Pleine);

    // Un depart voulu se voit chez tous, et la place resert.
    p[1].quitter();
    let d = attendre("le depart", 3, || [0, 2, 3].iter().all(|&i| p[i].presents() == 0b1101));
    println!("depart vu partout en {d:?}");
    assert_eq!(numeros(&p[0], 12).iter().map(|x| x.0).collect::<Vec<_>>(), [1]);
    let retour = Partie::rejoindre(&code, LOCAL).unwrap();
    attendre("la place 1 redonnee", 5, || retour.phase() == DEDANS && retour.place() == 1);

    // L'hote ferme : chacun le sait.
    p[0].quitter();
    attendre("la fin", 3, || [&p[2], &p[3], &retour].iter().all(|x| x.phase() == PERDU));
    assert_eq!(p[2].statut(), Statut::HoteParti);
}

#[test]
fn un_mauvais_code_est_refuse() {
    let (h, c) = heberger(LOCAL);
    assert_eq!(Partie::rejoindre("HNH1ABC", LOCAL).err(), Some(Statut::CodeMalEcrit));
    let mut i = code::lire(&c).unwrap();
    i.secret[3] ^= 1;
    let g = Partie::rejoindre(&code::ecrire(&i), LOCAL).unwrap();
    attendre("le refus", 5, || g.phase() == PERDU);
    assert_eq!(g.statut(), Statut::CodeRefuse);
    assert_eq!(h.presents(), 1);
    assert!(h.evenement().is_none());
    h.quitter();
    attendre("l'hote coupe", 3, || h.phase() == COUPE);
}

#[test]
fn sans_l_accord_rien_ne_s_ouvre() {
    let ferme = Reglages::default();
    assert_eq!(Partie::heberger(ferme).err(), Some(Statut::InternetFerme));
    assert_eq!(Partie::rejoindre("HNH1", ferme).err(), Some(Statut::InternetFerme));
}

#[test]
fn une_coupure_ne_perd_ni_ne_double_rien() {
    let (p, _) = a_quatre(LOCAL);
    for x in &p {
        while x.evenement().is_some() {}
    }
    for n in 0..300 {
        if n % 100 == 50 {
            p[0].couper_pour_essai(1);
        }
        p[0].poser_evenement(&message(n)).unwrap();
        p[1].poser_evenement(&message(n)).unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    attendre("la reprise", 8, || p[1].phase() == DEDANS);
    std::thread::sleep(Duration::from_millis(800));
    let chez1 = numeros(&p[1], 10);
    assert_eq!(chez1, (0..300).map(|n| (0, n)).collect::<Vec<_>>());
    let chez0 = numeros(&p[0], 10);
    assert_eq!(chez0, (0..300).map(|n| (1, n)).collect::<Vec<_>>());
    let chez3 = numeros(&p[3], 10);
    assert_eq!(chez3.iter().filter(|e| e.0 == 1).count(), 300);
    assert_eq!(p[0].presents(), 15, "la place est gardee");
    p.iter().for_each(|x| x.quitter());
}

#[test]
fn avec_pertes_et_retard() {
    let (p, _) = a_quatre(Reglages { perte: 10, retard_ms: 60, ..LOCAL });
    se_voir_bouger(&p, 2.0);
    for x in &p {
        while x.evenement().is_some() {}
    }
    for n in 0..40 {
        p[3].poser_evenement(&message(n)).unwrap();
    }
    std::thread::sleep(Duration::from_millis(900));
    for i in 0..3 {
        assert_eq!(numeros(&p[i], 10), (0..40).map(|n| (3, n)).collect::<Vec<_>>(), "chez {i}");
    }
    println!("ping avec 60 ms de retard : {} ms", p[0].ping_ms(3));
    p.iter().for_each(|x| x.quitter());
}

fn vider(x: &Partie) {
    while x.evenement().is_some() {}
}

/// Chaque PC a sa propre horloge ; ce que le jeu lit est date a la sienne, et `maintenant - temps_ms` est l'age.
#[test]
fn le_temps_lu_est_a_l_horloge_du_lecteur() {
    let (p, _) = a_quatre(LOCAL);
    let debut = Instant::now();
    let depart = [5_u32, 1_000_000, u32::MAX - 1500, 77_777];
    let jeu = |i: usize| depart[i].wrapping_add(debut.elapsed().as_millis() as u32);
    let mut ages = Vec::new();
    while debut.elapsed() < Duration::from_secs(4) {
        for (i, x) in p.iter().enumerate() {
            let t = jeu(i);
            // La position dit l'heure vraie, en secondes.
            let vrai = t.wrapping_sub(depart[i]) as f32 / 1000.0;
            x.poser_etat(&HnhEtat { temps_ms: t, pos: [vrai, 0.0, 0.0], vitesse: [1.0, 0.0, 0.0], sante: 1000, ..Default::default() }).unwrap();
        }
        std::thread::sleep(Duration::from_millis(16));
        for (i, x) in p.iter().enumerate().filter(|_| debut.elapsed() > Duration::from_secs(2)) {
            for q in (0..4).filter(|q| *q != i) {
                let e = x.lire_etat(q as u32).unwrap();
                let age = jeu(i).wrapping_sub(e.temps_ms).cast_signed() as f32;
                let vrai = debut.elapsed().as_secs_f32() * 1000.0 - e.pos[0] * 1000.0;
                ages.push((age, (age - vrai).abs()));
            }
        }
    }
    let (min, max) = ages.iter().fold((f32::MAX, 0.0_f32), |m, a| (m.0.min(a.0), m.1.max(a.0)));
    let faux = ages.iter().fold(0.0_f32, |m, a| m.max(a.1));
    println!("{} lectures : age de {min} a {max} ms ; ecart avec l'age vrai, au pire : {faux:.1} ms", ages.len());
    // La 1.16.0 montrait toujours les autres 60 ms en retard au moins. Sur une bonne ligne il n'en reste que vingt.
    assert!(min >= 15.0 && max <= 160.0 && faux <= 8.0);
    p.iter().for_each(|x| x.quitter());
}

/// Le jeu ne nous appelle plus : la partie se ferme toute seule, et les autres le voient partir.
#[test]
fn un_jeu_muet_ferme_la_partie() {
    let (h, c) = heberger(Reglages { silence_ms: 1000, ..LOCAL });
    let g = Partie::rejoindre(&c, Reglages { silence_ms: 1000, ..LOCAL }).unwrap();
    let parlent = |deux: bool| {
        h.le_jeu_parle();
        if deux {
            g.le_jeu_parle();
        }
    };
    attendre("les deux", 8, || (parlent(true), h.presents() == 3 && g.presents() == 3).1);
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(1500) {
        parlent(true);
        std::thread::sleep(Duration::from_millis(16));
    }
    assert_eq!((h.phase(), g.phase()), (HOTE, DEDANS), "tant que les jeux parlent, rien ne se ferme");
    let d = attendre("l'invite muet part", 3, || (parlent(false), h.presents() == 1).1);
    println!("jeu muet : parti en {d:?} (reglage : 1 s)");
    assert_eq!((g.phase(), g.statut()), (PERDU, Statut::JeuMuet));
    assert!(d > Duration::from_millis(900));
    attendre("l'hote muet ferme aussi", 3, || h.phase() == PERDU);
}

/// Un PC s'eteint d'un coup : vu absent en 4 s environ, rien n'est perdu entre les autres. Sa place l'attend : revenu, il la retrouve.
#[test]
fn un_pc_disparait_puis_revient() {
    let (p, c) = a_quatre(LOCAL);
    p.iter().for_each(|x| vider(x));
    p[2].figer_pour_essai(true);
    let t = Instant::now();
    let mut n = 0;
    while p[0].presents() == 15 || p[1].presents() == 15 || p[3].presents() == 15 {
        for i in [0, 1, 3] {
            p[i].poser_evenement(&message(n)).unwrap();
        }
        n += 1;
        std::thread::sleep(Duration::from_millis(20));
        assert!(t.elapsed() < Duration::from_secs(6));
    }
    println!("absence vue partout en {:?}", t.elapsed());
    assert!(t.elapsed() > Duration::from_secs(3));
    // Sa place l'attend : un cinquieme ne la prend pas.
    let trop = Partie::rejoindre(&c, LOCAL).unwrap();
    attendre("le refus d'un cinquieme", 5, || trop.phase() == PERDU);
    assert_eq!(trop.statut(), Statut::Pleine);
    vider(&p[2]);
    p[2].figer_pour_essai(false);
    let d = attendre("le retour", 6, || p.iter().all(|x| x.presents() == 15 && matches!(x.phase(), HOTE | DEDANS)));
    println!("revenu en {d:?}, a la place {}", p[2].place());
    assert_eq!(p[2].place(), 2);
    let arrivees: Vec<_> = std::iter::from_fn(|| p[2].evenement()).filter(|e| e.sorte == 11).map(|e| e.de).collect();
    assert_eq!(arrivees, [2, 0, 1, 3], "sa propre arrivee d'abord : son jeu repart de rien");
    std::thread::sleep(Duration::from_millis(300));
    for i in [0, 1, 3] {
        let recus: Vec<_> = std::iter::from_fn(|| p[i].evenement()).collect();
        for j in [0, 1, 3].into_iter().filter(|j| *j != i) {
            let de_j: Vec<_> = recus.iter().filter(|e| e.sorte == 10 && e.de == j as u32).map(|e| e.numero).collect();
            assert_eq!(de_j, (0..n).collect::<Vec<_>>(), "de {j} chez {i}");
        }
        assert_eq!(recus.iter().filter(|e| e.de == 2).map(|e| e.sorte).collect::<Vec<_>>(), [12, 11], "un depart, une arrivee");
    }
    p.iter().for_each(|x| x.quitter());
}

/// Un trou de reseau de 2,5 s : personne n'est parti, et rien n'est perdu.
#[test]
fn un_trou_court_ne_se_voit_pas() {
    let (p, _) = a_quatre(LOCAL);
    p.iter().for_each(|x| vider(x));
    p[1].couper_pour_essai(0);
    p[1].figer_pour_essai(true);
    for n in 0..125 {
        p[1].poser_evenement(&message(n)).unwrap();
        p[0].poser_evenement(&message(n)).unwrap();
        std::thread::sleep(Duration::from_millis(20));
    }
    p[1].figer_pour_essai(false);
    attendre("la reprise", 6, || p[1].phase() == DEDANS);
    std::thread::sleep(Duration::from_millis(500));
    let voulu = |de| (0..125).map(|n| (de, n)).collect::<Vec<_>>();
    assert_eq!((numeros(&p[1], 10), numeros(&p[0], 10)), (voulu(0), voulu(1)));
    assert!(numeros(&p[3], 12).is_empty() && p[3].presents() == 15, "personne ne l'a vu partir");
    p.iter().for_each(|x| x.quitter());
}
