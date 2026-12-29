//! HNH, 28 déc. 2026 : change les couleurs de textures choisies au moment où le jeu les charge
//! (`LARP_HNH_APPARENCE=<fichier texte>`, coupé par défaut : rien n'est lu ni copié).
//!
//! Pour habiller un personnage autrement, il suffit de changer la couleur de ses textures : le modèle, les animations, les
//! missions et la sauvegarde ne voient rien. Une texture se nomme comme dans le relevé ([`super::hnh_releve`]) : l'empreinte de
//! son fichier et son numéro. Une ligne par texture :
//!
//! ```text
//! 1A2B3C4D-7 de=#3A3F44 vers=#D2B8CF relief=100 force=100
//! ```
//!
//! `de` est la couleur moyenne de ce qu'on veut changer, `vers` celle qu'on veut ; `relief` garde plus ou moins les plis et les
//! ombres (en %), `force` mélange avec la couleur d'avant (en %).
//!
//! L'image reste compressée : seules changent les couleurs aux deux bouts de chaque bloc, jamais ses indices ni son opacité.
//! Le jeu range les blocs dans son ordre à lui sans les couper : ils se changent là où ils sont, avant le dépliage.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use super::Name;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Teinte {
    /// La clarté de la couleur de départ, de 0 à 255.
    de: f32,
    vers: [f32; 3],
    relief: f32,
    force: f32,
}

fn clarte([r, g, b]: [f32; 3]) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

impl Teinte {
    fn changer(&self, avant: [f32; 3]) -> [f32; 3] {
        let ecart = (clarte(avant) - self.de) * self.relief;
        std::array::from_fn(|k| {
            let neuf = (self.vers[k] + ecart).clamp(0.0, 255.0);
            avant[k] + (neuf - avant[k]) * self.force
        })
    }
}

fn couleur(texte: &str) -> Option<[f32; 3]> {
    let v = u32::from_str_radix(texte.strip_prefix('#').filter(|t| t.len() == 6)?, 16).ok()?;
    Some([(v >> 16) as f32, (v >> 8 & 255) as f32, (v & 255) as f32])
}

/// Une ligne du fichier, ou rien si elle n'est pas comprise en entier.
fn lire(ligne: &str) -> Option<((u32, u32), Teinte)> {
    let mut mots = ligne.split_whitespace();
    let (chemin, numero) = mots.next()?.split_once('-')?;
    let nom = (u32::from_str_radix(chemin, 16).ok()?, numero.parse().ok()?);
    let pourcent = |texte: &str, haut: u32| texte.parse().ok().filter(|n: &u32| *n <= haut).map(|n| n as f32 / 100.0);
    let (mut de, mut vers, mut relief, mut force) = (None, None, 1.0, 1.0);
    for mot in mots {
        let (quoi, combien) = mot.split_once('=')?;
        match quoi {
            "de" => de = Some(clarte(couleur(combien)?)),
            "vers" => vers = Some(couleur(combien)?),
            "relief" => relief = pourcent(combien, 300)?,
            "force" => force = pourcent(combien, 100)?,
            _ => return None,
        }
    }
    Some((nom, Teinte { de: de?, vers: vers?, relief, force }))
}

fn teintes() -> Option<&'static HashMap<(u32, u32), Teinte>> {
    static TEINTES: OnceLock<Option<HashMap<(u32, u32), Teinte>>> = OnceLock::new();
    TEINTES
        .get_or_init(|| {
            let fichier = std::env::var_os("LARP_HNH_APPARENCE").filter(|f| !f.is_empty())?;
            let texte = match std::fs::read_to_string(&fichier) {
                Ok(texte) => texte,
                Err(e) => {
                    tracing::warn!("apparence (HNH) : {} ne se lit pas ({e}) ; rien n'est changé", fichier.display());
                    return None;
                }
            };
            let mut toutes = HashMap::new();
            for (n, ligne) in texte.trim_start_matches('\u{feff}').lines().enumerate() {
                let ligne = ligne.trim();
                if ligne.is_empty() || ligne.starts_with('#') {
                    continue;
                }
                match lire(ligne) {
                    Some((nom, teinte)) => drop(toutes.insert(nom, teinte)),
                    None => tracing::warn!("apparence (HNH) : ligne {} pas comprise, laissée de côté", n + 1),
                }
            }
            tracing::info!("apparence (HNH) : {} textures à changer, d'après {}", toutes.len(), fichier.display());
            (!toutes.is_empty()).then_some(toutes)
        })
        .as_ref()
}

/// Une valeur de `n` bits (et son bit partagé, s'il y en a un), de 0 à 255.
fn etendre(q: u32, n: u32, p: Option<u32>) -> f32 {
    let (x, m) = p.map_or((q, n), |p| (q << 1 | p, n + 1));
    (if m >= 8 { x } else { x << (8 - m) | x >> (2 * m - 8) }) as f32
}

/// La valeur de `n` bits la plus proche de `v`.
fn serrer(v: f32, n: u32, p: Option<u32>) -> u32 {
    let haut = (1u32 << n) - 1;
    let pres = (v / 255.0 * haut as f32) as u32;
    let loin = |q: u32| (etendre(q, n, p) - v).abs();
    (pres.saturating_sub(1)..=(pres + 2).min(haut)).min_by(|a, b| loin(*a).total_cmp(&loin(*b))).unwrap_or(0)
}

/// Les huit octets de couleur d'un bloc BC1 ; `quatre` : toujours quatre couleurs (BC2 et BC3).
fn bc1(b: &mut [u8], t: &Teinte, quatre: bool) {
    const PLACES: [(u32, u32); 3] = [(11, 5), (5, 6), (0, 5)];
    let avant = [u32::from(b[0]) | u32::from(b[1]) << 8, u32::from(b[2]) | u32::from(b[3]) << 8];
    let [mut a, mut z] = avant.map(|m| {
        let neuf = t.changer(PLACES.map(|(ou, n)| etendre(m >> ou & ((1 << n) - 1), n, None)));
        PLACES.iter().zip(neuf).fold(0, |m, (&(ou, n), x)| m | serrer(x, n, None) << ou)
    });
    let mut n = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
    // L'ordre des deux bouts dit si le bloc a quatre couleurs, ou trois et un trou : il doit rester le même.
    if !quatre && avant[0] > avant[1] {
        if a < z {
            std::mem::swap(&mut a, &mut z);
            n ^= 0x5555_5555;
        } else if a == z {
            n = 0;
        }
    } else if !quatre && a > z {
        std::mem::swap(&mut a, &mut z);
        // 0 et 1 s'échangent ; 2, le milieu, et 3, le trou, restent.
        n ^= !(n >> 1) & 0x5555_5555;
    }
    b[..2].copy_from_slice(&(a as u16).to_le_bytes());
    b[2..4].copy_from_slice(&(z as u16).to_le_bytes());
    b[4..8].copy_from_slice(&n.to_le_bytes());
}

/// Par mode du BC7 : ensembles, bits de partage, de rotation, de choix, de couleur, d'opacité, et bits partagés (0 aucun, 1 un
/// par bout, 2 un par ensemble).
const BC7: [[u32; 7]; 8] = [
    [3, 4, 0, 0, 4, 0, 1],
    [2, 6, 0, 0, 6, 0, 2],
    [3, 6, 0, 0, 5, 0, 0],
    [2, 6, 0, 0, 7, 0, 1],
    [1, 0, 2, 1, 5, 6, 0],
    [1, 0, 2, 0, 7, 8, 0],
    [1, 0, 0, 0, 7, 7, 1],
    [2, 6, 0, 0, 5, 5, 1],
];

fn bc7(b: &mut [u8], t: &Teinte) {
    let Ok(seize) = <[u8; 16]>::try_from(&*b) else { return };
    let mut v = u128::from_le_bytes(seize);
    let mode = v.trailing_zeros();
    let Some(&[ensembles, partage, rotation, choix, couleur, opacite, partages]) = BC7.get(mode as usize) else { return };
    let bits = |v: u128, ou: u32, n: u32| (v >> ou) as u32 & ((1 << n) - 1);
    let bouts = 2 * ensembles;
    let debut = mode + 1 + partage + rotation + choix;
    let fin = debut + bouts * (3 * couleur + opacite);
    // Une rotation range une des trois couleurs à la place de l'opacité.
    let tourne = bits(v, mode + 1, rotation);
    for bout in 0..bouts {
        let p = match partages {
            0 => None,
            1 => Some(bits(v, fin + bout, 1)),
            _ => Some(bits(v, fin + bout / 2, 1)),
        };
        let places = [0, 1, 2].map(|k: u32| {
            if tourne == k + 1 {
                (debut + 3 * bouts * couleur + bout * opacite, opacite)
            } else {
                (debut + (k * bouts + bout) * couleur, couleur)
            }
        });
        let neuf = t.changer(places.map(|(ou, n)| etendre(bits(v, ou, n), n, p)));
        for ((ou, n), x) in places.into_iter().zip(neuf) {
            v = v & !(((1u128 << n) - 1) << ou) | u128::from(serrer(x, n, p)) << ou;
        }
    }
    b.copy_from_slice(&v.to_le_bytes());
}

/// Un point de quatre octets, le rouge à la place `rouge` (0 ou 2).
fn point(b: &mut [u8], t: &Teinte, rouge: usize) {
    let places = [rouge, 1, 2 - rouge];
    let neuf = t.changer(places.map(|k| f32::from(b[k])));
    for (k, x) in places.into_iter().zip(neuf) {
        b[k] = x.round() as u8;
    }
}

/// Les octets avec leurs couleurs changées ; rien pour un format sans couleur, ou un morceau qui coupe un bloc.
fn changer(t: &Teinte, offset: u64, bytes: &[u8], format: u32) -> Option<Vec<u8>> {
    let taille = match format {
        70..=72 => 8,
        73..=78 | 97..=99 => 16,
        27..=29 | 87 | 88 | 90..=93 => 4,
        _ => return None,
    };
    if !offset.is_multiple_of(taille as u64) {
        return None;
    }
    let mut neuf = bytes.to_vec();
    for bloc in neuf.chunks_exact_mut(taille) {
        match format {
            70..=72 => bc1(bloc, t, false),
            73..=78 => bc1(&mut bloc[8..], t, true),
            97..=99 => bc7(bloc, t),
            27..=29 => point(bloc, t, 0),
            _ => point(bloc, t, 2),
        }
    }
    Some(neuf)
}

/// Des niveaux de cette texture viennent d'arriver, tels que le jeu les range : les mêmes avec leurs couleurs changées, si le
/// fichier la nomme.
pub(super) fn teindre(nom: Name, offset: u64, bytes: &[u8], format: u32) -> Option<Vec<u8>> {
    let cle = (nom.path, nom.index);
    let teinte = teintes()?.get(&cle)?;
    let neuf = changer(teinte, offset, bytes, format);
    static DITES: Mutex<Option<HashSet<(u32, u32)>>> = Mutex::new(None);
    if DITES.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(cle) {
        match neuf {
            Some(_) => tracing::info!("apparence (HNH) : {:08X}-{} change de couleur", cle.0, cle.1),
            None => tracing::warn!("apparence (HNH) : {:08X}-{} laissée telle quelle (format {format})", cle.0, cle.1),
        }
    }
    neuf
}

#[cfg(test)]
mod tests {
    use super::*;
    use larp_formats::texture::{Desc, Dimension, Layout, Swizzle};

    const ROSE: [f32; 3] = [210.0, 184.0, 207.0];

    fn teinte(relief: f32, force: f32) -> Teinte {
        Teinte { de: 60.0, vers: ROSE, relief, force }
    }

    /// Des octets quelconques, toujours les mêmes.
    fn hasard(n: usize) -> Vec<u8> {
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        (0..n)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 32) as u8
            })
            .collect()
    }

    /// Des blocs BC7 quelconques de tous les modes.
    fn blocs(n: usize) -> Vec<u8> {
        let mut octets = hasard(16 * n);
        for (k, bloc) in octets.chunks_exact_mut(16).enumerate() {
            bloc[0] = (u32::from(bloc[0]) << (k % 8 + 1) | 1 << (k % 8)) as u8;
        }
        octets
    }

    /// Le plan de chaque mode remplit les 128 bits avec les indices que la norme lui donne.
    #[test]
    fn les_huit_modes_remplissent_un_bloc() {
        let indices = [45, 46, 29, 30, 31 + 47, 31 + 31, 63, 30];
        for (mode, ([ensembles, partage, rotation, choix, couleur, opacite, partages], indices)) in BC7.into_iter().zip(indices).enumerate() {
            let p = match partages {
                0 => 0,
                1 => 2 * ensembles,
                _ => ensembles,
            };
            let bits = mode as u32 + 1 + partage + rotation + choix + 2 * ensembles * (3 * couleur + opacite) + p + indices;
            assert_eq!(bits, 128, "mode {mode}");
        }
    }

    /// Sans force, chaque octet revient, dans tous les formats et tous les modes ; un format sans couleur est refusé.
    #[test]
    fn sans_force_rien_ne_change() {
        let (octets, bc7) = (hasard(1 << 16), blocs(1 << 12));
        for format in [71, 74, 77, 28, 87] {
            assert_eq!(changer(&teinte(1.0, 0.0), 0, &octets, format).as_deref(), Some(&octets[..]), "format {format}");
        }
        assert_eq!(changer(&teinte(1.0, 0.0), 0, &bc7, 98).as_deref(), Some(&bc7[..]));
        assert_eq!(changer(&teinte(1.0, 1.0), 0, &octets, 83), None, "un relief n'a pas de couleur");
        assert_eq!(changer(&teinte(1.0, 1.0), 8, &octets, 98), None, "un bloc serait coupé");
    }

    /// Avec toute la force et sans relief, les bouts de chaque bloc prennent la couleur voulue, à un pas près, et rien d'autre ne
    /// bouge : ni le mode, ni le partage, ni l'opacité, ni les indices.
    #[test]
    fn chaque_bloc_prend_la_couleur_voulue() {
        let avant = blocs(1 << 12);
        let apres = changer(&teinte(0.0, 1.0), 0, &avant, 98).unwrap();
        for (a, b) in avant.chunks_exact(16).zip(apres.chunks_exact(16)) {
            let [a, b] = [a, b].map(|x| u128::from_le_bytes(x.try_into().unwrap()));
            let mode = a.trailing_zeros();
            let [ensembles, partage, rotation, choix, couleur, opacite, _] = BC7[mode as usize];
            let (debut, bouts) = (mode + 1 + partage + rotation + choix, 2 * ensembles);
            let couleurs = ((1u128 << (3 * bouts * couleur)) - 1) << debut;
            let tourne = (a >> (mode + 1)) as u32 & ((1 << rotation) - 1);
            if tourne == 0 {
                assert_eq!(a & !couleurs, b & !couleurs, "mode {mode}");
            } else {
                let opacites = ((1u128 << (bouts * opacite)) - 1) << (debut + 3 * bouts * couleur);
                assert_eq!(a & !(couleurs | opacites), b & !(couleurs | opacites), "mode {mode} tourné");
                continue;
            }
            for (canal, voulue) in ROSE.into_iter().enumerate() {
                for bout in 0..bouts {
                    let q = (b >> (debut + (canal as u32 * bouts + bout) * couleur)) as u32 & ((1 << couleur) - 1);
                    let ici = q as f32 * 255.0 / ((1 << couleur) - 1) as f32;
                    assert!((ici - voulue).abs() <= 255.0 / (1 << couleur) as f32 + 1.0, "mode {mode} : {ici} pour {voulue}");
                }
            }
        }
    }

    /// Un bloc BC7 du mode 6 écrit à la main, d'après la norme : sept bits par couleur, un bit partagé par bout.
    #[test]
    fn un_bloc_ecrit_a_la_main_se_relit() {
        let ecrire = |bouts: [[u128; 4]; 2], p: [u128; 2]| {
            let mut v = 1u128 << 6;
            for canal in 0..4 {
                v |= (bouts[0][canal] | bouts[1][canal] << 7) << (7 + 14 * canal);
            }
            v | p[0] << 63 | p[1] << 64 | 0x1234_5678_9ABC_DEF << 65
        };
        let mut bloc = ecrire([[20, 30, 40, 127], [60, 61, 62, 127]], [1, 0]).to_le_bytes();
        bc7(&mut bloc, &teinte(0.0, 1.0));
        // 210 = 105 x 2, 184 = 92 x 2, 207 = 103 x 2 + 1 ; le bit partagé ne bouge pas.
        assert_eq!(bloc, ecrire([[104, 91, 103, 127], [105, 92, 103, 127]], [1, 0]).to_le_bytes());
    }

    /// Le BC1 garde son nombre de couleurs et son trou, même quand la clarté des deux bouts s'inverse ou se confond.
    #[test]
    fn le_bc1_garde_ses_trous() {
        let point = |b: &[u8], k: usize| {
            let [a, z] = [0, 2].map(|i| u16::from_le_bytes([b[i], b[i + 1]]));
            let q = u32::from_le_bytes(b[4..8].try_into().unwrap()) >> (2 * k) & 3;
            (a > z, q == 3 && a <= z, [a, z, 0, 0][q as usize & 1] as u32 * u32::from(q < 2))
        };
        for bloc in hasard(1 << 15).chunks_exact(8) {
            for (relief, force) in [(1.0, 1.0), (0.0, 1.0), (3.0, 0.5)] {
                let neuf = changer(&teinte(relief, force), 0, bloc, 71).unwrap();
                for k in 0..16 {
                    assert_eq!(point(bloc, k).1, point(&neuf, k).1, "le trou du point {k}");
                }
                // Le premier bout, où qu'il soit rangé, est le premier bout d'avant, changé.
                let mut seul = bloc.to_vec();
                bc1(&mut seul, &teinte(relief, force), true);
                for k in 0..16 {
                    let q = u32::from_le_bytes(bloc[4..8].try_into().unwrap()) >> (2 * k) & 3;
                    if q < 2 {
                        let voulu = u16::from_le_bytes([seul[2 * q as usize], seul[2 * q as usize + 1]]);
                        assert_eq!(point(&neuf, k).2, u32::from(voulu), "point {k}");
                    }
                }
            }
        }
    }

    /// Changer les blocs là où le jeu les range, puis déplier, donne la même image que déplier puis changer.
    #[test]
    fn l_ordre_du_jeu_ne_compte_pas() {
        let l = Layout::new(&Desc {
            dimension: Dimension::Tex2d,
            width: 512,
            height: 256,
            depth: 1,
            mips: 10,
            element_bytes: 16,
            block: 4,
            samples: 1,
            swizzle: Swizzle::SW_64KB_S,
        })
        .expect("une texture ordinaire");
        let (rangee, hauteur) = (l.mips[0].width as usize * 16, l.mips[0].height as usize);
        let droit = blocs(rangee * hauteur / 16);
        let mut range = vec![0u8; l.size as usize];
        l.tile(&mut range, 0, 0, &droit, rangee, droit.len()).expect("rangé");
        let t = teinte(1.0, 0.8);
        let mut sorti = vec![0u8; droit.len()];
        l.detile(&changer(&t, 0, &range, 98).unwrap(), 0, 0, &mut sorti, rangee, droit.len()).expect("déplié");
        assert_eq!(sorti, changer(&t, 0, &droit, 98).unwrap());
    }

    #[test]
    fn une_ligne_se_lit() {
        let (nom, t) = lire("1a2B3c4D-7 de=#3C3C3C vers=#D2B8CF relief=80 force=90").unwrap();
        assert_eq!(nom, (0x1A2B_3C4D, 7));
        assert!((t.de - 60.0).abs() < 0.01 && t.vers == ROSE && t.relief == 0.8 && t.force == 0.9);
        assert_eq!(lire("1A2B3C4D-7 de=#3C3C3C vers=#D2B8CF").unwrap().1.relief, 1.0);
        for fausse in ["1A2B3C4D", "1A2B3C4D-7", "1A2B3C4D-7 de=#3C3C3C", "xyz-7 de=#3C3C3C vers=#D2B8CF", "1-7 de=#3C3C3C vers=rose", "1-7 de=#3C3C3C vers=#D2B8CF force=900", "1-7 de=#3C3C3C vers=#D2B8CF autre=1"] {
            assert!(lire(fausse).is_none(), "{fausse}");
        }
    }
}
