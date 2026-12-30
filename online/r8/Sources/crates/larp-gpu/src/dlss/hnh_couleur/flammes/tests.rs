use super::*;

/// Les trois flammes de la partie du 27 décembre, et leur place dans la première liste.
const CONNUES: [&str; 3] = ["6a17862db2c70793", "9bd8ee867331df96", "ef8d349e75ba18d5"];

#[test]
fn les_listes_sont_rangees_et_sans_doublon() {
    for liste in [PARTICULES, SURFACES] {
        assert!(liste.windows(2).all(|p| p[0] < p[1]));
    }
    assert!(
        PARTICULES
            .iter()
            .all(|e| SURFACES.binary_search(e).is_err())
    );
}

#[test]
fn chaque_programme_du_feu_a_son_rang() {
    for connue in CONNUES {
        let k = rang(connue).unwrap();
        assert!(k < PARTICULES.len());
        assert_eq!(format!("{:016x}", empreinte(k)), connue);
    }
    // Un objet en feu, après les particules ; puis un programme de calcul, et ce qui n'est pas une empreinte.
    let objet = rang("469e16241b53ebae").unwrap();
    assert!(objet >= PARTICULES.len());
    assert_eq!(empreinte(objet), 0x469e_1624_1b53_ebae);
    assert_eq!(
        (rang("052a2316a03b9ba1"), rang("flamme"), rang("")),
        (None, None, None)
    );
    let tous = PARTICULES.len() + SURFACES.len();
    assert!(
        tous <= 64 * MOTS && (0..tous).all(|k| rang(&format!("{:016x}", empreinte(k))) == Some(k))
    );
}

#[test]
fn chaque_image_garde_ses_programmes_jusqu_a_la_lecture_de_ses_comptes() {
    let anneau = Anneau::neuf();
    let dessines = |image| {
        anneau
            .dessines(image)
            .map(|vus| rangs(&vus).collect::<Vec<_>>())
    };
    // Rien de prêt : rien de noté.
    anneau.noter(100, || unreachable!());
    assert_eq!(anneau.dessines(100), None);
    for image in 100..200u64 {
        anneau.preparer(image);
        // La première image n'avait pas sa place ; toutes les autres l'ont.
        assert_eq!(anneau.dessines(image).is_some(), image > 100);
        anneau.noter(image, || Some((image % 70) as usize));
        anneau.noter(image, || Some(500));
        anneau.noter(image, || Some(500));
        anneau.noter(image, || None);
        if image > 107 {
            let lue = image - 7;
            assert_eq!(
                dessines(lue),
                Some(vec![(lue % 70) as usize, 500]),
                "image {lue}"
            );
        }
    }
    // Un trou : ses images ne notent rien, et ne salissent pas les suivantes.
    anneau.noter(300, || unreachable!());
    assert_eq!(anneau.dessines(300), None);
    anneau.preparer(302);
    anneau.noter(303, || Some(1));
    assert_eq!((dessines(302), dessines(303)), (None, Some(vec![1])));
}

#[test]
fn le_journal_reste_sous_sa_part() {
    let mut rythme = Rythme::default();
    let flamme = [true, false];
    assert!(rythme.a_temps(0, 0.0) && rythme.prendre(500, flamme, 0.0));
    assert!(!rythme.a_temps(0, 9.9) && rythme.a_temps(0, 10.0));
    // L'autre sorte a son propre temps ; une ligne qui dit les deux les fait attendre toutes les deux.
    assert!(rythme.a_temps(1, 1.0) && rythme.prendre(500, [true, true], 1.0));
    assert!(!rythme.a_temps(1, 5.0) && !rythme.a_temps(0, 10.0) && rythme.a_temps(0, 11.0));
    // Une flamme sans rouge à chaque image, 45 minutes à 60 images par seconde.
    let mut lignes = 0;
    for image in 0..45 * 60 * 60 {
        let t = 10.0 + f64::from(image) / 60.0;
        if rythme.a_temps(0, t) && rythme.prendre(700, flamme, t) {
            lignes += 1;
        }
    }
    assert!(
        (100..=270).contains(&lignes) && rythme.octets < 120_000,
        "{lignes} lignes, {} octets",
        rythme.octets
    );
}

#[test]
fn la_ligne_nomme_les_programmes_et_trois_points() {
    let mut mots = [0u32; super::super::MOTS];
    // Cinq flammes sans rouge depuis le début : les trois dernières sont aux places 4, 3 et 2, modulo 3.
    mots[super::super::SANS_ROUGE] = 5;
    let point = |x: u32, y: u32, rvb: [f32; 3]| {
        [
            x | y << 16,
            rvb[0].to_bits(),
            rvb[1].to_bits(),
            rvb[2].to_bits(),
        ]
    };
    for (place, p) in [
        (1, point(812, 403, [0.0, 1.5, 0.25])),
        (0, point(9, 8, [0.0, 2.0, 0.5])),
        (2, point(7, 6, [0.0, 4.0, 1.0])),
    ] {
        let debut = super::super::EXEMPLES_SANS_ROUGE + 4 * place;
        mots[debut..debut + 4].copy_from_slice(&p);
    }
    let vue = |image, sans_rouge, casses, rangs: Option<&[usize]>| Touchee {
        image,
        sans_rouge,
        casses,
        mots,
        vus: rangs.map(vus),
    };
    let connus = CONNUES.map(|e| rang(e).unwrap());
    let mut bilan = Bilan::neuf();
    for _ in 0..90 {
        bilan.compter(false, 0, &vus(&[]));
    }
    let dite = |vue: &Touchee, bilan: &Bilan| {
        let ligne = texte(vue, bilan);
        ligne
            .strip_prefix("flammes sans rouge (HNH, couleur) : ")
            .unwrap()
            .to_owned()
    };
    assert_eq!(
        dite(&vue(48_213, 5, 0, Some(&connus)), &bilan),
        "image 48213, 5 points sans rouge : (812, 403) 0.0000 1.5000 0.2500 ; (9, 8) 0.0000 2.0000 0.5000 ; (7, 6) 0.0000 4.0000 \
         1.0000 (bleu à 17, 25, 25 % du vert) ; 0 points cassés ; depuis le début, images touchées 0 sur 90 ; aucun programme du feu n'y change rien, sans \
         doute des lampes ; dessinés dans cette image : 0 objets en feu ; 3 particules 6a17862db2c70793 9bd8ee867331df96 \
         ef8d349e75ba18d5"
    );
    // Dix images où la dernière des trois est dessinée, 200 points sans rouge dans chacune.
    for _ in 0..10 {
        bilan.compter(true, 200, &vus(&connus[2..]));
    }
    let ligne = dite(&vue(48_213, 5, 0, Some(&connus)), &bilan);
    assert!(
        ligne.contains(
            " ; depuis le début, images touchées 10 sur 100 ; les plus liés : ef8d349e75ba18d5 (touchées 10 sur 10 ; 200 points \
             par image, 0 sans lui) ; dessinés"
        ),
        "{ligne}"
    );
    // Beaucoup de programmes : les objets en feu d'abord, le reste compté ; et une ligne qui tient dans le journal.
    let beaucoup: Vec<usize> = (0..60)
        .chain(PARTICULES.len()..PARTICULES.len() + 4)
        .collect();
    let ligne = dite(&vue(1, 0, 1, Some(&beaucoup)), &bilan);
    assert!(
        ligne.contains(" 0 points sans rouge ; 1 points cassés : (0, 0)"),
        "{ligne}"
    );
    assert!(
        ligne.contains(" : 4 objets en feu ")
            && ligne.ends_with(" et 44 autres")
            && ligne.len() < 900,
        "{ligne}"
    );
    assert!(dite(&vue(1, 4, 0, None), &bilan).ends_with("programmes pas notés dans cette image"));
}

fn vus(rangs: &[usize]) -> Vus {
    let mut vus = [0; MOTS];
    for k in rangs {
        vus[k / 64] |= 1 << (k % 64);
    }
    vus
}

/// Trois minutes de jeu : des lampes vertes partout, une voiture qui brûle pendant quatre secondes, et un seul programme fautif.
#[test]
fn le_coupable_sort_parmi_les_lampes() {
    let [coupable, innocent, autre] = CONNUES.map(|e| rang(e).unwrap());
    let mut suivi = Suivi::neuf();
    let mut lignes = Vec::new();
    for image in 0..180 * 45u32 {
        let t = f64::from(image) / 45.0;
        // Les flammes de toutes les voitures : la même fumée, et le fautif seulement dans celle de la deuxième minute.
        let [brule, fautive] = [30.0, 90.0].map(|debut| (debut..debut + 4.0).contains(&t));
        let mut dessines = vec![autre];
        dessines.extend((brule || fautive).then_some(innocent));
        dessines.extend(fautive.then_some(coupable));
        let vue = Touchee {
            image: u64::from(image),
            // Les lampes : de 200 à 260 points à chaque image.
            sans_rouge: 200 + image % 61 + if fautive { 1_500 } else { 0 },
            casses: 0,
            mots: [0; super::super::MOTS],
            vus: Some(vus(&dessines)),
        };
        lignes.extend(suivi.lue(&vue, t).map(|ligne| (t, ligne)));
    }
    // Les lampes ont leur ligne au début ; ensuite plus rien jusqu'au défaut, qui en a une aussitôt et une dernière.
    let apres: Vec<_> = lignes.iter().filter(|(t, _)| *t > 30.0).collect();
    assert!(lignes.len() - apres.len() <= 3, "{lignes:#?}");
    assert_eq!(apres.len(), 2, "{lignes:#?}");
    assert!(
        (90.0..90.1).contains(&apres[0].0) && (100.0..100.1).contains(&apres[1].0),
        "{lignes:#?}"
    );
    let en_tete = format!("les plus liés : {:016x} (touchées ", empreinte(coupable));
    assert!(apres[1].1.contains(&en_tete), "{}", apres[1].1);
    assert_eq!(suivi.bilan.lies()[0], coupable);
    assert!(!suivi.bilan.lies().contains(&autre));
    // Sans un programme du feu, un vert soudain n'est rien.
    let mut suivi = Suivi::neuf();
    let vue = |vus| Touchee {
        image: 1,
        sans_rouge: 5_000,
        casses: 0,
        mots: [0; super::super::MOTS],
        vus: Some(vus),
    };
    assert_eq!(suivi.lue(&vue([0; MOTS]), 0.0), None);
    let mut suivi = Suivi::neuf();
    assert!(suivi.lue(&vue(vus(&[coupable])), 0.0).is_some());
}
