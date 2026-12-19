//! C29. A small closed batch already owns its recordings through slots.
//! Transfer only a mask of the slots still incomplete at close. Resolve it
//! once on the consumer, before any priority sorting or access to READY.
use super::{Arc, OnceLock, Recording};

fn isolated(request: Option<&str>, cpu: Option<&str>, scan: bool, wake: Option<&str>) -> bool {
    request == Some("1")
        && cpu == Some("cpu")
        && !scan
        && matches!(wake, None | Some("" | "0" | "off"))
}

pub(super) fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        let request = std::env::var("LARP_HNH_C29_THIN").ok();
        let on = isolated(
            request.as_deref(),
            std::env::var("LARP_HNH_C26_SUBMIT").ok().as_deref(),
            super::c27_no_rescan(),
            std::env::var("LARP_HNH_C27_DRAIN").ok().as_deref(),
        );
        if request.as_deref() == Some("1") {
            tracing::info!("hnh c29 thin applied={} max_slots=64", on);
        }
        on
    })
}

pub(super) enum Pending {
    Eager(Vec<Arc<Recording>>),
    Deferred(u64),
}

impl Pending {
    #[inline]
    pub(super) fn new(defer: bool, lists: usize) -> Self {
        if defer && lists <= u64::BITS as usize {
            Self::Deferred(0)
        } else {
            Self::Eager(Vec::new())
        }
    }

    #[inline]
    pub(super) fn remember(&mut self, slot: usize, rec: &Arc<Recording>) {
        match self {
            Self::Eager(p) => p.push(rec.clone()),
            Self::Deferred(mask) => *mask |= 1u64 << slot,
        }
    }

    pub(super) fn resolve(self, slots: &[Option<Arc<Recording>>]) -> (usize, Vec<Arc<Recording>>) {
        match self {
            Self::Eager(p) => (p.len(), p),
            Self::Deferred(mut mask) => {
                let initial = mask.count_ones() as usize;
                let mut pending = Vec::new();
                // Only CLOSE can publish done (Release). A reset creates a new
                // recording; slots pin the original until the host takes it.
                // Keep duplicate slots, even when they name the same recording.
                // If a worker finishes after this Acquire the normal scheduler
                // still rechecks done under its existing synchronization.
                while mask != 0 {
                    let i = mask.trailing_zeros() as usize;
                    mask &= mask - 1;
                    let r = slots[i].as_ref().expect("marked recording slot");
                    if !r.done() {
                        if pending.is_empty() {
                            pending.reserve_exact(initial);
                        }
                        pending.push(r.clone());
                    }
                }
                (initial, pending)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering::Release;

    #[test]
    fn c29_thin_isolated_opt_in() {
        for request in [None, Some("0"), Some("1"), Some("on")] {
            for cpu in [None, Some("off"), Some("auto"), Some("cpu")] {
                for scan in [false, true] {
                    for wake in [
                        None,
                        Some("0"),
                        Some("filtre"),
                        Some("filtre+mesure"),
                        Some("?"),
                    ] {
                        assert_eq!(
                            isolated(request, cpu, scan, wake),
                            request == Some("1")
                                && cpu == Some("cpu")
                                && !scan
                                && (wake.is_none() || wake == Some("0"))
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn c29_thin_full_mask_closes_before_consumer() {
        let rec = Arc::new(Recording::new(0));
        let slots = vec![Some(rec.clone()); 64];
        let mut p = Pending::new(true, slots.len());
        for i in 0..slots.len() {
            p.remember(i, &rec);
        }
        assert_eq!(Arc::strong_count(&rec), 65);
        assert!(matches!(p, Pending::Deferred(u64::MAX)));
        rec.done.store(true, Release);
        let (initial, pending) = p.resolve(&slots);
        assert_eq!((initial, pending.len(), pending.capacity()), (64, 0, 0));
        assert_eq!(Arc::strong_count(&rec), 65);
    }

    #[test]
    fn c29_thin_keeps_sparse_slot_order_and_multiplicity() {
        const BATCH: usize = 6;
        for at_close in 0..(1usize << BATCH) {
            for after in 0..(1usize << BATCH) {
                let mut deferred = Pending::new(true, 64);
                let mut eager = Pending::new(false, 64);
                let mut slots = vec![None; 64];
                for (j, i) in [0, 2, 15, 23, 45, 63].into_iter().enumerate() {
                    let r = Arc::new(Recording::new(0));
                    if at_close & (1 << j) != 0 {
                        deferred.remember(i, &r);
                        eager.remember(i, &r);
                    }
                    r.done.store(after & (1 << j) != 0, Release);
                    slots[i] = Some(r);
                }
                let (n, got) = deferred.resolve(&slots);
                let (m, mut expected) = eager.resolve(&slots);
                expected.retain(|r| !r.done());
                assert_eq!((n, got.len()), (m, expected.len()));
                assert!(got.iter().zip(&expected).all(|(a, b)| Arc::ptr_eq(a, b)));
            }
        }
        let r = Arc::new(Recording::new(0));
        let mut p = Pending::new(true, 3);
        p.remember(0, &r);
        p.remember(2, &r);
        let (initial, out) = p.resolve(&[Some(r.clone()), None, Some(r.clone())]);
        assert_eq!((initial, out.len()), (2, 2));
        assert!(out.iter().all(|a| Arc::ptr_eq(a, &r)));
    }

    #[test]
    fn c29_thin_fallback_keeps_original_pending_list() {
        for (defer, size) in [(true, 65), (true, 512), (false, 1), (false, 64)] {
            let r = Arc::new(Recording::new(0));
            let mut p = Pending::new(defer, size);
            p.remember(size - 1, &r);
            assert!(matches!(p, Pending::Eager(_)));
            r.done.store(true, Release);
            let (_, out) = p.resolve(&[]);
            assert_eq!(out.len(), 1);
            assert!(Arc::ptr_eq(&out[0], &r));
        }
    }
}
