//! One transient marker per merged device. Empty initial state is excluded.
//! Never classify a replaced state as having been read. No input values.
use super::c16_durees::Compteur;
#[cfg(test)]
use std::time::Duration;
use std::time::Instant;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
static EPOCH: AtomicU64 = AtomicU64::new(1);
static PAUSED: AtomicBool = AtomicBool::new(false);
pub(super) fn invalidate() {
    EPOCH.fetch_add(1, Ordering::AcqRel);
}
pub(super) fn generation() -> u64 {
    EPOCH.load(Ordering::Acquire)
}
pub(super) fn paused(on: bool) {
    if PAUSED.load(Ordering::Relaxed) != on && PAUSED.swap(on, Ordering::AcqRel) != on {
        invalidate();
    }
}
#[derive(Default)]
pub(super) struct Delivery {
    newest: Option<(u64, Instant, u64)>,
    invalidated: u64,
    first: Compteur,
    superseded: u64,
}
impl Delivery {
    pub(super) fn published(&mut self, seq: u64, at: Instant) {
        let current = generation();
        self.check_epoch(current);
        if self.newest.replace((seq, at, current)).is_some() {
            self.superseded = self.superseded.saturating_add(1);
        }
    }
    fn check_epoch(&mut self, current: u64) {
        if self.newest.is_some_and(|(_, _, e)| e != current) {
            self.invalidated = self.invalidated.saturating_add(1);
            self.newest = None;
        }
    }
    pub(super) fn read(&mut self, seq: u64, at: Instant) {
        self.check_epoch(generation());
        if let Some((wanted, start, _)) = self.newest
            && wanted == seq
            && let Some(elapsed) = at.checked_duration_since(start)
        {
            self.newest = None;
            self.first.duree(elapsed);
        }
    }
    pub(super) fn take_ready(&mut self) -> Option<Self> {
        if self.first.suffisant() {
            Some(self.close())
        } else {
            None
        }
    }
    fn close(&mut self) -> Self {
        let mut finished = std::mem::take(self);
        self.newest = finished.newest.take();
        finished
    }
    pub(super) fn report(mut self, route: &'static str) {
        let a = self.first.clore();
        #[cfg(not(test))]
        tracing::info!(
            route=route, n=a.n_durees, total_ns=?a.somme_ns, peak_ns=?a.max_ns,
            bins=?a.hist_ns, replaced=self.superseded, invalidated=self.invalidated, saturated=a.sature,
            "hnh c16 published to first current read"
        );
        #[cfg(test)]
        let _ = (a, route);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn context_change_discards_the_old_marker() {
        let mut d = Delivery::default();
        let t = Instant::now();
        d.published(1, t);
        d.check_epoch(generation().wrapping_add(1));
        d.read(1, t);
        assert_eq!(d.first.clore().n_durees, 0);
        assert_eq!(d.invalidated, 1);
        d.published(2, t);
        d.read(2, t);
        assert_eq!(d.first.clore().n_durees, 1);
    }
    #[test]
    fn sparse_windows_keep_replacements_and_pending_state() {
        let mut d = Delivery::default();
        let t = Instant::now();
        d.published(0, t);
        for seq in 1..=16 {
            assert!(d.take_ready().is_none());
            d.published(seq, t);
            d.read(seq, t);
        }
        d.published(17, t);
        let mut emitted = d.take_ready().unwrap();
        assert_eq!(emitted.superseded, 1);
        assert_eq!(emitted.first.clore().n_durees, 16);
        d.read(17, t);
        assert_eq!(d.first.clore().n_durees, 1);
    }
    #[test]
    fn only_a_matching_successful_current_read_is_associated() {
        let mut d = Delivery::default();
        let t = Instant::now();
        d.published(1, t);
        d.published(2, t + Duration::from_millis(8));
        d.read(1, t + Duration::from_millis(10));
        d.read(2, t);
        let mut first = d.close();
        assert_eq!(first.superseded, 1);
        assert_eq!(first.first.clore().n_durees, 0);
        d.read(2, t + Duration::from_millis(15));
        d.read(2, t + Duration::from_millis(50));
        let b = d.first.clore();
        assert_eq!((b.n_durees, b.somme_ns), (1, 7_000_000));
    }
}
