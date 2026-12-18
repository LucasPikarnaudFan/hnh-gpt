//! Optional wall times for the host presentation path. One line for
//! an operation taking >=8ms. No frame pixels, resource IDs or addresses.
use std::sync::OnceLock;
use std::time::Instant;
const SLOW_NS: u64 = 8_000_000;
pub(crate) struct Span {
    since: Instant,
    ns: [u64; 12],
    index: usize,
    frame: u64,
    outer: bool,
}
impl Span {
    #[inline]
    pub(crate) fn begin(frame: u64, outer: bool) -> Option<Self> {
        static ON: OnceLock<bool> = OnceLock::new();
        if !*ON.get_or_init(|| std::env::var("HNH_GPT_1911_PRESENT").as_deref() == Ok("1")) {
            return None;
        }
        Some(Self {
            since: Instant::now(),
            ns: [0; 12],
            index: 0,
            frame,
            outer,
        })
    }
    fn split(&mut self, now: Instant, index: usize) {
        self.ns[self.index] += now.saturating_duration_since(self.since).as_nanos() as u64;
        self.since = now;
        self.index = index;
    }
    #[inline]
    pub(crate) fn to(&mut self, index: usize) {
        self.split(Instant::now(), index)
    }
    fn slow(&self) -> Option<u64> {
        let n = self.ns.iter().sum::<u64>();
        (n >= SLOW_NS).then_some(n)
    }
}
impl Drop for Span {
    fn drop(&mut self) {
        self.to(0);
        if let Some(total) = self.slow() {
            tracing::info!(
                "hnh gpt1911 present frame={} outer={} ns={} stages={:?}",
                self.frame,
                u8::from(self.outer),
                total,
                self.ns
            );
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_bound_and_early_return() {
        let t = Instant::now();
        let mut s = std::mem::ManuallyDrop::new(Span {
            since: t,
            ns: [0; 12],
            index: 0,
            frame: 1,
            outer: false,
        });
        s.split(t + std::time::Duration::from_nanos(SLOW_NS - 1), 3);
        assert_eq!(s.slow(), None);
        s.split(t + std::time::Duration::from_nanos(SLOW_NS), 0);
        assert_eq!(s.slow(), Some(SLOW_NS));
        assert_eq!(s.ns[3], 1);
    }
    #[test]
    fn branch_skips_and_preserves_every_nanosecond() {
        let t = Instant::now();
        let mut s = std::mem::ManuallyDrop::new(Span {
            since: t,
            ns: [0; 12],
            index: 0,
            frame: 2,
            outer: true,
        });
        for (i, stage) in [1, 2, 6, 9, 10, 11, 0].into_iter().enumerate() {
            s.split(
                t + std::time::Duration::from_millis(2 * (i as u64 + 1)),
                stage,
            );
        }
        assert_eq!(s.slow(), Some(14_000_000));
        assert_eq!(s.ns[10], 2_000_000);
        assert_eq!(s.ns[3..6], [0; 3]);
    }
}
