//! La règle des couleurs : les quatre styles, l'éclat des lampes, ce qu'on mesure de l'image, et comment les réglages suivent la
//! scène. Des nombres seulement, sans carte : `shader.hlsl` fait le calcul point par point, [`etalonner`] le refait ici pour les
//! essais.

/// Un style, à force entière (`hnh_colors_strength` = 100 %). Les clartés vont de 0 (noir) à 1 (blanc) comme l'œil les voit.
#[derive(Debug)]
pub(super) struct Style {
    pub(super) nom: &'static str,
    /// La part retirée du voile gris mesuré, et le voile le plus fort qu'on croit (en lumière) : au-delà, c'est de la brume.
    voile: f32,
    voile_max: f32,
    /// La pente ajoutée autour du pivot. Il suit la clarté moyenne de la scène entre ces bornes : une nuit reste lisible.
    contraste: f32,
    pivot: [f32; 2],
    /// Ce que gagnent les zones claires ; presque rien si l'image touche déjà le blanc.
    clairs: f32,
    /// Ce que gagnent les couleurs ternes, puis toutes les couleurs. Les peaux n'en prennent que 15 %.
    ternes: f32,
    vifs: f32,
    /// La part du jaune retirée aux blancs.
    blancs: f32,
    /// Ombres froides, lumières chaudes.
    froid: f32,
    chaud: f32,
    /// Le style Réaliste a son propre programme ; ce qui suit n'est lu que par lui. Rien pour les trois premiers styles.
    pub(super) realiste: Option<Realiste>,
}

/// Ce que le style Réaliste ajoute : l'image d'un bon appareil, pas un filtre.
#[derive(Debug)]
pub(super) struct Realiste {
    /// L'éclat des lampes que le style pose de lui-même (`hnh_lights` peut en demander plus).
    halo: f32,
    /// Ce que gagnent les petits écarts d'un point avec ses voisins (une matière) ; un bord franc ne bouge pas.
    relief: f32,
    /// Dans une scène sombre : ce que perdent les tons bas et moyens, et la couleur des ombres.
    nuit: f32,
    eteint: f32,
    /// Ce que perdent les tons clairs juste sous le blanc : le ciel et les nuages gardent leurs nuances.
    corps: f32,
    /// Une couleur forte est plus dense, pas plus claire ; et une couleur très vive est ramenée en douceur.
    densite: f32,
    retenue: f32,
}

/// L'éclat des lampes que demande `hnh_lights` : rien, douces, intenses. Entier la nuit ; de jour, où le soleil les couvre, il
/// n'en reste que [`JOUR`].
pub(super) const LAMPES: [f32; 3] = [0.0, 0.35, 0.8];
pub(super) const JOUR: f32 = 0.35;

/// Les lampes seules : les couleurs du jeu, sans rien y changer.
pub(super) static AUCUN: Style = Style {
    nom: "original",
    voile: 0.0,
    voile_max: 0.0,
    contraste: 0.0,
    pivot: [0.0, 0.0],
    clairs: 0.0,
    ternes: 0.0,
    vifs: 0.0,
    blancs: 0.0,
    froid: 0.0,
    chaud: 0.0,
    realiste: None,
};

/// Les styles, dans l'ordre des valeurs 1 à 4 de `hnh_colors`.
pub(super) const STYLES: [Style; 4] = [
    Style {
        nom: "natural",
        voile: 0.80,
        voile_max: 0.011,
        contraste: 0.36,
        pivot: [0.36, 0.60],
        clairs: 0.12,
        ternes: 0.16,
        vifs: 0.0,
        blancs: 0.30,
        froid: 0.0,
        chaud: 0.0,
        realiste: None,
    },
    Style {
        nom: "vivid",
        voile: 0.90,
        voile_max: 0.014,
        contraste: 0.46,
        pivot: [0.36, 0.59],
        clairs: 0.20,
        ternes: 0.32,
        vifs: 0.05,
        blancs: 0.30,
        froid: 0.0,
        chaud: 0.0,
        realiste: None,
    },
    Style {
        nom: "cinema",
        voile: 0.70,
        voile_max: 0.011,
        contraste: 0.60,
        pivot: [0.36, 0.60],
        clairs: 0.05,
        ternes: 0.08,
        vifs: 0.0,
        blancs: 0.0,
        froid: 0.020,
        chaud: 0.018,
        realiste: None,
    },
    Style {
        nom: "realistic",
        voile: 0.80,
        voile_max: 0.011,
        contraste: 0.42,
        pivot: [0.34, 0.58],
        clairs: 0.0,
        ternes: 0.12,
        vifs: 0.0,
        blancs: 0.20,
        froid: 0.0,
        chaud: 0.0,
        realiste: Some(Realiste {
            halo: 0.15,
            relief: 1.0,
            nuit: 0.10,
            eteint: 0.15,
            corps: 0.22,
            densite: 0.04,
            retenue: 0.45,
        }),
    },
];

/// Les cases de la mesure : 64 du canal le plus fort de chaque point (4 valeurs sur 255 par case), 64 du plus faible (une).
const CASES: usize = 64;
pub(super) const MOTS: usize = 2 * CASES;
/// Trop peu de points pour croire la mesure (un écran noir, un logo) : la dernière reste.
const ASSEZ: u32 = 400;

/// Ce qu'on retient d'une image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Mesure {
    /// La lumière du canal le plus faible au centième le plus sombre : le voile gris posé sur toute l'image.
    pub(super) voile: f32,
    /// La clarté moyenne du canal le plus fort, et celle que 3 % des points dépassent.
    pub(super) moyenne: f32,
    pub(super) haut: f32,
}

impl Mesure {
    /// Avant la première mesure : aucun voile, une scène moyenne qui touche le blanc.
    pub(super) const NEUTRE: Mesure = Mesure { voile: 0.0, moyenne: 0.48, haut: 1.0 };

    fn vers(self, but: Mesure, parts: [f32; 2]) -> Mesure {
        let va = |de: f32, a: f32, part: f32| de + (a - de) * part;
        Mesure {
            voile: va(self.voile, but.voile, parts[0]),
            moyenne: va(self.moyenne, but.moyenne, parts[1]),
            haut: va(self.haut, but.haut, parts[1]),
        }
    }
}

/// La lumière d'une valeur de l'image (sRVB), et l'inverse.
pub(super) fn vers_lumiere(e: f32) -> f32 {
    if e <= 0.04045 { e / 12.92 } else { ((e + 0.055) / 1.055).powf(2.4) }
}

/// Où tombe la part `part` des points d'un compte, en cases, à une fraction de case près.
fn rang(cases: &[u32], total: u32, part: f32) -> f32 {
    let vise = total as f32 * part;
    let mut avant = 0.0;
    for (i, &n) in cases.iter().enumerate() {
        let n = n as f32;
        if n > 0.0 && avant + n >= vise {
            return i as f32 + ((vise - avant) / n).clamp(0.0, 1.0);
        }
        avant += n;
    }
    cases.len() as f32
}

/// La mesure d'un compte de points ; rien s'il y en a trop peu.
pub(super) fn mesurer(comptes: &[u32; MOTS]) -> Option<Mesure> {
    let (forts, faibles) = comptes.split_at(CASES);
    let total: u32 = forts.iter().sum();
    if total < ASSEZ {
        return None;
    }
    let clarte = |valeur: f32| vers_lumiere((valeur / 255.0).clamp(0.0, 1.0)).cbrt();
    let somme: f64 = forts.iter().enumerate().map(|(i, &n)| f64::from(n) * f64::from(clarte(4.0 * i as f32 + 1.5))).sum();
    Some(Mesure {
        voile: vers_lumiere(((rang(faibles, total, 0.01) - 0.5) / 255.0).max(0.0)),
        moyenne: (somme / f64::from(total)) as f32,
        haut: clarte(4.0 * rang(forts, total, 0.97) - 0.5),
    })
}

/// Comment les réglages suivent la scène : lentement tant qu'elle change peu à peu, vite après un changement de plan, qui le
/// cache. Rien ne doit se voir bouger.
pub(super) struct Suivi {
    ici: Mesure,
    derniere: Option<Mesure>,
    /// Le temps pendant lequel on va vite, en secondes.
    vite: f32,
}

impl Suivi {
    /// Un écart de clarté moyenne plus grand, d'une mesure à la suivante, est un changement de plan.
    const PLAN: f32 = 0.12;

    pub(super) const fn neuf() -> Suivi {
        Suivi { ici: Mesure::NEUTRE, derniere: None, vite: 0.0 }
    }

    /// `secondes` après l'image d'avant : ce qu'on croit de la scène, d'après la dernière mesure (`vue` si elle est neuve).
    pub(super) fn avancer(&mut self, vue: Option<Mesure>, secondes: f32) -> Mesure {
        if let Some(vue) = vue {
            if self.derniere.is_none_or(|d| (d.moyenne - vue.moyenne).abs() > Self::PLAN) {
                self.vite = 0.5;
            }
            self.derniere = Some(vue);
        }
        let secondes = secondes.clamp(0.0, 0.1);
        if let Some(but) = self.derniere {
            let part = |tau: f32| 1.0 - (-secondes / tau).exp();
            let parts = if self.vite > 0.0 {
                [part(0.1); 2]
            } else {
                // Une ombre qui s'approfondit se voit plus qu'une ombre qui s'éclaire.
                [part(if but.voile > self.ici.voile { 1.4 } else { 0.5 }), part(1.0)]
            };
            self.ici = self.ici.vers(but, parts);
        }
        self.vite = (self.vite - secondes).max(0.0);
        self.ici
    }

    /// Un changement de plan vient d'avoir lieu.
    pub(super) fn coupe(&self) -> bool {
        self.vite > 0.0
    }
}

/// Une scène sombre (1), une scène de jour (0), d'après sa clarté moyenne.
pub(super) fn sombre(scene: Mesure) -> f32 {
    1.0 - marche(0.28, 0.50, scene.moyenne)
}

/// Les mots donnés au programme, dans l'ordre de son `Reglage` : les seize premiers au programme des trois premiers styles, les
/// vingt-huit premiers aux deux autres, tous aux deux de l'ambiance.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Constantes {
    pub(super) taille: [u32; 2],
    pub(super) image: u32,
    pub(super) bruit: f32,
    pub(super) voile: f32,
    voile_inv: f32,
    contraste: f32,
    pivot: f32,
    clairs: f32,
    ternes: f32,
    vifs: f32,
    blancs: f32,
    froid: f32,
    chaud: f32,
    pub(super) bruit_poids: f32,
    libre: f32,
    /// 1 / la taille de la petite image des voisins : la passe l'écrit.
    pub(super) petite_inv: [f32; 2],
    pub(super) halo: f32,
    relief: f32,
    nuit: f32,
    corps: f32,
    densite: f32,
    retenue: f32,
    eteint: f32,
    libres: [f32; 3],
    /// L'ambiance du temps, en écarts. Le pivot à 0 : il n'y en a pas.
    pub(super) a_contraste: f32,
    pub(super) a_pivot: f32,
    pub(super) a_bas: f32,
    pub(super) a_couleur: f32,
    pub(super) a_ombres: [f32; 3],
    /// Pour la petite image, et par rapport à `halo` : `shader.hlsl` ne le lit pas.
    pub(super) a_trainee: f32,
    pub(super) a_lumieres: [f32; 3],
    a_libre: f32,
    pub(super) a_air: [f32; 3],
    a_libre2: f32,
}

/// Ce que reçoit le programme sans voisins, ce que reçoivent les deux qui les lisent, et les deux de l'ambiance.
pub(super) const CONSTANTES: u32 = 16;
pub(super) const CONSTANTES_VOISINS: u32 = 28;
pub(super) const CONSTANTES_AMBIANCE: u32 = 44;
const _: () = assert!(
    std::mem::offset_of!(Constantes, petite_inv) == 4 * CONSTANTES as usize
        && std::mem::offset_of!(Constantes, a_contraste) == 4 * CONSTANTES_VOISINS as usize
        && size_of::<Constantes>() == 4 * CONSTANTES_AMBIANCE as usize
);

impl Constantes {
    /// Une ambiance y est-elle posée ?
    pub(super) fn ambiance(&self) -> bool {
        self.a_pivot != 0.0
    }
}

pub(super) fn marche(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Style {
    /// Ce que le programme reçoit pour cette scène, à la force `force` (0 à 1), avec l'éclat de lampes `lampes` ([`LAMPES`]).
    /// `pas` : un pas de la sortie, 0 sans bruit.
    pub(super) fn constantes(
        &self,
        force: f32,
        lampes: f32,
        scene: Mesure,
        taille: [u32; 2],
        image: u32,
        pas: f32,
    ) -> Constantes {
        // (Le dernier 0,0006 : un voile si faible ne se voit pas, et retirer tout noircirait les ombres.)
        let voile = (scene.voile - 0.0006).clamp(0.0, self.voile_max);
        let nuit = sombre(scene);
        let plus = |part: fn(&Realiste) -> f32| force * self.realiste.as_ref().map_or(0.0, part);
        Constantes {
            taille,
            image,
            bruit: pas,
            voile: force * self.voile * voile,
            voile_inv: if voile > 1e-6 { 1.0 / voile } else { 0.0 },
            contraste: force * self.contraste,
            pivot: scene.moyenne.clamp(self.pivot[0], self.pivot[1]),
            clairs: force * self.clairs * (1.0 - 0.8 * marche(0.95, 0.99, scene.haut)),
            ternes: force * self.ternes,
            vifs: force * self.vifs,
            blancs: force * self.blancs,
            froid: force * self.froid,
            chaud: force * self.chaud,
            bruit_poids: if pas > 0.0 { 0.5 / pas } else { 0.0 },
            libre: 0.0,
            petite_inv: [0.0; 2],
            // La ligne « Lumières » et le style ne s'ajoutent pas : le plus fort des deux.
            halo: plus(|r| r.halo).max(lampes) * (JOUR + (1.0 - JOUR) * nuit),
            relief: plus(|r| r.relief),
            nuit: nuit * plus(|r| r.nuit),
            corps: plus(|r| r.corps),
            densite: plus(|r| r.densite),
            retenue: plus(|r| r.retenue),
            eteint: nuit * plus(|r| r.eteint),
            ..Constantes::default()
        }
    }
}

#[cfg(test)]
impl Constantes {
    /// Sans rien prendre des voisins : ni relief, ni éclat.
    pub(super) fn seul(&mut self) {
        (self.relief, self.halo) = (0.0, 0.0);
    }
}

/// Un point étalonné au processeur, loin de toute lampe et parmi des voisins comme lui : le même calcul que `shader.hlsl`, sans
/// le bruit.
#[cfg(test)]
pub(super) fn etalonner(e: [f32; 3], c: &Constantes) -> [f32; 3] {
    let l = e.map(vers_lumiere);
    etalonner_parmi(e, c, l[0].max(l[1]).max(l[2]).cbrt(), [0.0; 3])
}

/// Le même, avec la clarté moyenne de ses voisins et l'éclat qu'ils lui envoient.
#[cfg(test)]
pub(super) fn etalonner_parmi(e: [f32; 3], c: &Constantes, autour: f32, eclat: [f32; 3]) -> [f32; 3] {
    // Le programme du style Réaliste (à force 0, les deux calculs rendent le point tel quel).
    let realiste = c.corps != 0.0;
    let fort = |v: [f32; 3]| v[0].max(v[1]).max(v[2]);
    let faible = |v: [f32; 3]| v[0].min(v[1]).min(v[2]);
    let fois = |v: [f32; 3], k: [f32; 3]| v[0] * k[0] + v[1] * k[1] + v[2] * k[2];

    let l = e.map(vers_lumiere);
    let ecart = fort(l).max(0.0).cbrt() - autour;
    let retire = c.voile * (1.0 - (-faible(l) * c.voile_inv).exp());
    let l = l.map(|v| v - retire * (1.0 - v));

    let m = fort(l).max(0.0).cbrt();
    let r = if realiste {
        let relief = c.relief * ecart * (-60.0 * ecart * ecart).exp();
        1.0 + (1.0 - m) * (c.contraste * (m - c.pivot) + relief - c.nuit * (1.0 - m) - c.corps * m * m)
    } else {
        1.0 + (1.0 - m) * (c.contraste * (m - c.pivot) + c.clairs * m * m)
    };
    let l = l.map(|v| v * r * r * r);

    let [clarte, a, b] = oklab(l);
    let force = a.hypot(b) + 1e-6;
    let vers = |degres: f32| (a * degres.to_radians().cos() + b * degres.to_radians().sin()) / force;
    let peau = marche(0.70, 0.92, vers(50.0)) * marche(0.02, 0.045, force) * (1.0 - marche(0.15, 0.21, force));
    let terne = marche(0.004, 0.03, force) * (1.0 - marche(0.10, 0.22, force));
    let jaune = marche(0.55, 0.95, vers(85.0)) * marche(0.68, 0.85, clarte) * (1.0 - marche(0.03, 0.06, force));
    let (clarte, gain) = if realiste {
        let vive = force
            * (1.0 + c.ternes * terne * (1.0 - 0.85 * peau))
            * (1.0 - c.blancs * jaune)
            * (1.0 - c.eteint * (1.0 - marche(0.15, 0.50, clarte)));
        let trop = (vive - 0.13).max(0.0);
        let vive = vive - (trop - trop / (1.0 + 6.0 * c.retenue * trop));
        (clarte * (1.0 - c.densite * marche(0.05, 0.22, vive) * (1.0 - peau)), vive / force)
    } else {
        (clarte, (1.0 + (c.ternes * terne + c.vifs) * (1.0 - 0.85 * peau)) * (1.0 - c.blancs * jaune))
    };
    let milieu = 4.0 * clarte * (1.0 - clarte);
    let froid = milieu * (1.0 - marche(0.15, 0.60, clarte)) * c.froid;
    let chaud = milieu * marche(0.45, 0.80, clarte) * c.chaud;
    let (a, b) = (a * gain - 0.60 * froid + 0.30 * chaud, b * gain - 0.80 * froid + 0.95 * chaud);

    let o = [
        clarte + fois([a, b, 0.0], [0.396_337_78, 0.215_803_76, 0.0]),
        clarte + fois([a, b, 0.0], [-0.105_561_346, -0.063_854_17, 0.0]),
        clarte + fois([a, b, 0.0], [-0.089_484_18, -1.291_485_5, 0.0]),
    ]
    .map(|v| v * v * v);
    let l = [
        fois(o, [4.076_741_7, -3.307_711_6, 0.230_969_94]),
        fois(o, [-1.268_438, 2.609_757_4, -0.341_319_4]),
        fois(o, [-0.004_196_086_3, -0.703_418_6, 1.707_614_7]),
    ];
    let gris = clarte.clamp(0.0, 1.0).powi(3);
    let (haut, bas) = (fort(l), faible(l));
    let part = if haut > 1.0 { (1.0 - gris) / (haut - gris) } else { 1.0 };
    let part = part.min(if bas < 0.0 { gris / (gris - bas) } else { 1.0 });
    let l = l.map(|v| (gris + part * (v - gris)).clamp(0.0, 1.0));
    let l = if c.ambiance() { super::ambiance::eclairer(l, c) } else { l };
    let g: [f32; 3] = std::array::from_fn(|k| eclat[k] * c.halo + c.a_air[k] * autour * autour * autour);
    let plein = 1.0 + fort(g);
    std::array::from_fn(|k| vers_ecran(l[k] + g[k] / plein * (1.0 - l[k])))
}

#[cfg(test)]
pub(super) fn vers_ecran(l: f32) -> f32 {
    if l <= 0.003_130_8 { l * 12.92 } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 }
}

/// Une lumière dans Oklab : sa clarté, et sa couleur.
#[cfg(test)]
pub(super) fn oklab(l: [f32; 3]) -> [f32; 3] {
    let fois = |v: [f32; 3], k: [f32; 3]| v[0] * k[0] + v[1] * k[1] + v[2] * k[2];
    let o = [
        fois(l, [0.412_221_46, 0.536_332_55, 0.051_445_995]),
        fois(l, [0.211_903_5, 0.680_699_5, 0.107_396_96]),
        fois(l, [0.088_302_46, 0.281_718_85, 0.629_978_7]),
    ]
    .map(f32::cbrt);
    [
        fois(o, [0.210_454_26, 0.793_617_8, -0.004_072_047]),
        fois(o, [1.977_998_5, -2.428_592_2, 0.450_593_7]),
        fois(o, [0.025_904_037, 0.782_771_77, -0.808_675_77]),
    ]
}
