//! HNH, 28 déc. 2026 : deux lignes de 64 Kio avant la copie, pour qu'une vue de 12 octets par élément ait toujours sa grille.
//!
//! Sur la carte, une vue de tampon commence un nombre entier d'éléments après le début de son tampon ; sur la console,
//! n'importe où. Un autre tampon posé 64 Kio plus loin dans le même tas décale la grille de 4 octets
//! ([`super::Shadow::on_element`]) : trois lignes donnent les trois grilles. Mais la copie commençait au premier octet de son
//! tas : pour une vue de ses 128 premiers Kio il n'y avait pas toujours de ligne avant, et la vue restait vide. Le jeu lit là
//! les boîtes des personnages et des véhicules pour leurs ombres (`CS_ShadowTileClassify`) : une image sans elles.
//!
//! La copie commence donc deux lignes plus loin dans son tas. `LARP_HNH_LIGNES_AVANT=0` la remet au début.

use std::sync::LazyLock;

const LIGNE: u64 = 1 << 16;

/// Les octets du tas avant la copie.
pub(super) fn avant() -> u64 {
    static AVANT: LazyLock<u64> =
        LazyLock::new(|| if std::env::var("LARP_HNH_LIGNES_AVANT").is_ok_and(|v| v.trim() == "0") { 0 } else { 2 * LIGNE });
    *AVANT
}

/// Où poser dans le tas le tampon qui met l'octet `ici` du tas sur un de ses éléments : le premier qui convienne, le même pour
/// beaucoup de vues.
pub(super) fn debut(ici: u64, element: u64) -> Option<u64> {
    (0..element).map(|k| k * LIGNE).find(|&de| de <= ici && (ici - de).is_multiple_of(element))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les trois vues laissées vides dans les parties des 27 et 28 déc. 2026, puis toutes les places possibles.
    #[test]
    fn toute_vue_de_douze_octets_a_sa_grille() {
        assert_eq!(avant(), 2 * LIGNE);
        for offset in [52_784, 103_712, 106_112] {
            assert_eq!(debut(offset, 12), None, "vide, la copie au début de son tas");
            assert!(debut(avant() + offset, 12).is_some());
        }
        for offset in (0..4u64 << 20).step_by(4) {
            let ici = avant() + offset;
            let de = debut(ici, 12).unwrap();
            assert!(de.is_multiple_of(LIGNE) && de <= avant() && (ici - de).is_multiple_of(12), "{offset}");
            // La copie elle-même quand la vue est déjà sur sa grille.
            assert_eq!(de == avant(), offset.is_multiple_of(12), "{offset}");
        }
    }

    /// 64 Kio font un nombre entier d'éléments de 8 ou de 16 octets : aucune ligne n'y change rien.
    #[test]
    fn une_vue_de_seize_octets_n_en_a_pas() {
        assert_eq!(debut(avant() + 8, 16), None);
        assert_eq!(debut(avant() + 4, 8), None);
        assert_eq!(debut(avant() + 32, 16), Some(0));
    }
}
