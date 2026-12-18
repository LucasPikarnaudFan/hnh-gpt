//! C21 A2. Bounded startup verification and priority deduplication.
//! No new cache format. The existing per-slot read, verification, release,
//! accounting and recovery paths remain the only ones touching shader data.
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(super) enum Mode {
    Original,
    Measure,
    Pair,
}

fn parse(s: Option<&str>) -> Mode {
    match s {
        Some("measure") => Mode::Measure,
        Some("pair") => Mode::Pair,
        _ => Mode::Original,
    }
}

pub(super) fn mode() -> Mode {
    static M: OnceLock<Mode> = OnceLock::new();
    *M.get_or_init(|| parse(std::env::var("LARP_HNH_C21_DXIL_VERIFY").ok().as_deref()))
}

pub(super) fn priority() -> bool {
    static P: OnceLock<bool> = OnceLock::new();
    *P.get_or_init(|| std::env::var("LARP_HNH_C21_PSO_PRIORITY").as_deref() == Ok("1"))
}

static BUMPS: AtomicU64 = AtomicU64::new(0);
static AVOIDED: AtomicU64 = AtomicU64::new(0);

/// Only used with the existing queue lock held and a REQUESTED PSO.
/// Arc identity is a stronger condition than comparing keys. Never compare
/// shader hashes. Missing or distant records fall back to the original path.
pub(super) fn promote<T>(lane: &mut VecDeque<Arc<T>>, item: &Arc<T>) {
    BUMPS.fetch_add(1, Relaxed);
    if let Some(i) = lane.iter().take(16).position(|e| Arc::ptr_eq(e, item)) {
        if i != 0 {
            let entry = lane.remove(i).expect("held queue");
            lane.push_front(entry);
        }
        AVOIDED.fetch_add(1, Relaxed);
    } else {
        lane.push_front(item.clone());
    }
}

pub(super) fn counts() -> (u64, u64) {
    (BUMPS.load(Relaxed), AVOIDED.load(Relaxed))
}

// One helper at most, one batch at a time. Never hold an engine lock while
// joining. A different drain encountering this gate stays serial.
static PAIR: Mutex<()> = Mutex::new(());
const STEP: usize = 32;
pub(super) fn eligible(n: usize, startup: bool, logical: usize, free: Option<(u64, u64)>) -> bool {
    n >= 1024 && startup && logical >= 8 && free.is_some_and(|(c, p)| c.min(p) >= 4 << 30)
}

type Counts = (u64, u64);

fn scan<T>(items: &[T], f: &impl Fn(&T) -> Counts) -> Counts {
    let (mut n, mut size) = (0, 0);
    for item in items {
        let (dn, ds) = f(item);
        n += dn;
        size += ds;
    }
    (n, size)
}

/// 'f' is the serial verifier on one slot group. Input lifetimes are bound
/// to the scope. No shader, queue or device handle can escape this scope.
pub(super) fn verify<T: Sync>(
    items: &[T],
    parallel: bool,
    f: impl Fn(&T) -> Counts + Sync,
) -> (u64, u64, usize) {
    if parallel && let Ok(_one) = PAIR.try_lock() {
        let pos = AtomicUsize::new(0);
        let work = || {
            let (mut count, mut bytes) = (0, 0);
            loop {
                let first = pos.fetch_add(STEP, Relaxed);
                if first >= items.len() {
                    break;
                }
                let (n, b) = scan(&items[first..items.len().min(first + STEP)], &f);
                count += n;
                bytes += b;
            }
            (count, bytes)
        };
        return std::thread::scope(|s| {
            let helper = std::thread::Builder::new()
                .name("hnh-dxil-verify".into())
                .spawn_scoped(s, &work);
            let (n, b) = work();
            match helper {
                Err(_) => (n, b, 1),
                Ok(h) => {
                    let (nn, bb) = h
                        .join()
                        .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
                    (n + nn, b + bb, 2)
                }
            }
        });
    }
    let (n, b) = scan(items, &f);
    (n, b, 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c21_verify_budget_and_defaults() {
        assert_eq!(parse(None), Mode::Original);
        assert_eq!(parse(Some("1")), Mode::Original);
        assert_eq!(parse(Some("measure")), Mode::Measure);
        assert_eq!(parse(Some("pair")), Mode::Pair);
        let enough = Some((4 << 30, 8 << 30));
        assert!(eligible(1024, true, 8, enough));
        assert!(!eligible(1023, true, 8, enough));
        assert!(!eligible(6000, false, 32, enough));
        assert!(!eligible(6000, true, 4, enough));
        assert!(!eligible(6000, true, 32, None));
        assert!(!eligible(6000, true, 32, Some((8 << 30, (4 << 30) - 1))));
        assert!(!eligible(6000, true, 32, Some(((4 << 30) - 1, 8 << 30))));
    }
    #[test]
    fn c21_verify_once_per_slot_and_no_changed_bytes() {
        for n in [0, 1, 31, 32, 33, 1025, 7537, 19087, 24004] {
            let tested = (0..n).map(|_| AtomicUsize::new(0)).collect::<Vec<_>>();
            let items = (0..n).collect::<Vec<_>>();
            let checked = |i: &usize| {
                // Missing, damaged and replaced entries stay resident.
                if i % 7 < 3 {
                    (0, 0)
                } else {
                    (1, (*i as u64 + 1) * 16)
                }
            };
            let (a, b, _) = verify(&items, false, checked);
            let (x, y, _) = verify(&items, true, |i| {
                tested[*i].fetch_add(1, Relaxed);
                checked(i)
            });
            assert_eq!((a, b), (x, y));
            assert!(tested.iter().all(|v| v.load(Relaxed) == 1));
        }
    }
    #[test]
    fn c21_verify_nested_drain_stays_serial() {
        let _held = PAIR.lock().unwrap();
        let r = verify(&[1, 2], true, |i| (1, *i));
        assert_eq!(r, (2, 3, 1));
    }
    #[test]
    fn c21_priority_strict_arc_identity_and_order() {
        let a = Arc::new(7);
        let b = Arc::new(7);
        let c = Arc::new(9);
        let mut lane = VecDeque::from([a.clone(), b.clone(), c.clone()]);
        for _ in 0..1000 {
            promote(&mut lane, &b);
        }
        assert_eq!(lane.len(), 3);
        assert!(Arc::ptr_eq(&lane[0], &b));
        assert!(Arc::ptr_eq(&lane[1], &a));
        assert!(Arc::ptr_eq(&lane[2], &c));
        promote(&mut lane, &Arc::new(7));
        assert_eq!(lane.len(), 4);
        for i in 0..16 {
            lane.push_front(Arc::new(i));
        }
        promote(&mut lane, &a);
        assert_eq!(lane.len(), 21);
        assert!(Arc::ptr_eq(&lane[0], &a));
    }
    #[test]
    fn c21_priority_same_first_claim_order() {
        let jobs = (0..64).map(Arc::new).collect::<Vec<_>>();
        let mut a = VecDeque::from(jobs.clone());
        let mut b = a.clone();
        let mut seed = 17_u64;
        for i in 0..10000 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let k = if i % 3 == 0 {
                4
            } else {
                (seed >> 56) as usize % 64
            };
            a.push_front(jobs[k].clone());
            promote(&mut b, &jobs[k]);
        }
        let claims = |q: VecDeque<Arc<usize>>| {
            let mut seen = [false; 64];
            q.into_iter()
                .filter(|x| !std::mem::replace(&mut seen[**x], true))
                .collect::<Vec<_>>()
        };
        assert_eq!(claims(a), claims(b));
    }
}
