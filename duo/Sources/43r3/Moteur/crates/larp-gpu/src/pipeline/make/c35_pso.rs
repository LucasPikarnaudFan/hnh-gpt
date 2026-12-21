//! Small, bounded submissions from the single startup list reader only.
//! Draws, dispatches, live creates and their promotion/ack gates never pass here.
use std::sync::Mutex;

const LIMIT: usize = 8;

#[derive(Default)]
pub(crate) struct Counts {
    pub filtered: u64,
    pub synchronous: u64,
    pub candidates: u64,
    pub locks: u64,
    pub accepted: u64,
    pub single: u64,
    pub elapsed: std::time::Duration,
}

pub(crate) struct Batch<T> {
    entries: Vec<T>,
    pub counts: Counts,
}

impl<T> Batch<T> {
    pub(crate) fn new() -> Self {
        Self { entries: Vec::with_capacity(LIMIT), counts: Counts::default() }
    }

    /// The caller immediately flushes on true. Keep compute in order with
    /// preceding graphics but never hold it for a later item. Seed idle workers.
    pub(crate) fn add(&mut self, item: T, compute: bool, waiting: u64, workers: u64) -> bool {
        self.entries.push(item);
        compute || waiting <= workers || self.entries.len() >= LIMIT
    }

    /// No state decision here survives the lock. A draw might have claimed,
    /// promoted or completed the job while the reader filled this batch.
    /// The original claim predicate is authoritative. Publish the exact
    /// number of new jobs before unlocking and only then notify sleepers.
    pub(crate) fn submit<Q>(
        &mut self,
        queue: &Mutex<Q>,
        allow_batch: impl Fn(&Q) -> bool,
        mut claim: impl FnMut(&mut Q, &T) -> bool,
        mut publish: impl FnMut(u64),
        mut notify: impl FnMut(u64),
    ) {
        if self.entries.is_empty() {
            return;
        }
        let start = std::time::Instant::now();
        self.counts.candidates += self.entries.len() as u64;
        let mut rest = self.entries.as_slice();
        while !rest.is_empty() {
            let mut held = queue.lock().unwrap_or_else(|e| e.into_inner());
            let grouped = allow_batch(&held);
            let take = rest.len().min(if grouped { LIMIT } else { 1 });
            let (now, later) = rest.split_at(take);
            let mut new = 0;
            for entry in now {
                new += u64::from(claim(&mut held, entry));
            }
            if new > 0 {
                publish(new);
            }
            drop(held);
            if new > 0 {
                notify(new);
            }
            self.counts.locks += 1;
            self.counts.accepted += new;
            self.counts.single += u64::from(!grouped);
            rest = later;
        }
        self.entries.clear();
        self.counts.elapsed += start.elapsed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn full_and_partial_batches_keep_order_and_publish_before_waking() {
        for size in 0..=73_u64 {
            let mut list = Batch::new();
            let queue = Mutex::new(Vec::new());
            let sent = Cell::new(0);
            let woke = Cell::new(0);
            let flush = |list: &mut Batch<u64>| {
                list.submit(
                    &queue,
                    |_| true,
                    |q, item| { q.push(*item); true },
                    |n| {
                        assert!(queue.try_lock().is_err());
                        sent.set(sent.get() + n);
                    },
                    |n| {
                        assert_eq!(queue.try_lock().unwrap().len() as u64, sent.get());
                        woke.set(woke.get() + n);
                        assert_eq!(sent.get(), woke.get());
                    },
                );
            };
            for i in 0..size {
                if list.add(i, false, 32, 12) {
                    flush(&mut list);
                }
            }
            flush(&mut list);
            flush(&mut list);
            assert_eq!(queue.into_inner().unwrap(), (0..size).collect::<Vec<_>>());
            assert_eq!(list.counts.locks, size.div_ceil(LIMIT as u64));
            assert_eq!(list.counts.accepted, size);
            assert_eq!(size, woke.get());
        }
    }

    #[test]
    fn compute_and_idle_capacity_force_early_submission() {
        let mut list = Batch::new();
        assert!(list.add(0, false, 0, 8));
        assert!(list.add(1, false, 8, 8));
        assert!(!list.add(2, false, 9, 8));
        assert!(list.add(3, true, 9, 8));
    }

    #[test]
    fn requests_guard_one_submission_per_lock_then_resume() {
        let mut list = Batch::new();
        for i in 0..LIMIT {
            list.add(i, false, 32, 12);
        }
        let queue = Mutex::new(0);
        let mut sizes = vec![];
        list.submit(
            &queue,
            |q| *q >= 3,
            |q, _| { *q += 1; true },
            |n| sizes.push(n),
            |_| {},
        );
        assert_eq!(sizes, [1, 1, 1, LIMIT as u64 - 3]);
        assert_eq!(list.counts.single, 3);
        assert_eq!(list.counts.locks, 4);
    }

    #[test]
    fn demand_claim_and_duplicate_before_flush_never_demote_or_double_count() {
        let mut list = Batch::new();
        for i in [0, 1, 2, 0, 3, 4, 4, 1] {
            list.add(i, false, 32, 12);
        }
        // Already requested, making, warmed, fresh, fresh.
        let queue = Mutex::new([2, 3, 4, 0, 0]);
        let mut sent = 0;
        let mut woke = 0;
        list.submit(
            &queue,
            |_| false,
            |states, &i| {
                if states[i] != 0 { return false; }
                states[i] = 1;
                true
            },
            |n| sent += n,
            |n| woke += n,
        );
        assert_eq!(queue.into_inner().unwrap(), [2, 3, 4, 1, 1]);
        assert_eq!((sent, woke), (2, 2));
        assert_eq!(list.counts.locks, 8);
        assert_eq!(list.counts.accepted, 2);
        assert_eq!(list.counts.candidates, 8);
        assert_eq!(list.counts.filtered + list.counts.synchronous, 0);
    }
}
