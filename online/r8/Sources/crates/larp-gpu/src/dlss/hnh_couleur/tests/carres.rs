//! Le compte des carrés de lumière, sur la carte logicielle : un décor posé n'importe où, sans puis avec le défaut.

use super::*;
use crate::dlss::hnh_couleur::carres::Coins;

const TAILLE: [u32; 2] = [640, 360];

struct Hasard(u32);

impl Hasard {
    /// Un entier au hasard, de `debut` à `fin` non compris.
    fn entre(&mut self, debut: u32, fin: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        debut + (self.0 >> 11) % (fin - debut)
    }
}

/// Un éclairage doux, un grain de quelques centièmes et 90 rectangles de décor à des places quelconques. Puis le défaut, s'il y en
/// a un : la moitié droite, au soleil, dont le bord d'ombre oblique avance par carreaux de 16 sur 8 au lieu d'être droit, et
/// quelques carreaux isolés ; sur la grille, ou à `decale` points d'elle.
fn scene(graine: u32, decale: Option<[u32; 2]>) -> Vec<[u16; 4]> {
    let mut h = Hasard(graine);
    let [largeur, hauteur] = TAILLE;
    let mut clartes = Vec::new();
    for (y, x) in (0..hauteur).flat_map(|y| (0..largeur).map(move |x| (y, x))) {
        let doux = 0.4 * (x as f32 / 640.0).exp2() * (1.0 + 0.2 * (y as f32 / 60.0).sin());
        clartes.push(doux * h.entre(98, 103) as f32 / 100.0);
    }
    for k in 0..90 {
        let [l, t] = if k % 2 == 0 { [h.entre(9, 70), h.entre(9, 50)] } else { [h.entre(6, 18), h.entre(6, 11)] };
        let ([x0, y0], fois) = ([h.entre(0, 600), h.entre(0, 330)], h.entre(50, 200) as f32 / 100.0);
        for (y, x) in (y0..(y0 + t).min(hauteur)).flat_map(|y| (x0..(x0 + l).min(largeur)).map(move |x| (y, x))) {
            clartes[(y * largeur + x) as usize] *= fois;
        }
    }
    // Un bord d'ombre droit et oblique, ou en escalier ; et un carreau de 8 points sur 40 éclairé de travers.
    let isoles: Vec<bool> = (0..90 * 50).map(|_| h.entre(0, 40) == 0).collect();
    for (y, x) in (0..hauteur).flat_map(|y| (0..largeur).map(move |x| (y, x))) {
        let mut soleil = x as f32 > 330.0 + 0.7 * y as f32;
        if let Some([dx, dy]) = decale {
            let (cx, cy) = ((x + 16 - dx) / 16, (y + 8 - dy) / 8);
            soleil = (16 * cx) as f32 > 338.0 + 0.7 * (8 * cy) as f32;
            soleil ^= isoles[(cy * 90 + (x + 16 - dx) / 8) as usize];
        }
        clartes[(y * largeur + x) as usize] *= if soleil { 1.6 } else { 1.0 };
    }
    clartes.into_iter().map(|c| [arrondi(c), arrondi(0.9 * c), arrondi(0.8 * c), UN]).collect()
}

fn compter(nom: &str, points: &[[u16; 4]]) -> Coins {
    let mut essai = Essai::avec(TAILLE, points, [true, false]);
    let jeton = essai.passage(TAILLE);
    essai.envoyer();
    drop(jeton);
    let (image, comptes) = descendre(&mut essai, TAILLE, 1);
    assert_eq!(image, points, "l'image n'est que lue");
    let coins = Coins::depuis(&comptes, &[0; MOTS]);
    println!("{nom} : {coins:?}");
    assert_eq!(coins.images, 1);
    coins
}

#[test]
fn des_carres_sur_la_grille_se_voient_dans_les_comptes() {
    for graine in [3, 77, 4242] {
        assert!(!compter("décor", &scene(graine, None)).carres());
        let avec = compter("escalier sur la grille", &scene(graine, Some([0, 0])));
        assert!(avec.carres() && avec.grille > 60.0, "{avec:?}");
        // Le même escalier hors de la grille est du décor : à trois points d'elle, ou juste à la place d'un témoin.
        assert!(!compter("escalier à (3, 5)", &scene(graine, Some([3, 5]))).carres());
        let temoin = compter("escalier à (4, 4)", &scene(graine, Some([4, 4])));
        assert!(!temoin.carres() && temoin.temoins[2] > 60.0, "{temoin:?}");
    }
}

/// Un carreau que l'éclairage a sauté reste noir : c'est le défaut aussi, et il se compte. Les mêmes trous hors de la grille sont du décor.
#[test]
fn des_carreaux_restes_noirs_se_voient() {
    let trouer = |[dx, dy]: [u32; 2]| {
        let mut points = scene(3, None);
        let mut h = Hasard(9);
        for (cy, cx) in (0..44).flat_map(|cy| (0..79).map(move |cx| (cy, cx))) {
            if h.entre(0, 30) == 0 {
                for (y, x) in (0..8).flat_map(|y| (0..8).map(move |x| (y, x))) {
                    points[((8 * cy + dy + y) * TAILLE[0] + 8 * cx + dx + x) as usize] = [0, 0, 0, UN];
                }
            }
        }
        compter("carreaux noirs", &points)
    };
    let sur = trouer([0, 0]);
    assert!(sur.carres() && sur.grille > 60.0, "{sur:?}");
    assert!(!trouer([3, 5]).carres() && !trouer([4, 4]).carres());
}

/// Les bandes noires d'une cinématique ont un long bord, qui peut tomber sur la grille.
#[test]
fn les_bandes_noires_ne_sont_pas_des_carres() {
    let mut points = scene(3, None);
    let l = TAILLE[0] as usize;
    points[..48 * l].fill([0, 0, 0, UN]);
    points[312 * l..].fill([0, 0, 0, UN]);
    assert!(!compter("bandes noires", &points).carres());
}
