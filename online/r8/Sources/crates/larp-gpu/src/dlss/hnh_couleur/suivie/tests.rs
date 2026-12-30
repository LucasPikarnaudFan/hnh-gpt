use super::*;

/// Une flamme comme celles de la partie du 28 décembre : son rouge au plafond, un tiers de vert, presque pas de bleu.
const FLAMME: [f32; 3] = [65504.0, 21000.0, 400.0];
const NETTE: [f32; 3] = [4999.0, 1602.0, 30.0];
const ORANGE: [f32; 3] = [1.0, 0.72, 0.25];
const VERTE: [f32; 3] = [0.35, 0.95, 0.2];

fn point(passage: u32, couleurs: [[f32; 3]; 5]) -> Point {
    Point { passage, place: [1200, 640], couleurs }
}

/// L'étape nommée est la première où le point est vert, et aucune autre.
#[test]
fn la_ligne_nomme_l_etape_ou_le_rouge_se_perd() {
    let saine = [FLAMME, FLAMME, NETTE, ORANGE, ORANGE];
    let sans_rouge = [0.0, 1602.0, 30.0];
    for (etape, couleurs) in [
        (1, [FLAMME, [0.0, 21000.0, 400.0], sans_rouge, VERTE, VERTE]),
        (2, [FLAMME, FLAMME, sans_rouge, VERTE, VERTE]),
        (3, [FLAMME, FLAMME, NETTE, VERTE, VERTE]),
        (4, [FLAMME, FLAMME, NETTE, ORANGE, VERTE]),
    ] {
        let mut bilan = Bilan::neuf();
        for passage in 1..4 {
            bilan.ajouter(&[point(passage, saine), point(passage, couleurs)], 2);
        }
        let dite = bilan.ligne(0.0).expect("des flammes devenues vertes se disent tout de suite");
        assert!(dite.contains(&format!("à quelle étape : 3 ({}) ; cassés : aucun ; fondus par le DLSS : 0 ; le pire :", ETAPES[etape])), "{dite}");
        assert!(dite.contains("6 points orange vif suivis dans 3 images, dont 3 avec un programme du feu"), "{dite}");
        assert!(dite.contains(&format!("{:.3} {:.3} {:.3}", couleurs[4][0], couleurs[4][1], couleurs[4][2])), "le pire est le vert : {dite}");
    }
}

/// Un étincelle isolée sur de l'herbe, que le DLSS fond dans ses voisins ; et un point que la suite de l'image recouvre une fois :
/// ce ne sont pas des flammes vertes.
#[test]
fn un_point_fondu_ou_un_reflet_ne_crient_pas() {
    let herbe = [[8.0, 3.0, 0.5], [0.3, 0.5, 0.1], [0.3, 0.5, 0.1], [0.4, 0.55, 0.2], [0.4, 0.55, 0.2]];
    assert_eq!(point(1, herbe).sort(), Sort::Fondu);
    // Une flamme faible, elle, garde son vert quand son rouge se perd.
    assert_eq!(point(1, [[8.0, 3.0, 0.5], [0.0, 2.6, 0.4], [0.0, 2.6, 0.4], VERTE, VERTE]).sort(), Sort::Vert(1));
    let mut bilan = Bilan::neuf();
    bilan.ajouter(&[point(1, herbe), point(1, [FLAMME, FLAMME, NETTE, VERTE, VERTE])], 0);
    assert_eq!(bilan.ligne(0.0), None);
    let dite = bilan.ligne(60.0).unwrap();
    assert!(dite.contains("à quelle étape : 1 (image du jeu) ; cassés : aucun ; fondus par le DLSS : 1 ;"), "{dite}");
}

/// Tout reste orange : une ligne par minute, avec le point le plus fort.
#[test]
fn une_flamme_restee_orange_se_dit_une_fois_par_minute() {
    let mut bilan = Bilan::neuf();
    let forte = [FLAMME, FLAMME, NETTE, ORANGE, ORANGE];
    let faible = [[8.0, 3.0, 0.5], [8.0, 3.0, 0.5], [8.0, 3.0, 0.5], ORANGE, ORANGE];
    let mut dites = Vec::new();
    for s in 0..241u32 {
        bilan.ajouter(&[point(s + 1, faible), point(s + 1, forte)], 0);
        // La présentation d'après relit la même image : elle ne compte pas deux fois.
        bilan.ajouter(&[point(s + 1, forte)], 0);
        dites.extend(bilan.ligne(f64::from(s)));
    }
    assert_eq!(dites.len(), 4, "{dites:#?}");
    assert!(dites[1].contains("120 points orange vif suivis dans 60 images, dont 0 avec un programme du feu"), "{}", dites[1]);
    assert!(dites[1].contains("à quelle étape : aucun ; cassés : aucun ; fondus par le DLSS : 0 ; le plus fort : (1200, 640)"), "{}", dites[1]);
    assert!(dites[1].contains("avant le DLSS 65504.00 21000.00 400.00 > DLSS 65504.00"), "{}", dites[1]);
    assert!(dites.iter().all(|d| d.len() < 700), "{}", dites[1].len());
}

#[test]
fn un_seul_rouge_casse_par_le_dlss_se_dit_vite() {
    let mut bilan = Bilan::neuf();
    bilan.ajouter(&[point(3, [FLAMME, [f32::NAN, 9.0, 1.0], [0.0, 9.0, 1.0], VERTE, VERTE])], 1);
    let dite = bilan.ligne(5.0).unwrap();
    assert!(dite.contains("à quelle étape : aucun ; cassés : 1 (DLSS)"), "{dite}");
    assert!(dite.contains("> DLSS NaN 9.00 1.00 > netteté 0.00 9.00 1.00"), "{dite}");
    // Puis dix secondes de silence au moins, même si cela continue.
    bilan.ajouter(&[point(4, [FLAMME, [-3.0, 9.0, 1.0], FLAMME, ORANGE, ORANGE])], 1);
    assert_eq!(bilan.ligne(14.9), None);
    assert!(bilan.ligne(15.0).unwrap().contains("cassés : 1 (DLSS)"));
}

/// Un exemple d'un autre passage, ou que l'un des trois calculs n'a pas vu, n'est pas un point.
#[test]
fn seul_un_point_vu_par_les_trois_calculs_compte() {
    let mut mots = [0u32; MOTS];
    for (k, passages) in [[9, 9, 9], [9, 9, 8], [9, 8, 8], [0, 0, 0], [8, 8, 8]].into_iter().enumerate() {
        let ici = DEBUT + k * PAS;
        mots[ici..ici + 3].copy_from_slice(&passages);
        mots[ici + 8] = k as u32 | 77 << 16;
    }
    let vus: Vec<_> = points(&mots).iter().map(|p| (p.passage, p.place)).collect();
    assert_eq!(vus, [(9, [0, 77]), (8, [4, 77])]);
}
