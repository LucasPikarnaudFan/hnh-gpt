//! HNH, essai `ordre` : le vrai chemin des annonces du tas graphique du jeu, sur la vraie carte. Chaque essai est
//! seul dans son programme, qui n'a qu'un tas :
//! `LARP_HEAP_DIRECT=1 larp_gpu-xxxx.exe heapfeed::hnh_ordre::<essai> --exact --ignored --nocapture`
use std::sync::Barrier;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

use super::direct::hnh_bandes::tests::{Hasard, MIO, Tas};
use super::*;
use crate::hnh_essais::forcer;

/// Huit fils écrivent et annoncent en même temps des endroits qui se recouvrent, l'essai s'allumant et
/// s'éteignant sans cesse : à la fin la carte a les octets du jeu, comme sans l'essai.
#[test]
#[ignore = "HNH : seul, sur la vraie carte, avec LARP_HEAP_DIRECT=1"]
fn la_carte_a_les_octets_du_jeu() {
    const FILS: usize = 8;
    let tas = Tas::neuf(8 * MIO);
    let mots = tas.jeu.len();
    for tour in 0..6usize {
        // Éteint, allumé, puis l'un et l'autre.
        forcer(Essai::Ordre, tour == 1);
        let (depart, finis) = (Barrier::new(FILS), AtomicUsize::new(0));
        let avant = feed().admission.total;
        std::thread::scope(|s| {
            for fil in 0..FILS {
                let (tas, depart, finis) = (&tas, &depart, &finis);
                s.spawn(move || {
                    let mut hasard = Hasard((tour * FILS + fil + 1) as u32);
                    depart.wait();
                    for n in 0..1_500 {
                        // De quelques octets à quelques Kio, et un gros morceau de temps en temps ; la moitié dans
                        // le même coin, où tout se touche.
                        let longueur = 1 + if n % 41 == 0 { hasard.sous(MIO / 8) } else { hasard.sous(900) };
                        let ou = if n % 2 == 0 { hasard.sous(6_000) } else { hasard.sous(mots - longueur) };
                        tas.ecrire(ou, ou + longueur, (tour * 1_000_000 + fil * 100_000 + n) as u32);
                    }
                    finis.fetch_add(1, SeqCst);
                });
            }
            let mut allume = false;
            while finis.load(SeqCst) != FILS {
                if tour > 1 {
                    allume = !allume;
                    forcer(Essai::Ordre, allume);
                }
                std::thread::sleep(Duration::from_micros(300));
            }
        });
        let apres = feed().admission.total;
        println!(
            "tour {tour} : {} annonces, {} pendant une autre, {} en ont attendu une ; {} mots faux",
            apres.calls - avant.calls,
            apres.parallel - avant.parallel,
            apres.conflicts - avant.conflicts,
            tas.faux()
        );
        assert!(apres.calls - avant.calls >= (FILS * 1_500) as u64, "écrites sur place");
        assert_eq!(tas.faux(), 0);
    }
    forcer(Essai::Ordre, false);
}

/// Banc : seul, sur la vraie carte, PC au repos, essais compilés en « release » (`compiler-essais.ps1`).
///
/// Ce qu'attend une petite annonce faite pendant qu'un autre fil en écrit une grosse ailleurs, sans l'essai et
/// avec ; puis le temps que mettent un et huit fils à annoncer 32 Mio en morceaux de 64 Kio.
#[test]
#[ignore = "banc HNH : seul, sur la vraie carte, PC au repos, avec LARP_HEAP_DIRECT=1"]
fn banc() {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask};
    const TOURS: usize = 300;
    let tas = Tas::neuf(64 * MIO);
    let milieu = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        (v[v.len() / 2], v[v.len() * 9 / 10])
    };
    // SAFETY: le fil courant.
    let coeur = |n: usize| unsafe { SetThreadAffinityMask(GetCurrentThread(), 1 << n) };
    println!("en microsecondes, médiane (9 sur 10 sous)");
    for grosse in [256 << 10, MIO, 4 * MIO, 16 * MIO] {
        let mut temps: [[Vec<f64>; 2]; 2] = Default::default();
        let (partie, fini) = (AtomicUsize::new(0), AtomicUsize::new(0));
        std::thread::scope(|s| {
            let (tas, partie, fini) = (&tas, &partie, &fini);
            let gros = s.spawn(move || {
                coeur(4);
                let mut durees = [Vec::new(), Vec::new()];
                for tour in 1..=2 * TOURS {
                    while fini.load(SeqCst) != tour - 1 {
                        std::hint::spin_loop();
                    }
                    forcer(Essai::Ordre, tour % 2 == 1);
                    let depuis = Instant::now();
                    partie.store(tour, SeqCst);
                    tas.annoncer(0, grosse / 4);
                    durees[tour % 2].push(depuis.elapsed().as_secs_f64() * 1e6);
                }
                durees
            });
            coeur(6);
            for tour in 1..=2 * TOURS {
                while partie.load(SeqCst) != tour {
                    std::hint::spin_loop();
                }
                // La grosse est bien commencée.
                let depuis = Instant::now();
                while depuis.elapsed() < Duration::from_micros(5) {
                    std::hint::spin_loop();
                }
                let ou = (32 * MIO + tour * 4_096) / 4;
                let depuis = Instant::now();
                tas.annoncer(ou, ou + 128);
                temps[0][tour % 2].push(depuis.elapsed().as_secs_f64() * 1e6);
                fini.store(tour, SeqCst);
            }
            temps[1] = gros.join().unwrap();
        });
        let [[a, l], [ga, gl]] = temps.map(|p| p.map(|mut v| milieu(&mut v)));
        println!(
            "512 octets pendant {:>6} Kio : {:.2} ({:.2}) -> {:.2} ({:.2}), {:+.1} % ; la grosse {:.1} ({:.1}) -> {:.1} ({:.1})",
            grosse >> 10, a.0, a.1, l.0, l.1, 100.0 * (l.0 / a.0 - 1.0), ga.0, ga.1, gl.0, gl.1
        );
    }
    // Loin des ouvriers, qui prennent les places paires.
    coeur(15);
    for fils in [1usize, 2, 4, 8] {
        let mut temps: [Vec<f64>; 2] = Default::default();
        for tour in 0..40 {
            forcer(Essai::Ordre, tour % 2 == 1);
            let (depart, ici) = (Barrier::new(fils + 1), &tas);
            let duree = std::thread::scope(|s| {
                for fil in 0..fils {
                    let depart = &depart;
                    s.spawn(move || {
                        coeur(2 * fil);
                        depart.wait();
                        for morceau in (fil..512).step_by(fils) {
                            ici.annoncer(morceau * 16_384, (morceau + 1) * 16_384);
                        }
                        depart.wait();
                    });
                }
                depart.wait();
                let depuis = Instant::now();
                depart.wait();
                depuis.elapsed()
            });
            temps[tour % 2].push(duree.as_secs_f64() * 1e3);
        }
        let [a, l] = temps.map(|mut v| milieu(&mut v));
        println!("32 Mio par {fils} fil(s) : {:.2} ms ({:.2}) -> {:.2} ({:.2}), {:+.1} %", a.0, a.1, l.0, l.1, 100.0 * (l.0 / a.0 - 1.0));
    }
    forcer(Essai::Ordre, false);
    assert_eq!(tas.faux(), 0);
}
