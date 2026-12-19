//! C32. Wake external readers when their complete prefix is available.
//! No commands, submission order, ownership, or watchdog intervals change.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

#[derive(Default)]
pub(super) struct Progress {
    count: usize,
    // Lower bound on all registered prefixes, held under Recording::inner.
    // A lower prefix leaving early can only cause a redundant wake. Keep the
    // conservative minimum until the last waiter leaves, without allocation.
    earliest: u64,
}

impl Progress {
    #[inline]
    pub(super) fn start(&mut self, prefix: u64) {
        self.earliest = if self.count == 0 { prefix } else { self.earliest.min(prefix) };
        self.count += 1;
    }

    #[inline]
    pub(super) fn end(&mut self) {
        self.count -= 1;
        if self.count == 0 {
            self.earliest = 0;
        }
    }

    #[inline]
    pub(super) fn has_readers(&self) -> bool {
        self.count != 0
    }

    #[inline]
    pub(super) fn due(&self, translated: u64) -> bool {
        // Prefix 0 is the reference path: signal every completed chunk.
        self.count != 0 && translated >= self.earliest
    }
}

// One relaxed update per actual shortcut. Attribute a mask only to its
// eliminated close-side references, never to the cost of translating lists.
pub(super) static SKIPPED_NOTIFY: AtomicU64 = AtomicU64::new(0);
pub(super) static SKIPPED_CLAIM: AtomicU64 = AtomicU64::new(0);
pub(super) static SKIPPED_SCAN: AtomicU64 = AtomicU64::new(0);
pub(super) static CLOSED_REFS: AtomicU64 = AtomicU64::new(0);

pub(super) fn counters() -> [u64; 4] {
    [&SKIPPED_NOTIFY, &SKIPPED_CLAIM, &SKIPPED_SCAN, &CLOSED_REFS]
        .map(|n| n.load(Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c32_progress_reference_every_boundary_and_shared_minimum() {
        for first in 1..=64 {
            for other in 1..=64 {
                let mut p = Progress::default();
                p.start(first);
                p.start(other);
                for i in 0..=65 {
                    assert_eq!(p.due(i), i >= first.min(other));
                }
                // The first waiter may leave on a timeout or a spurious wake.
                p.end();
                assert!(p.due(other));
                p.end();
                assert!(!p.has_readers());
                p.start(0);
                assert!(p.due(0));
                p.end();
                p.start(99);
                assert!(!p.due(98));
                assert!(p.due(99));
            }
        }
    }
}
