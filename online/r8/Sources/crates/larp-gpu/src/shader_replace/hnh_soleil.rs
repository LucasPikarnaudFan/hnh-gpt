//! HNH, 29 déc. 2026 : les carreaux des ombres du soleil par rayons, comptés et rangés sans attentes inutiles
//! (`LARP_HNH_OMBRES_SOLEIL=1`, coupé par défaut).
//!
//! `67353810417f6c19` compte les carreaux de 16 points de l'écran qui vont dans chacune des 25 listes, `4e9b58cc637d9272` les
//! y écrit. Leur traduction fait s'attendre les 1 024 fils d'un groupe 410 fois, devant des zéros qu'un seul fil écrit : 278 µs
//! à eux deux sur une RTX 5080, quels que soient les carreaux, contre 10,8 réécrits (27 déc. 2026, 1707 × 960, hors du jeu).
//! De jour, ils coûtaient 0,25 ms par image dans la partie du 28 déc. à 13h44 ; de nuit ils ne tournent pas.
//!
//! La réécriture (`shaders/replace`, en tête de chaque source) suit celle que la base a faite de leurs deux jumeaux et rend
//! les mêmes mots, au bit : `hnh_ombres_tests` la compare à un troisième calcul. Le dossier `hnh-soleil`, dans celui des
//! remplacements, la donne (`apps/larp/build_support/hnh_soleil.rs`). Sans l'interrupteur rien n'est lu ; un fichier absent ou
//! qui ne va pas laisse la traduction, et le journal le dit. Chacun des deux vaut seul : il écrit ce qu'écrit la traduction.

use std::collections::HashMap;
use std::path::Path;

use super::{File, ReplacementHash, ReplacementKey, load_file};

const DOSSIER: &str = "hnh-soleil";

/// Compte, puis range.
const PROGRAMMES: [ReplacementKey; 2] =
    [(ReplacementHash(0x6735_3810_417f_6c19), "compute"), (ReplacementHash(0x4e9b_58cc_637d_9272), "compute")];

fn demandes(variable: Option<&str>) -> bool {
    variable.is_some_and(|v| v.trim() == "1")
}

/// À la lecture du dossier `dir` des remplacements : y ajoute les deux, s'ils sont demandés.
pub(super) fn poser(dir: &Path, bundled: bool, files: &mut HashMap<ReplacementKey, File>) {
    if demandes(std::env::var("LARP_HNH_OMBRES_SOLEIL").ok().as_deref()) {
        prendre(&dir.join(DOSSIER), bundled, files);
    }
}

/// Combien sont venus de `dossier`. Un programme que le dossier des remplacements donnait déjà reste le sien.
fn prendre(dossier: &Path, bundled: bool, files: &mut HashMap<ReplacementKey, File>) -> usize {
    let (mut prises, mut deja) = (0, 0);
    for key in PROGRAMMES {
        if files.contains_key(&key) {
            deja += 1;
            continue;
        }
        let path = dossier.join(format!("{}.{}.dxil", key.0, key.1));
        let lu = load_file(&path, bundled).and_then(|(_, file)| file.validate_sidecars(bundled).map(|()| file));
        match lu {
            Ok(file) => {
                files.insert(key, file);
                prises += 1;
            }
            Err(why) => {
                tracing::warn!(file = %path.display(), "HNH, ombres du soleil : version refusée : {why} ; la traduction reste");
            }
        }
    }
    tracing::info!(
        dossier = %dossier.display(),
        prises,
        deja,
        sur = PROGRAMMES.len(),
        "HNH, ombres du soleil : programmes pris dans ce dossier (LARP_HNH_OMBRES_SOLEIL)"
    );
    prises
}

#[cfg(test)]
mod tests {
    use super::super::{Replacements, read};
    use super::*;
    use std::path::PathBuf;
    use std::sync::OnceLock;

    fn identite(files: HashMap<ReplacementKey, File>) -> ([u8; 32], HashMap<ReplacementKey, File>) {
        let r = Replacements { files, shadow_od: OnceLock::new() };
        (r.identity(false), r.files)
    }

    /// `1` seulement : absent, vide ou autre chose, rien n'est lu.
    #[test]
    fn coupe_par_defaut() {
        assert!(![None, Some(""), Some("0"), Some("2"), Some("oui"), Some("11")].into_iter().any(demandes));
        assert!([Some("1"), Some(" 1 ")].into_iter().all(demandes));
    }

    /// Un dossier absent, ou des fichiers qui n'en sont pas : aucun n'est pris, et le manifeste des programmes préparés ne
    /// change pas.
    #[test]
    fn sans_les_fichiers_la_traduction_reste() {
        let dossier = std::env::temp_dir().join(format!("hnh-soleil-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dossier);
        let (avant, mut files) = identite(HashMap::new());
        assert_eq!(prendre(&dossier, true, &mut files), 0);
        std::fs::create_dir_all(&dossier).unwrap();
        for (hash, stage) in PROGRAMMES {
            std::fs::write(dossier.join(format!("{hash}.{stage}.dxil")), b"DXBC, coupe trop court").unwrap();
        }
        assert_eq!(prendre(&dossier, true, &mut files), 0);
        let (apres, files) = identite(files);
        assert_eq!((avant, files.len()), (apres, 0));
        std::fs::remove_dir_all(&dossier).unwrap();
    }

    /// Les vrais fichiers, dans un dossier de remplacements déjà construit : ils n'ont besoin que de ce que la traduction
    /// lie déjà (les données du jeu, les deux tables), rien d'autre ne bouge, et les programmes préparés sans eux ne servent
    /// pas avec eux.
    #[test]
    #[ignore = "HNH : demande HNH_SOLEIL, un dossier de remplacements livré avec son hnh-soleil"]
    fn les_deux_dun_vrai_dossier_sont_pris() {
        let dir = PathBuf::from(std::env::var_os("HNH_SOLEIL").expect("HNH_SOLEIL"));
        let sans = read(&dir, true).unwrap();
        let mut avec = read(&dir, true).unwrap();
        let deja = PROGRAMMES.iter().filter(|k| sans.files.contains_key(k)).count();
        assert_eq!(prendre(&dir.join(DOSSIER), true, &mut avec.files), PROGRAMMES.len() - deja);
        assert_eq!(avec.files.len(), sans.files.len() + PROGRAMMES.len() - deja);
        for (key, base) in &sans.files {
            assert_eq!(avec.files[key].bytes, base.bytes, "{}", key.0);
        }
        for key in PROGRAMMES {
            let file = &avec.files[&key];
            let liens: Vec<(u32, u32, u32)> = file.bindings.iter().map(|b| (b.kind, b.space, b.lower)).collect();
            assert_eq!(liens, [(2, 0, 0), (4, 1, 252), (4, 1, 253)], "{}", key.0);
            assert!(!file.uses_promoted_bindings() && file.views.is_empty() && file.interface.is_none());
        }
        if deja < PROGRAMMES.len() {
            assert_ne!(sans.identity(false), avec.identity(false));
        }
    }
}
