// SPDX-License-Identifier: GPL-3.0-or-later
//! Les mods du joueur : sa bibliotheque, ses profils, et ce qu'une partie demande aux autres.
//! Rien ici ne touche au jeu, a son dossier ni au reseau : tout reste dans le dossier donne a `Profils::ouvrir`.
//! Un paquet vient de n'importe ou : borne avant d'etre lu, controle en entier, puis pose d'un seul renommage.
#![forbid(unsafe_code)]

mod bibliotheque;
mod conflits;
mod disque;
#[cfg(test)]
mod essais;
mod exigences;
mod manifeste;
mod profils;

pub use bibliotheque::{Bibliotheque, Lecteur, Mod, Portee, sceller};
pub use conflits::{Gravite, Probleme};
pub use exigences::{Ligne, Preparation, Statut};
pub use manifeste::{Dependance, Fichier, GenreMod, Manifeste, Parametre, Sorte};
pub use profils::{Changement, Charge, Chargement, Choix, Profil, Profils, ResumeMod, ResumeProfil, SANS_MODS};

use hnh_contrat::{Refus, cachee};

fn faux(code: &str, texte: impl Into<String>) -> Refus {
    Refus::nouveau(code, texte)
}

/// Un texte montre au joueur : une ligne, sans caractere cache.
fn texte_propre(quoi: &str, t: &str, max: usize) -> Result<(), Refus> {
    if t.trim().is_empty() || t.chars().count() > max || t.chars().any(cachee) {
        return Err(faux("texte.faux", format!("{quoi} : de 1 à {max} caractères visibles, sur une ligne.")));
    }
    Ok(())
}

/// Un bout de texte venu d'ailleurs, assez court et assez propre pour une phrase.
fn court(t: &str) -> String {
    t.chars().filter(|c| !cachee(*c)).take(60).collect()
}
