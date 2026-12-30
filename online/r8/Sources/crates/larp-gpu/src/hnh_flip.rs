//! HNH, 28 déc. 2026 : la chaîne d'images à la taille de l'écran, aussi quand le DLSS génère
//! (`LARP_HNH_FLIP_GENERATION=1`, avec `LARP_HNH_FLIP=1` ; coupé par défaut).
//!
//! `LARP_HNH_FLIP` réduit lui-même une image plus grande que l'écran (du 2K sur un écran 1080p) : la
//! chaîne a la taille de l'écran et y va tout droit. Il y renonçait dès que la génération du DLSS était
//! demandée : la chaîne reprenait la taille de l'image, Windows la réduisait, et les images générées
//! étaient calculées en 2K pour être vues en 1080p.
//!
//! Ici, elle garde la taille de l'écran. L'image est réduite une seule fois, par le même filtre, dans la
//! liste qui donne ses entrées au kit de NVIDIA : il la reçoit ainsi sans l'interface, et la même est
//! copiée dans la chaîne, où l'interface se pose dessus. Intel et Frame Warp gardent la taille de l'image.
//!
//! Si le kit refuse cette taille ou ne montre plus d'images générées, c'est coupé pour la partie, et la
//! chaîne reprend la taille de l'image à la présentation suivante.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

/// Les images de suite que le kit peut refuser.
const REFUS: u32 = 120;
/// Celles qu'il peut montrer seules, sans rien dire : une demi-minute au moins, car la couche le
/// relance d'abord elle-même.
const SEULES: u32 = 1_800;

static COUPEE: AtomicBool = AtomicBool::new(false);

/// La chaîne garde la taille de l'écran quand le DLSS génère (demandé ici, ou par [`crate::hnh_ecran`]).
pub(crate) fn sert() -> bool {
    (demandee() || crate::hnh_ecran::voulu()) && !COUPEE.load(Relaxed)
}

fn demandee() -> bool {
    static DEMANDEE: OnceLock<bool> = OnceLock::new();
    *DEMANDEE.get_or_init(|| {
        let demandee = std::env::var("LARP_HNH_FLIP_GENERATION")
            .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"));
        if demandee {
            tracing::info!(
                "flip avec la génération (HNH, LARP_HNH_FLIP_GENERATION) : une image plus grande que l'écran est réduite \
                 avant que le DLSS n'en génère, la chaîne d'images a la taille de l'écran (il faut aussi LARP_HNH_FLIP=1)"
            );
        }
        demandee
    })
}

/// Combien d'images de suite le kit a refusées, et montrées seules.
struct Garde {
    refus: u32,
    seules: u32,
}

impl Garde {
    /// Ce que le kit dit d'une image (son état, les images montrées, le plus qu'il sait générer) ; `suivie` :
    /// la réponse porte sur deux images qui se suivent, la fenêtre devant. Pourquoi couper, s'il le faut.
    fn voir(&mut self, suivie: bool, etat: Option<(u32, u32, u32)>) -> Option<&'static str> {
        let (statut, montrees, _) = etat.filter(|_| suivie)?;
        self.refus = if statut == 0 { 0 } else { self.refus + 1 };
        self.seules = if montrees >= 2 { 0 } else { self.seules + 1 };
        if self.refus >= REFUS {
            Some("le kit de NVIDIA la refuse")
        } else if self.seules >= SEULES {
            Some("le kit de NVIDIA ne montre plus d'images générées")
        } else {
            None
        }
    }
}

/// Une image réduite vient d'être donnée au kit : sa réponse ([`Garde::voir`]).
pub(crate) fn vue(suivie: bool, etat: Option<(u32, u32, u32)>) {
    static GARDE: Mutex<Garde> = Mutex::new(Garde { refus: 0, seules: 0 });
    if !sert() {
        return;
    }
    let couper = GARDE.lock().unwrap_or_else(|e| e.into_inner()).voir(suivie, etat);
    if let Some(pourquoi) = couper {
        COUPEE.store(true, Relaxed);
        tracing::warn!(
            etat = ?etat,
            "flip avec la génération (HNH) : {pourquoi} ; coupé pour le reste de la partie, la chaîne d'images reprend \
             la taille de l'image"
        );
        crate::hnh_ecran::coupee(pourquoi);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coupee_par_defaut() {
        if std::env::var_os("LARP_HNH_FLIP_GENERATION").is_none() {
            assert!(!sert());
        }
    }

    /// Un refus passager ou une longue pause ne coupe rien ; un refus qui dure, si.
    #[test]
    fn seul_un_refus_qui_dure_coupe() {
        let mut garde = Garde { refus: 0, seules: 0 };
        for _ in 0..3 {
            for _ in 1..REFUS {
                assert_eq!(garde.voir(true, Some((1, 1, 3))), None);
            }
            assert_eq!(garde.voir(true, Some((0, 2, 3))), None);
        }
        // Pas de réponse, une coupure de caméra ou la fenêtre derrière : rien n'est compté.
        for _ in 0..2 * SEULES {
            assert_eq!(garde.voir(false, Some((1, 1, 3))), None);
            assert_eq!(garde.voir(true, None), None);
        }
        let refusee = (1..=REFUS).find(|_| garde.voir(true, Some((1, 1, 3))).is_some());
        assert_eq!(refusee, Some(REFUS));
        let mut garde = Garde { refus: 0, seules: 0 };
        let seule = (1..=SEULES).find(|_| garde.voir(true, Some((0, 1, 3))).is_some());
        assert_eq!(seule, Some(SEULES));
    }
}
