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
//! Une image préparée d'avance peut remplacer cette couleur simple ([`super::hnh_image`]) : `image=visage.hnhimg`, un fichier à
//! côté de celui-ci. Si elle ne va pas exactement sur la texture, `de` et `vers` servent de secours s'ils sont là, et sinon la
//! texture reste comme avant ; le journal dit pourquoi. Pour une même texture la dernière ligne comprise gagne : une ligne de
//! couleur simple, puis une ligne d'image, vont donc aussi à un moteur qui ne connaît pas encore les images.
//!
//! Une ligne qui commence par `visages` vaut pour tous les visages que le fichier ne nomme pas et dont le bas du cou a la
//! couleur `de` ([`cou`]) : on ne sait pas d'avance quelle texture va avec chaque tête du jeu.
//!
//! ```text
//! visages de=#AA8365 vers=#DEB2AB relief=90 force=100
//! ```
//!
//! L'image reste compressée : seules changent les couleurs aux deux bouts de chaque bloc, jamais ses indices ni son opacité.
//! Le jeu range les blocs dans son ordre à lui sans les couper : ils se changent là où ils sont, avant le dépliage.

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path};
use std::sync::{Mutex, OnceLock};

use larp_formats::texture::{Dimension, Layout};

use super::Name;
use super::hnh_image::Image;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Teinte {
    /// La clarté de la couleur de départ, de 0 à 255.
    de: f32,
    vers: [f32; 3],
    relief: f32,
    force: f32,
}

pub(super) fn clarte([r, g, b]: [f32; 3]) -> f32 {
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

/// Ce qu'une ligne demande : une image préparée, une couleur simple, ou les deux (la couleur sert alors de secours).
struct Ligne {
    image: Option<String>,
    de: Option<[f32; 3]>,
    teinte: Option<Teinte>,
    force: f32,
}

/// Une ligne du fichier, ou rien si elle n'est pas comprise en entier ; sans nom, elle vaut pour tous les visages au cou `de`.
fn lire(ligne: &str) -> Option<(Option<(u32, u32)>, Ligne)> {
    let mut mots = ligne.split_whitespace();
    let nom = match mots.next()? {
        "visages" => None,
        nom => {
            let (chemin, numero) = nom.split_once('-')?;
            Some((u32::from_str_radix(chemin, 16).ok()?, numero.parse().ok()?))
        }
    };
    let pourcent = |texte: &str, haut: u32| texte.parse().ok().filter(|n: &u32| *n <= haut).map(|n| n as f32 / 100.0);
    let (mut de, mut vers, mut relief, mut force, mut image) = (None, None, 1.0, 1.0, None);
    for mot in mots {
        let (quoi, combien) = mot.split_once('=')?;
        match quoi {
            "de" => de = Some(couleur(combien)?),
            "vers" => vers = Some(couleur(combien)?),
            "relief" => relief = pourcent(combien, 300)?,
            "force" => force = pourcent(combien, 100)?,
            // Un fichier du même dossier, jamais ailleurs.
            "image" if !combien.is_empty() && Path::new(combien).components().all(|c| matches!(c, Component::Normal(_))) => {
                image = Some(combien.to_owned());
            }
            _ => return None,
        }
    }
    let teinte = match (de, vers) {
        (Some(de), Some(vers)) => Some(Teinte { de: clarte(de), vers, relief, force }),
        (None, None) if image.is_some() => None,
        _ => return None,
    };
    // Une image est faite pour une seule texture.
    (nom.is_some() || image.is_none()).then_some((nom, Ligne { image, de, teinte, force }))
}

/// Une texture à changer : son image préparée (et sa force), si elle se lit, et sa couleur simple.
struct Voulue {
    image: Option<(Image, f32)>,
    teinte: Option<Teinte>,
}

/// Ce que la liste demande.
#[derive(Default)]
struct Liste {
    nommees: HashMap<(u32, u32), Voulue>,
    /// Pour les visages qu'elle ne nomme pas : la couleur au bas du cou, et ce qu'ils deviennent.
    visages: Vec<([f32; 3], Teinte)>,
    /// Ceux déjà reconnus, avec la place de leur ligne : leurs autres niveaux arrivent sans de quoi les reconnaître.
    reconnus: Mutex<HashMap<(u32, u32), usize>>,
}

/// Le coin des gencives, le même sur 339 des 12 146 textures BC1 de 1024 points relevées les 28 et 29 décembre 2026 : toutes
/// ont un cou couleur de peau et viennent des quatre fichiers où sont les visages.
const GENCIVES: [f32; 3] = [156.5, 70.5, 65.5];

/// La couleur au bas du cou si cette texture est un visage : 1024 points de côté, et le plan que tous les visages partagent. Rien
/// si son niveau de 64 points n'arrive pas ici ; il vient avec tous les plus petits, donc le premier.
fn cou((layout, shift): (&Layout, u32), new: (u32, u32), offset: u64, bytes: &[u8], format: u32) -> Option<[f32; 3]> {
    const NIVEAU: u32 = 4;
    let d = &layout.desc;
    let simple = d.dimension == Dimension::Tex2d && !layout.thick && d.samples == 1 && layout.slices == 1 && layout.addressable();
    if format != 72 || !simple || [d.width << shift, d.height << shift] != [1024; 2] || !(new.0.max(shift)..new.1).contains(&NIVEAU) {
        return None;
    }
    // Le milieu des deux bouts d'un des seize blocs de côté.
    let bloc = |x, y| -> Option<[f32; 3]> {
        let debut = usize::try_from(layout.offset(NIVEAU - shift, x, y, 0).ok()?.checked_sub(offset)?).ok()?;
        let b = bytes.get(debut..debut.checked_add(4)?)?;
        let bouts = [u32::from(b[0]) | u32::from(b[1]) << 8, u32::from(b[2]) | u32::from(b[3]) << 8];
        Some(PLACES.map(|(ou, n)| bouts.map(|m| etendre(m >> ou & ((1 << n) - 1), n, None)).iter().sum::<f32>() / 2.0))
    };
    proches(bloc(15, 14)?, GENCIVES, 3.0).then(|| bloc(7, 15))?
}

fn proches(a: [f32; 3], b: [f32; 3], ecart: f32) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= ecart)
}

impl Liste {
    /// Ce que devient un visage que la liste ne nomme pas, si elle connaît la couleur de son cou ; et si c'est la première fois
    /// qu'il est reconnu. L'écart permis : les visages d'une même famille sont à moins de 4, ceux d'une autre à plus de 9.
    fn visage(&self, cle: (u32, u32), layout: (&Layout, u32), new: (u32, u32), offset: u64, bytes: &[u8], format: u32) -> Option<(&Teinte, bool)> {
        if self.visages.is_empty() || format != 72 {
            return None;
        }
        let ligne = cou(layout, new, offset, bytes, format).and_then(|cou| self.visages.iter().rposition(|(de, _)| proches(cou, *de, 6.0)));
        let mut reconnus = self.reconnus.lock().unwrap_or_else(|e| e.into_inner());
        let neuf = ligne.is_some_and(|ligne| reconnus.insert(cle, ligne).is_none());
        reconnus.get(&cle).map(|&ligne| (&self.visages[ligne].1, neuf))
    }
}

/// Ce que la liste demande, ses images lues dans `dossier`.
fn comprendre(texte: &str, dossier: &Path) -> Liste {
    let mut liste = Liste::default();
    for (n, ligne) in texte.trim_start_matches('\u{feff}').lines().enumerate() {
        let ligne = ligne.trim();
        if ligne.is_empty() || ligne.starts_with('#') {
            continue;
        }
        let Some((nom, Ligne { image, de, teinte, force })) = lire(ligne) else {
            tracing::warn!("apparence (HNH) : ligne {} pas comprise, laissée de côté", n + 1);
            continue;
        };
        let Some(nom) = nom else {
            liste.visages.extend(de.zip(teinte));
            continue;
        };
        let image = image.and_then(|image| {
            Image::lire(&dossier.join(&image), nom)
                .inspect_err(|e| tracing::warn!("apparence (HNH) : image {image} laissée de côté : {e}"))
                .ok()
        });
        if image.is_some() || teinte.is_some() {
            liste.nommees.insert(nom, Voulue { image: image.map(|i| (i, force)), teinte });
        }
    }
    liste
}

fn voulues() -> Option<&'static Liste> {
    static VOULUES: OnceLock<Option<Liste>> = OnceLock::new();
    VOULUES
        .get_or_init(|| {
            let fichier = std::env::var_os("LARP_HNH_APPARENCE").filter(|f| !f.is_empty())?;
            let texte = match std::fs::read_to_string(&fichier) {
                Ok(texte) => texte,
                Err(e) => {
                    tracing::warn!("apparence (HNH) : {} ne se lit pas ({e}) ; rien n'est changé", fichier.display());
                    return None;
                }
            };
            let liste = comprendre(&texte, Path::new(&fichier).parent().unwrap_or(Path::new("")));
            let images = liste.nommees.values().filter(|v| v.image.is_some()).count();
            let nombre = liste.nommees.len();
            tracing::info!("apparence (HNH) : {nombre} textures à changer, dont {images} par une image, d'après {}", fichier.display());
            if !liste.visages.is_empty() {
                tracing::info!("apparence (HNH) : et les visages sans ligne à eux, à la couleur de leur cou ({} familles)", liste.visages.len());
            }
            (!liste.nommees.is_empty() || !liste.visages.is_empty()).then_some(liste)
        })
        .as_ref()
}

/// Une valeur de `n` bits (et son bit partagé, s'il y en a un), de 0 à 255.
pub(super) fn etendre(q: u32, n: u32, p: Option<u32>) -> f32 {
    let (x, m) = p.map_or((q, n), |p| (q << 1 | p, n + 1));
    (if m >= 8 { x } else { x << (8 - m) | x >> (2 * m - 8) }) as f32
}

/// La valeur de `n` bits la plus proche de `v`.
pub(super) fn serrer(v: f32, n: u32, p: Option<u32>) -> u32 {
    let haut = (1u32 << n) - 1;
    let pres = (v / 255.0 * haut as f32) as u32;
    let loin = |q: u32| (etendre(q, n, p) - v).abs();
    (pres.saturating_sub(1)..=(pres + 2).min(haut)).min_by(|a, b| loin(*a).total_cmp(&loin(*b))).unwrap_or(0)
}

/// Où sont le rouge, le vert et le bleu d'un bout de bloc BC1, et sur combien de bits.
pub(super) const PLACES: [(u32, u32); 3] = [(11, 5), (5, 6), (0, 5)];

/// Les huit octets de couleur d'un bloc BC1 ; `quatre` : toujours quatre couleurs (BC2 et BC3).
pub(super) fn bc1(b: &mut [u8], change: impl Fn([f32; 3]) -> [f32; 3], quatre: bool) {
    let avant = [u32::from(b[0]) | u32::from(b[1]) << 8, u32::from(b[2]) | u32::from(b[3]) << 8];
    let [mut a, mut z] = avant.map(|m| {
        let neuf = change(PLACES.map(|(ou, n)| etendre(m >> ou & ((1 << n) - 1), n, None)));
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
            70..=72 => bc1(bloc, |c| t.changer(c), false),
            73..=78 => bc1(&mut bloc[8..], |c| t.changer(c), true),
            97..=99 => bc7(bloc, t),
            27..=29 => point(bloc, t, 0),
            _ => point(bloc, t, 2),
        }
    }
    Some(neuf)
}

/// La liste du joueur nomme-t-elle cette texture, ou son visage est-il déjà reconnu ?
pub(super) fn nommee(nom: Name) -> bool {
    let cle = (nom.path, nom.index);
    voulues().is_some_and(|v| {
        v.nommees.contains_key(&cle) || !v.visages.is_empty() && v.reconnus.lock().unwrap_or_else(|e| e.into_inner()).contains_key(&cle)
    })
}

/// Les niveaux `new` de cette texture viennent d'arriver, tels que le jeu les range (`bytes` tient son image à partir
/// d'`offset`, rangée comme `layout`, dont le premier niveau est le niveau `shift` du jeu) : les mêmes avec leurs couleurs
/// changées, si le fichier la nomme ou reconnaît son visage.
pub(super) fn teindre(
    nom: Name,
    layout: (&Layout, u32),
    new: (u32, u32),
    offset: u64,
    bytes: &[u8],
    format: u32,
) -> Option<Vec<u8>> {
    let cle = (nom.path, nom.index);
    let liste = voulues()?;
    let Some(voulue) = liste.nommees.get(&cle) else {
        let (teinte, neuf) = liste.visage(cle, layout, new, offset, bytes, format)?;
        if neuf {
            tracing::info!("apparence (HNH) : {:08X}-{} est un visage au cou de cette couleur : il change aussi", cle.0, cle.1);
        }
        return changer(teinte, offset, bytes, format);
    };
    let simple = || voulue.teinte.as_ref().and_then(|t| changer(t, offset, bytes, format));
    let (neuf, refus) = match &voulue.image {
        Some((image, force)) => match image.poser(layout, new, offset, bytes, format, *force) {
            Ok(neuf) => (Some(neuf), None),
            Err(e) => (simple(), Some(e)),
        },
        None => (simple(), None),
    };
    // Une fois par texture, et une de plus si son image ne va pas sur d'autres niveaux.
    static DITES: Mutex<Option<HashSet<(u32, u32, bool)>>> = Mutex::new(None);
    if DITES.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert((cle.0, cle.1, refus.is_some())) {
        let (chemin, numero) = cle;
        match (&neuf, refus) {
            (_, Some(e)) if neuf.is_some() => tracing::warn!("apparence (HNH) : {chemin:08X}-{numero} : image refusée, couleur simple à la place : {e}"),
            (_, Some(e)) => tracing::warn!("apparence (HNH) : {chemin:08X}-{numero} : image refusée, texture laissée telle quelle : {e}"),
            (Some(_), None) if voulue.image.is_some() => tracing::info!("apparence (HNH) : {chemin:08X}-{numero} prend son image préparée"),
            (Some(_), None) => tracing::info!("apparence (HNH) : {chemin:08X}-{numero} change de couleur"),
            (None, None) => tracing::warn!("apparence (HNH) : {chemin:08X}-{numero} laissée telle quelle (format {format})"),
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
                bc1(&mut seul, |c| teinte(relief, force).changer(c), true);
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

    /// Une liste avec ses images : la bonne est prise, une absente ou abîmée laisse la couleur simple s'il y en a une, et rien
    /// sinon ; une ligne fausse n'arrête pas les suivantes.
    #[test]
    fn une_liste_et_ses_images_se_lisent() {
        let dossier = std::env::temp_dir().join(format!("hnh-apparence-{}", std::process::id()));
        std::fs::create_dir_all(dossier.join("visages")).unwrap();
        let carte = [170u8, 131, 101, 222, 178, 171, 40, 0].repeat(64 * 64);
        let mots = [0x1A2B_3C4Du32, 7, 72, 1024, 1024, 9, 1, 64, 64, super::super::hnh_image::empreinte(&carte)];
        let mut fichier = b"HNHIMG1\n".to_vec();
        fichier.extend(mots.iter().flat_map(|m| m.to_le_bytes()));
        fichier.extend_from_slice(&carte);
        std::fs::write(dossier.join("visages/bonne.hnhimg"), &fichier).unwrap();
        std::fs::write(dossier.join("coupee.hnhimg"), &fichier[..5000]).unwrap();
        let liste = "\u{feff}# une remarque\r\n\r\n1A2B3C4D-7 image=visages/bonne.hnhimg de=#A77B65 vers=#DEB2AB force=80\r\n\
            ligne fausse\n1A2B3C4D-8 image=absente.hnhimg\n1A2B3C4D-9 image=absente.hnhimg de=#A77B65 vers=#DEB2AB\n\
            1A2B3C4D-10 image=coupee.hnhimg de=#A77B65 vers=#DEB2AB\n1A2B3C4D-11 image=visages/bonne.hnhimg\n1A2B3C4D-12 de=#A77B65 vers=#DEB2AB";
        let toutes = comprendre(liste, &dossier);
        let vue = |n| toutes.nommees.get(&(0x1A2B_3C4D, n)).map(|v| (v.image.as_ref().map(|i| i.1), v.teinte.is_some()));
        assert_eq!(vue(7), Some((Some(0.8), true)));
        assert_eq!(vue(8), None, "image absente, pas de couleur : la texture reste");
        assert_eq!((vue(9), vue(10)), (Some((None, true)), Some((None, true))));
        assert_eq!(vue(11), None, "l'image d'une autre texture");
        assert_eq!((vue(12), toutes.nommees.len()), (Some((None, true)), 4));
        // Deux lignes pour une texture : l'image gagne si elle se lit, sinon la couleur d'avant reste.
        let toutes = comprendre(
            "1A2B3C4D-7 de=#A77B65 vers=#DEB2AB\n1A2B3C4D-7 image=visages/bonne.hnhimg\n1A2B3C4D-8 de=#A77B65 vers=#DEB2AB\n1A2B3C4D-8 image=absente.hnhimg",
            &dossier,
        );
        let vue = |n| toutes.nommees.get(&(0x1A2B_3C4D, n)).map(|v| (v.image.is_some(), v.teinte.is_some()));
        assert_eq!((vue(7), vue(8)), (Some((true, false)), Some((false, true))));
        std::fs::remove_dir_all(&dossier).unwrap();
    }

    /// Un visage que la liste ne nomme pas est reconnu à ses gencives et à son cou, puis tous ses niveaux changent, même ceux qui
    /// arrivent seuls ensuite ; un autre cou, une texture sans gencives, un autre format ou d'autres dimensions ne changent pas.
    #[test]
    fn un_visage_inconnu_se_reconnait_a_son_cou() {
        let rangement = |cote: u32, mips: u32| {
            Layout::new(&Desc {
                dimension: Dimension::Tex2d,
                width: cote,
                height: cote,
                depth: 1,
                mips,
                element_bytes: 8,
                block: 4,
                samples: 1,
                swizzle: Swizzle::SW_64KB_S,
            })
            .expect("une texture ordinaire")
        };
        let bout = |[r, g, b]: [u32; 3]| (((r >> 3) << 11 | (g >> 2) << 5 | b >> 3) as u16).to_le_bytes();
        // Une texture unie, et le coin des gencives de son niveau de seize blocs.
        let texture = |l: &Layout, niveau: usize, peau: [u32; 3], gencives: [u32; 3]| {
            let mut octets = [bout(peau), bout(peau), [0; 2], [0; 2]].concat().repeat(l.size as usize / 8);
            let ou = l.offset(niveau as u32, 15, 14, 0).expect("rangé") as usize;
            octets[ou..ou + 4].copy_from_slice(&[bout(gencives), bout(gencives)].concat());
            octets
        };
        let (cou_clair, cou_de_jason, rouge) = ([169, 130, 99], [169, 123, 103], [156, 70, 65]);
        let liste = comprendre("visages de=#AA8365 vers=#DEB2AB relief=90 force=100\n1A2B3C4D-7 de=#A77B65 vers=#DEB2AB", Path::new(""));
        assert_eq!((liste.visages.len(), liste.nommees.len()), (1, 1));
        let l = rangement(1024, 9);
        let vu = |n: u32, l: &Layout, octets: &[u8], new, format| liste.visage((1, n), (l, 0), new, 0, octets, format).map(|(t, neuf)| (*t, neuf));
        let visage = texture(&l, 4, cou_clair, rouge);
        assert_eq!(vu(1, &l, &visage, (0, 1), 72), None, "pas encore reconnu : rien ne change");
        let (t, neuf) = vu(1, &l, &visage, (1, 9), 72).expect("reconnu");
        assert!(neuf && t.vers == [222.0, 178.0, 171.0] && t.relief == 0.9 && t.force == 1.0);
        assert_eq!(vu(1, &l, &visage, (0, 1), 72), Some((t, false)), "son grand niveau, seul");
        assert_eq!(vu(1, &l, &visage, (1, 9), 72), Some((t, false)), "revenu plus tard");
        assert_eq!(vu(2, &l, &texture(&l, 4, cou_de_jason, rouge), (0, 9), 72), None, "un autre cou");
        assert_eq!(vu(3, &l, &texture(&l, 4, cou_clair, cou_clair), (0, 9), 72), None, "pas un visage");
        assert_eq!(vu(4, &l, &visage, (0, 9), 77), None, "un autre format");
        let petite = rangement(512, 8);
        assert_eq!(vu(5, &petite, &texture(&petite, 3, cou_clair, rouge), (0, 8), 72), None, "d'autres dimensions");
        // La même texture sans son premier niveau, comme le jeu la donne parfois : le niveau 4 est le quatrième de cette image.
        let coupee = texture(&petite, 3, cou_clair, rouge);
        assert!(liste.visage((1, 6), (&petite, 1), (1, 9), 0, &coupee, 72).is_some());
        assert!(liste.visage((1, 7), (&petite, 1), (1, 9), 0, &coupee[..64], 72).is_none(), "coupée : rien n'est lu dehors");
        let sans = comprendre("1A2B3C4D-7 de=#A77B65 vers=#DEB2AB", Path::new(""));
        assert!(sans.visage((1, 1), (&l, 0), (0, 9), 0, &visage, 72).is_none(), "sans la ligne, rien ne change");
    }

    #[test]
    fn une_ligne_se_lit() {
        let (nom, l) = lire("1a2B3c4D-7 de=#3C3C3C vers=#D2B8CF relief=80 force=90").unwrap();
        let t = l.teinte.unwrap();
        assert_eq!((nom, l.image), (Some((0x1A2B_3C4D, 7)), None));
        assert!((t.de - 60.0).abs() < 0.01 && t.vers == ROSE && t.relief == 0.8 && t.force == 0.9);
        assert_eq!(lire("1A2B3C4D-7 de=#3C3C3C vers=#D2B8CF").unwrap().1.teinte.unwrap().relief, 1.0);
        // Une image seule, une image avec sa couleur de secours, dans un sous-dossier ou non ; jamais hors du dossier.
        let (_, seule) = lire("1A2B3C4D-7 image=a.hnhimg force=70").unwrap();
        assert!(seule.image.as_deref() == Some("a.hnhimg") && seule.teinte.is_none() && seule.force == 0.7);
        let (_, deux) = lire("1A2B3C4D-7 image=visages/a.hnhimg de=#3C3C3C vers=#D2B8CF").unwrap();
        assert!(deux.image.as_deref() == Some("visages/a.hnhimg") && deux.teinte.is_some() && deux.force == 1.0);
        let (nom, visages) = lire("visages de=#AA8365 vers=#DEB2AB relief=90").unwrap();
        assert!(nom.is_none() && visages.de == Some([170.0, 131.0, 101.0]) && visages.teinte.is_some_and(|t| t.relief == 0.9));
        for fausse in ["visages", "visages de=#AA8365", "visages image=a", "visages image=a de=#AA8365 vers=#DEB2AB"] {
            assert!(lire(fausse).is_none(), "{fausse}");
        }
        for fausse in ["1-7 image=", "1-7 image=../a", "1-7 image=C:/a", "1-7 image=/a", "1-7 image=a de=#3C3C3C", "1-7 image=a autre=1"] {
            assert!(lire(fausse).is_none(), "{fausse}");
        }
        for fausse in ["1A2B3C4D", "1A2B3C4D-7", "1A2B3C4D-7 de=#3C3C3C", "xyz-7 de=#3C3C3C vers=#D2B8CF", "1-7 de=#3C3C3C vers=rose", "1-7 de=#3C3C3C vers=#D2B8CF force=900", "1-7 de=#3C3C3C vers=#D2B8CF autre=1"] {
            assert!(lire(fausse).is_none(), "{fausse}");
        }
    }
}
