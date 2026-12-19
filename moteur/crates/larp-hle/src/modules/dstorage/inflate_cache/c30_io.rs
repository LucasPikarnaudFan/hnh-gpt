//! C30. Keep eviction policy and decode order. Release a bounded batch of
//! victims outside the shard mutex. A worker may keep two unshared allocations
//! for its next exact-size miss. No files, request data or keys in telemetry.
use super::{Arc, CRITICAL, HRESULT, Key, Limits, Mutex, OnceLock, Relaxed, Shard, track};
use std::cell::RefCell;

const SLOTS: usize = 2;
const MAX_SPARE: usize = 64 * 1024;
const MAX_RELEASES: usize = 8;
const RELEASE_BUDGET: usize = 1024 * 1024;

type Block = Arc<Vec<u8>>;

pub(super) fn enabled() -> bool {
    static SWITCH: OnceLock<bool> = OnceLock::new();
    *SWITCH.get_or_init(|| {
        if std::env::var("HNH_GPT_1930_IO").as_deref() != Ok("1") {
            return false;
        }
        // Explicit older cache experiments retain their own paths.
        let on = !super::c29_cache() && !super::c29_io();
        tracing::info!(
            enabled = on,
            spare_kib = SLOTS * MAX_SPARE / 1024,
            "hnh c30 io"
        );
        on
    })
}

// Limit both the number and total size of deferred drops, even for a
// multi-MiB miss evicting hundreds of smaller entries. Overflow follows RC3.
#[derive(Default)]
struct Retired {
    entries: [Option<Block>; MAX_RELEASES],
    count: usize,
    bytes: usize,
}

impl Retired {
    fn push(&mut self, victim: Block) {
        if self.count < MAX_RELEASES && victim.capacity() <= RELEASE_BUDGET - self.bytes {
            self.bytes += victim.capacity();
            self.entries[self.count] = Some(victim);
            self.count += 1;
        }
    }
}

// C32 opts into indexed admission with bounded release after the lock.
// No spare pool, reader mutation or extra decoded working set between calls.
pub(super) fn release_only() -> bool {
    static SWITCH: OnceLock<bool> = OnceLock::new();
    *SWITCH.get_or_init(|| {
        let on = std::env::var("LARP_HNH_C32_IO").as_deref() == Ok("1");
        #[cfg(not(test))]
        if on {
            tracing::info!("hnh c32 io indexed deferred release enabled");
        }
        on
    })
}

pub(super) fn admit_deferred(bucket: &Mutex<Shard>, key: Key, b: Limits, decoded: &Block) {
    // Declared first so unwinding also releases the mutex before the batch.
    let mut retired = None;
    {
        let mut shard = bucket.lock().unwrap_or_else(|e| e.into_inner());
        let before = shard.used;
        let current = b.current();
        if b.normal == b.tight || before <= current {
            shard.admit_indexed(key, decoded.capacity(), || decoded.clone(), current, |old| {
                if retired.is_none() && old.capacity() <= RELEASE_BUDGET {
                    retired = Some(old);
                }
            });
            if b.report {
                track(before, shard.used);
            }
        }
    }
    drop(retired);
}

#[derive(Default)]
struct Pool {
    slots: [Option<Block>; SLOTS],
    next: usize,
    stream: Option<u64>,
    misses: u64,
    reused: u64,
    reused_bytes: u64,
    deferred: u64,
}

thread_local! {
    static LOCAL: RefCell<Pool> = RefCell::new(Pool::default());
}

impl Pool {
    fn take(&mut self, size: usize, pressure: bool) -> Option<Block> {
        if pressure {
            self.slots.fill(None);
            return None;
        }
        self.slots
            .iter_mut()
            .find(|slot| slot.as_ref().is_some_and(|v| v.capacity() == size))?
            .take()
    }

    fn offer(&mut self, mut old: Block) {
        if !(4096..=MAX_SPARE).contains(&old.capacity()) || old.len() != old.capacity() {
            return;
        }
        // No reader (even a Weak) can reach a recycled allocation. One
        // buffer per size is enough since a worker decodes one miss at a time.
        if self
            .slots
            .iter()
            .flatten()
            .any(|v| v.capacity() == old.capacity())
            || Arc::get_mut(&mut old).is_none()
        {
            return;
        }
        let index = self
            .slots
            .iter()
            .position(Option::is_none)
            .unwrap_or(self.next);
        self.slots[index] = Some(old);
        self.next = (index + 1) % SLOTS;
    }

    fn finish(&mut self, retired: Retired, pressure: bool, reused: bool, size: usize) {
        self.misses += 1;
        self.deferred += retired.count as u64;
        if reused {
            self.reused += 1;
            self.reused_bytes += size as u64;
        }
        if pressure {
            self.slots.fill(None);
        } else {
            for old in retired.entries.into_iter().take(retired.count).flatten() {
                self.offer(old);
            }
        }
        if self.misses % 8192 == 0 {
            // This run's local ordinal lets the analyzer keep only each
            // worker's final counters. No process or OS thread identifiers.
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let stream = *self
                .stream
                .get_or_insert_with(|| NEXT.fetch_add(1, Relaxed));
            tracing::info!(
                stream,
                decoded_misses = self.misses,
                reused = self.reused,
                reused_bytes = self.reused_bytes,
                deferred = self.deferred,
                "hnh c30 io worker cumulative"
            );
        }
    }
}

fn inflate_private(
    compressed: &[u8],
    size: usize,
    spare: Option<Block>,
) -> Result<(Block, bool), HRESULT> {
    if let Some(mut block) = spare
        && block.len() == size
        && block.capacity() == size
        && let Some(data) = Arc::get_mut(&mut block)
    {
        let n = super::super::inflate(compressed, data)?;
        // Do not publish speculative decoder stores or any previous tail.
        data.truncate(n);
        return Ok((block, true));
    }
    let mut data = vec![0; size];
    let n = super::super::inflate(compressed, &mut data)?;
    data.truncate(n);
    Ok((Arc::new(data), false))
}

pub(super) fn decode(
    bucket: &Mutex<Shard>,
    key: Key,
    b: Limits,
    shrinking: bool,
    compressed: &[u8],
) -> Result<Block, HRESULT> {
    let size = key.size as usize;
    let pressure = shrinking || CRITICAL.load(Relaxed);
    let spare = LOCAL.with_borrow_mut(|pool| pool.take(size, pressure));
    // A failed private decode drops its buffer and leaves the original
    // compressed source with Entry::Replay in the caller, exactly as on RC3.
    let (decoded, reused) = inflate_private(compressed, size, spare)?;
    let mut retired = Retired::default();
    let mut release = pressure;
    if !shrinking {
        let mut shard = bucket.lock().unwrap_or_else(|e| e.into_inner());
        let before = shard.used;
        let current = b.current();
        if b.normal == b.tight || before <= current {
            shard.insert_indexed_with(key, decoded.clone(), current, |old| retired.push(old));
            if b.report {
                track(before, shard.used);
            }
        } else {
            release = true;
        }
    }
    LOCAL.with_borrow_mut(|pool| {
        pool.finish(retired, release || CRITICAL.load(Relaxed), reused, size);
    });
    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use super::super::{
        Entry, Source,
        tests::{compressed, memory_request},
    };
    use super::*;

    fn key(i: u64, size: usize) -> Key {
        Key {
            source: Source::File {
                generation: i,
                offset: 0,
                bytes: 42,
            },
            size: size as u32,
        }
    }

    fn limits(budget: usize) -> Limits {
        Limits {
            normal: budget,
            tight: budget,
            report: false,
        }
    }

    #[test]
    fn c32_deferred_does_not_hold_evictions_or_replace_duplicates() {
        let bucket = Mutex::new(Shard::default());
        let a = Arc::new(vec![1; 4096]);
        let weak = Arc::downgrade(&a);
        admit_deferred(&bucket, key(1, 4096), limits(4096), &a);
        admit_deferred(&bucket, key(1, 4096), limits(4096), &Arc::new(vec![2; 4096]));
        let reader = bucket.lock().unwrap().get(&key(1, 4096)).unwrap();
        assert!(Arc::ptr_eq(&a, &reader));
        drop(a);
        admit_deferred(&bucket, key(2, 4096), limits(4096), &Arc::new(vec![3; 4096]));
        assert!(reader.iter().all(|&x| x == 1));
        drop(reader);
        assert!(weak.upgrade().is_none());
        assert_eq!(bucket.lock().unwrap().used, 4096);
    }

    #[test]
    fn c30_io_selection_respects_legacy_controls() {
        let expected = std::env::var("HNH_GPT_1930_IO").as_deref() == Ok("1")
            && !super::super::c29_cache()
            && !super::super::c29_io();
        assert_eq!(enabled(), expected);
    }

    #[test]
    fn c30_io_eviction_matches_rc3_on_hits_duplicates_and_resizes() {
        let (mut reference, mut variant) = (Shard::default(), Shard::default());
        let mut state = 17_u64;
        for _ in 0..2048 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let id = (state >> 32) % 31;
            let size = 8 + id as usize % 11;
            let k = key(id, size);
            let limit = (state as usize >> 12) % 256;
            if state & 3 == 0 {
                assert_eq!(reference.get(&k), variant.get(&k));
            } else {
                let v = Arc::new(vec![id as u8; size]);
                let mut pending = Retired::default();
                reference.insert(k, v.clone(), limit);
                variant.insert_indexed_with(k, v, limit, |old| pending.push(old));
            }
            assert_eq!(reference.order, variant.order);
            assert_eq!(reference.data, variant.data);
            assert_eq!(reference.used, variant.used);
        }
    }

    #[test]
    fn c30_io_mixed_sizes_use_both_slots_without_retaining_a_short_output() {
        let mut pool = Pool::default();
        for n in [4096, 8192, 4096] {
            pool.offer(Arc::new(vec![1; n]));
        }
        let mut short = vec![3; 16384];
        short.truncate(8192);
        pool.offer(Arc::new(short));
        pool.offer(Arc::new(vec![4; MAX_SPARE + 1]));
        assert!(pool.take(16384, false).is_none());
        assert_eq!(pool.take(8192, false).unwrap().len(), 8192);
        assert!(pool.take(8192, false).is_none());
        assert_eq!(pool.take(4096, false).unwrap().len(), 4096);
    }

    #[test]
    fn c30_io_live_readers_and_weak_handles_never_enter_a_slot() {
        let mut pool = Pool::default();
        let data = Arc::new(vec![1; 8192]);
        let weak = Arc::downgrade(&data);
        pool.offer(data);
        assert!(weak.upgrade().is_none());
        let reader = Arc::new(vec![2; 8192]);
        pool.offer(reader.clone());
        assert!(pool.take(8192, false).is_none());
        let (_, recycled) = inflate_private(&compressed(8192), 8192, Some(reader.clone())).unwrap();
        assert!(!recycled);
        assert!(reader.iter().all(|&b| b == 2));
    }

    #[test]
    fn c30_io_pressure_and_batch_bounds() {
        let mut pending = Retired::default();
        for _ in 0..MAX_RELEASES + 2 {
            pending.push(Arc::new(vec![0; 8192]));
        }
        assert_eq!(pending.count, MAX_RELEASES);
        let mut pool = Pool::default();
        pool.offer(Arc::new(vec![0; 4096]));
        pool.finish(pending, true, false, 8192);
        assert!(pool.slots.iter().all(Option::is_none));
        pool.offer(Arc::new(vec![0; 8192]));
        assert!(pool.take(8192, true).is_none());
        assert!(pool.take(8192, false).is_none());
        let mut pending = Retired::default();
        pending.push(Arc::new(vec![0; RELEASE_BUDGET]));
        pending.push(Arc::new(vec![0; 4096]));
        assert_eq!(pending.count, 1);
        assert_eq!(pending.bytes, RELEASE_BUDGET);
    }

    #[test]
    fn c30_io_short_decode_publishes_only_the_verified_prefix() {
        let source = compressed(4096);
        let (req, _) = memory_request(&source, 8192);
        let spare = Arc::new(vec![0x77; 8192]);
        let (ptr, buf) = (Arc::as_ptr(&spare), spare.as_ptr());
        let (result, reused) = inflate_private(&source, 8192, Some(spare)).unwrap();
        assert!(reused);
        assert_eq!(Arc::as_ptr(&result), ptr);
        assert_eq!(result.as_ptr(), buf);
        let mut out = vec![0x55; 8192];
        assert_eq!(Entry::Decoded(result).fill(&req, &mut out), Ok(4096));
        assert!(out[..4096].iter().all(|&x| x == 0x33));
        assert!(out[4096..].iter().all(|&x| x == 0x55));
    }

    #[test]
    fn c30_io_bad_decode_and_shrinking_never_change_the_cache() {
        let source = compressed(4096);
        let mut damaged = source.clone();
        *damaged.last_mut().unwrap() ^= 1;
        let bucket = Mutex::new(Shard::default());
        let k = key(1, 4096);
        LOCAL.with_borrow_mut(|p| {
            *p = Pool::default();
            p.offer(Arc::new(vec![1; 4096]));
        });
        assert!(decode(&bucket, k, limits(4096), false, &damaged).is_err());
        LOCAL.with_borrow(|p| assert!(p.slots.iter().all(Option::is_none)));
        let v = decode(&bucket, k, limits(4096), true, &source).unwrap();
        assert!(v.iter().all(|&b| b == 0x33));
        let cache = bucket.lock().unwrap();
        assert_eq!(cache.used, 0);
        assert!(cache.order.is_empty() && cache.data.is_empty());
    }

    #[test]
    fn c30_io_repeated_stream_reuses_both_allocations_after_two_misses() {
        let source = compressed(8192);
        let bucket = Mutex::new(Shard::default());
        LOCAL.with_borrow_mut(|p| *p = Pool::default());
        for i in 0..64 {
            let v = decode(&bucket, key(i, 8192), limits(8192), false, &source).unwrap();
            assert!(v.iter().all(|&b| b == 0x33));
            assert_eq!(bucket.lock().unwrap().used, 8192);
        }
        LOCAL.with_borrow(|p| {
            assert_eq!(p.deferred, 63);
            assert_eq!(p.reused, 62);
            assert_eq!(p.reused_bytes, 62 * 8192);
        });
    }
}
