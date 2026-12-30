//! HNH, 29 déc. 2026, `LARP_HNH_AVANCE` ([`crate::draw::hnh_avance`]) : où se lisent les vues que le jeu nomme
//! dans une table, pour les demander toutes ensemble au cache au lieu de les attendre l'une après l'autre.
//!
//! Rien n'est écrit, rien n'est tenu. Un enregistrement lu ici ne sert qu'à choisir quelles lignes demander : la
//! liaison le relit ensuite par son chemin de toujours, et lui seul compte.

use super::{ENTRY, Entry, FRAMED_MOST, Framed, Kept, PLACED_TABLE, Staged, TABLE, TEXTURE, heap, numbered};
use crate::descriptor::{KIND_SHIFT, MIP, PLACED, VIEW_TAG, stripe};
use std::mem::offset_of;
use std::sync::atomic::{AtomicU64, Ordering::Acquire, Ordering::Relaxed};

/// Demande au cache la ligne de mémoire de `ou`.
#[inline(always)]
pub(crate) fn lire(ou: usize) {
    use std::arch::x86_64::{_MM_HINT_T0, _mm_prefetch};
    // SAFETY: une demande au cache ne lit rien pour le programme et n'échoue sur aucune adresse.
    unsafe { _mm_prefetch::<_MM_HINT_T0>(std::ptr::without_provenance::<i8>(ou)) }
}

/// Les mots d'un paquet de commandes, qu'un autre cœur vient d'écrire.
pub(crate) fn paquet(mots: &[u64]) {
    for m in mots.chunks(8) {
        lire(m.as_ptr() as usize);
    }
}

/// Premier temps, quand le jeu pose une table : l'enregistrement en `ici`, avec la bande que sa lecture regarde avant et
/// après ([`crate::descriptor::read_record`]).
#[inline]
pub(crate) fn enregistrement(ici: u64) {
    lire(ici as usize);
    lire(std::ptr::from_ref(stripe(ici)) as usize);
}

/// Où se lit la suite d'un enregistrement.
#[derive(Clone, Copy)]
pub(crate) struct Suite(Ou);

#[derive(Clone, Copy)]
enum Ou {
    /// L'entrée d'une vue gardée.
    Entree(&'static Entry),
    /// La place d'une vue de la mémoire d'une image.
    Cadre(u32),
}

/// Deuxième temps : l'entrée que nomme l'enregistrement en `ici`, demandée au cache. Aucune pour des octets ou des
/// constantes, que la liaison trouve sans elle, ni pour l'enregistrement d'`avant` : la liaison reprend alors le mot
/// qu'elle avait trouvé.
///
/// # Safety
/// `ici` est un enregistrement entier du tas de vues du jeu.
#[inline]
pub(crate) unsafe fn suite(ici: u64, avant: Option<&[u64; 4]>) -> Option<Suite> {
    if !ici.is_multiple_of(8) {
        return None;
    }
    // SAFETY: 32 octets lisibles, alignés pour des mots de huit ; d'autres fils peuvent les écrire en même temps, d'où
    // des lectures atomiques. Un mélange de deux enregistrements ne fait que demander d'autres lignes : les numéros
    // lus ne servent plus bas que bornés.
    let mots = unsafe { &*(ici as *const [AtomicU64; 4]) }.each_ref().map(|m| m.load(Relaxed));
    if avant == Some(&mots) {
        return None;
    }
    let deux = |k: usize| (mots[k] as u32, (mots[k] >> 32) as u32);
    let (tag, i) = deux(0);
    if tag != VIEW_TAG {
        return None;
    }
    // (Les mots portés par l'enregistrement : la place, le numéro de série en deux mots, la position.)
    let (generation, porte) = deux(1);
    let (position, controle) = deux(3);
    let entree = |e: Option<&'static Entry>| {
        let e = e?;
        lire(std::ptr::from_ref(&e.key) as usize);
        lire(std::ptr::from_ref(&e.view) as usize);
        Some(Suite(Ou::Entree(e)))
    };
    match generation >> KIND_SHIFT {
        0 => entree(TABLE.made(i)),
        PLACED | MIP if position == ENTRY => entree(PLACED_TABLE.made(porte)),
        PLACED if controle != 0 && (position as usize) < FRAMED_MOST => {
            let heap = heap()?;
            lire(std::ptr::from_ref(heap.owner.get(porte as usize)?) as usize);
            lire(std::ptr::from_ref(heap.framed.get(porte as usize)?) as usize);
            Some(Suite(Ou::Cadre(porte)))
        }
        _ => None,
    }
}

impl Suite {
    /// Troisième temps : la vue elle-même, demandée au cache ; rend son numéro ([`numbered`]) et si c'est celle d'une
    /// texture.
    #[inline]
    pub(crate) fn vue(self) -> Option<(usize, bool)> {
        // (La vue peut finir pendant ce temps : on n'en garde que l'adresse, jamais lue.)
        match self.0 {
            Ou::Entree(e) => {
                let key = e.key.load(Acquire);
                let ici = e.view.load(Acquire) as usize;
                if key == 0 || ici == 0 {
                    return None;
                }
                // (La place, et ce qui dit si c'est une texture gardée, tout de suite après.)
                lire(ici + offset_of!(Kept, range));
                lire(ici + offset_of!(Kept, view));
                lire(ici + offset_of!(Kept, resolved));
                lire(ici + offset_of!(Kept, staged) + offset_of!(Staged, index));
                lire(ici + offset_of!(Kept, is_texture));
                Some((numbered(key as u32)?, (key >> 32) as u32 & TEXTURE != 0))
            }
            Ou::Cadre(slot) => {
                let ici = heap()?.framed.get(slot as usize)?.load(Acquire) as usize;
                if ici == 0 {
                    return None;
                }
                lire(ici + offset_of!(Framed, view));
                lire(ici + offset_of!(Framed, resolved));
                lire(ici + offset_of!(Framed, index));
                Some((slot as usize, false))
            }
        }
    }
}

#[cfg(test)]
mod essais;
