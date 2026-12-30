//! Les essais de la règle, sans pilote ni carte : un faux pilote qui suit la loi mesurée, sur une minute vraie de la partie
//! du 30 déc. 2026 à 00h39, et l'attente entre deux vrais fils.

use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Instant;

use super::*;

/// 1 800 images de suite : d'un départ au suivant, l'attente du jeu avant ce départ, le vide de la carte dans l'image, la
/// porte ôtée ; trois nombres de 16 bits, en µs.
const PARTIE: &[u8] = include_bytes!("partie.bin");
/// Les deux bouts de ce que le pilote reprend, et le milieu : centièmes par image, µs au plus.
const LOIS: [(u64, u64); 3] = [(11, 1_700), (13, 1_900), (23, 2_400)];

struct Image {
    ecart: u64,
    attente: u64,
    vide: u64,
}

fn partie() -> Vec<Image> {
    let n = |b: &[u8]| u64::from(u16::from_le_bytes([b[0], b[1]]));
    PARTIE.chunks_exact(6).map(|b| Image { ecart: n(b), attente: n(&b[2..]), vide: n(&b[4..]) }).collect()
}

fn pareilles(n: u32, ecart: u64, attente: u64, vide: u64) -> Vec<Image> {
    (0..n).map(|_| Image { ecart, attente, vide }).collect()
}

struct Rejeu {
    /// Le retard ajouté à chaque image, tout avance compté ; ce que chaque départ a duré depuis celui d'avant.
    retards: Vec<u64>,
    ecarts: Vec<u64>,
    refus: u32,
}

/// Le faux jeu refait ses vraies images. Le faux pilote donne à chacune la place qu'il lui avait donnée ce jour-là, comptée
/// du départ d'avant, plus ce qu'il reprend. S'il ne retenait pas le jeu, il ne le retient pas ici non plus. Le pire des
/// cas : toute avance devient du retard, et le vide ne baisse que de `carte` µs par ms de retard.
fn rejouer(borne: u32, loi: (u64, u64), carte: u64, images: &[Image], regler: impl Fn(&mut Debut, u64) -> bool) -> (Rejeu, Conduite) {
    let mut c = Conduite::neuve(borne);
    let (mut t, mut retard, mut place) = (1_000_000u64, 0u64, 0u64);
    let mesure = Cell::new((0u64, 0u32));
    let mut r = Rejeu { retards: Vec::new(), ecarts: Vec::new(), refus: 0 };
    for i in images {
        let reprise = (retard * loi.0 / 100).min(loi.1);
        let prete = t + i.ecart.saturating_sub(i.attente);
        let mut d = Debut { prete, place, permis: true, fenetre: true, vu: (1, true), porte: 0 };
        let devant = regler(&mut d, t);
        let (limite, _) = c.tour(d, || mesure.replace((0, 0)), |_| devant);
        assert!(limite.is_none_or(|l| l > prete && l < t + 100_000), "{limite:?}");
        place = if i.attente > 500 { t + i.ecart + reprise } else { prete };
        let depart = limite.map_or(place, |l| l.min(place));
        c.avance.partir(prete, depart);
        retard = retard - reprise + (place - depart);
        r.retards.push(retard);
        r.ecarts.push(depart - t);
        t = depart;
        let (vide, vues) = mesure.get();
        mesure.set((vide + i.vide.saturating_sub(retard * carte / 1_000), vues + 1));
    }
    r.refus = c.refus;
    (r, c)
}

fn toujours(_: &mut Debut, _: u64) -> bool {
    true
}

/// Le retard ajouté, moyenne de chaque seconde (37 images), la plus haute ; et la moyenne de toutes.
fn retard(r: &Rejeu) -> (u64, u64) {
    let moyenne = |v: &[u64]| v.iter().sum::<u64>() / v.len() as u64;
    (r.retards.chunks_exact(37).map(moyenne).max().unwrap(), moyenne(&r.retards))
}

#[test]
fn absent_ou_zero_eteint() {
    for v in [None, Some(""), Some("0"), Some("non"), Some("-5"), Some("0:20"), Some("1.5")] {
        let r = Reglage::lire(v);
        assert_eq!(r.borne, 0, "{v:?}");
        assert!((0..100).all(|s| !r.allume(s * 1_000_000)), "{v:?}");
    }
    let borne = |v| Reglage::lire(Some(v)).borne;
    assert_eq!([borne("1"), borne(" on "), borne("10000"), borne("500"), borne("999999")], [15_000, 15_000, 10_000, 2_000, 20_000]);
    assert!(Reglage::lire(Some("1")).allume(0) && Reglage::lire(Some("1")).allume(u64::MAX));
    let banc = Reglage::lire(Some("10000:20"));
    assert_eq!([0, 19, 20, 39, 40, 61].map(|s| banc.allume(s * 1_000_000)), [false, false, true, true, false, true]);
}

/// La borne tient à chaque seconde d'une vraie minute, quelle que soit la vitesse à laquelle le pilote reprend, même si
/// toute avance devient du retard. Sans elle, le retard s'envole : c'est elle qui tient, pas la demande.
#[test]
fn la_borne_tient_sur_une_vraie_minute() {
    let images = partie();
    assert_eq!(images.len(), 1_800);
    for loi in LOIS {
        for borne in [5_000, 10_000, 15_000, 20_000] {
            let (r, c) = rejouer(borne, loi, 0, &images, toujours);
            let (pire, moyenne) = retard(&r);
            assert!(pire <= u64::from(borne), "{loi:?} {borne} : {pire} µs pendant une seconde");
            assert!(c.avance.compte <= borne, "{loi:?} {borne} : compte {}", c.avance.compte);
            assert!(moyenne > 1_000, "{loi:?} {borne} : {moyenne} µs, le réglage ne fait rien");
        }
    }
    let (r, _) = rejouer(1 << 30, LOIS[0], 0, &images, toujours);
    assert!(retard(&r).0 > 13_000, "sans la borne, {} µs seulement", retard(&r).0);
}

/// Les mêmes nombres qu'à la main : une image toutes les 26 ms, le jeu prêt après 18, un pilote qui reprend 10 %.
#[test]
fn les_premieres_images_comptees_a_la_main() {
    let mut a = Avance::neuve(10_000);
    a.pas = 500;
    let (mut t, mut retard) = (1_000_000, 0);
    let mut suite = Vec::new();
    for _ in 0..7 {
        let (prete, place) = (t + 18_000, t + 26_000 + retard / 10);
        let depart = a.limite().map_or(place, |l| l.min(place));
        retard = retard - retard / 10 + (place - depart);
        a.partir(prete, depart);
        a.place(place);
        suite.push((depart - t, retard, a.compte));
        t = depart;
    }
    // La première n'a pas d'image d'avant ; deux montrent que le pilote retient le jeu ; puis 500 µs d'avance par image, sur
    // la place d'avant : le pilote en ajoute 50, puis 100... qu'on ne prévoyait pas encore.
    assert_eq!(suite[..3], [(26_000, 0, 0); 3]);
    assert_eq!(suite[3], (25_500, 500, 500));
    assert_eq!(suite[4], (25_500, 1_000, 995), "500 - 50 + 550 ; le compte : 500 - 55 + 550");
    assert_eq!(suite[5], (25_550, 1_450, 1_436), "1 000 - 100 + 550 ; 995 - 109 + 550");
    assert_eq!(suite[6], (25_600, 1_850, 1_824), "1 450 - 145 + 545 ; 1 436 - 157 + 545");
}

/// À cadence égale, une fois l'avance prise : tous les départs au même intervalle. Le kit de NVIDIA cale les images qu'il
/// ajoute sur ce pas.
#[test]
fn rien_ne_balance() {
    for loi in LOIS {
        let (r, _) = rejouer(15_000, loi, 0, &pareilles(3_000, 26_000, 8_000, 4_000), toujours);
        let ecarts = &r.ecarts[2_000..];
        assert!(ecarts.iter().all(|e| e.abs_diff(26_000) <= 60), "{loi:?} : {:?}", (ecarts.iter().min(), ecarts.iter().max()));
    }
}

/// Une carte dont le vide se remplit : la demande s'arrête de monter, et la carte n'est pas noyée.
#[test]
fn la_demande_s_arrete_quand_le_vide_est_rempli() {
    let (r, c) = rejouer(20_000, LOIS[1], 1_000, &pareilles(4_000, 26_000, 8_000, 3_000), toujours);
    let (pire, _) = retard(&r);
    assert!(pire < 4_500 && c.avance.pas < PAS_US / 2, "{pire} µs, demande {}", c.avance.pas);
    let (r, c) = rejouer(20_000, LOIS[1], 0, &pareilles(600, 16_000, 3_000, 300), toujours);
    assert_eq!((retard(&r), c.avance.pas), ((0, 0), 0), "rien à remplir, rien n'est avancé");
}

/// Le processeur est le mur : le pilote ne retient jamais le jeu. Rien ne change, à l'image près, même avec du vide.
#[test]
fn rien_quand_le_processeur_est_le_mur() {
    let (r, c) = rejouer(15_000, LOIS[1], 0, &pareilles(600, 30_000, 30, 6_000), toujours);
    assert_eq!((r.retards.iter().max(), c.avance.pas, c.avance.compte), (Some(&0), 0, 0));
    assert!(r.ecarts.iter().all(|&e| e == 29_970));
}

/// Interdit (menu, chargement, génération arrêtée), fenêtre du banc éteinte, ou carte qui a de quoi faire : chaque image
/// attend sa place.
#[test]
fn chaque_garde_laisse_l_image_a_sa_place() {
    let images = partie();
    let gardes: [fn(&mut Debut, u64) -> bool; 3] = [
        |d, _| {
            d.permis = false;
            true
        },
        |d, _| {
            d.fenetre = false;
            true
        },
        |_, _| false,
    ];
    for (n, garde) in gardes.into_iter().enumerate() {
        let (r, c) = rejouer(20_000, LOIS[0], 0, &images, garde);
        assert_eq!((r.retards.iter().max(), c.avance.compte), (Some(&0), 0), "garde {n}");
        assert_eq!((c.avance.pas != 0, r.refus != 0), (n == 2, n == 2), "garde {n} : la demande ne monte que si elle peut servir");
    }
    // Un menu s'ouvre pendant que l'avance sert : dès l'image suivante, chacune attend sa place.
    let (r, c) = rejouer(10_000, LOIS[0], 0, &pareilles(2_000, 26_000, 8_000, 4_000), |d, t| {
        d.permis = t < 49_400_000;
        true
    });
    assert!(r.ecarts[1_900..].iter().all(|&e| e >= 26_000) && c.avance.compte < 60, "{:?}", c.avance);
    // Une fenêtre éteinte garde la demande : la suivante la reprend où elle était. Un changement d'état l'efface.
    let (_, c) = rejouer(10_000, LOIS[0], 0, &pareilles(2_000, 26_000, 8_000, 4_000), |d, t| {
        d.fenetre = t < 30_000_000;
        true
    });
    assert!(c.avance.pas != 0 && c.avance.compte < 60, "{:?}", c.avance);
    let (_, c) = rejouer(10_000, LOIS[0], 0, &pareilles(1_200, 26_000, 8_000, 4_000), |d, t| {
        d.vu = (1, t < 31_900_000);
        true
    });
    assert!(c.zeros == 1 && c.avance.pas <= MARCHE_US, "{:?}", c.avance);
}

#[test]
fn la_carte_a_de_quoi_faire() {
    // Le réglage qui compte est absent, ou tout est fini : le compte seul borne.
    assert!(place_devant((0, 0, 0, 0), 5) && place_devant((7, 7, 100, 26_000), 200));
    // Une image présentée, pas finie : elle le sera un pas de jeu après la dernière.
    let une = (8, 7, 1_000_000, 26_000);
    assert!(place_devant(une, 1_013_000), "13 ms devant : une demi-image juste");
    assert!(!place_devant(une, 1_012_999));
    // Deux : une image et demie et plus, jusqu'à ce que la première finisse.
    assert!(!place_devant((9, 7, 1_000_000, 26_000), 1_026_000));
    assert!(!place_devant((8, 7, 1_000_000, 0), 1_030_000), "pas connu : rien n'est avancé");
    assert!(place_devant((7, 8, 1_000_000, 26_000), 0), "lue entre deux écritures");
}

/// Trois images parties dès qu'elles étaient prêtes ne font pas oublier la place ; la quatrième, si.
#[test]
fn la_place_survit_a_trois_images_libres() {
    let mut a = Avance::neuve(10_000);
    (a.pas, a.retenues, a.ecart, a.depart) = (500, ASSEZ, 26_000, Some(1_000_000));
    let mut t = 1_000_000;
    for libres in 1..=4 {
        a.partir(t + 30_000, t + 30_000);
        a.place(t + 30_000);
        t += 30_000;
        assert_eq!(a.limite(), (libres < 4).then_some(t + 25_500), "{libres}");
    }
}

/// La demande : elle suit le vide mesuré, lentement ; sans mesure elle reste ; elle redescend quand il n'y a plus de vide.
#[test]
fn la_demande_suit_le_vide() {
    let mut a = Avance::neuve(10_000);
    let seconde = |a: &mut Avance, retenues, vide| {
        a.bilan = Bilan { images: 38, retenues, ..Bilan::default() };
        a.seconde(vide);
        a.pas
    };
    assert_eq!(seconde(&mut a, 36, None), 0, "pas de mesure, pas d'avance");
    assert_eq!([Some(4_000); 3].map(|v| seconde(&mut a, 36, v)), [200, 400, 600]);
    assert_eq!(seconde(&mut a, 36, Some(1_200)), 600, "ni trop, ni trop peu");
    assert_eq!([Some(500); 4].map(|v| seconde(&mut a, 36, v)), [400, 200, 0, 0]);
    seconde(&mut a, 36, Some(4_000));
    assert_eq!(seconde(&mut a, 18, Some(4_000)), 0, "le pilote ne retient plus le jeu");
    (a.pas, a.compte) = (600, 8_200);
    assert_eq!(seconde(&mut a, 36, Some(4_000)), 600, "à la borne, demander plus ne servirait à rien");
}

/// Le vide à remplir est celui que la porte ne fait pas, et la phrase du journal le dit.
#[test]
fn la_part_de_la_porte_est_otee() {
    let mut c = Conduite::neuve(10_000);
    c.avance.bilan = Bilan { images: 38, retenues: 36, ..Bilan::default() };
    assert_eq!(c.seconde(true, (38 * 2_400, 38), 1_100), None);
    assert_eq!((c.avance.pas, c.vide), (0, (38 * 1_300, 38)), "2,4 ms dont 1,1 à la porte : rien à demander");
    let phrases: Vec<String> = (0..60).filter_map(|_| c.seconde(true, (0, 0), 0)).collect();
    assert_eq!(phrases.len(), 2, "une ligne toutes les 30 mesures");
    assert!(phrases[0].contains("porte ôtée, 1.30 ms") && phrases[1].contains("non mesuré"), "{phrases:?}");
}

/// Entre deux vrais fils : le jeu part à l'heure dite si le sommeil dure encore, et dès qu'il finit sinon.
#[test]
fn l_attente_finit_a_l_heure_ou_avec_le_sommeil() {
    for (dure_ms, limite_ms, attendu) in [(60u64, 20u64, 20u64), (15, 200, 15), (30, 0, 0)] {
        let debut = Instant::now();
        let maintenant = move || debut.elapsed().as_micros() as u64;
        let en_vol = Arc::new(AtomicBool::new(true));
        let fil = std::thread::spawn({
            let en_vol = Arc::clone(&en_vol);
            move || {
                std::thread::sleep(Duration::from_millis(dure_ms));
                en_vol.store(false, SeqCst);
            }
        });
        attendre(limite_ms * 1_000, maintenant, || en_vol.load(SeqCst), |d| std::thread::sleep(d.min(Duration::from_millis(1))));
        let fini = maintenant() / 1_000;
        // Un PC chargé réveille en retard ; jamais en avance.
        assert!((attendu..attendu + 40).contains(&fini), "{dure_ms} {limite_ms} : {fini} ms");
        fil.join().unwrap();
    }
}
