// SPDX-License-Identifier: GPL-3.0-or-later
//! Qui est assis ou. Le jeu de l'hote decide (`Registre`, hnh_online_vehicules.hpp) ; le noyau porte ses messages sans y toucher, les lit au
//! passage, et tient sur chaque PC la meme table : jamais deux joueurs sur un siege, jamais un joueur sur deux sieges.

use crate::JOUEURS;

/// La case `b` de MONTER et de DESCENDRE, comme le menu l'ecrit :
/// siege + 128 | joueur << 8 | passagers << 16 | reponse << 24 | accorde << 25.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mot {
    /// -1 : le volant ; 0 a 14 ; `AUCUN_SIEGE`.
    pub siege: i32,
    pub joueur: u32,
    pub passagers: u32,
    pub reponse: bool,
    pub accorde: bool,
}

impl Mot {
    pub const AUCUN_SIEGE: i32 = -100;

    pub fn ecrire(self) -> u64 {
        let siege = u64::from((self.siege + 128).cast_unsigned() & 0xFF);
        let qui = u64::from(self.joueur & 0xFF) << 8 | u64::from(self.passagers & 0xFF) << 16;
        siege | qui | u64::from(self.reponse) << 24 | u64::from(self.accorde) << 25
    }

    /// `None` : ce n'est pas un mot du menu. Le message passe quand meme, mais il n'assoit et ne leve personne.
    pub fn lire(b: u64) -> Option<Self> {
        let octet = |n: u32| (b >> n & 0xFF) as u32;
        let mot = Self {
            siege: octet(0).cast_signed() - 128,
            joueur: octet(8),
            passagers: octet(16),
            reponse: b >> 24 & 1 != 0,
            accorde: b >> 25 & 1 != 0,
        };
        let siege = mot.siege == Self::AUCUN_SIEGE || (-1..15).contains(&mot.siege);
        (b >> 26 == 0 && siege && (mot.joueur as usize) < JOUEURS && mot.passagers < 16).then_some(mot)
    }
}

/// Par place : (vehicule, siege) ; vehicule 0 : a pied.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Table([(u32, i32); JOUEURS]);

impl Table {
    pub fn de(&self, joueur: u32) -> (u32, i32) {
        self.0.get(joueur as usize).copied().unwrap_or_default()
    }
    pub fn toutes(&self) -> [(u32, i32); JOUEURS] {
        self.0
    }
    /// Le dernier mot de l'hote l'emporte : celui qui etait sur ce siege n'y est plus.
    pub fn asseoir(&mut self, joueur: u32, vehicule: u32, siege: i32) {
        self.0.iter_mut().filter(|a| **a == (vehicule, siege)).for_each(|a| *a = (0, 0));
        if let Some(a) = self.0.get_mut(joueur as usize).filter(|_| vehicule != 0) {
            *a = (vehicule, siege);
        }
    }
    pub fn lever(&mut self, joueur: u32) {
        if let Some(a) = self.0.get_mut(joueur as usize) {
            *a = (0, 0);
        }
    }
    pub fn conducteur(&self, vehicule: u32) -> Option<u32> {
        (0..JOUEURS as u32).find(|p| vehicule != 0 && self.de(*p) == (vehicule, -1))
    }
    pub fn occupe(&self, vehicule: u32) -> bool {
        self.0.iter().any(|a| a.0 == vehicule)
    }
}
