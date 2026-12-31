// SPDX-License-Identifier: GPL-3.0-or-later
//! Ce qu'une valeur recue a le droit d'etre : nombres finis et bornes. Hors bornes : `None`, tout le message est refuse.

use crate::{DETRUIT, G_ANIMAL, G_PIETON, G_VEHICULE, HnhEtat, HnhEvenement, HnhMonde, HnhVehicule, JOUEURS, SANS_CIBLE, TOUS, VISE};

const MONDE_M: f32 = 50_000.0;
const VITESSE_MAX: f32 = 500.0;
const ROTATION_MAX: f32 = 200.0;
const PLEIN: u16 = 1000;
/// Force ou degats d'un seul evenement, sur 1000 de sante.
pub const FORCE_MAX: f32 = 1000.0;
pub const SIEGE_MAX: i32 = 15;

fn borne(v: &[f32], max: f32) -> bool {
    v.iter().all(|x| x.is_finite() && x.abs() <= max)
}

pub fn etat(mut e: HnhEtat) -> Option<HnhEtat> {
    if !borne(&e.pos, MONDE_M) || !borne(&e.vitesse, VITESSE_MAX) || !borne(&[e.cap], 100_000.0) || !borne(&e.vise, MONDE_M) {
        return None;
    }
    if e.sante > PLEIN || e.armure > PLEIN || !(-1..=SIEGE_MAX).contains(&e.siege) {
        return None;
    }
    e.cap = e.cap.rem_euclid(360.0);
    e.drapeaux &= 0xFFFF;
    if e.drapeaux & VISE == 0 {
        e.vise = [0.0; 3];
    }
    if e.vehicule == 0 {
        e.siege = 0;
    }
    Some(e)
}

pub fn vehicule(mut v: HnhVehicule) -> Option<HnhVehicule> {
    if v.numero == 0 || !borne(&v.pos, MONDE_M) || !borne(&v.vitesse, VITESSE_MAX) || !borne(&v.rotation, ROTATION_MAX) {
        return None;
    }
    if !borne(&[v.volant, v.gaz, v.frein], 1.001) || !borne(&v.orientation, 2.0) || v.moteur > PLEIN || v.caisse > PLEIN {
        return None;
    }
    let norme = v.orientation.iter().map(|x| x * x).sum::<f32>().sqrt();
    if !(0.5..=2.0).contains(&norme) {
        return None;
    }
    v.orientation = v.orientation.map(|x| x / norme);
    v.drapeaux &= DETRUIT * 2 - 1;
    Some(v)
}

pub fn evenement(e: HnhEvenement) -> Option<HnhEvenement> {
    let vers_connu = e.vers == TOUS || (e.vers as usize) < JOUEURS;
    if !(1..=13).contains(&e.sorte) || (e.de as usize) >= JOUEURS || !vers_connu {
        return None;
    }
    if !borne(&e.pos, MONDE_M) || !e.force.is_finite() || !(0.0..=FORCE_MAX).contains(&e.force) {
        return None;
    }
    Some(e)
}

/// Une entite de la foule, telle que le jeu la pose ou telle qu'elle arrive.
pub fn monde(mut e: HnhMonde) -> Option<HnhMonde> {
    if e.numero == 0 || !(G_PIETON..=G_ANIMAL).contains(&e.genre) || e.sante > PLEIN {
        return None;
    }
    if !borne(&e.pos, MONDE_M) || !borne(&e.vitesse, VITESSE_MAX) || !borne(&[e.cap, e.tangage, e.roulis], 100_000.0) {
        return None;
    }
    if e.cible != SANS_CIBLE && usize::from(e.cible) >= JOUEURS {
        return None;
    }
    if e.genre == G_VEHICULE {
        e.dans = 0;
    } else {
        (e.tangage, e.roulis) = (0.0, 0.0);
    }
    // A pied, le siege ne veut rien dire : le jeu y laisse ce qu'il veut.
    if e.dans == 0 {
        e.siege = 0;
    } else if e.dans == e.numero || !(-1..=SIEGE_MAX).contains(&i32::from(e.siege)) {
        return None;
    }
    e.cap = e.cap.rem_euclid(360.0);
    e.drapeaux &= 0x1_FFFF;
    Some(e)
}
