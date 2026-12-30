//! HNH, 28 déc. 2026 : les blocs neufs de la réserve de lecture ([`super::Memory`]), pris sans être remis à zéro
//! (`LARP_HNH_LECTURES_NUES=1`, coupé par défaut), et ce qu'ils coûtent.
//!
//! La remise à zéro se fait sur le fil du jeu qui demande la lecture, et sur toute la taille de la classe : 27 ms d'affilée
//! dans une image de 83 ms (partie du 27 déc. à 23h31). Elle ne sert à rien : un bloc qui ressert n'y passe pas non plus, car
//! la file de lecture écrit chaque octet d'une demande (`larp_hle`, `into_destination`), et un tampon n'est lu qu'une fois
//! tout arrivé.

use std::alloc::{Layout, alloc, alloc_zeroed, handle_alloc_error};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

/// Depuis la dernière ligne du journal : les blocs neufs, leurs octets, le temps de les prendre, et le plus long.
static NEUFS: AtomicU64 = AtomicU64::new(0);
static OCTETS: AtomicU64 = AtomicU64::new(0);
static NS: AtomicU64 = AtomicU64::new(0);
static PIRE: AtomicU64 = AtomicU64::new(0);

fn nues() -> bool {
    static OUI: OnceLock<bool> = OnceLock::new();
    *OUI.get_or_init(|| std::env::var("LARP_HNH_LECTURES_NUES").is_ok_and(|v| v.trim() == "1"))
}

/// Un bloc neuf pour une lecture, à rendre par `dealloc` avec la même `forme`.
pub(super) fn neuf(forme: Layout) -> *mut u8 {
    assert_ne!(forme.size(), 0);
    let debut = Instant::now();
    // SAFETY: une forme qui n'est pas vide.
    let ici = unsafe { if nues() || cfg!(test) { alloc(forme) } else { alloc_zeroed(forme) } };
    if ici.is_null() {
        handle_alloc_error(forme);
    }
    // Dans les essais, toujours sale : personne ne doit compter sur des zéros.
    #[cfg(test)]
    // SAFETY: le bloc qu'on vient de recevoir, de cette taille.
    unsafe {
        ici.write_bytes(0xA5, forme.size());
    }
    let ns = debut.elapsed().as_nanos() as u64;
    NEUFS.fetch_add(1, Relaxed);
    OCTETS.fetch_add(forme.size() as u64, Relaxed);
    NS.fetch_add(ns, Relaxed);
    PIRE.fetch_max(ns, Relaxed);
    ici
}

/// La ligne du journal, depuis la dernière.
pub(crate) fn ligne() {
    let [neufs, octets, ns, pire] = [&NEUFS, &OCTETS, &NS, &PIRE].map(|c| c.swap(0, Relaxed));
    if let Some(texte) = texte(nues(), neufs, octets, ns, pire) {
        tracing::info!("{texte}");
    }
}

fn texte(nues: bool, neufs: u64, octets: u64, ns: u64, pire: u64) -> Option<String> {
    (neufs != 0).then(|| {
        format!(
            "tampons de lecture neufs (HNH, lectures, {}) : {neufs}, {:.1} Mio, {:.2} ms en tout sur les fils qui demandent, {:.2} \
             ms le plus long",
            if nues { "sans remise à zéro" } else { "remis à zéro" },
            octets as f64 / f64::from(1 << 20),
            ns as f64 / 1e6,
            pire as f64 / 1e6,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::super::{MEMORY_ALIGN, Memory};
    use super::*;

    /// Un bloc neuf est entier, bien placé, et se rend comme les autres.
    #[test]
    fn un_bloc_neuf_est_a_ecrire_en_entier() {
        for taille in [4096, 3 << 20] {
            let forme = Layout::from_size_align(taille, MEMORY_ALIGN).expect("une forme");
            let ici = neuf(forme);
            assert_eq!(ici as usize % MEMORY_ALIGN, 0);
            // SAFETY: le bloc est à cet essai, qui l'écrit d'un bout à l'autre et le rend.
            unsafe {
                ici.write_bytes(1, taille);
                assert_eq!((*ici, *ici.add(taille - 1)), (1, 1));
                std::alloc::dealloc(ici, forme);
            }
        }
    }

    /// Un tampon qui n'est pas de la réserve reste remis à zéro : ceux qui le demandent ainsi y comptent.
    #[test]
    fn le_tampon_a_part_reste_a_zero() {
        let memoire = Memory::zeroed(100_000);
        // SAFETY: personne d'autre n'a ce tampon.
        assert!(unsafe { memoire.bytes() }.iter().all(|&o| o == 0));
    }

    /// Les octets vivants montent avec un tampon et redescendent avec lui (les autres essais en ont aussi, bien plus petits).
    #[test]
    fn les_octets_vivants_se_comptent() {
        const GROS: usize = 192 << 20;
        let memoire = Memory::zeroed(GROS);
        assert!(super::super::lectures_vivantes() >= GROS as u64);
        drop(memoire);
        assert!(super::super::lectures_vivantes() < GROS as u64);
        let lue = Memory::for_read(5000);
        assert!(super::super::lectures_vivantes() >= lue.cap as u64);
    }

    #[test]
    fn la_ligne_dit_le_temps_et_le_plus_long() {
        assert_eq!(texte(true, 0, 0, 0, 0), None);
        let t = texte(false, 3, 6 << 20, 28_500_000, 26_800_000).expect("une ligne");
        assert!(t.contains("remis à zéro) : 3, 6.0 Mio, 28.50 ms") && t.contains("26.80 ms le plus long"), "{t}");
        assert!(texte(true, 1, 0, 0, 0).expect("une ligne").contains("sans remise à zéro"));
    }
}
