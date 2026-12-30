use super::super::hnh_sommets::faux::{Hasard, blocs, boite, sommets};
use super::super::hnh_sommets::{CRANS, UV};
use super::*;

/// Les nœuds de la grille des essais : une case y fait de 2 à 3,5 cm.
const N: [usize; 3] = [17, 15, 13];
const AXES: [(Format, u32); 4] = [(Format::Boite, 0), (Format::Boite, 1), (Format::Boite, 2), (Format::Reels, 0)];

/// Les coins de la boîte inventée, `de` mètres plus loin (ou plus près, s'il est négatif).
fn coins(court: u32, de: f32) -> [V3; 2] {
    let [bas, haut] = boite(court).coins();
    [bas.map(|x| x - de), haut.map(|x| x + de)]
}

/// Ceux de la grille : cinq centimètres plus loin, une case au moins.
fn larges(court: u32) -> [V3; 2] {
    coins(court, 0.05)
}

/// Le fichier d'une grille où chaque nœud qui n'est pas au bord a le déplacement que `d` donne en ce point.
fn fichier_grille(n: [usize; 3], [bas, haut]: [V3; 2], mut d: impl FnMut(V3) -> V3) -> Vec<u8> {
    let mut b = SIGNE.to_vec();
    n.iter().for_each(|&n| b.extend((n as u32).to_le_bytes()));
    bas.iter().chain(&haut).for_each(|x| b.extend(x.to_le_bytes()));
    for i in 0..n[0] * n[1] * n[2] {
        let ou = [i % n[0], i / n[0] % n[1], i / (n[0] * n[1])];
        let bord = (0..3).any(|k| ou[k] == 0 || ou[k] == n[k] - 1);
        let p: V3 = from_fn(|k| bas[k] + (haut[k] - bas[k]) * ou[k] as f32 / (n[k] - 1) as f32);
        let v = if bord { [0.0; 3] } else { d(p) };
        v.iter().for_each(|x| b.extend(x.to_le_bytes()));
    }
    b
}

/// Des déplacements au hasard, de 2 cm au plus.
fn au_hasard(h: &mut Hasard) -> V3 {
    h.dans([[-0.0115; 3], [0.0115; 3]])
}

/// La même lecture que [`Grille::en`], écrite autrement et en double : le long de x, puis de y, puis de z.
fn reference(fichier: &[u8], p: V3) -> [f64; 3] {
    let b = &fichier[8..];
    let reel = |at: usize| f64::from(f32::from_le_bytes(b[at..at + 4].try_into().unwrap()));
    let n: [usize; 3] = from_fn(|k| u32::from_le_bytes(b[4 * k..4 * k + 4].try_into().unwrap()) as usize);
    let t: [f64; 3] = from_fn(|k| {
        let (bas, haut) = (reel(12 + 4 * k), reel(24 + 4 * k));
        (f64::from(p[k]) - bas) / (haut - bas) * (n[k] - 1) as f64
    });
    if (0..3).any(|k| t[k] < 0.0 || t[k] > (n[k] - 1) as f64) {
        return [0.0; 3];
    }
    let case: [usize; 3] = from_fn(|k| (t[k].floor() as usize).min(n[k] - 2));
    let part: [f64; 3] = from_fn(|k| t[k] - case[k] as f64);
    let entre = |a: f64, b: f64, part: f64| a + (b - a) * part;
    from_fn(|c| {
        let noeud = |x: usize, y: usize, z: usize| reel(36 + 12 * (x + n[0] * (y + n[1] * z)) + 4 * c);
        let en_x = |y: usize, z: usize| entre(noeud(case[0], y, z), noeud(case[0] + 1, y, z), part[0]);
        let en_y = |z: usize| entre(en_x(case[1], z), en_x(case[1] + 1, z), part[1]);
        entre(en_y(case[2]), en_y(case[2] + 1), part[2])
    })
}

fn mot_au_hasard(h: &mut Hasard) -> u32 {
    let [a, b] = [h.un(), h.un()].map(|x| (x * 65536.0) as u32);
    a | b << 16
}

/// Un maillage de la taille d'une tête : `n` points au hasard à `marge` mètres des faces de sa boîte, des normales au hasard.
fn tete_de(h: &mut Hasard, n: usize, (format, court): (Format, u32), marge: f32) -> Vec<u8> {
    let points: Vec<V3> = (0..n).map(|_| h.dans(coins(court, -marge))).collect();
    let mut b = sommets(format, boite(court), &points);
    let place = Entete::lire(&b, b.len()).unwrap().flux[NORMALES].place as usize;
    for i in 0..n {
        poser_mot(&mut b, place + 4 * i, mot_au_hasard(h));
    }
    b
}

/// Trop près des faces pour y rester quand la grille bouge de 2 cm, et assez loin pour y rester toujours.
const PRES: f32 = 0.0003;
const LOIN_DES_FACES: f32 = 0.021;

fn maillage(b: &[u8], grille: Option<Vec<u8>>, deplace: Option<Vec<V3>>) -> Maillage {
    let e = Entete::lire(b, b.len()).unwrap();
    Maillage {
        nom: "tete-0".to_owned(),
        empreinte: *blake3::hash(b).as_bytes(),
        taille: b.len(),
        nombre: e.tient(b.len()),
        pas: e.flux[POSITIONS].pas,
        place: e.flux[POSITIONS].place,
        format: e.format,
        grille: grille.map(|g| Arc::new(Grille::lire(&g).unwrap())),
        deplace,
        blocs: None,
    }
}

fn places(b: &[u8]) -> Vec<V3> {
    let e = Entete::lire(b, b.len()).unwrap();
    (0..e.tient(b.len())).map(|i| e.position(b, i).unwrap()).collect()
}

fn angle(a: V3, b: V3) -> f32 {
    longueur(croix(a, b)).atan2(point(a, b)).to_degrees()
}

// ---- Le réglage.

#[test]
fn without_the_setting_nothing_is_touched() {
    assert!(std::env::var_os("LARP_HNH_TETE").is_none(), "l'essai se passe sans le réglage");
    let b = tete_de(&mut Hasard(1), 50, AXES[0], PRES);
    let mut vers = vec![0xa5u8; b.len()];
    assert!(!super::poser(b.as_ptr() as usize, &mut vers));
    assert!(vers.iter().all(|&x| x == 0xa5));
    assert_eq!(super::a_refaire(10..20, 0..b.len()), 10..20);
    super::manque(b.as_ptr() as usize, b.len(), "rien");
}

// ---- Les positions.

#[test]
fn a_flat_grid_and_a_file_of_zeros_give_back_the_same_bytes() {
    let mut h = Hasard(2);
    for sorte in AXES {
        let b = tete_de(&mut h, 400, sorte, PRES);
        let plate = fichier_grille(N, larges(sorte.1), |_| [0.0; 3]);
        for m in [maillage(&b, Some(plate.clone()), None), maillage(&b, Some(plate.clone()), Some(vec![[0.0; 3]; 400]))] {
            let (vers, bilan) = m.deplacer(&b).unwrap();
            assert!(vers == b && !bilan.boite_agrandie && (bilan.bouges, bilan.normales) == (0, 0), "{sorte:?}");
        }
    }
}

#[test]
fn every_vertex_goes_where_the_grid_says_and_nothing_else_changes() {
    let mut h = Hasard(3);
    for tour in 0..16 {
        let sorte = AXES[tour % 4];
        let sort = tour % 8 < 4;
        let b = tete_de(&mut h, 700, sorte, if sort { PRES } else { LOIN_DES_FACES });
        let g = fichier_grille(N, larges(sorte.1), |_| au_hasard(&mut h));
        let (vers, bilan) = maillage(&b, Some(g.clone()), None).deplacer(&b).unwrap();
        assert_eq!((vers.len(), bilan.bouges), (b.len(), 700));
        // La boîte ne grandit que si un sommet en sort.
        assert_eq!(bilan.boite_agrandie, sort && sorte.0 == Format::Boite, "{sorte:?}");
        let (avant, apres) = (places(&b), places(&vers));
        let e = Entete::lire(&vers, vers.len()).unwrap();
        let mut cran = [1e-6f32; 3];
        if sorte.0 == Format::Boite {
            for (k, axe) in e.boite.axes().into_iter().enumerate() {
                cran[axe] = e.boite.pas[k] * 0.51 + 1e-6;
            }
        }
        for (i, (p, q)) in avant.iter().zip(&apres).enumerate() {
            let d = reference(&g, *p);
            for k in 0..3 {
                let ecart = f64::from(q[k]) - (f64::from(p[k]) + d[k]);
                assert!(ecart.abs() < f64::from(cran[k]), "{sorte:?}, sommet {i}, axe {k} : {ecart}");
            }
        }
        // Les positions, les normales et la boîte : rien d'autre ne change.
        let (pos, nor) = (e.flux[POSITIONS], e.flux[NORMALES].place as usize);
        let permis = |at: usize| {
            (pos.place as usize..pos.place as usize + pos.pas as usize * 700).contains(&at)
                || (nor..nor + 2800).contains(&at)
                || bilan.boite_agrandie && ((0x60..0x6c).contains(&at) || (0x70..0x7c).contains(&at))
        };
        assert!((0..b.len()).all(|at| permis(at) || vers[at] == b[at]), "{sorte:?}");
        assert_eq!(e.flux[UV], Entete::lire(&b, b.len()).unwrap().flux[UV]);
    }
}

#[test]
fn a_vertex_out_of_the_box_makes_it_grow_and_the_others_stay_where_they_were() {
    for court in 0..3 {
        let origine = boite(court);
        let [bas, haut] = origine.coins();
        // Un sommet à chaque coin, un au milieu ; seul le premier sort.
        let milieu: V3 = from_fn(|k| (bas[k] + haut[k]) / 2.0);
        let dedans = |p: V3| -> V3 { from_fn(|k| milieu[k] + (p[k] - milieu[k]) * 0.999) };
        let b = sommets(Format::Boite, origine, &[dedans(bas), dedans(haut), milieu]);
        let mut d = vec![[0.0; 3]; 3];
        d[0] = [-0.01, -0.02, -0.005];
        let (vers, bilan) = maillage(&b, None, Some(d.clone())).deplacer(&b).unwrap();
        assert!(bilan.boite_agrandie && bilan.bouges == 1 && (bilan.plus_loin - longueur(d[0])).abs() < 1e-6);
        let neuve = Entete::lire(&vers, vers.len()).unwrap().boite;
        assert_eq!(neuve.court, court);
        for (i, (p, q)) in places(&b).iter().zip(places(&vers)).enumerate() {
            for k in 0..3 {
                assert!((p[k] + d[i][k] - q[k]).abs() < 4e-6, "axe {court}, sommet {i} : {p:?} {q:?}");
            }
        }
        // Pas plus grande qu'il ne faut : un cran de 16 bits reste de l'ordre du sien.
        assert!((0..3).all(|k| neuve.pas[k] < origine.pas[k] * 1.2 + 1e-9));
        // Le même maillage, le même sommet vers l'intérieur : la boîte reste la sienne.
        d[0] = [0.01, 0.02, 0.005];
        let (vers, bilan) = maillage(&b, None, Some(d)).deplacer(&b).unwrap();
        assert!(!bilan.boite_agrandie && vers[..ENTETE] == b[..ENTETE]);
        assert_eq!(vers[ENTETE + 8..], b[ENTETE + 8..], "les deux autres sommets gardent leurs octets");
    }
}

#[test]
fn a_file_of_displacements_goes_before_the_grid_which_still_turns_the_normals() {
    let mut h = Hasard(5);
    for sorte in AXES {
        let b = tete_de(&mut h, 300, sorte, LOIN_DES_FACES);
        // Un sommet sur trois ne bouge pas.
        let d: Vec<V3> = (0..300).map(|i| if i % 3 == 0 { [0.0; 3] } else { [0.001, -0.002, 0.0005] }).collect();
        let g = fichier_grille(N, larges(sorte.1), |_| au_hasard(&mut h));
        let (seul, sans) = maillage(&b, None, Some(d.clone())).deplacer(&b).unwrap();
        let (avec, bilan) = maillage(&b, Some(g), Some(d.clone())).deplacer(&b).unwrap();
        assert_eq!((sans.bouges, sans.normales, bilan.bouges), (200, 0, 200));
        assert!(bilan.normales > 250, "{}", bilan.normales);
        let e = Entete::lire(&b, b.len()).unwrap();
        let (pos, nor) = (e.flux[POSITIONS], e.flux[NORMALES].place as usize);
        assert!(seul[..nor] == avec[..nor] && seul[nor..] == b[nor..] && avec[nor + 1200..] == b[nor + 1200..]);
        for (i, (p, q)) in places(&b).iter().zip(places(&seul)).enumerate() {
            assert!((0..3).all(|k| (p[k] + d[i][k] - q[k]).abs() < 4e-6), "{sorte:?}, sommet {i}");
            let siens = pos.place as usize + pos.pas as usize * i..pos.place as usize + pos.pas as usize * (i + 1);
            assert!(i % 3 != 0 || seul[siens.clone()] == b[siens], "un déplacement nul garde les octets");
        }
    }
}

// ---- Les normales.

/// Écrit à la main d'après le programme du jeu, pas d'après [`deplier`].
#[test]
fn a_normal_word_reads_as_the_titles_programs_read_it() {
    let pres = |a: V3, b: V3| assert!((0..3).all(|k| (a[k] - b[k]).abs() < 0.005), "{a:?} {b:?}");
    // 10 bits : un coin du carré est le bas ; l'angle 0 est un demi-tour depuis le premier axe, qui est -x pour cette normale.
    let [n, t] = lire_repere(0x8000_0000);
    pres(n, [0.0, 0.0, -1.0]);
    pres(t, [1.0, 0.0, 0.0]);
    // Le milieu est le haut : premier axe -x, second -y. Un quart de tour (767) va vers le second, à l'envers : +y.
    let milieu = 512 | 512 << 10;
    pres(lire_repere(0x8000_0000 | milieu | 512 << 20)[1], [-1.0, 0.0, 0.0]);
    let [n, t] = lire_repere(0x8000_0000 | milieu | 767 << 20);
    pres(n, [0.0, 0.0, 1.0]);
    pres(t, [0.0, 1.0, 0.0]);
    pres(lire_repere(0x8000_0000 | 1023 | 512 << 10)[0], [1.0, 0.0, 0.0]);
    // 8 et 7 bits : x = 255, y = 128 ; la tangente au coin opposé.
    let [n, t] = lire_repere(255 | 128 << 8 | 127 << 16 | 127 << 23);
    pres(n, [1.0, 0.0, 0.0]);
    pres(t, [0.0, 0.0, -1.0]);
}

#[test]
fn a_normal_word_comes_back_with_its_format_and_its_side() {
    let mut h = Hasard(6);
    for i in 0..20_000 {
        let m = mot_au_hasard(&mut h);
        let [n, t] = lire_repere(m);
        let relu = ecrire_repere(m, n, t);
        assert_eq!(relu >> 30, m >> 30, "essai {i} : le format et le côté");
        let [a, b] = lire_repere(relu);
        // Ce qui a été lu d'un mot y retourne : à l'angle près, qui se compte depuis la normale relue.
        let (fin, gros) = if m >> 31 == 1 { (0.05, 0.4) } else { (0.05, 0.05) };
        assert!(angle(n, a) < fin && angle(t, b) < gros, "essai {i} : {m:#010x}, {} et {}", angle(n, a), angle(t, b));
    }
}

#[test]
fn normals_follow_the_slope_of_the_grid() {
    // Une grille dont le déplacement est une fonction droite de la place : la réponse juste se calcule à la main.
    let a: [V3; 3] = [[0.04, 0.05, -0.03], [-0.02, -0.05, 0.04], [0.03, 0.02, 0.03]];
    let [bas, haut] = larges(2);
    let milieu: V3 = from_fn(|k| (bas[k] + haut[k]) / 2.0);
    let droit = |p: V3| -> V3 { from_fn(|i| (0..3).map(|k| a[i][k] * (p[k] - milieu[k])).sum()) };
    let g = Grille::lire(&fichier_grille(N, [bas, haut], droit)).unwrap();
    // Où va un petit pas.
    let j: [V3; 3] = from_fn(|i| from_fn(|k| a[i][k] + if i == k { 1.0 } else { 0.0 }));
    let mut h = Hasard(8);
    let (mut loin, mut vus) = (0.0f32, 0);
    for _ in 0..4000 {
        // À deux cases au moins du bord, où la grille n'est plus droite.
        let p = h.dans([from_fn(|k| bas[k] + 2.1 * g.pas[k]), from_fn(|k| haut[k] - 2.1 * g.pas[k])]);
        let m = mot_au_hasard(&mut h);
        let [n, t] = lire_repere(m);
        let trop = point(n, t);
        let travers: V3 = from_fn(|k| t[k] - trop * n[k]);
        if longueur(travers) < 0.1 {
            continue;
        }
        vus += 1;
        // Deux directions de la surface, déplacées avec elle : la nouvelle normale est en travers des deux.
        let u = unite(travers).unwrap();
        let v = croix(n, u);
        let porter = |w: V3| -> V3 { from_fn(|i| point(j[i], w)) };
        let juste = unite(croix(porter(u), porter(v))).unwrap();
        let [n2, t2] = lire_repere(tourner(m, &g.pente(p).unwrap()));
        let dix = m >> 31 == 1;
        assert!(angle(juste, n2) < if dix { 0.3 } else { 1.1 }, "{m:#010x} : {}", angle(juste, n2));
        if dix {
            // La tangente reste celle de la surface : du même côté, en travers de la normale.
            let porte = porter(t);
            let trop = point(juste, porte);
            assert!(angle(unite(from_fn(|k| porte[k] - trop * juste[k])).unwrap(), t2) < 0.6, "{m:#010x}");
        }
        loin = loin.max(angle(n, n2));
    }
    assert!(vus > 3000 && loin > 3.0, "la pente a bien tourné quelque chose : {loin}");
    // Rien ne bouge, rien ne tourne ; et une pente qui retourne la surface laisse le mot tel quel.
    assert!(Grille::lire(&fichier_grille(N, [bas, haut], |_| [0.0; 3])).unwrap().pente(milieu).is_none());
    assert_eq!(tourner(0x8123_4567, &[[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]), 0x8123_4567);
    assert_eq!(tourner(0x8123_4567, &[[f32::INFINITY, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]), 0x8123_4567);
}

// ---- Les petits blocs.

#[test]
fn half_floats_go_up_to_the_next_one() {
    for m in 0..0x7c00u32 {
        let x = demi(m);
        assert_eq!(vers_demi(x), m);
        // Juste au-dessus : le suivant, jamais celui d'avant.
        assert_eq!(vers_demi(f32::from_bits(x.to_bits() + 1)), m + 1);
    }
    assert_eq!((demi(0x3c00), demi(0xc000), demi(0x2e66)), (1.0, -2.0, 0.099_975_586));
    assert!(demi(0x7c00).is_infinite() && demi(0x7e00).is_nan());
    assert_eq!(vers_demi(1e9), 0x7c00);
}

#[test]
fn meshlets_get_a_wider_sphere_and_no_cone() {
    let mut b = blocs(400);
    let nb = Blocs::lire(&b).unwrap().blocs;
    let rayon = |b: &[u8], i: usize| demi(mot(b, 12 + 16 * i).unwrap() >> 16);
    for i in 0..nb {
        let m = mot(&b, 12 + 16 * i).unwrap() & 0xffff;
        poser_mot(&mut b, 12 + 16 * i, m | (0x1000 + 37 * i as u32) << 16);
    }
    let large = elargir(&b, 0.0123).unwrap();
    assert_eq!(large.len(), b.len());
    for i in 0..nb {
        let (avant, apres) = (rayon(&b, i), rayon(&large, i));
        assert!(apres >= avant + 0.0123 && apres < (avant + 0.0123) * 1.002, "{avant} {apres}");
        let at = 12 + 16 * i;
        assert_eq!(large[at..at + 2], b[at..at + 2], "ses sommets et ses triangles");
        assert_eq!(large[at + 4..at + 12], b[at + 4..at + 12]);
        // Le centre reste, le cône s'en va.
        assert_eq!(mot(&large, at + 12), Some(0xbbbb_bbbb & 0x3fff));
    }
    assert_eq!(large[12 + 16 * nb..], b[12 + 16 * nb..]);
    assert_eq!(Blocs::lire(&large), Blocs::lire(&b));
    // Rien ne bouge : les mêmes octets. Et ce qui n'est pas des petits blocs est refusé.
    assert_eq!(elargir(&b, 0.0).unwrap(), b);
    assert!(elargir(&b[..b.len() - 1], 0.01).is_err());
}

// ---- Les fichiers.

/// Un dossier à lui, effacé à la fin de l'essai.
struct Dossier(PathBuf);

impl Drop for Dossier {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Dossier {
    fn neuf(nom: &str) -> Self {
        let d = std::env::temp_dir().join(format!("larp-hnh-pose-{}-{nom}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }

    fn poser(&self, nom: &str, b: &[u8]) {
        std::fs::write(self.0.join(nom), b).unwrap();
    }

    fn lire(&self, tete: &str) -> Result<Tete, String> {
        self.poser("tete.txt", tete.as_bytes());
        Tete::lire(&self.0.join("tete.txt"))
    }
}

/// La ligne de ce tampon, comme l'équipe de la forme l'écrit.
fn ligne(b: &[u8], nom: &str, plus: &str) -> String {
    let e = Entete::lire(b, b.len()).unwrap();
    let (flux, nombre) = (e.flux[POSITIONS], e.tient(b.len()));
    let empreinte = blake3::hash(b).to_hex();
    let (pas, place, format) = (flux.pas, flux.place, e.format.mot());
    format!("maillage empreinte={empreinte} taille={} nombre={nombre} pas={pas} place={place} format={format} nom={nom}{plus}\n", b.len())
}

fn donner(b: &[u8]) -> impl FnOnce(&mut [u8]) -> bool {
    move |vers: &mut [u8]| {
        vers.copy_from_slice(b);
        true
    }
}

fn dits(tete: &Tete) -> Vec<String> {
    let mut dits: Vec<String> = tete.dits.lock().unwrap().iter().cloned().collect();
    dits.sort();
    dits
}

#[test]
fn only_the_meshes_of_the_file_are_moved_and_each_says_one_line() {
    let mut h = Hasard(9);
    let d = Dossier::neuf("tout");
    let peau = tete_de(&mut h, 500, AXES[0], PRES);
    let yeux = tete_de(&mut h, 90, AXES[2], PRES);
    let cils = tete_de(&mut h, 120, AXES[3], PRES);
    let petits = blocs(500);
    d.poser("forme.hnhgrille", &fichier_grille(N, larges(0), |_| [0.004, 0.0, -0.003]));
    d.poser("yeux.hnhgrille", &fichier_grille(N, larges(2), |_| [0.0, 0.002, 0.0]));
    d.poser("peau.f32", &[[0.0, 0.001, 0.0f32]; 500].concat().iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>());
    let ses_blocs = format!(" deplace=peau.f32 blocs={} taille_blocs={}", blake3::hash(&petits).to_hex(), petits.len());
    let texte = format!(
        "\u{feff}# une tête\n\n{}{}grille=forme.hnhgrille\n{}",
        ligne(&peau, "peau", &ses_blocs),
        ligne(&yeux, "yeux", " grille=yeux.hnhgrille"),
        ligne(&cils, "cils", "")
    );
    let tete = d.lire(&texte).unwrap();
    assert_eq!((tete.maillages.len(), tete.quoi.len(), tete.tailles.len()), (3, 4, 4));
    let bouge = |b: &[u8]| {
        let vers = tete.poser(b.len(), donner(b)).unwrap();
        let (p, q) = (places(b)[7], places(&vers)[7]);
        [0, 1, 2].map(|k| ((q[k] - p[k]) * 1e4).round() as i32)
    };
    // Chacun son déplacement : celui du fichier, de sa grille, de la grille commune (en dixièmes de millimètre).
    assert_eq!((bouge(&peau), bouge(&yeux), bouge(&cils)), ([0, 10, 0], [0, 20, 0], [40, 0, -30]));
    let larges = tete.poser(petits.len(), donner(&petits)).unwrap();
    assert_eq!(larges, elargir(&petits, 0.001).unwrap());
    let attendu = dits(&tete);
    assert_eq!(attendu.len(), 4, "{attendu:?}");
    assert!(attendu.iter().all(|l| l.contains("reconnu : ")), "{attendu:?}");
    bouge(&peau);
    assert_eq!(dits(&tete).len(), 4, "une création de plus ne dit rien de plus");

    // Un seul bit de différence, n'importe où : ce n'est plus le même maillage.
    for at in [0, 100, 0x70, 300, peau.len() - 1] {
        let mut autre = peau.clone();
        autre[at] ^= 1;
        assert!(tete.poser(autre.len(), donner(&autre)).is_none());
    }
    assert_eq!(dits(&tete).len(), 5);
    // Une taille inconnue n'est même pas lue ; une page illisible laisse le chemin d'avant.
    assert!(tete.poser(peau.len() + 4, |_| panic!("lu pour rien")).is_none());
    assert!(tete.poser(peau.len(), |_| false).is_none());
    tete.manque(cils.len(), donner(&cils), "sans morceau");
    assert!(dits(&tete).iter().any(|l| l == "« cils » reconnu mais laissé tel quel : sans morceau"), "{:?}", dits(&tete));

    // Un morceau de cette taille réécrit en partie repart en entier, un autre non.
    let place = 0x1000..0x1000 + peau.len();
    assert_eq!(tete.a_refaire(0x1010..0x1020, place.clone()), place);
    assert_eq!(tete.a_refaire(0x1010..0x1020, 0x1000..0x1000 + peau.len() + 4), 0x1010..0x1020);
}

/// Deux yeux ont souvent les mêmes petits blocs : ils vont une fois vers la carte, assez larges pour les deux.
#[test]
fn meshes_may_share_their_meshlets_which_hold_the_farthest_move() {
    let mut h = Hasard(12);
    let d = Dossier::neuf("partage");
    let yeux = [0, 1].map(|_| tete_de(&mut h, 90, AXES[0], PRES));
    let petits = blocs(90);
    d.poser("peu.hnhgrille", &fichier_grille(N, larges(0), |_| [0.002, 0.0, 0.0]));
    d.poser("loin.hnhgrille", &fichier_grille(N, larges(0), |_| [0.0, 0.007, 0.0]));
    let avec = |grille: &str, b: &[u8]| {
        format!(" grille={grille}.hnhgrille blocs={} taille_blocs={}", blake3::hash(b).to_hex(), b.len())
    };
    assert_ne!(elargir(&petits, 0.002).unwrap(), elargir(&petits, 0.007).unwrap());
    for [a, b] in [["peu", "loin"], ["loin", "peu"]] {
        let tete = d.lire(&(ligne(&yeux[0], "a", &avec(a, &petits)) + &ligne(&yeux[1], "b", &avec(b, &petits)))).unwrap();
        assert_eq!((tete.quoi.len(), tete.tailles.len()), (3, 2));
        assert_eq!(tete.poser(petits.len(), donner(&petits)).unwrap(), elargir(&petits, 0.007).unwrap(), "{a} puis {b}");
        assert!(yeux.iter().all(|oeil| tete.poser(oeil.len(), donner(oeil)).is_some()));
    }
    // Des sommets ne sont pas des petits blocs, qu'ils soient nommés avant ou après.
    for [a, b] in [[&yeux[1], &petits], [&petits, &yeux[0]]] {
        let faute = d.lire(&(ligne(&yeux[0], "a", &avec("peu", a)) + &ligne(&yeux[1], "b", &avec("peu", b)))).unwrap_err();
        assert!(faute.contains("l'empreinte d'un autre"), "{faute}");
    }
}

#[test]
fn a_line_that_does_not_fit_the_buffer_is_refused_with_its_reason() {
    let mut h = Hasard(10);
    let b = tete_de(&mut h, 60, AXES[0], PRES);
    let d = Dossier::neuf("refus");
    d.poser("forme.hnhgrille", &fichier_grille(N, larges(0), |_| [0.004, 0.0, 0.0]));
    // L'empreinte est la bonne, mais les sommets ne sont pas où la ligne le dit.
    for (vrai, faux) in [("place=128", "place=132"), ("nombre=60", "nombre=61")] {
        let texte = format!("grille=forme.hnhgrille\n{}", ligne(&b, "peau", "").replace(vrai, faux));
        let tete = d.lire(&texte).unwrap();
        assert!(tete.poser(b.len(), donner(&b)).is_none());
        let dits = dits(&tete);
        assert!(dits.len() == 1 && dits[0].contains("« peau » reconnu mais laissé tel quel"), "{dits:?}");
    }
}

#[test]
fn a_fault_in_a_file_leaves_everything_as_it_was() {
    let mut h = Hasard(11);
    let b = tete_de(&mut h, 60, AXES[0], PRES);
    let d = Dossier::neuf("fautes");
    let bonne = fichier_grille(N, larges(0), |_| [0.004, 0.0, 0.0]);
    d.poser("forme.hnhgrille", &bonne);
    d.poser("bon.f32", &[0; 720]);
    d.poser("court.f32", &[0; 716]);
    d.poser("loin.f32", &[&[0u8; 716][..], &0.031f32.to_le_bytes()].concat());
    d.poser("faux.f32", &[&[0u8; 716][..], &f32::NAN.to_le_bytes()].concat());
    let l = ligne(&b, "peau", "");
    let texte = |l: &str| format!("grille=forme.hnhgrille\n{l}");
    assert!(d.lire(&texte(&l)).is_ok() && d.lire(&texte(&l.replace('\n', " deplace=bon.f32\r\n"))).is_ok());
    let plus = |mots: &str| texte(&l.replace('\n', &format!(" {mots}\n")));
    let cas = [
        (String::new(), "aucun maillage"),
        ("grille=forme.hnhgrille\n".to_owned(), "aucun maillage"),
        (l.clone(), "ni grille ni déplacements"),
        (texte(&format!("{l}{}", l.replace("nom=peau", "nom=autre"))), "l'empreinte d'un autre"),
        (texte("bonjour\n"), "ligne 2 : ni grille= ni maillage"),
        (format!("grille=forme.hnhgrille\n{}", texte(&l)), "seconde grille"),
        (texte(&l).replace("forme.hnhgrille", "absente.hnhgrille"), "ne se lit pas"),
        (texte(&l).replace("forme.hnhgrille", "../forme.hnhgrille"), "nom de fichier seul"),
        (texte(&l).replace("forme.hnhgrille", "C:\\forme.hnhgrille"), "nom de fichier seul"),
        (plus("deplace=court.f32"), "trois nombres par sommet"),
        (plus("deplace=loin.f32"), "3 cm"),
        (plus("deplace=faux.f32"), "pas un nombre"),
        (plus("deplace=x/bon.f32"), "nom de fichier seul"),
        (plus("couleur=rouge"), "pas un mot connu"),
        (plus("nom=deux"), "écrit deux fois"),
        (plus("seul"), "mot=valeur"),
        (plus("blocs=00"), "64 chiffres"),
        (plus("taille_blocs=12"), "il manque blocs="),
        (texte(&l.replace("empreinte=", "empreinte=g")), "64 chiffres"),
        (texte(&l.replace(" place=128", "")), "il manque place="),
        (texte(&l.replace("place=128", "place=-1")), "pas un nombre"),
        (texte(&l.replace("place=128", "place=100")), "ne tiennent pas"),
        (texte(&l.replace("nombre=60", "nombre=0")), "ne tiennent pas"),
        (texte(&l.replace("nombre=60", "nombre=99999999999999999")), "ne tiennent pas"),
        (texte(&l.replace("pas=8", "pas=12")), "ne va pas avec"),
        (texte(&l.replace("x24y24z16", "f16x4")), "pas connu"),
        (texte(&l.replace("nom=peau", &format!("nom={}", "x".repeat(41)))), "40 signes"),
        (texte(&l.repeat(65)), "plus de 64 maillages"),
    ];
    for (texte, raison) in cas {
        let faute = d.lire(&texte).map(|_| ()).unwrap_err();
        assert!(faute.contains(raison), "« {faute} » ne dit pas « {raison} » : {texte}");
    }
    assert!(Tete::lire(&d.0.join("absent.txt")).is_err());

    // Une grille abîmée, de chaque façon.
    let abime = |at: usize, m: u32| {
        let mut g = bonne.clone();
        poser_mot(&mut g, at, m);
        Grille::lire(&g).map(|_| ()).unwrap_err()
    };
    let milieu = 44 + 12 * (N[0] * (N[1] + 1) + 1);
    for (faute, raison) in [
        (abime(0, 0), "HNHGRI1"),
        (abime(8, 1), "2 à 128"),
        (abime(12, 129), "2 à 128"),
        (abime(16, 14), "ses nœuds"),
        (abime(20, f32::NAN.to_bits()), "coin"),
        (abime(32, (-9.0f32).to_bits()), "coin"),
        (abime(44, 0.001f32.to_bits()), "bord"),
        (abime(bonne.len() - 4, 0.001f32.to_bits()), "bord"),
        (abime(milieu, 0.031f32.to_bits()), "3 cm"),
        (abime(milieu + 8, f32::INFINITY.to_bits()), "pas un nombre"),
        (Grille::lire(&bonne[..bonne.len() - 4]).map(|_| ()).unwrap_err(), "ses nœuds"),
        (Grille::lire(&bonne[..30]).map(|_| ()).unwrap_err(), "s'arrête"),
        (Grille::lire(&[]).map(|_| ()).unwrap_err(), "HNHGRI1"),
    ] {
        assert!(faute.contains(raison), "« {faute} » ne dit pas « {raison} »");
    }
}

/// Ce que la carte recevra : les tampons d'un relevé (`HNH_POSE_RELEVE=<dossier>`) passés par un `tete.txt`
/// (`HNH_POSE_TETE=<fichier>`), écrits à côté de lui dans `pose` avec les lignes du journal, pour les outils de dessin.
#[test]
#[ignore = "écrit des fichiers là où le disent HNH_POSE_TETE et HNH_POSE_RELEVE"]
fn write_the_buffers_of_a_survey_as_the_card_will_get_them() {
    let [chemin, releve] = ["HNH_POSE_TETE", "HNH_POSE_RELEVE"].map(|nom| PathBuf::from(std::env::var_os(nom).expect(nom)));
    let (tete, vers) = (Tete::lire(&chemin).unwrap(), chemin.with_file_name("pose"));
    std::fs::create_dir_all(&vers).unwrap();
    let mut tampons: Vec<PathBuf> = std::fs::read_dir(&releve).unwrap().map(|e| e.unwrap().path()).collect();
    tampons.retain(|p| p.extension().is_some_and(|e| e == "bin"));
    tampons.sort();
    for tampon in tampons {
        let b = std::fs::read(&tampon).unwrap();
        if let Some(pose) = tete.poser(b.len(), donner(&b)) {
            std::fs::write(vers.join(tampon.file_name().unwrap()), pose).unwrap();
        }
    }
    std::fs::write(vers.join("pose.txt"), dits(&tete).join("\n") + "\n").unwrap();
}

/// Une boîte agrandie garde assez de crans : 3 cm de plus de chaque côté d'une tête, moins de cinq microns par cran.
#[test]
fn the_grown_box_is_still_fine_enough() {
    for court in 0..3 {
        let [bas, haut] = boite(court).coins();
        let b = Boite::autour([bas.map(|x| x - LOIN), haut.map(|x| x + LOIN)], court);
        assert!(b.pas.iter().all(|&p| p < 5e-6) && b.pas[2] * CRANS[2] as f32 > 0.25, "{:?}", b.pas);
    }
}
