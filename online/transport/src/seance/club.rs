// SPDX-License-Identifier: GPL-3.0-or-later
//! La partie, dite au HNH Club de ce PC : ouverte ou pleine, et qui y est. Le Club décide de ce qu'un ami en apprend.
use super::*;
use crate::api::DEDANS;
use crate::club::cahier::Soiree;

impl Seance<'_> {
    pub(super) fn dire_au_club(&self) {
        let Some(club) = self.p.le_club() else { return };
        let (l, fiche) = (self.session.participants(), self.session.fiche());
        // Pas encore entré, ou en train de partir : pas de partie à montrer.
        let dedans = matches!(self.p.phase(), HOTE | DEDANS) && !self.p.depart_voulu() && l.iter().any(|p| p.id == self.p.moi());
        club.soiree(fiche.filter(|_| dedans).map(|f| Soiree {
            hote: self.p.est_hote(),
            code: if self.p.est_hote() { self.p.code() } else { String::new() },
            pleine: l.len() >= usize::from(f.places),
            genre: f.genre,
            joueurs: l.iter().filter(|p| p.present).map(|p| (p.id, p.nom.clone())).collect(),
        }));
    }
}
