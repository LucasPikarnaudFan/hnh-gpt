//! HNH : ce que Ray Reconstruction reçoit de faux ou d'approché, remis d'aplomb (`LARP_HNH_RR_ENTREES=1`, coupé par défaut).
//!
//! Relecture du 29 déc. 2026, une entrée après l'autre (`missions/rendus/r7-nettete.md`). Justes, et à la taille du rendu : couleur,
//! profondeur, vecteurs, tremblement, albédos, normales, rugosité. Trois ne le sont pas :
//!
//! - `masque` : la couche fabrique un masque « ici, crois l'image présente » d'après la lumière (`rr/convert.rs` : dès que la clarté
//!   dépasse 4, jusqu'à 0,85). Le jeu ne le demande pas et le guide de NVIDIA n'en parle pas. Les points les plus clairs, donc les
//!   reflets qui scintillent sur un sol mouillé, y perdent les images d'avant qui les lissent. Avec le réglage, il n'est plus fait ;
//!   celui du jeu (`LARP_HNH_MASQUE_DECOUVERT`) garde sa place ;
//! - `distance` : quand le mouvement des reflets manque pour une image (`hnh_mouvement`), la couche donnait à la place la « distance
//!   des reflets » du mot 56, qui est la profondeur (voir `hnh_guides`). Mieux vaut rien, que le kit accepte, qu'un nombre faux ;
//! - `projection` : elle était refaite avec le rapport de l'image rendue (1968 x 1104), donc 0,27 % plus large que celle du jeu.
//!
//! `LARP_HNH_RR_ENTREES=masque` (ou `masque,distance`) n'en change que certaines, pour comparer. Avec `LARP_HNH_REFLETS_MOUVEMENT`, une
//! ligne par minute dit combien d'images ont eu le mouvement de leurs reflets, et pourquoi les autres ne l'ont pas eu.

use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use super::View;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Choix {
    masque: bool,
    distance: bool,
    projection: bool,
}

fn lu(valeur: &str) -> Choix {
    let valeur = valeur.trim().to_ascii_lowercase();
    let tout = matches!(valeur.as_str(), "1" | "on" | "true");
    let a = |nom: &str| tout || valeur.split(',').any(|v| v.trim() == nom);
    Choix { masque: a("masque"), distance: a("distance"), projection: a("projection") }
}

fn choix() -> Choix {
    static CHOIX: OnceLock<Choix> = OnceLock::new();
    *CHOIX.get_or_init(|| {
        let choix = lu(&std::env::var("LARP_HNH_RR_ENTREES").unwrap_or_default());
        if choix != Choix::default() {
            tracing::info!(?choix, "Ray Reconstruction (HNH, LARP_HNH_RR_ENTREES) : entrees remises d'aplomb");
        }
        choix
    })
}

/// Pas de masque fabriqué d'après la lumière.
pub(super) fn sans_lumiere() -> bool {
    choix().masque
}

/// Pas de profondeur à la place de la distance des reflets ; la vraie distance (`LARP_HNH_REFLETS_DISTANCE`) passe toujours.
pub(super) fn sans_fausse_distance() -> bool {
    choix().distance && !super::hnh_guides::reflets()
}

/// La projection avec l'ouverture dont le jeu se sert, quand elle ressemble à celle refaite d'après son angle.
pub(crate) fn projection(refaite: [[f32; 4]; 4], vue: Option<&View>) -> [[f32; 4]; 4] {
    match vue {
        Some(vue) if choix().projection => ouverte(refaite, vue.scale),
        _ => refaite,
    }
}

fn ouverte(mut m: [[f32; 4]; 4], ouverture: [f32; 2]) -> [[f32; 4]; 4] {
    if (0..2).all(|i| (ouverture[i] / m[i][i] - 1.0).abs() < 0.05) {
        (m[0][0], m[1][1]) = (ouverture[0], ouverture[1]);
    }
    m
}

#[derive(Default)]
struct Comptes {
    depuis: Option<Instant>,
    donnes: u32,
    refus: Vec<(&'static str, u32)>,
}

impl Comptes {
    /// Une image de plus ; la phrase à dire, et tout repart de zéro, quand la minute est finie.
    fn de_plus(&mut self, refus: Option<&'static str>, maintenant: Instant) -> Option<String> {
        match refus {
            None => self.donnes += 1,
            Some(p) => match self.refus.iter_mut().find(|(deja, _)| *deja == p) {
                Some((_, n)) => *n += 1,
                None => self.refus.push((p, 1)),
            },
        }
        let depuis = *self.depuis.get_or_insert(maintenant);
        (maintenant.duration_since(depuis) >= super::hnh_copie::UNE_MINUTE).then(|| {
            let Comptes { donnes, refus, .. } = std::mem::take(self);
            let images = donnes + refus.iter().map(|(_, n)| n).sum::<u32>();
            let raisons: Vec<String> = refus.iter().map(|(p, n)| format!("{n} fois {p}")).collect();
            let suite = if raisons.is_empty() { "jamais refuses".to_owned() } else { raisons.join(", ") };
            let sur_3600 = u64::from(donnes) * 3600 / u64::from(images.max(1));
            format!("donnes pour {donnes} images sur {images} (soit {sur_3600} sur 3600) ; {suite}")
        })
    }
}

/// Une image a eu (`None`) ou n'a pas eu le mouvement de ses reflets, et pourquoi. Appelé seulement avec `LARP_HNH_REFLETS_MOUVEMENT`.
pub(super) fn compter(refus: Option<&'static str>) {
    static COMPTES: Mutex<Comptes> = Mutex::new(Comptes { depuis: None, donnes: 0, refus: Vec::new() });
    let dire = COMPTES.lock().unwrap_or_else(|e| e.into_inner()).de_plus(refus, Instant::now());
    if let Some(phrase) = dire {
        tracing::info!("Ray Reconstruction (HNH) : vecteurs des reflets {phrase}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_reglage_se_lit_en_entier_ou_par_parties() {
        let rien = Choix::default();
        for v in ["", "0", "off", "autre", "masques"] {
            assert_eq!(lu(v), rien, "{v}");
        }
        for v in ["1", " ON ", "true"] {
            assert_eq!(lu(v), Choix { masque: true, distance: true, projection: true }, "{v}");
        }
        assert_eq!(lu("Masque"), Choix { masque: true, ..rien });
        assert_eq!(lu("distance, projection"), Choix { distance: true, projection: true, ..rien });
        // Sans lui, rien ne change.
        assert!(!sans_lumiere() && !sans_fausse_distance());
    }

    #[test]
    fn la_projection_prend_l_ouverture_du_jeu() {
        // Celle de sa partie : 1968 x 1104 à la place de 16/9.
        let refaite = [[1.262_1, 0.0, 0.0, 0.0], [0.0, 2.25, 0.0, 0.0], [0.0, 0.0, 0.1, -1.0], [0.0, 0.0, 0.2, 0.0]];
        let juste = ouverte(refaite, [1.265_625_1, 2.25]);
        assert_eq!([juste[0][0], juste[1][1]], [1.265_625_1, 2.25]);
        assert_eq!([juste[2], juste[3]], [refaite[2], refaite[3]]);
        // Une autre caméra (un rétroviseur, une carte) ou un nombre cassé : celle d'avant, entière.
        for autre in [[2.0, 2.25], [1.265, 1.0], [f32::NAN, 2.25], [0.0, 0.0]] {
            assert_eq!(ouverte(refaite, autre), refaite, "{autre:?}");
        }
        assert_eq!(projection(refaite, None), refaite);
    }

    #[test]
    fn le_compte_dit_combien_et_pourquoi() {
        // 38 images par seconde : c'est la minute qui compte, pas un nombre d'images.
        let (mut c, debut) = (Comptes::default(), Instant::now());
        let a = |image: u32| debut + super::super::hnh_copie::UNE_MINUTE * image / 2280;
        for i in 0..2280 {
            assert_eq!(c.de_plus((i % 100 == 0).then_some("camera inconnue"), a(i)), None);
        }
        let phrase = c.de_plus(Some("reflets absents"), a(2280)).unwrap();
        assert_eq!(phrase, "donnes pour 2257 images sur 2281 (soit 3562 sur 3600) ; 23 fois camera inconnue, 1 fois reflets absents");
        // Tout repart de zéro, à l'image d'après.
        for i in 0..2280 {
            assert_eq!(c.de_plus(None, a(3000 + i)), None);
        }
        assert_eq!(c.de_plus(None, a(3000 + 2280)).unwrap(), "donnes pour 2281 images sur 2281 (soit 3600 sur 3600) ; jamais refuses");
    }
}
