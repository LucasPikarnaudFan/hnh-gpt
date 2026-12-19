//! C29: bound optional texture relocation before demand, once per maintenance
//! pass. No changes to uploads, requested mips, residency, fences or publication.
use super::{COMPACT_HEAPS, COMPACT_MOST_BYTES, COMPACT_MOST_TEXTURES};
use std::sync::{
    OnceLock,
    atomic::{AtomicU64, Ordering::Relaxed},
};

pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = crate::c29_profile::selected("STREAM");
        if on {
            tracing::info!("hnh c29 stream enabled=true");
        }
        on
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Budget {
    pub(super) heaps: usize,
    pub(super) count: usize,
    pub(super) bytes: u64,
}
pub(super) const FULL: Budget = Budget {
    heaps: COMPACT_HEAPS,
    count: COMPACT_MOST_TEXTURES,
    bytes: COMPACT_MOST_BYTES,
};
const CALM: Budget = Budget {
    heaps: 16,
    count: 24,
    bytes: 16 << 20,
};
const BUSY: Budget = Budget {
    heaps: 4,
    count: 12,
    bytes: 8 << 20,
};

#[inline]
pub(super) fn choose(early: bool, pass: u64, backlog: impl FnOnce() -> bool) -> Budget {
    // One normal pass in four *eligible scans*, independent of frame phase.
    // Avoid starving a single relocation larger than the smaller allowance.
    if !early || pass % 4 == 3 {
        return FULL;
    }
    if backlog() { BUSY } else { CALM }
}

pub(super) fn eligible(forced: bool, over: bool, used: u64, goal: u64, normal: u64) -> bool {
    !forced && !over && used < goal && used < normal
}

static SCANS: AtomicU64 = AtomicU64::new(0);
static CALM_SCANS: AtomicU64 = AtomicU64::new(0);
static BUSY_SCANS: AtomicU64 = AtomicU64::new(0);
static PLACED: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
static TRUNCATED: AtomicU64 = AtomicU64::new(0);
pub(super) fn schedule(heaps: &mut Vec<u64>, early: bool) -> Budget {
    if !early || !enabled() {
        return FULL;
    }
    let pass = SCANS.fetch_add(1, Relaxed);
    let b = choose(true, pass, || {
        // During contention treat the queue as busy. Do not wait, drain,
        // lock in reverse order, or hold the lock into the handles scan.
        crate::texevents::early_undrained().0 >= 32
            || super::OPS.try_lock().map_or(true, |ops| ops.len() >= 64)
    });
    if b == BUSY {
        BUSY_SCANS.fetch_add(1, Relaxed);
    }
    if b == CALM {
        CALM_SCANS.fetch_add(1, Relaxed);
    }
    TRUNCATED.fetch_add(heaps.len().saturating_sub(b.heaps) as u64, Relaxed);
    heaps.truncate(b.heaps);
    b
}
pub(super) fn record(b: Budget, n: usize, bytes: u64) {
    if b != FULL {
        PLACED.fetch_add(n as u64, Relaxed);
        BYTES.fetch_add(bytes, Relaxed);
    }
}
pub(super) fn line() {
    if enabled() && SCANS.load(Relaxed) > 0 {
        tracing::info!(
            scans = SCANS.load(Relaxed),
            calm = CALM_SCANS.load(Relaxed),
            busy = BUSY_SCANS.load(Relaxed),
            skipped_heap_visits = TRUNCATED.load(Relaxed),
            prepared = PLACED.load(Relaxed),
            prepared_bytes = BYTES.load(Relaxed),
            "hnh c29 stream cumulative"
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c29_stream_pressure_always_bypasses() {
        assert!(eligible(false, false, 9, 10, 12));
        assert!(!eligible(false, false, 10, 10, 12));
        assert!(!eligible(false, false, 8, 10, 8));
        assert!(!eligible(false, true, 1, 10, 12));
        assert!(!eligible(true, false, 1, 10, 12));
        assert!(!eligible(false, false, 0, 0, 0));
        for n in 0..64 {
            assert_eq!(choose(false, n, || panic!()), FULL);
        }
    }
    #[test]
    fn c29_stream_recovery_is_not_locked_to_frame_phase() {
        for n in 0..512 {
            let b = choose(true, n, || true);
            if n % 4 == 3 {
                assert_eq!(b, FULL);
                assert_eq!(choose(true, n, || panic!()), FULL);
            } else {
                assert_eq!(b, BUSY);
                assert_eq!(choose(true, n, || false), CALM);
            }
            assert!(b.count <= FULL.count && b.heaps <= FULL.heaps && b.bytes <= FULL.bytes);
        }
    }
}
