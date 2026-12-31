//! HNH, 31 déc. 2026 : ce que les joueurs appellent un artefact, compté sorte par sorte (`LARP_HNH_ARTEFACTS=1`,
//! coupé d'office).
//!
//! « Il y a des artefacts parfois » ne dit pas lesquels. Une ligne `hnh_image1170` au plus toutes les dix secondes, seulement s'il
//! s'est passé quelque chose ; chaque nombre vaut pour ces dix secondes-là, et l'heure de la ligne dit quand. Rien ici ne change
//! l'image. Aucun nom, aucun lieu.
//!
//! - `coupures` : images où le jeu a demandé au DLSS d'oublier les précédentes (la caméra saute) ;
//! - `sans_debruiteur` : images agrandies sans Ray Reconstruction alors qu'il était demandé : du grain, une image ;
//! - `gardes` : coupures où il a pu garder ses guides (`LARP_HNH_COUPURE`, `rr/gbuffer.rs`) : autant d'images sans grain en plus ;
//! - `sautes` : dessins laissés de côté : un objet, ou un morceau, manque à une image ;
//! - `prog_tard` : ceux dont le programme n'était pas prêt (presque toujours la même cause que `sautes`) ;
//! - `indirects` : lots de dessins d'un genre que la couche ne sait pas faire ;
//! - `vues_nulles` : tampons que la carte aurait refusés, laissés vides ;
//! - `pauses_ia`, `retours_ia` : la génération d'images s'arrête, puis reprend quand la fenêtre revient devant ;
//! - `vides_pire`, `floues_pire` : au pire moment, les textures demandées dont rien n'est arrivé, et celles arrivées en partie.

use std::fmt::Write as _;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// La place de chaque compte dans [`NOMS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sorte {
    Coupure = 0,
    SansDebruiteur = 1,
    Garde = 2,
    Saute = 3,
    ProgrammeTard = 4,
    Indirect = 5,
    PauseIa = 7,
    RetourIa = 8,
}

const VUES: usize = 6;
const VIDES: usize = 9;
const FLOUES: usize = 10;
const NOMS: [&str; 11] = [
    "coupures",
    "sans_debruiteur",
    "gardes",
    "sautes",
    "prog_tard",
    "indirects",
    "vues_nulles",
    "pauses_ia",
    "retours_ia",
    "vides_pire",
    "floues_pire",
];
const COMBIEN: usize = NOMS.len();
/// Une ligne au plus à ce rythme.
const RYTHME: Duration = Duration::from_secs(10);

static COMPTES: [AtomicU64; COMBIEN] = [const { AtomicU64::new(0) }; COMBIEN];

fn actif() -> bool {
    static ACTIF: OnceLock<bool> = OnceLock::new();
    *ACTIF.get_or_init(|| demande(std::env::var("LARP_HNH_ARTEFACTS").ok().as_deref()))
}

fn demande(valeur: Option<&str>) -> bool {
    valeur.is_some_and(|v| matches!(v.trim(), "1" | "on" | "true"))
}

/// Une fois de plus, depuis n'importe quel fil. Jamais sur le chemin d'une image sans défaut.
pub(crate) fn compter(sorte: Sorte) {
    if actif() {
        COMPTES[sorte as usize].fetch_add(1, Relaxed);
    }
}

/// Un relevé des textures (`mips/hnh_suivi.rs`) : seul le pire des dix secondes est gardé.
pub(crate) fn textures(vides: u32, floues: u32) {
    if actif() {
        COMPTES[VIDES].fetch_max(u64::from(vides), Relaxed);
        COMPTES[FLOUES].fetch_max(u64::from(floues), Relaxed);
    }
}

/// Au rythme des autres lignes du moteur, sur le fil qui présente.
pub(crate) fn ligne() {
    // Quand la dernière ligne a été tentée, et combien de vues avaient été refusées alors (ce compte-là ne repart jamais).
    static DERNIERE: Mutex<Option<(Instant, u64)>> = Mutex::new(None);
    if !actif() {
        return;
    }
    let mut derniere = DERNIERE.lock().unwrap_or_else(|e| e.into_inner());
    let vues = crate::descriptor::host::REFUSED_VIEWS.load(Relaxed);
    let avant = match *derniere {
        Some((quand, _)) if quand.elapsed() < RYTHME => return,
        Some((_, vues)) => vues,
        None => 0,
    };
    *derniere = Some((Instant::now(), vues));
    let mut nombres = COMPTES.each_ref().map(|c| c.swap(0, Relaxed));
    nombres[VUES] = vues.saturating_sub(avant);
    if let Some(texte) = texte(&nombres) {
        tracing::info!("hnh_image1170{texte}");
    }
}

/// Tous les comptes, ou rien s'ils sont tous à zéro.
fn texte(nombres: &[u64; COMBIEN]) -> Option<String> {
    if nombres.iter().all(|&n| n == 0) {
        return None;
    }
    let mut texte = String::new();
    for (nom, n) in NOMS.iter().zip(nombres) {
        let _ = write!(texte, " {nom}={n}");
    }
    Some(texte)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_compte_a_sa_place_et_son_nom() {
        for (sorte, nom) in [
            (Sorte::Coupure, "coupures"),
            (Sorte::SansDebruiteur, "sans_debruiteur"),
            (Sorte::Garde, "gardes"),
            (Sorte::Saute, "sautes"),
            (Sorte::ProgrammeTard, "prog_tard"),
            (Sorte::Indirect, "indirects"),
            (Sorte::PauseIa, "pauses_ia"),
            (Sorte::RetourIa, "retours_ia"),
        ] {
            assert_eq!(NOMS[sorte as usize], nom);
        }
        assert_eq!([NOMS[VUES], NOMS[VIDES], NOMS[FLOUES]], ["vues_nulles", "vides_pire", "floues_pire"]);
    }

    #[test]
    fn coupe_d_office() {
        assert!(![None, Some(""), Some("0"), Some("off")].into_iter().any(demande));
        assert!([Some("1"), Some(" on "), Some("true")].into_iter().all(demande));
    }

    #[test]
    fn rien_a_dire_ne_fait_pas_de_ligne_et_le_reste_se_lit() {
        assert_eq!(texte(&[0; COMBIEN]), None);
        let mut nombres = [0; COMBIEN];
        nombres[Sorte::SansDebruiteur as usize] = 45;
        nombres[VIDES] = 1144;
        let ligne = texte(&nombres).unwrap();
        assert_eq!(
            ligne,
            " coupures=0 sans_debruiteur=45 gardes=0 sautes=0 prog_tard=0 indirects=0 vues_nulles=0 pauses_ia=0 retours_ia=0 \
             vides_pire=1144 floues_pire=0"
        );
        // Le bilan jette une cle qui contient un de ces mots : ils pourraient dire ou, ou qui.
        for mot in NOMS.iter().flat_map(|nom| nom.split('_')) {
            assert!(!["x", "y", "z", "pos", "lieu", "coord", "code", "id", "ip", "adresse", "port", "joueur", "modele", "nom", "pid"].contains(&mot));
        }
    }
}
