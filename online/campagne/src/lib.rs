// SPDX-License-Identifier: GPL-3.0-or-later
//! Les campagnes communes : `Coffre` les garde sur le disque, a part du solo ; `ModuleCampagne` les fait vivre dans le registre.
//! Aucun reseau, aucune horloge : les octets, l'heure et le dossier viennent de l'appelant. Tant qu'aucun coffre n'est ouvert, rien ne tourne.
#![forbid(unsafe_code)]

mod coffre;
mod disque;
mod etat;
mod module;
mod point;

pub use coffre::{Branche, Coffre, Copie, Ecart, FIN, Reprise};
pub use etat::{Affaires, Campagne, Commun, Compte, Hotes, Invitation, MODULE, Membre, Reglages, Valeur};
pub use module::ModuleCampagne;
pub use point::{Contenu, MembreVu, Point};
