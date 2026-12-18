//! HNH GPT. The heap index is local to a kind. Never lock two kinds at once.
//! Selection is fixed for the process so indices cannot change backing tables.
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock, TryLockError};

#[repr(align(128))]
struct Lane<T> {
    items: Mutex<T>,
    waits: AtomicU64,
    ns: AtomicU64,
}

pub(super) struct Table<T, const N: usize> {
    classic: Mutex<[T; N]>,
    lanes: [Lane<T>; N],
    mode: OnceLock<bool>,
}

pub(super) enum Guard<'a, T, const N: usize> {
    Classic(MutexGuard<'a, [T; N]>, usize),
    Single(MutexGuard<'a, T>),
}
impl<T, const N: usize> Deref for Guard<'_, T, N> {
    type Target = T;
    fn deref(&self) -> &T {
        match self {
            Self::Classic(all, i) => &all[*i],
            Self::Single(one) => one,
        }
    }
}
impl<T, const N: usize> DerefMut for Guard<'_, T, N> {
    fn deref_mut(&mut self) -> &mut T {
        match self {
            Self::Classic(all, i) => &mut all[*i],
            Self::Single(one) => one,
        }
    }
}

impl<T: Default, const N: usize> Table<T, N> {
    pub(super) const fn new() -> Self
    where
        T: Empty,
    {
        Self {
            classic: Mutex::new([const { T::EMPTY }; N]),
            lanes: [const {
                Lane {
                    items: Mutex::new(T::EMPTY),
                    waits: AtomicU64::new(0),
                    ns: AtomicU64::new(0),
                }
            }; N],
            mode: OnceLock::new(),
        }
    }

    pub(super) fn split(&self) -> bool {
        *self
            .mode
            .get_or_init(|| std::env::var("LARP_HNH_FILES_RAM").as_deref() == Ok("1"))
    }

    #[inline]
    pub(super) fn lock(&self, idx: usize) -> Guard<'_, T, N> {
        if !self.split() {
            return Guard::Classic(self.classic.lock().unwrap_or_else(|e| e.into_inner()), idx);
        }
        let lane = &self.lanes[idx];
        let held = match lane.items.try_lock() {
            Ok(g) => g,
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => {
                // Read the clock only on contention. No spinning or sleeping here.
                let start = std::time::Instant::now();
                let g = lane.items.lock().unwrap_or_else(|e| e.into_inner());
                lane.waits.fetch_add(1, Relaxed);
                lane.ns
                    .fetch_add(start.elapsed().as_nanos() as u64, Relaxed);
                g
            }
        };
        Guard::Single(held)
    }

    pub(super) fn counts(&self, idx: usize) -> (u64, u64) {
        let lane = &self.lanes[idx];
        (lane.waits.load(Relaxed), lane.ns.load(Relaxed))
    }
}
pub(super) trait Empty {
    const EMPTY: Self;
}

pub(super) fn spare_limit(bytes: u64, compact: bool) -> usize {
    if !compact || bytes == 0 {
        8
    } else {
        ((128 << 20) / bytes).clamp(1, 8) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[derive(Default)]
    struct Items(u64);
    impl Empty for Items {
        const EMPTY: Self = Self(0);
    }
    #[test]
    fn no_cross_blocking() {
        let t = Table::<Items, 5>::new();
        t.mode.set(true).unwrap();
        let held = t.lock(0);
        std::thread::scope(|s| {
            let (tx, rx) = std::sync::mpsc::channel();
            for i in 1..5 {
                let tx = tx.clone();
                let table = &t;
                s.spawn(move || {
                    table.lock(i).0 += 1;
                    tx.send(i).unwrap();
                });
            }
            for _ in 0..4 {
                rx.recv_timeout(Duration::from_secs(2)).unwrap();
            }
            drop(held);
        });
    }
    #[test]
    fn deterministic_under_contention() {
        for split in [true, false] {
            let table = &Table::<Items, 5>::new();
            table.mode.set(split).unwrap();
            let start = std::time::Instant::now();
            std::thread::scope(|s| {
                for n in 0..20 {
                    s.spawn(move || {
                        for i in 0..20000 {
                            let mut g = table.lock((i + n) % 5);
                            g.0 += 1;
                        }
                    });
                }
            });
            for i in 0..5 {
                assert_eq!(table.lock(i).0, 80000);
            }
            println!(
                "split={split:?}, elapsed={:?}, waits={:?}",
                start.elapsed(),
                table.counts(1)
            );
        }
    }
    #[test]
    fn bounded_uploads() {
        for mib in [32, 64, 128] {
            assert_eq!(spare_limit(mib << 20, true) * mib as usize, 128);
            assert_eq!(spare_limit(mib << 20, false), 8);
        }
    }
}
