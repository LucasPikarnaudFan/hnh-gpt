//! HNH, 29 déc. 2026 : une image préparée d'avance pour une texture que le joueur a nommée (`image=<fichier>` dans
//! `apparence.txt`, [`super::hnh_apparence`]). Sans ce mot, rien n'est lu.
//!
//! Deux sortes d'images, fabriquées sur ce PC :
//!
//! * **entière** : les blocs de tous les niveaux, posés à la place de ceux du jeu ;
//! * **retouche** : une petite carte (64 x 64 cases) qui dit, pour chaque endroit, la couleur d'avant, la couleur voulue et ce
//!   qu'on garde des détails fins. La peinture vient de la carte, les pores, les cils et les poils de la vraie texture, qui n'a
//!   donc pas besoin d'être connue en entier d'avance.
//!
//! Tout est vérifié avant de toucher à un octet : le nom, la taille, le nombre de niveaux, le format, l'empreinte du fichier et,
//! pour une retouche, que la texture ressemble à celle pour laquelle la carte est faite. Au moindre écart elle reste comme avant.
//! Le travail se fait une fois, au chargement, sur une copie en mémoire vive : rien par image, et rien n'est rendu à la carte.

use std::path::Path;

use larp_formats::texture::{Dimension, Layout};

use super::hnh_apparence::{PLACES, bc1, clarte, etendre, serrer};
use super::place;

const ENTETE: &[u8; 8] = b"HNHIMG1\n";
/// Les mots de 32 bits après l'en-tête : nom (deux), format, largeur, hauteur, niveaux, sorte, cases (deux), empreinte du reste.
const MOTS: usize = 10;
const ENTIERE: u32 = 0;
const RETOUCHE: u32 = 1;
/// Aucune image préparée n'est plus grosse.
const EN_TOUT: u64 = 64 << 20;
/// L'écart moyen de clarté, sur 255, au-delà duquel une texture n'est pas celle de la carte.
const RESSEMBLE: f32 = 14.0;

/// Couleur d'avant (3), couleur voulue (3), part des détails gardée, part de leur couleur gardée.
type Case = [f32; 8];

struct Carte {
    /// 64 x 64 cases, puis 32 x 32, et ainsi de suite jusqu'à une seule.
    etages: Vec<(u32, u32, Vec<Case>)>,
}

enum Contenu {
    /// Les blocs de chaque niveau, rangée par rangée.
    Entiere(Vec<Vec<u8>>),
    Retouche(Carte),
}

pub(super) struct Image {
    format: u32,
    taille: [u32; 2],
    niveaux: u32,
    contenu: Contenu,
}

/// FNV-1a sur 32 bits : assez pour voir un fichier coupé ou abîmé.
pub(super) fn empreinte(octets: &[u8]) -> u32 {
    octets.iter().fold(0x811C_9DC5, |e, &o| (e ^ u32::from(o)).wrapping_mul(0x0100_0193))
}

/// Les octets d'un bloc de 4 x 4 points, pour les formats compressés en couleur.
fn octets_du_bloc(format: u32) -> Option<usize> {
    match format {
        70..=72 => Some(8),
        73..=78 | 97..=99 => Some(16),
        _ => None,
    }
}

/// Les blocs d'un niveau, en largeur et en hauteur.
fn blocs(taille: [u32; 2], niveau: u32) -> [u32; 2] {
    taille.map(|c| (c >> niveau).max(1).div_ceil(4))
}

impl Carte {
    fn new(largeur: u32, hauteur: u32, cases: Vec<Case>) -> Carte {
        let mut etages = vec![(largeur, hauteur, cases)];
        while let Some((l, h, cases)) = etages.last().filter(|e| e.0 > 1 || e.1 > 1) {
            let (l, h) = (*l, *h);
            let (petit_l, petit_h) = ((l / 2).max(1), (h / 2).max(1));
            let petites = (0..petit_l * petit_h)
                .map(|i| {
                    let (x, y) = (2 * (i % petit_l), 2 * (i / petit_l));
                    let quatre = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]
                        .map(|(x, y)| &cases[(y.min(h - 1) * l + x.min(l - 1)) as usize]);
                    std::array::from_fn(|k| quatre.iter().map(|c| c[k]).sum::<f32>() / 4.0)
                })
                .collect();
            etages.push((petit_l, petit_h, petites));
        }
        Carte { etages }
    }

    /// L'étage dont une case couvre au moins un point d'un niveau de `largeur` points.
    fn etage(&self, largeur: u32) -> usize {
        self.etages.iter().position(|e| e.0 <= largeur.max(1)).unwrap_or(self.etages.len() - 1)
    }

    /// La carte à cet endroit (de 0 à 1 dans chaque sens), entre ses quatre cases voisines.
    fn ici(&self, etage: usize, u: f32, v: f32) -> Case {
        let (l, h, cases) = &self.etages[etage];
        let (x, y) = ((u * *l as f32 - 0.5).clamp(0.0, (l - 1) as f32), (v * *h as f32 - 0.5).clamp(0.0, (h - 1) as f32));
        let (gauche, haut) = (x as u32, y as u32);
        let (fx, fy) = (x - gauche as f32, y - haut as f32);
        let case = |x: u32, y: u32| &cases[(y.min(h - 1) * l + x.min(l - 1)) as usize];
        let (a, b, c, d) = (case(gauche, haut), case(gauche + 1, haut), case(gauche, haut + 1), case(gauche + 1, haut + 1));
        std::array::from_fn(|k| (a[k] + (b[k] - a[k]) * fx) * (1.0 - fy) + (c[k] + (d[k] - c[k]) * fx) * fy)
    }
}

/// La couleur voulue, plus ce qui dépassait de la couleur d'avant (le détail fin).
fn retouchee(case: &Case, avant: [f32; 3]) -> [f32; 3] {
    let gris = clarte(avant) - clarte([case[0], case[1], case[2]]);
    std::array::from_fn(|k| {
        let detail = gris + (avant[k] - case[k] - gris) * case[7];
        (case[3 + k] + detail * case[6]).clamp(0.0, 255.0)
    })
}

/// Les quatre couleurs d'un bloc BC1 dont voici les deux bouts, dans l'ordre de ses indices.
fn table(bouts: [u32; 2]) -> [[f32; 3]; 4] {
    let [a, z] = bouts.map(|m| PLACES.map(|(ou, n)| etendre(m >> ou & ((1 << n) - 1), n, None)));
    let entre = |q: f32| std::array::from_fn(|k| a[k] + (z[k] - a[k]) * q);
    if bouts[0] > bouts[1] { [a, z, entre(1.0 / 3.0), entre(2.0 / 3.0)] } else { [a, z, entre(0.5), [0.0; 3]] }
}

/// Les seize points d'un bloc BC1.
fn points(bloc: &[u8]) -> [[f32; 3]; 16] {
    let table = table([0, 2].map(|i| u32::from(bloc[i]) | u32::from(bloc[i + 1]) << 8));
    let n = u32::from_le_bytes([bloc[4], bloc[5], bloc[6], bloc[7]]);
    std::array::from_fn(|i| table[(n >> (2 * i) & 3) as usize])
}

/// Un bloc à quatre couleurs avec ces deux bouts, ses indices au plus près, et l'erreur qui reste.
fn avec_ces_bouts(voulus: &[[f32; 3]; 16], bouts: [[f32; 3]; 2]) -> (f32, [u8; 8], u32) {
    let [mut a, mut z] =
        bouts.map(|c| PLACES.iter().zip(c).fold(0, |m, (&(ou, n), x)| m | serrer(x.clamp(0.0, 255.0), n, None) << ou));
    if a < z {
        std::mem::swap(&mut a, &mut z);
    }
    let table = table([a, z]);
    // Deux bouts égaux : le bloc n'a que trois couleurs, et la quatrième est un trou.
    let combien = if a == z { 1 } else { 4 };
    let (mut erreur, mut indices) = (0.0, 0);
    for (i, voulu) in voulus.iter().enumerate() {
        let loin = |c: &[f32; 3]| c.iter().zip(voulu).map(|(a, b)| (a - b) * (a - b)).sum::<f32>();
        let (q, e) = (0..combien).map(|q| (q, loin(&table[q]))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, 0.0));
        erreur += e;
        indices |= (q as u32) << (2 * i);
    }
    let mut bloc = [0; 8];
    bloc[..2].copy_from_slice(&(a as u16).to_le_bytes());
    bloc[2..4].copy_from_slice(&(z as u16).to_le_bytes());
    bloc[4..].copy_from_slice(&indices.to_le_bytes());
    (erreur, bloc, indices)
}

/// Seize points en un bloc BC1 : les bouts sur l'axe principal des couleurs, puis repris une fois au mieux de leurs indices.
fn replier(voulus: &[[f32; 3]; 16]) -> [u8; 8] {
    let milieu: [f32; 3] = std::array::from_fn(|k| voulus.iter().map(|p| p[k]).sum::<f32>() / 16.0);
    let ecarts = voulus.map(|p| -> [f32; 3] { std::array::from_fn(|k| p[k] - milieu[k]) });
    let mut axe = [1.0f32; 3];
    for _ in 0..6 {
        let suivant: [f32; 3] =
            std::array::from_fn(|i| ecarts.iter().map(|e| e[i] * (e[0] * axe[0] + e[1] * axe[1] + e[2] * axe[2])).sum());
        let long = suivant.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        if long < 1e-3 {
            break;
        }
        axe = suivant.map(|x| x / long);
    }
    let norme: f32 = axe.iter().map(|x| x * x).sum();
    let places = ecarts.map(|e| (e[0] * axe[0] + e[1] * axe[1] + e[2] * axe[2]) / norme);
    let (bas, haut) = places.iter().fold((0.0f32, 0.0f32), |(b, h), &p| (b.min(p), h.max(p)));
    let bout = |t: f32| -> [f32; 3] { std::array::from_fn(|k| milieu[k] + axe[k] * t) };
    let (erreur, bloc, indices) = avec_ces_bouts(voulus, [bout(haut), bout(bas)]);
    // Les deux bouts qui font le moins d'erreur avec ces indices.
    let (mut aa, mut az, mut zz, mut pa, mut pz) = (0.0f32, 0.0f32, 0.0f32, [0.0f32; 3], [0.0f32; 3]);
    for (i, p) in voulus.iter().enumerate() {
        let z = [0.0, 1.0, 1.0 / 3.0, 2.0 / 3.0][(indices >> (2 * i) & 3) as usize];
        let a = 1.0 - z;
        aa += a * a;
        az += a * z;
        zz += z * z;
        for k in 0..3 {
            pa[k] += a * p[k];
            pz[k] += z * p[k];
        }
    }
    let det = aa * zz - az * az;
    if det < 1e-3 {
        return bloc;
    }
    let mieux = [
        std::array::from_fn(|k| (zz * pa[k] - az * pz[k]) / det),
        std::array::from_fn(|k| (aa * pz[k] - az * pa[k]) / det),
    ];
    let (autre, reprise, _) = avec_ces_bouts(voulus, mieux);
    if autre < erreur { reprise } else { bloc }
}

impl Image {
    pub(super) fn lire(fichier: &Path, nom: (u32, u32)) -> Result<Image, String> {
        let taille = std::fs::metadata(fichier).map_err(|e| format!("elle ne se lit pas ({e})"))?.len();
        if taille > EN_TOUT {
            return Err(format!("elle est trop grosse ({} Mio)", taille >> 20));
        }
        let octets = std::fs::read(fichier).map_err(|e| format!("elle ne se lit pas ({e})"))?;
        Image::comprendre(&octets, nom).map_err(str::to_owned)
    }

    fn comprendre(octets: &[u8], nom: (u32, u32)) -> Result<Image, &'static str> {
        let suite = octets.strip_prefix(ENTETE).ok_or("ce n'est pas une image préparée")?;
        let (mots, reste) = suite.split_at_checked(4 * MOTS).ok_or("le fichier est coupé")?;
        let mots: [u32; MOTS] =
            std::array::from_fn(|i| u32::from_le_bytes([mots[4 * i], mots[4 * i + 1], mots[4 * i + 2], mots[4 * i + 3]]));
        let [chemin, numero, format, largeur, hauteur, niveaux, sorte, cases_l, cases_h, somme] = mots;
        if (chemin, numero) != nom {
            return Err("elle est faite pour une autre texture");
        }
        if somme != empreinte(reste) {
            return Err("le fichier est coupé ou abîmé");
        }
        let bloc = octets_du_bloc(format).ok_or("son format n'est pas une image de couleur compressée")?;
        let taille = [largeur, hauteur];
        if taille.iter().any(|&c| c == 0 || c > 1 << 14) || niveaux == 0 || niveaux > 32 - largeur.max(hauteur).leading_zeros() {
            return Err("ses dimensions ne vont pas");
        }
        let contenu = match sorte {
            ENTIERE => {
                let (mut reste, mut tous) = (reste, Vec::new());
                for niveau in 0..niveaux {
                    let [l, h] = blocs(taille, niveau);
                    let (ce, suite) = reste.split_at_checked(l as usize * h as usize * bloc).ok_or("il manque des niveaux")?;
                    tous.push(ce.to_vec());
                    reste = suite;
                }
                if !reste.is_empty() {
                    return Err("elle a trop d'octets");
                }
                Contenu::Entiere(tous)
            }
            RETOUCHE => {
                if bloc != 8 {
                    return Err("une retouche ne sait changer que le format BC1");
                }
                if [cases_l, cases_h].iter().any(|&c| !(1..=1024).contains(&c)) || reste.len() != cases_l as usize * cases_h as usize * 8 {
                    return Err("sa carte n'a pas la bonne taille");
                }
                let case = |c: &[u8]| -> Case {
                    std::array::from_fn(|k| if k < 6 { f32::from(c[k]) } else { f32::from(c[k]) / 100.0 })
                };
                Contenu::Retouche(Carte::new(cases_l, cases_h, reste.chunks_exact(8).map(case).collect()))
            }
            _ => return Err("sa sorte n'est pas connue"),
        };
        Ok(Image { format, taille, niveaux, contenu })
    }

    /// Les niveaux `new` d'une texture, tels que le jeu les range (`bytes` tient son image à partir d'`offset`, rangée comme
    /// `layout`, dont le premier niveau est le niveau `shift` du jeu) : les mêmes, avec cette image. `force` : 1 = toute.
    pub(super) fn poser(
        &self,
        (layout, shift): (&Layout, u32),
        new: (u32, u32),
        offset: u64,
        bytes: &[u8],
        format: u32,
        force: f32,
    ) -> Result<Vec<u8>, String> {
        let d = &layout.desc;
        if d.dimension != Dimension::Tex2d || layout.thick || d.samples != 1 || layout.slices != 1 || !layout.addressable() {
            return Err("la texture du jeu n'est pas une image simple".into());
        }
        let ici = (format, [d.width << shift, d.height << shift], d.mips + shift);
        if ici != (self.format, self.taille, self.niveaux) {
            let ((f, [l, h], n), [pl, ph]) = (ici, self.taille);
            return Err(format!(
                "le jeu a {l}x{h}, {n} niveaux, format {f} ; l'image préparée {pl}x{ph}, {} niveaux, format {}",
                self.niveaux, self.format
            ));
        }
        let bloc = octets_du_bloc(format).ok_or("format sans couleur")?;
        let fin = offset + bytes.len() as u64;
        let mut neuf = bytes.to_vec();
        for niveau in new.0.max(shift)..new.1.min(self.niveaux) {
            let (a, b) = place(layout, niveau - shift, 0);
            if a < offset || b > fin {
                // Ce niveau n'est pas entier ici : le jeu ne l'aura pas non plus.
                continue;
            }
            let [l, h] = blocs(self.taille, niveau);
            let m = &layout.mips[(niveau - shift) as usize];
            if [m.width, m.height] != [l, h] || d.element_bytes as usize != bloc {
                return Err(format!("le niveau {niveau} n'a pas la taille attendue"));
            }
            let ou = |x: u32, y: u32| -> Result<std::ops::Range<usize>, String> {
                let debut = layout.offset(niveau - shift, x, y, 0).map_err(|e| format!("rangement inconnu ({e:?})"))?;
                let debut = debut.checked_sub(offset).ok_or("rangement inconnu")? as usize;
                (debut + bloc <= bytes.len()).then_some(debut..debut + bloc).ok_or_else(|| "rangement inconnu".to_owned())
            };
            match &self.contenu {
                Contenu::Entiere(tous) => {
                    for (i, voulu) in tous[niveau as usize].chunks_exact(bloc).enumerate() {
                        let ici = ou(i as u32 % l, i as u32 / l)?;
                        neuf[ici].copy_from_slice(voulu);
                    }
                }
                Contenu::Retouche(carte) => retoucher(carte, self.taille, niveau, force, |x, y| ou(x, y), &mut neuf)?,
            }
        }
        Ok(neuf)
    }
}

/// Retouche un niveau entier, là où `ou` dit que ses blocs sont.
fn retoucher(
    carte: &Carte,
    taille: [u32; 2],
    niveau: u32,
    force: f32,
    ou: impl Fn(u32, u32) -> Result<std::ops::Range<usize>, String>,
    neuf: &mut [u8],
) -> Result<(), String> {
    let [l, h] = blocs(taille, niveau);
    let [large, haut] = taille.map(|c| (c >> niveau).max(1));
    let etage = carte.etage(large);
    let melange = |avant: [f32; 3], apres: [f32; 3]| -> [f32; 3] { std::array::from_fn(|k| avant[k] + (apres[k] - avant[k]) * force) };
    // Un bloc plus petit qu'une demi-case : la retouche y est la même partout, et changer ses deux bouts suffit (rien d'autre du
    // bloc ne bouge). Sinon chaque point a la sienne, et le bloc est refait.
    let par_les_bouts = 8 * carte.etages[0].0 <= large && 8 * carte.etages[0].1 <= haut;
    let (mut ecart, mut combien) = (0.0f64, 0u32);
    for y in 0..h {
        for x in 0..l {
            let bloc = &mut neuf[ou(x, y)?];
            let avant = points(bloc);
            let centre = carte.ici(etage, (4 * x + 2) as f32 / large as f32, (4 * y + 2) as f32 / haut as f32);
            if large >= carte.etages[0].0 && haut >= carte.etages[0].1 {
                let ici = avant.iter().map(|&p| clarte(p)).sum::<f32>() / 16.0;
                ecart += f64::from((ici - clarte([centre[0], centre[1], centre[2]])).abs());
                combien += 1;
            }
            if par_les_bouts {
                bc1(bloc, |c| melange(c, retouchee(&centre, c)), false);
                continue;
            }
            let apres: [[f32; 3]; 16] = std::array::from_fn(|i| {
                let (px, py) = (4 * x + i as u32 % 4, 4 * y + i as u32 / 4);
                let case = carte.ici(etage, (px as f32 + 0.5) / large as f32, (py as f32 + 0.5) / haut as f32);
                melange(avant[i], retouchee(&case, avant[i]))
            });
            // Là où rien ne change, le bloc du jeu reste tel quel.
            if avant.iter().flatten().zip(apres.iter().flatten()).any(|(a, b)| (a - b).abs() >= 0.5) {
                bloc.copy_from_slice(&replier(&apres));
            }
        }
    }
    let ecart = if combien > 0 { (ecart / f64::from(combien)) as f32 } else { 0.0 };
    if ecart > RESSEMBLE {
        return Err(format!("la texture ne ressemble pas à celle de la carte (écart moyen {ecart:.0} au niveau {niveau})"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use larp_formats::texture::{Desc, Swizzle};

    const NOM: (u32, u32) = (0x5D03_373B, 5870);

    fn rangement(cote: u32, mips: u32) -> Layout {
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
    }

    fn fichier(sorte: u32, taille: [u32; 2], niveaux: u32, cases: [u32; 2], reste: &[u8]) -> Vec<u8> {
        let mots = [NOM.0, NOM.1, 72, taille[0], taille[1], niveaux, sorte, cases[0], cases[1], empreinte(reste)];
        let mut f = ENTETE.to_vec();
        f.extend(mots.iter().flat_map(|m| m.to_le_bytes()));
        f.extend_from_slice(reste);
        f
    }

    /// Des octets quelconques, toujours les mêmes.
    fn hasard(n: usize, graine: u64) -> Vec<u8> {
        let mut x = graine;
        (0..n)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 32) as u8
            })
            .collect()
    }

    /// Une image unie, avec un peu de grain, dans tous ses niveaux, telle que le jeu la range.
    fn peau(l: &Layout, couleur: [f32; 3], grain: f32) -> Vec<u8> {
        let mut image = vec![0u8; l.size as usize];
        for (niveau, m) in l.mips.iter().enumerate() {
            let bruit = hasard((m.width * m.height * 16) as usize, 0x9E37_79B9_7F4A_7C15 + niveau as u64);
            let mut droit = Vec::new();
            for seize in bruit.chunks_exact(16) {
                let p = std::array::from_fn(|i| couleur.map(|c| c + (f32::from(seize[i]) / 255.0 - 0.5) * grain));
                droit.extend_from_slice(&replier(&p));
            }
            l.tile(&mut image, niveau as u32, 0, &droit, m.width as usize * 8, droit.len()).expect("rangé");
        }
        image
    }

    fn deplie(l: &Layout, image: &[u8], niveau: u32) -> Vec<u8> {
        let m = &l.mips[niveau as usize];
        let mut droit = vec![0u8; (m.width * m.height * 8) as usize];
        let n = droit.len();
        l.detile(image, niveau, 0, &mut droit, m.width as usize * 8, n).expect("déplié");
        droit
    }

    fn carte(avant: [u8; 3], apres: [u8; 3], details: u8, couleur: u8) -> Vec<u8> {
        [avant[0], avant[1], avant[2], apres[0], apres[1], apres[2], details, couleur].repeat(64 * 64)
    }

    /// Une image entière prend la place de chaque niveau, dans l'image du jeu comme dans un morceau, et nulle part ailleurs.
    #[test]
    fn une_image_entiere_prend_toute_la_place() {
        let l = rangement(512, 10);
        assert!(l.first_tail_mip > 0, "le niveau 0 est à part, les petits niveaux partagent un bloc");
        let droits: Vec<Vec<u8>> = l.mips.iter().enumerate().map(|(n, m)| hasard((m.width * m.height * 8) as usize, 77 + n as u64)).collect();
        let image = Image::comprendre(&fichier(ENTIERE, [512, 512], 10, [0, 0], &droits.concat()), NOM).expect("comprise");
        let jeu = hasard(l.size as usize, 5);
        let neuf = image.poser((&l, 0), (0, 10), 0, &jeu, 72, 1.0).expect("posée");
        for (niveau, droit) in droits.iter().enumerate() {
            assert!(&deplie(&l, &neuf, niveau as u32) == droit, "niveau {niveau}");
        }
        // Le niveau 0 seul, lu à part : les mêmes octets, et les autres niveaux n'y sont pas.
        let (a, b) = place(&l, 0, 0);
        let seul = image.poser((&l, 0), (0, 1), a, &jeu[a as usize..b as usize], 72, 1.0).expect("posée");
        assert!(seul == neuf[a as usize..b as usize]);
        // Un niveau que la lecture n'apporte pas ne bouge pas, ni un niveau qu'elle n'apporte pas en entier.
        let suite = image.poser((&l, 0), (1, 10), 0, &jeu, 72, 1.0).expect("posée");
        assert!(deplie(&l, &suite, 0) == deplie(&l, &jeu, 0) && deplie(&l, &suite, 1) == droits[1]);
        let coupe = &jeu[a as usize + 8..b as usize];
        assert!(image.poser((&l, 0), (0, 1), a + 8, coupe, 72, 1.0).expect("rien à poser") == coupe);
        // La même texture vue à partir de son niveau 2.
        let petite = rangement(128, 8);
        let jeu = hasard(petite.size as usize, 6);
        let neuf = image.poser((&petite, 2), (2, 10), 0, &jeu, 72, 1.0).expect("posée");
        assert!(deplie(&petite, &neuf, 0) == droits[2] && deplie(&petite, &neuf, 3) == droits[5]);
    }

    /// Au moindre écart, rien n'est posé : taille, niveaux, format, nom, fichier abîmé ou coupé.
    #[test]
    fn au_moindre_ecart_rien_n_est_pose() {
        let l = rangement(256, 9);
        let reste = hasard(l.mips.iter().map(|m| (m.width * m.height * 8) as usize).sum(), 9);
        let bon = fichier(ENTIERE, [256, 256], 9, [0, 0], &reste);
        let image = Image::comprendre(&bon, NOM).expect("comprise");
        let jeu = vec![0u8; l.size as usize];
        assert!(image.poser((&l, 0), (0, 9), 0, &jeu, 72, 1.0).is_ok());
        assert!(image.poser((&l, 0), (0, 9), 0, &jeu, 71, 1.0).is_err(), "autre format");
        assert!(image.poser((&l, 1), (1, 9), 0, &jeu, 72, 1.0).is_err(), "autre taille");
        let (autre, huit) = (rangement(512, 10), rangement(256, 8));
        assert!(image.poser((&autre, 0), (0, 10), 0, &vec![0; autre.size as usize], 72, 1.0).is_err(), "autre texture");
        assert!(image.poser((&huit, 0), (0, 8), 0, &vec![0; huit.size as usize], 72, 1.0).is_err(), "un niveau de moins");
        assert!(Image::comprendre(&bon, (NOM.0, 1)).is_err(), "autre nom");
        assert!(Image::comprendre(&bon[..bon.len() - 1], NOM).is_err(), "fichier coupé");
        assert!(Image::comprendre(&bon[..20], NOM).is_err(), "en-tête coupé");
        assert!(Image::comprendre(b"autre chose", NOM).is_err());
        let mut abime = bon.clone();
        abime[1000] ^= 1;
        assert!(Image::comprendre(&abime, NOM).is_err(), "un bit changé");
        for (sorte, taille, niveaux, cases) in [
            (ENTIERE, [256, 256], 8, [0, 0]),
            (ENTIERE, [256, 256], 10, [0, 0]),
            (ENTIERE, [0, 256], 9, [0, 0]),
            (RETOUCHE, [256, 256], 9, [64, 64]),
            (RETOUCHE, [256, 256], 9, [0, 0]),
            (7, [256, 256], 9, [0, 0]),
        ] {
            assert!(Image::comprendre(&fichier(sorte, taille, niveaux, cases, &reste), NOM).is_err(), "{sorte} {taille:?} {niveaux} {cases:?}");
        }
    }

    /// Une carte qui ne demande rien ne change aucun octet, à aucun niveau.
    #[test]
    fn une_carte_neutre_ne_change_rien() {
        let l = rangement(1024, 11);
        let jeu = peau(&l, [170.0, 131.0, 101.0], 12.0);
        let image = Image::comprendre(&fichier(RETOUCHE, [1024, 1024], 11, [64, 64], &carte([170, 131, 101], [170, 131, 101], 100, 100)), NOM).unwrap();
        assert!(image.poser((&l, 0), (0, 11), 0, &jeu, 72, 1.0).unwrap() == jeu);
        // Sans force, une autre carte non plus.
        let image = Image::comprendre(&fichier(RETOUCHE, [1024, 1024], 11, [64, 64], &carte([170, 131, 101], [222, 178, 171], 40, 0)), NOM).unwrap();
        assert!(image.poser((&l, 0), (0, 11), 0, &jeu, 72, 0.0).unwrap() == jeu);
    }

    /// La peau prend la couleur voulue à tous les niveaux, son grain diminue, et une zone que la carte laisse ne bouge pas.
    #[test]
    fn la_peau_prend_la_couleur_voulue() {
        let l = rangement(1024, 11);
        let jeu = peau(&l, [170.0, 131.0, 101.0], 40.0);
        let mut cases = carte([170, 131, 101], [222, 178, 171], 40, 0);
        // Le quart en bas à droite reste.
        for y in 32..64 {
            for x in 32..64 {
                cases[8 * (y * 64 + x)..][..8].copy_from_slice(&[170, 131, 101, 170, 131, 101, 100, 100]);
            }
        }
        let image = Image::comprendre(&fichier(RETOUCHE, [1024, 1024], 11, [64, 64], &cases), NOM).unwrap();
        let neuf = image.poser((&l, 0), (0, 11), 0, &jeu, 72, 1.0).unwrap();
        let ecart = |blocs: &[u8], milieu: [f32; 3]| {
            let tous: Vec<[f32; 3]> = blocs.chunks_exact(8).flat_map(points).collect();
            let moyenne: [f32; 3] = std::array::from_fn(|k| tous.iter().map(|p| p[k]).sum::<f32>() / tous.len() as f32);
            for k in 0..3 {
                assert!((moyenne[k] - milieu[k]).abs() < 4.0, "{moyenne:?} pour {milieu:?}");
            }
            (tous.iter().map(|&p| (clarte(p) - clarte(moyenne)).powi(2)).sum::<f32>() / tous.len() as f32).sqrt()
        };
        for niveau in 0..6 {
            let large = l.mips[niveau as usize].width as usize * 8;
            let (avant, apres) = (deplie(&l, &jeu, niveau), deplie(&l, &neuf, niveau));
            // Le coin en haut à gauche est retouché ; loin de la limite, le coin en bas à droite est resté à l'octet.
            let coin = |d: &[u8], bas: bool| -> Vec<u8> {
                let n = d.len() / large;
                (0..n / 4).flat_map(|r| if bas { d[(n - 1 - r) * large..][large * 3 / 4..large].to_vec() } else { d[r * large..][..large / 4].to_vec() }).collect()
            };
            let (grain, reste) = (ecart(&coin(&avant, false), [170.0, 131.0, 101.0]), ecart(&coin(&apres, false), [222.0, 178.0, 171.0]));
            assert!(reste < grain * 0.6, "niveau {niveau} : grain {grain} puis {reste}");
            assert!(coin(&avant, true) == coin(&apres, true), "niveau {niveau}");
        }
        // Les tout petits niveaux aussi ; le dernier est la moyenne de tout.
        let dernier = points(&deplie(&l, &neuf, 10))[0];
        assert!((dernier[2] - (171.0 * 3.0 + 101.0) / 4.0).abs() < 8.0, "{dernier:?}");
    }

    /// La carte d'une peau ne va pas sur une texture qui n'y ressemble pas.
    #[test]
    fn une_autre_texture_est_refusee() {
        let l = rangement(1024, 11);
        let image = Image::comprendre(&fichier(RETOUCHE, [1024, 1024], 11, [64, 64], &carte([170, 131, 101], [222, 178, 171], 40, 0)), NOM).unwrap();
        for (couleur, prise) in [([170.0, 131.0, 101.0], true), ([176.0, 126.0, 104.0], true), ([60.0, 60.0, 60.0], false), ([240.0, 240.0, 240.0], false)] {
            assert_eq!(image.poser((&l, 0), (0, 11), 0, &peau(&l, couleur, 10.0), 72, 1.0).is_ok(), prise, "{couleur:?}");
        }
        // Un seul grand niveau suffit à la refuser.
        let (a, b) = place(&l, 0, 0);
        let grise = peau(&l, [60.0, 60.0, 60.0], 10.0);
        assert!(image.poser((&l, 0), (0, 1), a, &grise[a as usize..b as usize], 72, 1.0).is_err());
    }

    /// Un bloc refait reste près des seize points voulus : exact pour deux couleurs, à quelques pas près pour un dégradé.
    #[test]
    fn un_bloc_refait_est_proche() {
        let loin = |voulus: &[[f32; 3]; 16]| {
            let faits = points(&replier(voulus));
            voulus.iter().flatten().zip(faits.iter().flatten()).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max)
        };
        assert!(loin(&[[222.0, 178.0, 171.0]; 16]) <= 4.2);
        assert!(loin(&std::array::from_fn(|i| if i % 3 == 0 { [90.0, 60.0, 66.0] } else { [222.0, 178.0, 171.0] })) <= 6.0);
        assert!(loin(&std::array::from_fn(|i| [100.0 + 6.0 * i as f32, 80.0 + 5.0 * i as f32, 70.0 + 4.0 * i as f32])) <= 18.0);
        for seize in hasard(16 * 3 * 200, 3).chunks_exact(48) {
            // Même un bloc au hasard donne quatre couleurs, jamais le trou.
            let bloc = replier(&std::array::from_fn(|i| std::array::from_fn(|k| f32::from(seize[3 * i + k]))));
            let [a, z] = [0, 2].map(|i| u16::from_le_bytes([bloc[i], bloc[i + 1]]));
            assert!(a > z || (a == z && bloc[4..] == [0; 4]));
        }
    }
}
