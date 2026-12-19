//! C31. Avoid repeatedly waking the submission thread to look for work that
//! cannot be in READY. CLOSE still wakes the waiter immediately. No spinning
//! or changes to the order in which command lists are submitted.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::Duration;

static CLOSED: AtomicU64 = AtomicU64::new(0);
static EXPIRED: AtomicU64 = AtomicU64::new(0);
static RESCANS: AtomicU64 = AtomicU64::new(0);
#[inline]
pub(super) fn wake(done: bool, signalled: bool) {
    if done {
        CLOSED.fetch_add(1, Relaxed);
    }
    if !signalled {
        EXPIRED.fetch_add(1, Relaxed);
    }
}
#[inline]
pub(super) fn skipped(n: usize) {
    RESCANS.fetch_add(n as u64, Relaxed);
}
static ACTIVE: AtomicBool = AtomicBool::new(false);
static ARMED: AtomicU64 = AtomicU64::new(0);
static SIGNALLED: AtomicU64 = AtomicU64::new(0);

fn allowed(request: Option<&str>, direct: bool, flow: bool, probed: bool) -> bool {
    matches!(request, None | Some("1")) && direct && flow && !probed
}
pub(super) fn prime() {
    let request = std::env::var("LARP_HNH_C31_FINISH").ok();
    let flow = ["UPLOAD", "RETURN", "DISPATCH", "STORAGE"]
        .into_iter()
        .all(larp_core::c29_flow::active);
    let active = allowed(
        request.as_deref(),
        super::c30_external::enabled(),
        flow,
        cfg!(feature = "diagnostics")
            || super::trace_us() != 0
            || super::gpt1912::threshold_us() != 0
            || super::c30::reprise()
            || super::c27_no_rescan(),
    );
    ACTIVE.store(active, Relaxed);
    tracing::info!("hnh c31 finish enabled={} watchdog_ms=8", active);
}
#[inline]
pub(super) fn enabled() -> bool {
    ACTIVE.load(Relaxed)
}
pub(super) fn report() {
    static N: AtomicU64 = AtomicU64::new(0);
    if enabled() && N.fetch_add(1, Relaxed) % 120 == 119 {
        tracing::info!(
            "hnh c31 finish cumulative armed={} signalled={} closed={} expired={} rescans_avoided={}",
            ARMED.load(Relaxed),
            SIGNALLED.load(Relaxed),
            CLOSED.load(Relaxed),
            EXPIRED.load(Relaxed),
            RESCANS.load(Relaxed)
        );
    }
}

// Hold the target's inner mutex throughout this check and through waiter
// registration. A worker can hand it back to READY only under the same
// mutex. Never block on READY while holding a recording lock.
#[inline]
pub(super) fn can_park(sealed: bool, pending: usize, running: impl FnOnce() -> bool) -> bool {
    sealed || (pending == 1 && running())
}

#[derive(Default)]
pub(super) struct Retry {
    // All slots own an Arc throughout finish(). Identity cannot be reused.
    last_timeout: Option<usize>,
}
impl Retry {
    #[inline]
    pub(super) fn timeout(&self, id: usize, proof: impl FnOnce() -> bool) -> Duration {
        if self.last_timeout == Some(id) && proof() {
            Duration::from_millis(8)
        } else {
            Duration::from_millis(1)
        }
    }
    #[inline]
    pub(super) fn observed(&mut self, id: usize, duration: Duration, signalled: bool) {
        self.last_timeout = (!signalled).then_some(id);
        if duration.as_millis() > 1 {
            ARMED.fetch_add(1, Relaxed);
            if signalled {
                SIGNALLED.fetch_add(1, Relaxed);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c31_finish_profile_only() {
        for mode in [None, Some("1"), Some("0"), Some("on"), Some("")] {
            for mask in 0..8 {
                assert_eq!(
                    allowed(mode, mask & 1 != 0, mask & 2 != 0, mask & 4 != 0),
                    mask == 3 && matches!(mode, None | Some("1"))
                );
            }
        }
    }
    #[test]
    fn c31_finish_no_delayed_stealing() {
        assert!(!can_park(false, 2, || panic!("Siblings may be queued")));
        assert!(!can_park(false, 1, || false));
        assert!(can_park(false, 1, || true));
        assert!(can_park(true, 2, || panic!("Already sealed")));
    }
    #[test]
    fn c31_finish_never_delay_first_check_or_next_target() {
        let mut r = Retry::default();
        let short = Duration::from_millis(1);
        assert_eq!(r.timeout(10, || panic!()), short);
        r.observed(10, short, false);
        assert_eq!(r.timeout(10, || true), Duration::from_millis(8));
        assert_eq!(r.timeout(10, || false), short);
        assert_eq!(r.timeout(11, || panic!()), short);
        r.observed(10, Duration::from_millis(8), true);
        assert_eq!(r.timeout(10, || panic!()), short);
    }
    #[test]
    fn c31_finish_deadline_simulation() {
        // Simulated scheduler. Completion notifies at exactly finish_us.
        for finish_us in [1u64, 999, 1000, 1001, 3500, 10000, 249677, 400667] {
            let mut r = Retry::default();
            let (mut now, mut sleeps) = (0u64, 0u64);
            while now < finish_us {
                let d = r.timeout(1, || true);
                now = (now + d.as_micros() as u64).min(finish_us);
                sleeps += 1;
                r.observed(1, d, now == finish_us);
            }
            assert_eq!(now, finish_us);
            assert!(sleeps <= finish_us.div_ceil(1000));
            if finish_us == 400667 {
                assert_eq!(sleeps, 51);
            }
        }
    }
}
