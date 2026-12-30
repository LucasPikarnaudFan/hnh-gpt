//! Les vraies images au pas du jeu : la règle, l'arrêt du kit, puis la porte sur la carte logicielle de Windows (WARP).

use super::*;
use crate::hnh_fluidite::tests::carte_logicielle;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Direct3D12::{D3D12_FENCE_FLAG_NONE, ID3D12Fence};

/// Des images (départ dans le jeu, fin sur la carte), l'une après l'autre : quand chacune part.
fn passer(pas: &mut Pas, images: impl IntoIterator<Item = (u64, u64)>) -> Vec<u64> {
    images
        .into_iter()
        .map(|(depart, finie)| {
            let partie = match pas.attendue(depart) {
                Some(heure) if finie < heure => pas.part(finie, heure),
                _ => finie,
            };
            pas.passee(depart, finie, partie);
            partie
        })
        .collect()
}

/// Un jeu qui commence une image toutes les 36 ms, et ces retards jusqu'à la fin de la carte.
fn au_pas(retards: &[u64]) -> Vec<(u64, u64)> {
    retards.iter().enumerate().map(|(i, r)| (1_000_000 + 36_000 * i as u64, 1_000_000 + 36_000 * i as u64 + r)).collect()
}

#[test]
fn le_reglage_absent_ne_demande_rien() {
    for absent in [None, Some(""), Some("0"), Some("non")] {
        assert_eq!(lire(absent), Choix::Rien, "{absent:?}");
    }
    assert_eq!((lire(Some("1")), lire(Some(" ON "))), (Choix::Tenir, Choix::Tenir));
    assert_eq!(lire(Some("Mesure")), Choix::Mesure);
}

/// En avance de 8 ms : 4 d'abord, puis 2, puis 1... En retard : tout de suite.
#[test]
fn la_moitie_de_l_avance_et_jamais_un_retard_de_plus() {
    let images = au_pas(&[70_000, 62_000, 62_000, 62_000, 75_000, 74_900, 74_500]);
    let parties = passer(&mut Pas::neuf(true), images.iter().copied());
    let retards: Vec<u64> = parties.iter().zip(&images).map(|(p, i)| p - i.0).collect();
    assert_eq!(retards, [70_000, 66_000, 64_000, 63_000, 75_000, 74_900, 74_650]);
    // La mesure seule ne retient rien.
    assert!(passer(&mut Pas::neuf(false), images.iter().copied()).iter().zip(&images).all(|(p, i)| *p == i.1));
}

/// Une image très en avance n'attend jamais plus que [`AU_PLUS_US`]. Un gel, ou une image du jeu sans images ajoutées,
/// fait tout recompter.
#[test]
fn rien_de_long_et_rien_apres_un_trou() {
    let images = au_pas(&[90_000, 60_000]);
    assert_eq!(passer(&mut Pas::neuf(true), images.iter().copied())[1], images[1].1 + AU_PLUS_US);
    // Un gel de 200 ms : ni l'image longue, ni celle d'après.
    let mut gel = au_pas(&[70_000, 70_000, 250_000, 62_000, 58_000]);
    gel[3] = (gel[2].1, gel[2].1 + 62_000);
    gel[4] = (gel[3].0 + 36_000, gel[3].0 + 36_000 + 58_000);
    let parties = passer(&mut Pas::neuf(true), gel.iter().copied());
    assert_eq!((parties[2], parties[3]), (gel[2].1, gel[3].1));
    assert_eq!(parties[4], gel[4].1 + 2_000);
    // Un menu : le kit n'ajoute rien.
    let mut pas = Pas::neuf(true);
    passer(&mut pas, au_pas(&[70_000, 70_000]));
    assert_eq!(pas.attendue(0), None);
    pas.passee(0, 1_200_000, 1_200_000);
    assert_eq!(pas.attendue(1_250_000), None);
}

/// Des retards comme ceux du jeu (une image sur cinq en retard de 4 à 12 ms, les autres à 2 ms près) : un tiers au moins
/// des écarts de plus de 5 ms disparaît, pour moins de 3 ms de retard en moyenne, et aucune image ne part avant d'être finie.
#[test]
fn moins_d_a_coups_pour_moins_de_trois_millisecondes() {
    let mut hasard = 0x2545_F491_4F6C_DD1Du64;
    let mut tirer = |sur: u64| {
        hasard ^= hasard << 13;
        hasard ^= hasard >> 7;
        hasard ^= hasard << 17;
        hasard % sur
    };
    let retards: Vec<u64> = (0..6_000)
        .map(|_| 68_000 + if tirer(5) == 0 { 4_000 + tirer(8_000) } else { tirer(4_000) })
        .collect();
    let images = au_pas(&retards);
    let mut pas = Pas::neuf(true);
    let parties = passer(&mut pas, images.iter().copied());
    assert!(parties.iter().zip(&images).all(|(p, i)| *p >= i.1 && *p <= i.1 + AU_PLUS_US));
    let gros = |heures: &[u64]| {
        let mut n = 0;
        for i in 1..heures.len() {
            n += usize::from((heures[i] - heures[i - 1]).abs_diff(images[i].0 - images[i - 1].0) > 5_000);
        }
        n
    };
    let finies: Vec<u64> = images.iter().map(|i| i.1).collect();
    assert!(gros(&parties) * 3 < gros(&finies) * 2, "{} puis {}", gros(&finies), gros(&parties));
    let retenu: u64 = parties.iter().zip(&finies).map(|(p, f)| p - f).sum();
    assert!(retenu < 3_000 * parties.len() as u64 && retenu != 0, "{} us par image", retenu / parties.len() as u64);
}

/// La ligne du journal : les écarts à la fin de la carte et à la porte, la part de ceux qui se voient.
#[test]
fn la_ligne_dit_les_deux_ecarts() {
    let retards: Vec<u64> = (0..=LIGNE as u64).map(|i| if i % 2 == 0 { 60_000 } else { 72_000 }).collect();
    let mut pas = Pas::neuf(true);
    let mut dites = Vec::new();
    for (depart, finie) in au_pas(&retards) {
        let partie = match pas.attendue(depart) {
            Some(heure) if finie < heure => pas.part(finie, heure),
            _ => finie,
        };
        dites.extend(pas.passee(depart, finie, partie));
    }
    assert_eq!(dites.len(), 1);
    assert!(dites[0].starts_with("sur 600 images"), "{}", dites[0]);
    assert!(dites[0].contains("est de 12.00 ms, 12.00 une fois sur vingt, 100.0 % au-delà de 5"), "{}", dites[0]);
    assert!(dites[0].contains("à la porte, 6.00 ms, 6.00 une fois sur vingt"), "{}", dites[0]);
    assert!(dites[0].contains("300 retenues, 3.00 ms par image"), "{}", dites[0]);
}

/// Avant l'arrêt du kit : tant que la porte n'a pas vu la dernière image, on redemande ; puis jusqu'à la fin de ses
/// images ; jamais au-delà de la limite.
#[test]
fn l_arret_attend_la_fin_des_images_jamais_plus_que_sa_limite() {
    assert_eq!(encore(1_000, 61_000, false, 0), 1_000);
    assert_eq!(encore(60_700, 61_000, false, 0), 300);
    assert_eq!(encore(61_000, 61_000, false, 0), 0);
    assert_eq!(encore(1_000, 61_000, true, 24_000), 23_000);
    assert_eq!(encore(1_000, 61_000, true, 500), 0);
    assert_eq!(encore(1_000, 61_000, true, 900_000), 60_000);
}

/// F10 l'allume et l'éteint en jeu : « Images max », rien n'est retenu et la ligne du journal repart de zéro ;
/// « Régulière », l'image suivante est déjà tenue.
#[test]
fn f10_allume_et_eteint_la_regle_en_jeu() {
    let images = au_pas(&[70_000, 62_000, 62_000, 62_000]);
    let mut pas = Pas::neuf(false);
    let mut retards = Vec::new();
    for (&(depart, finie), tenir) in images.iter().zip([true, true, false, true]) {
        let partie = match pas.regler(depart, tenir) {
            Some(heure) if finie < heure => pas.part(finie, heure),
            _ => finie,
        };
        pas.passee(depart, finie, partie);
        retards.push((partie - depart, pas.compte.finies.len()));
    }
    assert_eq!(retards, [(70_000, 0), (66_000, 1), (62_000, 1), (62_000, 1)]);
    // De « Images max » à « Régulière », en avance : la moitié tout de suite.
    let (depart, finie) = (images[3].0 + 36_000, images[3].0 + 36_000 + 58_000);
    assert_eq!(pas.regler(depart, true).map(|heure| pas.part(finie, heure)), Some(finie + 2_000));
}

/// Ce que F10 en dit, et jamais trop long pour sa fenêtre.
#[test]
fn f10_dit_ce_que_la_regle_fait() {
    assert_eq!(dire(Choix::Rien, 53, 900), None);
    assert_eq!(dire(Choix::Tenir, 53, 940).unwrap(), "Active : 52 % des images ont attendu, 0.9 ms en moyenne.");
    assert!(dire(Choix::Tenir, 0, 0).unwrap().starts_with("Demandée"));
    assert!(dire(Choix::Mesure, 0, 0).unwrap().starts_with("Mesure seule"));
    for dit in [dire(Choix::Tenir, 101, 6_000), dire(Choix::Tenir, 0, 0), dire(Choix::Mesure, 0, 0)] {
        assert!(dit.as_ref().unwrap().chars().count() <= 74, "{dit:?}");
    }
    let mut etat = Etat { vues: 0, retenues: 0, retenu_us: 0 };
    assert!((1..ETAT).all(|i| etat.noter(true, u64::from(i % 2) * 2_000).is_none()));
    assert_eq!(etat.noter(true, 0), Some((51, 1_000)));
    // Un menu, ou « Images max » : la ligne ne garde pas l'ancien compte.
    assert_eq!((etat.noter(false, 0), etat.vues), (Some((0, 0)), 0));
}

/// Le départ d'une image du jeu se retrouve par son numéro, et seulement le sien.
#[test]
fn le_depart_d_une_image_se_retrouve_par_son_numero() {
    let image = 5_000_000 + 3;
    tours()[image as usize % GARDES] = (image, 77);
    assert_eq!(depart_de(image), 77);
    assert_eq!((depart_de(image + GARDES as u64), depart_de(0)), (0, 0));
}

/// Sur la carte logicielle : un jeu régulier, des images finies tour à tour 4 et 14 ms après leur départ. Toutes
/// passent, aucune avant que sa porte soit ouverte, et l'écart avec le jeu est réduit d'un quart au moins.
#[test]
fn la_porte_rend_les_images_au_pas_du_jeu() {
    const IMAGES: u64 = 80;
    const JEU: u64 = 24_000;
    let (device, file) = carte_logicielle();
    let portier = Portier::neuf(&device).unwrap();
    // SAFETY : une barrière à nous, et une attente sans événement.
    let passee: ID3D12Fence = unsafe { device.CreateFence(0, D3D12_FENCE_FLAG_NONE) }.unwrap();
    let mut finies = Vec::new();
    let mut parties = Vec::new();
    std::thread::scope(|s| {
        s.spawn(|| portier.servir(&mut Pas::neuf(true), |n| n >= IMAGES));
        while !portier.pret() {
            std::thread::yield_now();
        }
        let debut = maintenant() + JEU;
        for i in 0..IMAGES {
            let depart = debut + i * JEU;
            let fin = depart + if i % 2 == 0 { 4_000 } else { 14_000 };
            attendre(Duration::from_micros(fin.saturating_sub(maintenant())));
            let mut numero = 0;
            portier.passer(&file, true, |n| {
                departs()[n as usize % GARDES] = (depart, true);
                numero = n;
            });
            assert_eq!(numero, i + 1);
            finies.push(maintenant());
            // SAFETY : comme ci-dessus.
            unsafe {
                file.Signal(&passee, numero).unwrap();
                passee.SetEventOnCompletion(numero, HANDLE::default()).unwrap();
            }
            parties.push(maintenant());
        }
    });
    let median = |heures: &[u64]| {
        let mut ecarts: Vec<u64> = heures.windows(2).map(|h| (h[1] - h[0]).abs_diff(JEU)).collect();
        ecarts.sort_unstable();
        ecarts[ecarts.len() / 2]
    };
    assert!(median(&parties) * 4 < median(&finies) * 3, "{} puis {} us", median(&finies), median(&parties));
    assert!(!portier.pret());
}
