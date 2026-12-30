//! HNH, 29 déc. 2026 : nos tas de tampons demandés sans remise à zéro (`LARP_HNH_TAS_SANS_ZERO`). Éteint par défaut : chaque tas
//! est demandé comme avant.
//!
//! **Pourquoi.** Windows remet à zéro les 128 Mio d'un tas neuf, et `CreateHeap` attend sur le fil qui a besoin de place. Les tas
//! de textures (`d3d12ma/shim.cpp`) disent depuis toujours que c'est inutile (`D3D12_HEAP_FLAG_CREATE_NOT_ZEROED`) ; ceux des
//! tampons ne le disaient pas.
//!
//! **Ce qui ne change pas.** Aucun tas n'est fait ni détruit de plus, ou à un autre moment. **Ce qui change** : les octets d'un tas
//! neuf jamais écrits ne sont plus des zéros. Le contrat du module d'à côté le permet (un morceau repris contient ce qu'avait
//! l'ancien, et seuls des tampons dont le preneur écrit chaque octet avant de le lire sont coupés ici), mais une lecture fautive
//! qui tombait sur des zéros tomberait sur n'importe quoi : sur la carte, une adresse perdue. D'où `pc`, la valeur prudente. Les
//! tas qui comptent sur le zéro (`crate::ownedslab`, le tas du jeu dans `crate::host`) ne passent pas par ici.
//!
//! `pc` : les tas de la mémoire du PC seulement (envois, relectures) ; `1` : ceux de la carte aussi ; `essai-pc` et `essai` : les
//! mêmes, un tas sur deux, pour comparer dans la même partie. Les deux temps vont dans la ligne de `LARP_HNH_USURE`.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

use windows::Win32::Graphics::Direct3D12::{
    D3D12_HEAP_FLAG_CREATE_NOT_ZEROED, D3D12_HEAP_FLAG_NONE, D3D12_HEAP_FLAGS, ID3D12Device, ID3D12Device8,
};
use windows::core::Interface;

use super::Kind;
use crate::hnh_usure::Somme;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Choix {
    /// Ceux de la carte aussi, et pas seulement ceux de la mémoire du PC.
    carte: bool,
    /// Un tas sur deux.
    essai: bool,
}

fn lire(texte: Option<&str>) -> Option<Choix> {
    let (carte, essai) = match texte?.trim() {
        "pc" => (false, false),
        "1" => (true, false),
        "essai-pc" => (false, true),
        "essai" => (true, true),
        _ => return None,
    };
    Some(Choix { carte, essai })
}

/// Le choix demandé, ou rien où Windows ne connaît pas cette demande (elle vient avec `ID3D12Device8`).
fn choix(device: &ID3D12Device) -> Option<Choix> {
    static CHOIX: OnceLock<Option<Choix>> = OnceLock::new();
    *CHOIX.get_or_init(|| {
        let voulu = lire(std::env::var("LARP_HNH_TAS_SANS_ZERO").ok().as_deref())?;
        let connu = device.cast::<ID3D12Device8>().is_ok();
        tracing::info!("tas sans remise a zero (HNH, LARP_HNH_TAS_SANS_ZERO) : {voulu:?}, connu de Windows : {connu}");
        connu.then_some(voulu)
    })
}

/// Si le tas numéro `n` de ceux de l'essai se demande sans remise à zéro. Rien : ce tas-là n'est pas concerné.
fn decider(choix: Choix, sur_la_carte: bool, n: impl FnOnce() -> u64) -> Option<bool> {
    (choix.carte || !sur_la_carte).then(|| !choix.essai || n() % 2 == 1)
}

/// Le prochain tas de sorte `kind` : rien, il se demande comme avant ; sinon s'il se demande sans remise à zéro (non : le
/// témoin de l'essai).
pub(super) fn sans_zero(device: &ID3D12Device, kind: Kind) -> Option<bool> {
    static NUMERO: AtomicU64 = AtomicU64::new(0);
    let sur_la_carte = !matches!(kind, Kind::Upload | Kind::ReadBack | Kind::Shared);
    decider(choix(device)?, sur_la_carte, || NUMERO.fetch_add(1, Relaxed))
}

pub(super) fn drapeau(sans: Option<bool>) -> D3D12_HEAP_FLAGS {
    if sans == Some(true) { D3D12_HEAP_FLAG_CREATE_NOT_ZEROED } else { D3D12_HEAP_FLAG_NONE }
}

/// Le temps des tas demandés avec, puis sans la remise à zéro.
static TEMPS: [Somme; 2] = [const { Somme::VIDE }; 2];

/// Le tas demandé depuis `debut` est fait.
pub(super) fn fait(sans: Option<bool>, debut: Instant) {
    if let Some(sans) = sans {
        TEMPS[usize::from(sans)].ajouter(debut.elapsed().as_micros() as u64);
    }
}

/// Le nombre, le temps en tout et le plus long (µs) des tas concernés, avec puis sans la remise à zéro, depuis la dernière fois.
pub(crate) fn temps() -> [[u64; 3]; 2] {
    TEMPS.each_ref().map(Somme::prendre)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hnh_zeros_reste_eteint_sans_demande() {
        for non in [None, Some(""), Some("0"), Some("off"), Some("2"), Some("oui")] {
            assert_eq!(lire(non), None, "{non:?}");
        }
        assert_eq!(drapeau(None), D3D12_HEAP_FLAG_NONE);
        assert_eq!(drapeau(Some(false)), D3D12_HEAP_FLAG_NONE);
        assert_eq!(drapeau(Some(true)), D3D12_HEAP_FLAG_CREATE_NOT_ZEROED);
    }

    #[test]
    fn hnh_zeros_la_valeur_prudente_ne_touche_pas_la_carte() {
        let pc = lire(Some(" pc ")).unwrap();
        assert_eq!([decider(pc, false, || 0), decider(pc, true, || 0)], [Some(true), None]);
        let tous = lire(Some("1")).unwrap();
        assert_eq!([decider(tous, false, || 0), decider(tous, true, || 0)], [Some(true); 2]);
    }

    #[test]
    fn hnh_zeros_l_essai_change_un_tas_sur_deux() {
        let essai = lire(Some("essai")).unwrap();
        assert_eq!([0, 1, 2, 3].map(|n| decider(essai, true, || n)), [Some(false), Some(true), Some(false), Some(true)]);
        // Un tas qui n'est pas de l'essai n'y prend pas de numéro.
        let essai_pc = lire(Some("essai-pc")).unwrap();
        assert_eq!(decider(essai_pc, true, || unreachable!()), None);
    }
}
