//! C21 v1, local presentation adapter. Source handles and plane borrows
//! never outlive Host::present. No access to resources from diagnostics.
use smallvec::SmallVec;
use std::{
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::Instant,
};
fn flag(k: &str) -> bool {
    std::env::var(k).as_deref() == Ok("1")
}
pub(super) fn stack() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| flag("LARP_HNH_C21_PLANES"))
}
/// The exact same iterator feeds the old Vec or an inline buffer. Keep
/// lifetime and order through both the generator and the compositor.
pub(super) enum Planes<T> {
    Original(Vec<T>),
    Inline(SmallVec<[T; 4]>),
}
impl<T> Planes<T> {
    pub(super) fn new(it: impl Iterator<Item = T>, inline: bool) -> Self {
        if inline {
            Self::Inline(it.collect())
        } else {
            Self::Original(it.collect())
        }
    }
    pub(super) fn slice(&self) -> &[T] {
        match self {
            Self::Inline(s) => s.as_slice(),
            Self::Original(v) => v.as_slice(),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Shape {
    dispatch: [u32; 4],
    source: [u32; 2],
    surface: [u32; 2],
    format: i32,
    route: u8,
    owner: u8,
}
#[derive(Clone, Copy, Debug, Default)]
struct Event {
    frame: u64,
    delta_us: u64,
    epoch: u64,
    layer_count: usize,
}
const N: usize = 16;
// One ring per presenter, protected by the existing presenter mutex.
// Local monotonic time only. Neither display times nor GPU durations.
#[derive(Default)]
pub(super) struct Trace {
    epoch: u64,
    last: Option<Shape>,
    at: Option<Instant>,
    ring: [Event; N],
    pos: usize,
    count: usize,
    future: u8,
    captures: u32,
    lost: u64,
    prev: u64,
    peak: u64,
    buckets: [u64; 5],
}
static GENERATION: AtomicU64 = AtomicU64::new(1);
fn bucket(dt: u64) -> usize {
    match dt {
        0..=16666 => 0,
        16667..=33333 => 1,
        33334..=49999 => 2,
        50000..=99999 => 3,
        _ => 4,
    }
}
impl Trace {
    pub(super) fn create() -> Option<Box<Self>> {
        flag("LARP_HNH_C21_TIMELINE").then(|| Box::new(Self::default()))
    }
    fn push(&mut self, frame: u64, shape: Shape, layer_count: usize, now: Instant) -> bool {
        let changed = self.last != Some(shape);
        if changed {
            self.epoch = GENERATION.fetch_add(1, Relaxed);
            self.last = Some(shape);
        }
        let contiguous = self.prev.checked_add(1) == Some(frame);
        if !contiguous && self.prev != 0 {
            self.lost += frame.saturating_sub(self.prev).saturating_sub(1).max(1);
        }
        self.prev = frame;
        let dt = self
            .at
            .replace(now)
            .filter(|_| contiguous)
            .map_or(0, |t| now.saturating_duration_since(t).as_micros() as u64);
        if dt != 0 {
            self.peak = self.peak.max(dt);
            self.buckets[bucket(dt)] += 1;
        }
        self.ring[self.pos] = Event {
            frame,
            delta_us: dt,
            epoch: self.epoch,
            layer_count,
        };
        self.pos = (self.pos + 1) % N;
        self.count = (self.count + 1).min(N);
        // Keep 4 following observations. Output at most 12 windows per presenter.
        if self.future != 0 {
            self.future -= 1;
            if self.future == 0 {
                self.captures += 1;
                return true;
            }
        } else if self.captures < 12
            && (dt >= 50000
                || (dt >= 33334 && self.captures < 6)
                || (dt >= 16667 && self.captures < 2))
        {
            self.future = 4;
        }
        false
    }
    fn ordered(&self) -> impl Iterator<Item = &Event> {
        (0..self.count).map(|i| &self.ring[(self.pos + N - self.count + i) % N])
    }
}
pub(super) fn observe(p: &mut super::Presenter, frame: u64, owner: u8, n: usize) {
    let Some(t) = &mut p.c21_trace else { return };
    let route = p
        .hybrid
        .as_ref()
        .map_or(0, |v| if v.needs_copy() { 1 } else { 2 });
    let shape = Shape {
        dispatch: crate::dlss::dispatch_sizes().unwrap_or_default(),
        source: p.src,
        surface: [p.width, p.height],
        format: p.format.0,
        route,
        owner,
    };
    let change = t.last != Some(shape);
    let sample = t.push(frame, shape, n, Instant::now());
    if change || frame % 240 == 0 {
        tracing::info!(frame,epoch=t.epoch,?shape,lost=t.lost,buckets=?t.buckets,peak_us=t.peak,"hnh c21 presentation v1");
    }
    if sample {
        let mut rows = [(0u64, 0u64, 0u64, 0usize); N];
        for (r, e) in rows.iter_mut().zip(t.ordered()) {
            *r = (e.frame, e.delta_us, e.epoch, e.layer_count);
        }
        tracing::info!(frame,events=?&rows[..t.count],"hnh c21 source present window");
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stack_order_and_fallback() {
        for n in 0..65 {
            let a = Planes::new((0..n).filter(|v| v % 3 != 1), false);
            let b = Planes::new((0..n).filter(|v| v % 3 != 1), true);
            assert_eq!(a.slice(), b.slice());
            if n <= 4
                && let Planes::Inline(s) = &b
            {
                assert!(!s.spilled());
            }
        }
    }
    #[test]
    fn source_identity_and_discontinuity() {
        let mut t = Trace::default();
        let now = Instant::now();
        for f in 1..=128 {
            t.push(
                f,
                Shape::default(),
                0,
                now + std::time::Duration::from_millis(20 * f),
            );
        }
        assert_eq!(t.ordered().next().unwrap().frame, 113);
        assert_eq!(t.buckets, [0, 127, 0, 0, 0]);
        assert_eq!(t.captures, 2);
        let epoch = t.epoch;
        t.push(
            131,
            Shape {
                route: 2,
                ..Default::default()
            },
            1,
            now + std::time::Duration::from_millis(3120),
        );
        assert!(t.epoch > epoch);
        assert_eq!(t.lost, 2);
        assert_eq!(t.ordered().last().unwrap().delta_us, 0);
        assert_eq!(t.buckets[4], 0);
    }
    #[test]
    fn trigger_edges() {
        assert_eq!(
            [16666, 16667, 33333, 33334, 49999, 50000, 99999, 100000].map(bucket),
            [0, 1, 1, 2, 2, 3, 3, 4]
        );
    }
}
