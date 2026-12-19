//! Same-thread submission timing. No synchronization with the worker or the
//! device. Counts are separate from the existing displayed-frame intervals.
use super::c30_split::{Split, Window};
use std::{cell::RefCell, sync::OnceLock, time::Instant};

#[derive(Default)]
struct Frame {
    start: u64,
    exit: Option<u64>,
    first: Option<u64>,
    last: Option<u64>,
    calls: u64,
    split: Option<Split>,
}

#[derive(Default, Debug)]
struct Samples {
    n: u64,
    calls: u64,
    missing: u64,
    invalid: u64,
    slow: u64,
    parts: [u64; 4],
    max_gap: u64,
    split: Window,
}

impl Frame {
    fn new(start: u64) -> Self {
        Self {
            start,
            ..Self::default()
        }
    }
    fn execute(&mut self, now: u64) {
        if self.exit.is_some() {
            self.first.get_or_insert(now);
            self.last = Some(now);
            self.calls += 1;
            if let Some(s) = self.split.as_mut() {
                s.enter(now);
            }
        }
    }
    fn finish(self, now: u64, out: &mut Samples) {
        let (Some(exit), Some(first), Some(last)) = (self.exit, self.first, self.last) else {
            out.missing += 1;
            return;
        };
        if !(self.start <= exit && exit <= first && first <= last && last <= now) {
            out.invalid += 1;
            return;
        }
        let parts = [exit - self.start, first - exit, last - first, now - last];
        for (total, value) in out.parts.iter_mut().zip(parts) {
            *total += value;
        }
        out.n += 1;
        out.calls += self.calls;
        out.max_gap = out.max_gap.max(first - exit);
        out.slow += u64::from(now - self.start >= 100_000);
        if let Some(s) = self.split {
            s.finish(
                [self.start, exit, first, last, now],
                self.calls,
                &mut out.split,
            );
        }
    }
}

#[derive(Default)]
struct Tracker {
    serial: u64,
    current: Option<Frame>,
    samples: Samples,
    since: Option<u64>,
}

impl Tracker {
    fn begin(&mut self, now: u64) -> Option<Samples> {
        self.serial = self.serial.wrapping_add(1);
        if let Some(frame) = self.current.replace(Frame::new(now)) {
            frame.finish(now, &mut self.samples);
        }
        let since = self.since.get_or_insert(now);
        if now.saturating_sub(*since) < 5_000_000 {
            return None;
        }
        *since = now;
        Some(std::mem::take(&mut self.samples))
    }
}

thread_local! {
    static LOCAL: RefCell<Tracker> = RefCell::new(Tracker::default());
    // Process-local sequence only, never an OS thread ID.
    static STREAM: u64 = {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        NEXT.fetch_add(1, Ordering::Relaxed)
    };
}
fn detailed() -> bool {
    static D: OnceLock<bool> = OnceLock::new();
    *D.get_or_init(|| std::env::var("HNH_GPT_1930_RC2_SPLIT").as_deref() == Ok("1"))
}
fn clock() -> Option<&'static Instant> {
    static T: OnceLock<Option<Instant>> = OnceLock::new();
    T.get_or_init(|| {
        let on = detailed() || std::env::var("HNH_GPT_1930_TIMING").as_deref() == Ok("1");
        tracing::info!("hnh c30 timing enabled={}", on);
        tracing::info!("hnh c30 split enabled={}", detailed());
        on.then(Instant::now)
    })
    .as_ref()
}
#[inline]
pub(super) fn execute() -> Option<Execute> {
    let t = clock()?;
    LOCAL
        .try_with(|local| {
            let mut state = local.try_borrow_mut().ok()?;
            let serial = state.serial;
            let f = state.current.as_mut()?;
            f.exit?;
            f.execute(t.elapsed().as_micros() as u64);
            f.split.as_ref().map(|_| Execute(t, serial))
        })
        .ok()
        .flatten()
}
#[must_use]
pub(super) struct Execute(&'static Instant, u64);
impl Drop for Execute {
    fn drop(&mut self) {
        let end = self.0.elapsed().as_micros() as u64;
        let _ = LOCAL.try_with(|local| {
            if let Ok(mut tracker) = local.try_borrow_mut()
                && tracker.serial == self.1
                && let Some(f) = tracker.current.as_mut()
                && let Some(s) = f.split.as_mut()
            {
                s.leave(end);
            }
        });
    }
}
pub(super) struct Present(&'static Instant, u64);
pub(super) fn present() -> Option<Present> {
    let t = clock()?;
    let now = t.elapsed().as_micros() as u64;
    let (serial, report) = LOCAL
        .try_with(|local| {
            let mut tracker = local.try_borrow_mut().ok()?;
            let result = tracker.begin(now);
            if detailed()
                && let Some(f) = tracker.current.as_mut()
            {
                f.split = Some(Split::default());
            }
            Some((tracker.serial, result))
        })
        .ok()
        .flatten()?;
    if let Some(s) = report {
        tracing::info!(
            "hnh c30 circuit frames={} calls={} missing={} invalid={} ge100={} present_us={} gap_us={} span_us={} tail_us={} max_gap_us={}",
            s.n,
            s.calls,
            s.missing,
            s.invalid,
            s.slow,
            s.parts[0],
            s.parts[1],
            s.parts[2],
            s.parts[3],
            s.max_gap
        );
        if detailed() {
            let stream = STREAM.with(|id| *id);
            tracing::info!("{}", Detail(&s, now, stream))
        }
    }
    Some(Present(t, serial))
}
struct Detail<'a>(&'a Samples, u64, u64);
impl std::fmt::Display for Detail<'_> {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Detail(s, now, stream) = self;
        let v = &s.split;
        write!(
            fmt,
            "hnh c30 split end_us={} frames={} calls={} rejected={} missing={} invalid={} wall_us={} present_us={} before_us={} inside_us={} between_us={} after_us={} over60={} over30={} ge100={} peak_us={} max_between_us={} max_call_us={} ranks={:?} work={:?} gaps={:?} stream={}",
            now,
            v.frames,
            v.calls,
            v.rejected,
            s.missing,
            s.invalid,
            v.wall,
            v.present,
            v.before,
            v.inside,
            v.between,
            v.after,
            v.over_60,
            v.over_30,
            v.ge100,
            v.peak,
            v.worst_between,
            v.worst_call,
            v.counts,
            v.by_rank,
            v.gaps,
            stream
        )
    }
}
impl Drop for Present {
    fn drop(&mut self) {
        let end = self.0.elapsed().as_micros() as u64;
        let _ = LOCAL.try_with(|local| {
            if let Ok(mut state) = local.try_borrow_mut()
                && state.serial == self.1
                && let Some(f) = state.current.as_mut()
            {
                f.exit = Some(end);
            }
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c30_timing_nested_present_cannot_close_a_different_frame() {
        std::thread::spawn(|| {
            static T: OnceLock<Instant> = OnceLock::new();
            let t = T.get_or_init(Instant::now);
            LOCAL.with(|s| {
                let mut v = s.borrow_mut();
                v.begin(0);
                v.begin(0);
            });
            drop(Present(t, 1));
            LOCAL.with(|s| {
                let v = s.borrow();
                assert!(v.current.as_ref().unwrap().exit.is_none());
                assert_eq!(v.samples.missing, 1);
            });
            drop(Present(t, 2));
            LOCAL.with(|s| assert!(s.borrow().current.as_ref().unwrap().exit.is_some()));
        })
        .join()
        .unwrap();
    }

    #[test]
    fn c30_timing_live_guard_opt_in_and_return() {
        std::thread::spawn(|| {
            let split = std::env::var("HNH_GPT_1930_RC2_SPLIT").as_deref() == Ok("1");
            let timing = split || std::env::var("HNH_GPT_1930_TIMING").as_deref() == Ok("1");
            assert_eq!(detailed(), split);
            assert!(execute().is_none());
            let first = present();
            assert_eq!(first.is_some(), timing);
            assert!(execute().is_none());
            drop(first);
            let guard = execute();
            assert_eq!(guard.is_some(), split);
            drop(guard);
            let _next = present();
            LOCAL.with(|v| {
                let state = v.borrow();
                let samples = &state.samples;
                assert_eq!(samples.n, u64::from(timing));
                assert_eq!(samples.split.frames, u64::from(split));
                assert_eq!(samples.split.rejected, 0);
                if split {
                    assert_eq!(samples.split.wall, samples.parts.iter().sum::<u64>());
                }
            });
        })
        .join()
        .unwrap();
    }

    #[test]
    fn c30_timing_split_conserves_both_legacy_and_detail() {
        let mut f = Frame::new(0);
        f.split = Some(Split::default());
        f.execute(2);
        f.exit = Some(500);
        f.execute(700);
        f.split.as_mut().unwrap().leave(1200);
        f.execute(2200);
        f.split.as_mut().unwrap().leave(2300);
        let mut samples = Samples::default();
        f.finish(4000, &mut samples);
        assert_eq!(samples.parts, [500, 200, 1500, 1800]);
        let s = &samples.split;
        assert_eq!((s.inside, s.between, s.after), (600, 1000, 1700));
        assert_eq!(s.wall, samples.parts.iter().sum::<u64>());
        println!("{}", Detail(&samples, 4000, 1));
    }
    #[test]
    fn c30_timing_covers_exact_interval_without_double_counting() {
        let mut t = Tracker::default();
        for n in 0..100 {
            let at = n * 25000;
            assert!(t.begin(at).is_none());
            let f = t.current.as_mut().unwrap();
            f.execute(at + 2);
            f.exit = Some(at + 2500);
            f.execute(at + 8500);
            f.execute(at + 15000);
            f.execute(at + 21000);
        }
        t.begin(2_500_000);
        assert_eq!(t.samples.n, 100);
        assert_eq!(t.samples.parts, [250_000, 600_000, 1_250_000, 400_000]);
        assert_eq!(t.samples.max_gap, 6000);
        assert_eq!(t.samples.calls, 300);
        assert_eq!(t.samples.slow, 0);
    }
    #[test]
    fn c30_timing_records_stalls_and_excludes_incomplete_frames() {
        let mut t = Tracker::default();
        t.begin(0);
        t.begin(10);
        let f = t.current.as_mut().unwrap();
        f.exit = Some(20);
        f.execute(19);
        t.begin(21);
        let f = t.current.as_mut().unwrap();
        f.exit = Some(100);
        f.execute(123456);
        let got = t.begin(5_000_000).unwrap();
        assert_eq!((got.n, got.missing, got.invalid, got.slow), (1, 1, 1, 1));
        assert_eq!(got.parts.iter().sum::<u64>(), 5_000_000 - 21);
        assert_eq!(got.parts[2], 0);
        assert_eq!(t.samples.n, 0);
        assert!(t.begin(5_000_001).is_none());
        assert_eq!(t.samples.missing, 1);
    }
}
