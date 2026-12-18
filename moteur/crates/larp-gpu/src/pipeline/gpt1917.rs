//! Coordinate overlapping requests for one shed translation, never for a PSO.
//! The weak pointer targets a small cell, not the allocation holding the DXIL.
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

type Bytes = Arc<[u8]>;
type Flight = OnceLock<Option<Bytes>>;

#[derive(Default)]
pub(super) struct Slot(Mutex<Weak<Flight>>);

fn requested(value: Option<&str>) -> bool {
    value == Some("1")
}

pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| requested(std::env::var("HNH_GPT_1917_DXIL").ok().as_deref()))
}

static LOADS: AtomicU64 = AtomicU64::new(0);
static SHARED: AtomicU64 = AtomicU64::new(0);
static FAILED: AtomicU64 = AtomicU64::new(0);
static LOAD_NS: AtomicU64 = AtomicU64::new(0);
static JOIN_NS: AtomicU64 = AtomicU64::new(0);
static ACQUIRE_NS: AtomicU64 = AtomicU64::new(0);

fn metrics() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| requested(std::env::var("HNH_GPT_1917_TIMES").ok().as_deref()))
}

fn elapsed(now: std::time::Instant) -> u64 {
    u64::try_from(now.elapsed().as_nanos()).unwrap_or(u64::MAX)
}

pub(super) fn report() {
    if enabled() || metrics() {
        let (hits, misses) = crate::shader_cache::counts();
        tracing::info!(
            on = enabled(),
            hits, misses,
            init_us = super::TRANSLATION_NS[0].load(Relaxed)/1000,
            init_wait_us = super::TRANSLATION_NS[1].load(Relaxed)/1000,
            load_us = LOAD_NS.load(Relaxed)/1000,
            join_us = JOIN_NS.load(Relaxed)/1000,
            acquire_us = ACQUIRE_NS.load(Relaxed)/1000,
            loads = LOADS.load(Relaxed),
            shared = SHARED.load(Relaxed),
            failed = FAILED.load(Relaxed),
            "hnh gpt1917 dxil cumulative"
        );
    }
}

impl Slot {
    fn acquire(&self) -> Arc<Flight> {
        let mut current = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(cell) = current.upgrade() {
            // A failed wave may still have readers. Let later calls retry.
            if !matches!(cell.get(), Some(None)) {
                return cell;
            }
        }
        let cell = Arc::new(Flight::new());
        *current = Arc::downgrade(&cell);
        cell
    }

    pub(super) fn run(&self, on: bool, load: impl FnOnce() -> Option<Bytes>) -> Option<Bytes> {
        if !on {
            if !metrics() { return load(); }
            let t = std::time::Instant::now();
            let result = load();
            LOAD_NS.fetch_add(elapsed(t), Relaxed);
            LOADS.fetch_add(1, Relaxed);
            if result.is_none() { FAILED.fetch_add(1, Relaxed); }
            return result;
        }
        let start = metrics().then(std::time::Instant::now);
        let slot=self.acquire();
        if let Some(t)=start { ACQUIRE_NS.fetch_add(elapsed(t), Relaxed); }
        Self::resolve(slot, load)
    }

    fn resolve(cell: Arc<Flight>, load: impl FnOnce() -> Option<Bytes>) -> Option<Bytes> {
        // No slot guard, shader table lock or resident-buffer lock while waiting.
        // On unwind OnceLock stays uninitialized, so another waiter can retry.
        let start = metrics().then(std::time::Instant::now);
        let mut owner = false;
        let result = cell.get_or_init(|| {
            owner = true;
            LOADS.fetch_add(1, Relaxed);
            let bytes = load();
            if bytes.is_none() {
                FAILED.fetch_add(1, Relaxed);
            }
            bytes
        });
        if let Some(t) = start {
            let counter = if owner { &LOAD_NS } else { &JOIN_NS };
            counter.fetch_add(elapsed(t), Relaxed);
        }
        if !owner && result.is_some() {
            SHARED.fetch_add(1, Relaxed);
        }
        result.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Barrier;

    fn bytes(b: u8) -> Option<Bytes> {
        Some(Arc::from([b]))
    }

    #[test]
    fn gpt1917_overlap_one_load_no_retained_bytes() {
        let slot = Slot::default();
        let ready = Barrier::new(4);
        let calls = AtomicU64::new(0);
        let results = std::thread::scope(|scope| {
            let workers = [(); 4].map(|_| scope.spawn(|| {
                let cell = slot.acquire();
                ready.wait(); // All four now own a cell before any can initialize it.
                Slot::resolve(cell, || {
                    calls.fetch_add(1, Relaxed);
                    bytes(7)
                }).unwrap()
            }));
            workers.map(|worker| worker.join().unwrap())
        });
        assert_eq!(calls.load(Relaxed), 1);
        assert!(results.iter().all(|b| Arc::ptr_eq(b, &results[0])));
        assert_eq!(Arc::strong_count(&results[0]), 4);
        assert_eq!(Arc::weak_count(&results[0]), 0);
        assert!(slot.0.lock().unwrap().upgrade().is_none());
        let observer = Arc::downgrade(&results[0]);
        drop(results);
        assert!(observer.upgrade().is_none());
        assert_eq!(slot.run(true, || bytes(8)), bytes(8));
    }

    #[test]
    fn gpt1917_retry_even_before_failed_waiter_leaves() {
        let slot = Slot::default();
        let old = slot.acquire();
        assert!(Slot::resolve(old.clone(), || None).is_none());
        assert_eq!(slot.run(true, || bytes(9)), bytes(9));
        assert!(Slot::resolve(old, || panic!("already failed")).is_none());
    }

    #[test]
    #[cfg(panic = "unwind")]
    fn gpt1917_retry_after_unwind() {
        let slot = Slot::default();
        let pending = slot.acquire();
        let interrupted = std::panic::catch_unwind(|| {
            Slot::resolve(pending.clone(), || panic!("interrupted test loader"))
        });
        assert!(interrupted.is_err());
        assert_eq!(Slot::resolve(pending, || bytes(4)), bytes(4));
    }

    #[test]
    fn gpt1917_distinct_slots_and_control() {
        for v in [None, Some("0"), Some(""), Some("true"), Some(" 1")] {
            assert!(!requested(v));
        }
        assert!(requested(Some("1")));
        let a = Slot::default();
        let b = Slot::default();
        let _keep = a.acquire();
        assert_eq!(a.run(true, || bytes(1)), bytes(1));
        assert_eq!(b.run(true, || bytes(2)), bytes(2));
        assert_eq!(a.run(false, || bytes(3)), bytes(3));
        assert_eq!(a.run(true, || panic!("second load")), bytes(1));
    }
}
