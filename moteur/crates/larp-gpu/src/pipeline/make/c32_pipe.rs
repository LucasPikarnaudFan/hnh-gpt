//! Compact, per-Pending routing. The original OnceLock remains the sole
//! owner of the actual result, including terminal failures. No raw aliases.
use std::collections::HashMap;
use std::sync::{
    Arc, Mutex, OnceLock,
    atomic::{AtomicBool, AtomicU8, Ordering},
};

const LEGACY: u8 = 0;
const COLD: u8 = 1;
const READY: u8 = 2;

pub(super) struct Route(AtomicU8);
impl Route {
    pub(super) fn new(trial: bool) -> Self {
        Self(AtomicU8::new(if trial { COLD } else { LEGACY }))
    }

    #[inline]
    pub(super) fn enabled(&self) -> bool {
        self.0.load(Ordering::Relaxed) != LEGACY
    }

    /// Only call after a real first request. The publication gate itself
    /// never reads an unfinished or failed result as a successful one.
    pub(super) fn expose<T>(&self, result: &OnceLock<Option<T>>) -> bool {
        self.0.load(Ordering::Relaxed) == COLD
            && matches!(result.get(), Some(Some(_)))
            && self
                .0
                .compare_exchange(COLD, READY, Ordering::Release, Ordering::Relaxed)
                .is_ok()
    }

    /// An acquire of READY precedes the immutable result read. This deliberately
    /// bypasses no first-use hooks on preloaded, unrequested entries.
    #[inline(always)]
    pub(super) fn published<'a, T>(&self, result: &'a OnceLock<Option<T>>) -> Option<&'a T> {
        if self.0.load(Ordering::Acquire) != READY {
            return None;
        }
        result.get()?.as_ref()
    }

    #[inline]
    pub(super) fn registered(&self, ack: &AtomicBool) -> bool {
        self.enabled() && ack.load(Ordering::Acquire)
    }
}

pub(super) const SHARDS: usize = 16;
pub(super) type Table<T> = HashMap<Arc<str>, Arc<T>>;
pub(super) type Bucket<T> = Mutex<Option<Table<T>>>;

/// Existing keys start with one hexadecimal digit. This only selects the
/// mutex. Every lookup still compares the entire original key.
pub(super) fn shard(key: &str, trial: bool) -> usize {
    if !trial {
        return 0;
    }
    match key.as_bytes().first().copied() {
        Some(c @ b'0'..=b'9') => usize::from(c - b'0'),
        Some(c @ b'a'..=b'f') => usize::from(c - b'a') + 10,
        _ => 0,
    }
}

pub(super) fn intern<T>(b: &Bucket<T>, key: Arc<str>, candidate: T) -> Arc<T> {
    let mut guard = b.lock().unwrap_or_else(|e| e.into_inner());
    let entry = guard.get_or_insert_with(HashMap::new).entry(key);
    // On a hit, release the lock before dropping the discarded candidate.
    // It may be holding the last reference to graphics data.
    let value = match entry {
        std::collections::hash_map::Entry::Occupied(e) => Arc::clone(e.get()),
        std::collections::hash_map::Entry::Vacant(e) => Arc::clone(e.insert(Arc::new(candidate))),
    };
    drop(guard);
    value
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preloads_failures_and_disabled_routes_never_publish() {
        let trial = Route::new(true);
        let last = OnceLock::new();
        assert!(!trial.expose(&last));
        last.set(None::<u32>).unwrap();
        assert!(!trial.expose(&last));
        assert_eq!(trial.published(&last), None);
        let good = OnceLock::from(Some(7));
        assert_eq!(trial.published(&good), None);
        let normal = Route::new(false);
        assert!(!normal.expose(&good));
        assert_eq!(normal.published(&good), None);
        assert!(!normal.registered(&AtomicBool::new(true)));
        assert!(!trial.registered(&AtomicBool::new(false)));
        assert!(trial.registered(&AtomicBool::new(true)));
    }

    #[test]
    fn one_publication_and_the_original_result_for_all_consumers() {
        let trial = Route::new(true);
        let answer = OnceLock::from(Some(String::from("once")));
        let winners = std::thread::scope(|s| {
            let handles: Vec<_> = (0..8)
                .map(|_| {
                    s.spawn(|| {
                        let won = trial.expose(&answer);
                        for _ in 0..2048 {
                            assert!(std::ptr::eq(
                                trial.published(&answer).unwrap(),
                                answer.get().unwrap().as_ref().unwrap()
                            ));
                        }
                        usize::from(won)
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().unwrap())
                .sum::<usize>()
        });
        assert_eq!(winners, 1);
    }

    #[test]
    fn concurrent_creation_full_keys_and_one_shared_handle() {
        let registry: [Bucket<String>; SHARDS] = std::array::from_fn(|_| Mutex::new(None));
        let add = |key: &str| intern(&registry[shard(key, true)], Arc::from(key), key.to_owned());
        std::thread::scope(|s| {
            let workers: Vec<_> = (0..8).map(|_| s.spawn(|| add("abcde0"))).collect();
            let reference = add("abcde0");
            for h in workers {
                assert!(Arc::ptr_eq(&reference, &h.join().unwrap()));
            }
            assert!(!Arc::ptr_eq(&reference, &add("abcde1")));
        });
        for (i, key) in "0123456789abcdef".chars().enumerate() {
            assert_eq!(shard(&key.to_string(), true), i);
            assert_eq!(shard(&key.to_string(), false), 0);
        }
    }
}
