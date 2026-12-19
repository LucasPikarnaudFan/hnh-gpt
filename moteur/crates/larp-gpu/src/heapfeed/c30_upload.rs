//! Batch only telemetry for the mapped feed. FEED already serializes
//! announcements and cuts. No new lock, atomic success flag or payload.
use super::{EVENTS, Event};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

#[derive(Default)]
pub(super) struct Meter {
    events: [u64; EVENTS * 2],
    decisions: [u64; 6],
}

fn select(request: Option<&str>, upload: bool) -> Option<Meter> {
    (request == Some("1") && upload).then(Meter::default)
}

// Called only once when the mapping is published. Preserve the CPU-only
// control and the C29 profile conflict checks.
pub(super) fn for_mapped_heap() -> Option<Meter> {
    let request = std::env::var("HNH_GPT_1930_UPLOAD").ok();
    let active = select(request.as_deref(), crate::c29_flow::active("UPLOAD"));
    #[cfg(not(test))]
    if request.as_deref() == Some("1") {
        tracing::info!("hnh c30 upload enabled={}", active.is_some());
    }
    active
}

impl Meter {
    #[inline]
    pub(super) fn event(&mut self, event: Event, bytes: u64) {
        Self::add(&mut self.events, 2 * event as usize, bytes);
    }

    #[inline]
    pub(super) fn decision(&mut self, slot: usize, bytes: u64) {
        Self::add(&mut self.decisions, slot, bytes);
    }

    #[inline]
    fn add(counts: &mut [u64], slot: usize, bytes: u64) {
        counts[slot] = counts[slot].wrapping_add(1);
        counts[slot + 1] = counts[slot + 1].wrapping_add(bytes);
    }

    // Called after releasing FEED. Other producers (including the original
    // multi-stripe path) and the periodic reader keep their atomic counters.
    pub(super) fn publish(self, events: &[AtomicU64; EVENTS * 2 + 6], decisions: &[AtomicU64; 6]) {
        for (total, n) in events.iter().zip(self.events).chain(decisions.iter().zip(self.decisions)) {
            if n != 0 {
                total.fetch_add(n, Relaxed);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c30_upload_explicit_mapped_route_only() {
        for v in [None, Some(""), Some("on"), Some("1"), Some("0"), Some("1 ")] {
            assert!(select(v, false).is_none());
            assert_eq!(select(v, true).is_some(), v == Some("1"));
        }
        assert_eq!(
            for_mapped_heap().is_some(),
            std::env::var("HNH_GPT_1930_UPLOAD").as_deref() == Ok("1")
                && crate::c29_flow::active("UPLOAD")
        );
    }

    #[test]
    fn c30_upload_batches_keep_exact_totals_and_other_producers() {
        let events = [const { AtomicU64::new(1) }; 2 * EVENTS + 6];
        let decisions = [const { AtomicU64::new(2) }; 6];
        let mut meter = Meter::default();
        let kinds = [
            Event::WriteBack, Event::Flip, Event::TransientRelease, Event::TransientKick,
            Event::TransientRetired, Event::Material, Event::RecordPool, Event::InstanceLists, Event::Layer,
        ];
        let mut expected = [1u64; 2 * EVENTS + 6];
        let mut routed = [2u64; 6];
        for i in 0..16_384 {
            let event = kinds[i % EVENTS];
            let bytes = (i * 3 + 1) as u64;
            let at = 2 * event as usize;
            let verdict = (i % 3) * 2;
            // The multi-stripe path only contributes its event locally.
            if i % 23 != 0 {
                meter.decision(verdict, bytes);
                routed[verdict] += 1;
                routed[verdict + 1] += bytes;
            }
            meter.event(event, bytes);
            expected[at] += 1;
            expected[at + 1] += bytes;
            if i % 257 == 0 {
                std::mem::take(&mut meter).publish(&events, &decisions);
                assert_eq!(events.each_ref().map(|n| n.load(Relaxed)), expected);
                assert_eq!(decisions.each_ref().map(|n| n.load(Relaxed)), routed);
            }
        }
        meter.publish(&events, &decisions);
        Meter::default().publish(&events, &decisions);
        assert_eq!(events.each_ref().map(|n| n.load(Relaxed)), expected);
        assert_eq!(decisions.each_ref().map(|n| n.load(Relaxed)), routed);
    }
}
