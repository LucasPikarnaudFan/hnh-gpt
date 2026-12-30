// SPDX-License-Identifier: GPL-3.0-or-later
//! Les missions a plusieurs : des donnees (`Definition`) jouees par un module du registre commun, nom « mission ».
//! Une seule a la fois. L'hote juge tout ; chaque etape part une seule fois ; un depart ne fait jamais echouer.
//!
//! Intentions (`quoi.k`) : `proposer{mission}`, `pret{pret,role?}`, `parts{p0,p1...}` (hote, par place), `accepter{version}`,
//! `demarrer` (hote), `abandonner`, `reprendre`, `quitter`,
//! et pendant le jeu, avec `partie`, `essai` et `etape` : `arrive{x,y,z}`, `fait{action}`, `cine_fini`, `cine_passer`,
//! `continuer{choix:"reduit"|"point"}`, `echec`.
#![forbid(unsafe_code)]

mod definition;
mod module;

pub use definition::{Definition, Etape, RoleMission};
pub use module::ModuleMissions;

/// La premiere mission, a nous. Ses positions sont a verifier en jeu.
pub const COLIS: &str = include_str!("../donnees/colis.json");
