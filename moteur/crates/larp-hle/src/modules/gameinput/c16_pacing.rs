//! C16. Interval between fresh camera drains. No coordinates or input content.
//! The caller already serializes the camera drains. Never wait for reporting.
use super::c16_durees::Compteur;
use std::sync::{
    Mutex, OnceLock,
    atomic::{AtomicU64, Ordering},
};
use std::time::Duration;

#[derive(Default)]
struct Pace {
    previous: Option<u64>,
    step: Option<u64>,
    epoch: u64,
    gap: Compteur,
    jitter: Compteur,
}
impl Pace {
    fn drain(&mut self, us: u64, epoch: u64) {
        let old = self.previous.replace(us);
        if self.epoch != epoch {
            self.epoch = epoch;
            self.step = None;
            return;
        }
        let Some(delta) = old.and_then(|t| us.checked_sub(t)) else {
            self.step = None;
            return;
        };
        self.gap.duree(Duration::from_micros(delta));
        if let Some(last) = self.step.replace(delta) {
            self.jitter
                .duree(Duration::from_micros(delta.abs_diff(last)));
        }
    }
}

pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("HNH_GPT_PACING_CAMERA").as_deref() == Ok("1"))
}

static STATE: OnceLock<Mutex<Pace>> = OnceLock::new();
static EPOCH: AtomicU64 = AtomicU64::new(0);
static SKIP: AtomicU64 = AtomicU64::new(0);
static REJECTED: AtomicU64 = AtomicU64::new(0);
pub(crate) fn rejected() {
    if enabled() {
        REJECTED.fetch_add(1, Ordering::Relaxed);
        reset();
    }
}

pub(crate) fn reset() {
    if enabled() {
        EPOCH.fetch_add(1, Ordering::Relaxed);
    }
}
pub(crate) fn drain(us: u64) {
    if !enabled() {
        return;
    }
    let state = STATE.get_or_init(Mutex::default);
    if let Ok(mut p) = state.try_lock() {
        p.drain(us, EPOCH.load(Ordering::Relaxed));
    } else {
        SKIP.fetch_add(1, Ordering::Relaxed);
        reset();
    }
}

pub(super) fn report() {
    let Some(state) = STATE.get() else { return };
    let Ok(mut p) = state.try_lock() else { return };
    if !p.gap.suffisant() || !p.jitter.suffisant() {
        return;
    }
    let a = p.gap.clore();
    let b = p.jitter.clore();
    let skips = SKIP.swap(0, Ordering::Relaxed);
    let rejected = REJECTED.swap(0, Ordering::Relaxed);
    drop(p);
    #[cfg(not(test))]
    tracing::info!(
        n=a.n_durees, total_ns=?a.somme_ns, peak_ns=?a.max_ns, bins=?a.hist_ns,
        steps=b.n_durees, step_ns=?b.somme_ns, step_peak_ns=?b.max_ns, step_bins=?b.hist_ns,
        skipped=skips, rejected=rejected, saturated=a.sature || b.sature, "hnh c16 camera drain aggregate"
    );
    #[cfg(test)]
    let _ = (a, b, skips, rejected);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn focus_and_clock_reversal_split_series() {
        let mut p = Pace::default();
        for (t, e) in [
            (0, 0),
            (16000, 0),
            (40000, 0),
            (3_000_000, 1),
            (3_016_000, 1),
            (30, 1),
            (40, 1),
        ] {
            p.drain(t, e);
        }
        let a = p.gap.clore();
        let b = p.jitter.clore();
        assert_eq!(
            (a.n_durees, a.max_ns, a.somme_ns),
            (4, 24_000_000, 56_010_000)
        );
        assert_eq!((b.n_durees, b.somme_ns), (1, 8_000_000));
    }
    #[test]
    fn cadence_across_reports_keeps_real_stalls() {
        let mut p = Pace::default();
        for t in [10, 10010, 20010] {
            p.drain(t, 1);
        }
        assert_eq!(p.gap.clore().n_durees, 2);
        assert_eq!(p.jitter.clore().max_ns, 0);
        p.drain(120010, 1);
        assert_eq!(p.gap.clore().max_ns, 100_000_000);
        assert_eq!(p.jitter.clore().max_ns, 90_000_000);
    }
}
