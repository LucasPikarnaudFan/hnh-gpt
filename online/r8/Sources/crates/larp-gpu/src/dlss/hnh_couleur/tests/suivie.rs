//! Des points de feu suivis d'un bout à l'autre, sur la carte logicielle : les trois calculs dans l'ordre du jeu, avec une image
//! d'une fois et demie la taille du rendu, comme en DLSS Qualité.

use super::*;
use crate::dlss::hnh_couleur::suivie::{Point, points};

const RENDU: [u32; 2] = [160, 96];
const SORTIE: [u32; 2] = [240, 144];
const ECRITE: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;

/// Une image remplie, dans l'état `etat` ; la seconde ressource est sa montée, à tenir jusqu'à la fin de l'essai.
fn image<T: Copy>(essai: &Essai, format: DXGI_FORMAT, points: &[T], etat: D3D12_RESOURCE_STATES) -> [ID3D12Resource; 2] {
    let faite = texture(&essai.device, SORTIE, format, etat);
    let montee = monter(essai, &faite, etat, points);
    [faite, montee]
}

/// Un point orange du rendu, et ce que chaque étape en a fait à la place `la` de l'image finie.
struct Suivi {
    ici: [u32; 2],
    avant: [f32; 3],
    la: [u32; 2],
    brute: [f32; 3],
    nette: [f32; 3],
    jeu: [u8; 3],
    montree: [u8; 3],
}

fn demis([r, v, b]: [f32; 3]) -> [u16; 4] {
    [demi(r), demi(v), demi(b), UN]
}

/// Ce que les trois calculs retiennent de ces points : le dernier relevé.
fn suivre(essai: &mut Essai, suivis: &[Suivi], apres: bool) -> Vec<Point> {
    let n = (SORTIE[0] * SORTIE[1]) as usize;
    let sombre = [demi(0.0078125), demi(0.0078125), demi(0.0078125), UN];
    let (mut brute, mut nette) = (vec![sombre; n], vec![sombre; n]);
    let (mut jeu, mut montree) = (vec![[20u8, 20, 24, 255]; n], vec![[18u8, 18, 24, 255]; n]);
    for s in suivis {
        let la = (s.la[1] * SORTIE[0] + s.la[0]) as usize;
        (brute[la], nette[la]) = (demis(s.brute), demis(s.nette));
        jeu[la][..3].copy_from_slice(&s.jeu);
        montree[la][..3].copy_from_slice(&s.montree);
    }
    let brute = image(essai, FORMAT, &brute, ECRITE);
    let nette = image(essai, FORMAT, &nette, ECRITE);
    let jeu = image(essai, DXGI_FORMAT_R8G8B8A8_UNORM, &jeu, LUE);
    let montree = image(essai, DXGI_FORMAT_R8G8B8A8_UNORM, &montree, LUE);
    // Dans la liste du jeu : le garde-fou, puis ce qui suit la netteté.
    let mut jetons = vec![essai.passage(RENDU)];
    let suivie = essai.outils.suivie.as_mut().unwrap();
    if apres {
        let echelle = [0, 1].map(|k| SORTIE[k] as f32 / RENDU[k] as f32);
        let (ici, jeton) = suivie.tour().unwrap();
        suivie.enregistrer(&essai.device, &essai.liste, ici, [(&brute[0], FORMAT), (&nette[0], FORMAT)], echelle).unwrap();
        jetons.push(jeton);
    }
    essai.envoyer();
    // Dans la nôtre, à la présentation.
    let fin = essai.outils.suivie.as_ref().unwrap().fin.as_ref().unwrap();
    let [jeu_lu, montree_lue] = [&jeu, &montree].map(|i| (&i[0], DXGI_FORMAT_R8G8B8A8_UNORM));
    fin.enregistrer(&essai.device, &essai.liste, 1, [jeu_lu, montree_lue], [1.0; 2]);
    essai.envoyer();
    drop(jetons);
    points(&essai.outils.suivie.as_ref().unwrap().fin.as_ref().unwrap().releve(1))
}

fn quatre() -> [Suivi; 4] {
    let point = |ici, avant, la, brute, nette, jeu, montree| Suivi { ici, avant, la, brute, nette, jeu, montree };
    [
        // Une braise ; le plus lumineux est un voisin, en haut à droite.
        point([10, 10], [4.0, 1.5, 0.25], [16, 14], [4.5, 1.5, 0.25], [5.0, 1.5, 0.5], [240, 150, 60], [250, 140, 50]),
        // Un phare, devenu vert à la recomposition.
        point([50, 20], [32.0, 12.0, 1.0], [75, 30], [30.0, 11.0, 1.0], [31.0, 12.0, 1.0], [90, 240, 50], [80, 250, 40]),
        // Dans le dernier coin de l'image : les voisins d'après n'existent pas. Son rouge est perdu par le DLSS.
        point([159, 95], [4096.0, 1024.0, 64.0], [238, 142], [0.0, 1024.0, 64.0], [0.0, 1000.0, 60.0], [10, 230, 40], [5, 240, 30]),
        // Le rouge au plafond.
        point([80, 40], [65504.0, 16384.0, 256.0], [120, 60], [65504.0, 16000.0, 256.0], [4992.0, 1248.0, 19.0], [255, 200, 90], [255, 190, 80]),
    ]
}

fn rendu(suivis: &[Suivi]) -> Vec<[u16; 4]> {
    let mut points = fond(RENDU);
    for s in suivis {
        points[(s.ici[1] * RENDU[0] + s.ici[0]) as usize] = demis(s.avant);
    }
    // Rien d'orange vif : un jaune, un blanc, un feu rouge, un vert, une braise trop faible, une flamme cassée.
    let autres = [[8.0, 8.0, 1.0], [64.0, 64.0, 64.0], [64.0, 2.0, 0.5], [0.0, 8.0, 1.0], [3.5, 1.0, 0.25]];
    for (k, autre) in autres.into_iter().enumerate() {
        points[20 * RENDU[0] as usize + 20 + k] = demis(autre);
    }
    points[20 * RENDU[0] as usize + 30] = [NAN, demi(8.0), demi(1.0), UN];
    points
}

fn verifier_points(mut vus: Vec<Point>, suivis: &[Suivi], numero: u32) {
    vus.sort_by_key(|p| p.place);
    let mut voulus: Vec<&Suivi> = suivis.iter().collect();
    voulus.sort_by_key(|s| s.la);
    assert_eq!(vus.len(), voulus.len(), "{vus:#?}");
    let ecran = |c: [u8; 3]| c.map(|v| f32::from(v) / 255.0);
    for (vu, voulu) in vus.iter().zip(voulus) {
        assert_eq!((vu.passage, vu.place), (numero, voulu.la));
        assert_eq!(vu.couleurs[..3], [voulu.avant, voulu.brute, voulu.nette], "{:?}", voulu.la);
        for (lue, vraie) in vu.couleurs[3..].iter().zip([voulu.jeu, voulu.montree].map(ecran)) {
            assert!(lue.iter().zip(vraie).all(|(a, b)| (a - b).abs() < 1e-6), "{lue:?} pour {vraie:?}");
        }
    }
}

#[test]
fn chaque_point_garde_sa_couleur_a_chaque_etape() {
    let suivis = quatre();
    let mut essai = Essai::avec(RENDU, &rendu(&suivis), [false, true]);
    let vus = suivre(&mut essai, &suivis, true);
    let numero = essai.outils.suivie.as_ref().unwrap().image;
    assert_eq!(numero, 1);
    verifier_points(vus, &suivis, numero);
    // SAFETY: la carte a fini.
    let oranges = unsafe { essai.outils.lus.add(ORANGES).read_volatile() };
    assert_eq!(oranges, 4, "quatre points orange vif, et aucun des autres");
}

/// Une image sans le calcul qui suit le DLSS, puis une image où une seule braise reste : rien n'est repris de l'image d'avant.
#[test]
fn les_points_d_une_autre_image_ne_comptent_pas() {
    let suivis = quatre();
    let mut essai = Essai::avec(RENDU, &rendu(&suivis), [false, true]);
    assert_eq!(suivre(&mut essai, &suivis, true).len(), 4);
    assert!(suivre(&mut essai, &suivis, false).is_empty());
    // Un rendu où il ne reste que la braise : les trois autres points sont encore dans le tampon, d'une image d'avant.
    let seule = &quatre()[..1];
    let _montee = monter(&essai, &essai.couleur, LUE, &rendu(seule));
    let vus = suivre(&mut essai, seule, true);
    let numero = essai.outils.suivie.as_ref().unwrap().image;
    verifier_points(vus, seule, numero);
}

/// La vérification de Direct3D (barrières, états, vues, accès de la carte) n'a rien à redire aux deux mesures.
#[test]
#[ignore = "HNH : seul dans son programme, que la vérification de Direct3D prend en entier"]
fn direct3d_ne_trouve_rien_a_redire_aux_deux_mesures() {
    verifier(true);
    let suivis = quatre();
    let mut essai = Essai::avec(RENDU, &rendu(&suivis), [true; 2]);
    for apres in [true, false, true] {
        suivre(&mut essai, &suivis, apres);
    }
    let dits = reproches(&essai.device);
    assert!(dits.is_empty(), "{} messages :\n{}", dits.len(), dits.join("\n"));
    println!("vérification de Direct3D : aucun message");
}

/// Ce que les deux mesures coûtent à la carte : le garde-fou seul puis avec elles, cinq fois chacun, en alternant. Les carrés ne
/// se comptent qu'un passage sur 64 : ils sont dans les plus longs.
#[test]
#[ignore = "banc HNH : seul, sur la vraie carte, PC au repos"]
fn banc_des_deux_mesures() {
    VRAIE.set(true);
    let taille = [1968, 1104];
    let mut points = fond(taille);
    for k in 0..4000 {
        points[k * 500] = demis([8.0 * (1 + k % 1000) as f32, 2.0 * (1 + k % 1000) as f32, 1.0]);
    }
    for tour in 1..=5 {
        for (nom, avec) in [("seul", [false; 2]), ("avec les deux mesures", [true; 2])] {
            let us = chronometrer(taille, &points, avec);
            let (milieu, long) = (us[us.len() / 2], us[us.len() - 3]);
            println!("{tour}. garde-fou {nom} : {milieu:.1} microsecondes de carte (médiane de {}) ; les plus longs {long:.1}", us.len());
        }
    }
}

/// Des points relevés en jeu, la nuit : un vert fort, sans autre rouge que celui du fond. La règle d'avant, un rouge nul, les
/// manquait presque tous (23 sur 988 exemples de la partie du 28 décembre au soir) ; celle du suivi les compte.
#[test]
fn une_flamme_sans_rouge_devant_un_fond_est_comptee() {
    let taille = [64, 16];
    let mut points = fond(taille);
    let vues: [[f32; 3]; 4] = [[0.0019, 16128.0, 215.5], [0.0002, 3202.0, 15.04], [0.0091, 85.19, 0.019], [0.0, 136.0, 0.75]];
    // Deux enseignes, une feuille au soleil, un vert trop faible, une flamme entière.
    let autres = [[2.26, 296.0, 113.625], [0.3, 36.5, 14.5], [0.4, 5.0, 1.0], [0.0002, 0.75, 0.004], [512.0, 160.0, 3.0]];
    for (k, point) in vues.into_iter().chain(autres).enumerate() {
        points[100 + 7 * k] = [arrondi(point[0].max(6.2e-5)), arrondi(point[1]), arrondi(point[2]), UN];
    }
    // Le dernier des vrais n'a aucun rouge : c'est le seul que voyait la règle d'avant.
    points[121][0] = 0;
    for (suivre, comptees) in [(false, 1), (true, 4)] {
        let mut essai = Essai::avec(taille, &points, [false, suivre]);
        let jeton = essai.passage(taille);
        essai.envoyer();
        drop(jeton);
        let (image, comptes) = descendre(&mut essai, taille, 1);
        assert_eq!((image == points, comptes[SANS_ROUGE]), (true, comptees), "suivi {suivre}");
    }
}

/// Les deux interrupteurs allumés ne changent ni l'image rendue au DLSS, ni les comptes d'avant ; seule la règle des flammes sans
/// rouge est plus large.
#[test]
fn le_garde_fou_rend_la_meme_image_avec_ou_sans() {
    let taille = [193, 77];
    let mut points = cassee(taille);
    points[40] = demis([65504.0, 16384.0, 256.0]);
    points[4000] = demis([8.0, 3.0, 0.5]);
    let rendre = |avec: [bool; 2]| {
        let mut essai = Essai::avec(taille, &points, avec);
        let jeton = essai.passage(taille);
        essai.envoyer();
        drop(jeton);
        descendre(&mut essai, taille, 1)
    };
    let ((avant, comptes_avant), (apres, comptes_apres)) = (rendre([false; 2]), rendre([true; 2]));
    assert_eq!(avant, apres);
    assert_eq!(comptes_avant[..SANS_ROUGE], comptes_apres[..SANS_ROUGE]);
    assert!(comptes_avant[SANS_ROUGE] <= comptes_apres[SANS_ROUGE]);
    assert_eq!(comptes_avant[16..32], comptes_apres[16..32]);
    assert_eq!((comptes_avant[ORANGES], comptes_apres[ORANGES]), (0, 2));
    assert_eq!((comptes_avant[14], comptes_apres[14]), (0, 1), "une image comptée pour les carrés");
}
