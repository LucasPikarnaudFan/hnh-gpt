use super::*;

/// Une scène dont la géométrie donne la réponse exacte (`atelier/flou-dlss/reference_mouvement.py --rust`), en 1968 x 1104 à trente
/// images par seconde. La matrice est celle du jeu, tremblement compris.
struct Scene {
    nom: &'static str,
    avant: [f32; 16],
    point: [f32; 2],
    profondeur: f32,
    normale: [f32; 3],
    /// La distance, puis le déplacement de l'objet reflété, maintenant moins avant.
    reflet: [f32; 4],
    surface: [f32; 2],
    normale_avant: [f32; 3],
    exact: [f32; 2],
}

#[rustfmt::skip]
#[allow(clippy::excessive_precision)]
const SCENES: [Scene; 12] = [
    Scene { nom: "image fixe", avant: [0.0272092118, 0.121073642, 0.0, 0.998550517, -1.35404158, 0.00242179576, 0.0, 0.0199736736, -6.24240306e-06, 2.41117453, 0.0, -0.0499791693, 0.0, 0.0, 0.1, 0.0], point: [1200.5, 700.5], profondeur: 9.0, normale: [0.0499376169, 0.0, 0.998752339], reflet: [12.0, 0.0, 0.0, 0.0], surface: [0.0, -1.13686838e-13], normale_avant: [0.0499376169, 0.0, 0.998752339], exact: [0.0, -1.13686838e-13] },
    Scene { nom: "voiture garee, vue dans la route, camera de cote", avant: [0.0269436301, 0.120031982, 0.0, 0.998550517, -1.35404689, 0.00240095978, 0.0, 0.0199736736, 7.05041844e-06, 2.41122667, 0.0, -0.0499791693, -0.406214067, 0.000720287934, 0.1, 0.00599210207], point: [1100.5, 800.5], profondeur: 6.0, normale: [0.0, 0.0, 1.0], reflet: [2.1, 0.0, 0.0, 0.0], surface: [-66.668734, -0.314458943], normale_avant: [0.0, 0.0, 1.0], exact: [-49.661482, -0.234240193] },
    Scene { nom: "lampadaire dans la route, camera a 20 m/s", avant: [0.0266696274, 0.120348162, 0.0, 0.998550517, -1.35405237, 0.00240728421, 0.0, 0.0199736736, 2.07647264e-05, 2.41121084, 0.0, -0.0499791693, 0.0177797516, 0.0802321078, 0.1, 0.665700345], point: [700.5, 760.5], profondeur: 7.5, normale: [0.0, 0.0, 1.0], reflet: [19.0, 0.0, 0.0, 0.0], surface: [25.2879075, -22.4344094], normale_avant: [0.0, 0.0, 1.0], exact: [7.78164307, -6.9035592] },
    Scene { nom: "voiture suivie, vue dans la route", avant: [0.0275675391, 0.120552212, 0.0, 0.998550517, -1.35403441, 0.00241136577, 0.0, 0.0199736736, -2.41772997e-05, 2.41120063, 0.0, -0.0499791693, 0.0183783594, 0.0803681416, 0.1, 0.665700345], point: [980.5, 850.5], profondeur: 5.5, normale: [0.0, 0.0, 1.0], reflet: [2.3, 0.666666667, 0.0, 0.0], surface: [3.25954512, -39.4287237], normale_avant: [0.0, 0.0, 1.0], exact: [0.0, 0.0] },
    Scene { nom: "carrosserie de la voiture suivie, facade derriere", avant: [0.0269301279, 0.120896863, 0.0, 0.998550517, -1.35404716, 0.00241825969, 0.0, 0.0199736736, 7.72622553e-06, 2.41118338, 0.0, -0.0499791693, 0.0179534186, 0.0805979084, 0.1, 0.665700345], point: [860.5, 690.5], profondeur: 8.0, normale: [-0.842151921, 0.336860768, 0.421075961], reflet: [35.0, 0.0, 0.0, 0.0], surface: [0.0, 0.0], normale_avant: [-0.842151921, 0.336860768, 0.421075961], exact: [-12.9285595, -13.4626869] },
    Scene { nom: "la meme dans un virage (1 degre par image)", avant: [0.00313780477, 0.119819851, 0.0, 0.998747022, -1.35431133, 0.00030514677, 0.0, 0.00254352201, 1.55748042e-05, 2.41123847, 0.0, -0.0499791693, 0.214811494, 0.0796677284, 0.1, 0.664062806], point: [860.5, 690.5], profondeur: 8.0, normale: [-0.842151921, 0.336860768, 0.421075961], reflet: [35.0, 0.0, 0.0, 0.0], surface: [0.0, 0.0], normale_avant: [-0.836144626, 0.351507041, 0.421075961], exact: [1.88321567, -6.47265213] },
    Scene { nom: "voiture d'en face (20 m/s), facade", avant: [0.0269585052, 0.120512675, 0.0, 0.998550517, -1.35404659, 0.00241057492, 0.0, 0.0199736736, 6.30589292e-06, 2.41120261, 0.0, -0.0499791693, 0.0179723368, 0.0803417834, 0.1, 0.665700345], point: [600.5, 640.5], profondeur: 18.0, normale: [-0.842151921, -0.421075961, 0.336860768], reflet: [25.0, 0.0, 0.0, 0.0], surface: [28.2507733, -10.6881674], normale_avant: [-0.842151921, -0.421075961, 0.336860768], exact: [0.946764389, 5.7425796] },
    Scene { nom: "voiture doublee (14 m/s), facade", avant: [0.027118486, 0.120339806, 0.0, 0.998550517, -1.35404339, 0.00240711708, 0.0, 0.0199736736, -1.70142095e-06, 2.41121126, 0.0, -0.0499791693, 0.0180789907, 0.0802265375, 0.1, 0.665700345], point: [1500.5, 660.5], profondeur: 9.0, normale: [-0.282216261, 0.940720868, 0.188144174], reflet: [14.0, 0.0, 0.0, 0.0], surface: [-10.6329481, -3.80303168], normale_avant: [-0.282216261, 0.940720868, 0.188144174], exact: [-27.4711892, -7.52651535] },
    Scene { nom: "camera fixe, voiture qui traverse", avant: [0.0274009268, 0.119855541, 0.0, 0.998550517, -1.35403774, 0.00239743049, 0.0, 0.0199736736, -1.58380656e-05, 2.4112355, 0.0, -0.0499791693, 0.0, 0.0, 0.1, 0.0], point: [1300.5, 640.5], profondeur: 12.0, normale: [-0.920574618, 0.276172385, 0.276172385], reflet: [20.0, 0.0, 0.0, 0.0], surface: [44.6530973, 0.103391237], normale_avant: [-0.920574618, 0.276172385, 0.276172385], exact: [0.691241703, 1.56890385] },
    Scene { nom: "camera a 20 m/s, voiture qui traverse (limite)", avant: [0.0267304429, 0.120873858, 0.0, 0.998550517, -1.35405115, 0.00241779953, 0.0, 0.0199736736, 1.77208048e-05, 2.41118453, 0.0, -0.0499791693, 0.0178202953, 0.0805825718, 0.1, 0.665700345], point: [1300.5, 640.5], profondeur: 12.0, normale: [-0.920574618, 0.276172385, 0.276172385], reflet: [20.0, 0.0, 0.0, 0.0], surface: [27.0628461, -8.06376092], normale_avant: [-0.920574618, 0.276172385, 0.276172385], exact: [-5.29803092, -1.66295337] },
    Scene { nom: "camera qui pivote pour suivre une voiture qui passe", avant: [-0.0138118633, 0.120352692, 0.0, 0.998700323, -1.35424452, -0.00120356704, 0.0, -0.00998733615, 1.34588801e-05, 2.41121152, 0.0, -0.0499791693, 0.0, 0.0, 0.1, 0.0], point: [1000.5, 600.5], profondeur: 13.0, normale: [-0.920574618, 0.276172385, 0.276172385], reflet: [20.0, 0.0, 0.0, 0.0], surface: [1.14023853, -0.0265100859], normale_avant: [-0.920574618, 0.276172385, 0.276172385], exact: [-37.3461929, 1.74421612] },
    Scene { nom: "rien de touche", avant: [0.0266096693, 0.1214042, 0.0, 0.998550517, -1.35405357, 0.0024284078, 0.0, 0.0199736736, 2.37657294e-05, 2.41115799, 0.0, -0.0499791693, 0.0177397796, 0.0809361333, 0.1, 0.665700345], point: [700.5, 760.5], profondeur: 7.5, normale: [0.0, 0.0, 1.0], reflet: [10000.0, 0.0, 0.0, 0.0], surface: [25.2879075, -22.4344094], normale_avant: [0.0, 0.0, 1.0], exact: [25.2879075, -22.4344094] },
];

const TAILLE: [f32; 2] = [1968.0, 1104.0];
const PLANS: [f32; 2] = [0.1, 8000.0];

/// La vue de maintenant, la même pour toutes les scènes : 1,6 m au-dessus de la route, un peu tournée et penchée.
fn vue() -> View {
    let view_to_world = [
        [0.019_998_667, -0.999_8, 0.0, 0.0],
        [0.049_969_174, 0.000_999_516_7, 0.998_750_26, 0.0],
        [-0.998_550_5, -0.019_973_674, 0.049_979_17, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    View { world_to_view: [[0.0; 4]; 4], view_to_world, position: [0.0; 3], scale: [1.354_314_9, 2.414_213_6] }
}

/// Les deux caméras comme le jeu les range : celle de maintenant (la vue ci-dessus), puis celle d'avant.
fn deux(avant: &[f32; 16]) -> [f32; 32] {
    let View { view_to_world: [droite, haut, arriere, _], scale: [sx, sy], .. } = vue();
    std::array::from_fn(|i| match (i / 4, i % 4) {
        (4.., _) => avant[i - 16],
        (3, 2) => PLANS[0],
        (3, _) | (_, 2) => 0.0,
        (l, 0) => droite[l] * sx,
        (l, 1) => haut[l] * sy,
        (l, _) => -arriere[l],
    })
}

fn cameras(avant: &[f32; 16]) -> Cameras {
    Cameras::de(&vue(), &deux(avant), PLANS, true).unwrap()
}

fn ecart(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// La formule du programme de carte, redite en Rust. Le vrai programme, lui, a tourné contre les mêmes scènes sur la carte logicielle de
/// Windows : `atelier/flou-dlss/rejoue_passe.py`.
fn vecteur(c: &Cameras, s: &Scene, touche: [f32; 4], normale_avant: [f32; 3]) -> [f32; 2] {
    let d = if touche[0] == -1.0 { 0.0 } else { touche[0].abs() };
    if !(touche.iter().all(|a| a.is_finite()) && d > 0.0 && d < 9999.0) {
        return s.surface;
    }
    let plus = |a: [f32; 3], b: [f32; 3], k: f32| -> [f32; 3] { std::array::from_fn(|i| a[i] + k * b[i]) };
    let reflete = |v: [f32; 3], n: [f32; 3]| plus(v, n, -2.0 * point(&v, &n));
    let place = |q: [f32; 2]| [2.0 * q[0] / TAILLE[0] - 1.0, 1.0 - 2.0 * q[1] / TAILLE[1]];
    let vu_avant = |p: [f32; 3]| c.avant.map(|l| point(&l, &p) + l[3]);
    let ecran = |v: [f32; 3]| [(0.5 + 0.5 * v[0] / v[2]) * TAILLE[0], (0.5 - 0.5 * v[1] / v[2]) * TAILLE[1]];
    let n = s.normale;
    let [ex, ey] = place(s.point);
    let lieu: [f32; 3] = std::array::from_fn(|i| s.profondeur * (ex * c.rayon[0][i] + ey * c.rayon[1][i] + c.rayon[2][i]));
    let r = reflete(lieu.map(|a| a / point(&lieu, &lieu).sqrt()), n);
    let la_avant = [s.point[0] + s.surface[0], s.point[1] + s.surface[1]];
    let fixe = vu_avant(lieu);
    let (mut lieu_avant, mut n_avant) = (lieu, n);
    if fixe[2] <= 0.0 || ecart(ecran(fixe), la_avant) > 0.25 + s.surface[0].hypot(s.surface[1]) / 256.0 {
        let [ax, ay] = place(la_avant);
        let [x, y, w] = c.avant;
        let rayon: [f32; 3] = std::array::from_fn(|i| w[i] + ax * c.par[0] * x[i] + ay * c.par[1] * y[i]);
        let but = plus(lieu, c.pas, 1.0);
        let suivi = plus(c.pas, croix(&c.tour, &lieu), 1.0);
        let (rr, rs, ss) = (point(&rayon, &rayon), point(&rayon, &suivi), point(&suivi, &suivi));
        let (rb, sb) = (point(&rayon, &but), point(&suivi, &but));
        let det = rr * ss - rs * rs;
        let part = if ss < 1e-6 {
            0.0
        } else if det > 1e-4 * rr * ss {
            ((rr * sb - rs * rb) / det).clamp(-3.0, 3.0)
        } else {
            1.0
        };
        let mut loin = (rb - part * rs) / rr;
        let reste = plus(plus(but, rayon, -loin), suivi, -part);
        if point(&reste, &reste).sqrt() > 0.02 + 0.002 * s.profondeur {
            loin = fixe[2];
        }
        lieu_avant = plus(rayon.map(|a| a * loin), c.pas, -1.0);
        let tour = plus(normale_avant, n, -1.0);
        if point(&normale_avant, &n) > 0.95 && point(&tour, &tour).sqrt() > 0.0006 {
            n_avant = normale_avant;
        }
    }
    let objet = plus(plus(lieu, r, d), [touche[1], touche[2], touche[3]], -1.0);
    let image = plus(lieu_avant, reflete(plus(objet, lieu_avant, -1.0), n_avant), 1.0);
    let [x, y] = ecran(vu_avant(image));
    [x - s.point[0], y - s.point[1]]
}

fn scene(nom: &str) -> &'static Scene {
    static TABLE: [Scene; 12] = SCENES;
    TABLE.iter().find(|s| s.nom == nom).unwrap()
}

#[test]
fn chaque_reflet_est_retrouve_a_sa_place_d_avant() {
    for s in &SCENES {
        let loin = ecart(vecteur(&cameras(&s.avant), s, s.reflet, s.normale_avant), s.exact);
        assert!(loin < 0.2, "{} : {loin} point(s) a cote", s.nom);
    }
}

#[test]
fn oublier_l_objet_reflete_se_voit() {
    let s = scene("voiture suivie, vue dans la route");
    let oublie = vecteur(&cameras(&s.avant), s, [s.reflet[0], 0.0, 0.0, 0.0], s.normale_avant);
    assert!(ecart(oublie, s.exact) > 10.0, "l'essai ne voit plus l'oubli de l'objet reflete : {oublie:?}");
    // À l'envers, c'est deux fois pire : le sens (maintenant moins avant) compte aussi.
    let [d, x, y, z] = s.reflet;
    assert!(ecart(vecteur(&cameras(&s.avant), s, [d, -x, -y, -z], s.normale_avant), s.exact) > 20.0);
}

#[test]
fn oublier_que_la_surface_tourne_se_voit() {
    let s = scene("la meme dans un virage (1 degre par image)");
    assert!(ecart(vecteur(&cameras(&s.avant), s, s.reflet, s.normale), s.exact) > 10.0);
}

#[test]
fn rien_touche_garde_le_vecteur_de_la_surface() {
    let s = scene("voiture suivie, vue dans la route");
    let c = cameras(&s.avant);
    for d in [10000.0, -10000.0, -1.0, 0.0, f32::NAN, f32::INFINITY] {
        assert_eq!(vecteur(&c, s, [d, 5.0, 5.0, 5.0], s.normale_avant), s.surface);
    }
    // Toute autre distance se lit sans son signe, comme dans la passe du jeu.
    let [d, x, y, z] = s.reflet;
    assert_eq!(vecteur(&c, s, [-d, x, y, z], s.normale_avant), vecteur(&c, s, s.reflet, s.normale_avant));
}

#[test]
fn le_tremblement_de_la_camera_ne_change_rien() {
    for s in &SCENES {
        let mut tremble = s.avant;
        for ligne in tremble.chunks_exact_mut(4) {
            ligne[0] += 0.004 * ligne[3];
            ligne[1] -= 0.007 * ligne[3];
        }
        let [a, b] = [&s.avant, &tremble].map(|m| vecteur(&cameras(m), s, s.reflet, s.normale_avant));
        assert!(ecart(a, b) < 0.05, "{} : {a:?} puis {b:?}", s.nom);
    }
}

#[test]
fn la_distance_suit_les_plans_du_jeu() {
    let camera = deux(&SCENES[0].avant);
    for (inversee, au_bout) in [(true, 0.0), (false, 1.0)] {
        let c = Cameras::de(&vue(), &camera, PLANS, inversee).unwrap();
        let distance = |z: f32| c.loin[0] / (z + c.loin[1]);
        assert!((distance(1.0 - au_bout) / PLANS[0] - 1.0).abs() < 0.01 && (distance(au_bout) / PLANS[1] - 1.0).abs() < 0.01);
        assert!(distance(au_bout) > c.fond, "le bout du monde est le ciel");
        assert_eq!(Cameras::de(&vue(), &camera, [PLANS[1], PLANS[0]], inversee), Ok(c), "l'ordre des plans ne compte pas");
    }
}

#[test]
fn une_camera_douteuse_est_refusee() {
    let bon = SCENES[2].avant;
    let essai = |change: &dyn Fn(&mut [f32; 16])| {
        let mut m = bon;
        change(&mut m);
        Cameras::de(&vue(), &deux(&m), PLANS, true).is_err()
    };
    assert!(!essai(&|_| ()));
    assert!(essai(&|m| *m = [0.0; 16]));
    assert!(essai(&|m| m[5] = f32::NAN));
    assert!(essai(&|m| m[3] += 0.5));
    // Une caméra d'un autre endroit (cent mètres) ou qui regarde ailleurs n'est pas celle de l'image d'avant.
    assert!(essai(&|m| m[15] += 100.0));
    let autre = View { view_to_world: [vue().view_to_world[1], vue().view_to_world[2], vue().view_to_world[0], [0.0; 4]], ..vue() };
    assert!(Cameras::de(&autre, &deux(&bon), PLANS, true).is_err());
    for plans in [[0.0, 0.0], [0.1, 0.1], [0.1, f32::INFINITY], [f32::NAN, f32::NAN]] {
        assert!(Cameras::de(&vue(), &deux(&bon), plans, true).is_err(), "{plans:?}");
    }
}

#[test]
fn une_vue_qui_n_est_pas_celle_de_maintenant_est_refusee() {
    // La caméra a tourné de deux degrés et la vue notée serait encore l'ancienne.
    let mut camera = deux(&SCENES[2].avant);
    let bonne = Cameras::de(&vue(), &camera, PLANS, true).unwrap();
    let (s, c) = 0.035_f32.sin_cos();
    for colonne in 0..4 {
        let [a, b] = [camera[colonne], camera[4 + colonne]];
        camera[colonne] = c * a - s * b;
        camera[4 + colonne] = s * a + c * b;
    }
    assert_eq!(Cameras::de(&vue(), &camera, PLANS, true), Err("la vue et la camera de maintenant ne sont pas d'accord"));
    // Une place vide n'est pas une caméra : elle ne dit rien contre la vue.
    camera[..16].fill(0.0);
    assert_eq!(Cameras::de(&vue(), &camera, PLANS, true), Ok(bonne));
}

#[test]
fn les_nombres_sont_a_leur_place_dans_le_programme() {
    let c = cameras(&SCENES[5].avant);
    let mots = c.mots([1968, 1104], [1.0, -2.0]);
    let nombre = |i: usize| f32::from_bits(mots[i]);
    assert_eq!((mots[0], mots[1], nombre(2), nombre(3)), (1968, 1104, 1.0, -2.0));
    assert_eq!([nombre(7), nombre(11), nombre(15)], [c.loin[0], c.loin[1], c.fond]);
    assert_eq!([nombre(16), nombre(20), nombre(24)], [c.avant[0][0], c.avant[1][0], c.avant[2][0]]);
    assert_eq!([nombre(28), nombre(31), nombre(32), nombre(35)], [c.pas[0], c.par[0], c.tour[0], c.par[1]]);
    // Le ciel ramené à zéro, le reste intact : plus rien n'est devant lui, aucun reflet ne sert.
    let sans = sans_reflets(mots);
    assert_eq!((0..MOTS).filter(|&i| sans[i] != mots[i]).collect::<Vec<_>>(), [15]);
    assert_eq!(f32::from_bits(sans[15]), 0.0);
}

#[test]
fn le_programme_se_compile() {
    crate::host::compile(SOURCE, windows::core::s!("main"), windows::core::s!("cs_5_1")).unwrap();
}

#[test]
fn eteint_rien_n_est_lu_ni_note() {
    assert!(!mouvement());
    noter(&vue(), &[0x3f80_0000; 120]);
    assert_eq!(hnh_guides::regarder("71883e40620a567a", |mot| panic!("mot {mot} lu sans le reglage")), None);
    assert_eq!(prendre_les_cameras(), None);
}

#[test]
fn seules_les_formes_connues_sont_lues() {
    let lue = |format, sortes: &[(i32, i32)]| forme(DXGI_FORMAT(format), sortes).map(|f| f.0);
    assert_eq!([39, 41, 53, 44, 19].map(|f| lue(f, &PROFONDEURS)), [Some(41), Some(41), Some(56), Some(46), Some(21)]);
    // Une profondeur entièrement typée (D32, D16, D24S8) ne se relit pas.
    assert_eq!([40, 55, 45].map(|f| lue(f, &PROFONDEURS)), [None; 3]);
    assert_eq!([34, 28].map(|f| lue(f, &VECTEURS)), [Some(34), None]);
    assert_eq!([27, 10].map(|f| lue(f, &NORMALES)), [Some(28), None]);
    assert_eq!([10, 2, 41].map(|f| lue(f, &TOUCHES)), [Some(10), Some(2), None]);
}

#[test]
fn les_reflets_ont_la_taille_du_rendu_ou_sa_moitie() {
    for (reflets, juste) in [([1968, 1104], true), ([984, 552], true), ([1712, 960], false), ([1968, 552], false), ([2560, 1440], false)] {
        assert_eq!(a_la_taille(reflets, [1968, 1104]), juste, "{reflets:?}");
    }
    assert!(a_la_taille([853, 480], [1707, 961]) && a_la_taille([854, 481], [1707, 961]));
}

#[test]
fn une_note_ne_sert_qu_a_son_image() {
    assert!(hnh_guides::de_cette_image(7, 7) && hnh_guides::de_cette_image(7, 8));
    assert!(!hnh_guides::de_cette_image(7, 9) && !hnh_guides::de_cette_image(8, 7));
}
