//! The load ring's gates (HNH build, chantier 1, M2). Not in VODKA 0.7.1.
//!
//! VODKA 0.7.1 takes the fed heap's bytes into upload memory on the title's
//! threads, then the submission thread waits until every writer of its
//! generation has finished (`heapfeed::writers_done`) before it hands the
//! copies to the copy queue. With `LARP_HNH_FILE_CHARGEMENT=1` the
//! submission thread no longer waits: when writers are still busy it
//! issues a *gate* (a value of a fence of the layer's), the copy queue is
//! told to wait for that value on the card, and a worker thread signals
//! the value from the CPU once the writers are done. The card, not the
//! submission thread, waits for the last writer, and only the copy queue
//! does. Everything else stays: arenas reused by submission number, one
//! copy queue apart from the direct queue.
//!
//! This file holds the part with no Direct3D in it (the numbering and the
//! wait), so it can be tested: gates are issued in order, signalled in
//! order, and a gate is only ever signalled after its writers are done.
//!
//! Switch: `LARP_HNH_FILE_CHARGEMENT=1` (off by default: the base
//! behaviour, a blocking wait, is exactly VODKA 0.7.1's).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};

/// `LARP_HNH_FILE_CHARGEMENT=1` (also `true`, `on`, `yes`): off by default.
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("LARP_HNH_FILE_CHARGEMENT")
            .ok()
            .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"));
        if on {
            tracing::info!("the load ring: copies wait for title writers on the card, not on the submission thread (LARP_HNH_FILE_CHARGEMENT=1)");
        }
        on
    })
}

/// Gates issued by the submission thread, signalled in order by a worker.
pub(crate) struct Gates {
    /// Issued gates not signalled yet: (value, generation of the writers).
    queue: Mutex<VecDeque<(u64, usize)>>,
    work: Condvar,
    /// The last value handed out.
    issued: AtomicU64,
    /// The last value signalled, and its wake-up for CPU waits.
    signalled: Mutex<u64>,
    done: Condvar,
}

impl Gates {
    pub(crate) const fn new() -> Gates {
        Gates {
            queue: Mutex::new(VecDeque::new()),
            work: Condvar::new(),
            issued: AtomicU64::new(0),
            signalled: Mutex::new(0),
            done: Condvar::new(),
        }
    }

    /// A gate for the writers of `generation`: its value, always above the
    /// ones before it.
    pub(crate) fn issue(&self, generation: usize) -> u64 {
        let mut queue = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        let value = self.issued.fetch_add(1, Ordering::AcqRel) + 1;
        queue.push_back((value, generation));
        drop(queue);
        self.work.notify_one();
        value
    }

    /// The worker's next gate, oldest first; waits for one.
    pub(crate) fn next(&self) -> (u64, usize) {
        let mut queue = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(gate) = queue.pop_front() {
                return gate;
            }
            queue = self.work.wait(queue).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// The worker signalled `value` (after the fence): CPU waiters go on.
    pub(crate) fn signalled(&self, value: u64) {
        let mut last = self.signalled.lock().unwrap_or_else(|e| e.into_inner());
        if value > *last {
            *last = value;
        }
        drop(last);
        self.done.notify_all();
    }

    /// Whether `value` was signalled.
    pub(crate) fn is_signalled(&self, value: u64) -> bool {
        *self.signalled.lock().unwrap_or_else(|e| e.into_inner()) >= value
    }

    /// Blocks until `value` was signalled (the CPU-side fallback, for a copy
    /// path that cannot make the copy queue wait).
    pub(crate) fn wait_signalled(&self, value: u64) {
        let mut last = self.signalled.lock().unwrap_or_else(|e| e.into_inner());
        while *last < value {
            last = self.done.wait(last).unwrap_or_else(|e| e.into_inner());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::sync::Arc;

    #[test]
    fn gates_are_issued_in_increasing_order_and_popped_oldest_first() {
        let gates = Gates::new();
        let a = gates.issue(0);
        let b = gates.issue(1);
        let c = gates.issue(0);
        assert!(a < b && b < c);
        assert_eq!(gates.next(), (a, 0));
        assert_eq!(gates.next(), (b, 1));
        assert_eq!(gates.next(), (c, 0));
    }

    #[test]
    fn a_cpu_wait_returns_only_after_the_signal() {
        let gates = Arc::new(Gates::new());
        let value = gates.issue(0);
        assert!(!gates.is_signalled(value));
        let waiting = Arc::new(AtomicUsize::new(0));
        let (g, w) = (gates.clone(), waiting.clone());
        let thread = std::thread::spawn(move || {
            g.wait_signalled(value);
            w.store(1, Ordering::SeqCst);
        });
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert_eq!(waiting.load(Ordering::SeqCst), 0, "returned before the signal");
        gates.signalled(value);
        thread.join().unwrap();
        assert_eq!(waiting.load(Ordering::SeqCst), 1);
        assert!(gates.is_signalled(value));
        // An older value stays signalled when a later one is.
        let next = gates.issue(1);
        assert!(!gates.is_signalled(next));
        gates.signalled(next);
        assert!(gates.is_signalled(value) && gates.is_signalled(next));
    }

    #[test]
    fn a_worker_signals_in_order_once_its_writers_are_done() {
        // Models the worker: pop, wait for the writers of that generation,
        // signal. The writers' counter is released by the test.
        let gates = Arc::new(Gates::new());
        let writing = Arc::new(AtomicUsize::new(1));
        let order = Arc::new(Mutex::new(Vec::new()));
        let (g, w, o) = (gates.clone(), writing.clone(), order.clone());
        let worker = std::thread::spawn(move || {
            for _ in 0..2 {
                let (value, _generation) = g.next();
                while w.load(Ordering::Acquire) != 0 {
                    std::thread::yield_now();
                }
                o.lock().unwrap().push(value);
                g.signalled(value);
            }
        });
        let first = gates.issue(0);
        let second = gates.issue(1);
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert!(!gates.is_signalled(first), "signalled while a writer was busy");
        writing.store(0, Ordering::Release);
        gates.wait_signalled(second);
        worker.join().unwrap();
        assert_eq!(*order.lock().unwrap(), vec![first, second]);
    }
}
