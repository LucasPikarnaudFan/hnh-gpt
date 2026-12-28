//! Where the memory lives, counted (HNH build, chantier 1, K3 follow-up:
//! "placement follows the title's memory map"; not in VODKA 0.7.1).
//!
//! `LARP_HNH_PLACEMENT_COMPTE=1` (off by default) writes one INFO line every
//! 5 s with the numbers VODKA 0.7.1 keeps only at debug level or not at all,
//! about what crosses the PCIe bus other than the card's own writes:
//!
//! - small title buffers (under 1 MiB) whose only copy is in the PC's
//!   memory, which the card reads over the bus: how many are alive, their
//!   bytes, how many a frame are asked for and their bytes;
//! - mapped windows (card memory the CPU maps, the BAR): bytes alive,
//!   windows made, windows left in the PC's memory for lack of room (the
//!   card then reads them over the bus), and the bytes the CPU read back
//!   from them over the bus by caller (a read of write-combined card memory
//!   is slow).
//!
//! It changes no placement. The move of a zone is a later change, behind
//! `LARP_HNH_PLACEMENT_<ZONE>`, only if these numbers show a zone badly
//! housed (10 % or more of the card's time or of the 1 % low).

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

/// `LARP_HNH_PLACEMENT_COMPTE=1` (also `true`, `on`, `yes`).
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("LARP_HNH_PLACEMENT_COMPTE")
            .ok()
            .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"))
    })
}

/// Bytes of the small PC-only copies alive.
static SMALL_BYTES: AtomicU64 = AtomicU64::new(0);
/// Small PC-only copies asked for since the last line, and their bytes.
static ASKED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

pub(crate) fn small_made(bytes: u64) {
    if enabled() {
        SMALL_BYTES.fetch_add(bytes, Relaxed);
    }
}

pub(crate) fn small_dropped(bytes: u64) {
    if enabled() {
        // Saturating: a copy made before the switch was read is never counted.
        let _ = SMALL_BYTES.fetch_update(Relaxed, Relaxed, |v| Some(v.saturating_sub(bytes)));
    }
}

pub(crate) fn small_asked(bytes: u64) {
    if enabled() {
        ASKED[0].fetch_add(1, Relaxed);
        ASKED[1].fetch_add(bytes, Relaxed);
    }
}

/// What the line says, from the shadow layer's counters.
pub(crate) struct Counters {
    /// Small PC-only copies alive (`shadow::SMALL[0]`).
    pub(crate) small_alive: u64,
    /// `shadow::MAPPED`: bytes alive, windows made, left in the PC's memory,
    /// shader-write declarations to windows.
    pub(crate) mapped: [u64; 4],
    /// `shadow::MAPPED_READ` taken (bytes the CPU read from windows, by caller).
    pub(crate) mapped_read: [u64; 5],
    /// The frame number now.
    pub(crate) frame: u64,
}

struct Last {
    at: std::time::Instant,
    frame: u64,
}

static LAST: Mutex<Option<Last>> = Mutex::new(None);

/// Per submission: writes the line every 5 s. `read` gives the counters (taken
/// only when a line is due).
pub(crate) fn submission(read: impl FnOnce() -> Counters) {
    if !enabled() {
        return;
    }
    let now = std::time::Instant::now();
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let Some(prev) = last.as_ref() else {
        *last = Some(Last { at: now, frame: 0 });
        return;
    };
    if now.duration_since(prev.at).as_secs() < 5 {
        return;
    }
    let c = read();
    let frames = c.frame.saturating_sub(prev.frame).max(1) as f64;
    *last = Some(Last { at: now, frame: c.frame });
    drop(last);
    let asked = [ASKED[0].swap(0, Relaxed), ASKED[1].swap(0, Relaxed)];
    let mib = |b: u64| b as f64 / (1 << 20) as f64;
    tracing::info!(
        "placement: small copies in the PC's memory alone (the card reads them over the bus) {} alive, {:.0} MiB; per frame {:.0} asked for ({:.2} MiB); \
         BAR windows {:.0} MiB alive, {} made, {} left in the PC's memory, {} shader-write declarations to them; the CPU read from windows over the bus, \
         per frame: snapshots {:.3} MiB, compares {:.3} MiB, merges {:.3} MiB, other {:.3} MiB ({} frames)",
        c.small_alive,
        mib(SMALL_BYTES.load(Relaxed)),
        asked[0] as f64 / frames,
        mib(asked[1]) / frames,
        mib(c.mapped[0]),
        c.mapped[1],
        c.mapped[2],
        c.mapped[3],
        mib(c.mapped_read[0]) / frames,
        mib(c.mapped_read[1]) / frames,
        mib(c.mapped_read[3]) / frames,
        mib(c.mapped_read[2] + c.mapped_read[4]) / frames,
        frames as u64,
    );
}

// ----- Placement by size (`LARP_HNH_PLACEMENT_PETITS`, `LARP_HNH_PLACEMENT_CARTE_MO`) -----

/// VODKA's floor for a title buffer's copy in the card's memory: 1 MiB.
const BASE_LEAST: u64 = 1 << 20;
/// VODKA's ceiling for all such copies: 1 GiB.
const BASE_MOST: u64 = 1024 << 20;

/// `value` as a KiB count to a floor in bytes: 64 KiB at least (the copies
/// are made on 64 KiB), rounded up to a multiple of it; `None` when unset,
/// zero or not a number (the base).
fn least_from(value: Option<&str>) -> Option<u64> {
    let kib: u64 = value?.trim().parse().ok()?;
    (kib != 0).then(|| (kib.max(64) * 1024).next_multiple_of(1 << 16).min(BASE_LEAST))
}

/// `value` as MB to a ceiling in bytes; 256 MB at least, 1024 MB at most
/// (the base); `None` when unset or not a number.
fn most_from(value: Option<&str>) -> Option<u64> {
    let mb: u64 = value?.trim().parse().ok()?;
    (mb != 0).then(|| mb.clamp(256, 1024) << 20)
}

/// The smallest title buffer given a copy in the card's memory (the CPU's
/// side in the PC's memory, a card side the shaders read): VODKA's 1 MiB,
/// or less with `LARP_HNH_PLACEMENT_PETITS=<KiB>` (64 to 1024). Smaller
/// buffers then stop being read by the card over the bus: they move to
/// the card, with their dirty ranges sent before each submission.
pub(crate) fn card_least() -> u64 {
    static V: OnceLock<u64> = OnceLock::new();
    *V.get_or_init(|| {
        let v = least_from(std::env::var("LARP_HNH_PLACEMENT_PETITS").ok().as_deref()).unwrap_or(BASE_LEAST);
        if v != BASE_LEAST {
            tracing::info!(kib = v >> 10, "placement: title buffers of this size and more are copied in the card's memory (LARP_HNH_PLACEMENT_PETITS)");
        }
        v
    })
}

/// The most bytes of copies in the card's memory: VODKA's 1 GiB, or less
/// with `LARP_HNH_PLACEMENT_CARTE_MO=<MB>` (256 to 1024), for a card of 12 GB.
pub(crate) fn card_most() -> u64 {
    static V: OnceLock<u64> = OnceLock::new();
    *V.get_or_init(|| {
        let v = most_from(std::env::var("LARP_HNH_PLACEMENT_CARTE_MO").ok().as_deref()).unwrap_or(BASE_MOST);
        if v != BASE_MOST {
            tracing::info!(mb = v >> 20, "placement: copies in the card's memory are capped here (LARP_HNH_PLACEMENT_CARTE_MO)");
        }
        v
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_floor_is_vodkas_unless_asked_lower() {
        assert_eq!(least_from(None), None);
        assert_eq!(least_from(Some("0")), None);
        assert_eq!(least_from(Some("abc")), None);
        assert_eq!(least_from(Some("256")), Some(256 << 10));
        assert_eq!(least_from(Some("10")), Some(64 << 10));
        assert_eq!(least_from(Some("100")), Some(128 << 10));
        assert_eq!(least_from(Some("4096")), Some(1 << 20));
    }

    #[test]
    fn the_ceiling_stays_between_256_and_1024_mb() {
        assert_eq!(most_from(None), None);
        assert_eq!(most_from(Some("640")), Some(640 << 20));
        assert_eq!(most_from(Some("64")), Some(256 << 20));
        assert_eq!(most_from(Some("9000")), Some(1024 << 20));
    }
}
