//! L'ambiance selon le temps qu'il fait dans le jeu (`hnh_ambiance`, page Image du menu F10, ou `LARP_HNH_AMBIANCE`), coupée par
//! défaut. Des nombres seulement : ce que chaque temps change à l'image, comment deux temps se mélangent, et comment on va de
//! l'un à l'autre sans que rien ne se voie bouger. `shader.hlsl` fait le calcul point par point (AMBIANCE = 1), [`eclairer`] le
//! refait ici pour les essais.
//!
//! - **Le jeu dit le temps** : `meteo.rs`, dans l'application, lit à chaque image le temps qui part, celui qui arrive, où en est
//!   le fondu, et l'heure. Rien n'est deviné sur l'image, rien n'est écrit dans le jeu.
//! - **Des écarts** : une recette à zéro ne change rien, et deux temps se mélangent comme le jeu mélange les siens.
//! - **Choisi à l'œil** : les recettes viennent de ce qu'un vrai ciel fait à la lumière (ombres bleues sous un ciel dégagé,
//!   lumière sans ombres sous un ciel couvert, air clair dans la brume), pas d'une mesure de la console.

use super::regle::{Constantes, JOUR, Mesure, marche, sombre};

/// Les familles de temps, dans l'ordre de [`Temps::parts`].
pub const SOLEIL: usize = 0;
pub const COUVERT: usize = 1;
pub const BRUME: usize = 2;
pub const PLUIE: usize = 3;
pub const ORAGE: usize = 4;
pub const FAMILLES: usize = 5;

/// La force des deux réglages, « Réelle » puis « Marquée », après « Origine ».
pub(super) const FORCES: [f32; 3] = [0.0, 1.0, 1.7];

/// Le temps qu'il fait dans le jeu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Temps {
    /// La part de chaque famille, de 0 à 1. Toutes à 0 : un temps inconnu, qui ne change rien.
    pub parts: [f32; FAMILLES],
    /// L'heure du jeu, en minutes depuis minuit, et le jour de l'année.
    pub minute: u32,
    pub jour: u32,
}

impl Temps {
    /// En un seul nombre, jamais nul : le fil du temps l'écrit et celui de la présentation le lit, sans verrou, et jamais à
    /// moitié.
    pub(super) fn en_un_mot(self) -> u64 {
        let parts = self.parts.iter().rev().fold(0, |mot, part| mot << 8 | (part.clamp(0.0, 1.0) * 255.0).round() as u64);
        1 << 63 | u64::from(self.jour.min(366)) << 51 | u64::from(self.minute.min(1_439)) << 40 | parts
    }

    pub(super) fn du_mot(mot: u64) -> Option<Temps> {
        (mot != 0).then(|| Temps {
            parts: std::array::from_fn(|k| (mot >> (8 * k) & 0xFF) as f32 / 255.0),
            minute: (mot >> 40 & 0x7FF) as u32,
            jour: (mot >> 51 & 0x1FF) as u32,
        })
    }

    /// La part de l'heure dorée et celle de la nuit, d'après l'horloge du jeu.
    ///
    /// ESTIMÉ : les heures du soleil à Miami, au jour de l'année près. Celles du jeu sont dans ses données, pas dans son
    /// programme ; les photos heure par heure les diront.
    pub(super) fn heure(&self) -> (f32, f32) {
        let ete = (std::f32::consts::TAU * (self.jour as f32 - 172.0) / 365.0).cos();
        let (lever, coucher) = (6.75 - 0.25 * ete, 18.9 + 1.25 * ete);
        let heure = self.minute as f32 / 60.0;
        // Les heures passées depuis le lever, ou qui restent avant le coucher ; sous zéro, le soleil est couché.
        let jour = (heure - lever).min(coucher - heure);
        let nuit = 1.0 - marche(-1.1, -0.4, jour);
        (marche(-0.6, -0.1, jour) * (1.0 - marche(0.9, 2.0, jour)) * (1.0 - nuit), nuit)
    }

    /// Pour la ligne d'état du menu et pour le journal (74 signes au plus).
    pub(super) fn phrase(&self, en: bool) -> String {
        let noms =
            if en { ["sun", "overcast", "mist", "rain", "storm"] } else { ["soleil", "couvert", "brume", "pluie", "orage"] };
        let mut parts: Vec<_> = noms.into_iter().zip(self.parts).filter(|(_, part)| *part >= 0.05).collect();
        parts.sort_by(|a, b| b.1.total_cmp(&a.1));
        let dits: Vec<_> = parts.iter().take(2).map(|(nom, part)| format!("{nom} {:.0} %", 100.0 * part)).collect();
        let (doree, nuit) = self.heure();
        let moment = match (doree >= 0.5, nuit >= 0.5, en) {
            (true, _, false) => ", heure dorée",
            (true, _, true) => ", golden hour",
            (_, true, false) => ", nuit",
            (_, true, true) => ", night",
            _ => "",
        };
        let ciel = match (dits.is_empty(), en) {
            (false, _) => dits.join(", "),
            (true, false) => "temps inconnu".into(),
            (true, true) => "unknown weather".into(),
        };
        let (h, m) = (self.minute / 60, self.minute % 60);
        if en {
            format!("Read in the game: {ciel}, {h}:{m:02}{moment}.")
        } else {
            format!("Lu dans le jeu : {ciel}, {h} h {m:02}{moment}.")
        }
    }
}

/// Ce qu'un temps change à l'image. Des écarts : tout à zéro, rien ne change.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Recette {
    /// La pente autour de la clarté moyenne (sous zéro : une lumière douce, sans ombres nettes) ; les tons bas.
    contraste: f32,
    bas: f32,
    couleur: f32,
    /// La couleur de la lumière dans les ombres, et là où il fait clair.
    ombres: [f32; 3],
    lumieres: [f32; 3],
    /// La lumière que l'air humide ajoute, là où il fait clair autour.
    air: [f32; 3],
    /// L'éclat des lampes en plus, et ce qu'un sol mouillé en renvoie vers le bas.
    lampes: f32,
    trainee: f32,
    /// La part du voile que le style ne retire plus : une brume est un voile voulu.
    brume: f32,
}

const RIEN: Recette = Recette {
    contraste: 0.0,
    bas: 0.0,
    couleur: 0.0,
    ombres: [0.0; 3],
    lumieres: [0.0; 3],
    air: [0.0; 3],
    lampes: 0.0,
    trainee: 0.0,
    brume: 0.0,
};

/// Une couleur de lumière qui laisse à un gris sa clarté : ce qu'elle ajoute à un canal, elle le retire aux autres.
const fn teinte(rvb: [f32; 3]) -> [f32; 3] {
    let gris = 0.2126 * rvb[0] + 0.7152 * rvb[1] + 0.0722 * rvb[2];
    [rvb[0] - gris, rvb[1] - gris, rvb[2] - gris]
}

/// Le plein soleil, l'heure dorée, la nuit, puis les quatre autres familles, pour « Réelle ».
const RECETTES: [Recette; 7] = [
    // Un soleil net : des ombres franches, bleues du ciel, et une lumière à peine chaude.
    Recette {
        contraste: 0.15,
        bas: -0.03,
        couleur: 0.06,
        ombres: teinte([-0.045, -0.006, 0.065]),
        lumieres: teinte([0.032, 0.006, -0.045]),
        ..RIEN
    },
    // Le soleil bas : une lumière d'ambre, des ombres violettes, un air doré.
    Recette {
        contraste: 0.06,
        couleur: 0.03,
        ombres: teinte([-0.015, -0.030, 0.070]),
        lumieres: teinte([0.110, 0.012, -0.160]),
        air: [0.045, 0.025, 0.010],
        lampes: 0.15,
        brume: 0.3,
        ..RIEN
    },
    // La nuit : des ombres un peu plus claires et bleues, pour que les lampes chaudes s'en détachent.
    Recette {
        bas: 0.04,
        couleur: -0.03,
        ombres: teinte([-0.080, -0.015, 0.110]),
        lumieres: teinte([0.018, 0.0, -0.026]),
        lampes: 0.15,
        ..RIEN
    },
    // Couvert : tout le ciel éclaire, donc presque pas d'ombres, des couleurs éteintes, une lumière à peine froide.
    Recette {
        contraste: -0.10,
        couleur: -0.12,
        ombres: teinte([-0.018, 0.0, 0.030]),
        lumieres: teinte([-0.030, 0.0, 0.036]),
        air: [0.009, 0.010, 0.011],
        brume: 0.3,
        ..RIEN
    },
    // La brume : l'air est clair, le contraste s'efface.
    Recette {
        contraste: -0.18,
        bas: 0.03,
        couleur: -0.18,
        ombres: teinte([-0.012, 0.0, 0.021]),
        lumieres: teinte([-0.012, 0.0, 0.015]),
        air: [0.060, 0.063, 0.067],
        lampes: 0.20,
        brume: 0.8,
        ..RIEN
    },
    // La pluie : une lumière grise et froide, un sol sombre qui renvoie les lampes en longueur.
    Recette {
        contraste: 0.04,
        bas: -0.07,
        couleur: -0.11,
        ombres: teinte([-0.045, 0.0, 0.054]),
        lumieres: teinte([-0.039, 0.0, 0.045]),
        air: [0.018, 0.0195, 0.022],
        lampes: 0.18,
        trainee: 0.12,
        brume: 0.4,
    },
    // L'orage : le jour baisse, la lumière tire vers le vert-bleu, les lampes ressortent.
    Recette {
        contraste: 0.13,
        bas: -0.13,
        couleur: -0.15,
        ombres: teinte([-0.065, 0.006, 0.045]),
        lumieres: teinte([-0.052, 0.009, 0.033]),
        air: [0.009, 0.010, 0.011],
        lampes: 0.22,
        trainee: 0.15,
        brume: 0.2,
    },
];

impl Recette {
    fn avec(self, autre: Recette, f: impl Fn(f32, f32) -> f32) -> Recette {
        let trois = |a: [f32; 3], b: [f32; 3]| std::array::from_fn(|k| f(a[k], b[k]));
        Recette {
            contraste: f(self.contraste, autre.contraste),
            bas: f(self.bas, autre.bas),
            couleur: f(self.couleur, autre.couleur),
            ombres: trois(self.ombres, autre.ombres),
            lumieres: trois(self.lumieres, autre.lumieres),
            air: trois(self.air, autre.air),
            lampes: f(self.lampes, autre.lampes),
            trainee: f(self.trainee, autre.trainee),
            brume: f(self.brume, autre.brume),
        }
    }

    /// Celle du temps qu'il fait, à l'heure qu'il est.
    fn du_temps(temps: &Temps) -> Recette {
        let (doree, nuit) = temps.heure();
        let [soleil, couvert, brume, pluie, orage] = temps.parts;
        // Un ciel bouché cache le soleil bas ; la nuit, il compte moins, et la nuit compte moins sous lui.
        let bouche = (1.0 - 0.5 * nuit) * (1.0 - 0.2 * doree);
        let parts = [
            soleil * (1.0 - doree) * (1.0 - nuit),
            doree * (soleil + 0.4 * brume + 0.2 * couvert + 0.1 * pluie),
            nuit * (soleil + 0.5 * (couvert + brume + pluie + orage)),
            couvert * bouche,
            brume * bouche,
            pluie * bouche,
            orage * bouche,
        ];
        RECETTES.iter().zip(parts).fold(RIEN, |somme, (recette, part)| somme.avec(*recette, |a, b| a + part * b))
    }
}

/// L'ambiance à l'écran. Elle va vers celle du temps qu'il fait en quelques secondes : un temps imposé d'un coup, une horloge
/// qui saute ne se voient pas. Un changement de plan cache tout : elle y va d'un coup.
pub(super) struct Ambiance(Option<Recette>);

impl Ambiance {
    const LENT: f32 = 2.5;
    const VITE: f32 = 0.1;

    pub(super) const fn neuve() -> Ambiance {
        Ambiance(None)
    }

    /// `secondes` après l'image d'avant. Juste allumée, elle est tout de suite celle du temps : le joueur voit ce qu'il choisit.
    pub(super) fn avancer(&mut self, temps: Option<Temps>, secondes: f32, coupe: bool) {
        // Le temps du jeu n'est lu qu'une fois par seconde : pas encore lu, elle attend au lieu de partir de « rien » et de glisser.
        if temps.is_none() && self.0.is_none() {
            return;
        }
        let but = temps.as_ref().map_or(RIEN, Recette::du_temps);
        let part = 1.0 - (-secondes.clamp(0.0, 0.1) / if coupe { Self::VITE } else { Self::LENT }).exp();
        self.0 = Some(self.0.map_or(but, |ici| ici.avec(but, |a, b| a + (b - a) * part)));
    }

    /// L'ajoute à ce que le style demande, à cette force ([`FORCES`]).
    pub(super) fn poser(&self, force: f32, scene: Mesure, c: &mut Constantes) {
        let Some(r) = self.0.filter(|r| *r != RIEN && force != 0.0) else { return };
        let nuit = sombre(scene);
        let lampes = force * (JOUR + (1.0 - JOUR) * nuit);
        c.voile *= 1.0 - (force * r.brume).min(1.0);
        c.halo += lampes * r.lampes;
        // De jour, un sol mouillé renvoie le ciel, pas les lampes. (Le programme multiplie par `halo` toute leur lumière.)
        c.a_trainee = if c.halo > 0.0 { force * nuit * r.trainee / c.halo } else { 0.0 };
        // Une scène sombre n'est jamais assombrie : de ces deux-là, il n'y reste que ce qui l'éclaircit.
        c.a_contraste = force * r.contraste * (1.0 - nuit);
        c.a_bas = force * if r.bas < 0.0 { r.bas * (1.0 - nuit) } else { r.bas };
        c.a_pivot = scene.moyenne.clamp(0.36, 0.60);
        c.a_couleur = force * r.couleur;
        c.a_ombres = r.ombres.map(|v| force * v);
        c.a_lumieres = r.lumieres.map(|v| force * v);
        c.a_air = r.air.map(|v| force * v);
    }
}

/// La fonction `ambiance` de `shader.hlsl`, au processeur.
#[cfg(test)]
pub(super) fn eclairer(l: [f32; 3], c: &Constantes) -> [f32; 3] {
    let m = l[0].max(l[1]).max(l[2]).max(0.0).cbrt();
    let r = 1.0 + (1.0 - m) * (c.a_contraste * (m - c.a_pivot) + c.a_bas * (1.0 - m));
    let l = l.map(|v| v * r * r * r);
    let m = m * r;
    let garde = 1.0 - m.powi(6);
    let gris = 0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2];
    let clair = marche(0.35, 0.75, m);
    std::array::from_fn(|k| {
        let v = (l[k] + garde * c.a_couleur * (l[k] - gris)).max(0.0);
        (v * (1.0 + garde * (c.a_ombres[k] + (c.a_lumieres[k] - c.a_ombres[k]) * clair))).clamp(0.0, 1.0)
    })
}

#[cfg(test)]
impl Ambiance {
    /// Installée depuis longtemps.
    pub(super) fn posee(temps: Temps) -> Ambiance {
        Ambiance(Some(Recette::du_temps(&temps)))
    }

    pub(super) fn copie(&self) -> Ambiance {
        Ambiance(self.0)
    }

    /// Le plus grand écart entre deux ambiances, sur tout ce qui les fait.
    pub(super) fn ecart(&self, autre: &Ambiance) -> f32 {
        let plus = std::cell::Cell::new(0.0f32);
        self.0.unwrap_or(RIEN).avec(autre.0.unwrap_or(RIEN), |a, b| {
            plus.set(plus.get().max((a - b).abs()));
            0.0
        });
        plus.get()
    }
}
