//! Les essais de l'ambiance selon le temps : ses nombres, puis les vrais programmes sur la carte logicielle.

use super::*;

pub(super) const MIDI: u32 = 12 * 60;
/// L'heure dorée du 21 juin, et le plus long jour de l'année.
const SOIR: u32 = 20 * 60;
const JUIN: u32 = 172;

pub(super) fn un(famille: usize, minute: u32) -> Temps {
    Temps { parts: std::array::from_fn(|k| if k == famille { 1.0 } else { 0.0 }), minute, jour: JUIN }
}

/// Chaque famille à midi, au coucher du soleil et à minuit ; puis un mélange de toutes, un soir d'hiver.
fn tous_les_temps() -> Vec<Temps> {
    let mut tous: Vec<_> = (0..FAMILLES).flat_map(|f| [MIDI, SOIR, 0].map(|m| un(f, m))).collect();
    tous.push(Temps { parts: [0.2; FAMILLES], minute: 17 * 60 + 50, jour: 340 });
    tous
}

/// Un réglage, sous ce temps installé depuis longtemps.
pub(super) fn sous(temps: Temps, force: f32, scene: Mesure, mut c: Constantes) -> Constantes {
    Ambiance::posee(temps).poser(force, scene, &mut c);
    c
}

#[test]
fn le_temps_tient_dans_un_mot() {
    for temps in tous_les_temps() {
        let relu = Temps::du_mot(temps.en_un_mot()).unwrap();
        assert_eq!((relu.minute, relu.jour), (temps.minute, temps.jour));
        assert!((0..FAMILLES).all(|k| (relu.parts[k] - temps.parts[k]).abs() < 0.002), "{temps:?} {relu:?}");
    }
    assert_eq!(Temps::du_mot(0), None);
    // Le plus petit n'est pas « inconnu », et rien d'abîmé ne déborde sur le voisin.
    let rien = Temps { parts: [0.0; FAMILLES], minute: 0, jour: 0 };
    assert_eq!(Temps::du_mot(rien.en_un_mot()), Some(rien));
    let fou = Temps { parts: [f32::NAN, 9.0, -1.0, f32::INFINITY, 0.0], minute: u32::MAX, jour: u32::MAX };
    assert_eq!(Temps::du_mot(fou.en_un_mot()), Some(Temps { parts: [0.0, 1.0, 0.0, 1.0, 0.0], minute: 1_439, jour: 366 }));
}

#[test]
fn les_phrases_du_menu_tiennent_sur_une_ligne() {
    for temps in tous_les_temps().into_iter().chain([Temps { parts: [0.0; FAMILLES], minute: 1_439, jour: 1 }]) {
        for en in [false, true] {
            let phrase = temps.phrase(en);
            assert!((1..=74).contains(&phrase.chars().count()), "{} : {phrase}", phrase.chars().count());
        }
    }
    assert_eq!(un(PLUIE, 1_185).phrase(false), "Lu dans le jeu : pluie 100 %, 19 h 45, heure dorée.");
    assert_eq!(un(BRUME, 5).phrase(true), "Read in the game: mist 100 %, 0:05, night.");
}

/// Le soleil se couche tard en juin, tôt en décembre, et ni minuit ni aucune minute ne fait de marche.
#[test]
fn le_soleil_suit_l_heure_et_la_date() {
    let a = |minute, jour| Temps { parts: [0.0; FAMILLES], minute, jour }.heure();
    for (minute, jour, doree, nuit) in [
        (MIDI, JUIN, 0.0, 0.0),
        (SOIR, JUIN, 1.0, 0.0),
        (22 * 60, JUIN, 0.0, 1.0),
        (0, JUIN, 0.0, 1.0),
        (7 * 60, JUIN, 1.0, 0.0),
        (MIDI, 355, 0.0, 0.0),
        (17 * 60 + 15, 355, 1.0, 0.0),
        (SOIR, 355, 0.0, 1.0),
    ] {
        let (d, n) = a(minute, jour);
        assert!((d - doree).abs() < 0.02 && (n - nuit).abs() < 0.02, "{minute} {jour} : {d} {n}");
    }
    for jour in [1, 80, JUIN, 264, 355, 366] {
        for minute in 0..1_440 {
            let (ici, apres) = (a(minute, jour), a((minute + 1) % 1_440, jour));
            assert!((ici.0 - apres.0).abs() < 0.06 && (ici.1 - apres.1).abs() < 0.06, "{jour} {minute} : {ici:?} {apres:?}");
        }
    }
}

#[test]
fn par_tous_les_temps_le_noir_le_blanc_et_l_ordre_des_gris_restent() {
    for style in STYLES.iter().chain([&AUCUN]) {
        for scene in scenes().into_iter().step_by(4) {
            for temps in tous_les_temps() {
                for force in &FORCES[1..] {
                    let c = sous(temps, *force, scene, plein(style, scene));
                    assert!(c.ambiance());
                    let mut avant = -1.0;
                    for v in 0..=255u8 {
                        let s = etalonner(point([v; 3]), &c);
                        let clarte = vue(s)[0];
                        assert!(s.iter().all(|s| (0.0..=1.0).contains(s)), "{} {scene:?} {temps:?} {v} : {s:?}", style.nom);
                        assert!(clarte > avant - 2e-4, "{} {scene:?} {temps:?} {v} : {avant} puis {clarte}", style.nom);
                        avant = clarte;
                        if v == 0 || v == 255 {
                            assert_eq!(s.map(|s| (s * 255.0).round() as u8), [v; 3], "{} {scene:?} {temps:?}", style.nom);
                        }
                    }
                }
            }
        }
    }
}

/// Jamais une nuit bouchée : aucun temps, à aucune force, n'assombrit une scène sombre.
#[test]
fn une_scene_sombre_n_est_jamais_assombrie() {
    let lumiere = |v: u8, c: &Constantes| {
        let [r, v, b] = etalonner(point([v; 3]), c).map(vers_lumiere);
        0.2126 * r + 0.7152 * v + 0.0722 * b
    };
    for temps in tous_les_temps() {
        for force in &FORCES[1..] {
            for moyenne in [0.05, 0.15, 0.28] {
                let scene = Mesure { voile: 0.004, moyenne, haut: 0.6 };
                let sans = plein(REALISTE, scene);
                let avec = sous(temps, *force, scene, sans);
                for v in 0..=255 {
                    let (avant, apres) = (lumiere(v, &sans), lumiere(v, &avec));
                    assert!(apres > avant - 1e-4, "{temps:?} {force} {moyenne} {v} : {avant} puis {apres}");
                }
            }
        }
    }
}

/// Les peaux suivent la lumière du temps, sans tourner au vert ni au violet, et sans virer à l'orange vif.
#[test]
fn les_peaux_restent_des_peaux() {
    let scene = Mesure { voile: 0.0, moyenne: 0.5, haut: 0.95 };
    for temps in tous_les_temps() {
        let c = sous(temps, FORCES[1], scene, plein(REALISTE, scene));
        for peau in PEAUX.map(point) {
            let ([l0, s0, t0], [l1, s1, t1]) = (vue(peau), vue(etalonner(peau, &c)));
            assert!((t1 - t0).abs() < 9.0 && (l1 * s1 - l0 * s0).abs() < 0.028, "{temps:?} {peau:?} : {t0} {t1}, {s0} {s1}");
        }
    }
}

#[test]
fn une_ambiance_arrive_en_douceur() {
    const IMAGE: f32 = 1.0 / 60.0;
    // Juste allumée, elle est là : le joueur voit ce qu'il choisit.
    let mut ici = Ambiance::neuve();
    ici.avancer(Some(un(SOLEIL, MIDI)), IMAGE, false);
    assert_eq!(ici.ecart(&Ambiance::posee(un(SOLEIL, MIDI))), 0.0);
    // Un temps imposé d'un coup, l'horloge qui saute à minuit, puis plus rien de connu : aucune image ne fait de marche.
    for but in [Some(un(ORAGE, MIDI)), Some(un(BRUME, 0)), None, Some(un(SOLEIL, SOIR))] {
        let vise = but.map_or(Ambiance::neuve(), Ambiance::posee);
        let depart = ici.ecart(&vise);
        for _ in 0..15 * 60 {
            let avant = ici.copie();
            ici.avancer(but, IMAGE, false);
            assert!(ici.ecart(&avant) < 0.007 * depart + 1e-6, "{but:?}");
        }
        assert!(depart > 0.05 && ici.ecart(&vise) < 0.004 * depart, "{but:?} : {depart} puis {}", ici.ecart(&vise));
    }
    // Un gel d'une seconde ne compte que pour un dixième ; un changement de plan cache tout.
    let pluie = Ambiance::posee(un(PLUIE, MIDI));
    let depart = ici.ecart(&pluie);
    ici.avancer(Some(un(PLUIE, MIDI)), 1.0, false);
    assert!(ici.ecart(&pluie) > 0.9 * depart);
    for _ in 0..30 {
        ici.avancer(Some(un(PLUIE, MIDI)), IMAGE, true);
    }
    assert!(ici.ecart(&pluie) < 0.01 * depart);
    // Un temps inconnu ne change rien à l'image.
    let sans = plein(REALISTE, NUIT);
    assert_eq!(sous(Temps { parts: [0.0; FAMILLES], ..un(SOLEIL, 0) }, 1.0, NUIT, sans), sans);
}

/// Sans rien prendre des voisins, comme [`Constantes::seul`].
fn seul(mut c: Constantes) -> Constantes {
    c.seul();
    (c.a_air, c.a_trainee) = ([0.0; 3], 0.0);
    c
}

#[test]
pub(super) fn la_carte_et_le_processeur_sont_d_accord_par_tous_les_temps() {
    let (taille, points) = palette();
    let mut banc = Banc::neuf();
    let scene = banc.monter(taille, &points);
    let sortie = image(&banc.device, taille, RGBA).unwrap();
    let jour = Mesure { voile: 0.003, moyenne: 0.55, haut: 0.9 };
    for (style, vue) in [(&AUCUN, jour), (&STYLES[0], jour), (REALISTE, jour), (REALISTE, NUIT)] {
        for temps in tous_les_temps() {
            let c = seul(sous(temps, FORCES[2], vue, style.constantes(1.0, 0.0, vue, taille, 1, 0.0)));
            banc.passer_parmi(&scene, &sortie, &c, Some(style.realiste.is_some()));
            let rendus = banc.descendre(&sortie, taille);
            let mut plus = 0.0f32;
            for (lu, rendu) in points.iter().zip(&rendus) {
                let voulu = etalonner(point([lu[0], lu[1], lu[2]]), &c);
                plus = voulu.iter().zip(rendu).fold(plus, |plus, (v, r)| plus.max((v * 255.0 - f32::from(*r)).abs()));
                assert_eq!(lu[3], rendu[3]);
            }
            assert!(plus < if VRAIE.get() { 0.66 } else { 0.56 }, "{} {temps:?} : {plus} pas", style.nom);
        }
    }
    assert_eq!(banc.descendre(&scene, taille), points);
}

/// Une ambiance qui ne demande rien rend les mêmes points que les programmes d'avant, le bruit compris.
#[test]
fn une_ambiance_vide_rend_les_memes_points() {
    let mut banc = Banc::neuf();
    for (taille, points) in [palette(), lampe()] {
        let scene = banc.monter(taille, &points);
        let sortie = image(&banc.device, taille, RGBA).unwrap();
        for style in [&AUCUN, &STYLES[0], REALISTE] {
            let [avec, sans] = [0.5, 0.0].map(|pivot| {
                let mut c = style.constantes(1.0, LAMPES[1], NUIT, taille, 3, pas(RGBA));
                c.a_pivot = pivot;
                banc.passer_parmi(&scene, &sortie, &c, Some(style.realiste.is_some()));
                banc.descendre(&sortie, taille)
            });
            assert!(avec == sans, "{}", style.nom);
        }
    }
}

/// L'air clair de la brume : sur un aplat, chaque point a des voisins comme lui.
#[test]
fn la_brume_eclaire_l_air_devant_ce_qui_est_clair() {
    let taille = [200, 120];
    let mut banc = Banc::neuf();
    let scene_vue = Mesure { voile: 0.002, moyenne: 0.6, haut: 0.95 };
    for (rvb, plus) in [([110, 130, 140], true), ([4, 4, 4], false)] {
        let scene = banc.monter(taille, &vec![[rvb[0], rvb[1], rvb[2], 9]; 200 * 120]);
        let sortie = image(&banc.device, taille, RGBA).unwrap();
        let sans = AUCUN.constantes(0.0, 0.0, scene_vue, taille, 3, 0.0);
        let mut c = sous(un(BRUME, MIDI), 1.0, scene_vue, sans);
        // (Un aplat clair passe pour une lampe : ici, l'air seul.)
        (c.halo, c.a_trainee) = (0.0, 0.0);
        banc.passer_parmi(&scene, &sortie, &c, Some(false));
        let voulu = etalonner(point(rvb), &c);
        for rendu in banc.descendre(&sortie, taille) {
            assert!((0..3).all(|k| (f32::from(rendu[k]) - voulu[k] * 255.0).abs() < 0.75), "{rvb:?} {voulu:?} {rendu:?}");
        }
        c.a_air = [0.0; 3];
        let gain = (voulu[0] - etalonner(point(rvb), &c)[0]) * 255.0;
        assert_eq!(gain > 2.0, plus, "{rvb:?} : {gain} pas");
    }
}

/// Sous la pluie, la nuit : le sol renvoie la lampe vers le bas, rien ne change au-dessus d'elle, et les bandes de cinématique
/// restent noires.
#[test]
pub(super) fn un_sol_mouille_prolonge_les_lampes_et_les_bandes_restent_noires() {
    let (taille, points) = lampe();
    let mut banc = Banc::neuf();
    let scene = banc.monter(taille, &points);
    let sortie = image(&banc.device, taille, RGBA).unwrap();
    let mouille = sous(un(PLUIE, 0), FORCES[2], NUIT, AUCUN.constantes(0.0, LAMPES[1], NUIT, taille, 3, 0.0));
    assert!(mouille.a_trainee > 0.0);
    let [avec, sans] = [mouille.a_trainee, 0.0].map(|trainee| {
        let mut c = mouille;
        c.a_trainee = trainee;
        banc.passer_parmi(&scene, &sortie, &c, Some(false));
        banc.descendre(&sortie, taille)
    });
    let a = |image: &[[u8; 4]], x: usize, y: usize| f32::from(image[y * 640 + x][0]);
    let gains = [200, 215, 230, 245, 260].map(|y| a(&avec, 320, y) - a(&sans, 320, y));
    println!("sol mouillé, sous la lampe : {gains:?} pas de rouge en plus");
    assert!(gains[2] >= 3.0 && gains[2] > gains[4], "{gains:?}");
    // Au-dessus de la lampe et loin d'elle, au pas près de ce que l'étalement prend.
    assert!((60..170).all(|y| (0..640).all(|x| (a(&avec, x, y) - a(&sans, x, y)).abs() <= 1.0)));
    assert!((190..300).all(|y| (a(&avec, 100, y) - a(&sans, 100, y)).abs() <= 1.0));
    for image in [&avec, &sans] {
        assert!((0..48).chain(312..360).all(|y| (0..640).all(|x| image[y * 640 + x] == [0, 0, 0, 255])));
    }
}
