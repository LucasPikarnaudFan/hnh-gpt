// SPDX-License-Identifier: GPL-3.0-or-later
//! Pas plus de `max` fois par fenetre. Sans horloge : l'heure est donnee.
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cadence {
    max: u32,
    fenetre_ms: u64,
    heures: VecDeque<u64>,
}

impl Cadence {
    pub fn nouvelle(max: u32, fenetre_ms: u64) -> Self {
        Self { max, fenetre_ms, heures: VecDeque::new() }
    }

    /// Une heure d'avant un changement d'horloge (dans le futur) ne compte pas.
    fn compte(&self, t: u64, ms: u64) -> bool {
        t <= ms && ms - t < self.fenetre_ms
    }

    pub fn permet(&self, ms: u64) -> bool {
        self.heures.iter().filter(|&&t| self.compte(t, ms)).count() < self.max as usize
    }

    pub fn noter(&mut self, ms: u64) {
        let fenetre = self.fenetre_ms;
        self.heures.retain(|&t| t <= ms && ms - t < fenetre);
        self.heures.push_back(ms);
        while self.heures.len() > self.max as usize {
            self.heures.pop_front();
        }
    }

    /// Oui, et c'est compte ; non, et rien ne change.
    pub fn essayer(&mut self, ms: u64) -> bool {
        let oui = self.permet(ms);
        if oui {
            self.noter(ms);
        }
        oui
    }

    /// Quelque chose compte encore : sinon on peut l'oublier.
    pub fn active(&self, ms: u64) -> bool {
        self.heures.iter().any(|&t| self.compte(t, ms))
    }

    pub(crate) fn taille(&self) -> usize {
        self.heures.len()
    }
}
