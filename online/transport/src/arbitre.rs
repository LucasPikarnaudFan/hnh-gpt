// SPDX-License-Identifier: GPL-3.0-or-later
//! Chez l'hote : la garde (`hnh-garde`) branchee sur le canal rapide. Le noyau connait des places, la garde connait des joueurs.

use crate::api::JOUEURS;
use hnh_contrat::{JoueurId, mods_permis};
use hnh_garde::{Avis, Coup, Garde, Vu};
use hnh_noyau::{GENRE_COUP, HnhEtat, HnhEvenement, Juge, Noyau};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

struct Etat {
    garde: Garde,
    places: [Option<JoueurId>; JOUEURS],
    ici: [[f32; 3]; JOUEURS],
    /// Ceux qu'un autre joueur peut blesser, d'apres les regles de la partie.
    blessables: [bool; JOUEURS],
}

/// Partage entre le fil du reseau et la seance : tenu quelques microsecondes, et toujours pris en dernier.
#[derive(Clone)]
pub struct Arbitre(Arc<Mutex<Etat>>);

impl Default for Arbitre {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(Etat { garde: Garde::nouvelle(mods_permis), places: [None; JOUEURS], ici: [[0.0; 3]; JOUEURS], blessables: [false; JOUEURS] })))
    }
}

impl Arbitre {
    fn etat(&self) -> MutexGuard<'_, Etat> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// Un coeur d'hote qui demande son avis a la garde.
    pub fn noyau(&self, ms: u64) -> Noyau {
        let mut n = Noyau::hote(ms);
        n.juger_par(Box::new(self.clone()));
        n
    }
    pub fn commencer(&self, permis: fn(&JoueurId) -> bool) {
        self.etat().garde = Garde::nouvelle(permis);
    }
    pub fn asseoir(&self, places: &[Option<JoueurId>; JOUEURS]) {
        self.etat().places = *places;
    }
    pub fn blessables(&self, qui: [bool; JOUEURS]) {
        self.etat().blessables = qui;
    }
    pub fn deplacement_voulu(&self, ms: u64) {
        self.etat().garde.deplacement_voulu(ms);
    }
    pub fn avis(&self) -> Vec<Avis> {
        self.etat().garde.avis()
    }
}

impl Juge for Arbitre {
    fn ou_est(&mut self, place: u32, e: &HnhEtat, ms: u64) -> [f32; 3] {
        let mut s = self.etat();
        let i = place as usize;
        let Some(qui) = s.places.get(i).copied().flatten() else { return e.pos };
        let v = Vu {
            temps_ms: e.temps_ms, drapeaux: e.drapeaux, pos: e.pos, vitesse: e.vitesse, modele: e.modele, sante: e.sante, armure: e.armure, assis: e.vehicule != 0,
        };
        let ici = s.garde.etat(&qui, &v, ms);
        s.ici[i] = ici;
        ici
    }

    fn degats(&mut self, e: &HnhEvenement, ms: u64) {
        let mut s = self.etat();
        let (de, vers) = (e.de as usize, e.vers as usize);
        // L'hote qui tire n'est pas dans la table des places : un nom a lui, jamais celui d'un invite.
        let tireur = if de == 0 { Some(JoueurId([0; 32])) } else { s.places.get(de).copied().flatten() };
        let (Some(tireur), Some(Some(victime)), Some(true)) = (tireur, s.places.get(vers).copied(), s.blessables.get(vers).copied()) else { return };
        let distance = (0..3).map(|k| (e.pos[k] - s.ici[vers][k]).powi(2)).sum::<f32>().sqrt();
        s.garde.coup(&tireur, &victime, &Coup { suite: e.a as u32, de_pres: e.a >> 32 == GENRE_COUP, force: e.force, distance }, ms);
    }
}
