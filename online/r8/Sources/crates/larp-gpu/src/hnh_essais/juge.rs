//! HNH, 24 déc. 2026 : les essais ([`super`]) jugés par le moteur lui-même pendant la partie
//! (`LARP_HNH_ESSAIS_JUGE=<fichier>`, coupé par défaut).
//!
//! À la fin de chaque tour complet de paires, chaque réglage alterné est :
//! - GARDÉ, donc allumé pour de bon, s'il enlève au moins 0,3 ms par image avec un intervalle
//!   entièrement sous zéro, sans nettement plus d'images longues, ni de gels ; ou, depuis le
//!   28 déc., s'il enlève au moins une image longue sur quatre, là aussi avec un intervalle
//!   entièrement sous zéro, sans rien coûter de net ni faire plus de gels ;
//! - LAISSÉ, donc coupé pour de bon, s'il coûte, si l'intervalle dit qu'il ne peut gagner
//!   d'aucune des deux façons, ou après [`PAIRES_MAX`] paires sans réponse ;
//! - alterné encore, sinon.
//!
//! Ce sont les règles du lecteur du fichier des essais (`essai\lire_essais.py`), écrites avant
//! toute mesure, avec un intervalle plus large : le lecteur juge une fois, le juge à chaque tour,
//! et regarder vingt fois avec un intervalle à 95 % garde une fois sur dix ce qui ne fait rien.
//!
//! Une image longue (plus d'une fois et demie l'image médiane de sa paire) ne compte dans la
//! durée que pour cette limite : elle tombe au hasard d'un côté ou de l'autre et cacherait le
//! reste. Elle est comptée à part. Ces images viennent par paquets : leur écart se juge donc par
//! paire, comme celui de la durée, et demande bien plus de paires (une image sur cent environ).
//!
//! Le fichier garde une ligne par paire et par décision, sans rien du jeu : une partie courte
//! compte pour la suivante. Il ne vaut que pour un moteur et un mode d'image : au lanceur d'en
//! donner un autre quand l'un des deux change. L'effacer efface ce qui a été appris.

use std::io::Write;
use std::path::Path;

use super::{Ligne, NOMS, lire, noms, tour};

/// Ce qu'un réglage doit enlever par image pour être gardé, en µs.
const GAIN_US: f64 = 300.0;
/// Une image est longue au-delà d'autant de fois l'image médiane de sa paire.
const LONGUE: f64 = 1.5;
const GEL_US: u64 = 100_000;
const ARRET_US: u64 = 1_000_000;
/// Le début d'une fenêtre, laissé : le changement s'installe.
const INSTALLE_US: u64 = 250_000;
/// Une fenêtre avec moins d'images ne dit rien.
const IMAGES_MIN: usize = 8;
/// Aucune décision avant, et pas deux regards plus proches ; fin de l'essai.
const PAIRES_MIN: usize = 8;
const PAIRES_MAX: usize = 900;
/// La part de ses images longues qu'un réglage doit enlever pour être gardé pour cela seul, et le
/// nombre de paires avant lequel rien ne dit qu'il ne le peut pas.
const MOINS: f64 = 0.25;
const PAIRES_LONGUES: usize = 200;
/// La demi-largeur de l'intervalle, en erreurs types : sous ce nombre de paires, puis au-delà.
/// Avec des fenêtres d'une seconde, sur les images de trois vraies parties sans aucun réglage :
/// ce qui ne fait rien est gardé 2 fois sur 100 au plus ; ce qui rend 2 ms l'est toujours, après
/// 30 à 70 s ; 1 ms toujours, après 1 à 2 min 30 ; 0,5 ms sept fois sur dix au moins.
const PAIRES_SURES: usize = 40;
const LARGE: f64 = 3.3;
const ETROIT: f64 = 2.7;
/// Paires gardées d'une partie à l'autre.
const PAIRES_GARDEES: usize = 2_000;

/// Les inconnues : l'effet de chaque réglage, et celui de mille dessins de plus.
const K: usize = NOMS.len() + 1;
/// Une paire : le sens de chaque réglage et son écart de dessins, puis son écart de durée.
type Rang = ([f64; K], f64);

/// Une fenêtre qui se remplit : la durée de ses images et leurs dessins.
#[derive(Clone, Debug)]
struct Fenetre {
    numero: u64,
    alternes: u32,
    allumes: u32,
    temps_us: u64,
    durees_us: Vec<u32>,
    dessins: u64,
}

impl Fenetre {
    /// La durée moyenne d'une image, celles au-delà de `limite` comptées pour elle.
    fn moyenne_us(&self, limite: u32) -> f64 {
        self.durees_us.iter().map(|&d| f64::from(d.min(limite))).sum::<f64>() / self.durees_us.len() as f64
    }

    fn longues(&self, limite: u32) -> u32 {
        self.durees_us.iter().filter(|&&d| d > limite).count() as u32
    }
}

/// Au-delà, une image des deux fenêtres `a` et `b` est longue.
fn limite_us(a: &Fenetre, b: &Fenetre) -> u32 {
    let mut durees: Vec<u32> = a.durees_us.iter().chain(&b.durees_us).copied().collect();
    let milieu = durees.len() / 2;
    (f64::from(*durees.select_nth_unstable(milieu).1) * LONGUE) as u32
}

/// Deux fenêtres voisines, l'une l'inverse de l'autre : ce que la seconde a de plus, par image.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Paire {
    alternes: u32,
    /// Allumés dans la seconde, parmi eux.
    allumes: u32,
    duree_us: f64,
    dessins: f64,
    /// Les images longues de la première, et de la seconde.
    longues: [u32; 2],
}

impl Paire {
    fn longues_de_plus(&self) -> f64 {
        f64::from(self.longues[1]) - f64::from(self.longues[0])
    }

    /// 1 : `g` est allumé dans la seconde ; -1 : dans la première ; 0 : il n'alternait pas.
    /// Rien : seulement une partie de `g` alternait, la paire ne dit rien de lui.
    fn sens(&self, g: u32) -> Option<f64> {
        match (self.alternes & g, self.allumes & g) {
            (0, _) => Some(0.0),
            (a, s) if a == g && s == g => Some(1.0),
            (a, 0) if a == g => Some(-1.0),
            _ => None,
        }
    }

    fn ecrire(&self) -> String {
        let [avant, apres] = self.longues;
        format!("paire;{};{};{:.1};{:.1};{avant};{apres}", noms(self.alternes), noms(self.allumes), self.duree_us, self.dessins)
    }

    fn lire(champs: &[&str]) -> Option<Self> {
        let &["paire", alternes, allumes, duree, dessins, avant, apres] = champs else { return None };
        let bits = |t: &str| if t == "aucun" { Some(0) } else { Some(lire(t).ok()?.into_iter().fold(0, |r, g| r | g)) };
        let (alternes, allumes) = (bits(alternes)?, bits(allumes)?);
        let (duree_us, dessins) = (duree.parse::<f64>().ok()?, dessins.parse::<f64>().ok()?);
        let longues = [avant.parse().ok()?, apres.parse().ok()?];
        (alternes != 0 && allumes & !alternes == 0 && duree_us.is_finite() && dessins.is_finite())
            .then_some(Self { alternes, allumes, duree_us, dessins, longues })
    }
}

/// Les images d'un réglage, coupé ou allumé : leurs durées par quart de milliseconde.
#[derive(Clone, Debug)]
struct Cote {
    durees: Vec<u32>,
    images: u32,
    gels: u32,
    arrets: u32,
}

const QUART_US: u64 = 250;
const QUARTS: usize = 800;

impl Cote {
    const fn neuf() -> Self {
        Self { durees: Vec::new(), images: 0, gels: 0, arrets: 0 }
    }

    fn image(&mut self, duree_us: u64) {
        self.durees.resize(QUARTS + 1, 0);
        self.durees[((duree_us / QUART_US) as usize).min(QUARTS)] += 1;
        self.images += 1;
        self.gels += u32::from(duree_us > GEL_US);
    }

    /// Une image sur cent dure au moins autant, au quart de milliseconde près.
    fn p99_us(&self) -> u64 {
        let mut reste = self.images / 100;
        for (k, &n) in self.durees.iter().enumerate().rev() {
            if n > reste {
                return k as u64 * QUART_US;
            }
            reste -= n;
        }
        0
    }
}

/// L'effet d'un réglage sur une image, et son intervalle, en µs.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Effet {
    effet: f64,
    bas: f64,
    haut: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Avis {
    Garde,
    /// Gardé pour ses images longues, et non pour la durée moyenne.
    Fluide,
    Laisse,
    Attend,
}

/// La solution de `n` équations (`m` : une par rangée, son second membre en colonne `n`), ou
/// rien si elles n'en ont pas une seule.
fn resoudre(mut m: [[f64; K + 1]; K], n: usize) -> Option<[f64; K]> {
    for i in 0..n {
        let pivot = (i..n).max_by(|&a, &b| m[a][i].abs().total_cmp(&m[b][i].abs()))?;
        m.swap(i, pivot);
        let ligne = m[i];
        if ligne[i].abs() < 1e-9 {
            return None;
        }
        for (k, autre) in m.iter_mut().enumerate().take(n) {
            if k != i {
                let c = autre[i] / ligne[i];
                for j in i..=n {
                    autre[j] -= c * ligne[j];
                }
            }
        }
    }
    Some(std::array::from_fn(|i| if i < n { m[i][n] / m[i][i] } else { 0.0 }))
}

/// L'effet de chaque groupe sur `quoi` (moindres carrés), plus ou moins `z` erreurs types.
/// Celles-ci ne supposent pas le même bruit partout : une scène agitée compte pour ce qu'elle est.
fn effets(paires: &[Paire], groupes: &[u32], z: f64, quoi: fn(&Paire) -> f64) -> Option<Vec<Effet>> {
    let n = groupes.len() + 1;
    if n > K {
        return None;
    }
    let rangs: Vec<Rang> = paires
        .iter()
        .filter_map(|p| {
            let mut x = [0.0; K];
            for (c, &g) in x.iter_mut().zip(groupes) {
                *c = p.sens(g)?;
            }
            x[n - 1] = p.dessins / 1000.0;
            Some((x, quoi(p)))
        })
        .collect();
    if rangs.len() <= n {
        return None;
    }
    let mut m = [[0.0; K + 1]; K];
    for (x, y) in &rangs {
        for i in 0..n {
            for j in 0..n {
                m[i][j] += x[i] * x[j];
            }
            m[i][n] += x[i] * y;
        }
    }
    // Presque rien : une charge parfaitement égale partout ne bloque pas tout le reste.
    m[n - 1][n - 1] += 1e-6;
    let juste = resoudre(m, n)?;
    // Le bruit de chaque paire, pesé par ce qu'elle dit des inconnues.
    let mut bruit = [[0.0; K]; K];
    for (x, y) in &rangs {
        let reste = y - (0..n).map(|i| x[i] * juste[i]).sum::<f64>();
        for i in 0..n {
            for j in 0..n {
                bruit[i][j] += reste * reste * x[i] * x[j];
            }
        }
    }
    let juge = rangs.len() as f64 / (rangs.len() - n) as f64;
    (0..groupes.len())
        .map(|g| {
            // La rangée `g` de l'inverse (la même que sa colonne).
            for (i, ligne) in m.iter_mut().enumerate().take(n) {
                ligne[n] = f64::from(u8::from(i == g));
            }
            let c = resoudre(m, n)?;
            let v: f64 = (0..n).map(|i| (0..n).map(|j| c[i] * bruit[i][j] * c[j]).sum::<f64>()).sum();
            let marge = z * (v * juge).max(0.0).sqrt();
            Some(Effet { effet: juste[g], bas: juste[g] - marge, haut: juste[g] + marge })
        })
        .collect()
}

/// La chance d'avoir au moins `k` fois sur `n` le même côté si les deux se valent.
fn hasard(k: u32, n: u32) -> f64 {
    let mut terme = 0.5f64.powi(n as i32);
    let mut total = if k == 0 { terme } else { 0.0 };
    for i in 1..=n {
        terme *= f64::from(n - i + 1) / f64::from(i);
        if i >= k {
            total += terme;
        }
    }
    total
}

/// Les images longues d'un réglage, dans les paires où il alternait : coupé, puis allumé, et ce
/// que l'allumer en fait de plus par paire.
struct Longues {
    coupe: u32,
    allume: u32,
    ecart: Effet,
}

fn avis(e: &Effet, l: &Longues, [coupe, allume]: &[Cote; 2], paires: usize) -> Avis {
    let fin = paires >= PAIRES_MAX;
    let moyenne = e.effet <= -GAIN_US && e.haut < 0.0;
    let fluide = l.ecart.haut < 0.0 && f64::from(l.allume) <= (1.0 - MOINS) * f64::from(l.coupe) && e.haut < GAIN_US;
    if moyenne || fluide {
        // Un seul arrêt, d'un côté ou de l'autre, ne dit rien ; quatre du même côté, si.
        let plus = |coupe: u32, allume: u32| allume > coupe && hasard(allume, coupe + allume) < 0.1;
        return if plus(l.coupe, l.allume) || plus(coupe.gels + coupe.arrets, allume.gels + allume.arrets) {
            // Un gain qui abîme autre chose : d'autres images diront si c'est le hasard.
            if fin { Avis::Laisse } else { Avis::Attend }
        } else if moyenne {
            Avis::Garde
        } else {
            Avis::Fluide
        };
    }
    let peut = -MOINS * f64::from(l.coupe) / paires.max(1) as f64;
    let trop_peu = e.bas > -GAIN_US && paires >= PAIRES_LONGUES && l.ecart.bas >= peut;
    if fin || e.bas > 0.0 || trop_peu { Avis::Laisse } else { Avis::Attend }
}

pub(super) struct Juge {
    fichier: Option<std::fs::File>,
    /// Ceux qui alternent encore, et tous ceux dont une paire a parlé.
    groupes: Vec<u32>,
    connus: Vec<u32>,
    paires: Vec<Paire>,
    /// Paires depuis la dernière décision : on ne regarde qu'aux tours complets.
    tour: usize,
    premiere: Option<Fenetre>,
    encours: Option<Fenetre>,
    /// Par réglage : ses images coupé, puis allumé.
    cotes: [[Cote; 2]; NOMS.len()],
}

impl Juge {
    /// Reprend `chemin` s'il existe. Rend aussi ce qui a déjà été décidé des `groupes` : ceux à
    /// garder, ceux à laisser.
    pub(super) fn ouvrir(chemin: &Path, groupes: &[u32]) -> std::io::Result<(Self, u32, u32)> {
        let texte = match std::fs::read_to_string(chemin) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e),
        };
        let fichier = std::fs::OpenOptions::new().append(true).create(true).open(chemin)?;
        let (mut gardes, mut laisses, mut paires) = (0, 0, Vec::new());
        for ligne in texte.lines() {
            let champs: Vec<&str> = ligne.split(';').collect();
            if let Some(p) = Paire::lire(&champs) {
                paires.push(p);
            } else if let [quoi @ ("garde" | "laisse"), quels, ..] = champs[..]
                && let Ok(g) = lire(quels)
                && let [g] = g[..]
                && groupes.contains(&g)
            {
                // La dernière décision compte : un réglage gardé a pu être coupé ensuite ([`Juge::couper`]).
                if quoi == "garde" {
                    (gardes, laisses) = (gardes | g, laisses & !g);
                } else {
                    (gardes, laisses) = (gardes & !g, laisses | g);
                }
            }
        }
        let trop = paires.len().saturating_sub(PAIRES_GARDEES);
        paires.drain(..trop);
        let mut juge = Self::vide(groupes);
        (juge.fichier, juge.paires) = (Some(fichier), paires);
        juge.groupes.retain(|g| g & (gardes | laisses) == 0);
        Ok((juge, gardes, laisses))
    }

    fn vide(groupes: &[u32]) -> Self {
        Self {
            fichier: None,
            groupes: groupes.to_vec(),
            connus: groupes.to_vec(),
            paires: Vec::new(),
            tour: 0,
            premiere: None,
            encours: None,
            cotes: [const { [Cote::neuf(), Cote::neuf()] }; NOMS.len()],
        }
    }

    pub(super) fn paires(&self) -> usize {
        self.paires.len()
    }

    /// Des réglages viennent d'être coupés pour de bon ([`super::couper`]) : leur groupe est laissé, ici et dans
    /// les parties suivantes, même s'il avait été gardé.
    pub(super) fn couper(&mut self, quels: u32) {
        let siens: Vec<u32> = self.connus.iter().copied().filter(|g| g & quels != 0).collect();
        for &g in &siens {
            // La forme d'une décision, sans effet ni paire : ceux qui lisent le fichier la connaissent.
            self.noter(&format!("laisse;{};0.000;0.000;0.000;0", noms(g)));
        }
        if !siens.is_empty() {
            self.groupes.retain(|g| g & quels == 0);
            self.tour = 0;
        }
    }

    fn noter(&mut self, texte: &str) {
        if let Some(f) = &mut self.fichier
            && let Err(e) = writeln!(f, "{texte}")
        {
            tracing::warn!("essais (HNH, juge) : écriture impossible, rien ne passera à la partie suivante : {e}");
            self.fichier = None;
        }
    }

    /// Une image de plus. Rend les réglages à garder et à laisser, s'il vient d'être décidé.
    pub(super) fn image(&mut self, l: &Ligne) -> (u32, u32) {
        if !l.monde {
            // La paire coupée est abandonnée, comme par l'alternance.
            (self.premiere, self.encours) = (None, None);
            return (0, 0);
        }
        let mut decide = (0, 0);
        if self.encours.as_ref().is_none_or(|f| f.numero != l.fenetre) {
            let neuve = Fenetre {
                numero: l.fenetre,
                alternes: l.alternes,
                allumes: l.allumes & l.alternes,
                temps_us: 0,
                durees_us: Vec::new(),
                dessins: 0,
            };
            if let Some(finie) = self.encours.replace(neuve) {
                decide = self.finir(finie);
            }
        }
        let Some(f) = &mut self.encours else { return decide };
        let cotes = (0..NOMS.len()).filter(|&b| l.alternes >> b & 1 != 0).map(|b| (b, (l.allumes >> b & 1) as usize));
        if l.duree_us >= ARRET_US {
            for (b, s) in cotes {
                self.cotes[b][s].arrets += 1;
            }
            return decide;
        }
        let passe = f.temps_us;
        f.temps_us += l.duree_us;
        if passe >= INSTALLE_US {
            f.durees_us.push(l.duree_us as u32);
            f.dessins += l.dessins;
            for (b, s) in cotes {
                self.cotes[b][s].image(l.duree_us);
            }
        }
        decide
    }

    /// Une fenêtre est finie : sa paire l'est peut-être aussi.
    fn finir(&mut self, f: Fenetre) -> (u32, u32) {
        if f.numero % 2 == 0 {
            self.premiere = Some(f);
            return (0, 0);
        }
        let Some(a) = self.premiere.take() else { return (0, 0) };
        if a.numero + 1 != f.numero
            || a.alternes != f.alternes
            || a.allumes ^ f.allumes != f.alternes
            || f.alternes == 0
            || a.durees_us.len().min(f.durees_us.len()) < IMAGES_MIN
        {
            return (0, 0);
        }
        let limite = limite_us(&a, &f);
        let dessins = |f: &Fenetre| f.dessins as f64 / f.durees_us.len() as f64;
        let paire = Paire {
            alternes: f.alternes,
            allumes: f.allumes,
            duree_us: f.moyenne_us(limite) - a.moyenne_us(limite),
            dessins: dessins(&f) - dessins(&a),
            longues: [a.longues(limite), f.longues(limite)],
        };
        self.ajouter(paire)
    }

    fn ajouter(&mut self, paire: Paire) -> (u32, u32) {
        self.noter(&paire.ecrire());
        self.paires.push(paire);
        self.tour += 1;
        // Un tour : chaque réglage s'y est allumé autant de fois en premier qu'en second, à part
        // des autres.
        if self.groupes.is_empty() || self.tour % PAIRES_MIN.max(tour(self.groupes.len()) as usize) != 0 {
            return (0, 0);
        }
        self.juger()
    }

    /// Les images longues des paires où `g` alternait : coupé, puis allumé.
    fn longues(&self, g: u32) -> (u32, u32) {
        self.paires.iter().fold((0, 0), |(coupe, allume), p| match (p.sens(g), p.longues) {
            (Some(s), [avant, apres]) if s > 0.0 => (coupe + avant, allume + apres),
            (Some(s), [avant, apres]) if s < 0.0 => (coupe + apres, allume + avant),
            _ => (coupe, allume),
        })
    }

    fn juger(&mut self) -> (u32, u32) {
        let combien = |s: &Self, g: u32| s.paires.iter().filter(|p| p.sens(g).is_some_and(|v| v != 0.0)).count();
        let peu = self.groupes.iter().map(|&g| combien(self, g)).min().unwrap_or(0);
        if peu < PAIRES_MIN.max(2 * self.connus.len() + 4) {
            return (0, 0);
        }
        let z = if peu < PAIRES_SURES { LARGE } else { ETROIT };
        // Un réglage sans aucune paire n'a pas d'effet à trouver.
        let vus: Vec<u32> = self.connus.iter().copied().filter(|&g| combien(self, g) != 0).collect();
        let Some(durees) = effets(&self.paires, &vus, z, |p| p.duree_us) else { return (0, 0) };
        let Some(longues) = effets(&self.paires, &vus, z, Paire::longues_de_plus) else { return (0, 0) };
        let (mut gardes, mut laisses) = (0, 0);
        for ((&g, e), &ecart) in vus.iter().zip(&durees).zip(&longues) {
            if !self.groupes.contains(&g) {
                continue;
            }
            let paires = combien(self, g);
            let [coupe, allume] = &self.cotes[g.trailing_zeros() as usize];
            let (p99, (coupees, allumees)) = ((coupe.p99_us(), allume.p99_us()), self.longues(g));
            let gels = (coupe.gels + coupe.arrets, allume.gels + allume.arrets);
            let l = Longues { coupe: coupees, allume: allumees, ecart };
            let (quoi, pourquoi) = match avis(e, &l, &self.cotes[g.trailing_zeros() as usize], paires) {
                Avis::Attend => continue,
                Avis::Garde => {
                    gardes |= g;
                    ("garde", "")
                }
                Avis::Fluide => {
                    gardes |= g;
                    ("garde", " : pour ses images longues")
                }
                Avis::Laisse => {
                    laisses |= g;
                    ("laisse", "")
                }
            };
            let ms = |us: f64| us / 1000.0;
            self.noter(&format!("{quoi};{};{:.3};{:.3};{:.3};{paires}", noms(g), ms(e.effet), ms(e.bas), ms(e.haut)));
            tracing::info!(
                "essais (HNH, juge) : {} {quoi} : {:+.2} ms par image [{:+.2} ; {:+.2}] sur {paires} paires ; P99 {:.1} ms contre {:.1} ; \
                 images longues {allumees} contre {coupees} ({:+.3} par paire [{:+.3} ; {:+.3}]) ; gels {} contre {}{pourquoi}",
                noms(g),
                ms(e.effet),
                ms(e.bas),
                ms(e.haut),
                p99.1 as f64 / 1000.0,
                p99.0 as f64 / 1000.0,
                ecart.effet,
                ecart.bas,
                ecart.haut,
                gels.1,
                gels.0
            );
        }
        if gardes | laisses != 0 {
            self.groupes.retain(|g| g & (gardes | laisses) == 0);
            self.tour = 0;
        }
        (gardes, laisses)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Etat, Horloge};
    use super::*;

    /// Des nombres au hasard, toujours les mêmes ; `normal` : de moyenne 0 et d'écart 1.
    struct Des(u64);
    impl Des {
        fn un(&mut self) -> f64 {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) as f64 / (1u64 << 31) as f64
        }
        fn normal(&mut self) -> f64 {
            (0..12).map(|_| self.un()).sum::<f64>() - 6.0
        }
    }

    fn fichier(nom: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("hnh-juge-{}-{nom}.txt", std::process::id()));
        let _ = std::fs::remove_file(&p);
        p
    }

    /// Une partie fabriquée, avec la vraie alternance : une charge qui dérive, du bruit, l'effet
    /// connu de chaque réglage (ms), et de longues images en plus pour `longues`. Rend l'état de
    /// l'alternance à la fin.
    fn partie(juge: &mut Juge, groupes: &[u32], vrais: &[(u32, f64)], longues: u32, minutes: f64, graine: u64) -> Horloge {
        let horloge = Horloge { alternes: groupes.to_vec(), duree_us: 1_000_000, ..Horloge::default() };
        let mut e = Etat { horloge, base: std::time::Instant::now(), debut: None, lignes: None };
        let (mut de, mut t, mut dessins, mut charge, mut lent) = (Des(graine), 0u64, 0u64, 8_000.0f64, 0.0f64);
        let (_, mut allumes) = e.passer(0, 0, 0, true);
        for numero in 1.. {
            charge = (charge + 60.0 * de.normal()).clamp(4_000.0, 12_000.0);
            lent = 0.995 * lent + 0.12 * de.normal();
            let mut ms = 9.0 + 2.5 * charge / 1_000.0 + lent + 2.0 * de.normal();
            ms += vrais.iter().filter(|(g, _)| allumes & g == *g).map(|(_, v)| v).sum::<f64>();
            if allumes & longues != 0 && de.un() < 0.03 {
                ms += 40.0;
            }
            t += (ms.max(5.0) * 1_000.0) as u64;
            dessins += charge as u64;
            let (ligne, apres) = e.passer(numero, t, dessins, true);
            allumes = apres;
            let (gardes, laisses) = juge.image(&ligne.unwrap());
            e.horloge.decide.0 |= gardes;
            e.horloge.decide.1 |= laisses;
            if t as f64 > minutes * 60e6 {
                break;
            }
        }
        e.horloge
    }

    #[test]
    fn les_equations_ont_une_solution_ou_aucune() {
        let mut m = [[0.0; K + 1]; K];
        (m[0][0], m[0][1], m[0][2]) = (0.0, 2.0, 6.0);
        (m[1][0], m[1][1], m[1][2]) = (4.0, 1.0, 11.0);
        let r = resoudre(m, 2).unwrap();
        assert!((r[0] - 2.0).abs() < 1e-9 && (r[1] - 3.0).abs() < 1e-9, "{r:?}");
        (m[1][0], m[1][1]) = (0.0, 4.0);
        assert!(resoudre(m, 2).is_none(), "deux fois la même équation");
    }

    /// L'effet et son erreur type, contre la formule connue quand rien d'autre ne varie.
    #[test]
    fn l_intervalle_est_celui_de_la_moyenne() {
        let ecarts = [-3_000.0, -1_000.0, -2_500.0, 500.0, -1_500.0, -3_500.0, -2_000.0, -3_000.0];
        let paires: Vec<Paire> =
            ecarts.iter().enumerate().map(|(i, &d)| {
                let s = if i % 2 == 0 { 1.0 } else { -1.0 };
                Paire { alternes: 1, allumes: (i % 2 == 0).into(), duree_us: d * s, dessins: 0.0, longues: [0, 0] }
            }).collect();
        let durees = |p: &Paire| p.duree_us;
        let e = effets(&paires, &[1], 2.0, durees).unwrap()[0];
        let moyenne = ecarts.iter().sum::<f64>() / 8.0;
        let type_ = (ecarts.iter().map(|d| (d - moyenne).powi(2)).sum::<f64>() / 8.0 / 6.0).sqrt();
        assert!((e.effet - moyenne).abs() < 1e-6 && (e.haut - moyenne - 2.0 * type_).abs() < 1e-6, "{e:?} {moyenne} {type_}");
        assert!((e.haut + e.bas - 2.0 * e.effet).abs() < 1e-6);
        assert_eq!(effets(&paires[..2], &[1], 2.0, durees), None, "autant d'inconnues que de paires");
    }

    /// Combien de fois sur `parties` un réglage est gardé : ce qu'il ajoute à l'image moyenne, et
    /// la part qu'il laisse des images longues. Celles-ci viennent comme en jeu (deux parties du
    /// 27 déc. : une fenêtre sur huit en a, souvent plusieurs à la fois).
    fn gardes(parties: u64, vrai_us: f64, reste: f64) -> usize {
        (0..parties)
            .filter(|&graine| {
                let (mut j, mut de) = (Juge::vide(&[0b1]), Des(graine * 7_919 + 1));
                let paquet = |de: &mut Des, part: f64| {
                    let n = if de.un() < 0.125 { 1 + (de.un() * de.un() * 4.0) as u32 } else { 0 };
                    (0..n).filter(|_| de.un() < part).count() as u32
                };
                loop {
                    let seconde = j.paires.len() % 2 == 0;
                    let ecart = if seconde { vrai_us } else { -vrai_us } + 1_750.0 * de.normal();
                    let dessins = 300.0 * de.normal();
                    let part = |allume: bool| if allume { reste } else { 1.0 };
                    let longues = [paquet(&mut de, part(!seconde)), paquet(&mut de, part(seconde))];
                    let p = Paire { alternes: 0b1, allumes: seconde.into(), duree_us: ecart + 2.5 * dessins, dessins, longues };
                    let (garde, laisse) = j.ajouter(p);
                    if garde | laisse != 0 {
                        return garde != 0;
                    }
                }
            })
            .count()
    }

    /// Le juge regarde à chaque tour : il ne doit pas finir par garder ce qui ne fait rien.
    #[test]
    fn regarder_souvent_ne_trompe_pas_le_juge() {
        let (rien, cout, gain) = (gardes(400, 0.0, 1.0), gardes(400, 1_000.0, 1.0), gardes(400, -1_000.0, 1.0));
        assert!(rien <= 20 && cout <= 2 && gain >= 390, "gardés sur 400 : {rien} sans effet, {cout} qui coûtent, {gain} qui gagnent");
    }

    /// Ce qui enlève la moitié des images longues est gardé, même sans rien changer à la moyenne ;
    /// pas s'il la rallonge.
    #[test]
    fn les_images_longues_comptent_aussi() {
        let (fluide, cher) = (gardes(200, 0.0, 0.5), gardes(200, 700.0, 0.5));
        assert!(fluide >= 180 && cher <= 2, "gardés sur 200 : {fluide} plus fluides, {cher} plus fluides mais plus lents");
    }

    #[test]
    fn le_hasard_compte_les_cas() {
        assert!((hasard(0, 4) - 1.0).abs() < 1e-12);
        assert!((hasard(4, 4) - 1.0 / 16.0).abs() < 1e-12);
        assert!((hasard(3, 4) - 5.0 / 16.0).abs() < 1e-12);
    }

    #[test]
    fn le_p99_est_celui_des_images_longues() {
        let mut c = Cote::neuf();
        (0..990).for_each(|_| c.image(30_000));
        assert_eq!(c.p99_us(), 30_000);
        (0..20).for_each(|_| c.image(90_100));
        assert_eq!((c.p99_us(), c.gels), (90_000, 0));
        c.image(900_000);
        assert_eq!((c.images, c.gels), (1_011, 1));
    }

    #[test]
    fn une_paire_passe_par_le_fichier() {
        let p = Paire { alternes: 0b11011, allumes: 0b01001, duree_us: -1_234.5, dessins: 67.0, longues: [3, 1] };
        let texte = p.ecrire();
        assert_eq!(texte, "paire;pilote+listes+enreg+coeur;pilote+enreg;-1234.5;67.0;3;1");
        assert_eq!(Paire::lire(&texte.split(';').collect::<Vec<_>>()), Some(p));
        let p = Paire { allumes: 0, ..p };
        assert_eq!(Paire::lire(&p.ecrire().split(';').collect::<Vec<_>>()), Some(p));
        for mauvais in [
            "paire;aucun;aucun;1;1;0;0",
            "paire;pilote;enreg;1;1;0;0",
            "paire;pilote;pilote;NaN;1;0;0",
            "paire;autre;aucun;1;1;0;0",
            "paire;pilote;pilote;1;1",
            "paire;pilote;pilote;1;1;0;-1",
            "garde;pilote",
        ] {
            assert_eq!(Paire::lire(&mauvais.split(';').collect::<Vec<_>>()), None, "{mauvais}");
        }
        assert_eq!((p.sens(0b1), p.sens(0b100), p.sens(0b1001)), (Some(-1.0), Some(0.0), Some(-1.0)));
        assert_eq!(p.sens(0b101), None, "une partie seulement alternait");
    }

    /// Ce qui gagne nettement est gardé, ce qui ne fait rien ou perd est laissé, chacun jugé
    /// malgré les autres ; ensuite plus rien n'alterne.
    #[test]
    fn le_juge_garde_ce_qui_gagne() {
        let (gagne, rien, perd) = (0b1011, 0b10000, 0b100000);
        let groupes = [gagne, rien, perd];
        for graine in 1..=4 {
            let chemin = fichier(&format!("gagne-{graine}"));
            let (mut j, gardes, laisses) = Juge::ouvrir(&chemin, &groupes).unwrap();
            assert_eq!((gardes, laisses, j.paires()), (0, 0, 0));
            let h = partie(&mut j, &groupes, &[(gagne, -3.0), (rien, 0.0), (perd, 1.5)], 0, 45.0, graine);
            assert_eq!((h.fixes, h.alternes.len()), (gagne, 0), "graine {graine}");
            drop(j);
            // La partie suivante part de là.
            let (j, gardes, laisses) = Juge::ouvrir(&chemin, &groupes).unwrap();
            assert_eq!((gardes, laisses), (gagne, rien | perd));
            assert!(j.paires() >= PAIRES_MIN && j.groupes.is_empty());
            let _ = std::fs::remove_file(&chemin);
        }
    }

    /// Une seule image très longue ne change presque rien à sa paire, mais elle est comptée.
    #[test]
    fn une_image_tres_longue_ne_fait_pas_la_paire() {
        let mut j = Juge::vide(&[0b1]);
        let l = |fenetre, allumes, duree_us| Ligne {
            image: 0, mur_ms: 0, duree_us, dessins: 8_000, allumes, alternes: 0b1, monde: true, fenetre, fils_pilote: 0,
        };
        let mut passe = |fenetre, allumes, longue| {
            (0..32).for_each(|k| assert_eq!(j.image(&l(fenetre, allumes, if k == longue { 700_000 } else { 30_000 })), (0, 0)));
        };
        passe(0, 0, 99);
        passe(1, 1, 20);
        passe(2, 1, 99);
        // 250 ms laissées au début, donc 23 images : une à 45 ms au plus au lieu de 700.
        let p = j.paires[0];
        assert!((p.duree_us - 15_000.0 / 23.0).abs() < 0.1 && p.dessins == 0.0, "{p:?}");
        let [coupe, allume] = &j.cotes[0];
        assert_eq!((p.longues, j.longues(0b1), coupe.gels, allume.gels), ([0, 1], (0, 1), 0, 1));
    }

    /// Un arrêt ou deux d'un côté : le hasard. Bien plus d'images longues : non.
    #[test]
    fn le_hasard_n_accuse_personne() {
        let rien = Effet { effet: 0.0, bas: -1.0, haut: 1.0 };
        let e = Effet { effet: -2_000.0, bas: -3_000.0, haut: -1_000.0 };
        let dit = |coupe: (u32, u32), allume: (u32, u32), paires| {
            let cotes = [coupe, allume].map(|(_, arrets)| Cote { arrets, ..Cote::neuf() });
            avis(&e, &Longues { coupe: coupe.0, allume: allume.0, ecart: rien }, &cotes, paires)
        };
        assert_eq!(dit((3, 0), (4, 2), 40), Avis::Garde);
        assert_eq!(dit((3, 0), (4, 4), 40), Avis::Attend);
        assert_eq!(dit((10, 0), (20, 0), 40), Avis::Attend);
        assert_eq!(dit((10, 0), (20, 0), PAIRES_MAX), Avis::Laisse);
        assert_eq!(dit((20, 5), (10, 0), 40), Avis::Garde);
    }

    /// Les images longues seules : assez de moins, sûrement, et rien de payé pour elles.
    #[test]
    fn les_images_longues_ont_leur_regle() {
        let effet = |bas: f64, haut: f64| Effet { effet: (bas + haut) / 2.0, bas, haut };
        let cotes = |arrets: u32| [Cote::neuf(), Cote { arrets, ..Cote::neuf() }];
        let l = |coupe, allume, bas, haut| Longues { coupe, allume, ecart: effet(bas, haut) };
        let (plat, cher) = (effet(-150.0, 200.0), effet(-50.0, 400.0));
        assert_eq!(avis(&plat, &l(80, 40, -0.2, -0.05), &cotes(0), 300), Avis::Fluide);
        assert_eq!(avis(&plat, &l(80, 70, -0.05, -0.01), &cotes(0), 300), Avis::Laisse, "trop peu de moins");
        assert_eq!(avis(&plat, &l(80, 70, -0.2, 0.1), &cotes(0), 300), Avis::Attend, "pas encore sûr");
        assert_eq!(avis(&plat, &l(80, 70, -0.2, 0.1), &cotes(0), PAIRES_MAX), Avis::Laisse);
        assert_eq!(avis(&cher, &l(80, 40, -0.2, -0.05), &cotes(0), 300), Avis::Attend, "peut-être payé");
        assert_eq!(avis(&effet(50.0, 200.0), &l(80, 70, -0.2, 0.1), &cotes(0), 100), Avis::Laisse, "il coûte");
        assert_eq!(avis(&plat, &l(80, 40, -0.2, -0.05), &cotes(4), 300), Avis::Attend, "des arrêts en plus");
        assert_eq!(avis(&plat, &l(0, 0, 0.0, 0.0), &cotes(0), 100), Avis::Attend, "trop tôt pour dire qu'il n'y en a pas");
        assert_eq!(avis(&plat, &l(0, 0, 0.0, 0.0), &cotes(0), PAIRES_LONGUES), Avis::Laisse);
    }

    /// Un réglage coupé pour de bon le reste dans les parties suivantes, avec son groupe et même gardé avant ;
    /// les autres sont encore jugés.
    #[test]
    fn un_reglage_coupe_reste_coupe() {
        let (chemin, groupes) = (fichier("coupe"), [0b11u32, 0b100, 0b1000]);
        std::fs::write(&chemin, "garde;pilote+listes;-1.000;-2.000;-0.500;24\ngarde;priorite;-1.000;-2.000;-0.500;24\n").unwrap();
        let (mut j, gardes, laisses) = Juge::ouvrir(&chemin, &groupes).unwrap();
        assert_eq!((gardes, laisses, j.groupes.as_slice()), (0b111, 0, &[0b1000][..]));
        j.couper(0b10);
        j.couper(1 << 20);
        assert_eq!(j.groupes, [0b1000]);
        drop(j);
        assert!(std::fs::read_to_string(&chemin).unwrap().ends_with("\nlaisse;pilote+listes;0.000;0.000;0.000;0\n"));
        let (mut j, gardes, laisses) = Juge::ouvrir(&chemin, &groupes).unwrap();
        assert_eq!((gardes, laisses, j.groupes.as_slice()), (0b100, 0b11, &[0b1000][..]));
        j.couper(0b1000);
        assert!(j.groupes.is_empty());
        let _ = std::fs::remove_file(&chemin);
    }

    /// Un gain en moyenne payé en images longues n'est pas gardé.
    #[test]
    fn un_gain_qui_saccade_est_laisse() {
        let chemin = fichier("saccade");
        let (mut j, ..) = Juge::ouvrir(&chemin, &[0b10000]).unwrap();
        let h = partie(&mut j, &[0b10000], &[(0b10000, -4.0)], 0b10000, 40.0, 3);
        assert_eq!((h.fixes, h.alternes.len()), (0, 0));
        let _ = std::fs::remove_file(&chemin);
    }

    /// Deux parties trop courtes pour décider : leurs paires s'ajoutent.
    #[test]
    fn deux_parties_courtes_s_ajoutent() {
        let (chemin, groupes) = (fichier("courtes"), [0b1u32, 0b10000]);
        let vrais = [(0b1, -3.0), (0b10000, 0.0)];
        let (mut j, ..) = Juge::ouvrir(&chemin, &groupes).unwrap();
        let h = partie(&mut j, &groupes, &vrais, 0, 0.22, 5);
        let avant = j.paires();
        assert!(h.fixes == 0 && h.alternes.len() == 2 && avant >= 5, "{avant}");
        drop(j);
        let (mut j, gardes, laisses) = Juge::ouvrir(&chemin, &groupes).unwrap();
        assert_eq!((gardes, laisses, j.paires()), (0, 0, avant));
        // Le groupe n'existe plus sous cette forme : ses paires ne servent pas, et rien ne casse.
        let h = partie(&mut j, &groupes, &vrais, 0, 40.0, 6);
        assert_eq!((h.fixes, h.alternes.len()), (0b1, 0));
        drop(j);
        let autres = [0b11u32];
        let (mut j, gardes, laisses) = Juge::ouvrir(&chemin, &autres).unwrap();
        assert_eq!((gardes, laisses), (0, 0));
        let h = partie(&mut j, &autres, &[(0b11, -3.0)], 0, 40.0, 7);
        assert_eq!((h.fixes, h.alternes.len()), (0b11, 0));
        let _ = std::fs::remove_file(&chemin);
    }

    /// Hors du monde, la paire entamée ne compte pas ; un arrêt d'une seconde compte à part.
    #[test]
    fn une_paire_coupee_ne_compte_pas() {
        let chemin = fichier("coupee");
        let (mut j, ..) = Juge::ouvrir(&chemin, &[0b1]).unwrap();
        let l = |fenetre, allumes, monde, duree_us| Ligne {
            image: 0, mur_ms: 0, duree_us, dessins: 8_000, allumes, alternes: 0b1, monde, fenetre, fils_pilote: 0,
        };
        let passe = |j: &mut Juge, fenetre, allumes| (0..40).for_each(|_| assert_eq!(j.image(&l(fenetre, allumes, true, 30_000)), (0, 0)));
        passe(&mut j, 0, 0);
        j.image(&l(0, 0, false, 30_000));
        passe(&mut j, 1, 1);
        passe(&mut j, 2, 1);
        assert_eq!(j.paires(), 0);
        passe(&mut j, 3, 0);
        j.image(&l(3, 0, true, 1_500_000));
        passe(&mut j, 4, 0);
        assert_eq!((j.paires(), j.cotes[0][0].arrets, j.cotes[0][1].arrets), (1, 1, 0));
        let p = j.paires[0];
        assert_eq!((p.allumes, p.duree_us, p.dessins), (0, 0.0, 0.0));
        let _ = std::fs::remove_file(&chemin);
    }
}
