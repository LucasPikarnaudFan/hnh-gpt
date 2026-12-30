//! HNH : `hnh-soleil`, les deux programmes réécrits des carreaux des ombres du soleil (`LARP_HNH_OMBRES_SOLEIL`,
//! `crates/larp-gpu/src/shader_replace/hnh_soleil.rs`), mis à part : livrés, ils ne servent que si le joueur les demande.

use std::path::{Path, PathBuf};

pub const DOSSIER: &str = "hnh-soleil";

/// Compte les carreaux de chaque liste, puis les range (`shaders/replace`).
const PROGRAMMES: [&str; 2] = ["67353810417f6c19", "4e9b58cc637d9272"];

/// Recopie les deux, déjà compilés dans `sortie`, dans leur dossier ; rend les copies. Une copie déjà juste n'est pas
/// récrite : la construction surveille ce dossier.
pub fn ranger(sortie: &Path) -> Result<Vec<PathBuf>, String> {
    let dire = |chemin: &Path, e: std::io::Error| format!("{}: {e}", chemin.display());
    let dossier = sortie.join(DOSSIER);
    std::fs::create_dir_all(&dossier).map_err(|e| dire(&dossier, e))?;
    PROGRAMMES
        .iter()
        .map(|empreinte| {
            let nom = format!("{empreinte}.compute.dxil");
            let (de, vers) = (sortie.join(&nom), dossier.join(&nom));
            let octets = std::fs::read(&de).map_err(|e| dire(&de, e))?;
            if std::fs::read(&vers).ok().as_ref() != Some(&octets) {
                std::fs::write(&vers, octets).map_err(|e| dire(&vers, e))?;
            }
            Ok(vers)
        })
        .collect()
}
