//! C26: local CPU-side policy. Never insert an unvalidated cut or change work order.
use std::cell::Cell;
use std::sync::{
    OnceLock,
    atomic::{AtomicU64, Ordering::Relaxed},
};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Mode {
    Reference,
    Cpu,
    Auto,
}
fn parse(s: Option<&str>) -> Mode {
    match s {
        Some("auto") => Mode::Auto,
        Some("cpu") => Mode::Cpu,
        _ => Mode::Reference,
    }
}
#[inline]
fn mode() -> Mode {
    static M: OnceLock<Mode> = OnceLock::new();
    *M.get_or_init(|| {
        let v = parse(std::env::var("LARP_HNH_C26_SUBMIT").ok().as_deref());
        let name = match v {
            Mode::Reference => "off",
            Mode::Cpu => "cpu",
            Mode::Auto => "auto",
        };
        tracing::info!("hnh c26 submission policy={}", name);
        v
    })
}
#[inline]
pub(crate) fn lean() -> bool {
    mode() != Mode::Reference
}

thread_local! {
    static AGE: Cell<u64> = const { Cell::new(0) };
}
pub(crate) struct Scope(u64);
impl Drop for Scope {
    fn drop(&mut self) {
        AGE.set(self.0);
    }
}
// Already timed by the queue. Age belongs only to this worker and this job.
#[inline]
pub(crate) fn enter(delay_us: u64) -> Scope {
    Scope(AGE.replace(delay_us))
}
pub(super) const LAG_US: u64 = 1500;
static THREE: AtomicU64 = AtomicU64::new(0);
static JOINED: AtomicU64 = AtomicU64::new(0);

#[inline]
fn reduce(bounds: &mut Vec<usize>, count: usize, age: u64, mode: Mode) -> bool {
    if mode != Mode::Auto
        || age < LAG_US
        || bounds.len() != 4
        || bounds[0] != 0
        || bounds[3] != count
        || !(0 < bounds[1] && bounds[1] < bounds[2] && bounds[2] < count)
    {
        return false;
    }
    // Preserve the first safe early submission. Only remove the second optional boundary.
    bounds.remove(2);
    true
}

pub(super) fn automatic()->bool{mode()==Mode::Auto}
pub(super) fn schedule(bounds: &mut Vec<usize>, count: usize, plan: std::time::Instant,
                       access: impl FnOnce()->bool) {
    if bounds.len() != 4 {
        return;
    }
    THREE.fetch_add(1, Relaxed);
    if super::c27::allow(automatic(), AGE.get(), plan, access)
        && reduce(bounds, count, AGE.get(), mode()) {
        JOINED.fetch_add(1, Relaxed);
    }
}
pub(crate) fn report() {
    super::c27::report();
    // Cumulative counters, not a transaction. Report at existing statistics cadence.
    let joined = JOINED.load(Relaxed);
    let eligible = THREE.load(Relaxed);
    tracing::info!(
        "hnh c26 submission cumulative eligible={} joined={} lag_us={}",
        eligible,
        joined,
        LAG_US
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c26_safe_default_and_boundary() {
        for v in [None, Some("1"), Some("Auto"), Some("auto "), Some("off")] {
            assert_eq!(parse(v), Mode::Reference);
        }
        assert_eq!(parse(Some("auto")), Mode::Auto);
        assert_eq!(parse(Some("cpu")), Mode::Cpu);
        for b in [
            vec![],
            vec![0, 4],
            vec![0, 1, 4],
            vec![1, 2, 3, 4],
            vec![0, 0, 2, 4],
            vec![0, 1, 1, 4],
            vec![0, 1, 4, 4],
            vec![0, 2, 1, 4],
            vec![0, 1, 2, 5],
        ] {
            let mut r = b.clone();
            assert!(!reduce(&mut r, 4, u64::MAX, Mode::Auto));
            assert_eq!(r, b);
        }
    }
    #[test]
    fn c26_order_replay_and_zero_host_lists() {
        for n in 3..25 {
            let lists: Vec<Vec<usize>> = (0..n)
                .map(|i| (0..i % 5).map(|k| 100 * i + k).collect())
                .collect();
            for a in 1..n - 1 {
                for b in a + 1..n {
                    for (m, t, expected) in [
                        (Mode::Reference, 9000, false),
                        (Mode::Cpu, 9000, false),
                        (Mode::Auto, LAG_US - 1, false),
                        (Mode::Auto, LAG_US, true),
                    ] {
                        let mut bounds = vec![0, a, b, n];
                        assert_eq!(reduce(&mut bounds, n, t, m), expected);
                        assert_eq!(
                            bounds,
                            if expected {
                                vec![0, a, n]
                            } else {
                                vec![0, a, b, n]
                            }
                        );
                        let flattened: Vec<_> = bounds
                            .windows(2)
                            .flat_map(|w| lists[w[0]..w[1]].iter().flatten().copied())
                            .collect();
                        assert_eq!(
                            flattened,
                            lists.iter().flatten().copied().collect::<Vec<_>>()
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn c26_delay_is_scoped() {
        assert_eq!(AGE.get(), 0);
        {
            let _a = enter(3000);
            {
                let _b = enter(1900);
                assert_eq!(AGE.get(), 1900);
            }
            assert_eq!(AGE.get(), 3000);
            assert_eq!(std::thread::spawn(|| AGE.get()).join().unwrap(), 0);
        }
        assert_eq!(AGE.get(), 0);
    }
}
