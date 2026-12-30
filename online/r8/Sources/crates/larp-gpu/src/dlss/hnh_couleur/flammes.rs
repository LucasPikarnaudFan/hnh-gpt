//! HNH : une flamme verte prise sur le fait.
//!
//! Le garde-fou (`super`) compte aussi, dans son calcul, les « flammes sans rouge » : un point vert, un peu bleu, sans aucun
//! rouge. Une image est « touchée » quand elle en a bien plus que d'habitude, ou dès qu'un point y est cassé. Une ligne du
//! journal dit alors l'image, trois points au plus, combien d'images l'ont été, et les programmes du feu et de la fumée dessinés
//! dans CETTE image : le coupable est parmi eux.
//!
//! Une lampe verte n'a pas de rouge non plus. Mais elle est là avec ou sans tel programme du feu, le défaut non : la ligne donne
//! d'abord les programmes dont la présence va avec bien plus de ces points, et combien. Elle donne aussi la part de bleu de
//! chaque point : la même au fort et au faible, d'une ligne à l'autre, c'est une enseigne ; une flamme change de teinte.
//!
//! Devant un fond, même la nuit, il reste à une telle flamme un peu du rouge de celui-ci : la règle, un rouge nul, ne voyait
//! presque rien en jeu. Quand le feu est suivi (`super::suivie`), un vert fort dont le rouge est cinq cents fois plus faible suffit.
//!
//! Pour la carte : ni passe, ni copie de plus. Pour le processeur : une recherche dans une liste la première fois qu'une liste de
//! dessin pose un programme, une écriture pour ceux du feu, et leur compte une fois par image. Garde-fou éteint
//! (`LARP_HNH_COULEUR_SAINE`, éteint par défaut) : deux lectures par chaîne posée, rien d'autre.

use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

mod programmes;

use programmes::{PARTICULES, SURFACES};

/// Les images dont les programmes sont gardés : les comptes d'une image se lisent sept passages plus tard.
const IMAGES: usize = 16;
/// Les images à venir dont la place est déjà prête.
const AVANCE: u64 = 8;
const MOTS: usize = (PARTICULES.len() + SURFACES.len()).div_ceil(64);
/// Au-delà, dans une image, c'est une flamme et non un éclat ; en plus du double de l'habitude, celle des lampes vertes, qui suit
/// ce que montrent les [`HABITUDE`] dernières images : une dizaine de secondes.
const SEUIL: f64 = 3.0;
const HABITUDE: f64 = 512.0;
/// Les programmes nommés dans une ligne, au plus ; et ceux qui sont dits liés au défaut.
const NOMS: usize = 20;
const LIES: usize = 4;
/// Le temps entre deux lignes de la même sorte, en secondes.
const ECART: f64 = 10.0;
/// Ce que ces lignes peuvent écrire : une réserve, puis tant d'octets par seconde ; 118 Ko pour 45 minutes.
const RESERVE: f64 = 10_000.0;
const PAR_SECONDE: f64 = 40.0;
/// Ce que le journal met devant chaque ligne (l'heure, le module), en octets.
const DEVANT: usize = 80;

/// Les programmes d'une image, un bit chacun, par rang.
type Vus = [u64; MOTS];

fn rangs(vus: &Vus) -> impl Iterator<Item = usize> {
    (0..64 * MOTS).filter(move |k| vus[k / 64] >> (k % 64) & 1 != 0)
}

/// Les programmes dessinés dans une image ; `u64::MAX` : place pas prête.
struct Place {
    image: AtomicU64,
    vus: [AtomicU64; MOTS],
}

struct Anneau([Place; IMAGES]);

static ANNEAU: Anneau = Anneau::neuf();

impl Anneau {
    const fn neuf() -> Self {
        Self(
            [const {
                Place {
                    image: AtomicU64::new(u64::MAX),
                    vus: [const { AtomicU64::new(0) }; MOTS],
                }
            }; IMAGES],
        )
    }

    fn place(&self, image: u64) -> &Place {
        &self.0[(image % IMAGES as u64) as usize]
    }

    /// Vide les places des images qui suivent `image`. Celles des huit dernières restent à lire ; une image dont la place n'a
    /// pas été préparée (un chargement, sans garde-fou) ne note rien.
    fn preparer(&self, image: u64) {
        for suivante in image + 1..=image + AVANCE {
            let place = self.place(suivante);
            if place.image.load(Relaxed) != suivante {
                place.image.store(u64::MAX, Relaxed);
                for mot in &place.vus {
                    mot.store(0, Relaxed);
                }
                place.image.store(suivante, Release);
            }
        }
    }

    /// `rang` n'est cherché que si la place de cette image est prête.
    fn noter(&self, image: u64, rang: impl FnOnce() -> Option<usize>) {
        let place = self.place(image);
        if place.image.load(Acquire) == image
            && let Some(k) = rang()
        {
            place.vus[k / 64].fetch_or(1 << (k % 64), Relaxed);
        }
    }

    /// Les programmes dessinés dans cette image, si elle les a notés.
    fn dessines(&self, image: u64) -> Option<Vus> {
        let place = self.place(image);
        let vus = std::array::from_fn(|k| place.vus[k].load(Relaxed));
        (place.image.load(Acquire) == image).then_some(vus)
    }
}

/// Le rang d'un programme de pixel dans les deux listes, les particules d'abord ; rien pour tout autre.
fn rang(empreinte: &str) -> Option<usize> {
    let e = u64::from_str_radix(empreinte, 16).ok()?;
    let surface = || Some(PARTICULES.len() + SURFACES.binary_search(&e).ok()?);
    PARTICULES.binary_search(&e).ok().or_else(surface)
}

fn empreinte(rang: usize) -> u64 {
    PARTICULES
        .iter()
        .chain(SURFACES)
        .nth(rang)
        .copied()
        .unwrap_or(0)
}

/// Une liste de dessin pose cette chaîne de programmes pour la première fois : entre deux présentations, donc dans l'image en
/// cours.
pub(crate) fn dessine(etages: &[crate::pipeline::host::Stage]) {
    ANNEAU.noter(crate::queue::presented(), || {
        let pixel = etages.iter().find(|e| e.shader.stage == "pixel")?;
        rang(&pixel.shader.hash)
    });
}

/// Combien de ces programmes sont dessinés dans cette image, d'après ce qui en est noté.
pub(super) fn combien(image: u64) -> u32 {
    ANNEAU.dessines(image).map_or(0, |vus| vus.iter().map(|mot| mot.count_ones()).sum())
}

/// Au passage du garde-fou dans cette image.
pub(super) fn preparer(image: u64) {
    ANNEAU.preparer(image);
}

/// Quand une ligne a le droit de partir.
#[derive(Default)]
struct Rythme {
    octets: usize,
    dites: [Option<f64>; 2],
}

impl Rythme {
    /// Cette sorte n'a rien dit depuis [`ECART`] secondes.
    fn a_temps(&self, sorte: usize, t: f64) -> bool {
        self.dites[sorte].is_none_or(|avant| t - avant >= ECART)
    }

    /// Prend `octets` au budget du journal ; faux s'il n'en reste pas assez.
    fn prendre(&mut self, octets: usize, sortes: [bool; 2], t: f64) -> bool {
        let tient = (self.octets + octets) as f64 <= RESERVE + PAR_SECONDE * t;
        if tient {
            self.octets += octets;
            for (dite, _) in self.dites.iter_mut().zip(sortes).filter(|(_, dite)| *dite) {
                *dite = Some(t);
            }
        }
        tient
    }
}

/// Les images lues, celles qui sont touchées, et leurs points suspects (sans rouge ou cassés) : en tout, et pour chaque programme
/// dans les seules images où il est dessiné.
struct Bilan {
    tout: [u64; 3],
    avec: [[u64; 3]; 64 * MOTS],
}

impl Bilan {
    const fn neuf() -> Self {
        Self {
            tout: [0; 3],
            avec: [[0; 3]; 64 * MOTS],
        }
    }

    fn compter(&mut self, touchee: bool, points: u32, vus: &Vus) {
        let une = [1, u64::from(touchee), u64::from(points)];
        let ajouter = |compte: &mut [u64; 3]| {
            for (c, de_plus) in compte.iter_mut().zip(une) {
                *c += de_plus;
            }
        };
        ajouter(&mut self.tout);
        for k in rangs(vus) {
            ajouter(&mut self.avec[k]);
        }
    }

    /// Les points suspects par image, avec lui puis sans lui ; pareils quand il n'a jamais manqué : rien à comparer.
    fn moyennes(&self, k: usize) -> [f64; 2] {
        let ([images, _, points], [toutes, _, tous]) = (self.avec[k], self.tout);
        let moyenne = |points: u64, images: u64| points as f64 / images.max(1) as f64;
        let avec = moyenne(points, images);
        if images == toutes {
            return [avec; 2];
        }
        [avec, moyenne(tous - points, toutes - images)]
    }

    /// Ceux dont la présence va avec bien plus de points suspects, le pire d'abord, [`LIES`] au plus.
    fn lies(&self) -> Vec<usize> {
        let ecart = |k: usize| {
            let [avec, sans] = self.moyennes(k);
            avec - 2.0 * sans
        };
        let mut tous: Vec<usize> = (0..64 * MOTS).filter(|&k| ecart(k) > SEUIL).collect();
        tous.sort_by(|&a, &b| ecart(b).total_cmp(&ecart(a)));
        tous.truncate(LIES);
        tous
    }

    fn dit(&self) -> String {
        let un = |k: usize| {
            let ([images, touchees, _], [avec, sans]) = (self.avec[k], self.moyennes(k));
            let nom = empreinte(k);
            format!(
                "{nom:016x} (touchées {touchees} sur {images} ; {avec:.0} points par image, {sans:.0} sans lui)"
            )
        };
        let lies: Vec<String> = self.lies().into_iter().map(un).collect();
        let lies = if lies.is_empty() {
            "aucun programme du feu n'y change rien, sans doute des lampes".to_owned()
        } else {
            format!("les plus liés : {}", lies.join(", "))
        };
        let [images, touchees, _] = self.tout;
        format!("depuis le début, images touchées {touchees} sur {images} ; {lies}")
    }
}

/// Une image touchée qui attend sa ligne.
#[derive(Clone, Copy)]
struct Touchee {
    image: u64,
    sans_rouge: u32,
    casses: u32,
    mots: [u32; super::MOTS],
    vus: Option<Vus>,
}

/// Ce que le journal suit d'une image à l'autre.
struct Suivi {
    rythme: Rythme,
    bilan: Bilan,
    /// Les points sans rouge d'une image, d'habitude.
    habitude: f64,
    /// La pire image depuis la dernière ligne : par ses points sans rouge, puis par ses points cassés.
    pires: [Option<Touchee>; 2],
}

impl Suivi {
    const fn neuf() -> Self {
        Self {
            rythme: Rythme {
                octets: 0,
                dites: [None; 2],
            },
            bilan: Bilan::neuf(),
            habitude: 0.0,
            pires: [None; 2],
        }
    }

    /// Une image lue, à `t` secondes du début ; rend la ligne à écrire, s'il y en a une. Une défaillance courte laisse aussi une
    /// dernière ligne, dix secondes après la première : son compte y est entier.
    fn lue(&mut self, vue: &Touchee, t: f64) -> Option<String> {
        let points = |v: &Touchee| [v.sans_rouge, v.casses];
        let sans_rouge = f64::from(vue.sans_rouge);
        // Pas un programme du feu dans l'image : ce vert est une lampe, pas une flamme.
        let feu = vue.vus.is_none_or(|vus| vus != [0; MOTS]);
        let sortes = [
            feu && sans_rouge > SEUIL + 2.0 * self.habitude,
            vue.casses != 0,
        ];
        self.habitude += (sans_rouge - self.habitude) / HABITUDE;
        if let Some(vus) = &vue.vus {
            self.bilan.compter(
                sortes != [false; 2],
                vue.sans_rouge.saturating_add(vue.casses),
                vus,
            );
        }
        for k in (0..2).filter(|&k| sortes[k]) {
            if self.pires[k].is_none_or(|pire| points(&pire)[k] <= points(vue)[k]) {
                self.pires[k] = Some(*vue);
            }
        }
        let k = (0..2).find(|&k| self.pires[k].is_some() && self.rythme.a_temps(k, t))?;
        let dite = self.pires[k]?;
        let texte = texte(&dite, &self.bilan);
        // La même image peut attendre pour les deux sortes : une ligne suffit.
        let ensemble = self.pires.map(|p| p.is_some_and(|p| p.image == dite.image));
        self.rythme
            .prendre(texte.len() + DEVANT, ensemble, t)
            .then(|| {
                for (pire, _) in self
                    .pires
                    .iter_mut()
                    .zip(ensemble)
                    .filter(|(_, dite)| *dite)
                {
                    *pire = None;
                }
                texte
            })
    }
}

/// Les comptes d'une image viennent d'être relus : `sans_rouge` et `casses` sont les points de cette image seule.
pub(super) fn image_lue(image: u64, sans_rouge: u32, casses: u32, mots: &[u32; super::MOTS]) {
    static DEBUT: OnceLock<Instant> = OnceLock::new();
    static SUIVI: Mutex<Suivi> = Mutex::new(Suivi::neuf());
    let t = DEBUT.get_or_init(Instant::now).elapsed().as_secs_f64();
    let vue = Touchee {
        image,
        sans_rouge,
        casses,
        mots: *mots,
        vus: ANNEAU.dessines(image),
    };
    let ligne = SUIVI.lock().unwrap_or_else(|e| e.into_inner()).lue(&vue, t);
    if let Some(ligne) = ligne {
        tracing::info!("{ligne}");
    }
}

fn texte(vue: &Touchee, bilan: &Bilan) -> String {
    // Le dernier point de chaque sorte est à la place qui précède le compte ; chacune a les siennes, à tour de rôle.
    let places = |combien: u32, compte: usize, tour: u32, debut: usize| {
        (1..=combien.min(3))
            .map(move |k| debut + 4 * (vue.mots[compte].wrapping_sub(k) % tour) as usize)
    };
    let exemples = |combien: u32, compte: usize, tour: u32, debut: usize| -> String {
        let tous: Vec<String> = places(combien, compte, tour, debut)
            .map(|k| super::exemple(&vue.mots, k))
            .collect();
        if tous.is_empty() {
            String::new()
        } else {
            format!(" : {}", tous.join(" ; "))
        }
    };
    let bleus: Vec<String> = places(
        vue.sans_rouge,
        super::SANS_ROUGE,
        3,
        super::EXEMPLES_SANS_ROUGE,
    )
    .map(|k| {
        let [vert, bleu] = [2, 3].map(|c| f32::from_bits(vue.mots[k + c]));
        format!("{:.0}", 100.0 * bleu / vert)
    })
    .collect();
    let teinte = if bleus.is_empty() {
        String::new()
    } else {
        format!(" (bleu à {} % du vert)", bleus.join(", "))
    };
    let programmes = match &vue.vus {
        None => "programmes pas notés dans cette image".to_owned(),
        Some(vus) => {
            let (particules, surfaces): (Vec<usize>, Vec<usize>) =
                rangs(vus).partition(|&k| k < PARTICULES.len());
            let mut place = NOMS;
            let mut noms = |rangs: &[usize]| -> String {
                let dits = rangs.len().min(place);
                place -= dits;
                let mut suite: String = rangs[..dits]
                    .iter()
                    .map(|&k| format!(" {:016x}", empreinte(k)))
                    .collect();
                if dits < rangs.len() {
                    suite += &format!(" et {} autres", rangs.len() - dits);
                }
                suite
            };
            // Les objets en feu d'abord : peu nombreux, jamais coupés par la longue liste des particules.
            let surfaces = format!("{} objets en feu{}", surfaces.len(), noms(&surfaces));
            format!(
                "dessinés dans cette image : {surfaces} ; {} particules{}",
                particules.len(),
                noms(&particules)
            )
        }
    };
    let Touchee {
        image,
        sans_rouge,
        casses,
        ..
    } = vue;
    format!(
        "flammes sans rouge (HNH, couleur) : image {image}, {sans_rouge} points sans rouge{}{teinte} ; {casses} points cassés{} ; {} ; \
         {programmes}",
        exemples(
            *sans_rouge,
            super::SANS_ROUGE,
            3,
            super::EXEMPLES_SANS_ROUGE
        ),
        exemples(*casses, super::CASSES_COMPTE, 8, super::CASSES),
        bilan.dit(),
    )
}

#[cfg(test)]
mod tests;
