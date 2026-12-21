//! C35: one worker owns the running sums. Readers only move their own
//! cursors. This is telemetry, never used to publish work or signal a fence.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::{Acquire, AcqRel, Relaxed}};

fn selected(raw: Option<&str>) -> bool { raw == Some("1") }

pub(crate) fn enabled() -> bool {
    static ACTIVE: OnceLock<bool> = OnceLock::new();
    *ACTIVE.get_or_init(|| selected(std::env::var("LARP_HNH_C35_CPU").ok().as_deref()))
}

const RUNS: usize = 0;
const DELAY: usize = 1;
const LATE: usize = 2;
const TIME: usize = 3;
const PRESENT: usize = 4;
const OTHER: usize = 5;
const PRESENTS: usize = 6;
const N: usize = 7;

#[repr(align(128))]
struct Bank {
    values: [AtomicU64; N],
    peak: AtomicU64,
}

impl Bank {
    const fn new() -> Self {
        Self { values: [const { AtomicU64::new(0) }; N], peak: AtomicU64::new(0) }
    }
}

pub(crate) struct Meter {
    published: Bank,
    read: Bank,
}

pub(crate) static METER: Meter = Meter::new();

pub(crate) struct Writer<'a> {
    sums: [u64; N],
    owner: &'a Meter,
}

impl Meter {
    const fn new() -> Self { Self { published: Bank::new(), read: Bank::new() } }

    /// The one worker created by started() is the only writer for its lifetime.
    pub(crate) fn writer(&self) -> Writer<'_> {
        Writer { sums: [0; N], owner: self }
    }

    /// Another reporter may have drained this exact interval. Acquire its
    /// cursor before resampling the published total, so a newer cursor can
    /// never subtract from a stale total. The writer never waits for a drain.
    fn delta(&self, index: usize) -> u64 {
        let cursor = &self.read.values[index];
        let mut prev = cursor.load(Acquire);
        loop {
            let at = self.published.values[index].load(Relaxed);
            match cursor.compare_exchange_weak(prev, at, AcqRel, Acquire) {
                Ok(_) => return at.wrapping_sub(prev),
                Err(latest) => prev = latest,
            }
        }
    }

    pub(crate) fn drain(&self) -> [u64; 8] {
        [
            self.delta(RUNS), self.delta(DELAY), self.published.peak.swap(0, Relaxed),
            self.delta(LATE), self.delta(TIME), self.delta(PRESENT),
            self.delta(OTHER), self.delta(PRESENTS),
        ]
    }
}

impl Writer<'_> {
    #[inline]
    fn add(&mut self, field: usize, n: u64) {
        self.sums[field] = self.sums[field].wrapping_add(n);
        self.owner.published.values[field].store(self.sums[field], Relaxed);
    }

    #[inline]
    pub(crate) fn begin(&mut self, delay: u64, late: bool) {
        self.add(RUNS, 1);
        self.add(DELAY, delay);
        // Interval maxima are not additive. Keep the original atomic operation.
        self.owner.published.peak.fetch_max(delay, Relaxed);
        if late { self.add(LATE, 1); }
    }

    #[inline]
    pub(crate) fn elapsed(&mut self, elapsed: u64) {
        self.add(TIME, elapsed);
    }

    #[inline]
    pub(crate) fn classify(&mut self, elapsed: u64, presenting: bool) {
        if presenting {
            self.add(PRESENT, elapsed);
            self.add(PRESENTS, 1);
        } else {
            self.add(OTHER, elapsed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opt_in_exact() {
        assert!(selected(Some("1")));
        for bad in [None, Some(" 1"), Some("1 "), Some("0"), Some("true"), Some("")] {
            assert!(!selected(bad));
        }
        assert_eq!(Meter::new().drain(), [0; 8]);
    }

    #[test]
    fn peak_reset_and_partial_reports() {
        let m = Meter::new();
        let mut w = m.writer();
        w.begin(8_000, false);
        assert_eq!(m.drain(), [1,8_000,8_000,0,0,0,0,0]);
        w.elapsed(4);
        w.classify(4, false);
        w.begin(8_001, true);
        w.elapsed(11);
        w.classify(11, true);
        w.begin(7, false);
        assert_eq!(m.drain(), [2,8_008,8_001,1,15,11,4,1]);
        assert_eq!(m.drain(), [0; 8]);
    }

    #[test]
    fn wraparound_additive() {
        let m = Meter::new();
        let mut w = m.writer();
        w.elapsed(u64::MAX - 2);
        assert_eq!(m.drain()[4], u64::MAX - 2);
        w.elapsed(9);
        assert_eq!(m.drain()[4], 9);
    }

    #[test]
    fn competing_reporters_do_not_lose_or_duplicate_counters() {
        let m = Meter::new();
        let reduce = |mut a: [u64;8], b: [u64;8]| {
            for i in 0..8 {
                a[i] = if i == 2 { a[i].max(b[i]) } else { a[i] + b[i] };
            }
            a
        };
        let readers = std::thread::scope(|s| {
            let pop = || (0..256).map(|_| m.drain()).fold([0;8], reduce);
            let a = s.spawn(pop);
            let b = s.spawn(pop);
            let mut w = m.writer();
            for n in 1..=2048 {
                w.begin(n, n > 1024);
                w.elapsed(2);
                w.classify(2, n % 4 == 0);
            }
            reduce(a.join().unwrap(), b.join().unwrap())
        });
        assert_eq!(reduce(readers, m.drain()), [2048,2048*2049/2,2048,1024,4096,1024,3072,512]);
    }
}
