//! HNH build: the title's shading rate (`RSSetShadingRate`, list method 0x3e0,
//! 0x3f0 on newer titles), which VODKA leaves out: every pixel is shaded.
//!
//! The title asks for a coarser rate (one pixel shader run for two or four
//! pixels) in eleven of its passes while its own setting `vrs_enabled` is on,
//! and for 1x1 again after each. Its value on the console is not known here,
//! so what the title asks for is counted and said ([`line`]): how many draws
//! run under a coarser rate, and which.
//!
//! `LARP_HNH_PRECISION=1` gives the rate to the card: the console's own work
//! for these passes, so fewer pixels shaded and a picture less fine in them
//! than the layer's without it. Off by default. It never sets a rate image:
//! the title sends none (method 0x400 was never called in the sessions read).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

/// What the title asks for: D3D12's rate (0 is 1x1) and its two combiners.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Rate {
    pub rate: u32,
    pub combiners: [u32; 2],
}

/// The rates D3D12 has, by value, for the counts and their names.
const NAMES: [(u32, &str); 7] = [(0, "1x1"), (1, "1x2"), (4, "2x1"), (5, "2x2"), (6, "2x4"), (9, "4x2"), (10, "4x4")];

/// The title's calls, and its draws under each rate of [`NAMES`] (the first
/// place: a value D3D12 has not) since the last [`line`].
static CALLS: AtomicU64 = AtomicU64::new(0);
static DRAWS: [AtomicU64; NAMES.len()] = [const { AtomicU64::new(0) }; NAMES.len()];

/// `LARP_HNH_PRECISION=1`: the title's rate is given to the card.
pub(crate) fn applied() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| asked_for(std::env::var("LARP_HNH_PRECISION").ok().as_deref()))
}

fn asked_for(value: Option<&str>) -> bool {
    value.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"))
}

/// The title called the method.
pub(crate) fn called() {
    CALLS.fetch_add(1, Relaxed);
}

/// A draw of the title's is about to run under `rate`.
#[inline]
pub(crate) fn drawn(rate: Rate) {
    if rate.rate != 0 {
        let at = NAMES.iter().position(|&(value, _)| value == rate.rate).unwrap_or(0);
        DRAWS[at].fetch_add(1, Relaxed);
    }
}

/// At a present's frame number, once a few seconds have passed: every power of
/// two, what the title asked for since the last line.
pub(crate) fn line(frame: u64) {
    if frame < 1024 || !frame.is_power_of_two() {
        return;
    }
    let calls = CALLS.swap(0, Relaxed);
    let draws = std::array::from_fn(|i| DRAWS[i].swap(0, Relaxed));
    tracing::info!(
        frame,
        calls,
        "shading rate (HNH): draws the title asked to shade coarser since the last line: {}; {}",
        said(&draws),
        if applied() { "given to the card" } else { "shaded in full (LARP_HNH_PRECISION=1 gives it to the card)" }
    );
}

fn said(draws: &[u64; NAMES.len()]) -> String {
    let each: Vec<String> = NAMES
        .iter()
        .zip(draws)
        .filter(|&(_, &n)| n != 0)
        .map(|(&(value, name), &n)| format!("{n} at {}", if value == 0 { "an unknown rate" } else { name }))
        .collect();
    if each.is_empty() { "none".to_owned() } else { each.join(", ") }
}

/// What the host device offers: its tier, and whether it has 2x4, 4x2, 4x4.
fn offered() -> (i32, bool) {
    static OFFERED: OnceLock<(i32, bool)> = OnceLock::new();
    *OFFERED.get_or_init(|| {
        let Some(host) = crate::host::host() else { return (0, false) };
        let mut options = D3D12_FEATURE_DATA_D3D12_OPTIONS6::default();
        // SAFETY: writes `options` of the given size.
        let ok = unsafe {
            host.device
                .CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS6, (&raw mut options).cast(), size_of_val(&options) as u32)
                .is_ok()
        };
        let found = if ok {
            (options.VariableShadingRateTier.0, options.AdditionalShadingRatesSupported.as_bool())
        } else {
            (0, false)
        };
        tracing::info!(tier = found.0, more_rates = found.1, "shading rate (HNH, LARP_HNH_PRECISION): given to the card");
        found
    })
}

/// `rate` as a device of `tier` takes it: a rate it has not is the nearest
/// finer one, a value D3D12 has not is 1x1, and combiners (what a vertex shader
/// or a rate image would change) only from tier 2 on.
fn host_rate(rate: Rate, tier: i32, more_rates: bool) -> (D3D12_SHADING_RATE, [D3D12_SHADING_RATE_COMBINER; 2]) {
    let value = match rate.rate {
        r @ (1 | 4 | 5) => r,
        r @ (6 | 9 | 10) if more_rates => r,
        6 | 9 | 10 => 5,
        _ => 0,
    };
    let combiner = |c: u32| D3D12_SHADING_RATE_COMBINER(if tier >= 2 && c <= 4 { c as i32 } else { 0 });
    (D3D12_SHADING_RATE(value as i32), rate.combiners.map(combiner))
}

/// Sets `rate` on `list`, open and of the direct type. Nothing without
/// `LARP_HNH_PRECISION` or on a card that has no variable-rate shading.
pub(crate) fn set(list: &ID3D12GraphicsCommandList7, rate: Rate) {
    if !applied() {
        return;
    }
    let (tier, more_rates) = offered();
    if tier < 1 {
        return;
    }
    let (value, combiners) = host_rate(rate, tier, more_rates);
    // SAFETY: an open list on a device that has the feature; two combiners.
    unsafe { list.RSSetShadingRate(value, Some(combiners.as_ptr())) };
}

/// Before a pass of the layer's own on a list of the title's: every pixel. The
/// title's rate comes back with the rest of its state, set again after the pass.
pub(crate) fn full(list: &ID3D12GraphicsCommandList) {
    if applied() && let Ok(list) = list.cast::<ID3D12GraphicsCommandList7>() {
        set(&list, Rate::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rate_is_given_to_the_card_only_when_asked() {
        assert!(asked_for(Some("1")) && asked_for(Some(" On ")));
        assert!(!asked_for(None) && !asked_for(Some("0")) && !asked_for(Some("")));
    }

    #[test]
    fn a_rate_the_card_has_not_becomes_a_finer_one() {
        let of = |rate, tier, more| host_rate(Rate { rate, combiners: [0, 1] }, tier, more).0.0;
        for rate in [0, 1, 4, 5] {
            assert_eq!(of(rate, 1, false), rate as i32);
        }
        for rate in [6, 9, 10] {
            assert_eq!(of(rate, 2, true), rate as i32);
            assert_eq!(of(rate, 2, false), D3D12_SHADING_RATE_2X2.0);
        }
        for unknown in [2, 3, 7, 8, 11, 255, u32::MAX] {
            assert_eq!(of(unknown, 2, true), D3D12_SHADING_RATE_1X1.0);
        }
    }

    #[test]
    fn combiners_need_tier_two() {
        let of = |combiners, tier| host_rate(Rate { rate: 5, combiners }, tier, true).1.map(|c| c.0);
        assert_eq!(of([0, 1], 2), [0, 1]);
        assert_eq!(of([4, 3], 2), [4, 3]);
        assert_eq!(of([0, 1], 1), [0, 0]);
        assert_eq!(of([9, 1], 2), [0, 1]);
    }

    #[test]
    fn the_line_names_only_the_rates_drawn_with() {
        assert_eq!(said(&[0; 7]), "none");
        assert_eq!(said(&[0, 0, 3, 12, 0, 0, 1]), "3 at 2x1, 12 at 2x2, 1 at 4x4");
        assert_eq!(said(&[2, 0, 0, 0, 0, 0, 0]), "2 at an unknown rate");
    }
}
