// SPDX-License-Identifier: GPL-3.0-or-later
//! Entre joueurs : groupes, marqueurs, prets, mode passif, apparence, amis, blocage, sourdine, signalement.
//! Aucun reseau ici, et aucune horloge : l'heure vient toujours de l'appelant.
#![forbid(unsafe_code)]

mod avatar;
mod cadence;
mod fichiers;
mod module;
mod noms;

pub use avatar::{Avatar, Catalogue};
pub use cadence::Cadence;
pub use fichiers::{Amis, Blocages, Liste, Motif, Personnage, Signalement, Sourdines, bloquer, entend, signaler};
pub use module::{Etat, Groupe, Marqueur, ModuleSocial, bornes};
pub use noms::{etiquette, repere, ressemblants, squelette};
