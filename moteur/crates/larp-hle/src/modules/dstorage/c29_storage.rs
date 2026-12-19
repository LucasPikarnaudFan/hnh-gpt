//! Per-lane completion signals. All accesses are made under the same
//! scheduler mutex as the two predicates (full queue and closing lane).
//! Registration precedes the atomic unlock-and-wait. A broadcast consumes
//! the bit: every awakened waiter must recheck and register before sleeping
//! again. A spurious wake or another lane's broadcast can leave a stale
//! positive, which costs at most one unnecessary broadcast on this lane.
//! Never gate work submission, staging, status publication or final close.

const GROUP: u8 = 64;

pub(super) struct Receivers {
    active: bool,
    pending: bool,
    candidates: u8,
    avoided: u8,
}

impl Receivers {
    pub(super) fn new(active: bool) -> Self {
        Self { active, pending: false, candidates: 0, avoided: 0 }
    }

    #[inline]
    pub(super) fn register(&mut self) {
        self.pending = true;
    }

    #[inline]
    pub(super) fn complete(&mut self, record: impl FnOnce(u64, u64)) -> bool {
        if !self.active {
            return true;
        }
        let notify = std::mem::take(&mut self.pending);
        self.candidates += 1;
        self.avoided += u8::from(!notify);
        if self.candidates == GROUP {
            self.flush(record);
        }
        notify
    }

    #[inline]
    pub(super) fn flush(&mut self, record: impl FnOnce(u64, u64)) {
        if self.active && self.candidates != 0 {
            record(u64::from(self.candidates), u64::from(self.avoided));
            self.candidates = 0;
            self.avoided = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Condvar, Mutex, mpsc};
    use std::time::Duration;

    #[test]
    fn c29_storage_reference_never_filters_or_records() {
        let mut gate = Receivers::new(false);
        for i in 0..257 {
            if i % 4 == 0 { gate.register(); }
            assert!(gate.complete(|_, _| panic!("inactive")));
        }
        gate.flush(|_, _| panic!("inactive tail"));
    }

    #[test]
    fn c29_storage_groups_and_partial_close_are_exact() {
        let mut gate = Receivers::new(true);
        let mut rows = vec![];
        for i in 0..131 {
            if i % 16 == 0 {
                gate.register();
                gate.register();
            }
            assert_eq!(gate.complete(|n, a| rows.push((n, a))), i % 16 == 0);
        }
        for _ in 0..2 {
            gate.flush(|n, a| rows.push((n, a)));
        }
        assert_eq!(rows, [(64, 60), (64, 60), (3, 2)]);
    }

    #[test]
    fn c29_storage_other_lane_does_not_consume_registration() {
        let mut a = Receivers::new(true);
        let mut b = Receivers::new(true);
        a.register();
        assert!(!b.complete(|_, _| {}));
        assert!(a.complete(|_, _| {}));
        assert!(!a.complete(|_, _| {}));
    }

    #[test]
    fn c29_storage_multiple_waiters_recheck_under_the_same_lock() {
        let lock = Mutex::new((Receivers::new(true), 0u8));
        let ready = Condvar::new();
        let (tx, rx) = mpsc::channel();
        let timeout = Duration::from_secs(3);
        std::thread::scope(|scope| {
            for need in [1u8, 2] {
                let (lock, ready, tx) = (&lock, &ready, tx.clone());
                scope.spawn(move || {
                    let mut state = lock.lock().unwrap();
                    while state.1 < need {
                        state.0.register();
                        tx.send((need, state.1)).unwrap();
                        let (guard, timed) = ready.wait_timeout(state, timeout).unwrap();
                        state = guard;
                        assert!(!timed.timed_out() || state.1 >= need);
                    }
                });
            }
            let mut first = [false; 2];
            while !first.iter().all(|v| *v) {
                let (need, epoch) = rx.recv_timeout(timeout).unwrap();
                assert_eq!(epoch, 0);
                first[(need - 1) as usize] = true;
            }
            for step in [1u8, 2] {
                let mut state = lock.lock().unwrap();
                state.1 = step;
                assert!(state.0.complete(|_, _| {}));
                ready.notify_all();
                drop(state);
                if step == 1 {
                    while rx.recv_timeout(timeout).unwrap() != (2, 1) {}
                }
            }
        });
    }
}
