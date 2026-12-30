// SPDX-License-Identifier: GPL-3.0-or-later
use hnh_monde::Cle;
use hnh_monde::rapide::*;
use std::time::Instant;

fn j(place: u8, x: f32) -> Joueur {
    Joueur { place, pos: [x, 0.0, 0.0], regard: [1.0, 0.0, 0.0] }
}

fn objet(numero: u32) -> Objet {
    Objet { numero, pos: [(numero % 20) as f32 * 30.0 - 300.0, (numero / 20) as f32 * 30.0, 0.0], octets: 20, urgent: false }
}

fn tient(qui: u8, tour: u16, depuis_ms: u64) -> Possession {
    Possession::Tient { qui, tour, depuis_ms }
}

#[test]
fn sans_conducteur_l_hote_garde_meme_a_deux_cote_a_cote() {
    let mut p = tient(0, 0, 0);
    for pas in 0..1000u64 {
        p = proprietaire(p, None, &[0, 1], 0, pas * 50, false);
        assert_eq!(p, tient(0, 0, 0));
    }
}

#[test]
fn le_passage_se_fait_en_deux_temps_et_pas_deux_coup_sur_coup() {
    let g = [0, 1];
    assert_eq!(proprietaire(tient(0, 0, 0), Some(1), &g, 0, ENTRE_PASSAGES_MS - 1, false), tient(0, 0, 0));
    let p = proprietaire(tient(0, 0, 0), Some(1), &g, 0, 5000, false);
    assert_eq!(p, Possession::Passe { de: 0, vers: 1, tour: 1, depuis_ms: 5000 });
    assert_eq!(p.simulateur(), None);
    assert!(!p.accepte(0, 0) && !p.accepte(1, 1));
    assert_eq!(proprietaire(p, Some(1), &g, 0, 5100, false), p);
    let q = proprietaire(p, Some(1), &g, 0, 5100, true);
    assert!(q.accepte(1, 1) && !q.accepte(1, 0));
    assert_eq!(proprietaire(p, Some(1), &g, 0, 5000 + LACHER_MS, false).simulateur(), Some(1));
    // Il descend aussitot : l'objet ne repasse pas avant le delai.
    assert_eq!(proprietaire(q, None, &g, 0, 5200, false), q);
    assert_eq!(proprietaire(q, None, &g, 0, 5100 + ENTRE_PASSAGES_MS, false).simulateur(), None);
}

#[test]
fn un_depart_rend_la_main_sans_attendre() {
    assert_eq!(proprietaire(tient(1, 4, 100), None, &[0], 0, 101, false), tient(0, 5, 101));
    let p = Possession::Passe { de: 0, vers: 1, tour: 1, depuis_ms: 0 };
    assert_eq!(proprietaire(p, Some(1), &[0], 0, 10, false), tient(0, 2, 10));
    assert_eq!(proprietaire(p, Some(1), &[1], 1, 10, false), tient(1, 1, 10));
}

#[test]
fn le_budget_tient_a_quatre_avec_deux_cents_passants_et_personne_n_est_affame() {
    let joueurs = [j(1, 0.0), j(2, 30.0), j(3, -400.0)];
    let objets: Vec<_> = (0..200).map(objet).collect();
    // Un budget large, puis un budget trop petit : le lointain passe quand meme.
    for (budget, attente_max) in [(32_000u32, 5_000u64), (6_000, 15_000)] {
        for joueur in &joueurs {
            let mut i = Interet::default();
            let mut dernier = vec![0u64; 200];
            let mut octets = 0u64;
            for pas in 1..=600u64 {
                let ms = pas * 50;
                let l = i.choisir(joueur, &objets, budget, ms);
                octets += 20 * l.len() as u64;
                for n in l {
                    dernier[n as usize] = ms;
                }
                if ms > attente_max {
                    assert!(dernier.iter().all(|&t| t > 0 && ms - t <= attente_max), "budget {budget}");
                }
            }
            assert!(octets <= u64::from(budget) * 30 + 4000, "{octets} octets en 30 s pour {budget}");
        }
    }
}

#[test]
fn une_demande_n_a_qu_un_passant() {
    let mut a = Apparitions::default();
    let c = Cle::de(5, [10.0, 0.0, 0.0]);
    let (n, neuf) = a.demander(0, 1, c).unwrap();
    assert!(neuf);
    assert_eq!(a.demander(0, 1, c), Ok((n, false)));
    assert_eq!(a.demander(1, 9, c), Ok((n, false)));
    assert!(a.retirer(n));
    assert_eq!(a.demander(0, 1, c).unwrap_err().code, "apparition.finie");
    assert!(a.demander(0, 2, c).unwrap().0 > n);
    for d in 10..10 + PAR_JOUEUR_MAX as u32 {
        a.demander(2, d, None).unwrap();
    }
    assert_eq!(a.demander(2, 999, None).unwrap_err().code, "apparition.plein");
}

#[test]
fn cout_d_un_battement_a_quatre() {
    let joueurs = [j(1, 10.0), j(2, 100.0), j(3, -200.0)];
    let objets: Vec<_> = (0..200).map(objet).collect();
    let mut interets: [Interet; 3] = Default::default();
    let mut possessions = [tient(0, 0, 0); 200];
    let debut = Instant::now();
    for pas in 1..=1000u64 {
        for p in &mut possessions {
            *p = proprietaire(*p, None, &[0, 1, 2, 3], 0, pas * 50, true);
        }
        for (i, joueur) in interets.iter_mut().zip(&joueurs) {
            i.choisir(joueur, &objets, 32_000, pas * 50);
        }
    }
    let us = debut.elapsed().as_micros() / 1000;
    println!("un battement, 4 joueurs, 200 objets : {us} us (machine chargee, essai sans optimisation)");
    assert!(us < 20_000);
}
