//! Un jeu de deux fils : le calcul, et le rendu qui commence une image quand le calcul l'a finie.

use super::*;

/// Ce qui suit le rendez-vous dans un tour.
const SUITE: i64 = 3_000;

/// Les durées d'un tour, en µs : le pilote le retient, il calcule jusqu'au rendez-vous, le rendu de l'image d'avant.
#[derive(Clone, Copy)]
struct Durees {
    sommeil: i64,
    avant: i64,
    rendu: i64,
}

const VILLE: Durees = Durees { sommeil: 0, avant: 22_000, rendu: 40_000 };
/// Le pilote tient le jeu : la carte est le mur, et le calcul arrive toujours après le rendu.
const TENU: Durees = Durees { sommeil: 18_000, avant: 15_000, rendu: 20_000 };

/// Joue `tours`, avec le réglage ou sans.
fn jouer(regle: bool, tours: impl IntoIterator<Item = Durees>) -> Vec<Tour> {
    let mut d = Depart::neuf();
    let mut fini = 1_000_000;
    tours
        .into_iter()
        .map(|t| {
            let pret = fini + t.sommeil;
            let debut = if regle { d.partir(pret) } else { pret };
            assert!((pret..=pret + AU_PLUS).contains(&debut));
            let arrive = debut + t.avant;
            let libre = arrive.max(fini + t.rendu);
            fini = libre + SUITE;
            let tour = Tour { debut, arrive, libre, fini };
            d.finir(tour);
            tour
        })
        .collect()
}

fn attente(t: &Tour) -> i64 {
    t.libre - t.arrive
}

fn moyenne(tours: &[Tour]) -> i64 {
    tours.iter().map(attente).sum::<i64>() / tours.len() as i64
}

/// Des durées qui bougent comme dans une partie : jusqu'à `de` µs en plus ou en moins.
fn hasard(graine: u32) -> impl FnMut(i64) -> i64 {
    let mut h = graine;
    move |de| {
        h ^= h << 13;
        h ^= h >> 17;
        h ^= h << 5;
        i64::from(h % (2 * de as u32 + 1)) - de
    }
}

#[test]
fn quand_le_pilote_tient_le_jeu_rien_ne_bouge() {
    let mut h = hasard(7);
    let tours: Vec<Durees> =
        (0..2_000).map(|_| Durees { sommeil: TENU.sommeil + h(4_000), avant: TENU.avant + h(2_000), ..TENU }).collect();
    let (sans, avec) = (jouer(false, tours.clone()), jouer(true, tours));
    assert!(sans.iter().zip(&avec).all(|(a, b)| a.debut == b.debut));
}

#[test]
fn dans_une_ville_chargee_l_attente_passe_avant_les_touches() {
    let (sans, avec) = (jouer(false, [VILLE; 60]), jouer(true, [VILLE; 60]));
    assert_eq!(moyenne(&sans[1..]), 18_000);
    assert!(avec[20..].iter().all(|t| attente(t) == MARGE), "il reste {}", moyenne(&avec[20..]));
    // Pas une image de moins : tous les tours finissent à la même heure.
    assert!(sans.iter().zip(&avec).all(|(a, b)| a.fini == b.fini));
}

#[test]
fn des_durees_qui_bougent_ne_coutent_presque_rien() {
    for graine in [1, 77, 4_242] {
        let mut h = hasard(graine);
        let tours: Vec<Durees> = (0..5_000)
            .map(|_| Durees { sommeil: 0, avant: VILLE.avant + h(2_000), rendu: VILLE.rendu + h(3_000) })
            .collect();
        let (sans, avec) = (jouer(false, tours.clone()), jouer(true, tours));
        let (a, b) = (sans[4_999].fini - sans[0].debut, avec[4_999].fini - avec[0].debut);
        assert!((b - a) * 200 < a, "{} pour mille d'images en moins", (b - a) * 1_000 / a);
        assert!(moyenne(&avec) * 3 < moyenne(&sans), "{} au lieu de {}", moyenne(&avec), moyenne(&sans));
    }
}

#[test]
fn le_depart_glisse_sans_saut() {
    let avec = jouer(true, [VILLE; 60]);
    let ecarts: Vec<i64> = avec.windows(2).map(|w| w[1].debut - w[0].debut).collect();
    assert!(ecarts[1..].windows(2).all(|w| (w[1] - w[0]).abs() <= MONTE), "{ecarts:?}");
}

#[test]
fn une_scene_soudain_legere_ne_reste_pas_retenue() {
    let legere = Durees { rendu: 16_000, avant: 14_000, ..VILLE };
    let tours = || [VILLE; 40].into_iter().chain([legere; 40]);
    let (sans, avec) = (jouer(false, tours()), jouer(true, tours()));
    // Trois tours trop tard au plus, chacun pas plus long que ceux d'avant, puis plus rien.
    let retard = |i: usize| (avec[i].fini - avec[i - 1].fini) - (sans[i].fini - sans[i - 1].fini);
    assert!((40..43).all(|i| avec[i].fini - avec[i - 1].fini <= avec[39].fini - avec[38].fini));
    assert!((43..80).all(|i| retard(i) <= 0), "{:?}", (40..80).map(retard).collect::<Vec<_>>());
}

#[test]
fn un_calcul_long_ne_coute_qu_une_fois() {
    let mut tours = [VILLE; 60];
    tours[30].avant = 41_000;
    let (sans, avec) = (jouer(false, tours), jouer(true, tours));
    let perdu = avec[59].fini - sans[59].fini;
    assert!((1..=17_000).contains(&perdu), "{perdu}");
    assert!(avec[31..].iter().all(|t| attente(t) > 0));
}

#[test]
fn un_seul_tour_qui_attend_ne_suffit_pas() {
    let mut tours = [TENU; 40];
    tours[20] = Durees { sommeil: 0, ..TENU };
    let (sans, avec) = (jouer(false, tours), jouer(true, tours));
    assert_eq!(attente(&sans[20]), 5_000);
    assert!(sans.iter().zip(&avec).all(|(a, b)| a.debut == b.debut));
}

#[test]
fn jamais_plus_que_la_borne() {
    let lente = Durees { sommeil: 0, avant: 2_000, rendu: 150_000 };
    let avec = jouer(true, [lente; 60]);
    let retenue = avec[59].debut - avec[58].fini;
    assert_eq!(retenue, AU_PLUS);
}

#[test]
fn un_trou_ou_des_heures_fausses_font_tout_oublier() {
    let plein = || {
        let mut d = Depart::neuf();
        let mut fini = 0;
        for _ in 0..20 {
            let debut = d.partir(fini);
            let t = Tour { debut, arrive: debut + 22_000, libre: fini + 40_000, fini: fini + 43_000 };
            d.finir(t);
            fini = t.fini;
        }
        assert!(d.partir(fini) > fini + 10_000, "le réglage sert");
        (d, fini)
    };
    // Un chargement de deux secondes.
    let (mut d, fini) = plein();
    let t = Tour { debut: fini + 2_000_000, arrive: fini + 2_010_000, libre: fini + 2_020_000, fini: fini + 2_030_000 };
    assert_eq!(d.finir(t), Suite::Oublie);
    assert_eq!(d.partir(t.fini), t.fini);
    // Des heures qui ne sont pas celles de ce tour, dans tous les sens.
    for (arrive, libre) in [(-1, 5_000), (6_000, 5_000), (5_000, 90_000), (i64::MIN, 0), (0, i64::MAX)] {
        let (mut d, fini) = plein();
        let au = |x: i64| if x.unsigned_abs() > 1 << 40 { x } else { fini + x };
        let t = Tour { debut: fini, arrive: au(arrive), libre: au(libre), fini: fini + 43_000 };
        assert_eq!(d.finir(t), Suite::Oublie, "{arrive} {libre}");
        assert_eq!(d.partir(fini + 43_000), fini + 43_000);
    }
    // Un tour prêt avant la fin de celui d'avant : une horloge qui recule.
    let (d, fini) = plein();
    assert_eq!(d.partir(fini - 1), fini - 1);
}

/// Chaque règle seule, à la µs près. Des tours donnés un à un : leur départ, compté depuis la fin de celui d'avant, et leur
/// attente ; puis un tour prêt `pret` après le dernier. Rend quand il part.
#[test]
fn chaque_regle_a_la_microseconde() {
    let part = |tours: &[(i64, i64)], pret: i64| {
        let (mut d, mut fini) = (Depart::neuf(), 1_000_000);
        d.finir(Tour { debut: 970_000, arrive: 990_000, libre: 990_000, fini });
        for &(depart, attente) in tours {
            let arrive = fini + depart + 10_000;
            let t = Tour { debut: fini + depart, arrive, libre: arrive + attente, fini: arrive + attente + SUITE };
            d.finir(t);
            fini = t.fini;
        }
        d.partir(fini + pret) - fini
    };
    // La plus petite des places, celle d'un tour arrivé trop tard comprise, moins la marge ; jamais avant d'être prêt.
    let tours = [(8_000, 3_000), (8_000, 6_000), (8_000, 4_000), (9_000, 0)];
    assert_eq!(part(&tours, 0), 9_000 - RECUL - MARGE);
    assert_eq!(part(&tours, 12_000), 12_000);
    // Quatre tours, pas un de plus ni de moins.
    assert_eq!(part(&[(2_000, 1_000), (8_000, 3_000), (8_000, 3_000), (8_000, 3_000), (8_000, 3_000)], 0), 11_000 - MARGE);
    assert_eq!(part(&[(8_000, 3_000); 3], 0), 0);
    // Un seul qui a attendu, ou d'autres trop vieux : rien.
    assert_eq!(part(&[(8_000, 0), (8_000, 0), (8_000, 3_000), (8_000, 0)], 0), 0);
    assert_eq!(part(&[(8_000, 3_000), (8_000, 3_000), (8_000, 3_000), (8_000, 3_000), (8_000, 0), (8_000, 0), (8_000, 0)], 0), 0);
    // Il ne glisse que d'un pas, depuis le dernier départ ou depuis celui que le pilote choisit.
    assert_eq!(part(&[(0, 20_000); 4], 0), MONTE);
    assert_eq!(part(&[(0, 20_000); 4], 5_000), 5_000 + MONTE);
}
