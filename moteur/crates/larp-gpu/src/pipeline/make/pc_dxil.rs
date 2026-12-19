//! An empty worker queue is not the end of startup while the listing
//! producer is still adding jobs. Keep small, already resident slots until
//! the next drain. This does not read, overwrite or repin any cache entry.
use std::sync::atomic::{AtomicU64, Ordering};

const CAP: u64 = 16 << 20;
const FLOOR: u64 = 6 << 30;
// Charge the entire sample for each deferral, including still resident
// slots from a previous deferral. No refunds. The budget is per process.
static CHARGED: AtomicU64 = AtomicU64::new(0);

fn reserve(total: &AtomicU64, held: u64, headroom: Option<(u64, u64)>) -> Option<u64> {
    if held == 0 || held > CAP || !headroom.is_some_and(|(commit, ram)| commit.min(ram) >= FLOOR) {
        return None;
    }
    let mut old = total.load(Ordering::Relaxed);
    loop {
        let next = old.checked_add(held).filter(|n| *n <= CAP)?;
        match total.compare_exchange_weak(old, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return Some(next),
            Err(seen) => old = seen,
        }
    }
}

/// Only used for a transient worker drain. Never gate progress, the phase
/// fence, the actual per-slot disk probe or any synchronous draw request.
pub(super) fn defer_worker_drain() -> Option<(u64, u64)> {
    use super::super::{c21_cache, kept, shed_dxil_enabled};
    use super::{AT_PHASES, HOLD, LISTING, avail_memory_headroom};
    let active = || {
        LISTING.load(Ordering::Acquire)
            && HOLD.load(Ordering::Acquire)
            && !AT_PHASES.load(Ordering::Acquire)
    };
    if !active()
        || cfg!(feature = "diagnostics")
        || !crate::hnh_pc_active()
        || c21_cache::mode() != c21_cache::Mode::Original
        || !shed_dxil_enabled()
        || std::env::var_os("LARP_HNH_PC_DXIL_BATCH").is_some_and(|v| v != "1")
    {
        return None;
    }
    let headroom = avail_memory_headroom();
    let held = kept()[3];
    if !active() {
        return None;
    }
    reserve(&CHARGED, held, headroom).map(|total| (held, total))
}

#[cfg(test)]
mod tests {
    use super::*;
    const FREE: Option<(u64, u64)> = Some((FLOOR, FLOOR));

    #[test]
    fn pc_dxil_strict_floor_and_unknown_memory() {
        let total = AtomicU64::new(0);
        for space in [None, Some((FLOOR - 1, FLOOR)), Some((FLOOR, FLOOR - 1))] {
            assert_eq!(reserve(&total, 1, space), None);
        }
        for held in [0, CAP + 1, u64::MAX] {
            assert_eq!(reserve(&total, held, FREE), None);
        }
        assert_eq!(total.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn pc_dxil_repeated_slots_still_debit_the_full_sample() {
        let total = AtomicU64::new(0);
        assert_eq!(reserve(&total, 4 << 20, FREE), Some(4 << 20));
        assert_eq!(reserve(&total, 5 << 20, FREE), Some(9 << 20));
        assert_eq!(reserve(&total, 8 << 20, FREE), None);
        assert_eq!(reserve(&total, 7 << 20, FREE), Some(CAP));
        assert_eq!(reserve(&total, 1, FREE), None);
    }

    #[test]
    fn pc_dxil_competing_drains_share_the_limit() {
        let total = AtomicU64::new(0);
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    for _ in 0..32 {
                        let _ = reserve(&total, 1 << 20, FREE);
                    }
                });
            }
        });
        assert_eq!(total.load(Ordering::Relaxed), CAP);
    }
}
