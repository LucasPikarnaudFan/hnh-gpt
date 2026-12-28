//! HNH : la reserve de textures remplit la place libre de la carte
//! (`LARP_HNH_MIPS_PLACE=1`, coupe par defaut).
//!
//! La regle d'avant (`crate::cardmem::adaptatif`) la ramene a 256 Mio des que
//! la carte passe 10 Gio, meme quand le systeme en accorde 15. Relu dans les
//! parties du 20 decembre 2026, a demande comparable : environ 12 points de
//! textures retrouvees en plus par doublement de la reserve (un lien observe,
//! pas une preuve). Une texture retrouvee ne demande ni lecture, ni
//! conversion, ni copie.
//!
//! La reserve reste la premiere chose rendue : la coupe de `Store::trim` sous
//! la pression de la carte est inchangee, et la limite n'est jamais plus basse
//! que celle de la regle d'avant. `LARP_KEPT_MIPS_MB` passe avant tout.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

const M: u64 = 1 << 20;
/// Jamais plus : au-dela, rien n'a ete mesure.
const PLUS: u64 = 2048 * M;
/// Laisse libre sous le plafond des copies du jeu sur la carte
/// (`crate::cardmem::placement_cap`) : passe ce plafond, elles iraient dans la
/// memoire du PC, que la carte lit a travers le bus.
const MARGE: u64 = 768 * M;
/// Par image, comme la regle d'avant.
const MONTE: u64 = 4 * M;
const DESCEND: u64 = 8 * M;

pub(super) fn active() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("LARP_HNH_MIPS_PLACE").as_deref() == Ok("1");
        if on {
            tracing::info!("hnh mips: the kept textures fill the room left on the card (LARP_HNH_MIPS_PLACE=1)");
        }
        on
    })
}

/// Ce que la reserve peut tenir : le plafond moins tout ce qui n'est pas elle.
/// `libre` est l'espace libre des tas et les textures deja en partance. Un tas
/// ne rend sa memoire que vide : compter `utilise` tel quel ferait fondre la
/// reserve jusqu'au plancher a chaque retrait.
pub(super) fn place(plafond: u64, utilise: u64, libre: u64, gardees: u64) -> u64 {
    let reste = utilise.saturating_sub(libre).saturating_sub(gardees);
    plafond.saturating_sub(MARGE).saturating_sub(reste).min(PLUS)
}

#[derive(Default)]
pub(super) struct Place {
    derniere: Option<u64>,
}

impl Place {
    /// La limite de cette image, par petits pas, jamais sous `plancher` (la
    /// regle d'avant).
    pub(super) fn limite(&mut self, plancher: u64, place: u64) -> u64 {
        let voulue = place.max(plancher);
        let avant = self.derniere.unwrap_or(plancher).max(plancher);
        let limite = voulue.clamp(avant.saturating_sub(DESCEND), avant.saturating_add(MONTE));
        self.derniere = Some(limite);
        limite
    }

    pub(super) fn oublier(&mut self) {
        self.derniere = None;
    }
}

/// Ce que la reserve tient au-dela de la regle d'avant (0 si coupe). Rendu
/// sur demande : une copie facultative du jeu ne doit pas etre refusee a cause
/// de lui (`crate::cardmem::place_with_limit`).
static EN_PLUS: AtomicU64 = AtomicU64::new(0);

pub(super) fn noter(gardees: u64, plancher: u64) {
    EN_PLUS.store(gardees.saturating_sub(plancher), Relaxed);
}

pub(crate) fn en_plus() -> u64 {
    EN_PLUS.load(Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le plafond de cette carte : quatre cinquiemes de 15 209 Mio.
    const PLAFOND: u64 = 12_167 * M;

    #[test]
    fn la_place_ne_depend_ni_de_la_reserve_ni_de_l_espace_libre() {
        let base = 9_900 * M;
        let attendue = PLAFOND - MARGE - base;
        for gardees in [0, 256 * M, 1_400 * M] {
            for libre in [0, 90 * M, 700 * M] {
                assert_eq!(place(PLAFOND, base + gardees + libre, libre, gardees), attendue);
            }
        }
        // Rien a donner au-dessus du plafond, et jamais plus que la borne.
        assert_eq!(place(PLAFOND, 12_500 * M, 0, 0), 0);
        assert_eq!(place(PLAFOND, 0, 0, 0), PLUS);
        assert_eq!(place(0, u64::MAX, 0, 0), 0);
        assert_eq!(place(PLAFOND, 100 * M, 200 * M, 300 * M), PLUS);
    }

    #[test]
    fn la_limite_suit_par_petits_pas_et_jamais_sous_la_regle_d_avant() {
        let mut p = Place::default();
        // Au depart, elle part de la regle d'avant.
        assert_eq!(p.limite(256 * M, 1_500 * M), 260 * M);
        for _ in 0..400 {
            p.limite(256 * M, 1_500 * M);
        }
        assert_eq!(p.limite(256 * M, 1_500 * M), 1_500 * M);
        assert_eq!(p.limite(256 * M, 0), 1_492 * M);
        for _ in 0..400 {
            assert!(p.limite(256 * M, 0) >= 256 * M);
        }
        assert_eq!(p.limite(256 * M, 0), 256 * M);
        // La regle d'avant remonte d'un coup : elle est suivie d'un coup.
        assert!(p.limite(768 * M, 0) >= 768 * M);
        p.oublier();
        assert_eq!(p.limite(128 * M, 0), 128 * M);
    }

    /// Le jeu prend 800 Mio de plus et les tas ne rendent rien : la reserve
    /// cede juste ce qu'il faut, elle ne fond pas jusqu'au plancher.
    #[test]
    fn le_jeu_prend_de_la_place_et_la_reserve_ne_fond_pas() {
        let (mut p, mut base, mut gardees) = (Place::default(), 9_900 * M, 0u64);
        let mut tas = 0u64;
        let mut plus_haut = 0;
        for image in 0..4_000u64 {
            if (1_500..1_900).contains(&image) {
                base += 2 * M;
            }
            let libre = tas - gardees;
            let limite = p.limite(256 * M, place(PLAFOND, base + tas, libre, gardees));
            // La reserve se remplit tant qu'elle peut, et se coupe a la limite.
            gardees = (gardees + 3 * M).min(limite);
            tas = tas.max(gardees);
            plus_haut = plus_haut.max(base + tas);
        }
        assert_eq!(gardees, PLAFOND - MARGE - 10_700 * M);
        assert!(gardees > 600 * M);
        // Les tas gardent leur memoire : le total reste sous le but de la carte.
        assert!(plus_haut <= 12_300 * M, "{} Mio", plus_haut / M);
    }
}
