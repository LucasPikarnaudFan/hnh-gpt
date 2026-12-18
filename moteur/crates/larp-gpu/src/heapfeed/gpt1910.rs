//! Per-cut durations for attribution only. Never change cut order or
//! which writers must complete. One aggregation after each pair of waits.
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
static TOTAL: Mutex<[u64; 8]> = Mutex::new([0; 8]);
fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("HNH_GPT_1910_CUT").as_deref() == Ok("1"))
}
pub(super) struct Measure {
    t: Instant,
    ns: [u64; 4],
}
impl Measure {
    pub(super) fn begin() -> Option<Self> {
        on().then(|| Self {
            t: Instant::now(),
            ns: [0; 4],
        })
    }
    pub(super) fn split(&mut self, phase: usize) {
        let now = Instant::now();
        self.ns[phase] += now.duration_since(self.t).as_nanos() as u64;
        self.t = now;
    }
    pub(super) fn finish(mut self) {
        self.split(3);
        let mut total = TOTAL.lock().unwrap_or_else(|e| e.into_inner());
        add(&mut total, self.ns);
    }
}
fn add(total: &mut [u64; 8], ns: [u64; 4]) {
    total[0] += 1;
    for (i, n) in ns.iter().enumerate() {
        total[i + 1] += n
    }
    let sum = ns.iter().sum::<u64>();
    total[5] += u64::from(sum >= 300_000);
    total[6] += u64::from(sum >= 1_000_000);
    total[7] = total[7].max(sum);
}
pub(crate) fn report() {
    if on() {
        let v = std::mem::take(&mut *TOTAL.lock().unwrap_or_else(|e| e.into_inner()));
        tracing::info!("hnh gpt1910 cut metrics={:?}", v);
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn split_preserves_time_and_thresholds() {
        let mut t = [0; 8];
        super::add(&mut t, [0, 100, 200, 300]);
        super::add(&mut t, [300_000, 0, 0, 0]);
        super::add(&mut t, [0, 0, 600_000, 400_000]);
        assert_eq!(t, [3, 300000, 100, 600200, 400300, 2, 1, 1000000]);
    }
}
