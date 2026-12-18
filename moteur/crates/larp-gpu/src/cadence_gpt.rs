//! Same CPU interval for both Reflex backends, independent of driver IDs.
//! Never extrapolate this interval to the scanout or to a physical keypress.
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

pub(crate) fn trial() -> bool {
    static TRIAL: OnceLock<bool> = OnceLock::new();
    *TRIAL.get_or_init(|| std::env::var("LARP_HNH_SL_PRESENT").as_deref() == Ok("1"))
}

pub(crate) fn eligible(sl: bool, enabled: bool, fg: bool, xe: bool, warp: bool) -> bool {
    (!sl || enabled) && !(fg || xe || warp)
}

#[derive(Default, Debug)]
pub(crate) struct Counts {
    pub samples: u64,
    pub sum_us: u64,
    pub peak_us: u64,
    pub deferred: u64,
    pub slow: u64,
}

struct Meter {
    starts: [(u64, Option<Instant>); 128],
    counts: Counts,
}

impl Meter {
    const fn new() -> Self {
        Self {
            starts: [(0, None); 128],
            counts: Counts { samples: 0, sum_us: 0, peak_us: 0, deferred: 0, slow: 0 },
        }
    }

    fn start(&mut self, frame: u64, now: Instant) {
        let slot = &mut self.starts[frame as usize % 128];
        if frame > slot.0 {
            *slot = (frame, Some(now));
        }
    }

    fn end(&mut self, frame: u64, now: Instant) {
        let slot = &mut self.starts[frame as usize % 128];
        if frame == slot.0 && let Some(start) = slot.1.take()
            && let Some(dt) = now.checked_duration_since(start)
        {
            let us = dt.as_micros() as u64;
            self.counts.samples += 1;
            self.counts.sum_us += us;
            self.counts.peak_us = self.counts.peak_us.max(us);
            self.counts.slow += u64::from(us > 100_000);
        }
    }
}

fn meter() -> std::sync::MutexGuard<'static, Meter> {
    static METER: Mutex<Meter> = Mutex::new(Meter::new());
    METER.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn read(frame: u64) {
    let now = Instant::now();
    meter().start(frame, now);
}

pub(crate) fn presented(frame: u64) {
    let now = Instant::now();
    meter().end(frame, now);
}

pub(crate) fn deferred() {
    meter().counts.deferred += 1;
}

pub(crate) fn snapshot() -> Counts {
    std::mem::take(&mut meter().counts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn idle_only() {
        for mask in 0..32 {
            let b = |v| mask & v != 0;
            assert_eq!(eligible(b(1), b(2), b(4), b(8), b(16)), matches!(mask, 0 | 2 | 3));
        }
        assert!(!trial() || std::env::var("LARP_HNH_SL_PRESENT").as_deref() == Ok("1"));
    }

    #[test]
    fn pair_only_once_and_keep_long_frames() {
        let mut m = Meter::new();
        let now = Instant::now();
        m.start(1, now);
        m.start(1, now + Duration::from_millis(1));
        m.start(2, now);
        m.end(2, now + Duration::from_millis(20));
        m.end(1, now + Duration::from_millis(1757));
        m.end(1, now + Duration::from_secs(2));
        m.end(3, now);
        assert_eq!((m.counts.samples, m.counts.sum_us, m.counts.peak_us, m.counts.slow), (2, 1777000, 1757000, 1));
    }

    #[test]
    fn no_cross_pair_on_wrap_or_period_boundary() {
        let now = Instant::now();
        let mut m = Meter::new();
        m.start(5, now);
        m.start(133, now);
        m.end(5, now);
        assert_eq!(m.counts.samples, 0);
        m.end(133, now);
        assert_eq!(m.counts.samples, 1);
        read(3);
        deferred();
        assert_eq!(snapshot().deferred, 1);
        presented(3);
        assert_eq!(snapshot().samples, 1);
        assert_eq!(snapshot().samples, 0);
    }
}

pub(crate) fn force_direct() -> bool {
    static DIRECT: OnceLock<bool> = OnceLock::new();
    *DIRECT.get_or_init(|| std::env::var("LARP_HNH_DIRECT_PRESENT").as_deref()==Ok("1"))
}
