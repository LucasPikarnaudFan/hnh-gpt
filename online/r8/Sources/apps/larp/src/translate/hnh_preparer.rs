//! HNH 1.16.1 : `vodka hnh-preparer`, les programmes de la carte d'une partie, fabriqués avant de la lancer.
//!
//! Le launcher le lance une fois après une mise à jour, avec les réglages de la partie, et relit deux sortes de lignes :
//! `PROGRESS faits/total` et `HNH-PREPARER …`. Le jeu n'est pas lancé, rien n'est lu hors des fichiers donnés et des
//! dossiers de cache. Coupé, il reprend où il en était (`larp_gpu::pipeline::hnh_preparer`).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::Result;
use larp_gpu::pipeline::hnh_preparer::Preparation;
use larp_hle::modules::d3d12x;

use super::prepare::{check_cache_writes, settings_path};

/// Une ligne pour le launcher. S'il a été fermé, plus personne ne la lit : tout s'arrête là, sans attendre le pilote de la
/// carte, et la suite se fera la prochaine fois. Un moteur resté seul passerait pour une partie ouverte.
fn dire(ligne: String) {
    let mut sortie = std::io::stdout().lock();
    if writeln!(sortie, "{ligne}").and_then(|()| sortie.flush()).is_err() {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentProcess() -> *mut std::ffi::c_void;
            fn TerminateProcess(process: *mut std::ffi::c_void, code: u32) -> i32;
        }
        // SAFETY: ce programme, et rien d'autre. Les blobs s'écrivent sous un nom provisoire : aucun ne reste à moitié.
        unsafe { TerminateProcess(GetCurrentProcess(), 3) };
    }
}

/// Lit les programmes du jeu qui manquent, dans l'ordre des fichiers, et s'arrête dès qu'ils y sont tous.
fn chercher(fichiers: &[PathBuf], preparation: &mut Preparation) {
    for fichier in fichiers {
        if preparation.a_trouver() == 0 {
            return;
        }
        if let Err(e) = super::discovery::visit(fichier, |octets| preparation.donner(&octets)) {
            // Un fichier illisible n'arrête rien : le jeu fera au chargement ce qui n'a pas pu l'être ici.
            dire(format!("HNH-PREPARER fichier illisible : {e}"));
        }
    }
}

/// Trois cœurs logiques sur quatre, de deux à seize : quelqu'un attend derrière la barre, et le launcher donne à ce
/// programme une priorité basse, le PC reste donc utilisable. Mesuré sur la vraie carte : 150 Mo par fil.
fn fils(demandes: Option<usize>, logiques: usize) -> usize {
    demandes.unwrap_or((logiques * 3 / 4).min(16)).clamp(2, 24)
}

pub fn hnh_preparer(fichiers: &[PathBuf], garder: Option<&Path>, jobs: Option<usize>) -> Result<()> {
    let echecs = larp_gpu::shader_cache::store_failures();
    let debut = Instant::now();
    let cfg = larp_core::Config::load()?;
    larp_hle::settings::prepare_screen_effects(&settings_path(&cfg, &[]));
    d3d12x::use_shader_cache(cfg.cache_subdir("shaders")?);
    d3d12x::shader_replace::open().map_err(anyhow::Error::msg)?;
    d3d12x::prepare_host_for_cache().map_err(anyhow::Error::msg)?;
    let mut preparation = Preparation::lire();
    dire(format!("HNH-PREPARER lecture programmes={} a_trouver={}", preparation.decrits(), preparation.a_trouver()));
    chercher(fichiers, &mut preparation);
    let manquent = preparation.a_trouver();
    if let Some(dossier) = garder
        && let Err(e) = preparation.ranger(dossier)
    {
        dire(format!("HNH-PREPARER programmes trouvés, pas rangés : {e}"));
    }
    let lecture = debut.elapsed();
    let fils = fils(jobs, std::thread::available_parallelism().map_or(4, |n| n.get()));
    let fin = preparation.fabriquer(fils, &|faits, total| dire(format!("PROGRESS {faits}/{total}")));
    let (deja, traduits) = d3d12x::shader_cache_stats();
    dire(format!(
        "HNH-PREPARER fin prets={} refuses={} introuvables={} programmes_absents={manquent} deja_traduits={deja} \
         traduits={traduits} fils={fils} lecture_ms={} ms={}",
        fin.prets,
        fin.refuses,
        fin.introuvables,
        lecture.as_millis(),
        debut.elapsed().as_millis(),
    ));
    check_cache_writes(larp_gpu::shader_cache::store_failures().saturating_sub(echecs))
}

#[cfg(test)]
mod essais {
    use super::*;

    /// La commande entière, comme le launcher la lance : mêmes variables, un dossier de cache à elle.
    /// `HNH_PREPARER_JEU=<shaders.rpf>;<exe>`, `HNH_PREPARER_GARDER=<dossier pipelines>`, avec `LARP_CACHE_DIR`,
    /// `LARP_DATA_DIR`, `LARP_HNH_DESSINS_CONNUS` et `LARP_SHADER_REPLACE`.
    #[test]
    #[ignore = "HNH : seul, sur la vraie carte, PC au repos ; demande HNH_PREPARER_JEU"]
    fn sur_la_vraie_carte() {
        let jeu = std::env::var("HNH_PREPARER_JEU").expect("HNH_PREPARER_JEU");
        assert!(std::env::var_os("LARP_CACHE_DIR").is_some() && std::env::var_os("LARP_DATA_DIR").is_some());
        let fichiers: Vec<PathBuf> = jeu.split(';').map(PathBuf::from).collect();
        let garder = std::env::var_os("HNH_PREPARER_GARDER").map(PathBuf::from);
        hnh_preparer(&fichiers, garder.as_deref(), None).unwrap();
    }

    #[test]
    fn trois_coeurs_sur_quatre_et_jamais_moins_de_deux() {
        assert_eq!([1, 4, 12, 16, 32, 64].map(|n| fils(None, n)), [2, 3, 9, 12, 16, 16]);
        assert_eq!([0, 1, 6, 99].map(|n| fils(Some(n), 16)), [2, 2, 6, 24]);
    }
}
