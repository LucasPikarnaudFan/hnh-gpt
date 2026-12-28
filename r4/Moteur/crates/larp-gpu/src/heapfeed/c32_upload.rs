//! C32. Order writes by destination conflicts instead of serializing all copies.
//! Only the feed owner admits writers. Ranges cover the whole announcement,
//! including any gap skipped for a GPU-owned piece. No payload or source is
//! retained. A cut still waits on the original direct-write epoch.
use std::sync::{Mutex, MutexGuard, TryLockError};
const SLOTS: usize = 16;
#[repr(align(64))]
struct Gate(Mutex<()>);
pub(super) struct Gates([Gate; SLOTS]);
impl Gates {
    pub(super) const fn new() -> Self {
        Self([const { Gate(Mutex::new(())) }; SLOTS])
    }
}
pub(super) static GATES: Gates = Gates::new();
/// Bounds that touch every other ([`Book::acquire`]).
pub(super) const EVERYWHERE: (usize, usize) = (0, 0);
#[derive(Clone, Copy)]
pub(super) struct Counts {
    pub calls: u64,
    pub parallel: u64,
    pub conflicts: u64,
    pub full: u64,
    /// HNH: spent waiting for the writers counted in `conflicts` and `full`.
    pub waited_ns: u64,
}
impl Counts {
    pub(super) const fn new() -> Self {
        Self { calls: 0, parallel: 0, conflicts: 0, full: 0, waited_ns: 0 }
    }
}
pub(super) struct Book {
    // One inclusive interval of cache lines per occupied slot. This also
    // serializes sub-line stores to distinct bytes of the same WC line.
    ranges: [(usize, usize); SLOTS],
    live: u16,
    pub total: Counts,
}
impl Book {
    pub(super) const fn new() -> Self {
        Self {
            ranges: [(0, 0); SLOTS],
            live: 0,
            total: Counts::new(),
        }
    }
    #[inline]
    pub(super) fn acquire<'a>(
        &mut self,
        gates: &'a Gates,
        first: usize,
        end: usize,
    ) -> MutexGuard<'a, ()> {
        // Invalid bounds conservatively fence the entire mapped destination.
        let (lo, hi) = if first < end {
            (first >> 6, (end - 1) >> 6)
        } else {
            (0, usize::MAX)
        };
        let mut bits = self.live;
        let mut reuse = None;
        while bits != 0 {
            let i = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            let (a, b) = self.ranges[i];
            let lock = &gates.0[i].0;
            let g = match lock.try_lock() {
                Ok(g) => g,
                Err(TryLockError::Poisoned(e)) => e.into_inner(),
                Err(TryLockError::WouldBlock) if hi < a || b < lo => continue,
                Err(TryLockError::WouldBlock) => {
                    // A writer holds only its own gate. It releases it after
                    // SFENCE + publication, without reacquiring the feed.
                    self.total.conflicts += 1;
                    self.wait(lock)
                }
            };
            self.live &= !(1 << i);
            if reuse.is_none() {
                reuse = Some((i, g))
            }
        }
        let (i, g) = reuse.unwrap_or_else(|| {
            if self.live == u16::MAX {
                self.total.full += 1;
                self.live &= !1;
                (0, self.wait(&gates.0[0].0))
            } else {
                let i = (!self.live).trailing_zeros() as usize;
                (i, gates.0[i].0.lock().unwrap_or_else(|e| e.into_inner()))
            }
        });
        self.total.calls += 1;
        self.total.parallel += u64::from(self.live != 0);
        self.ranges[i] = (lo, hi);
        self.live |= 1 << i;
        g
    }

    /// Another writer's gate, once it is done; timed.
    #[cold]
    fn wait<'a>(&mut self, gate: &'a Mutex<()>) -> MutexGuard<'a, ()> {
        let since = std::time::Instant::now();
        let done = gate.lock().unwrap_or_else(|e| e.into_inner());
        self.total.waited_ns += since.elapsed().as_nanos() as u64;
        done
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::{Arc, atomic::{AtomicBool, Ordering::SeqCst}, mpsc},
        thread,
        time::Duration,
    };
    #[test]
    fn c32_ranges_overlap_across_boundaries_and_partial_lines() {
        for (start, end) in [(0, 1), (32, 64), (127, 130), (0, usize::MAX), (77, 77)] {
            let gates = Gates::new();
            let mut registry = Book::new();
            thread::scope(|s| {
                let writer = registry.acquire(&gates, 1, 65);
                let (tx, rx) = mpsc::channel();
                let (ready, registered) = mpsc::channel();
                let other = &gates;
                s.spawn(move || {
                    ready.send(()).unwrap();
                    let _order = registry.acquire(other, start, end);
                    tx.send(()).unwrap();
                });
                registered.recv().unwrap();
                assert!(rx.recv_timeout(Duration::from_millis(6)).is_err());
                drop(writer);
                rx.recv_timeout(Duration::from_secs(3)).unwrap();
            });
        }
    }
    #[test]
    fn c32_disjoint_progress_and_saturation() {
        let gates = Gates::new();
        let mut registry = Book::new();
        let mut handles = vec![];
        for i in 0..SLOTS {
            handles.push(registry.acquire(&gates, i * 128, i * 128 + 1));
        }
        assert_eq!(registry.total.parallel, SLOTS as u64 - 1);
        thread::scope(|s| {
            let other = &gates;
            let book = &mut registry;
            let (tx, rx) = mpsc::channel();
            let (ready, registered) = mpsc::channel();
            s.spawn(move || {
                ready.send(()).unwrap();
                let _guard = book.acquire(other, SLOTS * 128, SLOTS * 128 + 1);
                tx.send(()).unwrap();
            });
            registered.recv().unwrap();
            assert!(rx.recv_timeout(Duration::from_millis(6)).is_err());
            drop(handles.remove(0));
            rx.recv_timeout(Duration::from_secs(3)).unwrap();
        });
        drop(handles);
        drop(registry.acquire(&gates, 0, usize::MAX));
        assert_eq!(registry.live.count_ones(), 1);
    }
    #[test]
    fn c32_wide_waits_for_both_earlier_writers() {
        for reverse in [true, false] {
            let gates = Gates::new();
            let mut book = Book::new();
            thread::scope(|s| {
                let mut a = book.acquire(&gates, 0, 64);
                let mut b = book.acquire(&gates, 192, 256);
                if reverse {
                    std::mem::swap(&mut a, &mut b);
                }
                let (tx, rx) = mpsc::channel();
                let (ready, start) = mpsc::channel();
                let refg = &gates;
                s.spawn(move || {
                    ready.send(()).unwrap();
                    let _order = book.acquire(refg, 63, 193);
                    tx.send(()).unwrap();
                });
                start.recv().unwrap();
                drop(a);
                assert!(rx.recv_timeout(Duration::from_millis(6)).is_err());
                drop(b);
                rx.recv_timeout(Duration::from_secs(3)).unwrap();
            });
        }
    }
    /// HNH, essai `ordre`: a turn that waits for all and turns that wait only for those they touch hold in
    /// the same book, whichever came first.
    #[test]
    fn everywhere_waits_for_every_turn_and_every_turn_waits_for_it() {
        let gates = Gates::new();
        for (first, second) in [(EVERYWHERE, (4_096, 4_160)), ((4_096, 4_160), EVERYWHERE), (EVERYWHERE, EVERYWHERE)] {
            let mut book = Book::new();
            let written = AtomicBool::new(false);
            thread::scope(|s| {
                let writer = book.acquire(&gates, first.0, first.1);
                let (gates, written) = (&gates, &written);
                let other = s.spawn(move || {
                    let _turn = book.acquire(gates, second.0, second.1);
                    (written.load(SeqCst), book.total)
                });
                thread::sleep(Duration::from_millis(20));
                written.store(true, SeqCst);
                drop(writer);
                let (behind, total) = other.join().unwrap();
                assert!(behind, "{first:?} {second:?}: beside one it touches");
                // (Nothing waited for if the other came only after.)
                assert!(total.calls == 2 && (total.waited_ns == 0 || total.conflicts == 1));
            });
        }
    }
    #[test]
    fn c32_replay_matches_ordered_reference() {
        replay_matches_ordered_reference(|_| true);
    }
    /// HNH, essai `ordre`: the same bytes in the end with it off, and with it going on and off all along.
    #[test]
    fn the_same_bytes_whatever_the_switch_does_meanwhile() {
        replay_matches_ordered_reference(|_| false);
        replay_matches_ordered_reference(|seed| seed >> 13 & 1 == 0);
        replay_matches_ordered_reference(|seed| seed >> 9 & 7 == 0);
    }
    fn replay_matches_ordered_reference(side_by_side: fn(usize) -> bool) {
        use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
        let gates = Gates::new();
        let state = Mutex::new((Book::new(), vec![0usize; 8192], 0usize));
        let result = Arc::new((0..8192).map(|_| AtomicUsize::new(0)).collect::<Vec<_>>());
        thread::scope(|s| {
            for n in 1..=8usize {
                let (queue, device, gate) = (&state, result.clone(), &gates);
                s.spawn(move || {
                    let mut seed = n;
                    for k in 0..2048 {
                        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                        let a = seed % 8000;
                        let b =
                            (a + 1 + (seed >> 20) % if k % 19 == 0 { 2048 } else { 125 }).min(8192);
                        let (ticket, id) = {
                            let mut q = queue.lock().unwrap();
                            let (first, end) = if side_by_side(seed) { (a, b) } else { EVERYWHERE };
                            let ticket = q.0.acquire(gate, first, end);
                            q.2 += 1;
                            let id = q.2;
                            q.1[a..b].fill(id);
                            (ticket, id)
                        };
                        if k % 23 == 0 {
                            thread::yield_now()
                        }
                        for v in &device[a..b] {
                            v.store(id, Relaxed)
                        }
                        drop(ticket);
                    }
                });
            }
        });
        let q = state.into_inner().unwrap();
        assert_eq!(q.0.total.calls, 16384);
        assert!(
            q.1.iter()
                .zip(result.iter())
                .all(|(a, b)| *a == b.load(Relaxed))
        );
    }
}
