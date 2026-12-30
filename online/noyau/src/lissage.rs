// SPDX-License-Identifier: GPL-3.0-or-later
//! Entre deux etats recus : un melange. Apres le dernier : 250 ms de prolongation, puis immobile, puis rien apres 1 s.

use std::collections::VecDeque;

use crate::{HnhEtat, HnhVehicule, VISE};

const GARDES: usize = 32;
const PROLONGE_MS: f64 = 250.0;
const FRAIS_MS: f64 = 1000.0;
const RETARD_MIN: f64 = 100.0;
const RETARD_MAX: f64 = 300.0;

pub trait Echantillon: Copy {
    fn temps(&self) -> u32;
    fn dater(&mut self, temps: u32);
    fn pos(&self) -> [f32; 3];
    fn melange(a: &Self, b: &Self, part: f32) -> Self;
    fn prolonge(&self, secondes: f32, fige: bool) -> Self;
}

fn entre<const N: usize>(a: [f32; N], b: [f32; N], part: f32) -> [f32; N] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * part)
}

fn avance(pos: [f32; 3], vitesse: [f32; 3], secondes: f32) -> [f32; 3] {
    std::array::from_fn(|i| pos[i] + vitesse[i] * secondes)
}

impl Echantillon for HnhEtat {
    fn temps(&self) -> u32 {
        self.temps_ms
    }
    fn dater(&mut self, temps: u32) {
        self.temps_ms = temps;
    }
    fn pos(&self) -> [f32; 3] {
        self.pos
    }
    fn melange(a: &Self, b: &Self, part: f32) -> Self {
        let tour = (b.cap - a.cap + 540.0).rem_euclid(360.0) - 180.0;
        let vise = if a.drapeaux & b.drapeaux & VISE != 0 { entre(a.vise, b.vise, part) } else { a.vise };
        Self {
            pos: entre(a.pos, b.pos, part),
            vitesse: entre(a.vitesse, b.vitesse, part),
            cap: (a.cap + tour * part).rem_euclid(360.0),
            vise,
            ..*a
        }
    }
    fn prolonge(&self, secondes: f32, fige: bool) -> Self {
        let vitesse = if fige { [0.0; 3] } else { self.vitesse };
        Self { pos: avance(self.pos, self.vitesse, secondes), vitesse, ..*self }
    }
}

impl Echantillon for HnhVehicule {
    fn temps(&self) -> u32 {
        self.temps_ms
    }
    fn dater(&mut self, temps: u32) {
        self.temps_ms = temps;
    }
    fn pos(&self) -> [f32; 3] {
        self.pos
    }
    fn melange(a: &Self, b: &Self, part: f32) -> Self {
        let cote = a.orientation.iter().zip(&b.orientation).map(|(x, y)| x * y).sum::<f32>();
        let vers = if cote < 0.0 { b.orientation.map(|x| -x) } else { b.orientation };
        let q = entre(a.orientation, vers, part);
        let norme = q.iter().map(|x| x * x).sum::<f32>().sqrt();
        let commandes = entre([a.volant, a.gaz, a.frein], [b.volant, b.gaz, b.frein], part);
        Self {
            pos: entre(a.pos, b.pos, part),
            orientation: if norme > 0.01 { q.map(|x| x / norme) } else { a.orientation },
            vitesse: entre(a.vitesse, b.vitesse, part),
            rotation: entre(a.rotation, b.rotation, part),
            volant: commandes[0],
            gaz: commandes[1],
            frein: commandes[2],
            ..*a
        }
    }
    fn prolonge(&self, secondes: f32, fige: bool) -> Self {
        let pos = avance(self.pos, self.vitesse, secondes);
        if fige { Self { pos, vitesse: [0.0; 3], rotation: [0.0; 3], ..*self } } else { Self { pos, ..*self } }
    }
}

/// Les derniers etats d'une meme chose, ranges par numero d'ordre.
pub struct Tampon<T> {
    file: VecDeque<(u32, T)>,
    vu: f64,
    retard: f64,
}

impl<T: Echantillon> Tampon<T> {
    pub fn new() -> Self {
        Self { file: VecDeque::new(), vu: 0.0, retard: RETARD_MIN }
    }

    /// Range un etat. Faux : deja la, trop vieux, ou son heure contredit ses voisins. Le plus neuf n'est jamais remplace par un vieux.
    pub fn ajouter(&mut self, ordre: u32, e: T, commun: f64) -> bool {
        let mut i = self.file.len();
        while i > 0 {
            let ecart = ordre.wrapping_sub(self.file[i - 1].0).cast_signed();
            if ecart == 0 {
                return false;
            }
            if ecart > 0 {
                break;
            }
            i -= 1;
        }
        let trop_vieux = i == 0 && !self.file.is_empty();
        let avant = i > 0 && self.file[i - 1].1.temps() >= e.temps();
        let apres = i < self.file.len() && self.file[i].1.temps() <= e.temps();
        if trop_vieux || avant || apres {
            return false;
        }
        if i == self.file.len() {
            self.vu = self.vu.max(commun - f64::from(e.temps()));
        }
        self.file.insert(i, (ordre, e));
        if self.file.len() > GARDES {
            self.file.pop_front();
        }
        true
    }

    /// Le retard d'affichage suit la liaison : 100 ms si elle est bonne, jusqu'a 300 ms sinon, sans a-coup.
    pub fn glisser(&mut self, ecoule: f64) {
        self.vu = (self.vu - ecoule * 0.01).max(0.0);
        let cible = (self.vu + 40.0).clamp(RETARD_MIN, RETARD_MAX);
        self.retard += (cible - self.retard).clamp(-0.1 * ecoule, 0.1 * ecoule);
    }

    pub fn lire(&self, commun: f64) -> Option<T> {
        let t = commun - self.retard;
        let dernier = self.file.back()?.1;
        let depuis = t - f64::from(dernier.temps());
        let mut vu = if depuis >= 0.0 {
            if depuis > FRAIS_MS {
                return None;
            }
            dernier.prolonge((depuis.min(PROLONGE_MS) / 1000.0) as f32, depuis > PROLONGE_MS)
        } else {
            let Some(i) = self.file.iter().rposition(|x| f64::from(x.1.temps()) <= t) else {
                // Il vient d'arriver, ou il date ses etats du futur : on montre le plus ancien, personne ne se rend invisible.
                let mut premier = self.file.front()?.1;
                premier.dater(f64::from(premier.temps()).min(commun).max(0.0) as u32);
                return Some(premier);
            };
            let (a, b) = (self.file[i].1, self.file.get(i + 1)?.1);
            let duree = f64::from(b.temps()) - f64::from(a.temps());
            if duree > FRAIS_MS {
                return None;
            }
            if saute(&a, &b, duree) { a } else { T::melange(&a, &b, ((t - f64::from(a.temps())) / duree) as f32) }
        };
        vu.dater(t.max(0.0) as u32);
        Some(vu)
    }

    /// Le dernier etat, immobile, aussi vieux soit-il.
    pub fn arret(&self, commun: f64) -> Option<T> {
        let mut e = self.file.back()?.1.prolonge((PROLONGE_MS / 1000.0) as f32, true);
        e.dater((commun - self.retard).max(0.0) as u32);
        Some(e)
    }
}

/// Un trajet impossible : une teleportation, qu'il ne faut pas etaler.
fn saute<T: Echantillon>(a: &T, b: &T, duree_ms: f64) -> bool {
    let (p, q) = (a.pos(), b.pos());
    let carre = (0..3).map(|i| f64::from(q[i] - p[i]).powi(2)).sum::<f64>();
    carre.sqrt() > 10.0 + 0.2 * duree_ms
}
