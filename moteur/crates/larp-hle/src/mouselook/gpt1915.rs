//! Optional camera timing policy, independent of calibration and game data.
//! Do not add a trailing frame, change DPI or discard low-count raw motion.
use std::sync::{
    OnceLock,
    atomic::{AtomicU64, Ordering},
};
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Mode {
    Off,
    Direct,
    Fluide,
}
fn parse(s: Option<&str>) -> Mode {
    match s {
        Some("direct") => Mode::Direct,
        Some("fluide") => Mode::Fluide,
        _ => Mode::Off,
    }
}
fn mode() -> Mode {
    static VALUE: OnceLock<Mode> = OnceLock::new();
    *VALUE.get_or_init(|| {
        let v = std::env::var("HNH_GPT_CAMERA_MODE").or_else(|_| std::env::var("HNH_GPT_CAMERA"));
        parse(v.ok().as_deref())
    })
}
pub(crate) fn enabled() -> bool {
    mode() != Mode::Off
}
pub(crate) fn stick() -> bool {
    mode() == Mode::Fluide
}
pub(super) fn same(last: u64, now: u64, a: u32, b: u32) -> bool {
    let Some(dt) = now.checked_sub(last) else {
        return false;
    };
    if a == 0 || b == 0 {
        dt < 1500
    } else {
        a == b && dt < 50000
    }
}
// Producer and capture reset take the same short latch. A raw packet that
// arrived before a focus/route transition must not cross it after the reset.
static GENERATION: AtomicU64 = AtomicU64::new(1);
pub(super) fn invalidate() {
    GENERATION.fetch_add(1, Ordering::AcqRel);
}
pub(super) fn ticket() -> u64 {
    GENERATION.load(Ordering::Acquire)
}
pub(super) fn current(old: u64, captured: bool) -> bool {
    captured && old == ticket()
}
pub(super) fn look_time(last: u64, now: u64) -> u64 {
    if last == 0 { now } else { last }
}

// Only for the non-native fallback. Keep its transfer curve, shorten the
// low-speed tail and restart velocity at changes of direction. No smoothing
// of the physical pad, positional stick, wheel or one-to-one native aim.
pub(crate) fn filter(v: &mut [f32; 2], d: [i32; 2], gain: f32, dt: f32, idle: u64) -> [f32; 2] {
    if !gain.is_finite()
        || !dt.is_finite()
        || dt <= 0.0
        || idle >= 24000
        || (dt >= 0.050 && d == [0, 0])
    {
        *v = [0.0; 2];
        return [0.0; 2];
    }
    let dt = dt.max(0.001);
    let scale = gain * 0.008 / dt;
    let input = [d[0] as f32 * scale, -(d[1] as f32) * scale];
    if dt >= 0.050 || v[0] * input[0] + v[1] * input[1] < 0.0 {
        *v = [0.0; 2];
    }
    let weight = 1.0 - (-dt / 0.012).exp();
    for i in 0..2 {
        if v[i] * input[i] < 0.0 {
            v[i] = 0.0;
        }
        v[i] += weight * (input[i] - v[i]);
    }
    let norm = v[0].hypot(v[1]);
    if !norm.is_finite() || norm <= 0.001 {
        return [0.0; 2];
    }
    let fade = if idle <= 8000 {
        1.0
    } else {
        (24000 - idle) as f32 / 16000.0
    };
    let size = (0.24 + 0.76 * norm.min(1.0)) * fade;
    [v[0] * size / norm, v[1] * size / norm]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn off_by_default() {
        for k in [None, Some(""), Some("0"), Some("other")] {
            assert_eq!(parse(k), Mode::Off);
        }
        assert_eq!(parse(Some("direct")), Mode::Direct);
        assert_eq!(parse(Some("fluide")), Mode::Fluide);
    }
    #[test]
    fn distinct_ticks_never_replay_motion() {
        for d in [0, 1, 100, 999, 1000, 1499, 1500, 8000, 16000, 26622, 40000] {
            assert!(!same(100, 100 + d, 500, 501));
            assert!(same(100, 100 + d, 500, 500));
        }
        assert!(!same(100, 99, 500, 500));
        assert!(!same(100, 110, u32::MAX, 1));
    }
    #[test]
    fn stable_and_missing_clock_edges() {
        for (a, b) in [(0, 0), (0, 42), (42, 0)] {
            assert!(same(1, 1500, a, b));
            assert!(!same(1, 1501, a, b));
        }
        assert!(same(1, 50000, 42, 42));
        assert!(!same(1, 50001, 42, 42));
    }
    #[test]
    fn capture_and_stale_packets() {
        let old = ticket();
        assert!(!current(old, false));
        invalidate();
        assert!(!current(old, true));
        assert!(current(ticket(), true));
        assert_eq!(look_time(0, 600000), 600000);
        assert_eq!(look_time(998, 300000), 998);
    }
    #[test]
    fn steady_motion_conserves_both_axes() {
        for dt in [8333u64, 16667, 26622, 33333, 50000, 120000] {
            for hz in [125u64, 500, 1000, 4000, 8000] {
                let stream = super::super::LookMotion::new();
                let mut next = 1;
                let mut total = (0, 0);
                let mut applied = (0, 0);
                for i in 1..=64 {
                    let now = i * dt;
                    while next <= now {
                        let dx = if i < 32 { 1 } else { -1 };
                        let dy = (next % 3) as i32 - 1;
                        stream.add(dx, dy, next);
                        total.0 += dx;
                        total.1 += dy;
                        next += 1_000_000 / hz;
                    }
                    let (x, y) = stream.take(now - dt, now).unwrap();
                    applied.0 += x;
                    applied.1 += y;
                    assert_eq!(applied, total);
                    assert_eq!(stream.take(now, now), Some((0, 0)));
                }
            }
        }
    }
    #[test]
    fn stick_reverses_immediately_and_stops() {
        for dt in [0.008, 0.009, 0.016, 0.02662, 0.03333] {
            let mut v = [0.0; 2];
            assert!(filter(&mut v, [40, 0], 0.135, dt, 0)[0] > 0.);
            assert!(filter(&mut v, [-1, 0], 0.135, dt, 0)[0] < 0.);
            assert_eq!(filter(&mut v, [0, 0], 0.135, dt, 24000), [0.0; 2]);
            assert_eq!(v, [0.0; 2]);
        }
    }
    #[test]
    fn gradual_tail_and_radial_limit() {
        let mut v = [0.0; 2];
        let a = filter(&mut v, [32, -32], 0.135, 0.008, 0);
        assert!(a[0] > 0.0 && (a[0] - a[1]).abs() < 1e-6 && a[0].hypot(a[1]) <= 1.00001);
        let mut before = a[0];
        for t in [8000, 16000, 23999, 24000, 40000] {
            let now = filter(&mut v, [0, 0], 0.135, 0.008, t)[0];
            assert!(now <= before);
            before = now;
        }
        assert_eq!(before, 0.0);
    }
    #[test]
    fn no_tail_on_stall_or_invalid_sample() {
        let mut v = [0.8, 0.5];
        assert_eq!(filter(&mut v, [0, 0], 0.135, 0.1, 1000), [0.0; 2]);
        assert_eq!(filter(&mut v, [1, 1], 0.135, f32::NAN, 0), [0.0; 2]);
        let a = filter(&mut v, [i32::MIN, i32::MAX], 0.5, 0.008, 0);
        assert!(a[0].hypot(a[1]) <= 1.00001);
    }
}
