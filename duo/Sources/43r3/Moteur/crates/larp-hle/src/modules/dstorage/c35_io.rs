//! C35: lease already reopened readers without touching the shared Vec on
//! each read. A reader never outlives its owning file or serves two requests
//! at once. No TLS handles, address keys, second opens by path or new I/O.
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};

const SLOTS: usize = u8::BITS as usize;

fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        let on = std::env::var("LARP_HNH_C35_IO").as_deref() == Ok("1");
        #[cfg(not(test))]
        if on {
            tracing::info!(slots = SLOTS, "hnh c35 io reader leases enabled");
        }
        on
    })
}

pub(super) struct Readers<T>(Mode<T>);

enum Mode<T> {
    // Same mutex and stack as the reference when the opt-in is absent.
    Classic(Mutex<Vec<T>>),
    // No heap allocation or reopened handles until the first actual read.
    Fast(OnceLock<Box<Bank<T>>>),
}

struct Bank<T> {
    busy: AtomicU8,
    slots: [OnceLock<T>; SLOTS],
    overflow: Mutex<Vec<T>>,
}

struct Lease<'a> {
    busy: &'a AtomicU8,
    index: usize,
}

impl Drop for Lease<'_> {
    fn drop(&mut self) {
        self.busy.fetch_and(!(1u8 << self.index), Ordering::Release);
    }
}

impl<T> Bank<T> {
    fn new() -> Self {
        Self {
            busy: AtomicU8::new(0),
            slots: std::array::from_fn(|_| OnceLock::new()),
            overflow: Mutex::new(Vec::new()),
        }
    }

    #[inline]
    fn claim(&self) -> Option<Lease<'_>> {
        // Set the lowest zero bit. A concurrent reader owns its slot until
        // read_exact_at returns, even if it loops, fails or unwinds.
        let previous = self
            .busy
            .fetch_update(Ordering::Acquire, Ordering::Relaxed, |mask| {
                mask.checked_add(1).map(|next| mask | next)
            })
            .ok()?;
        Some(Lease {
            busy: &self.busy,
            index: previous.trailing_ones() as usize,
        })
    }
}

#[inline]
fn take<T>(stack: &Mutex<Vec<T>>) -> Option<T> {
    #[cfg(test)]
    STACK_LOCKS.with(|n| n.set(n.get() + 1));
    stack.lock().unwrap_or_else(|e| e.into_inner()).pop()
}

#[inline]
fn classic<T, R>(
    stack: &Mutex<Vec<T>>,
    base: &T,
    reopen: impl FnOnce() -> Option<T>,
    read: impl FnOnce(&T) -> R,
) -> R {
    // Release the stack mutex before ReOpenFile and the entire read.
    let reader = take(stack).or_else(reopen);
    let result = read(reader.as_ref().unwrap_or(base));
    if let Some(reader) = reader {
        #[cfg(test)]
        STACK_LOCKS.with(|n| n.set(n.get() + 1));
        stack.lock().unwrap_or_else(|e| e.into_inner()).push(reader);
    }
    result
}

impl<T> Readers<T> {
    // The inflate_cache recovery test injects a single alternate first read.
    // Fast readers also take their first handle from the overflow pool.
    #[cfg(test)]
    pub(super) fn lock(&self) -> std::sync::LockResult<std::sync::MutexGuard<'_, Vec<T>>> {
        match &self.0 {
            Mode::Classic(stack) => stack.lock(),
            Mode::Fast(cells) => cells.get_or_init(|| Box::new(Bank::new())).overflow.lock(),
        }
    }

    pub(super) fn new() -> Self {
        Self::configured(enabled())
    }

    fn configured(fast: bool) -> Self {
        Self(if fast {
            Mode::Fast(OnceLock::new())
        } else {
            Mode::Classic(Mutex::new(Vec::new()))
        })
    }

    #[inline]
    pub(super) fn with<R>(
        &self,
        base: &T,
        reopen: impl FnOnce() -> Option<T>,
        read: impl FnOnce(&T) -> R,
    ) -> R {
        let cells = match &self.0 {
            Mode::Classic(stack) => return classic(stack, base, reopen, read),
            Mode::Fast(cells) => cells,
        };
        let bank = cells.get_or_init(|| Box::new(Bank::new()));
        let Some(lease) = bank.claim() else {
            // No wait for a busy reader. The original stack handles traffic
            // above the inline lane count, including explicit worker limits.
            return classic(&bank.overflow, base, reopen, read);
        };
        let cell = &bank.slots[lease.index];
        if let Some(reader) = cell.get() {
            return read(reader);
        }
        // Only this lease can initialise its cell. On re-open failure keep
        // the slot empty and take the original shared-file fallback exactly
        // once. The existing per-file no_readers latch belongs to reopen().
        if let Some(reader) = take(&bank.overflow).or_else(reopen) {
            let _ = cell.set(reader);
        }
        read(cell.get().unwrap_or(base))
    }
}

#[cfg(test)]
thread_local! {
    static STACK_LOCKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::sync::atomic::AtomicUsize;
    use std::sync::{Arc, Barrier};

    #[test]
    fn exact_opt_in_and_current_process() {
        let enabled = std::env::var("LARP_HNH_C35_IO").as_deref() == Ok("1");
        assert_eq!(matches!(Readers::<usize>::new().0, Mode::Fast(_)), enabled);
    }

    #[test]
    fn hot_read_and_failed_read_use_one_lease() {
        for fast in [false, true] {
            let readers = Readers::configured(fast);
            let opens = Cell::new(0);
            STACK_LOCKS.with(|n| n.set(0));
            for i in 0..8192 {
                let value = readers.with(
                    &0,
                    || {
                        opens.set(opens.get() + 1);
                        Some(1)
                    },
                    |reader| {
                        assert_eq!(*reader, 1);
                        if i % 19 == 0 { Err(i) } else { Ok(i) }
                    },
                );
                assert_eq!(value.is_err(), i % 19 == 0);
            }
            assert_eq!(opens.get(), 1);
            let locks = STACK_LOCKS.with(Cell::get);
            assert_eq!(locks, if fast { 1 } else { 16384 });
            println!("c35 fast={fast} reads=8192 stack_locks={locks} opens=1");
        }
    }

    #[test]
    fn no_reopen_uses_the_original_once() {
        for fast in [false, true] {
            let readers = Readers::configured(fast);
            let calls = Cell::new(0);
            for _ in 0..12 {
                assert_eq!(
                    readers.with(
                        &77,
                        || None,
                        |t| {
                            calls.set(calls.get() + 1);
                            *t
                        }
                    ),
                    77
                );
            }
            assert_eq!(calls.get(), 12);
            assert_eq!(readers.with(&77, || Some(92), |t| *t), 92);
            assert_eq!(readers.with(&77, || panic!("duplicate reopen"), |t| *t), 92);
        }
    }

    #[test]
    fn panic_cannot_strand_a_slot() {
        let pool = Readers::configured(true);
        assert!(
            std::panic::catch_unwind(|| {
                pool.with(&9, || Some(1), |_| panic!("synthetic unwind"))
            })
            .is_err()
        );
        assert_eq!(pool.with(&9, || panic!("lost handle"), |t| *t), 1);
    }

    #[test]
    fn saturated_bank_uses_distinct_handles_and_closes_all() {
        const USERS: usize = SLOTS + 4;
        struct Reader(usize, Arc<AtomicUsize>);
        impl Drop for Reader {
            fn drop(&mut self) {
                self.1.fetch_add(1, Ordering::Relaxed);
            }
        }
        let closed = Arc::new(AtomicUsize::new(0));
        let base = Reader(0, closed.clone());
        let readers = Readers::configured(true);
        let opened = AtomicUsize::new(0);
        let barrier = Barrier::new(USERS);
        std::thread::scope(|scope| {
            let threads = (0..USERS)
                .map(|_| {
                    scope.spawn(|| {
                        readers.with(
                            &base,
                            || {
                                Some(Reader(
                                    opened.fetch_add(1, Ordering::Relaxed) + 1,
                                    closed.clone(),
                                ))
                            },
                            |t| {
                                barrier.wait();
                                t.0
                            },
                        )
                    })
                })
                .collect::<Vec<_>>();
            let mut ids = threads
                .into_iter()
                .map(|t| t.join().unwrap())
                .collect::<Vec<_>>();
            ids.sort_unstable();
            assert_eq!(ids, (1..=USERS).collect::<Vec<_>>());
        });
        assert_eq!(opened.load(Ordering::Relaxed), USERS);
        assert_eq!(closed.load(Ordering::Relaxed), 0);
        drop(readers);
        assert_eq!(closed.load(Ordering::Relaxed), USERS);
        drop(base);
        assert_eq!(closed.load(Ordering::Relaxed), USERS + 1);
    }
}
