// SPDX-License-Identifier: GPL-3.0-or-later
//! Le monde partage. `ModuleMonde` : ce qui doit etre pareil chez tous et ne se rejoue pas (portes, objets, recherche, heure, meteo).
//! `rapide` : qui simule un passant ou une voiture, qui le recoit et a quelle frequence. Ni reseau, ni disque.
#![forbid(unsafe_code)]

mod module;
pub mod rapide;

pub use module::{Cle, DELAIS_MAX, ModuleMonde, OBJETS_MAX, PART_MAX, PORTES_MAX, RegleRecherche, UNIQUES_MAX};
