//! Accounting for retained texture bytes, under the existing Store lock.
//! No ownership, release, upload or descriptor operations occur here.
use super::{GOING_FRAMES, c21_residence};
use std::collections::VecDeque;
use std::sync::OnceLock;
type Entry = (u64, u64, u64);

pub(super) struct Pending {
    entries: VecDeque<Entry>,
    fifo: bool,
    sorted: bool,
    // At most usize::MAX records of at most u64::MAX bytes on a 64-bit target.
    sum: u128,
    #[cfg(test)]
    visits: u64,
}

impl Default for Pending {
    fn default() -> Self {
        static FIFO: OnceLock<bool> = OnceLock::new();
        Self::new(*FIFO.get_or_init(|| {
            let fifo = std::env::var("LARP_HNH_C21_RESIDENCE").as_deref() == Ok("fifo");
            #[cfg(not(test))]
            tracing::info!(
                "hnh c25 texture ledger={}",
                if fifo { "fifo" } else { "reference" }
            );
            fifo
        }))
    }
}

impl Pending {
    fn new(fifo: bool) -> Self {
        Self {
            entries: VecDeque::new(),
            fifo,
            sorted: true,
            sum: 0,
            #[cfg(test)]
            visits: 0,
        }
    }

    #[inline]
    pub(super) fn account(&mut self, entry: Entry) {
        if !self.fifo {
            c21_residence::account(&mut self.entries, entry);
            return;
        }
        let (ticket, frame, bytes) = entry;
        self.sum += u128::from(bytes);
        if let Some(last) = self.entries.back_mut() {
            if (last.0, last.1) == (ticket, frame)
                && let Some(n) = last.2.checked_add(bytes)
            {
                last.2 = n;
                return;
            }
            // Both coordinates must independently increase or stay equal.
            self.sorted &= last.0 <= ticket && last.1 <= frame;
        }
        self.entries.push_back(entry);
    }

    pub(super) fn prune(&mut self, finished: u64, now: u64) {
        if !self.fifo {
            self.entries
                .retain(|&(started, at, _)| finished < started || now < at + GOING_FRAMES);
            return;
        }
        let done = |(ticket, frame, _): Entry| {
            ticket <= finished
                && now
                    .checked_sub(frame)
                    .is_some_and(|age| age >= GOING_FRAMES)
        };
        if self.sorted {
            while let Some(&head) = self.entries.front() {
                #[cfg(test)]
                {
                    self.visits += 1;
                }
                if !done(head) {
                    break;
                }
                self.sum -= u128::from(head.2);
                self.entries.pop_front();
            }
            return;
        }
        // A ticket or a frame was observed out of order. Filter the ENTIRE
        // queue, restoring the fast path only if every survivor is ordered.
        self.sum = 0;
        self.sorted = true;
        let mut last = (0, 0);
        self.entries.retain(|&entry| {
            #[cfg(test)]
            {
                self.visits += 1;
            }
            if done(entry) {
                return false;
            }
            self.sum += u128::from(entry.2);
            self.sorted &= last.0 <= entry.0 && last.1 <= entry.1;
            last = (entry.0, entry.1);
            true
        });
    }

    #[inline]
    pub(super) fn bytes(&self) -> u64 {
        if !self.fifo {
            return self.entries.iter().map(|g| g.2).sum();
        }
        // Same low 64 bits as the release build's sum. Exact accounting
        // survives a temporary overflow even after a later dequeue.
        self.sum as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c24_prune_needs_both_clocks() {
        let mut a = Pending::new(true);
        for x in [(1, 3, 10), (1, 3, 20), (1, 4, 50), (5, 5, 80)] {
            a.account(x);
        }
        assert_eq!(a.entries.len(), 3);
        for (ticket, frame, want) in [(0, 5, 160), (1, 5, 160), (1, 6, 130), (2, 9, 80), (5, 9, 0)]
        {
            a.prune(ticket, frame);
            assert_eq!(a.bytes(), want);
        }
    }

    #[test]
    fn c24_out_of_order_two_axes_then_recover() {
        let mut a = Pending::new(true);
        for x in [(5, 11, 1), (3, 12, 2), (4, 9, 4), (7, 12, 8)] {
            a.account(x);
        }
        assert!(!a.sorted);
        a.prune(5, 12);
        assert_eq!(a.bytes(), 11);
        assert!(!a.sorted);
        a.prune(5, 14);
        assert_eq!(a.bytes(), 10);
        assert!(a.sorted);
        a.prune(7, 15);
        assert_eq!(a.bytes(), 0);
        a.account((1, 10, 1));
        a.account((2, 1, 2));
        a.prune(2, 4);
        assert_eq!(a.bytes(), 1);
        a.account((1, u64::MAX, 4));
        a.prune(2, u64::MAX);
        assert_eq!(a.bytes(), 4);
    }

    #[test]
    fn c24_overflow_does_not_destroy_balance() {
        let mut a = Pending::new(true);
        for x in [(1, 0, u64::MAX), (1, 0, 1), (2, 1, 25)] {
            a.account(x);
        }
        assert_eq!(a.entries.len(), 3);
        assert_eq!(a.sum, u128::from(u64::MAX) + 26);
        a.prune(1, 3);
        assert_eq!(a.bytes(), 25);
        a.prune(2, 4);
        assert_eq!(a.bytes(), 0);
    }

    #[test]
    fn c24_accounting_equivalence() {
        for disorder in [false, true] {
            let mut base = VecDeque::new();
            let mut candidate = Pending::new(true);
            let mut previous = c21_residence_ledger();
            let mut x = 1_234_567_u64;
            let mut grouped_visits = 0_u64;
            let mut raw_visits = 0_u64;
            let mut checks = 0_u64;
            for i in 0..65536_u64 {
                x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
                let ticket = (i / 6).saturating_sub(if disorder && x % 16 == 3 {
                    (x >> 60) * 7
                } else {
                    0
                });
                let frame = (i / 47).saturating_sub(if disorder && x % 32 == 7 { 1 } else { 0 });
                let event = (ticket, frame, (x >> 44) * 4096);
                base.push_back(event);
                let mut merged = false;
                if let Some(last) = previous.back_mut() {
                    if (last.0, last.1) == (ticket, frame) {
                        last.2 += event.2;
                        merged = true;
                    }
                }
                if !merged {
                    previous.push_back(event);
                }
                candidate.account(event);
                if i % 20 == 0 {
                    let finished = (i / 6).saturating_sub((x >> 60) * 2);
                    let now = i / 47;
                    raw_visits += base.len() as u64;
                    grouped_visits += previous.len() as u64;
                    let keep = |&(s, at, _): &Entry| finished < s || now < at + GOING_FRAMES;
                    base.retain(keep);
                    previous.retain(keep);
                    candidate.prune(finished, now);
                    assert_eq!(candidate.entries, previous);
                    assert_eq!(candidate.bytes(), base.iter().map(|e| e.2).sum::<u64>());
                    checks += 1;
                }
            }
            println!(
                "c24 disorder={disorder} entries=65536 checks={checks} raw={raw_visits} grouped={grouped_visits} fifo={}",
                candidate.visits
            );
            if !disorder {
                assert!(candidate.visits < grouped_visits);
            }
            candidate.prune(u64::MAX, u64::MAX);
            assert_eq!(candidate.bytes(), 0);
        }
    }
    fn c21_residence_ledger() -> VecDeque<Entry> {
        VecDeque::new()
    }
    #[test]
    fn c24_flag_and_reversion() {
        let mut a = Pending::default();
        let key = std::env::var("LARP_HNH_C21_RESIDENCE").unwrap_or_default();
        assert_eq!(a.fifo, key == "fifo");
        a.account((1, 1, 10));
        a.account((1, 1, 11));
        assert_eq!(
            a.entries.len(),
            if key == "fifo" || key == "1" { 1 } else { 2 }
        );
        assert_eq!(a.bytes(), 21);
        a.prune(1, 4);
        assert_eq!(a.bytes(), 0);
    }
}
