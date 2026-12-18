//! Optional sample of CPU-side submission intervals. No fences, waits,
//! per-command hooks, resource contents or addresses leave the submission.
use crate::submitzones::Place;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
const N: usize = Place::Sync as usize + 1 + 6;
#[derive(Default)]
struct Sum {
    all: u64,
    count: u64,
    lists: u64,
    time: [u64; N],
}
static TOTAL: Mutex<Sum> = Mutex::new(Sum {
    all: 0,
    count: 0,
    lists: 0,
    time: [0; N],
});
static STEP: OnceLock<u32> = OnceLock::new();
fn frequency() -> u32 {
    *STEP.get_or_init(|| {
        std::env::var("HNH_GPT_197_STAGES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0u32)
            .min(1024)
    })
}
thread_local! {static TICK:std::cell::Cell<u32>=const{std::cell::Cell::new(0x5EED197)};}
pub(super) struct Sample {
    time: [u64; N],
    from: Instant,
    index: usize,
    lists: u64,
}
impl Sample {
    #[inline]
    pub(super) fn begin(lists: usize) -> Option<Self> {
        let n = frequency();
        if n == 0 {
            return None;
        }
        let yes = TICK.with(|t| {
            let x = t.get().wrapping_mul(1664525).wrapping_add(1013904223);
            t.set(x);
            (x >> 8) % n == 0
        });
        if !yes {
            return None;
        }
        Some(Self {
            time: [0; N],
            from: Instant::now(),
            index: Place::Lock as usize,
            lists: lists as u64,
        })
    }
    #[inline]
    pub(super) fn advance(&mut self, place: Place) {
        self.cut(Instant::now(), place as usize)
    }
    #[inline]
    pub(super) fn detail(&mut self, stage: usize) {
        self.cut(Instant::now(), Place::Sync as usize + 1 + stage)
    }
    fn cut(&mut self, now: Instant, index: usize) {
        self.time[self.index] += now.saturating_duration_since(self.from).as_nanos() as u64;
        self.from = now;
        self.index = index;
    }
}
impl Drop for Sample {
    fn drop(&mut self) {
        self.advance(Place::Lock);
        let mut sum = TOTAL.lock().unwrap_or_else(|e| e.into_inner());
        sum.count += 1;
        sum.lists += self.lists;
        for (i, &ns) in self.time.iter().enumerate() {
            sum.time[i] += ns;
            sum.all += ns;
        }
    }
}
pub(super) fn line() {
    if frequency() == 0 {
        return;
    }
    let s = std::mem::take(&mut *TOTAL.lock().unwrap_or_else(|e| e.into_inner()));
    if s.count > 0 {
        tracing::info!(
            "hnh gpt197 stages samples={} lists={} ns={} stages={:?}",
            s.count,
            s.lists,
            s.all,
            s.time
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gpt197_conserves_time_when_stages_recur() {
        let t = Instant::now();
        let mut s = std::mem::ManuallyDrop::new(Sample {
            time: [0; N],
            from: t,
            index: 0,
            lists: 1,
        });
        for (n, next) in [(1, 6), (4, 7), (9, 6), (15, 10)] {
            s.cut(t + std::time::Duration::from_nanos(n), next)
        }
        assert_eq!(s.time.iter().sum::<u64>(), 15);
        assert_eq!(s.time[6], 9);
        assert_eq!(s.time[7], 5);
    }
}
pub(super) fn pool() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("HNH_GPT_197_POOL").as_deref() == Ok("1"))
}
