//! HNH, pour les essais sur la vraie carte : un tampon que la carte possède (`crate::wcheap`), et les gestes du jeu dessus.

use super::{Registered, hnh_instances, insert, let_go_taken, taken_written};
use crate::regions;

/// Le jeu crée un tampon de `octets` octets à `at`, sans données.
pub(crate) fn creer(at: u64, octets: usize) {
    assert!(regions::take(at as usize, octets));
    insert(at as usize, at, octets as u64, Registered::Taken(false));
}

/// Il l'ouvre, y écrit, le referme.
pub(crate) fn remplir(at: u64, octets: usize, ecrire: impl FnOnce()) {
    hnh_instances::avant_d_ecrire(at as usize, octets);
    ecrire();
    assert!(taken_written(at).is_some());
}

/// Il le rend.
pub(crate) fn rendre(at: u64) {
    assert!(regions::untake(at as usize));
    assert!(let_go_taken(at));
}
